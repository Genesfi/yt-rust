use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::ai_cut::{
    AiCallError, AiCutConfig, AiProvider, is_rotatable_http_error, parse_timestamp_value,
    strip_code_fences, summarize_http_error,
};
use crate::model::TranscriptCue;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SttEngine {
    /// Multimodal audio transcription using the configured Gemini API key (zero large model downloads).
    #[default]
    Gemini,
    /// OpenAI-compatible `/audio/transcriptions` endpoint (OpenAI, Groq Whisper, or local faster-whisper server).
    OpenAiWhisper,
    /// Offline built-in `whisper.cpp` CLI + GGML model (auto-downloaded on demand).
    LocalWhisper,
}

impl SttEngine {
    pub const ALL: [Self; 3] = [Self::Gemini, Self::OpenAiWhisper, Self::LocalWhisper];

    pub fn label(self) -> &'static str {
        match self {
            Self::Gemini => crate::i18n::t("models.stt_engine.gemini"),
            Self::OpenAiWhisper => crate::i18n::t("models.stt_engine.openai_whisper"),
            Self::LocalWhisper => crate::i18n::t("models.stt_engine.local_whisper"),
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Gemini => crate::i18n::t("models.stt_engine.gemini_short"),
            Self::OpenAiWhisper => crate::i18n::t("models.stt_engine.openai_whisper_short"),
            Self::LocalWhisper => crate::i18n::t("models.stt_engine.local_whisper_short"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WhisperBackend {
    #[default]
    Cpu,
    NvidiaCuda,
}

impl WhisperBackend {
    pub const ALL: [Self; 2] = [Self::Cpu, Self::NvidiaCuda];

    pub fn label(self) -> &'static str {
        match self {
            Self::Cpu => crate::i18n::t("models.whisper_backend.cpu"),
            Self::NvidiaCuda => crate::i18n::t("models.whisper_backend.nvidia_cuda"),
        }
    }

    fn folder_name(self) -> &'static str {
        match self {
            Self::Cpu => "whisper",
            Self::NvidiaCuda => "whisper-cuda",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WhisperModelPreset {
    Tiny,
    #[default]
    Base,
    Small,
    LargeTurboQ5,
}

impl WhisperModelPreset {
    pub const ALL: [Self; 4] = [
        Self::Tiny,
        Self::Base,
        Self::Small,
        Self::LargeTurboQ5,
    ];

    pub fn filename(self) -> &'static str {
        match self {
            Self::Tiny => "ggml-tiny.bin",
            Self::Base => "ggml-base.bin",
            Self::Small => "ggml-small.bin",
            Self::LargeTurboQ5 => "ggml-large-v3-turbo-q5_0.bin",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Tiny => "Tiny (~75 MB)",
            Self::Base => "Base (~142 MB)",
            Self::Small => "Small (~466 MB)",
            Self::LargeTurboQ5 => "Large v3 Turbo Q5 (~547 MB)",
        }
    }

    pub fn download_url(self) -> String {
        format!(
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{}",
            self.filename()
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SttConfig {
    #[serde(default)]
    pub engine: SttEngine,
    /// `"auto"` to auto-detect any language, or ISO 639-1 code (`"id"`, `"en"`, `"ja"`, etc.).
    #[serde(default = "default_auto")]
    pub language: String,
    #[serde(default)]
    pub whisper_backend: WhisperBackend,
    #[serde(default)]
    pub whisper_model: WhisperModelPreset,
    #[serde(default = "default_openai_stt_model")]
    pub openai_stt_model: String,
    /// Automatically attach the generated `.srt` subtitle track to the video player.
    #[serde(default = "default_true")]
    pub auto_inject_cc: bool,
}

fn default_auto() -> String {
    "auto".to_owned()
}

fn default_openai_stt_model() -> String {
    "whisper-1".to_owned()
}

fn default_true() -> bool {
    true
}

impl Default for SttConfig {
    fn default() -> Self {
        Self {
            engine: SttEngine::Gemini,
            language: default_auto(),
            whisper_backend: WhisperBackend::Cpu,
            whisper_model: WhisperModelPreset::Base,
            openai_stt_model: default_openai_stt_model(),
            auto_inject_cc: true,
        }
    }
}

/// Per-watch-tab Speech-to-Text runtime state.
#[derive(Clone, Debug, Default)]
pub struct SttRuntime {
    pub active_job_id: u64,
    pub running: bool,
    pub progress: f32,
    pub status: String,
    pub error: Option<String>,
    pub detected_lang: Option<String>,
    pub engine_used: Option<String>,
    pub from_cache: bool,
    pub is_partial: bool,
    pub cancel: Option<Arc<AtomicBool>>,
}

impl SttRuntime {
    pub fn cancel_and_reset(&mut self) {
        if let Some(flag) = self.cancel.take() {
            flag.store(true, Ordering::Relaxed);
        }
        *self = Self::default();
    }
}

pub const STT_LANGUAGE_CHOICES: [(&str, &str); 11] = [
    ("auto", "Auto-detect"),
    ("id", "Indonesian (id)"),
    ("en", "English (en)"),
    ("ja", "Japanese (ja)"),
    ("ko", "Korean (ko)"),
    ("zh", "Chinese (zh)"),
    ("ms", "Malay (ms)"),
    ("ar", "Arabic (ar)"),
    ("es", "Spanish (es)"),
    ("fr", "French (fr)"),
    ("de", "German (de)"),
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CachedSttTranscript {
    pub video_id: String,
    pub engine: String,
    #[serde(default)]
    pub detected_lang: Option<String>,
    pub cues: Vec<TranscriptCue>,
}

fn stt_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("stt")
}

fn stt_cache_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("transcripts_stt")
}

fn cache_stem(video_id: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(video_id.as_bytes());
    let digest = hasher.finalize();
    let safe_vid: String = video_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(24)
        .collect();
    format!(
        "{}_{:02x}{:02x}{:02x}{:02x}{:02x}",
        if safe_vid.is_empty() { "vid" } else { &safe_vid },
        digest[0],
        digest[1],
        digest[2],
        digest[3],
        digest[4]
    )
}

pub fn stt_srt_path(data_dir: &Path, video_id: &str) -> PathBuf {
    stt_cache_dir(data_dir).join(format!("{}.srt", cache_stem(video_id)))
}

pub fn load_cached_stt(data_dir: &Path, video_id: &str) -> Option<CachedSttTranscript> {
    let path = stt_cache_dir(data_dir).join(format!("{}.json", cache_stem(video_id)));
    let raw = std::fs::read_to_string(path).ok()?;
    let parsed: CachedSttTranscript = serde_json::from_str(&raw).ok()?;
    if parsed.video_id != video_id || parsed.cues.is_empty() {
        return None;
    }
    Some(parsed)
}

pub fn save_cached_stt(
    data_dir: &Path,
    video_id: &str,
    engine: &str,
    detected_lang: Option<&str>,
    cues: &[TranscriptCue],
) -> Option<PathBuf> {
    if cues.is_empty() {
        return None;
    }
    let dir = stt_cache_dir(data_dir);
    let _ = std::fs::create_dir_all(&dir);
    let json_path = dir.join(format!("{}.json", cache_stem(video_id)));
    let payload = CachedSttTranscript {
        video_id: video_id.to_owned(),
        engine: engine.to_owned(),
        detected_lang: detected_lang.map(str::to_owned),
        cues: cues.to_vec(),
    };
    if let Ok(json_str) = serde_json::to_string_pretty(&payload) {
        let _ = std::fs::write(&json_path, json_str);
    }
    write_stt_srt(data_dir, video_id, cues)
}

pub fn write_stt_srt(data_dir: &Path, video_id: &str, cues: &[TranscriptCue]) -> Option<PathBuf> {
    if cues.is_empty() {
        return None;
    }
    let dir = stt_cache_dir(data_dir);
    let _ = std::fs::create_dir_all(&dir);
    let srt_path = stt_srt_path(data_dir, video_id);
    let srt = crate::innertube::format_transcript_srt(cues);
    std::fs::write(&srt_path, srt).ok()?;
    Some(srt_path)
}

fn find_on_path(bin_names: &[&str]) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in bin_names {
            let p = dir.join(name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub fn find_ffmpeg(data_dir: &Path) -> Option<PathBuf> {
    #[cfg(windows)]
    let names = ["ffmpeg.exe"];
    #[cfg(not(windows))]
    let names = ["ffmpeg"];

    for dir in [stt_dir(data_dir), data_dir.to_path_buf()] {
        for n in names {
            let p = dir.join(n);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    find_on_path(&names)
}

pub fn find_whisper_cli(data_dir: &Path, backend: WhisperBackend) -> Option<PathBuf> {
    #[cfg(windows)]
    let names = ["whisper-cli.exe", "main.exe"];
    #[cfg(not(windows))]
    let names = ["whisper-cli", "whisper-cpp"];

    let local_dir = stt_dir(data_dir).join(backend.folder_name());
    for n in names {
        let p = local_dir.join(n);
        if p.is_file() {
            return Some(p);
        }
    }
    if backend == WhisperBackend::Cpu {
        return find_on_path(&names);
    }
    None
}

pub fn whisper_model_path(data_dir: &Path, model: WhisperModelPreset) -> PathBuf {
    stt_dir(data_dir).join("models").join(model.filename())
}

pub fn is_whisper_model_installed(data_dir: &Path, model: WhisperModelPreset) -> bool {
    let p = whisper_model_path(data_dir, model);
    std::fs::metadata(p).is_ok_and(|m| m.len() > 1_000_000)
}

fn apply_hidden_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

async fn download_to_file(
    http: &reqwest::Client,
    url: &str,
    dest: &Path,
    timeout_secs: u64,
    cancel: Option<&AtomicBool>,
    on_progress: &(impl Fn(u64, Option<u64>) + Send + Sync),
) -> anyhow::Result<()> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let part = dest.with_extension("part");
    let mut resp = http
        .get(url)
        .header("User-Agent", "yt-rust")
        .timeout(Duration::from_secs(timeout_secs))
        .send()
        .await?
        .error_for_status()?;
    let total = resp.content_length().filter(|&s| s > 0);
    let mut out = std::fs::File::create(&part)?;
    let mut written = 0u64;
    use std::io::Write;
    while let Some(chunk) = resp.chunk().await? {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            drop(out);
            let _ = std::fs::remove_file(&part);
            anyhow::bail!("Cancelled");
        }
        out.write_all(&chunk)?;
        written += chunk.len() as u64;
        on_progress(written, total);
    }
    out.flush()?;
    drop(out);
    if dest.exists() {
        let _ = std::fs::remove_file(dest);
    }
    std::fs::rename(&part, dest)?;
    Ok(())
}

#[cfg(all(windows, target_arch = "x86_64"))]
fn extract_zip_to_dir(zip_path: &Path, dest_dir: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(dest_dir)?;
    #[cfg(windows)]
    {
        let zip_escaped = zip_path.display().to_string().replace('\'', "''");
        let dest_escaped = dest_dir.display().to_string().replace('\'', "''");
        let ps = format!(
            "Expand-Archive -LiteralPath '{zip_escaped}' -DestinationPath '{dest_escaped}' -Force"
        );
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", &ps])
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        apply_hidden_window(&mut cmd);
        let out = cmd.output()?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            anyhow::bail!("Expand-Archive failed: {}", err.trim());
        }
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        let out = Command::new("unzip")
            .args([
                "-o",
                &zip_path.to_string_lossy(),
                "-d",
                &dest_dir.to_string_lossy(),
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            anyhow::bail!("unzip failed: {}", err.trim());
        }
        Ok(())
    }
}

#[cfg(all(windows, target_arch = "x86_64"))]
fn find_file_recursive(dir: &Path, file_name: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(found) = find_file_recursive(&p, file_name) {
                return Some(found);
            }
        } else if p
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case(file_name))
        {
            return Some(p);
        }
    }
    None
}

#[cfg(all(windows, target_arch = "x86_64"))]
fn collect_bin_and_dlls(src_dir: &Path, dest_dir: &Path) -> anyhow::Result<()> {
    let entries = std::fs::read_dir(src_dir)?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_bin_and_dlls(&p, dest_dir)?;
        } else if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
            if ext.eq_ignore_ascii_case("exe")
                || ext.eq_ignore_ascii_case("dll")
                || ext.eq_ignore_ascii_case("so")
                || ext.eq_ignore_ascii_case("dylib")
            {
                if let Some(fname) = p.file_name() {
                    let target = dest_dir.join(fname);
                    if target != p {
                        let _ = std::fs::copy(&p, &target);
                    }
                }
            }
        }
    }
    Ok(())
}

pub async fn ensure_ffmpeg(
    http: &reqwest::Client,
    data_dir: &Path,
    cancel: Option<&AtomicBool>,
    on_status: &(impl Fn(String) + Send + Sync),
) -> anyhow::Result<PathBuf> {
    if let Some(existing) = find_ffmpeg(data_dir) {
        return Ok(existing);
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        let _ = (http, cancel, on_status);
        anyhow::bail!("ffmpeg not found on PATH. Please install ffmpeg first.");
    }
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        on_status(crate::i18n::t("watch.transcript.stt_downloading_ffmpeg").to_owned());
        let tmp_dir = stt_dir(data_dir).join("_tmp_ffmpeg");
        let zip_path = tmp_dir.join("ffmpeg.zip");
        let urls = [
            "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip",
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip",
        ];
        let mut last_err = None;
        for url in urls {
            match download_to_file(http, url, &zip_path, 300, cancel, &|dl, tot| {
                let mb = dl as f64 / (1024.0 * 1024.0);
                let msg = if let Some(t) = tot {
                    let tmb = t as f64 / (1024.0 * 1024.0);
                    format!("Downloading ffmpeg... ({mb:.1}/{tmb:.1} MB)")
                } else {
                    format!("Downloading ffmpeg... ({mb:.1} MB)")
                };
                on_status(msg);
            })
            .await
            {
                Ok(()) => {
                    last_err = None;
                    break;
                }
                Err(e) => last_err = Some(e),
            }
        }
        if let Some(err) = last_err {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err(err);
        }

        on_status("Extracting ffmpeg...".to_owned());
        let extract_dir = tmp_dir.join("extracted");
        let zip_clone = zip_path.clone();
        let ext_clone = extract_dir.clone();
        tokio::task::spawn_blocking(move || extract_zip_to_dir(&zip_clone, &ext_clone)).await??;

        let found = find_file_recursive(&extract_dir, "ffmpeg.exe")
            .ok_or_else(|| anyhow::anyhow!("ffmpeg.exe not found inside archive"))?;
        let dest = stt_dir(data_dir).join("ffmpeg.exe");
        std::fs::create_dir_all(stt_dir(data_dir))?;
        std::fs::copy(&found, &dest)?;
        let _ = std::fs::remove_dir_all(&tmp_dir);
        Ok(dest)
    }
}

fn pick_whisper_win_x64_asset_url(
    releases: &[Value],
    backend: WhisperBackend,
) -> Option<String> {
    let find_in = |pred: fn(&str) -> bool| -> Option<String> {
        releases.iter().find_map(|rel| {
            rel["assets"].as_array()?.iter().find_map(|a| {
                let name = a["name"].as_str()?;
                if pred(name) {
                    a["browser_download_url"].as_str().map(str::to_owned)
                } else {
                    None
                }
            })
        })
    };
    match backend {
        WhisperBackend::NvidiaCuda => {
            find_in(|n| n.eq_ignore_ascii_case("whisper-bin-win-cuda-12.4.0-x64.zip"))
                .or_else(|| {
                    find_in(|n| {
                        let low = n.to_ascii_lowercase();
                        (low.contains("cuda") || low.contains("cublas"))
                            && low.contains("x64")
                            && low.ends_with(".zip")
                            && !low.contains("arm64")
                    })
                })
        }
        WhisperBackend::Cpu => find_in(|n| n.eq_ignore_ascii_case("whisper-blas-bin-x64.zip"))
            .or_else(|| find_in(|n| n.eq_ignore_ascii_case("whisper-bin-x64.zip")))
            .or_else(|| {
                find_in(|n| {
                    let low = n.to_ascii_lowercase();
                    low.contains("bin")
                        && low.contains("x64")
                        && low.ends_with(".zip")
                        && !low.contains("cuda")
                        && !low.contains("cublas")
                        && !low.contains("arm64")
                })
            }),
    }
}

pub async fn ensure_whisper_cli(
    http: &reqwest::Client,
    data_dir: &Path,
    backend: WhisperBackend,
    cancel: Option<&AtomicBool>,
    on_status: &(impl Fn(String) + Send + Sync),
) -> anyhow::Result<PathBuf> {
    if let Some(existing) = find_whisper_cli(data_dir, backend) {
        return Ok(existing);
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        let _ = (http, backend, cancel, on_status);
        anyhow::bail!("whisper-cli not found on PATH. Install whisper.cpp or switch to Gemini / API.");
    }
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        on_status(crate::i18n::t("watch.transcript.stt_downloading_whisper").to_owned());
        let releases: Vec<Value> = http
            .get("https://api.github.com/repos/ggml-org/whisper.cpp/releases?per_page=10")
            .header("User-Agent", "yt-rust")
            .timeout(Duration::from_secs(20))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let asset_url = pick_whisper_win_x64_asset_url(&releases, backend)
            .ok_or_else(|| anyhow::anyhow!("Could not find matching whisper.cpp Windows x64 archive"))?;

        let tmp_dir = stt_dir(data_dir).join("_tmp_whisper");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let zip_path = tmp_dir.join("whisper.zip");
        if let Err(e) = download_to_file(http, &asset_url, &zip_path, 900, cancel, &|dl, tot| {
            let mb = dl as f64 / (1024.0 * 1024.0);
            let msg = if let Some(t) = tot {
                let tmb = t as f64 / (1024.0 * 1024.0);
                format!("Downloading whisper.cpp... ({mb:.1}/{tmb:.1} MB)")
            } else {
                format!("Downloading whisper.cpp... ({mb:.1} MB)")
            };
            on_status(msg);
        })
        .await
        {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err(e);
        }

        on_status("Extracting whisper.cpp...".to_owned());
        let extract_dir = tmp_dir.join("extracted");
        let zip_clone = zip_path.clone();
        let ext_clone = extract_dir.clone();
        if let Err(e) =
            tokio::task::spawn_blocking(move || extract_zip_to_dir(&zip_clone, &ext_clone)).await?
        {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err(e);
        }

        let out_dir = stt_dir(data_dir).join(backend.folder_name());
        std::fs::create_dir_all(&out_dir)?;
        collect_bin_and_dlls(&extract_dir, &out_dir)?;
        let _ = std::fs::remove_dir_all(&tmp_dir);

        find_whisper_cli(data_dir, backend)
            .ok_or_else(|| anyhow::anyhow!("whisper-cli.exe not found after extraction"))
    }
}

pub async fn ensure_whisper_model(
    http: &reqwest::Client,
    data_dir: &Path,
    model: WhisperModelPreset,
    cancel: Option<&AtomicBool>,
    on_status: &(impl Fn(String) + Send + Sync),
) -> anyhow::Result<PathBuf> {
    let dest = whisper_model_path(data_dir, model);
    if is_whisper_model_installed(data_dir, model) {
        return Ok(dest);
    }
    let url = model.download_url();
    download_to_file(http, &url, &dest, 600, cancel, &|dl, tot| {
        let mb = dl as f64 / (1024.0 * 1024.0);
        let msg = if let Some(t) = tot {
            let tmb = t as f64 / (1024.0 * 1024.0);
            format!("Downloading {}... ({mb:.0}/{tmb:.0} MB)", model.filename())
        } else {
            format!("Downloading {}... ({mb:.0} MB)", model.filename())
        };
        on_status(msg);
    })
    .await?;
    Ok(dest)
}

fn probe_media_duration(ffmpeg: &Path, input: &str) -> Option<f64> {
    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-i", input])
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    apply_hidden_window(&mut cmd);
    let out = cmd.output().ok()?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    for line in stderr.lines() {
        if let Some(rest) = line.split("Duration:").nth(1) {
            let ts = rest.split(',').next()?.trim();
            let parts: Vec<f64> = ts.split(':').filter_map(|p| p.parse().ok()).collect();
            if parts.len() == 3 {
                return Some(parts[0] * 3600.0 + parts[1] * 60.0 + parts[2]);
            }
        }
    }
    None
}

fn run_ffmpeg_segmenter(
    ffmpeg: &Path,
    input: &str,
    tmp_dir: &Path,
    chunk_secs: f64,
    wav_pcm: bool,
    ext: &str,
    cancel: &AtomicBool,
) -> anyhow::Result<()> {
    let mut cmd = Command::new(ffmpeg);
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-y",
        "-i",
        input,
        "-vn",
        "-ac",
        "1",
        "-ar",
        "16000",
    ]);
    if wav_pcm {
        cmd.args(["-c:a", "pcm_s16le"]);
    } else {
        cmd.args(["-c:a", "libmp3lame", "-b:a", "24k"]);
    }
    cmd.args([
        "-f",
        "segment",
        "-segment_time",
        &format!("{chunk_secs:.0}"),
        "-reset_timestamps",
        "1",
    ])
    .arg(tmp_dir.join(format!("chunk_%04d.{ext}")))
    .stdout(Stdio::null())
    .stderr(Stdio::piped());
    apply_hidden_window(&mut cmd);
    let mut child = cmd.spawn()?;
    let stderr = child.stderr.take();
    let err_handle = std::thread::spawn(move || {
        let mut buf = String::new();
        if let Some(mut s) = stderr {
            use std::io::Read;
            let _ = s.read_to_string(&mut buf);
        }
        buf
    });
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = err_handle.join();
            anyhow::bail!("Cancelled");
        }
        match child.try_wait()? {
            Some(status) => {
                let err_txt = err_handle.join().unwrap_or_default();
                if !status.success() {
                    anyhow::bail!("ffmpeg segment error: {}", err_txt.trim());
                }
                return Ok(());
            }
            None => std::thread::sleep(Duration::from_millis(80)),
        }
    }
}

fn clamp_local_cue_span(raw_start: f64, raw_end: f64, chunk_dur: f64) -> Option<(f64, f64)> {
    if !raw_start.is_finite() {
        return None;
    }
    let max_local = (chunk_dur + 4.0).max(5.0);
    let max_start = (max_local - 0.2).max(0.0);
    if raw_start > max_start {
        return None;
    }
    let s = raw_start.max(0.0);
    let e_raw = if raw_end.is_finite() { raw_end } else { s + 2.0 };
    let e = e_raw.clamp(s + 0.2, max_local);
    Some((s, e))
}

fn salvage_truncated_cues_json(cleaned: &str) -> Option<(Vec<Value>, Option<String>)> {
    let lang = cleaned
        .split("\"language\"")
        .nth(1)
        .and_then(|s| s.split(':').nth(1))
        .and_then(|s| s.split('"').nth(1))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let arr_start = cleaned
        .find("\"cues\"")
        .or_else(|| cleaned.find("\"segments\""))
        .and_then(|i| cleaned[i..].find('[').map(|j| i + j + 1))
        .or_else(|| cleaned.find('[').map(|i| i + 1))?;
    let mut items = Vec::new();
    let mut in_str = false;
    let mut esc = false;
    let mut depth = 0usize;
    let mut obj_start = None;
    for (rel_i, ch) in cleaned[arr_start..].char_indices() {
        let abs_i = arr_start + rel_i;
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' => {
                if depth == 0 {
                    obj_start = Some(abs_i);
                }
                depth += 1;
            }
            '}' => {
                if depth > 0 {
                    depth -= 1;
                    if depth == 0 {
                        if let Some(st) = obj_start.take() {
                            if let Ok(v) = serde_json::from_str::<Value>(&cleaned[st..=abs_i]) {
                                items.push(v);
                            }
                        }
                    }
                }
            }
            ']' if depth == 0 => break,
            _ => {}
        }
    }
    (!items.is_empty()).then_some((items, lang))
}

pub fn parse_gemini_audio_cues_json(
    raw: &str,
    chunk_offset: f64,
    chunk_dur: f64,
) -> anyhow::Result<(Vec<TranscriptCue>, Option<String>)> {
    let cleaned = strip_code_fences(raw);
    let parsed_opt = serde_json::from_str::<Value>(cleaned).or_else(|_| {
        let start = cleaned.find(['{', '[']).unwrap_or(0);
        let end = cleaned
            .rfind(['}', ']'])
            .map(|i| i + 1)
            .unwrap_or(cleaned.len());
        serde_json::from_str::<Value>(&cleaned[start..end])
    });

    let (arr_owned, detected_lang) = match parsed_opt {
        Ok(parsed) => {
            let lang = parsed
                .get("language")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            let list = if let Some(list) = parsed.get("cues").and_then(Value::as_array) {
                list.clone()
            } else if let Some(list) = parsed.get("segments").and_then(Value::as_array) {
                list.clone()
            } else if let Some(list) = parsed.as_array() {
                list.clone()
            } else {
                anyhow::bail!("Gemini response did not contain a `cues` array");
            };
            (list, lang)
        }
        Err(e) => {
            if let Some((items, lang)) = salvage_truncated_cues_json(cleaned) {
                log::warn!("stt: salvaged {} cues from truncated Gemini JSON", items.len());
                (items, lang)
            } else {
                return Err(e.into());
            }
        }
    };
    let arr = &arr_owned;

    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let text = item
            .get("text")
            .and_then(Value::as_str)
            .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
            .unwrap_or_default();
        if text.is_empty() {
            continue;
        }
        let Some(start) = item.get("start").and_then(parse_timestamp_value) else {
            continue;
        };
        let end = item
            .get("end")
            .and_then(parse_timestamp_value)
            .unwrap_or(start + 2.5);
        let Some((s, e)) = clamp_local_cue_span(start, end, chunk_dur) else {
            continue;
        };
        out.push(TranscriptCue {
            start_secs: chunk_offset + s,
            end_secs: chunk_offset + e,
            text,
        });
    }
    Ok((out, detected_lang))
}

async fn call_gemini_audio(
    http: &reqwest::Client,
    api_key: &str,
    model: &str,
    audio_mp3: &[u8],
    chunk_dur: f64,
    lang_hint: &str,
    video_title: &str,
) -> Result<String, AiCallError> {
    let model = model.trim().trim_start_matches("models/");
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
    );
    let lang_rule = if lang_hint.eq_ignore_ascii_case("auto") || lang_hint.trim().is_empty() {
        "Detect the spoken language automatically (supporting any language or mixed languages) and transcribe in the original spoken language(s); do NOT translate.".to_owned()
    } else {
        format!(
            "The primary spoken language hint is `{lang_hint}`. Transcribe verbatim in the spoken language(s); do NOT translate."
        )
    };
    let system = format!(
        "You are a precision speech-to-text transcription engine. Transcribe the attached audio clip verbatim with accurate timestamps.\n\
        {lang_rule}\n\
        Rules:\n\
        1. Return strictly a JSON object: {{\"language\": \"<ISO 639-1 code>\", \"cues\": [{{\"start\": <number seconds>, \"end\": <number seconds>, \"text\": \"<utterance>\"}}]}}.\n\
        2. `start` and `end` MUST be numbers in seconds relative to the start of THIS clip (0.0 to {chunk_dur:.1}), NOT the full video.\n\
        3. Split speech into natural subtitle phrases (~2-8 seconds per cue) so timestamps stay tightly synced.\n\
        4. Omit long silences. If there is no intelligible speech, return {{\"language\": \"\", \"cues\": []}}."
    );
    let b64 = crate::backend::encode_base64(audio_mp3);
    let body = json!({
        "systemInstruction": { "parts": [{ "text": system }] },
        "contents": [{
            "role": "user",
            "parts": [
                { "inlineData": { "mimeType": "audio/mpeg", "data": b64 } },
                { "text": format!("Transcribe this {chunk_dur:.0}s audio clip. Video title: {video_title}") }
            ]
        }],
        "generationConfig": {
            "temperature": 0.1,
            "responseMimeType": "application/json"
        }
    });

    let resp = http
        .post(&url)
        .header("x-goog-api-key", api_key.trim())
        .timeout(Duration::from_secs(120))
        .json(&body)
        .send()
        .await
        .map_err(|e| AiCallError {
            rotatable: e.is_timeout(),
            short_reason: if e.is_timeout() { "timeout" } else { "network error" }.to_owned(),
            message: format!("Gemini audio request failed: {e}"),
        })?;
    let status = resp.status();
    let text = resp.text().await.map_err(|e| AiCallError {
        rotatable: true,
        short_reason: "read error".to_owned(),
        message: format!("Gemini audio read failed: {e}"),
    })?;
    if !status.is_success() {
        let msg = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| v["error"]["message"].as_str().map(str::to_owned))
            .unwrap_or_else(|| text.chars().take(240).collect());
        return Err(AiCallError {
            rotatable: is_rotatable_http_error(status, &msg),
            short_reason: summarize_http_error(status, &msg),
            message: format!("Gemini audio error ({status}): {msg}"),
        });
    }
    let val: Value = serde_json::from_str(&text).map_err(|e| AiCallError {
        rotatable: false,
        short_reason: "invalid json".to_owned(),
        message: format!("Invalid JSON from Gemini: {e}"),
    })?;
    val["candidates"][0]["content"]["parts"][0]["text"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| {
            let reason = val["candidates"][0]["finishReason"]
                .as_str()
                .or_else(|| val["promptFeedback"]["blockReason"].as_str())
                .unwrap_or("unknown");
            AiCallError {
                rotatable: true,
                short_reason: format!("empty ({reason})"),
                message: format!("Empty audio response from Gemini (reason: {reason})"),
            }
        })
}

fn build_multipart_audio_body(
    boundary: &str,
    model: &str,
    language: &str,
    audio_mp3: &[u8],
) -> Vec<u8> {
    let mut body = Vec::with_capacity(audio_mp3.len() + 1024);
    let mut push_field = |name: &str, val: &str| {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n{val}\r\n").as_bytes(),
        );
    };
    push_field("model", model);
    push_field("response_format", "verbose_json");
    if !language.trim().is_empty() && !language.eq_ignore_ascii_case("auto") {
        push_field("language", language.trim());
    }
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        b"Content-Disposition: form-data; name=\"file\"; filename=\"chunk.mp3\"\r\nContent-Type: audio/mpeg\r\n\r\n",
    );
    body.extend_from_slice(audio_mp3);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

async fn call_openai_whisper(
    http: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    model: &str,
    language: &str,
    audio_mp3: &[u8],
    chunk_offset: f64,
    chunk_dur: f64,
) -> anyhow::Result<(Vec<TranscriptCue>, Option<String>)> {
    let base = base_url.trim().trim_end_matches('/');
    let url = if base.ends_with("/audio/transcriptions") {
        base.to_owned()
    } else if base.ends_with("/chat/completions") {
        format!("{}/audio/transcriptions", base.trim_end_matches("/chat/completions"))
    } else {
        format!("{base}/audio/transcriptions")
    };
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let boundary = format!("----ytRustStt{nonce}");
    let body = build_multipart_audio_body(&boundary, model.trim(), language, audio_mp3);

    let mut req = http
        .post(&url)
        .header(
            "Content-Type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .timeout(Duration::from_secs(120))
        .body(body);
    if !api_key.trim().is_empty() {
        req = req.bearer_auth(api_key.trim());
    }
    let resp = req.send().await?;
    let status = resp.status();
    let text = resp.text().await?;
    if !status.is_success() {
        anyhow::bail!("Transcription API error ({status}): {}", text.chars().take(240).collect::<String>());
    }
    let val: Value = serde_json::from_str(&text)?;
    let lang = val["language"].as_str().map(str::to_owned);
    let mut cues = Vec::new();
    if let Some(segs) = val["segments"].as_array() {
        for seg in segs {
            let txt = seg["text"]
                .as_str()
                .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
                .unwrap_or_default();
            if txt.is_empty() {
                continue;
            }
            let raw_s = seg["start"].as_f64().unwrap_or(0.0);
            let raw_e = seg["end"].as_f64().unwrap_or(raw_s + 2.0);
            let Some((s, e)) = clamp_local_cue_span(raw_s, raw_e, chunk_dur) else {
                continue;
            };
            cues.push(TranscriptCue {
                start_secs: chunk_offset + s,
                end_secs: chunk_offset + e,
                text: txt,
            });
        }
    } else if let Some(full) = val["text"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        cues.push(TranscriptCue {
            start_secs: chunk_offset,
            end_secs: chunk_offset + chunk_dur.max(1.0),
            text: full.to_owned(),
        });
    }
    Ok((cues, lang))
}

pub fn parse_whisper_cpp_json(
    raw: &str,
    chunk_offset: f64,
) -> anyhow::Result<(Vec<TranscriptCue>, Option<String>)> {
    let val: Value = serde_json::from_str(raw)?;
    let lang = val["result"]["language"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let mut cues = Vec::new();
    if let Some(arr) = val["transcription"].as_array() {
        for item in arr {
            let txt = item["text"]
                .as_str()
                .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
                .unwrap_or_default();
            if txt.is_empty() {
                continue;
            }
            let from_ms = item["offsets"]["from"].as_f64().unwrap_or(0.0);
            let to_ms = item["offsets"]["to"].as_f64().unwrap_or(from_ms + 1000.0);
            let s = (from_ms / 1000.0).max(0.0);
            let e = (to_ms / 1000.0).max(s + 0.2);
            cues.push(TranscriptCue {
                start_secs: chunk_offset + s,
                end_secs: chunk_offset + e,
                text: txt,
            });
        }
    }
    Ok((cues, lang))
}

fn run_local_whisper_chunk(
    whisper_bin: &Path,
    model_path: &Path,
    wav_path: &Path,
    out_prefix: &Path,
    language: &str,
    chunk_offset: f64,
) -> anyhow::Result<(Vec<TranscriptCue>, Option<String>)> {
    let lang_arg = if language.trim().is_empty() {
        "auto"
    } else {
        language.trim()
    };
    let threads = std::thread::available_parallelism()
        .map(|n| n.get().clamp(2, 16))
        .unwrap_or(4)
        .to_string();
    let mut cmd = Command::new(whisper_bin);
    cmd.args([
        "-m",
        &model_path.to_string_lossy(),
        "-f",
        &wav_path.to_string_lossy(),
        "-l",
        lang_arg,
        "-t",
        &threads,
        "-oj",
        "-of",
        &out_prefix.to_string_lossy(),
        "--no-prints",
    ])
    .stdout(Stdio::null())
    .stderr(Stdio::piped());
    apply_hidden_window(&mut cmd);
    let out = cmd.output()?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        anyhow::bail!("whisper-cli failed: {}", err.trim());
    }
    let json_path = PathBuf::from(format!("{}.json", out_prefix.display()));
    let raw = std::fs::read_to_string(&json_path)?;
    let _ = std::fs::remove_file(&json_path);
    parse_whisper_cpp_json(&raw, chunk_offset)
}

#[derive(Clone, Debug)]
pub struct SttRequest {
    pub job_id: u64,
    pub video_id: String,
    pub video_title: String,
    pub video_duration: f64,
    pub audio_source: String,
    pub is_local_file: bool,
    pub cookie: Option<String>,
    pub stt_config: SttConfig,
    pub ai_config: AiCutConfig,
    pub force_refresh: bool,
}

#[allow(clippy::too_many_arguments)]
pub async fn transcribe_audio_to_cues(
    http: &reqwest::Client,
    data_dir: &Path,
    req: SttRequest,
    cancel: Arc<AtomicBool>,
    on_progress: impl Fn(f32, String, Vec<TranscriptCue>, Option<String>) + Send + Sync,
) -> anyhow::Result<(Vec<TranscriptCue>, Option<String>, String, bool)> {
    if !req.force_refresh {
        if let Some(cached) = load_cached_stt(data_dir, &req.video_id) {
            let _ = write_stt_srt(data_dir, &req.video_id, &cached.cues);
            return Ok((cached.cues, cached.detected_lang, cached.engine, true));
        }
    }

    // Validate API keys upfront before downloading tools.
    match req.stt_config.engine {
        SttEngine::Gemini => {
            if !req.ai_config.is_provider_configured(AiProvider::Gemini) {
                anyhow::bail!(
                    "Gemini API key is not configured. Add it in Settings -> AI & Auto-Cut, or switch to Local Whisper."
                );
            }
        }
        SttEngine::OpenAiWhisper => {
            if req.ai_config.openai_base_url.trim().is_empty() {
                anyhow::bail!("OpenAI-compatible Base URL is empty in Settings -> AI & Auto-Cut.");
            }
        }
        SttEngine::LocalWhisper => {}
    }

    if cancel.load(Ordering::Relaxed) {
        anyhow::bail!("Cancelled");
    }

    let ffmpeg = ensure_ffmpeg(http, data_dir, Some(&cancel), &|msg| {
        on_progress(0.02, msg, Vec::new(), None);
    })
    .await?;

    let local_whisper_assets = if req.stt_config.engine == SttEngine::LocalWhisper {
        let bin = ensure_whisper_cli(
            http,
            data_dir,
            req.stt_config.whisper_backend,
            Some(&cancel),
            &|msg| {
                on_progress(0.04, msg, Vec::new(), None);
            },
        )
        .await?;
        let model = ensure_whisper_model(
            http,
            data_dir,
            req.stt_config.whisper_model,
            Some(&cancel),
            &|msg| on_progress(0.06, msg, Vec::new(), None),
        )
        .await?;
        Some((bin, model))
    } else {
        None
    };

    let tmp_dir = stt_dir(data_dir)
        .join("tmp")
        .join(format!("{}_{}", cache_stem(&req.video_id), req.job_id));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir)?;

    let res = transcribe_chunks_inner(
        http,
        data_dir,
        &ffmpeg,
        local_whisper_assets.as_ref().map(|(b, m)| (b.as_path(), m.as_path())),
        &tmp_dir,
        &req,
        &cancel,
        &on_progress,
    )
    .await;

    let _ = std::fs::remove_dir_all(&tmp_dir);
    res
}

#[allow(clippy::too_many_arguments)]
async fn transcribe_single_chunk(
    http: &reqwest::Client,
    whisper_assets: Option<(&Path, &Path)>,
    tmp_dir: &Path,
    req: &SttRequest,
    gemini_candidates: &[String],
    idx: usize,
    chunk_path: &Path,
    chunk_start: f64,
    chunk_dur: f64,
) -> anyhow::Result<(Vec<TranscriptCue>, Option<String>, String)> {
    let res = match req.stt_config.engine {
        SttEngine::Gemini => {
            let bytes = std::fs::read(chunk_path)?;
            if gemini_candidates.is_empty() {
                anyhow::bail!("No Gemini model configured");
            }
            let mut raw_opt = None;
            let mut last_err = None;
            let mut tried = Vec::new();
            let mut used_label = String::new();
            for model_id in gemini_candidates {
                for attempt in 0..3 {
                    match call_gemini_audio(
                        http,
                        &req.ai_config.gemini_api_key,
                        model_id,
                        &bytes,
                        chunk_dur,
                        &req.stt_config.language,
                        &req.video_title,
                    )
                    .await
                    {
                        Ok(raw) => {
                            used_label = model_id.clone();
                            raw_opt = Some(raw);
                            break;
                        }
                        Err(err) => {
                            if err.rotatable && attempt < 2 {
                                let wait_secs = if attempt == 0 { 2 } else { 6 };
                                tokio::time::sleep(Duration::from_secs(wait_secs)).await;
                                continue;
                            }
                            tried.push(format!("{model_id} ({})", err.short_reason));
                            last_err = Some(err.message);
                            if !err.rotatable {
                                let msg = last_err
                                    .unwrap_or_else(|| "Gemini transcription failed".to_owned());
                                anyhow::bail!("{msg}");
                            }
                            break;
                        }
                    }
                }
                if raw_opt.is_some() {
                    break;
                }
            }
            let raw = raw_opt.ok_or_else(|| {
                if tried.len() > 1 {
                    anyhow::anyhow!("All Gemini models failed: {}", tried.join(" · "))
                } else {
                    anyhow::anyhow!(
                        "{}",
                        last_err.unwrap_or_else(|| "Gemini transcription failed".to_owned())
                    )
                }
            })?;
            let (cues, lang) = parse_gemini_audio_cues_json(&raw, chunk_start, chunk_dur)?;
            (cues, lang, used_label)
        }
        SttEngine::OpenAiWhisper => {
            let bytes = std::fs::read(chunk_path)?;
            let stt_model = if req.stt_config.openai_stt_model.trim().is_empty() {
                "whisper-1"
            } else {
                req.stt_config.openai_stt_model.trim()
            };
            let (cues, lang) = call_openai_whisper(
                http,
                &req.ai_config.openai_base_url,
                &req.ai_config.openai_api_key,
                stt_model,
                &req.stt_config.language,
                &bytes,
                chunk_start,
                chunk_dur,
            )
            .await?;
            (cues, lang, stt_model.to_owned())
        }
        SttEngine::LocalWhisper => {
            let (w_bin, w_model) =
                whisper_assets.ok_or_else(|| anyhow::anyhow!("Missing local Whisper assets"))?;
            let w_bin = w_bin.to_path_buf();
            let w_model = w_model.to_path_buf();
            let cp = chunk_path.to_path_buf();
            let out_pref = tmp_dir.join(format!("whisper_out_{idx:04}"));
            let lang = req.stt_config.language.clone();
            let label = format!("whisper.cpp · {}", req.stt_config.whisper_model.filename());
            let (cues, detected) = tokio::task::spawn_blocking(move || {
                run_local_whisper_chunk(&w_bin, &w_model, &cp, &out_pref, &lang, chunk_start)
            })
            .await??;
            (cues, detected, label)
        }
    };
    let _ = std::fs::remove_file(chunk_path);
    Ok(res)
}

#[allow(clippy::too_many_arguments)]
async fn transcribe_chunks_inner(
    http: &reqwest::Client,
    data_dir: &Path,
    ffmpeg: &Path,
    whisper_assets: Option<(&Path, &Path)>,
    tmp_dir: &Path,
    req: &SttRequest,
    cancel: &Arc<AtomicBool>,
    on_progress: &(impl Fn(f32, String, Vec<TranscriptCue>, Option<String>) + Send + Sync),
) -> anyhow::Result<(Vec<TranscriptCue>, Option<String>, String, bool)> {
    let mut input_source = req.audio_source.trim().to_owned();
    if input_source.is_empty() && !req.is_local_file {
        on_progress(0.08, "Downloading audio via yt-dlp...".to_owned(), Vec::new(), None);
        let dl = crate::ytdlp::download_raw_audio(
            http,
            data_dir,
            tmp_dir,
            req.cookie.as_deref(),
            &req.video_id,
        )
        .await?;
        input_source = dl.to_string_lossy().into_owned();
    }
    if input_source.is_empty() {
        anyhow::bail!("No audio source available for this video");
    }

    let mut total_dur = req.video_duration;
    if total_dur <= 1.0 {
        let ff = ffmpeg.to_path_buf();
        let src = input_source.clone();
        total_dur = tokio::task::spawn_blocking(move || probe_media_duration(&ff, &src))
            .await
            .ok()
            .flatten()
            .unwrap_or(0.0);
    }

    let chunk_secs = match req.stt_config.engine {
        SttEngine::Gemini => 240.0,
        SttEngine::OpenAiWhisper => 300.0,
        SttEngine::LocalWhisper => 240.0,
    };
    let wav_pcm = req.stt_config.engine == SttEngine::LocalWhisper;
    let ext = if wav_pcm { "wav" } else { "mp3" };
    let est_total_chunks = if total_dur > 1.0 {
        ((total_dur / chunk_secs).ceil() as usize).max(1)
    } else {
        1
    };

    let gemini_candidates: Vec<String> = req
        .ai_config
        .candidate_endpoints()
        .into_iter()
        .filter(|(p, _)| *p == AiProvider::Gemini)
        .map(|(_, m)| m)
        .collect();

    on_progress(
        0.08,
        "Extracting & splitting audio...".to_owned(),
        Vec::new(),
        None,
    );

    struct SegStopGuard(Arc<AtomicBool>);
    impl Drop for SegStopGuard {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }
    let seg_stop = Arc::new(AtomicBool::new(false));
    let _seg_guard = SegStopGuard(Arc::clone(&seg_stop));

    // Run a single streaming `ffmpeg -f segment` pass in the background so chunk 0 is ready
    // within ~1-2s while remaining audio continues streaming over one HTTP connection.
    let spawn_segmenter = |src: String| {
        let ff = ffmpeg.to_path_buf();
        let td = tmp_dir.to_path_buf();
        let ext_s = ext.to_owned();
        let c = Arc::clone(cancel);
        let s = Arc::clone(&seg_stop);
        let combined = Arc::new(AtomicBool::new(false));
        let done_flag = Arc::new(AtomicBool::new(false));
        let done_flag_w = Arc::clone(&done_flag);
        let handle = tokio::task::spawn_blocking(move || {
            let watcher_c = c;
            let watcher_s = s;
            let combined_w = Arc::clone(&combined);
            let watcher = std::thread::spawn(move || {
                while !combined_w.load(Ordering::Relaxed) {
                    if watcher_c.load(Ordering::Relaxed) || watcher_s.load(Ordering::Relaxed) {
                        combined_w.store(true, Ordering::Relaxed);
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(60));
                }
            });
            let res =
                run_ffmpeg_segmenter(&ff, &src, &td, chunk_secs, wav_pcm, &ext_s, &combined);
            combined.store(true, Ordering::Relaxed);
            let _ = watcher.join();
            done_flag_w.store(true, Ordering::Release);
            res
        });
        (done_flag, handle)
    };

    let (mut seg_done, mut seg_handle) = spawn_segmenter(input_source.clone());

    // Wait for either chunk_0000 to be finalized (chunk_0001 exists or segmenter finished).
    let chunk0 = tmp_dir.join(format!("chunk_0000.{ext}"));
    let chunk1 = tmp_dir.join(format!("chunk_0001.{ext}"));
    loop {
        if cancel.load(Ordering::Relaxed) {
            anyhow::bail!("Cancelled");
        }
        if chunk1.is_file() || seg_done.load(Ordering::Acquire) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }

    // If direct HTTP stream segmentation failed before producing chunk_0000, fall back to yt-dlp once.
    if !std::fs::metadata(&chunk0).is_ok_and(|m| m.len() >= 128) {
        let seg_res = (&mut seg_handle).await?;
        if !req.is_local_file && input_source.starts_with("http") {
            on_progress(
                0.08,
                "Fetching audio track via yt-dlp...".to_owned(),
                Vec::new(),
                None,
            );
            let dl = crate::ytdlp::download_raw_audio(
                http,
                data_dir,
                tmp_dir,
                req.cookie.as_deref(),
                &req.video_id,
            )
            .await?;
            input_source = dl.to_string_lossy().into_owned();
            if total_dur <= 1.0 {
                let ff2 = ffmpeg.to_path_buf();
                let src2 = input_source.clone();
                total_dur = tokio::task::spawn_blocking(move || probe_media_duration(&ff2, &src2))
                    .await
                    .ok()
                    .flatten()
                    .unwrap_or(0.0);
            }
            let (d2, h2) = spawn_segmenter(input_source.clone());
            seg_done = d2;
            seg_handle = h2;
            loop {
                if cancel.load(Ordering::Relaxed) {
                    anyhow::bail!("Cancelled");
                }
                if chunk1.is_file() || seg_done.load(Ordering::Acquire) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(80)).await;
            }
            if !std::fs::metadata(&chunk0).is_ok_and(|m| m.len() >= 128) {
                (&mut seg_handle).await??;
                anyhow::bail!("Audio extraction produced no output");
            }
        } else {
            seg_res?;
            anyhow::bail!("Audio extraction produced no output");
        }
    }

    let concurrency = match req.stt_config.engine {
        SttEngine::Gemini => 2,
        SttEngine::OpenAiWhisper => 3,
        SttEngine::LocalWhisper => 1,
    };
    let sem = Arc::new(Semaphore::new(concurrency));
    let mut join_set: JoinSet<anyhow::Result<(usize, anyhow::Result<(Vec<TranscriptCue>, Option<String>, String)>)>> =
        JoinSet::new();

    let mut next_spawn_idx = 0usize;
    let mut spawned_count = 0usize;
    let mut finished_count = 0usize;
    let mut next_emit_idx = 0usize;
    let mut consecutive_failures = 0usize;
    let mut last_chunk_err: Option<String> = None;
    let mut completed: BTreeMap<usize, Vec<TranscriptCue>> = BTreeMap::new();
    let mut all_cues: Vec<TranscriptCue> = Vec::new();
    let mut detected_lang: Option<String> = None;
    let mut engine_label = req.stt_config.engine.short_label().to_owned();
    let mut segmenter_joined = false;
    let whisper_owned = whisper_assets.map(|(b, m)| (b.to_path_buf(), m.to_path_buf()));

    loop {
        if cancel.load(Ordering::Relaxed) {
            join_set.abort_all();
            anyhow::bail!("Cancelled");
        }

        let is_seg_done = seg_done.load(Ordering::Acquire);
        if is_seg_done && !segmenter_joined {
            segmenter_joined = true;
            (&mut seg_handle).await??;
        }

        // Spawn newly finalized chunks (chunk `idx` is finalized once `idx + 1` exists or ffmpeg finished).
        while let Ok(permit) = sem.clone().try_acquire_owned() {
            let cur_path = tmp_dir.join(format!("chunk_{next_spawn_idx:04}.{ext}"));
            let next_path = tmp_dir.join(format!("chunk_{:04}.{ext}", next_spawn_idx + 1));
            let ready = cur_path.is_file() && (next_path.is_file() || is_seg_done);
            if !ready {
                drop(permit);
                break;
            }
            let idx = next_spawn_idx;
            next_spawn_idx += 1;
            spawned_count += 1;
            let chunk_start = idx as f64 * chunk_secs;
            let chunk_dur = if total_dur > 1.0 {
                (total_dur - chunk_start).min(chunk_secs).max(0.5)
            } else {
                chunk_secs
            };
            let http_c = http.clone();
            let td_c = tmp_dir.to_path_buf();
            let req_c = req.clone();
            let gc_c = gemini_candidates.clone();
            let wa_c = whisper_owned.clone();
            let cur_c = cur_path;
            join_set.spawn(async move {
                let _permit = permit;
                let wa_ref = wa_c.as_ref().map(|(b, m)| (b.as_path(), m.as_path()));
                let res = transcribe_single_chunk(
                    &http_c,
                    wa_ref,
                    &td_c,
                    &req_c,
                    &gc_c,
                    idx,
                    &cur_c,
                    chunk_start,
                    chunk_dur,
                )
                .await;
                Ok((idx, res))
            });
            if idx == 0 {
                let denom = est_total_chunks.max(spawned_count);
                on_progress(
                    0.12,
                    format!("Transcribing (0/{denom})..."),
                    all_cues.clone(),
                    detected_lang.clone(),
                );
            }
        }

        let all_spawned = is_seg_done
            && !tmp_dir
                .join(format!("chunk_{next_spawn_idx:04}.{ext}"))
                .is_file();
        if all_spawned && join_set.is_empty() {
            break;
        }

        tokio::select! {
            Some(joined) = join_set.join_next(), if !join_set.is_empty() => {
                let (idx, chunk_res) = joined??;
                finished_count += 1;
                match chunk_res {
                    Ok((cues, chunk_lang, lbl)) => {
                        consecutive_failures = 0;
                        if !lbl.is_empty() {
                            engine_label = lbl;
                        }
                        if detected_lang.is_none() {
                            detected_lang = chunk_lang;
                        }
                        completed.insert(idx, cues);
                    }
                    Err(err) => {
                        let msg = format!("{err:#}");
                        log::warn!("stt: chunk {idx} failed: {msg}");
                        if msg.contains("auth/key error") || msg.contains("API key is not configured") {
                            anyhow::bail!("{msg}");
                        }
                        consecutive_failures += 1;
                        last_chunk_err = Some(msg.clone());
                        if consecutive_failures >= 3 || (finished_count == 1 && next_spawn_idx <= 1) {
                            anyhow::bail!("{msg}");
                        }
                        // Skip isolated blocked/empty chunk (e.g. RECITATION on music) so long VODs complete.
                        completed.insert(idx, Vec::new());
                    }
                }
                while let Some(ordered_cues) = completed.remove(&next_emit_idx) {
                    all_cues.extend(ordered_cues);
                    next_emit_idx += 1;
                }
                let denom = if is_seg_done {
                    next_spawn_idx.max(1)
                } else {
                    est_total_chunks.max(next_spawn_idx)
                };
                let frac = (finished_count as f32 / denom as f32).clamp(0.12, 0.99);
                on_progress(
                    frac,
                    format!("Transcribed {finished_count}/{denom}"),
                    all_cues.clone(),
                    detected_lang.clone(),
                );
            }
            _ = tokio::time::sleep(Duration::from_millis(80)) => {}
        }
    }

    if all_cues.is_empty() {
        if let Some(err) = last_chunk_err {
            anyhow::bail!("{err}");
        }
        anyhow::bail!("No speech detected in audio");
    }

    save_cached_stt(
        data_dir,
        &req.video_id,
        &engine_label,
        detected_lang.as_deref(),
        &all_cues,
    );
    Ok((all_cues, detected_lang, engine_label, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gemini_audio_cues_with_chunk_offset_and_mmss() {
        let raw = r#"```json
        {
          "language": "id",
          "cues": [
            { "start": 1.2, "end": 4.5, "text": "Halo semuanya" },
            { "start": "01:05", "end": "01:09.5", "text": "Cerita malam ini" },
            { "start": 302.5, "end": 304.5, "text": "Over boundary cue" },
            { "start": 310.0, "end": 312.0, "text": "Way out of bounds" }
          ]
        }
        ```"#;
        let (cues, lang) =
            parse_gemini_audio_cues_json(raw, 150.0, 300.0).expect("valid gemini cues");
        assert_eq!(lang.as_deref(), Some("id"));
        assert_eq!(cues.len(), 3);
        assert!((cues[0].start_secs - 151.2).abs() < 1e-6);
        assert!((cues[1].start_secs - 215.0).abs() < 1e-6);
        assert!((cues[1].end_secs - 219.5).abs() < 1e-6);
        assert!((cues[2].start_secs - 452.5).abs() < 1e-6);
        assert!((cues[2].end_secs - 454.0).abs() < 1e-6);
    }

    #[test]
    fn salvages_cues_from_truncated_gemini_json() {
        let truncated = r#"{
          "language": "id",
          "cues": [
            { "start": 0.5, "end": 3.0, "text": "Baris satu" },
            { "start": 3.5, "end": 6.0, "text": "Baris dua dengan \"kutip\"" },
            { "start": 6.5, "end": 9.0, "text": "Terpotong di"#;
        let (cues, lang) =
            parse_gemini_audio_cues_json(truncated, 0.0, 240.0).expect("salvaged cues");
        assert_eq!(lang.as_deref(), Some("id"));
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].text, "Baris satu");
        assert!(cues[1].text.contains("Baris dua"));
    }

    #[test]
    fn parses_whisper_cpp_json_offsets_with_chunk_offset() {
        let raw = r#"{
          "result": { "language": "id" },
          "transcription": [
            { "offsets": { "from": 500, "to": 3200 }, "text": " Selamat datang " },
            { "offsets": { "from": 4000, "to": 7500 }, "text": "di live malam minggu" }
          ]
        }"#;
        let (cues, lang) = parse_whisper_cpp_json(raw, 240.0).expect("valid whisper json");
        assert_eq!(lang.as_deref(), Some("id"));
        assert_eq!(cues.len(), 2);
        assert!((cues[0].start_secs - 240.5).abs() < 1e-6);
        assert!((cues[0].end_secs - 243.2).abs() < 1e-6);
        assert_eq!(cues[0].text, "Selamat datang");
        assert!((cues[1].start_secs - 244.0).abs() < 1e-6);
    }

    #[test]
    fn picks_whisper_bin_x64_across_releases_when_latest_has_no_assets() {
        let releases = vec![
            json!({ "tag_name": "v1.9.6", "assets": [] }),
            json!({
                "tag_name": "b5907",
                "assets": [
                    { "name": "whisper-bin-win-cuda-12.4.0-x64.zip", "browser_download_url": "https://example/cuda.zip" },
                    { "name": "whisper-bin-x64.zip", "browser_download_url": "https://example/cpu.zip" },
                    { "name": "whisper-blas-bin-x64.zip", "browser_download_url": "https://example/blas.zip" }
                ]
            }),
        ];
        assert_eq!(
            pick_whisper_win_x64_asset_url(&releases, WhisperBackend::Cpu).as_deref(),
            Some("https://example/blas.zip")
        );
        assert_eq!(
            pick_whisper_win_x64_asset_url(&releases, WhisperBackend::NvidiaCuda).as_deref(),
            Some("https://example/cuda.zip")
        );
    }

    #[test]
    fn default_stt_config_uses_base_whisper_model() {
        let cfg = SttConfig::default();
        assert_eq!(cfg.whisper_model, WhisperModelPreset::Base);
        assert_eq!(WhisperModelPreset::default(), WhisperModelPreset::Base);
    }
}
