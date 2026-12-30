//! What the party does by the way while it pursues an objective (light, loot, gear, packs, books, talks), and the guard that
//! keeps any of it from holding the party on one spot.
//!
//! Each of these activities has its own ways of leaving what does not come off, and each was found, one time or another, to
//! take up again at the next step what it had just left: the host stood before one trap for two minutes so, a hundred and
//! twenty tries one after another (2026-12-16). So whatever an activity says it does, the time it keeps the host about one spot
//! with nothing got is counted here, and one that has held it for [`HELD`] sits out for a while, longer each time it
//! does so again.
//!
//! What the game crashed at twice within the hour is left the same way ([`super::Story::put_off_crashing`]), and so is a deed nobody was to
//! see that the party was caught for twice, each time with a cell or a fight all that was left ([`super::Story::caught`]).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::upkeep::busk;
use super::walkthrough::Done;
use super::{gear, loot, target, travel, Goal, Ground, Objective, Player, Step, Story};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::{log_info, log_warning};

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
/// How long an activity sits out at which the game crashed again and again.
const CRASHING: Duration = Duration::from_secs(60 * 60);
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

/// How long after a deed done unseen a guard who asks is taken to ask about it, and how many times the party is caught for one before it is left: once, for a save loaded to try one's luck
/// again is no player's way.
const DEED: (Duration, u32) = (Duration::from_secs(150), 1);

/// What the guard remembers.
#[derive(Debug, Clone, Default)]
pub(super) struct Sides {
    /// the stand each activity is in
    stands: BTreeMap<&'static str, Stand>,
    /// the activities that sit out: until when, and how many times each has sat out
    benched: BTreeMap<&'static str, (Instant, u32)>,
    /// the activity the party's last step was one of, if it was
    at: Option<&'static str>,
    /// the activities the game crashed at again and again: until when each sits out, whatever is loaded meanwhile
    crashing: BTreeMap<&'static str, Instant>,
    /// the last deed done that nobody was to see, and when
    deed: Option<(&'static str, Instant)>,
    /// how many times the party was caught for each deed, whatever is loaded meanwhile
    caught: BTreeMap<&'static str, u32>,
}

impl Sides {
    /// Notes that the objective `name`, a deed nobody was to see, is done.
    pub(super) fn did_unseen(&mut self, name: &'static str) {
        self.deed = Some((name, Instant::now()));
    }

    /// Whether the activity `name` sits out at `now`.
    fn sits_out(&self, name: &str, now: Instant) -> bool {
        self.benched.get(name).is_some_and(|(until, _)| now < *until) || self.crashing.get(name).is_some_and(|until| now < *until)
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

    /// Forgets every stand and who sits out (a game loaded), but for what the game crashed at and what the party was caught for: a load follows both.
    pub(super) fn loaded(&mut self) {
        *self = Sides { crashing: std::mem::take(&mut self.crashing), caught: std::mem::take(&mut self.caught), ..Sides::default() };
    }
}

/// What the way to the objective is weighed by: what it is after, or the hunt's prey; for a platform ride, the call
/// stone nearest `who` (the lever lies on the platform, which may stand at the other end of its shaft: the Gauntlet's
/// disc, and every step below it, was given up so).
fn bound_of(player: &mut Player, who: &str, o: &Objective) -> Result<Option<String>, BridgeError> {
    if let Goal::Ride(_, calls) = o.goal {
        if let Some(call) = travel::call_stone(player, who, calls)? {
            return Ok(Some(call));
        }
    }
    Ok(target(&o.goal).map(str::to_string).or_else(|| player.story.hunt.prey().filter(|_| o.goal == Goal::Hunt && o.ground == Ground::Anywhere).map(str::to_string)))
}

/// How far what an objective walks to goes from where it stood for the way to it to be weighed anew, in metres.
const GONE_ELSEWHERE: f64 = 150.0;

/// What the objective walks to, where the way to it is to be weighed now (a walk, a journey first, or no way): once as the
/// objective is taken up, and again when it has gone elsewhere since. (Halsin stood by the shore as his talk was taken up and
/// went to camp with Thaniel a moment later: the party stood five minutes asking for a walk to a camp no walk leads to,
/// 2026-12-15.)
pub(super) fn bound_anew(player: &mut Player, who: &str, o: &Objective) -> Result<Option<String>, BridgeError> {
    let Some(bound) = bound_of(player, who, o)? else { return Ok(None) };
    let at = player.bridge.position(&bound)?;
    let stays = |was: &Option<Pos>| was.zip(at).is_none_or(|(was, at)| crate::bridge::osi::flat_distance(was, at) < GONE_ELSEWHERE);
    if player.story.reach_asked.as_ref().is_some_and(|(name, asked, was)| *name == o.name && *asked == bound && stays(was)) {
        return Ok(None);
    }
    player.story.reach_asked = Some((o.name, bound.clone(), at));
    Ok(Some(bound))
}

impl Story {
    /// What the party is at: the activity by the way its last step was one of, else the objective pursued.
    pub(crate) fn at_work(&self) -> Option<&'static str> {
        self.sides.at.or(self.current.as_ref().map(|(name, _)| *name))
    }

    /// Takes in that the party was caught, a cell or a fight all that was left: what for (the deed under way or done a moment ago, None where
    /// there was none), and whether it is given up, for it was caught for it before.
    pub(crate) fn caught(&mut self) -> Option<(&'static str, bool)> {
        let under_way = self.current().filter(|o| o.unwatched).map(|o| o.name);
        let deed = under_way.or_else(|| self.sides.deed.filter(|(_, at)| at.elapsed() < DEED.0).map(|(name, _)| name))?;
        let times = self.sides.caught.entry(deed).or_insert(0);
        *times += 1;
        let left = *times >= DEED.1;
        if left {
            self.give_up(deed);
        }
        Some((deed, left))
    }

    /// Puts off `name`, at which the game crashed again and again: an activity by the way sits out an hour, a side objective or a round of
    /// shops is given up. Whether it was (the story cannot go on without the others).
    pub(crate) fn put_off_crashing(&mut self, name: &'static str) -> bool {
        match super::walkthrough::branches::step_named(name) {
            Some(o) if !o.optional && !matches!(o.goal, Goal::Shop(_) | Goal::Prizes) => return false,
            Some(o) => self.give_up(o.name),
            None => {
                self.sides.crashing.insert(name, Instant::now() + CRASHING);
            }
        }
        true
    }
}

/// Runs the activity `name` unless it sits out, and counts the step it takes (see [`Sides`]).
fn guarded(player: &mut Player, host: &str, name: &'static str, activity: impl FnOnce(&mut Player) -> Result<Option<Step>, BridgeError>) -> Result<Option<Step>, BridgeError> {
    if player.story.sides.sits_out(name, Instant::now()) {
        return Ok(None);
    }
    let Some(step) = activity(player)? else { return Ok(None) };
    player.story.sides.at = Some(name);
    if let (Step::Acted(said) | Step::Waited(said), Some(at)) = (&step, player.bridge.position(host)?) {
        if let Some(out) = player.story.sides.took(name, said, at, Instant::now()) {
            log_warning!(LOG, "{name} held the party about [{:.0}, {:.0}, {:.0}] for nothing (\"{said}\"): left for {} s", at[0], at[1], at[2], out.as_secs());
            player.travel.walk = None;
            player.story.last_order = None;
        }
    }
    Ok(Some(step))
}

/// Whether the `host` is in the middle of a jump or on a ladder, which its walk sees to.
fn on_its_way_over(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    if super::chart::jumping(player) || super::chart::mid_jump(player, host) {
        return Ok(true);
    }
    // (Asked of the game only where a climb was ordered of late.)
    if !player.travel.ladders.contains_key(crate::bridge::osi::guid(host)) {
        return Ok(false);
    }
    let Some(at) = player.bridge.position(host)? else { return Ok(false) };
    super::travel::ladder::on_one(player, host, at)
}

/// Sees to the party by the way, out of fights and talks: the first of its activities that has something to do, if one
/// has (`began`: when this pass began).
pub(super) fn step(player: &mut Player, host: &str, o: &Objective, began: Instant) -> Result<Option<Step>, BridgeError> {
    player.story.sides.at = None;
    // (Nothing is picked up, opened or gone to out of the air or off a ladder: a herb asked for a second into a jump took Lae'zel back out of it, the jump counted as one that does not land,
    // and the party went by the map to a waypoint for it, 2026-12-27.)
    if on_its_way_over(player, host)? {
        return Ok(None);
    }
    if loot::loose::taking(player, host)? {
        return Ok(Some(Step::Waited("something is being picked up".into())));
    }
    // (Whoever of the party wears the "!" is heard before anything else, where the objective under way can wait for it.)
    let free = o.unseen.is_empty() && !o.unsaved && o.wards.is_empty();
    if free {
        // (A performance in the streets is played to its end, its coins and all, before anything else calls the party away.)
        if player.story.upkeep.busk.under_way() {
            if let Some(step) = busk::step(player, host, o)? {
                return Ok(Some(step));
            }
        }
    }
    // (Before a step that must not be saved in as well, where the party stands together and hides from nobody: at the Inquisitor's planecaster Lae'zel had her word
    // on what Vlaakith asks, 2026-12-25.)
    if o.unseen.is_empty() && o.wards.is_empty() && !o.apart && !o.unwatched {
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
    // (What a check of the party's has just shown, where it stands: made use of before the way goes on past it.)
    if free {
        if let Some(step) = guarded(player, host, "what was noticed", |p| loot::finds::step(p, host, o))? {
            return Ok(Some(step));
        }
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
    if let Some(step) = guarded(player, host, "a fight by the way", |p| super::hunt::aside::step(p, host, o))? {
        return Ok(Some(step));
    }
    if let Some(step) = guarded(player, host, "a look aside", |p| super::explore::areas::aside::step(p, host, o))? {
        return Ok(Some(step));
    }
    // (The bard hired for it plays to the next group: the achievement "Busker".)
    if free {
        if let Some(step) = busk::step(player, host, o)? {
            return Ok(Some(step));
        }
    }
    // (Whoever has something to say is heard, where the objective under way is none that must not wait.)
    if free {
        let roaming = matches!(o.goal, Goal::Explore | Goal::Hunt);
        return guarded(player, host, "talking", |p| crate::play::talkers::step(p, host, roaming));
    }
    Ok(None)
}

/// Whether what `done` waits for is something other than `item` to open: a button's wall or door, which moves for longer than a door swings, and which a press while it moves shuts again.
/// (Philomeen's secret door at Grymforge was opened, shut, opened and shut by four presses in seven seconds, and her powder given up, 2026-12-30.)
pub(super) fn slides(done: &Done, item: &str) -> bool {
    match done {
        Done::Opened(door) => *door != item,
        Done::Either(a, b) | Done::Both(a, b) => slides(a, item) || slides(b, item),
        _ => false,
    }
}

/// How many uses of an optional objective's item, with the objective not done after them, are all it is given.
const USE_TRIES: u32 = 4;

/// Gives a side matter up whose item was used as often as it is given (its `retries`, where one use is a roll) and left it undone. Asked before
/// the next use, not as the last is ordered: Tav's fourth shove felled the High Hall's statue, given up that very moment, 2026-12-22.
pub(super) fn used_in_vain(player: &mut Player, o: &Objective) -> bool {
    let vain = o.optional && !matches!(o.goal, Goal::UseOnce(_)) && player.story.uses.0 == o.name && player.story.uses.1 >= if o.retries > 0 { o.retries } else { USE_TRIES };
    if vain {
        log_info!(LOG, "{}: used {} times and nothing came of it: given up", o.name, player.story.uses.1);
        player.story.give_up_for_nothing(o.name);
    }
    vain
}

/// How far from what was used the host stands once that took it elsewhere, in metres, and how long the step is given to be found done there.
const LED_OFF: (f64, Duration) = (20.0, Duration::from_secs(3));

/// Gives a side matter up whose passage was used and took the party elsewhere, the step not done there: gone back to and used again, it leads to the same place. (The ladder out of the Zhentarim's
/// hideout: seven times down the stairs and up it again in twenty seconds, 2026-12-28.)
pub(super) fn led_elsewhere(player: &mut Player, who: &str, o: &Objective, item: &str) -> Result<bool, BridgeError> {
    let Some(used) = player.story.used_at.filter(|_| o.optional && o.passage && player.story.uses.0 == o.name) else { return Ok(false) };
    if used.elapsed() < LED_OFF.1 || !player.arrival.taken_since(used) || player.bridge.distance(who, item)?.is_none_or(|d| d < LED_OFF.0) {
        return Ok(false);
    }
    log_info!(LOG, "{}: {item} took the party elsewhere, and that was not what was wanted: not gone back to", o.name);
    player.story.give_up_for_nothing(o.name);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::super::walkthrough::MAIN_LINE;
    use super::*;

    #[test]
    fn a_button_s_wall_is_given_its_time() {
        let step = |name: &str| MAIN_LINE.iter().find(|o| o.name == name).unwrap_or_else(|| panic!("{name}: in the line"));
        let slid = |name: &str| matches!(step(name).goal, Goal::Use(item) if slides(&step(name).done, item));
        assert!(slid("press the hidden button in Grymforge's old refectory") && slid("open Hope's cell"));
        assert!(!slid("open Counsellor Florrick's cell"), "a door used is the door that opens");
    }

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
    fn what_the_game_crashed_at_is_put_off_through_the_load_after_it() {
        let mut story = Story::default();
        assert_eq!(story.at_work(), None);
        let shops = "buy from the Lower City's shops";
        story.current = Some((shops, Instant::now()));
        assert_eq!(story.at_work(), Some(shops), "the objective, with nothing by the way");
        story.sides.at = Some("foraging");
        assert_eq!(story.at_work(), Some("foraging"));
        assert!(story.put_off_crashing("foraging") && story.put_off_crashing(shops));
        story.loaded();
        assert!(story.sides.sits_out("foraging", Instant::now()) && !story.sides.sits_out("looting", Instant::now()), "the load after the crash changes nothing");
        assert!(story.given_up().contains_key(shops), "a round of shops is done with");
        let must = MAIN_LINE.iter().find(|o| !o.optional && !matches!(o.goal, Goal::Shop(_) | Goal::Prizes)).expect("the line has steps it cannot do without");
        assert!(!story.put_off_crashing(must.name), "the story cannot go on without it");
    }

    #[test]
    fn a_deed_the_party_is_caught_for_is_left() {
        let mut story = Story::default();
        assert_eq!(story.caught(), None, "nothing was done");
        let deed = MAIN_LINE.iter().find(|o| o.unwatched && o.optional).expect("there are deeds nobody is to see").name;
        story.sides.did_unseen(deed);
        assert_eq!(story.caught(), Some((deed, true)), "the load after it is no second try");
        assert!(story.given_up().contains_key(deed));
        story.loaded();
        assert_eq!(story.caught(), None, "the save is from before it");
        assert!(story.given_up().contains_key(deed), "nor does the load take back that it was given up");
    }

    #[test]
    fn steps_far_between_are_no_stand() {
        let (mut sides, t) = (Sides::default(), Instant::now());
        assert!((0..50).all(|n| sides.took("the packs", "saw to an elixir", [0.0; 3], t + (OVER + COUNTED) * n).is_none()));
    }
}
