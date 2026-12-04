//! The bot as a systemd user service, playing in the background: `bg3bot run --detach` and `bg3bot service ...`.
//!
//! The unit (`systemd/bg3bot.service`, kept inside the program) runs this very executable with the options `run` was
//! given, so it is installed and started from anywhere, by one command. The service belongs to the graphical session:
//! it outlives the terminal it was started from, and systemd starts the bot again when it dies. The game runs in a
//! scope of its own (see [`super::launch`]), so stopping or restarting the bot leaves the game running.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::{launch, lock};

/// The systemd user unit's name.
pub const UNIT: &str = "bg3bot";

/// The unit file, with `@EXEC@` where the bot's command line goes.
const TEMPLATE: &str = include_str!("../../systemd/bg3bot.service");

/// What each action asks systemctl to do (`stop` lasts until the next login; `disable` also keeps it from starting then).
pub const ACTIONS: [(&str, &[&str]); 6] =
    [("status", &["status", "--no-pager", "--lines=0"]), ("start", &["start"]), ("stop", &["stop"]), ("restart", &["restart"]), ("enable", &["enable", "--now"]), ("disable", &["disable", "--now"])];

/// What `bg3bot service` is asked to do.
#[derive(clap::Subcommand, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceAction {
    /// Write the unit file (the bot with its default options) and reload systemd
    Install,
    /// Stop the bot, keep it from starting at login and remove the unit file
    Uninstall,
    /// Start the bot in the background (installing the unit first when there is none)
    Start,
    /// Stop the bot until it is started again or the next login (the game keeps running)
    Stop,
    /// Stop the bot and start it again (the game keeps running: the bot attaches to it)
    Restart,
    /// Show whether the bot and the game are running
    Status,
    /// Follow what the bot logs
    Logs,
    /// Start the bot now and at every login
    Enable,
    /// Stop the bot and keep it from starting at login
    Disable,
}

impl ServiceAction {
    /// The action's name, as systemctl and the command line have it.
    pub fn name(self) -> &'static str {
        match self {
            ServiceAction::Install => "install",
            ServiceAction::Uninstall => "uninstall",
            ServiceAction::Start => "start",
            ServiceAction::Stop => "stop",
            ServiceAction::Restart => "restart",
            ServiceAction::Status => "status",
            ServiceAction::Logs => "logs",
            ServiceAction::Enable => "enable",
            ServiceAction::Disable => "disable",
        }
    }
}

/// Why the service could not be installed or controlled.
#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    /// The program's own path is unknown.
    #[error("could not find this program's own path: {0}")]
    NoExe(std::io::Error),
    /// The unit file could not be written or removed.
    #[error("could not write {0}: {1}")]
    Write(PathBuf, std::io::Error),
    /// There is no systemd here.
    #[error("{0} was not found: the service needs a systemd Linux desktop")]
    NoSystemd(String),
    /// A command could not be run.
    #[error("could not run {0}: {1}")]
    Run(String, std::io::Error),
    /// A command failed.
    #[error("`{0}` failed (exit code {1})")]
    Failed(String, i32),
    /// A bot that is not the service's already plays (its pid, 0 when it did not say).
    #[error("a bot is already playing outside the service{}: stop it first (bg3bot stop, or Ctrl-C where it runs)", if *.0 > 0 { format!(" (pid {})", .0) } else { String::new() })]
    Busy(i32),
}

/// The systemctl command line for an action.
pub fn systemctl_args(action: &str) -> Option<Vec<String>> {
    let words = ACTIONS.iter().find(|(a, _)| *a == action)?.1;
    let mut out = vec!["systemctl".to_string(), "--user".to_string()];
    out.extend(words.iter().map(|w| w.to_string()));
    out.push(UNIT.to_string());
    Some(out)
}

/// One word of a unit's `ExecStart=` line: escaped, and quoted when systemd would split it.
pub fn quote(word: &str) -> String {
    let escaped = word.replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%").replace('$', "$$");
    if word.is_empty() || word.chars().any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '\\' | ';')) {
        format!("\"{escaped}\"")
    } else {
        escaped
    }
}

/// The unit file that runs the bot at `exe` with `args`.
pub fn unit_text(exe: &Path, args: &[String]) -> String {
    let words: Vec<String> = std::iter::once(exe.to_string_lossy().into_owned()).chain(args.iter().cloned()).map(|w| quote(&w)).collect();
    TEMPLATE.replace("@EXEC@", &words.join(" "))
}

/// Where the unit file is installed (`~/.config/systemd/user/bg3bot.service`).
pub fn unit_path() -> PathBuf {
    let config = match std::env::var_os("XDG_CONFIG_HOME") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => crate::base::home().join(".config"),
    };
    config.join("systemd").join("user").join(format!("{UNIT}.service"))
}

/// Runs a command with this terminal for its output; its exit code.
fn run(words: &[String]) -> Result<i32, ServiceError> {
    let (program, args) = words.split_first().map(|(p, a)| (p.as_str(), a)).unwrap_or(("true", &[]));
    match Command::new(program).args(args).status() {
        Ok(status) => Ok(status.code().unwrap_or(1)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(ServiceError::NoSystemd(program.to_string())),
        Err(e) => Err(ServiceError::Run(words.join(" "), e)),
    }
}

/// Runs `systemctl --user WORDS`, which must succeed.
fn systemctl(words: &[&str]) -> Result<(), ServiceError> {
    let line: Vec<String> = ["systemctl", "--user"].iter().chain(words).map(|w| w.to_string()).collect();
    match run(&line)? {
        0 => Ok(()),
        code => Err(ServiceError::Failed(line.join(" "), code)),
    }
}

/// Whether the service runs now.
pub fn active() -> bool {
    Command::new("systemctl").args(["--user", "is-active", "--quiet", UNIT]).status().is_ok_and(|s| s.success())
}

/// Writes the unit that runs this program with `args` (the words after `bg3bot`) and has systemd read it.
pub fn install(args: &[String]) -> Result<PathBuf, ServiceError> {
    let exe = std::env::current_exe().map_err(ServiceError::NoExe)?;
    let path = unit_path();
    let text = unit_text(&exe, args);
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
        let write = |path: &Path| -> std::io::Result<()> {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(path, &text)
        };
        write(&path).map_err(|e| ServiceError::Write(path.clone(), e))?;
    }
    systemctl(&["daemon-reload"])?;
    Ok(path)
}

/// `bg3bot run --detach`: the bot plays on as the service, with `args` (the words after `bg3bot`) for its options.
pub fn detach(args: &[String], state_dir: &Path) -> Result<(), ServiceError> {
    if !active() {
        if let Some(pid) = lock::holder(state_dir) {
            // Two bots would fight over the game; the service's would be refused the lock, again and again.
            return Err(ServiceError::Busy(pid));
        }
    }
    let path = install(args)?;
    systemctl(&["restart", UNIT])?;
    println!("The bot plays in the background now (systemd user service {UNIT}, {}).", path.display());
    println!("It keeps the screen unlocked and the laptop awake while it plays, and goes on when this terminal closes.");
    println!("  bg3bot service status    whether the bot and the game run");
    println!("  bg3bot service logs      what the bot does");
    println!("  bg3bot service stop      stop the bot (the game keeps running; `bg3bot stop` stops both)");
    println!("  bg3bot service enable    also start it at every login");
    Ok(())
}

/// Stops the service if it runs; whether it did run.
pub fn stop_if_active() -> Result<bool, ServiceError> {
    if !active() {
        return Ok(false);
    }
    systemctl(&["stop", UNIT])?;
    Ok(true)
}

/// Does what `bg3bot service <action>` asks.
fn act(action: ServiceAction) -> Result<i32, ServiceError> {
    match action {
        ServiceAction::Install => {
            let path = install(&[])?;
            println!("Installed {}", path.display());
            println!("Start it with: bg3bot service start (and at every login with: bg3bot service enable)");
            Ok(0)
        }
        ServiceAction::Uninstall => {
            let path = unit_path();
            if path.exists() {
                // The unit may never have been started or enabled: nothing to undo then.
                let _ = run(&["systemctl".into(), "--user".into(), "--quiet".into(), "disable".into(), "--now".into(), UNIT.into()]);
                std::fs::remove_file(&path).map_err(|e| ServiceError::Write(path.clone(), e))?;
                systemctl(&["daemon-reload"])?;
                println!("Removed {} (the game, if it runs, keeps running: `bg3bot stop` stops it).", path.display());
            } else {
                println!("The service is not installed.");
            }
            Ok(0)
        }
        ServiceAction::Logs => run(&["journalctl".into(), "--user".into(), format!("--unit={UNIT}"), "--follow".into(), "--lines=50".into()]),
        _ => {
            if matches!(action, ServiceAction::Start | ServiceAction::Restart | ServiceAction::Enable) && !unit_path().exists() {
                println!("Installed {}", install(&[])?.display());
            }
            let Some(line) = systemctl_args(action.name()) else { return Ok(2) };
            let code = run(&line)?;
            match action {
                // systemctl says whether the bot runs (code 3: it does not); the game is the other half.
                ServiceAction::Status => match launch::game_pids().first() {
                    Some(pid) => println!("The game runs (pid {pid})."),
                    None => println!("The game does not run."),
                },
                ServiceAction::Start if code == 0 => println!("The bot plays in the background. Follow it with: bg3bot service logs"),
                ServiceAction::Restart if code == 0 => println!("The bot was started again."),
                ServiceAction::Stop if code == 0 => {
                    println!("The bot is stopped until it is started again (or the next login, when it is enabled). The game keeps running: `bg3bot stop` stops it too.")
                }
                ServiceAction::Enable if code == 0 => println!("The bot is started now and at every login."),
                ServiceAction::Disable if code == 0 => println!("The bot is stopped and will not start at login. Start it again with: bg3bot service start"),
                _ => {}
            }
            Ok(code)
        }
    }
}

/// Runs `bg3bot service <action>`; the process exit code.
pub fn main(action: ServiceAction) -> i32 {
    match act(action) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e}");
            match e {
                ServiceError::NoSystemd(_) => 127,
                ServiceError::Failed(_, code) => code,
                _ => 1,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn systemctl_lines() {
        assert_eq!(systemctl_args("enable").unwrap(), vec!["systemctl", "--user", "enable", "--now", "bg3bot"]);
        assert_eq!(systemctl_args("status").unwrap()[2], "status");
        assert_eq!(systemctl_args("restart").unwrap(), vec!["systemctl", "--user", "restart", "bg3bot"]);
        assert!(systemctl_args("explode").is_none());
        // Every action is either systemctl's or the bot's own.
        for action in [ServiceAction::Start, ServiceAction::Stop, ServiceAction::Restart, ServiceAction::Status, ServiceAction::Enable, ServiceAction::Disable] {
            assert!(systemctl_args(action.name()).is_some(), "{}", action.name());
        }
        for action in [ServiceAction::Install, ServiceAction::Uninstall, ServiceAction::Logs] {
            assert!(systemctl_args(action.name()).is_none(), "{}", action.name());
        }
    }

    #[test]
    fn the_unit_runs_this_program_with_its_options() {
        let text = unit_text(Path::new("/opt/bg3/target/release/bg3bot"), &["--verbose".into(), "run".into(), "--speed".into(), "3".into()]);
        assert!(text.contains("\nExecStart=/opt/bg3/target/release/bg3bot --verbose run --speed 3\n"), "{text}");
        assert!(!text.contains("@EXEC@"));
        // It is restarted when it dies, but not once the playthrough is complete; a stop is a clean end.
        for line in ["Restart=always", "RestartPreventExitStatus=0", "SuccessExitStatus=130", "WantedBy=graphical-session.target"] {
            assert!(text.lines().any(|l| l == line), "{line} in {text}");
        }
    }

    #[test]
    fn words_systemd_would_split_or_expand_are_quoted() {
        assert_eq!(quote("--speed"), "--speed");
        assert_eq!(quote("/games/Baldurs Gate 3"), "\"/games/Baldurs Gate 3\"");
        assert_eq!(quote("100%"), "100%%");
        assert_eq!(quote("$HOME/x"), "$$HOME/x");
        assert_eq!(quote("a\"b"), "\"a\\\"b\"");
        assert_eq!(quote(""), "\"\"");
        let text = unit_text(Path::new("/opt/bg3bot"), &["run".into(), "--game-dir".into(), "/games/Baldurs Gate 3".into()]);
        assert!(text.contains("ExecStart=/opt/bg3bot run --game-dir \"/games/Baldurs Gate 3\"\n"));
    }

    #[test]
    fn the_unit_is_installed_in_the_user_s_systemd_folder() {
        assert!(unit_path().ends_with("systemd/user/bg3bot.service"));
    }
}
