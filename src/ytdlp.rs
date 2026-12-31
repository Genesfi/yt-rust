use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

pub const DL_CTRL_RUNNING: u8 = 0;
pub const DL_CTRL_PAUSED: u8 = 1;
pub const DL_CTRL_CANCELLED: u8 = 2;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DownloadProgress {
    pub percent: f32,
    pub speed: String,
    pub total_size: String,
    pub downloaded_size: String,
    pub eta: String,
    pub status: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadOptions {
    pub audio_only: bool,
    pub max_height: u32,
    pub embed_subs: bool,
    pub embed_thumbnail: bool,
}

impl Default for DownloadOptions {
    fn default() -> Self {
        Self {
            audio_only: false,
            max_height: 1080,
            embed_subs: false,
            embed_thumbnail: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DownloadFormatOption {
    pub height: u32,
    pub fps: u32,
    pub est_bytes: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct DownloadProbeInfo {
    pub title: Option<String>,
    pub duration_secs: f64,
    pub video_options: Vec<DownloadFormatOption>,
    pub audio_est_bytes: Option<u64>,
    pub audio_bitrate_kbps: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DownloadOutcome {
    Completed(PathBuf),
    Paused,
    Cancelled,
    Failed(String),
}

pub fn format_download_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Rough duration-based size estimate (used for playlist/batch items before per-video probing).
pub fn estimate_bytes_for_duration(
    duration_secs: f64,
    audio_only: bool,
    max_height: u32,
) -> Option<u64> {
    if duration_secs <= 0.0 || !duration_secs.is_finite() {
        return None;
    }
    let kbps: f64 = if audio_only {
        135.0
    } else if max_height >= 2160 {
        16_000.0
    } else if max_height >= 1440 {
        8_500.0
    } else if max_height >= 1080 {
        4_200.0
    } else if max_height >= 720 {
        2_200.0
    } else if max_height >= 480 {
        1_000.0
    } else if max_height >= 360 {
        550.0
    } else {
        300.0
    };
    Some(((kbps * 1000.0 / 8.0) * duration_secs) as u64)
}

/// Parse duration text like `"12:34"` or `"1:05:20"` into seconds.
pub fn parse_duration_text_secs(s: &str) -> f64 {
    let parts: Vec<f64> = s
        .trim()
        .split(':')
        .filter_map(|p| p.trim().parse::<f64>().ok())
        .collect();
    match parts.as_slice() {
        [m, sec] => m * 60.0 + sec,
        [h, m, sec] => h * 3600.0 + m * 60.0 + sec,
        _ => 0.0,
    }
}

fn build_probe_from_formats(
    title: Option<String>,
    duration_secs: f64,
    video_formats: &[VideoFormat],
    audio_tracks: &[AudioTrack],
    audio_content_length: u64,
) -> DownloadProbeInfo {
    let audio_bytes = audio_tracks
        .first()
        .map(|t| t.content_length)
        .filter(|&n| n > 0)
        .or((audio_content_length > 0).then_some(audio_content_length))
        .or_else(|| estimate_bytes_for_duration(duration_secs, true, 0));

    let audio_bitrate_kbps = if let (Some(bytes), true) = (audio_bytes, duration_secs > 1.0) {
        let kbps = ((bytes as f64 * 8.0) / duration_secs / 1000.0).round() as u32;
        (kbps >= 32 && kbps <= 512).then_some(kbps)
    } else {
        Some(128)
    };

    let mut by_tier: std::collections::BTreeMap<u32, &VideoFormat> = std::collections::BTreeMap::new();
    for f in video_formats {
        let tier = f.quality_class();
        if tier == 0 {
            continue;
        }
        let replace = match by_tier.get(&tier) {
            None => true,
            Some(prev) => {
                let score = |x: &VideoFormat| {
                    (
                        u8::from(!x.has_audio),
                        u8::from(x.content_length > 0),
                        x.fps,
                        x.bitrate,
                    )
                };
                score(f) > score(prev)
            }
        };
        if replace {
            by_tier.insert(tier, f);
        }
    }

    let mut video_options: Vec<DownloadFormatOption> = by_tier
        .into_iter()
        .rev()
        .map(|(tier, f)| {
            let v_bytes = if f.content_length > 0 {
                Some(f.content_length)
            } else if f.bitrate > 0 && duration_secs > 0.0 {
                Some(((f.bitrate as f64 / 8.0) * duration_secs) as u64)
            } else {
                estimate_bytes_for_duration(duration_secs, false, tier)
            };
            let est_bytes = match (v_bytes, f.has_audio, audio_bytes) {
                (Some(v), false, Some(a)) => Some(v.saturating_add(a)),
                (Some(v), _, _) => Some(v),
                (None, _, _) => estimate_bytes_for_duration(duration_secs, false, tier),
            };
            DownloadFormatOption {
                height: tier,
                fps: f.fps.max(30),
                est_bytes,
            }
        })
        .collect();
    video_options.sort_by(|a, b| b.height.cmp(&a.height));

    DownloadProbeInfo {
        title,
        duration_secs,
        video_options,
        audio_est_bytes: audio_bytes,
        audio_bitrate_kbps,
    }
}

pub fn build_download_probe_from_watch(
    _video_id: &str,
    data: &crate::model::WatchData,
) -> DownloadProbeInfo {
    let title = (!data.title.is_empty()).then(|| data.title.clone());
    build_probe_from_formats(
        title,
        data.duration_secs,
        &data.video_formats,
        &data.audio_tracks,
        data.audio_content_length,
    )
}

pub fn build_download_probe_from_ytdlp(
    _video_id: &str,
    streams: &YtdlpStreams,
) -> DownloadProbeInfo {
    build_probe_from_formats(
        streams.title.clone(),
        streams.duration_secs,
        &streams.video_formats,
        &streams.audio_tracks,
        streams.audio_content_length,
    )
}

fn clean_prog_field(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() || s == "N/A" || s == "NA" || s == "Unknown" {
        String::new()
    } else {
        s.to_owned()
    }
}

pub fn parse_progress_line(line: &str) -> Option<DownloadProgress> {
    let trimmed = line.trim();
    if let Some(rest) = trimmed.strip_prefix("DLPROG:") {
        let mut parts = rest.splitn(5, '|');
        let pct_str = parts.next().unwrap_or("").trim().trim_end_matches('%');
        let speed = clean_prog_field(parts.next().unwrap_or(""));
        let total_size = clean_prog_field(parts.next().unwrap_or(""));
        let downloaded_size = clean_prog_field(parts.next().unwrap_or(""));
        let eta = clean_prog_field(parts.next().unwrap_or(""));
        let percent = pct_str
            .parse::<f32>()
            .map(|p| (p / 100.0).clamp(0.0, 1.0))
            .unwrap_or(0.0);
        return Some(DownloadProgress {
            percent,
            speed,
            total_size,
            downloaded_size,
            eta,
            status: "Downloading...".to_owned(),
        });
    }
    if trimmed.starts_with("[EmbedSubtitle]") {
        return Some(DownloadProgress {
            percent: 1.0,
            status: "Embedding subtitles...".to_owned(),
            ..Default::default()
        });
    }
    if trimmed.starts_with("[EmbedThumbnail]") {
        return Some(DownloadProgress {
            percent: 1.0,
            status: "Embedding thumbnail...".to_owned(),
            ..Default::default()
        });
    }
    if trimmed.starts_with("[Merger]")
        || trimmed.starts_with("[ExtractAudio]")
        || trimmed.starts_with("[Fixup")
    {
        return Some(DownloadProgress {
            percent: 1.0,
            status: "Merging & finalizing...".to_owned(),
            ..Default::default()
        });
    }
    None
}

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::model::{AudioTrack, VideoFormat};

#[cfg(windows)]
const BIN: &str = "yt-dlp.exe";
#[cfg(not(windows))]
const BIN: &str = "yt-dlp";

#[cfg(all(windows, not(target_arch = "aarch64")))]
const ASSET: &str = "yt-dlp.exe";
#[cfg(all(windows, target_arch = "aarch64"))]
const ASSET: &str = "yt-dlp_arm64.exe";
#[cfg(target_os = "macos")]
const ASSET: &str = "yt-dlp_macos";
#[cfg(all(unix, not(target_os = "macos")))]
const ASSET: &str = "yt-dlp_linux";

const REPO: &str = "yt-dlp/yt-dlp";
const MAX_AGE: Duration = Duration::from_secs(7 * 24 * 3600);

#[cfg(windows)]
const QJS: &str = "qjs.exe";
#[cfg(not(windows))]
const QJS: &str = "qjs";
#[cfg(all(windows, target_arch = "x86"))]
const QJS_ASSET: &str = "qjs-windows-x86.exe";
#[cfg(all(windows, not(target_arch = "x86")))]
const QJS_ASSET: &str = "qjs-windows-x86_64.exe";
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const QJS_ASSET: &str = "qjs-darwin-arm64";
#[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
const QJS_ASSET: &str = "qjs-darwin-x86_64";
#[cfg(all(unix, not(target_os = "macos"), target_arch = "aarch64"))]
const QJS_ASSET: &str = "qjs-linux-aarch64";
#[cfg(all(unix, not(target_os = "macos"), not(target_arch = "aarch64")))]
const QJS_ASSET: &str = "qjs-linux-x86_64";
const QJS_REPO: &str = "quickjs-ng/quickjs";
const QJS_MAX_AGE: Duration = Duration::from_secs(30 * 24 * 3600);

// yt-dlp appends short_client_name to format_note in verbose mode. Only
// accept known suffixes. The URL's c=WEB alone cannot distinguish Safari.
fn split_client_note(note: &str) -> (&str, Option<&'static str>) {
    let (label, tag) = note.rsplit_once(',').unwrap_or(("", note));
    let name = match tag.trim() {
        "WEB-S" | "WEB_SAFARI" => "WEB_SAFARI",
        "WEB" => "WEB",
        "ANDR-V" | "ANDROID_VR" => "ANDROID_VR",
        "ANDR" | "ANDROID" => "ANDROID",
        "MWEB" => "MWEB",
        "TV" => "TV",
        "IOS" => "IOS",
        _ => return (note, None),
    };
    (label.trim_end(), Some(name))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct FormatOrigin {
    client: &'static str,
    itag: Option<u32>,
    protocol: &'static str,
}

// Some yt-dlp builds omit verbose notes. Read only allowlisted client
// names from the media URL. Safari and regular WEB share the same c=WEB.
fn media_client(raw: &str) -> Option<&'static str> {
    let url = url::Url::parse(raw).ok()?;
    let identify = |value: &str| match value {
        "WEB" => Some("WEB family"),
        "WEB_SAFARI" => Some("WEB_SAFARI"),
        "ANDROID_VR" => Some("ANDROID_VR"),
        "ANDROID" => Some("ANDROID"),
        "IOS" => Some("IOS"),
        "TVHTML5" => Some("TVHTML5"),
        "MWEB" => Some("MWEB"),
        _ => None,
    };
    if let Some((_, value)) = url.query_pairs().find(|(key, _)| key == "c") {
        return identify(&value);
    }
    let mut parts = url.path_segments()?;
    parts.find(|part| *part == "c")?;
    identify(parts.next()?)
}

impl FormatOrigin {
    fn from_format(f: &Value) -> Self {
        let (_, client) = split_client_note(f["format_note"].as_str().unwrap_or_default());
        let client = client.or_else(|| f["url"].as_str().and_then(media_client))
            .or_else(|| f["manifest_url"].as_str().and_then(media_client));
        let itag = f["format_id"].as_str()
            .and_then(|id| id.split('-').next()?.parse().ok());
        let protocol = match f["protocol"].as_str() {
            Some("m3u8" | "m3u8_native") => "HLS",
            Some("https") => "HTTPS",
            Some("http") => "HTTP",
            _ => "unknown",
        };
        Self { client: client.unwrap_or("unknown"), itag, protocol }
    }
}

#[derive(Default)]
pub(super) struct FormatOrigins(std::collections::HashMap<String, FormatOrigin>);

impl FormatOrigins {
    fn record(&mut self, f: &Value) {
        let Some(url) = f["url"].as_str().filter(|s| !s.is_empty()) else { return };
        let origin = FormatOrigin::from_format(f);
        self.0.entry(url.to_owned()).and_modify(|old| {
            if old.client != origin.client {
                old.client = "unknown";
            }
        }).or_insert(origin);
    }

    pub(super) fn selected(&self, video_id: &str, video: &str, audio: Option<&str>) -> String {
        let describe = |url: &str| {
            let Some(origin) = self.0.get(url) else { return ("unknown", "unknown".to_owned()) };
            let itag = origin.itag.map(|i| i.to_string()).unwrap_or_else(|| "?".to_owned());
            (origin.client, format!("{} itag={itag} {}", origin.client, origin.protocol))
        };
        let (v, video_detail) = describe(video);
        let (a, audio_detail) = audio.map(describe).unwrap_or(("none", "no separate track".to_owned()));
        log::info!("yt-dlp selected tracks for {video_id} video={video_detail} audio={audio_detail}");
        if audio.is_none() || a == v {
            format!("yt-dlp ({v})")
        } else {
            format!("yt-dlp (video {v}, audio {a})")
        }
    }
}

pub struct YtdlpStreams {
    pub(super) origins: FormatOrigins,
    pub video_url: String,
    pub video_content_length: u64,
    pub audio_url: Option<String>,
    pub audio_content_length: u64,
    pub hls_url: Option<String>,
    pub video_formats: Vec<VideoFormat>,
    pub audio_tracks: Vec<AudioTrack>,
    pub user_agent: Option<String>,
    pub title: Option<String>,
    pub channel: Option<String>,
    pub channel_id: Option<String>,
    pub description: String,
    pub duration_secs: f64,
    pub is_live: Option<bool>,
    pub source_label: String,
}

pub fn remove_leftover_cookies(data_dir: &Path) {
    let Ok(files) = std::fs::read_dir(data_dir) else {
        return;
    };
    for f in files.flatten() {
        let name = f.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("cookies-") && name.ends_with(".txt") {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

struct TempCookieJar {
    path: PathBuf,
}

impl TempCookieJar {
    fn create(data_dir: &Path, cookie: &str) -> anyhow::Result<Self> {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path = data_dir.join(format!("cookies-{nonce}.txt"));
        let mut txt = String::from("# Netscape HTTP Cookie File\n");
        for kv in cookie.split(';') {
            if let Some((k, v)) = kv.trim().split_once('=') {
                txt.push_str(&format!(
                    ".youtube.com\tTRUE\t/\tTRUE\t2147483647\t{k}\t{v}\n"
                ));
            }
        }
        std::fs::write(&path, txt)?;
        Ok(Self { path })
    }
}

impl Drop for TempCookieJar {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn find_existing(data_dir: &Path) -> Option<PathBuf> {
    let local = data_dir.join(BIN);
    if local.is_file() {
        return Some(local);
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            let cand = dir.join(BIN);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

async fn ensure_ytdlp(http: &reqwest::Client, data_dir: &Path) -> anyhow::Result<PathBuf> {
    if let Some(existing) = find_existing(data_dir) {
        let fresh = std::fs::metadata(&existing)
            .and_then(|m| m.modified())
            .is_ok_and(|t| SystemTime::now().duration_since(t).unwrap_or_default() < MAX_AGE);
        if fresh || existing != data_dir.join(BIN) {
            return Ok(existing);
        }
    }
    ensure_github_tool(http, data_dir, BIN, REPO, ASSET, MAX_AGE).await
}

async fn resolve_js_runtime(http: &reqwest::Client, data_dir: &Path) -> Option<String> {
    let exe = |name: &str| {
        if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.to_owned()
        }
    };
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            for name in ["node", "deno"] {
                let p = dir.join(exe(name));
                if p.is_file() {
                    return Some(format!("{name}:{}", p.display()));
                }
            }
        }
    }
    #[cfg(windows)]
    {
        let mut cands = vec![PathBuf::from(r"C:\Program Files\nodejs\node.exe")];
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            cands.push(PathBuf::from(local).join("Programs").join("nodejs").join("node.exe"));
        }
        for c in cands {
            if c.is_file() {
                return Some(format!("node:{}", c.display()));
            }
        }
    }
    match ensure_github_tool(http, data_dir, QJS, QJS_REPO, QJS_ASSET, QJS_MAX_AGE).await {
        Ok(p) => Some(format!("quickjs:{}", p.display())),
        Err(e) => {
            log::warn!("No Node/Deno found and QuickJS download failed: {e:#}");
            None
        }
    }
}

async fn ensure_github_tool(
    http: &reqwest::Client,
    data_dir: &Path,
    bin_name: &str,
    repo: &str,
    asset: &str,
    max_age: Duration,
) -> anyhow::Result<PathBuf> {
    let bin = data_dir.join(bin_name);
    let fresh = std::fs::metadata(&bin)
        .and_then(|m| m.modified())
        .is_ok_and(|t| SystemTime::now().duration_since(t).unwrap_or_default() < max_age);
    if fresh {
        return Ok(bin);
    }
    match fetch_release_asset(http, &bin, repo, asset).await {
        Ok(_tag) => Ok(bin),
        Err(e) if bin.is_file() => {
            log::warn!("{bin_name} update failed, keeping existing binary: {e:#}");
            Ok(bin)
        }
        Err(e) => Err(e),
    }
}

/// Force-downloads the latest `yt-dlp` release into `{data_dir}` and returns its version tag.
pub async fn update_ytdlp(http: &reqwest::Client, data_dir: &Path) -> anyhow::Result<String> {
    let dest = data_dir.join(BIN);
    let tag = fetch_release_asset(http, &dest, REPO, ASSET).await?;
    let _ = std::fs::write(data_dir.join("yt-dlp.version"), &tag);
    Ok(tag)
}

/// Returns a short display label for the currently installed `yt-dlp` binary.
pub fn installed_ytdlp_label(data_dir: &Path) -> String {
    if let Ok(v) = std::fs::read_to_string(data_dir.join("yt-dlp.version")) {
        let v = v.trim();
        if !v.is_empty() && data_dir.join(BIN).is_file() {
            return format!("v{v}");
        }
    }
    if data_dir.join(BIN).is_file() {
        "installed".to_owned()
    } else if find_existing(data_dir).is_some() {
        "system PATH".to_owned()
    } else {
        "auto-downloaded on demand".to_owned()
    }
}

async fn fetch_release_asset(
    http: &reqwest::Client,
    dest: &Path,
    repo: &str,
    asset_name: &str,
) -> anyhow::Result<String> {
    let release: Value = http
        .get(format!("https://api.github.com/repos/{repo}/releases/latest"))
        .header("User-Agent", "yt-rust")
        .timeout(Duration::from_secs(15))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let tag = release["tag_name"]
        .as_str()
        .unwrap_or("latest")
        .trim_start_matches('v')
        .to_owned();

    let asset = release["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"] == asset_name))
        .ok_or_else(|| anyhow::anyhow!("No {asset_name} found in {repo} release"))?;
    let url = asset["browser_download_url"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("Missing download URL for {asset_name}"))?;
    let expected_sha = asset["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .map(str::to_ascii_lowercase);

    log::info!("Downloading {asset_name}...");
    let bytes = http
        .get(url)
        .timeout(Duration::from_secs(120))
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;

    if let Some(want) = expected_sha {
        let got = format!("{:x}", Sha256::digest(&bytes));
        anyhow::ensure!(got == want, "{asset_name} SHA-256 mismatch: {got} != {want}");
    }

    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = dest.with_extension("part");
    std::fs::write(&tmp, &bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
    }
    std::fs::rename(&tmp, dest)?;
    Ok(tag)
}

const DEFAULT_STREAM_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36";

async fn probe_stream_ok(http: &reqwest::Client, url: &str, ua: Option<&str>) -> bool {
    if url.contains(".m3u8") || url.contains("/manifest/hls") {
        return true;
    }
    let sep = if url.contains('?') { '&' } else { '?' };
    let probe_url = if url.contains("range=") {
        url.to_owned()
    } else {
        format!("{url}{sep}range=0-1023")
    };
    let ua = ua.filter(|s| !s.trim().is_empty()).unwrap_or(DEFAULT_STREAM_UA);
    match crate::proxy::client_for_url(http, &probe_url)
        .get(&probe_url)
        .header("User-Agent", ua)
        .timeout(Duration::from_secs(4))
        .send()
        .await
    {
        Ok(resp) => resp.status().is_success(),
        Err(_) => true,
    }
}

async fn probe_streams_ok(http: &reqwest::Client, streams: &YtdlpStreams) -> bool {
    let ua = streams.user_agent.as_deref();
    match streams.audio_url.as_deref() {
        Some(a_url) => {
            let (v_ok, a_ok) = tokio::join!(
                probe_stream_ok(http, &streams.video_url, ua),
                probe_stream_ok(http, a_url, ua),
            );
            v_ok && a_ok
        }
        None => probe_stream_ok(http, &streams.video_url, ua).await,
    }
}

pub fn is_auth_required_error(stderr: &str) -> bool {
    let lc = stderr.to_ascii_lowercase();
    lc.contains("sign in to confirm")
        || lc.contains("confirm your age")
        || lc.contains("age-restricted")
        || lc.contains("members-only")
        || lc.contains("join this channel")
        || lc.contains("login_required")
        || lc.contains("private video")
        || lc.contains("requires payment")
}

pub fn needs_potoken_retry(err: &str) -> bool {
    let lc = err.to_ascii_lowercase();
    is_auth_required_error(err)
        || lc.contains("requested format is not available")
        || lc.contains("po token")
        || lc.contains("potoken")
        || lc.contains("403")
}

/// Fallback stream resolution using yt-dlp when InnerTube direct URLs fail.
/// When `prefer_cookies` is true (e.g. InnerTube already returned LOGIN_REQUIRED or PO tokens were
/// minted), passes session cookies immediately to avoid wasting ~10s on an anonymous bot-checked attempt.
pub async fn resolve_video(
    http: &reqwest::Client,
    data_dir: &Path,
    cookie: Option<&str>,
    video_id: &str,
    max_height: u32,
    po_token: Option<&crate::potoken::PoTokens>,
    visitor_data: Option<&str>,
    prefer_cookies: bool,
) -> anyhow::Result<YtdlpStreams> {
    static CACHED_TOOLS: std::sync::Mutex<Option<(PathBuf, Option<String>)>> =
        std::sync::Mutex::new(None);
    let cached = {
        let g = CACHED_TOOLS.lock().unwrap();
        g.as_ref().filter(|(b, _)| b.is_file()).cloned()
    };
    let (bin, runtime) = match cached {
        Some(pair) => pair,
        None => {
            let (bin_res, runtime) = tokio::join!(
                ensure_ytdlp(http, data_dir),
                resolve_js_runtime(http, data_dir),
            );
            let bin = bin_res?;
            *CACHED_TOOLS.lock().unwrap() = Some((bin.clone(), runtime.clone()));
            (bin, runtime)
        }
    };
    let cookie_owned = cookie.filter(|c| !c.trim().is_empty()).map(str::to_owned);
    let pot_owned = po_token.cloned();
    let vd_owned = visitor_data
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned);

    // Anonymous WebView PO tokens are bound to visitor_data; passing session cookies alongside
    // an anonymous web.gvs token triggers YouTube 403s, so keep PO-token attempts cookieless first.
    let use_cookie_first = prefer_cookies && cookie_owned.is_some();
    let mut used_cookie = use_cookie_first;
    let first_res = {
        let bin = bin.clone();
        let rt = runtime.clone();
        let dir = data_dir.to_owned();
        let vid = video_id.to_owned();
        let c_first = if use_cookie_first {
            cookie_owned.clone()
        } else {
            None
        };
        let pot = pot_owned.clone();
        let vd = vd_owned.clone();
        tokio::task::spawn_blocking(move || {
            run_ytdlp(
                &bin,
                rt.as_deref(),
                &dir,
                c_first.as_deref(),
                &vid,
                max_height,
                false,
                pot.as_ref(),
                vd.as_deref(),
            )
        })
        .await?
    };

    let mut streams = match first_res {
        Ok(s) => s,
        Err(first_err) => {
            let msg = format!("{first_err:#}");
            if !use_cookie_first && is_auth_required_error(&msg) {
                if let Some(ref c) = cookie_owned {
                    used_cookie = true;
                    let bin = bin.clone();
                    let rt = runtime.clone();
                    let dir = data_dir.to_owned();
                    let vid = video_id.to_owned();
                    let c = c.clone();
                    let pot = pot_owned.clone();
                    let vd = vd_owned.clone();
                    tokio::task::spawn_blocking(move || {
                        run_ytdlp(
                            &bin,
                            rt.as_deref(),
                            &dir,
                            Some(&c),
                            &vid,
                            max_height,
                            false,
                            pot.as_ref(),
                            vd.as_deref(),
                        )
                    })
                    .await??
                } else {
                    return Err(first_err);
                }
            } else {
                return Err(first_err);
            }
        }
    };

    // Whenever yt-dlp returns only <=360p (typically progressive itag 18 due to SABR or PO-token
    // caps) while higher quality was requested, try broader cookieless and cookie-backed client
    // sets before settling for SD.
    if should_retry_for_hd(&streams, max_height) {
        let candidates = build_hd_retry_candidates(
            prefer_cookies,
            used_cookie,
            pot_owned.is_some(),
            cookie_owned.as_deref(),
        );
        for (c_opt, client_override, label) in candidates {
            let bin_hd = bin.clone();
            let rt_hd = runtime.clone();
            let dir_hd = data_dir.to_owned();
            let vid_hd = video_id.to_owned();
            if let Ok(Ok(mut cand)) = tokio::task::spawn_blocking(move || {
                run_ytdlp_with_override(
                    &bin_hd,
                    rt_hd.as_deref(),
                    &dir_hd,
                    c_opt.as_deref(),
                    &vid_hd,
                    max_height,
                    client_override,
                    label,
                )
            })
            .await
            {
                if max_stream_height(&cand) > max_stream_height(&streams)
                    && probe_streams_ok(http, &cand).await
                {
                    log::info!(
                        "yt-dlp HD retry ({label}) upgraded {video_id} from {}p to {}p",
                        max_stream_height(&streams),
                        max_stream_height(&cand)
                    );
                    if cand.source_label.is_empty() {
                        cand.source_label = label.to_owned();
                    }
                    streams = cand;
                    if !should_retry_for_hd(&streams, max_height) {
                        break;
                    }
                }
            }
        }
    }

    if !probe_streams_ok(http, &streams).await {
        log::warn!(
            "yt-dlp primary stream for {video_id} failed preflight (HTTP 403); falling back to alt clients"
        );
        let mut alt_candidates: Vec<(Option<String>, Option<&'static str>, &'static str)> =
            Vec::new();
        if !prefer_cookies {
            alt_candidates.push((
                None,
                Some("youtube:player_client=android_vr,web_safari,tv"),
                "yt-dlp (android_vr/web_safari)",
            ));
        }
        if let Some(ref c) = cookie_owned {
            alt_candidates.push((
                Some(c.clone()),
                Some("youtube:player_client=web_safari,tv,mweb,web"),
                "yt-dlp (cookies: web_safari/tv)",
            ));
        }
        if alt_candidates.is_empty() {
            alt_candidates.push((
                None,
                Some("youtube:player_client=android_vr,web_safari,tv"),
                "yt-dlp (android_vr/web_safari)",
            ));
        }
        let mut best_alt: Option<YtdlpStreams> = None;
        for (c_opt, client_override, label) in alt_candidates {
            let bin_alt = bin.clone();
            let rt_alt = runtime.clone();
            let dir_alt = data_dir.to_owned();
            let vid_alt = video_id.to_owned();
            if let Ok(Ok(alt)) = tokio::task::spawn_blocking(move || {
                run_ytdlp_with_override(
                    &bin_alt,
                    rt_alt.as_deref(),
                    &dir_alt,
                    c_opt.as_deref(),
                    &vid_alt,
                    max_height,
                    client_override,
                    label,
                )
            })
            .await
            {
                if probe_streams_ok(http, &alt).await {
                    let alt_h = max_stream_height(&alt);
                    let replace = best_alt
                        .as_ref()
                        .is_none_or(|b| alt_h > max_stream_height(b));
                    if replace {
                        best_alt = Some(alt);
                    }
                    if best_alt
                        .as_ref()
                        .is_some_and(|b| !should_retry_for_hd(b, max_height))
                    {
                        break;
                    }
                }
            }
        }
        if let Some(alt) = best_alt {
            return Ok(alt);
        }
    }
    Ok(streams)
}

fn apply_js_runtime(cmd: &mut Command, runtime: Option<&str>) {
    cmd.args(["--js-runtimes", "node"]);
    if let Some(rt) = runtime.filter(|r| !r.starts_with("node") || r.contains(':')) {
        cmd.args(["--js-runtimes", rt]);
    }
}

fn invoke_ytdlp_json(
    bin: &Path,
    runtime: Option<&str>,
    cache_dir: &Path,
    jar_path: Option<&Path>,
    video_id: &str,
    selector: &str,
    extra_args: &[&str],
) -> anyhow::Result<std::process::Output> {
    let _ = std::fs::create_dir_all(cache_dir);
    let mut cmd = Command::new(bin);
    cmd.args(["--no-warnings", "--no-playlist", "--cache-dir"]);
    cmd.arg(cache_dir);
    if !crate::proxy::ipv4_disabled() {
        cmd.arg("--force-ipv4");
    }
    apply_js_runtime(&mut cmd, runtime);
    cmd.args(extra_args);
    // Only playback JSON needs per-format client tags. Keep debug output
    // out of app logs, since the command line may contain PO tokens.
    cmd.args(["--verbose", "-f", selector, "-j"]);
    if let Some(jar) = jar_path {
        cmd.arg("--cookies").arg(jar);
    }
    cmd.arg(format!("https://www.youtube.com/watch?v={video_id}"));

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    let started = std::time::Instant::now();
    let mut output = cmd.output()?;
    output.stderr = String::from_utf8_lossy(&output.stderr).lines()
        .filter(|line| line.starts_with("ERROR:"))
        .collect::<Vec<_>>().join("\n").into_bytes();
    log::info!(
        "yt-dlp process for {video_id} finished in {}ms (ok={})",
        started.elapsed().as_millis(),
        output.status.success()
    );
    Ok(output)
}

pub fn max_stream_height(streams: &YtdlpStreams) -> u32 {
    streams
        .video_formats
        .iter()
        .map(|f| f.height)
        .max()
        .unwrap_or(0)
}

fn should_retry_for_hd(streams: &YtdlpStreams, target_height: u32) -> bool {
    target_height > 360 && max_stream_height(streams) <= 360
}

fn build_hd_retry_candidates(
    strict_auth: bool,
    used_cookie: bool,
    had_pot: bool,
    cookie: Option<&str>,
) -> Vec<(Option<String>, Option<&'static str>, &'static str)> {
    let mut out = Vec::new();
    if !strict_auth {
        out.push((
            None,
            Some("youtube:player_client=android_vr,web_safari,tv"),
            "yt-dlp (android_vr/web_safari)",
        ));
        if used_cookie || had_pot {
            out.push((None, None, "yt-dlp (default)"));
        }
    }
    if let Some(c) = cookie {
        out.push((Some(c.to_owned()), None, "yt-dlp (cookies: default)"));
        out.push((
            Some(c.to_owned()),
            Some("youtube:player_client=tv,web_safari,web"),
            "yt-dlp (cookies: tv/web_safari)",
        ));
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn run_ytdlp_with_override(
    bin: &Path,
    runtime: Option<&str>,
    data_dir: &Path,
    cookie: Option<&str>,
    video_id: &str,
    max_height: u32,
    extractor_arg: Option<&str>,
    source_label: &str,
) -> anyhow::Result<YtdlpStreams> {
    let _jar = cookie
        .map(|c| TempCookieJar::create(data_dir, c))
        .transpose()?;
    let jar_path = _jar.as_ref().map(|j| j.path.as_path());
    let cache_dir = data_dir.join("ytdlp-cache");
    let hls_sel = format!(
        "bestvideo[height<={max_height}]+bestaudio[format_note*=original]/bestvideo[height<={max_height}]+bestaudio/best[height<={max_height}]/bestvideo[height<={max_height}][protocol^=m3u8]+bestaudio/best[height<={max_height}][protocol^=m3u8]/best"
    );
    let args: Vec<&str> = match extractor_arg {
        Some(arg) => vec!["--extractor-args", arg],
        None => Vec::new(),
    };
    let out = invoke_ytdlp_json(
        bin,
        runtime,
        &cache_dir,
        jar_path,
        video_id,
        &hls_sel,
        &args,
    )?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let msg = err
            .lines()
            .rfind(|l| l.contains("ERROR"))
            .unwrap_or("yt-dlp failed");
        anyhow::bail!("{}", msg.trim());
    }
    let v: Value = serde_json::from_slice(&out.stdout)?;
    let mut parsed = parse_ytdlp_streams(&v)?;
    parsed.source_label = source_label.to_owned();
    Ok(parsed)
}

#[allow(clippy::too_many_arguments)]
fn run_ytdlp(
    bin: &Path,
    runtime: Option<&str>,
    data_dir: &Path,
    cookie: Option<&str>,
    video_id: &str,
    max_height: u32,
    prefer_alt_clients: bool,
    po_token: Option<&crate::potoken::PoTokens>,
    visitor_data: Option<&str>,
) -> anyhow::Result<YtdlpStreams> {
    let _jar = cookie
        .map(|c| TempCookieJar::create(data_dir, c))
        .transpose()?;
    let jar_path = _jar.as_ref().map(|j| j.path.as_path());
    let cache_dir = data_dir.join("ytdlp-cache");
    let selector = format!(
        "bestvideo[height<={max_height}]+bestaudio[format_note*=original]/bestvideo[height<={max_height}]+bestaudio/best[height<={max_height}]/best"
    );
    let hls_sel = format!(
        "bestvideo[height<={max_height}]+bestaudio[format_note*=original]/bestvideo[height<={max_height}]+bestaudio/best[height<={max_height}]/bestvideo[height<={max_height}][protocol^=m3u8]+bestaudio/best[height<={max_height}][protocol^=m3u8]/best"
    );
    let pot_arg = (cookie.is_none()).then_some(po_token).flatten().map(|pot| {
        let mut s = String::from("youtube:player_client=web_safari,web,android_vr");
        if let Some(vd) = visitor_data.filter(|v| !v.is_empty()) {
            s.push_str(";visitor_data=");
            s.push_str(vd);
        }
        s.push_str(&format!(
            ";po_token=web.player+{},web.gvs+{},web_safari.player+{},web_safari.gvs+{}",
            pot.player, pot.stream, pot.player, pot.stream
        ));
        s
    });
    let mut source_label = if prefer_alt_clients {
        "yt-dlp (android_vr/web_safari)"
    } else if pot_arg.is_some() {
        "yt-dlp (web_safari/web/android_vr + PO)"
    } else if cookie.is_some() {
        "yt-dlp (cookies: web_safari/tv)"
    } else {
        "yt-dlp (default)"
    };
    let mut out = if prefer_alt_clients {
        invoke_ytdlp_json(
            bin,
            runtime,
            &cache_dir,
            jar_path,
            video_id,
            &hls_sel,
            &["--extractor-args", "youtube:player_client=android_vr,web_safari,tv"],
        )?
    } else if let Some(ref arg) = pot_arg {
        invoke_ytdlp_json(
            bin,
            runtime,
            &cache_dir,
            jar_path,
            video_id,
            &hls_sel,
            &["--extractor-args", arg],
        )?
    } else if cookie.is_some() {
        invoke_ytdlp_json(
            bin,
            runtime,
            &cache_dir,
            jar_path,
            video_id,
            &hls_sel,
            &["--extractor-args", "youtube:player_client=web_safari,tv,mweb,web"],
        )?
    } else {
        invoke_ytdlp_json(bin, runtime, &cache_dir, jar_path, video_id, &selector, &[])?
    };
    if !out.status.success() && !prefer_alt_clients {
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("Requested format is not available") {
            source_label = "yt-dlp (android_vr/web_safari)";
            out = invoke_ytdlp_json(
                bin,
                runtime,
                &cache_dir,
                jar_path,
                video_id,
                &hls_sel,
                &["--extractor-args", "youtube:player_client=android_vr,web_safari,tv"],
            )?;
        }
    }
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let msg = err
            .lines()
            .rfind(|l| l.contains("ERROR"))
            .unwrap_or("yt-dlp failed");
        if is_auth_required_error(&err) && cookie.is_none() {
            anyhow::bail!("Sign in to confirm: {}", msg.trim());
        }
        anyhow::bail!("{}", msg.trim());
    }

    let v: Value = serde_json::from_slice(&out.stdout)?;
    let mut parsed = parse_ytdlp_streams(&v)?;
    parsed.source_label = source_label.to_owned();
    Ok(parsed)
}

fn codec_mime(vcodec: &str) -> String {
    let lc = vcodec.to_ascii_lowercase();
    if lc.contains("av01") || lc.contains("av1") {
        "video/mp4; codecs=\"av01.0.08M.08\"".to_owned()
    } else if lc.contains("vp9") || lc.contains("vp09") {
        "video/webm; codecs=\"vp9\"".to_owned()
    } else if lc.contains("avc1") || lc.contains("h264") {
        "video/mp4; codecs=\"avc1.640028\"".to_owned()
    } else {
        format!("video/mp4; codecs=\"{vcodec}\"")
    }
}

fn ytdlp_codec_rank(mime: &str) -> u8 {
    if mime.contains("avc1") {
        3
    } else if mime.contains("vp9") || mime.contains("vp09") {
        2
    } else if mime.contains("av01") {
        1
    } else {
        0
    }
}

fn parse_ytdlp_streams(v: &Value) -> anyhow::Result<YtdlpStreams> {
    let title = v["title"].as_str().map(str::to_owned);
    let channel = v["uploader"]
        .as_str()
        .or_else(|| v["channel"].as_str())
        .map(str::to_owned);
    let channel_id = v["channel_id"]
        .as_str()
        .filter(|s| s.starts_with("UC"))
        .map(str::to_owned);
    let description = v["description"].as_str().unwrap_or_default().to_owned();
    let duration_secs = v["duration"].as_f64().unwrap_or(0.0);
    let is_live = v["is_live"]
        .as_bool()
        .or_else(|| match v["live_status"].as_str() {
            Some("is_live") => Some(true),
            Some("was_live") | Some("not_live") | Some("post_live") | Some("is_upcoming") => {
                Some(false)
            }
            _ => None,
        });

    let mut origins = FormatOrigins::default();
    let mut video_formats: Vec<(bool, VideoFormat)> = Vec::new();
    let mut audio_cands: Vec<(bool, bool, i64, bool, u64, String, AudioTrack)> = Vec::new();
    let mut best_hls_url: Option<String> = v["manifest_url"].as_str().map(str::to_owned);

    if let Some(formats) = v["formats"].as_array() {
        for f in formats {
            let protocol = f["protocol"].as_str().unwrap_or_default();
            let Some(url) = f["url"].as_str() else {
                continue;
            };
            let is_hls = protocol.contains("m3u8");
            if is_hls && best_hls_url.is_none() && f["vcodec"].as_str().is_some_and(|c| c != "none") {
                best_hls_url = Some(url.to_owned());
            }
            if protocol != "https" && protocol != "http" && !is_hls {
                continue;
            }
            origins.record(f);
            let vcodec = f["vcodec"].as_str().unwrap_or("none");
            let acodec = f["acodec"].as_str().unwrap_or("none");
            let content_length = f["filesize"]
                .as_u64()
                .or_else(|| f["filesize_approx"].as_u64())
                .unwrap_or(0);
            if !is_hls
                && content_length == 0
                && (url.contains("noclen=1")
                    || (url.contains("yt_live_broadcast") && url.contains("&live=1")))
            {
                continue;
            }

            if vcodec != "none" {
                let height = f["height"].as_u64().unwrap_or(0) as u32;
                if height == 0 {
                    continue;
                }
                let width = f["width"].as_u64().unwrap_or(0) as u32;
                let fps = f["fps"].as_f64().map_or(30, |x| x.round() as u32).max(1);
                let bitrate = f["tbr"]
                    .as_f64()
                    .or_else(|| f["vbr"].as_f64())
                    .map_or(0, |b| (b * 1000.0) as u64);
                let itag = f["format_id"]
                    .as_str()
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
                video_formats.push((
                    !is_hls,
                    VideoFormat {
                        itag,
                        url: url.to_owned(),
                        mime: codec_mime(vcodec),
                        width,
                        height,
                        fps,
                        bitrate,
                        content_length,
                        has_audio: acodec != "none",
                    },
                ));
            } else if acodec != "none" {
                let abr = f["abr"]
                    .as_f64()
                    .or_else(|| f["tbr"].as_f64())
                    .map_or(0, |b| (b * 1000.0) as u64);
                let lang = f["language"].as_str().unwrap_or_default();
                let (note, _) = split_client_note(f["format_note"].as_str().unwrap_or_default());
                let lc_note = note.to_ascii_lowercase();
                let lang_pref = f["language_preference"].as_i64().unwrap_or(0);
                let is_dubbed = lc_note.contains("dubbed") || lang_pref < 0;
                let is_original = !is_dubbed
                    && (lc_note.contains("original") || lang_pref >= 10);
                let clean_note = note
                    .split(',')
                    .map(str::trim)
                    .filter(|p| {
                        let pl = p.to_ascii_lowercase();
                        !matches!(pl.as_str(), "low" | "medium" | "high" | "ultralow" | "drc")
                            && !pl.ends_with("k")
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                let label = if !clean_note.is_empty() {
                    clean_note
                } else if !lang.is_empty() && !note.is_empty() {
                    format!("{lang} ({note})")
                } else if !note.is_empty() {
                    note.to_owned()
                } else if !lang.is_empty() {
                    lang.to_owned()
                } else {
                    format!("Audio ({acodec})")
                };
                let dedup_key = if !lang.is_empty() {
                    format!(
                        "{}|{}|{}",
                        lang.to_ascii_lowercase(),
                        is_original,
                        is_dubbed
                    )
                } else {
                    label.to_ascii_lowercase()
                };
                audio_cands.push((
                    is_original,
                    !is_dubbed,
                    lang_pref,
                    !is_hls,
                    abr,
                    dedup_key,
                    AudioTrack {
                        id: f["format_id"].as_str().unwrap_or_default().to_owned(),
                        label,
                        is_default: is_original,
                        url: url.to_owned(),
                        content_length,
                    },
                ));
            }
        }
    }

    video_formats.sort_by(|a, b| {
        b.1.height
            .cmp(&a.1.height)
            .then_with(|| b.1.fps.cmp(&a.1.fps))
            .then_with(|| ytdlp_codec_rank(&b.1.mime).cmp(&ytdlp_codec_rank(&a.1.mime)))
            .then_with(|| b.0.cmp(&a.0))
            .then_with(|| b.1.bitrate.cmp(&a.1.bitrate))
    });
    let mut deduped_v = Vec::new();
    for (_, f) in video_formats {
        let same = deduped_v.iter().any(|d: &VideoFormat| {
            d.height == f.height
                && d.fps == f.fps
                && ytdlp_codec_rank(&d.mime) == ytdlp_codec_rank(&f.mime)
                && d.has_audio == f.has_audio
        });
        if !same {
            deduped_v.push(f);
        }
    }

    audio_cands.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| b.2.cmp(&a.2))
            .then_with(|| b.3.cmp(&a.3))
            .then_with(|| b.4.cmp(&a.4))
    });
    let mut audio_tracks: Vec<AudioTrack> = Vec::new();
    let mut seen_audio_keys: std::collections::HashSet<String> = std::collections::HashSet::new();
    for (_, _, _, _, _, key, tr) in audio_cands {
        if seen_audio_keys.insert(key) && !audio_tracks.iter().any(|x| x.label == tr.label) {
            audio_tracks.push(tr);
        }
    }

    let (fallback_video_url, fallback_vlen, fallback_audio_url, fallback_alen) =
        if let Some(req_formats) = v["requested_formats"].as_array() {
            let vf = req_formats
                .iter()
                .find(|f| f["vcodec"].as_str().is_some_and(|c| c != "none"));
            let af = req_formats
                .iter()
                .find(|f| f["acodec"].as_str().is_some_and(|c| c != "none"));
            (
                vf.and_then(|f| f["url"].as_str()).map(str::to_owned),
                vf.and_then(|f| f["filesize"].as_u64().or_else(|| f["filesize_approx"].as_u64()))
                    .unwrap_or(0),
                af.and_then(|f| f["url"].as_str()).map(str::to_owned),
                af.and_then(|f| f["filesize"].as_u64().or_else(|| f["filesize_approx"].as_u64()))
                    .unwrap_or(0),
            )
        } else {
            (
                v["url"].as_str().map(str::to_owned),
                v["filesize"]
                    .as_u64()
                    .or_else(|| v["filesize_approx"].as_u64())
                    .unwrap_or(0),
                None,
                0,
            )
        };

    let audio_url = audio_tracks
        .first()
        .map(|t| t.url.clone())
        .or(fallback_audio_url);
    let audio_content_length = audio_tracks
        .first()
        .map(|t| t.content_length)
        .filter(|&n| n > 0)
        .unwrap_or(fallback_alen);
    let video_url = fallback_video_url
        .or_else(|| deduped_v.first().map(|f| f.url.clone()))
        .or_else(|| best_hls_url.clone())
        .ok_or_else(|| anyhow::anyhow!("yt-dlp returned no video URL"))?;
    let user_agent = v["requested_formats"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|f| f["http_headers"]["User-Agent"].as_str())
        .or_else(|| v["http_headers"]["User-Agent"].as_str())
        .or_else(|| {
            v["formats"].as_array().and_then(|a| {
                a.iter()
                    .find_map(|f| f["http_headers"]["User-Agent"].as_str())
            })
        })
        .map(str::to_owned);

    for f in v["requested_formats"].as_array().into_iter().flatten().chain(std::iter::once(v)) {
        if f["url"].as_str().is_some_and(|url| !origins.0.contains_key(url)) {
            origins.record(f);
        }
    }
    Ok(YtdlpStreams {
        origins,
        video_url,
        video_content_length: fallback_vlen,
        audio_url,
        audio_content_length,
        hls_url: best_hls_url,
        video_formats: deduped_v,
        audio_tracks,
        user_agent,
        title,
        channel,
        channel_id,
        description,
        duration_secs,
        is_live,
        source_label: "yt-dlp".to_owned(),
    })
}

pub fn default_downloads_dir(data_dir: &Path) -> PathBuf {
    #[cfg(windows)]
    let home = std::env::var_os("USERPROFILE");
    #[cfg(not(windows))]
    let home = std::env::var_os("HOME");
    match home {
        Some(h) => PathBuf::from(h).join("Downloads").join("yt-rust"),
        None => data_dir.join("downloads"),
    }
}

#[derive(Clone, Copy)]
enum YtdlpDownloadMode {
    Video {
        max_height: u32,
        embed_subs: bool,
        embed_thumbnail: bool,
    },
    AudioM4a {
        embed_thumbnail: bool,
    },
    RawAudio,
}

fn cleanup_partial_files(out_dir: &Path, vid: &str) {
    let marker = format!("[{vid}]");
    let Ok(rd) = std::fs::read_dir(out_dir) else {
        return;
    };
    for ent in rd.flatten() {
        let p = ent.path();
        if !p.is_file() {
            continue;
        }
        let name = ent.file_name();
        let name = name.to_string_lossy();
        if name.contains(&marker)
            && (name.ends_with(".part")
                || name.ends_with(".ytdl")
                || name.contains(".part-Frag")
                || name.ends_with(".temp.mp4")
                || name.ends_with(".temp.m4a"))
        {
            let _ = std::fs::remove_file(p);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_ytdlp_download(
    bin: &Path,
    runtime: Option<&str>,
    data_dir: &Path,
    out_dir: &Path,
    cookie: Option<&str>,
    vid: &str,
    mode: YtdlpDownloadMode,
    control: &Arc<AtomicU8>,
    on_progress: &Arc<dyn Fn(DownloadProgress) + Send + Sync>,
) -> DownloadOutcome {
    if let Err(e) = std::fs::create_dir_all(out_dir) {
        return DownloadOutcome::Failed(format!("{e:#}"));
    }
    match control.load(Ordering::Acquire) {
        DL_CTRL_PAUSED => return DownloadOutcome::Paused,
        DL_CTRL_CANCELLED => {
            cleanup_partial_files(out_dir, vid);
            return DownloadOutcome::Cancelled;
        }
        _ => {}
    }
    let _jar = match cookie
        .map(|c| TempCookieJar::create(data_dir, c))
        .transpose()
    {
        Ok(j) => j,
        Err(e) => return DownloadOutcome::Failed(format!("{e:#}")),
    };
    let out_dir_str = out_dir.to_string_lossy().into_owned();
    let mut cmd = Command::new(bin);
    let tpl = match mode {
        YtdlpDownloadMode::RawAudio => "stt_raw_%(id)s.%(ext)s",
        _ => "%(title).100B [%(id)s].%(ext)s",
    };
    cmd.args([
        "--no-warnings",
        "--no-playlist",
        "--continue",
        "--restrict-filenames",
        "--newline",
        "--progress",
        "--progress-template",
        "download:DLPROG:%(progress._percent_str)s|%(progress._speed_str)s|%(progress._total_bytes_estimate_str,progress._total_bytes_str)s|%(progress._downloaded_bytes_str)s|%(progress._eta_str)s",
        "-P",
        &out_dir_str,
        "-o",
        tpl,
        "--print",
        "after_move:filepath",
    ]);
    apply_js_runtime(&mut cmd, runtime);
    if let Some(ff) = crate::stt::find_ffmpeg(data_dir) {
        cmd.arg("--ffmpeg-location").arg(ff);
    }
    if let Some(ref jar) = _jar {
        cmd.arg("--cookies").arg(&jar.path);
    }
    match mode {
        YtdlpDownloadMode::RawAudio => {
            cmd.args(["-f", "bestaudio/best"]);
        }
        YtdlpDownloadMode::AudioM4a { embed_thumbnail } => {
            cmd.args(["-x", "--audio-format", "m4a", "-f", "bestaudio/best"]);
            if embed_thumbnail {
                cmd.arg("--embed-thumbnail");
            }
        }
        YtdlpDownloadMode::Video {
            max_height,
            embed_subs,
            embed_thumbnail,
        } => {
            let fmt = format!(
                "bestvideo[height<={max_height}]+bestaudio/best[height<={max_height}]/best"
            );
            cmd.args(["-f", &fmt, "--merge-output-format", "mp4"]);
            if embed_subs {
                cmd.args(["--write-subs", "--embed-subs", "--sub-langs", "en.*,id.*"]);
            }
            if embed_thumbnail {
                cmd.arg("--embed-thumbnail");
            }
        }
    }
    cmd.arg(format!("https://www.youtube.com/watch?v={vid}"));
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return DownloadOutcome::Failed(format!("{e:#}")),
    };
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return DownloadOutcome::Failed("missing yt-dlp stdout".to_owned());
    };
    let Some(stderr) = child.stderr.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return DownloadOutcome::Failed("missing yt-dlp stderr".to_owned());
    };
    let err_handle = std::thread::spawn(move || {
        let mut errs = String::new();
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if !errs.is_empty() {
                errs.push('\n');
            }
            errs.push_str(&line);
        }
        errs
    });
    let prog_cb = on_progress.clone();
    let ctrl_out = control.clone();
    let out_handle = std::thread::spawn(move || {
        let mut last_path: Option<PathBuf> = None;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if ctrl_out.load(Ordering::Acquire) != DL_CTRL_RUNNING {
                break;
            }
            if let Some(prog) = parse_progress_line(&line) {
                prog_cb(prog);
            } else {
                let t = line.trim();
                if !t.is_empty() && !t.starts_with('[') {
                    last_path = Some(PathBuf::from(t));
                }
            }
        }
        last_path
    });

    let status = loop {
        match control.load(Ordering::Acquire) {
            DL_CTRL_PAUSED => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = out_handle.join();
                let _ = err_handle.join();
                return DownloadOutcome::Paused;
            }
            DL_CTRL_CANCELLED => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = out_handle.join();
                let _ = err_handle.join();
                cleanup_partial_files(out_dir, vid);
                return DownloadOutcome::Cancelled;
            }
            _ => {}
        }
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => std::thread::sleep(Duration::from_millis(90)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = out_handle.join();
                let _ = err_handle.join();
                return DownloadOutcome::Failed(format!("{e:#}"));
            }
        }
    };

    let last_path = out_handle.join().ok().flatten();
    let err_text = err_handle.join().unwrap_or_default();
    match control.load(Ordering::Acquire) {
        DL_CTRL_PAUSED => return DownloadOutcome::Paused,
        DL_CTRL_CANCELLED => {
            cleanup_partial_files(out_dir, vid);
            return DownloadOutcome::Cancelled;
        }
        _ => {}
    }
    if !status.success() {
        let msg = err_text
            .lines()
            .rfind(|l| l.contains("ERROR"))
            .unwrap_or("yt-dlp download failed");
        return DownloadOutcome::Failed(msg.trim().to_owned());
    }
    DownloadOutcome::Completed(last_path.unwrap_or_else(|| out_dir.to_path_buf()))
}

/// Downloads a video (MP4) or audio (M4A) with full options and pause/cancel control.
/// Tries without account cookies first and retries with cookies only when YouTube requires auth.
#[allow(clippy::too_many_arguments)]
pub async fn download_video_controlled(
    http: &reqwest::Client,
    data_dir: &Path,
    custom_dir: Option<&Path>,
    cookie: Option<&str>,
    video_id: &str,
    options: DownloadOptions,
    control: Arc<AtomicU8>,
    on_progress: impl Fn(DownloadProgress) + Send + Sync + 'static,
) -> DownloadOutcome {
    let out_dir = custom_dir
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| default_downloads_dir(data_dir));
    let mode = if options.audio_only {
        YtdlpDownloadMode::AudioM4a {
            embed_thumbnail: options.embed_thumbnail,
        }
    } else {
        YtdlpDownloadMode::Video {
            max_height: options.max_height,
            embed_subs: options.embed_subs,
            embed_thumbnail: options.embed_thumbnail,
        }
    };
    download_with_mode(http, data_dir, &out_dir, cookie, video_id, mode, control, on_progress).await
}

/// Downloads the raw best-audio stream for Speech-to-Text fallback without requiring ffmpeg postprocessing.
pub async fn download_raw_audio(
    http: &reqwest::Client,
    data_dir: &Path,
    out_dir: &Path,
    cookie: Option<&str>,
    video_id: &str,
) -> anyhow::Result<PathBuf> {
    let ctrl = Arc::new(AtomicU8::new(DL_CTRL_RUNNING));
    match download_with_mode(
        http,
        data_dir,
        out_dir,
        cookie,
        video_id,
        YtdlpDownloadMode::RawAudio,
        ctrl,
        |_| {},
    )
    .await
    {
        DownloadOutcome::Completed(p) => Ok(p),
        DownloadOutcome::Failed(e) => anyhow::bail!("{e}"),
        DownloadOutcome::Paused => anyhow::bail!("Download paused"),
        DownloadOutcome::Cancelled => anyhow::bail!("Download cancelled"),
    }
}

#[allow(clippy::too_many_arguments)]
async fn download_with_mode(
    http: &reqwest::Client,
    data_dir: &Path,
    out_dir: &Path,
    cookie: Option<&str>,
    video_id: &str,
    mode: YtdlpDownloadMode,
    control: Arc<AtomicU8>,
    on_progress: impl Fn(DownloadProgress) + Send + Sync + 'static,
) -> DownloadOutcome {
    let (bin_res, runtime) = tokio::join!(
        ensure_ytdlp(http, data_dir),
        resolve_js_runtime(http, data_dir),
    );
    let bin = match bin_res {
        Ok(b) => b,
        Err(e) => return DownloadOutcome::Failed(format!("{e:#}")),
    };
    let data_dir_owned = data_dir.to_path_buf();
    let cookie = cookie.filter(|c| !c.trim().is_empty()).map(str::to_owned);
    let out_dir_owned = out_dir.to_path_buf();
    let vid = video_id.to_owned();
    let progress_cb: Arc<dyn Fn(DownloadProgress) + Send + Sync> = Arc::new(on_progress);
    match tokio::task::spawn_blocking(move || -> DownloadOutcome {
        let first = run_ytdlp_download(
            &bin,
            runtime.as_deref(),
            &data_dir_owned,
            &out_dir_owned,
            None,
            &vid,
            mode,
            &control,
            &progress_cb,
        );
        match first {
            DownloadOutcome::Failed(ref e) if is_auth_required_error(e) => {
                if let Some(c) = cookie.as_deref() {
                    return run_ytdlp_download(
                        &bin,
                        runtime.as_deref(),
                        &data_dir_owned,
                        &out_dir_owned,
                        Some(c),
                        &vid,
                        mode,
                        &control,
                        &progress_cb,
                    );
                }
                first
            }
            other => other,
        }
    })
    .await
    {
        Ok(outcome) => outcome,
        Err(e) => DownloadOutcome::Failed(format!("{e:#}")),
    }
}

#[cfg(test)]
mod tests {
    use super::parse_progress_line;

    #[test]
    fn client_labels_follow_selected_urls_and_keep_audio_names_clean() {
        let meta = serde_json::json!({
            "formats": [
                {"url":"https://example.org/v1", "format_note":"720p, WEB", "format_id":"136", "height":720, "vcodec":"avc1", "protocol":"https"},
                {"url":"https://example.org/v2", "format_note":"1080p, WEB-S", "format_id":"96", "height":1080, "vcodec":"avc1", "protocol":"m3u8_native"},
                {"url":"https://example.org/a", "format_note":"English (original), ANDR-V", "format_id":"251-0", "acodec":"opus", "protocol":"https"}
            ],
            "requested_formats":[{"url":"https://example.org/v1","vcodec":"avc1"}]
        });
        let streams = super::parse_ytdlp_streams(&meta).unwrap();
        assert_eq!(streams.audio_tracks[0].label, "English (original)");
        assert_eq!(streams.origins.selected("test", "https://example.org/v2", streams.audio_url.as_deref()),
            "yt-dlp (video WEB_SAFARI, audio ANDROID_VR)");
        assert_eq!(streams.origins.selected("test", &streams.video_url, None), "yt-dlp (WEB)");
    }

    #[test]
    fn missing_notes_use_only_known_media_client_names() {
        let mut origins = super::FormatOrigins::default();
        let video = "https://example.org/v?c=ANDROID_VR&pot=private";
        let audio = "https://example.org/a";
        origins.record(&serde_json::json!({"url":video,"format_note":"1080p"}));
        origins.record(&serde_json::json!({"url":audio,"manifest_url":"https://example.org/c/WEB/id/x"}));
        assert_eq!(origins.selected("test", video, Some(audio)), "yt-dlp (video ANDROID_VR, audio WEB family)");
        assert_eq!(super::media_client("https://example.org/v?c=private"), None);
    }

    #[test]
    fn missing_or_conflicting_client_evidence_is_unknown() {
        let mut origins = super::FormatOrigins::default();
        let url = "https://example.org/v?c=WEB&pot=private";
        for note in ["720p, WEB-S", "720p, WEB"] {
            origins.record(&serde_json::json!({"url":url,"format_note":note}));
        }
        assert_eq!(origins.selected("test", url, None), "yt-dlp (unknown)");
        assert_eq!(super::split_client_note("720p, arbitrary"), ("720p, arbitrary", None));
    }

    #[test]
    fn parses_ytdlp_progress_template_and_postprocess() {
        let p = parse_progress_line("DLPROG: 42.5%| 3.12MiB/s| 120.40MiB").unwrap();
        assert!((p.percent - 0.425).abs() < 0.001);
        assert_eq!(p.speed, "3.12MiB/s");
        assert_eq!(p.total_size, "120.40MiB");

        let m = parse_progress_line("[Merger] Merging formats into \"test.mp4\"").unwrap();
        assert_eq!(m.percent, 1.0);
        assert_eq!(m.status, "Merging & finalizing...");

        let p5 = parse_progress_line("DLPROG: 65.0%| 5.20MiB/s| 100.00MiB| 65.00MiB| 00:07").unwrap();
        assert!((p5.percent - 0.65).abs() < 0.001);
        assert_eq!(p5.downloaded_size, "65.00MiB");
        assert_eq!(p5.eta, "00:07");

        let sub = parse_progress_line("[EmbedSubtitle] Embedding subtitles in \"test.mp4\"").unwrap();
        assert_eq!(sub.status, "Embedding subtitles...");
        let thumb = parse_progress_line("[EmbedThumbnail] Adding thumbnail to \"test.mp4\"").unwrap();
        assert_eq!(thumb.status, "Embedding thumbnail...");
    }

    #[test]
    fn estimates_download_sizes_and_formats_bytes() {
        assert_eq!(super::parse_duration_text_secs("10:00"), 600.0);
        assert_eq!(super::parse_duration_text_secs("1:05:30"), 3930.0);
        let a = super::estimate_bytes_for_duration(600.0, true, 0).unwrap();
        let v720 = super::estimate_bytes_for_duration(600.0, false, 720).unwrap();
        let v1080 = super::estimate_bytes_for_duration(600.0, false, 1080).unwrap();
        assert!(a < v720 && v720 < v1080);
        assert!(super::format_download_size(1536 * 1024).contains("MB"));
        assert!(super::format_download_size(2 * 1024 * 1024 * 1024).contains("GB"));
    }

    #[test]
    fn distinguishes_archived_vod_from_live_stream() {
        let vod = serde_json::json!({
            "id": "vod123",
            "duration": 7200.0,
            "is_live": false,
            "live_status": "was_live",
            "url": "https://example.com/vod.mp4"
        });
        let s_vod = super::parse_ytdlp_streams(&vod).unwrap();
        assert_eq!(s_vod.is_live, Some(false));

        let was_live_null = serde_json::json!({
            "id": "vod456",
            "duration": 3600.0,
            "is_live": null,
            "live_status": "was_live",
            "url": "https://example.com/vod2.mp4"
        });
        let s_null = super::parse_ytdlp_streams(&was_live_null).unwrap();
        assert_eq!(s_null.is_live, Some(false));

        let live = serde_json::json!({
            "id": "live123",
            "is_live": true,
            "live_status": "is_live",
            "manifest_url": "https://example.com/live.m3u8"
        });
        let s_live = super::parse_ytdlp_streams(&live).unwrap();
        assert_eq!(s_live.is_live, Some(true));

        let hls_vod = serde_json::json!({
            "id": "hls123",
            "duration": 120.0,
            "manifest_url": "https://example.com/master.m3u8",
            "formats": [
                {
                    "format_id": "94",
                    "protocol": "m3u8_native",
                    "url": "https://example.com/480.m3u8",
                    "vcodec": "avc1.4d401f",
                    "acodec": "mp4a.40.2",
                    "width": 854,
                    "height": 480,
                    "fps": 30.0,
                    "tbr": 900.0
                },
                {
                    "format_id": "96",
                    "protocol": "m3u8_native",
                    "url": "https://example.com/1080.m3u8",
                    "vcodec": "avc1.640028",
                    "acodec": "mp4a.40.2",
                    "width": 1920,
                    "height": 1080,
                    "fps": 60.0,
                    "tbr": 4500.0
                }
            ]
        });
        let s_hls = super::parse_ytdlp_streams(&hls_vod).unwrap();
        assert_eq!(s_hls.hls_url.as_deref(), Some("https://example.com/master.m3u8"));
        assert_eq!(s_hls.video_formats.len(), 2);
        assert_eq!((s_hls.video_formats[0].height, s_hls.video_formats[0].fps), (1080, 60));
        assert_eq!(s_hls.video_formats[1].height, 480);
    }

    #[test]
    fn detects_auth_required_ytdlp_errors() {
        assert!(super::is_auth_required_error(
            "ERROR: [youtube] xyz: Sign in to confirm you're not a bot"
        ));
        assert!(super::is_auth_required_error(
            "ERROR: This video is available to this channel's members-only"
        ));
        assert!(!super::is_auth_required_error("HTTP Error 404: Not Found"));
    }

    #[test]
    fn hd_retry_detects_360p_cap_when_higher_quality_requested() {
        let sd = super::YtdlpStreams {
            origins: Default::default(),
            video_url: "https://example.com/360.mp4".into(),
            video_content_length: 100,
            audio_url: None,
            audio_content_length: 0,
            hls_url: None,
            video_formats: vec![crate::model::VideoFormat {
                itag: 18,
                url: "https://example.com/360.mp4".into(),
                mime: "video/mp4; codecs=\"avc1.42001E\"".into(),
                width: 640,
                height: 360,
                fps: 30,
                bitrate: 500_000,
                content_length: 100,
                has_audio: true,
            }],
            audio_tracks: Vec::new(),
            user_agent: None,
            title: None,
            channel: None,
            channel_id: None,
            description: String::new(),
            duration_secs: 0.0,
            is_live: None,
            source_label: "yt-dlp".into(),
        };
        assert_eq!(super::max_stream_height(&sd), 360);
        assert!(super::should_retry_for_hd(&sd, 1080));
        assert!(!super::should_retry_for_hd(&sd, 360));
    }

    #[test]
    fn hd_retry_candidates_cover_cookieless_and_cookie_clients() {
        let anon_cands = super::build_hd_retry_candidates(false, false, true, Some("SID=abc"));
        assert!(anon_cands.iter().any(|(c, arg, _)| {
            c.is_none()
                && arg.is_some_and(|a| a.contains("android_vr") && a.contains("web_safari"))
        }));
        assert!(anon_cands.iter().any(|(c, arg, _)| c.is_none() && arg.is_none()));
        assert!(anon_cands.iter().any(|(c, _, _)| c.is_some()));

        let strict_cands = super::build_hd_retry_candidates(true, true, false, Some("SID=abc"));
        assert!(strict_cands.iter().all(|(c, _, _)| c.is_some()));
        assert!(!strict_cands.is_empty());
    }

    #[test]
    fn prefers_original_audio_over_higher_bitrate_dub() {
        let v = serde_json::json!({
            "title": "Podcast Indonesia",
            "formats": [
                {
                    "format_id": "137",
                    "protocol": "https",
                    "url": "https://example.com/v1080.mp4",
                    "vcodec": "avc1.640028",
                    "acodec": "none",
                    "width": 1920,
                    "height": 1080,
                    "fps": 30
                },
                {
                    "format_id": "251-0",
                    "protocol": "https",
                    "url": "https://example.com/en_dub.webm",
                    "vcodec": "none",
                    "acodec": "opus",
                    "abr": 135.0,
                    "language": "en",
                    "language_preference": -1,
                    "format_note": "English (US), medium"
                },
                {
                    "format_id": "251-1",
                    "protocol": "https",
                    "url": "https://example.com/id_orig.webm",
                    "vcodec": "none",
                    "acodec": "opus",
                    "abr": 128.0,
                    "language": "id",
                    "language_preference": 10,
                    "format_note": "Indonesian original, medium"
                }
            ]
        });
        let s = super::parse_ytdlp_streams(&v).unwrap();
        assert_eq!(s.audio_tracks.len(), 2);
        assert_eq!(s.audio_tracks[0].label, "Indonesian original");
        assert_eq!(s.audio_url.as_deref(), Some("https://example.com/id_orig.webm"));
        assert_eq!(s.audio_tracks[1].label, "English (US)");
    }
}
