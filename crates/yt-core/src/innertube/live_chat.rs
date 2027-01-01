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
    pub pinned_message: Option<LiveChatMessage>,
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

pub(super) fn parse_live_chat_runs(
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

pub(super) struct LiveChatAuthorBadges {
    is_owner: bool,
    is_mod: bool,
    is_member: bool,
    is_verified: bool,
    badge_url: Option<String>,
    badge_tooltip: Option<String>,
}

pub(super) fn parse_live_chat_badges(r: &Value) -> LiveChatAuthorBadges {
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

pub(super) fn collect_picker_category_hints(
    v: &Value,
    channel_ids: &mut HashSet<String>,
    youtube_ids: &mut HashSet<String>,
    locked_ids: &mut HashSet<String>,
) {
    match v {
        Value::Object(map) => {
            if let Some(upsell) = map
                .get("emojiPickerUpsellCategoryRenderer")
                .filter(|x| x.is_object())
            {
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
                );
            }
        }
        _ => {}
    }
}

pub(super) fn parse_emoji_object(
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

pub(super) fn collect_picker_emotes(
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

pub(super) fn parse_live_chat_view_options(lc: &Value) -> Vec<LiveChatViewOption> {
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

pub(super) fn push_chat_item(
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

pub(super) fn clean_restricted_message(raw: String) -> String {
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

pub(super) fn find_live_chat_restricted_message(v: &Value) -> Option<String> {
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
pub(super) fn find_send_live_chat_params(v: &Value) -> Option<String> {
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
                if let Some(d) = c
                    .get("liveChatReplayContinuationData")
                    .filter(|x| x.is_object())
                {
                    is_replay = true;
                    if let Some(ms) = d["timeUntilLastMessageMsec"].as_u64() {
                        poll_interval_ms = ms.clamp(1000, 5000);
                    }
                    if let Some(tok) = d["continuation"].as_str() {
                        return Some(tok);
                    }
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
    collect_picker_category_hints(
        &lc["actionPanel"],
        &mut channel_ids,
        &mut youtube_ids,
        &mut locked_ids,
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

    // An unlocked picker (even an empty one) is not proof of membership.
    // Sparse continuation polls omit the composer and carry no viewer update.
    let input = &lc["actionPanel"]["liveChatMessageInputRenderer"];
    let member_badge = input["authorBadges"].as_array().and_then(|badges| {
        badges
            .iter()
            .map(|b| &b["liveChatAuthorBadgeRenderer"])
            .find(|badge| {
                if badge["icon"]["iconType"] == "MEMBER" {
                    return true;
                }
                // Some membership badges have only a localized label and thumbnail.
                let label = badge["tooltip"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| badge["accessibility"]["accessibilityData"]["label"].as_str())
                    .unwrap_or_default()
                    .trim()
                    .to_ascii_lowercase();
                let name = label
                    .split_once('(')
                    .map_or(label.as_str(), |(name, _)| name.trim_end());
                matches!(
                    name,
                    "member"
                        | "new member"
                        | "anggota"
                        | "anggota baru"
                        | "pelanggan"
                        | "pelanggan baru"
                )
            })
    });
    let viewer_is_member = input.is_object().then_some(member_badge.is_some());
    let viewer_badge_url = member_badge.and_then(|badge| {
        badge["customThumbnail"]["thumbnails"].as_array()?.last()?["url"]
            .as_str()
            .map(normalize_url)
    });

    let mut msgs = Vec::new();
    let mut poll_action: Option<LiveChatPollAction> = None;
    let mut pinned_message: Option<LiveChatMessage> = None;
    if let Some(actions) = lc["actions"].as_array() {
        for act in actions {
            if let Some(pa) = extract_live_chat_poll_action(act) {
                poll_action = Some(pa);
            }
            if let Some(banner) = act
                .get("addBannerToLiveChatCommand")
                .and_then(|b| b.get("bannerRenderer"))
                .and_then(|b| b.get("liveChatBannerRenderer"))
            {
                let mut tmp = Vec::new();
                push_chat_item(&banner["contents"], None, &mut tmp, &mut emotes);
                if let Some(pm) = tmp.into_iter().next() {
                    pinned_message = Some(pm);
                }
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
        pinned_message,
    }
}

pub(super) fn parse_live_chat_poll_renderer(pr: &Value, panel_id: Option<String>) -> Option<LiveChatPoll> {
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

pub(super) fn extract_live_chat_poll_action(act: &Value) -> Option<LiveChatPollAction> {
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

pub(super) fn find_nested_poll_renderer(v: &Value) -> Option<&Value> {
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

pub(super) fn extract_live_poll_vote_command(v: &Value) -> Option<(String, Value)> {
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountOption {
    pub name: String,
    pub avatar: Option<String>,
    pub channel_id: Option<String>,
    pub session_index: u32,
    pub delegated_session_id: Option<String>,
    pub is_selected: bool,
}

fn parse_url_param(raw_url: &str, key: &str) -> Option<String> {
    let query = raw_url.split_once('?')?.1.split('#').next().unwrap_or("");
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=')?;
        if k.eq_ignore_ascii_case(key) && !v.is_empty() {
            return Some(v.to_owned());
        }
    }
    None
}

fn collect_account_items<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(map) => {
            if let Some(item) = map.get("accountItem").and_then(Value::as_object) {
                if item.contains_key("accountName") || item.contains_key("channelHandle") {
                    out.push(map.get("accountItem").unwrap());
                    return;
                }
            }
            for child in map.values() {
                collect_account_items(child, out);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                collect_account_items(child, out);
            }
        }
        _ => {}
    }
}

/// Parse YouTube's `account/accounts_list` response into selectable channels
/// (primary channel plus any Brand Accounts under the same Google email).
pub fn parse_accounts_list(v: &Value, default_session_index: u32) -> Vec<AccountOption> {
    let mut raw_items = Vec::new();
    collect_account_items(v, &mut raw_items);

    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for item in raw_items {
        let Some(name) = text(&item["accountName"]).or_else(|| text(&item["channelHandle"]))
        else {
            continue;
        };
        let avatar = item["accountPhoto"]["thumbnails"]
            .as_array()
            .and_then(|a| a.last())
            .and_then(|t| t["url"].as_str())
            .map(|u| {
                if u.starts_with("//") {
                    format!("https:{u}")
                } else {
                    u.to_owned()
                }
            });
        let is_selected = item["isSelected"].as_bool().unwrap_or(false);

        let mut delegated_session_id: Option<String> = None;
        let mut session_index = default_session_index;
        let mut channel_id = item["externalChannelId"]
            .as_str()
            .filter(|id| id.starts_with("UC"))
            .map(str::to_owned);

        if let Some(tokens) = item["serviceEndpoint"]["selectActiveIdentityEndpoint"]
            ["supportedTokens"]
            .as_array()
        {
            for tok in tokens {
                if delegated_session_id.is_none() {
                    delegated_session_id = tok["pageIdToken"]["pageId"]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned);
                }
                if let Some(signin_url) = tok["accountSigninToken"]["signinUrl"].as_str() {
                    if delegated_session_id.is_none() {
                        delegated_session_id = parse_url_param(signin_url, "pageid")
                            .map(|s| s.trim().to_owned())
                            .filter(|s| !s.is_empty());
                    }
                    if let Some(idx) = parse_url_param(signin_url, "authuser")
                        .and_then(|s| s.parse::<u32>().ok())
                    {
                        session_index = idx;
                    }
                }
                if channel_id.is_none() {
                    channel_id = tok["offlineCacheKeyToken"]["clientCacheKey"]
                        .as_str()
                        .filter(|id| id.starts_with("UC"))
                        .map(str::to_owned);
                }
            }
        }

        let key = (session_index, delegated_session_id.clone());
        if !seen.insert(key) {
            continue;
        }
        out.push(AccountOption {
            name,
            avatar,
            channel_id,
            session_index,
            delegated_session_id,
            is_selected,
        });
    }
    out
}

/// Discover all YouTube channels (including Brand Accounts) accessible under `session`.
/// Clears `X-Goog-PageId` for this call so YouTube returns the full account switcher list.
pub async fn fetch_accounts_list(
    http: &reqwest::Client,
    cfg: &WebConfig,
    session: &Session,
) -> Vec<AccountOption> {
    let mut base_session = session.clone();
    base_session.delegated_session_id = None;
    let mut base_cfg = cfg.clone();
    base_cfg.delegated_session_id = None;

    let Ok(v) = post_web(http, "account/accounts_list", json!({}), &base_cfg, Some(&base_session))
        .await
    else {
        return Vec::new();
    };
    parse_accounts_list(&v, session.session_index)
}
