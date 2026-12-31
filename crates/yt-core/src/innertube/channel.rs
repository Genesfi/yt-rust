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
    AudioTrack, CaptionTrack, ChannelHomeChannelCard, ChannelHomeFeatured, ChannelHomeSection,
    ChannelHomeSectionKind, ChannelInfo, ChannelNotificationParams, ChannelTab, Chapter,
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
use super::comments::parse_comments_page;
use super::notifications::parse_channel_notification_params;

pub(super) const DEFAULT_CHANNEL_VIDEOS_PARAMS: &str = "EgZ2aWRlb3PyBgQKAjoA";

pub(super) fn fallback_videos_tab_params(tabs: &[ChannelTab], requested_params: &str) -> Option<String> {
    tabs.iter().find_map(|t| {
        (t.title.eq_ignore_ascii_case("Videos") && !t.selected)
            .then_some(t.params.as_deref())
            .flatten()
            .filter(|p| *p != requested_params)
            .map(str::to_owned)
    })
}

pub(super) fn parse_channel_response(v: &Value, channel_id: &str) -> (ChannelInfo, FeedPage) {
    let new_vd = v["responseContext"]["visitorData"]
        .as_str()
        .map(str::to_owned);
    let header_channel_name = v["metadata"]["channelMetadataRenderer"]["title"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| text(&v["header"]["c4TabbedHeaderRenderer"]["title"]))
        .or_else(|| {
            v["header"]["pageHeaderRenderer"]["pageTitle"]
                .as_str()
                .map(str::to_owned)
        });
    let channel_name = header_channel_name
        .clone()
        .unwrap_or_else(|| "Channel".to_owned());
    let item_channel_name = header_channel_name.as_deref().unwrap_or("");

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
    collect_videos_with_channel_items(v, &mut items, &mut seen, item_channel_name, channel_id);
    for it in &mut items {
        if it.channel_avatar_url.is_none() {
            it.channel_avatar_url = avatar_url.clone();
        }
    }
    let chips = collect_chips(v);
    // A sort or audience chip is not the next page of the video grid.
    let cont = find_continuation_item_token(v)
        .or_else(|| if chips.is_empty() { find_continuation(v) } else { None });
    let posts = collect_community_posts(v, item_channel_name, avatar_url.as_deref());
    let home_sections =
        collect_channel_home_sections(v, item_channel_name, channel_id, avatar_url.as_deref());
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
            home_sections,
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

pub(super) fn parse_channel_search_response(v: &Value, channel_id: &str) -> FeedPage {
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

pub(super) fn find_is_subscribed(v: &Value) -> bool {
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

pub(super) fn parse_channel_tabs(v: &Value) -> Vec<ChannelTab> {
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

fn parse_music_release(row: &Value) -> Option<VideoItem> {
    let nav = &row["navigationEndpoint"];
    let play = &row["thumbnailOverlay"]["musicItemThumbnailOverlayRenderer"]["content"]
        ["musicPlayButtonRenderer"]["playNavigationEndpoint"];
    // Prefer a playable playlist over a YouTube Music album browse ID.
    let playlist = [nav, play].into_iter().find_map(|endpoint| {
        ["watchPlaylistEndpoint", "watchEndpoint"].into_iter().find_map(|key| {
            endpoint[key]["playlistId"].as_str().filter(|id| !id.is_empty())
        })
    });
    let id = match playlist {
        Some(pid) => format!("VL{}", pid.strip_prefix("VL").unwrap_or(pid)),
        None => {
            let bid = nav["browseEndpoint"]["browseId"].as_str()?;
            if !bid.starts_with("VL") && !bid.starts_with("MPRE") {
                return None;
            }
            bid.to_owned()
        }
    };
    Some(VideoItem {
        id: id.clone(),
        playlist_browse_id: Some(id),
        title: text(&row["title"])?,
        views_text: text(&row["subtitle"]).unwrap_or_default(),
        duration_text: "Playlist".to_owned(),
        thumbnail_url: super::feeds::find_first_thumb_url(&row["thumbnailRenderer"])
            .unwrap_or_default(),
        ..Default::default()
    })
}

pub(super) fn collect_videos_with_channel_items(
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
                if is_ad_container(map) {
                    return;
                }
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
                    if let Some(item) =
                        parse_playlist_lockup_video_item(lm, channel_name, Some(channel_id))
                    {
                        if seen.insert(item.id.clone()) {
                            out.push(item);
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
                } else if let Some(mut item) = map.get("gridPlaylistRenderer")
                    .and_then(|gp| parse_grid_playlist_renderer(gp, channel_name, Some(channel_id)))
                    .or_else(|| map.get("playlistRenderer").and_then(parse_search_playlist_renderer))
                    .or_else(|| map.get("musicTwoRowItemRenderer").and_then(parse_music_release))
                {
                    if item.channel.is_empty() {
                        item.channel = channel_name.to_owned();
                    }
                    if item.channel_id.is_none() {
                        item.channel_id = Some(channel_id.to_owned());
                    }
                    if seen.insert(item.id.clone()) {
                        out.push(item);
                    }
                    // Tracks shown in a playlist preview are not separate releases.
                    return;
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

pub(super) fn parse_poll_ratio(c: &Value, selected: bool) -> Option<f32> {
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

pub(super) fn parse_community_post(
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
pub(super) fn extract_browse_endpoint(v: &Value) -> Option<(String, Option<String>)> {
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

async fn fetch_post_comments_continuation(
    http: &reqwest::Client,
    tok: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<CommentPage> {
    let first_browse = fetch_comments_via_browse(http, tok, cfg, session).await;
    let mut page = match first_browse {
        Ok(bp) if !bp.comments.is_empty() => return Ok(bp),
        Ok(bp) => match fetch_comments(http, tok, cfg, session).await {
            Ok(np) if !np.comments.is_empty() => return Ok(np),
            Ok(np) => CommentPage {
                comments: bp.comments,
                next_token: bp.next_token.or(np.next_token),
                sort_options: if bp.sort_options.is_empty() {
                    np.sort_options
                } else {
                    bp.sort_options
                },
                create_params: bp.create_params.or(np.create_params),
                custom_emojis: if bp.custom_emojis.is_empty() {
                    np.custom_emojis
                } else {
                    bp.custom_emojis
                },
            },
            Err(_) => bp,
        },
        Err(browse_err) => match fetch_comments(http, tok, cfg, session).await {
            Ok(np) => np,
            Err(_) => return Err(browse_err),
        },
    };

    if page.comments.is_empty() {
        if let Some(hop_tok) = page.next_token.clone().filter(|t| !t.is_empty() && t != tok) {
            let hop_res = match fetch_comments_via_browse(http, &hop_tok, cfg, session).await {
                Ok(bp) if !bp.comments.is_empty() => Ok(bp),
                Ok(bp) => fetch_comments(http, &hop_tok, cfg, session).await.or(Ok(bp)),
                Err(_) => fetch_comments(http, &hop_tok, cfg, session).await,
            };
            if let Ok(mut hop) = hop_res {
                if hop.create_params.is_none() {
                    hop.create_params = page.create_params.take();
                }
                if hop.sort_options.is_empty() {
                    hop.sort_options = page.sort_options;
                }
                if hop.custom_emojis.is_empty() {
                    hop.custom_emojis = page.custom_emojis;
                }
                return Ok(hop);
            }
        }
    }

    Ok(page)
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
        return fetch_post_comments_continuation(http, tok, cfg, session).await;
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
        let mut page = fetch_post_comments_continuation(http, &tok, cfg, session).await?;
        if page.create_params.is_none() {
            page.create_params = inline
                .create_params
                .or_else(|| find_nested_str(&v, "createCommentParams").map(str::to_owned));
        }
        if page.sort_options.is_empty() {
            page.sort_options = inline.sort_options;
        }
        if page.custom_emojis.is_empty() {
            page.custom_emojis = inline.custom_emojis;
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

pub(super) fn find_any_continuation_token(v: &Value) -> Option<String> {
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

pub(super) fn find_comment_continuation_in_browse(v: &Value) -> Option<String> {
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

fn extract_play_all_playlist_id(shelf: &Value) -> Option<String> {
    let candidates = [
        &shelf["playAllButton"]["buttonRenderer"]["navigationEndpoint"],
        &shelf["endpoint"],
        &shelf["title"]["runs"][0]["navigationEndpoint"],
    ];
    for ep in candidates {
        if let Some(pid) = ep["watchEndpoint"]["playlistId"]
            .as_str()
            .filter(|s| !s.is_empty())
        {
            return Some(if pid.starts_with("VL") {
                pid.to_owned()
            } else {
                format!("VL{pid}")
            });
        }
        if let Some(bid) = ep["browseEndpoint"]["browseId"]
            .as_str()
            .filter(|s| s.starts_with("VL") || s.starts_with("PL"))
        {
            return Some(if bid.starts_with("VL") {
                bid.to_owned()
            } else {
                format!("VL{bid}")
            });
        }
    }
    None
}

fn parse_channel_card_for_home(node: &Value) -> Option<ChannelHomeChannelCard> {
    let id = node["channelId"]
        .as_str()
        .or_else(|| node["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str())?
        .to_owned();
    if id.is_empty() {
        return None;
    }
    let title = text(&node["title"])
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| id.clone());
    let subscribers_text = text(&node["subscriberCountText"])
        .or_else(|| text(&node["videoCountText"]))
        .unwrap_or_default();
    let avatar_url = node["thumbnail"]["thumbnails"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(|t| t["url"].as_str())
        .map(normalize_url)
        .or_else(|| find_first_thumb_url(&node["thumbnail"]));
    Some(ChannelHomeChannelCard {
        id,
        title,
        subscribers_text,
        avatar_url,
    })
}

fn collect_channel_cards_for_home(node: &Value, out: &mut Vec<ChannelHomeChannelCard>, seen: &mut HashSet<String>) {
    match node {
        Value::Object(map) => {
            if let Some(gc) = map
                .get("gridChannelRenderer")
                .or_else(|| map.get("channelRenderer"))
            {
                if let Some(card) = parse_channel_card_for_home(gc) {
                    if seen.insert(card.id.clone()) {
                        out.push(card);
                    }
                }
                return;
            }
            for child in map.values() {
                collect_channel_cards_for_home(child, out, seen);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                collect_channel_cards_for_home(child, out, seen);
            }
        }
        _ => {}
    }
}

fn parse_featured_home_video(
    node: &Value,
    default_channel: &str,
    channel_id: &str,
    avatar_url: Option<&str>,
) -> Option<ChannelHomeFeatured> {
    let vid = node["videoId"]
        .as_str()
        .or_else(|| node["items"][0]["videoRenderer"]["videoId"].as_str())
        .filter(|s| s.len() == 11)
        .map(str::to_owned)?;
    let src = if node["videoId"].is_string() {
        node
    } else if node["items"][0]["videoRenderer"].is_object() {
        &node["items"][0]["videoRenderer"]
    } else {
        node
    };
    let title = text(&src["title"]).unwrap_or_else(|| vid.clone());
    let views_text = text(&src["viewCountText"])
        .or_else(|| text(&src["shortViewCountText"]))
        .unwrap_or_default();
    let published_text = text(&src["publishedTimeText"]).unwrap_or_default();
    let duration_text = text(&src["lengthText"]).unwrap_or_default();
    let description = text(&src["description"])
        .or_else(|| text(&src["descriptionSnippet"]))
        .unwrap_or_default();
    let thumbnail_url = find_first_thumb_url(&src["thumbnail"])
        .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg"));
    let video = VideoItem {
        id: vid,
        title,
        channel: text(&src["longBylineText"])
            .or_else(|| text(&src["shortBylineText"]))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default_channel.to_owned()),
        channel_id: Some(channel_id.to_owned()),
        channel_avatar_url: avatar_url.map(str::to_owned),
        views_text,
        published_text,
        duration_text,
        thumbnail_url,
        ..Default::default()
    };
    Some(ChannelHomeFeatured { video, description })
}

pub(super) fn collect_channel_home_sections(
    v: &Value,
    default_channel: &str,
    channel_id: &str,
    avatar_url: Option<&str>,
) -> Vec<ChannelHomeSection> {
    let Some(tabs) = v["contents"]["twoColumnBrowseResultsRenderer"]["tabs"].as_array() else {
        return Vec::new();
    };
    let Some(selected_tab) = tabs
        .iter()
        .filter_map(|t| t.get("tabRenderer"))
        .find(|tr| tr["selected"].as_bool().unwrap_or(false))
    else {
        return Vec::new();
    };

    let tab_title = selected_tab["title"].as_str().unwrap_or_default().trim();
    let is_non_home_tab = [
        "videos",
        "video",
        "shorts",
        "live",
        "playlists",
        "playlist",
        "podcasts",
        "releases",
        "posts",
        "postingan",
        "community",
        "komunitas",
        "membership",
        "store",
        "shop",
        "about",
    ]
    .iter()
    .any(|k| tab_title.eq_ignore_ascii_case(k));
    if is_non_home_tab {
        return Vec::new();
    }

    let Some(sec_list) =
        selected_tab["content"]["sectionListRenderer"]["contents"].as_array()
    else {
        return Vec::new();
    };

    let mut sections = Vec::new();
    for entry in sec_list {
        let Some(item_contents) = entry["itemSectionRenderer"]["contents"].as_array() else {
            continue;
        };
        for item in item_contents {
            if let Some(featured) = item
                .get("channelVideoPlayerRenderer")
                .or_else(|| item.get("channelFeaturedContentRenderer"))
            {
                if let Some(feat) =
                    parse_featured_home_video(featured, default_channel, channel_id, avatar_url)
                {
                    sections.push(ChannelHomeSection {
                        title: String::new(),
                        subtitle: String::new(),
                        kind: ChannelHomeSectionKind::Featured(feat),
                    });
                }
                continue;
            }

            if let Some(shelf) = item.get("shelfRenderer") {
                let title = text(&shelf["title"]).unwrap_or_default();
                let subtitle = text(&shelf["subtitle"]).unwrap_or_default();
                let play_all_playlist_id = extract_play_all_playlist_id(shelf);
                let content = &shelf["content"];

                let mut channels = Vec::new();
                let mut seen_ch = HashSet::new();
                collect_channel_cards_for_home(content, &mut channels, &mut seen_ch);
                if !channels.is_empty() {
                    sections.push(ChannelHomeSection {
                        title,
                        subtitle,
                        kind: ChannelHomeSectionKind::Channels { channels },
                    });
                    continue;
                }

                let posts = collect_community_posts(content, default_channel, avatar_url);
                if !posts.is_empty() {
                    sections.push(ChannelHomeSection {
                        title: if title.is_empty() {
                            "Posts".to_owned()
                        } else {
                            title
                        },
                        subtitle,
                        kind: ChannelHomeSectionKind::Posts { posts },
                    });
                    continue;
                }

                let mut videos = Vec::new();
                let mut seen_v = HashSet::new();
                collect_videos_with_channel_items(
                    content,
                    &mut videos,
                    &mut seen_v,
                    default_channel,
                    channel_id,
                );
                if !videos.is_empty() {
                    for vid in &mut videos {
                        if vid.channel_avatar_url.is_none() {
                            vid.channel_avatar_url = avatar_url.map(str::to_owned);
                        }
                    }
                    let is_shorts_shelf = title.to_ascii_lowercase().contains("short")
                        || videos.iter().all(|vid| vid.is_short());
                    let kind = if is_shorts_shelf {
                        ChannelHomeSectionKind::Shorts { items: videos }
                    } else {
                        ChannelHomeSectionKind::Videos {
                            items: videos,
                            play_all_playlist_id,
                        }
                    };
                    sections.push(ChannelHomeSection {
                        title,
                        subtitle,
                        kind,
                    });
                }
                continue;
            }

            if let Some(reel_shelf) = item
                .get("reelShelfRenderer")
                .or_else(|| item.get("richShelfRenderer"))
            {
                let is_reel = item.get("reelShelfRenderer").is_some();
                let title = text(&reel_shelf["title"]).unwrap_or_else(|| {
                    if is_reel {
                        "Shorts".to_owned()
                    } else {
                        String::new()
                    }
                });
                let subtitle = text(&reel_shelf["subtitle"]).unwrap_or_default();

                let posts = collect_community_posts(reel_shelf, default_channel, avatar_url);
                if !posts.is_empty() {
                    sections.push(ChannelHomeSection {
                        title: if title.is_empty() {
                            "Posts".to_owned()
                        } else {
                            title
                        },
                        subtitle,
                        kind: ChannelHomeSectionKind::Posts { posts },
                    });
                    continue;
                }

                let mut videos = Vec::new();
                let mut seen_v = HashSet::new();
                collect_videos_with_channel_items(
                    reel_shelf,
                    &mut videos,
                    &mut seen_v,
                    default_channel,
                    channel_id,
                );
                if !videos.is_empty() {
                    for vid in &mut videos {
                        if vid.channel_avatar_url.is_none() {
                            vid.channel_avatar_url = avatar_url.map(str::to_owned);
                        }
                    }
                    let is_shorts_shelf = is_reel
                        || title.to_ascii_lowercase().contains("short")
                        || videos.iter().all(|vid| vid.is_short());
                    let kind = if is_shorts_shelf {
                        ChannelHomeSectionKind::Shorts { items: videos }
                    } else {
                        ChannelHomeSectionKind::Videos {
                            items: videos,
                            play_all_playlist_id: extract_play_all_playlist_id(reel_shelf),
                        }
                    };
                    sections.push(ChannelHomeSection {
                        title,
                        subtitle,
                        kind,
                    });
                }
            }
        }
    }
    sections
}

pub(super) fn collect_community_posts(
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
