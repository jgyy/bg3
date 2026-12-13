//! Small helpers every module uses: reading the bridge's JSON leniently, the
//! clock, and stopping cleanly on Ctrl+C or SIGTERM.

pub mod lenient;
pub mod signals;
pub mod value;

pub use signals::{install_handlers, sleep, stopped, Interrupted};
pub use value::JsonExt;

/// Seconds since the Unix epoch.
#[cfg(target_os = "linux")]
pub fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// The user's home directory.
pub fn home() -> std::path::PathBuf {
    std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from("/"))
}

/// Where a user's programs keep their state, from the home folder, when `XDG_STATE_HOME` does not say.
const STATE_HOME: &str = if cfg!(target_os = "macos") { "Library/Application Support" } else { ".local/state" };

/// Where the bot keeps its logs and what it learns, unless `--log-dir` says otherwise: `$XDG_STATE_HOME/bg3bot`, else
/// `~/.local/state/bg3bot` (on macOS `~/Library/Application Support/bg3bot`).
pub fn default_state_dir() -> std::path::PathBuf {
    match std::env::var_os("XDG_STATE_HOME") {
        Some(dir) if !dir.is_empty() => std::path::PathBuf::from(dir).join("bg3bot"),
        _ => home().join(STATE_HOME).join("bg3bot"),
    }
}

/// Where the game keeps its settings, profiles and saves, from the home folder.
const GAME_HOME: &str = if cfg!(target_os = "macos") { "Documents/Larian Studios/Baldur's Gate 3" } else { ".local/share/Larian Studios/Baldur's Gate 3" };

/// The game's own folder for its settings, profiles and saves.
pub fn game_home() -> std::path::PathBuf {
    home().join(GAME_HOME)
}
