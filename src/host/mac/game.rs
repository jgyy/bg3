//! The game on macOS: the native build inside `Baldur's Gate 3.app`, with the bridge inserted.
//!
//! - The bridge is inserted with `DYLD_INSERT_LIBRARIES`, which dyld honours for the game (it is not signed for the
//!   hardened runtime) as long as the game is started by the bot itself: handed through one of the system's own
//!   programs (`nohup`, `env`, a shell), the variable is taken out of the environment on the way.
//! - The game's own launcher window is skipped (`-NoLauncher 1`: the preference the game looks up before showing it).
//! - A frame-rate counter in the top left corner of the game: Metal's own (`MTL_HUD_ENABLED`), cut down to its frame rate
//!   alone and to its smallest size (`MTL_HUD_ELEMENTS`, `MTL_HUD_SCALE`, `MTL_HUD_ALIGNMENT`: as it comes it is a panel of
//!   a dozen readouts and a graph, a fifth of the screen wide, over the game's minimap in the top right corner).
//! - The GPU is the Mac's to choose.
//! - The game's processes are told by their executable: the game, and the same program started again with `-crash`
//!   to show its crash reporter.
//! - The first start after the game is installed or updated takes minutes before anything shows: macOS checks the
//!   whole application first, and holds the process until it has.

use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};

use super::{game_mode, process};
use crate::host::launch::{LaunchError, Launcher, APP_ID};

/// Steam's default library, from the home folder.
pub const STEAM_LIBRARY: &str = "Library/Application Support/Steam";
/// The game's executable, from the game's folder.
pub const EXECUTABLE: &str = "Baldur's Gate 3.app/Contents/MacOS/Baldur's Gate 3";
/// The bridge library's file name.
pub const BRIDGE: &str = "libbg3bridge.dylib";
/// The arguments the game is started with: no launcher window before the game.
const ARGUMENTS: [&str; 2] = ["-NoLauncher", "1"];
/// The argument the game starts itself again with to show its crash reporter.
const CRASH: &str = "-crash";
/// How Metal's counter is shown: in the top left corner, the frame rate alone, as small as it gets (its width as a share
/// of the game's: it is never narrower than 300 pixels). Each is left as the user set it, where they did.
const COUNTER: [(&str, &str); 3] = [("MTL_HUD_ALIGNMENT", "topleft"), ("MTL_HUD_ELEMENTS", "fps"), ("MTL_HUD_SCALE", "0.1")];

/// Steam's executable, from Steam's folder (started by `Steam.app` in `/Applications`).
const STEAM: &str = "Steam.AppBundle/Steam/Contents/MacOS/steam_osx";

/// The pids of Steam's client (empty when it does not run).
pub fn steam_pids() -> Vec<i32> {
    process::pids().into_iter().filter(|pid| process::executable(*pid).is_some_and(|path| path.ends_with(STEAM))).collect()
}

/// Starts Steam in the background (`open -g`: its window is not brought in front); where it runs, nothing changes.
pub fn start_steam() -> std::io::Result<()> {
    let status = Command::new("/usr/bin/open").args(["-g", "-a", "Steam"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status()?;
    match status.success() {
        true => Ok(()),
        false => Err(std::io::Error::other(format!("open -a Steam: {status}"))),
    }
}

/// The game's processes: each one's pid, and whether it is the crash reporter.
fn processes() -> Vec<(i32, bool)> {
    let ours = |pid: &i32| process::executable(*pid).is_some_and(|path| path.ends_with(EXECUTABLE));
    process::pids().into_iter().filter(ours).map(|pid| (pid, process::arguments(pid).iter().any(|a| a.eq_ignore_ascii_case(CRASH)))).collect()
}

/// The running game's pids (empty when it is not running).
pub fn game_pids() -> Vec<i32> {
    processes().into_iter().filter(|(_, reporter)| !reporter).map(|(pid, _)| pid).collect()
}

/// The pids of the game's crash reporter, when it is up.
pub fn reporter_pids() -> Vec<i32> {
    processes().into_iter().filter(|(_, reporter)| *reporter).map(|(pid, _)| pid).collect()
}

/// The pids of the game and of its crash reporter.
pub fn all_pids() -> Vec<i32> {
    processes().into_iter().map(|(pid, _)| pid).collect()
}

/// Whether process `pid` is still there.
pub fn alive(pid: i32) -> bool {
    process::alive(pid)
}

/// How the game was started, for the log.
pub fn how(_launcher: &Launcher) -> &'static str {
    "with the bridge inserted"
}

/// What must be in place before the game starts: the system's Game Mode is off (see [`game_mode`]).
pub fn prepare(_launcher: &Launcher) -> Result<(), LaunchError> {
    game_mode::set(game_mode::Policy::Off);
    Ok(())
}

/// What is given back to the system once the game is stopped for good: the say over its Game Mode.
pub fn give_back() {
    game_mode::set(game_mode::Policy::System);
}

/// The environment the game runs with.
pub fn environment(launcher: &Launcher) -> Vec<(String, String)> {
    let mut env = vec![
        ("SteamAppId".to_string(), APP_ID.to_string()),
        ("SteamGameId".to_string(), APP_ID.to_string()),
        ("DYLD_INSERT_LIBRARIES".to_string(), launcher.bridge.display().to_string()),
        ("BG3BOT_PORT".to_string(), launcher.port.to_string()),
        ("BG3BOT_BRIDGE_LOG".to_string(), launcher.state_dir.join("bridge.log").display().to_string()),
        ("BG3BOT_SPEED".to_string(), launcher.speed.to_string()),
    ];
    // (The user's own setting of Metal's counter is kept.)
    if launcher.fps_counter && std::env::var_os("MTL_HUD_ENABLED").is_none() {
        env.push(("MTL_HUD_ENABLED".to_string(), "1".to_string()));
        env.extend(COUNTER.iter().filter(|(name, _)| std::env::var_os(name).is_none()).map(|(name, value)| (name.to_string(), value.to_string())));
    }
    env
}

/// Starts the game, its output going to `out`.
pub fn spawn(launcher: &Launcher, exe: &Path, out: fs::File) -> std::io::Result<Child> {
    let mut cmd = Command::new(exe);
    cmd.args(ARGUMENTS).envs(environment(launcher)).current_dir(exe.parent().unwrap_or(&launcher.game_dir));
    cmd.stdin(Stdio::null()).stdout(out.try_clone()?).stderr(out);
    // Its own session: the game outlives the bot (a restart of the bot attaches to it again).
    // SAFETY: setsid is async-signal-safe and runs in the child between fork and exec.
    unsafe {
        use std::os::unix::process::CommandExt;
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    cmd.spawn()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A launcher with everything in a temporary folder.
    fn launcher(dir: &Path, fps_counter: bool) -> Launcher {
        Launcher { game_dir: dir.join("game"), bridge: dir.join(BRIDGE), state_dir: dir.join("state"), port: 15541, igpu: true, speed: 2.0, frame_time: 0.055, fps_counter }
    }

    #[test]
    fn the_environment_inserts_the_bridge() {
        let dir = tempfile::tempdir().unwrap();
        let env = environment(&launcher(dir.path(), true));
        let get = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        assert_eq!(get("SteamAppId").as_deref(), Some(APP_ID));
        assert!(get("DYLD_INSERT_LIBRARIES").unwrap().ends_with("libbg3bridge.dylib"));
        assert!(get("BG3BOT_BRIDGE_LOG").unwrap().ends_with("state/bridge.log"));
        assert_eq!(get("BG3BOT_SPEED").as_deref(), Some("2"));
        if std::env::var_os("MTL_HUD_ENABLED").is_none() {
            assert_eq!(get("MTL_HUD_ENABLED").as_deref(), Some("1"), "the frame-rate counter");
            if std::env::var_os("MTL_HUD_ALIGNMENT").is_none() {
                assert_eq!(get("MTL_HUD_ALIGNMENT").as_deref(), Some("topleft"), "in the top left corner");
            }
            if std::env::var_os("MTL_HUD_ELEMENTS").is_none() {
                assert_eq!(get("MTL_HUD_ELEMENTS").as_deref(), Some("fps"), "the frame rate alone");
            }
        }
        assert!(environment(&launcher(dir.path(), false)).iter().all(|(k, _)| !k.starts_with("MTL_HUD_")), "no counter where not asked for");
    }

    #[test]
    fn only_the_game_s_processes_are_the_game_s() {
        // This test runs as the test binary, never as the game.
        let me = std::process::id() as i32;
        assert!(!all_pids().contains(&me));
        assert!(game_pids().iter().all(|pid| all_pids().contains(pid)));
        assert!(reporter_pids().iter().all(|pid| !game_pids().contains(pid)));
    }
}
