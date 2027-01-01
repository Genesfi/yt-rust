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
use super::feeds::extract_video_feedback_tokens;

pub(super) fn as_secs_f64(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
}

pub(super) fn normalize_url(u: &str) -> String {
    if u.starts_with("//") {
        format!("https:{u}")
    } else {
        u.to_owned()
    }
}

pub(super) fn text(v: &Value) -> Option<String> {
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

pub(super) fn pick_thumb(v: &Value, video_id: &str) -> String {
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
pub(super) fn pick_short_thumb(root: &Value, video_id: &str) -> String {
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

pub(super) fn extract_chip_continuation(cr: &Value) -> Option<String> {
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

pub(super) fn collect_chips(v: &Value) -> Vec<FeedChip> {
    collect_chip_bar(v, false)
}

// Only follow actions the Home browse request can actually execute. In
// particular, a dialog may itself contain unrelated continuation commands.
pub(super) fn collect_home_chips(v: &Value) -> Vec<FeedChip> {
    collect_chip_bar(v, true)
}

fn home_action(command: &Value) -> Option<(Option<String>, Option<String>)> {
    let cmd = command.as_object()?;
    if let Some(browse) = cmd.get("browseEndpoint") {
        let id = browse.get("browseId").and_then(Value::as_str);
        let params = browse
            .get("params")
            .and_then(Value::as_str)
            .filter(|p| !p.is_empty());
        return match id {
            Some("FEwhat_to_watch") => Some((params.map(str::to_owned), None)),
            None if params.is_some() => Some((params.map(str::to_owned), None)),
            _ => None,
        };
    }
    if let Some(token) = command["continuationCommand"]["token"]
        .as_str()
        .or_else(|| command["reloadContinuationData"]["continuation"].as_str())
        .filter(|t| !t.is_empty())
    {
        return Some((None, Some(token.to_owned())));
    }
    cmd.get("innertubeCommand")
        .and_then(home_action)
        .or_else(|| {
            command["commandExecutorCommand"]["commands"]
                .as_array()?
                .iter()
                .find_map(home_action)
        })
}

fn collect_chip_bar(v: &Value, home: bool) -> Vec<FeedChip> {
    let mut out = Vec::new();
    fn walk(v: &Value, out: &mut Vec<FeedChip>, home: bool) {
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
                        let (chip, title, endpoint) = if cr.is_object() {
                            (cr, text(&cr["text"]), &cr["navigationEndpoint"])
                        } else {
                            let vm = &c["chipViewModel"];
                            let title = vm["text"]
                                .as_str()
                                .map(str::to_owned)
                                .or_else(|| text(&vm["text"]));
                            (vm, title, &vm["tapCommand"]["innertubeCommand"])
                        };
                        let Some(title) = title.filter(|t| !t.is_empty()) else {
                            continue;
                        };
                        // YouTube may include a Custom feed entry before All even
                        // when its Home UI omits it. Keep this workaround Home-only.
                        if home
                            && (title.trim().eq_ignore_ascii_case("Custom feed")
                                || chip["isHidden"].as_bool() == Some(true))
                        {
                            continue;
                        }
                        let selected = chip["isSelected"]
                            .as_bool()
                            .or_else(|| chip["selected"].as_bool())
                            .unwrap_or(false);
                        let (params, continuation) = if home {
                            let action = ["navigationEndpoint", "onSelectCommand", "tapCommand"]
                                .iter()
                                .find_map(|key| home_action(&chip[*key]));
                            match action {
                                Some(action) => action,
                                // The selected default chip often has no endpoint.
                                None if selected => (None, None),
                                None => continue,
                            }
                        } else {
                            (
                                endpoint["browseEndpoint"]["params"]
                                    .as_str()
                                    .map(str::to_owned),
                                extract_chip_continuation(chip),
                            )
                        };
                        out.push(FeedChip {
                            title,
                            params,
                            continuation,
                            selected,
                        });
                    }
                    if !out.is_empty() {
                        return;
                    }
                }
                for val in map.values() {
                    if !out.is_empty() {
                        return;
                    }
                    walk(val, out, home);
                }
            }
            Value::Array(arr) => {
                for val in arr {
                    if !out.is_empty() {
                        return;
                    }
                    walk(val, out, home);
                }
            }
            _ => {}
        }
    }
    walk(v, &mut out, home);
    out
}

pub(super) fn is_recent_publish_text(published: &str) -> bool {
    publish_age_minutes(published).is_some_and(|m| m <= 2 * 24 * 60)
}

pub(super) fn detect_video_badges(v: &Value) -> (bool, bool) {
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

pub(super) fn has_shorts_indicator(v: &Value) -> bool {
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

pub(super) fn is_ad_container(map: &serde_json::Map<String, Value>) -> bool {
    map.contains_key("adSlotRenderer")
        || map.contains_key("displayAdRenderer")
        || map.contains_key("promotedSparklesWebRenderer")
        || map.contains_key("promotedSparklesTextSearchRenderer")
        || map.contains_key("searchPyvRenderer")
        || map.contains_key("brandVideoSingletonRenderer")
        || map.contains_key("inFeedAdLayoutRenderer")
        || map.contains_key("promotedVideoRenderer")
        || map.contains_key("compactPromotedVideoRenderer")
        || map.contains_key("compactPromotedItemRenderer")
        || map.contains_key("bannerPromoRenderer")
        || map.contains_key("reelAdRenderer")
        || map.contains_key("shortsAdsRenderer")
        || map.contains_key("adVideoRenderer")
        || map.contains_key("videoDisplayFullButtonedAdRenderer")
        || map.contains_key("adDisplayViewModel")
        || map.contains_key("shortsAdViewModel")
}

fn has_ad_style_token(s: &str) -> bool {
    s.split('_').any(|seg| {
        seg.eq_ignore_ascii_case("AD")
            || seg.eq_ignore_ascii_case("ADS")
            || seg.eq_ignore_ascii_case("SPONSORED")
    })
}

fn is_ad_badge_label(s: &str) -> bool {
    matches!(
        s.trim().to_ascii_lowercase().as_str(),
        "ad" | "sponsored" | "bersponsor" | "iklan"
    )
}

pub(super) fn has_ad_marker(v: &Value) -> bool {
    match v {
        Value::Object(map) => {
            if is_ad_container(map) {
                return true;
            }
            for key in [
                "adBadgeRenderer",
                "adBadgeViewModel",
                "adInfoRenderer",
                "adPlayerOverlayRenderer",
                "shortsAdPlayerOverlayRenderer",
                "reelAdOverlayRenderer",
                "adCtaButtonRenderer",
                "adAvatarLockupViewModel",
                "adDurationRemainingRenderer",
                "adSlotLoggingData",
                "adLayoutLoggingData",
                "adLayoutMetadata",
                "sponsoredBadgeRenderer",
            ] {
                if map.contains_key(key) {
                    return true;
                }
            }
            for key in ["style", "badgeStyle"] {
                if map
                    .get(key)
                    .and_then(Value::as_str)
                    .is_some_and(has_ad_style_token)
                {
                    return true;
                }
            }
            for badge_key in ["metadataBadgeRenderer", "badgeViewModel"] {
                if let Some(badge) = map.get(badge_key) {
                    if ["label", "badgeText"].iter().any(|field| {
                        badge
                            .get(*field)
                            .and_then(Value::as_str)
                            .is_some_and(is_ad_badge_label)
                    }) {
                        return true;
                    }
                }
            }
            map.iter()
                .any(|(k, val)| k != "playerResponse" && has_ad_marker(val))
        }
        Value::Array(arr) => arr.iter().any(has_ad_marker),
        _ => false,
    }
}

pub(super) fn is_shorts_ad_endpoint(ep: &Value) -> bool {
    let Some(map) = ep.as_object() else {
        return false;
    };
    if is_ad_container(map)
        || map.contains_key("adSlotLoggingData")
        || map.contains_key("adLayoutLoggingData")
        || map.contains_key("adModule")
        || map.contains_key("adBreakServiceRenderer")
    {
        return true;
    }
    if let Some(ad_params) = map.get("adClientParams").and_then(Value::as_object) {
        let is_ad = ad_params.get("isAd").and_then(Value::as_bool);
        if is_ad == Some(true) {
            return true;
        }
        if is_ad != Some(false)
            && [
                "adParams",
                "adSlotLoggingData",
                "adLayoutLoggingData",
                "adTag",
                "adBreakParams",
            ]
            .iter()
            .any(|k| ad_params.contains_key(*k))
        {
            return true;
        }
    }
    if let Some(overlay) = map.get("overlay") {
        if has_ad_marker(overlay) {
            return true;
        }
    }
    if let Some(prefetch_overlay) = map
        .get("unserializedPrefetchData")
        .and_then(|d| d.get("reelItemWatchResponse"))
        .and_then(|r| r.get("overlay"))
    {
        if has_ad_marker(prefetch_overlay) {
            return true;
        }
    }
    false
}

pub(super) fn parse_shorts_entry(
    map: &serde_json::Map<String, Value>,
    default_channel: &str,
    default_channel_id: Option<&str>,
) -> Option<VideoItem> {
    if let Some(sl) = map.get("shortsLockupViewModel") {
        let ep = &sl["onTap"]["innertubeCommand"]["reelWatchEndpoint"];
        if is_shorts_ad_endpoint(ep) || has_ad_marker(sl) {
            return None;
        }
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
        if is_shorts_ad_endpoint(&ri["navigationEndpoint"]["reelWatchEndpoint"])
            || has_ad_marker(ri)
        {
            return None;
        }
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

pub(super) fn collect_search_channels(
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

pub(super) fn parse_channel_renderer(cr: &Value) -> Option<SearchChannelResult> {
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

pub(super) fn parse_search_playlist_renderer(pr: &Value) -> Option<VideoItem> {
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
    // Album playlists may list preview tracks first and supply artwork separately.
    let artwork = find_first_thumb_url(&pr["thumbnailRenderer"]["playlistCustomThumbnailRenderer"])
        .or_else(|| find_first_thumb_url(&pr["thumbnailRenderer"]))
        .or_else(|| find_first_thumb_url(&pr["thumbnail"]))
        .filter(|url| !url.is_empty());
    let thumb = artwork.or_else(|| pr["thumbnails"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|t| t["thumbnails"].as_array())
        .and_then(|a| a.last())
        .and_then(|t| t["url"].as_str())
        .map(normalize_url))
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

pub(super) fn parse_radio_renderer(rr: &Value) -> Option<VideoItem> {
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

pub(super) fn parse_grid_playlist_renderer(
    gp: &Value,
    default_channel: &str,
    default_channel_id: Option<&str>,
) -> Option<VideoItem> {
    let pid = gp["playlistId"].as_str()?;
    let title = text(&gp["title"])?;
    let bid = if pid.starts_with("VL") {
        pid.to_owned()
    } else {
        format!("VL{pid}")
    };
    let count = text(&gp["videoCountShortText"])
        .or_else(|| text(&gp["videoCountText"]))
        .unwrap_or_else(|| "Playlist".to_owned());
    let thumb = gp["thumbnail"]["thumbnails"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(|t| t["url"].as_str())
        .map(normalize_url)
        .unwrap_or_default();
    let byline = gp["shortBylineText"]["runs"]
        .get(0)
        .or_else(|| gp["longBylineText"]["runs"].get(0));
    let channel = byline
        .and_then(|r| r["text"].as_str())
        .map(str::to_owned)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default_channel.to_owned());
    let channel_id = byline
        .and_then(|r| r["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str())
        .map(str::to_owned)
        .or_else(|| default_channel_id.map(str::to_owned));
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

pub(super) fn parse_playlist_lockup_video_item(
    lm: &Value,
    default_channel: &str,
    default_channel_id: Option<&str>,
) -> Option<VideoItem> {
    let ctype = lm["contentType"].as_str().unwrap_or_default();
    let tap_bid = find_first_vl_browse_id(lm);
    let is_playlist_like = ctype.contains("PLAYLIST")
        || ctype.contains("PODCAST")
        || ctype.contains("COURSE")
        || ctype.contains("ALBUM")
        || tap_bid.is_some();
    if !is_playlist_like {
        return None;
    }
    let on_tap = &lm["rendererContext"]["commandContext"]["onTap"]["innertubeCommand"];
    let pid = lm["contentId"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| on_tap["browseEndpoint"]["browseId"].as_str())
        .or_else(|| on_tap["watchEndpoint"]["playlistId"].as_str())
        .or(tap_bid.as_deref())?;
    let title = lm["metadata"]["lockupMetadataViewModel"]["title"]["content"]
        .as_str()
        .filter(|s| !s.is_empty())?;
    let bid = if pid.starts_with("VL") {
        pid.to_owned()
    } else {
        format!("VL{pid}")
    };
    let is_podcast = ctype.contains("PODCAST");
    let badge_label = if is_podcast {
        "Podcast"
    } else if ctype.contains("COURSE") {
        "Course"
    } else {
        "Playlist"
    };
    let mut count_from_meta = None;
    let mut parsed_channel = None;
    if let Some(rows) = lm["metadata"]["lockupMetadataViewModel"]["metadata"]
        ["contentMetadataViewModel"]["metadataRows"]
        .as_array()
    {
        for row in rows {
            if let Some(parts) = row["metadataParts"].as_array() {
                for p in parts {
                    let Some(s) = p["text"]["content"]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    else {
                        continue;
                    };
                    let lo = s.to_ascii_lowercase();
                    if lo.contains("episode")
                        || lo.contains("video")
                        || lo.contains("podcast")
                        || lo.contains("lesson")
                    {
                        if count_from_meta.is_none() {
                            count_from_meta = Some(s.to_owned());
                        }
                    } else if parsed_channel.is_none()
                        && lo != "playlist"
                        && !lo.contains("view full playlist")
                        && !lo.starts_with("updated")
                    {
                        parsed_channel = Some(s.to_owned());
                    }
                }
            }
        }
    }
    let thumb = lm["contentImage"]["collectionThumbnailViewModel"]["primaryThumbnail"]
        ["thumbnailViewModel"]["image"]["sources"]
        .as_array()
        .or_else(|| lm["contentImage"]["thumbnailViewModel"]["image"]["sources"].as_array())
        .and_then(|a| a.last())
        .and_then(|s| s["url"].as_str())
        .map(normalize_url)
        .unwrap_or_default();
    let channel = if default_channel.is_empty() {
        parsed_channel.unwrap_or_default()
    } else {
        default_channel.to_owned()
    };
    Some(VideoItem {
        id: bid.clone(),
        title: title.to_owned(),
        channel,
        channel_id: default_channel_id.map(str::to_owned),
        channel_avatar_url: None,
        views_text: count_from_meta.unwrap_or_else(|| badge_label.to_owned()),
        published_text: String::new(),
        duration_text: badge_label.to_owned(),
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

pub(super) fn collect_videos(v: &Value, out: &mut Vec<VideoItem>, seen: &mut HashSet<String>) {
    match v {
        Value::Object(map) => {
            if is_ad_container(map) {
                return;
            }
            if let Some(vr) = map
                .get("videoRenderer")
                .or_else(|| map.get("compactVideoRenderer"))
                .or_else(|| map.get("gridVideoRenderer"))
            {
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
            } else if let Some(gp) = map.get("gridPlaylistRenderer") {
                if let Some(item) = parse_grid_playlist_renderer(gp, "", None) {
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
pub(super) fn local_utc_offset_minutes() -> i32 {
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
pub(super) fn local_utc_offset_minutes() -> i32 {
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
pub(super) fn local_utc_offset_minutes() -> i32 {
    0
}

#[cfg(windows)]
pub(super) fn unix_secs_to_local_datetime(unix_secs: i64) -> Option<(i32, u32, u32, u32, u32)> {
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
pub(super) fn unix_secs_to_local_datetime(unix_secs: i64) -> Option<(i32, u32, u32, u32, u32)> {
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
pub(super) fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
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
pub(super) fn unix_secs_to_local_datetime(unix_secs: i64) -> Option<(i32, u32, u32, u32, u32)> {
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

pub(super) fn format_upcoming_start_time(unix_secs: i64) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (year, month, day, hour, minute) = unix_secs_to_local_datetime(unix_secs)?;
    let mon = MONTHS.get(month.checked_sub(1)? as usize)?;
    Some(format!("{mon} {day}, {year}, {hour:02}:{minute:02}"))
}

pub(super) fn resolve_date_placeholder(raw: &str, start_time_secs: Option<i64>) -> String {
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
pub(super) struct UpcomingReminderInfo {
    pub(super) is_upcoming: bool,
    pub(super) upcoming_text: String,
    pub(super) start_time_secs: Option<i64>,
    pub(super) reminder_set: bool,
    pub(super) reminder_toggled: Option<bool>,
    pub(super) reminder_hint: Option<bool>,
    pub(super) add_params: Option<String>,
    pub(super) remove_params: Option<String>,
}

pub(super) fn collect_upcoming_reminder_endpoints(v: &Value, out: &mut UpcomingReminderInfo) {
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

pub(super) fn extract_upcoming_info(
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

pub(super) fn apply_upcoming_published_text(published_text: &mut String, upcoming: &UpcomingReminderInfo) {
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

// Only inspect author metadata. Related videos and feedback menus also carry
// channel endpoints and must never be treated as co-authors.
pub(super) fn video_creators(source: &Value) -> Vec<crate::model::VideoCreator> {
    use crate::model::VideoCreator;
    fn add(result: &mut Vec<VideoCreator>, node: &Value, name: &str, image: &Value) {
        let Some(id) = find_first_uc_browse_id(node) else { return };
        let name = name.trim();
        if name.is_empty() || name == "&" { return; }
        let avatar = find_first_thumb_url(image);
        if let Some(old) = result.iter_mut().find(|c| c.id == id) {
            if old.avatar.is_none() { old.avatar = avatar; }
        } else {
            result.push(VideoCreator { id, name: name.to_owned(), avatar });
        }
    }
    fn visit(v: &Value, result: &mut Vec<VideoCreator>) {
        match v {
            Value::Object(map) => {
                if let Some(row) = map.get("listItemViewModel") {
                    if let Some(title) = text(&row["title"]) {
                        // A row may also contain actions with unrelated endpoints.
                        let link = &row["title"]["commandRuns"][0]["onTap"]["innertubeCommand"];
                        let target = if link["browseEndpoint"].is_object() {
                            link
                        } else {
                            &row["rendererContext"]
                        };
                        let avatar = row.get("leadingAccessory").filter(|v| !v.is_null())
                            .unwrap_or(&row["leadingImage"]);
                        add(result, target, &title, avatar);
                    }
                    return;
                }
                if let Some(runs) = v["runs"].as_array() {
                    for run in runs {
                        if let Some(name) = run["text"].as_str() {
                            if run["navigationEndpoint"]["browseEndpoint"].is_object() {
                                add(result, &run["navigationEndpoint"], name, &Value::Null);
                            }
                        }
                    }
                }
                if let (Some(content), Some(runs)) = (v["content"].as_str(), v["commandRuns"].as_array()) {
                    // AttributedString offsets count UTF-16 code units.
                    let units: Vec<_> = content.encode_utf16().collect();
                    for run in runs {
                        let Some(len) = run["length"].as_u64() else { continue };
                        let start = run["startIndex"].as_u64().unwrap_or(0) as usize;
                        let Some(slice) = units.get(start..start.saturating_add(len as usize)) else { continue };
                        let cmd = &run["onTap"]["innertubeCommand"];
                        if cmd["browseEndpoint"].is_object() && let Ok(name) = String::from_utf16(slice) {
                            add(result, cmd, &name, &Value::Null);
                        }
                    }
                }
                for child in map.values() { visit(child, result); }
            }
            Value::Array(items) => for item in items { visit(item, result); },
            _ => {}
        }
    }
    let mut result = Vec::new();
    visit(source, &mut result);
    if result.len() < 2 { return Vec::new(); }
    // AvatarStackView may carry images separately from the dialog. Only
    // associate them by position when both lists describe the full stack.
    let stack = source.get("avatarStackViewModel")
        .or_else(|| source.pointer("/videoOwnerRenderer/avatarStack/avatarStackViewModel"));
    if let Some(avatars) = stack.and_then(|v| v["avatars"].as_array())
        && avatars.len() == result.len()
    {
        for (creator, avatar) in result.iter_mut().zip(avatars) {
            if creator.avatar.is_none() {
                creator.avatar = find_first_thumb_url(&avatar["avatarViewModel"]["image"]);
            }
        }
    }
    result
}

pub(super) fn parse_video_renderer(vr: &Value) -> Option<VideoItem> {
    if is_shorts_ad_endpoint(&vr["navigationEndpoint"]["reelWatchEndpoint"]) || has_ad_marker(vr) {
        return None;
    }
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

    let creators = ["ownerText", "longBylineText", "shortBylineText"].iter()
        .map(|key| video_creators(&vr[*key])).find(|v| !v.is_empty()).unwrap_or_default();
    Some(VideoItem {
        creators,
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

pub(super) fn parse_playlist_video_renderer(pvr: &Value) -> Option<VideoItem> {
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

fn has_view_keyword(s: &str) -> bool {
    let low = s.trim().to_ascii_lowercase();
    low.contains("view")
        || low.contains("watching")
        || low.contains("waiting")
        || low.contains("ditonton")
        || low.contains("menonton")
        || low.contains("menunggu")
}

fn looks_like_view_count_text(s: &str) -> bool {
    let low = s.trim().to_ascii_lowercase();
    if low.is_empty() {
        return false;
    }
    if has_view_keyword(&low) {
        return true;
    }
    let clean: String = low
        .chars()
        .filter(|c| {
            !matches!(
                c,
                '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{FEFF}' | '\u{00A0}'
            )
        })
        .collect();
    let num = clean
        .strip_suffix("rb")
        .or_else(|| clean.strip_suffix("ribu"))
        .or_else(|| clean.strip_suffix("jt"))
        .or_else(|| clean.strip_suffix("juta"))
        .or_else(|| clean.strip_suffix("miliar"))
        .or_else(|| clean.strip_suffix(['k', 'm', 'b']))
        .unwrap_or(clean.as_str())
        .trim();
    !num.is_empty()
        && num.chars().any(|c| c.is_ascii_digit())
        && num.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',')
}

fn looks_like_published_text(s: &str) -> bool {
    let low = s.trim().to_ascii_lowercase();
    let words: Vec<&str> = low
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        return false;
    }
    let has_digit = words.iter().any(|w| w.chars().any(|c| c.is_ascii_digit()));
    if has_digit && (words.last() == Some(&"ago") || words.last() == Some(&"lalu")) {
        return true;
    }
    matches!(
        words[0],
        "streamed" | "premiered" | "premieres" | "scheduled" | "streaming" | "tayang"
    )
}

pub(super) fn parse_lockup_view_model(lm: &Value) -> Option<VideoItem> {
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
    if let Some(pl) = parse_playlist_lockup_video_item(lm, "", None) {
        return Some(pl);
    }
    if !ctype.is_empty() && !ctype.contains("VIDEO") && !ctype.contains("SHORT") {
        return None;
    }
    let id = lm["contentId"].as_str()?.to_owned();
    if id.len() != 11 {
        return None;
    }
    if is_shorts_ad_endpoint(
        &lm["rendererContext"]["commandContext"]["onTap"]["innertubeCommand"]["reelWatchEndpoint"],
    ) || has_ad_marker(lm)
    {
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
                let first = filtered[0].trim();
                let first_is_views = has_view_keyword(first)
                    || (filtered.len() == 2
                        && looks_like_view_count_text(first)
                        && looks_like_published_text(filtered[1]));
                if first_is_views {
                    views_text = first.to_owned();
                    for &p in &filtered[1..] {
                        if published_text.is_empty() {
                            published_text = p.trim().to_owned();
                        }
                    }
                } else if looks_like_published_text(first) {
                    published_text = first.to_owned();
                    for &p in &filtered[1..] {
                        let pt = p.trim();
                        if views_text.is_empty() && looks_like_view_count_text(pt) {
                            views_text = pt.to_owned();
                        }
                    }
                } else {
                    channel = first.to_owned();
                    for &p in &filtered[1..] {
                        let pt = p.trim();
                        if views_text.is_empty() && looks_like_view_count_text(pt) {
                            views_text = pt.to_owned();
                        } else if published_text.is_empty() {
                            published_text = pt.to_owned();
                        }
                    }
                }
            } else {
                for p in filtered {
                    let pt = p.trim();
                    let is_views = views_text.is_empty() && looks_like_view_count_text(pt);
                    if is_views {
                        views_text = pt.to_owned();
                    } else if published_text.is_empty() {
                        published_text = pt.to_owned();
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

    let mut creators = video_creators(&meta["image"]);
    if creators.is_empty() {
        creators = video_creators(&meta["metadata"]["contentMetadataViewModel"]["metadataRows"][0]);
    }
    let (channel, channel_id, channel_avatar_url) = if let Some(cid) = channel_id.as_deref() {
        if let Some(owner) = creators.iter().find(|c| c.id == cid) {
            (
                owner.name.clone(),
                Some(owner.id.clone()),
                owner.avatar.clone().or(channel_avatar_url),
            )
        } else {
            (channel, channel_id, channel_avatar_url)
        }
    } else if let Some(owner) = creators.first() {
        (
            owner.name.clone(),
            Some(owner.id.clone()),
            owner.avatar.clone().or(channel_avatar_url),
        )
    } else {
        (channel, channel_id, channel_avatar_url)
    };
    Some(VideoItem {
        creators,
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

pub(super) fn find_first_uc_browse_id(v: &Value) -> Option<String> {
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

pub(super) fn extract_lockup_thumb_meta(v: &Value) -> (String, Option<f32>) {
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

pub(super) fn find_start_time_seconds(v: &Value) -> Option<f64> {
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

pub(super) fn find_continuation_item_token(v: &Value) -> Option<String> {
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

pub(super) fn find_playlists_guide_endpoint(v: &Value) -> Option<(String, Option<String>)> {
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

pub(super) fn find_fe_playlist_endpoints(v: &Value) -> Vec<(String, Option<String>)> {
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

pub(super) fn collect_fe_browse_ids(v: &Value, out: &mut Vec<String>) {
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

pub(super) fn find_first_vl_browse_id(v: &Value) -> Option<String> {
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

pub(super) fn find_next_continuation_data(v: &Value) -> Option<String> {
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

pub(super) fn find_continuation(v: &Value) -> Option<String> {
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
