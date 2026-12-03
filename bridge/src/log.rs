//! The bridge's log file: `$BG3BOT_BRIDGE_LOG`, else `bridge.log` in the bot's state folder
//! (`$XDG_STATE_HOME/bg3bot`, else `~/.local/state/bg3bot`). Lines carry the time and the thread id.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// The open log file, once [`open`] has run.
static LOG: Mutex<Option<File>> = Mutex::new(None);

/// Where the log goes.
fn path() -> PathBuf {
    if let Some(p) = std::env::var_os("BG3BOT_BRIDGE_LOG") {
        return PathBuf::from(p);
    }
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state"))).unwrap_or_else(|| PathBuf::from("/tmp"));
    state.join("bg3bot").join("bridge.log")
}

/// Opens the log for appending (the folder is made if missing). Without it, lines are dropped.
pub fn open() {
    let p = path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(f) = OpenOptions::new().create(true).append(true).open(&p) {
        if let Ok(mut slot) = LOG.lock() {
            *slot = Some(f);
        }
    }
}

/// Writes one line.
pub fn line(args: std::fmt::Arguments) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    // SAFETY: gettid takes no arguments and cannot fail.
    let tid = unsafe { libc::gettid() };
    if let Ok(mut slot) = LOG.lock() {
        if let Some(f) = slot.as_mut() {
            let _ = writeln!(f, "{}.{:03} [{tid}] {args}", now.as_secs(), now.subsec_millis());
        }
    }
}

/// Writes a line to the bridge's log, `format!`-style.
#[macro_export]
macro_rules! log {
    ($($t:tt)*) => { $crate::log::line(format_args!($($t)*)) };
}
