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
pub(super) fn find_transcript_params(next: &Value) -> Option<String> {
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

pub(super) fn parse_vtt_timestamp(tok: &str) -> Option<f64> {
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

pub(super) fn strip_vtt_tags(line: &str) -> String {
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
        if let Some(prev) = cues.last_mut() {
            if prev.text == text && (start - prev.start_secs).abs() < 0.5 {
                prev.end_secs = prev.end_secs.max(end);
                continue;
            }
            // YouTube auto-captions emit rolling 2-line updates at nearly the same timestamp:
            // merge extensions in-place and skip pure scrolled-up echo lines.
            if (start - prev.start_secs).abs() < 0.75 && text.starts_with(&prev.text) {
                prev.text = text;
                prev.end_secs = prev.end_secs.max(end);
                continue;
            }
            if start <= prev.end_secs + 0.5 && prev.text.ends_with(&text) {
                prev.end_secs = prev.end_secs.max(end);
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

pub(super) fn format_srt_time(secs: f64) -> String {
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
