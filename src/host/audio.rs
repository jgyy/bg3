//! The game's sound: silent while the game is not on screen, at full volume when it is.
//!
//! The bridge keeps the game believing it has the focus (so that it plays on in the background), so the game's own
//! "mute when inactive" never triggers. Instead the bot mutes the game's stream in the sound server (PipeWire or
//! PulseAudio, through `pactl`) whenever the bridge says the window really lost the focus, and unmutes it at 100%
//! when the player looks at the game again.
//!
//! macOS has no sound server to ask: it mixes every program's sound itself and gives none a volume of its own. There
//! the game's sound is left as it is (the Mac's own volume keys, or the game's audio settings, turn it down).

use std::process::Command;

use serde_json::Value;

use crate::logging::Logger;
use crate::{log_debug, log_info};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.audio");

/// The game's executable name, as the sound server reports it (`application.process.binary`).
const GAME_BINARY: &str = "bg3";

/// The sound server's streams that belong to the game, from `pactl -f json list sink-inputs`.
pub fn game_streams(listing: &Value) -> Vec<(i64, bool)> {
    listing
        .as_array()
        .map(|streams| {
            streams
                .iter()
                .filter(|s| s.pointer("/properties/application.process.binary").and_then(Value::as_str) == Some(GAME_BINARY))
                .filter_map(|s| Some((s.get("index")?.as_i64()?, s.get("mute").and_then(Value::as_bool).unwrap_or(false))))
                .collect()
        })
        .unwrap_or_default()
}

/// How often the sound server is asked for streams the game opened since the last look.
const RECHECK: std::time::Duration = std::time::Duration::from_secs(5);

/// Keeps the game's sound in step with whether it is on screen.
#[derive(Debug, Default)]
pub struct Muter {
    /// what was last set (None before the first time)
    muted: Option<bool>,
    /// when the sound server was last asked for the game's streams
    asked: Option<std::time::Instant>,
}

impl Muter {
    /// A muter that has set nothing yet.
    pub fn new() -> Self {
        Muter { muted: None, asked: None }
    }

    /// Mutes the game when it is not `shown`, unmutes it at full volume when it is. Answers whether a stream was
    /// changed. Streams the game opens later are caught on the next call.
    pub fn follow(&mut self, shown: bool) -> bool {
        if !cfg!(target_os = "linux") {
            return false;
        }
        // The sound server is asked (a program started each time) when the game comes on or goes off the screen,
        // and now and then besides, for the streams the game opened since: not at every step of the bot.
        if self.muted == Some(!shown) && self.asked.is_some_and(|t| t.elapsed() < RECHECK) {
            return false;
        }
        self.asked = Some(std::time::Instant::now());
        let Some(listing) = pactl_json(&["list", "sink-inputs"]) else { return false };
        let mut changed = false;
        for (index, muted) in game_streams(&listing) {
            if muted == !shown && self.muted == Some(!shown) {
                continue;
            }
            let id = index.to_string();
            let _ = pactl(&["set-sink-input-mute", &id, if shown { "0" } else { "1" }]);
            if shown {
                let _ = pactl(&["set-sink-input-volume", &id, "100%"]);
            }
            changed = true;
        }
        if changed && self.muted != Some(!shown) {
            log_info!(LOG, "{}", if shown { "the game is on screen: sound on, full volume" } else { "the game is not on screen: sound off" });
        }
        self.muted = Some(!shown);
        changed
    }
}

/// Runs `pactl ARGS`; whether it succeeded.
fn pactl(args: &[&str]) -> bool {
    Command::new("pactl").args(args).output().is_ok_and(|o| o.status.success())
}

/// Runs `pactl -f json ARGS` and reads its answer.
fn pactl_json(args: &[&str]) -> Option<Value> {
    let out = Command::new("pactl").arg("-f").arg("json").args(args).output().ok()?;
    if !out.status.success() {
        log_debug!(LOG, "pactl failed: {}", String::from_utf8_lossy(&out.stderr).trim());
        return None;
    }
    serde_json::from_slice(&out.stdout).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_game_s_streams_are_picked() {
        let listing = json!([
            {"index": 7, "mute": false, "properties": {"application.process.binary": "bg3", "application.name": "Wwise"}},
            {"index": 9, "mute": true, "properties": {"application.process.binary": "firefox"}},
            {"index": 11, "mute": true, "properties": {"application.process.binary": "bg3"}}
        ]);
        assert_eq!(game_streams(&listing), vec![(7, false), (11, true)]);
        assert!(game_streams(&json!({"not": "a list"})).is_empty());
    }
}
