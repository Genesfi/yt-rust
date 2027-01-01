#[allow(unused_imports)]
use std::collections::{HashMap, HashSet};
#[allow(unused_imports)]
use std::time::Duration;

#[allow(unused_imports)]
use serde_json::{Value, json};

#[allow(unused_imports)]
use crate::auth::Session;
#[allow(unused_imports)]
use crate::model::{
    AudioTrack, CaptionTrack, ChannelInfo, ChannelNotificationParams, ChannelTab, Chapter,
    CommentItem, CommunityPollChoice, CommunityPost, FeedChip, LiveChatEmote,
    LiveChatEmoteCategory, LiveChatKind, LiveChatMessage, LiveChatPoll, LiveChatPollAction,
    LiveChatPollChoice, LiveChatRun, LiveChatViewOption, NotificationLevel, NotificationMenuItem,
    PlaylistOption, PlaylistPrivacy, PlaylistSummary, SearchChannelResult, SearchDateFilter,
    SearchDurationFilter, SearchFilter, SearchSortBy, SearchTypeFilter, SidebarChannel,
    StoryboardSpec, TranscriptCue, UpNextFilterMode, VideoFormat, VideoItem, WatchData,
};

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::parsers::*;
use super::transcript::find_transcript_params;
use super::notifications::parse_channel_notification_params;

#[derive(Clone, Debug)]
pub struct WatchtimeHandle {
    pub url: Option<String>,
    pub cpn: String,
    pub flush_at: Vec<u64>,
    pub flush_every: u64,
}

pub(super) fn generate_cpn() -> String {
    const ALPHABET: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut x = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0x9e37_79b9_7f4a_7c15, |d| d.as_nanos() as u64)
        | 1;
    (0..16)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            ALPHABET[(x & 63) as usize] as char
        })
        .collect()
}

/// Fetch YouTube web player's signatureTimestamp (`sts`), cached for 24 hours on disk.
pub async fn fetch_signature_timestamp(
    http: &reqwest::Client,
    data_dir: &std::path::Path,
) -> Option<u32> {
    let cache_path = data_dir.join("player_sts.txt");
    if let Ok(meta) = std::fs::metadata(&cache_path) {
        if let Ok(mod_time) = meta.modified() {
            if std::time::SystemTime::now()
                .duration_since(mod_time)
                .unwrap_or_default()
                < Duration::from_secs(24 * 3600)
            {
                if let Ok(txt) = std::fs::read_to_string(&cache_path) {
                    if let Ok(sts) = txt.trim().parse::<u32>() {
                        return Some(sts);
                    }
                }
            }
        }
    }

    let iframe = http
        .get("https://www.youtube.com/iframe_api")
        .header("User-Agent", WEB_UA)
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .ok()?
        .text()
        .await
        .ok()?;
    let marker = "/s/player/";
    let start = iframe.find(marker)? + marker.len();
    let pid = iframe[start..].split('/').next()?;
    if pid.is_empty() {
        return None;
    }
    let js_url = format!("https://www.youtube.com/s/player/{pid}/player_ias.vflset/en_US/base.js");
    let js = http
        .get(js_url)
        .header("User-Agent", WEB_UA)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .ok()?
        .text()
        .await
        .ok()?;
    let sts_key = "signatureTimestamp:";
    let idx = js.find(sts_key)? + sts_key.len();
    let digits: String = js[idx..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let sts: u32 = digits.parse().ok()?;
    let _ = std::fs::write(&cache_path, sts.to_string());
    Some(sts)
}

/// Tell YouTube the signed-in account started playing `video_id`, so it appears in Watch History.
pub async fn report_play(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    session: &Session,
    sts: Option<u32>,
) -> anyhow::Result<WatchtimeHandle> {
    let mut body = json!({
        "videoId": video_id,
        "contentCheckOk": true,
        "racyCheckOk": true,
    });
    if let Some(sts) = sts {
        body["playbackContext"] =
            json!({ "contentPlaybackContext": { "signatureTimestamp": sts } });
    }
    let player = post_web(http, "player", body, cfg, Some(session)).await?;
    let tracking = &player["playbackTracking"];
    let base_url = tracking["videostatsPlaybackUrl"]["baseUrl"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("no videostatsPlaybackUrl in signed-in WEB response"))?;
    let cpn = generate_cpn();
    let mut url = url::Url::parse(base_url)?;
    url.query_pairs_mut()
        .append_pair("ver", "2")
        .append_pair("c", "WEB")
        .append_pair("cpn", &cpn);

    let req = session
        .sign(
            http.get(url)
                .header("User-Agent", WEB_UA)
                .header("Origin", ORIGIN)
                .header("Referer", format!("{ORIGIN}/"))
                .timeout(Duration::from_secs(8)),
            ORIGIN,
        );
    req.send().await?.error_for_status()?;

    let flush_at = tracking["videostatsScheduledFlushWalltimeSeconds"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_u64).collect())
        .unwrap_or_else(|| vec![10, 20, 30]);
    let flush_every = tracking["videostatsDefaultFlushIntervalSeconds"]
        .as_u64()
        .filter(|&s| s > 0)
        .unwrap_or(40);

    Ok(WatchtimeHandle {
        url: tracking["videostatsWatchtimeUrl"]["baseUrl"]
            .as_str()
            .map(str::to_owned),
        cpn,
        flush_at,
        flush_every,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchtimeState {
    Playing,
    Paused,
    Ended,
}

impl WatchtimeState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Playing => "playing",
            Self::Paused => "paused",
            Self::Ended => "ended",
        }
    }
}

/// Report playback progress (`from`..`to` seconds) to YouTube so resume position & history stay synced.
pub async fn report_watchtime(
    http: &reqwest::Client,
    w: &WatchtimeHandle,
    session: &Session,
    from: f64,
    to: f64,
    elapsed: f64,
    is_final: bool,
) -> anyhow::Result<()> {
    let state = if is_final {
        WatchtimeState::Paused
    } else {
        WatchtimeState::Playing
    };
    report_watchtime_with_state(http, w, session, from, to, elapsed, state, is_final).await
}

/// Report playback progress with an explicit player state (`playing`, `paused`, or `ended`).
#[allow(clippy::too_many_arguments)]
pub async fn report_watchtime_with_state(
    http: &reqwest::Client,
    w: &WatchtimeHandle,
    session: &Session,
    from: f64,
    to: f64,
    elapsed: f64,
    state: WatchtimeState,
    is_final: bool,
) -> anyhow::Result<()> {
    let Some(base_url) = &w.url else {
        return Ok(());
    };
    let to = to.max(0.0);
    let from = from.max(0.0).min(to);
    let st = format!("{from:.3}");
    let et = format!("{to:.3}");
    let rt = format!("{:.3}", elapsed.max(0.0));

    let mut url = url::Url::parse(base_url)?;
    {
        let mut qp = url.query_pairs_mut();
        qp.append_pair("ver", "2")
            .append_pair("c", "WEB")
            .append_pair("cpn", &w.cpn)
            .append_pair("cmt", &et)
            .append_pair("st", &st)
            .append_pair("et", &et)
            .append_pair("rt", &rt)
            .append_pair("state", state.as_str());
        if is_final {
            qp.append_pair("final", "1");
        }
    }

    let req = session.sign(
        http.get(url)
            .header("User-Agent", WEB_UA)
            .header("Origin", ORIGIN)
            .header("Referer", format!("{ORIGIN}/"))
            .timeout(Duration::from_secs(8)),
        ORIGIN,
    );
    req.send().await?.error_for_status()?;
    Ok(())
}

pub async fn fetch_next_json(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> Option<Value> {
    post_web(http, "next", json!({ "videoId": video_id }), cfg, session)
        .await
        .ok()
}

pub async fn fetch_next_chip(
    http: &reqwest::Client,
    current_id: &str,
    continuation: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<(Vec<VideoItem>, Option<String>)> {
    let v = post_web(
        http,
        "next",
        json!({ "continuation": continuation }),
        cfg,
        session,
    )
    .await?;
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    seen.insert(current_id.to_owned());
    collect_videos(&v, &mut items, &mut seen);
    let next_cont = find_continuation_item_token(&v);
    Ok((items, next_cont))
}

fn watch_creators(next: &Value) -> Vec<crate::model::VideoCreator> {
    if let Some(panels) = next["engagementPanels"].as_array() {
        for panel in panels {
            let section = &panel["engagementPanelSectionListRenderer"];
            let tag = section["identifier"]["tag"].as_str().or_else(|| section["panelIdentifier"].as_str());
            if tag.is_some_and(|id| id.starts_with("channel-actions-panel-") || id.contains("collaborator")) {
                let creators = video_creators(&section["content"]);
                if !creators.is_empty() { return creators; }
            }
        }
    }
    next["contents"]["twoColumnWatchNextResults"]["results"]["results"]["contents"]
        .as_array().into_iter().flatten()
        .map(|row| video_creators(&row["videoSecondaryInfoRenderer"]["owner"]))
        .find(|items| !items.is_empty()).unwrap_or_default()
}

pub fn watch_data_from_next(video_id: &str, next: &Value) -> Option<WatchData> {
    let contents = next["contents"]["twoColumnWatchNextResults"]["results"]["results"]["contents"]
        .as_array()?;
    let title = contents
        .iter()
        .find_map(|c| text(&c["videoPrimaryInfoRenderer"]["title"]))
        .unwrap_or_else(|| format!("Video {video_id}"));
    let owner_run = contents.iter().find_map(|c| {
        let r = &c["videoSecondaryInfoRenderer"]["owner"]["videoOwnerRenderer"]["title"]["runs"][0];
        r["text"].as_str().map(|_| r)
    });
    let channel = owner_run
        .and_then(|r| r["text"].as_str())
        .unwrap_or("Unknown")
        .to_owned();
    let channel_id = owner_run
        .and_then(|r| r["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str())
        .map(str::to_owned)
        .or_else(|| {
            contents.iter().find_map(|c| {
                find_first_browse_id(&c["videoSecondaryInfoRenderer"]["owner"])
            })
        });
    let (
        views_text,
        published_text,
        likes_text,
        is_liked,
        is_disliked,
        is_subscribed,
        notifications,
        subscribers_text,
        channel_avatar_url,
        comments_token,
        live_chat_token,
        related,
        related_chips,
        related_continuation,
        is_members_only,
    ) = parse_next_metadata(&next, video_id);
    let resume_secs = as_secs_f64(&next["currentVideoEndpoint"]["watchEndpoint"]["startTimeSeconds"])
        .filter(|&s| s > 2.0);
    let creators = watch_creators(next);
    let (channel, channel_id, channel_avatar_url) = match channel_id.as_deref() {
        Some(cid) => {
            if let Some(owner) = creators.iter().find(|c| c.id == cid) {
                let name = if owner_run.is_none() {
                    owner.name.clone()
                } else {
                    channel
                };
                let avatar = if owner_run.is_none() {
                    owner.avatar.clone().or(channel_avatar_url)
                } else {
                    channel_avatar_url.or_else(|| owner.avatar.clone())
                };
                (name, channel_id, avatar)
            } else {
                (channel, channel_id, channel_avatar_url)
            }
        }
        None => {
            if owner_run.is_none()
                && let Some(owner) = creators.first()
            {
                (
                    owner.name.clone(),
                    Some(owner.id.clone()),
                    owner.avatar.clone().or(channel_avatar_url),
                )
            } else {
                (channel, channel_id, channel_avatar_url)
            }
        }
    };
    Some(WatchData {
        creators,
        id: video_id.to_owned(),
        title,
        channel,
        channel_id,
        channel_avatar_url,
        subscribers_text,
        views_text,
        published_text,
        likes_text,
        dislikes_text: None,
        is_liked,
        is_disliked,
        is_subscribed,
        notifications,
        description: String::new(),
        duration_secs: 0.0,
        video_formats: Vec::new(),
        audio_url: None,
        audio_content_length: 0,
        audio_tracks: Vec::new(),
        replay_archive: None,
        hls_url: None,
        captions: Vec::new(),
        translation_languages: Vec::new(),
        transcript_params: find_transcript_params(next),
        chapters: Vec::new(),
        heatmap: parse_heatmap(next),
        storyboard: None,
        comments_token,
        comments_count_text: parse_comments_count_text(next),
        live_chat_token,
        related,
        related_chips,
        related_continuation,
        is_live: is_next_live(&next),
        live_dvr: None,
        upcoming_waiting_message: None,
        is_members_only,
        resume_secs,
        loudness_db: None,
    })
}

pub(super) fn is_next_live(next: &Value) -> bool {
    next["contents"]["twoColumnWatchNextResults"]["results"]["results"]["contents"]
        .as_array()
        .is_some_and(|a| {
            a.iter().any(|x| {
                x["videoPrimaryInfoRenderer"]["viewCount"]["videoViewCountRenderer"]["isLive"]
                    .as_bool()
                    .unwrap_or(false)
            })
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerClient {
    VisionOs,
    AndroidVr,
    Ios,
}

impl PlayerClient {
    pub fn label(self) -> &'static str {
        match self {
            Self::VisionOs => "InnerTube (VisionOS)",
            Self::AndroidVr => "InnerTube (Android VR)",
            Self::Ios => "InnerTube (iOS)",
        }
    }
}

pub async fn watch(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<(WatchData, PlayerClient)> {
    watch_with_pot(http, video_id, cfg, session, None).await
}

pub async fn watch_with_pot(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
    po_tokens: Option<&crate::model::PoTokens>,
) -> anyhow::Result<(WatchData, PlayerClient)> {
    let next_fut = post_web(http, "next", json!({ "videoId": video_id }), cfg, session);
    let player_fut = fetch_player_with_pot(http, video_id, cfg, session, po_tokens.map(|p| p.player.as_str()));
    let (next_res, player_res) = tokio::join!(next_fut, player_fut);

    let (player, client) = player_res?;
    let next = next_res.ok();
    let mut data = build_watch_data(video_id, player, next);
    if let Some(stream_pot) = po_tokens.map(|p| p.stream.as_str()).filter(|s| !s.is_empty()) {
        if let Some(hls) = data.hls_url.as_deref() {
            if let Some(updated) = crate::botguard::apply_pot_to_hls_url(hls, stream_pot) {
                data.hls_url = Some(updated);
            }
        }
        if let Some(au) = data.audio_url.as_deref() {
            if let Some(updated) = crate::botguard::append_pot_to_url(au, stream_pot) {
                data.audio_url = Some(updated);
            }
        }
        for t in &mut data.audio_tracks {
            if let Some(updated) = crate::botguard::append_pot_to_url(&t.url, stream_pot) {
                t.url = updated;
            }
        }
        for f in &mut data.video_formats {
            if let Some(updated) = crate::botguard::append_pot_to_url(&f.url, stream_pot) {
                f.url = updated;
            }
        }
    }
    Ok((data, client))
}

#[cfg(feature = "jsc")]
#[allow(clippy::too_many_arguments)]
pub async fn watch_tv_solved(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
    jsc: &crate::jsc::Solver,
    visitor_data: &str,
    next: Option<Value>,
    use_cookies: bool,
    tv_bearer: Option<&str>,
    profile: TvProfile,
) -> anyhow::Result<WatchData> {
    let js_player = jsc.player_tv(http).await?;
    let mut player = player_tv_profile(
        http,
        video_id,
        cfg,
        session.filter(|_| use_cookies && tv_bearer.is_none()),
        visitor_data,
        js_player.sts,
        tv_bearer,
        profile,
    )
    .await?;
    jsc.solve_streaming_data(&js_player, &mut player["streamingData"], None)
        .await?;
    let mut data = build_watch_data(video_id, player, next);
    if let Some(dvr) = data.live_dvr.as_mut() {
        dvr.user_agent = profile.user_agent().to_owned();
    }
    anyhow::ensure!(
        !data.video_formats.is_empty() || data.hls_url.is_some() || data.live_dvr.is_some(),
        "TVHTML5 player returned no playable video formats"
    );
    Ok(data)
}

#[cfg(feature = "jsc")]
#[allow(clippy::too_many_arguments)]
pub async fn watch_web_safari_solved(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
    jsc: &crate::jsc::Solver,
    visitor_data: &str,
    po_tokens: Option<&crate::model::PoTokens>,
    next: Option<Value>,
    use_cookies: bool,
) -> anyhow::Result<WatchData> {
    let js_player = jsc.player(http).await?;
    let mut player = player_web_with_ua(
        http,
        video_id,
        cfg,
        session.filter(|_| use_cookies),
        visitor_data,
        js_player.sts,
        po_tokens.map(|p| p.player.as_str()),
        WEB_SAFARI_UA,
    )
    .await?;
    jsc.solve_streaming_data(
        &js_player,
        &mut player["streamingData"],
        po_tokens.map(|p| p.stream.as_str()),
    )
    .await?;
    let mut data = build_watch_data(video_id, player, next);
    if let Some(dvr) = data.live_dvr.as_mut() {
        dvr.user_agent = WEB_SAFARI_UA.to_owned();
    }
    anyhow::ensure!(
        !data.video_formats.is_empty() || data.hls_url.is_some() || data.live_dvr.is_some(),
        "WEB_SAFARI player returned no playable video formats"
    );
    Ok(data)
}

#[cfg(feature = "jsc")]
#[allow(clippy::too_many_arguments)]
pub async fn watch_web_solved(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
    jsc: &crate::jsc::Solver,
    visitor_data: &str,
    po_tokens: Option<&crate::model::PoTokens>,
    next: Option<Value>,
    use_cookies: bool,
) -> anyhow::Result<WatchData> {
    let js_player = jsc.player(http).await?;
    let mut player = player_web_with_ua(
        http,
        video_id,
        cfg,
        session.filter(|_| use_cookies),
        visitor_data,
        js_player.sts,
        po_tokens.map(|p| p.player.as_str()),
        WEB_UA,
    )
    .await?;
    jsc.solve_streaming_data(
        &js_player,
        &mut player["streamingData"],
        po_tokens.map(|p| p.stream.as_str()),
    )
    .await?;
    let mut data = build_watch_data(video_id, player, next);
    if let Some(dvr) = data.live_dvr.as_mut() {
        dvr.user_agent = WEB_UA.to_owned();
    }
    anyhow::ensure!(
        !data.video_formats.is_empty() || data.hls_url.is_some() || data.live_dvr.is_some(),
        "WEB player returned no playable video formats"
    );
    Ok(data)
}

fn full_replay_format(format: &Value, expected: f64) -> bool {
    let duration = format["approxDurationMs"]
        .as_str().and_then(|s| s.parse::<f64>().ok())
        .or_else(|| format["approxDurationMs"].as_f64());
    duration.is_some_and(|ms| ms.is_finite() && ms / 1000.0 + 60.0 >= expected)
}

pub fn build_watch_data(video_id: &str, player: Value, next: Option<Value>) -> WatchData {
    let vd = &player["videoDetails"];
    let title = vd["title"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            next.as_ref().and_then(|n| {
                text(&n["contents"]["twoColumnWatchNextResults"]["results"]["results"]["contents"][0]["videoPrimaryInfoRenderer"]["title"])
            })
        })
        .unwrap_or_else(|| format!("Video {video_id}"));

    let channel = vd["author"].as_str().unwrap_or("Unknown").to_owned();
    let channel_id = vd["channelId"].as_str().map(str::to_owned);
    let description = vd["shortDescription"].as_str().unwrap_or_default().to_owned();
    let duration_secs = vd["lengthSeconds"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);
    let is_live = vd["isLiveContent"].as_bool().unwrap_or(false)
        && vd["isLive"].as_bool().unwrap_or(false);

    let (
        views_text,
        published_text,
        likes_text,
        is_liked,
        is_disliked,
        is_subscribed,
        notifications,
        subscribers_text,
        channel_avatar_url,
        comments_token,
        live_chat_token,
        related,
        related_chips,
        related_continuation,
        is_members_only,
    ) = if let Some(ref n) = next {
        parse_next_metadata(n, video_id)
    } else {
        (
            vd["viewCount"]
                .as_str()
                .map(|c| format!("{c} views"))
                .unwrap_or_default(),
            String::new(),
            String::new(),
            false,
            false,
            false,
            ChannelNotificationParams::default(),
            String::new(),
            None,
            None,
            None,
            Vec::new(),
            Vec::new(),
            None,
            false,
        )
    };

    let adaptive = player["streamingData"]["adaptiveFormats"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let muxed = player["streamingData"]["formats"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();

    let audio_tracks = parse_audio_tracks(adaptive);
    let audio_url = audio_tracks.first().map(|t| t.url.clone());
    let audio_content_length = audio_tracks.first().map_or(0, |t| t.content_length);

    let mut video_formats = Vec::new();
    for f in adaptive.iter().chain(muxed.iter()) {
        let Some(mime) = f["mimeType"].as_str() else {
            continue;
        };
        if !mime.starts_with("video/") {
            continue;
        }
        let Some(url) = f["url"].as_str() else {
            continue;
        };
        if f["drmFamilies"].as_array().is_some_and(|a| !a.is_empty()) {
            continue;
        }
        if is_noclen_live_tail(f, url) {
            continue;
        }
        let Some(itag) = f["itag"].as_u64() else {
            continue;
        };
        let height = f["height"].as_u64().unwrap_or(0) as u32;
        let width = f["width"].as_u64().unwrap_or(0) as u32;
        if height == 0 {
            continue;
        }
        let fps = f["fps"].as_u64().unwrap_or(30) as u32;
        let bitrate = f["bitrate"].as_u64().unwrap_or(0);
        let content_length = f["contentLength"]
            .as_str()
            .and_then(|s| s.parse().ok())
            .or_else(|| f["contentLength"].as_u64())
            .filter(|&n| n > 0)
            .unwrap_or_else(|| crate::proxy::extract_clen_from_url(url));
        let has_audio = f["audioQuality"].is_string() || f["audioChannels"].is_number();
        video_formats.push(VideoFormat {
            itag,
            url: url.to_owned(),
            mime: mime.to_owned(),
            width,
            height,
            fps,
            bitrate,
            content_length,
            has_audio,
        });
    }

    video_formats.sort_by(|a, b| {
        b.height
            .cmp(&a.height)
            .then_with(|| b.fps.cmp(&a.fps))
            .then_with(|| codec_rank(&b.mime).cmp(&codec_rank(&a.mime)))
            .then_with(|| b.bitrate.cmp(&a.bitrate))
    });
    let mut deduped: Vec<VideoFormat> = Vec::new();
    for f in &video_formats {
        let same = deduped.iter().any(|d| {
            d.height == f.height
                && d.fps == f.fps
                && codec_rank(&d.mime) == codec_rank(&f.mime)
                && d.has_audio == f.has_audio
        });
        if !same {
            deduped.push(f.clone());
        }
    }

    let ended_broadcast = !is_live
        && (vd["isLiveContent"].as_bool() == Some(true)
            || player["microformat"]["playerMicroformatRenderer"]["liveBroadcastDetails"]
                ["endTimestamp"].is_string());
    let replay_archive = if ended_broadcast && duration_secs > 7200.0 && duration_secs.is_finite() {
        let full_audio_candidates: Vec<Value> = adaptive.iter()
            .filter(|f| f["mimeType"].as_str().is_some_and(|m| m.starts_with("audio/"))
                && full_replay_format(f, duration_secs))
            .cloned().collect();
        let mut audio_tracks = parse_audio_tracks(&full_audio_candidates);
        audio_tracks.retain(|a| a.content_length > 0);
        let full_video_urls: HashSet<&str> = adaptive.iter().chain(muxed.iter())
            .filter(|f| full_replay_format(f, duration_secs))
            .filter_map(|f| f["url"].as_str())
            .collect();
        let video_formats: Vec<_> = video_formats.iter()
            .filter(|f| f.content_length > 0
                && (f.has_audio || !audio_tracks.is_empty())
                && full_video_urls.contains(f.url.as_str()))
            .cloned().collect();
        let segments = crate::live_dvr::parse_segment_formats(&player, "");
        log::info!("Replay formats for {video_id}: adaptive={}, segmented={}, dash={}, dvr={:?}",
            adaptive.len(), segments.is_some(), player["streamingData"]["dashManifestUrl"].is_string(),
            vd["isLiveDvrEnabled"].as_bool());
        (!video_formats.is_empty() || segments.is_some()).then_some(crate::model::ReplayArchive {
            segments,
            video_formats,
            audio_tracks,
        })
    } else {
        None
    };

    let hls_url = player["streamingData"]["hlsManifestUrl"]
        .as_str()
        .map(str::to_owned);

    let captions = parse_captions(&player);
    let translation_languages = parse_translation_languages(&player);
    let transcript_params = next.as_ref().and_then(find_transcript_params);
    let chapters = parse_chapters(&description, duration_secs);
    let heatmap = next.as_ref().map(parse_heatmap).unwrap_or_default();
    let storyboard = player["storyboards"]["playerStoryboardSpecRenderer"]["spec"]
        .as_str()
        .and_then(parse_storyboard);
    let resume_secs = next
        .as_ref()
        .and_then(|n| as_secs_f64(&n["currentVideoEndpoint"]["watchEndpoint"]["startTimeSeconds"]))
        .or_else(|| as_secs_f64(&player["playerConfig"]["playbackStartConfig"]["startSeconds"]))
        .filter(|&s| s > 2.0);

    let loudness_db = player["playerConfig"]["audioConfig"]["loudnessDb"]
        .as_f64()
        .filter(|db| db.is_finite());

    let live_dvr = if is_live {
        crate::live_dvr::parse_live_dvr_info(&player, "")
    } else {
        None
    };

    WatchData {
        creators: next.as_ref().map(watch_creators).unwrap_or_default(),
        id: video_id.to_owned(),
        title,
        channel,
        channel_id,
        channel_avatar_url,
        subscribers_text,
        views_text,
        published_text,
        likes_text,
        dislikes_text: None,
        is_liked,
        is_disliked,
        is_subscribed,
        notifications,
        description,
        duration_secs,
        video_formats: deduped,
        audio_url,
        audio_content_length,
        audio_tracks,
        replay_archive,
        hls_url,
        captions,
        translation_languages,
        transcript_params,
        chapters,
        heatmap,
        storyboard,
        comments_token,
        comments_count_text: next.as_ref().map(parse_comments_count_text).unwrap_or_default(),
        live_chat_token,
        related,
        related_chips,
        related_continuation,
        is_live,
        live_dvr,
        upcoming_waiting_message: None,
        is_members_only,
        resume_secs,
        loudness_db,
    }
}

pub async fn fetch_hls_master_text_with_ua(
    http: &reqwest::Client,
    hls_url: &str,
    ua: &str,
) -> Option<String> {
    let resp = http
        .get(hls_url)
        .header("User-Agent", ua)
        .timeout(Duration::from_secs(6))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let text = resp.text().await.ok()?;
    text.trim_start().starts_with("#EXTM3U").then_some(text)
}

pub async fn fetch_hls_variants_with_ua(
    http: &reqwest::Client,
    hls_url: &str,
    ua: &str,
) -> (Vec<VideoFormat>, Vec<AudioTrack>) {
    let Some(text) = fetch_hls_master_text_with_ua(http, hls_url, ua).await else {
        return (Vec::new(), Vec::new());
    };
    parse_hls_master_variants(&text, hls_url)
}

pub(super) fn parse_m3u8_attrs(raw: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i] == b',' || bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }
        let k_start = i;
        while i < bytes.len() && bytes[i] != b'=' && bytes[i] != b',' {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            break;
        }
        let key = raw[k_start..i].trim().to_ascii_uppercase();
        i += 1;
        let val = if i < bytes.len() && bytes[i] == b'"' {
            i += 1;
            let v_start = i;
            while i < bytes.len() && bytes[i] != b'"' {
                i += 1;
            }
            let s = &raw[v_start..i];
            if i < bytes.len() {
                i += 1;
            }
            s.to_owned()
        } else {
            let v_start = i;
            while i < bytes.len() && bytes[i] != b',' {
                i += 1;
            }
            raw[v_start..i].trim().to_owned()
        };
        if !key.is_empty() {
            out.push((key, val));
        }
    }
    out
}

pub(super) fn hls_codec_mime(codecs: &str) -> String {
    let lc = codecs.to_ascii_lowercase();
    if lc.contains("av01") {
        "video/mp4; codecs=\"av01.0.08M.08\"".to_owned()
    } else if lc.contains("vp09") || lc.contains("vp9") {
        "video/webm; codecs=\"vp9\"".to_owned()
    } else if lc.contains("avc1") {
        "video/mp4; codecs=\"avc1.640028\"".to_owned()
    } else if lc.contains("hev1") || lc.contains("hvc1") {
        "video/mp4; codecs=\"hev1\"".to_owned()
    } else if codecs.is_empty() {
        "video/mp4; codecs=\"avc1.640028\"".to_owned()
    } else {
        format!("video/mp4; codecs=\"{codecs}\"")
    }
}

pub fn url_is_dubbed_audio(url: &str) -> bool {
    let lc = url.to_ascii_lowercase();
    lc.contains("acont=dubbed")
        || lc.contains("acont%3ddubbed")
        || lc.contains("dubbed-auto")
}

pub(super) fn url_is_original_audio(url: &str) -> bool {
    let lc = url.to_ascii_lowercase();
    lc.contains("acont=original") || lc.contains("acont%3doriginal")
}

pub fn parse_hls_master_variants(
    manifest: &str,
    base_url: &str,
) -> (Vec<VideoFormat>, Vec<AudioTrack>) {
    let base = url::Url::parse(base_url).ok();
    let resolve = |raw: &str| -> String {
        let trimmed = raw.trim();
        if let Some(ref b) = base {
            if let Ok(u) = b.join(trimmed) {
                return u.into();
            }
        }
        trimmed.to_owned()
    };

    let mut audio_tracks: Vec<(u8, u32, AudioTrack)> = Vec::new();
    let mut raw_formats: Vec<VideoFormat> = Vec::new();
    let lines: Vec<&str> = manifest.lines().map(str::trim).collect();

    for (idx, line) in lines.iter().enumerate() {
        if let Some(rest) = line.strip_prefix("#EXT-X-MEDIA:") {
            let attrs = parse_m3u8_attrs(rest);
            let get = |k: &str| attrs.iter().find(|(ak, _)| ak == k).map(|(_, v)| v.as_str());
            if get("TYPE") != Some("AUDIO") {
                continue;
            }
            let Some(uri) = get("URI").filter(|u| !u.is_empty()) else {
                continue;
            };
            let group_id = get("GROUP-ID").unwrap_or_default().to_owned();
            let content_id = get("YT-EXT-AUDIO-CONTENT-ID").unwrap_or_default();
            let name = get("NAME")
                .or_else(|| get("LANGUAGE"))
                .unwrap_or("Default")
                .to_owned();
            let yt_default = get("DEFAULT").is_some_and(|v| v.eq_ignore_ascii_case("YES"));
            let resolved = resolve(uri);
            let lc_name = name.to_ascii_lowercase();
            let is_auto_dubbed = lc_name.contains("dubbed") || url_is_dubbed_audio(&resolved);
            let is_original = !is_auto_dubbed
                && (lc_name.contains("original")
                    || lc_name.contains("asli")
                    || content_id.ends_with(".4")
                    || url_is_original_audio(&resolved));
            let tier: u8 = if is_original {
                3
            } else if yt_default && !is_auto_dubbed {
                2
            } else if !is_auto_dubbed {
                1
            } else {
                0
            };
            // Prefer higher-bitrate HLS audio groups (e.g. 234 = 128k AAC over 233 = 48k AAC).
            let group_rank: u32 = group_id.parse::<u32>().unwrap_or(0);
            let is_default = is_original || (yt_default && !is_auto_dubbed);
            if !audio_tracks.iter().any(|(_, _, t)| t.url == resolved) {
                audio_tracks.push((
                    tier,
                    group_rank,
                    AudioTrack {
                        id: group_id,
                        label: name,
                        is_default,
                        url: resolved,
                        content_length: 0,
                    },
                ));
            }
        } else if let Some(rest) = line.strip_prefix("#EXT-X-STREAM-INF:") {
            let Some(uri_line) = lines[idx + 1..]
                .iter()
                .copied()
                .find(|l| !l.is_empty() && !l.starts_with('#'))
            else {
                continue;
            };
            let attrs = parse_m3u8_attrs(rest);
            let get = |k: &str| attrs.iter().find(|(ak, _)| ak == k).map(|(_, v)| v.as_str());
            let Some((width, height)) = get("RESOLUTION").and_then(|r| {
                let (ws, hs) = r.split_once('x')?;
                Some((ws.parse::<u32>().ok()?, hs.parse::<u32>().ok()?))
            }) else {
                continue;
            };
            if height == 0 {
                continue;
            }
            let fps = get("FRAME-RATE")
                .and_then(|s| s.parse::<f64>().ok())
                .map_or(30, |f| f.round() as u32)
                .max(1);
            let bitrate = get("BANDWIDTH")
                .or_else(|| get("AVERAGE-BANDWIDTH"))
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            let mime = hls_codec_mime(get("CODECS").unwrap_or_default());
            let has_audio = get("AUDIO").is_none_or(str::is_empty);
            raw_formats.push(VideoFormat {
                itag: 0,
                url: resolve(uri_line),
                mime,
                width,
                height,
                fps,
                bitrate,
                content_length: 0,
                has_audio,
            });
        }
    }

    audio_tracks.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.label.cmp(&b.2.label))
    });
    let mut dedup_audio: Vec<AudioTrack> = Vec::new();
    for (_, _, tr) in audio_tracks {
        if !dedup_audio.iter().any(|x| x.label == tr.label) {
            dedup_audio.push(tr);
        }
    }

    let is_muxed_dubbed = |f: &VideoFormat| f.has_audio && url_is_dubbed_audio(&f.url);
    raw_formats.sort_by(|a, b| {
        b.height
            .cmp(&a.height)
            .then_with(|| b.fps.cmp(&a.fps))
            .then_with(|| (!is_muxed_dubbed(b)).cmp(&(!is_muxed_dubbed(a))))
            .then_with(|| codec_rank(&b.mime).cmp(&codec_rank(&a.mime)))
            .then_with(|| b.bitrate.cmp(&a.bitrate))
    });
    let mut deduped: Vec<VideoFormat> = Vec::new();
    for mut f in raw_formats {
        if dedup_audio.is_empty() {
            f.has_audio = true;
        }
        let same = deduped.iter().any(|d| {
            d.height == f.height
                && d.fps == f.fps
                && codec_rank(&d.mime) == codec_rank(&f.mime)
                && d.has_audio == f.has_audio
        });
        if !same {
            deduped.push(f);
        }
    }

    (deduped, dedup_audio)
}

pub fn parse_storyboard(spec: &str) -> Option<StoryboardSpec> {
    let mut parts = spec.split('|');
    let base_url = parts.next()?.to_owned();
    let levels: Vec<(usize, &str)> = parts.enumerate().collect();
    if levels.is_empty() {
        return None;
    }
    // Prefer a crisp medium/high level (width >= 80, usually level 2 or 1)
    let mut parsed = Vec::new();
    for (level, raw) in levels {
        let f: Vec<&str> = raw.split('#').collect();
        if f.len() < 8 {
            continue;
        }
        let Ok(width) = f[0].parse::<u32>() else { continue };
        let Ok(height) = f[1].parse::<u32>() else { continue };
        let Ok(count) = f[2].parse::<usize>() else { continue };
        let Ok(cols) = f[3].parse::<usize>() else { continue };
        let Ok(rows) = f[4].parse::<usize>() else { continue };
        let Ok(interval_ms) = f[5].parse::<u64>() else { continue };
        let name_template = f[6].to_owned();
        let sigh = f[7].to_owned();
        parsed.push(StoryboardSpec {
            base_url: base_url.clone(),
            level,
            width,
            height,
            count,
            cols,
            rows,
            interval_ms,
            name_template,
            sigh,
        });
    }
    parsed
        .iter()
        .filter(|s| s.width >= 100 && s.width <= 240)
        .max_by_key(|s| s.width)
        .cloned()
        .or_else(|| parsed.into_iter().max_by_key(|s| s.width))
}

pub(super) fn parse_audio_tracks(adaptive: &[Value]) -> Vec<AudioTrack> {
    let itag_score = |itag: u64, bitrate: u64| -> u64 {
        let base = match itag {
            251 => 500,
            140 => 450,
            250 => 300,
            249 => 200,
            139 => 150,
            _ => 100,
        };
        base * 1_000_000 + bitrate
    };
    let mut best_by_id: Vec<(u64, u8, AudioTrack)> = Vec::new();
    for f in adaptive {
        let Some(mime) = f["mimeType"].as_str() else { continue };
        if !mime.starts_with("audio/") {
            continue;
        }
        let Some(url) = f["url"].as_str() else { continue };
        if f["drmFamilies"].as_array().is_some_and(|a| !a.is_empty()) {
            continue;
        }
        if is_noclen_live_tail(f, url) {
            continue;
        }
        let itag = f["itag"].as_u64().unwrap_or(0);
        let bitrate = f["bitrate"].as_u64().unwrap_or(0);
        let content_length = f["contentLength"]
            .as_str()
            .and_then(|s| s.parse().ok())
            .or_else(|| f["contentLength"].as_u64())
            .filter(|&n| n > 0)
            .unwrap_or_else(|| crate::proxy::extract_clen_from_url(url));
        let at = &f["audioTrack"];
        let id = at["id"].as_str().unwrap_or("default").to_owned();
        let label = at["displayName"]
            .as_str()
            .unwrap_or("Default")
            .to_owned();
        let lc_label = label.to_ascii_lowercase();
        let is_auto_dubbed = f["isAutoDubbed"].as_bool().unwrap_or(false)
            || at["isAutoDubbed"].as_bool().unwrap_or(false)
            || lc_label.contains("dubbed")
            || url_is_dubbed_audio(url);
        // YouTube marks the creator's original track with "original" in displayName,
        // `acont=original` in URL `xtags`, and/or track-type `.4` in `audioTrack.id` (e.g. `id.4`),
        // whereas `audioIsDefault` can be forced onto an English AI-dubbed track when `hl=en`.
        // Always prioritize original!
        let is_original = !is_auto_dubbed
            && (lc_label.contains("original")
                || lc_label.contains("asli")
                || id.ends_with(".4")
                || url_is_original_audio(url));
        let yt_default = at["audioIsDefault"].as_bool().unwrap_or(false);
        let tier: u8 = if is_original {
            3
        } else if yt_default && !is_auto_dubbed {
            2
        } else if !is_auto_dubbed {
            1
        } else {
            0
        };
        let is_default = is_original || (yt_default && !is_auto_dubbed);
        // Prefer non-DRC (dynamic range compressed) tracks as a tie-breaker at equal itag/bitrate.
        let non_drc_bonus = u64::from(!url.contains("drc=1"));
        let score = itag_score(itag, bitrate) * 2 + non_drc_bonus;
        if let Some((best_score, best_tier, existing)) =
            best_by_id.iter_mut().find(|(_, _, t)| t.id == id)
        {
            if tier > *best_tier {
                *best_tier = tier;
            }
            if score > *best_score {
                *best_score = score;
                existing.url = url.to_owned();
                existing.content_length = content_length;
                existing.is_default |= is_default;
            }
        } else {
            best_by_id.push((
                score,
                tier,
                AudioTrack {
                    id,
                    label,
                    is_default,
                    url: url.to_owned(),
                    content_length,
                },
            ));
        }
    }
    best_by_id.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.2.label.cmp(&b.2.label)));
    best_by_id.into_iter().map(|(_, _, t)| t).collect()
}

pub(super) fn parse_captions(player: &Value) -> Vec<CaptionTrack> {
    let mut tracks = Vec::new();
    let Some(arr) = player["captions"]["playerCaptionsTracklistRenderer"]["captionTracks"].as_array()
    else {
        return tracks;
    };
    for t in arr {
        let Some(base_url) = t["baseUrl"].as_str() else {
            continue;
        };
        let language_code = t["languageCode"].as_str().unwrap_or("").to_owned();
        let name = text(&t["name"]).unwrap_or_else(|| language_code.clone());
        let is_auto = t["kind"].as_str() == Some("asr");
        let vtt_url = if base_url.contains("fmt=") {
            base_url.to_owned()
        } else if base_url.contains('?') {
            format!("{base_url}&fmt=vtt")
        } else {
            format!("{base_url}?fmt=vtt")
        };
        tracks.push(CaptionTrack {
            name,
            language_code,
            vtt_url,
            is_auto,
        });
    }
    tracks
}

pub(super) fn parse_translation_languages(player: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Some(arr) =
        player["captions"]["playerCaptionsTracklistRenderer"]["translationLanguages"].as_array()
    else {
        return out;
    };
    for lang in arr {
        let Some(code) = lang["languageCode"].as_str() else {
            continue;
        };
        let name = text(&lang["languageName"]).unwrap_or_else(|| code.to_owned());
        if !code.is_empty() && !out.iter().any(|(c, _)| c == code) {
            out.push((code.to_owned(), name));
        }
    }
    out
}

pub fn translated_vtt_url(base_vtt_url: &str, tlang: &str) -> String {
    let tlang = tlang.trim();
    if tlang.is_empty() {
        return base_vtt_url.to_owned();
    }
    if let Ok(mut parsed) = url::Url::parse(base_vtt_url) {
        let pairs: Vec<(String, String)> = parsed
            .query_pairs()
            .filter(|(k, _)| k != "tlang")
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        parsed.query_pairs_mut().clear().extend_pairs(pairs).append_pair("tlang", tlang);
        return parsed.to_string();
    }
    if base_vtt_url.contains('?') {
        format!("{base_vtt_url}&tlang={tlang}")
    } else {
        format!("{base_vtt_url}?tlang={tlang}")
    }
}

pub fn parse_chapters(description: &str, duration_secs: f64) -> Vec<Chapter> {
    let mut chapters = Vec::new();
    for line in description.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Look for timestamp token at start or wrapped in parens/brackets
        let mut found: Option<(f64, String)> = None;
        for token in trimmed.split_whitespace().take(3) {
            let clean = token.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '-' | ':'));
            if let Some(secs) = parse_timestamp(clean) {
                let rest = trimmed
                    .split_once(token)
                    .map(|(before, after)| {
                        let b = before.trim().trim_end_matches(|c: char| matches!(c, '-' | '•' | '|'));
                        let a = after.trim().trim_start_matches(|c: char| matches!(c, '-' | ':' | '•' | '|'));
                        if a.is_empty() { b } else { a }
                    })
                    .unwrap_or("")
                    .trim();
                if !rest.is_empty() && (duration_secs <= 0.0 || secs < duration_secs) {
                    found = Some((secs, rest.to_owned()));
                }
                break;
            }
        }
        if let Some((start_secs, title)) = found {
            chapters.push(Chapter { start_secs, title });
        }
    }
    if chapters.len() < 2 {
        return Vec::new();
    }
    chapters.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs));
    chapters.dedup_by(|a, b| (a.start_secs - b.start_secs).abs() < 1.0);
    chapters
}

pub(super) fn parse_ms_value(v: &Value) -> Option<f64> {
    v.as_u64()
        .map(|n| n as f64 / 1000.0)
        .or_else(|| v.as_f64().map(|n| n / 1000.0))
        .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()).map(|n| n / 1000.0))
}

/// Parses YouTube's "Most replayed" heatmap curve from `/youtubei/v1/next` (both modern
/// `macroMarkersListEntity` mutations and classic `multiMarkersPlayerBarRenderer` heatMarkers).
pub fn parse_heatmap(next: &Value) -> Vec<(f64, f64, f32)> {
    let mut out: Vec<(f64, f64, f32)> = Vec::new();

    if let Some(muts) = next["frameworkUpdates"]["entityBatchUpdate"]["mutations"].as_array() {
        for m in muts {
            let list = &m["payload"]["macroMarkersListEntity"]["markersList"];
            if list["markerType"].as_str() != Some("MARKER_TYPE_HEATMAP") {
                continue;
            }
            if let Some(markers) = list["markers"].as_array() {
                for mk in markers {
                    let Some(start) = parse_ms_value(&mk["startMillis"]) else {
                        continue;
                    };
                    let dur = parse_ms_value(&mk["durationMillis"]).unwrap_or(0.0);
                    let score = mk["intensityScoreNormalized"]
                        .as_f64()
                        .unwrap_or(0.0)
                        .clamp(0.0, 1.0) as f32;
                    if dur > 0.0 {
                        out.push((start, start + dur, score));
                    }
                }
            }
        }
    }

    if out.is_empty() {
        fn collect_key<'a>(v: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
            match v {
                Value::Object(map) => {
                    for (k, val) in map {
                        if k == key {
                            out.push(val);
                        } else {
                            collect_key(val, key, out);
                        }
                    }
                }
                Value::Array(arr) => {
                    for val in arr {
                        collect_key(val, key, out);
                    }
                }
                _ => {}
            }
        }
        let mut heat_nodes = Vec::new();
        collect_key(next, "heatMarkerRenderer", &mut heat_nodes);
        for mk in heat_nodes {
            let Some(start) = parse_ms_value(&mk["timeRangeStartMillis"]) else {
                continue;
            };
            let dur = parse_ms_value(&mk["markerDurationMillis"]).unwrap_or(0.0);
            let score = mk["heatMarkerIntensityScoreNormalized"]
                .as_f64()
                .unwrap_or(0.0)
                .clamp(0.0, 1.0) as f32;
            if dur > 0.0 {
                out.push((start, start + dur, score));
            }
        }
    }

    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

pub(super) fn parse_timestamp(s: &str) -> Option<f64> {
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 2 && parts.len() != 3 {
        return None;
    }
    if parts.iter().any(|p| p.is_empty() || p.len() > 3 || !p.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let nums: Vec<u64> = parts.iter().filter_map(|p| p.parse().ok()).collect();
    if nums.len() != parts.len() {
        return None;
    }
    if nums.len() == 2 {
        let (m, sec) = (nums[0], nums[1]);
        (sec < 60).then_some((m * 60 + sec) as f64)
    } else {
        let (h, m, sec) = (nums[0], nums[1], nums[2]);
        (m < 60 && sec < 60).then_some((h * 3600 + m * 60 + sec) as f64)
    }
}

pub(super) fn codec_rank(mime: &str) -> u8 {
    if mime.contains("avc1") {
        3
    } else if mime.contains("vp9") || mime.contains("vp09") {
        2
    } else if mime.contains("av01") {
        1
    } else {
        0
    }
}

pub(super) fn is_login_or_age_error(err: &anyhow::Error) -> bool {
    let msg = err.to_string();
    msg.contains("LOGIN_REQUIRED")
        || msg.contains("Sign in")
        || msg.contains("UNPLAYABLE")
        || msg.contains("age")
}

pub(super) async fn fetch_player_with_pot(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    _session: Option<&Session>,
    po_player: Option<&str>,
) -> anyhow::Result<(Value, PlayerClient)> {
    let visitor_data = cfg.visitor_data.as_deref();
    let gl = if cfg.gl.is_empty() { "US" } else { cfg.gl.as_str() };

    // Run both fast direct clients concurrently (~0.3s total instead of sequential timeouts).
    let (vis_res, avr_res) = tokio::join!(
        player_visionos(http, video_id, visitor_data, gl, po_player),
        player_android_vr(http, video_id, visitor_data, gl, po_player),
    );

    match select_best_player_response([
        (PlayerClient::VisionOs, vis_res),
        (PlayerClient::AndroidVr, avr_res),
    ]) {
        Ok((v, client)) => {
            if client == PlayerClient::AndroidVr
                && v["streamingData"]["hlsManifestUrl"]
                    .as_str()
                    .is_none_or(str::is_empty)
            {
                if let Ok(ios_v) = player_ios(http, video_id, visitor_data, gl, po_player).await {
                    if player_response_score(&ios_v) > player_response_score(&v) {
                        return Ok((ios_v, PlayerClient::Ios));
                    }
                }
            }
            Ok((v, client))
        }
        Err(first_err) => {
            // YouTube Kids and some restricted streams are refused to VisionOS/Android VR
            // but succeed via the iOS HLS client.
            match player_ios(http, video_id, visitor_data, gl, po_player).await {
                Ok(v) => Ok((v, PlayerClient::Ios)),
                Err(_) => Err(first_err),
            }
        }
    }
}

/// Retry only the player request when a VisionOS VOD manifest has expired.
/// The caller retains the original signed-in watch metadata and checks the new streams.
pub async fn ios_vod_manifest(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
) -> Option<String> {
    let gl = if cfg.gl.is_empty() { "US" } else { &cfg.gl };
    let player = player_ios(http, video_id, cfg.visitor_data.as_deref(), gl, None)
        .await.ok()?;
    player["streamingData"]["hlsManifestUrl"].as_str()
        .filter(|url| !url.is_empty())
        .map(str::to_owned)
}

pub(super) async fn player_ios(
    http: &reqwest::Client,
    video_id: &str,
    visitor_data: Option<&str>,
    gl: &str,
    po_player: Option<&str>,
) -> anyhow::Result<Value> {
    apple_player(http, video_id, visitor_data, gl, po_player, false).await
}

pub const PRODUCER_UA: &str =
    "com.google.ios.youtubeproducer/0.147.945 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";

/// Anonymous HLS recovery for VODs where regular iOS returned unusable media.
/// Never reuse another client's PO token or mix its direct tracks with HLS.
pub async fn producer_vod(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
) -> Option<WatchData> {
    let gl = if cfg.gl.is_empty() { "US" } else { &cfg.gl };
    let player = apple_player(http, video_id, cfg.visitor_data.as_deref(), gl, None, true)
        .await.ok()?;
    producer_data(video_id, player)
}

fn producer_data(video_id: &str, player: Value) -> Option<WatchData> {
    check_playability(&player).ok()?;
    if player["videoDetails"]["videoId"].as_str()? != video_id
        || player["videoDetails"]["isLive"].as_bool() == Some(true)
        || !player["streamingData"]["hlsManifestUrl"].as_str()?.starts_with("https://")
    {
        return None;
    }
    let mut data = build_watch_data(video_id, player, None);
    if data.is_live || data.is_members_only || data.hls_url.is_none() {
        return None;
    }
    data.video_formats.clear();
    data.audio_url = None;
    data.audio_tracks.clear();
    data.audio_content_length = 0;
    Some(data)
}

#[cfg(test)]
#[test]
fn producer_accepts_only_matching_playable_vod_with_secure_hls() {
    let mut p = json!({
        "videoDetails": {"videoId":"example","isLive":false},
        "playabilityStatus":{"status":"OK"},
        "streamingData":{"hlsManifestUrl":"https://example.org/master.m3u8"}
    });
    assert!(producer_data("example", p.clone()).is_some());
    assert!(producer_data("other", p.clone()).is_none());
    p["videoDetails"]["isLive"] = json!(true);
    assert!(producer_data("example", p.clone()).is_none());
    p["videoDetails"]["isLive"] = json!(false);
    p["playabilityStatus"]["status"] = json!("LOGIN_REQUIRED");
    assert!(producer_data("example", p.clone()).is_none());
    p["playabilityStatus"]["status"] = json!("OK");
    p["streamingData"]["hlsManifestUrl"] = json!("http://example.org/master");
    assert!(producer_data("example", p.clone()).is_none());
    p["streamingData"] = json!({});
    assert!(producer_data("example", p).is_none());
}

pub const ANDROID_VR_UA: &str =
    "com.google.android.apps.youtube.vr.pico/1.73.21 (Linux; U; Android 10; A8110 Build/QKQ1) gzip";

/// Anonymous direct-stream recovery via Android VR when HLS manifests fail preflight (e.g. HTTP 404).
pub async fn android_vr_vod(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
) -> Option<WatchData> {
    let gl = if cfg.gl.is_empty() { "US" } else { &cfg.gl };
    let player = player_android_vr(http, video_id, cfg.visitor_data.as_deref(), gl, None)
        .await
        .ok()?;
    android_vr_data(video_id, player)
}

fn android_vr_data(video_id: &str, player: Value) -> Option<WatchData> {
    check_playability(&player).ok()?;
    if player["videoDetails"]["videoId"].as_str()? != video_id
        || player["videoDetails"]["isLive"].as_bool() == Some(true)
    {
        return None;
    }
    let data = build_watch_data(video_id, player, None);
    if data.is_live || data.is_members_only {
        return None;
    }
    let has_playable_direct = data
        .video_formats
        .iter()
        .any(|f| f.has_audio || data.audio_url.is_some());
    if !has_playable_direct {
        return None;
    }
    Some(data)
}

#[cfg(test)]
#[test]
fn android_vr_accepts_only_matching_playable_vod_with_direct_streams() {
    let mut p = json!({
        "videoDetails": {"videoId": "example", "isLive": false},
        "playabilityStatus": {"status": "OK"},
        "streamingData": {
            "adaptiveFormats": [
                {"itag": 137, "url": "https://example.org/v.mp4", "mimeType": "video/mp4; codecs=\"avc1\"", "width": 1920, "height": 1080},
                {"itag": 140, "url": "https://example.org/a.m4a", "mimeType": "audio/mp4; codecs=\"mp4a\""}
            ]
        }
    });
    assert!(android_vr_data("example", p.clone()).is_some());
    assert!(android_vr_data("other", p.clone()).is_none());
    p["streamingData"]["adaptiveFormats"] = json!([
        {"itag": 137, "url": "https://example.org/v.mp4", "mimeType": "video/mp4; codecs=\"avc1\"", "width": 1920, "height": 1080}
    ]);
    assert!(android_vr_data("example", p.clone()).is_none());
    p["playabilityStatus"]["status"] = json!("LOGIN_REQUIRED");
    assert!(android_vr_data("example", p).is_none());
}

async fn apple_player(
    http: &reqwest::Client,
    video_id: &str,
    visitor_data: Option<&str>,
    gl: &str,
    po_player: Option<&str>,
    producer: bool,
) -> anyhow::Result<Value> {
    let (name, id, version, ua) = if producer {
        ("IOS_PRODUCER", "92", "0.147.945", PRODUCER_UA)
    } else {
        ("IOS", "5", "20.10.4", "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)")
    };
    let mut client = json!({
        "clientName": name,
        "clientVersion": version,
        "deviceMake": "Apple",
        "deviceModel": "iPhone16,2",
        "userAgent": ua,
        "osName": "iPhone",
        "osVersion": "18.3.2.22D82",
        "hl": "en",
        "gl": gl,
    });
    if let Some(vd) = visitor_data.filter(|v| !v.is_empty()) {
        client["visitorData"] = json!(vd);
    }
    let mut body = json!({
        "context": { "client": client },
        "videoId": video_id,
        "contentCheckOk": true,
        "racyCheckOk": true,
    });
    if let Some(pot) = po_player.filter(|p| !p.is_empty()) {
        body["serviceIntegrityDimensions"] = json!({ "poToken": pot });
    }
    let mut req = http
        .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
        .header("User-Agent", ua)
        .header("X-YouTube-Client-Name", id)
        .header("X-YouTube-Client-Version", version)
        .header("Origin", ORIGIN)
        .timeout(Duration::from_secs(14))
        .json(&body);
    if let Some(vd) = visitor_data.filter(|v| !v.is_empty()) {
        req = req.header("X-Goog-Visitor-Id", vd);
    }
    let resp: Value = req.send().await?.error_for_status()?.json().await?;
    check_playability(&resp)?;
    Ok(resp)
}

pub(super) fn select_best_player_response(
    results: [(PlayerClient, anyhow::Result<Value>); 2],
) -> anyhow::Result<(Value, PlayerClient)> {
    let mut best: Option<((u8, u32), PlayerClient, Value)> = None;
    let mut last_err: Option<anyhow::Error> = None;

    for (client, res) in results {
        match res {
            Ok(v) => {
                let score = player_response_score(&v);
                if best.as_ref().is_none_or(|(b_score, _, _)| score > *b_score) {
                    best = Some((score, client, v));
                }
            }
            Err(e) => {
                if last_err.is_none() || is_login_or_age_error(&e) {
                    last_err = Some(e);
                }
            }
        }
    }

    if let Some((_, client, v)) = best {
        return Ok((v, client));
    }
    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("All InnerTube player clients failed")))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TvProfile {
    Standard,
    SamsungTizen,
    Legacy,
}

impl TvProfile {
    pub fn user_agent(self) -> &'static str {
        match self {
            Self::Standard => TV_UA,
            Self::SamsungTizen => "Mozilla/5.0 (SMART-TV; Linux; Tizen 2.4.0) AppleWebKit/538.1 (KHTML, like Gecko) Version/2.4.0 TV Safari/538.1",
            Self::Legacy => "Mozilla/5.0 (DirectFB; Linux x86_64) Cobalt/4.13031-qa (unlike Gecko) Starboard/1",
        }
    }

    fn version(self) -> &'static str {
        match self {
            Self::Standard => TV_CLIENT_VERSION,
            Self::SamsungTizen => "5.20251120",
            Self::Legacy => "5.20260901",
        }
    }

    fn client_context(self, gl: &str) -> Value {
        let mut client = json!({
            "clientName": "TVHTML5",
            "clientVersion": self.version(),
            "userAgent": self.user_agent(),
            "hl": "en",
            "gl": gl,
        });
        if self == Self::SamsungTizen {
            client["deviceMake"] = json!("Samsung");
            client["deviceModel"] = json!("UKS9800");
            client["osName"] = json!("Tizen");
            client["osVersion"] = json!("2.4.0");
        }
        client
    }
}

#[test]
fn tizen_context_is_isolated_from_other_tv_profiles() {
    let client = TvProfile::SamsungTizen.client_context("ID");
    assert_eq!(client["clientName"], "TVHTML5");
    assert_eq!(client["clientVersion"], "5.20251120");
    assert_eq!(client["gl"], "ID");
    assert_eq!(client["deviceMake"], "Samsung");
    assert_eq!(client["deviceModel"], "UKS9800");
    assert_eq!(client["osName"], "Tizen");
    assert_eq!(client["osVersion"], "2.4.0");
    assert_eq!(client["userAgent"], TvProfile::SamsungTizen.user_agent());
    for profile in [TvProfile::Standard, TvProfile::Legacy] {
        let other = profile.client_context("ID");
        assert!(other.get("deviceModel").is_none());
        assert_ne!(other["userAgent"], client["userAgent"]);
    }
}

pub async fn player_tv(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
    visitor_data: &str,
    sts: u32,
    tv_bearer: Option<&str>,
) -> anyhow::Result<Value> {
    player_tv_profile(http, video_id, cfg, session, visitor_data, sts, tv_bearer, TvProfile::Standard).await
}

#[allow(clippy::too_many_arguments)]
async fn player_tv_profile(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
    visitor_data: &str,
    sts: u32,
    tv_bearer: Option<&str>,
    profile: TvProfile,
) -> anyhow::Result<Value> {
    let gl = if cfg.gl.is_empty() { "US" } else { cfg.gl.as_str() };
    let mut client = profile.client_context(gl);
    if tv_bearer.is_none() && !visitor_data.is_empty() {
        client["visitorData"] = json!(visitor_data);
    }
    let body = json!({
        "context": { "client": client },
        "videoId": video_id,
        "playbackContext": {
            "contentPlaybackContext": {
                "signatureTimestamp": sts,
            }
        },
        "contentCheckOk": true,
        "racyCheckOk": true,
    });
    let mut req = http
        .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
        .header("User-Agent", profile.user_agent())
        .header("X-YouTube-Client-Name", "7")
        .header("X-YouTube-Client-Version", profile.version())
        .header("Origin", ORIGIN)
        .timeout(Duration::from_secs(14))
        .json(&body);
    if let Some(tok) = tv_bearer.filter(|t| !t.is_empty()) {
        req = req.header("Authorization", format!("Bearer {tok}"));
    } else {
        req = req
            .header("X-Origin", ORIGIN)
            .header("Referer", format!("{ORIGIN}/tv"));
        if !visitor_data.is_empty() {
            req = req.header("X-Goog-Visitor-Id", visitor_data);
        }
        if let Some(s) = session {
            req = s.sign(req, ORIGIN);
            if s.delegated_session_id.as_deref().is_none_or(str::is_empty) {
                if let Some(page_id) = cfg
                    .delegated_session_id
                    .as_deref()
                    .filter(|p| !p.is_empty())
                {
                    req = req.header("X-Goog-PageId", page_id);
                }
            }
        } else {
            req = req.header("Cookie", CONSENT_COOKIE);
        }
    }
    let resp: Value = req.send().await?.error_for_status()?.json().await?;
    check_playability(&resp)?;
    Ok(resp)
}

#[allow(clippy::too_many_arguments)]
pub async fn player_web_with_ua(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
    visitor_data: &str,
    sts: u32,
    po_player: Option<&str>,
    user_agent: &str,
) -> anyhow::Result<Value> {
    let gl = if cfg.gl.is_empty() { "US" } else { cfg.gl.as_str() };
    let mut client = json!({
        "clientName": "WEB",
        "clientVersion": cfg.client_version,
        "platform": "DESKTOP",
        "userAgent": user_agent,
        "hl": "en",
        "gl": gl,
        "utcOffsetMinutes": local_utc_offset_minutes(),
        "mainAppWebInfo": {
            "graftUrl": format!("/watch?v={video_id}"),
        },
    });
    if !visitor_data.is_empty() {
        client["visitorData"] = json!(visitor_data);
    }
    let mut body = json!({
        "context": { "client": client },
        "videoId": video_id,
        "playbackContext": {
            "contentPlaybackContext": {
                "html5Preference": "HTML5_PREF_WANTS",
                "signatureTimestamp": sts,
            }
        },
        "contentCheckOk": true,
        "racyCheckOk": true,
    });
    if let Some(pot) = po_player.filter(|p| !p.is_empty()) {
        body["serviceIntegrityDimensions"] = json!({ "poToken": pot });
    }
    let mut req = http
        .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
        .header("User-Agent", user_agent)
        .header("X-YouTube-Client-Name", "1")
        .header("X-YouTube-Client-Version", &cfg.client_version)
        .header("Origin", ORIGIN)
        .header("X-Origin", ORIGIN)
        .header("Referer", format!("{ORIGIN}/watch?v={video_id}"))
        .timeout(Duration::from_secs(10))
        .json(&body);
    if !visitor_data.is_empty() {
        req = req.header("X-Goog-Visitor-Id", visitor_data);
    }
    if let Some(s) = session {
        req = s.sign(req, ORIGIN);
        if s.delegated_session_id.as_deref().is_none_or(str::is_empty) {
            if let Some(page_id) = cfg
                .delegated_session_id
                .as_deref()
                .filter(|p| !p.is_empty())
            {
                req = req.header("X-Goog-PageId", page_id);
            }
        }
    } else {
        req = req.header("Cookie", CONSENT_COOKIE);
    }
    let resp: Value = req.send().await?.error_for_status()?.json().await?;
    check_playability(&resp)?;
    Ok(resp)
}

pub(super) fn is_noclen_live_tail(f: &Value, url: &str) -> bool {
    let has_clen = f["contentLength"]
        .as_str()
        .and_then(|s| s.parse::<u64>().ok())
        .or_else(|| f["contentLength"].as_u64())
        .is_some_and(|n| n > 0);
    !has_clen
        && (url.contains("noclen=1")
            || (url.contains("yt_live_broadcast") && url.contains("&live=1")))
}

pub(super) fn max_format_video_height(v: &Value, bucket: &str) -> u32 {
    v["streamingData"][bucket]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|f| {
                    f["mimeType"]
                        .as_str()
                        .is_some_and(|m| m.starts_with("video/"))
                        && f["url"]
                            .as_str()
                            .is_some_and(|u| !is_noclen_live_tail(f, u))
                })
                .filter_map(|f| {
                    let h = f["height"].as_u64()? as u32;
                    let w = f["width"].as_u64().unwrap_or(0) as u32;
                    Some(if w > 0 && h > 0 { w.min(h) } else { h })
                })
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0)
}

/// Rank InnerTube player responses so HLS-capable manifests (full-length, no 1 MiB cap) > HD adaptive (>360p) > SD adaptive > muxed-only.
pub(super) fn player_response_score(v: &Value) -> (u8, u32) {
    let is_live = v["videoDetails"]["isLive"].as_bool().unwrap_or(false);
    let has_hls = v["streamingData"]["hlsManifestUrl"]
        .as_str()
        .is_some_and(|s| !s.is_empty());
    let adaptive_h = max_format_video_height(v, "adaptiveFormats");
    let muxed_h = max_format_video_height(v, "formats");
    if is_live {
        if has_hls {
            return (5, adaptive_h.max(muxed_h));
        }
        if adaptive_h > 0 {
            return (3, adaptive_h);
        }
        return (u8::from(muxed_h > 0), muxed_h);
    }
    if has_hls {
        (5, adaptive_h.max(muxed_h))
    } else if adaptive_h > 360 {
        (4, adaptive_h)
    } else if adaptive_h > 0 {
        (2, adaptive_h)
    } else if muxed_h > 0 {
        (1, muxed_h)
    } else {
        (0, 0)
    }
}

#[cfg(test)]
pub(super) fn has_adaptive_video_url(v: &Value) -> bool {
    v["streamingData"]["adaptiveFormats"]
        .as_array()
        .is_some_and(|a| {
            a.iter().any(|f| {
                f["mimeType"]
                    .as_str()
                    .is_some_and(|m| m.starts_with("video/"))
                    && f["url"]
                        .as_str()
                        .is_some_and(|u| !is_noclen_live_tail(f, u))
            })
        })
}

#[cfg(test)]
pub(super) fn has_playable_url(v: &Value) -> bool {
    let has_adaptive = v["streamingData"]["adaptiveFormats"]
        .as_array()
        .is_some_and(|a| {
            a.iter().any(|f| {
                f["url"]
                    .as_str()
                    .is_some_and(|u| !is_noclen_live_tail(f, u))
            })
        });
    let has_hls = v["streamingData"]["hlsManifestUrl"].is_string();
    has_adaptive || has_hls
}

#[cfg(test)]
pub(super) fn is_preferred_player_response(v: &Value) -> bool {
    let is_live = v["videoDetails"]["isLive"].as_bool().unwrap_or(false);
    if is_live {
        has_playable_url(v)
    } else {
        has_adaptive_video_url(v)
    }
}

pub async fn player_visionos(
    http: &reqwest::Client,
    video_id: &str,
    visitor_data: Option<&str>,
    gl: &str,
    po_player: Option<&str>,
) -> anyhow::Result<Value> {
    let mut client = json!({
        "clientName": "VISIONOS",
        "clientVersion": "1.02",
        "deviceMake": "Apple",
        "deviceModel": "RealityDevice17,1",
        "userAgent": VISIONOS_UA,
        "osName": "visionOS",
        "osVersion": "26.5.23O471",
        "hl": "en",
        "gl": gl,
    });
    if let Some(vd) = visitor_data.filter(|v| !v.is_empty()) {
        client["visitorData"] = json!(vd);
    }
    let mut body = json!({
        "context": { "client": client },
        "videoId": video_id,
        "contentCheckOk": true,
        "racyCheckOk": true,
    });
    if let Some(pot) = po_player.filter(|p| !p.is_empty()) {
        body["serviceIntegrityDimensions"] = json!({ "poToken": pot });
    }
    let mut req = http
        .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
        .header("User-Agent", VISIONOS_UA)
        .header("X-YouTube-Client-Name", "101")
        .header("X-YouTube-Client-Version", "1.02")
        .header("Origin", ORIGIN)
        .timeout(Duration::from_secs(14))
        .json(&body);
    if let Some(vd) = visitor_data.filter(|v| !v.is_empty()) {
        req = req.header("X-Goog-Visitor-Id", vd);
    }
    let resp: Value = req.send().await?.error_for_status()?.json().await?;
    check_playability(&resp)?;
    Ok(resp)
}

pub(super) async fn player_android_vr(
    http: &reqwest::Client,
    video_id: &str,
    visitor_data: Option<&str>,
    gl: &str,
    po_player: Option<&str>,
) -> anyhow::Result<Value> {
    const VERSION: &str = "1.73.21";
    let mut client = json!({
        "clientName": "ANDROID_VR",
        "clientVersion": VERSION,
        "deviceMake": "Pico",
        "deviceModel": "A8110",
        "osName": "Android",
        "osVersion": "10",
        "androidSdkVersion": 29,
        "hl": "en",
        "gl": gl,
    });
    if let Some(vd) = visitor_data.filter(|v| !v.is_empty()) {
        client["visitorData"] = json!(vd);
    }
    let mut body = json!({
        "context": { "client": client },
        "videoId": video_id,
        "contentCheckOk": true,
        "racyCheckOk": true,
    });
    if let Some(pot) = po_player.filter(|p| !p.is_empty()) {
        body["serviceIntegrityDimensions"] = json!({ "poToken": pot });
    }
    let mut req = http
        .post("https://youtubei.googleapis.com/youtubei/v1/player?prettyPrint=false")
        .header("User-Agent", ANDROID_VR_UA)
        .header("X-YouTube-Client-Name", "28")
        .header("X-YouTube-Client-Version", VERSION)
        .timeout(Duration::from_secs(14))
        .json(&body);
    if let Some(vd) = visitor_data.filter(|v| !v.is_empty()) {
        req = req.header("X-Goog-Visitor-Id", vd);
    }
    let resp: Value = req.send().await?.error_for_status()?.json().await?;
    check_playability(&resp)?;
    Ok(resp)
}

pub(super) fn check_playability(resp: &Value) -> anyhow::Result<()> {
    let status = &resp["playabilityStatus"];
    if status["status"] != "OK" {
        let code = status["status"].as_str().unwrap_or("UNPLAYABLE");
        let reason = status["reason"].as_str().unwrap_or("Stream unavailable");
        anyhow::bail!("{code}: {reason}");
    }
    Ok(())
}

pub(super) fn parse_comments_count_text(next: &Value) -> String {
    // 1. Engagement panel header ("engagement-panel-comments-section" -> contextualInfo e.g. "1.2K")
    if let Some(panels) = next["engagementPanels"].as_array() {
        for p in panels {
            let renderer = &p["engagementPanelSectionListRenderer"];
            let id = renderer["panelIdentifier"].as_str().unwrap_or("");
            let target = renderer["targetId"].as_str().unwrap_or("");
            if id.contains("comment") || target.contains("comment") {
                let hdr = &renderer["header"]["engagementPanelTitleHeaderRenderer"];
                if let Some(c) = text(&hdr["contextualInfo"]).filter(|s| !s.is_empty()) {
                    return c;
                }
            }
        }
    }
    // 2. Entry point header inside watch results (commentsEntryPointHeaderRenderer.commentCount)
    if let Some(contents) =
        next["contents"]["twoColumnWatchNextResults"]["results"]["results"]["contents"].as_array()
    {
        for item in contents {
            if let Some(c) = text(&item["commentsEntryPointHeaderRenderer"]["commentCount"])
                .filter(|s| !s.is_empty())
            {
                return c;
            }
            if let Some(arr) = item["itemSectionRenderer"]["contents"].as_array() {
                for entry in arr {
                    if let Some(c) = text(&entry["commentsEntryPointHeaderRenderer"]["commentCount"])
                        .filter(|s| !s.is_empty())
                    {
                        return c;
                    }
                    if let Some(raw) = text(&entry["commentsHeaderRenderer"]["countText"])
                        .filter(|s| !s.is_empty())
                    {
                        if let Some(tok) = raw.split_whitespace().next() {
                            if tok.chars().any(|ch| ch.is_ascii_digit()) {
                                return tok.to_owned();
                            }
                        }
                    }
                }
            }
        }
    }
    String::new()
}

pub(super) fn parse_next_metadata(
    next: &Value,
    current_id: &str,
) -> (
    String,
    String,
    String,
    bool,
    bool,
    bool,
    ChannelNotificationParams,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Vec<VideoItem>,
    Vec<FeedChip>,
    Option<String>,
    bool,
) {
    let contents = &next["contents"]["twoColumnWatchNextResults"]["results"]["results"]["contents"];
    let mut views_text = String::new();
    let mut published_text = String::new();
    let mut likes_text = String::new();
    let mut is_liked = false;
    let mut is_disliked = false;
    let mut is_subscribed = false;
    let mut notifications = ChannelNotificationParams::default();
    let mut subscribers_text = String::new();
    let mut avatar_url = None;
    let mut comments_token = None;
    let mut is_members_only = false;

    if let Some(arr) = contents.as_array() {
        for item in arr {
            let p = &item["videoPrimaryInfoRenderer"];
            if p.is_object() {
                if !is_members_only {
                    is_members_only = detect_video_badges(&p["badges"]).1;
                }
                if let Some(v) = text(&p["viewCount"]["videoViewCountRenderer"]["shortViewCountText"])
                    .or_else(|| text(&p["viewCount"]["videoViewCountRenderer"]["viewCount"]))
                {
                    views_text = v;
                }
                if let Some(d) = text(&p["dateText"]) {
                    published_text = d;
                }
                let mut like_status_entity_key: Option<String> = None;
                if let Some(btns) = p["videoActions"]["menuRenderer"]["topLevelButtons"].as_array() {
                    for b in btns {
                        let seg = &b["segmentedLikeDislikeButtonViewModel"];
                        if seg.is_object() {
                            let like_vm = &seg["likeButtonViewModel"]["likeButtonViewModel"];
                            if let Some(k) = like_vm["likeStatusEntityKey"]
                                .as_str()
                                .or_else(|| seg["likeStatusEntityKey"].as_str())
                            {
                                like_status_entity_key = Some(k.to_owned());
                            }
                            let like_toggle =
                                &like_vm["toggleButtonViewModel"]["toggleButtonViewModel"];
                            if let Some(t) =
                                like_toggle["defaultButtonViewModel"]["buttonViewModel"]["title"]
                                    .as_str()
                            {
                                likes_text = t.to_owned();
                            }
                            if let Some(toggled) = like_toggle["isToggled"].as_bool() {
                                is_liked = toggled;
                            }
                            let dislike_vm = &seg["dislikeButtonViewModel"]["dislikeButtonViewModel"];
                            if like_status_entity_key.is_none() {
                                if let Some(k) = dislike_vm["likeStatusEntityKey"].as_str() {
                                    like_status_entity_key = Some(k.to_owned());
                                }
                            }
                            let dislike_toggle =
                                &dislike_vm["toggleButtonViewModel"]["toggleButtonViewModel"];
                            if let Some(toggled) = dislike_toggle["isToggled"].as_bool() {
                                is_disliked = toggled;
                            }
                            // Also check inline likeStatusEntity if present directly on the view model
                            if let Some(status) = like_vm["likeStatusEntity"]["likeStatus"]
                                .as_str()
                                .or_else(|| seg["likeStatusEntity"]["likeStatus"].as_str())
                            {
                                match status {
                                    "LIKE" => {
                                        is_liked = true;
                                        is_disliked = false;
                                    }
                                    "DISLIKE" => {
                                        is_liked = false;
                                        is_disliked = true;
                                    }
                                    "INDIFFERENT" => {
                                        is_liked = false;
                                        is_disliked = false;
                                    }
                                    _ => {}
                                }
                            }
                        }
                        let legacy_seg = &b["segmentedLikeDislikeButtonRenderer"];
                        if legacy_seg.is_object() {
                            let lt = &legacy_seg["likeButton"]["toggleButtonRenderer"];
                            if likes_text.is_empty() {
                                if let Some(t) = text(&lt["defaultText"]) {
                                    likes_text = t;
                                }
                            }
                            if let Some(toggled) = lt["isToggled"].as_bool() {
                                is_liked = toggled;
                            }
                            let dt = &legacy_seg["dislikeButton"]["toggleButtonRenderer"];
                            if let Some(toggled) = dt["isToggled"].as_bool() {
                                is_disliked = toggled;
                            }
                        }
                    }
                }
                // InnerTube /next stores authoritative user like state in frameworkUpdates mutations
                if let Some(mutations) =
                    next["frameworkUpdates"]["entityBatchUpdate"]["mutations"].as_array()
                {
                    let mut statuses = mutations.iter().filter_map(|m| {
                        let status = m["payload"]["likeStatusEntity"]["likeStatus"].as_str()?;
                        Some((m["entityKey"].as_str(), status))
                    });
                    let status = match like_status_entity_key.as_deref() {
                        Some(key) => statuses
                            .find(|(entity, _)| *entity == Some(key))
                            .map(|(_, status)| status),
                        None => {
                            // Older responses omit the button's key. Use a status only
                            // when the response contains a single candidate.
                            let first = statuses.next().map(|(_, s)| s);
                            first.filter(|_| statuses.next().is_none())
                        }
                    };
                    if let Some(status) = status {
                        match status {
                            "LIKE" => {
                                is_liked = true;
                                is_disliked = false;
                            }
                            "DISLIKE" => {
                                is_liked = false;
                                is_disliked = true;
                            }
                            "INDIFFERENT" => {
                                is_liked = false;
                                is_disliked = false;
                            }
                            _ => {}
                        }
                    }
                }
            }
            let s = &item["videoSecondaryInfoRenderer"];
            if s.is_object() {
                let owner = &s["owner"]["videoOwnerRenderer"];
                if let Some(sub) = text(&owner["subscriberCountText"]) {
                    subscribers_text = sub;
                }
                if let Some(url) = owner["thumbnail"]["thumbnails"]
                    .as_array()
                    .and_then(|a| a.first())
                    .and_then(|t| t["url"].as_str())
                    .map(normalize_url)
                    .or_else(|| find_first_thumb_url(&s["owner"]))
                {
                    avatar_url = Some(url);
                }
                if let Some(subbed) = s["subscribeButton"]["subscribeButtonRenderer"]["subscribed"].as_bool() {
                    is_subscribed = subbed;
                }
                notifications = parse_channel_notification_params(&s["subscribeButton"]);
            }
            let sec = &item["itemSectionRenderer"];
            if sec.is_object()
                && (sec["sectionIdentifier"] == "comment-item-section"
                    || sec["targetId"] == "comments-section")
            {
                if let Some(tok) = sec["contents"]
                    .as_array()
                    .and_then(|c| c.first())
                    .and_then(|x| {
                        x["continuationItemRenderer"]["continuationEndpoint"]
                            ["continuationCommand"]["token"]
                            .as_str()
                    })
                {
                    comments_token = Some(tok.to_owned());
                }
            }
        }
    }

    let live_chat_token = next["contents"]["twoColumnWatchNextResults"]["conversationBar"]
        ["liveChatRenderer"]["continuations"]
        .as_array()
        .and_then(|arr| {
            arr.iter().find_map(|c| {
                c["reloadContinuationData"]["continuation"]
                    .as_str()
                    .or_else(|| c["invalidationContinuationData"]["continuation"].as_str())
                    .or_else(|| c["timedContinuationData"]["continuation"].as_str())
            })
        })
        .map(str::to_owned);

    let mut related = Vec::new();
    let mut seen = HashSet::new();
    seen.insert(current_id.to_owned());
    let sec = &next["contents"]["twoColumnWatchNextResults"]["secondaryResults"];
    collect_videos(sec, &mut related, &mut seen);
    let related_chips = collect_chips(sec);
    let related_continuation = find_continuation_item_token(sec);

    (
        views_text,
        published_text,
        likes_text,
        is_liked,
        is_disliked,
        is_subscribed,
        notifications,
        subscribers_text,
        avatar_url,
        comments_token,
        live_chat_token,
        related,
        related_chips,
        related_continuation,
        is_members_only,
    )
}

#[allow(clippy::too_many_arguments)]
pub async fn resolve_related_chip_fallback(
    http: &reqwest::Client,
    cfg: &WebConfig,
    session: Option<&Session>,
    video_id: &str,
    mode: UpNextFilterMode,
    channel_name: &str,
    video_title: &str,
    base_related: &[VideoItem],
    home_fallback: &[VideoItem],
) -> Vec<VideoItem> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    seen.insert(video_id.to_owned());

    fn push_unique(
        out: &mut Vec<VideoItem>,
        seen: &mut HashSet<String>,
        list: &[VideoItem],
    ) {
        for it in list {
            if !it.id.is_empty() && it.playlist_browse_id.is_none() && seen.insert(it.id.clone()) {
                out.push(it.clone());
            }
        }
    }

    match mode {
        UpNextFilterMode::All => {
            push_unique(&mut out, &mut seen, base_related);
        }
        UpNextFilterMode::FromChannel => {
            let ch_low = channel_name.trim().to_ascii_lowercase();
            let matching: Vec<VideoItem> = base_related
                .iter()
                .filter(|it| {
                    !ch_low.is_empty() && it.channel.trim().to_ascii_lowercase() == ch_low
                })
                .cloned()
                .collect();
            push_unique(&mut out, &mut seen, &matching);
            if out.len() < 8 && !channel_name.trim().is_empty() {
                if let Ok(page) = search(
                    http,
                    channel_name,
                    encode_search_params(SearchFilter::default()).as_deref(),
                    None,
                    cfg,
                    session,
                )
                .await
                {
                    let exact: Vec<VideoItem> = page
                        .items
                        .iter()
                        .filter(|it| it.channel.trim().to_ascii_lowercase() == ch_low)
                        .cloned()
                        .collect();
                    push_unique(&mut out, &mut seen, &exact);
                    if out.len() < 5 {
                        push_unique(&mut out, &mut seen, &page.items);
                    }
                }
            }
            if out.is_empty() {
                push_unique(&mut out, &mut seen, base_related);
            }
        }
        UpNextFilterMode::Related => {
            // Keep YouTube's order on ties and preserve watch metadata on duplicates.
            push_unique(&mut out, &mut seen, base_related);
            let query = extract_related_topic_query(video_title, channel_name);
            if !query.is_empty() {
                if let Ok(page) = search(
                    http,
                    &query,
                    encode_search_params(SearchFilter::default()).as_deref(),
                    None,
                    cfg,
                    session,
                )
                .await
                {
                    push_unique(&mut out, &mut seen, &page.items);
                }
            }
        }
        UpNextFilterMode::ForYou => {
            push_unique(&mut out, &mut seen, home_fallback);
            push_unique(&mut out, &mut seen, base_related);
        }
    }
    out
}
