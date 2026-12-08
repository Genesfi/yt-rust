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

static EPOCH_START: OnceLock<Instant> = OnceLock::new();
static UI_ACTIVE: AtomicBool = AtomicBool::new(false);
static UI_ENTERED_MS: AtomicU64 = AtomicU64::new(0);
static UI_PHASE: AtomicU8 = AtomicU8::new(UiPhase::Idle as u8);
static UI_STALLED: AtomicBool = AtomicBool::new(false);
static UI_CONTEXT: OnceLock<Mutex<String>> = OnceLock::new();
static WATCHDOG_STARTED: AtomicBool = AtomicBool::new(false);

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
    set_ui_context(context_summary);
    UI_ENTERED_MS.store(monotonic_ms(), Ordering::Release);
    UI_PHASE.store(UiPhase::RetireMpvGl as u8, Ordering::Release);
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
}

pub fn ui_frame_end() {
    let entered = UI_ENTERED_MS.load(Ordering::Acquire);
    let elapsed_ms = monotonic_ms().saturating_sub(entered);
    let last_phase = UiPhase::from_u8(UI_PHASE.load(Ordering::Acquire));
    UI_ACTIVE.store(false, Ordering::Release);
    UI_PHASE.store(UiPhase::Idle as u8, Ordering::Release);

    if UI_STALLED.swap(false, Ordering::AcqRel) {
        log::warn!(
            "UI thread recovered after {:.2}s (last_phase={}, {})",
            elapsed_ms as f64 / 1000.0,
            last_phase.as_str(),
            ui_context_snapshot()
        );
    } else if elapsed_ms >= 350 {
        log::warn!(
            "Slow UI frame: {}ms (last_phase={}, {})",
            elapsed_ms,
            last_phase.as_str(),
            ui_context_snapshot()
        );
    }
}

/// RAII phase guard used around GL callbacks (`MpvGlRender`, `MpvGlDestroy`, `MpvCreate`)
/// so the watchdog can pinpoint stalls even outside `eframe::App::ui()`.
pub struct UiPhaseGuard {
    prev_phase: u8,
    was_active: bool,
    started_ms: u64,
    phase: UiPhase,
    warn_threshold_ms: u64,
}

impl UiPhaseGuard {
    pub fn enter(phase: UiPhase, warn_threshold_ms: u64) -> Self {
        let now = monotonic_ms();
        let was_active = UI_ACTIVE.swap(true, Ordering::AcqRel);
        if !was_active {
            UI_ENTERED_MS.store(now, Ordering::Release);
        }
        let prev_phase = UI_PHASE.swap(phase as u8, Ordering::AcqRel);
        Self {
            prev_phase,
            was_active,
            started_ms: now,
            phase,
            warn_threshold_ms,
        }
    }
}

impl Drop for UiPhaseGuard {
    fn drop(&mut self) {
        let elapsed = monotonic_ms().saturating_sub(self.started_ms);
        UI_PHASE.store(self.prev_phase, Ordering::Release);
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
                let ctx = ui_context_snapshot();
                let msg = format!(
                    "UI THREAD STALL ({:.1}s) phase={} ({})",
                    elapsed_ms as f64 / 1000.0,
                    phase.as_str(),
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
}
