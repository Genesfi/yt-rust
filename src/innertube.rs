use std::collections::{HashMap, HashSet};
use std::time::Duration;

use serde_json::{Value, json};

use crate::auth::Session;
use crate::model::{
    AudioTrack, CaptionTrack, ChannelInfo, ChannelNotificationParams, ChannelTab, Chapter,
    CommentItem, CommunityPollChoice, CommunityPost, FeedChip, LiveChatEmote,
    LiveChatEmoteCategory, LiveChatKind, LiveChatMessage, LiveChatPoll, LiveChatPollAction,
    LiveChatPollChoice, LiveChatRun, LiveChatViewOption, NotificationLevel, NotificationMenuItem,
    PlaylistOption, PlaylistPrivacy, PlaylistSummary, SearchChannelResult, SearchDateFilter,
    SearchDurationFilter, SearchFilter, SearchSortBy, SearchTypeFilter, SidebarChannel,
    StoryboardSpec, TranscriptCue, VideoFormat, VideoItem, WatchData,
};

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

/// Scrape live INNERTUBE_CLIENT_VERSION, VISITOR_DATA, and GL from www.youtube.com.
pub async fn fetch_web_config(
    http: &reqwest::Client,
    session: Option<&Session>,
) -> WebConfig {
    let mut req = http
        .get(ORIGIN)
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
    let delegated_session_id = extract_json_str(&html, "\"DELEGATED_SESSION_ID\":\"");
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

async fn post_web(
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
        if let Some(page_id) = cfg
            .delegated_session_id
            .as_deref()
            .filter(|p| !p.is_empty())
        {
            req = req.header("X-Goog-PageId", page_id);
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

pub async fn home_feed(
    http: &reqwest::Client,
    params: Option<&str>,
    continuation: Option<&str>,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<FeedPage> {
    if let Some(search_tok) =
        continuation.and_then(|c| c.strip_prefix(SEARCH_CONTINUATION_PREFIX))
    {
        let sp = search(http, "", None, Some(search_tok), cfg, session).await?;
        return Ok(FeedPage {
            items: sp.items,
            chips: Vec::new(),
            continuation: tag_search_continuation(sp.continuation),
            visitor_data: sp.visitor_data,
            is_fallback_trending: true,
            ..Default::default()
        });
    }
    let body = match continuation {
        Some(token) => json!({ "continuation": token }),
        None => {
            let mut b = json!({ "browseId": "FEwhat_to_watch" });
            if let Some(p) = params {
                b["params"] = json!(p);
            }
            b
        }
    };
    let v = post_web(http, "browse", body, cfg, session).await?;
    let new_vd = v["responseContext"]["visitorData"]
        .as_str()
        .map(str::to_owned);
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    collect_videos(&v, &mut items, &mut seen);
    let chips = collect_chips(&v);
    let cont = find_continuation(&v);

    // YouTube returns empty FEwhat_to_watch when signed out; gracefully fall back to Trending
    if items.is_empty() && continuation.is_none() && params.is_none() {
        if let Ok(mut tr) = trending_feed(http, cfg, session).await {
            tr.is_fallback_trending = true;
            return Ok(tr);
        }
    }

    Ok(FeedPage {
        items,
        chips,
        continuation: cont,
        visitor_data: new_vd,
        is_fallback_trending: false,
        ..Default::default()
    })
}

pub async fn subscriptions_feed(
    http: &reqwest::Client,
    continuation: Option<&str>,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<FeedPage> {
    let body = match continuation {
        Some(token) => json!({ "continuation": token }),
        None => json!({ "browseId": "FEsubscriptions" }),
    };
    let v = post_web(http, "browse", body, cfg, Some(session)).await?;
    let new_vd = v["responseContext"]["visitorData"]
        .as_str()
        .map(str::to_owned);
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    collect_videos(&v, &mut items, &mut seen);
    let cont = find_continuation(&v);
    Ok(FeedPage {
        items,
        chips: Vec::new(),
        continuation: cont,
        visitor_data: new_vd,
        is_fallback_trending: false,
        ..Default::default()
    })
}

#[derive(Clone, Debug, Default)]
pub struct SubscribedChannelsPage {
    pub channels: Vec<crate::model::SubscribedChannel>,
    pub sort_options: Vec<crate::model::SubscriptionSortOption>,
    pub continuation: Option<String>,
    pub visitor_data: Option<String>,
}

pub async fn subscribed_channels(
    http: &reqwest::Client,
    params: Option<&str>,
    continuation: Option<&str>,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<SubscribedChannelsPage> {
    let body = match continuation {
        Some(token) => json!({ "continuation": token }),
        None => match params.filter(|p| !p.is_empty()) {
            Some(p) => json!({ "browseId": "FEchannels", "params": p }),
            None => json!({ "browseId": "FEchannels" }),
        },
    };
    let v = post_web(http, "browse", body, cfg, Some(session)).await?;
    Ok(parse_subscribed_channels_page(&v))
}

pub fn parse_subscribed_channels_page(v: &Value) -> SubscribedChannelsPage {
    let visitor_data = v["responseContext"]["visitorData"]
        .as_str()
        .map(str::to_owned);
    let mut channels = Vec::new();
    let mut seen = HashSet::new();
    let mut sort_options = Vec::new();

    fn walk(
        node: &Value,
        channels: &mut Vec<crate::model::SubscribedChannel>,
        seen: &mut HashSet<String>,
        sort_options: &mut Vec<crate::model::SubscriptionSortOption>,
    ) {
        match node {
            Value::Object(map) => {
                if let Some(cr) = map.get("channelRenderer") {
                    if let Some(base) = parse_channel_renderer(cr) {
                        if seen.insert(base.id.clone()) {
                            let is_subscribed = cr["subscribeButton"]["subscribeButtonRenderer"]
                                ["subscribed"]
                                .as_bool()
                                .or_else(|| cr["subscriptionButton"]["subscribed"].as_bool())
                                .unwrap_or(true);
                            let notifications =
                                parse_channel_notification_params(&cr["subscribeButton"]);
                            channels.push(crate::model::SubscribedChannel {
                                id: base.id,
                                title: base.title,
                                handle: base.handle,
                                subscribers_text: base.subscribers_text,
                                video_count_text: base.video_count_text,
                                description_snippet: base.description_snippet,
                                avatar_url: base.avatar_url,
                                is_subscribed,
                                notifications,
                            });
                        }
                    }
                }
                if let Some(sort_menu) = map.get("sortFilterSubMenuRenderer") {
                    if let Some(items) = sort_menu["subMenuItems"].as_array() {
                        for it in items {
                            let label = it["title"].as_str().unwrap_or_default().to_owned();
                            let Some(sort) = crate::model::SubscriptionsSort::from_yt_label(&label)
                            else {
                                continue;
                            };
                            if sort_options.iter().any(|o| o.sort == sort) {
                                continue;
                            }
                            let selected = it["selected"].as_bool().unwrap_or(false);
                            let continuation = it["continuation"]["reloadContinuationData"]
                                ["continuation"]
                                .as_str()
                                .or_else(|| {
                                    it["serviceEndpoint"]["continuationCommand"]["token"].as_str()
                                })
                                .map(str::to_owned);
                            let params = it["navigationEndpoint"]["browseEndpoint"]["params"]
                                .as_str()
                                .or_else(|| it["serviceEndpoint"]["browseEndpoint"]["params"].as_str())
                                .map(str::to_owned);
                            sort_options.push(crate::model::SubscriptionSortOption {
                                sort,
                                label,
                                params,
                                continuation,
                                selected,
                            });
                        }
                    }
                }
                for val in map.values() {
                    walk(val, channels, seen, sort_options);
                }
            }
            Value::Array(arr) => {
                for val in arr {
                    walk(val, channels, seen, sort_options);
                }
            }
            _ => {}
        }
    }

    walk(v, &mut channels, &mut seen, &mut sort_options);
    let continuation = find_continuation(v);
    SubscribedChannelsPage {
        channels,
        sort_options,
        continuation,
        visitor_data,
    }
}

#[derive(Clone, Debug, Default)]
pub struct HistoryFeedMeta {
    pub clear_token: Option<String>,
    pub pause_token: Option<String>,
    pub is_paused: bool,
}

pub async fn history_feed(
    http: &reqwest::Client,
    query: Option<&str>,
    continuation: Option<&str>,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<(FeedPage, HashMap<String, String>, HistoryFeedMeta)> {
    let body = match continuation {
        Some(token) => json!({ "continuation": token }),
        None => match query.map(str::trim).filter(|q| !q.is_empty()) {
            Some(q) => json!({ "browseId": "FEhistory", "query": q }),
            None => json!({ "browseId": "FEhistory" }),
        },
    };
    let v = post_web(http, "browse", body, cfg, Some(session)).await?;
    let new_vd = v["responseContext"]["visitorData"]
        .as_str()
        .map(str::to_owned);
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    collect_videos(&v, &mut items, &mut seen);
    let mut feedback_tokens = HashMap::new();
    collect_history_feedback_tokens(&v, &mut feedback_tokens);
    let meta = parse_history_feed_meta(&v);
    let cont = find_continuation(&v);
    Ok((
        FeedPage {
            items,
            chips: Vec::new(),
            continuation: cont,
            visitor_data: new_vd,
            is_fallback_trending: false,
            ..Default::default()
        },
        feedback_tokens,
        meta,
    ))
}

fn parse_history_feed_meta(v: &Value) -> HistoryFeedMeta {
    let mut meta = HistoryFeedMeta::default();
    fn walk(v: &Value, meta: &mut HistoryFeedMeta) {
        match v {
            Value::Object(map) => {
                if let Some(actions) = map
                    .get("browseFeedActionsRenderer")
                    .and_then(|b| b.get("contents"))
                    .and_then(Value::as_array)
                {
                    for entry in actions {
                        if let Some(br) = entry.get("buttonRenderer") {
                            let label = text(&br["text"]).unwrap_or_default().to_ascii_lowercase();
                            let tok = find_first_feedback_token(br);
                            if label.contains("clear") && meta.clear_token.is_none() {
                                meta.clear_token = tok;
                            } else if (label.contains("pause") || label.contains("turn on"))
                                && meta.pause_token.is_none()
                            {
                                meta.is_paused = label.contains("turn on");
                                meta.pause_token = tok;
                            }
                        }
                        if let Some(tbr) = entry.get("toggleButtonRenderer") {
                            let def_lbl =
                                text(&tbr["defaultText"]).unwrap_or_default().to_ascii_lowercase();
                            let tog_lbl =
                                text(&tbr["toggledText"]).unwrap_or_default().to_ascii_lowercase();
                            if def_lbl.contains("pause") || tog_lbl.contains("turn on") {
                                let toggled = tbr["isToggled"].as_bool().unwrap_or(false);
                                meta.is_paused = toggled;
                                meta.pause_token = if toggled {
                                    find_first_feedback_token(&tbr["toggledServiceEndpoint"])
                                        .or_else(|| find_first_feedback_token(tbr))
                                } else {
                                    find_first_feedback_token(&tbr["defaultServiceEndpoint"])
                                        .or_else(|| find_first_feedback_token(tbr))
                                };
                            }
                        }
                        if let Some(bvm) = entry.get("buttonViewModel") {
                            let label = bvm["title"].as_str().unwrap_or_default().to_ascii_lowercase();
                            let tok = find_first_feedback_token(bvm);
                            if label.contains("clear") && meta.clear_token.is_none() {
                                meta.clear_token = tok;
                            } else if (label.contains("pause") || label.contains("turn on"))
                                && meta.pause_token.is_none()
                            {
                                meta.is_paused = label.contains("turn on");
                                meta.pause_token = tok;
                            }
                        }
                    }
                }
                for val in map.values() {
                    walk(val, meta);
                }
            }
            Value::Array(arr) => {
                for val in arr {
                    walk(val, meta);
                }
            }
            _ => {}
        }
    }
    walk(v, &mut meta);
    meta
}

fn find_first_feedback_token(v: &Value) -> Option<String> {
    match v {
        Value::Object(map) => {
            if let Some(tok) = map
                .get("feedbackEndpoint")
                .and_then(|fe| fe.get("feedbackToken"))
                .and_then(|t| t.as_str())
            {
                return Some(tok.to_owned());
            }
            for val in map.values() {
                if let Some(found) = find_first_feedback_token(val) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_first_feedback_token),
        _ => None,
    }
}

fn collect_history_feedback_tokens(v: &Value, out: &mut HashMap<String, String>) {
    match v {
        Value::Object(map) => {
            if let Some(vr) = map.get("videoRenderer") {
                if let Some(id) = vr["videoId"].as_str() {
                    if let Some(tok) = find_first_feedback_token(&vr["menu"]) {
                        out.entry(id.to_owned()).or_insert(tok);
                    }
                }
            }
            if let Some(lm) = map.get("lockupViewModel") {
                if let Some(id) = lm["contentId"].as_str() {
                    if id.len() == 11 {
                        if let Some(tok) = find_first_feedback_token(
                            &lm["metadata"]["lockupMetadataViewModel"]["menuButton"],
                        )
                        .or_else(|| find_first_feedback_token(lm))
                        {
                            out.entry(id.to_owned()).or_insert(tok);
                        }
                    }
                }
            }
            for val in map.values() {
                collect_history_feedback_tokens(val, out);
            }
        }
        Value::Array(arr) => {
            for val in arr {
                collect_history_feedback_tokens(val, out);
            }
        }
        _ => {}
    }
}

pub async fn remove_from_history(
    http: &reqwest::Client,
    feedback_token: &str,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    send_feedback(http, feedback_token, cfg, session).await
}

pub async fn send_feedback(
    http: &reqwest::Client,
    feedback_token: &str,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    post_web(
        http,
        "feedback",
        json!({ "feedbackTokens": [feedback_token] }),
        cfg,
        Some(session),
    )
    .await?;
    Ok(())
}

/// Extracts `(not_interested_token, dont_recommend_channel_token)` from a video renderer
/// (`videoRenderer`, `compactVideoRenderer`, or `lockupViewModel`).
pub(crate) fn extract_video_feedback_tokens(v: &Value) -> (Option<String>, Option<String>) {
    let mut not_interested: Option<String> = None;
    let mut dont_recommend: Option<String> = None;

    fn classify_feedback(label: &str, icon_type: &str) -> Option<bool> {
        let low = label.trim().to_ascii_lowercase();
        let ico = icon_type.trim().to_ascii_uppercase();
        if low.contains("don't recommend")
            || low.contains("do not recommend")
            || low.contains("jangan rekomendasikan")
            || ico == "REMOVE"
            || ico == "BLOCK"
            || ico == "NOT_INTERESTED_CHANNEL"
        {
            Some(true) // dont_recommend_channel
        } else if low.contains("not interested")
            || low.contains("tidak tertarik")
            || ico == "NOT_INTERESTED"
        {
            Some(false) // not_interested
        } else {
            None
        }
    }

    fn walk(
        node: &Value,
        not_interested: &mut Option<String>,
        dont_recommend: &mut Option<String>,
    ) {
        if not_interested.is_some() && dont_recommend.is_some() {
            return;
        }
        match node {
            Value::Object(map) => {
                if let Some(msi) = map.get("menuServiceItemRenderer") {
                    let lbl = text(&msi["text"]).unwrap_or_default();
                    let ico = msi["icon"]["iconType"].as_str().unwrap_or_default();
                    if let Some(is_channel) = classify_feedback(&lbl, ico) {
                        if let Some(tok) = find_first_feedback_token(msi) {
                            if is_channel && dont_recommend.is_none() {
                                *dont_recommend = Some(tok);
                            } else if !is_channel && not_interested.is_none() {
                                *not_interested = Some(tok);
                            }
                        }
                    }
                }
                if let Some(li) = map.get("listItemViewModel") {
                    let lbl = li["title"]["content"].as_str().unwrap_or_default();
                    let ico = li["leadingImage"]["sources"]
                        .as_array()
                        .and_then(|a| a.first())
                        .and_then(|s| s["clientResource"]["imageName"].as_str())
                        .unwrap_or_default();
                    if let Some(is_channel) = classify_feedback(lbl, ico) {
                        if let Some(tok) = find_first_feedback_token(li) {
                            if is_channel && dont_recommend.is_none() {
                                *dont_recommend = Some(tok);
                            } else if !is_channel && not_interested.is_none() {
                                *not_interested = Some(tok);
                            }
                        }
                    }
                }
                for val in map.values() {
                    walk(val, not_interested, dont_recommend);
                }
            }
            Value::Array(arr) => {
                for val in arr {
                    walk(val, not_interested, dont_recommend);
                }
            }
            _ => {}
        }
    }

    walk(v, &mut not_interested, &mut dont_recommend);
    (not_interested, dont_recommend)
}

pub async fn fetch_guide_fast(
    http: &reqwest::Client,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<(Vec<SidebarChannel>, Vec<PlaylistSummary>)> {
    let guide_fut = post_web(http, "guide", json!({ "fetchLiveState": true }), cfg, Some(session));
    let lib_fut = post_web(
        http,
        "browse",
        json!({ "browseId": "FElibrary" }),
        cfg,
        Some(session),
    );
    let (guide_res, lib_res) = tokio::join!(guide_fut, lib_fut);
    let guide_val = guide_res?;
    let (channels, mut playlists) = parse_guide_response(&guide_val);
    let lib_val_ok = match lib_res {
        Ok(v) => {
            merge_playlists_from_browse(&v, &mut playlists);
            Some(v)
        }
        Err(e) => {
            log::warn!("FElibrary browse failed: {e}");
            None
        }
    };

    let mut candidates: Vec<(String, Option<String>)> = Vec::new();
    let mut push_cand = |bid: String, params: Option<String>| {
        if !candidates.iter().any(|(b, p)| *b == bid && *p == params) {
            candidates.push((bid, params));
        }
    };
    if let Some((bid, params)) = find_playlists_guide_endpoint(&guide_val) {
        push_cand(bid, params);
    }
    for src in [Some(&guide_val), lib_val_ok.as_ref()].into_iter().flatten() {
        for (bid, params) in find_fe_playlist_endpoints(src) {
            push_cand(bid, params);
        }
    }
    push_cand("FEplaylists".to_owned(), None);
    push_cand("FEplaylist_aggregations".to_owned(), None);

    let mut pl_val_opt = None;
    for (bid, params) in &candidates {
        let mut body = json!({ "browseId": bid });
        if let Some(p) = params {
            body["params"] = json!(p);
        }
        match post_web(http, "browse", body, cfg, Some(session)).await {
            Ok(v) => {
                log::info!("Playlists browse succeeded with browseId={bid}");
                pl_val_opt = Some(v);
                break;
            }
            Err(e) => {
                log::warn!("Playlists browse failed (browseId={bid}): {e}");
            }
        }
    }
    if pl_val_opt.is_none() {
        let mut guide_fes = Vec::new();
        collect_fe_browse_ids(&guide_val, &mut guide_fes);
        log::warn!("Guide FE browseIds: {:?}", guide_fes);
    }

    let mut pl_pages = 0usize;
    if let Some(mut pl_val) = pl_val_opt {
        pl_pages = 1;
        merge_playlists_from_browse(&pl_val, &mut playlists);
        let mut seen_conts = HashSet::new();
        for _ in 0..15 {
            let Some(cont) = find_continuation_item_token(&pl_val)
                .or_else(|| find_next_continuation_data(&pl_val))
            else {
                break;
            };
            if !seen_conts.insert(cont.clone()) {
                break;
            }
            let Ok(next_pl) = post_web(
                http,
                "browse",
                json!({ "continuation": cont }),
                cfg,
                Some(session),
            )
            .await
            else {
                break;
            };
            pl_pages += 1;
            merge_playlists_from_browse(&next_pl, &mut playlists);
            pl_val = next_pl;
        }
    }
    log::info!(
        "Guide loaded: {} channels, {} playlists (FEplaylist_aggregations pages={})",
        channels.len(),
        playlists.len(),
        pl_pages
    );
    Ok((channels, playlists))
}

/// Fetches thumbnail URLs for playlists that lack one by inspecting each playlist's
/// header banner or first video concurrently. Keys in the returned map are stripped
/// of any `VL` prefix so both `GuideLoaded` (`VL...`) and `PlaylistOption` (`PL...`) match.
pub async fn fetch_missing_playlist_thumbs(
    http: &reqwest::Client,
    playlist_ids: Vec<String>,
    cfg: &WebConfig,
    session: &Session,
) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(10));
    let mut set = tokio::task::JoinSet::new();
    let mut seen = HashSet::new();

    for raw in playlist_ids.into_iter().take(200) {
        let stripped = raw.strip_prefix("VL").unwrap_or(&raw).to_owned();
        if stripped.is_empty() || stripped == "WL" || !seen.insert(stripped.clone()) {
            continue;
        }
        let bid = if raw.starts_with("VL") {
            raw
        } else {
            format!("VL{stripped}")
        };
        let http = http.clone();
        let cfg = cfg.clone();
        let session = session.clone();
        let sem = sem.clone();
        set.spawn(async move {
            let _permit = sem.acquire_owned().await.ok()?;
            let v = post_web(&http, "browse", json!({ "browseId": bid }), &cfg, Some(&session))
                .await
                .ok()?;
            let thumb = extract_first_playlist_video_thumb(&v)?;
            Some((stripped, thumb))
        });
    }

    while let Some(res) = set.join_next().await {
        if let Ok(Some((pid, thumb))) = res {
            out.insert(pid, thumb);
        }
    }
    out
}

/// Resolves channel avatar URLs concurrently from `browse(UC...)` for feed cards
/// whose renderer (e.g. `playlistVideoRenderer`) omits channel thumbnails.
pub async fn fetch_channel_avatars(
    http: &reqwest::Client,
    channel_ids: Vec<String>,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(8));
    let mut set = tokio::task::JoinSet::new();
    let mut seen = HashSet::new();

    for cid in channel_ids.into_iter().take(36) {
        if !cid.starts_with("UC") || !seen.insert(cid.clone()) {
            continue;
        }
        let http = http.clone();
        let cfg = cfg.clone();
        let sess = session.cloned();
        let sem = sem.clone();
        set.spawn(async move {
            let _permit = sem.acquire_owned().await.ok()?;
            let v = post_web(
                &http,
                "browse",
                json!({ "browseId": cid }),
                &cfg,
                sess.as_ref(),
            )
            .await
            .ok()?;
            let avatar = extract_channel_avatar_from_browse(&v)?;
            Some((cid, avatar))
        });
    }

    while let Some(res) = set.join_next().await {
        if let Ok(Some((cid, avatar))) = res {
            out.insert(cid, avatar);
        }
    }
    out
}

fn extract_channel_avatar_from_browse(v: &Value) -> Option<String> {
    let c4 = &v["header"]["c4TabbedHeaderRenderer"];
    let ph = &v["header"]["pageHeaderRenderer"]["content"]["pageHeaderViewModel"];
    c4["avatar"]["thumbnails"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(|t| t["url"].as_str())
        .map(normalize_url)
        .or_else(|| find_first_thumb_url(&ph["image"]))
        .or_else(|| find_first_thumb_url(&v["metadata"]["channelMetadataRenderer"]["avatar"]))
}

fn extract_first_playlist_video_thumb(v: &Value) -> Option<String> {
    if let Some(u) = find_first_thumb_url(
        &v["header"]["playlistHeaderRenderer"]["playlistHeaderBanner"]
            ["heroPlaylistThumbnailRenderer"]["thumbnail"],
    )
    .or_else(|| {
        find_first_thumb_url(
            &v["header"]["pageHeaderRenderer"]["content"]["pageHeaderViewModel"]["heroImage"],
        )
    }) {
        return Some(u);
    }

    fn walk(v: &Value) -> Option<String> {
        match v {
            Value::Object(map) => {
                for key in [
                    "playlistVideoRenderer",
                    "playlistPanelVideoRenderer",
                    "gridVideoRenderer",
                    "videoRenderer",
                ] {
                    if let Some(item) = map.get(key) {
                        if let Some(u) = find_first_thumb_url(&item["thumbnail"]) {
                            return Some(u);
                        }
                        if let Some(vid) = item["videoId"].as_str() {
                            return Some(format!("https://i.ytimg.com/vi/{vid}/mqdefault.jpg"));
                        }
                    }
                }
                if let Some(lm) = map.get("lockupViewModel") {
                    if let Some(u) = find_first_thumb_url(&lm["contentImage"]) {
                        return Some(u);
                    }
                    if let Some(vid) = lm["contentId"].as_str() {
                        if vid.len() == 11 {
                            return Some(format!("https://i.ytimg.com/vi/{vid}/mqdefault.jpg"));
                        }
                    }
                }
                for val in map.values() {
                    if let Some(u) = walk(val) {
                        return Some(u);
                    }
                }
                None
            }
            Value::Array(arr) => arr.iter().find_map(walk),
            _ => None,
        }
    }
    walk(v)
}

fn find_first_browse_id(v: &Value) -> Option<String> {
    match v {
        Value::Object(map) => {
            if let Some(bid) = map
                .get("browseEndpoint")
                .and_then(|b| b.get("browseId"))
                .and_then(Value::as_str)
                .filter(|s| s.starts_with("UC"))
            {
                return Some(bid.to_owned());
            }
            for val in map.values() {
                if let Some(bid) = find_first_browse_id(val) {
                    return Some(bid);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_first_browse_id),
        _ => None,
    }
}

fn find_first_thumb_url(v: &Value) -> Option<String> {
    match v {
        Value::Object(map) => {
            for key in ["sources", "thumbnails"] {
                if let Some(arr) = map.get(key).and_then(Value::as_array) {
                    if let Some(u) = arr.last().and_then(|t| t["url"].as_str()) {
                        return Some(normalize_url(u));
                    }
                }
            }
            for val in map.values() {
                if let Some(u) = find_first_thumb_url(val) {
                    return Some(u);
                }
            }
            None
        }
        Value::Array(arr) => {
            for val in arr {
                if let Some(u) = find_first_thumb_url(val) {
                    return Some(u);
                }
            }
            None
        }
        _ => None,
    }
}

fn upsert_playlist(out: &mut Vec<PlaylistSummary>, cand: PlaylistSummary) {
    if let Some(existing) = out.iter_mut().find(|p| p.browse_id == cand.browse_id) {
        if existing.thumbnail_url.is_none() {
            existing.thumbnail_url = cand.thumbnail_url;
        }
        if existing.subtitle.is_empty() && !cand.subtitle.is_empty() {
            existing.subtitle = cand.subtitle;
        }
        if existing.video_count_text.is_empty() && !cand.video_count_text.is_empty() {
            existing.video_count_text = cand.video_count_text;
        }
        if existing.privacy.is_none() && cand.privacy.is_some() {
            existing.privacy = cand.privacy;
        }
        if existing.updated_text.is_empty() && !cand.updated_text.is_empty() {
            existing.updated_text = cand.updated_text;
        }
        if existing.owner_name.is_empty() && !cand.owner_name.is_empty() {
            existing.owner_name = cand.owner_name;
        }
        if cand.is_owned {
            existing.is_owned = true;
        }
    } else {
        out.push(cand);
    }
}

fn parse_privacy_token(s: &str) -> Option<PlaylistPrivacy> {
    match s.trim().to_ascii_lowercase().as_str() {
        "private" => Some(PlaylistPrivacy::Private),
        "unlisted" => Some(PlaylistPrivacy::Unlisted),
        "public" => Some(PlaylistPrivacy::Public),
        _ => None,
    }
}

fn extract_lockup_video_count_badge(lm: &Value) -> String {
    fn walk(v: &Value) -> Option<String> {
        match v {
            Value::Object(map) => {
                if let Some(badge) = map.get("thumbnailBadgeViewModel") {
                    if let Some(t) = badge["text"].as_str().filter(|s| !s.trim().is_empty()) {
                        return Some(t.trim().to_owned());
                    }
                }
                for val in map.values() {
                    if let Some(found) = walk(val) {
                        return Some(found);
                    }
                }
                None
            }
            Value::Array(arr) => arr.iter().find_map(walk),
            _ => None,
        }
    }
    walk(&lm["contentImage"]).unwrap_or_default()
}

pub(crate) fn merge_playlists_from_browse(v: &Value, out: &mut Vec<PlaylistSummary>) {
    fn walk(v: &Value, out: &mut Vec<PlaylistSummary>) {
        match v {
            Value::Object(map) => {
                if let Some(gp) = map.get("gridPlaylistRenderer") {
                    if let (Some(pid), Some(title)) =
                        (gp["playlistId"].as_str(), text(&gp["title"]))
                    {
                        if pid != "WL" && pid != "LL" {
                            let bid = format!("VL{pid}");
                            let video_count_text = text(&gp["videoCountText"])
                                .or_else(|| text(&gp["videoCountShortText"]))
                                .unwrap_or_default();
                            let updated_text = text(&gp["publishedTimeText"]).unwrap_or_default();
                            let owner_name = text(&gp["shortBylineText"])
                                .or_else(|| text(&gp["longBylineText"]))
                                .unwrap_or_default();
                            let privacy = text(&gp["privacyBadge"])
                                .and_then(|s| parse_privacy_token(&s))
                                .or_else(|| {
                                    gp["badges"].as_array().and_then(|arr| {
                                        arr.iter().find_map(|b| {
                                            b["metadataBadgeRenderer"]["label"]
                                                .as_str()
                                                .and_then(parse_privacy_token)
                                        })
                                    })
                                });
                            let is_owned = matches!(
                                privacy,
                                Some(PlaylistPrivacy::Private | PlaylistPrivacy::Unlisted)
                            ) || owner_name.is_empty();
                            let subtitle = if !video_count_text.is_empty() {
                                video_count_text.clone()
                            } else {
                                updated_text.clone()
                            };
                            let thumbnail_url = find_first_thumb_url(&gp["thumbnail"])
                                .or_else(|| find_first_thumb_url(gp));
                            upsert_playlist(
                                out,
                                PlaylistSummary {
                                    title,
                                    browse_id: bid,
                                    subtitle,
                                    thumbnail_url,
                                    video_count_text,
                                    privacy,
                                    updated_text,
                                    owner_name,
                                    is_owned,
                                },
                            );
                        }
                    }
                } else if let Some(pl) = map
                    .get("playlistRenderer")
                    .or_else(|| map.get("compactPlaylistRenderer"))
                {
                    if let (Some(pid), Some(title)) =
                        (pl["playlistId"].as_str(), text(&pl["title"]))
                    {
                        if pid != "WL" && pid != "LL" {
                            let bid = format!("VL{pid}");
                            let video_count_text = text(&pl["videoCountText"])
                                .or_else(|| text(&pl["videoCountShortText"]))
                                .or_else(|| {
                                    pl["videoCount"]
                                        .as_str()
                                        .map(|n| format!("{n} videos"))
                                })
                                .unwrap_or_default();
                            let updated_text = text(&pl["publishedTimeText"]).unwrap_or_default();
                            let owner_name = text(&pl["shortBylineText"])
                                .or_else(|| text(&pl["longBylineText"]))
                                .unwrap_or_default();
                            let is_owned = owner_name.is_empty();
                            let subtitle = video_count_text.clone();
                            let thumbnail_url = find_first_thumb_url(&pl["thumbnails"])
                                .or_else(|| find_first_thumb_url(&pl["thumbnail"]))
                                .or_else(|| find_first_thumb_url(pl));
                            upsert_playlist(
                                out,
                                PlaylistSummary {
                                    title,
                                    browse_id: bid,
                                    subtitle,
                                    thumbnail_url,
                                    video_count_text,
                                    privacy: None,
                                    updated_text,
                                    owner_name,
                                    is_owned,
                                },
                            );
                        }
                    }
                } else if let Some(lm) = map.get("lockupViewModel") {
                    let ctype = lm["contentType"].as_str().unwrap_or_default();
                    let tap_bid = find_first_vl_browse_id(lm);
                    let is_playlist_like = ctype.contains("PLAYLIST")
                        || ctype.contains("PODCAST")
                        || ctype.contains("COURSE")
                        || ctype.contains("ALBUM")
                        || tap_bid.is_some();
                    if is_playlist_like {
                        let raw_pid = lm["contentId"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .map(str::to_owned)
                            .or(tap_bid);
                        let title = lm["metadata"]["lockupMetadataViewModel"]["title"]["content"]
                            .as_str()
                            .filter(|s| !s.is_empty());
                        if let (Some(pid), Some(title)) = (raw_pid, title) {
                            let stripped = pid.strip_prefix("VL").unwrap_or(&pid);
                            if !stripped.is_empty() && stripped != "WL" && stripped != "LL" {
                                let bid = format!("VL{stripped}");
                                let mut privacy = None;
                                let mut updated_text = String::new();
                                let mut owner_name = String::new();
                                let mut subtitle_fallback = String::new();
                                if let Some(rows) = lm["metadata"]["lockupMetadataViewModel"]
                                    ["metadata"]["contentMetadataViewModel"]["metadataRows"]
                                    .as_array()
                                {
                                    for r in rows {
                                        if let Some(parts) = r["metadataParts"].as_array() {
                                            for p in parts {
                                                let Some(s) = p["text"]["content"]
                                                    .as_str()
                                                    .map(str::trim)
                                                    .filter(|s| !s.is_empty())
                                                else {
                                                    continue;
                                                };
                                                let low = s.to_ascii_lowercase();
                                                if let Some(pr) = parse_privacy_token(s) {
                                                    privacy = Some(pr);
                                                } else if low.starts_with("updated")
                                                    || low.contains("updated ")
                                                {
                                                    if updated_text.is_empty() {
                                                        updated_text = s.to_owned();
                                                    }
                                                } else if low == "playlist"
                                                    || low.contains("view full playlist")
                                                {
                                                    // decorative label
                                                } else if owner_name.is_empty() {
                                                    owner_name = s.to_owned();
                                                }
                                                if !low.contains("view full playlist") {
                                                    subtitle_fallback = s.to_owned();
                                                }
                                            }
                                        }
                                    }
                                }
                                let video_count_text = extract_lockup_video_count_badge(lm);
                                let has_delete_menu = lm.to_string().contains("playlist/delete")
                                    || lm.to_string().contains("Delete playlist");
                                let is_owned = has_delete_menu
                                    || matches!(
                                        privacy,
                                        Some(PlaylistPrivacy::Private | PlaylistPrivacy::Unlisted)
                                    )
                                    || owner_name.is_empty();
                                let subtitle = if !video_count_text.is_empty() {
                                    video_count_text.clone()
                                } else if !updated_text.is_empty() {
                                    updated_text.clone()
                                } else {
                                    subtitle_fallback
                                };
                                let thumbnail_url = find_first_thumb_url(&lm["contentImage"]);
                                upsert_playlist(
                                    out,
                                    PlaylistSummary {
                                        title: title.to_owned(),
                                        browse_id: bid,
                                        subtitle,
                                        thumbnail_url,
                                        video_count_text,
                                        privacy,
                                        updated_text,
                                        owner_name,
                                        is_owned,
                                    },
                                );
                            }
                        }
                    }
                }
                for val in map.values() {
                    walk(val, out);
                }
            }
            Value::Array(arr) => {
                for val in arr {
                    walk(val, out);
                }
            }
            _ => {}
        }
    }
    walk(v, out);
}

fn parse_guide_response(v: &Value) -> (Vec<SidebarChannel>, Vec<PlaylistSummary>) {
    let mut channels = Vec::new();
    let mut playlists = Vec::new();
    let mut seen_ch = HashSet::new();
    let mut seen_pl = HashSet::new();

    fn walk_guide(
        node: &Value,
        in_subs: bool,
        channels: &mut Vec<SidebarChannel>,
        playlists: &mut Vec<PlaylistSummary>,
        seen_ch: &mut HashSet<String>,
        seen_pl: &mut HashSet<String>,
    ) {
        match node {
            Value::Object(map) => {
                if let Some(sub_sec) = map.get("guideSubscriptionsSectionRenderer") {
                    walk_guide(sub_sec, true, channels, playlists, seen_ch, seen_pl);
                    return;
                }
                if let Some(entry) = map.get("guideEntryRenderer") {
                    let browse_id = entry["navigationEndpoint"]["browseEndpoint"]["browseId"]
                        .as_str()
                        .unwrap_or_default();
                    let title = text(&entry["formattedTitle"])
                        .or_else(|| text(&entry["title"]))
                        .unwrap_or_default();
                    if !browse_id.is_empty() && !title.is_empty() {
                        if in_subs && browse_id.starts_with("UC") {
                            if seen_ch.insert(browse_id.to_owned()) {
                                let avatar_url = entry["thumbnail"]["thumbnails"]
                                    .as_array()
                                    .and_then(|a| a.last())
                                    .and_then(|t| t["url"].as_str())
                                    .map(normalize_url);
                                let is_live = entry["badges"]["liveBroadcasting"]
                                    .as_bool()
                                    .unwrap_or(false);
                                channels.push(SidebarChannel {
                                    name: title,
                                    browse_id: browse_id.to_owned(),
                                    avatar_url,
                                    is_live,
                                });
                            }
                        } else if let Some(pl_id) = browse_id.strip_prefix("VL") {
                            if pl_id != "WL" && pl_id != "LL" && seen_pl.insert(browse_id.to_owned()) {
                                let subtitle = text(&entry["subtitle"]).unwrap_or_default();
                                let thumbnail_url = entry["thumbnail"]["thumbnails"]
                                    .as_array()
                                    .and_then(|a| a.last())
                                    .and_then(|t| t["url"].as_str())
                                    .map(normalize_url);
                                playlists.push(PlaylistSummary {
                                    title,
                                    browse_id: browse_id.to_owned(),
                                    subtitle,
                                    thumbnail_url,
                                    is_owned: true,
                                    ..Default::default()
                                });
                            }
                        }
                    }
                }
                for val in map.values() {
                    walk_guide(val, in_subs, channels, playlists, seen_ch, seen_pl);
                }
            }
            Value::Array(arr) => {
                for val in arr {
                    walk_guide(val, in_subs, channels, playlists, seen_ch, seen_pl);
                }
            }
            _ => {}
        }
    }

    walk_guide(&v["items"], false, &mut channels, &mut playlists, &mut seen_ch, &mut seen_pl);
    (channels, playlists)
}

#[derive(Clone, Debug)]
pub struct PlaylistPageMeta {
    pub title: String,
    pub description: String,
    pub privacy: PlaylistPrivacy,
    pub is_editable: bool,
    pub owner_name: String,
    pub owner_channel_id: Option<String>,
    pub updated_text: String,
    pub view_count_text: String,
    pub cover_thumbnail_url: Option<String>,
}

pub async fn playlist_feed(
    http: &reqwest::Client,
    browse_id: &str,
    continuation: Option<&str>,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<(PlaylistPageMeta, FeedPage)> {
    let body = match continuation {
        Some(token) => json!({ "continuation": token }),
        None => json!({ "browseId": browse_id }),
    };
    let v = post_web(http, "browse", body, cfg, session).await?;
    let new_vd = v["responseContext"]["visitorData"]
        .as_str()
        .map(str::to_owned);
    let meta = parse_playlist_page_meta(&v, browse_id, session.is_some());
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    collect_videos(&v, &mut items, &mut seen);
    let cont = find_continuation(&v);
    let has_set_ids = items.iter().any(|it| it.playlist_set_video_id.is_some());
    let meta = PlaylistPageMeta {
        is_editable: meta.is_editable || (browse_id != "VLLL" && session.is_some() && has_set_ids),
        ..meta
    };
    Ok((
        meta,
        FeedPage {
            items,
            chips: Vec::new(),
            continuation: cont,
            visitor_data: new_vd,
            is_fallback_trending: false,
            ..Default::default()
        },
    ))
}

fn parse_playlist_page_meta(v: &Value, browse_id: &str, signed_in: bool) -> PlaylistPageMeta {
    let hdr = &v["header"]["playlistHeaderRenderer"];
    let title = v["metadata"]["playlistMetadataRenderer"]["title"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| text(&hdr["title"]))
        .or_else(|| text(&v["header"]["pageHeaderRenderer"]["pageTitle"]))
        .unwrap_or_else(|| match browse_id {
            "VLWL" => "Watch Later".to_owned(),
            "VLLL" => "Liked Videos".to_owned(),
            _ => "Playlist".to_owned(),
        });
    let description = text(&hdr["descriptionText"])
        .or_else(|| {
            v["metadata"]["playlistMetadataRenderer"]["description"]
                .as_str()
                .map(str::to_owned)
        })
        .unwrap_or_default();
    let privacy_raw = hdr["privacy"]
        .as_str()
        .or_else(|| {
            hdr["privacyForm"]["dropdownFormFieldRenderer"]["dropdown"]["dropdownRenderer"]
                ["entries"]
                .as_array()
                .and_then(|arr| {
                    arr.iter().find_map(|e| {
                        let it = &e["dropdownItemRenderer"];
                        if it["isSelected"].as_bool().unwrap_or(false) {
                            it["int32Value"]
                                .as_i64()
                                .map(|n| match n {
                                    0 => "PUBLIC",
                                    2 => "UNLISTED",
                                    _ => "PRIVATE",
                                })
                                .or_else(|| it["stringValue"].as_str())
                                .or_else(|| it["label"]["simpleText"].as_str())
                        } else {
                            None
                        }
                    })
                })
        })
        .unwrap_or("PRIVATE");
    let owner_run = hdr["ownerText"]["runs"].get(0);
    let mut owner_name = owner_run
        .and_then(|r| r["text"].as_str())
        .map(str::to_owned)
        .or_else(|| text(&hdr["ownerText"]))
        .unwrap_or_default();
    let mut owner_channel_id = owner_run
        .and_then(|r| r["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str())
        .filter(|s| s.starts_with("UC"))
        .map(str::to_owned)
        .or_else(|| {
            hdr["ownerEndpoint"]["browseEndpoint"]["browseId"]
                .as_str()
                .filter(|s| s.starts_with("UC"))
                .map(str::to_owned)
        });
    let mut updated_text = String::new();
    let mut view_count_text = String::new();
    if let Some(stats) = hdr["stats"].as_array() {
        for st in stats {
            let Some(s) = text(st).filter(|t| !t.trim().is_empty()) else {
                continue;
            };
            let low = s.to_ascii_lowercase();
            if low.contains("updated") || low.contains("last ") {
                if updated_text.is_empty() {
                    updated_text = s;
                }
            } else if low.contains("view") {
                if view_count_text.is_empty() {
                    view_count_text = s;
                }
            }
        }
    }
    let ph = &v["header"]["pageHeaderRenderer"]["content"]["pageHeaderViewModel"];
    if let Some(rows) = ph["metadata"]["contentMetadataViewModel"]["metadataRows"].as_array() {
        for row in rows {
            if let Some(parts) = row["metadataParts"].as_array() {
                for part in parts {
                    let Some(s) = part["text"]["content"]
                        .as_str()
                        .map(str::trim)
                        .filter(|t| !t.is_empty())
                    else {
                        continue;
                    };
                    let low = s.to_ascii_lowercase();
                    if low.contains("updated") {
                        if updated_text.is_empty() {
                            updated_text = s.to_owned();
                        }
                    } else if low.contains("view") {
                        if view_count_text.is_empty() {
                            view_count_text = s.to_owned();
                        }
                    } else if owner_name.is_empty()
                        && !low.contains("video")
                        && parse_privacy_token(s).is_none()
                        && low != "playlist"
                    {
                        owner_name = s.trim_start_matches("by ").to_owned();
                        if owner_channel_id.is_none() {
                            owner_channel_id = find_first_browse_id(part);
                        }
                    }
                }
            }
        }
    }
    let cover_thumbnail_url = extract_first_playlist_video_thumb(v);
    let is_editable = browse_id != "VLLL"
        && signed_in
        && (hdr["isEditable"].as_bool().unwrap_or(false)
            || find_nested_bool(v, "isEditable").unwrap_or(false)
            || browse_id == "VLWL");
    PlaylistPageMeta {
        title,
        description,
        privacy: PlaylistPrivacy::from_api(privacy_raw),
        is_editable,
        owner_name,
        owner_channel_id,
        updated_text,
        view_count_text,
        cover_thumbnail_url,
    }
}

fn find_nested_bool(v: &Value, key: &str) -> Option<bool> {
    match v {
        Value::Object(map) => {
            if let Some(b) = map.get(key).and_then(|x| x.as_bool()) {
                return Some(b);
            }
            for val in map.values() {
                if let Some(b) = find_nested_bool(val, key) {
                    return Some(b);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(|val| find_nested_bool(val, key)),
        _ => None,
    }
}

pub async fn set_watch_later(
    http: &reqwest::Client,
    video_id: &str,
    add: bool,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    edit_playlist(http, "WL", video_id, add, cfg, session).await
}

pub async fn set_upcoming_reminder(
    http: &reqwest::Client,
    video_id: &str,
    params: Option<&str>,
    add: bool,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    let mut resolved_params = params.filter(|p| !p.is_empty()).map(str::to_owned);
    if resolved_params.is_none() {
        if let Ok(next) = post_web(http, "next", json!({ "videoId": video_id }), cfg, Some(session)).await {
            let mut info = UpcomingReminderInfo::default();
            collect_upcoming_reminder_endpoints(&next, &mut info);
            resolved_params = if add {
                info.add_params
            } else {
                info.remove_params
            };
        }
    }
    let endpoint = if add {
        "notification/add_upcoming_event_reminder"
    } else {
        "notification/remove_upcoming_event_reminder"
    };
    let body = if let Some(p) = resolved_params {
        json!({ "params": p })
    } else {
        json!({ "videoId": video_id })
    };
    post_web(http, endpoint, body, cfg, Some(session)).await?;
    Ok(())
}

pub async fn edit_playlist(
    http: &reqwest::Client,
    playlist_id: &str,
    video_id: &str,
    add: bool,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    let pid = playlist_id.strip_prefix("VL").unwrap_or(playlist_id);
    let action = if add {
        json!({
            "action": "ACTION_ADD_VIDEO",
            "addedVideoId": video_id,
        })
    } else {
        json!({
            "action": "ACTION_REMOVE_VIDEO_BY_VIDEO_ID",
            "removedVideoId": video_id,
        })
    };
    post_web(
        http,
        "browse/edit_playlist",
        json!({
            "playlistId": pid,
            "actions": [action],
        }),
        cfg,
        Some(session),
    )
    .await?;
    Ok(())
}

pub async fn remove_playlist_item(
    http: &reqwest::Client,
    playlist_id: &str,
    video_id: &str,
    set_video_id: Option<&str>,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    let pid = playlist_id.strip_prefix("VL").unwrap_or(playlist_id);
    let action = match set_video_id.filter(|s| !s.is_empty()) {
        Some(sid) => json!({
            "action": "ACTION_REMOVE_VIDEO",
            "setVideoId": sid,
        }),
        None => json!({
            "action": "ACTION_REMOVE_VIDEO_BY_VIDEO_ID",
            "removedVideoId": video_id,
        }),
    };
    post_web(
        http,
        "browse/edit_playlist",
        json!({
            "playlistId": pid,
            "actions": [action],
        }),
        cfg,
        Some(session),
    )
    .await?;
    Ok(())
}

pub async fn reorder_playlist_item(
    http: &reqwest::Client,
    playlist_id: &str,
    set_video_id: &str,
    successor_set_video_id: Option<&str>,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    let pid = playlist_id.strip_prefix("VL").unwrap_or(playlist_id);
    let mut action = json!({
        "action": "ACTION_MOVE_VIDEO_BEFORE",
        "setVideoId": set_video_id,
    });
    if let Some(succ) = successor_set_video_id.filter(|s| !s.is_empty()) {
        action["movedSetVideoIdSuccessor"] = json!(succ);
    }
    post_web(
        http,
        "browse/edit_playlist",
        json!({
            "playlistId": pid,
            "actions": [action],
        }),
        cfg,
        Some(session),
    )
    .await?;
    Ok(())
}

pub async fn get_add_to_playlist(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<Vec<PlaylistOption>> {
    let v = post_web(
        http,
        "playlist/get_add_to_playlist",
        json!({ "videoIds": [video_id] }),
        cfg,
        Some(session),
    )
    .await?;
    Ok(parse_add_to_playlist(&v))
}

fn parse_add_to_playlist(v: &Value) -> Vec<PlaylistOption> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    fn walk(v: &Value, out: &mut Vec<PlaylistOption>, seen: &mut HashSet<String>) {
        match v {
            Value::Object(map) => {
                if let Some(opt) = map.get("playlistAddToOptionRenderer") {
                    if let (Some(pid), Some(title)) =
                        (opt["playlistId"].as_str(), text(&opt["title"]))
                    {
                        if seen.insert(pid.to_owned()) {
                            let status = opt["containsSelectedVideos"].as_str().unwrap_or("");
                            let is_added = matches!(status, "ALL" | "SOME");
                            let thumbnail_url = find_first_thumb_url(&opt["thumbnail"])
                                .or_else(|| find_first_thumb_url(opt));
                            out.push(PlaylistOption {
                                id: pid.to_owned(),
                                title,
                                is_added,
                                thumbnail_url,
                            });
                        }
                    }
                }
                for val in map.values() {
                    walk(val, out, seen);
                }
            }
            Value::Array(arr) => {
                for val in arr {
                    walk(val, out, seen);
                }
            }
            _ => {}
        }
    }
    walk(v, &mut out, &mut seen);
    out
}

pub async fn update_playlist_metadata(
    http: &reqwest::Client,
    playlist_id: &str,
    title: Option<&str>,
    description: Option<&str>,
    privacy: Option<PlaylistPrivacy>,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    let pid = playlist_id.strip_prefix("VL").unwrap_or(playlist_id);
    let mut actions = Vec::new();
    if let Some(name) = title.map(str::trim).filter(|s| !s.is_empty()) {
        actions.push(json!({
            "action": "ACTION_SET_PLAYLIST_NAME",
            "playlistName": name,
        }));
    }
    if let Some(desc) = description {
        actions.push(json!({
            "action": "ACTION_SET_PLAYLIST_DESCRIPTION",
            "playlistDescription": desc.trim(),
        }));
    }
    if let Some(priv_val) = privacy {
        actions.push(json!({
            "action": "ACTION_SET_PLAYLIST_PRIVACY",
            "playlistPrivacy": priv_val.api_value(),
        }));
    }
    if actions.is_empty() {
        return Ok(());
    }
    post_web(
        http,
        "browse/edit_playlist",
        json!({
            "playlistId": pid,
            "actions": actions,
        }),
        cfg,
        Some(session),
    )
    .await?;
    Ok(())
}

pub async fn create_playlist(
    http: &reqwest::Client,
    title: &str,
    description: Option<&str>,
    privacy: PlaylistPrivacy,
    video_ids: &[String],
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    let mut body = json!({
        "title": title,
        "privacyStatus": privacy.api_value(),
    });
    if let Some(desc) = description.map(str::trim).filter(|s| !s.is_empty()) {
        body["description"] = json!(desc);
    }
    if !video_ids.is_empty() {
        body["videoIds"] = json!(video_ids);
    }
    post_web(http, "playlist/create", body, cfg, Some(session)).await?;
    Ok(())
}

pub async fn delete_playlist(
    http: &reqwest::Client,
    playlist_id: &str,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    let pid = playlist_id.strip_prefix("VL").unwrap_or(playlist_id);
    post_web(
        http,
        "playlist/delete",
        json!({ "playlistId": pid }),
        cfg,
        Some(session),
    )
    .await?;
    Ok(())
}

pub async fn search_suggestions(
    http: &reqwest::Client,
    query: &str,
) -> anyhow::Result<Vec<String>> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let resp: Value = http
        .get("https://suggestqueries-clients6.youtube.com/complete/search")
        .query(&[("client", "firefox"), ("ds", "yt"), ("q", q)])
        .header("User-Agent", WEB_UA)
        .timeout(Duration::from_secs(4))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let list = resp
        .get(1)
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|s| s.as_str().map(str::to_owned))
                .take(8)
                .collect()
        })
        .unwrap_or_default();
    Ok(list)
}

#[derive(Clone, Debug)]
pub struct WatchtimeHandle {
    pub url: Option<String>,
    pub cpn: String,
    pub flush_at: Vec<u64>,
    pub flush_every: u64,
}

fn generate_cpn() -> String {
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
    let Some(base_url) = &w.url else {
        return Ok(());
    };
    let st = format!("{from:.3}");
    let et = format!("{to:.3}");
    let rt = format!("{elapsed:.3}");
    let state = if is_final { "paused" } else { "playing" };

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
            .append_pair("state", state);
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

pub async fn trending_feed(
    http: &reqwest::Client,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<FeedPage> {
    for browse_id in ["FEexplore", "FEtrending"] {
        if let Ok(v) = post_web(http, "browse", json!({ "browseId": browse_id }), cfg, session).await
        {
            let new_vd = v["responseContext"]["visitorData"]
                .as_str()
                .map(str::to_owned);
            let mut items = Vec::new();
            let mut seen = HashSet::new();
            collect_videos(&v, &mut items, &mut seen);
            if !items.is_empty() {
                let cont = find_continuation(&v);
                return Ok(FeedPage {
                    items,
                    chips: Vec::new(),
                    continuation: cont,
                    visitor_data: new_vd,
                    is_fallback_trending: false,
                    ..Default::default()
                });
            }
        }
    }
    search(http, "trending videos 2026", Some("EgIQAQ%3D%3D"), None, cfg, session)
        .await
        .map(|sp| FeedPage {
            items: sp.items,
            chips: sp.chips,
            continuation: tag_search_continuation(sp.continuation),
            visitor_data: sp.visitor_data,
            is_fallback_trending: false,
            ..Default::default()
        })
}

pub struct SearchResultPage {
    pub channels: Vec<SearchChannelResult>,
    pub items: Vec<VideoItem>,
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

fn base64_standard_encode(bytes: &[u8]) -> String {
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
    let cont = find_continuation(primary_root).or_else(|| find_continuation(v));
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

const DEFAULT_CHANNEL_VIDEOS_PARAMS: &str = "EgZ2aWRlb3PyBgQKAjoA";

fn fallback_videos_tab_params(tabs: &[ChannelTab], requested_params: &str) -> Option<String> {
    tabs.iter().find_map(|t| {
        (t.title.eq_ignore_ascii_case("Videos") && !t.selected)
            .then_some(t.params.as_deref())
            .flatten()
            .filter(|p| *p != requested_params)
            .map(str::to_owned)
    })
}

fn parse_channel_response(v: &Value, channel_id: &str) -> (ChannelInfo, FeedPage) {
    let new_vd = v["responseContext"]["visitorData"]
        .as_str()
        .map(str::to_owned);
    let channel_name = v["metadata"]["channelMetadataRenderer"]["title"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| text(&v["header"]["c4TabbedHeaderRenderer"]["title"]))
        .or_else(|| {
            v["header"]["pageHeaderRenderer"]["pageTitle"]
                .as_str()
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "Channel".to_owned());

    let c4 = &v["header"]["c4TabbedHeaderRenderer"];
    let ph = &v["header"]["pageHeaderRenderer"]["content"]["pageHeaderViewModel"];
    let avatar_url = c4["avatar"]["thumbnails"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(|t| t["url"].as_str())
        .or_else(|| {
            ph["image"]["decoratedAvatarViewModel"]["avatar"]["avatarViewModel"]["image"]["sources"]
                .as_array()
                .and_then(|a| a.last())
                .and_then(|s| s["url"].as_str())
        })
        .map(normalize_url);
    let banner_url = c4["banner"]["thumbnails"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(|t| t["url"].as_str())
        .or_else(|| {
            ph["banner"]["imageBannerViewModel"]["image"]["sources"]
                .as_array()
                .and_then(|a| a.last())
                .and_then(|s| s["url"].as_str())
        })
        .map(normalize_url);
    let mut handle = text(&c4["channelHandleText"]).unwrap_or_default();
    let mut sub_parts = Vec::new();
    if let Some(sub) = text(&c4["subscriberCountText"]) {
        sub_parts.push(sub);
    }
    if let Some(vc) = text(&c4["videosCountText"]) {
        sub_parts.push(vc);
    }
    if sub_parts.is_empty() || handle.is_empty() {
        if let Some(rows) = ph["metadata"]["contentMetadataViewModel"]["metadataRows"].as_array() {
            for r in rows {
                if let Some(parts) = r["metadataParts"].as_array() {
                    for p in parts {
                        if let Some(s) = p["text"]["content"].as_str() {
                            if handle.is_empty() && s.starts_with('@') {
                                handle = s.to_owned();
                            } else if (s.contains("subscriber") || s.contains("video"))
                                && !sub_parts.iter().any(|x| x == s)
                            {
                                sub_parts.push(s.to_owned());
                            }
                        }
                    }
                }
            }
        }
    }
    let subscribers_text = sub_parts.join(" · ");
    let is_subscribed = find_is_subscribed(&v["header"]);
    let notifications = parse_channel_notification_params(&v["header"]);
    let tabs = parse_channel_tabs(v);

    let mut items = Vec::new();
    let mut seen = HashSet::new();
    collect_videos_with_channel_items(v, &mut items, &mut seen, &channel_name, channel_id);
    for it in &mut items {
        if it.channel_avatar_url.is_none() {
            it.channel_avatar_url = avatar_url.clone();
        }
    }
    let cont = find_continuation(v);
    let chips = collect_chips(v);
    let posts = collect_community_posts(v, &channel_name, avatar_url.as_deref());
    (
        ChannelInfo {
            id: channel_id.to_owned(),
            name: channel_name,
            handle,
            avatar_url,
            banner_url,
            subscribers_text,
            is_subscribed,
            notifications,
            tabs,
        },
        FeedPage {
            items,
            posts,
            chips,
            continuation: cont,
            visitor_data: new_vd,
            is_fallback_trending: false,
        },
    )
}

pub async fn channel_videos(
    http: &reqwest::Client,
    channel_id: &str,
    params: Option<&str>,
    continuation: Option<&str>,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<(ChannelInfo, FeedPage)> {
    // DEFAULT_CHANNEL_VIDEOS_PARAMS selects the Videos tab when opening a channel;
    // if YouTube still falls back to another tab (e.g. Home) and advertises a different
    // `params` token for its Videos tab, retry once with that channel's actual token.
    let initial_params = params.unwrap_or(DEFAULT_CHANNEL_VIDEOS_PARAMS);
    let body = match continuation {
        Some(token) => json!({ "continuation": token }),
        None => json!({
            "browseId": channel_id,
            "params": initial_params,
        }),
    };
    let v = post_web(http, "browse", body, cfg, session).await?;
    let (info, page) = parse_channel_response(&v, channel_id);
    if params.is_none() && continuation.is_none() {
        if let Some(actual_videos_params) =
            fallback_videos_tab_params(&info.tabs, DEFAULT_CHANNEL_VIDEOS_PARAMS)
        {
            let retry_body = json!({
                "browseId": channel_id,
                "params": actual_videos_params,
            });
            if let Ok(v2) = post_web(http, "browse", retry_body, cfg, session).await {
                return Ok(parse_channel_response(&v2, channel_id));
            }
        }
    }
    Ok((info, page))
}

fn parse_channel_search_response(v: &Value, channel_id: &str) -> FeedPage {
    let new_vd = v["responseContext"]["visitorData"]
        .as_str()
        .map(str::to_owned);
    let channel_name = v["metadata"]["channelMetadataRenderer"]["title"]
        .as_str()
        .or_else(|| {
            v["header"]["c4TabbedHeaderRenderer"]["title"]
                .as_str()
        })
        .or_else(|| v["header"]["pageHeaderRenderer"]["pageTitle"].as_str())
        .unwrap_or("");
    let search_root = v["contents"]["twoColumnBrowseResultsRenderer"]["tabs"]
        .as_array()
        .and_then(|tabs| {
            tabs.iter().find_map(|t| {
                if let Some(et) = t.get("expandableTabRenderer") {
                    if et["selected"].as_bool().unwrap_or(false) {
                        return Some(&et["content"]);
                    }
                }
                if let Some(tr) = t.get("tabRenderer") {
                    if tr["selected"].as_bool().unwrap_or(false) {
                        return Some(&tr["content"]);
                    }
                }
                None
            })
        })
        .unwrap_or(v);
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    collect_videos_with_channel_items(search_root, &mut items, &mut seen, channel_name, channel_id);
    let cont = find_continuation(search_root).or_else(|| find_continuation(v));
    FeedPage {
        items,
        chips: Vec::new(),
        continuation: cont,
        visitor_data: new_vd,
        is_fallback_trending: false,
        ..Default::default()
    }
}

pub async fn search_channel(
    http: &reqwest::Client,
    channel_id: &str,
    query: &str,
    continuation: Option<&str>,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<FeedPage> {
    let body = match continuation {
        Some(token) => json!({ "continuation": token }),
        None => json!({
            "browseId": channel_id,
            "params": "EgZzZWFyY2jyBgQKAloA",
            "query": query,
        }),
    };
    let v = post_web(http, "browse", body, cfg, session).await?;
    Ok(parse_channel_search_response(&v, channel_id))
}

fn find_is_subscribed(v: &Value) -> bool {
    match v {
        Value::Object(map) => {
            if let Some(b) = map.get("subscribed").and_then(|x| x.as_bool()) {
                return b;
            }
            if let Some(b) = map.get("isSubscribed").and_then(|x| x.as_bool()) {
                return b;
            }
            map.values().any(find_is_subscribed)
        }
        Value::Array(arr) => arr.iter().any(find_is_subscribed),
        _ => false,
    }
}

fn parse_channel_tabs(v: &Value) -> Vec<ChannelTab> {
    let mut tabs = Vec::new();
    let Some(arr) = v["contents"]["twoColumnBrowseResultsRenderer"]["tabs"].as_array() else {
        return tabs;
    };
    for t in arr {
        let tr = &t["tabRenderer"];
        if !tr.is_object() {
            continue;
        }
        let Some(title) = tr["title"].as_str() else { continue };
        let lower = title.to_ascii_lowercase();
        if !matches!(
            lower.as_str(),
            "home" | "videos" | "shorts" | "live" | "playlists" | "podcasts" | "releases" | "posts" | "community"
        ) {
            continue;
        }
        let params = tr["endpoint"]["browseEndpoint"]["params"]
            .as_str()
            .map(str::to_owned);
        let selected = tr["selected"].as_bool().unwrap_or(false);
        tabs.push(ChannelTab {
            title: title.to_owned(),
            params,
            selected,
        });
    }
    tabs
}

fn collect_videos_with_channel_items(
    v: &Value,
    out: &mut Vec<VideoItem>,
    seen: &mut HashSet<String>,
    channel_name: &str,
    channel_id: &str,
) {
    fn walk(
        v: &Value,
        out: &mut Vec<VideoItem>,
        seen: &mut HashSet<String>,
        channel_name: &str,
        channel_id: &str,
    ) {
        match v {
            Value::Object(map) => {
                if let Some(rr) = map
                    .get("compactRadioRenderer")
                    .or_else(|| map.get("radioRenderer"))
                {
                    if let Some(item) = parse_radio_renderer(rr) {
                        let key = format!(
                            "mix:{}",
                            item.mix_playlist_id.as_deref().unwrap_or(&item.id)
                        );
                        if seen.insert(key) {
                            out.push(item);
                        }
                    }
                } else if let Some(vr) = map
                    .get("videoRenderer")
                    .or_else(|| map.get("compactVideoRenderer"))
                    .or_else(|| map.get("gridVideoRenderer"))
                {
                    if let Some(mut item) = parse_video_renderer(vr) {
                        if item.channel.is_empty() {
                            item.channel = channel_name.to_owned();
                        }
                        if item.channel_id.is_none() {
                            item.channel_id = Some(channel_id.to_owned());
                        }
                        if seen.insert(item.id.clone()) {
                            out.push(item);
                        }
                    }
                } else if let Some(lm) = map.get("lockupViewModel") {
                    let ctype = lm["contentType"].as_str().unwrap_or_default();
                    if ctype.contains("PLAYLIST") {
                        if let (Some(pid), Some(title)) = (
                            lm["contentId"].as_str(),
                            lm["metadata"]["lockupMetadataViewModel"]["title"]["content"].as_str(),
                        ) {
                            let bid = if pid.starts_with("VL") {
                                pid.to_owned()
                            } else {
                                format!("VL{pid}")
                            };
                            if seen.insert(bid.clone()) {
                                let thumb = lm["contentImage"]["collectionThumbnailViewModel"]
                                    ["primaryThumbnail"]["thumbnailViewModel"]["image"]["sources"]
                                    .as_array()
                                    .or_else(|| {
                                        lm["contentImage"]["thumbnailViewModel"]["image"]["sources"]
                                            .as_array()
                                    })
                                    .and_then(|a| a.last())
                                    .and_then(|s| s["url"].as_str())
                                    .map(normalize_url)
                                    .unwrap_or_default();
                                out.push(VideoItem {
                                    id: bid.clone(),
                                    title: title.to_owned(),
                                    channel: channel_name.to_owned(),
                                    channel_id: Some(channel_id.to_owned()),
                                    channel_avatar_url: None,
                                    views_text: "Playlist".to_owned(),
                                    published_text: String::new(),
                                    duration_text: "Playlist".to_owned(),
                                    thumbnail_url: thumb,
                                    is_live: false,
                                    watched_percent: None,
                                    resume_secs: None,
                                    playlist_browse_id: Some(bid),
                                    mix_playlist_id: None,
                                    playlist_set_video_id: None,
                                    is_new: false,
                                    is_members_only: false,
                                    ..Default::default()
                                });
                            }
                        }
                    } else if let Some(mut item) = parse_lockup_view_model(lm) {
                        if item.channel.is_empty() {
                            item.channel = channel_name.to_owned();
                        }
                        if item.channel_id.is_none() {
                            item.channel_id = Some(channel_id.to_owned());
                        }
                        let key = if let Some(pid) = &item.mix_playlist_id {
                            format!("mix:{pid}")
                        } else {
                            item.id.clone()
                        };
                        if seen.insert(key) {
                            out.push(item);
                        }
                    }
                } else if let Some(item) =
                    parse_shorts_entry(map, channel_name, Some(channel_id))
                {
                    if seen.insert(item.id.clone()) {
                        out.push(item);
                    }
                } else if let Some(gp) = map.get("gridPlaylistRenderer") {
                    if let (Some(pid), Some(title)) =
                        (gp["playlistId"].as_str(), text(&gp["title"]))
                    {
                        let bid = format!("VL{pid}");
                        if seen.insert(bid.clone()) {
                            let count = text(&gp["videoCountShortText"])
                                .or_else(|| text(&gp["videoCountText"]))
                                .unwrap_or_else(|| "Playlist".to_owned());
                            let thumb = gp["thumbnail"]["thumbnails"]
                                .as_array()
                                .and_then(|a| a.last())
                                .and_then(|t| t["url"].as_str())
                                .map(normalize_url)
                                .unwrap_or_default();
                            out.push(VideoItem {
                                id: bid.clone(),
                                title,
                                channel: channel_name.to_owned(),
                                channel_id: Some(channel_id.to_owned()),
                                channel_avatar_url: None,
                                views_text: count,
                                published_text: String::new(),
                                duration_text: "Playlist".to_owned(),
                                thumbnail_url: thumb,
                                is_live: false,
                                watched_percent: None,
                                resume_secs: None,
                                playlist_browse_id: Some(bid),
                                mix_playlist_id: None,
                                playlist_set_video_id: None,
                                is_new: false,
                                is_members_only: false,
                                ..Default::default()
                            });
                        }
                    }
                }
                for val in map.values() {
                    walk(val, out, seen, channel_name, channel_id);
                }
            }
            Value::Array(arr) => {
                for val in arr {
                    walk(val, out, seen, channel_name, channel_id);
                }
            }
            _ => {}
        }
    }
    walk(v, out, seen, channel_name, channel_id);
}

/// Fetch or refill a YouTube Mix / Radio (`RD...`) queue via `/youtubei/v1/next`.
pub async fn mix_queue(
    http: &reqwest::Client,
    playlist_id: &str,
    video_id: Option<&str>,
    continuation: Option<&str>,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<(String, Vec<VideoItem>, Option<String>)> {
    let body = if let Some(tok) = continuation.filter(|s| !s.is_empty()) {
        json!({ "continuation": tok })
    } else if let Some(vid) = video_id.filter(|v| v.len() == 11) {
        json!({ "playlistId": playlist_id, "videoId": vid })
    } else {
        json!({ "playlistId": playlist_id })
    };
    let v = post_web(http, "next", body, cfg, session).await?;
    Ok(parse_mix_queue_response(&v, video_id))
}

fn parse_mix_queue_response(
    v: &Value,
    exclude_video_id: Option<&str>,
) -> (String, Vec<VideoItem>, Option<String>) {
    let playlist = &v["contents"]["twoColumnWatchNextResults"]["playlist"]["playlist"];
    let title = text(&playlist["title"])
        .or_else(|| playlist["title"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "YouTube Mix".to_owned());
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    if let Some(ex) = exclude_video_id.filter(|s| !s.is_empty()) {
        seen.insert(ex.to_owned());
    }
    if let Some(contents) = playlist["contents"].as_array() {
        for entry in contents {
            let pv = &entry["playlistPanelVideoRenderer"];
            let pv = if pv.is_object() {
                pv
            } else {
                &entry["playlistPanelVideoWrapperRenderer"]["primaryRenderer"]
                    ["playlistPanelVideoRenderer"]
            };
            let Some(vid) = pv["videoId"].as_str().filter(|s| s.len() == 11) else {
                continue;
            };
            if !seen.insert(vid.to_owned()) {
                continue;
            }
            let Some(vtitle) = text(&pv["title"]) else {
                continue;
            };
            let byline = pv["longBylineText"]["runs"]
                .get(0)
                .or_else(|| pv["shortBylineText"]["runs"].get(0));
            let channel = byline
                .and_then(|r| r["text"].as_str())
                .map(str::to_owned)
                .or_else(|| text(&pv["longBylineText"]))
                .or_else(|| text(&pv["shortBylineText"]))
                .unwrap_or_default();
            let channel_id = byline
                .and_then(|r| r["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str())
                .filter(|s| s.starts_with("UC"))
                .map(str::to_owned)
                .or_else(|| find_first_uc_browse_id(&pv["longBylineText"]));
            let duration_text = text(&pv["lengthText"]).unwrap_or_default();
            let thumbnail_url = pick_thumb(&pv["thumbnail"]["thumbnails"], vid);
            items.push(VideoItem {
                id: vid.to_owned(),
                title: vtitle,
                channel,
                channel_id,
                duration_text,
                thumbnail_url,
                ..Default::default()
            });
        }
    }
    let continuation = playlist["continuations"]
        .as_array()
        .and_then(|arr| {
            arr.iter().find_map(|c| {
                c["nextContinuationData"]["continuation"]
                    .as_str()
                    .or_else(|| c["reloadContinuationData"]["continuation"].as_str())
            })
        })
        .map(str::to_owned)
        .or_else(|| find_continuation(playlist))
        .or_else(|| find_continuation(v));
    (title, items, continuation)
}

fn parse_poll_ratio(c: &Value, selected: bool) -> Option<f32> {
    let ratio_key = if selected {
        "voteRatioIfSelected"
    } else {
        "voteRatioIfNotSelected"
    };
    if let Some(r) = c[ratio_key]
        .as_f64()
        .or_else(|| c["voteRatio"].as_f64())
    {
        return Some((r as f32).clamp(0.0, 1.0));
    }
    let pct_key = if selected {
        "votePercentageIfSelected"
    } else {
        "votePercentageIfNotSelected"
    };
    let pct_str = text(&c[pct_key]).or_else(|| text(&c["votePercentage"]))?;
    let num: f32 = pct_str.trim().trim_end_matches('%').trim().parse().ok()?;
    Some((num / 100.0).clamp(0.0, 1.0))
}

fn parse_community_post(
    pr: &Value,
    default_author: &str,
    default_avatar: Option<&str>,
) -> Option<CommunityPost> {
    let id = pr["postId"].as_str()?.to_owned();
    let author = text(&pr["authorText"])
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default_author.to_owned());
    let author_avatar_url = find_first_thumb_url(&pr["authorThumbnail"])
        .or_else(|| default_avatar.map(str::to_owned));
    let published_text = text(&pr["publishedTimeText"]).unwrap_or_default();
    let content = text(&pr["contentText"]).unwrap_or_default();
    let actions = &pr["actionButtons"]["commentActionButtonsRenderer"];
    let like_tb = &actions["likeButton"]["toggleButtonRenderer"];
    let is_liked = like_tb["isToggled"].as_bool().unwrap_or(false);
    let like_params = like_tb["defaultServiceEndpoint"]["performCommentActionEndpoint"]["action"]
        .as_str()
        .map(str::to_owned);
    let unlike_params = like_tb["toggledServiceEndpoint"]["performCommentActionEndpoint"]["action"]
        .as_str()
        .map(str::to_owned);
    let likes_text = text(&pr["voteCount"])
        .or_else(|| text(&like_tb["defaultText"]))
        .unwrap_or_default();
    let reply_node = &actions["replyButton"];
    let reply_btn = &reply_node["buttonRenderer"];
    let comments_text = text(&reply_btn["text"])
        .or_else(|| text(&reply_node["buttonViewModel"]["title"]))
        .unwrap_or_default();
    let (comments_browse_id, comments_browse_params) = extract_browse_endpoint(reply_node)
        .or_else(|| extract_browse_endpoint(&pr["publishedTimeText"]))
        .map(|(bid, params)| (Some(bid), params))
        .unwrap_or((None, None));
    let comments_token = find_continuation(reply_node)
        .or_else(|| find_continuation(pr));
    let is_members_only =
        pr["sponsorsOnlyBadge"].is_object() || detect_video_badges(&pr["badges"]).1;

    let mut images = Vec::new();
    let mut attached_video = None;
    let mut poll_total_votes = String::new();
    let mut poll_choices = Vec::new();

    for att in [&pr["backstageAttachment"], &pr["attachment"]] {
        if !att.is_object() {
            continue;
        }
        if let Some(url) = find_first_thumb_url(&att["backstageImageRenderer"]["image"]) {
            if !images.contains(&url) {
                images.push(url);
            }
        }
        if let Some(arr) = att["postMultiImageRenderer"]["images"].as_array() {
            for item in arr {
                if let Some(url) = find_first_thumb_url(&item["backstageImageRenderer"]["image"]) {
                    if !images.contains(&url) {
                        images.push(url);
                    }
                }
            }
        }
        if attached_video.is_none() && att["videoRenderer"].is_object() {
            attached_video = parse_video_renderer(&att["videoRenderer"]);
        }
        let poll = &att["pollRenderer"];
        if poll.is_object() && poll_choices.is_empty() {
            poll_total_votes = text(&poll["totalVotes"]).unwrap_or_default();
            if let Some(choices) = poll["choices"].as_array() {
                for c in choices {
                    let ctext = text(&c["text"]).unwrap_or_default();
                    if ctext.is_empty() {
                        continue;
                    }
                    let selected = c["selected"].as_bool().unwrap_or(false);
                    let pct_key = if selected {
                        "votePercentageIfSelected"
                    } else {
                        "votePercentageIfNotSelected"
                    };
                    let num_votes_text = text(&c[pct_key])
                        .or_else(|| text(&c["numVotesSelected"]))
                        .or_else(|| text(&c["numVotes"]))
                        .unwrap_or_default();
                    let vote_ratio = parse_poll_ratio(c, selected);
                    let vote_params = c["serviceEndpoint"]["performCommentActionEndpoint"]
                        ["action"]
                        .as_str()
                        .or_else(|| {
                            c["selectOptionCommand"]["performCommentActionEndpoint"]["action"]
                                .as_str()
                        })
                        .map(str::to_owned);
                    poll_choices.push(CommunityPollChoice {
                        text: ctext,
                        num_votes_text,
                        vote_ratio,
                        selected,
                        vote_params,
                    });
                }
            }
        }
    }

    Some(CommunityPost {
        id,
        author,
        author_avatar_url,
        published_text,
        content,
        likes_text,
        is_liked,
        like_params,
        unlike_params,
        comments_text,
        comments_browse_id,
        comments_browse_params,
        comments_token,
        images,
        attached_video,
        poll_total_votes,
        poll_choices,
        is_members_only,
    })
}

/// Fetch comments for a Channel Community Post using continuation or post detail browse endpoint.
fn extract_browse_endpoint(v: &Value) -> Option<(String, Option<String>)> {
    match v {
        Value::Object(map) => {
            if let Some(be) = map.get("browseEndpoint") {
                if let Some(bid) = be.get("browseId").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                    let params = be
                        .get("params")
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned);
                    return Some((bid.to_owned(), params));
                }
            }
            for val in map.values() {
                if let Some(found) = extract_browse_endpoint(val) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(extract_browse_endpoint),
        _ => None,
    }
}

pub async fn fetch_post_comments(
    http: &reqwest::Client,
    browse_id: Option<&str>,
    params: Option<&str>,
    continuation: Option<&str>,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<CommentPage> {
    if let Some(tok) = continuation.filter(|s| !s.is_empty()) {
        return fetch_comments(http, tok, cfg, session).await;
    }
    let bid = browse_id.unwrap_or("FEpost_detail");
    let mut body = json!({ "browseId": bid });
    if let Some(p) = params.filter(|s| !s.is_empty()) {
        body["params"] = json!(p);
    }
    let v = post_web(http, "browse", body, cfg, session).await?;
    let mut inline = parse_comments_page(&v);
    if !inline.comments.is_empty() {
        return Ok(inline);
    }
    let tok = inline
        .next_token
        .take()
        .or_else(|| find_comment_continuation_in_browse(&v));
    if let Some(tok) = tok {
        let mut page = fetch_comments(http, &tok, cfg, session).await?;
        if page.create_params.is_none() {
            page.create_params = inline
                .create_params
                .or_else(|| find_nested_str(&v, "createCommentParams").map(str::to_owned));
        }
        return Ok(page);
    }
    Ok(CommentPage {
        comments: Vec::new(),
        next_token: None,
        sort_options: inline.sort_options,
        create_params: inline
            .create_params
            .or_else(|| find_nested_str(&v, "createCommentParams").map(str::to_owned)),
        custom_emojis: inline.custom_emojis,
    })
}

fn find_any_continuation_token(v: &Value) -> Option<String> {
    match v {
        Value::Object(map) => {
            if let Some(tok) = map
                .get("continuationCommand")
                .and_then(|c| c.get("token"))
                .and_then(Value::as_str)
                .or_else(|| {
                    map.get("nextContinuationData")
                        .and_then(|c| c.get("continuation"))
                        .and_then(Value::as_str)
                })
                .filter(|s| !s.is_empty())
            {
                return Some(tok.to_owned());
            }
            map.values().find_map(find_any_continuation_token)
        }
        Value::Array(arr) => arr.iter().find_map(find_any_continuation_token),
        _ => None,
    }
}

fn find_comment_continuation_in_browse(v: &Value) -> Option<String> {
    fn walk_tagged(val: &Value, in_comments: bool) -> Option<String> {
        match val {
            Value::Object(map) => {
                let sec_hit = map
                    .get("sectionIdentifier")
                    .and_then(Value::as_str)
                    .is_some_and(|s| s.to_ascii_lowercase().contains("comment"))
                    || map
                        .get("targetId")
                        .and_then(Value::as_str)
                        .is_some_and(|s| s.to_ascii_lowercase().contains("comment"));
                let under_comments = in_comments || sec_hit;
                if under_comments {
                    if let Some(tok) = map
                        .get("continuationCommand")
                        .and_then(|c| c.get("token"))
                        .and_then(Value::as_str)
                        .or_else(|| {
                            map.get("nextContinuationData")
                                .and_then(|c| c.get("continuation"))
                                .and_then(Value::as_str)
                        })
                        .filter(|s| !s.is_empty())
                    {
                        return Some(tok.to_owned());
                    }
                }
                map.values().find_map(|child| walk_tagged(child, under_comments))
            }
            Value::Array(arr) => arr.iter().find_map(|child| walk_tagged(child, in_comments)),
            _ => None,
        }
    }
    if let Some(tok) = walk_tagged(v, false) {
        return Some(tok);
    }

    // Fallback: post-detail browse responses sometimes omit `sectionIdentifier` /
    // `targetId` on the comment `itemSectionRenderer` or place the continuation
    // inside `onResponseReceivedEndpoints` / `sectionListRenderer.contents`.
    fn walk_post_detail_fallback(val: &Value) -> Option<String> {
        match val {
            Value::Object(map) => {
                if let Some(sec) = map.get("itemSectionRenderer").and_then(Value::as_object) {
                    let has_post = sec
                        .get("contents")
                        .and_then(Value::as_array)
                        .is_some_and(|arr| {
                            arr.iter().any(|c| {
                                c.get("backstagePostThreadRenderer").is_some()
                                    || c.get("backstagePostRenderer").is_some()
                            })
                        });
                    let skip_id = sec
                        .get("sectionIdentifier")
                        .and_then(Value::as_str)
                        .is_some_and(|s| s.contains("related") || s.contains("chip"));
                    if !has_post && !skip_id {
                        if let Some(tok) = find_any_continuation_token(val) {
                            return Some(tok);
                        }
                    }
                }
                if let Some(cont_item) = map.get("continuationItemRenderer") {
                    if let Some(tok) = find_any_continuation_token(cont_item) {
                        return Some(tok);
                    }
                }
                map.values().find_map(walk_post_detail_fallback)
            }
            Value::Array(arr) => arr.iter().find_map(walk_post_detail_fallback),
            _ => None,
        }
    }
    walk_post_detail_fallback(v)
}

fn collect_community_posts(
    v: &Value,
    default_author: &str,
    default_avatar: Option<&str>,
) -> Vec<CommunityPost> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    fn walk(
        v: &Value,
        default_author: &str,
        default_avatar: Option<&str>,
        out: &mut Vec<CommunityPost>,
        seen: &mut HashSet<String>,
    ) {
        match v {
            Value::Object(map) => {
                if let Some(pr) = map
                    .get("backstagePostRenderer")
                    .or_else(|| map.get("postRenderer"))
                {
                    if let Some(post) = parse_community_post(pr, default_author, default_avatar) {
                        if seen.insert(post.id.clone()) {
                            out.push(post);
                        }
                    }
                }
                for val in map.values() {
                    walk(val, default_author, default_avatar, out, seen);
                }
            }
            Value::Array(arr) => {
                for val in arr {
                    walk(val, default_author, default_avatar, out, seen);
                }
            }
            _ => {}
        }
    }
    walk(v, default_author, default_avatar, &mut out, &mut seen);
    out
}

pub struct CommentPage {
    pub comments: Vec<CommentItem>,
    pub next_token: Option<String>,
    pub sort_options: Vec<(String, String)>,
    pub create_params: Option<String>,
    pub custom_emojis: Vec<LiveChatEmote>,
}

fn find_nested_str<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    match v {
        Value::Object(map) => {
            if let Some(s) = map.get(key).and_then(|x| x.as_str()) {
                return Some(s);
            }
            for val in map.values() {
                if let Some(found) = find_nested_str(val, key) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(|val| find_nested_str(val, key)),
        _ => None,
    }
}

fn parse_comment_entry(
    entry: &Value,
    entity_map: &std::collections::HashMap<String, Value>,
    surface_map: &std::collections::HashMap<String, Value>,
) -> Option<CommentItem> {
    let thread = if entry["commentThreadRenderer"].is_object() {
        &entry["commentThreadRenderer"]
    } else {
        entry
    };
    let (reply_count_text, replies_token) = {
        let rr = &thread["replies"]["commentRepliesRenderer"];
        let label = text(&rr["viewReplies"]["buttonRenderer"]["text"]).unwrap_or_default();
        let tok = rr["contents"]
            .as_array()
            .and_then(|a| {
                a.iter().find_map(|x| {
                    x["continuationItemRenderer"]["continuationEndpoint"]
                        ["continuationCommand"]["token"]
                        .as_str()
                })
            })
            .map(str::to_owned);
        (label, tok)
    };

    let c_val = if thread["comment"]["commentRenderer"].is_object() {
        Some(&thread["comment"]["commentRenderer"])
    } else if thread["commentRenderer"].is_object() {
        Some(&thread["commentRenderer"])
    } else {
        None
    };

    if let Some(cr) = c_val {
        let id = cr["commentId"].as_str().unwrap_or_default().to_owned();
        let author = text(&cr["authorText"]).unwrap_or_else(|| "User".to_owned());
        let avatar_url = cr["authorThumbnail"]["thumbnails"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(|t| t["url"].as_str())
            .map(normalize_url);
        let published = text(&cr["publishedTimeText"]).unwrap_or_default();
        let likes = text(&cr["voteCount"]).unwrap_or_default();
        let body_txt = text(&cr["contentText"]).unwrap_or_default();
        if body_txt.is_empty() {
            return None;
        }
        let reply_params = find_nested_str(cr, "createReplyParams")
            .or_else(|| find_nested_str(thread, "createReplyParams"))
            .map(str::to_owned);
        let action_btns = &cr["actionButtons"]["commentActionButtonsRenderer"];
        let is_liked = cr["isLiked"].as_bool().unwrap_or(false)
            || action_btns["likeButton"]["toggleButtonRenderer"]["isToggled"]
                .as_bool()
                .unwrap_or(false);
        let like_action_params = action_btns["likeButton"]["toggleButtonRenderer"]
            ["defaultServiceEndpoint"]["performCommentActionEndpoint"]["action"]
            .as_str()
            .map(str::to_owned);
        let unlike_action_params = action_btns["likeButton"]["toggleButtonRenderer"]
            ["toggledServiceEndpoint"]["performCommentActionEndpoint"]["action"]
            .as_str()
            .map(str::to_owned);
        let is_pinned = cr["pinnedCommentBadge"].is_object();
        let has_creator_heart = action_btns["creatorHeart"]["creatorHeartRenderer"]["isHearted"]
            .as_bool()
            .unwrap_or(false);
        return Some(CommentItem {
            id,
            author,
            avatar_url,
            published,
            likes,
            text: body_txt,
            reply_count_text,
            replies_token,
            reply_params,
            replies: Vec::new(),
            replies_loading: false,
            is_liked,
            like_action_params,
            unlike_action_params,
            is_pinned,
            has_creator_heart,
        });
    }

    let vm = if thread["commentViewModel"]["commentViewModel"].is_object() {
        &thread["commentViewModel"]["commentViewModel"]
    } else {
        &entry["commentViewModel"]
    };
    let key = vm["commentKey"].as_str()?;
    let payload = entity_map.get(key)?;
    let author = payload["author"]["displayName"]
        .as_str()
        .unwrap_or("User")
        .to_owned();
    let avatar_url = payload["author"]["avatarThumbnailUrl"]
        .as_str()
        .map(normalize_url);
    let published = payload["properties"]["publishedTime"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let toolbar = &payload["toolbar"];
    let likes = toolbar["likeCountLiked"]
        .as_str()
        .filter(|_| toolbar["likeState"].as_str() == Some("TOOLBAR_LIKE_STATE_LIKED"))
        .or_else(|| toolbar["likeCountNotliked"].as_str())
        .unwrap_or_default()
        .trim()
        .to_owned();
    let body_txt = payload["properties"]["content"]["content"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    if body_txt.is_empty() {
        return None;
    }
    let surface = vm["commentSurfaceKey"]
        .as_str()
        .and_then(|sk| surface_map.get(sk));
    let tb_surface = vm["toolbarSurfaceKey"]
        .as_str()
        .or_else(|| find_nested_str(payload, "toolbarSurfaceKey"))
        .or_else(|| surface.and_then(|s| find_nested_str(s, "toolbarSurfaceKey")))
        .and_then(|tk| surface_map.get(tk));
    let shared_entity = vm["sharedKey"]
        .as_str()
        .or_else(|| find_nested_str(payload, "sharedKey"))
        .and_then(|sk| surface_map.get(sk));
    let reply_params = [surface, tb_surface, shared_entity, Some(payload), Some(vm), Some(thread)]
        .into_iter()
        .flatten()
        .find_map(|v| find_nested_str(v, "createReplyParams"))
        .map(str::to_owned);
    let is_liked = toolbar["likeState"].as_str() == Some("TOOLBAR_LIKE_STATE_LIKED");
    let like_action_params = [surface, tb_surface]
        .into_iter()
        .flatten()
        .find_map(|s| {
            find_nested_str(&s["likeCommand"], "action")
                .or_else(|| find_nested_str(&s["toolbar"]["likeCommand"], "action"))
        })
        .map(str::to_owned);
    let unlike_action_params = [surface, tb_surface]
        .into_iter()
        .flatten()
        .find_map(|s| {
            find_nested_str(&s["unlikeCommand"], "action")
                .or_else(|| find_nested_str(&s["toolbar"]["unlikeCommand"], "action"))
        })
        .map(str::to_owned);
    let is_pinned = vm["pinnedText"].as_str().is_some_and(|s| !s.is_empty())
        || payload["pinnedText"].as_str().is_some_and(|s| !s.is_empty())
        || surface.is_some_and(|s| s["pinnedText"].as_str().is_some_and(|t| !t.is_empty()));
    let has_creator_heart = toolbar["heartState"].as_str() == Some("TOOLBAR_HEART_STATE_HEARTED")
        || toolbar["heartActiveTooltip"].as_str().is_some_and(|s| !s.is_empty());
    Some(CommentItem {
        id: payload["properties"]["commentId"]
            .as_str()
            .unwrap_or(key)
            .to_owned(),
        author,
        avatar_url,
        published,
        likes,
        text: body_txt,
        reply_count_text,
        replies_token,
        reply_params,
        replies: Vec::new(),
        replies_loading: false,
        is_liked,
        like_action_params,
        unlike_action_params,
        is_pinned,
        has_creator_heart,
    })
}

pub async fn fetch_comments(
    http: &reqwest::Client,
    continuation: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<CommentPage> {
    let v = post_web(
        http,
        "next",
        json!({ "continuation": continuation }),
        cfg,
        session,
    )
    .await?;
    Ok(parse_comments_page(&v))
}

fn parse_comments_page(v: &Value) -> CommentPage {
    let mut entity_map = std::collections::HashMap::<String, Value>::new();
    let mut surface_map = std::collections::HashMap::<String, Value>::new();
    if let Some(muts) = v["frameworkUpdates"]["entityBatchUpdate"]["mutations"].as_array() {
        for m in muts {
            let outer_key = m["entityKey"].as_str();
            if let Some(p) = m["payload"]["commentEntityPayload"].as_object() {
                if let Some(key) = p.get("key").and_then(|k| k.as_str()).or(outer_key) {
                    entity_map.insert(key.to_owned(), Value::Object(p.clone()));
                }
            }
            for payload_field in [
                "commentSurfaceEntityPayload",
                "engagementToolbarSurfaceEntityPayload",
                "commentSharedEntityPayload",
            ] {
                if let Some(p) = m["payload"][payload_field].as_object() {
                    if let Some(key) = p.get("key").and_then(|k| k.as_str()).or(outer_key) {
                        surface_map.insert(key.to_owned(), Value::Object(p.clone()));
                    }
                }
            }
        }
    }

    let mut out = Vec::new();
    let mut next_token = None;
    let mut sort_options = Vec::new();
    let mut create_params = None;
    let mut custom_emojis: Vec<LiveChatEmote> = Vec::new();

    if let Some(eps) = v["onResponseReceivedEndpoints"].as_array() {
        for ep in eps {
            let items = ep["reloadContinuationItemsCommand"]["continuationItems"]
                .as_array()
                .or_else(|| ep["appendContinuationItemsAction"]["continuationItems"].as_array());
            let Some(arr) = items else { continue };
            for entry in arr {
                if let Some(header) = entry.get("commentsHeaderRenderer") {
                    if let Some(menu_items) = header["sortMenu"]["sortFilterSubMenuRenderer"]
                        ["subMenuItems"]
                        .as_array()
                    {
                        for mi in menu_items {
                            let label = mi["title"].as_str().unwrap_or_default().to_owned();
                            let tok = mi["serviceEndpoint"]["continuationCommand"]["token"]
                                .as_str()
                                .or_else(|| {
                                    mi["continuationEndpoint"]["continuationCommand"]["token"]
                                        .as_str()
                                })
                                .map(str::to_owned);
                            if let (false, Some(tok)) = (label.is_empty(), tok) {
                                sort_options.push((label, tok));
                            }
                        }
                    }
                    if create_params.is_none() {
                        create_params = find_nested_str(header, "createCommentParams")
                            .map(str::to_owned);
                    }
                    if custom_emojis.is_empty() {
                        let mut ch_ids = HashSet::new();
                        let mut yt_ids = HashSet::new();
                        let mut locked_ids = HashSet::new();
                        let mut _upsell = false;
                        let mut _unlocked_ch = false;
                        collect_picker_category_hints(
                            header,
                            &mut ch_ids,
                            &mut yt_ids,
                            &mut locked_ids,
                            &mut _upsell,
                            &mut _unlocked_ch,
                        );
                        if let Some(arr) = header["customEmojis"].as_array() {
                            for em in arr {
                                if let Some(parsed) =
                                    parse_emoji_object(em, &ch_ids, &yt_ids, &locked_ids)
                                {
                                    if !custom_emojis.iter().any(|e| e.emoji_id == parsed.emoji_id)
                                    {
                                        custom_emojis.push(parsed);
                                    }
                                }
                            }
                        }
                        collect_picker_emotes(
                            header,
                            &ch_ids,
                            &yt_ids,
                            &locked_ids,
                            &mut custom_emojis,
                        );
                    }
                    continue;
                }
                if let Some(tok) = entry["continuationItemRenderer"]["continuationEndpoint"]
                    ["continuationCommand"]["token"]
                    .as_str()
                {
                    next_token = Some(tok.to_owned());
                    continue;
                }
                if let Some(item) = parse_comment_entry(entry, &entity_map, &surface_map) {
                    out.push(item);
                }
            }
        }
    }

    CommentPage {
        comments: out,
        next_token,
        sort_options,
        create_params,
        custom_emojis,
    }
}

pub async fn fetch_comment_replies(
    http: &reqwest::Client,
    continuation: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<(Vec<CommentItem>, Option<String>)> {
    let page = fetch_comments(http, continuation, cfg, session).await?;
    Ok((page.comments, page.next_token))
}

pub async fn create_comment(
    http: &reqwest::Client,
    text_body: &str,
    create_params: &str,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    post_web(
        http,
        "comment/create_comment",
        json!({
            "commentText": text_body,
            "createCommentParams": create_params,
        }),
        cfg,
        Some(session),
    )
    .await?;
    Ok(())
}

pub async fn create_comment_reply(
    http: &reqwest::Client,
    text_body: &str,
    reply_params: &str,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    post_web(
        http,
        "comment/create_comment_reply",
        json!({
            "commentText": text_body,
            "createReplyParams": reply_params,
        }),
        cfg,
        Some(session),
    )
    .await?;
    Ok(())
}

pub async fn perform_comment_action(
    http: &reqwest::Client,
    action_params: &str,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    post_web(
        http,
        "comment/perform_comment_action",
        json!({
            "actions": [action_params],
        }),
        cfg,
        Some(session),
    )
    .await?;
    Ok(())
}

pub async fn set_like(
    http: &reqwest::Client,
    video_id: &str,
    like: bool,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    let endpoint = if like { "like/like" } else { "like/removelike" };
    post_web(
        http,
        endpoint,
        json!({ "target": { "videoId": video_id } }),
        cfg,
        Some(session),
    )
    .await?;
    Ok(())
}

pub async fn set_dislike(
    http: &reqwest::Client,
    video_id: &str,
    dislike: bool,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    let endpoint = if dislike {
        "like/dislike"
    } else {
        "like/removelike"
    };
    post_web(
        http,
        endpoint,
        json!({ "target": { "videoId": video_id } }),
        cfg,
        Some(session),
    )
    .await?;
    Ok(())
}

pub async fn set_subscribe(
    http: &reqwest::Client,
    channel_id: &str,
    subscribe: bool,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    let (endpoint, body) = if subscribe {
        // Include standard non-kids web subscribe params (`EgIIAhgA`) so YouTube does not
        // tag the subscription as a restricted "Made for Kids" sub (which forces bell=Off
        // and blocks participation in Subscribers-only live chat).
        (
            "subscription/subscribe",
            json!({
                "channelIds": [channel_id],
                "params": "EgIIAhgA",
            }),
        )
    } else {
        (
            "subscription/unsubscribe",
            json!({ "channelIds": [channel_id] }),
        )
    };
    post_web(http, endpoint, body, cfg, Some(session)).await?;
    Ok(())
}

fn extract_notification_targets(val: &Value) -> (Option<String>, Option<String>) {
    let mut video_id: Option<String> = None;
    let mut channel_id: Option<String> = None;

    fn walk_ep(v: &Value, vid: &mut Option<String>, cid: &mut Option<String>) {
        match v {
            Value::Object(map) => {
                if vid.is_none() {
                    if let Some(id) = map
                        .get("watchEndpoint")
                        .or_else(|| map.get("reelWatchEndpoint"))
                        .or_else(|| map.get("watchPlaylistEndpoint"))
                        .and_then(|e| e.get("videoId"))
                        .and_then(|s| s.as_str())
                        .filter(|s| !s.is_empty())
                    {
                        *vid = Some(id.to_owned());
                    }
                }
                if cid.is_none() {
                    if let Some(id) = map
                        .get("browseEndpoint")
                        .and_then(|e| e.get("browseId"))
                        .and_then(|s| s.as_str())
                        .filter(|s| s.starts_with("UC"))
                    {
                        *cid = Some(id.to_owned());
                    }
                }
                if vid.is_none() || cid.is_none() {
                    if let Some(url_path) = map
                        .get("commandMetadata")
                        .and_then(|cm| cm.get("webCommandMetadata"))
                        .and_then(|w| w.get("url"))
                        .and_then(|s| s.as_str())
                        .or_else(|| map.get("urlEndpoint").and_then(|u| u.get("url")).and_then(|s| s.as_str()))
                    {
                        if vid.is_none() {
                            let full = if url_path.starts_with('/') {
                                format!("{ORIGIN}{url_path}")
                            } else {
                                url_path.to_owned()
                            };
                            if let Some(id) = extract_video_id(&full) {
                                *vid = Some(id);
                            }
                        }
                        if cid.is_none() {
                            if let Some(pos) = url_path.find("/channel/UC") {
                                let rest = &url_path[pos + "/channel/".len()..];
                                let uc: String = rest
                                    .chars()
                                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                                    .collect();
                                if uc.starts_with("UC") && uc.len() >= 12 {
                                    *cid = Some(uc);
                                }
                            }
                        }
                    }
                }
                for (k, child) in map {
                    if k == "menu" || k == "contextualMenu" || k == "recordNotificationInteractionsEndpoint" {
                        continue;
                    }
                    if vid.is_some() && cid.is_some() {
                        return;
                    }
                    walk_ep(child, vid, cid);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    if vid.is_some() && cid.is_some() {
                        return;
                    }
                    walk_ep(child, vid, cid);
                }
            }
            _ => {}
        }
    }

    walk_ep(val, &mut video_id, &mut channel_id);
    if channel_id.is_none() {
        channel_id = val["browseEndpoint"]["browseId"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
    }
    (video_id, channel_id)
}

pub fn parse_notifications_menu(v: &Value) -> (Vec<NotificationMenuItem>, u32, Option<String>) {
    let mut items = Vec::new();
    let mut unseen_hint: Option<u32> = None;
    let mut seen_params: Option<String> = None;
    let mut seen_keys = HashSet::<String>::new();

    fn extract_seen_params(val: &Value, out: &mut Option<String>) {
        if out.is_some() {
            return;
        }
        match val {
            Value::Object(map) => {
                // Never inspect overflow/contextual menus inside notification items:
                // those contain Hide / Turn-off-channel `recordNotificationInteractionsEndpoint`
                // actions rather than a menu-level mark-seen endpoint.
                if map.contains_key("contextualMenu")
                    || map.contains_key("menuRenderer")
                    || map.contains_key("menuServiceItemRenderer")
                    || map.contains_key("menuNavigationItemRenderer")
                {
                    return;
                }
                if let Some(req) = map
                    .get("recordNotificationInteractionsEndpoint")
                    .and_then(|e| e.get("serializedInteractionsRequest"))
                    .and_then(|s| s.as_str())
                {
                    *out = Some(req.to_owned());
                    return;
                }
                for child in map.values() {
                    extract_seen_params(child, out);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    extract_seen_params(child, out);
                }
            }
            _ => {}
        }
    }

    fn section_header_text(v: &Value) -> Option<String> {
        let hdr = v
            .get("notificationSectionHeaderRenderer")
            .or_else(|| v.get("multiPageMenuNotificationSectionHeaderRenderer"))
            .or_else(|| v.get("header").and_then(|h| h.get("notificationSectionHeaderRenderer")))
            .or_else(|| {
                v.get("header")
                    .and_then(|h| h.get("multiPageMenuNotificationSectionHeaderRenderer"))
            })
            .or_else(|| v.get("itemSectionHeaderRenderer"))
            .or_else(|| v.get("header"));
        if let Some(h) = hdr {
            for k in ["headerText", "title", "text", "label"] {
                if let Some(t) = h.get(k).and_then(text).filter(|s| !s.trim().is_empty()) {
                    return Some(t);
                }
            }
        }
        for k in ["headerText", "sectionTitle", "title"] {
            if let Some(t) = v.get(k).and_then(text).filter(|s| !s.trim().is_empty()) {
                return Some(t);
            }
        }
        None
    }

    fn build_entity_map(v: &Value) -> HashMap<String, Value> {
        let mut map = HashMap::new();
        if let Some(muts) = v["frameworkUpdates"]["entityBatchUpdate"]["mutations"].as_array() {
            for m in muts {
                if let (Some(k), Some(p)) = (m["entityKey"].as_str(), m.get("payload")) {
                    map.insert(k.to_owned(), p.clone());
                }
            }
        }
        map
    }

    fn push_notification_renderer(
        nr: &serde_json::Map<String, Value>,
        section: Option<&str>,
        items: &mut Vec<NotificationMenuItem>,
        seen_keys: &mut HashSet<String>,
    ) {
        let message = nr
            .get("shortMessage")
            .and_then(text)
            .or_else(|| nr.get("message").and_then(text))
            .or_else(|| nr.get("title").and_then(text))
            .or_else(|| nr.get("headline").and_then(text))
            .or_else(|| {
                nr.get("metadata")
                    .and_then(|m| m.get("contentViewModel"))
                    .and_then(|c| c.get("text"))
                    .and_then(text)
            })
            .or_else(|| {
                nr.get("accessibility")
                    .and_then(|a| a.get("accessibilityData"))
                    .and_then(|a| a.get("label"))
                    .and_then(|s| s.as_str())
                    .map(str::to_owned)
            })
            .unwrap_or_default();
        let sent_time_text = nr
            .get("sentTimeText")
            .and_then(text)
            .or_else(|| nr.get("sentTime").and_then(text))
            .or_else(|| nr.get("publishedTimeText").and_then(text))
            .unwrap_or_default();
        let channel_avatar_url = nr
            .get("thumbnail")
            .or_else(|| nr.get("channelThumbnail"))
            .and_then(|t| {
                t["thumbnails"]
                    .as_array()
                    .or_else(|| t["sources"].as_array())
            })
            .and_then(|a| a.last().or_else(|| a.first()))
            .and_then(|t| t["url"].as_str())
            .map(normalize_url);
        let video_thumbnail_url = nr
            .get("videoThumbnail")
            .and_then(|t| {
                t["thumbnails"]
                    .as_array()
                    .or_else(|| t["sources"].as_array())
            })
            .and_then(|a| a.last().or_else(|| a.first()))
            .and_then(|t| t["url"].as_str())
            .map(normalize_url);
        let nav = nr
            .get("navigationEndpoint")
            .or_else(|| nr.get("onTap"))
            .or_else(|| nr.get("command"))
            .or_else(|| nr.get("serviceEndpoint"));
        let (mut video_id, mut channel_id) = nav
            .map(extract_notification_targets)
            .unwrap_or((None, None));
        if video_id.is_none() && channel_id.is_none() {
            let nr_val = Value::Object(nr.clone());
            (video_id, channel_id) = extract_notification_targets(&nr_val);
        }
        let read = nr
            .get("read")
            .and_then(|b| b.as_bool())
            .or_else(|| {
                nr.get("readState")
                    .and_then(|s| s.as_str())
                    .map(|s| !s.contains("UNREAD"))
            })
            .unwrap_or(true);
        let is_live = infer_notification_is_live(&message, &sent_time_text, nr.get("videoThumbnail"));
        if !message.is_empty() {
            let dedup_key = nr
                .get("notificationId")
                .and_then(|s| s.as_str())
                .map(|id| format!("id:{id}"))
                .unwrap_or_else(|| {
                    format!(
                        "{}:{}:{}",
                        video_id.as_deref().unwrap_or(""),
                        channel_id.as_deref().unwrap_or(""),
                        message
                    )
                });
            if seen_keys.insert(dedup_key) {
                items.push(NotificationMenuItem {
                    message,
                    sent_time_text,
                    section: section.map(str::to_owned),
                    channel_avatar_url,
                    video_thumbnail_url,
                    video_id,
                    channel_id,
                    read,
                    is_live,
                });
            }
        }
    }

    fn push_notification_view_model(
        vm: &Value,
        section: Option<&str>,
        entities: &HashMap<String, Value>,
        items: &mut Vec<NotificationMenuItem>,
        seen_keys: &mut HashSet<String>,
    ) {
        let mut entity_payload: Option<&Value> = None;
        for ek in ["entityKey", "notificationKey", "key"] {
            if let Some(k) = vm[ek].as_str() {
                if let Some(p) = entities.get(k) {
                    entity_payload = Some(p);
                    break;
                }
            }
        }
        let message = text(&vm["shortMessage"])
            .or_else(|| text(&vm["title"]))
            .or_else(|| text(&vm["message"]))
            .or_else(|| text(&vm["headline"]))
            .or_else(|| text(&vm["metadata"]["contentViewModel"]["text"]))
            .or_else(|| text(&vm["metadata"]["contentText"]))
            .or_else(|| {
                vm["accessibilityText"]
                    .as_str()
                    .or_else(|| vm["accessibility"]["accessibilityData"]["label"].as_str())
                    .or_else(|| vm["rendererContext"]["accessibilityContext"]["label"].as_str())
                    .map(str::to_owned)
            })
            .or_else(|| {
                entity_payload.and_then(|p| {
                    text(&p["shortMessage"])
                        .or_else(|| text(&p["title"]))
                        .or_else(|| text(&p["message"]))
                })
            })
            .unwrap_or_default();
        if message.is_empty() {
            return;
        }
        let sent_time_text = text(&vm["sentTimeText"])
            .or_else(|| text(&vm["sentTime"]))
            .or_else(|| text(&vm["publishedTimeText"]))
            .or_else(|| text(&vm["subtitle"]))
            .unwrap_or_default();
        let channel_avatar_url = find_first_thumb_url(&vm["channelAvatar"])
            .or_else(|| find_first_thumb_url(&vm["leadingImage"]))
            .or_else(|| find_first_thumb_url(&vm["thumbnail"]));
        let video_thumbnail_url = find_first_thumb_url(&vm["videoThumbnail"])
            .or_else(|| find_first_thumb_url(&vm["trailingImage"]));
        let (video_id, channel_id) = extract_notification_targets(vm);
        let read = vm["read"]
            .as_bool()
            .or_else(|| {
                vm["readState"]
                    .as_str()
                    .map(|s| !s.contains("UNREAD"))
            })
            .unwrap_or(true);
        let dedup_key = vm["notificationId"]
            .as_str()
            .or_else(|| vm["entityKey"].as_str())
            .map(|id| format!("id:{id}"))
            .unwrap_or_else(|| {
                format!(
                    "{}:{}:{}",
                    video_id.as_deref().unwrap_or(""),
                    channel_id.as_deref().unwrap_or(""),
                    message
                )
            });
        let is_live = infer_notification_is_live(&message, &sent_time_text, vm.get("videoThumbnail"));
        if seen_keys.insert(dedup_key) {
            items.push(NotificationMenuItem {
                message,
                sent_time_text,
                section: section.map(str::to_owned),
                channel_avatar_url,
                video_thumbnail_url,
                video_id,
                channel_id,
                read,
                is_live,
            });
        }
    }

    fn infer_notification_is_live(msg: &str, time_txt: &str, thumb: Option<&Value>) -> bool {
        let m = msg.to_ascii_lowercase();
        let t = time_txt.to_ascii_lowercase();
        if m.contains(" is live")
            || m.contains("live now")
            || m.contains("sedang live")
            || m.contains("started a live stream")
            || m.contains("🔴")
            || t.contains("live now")
            || t.contains("watching")
            || t.contains("menonton")
        {
            return true;
        }
        if let Some(th) = thumb {
            let s = th.to_string().to_ascii_lowercase();
            if s.contains("\"live\"") || s.contains("\"badge_style_live\"") {
                return true;
            }
        }
        false
    }

    fn walk_notifications(
        val: &Value,
        current_section: Option<&str>,
        entities: &HashMap<String, Value>,
        items: &mut Vec<NotificationMenuItem>,
        unseen_hint: &mut Option<u32>,
        seen_keys: &mut HashSet<String>,
    ) {
        match val {
            Value::Object(map) => {
                if let Some(cnt) = map
                    .get("updateNotificationsUnseenCountAction")
                    .and_then(|a| a.get("unseenCount"))
                    .and_then(|c| c.as_u64())
                {
                    *unseen_hint = Some(cnt as u32);
                }
                if let Some(sec) = map
                    .get("multiPageMenuNotificationSectionRenderer")
                    .or_else(|| map.get("multiPageMenuSectionRenderer"))
                    .and_then(|x| x.as_object())
                {
                    let sec_val = Value::Object(sec.clone());
                    let sec_title = section_header_text(&sec_val);
                    let mut active_sec: Option<String> =
                        sec_title.or_else(|| current_section.map(str::to_owned));
                    for list_key in ["items", "contents"] {
                        if let Some(arr) = sec.get(list_key).and_then(|x| x.as_array()) {
                            for entry in arr {
                                if let Some(hdr) = section_header_text(entry) {
                                    if entry.get("notificationSectionHeaderRenderer").is_some()
                                        || entry
                                            .get("multiPageMenuNotificationSectionHeaderRenderer")
                                            .is_some()
                                        || entry.get("itemSectionHeaderRenderer").is_some()
                                    {
                                        active_sec = Some(hdr);
                                        continue;
                                    }
                                }
                                walk_notifications(
                                    entry,
                                    active_sec.as_deref(),
                                    entities,
                                    items,
                                    unseen_hint,
                                    seen_keys,
                                );
                            }
                        }
                    }
                    if let Some(cont) = sec.get("continuation") {
                        walk_notifications(
                            cont,
                            active_sec.as_deref(),
                            entities,
                            items,
                            unseen_hint,
                            seen_keys,
                        );
                    }
                    if let Some(conts) = sec.get("continuations") {
                        walk_notifications(
                            conts,
                            active_sec.as_deref(),
                            entities,
                            items,
                            unseen_hint,
                            seen_keys,
                        );
                    }
                    return;
                }
                if let Some(nr) = map.get("notificationRenderer").and_then(|x| x.as_object()) {
                    push_notification_renderer(nr, current_section, items, seen_keys);
                    return;
                }
                if let Some(nvm) = map.get("notificationViewModel") {
                    push_notification_view_model(nvm, current_section, entities, items, seen_keys);
                    return;
                }
                for child in map.values() {
                    walk_notifications(
                        child,
                        current_section,
                        entities,
                        items,
                        unseen_hint,
                        seen_keys,
                    );
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk_notifications(
                        child,
                        current_section,
                        entities,
                        items,
                        unseen_hint,
                        seen_keys,
                    );
                }
            }
            _ => {}
        }
    }

    let entities = build_entity_map(v);
    walk_notifications(v, None, &entities, &mut items, &mut unseen_hint, &mut seen_keys);
    extract_seen_params(v, &mut seen_params);
    let unread_fallback = items.iter().filter(|n| !n.read).count() as u32;
    (items, unseen_hint.unwrap_or(unread_fallback), seen_params)
}

/// Collects next-page continuation tokens from a `notification/get_notification_menu` payload
/// while explicitly skipping `reloadContinuationData` (which merely reloads Page 1 / Important).
fn find_notification_continuations(v: &Value) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(map) => {
                if let Some(tok) = map
                    .get("nextContinuationData")
                    .and_then(|c| c.get("continuation"))
                    .and_then(|s| s.as_str())
                    .filter(|s| !s.is_empty())
                {
                    if !out.iter().any(|x| x == tok) {
                        out.push(tok.to_owned());
                    }
                }
                if let Some(tok) = map
                    .get("continuationCommand")
                    .and_then(|c| c.get("token"))
                    .and_then(|s| s.as_str())
                    .filter(|s| !s.is_empty())
                {
                    if !out.iter().any(|x| x == tok) {
                        out.push(tok.to_owned());
                    }
                }
                for (k, child) in map {
                    if k == "reloadContinuationData" {
                        continue;
                    }
                    walk(child, out);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk(child, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(v, &mut out);
    out
}

pub async fn fetch_notifications_menu(
    http: &reqwest::Client,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<(Vec<NotificationMenuItem>, u32, Option<String>)> {
    let v = post_web(
        http,
        "notification/get_notification_menu",
        json!({ "notificationsMenuRequestType": "NOTIFICATIONS_MENU_REQUEST_TYPE_INBOX" }),
        cfg,
        Some(session),
    )
    .await?;
    let (mut items, unseen, mut seen_params) = parse_notifications_menu(&v);
    let mut seen_keys: HashSet<String> = items
        .iter()
        .map(|n| format!("{}:{}", n.video_id.as_deref().unwrap_or(""), n.message))
        .collect();

    // Fetch next-page continuation(s) (e.g. "More notifications" after "Important" section).
    let mut pending_tokens: Vec<String> = find_notification_continuations(&v);
    let mut tried_tokens: HashSet<String> = HashSet::new();
    let mut pages_fetched = 0usize;
    while !pending_tokens.is_empty() && items.len() < 30 && pages_fetched < 3 {
        let tok = pending_tokens.remove(0);
        if !tried_tokens.insert(tok.clone()) {
            continue;
        }
        pages_fetched += 1;

        // Modern InnerTube expects `"continuation"` in the JSON body; fall back to `"ctoken"`
        // only if `"continuation"` yields zero new items.
        let mut added = 0usize;
        let mut next_payload: Option<Value> = None;
        for body in [
            json!({
                "notificationsMenuRequestType": "NOTIFICATIONS_MENU_REQUEST_TYPE_INBOX",
                "continuation": tok,
            }),
            json!({
                "notificationsMenuRequestType": "NOTIFICATIONS_MENU_REQUEST_TYPE_INBOX",
                "ctoken": tok,
            }),
        ] {
            if let Ok(v2) = post_web(
                http,
                "notification/get_notification_menu",
                body,
                cfg,
                Some(session),
            )
            .await
            {
                let (more, _, sp2) = parse_notifications_menu(&v2);
                if seen_params.is_none() {
                    seen_params = sp2;
                }
                for it in more {
                    let key = format!("{}:{}", it.video_id.as_deref().unwrap_or(""), it.message);
                    if seen_keys.insert(key) {
                        items.push(it);
                        added += 1;
                    }
                }
                if added > 0 {
                    next_payload = Some(v2);
                    break;
                }
            }
        }
        if let Some(v2) = next_payload {
            for next_tok in find_notification_continuations(&v2) {
                if !tried_tokens.contains(&next_tok) && !pending_tokens.contains(&next_tok) {
                    pending_tokens.push(next_tok);
                }
            }
        }
    }
    Ok((items, unseen, seen_params))
}

/// Approximate age in minutes parsed from YouTube relative publish text (English & Indonesian).
pub fn publish_age_minutes(published: &str) -> Option<u64> {
    let low = published.trim().to_ascii_lowercase();
    if low.is_empty() {
        return None;
    }
    if low.contains("just now") || low.contains("baru saja") || low.contains("sedang") {
        return Some(0);
    }
    if low.contains("today") || low.contains("hari ini") {
        return Some(60);
    }
    if low.contains("yesterday") || low.contains("kemarin") {
        return Some(24 * 60);
    }
    let tokens: Vec<&str> = low.split_whitespace().collect();
    for (i, tok) in tokens.iter().enumerate() {
        let num = tok
            .trim_matches(|c: char| !c.is_ascii_digit())
            .parse::<u64>()
            .ok();
        let Some(n) = num else {
            continue;
        };
        let unit = tokens.get(i + 1).copied().unwrap_or("");
        if unit.starts_with("second") || unit.starts_with("sec") || unit.starts_with("detik") {
            return Some(0);
        }
        if unit.starts_with("minute") || unit.starts_with("min") || unit.starts_with("menit") {
            return Some(n.max(1));
        }
        if unit.starts_with("hour") || unit.starts_with("hr") || unit.starts_with("jam") {
            return Some(n * 60);
        }
        if unit.starts_with("day") || unit.starts_with("hari") {
            return Some(n * 24 * 60);
        }
        if unit.starts_with("week") || unit.starts_with("minggu") {
            return Some(n * 7 * 24 * 60);
        }
        if unit.starts_with("month") || unit.starts_with("bulan") {
            return Some(n * 30 * 24 * 60);
        }
        if unit.starts_with("year") || unit.starts_with("tahun") {
            return Some(n * 365 * 24 * 60);
        }
    }
    None
}

fn seeded_shuffle<T>(slice: &mut [T], seed: u64) {
    if slice.len() <= 1 {
        return;
    }
    let mut state = seed ^ 0x9e37_79b9_7f4a_7c15;
    if state == 0 {
        state = 0x517c_c1b7_2722_0a95;
    }
    for i in (1..slice.len()).rev() {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let j = ((state >> 33) as usize) % (i + 1);
        slice.swap(i, j);
    }
}

/// Build live + recent upload notifications from the user's subscribed channels when
/// InnerTube's notification menu returns empty.
pub fn build_subscription_notifications(
    sub_items: &[VideoItem],
    guide_channels: &[SidebarChannel],
    home_items: &[VideoItem],
    avatar_map: &HashMap<String, String>,
    seed: u64,
) -> (Vec<NotificationMenuItem>, u32) {
    let mut sub_channel_ids: HashSet<&str> = HashSet::new();
    let mut sub_channel_names: HashSet<String> = HashSet::new();
    let mut guide_avatars: HashMap<&str, &str> = HashMap::new();

    for ch in guide_channels {
        if !ch.browse_id.is_empty() {
            sub_channel_ids.insert(ch.browse_id.as_str());
            if let Some(av) = ch.avatar_url.as_deref().filter(|u| !u.is_empty()) {
                guide_avatars.insert(ch.browse_id.as_str(), av);
            }
        }
        let low = ch.name.trim().to_ascii_lowercase();
        if !low.is_empty() {
            sub_channel_names.insert(low);
        }
    }
    for it in sub_items {
        if let Some(cid) = it.channel_id.as_deref().filter(|s| !s.is_empty()) {
            sub_channel_ids.insert(cid);
        }
        let low = it.channel.trim().to_ascii_lowercase();
        if !low.is_empty() && low != "unknown" {
            sub_channel_names.insert(low);
        }
    }

    let mut seen_video_ids: HashSet<&str> = HashSet::new();
    let mut candidates: Vec<&VideoItem> = Vec::new();
    for it in sub_items {
        if it.playlist_browse_id.is_none() && seen_video_ids.insert(it.id.as_str()) {
            candidates.push(it);
        }
    }
    for it in home_items {
        if it.playlist_browse_id.is_some() {
            continue;
        }
        let is_sub = it
            .channel_id
            .as_deref()
            .is_some_and(|cid| sub_channel_ids.contains(cid))
            || sub_channel_names.contains(&it.channel.trim().to_ascii_lowercase());
        if is_sub && seen_video_ids.insert(it.id.as_str()) {
            candidates.push(it);
        }
    }

    let mut live_tier: Vec<(&VideoItem, Option<u64>)> = Vec::new();
    let mut recent_tier: Vec<(&VideoItem, Option<u64>)> = Vec::new();
    let mut older_tier: Vec<(&VideoItem, Option<u64>)> = Vec::new();

    for it in candidates {
        let age_mins = publish_age_minutes(&it.published_text);
        if it.is_live {
            live_tier.push((it, age_mins));
        } else if it.is_new || age_mins.is_some_and(|m| m <= 48 * 60) {
            recent_tier.push((it, age_mins));
        } else {
            older_tier.push((it, age_mins));
        }
    }

    // Add randomized variety within each recency tier on refresh while keeping
    // fresh uploads (< 48h) and live streams clearly prioritized.
    seeded_shuffle(&mut live_tier, seed);
    seeded_shuffle(&mut recent_tier, seed.wrapping_add(1));
    // Bias recent uploads toward fresher times cleanly while preserving variety across refreshes.
    recent_tier.sort_by_key(|(_, age)| match age {
        Some(m) if *m <= 6 * 60 => 0_u8,
        Some(m) if *m <= 24 * 60 => 1_u8,
        _ => 2_u8,
    });
    seeded_shuffle(&mut older_tier, seed.wrapping_add(2));

    let max_items = 16usize;
    let mut per_channel_counts: HashMap<String, usize> = HashMap::new();
    let mut picked_video_ids: HashSet<&str> = HashSet::new();
    let mut picked: Vec<(&VideoItem, Option<u64>, bool)> = Vec::new();

    fn push_diverse<'a>(
        tier: &[(&'a VideoItem, Option<u64>)],
        is_important: bool,
        max_per_ch: usize,
        max_items: usize,
        per_channel_counts: &mut HashMap<String, usize>,
        picked_video_ids: &mut HashSet<&'a str>,
        picked: &mut Vec<(&'a VideoItem, Option<u64>, bool)>,
    ) {
        for &(it, age) in tier {
            if picked.len() >= max_items {
                break;
            }
            if picked_video_ids.contains(it.id.as_str()) {
                continue;
            }
            let ch_key = it
                .channel_id
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| it.channel.trim().to_ascii_lowercase());
            let count = per_channel_counts.get(&ch_key).copied().unwrap_or(0);
            if count < max_per_ch {
                per_channel_counts.insert(ch_key, count + 1);
                picked_video_ids.insert(it.id.as_str());
                picked.push((it, age, is_important));
            }
        }
    }

    push_diverse(
        &live_tier,
        true,
        2,
        max_items,
        &mut per_channel_counts,
        &mut picked_video_ids,
        &mut picked,
    );
    push_diverse(
        &recent_tier,
        true,
        1,
        max_items,
        &mut per_channel_counts,
        &mut picked_video_ids,
        &mut picked,
    );
    push_diverse(
        &recent_tier,
        true,
        2,
        max_items,
        &mut per_channel_counts,
        &mut picked_video_ids,
        &mut picked,
    );
    push_diverse(
        &older_tier,
        false,
        1,
        max_items,
        &mut per_channel_counts,
        &mut picked_video_ids,
        &mut picked,
    );
    push_diverse(
        &older_tier,
        false,
        2,
        max_items,
        &mut per_channel_counts,
        &mut picked_video_ids,
        &mut picked,
    );

    let mut out = Vec::with_capacity(picked.len());
    let mut unseen = 0_u32;
    for (it, age_mins, is_important) in picked {
        let ch_name = if it.channel.trim().is_empty() {
            "Subscribed channel"
        } else {
            it.channel.trim()
        };
        let message = if it.is_live {
            format!("🔴 {ch_name} is live: {}", it.title)
        } else if it.is_members_only {
            format!("New members-only video: {ch_name}: {}", it.title)
        } else if it.is_short() {
            format!("{ch_name} uploaded a Short: {}", it.title)
        } else {
            format!("{ch_name} uploaded: {}", it.title)
        };
        let sent_time_text = if it.is_live {
            if !it.views_text.trim().is_empty() {
                format!("Live now · {}", it.views_text.trim())
            } else {
                "Live now".to_owned()
            }
        } else if !it.published_text.trim().is_empty() {
            it.published_text.trim().to_owned()
        } else if it.is_new {
            "New upload".to_owned()
        } else {
            String::new()
        };
        let channel_avatar_url = it
            .channel_avatar_url
            .clone()
            .or_else(|| {
                it.channel_id
                    .as_deref()
                    .and_then(|cid| guide_avatars.get(cid).copied().map(str::to_owned))
            })
            .or_else(|| {
                it.channel_id
                    .as_deref()
                    .and_then(|cid| avatar_map.get(cid).cloned())
            });
        let video_thumbnail_url = (!it.thumbnail_url.is_empty()).then(|| it.thumbnail_url.clone());
        let read = !it.is_live && !it.is_new && age_mins.is_none_or(|m| m > 48 * 60);
        if !read {
            unseen += 1;
        }
        out.push(NotificationMenuItem {
            message,
            sent_time_text,
            section: Some(if is_important {
                "Important".to_owned()
            } else {
                "Other notifications".to_owned()
            }),
            channel_avatar_url,
            video_thumbnail_url,
            video_id: Some(it.id.clone()),
            channel_id: it.channel_id.clone(),
            read,
            is_live: it.is_live,
        });
    }
    (out, unseen)
}

pub async fn fetch_unseen_notification_count(
    http: &reqwest::Client,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<u32> {
    let v = post_web(
        http,
        "notification/get_unseen_count",
        json!({}),
        cfg,
        Some(session),
    )
    .await?;
    let (_, unseen, _) = parse_notifications_menu(&v);
    Ok(unseen)
}

pub async fn mark_notifications_seen(
    http: &reqwest::Client,
    serialized_interactions_request: &str,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    post_web(
        http,
        "notification/record_interactions",
        json!({ "serializedRecordNotificationInteractionsRequest": serialized_interactions_request }),
        cfg,
        Some(session),
    )
    .await?;
    Ok(())
}

pub async fn modify_channel_notification_preference(
    http: &reqwest::Client,
    params: &str,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<()> {
    post_web(
        http,
        "notification/modify_channel_notification_preference",
        json!({ "params": params }),
        cfg,
        Some(session),
    )
    .await?;
    Ok(())
}

pub fn parse_channel_notification_params(v: &Value) -> ChannelNotificationParams {
    let mut out = ChannelNotificationParams::default();
    let mut found_level: Option<NotificationLevel> = None;

    fn classify_level(label: &str) -> Option<NotificationLevel> {
        let low = label.trim().to_ascii_lowercase();
        if low == "all" || low.starts_with("all ") || low.contains("all notifications") {
            Some(NotificationLevel::All)
        } else if low.starts_with("personal") {
            Some(NotificationLevel::Personalized)
        } else if low == "none" || low.contains("no notifications") || low.contains("turned off") {
            Some(NotificationLevel::None)
        } else {
            None
        }
    }

    fn find_modify_params(val: &Value) -> Option<String> {
        match val {
            Value::Object(map) => {
                if let Some(p) = map
                    .get("modifyChannelNotificationPreferenceEndpoint")
                    .and_then(|e| e.get("params"))
                    .and_then(|s| s.as_str())
                {
                    return Some(p.to_owned());
                }
                for child in map.values() {
                    if let Some(p) = find_modify_params(child) {
                        return Some(p);
                    }
                }
                None
            }
            Value::Array(arr) => arr.iter().find_map(find_modify_params),
            _ => None,
        }
    }

    fn walk(
        val: &Value,
        out: &mut ChannelNotificationParams,
        found_level: &mut Option<NotificationLevel>,
    ) {
        match val {
            Value::Object(map) => {
                if let Some(tbr) = map
                    .get("subscriptionNotificationToggleButtonRenderer")
                    .and_then(|x| x.as_object())
                {
                    if let Some(cur_id) = tbr.get("currentStateId").and_then(|n| n.as_i64()) {
                        let mut mapped = None;
                        if let Some(states) = tbr.get("states").and_then(|s| s.as_array()) {
                            for st in states {
                                if st.get("stateId").and_then(|n| n.as_i64()) == Some(cur_id) {
                                    let icon = st["state"]["buttonRenderer"]["icon"]["iconType"]
                                        .as_str()
                                        .unwrap_or_default();
                                    let tip = st["state"]["buttonRenderer"]["tooltip"]
                                        .as_str()
                                        .or_else(|| {
                                            st["state"]["buttonRenderer"]["accessibility"]["label"]
                                                .as_str()
                                        })
                                        .unwrap_or_default();
                                    mapped = if icon.contains("ACTIVE") {
                                        Some(NotificationLevel::All)
                                    } else if icon.contains("OFF") {
                                        Some(NotificationLevel::None)
                                    } else if !icon.is_empty() {
                                        Some(NotificationLevel::Personalized)
                                    } else {
                                        classify_level(tip)
                                    };
                                }
                            }
                        }
                        *found_level = mapped.or(match cur_id {
                            2 => Some(NotificationLevel::All),
                            3 => Some(NotificationLevel::Personalized),
                            0 | 4 => Some(NotificationLevel::None),
                            _ => None,
                        });
                    }
                }
                if let Some(item_text) = map.get("text").and_then(text).or_else(|| {
                    map.get("title")
                        .and_then(|t| t.as_str().map(str::to_owned).or_else(|| text(t)))
                }) {
                    if let Some(lvl) = classify_level(&item_text) {
                        if let Some(p) = find_modify_params(val) {
                            match lvl {
                                NotificationLevel::All => {
                                    if out.all_params.is_none() {
                                        out.all_params = Some(p);
                                    }
                                }
                                NotificationLevel::Personalized => {
                                    if out.personalized_params.is_none() {
                                        out.personalized_params = Some(p);
                                    }
                                }
                                NotificationLevel::None => {
                                    if out.none_params.is_none() {
                                        out.none_params = Some(p);
                                    }
                                }
                            }
                        }
                    }
                }
                for child in map.values() {
                    walk(child, out, found_level);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk(child, out, found_level);
                }
            }
            _ => {}
        }
    }

    walk(v, &mut out, &mut found_level);
    if let Some(lvl) = found_level {
        out.level = lvl;
    }
    out
}

pub struct LiveChatPage {
    pub messages: Vec<LiveChatMessage>,
    pub next_token: Option<String>,
    pub send_params: Option<String>,
    pub restricted_message: Option<String>,
    pub emotes: Vec<LiveChatEmote>,
    pub view_options: Vec<LiveChatViewOption>,
    pub viewer_is_member: Option<bool>,
    pub viewer_badge_url: Option<String>,
    pub poll_interval_ms: u64,
    pub is_replay: bool,
    pub poll_action: Option<LiveChatPollAction>,
}

pub fn extract_live_chat_token_from_next(next: &Value) -> Option<String> {
    next["contents"]["twoColumnWatchNextResults"]["conversationBar"]["liveChatRenderer"]
        ["continuations"]
        .as_array()
        .and_then(|arr| {
            arr.iter().find_map(|c| {
                c["reloadContinuationData"]["continuation"]
                    .as_str()
                    .or_else(|| c["invalidationContinuationData"]["continuation"].as_str())
                    .or_else(|| c["timedContinuationData"]["continuation"].as_str())
            })
        })
        .map(str::to_owned)
}

pub async fn refresh_live_chat(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<LiveChatPage> {
    let next = fetch_next_json(http, video_id, cfg, session)
        .await
        .ok_or_else(|| anyhow::anyhow!("failed to refresh watch metadata for live chat"))?;
    let tok = extract_live_chat_token_from_next(&next)
        .ok_or_else(|| anyhow::anyhow!("live chat token unavailable"))?;
    fetch_live_chat(http, &tok, None, cfg, session).await
}

pub async fn fetch_live_chat(
    http: &reqwest::Client,
    continuation: &str,
    player_offset_ms: Option<u64>,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<LiveChatPage> {
    let (endpoint, body) = match player_offset_ms {
        Some(ms) => (
            "live_chat/get_live_chat_replay",
            json!({
                "continuation": continuation,
                "currentPlayerState": { "playerOffsetMs": ms.to_string() },
            }),
        ),
        None => (
            "live_chat/get_live_chat",
            json!({ "continuation": continuation }),
        ),
    };
    let v = post_web(http, endpoint, body, cfg, session).await?;
    Ok(parse_live_chat_response(&v))
}

fn parse_live_chat_runs(
    msg_val: &Value,
    emotes_out: &mut Vec<LiveChatEmote>,
) -> (Vec<LiveChatRun>, String) {
    let mut runs = Vec::new();
    let mut body = String::new();
    if let Some(arr) = msg_val["runs"].as_array() {
        for run in arr {
            if let Some(t) = run["text"].as_str() {
                body.push_str(t);
                runs.push(LiveChatRun::Text(t.to_owned()));
            } else if let Some(em) = run.get("emoji") {
                let url = em["image"]["thumbnails"]
                    .as_array()
                    .and_then(|a| a.last())
                    .and_then(|t| t["url"].as_str())
                    .map(normalize_url);
                let alt = em["shortcuts"]
                    .as_array()
                    .and_then(|a| a.first())
                    .and_then(|s| s.as_str())
                    .or_else(|| em["emojiId"].as_str())
                    .unwrap_or("")
                    .to_owned();
                if em["isCustomEmoji"].as_bool().unwrap_or(false) && !alt.is_empty() {
                    if let Some(eid) = em["emojiId"].as_str() {
                        if !emotes_out.iter().any(|e| e.emoji_id == eid) {
                            let category = if eid.starts_with(YT_GLOBAL_EMOJI_CHANNEL_ID) {
                                LiveChatEmoteCategory::YouTube
                            } else if eid.starts_with("UC") {
                                LiveChatEmoteCategory::Channel
                            } else {
                                LiveChatEmoteCategory::YouTube
                            };
                            let mut search_terms = Vec::new();
                            if let Some(arr) = em["searchTerms"].as_array() {
                                for s in arr.iter().filter_map(|x| x.as_str()) {
                                    if !s.is_empty() && !search_terms.iter().any(|x| x == s) {
                                        search_terms.push(s.to_owned());
                                    }
                                }
                            }
                            emotes_out.push(LiveChatEmote {
                                shortcut: alt.clone(),
                                emoji_id: eid.to_owned(),
                                url: url.clone(),
                                category,
                                is_locked: false,
                                search_terms,
                            });
                        }
                    }
                }
                body.push_str(&alt);
                runs.push(LiveChatRun::Emoji { alt, url });
            }
        }
    }
    if body.is_empty() {
        body = text(msg_val).unwrap_or_default();
    }
    (runs, body)
}

struct LiveChatAuthorBadges {
    is_owner: bool,
    is_mod: bool,
    is_member: bool,
    is_verified: bool,
    badge_url: Option<String>,
    badge_tooltip: Option<String>,
}

fn parse_live_chat_badges(r: &Value) -> LiveChatAuthorBadges {
    let mut out = LiveChatAuthorBadges {
        is_owner: false,
        is_mod: false,
        is_member: false,
        is_verified: false,
        badge_url: None,
        badge_tooltip: None,
    };
    let Some(badges) = r["authorBadges"].as_array() else {
        return out;
    };
    for b in badges {
        let br = &b["liveChatAuthorBadgeRenderer"];
        if !br.is_object() {
            continue;
        }
        let icon_type = br["icon"]["iconType"].as_str().unwrap_or("");
        let tooltip = br["tooltip"]
            .as_str()
            .or_else(|| br["accessibility"]["accessibilityData"]["label"].as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        match icon_type {
            "OWNER" => out.is_owner = true,
            "MODERATOR" => out.is_mod = true,
            "VERIFIED" | "VERIFIED_ARTIST" => out.is_verified = true,
            "MEMBER" => out.is_member = true,
            _ => {}
        }
        if let Some(thumb_url) = br["customThumbnail"]["thumbnails"]
            .as_array()
            .and_then(|a| a.last())
            .and_then(|t| t["url"].as_str())
            .map(normalize_url)
        {
            out.is_member = true;
            if out.badge_url.is_none() {
                out.badge_url = Some(thumb_url);
            }
            if out.badge_tooltip.is_none() {
                out.badge_tooltip = tooltip.clone();
            }
        } else if let Some(ref tip) = tooltip {
            let low = tip.to_ascii_lowercase();
            if low.contains("member")
                || low.contains("anggota")
                || low.contains("pelanggan")
                || low.contains("sponsor")
            {
                out.is_member = true;
                if out.badge_tooltip.is_none() {
                    out.badge_tooltip = Some(tip.clone());
                }
            }
        }
    }
    out
}

fn collect_picker_category_hints(
    v: &Value,
    channel_ids: &mut HashSet<String>,
    youtube_ids: &mut HashSet<String>,
    locked_ids: &mut HashSet<String>,
    has_upsell: &mut bool,
    has_unlocked_picker_channel_cat: &mut bool,
) {
    match v {
        Value::Object(map) => {
            if let Some(upsell) = map
                .get("emojiPickerUpsellCategoryRenderer")
                .filter(|x| x.is_object())
            {
                *has_upsell = true;
                if let Some(ids) = upsell["emojiIds"].as_array() {
                    for id in ids.iter().filter_map(|x| x.as_str()) {
                        channel_ids.insert(id.to_owned());
                        locked_ids.insert(id.to_owned());
                    }
                }
            }
            if let Some(cat) = map
                .get("emojiPickerCategoryRenderer")
                .filter(|x| x.is_object())
            {
                let cat_id = cat["categoryId"].as_str().unwrap_or("");
                let cat_type = cat["categoryType"].as_str().unwrap_or("");
                let title_low = text(&cat["title"])
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                let is_locked = cat["isLocked"].as_bool().unwrap_or(false)
                    || cat.get("lockedBadge").is_some();
                let is_yt_global = cat_id.starts_with(YT_GLOBAL_EMOJI_CHANNEL_ID)
                    || cat_type == "CATEGORY_TYPE_GLOBAL"
                    || cat_type == "CATEGORY_TYPE_UNICODE"
                    || title_low == "youtube"
                    || title_low.starts_with("youtube ");
                let is_channel = !is_yt_global
                    && (cat_type == "CATEGORY_TYPE_CUSTOM"
                        || cat_id.starts_with("UC")
                        || title_low.contains("member")
                        || title_low.contains("channel")
                        || title_low.contains("anggota"));
                if is_channel && !is_locked {
                    *has_unlocked_picker_channel_cat = true;
                }
                if let Some(ids) = cat["emojiIds"].as_array() {
                    for id in ids.iter().filter_map(|x| x.as_str()) {
                        if is_yt_global || id.starts_with(YT_GLOBAL_EMOJI_CHANNEL_ID) {
                            youtube_ids.insert(id.to_owned());
                        } else if is_channel {
                            channel_ids.insert(id.to_owned());
                        }
                        if is_locked {
                            locked_ids.insert(id.to_owned());
                        }
                    }
                }
            }
            for val in map.values() {
                collect_picker_category_hints(
                    val,
                    channel_ids,
                    youtube_ids,
                    locked_ids,
                    has_upsell,
                    has_unlocked_picker_channel_cat,
                );
            }
        }
        Value::Array(arr) => {
            for val in arr {
                collect_picker_category_hints(
                    val,
                    channel_ids,
                    youtube_ids,
                    locked_ids,
                    has_upsell,
                    has_unlocked_picker_channel_cat,
                );
            }
        }
        _ => {}
    }
}

fn parse_emoji_object(
    em: &Value,
    channel_ids: &HashSet<String>,
    youtube_ids: &HashSet<String>,
    locked_ids: &HashSet<String>,
) -> Option<LiveChatEmote> {
    let eid = em["emojiId"].as_str().filter(|s| !s.is_empty())?;
    let url = em["image"]["thumbnails"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(|t| t["url"].as_str())
        .map(normalize_url);
    let is_custom = em["isCustomEmoji"].as_bool().unwrap_or(false);
    // Keep all custom emotes plus standard emojis that have YouTube image thumbnails
    if !is_custom && url.is_none() {
        return None;
    }
    let shortcut = em["shortcuts"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|s| s.as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            if is_custom {
                em["searchTerms"]
                    .as_array()
                    .and_then(|a| a.first())
                    .and_then(|s| s.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|t| format!(":{t}:"))
            } else {
                Some(eid.to_owned())
            }
        })
        .unwrap_or_else(|| eid.to_owned());
    let mut search_terms = Vec::new();
    for key in ["shortcuts", "searchTerms"] {
        if let Some(arr) = em[key].as_array() {
            for s in arr.iter().filter_map(|x| x.as_str()) {
                if !s.is_empty() && !search_terms.iter().any(|x| x == s) {
                    search_terms.push(s.to_owned());
                }
            }
        }
    }
    let is_locked = em["isLocked"].as_bool().unwrap_or(false) || locked_ids.contains(eid);
    let is_yt_global = eid.starts_with(YT_GLOBAL_EMOJI_CHANNEL_ID) || youtube_ids.contains(eid);
    let category = if is_yt_global {
        LiveChatEmoteCategory::YouTube
    } else if channel_ids.contains(eid) || (is_custom && eid.starts_with("UC")) {
        LiveChatEmoteCategory::Channel
    } else if is_custom {
        LiveChatEmoteCategory::YouTube
    } else {
        LiveChatEmoteCategory::Standard
    };
    Some(LiveChatEmote {
        shortcut,
        emoji_id: eid.to_owned(),
        url,
        category,
        is_locked,
        search_terms,
    })
}

fn collect_picker_emotes(
    v: &Value,
    channel_ids: &HashSet<String>,
    youtube_ids: &HashSet<String>,
    locked_ids: &HashSet<String>,
    out: &mut Vec<LiveChatEmote>,
) {
    match v {
        Value::Object(map) => {
            if let Some(em) = map.get("emoji").filter(|e| e.is_object()) {
                if let Some(parsed) = parse_emoji_object(em, channel_ids, youtube_ids, locked_ids) {
                    if !out.iter().any(|e| e.emoji_id == parsed.emoji_id) {
                        out.push(parsed);
                    }
                }
            }
            if map.contains_key("emojiId") && map.contains_key("image") {
                if let Some(parsed) = parse_emoji_object(v, channel_ids, youtube_ids, locked_ids) {
                    if !out.iter().any(|e| e.emoji_id == parsed.emoji_id) {
                        out.push(parsed);
                    }
                }
            }
            for val in map.values() {
                collect_picker_emotes(val, channel_ids, youtube_ids, locked_ids, out);
            }
        }
        Value::Array(arr) => {
            for val in arr {
                collect_picker_emotes(val, channel_ids, youtube_ids, locked_ids, out);
            }
        }
        _ => {}
    }
}

fn parse_live_chat_view_options(lc: &Value) -> Vec<LiveChatViewOption> {
    let mut out = Vec::new();
    let items = lc["header"]["liveChatHeaderRenderer"]["viewSelector"]
        ["sortFilterSubMenuRenderer"]["subMenuItems"]
        .as_array();
    let Some(arr) = items else {
        return out;
    };
    for it in arr {
        let Some(title) = it["title"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(cont) = it["continuation"]["reloadContinuationData"]["continuation"]
            .as_str()
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let subtitle = it["subtitle"]
            .as_str()
            .or_else(|| it["accessibility"]["accessibilityData"]["label"].as_str())
            .unwrap_or("")
            .trim()
            .to_owned();
        let selected = it["selected"].as_bool().unwrap_or(false);
        out.push(LiveChatViewOption {
            title: title.to_owned(),
            subtitle,
            continuation: cont.to_owned(),
            selected,
        });
    }
    out
}

fn push_chat_item(
    item: &Value,
    offset_ms: Option<u64>,
    msgs: &mut Vec<LiveChatMessage>,
    emotes: &mut Vec<LiveChatEmote>,
) {
    if let Some(r) = item.get("liveChatTextMessageRenderer").filter(|x| x.is_object()) {
        let Some(id) = r["id"].as_str().map(str::to_owned) else {
            return;
        };
        let author = text(&r["authorName"]).unwrap_or_else(|| "User".to_owned());
        let avatar_url = r["authorPhoto"]["thumbnails"]
            .as_array()
            .and_then(|a| a.last())
            .and_then(|t| t["url"].as_str())
            .map(normalize_url);
        let (runs, body) = parse_live_chat_runs(&r["message"], emotes);
        if body.is_empty() && runs.is_empty() {
            return;
        }
        let badges = parse_live_chat_badges(r);
        msgs.push(LiveChatMessage {
            id,
            author,
            avatar_url,
            text: body,
            runs,
            is_owner: badges.is_owner,
            is_mod: badges.is_mod,
            is_member: badges.is_member,
            is_verified: badges.is_verified,
            badge_url: badges.badge_url,
            badge_tooltip: badges.badge_tooltip,
            kind: LiveChatKind::Normal,
            offset_ms,
        });
    } else if let Some(r) = item.get("liveChatPaidMessageRenderer").filter(|x| x.is_object()) {
        let Some(id) = r["id"].as_str().map(str::to_owned) else {
            return;
        };
        let author = text(&r["authorName"]).unwrap_or_else(|| "User".to_owned());
        let avatar_url = r["authorPhoto"]["thumbnails"]
            .as_array()
            .and_then(|a| a.last())
            .and_then(|t| t["url"].as_str())
            .map(normalize_url);
        let amount = text(&r["purchaseAmountText"]).unwrap_or_else(|| "Super Chat".to_owned());
        let bg_color = r["bodyBackgroundColor"]
            .as_u64()
            .or_else(|| r["headerBackgroundColor"].as_u64())
            .unwrap_or(0xFF15_65C0) as u32;
        let (runs, body) = parse_live_chat_runs(&r["message"], emotes);
        let badges = parse_live_chat_badges(r);
        msgs.push(LiveChatMessage {
            id,
            author,
            avatar_url,
            text: body,
            runs,
            is_owner: badges.is_owner,
            is_mod: badges.is_mod,
            is_member: badges.is_member,
            is_verified: badges.is_verified,
            badge_url: badges.badge_url,
            badge_tooltip: badges.badge_tooltip,
            kind: LiveChatKind::SuperChat { amount, bg_color },
            offset_ms,
        });
    } else if let Some(r) = item.get("liveChatMembershipItemRenderer").filter(|x| x.is_object()) {
        let Some(id) = r["id"].as_str().map(str::to_owned) else {
            return;
        };
        let author = text(&r["authorName"]).unwrap_or_else(|| "Member".to_owned());
        let avatar_url = r["authorPhoto"]["thumbnails"]
            .as_array()
            .and_then(|a| a.last())
            .and_then(|t| t["url"].as_str())
            .map(normalize_url);
        let header = text(&r["headerSubtext"])
            .or_else(|| text(&r["headerPrimaryText"]))
            .unwrap_or_else(|| "Channel Member".to_owned());
        let (runs, body) = parse_live_chat_runs(&r["message"], emotes);
        let badges = parse_live_chat_badges(r);
        msgs.push(LiveChatMessage {
            id,
            author,
            avatar_url,
            text: body,
            runs,
            is_owner: badges.is_owner,
            is_mod: badges.is_mod,
            is_member: true,
            is_verified: badges.is_verified,
            badge_url: badges.badge_url,
            badge_tooltip: badges.badge_tooltip,
            kind: LiveChatKind::Membership { header },
            offset_ms,
        });
    } else if let Some(r) = item
        .get("liveChatSponsorshipsGiftPurchaseAnnouncementRenderer")
        .filter(|x| x.is_object())
    {
        let Some(id) = r["id"].as_str().map(str::to_owned) else {
            return;
        };
        let hdr = &r["header"]["liveChatSponsorshipsHeaderRenderer"];
        let author = text(&hdr["authorName"]).unwrap_or_else(|| "Member".to_owned());
        let avatar_url = hdr["authorPhoto"]["thumbnails"]
            .as_array()
            .and_then(|a| a.last())
            .and_then(|t| t["url"].as_str())
            .map(normalize_url);
        let header = text(&hdr["primaryText"]).unwrap_or_else(|| "Gifted memberships".to_owned());
        let badges = parse_live_chat_badges(hdr);
        msgs.push(LiveChatMessage {
            id,
            author,
            avatar_url,
            text: String::new(),
            runs: Vec::new(),
            is_owner: badges.is_owner,
            is_mod: badges.is_mod,
            is_member: true,
            is_verified: badges.is_verified,
            badge_url: badges.badge_url,
            badge_tooltip: badges.badge_tooltip,
            kind: LiveChatKind::Membership { header },
            offset_ms,
        });
    }
}

fn clean_restricted_message(raw: String) -> String {
    let mut s = raw.trim().to_owned();
    for suffix in [
        "Learn more.",
        "Learn more",
        "Pelajari lebih lanjut.",
        "Pelajari lebih lanjut",
    ] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            s = stripped.trim().to_owned();
        }
    }
    s
}

fn find_live_chat_restricted_message(v: &Value) -> Option<String> {
    fn walk_panel(v: &Value) -> Option<String> {
        match v {
            Value::Object(map) => {
                if let Some(r) = map
                    .get("liveChatRestrictedParticipationRenderer")
                    .filter(|x| x.is_object())
                {
                    let base = text(&r["message"])
                        .or_else(|| text(&r["button"]["buttonRenderer"]["text"]))
                        .or_else(|| {
                            r["button"]["buttonRenderer"]["accessibility"]["label"]
                                .as_str()
                                .map(str::to_owned)
                        })
                        .map(clean_restricted_message)
                        .filter(|s| !s.is_empty());
                    // YouTube often puts the exact wait-duration ("subscribed for 1 minute or longer")
                    // inside `onClickCommand.showLiveChatTooltipCommand.tooltip.tooltipRenderer.{text,detailsText}`.
                    let tooltip = r
                        .get("onClickCommand")
                        .and_then(|c| c.get("showLiveChatTooltipCommand"))
                        .and_then(|c| c.get("tooltip"))
                        .and_then(|t| t.get("tooltipRenderer"))
                        .and_then(|tr| {
                            text(&tr["detailsText"]).or_else(|| text(&tr["text"]))
                        })
                        .map(clean_restricted_message)
                        .filter(|s| !s.is_empty());
                    if let Some(tip) = tooltip {
                        return Some(tip);
                    }
                    if let Some(m) = base {
                        return Some(m);
                    }
                }
                if let Some(m) = map
                    .get("disabledChatMessage")
                    .and_then(text)
                    .map(clean_restricted_message)
                    .filter(|s| !s.is_empty())
                {
                    return Some(m);
                }
                for val in map.values() {
                    if let Some(found) = walk_panel(val) {
                        return Some(found);
                    }
                }
                None
            }
            Value::Array(arr) => arr.iter().find_map(walk_panel),
            _ => None,
        }
    }

    fn walk_engagement(v: &Value) -> Option<String> {
        match v {
            Value::Object(map) => {
                if let Some(r) = map
                    .get("liveChatViewerEngagementMessageRenderer")
                    .filter(|x| x.is_object())
                {
                    if let Some(m) = text(&r["message"])
                        .map(clean_restricted_message)
                        .filter(|s| !s.is_empty())
                    {
                        let low = m.to_ascii_lowercase();
                        if low.contains("subscriber")
                            || low.contains("subscribe")
                            || low.contains("member")
                            || low.contains("anggota")
                            || low.contains("khusus")
                            || low.contains("only mode")
                            || low.contains("slow mode")
                            || low.contains("restricted")
                            || low.contains("mode lambat")
                            || low.contains("tidak dapat mengirim")
                            || low.contains("can't send")
                        {
                            return Some(m);
                        }
                    }
                }
                for val in map.values() {
                    if let Some(found) = walk_engagement(val) {
                        return Some(found);
                    }
                }
                None
            }
            Value::Array(arr) => arr.iter().find_map(walk_engagement),
            _ => None,
        }
    }

    let panel_msg = walk_panel(&v["actionPanel"]).or_else(|| walk_panel(v));
    let engagement_msg = walk_engagement(&v["actions"]);
    // Prefer the richer detailed message (e.g. includes "for 1 minute or longer") when available.
    match (engagement_msg, panel_msg) {
        (Some(eng), Some(pan)) => {
            if eng.len() >= pan.len() {
                Some(eng)
            } else {
                Some(pan)
            }
        }
        (Some(eng), None) => Some(eng),
        (None, Some(pan)) => Some(pan),
        (None, None) => None,
    }
}

/// Recursively finds `sendLiveChatMessageEndpoint.params` inside `actionPanel` OR inside
/// `actions` (`replaceLiveChatRendererAction`, which YouTube sends mid-stream when
/// Subscribers-only mode unlocks after waiting out the timer).
fn find_send_live_chat_params(v: &Value) -> Option<String> {
    match v {
        Value::Object(map) => {
            if let Some(p) = map
                .get("sendLiveChatMessageEndpoint")
                .and_then(|e| e.get("params"))
                .and_then(|s| s.as_str())
                .filter(|s| !s.is_empty())
            {
                return Some(p.to_owned());
            }
            for child in map.values() {
                if let Some(found) = find_send_live_chat_params(child) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_send_live_chat_params),
        _ => None,
    }
}

pub fn parse_live_chat_response(v: &Value) -> LiveChatPage {
    let lc = &v["continuationContents"]["liveChatContinuation"];
    let mut is_replay = false;
    let mut poll_interval_ms: u64 = 1300;
    let next_tok = lc["continuations"]
        .as_array()
        .and_then(|arr| {
            arr.iter().find_map(|c| {
                if let Some(tok) = c["liveChatReplayContinuationData"]["continuation"].as_str() {
                    is_replay = true;
                    return Some(tok);
                }
                if let Some(d) = c.get("invalidationContinuationData").filter(|x| x.is_object()) {
                    if let Some(ms) = d["timeoutMs"].as_u64() {
                        poll_interval_ms = ms.clamp(1000, 1800);
                    }
                    if let Some(tok) = d["continuation"].as_str() {
                        return Some(tok);
                    }
                }
                if let Some(d) = c.get("timedContinuationData").filter(|x| x.is_object()) {
                    if let Some(ms) = d["timeoutMs"].as_u64() {
                        poll_interval_ms = ms.clamp(1000, 1800);
                    }
                    if let Some(tok) = d["continuation"].as_str() {
                        return Some(tok);
                    }
                }
                c["reloadContinuationData"]["continuation"].as_str()
            })
        })
        .map(str::to_owned);
    let send_params = find_send_live_chat_params(&lc["actionPanel"])
        .or_else(|| find_send_live_chat_params(&lc["actions"]));
    let restricted_message = if send_params.is_none() {
        find_live_chat_restricted_message(lc)
    } else {
        None
    };

    let view_options = parse_live_chat_view_options(lc);

    let mut channel_ids = HashSet::new();
    let mut youtube_ids = HashSet::new();
    let mut locked_ids = HashSet::new();
    let mut has_upsell = false;
    let mut has_unlocked_picker_channel_cat = false;
    collect_picker_category_hints(
        &lc["actionPanel"],
        &mut channel_ids,
        &mut youtube_ids,
        &mut locked_ids,
        &mut has_upsell,
        &mut has_unlocked_picker_channel_cat,
    );

    let mut emotes: Vec<LiveChatEmote> = Vec::new();
    // 1. Top-level `emojis` array on `liveChatContinuation` holds the FULL YouTube + Channel + Standard emoji catalog
    if let Some(arr) = lc["emojis"].as_array() {
        for em in arr {
            if let Some(parsed) =
                parse_emoji_object(em, &channel_ids, &youtube_ids, &locked_ids)
            {
                if !emotes.iter().any(|e| e.emoji_id == parsed.emoji_id) {
                    emotes.push(parsed);
                }
            }
        }
    }
    // 2. Also scan actionPanel for any inline custom emotes
    collect_picker_emotes(
        &lc["actionPanel"],
        &channel_ids,
        &youtube_ids,
        &locked_ids,
        &mut emotes,
    );

    // Detect whether the signed-in viewer is a channel member strictly from the viewer's own
    // input renderer badges or an explicitly unlocked channel emote category in their own picker
    // (never from channel emotes used by other viewers in chat messages).
    let has_input_renderer = lc["actionPanel"]
        .get("liveChatMessageInputRenderer")
        .is_some_and(|x| x.is_object());
    let input_badges =
        parse_live_chat_badges(&lc["actionPanel"]["liveChatMessageInputRenderer"]);
    let has_channel_emotes = emotes
        .iter()
        .any(|e| e.category == LiveChatEmoteCategory::Channel);
    let viewer_is_member = if input_badges.is_member
        || (has_input_renderer
            && has_unlocked_picker_channel_cat
            && !has_upsell
            && locked_ids.is_empty())
    {
        Some(true)
    } else if has_upsell || has_channel_emotes {
        Some(false)
    } else {
        None
    };
    let viewer_badge_url = input_badges.badge_url;

    let mut msgs = Vec::new();
    let mut poll_action: Option<LiveChatPollAction> = None;
    if let Some(actions) = lc["actions"].as_array() {
        for act in actions {
            if let Some(pa) = extract_live_chat_poll_action(act) {
                poll_action = Some(pa);
            }
            if let Some(replay) = act.get("replayChatItemAction").filter(|x| x.is_object()) {
                is_replay = true;
                let offset_ms = replay["videoOffsetTimeMsec"]
                    .as_str()
                    .and_then(|s| s.parse::<u64>().ok())
                    .or_else(|| replay["videoOffsetTimeMsec"].as_u64());
                if let Some(inner_acts) = replay["actions"].as_array() {
                    for inner in inner_acts {
                        if let Some(pa) = extract_live_chat_poll_action(inner) {
                            poll_action = Some(pa);
                        }
                        push_chat_item(
                            &inner["addChatItemAction"]["item"],
                            offset_ms,
                            &mut msgs,
                            &mut emotes,
                        );
                    }
                }
            } else {
                push_chat_item(
                    &act["addChatItemAction"]["item"],
                    None,
                    &mut msgs,
                    &mut emotes,
                );
            }
        }
    }
    LiveChatPage {
        messages: msgs,
        next_token: next_tok,
        send_params,
        restricted_message,
        emotes,
        view_options,
        viewer_is_member,
        viewer_badge_url,
        poll_interval_ms,
        is_replay,
        poll_action,
    }
}

fn parse_live_chat_poll_renderer(pr: &Value, panel_id: Option<String>) -> Option<LiveChatPoll> {
    if !pr.is_object() {
        return None;
    }
    let header = &pr["header"]["pollHeaderRenderer"];
    let question = text(&header["pollQuestion"])
        .or_else(|| text(&header["pollTextMessage"]))
        .or_else(|| text(&pr["question"]))
        .unwrap_or_default();
    let metadata_text = text(&header["metadataText"])
        .or_else(|| text(&header["metadata"]))
        .or_else(|| text(&pr["totalVotes"]))
        .unwrap_or_default();
    let author_avatar_url = header["thumbnail"]["thumbnails"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(|t| t["url"].as_str())
        .map(normalize_url);
    let poll_id = pr["liveChatPollId"]
        .as_str()
        .or_else(|| pr["pollId"].as_str())
        .or_else(|| pr["clientPollId"].as_str())
        .or_else(|| pr["id"].as_str())
        .or(panel_id.as_deref())
        .unwrap_or("")
        .to_owned();

    let mut choices = Vec::new();
    if let Some(arr) = pr["choices"].as_array() {
        for raw in arr {
            let c = raw
                .get("pollChoiceRenderer")
                .filter(|x| x.is_object())
                .unwrap_or(raw);
            let label = text(&c["text"]).unwrap_or_default();
            if label.is_empty() {
                continue;
            }
            let selected = c["selected"].as_bool().unwrap_or(false);
            let pct_sel_key = if selected {
                "votePercentageIfSelected"
            } else {
                "votePercentageIfNotSelected"
            };
            let ratio_sel_key = if selected {
                "voteRatioIfSelected"
            } else {
                "voteRatioIfNotSelected"
            };
            let vote_percentage = text(&c["votePercentage"])
                .or_else(|| text(&c[pct_sel_key]))
                .or_else(|| text(&c["votePercentageIfSelected"]))
                .unwrap_or_default();
            let vote_ratio = c["voteRatio"]
                .as_f64()
                .or_else(|| c[ratio_sel_key].as_f64())
                .or_else(|| c["voteRatioIfSelected"].as_f64())
                .map(|r| (r as f32).clamp(0.0, 1.0))
                .or_else(|| {
                    c["voteRatio"]
                        .as_str()
                        .and_then(|s| s.parse::<f32>().ok())
                        .map(|r| r.clamp(0.0, 1.0))
                })
                .or_else(|| {
                    let trimmed = vote_percentage.trim().trim_end_matches('%').trim();
                    trimmed
                        .parse::<f32>()
                        .ok()
                        .map(|p| (p / 100.0).clamp(0.0, 1.0))
                });
            let vote_percentage = if vote_percentage.is_empty() {
                vote_ratio
                    .map(|r| format!("{}%", (r * 100.0).round() as u32))
                    .unwrap_or_default()
            } else {
                vote_percentage
            };

            let (vote_endpoint, vote_payload) = match extract_live_poll_vote_command(c) {
                Some((ep, payload)) => (Some(ep), Some(payload)),
                None => {
                    if let Some(obj) = c.as_object() {
                        let keys: Vec<&str> = obj.keys().map(String::as_str).collect();
                        log::debug!(
                            "Live poll choice '{}' missing vote endpoint; keys={:?}",
                            label,
                            keys
                        );
                    }
                    (None, None)
                }
            };

            choices.push(LiveChatPollChoice {
                text: label,
                selected,
                vote_ratio,
                vote_percentage,
                vote_endpoint,
                vote_payload,
            });
        }
    }
    if choices.is_empty() && question.is_empty() {
        return None;
    }
    let closed = pr["liveChatPollType"]
        .as_str()
        .is_some_and(|t| t.contains("CLOSED"))
        || header["liveChatPollType"]
            .as_str()
            .is_some_and(|t| t.contains("CLOSED"));
    Some(LiveChatPoll {
        poll_id,
        panel_id,
        question,
        author_avatar_url,
        metadata_text,
        choices,
        closed,
    })
}

fn extract_live_chat_poll_action(act: &Value) -> Option<LiveChatPollAction> {
    if let Some(show) = act
        .get("showLiveChatActionPanelAction")
        .filter(|x| x.is_object())
    {
        let panel = &show["panelToShow"]["liveChatActionPanelRenderer"];
        let panel_id = panel["id"].as_str().map(str::to_owned);
        if let Some(poll) = parse_live_chat_poll_renderer(&panel["contents"]["pollRenderer"], panel_id)
        {
            return Some(LiveChatPollAction::Show(poll));
        }
    }
    if let Some(upd) = act
        .get("updateLiveChatPollAction")
        .filter(|x| x.is_object())
    {
        if let Some(poll) = parse_live_chat_poll_renderer(&upd["pollToUpdate"]["pollRenderer"], None)
        {
            return Some(LiveChatPollAction::Update(poll));
        }
    }
    if let Some(rep) = act
        .get("replaceLiveChatRendererAction")
        .filter(|x| x.is_object())
    {
        let panel = &rep["replacement"]["liveChatActionPanelRenderer"];
        let panel_id = panel["id"].as_str().map(str::to_owned);
        if let Some(poll) = parse_live_chat_poll_renderer(&panel["contents"]["pollRenderer"], panel_id)
        {
            return Some(LiveChatPollAction::Update(poll));
        }
    }
    if let Some(close) = act
        .get("closeLiveChatActionPanelAction")
        .filter(|x| x.is_object())
    {
        let panel_id = close["targetPanelId"].as_str().map(str::to_owned);
        return Some(LiveChatPollAction::Close { panel_id });
    }
    None
}

fn find_nested_poll_renderer(v: &Value) -> Option<&Value> {
    match v {
        Value::Object(map) => {
            if let Some(pr) = map.get("pollRenderer").filter(|x| x.is_object()) {
                return Some(pr);
            }
            for val in map.values() {
                if let Some(found) = find_nested_poll_renderer(val) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_nested_poll_renderer),
        _ => None,
    }
}

fn extract_live_poll_vote_command(v: &Value) -> Option<(String, Value)> {
    let map = v.as_object()?;

    // 1. Direct InnerTube POST command with commandMetadata.webCommandMetadata.apiUrl
    if let Some(api_raw) = map
        .get("commandMetadata")
        .and_then(|m| m["webCommandMetadata"]["apiUrl"].as_str())
    {
        let ep = api_raw
            .strip_prefix("/youtubei/v1/")
            .or_else(|| api_raw.strip_prefix("youtubei/v1/"))
            .unwrap_or(api_raw.trim_start_matches('/'))
            .trim();
        let is_signin_or_nav = ep.is_empty()
            || ep.starts_with("browse")
            || ep.starts_with("account")
            || map.contains_key("signinEndpoint")
            || map.contains_key("signInEndpoint");
        if !is_signin_or_nav {
            for (k, val) in map {
                if matches!(
                    k.as_str(),
                    "commandMetadata"
                        | "clickTrackingParams"
                        | "loggingUrls"
                        | "signinEndpoint"
                        | "signInEndpoint"
                ) {
                    continue;
                }
                if let Some(obj) = val.as_object() {
                    if !obj.is_empty() {
                        return Some((ep.to_owned(), val.clone()));
                    }
                }
            }
            if let Some(p) = map.get("params").and_then(|s| s.as_str()).filter(|s| !s.is_empty()) {
                return Some((ep.to_owned(), json!({ "params": p })));
            }
        }
    }

    // 2. Fallback when commandMetadata is omitted: match known vote/action endpoint objects
    for (k, default_ep) in [
        ("sendLiveChatVoteEndpoint", "live_chat/live_chat_vote"),
        ("liveChatVoteEndpoint", "live_chat/live_chat_vote"),
        ("liveChatPollVoteEndpoint", "live_chat/live_chat_vote"),
        ("liveChatActionEndpoint", "live_chat/live_chat_action"),
        ("performLiveChatActionEndpoint", "live_chat/live_chat_action"),
    ] {
        if let Some(obj) = map.get(k).and_then(|x| x.as_object()) {
            if !obj.is_empty() {
                return Some((default_ep.to_owned(), Value::Object(obj.clone())));
            }
        }
    }

    // 3. Recurse into command wrappers & nested endpoint fields (skipping sign-in & display text)
    for k in [
        "voteEndpoint",
        "serviceEndpoint",
        "command",
        "onClick",
        "commandExecutorCommand",
    ] {
        if let Some(child) = map.get(k) {
            if let Some(found) = extract_live_poll_vote_command(child) {
                return Some(found);
            }
        }
    }
    if let Some(cmds) = map.get("commands").and_then(|x| x.as_array()) {
        for cmd in cmds {
            if let Some(found) = extract_live_poll_vote_command(cmd) {
                return Some(found);
            }
        }
    }
    for (k, val) in map {
        if matches!(
            k.as_str(),
            "text"
                | "signinEndpoint"
                | "signInEndpoint"
                | "commandMetadata"
                | "clickTrackingParams"
                | "votePercentage"
                | "voteRatio"
                | "voteEndpoint"
                | "serviceEndpoint"
                | "command"
                | "onClick"
                | "commandExecutorCommand"
                | "commands"
        ) {
            continue;
        }
        if val.is_object() {
            if let Some(found) = extract_live_poll_vote_command(val) {
                return Some(found);
            }
        } else if let Some(arr) = val.as_array() {
            for item in arr {
                if let Some(found) = extract_live_poll_vote_command(item) {
                    return Some(found);
                }
            }
        }
    }
    None
}

pub async fn vote_live_chat_poll(
    http: &reqwest::Client,
    endpoint: &str,
    payload: Value,
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<Option<LiveChatPollAction>> {
    let ep = if endpoint.trim().is_empty() {
        "live_chat/live_chat_action"
    } else {
        endpoint.trim()
    };
    log::info!("Sending live poll vote to {ep}");
    let v = post_web(http, ep, payload, cfg, Some(session)).await?;
    let mut best_poll: Option<LiveChatPollAction> = None;
    let mut saw_close: Option<LiveChatPollAction> = None;
    for arr_opt in [
        v["actions"].as_array(),
        v["onResponseReceivedActions"].as_array(),
        v["continuationContents"]["liveChatContinuation"]["actions"].as_array(),
    ] {
        if let Some(arr) = arr_opt {
            for act in arr {
                if let Some(pa) = extract_live_chat_poll_action(act) {
                    match pa {
                        LiveChatPollAction::Close { .. } => saw_close = Some(pa),
                        other => best_poll = Some(other),
                    }
                }
            }
        }
    }
    if best_poll.is_none() {
        if let Some(pr) = find_nested_poll_renderer(&v) {
            if let Some(poll) = parse_live_chat_poll_renderer(pr, None) {
                best_poll = Some(LiveChatPollAction::Update(poll));
            }
        }
    }
    // Prefer poll Show/Update over Close in a vote response; only emit Close if no poll update exists.
    let out = best_poll.or(saw_close);
    let act_keys: Vec<Vec<&str>> = v["actions"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|x| {
                    x.as_object().map(|m| {
                        m.keys()
                            .map(String::as_str)
                            .filter(|k| *k != "clickTrackingParams")
                            .collect()
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let mut_keys: Vec<Vec<&str>> = v["frameworkUpdates"]["entityBatchUpdate"]["mutations"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|m| {
                    m["payload"].as_object().map(|p| {
                        p.keys().map(String::as_str).collect()
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let poll_summary = match &out {
        Some(LiveChatPollAction::Show(p)) => format!(
            "Show(id='{}', meta='{}', choices={:?})",
            p.poll_id,
            p.metadata_text,
            p.choices
                .iter()
                .map(|c| (c.selected, c.vote_ratio, c.vote_percentage.as_str()))
                .collect::<Vec<_>>()
        ),
        Some(LiveChatPollAction::Update(p)) => format!(
            "Update(id='{}', meta='{}', choices={:?})",
            p.poll_id,
            p.metadata_text,
            p.choices
                .iter()
                .map(|c| (c.selected, c.vote_ratio, c.vote_percentage.as_str()))
                .collect::<Vec<_>>()
        ),
        Some(LiveChatPollAction::Close { panel_id }) => format!("Close({panel_id:?})"),
        None => "None".to_owned(),
    };
    log::info!(
        "Live poll vote response: actions={:?} mutations={:?} out={}",
        act_keys,
        mut_keys,
        poll_summary
    );
    Ok(out)
}

pub fn build_live_chat_segments(message: &str, emotes: &[LiveChatEmote]) -> Vec<Value> {
    if emotes.is_empty() {
        return vec![json!({ "text": message })];
    }
    let mut segments = Vec::new();
    let mut rest = message;
    let mut buf = String::new();
    while !rest.is_empty() {
        if let Some(em) = emotes
            .iter()
            .filter(|e| !e.is_locked && !e.shortcut.is_empty() && rest.starts_with(&e.shortcut))
            .max_by_key(|e| e.shortcut.len())
        {
            if !buf.is_empty() {
                segments.push(json!({ "text": std::mem::take(&mut buf) }));
            }
            if em.category == LiveChatEmoteCategory::Standard {
                segments.push(json!({ "text": em.emoji_id }));
            } else {
                segments.push(json!({ "emojiId": em.emoji_id }));
            }
            rest = &rest[em.shortcut.len()..];
        } else if let Some(ch) = rest.chars().next() {
            buf.push(ch);
            rest = &rest[ch.len_utf8()..];
        } else {
            break;
        }
    }
    if !buf.is_empty() {
        segments.push(json!({ "text": buf }));
    }
    if segments.is_empty() {
        segments.push(json!({ "text": message }));
    }
    segments
}

pub async fn send_live_chat_message(
    http: &reqwest::Client,
    params: &str,
    message: &str,
    emotes: &[LiveChatEmote],
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<Vec<LiveChatMessage>> {
    let client_id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let segments = build_live_chat_segments(message, emotes);
    let resp = post_web(
        http,
        "live_chat/send_message",
        json!({
            "params": params,
            "richMessage": {
                "textSegments": segments,
            },
            "clientMessageId": format!("yt-rust-{client_id}"),
        }),
        cfg,
        Some(session),
    )
    .await?;
    let mut echoed = Vec::new();
    let mut dummy_emotes = Vec::new();
    if let Some(actions) = resp["actions"].as_array() {
        for act in actions {
            push_chat_item(
                &act["addChatItemAction"]["item"],
                None,
                &mut echoed,
                &mut dummy_emotes,
            );
        }
    }
    Ok(echoed)
}

/// Fetch signed-in user display name, avatar, and own channel ID (`UC...`) from account_menu.
pub async fn fetch_account_info(
    http: &reqwest::Client,
    cfg: &WebConfig,
    session: &Session,
) -> Option<(String, Option<String>, Option<String>)> {
    let v = post_web(http, "account/account_menu", json!({}), cfg, Some(session))
        .await
        .ok()?;
    let header = &v["actions"][0]["openPopupAction"]["popup"]["multiPageMenuRenderer"]["header"]
        ["activeAccountHeaderRenderer"];
    let name = text(&header["accountName"])
        .or_else(|| text(&header["channelHandle"]))?;
    let avatar = header["accountPhoto"]["thumbnails"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(|t| t["url"].as_str())
        .map(|u| if u.starts_with("//") { format!("https:{u}") } else { u.to_owned() });
    let channel_id = find_first_uc_browse_id(
        &v["actions"][0]["openPopupAction"]["popup"]["multiPageMenuRenderer"],
    )
    .or_else(|| find_first_uc_browse_id(&v));
    Some((name, avatar, channel_id))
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
    Some(WatchData {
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
        hls_url: None,
        captions: Vec::new(),
        translation_languages: Vec::new(),
        transcript_params: find_transcript_params(next),
        chapters: Vec::new(),
        heatmap: parse_heatmap(next),
        storyboard: None,
        comments_token,
        live_chat_token,
        related,
        related_chips,
        related_continuation,
        is_live: is_next_live(&next),
        upcoming_waiting_message: None,
        is_members_only,
        resume_secs,
        loudness_db: None,
    })
}

fn is_next_live(next: &Value) -> bool {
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
    let next_fut = post_web(http, "next", json!({ "videoId": video_id }), cfg, session);
    let player_fut = fetch_player(http, video_id, cfg, session);
    let (next_res, player_res) = tokio::join!(next_fut, player_fut);

    let (player, client) = player_res?;
    let next = next_res.ok();
    Ok((build_watch_data(video_id, player, next), client))
}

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
) -> anyhow::Result<WatchData> {
    let js_player = jsc.player(http).await?;
    let mut player = player_tv(
        http,
        video_id,
        cfg,
        session.filter(|_| use_cookies && tv_bearer.is_none()),
        visitor_data,
        js_player.sts,
        tv_bearer,
    )
    .await?;
    jsc.solve_streaming_data(&js_player, &mut player["streamingData"], None)
        .await?;
    let data = build_watch_data(video_id, player, next);
    anyhow::ensure!(
        !data.video_formats.is_empty() || data.hls_url.is_some(),
        "TVHTML5 player returned no playable video formats"
    );
    Ok(data)
}

#[allow(clippy::too_many_arguments)]
pub async fn watch_web_safari_solved(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
    jsc: &crate::jsc::Solver,
    visitor_data: &str,
    po_tokens: Option<&crate::potoken::PoTokens>,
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
    let data = build_watch_data(video_id, player, next);
    anyhow::ensure!(
        !data.video_formats.is_empty() || data.hls_url.is_some(),
        "WEB_SAFARI player returned no playable video formats"
    );
    Ok(data)
}

#[allow(clippy::too_many_arguments)]
pub async fn watch_web_solved(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
    jsc: &crate::jsc::Solver,
    visitor_data: &str,
    po_tokens: Option<&crate::potoken::PoTokens>,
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
    let data = build_watch_data(video_id, player, next);
    anyhow::ensure!(
        !data.video_formats.is_empty() || data.hls_url.is_some(),
        "WEB player returned no playable video formats"
    );
    Ok(data)
}

fn build_watch_data(video_id: &str, player: Value, next: Option<Value>) -> WatchData {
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
            .unwrap_or(0);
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
    for f in video_formats {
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

    WatchData {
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
        hls_url,
        captions,
        translation_languages,
        transcript_params,
        chapters,
        heatmap,
        storyboard,
        comments_token,
        live_chat_token,
        related,
        related_chips,
        related_continuation,
        is_live,
        upcoming_waiting_message: None,
        is_members_only,
        resume_secs,
        loudness_db,
    }
}

pub async fn fetch_hls_variants_with_ua(
    http: &reqwest::Client,
    hls_url: &str,
    ua: &str,
) -> (Vec<VideoFormat>, Vec<AudioTrack>) {
    let Ok(resp) = http
        .get(hls_url)
        .header("User-Agent", ua)
        .timeout(Duration::from_secs(6))
        .send()
        .await
    else {
        return (Vec::new(), Vec::new());
    };
    if !resp.status().is_success() {
        return (Vec::new(), Vec::new());
    }
    let Ok(text) = resp.text().await else {
        return (Vec::new(), Vec::new());
    };
    parse_hls_master_variants(&text, hls_url)
}

fn parse_m3u8_attrs(raw: &str) -> Vec<(String, String)> {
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

fn hls_codec_mime(codecs: &str) -> String {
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

pub(crate) fn url_is_dubbed_audio(url: &str) -> bool {
    let lc = url.to_ascii_lowercase();
    lc.contains("acont=dubbed")
        || lc.contains("acont%3ddubbed")
        || lc.contains("dubbed-auto")
}

fn url_is_original_audio(url: &str) -> bool {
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

fn parse_audio_tracks(adaptive: &[Value]) -> Vec<AudioTrack> {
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
            .unwrap_or(0);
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

fn parse_captions(player: &Value) -> Vec<CaptionTrack> {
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

fn parse_translation_languages(player: &Value) -> Vec<(String, String)> {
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

fn find_transcript_params(next: &Value) -> Option<String> {
    fn walk(v: &Value) -> Option<String> {
        match v {
            Value::Object(map) => {
                if let Some(p) = map
                    .get("getTranscriptEndpoint")
                    .and_then(|e| e.get("params"))
                    .and_then(|s| s.as_str())
                    .filter(|s| !s.is_empty())
                {
                    return Some(p.to_owned());
                }
                for val in map.values() {
                    if let Some(found) = walk(val) {
                        return Some(found);
                    }
                }
                None
            }
            Value::Array(arr) => arr.iter().find_map(walk),
            _ => None,
        }
    }
    walk(&next["engagementPanels"])
}

pub async fn fetch_transcript(
    http: &reqwest::Client,
    transcript_params: Option<&str>,
    fallback_vtt_url: Option<&str>,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<Vec<TranscriptCue>> {
    if let Some(params) = transcript_params.filter(|s| !s.is_empty()) {
        if let Ok(v) = post_web(
            http,
            "get_transcript",
            json!({ "params": params }),
            cfg,
            session,
        )
        .await
        {
            let cues = parse_get_transcript_json(&v);
            if !cues.is_empty() {
                return Ok(cues);
            }
        }
    }
    if let Some(vtt_url) = fallback_vtt_url.filter(|s| !s.is_empty()) {
        let resp = http
            .get(vtt_url)
            .header("User-Agent", WEB_UA)
            .timeout(Duration::from_secs(12))
            .send()
            .await?
            .error_for_status()?;
        let body = resp.text().await?;
        let cues = parse_vtt_cues(&body);
        if !cues.is_empty() {
            return Ok(cues);
        }
    }
    anyhow::bail!("Transcript is unavailable for this video")
}

pub fn parse_get_transcript_json(v: &Value) -> Vec<TranscriptCue> {
    let mut cues = Vec::new();
    fn walk(node: &Value, cues: &mut Vec<TranscriptCue>) {
        match node {
            Value::Object(map) => {
                if let Some(seg) = map.get("transcriptSegmentRenderer") {
                    let start_ms = seg["startMs"]
                        .as_str()
                        .and_then(|s| s.parse::<u64>().ok())
                        .or_else(|| seg["startMs"].as_u64())
                        .unwrap_or(0);
                    let end_ms = seg["endMs"]
                        .as_str()
                        .and_then(|s| s.parse::<u64>().ok())
                        .or_else(|| seg["endMs"].as_u64())
                        .unwrap_or(start_ms + 2500);
                    if let Some(snippet) = text(&seg["snippet"]) {
                        let clean = snippet.replace('\n', " ").trim().to_owned();
                        if !clean.is_empty() {
                            cues.push(TranscriptCue {
                                start_secs: start_ms as f64 / 1000.0,
                                end_secs: (end_ms.max(start_ms + 200)) as f64 / 1000.0,
                                text: clean,
                            });
                        }
                    }
                    return;
                }
                for val in map.values() {
                    walk(val, cues);
                }
            }
            Value::Array(arr) => {
                for val in arr {
                    walk(val, cues);
                }
            }
            _ => {}
        }
    }
    walk(v, &mut cues);
    cues
}

fn parse_vtt_timestamp(tok: &str) -> Option<f64> {
    let clean = tok.trim().trim_start_matches('\u{feff}');
    let (hms, ms_str) = clean.split_once('.').or_else(|| clean.split_once(','))?;
    let ms: f64 = ms_str.chars().take(3).collect::<String>().parse::<f64>().ok()?;
    let ms_scale = match ms_str.len().min(3) {
        1 => 100.0,
        2 => 10.0,
        _ => 1.0,
    };
    let parts: Vec<f64> = hms.split(':').filter_map(|p| p.parse().ok()).collect();
    let secs = match parts.as_slice() {
        [m, s] => m * 60.0 + s,
        [h, m, s] => h * 3600.0 + m * 60.0 + s,
        _ => return None,
    };
    Some(secs + (ms * ms_scale) / 1000.0)
}

fn strip_vtt_tags(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_tag = false;
    for ch in line.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
}

pub fn parse_vtt_cues(vtt: &str) -> Vec<TranscriptCue> {
    let mut cues: Vec<TranscriptCue> = Vec::new();
    let normalized = vtt.replace("\r\n", "\n");
    for block in normalized.split("\n\n") {
        let mut lines = block.lines().map(str::trim).filter(|l| !l.is_empty());
        let Some(first) = lines.next() else {
            continue;
        };
        if first.starts_with("WEBVTT") || first.starts_with("NOTE") || first.starts_with("STYLE") {
            continue;
        }
        let timing_line = if first.contains("-->") {
            first
        } else if let Some(second) = lines.next().filter(|l| l.contains("-->")) {
            second
        } else {
            continue;
        };
        let Some((lhs, rhs)) = timing_line.split_once("-->") else {
            continue;
        };
        let Some(start) = parse_vtt_timestamp(lhs) else {
            continue;
        };
        let rhs_time = rhs.split_whitespace().next().unwrap_or("");
        let end = parse_vtt_timestamp(rhs_time)
            .unwrap_or(start + 2.5)
            .max(start + 0.1);
        let text = lines
            .map(strip_vtt_tags)
            .collect::<Vec<_>>()
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if text.is_empty() {
            continue;
        }
        if let Some(prev) = cues.last() {
            if prev.text == text && (start - prev.start_secs).abs() < 0.25 {
                continue;
            }
        }
        cues.push(TranscriptCue {
            start_secs: start,
            end_secs: end,
            text,
        });
    }
    cues
}

pub fn format_transcript_txt(cues: &[TranscriptCue]) -> String {
    let mut out = String::new();
    for c in cues {
        let total = c.start_secs.max(0.0).floor() as u64;
        let h = total / 3600;
        let m = (total % 3600) / 60;
        let s = total % 60;
        if h > 0 {
            out.push_str(&format!("[{h}:{m:02}:{s:02}] {}\n", c.text));
        } else {
            out.push_str(&format!("[{m:02}:{s:02}] {}\n", c.text));
        }
    }
    out
}

fn format_srt_time(secs: f64) -> String {
    let total_ms = (secs.max(0.0) * 1000.0).round() as u64;
    let h = total_ms / 3_600_000;
    let m = (total_ms % 3_600_000) / 60_000;
    let s = (total_ms % 60_000) / 1000;
    let ms = total_ms % 1000;
    format!("{h:02}:{m:02}:{s:02},{ms:03}")
}

pub fn format_transcript_srt(cues: &[TranscriptCue]) -> String {
    let mut out = String::new();
    for (idx, c) in cues.iter().enumerate() {
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            idx + 1,
            format_srt_time(c.start_secs),
            format_srt_time(c.end_secs.max(c.start_secs + 0.2)),
            c.text
        ));
    }
    out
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

fn parse_ms_value(v: &Value) -> Option<f64> {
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

fn parse_timestamp(s: &str) -> Option<f64> {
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

fn codec_rank(mime: &str) -> u8 {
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

fn is_login_or_age_error(err: &anyhow::Error) -> bool {
    let msg = err.to_string();
    msg.contains("LOGIN_REQUIRED")
        || msg.contains("Sign in")
        || msg.contains("UNPLAYABLE")
        || msg.contains("age")
}

async fn fetch_player(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    _session: Option<&Session>,
) -> anyhow::Result<(Value, PlayerClient)> {
    let visitor_data = cfg.visitor_data.as_deref();
    let gl = if cfg.gl.is_empty() { "US" } else { cfg.gl.as_str() };

    // Run both fast direct clients concurrently (~0.3s total instead of sequential timeouts).
    let (vis_res, avr_res) = tokio::join!(
        player_visionos(http, video_id, visitor_data, gl),
        player_android_vr(http, video_id, visitor_data, gl),
    );

    match select_best_player_response([
        (PlayerClient::VisionOs, vis_res),
        (PlayerClient::AndroidVr, avr_res),
    ]) {
        Ok(ok) => Ok(ok),
        Err(first_err) => {
            // YouTube Kids and some restricted streams are refused to VisionOS/Android VR
            // but succeed via the iOS HLS client.
            match player_ios(http, video_id, visitor_data, gl).await {
                Ok(v) => Ok((v, PlayerClient::Ios)),
                Err(_) => Err(first_err),
            }
        }
    }
}

async fn player_ios(
    http: &reqwest::Client,
    video_id: &str,
    visitor_data: Option<&str>,
    gl: &str,
) -> anyhow::Result<Value> {
    const IOS_UA: &str = "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";
    let mut client = json!({
        "clientName": "IOS",
        "clientVersion": "20.10.4",
        "deviceMake": "Apple",
        "deviceModel": "iPhone16,2",
        "userAgent": IOS_UA,
        "osName": "iPhone",
        "osVersion": "18.3.2.22D82",
        "hl": "en",
        "gl": gl,
    });
    if let Some(vd) = visitor_data.filter(|v| !v.is_empty()) {
        client["visitorData"] = json!(vd);
    }
    let body = json!({
        "context": { "client": client },
        "videoId": video_id,
        "contentCheckOk": true,
        "racyCheckOk": true,
    });
    let mut req = http
        .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
        .header("User-Agent", IOS_UA)
        .header("X-YouTube-Client-Name", "5")
        .header("X-YouTube-Client-Version", "20.10.4")
        .header("Origin", ORIGIN)
        .timeout(Duration::from_secs(10))
        .json(&body);
    if let Some(vd) = visitor_data.filter(|v| !v.is_empty()) {
        req = req.header("X-Goog-Visitor-Id", vd);
    }
    let resp: Value = req.send().await?.error_for_status()?.json().await?;
    check_playability(&resp)?;
    Ok(resp)
}

fn select_best_player_response(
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

async fn player_tv(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
    visitor_data: &str,
    sts: u32,
    tv_bearer: Option<&str>,
) -> anyhow::Result<Value> {
    let gl = if cfg.gl.is_empty() { "US" } else { cfg.gl.as_str() };
    let mut client = json!({
        "clientName": "TVHTML5",
        "clientVersion": TV_CLIENT_VERSION,
        "userAgent": TV_UA,
        "hl": "en",
        "gl": gl,
    });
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
        .header("User-Agent", TV_UA)
        .header("X-YouTube-Client-Name", "7")
        .header("X-YouTube-Client-Version", TV_CLIENT_VERSION)
        .header("Origin", ORIGIN)
        .timeout(Duration::from_secs(10))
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
            if let Some(page_id) = cfg
                .delegated_session_id
                .as_deref()
                .filter(|p| !p.is_empty())
            {
                req = req.header("X-Goog-PageId", page_id);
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
async fn player_web_with_ua(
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
        if let Some(page_id) = cfg
            .delegated_session_id
            .as_deref()
            .filter(|p| !p.is_empty())
        {
            req = req.header("X-Goog-PageId", page_id);
        }
    } else {
        req = req.header("Cookie", CONSENT_COOKIE);
    }
    let resp: Value = req.send().await?.error_for_status()?.json().await?;
    check_playability(&resp)?;
    Ok(resp)
}

fn is_noclen_live_tail(f: &Value, url: &str) -> bool {
    let has_clen = f["contentLength"]
        .as_str()
        .and_then(|s| s.parse::<u64>().ok())
        .or_else(|| f["contentLength"].as_u64())
        .is_some_and(|n| n > 0);
    !has_clen
        && (url.contains("noclen=1")
            || (url.contains("yt_live_broadcast") && url.contains("&live=1")))
}

fn max_format_video_height(v: &Value, bucket: &str) -> u32 {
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

/// Rank InnerTube player responses so HD adaptive (>360p) > HLS manifest > SD adaptive > muxed-only.
fn player_response_score(v: &Value) -> (u8, u32) {
    let is_live = v["videoDetails"]["isLive"].as_bool().unwrap_or(false);
    let has_hls = v["streamingData"]["hlsManifestUrl"]
        .as_str()
        .is_some_and(|s| !s.is_empty());
    let adaptive_h = max_format_video_height(v, "adaptiveFormats");
    let muxed_h = max_format_video_height(v, "formats");
    if is_live {
        if has_hls {
            return (4, adaptive_h.max(muxed_h));
        }
        if adaptive_h > 0 {
            return (3, adaptive_h);
        }
        return (u8::from(muxed_h > 0), muxed_h);
    }
    if adaptive_h > 360 {
        (4, adaptive_h)
    } else if has_hls {
        (3, adaptive_h.max(muxed_h))
    } else if adaptive_h > 0 {
        (2, adaptive_h)
    } else if muxed_h > 0 {
        (1, muxed_h)
    } else {
        (0, 0)
    }
}

#[cfg(test)]
fn has_adaptive_video_url(v: &Value) -> bool {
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
fn has_playable_url(v: &Value) -> bool {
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
fn is_preferred_player_response(v: &Value) -> bool {
    let is_live = v["videoDetails"]["isLive"].as_bool().unwrap_or(false);
    if is_live {
        has_playable_url(v)
    } else {
        has_adaptive_video_url(v)
    }
}

async fn player_visionos(
    http: &reqwest::Client,
    video_id: &str,
    visitor_data: Option<&str>,
    gl: &str,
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
    let body = json!({
        "context": { "client": client },
        "videoId": video_id,
        "contentCheckOk": true,
        "racyCheckOk": true,
    });
    let mut req = http
        .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
        .header("User-Agent", VISIONOS_UA)
        .header("X-YouTube-Client-Name", "101")
        .header("X-YouTube-Client-Version", "1.02")
        .header("Origin", ORIGIN)
        .timeout(Duration::from_secs(10))
        .json(&body);
    if let Some(vd) = visitor_data.filter(|v| !v.is_empty()) {
        req = req.header("X-Goog-Visitor-Id", vd);
    }
    let resp: Value = req.send().await?.error_for_status()?.json().await?;
    check_playability(&resp)?;
    Ok(resp)
}

async fn player_android_vr(
    http: &reqwest::Client,
    video_id: &str,
    visitor_data: Option<&str>,
    gl: &str,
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
    let body = json!({
        "context": { "client": client },
        "videoId": video_id,
        "contentCheckOk": true,
        "racyCheckOk": true,
    });
    let mut req = http
        .post("https://youtubei.googleapis.com/youtubei/v1/player?prettyPrint=false")
        .header(
            "User-Agent",
            format!("com.google.android.apps.youtube.vr.pico/{VERSION} (Linux; U; Android 10; A8110 Build/QKQ1) gzip"),
        )
        .header("X-YouTube-Client-Name", "28")
        .header("X-YouTube-Client-Version", VERSION)
        .timeout(Duration::from_secs(10))
        .json(&body);
    if let Some(vd) = visitor_data.filter(|v| !v.is_empty()) {
        req = req.header("X-Goog-Visitor-Id", vd);
    }
    let resp: Value = req.send().await?.error_for_status()?.json().await?;
    check_playability(&resp)?;
    Ok(resp)
}

fn check_playability(resp: &Value) -> anyhow::Result<()> {
    let status = &resp["playabilityStatus"];
    if status["status"] != "OK" {
        let code = status["status"].as_str().unwrap_or("UNPLAYABLE");
        let reason = status["reason"].as_str().unwrap_or("Stream unavailable");
        anyhow::bail!("{code}: {reason}");
    }
    Ok(())
}

fn parse_next_metadata(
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
                    let matched = like_status_entity_key
                        .as_deref()
                        .and_then(|key| {
                            mutations.iter().find(|m| {
                                m["entityKey"].as_str() == Some(key)
                                    && m["payload"]["likeStatusEntity"]["likeStatus"].is_string()
                            })
                        })
                        .or_else(|| {
                            mutations.iter().find(|m| {
                                m["payload"]["likeStatusEntity"]["likeStatus"].is_string()
                            })
                        });
                    if let Some(status) =
                        matched.and_then(|m| m["payload"]["likeStatusEntity"]["likeStatus"].as_str())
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

fn as_secs_f64(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
}

fn normalize_url(u: &str) -> String {
    if u.starts_with("//") {
        format!("https:{u}")
    } else {
        u.to_owned()
    }
}

fn text(v: &Value) -> Option<String> {
    if let Some(s) = v["simpleText"].as_str() {
        return Some(s.to_owned());
    }
    if let Some(s) = v["content"].as_str() {
        return Some(s.to_owned());
    }
    if let Some(runs) = v["runs"].as_array() {
        let joined: String = runs.iter().filter_map(|r| r["text"].as_str()).collect();
        if !joined.is_empty() {
            return Some(joined);
        }
    }
    None
}

fn pick_thumb(v: &Value, video_id: &str) -> String {
    if let Some(arr) = v.as_array() {
        if let Some(best) = arr
            .iter()
            .filter_map(|t| Some((t["width"].as_u64().unwrap_or(0), t["url"].as_str()?)))
            .filter(|(w, _)| *w >= 480)
            .min_by_key(|(w, _)| *w)
            .or_else(|| {
                arr.iter()
                    .filter_map(|t| Some((t["width"].as_u64().unwrap_or(0), t["url"].as_str()?)))
                    .filter(|(w, _)| *w >= 320)
                    .min_by_key(|(w, _)| *w)
            })
            .or_else(|| {
                arr.iter()
                    .filter_map(|t| Some((t["width"].as_u64().unwrap_or(0), t["url"].as_str()?)))
                    .max_by_key(|(w, _)| *w)
            })
        {
            return normalize_url(best.1);
        }
    }
    format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")
}

/// Pick highest-resolution thumbnail for vertical Shorts cards, searching `sources`/`thumbnails` arrays.
fn pick_short_thumb(root: &Value, video_id: &str) -> String {
    fn collect_sources<'a>(v: &'a Value, out: &mut Vec<(u64, &'a str)>, depth: u8) {
        if depth > 6 {
            return;
        }
        match v {
            Value::Object(map) => {
                for key in ["sources", "thumbnails"] {
                    if let Some(arr) = map.get(key).and_then(Value::as_array) {
                        for t in arr {
                            if let Some(u) = t.get("url").and_then(Value::as_str) {
                                if !u.is_empty() {
                                    let w = t.get("width").and_then(Value::as_u64).unwrap_or(0);
                                    let h = t.get("height").and_then(Value::as_u64).unwrap_or(0);
                                    out.push((w.max(1) * h.max(1), u));
                                }
                            }
                        }
                    }
                }
                for (k, child) in map {
                    if k.contains("avatar") || k.contains("Avatar") || k.contains("channel") {
                        continue;
                    }
                    collect_sources(child, out, depth + 1);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    collect_sources(child, out, depth + 1);
                }
            }
            _ => {}
        }
    }
    let mut candidates = Vec::new();
    collect_sources(root, &mut candidates, 0);
    if let Some((_, url)) = candidates.into_iter().max_by_key(|(area, _)| *area) {
        return normalize_url(url);
    }
    format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")
}

fn extract_chip_continuation(cr: &Value) -> Option<String> {
    fn walk_tok(v: &Value) -> Option<String> {
        match v {
            Value::Object(map) => {
                if let Some(tok) = map
                    .get("continuationCommand")
                    .and_then(|c| c.get("token"))
                    .and_then(|s| s.as_str())
                {
                    if !tok.is_empty() {
                        return Some(tok.to_owned());
                    }
                }
                if let Some(tok) = map
                    .get("reloadContinuationData")
                    .and_then(|c| c.get("continuation"))
                    .and_then(|s| s.as_str())
                {
                    if !tok.is_empty() {
                        return Some(tok.to_owned());
                    }
                }
                for child in map.values() {
                    if let Some(tok) = walk_tok(child) {
                        return Some(tok);
                    }
                }
                None
            }
            Value::Array(arr) => arr.iter().find_map(walk_tok),
            _ => None,
        }
    }

    walk_tok(&cr["navigationEndpoint"])
        .or_else(|| walk_tok(&cr["onSelectCommand"]))
        .or_else(|| walk_tok(&cr["tapCommand"]))
}

fn collect_chips(v: &Value) -> Vec<FeedChip> {
    let mut out = Vec::new();
    fn walk(v: &Value, out: &mut Vec<FeedChip>) {
        match v {
            Value::Object(map) => {
                if let Some(chips) = map
                    .get("feedFilterChipBarRenderer")
                    .or_else(|| map.get("chipCloudRenderer"))
                    .and_then(|c| c.get("contents"))
                    .or_else(|| {
                        map.get("chipBarViewModel")
                            .or_else(|| map.get("chipCloudRenderer"))
                            .and_then(|c| c.get("chips"))
                    })
                    .and_then(|c| c.as_array())
                {
                    for c in chips {
                        let cr = &c["chipCloudChipRenderer"];
                        if cr.is_object() {
                            if let Some(title) = text(&cr["text"]) {
                                let selected = cr["isSelected"].as_bool().unwrap_or(false);
                                let params = cr["navigationEndpoint"]["browseEndpoint"]["params"]
                                    .as_str()
                                    .map(str::to_owned);
                                let continuation = extract_chip_continuation(cr);
                                out.push(FeedChip {
                                    title,
                                    params,
                                    continuation,
                                    selected,
                                });
                            }
                            continue;
                        }
                        let cvm = &c["chipViewModel"];
                        if cvm.is_object() {
                            let title = cvm["text"]
                                .as_str()
                                .map(str::to_owned)
                                .or_else(|| text(&cvm["text"]));
                            if let Some(title) = title.filter(|s| !s.is_empty()) {
                                let selected = cvm["selected"].as_bool().unwrap_or(false);
                                let params = cvm["tapCommand"]["innertubeCommand"]["browseEndpoint"]
                                    ["params"]
                                    .as_str()
                                    .map(str::to_owned);
                                let continuation = extract_chip_continuation(cvm);
                                out.push(FeedChip {
                                    title,
                                    params,
                                    continuation,
                                    selected,
                                });
                            }
                        }
                    }
                    if !out.is_empty() {
                        return;
                    }
                }
                for val in map.values() {
                    if !out.is_empty() {
                        return;
                    }
                    walk(val, out);
                }
            }
            Value::Array(arr) => {
                for val in arr {
                    if !out.is_empty() {
                        return;
                    }
                    walk(val, out);
                }
            }
            _ => {}
        }
    }
    walk(v, &mut out);
    out
}

fn is_recent_publish_text(published: &str) -> bool {
    publish_age_minutes(published).is_some_and(|m| m <= 2 * 24 * 60)
}

fn detect_video_badges(v: &Value) -> (bool, bool) {
    let mut is_new = false;
    let mut is_members = false;
    fn walk(v: &Value, is_new: &mut bool, is_members: &mut bool) {
        match v {
            Value::Object(map) => {
                if let Some(style) = map.get("style").and_then(Value::as_str) {
                    if style.contains("MEMBERS_ONLY") {
                        *is_members = true;
                    }
                }
                if let Some(style) = map.get("badgeStyle").and_then(Value::as_str) {
                    if style.contains("MEMBERS") {
                        *is_members = true;
                    }
                }
                if let Some(ico) = map.get("iconType").and_then(Value::as_str) {
                    if ico.contains("SPONSORSHIP") || ico.contains("MEMBERS_ONLY") {
                        *is_members = true;
                    }
                }
                for key in ["label", "text", "content", "accessibilityLabel", "accessibilityText"] {
                    if let Some(s) = map.get(key).and_then(Value::as_str) {
                        let low = s.trim().to_ascii_lowercase();
                        if low == "new" || low == "baru" {
                            *is_new = true;
                        } else if low.contains("members only")
                            || low.contains("members-only")
                            || low.contains("member-only")
                            || low.contains("khusus pelanggan")
                            || low.contains("khusus member")
                            || low.contains("khusus anggota")
                        {
                            *is_members = true;
                        }
                    }
                }
                for (k, child) in map {
                    if k == "navigationEndpoint" || k == "onTap" || k == "menu" {
                        continue;
                    }
                    walk(child, is_new, is_members);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk(child, is_new, is_members);
                }
            }
            _ => {}
        }
    }
    walk(v, &mut is_new, &mut is_members);
    (is_new, is_members)
}

fn has_shorts_indicator(v: &Value) -> bool {
    match v {
        Value::Object(map) => {
            if map.contains_key("reelWatchEndpoint") {
                return true;
            }
            if let Some(t) = map.get("thumbnailOverlayTimeStatusRenderer") {
                if t["style"].as_str() == Some("SHORTS") {
                    return true;
                }
            }
            if let Some(u) = map.get("url").and_then(Value::as_str) {
                if u.starts_with("/shorts/") {
                    return true;
                }
            }
            if let Some(b) = map.get("thumbnailBadgeViewModel") {
                if b["badgeStyle"].as_str().is_some_and(|s| s.contains("SHORTS"))
                    || b["text"].as_str().is_some_and(|s| s.eq_ignore_ascii_case("SHORTS"))
                {
                    return true;
                }
            }
            map.values().any(has_shorts_indicator)
        }
        Value::Array(arr) => arr.iter().any(has_shorts_indicator),
        _ => false,
    }
}

fn is_ad_container(map: &serde_json::Map<String, Value>) -> bool {
    map.contains_key("adSlotRenderer")
        || map.contains_key("displayAdRenderer")
        || map.contains_key("promotedSparklesWebRenderer")
        || map.contains_key("promotedSparklesTextSearchRenderer")
        || map.contains_key("searchPyvRenderer")
        || map.contains_key("brandVideoSingletonRenderer")
}

fn parse_shorts_entry(
    map: &serde_json::Map<String, Value>,
    default_channel: &str,
    default_channel_id: Option<&str>,
) -> Option<VideoItem> {
    if let Some(sl) = map.get("shortsLockupViewModel") {
        let ep = &sl["onTap"]["innertubeCommand"]["reelWatchEndpoint"];
        let vid = ep["videoId"]
            .as_str()
            .or_else(|| {
                sl["entityId"]
                    .as_str()
                    .and_then(|s| s.strip_prefix("shorts-shelf-item-"))
            })?;
        if vid.len() != 11 {
            return None;
        }
        let title = sl["overlayMetadata"]["primaryText"]["content"]
            .as_str()
            .or_else(|| sl["accessibilityText"].as_str())
            .unwrap_or("Short")
            .to_owned();
        let views = sl["overlayMetadata"]["secondaryText"]["content"]
            .as_str()
            .unwrap_or("")
            .to_owned();
        let header_r = &ep["overlay"]["reelPlayerOverlayRenderer"]["reelPlayerHeaderSupportedRenderers"]
            ["reelPlayerHeaderRenderer"];
        let channel = text(&header_r["channelTitleText"])
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default_channel.to_owned());
        let channel_id = header_r["channelNavigationEndpoint"]["browseEndpoint"]["browseId"]
            .as_str()
            .filter(|s| s.starts_with("UC"))
            .map(str::to_owned)
            .or_else(|| find_first_uc_browse_id(sl))
            .or_else(|| default_channel_id.map(str::to_owned));
        let (badge_new, is_members_only) = detect_video_badges(sl);
        let is_new = badge_new || is_recent_publish_text(&views);
        let thumb = pick_short_thumb(sl, vid);
        return Some(VideoItem {
            id: vid.to_owned(),
            title,
            channel,
            channel_id,
            channel_avatar_url: None,
            views_text: views,
            published_text: String::new(),
            duration_text: "Short".to_owned(),
            thumbnail_url: thumb,
            is_live: false,
            watched_percent: None,
            resume_secs: None,
            playlist_browse_id: None,
            mix_playlist_id: None,
            playlist_set_video_id: None,
            is_new,
            is_members_only,
            ..Default::default()
        });
    }
    if let Some(ri) = map.get("reelItemRenderer") {
        let vid = ri["videoId"]
            .as_str()
            .or_else(|| ri["navigationEndpoint"]["reelWatchEndpoint"]["videoId"].as_str())?;
        if vid.len() != 11 {
            return None;
        }
        let title = text(&ri["headline"])
            .or_else(|| {
                ri["accessibility"]["accessibilityData"]["label"]
                    .as_str()
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| "Short".to_owned());
        let views = text(&ri["viewCountText"]).unwrap_or_default();
        let channel = text(&ri["shortBylineText"])
            .or_else(|| text(&ri["longBylineText"]))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default_channel.to_owned());
        let channel_id = find_first_uc_browse_id(&ri["shortBylineText"])
            .or_else(|| find_first_uc_browse_id(&ri["longBylineText"]))
            .or_else(|| default_channel_id.map(str::to_owned));
        let (badge_new, is_members_only) = detect_video_badges(ri);
        let is_new = badge_new || is_recent_publish_text(&views);
        let thumb = pick_short_thumb(ri, vid);
        return Some(VideoItem {
            id: vid.to_owned(),
            title,
            channel,
            channel_id,
            channel_avatar_url: None,
            views_text: views,
            published_text: String::new(),
            duration_text: "Short".to_owned(),
            thumbnail_url: thumb,
            is_live: false,
            watched_percent: None,
            resume_secs: None,
            playlist_browse_id: None,
            mix_playlist_id: None,
            playlist_set_video_id: None,
            is_new,
            is_members_only,
            ..Default::default()
        });
    }
    None
}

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

fn parse_shorts_sequence_response(
    v: &Value,
    seen: &mut HashSet<String>,
    out: &mut Vec<VideoItem>,
) -> Option<String> {
    if let Some(entries) = v["entries"].as_array() {
        for e in entries {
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

async fn fetch_shorts_sequence_impl(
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
    // a continuation token; follow that continuation immediately when a full batch is requested.
    if follow_if_short && !has_continuation && out.len() < 4 {
        if let Some(tok) = next_cont.clone() {
            if let Ok(v2) = post_web(
                http,
                "reel/reel_watch_sequence",
                json!({ "continuation": tok }),
                cfg,
                session,
            )
            .await
            {
                let next2 = parse_shorts_sequence_response(&v2, &mut seen, &mut out);
                if next2.is_some() {
                    next_cont = next2;
                }
            }
        }
    }

    Ok((out, next_cont))
}

fn collect_search_channels(
    v: &Value,
    out: &mut Vec<SearchChannelResult>,
    seen: &mut HashSet<String>,
) {
    match v {
        Value::Object(map) => {
            if is_ad_container(map) {
                return;
            }
            if let Some(cr) = map.get("channelRenderer") {
                if let Some(ch) = parse_channel_renderer(cr) {
                    if seen.insert(ch.id.clone()) {
                        out.push(ch);
                    }
                }
            }
            for val in map.values() {
                collect_search_channels(val, out, seen);
            }
        }
        Value::Array(arr) => {
            for val in arr {
                collect_search_channels(val, out, seen);
            }
        }
        _ => {}
    }
}

fn parse_channel_renderer(cr: &Value) -> Option<SearchChannelResult> {
    let id = cr["channelId"].as_str()?.to_owned();
    let title = text(&cr["title"])?;
    let sub_t = text(&cr["subscriberCountText"]).unwrap_or_default();
    let vid_t = text(&cr["videoCountText"]).unwrap_or_default();
    let (mut handle, subscribers_text, video_count_text) = if sub_t.trim_start().starts_with('@') {
        (sub_t, vid_t, String::new())
    } else {
        (String::new(), sub_t, vid_t)
    };
    if handle.is_empty() {
        if let Some(canon) = cr["navigationEndpoint"]["browseEndpoint"]["canonicalBaseUrl"]
            .as_str()
            .filter(|s| s.starts_with("/@"))
        {
            handle = canon.trim_start_matches('/').to_owned();
        }
    }
    let description_snippet = text(&cr["descriptionSnippet"]).unwrap_or_default();
    let avatar_url = cr["thumbnail"]["thumbnails"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(|t| t["url"].as_str())
        .map(normalize_url);
    let is_subscribed = cr["subscriptionButton"]["subscribed"]
        .as_bool()
        .unwrap_or(false);
    Some(SearchChannelResult {
        id,
        title,
        handle,
        subscribers_text,
        video_count_text,
        description_snippet,
        avatar_url,
        is_subscribed,
    })
}

fn parse_search_playlist_renderer(pr: &Value) -> Option<VideoItem> {
    let pid = pr["playlistId"].as_str()?;
    let title = text(&pr["title"])?;
    let bid = if pid.starts_with("VL") {
        pid.to_owned()
    } else {
        format!("VL{pid}")
    };
    let byline = pr["longBylineText"]["runs"]
        .get(0)
        .or_else(|| pr["shortBylineText"]["runs"].get(0));
    let channel = byline
        .and_then(|r| r["text"].as_str())
        .map(str::to_owned)
        .or_else(|| text(&pr["shortBylineText"]))
        .unwrap_or_default();
    let channel_id = byline
        .and_then(|r| r["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str())
        .map(str::to_owned);
    let count = text(&pr["videoCountText"])
        .or_else(|| {
            pr["videoCount"]
                .as_str()
                .map(|c| format!("{c} videos"))
        })
        .unwrap_or_else(|| "Playlist".to_owned());
    let thumb = pr["thumbnails"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|t| t["thumbnails"].as_array())
        .and_then(|a| a.last())
        .and_then(|t| t["url"].as_str())
        .map(normalize_url)
        .or_else(|| find_first_thumb_url(&pr["thumbnailRenderer"]))
        .or_else(|| find_first_thumb_url(&pr["thumbnail"]))
        .unwrap_or_default();
    Some(VideoItem {
        id: bid.clone(),
        title,
        channel,
        channel_id,
        channel_avatar_url: None,
        views_text: count,
        published_text: String::new(),
        duration_text: "Playlist".to_owned(),
        thumbnail_url: thumb,
        is_live: false,
        watched_percent: None,
        resume_secs: None,
        playlist_browse_id: Some(bid),
        mix_playlist_id: None,
        playlist_set_video_id: None,
        is_new: false,
        is_members_only: false,
        ..Default::default()
    })
}

fn parse_radio_renderer(rr: &Value) -> Option<VideoItem> {
    let pid = rr["playlistId"]
        .as_str()
        .or_else(|| rr["navigationEndpoint"]["watchEndpoint"]["playlistId"].as_str())?
        .to_owned();
    let title = text(&rr["title"])?;
    let seed_vid = rr["navigationEndpoint"]["watchEndpoint"]["videoId"]
        .as_str()
        .or_else(|| rr["videos"][0]["childVideoRenderer"]["videoId"].as_str())
        .filter(|s| s.len() == 11)
        .map(str::to_owned);
    let channel = text(&rr["longBylineText"])
        .or_else(|| text(&rr["shortBylineText"]))
        .or_else(|| text(&rr["secondaryTitle"]))
        .unwrap_or_else(|| "YouTube Mix".to_owned());
    let views_text = text(&rr["videoCountText"])
        .or_else(|| text(&rr["videoCountShortText"]))
        .unwrap_or_else(|| "Mix".to_owned());
    let thumb = find_first_thumb_url(&rr["thumbnail"])
        .or_else(|| {
            rr["thumbnail"]["thumbnails"]
                .as_array()
                .and_then(|a| a.last())
                .and_then(|t| t["url"].as_str())
                .map(normalize_url)
        })
        .unwrap_or_else(|| {
            seed_vid
                .as_deref()
                .map(|v| format!("https://i.ytimg.com/vi/{v}/hqdefault.jpg"))
                .unwrap_or_default()
        });
    Some(VideoItem {
        id: seed_vid.unwrap_or_else(|| pid.clone()),
        title,
        channel,
        channel_id: None,
        channel_avatar_url: None,
        views_text,
        published_text: String::new(),
        duration_text: "Mix".to_owned(),
        thumbnail_url: thumb,
        is_live: false,
        watched_percent: None,
        resume_secs: None,
        playlist_browse_id: None,
        mix_playlist_id: Some(pid),
        playlist_set_video_id: None,
        is_new: false,
        is_members_only: false,
        ..Default::default()
    })
}

fn collect_videos(v: &Value, out: &mut Vec<VideoItem>, seen: &mut HashSet<String>) {
    match v {
        Value::Object(map) => {
            if is_ad_container(map) {
                return;
            }
            if let Some(vr) = map.get("videoRenderer").or_else(|| map.get("compactVideoRenderer")) {
                if let Some(item) = parse_video_renderer(vr) {
                    if seen.insert(item.id.clone()) {
                        out.push(item);
                    }
                }
            } else if let Some(rr) = map
                .get("compactRadioRenderer")
                .or_else(|| map.get("radioRenderer"))
            {
                if let Some(item) = parse_radio_renderer(rr) {
                    let key = format!(
                        "mix:{}",
                        item.mix_playlist_id.as_deref().unwrap_or(&item.id)
                    );
                    if seen.insert(key) {
                        out.push(item);
                    }
                }
            } else if let Some(pr) = map.get("playlistRenderer") {
                if let Some(item) = parse_search_playlist_renderer(pr) {
                    if seen.insert(item.id.clone()) {
                        out.push(item);
                    }
                }
            } else if let Some(pvr) = map.get("playlistVideoRenderer") {
                if let Some(item) = parse_playlist_video_renderer(pvr) {
                    if seen.insert(item.id.clone()) {
                        out.push(item);
                    }
                }
            } else if let Some(lm) = map.get("lockupViewModel") {
                if let Some(item) = parse_lockup_view_model(lm) {
                    let key = if let Some(pid) = &item.mix_playlist_id {
                        format!("mix:{pid}")
                    } else {
                        item.id.clone()
                    };
                    if seen.insert(key) {
                        out.push(item);
                    }
                }
            } else if let Some(item) = parse_shorts_entry(map, "", None) {
                if seen.insert(item.id.clone()) {
                    out.push(item);
                }
            }
            for val in map.values() {
                collect_videos(val, out, seen);
            }
        }
        Value::Array(arr) => {
            for val in arr {
                collect_videos(val, out, seen);
            }
        }
        _ => {}
    }
}

#[cfg(windows)]
fn local_utc_offset_minutes() -> i32 {
    #[repr(C)]
    struct WinSystemTime {
        w_year: u16,
        w_month: u16,
        w_day_of_week: u16,
        w_day: u16,
        w_hour: u16,
        w_minute: u16,
        w_second: u16,
        w_milliseconds: u16,
    }
    #[repr(C)]
    struct TimeZoneInformation {
        bias: i32,
        standard_name: [u16; 32],
        standard_date: WinSystemTime,
        standard_bias: i32,
        daylight_name: [u16; 32],
        daylight_date: WinSystemTime,
        daylight_bias: i32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetTimeZoneInformation(lp_time_zone_information: *mut TimeZoneInformation) -> u32;
    }
    let mut tzi = unsafe { std::mem::zeroed::<TimeZoneInformation>() };
    match unsafe { GetTimeZoneInformation(&mut tzi) } {
        1 => -(tzi.bias + tzi.standard_bias),
        2 => -(tzi.bias + tzi.daylight_bias),
        0 => -tzi.bias,
        _ => 0,
    }
}

#[cfg(unix)]
fn local_utc_offset_minutes() -> i32 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let Some((y, mo, d, h, m)) = unix_secs_to_local_datetime(now) else {
        return 0;
    };
    let days = days_from_civil(i64::from(y), mo, d);
    let local_secs = days * 86_400 + i64::from(h) * 3600 + i64::from(m) * 60;
    let utc_mins = now / 60;
    let local_mins = local_secs / 60;
    (local_mins - utc_mins) as i32
}

#[cfg(not(any(windows, unix)))]
fn local_utc_offset_minutes() -> i32 {
    0
}

#[cfg(windows)]
fn unix_secs_to_local_datetime(unix_secs: i64) -> Option<(i32, u32, u32, u32, u32)> {
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct WinFileTime {
        dw_low_date_time: u32,
        dw_high_date_time: u32,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct WinSystemTime {
        w_year: u16,
        w_month: u16,
        w_day_of_week: u16,
        w_day: u16,
        w_hour: u16,
        w_minute: u16,
        w_second: u16,
        w_milliseconds: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn FileTimeToSystemTime(
            lp_file_time: *const WinFileTime,
            lp_system_time: *mut WinSystemTime,
        ) -> i32;
        fn SystemTimeToTzSpecificLocalTime(
            lp_time_zone_information: *const std::ffi::c_void,
            lp_universal_time: *const WinSystemTime,
            lp_local_time: *mut WinSystemTime,
        ) -> i32;
    }
    const EPOCH_DIFF_SECS: u64 = 11_644_473_600;
    let secs = u64::try_from(unix_secs).ok()?;
    let ticks = secs.checked_add(EPOCH_DIFF_SECS)?.checked_mul(10_000_000)?;
    let ft = WinFileTime {
        dw_low_date_time: ticks as u32,
        dw_high_date_time: (ticks >> 32) as u32,
    };
    let mut utc_st = unsafe { std::mem::zeroed::<WinSystemTime>() };
    let mut local_st = unsafe { std::mem::zeroed::<WinSystemTime>() };
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc_st) == 0 {
            return None;
        }
        if SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc_st, &mut local_st) == 0 {
            return None;
        }
    }
    Some((
        i32::from(local_st.w_year),
        u32::from(local_st.w_month),
        u32::from(local_st.w_day),
        u32::from(local_st.w_hour),
        u32::from(local_st.w_minute),
    ))
}

#[cfg(unix)]
fn unix_secs_to_local_datetime(unix_secs: i64) -> Option<(i32, u32, u32, u32, u32)> {
    use std::os::raw::{c_char, c_int, c_long};
    #[repr(C)]
    struct Tm {
        tm_sec: c_int,
        tm_min: c_int,
        tm_hour: c_int,
        tm_mday: c_int,
        tm_mon: c_int,
        tm_year: c_int,
        tm_wday: c_int,
        tm_yday: c_int,
        tm_isdst: c_int,
        tm_gmtoff: c_long,
        tm_zone: *const c_char,
    }
    #[link(name = "c")]
    unsafe extern "C" {
        fn localtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm;
    }
    let mut tm = unsafe { std::mem::zeroed::<Tm>() };
    let res = unsafe { localtime_r(&unix_secs, &mut tm) };
    if res.is_null() {
        return None;
    }
    Some((
        tm.tm_year + 1900,
        u32::try_from(tm.tm_mon + 1).ok()?,
        u32::try_from(tm.tm_mday).ok()?,
        u32::try_from(tm.tm_hour).ok()?,
        u32::try_from(tm.tm_min).ok()?,
    ))
}

#[cfg(unix)]
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = u64::from(m);
    let d = u64::from(d);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

#[cfg(not(any(windows, unix)))]
fn unix_secs_to_local_datetime(unix_secs: i64) -> Option<(i32, u32, u32, u32, u32)> {
    let days = unix_secs.div_euclid(86_400);
    let sod = unix_secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let y = (y + i64::from(m <= 2)) as i32;
    Some((y, m, d, (sod / 3600) as u32, ((sod % 3600) / 60) as u32))
}

fn format_upcoming_start_time(unix_secs: i64) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (year, month, day, hour, minute) = unix_secs_to_local_datetime(unix_secs)?;
    let mon = MONTHS.get(month.checked_sub(1)? as usize)?;
    Some(format!("{mon} {day}, {year}, {hour:02}:{minute:02}"))
}

fn resolve_date_placeholder(raw: &str, start_time_secs: Option<i64>) -> String {
    if !raw.contains("DATE_PLACEHOLDER") {
        return raw.to_owned();
    }
    if let Some(formatted) = start_time_secs.and_then(format_upcoming_start_time) {
        return raw.replace("DATE_PLACEHOLDER", &formatted);
    }
    raw.replace("DATE_PLACEHOLDER", "")
        .trim()
        .trim_end_matches([':', '-', '·', ','])
        .trim()
        .to_owned()
}

#[derive(Default)]
struct UpcomingReminderInfo {
    is_upcoming: bool,
    upcoming_text: String,
    start_time_secs: Option<i64>,
    reminder_set: bool,
    reminder_toggled: Option<bool>,
    reminder_hint: Option<bool>,
    add_params: Option<String>,
    remove_params: Option<String>,
}

fn collect_upcoming_reminder_endpoints(v: &Value, out: &mut UpcomingReminderInfo) {
    match v {
        Value::Object(map) => {
            if let Some(ued) = map.get("upcomingEventData").filter(|x| x.is_object()) {
                out.is_upcoming = true;
                if out.start_time_secs.is_none() {
                    out.start_time_secs = ued["startTime"]
                        .as_str()
                        .and_then(|s| s.trim().parse::<i64>().ok())
                        .or_else(|| ued["startTime"].as_i64());
                }
                if out.upcoming_text.is_empty() {
                    if let Some(t) = text(&ued["upcomingEventText"]).filter(|s| !s.is_empty()) {
                        out.upcoming_text = t;
                    }
                }
                if out.reminder_hint.is_none() {
                    out.reminder_hint = ued["isReminderSet"].as_bool();
                }
            }
            if let Some(ep) = map.get("addUpcomingEventReminderEndpoint") {
                out.is_upcoming = true;
                if out.add_params.is_none() {
                    out.add_params = ep["params"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned);
                }
            }
            if let Some(ep) = map.get("removeUpcomingEventReminderEndpoint") {
                out.is_upcoming = true;
                if out.remove_params.is_none() {
                    out.remove_params = ep["params"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned);
                }
            }
            if let Some(tbr) = map
                .get("toggleButtonRenderer")
                .or_else(|| map.get("thumbnailOverlayToggleButtonRenderer"))
                .or_else(|| map.get("toggleButtonViewModel"))
            {
                let mut sub = UpcomingReminderInfo::default();
                collect_upcoming_reminder_endpoints(tbr, &mut sub);
                if sub.is_upcoming || sub.add_params.is_some() || sub.remove_params.is_some() {
                    out.is_upcoming = true;
                    if out.add_params.is_none() {
                        out.add_params = sub.add_params;
                    }
                    if out.remove_params.is_none() {
                        out.remove_params = sub.remove_params;
                    }
                    if let Some(toggled) = tbr["isToggled"].as_bool() {
                        out.reminder_toggled = Some(toggled);
                    }
                }
            }
            for (k, val) in map {
                if k != "toggleButtonRenderer"
                    && k != "thumbnailOverlayToggleButtonRenderer"
                    && k != "toggleButtonViewModel"
                {
                    collect_upcoming_reminder_endpoints(val, out);
                }
            }
        }
        Value::Array(arr) => {
            for val in arr {
                collect_upcoming_reminder_endpoints(val, out);
            }
        }
        _ => {}
    }
}

fn extract_upcoming_info(
    v: &Value,
    duration_text: &str,
    published_text: &str,
) -> UpcomingReminderInfo {
    let mut info = UpcomingReminderInfo::default();
    collect_upcoming_reminder_endpoints(v, &mut info);
    info.reminder_set = info
        .reminder_toggled
        .or(info.reminder_hint)
        .unwrap_or(false);

    if v["thumbnailOverlays"].as_array().is_some_and(|arr| {
        arr.iter().any(|o| {
            o["thumbnailOverlayTimeStatusRenderer"]["style"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case("UPCOMING"))
        })
    }) {
        info.is_upcoming = true;
    }
    if v["badges"].as_array().is_some_and(|arr| {
        arr.iter().any(|b| {
            let label = b["metadataBadgeRenderer"]["label"]
                .as_str()
                .unwrap_or_default()
                .to_ascii_lowercase();
            let style = b["metadataBadgeRenderer"]["style"]
                .as_str()
                .unwrap_or_default();
            label == "upcoming"
                || label == "premiere"
                || label == "mendatang"
                || style.contains("UPCOMING")
        })
    }) {
        info.is_upcoming = true;
    }
    let dur_lc = duration_text.trim().to_ascii_lowercase();
    if matches!(dur_lc.as_str(), "upcoming" | "premiere" | "mendatang") {
        info.is_upcoming = true;
    }
    let pub_lc = published_text.trim().to_ascii_lowercase();
    if !info.is_upcoming
        && (pub_lc.starts_with("scheduled for")
            || pub_lc.starts_with("premieres")
            || pub_lc.starts_with("tayang perdana")
            || pub_lc.starts_with("tayang "))
    {
        info.is_upcoming = true;
    }
    if info.is_upcoming && info.upcoming_text.is_empty() && !published_text.is_empty() {
        info.upcoming_text = published_text.to_owned();
    }
    if !info.upcoming_text.is_empty() {
        info.upcoming_text = resolve_date_placeholder(&info.upcoming_text, info.start_time_secs);
    } else if info.is_upcoming {
        if let Some(formatted) = info.start_time_secs.and_then(format_upcoming_start_time) {
            info.upcoming_text = formatted;
        }
    }
    info
}

fn apply_upcoming_published_text(published_text: &mut String, upcoming: &UpcomingReminderInfo) {
    if published_text.contains("DATE_PLACEHOLDER") {
        if !upcoming.upcoming_text.is_empty()
            && !upcoming.upcoming_text.contains("DATE_PLACEHOLDER")
        {
            *published_text = upcoming.upcoming_text.clone();
        } else {
            *published_text = resolve_date_placeholder(published_text, upcoming.start_time_secs);
        }
    } else if upcoming.is_upcoming && published_text.is_empty() && !upcoming.upcoming_text.is_empty()
    {
        *published_text = upcoming.upcoming_text.clone();
    }
}

fn parse_video_renderer(vr: &Value) -> Option<VideoItem> {
    let id = vr["videoId"].as_str()?.to_owned();
    let title = text(&vr["title"])?;
    let channel_run = vr["ownerText"]["runs"]
        .get(0)
        .or_else(|| vr["longBylineText"]["runs"].get(0))
        .or_else(|| vr["shortBylineText"]["runs"].get(0));
    let channel = channel_run
        .and_then(|r| r["text"].as_str())
        .map(str::to_owned)
        .or_else(|| text(&vr["ownerText"]))
        .or_else(|| text(&vr["shortBylineText"]))
        .unwrap_or_default();
    let channel_id = channel_run
        .and_then(|r| r["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str())
        .map(str::to_owned);
    let channel_avatar_url = vr["channelThumbnailSupportedRenderers"]
        ["channelThumbnailWithLinkRenderer"]["thumbnail"]["thumbnails"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|t| t["url"].as_str())
        .map(normalize_url)
        .or_else(|| find_first_thumb_url(&vr["channelThumbnailSupportedRenderers"]))
        .or_else(|| find_first_thumb_url(&vr["channelThumbnail"]))
        .or_else(|| find_first_thumb_url(&vr["avatar"]));
    let views_text = text(&vr["shortViewCountText"])
        .or_else(|| text(&vr["viewCountText"]))
        .unwrap_or_default();
    let mut published_text = text(&vr["publishedTimeText"]).unwrap_or_default();
    let is_short = has_shorts_indicator(vr);
    let duration_text = if is_short {
        "Short".to_owned()
    } else {
        text(&vr["lengthText"]).unwrap_or_default()
    };
    let upcoming = extract_upcoming_info(vr, &duration_text, &published_text);
    let is_live = !is_short
        && !upcoming.is_upcoming
        && duration_text.is_empty()
        && vr["badges"].as_array().is_some_and(|b| {
            b.iter()
                .any(|x| x["metadataBadgeRenderer"]["style"] == "BADGE_STYLE_TYPE_LIVE_NOW")
        });
    let (badge_new, is_members_only) = detect_video_badges(&vr["badges"]);
    let (ov_new, ov_members) = detect_video_badges(&vr["thumbnailOverlays"]);
    let is_new = badge_new || ov_new || is_recent_publish_text(&published_text);
    let is_members_only = is_members_only || ov_members;
    let thumbnail_url = pick_thumb(&vr["thumbnail"]["thumbnails"], &id);
    let watched_percent = vr["thumbnailOverlays"].as_array().and_then(|arr| {
        arr.iter().find_map(|o| {
            o["thumbnailOverlayResumePlaybackRenderer"]["percentDurationWatched"]
                .as_f64()
                .filter(|&p| p > 0.0)
                .map(|p| (p as f32 / 100.0).clamp(0.0, 1.0))
        })
    });
    let resume_secs = vr["navigationEndpoint"]["watchEndpoint"]["startTimeSeconds"]
        .as_f64()
        .filter(|&s| s > 2.0);
    apply_upcoming_published_text(&mut published_text, &upcoming);
    let (not_interested_token, dont_recommend_channel_token) =
        extract_video_feedback_tokens(&vr["menu"]);

    Some(VideoItem {
        id,
        title,
        channel,
        channel_id,
        channel_avatar_url,
        views_text,
        published_text,
        duration_text: if is_live {
            "LIVE".to_owned()
        } else if upcoming.is_upcoming {
            "Upcoming".to_owned()
        } else {
            duration_text
        },
        thumbnail_url,
        is_live,
        watched_percent,
        resume_secs,
        playlist_browse_id: None,
        mix_playlist_id: None,
        playlist_set_video_id: None,
        is_new,
        is_members_only,
        is_upcoming: upcoming.is_upcoming,
        upcoming_text: upcoming.upcoming_text,
        reminder_set: upcoming.reminder_set,
        reminder_add_params: upcoming.add_params,
        reminder_remove_params: upcoming.remove_params,
        not_interested_token,
        dont_recommend_channel_token,
    })
}

fn parse_playlist_video_renderer(pvr: &Value) -> Option<VideoItem> {
    let id = pvr["videoId"].as_str()?.to_owned();
    let title = text(&pvr["title"])?;
    let channel_run = pvr["shortBylineText"]["runs"].get(0);
    let channel = channel_run
        .and_then(|r| r["text"].as_str())
        .map(str::to_owned)
        .or_else(|| text(&pvr["shortBylineText"]))
        .unwrap_or_default();
    let channel_id = channel_run
        .and_then(|r| r["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str())
        .map(str::to_owned);
    let duration_text = if has_shorts_indicator(pvr) {
        "Short".to_owned()
    } else {
        text(&pvr["lengthText"]).unwrap_or_default()
    };
    let (is_new, is_members_only) = detect_video_badges(&pvr["badges"]);
    let thumbnail_url = pick_thumb(&pvr["thumbnail"]["thumbnails"], &id);
    let watched_percent = pvr["thumbnailOverlays"].as_array().and_then(|arr| {
        arr.iter().find_map(|o| {
            o["thumbnailOverlayResumePlaybackRenderer"]["percentDurationWatched"]
                .as_f64()
                .filter(|&p| p > 0.0)
                .map(|p| (p as f32 / 100.0).clamp(0.0, 1.0))
        })
    });
    let resume_secs = pvr["navigationEndpoint"]["watchEndpoint"]["startTimeSeconds"]
        .as_f64()
        .filter(|&s| s > 2.0);
    let playlist_set_video_id = pvr["setVideoId"].as_str().map(str::to_owned);
    let mut views_text = String::new();
    let mut published_text = String::new();
    if let Some(runs) = pvr["videoInfo"]["runs"].as_array() {
        for r in runs {
            let Some(s) = r["text"].as_str().map(str::trim) else {
                continue;
            };
            if s.is_empty() || s == "•" || s == "·" {
                continue;
            }
            let low = s.to_ascii_lowercase();
            if views_text.is_empty() && (low.contains("view") || low.contains("watching")) {
                views_text = s.to_owned();
            } else if published_text.is_empty() {
                published_text = s.to_owned();
            }
        }
    }
    Some(VideoItem {
        id,
        title,
        channel,
        channel_id,
        channel_avatar_url: None,
        views_text,
        published_text,
        duration_text,
        thumbnail_url,
        is_live: false,
        watched_percent,
        resume_secs,
        playlist_browse_id: None,
        mix_playlist_id: None,
        playlist_set_video_id,
        is_new,
        is_members_only,
        ..Default::default()
    })
}

fn parse_lockup_view_model(lm: &Value) -> Option<VideoItem> {
    let ctype = lm["contentType"].as_str().unwrap_or_default();
    let mix_ep = &lm["rendererContext"]["commandContext"]["onTap"]["innertubeCommand"]
        ["watchEndpoint"];
    let ep_pid = mix_ep["playlistId"].as_str();
    let cid = lm["contentId"].as_str().unwrap_or_default();
    let is_mix = ctype.contains("MIX")
        || cid.starts_with("RD")
        || ep_pid.is_some_and(|p| p.starts_with("RD"));
    if is_mix {
        let pid = ep_pid
            .filter(|s| !s.is_empty())
            .or_else(|| (!cid.is_empty()).then_some(cid))?;
        let seed_vid = mix_ep["videoId"].as_str().filter(|s| s.len() == 11);
        let meta = &lm["metadata"]["lockupMetadataViewModel"];
        let title = meta["title"]["content"].as_str()?.to_owned();
        let subtitle: String = meta["metadata"]["contentMetadataViewModel"]["metadataRows"]
            .as_array()
            .and_then(|rows| rows.first())
            .and_then(|r| r["metadataParts"].as_array())
            .map(|parts| {
                parts
                    .iter()
                    .filter_map(|p| p["text"]["content"].as_str())
                    .collect::<Vec<_>>()
                    .join(" · ")
            })
            .unwrap_or_default();
        let thumb = lm["contentImage"]["collectionThumbnailViewModel"]["primaryThumbnail"]
            ["thumbnailViewModel"]["image"]["sources"]
            .as_array()
            .or_else(|| lm["contentImage"]["thumbnailViewModel"]["image"]["sources"].as_array())
            .and_then(|a| a.last())
            .and_then(|s| s["url"].as_str())
            .map(normalize_url)
            .unwrap_or_else(|| {
                seed_vid
                    .map(|v| format!("https://i.ytimg.com/vi/{v}/hqdefault.jpg"))
                    .unwrap_or_default()
            });
        return Some(VideoItem {
            id: seed_vid.unwrap_or(pid).to_owned(),
            title,
            channel: if subtitle.is_empty() {
                "YouTube Mix".to_owned()
            } else {
                subtitle
            },
            views_text: "Mix".to_owned(),
            duration_text: "Mix".to_owned(),
            thumbnail_url: thumb,
            mix_playlist_id: Some(pid.to_owned()),
            ..Default::default()
        });
    }
    if !ctype.is_empty() && !ctype.contains("VIDEO") && !ctype.contains("SHORT") {
        return None;
    }
    let id = lm["contentId"].as_str()?.to_owned();
    if id.len() != 11 {
        return None;
    }
    let meta = &lm["metadata"]["lockupMetadataViewModel"];
    let title = meta["title"]["content"].as_str()?.to_owned();

    let mut channel = String::new();
    let mut views_text = String::new();
    let mut published_text = String::new();
    let mut row_is_members = false;

    if let Some(rows) = meta["metadata"]["contentMetadataViewModel"]["metadataRows"].as_array() {
        for (idx, row) in rows.iter().enumerate() {
            let parts: Vec<&str> = row["metadataParts"]
                .as_array()
                .map(|a| a.iter().filter_map(|p| p["text"]["content"].as_str()).collect())
                .unwrap_or_default();
            let filtered: Vec<&str> = parts
                .into_iter()
                .filter(|p| {
                    let low = p.trim().to_ascii_lowercase();
                    if low.contains("members only")
                        || low.contains("members-only")
                        || low.contains("khusus pelanggan")
                        || low.contains("khusus member")
                        || low.contains("khusus anggota")
                    {
                        row_is_members = true;
                        false
                    } else {
                        true
                    }
                })
                .collect();
            if idx == 0 && !filtered.is_empty() {
                if filtered[0].contains("view") || filtered[0].contains("watching") {
                    views_text = filtered[0].to_owned();
                    for &p in &filtered[1..] {
                        if published_text.is_empty() {
                            published_text = p.to_owned();
                        }
                    }
                } else {
                    channel = filtered[0].to_owned();
                }
            } else {
                for p in filtered {
                    if p.contains("view") || p.contains("watching") {
                        views_text = p.to_owned();
                    } else if published_text.is_empty() {
                        published_text = p.to_owned();
                    }
                }
            }
        }
    }

    let channel_avatar_url = find_first_thumb_url(&meta["image"]);

    let thumb_vm = &lm["contentImage"]["thumbnailViewModel"];
    let (mut duration_text, mut watched_percent) = extract_lockup_thumb_meta(thumb_vm);
    let is_short = ctype.contains("SHORT") || has_shorts_indicator(lm);
    if is_short {
        duration_text = "Short".to_owned();
    }
    let thumbnail_url = if is_short {
        pick_short_thumb(lm, &id)
    } else {
        pick_thumb(&thumb_vm["image"]["sources"], &id)
    };
    let upcoming = extract_upcoming_info(lm, &duration_text, &published_text);
    let is_live = !upcoming.is_upcoming && duration_text.eq_ignore_ascii_case("LIVE");
    if upcoming.is_upcoming {
        duration_text = "Upcoming".to_owned();
    }
    apply_upcoming_published_text(&mut published_text, &upcoming);
    let (badge_new, badge_members) = detect_video_badges(lm);
    let is_members_only = row_is_members || badge_members;
    let is_new = badge_new || is_recent_publish_text(&published_text);
    let channel_id = meta["image"]["decoratedAvatarViewModel"]["rendererContext"]
        ["commandContext"]["onTap"]["innertubeCommand"]["browseEndpoint"]["browseId"]
        .as_str()
        .filter(|s| s.starts_with("UC"))
        .map(str::to_owned)
        .or_else(|| find_first_uc_browse_id(&meta["image"]))
        .or_else(|| find_first_uc_browse_id(meta));
    let mut resume_secs = find_start_time_seconds(lm);
    if watched_percent.is_none() {
        if let (Some(rs), Some(dur)) = (resume_secs, parse_timestamp(&duration_text)) {
            if dur > 10.0 && rs > 2.0 {
                watched_percent = Some(((rs / dur) as f32).clamp(0.01, 1.0));
            }
        }
    } else if resume_secs.is_none() {
        if let (Some(pct), Some(dur)) = (watched_percent, parse_timestamp(&duration_text)) {
            if dur > 10.0 && pct > 0.02 && pct < 0.96 {
                resume_secs = Some(f64::from(pct) * dur);
            }
        }
    }

    let (not_interested_token, dont_recommend_channel_token) =
        extract_video_feedback_tokens(meta);

    Some(VideoItem {
        id,
        title,
        channel,
        channel_id,
        channel_avatar_url,
        views_text,
        published_text,
        duration_text,
        thumbnail_url,
        is_live,
        watched_percent,
        resume_secs,
        playlist_browse_id: None,
        mix_playlist_id: None,
        playlist_set_video_id: None,
        is_new,
        is_members_only,
        is_upcoming: upcoming.is_upcoming,
        upcoming_text: upcoming.upcoming_text,
        reminder_set: upcoming.reminder_set,
        reminder_add_params: upcoming.add_params,
        reminder_remove_params: upcoming.remove_params,
        not_interested_token,
        dont_recommend_channel_token,
    })
}

fn find_first_uc_browse_id(v: &Value) -> Option<String> {
    match v {
        Value::Object(map) => {
            if let Some(bid) = map
                .get("browseEndpoint")
                .and_then(|b| b.get("browseId"))
                .and_then(|s| s.as_str())
                .filter(|s| s.starts_with("UC"))
            {
                return Some(bid.to_owned());
            }
            for val in map.values() {
                if let Some(bid) = find_first_uc_browse_id(val) {
                    return Some(bid);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_first_uc_browse_id),
        _ => None,
    }
}

fn extract_lockup_thumb_meta(v: &Value) -> (String, Option<f32>) {
    let mut duration = String::new();
    let mut watched_pct: Option<f32> = None;
    fn walk(v: &Value, duration: &mut String, watched_pct: &mut Option<f32>) {
        match v {
            Value::Object(map) => {
                if let Some(badge) = map.get("thumbnailBadgeViewModel") {
                    if let Some(t) = badge["text"].as_str() {
                        if t.eq_ignore_ascii_case("LIVE") || t.contains(':') {
                            *duration = t.to_owned();
                        } else if duration.is_empty() {
                            *duration = t.to_owned();
                        }
                    }
                }
                for key in [
                    "startPercent",
                    "percentDurationWatched",
                    "startPercentage",
                    "percentage",
                ] {
                    if watched_pct.is_none() {
                        if let Some(p) = map.get(key).and_then(as_secs_f64).filter(|&p| p > 0.0) {
                            let norm = if p > 1.0 { p / 100.0 } else { p };
                            *watched_pct = Some((norm as f32).clamp(0.0, 1.0));
                        }
                    }
                }
                for val in map.values() {
                    walk(val, duration, watched_pct);
                }
            }
            Value::Array(arr) => {
                for val in arr {
                    walk(val, duration, watched_pct);
                }
            }
            _ => {}
        }
    }
    walk(v, &mut duration, &mut watched_pct);
    (duration, watched_pct)
}

fn find_start_time_seconds(v: &Value) -> Option<f64> {
    match v {
        Value::Object(map) => {
            if let Some(we) = map.get("watchEndpoint") {
                if let Some(s) = as_secs_f64(&we["startTimeSeconds"]).filter(|&s| s > 2.0) {
                    return Some(s);
                }
            }
            for val in map.values() {
                if let Some(s) = find_start_time_seconds(val) {
                    return Some(s);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_start_time_seconds),
        _ => None,
    }
}

fn find_continuation_item_token(v: &Value) -> Option<String> {
    match v {
        Value::Object(map) => {
            if let Some(cir) = map.get("continuationItemRenderer") {
                if let Some(tok) = find_continuation(cir) {
                    return Some(tok);
                }
            }
            for val in map.values() {
                if let Some(tok) = find_continuation_item_token(val) {
                    return Some(tok);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_continuation_item_token),
        _ => None,
    }
}

fn find_playlists_guide_endpoint(v: &Value) -> Option<(String, Option<String>)> {
    match v {
        Value::Object(map) => {
            if let Some(entry) = map.get("guideEntryRenderer") {
                let icon_is_pl = entry["icon"]["iconType"].as_str() == Some("PLAYLISTS");
                let title_is_pl = text(&entry["formattedTitle"])
                    .or_else(|| text(&entry["title"]))
                    .is_some_and(|t| t.eq_ignore_ascii_case("playlists"));
                if icon_is_pl || title_is_pl {
                    if let Some(bid) = entry["navigationEndpoint"]["browseEndpoint"]["browseId"]
                        .as_str()
                        .filter(|s| !s.is_empty() && !s.starts_with("VL"))
                    {
                        let params = entry["navigationEndpoint"]["browseEndpoint"]["params"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .map(str::to_owned);
                        return Some((bid.to_owned(), params));
                    }
                }
            }
            for val in map.values() {
                if let Some(found) = find_playlists_guide_endpoint(val) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_playlists_guide_endpoint),
        _ => None,
    }
}

fn find_fe_playlist_endpoints(v: &Value) -> Vec<(String, Option<String>)> {
    fn walk(v: &Value, out: &mut Vec<(String, Option<String>)>) {
        match v {
            Value::Object(map) => {
                if let Some(ep) = map.get("browseEndpoint") {
                    if let Some(bid) = ep["browseId"].as_str() {
                        if bid.starts_with("FE") && bid.to_ascii_lowercase().contains("playlist") {
                            let params = ep["params"]
                                .as_str()
                                .filter(|s| !s.is_empty())
                                .map(str::to_owned);
                            if !out.iter().any(|(b, p)| b == bid && *p == params) {
                                out.push((bid.to_owned(), params));
                            }
                        }
                    }
                }
                for val in map.values() {
                    walk(val, out);
                }
            }
            Value::Array(arr) => {
                for item in arr {
                    walk(item, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(v, &mut out);
    out
}

fn collect_fe_browse_ids(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(map) => {
            if let Some(bid) = map
                .get("browseEndpoint")
                .and_then(|e| e["browseId"].as_str())
                .filter(|s| s.starts_with("FE"))
            {
                if !out.iter().any(|x| x == bid) {
                    out.push(bid.to_owned());
                }
            }
            for val in map.values() {
                collect_fe_browse_ids(val, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_fe_browse_ids(item, out);
            }
        }
        _ => {}
    }
}

fn find_first_vl_browse_id(v: &Value) -> Option<String> {
    match v {
        Value::Object(map) => {
            if let Some(bid) = map
                .get("browseEndpoint")
                .and_then(|b| b.get("browseId"))
                .and_then(Value::as_str)
                .filter(|s| s.starts_with("VL") && *s != "VLWL" && *s != "VLLL")
            {
                return Some(bid.to_owned());
            }
            for val in map.values() {
                if let Some(found) = find_first_vl_browse_id(val) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_first_vl_browse_id),
        _ => None,
    }
}

fn find_next_continuation_data(v: &Value) -> Option<String> {
    match v {
        Value::Object(map) => {
            if let Some(tok) = map
                .get("nextContinuationData")
                .and_then(|d| d.get("continuation"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                return Some(tok.to_owned());
            }
            for val in map.values() {
                if let Some(tok) = find_next_continuation_data(val) {
                    return Some(tok);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_next_continuation_data),
        _ => None,
    }
}

fn find_continuation(v: &Value) -> Option<String> {
    match v {
        Value::Object(map) => {
            if let Some(tok) = map
                .get("continuationCommand")
                .and_then(|c| c.get("token"))
                .and_then(|t| t.as_str())
            {
                return Some(tok.to_owned());
            }
            for val in map.values() {
                if let Some(tok) = find_continuation(val) {
                    return Some(tok);
                }
            }
            None
        }
        Value::Array(arr) => {
            for val in arr {
                if let Some(tok) = find_continuation(val) {
                    return Some(tok);
                }
            }
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_video_ids_from_various_youtube_links() {
        assert_eq!(extract_video_id("dQw4w9WgXcQ").as_deref(), Some("dQw4w9WgXcQ"));
        assert_eq!(
            extract_video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_video_id("https://youtu.be/dQw4w9WgXcQ?si=abc").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_video_id("https://www.youtube.com/shorts/dQw4w9WgXcQ").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(extract_video_id("rust egui tutorial"), None);
    }

    #[test]
    fn parses_chapters_from_description() {
        let desc = "Check this out:\n0:00 Intro\n01:30 - Main Topic\n1:02:10 Outro";
        let ch = parse_chapters(desc, 4000.0);
        assert_eq!(ch.len(), 3);
        assert_eq!((ch[0].start_secs, ch[0].title.as_str()), (0.0, "Intro"));
        assert_eq!((ch[1].start_secs, ch[1].title.as_str()), (90.0, "Main Topic"));
        assert_eq!((ch[2].start_secs, ch[2].title.as_str()), (3730.0, "Outro"));
    }

    #[test]
    fn parses_storyboard_spec_and_computes_frame_uv() {
        let spec = "https://i.ytimg.com/sb/abc/storyboard3_L$L/$N.jpg?sqp=1|48#27#10#10#10#1000#default#s0|160#90#12#5#2#5000#M$M#s2";
        let sb = parse_storyboard(spec).unwrap();
        assert_eq!((sb.level, sb.width, sb.cols, sb.rows), (1, 160, 5, 2));
        // 0s -> frame 0 -> sheet 0, col 0, row 0 (10 frames on sheet 0 -> 2 rows)
        let (u0, uv0) = sb.frame_at(0.0, 60.0).unwrap();
        assert_eq!(u0, "https://i.ytimg.com/sb/abc/storyboard3_L1/M0.jpg?sqp=1&sigh=s2");
        assert!((uv0[0] - 0.0).abs() < 1e-4 && (uv0[2] - 0.2).abs() < 1e-4);
        assert!((uv0[1] - 0.0).abs() < 1e-4 && (uv0[3] - 0.5).abs() < 1e-4);
        // 50s -> frame 10 -> sheet 1 (only 2 frames -> 1 row), col 0, row 0
        let (u1, uv1) = sb.frame_at(50.0, 60.0).unwrap();
        assert_eq!(u1, "https://i.ytimg.com/sb/abc/storyboard3_L1/M1.jpg?sqp=1&sigh=s2");
        assert!((uv1[1] - 0.0).abs() < 1e-4 && (uv1[3] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn parses_resume_bar_and_multi_audio_tracks() {
        let vr = json!({
            "videoId": "abcdefghijk",
            "title": { "simpleText": "Test" },
            "thumbnailOverlays": [{
                "thumbnailOverlayResumePlaybackRenderer": { "percentDurationWatched": 45 }
            }],
            "navigationEndpoint": { "watchEndpoint": { "startTimeSeconds": 128 } }
        });
        let item = parse_video_renderer(&vr).unwrap();
        assert_eq!(item.watched_percent, Some(0.45));
        assert_eq!(item.resume_secs, Some(128.0));

        let adaptive = vec![
            json!({
                "itag": 140,
                "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                "bitrate": 128000,
                "url": "https://example.com/id",
                "audioTrack": { "id": "id.3", "displayName": "Indonesian", "audioIsDefault": false }
            }),
            json!({
                "itag": 251,
                "mimeType": "audio/webm; codecs=\"opus\"",
                "bitrate": 160000,
                "url": "https://example.com/en",
                "audioTrack": { "id": "en.4", "displayName": "English original", "audioIsDefault": true }
            }),
        ];
        let tracks = parse_audio_tracks(&adaptive);
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].label, "English original");

        // Original Indonesian track must beat an English AI-dubbed track even when YouTube
        // flags the English dub with `audioIsDefault: true` due to `hl=en`.
        let dubbed_adaptive = vec![
            json!({
                "itag": 251,
                "mimeType": "audio/webm",
                "bitrate": 135000,
                "url": "https://example.com/en_dub",
                "audioTrack": { "id": "en.3", "displayName": "English (US)", "audioIsDefault": true }
            }),
            json!({
                "itag": 251,
                "mimeType": "audio/webm",
                "bitrate": 128000,
                "url": "https://example.com/id_orig",
                "audioTrack": { "id": "id.4", "displayName": "Indonesian original", "audioIsDefault": false }
            }),
        ];
        let dubbed_tracks = parse_audio_tracks(&dubbed_adaptive);
        assert_eq!(dubbed_tracks.len(), 2);
        assert_eq!(dubbed_tracks[0].label, "Indonesian original");
        assert_eq!(dubbed_tracks[1].label, "English (US)");
        assert!(tracks[0].is_default);
        assert_eq!(tracks[1].label, "Indonesian");

        let add_to = json!({
            "contents": [{
                "addToPlaylistRenderer": {
                    "playlists": [
                        { "playlistAddToOptionRenderer": { "playlistId": "WL", "title": { "simpleText": "Watch Later" }, "containsSelectedVideos": "NONE" } },
                        { "playlistAddToOptionRenderer": { "playlistId": "PL123", "title": { "simpleText": "Favorites" }, "containsSelectedVideos": "ALL" } }
                    ]
                }
            }]
        });
        let opts = parse_add_to_playlist(&add_to);
        assert_eq!(opts.len(), 2);
        assert_eq!((opts[0].id.as_str(), opts[0].is_added), ("WL", false));
        assert_eq!((opts[1].id.as_str(), opts[1].is_added), ("PL123", true));

        let lockup = json!({
            "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
            "contentId": "dQw4w9WgXcQ",
            "contentImage": {
                "thumbnailViewModel": {
                    "overlays": [{
                        "thumbnailBottomOverlayViewModel": {
                            "badges": [{
                                "thumbnailBadgeViewModel": { "text": "3:32" }
                            }],
                            "progressBar": {
                                "thumbnailOverlayProgressBarViewModel": { "startPercent": 52 }
                            }
                        }
                    }]
                }
            },
            "metadata": {
                "lockupMetadataViewModel": {
                    "title": { "content": "Song" }
                }
            }
        });
        let lm_item = parse_lockup_view_model(&lockup).unwrap();
        assert_eq!(lm_item.duration_text, "3:32");
        assert_eq!(lm_item.watched_percent, Some(0.52));
        assert!(lm_item.resume_secs.is_some());
    }

    #[test]
    fn parses_like_status_from_framework_updates() {
        let next = json!({
            "contents": {
                "twoColumnWatchNextResults": {
                    "results": {
                        "results": {
                            "contents": [{
                                "videoPrimaryInfoRenderer": {
                                    "videoActions": {
                                        "menuRenderer": {
                                            "topLevelButtons": [{
                                                "segmentedLikeDislikeButtonViewModel": {
                                                    "likeButtonViewModel": {
                                                        "likeButtonViewModel": {
                                                            "likeStatusEntityKey": "LIKE_KEY_1",
                                                            "toggleButtonViewModel": {
                                                                "toggleButtonViewModel": {
                                                                    "isToggled": false,
                                                                    "defaultButtonViewModel": {
                                                                        "buttonViewModel": { "title": "313" }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    },
                                                    "dislikeButtonViewModel": {
                                                        "dislikeButtonViewModel": {
                                                            "toggleButtonViewModel": {
                                                                "toggleButtonViewModel": { "isToggled": false }
                                                            }
                                                        }
                                                    }
                                                }
                                            }]
                                        }
                                    }
                                }
                            }]
                        }
                    }
                }
            },
            "frameworkUpdates": {
                "entityBatchUpdate": {
                    "mutations": [{
                        "entityKey": "LIKE_KEY_1",
                        "payload": {
                            "likeStatusEntity": {
                                "likeStatus": "LIKE"
                            }
                        }
                    }]
                }
            }
        });
        let (_, _, likes, liked, disliked, _, _, _, _, _, _, _, _, _, _) =
            parse_next_metadata(&next, "abc12345678");
        assert_eq!(likes, "313");
        assert!(liked);
        assert!(!disliked);
    }

    #[test]
    fn find_continuation_item_token_ignores_chip_continuations() {
        let sec = json!({
            "secondaryResults": {
                "results": [
                    {
                        "relatedChipCloudRenderer": {
                            "content": {
                                "chipCloudRenderer": {
                                    "chips": [{
                                        "chipCloudChipRenderer": {
                                            "navigationEndpoint": {
                                                "continuationCommand": { "token": "CHIP_TOKEN" }
                                            }
                                        }
                                    }]
                                }
                            }
                        }
                    },
                    {
                        "continuationItemRenderer": {
                            "continuationEndpoint": {
                                "continuationCommand": { "token": "PAGE_TOKEN_2" }
                            }
                        }
                    }
                ]
            }
        });
        assert_eq!(
            find_continuation_item_token(&sec).as_deref(),
            Some("PAGE_TOKEN_2")
        );
    }

    #[test]
    fn archived_vod_with_live_chat_token_is_not_marked_live() {
        let archived = json!({
            "contents": {
                "twoColumnWatchNextResults": {
                    "results": {
                        "results": {
                            "contents": [{
                                "videoPrimaryInfoRenderer": {
                                    "viewCount": {
                                        "videoViewCountRenderer": { "isLive": false }
                                    }
                                }
                            }]
                        }
                    },
                    "conversationBar": {
                        "liveChatRenderer": {
                            "continuations": [{
                                "reloadContinuationData": { "continuation": "REPLAY_TOKEN" }
                            }]
                        }
                    }
                }
            }
        });
        assert!(!is_next_live(&archived));

        let active = json!({
            "contents": {
                "twoColumnWatchNextResults": {
                    "results": {
                        "results": {
                            "contents": [{
                                "videoPrimaryInfoRenderer": {
                                    "viewCount": {
                                        "videoViewCountRenderer": { "isLive": true }
                                    }
                                }
                            }]
                        }
                    }
                }
            }
        });
        assert!(is_next_live(&active));
    }

    #[test]
    fn parses_hls_master_playlist_variants_and_audio() {
        let m3u8 = "\
#EXTM3U
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"234\",NAME=\"English\",DEFAULT=YES,URI=\"audio/234.m3u8\"
#EXT-X-STREAM-INF:BANDWIDTH=1200000,RESOLUTION=854x480,FRAME-RATE=30.000,CODECS=\"avc1.4d401f\",AUDIO=\"234\"
480p.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=4500000,RESOLUTION=1920x1080,FRAME-RATE=60.000,CODECS=\"avc1.64002a\",AUDIO=\"234\"
1080p60.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=2500000,RESOLUTION=1280x720,FRAME-RATE=30.000,CODECS=\"avc1.4d401f\",AUDIO=\"234\"
720p.m3u8
";
        let (fmts, audio) = parse_hls_master_variants(
            m3u8,
            "https://manifest.googlevideo.com/api/manifest/hls_variant/master.m3u8",
        );
        assert_eq!(audio.len(), 1);
        assert_eq!(
            audio[0].url,
            "https://manifest.googlevideo.com/api/manifest/hls_variant/audio/234.m3u8"
        );
        assert_eq!(fmts.len(), 3);
        assert_eq!((fmts[0].height, fmts[0].fps, fmts[0].has_audio), (1080, 60, false));
        assert_eq!(
            fmts[0].url,
            "https://manifest.googlevideo.com/api/manifest/hls_variant/1080p60.m3u8"
        );
        assert_eq!((fmts[1].height, fmts[2].height), (720, 480));
    }

    #[test]
    fn classifies_login_required_and_playable_urls() {
        assert!(is_login_or_age_error(&anyhow::anyhow!(
            "LOGIN_REQUIRED: Sign in to confirm your age"
        )));
        assert!(!is_login_or_age_error(&anyhow::anyhow!(
            "VIDEO_NOT_FOUND: Video unavailable"
        )));
        let no_url = json!({
            "streamingData": {
                "adaptiveFormats": [{ "itag": 137, "signatureCipher": "s=abc" }]
            }
        });
        assert!(!has_playable_url(&no_url));
        let with_url = json!({
            "streamingData": {
                "hlsManifestUrl": "https://manifest.googlevideo.com/live.m3u8"
            }
        });
        assert!(has_playable_url(&with_url));
        assert!(!is_preferred_player_response(&with_url));
        let live_hls = json!({
            "videoDetails": { "isLive": true },
            "streamingData": {
                "hlsManifestUrl": "https://manifest.googlevideo.com/live.m3u8"
            }
        });
        assert!(is_preferred_player_response(&live_hls));

        let post_live_noclen = json!({
            "videoDetails": { "isLive": false, "lengthSeconds": "11456" },
            "streamingData": {
                "adaptiveFormats": [{
                    "itag": 299,
                    "mimeType": "video/mp4; codecs=\"avc1.64002a\"",
                    "url": "https://rr4.googlevideo.com/videoplayback?source=yt_live_broadcast&live=1&noclen=1"
                }],
                "hlsManifestUrl": "https://manifest.googlevideo.com/vod.m3u8"
            }
        });
        assert!(!has_adaptive_video_url(&post_live_noclen));
        assert!(has_playable_url(&post_live_noclen));
        assert!(!is_preferred_player_response(&post_live_noclen));
    }

    #[test]
    fn selects_hd_or_hls_player_over_360p_only_response() {
        let vis_360_only = json!({
            "streamingData": {
                "formats": [{
                    "itag": 18,
                    "height": 360,
                    "mimeType": "video/mp4; codecs=\"avc1.42001E, mp4a.40.2\"",
                    "url": "https://example.com/360.mp4"
                }]
            }
        });
        let avr_1080 = json!({
            "streamingData": {
                "adaptiveFormats": [{
                    "itag": 137,
                    "height": 1080,
                    "mimeType": "video/mp4; codecs=\"avc1.640028\"",
                    "url": "https://example.com/1080.mp4"
                }]
            }
        });
        let (_, client) = select_best_player_response([
            (PlayerClient::VisionOs, Ok(vis_360_only.clone())),
            (PlayerClient::AndroidVr, Ok(avr_1080.clone())),
        ])
        .unwrap();
        assert_eq!(client, PlayerClient::AndroidVr);

        let vis_hls_with_360 = json!({
            "streamingData": {
                "formats": [{
                    "itag": 18,
                    "height": 360,
                    "mimeType": "video/mp4; codecs=\"avc1.42001E, mp4a.40.2\"",
                    "url": "https://example.com/360.mp4"
                }],
                "hlsManifestUrl": "https://manifest.googlevideo.com/master.m3u8"
            }
        });
        let (_, client_hls) = select_best_player_response([
            (PlayerClient::VisionOs, Ok(vis_hls_with_360.clone())),
            (PlayerClient::AndroidVr, Ok(vis_360_only)),
        ])
        .unwrap();
        assert_eq!(client_hls, PlayerClient::VisionOs);

        let (_, client_hd_over_hls) = select_best_player_response([
            (PlayerClient::VisionOs, Ok(vis_hls_with_360)),
            (PlayerClient::AndroidVr, Ok(avr_1080)),
        ])
        .unwrap();
        assert_eq!(client_hd_over_hls, PlayerClient::AndroidVr);
    }

    #[test]
    fn parses_playlist_video_set_video_id() {
        let pvr = json!({
            "videoId": "dQw4w9WgXcQ",
            "title": { "simpleText": "Track 1" },
            "setVideoId": "SET_VID_ABC",
            "lengthText": { "simpleText": "3:32" }
        });
        let item = parse_playlist_video_renderer(&pvr).unwrap();
        assert_eq!(item.playlist_set_video_id.as_deref(), Some("SET_VID_ABC"));
    }

    #[test]
    fn parses_live_chat_replay_superchat_membership_and_emotes() {
        let resp = json!({
            "continuationContents": {
                "liveChatContinuation": {
                    "continuations": [{
                        "liveChatReplayContinuationData": { "continuation": "NEXT_REPLAY_TOK" }
                    }],
                    "actions": [
                        {
                            "replayChatItemAction": {
                                "videoOffsetTimeMsec": "42500",
                                "actions": [{
                                    "addChatItemAction": {
                                        "item": {
                                            "liveChatPaidMessageRenderer": {
                                                "id": "sc1",
                                                "authorName": { "simpleText": "Supporter" },
                                                "purchaseAmountText": { "simpleText": "$5.00" },
                                                "bodyBackgroundColor": 4280191205u64,
                                                "message": {
                                                    "runs": [
                                                        { "text": "Great stream " },
                                                        {
                                                            "emoji": {
                                                                "emojiId": "UC/EM1",
                                                                "isCustomEmoji": true,
                                                                "shortcuts": [":hype:"],
                                                                "image": { "thumbnails": [{ "url": "https://yt.gg/em1.png" }] }
                                                            }
                                                        }
                                                    ]
                                                }
                                            }
                                        }
                                    }
                                }]
                            }
                        },
                        {
                            "addChatItemAction": {
                                "item": {
                                    "liveChatMembershipItemRenderer": {
                                        "id": "mem1",
                                        "authorName": { "simpleText": "NewMem" },
                                        "headerSubtext": { "simpleText": "Member for 2 months" }
                                    }
                                }
                            }
                        }
                    ]
                }
            }
        });
        let page = parse_live_chat_response(&resp);
        assert!(page.is_replay);
        assert_eq!(page.next_token.as_deref(), Some("NEXT_REPLAY_TOK"));
        assert_eq!(page.messages.len(), 2);
        assert_eq!(page.messages[0].offset_ms, Some(42500));
        assert!(matches!(
            page.messages[0].kind,
            LiveChatKind::SuperChat { ref amount, .. } if amount == "$5.00"
        ));
        assert!(matches!(
            page.messages[1].kind,
            LiveChatKind::Membership { ref header } if header == "Member for 2 months"
        ));
        assert_eq!(page.emotes.len(), 1);
        let segs = build_live_chat_segments("hi :hype: bye", &page.emotes);
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[1]["emojiId"], "UC/EM1");
    }

    #[test]
    fn parses_comment_pinned_heart_and_like_params() {
        let mut entity_map = std::collections::HashMap::new();
        entity_map.insert(
            "K1".to_owned(),
            json!({
                "properties": { "commentId": "C1", "publishedTime": "1d ago", "content": { "content": "Hello!" } },
                "author": { "displayName": "Alice" },
                "toolbar": {
                    "likeCountNotliked": "42",
                    "likeState": "TOOLBAR_LIKE_STATE_INDIFFERENT",
                    "heartState": "TOOLBAR_HEART_STATE_HEARTED"
                }
            }),
        );
        let mut surface_map = std::collections::HashMap::new();
        surface_map.insert(
            "S1".to_owned(),
            json!({
                "likeCommand": { "innertubeCommand": { "performCommentActionEndpoint": { "action": "ACT_LIKE" } } },
                "unlikeCommand": { "innertubeCommand": { "performCommentActionEndpoint": { "action": "ACT_UNLIKE" } } }
            }),
        );
        let entry = json!({
            "commentThreadRenderer": {
                "commentViewModel": {
                    "commentViewModel": {
                        "commentKey": "K1",
                        "commentSurfaceKey": "S1",
                        "pinnedText": "Pinned by Creator"
                    }
                }
            }
        });
        let item = parse_comment_entry(&entry, &entity_map, &surface_map).unwrap();
        assert!(item.is_pinned);
        assert!(item.has_creator_heart);
        assert!(!item.is_liked);
        assert_eq!(item.like_action_params.as_deref(), Some("ACT_LIKE"));
        assert_eq!(item.unlike_action_params.as_deref(), Some("ACT_UNLIKE"));
    }

    #[test]
    fn parses_notifications_menu_and_channel_bell_levels() {
        let menu = json!({
            "actions": [
                { "updateNotificationsUnseenCountAction": { "unseenCount": 3 } },
                {
                    "openPopupAction": {
                        "popup": {
                            "multiPageMenuRenderer": {
                                "sections": [{
                                    "multiPageMenuNotificationSectionRenderer": {
                                        "notificationSectionHeaderRenderer": {
                                            "title": { "simpleText": "Important" }
                                        },
                                        "items": [{
                                            "notificationRenderer": {
                                                "notificationId": "N1",
                                                "shortMessage": { "simpleText": "Rust Channel uploaded: Async Deep Dive" },
                                                "sentTimeText": { "simpleText": "1 hour ago" },
                                                "read": false,
                                                "thumbnail": { "thumbnails": [{ "url": "//yt3.ggpht.com/av.jpg" }] },
                                                "videoThumbnail": { "thumbnails": [{ "url": "https://i.ytimg.com/vi/abc/hqdefault.jpg" }] },
                                                "navigationEndpoint": { "watchEndpoint": { "videoId": "abc123" } },
                                                "recordNotificationInteractionsEndpoint": {
                                                    "serializedInteractionsRequest": "SEEN_TOK"
                                                }
                                            }
                                        },
                                        {
                                            "notificationRenderer": {
                                                "notificationId": "N2",
                                                "shortMessage": { "simpleText": "Creator uploaded Short: Quick Tip" },
                                                "sentTimeText": { "simpleText": "10 minutes ago" },
                                                "read": false,
                                                "navigationEndpoint": { "reelWatchEndpoint": { "videoId": "shrt999" } }
                                            }
                                        }]
                                    }
                                }]
                            }
                        }
                    }
                }
            ]
        });
        let (items, unseen, seen_tok) = parse_notifications_menu(&menu);
        assert_eq!(unseen, 3);
        assert_eq!(seen_tok.as_deref(), Some("SEEN_TOK"));
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].video_id.as_deref(), Some("abc123"));
        assert_eq!(items[0].section.as_deref(), Some("Important"));
        assert!(!items[0].read);
        assert_eq!(items[1].video_id.as_deref(), Some("shrt999"));
        assert_eq!(
            items[0].channel_avatar_url.as_deref(),
            Some("https://yt3.ggpht.com/av.jpg")
        );

        let sub_btn = json!({
            "subscribeButtonRenderer": {
                "subscribed": true,
                "notificationPreferenceButton": {
                    "subscriptionNotificationToggleButtonRenderer": {
                        "currentStateId": 2,
                        "states": [
                            { "stateId": 2, "state": { "buttonRenderer": { "icon": { "iconType": "NOTIFICATIONS_ACTIVE" } } } },
                            { "stateId": 3, "state": { "buttonRenderer": { "icon": { "iconType": "NOTIFICATIONS" } } } }
                        ],
                        "command": {
                            "openPopupAction": {
                                "popup": {
                                    "menuPopupRenderer": {
                                        "items": [
                                            { "menuServiceItemRenderer": { "text": { "simpleText": "All" }, "serviceEndpoint": { "modifyChannelNotificationPreferenceEndpoint": { "params": "P_ALL" } } } },
                                            { "menuServiceItemRenderer": { "text": { "simpleText": "Personalized" }, "serviceEndpoint": { "modifyChannelNotificationPreferenceEndpoint": { "params": "P_PERS" } } } },
                                            { "menuServiceItemRenderer": { "text": { "simpleText": "None" }, "serviceEndpoint": { "modifyChannelNotificationPreferenceEndpoint": { "params": "P_NONE" } } } }
                                        ]
                                    }
                                }
                            }
                        }
                    }
                }
            }
        });
        let prefs = parse_channel_notification_params(&sub_btn);
        assert_eq!(prefs.level, NotificationLevel::All);
        assert_eq!(prefs.params_for(NotificationLevel::All), Some("P_ALL"));
        assert_eq!(
            prefs.params_for(NotificationLevel::Personalized),
            Some("P_PERS")
        );
        assert_eq!(prefs.params_for(NotificationLevel::None), Some("P_NONE"));
    }

    #[test]
    fn parses_home_filter_chip_continuation_tokens() {
        let home = json!({
            "header": {
                "feedFilterChipBarRenderer": {
                    "contents": [
                        {
                            "chipCloudChipRenderer": {
                                "text": { "simpleText": "All" },
                                "isSelected": true,
                                "navigationEndpoint": {
                                    "continuationCommand": { "token": "CONT_ALL" }
                                }
                            }
                        },
                        {
                            "chipCloudChipRenderer": {
                                "text": { "simpleText": "Gaming" },
                                "isSelected": false,
                                "navigationEndpoint": {
                                    "continuationCommand": { "token": "CONT_GAMING" }
                                }
                            }
                        },
                        {
                            "chipCloudChipRenderer": {
                                "text": { "simpleText": "Podcasts" },
                                "isSelected": false,
                                "navigationEndpoint": {
                                    "browseEndpoint": { "params": "PAR_POD" }
                                }
                            }
                        }
                    ]
                }
            }
        });
        let chips = collect_chips(&home);
        assert_eq!(chips.len(), 3);
        assert!(chips[0].selected);
        assert_eq!(chips[0].continuation.as_deref(), Some("CONT_ALL"));
        assert_eq!(chips[1].title, "Gaming");
        assert_eq!(chips[1].continuation.as_deref(), Some("CONT_GAMING"));
        assert_eq!(chips[2].params.as_deref(), Some("PAR_POD"));
    }

    #[test]
    fn parses_channel_chip_bar_view_model_sort_chips() {
        let ch = json!({
            "header": {
                "chipBarViewModel": {
                    "chips": [
                        {
                            "chipViewModel": {
                                "text": "Latest",
                                "selected": true,
                                "tapCommand": {
                                    "innertubeCommand": {
                                        "continuationCommand": { "token": "TOK_LATEST" }
                                    }
                                }
                            }
                        },
                        {
                            "chipViewModel": {
                                "text": "Popular",
                                "selected": false,
                                "tapCommand": {
                                    "innertubeCommand": {
                                        "continuationCommand": { "token": "TOK_POPULAR" }
                                    }
                                }
                            }
                        },
                        {
                            "chipViewModel": {
                                "text": "Oldest",
                                "selected": false,
                                "tapCommand": {
                                    "innertubeCommand": {
                                        "continuationCommand": { "token": "TOK_OLDEST" }
                                    }
                                }
                            }
                        }
                    ]
                }
            }
        });
        let chips = collect_chips(&ch);
        assert_eq!(chips.len(), 3);
        assert_eq!(chips[0].title, "Latest");
        assert!(chips[0].selected);
        assert_eq!(chips[1].title, "Popular");
        assert!(!chips[1].selected);
        assert_eq!(chips[1].continuation.as_deref(), Some("TOK_POPULAR"));
        assert_eq!(chips[2].title, "Oldest");
        assert_eq!(chips[2].continuation.as_deref(), Some("TOK_OLDEST"));
    }

    #[test]
    fn parses_channel_search_selected_expandable_tab_only() {
        let resp = json!({
            "metadata": {
                "channelMetadataRenderer": { "title": "Ray Restu Fauzi" }
            },
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "tabs": [
                        {
                            "tabRenderer": {
                                "title": "Home",
                                "selected": false,
                                "content": {
                                    "sectionListRenderer": {
                                        "contents": [
                                            { "videoRenderer": { "videoId": "STRAY_HOME_1", "title": { "simpleText": "Unrelated Home Trailer" } } }
                                        ]
                                    }
                                }
                            }
                        },
                        {
                            "expandableTabRenderer": {
                                "selected": true,
                                "content": {
                                    "sectionListRenderer": {
                                        "contents": [
                                            {
                                                "itemSectionRenderer": {
                                                    "contents": [
                                                        {
                                                            "videoRenderer": {
                                                                "videoId": "MATCH_VID_1",
                                                                "title": { "runs": [{ "text": "Ada indonesia LAGI" }] },
                                                                "lengthText": { "simpleText": "12:26" }
                                                            }
                                                        },
                                                        {
                                                            "continuationItemRenderer": {
                                                                "continuationEndpoint": {
                                                                    "continuationCommand": { "token": "SEARCH_CONT_1" }
                                                                }
                                                            }
                                                        }
                                                    ]
                                                }
                                            }
                                        ]
                                    }
                                }
                            }
                        }
                    ]
                }
            }
        });
        let page = parse_channel_search_response(&resp, "UC_TEST");
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].id, "MATCH_VID_1");
        assert_eq!(page.items[0].channel, "Ray Restu Fauzi");
        assert_eq!(page.continuation.as_deref(), Some("SEARCH_CONT_1"));
    }

    #[test]
    fn encodes_search_filter_params_and_parses_channels_and_playlists() {
        assert_eq!(encode_search_params(SearchFilter::default()), None);
        assert_eq!(
            encode_search_params(SearchFilter {
                kind: SearchTypeFilter::Videos,
                ..Default::default()
            })
            .as_deref(),
            Some("EgIQAQ%3D%3D")
        );
        assert_eq!(
            encode_search_params(SearchFilter {
                kind: SearchTypeFilter::Channels,
                ..Default::default()
            })
            .as_deref(),
            Some("EgIQAg%3D%3D")
        );
        assert_eq!(
            encode_search_params(SearchFilter {
                kind: SearchTypeFilter::Playlists,
                ..Default::default()
            })
            .as_deref(),
            Some("EgIQAw%3D%3D")
        );
        assert_eq!(
            encode_search_params(SearchFilter {
                kind: SearchTypeFilter::Live,
                ..Default::default()
            })
            .as_deref(),
            Some("EgJAAQ%3D%3D")
        );
        assert_eq!(
            encode_search_params(SearchFilter {
                sort: SearchSortBy::UploadDate,
                ..Default::default()
            })
            .as_deref(),
            Some("CAI%3D")
        );

        let resp = json!({
            "contents": {
                "twoColumnSearchResultsRenderer": {
                    "primaryContents": {
                        "sectionListRenderer": {
                            "contents": [
                                {
                                    "itemSectionRenderer": {
                                        "contents": [
                                            {
                                                "channelRenderer": {
                                                    "channelId": "UC_YG_1",
                                                    "title": { "simpleText": "Yan Gustian" },
                                                    "subscriberCountText": { "simpleText": "@yangustian3656" },
                                                    "videoCountText": { "simpleText": "11 subscribers" },
                                                    "descriptionSnippet": { "runs": [{ "text": "Gaming & Arknights" }] },
                                                    "thumbnail": { "thumbnails": [{ "url": "//yt3.googleusercontent.com/avatar.jpg" }] }
                                                }
                                            },
                                            {
                                                "playlistRenderer": {
                                                    "playlistId": "PL_TEST_1",
                                                    "title": { "simpleText": "Arknights Playlist" },
                                                    "videoCount": "6",
                                                    "shortBylineText": { "runs": [{ "text": "Yan Gustian", "navigationEndpoint": { "browseEndpoint": { "browseId": "UC_YG_1" } } }] },
                                                    "thumbnails": [{ "thumbnails": [{ "url": "https://i.ytimg.com/vi/abc/mqdefault.jpg" }] }]
                                                }
                                            },
                                            {
                                                "videoRenderer": {
                                                    "videoId": "VID_1",
                                                    "title": { "runs": [{ "text": "Sample Video" }] },
                                                    "lengthText": { "simpleText": "5:21" }
                                                }
                                            }
                                        ]
                                    }
                                }
                            ]
                        }
                    }
                }
            }
        });
        let page = parse_search_results(&resp);
        assert_eq!(page.channels.len(), 1);
        assert_eq!(page.channels[0].id, "UC_YG_1");
        assert_eq!(page.channels[0].title, "Yan Gustian");
        assert_eq!(page.channels[0].handle, "@yangustian3656");
        assert_eq!(page.channels[0].subscribers_text, "11 subscribers");
        assert_eq!(
            page.channels[0].avatar_url.as_deref(),
            Some("https://yt3.googleusercontent.com/avatar.jpg")
        );
        assert_eq!(page.items.len(), 2);
        assert_eq!(page.items[0].playlist_browse_id.as_deref(), Some("VLPL_TEST_1"));
        assert_eq!(page.items[1].id, "VID_1");
    }

    #[test]
    fn parses_engagement_toolbar_reply_params_and_shorts_items() {
        let mut entity_map = std::collections::HashMap::new();
        entity_map.insert(
            "K2".to_owned(),
            json!({
                "properties": { "commentId": "C2", "publishedTime": "2h ago", "content": { "content": "Nice vid!" } },
                "author": { "displayName": "Bob" },
                "toolbar": { "likeCountNotliked": "5", "likeState": "TOOLBAR_LIKE_STATE_INDIFFERENT" }
            }),
        );
        let mut surface_map = std::collections::HashMap::new();
        surface_map.insert(
            "TB2".to_owned(),
            json!({
                "replyCommand": {
                    "innertubeCommand": {
                        "createCommentReplyDialogEndpoint": {
                            "dialog": {
                                "commentReplyDialogRenderer": {
                                    "replyButton": {
                                        "buttonRenderer": {
                                            "serviceEndpoint": {
                                                "createCommentReplyEndpoint": {
                                                    "createReplyParams": "REP_TOK_2"
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }),
        );
        let entry = json!({
            "commentThreadRenderer": {
                "commentViewModel": {
                    "commentViewModel": {
                        "commentKey": "K2",
                        "toolbarSurfaceKey": "TB2"
                    }
                }
            }
        });
        let item = parse_comment_entry(&entry, &entity_map, &surface_map).unwrap();
        assert_eq!(item.reply_params.as_deref(), Some("REP_TOK_2"));

        let shelf = json!({
            "items": [
                {
                    "shortsLockupViewModel": {
                        "entityId": "shorts-shelf-item-abc12345678",
                        "overlayMetadata": {
                            "primaryText": { "content": "Quick Tip" },
                            "secondaryText": { "content": "12K views" }
                        }
                    }
                },
                {
                    "reelItemRenderer": {
                        "videoId": "def12345678",
                        "headline": { "simpleText": "Funny Clip" },
                        "viewCountText": { "simpleText": "9K views" }
                    }
                }
            ]
        });
        let mut videos = Vec::new();
        let mut seen = HashSet::new();
        collect_videos(&shelf, &mut videos, &mut seen);
        assert_eq!(videos.len(), 2);
        assert_eq!((videos[0].id.as_str(), videos[0].duration_text.as_str()), ("abc12345678", "Short"));
        assert_eq!((videos[1].id.as_str(), videos[1].duration_text.as_str()), ("def12345678", "Short"));
    }

    #[test]
    fn parses_badges_new_shorts_ads_and_notification_sections() {
        let root = json!({
            "items": [
                {
                    "adSlotRenderer": {
                        "videoRenderer": {
                            "videoId": "ad000000001",
                            "title": { "simpleText": "Sponsored Ad" }
                        }
                    }
                },
                {
                    "videoRenderer": {
                        "videoId": "mem12345678",
                        "title": { "simpleText": "Members Special Stream" },
                        "badges": [
                            { "metadataBadgeRenderer": { "style": "BADGE_STYLE_TYPE_MEMBERS_ONLY", "label": "Members only" } }
                        ]
                    }
                },
                {
                    "shortsLockupViewModel": {
                        "entityId": "shorts-shelf-item-new12345678",
                        "thumbnailViewModel": {
                            "thumbnailViewModel": {
                                "image": {
                                    "sources": [
                                        { "url": "https://i.ytimg.com/vi/new12345678/small.jpg", "width": 120, "height": 213 },
                                        { "url": "https://i.ytimg.com/vi/new12345678/oar2.jpg", "width": 720, "height": 1280 }
                                    ]
                                }
                            }
                        },
                        "overlayMetadata": {
                            "primaryText": { "content": "Fresh Short" },
                            "secondaryText": { "content": "3 hours ago · 4K views" }
                        }
                    }
                },
                {
                    "lockupViewModel": {
                        "contentId": "shl12345678",
                        "rendererContext": {
                            "commandContext": {
                                "onTap": {
                                    "innertubeCommand": {
                                        "commandMetadata": {
                                            "webCommandMetadata": { "url": "/shorts/shl12345678" }
                                        }
                                    }
                                }
                            }
                        },
                        "metadata": {
                            "lockupMetadataViewModel": {
                                "title": { "content": "Lockup Short" },
                                "metadata": {
                                    "contentMetadataViewModel": {
                                        "metadataRows": [
                                            { "metadataParts": [{ "text": { "content": "My Channel" } }] },
                                            { "metadataParts": [{ "text": { "content": "Khusus anggota" } }, { "text": { "content": "2 jam yang lalu" } }] }
                                        ]
                                    }
                                }
                            }
                        }
                    }
                }
            ]
        });
        let mut items = Vec::new();
        let mut seen = HashSet::new();
        collect_videos(&root, &mut items, &mut seen);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].id, "mem12345678");
        assert!(items[0].is_members_only);
        assert_eq!(items[1].id, "new12345678");
        assert_eq!(items[1].thumbnail_url, "https://i.ytimg.com/vi/new12345678/oar2.jpg");
        assert!(items[1].is_new);
        assert!(items[1].is_short());
        assert_eq!(items[2].id, "shl12345678");
        assert!(items[2].is_short());
        assert!(items[2].is_members_only);
        assert!(items[2].is_new);

        let notif_payload = json!({
            "actions": [{
                "openPopupAction": {
                    "popup": {
                        "multiPageMenuRenderer": {
                            "sections": [
                                {
                                    "multiPageMenuNotificationSectionRenderer": {
                                        "header": {
                                            "notificationSectionHeaderRenderer": {
                                                "headerText": { "runs": [{ "text": "Penting" }] }
                                            }
                                        },
                                        "items": [{
                                            "notificationRenderer": {
                                                "notificationId": "N1",
                                                "shortMessage": { "simpleText": "RiverV mengupload: Stars" },
                                                "sentTimeText": { "simpleText": "3 jam yang lalu" },
                                                "read": false,
                                                "contextualMenu": {
                                                    "menuRenderer": {
                                                        "items": [{
                                                            "menuServiceItemRenderer": {
                                                                "serviceEndpoint": {
                                                                    "recordNotificationInteractionsEndpoint": {
                                                                        "serializedInteractionsRequest": "HIDE_NOTIF_TOKEN"
                                                                    }
                                                                }
                                                            }
                                                        }]
                                                    }
                                                },
                                                "navigationEndpoint": {
                                                    "commandMetadata": {
                                                        "webCommandMetadata": { "url": "/watch?v=vid12345678" }
                                                    }
                                                }
                                            }
                                        }]
                                    }
                                },
                                {
                                    "multiPageMenuNotificationSectionRenderer": {
                                        "notificationSectionHeaderRenderer": {
                                            "title": { "runs": [{ "text": "Notifikasi lainnya" }] }
                                        },
                                        "items": [{
                                            "notificationViewModel": {
                                                "notificationId": "N2",
                                                "metadata": {
                                                    "contentViewModel": {
                                                        "text": { "runs": [{ "text": "Channel B live sekarang" }] }
                                                    }
                                                },
                                                "sentTime": { "content": "12 menit yang lalu" },
                                                "readState": "NOTIFICATION_READ_STATE_UNREAD",
                                                "onTap": {
                                                    "innertubeCommand": {
                                                        "commandMetadata": {
                                                            "webCommandMetadata": { "url": "/shorts/sht12345678" }
                                                        }
                                                    }
                                                }
                                            }
                                        }]
                                    }
                                }
                            ]
                        }
                    }
                }
            }]
        });
        let (notifs, unseen, seen_params) = parse_notifications_menu(&notif_payload);
        assert_eq!(seen_params, None);
        assert_eq!(unseen, 2);
        assert_eq!(notifs.len(), 2);
        assert_eq!(notifs[0].section.as_deref(), Some("Penting"));
        assert_eq!(notifs[0].video_id.as_deref(), Some("vid12345678"));
        assert!(!notifs[0].read);
        assert_eq!(notifs[1].section.as_deref(), Some("Notifikasi lainnya"));
        assert_eq!(notifs[1].message, "Channel B live sekarang");
        assert_eq!(notifs[1].video_id.as_deref(), Some("sht12345678"));
        assert!(!notifs[1].read);

        let cont_payload = json!({
            "actions": [{
                "openPopupAction": {
                    "popup": {
                        "multiPageMenuRenderer": {
                            "header": {
                                "reloadContinuationData": { "continuation": "RELOAD_PAGE_1_ONLY" }
                            },
                            "sections": [{
                                "multiPageMenuNotificationSectionRenderer": {
                                    "items": [
                                        {
                                            "continuationItemRenderer": {
                                                "continuationEndpoint": {
                                                    "continuationCommand": { "token": "MORE_NOTIFS_PAGE_2" }
                                                }
                                            }
                                        }
                                    ]
                                }
                            }]
                        }
                    }
                }
            }]
        });
        assert_eq!(
            find_notification_continuations(&cont_payload),
            vec!["MORE_NOTIFS_PAGE_2".to_owned()]
        );

        assert_eq!(publish_age_minutes("44 menit yang lalu"), Some(44));
        assert_eq!(publish_age_minutes("3 hours ago"), Some(180));
        assert_eq!(publish_age_minutes("Streamed 2 hours ago"), Some(120));
        assert_eq!(publish_age_minutes("2 hari yang lalu"), Some(2880));

        let guide = vec![SidebarChannel {
            name: "Lein Xceed".into(),
            browse_id: "UC_LEIN".into(),
            avatar_url: Some("https://yt3.ggpht.com/lein.jpg".into()),
            is_live: true,
        }];
        let sub_items = vec![
            VideoItem {
                id: "sub_new_001".into(),
                title: "Silver Palace Lore".into(),
                channel: "Lein Xceed".into(),
                channel_id: Some("UC_LEIN".into()),
                channel_avatar_url: None,
                views_text: "818 views".into(),
                published_text: "3 hours ago".into(),
                duration_text: "10:02".into(),
                thumbnail_url: "https://i.ytimg.com/vi/sub_new_001/hqdefault.jpg".into(),
                is_live: false,
                watched_percent: None,
                resume_secs: None,
                playlist_browse_id: None,
                mix_playlist_id: None,
                playlist_set_video_id: None,
                is_new: true,
                is_members_only: false,
                ..Default::default()
            },
            VideoItem {
                id: "sub_old_002".into(),
                title: "Weekly Podcast".into(),
                channel: "Tirta PengPengPeng".into(),
                channel_id: Some("UC_TIRTA".into()),
                channel_avatar_url: None,
                views_text: "12K views".into(),
                published_text: "5 days ago".into(),
                duration_text: "20:00".into(),
                thumbnail_url: "https://i.ytimg.com/vi/sub_old_002/hqdefault.jpg".into(),
                is_live: false,
                watched_percent: None,
                resume_secs: None,
                playlist_browse_id: None,
                mix_playlist_id: None,
                playlist_set_video_id: None,
                is_new: false,
                is_members_only: false,
                ..Default::default()
            },
        ];
        let home_items = vec![
            VideoItem {
                id: "home_live01".into(),
                title: "Live Gacha Stream".into(),
                channel: "Lein Xceed".into(),
                channel_id: Some("UC_LEIN".into()),
                channel_avatar_url: None,
                views_text: "1.2K watching".into(),
                published_text: "".into(),
                duration_text: "LIVE".into(),
                thumbnail_url: "https://i.ytimg.com/vi/home_live01/hqdefault.jpg".into(),
                is_live: true,
                watched_percent: None,
                resume_secs: None,
                playlist_browse_id: None,
                mix_playlist_id: None,
                playlist_set_video_id: None,
                is_new: false,
                is_members_only: false,
                ..Default::default()
            },
            VideoItem {
                id: "home_unsub1".into(),
                title: "Random Viral Video".into(),
                channel: "Not Subscribed".into(),
                channel_id: Some("UC_RANDOM".into()),
                channel_avatar_url: None,
                views_text: "500K views".into(),
                published_text: "1 hour ago".into(),
                duration_text: "5:00".into(),
                thumbnail_url: "https://i.ytimg.com/vi/home_unsub1/hqdefault.jpg".into(),
                is_live: false,
                watched_percent: None,
                resume_secs: None,
                playlist_browse_id: None,
                mix_playlist_id: None,
                playlist_set_video_id: None,
                is_new: true,
                is_members_only: false,
                ..Default::default()
            },
        ];
        let mut av_map = HashMap::new();
        av_map.insert("UC_TIRTA".to_owned(), "https://yt3.ggpht.com/tirta.jpg".to_owned());
        let (fb, fb_unseen) =
            build_subscription_notifications(&sub_items, &guide, &home_items, &av_map, 42);
        assert_eq!(fb_unseen, 2);
        assert_eq!(fb.len(), 3);
        assert_eq!(fb[0].video_id.as_deref(), Some("home_live01"));
        assert!(fb[0].message.contains("is live"));
        assert_eq!(fb[0].channel_avatar_url.as_deref(), Some("https://yt3.ggpht.com/lein.jpg"));
        assert_eq!(fb[1].video_id.as_deref(), Some("sub_new_001"));
        assert_eq!(fb[1].section.as_deref(), Some("Important"));
        assert_eq!(fb[2].video_id.as_deref(), Some("sub_old_002"));
        assert_eq!(fb[2].section.as_deref(), Some("Other notifications"));
        assert!(fb[2].read);
        assert_eq!(fb[2].channel_avatar_url.as_deref(), Some("https://yt3.ggpht.com/tirta.jpg"));
    }

    #[test]
    fn parses_history_feed_meta_and_playlist_header_meta() {
        let hist = json!({
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "secondaryContents": {
                        "browseFeedActionsRenderer": {
                            "contents": [
                                {
                                    "buttonRenderer": {
                                        "text": { "simpleText": "Clear all watch history" },
                                        "navigationEndpoint": {
                                            "confirmDialogEndpoint": {
                                                "content": {
                                                    "confirmDialogRenderer": {
                                                        "confirmButton": {
                                                            "buttonRenderer": {
                                                                "serviceEndpoint": {
                                                                    "feedbackEndpoint": { "feedbackToken": "TOK_CLEAR_ALL" }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                },
                                {
                                    "toggleButtonRenderer": {
                                        "defaultText": { "simpleText": "Pause watch history" },
                                        "toggledText": { "simpleText": "Turn on watch history" },
                                        "isToggled": true,
                                        "toggledServiceEndpoint": {
                                            "feedbackEndpoint": { "feedbackToken": "TOK_RESUME" }
                                        }
                                    }
                                }
                            ]
                        }
                    }
                }
            }
        });
        let hmeta = parse_history_feed_meta(&hist);
        assert_eq!(hmeta.clear_token.as_deref(), Some("TOK_CLEAR_ALL"));
        assert_eq!(hmeta.pause_token.as_deref(), Some("TOK_RESUME"));
        assert!(hmeta.is_paused);

        let pl = json!({
            "header": {
                "playlistHeaderRenderer": {
                    "title": { "simpleText": "Anime OST" },
                    "descriptionText": { "simpleText": "Favorites" },
                    "privacy": "UNLISTED",
                    "isEditable": true
                }
            }
        });
        let pmeta = parse_playlist_page_meta(&pl, "VLPL_TEST", true);
        assert_eq!(pmeta.title, "Anime OST");
        assert_eq!(pmeta.description, "Favorites");
        assert_eq!(pmeta.privacy, PlaylistPrivacy::Unlisted);
        assert!(pmeta.is_editable);
    }

    #[test]
    fn fallback_videos_tab_params_detects_home_fallback() {
        let tabs = vec![
            ChannelTab {
                title: "Home".into(),
                params: Some("HOME_P".into()),
                selected: true,
            },
            ChannelTab {
                title: "Videos".into(),
                params: Some("ACTUAL_VIDEOS_P".into()),
                selected: false,
            },
        ];
        assert_eq!(
            fallback_videos_tab_params(&tabs, DEFAULT_CHANNEL_VIDEOS_PARAMS).as_deref(),
            Some("ACTUAL_VIDEOS_P")
        );
        let already_videos = vec![
            ChannelTab {
                title: "Home".into(),
                params: Some("HOME_P".into()),
                selected: false,
            },
            ChannelTab {
                title: "Videos".into(),
                params: Some("ACTUAL_VIDEOS_P".into()),
                selected: true,
            },
        ];
        assert_eq!(
            fallback_videos_tab_params(&already_videos, DEFAULT_CHANNEL_VIDEOS_PARAMS),
            None
        );
    }

    #[test]
    fn parses_mix_cards_mix_queue_and_community_posts() {
        let mix_feed = json!({
            "items": [
                {
                    "compactRadioRenderer": {
                        "playlistId": "RDdQw4w9WgXcQ",
                        "title": { "simpleText": "Mix - City Pop" },
                        "longBylineText": { "simpleText": "Tatsuro Yamashita and more" },
                        "navigationEndpoint": {
                            "watchEndpoint": { "videoId": "dQw4w9WgXcQ", "playlistId": "RDdQw4w9WgXcQ" }
                        }
                    }
                },
                {
                    "lockupViewModel": {
                        "contentId": "RDMM_LOCKUP1",
                        "contentType": "LOCKUP_CONTENT_TYPE_PLAYLIST",
                        "rendererContext": {
                            "commandContext": {
                                "onTap": {
                                    "innertubeCommand": {
                                        "watchEndpoint": {
                                            "videoId": "abc12345678",
                                            "playlistId": "RDMM_LOCKUP1"
                                        }
                                    }
                                }
                            }
                        },
                        "metadata": {
                            "lockupMetadataViewModel": {
                                "title": { "content": "My Supermix" },
                                "metadata": {
                                    "contentMetadataViewModel": {
                                        "metadataRows": [
                                            { "metadataParts": [ { "text": { "content": "YouTube" } } ] }
                                        ]
                                    }
                                }
                            }
                        }
                    }
                }
            ]
        });
        let mut parsed = Vec::new();
        let mut seen = HashSet::new();
        collect_videos(&mix_feed, &mut parsed, &mut seen);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].mix_playlist_id.as_deref(), Some("RDdQw4w9WgXcQ"));
        assert_eq!(parsed[0].id, "dQw4w9WgXcQ");
        assert_eq!(parsed[0].duration_text, "Mix");
        assert_eq!(parsed[1].mix_playlist_id.as_deref(), Some("RDMM_LOCKUP1"));
        assert_eq!(parsed[1].id, "abc12345678");

        let next_mix = json!({
            "contents": {
                "twoColumnWatchNextResults": {
                    "playlist": {
                        "playlist": {
                            "title": "Mix - City Pop",
                            "contents": [
                                {
                                    "playlistPanelVideoRenderer": {
                                        "videoId": "dQw4w9WgXcQ",
                                        "title": { "simpleText": "Current Track" }
                                    }
                                },
                                {
                                    "playlistPanelVideoRenderer": {
                                        "videoId": "track2_0001",
                                        "title": { "simpleText": "Next Track" },
                                        "shortBylineText": { "simpleText": "Artist B" },
                                        "lengthText": { "simpleText": "4:12" }
                                    }
                                }
                            ],
                            "continuations": [
                                { "nextContinuationData": { "continuation": "MIX_CONT_2" } }
                            ]
                        }
                    }
                }
            }
        });
        let (mtitle, mtracks, mcont) = parse_mix_queue_response(&next_mix, Some("dQw4w9WgXcQ"));
        assert_eq!(mtitle, "Mix - City Pop");
        assert_eq!(mtracks.len(), 1);
        assert_eq!(mtracks[0].id, "track2_0001");
        assert_eq!(mtracks[0].duration_text, "4:12");
        assert_eq!(mcont.as_deref(), Some("MIX_CONT_2"));

        assert_eq!(
            extract_mix_list_id("https://www.youtube.com/watch?v=abc12345678&list=RDabc12345678"),
            Some(("RDabc12345678".to_owned(), Some("abc12345678".to_owned())))
        );

        let comm = json!({
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "tabs": [
                        {
                            "tabRenderer": {
                                "title": "Posts",
                                "selected": true,
                                "content": {
                                    "backstagePostThreadRenderer": {
                                        "post": {
                                            "backstagePostRenderer": {
                                                "postId": "UgxPost1",
                                                "publishedTimeText": { "runs": [{ "text": "2 hours ago" }] },
                                                "contentText": { "runs": [{ "text": "Which topic next?" }] },
                                                "voteCount": { "simpleText": "1.2K" },
                                                "backstageAttachment": {
                                                    "pollRenderer": {
                                                        "totalVotes": { "simpleText": "500 votes" },
                                                        "choices": [
                                                            {
                                                                "text": { "runs": [{ "text": "Rust Async" }] },
                                                                "selected": true,
                                                                "voteRatioIfSelected": 0.72,
                                                                "votePercentageIfSelected": { "simpleText": "72%" }
                                                            },
                                                            {
                                                                "text": { "runs": [{ "text": "OpenGL Shaders" }] },
                                                                "selected": false,
                                                                "voteRatioIfNotSelected": 0.28,
                                                                "votePercentageIfNotSelected": { "simpleText": "28%" }
                                                            }
                                                        ]
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    ]
                }
            }
        });
        let ctabs = parse_channel_tabs(&comm);
        assert_eq!(ctabs.len(), 1);
        assert_eq!(ctabs[0].title, "Posts");
        let posts = collect_community_posts(&comm, "Channel X", None);
        assert_eq!(posts.len(), 1);
        assert_eq!(posts[0].id, "UgxPost1");
        assert_eq!(posts[0].poll_choices.len(), 2);
        assert_eq!(posts[0].poll_choices[0].vote_ratio, Some(0.72));
        assert_eq!(posts[0].poll_total_votes, "500 votes");

        let bare_post_browse = json!({
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "selected": true,
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [
                                        {
                                            "itemSectionRenderer": {
                                                "contents": [{ "backstagePostThreadRenderer": {} }]
                                            }
                                        },
                                        {
                                            "itemSectionRenderer": {
                                                "contents": [{
                                                    "continuationItemRenderer": {
                                                        "continuationEndpoint": {
                                                            "continuationCommand": {
                                                                "token": "POST_COMMENT_CONT_1"
                                                            }
                                                        }
                                                    }
                                                }]
                                            }
                                        }
                                    ]
                                }
                            }
                        }
                    }]
                }
            }
        });
        assert_eq!(
            find_comment_continuation_in_browse(&bare_post_browse).as_deref(),
            Some("POST_COMMENT_CONT_1")
        );

        let reply_post = json!({
            "backstagePostRenderer": {
                "postId": "UgxPost2",
                "publishedTimeText": {
                    "runs": [{
                        "text": "1 day ago",
                        "navigationEndpoint": {
                            "browseEndpoint": {
                                "browseId": "FEpost_detail",
                                "params": "EggPost2Param"
                            }
                        }
                    }]
                },
                "actionButtons": {
                    "commentActionButtonsRenderer": {
                        "replyButton": {
                            "buttonRenderer": {
                                "text": { "simpleText": "3" },
                                "navigationEndpoint": {
                                    "continuationCommand": { "token": "DIRECT_POST_TOK" }
                                }
                            }
                        }
                    }
                }
            }
        });
        let parsed_posts = collect_community_posts(&reply_post, "Channel Y", None);
        assert_eq!(parsed_posts.len(), 1);
        assert_eq!(parsed_posts[0].comments_token.as_deref(), Some("DIRECT_POST_TOK"));
        assert_eq!(parsed_posts[0].comments_browse_id.as_deref(), Some("FEpost_detail"));
        assert_eq!(parsed_posts[0].comments_browse_params.as_deref(), Some("EggPost2Param"));
    }

    #[test]
    fn parses_transcript_vtt_and_exports_srt_txt() {
        let vtt = "WEBVTT\nKind: captions\n\n00:00:01.200 --> 00:00:03.500\n<c>Hello</c> world\n\n00:01:05.000 --> 00:01:08.250\nSecond line &amp; more\n";
        let cues = parse_vtt_cues(vtt);
        assert_eq!(cues.len(), 2);
        assert!((cues[0].start_secs - 1.2).abs() < 0.01);
        assert_eq!(cues[0].text, "Hello world");
        assert_eq!(cues[1].text, "Second line & more");

        let txt = format_transcript_txt(&cues);
        assert!(txt.contains("[00:01] Hello world"));
        assert!(txt.contains("[01:05] Second line & more"));

        let srt = format_transcript_srt(&cues);
        assert!(srt.contains("1\n00:00:01,200 --> 00:00:03,500\nHello world\n"));
        assert!(srt.contains("2\n00:01:05,000 --> 00:01:08,250\nSecond line & more\n"));

        let json_resp = json!({
            "actions": [{
                "updateEngagementPanelAction": {
                    "content": {
                        "transcriptRenderer": {
                            "content": {
                                "transcriptSearchPanelRenderer": {
                                    "body": {
                                        "transcriptSegmentListRenderer": {
                                            "initialSegments": [{
                                                "transcriptSegmentRenderer": {
                                                    "startMs": "4500",
                                                    "endMs": "7200",
                                                    "snippet": { "runs": [{ "text": "Transcript cue" }] }
                                                }
                                            }]
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }]
        });
        let jcues = parse_get_transcript_json(&json_resp);
        assert_eq!(jcues.len(), 1);
        assert!((jcues[0].start_secs - 4.5).abs() < 0.01);
        assert_eq!(jcues[0].text, "Transcript cue");

        let turl = translated_vtt_url("https://www.youtube.com/api/timedtext?v=abc&lang=en&fmt=vtt", "id");
        assert!(turl.contains("tlang=id"));
        let turl2 = translated_vtt_url(&turl, "ja");
        assert!(turl2.contains("tlang=ja"));
        assert!(!turl2.contains("tlang=id"));
    }

    #[test]
    fn parses_most_replayed_heatmap_variants() {
        let modern = json!({
            "frameworkUpdates": {
                "entityBatchUpdate": {
                    "mutations": [{
                        "payload": {
                            "macroMarkersListEntity": {
                                "markersList": {
                                    "markerType": "MARKER_TYPE_HEATMAP",
                                    "markers": [
                                        { "startMillis": "0", "durationMillis": "5000", "intensityScoreNormalized": 0.15 },
                                        { "startMillis": "5000", "durationMillis": "5000", "intensityScoreNormalized": 0.92 },
                                        { "startMillis": "10000", "durationMillis": "5000", "intensityScoreNormalized": 0.40 }
                                    ]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let hm = parse_heatmap(&modern);
        assert_eq!(hm.len(), 3);
        assert!((hm[1].0 - 5.0).abs() < 0.01);
        assert!((hm[1].2 - 0.92).abs() < 0.01);

        let classic = json!({
            "playerOverlays": {
                "playerOverlayRenderer": {
                    "decoratedPlayerBarRenderer": {
                        "decoratedPlayerBarRenderer": {
                            "playerBar": {
                                "multiMarkersPlayerBarRenderer": {
                                    "markersMap": [{
                                        "key": "HEATSEEKER",
                                        "value": {
                                            "heatmap": {
                                                "heatmapRenderer": {
                                                    "heatMarkers": [
                                                        { "heatMarkerRenderer": { "timeRangeStartMillis": 0, "markerDurationMillis": 4000, "heatMarkerIntensityScoreNormalized": 0.2 } },
                                                        { "heatMarkerRenderer": { "timeRangeStartMillis": 4000, "markerDurationMillis": 4000, "heatMarkerIntensityScoreNormalized": 1.0 } }
                                                    ]
                                                }
                                            }
                                        }
                                    }]
                                }
                            }
                        }
                    }
                }
            }
        });
        let hm2 = parse_heatmap(&classic);
        assert_eq!(hm2.len(), 2);
        assert!((hm2[1].0 - 4.0).abs() < 0.01);
        assert!((hm2[1].2 - 1.0).abs() < 0.01);
    }

    #[test]
    fn parses_live_chat_catalog_emojis_member_badges_and_view_selector() {
        let v = json!({
            "continuationContents": {
                "liveChatContinuation": {
                    "continuations": [{
                        "invalidationContinuationData": {
                            "continuation": "next_tok_1",
                            "timeoutMs": 1200
                        }
                    }],
                    "header": {
                        "liveChatHeaderRenderer": {
                            "viewSelector": {
                                "sortFilterSubMenuRenderer": {
                                    "subMenuItems": [
                                        {
                                            "title": "Top chat",
                                            "subtitle": "Some messages may not be visible",
                                            "selected": true,
                                            "continuation": { "reloadContinuationData": { "continuation": "top_cont" } }
                                        },
                                        {
                                            "title": "Live chat",
                                            "subtitle": "All messages are visible",
                                            "selected": false,
                                            "continuation": { "reloadContinuationData": { "continuation": "live_cont" } }
                                        }
                                    ]
                                }
                            }
                        }
                    },
                    "actionPanel": {
                        "liveChatMessageInputRenderer": {
                            "authorBadges": [{
                                "liveChatAuthorBadgeRenderer": {
                                    "customThumbnail": { "thumbnails": [{ "url": "https://yt3.ggpht.com/member-badge.png" }] },
                                    "tooltip": "Member (6 months)"
                                }
                            }],
                            "pickers": [{
                                "emojiPickerRenderer": {
                                    "categories": [{
                                        "emojiPickerCategoryRenderer": {
                                            "categoryId": "UC123456",
                                            "title": { "simpleText": "Channel emojis" },
                                            "emojiIds": ["UC123456/emote1"],
                                            "isLocked": false
                                        }
                                    }]
                                }
                            }]
                        }
                    },
                    "emojis": [
                        {
                            "emojiId": "UC123456/emote1",
                            "shortcuts": [":purinWave:"],
                            "isCustomEmoji": true,
                            "image": { "thumbnails": [{ "url": "https://yt3.ggpht.com/e1.png" }] }
                        },
                        {
                            "emojiId": "yt-global-smile",
                            "shortcuts": [":face-blue-smiling:"],
                            "isCustomEmoji": true,
                            "image": { "thumbnails": [{ "url": "https://yt3.ggpht.com/yt1.png" }] }
                        },
                        {
                            "emojiId": "😂",
                            "shortcuts": [":joy:"],
                            "isCustomEmoji": false,
                            "image": { "thumbnails": [{ "url": "https://yt3.ggpht.com/joy.png" }] }
                        }
                    ],
                    "actions": [
                        {
                            "addChatItemAction": {
                                "item": {
                                    "liveChatTextMessageRenderer": {
                                        "id": "m1",
                                        "authorName": { "simpleText": "@PakDadang12" },
                                        "message": { "runs": [{ "text": "halo!" }] },
                                        "authorBadges": [{
                                            "liveChatAuthorBadgeRenderer": {
                                                "customThumbnail": { "thumbnails": [{ "url": "https://yt3.ggpht.com/badge6m.png" }] },
                                                "tooltip": "Member (6 months)"
                                            }
                                        }]
                                    }
                                }
                            }
                        },
                        {
                            "addChatItemAction": {
                                "item": {
                                    "liveChatSponsorshipsGiftPurchaseAnnouncementRenderer": {
                                        "id": "g1",
                                        "header": {
                                            "liveChatSponsorshipsHeaderRenderer": {
                                                "authorName": { "simpleText": "@Gifter" },
                                                "primaryText": { "runs": [{ "text": "Sent 5 Purin Kokoa gift memberships" }] }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    ]
                }
            }
        });

        let page = parse_live_chat_response(&v);
        assert_eq!(page.poll_interval_ms, 1200);
        assert_eq!(page.view_options.len(), 2);
        assert_eq!(page.view_options[0].title, "Top chat");
        assert_eq!(page.view_options[1].continuation, "live_cont");
        assert_eq!(page.viewer_is_member, Some(true));
        assert_eq!(
            page.viewer_badge_url.as_deref(),
            Some("https://yt3.ggpht.com/member-badge.png")
        );
        assert_eq!(page.emotes.len(), 3);
        assert_eq!(page.emotes[0].category, LiveChatEmoteCategory::Channel);
        assert_eq!(page.emotes[1].category, LiveChatEmoteCategory::YouTube);
        assert_eq!(page.emotes[2].category, LiveChatEmoteCategory::Standard);

        assert_eq!(page.messages.len(), 2);
        assert!(page.messages[0].is_member);
        assert_eq!(
            page.messages[0].badge_url.as_deref(),
            Some("https://yt3.ggpht.com/badge6m.png")
        );
        assert_eq!(
            page.messages[0].badge_tooltip.as_deref(),
            Some("Member (6 months)")
        );
        assert!(matches!(
            page.messages[1].kind,
            LiveChatKind::Membership { .. }
        ));

        let segs = build_live_chat_segments("hi :purinWave: :joy:", &page.emotes);
        assert_eq!(segs.len(), 4);
        assert_eq!(segs[1]["emojiId"], "UC123456/emote1");
        assert_eq!(segs[3]["text"], "😂");
    }

    #[test]
    fn separates_yt_global_pack_from_channel_emotes_and_parses_comment_emojis() {
        let v = json!({
            "continuationContents": {
                "liveChatContinuation": {
                    "actionPanel": {
                        "liveChatMessageInputRenderer": {
                            "pickers": [{
                                "emojiPickerRenderer": {
                                    "categories": [
                                        {
                                            "emojiPickerCategoryRenderer": {
                                                "categoryId": "UC999888",
                                                "categoryType": "CATEGORY_TYPE_CUSTOM",
                                                "title": { "simpleText": "Channel Members" },
                                                "emojiIds": ["UC999888/ch1"],
                                                "isLocked": false
                                            }
                                        },
                                        {
                                            "emojiPickerCategoryRenderer": {
                                                "categoryId": "UCkszU2WH9gy1mb0dV-11UJg",
                                                "categoryType": "CATEGORY_TYPE_GLOBAL",
                                                "title": { "simpleText": "YouTube" },
                                                "emojiIds": ["UCkszU2WH9gy1mb0dV-11UJg/YtGlobal1"]
                                            }
                                        }
                                    ]
                                }
                            }]
                        }
                    },
                    "emojis": [
                        {
                            "emojiId": "UC999888/ch1",
                            "shortcuts": [":chWave:"],
                            "searchTerms": ["wave", "hello"],
                            "isCustomEmoji": true,
                            "image": { "thumbnails": [{ "url": "https://yt3.ggpht.com/ch1.png" }] }
                        },
                        {
                            "emojiId": "UCkszU2WH9gy1mb0dV-11UJg/YtGlobal1",
                            "shortcuts": [":face-blue-smiling:"],
                            "searchTerms": ["face-blue-smiling", "happy"],
                            "isCustomEmoji": true,
                            "image": { "thumbnails": [{ "url": "https://yt3.ggpht.com/ytg1.png" }] }
                        }
                    ],
                    "actions": []
                }
            }
        });
        let page = parse_live_chat_response(&v);
        assert_eq!(page.emotes.len(), 2);
        assert_eq!(page.emotes[0].category, LiveChatEmoteCategory::Channel);
        assert_eq!(page.emotes[1].category, LiveChatEmoteCategory::YouTube);
        assert!(page.emotes[1].search_terms.iter().any(|t| t == "happy"));

        let comments_v = json!({
            "onResponseReceivedEndpoints": [{
                "reloadContinuationItemsCommand": {
                    "continuationItems": [{
                        "commentsHeaderRenderer": {
                            "customEmojis": [
                                {
                                    "emojiId": "UCkszU2WH9gy1mb0dV-11UJg/YtComment1",
                                    "shortcuts": [":hand-pink-waving:"],
                                    "isCustomEmoji": true,
                                    "image": { "thumbnails": [{ "url": "https://yt3.ggpht.com/c1.png" }] }
                                },
                                {
                                    "emojiId": "UC999888/ch1",
                                    "shortcuts": [":chWave:"],
                                    "isCustomEmoji": true,
                                    "image": { "thumbnails": [{ "url": "https://yt3.ggpht.com/ch1.png" }] }
                                }
                            ]
                        }
                    }]
                }
            }]
        });
        let cpage = parse_comments_page(&comments_v);
        assert_eq!(cpage.custom_emojis.len(), 2);
        assert_eq!(cpage.custom_emojis[0].category, LiveChatEmoteCategory::YouTube);
        assert_eq!(cpage.custom_emojis[1].category, LiveChatEmoteCategory::Channel);
    }

    #[test]
    fn parses_live_chat_poll_show_update_and_close_actions() {
        let show_v = json!({
            "continuationContents": {
                "liveChatContinuation": {
                    "actions": [{
                        "showLiveChatActionPanelAction": {
                            "panelToShow": {
                                "liveChatActionPanelRenderer": {
                                    "id": "poll_panel_1",
                                    "contents": {
                                        "pollRenderer": {
                                            "liveChatPollId": "POLL_42",
                                            "header": {
                                                "pollHeaderRenderer": {
                                                    "pollQuestion": { "runs": [{ "text": "udah level berapa pohon kalian?" }] },
                                                    "metadataText": { "runs": [{ "text": "@pokopow · 5 jam lalu · 462 suara" }] },
                                                    "thumbnail": { "thumbnails": [{ "url": "https://yt3.ggpht.com/av.png" }] }
                                                }
                                            },
                                            "choices": [
                                                {
                                                    "text": { "runs": [{ "text": "baru mulai" }] },
                                                    "selected": false,
                                                    "voteEndpoint": {
                                                        "commandMetadata": { "webCommandMetadata": { "apiUrl": "/youtubei/v1/live_chat/live_chat_action" } },
                                                        "liveChatActionEndpoint": { "params": "VOTE_P0" }
                                                    }
                                                },
                                                {
                                                    "text": { "runs": [{ "text": "5-12" }] },
                                                    "selected": false,
                                                    "voteEndpoint": {
                                                        "sendLiveChatVoteEndpoint": { "params": "VOTE_P1" }
                                                    }
                                                }
                                            ]
                                        }
                                    }
                                }
                            }
                        }
                    }]
                }
            }
        });
        let page = parse_live_chat_response(&show_v);
        match page.poll_action {
            Some(LiveChatPollAction::Show(p)) => {
                assert_eq!(p.poll_id, "POLL_42");
                assert_eq!(p.panel_id.as_deref(), Some("poll_panel_1"));
                assert_eq!(p.question, "udah level berapa pohon kalian?");
                assert_eq!(p.metadata_text, "@pokopow · 5 jam lalu · 462 suara");
                assert_eq!(p.choices.len(), 2);
                assert_eq!(p.choices[0].vote_endpoint.as_deref(), Some("live_chat/live_chat_action"));
                assert_eq!(
                    p.choices[0]
                        .vote_payload
                        .as_ref()
                        .and_then(|v| v["params"].as_str()),
                    Some("VOTE_P0")
                );
                assert_eq!(p.choices[1].vote_endpoint.as_deref(), Some("live_chat/live_chat_vote"));
                assert_eq!(
                    p.choices[1]
                        .vote_payload
                        .as_ref()
                        .and_then(|v| v["params"].as_str()),
                    Some("VOTE_P1")
                );
            }
            other => panic!("expected Show poll action, got {other:?}"),
        }

        let upd_v = json!({
            "continuationContents": {
                "liveChatContinuation": {
                    "actions": [{
                        "updateLiveChatPollAction": {
                            "pollToUpdate": {
                                "pollRenderer": {
                                    "liveChatPollId": "POLL_42",
                                    "header": {
                                        "pollHeaderRenderer": {
                                            "metadataText": { "simpleText": "@pokopow · 463 suara" }
                                        }
                                    },
                                    "choices": [
                                        {
                                            "text": { "simpleText": "baru mulai" },
                                            "selected": true,
                                            "voteRatio": 0.65,
                                            "votePercentage": { "simpleText": "65%" }
                                        },
                                        {
                                            "text": { "simpleText": "5-12" },
                                            "selected": false,
                                            "voteRatio": 0.35,
                                            "votePercentage": { "simpleText": "35%" }
                                        }
                                    ]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let upd_page = parse_live_chat_response(&upd_v);
        match upd_page.poll_action {
            Some(LiveChatPollAction::Update(p)) => {
                assert!(p.choices[0].selected);
                assert_eq!(p.choices[0].vote_ratio, Some(0.65));
                assert_eq!(p.choices[0].vote_percentage, "65%");
            }
            other => panic!("expected Update poll action, got {other:?}"),
        }

        let close_v = json!({
            "continuationContents": {
                "liveChatContinuation": {
                    "actions": [{
                        "closeLiveChatActionPanelAction": {
                            "targetPanelId": "poll_panel_1"
                        }
                    }]
                }
            }
        });
        let close_page = parse_live_chat_response(&close_v);
        assert!(matches!(
            close_page.poll_action,
            Some(LiveChatPollAction::Close { panel_id: Some(ref id) }) if id == "poll_panel_1"
        ));
    }

    #[test]
    fn parses_upcoming_livestream_and_reminder_params() {
        let vr = json!({
            "videoId": "dQw4w9WgXcQ",
            "title": { "runs": [{ "text": "Upcoming Premiere Stream" }] },
            "ownerText": { "runs": [{ "text": "Creator", "navigationEndpoint": { "browseEndpoint": { "browseId": "UC1234567890" } } }] },
            "shortViewCountText": { "simpleText": "10 waiting" },
            "upcomingEventData": {
                "startTime": "1800000000",
                "upcomingEventText": { "simpleText": "Premieres 9/12/26, 20:00" }
            },
            "thumbnailOverlays": [
                {
                    "thumbnailOverlayTimeStatusRenderer": {
                        "style": "UPCOMING",
                        "text": { "simpleText": "UPCOMING" }
                    }
                },
                {
                    "thumbnailOverlayToggleButtonRenderer": {
                        "isToggled": false,
                        "untoggledServiceEndpoint": {
                            "addUpcomingEventReminderEndpoint": { "params": "ADD_REM_PARAM" }
                        },
                        "toggledServiceEndpoint": {
                            "removeUpcomingEventReminderEndpoint": { "params": "REM_REM_PARAM" }
                        }
                    }
                }
            ]
        });
        let item = parse_video_renderer(&vr).expect("parse upcoming videoRenderer");
        assert!(item.is_upcoming);
        assert!(!item.is_live);
        assert_eq!(item.duration_text, "Upcoming");
        assert_eq!(item.upcoming_text, "Premieres 9/12/26, 20:00");
        assert!(!item.reminder_set);
        assert_eq!(item.reminder_add_params.as_deref(), Some("ADD_REM_PARAM"));
        assert_eq!(item.reminder_remove_params.as_deref(), Some("REM_REM_PARAM"));
    }

    #[test]
    fn replaces_date_placeholder_in_upcoming_video_and_lockup() {
        let vr = json!({
            "videoId": "abc12345678",
            "title": { "runs": [{ "text": "Anime Episode 10" }] },
            "ownerText": { "runs": [{ "text": "Muse Indonesia" }] },
            "upcomingEventData": {
                "startTime": "1800000000",
                "isReminderSet": true,
                "upcomingEventText": {
                    "runs": [
                        { "text": "Premieres " },
                        { "text": "DATE_PLACEHOLDER" }
                    ]
                }
            }
        });
        let item = parse_video_renderer(&vr).expect("parse placeholder videoRenderer");
        let expected_dt = format_upcoming_start_time(1_800_000_000).expect("formatted startTime");
        assert!(item.is_upcoming);
        assert!(item.reminder_set);
        assert!(!item.upcoming_text.contains("DATE_PLACEHOLDER"));
        assert_eq!(item.upcoming_text, format!("Premieres {expected_dt}"));
        assert_eq!(item.published_text, format!("Premieres {expected_dt}"));

        let lm = json!({
            "contentId": "xyz98765432",
            "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
            "metadata": {
                "lockupMetadataViewModel": {
                    "title": { "content": "Premiere Lockup" },
                    "metadata": {
                        "contentMetadataViewModel": {
                            "metadataRows": [
                                { "metadataParts": [{ "text": { "content": "Muse Indonesia" } }] },
                                { "metadataParts": [{ "text": { "content": "Premieres DATE_PLACEHOLDER" } }] }
                            ]
                        }
                    }
                }
            },
            "contentImage": {
                "thumbnailViewModel": {
                    "overlays": [{
                        "thumbnailOverlayTimeStatusViewModel": {
                            "text": "UPCOMING"
                        }
                    }]
                }
            },
            "rendererContext": {
                "upcomingEventData": {
                    "startTime": 1800000000
                }
            }
        });
        let lockup = parse_lockup_view_model(&lm).expect("parse placeholder lockup");
        assert!(lockup.is_upcoming);
        assert_eq!(lockup.published_text, format!("Premieres {expected_dt}"));

        assert_eq!(resolve_date_placeholder("Premieres DATE_PLACEHOLDER", None), "Premieres");
        let off = local_utc_offset_minutes();
        assert!((-720..=840).contains(&off));
    }

    #[test]
    fn normalizes_datasync_id_and_picks_auth_po_binding_id() {
        assert_eq!(
            normalize_datasync_id("1048392019||").as_deref(),
            Some("1048392019")
        );
        assert_eq!(normalize_datasync_id("||"), None);
        let cfg = WebConfig {
            visitor_data: Some("VD_FALLBACK".into()),
            datasync_id: Some("1048392019".into()),
            delegated_session_id: None,
            ..Default::default()
        };
        assert_eq!(cfg.auth_po_binding_id(), Some("1048392019"));
        let brand = WebConfig {
            delegated_session_id: Some("BRAND_PAGE_ID".into()),
            ..cfg
        };
        assert_eq!(brand.auth_po_binding_id(), Some("BRAND_PAGE_ID"));
    }

    #[test]
    fn parses_subscribed_channels_fechannels_and_sort_menu() {
        let sort_menu = json!({
            "sortFilterSubMenuRenderer": {
                "subMenuItems": [
                    {
                        "title": "Most relevant",
                        "selected": true,
                        "continuation": { "reloadContinuationData": { "continuation": "SORT_REL" } }
                    },
                    {
                        "title": "New activity",
                        "selected": false,
                        "continuation": { "reloadContinuationData": { "continuation": "SORT_NEW" } }
                    },
                    {
                        "title": "A-Z",
                        "selected": false,
                        "continuation": { "reloadContinuationData": { "continuation": "SORT_AZ" } }
                    }
                ]
            }
        });
        let notif_btn = json!({
            "subscriptionNotificationToggleButtonRenderer": {
                "currentStateId": 2,
                "states": [{
                    "stateId": 2,
                    "state": { "buttonRenderer": { "icon": { "iconType": "NOTIFICATIONS_ACTIVE" } } }
                }],
                "command": {
                    "menuPopupRenderer": {
                        "items": [
                            { "menuServiceItemRenderer": { "text": { "runs": [{ "text": "All" }] }, "serviceEndpoint": { "modifyChannelNotificationPreferenceEndpoint": { "params": "P_ALL" } } } },
                            { "menuServiceItemRenderer": { "text": { "runs": [{ "text": "Personalized" }] }, "serviceEndpoint": { "modifyChannelNotificationPreferenceEndpoint": { "params": "P_PERS" } } } },
                            { "menuServiceItemRenderer": { "text": { "runs": [{ "text": "None" }] }, "serviceEndpoint": { "modifyChannelNotificationPreferenceEndpoint": { "params": "P_NONE" } } } }
                        ]
                    }
                }
            }
        });
        let channel_item = json!({
            "channelRenderer": {
                "channelId": "UC1234567890123456789012",
                "title": { "simpleText": "Rustacean TV" },
                "subscriberCountText": { "simpleText": "@rustaceantv" },
                "videoCountText": { "simpleText": "120K subscribers" },
                "descriptionSnippet": { "runs": [{ "text": "Systems programming in Rust" }] },
                "thumbnail": { "thumbnails": [{ "url": "//yt3.ggpht.com/av.jpg" }] },
                "subscribeButton": {
                    "subscribeButtonRenderer": {
                        "subscribed": true,
                        "notificationPreferenceButton": notif_btn
                    }
                }
            }
        });
        let payload = json!({
            "contents": {
                "sectionListRenderer": {
                    "subMenu": { "channelListSubMenuRenderer": { "sortFilter": sort_menu } },
                    "contents": [{ "itemSectionRenderer": { "contents": [channel_item] } }]
                }
            }
        });

        let page = parse_subscribed_channels_page(&payload);
        assert_eq!(page.sort_options.len(), 3);
        assert_eq!(page.sort_options[0].sort, crate::model::SubscriptionsSort::MostRelevant);
        assert_eq!(page.sort_options[2].sort, crate::model::SubscriptionsSort::AZ);
        assert_eq!(page.sort_options[2].continuation.as_deref(), Some("SORT_AZ"));
        assert_eq!(page.channels.len(), 1);
        let ch = &page.channels[0];
        assert_eq!(ch.title, "Rustacean TV");
        assert_eq!(ch.handle, "@rustaceantv");
        assert_eq!(ch.subscribers_text, "120K subscribers");
        assert_eq!(ch.description_snippet, "Systems programming in Rust");
        assert!(ch.is_subscribed);
        assert_eq!(ch.notifications.level, NotificationLevel::All);
        assert_eq!(ch.notifications.all_params.as_deref(), Some("P_ALL"));
        assert_eq!(ch.notifications.none_params.as_deref(), Some("P_NONE"));
    }

    #[test]
    fn parses_rich_playlists_library_and_playlist_hero_meta() {
        let lib = json!({
            "contents": [
                {
                    "lockupViewModel": {
                        "contentType": "LOCKUP_CONTENT_TYPE_PLAYLIST",
                        "contentId": "PL_OWNED_1",
                        "contentImage": {
                            "collectionThumbnailViewModel": {
                                "primaryThumbnail": {
                                    "thumbnailViewModel": {
                                        "image": { "sources": [{ "url": "https://i.ytimg.com/vi/abc/hqdefault.jpg" }] },
                                        "overlays": [{
                                            "thumbnailOverlayBadgeViewModel": {
                                                "thumbnailBadges": [{
                                                    "thumbnailBadgeViewModel": { "text": "18 videos" }
                                                }]
                                            }
                                        }]
                                    }
                                }
                            }
                        },
                        "metadata": {
                            "lockupMetadataViewModel": {
                                "title": { "content": "Rust Talks" },
                                "metadata": {
                                    "contentMetadataViewModel": {
                                        "metadataRows": [
                                            { "metadataParts": [{ "text": { "content": "Unlisted" } }, { "text": { "content": "Playlist" } }] },
                                            { "metadataParts": [{ "text": { "content": "Updated today" } }] }
                                        ]
                                    }
                                }
                            }
                        }
                    }
                },
                {
                    "gridPlaylistRenderer": {
                        "playlistId": "PL_SAVED_2",
                        "title": { "simpleText": "Ambient Mixes" },
                        "videoCountText": { "runs": [{ "text": "42 videos" }] },
                        "publishedTimeText": { "simpleText": "Updated 3 days ago" },
                        "shortBylineText": { "runs": [{ "text": "Other Creator" }] },
                        "privacyBadge": { "simpleText": "Public" }
                    }
                }
            ]
        });
        let mut playlists = Vec::new();
        merge_playlists_from_browse(&lib, &mut playlists);
        assert_eq!(playlists.len(), 2);
        assert_eq!(playlists[0].title, "Rust Talks");
        assert_eq!(playlists[0].video_count_text, "18 videos");
        assert_eq!(playlists[0].privacy, Some(PlaylistPrivacy::Unlisted));
        assert_eq!(playlists[0].updated_text, "Updated today");
        assert!(playlists[0].is_owned);

        assert_eq!(playlists[1].title, "Ambient Mixes");
        assert_eq!(playlists[1].video_count_text, "42 videos");
        assert_eq!(playlists[1].owner_name, "Other Creator");
        assert_eq!(playlists[1].privacy, Some(PlaylistPrivacy::Public));
        assert!(!playlists[1].is_owned);

        let detail = json!({
            "header": {
                "playlistHeaderRenderer": {
                    "title": { "simpleText": "Rust Talks" },
                    "descriptionText": { "simpleText": "Conference talks" },
                    "privacy": "PUBLIC",
                    "isEditable": true,
                    "ownerText": { "runs": [{ "text": "Genesfi", "navigationEndpoint": { "browseEndpoint": { "browseId": "UC9999999999999999999999" } } }] },
                    "stats": [
                        { "runs": [{ "text": "18" }, { "text": " videos" }] },
                        { "simpleText": "1,234 views" },
                        { "simpleText": "Updated today" }
                    ]
                }
            }
        });
        let meta = parse_playlist_page_meta(&detail, "VLPL_OWNED_1", true);
        assert_eq!(meta.owner_name, "Genesfi");
        assert_eq!(
            meta.owner_channel_id.as_deref(),
            Some("UC9999999999999999999999")
        );
        assert_eq!(meta.view_count_text, "1,234 views");
        assert_eq!(meta.updated_text, "Updated today");

        let pvr = json!({
            "videoId": "abcdefghijk",
            "setVideoId": "SET123",
            "title": { "runs": [{ "text": "Async Rust" }] },
            "shortBylineText": { "runs": [{ "text": "Jon" }] },
            "lengthText": { "simpleText": "45:10" },
            "videoInfo": { "runs": [{ "text": "250K views" }, { "text": " • " }, { "text": "1 year ago" }] }
        });
        let item = parse_playlist_video_renderer(&pvr).expect("parse playlist video");
        assert_eq!(item.views_text, "250K views");
        assert_eq!(item.published_text, "1 year ago");
    }

    #[test]
    fn extracts_not_interested_and_dont_recommend_feedback_tokens() {
        let vr = json!({
            "videoId": "dQw4w9WgXcQ",
            "title": { "runs": [{ "text": "Sample Video" }] },
            "ownerText": { "runs": [{ "text": "Sample Channel", "navigationEndpoint": { "browseEndpoint": { "browseId": "UC1234567890" } } }] },
            "menu": {
                "menuRenderer": {
                    "items": [
                        {
                            "menuServiceItemRenderer": {
                                "text": { "runs": [{ "text": "Not interested" }] },
                                "icon": { "iconType": "NOT_INTERESTED" },
                                "serviceEndpoint": { "feedbackEndpoint": { "feedbackToken": "TOK_NOT_INT" } }
                            }
                        },
                        {
                            "menuServiceItemRenderer": {
                                "text": { "runs": [{ "text": "Don't recommend channel" }] },
                                "icon": { "iconType": "REMOVE" },
                                "serviceEndpoint": { "feedbackEndpoint": { "feedbackToken": "TOK_NO_CHAN" } }
                            }
                        }
                    ]
                }
            }
        });
        let parsed = parse_video_renderer(&vr).expect("parse videoRenderer");
        assert_eq!(parsed.not_interested_token.as_deref(), Some("TOK_NOT_INT"));
        assert_eq!(
            parsed.dont_recommend_channel_token.as_deref(),
            Some("TOK_NO_CHAN")
        );

        let lockup = json!({
            "metadata": {
                "lockupMetadataViewModel": {
                    "menuButton": {
                        "items": [
                            {
                                "listItemViewModel": {
                                    "title": { "content": "Not interested" },
                                    "rendererContext": { "commandContext": { "onTap": { "innertubeCommand": { "feedbackEndpoint": { "feedbackToken": "LM_NI" } } } } }
                                }
                            },
                            {
                                "listItemViewModel": {
                                    "title": { "content": "Don't recommend channel" },
                                    "rendererContext": { "commandContext": { "onTap": { "innertubeCommand": { "feedbackEndpoint": { "feedbackToken": "LM_DRC" } } } } }
                                }
                            }
                        ]
                    }
                }
            }
        });
        let (ni, drc) = extract_video_feedback_tokens(&lockup);
        assert_eq!(ni.as_deref(), Some("LM_NI"));
        assert_eq!(drc.as_deref(), Some("LM_DRC"));
    }

    #[test]
    fn parses_shorts_sequence_prefetch_metadata_and_continuation() {
        let v = json!({
            "entries": [{
                "command": {
                    "reelWatchEndpoint": {
                        "videoId": "mfWhJHwTVwk",
                        "thumbnail": { "thumbnails": [{ "url": "https://i.ytimg.com/vi/mfWhJHwTVwk/frame0.jpg" }] },
                        "overlay": { "reelPlayerOverlayRenderer": { "style": "REEL_PLAYER_OVERLAY_STYLE_SHORTS" } },
                        "unserializedPrefetchData": {
                            "playerResponse": {
                                "videoDetails": {
                                    "title": "Sample Prefetched Short",
                                    "author": "KoToons",
                                    "channelId": "UC4jU_Qtxlu3A0CCdJKwu7kg"
                                }
                            }
                        }
                    }
                }
            }],
            "continuationEndpoint": {
                "continuationCommand": { "token": "NEXT_REEL_TOKEN" }
            }
        });
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let next = parse_shorts_sequence_response(&v, &mut seen, &mut out);
        assert_eq!(next.as_deref(), Some("NEXT_REEL_TOKEN"));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "mfWhJHwTVwk");
        assert_eq!(out[0].title, "Sample Prefetched Short");
        assert_eq!(out[0].channel, "KoToons");
        assert_eq!(
            out[0].channel_id.as_deref(),
            Some("UC4jU_Qtxlu3A0CCdJKwu7kg")
        );
        assert_eq!(
            tag_search_continuation(Some("ABC123".to_owned())).as_deref(),
            Some("__search__:ABC123")
        );
    }

    #[test]
    fn prefers_original_over_url_dubbed_audio_and_picks_higher_hls_audio_group() {
        let adaptive = vec![
            json!({
                "itag": 140,
                "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                "bitrate": 128000,
                "url": "https://rr1.googlevideo.com/videoplayback?itag=140&xtags=acont%3Ddubbed-auto%3Alang%3Den-US",
                "audioTrack": {
                    "id": "en-US.10",
                    "displayName": "English (US)",
                    "audioIsDefault": true
                }
            }),
            json!({
                "itag": 140,
                "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                "bitrate": 128000,
                "url": "https://rr1.googlevideo.com/videoplayback?itag=140&drc=1&xtags=acont%3Doriginal%3Alang%3Did",
                "audioTrack": {
                    "id": "id.4",
                    "displayName": "Indonesian",
                    "audioIsDefault": false
                }
            }),
            json!({
                "itag": 140,
                "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                "bitrate": 128000,
                "url": "https://rr1.googlevideo.com/videoplayback?itag=140&xtags=acont%3Doriginal%3Alang%3Did",
                "audioTrack": {
                    "id": "id.4",
                    "displayName": "Indonesian",
                    "audioIsDefault": false
                }
            }),
        ];
        let tracks = parse_audio_tracks(&adaptive);
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].id, "id.4");
        assert!(!tracks[0].url.contains("drc=1"), "should prefer non-DRC track");
        assert_eq!(tracks[1].id, "en-US.10");

        let manifest = "\
#EXTM3U
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"233\",NAME=\"English (US)\",DEFAULT=YES,YT-EXT-AUDIO-CONTENT-ID=\"en-US.10\",URI=\"https://cdn.example/a233_en.m3u8?xtags=acont=dubbed-auto:lang=en-US\"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"233\",NAME=\"Indonesian\",DEFAULT=NO,YT-EXT-AUDIO-CONTENT-ID=\"id.4\",URI=\"https://cdn.example/a233_id.m3u8?xtags=acont=original:lang=id\"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"234\",NAME=\"Indonesian\",DEFAULT=NO,YT-EXT-AUDIO-CONTENT-ID=\"id.4\",URI=\"https://cdn.example/a234_id.m3u8?xtags=acont=original:lang=id\"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"234\",NAME=\"English (US)\",DEFAULT=YES,YT-EXT-AUDIO-CONTENT-ID=\"en-US.10\",URI=\"https://cdn.example/a234_en.m3u8?xtags=acont=dubbed-auto:lang=en-US\"
#EXT-X-STREAM-INF:BANDWIDTH=2400000,RESOLUTION=720x1280,FRAME-RATE=30.000,CODECS=\"avc1.4d401f\",AUDIO=\"234\"
https://cdn.example/v720.m3u8
";
        let (_fmts, hls_audio) = parse_hls_master_variants(manifest, "https://cdn.example/master.m3u8");
        assert_eq!(hls_audio.len(), 2);
        assert_eq!(hls_audio[0].label, "Indonesian");
        assert_eq!(hls_audio[0].id, "234", "should keep 128k group 234 over 48k group 233");
        assert_eq!(hls_audio[1].label, "English (US)");
        assert_eq!(hls_audio[1].id, "234");
    }
}
