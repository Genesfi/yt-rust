mod channel;
mod comments;
mod feeds;
mod live_chat;
mod notifications;
mod parsers;
mod playlists;
mod related;
mod search;
mod shorts;
mod transcript;
mod watch;

#[cfg(test)]
mod tests;

pub use channel::*;
pub use comments::*;
pub use feeds::*;
pub use live_chat::*;
pub use notifications::*;
pub use playlists::*;
pub use related::*;
pub use search::*;
pub use shorts::*;
pub use transcript::*;
pub use watch::*;

use std::time::Duration;

use serde_json::{Value, json};

use crate::auth::Session;
use crate::model::{CommunityPost, FeedChip, VideoItem};
use self::parsers::local_utc_offset_minutes;

const YT_GLOBAL_EMOJI_CHANNEL_ID: &str = "UCkszU2WH9gy1mb0dV-11UJg";

const ORIGIN: &str = "https://www.youtube.com";
pub const WEB_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36";
pub const WEB_SAFARI_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/15.5 Safari/605.1.15,gzip(gfe)";
pub const TV_UA: &str = "Mozilla/5.0 (ChromiumStylePlatform) Cobalt/25.lts.30.1034943-gold (unlike Gecko), Unknown_TV_Unknown_0/Unknown (Unknown, Unknown)";
const TV_CLIENT_VERSION: &str = "7.20260707.07.00";
const FALLBACK_WEB_VERSION: &str = "2.20261001.00.00";
pub const VISIONOS_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
const CONSENT_COOKIE: &str = "SOCS=CAISAiAD";

#[derive(Clone, Debug)]
pub struct WebConfig {
    pub client_version: String,
    pub visitor_data: Option<String>,
    pub gl: String,
    pub delegated_session_id: Option<String>,
    pub datasync_id: Option<String>,
}

impl Default for WebConfig {
    fn default() -> Self {
        Self {
            client_version: FALLBACK_WEB_VERSION.to_owned(),
            visitor_data: None,
            gl: "US".to_owned(),
            delegated_session_id: None,
            datasync_id: None,
        }
    }
}

impl WebConfig {
    /// Returns the BotGuard GVS PO-token binding identifier for signed-in WEB playback:
    /// Brand Account `delegated_session_id` first, then normalized `DATASYNC_ID` (before `||`),
    /// falling back to `visitor_data`.
    pub fn auth_po_binding_id(&self) -> Option<&str> {
        self.delegated_session_id
            .as_deref()
            .filter(|s| !s.is_empty())
            .or_else(|| self.datasync_id.as_deref().filter(|s| !s.is_empty()))
            .or_else(|| self.visitor_data.as_deref().filter(|s| !s.is_empty()))
    }
}

#[derive(Default)]
pub struct FeedPage {
    pub items: Vec<VideoItem>,
    pub posts: Vec<CommunityPost>,
    pub home_sections: Vec<crate::model::ChannelHomeSection>,
    pub chips: Vec<FeedChip>,
    pub continuation: Option<String>,
    pub visitor_data: Option<String>,
    pub is_fallback_trending: bool,
}

/// Extract `(mix_playlist_id, optional_video_id)` when a URL or ID refers to a YouTube Mix (`RD...`).
pub fn extract_mix_list_id(input: &str) -> Option<(String, Option<String>)> {
    let s = input.trim();
    if s.starts_with("RD")
        && s.len() >= 4
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Some((s.to_owned(), None));
    }
    if let Ok(u) = url::Url::parse(s) {
        let host = u.host_str().unwrap_or_default().to_ascii_lowercase();
        if host.contains("youtube.com") || host.contains("youtu.be") || host.contains("youtube-nocookie.com") {
            let list = u
                .query_pairs()
                .find(|(k, _)| k == "list")
                .map(|(_, v)| v.into_owned())
                .filter(|id| id.starts_with("RD"));
            if let Some(pid) = list {
                let vid = extract_video_id(s);
                return Some((pid, vid));
            }
        }
    }
    None
}

pub fn extract_video_id(input: &str) -> Option<String> {
    let s = input.trim();
    if s.len() == 11
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Some(s.to_owned());
    }
    if let Ok(u) = url::Url::parse(s) {
        let host = u.host_str().unwrap_or_default().to_ascii_lowercase();
        if host.contains("youtu.be") {
            let seg = u.path_segments()?.next()?;
            if seg.len() == 11 {
                return Some(seg.to_owned());
            }
        }
        if host.contains("youtube.com") || host.contains("youtube-nocookie.com") {
            if let Some((_, v)) = u.query_pairs().find(|(k, _)| k == "v") {
                if !v.is_empty() {
                    return Some(v.into_owned());
                }
            }
            let mut segs = u.path_segments()?;
            if let Some(first) = segs.next() {
                if matches!(first, "shorts" | "embed" | "live") {
                    if let Some(id) = segs.next() {
                        if !id.is_empty() {
                            return Some(id.to_owned());
                        }
                    }
                }
            }
        }
    }
    None
}

/// Extracts a playlist browseId (e.g. `VLPL...`) from a YouTube playlist URL or `list=` query.
pub fn extract_playlist_browse_id(input: &str) -> Option<String> {
    let s = input.trim();
    if let Ok(u) = url::Url::parse(s) {
        let host = u.host_str().unwrap_or_default().to_ascii_lowercase();
        if host.contains("youtube.com") || host.contains("youtu.be") || host.contains("youtube-nocookie.com") {
            if let Some((_, list)) = u.query_pairs().find(|(k, _)| k == "list") {
                let id = list.trim();
                if !id.is_empty() && !id.starts_with("RD") {
                    return Some(if id.starts_with("VL") {
                        id.to_owned()
                    } else {
                        format!("VL{id}")
                    });
                }
            }
        }
    }
    if (s.starts_with("PL") || s.starts_with("OLAK") || s.starts_with("UU"))
        && s.len() >= 12
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Some(format!("VL{s}"));
    }
    None
}

/// Scrape live INNERTUBE_CLIENT_VERSION, VISITOR_DATA, and GL from www.youtube.com.
pub async fn fetch_web_config(
    http: &reqwest::Client,
    session: Option<&Session>,
) -> WebConfig {
    let url = match session {
        Some(s) if s.session_index > 0 => format!("{ORIGIN}/?authuser={}", s.session_index),
        _ => ORIGIN.to_owned(),
    };
    let mut req = http
        .get(&url)
        .header("User-Agent", WEB_UA)
        .timeout(Duration::from_secs(10));
    req = match session {
        Some(s) => s.sign(req, ORIGIN),
        None => req
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("Cookie", CONSENT_COOKIE),
    };
    let Ok(resp) = req.send().await else {
        return WebConfig::default();
    };
    let Ok(html) = resp.text().await else {
        return WebConfig::default();
    };

    let client_version = extract_json_str(&html, "\"INNERTUBE_CLIENT_VERSION\":\"")
        .unwrap_or_else(|| FALLBACK_WEB_VERSION.to_owned());
    let visitor_data = extract_json_str(&html, "\"VISITOR_DATA\":\"");
    let gl = extract_json_str(&html, "\"GL\":\"")
        .or_else(|| extract_json_str(&html, "\"gl\":\""))
        .filter(|g| g.len() == 2)
        .unwrap_or_else(|| "US".to_owned());
    let delegated_session_id = session
        .and_then(|s| s.delegated_session_id.as_deref())
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .or_else(|| extract_json_str(&html, "\"DELEGATED_SESSION_ID\":\""));
    let datasync_id = extract_json_str(&html, "\"DATASYNC_ID\":\"")
        .and_then(|raw| normalize_datasync_id(&raw));

    WebConfig {
        client_version,
        visitor_data,
        gl,
        delegated_session_id,
        datasync_id,
    }
}

fn normalize_datasync_id(raw: &str) -> Option<String> {
    let first = raw.split("||").next().unwrap_or(raw).trim();
    (!first.is_empty()).then(|| first.to_owned())
}

fn extract_json_str(haystack: &str, needle: &str) -> Option<String> {
    let start = haystack.find(needle)? + needle.len();
    let rest = &haystack[start..];
    let end = rest.find('"')?;
    let val = &rest[..end];
    (!val.is_empty()).then(|| val.to_owned())
}

fn web_context(cfg: &WebConfig) -> Value {
    let gl = if cfg.gl.is_empty() { "US" } else { cfg.gl.as_str() };
    let mut client = json!({
        "clientName": "WEB",
        "clientVersion": cfg.client_version,
        "hl": "en",
        "gl": gl,
        "utcOffsetMinutes": local_utc_offset_minutes(),
        "platform": "DESKTOP",
        "userAgent": WEB_UA,
        "mainAppWebInfo": {
            "graftUrl": "/",
        },
    });
    if let Some(vd) = cfg.visitor_data.as_deref().filter(|v| !v.is_empty()) {
        client["visitorData"] = json!(vd);
    }
    json!({ "client": client })
}

pub async fn post_web(
    http: &reqwest::Client,
    endpoint: &str,
    mut body: Value,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<Value> {
    body["context"] = web_context(cfg);
    let url = format!("{ORIGIN}/youtubei/v1/{endpoint}?prettyPrint=false");
    let mut req = http
        .post(url)
        .header("User-Agent", WEB_UA)
        .header("Origin", ORIGIN)
        .header("X-Origin", ORIGIN)
        .header("Referer", format!("{ORIGIN}/"))
        .header("X-YouTube-Client-Name", "1")
        .header("X-YouTube-Client-Version", &cfg.client_version)
        .timeout(Duration::from_secs(18))
        .json(&body);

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
    if let Some(vd) = cfg.visitor_data.as_deref().filter(|v| !v.is_empty()) {
        req = req.header("X-Goog-Visitor-Id", vd);
    }
    let resp = req.send().await?.error_for_status()?.json().await?;
    Ok(resp)
}

const SEARCH_CONTINUATION_PREFIX: &str = "__search__:";
const SHORTS_SEQUENCE_PARAMS: &str = "CA8%3D";

fn tag_search_continuation(tok: Option<String>) -> Option<String> {
    tok.filter(|s| !s.is_empty())
        .map(|s| format!("{SEARCH_CONTINUATION_PREFIX}{s}"))
}
