//! Keeps the Mac awake and its screen on while the bot plays, however it was started (the agent or a terminal).
//!
//! The lock is `caffeinate`, the system's own helper, which holds its power assertions for as long as it runs: no
//! sleep of the display (which also keeps the screen saver and the lock that follows it away), none of the system
//! when idle or on mains, none of the disks, and the user counted as active. It is told to watch the bot's process
//! (`-w`), so no lock outlives the bot, whichever way the bot ends.
//!
//! What it cannot keep from happening: a MacBook whose lid is closed sleeps, unless a display is attached to it.

use std::process::{Child, Command, Stdio};

use crate::logging::Logger;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.awake");

/// The system's helper that holds the power assertions.
const HELPER: &str = "/usr/bin/caffeinate";
/// What it holds: the display, idling, the disks, the system (on mains), and the user counted as active.
const ASSERTIONS: &str = "-dimsu";

/// The helper's command line for the bot with process id `bot`.
fn arguments(bot: u32) -> Vec<String> {
    vec![ASSERTIONS.to_string(), "-w".to_string(), bot.to_string()]
}

/// The lock held; dropped (or the bot gone), it is released.
pub struct KeepAwake {
    /// the helper holding the lock
    helper: Option<Child>,
}

impl KeepAwake {
    /// Takes the lock. None to be had is only a warning: the bot plays anyway.
    pub fn start() -> KeepAwake {
        let spawned = Command::new(HELPER).args(arguments(std::process::id())).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        match spawned {
            Ok(helper) => {
                log_info!(LOG, "keeping the Mac awake and its screen on while the bot plays (a closed lid still puts a MacBook to sleep unless a display is attached)");
                KeepAwake { helper: Some(helper) }
            }
            Err(e) => {
                log_warning!(LOG, "could not start {HELPER}: {e}: the Mac may sleep or lock its screen while the bot plays");
                KeepAwake { helper: None }
            }
        }
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        if let Some(helper) = &mut self.helper {
            let _ = helper.kill();
            let _ = helper.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_helper_watches_the_bot() {
        assert_eq!(arguments(4242), ["-dimsu", "-w", "4242"]);
    }

    #[test]
    fn dropping_the_lock_ends_its_helper() {
        let mut awake = KeepAwake::start();
        let Some(helper) = awake.helper.as_mut() else { return };
        let pid = helper.id() as i32;
        assert!(matches!(helper.try_wait(), Ok(None)), "held while the bot lives");
        drop(awake);
        // (Reaped by the drop: nothing of it is left.)
        assert!(super::super::process::executable(pid).is_none());
    }
}
