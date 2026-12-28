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
pub struct CommentPage {
    pub comments: Vec<CommentItem>,
    pub next_token: Option<String>,
    pub sort_options: Vec<(String, String)>,
    pub create_params: Option<String>,
    pub custom_emojis: Vec<LiveChatEmote>,
}

pub(super) fn find_nested_str<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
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

// Only mark a leading handle when YouTube attached a channel link to it.
fn linked_reply(content: &Value, body: &str) -> bool {
    let clean = body.trim_start_matches([' ', '\u{200b}', '\u{feff}']);
    if !clean.starts_with('@') || clean.starts_with("@@") {
        return false;
    }
    let offset = body[..body.len() - clean.len()].encode_utf16().count() as u64;
    if let Some(runs) = content["commandRuns"].as_array() {
        return runs.iter().any(|run| {
            run["startIndex"].as_u64().unwrap_or(0) <= offset
                && find_first_uc_browse_id(run).is_some()
        });
    }
    content["runs"].as_array()
        .and_then(|runs| runs.iter().find(|r| r["text"].as_str()
            .is_some_and(|t| !t.trim_matches([' ', '\u{200b}', '\u{feff}']).is_empty())))
        .is_some_and(|r| find_first_uc_browse_id(&r["navigationEndpoint"]).is_some())
}

fn comment_handle(endpoint: &Value, display: &str) -> Option<String> {
    let path = |key| find_nested_str(endpoint, key)
        .and_then(|url| url.strip_prefix('/').or_else(|| url.strip_prefix("https://www.youtube.com/")))
        .and_then(|path| path.split(['/', '?', '#']).next());
    [
        endpoint["handle"].as_str(),
        endpoint["channelHandle"].as_str(),
        path("canonicalBaseUrl"),
        path("url"),
        Some(display),
    ]
    .into_iter()
    .flatten()
    .find_map(|value| {
        let decoded = percent_encoding::percent_decode_str(value).decode_utf8().ok()?;
        let name = decoded.strip_prefix('@')?;
        (!name.is_empty() && !name.contains(['@', '/', '?', '#', '%']) && !name.contains(char::is_whitespace))
            .then(|| decoded.into_owned())
    })
}

pub(super) fn parse_comment_entry(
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
            has_reply_mention: linked_reply(&cr["contentText"], &body_txt),
            author_channel_id: find_first_uc_browse_id(&cr["authorEndpoint"]),
            author_handle: comment_handle(&cr["authorEndpoint"], &author),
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
        has_reply_mention: linked_reply(&payload["properties"]["content"], &body_txt),
        author_channel_id: payload["author"]["channelId"]
            .as_str()
            .filter(|id| id.starts_with("UC"))
            .map(str::to_owned)
            .or_else(|| find_first_uc_browse_id(&payload["author"])),
        author_handle: comment_handle(&payload["author"], &author),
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

pub(super) async fn fetch_comments_via_browse(
    http: &reqwest::Client,
    continuation: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> anyhow::Result<CommentPage> {
    let v = post_web(
        http,
        "browse",
        json!({ "continuation": continuation }),
        cfg,
        session,
    )
    .await?;
    Ok(parse_comments_page(&v))
}

#[allow(clippy::too_many_arguments)]
fn collect_comment_items_from_array(
    arr: &[Value],
    entity_map: &std::collections::HashMap<String, Value>,
    surface_map: &std::collections::HashMap<String, Value>,
    out: &mut Vec<CommentItem>,
    next_token: &mut Option<String>,
    sort_options: &mut Vec<(String, String)>,
    create_params: &mut Option<String>,
    custom_emojis: &mut Vec<LiveChatEmote>,
) {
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
                            mi["continuationEndpoint"]["continuationCommand"]["token"].as_str()
                        })
                        .map(str::to_owned);
                    if let (false, Some(tok)) = (label.is_empty(), tok) {
                        sort_options.push((label, tok));
                    }
                }
            }
            if create_params.is_none() {
                *create_params =
                    find_nested_str(header, "createCommentParams").map(str::to_owned);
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
                            if !custom_emojis.iter().any(|e| e.emoji_id == parsed.emoji_id) {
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
                    custom_emojis,
                );
            }
            continue;
        }
        // Search only the page-level pager. Threads have independent reply
        // continuations, and the header may contain sort commands.
        if let Some(pager) = entry.get("continuationItemRenderer") {
            if let Some(token) = find_continuation(pager).filter(|t| !t.trim().is_empty()) {
                *next_token = Some(token);
            }
            continue;
        }
        if let Some(item) = parse_comment_entry(entry, entity_map, surface_map) {
            out.push(item);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_inline_comment_sections(
    val: &Value,
    entity_map: &std::collections::HashMap<String, Value>,
    surface_map: &std::collections::HashMap<String, Value>,
    out: &mut Vec<CommentItem>,
    next_token: &mut Option<String>,
    sort_options: &mut Vec<(String, String)>,
    create_params: &mut Option<String>,
    custom_emojis: &mut Vec<LiveChatEmote>,
) {
    match val {
        Value::Object(map) => {
            if let Some(sec) = map.get("itemSectionRenderer").and_then(Value::as_object) {
                if let Some(arr) = sec.get("contents").and_then(Value::as_array) {
                    let has_post = arr.iter().any(|c| {
                        c.get("backstagePostThreadRenderer").is_some()
                            || c.get("backstagePostRenderer").is_some()
                    });
                    if !has_post {
                        collect_comment_items_from_array(
                            arr,
                            entity_map,
                            surface_map,
                            out,
                            next_token,
                            sort_options,
                            create_params,
                            custom_emojis,
                        );
                    }
                }
            }
            for child in map.values() {
                walk_inline_comment_sections(
                    child,
                    entity_map,
                    surface_map,
                    out,
                    next_token,
                    sort_options,
                    create_params,
                    custom_emojis,
                );
            }
        }
        Value::Array(arr) => {
            for child in arr {
                walk_inline_comment_sections(
                    child,
                    entity_map,
                    surface_map,
                    out,
                    next_token,
                    sort_options,
                    create_params,
                    custom_emojis,
                );
            }
        }
        _ => {}
    }
}

pub(super) fn parse_comments_page(v: &Value) -> CommentPage {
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

    for key in [
        "onResponseReceivedEndpoints",
        "onResponseReceivedActions",
        "onResponseReceivedCommands",
    ] {
        if let Some(eps) = v[key].as_array() {
            for ep in eps {
                let items = ep["reloadContinuationItemsCommand"]["continuationItems"]
                    .as_array()
                    .or_else(|| {
                        ep["appendContinuationItemsAction"]["continuationItems"].as_array()
                    });
                let Some(arr) = items else { continue };
                collect_comment_items_from_array(
                    arr,
                    &entity_map,
                    &surface_map,
                    &mut out,
                    &mut next_token,
                    &mut sort_options,
                    &mut create_params,
                    &mut custom_emojis,
                );
            }
        }
    }

    if out.is_empty() {
        let section = &v["continuationContents"]["itemSectionContinuation"];
        if let Some(items) = section["contents"].as_array() {
            collect_comment_items_from_array(
                items,
                &entity_map,
                &surface_map,
                &mut out,
                &mut next_token,
                &mut sort_options,
                &mut create_params,
                &mut custom_emojis,
            );
            next_token = next_token.or_else(|| find_next_continuation_data(&section["continuations"]));
        }
    }

    if out.is_empty() && v["contents"].is_object() {
        walk_inline_comment_sections(
            &v["contents"],
            &entity_map,
            &surface_map,
            &mut out,
            &mut next_token,
            &mut sort_options,
            &mut create_params,
            &mut custom_emojis,
        );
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
    match fetch_comments(http, continuation, cfg, session).await {
        Ok(page) if !page.comments.is_empty() => Ok((page.comments, page.next_token)),
        Ok(page) => match fetch_comments_via_browse(http, continuation, cfg, session).await {
            Ok(bp) if !bp.comments.is_empty() => Ok((bp.comments, bp.next_token)),
            _ => Ok((page.comments, page.next_token)),
        },
        Err(err) => match fetch_comments_via_browse(http, continuation, cfg, session).await {
            Ok(bp) if !bp.comments.is_empty() => Ok((bp.comments, bp.next_token)),
            _ => Err(err),
        },
    }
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

#[cfg(test)]
mod reply_tests {
    use super::*;

    #[test]
    fn only_linked_leading_handles_are_highlighted() {
        let link = json!({"browseEndpoint": {"browseId": "UCexample"}});
        let content = json!({"commandRuns": [{"startIndex": 0, "onTap": {"innertubeCommand": link}}]});
        assert!(linked_reply(&content, "@migi.gustian noway"));
        assert!(!linked_reply(&content, "@@migi.gustian noway"));
        assert!(!linked_reply(&json!({}), "@migi.gustian noway"));
        assert!(linked_reply(&json!({"runs": [{"text": "@abc", "navigationEndpoint": link}]}), "@abc hi"));
    }

    #[test]
    fn nested_reply_uses_author_endpoint_without_changing_display_name() {
        let entry = json!({"commentRenderer": {
            "authorText": {"simpleText": "Yan Gustian"},
            "authorEndpoint": {"browseEndpoint": {"canonicalBaseUrl": "/@iyanwo7579", "browseId": "UC01234567890123456789ab"}},
            "contentText": {"simpleText": "Hello"}
        }});
        let comment = parse_comment_entry(&entry, &HashMap::new(), &HashMap::new()).unwrap();
        assert_eq!(comment.author, "Yan Gustian");
        assert_eq!(
            comment.encode_reply_mention("@iyanwo7579 hai\nbang").as_deref(),
            Some("@UC01234567890123456789ab hai\nbang")
        );
        assert_eq!(comment.encode_reply_mention("@iyanwo75790 hi"), None);
        assert_eq!(comment.encode_reply_mention("hi @iyanwo7579"), None);
        assert_eq!(comment.encode_reply_mention("hi"), None);
        assert_eq!(comment.author_handle.as_deref(), Some("@iyanwo7579"));
    }

    #[test]
    fn entity_reply_decodes_handle_and_ignores_display_names() {
        let entry = json!({"commentViewModel": {"commentKey": "k"}});
        let entity = json!({
            "author": {"displayName": "User", "channelId": "UC01234567890123456789ab", "channelCommand": {
                "innertubeCommand": {"browseEndpoint": {"canonicalBaseUrl": "/@caf%C3%A9/videos"}}
            }},
            "properties": {"content": {"content": "Hello"}}
        });
        let entities = HashMap::from([("k".to_owned(), entity)]);
        let comment = parse_comment_entry(&entry, &entities, &HashMap::new()).unwrap();
        assert_eq!(comment.author_handle.as_deref(), Some("@café"));
        assert_eq!(comment.encode_reply_mention("@café 👋").as_deref(), Some("@UC01234567890123456789ab 👋"));
        assert_eq!(comment_handle(&Value::Null, "Yan Gustian"), None);
        assert_eq!(comment_handle(&Value::Null, "@abc").as_deref(), Some("@abc"));
    }
}
