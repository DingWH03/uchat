//! Persistent, leveled, rotating logging for Uchat server, admin and Flutter clients.
//!
//! # Design
//!
//! - **Non-blocking producers**: log macros format and enqueue lines via a bounded
//!   channel; a full queue drops records and reports the dropped count instead of
//!   stalling request/UI threads.
//! - **Background batching**: one writer thread batches records and flushes to
//!   `<log_dir>/<app_name>.log`.
//! - **Bounded storage**: active logs rotate by size, retained files are capped and
//!   rotated files older than `max_age_days` are pruned.
//! - **Shared configuration**: [`LogConfig`] reads `UCHAT_LOG_*` environment
//!   variables (with `RUST_LOG` as a level fallback) so all binaries and the
//!   Flutter bridge share the same implementation.
//! - **Diagnostics**: secrets are redacted from bounded log tails exposed to UI
//!   diagnostics; panics are captured through a process-wide panic hook.
#![warn(missing_docs)]

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use log::{Level, LevelFilter, Log, Metadata, Record};
use regex::Regex;

/// Severity threshold used by the persistent logger.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    /// Failures that require user attention or indicate broken invariants.
    Error,
    /// Recoverable problems and degraded behavior.
    Warn,
    /// High-level lifecycle events (default in release builds).
    Info,
    /// Diagnostic details useful during development (default in debug builds).
    Debug,
    /// Very verbose tracing for narrow investigations.
    Trace,
}

impl LogLevel {
    /// Parse a case-insensitive level name (`error`, `warn`, `info`, `debug`, `trace`).
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "error" | "err" => Some(Self::Error),
            "warn" | "warning" => Some(Self::Warn),
            "info" => Some(Self::Info),
            "debug" => Some(Self::Debug),
            "trace" => Some(Self::Trace),
            _ => None,
        }
    }

    /// Lowercase canonical name used in persisted log lines and environment values.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }

    /// Convert to the `log` crate's filter level.
    pub fn to_filter(self) -> LevelFilter {
        match self {
            Self::Error => LevelFilter::Error,
            Self::Warn => LevelFilter::Warn,
            Self::Info => LevelFilter::Info,
            Self::Debug => LevelFilter::Debug,
            Self::Trace => LevelFilter::Trace,
        }
    }
}

impl From<LogLevel> for Level {
    fn from(value: LogLevel) -> Self {
        match value {
            LogLevel::Error => Level::Error,
            LogLevel::Warn => Level::Warn,
            LogLevel::Info => Level::Info,
            LogLevel::Debug => Level::Debug,
            LogLevel::Trace => Level::Trace,
        }
    }
}

/// Emit a log record through the process-wide logger. Used by Flutter/UI log
/// forwarding so every platform shares one formatting/filtering path.
pub fn log_with_level(level: LogLevel, target: &str, message: &str) {
    let target = target.trim();
    let target = if target.is_empty() {
        "uchat::ui"
    } else {
        target
    };
    log::logger().log(
        &log::Record::builder()
            .args(format_args!("{message}"))
            .level(level.into())
            .target(target)
            .build(),
    );
}

/// Configuration for the process-wide persistent logger.
#[derive(Clone, Debug)]
pub struct LogConfig {
    /// Base file name (`<app_name>.log`); rotated files use the same prefix.
    pub app_name: String,
    /// Log directory. `None` disables file output while keeping console output.
    pub dir: Option<PathBuf>,
    /// Minimum severity accepted by the logger.
    pub level: LogLevel,
    /// Whether records are mirrored to stderr in addition to the file.
    pub console: bool,
    /// Maximum size of a single log file before rotation.
    pub max_file_bytes: u64,
    /// Maximum number of log files including the active file.
    pub max_files: usize,
    /// Rotated files older than this many days are deleted.
    pub max_age_days: u64,
    /// Capacity of the non-blocking producer queue.
    pub queue_capacity: usize,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            app_name: "uchat".into(),
            dir: None,
            level: if cfg!(debug_assertions) {
                LogLevel::Debug
            } else {
                LogLevel::Info
            },
            console: cfg!(debug_assertions),
            max_file_bytes: 5 * 1024 * 1024,
            max_files: 5,
            max_age_days: 7,
            queue_capacity: 2048,
        }
    }
}

impl LogConfig {
    /// Apply `UCHAT_LOG_*` (and `RUST_LOG` level fallback) overrides to this config.
    ///
    /// Environment keys: `UCHAT_LOG_LEVEL` / `RUST_LOG`, `UCHAT_LOG_DIR`,
    /// `UCHAT_LOG_CONSOLE`, `UCHAT_LOG_MAX_BYTES`, `UCHAT_LOG_MAX_FILES`,
    /// `UCHAT_LOG_MAX_AGE_DAYS`, `UCHAT_LOG_QUEUE_CAPACITY`.
    pub fn apply_env_overrides(&mut self) {
        if let Ok(value) = std::env::var("UCHAT_LOG_LEVEL")
            && let Some(level) = parse_level_env(&value)
        {
            self.level = level;
        } else if let Ok(value) = std::env::var("RUST_LOG")
            && let Some(level) = parse_level_env(&value)
        {
            self.level = level;
        }
        if let Ok(value) = std::env::var("UCHAT_LOG_DIR") {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                self.dir = None;
            } else {
                self.dir = Some(PathBuf::from(trimmed));
            }
        }
        if let Ok(value) = std::env::var("UCHAT_LOG_CONSOLE") {
            self.console = matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            );
        }
        if let Ok(value) = std::env::var("UCHAT_LOG_MAX_BYTES")
            && let Ok(parsed) = value.trim().parse::<u64>()
        {
            self.max_file_bytes = parsed.max(64 * 1024);
        }
        if let Ok(value) = std::env::var("UCHAT_LOG_MAX_FILES")
            && let Ok(parsed) = value.trim().parse::<usize>()
        {
            self.max_files = parsed.clamp(1, 64);
        }
        if let Ok(value) = std::env::var("UCHAT_LOG_MAX_AGE_DAYS")
            && let Ok(parsed) = value.trim().parse::<u64>()
        {
            self.max_age_days = parsed.clamp(1, 365);
        }
        if let Ok(value) = std::env::var("UCHAT_LOG_QUEUE_CAPACITY")
            && let Ok(parsed) = value.trim().parse::<usize>()
        {
            self.queue_capacity = parsed.clamp(64, 65_536);
        }
    }

    /// Build a configuration from defaults plus environment overrides.
    pub fn from_env(
        app_name: &str,
        dir: Option<PathBuf>,
        default_level: LogLevel,
        default_console: bool,
    ) -> Self {
        let mut config = Self {
            app_name: app_name.to_string(),
            dir,
            level: default_level,
            console: default_console,
            ..Self::default()
        };
        config.apply_env_overrides();
        config
    }

    /// Age threshold after which rotated files are removed.
    pub fn max_age(&self) -> Duration {
        Duration::from_secs(self.max_age_days.saturating_mul(24 * 60 * 60))
    }

    /// Path of the active append-only log file, if file logging is configured.
    pub fn active_path(&self) -> Option<PathBuf> {
        self.dir
            .as_ref()
            .map(|dir| dir.join(format!("{}.log", self.app_name)))
    }
}

fn parse_level_env(value: &str) -> Option<LogLevel> {
    if let Some(level) = LogLevel::parse(value) {
        return Some(level);
    }
    // Tolerate env_logger-style directives such as `uchat_server=debug,info`:
    // pick the most verbose level present in the directive list.
    let mut chosen: Option<LogLevel> = None;
    for part in value.split(',') {
        let segment = part.rsplit('=').next().unwrap_or(part);
        if let Some(level) = LogLevel::parse(segment)
            && chosen.is_none_or(|current| level > current)
        {
            chosen = Some(level);
        }
    }
    chosen
}

enum Command {
    Line(String),
    Flush(SyncSender<()>),
    Shutdown,
}

struct FileSink {
    dir: PathBuf,
    app_name: String,
    max_file_bytes: u64,
    max_files: usize,
    max_age: Duration,
    file: Option<File>,
    size: u64,
}

impl FileSink {
    fn new(config: &LogConfig) -> Option<Self> {
        let dir = config.dir.clone()?;
        if let Err(err) = fs::create_dir_all(&dir) {
            eprintln!(
                "[log] failed to create log directory {}: {err}",
                dir.display()
            );
            return None;
        }
        let mut sink = Self {
            dir,
            app_name: config.app_name.clone(),
            max_file_bytes: config.max_file_bytes.max(64 * 1024),
            max_files: config.max_files.max(1),
            max_age: config.max_age(),
            file: None,
            size: 0,
        };
        sink.cleanup();
        sink.open_active(true);
        Some(sink)
    }

    fn active_path(&self) -> PathBuf {
        self.dir.join(format!("{}.log", self.app_name))
    }

    fn open_active(&mut self, rotate_if_large: bool) {
        let path = self.active_path();
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        if rotate_if_large && size >= self.max_file_bytes {
            self.rotate();
        }
        match OpenOptions::new().create(true).append(true).open(&path) {
            Ok(file) => {
                self.size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                self.file = Some(file);
                self.cleanup();
            }
            Err(err) => {
                eprintln!("[log] failed to open {}: {err}", path.display());
                self.file = None;
            }
        }
    }

    fn rotate(&mut self) {
        self.file.take();
        let active = self.active_path();
        if !active.exists() {
            return;
        }
        let stamp = epoch_millis();
        let mut rotated = self.dir.join(format!("{}-{stamp}.log", self.app_name));
        let mut suffix = 1u32;
        while rotated.exists() {
            rotated = self
                .dir
                .join(format!("{}-{stamp}-{suffix}.log", self.app_name));
            suffix += 1;
        }
        if fs::rename(&active, &rotated).is_err() {
            // If rename fails (for example due to platform locking), truncate
            // the active file instead of stalling logging.
            let _ = File::create(&active);
        }
        self.size = 0;
        self.cleanup();
    }

    fn cleanup(&self) {
        let prefix = format!("{}-", self.app_name);
        let active = format!("{}.log", self.app_name);
        let Ok(read) = fs::read_dir(&self.dir) else {
            return;
        };
        let now = SystemTime::now();
        let mut rotated: Vec<(String, PathBuf, SystemTime)> = Vec::new();
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == active || !name.starts_with(&prefix) || !name.ends_with(".log") {
                continue;
            }
            let path = entry.path();
            let modified = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(UNIX_EPOCH);
            let expired = now
                .duration_since(modified)
                .is_ok_and(|age| age > self.max_age);
            if expired {
                let _ = fs::remove_file(&path);
            } else {
                rotated.push((name, path, modified));
            }
        }
        rotated.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| b.0.cmp(&a.0)));
        for (_, path, _) in rotated.into_iter().skip(self.max_files.saturating_sub(1)) {
            let _ = fs::remove_file(path);
        }
    }

    #[cfg(test)]
    fn flush_for_test(&mut self) {
        if let Some(file) = self.file.as_mut() {
            let _ = file.flush();
        }
    }

    fn write_batch(&mut self, lines: &[String]) {
        if lines.is_empty() {
            return;
        }
        if self.file.is_none() {
            self.open_active(false);
        }
        let mut bytes = Vec::with_capacity(lines.iter().map(|l| l.len() + 1).sum());
        for line in lines {
            bytes.extend_from_slice(line.as_bytes());
            bytes.push(b'\n');
        }
        if self.size > 0 && self.size + bytes.len() as u64 > self.max_file_bytes {
            self.rotate();
            if self.file.is_none() {
                self.open_active(false);
            }
        }
        if let Some(file) = self.file.as_mut() {
            if file.write_all(&bytes).is_ok() {
                self.size = self.size.saturating_add(bytes.len() as u64);
            } else {
                self.file = None;
            }
        }
    }
}

struct AsyncLogger {
    sender: SyncSender<Command>,
    level: LevelFilter,
    console: bool,
    dropped: Arc<AtomicU64>,
}

impl Log for AsyncLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= self.level
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format_record(record);
        if self.console {
            eprintln!("{line}");
        }
        match self.sender.try_send(Command::Line(line)) {
            Ok(()) => {}
            Err(TrySendError::Full(Command::Line(line))) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                if record.level() <= Level::Warn {
                    eprintln!("{line}");
                }
            }
            Err(TrySendError::Full(_)) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
            }
            Err(TrySendError::Disconnected(_)) => {}
        }
    }

    fn flush(&self) {}
}

struct GlobalLogger {
    logger: &'static AsyncLogger,
    thread: Mutex<Option<JoinHandle<()>>>,
}

static GLOBAL: OnceLock<GlobalLogger> = OnceLock::new();
static CURRENT_LEVEL: OnceLock<LogLevel> = OnceLock::new();

/// Initialize the process-wide logger once. Subsequent calls are no-ops and
/// return `Ok(())` so embedders (server, admin, tests, Flutter bridge) can call it safely.
pub fn init(config: LogConfig) -> Result<(), String> {
    if GLOBAL.get().is_some() {
        return Ok(());
    }
    let (sender, receiver) = mpsc::sync_channel(config.queue_capacity.max(64));
    let dropped = Arc::new(AtomicU64::new(0));
    let writer = FileSink::new(&config);
    let writer_dropped = Arc::clone(&dropped);
    let handle = thread::Builder::new()
        .name("uchat-log-writer".into())
        .spawn(move || writer_loop(receiver, writer, writer_dropped))
        .map_err(|e| format!("failed to spawn log writer: {e}"))?;
    let level = config.level.to_filter();
    let logger: &'static AsyncLogger = Box::leak(Box::new(AsyncLogger {
        sender,
        level,
        console: config.console,
        dropped,
    }));
    log::set_logger(logger).map_err(|e| e.to_string())?;
    log::set_max_level(level);
    let _ = CURRENT_LEVEL.set(config.level);
    let _ = GLOBAL.set(GlobalLogger {
        logger,
        thread: Mutex::new(Some(handle)),
    });
    install_panic_hook();
    Ok(())
}

/// Initialize logging using [`LogConfig::from_env`].
pub fn init_from_env(
    app_name: &str,
    default_dir: Option<PathBuf>,
    default_level: LogLevel,
    default_console: bool,
) -> Result<(), String> {
    init(LogConfig::from_env(
        app_name,
        default_dir,
        default_level,
        default_console,
    ))
}

/// Install a process-wide panic hook that records unhandled panics to the
/// persistent log before delegating to the previous hook.
pub fn install_panic_hook() {
    static HOOK: OnceLock<()> = OnceLock::new();
    let _ = HOOK.get_or_init(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            log::error!(target: "uchat::panic", "unhandled panic: {info}");
            previous(info);
        }));
    });
}

fn writer_loop(receiver: Receiver<Command>, mut sink: Option<FileSink>, dropped: Arc<AtomicU64>) {
    let mut batch = Vec::with_capacity(128);
    loop {
        let first = match receiver.recv_timeout(Duration::from_millis(250)) {
            Ok(command) => command,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Some(sink) = sink.as_mut() {
                    let dropped_count = dropped.swap(0, Ordering::Relaxed);
                    if dropped_count > 0 {
                        sink.write_batch(&[format!(
                            "{} [warn] uchat::log dropped {dropped_count} log records (queue full)",
                            timestamp_now()
                        )]);
                    }
                    let _ = sink.file.as_mut().map(|f| f.flush());
                }
                continue;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };
        batch.clear();
        let mut shutdown = false;
        let mut flush_ack = None;
        match first {
            Command::Line(line) => batch.push(line),
            Command::Flush(ack) => flush_ack = Some(ack),
            Command::Shutdown => shutdown = true,
        }
        if !shutdown && flush_ack.is_none() {
            while batch.len() < 256 {
                match receiver.try_recv() {
                    Ok(Command::Line(line)) => batch.push(line),
                    Ok(Command::Flush(ack)) => {
                        flush_ack = Some(ack);
                        break;
                    }
                    Ok(Command::Shutdown) => {
                        shutdown = true;
                        break;
                    }
                    Err(_) => break,
                }
            }
        }
        if let Some(sink) = sink.as_mut() {
            let dropped_count = dropped.swap(0, Ordering::Relaxed);
            if dropped_count > 0 {
                batch.push(format!(
                    "{} [warn] uchat::log dropped {dropped_count} log records (queue full)",
                    timestamp_now()
                ));
            }
            sink.write_batch(&batch);
            let _ = sink.file.as_mut().map(|f| f.flush());
        }
        if let Some(ack) = flush_ack {
            let _ = ack.try_send(());
        }
        if shutdown {
            break;
        }
    }
}

fn format_record(record: &Record<'_>) -> String {
    format!(
        "{} [{}] {}: {}",
        timestamp_now(),
        record.level().as_str().to_ascii_lowercase(),
        record.target(),
        record.args()
    )
}

/// Level configured at initialization, or [`LogLevel::Info`] if uninitialized.
pub fn current_level() -> LogLevel {
    CURRENT_LEVEL.get().copied().unwrap_or(LogLevel::Info)
}

/// Synchronously wait until previously queued records have been written.
pub fn flush() {
    let Some(global) = GLOBAL.get() else {
        return;
    };
    let (tx, rx) = mpsc::sync_channel(1);
    if global.logger.sender.send(Command::Flush(tx)).is_ok() {
        let _ = rx.recv_timeout(Duration::from_secs(1));
    }
}

/// Flush queued records and join the background writer thread (if initialized).
pub fn shutdown() {
    let Some(global) = GLOBAL.get() else {
        return;
    };
    flush();
    let _ = global.logger.sender.send(Command::Shutdown);
    if let Ok(mut guard) = global.thread.lock()
        && let Some(handle) = guard.take()
    {
        let _ = handle.join();
    }
}

fn now_duration() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn epoch_millis() -> u128 {
    now_duration().as_millis()
}

fn timestamp_now() -> String {
    format_timestamp(SystemTime::now())
}

fn format_timestamp(time: SystemTime) -> String {
    let duration = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = duration.as_secs() as i64;
    let millis = duration.subsec_millis();
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

/// Resolve the active log file path using the same `UCHAT_LOG_DIR` override
/// and `<config_dir>/logs/<app_name>.log` convention as the logger.
pub fn active_log_path(app_name: &str, config_dir: Option<&Path>) -> Option<PathBuf> {
    let override_dir = std::env::var("UCHAT_LOG_DIR")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let dir = match override_dir {
        Some(dir) => PathBuf::from(dir),
        None => config_dir?.join("logs"),
    };
    Some(dir.join(format!("{app_name}.log")))
}

/// Mask common secret values that might appear in log lines.
pub fn redact_diagnostic_secrets(input: &str) -> String {
    static PRIVATE_KEY: OnceLock<Regex> = OnceLock::new();
    static AUTH_HEADER: OnceLock<Regex> = OnceLock::new();
    static ASSIGNMENT: OnceLock<Regex> = OnceLock::new();
    let private_key = PRIVATE_KEY.get_or_init(|| {
        Regex::new(
            r"(?is)-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----[\s\S]*?(?:-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----|$)",
        )
        .expect("private key redaction regex")
    });
    let auth_header = AUTH_HEADER.get_or_init(|| {
        Regex::new(r"(?im)(^|[^A-Za-z0-9_])((?:proxy[-_])?authorization)([ \t]*:[ \t]*)[^\r\n]*")
            .expect("authorization redaction regex")
    });
    let assignment = ASSIGNMENT.get_or_init(|| {
        Regex::new(
            r#"(?im)(^|[^A-Za-z0-9_])([A-Za-z0-9_.-]*(?:password|passwd|passphrase|token|secret|api[_-]?key|private[_-]?key|access[_-]?key|credential))(["']?[ \t]*(?::=|[:=])[ \t]*|[ \t]+)[^\r\n]*"#,
        )
        .expect("assignment redaction regex")
    });
    let out = private_key.replace_all(input, "<redacted private key>");
    let out = auth_header.replace_all(&out, "${1}${2}${3}<redacted>");
    assignment
        .replace_all(&out, "${1}${2}${3}<redacted>")
        .into_owned()
}

/// Read a bounded tail from the active log file and redact common secrets.
///
/// Path resolution follows [`active_log_path`]. Missing/unreadable files
/// return `None` so diagnostics remain best-effort.
pub fn read_redacted_log_tail(
    app_name: &str,
    config_dir: Option<&Path>,
    max_lines: usize,
    max_bytes: usize,
) -> Option<String> {
    let path = active_log_path(app_name, config_dir)?;
    read_redacted_tail_from_path(&path, max_lines, max_bytes)
}

fn read_redacted_tail_from_path(path: &Path, max_lines: usize, max_bytes: usize) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    if length == 0 {
        return None;
    }
    let max_bytes = max_bytes.max(1) as u64;
    let start = length.saturating_sub(max_bytes);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::with_capacity((length - start) as usize);
    file.read_to_end(&mut bytes).ok()?;
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    if start > 0
        && let Some(first_break) = text.find('\n')
    {
        text = text[first_break + 1..].to_string();
    }
    let lines: Vec<&str> = text.lines().collect();
    let skip = lines.len().saturating_sub(max_lines.max(1));
    Some(redact_diagnostic_secrets(&lines[skip..].join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "uchat-logging-{name}-{}-{}",
            std::process::id(),
            epoch_millis()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parses_log_levels() {
        assert_eq!(LogLevel::parse("debug"), Some(LogLevel::Debug));
        assert_eq!(LogLevel::parse("WARNING"), Some(LogLevel::Warn));
        assert_eq!(LogLevel::parse("error"), Some(LogLevel::Error));
        assert_eq!(LogLevel::parse("nope"), None);
        assert_eq!(LogLevel::Debug.as_str(), "debug");
        assert_eq!(
            parse_level_env("uchat_server=debug,info"),
            Some(LogLevel::Debug)
        );
    }

    #[test]
    fn config_defaults_and_paths_are_consistent() {
        let config = LogConfig {
            app_name: "uchat".into(),
            dir: Some(PathBuf::from("/tmp/uchat-logs")),
            max_age_days: 3,
            ..LogConfig::default()
        };
        assert_eq!(config.max_age(), Duration::from_secs(3 * 24 * 3600));
        assert_eq!(
            config.active_path().as_deref(),
            Some(std::path::Path::new("/tmp/uchat-logs/uchat.log"))
        );
        assert_eq!(config.max_files, 5);
        assert_eq!(config.max_file_bytes, 5 * 1024 * 1024);
    }

    #[test]
    fn timestamp_is_iso_utc() {
        let ts = format_timestamp(UNIX_EPOCH + Duration::from_millis(1_700_000_000_123));
        assert_eq!(ts, "2023-11-14T22:13:20.123Z");
    }

    #[test]
    fn cleanup_respects_count_and_age() {
        let dir = temp_dir("cleanup");
        for i in 0..5 {
            fs::write(dir.join(format!("uchat-{i}.log")), "x").unwrap();
        }
        let old = SystemTime::now() - Duration::from_secs(10 * 24 * 3600);
        let old_path = dir.join("uchat-0.log");
        let file = OpenOptions::new().write(true).open(&old_path).unwrap();
        let _ = file.set_times(fs::FileTimes::new().set_modified(old));
        drop(file);
        let config = LogConfig {
            app_name: "uchat".into(),
            dir: Some(dir.clone()),
            max_files: 3,
            max_age_days: 7,
            ..LogConfig::default()
        };
        let sink = FileSink::new(&config).unwrap();
        sink.cleanup();
        assert!(!old_path.exists());
        let remaining = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| {
                let n = e.file_name().to_string_lossy().into_owned();
                n.starts_with("uchat-") && n.ends_with(".log")
            })
            .count();
        assert!(
            remaining <= 2,
            "rotated files should be capped: {remaining}"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn file_sink_rotates_without_losing_batches() {
        let dir = temp_dir("rotate");
        let config = LogConfig {
            app_name: "uchat".into(),
            dir: Some(dir.clone()),
            max_file_bytes: 64 * 1024,
            max_files: 3,
            ..LogConfig::default()
        };
        let mut sink = FileSink::new(&config).unwrap();
        let line = "x".repeat(40 * 1024);
        sink.write_batch(&[format!("first:{line}")]);
        sink.write_batch(&[format!("second:{line}")]);
        sink.write_batch(&[format!("third:{line}")]);
        sink.flush_for_test();
        let logs: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| fs::read_to_string(e.path()).unwrap_or_default())
            .collect();
        let all = logs.join("\n");
        assert!(all.contains("first:"), "first batch must survive rotation");
        assert!(
            all.contains("second:"),
            "second batch must survive rotation"
        );
        assert!(all.contains("third:"), "third batch must be written");
        let files: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".log"))
            .collect();
        assert!(
            files.len() <= config.max_files,
            "rotation cap exceeded: {files:?}"
        );
        assert!(files.iter().any(|n| n == "uchat.log"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn format_record_contains_level_and_target() {
        let record = Record::builder()
            .args(format_args!("hello 42"))
            .level(Level::Warn)
            .target("uchat::test")
            .build();
        let line = format_record(&record);
        assert!(line.contains("Z [warn] uchat::test: hello 42"), "{line}");
    }

    #[test]
    fn level_filters_map_to_log_levels() {
        assert_eq!(LogLevel::Error.to_filter(), LevelFilter::Error);
        assert_eq!(LogLevel::Trace.to_filter(), LevelFilter::Trace);
        assert_eq!(Level::from(LogLevel::Debug), Level::Debug);
    }

    #[test]
    fn redacts_diagnostic_secrets_and_reads_bounded_tail() {
        let sample = "Authorization: Bearer abc.def\nProxy-Authorization: Basic xyz\nUCHAT_TOKEN=tok-123\nUCHAT_DB_PASSWORD=pw-456\nSSH_PASSWORD=ssh-secret\nANDROID_KEY_PASSWORD=\"android secret with spaces\"\nGPG_PASSPHRASE='gpg secret'\nMY_SECRET=multi word secret continues\n{\"password\": \"json secret\"}\nMY_SECRET: \"yaml secret\"\nweb --token=cli-secret\nweb --api-key \"cli quoted secret\" --other value\nSSH passphrase: hunter2\nnormal user=alice line\n";
        let redacted = redact_diagnostic_secrets(sample);
        for expected in [
            "Authorization: <redacted>",
            "Proxy-Authorization: <redacted>",
            "UCHAT_TOKEN=<redacted>",
            "UCHAT_DB_PASSWORD=<redacted>",
            "SSH_PASSWORD=<redacted>",
            "ANDROID_KEY_PASSWORD=<redacted>",
            "GPG_PASSPHRASE=<redacted>",
            "MY_SECRET=<redacted>",
            "\"password\": <redacted>",
            "--token=<redacted>",
            "--api-key <redacted>",
            "normal user=alice line",
        ] {
            assert!(
                redacted.contains(expected),
                "missing {expected}: {redacted}"
            );
        }
        for secret in [
            "abc.def",
            "xyz",
            "tok-123",
            "pw-456",
            "ssh-secret",
            "android secret",
            "gpg secret",
            "multi word",
            "json secret",
            "yaml secret",
            "cli-secret",
            "cli quoted",
            "hunter2",
        ] {
            assert!(!redacted.contains(secret), "leaked {secret}: {redacted}");
        }
        let pem = "before\n-----BEGIN OPENSSH PRIVATE KEY-----\nbody\n-----END OPENSSH PRIVATE KEY-----\nafter\n-----BEGIN RSA PRIVATE KEY-----\ntruncated\n";
        let redacted = redact_diagnostic_secrets(pem);
        assert!(redacted.contains("before"));
        assert!(redacted.contains("after"));
        assert!(!redacted.contains("body"));
        assert!(!redacted.contains("truncated"));

        let dir = std::env::temp_dir().join(format!("uchat-log-tail-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let logs = dir.join("logs");
        fs::create_dir_all(&logs).unwrap();
        let path = logs.join("uchat.log");
        let content: String = (0..200)
            .map(|i| format!("line {i} token=secret{i}"))
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(&path, content).unwrap();
        let tail = read_redacted_tail_from_path(&path, 5, 16384).expect("log tail");
        let lines: Vec<&str> = tail.lines().collect();
        assert_eq!(lines.len(), 5);
        assert!(lines.last().unwrap().contains("line 199"));
        assert!(tail.contains("token=<redacted>"));
        assert!(!tail.contains("secret199"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn logger_init_is_idempotent_and_writes_records() {
        let dir = temp_dir("init");
        let app = format!("uchat-test-{}", std::process::id());
        let config = LogConfig {
            app_name: app.clone(),
            dir: Some(dir.clone()),
            level: LogLevel::Debug,
            console: false,
            ..LogConfig::default()
        };
        init(config).unwrap();
        // 第二次 init 应为幂等 no-op
        init(LogConfig {
            app_name: "ignored".into(),
            dir: None,
            console: false,
            ..LogConfig::default()
        })
        .unwrap();
        log::info!(target: "uchat::test", "persistent logger smoke");
        log_with_level(LogLevel::Warn, "uchat::ui", "ui forwarded");
        flush();
        let content = fs::read_to_string(dir.join(format!("{app}.log"))).unwrap();
        assert!(content.contains("[info] uchat::test: persistent logger smoke"));
        assert!(content.contains("[warn] uchat::ui: ui forwarded"));
        shutdown();
        let _ = fs::remove_dir_all(dir);
    }
}
