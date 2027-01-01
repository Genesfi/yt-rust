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
    SearchDurationFilter, SearchFilter, SearchSortBy, SearchSuggestion, SearchTypeFilter,
    SidebarChannel, StoryboardSpec, TranscriptCue, VideoFormat, VideoItem, WatchData,
};

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::parsers::*;

const SUGGEST_PRIMARY_URL: &str = "https://www.youtube.com/complete/search";
const SUGGEST_FALLBACK_URL: &str = "https://suggestqueries-clients6.youtube.com/complete/search";

/// Maps an ISO-3166 alpha-2 YouTube content location (`gl`) to its primary `hl` language code
/// so autocomplete predictions adapt when switching countries.
pub fn suggest_hl_for_gl(gl: &str) -> &'static str {
    match gl.trim().to_ascii_uppercase().as_str() {
        "ID" => "id",
        "MY" => "ms",
        "JP" => "ja",
        "KR" => "ko",
        "TW" => "zh-TW",
        "HK" => "zh-HK",
        "TH" => "th",
        "VN" => "vi",
        "PH" => "fil",
        "DE" | "AT" | "CH" => "de",
        "FR" | "BE" => "fr",
        "ES" | "MX" | "AR" | "CO" | "CL" | "PE" | "EC" | "VE" | "UY" | "PY" | "BO" | "CR"
        | "DO" | "GT" | "HN" | "NI" | "PA" | "PR" | "SV" => "es",
        "BR" | "PT" => "pt",
        "IT" => "it",
        "RU" | "BY" | "KZ" => "ru",
        "UA" => "uk",
        "TR" => "tr",
        "NL" => "nl",
        "PL" => "pl",
        "SE" => "sv",
        "NO" => "no",
        "DK" => "da",
        "FI" => "fi",
        "CZ" => "cs",
        "SK" => "sk",
        "HU" => "hu",
        "RO" => "ro",
        "BG" => "bg",
        "GR" | "CY" => "el",
        "HR" | "RS" | "BA" | "ME" => "hr",
        "SI" => "sl",
        "IL" => "iw",
        "SA" | "EG" | "AE" | "IQ" | "JO" | "KW" | "LB" | "LY" | "MA" | "OM" | "QA" | "TN"
        | "YE" | "BH" | "DZ" => "ar",
        "PK" => "ur",
        "BD" => "bn",
        "LK" => "si",
        "NP" => "ne",
        "KH" => "km",
        "LA" => "lo",
        "GE" => "ka",
        "AZ" => "az",
        _ => "en",
    }
}

fn clean_suggestion_text(raw: &str) -> String {
    let mut no_tags = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => no_tags.push(ch),
            _ => {}
        }
    }
    no_tags
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .trim()
        .to_owned()
}

/// Parses YouTube `complete/search` JSON (including optional XSSI `)]}'` prefix or JSONP wrapper).
/// Only marks entries as history when `type == 35` (`TYPE_PERSONALIZED_QUERY`), subtype `39`
/// (`SUBTYPE_PERSONAL`), or a delete URL (`meta.du`) is present.
pub fn parse_complete_search(raw: &str) -> Vec<SearchSuggestion> {
    let mut text = raw.trim();
    if let Some(rest) = text.strip_prefix(")]}'") {
        text = rest.split_once('\n').map_or(rest, |(_, after)| after).trim();
    }
    if text.starts_with("window.") && text.ends_with(')') {
        if let Some(open) = text.find('(') {
            text = text[open + 1..text.len() - 1].trim();
        }
    }
    if !text.starts_with('[') {
        return Vec::new();
    }
    let Ok(root) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let Some(items) = root.get(1).and_then(Value::as_array) else {
        return Vec::new();
    };

    let mut out: Vec<SearchSuggestion> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();

    for entry in items {
        let (raw_text, is_history, delete_url) = if let Some(arr) = entry.as_array() {
            let Some(s) = arr.first().and_then(Value::as_str) else {
                continue;
            };
            let type_code = arr.get(1).and_then(Value::as_i64).unwrap_or(0);
            let has_personal_subtype = arr
                .get(2)
                .and_then(Value::as_array)
                .is_some_and(|subs| subs.iter().any(|v| v.as_i64() == Some(39)));
            let delete_url = arr
                .get(3)
                .and_then(|m| m.get("du"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            let is_history = type_code == 35 || has_personal_subtype || delete_url.is_some();
            (s, is_history, delete_url)
        } else if let Some(s) = entry.as_str() {
            (s, false, None)
        } else {
            continue;
        };

        let query = clean_suggestion_text(raw_text);
        if query.is_empty() {
            continue;
        }
        let key = query.to_lowercase();
        if let Some(&idx) = seen.get(&key) {
            if let Some(existing) = out.get_mut(idx) {
                if is_history {
                    existing.is_history = true;
                }
                if existing.delete_url.is_none() && delete_url.is_some() {
                    existing.delete_url = delete_url;
                }
            }
            continue;
        }
        if out.len() >= 12 {
            continue;
        }
        seen.insert(key, out.len());
        out.push(SearchSuggestion {
            query,
            is_history,
            delete_url,
        });
    }

    out
}

async fn send_complete_search(
    http: &reqwest::Client,
    base_url: &str,
    params: &[(&str, &str)],
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<Vec<SearchSuggestion>> {
    let mut req = http
        .get(base_url)
        .query(params)
        .header("User-Agent", WEB_UA)
        .header("Origin", ORIGIN)
        .header("Referer", format!("{ORIGIN}/"))
        .timeout(Duration::from_secs(4));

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

    let raw = req.send().await?.error_for_status()?.text().await?;
    Ok(parse_complete_search(&raw))
}

pub async fn search_suggestions(
    http: &reqwest::Client,
    query: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<Vec<SearchSuggestion>> {
    let q = query.trim();
    if q.is_empty() && session.is_none() {
        return Ok(Vec::new());
    }
    let gl = if cfg.gl.trim().len() == 2 {
        cfg.gl.trim().to_ascii_uppercase()
    } else {
        "US".to_owned()
    };
    let hl = suggest_hl_for_gl(&gl);
    let cp = q.chars().count().to_string();
    let params = [
        ("client", "youtube"),
        ("ds", "yt"),
        ("gs_ri", "youtube"),
        ("xhr", "t"),
        ("ie", "utf-8"),
        ("oe", "utf-8"),
        ("gl", gl.as_str()),
        ("hl", hl),
        ("cp", cp.as_str()),
        ("q", q),
    ];

    let result = match send_complete_search(http, SUGGEST_PRIMARY_URL, &params, cfg, session).await {
        Ok(list) => Ok(list),
        Err(err) if !q.is_empty() => {
            send_complete_search(http, SUGGEST_FALLBACK_URL, &params, cfg, session)
                .await
                .map_err(|_| err)
        }
        Err(err) => Err(err),
    };
    if q.is_empty() {
        return result.map(|list| {
            list.into_iter()
                .filter(|s| s.is_history && s.delete_url.is_some())
                .collect()
        });
    }
    result
}

/// Resolves and validates a YouTube search history delete URL (`meta.du`) against trusted hosts.
pub fn resolve_delete_search_history_url(delete_url: &str) -> Option<String> {
    let trimmed = delete_url.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('/') {
        return Some(format!("{ORIGIN}{trimmed}"));
    }
    if trimmed.starts_with("https://") {
        let parsed = url::Url::parse(trimmed).ok()?;
        let host = parsed.host_str()?.to_ascii_lowercase();
        let trusted = host == "www.youtube.com"
            || host == "youtube.com"
            || host.ends_with(".youtube.com")
            || host.ends_with(".google.com");
        return trusted.then(|| trimmed.to_owned());
    }
    None
}

pub async fn delete_search_history_item(
    http: &reqwest::Client,
    delete_url: &str,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    let Some(full_url) = resolve_delete_search_history_url(delete_url) else {
        return Ok(());
    };
    let mut req = http
        .get(full_url)
        .header("User-Agent", WEB_UA)
        .header("Origin", ORIGIN)
        .header("Referer", format!("{ORIGIN}/"))
        .timeout(Duration::from_secs(5));
    req = session.sign(req, ORIGIN);
    if session
        .delegated_session_id
        .as_deref()
        .is_none_or(str::is_empty)
    {
        if let Some(page_id) = cfg
            .delegated_session_id
            .as_deref()
            .filter(|p| !p.is_empty())
        {
            req = req.header("X-Goog-PageId", page_id);
        }
    }
    if let Some(vd) = cfg.visitor_data.as_deref().filter(|v| !v.is_empty()) {
        req = req.header("X-Goog-Visitor-Id", vd);
    }
    req.send().await?.error_for_status()?;
    Ok(())
}

pub struct SearchResultPage {
    pub channels: Vec<SearchChannelResult>,
    pub items: Vec<VideoItem>,
    #[allow(dead_code)]
    pub chips: Vec<FeedChip>,
    pub continuation: Option<String>,
    pub visitor_data: Option<String>,
}

/// Encodes a `SearchFilter` into YouTube InnerTube `/youtubei/v1/search` `params` protobuf base64.
pub fn encode_search_params(filter: SearchFilter) -> Option<String> {
    let mut sub = Vec::new();
    match filter.date {
        SearchDateFilter::Anytime => {}
        SearchDateFilter::LastHour => sub.extend_from_slice(&[0x08, 1]),
        SearchDateFilter::Today => sub.extend_from_slice(&[0x08, 2]),
        SearchDateFilter::ThisWeek => sub.extend_from_slice(&[0x08, 3]),
        SearchDateFilter::ThisMonth => sub.extend_from_slice(&[0x08, 4]),
        SearchDateFilter::ThisYear => sub.extend_from_slice(&[0x08, 5]),
    }
    match filter.kind {
        SearchTypeFilter::All => {}
        SearchTypeFilter::Videos => sub.extend_from_slice(&[0x10, 1]),
        SearchTypeFilter::Channels => sub.extend_from_slice(&[0x10, 2]),
        SearchTypeFilter::Playlists => sub.extend_from_slice(&[0x10, 3]),
        SearchTypeFilter::Live => sub.extend_from_slice(&[0x40, 1]),
    }
    match filter.duration {
        SearchDurationFilter::Any => {}
        SearchDurationFilter::Short => sub.extend_from_slice(&[0x18, 1]),
        SearchDurationFilter::Medium => sub.extend_from_slice(&[0x18, 3]),
        SearchDurationFilter::Long => sub.extend_from_slice(&[0x18, 2]),
    }

    let mut proto = Vec::new();
    match filter.sort {
        SearchSortBy::Relevance => {}
        SearchSortBy::Rating => proto.extend_from_slice(&[0x08, 1]),
        SearchSortBy::UploadDate => proto.extend_from_slice(&[0x08, 2]),
        SearchSortBy::ViewCount => proto.extend_from_slice(&[0x08, 3]),
    }
    if !sub.is_empty() {
        proto.push(0x12);
        proto.push(sub.len() as u8);
        proto.extend_from_slice(&sub);
    }
    if proto.is_empty() {
        return None;
    }
    Some(base64_standard_encode(&proto).replace('=', "%3D"))
}

pub(super) fn base64_standard_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub fn parse_search_results(v: &Value) -> SearchResultPage {
    let new_vd = v["responseContext"]["visitorData"]
        .as_str()
        .map(str::to_owned);
    let primary_root = if v["contents"]["twoColumnSearchResultsRenderer"]["primaryContents"].is_object()
    {
        &v["contents"]["twoColumnSearchResultsRenderer"]["primaryContents"]
    } else {
        v
    };
    let mut channels = Vec::new();
    let mut seen_channels = HashSet::new();
    collect_search_channels(primary_root, &mut channels, &mut seen_channels);

    let mut items = Vec::new();
    let mut seen_videos = HashSet::new();
    collect_videos(primary_root, &mut items, &mut seen_videos);

    let chips = collect_chips(v);
    let cont = find_continuation_item_token(primary_root)
        .or_else(|| find_continuation_item_token(v))
        .or_else(|| if chips.is_empty() { find_continuation(primary_root) } else { None })
        .or_else(|| if chips.is_empty() { find_continuation(v) } else { None });
    SearchResultPage {
        channels,
        items,
        chips,
        continuation: cont,
        visitor_data: new_vd,
    }
}

pub async fn search(
    http: &reqwest::Client,
    query: &str,
    params: Option<&str>,
    continuation: Option<&str>,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<SearchResultPage> {
    let body = match continuation {
        Some(token) => json!({ "continuation": token }),
        None => match params.filter(|p| !p.is_empty()) {
            Some(p) => json!({ "query": query, "params": p }),
            None => json!({ "query": query }),
        },
    };
    let v = post_web(http, "search", body, cfg, session).await?;
    Ok(parse_search_results(&v))
}

#[cfg(test)]
mod tests {
    use super::{parse_complete_search, resolve_delete_search_history_url, suggest_hl_for_gl};

    #[test]
    fn parses_complete_search_distinguishing_history_from_general() {
        let raw = r#")]}'
["rad",[
  ["<b>raditya</b> dika",0,[512,433,131]],
  ["radio trends",0,[512,143]],
  ["radwimps cover",35,[512],{"du":"/complete/deleteitems?delq=radwimps"}],
  ["radja &amp; friends",0,[39]],
  ["Radwimps Cover",0,[512]],
  "plain &quot;entry&quot;"
]]"#;
        let parsed = parse_complete_search(raw);
        assert_eq!(parsed.len(), 5);
        assert_eq!(parsed[0].query, "raditya dika");
        assert!(!parsed[0].is_history, "subtype 131 must not mark history");
        assert_eq!(parsed[1].query, "radio trends");
        assert!(!parsed[1].is_history, "subtype 143 must not mark history");
        assert_eq!(parsed[2].query, "radwimps cover");
        assert!(parsed[2].is_history);
        assert_eq!(
            parsed[2].delete_url.as_deref(),
            Some("/complete/deleteitems?delq=radwimps")
        );
        assert_eq!(parsed[3].query, "radja & friends");
        assert!(parsed[3].is_history, "subtype 39 marks personal history");
        assert_eq!(parsed[4].query, "plain \"entry\"");
        assert!(!parsed[4].is_history);
    }

    #[test]
    fn strips_jsonp_wrapper_and_upgrades_duplicate_to_history() {
        let raw = r#"window.google.ac.h(["am",[["ambitious japan",0,[512]],["ambitious japan",0,[512],{"du":"/complete/deleteitems?delq=ambitious"}]]])"#;
        let parsed = parse_complete_search(raw);
        assert_eq!(parsed.len(), 1);
        assert!(parsed[0].is_history);
        assert_eq!(
            parsed[0].delete_url.as_deref(),
            Some("/complete/deleteitems?delq=ambitious")
        );
    }

    #[test]
    fn maps_country_code_to_suggest_hl() {
        assert_eq!(suggest_hl_for_gl("id"), "id");
        assert_eq!(suggest_hl_for_gl("JP"), "ja");
        assert_eq!(suggest_hl_for_gl("KR"), "ko");
        assert_eq!(suggest_hl_for_gl("US"), "en");
        assert_eq!(suggest_hl_for_gl("DE"), "de");
        assert_eq!(suggest_hl_for_gl("BR"), "pt");
        assert_eq!(suggest_hl_for_gl("ZZ"), "en");
    }

    #[test]
    fn validates_delete_search_history_urls() {
        assert_eq!(
            resolve_delete_search_history_url("/complete/deleteitems?delq=abc"),
            Some("https://www.youtube.com/complete/deleteitems?delq=abc".to_owned())
        );
        assert_eq!(
            resolve_delete_search_history_url("https://www.youtube.com/complete/deleteitems?x=1"),
            Some("https://www.youtube.com/complete/deleteitems?x=1".to_owned())
        );
        assert_eq!(
            resolve_delete_search_history_url("https://clients1.google.com/complete/deleteitems"),
            Some("https://clients1.google.com/complete/deleteitems".to_owned())
        );
        assert_eq!(
            resolve_delete_search_history_url("https://evil.example/complete/deleteitems"),
            None
        );
        assert_eq!(resolve_delete_search_history_url("http://www.youtube.com/x"), None);
    }
}
