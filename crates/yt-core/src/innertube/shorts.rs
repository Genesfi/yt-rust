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
    StoryboardSpec, TranscriptCue, VideoFormat, VideoItem, WatchData,
};

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::parsers::*;
pub async fn shorts_feed(
    http: &reqwest::Client,
    cfg: &WebConfig,
    session: Option<&Session>,
    mode: crate::model::ShortsFeedMode,
) -> anyhow::Result<(Vec<VideoItem>, Option<String>)> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut continuation: Option<String> = None;

    match mode {
        crate::model::ShortsFeedMode::Recommended => {
            // 1. Single fast seedless reel_watch_sequence request (returns initial Short + continuation
            //    immediately so Watch + next-batch LoadShortsQueue run in parallel without blocking on Home).
            if let Ok((seq, cont)) =
                fetch_shorts_sequence_impl(http, None, None, cfg, session, false).await
            {
                if cont.is_some() {
                    continuation = cont;
                }
                for it in seq {
                    if seen.insert(it.id.clone()) {
                        out.push(it);
                    }
                }
            }
            if !out.is_empty() {
                return Ok((out, continuation));
            }
            // 2. Fallback only when seedless sequence returned nothing
            if let Some(sess) = session {
                if let Ok(home) = home_feed(http, None, None, cfg, Some(sess)).await {
                    for it in home.items {
                        if it.is_short() && seen.insert(it.id.clone()) {
                            out.push(it);
                        }
                    }
                }
            }
            if out.len() < 12 {
                if let Ok(sp) = search(http, "#shorts", None, None, cfg, session).await {
                    for mut it in sp.items {
                        let short_dur = parse_timestamp(&it.duration_text)
                            .is_some_and(|secs| secs > 0.0 && secs <= 180.0);
                        let is_real_short = it.is_short()
                            || (short_dur && it.title.to_ascii_lowercase().contains("#short"));
                        if is_real_short && seen.insert(it.id.clone()) {
                            it.duration_text = "Short".to_owned();
                            out.push(it);
                        }
                    }
                }
            }
            if continuation.is_none() {
                if let Some(seed_id) = out.first().map(|s| s.id.clone()) {
                    if let Ok((seq, cont)) =
                        fetch_shorts_sequence(http, Some(&seed_id), None, cfg, session).await
                    {
                        continuation = cont;
                        for it in seq {
                            if seen.insert(it.id.clone()) {
                                out.push(it);
                            }
                        }
                    }
                }
            }
        }
        crate::model::ShortsFeedMode::Subscriptions => {
            // 1. Prioritize Shorts from Subscriptions + Home concurrently when signed in; when signed out, use native seedless reel sequence
            if let Some(sess) = session {
                let (subs_res, home_res) = tokio::join!(
                    subscriptions_feed(http, None, cfg, sess),
                    home_feed(http, None, None, cfg, Some(sess)),
                );
                if let Ok(subs) = subs_res {
                    for mut it in subs.items {
                        if it.is_short() && seen.insert(it.id.clone()) {
                            if is_recent_publish_text(&it.published_text) {
                                it.is_new = true;
                            }
                            out.push(it);
                        }
                    }
                }
                if let Ok(home) = home_res {
                    for it in home.items {
                        if it.is_short() && seen.insert(it.id.clone()) {
                            out.push(it);
                        }
                    }
                }
            } else if let Ok((seq, cont)) =
                fetch_shorts_sequence_impl(http, None, None, cfg, None, false).await
            {
                if cont.is_some() {
                    continuation = cont;
                }
                for it in seq {
                    if seen.insert(it.id.clone()) {
                        out.push(it);
                    }
                }
            }
            // 2. Supplement via Shorts search / #shorts query so dedicated Shorts tab is always populated
            if out.len() < 16 {
                if let Ok(sp) = search(http, "#shorts", None, None, cfg, session).await {
                    for mut it in sp.items {
                        let short_dur = parse_timestamp(&it.duration_text)
                            .is_some_and(|secs| secs > 0.0 && secs <= 180.0);
                        let is_real_short = it.is_short()
                            || (short_dur && it.title.to_ascii_lowercase().contains("#short"));
                        if is_real_short && seen.insert(it.id.clone()) {
                            it.duration_text = "Short".to_owned();
                            out.push(it);
                        }
                    }
                }
            }
            if continuation.is_none() {
                if let Some(first_id) = out.first().map(|s| s.id.clone()) {
                    if let Ok((seq, cont)) =
                        fetch_shorts_sequence(http, Some(&first_id), None, cfg, session).await
                    {
                        continuation = cont;
                        for it in seq {
                            if seen.insert(it.id.clone()) {
                                out.push(it);
                            }
                        }
                    }
                }
            }
        }
    }
    Ok((out, continuation))
}

fn is_shorts_sequence_ad_entry(entry: &Value) -> bool {
    if entry.as_object().is_some_and(is_ad_container) {
        return true;
    }
    if entry["command"].as_object().is_some_and(is_ad_container) {
        return true;
    }
    if entry["isAd"].as_bool() == Some(true)
        || entry.get("adSlotLoggingData").is_some()
        || entry.get("adLayoutLoggingData").is_some()
    {
        return true;
    }
    is_shorts_ad_endpoint(&entry["command"]["reelWatchEndpoint"])
}

pub(super) fn parse_shorts_sequence_response(
    v: &Value,
    seen: &mut HashSet<String>,
    out: &mut Vec<VideoItem>,
) -> Option<String> {
    if let Some(entries) = v["entries"]
        .as_array()
        .or_else(|| v["reelWatchSequenceResponse"]["entries"].as_array())
    {
        for e in entries {
            if is_shorts_sequence_ad_entry(e) {
                continue;
            }
            let ep = &e["command"]["reelWatchEndpoint"];
            let Some(vid) = ep["videoId"].as_str() else {
                continue;
            };
            if vid.len() != 11 || !seen.insert(vid.to_owned()) {
                continue;
            }
            let thumb = pick_thumb(&ep["thumbnail"]["thumbnails"], vid);
            let hdr = &ep["overlay"]["reelPlayerOverlayRenderer"]["reelPlayerHeaderSupportedRenderers"]["reelPlayerHeaderRenderer"];
            let prefetch_player = &ep["unserializedPrefetchData"]["playerResponse"];
            let prefetch_details = &prefetch_player["videoDetails"];
            let title = text(&hdr["reelTitleText"])
                .or_else(|| {
                    text(&ep["overlay"]["reelPlayerOverlayRenderer"]["metapanel"]["reelMetapanelViewModel"]["metadataItems"][0]["reelTitleViewModel"]["title"])
                })
                .or_else(|| {
                    prefetch_details["title"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                })
                .or_else(|| {
                    text(&prefetch_player["microformat"]["playerMicroformatRenderer"]["title"])
                })
                .unwrap_or_else(|| format!("Short {vid}"));
            let channel = text(&hdr["channelTitleText"])
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    prefetch_details["author"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                })
                .unwrap_or_default();
            let channel_id = hdr["channelNavigationEndpoint"]["browseEndpoint"]["browseId"]
                .as_str()
                .filter(|s| s.starts_with("UC"))
                .or_else(|| {
                    prefetch_details["channelId"]
                        .as_str()
                        .filter(|s| s.starts_with("UC"))
                })
                .map(str::to_owned);
            out.push(VideoItem {
                id: vid.to_owned(),
                title,
                channel,
                channel_id,
                channel_avatar_url: None,
                views_text: String::new(),
                published_text: String::new(),
                duration_text: "Short".to_owned(),
                thumbnail_url: thumb,
                is_live: false,
                watched_percent: None,
                resume_secs: None,
                playlist_browse_id: None,
                mix_playlist_id: None,
                playlist_set_video_id: None,
                is_new: false,
                is_members_only: false,
                ..Default::default()
            });
        }
    }
    v["continuationEndpoint"]["continuationCommand"]["token"]
        .as_str()
        .or_else(|| v["continuation"].as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

pub async fn fetch_shorts_sequence(
    http: &reqwest::Client,
    seed_video_id: Option<&str>,
    continuation: Option<&str>,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<(Vec<VideoItem>, Option<String>)> {
    fetch_shorts_sequence_impl(http, seed_video_id, continuation, cfg, session, true).await
}

pub(super) async fn fetch_shorts_sequence_impl(
    http: &reqwest::Client,
    seed_video_id: Option<&str>,
    continuation: Option<&str>,
    cfg: &WebConfig,
    session: Option<&Session>,
    follow_if_short: bool,
) -> anyhow::Result<(Vec<VideoItem>, Option<String>)> {
    let has_continuation = continuation.is_some_and(|s| !s.is_empty());
    let body = if let Some(tok) = continuation.filter(|s| !s.is_empty()) {
        json!({ "continuation": tok })
    } else if let Some(seed) = seed_video_id.filter(|s| !s.is_empty()) {
        json!({
            "seedVideoId": seed,
            "sequenceParams": SHORTS_SEQUENCE_PARAMS,
        })
    } else {
        json!({
            "inputType": "REEL_WATCH_INPUT_TYPE_SEEDLESS",
            "sequenceParams": SHORTS_SEQUENCE_PARAMS,
        })
    };
    let v = post_web(http, "reel/reel_watch_sequence", body, cfg, session).await?;
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    if let Some(seed) = seed_video_id {
        seen.insert(seed.to_owned());
    }
    let mut next_cont = parse_shorts_sequence_response(&v, &mut seen, &mut out);

    // Initial seedless/seeded reel_watch_sequence responses return only 1 seed Short plus
    // a continuation token; also follow up to 2 hops when an all-ad batch leaves `out` empty.
    let mut hops = 0u8;
    while next_cont.is_some()
        && hops < 2
        && (out.is_empty() || (follow_if_short && !has_continuation && out.len() < 4))
    {
        let Some(tok) = next_cont.clone() else {
            break;
        };
        hops += 1;
        match post_web(
            http,
            "reel/reel_watch_sequence",
            json!({ "continuation": tok }),
            cfg,
            session,
        )
        .await
        {
            Ok(v2) => {
                let next2 = parse_shorts_sequence_response(&v2, &mut seen, &mut out);
                if next2.as_deref() == Some(tok.as_str()) {
                    next_cont = None;
                    break;
                }
                next_cont = next2;
            }
            Err(_) => break,
        }
    }

    Ok((out, next_cont))
}
