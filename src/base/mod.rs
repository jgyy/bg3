//! Small helpers every module uses: reading the bridge's JSON leniently, the
//! clock, and stopping cleanly on Ctrl+C or SIGTERM.

pub mod lenient;
pub mod signals;
pub mod value;

pub use signals::{install_handlers, sleep, stopped, Interrupted};
pub use value::JsonExt;

/// Seconds since the Unix epoch.
pub fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// The user's home directory.
pub fn home() -> std::path::PathBuf {
    std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from("/"))
}

/// Where the bot keeps its logs and what it learns, unless `--log-dir` says otherwise.
pub fn default_state_dir() -> std::path::PathBuf {
    match std::env::var_os("XDG_STATE_HOME") {
        Some(dir) if !dir.is_empty() => std::path::PathBuf::from(dir).join("bg3bot"),
        _ => home().join(".local").join("state").join("bg3bot"),
    }
}
