//! The bot as a service of the user's session, playing in the background: `bg3bot run --detach` and `bg3bot service
//! ...`.
//!
//! The service runs this very executable with the options `run` was given, so it is installed and started from
//! anywhere, by one command. It outlives the terminal it was started from, and is started again when the bot dies.
//! Stopping or restarting the bot leaves the game running. What keeps the service is the system's own manager
//! ([`super::os::manager`]): systemd on Linux, launchd on macOS.

use std::path::{Path, PathBuf};

use super::lock;
use super::os::manager;

/// What `bg3bot service` is asked to do.
#[derive(clap::Subcommand, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceAction {
    /// Write the service's definition (the bot with its default options) for systemd or launchd
    Install,
    /// Stop the bot, keep it from starting at login and remove the service's definition
    Uninstall,
    /// Start the bot in the background (installing the service first when there is none)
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
    /// The action's name, as the command line (and systemctl) has it.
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
    /// The service's definition could not be written or removed.
    #[error("could not write {0}: {1}")]
    Write(PathBuf, std::io::Error),
    /// The system's service manager is not here.
    #[error("{0} was not found: the service needs {needs}", needs = manager::NEEDS)]
    NoManager(String),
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

/// `bg3bot run --detach`: the bot plays on as the service, with `args` (the words after `bg3bot`) for its options.
pub fn detach(args: &[String], state_dir: &Path) -> Result<(), ServiceError> {
    if !manager::active() {
        if let Some(pid) = lock::holder(state_dir) {
            // Two bots would fight over the game; the service's would be refused the lock, again and again.
            return Err(ServiceError::Busy(pid));
        }
    }
    let path = manager::install(args, state_dir)?;
    manager::restart(state_dir)?;
    println!("The bot plays in the background now ({} {}, {}).", manager::KIND, manager::UNIT, path.display());
    println!("It keeps the screen unlocked and the machine awake while it plays, and goes on when this terminal closes.");
    println!("  bg3bot service status    whether the bot and the game run");
    println!("  bg3bot service logs      what the bot does");
    println!("  bg3bot service stop      stop the bot (the game keeps running; `bg3bot stop` stops both)");
    println!("  bg3bot service enable    also start it at every login");
    Ok(())
}

/// Stops the service if it runs; whether it did run.
pub fn stop_if_active() -> Result<bool, ServiceError> {
    if !manager::active() {
        return Ok(false);
    }
    manager::stop()?;
    Ok(true)
}

/// Runs `bg3bot service <action>` for the bot that keeps its state in `state_dir`; the process exit code.
pub fn main(action: ServiceAction, state_dir: &Path) -> i32 {
    match manager::act(action, state_dir) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e}");
            match e {
                ServiceError::NoManager(_) => 127,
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
    fn every_action_has_its_name() {
        let all = [
            ServiceAction::Install,
            ServiceAction::Uninstall,
            ServiceAction::Start,
            ServiceAction::Stop,
            ServiceAction::Restart,
            ServiceAction::Status,
            ServiceAction::Logs,
            ServiceAction::Enable,
            ServiceAction::Disable,
        ];
        let names: std::collections::HashSet<&str> = all.iter().map(|a| a.name()).collect();
        assert_eq!(names.len(), all.len());
        assert!(ServiceError::NoManager("launchctl".into()).to_string().contains(manager::NEEDS));
    }
}
