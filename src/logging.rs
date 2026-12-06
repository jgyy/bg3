//! Named loggers with levels, and a line per record to the terminal and to a file that is rotated by size.
//!
//! ```ignore
//! static LOG: Logger = Logger::new("bg3bot.play");
//! log_warning!(LOG, "could not read {} ({}); starting afresh", path.display(), e);
//! ```

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Mutex;

/// How serious a record is (Python's logging levels, by number).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    /// Every action and look.
    Debug = 10,
    /// What the bot plans and does.
    Info = 20,
    /// Something went wrong, and the bot goes on.
    Warning = 30,
    /// Something failed.
    Error = 40,
}

impl Level {
    /// The level's name as a log line shows it (`INFO`).
    pub fn name(self) -> &'static str {
        match self {
            Level::Debug => "DEBUG",
            Level::Info => "INFO",
            Level::Warning => "WARNING",
            Level::Error => "ERROR",
        }
    }
}

/// A named logger (`bg3bot.combat`): records go to the handlers [`configure`] set.
pub struct Logger {
    /// The name its records carry.
    pub name: &'static str,
}

/// A file that is renamed to `.1` (older ones to `.2` ...) when it passes `max_bytes`, keeping `backups` old files.
pub struct RotatingFile {
    /// the file written to
    path: PathBuf,
    /// the size at which it is rotated (0: never)
    max_bytes: u64,
    /// how many old files are kept
    backups: usize,
    /// the open file, when it could be opened
    file: Option<File>,
    /// the bytes written to it so far
    size: u64,
}

impl RotatingFile {
    /// A rotating file at `path` (its folder made if need be), opened for appending.
    pub fn new(path: impl Into<PathBuf>, max_bytes: u64, backups: usize) -> std::io::Result<Self> {
        let path = path.into();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        let size = file.metadata().map(|m| m.len()).unwrap_or(0);
        Ok(RotatingFile { path, max_bytes, backups, file: Some(file), size })
    }

    /// The path of the nth old file.
    fn numbered(&self, n: usize) -> PathBuf {
        PathBuf::from(format!("{}.{}", self.path.display(), n))
    }

    /// Close the file and move each file to the next number, dropping the oldest.
    fn rotate(&mut self) {
        self.file = None;
        if self.backups > 0 {
            for n in (1..self.backups).rev() {
                let _ = std::fs::rename(self.numbered(n), self.numbered(n + 1));
            }
            let _ = std::fs::rename(&self.path, self.numbered(1));
        } else {
            let _ = std::fs::remove_file(&self.path);
        }
        self.file = OpenOptions::new().create(true).append(true).open(&self.path).ok();
        self.size = 0;
    }

    /// Write a line, rotating the file first if it would pass the size limit.
    fn write_line(&mut self, line: &str) {
        if self.max_bytes > 0 && self.size > 0 && self.size + line.len() as u64 + 1 >= self.max_bytes {
            self.rotate();
        }
        if let Some(f) = self.file.as_mut() {
            if writeln!(f, "{line}").is_ok() {
                self.size += line.len() as u64 + 1;
            }
        }
    }
}

/// Where a handler writes.
pub enum Sink {
    /// The terminal's error stream.
    Stderr,
    /// A file, rotated by size.
    File(RotatingFile),
}

/// Where records go and how a line looks. `format` knows `%(asctime)s`, `%(levelname)s`, `%(name)s` and `%(message)s`,
/// and `%(datetime)s`: the time without its milliseconds (the time to the second).
pub struct Handler {
    /// Where its lines go.
    pub sink: Sink,
    /// The least level it writes.
    pub level: Level,
    /// How a line looks (see above).
    pub format: String,
}

/// The handlers every record is offered to.
static HANDLERS: Mutex<Vec<Handler>> = Mutex::new(Vec::new());
/// The level of loggers that have none of their own.
static ROOT_LEVEL: AtomicU8 = AtomicU8::new(Level::Warning as u8);

/// A log line's look unless told otherwise: time, level, logger, message.
pub const DEFAULT_FORMAT: &str = "%(asctime)s %(levelname)s %(name)s: %(message)s";

/// The level below which nothing is logged, and the handlers (replacing any there were).
pub fn configure(level: Level, handlers: Vec<Handler>) {
    ROOT_LEVEL.store(level as u8, Ordering::Relaxed);
    *HANDLERS.lock().unwrap_or_else(|e| e.into_inner()) = handlers;
}

/// Would a record at `level` go anywhere? (So that the message need not be built otherwise.)
#[inline]
pub fn enabled(level: Level) -> bool {
    level as u8 >= ROOT_LEVEL.load(Ordering::Relaxed)
}

/// Seconds since the epoch as local "YYYY-MM-DD HH:MM:SS,mmm" .
pub fn asctime() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let secs = now.as_secs() as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&secs, &mut tm) };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02},{:03}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec, now.subsec_millis())
}

/// Log a record (unless its level is below the root's).
pub fn emit(logger: &'static str, level: Level, message: String) {
    if !enabled(level) {
        return;
    }
    let mut handlers = HANDLERS.lock().unwrap_or_else(|e| e.into_inner());
    if handlers.is_empty() {
        if level >= Level::Warning {
            eprintln!("{message}"); // (no handler configured: warnings still reach the terminal)
        }
        return;
    }
    let mut when: Option<String> = None;
    for h in handlers.iter_mut() {
        if level < h.level {
            continue;
        }
        let line = h
            .format
            .replace("%(asctime)s", when.get_or_insert_with(asctime))
            .replace("%(datetime)s", when.get_or_insert_with(asctime).split(',').next().unwrap_or(""))
            .replace("%(levelname)s", level.name())
            .replace("%(name)s", logger)
            .replace("%(message)s", &message);
        match &mut h.sink {
            Sink::Stderr => eprintln!("{line}"),
            Sink::File(f) => f.write_line(&line),
        }
    }
}

impl Logger {
    /// A logger with this name.
    pub const fn new(name: &'static str) -> Self {
        Logger { name }
    }
}

/// Log a `format!` message at a level through a logger, building it only when it would be written.
#[macro_export]
macro_rules! log_at {
    ($level:expr, $logger:expr, $($arg:tt)+) => {
        if $crate::logging::enabled($level) {
            $crate::logging::emit($logger.name, $level, format!($($arg)+));
        }
    };
}

/// [`log_at!`] at debug.
#[macro_export]
macro_rules! log_debug {
    ($logger:expr, $($arg:tt)+) => { $crate::log_at!($crate::logging::Level::Debug, $logger, $($arg)+) };
}

/// [`log_at!`] at info.
#[macro_export]
macro_rules! log_info {
    ($logger:expr, $($arg:tt)+) => { $crate::log_at!($crate::logging::Level::Info, $logger, $($arg)+) };
}

/// [`log_at!`] at warning.
#[macro_export]
macro_rules! log_warning {
    ($logger:expr, $($arg:tt)+) => { $crate::log_at!($crate::logging::Level::Warning, $logger, $($arg)+) };
}

/// [`log_at!`] at error.
#[macro_export]
macro_rules! log_error {
    ($logger:expr, $($arg:tt)+) => { $crate::log_at!($crate::logging::Level::Error, $logger, $($arg)+) };
}
