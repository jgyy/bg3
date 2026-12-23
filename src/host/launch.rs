//! Starting and stopping Baldur's Gate 3: the native build, run directly (not through Steam's launcher) so that the
//! bridge can be loaded into it.
//!
//! - One game at a time: nothing is started while a game process runs (the bot attaches to it instead), and a stop
//!   waits until every game process (and the game's crash reporter) is gone.
//! - Steam is started first and waited for until it is logged on (the game checks ownership through it, and reaches its
//!   achievements only from a start with Steam logged on: [`steam`]); `SteamAppId` lets the game start without
//!   Steam's launcher.
//! - The game outlives the bot (a bot started again attaches to it): it runs in a session of its own.
//!
//! What differs between the systems (the game's executable, how the bridge gets into it, the GPU, the frame-rate
//! counter, how its processes are told from others) is each system's own: [`super::os::game`].

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::os::game;

pub(crate) mod crashes;
pub(crate) mod steam;
use crate::base::home;
use crate::logging::Logger;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.launch");

/// Baldur's Gate 3's Steam app id.
pub const APP_ID: &str = "1086940";

/// Why the game could not be started.
#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    /// The game is not installed where looked for.
    #[error("Baldur's Gate 3 is not at {0} (set --game-dir or BG3_GAME_DIR)")]
    NoGame(PathBuf),
    /// The bridge library was not built.
    #[error("the bridge library is not at {0} (cargo build --release --workspace)")]
    NoBridge(PathBuf),
    /// OpenSSL 1.1 was not found in Steam's runtime.
    #[cfg(target_os = "linux")]
    #[error("OpenSSL 1.1 was not found in Steam's SteamLinuxRuntime_sniper (install it through Steam)")]
    NoOpenSsl,
    /// A game is already running.
    #[error("the game is already running (pid {0}): not starting another")]
    AlreadyRunning(i32),
    /// Starting failed.
    #[error("could not start the game: {0}")]
    Io(#[from] std::io::Error),
}

/// Where things are, and how the game is started.
#[derive(Debug, Clone)]
pub struct Launcher {
    /// the game's folder (`.../Baldurs Gate 3`)
    pub game_dir: PathBuf,
    /// the bridge library to load into the game
    pub bridge: PathBuf,
    /// the bot's state folder (logs, on Linux the private library folder)
    pub state_dir: PathBuf,
    /// the bridge's port
    pub port: u16,
    /// run on the integrated GPU (Linux: a Mac chooses its GPU itself)
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub igpu: bool,
    /// the game's speed at start
    pub speed: f64,
    /// the most of the game's time a frame may cover while the party walks (see `supervisor::FRAME_TIME`)
    pub frame_time: f64,
    /// show a frame-rate counter over the game (MangoHud's on Linux where it is installed, Metal's on macOS)
    pub fps_counter: bool,
}

/// The game's folder unless told otherwise: `$BG3_GAME_DIR`, else Steam's default library.
pub fn default_game_dir() -> PathBuf {
    match std::env::var_os("BG3_GAME_DIR") {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => home().join(game::STEAM_LIBRARY).join("steamapps/common/Baldurs Gate 3"),
    }
}

/// The bridge library beside the bot's own executable (`target/release/libbg3bridge.so`, `.dylib` on macOS).
pub fn default_bridge() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(game::BRIDGE))).unwrap_or_else(|| PathBuf::from("target/release").join(game::BRIDGE))
}

/// The running game's pids (empty when it is not running).
pub fn game_pids() -> Vec<i32> {
    game::game_pids()
}

/// Whether process `pid` is still there.
pub fn alive(pid: i32) -> bool {
    game::alive(pid)
}

impl Launcher {
    /// The game's executable.
    pub fn executable(&self) -> PathBuf {
        self.game_dir.join(game::EXECUTABLE)
    }

    /// Starts the game (never a second one); answers its pid.
    pub fn start(&self) -> Result<u32, LaunchError> {
        if let Some(&pid) = game_pids().first() {
            return Err(LaunchError::AlreadyRunning(pid));
        }
        let exe = self.executable();
        if !exe.exists() {
            return Err(LaunchError::NoGame(self.game_dir.clone()));
        }
        if !self.bridge.exists() {
            return Err(LaunchError::NoBridge(self.bridge.clone()));
        }
        steam::ready(steam::LOG_ON_WAIT);
        game::prepare(self)?;
        fs::create_dir_all(&self.state_dir)?;
        let out = fs::OpenOptions::new().create(true).append(true).open(self.state_dir.join("game.log"))?;
        let mut child = game::spawn(self, &exe, out)?;
        let pid = child.id();
        log_info!(LOG, "started the game (pid {pid}) {}", game::how(self));
        // Reaped when it exits, so that it does not linger as a zombie of the bot's.
        let _ = std::thread::Builder::new().name("bg3-reaper".into()).spawn(move || child.wait());
        Ok(pid)
    }
}

/// Gives the system back what was changed of it for the game, once that is stopped for good (not where it is only started again).
pub fn give_back() {
    game::give_back();
}

/// Stops every game process (and its crash reporter): SIGTERM, then SIGKILL after `grace`. Answers whether none is
/// left.
pub fn stop_game(grace: Duration) -> bool {
    let pids = game::all_pids();
    if pids.is_empty() {
        return true;
    }
    log_info!(LOG, "stopping the game ({pids:?})");
    for pid in &pids {
        // SAFETY: kill only sends a signal.
        unsafe { libc::kill(*pid, libc::SIGTERM) };
    }
    let started = Instant::now();
    while started.elapsed() < grace {
        if game::all_pids().is_empty() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    for pid in game::all_pids() {
        // SAFETY: kill only sends a signal.
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(10) {
        if game::all_pids().is_empty() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    let left = game::all_pids();
    log_warning!(LOG, "game processes still running after SIGKILL: {left:?}");
    left.is_empty()
}

/// Closes the game's crash reporter if it is up (it waits for a click otherwise); answers whether it was.
pub fn close_crash_reporter() -> bool {
    let pids = game::reporter_pids();
    for pid in &pids {
        // SAFETY: kill only sends a signal.
        unsafe { libc::kill(*pid, libc::SIGTERM) };
    }
    !pids.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_game_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = Launcher {
            game_dir: dir.path().join("game"),
            bridge: dir.path().join(game::BRIDGE),
            state_dir: dir.path().join("state"),
            port: 15541,
            igpu: true,
            speed: 1.0,
            frame_time: 0.055,
            fps_counter: true,
        };
        assert!(launcher.executable().starts_with(dir.path().join("game")));
        if game_pids().is_empty() {
            assert!(matches!(launcher.start(), Err(LaunchError::NoGame(_))));
        }
    }

    #[test]
    fn the_defaults_are_the_system_s() {
        if std::env::var_os("BG3_GAME_DIR").is_none() {
            assert!(default_game_dir().ends_with("steamapps/common/Baldurs Gate 3"));
        }
        assert!(default_bridge().ends_with(game::BRIDGE));
        assert!(alive(std::process::id() as i32) && !alive(i32::MAX - 7));
    }
}
