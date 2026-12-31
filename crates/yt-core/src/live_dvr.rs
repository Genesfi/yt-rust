use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde_json::Value;

/// Default maximum DVR window (24 hours) when YouTube reports `isLiveDvrEnabled: true`
/// without an explicit `maxDvrDurationSec` cap (matches SmartTube's `MAX_DURATION_MS`).
pub const DEFAULT_MAX_LIVE_DVR_SECS: u64 = 24 * 60 * 60;

/// Minimum segment duration clamp (0.5s) in microseconds to avoid division blow-ups.
const MIN_SEG_DUR_US: u64 = 500_000;
/// Maximum segment duration clamp (30s) in microseconds.
const MAX_SEG_DUR_US: u64 = 30 * 1_000_000;

/// A single live adaptive format (video or audio) from `streamingData.adaptiveFormats`.
#[derive(Clone, Debug)]
pub struct LiveDvrFormat {
    pub itag: u64,
    pub track_id: String,
    pub url: String,
    pub mime: String,
    pub base_mime: String,
    pub codecs: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate: u64,
    pub target_duration_sec: u32,
    pub max_dvr_duration_sec: u64,
    pub audio_track_id: Option<String>,
    pub audio_label: Option<String>,
    pub is_default: bool,
    pub audio_sample_rate: u32,
    pub is_drc: bool,
    pub is_vb: bool,
}

impl LiveDvrFormat {
    pub fn is_video(&self) -> bool {
        self.base_mime.starts_with("video/")
    }

    pub fn is_audio(&self) -> bool {
        self.base_mime.starts_with("audio/")
    }

    /// Approximate resolution tier for quality matching (handles ultrawide/cropped frames).
    pub fn quality_class(&self) -> u32 {
        let h = self.height;
        let w = self.width;
        if w >= 3500 || h >= 2000 {
            2160
        } else if w >= 2400 || h >= 1350 {
            1440
        } else if w >= 1800 || h >= 1000 {
            1080
        } else if w >= 1200 || h >= 680 {
            720
        } else if w >= 800 || h >= 440 {
            480
        } else if w >= 600 || h >= 320 {
            360
        } else if w >= 400 || h >= 220 {
            240
        } else if h > 0 {
            144
        } else {
            0
        }
    }
}

/// Extracted live DVR metadata attached to `WatchData` for live streams that expose
/// segment-addressed `adaptiveFormats` (`&sq=<N>`).
#[derive(Clone, Debug)]
pub struct LiveDvrInfo {
    pub is_dvr_enabled: bool,
    pub max_dvr_secs: u64,
    pub target_duration_sec: u32,
    pub video_formats: Vec<LiveDvrFormat>,
    pub audio_formats: Vec<LiveDvrFormat>,
    pub user_agent: String,
}

impl LiveDvrInfo {
    /// Picks a fast, low-bandwidth format URL for probing `X-Head-Seqnum` / `X-Head-Time-Millis`.
    pub fn probe_url(&self) -> Option<&str> {
        self.audio_formats
            .first()
            .or_else(|| self.video_formats.last())
            .map(|f| f.url.as_str())
    }

    /// Picks the best video track matching `max_height` (preferring H.264/avc1 for universal
    /// hardware/software decoding inside `libmpv` `/lcat/` streams).
    pub fn pick_video_track(&self, max_height: u32) -> Option<&LiveDvrFormat> {
        if self.video_formats.is_empty() {
            return None;
        }
        let target = if max_height == 0 { 1080 } else { max_height };
        let within: Vec<&LiveDvrFormat> = self
            .video_formats
            .iter()
            .filter(|f| f.quality_class() <= target)
            .collect();
        let pool: Vec<&LiveDvrFormat> = if within.is_empty() {
            self.video_formats.iter().collect()
        } else {
            within
        };
        let codec = crate::codec::PreferredCodec::current();
        let is_avc = |f: &LiveDvrFormat| f.codecs.starts_with("avc1");
        pool.into_iter().max_by(|a, b| {
            a.quality_class()
                .cmp(&b.quality_class())
                .then_with(|| a.fps.cmp(&b.fps))
                .then_with(|| codec.matches(&a.codecs).cmp(&codec.matches(&b.codecs)))
                .then_with(|| is_avc(a).cmp(&is_avc(b)))
                .then_with(|| a.bitrate.cmp(&b.bitrate))
        })
    }

    /// Picks an audio track matching an optional preferred track ID, falling back to the default
    /// (original) audio track.
    pub fn pick_audio_track(&self, preferred_track_id: Option<&str>) -> Option<&LiveDvrFormat> {
        if let Some(pref) = preferred_track_id.filter(|s| !s.is_empty()) {
            if let Some(found) = self
                .audio_formats
                .iter()
                .find(|a| a.audio_track_id.as_deref() == Some(pref) || a.track_id == pref)
            {
                return Some(found);
            }
        }
        self.audio_formats
            .iter()
            .find(|a| a.is_default && !a.is_drc && !a.is_vb)
            .or_else(|| self.audio_formats.first())
    }

    /// Appends a PO token query parameter to every live adaptive format URL.
    pub fn append_pot_param(&mut self, pot: &str) {
        if pot.is_empty() {
            return;
        }
        for f in self
            .video_formats
            .iter_mut()
            .chain(self.audio_formats.iter_mut())
        {
            if !f.url.contains("pot=") {
                let sep = if f.url.contains('?') { '&' } else { '?' };
                f.url.push(sep);
                f.url.push_str("pot=");
                f.url.push_str(pot);
            }
        }
    }

    /// Returns a map of `track_id -> LiveDvrFormat` for proxy lookups.
    pub fn track_map(&self) -> HashMap<String, LiveDvrFormat> {
        let mut map = HashMap::with_capacity(self.video_formats.len() + self.audio_formats.len());
        for f in self.video_formats.iter().chain(self.audio_formats.iter()) {
            map.insert(f.track_id.clone(), f.clone());
        }
        map
    }
}

/// Live head position probed from YouTube's `X-Head-Seqnum` / `X-Head-Time-Millis` headers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveDvrHead {
    pub head_sq: u64,
    pub head_time_ms: u64,
    pub walltime_ms: u64,
}

/// Computed dynamic DVR window boundaries aligned backwards from the server's live head
/// (matches SmartTube's `DashInfoBase` math to avoid drift on long 12h–24h streams).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiveDvrWindow {
    pub seg_dur_us: u64,
    pub start_sq: u64,
    pub head_sq: u64,
    pub start_time_us: u64,
    pub stream_dur_us: u64,
    pub total_secs: f64,
}

impl LiveDvrWindow {
    pub fn seg_dur_secs(&self) -> f64 {
        (self.seg_dur_us as f64) / 1_000_000.0
    }

    /// Converts a seek offset in `[0, total_secs]` (relative to `start_sq`) into a segment number.
    pub fn sq_for_offset_secs(&self, offset_secs: f64) -> u64 {
        let seg_secs = self.seg_dur_secs().max(0.5);
        let rel = (offset_secs.max(0.0) / seg_secs).floor() as u64;
        self.start_sq.saturating_add(rel).min(self.head_sq)
    }

    /// Converts a segment number into a seek offset in `[0, total_secs]` relative to `start_sq`.
    pub fn offset_secs_for_sq(&self, sq: u64) -> f64 {
        let rel = sq.saturating_sub(self.start_sq);
        (rel as f64) * self.seg_dur_secs()
    }
}

/// Returned when registering a live DVR session with `StreamProxy`.
#[derive(Clone, Debug)]
pub struct LiveDvrUrls {
    pub session_id: u64,
    pub mpd_url: String,
    pub window: LiveDvrWindow,
    pub selected_video_track_id: Option<String>,
    pub selected_audio_track_id: Option<String>,
    pub selected_video_lcat_url: Option<String>,
    pub selected_audio_lcat_url: Option<String>,
    pub initial_start_sq: u64,
}

/// Live DVR session state owned by `StreamProxy`.
pub struct LiveDvrSession {
    pub id: u64,
    pub tracks: parking_lot_or_std::RwLock<HashMap<String, LiveDvrFormat>>,
    pub video_formats: parking_lot_or_std::RwLock<Vec<LiveDvrFormat>>,
    pub audio_formats: parking_lot_or_std::RwLock<Vec<LiveDvrFormat>>,
    pub user_agent: parking_lot_or_std::RwLock<String>,
    pub target_duration_sec: u32,
    pub max_dvr_secs: u64,
    pub initial_head_sq: u64,
    pub initial_head_time_ms: u64,
    pub fixed_seg_dur_us: u64,
    pub observed_head_sq: AtomicU64,
    pub observed_head_time_ms: AtomicU64,
    pub created_at: Instant,
    pub cancelled: AtomicBool,
    pub forbidden: AtomicBool,
    pub consec_forbidden: std::sync::atomic::AtomicU32,
}

mod parking_lot_or_std {
    pub use std::sync::RwLock;
}

impl LiveDvrSession {
    pub fn new(id: u64, info: LiveDvrInfo, head: LiveDvrHead) -> Self {
        let tracks = info.track_map();
        let target_sec = info.target_duration_sec.max(1);
        let max_dvr = info.max_dvr_secs.max(3600);
        let fixed_seg_dur_us = compute_dvr_window(&head, target_sec, max_dvr)
            .map(|w| w.seg_dur_us)
            .unwrap_or_else(|| (target_sec as u64) * 1_000_000);
        Self {
            id,
            tracks: parking_lot_or_std::RwLock::new(tracks),
            video_formats: parking_lot_or_std::RwLock::new(info.video_formats),
            audio_formats: parking_lot_or_std::RwLock::new(info.audio_formats),
            user_agent: parking_lot_or_std::RwLock::new(info.user_agent),
            target_duration_sec: target_sec,
            max_dvr_secs: max_dvr,
            initial_head_sq: head.head_sq,
            initial_head_time_ms: head.head_time_ms,
            fixed_seg_dur_us,
            observed_head_sq: AtomicU64::new(head.head_sq),
            observed_head_time_ms: AtomicU64::new(head.head_time_ms),
            created_at: Instant::now(),
            cancelled: AtomicBool::new(false),
            forbidden: AtomicBool::new(false),
            consec_forbidden: std::sync::atomic::AtomicU32::new(0),
        }
    }

    pub fn update_observed_head(&self, head_sq: Option<u64>, head_time_ms: Option<u64>) {
        if let Some(sq) = head_sq.filter(|&v| v > 0) {
            self.observed_head_sq.fetch_max(sq, Ordering::AcqRel);
        }
        if let Some(tm) = head_time_ms.filter(|&v| v > 0) {
            self.observed_head_time_ms.fetch_max(tm, Ordering::AcqRel);
        }
    }

    pub fn current_window(&self) -> LiveDvrWindow {
        // Use fixed_seg_dur_us (computed once from initial head) and smooth wall-clock growth
        // so live_behind = total_secs - pos stays rock steady instead of oscillating 76 <-> 75.
        let seg_dur_us = self.fixed_seg_dur_us.clamp(MIN_SEG_DUR_US, MAX_SEG_DUR_US);
        let est_seg_secs = (seg_dur_us as f64) / 1_000_000.0;
        let elapsed_secs = self.created_at.elapsed().as_secs_f64();
        let wall_est_sq = self
            .initial_head_sq
            .saturating_add((elapsed_secs / est_seg_secs).floor() as u64);
        let obs_sq = self.observed_head_sq.load(Ordering::Acquire);
        let head_sq = obs_sq.max(wall_est_sq);
        let max_dvr_us = self.max_dvr_secs.max(3600).saturating_mul(1_000_000);
        let max_segments = (max_dvr_us / seg_dur_us).max(1);
        let start_sq = head_sq.saturating_sub(max_segments);
        let span_segments = head_sq.saturating_sub(start_sq);
        let stream_dur_us = head_sq.saturating_mul(seg_dur_us);
        let start_time_us = stream_dur_us.saturating_sub(span_segments.saturating_mul(seg_dur_us));
        let base_total_secs = (self
            .initial_head_sq
            .saturating_sub(self.initial_head_sq.saturating_sub(max_segments))
            .saturating_mul(seg_dur_us) as f64)
            / 1_000_000.0;
        let max_dvr_secs_f = self.max_dvr_secs.max(3600) as f64;
        let total_secs = (base_total_secs + elapsed_secs).min(max_dvr_secs_f);
        LiveDvrWindow {
            seg_dur_us,
            start_sq,
            head_sq,
            start_time_us,
            stream_dur_us,
            total_secs,
        }
    }

    pub fn update_info(&self, info: LiveDvrInfo) {
        let tracks = info.track_map();
        if let Ok(mut g) = self.tracks.write() {
            *g = tracks;
        }
        if let Ok(mut g) = self.video_formats.write() {
            *g = info.video_formats;
        }
        if let Ok(mut g) = self.audio_formats.write() {
            *g = info.audio_formats;
        }
        if !info.user_agent.is_empty() {
            if let Ok(mut g) = self.user_agent.write() {
                *g = info.user_agent;
            }
        }
        self.forbidden.store(false, Ordering::Release);
    }

    pub fn track_url_and_ua(&self, track_id: &str) -> Option<(String, String)> {
        let url = self.tracks.read().ok()?.get(track_id)?.url.clone();
        let ua = self.user_agent.read().ok()?.clone();
        Some((url, ua))
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

/// Parses `mimeType` like `"video/mp4; codecs=\"avc1.4d401f\""` into `("video/mp4", "avc1.4d401f")`.
fn split_mime_codecs(mime: &str) -> (String, String) {
    let base = mime
        .split(';')
        .next()
        .unwrap_or(mime)
        .trim()
        .to_ascii_lowercase();
    let codecs = mime
        .split(';')
        .skip(1)
        .find_map(|part| {
            let p = part.trim();
            let val = p
                .strip_prefix("codecs=")
                .or_else(|| p.strip_prefix("CODECS="))?;
            Some(val.trim().trim_matches('"').to_owned())
        })
        .unwrap_or_default();
    (base, codecs)
}

/// Extracts extended live DVR metadata from a YouTube `/player` JSON response.
/// Returns `None` if the stream is not live, DVR is disabled, or no segment-addressed MP4
/// adaptive formats with `targetDurationSec > 0` are present.
pub fn parse_live_dvr_info(player: &Value, ua: &str) -> Option<LiveDvrInfo> {
    let vd = &player["videoDetails"];
    let is_live =
        vd["isLiveContent"].as_bool().unwrap_or(false) && vd["isLive"].as_bool().unwrap_or(false);
    if !is_live {
        return None;
    }
    parse_segment_formats(player, ua)
}

pub(crate) fn parse_segment_formats(player: &Value, ua: &str) -> Option<LiveDvrInfo> {
    let vd = &player["videoDetails"];
    let is_dvr_enabled = vd["isLiveDvrEnabled"].as_bool().unwrap_or(true);
    if !is_dvr_enabled {
        return None;
    }
    let adaptive = player["streamingData"]["adaptiveFormats"].as_array()?;
    let mut video_formats = Vec::new();
    let mut audio_formats = Vec::new();
    let mut max_reported_dvr: u64 = 0;
    let mut default_target_sec: u32 = 0;

    for f in adaptive {
        if f["drmFamilies"].as_array().is_some_and(|a| !a.is_empty()) {
            continue;
        }
        let Some(url) = f["url"].as_str().filter(|u| !u.is_empty()) else {
            continue;
        };
        let Some(mime) = f["mimeType"].as_str() else {
            continue;
        };
        let target_duration_sec = f["targetDurationSec"]
            .as_u64()
            .or_else(|| f["targetDurationSec"].as_f64().map(|v| v.round() as u64))
            .unwrap_or(0) as u32;
        if target_duration_sec == 0 {
            continue;
        }
        let Some(itag) = f["itag"].as_u64() else {
            continue;
        };
        let (base_mime, codecs) = split_mime_codecs(mime);
        let is_video = base_mime == "video/mp4" || base_mime == "video/webm";
        let is_audio = base_mime == "audio/mp4" || base_mime == "audio/webm";
        if !is_video && !is_audio {
            continue;
        }
        let max_dvr_duration_sec = f["maxDvrDurationSec"]
            .as_u64()
            .or_else(|| f["maxDvrDurationSec"].as_f64().map(|v| v.round() as u64))
            .unwrap_or(0);
        if max_dvr_duration_sec > max_reported_dvr {
            max_reported_dvr = max_dvr_duration_sec;
        }
        if default_target_sec == 0 {
            default_target_sec = target_duration_sec;
        }
        let bitrate = f["bitrate"]
            .as_u64()
            .or_else(|| f["averageBitrate"].as_u64())
            .unwrap_or(0);

        if is_video {
            // Prefer MP4/fMP4 for consistent concatenation and Media3/mpv compatibility.
            if base_mime != "video/mp4" {
                continue;
            }
            let width = f["width"].as_u64().unwrap_or(0) as u32;
            let height = f["height"].as_u64().unwrap_or(0) as u32;
            if height == 0 {
                continue;
            }
            let fps = f["fps"].as_u64().unwrap_or(30) as u32;
            let track_id = format!("v_{itag}");
            video_formats.push(LiveDvrFormat {
                itag,
                track_id,
                url: url.to_owned(),
                mime: mime.to_owned(),
                base_mime,
                codecs,
                width,
                height,
                fps,
                bitrate,
                target_duration_sec,
                max_dvr_duration_sec,
                audio_track_id: None,
                audio_label: None,
                is_default: false,
                audio_sample_rate: 0,
                is_drc: false,
                is_vb: false,
            });
        } else if base_mime == "audio/mp4" {
            let at = &f["audioTrack"];
            let audio_track_id = at["id"].as_str().map(str::to_owned);
            let audio_label = at["displayName"].as_str().map(str::to_owned);
            let is_default = at["audioIsDefault"].as_bool().unwrap_or(false);
            let audio_sample_rate = f["audioSampleRate"]
                .as_str()
                .and_then(|s| s.parse::<u32>().ok())
                .or_else(|| f["audioSampleRate"].as_u64().map(|v| v as u32))
                .unwrap_or(44_100);
            let is_drc = f["isDrc"].as_bool().unwrap_or(false);
            let is_vb = f["isVb"].as_bool().unwrap_or(false);
            let xtags = f["xtags"].as_str().unwrap_or("");
            let track_id = if let Some(ref tid) = audio_track_id {
                let safe: String = tid
                    .chars()
                    .map(|c| {
                        if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                            c
                        } else {
                            '_'
                        }
                    })
                    .collect();
                format!("a_{itag}_{safe}")
            } else if !xtags.is_empty() {
                format!("a_{itag}_{}", audio_formats.len())
            } else {
                format!("a_{itag}")
            };
            audio_formats.push(LiveDvrFormat {
                itag,
                track_id,
                url: url.to_owned(),
                mime: mime.to_owned(),
                base_mime,
                codecs,
                width: 0,
                height: 0,
                fps: 0,
                bitrate,
                target_duration_sec,
                max_dvr_duration_sec,
                audio_track_id,
                audio_label,
                is_default,
                audio_sample_rate,
                is_drc,
                is_vb,
            });
        }
    }

    if video_formats.is_empty() || audio_formats.is_empty() {
        return None;
    }

    // Deduplicate video formats keeping best bitrate per (height, fps, codec_family).
    video_formats.sort_by(|a, b| {
        b.height
            .cmp(&a.height)
            .then_with(|| b.fps.cmp(&a.fps))
            .then_with(|| {
                let rank = |c: &str| {
                    if c.starts_with("avc1") {
                        3u8
                    } else if c.starts_with("vp09") || c.starts_with("vp9") {
                        2u8
                    } else {
                        1u8
                    }
                };
                rank(&b.codecs).cmp(&rank(&a.codecs))
            })
            .then_with(|| b.bitrate.cmp(&a.bitrate))
    });
    let mut dedup_v: Vec<LiveDvrFormat> = Vec::new();
    for f in video_formats {
        let fam = f.codecs.split('.').next().unwrap_or(&f.codecs);
        let dup = dedup_v.iter().any(|d| {
            d.height == f.height
                && d.fps == f.fps
                && d.codecs.split('.').next().unwrap_or(&d.codecs) == fam
        });
        if !dup {
            dedup_v.push(f);
        }
    }

    // Deduplicate audio tracks keeping highest bitrate clean (non-DRC, non-VB) track per language ID.
    audio_formats.sort_by(|a, b| {
        b.is_default
            .cmp(&a.is_default)
            .then_with(|| (!b.is_drc && !b.is_vb).cmp(&(!a.is_drc && !a.is_vb)))
            .then_with(|| b.bitrate.cmp(&a.bitrate))
    });
    let mut dedup_a: Vec<LiveDvrFormat> = Vec::new();
    for a in audio_formats {
        let dup = dedup_a.iter().any(|d| d.audio_track_id == a.audio_track_id);
        if !dup {
            dedup_a.push(a);
        }
    }

    // Respect YouTube's explicit maxDvrDurationSec if > 0 (clamped to 24h), otherwise default to 24h
    // when isLiveDvrEnabled is true. If YouTube explicitly sets <= 3600s, skip extended DVR so we
    // keep native HLS low-latency path.
    let max_dvr_secs = if max_reported_dvr > 0 {
        if max_reported_dvr <= 3600 {
            return None;
        }
        max_reported_dvr.min(DEFAULT_MAX_LIVE_DVR_SECS)
    } else {
        DEFAULT_MAX_LIVE_DVR_SECS
    };

    Some(LiveDvrInfo {
        is_dvr_enabled,
        max_dvr_secs,
        target_duration_sec: default_target_sec.max(1),
        video_formats: dedup_v,
        audio_formats: dedup_a,
        user_agent: ua.to_owned(),
    })
}

/// Parses `X-Head-Seqnum` (or `X-Sequence-Num`), `X-Head-Time-Millis`, and `X-Walltime-Ms`
/// from HTTP response headers.
pub fn parse_live_head_headers(headers: &reqwest::header::HeaderMap) -> Option<LiveDvrHead> {
    let parse_u64 = |name: &str| -> Option<u64> {
        headers
            .get(name)?
            .to_str()
            .ok()?
            .trim()
            .parse::<u64>()
            .ok()
    };
    let head_sq = parse_u64("x-head-seqnum").or_else(|| parse_u64("x-sequence-num"))?;
    let head_time_ms = parse_u64("x-head-time-millis").unwrap_or(0);
    let walltime_ms = parse_u64("x-walltime-ms").unwrap_or(0);
    Some(LiveDvrHead {
        head_sq,
        head_time_ms,
        walltime_ms,
    })
}

/// Probes the live stream's current head sequence number and duration using a lightweight `HEAD`
/// request (falls back to inspecting headers even on HTTP 500 per yt-dlp #18031, and to a 1-byte
/// `GET` if the server returns 405 Method Not Allowed).
pub async fn probe_live_dvr_head(
    http: &reqwest::Client,
    url: &str,
    ua: &str,
) -> Option<LiveDvrHead> {
    let mut req = http
        .head(url)
        .timeout(Duration::from_secs(5));
    if !ua.is_empty() {
        req = req.header("User-Agent", ua);
    }
    let resp = match req.send().await {
        Ok(r) => r,
        Err(_) => return None,
    };
    let status = resp.status().as_u16();
    if status == 401 || status == 403 || status == 404 {
        return None;
    }
    if let Some(head) = parse_live_head_headers(resp.headers()) {
        if head.head_sq > 0 {
            return Some(head);
        }
    }
    if status == 405 {
        let mut get_req = http
            .get(url)
            .header("Range", "bytes=0-0")
            .timeout(Duration::from_secs(5));
        if !ua.is_empty() {
            get_req = get_req.header("User-Agent", ua);
        }
        let get_resp = get_req.send().await.ok()?;
        let gstatus = get_resp.status().as_u16();
        if gstatus == 401 || gstatus == 403 || gstatus == 404 {
            return None;
        }
        let head = parse_live_head_headers(get_resp.headers())?;
        return (head.head_sq > 0).then_some(head);
    }
    None
}

/// Computes the seekable DVR window anchored backwards from the live head (`head_sq`) to prevent
/// cumulative rounding drift on 12h–24h streams (exact SmartTube `DashInfoBase` algorithm).
pub fn compute_dvr_window(
    head: &LiveDvrHead,
    target_dur_sec: u32,
    max_dvr_secs: u64,
) -> Option<LiveDvrWindow> {
    if head.head_sq == 0 {
        return None;
    }
    let seg_dur_us = if head.head_time_ms > 0 {
        let raw = ((head.head_time_ms as f64 / head.head_sq as f64) * 1000.0).round() as u64;
        raw.clamp(MIN_SEG_DUR_US, MAX_SEG_DUR_US)
    } else {
        (target_dur_sec.max(1) as u64)
            .saturating_mul(1_000_000)
            .clamp(MIN_SEG_DUR_US, MAX_SEG_DUR_US)
    };
    let max_dvr_us = max_dvr_secs.max(3600).saturating_mul(1_000_000);
    let max_segments = (max_dvr_us / seg_dur_us).max(1);
    let start_sq = head.head_sq.saturating_sub(max_segments);
    let span_segments = head.head_sq.saturating_sub(start_sq);
    let stream_dur_us = if head.head_time_ms > 0 {
        head.head_time_ms.saturating_mul(1000)
    } else {
        head.head_sq.saturating_mul(seg_dur_us)
    };
    let start_time_us = stream_dur_us.saturating_sub(span_segments.saturating_mul(seg_dur_us));
    let total_secs = (span_segments.saturating_mul(seg_dur_us) as f64) / 1_000_000.0;
    Some(LiveDvrWindow {
        seg_dur_us,
        start_sq,
        head_sq: head.head_sq,
        start_time_us,
        stream_dur_us,
        total_secs,
    })
}

/// Resolves the absolute DVR display position (in `[0, total_dvr_secs]`) from `mpv`'s `time-pos`.
/// Always measures elapsed playback relative to the recorded `anchor_mpv_pos` from the current
/// `/lcat/` stream load so arbitrary or drifted raw `tfdt` timestamps (even hours off on 24/7
/// streams) can never clamp to `total_dvr_secs` and falsely snap the UI back to `LIVE`.
pub fn resolve_dvr_display_pos_with_origin(
    mpv_time_pos: f64,
    seek_base_secs: f64,
    total_dvr_secs: f64,
    _start_time_secs: f64,
    anchor_mpv_pos: Option<f64>,
) -> f64 {
    let raw = match anchor_mpv_pos {
        Some(anchor) => seek_base_secs + (mpv_time_pos.max(0.0) - anchor).max(0.0),
        None => seek_base_secs,
    };
    if total_dvr_secs > 0.0 {
        raw.clamp(0.0, total_dvr_secs)
    } else {
        raw.max(0.0)
    }
}

pub fn resolve_dvr_display_pos(mpv_time_pos: f64, seek_base_secs: f64, total_dvr_secs: f64) -> f64 {
    let pos = mpv_time_pos.max(0.0);
    let raw = if seek_base_secs > 60.0 && pos + 60.0 < seek_base_secs {
        seek_base_secs + pos
    } else if pos <= 0.01 {
        seek_base_secs
    } else {
        pos
    };
    if total_dvr_secs > 0.0 {
        raw.clamp(0.0, total_dvr_secs)
    } else {
        raw.max(0.0)
    }
}

/// Stabilizes live / live-premiere seekbar `(position, duration)` against transient
/// playlist reloads and segment-boundary jitter.
/// - Preserves the last valid duration when the player briefly reports `<= 0` (avoiding
///   jumps between sliding-window duration and full premiere duration).
/// - Ignores minor sliding-window duration shrink (`<= 15 s`) and small backward position
///   jitter (`<= 5 s`) while still allowing intentional larger seeks.
pub fn stabilize_live_timeline(
    raw_pos: f64,
    raw_dur: f64,
    fallback_dur: f64,
    prev: Option<(f64, f64)>,
) -> (f64, f64) {
    let raw_pos = if raw_pos.is_finite() { raw_pos.max(0.0) } else { 0.0 };
    let raw_dur = if raw_dur.is_finite() && raw_dur > 0.0 { raw_dur } else { 0.0 };
    let fallback_dur = if fallback_dur.is_finite() && fallback_dur > 0.0 {
        fallback_dur
    } else {
        0.0
    };

    let dur = if raw_dur > 0.0 {
        match prev {
            Some((_, prev_dur)) if prev_dur > raw_dur && (prev_dur - raw_dur) <= 15.0 => prev_dur,
            _ => raw_dur,
        }
    } else if let Some((_, prev_dur)) = prev.filter(|(_, d)| *d > 0.0) {
        prev_dur
    } else {
        fallback_dur
    };

    let mut pos = match prev {
        Some((prev_pos, _)) if raw_pos < prev_pos && (prev_pos - raw_pos) <= 5.0 => prev_pos,
        _ => raw_pos,
    };
    if dur > 0.0 {
        pos = pos.clamp(0.0, dur);
    }
    (pos, dur)
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

/// Builds a dynamic MPEG-DASH MPD XML document pointing every segment to the local `StreamProxy`
/// endpoint `http://127.0.0.1:{port}/ls/{session_id}/{track_id}/$Number$`.
pub fn build_live_dash_mpd(
    port: u16,
    session_id: u64,
    window: &LiveDvrWindow,
    video_formats: &[LiveDvrFormat],
    audio_formats: &[LiveDvrFormat],
) -> String {
    let seg_dur_secs = (window.seg_dur_secs().round() as u64).max(1);
    let edge_margin_segs: u64 = if seg_dur_secs <= 1 {
        4
    } else if seg_dur_secs <= 3 {
        2
    } else {
        1
    };
    let safe_head_sq = window
        .head_sq
        .saturating_sub(edge_margin_segs)
        .max(window.start_sq);
    let repeat_count = safe_head_sq.saturating_sub(window.start_sq);
    let update_secs: u64 = if seg_dur_secs <= 2 { 4 } else { 10 };
    let delay_secs = (seg_dur_secs * 3).clamp(10, 20);
    let safe_total_secs = (repeat_count.saturating_add(1) as f64) * window.seg_dur_secs();
    let tsb_secs = (safe_total_secs.ceil() as u64).max(seg_dur_secs);

    let mut xml = String::with_capacity(2048);
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        xml,
        "<MPD xmlns=\"urn:mpeg:dash:schema:mpd:2011\" profiles=\"urn:mpeg:dash:profile:isoff-live:2011\" type=\"dynamic\" availabilityStartTime=\"1970-01-01T00:00:00Z\" minimumUpdatePeriod=\"PT{update_secs}S\" minBufferTime=\"PT4S\" timeShiftBufferDepth=\"PT{tsb_secs}S\" suggestedPresentationDelay=\"PT{delay_secs}S\">"
    );
    xml.push_str("  <Period id=\"0\" start=\"PT0S\">\n");

    if !video_formats.is_empty() {
        let max_w = video_formats.iter().map(|f| f.width).max().unwrap_or(1920);
        let max_h = video_formats.iter().map(|f| f.height).max().unwrap_or(1080);
        let max_fps = video_formats.iter().map(|f| f.fps).max().unwrap_or(30);
        let _ = writeln!(
            xml,
            "    <AdaptationSet id=\"0\" mimeType=\"video/mp4\" contentType=\"video\" maxWidth=\"{max_w}\" maxHeight=\"{max_h}\" maxFrameRate=\"{max_fps}\" segmentAlignment=\"true\">"
        );
        for f in video_formats {
            let codecs = xml_escape(&f.codecs);
            let tid = xml_escape(&f.track_id);
            let bw = f.bitrate.max(500_000);
            let fps = f.fps.max(1);
            let _ = writeln!(
                xml,
                "      <Representation id=\"{tid}\" codecs=\"{codecs}\" width=\"{}\" height=\"{}\" frameRate=\"{fps}\" bandwidth=\"{bw}\">",
                f.width, f.height
            );
            let _ = writeln!(
                xml,
                "        <SegmentTemplate timescale=\"1000000\" duration=\"{}\" startNumber=\"{}\" presentationTimeOffset=\"{}\" media=\"http://127.0.0.1:{port}/ls/{session_id}/{tid}/$Number$\">",
                window.seg_dur_us, window.start_sq, window.start_time_us
            );
            let _ = writeln!(
                xml,
                "          <SegmentTimeline><S t=\"{}\" d=\"{}\" r=\"{repeat_count}\"/></SegmentTimeline>",
                window.start_time_us, window.seg_dur_us
            );
            xml.push_str("        </SegmentTemplate>\n");
            xml.push_str("      </Representation>\n");
        }
        xml.push_str("    </AdaptationSet>\n");
    }

    // Group audio representations by language/track_id so ExoPlayer can switch languages cleanly.
    for (idx, a) in audio_formats.iter().enumerate() {
        let lang_attr = a
            .audio_track_id
            .as_deref()
            .and_then(|s| s.split('.').next())
            .filter(|s| !s.is_empty())
            .map(|l| format!(" lang=\"{}\"", xml_escape(l)))
            .unwrap_or_default();
        let label_attr = a
            .audio_label
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|l| format!(" label=\"{}\"", xml_escape(l)))
            .unwrap_or_default();
        let role = if a.is_default { "main" } else { "alternate" };
        let _ = writeln!(
            xml,
            "    <AdaptationSet id=\"{}\" mimeType=\"audio/mp4\" contentType=\"audio\"{lang_attr}{label_attr} segmentAlignment=\"true\">",
            idx + 1
        );
        let _ = writeln!(
            xml,
            "      <Role schemeIdUri=\"urn:mpeg:dash:role:2011\" value=\"{role}\"/>"
        );
        let codecs = xml_escape(&a.codecs);
        let tid = xml_escape(&a.track_id);
        let bw = a.bitrate.max(64_000);
        let sr = a.audio_sample_rate.max(8_000);
        let _ = writeln!(
            xml,
            "      <Representation id=\"{tid}\" codecs=\"{codecs}\" audioSamplingRate=\"{sr}\" bandwidth=\"{bw}\">"
        );
        let _ = writeln!(
            xml,
            "        <SegmentTemplate timescale=\"1000000\" duration=\"{}\" startNumber=\"{}\" presentationTimeOffset=\"{}\" media=\"http://127.0.0.1:{port}/ls/{session_id}/{tid}/$Number$\">",
            window.seg_dur_us, window.start_sq, window.start_time_us
        );
        let _ = writeln!(
            xml,
            "          <SegmentTimeline><S t=\"{}\" d=\"{}\" r=\"{repeat_count}\"/></SegmentTimeline>",
            window.start_time_us, window.seg_dur_us
        );
        xml.push_str("        </SegmentTemplate>\n");
        xml.push_str("      </Representation>\n");
        xml.push_str("    </AdaptationSet>\n");
    }

    xml.push_str("  </Period>\n");
    xml.push_str("</MPD>\n");
    xml
}

/// Strips top-level init/metadata MP4 boxes (`ftyp`, `styp`, `moov`, `sidx`, `emsg`, `free`) from
/// subsequent fMP4 live segments so they concatenate cleanly behind the first full segment in a
/// continuous `/lcat/` HTTP stream for `libmpv` (exact `ytarchive` approach).
pub fn strip_fmp4_init_boxes(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut pos = 0usize;
    while pos + 8 <= bytes.len() {
        let size32 = u32::from_be_bytes([
            bytes[pos],
            bytes[pos + 1],
            bytes[pos + 2],
            bytes[pos + 3],
        ]);
        let box_type = &bytes[pos + 4..pos + 8];
        let (box_len, header_len) = if size32 == 1 {
            if pos + 16 > bytes.len() {
                out.extend_from_slice(&bytes[pos..]);
                return out;
            }
            let ext = u64::from_be_bytes([
                bytes[pos + 8],
                bytes[pos + 9],
                bytes[pos + 10],
                bytes[pos + 11],
                bytes[pos + 12],
                bytes[pos + 13],
                bytes[pos + 14],
                bytes[pos + 15],
            ]);
            (ext as usize, 16usize)
        } else if size32 == 0 {
            (bytes.len() - pos, 8usize)
        } else {
            (size32 as usize, 8usize)
        };
        if box_len < header_len || pos.saturating_add(box_len) > bytes.len() {
            out.extend_from_slice(&bytes[pos..]);
            return out;
        }
        let drop_box = matches!(
            box_type,
            b"ftyp" | b"styp" | b"moov" | b"sidx" | b"emsg" | b"free"
        );
        if !drop_box {
            out.extend_from_slice(&bytes[pos..pos + box_len]);
        }
        pos += box_len;
    }
    if pos < bytes.len() {
        out.extend_from_slice(&bytes[pos..]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn make_box(fourcc: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let len = (8 + payload.len()) as u32;
        let mut b = Vec::with_capacity(len as usize);
        b.extend_from_slice(&len.to_be_bytes());
        b.extend_from_slice(fourcc);
        b.extend_from_slice(payload);
        b
    }

    fn make_ext_box(fourcc: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let len = (16 + payload.len()) as u64;
        let mut b = Vec::with_capacity(len as usize);
        b.extend_from_slice(&1u32.to_be_bytes());
        b.extend_from_slice(fourcc);
        b.extend_from_slice(&len.to_be_bytes());
        b.extend_from_slice(payload);
        b
    }

    #[test]
    fn strip_fmp4_removes_init_and_keeps_moof_mdat() {
        let mut seg = Vec::new();
        seg.extend_from_slice(&make_box(b"ftyp", b"dash0000"));
        seg.extend_from_slice(&make_box(b"styp", b"msdh"));
        seg.extend_from_slice(&make_box(b"moov", b"moov-data"));
        seg.extend_from_slice(&make_box(b"sidx", b"sidx-data"));
        seg.extend_from_slice(&make_box(b"emsg", b"emsg-data"));
        let moof = make_box(b"moof", b"mfhd-traf");
        let mdat = make_ext_box(b"mdat", b"video-bytes-here");
        seg.extend_from_slice(&moof);
        seg.extend_from_slice(&mdat);

        let stripped = strip_fmp4_init_boxes(&seg);
        let mut expected = Vec::new();
        expected.extend_from_slice(&moof);
        expected.extend_from_slice(&mdat);
        assert_eq!(stripped, expected);
    }

    #[test]
    fn strip_fmp4_handles_malformed_size_safely() {
        let mut bad = Vec::new();
        bad.extend_from_slice(&3u32.to_be_bytes());
        bad.extend_from_slice(b"moof");
        bad.extend_from_slice(b"abcd");
        assert_eq!(strip_fmp4_init_boxes(&bad), bad);
    }

    #[test]
    fn compute_dvr_window_12h_and_24h_math() {
        // 15-hour live stream with 2s segments -> head_sq = 27000, head_time_ms = 54_000_000
        let head = LiveDvrHead {
            head_sq: 27_000,
            head_time_ms: 54_000_000,
            walltime_ms: 0,
        };
        let w12 = compute_dvr_window(&head, 2, 12 * 3600).unwrap();
        assert_eq!(w12.seg_dur_us, 2_000_000);
        assert_eq!(w12.head_sq, 27_000);
        assert_eq!(w12.start_sq, 27_000 - 21_600);
        assert_eq!(w12.total_secs as u64, 12 * 3600);
        assert_eq!(w12.start_time_us, 3 * 3600 * 1_000_000);
        assert_eq!(w12.sq_for_offset_secs(0.0), 5_400);
        assert_eq!(w12.sq_for_offset_secs(6.0 * 3600.0), 16_200);
        assert_eq!(w12.sq_for_offset_secs(20.0 * 3600.0), 27_000);

        // 4-hour live stream under 24h cap -> rewinds all the way to sq 0
        let head4 = LiveDvrHead {
            head_sq: 7_200,
            head_time_ms: 14_400_000,
            walltime_ms: 0,
        };
        let w4 = compute_dvr_window(&head4, 2, 24 * 3600).unwrap();
        assert_eq!(w4.start_sq, 0);
        assert_eq!(w4.start_time_us, 0);
        assert_eq!(w4.total_secs as u64, 4 * 3600);
    }

    #[test]
    fn compute_dvr_window_avoids_drift_from_head_time_millis() {
        // Slightly non-integer average segment duration (e.g. 5.002s)
        let head = LiveDvrHead {
            head_sq: 8_640,
            head_time_ms: 43_217_280,
            walltime_ms: 0,
        };
        let w = compute_dvr_window(&head, 5, 24 * 3600).unwrap();
        assert_eq!(w.seg_dur_us, 5_002_000);
        assert_eq!(w.start_sq, 0);
        assert_eq!(w.head_sq, 8_640);
        assert!(w.start_time_us <= w.stream_dur_us);
    }

    #[test]
    fn parse_live_dvr_info_extracts_adaptive_formats() {
        let player = json!({
            "videoDetails": {
                "isLiveContent": true,
                "isLive": true,
                "isLiveDvrEnabled": true
            },
            "streamingData": {
                "adaptiveFormats": [
                    {
                        "itag": 299,
                        "url": "https://example.com/v299?live=1",
                        "mimeType": "video/mp4; codecs=\"avc1.64002a\"",
                        "width": 1920,
                        "height": 1080,
                        "fps": 60,
                        "bitrate": 5000000,
                        "targetDurationSec": 2,
                        "maxDvrDurationSec": 43200
                    },
                    {
                        "itag": 136,
                        "url": "https://example.com/v136?live=1",
                        "mimeType": "video/mp4; codecs=\"avc1.4d401f\"",
                        "width": 1280,
                        "height": 720,
                        "fps": 30,
                        "bitrate": 2200000,
                        "targetDurationSec": 2,
                        "maxDvrDurationSec": 43200
                    },
                    {
                        "itag": 140,
                        "url": "https://example.com/a140?live=1",
                        "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                        "bitrate": 128000,
                        "audioSampleRate": "44100",
                        "targetDurationSec": 2,
                        "maxDvrDurationSec": 43200,
                        "audioTrack": {
                            "id": "en.4",
                            "displayName": "English",
                            "audioIsDefault": true
                        }
                    }
                ]
            }
        });
        let info = parse_live_dvr_info(&player, "TestUA").unwrap();
        assert!(info.is_dvr_enabled);
        assert_eq!(info.max_dvr_secs, 43_200);
        assert_eq!(info.video_formats.len(), 2);
        assert_eq!(info.audio_formats.len(), 1);
        assert_eq!(info.pick_video_track(720).unwrap().itag, 136);
        assert_eq!(info.pick_video_track(1080).unwrap().itag, 299);
        assert_eq!(info.pick_audio_track(None).unwrap().itag, 140);
    }

    #[test]
    fn parse_live_dvr_info_defaults_24h_when_max_dvr_omitted() {
        let player = json!({
            "videoDetails": {
                "isLiveContent": true,
                "isLive": true,
                "isLiveDvrEnabled": true
            },
            "streamingData": {
                "adaptiveFormats": [
                    {
                        "itag": 137,
                        "url": "https://example.com/v137",
                        "mimeType": "video/mp4; codecs=\"avc1.640028\"",
                        "width": 1920,
                        "height": 1080,
                        "fps": 30,
                        "bitrate": 3500000,
                        "targetDurationSec": 5
                    },
                    {
                        "itag": 140,
                        "url": "https://example.com/a140",
                        "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                        "bitrate": 128000,
                        "targetDurationSec": 5
                    }
                ]
            }
        });
        let info = parse_live_dvr_info(&player, "UA").unwrap();
        assert_eq!(info.max_dvr_secs, 24 * 3600);
    }

    #[test]
    fn build_live_dash_mpd_is_valid_dynamic_xml() {
        let info = parse_live_dvr_info(
            &json!({
                "videoDetails": { "isLiveContent": true, "isLive": true, "isLiveDvrEnabled": true },
                "streamingData": {
                    "adaptiveFormats": [
                        {
                            "itag": 137,
                            "url": "https://example.com/v?a=1&b=2",
                            "mimeType": "video/mp4; codecs=\"avc1.640028\"",
                            "width": 1920, "height": 1080, "fps": 30, "bitrate": 4000000,
                            "targetDurationSec": 2, "maxDvrDurationSec": 43200
                        },
                        {
                            "itag": 140,
                            "url": "https://example.com/a?x=1&y=2",
                            "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                            "bitrate": 128000, "audioSampleRate": "44100",
                            "targetDurationSec": 2, "maxDvrDurationSec": 43200,
                            "audioTrack": { "id": "id.4", "displayName": "Indonesian & EN", "audioIsDefault": true }
                        }
                    ]
                }
            }),
            "UA",
        )
        .unwrap();
        let w = compute_dvr_window(
            &LiveDvrHead {
                head_sq: 7200,
                head_time_ms: 14_400_000,
                walltime_ms: 0,
            },
            2,
            43_200,
        )
        .unwrap();
        let xml = build_live_dash_mpd(54321, 7, &w, &info.video_formats, &info.audio_formats);
        assert!(xml.contains("type=\"dynamic\""));
        assert!(xml.contains("minimumUpdatePeriod=\"PT4S\""));
        assert!(xml.contains("suggestedPresentationDelay=\"PT10S\""));
        assert!(xml.contains("timeShiftBufferDepth=\"PT14398S\""));
        assert!(xml.contains("http://127.0.0.1:54321/ls/7/v_137/$Number$"));
        assert!(xml.contains("http://127.0.0.1:54321/ls/7/a_140_id_4/$Number$"));
        assert!(xml.contains("Indonesian &amp; EN"));
        assert!(xml.contains("r=\"7198\""));
    }

    #[test]
    fn resolve_dvr_display_pos_handles_zero_and_tfdt() {
        // FFmpeg zeroed PTS after seek to 3h
        assert_eq!(resolve_dvr_display_pos(12.5, 10_800.0, 14_400.0), 10_812.5);
        // FFmpeg preserved absolute tfdt timestamp
        assert_eq!(resolve_dvr_display_pos(10_812.5, 10_800.0, 14_400.0), 10_812.5);
        // Clamped to total DVR window
        assert_eq!(resolve_dvr_display_pos(20_000.0, 10_800.0, 14_400.0), 14_400.0);
        // Near start (sq = 0)
        assert_eq!(resolve_dvr_display_pos(45.0, 0.0, 14_400.0), 45.0);
        // 24/7 lofi stream with drifted raw tfdt (e.g. 50h drift on a 129-day-old stream!):
        // Before anchor is captured, stays cleanly at seek_base_secs (never clamps to 43_200!).
        assert_eq!(
            resolve_dvr_display_pos_with_origin(11_191_055.0, 445.0, 43_200.0, 11_136_055.0, None),
            445.0
        );
        // Once anchor is captured at 11_191_055.0, tracks exact elapsed playback (445 + 12.5).
        assert_eq!(
            resolve_dvr_display_pos_with_origin(
                11_191_067.5,
                445.0,
                43_200.0,
                11_136_055.0,
                Some(11_191_055.0)
            ),
            457.5
        );
        // Anchored relative PTS when FFmpeg uses an arbitrary offset
        assert_eq!(
            resolve_dvr_display_pos_with_origin(1015.0, 3_600.0, 43_200.0, 0.0, Some(1000.0)),
            3_615.0
        );
    }

    #[test]
    fn stabilize_live_timeline_smooths_jitter_and_allows_seeks() {
        // Initial sample with valid sliding window duration.
        assert_eq!(stabilize_live_timeline(120.0, 180.0, 1440.0, None), (120.0, 180.0));
        // Momentary duration drop to 0 keeps previous duration instead of jumping to watch_dur (1440).
        assert_eq!(
            stabilize_live_timeline(121.0, 0.0, 1440.0, Some((120.0, 180.0))),
            (121.0, 180.0)
        );
        // Minor window shrink (<= 15 s) and small backward position jitter (<= 5 s) are suppressed.
        assert_eq!(
            stabilize_live_timeline(118.2, 170.0, 1440.0, Some((121.0, 180.0))),
            (121.0, 180.0)
        );
        // Intentional backward seek (> 5 s) updates immediately.
        assert_eq!(
            stabilize_live_timeline(60.0, 180.0, 1440.0, Some((121.0, 180.0))),
            (60.0, 180.0)
        );
        // Position past duration clamps cleanly inside [0, dur].
        assert_eq!(
            stabilize_live_timeline(250.0, 180.0, 1440.0, Some((121.0, 180.0))),
            (180.0, 180.0)
        );
    }
}
