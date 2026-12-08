use std::time::Duration;

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::model::{SponsorCategory, SponsorSegment};

const API: &str = "https://sponsor.ajay.app/api/skipSegments";
const CATEGORIES: &str = r#"["sponsor","selfpromo","interaction","intro","outro","preview","filler","music_offtopic","poi_highlight"]"#;
const ACTION_TYPES: &str = r#"["skip","poi"]"#;
const DEARROW_API: &str = "https://sponsor.ajay.app/api/branding";
const DEARROW_THUMB_API: &str = "https://dearrow-thumb.ajay.app/api/v1/getThumbnail";
const RYD_API: &str = "https://returnyoutubedislikeapi.com/votes";

#[derive(Clone, Debug, Default)]
pub struct DeArrowBranding {
    pub title: Option<String>,
    pub thumbnail_url: Option<String>,
}

#[derive(serde::Deserialize)]
struct VideoEntry {
    #[serde(rename = "videoID")]
    video_id: String,
    segments: Vec<RawSegment>,
}

#[derive(serde::Deserialize)]
struct RawSegment {
    segment: [f64; 2],
    #[serde(rename = "actionType")]
    action: String,
    #[serde(default)]
    category: String,
    #[serde(rename = "videoDuration", default)]
    duration: f64,
}

fn map_category(raw: &str) -> Option<SponsorCategory> {
    match raw {
        "sponsor" => Some(SponsorCategory::Sponsor),
        "selfpromo" => Some(SponsorCategory::SelfPromo),
        "interaction" => Some(SponsorCategory::Interaction),
        "intro" => Some(SponsorCategory::Intro),
        "outro" => Some(SponsorCategory::Outro),
        "preview" => Some(SponsorCategory::Preview),
        "filler" => Some(SponsorCategory::Filler),
        "music_offtopic" => Some(SponsorCategory::MusicOfftopic),
        "poi_highlight" => Some(SponsorCategory::Highlight),
        _ => None,
    }
}

pub fn parse_skip_segments_response(video_id: &str, body: &str) -> anyhow::Result<Vec<SponsorSegment>> {
    let videos: Vec<VideoEntry> = serde_json::from_str(body)?;
    let mut out: Vec<SponsorSegment> = videos
        .into_iter()
        .filter(|v| v.video_id == video_id)
        .flat_map(|v| v.segments)
        .filter_map(|s| {
            let category = map_category(s.category.as_str())?;
            let is_poi = s.action == "poi" || category.is_poi();
            if is_poi {
                if !s.segment[0].is_finite() || s.segment[0] < 0.0 {
                    return None;
                }
                return Some(SponsorSegment {
                    start: s.segment[0],
                    end: s.segment[1].max(s.segment[0]),
                    video_duration: s.duration,
                    category: SponsorCategory::Highlight,
                    is_poi: true,
                });
            }
            if s.action != "skip"
                || !s.segment[0].is_finite()
                || !s.segment[1].is_finite()
                || s.segment[1] <= s.segment[0] + 0.5
            {
                return None;
            }
            Some(SponsorSegment {
                start: s.segment[0].max(0.0),
                end: s.segment[1],
                video_duration: s.duration,
                category,
                is_poi: false,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        a.start
            .total_cmp(&b.start)
            .then_with(|| a.end.total_cmp(&b.end))
    });
    // Deduplicate nearly identical segments returned for the same category
    out.dedup_by(|b, a| {
        a.category == b.category
            && a.is_poi == b.is_poi
            && (a.start - b.start).abs() < 0.25
            && (a.end - b.end).abs() < 0.25
    });
    Ok(out)
}

fn should_retry_status(status: reqwest::StatusCode) -> bool {
    status == reqwest::StatusCode::TOO_MANY_REQUESTS
        || status == reqwest::StatusCode::REQUEST_TIMEOUT
        || status.is_server_error()
}

pub async fn fetch_segments(
    http: &reqwest::Client,
    video_id: &str,
) -> anyhow::Result<Vec<SponsorSegment>> {
    let hash = Sha256::digest(video_id.as_bytes());
    let url = url::Url::parse_with_params(
        &format!("{API}/{:02x}{:02x}", hash[0], hash[1]),
        [("categories", CATEGORIES), ("actionTypes", ACTION_TYPES)],
    )?;

    let mut last_err: Option<anyhow::Error> = None;
    for (attempt, timeout_secs) in [6u64, 9u64].into_iter().enumerate() {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(350)).await;
        }
        match http
            .get(url.clone())
            .header(reqwest::header::ACCEPT, "application/json")
            .timeout(Duration::from_secs(timeout_secs))
            .send()
            .await
        {
            Ok(resp) => {
                let status = resp.status();
                if status == reqwest::StatusCode::NOT_FOUND {
                    return Ok(Vec::new());
                }
                if should_retry_status(status) && attempt == 0 {
                    last_err = Some(anyhow::anyhow!("SponsorBlock HTTP {status}"));
                    continue;
                }
                let body = resp.error_for_status()?.text().await?;
                return parse_skip_segments_response(video_id, &body);
            }
            Err(e) => {
                last_err = Some(e.into());
            }
        }
    }

    let err = last_err.unwrap_or_else(|| anyhow::anyhow!("SponsorBlock request failed"));
    log::warn!("sponsorblock fetch failed for {video_id}: {err}");
    Err(err)
}

pub fn clean_dearrow_title(raw: &str) -> String {
    let trimmed = raw.trim();
    if !trimmed.contains('>') {
        return trimmed.to_owned();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    let mut out = String::with_capacity(trimmed.len());
    for i in 0..chars.len() {
        if chars[i] == '>' {
            let prev_ok = i == 0
                || chars[i - 1].is_whitespace()
                || matches!(chars[i - 1], '(' | '[' | '"' | '\'' | '“' | '‘');
            let next_ok = chars
                .get(i + 1)
                .is_some_and(|c| c.is_alphanumeric());
            if prev_ok && next_ok {
                continue;
            }
        }
        out.push(chars[i]);
    }
    out
}

pub fn parse_dearrow_branding(video_id: &str, v: &Value) -> Option<DeArrowBranding> {
    let title = v["titles"].as_array().and_then(|arr| {
        let best = arr
            .iter()
            .filter(|t| {
                t["locked"].as_bool().unwrap_or(false) || t["votes"].as_i64().unwrap_or(0) >= 0
            })
            .max_by_key(|t| {
                (
                    t["locked"].as_bool().unwrap_or(false),
                    t["votes"].as_i64().unwrap_or(0),
                )
            })?;
        if best["original"].as_bool().unwrap_or(false) {
            return None;
        }
        best["title"]
            .as_str()
            .map(clean_dearrow_title)
            .filter(|s| !s.is_empty())
    });
    let thumbnail_url = v["thumbnails"].as_array().and_then(|arr| {
        let best = arr
            .iter()
            .filter(|t| {
                t["locked"].as_bool().unwrap_or(false) || t["votes"].as_i64().unwrap_or(0) >= 0
            })
            .max_by_key(|t| {
                (
                    t["locked"].as_bool().unwrap_or(false),
                    t["votes"].as_i64().unwrap_or(0),
                )
            })?;
        if best["original"].as_bool().unwrap_or(false) {
            return None;
        }
        let ts = best["timestamp"].as_f64().filter(|f| f.is_finite() && *f >= 0.0)?;
        Some(format!("{DEARROW_THUMB_API}?videoID={video_id}&time={ts:.2}"))
    });
    if title.is_none() && thumbnail_url.is_none() {
        None
    } else {
        Some(DeArrowBranding {
            title,
            thumbnail_url,
        })
    }
}

pub async fn fetch_dearrow(
    http: &reqwest::Client,
    video_id: &str,
) -> anyhow::Result<Option<DeArrowBranding>> {
    let url = url::Url::parse_with_params(DEARROW_API, [("videoID", video_id)])?;
    let mut last_err: Option<anyhow::Error> = None;
    for (attempt, timeout_secs) in [5u64, 8u64].into_iter().enumerate() {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(350)).await;
        }
        match http
            .get(url.clone())
            .header(reqwest::header::ACCEPT, "application/json")
            .timeout(Duration::from_secs(timeout_secs))
            .send()
            .await
        {
            Ok(resp) => {
                let status = resp.status();
                if status == reqwest::StatusCode::NOT_FOUND {
                    return Ok(None);
                }
                if should_retry_status(status) && attempt == 0 {
                    last_err = Some(anyhow::anyhow!("DeArrow HTTP {status}"));
                    continue;
                }
                let v: Value = resp.error_for_status()?.json().await?;
                return Ok(parse_dearrow_branding(video_id, &v));
            }
            Err(e) => {
                last_err = Some(e.into());
            }
        }
    }
    let err = last_err.unwrap_or_else(|| anyhow::anyhow!("DeArrow request failed"));
    log::warn!("dearrow fetch failed for {video_id}: {err}");
    Err(err)
}

pub fn format_compact_count(n: u64) -> String {
    if n >= 1_000_000 {
        let m = n as f64 / 1_000_000.0;
        if m >= 10.0 {
            format!("{}M", m.round() as u64)
        } else {
            format!("{m:.1}M").replace(".0M", "M")
        }
    } else if n >= 1_000 {
        let k = n as f64 / 1_000.0;
        if k >= 10.0 {
            format!("{}K", k.round() as u64)
        } else {
            format!("{k:.1}K").replace(".0K", "K")
        }
    } else {
        n.to_string()
    }
}

pub fn parse_ryd_dislikes(v: &Value) -> Option<String> {
    let n = v["dislikes"].as_u64().or_else(|| {
        v["dislikes"]
            .as_f64()
            .filter(|f| f.is_finite() && *f >= 0.0)
            .map(|f| f.round() as u64)
    })?;
    Some(format_compact_count(n))
}

pub async fn fetch_dislikes_count(http: &reqwest::Client, video_id: &str) -> Option<String> {
    let url = url::Url::parse_with_params(RYD_API, [("videoId", video_id)]).ok()?;
    for (attempt, timeout_secs) in [6u64, 9u64].into_iter().enumerate() {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
        match http
            .get(url.clone())
            .header(reqwest::header::ACCEPT, "application/json")
            .timeout(Duration::from_secs(timeout_secs))
            .send()
            .await
        {
            Ok(resp) => {
                let status = resp.status();
                if status == reqwest::StatusCode::NOT_FOUND {
                    return None;
                }
                if should_retry_status(status) && attempt == 0 {
                    continue;
                }
                if !status.is_success() {
                    log::warn!("ryd fetch returned HTTP {status} for {video_id}");
                    return None;
                }
                match resp.json::<Value>().await {
                    Ok(v) => return parse_ryd_dislikes(&v),
                    Err(e) => {
                        log::warn!("ryd json decode failed for {video_id}: {e}");
                        return None;
                    }
                }
            }
            Err(e) => {
                if attempt == 1 {
                    log::warn!("ryd fetch failed for {video_id}: {e}");
                }
            }
        }
    }
    None
}

pub async fn ping_sponsorblock(http: &reqwest::Client) -> Result<u128, String> {
    let started = std::time::Instant::now();
    match http
        .get("https://sponsor.ajay.app/api/status")
        .header(reqwest::header::ACCEPT, "application/json")
        .timeout(Duration::from_secs(5))
        .send()
        .await
    {
        Ok(resp) => {
            let status = resp.status();
            let ms = started.elapsed().as_millis();
            if status.is_success() {
                Ok(ms)
            } else {
                Err(format!("HTTP {status} ({ms} ms)"))
            }
        }
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        clean_dearrow_title, format_compact_count, parse_dearrow_branding, parse_ryd_dislikes,
        parse_skip_segments_response,
    };
    use crate::model::SponsorCategory;

    #[test]
    fn formats_compact_counts_and_parses_ryd() {
        assert_eq!(format_compact_count(0), "0");
        assert_eq!(format_compact_count(420), "420");
        assert_eq!(format_compact_count(1450), "1.4K");
        assert_eq!(format_compact_count(24_000), "24K");
        assert_eq!(format_compact_count(1_200_000), "1.2M");
        assert_eq!(
            parse_ryd_dislikes(&json!({ "dislikes": 12450 })).as_deref(),
            Some("12K")
        );
        assert_eq!(
            parse_ryd_dislikes(&json!({ "dislikes": 850.0 })).as_deref(),
            Some("850")
        );
    }

    #[test]
    fn parses_dearrow_branding_response() {
        let v = json!({
            "titles": [
                { "title": "OMG YOU WON'T BELIEVE THIS", "original": true, "votes": 0 },
                { "title": "How Rust Async Works", "original": false, "votes": 5, "locked": false }
            ],
            "thumbnails": [
                { "timestamp": 14.5, "original": false, "votes": 3 }
            ]
        });
        let b = parse_dearrow_branding("vid123", &v).unwrap();
        assert_eq!(b.title.as_deref(), Some("How Rust Async Works"));
        assert_eq!(
            b.thumbnail_url.as_deref(),
            Some("https://dearrow-thumb.ajay.app/api/v1/getThumbnail?videoID=vid123&time=14.50")
        );
    }

    #[test]
    fn dearrow_respects_original_winner_negative_votes_and_markers() {
        assert_eq!(
            clean_dearrow_title("How >macOS and (>iOS) compare: 10 > 5"),
            "How macOS and (iOS) compare: 10 > 5"
        );
        assert_eq!(clean_dearrow_title(">PS5 Pro Review"), "PS5 Pro Review");

        // When community votes original higher than replacement, keep original (None)
        let original_wins = json!({
            "titles": [
                { "title": "Original Title", "original": true, "votes": 8, "locked": false },
                { "title": "Alternative", "original": false, "votes": 2, "locked": false }
            ],
            "thumbnails": [
                { "original": true, "votes": 4, "locked": false },
                { "timestamp": 12.0, "original": false, "votes": 1, "locked": false }
            ]
        });
        assert!(parse_dearrow_branding("vidOrig", &original_wins).is_none());

        // Downvoted submissions are ignored; locked submissions still win and strip '>' markers
        let filtered = json!({
            "titles": [
                { "title": "Bad spam", "original": false, "votes": -3, "locked": false },
                { "title": "Testing >RTX 5090", "original": false, "votes": 0, "locked": true }
            ],
            "thumbnails": [
                { "timestamp": 5.0, "original": false, "votes": -2, "locked": false }
            ]
        });
        let b = parse_dearrow_branding("vidLock", &filtered).unwrap();
        assert_eq!(b.title.as_deref(), Some("Testing RTX 5090"));
        assert!(b.thumbnail_url.is_none());
    }

    #[test]
    fn parses_all_sponsorblock_categories_and_poi_highlights() {
        let payload = json!([
            {
                "videoID": "otherVid",
                "segments": [
                    { "segment": [0.0, 20.0], "actionType": "skip", "category": "sponsor", "videoDuration": 100.0 }
                ]
            },
            {
                "videoID": "targetVid",
                "segments": [
                    { "segment": [45.0, 45.0], "actionType": "poi", "category": "poi_highlight", "videoDuration": 300.0 },
                    { "segment": [10.0, 35.0], "actionType": "skip", "category": "sponsor", "videoDuration": 300.0 },
                    { "segment": [10.1, 35.1], "actionType": "skip", "category": "sponsor", "videoDuration": 300.0 },
                    { "segment": [120.0, 140.0], "actionType": "skip", "category": "filler", "videoDuration": 300.0 },
                    { "segment": [280.0, 299.0], "actionType": "skip", "category": "music_offtopic", "videoDuration": 300.0 },
                    { "segment": [50.0, 50.2], "actionType": "skip", "category": "intro", "videoDuration": 300.0 }
                ]
            }
        ])
        .to_string();

        let segs = parse_skip_segments_response("targetVid", &payload).unwrap();
        assert_eq!(segs.len(), 4);
        assert_eq!(segs[0].category, SponsorCategory::Sponsor);
        assert!(!segs[0].is_poi);
        assert_eq!(segs[1].category, SponsorCategory::Highlight);
        assert!(segs[1].is_poi);
        assert!((segs[1].start - 45.0).abs() < 0.01);
        assert_eq!(segs[2].category, SponsorCategory::Filler);
        assert_eq!(segs[3].category, SponsorCategory::MusicOfftopic);
        // Relaxed duration fit tolerates normal 6s container/re-encode mismatch
        assert!(segs[0].fits(306.0));
        // Still rejects completely mismatched video cuts
        assert!(!segs[0].fits(600.0));
    }
}
