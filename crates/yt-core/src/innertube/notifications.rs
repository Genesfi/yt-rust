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
    LiveChatPollChoice, LiveChatRun, LiveChatViewOption, NotificationLevel, NotificationKind, NotificationMenuItem,
    PlaylistOption, PlaylistPrivacy, PlaylistSummary, SearchChannelResult, SearchDateFilter,
    SearchDurationFilter, SearchFilter, SearchSortBy, SearchTypeFilter, SidebarChannel,
    StoryboardSpec, TranscriptCue, VideoFormat, VideoItem, WatchData,
};

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::parsers::*;
pub(super) fn extract_notification_targets(val: &Value) -> (Option<String>, Option<String>) {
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

// Classify once at ingestion. A reply can contain an @handle, a live
// emoji or an entire quoted video title, so only inspect the action prefix.
fn notification_kind(
    message: &str,
    fields: &serde_json::Map<String, Value>,
    entity: Option<&Value>,
) -> NotificationKind {
    let field = |key: &str| fields.get(key).or_else(|| entity?.get(key));
    let action = field("notificationType").and_then(Value::as_str).unwrap_or_default();
    let prefix = message.split([':', '：', '"', '“']).next().unwrap_or_default()
        .trim().to_ascii_lowercase();
    if action.ends_with("REPLY") || prefix.ends_with(" replied")
        || prefix.contains(" replied to ") || prefix.ends_with(" membalas")
        || prefix.contains(" membalas ") || prefix.contains(" membalasmu")
    {
        return NotificationKind::Reply;
    }
    if action.ends_with("MENTION") || ["mentioned you", "mentioned your channel",
        "tagged you", "menyebut anda", "menyebut kamu", "menyebutmu", "menyebut channel",
        "menandai anda", "menandai kamu", "menandaimu", "me-mention anda"]
        .iter().any(|phrase| prefix.contains(phrase))
    {
        return NotificationKind::Mention;
    }
    if field("isMembersOnly").and_then(Value::as_bool) == Some(true)
        || field("sponsorsOnlyBadge").is_some_and(Value::is_object)
        || ["badges", "videoThumbnail", "trailingImage"].iter()
            .any(|key| field(key).is_some_and(|v| detect_video_badges(v).1))
        || ["members-only", "members only", "member-only", "khusus member",
            "khusus pelanggan", "khusus anggota"].iter().any(|phrase| prefix.contains(phrase))
    {
        return NotificationKind::Members;
    }
    NotificationKind::Regular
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
        let kind = notification_kind(&message, nr, None);
        let is_live = !matches!(kind, NotificationKind::Mention | NotificationKind::Reply)
            && infer_notification_is_live(&message, &sent_time_text, nr.get("videoThumbnail"));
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
                    kind,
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
        let Some(fields) = vm.as_object() else { return };
        let kind = notification_kind(&message, fields, entity_payload);
        let is_live = !matches!(kind, NotificationKind::Mention | NotificationKind::Reply)
            && infer_notification_is_live(&message, &sent_time_text, vm.get("videoThumbnail"));
        if seen_keys.insert(dedup_key) {
            items.push(NotificationMenuItem {
                kind,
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
pub(super) fn find_notification_continuations(v: &Value) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(map) => {
                if map.contains_key("contextualMenu")
                    || map.contains_key("menuRenderer")
                    || map.contains_key("menuServiceItemRenderer")
                    || map.contains_key("menuNavigationItemRenderer")
                {
                    return;
                }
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
                if let Some(ep) = map.get("getNotificationMenuEndpoint") {
                    if let Some(tok) = ep
                        .get("ctoken")
                        .or_else(|| ep.get("continuation"))
                        .and_then(|s| s.as_str())
                        .filter(|s| !s.is_empty())
                    {
                        if !out.iter().any(|x| x == tok) {
                            out.push(tok.to_owned());
                        }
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

    // Fetch at most one continuation page so notifications load quickly.
    let mut pending_tokens: Vec<String> = find_notification_continuations(&v);
    let mut tried_tokens: HashSet<String> = HashSet::new();
    let mut pages_fetched = 0usize;
    while !pending_tokens.is_empty() && items.len() < 20 && pages_fetched < 1 {
        let tok = pending_tokens.remove(0);
        if !tried_tokens.insert(tok.clone()) {
            continue;
        }
        pages_fetched += 1;

        // Send pure continuation/ctoken first so InnerTube doesn't treat
        // notificationsMenuRequestType=INBOX as a fresh Page 1 request; keep the
        // typed variants as fallback.
        let mut added = 0usize;
        let mut next_payload: Option<Value> = None;
        for body in [
            json!({ "continuation": tok }),
            json!({ "ctoken": tok }),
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
    if low.contains("just now")
        || low.contains("baru saja")
        || low.contains("sedang")
        || low.contains("live now")
        || low.contains("streaming now")
    {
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
        if unit.starts_with("minute") || matches!(unit, "min" | "mins" | "min.") || unit.starts_with("menit") {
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

pub(super) fn seeded_shuffle<T>(slice: &mut [T], seed: u64) {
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
            kind: if it.is_members_only { NotificationKind::Members } else { NotificationKind::Regular },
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

/// Merge native YouTube bell notifications with subscription-derived notifications
/// into a single chronological feed (active live streams first, then newest alerts)
/// so older membership notifications from one channel cannot bury fresh uploads.
pub fn merge_and_sort_notifications(
    native_items: Vec<NotificationMenuItem>,
    sub_notifs: Vec<NotificationMenuItem>,
) -> Vec<NotificationMenuItem> {
    let mut merged = native_items;
    // Preserve subscription badges on duplicate native uploads. A comment
    // pointing at the same video is a separate notification.
    let mut uploads: HashMap<String, usize> = merged.iter().enumerate()
        .filter(|(_, n)| matches!(n.kind, NotificationKind::Regular | NotificationKind::Members))
        .filter_map(|(i, n)| Some((n.video_id.clone()?, i)))
        .collect();
    for sn in sub_notifs {
        if let Some(id) = &sn.video_id {
            if let Some(&i) = uploads.get(id) {
                if sn.kind == NotificationKind::Members {
                    merged[i].kind = NotificationKind::Members;
                }
                continue;
            }
            uploads.insert(id.clone(), merged.len());
        }
        merged.push(sn);
    }
    for item in &mut merged {
        item.section = None;
    }
    merged.sort_by_key(|n| {
        let age = publish_age_minutes(&n.sent_time_text).unwrap_or(u64::MAX / 2);
        let active_live = n.is_live && age <= 12 * 60;
        (!active_live, age)
    });
    merged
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
        "notification/modify_channel_preference",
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
