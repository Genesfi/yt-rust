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
    let chips = collect_home_chips(&v);
    let cont = find_continuation_item_token(&v);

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

pub(super) fn parse_history_feed_meta(v: &Value) -> HistoryFeedMeta {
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

pub(super) fn find_first_feedback_token(v: &Value) -> Option<String> {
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

pub(super) fn collect_history_feedback_tokens(v: &Value, out: &mut HashMap<String, String>) {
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
pub fn extract_video_feedback_tokens(v: &Value) -> (Option<String>, Option<String>) {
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

pub(super) fn extract_channel_avatar_from_browse(v: &Value) -> Option<String> {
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

pub(super) fn extract_first_playlist_video_thumb(v: &Value) -> Option<String> {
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

pub(super) fn find_first_browse_id(v: &Value) -> Option<String> {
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

pub(super) fn find_first_thumb_url(v: &Value) -> Option<String> {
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

pub(super) fn upsert_playlist(out: &mut Vec<PlaylistSummary>, cand: PlaylistSummary) {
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

pub(super) fn parse_privacy_token(s: &str) -> Option<PlaylistPrivacy> {
    match s.trim().to_ascii_lowercase().as_str() {
        "private" => Some(PlaylistPrivacy::Private),
        "unlisted" => Some(PlaylistPrivacy::Unlisted),
        "public" => Some(PlaylistPrivacy::Public),
        _ => None,
    }
}

pub(super) fn extract_lockup_video_count_badge(lm: &Value) -> String {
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

pub fn merge_playlists_from_browse(v: &Value, out: &mut Vec<PlaylistSummary>) {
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

pub(super) fn parse_guide_response(v: &Value) -> (Vec<SidebarChannel>, Vec<PlaylistSummary>) {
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


async fn fetch_explore_hub(
    http: &reqwest::Client,
    browse_id: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> Option<(Vec<VideoItem>, Option<String>, Option<String>)> {
    let v = post_web(http, "browse", json!({ "browseId": browse_id }), cfg, session)
        .await
        .ok()?;
    let new_vd = v["responseContext"]["visitorData"]
        .as_str()
        .map(str::to_owned);
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    collect_videos(&v, &mut items, &mut seen);
    if items.is_empty() {
        return None;
    }
    let cont = find_continuation(&v);
    Some((items, cont, new_vd))
}

/// Fetches official regional YouTube Explore hubs (`Music`, `Gaming`, `Live`, `News`,
/// `Sports`, or an interleaved `All` mix) respecting `cfg.gl`.
pub async fn explore_feed(
    http: &reqwest::Client,
    category: crate::model::ExploreCategory,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<FeedPage> {
    use crate::model::ExploreCategory;

    if let Some(bid) = category.browse_id() {
        if let Some((items, cont, new_vd)) = fetch_explore_hub(http, bid, cfg, session).await {
            return Ok(FeedPage {
                items,
                chips: Vec::new(),
                continuation: cont,
                visitor_data: new_vd,
                is_fallback_trending: false,
                ..Default::default()
            });
        }
        return Ok(FeedPage::default());
    }

    // "All": fetch top regional hubs in parallel and round-robin interleave unique picks.
    let (music, gaming, news, live) = tokio::join!(
        fetch_explore_hub(http, ExploreCategory::Music.browse_id().unwrap(), cfg, session),
        fetch_explore_hub(http, ExploreCategory::Gaming.browse_id().unwrap(), cfg, session),
        fetch_explore_hub(http, ExploreCategory::News.browse_id().unwrap(), cfg, session),
        fetch_explore_hub(http, ExploreCategory::Live.browse_id().unwrap(), cfg, session),
    );
    let mut new_vd = None;
    let mut buckets: Vec<Vec<VideoItem>> = Vec::with_capacity(4);
    for hub in [music, gaming, news, live].into_iter().flatten() {
        if new_vd.is_none() {
            new_vd = hub.2;
        }
        let filtered: Vec<VideoItem> = hub.0.into_iter().filter(|it| !it.is_short()).collect();
        if !filtered.is_empty() {
            buckets.push(filtered);
        }
    }
    let mut items = Vec::with_capacity(48);
    let mut seen = HashSet::new();
    let max_len = buckets.iter().map(Vec::len).max().unwrap_or(0);
    'outer: for round in 0..max_len {
        for b in &buckets {
            if let Some(it) = b.get(round) {
                if seen.insert(it.id.clone()) {
                    items.push(it.clone());
                    if items.len() >= 48 {
                        break 'outer;
                    }
                }
            }
        }
    }
    Ok(FeedPage {
        items,
        chips: Vec::new(),
        continuation: None,
        visitor_data: new_vd,
        is_fallback_trending: false,
        ..Default::default()
    })
}

pub async fn trending_feed(
    http: &reqwest::Client,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<FeedPage> {
    explore_feed(http, crate::model::ExploreCategory::All, cfg, session).await
}
