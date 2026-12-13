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
