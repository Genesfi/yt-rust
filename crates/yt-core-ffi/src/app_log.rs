use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;
const TAIL_READ_BYTES: u64 = 64 * 1024;

static LOG_STATE: OnceLock<Mutex<LogSink>> = OnceLock::new();
static APP_LOGGER: OnceLock<AppTeeLogger> = OnceLock::new();

struct LogSink {
    path: PathBuf,
    file: Option<File>,
}

impl LogSink {
    fn open(path: PathBuf) -> Self {
        let file = OpenOptions::new().create(true).append(true).open(&path).ok();
        Self { path, file }
    }

    fn write_line(&mut self, line: &str) {
        if self.file.is_none() {
            self.file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)
                .ok();
        }
        if let Some(f) = &mut self.file {
            if let Ok(meta) = f.metadata() {
                if meta.len() >= MAX_LOG_BYTES {
                    let old = self.path.with_extension("log.old");
                    let _ = f.flush();
                    self.file = None;
                    let _ = std::fs::remove_file(&old);
                    let _ = std::fs::rename(&self.path, &old);
                    self.file = OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(&self.path)
                        .ok();
                }
            }
        }
        if let Some(f) = &mut self.file {
            let _ = writeln!(f, "{line}");
        }
    }
}

struct AppTeeLogger {
    #[cfg(target_os = "android")]
    android: android_logger::AndroidLogger,
}

impl log::Log for AppTeeLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        let tgt = metadata.target();
        if tgt.starts_with("yt_core") || tgt.starts_with("yt_rust") || tgt.starts_with("yt_core_ffi") {
            metadata.level() <= log::Level::Info
        } else {
            metadata.level() <= log::Level::Warn
        }
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        #[cfg(target_os = "android")]
        self.android.log(record);

        let line = format!(
            "[{} {} {}] {}",
            utc_now(),
            record.level(),
            record.target(),
            redact_secrets(&record.args().to_string())
        );
        if let Some(lock) = LOG_STATE.get() {
            if let Ok(mut sink) = lock.lock() {
                sink.write_line(&line);
            }
        }
    }

    fn flush(&self) {
        #[cfg(target_os = "android")]
        self.android.flush();
        if let Some(lock) = LOG_STATE.get() {
            if let Ok(mut sink) = lock.lock() {
                if let Some(f) = &mut sink.file {
                    let _ = f.flush();
                }
            }
        }
    }
}

pub fn init_app_logging(data_dir: &Path) {
    let log_path = data_dir.join("app.log");
    let _ = LOG_STATE.set(Mutex::new(LogSink::open(log_path)));
    let logger = APP_LOGGER.get_or_init(|| AppTeeLogger {
        #[cfg(target_os = "android")]
        android: android_logger::AndroidLogger::new(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                .with_tag("yt-rust-core"),
        ),
    });
    if log::set_logger(logger).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}

pub fn append_line(level: &str, tag: &str, message: &str) {
    let lvl = match level.trim().to_ascii_uppercase().as_str() {
        "ERROR" | "E" => "ERROR",
        "WARN" | "W" => "WARN",
        "DEBUG" | "D" => "DEBUG",
        _ => "INFO",
    };
    let line = format!("[{} {} {}] {}", utc_now(), lvl, tag, redact_secrets(message));
    if let Some(lock) = LOG_STATE.get() {
        if let Ok(mut sink) = lock.lock() {
            sink.write_line(&line);
        }
    }
}

pub fn read_recent_lines(data_dir: &Path, max_lines: usize) -> String {
    let path = data_dir.join("app.log");
    let Ok(mut f) = File::open(path) else {
        return String::new();
    };
    let len = f.metadata().map_or(0, |m| m.len());
    let start = len.saturating_sub(TAIL_READ_BYTES);
    let _ = f.seek(SeekFrom::Start(start));
    let mut buf = Vec::new();
    if f.read_to_end(&mut buf).is_err() {
        return String::new();
    }
    let text = String::from_utf8_lossy(&buf);
    let lines: Vec<&str> = text.lines().collect();
    let from = lines.len().saturating_sub(max_lines.max(1));
    lines[from..].join("\n")
}

pub fn clear_logs(data_dir: &Path) {
    if let Some(lock) = LOG_STATE.get() {
        if let Ok(mut sink) = lock.lock() {
            sink.file = None;
        }
    }
    let _ = std::fs::remove_file(data_dir.join("app.log"));
    let _ = std::fs::remove_file(data_dir.join("app.log.old"));
}

pub fn log_files_bytes(data_dir: &Path) -> u64 {
    let a = std::fs::metadata(data_dir.join("app.log")).map_or(0, |m| m.len());
    let b = std::fs::metadata(data_dir.join("app.log.old")).map_or(0, |m| m.len());
    a.saturating_add(b)
}

fn redact_secrets(input: &str) -> String {
    let mut out = input.to_owned();
    for needle in ["pot=", "poToken=", "key=", "refresh_token="] {
        while let Some(pos) = out.find(needle) {
            let val_start = pos + needle.len();
            let val_end = out[val_start..]
                .find(|c: char| c == '&' || c == ' ' || c == '"' || c == ',' || c == '\n')
                .map_or(out.len(), |off| val_start + off);
            if val_end > val_start && &out[val_start..val_end] != "<redacted>" {
                out.replace_range(val_start..val_end, "<redacted>");
            } else {
                break;
            }
        }
    }
    out
}

fn utc_now() -> String {
    let dur = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = dur.as_secs();
    let ms = dur.subsec_millis();
    let z = (secs / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + i64::from(m <= 2);
    let sod = secs % 86_400;
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{ms:03}Z",
        sod / 3600,
        (sod % 3600) / 60,
        sod % 60
    )
}
