use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_APP_LOG_BYTES: u64 = 2 * 1024 * 1024;
const HANG_WARN_SECS: u64 = 3;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiPhase {
    Idle = 0,
    RetireMpvGl = 1,
    DrainBackend = 2,
    HandleInputAndShell = 3,
    PollPlayback = 4,
    AmbientBackdrop = 5,
    DrawPage = 6,
    MpvGlRender = 7,
    MpvGlDestroy = 8,
    MpvCreate = 9,
}

impl UiPhase {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::RetireMpvGl,
            2 => Self::DrainBackend,
            3 => Self::HandleInputAndShell,
            4 => Self::PollPlayback,
            5 => Self::AmbientBackdrop,
            6 => Self::DrawPage,
            7 => Self::MpvGlRender,
            8 => Self::MpvGlDestroy,
            9 => Self::MpvCreate,
            _ => Self::Idle,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::RetireMpvGl => "RetireMpvGl",
            Self::DrainBackend => "DrainBackend",
            Self::HandleInputAndShell => "HandleInputAndShell",
            Self::PollPlayback => "PollPlayback",
            Self::AmbientBackdrop => "AmbientBackdrop",
            Self::DrawPage => "DrawPage",
            Self::MpvGlRender => "MpvGlRender",
            Self::MpvGlDestroy => "MpvGlDestroy",
            Self::MpvCreate => "MpvCreate",
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiSubPhase {
    None = 0,
    TopBar = 1,
    Sidebar = 2,
    PageContent = 3,
    WatchTabBar = 4,
    WatchVideoSurface = 5,
    WatchMetadata = 6,
    WatchComments = 7,
    WatchRelatedUpNext = 8,
    WatchRelatedQueue = 9,
    WatchRelatedLiveChat = 10,
    WatchRelatedTranscript = 11,
    HoverPreview = 12,
    MiniPlayer = 13,
    Modals = 14,
    ToastAndNav = 15,
    PageHome = 16,
    PageSettings = 17,
    PagePlaylists = 18,
    PageOther = 19,
    WinPip = 20,
    InputShortcuts = 21,
    InputOsMedia = 22,
    InputWinShell = 23,
    PollSleepTimer = 24,
    PollShorts = 25,
    PollBgTabs = 26,
    PollMpvState = 27,
    PollProxyCheck = 28,
    PollAbrAndDecoder = 29,
    PollFlushDisk = 30,
    PollLiveChat = 31,
    PollSponsorBlock = 32,
    PollAutoplay = 33,
    PollOsMedia = 34,
}

impl UiSubPhase {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::TopBar,
            2 => Self::Sidebar,
            3 => Self::PageContent,
            4 => Self::WatchTabBar,
            5 => Self::WatchVideoSurface,
            6 => Self::WatchMetadata,
            7 => Self::WatchComments,
            8 => Self::WatchRelatedUpNext,
            9 => Self::WatchRelatedQueue,
            10 => Self::WatchRelatedLiveChat,
            11 => Self::WatchRelatedTranscript,
            12 => Self::HoverPreview,
            13 => Self::MiniPlayer,
            14 => Self::Modals,
            15 => Self::ToastAndNav,
            16 => Self::PageHome,
            17 => Self::PageSettings,
            18 => Self::PagePlaylists,
            19 => Self::PageOther,
            20 => Self::WinPip,
            21 => Self::InputShortcuts,
            22 => Self::InputOsMedia,
            23 => Self::InputWinShell,
            24 => Self::PollSleepTimer,
            25 => Self::PollShorts,
            26 => Self::PollBgTabs,
            27 => Self::PollMpvState,
            28 => Self::PollProxyCheck,
            29 => Self::PollAbrAndDecoder,
            30 => Self::PollFlushDisk,
            31 => Self::PollLiveChat,
            32 => Self::PollSponsorBlock,
            33 => Self::PollAutoplay,
            34 => Self::PollOsMedia,
            _ => Self::None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "",
            Self::TopBar => "TopBar",
            Self::Sidebar => "Sidebar",
            Self::PageContent => "PageContent",
            Self::WatchTabBar => "Watch:TabBar",
            Self::WatchVideoSurface => "Watch:VideoSurface",
            Self::WatchMetadata => "Watch:Metadata",
            Self::WatchComments => "Watch:Comments",
            Self::WatchRelatedUpNext => "Watch:UpNext",
            Self::WatchRelatedQueue => "Watch:Queue",
            Self::WatchRelatedLiveChat => "Watch:LiveChat",
            Self::WatchRelatedTranscript => "Watch:Transcript",
            Self::HoverPreview => "HoverPreview",
            Self::MiniPlayer => "MiniPlayer",
            Self::Modals => "Modals",
            Self::ToastAndNav => "ToastAndNav",
            Self::PageHome => "Page:Home",
            Self::PageSettings => "Page:Settings",
            Self::PagePlaylists => "Page:Playlists",
            Self::PageOther => "Page:Other",
            Self::WinPip => "WinPip",
            Self::InputShortcuts => "Shortcuts",
            Self::InputOsMedia => "OsMedia",
            Self::InputWinShell => "WinShell",
            Self::PollSleepTimer => "SleepTimer",
            Self::PollShorts => "Shorts",
            Self::PollBgTabs => "BgTabs",
            Self::PollMpvState => "MpvState",
            Self::PollProxyCheck => "ProxyCheck",
            Self::PollAbrAndDecoder => "AbrDecoder",
            Self::PollFlushDisk => "FlushDisk",
            Self::PollLiveChat => "LiveChat",
            Self::PollSponsorBlock => "SponsorBlock",
            Self::PollAutoplay => "Autoplay",
            Self::PollOsMedia => "OsMedia",
        }
    }
}

static EPOCH_START: OnceLock<Instant> = OnceLock::new();
static UI_THREAD_ID: OnceLock<std::thread::ThreadId> = OnceLock::new();
static UI_ACTIVE: AtomicBool = AtomicBool::new(false);
static UI_ENTERED_MS: AtomicU64 = AtomicU64::new(0);
static UI_PHASE: AtomicU8 = AtomicU8::new(UiPhase::Idle as u8);
static UI_SUBPHASE: AtomicU8 = AtomicU8::new(UiSubPhase::None as u8);
static UI_STALLED: AtomicBool = AtomicBool::new(false);
static UI_CONTEXT: OnceLock<Mutex<String>> = OnceLock::new();
static WATCHDOG_STARTED: AtomicBool = AtomicBool::new(false);

fn format_phase_label(phase: UiPhase, sub: UiSubPhase) -> String {
    let s = sub.as_str();
    if s.is_empty() {
        phase.as_str().to_owned()
    } else {
        format!("{}/{s}", phase.as_str())
    }
}

fn monotonic_ms() -> u64 {
    EPOCH_START
        .get_or_init(Instant::now)
        .elapsed()
        .as_millis() as u64
}

fn ui_context_slot() -> &'static Mutex<String> {
    UI_CONTEXT.get_or_init(|| Mutex::new(String::new()))
}

pub fn set_ui_context(summary: &str) {
    if let Ok(mut g) = ui_context_slot().try_lock() {
        g.clear();
        g.push_str(summary);
    }
}

pub fn ui_context_snapshot() -> String {
    ui_context_slot()
        .try_lock()
        .map(|g| g.clone())
        .unwrap_or_else(|_| "<busy>".to_owned())
}

pub fn ui_frame_begin(context_summary: &str) {
    let _ = UI_THREAD_ID.set(std::thread::current().id());
    set_ui_context(context_summary);
    UI_ENTERED_MS.store(monotonic_ms(), Ordering::Release);
    UI_PHASE.store(UiPhase::RetireMpvGl as u8, Ordering::Release);
    UI_SUBPHASE.store(UiSubPhase::None as u8, Ordering::Release);
    UI_ACTIVE.store(true, Ordering::Release);
}

pub struct UiFrameGuard;

impl UiFrameGuard {
    pub fn begin(context_summary: &str) -> Self {
        ui_frame_begin(context_summary);
        Self
    }
}

impl Drop for UiFrameGuard {
    fn drop(&mut self) {
        ui_frame_end();
    }
}

pub fn set_ui_phase(phase: UiPhase) {
    UI_PHASE.store(phase as u8, Ordering::Release);
    UI_SUBPHASE.store(UiSubPhase::None as u8, Ordering::Release);
}

pub fn set_ui_subphase(sub: UiSubPhase) {
    UI_SUBPHASE.store(sub as u8, Ordering::Release);
}

pub fn ui_frame_end() {
    let entered = UI_ENTERED_MS.load(Ordering::Acquire);
    let elapsed_ms = monotonic_ms().saturating_sub(entered);
    let last_phase = UiPhase::from_u8(UI_PHASE.load(Ordering::Acquire));
    let last_sub = UiSubPhase::from_u8(UI_SUBPHASE.load(Ordering::Acquire));
    UI_ACTIVE.store(false, Ordering::Release);
    UI_PHASE.store(UiPhase::Idle as u8, Ordering::Release);
    UI_SUBPHASE.store(UiSubPhase::None as u8, Ordering::Release);

    if UI_STALLED.swap(false, Ordering::AcqRel) {
        log::warn!(
            "UI thread recovered after {:.2}s (last_phase={}, {})",
            elapsed_ms as f64 / 1000.0,
            format_phase_label(last_phase, last_sub),
            ui_context_snapshot()
        );
    } else if elapsed_ms >= 350 {
        log::warn!(
            "Slow UI frame: {}ms (last_phase={}, {})",
            elapsed_ms,
            format_phase_label(last_phase, last_sub),
            ui_context_snapshot()
        );
    }
}

/// RAII phase guard used around GL callbacks (`MpvGlRender`, `MpvGlDestroy`, `MpvCreate`)
/// so the watchdog can pinpoint stalls even outside `eframe::App::ui()`.
/// Background threads (e.g. off-thread `MpvPlayer::drop`) are ignored so they never
/// clobber the main UI thread's watchdog state.
pub struct UiPhaseGuard {
    active_on_ui_thread: bool,
    prev_phase: u8,
    prev_subphase: u8,
    was_active: bool,
    started_ms: u64,
    phase: UiPhase,
    warn_threshold_ms: u64,
}

impl UiPhaseGuard {
    pub fn enter(phase: UiPhase, warn_threshold_ms: u64) -> Self {
        let on_ui_thread = UI_THREAD_ID
            .get()
            .is_none_or(|id| *id == std::thread::current().id());
        if !on_ui_thread {
            return Self {
                active_on_ui_thread: false,
                prev_phase: 0,
                prev_subphase: 0,
                was_active: false,
                started_ms: 0,
                phase,
                warn_threshold_ms,
            };
        }
        let now = monotonic_ms();
        let was_active = UI_ACTIVE.swap(true, Ordering::AcqRel);
        if !was_active {
            UI_ENTERED_MS.store(now, Ordering::Release);
        }
        let prev_phase = UI_PHASE.swap(phase as u8, Ordering::AcqRel);
        let prev_subphase = UI_SUBPHASE.swap(UiSubPhase::None as u8, Ordering::AcqRel);
        Self {
            active_on_ui_thread: true,
            prev_phase,
            prev_subphase,
            was_active,
            started_ms: now,
            phase,
            warn_threshold_ms,
        }
    }
}

impl Drop for UiPhaseGuard {
    fn drop(&mut self) {
        if !self.active_on_ui_thread {
            return;
        }
        let elapsed = monotonic_ms().saturating_sub(self.started_ms);
        UI_PHASE.store(self.prev_phase, Ordering::Release);
        UI_SUBPHASE.store(self.prev_subphase, Ordering::Release);
        if !self.was_active {
            UI_ACTIVE.store(false, Ordering::Release);
            if UI_STALLED.swap(false, Ordering::AcqRel) {
                log::warn!(
                    "UI/GL thread recovered from {} after {:.2}s ({})",
                    self.phase.as_str(),
                    elapsed as f64 / 1000.0,
                    ui_context_snapshot()
                );
                return;
            }
        }
        if elapsed >= self.warn_threshold_ms {
            log::warn!(
                "Slow {}: {}ms ({})",
                self.phase.as_str(),
                elapsed,
                ui_context_snapshot()
            );
        }
    }
}

pub fn start_ui_watchdog(data_dir: PathBuf) {
    if WATCHDOG_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let _ = EPOCH_START.set(Instant::now());
    let hang_log = data_dir.join("hang.log");
    let _ = std::thread::Builder::new()
        .name("yt-rust-watchdog".into())
        .spawn(move || {
            let mut last_report_sec: u64 = 0;
            loop {
                std::thread::sleep(Duration::from_millis(500));
                if !UI_ACTIVE.load(Ordering::Acquire) {
                    last_report_sec = 0;
                    continue;
                }
                let entered = UI_ENTERED_MS.load(Ordering::Acquire);
                let elapsed_ms = monotonic_ms().saturating_sub(entered);
                let elapsed_sec = elapsed_ms / 1000;
                if elapsed_sec < HANG_WARN_SECS {
                    continue;
                }
                let should_emit = last_report_sec == 0
                    || (elapsed_sec >= 6 && last_report_sec < 6)
                    || (elapsed_sec >= 10 && elapsed_sec.saturating_sub(last_report_sec) >= 5);
                if !should_emit {
                    continue;
                }
                last_report_sec = elapsed_sec;
                UI_STALLED.store(true, Ordering::Release);
                let phase = UiPhase::from_u8(UI_PHASE.load(Ordering::Acquire));
                let sub = UiSubPhase::from_u8(UI_SUBPHASE.load(Ordering::Acquire));
                let ctx = ui_context_snapshot();
                let msg = format!(
                    "UI THREAD STALL ({:.1}s) phase={} ({})",
                    elapsed_ms as f64 / 1000.0,
                    format_phase_label(phase, sub),
                    ctx
                );
                log::error!("{msg}");
                if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&hang_log) {
                    let _ = writeln!(f, "[{}] {msg}", utc_timestamp_now());
                    let _ = f.flush();
                }
            }
        });
}

struct TeeLogger {
    app_level: log::LevelFilter,
    other_level: log::LevelFilter,
    file: Mutex<Option<File>>,
}

impl log::Log for TeeLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        let target = metadata.target();
        let max = if target.starts_with("yt_rust") {
            self.app_level
        } else {
            self.other_level
        };
        metadata.level() <= max
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "[{} {:<5} {}] {}\n",
            utc_timestamp_now(),
            record.level(),
            record.target(),
            record.args()
        );
        let _ = std::io::stderr().write_all(line.as_bytes());
        if let Ok(mut guard) = self.file.lock() {
            if let Some(f) = guard.as_mut() {
                let _ = f.write_all(line.as_bytes());
                let _ = f.flush();
            }
        }
    }

    fn flush(&self) {
        let _ = std::io::stderr().flush();
        if let Ok(mut guard) = self.file.lock() {
            if let Some(f) = guard.as_mut() {
                let _ = f.flush();
            }
        }
    }
}

pub fn init_logging(data_dir: &Path) -> PathBuf {
    let log_path = data_dir.join("app.log");
    if let Ok(meta) = std::fs::metadata(&log_path) {
        if meta.len() >= MAX_APP_LOG_BYTES {
            let old_path = data_dir.join("app.log.old");
            let _ = std::fs::remove_file(&old_path);
            let _ = std::fs::rename(&log_path, &old_path);
        }
    }
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .ok();

    let env_raw = std::env::var("RUST_LOG").unwrap_or_default();
    let (app_level, other_level) = parse_log_levels(&env_raw);
    let max_level = app_level.max(other_level);

    let logger = Box::new(TeeLogger {
        app_level,
        other_level,
        file: Mutex::new(file),
    });
    if log::set_boxed_logger(logger).is_ok() {
        log::set_max_level(max_level);
    }
    log_path
}

fn parse_log_levels(spec: &str) -> (log::LevelFilter, log::LevelFilter) {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return (log::LevelFilter::Info, log::LevelFilter::Warn);
    }
    let parse_one = |s: &str| match s.trim().to_ascii_lowercase().as_str() {
        "off" => Some(log::LevelFilter::Off),
        "error" => Some(log::LevelFilter::Error),
        "warn" => Some(log::LevelFilter::Warn),
        "info" => Some(log::LevelFilter::Info),
        "debug" => Some(log::LevelFilter::Debug),
        "trace" => Some(log::LevelFilter::Trace),
        _ => None,
    };
    if let Some(lvl) = parse_one(trimmed) {
        return (lvl, lvl.min(log::LevelFilter::Warn));
    }
    let mut app = log::LevelFilter::Info;
    let mut app_explicit = false;
    let mut other = log::LevelFilter::Warn;
    for part in trimmed.split(',') {
        if let Some((k, v)) = part.split_once('=') {
            if let Some(lvl) = parse_one(v) {
                if k.trim().starts_with("yt_rust") {
                    app = lvl;
                    app_explicit = true;
                } else {
                    other = lvl;
                }
            }
        } else if let Some(lvl) = parse_one(part) {
            if !app_explicit {
                app = lvl;
            }
            other = lvl;
        }
    }
    (app, other)
}

fn utc_timestamp_now() -> String {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = dur.as_secs();
    let ms = dur.subsec_millis();
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let h = sod / 3600;
    let m = (sod % 3600) / 60;
    let s = sod % 60;
    let (y, mo, d) = civil_from_days(days);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}.{ms:03}Z")
}

/// Howard Hinnant's civil-from-days algorithm (days since 1970-01-01 -> (year, month, day)).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + i64::from(m <= 2);
    (y, m as u32, d as u32)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HealthLevel {
    Ok,
    Warn,
    Error,
    Info,
}

#[derive(Clone, Debug)]
pub struct HealthCheckItem {
    pub name: String,
    pub status: String,
    pub detail: String,
    pub level: HealthLevel,
}

#[derive(Clone, Debug, Default)]
pub struct CacheUsage {
    pub playback_cache_bytes: u64,
    pub ytdlp_cache_bytes: u64,
    pub ejs_bytes: u64,
    pub webview_bytes: u64,
    pub logs_bytes: u64,
    pub total_bytes: u64,
    pub app_log_exists: bool,
    pub hang_log_lines: usize,
    pub crash_log_exists: bool,
}

#[derive(Clone, Debug)]
pub struct DiagnosticsSnapshot {
    pub checked_at: String,
    pub libmpv: HealthCheckItem,
    pub ytdlp: HealthCheckItem,
    pub quickjs: HealthCheckItem,
    pub webview: HealthCheckItem,
    pub sponsorblock: HealthCheckItem,
    pub cache: CacheUsage,
    pub recent_log_tail: String,
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn dir_size_recursive(path: &Path, depth: u8) -> u64 {
    if depth == 0 {
        return 0;
    }
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.file_type().is_symlink() {
        return 0;
    }
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    let mut sum = 0u64;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            sum = sum.saturating_add(dir_size_recursive(&entry.path(), depth - 1));
        }
    }
    sum
}

pub fn dir_size_bytes(path: &Path) -> u64 {
    dir_size_recursive(path, 12)
}

pub fn scan_cache_usage(data_dir: &Path) -> CacheUsage {
    let playback_cache_bytes = dir_size_bytes(&data_dir.join("playback-cache"));
    let ytdlp_cache_bytes = dir_size_bytes(&data_dir.join("ytdlp-cache"));
    let ejs_bytes = dir_size_bytes(&data_dir.join("ejs"));
    let webview_bytes = dir_size_bytes(&data_dir.join("login-webview"))
        .saturating_add(dir_size_bytes(&data_dir.join("potoken_webview")));

    let mut logs_bytes = 0u64;
    if let Ok(entries) = std::fs::read_dir(data_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                if name.ends_with(".log") || name.ends_with(".log.old") {
                    if let Ok(m) = entry.metadata() {
                        if m.is_file() {
                            logs_bytes = logs_bytes.saturating_add(m.len());
                        }
                    }
                }
            }
        }
    }

    let app_log_exists = data_dir.join("app.log").is_file();
    let crash_log_exists = data_dir.join("crash.log").is_file();
    let hang_log_lines = std::fs::read_to_string(data_dir.join("hang.log"))
        .map(|s| s.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0);

    let total_bytes = playback_cache_bytes
        .saturating_add(ytdlp_cache_bytes)
        .saturating_add(ejs_bytes)
        .saturating_add(webview_bytes)
        .saturating_add(logs_bytes);

    CacheUsage {
        playback_cache_bytes,
        ytdlp_cache_bytes,
        ejs_bytes,
        webview_bytes,
        logs_bytes,
        total_bytes,
        app_log_exists,
        hang_log_lines,
        crash_log_exists,
    }
}

/// Removes temporary playback and yt-dlp cache files while leaving auth, settings,
/// downloads, and installed binaries untouched. Returns estimated bytes freed.
pub fn clear_temp_caches(data_dir: &Path) -> u64 {
    let mut freed = 0u64;
    for sub in ["playback-cache", "ytdlp-cache", "thumbs"] {
        let dir = data_dir.join(sub);
        if !dir.is_dir() {
            continue;
        }
        let before = dir_size_bytes(&dir);
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    let _ = std::fs::remove_dir_all(&p);
                } else {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
        let after = dir_size_bytes(&dir);
        freed = freed.saturating_add(before.saturating_sub(after));
    }
    freed
}

/// Reads the last `max_lines` lines from `app.log` (bounded to the trailing 64 KiB).
pub fn read_recent_logs(data_dir: &Path, max_lines: usize) -> String {
    use std::io::{Read, Seek, SeekFrom};
    if max_lines == 0 {
        return String::new();
    }
    let path = data_dir.join("app.log");
    let Ok(mut f) = File::open(&path) else {
        return String::new();
    };
    let Ok(meta) = f.metadata() else {
        return String::new();
    };
    const TAIL_BYTES: u64 = 64 * 1024;
    let len = meta.len();
    let start = len.saturating_sub(TAIL_BYTES);
    if start > 0 && f.seek(SeekFrom::Start(start)).is_err() {
        return String::new();
    }
    let mut buf = Vec::with_capacity((len - start).min(TAIL_BYTES) as usize);
    if f.read_to_end(&mut buf).is_err() {
        return String::new();
    }
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<&str> = text.lines().collect();
    // If we seeked mid-line, drop the partial first line when more lines exist.
    if start > 0 && lines.len() > 1 {
        lines.remove(0);
    }
    let skip = lines.len().saturating_sub(max_lines);
    lines[skip..].join("\n")
}

pub fn detect_webview_version() -> Result<String, String> {
    wry::webview_version().map_err(|e| e.to_string())
}

pub fn current_utc_timestamp() -> String {
    utc_timestamp_now()
}

pub fn build_diagnostics_report(
    snapshot: &DiagnosticsSnapshot,
    runtime_fields: &[(&str, String)],
) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "yt-rust v{} ({} / {})\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    out.push_str(&format!("Checked at: {}\n", snapshot.checked_at));
    if !runtime_fields.is_empty() {
        out.push_str("\n[Runtime]\n");
        for (k, v) in runtime_fields {
            out.push_str(&format!("- {k}: {v}\n"));
        }
    }
    out.push_str("\n[Health Checks]\n");
    for item in [
        &snapshot.libmpv,
        &snapshot.ytdlp,
        &snapshot.quickjs,
        &snapshot.webview,
        &snapshot.sponsorblock,
    ] {
        out.push_str(&format!(
            "- {}: {} ({})\n",
            item.name, item.status, item.detail
        ));
    }
    out.push_str("\n[Cache & Storage]\n");
    out.push_str(&format!(
        "- Total app cache & logs: {}\n",
        format_bytes(snapshot.cache.total_bytes)
    ));
    out.push_str(&format!(
        "- Playback cache: {}\n",
        format_bytes(snapshot.cache.playback_cache_bytes)
    ));
    out.push_str(&format!(
        "- yt-dlp cache: {}\n",
        format_bytes(snapshot.cache.ytdlp_cache_bytes)
    ));
    out.push_str(&format!(
        "- EJS solver: {}\n",
        format_bytes(snapshot.cache.ejs_bytes)
    ));
    out.push_str(&format!(
        "- WebView profiles: {}\n",
        format_bytes(snapshot.cache.webview_bytes)
    ));
    out.push_str(&format!(
        "- Logs: {} (hang entries: {}, crash.log: {})\n",
        format_bytes(snapshot.cache.logs_bytes),
        snapshot.cache.hang_log_lines,
        if snapshot.cache.crash_log_exists {
            "present"
        } else {
            "none"
        }
    ));
    if !snapshot.recent_log_tail.trim().is_empty() {
        out.push_str("\n[Recent app.log]\n");
        out.push_str(snapshot.recent_log_tail.trim_end());
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_unix_days_to_utc_calendar_date() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(parse_log_levels(""), (log::LevelFilter::Info, log::LevelFilter::Warn));
        assert_eq!(
            parse_log_levels("yt_rust=debug,warn"),
            (log::LevelFilter::Debug, log::LevelFilter::Warn)
        );
    }

    #[test]
    fn formats_byte_sizes_human_readably() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.00 GB");
    }

    #[test]
    fn scans_reads_clears_caches_and_builds_report() {
        let base = std::env::temp_dir().join(format!(
            "yt-rust-diag-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(base.join("playback-cache"));
        let _ = std::fs::create_dir_all(base.join("ytdlp-cache"));
        let _ = std::fs::create_dir_all(base.join("ejs"));
        std::fs::write(base.join("playback-cache").join("chunk.bin"), vec![1u8; 2048]).unwrap();
        std::fs::write(base.join("ytdlp-cache").join("sig.json"), vec![2u8; 1024]).unwrap();
        std::fs::write(base.join("ejs").join("solver.js"), vec![3u8; 512]).unwrap();
        std::fs::write(base.join("app.log"), "line1\nline2\nline3\nline4\n").unwrap();
        std::fs::write(base.join("hang.log"), "[t] stall 1\n").unwrap();

        let usage = scan_cache_usage(&base);
        assert_eq!(usage.playback_cache_bytes, 2048);
        assert_eq!(usage.ytdlp_cache_bytes, 1024);
        assert_eq!(usage.ejs_bytes, 512);
        assert!(usage.app_log_exists);
        assert_eq!(usage.hang_log_lines, 1);
        assert!(!usage.crash_log_exists);
        assert!(usage.total_bytes >= 3584);

        let tail = read_recent_logs(&base, 2);
        assert_eq!(tail, "line3\nline4");

        let snap = DiagnosticsSnapshot {
            checked_at: "2026-01-01T00:00:00.000Z".into(),
            libmpv: HealthCheckItem {
                name: "libmpv".into(),
                status: "Ready".into(),
                detail: "libmpv-2.dll".into(),
                level: HealthLevel::Ok,
            },
            ytdlp: HealthCheckItem {
                name: "yt-dlp".into(),
                status: "Ready".into(),
                detail: "2026.01.01".into(),
                level: HealthLevel::Ok,
            },
            quickjs: HealthCheckItem {
                name: "QuickJS / EJS".into(),
                status: "Ready".into(),
                detail: "v0.1.0".into(),
                level: HealthLevel::Ok,
            },
            webview: HealthCheckItem {
                name: "WebView2 / PO Token".into(),
                status: "Available".into(),
                detail: "131.0".into(),
                level: HealthLevel::Ok,
            },
            sponsorblock: HealthCheckItem {
                name: "SponsorBlock API".into(),
                status: "Reachable".into(),
                detail: "42 ms".into(),
                level: HealthLevel::Ok,
            },
            cache: usage,
            recent_log_tail: tail,
        };
        let report = build_diagnostics_report(&snap, &[("hwdec", "auto-copy".into())]);
        assert!(report.contains("yt-rust v"));
        assert!(report.contains("hwdec: auto-copy"));
        assert!(report.contains("SponsorBlock API: Reachable (42 ms)"));
        assert!(report.contains("line3\nline4"));

        let freed = clear_temp_caches(&base);
        assert_eq!(freed, 3072);
        assert_eq!(scan_cache_usage(&base).playback_cache_bytes, 0);
        assert_eq!(scan_cache_usage(&base).ejs_bytes, 512);

        let _ = std::fs::remove_dir_all(&base);
    }
}
