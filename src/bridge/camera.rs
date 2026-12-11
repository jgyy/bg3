//! The camera. The game's follows whoever is selected, and has no call of its own that moves it: so one of the party
//! walking while the selected one stands is selected, for as long as it walks, and the host again once nobody does
//! (outside a fight: in one the game selects whose turn it is). The party is looked at a few times a second.
//!
//! Out of a fight only one who walks apart from the host's group is selected: the group follows whoever is selected, so
//! with a follower selected (it stepped into its place behind the host) nobody followed the host's next walk, and the
//! host, called a follower's follower, walked back to each one that was called (seen live: ten metres there and back,
//! over and over, in every narrow room).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::osi::{flat_distance, guid, Pos};
use super::{Bridge, BridgeError};
use crate::log_debug;
use crate::logging::Logger;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.camera");

/// How often the party is looked at.
const EVERY: Duration = Duration::from_millis(400);
/// How far a member moves between two looks to be walking.
const STEP: f64 = 0.5;
/// How far a member moved between two looks is no walk (a teleport, a portal, a travel by the map). (A walk at four
/// times the speed covers some fifteen metres a second.)
const LEAP: f64 = 30.0;
/// How long a member that moved is taken to be walking still (a corner, a door, the pause between two hops).
const STILL: Duration = Duration::from_millis(1500);
/// How long a walk goes on before the camera turns to it (a step aside is none).
const UNDERWAY: Duration = Duration::from_millis(300);
/// The least time between two turns of the camera.
const HOLD: Duration = Duration::from_millis(1500);
/// How long nobody walks before the camera goes back to the host.
const REST: Duration = Duration::from_secs(2);

/// A member's walk.
#[derive(Debug, Clone, Copy)]
struct Walk {
    /// since when
    since: Instant,
    /// when it was last seen to move
    last: Instant,
}

/// What the camera goes by (members by their GUIDs).
#[derive(Debug, Default)]
pub struct Camera {
    /// when the party was last looked at
    looked: Option<Instant>,
    /// where each member stood then
    stood: BTreeMap<String, Pos>,
    /// the walks under way
    walks: BTreeMap<String, Walk>,
    /// when the camera was last turned
    turned: Option<Instant>,
    /// since when nobody walks
    quiet: Option<Instant>,
    /// whether the camera is on a member other than the host for its walk
    following: bool,
}

impl Camera {
    /// Whether the camera follows somebody other than the host (who is then not taken back under control).
    pub fn following(&self) -> bool {
        self.following
    }

    /// Looks at the party (`party`: the host first) and turns the camera to whoever walks; `fight` while one runs.
    pub fn follow(&mut self, bridge: &Bridge, party: &[String], fight: bool) -> Result<(), BridgeError> {
        let now = Instant::now();
        if self.looked.is_some_and(|t| now.duration_since(t) < EVERY) {
            return Ok(());
        }
        // (A walk is told only by two looks close together.)
        let again = self.looked.is_some_and(|t| now.duration_since(t) < STILL * 2);
        self.looked = Some(now);
        let Some(host) = party.first() else { return Ok(()) };
        let mut asks: Vec<Value> = party.iter().map(|m| json!({ "query": "GetPosition", "args": [m, null, null, null] })).collect();
        asks.push(json!({ "query": "GetHostCharacter", "args": [null] }));
        asks.extend(party.iter().map(|m| json!({ "query": "InSamePartyGroup", "args": [m, host, null] })));
        let answers = bridge.batch(&asks)?;
        let Some(selected) = answers.get(party.len()).and_then(|a| a.pointer("/args/0")).and_then(Value::as_str) else { return Ok(()) };
        for (i, (member, answer)) in party.iter().zip(&answers).enumerate() {
            let coordinate = |k: usize| answer.pointer(&format!("/args/{k}")).and_then(Value::as_f64);
            let (Some(x), Some(y), Some(z)) = (coordinate(1), coordinate(2), coordinate(3)) else { continue };
            // (One of the host's group follows it, or is called to it: its walk is the group's, and the host keeps the camera.)
            let follows = i > 0 && !fight && answers.get(party.len() + 1 + i).and_then(|a| a.pointer("/args/2")).and_then(Value::as_i64) == Some(1);
            self.note(guid(member), [x, y, z], again, follows, now);
        }
        if let Some(who) = self.turn(guid(selected), guid(host), fight, now) {
            if let Some(member) = party.iter().find(|m| guid(m) == who) {
                log_debug!(LOG, "the camera turns to {member}");
                bridge.control(member)?;
            }
        }
        Ok(())
    }

    /// Notes where `who` stands now (`again`: the last look a moment ago); one that follows the host's group
    /// (`follows`) is never taken to walk.
    fn note(&mut self, who: &str, at: Pos, again: bool, follows: bool, now: Instant) {
        self.look(who, at, again && !follows, now);
        if follows {
            self.walks.remove(who);
        }
    }

    /// Notes where `who` stands now (`again`: the last look a moment ago).
    fn look(&mut self, who: &str, at: Pos, again: bool, now: Instant) {
        let before = self.stood.insert(who.to_string(), at);
        if again && before.map(|b| flat_distance(b, at)).is_some_and(|d| d > STEP && d < LEAP) {
            self.walks.entry(who.to_string()).and_modify(|w| w.last = now).or_insert(Walk { since: now, last: now });
        }
    }

    /// Whom the camera is to turn to now, `selected` the one it is on: nobody while the selected one walks; the one
    /// walking longest; once nobody walks, the host (outside a fight).
    fn turn(&mut self, selected: &str, host: &str, fight: bool, now: Instant) -> Option<String> {
        self.walks.retain(|_, w| now.duration_since(w.last) < STILL);
        if self.walks.is_empty() {
            self.quiet.get_or_insert(now);
        } else {
            self.quiet = None;
        }
        if self.walks.contains_key(selected) {
            self.following = selected != host;
            return None;
        }
        let held = self.turned.is_some_and(|t| now.duration_since(t) < HOLD);
        let walker = self.walks.iter().filter(|(_, w)| now.duration_since(w.since) >= UNDERWAY).min_by_key(|(_, w)| w.since).map(|(who, _)| who.clone());
        let to = match walker {
            Some(who) => Some(who),
            None => {
                let rested = self.quiet.is_some_and(|t| now.duration_since(t) >= REST);
                if rested || selected == host {
                    self.following = false;
                }
                (!fight && rested && selected != host).then(|| host.to_string())
            }
        };
        let to = to.filter(|_| !held)?;
        self.turned = Some(now);
        self.following = to != host;
        Some(to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A look at host `a` and companion `b` standing at these easts, `ms` after `start`.
    fn look(camera: &mut Camera, start: Instant, ms: u64, a: f64, b: f64) -> Instant {
        let now = start + Duration::from_millis(ms);
        camera.look("a", [a, 0.0, 0.0], true, now);
        camera.look("b", [b, 0.0, 0.0], true, now);
        now
    }

    #[test]
    fn the_camera_goes_with_whoever_walks_and_back() {
        let (mut camera, start) = (Camera::default(), Instant::now());
        let now = look(&mut camera, start, 0, 0.0, 0.0);
        assert_eq!(camera.turn("a", "a", false, now), None);
        let now = look(&mut camera, start, 400, 0.0, 2.0);
        assert_eq!(camera.turn("a", "a", false, now), None, "a walk barely begun");
        let now = look(&mut camera, start, 800, 0.0, 4.0);
        assert_eq!(camera.turn("a", "a", false, now), Some("b".to_string()), "the companion walks, the host stands");
        assert!(camera.following());
        let now = look(&mut camera, start, 1200, 0.0, 6.0);
        assert_eq!(camera.turn("b", "a", false, now), None, "on it as it walks");
        let now = look(&mut camera, start, 2400, 0.0, 6.0);
        assert_eq!(camera.turn("b", "a", false, now), None, "just stopped");
        assert!(camera.following());
        let now = look(&mut camera, start, 4600, 0.0, 6.0);
        assert_eq!(camera.turn("b", "a", false, now), None, "quiet a moment: it may walk on");
        let now = look(&mut camera, start, 6700, 0.0, 6.0);
        assert_eq!(camera.turn("b", "a", true, now), None, "in a fight the game selects");
        assert_eq!(camera.turn("b", "a", false, now), Some("a".to_string()), "back to the host");
        assert!(!camera.following());
    }

    #[test]
    fn a_follower_stepping_into_its_place_does_not_take_the_camera() {
        let (mut camera, start) = (Camera::default(), Instant::now());
        for (ms, b) in [(0, 0.0), (400, 2.0), (800, 4.0), (1200, 6.0)] {
            let now = start + Duration::from_millis(ms);
            camera.note("a", [0.0, 0.0, 0.0], true, false, now);
            camera.note("b", [b, 0.0, 0.0], true, true, now);
            assert_eq!(camera.turn("a", "a", false, now), None, "one of the host's group walks: the host keeps the camera");
            assert!(!camera.following());
        }
        // (Parted from the group, its walk is its own.)
        for (ms, b) in [(1600, 8.0), (2000, 10.0)] {
            camera.note("b", [b, 0.0, 0.0], true, false, start + Duration::from_millis(ms));
        }
        assert_eq!(camera.turn("a", "a", false, start + Duration::from_millis(2000)), Some("b".to_string()));
    }

    #[test]
    fn a_walking_host_keeps_the_camera() {
        let (mut camera, start) = (Camera::default(), Instant::now());
        look(&mut camera, start, 0, 0.0, 0.0);
        look(&mut camera, start, 400, 2.0, 2.0);
        let now = look(&mut camera, start, 800, 4.0, 4.0);
        assert_eq!(camera.turn("a", "a", false, now), None);
        assert!(!camera.following());
        let now = look(&mut camera, start, 1200, 100.0, 4.0);
        assert_eq!(camera.turn("a", "a", false, now), None, "a leap is no walk");
    }
}
