#[allow(unused_imports)]
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use crate::auth::{Session, TvAuth};
use crate::innertube::{self, WebConfig};
use crate::model::{ChannelNotificationParams, PoTokenMode, PreferredQuality, VideoFormat, WatchData};
use crate::potoken::PoTokenClient;
use crate::proxy::StreamProxy;
use crate::ytdlp;

use super::types::Response;

pub(super) const PARTIAL_REPLAY_SOURCE_SUFFIX: &str = " (partial replay)";

/// Populates or upgrades `data.video_formats` from `data.hls_url` when live, when no direct
/// video formats were returned, or when direct formats are capped at <=360p (e.g. progressive
/// `itag 18` alongside an HD VisionOS/Safari HLS master manifest).
pub(super) async fn populate_hls_variants_if_needed(
    http: &reqwest::Client,
    data: &mut WatchData,
    ua: &str,
) -> bool {
    let Some(hls) = data.hls_url.as_deref() else {
        return false;
    };
    let cur_max_h = max_watch_height(data);
    let cur_tiers: std::collections::HashSet<u32> = data
        .video_formats
        .iter()
        .map(|f| f.quality_class())
        .collect();
    // Always inspect HLS when we have fewer than 6 resolution tiers or are below 4K,
    // so 2160p 4K / 1440p HD / 480p / 240p / 144p are never hidden behind a 3-format fallback.
    if !data.is_live && cur_tiers.len() >= 6 && cur_max_h >= 2160 {
        return false;
    }
    let (fmts, audio) = innertube::fetch_hls_variants_with_ua(
        &crate::proxy::client_for_url(http, hls),
        hls,
        ua,
    )
    .await;
    let hls_max_h = fmts.iter().map(|f| f.quality_class()).max().unwrap_or(0);
    let hls_tiers: std::collections::HashSet<u32> =
        fmts.iter().map(|f| f.quality_class()).collect();
    let hls_only_dubbed_muxed = audio.is_empty()
        && !fmts.is_empty()
        && fmts
            .iter()
            .all(|f| f.has_audio && innertube::url_is_dubbed_audio(&f.url));
    let upgraded = !fmts.is_empty()
        && !(hls_only_dubbed_muxed && !data.video_formats.is_empty())
        && (data.is_live
            || data.video_formats.is_empty()
            || hls_max_h > cur_max_h
            || hls_tiers.len() > cur_tiers.len());
    if upgraded {
        data.video_formats = fmts;
    }
    if (data.is_live
        || data.audio_tracks.is_empty()
        || data.video_formats.is_empty()
        || (upgraded
            && data.video_formats.iter().any(|f| !f.has_audio)
            && audio.len() >= data.audio_tracks.len()))
        && !audio.is_empty()
    {
        data.audio_url = audio.first().map(|t| t.url.clone());
        data.audio_content_length = 0;
        data.audio_tracks = audio;
    }
    upgraded
}

pub(super) fn apply_ytdlp_streams(
    data: &mut WatchData,
    yt: ytdlp::YtdlpStreams,
    quality: PreferredQuality,
    proxy: Option<&StreamProxy>,
    prefetch_blocks: usize,
) -> (String, Option<String>, Option<usize>, String) {
    let ua = yt.user_agent.as_deref().unwrap_or("");
    let wrap_yt = |url: &str, len: u64| -> String {
        let is_hls = url.contains(".m3u8") || url.contains("/manifest/hls");
        match proxy {
            Some(p) if !is_hls => {
                if prefetch_blocks > 0 {
                    p.register_prefetch_blocks_with_ua(url, len, ua, prefetch_blocks)
                } else {
                    p.register_with_ua(url, len, ua)
                }
            }
            _ => url.to_owned(),
        }
    };
    if !yt.video_formats.is_empty() {
        data.video_formats = yt.video_formats;
    }
    if !yt.audio_tracks.is_empty() {
        data.audio_tracks = yt.audio_tracks;
    }
    if yt.audio_url.is_some() {
        data.audio_url = yt.audio_url.clone();
        data.audio_content_length = yt.audio_content_length;
    }
    if yt.hls_url.is_some() {
        data.hls_url = yt.hls_url.clone();
    }
    if let Some(live) = yt.is_live {
        data.is_live = live;
    }
    if data.is_live {
        if let Some(hls) = data.hls_url.clone() {
            let hint_idx = if quality != PreferredQuality::Best4K {
                pick_format_index(&data.video_formats, quality.max_height())
            } else {
                None
            };
            let source = yt.origins.selected(&data.id, &hls, None);
            let proxied = proxy
                .map(|p| p.register_hls(&hls, quality.max_height(), true))
                .unwrap_or(hls);
            return (proxied, None, hint_idx, source);
        }
    }
    let fmt_idx = pick_format_index_for_duration(
        &data.video_formats,
        quality.max_height(),
        data.duration_secs,
    );
    // Use the actual app selection, not yt-dlp's requested_formats or a local proxy URL.
    let (raw_video, raw_audio) = match fmt_idx {
        Some(idx) => {
            let fmt = &data.video_formats[idx];
            let audio = if fmt.has_audio { None } else { data.audio_url.as_deref() };
            (fmt.url.as_str(), audio)
        }
        None => (yt.video_url.as_str(), yt.audio_url.as_deref()),
    };
    let source = yt.origins.selected(&data.id, raw_video, raw_audio);
    let (v_url, a_url) = if let Some(idx) = fmt_idx {
        let fmt = &data.video_formats[idx];
        let v = wrap_yt(&fmt.url, fmt.content_length);
        let a = if fmt.has_audio {
            None
        } else {
            data.audio_url
                .as_deref()
                .map(|u| wrap_yt(u, data.audio_content_length))
        };
        (v, a)
    } else if yt.video_url.contains(".m3u8") || yt.video_url.contains("/manifest/hls") {
        let a = yt
            .audio_url
            .as_deref()
            .map(|u| wrap_yt(u, yt.audio_content_length));
        (yt.video_url, a)
    } else {
        (
            wrap_yt(&yt.video_url, yt.video_content_length),
            yt.audio_url
                .as_deref()
                .map(|u| wrap_yt(u, yt.audio_content_length)),
        )
    };
    (v_url, a_url, fmt_idx, source)
}

pub(super) async fn anon_visitor_data(
    http: &reqwest::Client,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> String {
    if session.is_none() {
        if let Some(v) = cfg.visitor_data.as_deref().filter(|s| !s.is_empty()) {
            return v.to_owned();
        }
    }
    static CACHED: tokio::sync::Mutex<Option<(String, std::time::Instant)>> =
        tokio::sync::Mutex::const_new(None);
    {
        let g = CACHED.lock().await;
        if let Some((v, at)) = g.as_ref() {
            if at.elapsed() < std::time::Duration::from_secs(30 * 60) && !v.is_empty() {
                return v.clone();
            }
        }
    }
    let vd = innertube::fetch_web_config(http, None)
        .await
        .visitor_data
        .filter(|s| !s.is_empty())
        .or_else(|| cfg.visitor_data.clone())
        .unwrap_or_default();
    if !vd.is_empty() {
        *CACHED.lock().await = Some((vd.clone(), std::time::Instant::now()));
    }
    vd
}

pub(super) async fn mint_po_tokens_if_needed(
    http: &reqwest::Client,
    cfg: &WebConfig,
    session: Option<&Session>,
    potoken: &PoTokenClient,
    video_id: &str,
) -> Option<(String, crate::potoken::PoTokens)> {
    let vd = anon_visitor_data(http, cfg, session).await;
    if vd.is_empty() {
        log::warn!("potoken: visitor_data unavailable, skipping mint");
        return None;
    }
    match potoken.mint(&vd, video_id).await {
        Ok(toks) => {
            log::info!("potoken: minted anon BotGuard PO tokens for {video_id}");
            Some((vd, toks))
        }
        Err(e) => {
            log::warn!("potoken: anon mint failed for {video_id}: {e:#}");
            None
        }
    }
}

pub(super) async fn mint_auth_po_tokens_if_needed(
    cfg: &WebConfig,
    potoken: &PoTokenClient,
    video_id: &str,
) -> Option<crate::potoken::PoTokens> {
    let Some(bind_id) = cfg.auth_po_binding_id() else {
        log::warn!("potoken: no DATASYNC_ID / visitor_data for signed-in mint");
        return None;
    };
    match potoken.mint(bind_id, video_id).await {
        Ok(toks) => {
            log::info!("potoken: minted authenticated BotGuard PO tokens for {video_id}");
            Some(toks)
        }
        Err(e) => {
            log::warn!("potoken: authenticated mint failed for {video_id}: {e:#}");
            None
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn resolve_ytdlp_with_potoken(
    http: &reqwest::Client,
    data_dir: &Path,
    video_id: &str,
    max_height: u32,
    cfg: &WebConfig,
    session: Option<&Session>,
    potoken: &PoTokenClient,
    po_mode: PoTokenMode,
    blocked_hint: bool,
    prefer_cookies_for_auth: bool,
    existing_pot: Option<(String, crate::potoken::PoTokens)>,
) -> anyhow::Result<ytdlp::YtdlpStreams> {
    let cookie = session.map(|s| s.cookie.as_str());
    let eager_pot = if existing_pot.is_some() {
        existing_pot
    } else if prefer_cookies_for_auth {
        None
    } else {
        match po_mode {
            PoTokenMode::On => mint_po_tokens_if_needed(http, cfg, session, potoken, video_id).await,
            PoTokenMode::Auto if blocked_hint => {
                mint_po_tokens_if_needed(http, cfg, session, potoken, video_id).await
            }
            _ => None,
        }
    };

    let res = ytdlp::resolve_video(
        http,
        data_dir,
        cookie,
        video_id,
        max_height,
        eager_pot.as_ref().map(|(_, t)| t),
        eager_pot.as_ref().map(|(vd, _)| vd.as_str()),
        prefer_cookies_for_auth,
    )
    .await;

    match res {
        Ok(s) => Ok(s),
        Err(err) => {
            let msg = format!("{err:#}");
            if po_mode == PoTokenMode::Auto
                && eager_pot.is_none()
                && ytdlp::needs_potoken_retry(&msg)
            {
                if let Some((vd, pot)) =
                    mint_po_tokens_if_needed(http, cfg, session, potoken, video_id).await
                {
                    return ytdlp::resolve_video(
                        http,
                        data_dir,
                        cookie,
                        video_id,
                        max_height,
                        Some(&pot),
                        Some(&vd),
                        false,
                    )
                    .await;
                }
            }
            Err(err)
        }
    }
}

pub(super) fn is_hard_unplayable_error(msg: &str) -> bool {
    let lc = msg.to_ascii_lowercase();
    lc.contains("members on level")
        || lc.contains("members-only")
        || lc.contains("members only")
        || lc.contains("channel's members")
        || lc.contains("channel\u{2019}s members")
        || lc.contains("join this channel to get access")
        || lc.contains("khusus member")
        || lc.contains("khusus pelanggan channel")
        || lc.contains("hanya tersedia untuk member")
        || lc.contains("hanya tersedia bagi member")
        || lc.contains("this video is private")
        || lc.contains("private video")
        || lc.contains("video ini pribadi")
        || lc.contains("video pribadi")
        || lc.contains("video privat")
        || lc.contains("not made this video available in your country")
        || lc.contains("this video has been removed")
        || lc.contains("this video is unavailable")
}

/// Returns `true` only when an anonymous InnerTube player error indicates an IP-level bot check
/// (e.g. `LOGIN_REQUIRED` / "Sign in to confirm you're not a bot"), rather than a per-video
/// restriction such as members-only, age-restricted, private, paid, or geo-blocked `UNPLAYABLE`.
pub(super) fn is_anon_ip_bot_block(msg: &str) -> bool {
    let lc = msg.to_ascii_lowercase();
    let per_video_restriction = is_hard_unplayable_error(msg)
        || lc.contains("confirm your age")
        || lc.contains("age-restricted")
        || lc.contains("join this channel")
        || lc.contains("private video")
        || lc.contains("requires payment");
    if per_video_restriction {
        return false;
    }
    lc.contains("sign in to confirm")
        || lc.contains("not a bot")
        || lc.contains("login_required")
}

/// Detects YouTube's `LIVE_STREAM_OFFLINE` playability state (scheduled livestream / premiere
/// waiting room) and extracts the clean human-readable countdown/waiting message.
pub(super) fn parse_live_stream_offline_reason(msg: &str) -> Option<String> {
    if let Some(idx) = msg.find("LIVE_STREAM_OFFLINE") {
        let rest = msg[idx + "LIVE_STREAM_OFFLINE".len()..]
            .trim_start_matches(|c: char| c == ':' || c.is_whitespace());
        let clean = rest.lines().next().unwrap_or("").trim();
        return Some(if clean.is_empty() {
            "This live event hasn't started yet.".to_owned()
        } else {
            clean.to_owned()
        });
    }
    let lc = msg.to_ascii_lowercase();
    if lc.contains("this live event will begin")
        || lc.contains("live event will begin in")
        || lc.contains("premieres in ")
        || lc.contains("premiere will begin")
    {
        let clean = msg
            .split_once("]:")
            .map(|(_, r)| r)
            .unwrap_or(msg)
            .trim();
        return Some(clean.to_owned());
    }
    None
}

pub(super) async fn build_waiting_room_response(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
    existing_next: Option<&serde_json::Value>,
    reason: String,
) -> Response {
    let fetched_next = if existing_next.is_some() {
        None
    } else {
        innertube::fetch_next_json(http, video_id, cfg, session).await
    };
    let next_ref = existing_next.or(fetched_next.as_ref());
    let mut data = next_ref
        .and_then(|n| innertube::watch_data_from_next(video_id, n))
        .unwrap_or_else(|| WatchData {
            creators: Vec::new(),
            id: video_id.to_owned(),
            title: format!("Upcoming Live ({video_id})"),
            channel: String::new(),
            channel_id: None,
            channel_avatar_url: None,
            subscribers_text: String::new(),
            views_text: String::new(),
            published_text: String::new(),
            likes_text: String::new(),
            dislikes_text: None,
            is_liked: false,
            is_disliked: false,
            is_subscribed: false,
            notifications: ChannelNotificationParams::default(),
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
            transcript_params: None,
            chapters: Vec::new(),
            heatmap: Vec::new(),
            storyboard: None,
            comments_token: None,
            comments_count_text: String::new(),
            live_chat_token: None,
            related: Vec::new(),
            related_chips: Vec::new(),
            related_continuation: None,
            is_live: true,
            live_dvr: None,
            upcoming_waiting_message: None,
            is_members_only: false,
            resume_secs: None,
            loudness_db: None,
        });
    data.is_live = true;
    data.upcoming_waiting_message = Some(reason);
    Response::WatchReady {
        data: Box::new(data),
        selected_video_url: String::new(),
        selected_audio_url: None,
        selected_format_idx: None,
        used_ytdlp: false,
        stream_source: "Waiting Room".to_owned(),
    }
}

pub(super) fn summarize_probe_url(url: &str) -> String {
    let Ok(u) = reqwest::Url::parse(url) else {
        return "invalid".to_owned();
    };
    let host = u.host_str().unwrap_or("?");
    let path = u.path();
    let mut itag = None;
    let mut client = None;
    let mut has_n = path.contains("/n/");
    let mut has_pot = path.contains("/pot/");
    let mut has_sig = path.contains("/signature/") || path.contains("/sig/");
    for (k, v) in u.query_pairs() {
        match k.as_ref() {
            "itag" => itag = Some(v.into_owned()),
            "c" => client = Some(v.into_owned()),
            "n" => has_n = true,
            "pot" => has_pot = true,
            "sig" | "signature" | "lsig" => has_sig = true,
            _ => {}
        }
    }
    let ip_fam = match crate::proxy::ip_family_of_url(url) {
        Some(crate::proxy::IpFamily::V4) => "v4",
        Some(crate::proxy::IpFamily::V6) => "v6",
        None => "-",
    };
    format!(
        "host={host} ip={ip_fam} c={} itag={} n={has_n} sig={has_sig} pot={has_pot}",
        client.as_deref().unwrap_or("-"),
        itag.as_deref().unwrap_or("-")
    )
}

async fn probe_first_vod_segment(
    http: &reqwest::Client,
    playlist_url: &str,
    text: &str,
    ua: &str,
) -> Option<()> {
    let segment = text.lines().map(str::trim)
        .skip_while(|line| !line.starts_with("#EXTINF:"))
        .find(|line| !line.is_empty() && !line.starts_with('#'))?;
    let segment = reqwest::Url::parse(playlist_url).ok()?.join(segment).ok()?;
    let response = crate::proxy::client_for_url(http, segment.as_str())
        .get(segment.clone())
        .header("User-Agent", ua)
        .send().await.ok()?;
    if !response.status().is_success() {
        log::warn!(
            "VOD HLS preflight: segment HTTP {} ({})",
            response.status().as_u16(),
            summarize_probe_url(segment.as_str())
        );
        return None;
    }
    Some(())
}

// Some iOS VODs return direct tracks without a manifest. Registering one
// starts proxy prefetch immediately, so check the selected raw tracks first.
// Only reject confirmed denials. A timeout must not discard a usable stream.
async fn direct_tracks_blocked(
    http: &reqwest::Client,
    video: &str,
    audio: Option<&str>,
    video_len: u64,
    audio_len: u64,
    primary_ua: &str,
    fallback_ua: &str,
) -> bool {
    let blocked = |url: &str, len: u64| {
        let url = url.to_owned();
        async move {
            if is_hls_replay_url(&url) {
                return false;
            }
            let client = crate::proxy::client_for_url(http, &url);
            let sep = if url.contains('?') { '&' } else { '?' };
            // Request the same range as the proxy but stop as soon as headers arrive.
            // A tiny read can succeed even when a full media block is denied.
            let size = if len == 0 { crate::proxy::extract_clen_from_url(&url) } else { len };
            let (start, end) = crate::proxy::block_range(2, size);
            let range = if start < size {
                format!("{start}-{end}")
            } else {
                format!("0-{}", if size == 0 { 1023 } else { (size - 1).min(1023) })
            };
            let query = format!("{url}{sep}range={range}");
            // Match the range forms already supported by the playback proxy.
            for (uri, ua, header) in [
                (query.as_str(), primary_ua, false),
                (url.as_str(), primary_ua, true),
                (url.as_str(), fallback_ua, true),
            ] {
                let mut request = client.get(uri).header("User-Agent", ua);
                if header {
                    request = request.header(reqwest::header::RANGE, format!("bytes={range}"));
                }
                if !matches!(request.send().await, Ok(r) if r.status() == reqwest::StatusCode::FORBIDDEN) {
                    return false;
                }
            }
            true
        }
    };
    let check = async {
        if let Some(audio) = audio {
            let (v, a) = tokio::join!(blocked(video, video_len), blocked(audio, audio_len));
            v || a
        } else {
            blocked(video, video_len).await
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(2), check).await.unwrap_or(false)
}

async fn ios_direct_blocked(
    http: &reqwest::Client,
    video: &str,
    audio: Option<&str>,
    video_len: u64,
    audio_len: u64,
) -> bool {
    direct_tracks_blocked(
        http,
        video,
        audio,
        video_len,
        audio_len,
        innertube::VISIONOS_UA,
        innertube::WEB_UA,
    )
    .await
}

async fn verified_vod_master(
    http: &reqwest::Client,
    url: &str,
    target_height: u32,
    ua: &str,
) -> Option<String> {
    // Match the desktop proxy's quality and audio selection. A readable
    // master alone does not mean the CDN will serve the selected segments.
    let attempt = async {
        let master = innertube::fetch_hls_master_text_with_ua(
            &crate::proxy::client_for_url(http, url), url, ua,
        ).await?;
        if master.contains("#EXTINF:") {
            probe_first_vod_segment(http, url, &master, ua).await?;
        } else {
            let selected = crate::proxy::select_hls_master(&master, target_height)?;
            let base = reqwest::Url::parse(url).ok()?;
            let probe_track = |uri: &str| {
                let playlist = base.join(uri);
                async move {
                    let playlist = playlist.ok()?;
                    let url = playlist.as_str();
                    let text = innertube::fetch_hls_master_text_with_ua(
                        &crate::proxy::client_for_url(http, url), url, ua,
                    ).await?;
                    probe_first_vod_segment(http, url, &text, ua).await
                }
            };
            let video_uri = selected.lines()
                .map(str::trim)
                .find(|line| !line.is_empty() && !line.starts_with('#'))?;
            let audio_uri = selected.lines()
                .find(|line| line.starts_with("#EXT-X-MEDIA:"))
                .and_then(|line| crate::proxy::hls_attr(line, "URI"));
            let video = probe_track(video_uri);
            if let Some(audio_uri) = audio_uri {
                let (video, audio) = tokio::join!(video, probe_track(&audio_uri));
                video?;
                audio?;
            } else {
                video.await?;
            }
        }
        Some(master)
    };
    tokio::time::timeout(std::time::Duration::from_secs(3), attempt)
        .await.ok().flatten()
}

async fn probe_selected_vod_hls(
    http: &reqwest::Client,
    url: &str,
    target_height: u32,
    ua: &str,
    proxy: Option<&StreamProxy>,
) -> bool {
    let Some(master) = verified_vod_master(http, url, target_height, ua).await else {
        return false;
    };
    if let Some(proxy) = proxy {
        proxy.cache_hls_master(url, master);
    }
    true
}

// Recovery from an already open stream may have no format metadata.
fn retry_quality_floor(target: u32, original: Option<u32>) -> u32 {
    target.min(original.unwrap_or(720).max(720))
}

fn keep_as_backup(target: u32, available: u32, recovery_floor: Option<u32>) -> bool {
    (target > 360 && available <= 360) || recovery_floor.is_some_and(|floor| available < floor)
}

// Only retry the VisionOS player. Reuse the existing metadata and signed-in
// token pair, and verify the actual rendition before registering any stream.
#[allow(clippy::too_many_arguments)]
async fn retry_visionos_hls(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    pot: &crate::potoken::PoTokens,
    next: Option<&serde_json::Value>,
    target_h: u32,
    min_height: u32,
    proxy: Option<&StreamProxy>,
) -> anyhow::Result<Response> {
    let gl = if cfg.gl.is_empty() { "US" } else { &cfg.gl };
    let player = innertube::player_visionos(
        http, video_id, cfg.visitor_data.as_deref(), gl, Some(&pot.player),
    ).await.map_err(|_| anyhow::anyhow!("player unavailable"))?;
    let mut data = innertube::build_watch_data(video_id, player, next.cloned());
    anyhow::ensure!(!data.is_live && !data.is_members_only && data.duration_secs <= 7200.0,
        "ineligible VOD");
    let hls = data.hls_url.as_deref()
        .and_then(|url| yt_core::botguard::apply_pot_to_hls_url(url, &pot.stream))
        .ok_or_else(|| anyhow::anyhow!("no HLS manifest"))?;
    let master = verified_vod_master(http, &hls, target_h, innertube::VISIONOS_UA).await
        .ok_or_else(|| anyhow::anyhow!("HLS preflight failed"))?;
    let (formats, audio) = innertube::parse_hls_master_variants(&master, &hls);
    let idx = pick_format_index(&formats, target_h)
        .ok_or_else(|| anyhow::anyhow!("no HLS variants"))?;
    let max_h = formats.iter().map(|f| f.quality_class()).max().unwrap_or(0);
    anyhow::ensure!(formats[idx].quality_class() >= min_height, "HLS capped at {max_h}p");
    data.video_formats = formats;
    data.audio_url = audio.first().map(|t| t.url.clone());
    data.audio_content_length = 0;
    data.audio_tracks = audio;
    data.hls_url = Some(hls.clone());
    let selected_video_url = if let Some(proxy) = proxy {
        proxy.cache_hls_master(&hls, master);
        proxy.register_hls(&hls, target_h, false)
    } else {
        hls
    };
    log::info!("VisionOS + PO HLS recovered {video_id} (max={max_h}p)");
    Ok(Response::WatchReady {
        selected_video_url,
        selected_audio_url: None,
        selected_format_idx: Some(idx),
        data: Box::new(data),
        used_ytdlp: false,
        stream_source: "InnerTube (VisionOS) + PO HLS".to_owned(),
    })
}

// A valid player response can still point at a missing HLS master (#83).
// Keep the old streams intact until the replacement has passed preflight.
async fn recover_visionos_vod(
    http: &reqwest::Client,
    data: &mut WatchData,
    target_h: u32,
    expected_replay_secs: Option<f64>,
    manifest: impl std::future::Future<Output = Option<String>>,
) -> Option<String> {
    if data.is_live || data.is_members_only {
        return None;
    }
    let attempt = async {
        let url = manifest.await?;
        if data.hls_url.as_deref() == Some(url.as_str()) {
            return None;
        }
        let ua = innertube::VISIONOS_UA; // Match the desktop HLS proxy.
        let master = innertube::fetch_hls_master_text_with_ua(
            &crate::proxy::client_for_url(http, &url), &url, ua,
        ).await?;
        let (formats, tracks) = innertube::parse_hls_master_variants(&master, &url);
        // Keep all formats in the picker but test only the video and audio
        // group that the proxy will actually serve, including ordinary VOD.
        let selected = crate::proxy::select_hls_master(&master, target_h)?;
        let (probe_formats, probe_tracks) = innertube::parse_hls_master_variants(&selected, &url);
        let variant = probe_formats.first()?;
        let check_media = |playlist: String| async move {
            let text = innertube::fetch_hls_master_text_with_ua(
                &crate::proxy::client_for_url(http, &playlist), &playlist, ua,
            ).await?;
            if let Some(expected) = expected_replay_secs {
                let duration = hls_media_duration(&text)?;
                if replay_duration_is_short(duration, expected) {
                    return None;
                }
            }
            probe_first_vod_segment(http, &playlist, &text, ua).await
        };
        if variant.has_audio {
            check_media(variant.url.clone()).await?;
        } else {
            let (video, audio) = tokio::join!(
                check_media(variant.url.clone()),
                check_media(probe_tracks.first()?.url.clone()),
            );
            video?;
            audio?;
        }
        Some((url, formats, tracks))
    };
    let Ok(Some((url, formats, tracks))) =
        tokio::time::timeout(std::time::Duration::from_secs(3), attempt).await
    else {
        return None;
    };
    data.hls_url = Some(url.clone());
    data.video_formats = formats;
    data.audio_url = tracks.first().map(|t| t.url.clone());
    data.audio_content_length = 0;
    data.audio_tracks = tracks;
    Some(url)
}

/// Probes direct streams from an Android VR player response and applies them onto `data`
/// (preserving existing watch metadata) only if both selected video and audio pass preflight.
async fn probe_android_vr_vod_data(
    http: &reqwest::Client,
    data: &mut WatchData,
    vr_data: WatchData,
    quality: PreferredQuality,
    target_h: u32,
    proxy: Option<&StreamProxy>,
    prefetch_blocks: usize,
) -> Option<(String, Option<String>, Option<usize>, u32)> {
    let ua = innertube::ANDROID_VR_UA;
    let (_, _, idx, raw_v, raw_a) = select_and_wrap_watch_height(
        &vr_data,
        target_h,
        quality != PreferredQuality::Best4K,
        None,
        Some(ua),
        0,
    )?;
    let selected_idx = idx.or_else(|| pick_format_index(&vr_data.video_formats, target_h))?;
    let video = vr_data.video_formats.get(selected_idx)?;
    if !video.has_audio && raw_a.is_none() {
        return None;
    }
    let ok = match raw_a.as_deref() {
        Some(a) => {
            let (vo, ao) = tokio::join!(
                probe_url_ok(http, &raw_v, ua),
                probe_url_ok(http, a, ua),
            );
            vo && ao
        }
        None => probe_url_ok(http, &raw_v, ua).await,
    };
    if !ok {
        return None;
    }
    if direct_tracks_blocked(
        http,
        &raw_v,
        raw_a.as_deref(),
        video.content_length,
        vr_data.audio_content_length,
        ua,
        innertube::VISIONOS_UA,
    )
    .await
    {
        return None;
    }
    let max_h = max_watch_height(&vr_data);
    data.hls_url = None;
    data.video_formats = vr_data.video_formats;
    data.audio_url = vr_data.audio_url;
    data.audio_content_length = vr_data.audio_content_length;
    data.audio_tracks = vr_data.audio_tracks;
    let (v_url, a_url, _, _, _) =
        wrap_selected_format(data, selected_idx, proxy, Some(ua), prefetch_blocks);
    Some((v_url, a_url, Some(selected_idx), max_h))
}

#[allow(clippy::too_many_arguments)]
async fn probe_android_vr_vod(
    yt_http: &reqwest::Client,
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    data: &mut WatchData,
    quality: PreferredQuality,
    target_h: u32,
    proxy: Option<&StreamProxy>,
    prefetch_blocks: usize,
) -> Option<(String, Option<String>, Option<usize>, u32)> {
    let vr_data = match tokio::time::timeout(
        std::time::Duration::from_secs(5),
        innertube::android_vr_vod(yt_http, video_id, cfg),
    )
    .await
    {
        Ok(Some(d)) => d,
        Ok(None) => {
            log::info!("Android VR direct fallback unavailable for {video_id}");
            return None;
        }
        Err(_) => {
            log::info!("Android VR direct fallback timed out for {video_id}");
            return None;
        }
    };
    let res = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        probe_android_vr_vod_data(http, data, vr_data, quality, target_h, proxy, prefetch_blocks),
    )
    .await
    .ok()
    .flatten();
    if res.is_none() {
        log::warn!("Android VR direct fallback for {video_id} failed preflight");
    }
    res
}

// A recently ended broadcast can advertise the full duration in videoDetails,
// while the selected HLS rendition still contains only the tail of the broadcast.
fn hls_media_duration(media: &str) -> Option<f64> {
    let mut duration = 0.0;
    for line in media.lines().map(str::trim) {
        if let Some(extinf) = line.strip_prefix("#EXTINF:") {
            let secs = extinf.split(',').next()?.trim().parse::<f64>().ok()?;
            if !secs.is_finite() || secs < 0.0 {
                return None;
            }
            duration += secs;
        }
    }
    (duration.is_finite() && duration > 0.0).then_some(duration)
}

fn replay_duration_is_short(duration: f64, expected_secs: f64) -> bool {
    expected_secs.is_finite() && expected_secs > 2.0 * 3600.0
        && duration.is_finite() && duration > 0.0 && expected_secs - duration > 60.0
}

use crate::proxy::ReplaySegments;

// Only extend a uniform, muxed TS sequence. Reject per-segment signatures,
// discontinuities, maps and encryption rather than guessing missing metadata.
fn replay_sequence(text: &str, expected: f64, ua: &str) -> Option<ReplaySegments> {
    let mut lines = text.lines().map(str::trim);
    let mut count = 0u64;
    let mut first = 0;
    let mut track = None::<ReplaySegments>;
    while let Some(line) = lines.next() {
        if line.is_empty()
            || line == "#EXTM3U"
            || line == "#EXT-X-ENDLIST"
            || line.starts_with("#EXT-X-TARGETDURATION:")
            || line.starts_with("#EXT-X-VERSION:")
            || line.starts_with("#EXT-X-MEDIA-SEQUENCE:")
            || line.starts_with("#EXT-X-PLAYLIST-TYPE:")
            || line.starts_with("#EXT-X-PROGRAM-DATE-TIME:")
            || line == "#EXT-X-INDEPENDENT-SEGMENTS"
        {
            continue;
        }
        let seconds = line
            .strip_prefix("#EXTINF:")?
            .split(',')
            .next()?
            .parse::<f64>()
            .ok()?;
        let url = lines.next()?;
        let (base, rest) = url.split_once("/sq/")?;
        let (number, tail) = rest.split_once('/')?;
        let sq = number.parse::<u64>().ok()?;
        if track.is_none() {
            log::info!("Replay HLS sequence starts at {sq}, segment={seconds}s");
            if !url.starts_with("https://")
                || !tail.contains(".ts")
                || !(0.5..=30.0).contains(&seconds)
            {
                return None;
            }
            first = sq;
            track = Some(ReplaySegments {
                prefix: format!("{base}/sq/"),
                suffix: format!("/{tail}"),
                seconds,
                count: 0,
                ua: ua.to_owned(),
                mp4_audio: None,
            });
        }
        let t = track.as_ref()?;
        if first.checked_add(count)? != sq
            || t.url(sq) != url
            || !seconds.is_finite()
            || (seconds - t.seconds).abs() > 0.001
        {
            return None;
        }
        count += 1;
    }
    let mut t = track?;
    t.count = first.checked_add(count)?;
    if first == 0 || t.count > 86400 || (t.seconds * t.count as f64 - expected).abs() > t.seconds {
        return None;
    }
    Some(t)
}

async fn check_replay_track(http: &reqwest::Client, track: &ReplaySegments) -> bool {
    let probe = |sq: u64| async move {
        let url = track.url(sq);
        let Ok(resp) = crate::proxy::client_for_url(http, &url)
            .get(url)
            .header("User-Agent", &track.ua)
            .header("Range", "bytes=0-0")
            .send()
            .await
        else {
            return false;
        };
        let seq = resp
            .headers()
            .get("x-sequence-num")
            .and_then(|h| h.to_str().ok());
        let valid = matches!(resp.status().as_u16(), 200 | 206)
            && resp.content_length() != Some(0)
            && seq.is_none_or(|v| v.parse::<u64>() == Ok(sq))
            && resp
                .headers()
                .get("content-type")
                .and_then(|h| h.to_str().ok())
                .is_some_and(|v| {
                    v.starts_with("video/")
                        || v.starts_with("audio/")
                        || v.starts_with("application/octet-stream")
                });
        if !valid {
            log::warn!("Replay segment {sq} rejected, HTTP {}", resp.status());
        }
        valid
    };
    let (a, b, c) = tokio::join!(probe(0), probe(track.count / 2), probe(track.count - 1));
    a && b && c
}

async fn resolve_segment_replay(
    http: &reqwest::Client,
    data: &WatchData,
    target: u32,
    proxy: Option<&StreamProxy>,
    ua: &str,
    label: &str,
    muxed: Option<ReplaySegments>,
) -> Option<Response> {
    let proxy = proxy?;
    let attempt = async {
        if let Some(track) = muxed {
            if check_replay_track(http, &track).await {
                return Some((track, None));
            }
        }
        let dvr = data.replay_archive.as_ref()?.segments.as_ref()?;
        let video = dvr.pick_video_track(target)?;
        let audio = dvr.pick_audio_track(None)?;
        let seconds = video.target_duration_sec as f64;
        let count = (data.duration_secs / seconds).ceil() as u64;
        if audio.target_duration_sec != video.target_duration_sec
            || count == 0
            || count > 86400
            || data.duration_secs > dvr.max_dvr_secs as f64
        {
            return None;
        }
        if [video, audio].iter().any(|f| {
            f.max_dvr_duration_sec > 0 && (f.max_dvr_duration_sec as f64) < data.duration_secs
        }) {
            return None;
        }
        let make = |url: &str, audio: bool| ReplaySegments {
            prefix: format!("{url}{}sq=", if url.contains('?') { "&" } else { "?" }),
            suffix: String::new(),
            seconds,
            count,
            ua: ua.to_owned(),
            mp4_audio: Some(audio),
        };
        let (v, a) = (make(&video.url, false), make(&audio.url, true));
        let (v_ok, a_ok) = tokio::join!(check_replay_track(http, &v), check_replay_track(http, &a));
        (v_ok && a_ok).then_some((v, Some(a)))
    };
    let (v, a) = tokio::time::timeout(std::time::Duration::from_millis(1800), attempt)
        .await
        .map_err(|_| log::warn!("Replay segment probe timed out for {}", data.id))
        .ok()??;
    log::info!(
        "Fixed replay sequence for {}: {} segments at {}s",
        data.id,
        v.count,
        v.seconds
    );
    let video = proxy.register_replay(v)?;
    let audio = match a {
        Some(track) => Some(proxy.register_replay(track)?),
        None => None,
    };
    let mut data = data.clone();
    data.hls_url = audio.is_none().then(|| video.clone());
    data.audio_url = audio.clone();
    data.audio_content_length = 0;
    data.replay_archive = None;
    Some(Response::WatchReady {
        selected_video_url: video,
        selected_audio_url: audio,
        selected_format_idx: pick_format_index(&data.video_formats, target),
        data: Box::new(data),
        used_ytdlp: false,
        stream_source: format!("{label} (fixed replay segments)"),
    })
}

async fn probe_hls_replay_duration(
    http: &reqwest::Client,
    master_url: &str,
    target_height: u32,
    ua: &str,
    expected: f64,
) -> Option<(f64, Option<ReplaySegments>)> {
    let inspect = |text: &str| {
        let duration = hls_media_duration(text)?;
        let track = if replay_duration_is_short(duration, expected) {
            let candidate = replay_sequence(text, expected, ua);
            let first = text
                .lines()
                .find(|s| !s.is_empty() && !s.starts_with('#'))
                .unwrap_or("");
            let seq = text.lines().find_map(|s| {
                s.strip_prefix("#EXT-X-MEDIA-SEQUENCE:")?
                    .parse::<u64>()
                    .ok()
            });
            log::info!(
                "Replay HLS: first={seq:?}, numbered={}, map={}, uniform tail={}",
                first.contains("/sq/"),
                text.contains("#EXT-X-MAP:"),
                candidate.is_some()
            );
            candidate
        } else {
            None
        };
        Some((duration, track))
    };
    let fetch = |url: String| async move {
        innertube::fetch_hls_master_text_with_ua(
            &crate::proxy::client_for_url(http, &url),
            &url,
            ua,
        )
        .await
    };
    let attempt = async {
        let master = fetch(master_url.to_owned()).await?;
        if master.contains("#EXTINF:") {
            return inspect(&master);
        }
        let selected = crate::proxy::select_hls_master(&master, target_height)?;
        let base = reqwest::Url::parse(master_url).ok()?;
        let video = selected
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.starts_with('#'))?;
        let video = fetch(base.join(video).ok()?.into());
        if let Some(audio) = selected
            .lines()
            .find(|line| line.starts_with("#EXT-X-MEDIA:"))
            .and_then(|line| crate::proxy::hls_attr(line, "URI"))
        {
            let (video, audio) = tokio::join!(video, fetch(base.join(&audio).ok()?.into()));
            Some((
                hls_media_duration(&video?)?.min(hls_media_duration(&audio?)?),
                None,
            ))
        } else {
            inspect(&video.await?)
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(3), attempt)
        .await
        .ok()
        .flatten()
}

async fn probe_direct_replay_tail(
    http: &reqwest::Client, url: &str, length: u64, ua: &str,
) -> bool {
    let Some(last) = length.checked_sub(1) else {
        return false;
    };
    if is_hls_replay_url(url) {
        return false;
    }
    let Ok(response) = crate::proxy::client_for_url(http, url).get(url)
        .header("User-Agent", ua)
        .header(reqwest::header::RANGE, format!("bytes={last}-{last}"))
        .send().await else { return false; };
    response.status() == reqwest::StatusCode::PARTIAL_CONTENT
        && response.headers().get(reqwest::header::CONTENT_RANGE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value == format!("bytes {last}-{last}/{length}"))
}

async fn resolve_direct_replay(
    http: &reqwest::Client,
    data: &WatchData,
    target_h: u32,
    proxy: Option<&StreamProxy>,
    ua: &str,
    label: &str,
) -> Option<Response> {
    let archive = data.replay_archive.as_ref()?;
    let idx = pick_format_index_for_duration(&archive.video_formats, target_h, data.duration_secs)?;
    let video = &archive.video_formats[idx];
    let audio = if video.has_audio { None } else { Some(archive.audio_tracks.first()?) };
    let probe = async {
        let video_probe = probe_direct_replay_tail(http, &video.url, video.content_length, ua);
        if let Some(audio) = audio {
            let audio_probe = probe_direct_replay_tail(http, &audio.url, audio.content_length, ua);
            let (v, a) = tokio::join!(video_probe, audio_probe);
            v && a
        } else {
            video_probe.await
        }
    };
    if !matches!(tokio::time::timeout(std::time::Duration::from_millis(1800), probe).await, Ok(true)) {
        return None;
    }

    let mut data = data.clone();
    data.video_formats = archive.video_formats.clone();
    data.audio_tracks = archive.audio_tracks.clone();
    data.audio_url = data.audio_tracks.first().map(|a| a.url.clone());
    data.audio_content_length = data.audio_tracks.first().map_or(0, |a| a.content_length);
    data.hls_url = None;
    data.replay_archive = None;
    let (video, audio, format, _, _) =
        select_and_wrap_watch_height(&data, target_h, true, proxy, Some(ua), 0)?;
    log::info!("Direct replay archive verified for {} ({:.0}s)", data.id, data.duration_secs);
    Some(Response::WatchReady {
        selected_video_url: video,
        selected_audio_url: audio,
        selected_format_idx: format,
        data: Box::new(data),
        used_ytdlp: false,
        stream_source: format!("{label} (direct replay archive)"),
    })
}

fn is_hls_replay_url(url: &str) -> bool {
    url.contains(".m3u8") || url.contains("/manifest/hls")
}

pub(super) async fn probe_url_ok(http: &reqwest::Client, url: &str, ua: &str) -> bool {
    if url.contains(".m3u8") || url.contains("/manifest/hls") {
        let Ok(resp) = crate::proxy::client_for_url(http, url)
            .get(url)
            .header("User-Agent", ua)
            .timeout(std::time::Duration::from_secs(4))
            .send()
            .await
        else {
            return false;
        };
        if !resp.status().is_success() {
            log::warn!(
                "probe_url_ok: HLS master HTTP {} ({})",
                resp.status().as_u16(),
                summarize_probe_url(url)
            );
            return false;
        }
        let Ok(master_text) = resp.text().await else {
            return false;
        };
        // If `url` is already a media playlist (contains `#EXTINF:`), probe a media segment
        // directly (first segment for VODs with ENDLIST, last live-edge segment for live).
        if master_text.contains("#EXTINF:") {
            let is_vod_playlist = master_text.contains("#EXT-X-ENDLIST");
            let seg_line = if is_vod_playlist {
                master_text
                    .lines()
                    .map(str::trim)
                    .find(|l| !l.is_empty() && !l.starts_with('#'))
            } else {
                master_text
                    .lines()
                    .rev()
                    .map(str::trim)
                    .find(|l| !l.is_empty() && !l.starts_with('#'))
            };
            if let Some(seg_line) = seg_line {
                let seg_abs = reqwest::Url::parse(url)
                    .ok()
                    .and_then(|b| b.join(seg_line).ok())
                    .map_or_else(|| seg_line.to_owned(), |u| u.to_string());
                if let Ok(s_resp) = crate::proxy::client_for_url(http, &seg_abs)
                    .get(&seg_abs)
                    .header("User-Agent", ua)
                    .timeout(std::time::Duration::from_secs(4))
                    .send()
                    .await
                {
                    let ok = s_resp.status().is_success() || s_resp.status().as_u16() == 206;
                    if !ok {
                        log::warn!(
                            "probe_url_ok: HLS media segment HTTP {} ({})",
                            s_resp.status().as_u16(),
                            summarize_probe_url(&seg_abs)
                        );
                    }
                    return ok;
                }
            }
            return true;
        }
        // Master playlists can return 200 OK even when variant playlists or media segments
        // return HTTP 403 (e.g. WEB+jsc HLS without a valid n/PO token). Probe 1 variant + 1 segment.
        let variant_url = master_text
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty() && !l.starts_with('#'));
        let Some(v_line) = variant_url else {
            return true;
        };
        let v_abs = reqwest::Url::parse(url)
            .ok()
            .and_then(|b| b.join(v_line).ok())
            .map_or_else(|| v_line.to_owned(), |u| u.to_string());
        let Ok(v_resp) = crate::proxy::client_for_url(http, &v_abs)
            .get(&v_abs)
            .header("User-Agent", ua)
            .timeout(std::time::Duration::from_secs(4))
            .send()
            .await
        else {
            return false;
        };
        if !v_resp.status().is_success() {
            log::warn!(
                "probe_url_ok: HLS variant HTTP {} ({})",
                v_resp.status().as_u16(),
                summarize_probe_url(&v_abs)
            );
            return false;
        }
        let Ok(var_text) = v_resp.text().await else {
            return false;
        };
        let is_vod_playlist = var_text.contains("#EXT-X-ENDLIST");
        let seg_line = if is_vod_playlist {
            var_text
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with('#'))
        } else {
            var_text
                .lines()
                .rev()
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with('#'))
        };
        if let Some(seg_line) = seg_line {
            let seg_abs = reqwest::Url::parse(&v_abs)
                .ok()
                .and_then(|b| b.join(seg_line).ok())
                .map_or_else(|| seg_line.to_owned(), |u| u.to_string());
            if let Ok(s_resp) = crate::proxy::client_for_url(http, &seg_abs)
                .get(&seg_abs)
                .header("User-Agent", ua)
                .timeout(std::time::Duration::from_secs(4))
                .send()
                .await
            {
                let ok = s_resp.status().is_success() || s_resp.status().as_u16() == 206;
                if !ok {
                    log::warn!(
                        "probe_url_ok: HLS segment HTTP {} ({})",
                        s_resp.status().as_u16(),
                        summarize_probe_url(&seg_abs)
                    );
                }
                return ok;
            }
        }
        return true;
    }
    let sep = if url.contains('?') { '&' } else { '?' };
    let probe_url = if url.contains("range=") {
        url.to_owned()
    } else {
        format!("{url}{sep}range=0-1023")
    };
    match crate::proxy::client_for_url(http, &probe_url)
        .get(&probe_url)
        .header("User-Agent", ua)
        .timeout(std::time::Duration::from_secs(4))
        .send()
        .await
    {
        Ok(resp) => {
            if !resp.status().is_success() {
                log::warn!(
                    "probe_url_ok: stream HTTP {} ({})",
                    resp.status().as_u16(),
                    summarize_probe_url(&probe_url)
                );
                false
            } else {
                true
            }
        }
        Err(_) => true,
    }
}

pub(super) fn select_and_wrap_watch(
    data: &WatchData,
    quality: PreferredQuality,
    proxy: Option<&StreamProxy>,
    ua: Option<&str>,
    prefetch_blocks: usize,
) -> Option<(String, Option<String>, Option<usize>, String, Option<String>)> {
    select_and_wrap_watch_height(
        data,
        quality.max_height(),
        quality != PreferredQuality::Best4K,
        proxy,
        ua,
        prefetch_blocks,
    )
}

fn wrap_selected_format(
    data: &WatchData,
    idx: usize,
    proxy: Option<&StreamProxy>,
    ua: Option<&str>,
    prefetch_blocks: usize,
) -> (String, Option<String>, Option<usize>, String, Option<String>) {
    let wrap = |url: &str, len: u64| -> String {
        let is_hls = url.contains(".m3u8") || url.contains("/manifest/hls");
        match proxy {
            Some(p) if !is_hls => match (prefetch_blocks > 0, ua) {
                (true, Some(u)) => p.register_prefetch_blocks_with_ua(url, len, u, prefetch_blocks),
                (true, None) => p.register_prefetch_blocks_with_ua(
                    url,
                    len,
                    crate::innertube::VISIONOS_UA,
                    prefetch_blocks,
                ),
                (false, Some(u)) => p.register_with_ua(url, len, u),
                (false, None) => p.register(url, len),
            },
            _ => url.to_owned(),
        }
    };
    let fmt = &data.video_formats[idx];
    let raw_v = fmt.url.clone();
    let raw_a = if fmt.has_audio {
        None
    } else {
        data.audio_url.clone()
    };
    let v_url = wrap(&raw_v, fmt.content_length);
    let a_url = raw_a
        .as_deref()
        .map(|u| wrap(u, data.audio_content_length));
    (v_url, a_url, Some(idx), raw_v, raw_a)
}

pub(super) fn tv_vp9_alternative(formats: &[VideoFormat], idx: usize) -> Option<usize> {
    let base = formats.get(idx)?;
    if base.has_audio || base.codec_family() != "H.264" {
        return None;
    }
    formats.iter().position(|f| {
        !f.has_audio && f.width == base.width && f.height == base.height && f.fps == base.fps
            && f.codec_family() == "VP9" && !f.mime.contains("vp9.2") && !f.mime.contains("vp09.02")
    })
}

pub(super) fn select_and_wrap_watch_height(
    data: &WatchData,
    max_height: u32,
    hint_non_4k: bool,
    proxy: Option<&StreamProxy>,
    ua: Option<&str>,
    prefetch_blocks: usize,
) -> Option<(String, Option<String>, Option<usize>, String, Option<String>)> {
    if data.is_live {
        if let Some(hls) = data.hls_url.clone() {
            let hint_idx = if hint_non_4k {
                pick_format_index(&data.video_formats, max_height)
            } else {
                None
            };
            let proxied = proxy
                .map(|p| p.register_hls(&hls, max_height, true))
                .unwrap_or_else(|| hls.clone());
            return Some((proxied, None, hint_idx, hls, None));
        }
    }
    if let Some(idx) =
        pick_format_index_for_duration(&data.video_formats, max_height, data.duration_secs)
    {
        return Some(wrap_selected_format(data, idx, proxy, ua, prefetch_blocks));
    }
    if let Some(hls) = data.hls_url.clone() {
        let proxied = if let Some(p) = proxy {
            if prefetch_blocks > 0 && !data.is_live {
                p.prefetch_hls_short(&hls, max_height);
            }
            p.register_hls(&hls, max_height, data.is_live)
        } else {
            hls.clone()
        };
        return Some((proxied, None, None, hls, None));
    }
    None
}

pub(super) fn max_watch_height(data: &WatchData) -> u32 {
    data.video_formats
        .iter()
        .map(|f| f.quality_class())
        .max()
        .unwrap_or(0)
}

pub(super) fn stream_ua_for_source(stream_source: &str, used_ytdlp: bool) -> Option<&'static str> {
    if stream_source.contains("TVHTML5 Samsung") {
        Some(crate::proxy::TV_MEDIA_UA)
    } else if stream_source.contains("TVHTML5 Legacy") {
        Some(innertube::TvProfile::Legacy.user_agent())
    } else if stream_source.contains("TVHTML5") {
        Some(innertube::TV_UA)
    } else if stream_source.contains("WEB_SAFARI") {
        Some(innertube::WEB_SAFARI_UA)
    } else if stream_source.contains("Android VR") {
        Some(innertube::ANDROID_VR_UA)
    } else if used_ytdlp || stream_source.contains("WEB") {
        Some(innertube::WEB_UA)
    } else {
        None
    }
}

pub(super) async fn probe_and_wrap_solved_watch(
    http: &reqwest::Client,
    data: &WatchData,
    quality: PreferredQuality,
    proxy: Option<&StreamProxy>,
    ua: &str,
    prefetch_blocks: usize,
) -> Option<(String, Option<String>, Option<usize>)> {
    if data.is_live {
        if let (Some(p), Some(dvr)) = (proxy, data.live_dvr.as_ref().filter(|d| d.is_dvr_enabled)) {
            if let Some(probe_url) = dvr.probe_url() {
                let probe_http = yt_core::proxy::client_for_url(http, probe_url);
                let eff_ua = if dvr.user_agent.is_empty() { ua } else { dvr.user_agent.as_str() };
                if let Some(head) =
                    yt_core::live_dvr::probe_live_dvr_head(&probe_http, probe_url, eff_ua).await
                {
                    let mut dvr_info = dvr.clone();
                    if dvr_info.user_agent.is_empty() {
                        dvr_info.user_agent = ua.to_owned();
                    }
                    if let Some(urls) =
                        p.register_live_dvr(dvr_info, head, quality.max_height(), None)
                    {
                        if let Some(v_lcat) = urls.selected_video_lcat_url {
                            let idx = (quality != PreferredQuality::Best4K)
                                .then(|| pick_format_index(&data.video_formats, quality.max_height()))
                                .flatten();
                            log::info!(
                                "Live DVR enabled for {}: head_sq={} start_sq={} window={:.0}s ({}h)",
                                data.id,
                                urls.window.head_sq,
                                urls.window.start_sq,
                                urls.window.total_secs,
                                (urls.window.total_secs / 3600.0).round()
                            );
                            return Some((v_lcat, urls.selected_audio_lcat_url, idx));
                        }
                    }
                }
            }
        }
    }
    // Select unproxied raw URLs first so preflight HTTP 403s do not trigger speculative proxy prefetches.
    if ua == crate::proxy::TV_MEDIA_UA && !data.is_live {
        if let Some(idx) = pick_format_index_for_duration(
            &data.video_formats, quality.max_height(), data.duration_secs,
        ) {
            let base = &data.video_formats[idx];
            let preferred = tv_vp9_alternative(&data.video_formats, idx).unwrap_or(idx);
            let started = tokio::time::Instant::now();
            let deadline = started + std::time::Duration::from_secs(6);
            let probe = async |url: &str| {
                let (status, ok, attempts) = crate::proxy::probe_tv_media(http, url, deadline).await;
                log::info!(
                    "TV media Range probe status={status} received={ok} attempts={attempts} elapsed_ms={} ({})",
                    started.elapsed().as_millis(),
                    summarize_probe_url(url)
                );
                ok
            };
            let (video_ok, audio_ok) = tokio::join!(
                probe(&data.video_formats[preferred].url),
                async {
                    if base.has_audio {
                        true
                    } else if let Some(audio) = data.audio_url.as_deref() {
                        probe(audio).await
                    } else {
                        false
                    }
                }
            );
            let selected = if audio_ok && video_ok {
                Some(preferred)
            } else if audio_ok && preferred != idx && probe(&base.url).await {
                Some(idx)
            } else {
                None
            };
            if let Some(idx) = selected {
                let (video, audio, _, _, _) =
                    wrap_selected_format(data, idx, proxy, Some(ua), prefetch_blocks);
                return Some((video, audio, Some(idx)));
            }
        }
    } else if let Some((_, _, _, raw_v, raw_a)) =
        select_and_wrap_watch(data, quality, None, Some(ua), 0)
    {
        let ok = match raw_a.as_deref() {
            Some(a) => {
                let (vo, ao) = tokio::join!(
                    probe_url_ok(http, &raw_v, ua),
                    probe_url_ok(http, a, ua),
                );
                vo && ao
            }
            None => probe_url_ok(http, &raw_v, ua).await,
        };
        if ok {
            if let Some((v_url, a_url, idx, _, _)) =
                select_and_wrap_watch(data, quality, proxy, Some(ua), prefetch_blocks)
            {
                return Some((v_url, a_url, idx));
            }
        }
    }
    if let Some(hls) = data.hls_url.clone() {
        // Avoid returning a 403-blocked HLS manifest without falling through to PO / yt-dlp.
        let usable = if !data.is_live && proxy.is_some() {
            probe_selected_vod_hls(http, &hls, quality.max_height(), ua, proxy).await
        } else {
            probe_url_ok(http, &hls, ua).await
        };
        if !usable {
            return None;
        }
        let idx = (quality != PreferredQuality::Best4K)
            .then(|| pick_format_index(&data.video_formats, quality.max_height()))
            .flatten();
        let proxied = if let Some(p) = proxy {
            if prefetch_blocks > 0 && !data.is_live {
                p.prefetch_hls_short(&hls, quality.max_height());
            }
            p.register_hls(&hls, quality.max_height(), data.is_live)
        } else {
            hls
        };
        return Some((proxied, None, idx));
    }
    None
}

/// Probes solved stream URLs, and if preflight fails (e.g. HTTP 403 under YouTube's
/// video-ID-bound GVS PO-token experiment), retries preflight with the already-minted
/// video-ID-bound PO token (`po_tokens.player`) without extra player API or BotGuard calls.
#[allow(clippy::too_many_arguments)]
async fn probe_and_wrap_solved_watch_with_pot_fallback(
    http: &reqwest::Client,
    data: &mut WatchData,
    quality: PreferredQuality,
    proxy: Option<&StreamProxy>,
    ua: &str,
    prefetch_blocks: usize,
    po_tokens: Option<&crate::potoken::PoTokens>,
    upgraded_hls: &mut bool,
) -> Option<(String, Option<String>, Option<usize>)> {
    if let Some(res) =
        probe_and_wrap_solved_watch(http, data, quality, proxy, ua, prefetch_blocks).await
    {
        return Some(res);
    }
    let alt_pot = po_tokens
        .filter(|p| !p.player.is_empty() && p.player != p.stream)
        .map(|p| p.player.as_str())?;
    if let Some(ref mut hls) = data.hls_url {
        *hls = crate::jsc::replace_pot_in_url(hls, alt_pot);
    }
    for f in &mut data.video_formats {
        f.url = crate::jsc::replace_pot_in_url(&f.url, alt_pot);
    }
    if let Some(ref mut a) = data.audio_url {
        *a = crate::jsc::replace_pot_in_url(a, alt_pot);
    }
    for t in &mut data.audio_tracks {
        t.url = crate::jsc::replace_pot_in_url(&t.url, alt_pot);
    }
    if let Some(hls) = data.hls_url.clone() {
        let hls_formats_only = *upgraded_hls
            || data
                .video_formats
                .iter()
                .all(|f| f.url.contains(".m3u8") || f.url.contains("/manifest/hls"));
        if hls_formats_only {
            let (fmts, audio) = innertube::fetch_hls_variants_with_ua(
                &crate::proxy::client_for_url(http, &hls),
                &hls,
                ua,
            )
            .await;
            if !fmts.is_empty() {
                data.video_formats = fmts;
                *upgraded_hls = true;
            }
            if !audio.is_empty() {
                data.audio_url = audio.first().map(|t| t.url.clone());
                data.audio_content_length = 0;
                data.audio_tracks = audio;
            }
        }
    }
    let res = probe_and_wrap_solved_watch(http, data, quality, proxy, ua, prefetch_blocks).await;
    if res.is_some() {
        log::info!(
            "potoken: video-ID-bound GVS PO token recovered preflight for {}",
            data.id
        );
    }
    res
}

pub(super) static ANON_BOT_BLOCKED_AT: std::sync::Mutex<Option<std::time::Instant>> =
    std::sync::Mutex::new(None);
pub(super) static TV_AUTH_STATE: OnceLock<tokio::sync::Mutex<Option<TvAuth>>> = OnceLock::new();
pub(super) static TV_AUTH_LINKED: AtomicBool = AtomicBool::new(false);
pub(super) static TV_LINK_GEN: AtomicU64 = AtomicU64::new(0);

pub(super) fn tv_auth_lock() -> &'static tokio::sync::Mutex<Option<TvAuth>> {
    TV_AUTH_STATE.get_or_init(|| tokio::sync::Mutex::new(None))
}

pub(super) fn tv_auth_is_linked() -> bool {
    TV_AUTH_LINKED.load(Ordering::Relaxed)
}

pub(super) async fn init_tv_auth(data_dir: &Path) -> bool {
    let loaded = TvAuth::load(data_dir);
    let linked = loaded.is_some();
    *tv_auth_lock().lock().await = loaded;
    TV_AUTH_LINKED.store(linked, Ordering::Relaxed);
    linked
}

pub(super) async fn set_tv_auth(auth_opt: Option<TvAuth>, data_dir: &Path) {
    match &auth_opt {
        Some(a) => a.save(data_dir),
        None => TvAuth::clear(data_dir),
    }
    TV_AUTH_LINKED.store(auth_opt.is_some(), Ordering::Relaxed);
    *tv_auth_lock().lock().await = auth_opt;
}

pub(super) async fn get_tv_bearer(http: &reqwest::Client, data_dir: &Path) -> Option<String> {
    if !tv_auth_is_linked() {
        return None;
    }
    let mut guard = tv_auth_lock().lock().await;
    let auth = guard.as_mut()?;
    match auth.valid_access_token(http, data_dir).await {
        Ok(tok) => Some(tok),
        Err(e) => {
            log::warn!("TV OAuth token unavailable: {e:#}");
            None
        }
    }
}

pub(super) fn anon_recently_bot_blocked() -> bool {
    ANON_BOT_BLOCKED_AT
        .lock()
        .ok()
        .and_then(|g| *g)
        .is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(90))
}

fn mark_anon_bot_blocked() {
    if let Ok(mut g) = ANON_BOT_BLOCKED_AT.lock() {
        *g = Some(std::time::Instant::now());
    }
}

/// Returns `true` when an error chain reflects a transient socket connect/DNS or timeout failure
/// rather than a YouTube player rejection, 403 bot check, or unplayable status.
pub(super) fn is_transient_network_err(err: &anyhow::Error) -> bool {
    err.chain().any(|cause| {
        cause
            .downcast_ref::<reqwest::Error>()
            .is_some_and(|re| re.is_connect() || re.is_timeout())
    })
}

enum AuthStageOutcome {
    Ready(Response),
    WaitingRoom(Response),
    HardError(String),
    Continue {
        sd_fallback: Option<Response>,
        saw_transport_err: bool,
        saw_non_transport_fail: bool,
    },
}

#[allow(clippy::too_many_arguments)]
async fn finish_auth_player_attempt(
    http: &reqwest::Client,
    video_id: &str,
    quality: PreferredQuality,
    target_h: u32,
    cfg: &WebConfig,
    session: Option<&Session>,
    proxy: Option<&StreamProxy>,
    potoken: &PoTokenClient,
    po_mode: PoTokenMode,
    prefetch_blocks: usize,
    next_json: &Option<serde_json::Value>,
    ua: &str,
    label: &str,
    check_dubbed: bool,
    safari_hls_tag: bool,
    res: anyhow::Result<WatchData>,
) -> AuthStageOutcome {
    match res {
        Ok(mut data) => {
            let upgraded_hls = populate_hls_variants_if_needed(http, &mut data, ua).await;
            let max_h = max_watch_height(&data);
            let is_sd_capped = !data.is_live && target_h > 360 && max_h <= 360;
            let attempt_prefetch = if is_sd_capped { 0 } else { prefetch_blocks };
            if let Some((v_url, a_url, idx)) =
                probe_and_wrap_solved_watch(http, &data, quality, proxy, ua, attempt_prefetch).await
            {
                let has_hls = upgraded_hls
                    || (data.hls_url.is_some() && (safari_hls_tag || data.is_live));
                let source = if has_hls {
                    format!("InnerTube ({label} HLS)")
                } else {
                    format!("InnerTube ({label})")
                };
                let chosen_raw_v = idx
                    .and_then(|i| data.video_formats.get(i))
                    .map(|f| f.url.as_str())
                    .unwrap_or("");
                let is_dubbed_only = check_dubbed
                    && !data.is_live
                    && data.audio_tracks.is_empty()
                    && (innertube::url_is_dubbed_audio(chosen_raw_v)
                        || innertube::url_is_dubbed_audio(&v_url));
                let resp = Response::WatchReady {
                    selected_video_url: v_url,
                    selected_audio_url: a_url,
                    selected_format_idx: idx,
                    data: Box::new(data),
                    used_ytdlp: false,
                    stream_source: source,
                };
                if is_sd_capped || is_dubbed_only {
                    if is_dubbed_only {
                        log::warn!(
                            "{label} for {video_id} only returned dubbed muxed audio with no track options; keeping as fallback"
                        );
                    } else {
                        log::warn!(
                            "{label} for {video_id} only returned {max_h}p; keeping as SD fallback"
                        );
                    }
                    return AuthStageOutcome::Continue {
                        sd_fallback: Some(resp),
                        saw_transport_err: false,
                        saw_non_transport_fail: true,
                    };
                }
                if po_mode == PoTokenMode::Auto {
                    potoken.close_if_running();
                }
                log::info!("{label} resolved {video_id} (max={max_h}p)");
                return AuthStageOutcome::Ready(resp);
            }
            log::warn!("{label} stream for {video_id} failed preflight");
            AuthStageOutcome::Continue {
                sd_fallback: None,
                saw_transport_err: false,
                saw_non_transport_fail: true,
            }
        }
        Err(e) => {
            let msg = format!("{e:#}");
            if let Some(reason) = parse_live_stream_offline_reason(&msg) {
                log::info!("Upcoming livestream waiting room for {video_id}: {reason}");
                let resp = build_waiting_room_response(
                    http,
                    video_id,
                    cfg,
                    session,
                    next_json.as_ref(),
                    reason,
                )
                .await;
                return AuthStageOutcome::WaitingRoom(resp);
            }
            log::warn!("{label} player for {video_id} failed: {msg}");
            if is_hard_unplayable_error(&msg) {
                return AuthStageOutcome::HardError(msg);
            }
            let transport = is_transient_network_err(&e);
            AuthStageOutcome::Continue {
                sd_fallback: None,
                saw_transport_err: transport,
                saw_non_transport_fail: !transport,
            }
        }
    }
}

fn tv_reload_requested(message: &str) -> bool {
    message.contains("UNPLAYABLE") && message.contains("The page needs to be reloaded")
}

#[allow(clippy::too_many_arguments)]
async fn run_tv_auth_stage(
    http: &reqwest::Client,
    video_id: &str,
    quality: PreferredQuality,
    target_h: u32,
    cfg: &WebConfig,
    session: Option<&Session>,
    proxy: Option<&StreamProxy>,
    potoken: &PoTokenClient,
    jsc: &crate::jsc::Solver,
    po_mode: PoTokenMode,
    prefetch_blocks: usize,
    tv_bearer: Option<&str>,
    compat_min_height: Option<u32>,
    next_json: &Option<serde_json::Value>,
) -> AuthStageOutcome {
    use innertube::TvProfile;
    let tv_bearer = tv_bearer.filter(|token| !token.is_empty());
    let mut attempts = Vec::new();
    if let Some(token) = tv_bearer {
        attempts.push((false, Some(token), "TVHTML5+jsc OAuth", TvProfile::Standard));
        // Test the linked TV account only after a standard TV reload response.
        attempts.push((false, Some(token), "TVHTML5 Samsung OAuth", TvProfile::SamsungTizen));
    }
    if session.is_some() {
        attempts.push((true, None, "TVHTML5+jsc cookies", TvProfile::Standard));
    }
    attempts.push((tv_bearer.is_none(), tv_bearer, "TVHTML5 Legacy+jsc", TvProfile::Legacy));
    let mut sd_fallback: Option<Response> = None;
    let mut saw_transport_err = false;
    let mut saw_non_transport_fail = false;

    let mut reload_requested = false;
    for (use_cookies, bearer_opt, tv_label, profile) in attempts {
        let compatibility = profile != TvProfile::Standard;
        if compatibility && !(compat_min_height.is_some() && reload_requested) {
            continue;
        }
        let request = innertube::watch_tv_solved(
            http,
            video_id,
            cfg,
            session.filter(|_| use_cookies),
            jsc,
            if use_cookies {
                cfg.visitor_data.as_deref().unwrap_or("")
            } else {
                ""
            },
            next_json.clone(),
            use_cookies,
            bearer_opt,
            profile,
        );
        let res = if compatibility {
            match tokio::time::timeout(std::time::Duration::from_secs(2), request).await {
                Ok(Ok(data)) if !data.is_live && max_watch_height(&data) >= compat_min_height.unwrap_or(720) => Ok(data),
                Ok(Ok(_)) => {
                    log::info!("{tv_label} for {video_id} returned no suitable HD VOD");
                    continue;
                }
                Ok(Err(err)) => {
                    let message = err.to_string();
                    let reason = if tv_reload_requested(&message) {
                        "reload requested"
                    } else if is_transient_network_err(&err) {
                        "network"
                    } else if message.contains("no playable video formats") {
                        "no formats"
                    } else {
                        "player unavailable"
                    };
                    log::info!("{tv_label} failed for {video_id} ({reason})");
                    continue;
                }
                Err(_) => {
                    log::info!("{tv_label} player timed out for {video_id}");
                    continue;
                }
            }
        } else {
            let result = request.await;
            reload_requested |= result.as_ref().is_err_and(|err| {
                tv_reload_requested(&err.to_string())
            });
            result
        };
        match finish_auth_player_attempt(
            http,
            video_id,
            quality,
            target_h,
            cfg,
            session,
            proxy,
            potoken,
            po_mode,
            prefetch_blocks,
            next_json,
            if profile == TvProfile::SamsungTizen {
                crate::proxy::TV_MEDIA_UA
            } else {
                profile.user_agent()
            },
            tv_label,
            false,
            false,
            res,
        )
        .await
        {
            AuthStageOutcome::Continue {
                sd_fallback: sd,
                saw_transport_err: tr,
                saw_non_transport_fail: non_tr,
            } => {
                if sd_fallback.is_none() {
                    sd_fallback = sd;
                }
                saw_transport_err |= tr;
                saw_non_transport_fail |= non_tr;
            }
            done => return done,
        }
    }

    AuthStageOutcome::Continue {
        sd_fallback,
        saw_transport_err,
        saw_non_transport_fail,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn resolve_web_native(
    http: &reqwest::Client,
    dual_http: &reqwest::Client,
    data_dir: &Path,
    video_id: &str,
    quality: PreferredQuality,
    target_h: u32,
    cfg: &WebConfig,
    session: Option<&Session>,
    proxy: Option<&StreamProxy>,
    potoken: &PoTokenClient,
    jsc: &crate::jsc::Solver,
    po_mode: PoTokenMode,
    mut need_pot: bool,
    strict_auth: bool,
    prefetch_blocks: usize,
    allow_potoken: bool,
    retry_min_height: Option<u32>,
    hd_ready: &tokio::sync::Notify,
    fallback_tokens: &OnceLock<(String, crate::potoken::PoTokens)>,
    cancel_check: Option<&(dyn Fn() -> bool + Send + Sync)>,
) -> (
    Option<Response>,
    Option<serde_json::Value>,
    Option<(String, crate::potoken::PoTokens)>,
    Option<String>,
) {
    let anon_blocked = anon_recently_bot_blocked();
    let tv_bearer = if po_mode != PoTokenMode::On {
        get_tv_bearer(http, data_dir).await
    } else {
        None
    };

    // If TV OAuth is linked OR user is signed in (WEB_SAFARI+jsc auth HLS works without PO
    // token), skip upfront BotGuard WebView2 minting; never spawn WebView2 for background prefetches.
    let want_auth_pot = allow_potoken
        && tv_bearer.is_none()
        && session.is_some()
        && po_mode == PoTokenMode::On;
    let want_anon_pot = allow_potoken
        && tv_bearer.is_none()
        && session.is_none()
        && po_mode != PoTokenMode::Off
        && (po_mode == PoTokenMode::On || need_pot || anon_blocked);

    let (next_json, js_res, mut auth_pot, anon_init) = tokio::join!(
        innertube::fetch_next_json(http, video_id, cfg, session),
        jsc.player(http),
        async {
            if want_auth_pot {
                mint_auth_po_tokens_if_needed(cfg, potoken, video_id).await
            } else {
                None
            }
        },
        async {
            if want_anon_pot {
                mint_po_tokens_if_needed(http, cfg, session, potoken, video_id).await
            } else {
                None
            }
        }
    );

    if let Err(e) = &js_res {
        log::warn!("jsc solver unavailable ({e:#}); falling back");
        return (None, next_json, anon_init, None);
    }

    let (mut vd, mut anon_pot) = match anon_init {
        Some((v, p)) => (Some(v), Some(p)),
        None => (None, None),
    };
    let mut sd_fallback: Option<Response> = None;
    let is_cancelled = || cancel_check.is_some_and(|f| f());
    let mut auth_saw_transport_err = false;
    let mut auth_saw_non_transport_fail = false;

    // Stage 0 (WEB_SAFARI+jsc auth HLS without PO token) & Stage 1 (TVHTML5+jsc OAuth / cookies):
    // retry once over `dual_http` after a brief backoff if a transient DNS/connect/timeout error
    // occurs so brief network hiccups never fall straight into BotGuard WebView2 or yt-dlp.
    for attempt in 0..2 {
        if is_cancelled() {
            return (None, next_json, None, None);
        }
        let attempt_http = if attempt == 0 {
            http
        } else {
            if !auth_saw_transport_err {
                break;
            }
            log::info!(
                "Retrying authenticated InnerTube stage for {video_id} after transient network error"
            );
            tokio::time::sleep(std::time::Duration::from_millis(450)).await;
            if is_cancelled() {
                return (None, next_json, None, None);
            }
            auth_saw_transport_err = false;
            dual_http
        };

        if session.is_some() && po_mode != PoTokenMode::On {
            let auth_vd = cfg.visitor_data.as_deref().unwrap_or("");
            let res = innertube::watch_web_safari_solved(
                attempt_http,
                video_id,
                cfg,
                session,
                jsc,
                auth_vd,
                None,
                next_json.clone(),
                true,
            )
            .await;
            match finish_auth_player_attempt(
                attempt_http,
                video_id,
                quality,
                target_h,
                cfg,
                session,
                proxy,
                potoken,
                po_mode,
                prefetch_blocks,
                &next_json,
                innertube::WEB_SAFARI_UA,
                "WEB_SAFARI+jsc auth",
                true,
                true,
                res,
            )
            .await
            {
                AuthStageOutcome::Ready(resp) | AuthStageOutcome::WaitingRoom(resp) => {
                    return (Some(resp), next_json, None, None);
                }
                AuthStageOutcome::HardError(msg) => {
                    return (None, next_json, None, Some(msg));
                }
                AuthStageOutcome::Continue {
                    sd_fallback: sd,
                    saw_transport_err,
                    saw_non_transport_fail,
                } => {
                    if sd_fallback.is_none() {
                        sd_fallback = sd;
                    }
                    auth_saw_transport_err |= saw_transport_err;
                    auth_saw_non_transport_fail |= saw_non_transport_fail;
                }
            }
        }

        if is_cancelled() {
            return (None, next_json, None, None);
        }

        let tv_stage = run_tv_auth_stage(
            attempt_http,
            video_id,
            quality,
            target_h,
            cfg,
            session,
            proxy,
            potoken,
            jsc,
            po_mode,
            prefetch_blocks,
            tv_bearer.as_deref(),
            retry_min_height
                .or_else(|| {
                    (allow_potoken && !strict_auth && po_mode != PoTokenMode::Off)
                        .then(|| target_h.min(720))
                })
                .filter(|_| attempt == 0),
            &next_json,
        );
        // Do not delay a prepared HD fallback for a persistent TV denial.
        let outcome = tokio::select! {
            biased;
            result = tv_stage => result,
            _ = hd_ready.notified(), if retry_min_height.is_some() => {
                log::info!("HD fallback ready during TV checks for {video_id}");
                return (None, next_json, None, None);
            }
        };
        match outcome {
            AuthStageOutcome::Ready(resp) | AuthStageOutcome::WaitingRoom(resp) => {
                return (Some(resp), next_json, None, None);
            }
            AuthStageOutcome::HardError(msg) => {
                return (None, next_json, None, Some(msg));
            }
            AuthStageOutcome::Continue {
                sd_fallback: sd,
                saw_transport_err,
                saw_non_transport_fail,
            } => {
                if sd_fallback.is_none() {
                    sd_fallback = sd;
                }
                auth_saw_transport_err |= saw_transport_err;
                auth_saw_non_transport_fail |= saw_non_transport_fail;
            }
        }
    }

    // Stage 2 (Signed-in PO fallback): only when allow_potoken is true (skip on hover/prefetch
    // so background hovers never spawn the 80 MB BotGuard WebView2 process, and don't boot
    // BotGuard solely because of a transient DNS/connect failure).
    let auth_transport_only = auth_saw_transport_err && !auth_saw_non_transport_fail;
    if session.is_some() && allow_potoken {
        if auth_pot.is_none()
            && po_mode != PoTokenMode::Off
            && (!auth_transport_only || po_mode == PoTokenMode::On)
        {
            auth_pot = mint_auth_po_tokens_if_needed(cfg, potoken, video_id).await;
        }
        if let Some(min_height) = retry_min_height
            && !is_cancelled()
            && let Some(pot) = auth_pot.as_ref()
        {
            // yt-dlp is already in flight. Bound the extra work on slow networks.
            let retry = retry_visionos_hls(
                http, video_id, cfg, pot, next_json.as_ref(), target_h, min_height, proxy,
            );
            match tokio::time::timeout(std::time::Duration::from_secs(2), retry).await {
                Ok(Ok(resp)) => return (Some(resp), next_json, None, None),
                Ok(Err(err)) => log::info!("VisionOS + PO retry for {video_id}: {err}"),
                Err(_) => log::info!("VisionOS + PO retry timed out for {video_id}"),
            }
            if is_cancelled() {
                return (None, next_json, None, None);
            }
        }
        let auth_vd = cfg.visitor_data.as_deref().unwrap_or("");
        for use_safari in [false, true] {
            if use_safari && auth_pot.is_none() && po_mode != PoTokenMode::On {
                // Already tried WEB_SAFARI+jsc auth with po=false in Stage 0.
                continue;
            }
            let req_pot = auth_pot.as_ref();
            let (ua, res) = if use_safari {
                (
                    innertube::WEB_SAFARI_UA,
                    innertube::watch_web_safari_solved(
                        http,
                        video_id,
                        cfg,
                        session,
                        jsc,
                        auth_vd,
                        req_pot,
                        next_json.clone(),
                        true,
                    )
                    .await,
                )
            } else {
                (
                    innertube::WEB_UA,
                    innertube::watch_web_solved(
                        http,
                        video_id,
                        cfg,
                        session,
                        jsc,
                        auth_vd,
                        req_pot,
                        next_json.clone(),
                        true,
                    )
                    .await,
                )
            };
            let used_po = req_pot.is_some();
            let client_tag = if use_safari { "WEB_SAFARI" } else { "WEB" };
            match res {
                Ok(mut data) => {
                    let mut upgraded_hls =
                        populate_hls_variants_if_needed(http, &mut data, ua).await;
                    let max_h = max_watch_height(&data);
                    let is_sd_capped = !data.is_live && target_h > 360 && max_h <= 360;
                    let attempt_prefetch = if is_sd_capped { 0 } else { prefetch_blocks };
                    if let Some((v_url, a_url, idx)) =
                        probe_and_wrap_solved_watch_with_pot_fallback(
                            http,
                            &mut data,
                            quality,
                            proxy,
                            ua,
                            attempt_prefetch,
                            req_pot,
                            &mut upgraded_hls,
                        )
                        .await
                    {
                        let has_hls = upgraded_hls || (use_safari && data.hls_url.is_some());
                        let source = match (used_po, has_hls) {
                            (true, true) => format!("InnerTube ({client_tag}+jsc auth + PO HLS)"),
                            (true, false) => format!("InnerTube ({client_tag}+jsc auth + PO)"),
                            (false, true) => format!("InnerTube ({client_tag}+jsc auth HLS)"),
                            (false, false) => format!("InnerTube ({client_tag}+jsc auth)"),
                        };
                        let resp = Response::WatchReady {
                            selected_video_url: v_url,
                            selected_audio_url: a_url,
                            selected_format_idx: idx,
                            data: Box::new(data),
                            used_ytdlp: false,
                            stream_source: source,
                        };
                        if is_sd_capped {
                            log::warn!(
                                "{client_tag}+jsc auth for {video_id} only returned {max_h}p; keeping as SD fallback"
                            );
                            if sd_fallback.is_none() {
                                sd_fallback = Some(resp);
                            }
                            if auth_pot.is_none() && po_mode == PoTokenMode::Auto {
                                auth_pot =
                                    mint_auth_po_tokens_if_needed(cfg, potoken, video_id).await;
                            }
                            continue;
                        }
                        log::info!(
                            "{client_tag}+jsc auth resolved {video_id} (po={used_po}, max={max_h}p)"
                        );
                        return (
                            Some(resp),
                            next_json,
                            anon_pot.and_then(|p| vd.map(|v| (v, p))),
                            None,
                        );
                    }
                    log::warn!(
                        "{client_tag}+jsc auth stream for {video_id} (po={used_po}, fmts={}, max={}p, hls={}) failed preflight",
                        data.video_formats.len(),
                        max_h,
                        data.hls_url.is_some(),
                    );
                    if allow_potoken && auth_pot.is_none() && po_mode == PoTokenMode::Auto {
                        auth_pot = mint_auth_po_tokens_if_needed(cfg, potoken, video_id).await;
                    }
                    need_pot = true;
                }
                Err(e) => {
                    let msg = format!("{e:#}");
                    if let Some(reason) = parse_live_stream_offline_reason(&msg) {
                        log::info!("Upcoming livestream waiting room for {video_id}: {reason}");
                        let resp = build_waiting_room_response(
                            http,
                            video_id,
                            cfg,
                            session,
                            next_json.as_ref(),
                            reason,
                        )
                        .await;
                        return (Some(resp), next_json, None, None);
                    }
                    log::warn!(
                        "{client_tag}+jsc auth player for {video_id} (po={used_po}) failed: {msg}"
                    );
                    if is_hard_unplayable_error(&msg) {
                        return (None, next_json, None, Some(msg));
                    }
                    if allow_potoken
                        && auth_pot.is_none()
                        && po_mode == PoTokenMode::Auto
                        && !is_transient_network_err(&e)
                    {
                        auth_pot = mint_auth_po_tokens_if_needed(cfg, potoken, video_id).await;
                    }
                    if !is_transient_network_err(&e) {
                        need_pot = true;
                    }
                }
            }
        }
    }

    if strict_auth && session.is_some() {
        return (
            sd_fallback,
            next_json,
            anon_pot.and_then(|p| vd.map(|v| (v, p))),
            None,
        );
    }

    // Stage 2 (Anonymous fast path when IP is NOT known bot-blocked): try TVHTML5+jsc & WEB_SAFARI+jsc
    // without spawning BotGuard WebView2. Skip these when anon_blocked is active to avoid wasted retries.
    if po_mode != PoTokenMode::On && !anon_blocked {
        if vd.is_none() {
            vd = Some(anon_visitor_data(http, cfg, session).await);
        }
        let attempt_vd = vd.as_deref().unwrap_or("");
        match innertube::watch_tv_solved(
            http,
            video_id,
            cfg,
            session,
            jsc,
            attempt_vd,
            next_json.clone(),
            false,
            None,
            innertube::TvProfile::Standard,
        )
        .await
        {
            Ok(mut data) => {
                let upgraded_hls =
                    populate_hls_variants_if_needed(http, &mut data, innertube::TV_UA).await;
                let max_h = max_watch_height(&data);
                let is_sd_capped = !data.is_live && target_h > 360 && max_h <= 360;
                let attempt_prefetch = if is_sd_capped { 0 } else { prefetch_blocks };
                if let Some((v_url, a_url, idx)) = probe_and_wrap_solved_watch(
                    http,
                    &data,
                    quality,
                    proxy,
                    innertube::TV_UA,
                    attempt_prefetch,
                )
                .await
                {
                    let resp = Response::WatchReady {
                        selected_video_url: v_url,
                        selected_audio_url: a_url,
                        selected_format_idx: idx,
                        data: Box::new(data),
                        used_ytdlp: false,
                        stream_source: if upgraded_hls {
                            "InnerTube (TVHTML5+jsc HLS)".to_owned()
                        } else {
                            "InnerTube (TVHTML5+jsc)".to_owned()
                        },
                    };
                    if is_sd_capped {
                        log::warn!(
                            "TVHTML5+jsc anon for {video_id} only returned {max_h}p; keeping as SD fallback"
                        );
                        if sd_fallback.is_none() {
                            sd_fallback = Some(resp);
                        }
                    } else {
                        if po_mode == PoTokenMode::Auto {
                            potoken.close_if_running();
                        }
                        log::info!("TVHTML5+jsc anon resolved {video_id} (max={max_h}p)");
                        return (Some(resp), next_json, None, None);
                    }
                } else {
                    log::warn!(
                        "TVHTML5+jsc anon stream for {video_id} (fmts={}, max={}p, hls={}) failed preflight",
                        data.video_formats.len(),
                        max_h,
                        data.hls_url.is_some(),
                    );
                }
            }
            Err(e) => {
                log::warn!("TVHTML5+jsc anon player for {video_id} failed: {e:#}");
            }
        }
    } else if po_mode != PoTokenMode::On {
        log::info!("Skipping TVHTML5+jsc anon for {video_id} (IP cooldown)");
    }

    if is_cancelled() {
        return (None, next_json, None, None);
    }

    // Stage 3 (Anonymous WEB / WEB_SAFARI + PO Token): skip BotGuard minting on background
    // prefetches and never boot a second anonymous BotGuard WebView2 when signed in or TV-linked.
    if allow_potoken
        && anon_pot.is_none()
        && session.is_none()
        && tv_bearer.is_none()
        && (need_pot || anon_blocked || po_mode == PoTokenMode::On)
        && po_mode != PoTokenMode::Off
    {
        if let Some((v, p)) =
            mint_po_tokens_if_needed(http, cfg, session, potoken, video_id).await
        {
            vd = Some(v);
            anon_pot = Some(p);
        }
    }
    // Reuse the paired anonymous visitor and tokens only for this video's
    // cookie-free requests. Never wait for the parallel resolver or mint again.
    let shared = if anon_pot.is_none() && !strict_auth {
        fallback_tokens.get()
    } else {
        None
    };
    if let Some((visitor, tokens)) = shared {
        vd = Some(visitor.clone());
        anon_pot = Some(tokens.clone());
        log::info!("Reusing anonymous PO pair for native WEB recovery of {video_id}");
    }
    let attempt_vd = match vd {
        Some(v) => v,
        None => anon_visitor_data(http, cfg, session).await,
    };
    // Prefer Safari HLS when the same anonymous pair is already in use by yt-dlp.
    let safari_first = shared.is_some();
    for use_safari in [safari_first, !safari_first] {
        let (ua, res) = if use_safari {
            (
                innertube::WEB_SAFARI_UA,
                innertube::watch_web_safari_solved(
                    http,
                    video_id,
                    cfg,
                    session,
                    jsc,
                    &attempt_vd,
                    anon_pot.as_ref(),
                    next_json.clone(),
                    false,
                )
                .await,
            )
        } else {
            (
                innertube::WEB_UA,
                innertube::watch_web_solved(
                    http,
                    video_id,
                    cfg,
                    session,
                    jsc,
                    &attempt_vd,
                    anon_pot.as_ref(),
                    next_json.clone(),
                    false,
                )
                .await,
            )
        };
        let client_tag = if use_safari { "WEB_SAFARI" } else { "WEB" };
        match res {
            Ok(mut data) => {
                let mut upgraded_hls = populate_hls_variants_if_needed(http, &mut data, ua).await;
                let max_h = max_watch_height(&data);
                let is_sd_capped = !data.is_live && keep_as_backup(target_h, max_h, retry_min_height);
                let attempt_prefetch = if is_sd_capped { 0 } else { prefetch_blocks };
                if let Some((v_url, a_url, idx)) = probe_and_wrap_solved_watch_with_pot_fallback(
                    http,
                    &mut data,
                    quality,
                    proxy,
                    ua,
                    attempt_prefetch,
                    anon_pot.as_ref(),
                    &mut upgraded_hls,
                )
                .await
                {
                    let has_hls = upgraded_hls || (use_safari && data.hls_url.is_some());
                    let source = match (anon_pot.is_some(), has_hls) {
                        (true, true) => format!("InnerTube ({client_tag}+jsc + PO HLS)"),
                        (true, false) => format!("InnerTube ({client_tag}+jsc + PO)"),
                        (false, true) => format!("InnerTube ({client_tag}+jsc HLS)"),
                        (false, false) => format!("InnerTube ({client_tag}+jsc)"),
                    };
                    let resp = Response::WatchReady {
                        selected_video_url: v_url,
                        selected_audio_url: a_url,
                        selected_format_idx: idx,
                        data: Box::new(data),
                        used_ytdlp: false,
                        stream_source: source,
                    };
                    if is_sd_capped {
                        if sd_fallback.is_none() {
                            sd_fallback = Some(resp);
                        }
                        continue;
                    }
                    log::info!(
                        "{client_tag}+jsc anon resolved {video_id} (po={}, max={max_h}p)",
                        anon_pot.is_some()
                    );
                    return (
                        Some(resp),
                        next_json,
                        anon_pot.map(|p| (attempt_vd, p)),
                        None,
                    );
                }
                log::warn!(
                    "{client_tag}+jsc anon stream for {video_id} failed preflight"
                );
            }
            Err(e) => {
                let msg = format!("{e:#}");
                if let Some(reason) = parse_live_stream_offline_reason(&msg) {
                    log::info!("Upcoming livestream waiting room for {video_id}: {reason}");
                    let resp = build_waiting_room_response(
                        http,
                        video_id,
                        cfg,
                        session,
                        next_json.as_ref(),
                        reason,
                    )
                    .await;
                    return (Some(resp), next_json, None, None);
                }
                log::warn!("{client_tag}+jsc anon player for {video_id} failed: {msg}");
            }
        }
    }

    (sd_fallback, next_json, anon_pot.map(|p| (attempt_vd, p)), None)
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn resolve_watch(
    http: &reqwest::Client,
    data_dir: &PathBuf,
    video_id: &str,
    quality: PreferredQuality,
    cfg: &WebConfig,
    session: Option<&Session>,
    proxy: Option<&StreamProxy>,
    potoken: &PoTokenClient,
    jsc: &crate::jsc::Solver,
    po_mode: PoTokenMode,
    prefetch_blocks: usize,
    allow_ytdlp: bool,
    fallback_notify: Option<(&crossbeam_channel::Sender<Response>, &Arc<dyn Fn() + Send + Sync>)>,
) -> anyhow::Result<Response> {
    resolve_watch_with_height(
        http,
        data_dir,
        video_id,
        quality,
        None,
        cfg,
        session,
        proxy,
        potoken,
        jsc,
        po_mode,
        prefetch_blocks,
        allow_ytdlp,
        fallback_notify,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn resolve_watch_with_height(
    http: &reqwest::Client,
    data_dir: &PathBuf,
    video_id: &str,
    quality: PreferredQuality,
    height_override: Option<u32>,
    cfg: &WebConfig,
    session: Option<&Session>,
    proxy: Option<&StreamProxy>,
    potoken: &PoTokenClient,
    jsc: &crate::jsc::Solver,
    po_mode: PoTokenMode,
    prefetch_blocks: usize,
    allow_ytdlp: bool,
    fallback_notify: Option<(&crossbeam_channel::Sender<Response>, &Arc<dyn Fn() + Send + Sync>)>,
) -> anyhow::Result<Response> {
    resolve_watch_inner(
        http,
        data_dir,
        video_id,
        quality,
        height_override,
        cfg,
        session,
        proxy,
        potoken,
        jsc,
        po_mode,
        prefetch_blocks,
        false,
        false,
        allow_ytdlp,
        fallback_notify,
        None,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn resolve_watch_inner(
    http: &reqwest::Client,
    data_dir: &PathBuf,
    video_id: &str,
    quality: PreferredQuality,
    height_override: Option<u32>,
    cfg: &WebConfig,
    session: Option<&Session>,
    proxy: Option<&StreamProxy>,
    potoken: &PoTokenClient,
    jsc: &crate::jsc::Solver,
    po_mode: PoTokenMode,
    prefetch_blocks: usize,
    force_skip_anon: bool,
    mut ios_vod_denied: bool,
    allow_ytdlp: bool,
    fallback_notify: Option<(&crossbeam_channel::Sender<Response>, &Arc<dyn Fn() + Send + Sync>)>,
    cancel_check: Option<&(dyn Fn() -> bool + Send + Sync)>,
) -> anyhow::Result<Response> {
    let target_h = height_override.unwrap_or_else(|| quality.max_height());
    let mut blocked_hint = po_mode == PoTokenMode::On || force_skip_anon;
    let mut original_height = None;
    let mut strict_auth = false;
    let mut sd_fallback: Option<Response> = None;
    let mut short_replay_fallback: Option<Response> = None;
    let mut expected_replay_secs = None;

    // Prefer IPv4 for YouTube player API calls so dual-stack ISPs with bot-flagged IPv6 `/64`
    // prefixes get clean IPv4-signed streams (automatically falls back to `http` on IPv6-only).
    let mut yt_http = crate::proxy::youtube_player_client(http);

    // Try fast anonymous InnerTube (VisionOS / AndroidVR / iOS) first whenever the IP hasn't
    // recently been bot-blocked — it resolves direct 1080p/4K adaptive streams in ~0.3-0.5s.
    let skip_anon = force_skip_anon || anon_recently_bot_blocked();
    if po_mode != PoTokenMode::On && !skip_anon {
        let mut watch_res = innertube::watch(&yt_http, video_id, cfg, session).await;
        if let Err(ref e) = watch_res {
            let is_connect = e.chain().any(|c| {
                c.downcast_ref::<reqwest::Error>()
                    .is_some_and(|re| re.is_connect())
            });
            if is_connect && !crate::proxy::ipv4_disabled() {
                log::warn!("IPv4 connect failed for YouTube player; switching to dual-stack HTTP");
                crate::proxy::mark_ipv4_connect_failed();
                yt_http = http.clone();
                watch_res = innertube::watch(&yt_http, video_id, cfg, session).await;
            }
        }
        match watch_res {
            Ok((mut data, client)) => {
                let had_direct_formats = !data.video_formats.is_empty();
                let upgraded_from_hls =
                    populate_hls_variants_if_needed(http, &mut data, innertube::VISIONOS_UA).await;
                let max_h = max_watch_height(&data);
                let is_sd_capped = !data.is_live && target_h > 360 && max_h <= 360;
                let use_hls_master = data.is_live
                    || !had_direct_formats
                    || upgraded_from_hls
                    || (matches!(
                        client,
                        innertube::PlayerClient::VisionOs | innertube::PlayerClient::Ios
                    ) && data.hls_url.is_some());
                let source_label = if use_hls_master && data.hls_url.is_some() {
                    format!("{} HLS", client.label())
                } else {
                    client.label().to_owned()
                };

                if !use_hls_master && client == innertube::PlayerClient::Ios && !data.is_live
                    && let Some((_, _, Some(idx), video, audio)) =
                        select_and_wrap_watch_height(&data, target_h, false, None, None, 0)
                    && ios_direct_blocked(
                        http, &video, audio.as_deref(), data.video_formats[idx].content_length,
                        data.audio_content_length,
                    ).await
                {
                    blocked_hint = true;
                    ios_vod_denied = !data.is_members_only;
                    original_height = Some(data.video_formats[idx].quality_class());
                    log::warn!("iOS direct tracks for {video_id} returned HTTP 403 before proxy registration; trying native fallbacks");
                }

                let ios_hls_failed = if client == innertube::PlayerClient::Ios && !data.is_live
                    && let Some(hls) = data.hls_url.as_deref()
                    {
                    !probe_selected_vod_hls(http, hls, target_h, innertube::VISIONOS_UA, proxy).await
                } else {
                    false
                };
                // Verify the alternative before replacing any of the original tracks.
                let recovered = if (ios_hls_failed || (original_height.is_some() && ios_vod_denied))
                    && !cancel_check.is_some_and(|cancelled| cancelled())
                {
                    let ok = recover_visionos_vod(http, &mut data, target_h, None, async {
                        innertube::producer_vod(&yt_http, video_id, cfg).await?.hls_url
                    }).await.is_some();
                    log::info!("iOS Producer HLS for {video_id}: verified={ok}");
                    ok
                } else {
                    false
                };

                if use_hls_master || recovered {
                    if data.is_live {
                        if let (Some(p), Some(dvr)) =
                            (proxy, data.live_dvr.as_ref().filter(|d| d.is_dvr_enabled))
                        {
                            if let Some(probe_url) = dvr.probe_url() {
                                let probe_http = yt_core::proxy::client_for_url(http, probe_url);
                                let eff_ua = if dvr.user_agent.is_empty() {
                                    innertube::VISIONOS_UA
                                } else {
                                    dvr.user_agent.as_str()
                                };
                                if let Some(head) = yt_core::live_dvr::probe_live_dvr_head(
                                    &probe_http,
                                    probe_url,
                                    eff_ua,
                                )
                                .await
                                {
                                    let mut dvr_info = dvr.clone();
                                    if dvr_info.user_agent.is_empty() {
                                        dvr_info.user_agent = eff_ua.to_owned();
                                    }
                                    if let Some(urls) =
                                        p.register_live_dvr(dvr_info, head, target_h, None)
                                    {
                                        if let Some(v_lcat) = urls.selected_video_lcat_url {
                                            let hint_idx = if quality != PreferredQuality::Best4K {
                                                pick_format_index(&data.video_formats, target_h)
                                            } else {
                                                None
                                            };
                                            log::info!(
                                                "Live DVR enabled for {video_id} ({}): head_sq={} start_sq={} window={:.0}s ({}h)",
                                                client.label(),
                                                urls.window.head_sq,
                                                urls.window.start_sq,
                                                urls.window.total_secs,
                                                (urls.window.total_secs / 3600.0).round()
                                            );
                                            if po_mode == PoTokenMode::Auto {
                                                potoken.close_if_running();
                                            }
                                            return Ok(Response::WatchReady {
                                                selected_video_url: v_lcat,
                                                selected_audio_url: urls.selected_audio_lcat_url,
                                                selected_format_idx: hint_idx,
                                                data: Box::new(data),
                                                used_ytdlp: false,
                                                stream_source: format!("{} DVR", client.label()),
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if let Some(hls) = data.hls_url.clone() {
                        let hls_alive = if client == innertube::PlayerClient::Ios && !data.is_live {
                            !ios_hls_failed
                        } else if !data.is_live && proxy.is_some() {
                            probe_selected_vod_hls(http, &hls, target_h, innertube::VISIONOS_UA, proxy).await
                        } else {
                            upgraded_from_hls || probe_url_ok(http, &hls, innertube::VISIONOS_UA).await
                        };
                        let selected = if recovered {
                            Some((hls, "InnerTube (iOS Producer) HLS".to_owned()))
                        } else if hls_alive {
                            Some((hls, source_label.clone()))
                        } else if client == innertube::PlayerClient::VisionOs
                            && !cancel_check.is_some_and(|cancelled| cancelled())
                        {
                            let ios = recover_visionos_vod(
                                http, &mut data, target_h, None,
                                innertube::ios_vod_manifest(&yt_http, video_id, cfg),
                            ).await;
                            if let Some(url) = ios {
                                log::info!("iOS HLS recovered {video_id} after VisionOS preflight failed");
                                Some((url, format!("{} HLS", innertube::PlayerClient::Ios.label())))
                            } else if !data.is_live && !data.is_members_only
                                && !cancel_check.is_some_and(|cancelled| cancelled())
                            {
                                log::info!("iOS HLS recovery unavailable for {video_id}; trying iOS Producer HLS");
                                let prod = recover_visionos_vod(http, &mut data, target_h, None, async {
                                    innertube::producer_vod(&yt_http, video_id, cfg).await?.hls_url
                                }).await.map(|url| (url, "InnerTube (iOS Producer) HLS".to_owned()));
                                if prod.is_none() {
                                    log::info!("iOS Producer HLS recovery unavailable for {video_id}");
                                }
                                prod
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        if let Some((hls, source_label)) = selected {
                            let max_h = max_watch_height(&data);
                            let is_sd_capped = !data.is_live && keep_as_backup(target_h, max_h, original_height.map(|h| h.min(target_h)));
                            let short_replay = if !data.is_live
                                && data.duration_secs.is_finite()
                                && data.duration_secs > 2.0 * 3600.0
                                && client == innertube::PlayerClient::VisionOs
                            {
                                probe_hls_replay_duration(http, &hls, target_h, innertube::VISIONOS_UA, data.duration_secs)
                                    .await
                                    .filter(|(secs, _)| replay_duration_is_short(*secs, data.duration_secs))
                            } else {
                                None
                            };
                            let (short_replay, muxed) = short_replay.map_or((None, None), |(secs, track)| (Some(secs), track));
                            if short_replay.is_some() {
                                if let Some(replay) = resolve_segment_replay(
                                    http, &data, target_h, proxy, innertube::VISIONOS_UA, client.label(), muxed,
                                ).await {
                                    return Ok(replay);
                                }
                                if let Some(archive) = resolve_direct_replay(
                                    http, &data, target_h, proxy, innertube::VISIONOS_UA, client.label(),
                                ).await {
                                    return Ok(archive);
                                }
                                log::info!(
                                    "Direct replay archive candidate for {video_id}: {} video, {} audio",
                                    data.replay_archive.as_ref().map_or(0, |a| a.video_formats.len()),
                                    data.replay_archive.as_ref().map_or(0, |a| a.audio_tracks.len()),
                                );
                                expected_replay_secs = Some(data.duration_secs);
                            }
                            let hint_idx = if quality != PreferredQuality::Best4K {
                                pick_format_index(&data.video_formats, target_h)
                            } else {
                                None
                            };
                            let proxied_hls = if let Some(p) = proxy {
                                if prefetch_blocks > 0 && !data.is_live && !is_sd_capped && short_replay.is_none() {
                                    p.prefetch_hls_short(&hls, target_h);
                                }
                                p.register_hls(&hls, target_h, data.is_live)
                            } else {
                                hls
                            };
                            let resp = Response::WatchReady {
                                selected_video_url: proxied_hls,
                                selected_audio_url: None,
                                selected_format_idx: hint_idx,
                                data: Box::new(data),
                                used_ytdlp: false,
                                stream_source: if short_replay.is_some() {
                                    format!("{source_label}{PARTIAL_REPLAY_SOURCE_SUFFIX}")
                                } else {
                                    source_label.clone()
                                },
                            };
                            if let Some(duration) = short_replay {
                                log::warn!(
                                    "{source_label} replay for {video_id} contains only {duration:.0}s; trying another source"
                                );
                                short_replay_fallback = Some(resp);
                            } else if is_sd_capped {
                                log::warn!(
                                    "{source_label} for {video_id} only returned {max_h}p; keeping as SD fallback while trying WEB+jsc / yt-dlp HD"
                                );
                                sd_fallback = Some(resp);
                            } else {
                                if po_mode == PoTokenMode::Auto {
                                    potoken.close_if_running();
                                }
                                log::info!("{source_label} resolved {video_id} (max={max_h}p)");
                                return Ok(resp);
                            }
                        } else if !data.is_live && !data.is_members_only
                            && !cancel_check.is_some_and(|cancelled| cancelled())
                            && let Some((v_url, a_url, idx, max_h)) = probe_android_vr_vod(
                                &yt_http, http, video_id, cfg, &mut data, quality, target_h, proxy, prefetch_blocks,
                            ).await
                        {
                            let is_sd_capped = keep_as_backup(target_h, max_h, original_height.map(|h| h.min(target_h)));
                            let vr_source = innertube::PlayerClient::AndroidVr.label().to_owned();
                            let resp = Response::WatchReady {
                                selected_video_url: v_url,
                                selected_audio_url: a_url,
                                selected_format_idx: idx,
                                data: Box::new(data),
                                used_ytdlp: false,
                                stream_source: vr_source.clone(),
                            };
                            if is_sd_capped {
                                log::warn!(
                                    "{vr_source} for {video_id} only returned {max_h}p; keeping as SD fallback while trying WEB+jsc / yt-dlp HD"
                                );
                                sd_fallback = Some(resp);
                            } else {
                                if po_mode == PoTokenMode::Auto {
                                    potoken.close_if_running();
                                }
                                log::info!("{vr_source} direct fallback recovered {video_id} (max={max_h}p)");
                                return Ok(resp);
                            }
                        } else {
                            log::warn!(
                                "{source_label} manifest for {video_id} failed preflight; falling back to WEB+jsc"
                            );
                        }
                    }
                } else if original_height.is_none()
                    && let Some((v_url, a_url, idx, _, _)) = select_and_wrap_watch_height(
                    &data,
                    target_h,
                    quality != PreferredQuality::Best4K,
                    proxy,
                    None,
                    if is_sd_capped { 0 } else { prefetch_blocks },
                ) {
                    if is_sd_capped {
                        if data.video_formats.iter().all(|f| f.has_audio) {
                            blocked_hint = true;
                        }
                        log::warn!(
                            "{source_label} for {video_id} only returned {max_h}p; keeping as SD fallback while trying WEB+jsc / yt-dlp HD"
                        );
                        sd_fallback = Some(Response::WatchReady {
                            selected_video_url: v_url,
                            selected_audio_url: a_url,
                            selected_format_idx: idx,
                            data: Box::new(data),
                            used_ytdlp: false,
                            stream_source: source_label,
                        });
                    } else {
                        if po_mode == PoTokenMode::Auto {
                            potoken.close_if_running();
                        }
                        log::info!("{source_label} resolved {video_id} (max={max_h}p)");
                        return Ok(Response::WatchReady {
                            selected_video_url: v_url,
                            selected_audio_url: a_url,
                            selected_format_idx: idx,
                            data: Box::new(data),
                            used_ytdlp: false,
                            stream_source: source_label,
                        });
                    }
                }
            }
            Err(inner_err) => {
                let inner_msg = format!("{inner_err:#}");
                if let Some(reason) = parse_live_stream_offline_reason(&inner_msg) {
                    log::info!("Upcoming livestream waiting room for {video_id}: {reason}");
                    let resp = build_waiting_room_response(
                        http,
                        video_id,
                        cfg,
                        session,
                        None,
                        reason,
                    )
                    .await;
                    return Ok(resp);
                }
                let lc = inner_msg.to_ascii_lowercase();
                strict_auth = lc.contains("confirm your age")
                    || lc.contains("age-restricted")
                    || lc.contains("members-only")
                    || lc.contains("members on level")
                    || lc.contains("join this channel")
                    || lc.contains("private video")
                    || lc.contains("requires payment");
                let ip_bot_blocked = is_anon_ip_bot_block(&inner_msg);
                blocked_hint = ip_bot_blocked
                    || ytdlp::is_auth_required_error(&inner_msg)
                    || inner_msg.contains("UNPLAYABLE");
                if ip_bot_blocked {
                    mark_anon_bot_blocked();
                }
                log::warn!("InnerTube watch failed ({inner_msg}), trying native TVHTML5/WEB_SAFARI/WEB+jsc");
            }
        }
    } else if skip_anon {
        let reason = if force_skip_anon { "stream recovery" } else { "IP cooldown" };
        log::info!("Skipping anonymous player for {video_id} ({reason})");
        blocked_hint = true;
    }

    if !allow_ytdlp && short_replay_fallback.is_some() {
        log::info!("Deferring partial replay {video_id} to full playback resolution");
        anyhow::bail!("Partial replay {video_id} skipped for background prefetch");
    }

    // After an iOS VOD denial, prepare the fallback while Safari and TV are
    // still being checked. Keep ordinary playback and prefetch native-first.
    let overlap = ios_vod_denied
        && session.is_some()
        && allow_ytdlp
        && !strict_auth
        && sd_fallback.is_none()
        && expected_replay_secs.is_none()
        && po_mode == PoTokenMode::Auto;
    let recovery_floor = overlap.then(|| retry_quality_floor(target_h, original_height));
    let hd_ready = tokio::sync::Notify::new();
    let fallback_tokens = OnceLock::new();
    let native = resolve_web_native(
        &yt_http,
        http,
        data_dir,
        video_id,
        quality,
        target_h,
        cfg,
        session,
        proxy,
        potoken,
        jsc,
        po_mode,
        blocked_hint || po_mode == PoTokenMode::On,
        strict_auth,
        prefetch_blocks,
        allow_ytdlp,
        recovery_floor,
        &hd_ready,
        &fallback_tokens,
        cancel_check,
    );
    let early = async {
        if cancel_check.is_some_and(|cancelled| cancelled()) {
            return None;
        }
        log::info!("Preparing yt-dlp alongside Safari/TV after iOS denial for {video_id}");
        let started = std::time::Instant::now();
        // The parallel path only runs in Auto mode after a confirmed denial.
        // Mint once here instead of asking the yt-dlp wrapper to do it eagerly.
        let pair = mint_po_tokens_if_needed(http, cfg, session, potoken, video_id).await;
        if cancel_check.is_some_and(|cancelled| cancelled()) {
            return None;
        }
        if let Some(tokens) = pair.as_ref() {
            let _ = fallback_tokens.set(tokens.clone());
        }
        let result = resolve_ytdlp_with_potoken(
            http, data_dir, video_id, target_h, cfg, session, potoken, po_mode, false, false, pair,
        ).await;
        log::info!("Parallel yt-dlp for {video_id} finished in {}ms (ok={})",
            started.elapsed().as_millis(), result.is_ok());
        Some(result)
    };
    tokio::pin!(early);
    // Native results retain priority. Keep an in-flight fallback for reuse only if needed.
    let mut finished = None;
    let (web_res, next_json, minted_pot, hard_err) = if overlap {
        tokio::pin!(native);
        tokio::select! {
            biased;
            result = &mut native => result,
            result = &mut early => {
                if let Some(Ok(yt)) = &result {
                    if ytdlp::max_stream_height(yt) >= target_h.clamp(720, 1080).max(recovery_floor.unwrap_or(720)) {
                        hd_ready.notify_one();
                    }
                }
                finished = Some(result);
                native.await
            }
        }
    } else {
        native.await
    };
    if cancel_check.is_some_and(|cancelled| cancelled()) {
        anyhow::bail!("Stream resolve superseded for {video_id}");
    }
    if let Some(msg) = hard_err {
        anyhow::bail!("{msg}");
    }
    let web_res = if let (
        Some(expected),
        Some(Response::WatchReady {
            data, selected_video_url, selected_audio_url, stream_source, ..
        }),
    ) = (expected_replay_secs, web_res.as_ref()) {
        let ua = stream_ua_for_source(stream_source, false).unwrap_or(innertube::VISIONOS_UA);
        if let Some(replay) = resolve_segment_replay(http, data, target_h, proxy, ua, stream_source, None).await {
            return Ok(replay);
        }
        if let Some(archive) = resolve_direct_replay(http, data, target_h, proxy, ua, stream_source).await {
            return Ok(archive);
        }
        log::info!(
            "Web direct replay archive candidate for {video_id}: {} video, {} audio",
            data.replay_archive.as_ref().map_or(0, |a| a.video_formats.len()),
            data.replay_archive.as_ref().map_or(0, |a| a.audio_tracks.len()),
        );
        let probe_track = |url: Option<&str>| {
            let url = url.filter(|url| is_hls_replay_url(url)).map(str::to_owned);
            async move {
                match url {
                    Some(url) => Some(probe_hls_replay_duration(http, &url, target_h, ua, expected).await.map(|p| p.0)),
                    None => None,
                }
            }
        };
        let (video, audio) = tokio::join!(
            probe_track(Some(selected_video_url)),
            probe_track(selected_audio_url.as_deref()),
        );
        // Content from another player client can be the same truncated rendition.
        // Delay accepting incomplete or unverified HLS while the original fallback remains available.
        let incomplete_hls = [video, audio]
            .into_iter()
            .flatten()
            .any(|duration| duration.is_none_or(|secs| replay_duration_is_short(secs, expected)));
        let incomplete_direct = video.is_none()
            && audio.is_none()
            && !data.is_live
            && replay_duration_is_short(data.duration_secs, expected);
        let incomplete = incomplete_hls || incomplete_direct;
        if incomplete {
            log::warn!(
                "{stream_source} replay for {video_id} is short or could not be verified (video={video:?}, audio={audio:?}, expected={expected:.0}s); trying next source"
            );
            None
        } else {
            web_res
        }
    } else {
        web_res
    };
    match web_res {
        Some(Response::WatchReady { ref data, .. })
            if !data.is_live && keep_as_backup(target_h, max_watch_height(data), recovery_floor) =>
        {
            if sd_fallback.is_none() {
                sd_fallback = web_res;
            }
        }
        Some(resp) => return Ok(resp),
        None => {}
    };

    if !allow_ytdlp {
        if let Some(fallback) = sd_fallback {
            return Ok(fallback);
        }
        anyhow::bail!(
            "Native InnerTube stream unavailable for {video_id} (yt-dlp skipped for background prefetch)"
        );
    }

    if cancel_check.is_some_and(|cancelled| cancelled()) {
        anyhow::bail!("Stream resolve superseded for {video_id}");
    }
    if let (Some(expected), Some(mut fallback)) =
        (expected_replay_secs, short_replay_fallback.take())
    {
        if let Response::WatchReady {
            data, selected_video_url, selected_format_idx, stream_source, ..
        } = &mut fallback {
            if let Some(hls) = recover_visionos_vod(
                http,
                data,
                target_h,
                Some(expected),
                innertube::ios_vod_manifest(&yt_http, video_id, cfg),
            ).await {
                *selected_video_url = proxy
                    .map(|p| p.register_hls(&hls, target_h, false))
                    .unwrap_or(hls);
                *selected_format_idx = if quality != PreferredQuality::Best4K {
                    pick_format_index(&data.video_formats, target_h)
                } else {
                    None
                };
                *stream_source = format!("{} HLS", innertube::PlayerClient::Ios.label());
                log::info!("iOS HLS verified full replay for {video_id}");
            } else {
                log::warn!("Full native replay unavailable for {video_id}; playing partial replay");
            }
        }
        if cancel_check.is_some_and(|cancelled| cancelled()) {
            anyhow::bail!("Stream resolve superseded for {video_id}");
        }
        return Ok(fallback);
    }

    log::warn!("Native TVHTML5/WEB_SAFARI/WEB+jsc fallback unavailable for {video_id}, falling back to yt-dlp");
    if let Some((tx, wake)) = fallback_notify {
        let _ = tx.send(Response::FallbackToYtdlp {
            video_id: video_id.to_owned(),
        });
        wake();
    }
    let prepared = if overlap {
        match finished {
            Some(result) => result,
            None => early.await,
        }
    } else {
        None
    };
    let resolved = match prepared {
        Some(result) => result,
        None => resolve_ytdlp_with_potoken(
            http, data_dir, video_id, target_h, cfg, session, potoken, po_mode,
            blocked_hint, strict_auth, minted_pot,
        ).await,
    };
    if cancel_check.is_some_and(|cancelled| cancelled()) {
        anyhow::bail!("Stream resolve superseded for {video_id}");
    }
    let yt = match resolved {
        Ok(yt) => yt,
        Err(err) => {
            if let Some(fallback) = sd_fallback {
                log::warn!("yt-dlp failed for {video_id} ({err:#}); using retained native stream");
                return Ok(fallback);
            }
            return Err(err);
        }
    };
    let yt_max_h = ytdlp::max_stream_height(&yt);
    if po_mode == PoTokenMode::Auto && !yt.source_label.contains("+ PO") {
        potoken.close_if_running();
    }
    log::info!(
        "yt-dlp fallback resolved {video_id} (strategy={}, max={}p, formats={})",
        yt.source_label,
        yt_max_h,
        yt.video_formats.len()
    );
    if target_h > 360 && yt_max_h == 0 {
        if let Some(fallback) = sd_fallback {
            log::warn!("yt-dlp returned no sized video formats for {video_id}; using retained native stream");
            return Ok(fallback);
        }
    }
    let next_opt = next_json.and_then(|v| innertube::watch_data_from_next(video_id, &v));
    let mut data = next_opt.unwrap_or_else(|| WatchData {
        creators: Vec::new(),
        id: video_id.to_owned(),
        title: format!("Video {video_id}"),
        channel: "Unknown".to_owned(),
        channel_id: None,
        channel_avatar_url: None,
        subscribers_text: String::new(),
        views_text: String::new(),
        published_text: String::new(),
        likes_text: String::new(),
        dislikes_text: None,
        is_liked: false,
        is_disliked: false,
        is_subscribed: false,
        notifications: ChannelNotificationParams::default(),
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
        transcript_params: None,
        chapters: Vec::new(),
        heatmap: Vec::new(),
        storyboard: None,
        comments_token: None,
        comments_count_text: String::new(),
        live_chat_token: None,
        related: Vec::new(),
        related_chips: Vec::new(),
        related_continuation: None,
        is_live: false,
        live_dvr: None,
        upcoming_waiting_message: None,
        is_members_only: false,
        resume_secs: None,
        loudness_db: None,
    });
    if let Some(t) = yt.title.as_deref().filter(|s| !s.is_empty()) {
        if data.title.starts_with("Video ") || data.title.is_empty() {
            data.title = t.to_owned();
        }
    }
    if let Some(c) = yt.channel.as_deref().filter(|s| !s.is_empty()) {
        if data.channel == "Unknown" || data.channel.is_empty() {
            data.channel = c.to_owned();
        }
    }
    if data.channel_id.is_none() {
        data.channel_id = yt.channel_id.clone();
    }
    if data.description.is_empty() && !yt.description.is_empty() {
        data.description = yt.description.clone();
    }
    if data.duration_secs <= 0.0 {
        data.duration_secs = yt.duration_secs;
    }
    let (selected_video_url, selected_audio_url, fmt_idx, yt_source_label) =
        apply_ytdlp_streams(&mut data, yt, quality, proxy, prefetch_blocks);
    Ok(Response::WatchReady {
        selected_video_url,
        selected_audio_url,
        selected_format_idx: fmt_idx,
        data: Box::new(data),
        used_ytdlp: true,
        stream_source: yt_source_label,
    })
}

pub fn pick_format_index(formats: &[VideoFormat], max_height: u32) -> Option<usize> {
    if formats.is_empty() {
        return None;
    }
    formats
        .iter()
        .position(|f| f.quality_class() <= max_height && !f.has_audio)
        .or_else(|| formats.iter().position(|f| f.quality_class() <= max_height))
        .or_else(|| Some(formats.len() - 1))
}

fn preferred_variant(
    formats: &[VideoFormat],
    base_idx: usize,
    preference: yt_core::codec::PreferredCodec,
) -> Option<usize> {
    let base = formats.get(base_idx)?;
    formats.iter().position(|f| {
        f.height == base.height && f.width == base.width && f.fps == base.fps
            && f.has_audio == base.has_audio && preference.matches(&f.mime)
    })
}

/// On long VODs (>= 30 min), prefer VP9 (WebM, single `Cues` index) over H.264 fMP4
/// at the same top resolution so FFmpeg doesn't scan hundreds of `moof`/`sidx` boxes on seeks.
pub fn pick_format_index_for_duration(
    formats: &[VideoFormat],
    max_height: u32,
    duration_secs: f64,
) -> Option<usize> {
    let base_idx = pick_format_index(formats, max_height)?;
    let preference = yt_core::codec::PreferredCodec::current();
    if preference != yt_core::codec::PreferredCodec::Auto {
        if let Some(idx) = preferred_variant(formats, base_idx, preference) {
            return Some(idx);
        }
        log::info!("Preferred codec {} unavailable at {}p{}; using default",
            preference.label(), formats[base_idx].quality_class(), formats[base_idx].fps);
    }
    if duration_secs >= 1800.0 {
        let target_h = formats[base_idx].quality_class();
        if let Some(vp9_idx) = formats.iter().position(|f| {
            !f.has_audio && f.quality_class() == target_h && f.codec_family() == "VP9"
        }) {
            return Some(vp9_idx);
        }
    }
    Some(base_idx)
}

#[cfg(test)]
mod tests {
    use super::is_anon_ip_bot_block;

    #[test]
    fn recovery_keeps_lower_quality_until_hd_fallback_finishes() {
        use super::keep_as_backup;
        assert!(keep_as_backup(1080, 720, Some(1080)));
        assert!(!keep_as_backup(1080, 1080, Some(1080)));
        assert!(!keep_as_backup(1080, 720, Some(720)));
        assert!(!keep_as_backup(1080, 720, None));
        assert!(keep_as_backup(1080, 360, None));
        assert!(!keep_as_backup(360, 360, None));
    }

    #[test]
    fn tv_compatibility_is_limited_to_reload_errors() {
        assert!(super::tv_reload_requested("UNPLAYABLE: The page needs to be reloaded."));
        assert!(!super::tv_reload_requested("LOGIN_REQUIRED: Sign in"));
        assert!(!super::tv_reload_requested("UNPLAYABLE: Private video"));
        assert!(!super::tv_reload_requested("network timeout"));
    }

    #[test]
    fn visionos_retry_respects_requested_and_known_quality() {
        use super::retry_quality_floor;
        assert_eq!(retry_quality_floor(2160, Some(1080)), 1080);
        assert_eq!(retry_quality_floor(1080, Some(720)), 720);
        assert_eq!(retry_quality_floor(480, Some(1080)), 480);
        assert_eq!(retry_quality_floor(1080, None), 720);
        assert_eq!(retry_quality_floor(1080, Some(360)), 720);
    }

    #[test]
    fn preferred_codec_preserves_quality_fps_and_audio_layout() {
        use yt_core::codec::PreferredCodec::*;
        let format = |height, fps, codec: &str, has_audio| super::VideoFormat {
            itag: 1, url: String::new(), mime: codec.into(), width: height * 16 / 9,
            height, fps, bitrate: 1, content_length: 0, has_audio,
        };
        let formats = [
            format(1080, 60, "avc1", false),
            format(720, 60, "av01", false),
            super::VideoFormat { width: 1920, ..format(720, 60, "av01", false) },
            format(1080, 30, "av01", false),
            format(1080, 60, "av01", true),
            format(1080, 60, "vp09", false),
        ];
        assert_eq!(super::preferred_variant(&formats, 0, Av1), None);
        assert_eq!(super::preferred_variant(&formats, 0, Vp9), Some(5));
        assert_eq!(super::preferred_variant(&formats, 0, H264), Some(0));
        assert_eq!(super::preferred_variant(&formats, 0, Auto), None);
    }

    #[test]
    fn replay_sequence_requires_a_consistent_numbered_tail() {
        use std::fmt::Write;
        let mut text = String::from("#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:769\n");
        for i in 769..4369 {
            writeln!(text, "#EXTINF:2.0,\nhttps://example.test/sq/{i}/seg.ts").unwrap();
        }
        text.push_str("#EXT-X-ENDLIST\n");
        let track = super::replay_sequence(&text, 8738.0, "ua").unwrap();
        assert_eq!(track.count, 4369);
        assert_eq!(track.url(0), "https://example.test/sq/0/seg.ts");
        assert!(super::replay_sequence(&text, 9000.0, "ua").is_none());
        for bad in [text.replace("/770/", "/772/"), text.replace("/770/", "/770/other/"),
                    text.replace("#EXTM3U", "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128")] {
            assert!(super::replay_sequence(&bad, 8738.0, "ua").is_none());
        }
    }

    #[test]
    fn long_replay_detects_a_two_hour_hls_window() {
        let short = format!("#EXTM3U\n{}#EXT-X-ENDLIST\n", "#EXTINF:6.0,\nsegment.ts\n".repeat(1200));
        let full = format!("#EXTM3U\n{}#EXT-X-ENDLIST\n", "#EXTINF:6.0,\nsegment.ts\n".repeat(3000));

        let short_secs = super::hls_media_duration(&short).unwrap();
        let full_secs = super::hls_media_duration(&full).unwrap();
        assert_eq!(short_secs, 7200.0);
        assert!(super::replay_duration_is_short(short_secs, 18_000.0));
        assert!(!super::replay_duration_is_short(full_secs, 18_000.0));
        assert!(!super::replay_duration_is_short(short_secs, 7200.0));
        assert!(!super::replay_duration_is_short(short_secs, 7220.0));
        assert_eq!(super::hls_media_duration("#EXTM3U\n"), None);
    }

    #[test]
    fn proxy_denials_do_not_imply_an_ip_block() {
        assert!(!is_anon_ip_bot_block("proxy chunk 3 HTTP 403"));
        assert!(!is_anon_ip_bot_block("HLS media segment HTTP 403"));
    }

    #[tokio::test]
    async fn vod_preflight_requires_the_selected_video_and_audio_segments() {
        use std::io::{BufRead, BufReader, Write};

        const MASTER: &str = concat!(
            "#EXTM3U\n",
            "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"ok\",NAME=\"Original\",URI=\"audio.m3u8\"\n",
            "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"blocked\",NAME=\"Original\",URI=\"blocked-audio.m3u8\"\n",
            "#EXT-X-STREAM-INF:BANDWIDTH=500000,RESOLUTION=256x144,AUDIO=\"ok\"\nmissing.m3u8\n",
            "#EXT-X-STREAM-INF:BANDWIDTH=1000000,RESOLUTION=640x360,AUDIO=\"ok\"\nlow.m3u8\n",
            "#EXT-X-STREAM-INF:BANDWIDTH=2000000,RESOLUTION=1280x720,AUDIO=\"ok\"\nblocked-video.m3u8\n",
            "#EXT-X-STREAM-INF:BANDWIDTH=3000000,RESOLUTION=1920x1080,AUDIO=\"blocked\"\nhigh.m3u8\n"
        );
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let master_url = format!("http://{}/master.m3u8", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            while let Ok((mut socket, _)) = listener.accept() {
                let mut lines = BufReader::new(&socket).lines().map_while(Result::ok);
                let request = lines.next().unwrap_or_default();
                let mut late_range = false;
                for line in lines {
                    late_range |= line.eq_ignore_ascii_case("Range: bytes=589824-1114111");
                    if line.is_empty() {
                        break;
                    }
                }
                let path = request.split_whitespace().nth(1).unwrap_or_default();
                let (status, body) = match path {
                    "/late" if late_range => ("403 Forbidden", String::new()),
                    "/late?range=589824-1114111" => ("403 Forbidden", String::new()),
                    "/range-only?range=0-1023" => ("403 Forbidden", String::new()),
                    p if p.starts_with("/denied") => ("403 Forbidden", String::new()),
                    "/missing.m3u8" => ("404 Not Found", String::new()),
                    "/master.m3u8" => ("200 OK", MASTER.to_owned()),
                    path if path.ends_with(".m3u8") => {
                        let name = path.trim_start_matches('/').trim_end_matches(".m3u8");
                        ("200 OK", format!("#EXTM3U\n#EXTINF:4,\n{name}.ts\n#EXT-X-ENDLIST\n"))
                    }
                    "/blocked-video.ts" | "/blocked-audio.ts" => ("403 Forbidden", String::new()),
                    _ => ("200 OK", "segment".to_owned()),
                };
                let _ = write!(
                    socket,
                    "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                if path == "/done" {
                    break;
                }
            }
        });

        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let mut results = Vec::new();
        // The first rendition is gone. A working 360p selection must still play.
        assert!(!super::probe_url_ok(&http, &master_url, "test").await);
        for height in [360, 720, 1080] {
            results.push(
                super::probe_selected_vod_hls(&http, &master_url, height, crate::innertube::VISIONOS_UA, None).await,
            );
        }
        let mut data = crate::innertube::build_watch_data("sample", serde_json::json!({}), None);
        for (height, expected) in [(1080, false), (360, true)] {
            let recovered = super::recover_visionos_vod(&http, &mut data, height, None, async {
                Some(master_url.clone())
            }).await;
            assert_eq!(recovered.is_some(), expected);
        }
        let base = master_url.trim_end_matches("/master.m3u8");
        let ok = format!("{base}/ok");
        let denied = format!("{base}/denied");
        let range_only = format!("{base}/range-only");
        assert!(!super::ios_direct_blocked(&http, &ok, Some(&range_only), 0, 0).await);
        assert!(super::ios_direct_blocked(&http, &denied, None, 0, 0).await);
        assert!(super::ios_direct_blocked(&http, &ok, Some(&denied), 0, 0).await);
        let late = format!("{base}/late");
        assert!(!super::ios_direct_blocked(&http, &late, None, 512, 0).await);
        assert!(super::ios_direct_blocked(&http, &late, None, 2_000_000, 0).await);
        assert!(super::ios_direct_blocked(&http, &ok, Some(&late), 0, 2_000_000).await);
        let done = reqwest::Url::parse(&master_url).unwrap().join("done").unwrap();
        http.get(done).send().await.unwrap();
        server.join().unwrap();
        assert_eq!(results, [true, false, false]);
    }

    #[tokio::test]
    async fn android_vr_direct_fallback_checks_video_and_audio_and_keeps_metadata() {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            for stream in listener.incoming().take(20) {
                let mut socket = stream.unwrap();
                let mut lines = BufReader::new(&socket).lines().map(Result::unwrap);
                let request = lines.next().unwrap();
                let mut late_range = false;
                for line in lines {
                    late_range |= line.eq_ignore_ascii_case("Range: bytes=589824-1114111");
                    if line.is_empty() {
                        break;
                    }
                }
                let path = request.split_whitespace().nth(1).unwrap_or_default();
                let (status, body) = match path {
                    p if p.starts_with("/denied") => ("403 Forbidden", ""),
                    "/late" if late_range => ("403 Forbidden", ""),
                    "/late?range=589824-1114111" => ("403 Forbidden", ""),
                    "/done" => ("200 OK", "ok"),
                    _ => ("200 OK", "media"),
                };
                let _ = write!(
                    socket,
                    "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                if path == "/done" {
                    break;
                }
            }
        });
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let mut data = crate::innertube::build_watch_data(
            "2dSyXRzXVqY",
            serde_json::json!({"videoDetails": {"title": "Original Title"}}),
            None,
        );
        data.hls_url = Some(format!("{base}/broken.m3u8"));
        let denied_vr = crate::innertube::build_watch_data(
            "2dSyXRzXVqY",
            serde_json::json!({
                "videoDetails": {"title": "VR Title"},
                "streamingData": {
                    "adaptiveFormats": [
                        {"itag": 137, "url": format!("{base}/denied-v"), "mimeType": "video/mp4; codecs=\"avc1\"", "width": 1920, "height": 1080},
                        {"itag": 140, "url": format!("{base}/ok-a"), "mimeType": "audio/mp4; codecs=\"mp4a\""}
                    ]
                }
            }),
            None,
        );
        assert!(
            super::probe_android_vr_vod_data(
                &http,
                &mut data,
                denied_vr,
                crate::model::PreferredQuality::P1080,
                1080,
                None,
                0,
            )
            .await
            .is_none()
        );
        assert!(data.hls_url.is_some());
        let late_vr = crate::innertube::build_watch_data(
            "2dSyXRzXVqY",
            serde_json::json!({
                "videoDetails": {"title": "VR Title"},
                "streamingData": {
                    "adaptiveFormats": [
                        {"itag": 137, "url": format!("{base}/late"), "mimeType": "video/mp4; codecs=\"avc1\"", "width": 1920, "height": 1080, "contentLength": "2000000"},
                        {"itag": 140, "url": format!("{base}/ok-a"), "mimeType": "audio/mp4; codecs=\"mp4a\""}
                    ]
                }
            }),
            None,
        );
        assert!(
            super::probe_android_vr_vod_data(
                &http,
                &mut data,
                late_vr,
                crate::model::PreferredQuality::P1080,
                1080,
                None,
                0,
            )
            .await
            .is_none()
        );
        assert!(data.hls_url.is_some());
        let ok_vr = crate::innertube::build_watch_data(
            "2dSyXRzXVqY",
            serde_json::json!({
                "videoDetails": {"title": "VR Title"},
                "streamingData": {
                    "adaptiveFormats": [
                        {"itag": 137, "url": format!("{base}/ok-v"), "mimeType": "video/mp4; codecs=\"avc1\"", "width": 1920, "height": 1080},
                        {"itag": 140, "url": format!("{base}/ok-a"), "mimeType": "audio/mp4; codecs=\"mp4a\""}
                    ]
                }
            }),
            None,
        );
        let recovered = super::probe_android_vr_vod_data(
            &http,
            &mut data,
            ok_vr,
            crate::model::PreferredQuality::P1080,
            1080,
            None,
            0,
        )
        .await;
        assert!(recovered.is_some());
        let (v_url, a_url, idx, max_h) = recovered.unwrap();
        assert!(v_url.ends_with("/ok-v"));
        assert_eq!(a_url.as_deref(), Some(format!("{base}/ok-a").as_str()));
        assert_eq!(idx, Some(0));
        assert_eq!(max_h, 1080);
        assert_eq!(data.title, "Original Title");
        assert!(data.hls_url.is_none());
        http.get(format!("{base}/done")).send().await.unwrap();
        server.join().unwrap();
    }

    #[tokio::test]
    async fn missing_vod_master_recovers_only_after_a_working_media_segment() {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            for stream in listener.incoming().take(12) {
                let mut socket = stream.unwrap();
                let mut lines = BufReader::new(&socket).lines().map(Result::unwrap);
                let request = lines.next().unwrap();
                for line in lines {
                    if line.is_empty() { break; }
                }
                let (status, body) = match request.split_whitespace().nth(1).unwrap() {
                    "/bad/master.m3u8" | "/ok/master.m3u8" | "/clipped/master.m3u8" | "/archive/master.m3u8" =>
                        ("200 OK", "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=4000000,RESOLUTION=1920x1080\nvideo.m3u8\n"),
                    "/bad/video.m3u8" | "/ok/video.m3u8" =>
                        ("200 OK", "#EXTM3U\n#EXTINF:4,\nsegment.ts\n#EXT-X-ENDLIST\n"),
                    "/bad/segment.ts" => ("403 Forbidden", ""),
                    "/clipped/video.m3u8" =>
                        ("200 OK", "#EXTM3U\n#EXTINF:7200,\nsegment.ts\n#EXT-X-ENDLIST\n"),
                    "/archive/video.m3u8" =>
                        ("200 OK", "#EXTM3U\n#EXTINF:8738,\nsegment.ts\n#EXT-X-ENDLIST\n"),
                    "/ok/segment.ts" | "/archive/segment.ts" => ("200 OK", "media"),
                    _ => ("404 Not Found", ""),
                };
                write!(socket, "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let old = format!("{base}/expired.m3u8");
        let mut data = crate::innertube::build_watch_data(
            "F11k33TLfvU", serde_json::json!({"videoDetails": {"title": "Original"}}), None,
        );
        data.hls_url = Some(old.clone());
        for (live, members) in [(true, false), (false, true)] {
            data.is_live = live;
            data.is_members_only = members;
            assert!(super::recover_visionos_vod(&http, &mut data, 1080, None, async {
                panic!("restricted or live streams must not request another manifest")
            }).await.is_none());
        }
        data.is_live = false;
        data.is_members_only = false;
        assert!(!super::probe_url_ok(&http, &old, "test").await);
        for path in ["bad", "ok"] {
            let url = format!("{base}/{path}/master.m3u8");
            let result = super::recover_visionos_vod(&http, &mut data, 1080, None, async {
                Some(url.clone())
            }).await;
            assert_eq!(result.is_some(), path == "ok");
            assert_eq!(data.hls_url.as_ref(), Some(if path == "ok" { &url } else { &old }));
        }
        for (path, usable) in [("clipped", false), ("archive", true)] {
            let url = format!("{base}/{path}/master.m3u8");
            let previous = data.hls_url.clone();
            let result = super::recover_visionos_vod(
                &http, &mut data, 1080, Some(8738.0), async { Some(url.clone()) },
            ).await;
            assert_eq!(result.is_some(), usable);
            assert_eq!(data.hls_url, if usable { Some(url) } else { previous });
        }
        assert_eq!(data.title, "Original");
        assert_eq!(super::max_watch_height(&data), 1080);
        server.join().unwrap();
    }

    #[test]
    fn anon_ip_bot_block_ignores_per_video_restrictions() {
        assert!(!is_anon_ip_bot_block(
            "UNPLAYABLE: This video is available to this channel's members on level: Bocah Nanas (or any higher level). Join this YouTube channel from your computer or mobile app."
        ));
        assert!(!is_anon_ip_bot_block(
            "UNPLAYABLE: Join this channel from your computer or mobile app to get access to members-only content like this video."
        ));
        assert!(!is_anon_ip_bot_block(
            "LOGIN_REQUIRED: Sign in to confirm your age"
        ));
        assert!(!is_anon_ip_bot_block(
            "LOGIN_REQUIRED: This video is private"
        ));
        assert!(!is_anon_ip_bot_block(
            "UNPLAYABLE: The uploader has not made this video available in your country"
        ));
        assert!(!is_anon_ip_bot_block(
            "UNPLAYABLE: This video requires payment to watch"
        ));
    }

    #[test]
    fn anon_ip_bot_block_detects_bot_checks() {
        assert!(is_anon_ip_bot_block(
            "LOGIN_REQUIRED: Sign in to confirm you're not a bot"
        ));
        assert!(is_anon_ip_bot_block(
            "LOGIN_REQUIRED: Sign in to confirm you’re not a bot"
        ));
        assert!(is_anon_ip_bot_block("LOGIN_REQUIRED: Stream unavailable"));
    }
}
