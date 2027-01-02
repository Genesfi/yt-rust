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
use super::feeds::parse_privacy_token;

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
    let cont = find_continuation_item_token(&v).or_else(|| find_continuation(&v));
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

pub(super) fn parse_playlist_page_meta(v: &Value, browse_id: &str, signed_in: bool) -> PlaylistPageMeta {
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

pub(super) fn find_nested_bool(v: &Value, key: &str) -> Option<bool> {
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

pub(super) fn parse_add_to_playlist(v: &Value) -> Vec<PlaylistOption> {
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

fn extract_created_playlist_id(v: &Value) -> Option<String> {
    v["playlistId"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.strip_prefix("VL").unwrap_or(s).to_owned())
}

pub async fn create_playlist_with_id(
    http: &reqwest::Client,
    title: &str,
    description: Option<&str>,
    privacy: PlaylistPrivacy,
    video_ids: &[String],
    cfg: &WebConfig,
    session: &Session,
) -> anyhow::Result<Option<String>> {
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
    let resp = post_web(http, "playlist/create", body, cfg, Some(session)).await?;
    Ok(extract_created_playlist_id(&resp))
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
    create_playlist_with_id(http, title, description, privacy, video_ids, cfg, session).await?;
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

pub(super) fn parse_mix_queue_response(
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_created_playlist_id_cleanly() {
        assert_eq!(
            extract_created_playlist_id(&json!({ "playlistId": "PLabc123" })),
            Some("PLabc123".to_owned())
        );
        assert_eq!(
            extract_created_playlist_id(&json!({ "playlistId": "VLPLxyz789" })),
            Some("PLxyz789".to_owned())
        );
        assert_eq!(
            extract_created_playlist_id(&json!({ "playlistId": "  " })),
            None
        );
        assert_eq!(extract_created_playlist_id(&json!({})), None);
    }
}
