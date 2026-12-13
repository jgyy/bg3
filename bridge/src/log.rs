//! The bridge's log file: `$BG3BOT_BRIDGE_LOG`, else `bridge.log` in the bot's state folder
//! (`$XDG_STATE_HOME/bg3bot`, else `~/.local/state/bg3bot`, on macOS `~/Library/Application Support/bg3bot`). Lines
//! carry the time and the thread id.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

/// The open log file, once [`open`] has run.
static LOG: Mutex<Option<File>> = Mutex::new(None);

/// Where the log goes.
fn path() -> PathBuf {
    if let Some(p) = std::env::var_os("BG3BOT_BRIDGE_LOG") {
        return PathBuf::from(p);
    }
    /// Where a user's programs keep their state, from the home folder.
    const STATE: &str = if cfg!(target_os = "macos") { "Library/Application Support" } else { ".local/state" };
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(STATE))).unwrap_or_else(|| PathBuf::from("/tmp"));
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
    // (Real time, on whichever thread: the game's threads read a clock that may run fast.)
    let now = crate::speed::real_unix_ms();
    let tid = thread_id();
    if let Ok(mut slot) = LOG.lock() {
        if let Some(f) = slot.as_mut() {
            let _ = writeln!(f, "{}.{:03} [{tid}] {args}", now / 1000, now % 1000);
        }
    }
}

/// The system's number for this thread.
#[cfg(target_os = "linux")]
fn thread_id() -> u64 {
    // SAFETY: gettid takes no arguments and cannot fail.
    unsafe { libc::gettid() as u64 }
}

/// The system's number for this thread.
#[cfg(target_os = "macos")]
fn thread_id() -> u64 {
    let mut id = 0u64;
    // SAFETY: asked of the calling thread (0), with a valid out-pointer.
    unsafe { libc::pthread_threadid_np(0, &mut id) };
    id
}

/// Writes a line to the bridge's log, `format!`-style.
#[macro_export]
macro_rules! log {
    ($($t:tt)*) => { $crate::log::line(format_args!($($t)*)) };
}
