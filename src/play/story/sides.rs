//! What the party does by the way while it pursues an objective (light, loot, gear, packs, books, talks), and the guard that
//! keeps any of it from holding the party on one spot.
//!
//! Each of these activities has its own ways of leaving what does not come off, and each was found, one time or another, to
//! take up again at the next step what it had just left: the host stood before one trap for two minutes so, a hundred and
//! twenty tries one after another (2026-12-16). So whatever an activity says it does, the time it keeps the host about one spot
//! with nothing got is counted here, and one that has held it for [`HELD`] sits out for a while, longer each time it
//! does so again.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::{gear, loot, Goal, Objective, Player, Step};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_warning;
use crate::logging::Logger;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.sides");

/// How long an activity may keep the host about one spot, with nothing got, before it sits out.
const HELD: Duration = Duration::from_secs(8);
/// How many steps of its own it has taken by then, at the least.
const HELD_STEPS: u32 = 8;
/// How far the host goes from where an activity's stand began for it to have got somewhere, in metres.
const SPOT: f64 = 3.0;
/// How long between two steps of an activity is the longest that counts to its stand (a window's show, a slow request).
const COUNTED: Duration = Duration::from_millis(1500);
/// How long after an activity's last step its stand is over.
const OVER: Duration = Duration::from_secs(6);
/// How long an activity sits out the first time (twice as long each time after), and the longest.
const BENCH: (Duration, Duration) = (Duration::from_secs(60), Duration::from_secs(16 * 60));
/// How the steps that got something begin: a stand is counted anew from each.
const GOT: [&str; 6] = ["took all", "picked something up", "picked up", "looted", "emptied a container", "read "];
/// How the steps begin that wait on the game's own time: the dice of a trap's or a lock's roll.
const WAITS: [&str; 2] = ["disarming a trap", "picking a lock"];

/// Whether a party member lies at no hit points and is not dead (a rest is what mends it).
pub(super) fn someone_at_no_hp(player: &mut Player) -> Result<bool, BridgeError> {
    for member in super::party(player)? {
        if player.bridge.hitpoints(&member)? == Some(0) && !player.bridge.is("IsDead", &member)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether a party member lies down (at no hit points, not dead) within a few metres of the host: helped up where it lies,
/// even where the host goes alone (nobody walks anywhere for it then).
pub(super) fn downed_near(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    for member in super::party(player)? {
        if player.bridge.hitpoints(&member)? == Some(0) && !player.bridge.is("IsDead", &member)? && player.bridge.distance(host, &member)?.is_some_and(|d| d < 4.0) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// An activity's stand about one spot.
#[derive(Debug, Clone, Copy)]
struct Stand {
    /// where the host stood as it began
    spot: Pos,
    /// when its last step was
    last: Instant,
    /// how long it has held the host there
    held: Duration,
    /// how many steps it took
    steps: u32,
}

/// What the guard remembers.
#[derive(Debug, Clone, Default)]
pub(super) struct Sides {
    /// the stand each activity is in
    stands: BTreeMap<&'static str, Stand>,
    /// the activities that sit out: until when, and how many times each has sat out
    benched: BTreeMap<&'static str, (Instant, u32)>,
}

impl Sides {
    /// Whether the activity `name` sits out at `now`.
    fn sits_out(&self, name: &str, now: Instant) -> bool {
        self.benched.get(name).is_some_and(|(until, _)| now < *until)
    }

    /// Takes in a step of the activity `name`, which said `said` with the host at `at`: how long it sits out from now, if it
    /// has held the party for nothing.
    fn took(&mut self, name: &'static str, said: &str, at: Pos, now: Instant) -> Option<Duration> {
        let fresh = Stand { spot: at, last: now, held: Duration::ZERO, steps: 0 };
        let stand = self.stands.entry(name).or_insert(fresh);
        if flat_distance(stand.spot, at) > SPOT || now.saturating_duration_since(stand.last) > OVER || GOT.iter().any(|got| said.starts_with(got)) {
            *stand = fresh;
            return None;
        }
        if !WAITS.iter().any(|wait| said.starts_with(wait)) {
            stand.held += now.saturating_duration_since(stand.last).min(COUNTED);
            stand.steps += 1;
        }
        stand.last = now;
        if stand.held < HELD || stand.steps < HELD_STEPS {
            return None;
        }
        self.stands.remove(name);
        let times = self.benched.get(name).map_or(0, |(_, times)| *times);
        let out = (BENCH.0 * 2u32.saturating_pow(times.min(8))).min(BENCH.1);
        self.benched.insert(name, (now + out, times + 1));
        Some(out)
    }

    /// Forgets every stand and who sits out (a game loaded).
    pub(super) fn loaded(&mut self) {
        *self = Sides::default();
    }
}

/// Runs the activity `name` unless it sits out, and counts the step it takes (see [`Sides`]).
fn guarded(player: &mut Player, host: &str, name: &'static str, activity: impl FnOnce(&mut Player) -> Result<Option<Step>, BridgeError>) -> Result<Option<Step>, BridgeError> {
    if player.story.sides.sits_out(name, Instant::now()) {
        return Ok(None);
    }
    let Some(step) = activity(player)? else { return Ok(None) };
    if let (Step::Acted(said) | Step::Waited(said), Some(at)) = (&step, player.bridge.position(host)?) {
        if let Some(out) = player.story.sides.took(name, said, at, Instant::now()) {
            log_warning!(LOG, "{name} held the party about [{:.0}, {:.0}, {:.0}] for nothing (\"{said}\"): left for {} s", at[0], at[1], at[2], out.as_secs());
            player.travel.walk = None;
            player.story.last_order = None;
        }
    }
    Ok(Some(step))
}

/// Sees to the party by the way, out of fights and talks: the first of its activities that has something to do, if one
/// has (`began`: when this pass began).
pub(super) fn step(player: &mut Player, host: &str, o: &Objective, began: Instant) -> Result<Option<Step>, BridgeError> {
    // (Whoever of the party wears the "!" is heard before anything else, where the objective under way can wait for it.)
    let free = o.unseen.is_empty() && !o.unsaved && o.wards.is_empty();
    if free {
        if let Some(step) = guarded(player, host, "hearing the party", |p| crate::play::talkers::mates(p, host))? {
            return Ok(Some(step));
        }
    }
    if let Some(step) = guarded(player, host, "the light", |p| gear::light(p, host))? {
        return Ok(Some(step));
    }
    // (The laden are lightened before more is picked up: the loot of a battle left the host laden at the last body, 2026-12-20.)
    if let Some(step) = guarded(player, host, "the laden", crate::play::pack::relieve)? {
        return Ok(Some(step));
    }
    // (A walk to a container under way is finished before a body is walked to: no going there, away and back.)
    if player.story.loot.foraging() {
        if let Some(step) = guarded(player, host, "foraging", |p| loot::keep(p, host, o))? {
            return Ok(Some(step));
        }
    }
    if let Some(step) = guarded(player, host, "looting", |p| loot::step(p, host))? {
        return Ok(Some(step));
    }
    if let Some(step) = guarded(player, host, "fetching the party's belongings", |p| loot::belongings(p, host))? {
        return Ok(Some(step));
    }
    if let Some(step) = guarded(player, host, "arming", |p| gear::arms(p, host))? {
        return Ok(Some(step));
    }
    // (One of the three checks a pass: each lists the packs, and all three at once stood the party for five seconds
    // after every looting.)
    if !player.story.gear.seen_to_since(began) {
        if let Some(step) = guarded(player, host, "dressing", |p| gear::wear(p, host))? {
            return Ok(Some(step));
        }
    }
    if !player.story.gear.seen_to_since(began) {
        if let Some(step) = guarded(player, host, "armouring", |p| gear::step(p, host))? {
            return Ok(Some(step));
        }
    }
    if let Some(step) = guarded(player, host, "the packs", |p| crate::play::pack::tidy(p, host))? {
        return Ok(Some(step));
    }
    if o.unseen.is_empty() && !o.unsaved {
        if let Some(step) = guarded(player, host, "reading", loot::books::read)? {
            return Ok(Some(step));
        }
    }
    if let Some(step) = guarded(player, host, "foraging", |p| loot::keep(p, host, o))? {
        return Ok(Some(step));
    }
    // (Whoever has something to say is heard, where the objective under way is none that must not wait.)
    if free {
        let roaming = matches!(o.goal, Goal::Explore | Goal::Hunt);
        return guarded(player, host, "talking", |p| crate::play::talkers::step(p, host, roaming));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quarter of a second on from `t`, `n` times.
    fn later(t: Instant, n: u32) -> Instant {
        t + Duration::from_millis(250) * n
    }

    #[test]
    fn an_activity_that_holds_the_host_for_nothing_sits_out_longer_each_time() {
        let (mut sides, t) = (Sides::default(), Instant::now());
        let out = (0..200).find_map(|n| sides.took("looting", "walking up to a trap", [0.0, 0.0, 0.0], later(t, n)).map(|out| (n, out)));
        assert_eq!(out, Some((32, BENCH.0)), "after eight seconds of it");
        assert!(sides.sits_out("looting", later(t, 33)) && !sides.sits_out("talking", later(t, 33)));
        let again = later(t, 33) + BENCH.0;
        assert!(!sides.sits_out("looting", again));
        let out = (0..200).find_map(|n| sides.took("looting", "walking up to a trap", [0.0, 0.0, 0.0], later(again, n)));
        assert_eq!(out, Some(BENCH.0 * 2));
    }

    #[test]
    fn a_walk_a_thing_got_and_a_roll_s_dice_are_no_stand() {
        let (mut sides, t) = (Sides::default(), Instant::now());
        assert!((0..200).all(|n| sides.took("looting", "walking to a container", [f64::from(n), 0.0, 0.0], later(t, n)).is_none()), "the host walks");
        let said = ["opening a container", "opening a container", "took all from the open container"];
        assert!((0..200).all(|n| sides.took("foraging", said[n as usize % 3], [0.0; 3], later(t, n)).is_none()), "chest after chest on one spot");
        assert!((0..200).all(|n| sides.took("traps", "disarming a trap", [0.0; 3], later(t, n)).is_none()), "the dice take their time");
    }

    #[test]
    fn steps_far_between_are_no_stand() {
        let (mut sides, t) = (Sides::default(), Instant::now());
        assert!((0..50).all(|n| sides.took("the packs", "saw to an elixir", [0.0; 3], t + (OVER + COUNTED) * n).is_none()));
    }
}
