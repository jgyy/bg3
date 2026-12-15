//! The camera. The game's follows whoever is selected, and has no call of its own that moves it: so the host is kept
//! selected. Out of a fight, whenever the game or a click of the bot's own has left another of the party selected (the
//! last to take its turn in a fight, a companion somebody spoke to), the host is selected again; in a fight the game
//! selects whose turn it is, and the bot's fight selects whom it ends the turn of, and neither is meddled with.
//!
//! (The camera used to go with whoever of the party walked, a companion called back, one walking up to an enemy: the
//! user watched it swing to Lae'zel and the others time after time, and asked for it to stop, 2026-12-15. A companion
//! selected also leads the group: with one selected nobody followed the host's next walk.)

use std::time::{Duration, Instant};

use super::osi::guid;
use super::{Bridge, BridgeError};
use crate::log_debug;
use crate::logging::Logger;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.camera");

/// How often who is selected is looked at.
const EVERY: Duration = Duration::from_millis(400);
/// The least time between two turns of the camera (a selection takes the game a moment).
const HOLD: Duration = Duration::from_millis(1200);

/// What the camera goes by.
#[derive(Debug, Default)]
pub struct Camera {
    /// when who is selected was last looked at
    looked: Option<Instant>,
    /// when the camera was last turned
    turned: Option<Instant>,
}

impl Camera {
    /// Looks who is selected and turns the camera back to the `host` where it is on another of the party; not in a
    /// `fight`, nor to a host that is down (the game selects another by itself then).
    pub fn follow(&mut self, bridge: &Bridge, host: &str, fight: bool) -> Result<(), BridgeError> {
        let now = Instant::now();
        if fight || self.looked.is_some_and(|t| now.duration_since(t) < EVERY) {
            return Ok(());
        }
        self.looked = Some(now);
        let Some(selected) = bridge.host_character()? else { return Ok(()) };
        if self.back(guid(&selected), guid(host), now) && bridge.hitpoints(host)?.is_some_and(|hp| hp > 0) {
            log_debug!(LOG, "the camera turns back to the host (it was on {selected})");
            bridge.control(host)?;
        }
        Ok(())
    }

    /// Whether the camera is to be turned back to the `host` now, `selected` the one it is on.
    fn back(&mut self, selected: &str, host: &str, now: Instant) -> bool {
        if selected == host || self.turned.is_some_and(|t| now.duration_since(t) < HOLD) {
            return false;
        }
        self.turned = Some(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_stays_with_the_host_and_comes_back_to_it() {
        let (mut camera, start) = (Camera::default(), Instant::now());
        assert!(!camera.back("a", "a", start), "on the host: nothing to turn");
        assert!(camera.back("b", "a", start + Duration::from_millis(400)), "on a companion: back to the host");
        assert!(!camera.back("b", "a", start + Duration::from_millis(800)), "the selection asked for takes a moment");
        assert!(camera.back("b", "a", start + Duration::from_millis(1700)), "still on the companion: asked again");
        assert!(!camera.back("a", "a", start + Duration::from_millis(3000)));
    }
}
