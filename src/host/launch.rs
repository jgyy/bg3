//! Starting and stopping Baldur's Gate 3: the native Linux build, run directly (not through Steam's launcher) so that
//! the bridge can be preloaded and the GPU chosen.
//!
//! - One game at a time: nothing is started while any `bg3` process runs (the bot attaches to it instead), and a stop
//!   waits until every `bg3` process (and the game's crash reporter) is gone.
//! - The integrated GPU: the Vulkan loader is shown only the AMD driver (`VK_DRIVER_FILES`), and the NVIDIA libraries
//!   the game would load for DLSS (`libcuda`, `libnvidia-ngx`) are shadowed by unloadable files in the game's private
//!   library folder, so the NVIDIA GPU stays asleep.
//! - The game links OpenSSL 1.1, which a current distribution lacks: the private library folder links it from Steam's
//!   own runtime (`SteamLinuxRuntime_sniper`). That OpenSSL looks for the certificates to trust where its runtime
//!   keeps them (`/usr/lib/ssl`), not where this system does: it is told the system's (`SSL_CERT_FILE`,
//!   `SSL_CERT_DIR`), without which it trusts no server at all (as measured with the runtime's own `openssl
//!   s_client`: "unable to get local issuer certificate").
//! - A frame-rate counter in a corner of the game, drawn by MangoHud where it is installed (its Vulkan layer is
//!   switched on for the game alone).
//! - Steam must run (the game checks ownership through it); `SteamAppId` lets the game start without Steam's launcher.
//! - The game outlives the bot (a bot started again attaches to it): it runs in a session of its own and, where
//!   systemd manages the user's processes, in a scope of its own (`systemd-run --user --scope`), so that systemd
//!   stopping or restarting the bot's service does not take the game with it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::base::home;
use crate::logging::Logger;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.launch");

/// Baldur's Gate 3's Steam app id.
pub const APP_ID: &str = "1086940";
/// MangoHud's Vulkan layer, where it is installed.
pub const MANGOHUD_LAYER: &str = "/usr/share/vulkan/implicit_layer.d/MangoHud.x86_64.json";
/// What the frame-rate counter shows, and where (MangoHud's own options).
const FPS_COUNTER: &str = "fps_only,position=top-left,font_size=28";
/// The Vulkan driver of the integrated AMD GPU.
pub const IGPU_ICD: &str = "/usr/share/vulkan/icd.d/radeon_icd.json";
/// The NVIDIA libraries kept out of the game (DLSS's probe would wake the NVIDIA GPU).
pub const BLOCKED_LIBS: [&str; 3] = ["libcuda.so", "libcuda.so.1", "libnvidia-ngx.so.1"];
/// Where distributions keep the bundle of certificates to trust, the usual first.
pub const CA_BUNDLES: [&str; 4] = ["/etc/ssl/certs/ca-certificates.crt", "/etc/pki/tls/certs/ca-bundle.crt", "/etc/ssl/ca-bundle.pem", "/etc/ssl/cert.pem"];
/// Where distributions keep the certificates to trust one a file, the usual first.
pub const CA_DIRS: [&str; 2] = ["/etc/ssl/certs", "/etc/pki/tls/certs"];
/// The process names of the game and of its crash reporter (`comm` keeps 15 characters).
pub const GAME_PROCESSES: [&str; 2] = ["bg3", "LinuxCrashRepor"];

/// Why the game could not be started.
#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    /// The game is not installed where looked for.
    #[error("Baldur's Gate 3 is not at {0} (set --game-dir or BG3_GAME_DIR)")]
    NoGame(PathBuf),
    /// The bridge library was not built.
    #[error("the bridge library is not at {0} (cargo build --release)")]
    NoBridge(PathBuf),
    /// OpenSSL 1.1 was not found in Steam's runtime.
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
    /// the bridge library to preload
    pub bridge: PathBuf,
    /// the bot's state folder (logs, the private library folder)
    pub state_dir: PathBuf,
    /// the bridge's port
    pub port: u16,
    /// run on the integrated GPU
    pub igpu: bool,
    /// the game's speed at start
    pub speed: f64,
    /// show a frame-rate counter over the game (where MangoHud is installed)
    pub fps_counter: bool,
}

/// The game's folder unless told otherwise: `$BG3_GAME_DIR`, else Steam's default library.
pub fn default_game_dir() -> PathBuf {
    match std::env::var_os("BG3_GAME_DIR") {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => home().join(".local/share/Steam/steamapps/common/Baldurs Gate 3"),
    }
}

/// The bridge library beside the bot's own executable (`target/release/libbg3bridge.so`).
pub fn default_bridge() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("libbg3bridge.so"))).unwrap_or_else(|| PathBuf::from("target/release/libbg3bridge.so"))
}

/// Whether a process has exited and waits only to be reaped (a zombie).
fn is_zombie(pid: i32) -> bool {
    // `/proc/PID/stat`: "pid (comm) state ..."; the comm may hold spaces and parentheses, so read after the last ')'.
    fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| s.rsplit_once(')').is_some_and(|(_, rest)| rest.trim_start().starts_with('Z')))
}

/// The pids of running processes (zombies left out) whose name (`/proc/PID/comm`) is one of `names`.
pub fn pids_named(names: &[&str]) -> Vec<i32> {
    let Ok(dir) = fs::read_dir("/proc") else { return Vec::new() };
    let mut out: Vec<i32> = dir
        .flatten()
        .filter_map(|e| e.file_name().to_str().and_then(|s| s.parse::<i32>().ok()))
        .filter(|pid| fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|c| names.contains(&c.trim_end())))
        .filter(|pid| !is_zombie(*pid))
        .collect();
    out.sort_unstable();
    out
}

/// The running game's pids (empty when it is not running).
pub fn game_pids() -> Vec<i32> {
    pids_named(&["bg3"])
}

/// The name (`/proc/PID/comm`) of process `pid`, while it runs.
fn process_name(pid: i32) -> Option<String> {
    fs::read_to_string(format!("/proc/{pid}/comm")).ok().map(|c| c.trim_end().to_string())
}

/// How long `systemd-run` may take to put the game in its scope.
const SCOPE_TIMEOUT: Duration = Duration::from_secs(10);

/// Whether systemd manages this user's processes (its user manager can be asked for a scope).
fn scopes_available() -> bool {
    let manager = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).is_some_and(|dir| dir.join("systemd/private").exists());
    manager && super::awake::on_path("systemd-run")
}

/// The newest `sniper_platform_*` folder's 64-bit library folder in Steam's runtime, if any.
fn sniper_libs(steam: &Path) -> Option<PathBuf> {
    let runtime = steam.join("steamapps/common/SteamLinuxRuntime_sniper");
    let mut platforms: Vec<PathBuf> =
        fs::read_dir(&runtime).ok()?.flatten().map(|e| e.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("sniper_platform_"))).collect();
    platforms.sort();
    platforms.into_iter().rev().map(|p| p.join("files/lib/x86_64-linux-gnu")).find(|d| d.join("libssl.so.1.1").exists())
}

impl Launcher {
    /// The game's executable.
    pub fn executable(&self) -> PathBuf {
        self.game_dir.join("bin").join("bg3")
    }

    /// The private library folder (OpenSSL 1.1 links and the NVIDIA blockers).
    pub fn lib_dir(&self) -> PathBuf {
        self.state_dir.join("lib")
    }

    /// Fills the private library folder: links to OpenSSL 1.1 from Steam's runtime and, on the iGPU, the blockers.
    pub fn prepare_libs(&self) -> Result<(), LaunchError> {
        let dir = self.lib_dir();
        fs::create_dir_all(&dir)?;
        let steam = self.game_dir.ancestors().nth(3).map(Path::to_path_buf).unwrap_or_else(|| home().join(".local/share/Steam"));
        let ssl = sniper_libs(&steam).or_else(|| sniper_libs(&home().join(".local/share/Steam"))).ok_or(LaunchError::NoOpenSsl)?;
        for lib in ["libssl.so.1.1", "libcrypto.so.1.1"] {
            let link = dir.join(lib);
            let _ = fs::remove_file(&link);
            std::os::unix::fs::symlink(ssl.join(lib), &link)?;
        }
        for lib in BLOCKED_LIBS {
            let path = dir.join(lib);
            if self.igpu {
                // Not a library: the dynamic loader stops at the first file of that name and fails, as on a machine
                // without NVIDIA's driver, instead of loading the real one from /usr/lib.
                fs::write(&path, "blocked by bg3bot: keeps the NVIDIA GPU asleep while the game runs on the iGPU\n")?;
            } else {
                let _ = fs::remove_file(&path);
            }
        }
        Ok(())
    }

    /// The environment the game runs with.
    pub fn environment(&self) -> Vec<(String, String)> {
        let mut env = vec![
            ("SteamAppId".to_string(), APP_ID.to_string()),
            ("SteamGameId".to_string(), APP_ID.to_string()),
            ("LD_LIBRARY_PATH".to_string(), self.lib_dir().display().to_string()),
            ("LD_PRELOAD".to_string(), self.bridge.display().to_string()),
            ("BG3BOT_PORT".to_string(), self.port.to_string()),
            ("BG3BOT_BRIDGE_LOG".to_string(), self.state_dir.join("bridge.log").display().to_string()),
            ("BG3BOT_SPEED".to_string(), self.speed.to_string()),
        ];
        // The system's certificates, for the OpenSSL borrowed from Steam's runtime (what the user set is kept).
        for (variable, places) in [("SSL_CERT_FILE", &CA_BUNDLES[..]), ("SSL_CERT_DIR", &CA_DIRS[..])] {
            if std::env::var_os(variable).is_none() {
                if let Some(place) = places.iter().find(|p| Path::new(p).exists()) {
                    env.push((variable.to_string(), place.to_string()));
                }
            }
        }
        // (The user's own MangoHud settings are kept.)
        if self.fps_counter && Path::new(MANGOHUD_LAYER).exists() {
            env.push(("MANGOHUD".to_string(), "1".to_string()));
            if std::env::var_os("MANGOHUD_CONFIG").is_none() {
                env.push(("MANGOHUD_CONFIG".to_string(), FPS_COUNTER.to_string()));
            }
        }
        if self.igpu && Path::new(IGPU_ICD).exists() {
            env.push(("VK_DRIVER_FILES".to_string(), IGPU_ICD.to_string()));
            env.push(("VK_ICD_FILENAMES".to_string(), IGPU_ICD.to_string()));
            env.push(("DRI_PRIME".to_string(), "0".to_string()));
        }
        env
    }

    /// The command that runs the game: `exe` itself or, with `scope`, `systemd-run` putting it in that scope first.
    fn command(&self, exe: &Path, scope: Option<&str>) -> Command {
        let mut cmd = match scope {
            None => {
                let mut cmd = Command::new(exe);
                cmd.envs(self.environment());
                cmd
            }
            Some(unit) => {
                // The game's environment is handed over for the game alone: nothing of it (the preloaded bridge,
                // the private libraries) is for systemd-run.
                let mut cmd = Command::new("systemd-run");
                cmd.args(["--user", "--scope", "--quiet", "--collect", "--description=Baldur's Gate 3 (started by bg3bot)"]).arg(format!("--unit={unit}"));
                cmd.args(self.environment().iter().map(|(k, v)| format!("--setenv={k}={v}"))).arg("--").arg(exe);
                cmd
            }
        };
        cmd.current_dir(exe.parent().unwrap_or(&self.game_dir)).stdin(Stdio::null());
        // Its own session: the game outlives the bot (a restart of the bot attaches to it again).
        // SAFETY: setsid is async-signal-safe and runs in the child between fork and exec.
        unsafe {
            use std::os::unix::process::CommandExt;
            cmd.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        cmd
    }

    /// Starts the game in a systemd scope of its own; None when there is no systemd to ask or it would not.
    fn spawn_scoped(&self, exe: &Path, log: &fs::File) -> Option<Child> {
        if !scopes_available() {
            return None;
        }
        let unit = format!("bg3bot-game-{}.scope", crate::base::now() as u64);
        let mut child = self.command(exe, Some(&unit)).stdout(log.try_clone().ok()?).stderr(log.try_clone().ok()?).spawn().ok()?;
        // systemd-run becomes the game once the scope exists; refused, it exits instead.
        let started = Instant::now();
        while started.elapsed() < SCOPE_TIMEOUT {
            if process_name(child.id() as i32).as_deref() == Some("bg3") {
                log_info!(LOG, "the game runs in its own systemd scope ({unit}): stopping the bot leaves it running");
                return Some(child);
            }
            if !matches!(child.try_wait(), Ok(None)) {
                log_warning!(LOG, "systemd gave the game no scope of its own: a bot service that stops takes the game with it");
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        log_warning!(LOG, "systemd-run did not start the game within {}s: starting it without a scope", SCOPE_TIMEOUT.as_secs());
        let _ = child.kill();
        let _ = child.wait();
        None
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
        self.prepare_libs()?;
        fs::create_dir_all(&self.state_dir)?;
        let out = fs::OpenOptions::new().create(true).append(true).open(self.state_dir.join("game.log"))?;
        let mut child = match self.spawn_scoped(&exe, &out) {
            Some(child) => child,
            None => self.command(&exe, None).stdout(out.try_clone()?).stderr(out).spawn()?,
        };
        let pid = child.id();
        log_info!(LOG, "started the game (pid {pid}) {}", if self.igpu { "on the integrated GPU" } else { "" });
        // Reaped when it exits, so that it does not linger as a zombie of the bot's.
        let _ = std::thread::Builder::new().name("bg3-reaper".into()).spawn(move || child.wait());
        Ok(pid)
    }
}

/// Stops every game process (and its crash reporter): SIGTERM, then SIGKILL after `grace`. Answers whether none is
/// left.
pub fn stop_game(grace: Duration) -> bool {
    let pids = pids_named(&GAME_PROCESSES);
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
        if pids_named(&GAME_PROCESSES).is_empty() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    for pid in pids_named(&GAME_PROCESSES) {
        // SAFETY: kill only sends a signal.
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(10) {
        if pids_named(&GAME_PROCESSES).is_empty() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    let left = pids_named(&GAME_PROCESSES);
    log_warning!(LOG, "game processes still running after SIGKILL: {left:?}");
    left.is_empty()
}

/// Closes the game's crash reporter if it is up (it waits for a click otherwise); answers whether it was.
pub fn close_crash_reporter() -> bool {
    let pids = pids_named(&["LinuxCrashRepor"]);
    for pid in &pids {
        // SAFETY: kill only sends a signal.
        unsafe { libc::kill(*pid, libc::SIGTERM) };
    }
    !pids.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A launcher with everything in a temporary folder.
    fn launcher(dir: &Path, igpu: bool) -> Launcher {
        Launcher { game_dir: dir.join("game"), bridge: dir.join("libbg3bridge.so"), state_dir: dir.join("state"), port: 15541, igpu, speed: 1.0, fps_counter: igpu }
    }

    #[test]
    fn the_environment_preloads_the_bridge_and_picks_the_gpu() {
        let dir = tempfile::tempdir().unwrap();
        let env = launcher(dir.path(), true).environment();
        let get = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        assert_eq!(get("SteamAppId").as_deref(), Some(APP_ID));
        assert!(get("LD_PRELOAD").unwrap().ends_with("libbg3bridge.so"));
        assert!(get("LD_LIBRARY_PATH").unwrap().ends_with("state/lib"));
        if Path::new(IGPU_ICD).exists() {
            assert_eq!(get("VK_DRIVER_FILES").as_deref(), Some(IGPU_ICD));
        }
        // The borrowed OpenSSL is shown the system's certificates, where the system has them.
        if std::env::var_os("SSL_CERT_FILE").is_none() {
            assert_eq!(get("SSL_CERT_FILE"), CA_BUNDLES.iter().find(|p| Path::new(p).exists()).map(|p| p.to_string()));
        }
        assert!(launcher(dir.path(), false).environment().iter().all(|(k, _)| k != "VK_DRIVER_FILES" && k != "MANGOHUD"), "no counter where not asked for");
        if Path::new(MANGOHUD_LAYER).exists() {
            assert_eq!(get("MANGOHUD").as_deref(), Some("1"), "the frame-rate counter");
        }
    }

    #[test]
    fn processes_are_found_by_name() {
        // This test runs as a process named after the test binary, never "bg3".
        assert!(pids_named(&["no-such-process-name"]).is_empty());
        let me = fs::read_to_string("/proc/self/comm").unwrap();
        assert!(pids_named(&[me.trim_end()]).contains(&(std::process::id() as i32)));
    }

    #[test]
    fn a_missing_game_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        if game_pids().is_empty() {
            assert!(matches!(launcher(dir.path(), true).start(), Err(LaunchError::NoGame(_))));
        }
    }
}
