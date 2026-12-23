//! macOS's Game Mode, kept off while the bot plays: it once brought the whole computer down.
//!
//! The system turns Game Mode on whenever a game fills the screen and off again when another window is turned to, and each time the program groups of all the
//! other windows are slowed down or let go again (`coalition_policy_set`, asked by `runningboardd`). On macOS 27.3 that call and a program just being started in
//! such a group (`execve`) can wait for each other in the kernel for good. Whoever asks after either process then hangs as well: `runningboardd`, the window
//! server the next time a program registers with it, and after two minutes the kernel panics ("userspace watchdog timeout: no successful checkins from
//! WindowServer"). So it went on 2026-12-23 at 14:41:41: the game came to the front, a shell script in the terminal started an `env` in the same moment, and
//! all five processes that hung waited on one and the same thing in the kernel. The game itself, its graphics load and the bridge had no part in it.
//!
//! With Game Mode off the terminal's group is not slowed down any more as the game comes to the front (measured: its programs at priority 31, before at 4). The
//! system's own tool sets it, which comes with Xcode; the setting is given back to the system by `bg3bot stop`.

use std::process::{Command, Stdio};

use crate::logging::Logger;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.launch");

/// The program that finds and runs Xcode's tools.
const FINDER: &str = "/usr/bin/xcrun";

/// Who decides whether Game Mode is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    /// It is off, whatever fills the screen.
    Off,
    /// The system decides, as it does where nobody ever asked.
    System,
}

/// The command line that sets `policy`, for [`FINDER`].
fn arguments(policy: Policy) -> [&'static str; 4] {
    let word = match policy {
        Policy::Off => "off",
        Policy::System => "auto",
    };
    ["gamepolicyctl", "game-mode", "set", word]
}

/// Sets `policy`. Where the tool is not to be had (no Xcode) that is only a warning: the bot plays anyway.
pub fn set(policy: Policy) {
    match Command::new(FINDER).args(arguments(policy)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status() {
        Ok(status) if status.success() => match policy {
            Policy::Off => log_info!(LOG, "macOS's Game Mode is kept off while the game runs (its switching on and off can hang the whole system)"),
            Policy::System => log_info!(LOG, "macOS decides about Game Mode again"),
        },
        Ok(status) => log_warning!(LOG, "macOS's Game Mode could not be set ({status}; its tool comes with Xcode): turn it off by hand in the menu bar while the game is in front"),
        Err(e) => log_warning!(LOG, "macOS's Game Mode could not be set ({FINDER}: {e})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tool_is_told_in_its_own_words() {
        assert_eq!(arguments(Policy::Off), ["gamepolicyctl", "game-mode", "set", "off"]);
        assert_eq!(arguments(Policy::System), ["gamepolicyctl", "game-mode", "set", "auto"]);
    }
}
