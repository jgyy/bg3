//! Steam beside the game: started before it, and kept running while it plays.
//!
//! - The game reaches Steam once, as it starts (`SteamAppId` lets it start without Steam's launcher): achievements,
//!   play time and cloud saves reach the account only from a game started while Steam ran and was logged on. A game
//!   started without Steam, or one that outlived it, plays on without any of them until it is started again.
//! - So the game is started only once Steam is logged on ([`ready`]: Steam is started first where it does not run,
//!   and waited for up to [`LOG_ON_WAIT`]; past that the game starts without it), and a Steam that quits while the
//!   game runs is started again, the game after it at a quiet moment (the supervisor's watch).
//! - Whether Steam is logged on is read from its own log (`logs/connection_log.txt` in Steam's folder): the state that
//!   the last line telling one tells (`[2026-12-19 21:22:52] [Logged On, 4, 7] ...`), written since that Steam started.
//! - Steam is started in the background (`open -g -a Steam` on macOS, `steam -silent` on Linux: [`crate::host::os::game`]).

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use crate::base::{home, stopped};
use crate::host::os::game;
use crate::logging::Logger;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.steam");

/// How long the game's start waits for Steam to log on.
pub const LOG_ON_WAIT: Duration = Duration::from_secs(180);
/// How much of the end of Steam's connection log is read.
const TAIL: u64 = 16 * 1024;
/// The state Steam's connection log tells while it is logged on.
const LOGGED_ON: &str = "Logged On";

/// Steam's connection log.
fn connection_log() -> PathBuf {
    home().join(game::STEAM_LIBRARY).join("logs/connection_log.txt")
}

/// The connection state told by the last line of `text` that tells one (`[time] [Logged On, 4, 7] [U:1:...] ...`).
fn last_state(text: &str) -> Option<&str> {
    text.lines().rev().find_map(|line| {
        let (state, rest) = line.strip_prefix('[')?.split_once("] [")?.1.split_once(", ")?;
        let (numbers, _) = rest.split_once(']')?;
        let told = state.chars().all(|c| c.is_ascii_alphabetic() || c == ' ') && numbers.split(", ").all(|n| n.parse::<u32>().is_ok());
        told.then_some(state)
    })
}

/// The end of Steam's connection log, and when it was last written.
fn log_tail() -> Option<(String, SystemTime)> {
    let mut file = fs::File::open(connection_log()).ok()?;
    let meta = file.metadata().ok()?;
    file.seek(SeekFrom::Start(meta.len().saturating_sub(TAIL))).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    Some((String::from_utf8_lossy(&bytes).into_owned(), meta.modified().ok()?))
}

/// Whether Steam runs.
pub fn running() -> bool {
    !game::steam_pids().is_empty()
}

/// Whether Steam runs and is logged on; with `since`, by a log written since then (a Steam that quit leaves its log
/// telling the state it quit in, until the one started after it writes).
pub fn logged_on(since: Option<SystemTime>) -> bool {
    running() && log_tail().is_some_and(|(text, written)| since.is_none_or(|since| written >= since) && last_state(&text) == Some(LOGGED_ON))
}

/// Starts Steam in the background (where it runs already, nothing changes); answers when it was started.
pub fn start() -> std::io::Result<SystemTime> {
    let at = SystemTime::now();
    game::start_steam()?;
    Ok(at)
}

/// Starts Steam unless it runs, then waits up to `wait` for it to log on (cut short when the bot is stopped).
/// Whether it is logged on.
pub fn ready(wait: Duration) -> bool {
    let since = match running() {
        true => None,
        false => {
            log_info!(LOG, "starting Steam before the game: the game reaches Steam (its achievements) only as it starts");
            match start() {
                Ok(at) => Some(at),
                Err(e) => {
                    log_warning!(LOG, "could not start Steam ({e}): the game starts without it, and no achievement reaches Steam");
                    return false;
                }
            }
        }
    };
    let began = Instant::now();
    loop {
        if logged_on(since) {
            if began.elapsed() >= Duration::from_secs(1) {
                log_info!(LOG, "Steam is logged on (after {} s)", began.elapsed().as_secs());
            }
            return true;
        }
        if began.elapsed() >= wait || stopped() {
            log_warning!(LOG, "Steam is not logged on after {} s: the game starts without it (it is started again once Steam is logged on)", began.elapsed().as_secs());
            return false;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_is_read_from_the_last_line_that_tells_one() {
        let log = "[2026-12-19 21:22:47] Client version: 1794536281\n\
                   [2026-12-19 21:22:51] [Logged Off, 4, 0] [U:1:48807875] LogOn() called; not connected yet\n\
                   [2026-12-19 21:22:52] [Connected, 4, 7] [U:1:48807875] Logging on [U:1:48807875]\n\
                   [2026-12-19 21:22:52] [Logged On, 4, 7] [U:1:48807875] RecvMsgClientLogOnResponse() : processing complete\n\
                   [2026-12-19 21:22:53] CClientJobGetClientUpdateHosts: cached copy new expiration: Tue Dec 22 03:59:44 2026\n";
        assert_eq!(last_state(log), Some("Logged On"));
        let quit = format!("{log}[2026-12-19 21:30:10] [Logging Off, 4, 7] [U:1:48807875] AsyncDisconnect( bDontWaitOnTCPShutdown: false )\n[2026-12-19 21:30:12] [Logged Off, 0, 0] [U:1:48807875] Log session ended\n");
        assert_eq!(last_state(&quit), Some("Logged Off"));
        assert_eq!(last_state("[2026-12-19 21:22:47] Connectivity test: result=Connected [x] [y]\n"), None);
        assert_eq!(last_state(""), None);
    }
}
