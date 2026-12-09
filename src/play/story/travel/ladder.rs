//! Climbing: a ladder under way is left to end before anything else is ordered, and one the engine goes on with, up
//! and down for ever, is cut off.

use std::time::Duration;

use serde_json::json;

use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_warning;
use crate::logging::Logger;
use crate::play::Player;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.travel");

/// How long a climb is given to end, at the longest.
const LADDER_BUSY: Duration = Duration::from_secs(12);
/// How near the height a ladder leads to the climber is at its end, in metres.
const OFF_LADDER: f64 = 0.4;
/// How far a climber has stepped from where it took the ladder up once it is off it, in metres.
const STEPPED_OFF: f64 = 0.8;
/// The status the engine gives a character while it climbs.
const CLIMBING: &str = "CLIMBING";

/// Whether a climber standing at `at`, `since` after taking up at `foot` a ladder that leads to the height `far`, is on it
/// still: not at that height, or at it and not yet stepped off (the last half metre of a climb is climbing yet).
pub(super) fn on_the_ladder(at: Pos, foot: Pos, far: f64, since: Duration) -> bool {
    since < LADDER_BUSY && ((at[1] - far).abs() > OFF_LADDER || flat_distance(at, foot) < STEPPED_OFF)
}

/// For a walker whose walk stalled: one that is climbing still is on a ladder the engine goes on with, up and down
/// again (a use the bridge's purge of its queue did not end). No walk ordered meanwhile stops it; flushing its story
/// queue does, and the climb under way ends where it leads. Whether it was so.
pub(crate) fn cut_a_looping_climb(player: &Player, who: &str) -> Result<bool, BridgeError> {
    if !player.bridge.has_status(who, CLIMBING)? {
        return Ok(false);
    }
    // (A rock face the map knows is climbed by the game's own path: it is left to end, not cut off half way.)
    if player.bridge.position(who)?.is_some_and(crate::play::story::chart::ladders::near_a_climb) {
        return Ok(false);
    }
    log_warning!(LOG, "{who} climbs still while its walk stands: the climb goes on of itself, and is cut off");
    player.bridge.call("FlushOsirisQueue", &[json!(who)])?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_climb_is_not_broken_off_half_way() {
        let (foot, top) = ([-41.0, 8.0, -356.5], 18.0);
        let soon = Duration::from_secs(2);
        assert!(on_the_ladder([-41.0, 14.4, -356.5], foot, top, soon), "two seconds up a ten metre ladder");
        assert!(on_the_ladder([-41.0, 17.3, -356.5], foot, top, soon), "short of its end");
        assert!(on_the_ladder([-41.0, 18.0, -356.5], foot, top, soon), "at its height, not yet stepped off");
        assert!(!on_the_ladder([-39.8, 18.1, -355.6], foot, top, soon), "stepped off at the top");
        assert!(!on_the_ladder([-41.0, 14.4, -356.5], foot, top, Duration::from_secs(13)), "a climb that did not end is given up on");
    }
}
