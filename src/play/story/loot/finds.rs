//! What a passed check shows, made use of (the user, 2026-12-22: "act according to every ability check that passed").
//!
//! The game rolls by itself for whoever comes near what is hidden: a loose plank, a stash behind a stone, a key in the dirt, a button in a
//! bust, a sliding door. Passed, the thing stands there to be used from then on, and whoever plays walks over and does so. The bot heard
//! nothing of it: Shadowheart saw the loose plank by the docks, and the party walked on past what lay under it. So each find is
//! told in the log, walked to where it lies near and the objective can wait, and used as its kind asks ([`Kind`]):
//! - what holds something is emptied by the forager ([`super::forage`]), its lock picked where it has one;
//! - what can be carried (a key, a ring, a note) is picked up;
//! - a door, a button, a painting is used once, as the explorer does with a lever (what that leaves alone, this does too);
//! - a mound is dug up ([`crate::play::story::explore::treasure`]);
//! - a trap is [`super::traps`]' to make safe, a passage elsewhere the exploring's to take: told, and left to them.
//!
//! What belongs to somebody is only touched while nobody looks; where somebody does, it is come back to a while later, and left after a
//! few times. Nobody stands about for it.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use super::{jars, lock, LOG};
use crate::bridge::osi::{flat_distance, guid, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::explore::{off_limits, tinker, treasure};
use crate::play::story::travel;
use crate::play::story::walkthrough::Objective;
use crate::play::{Player, Step};

/// How far from the host a find is walked to, in metres: flat, and up or down.
const REACH: (f64, f64) = (40.0, 8.0);
/// How long the walk to one may take before it is left.
const WALK: Duration = Duration::from_secs(60);
/// How long a find somebody looked at is left before it is come back to, and how many times.
const LATER: (Duration, u32) = (Duration::from_secs(180), 3);
/// How near the host stands to use one: as near as that, or as near as it gets within the other.
const BY_IT: (f64, f64) = (2.5, 5.0);
/// How many finds are kept in mind.
const KEPT: usize = 40;
/// What the activity is called in the log.
const NAME: &str = "what was noticed";
/// What the names of traps and of what sets them off hold.
const TRAPS: [&str; 9] = ["trap", "gaspit", "vent", "pressureplate", "pressure_plate", "tripwire", "turret", "mine", "landmine"];
/// What the names of things only the story's own scripts use hold.
const SCRIPTS: [&str; 3] = ["helper_", "trigger", "dummy"];

/// What a find is, by what is done with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// it holds something: emptied
    Holds,
    /// it can be carried: picked up
    Carried,
    /// it is there to be used (a door, a button, a painting): used once
    Used,
    /// a mound of dirt: dug up
    Mound,
    /// a trap: made safe by those who see to them
    Trap,
    /// it leads elsewhere: the exploring's
    Way,
    /// nothing is to be done with it: gone, empty, or no more than a sight
    Nothing,
}

/// What the game says of a find.
#[derive(Debug, Clone, Default, PartialEq)]
struct Look {
    /// where it stands (None: nowhere)
    at: Option<Pos>,
    /// whether it is on the stage
    staged: bool,
    /// whether it lies in somebody's pack or in a chest
    packed: bool,
    /// whether it opens as a container does
    container: bool,
    /// whether something is in it
    full: bool,
    /// whether its lock is shut
    locked: bool,
    /// whether it can be picked up
    carried: bool,
    /// whether it can be used
    usable: bool,
    /// whether it is a trap that is armed
    armed: bool,
    /// whether it leads elsewhere
    leads: bool,
    /// whether it belongs to somebody
    owned: bool,
}

/// A find not yet seen to.
#[derive(Debug, Clone)]
struct Find {
    /// the thing
    what: String,
    /// since when the host walks to it
    since: Option<Instant>,
    /// until when it is left, and how many times it was
    left: Option<(Instant, u32)>,
}

/// What is remembered of the finds.
#[derive(Debug, Clone, Default)]
pub(crate) struct Finds {
    /// those not yet seen to
    open: Vec<Find>,
    /// the GUIDs of every find ever taken in: each is seen to once
    known: BTreeSet<String>,
    /// the GUIDs of those done with, and when, in seconds of the calendar: kept across the bot's runs (the game tells them all again to each: the beam by the grove was
    /// walked back to and used a second time, 2026-12-23)
    pub(crate) seen_to: BTreeMap<String, u64>,
}

impl Finds {
    /// A save was loaded: what was seen to is told by [`Finds::rewind`], the rest is taken in anew.
    pub(super) fn loaded(&mut self) {
        *self = Finds { seen_to: std::mem::take(&mut self.seen_to), ..Finds::default() };
    }

    /// The save loaded was made at second `saved` of the calendar: what was seen to after it is there to be seen to again.
    pub(crate) fn rewind(&mut self, saved: u64) {
        if saved > 0 {
            self.seen_to.retain(|_, at| *at <= saved);
        }
    }

    /// Takes in that `what` was found; whether that is news.
    fn add(&mut self, what: &str) -> bool {
        if !self.known.insert(guid(what).to_string()) || self.seen_to.contains_key(guid(what)) {
            return false;
        }
        self.open.push(Find { what: what.to_string(), since: None, left: None });
        let over = self.open.len().saturating_sub(KEPT);
        self.open.drain(..over);
        true
    }

    /// `what` is done with.
    fn done(&mut self, what: &str) {
        self.open.retain(|f| f.what != what);
        self.seen_to.insert(guid(what).to_string(), SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()));
    }

    /// Leaves `what` for a while from `now`; false once it was left often enough, and is done with.
    fn put_off(&mut self, what: &str, now: Instant) -> bool {
        let Some(find) = self.open.iter_mut().find(|f| f.what == what) else { return false };
        let times = find.left.map_or(0, |(_, times)| times) + 1;
        if times >= LATER.1 {
            self.done(what);
            return false;
        }
        (find.since, find.left) = (None, Some((now + LATER.0, times)));
        true
    }

    /// Those to be looked at at `now`: the one walked to alone, else all that are not left for a while.
    fn due(&self, now: Instant) -> Vec<String> {
        if let Some(find) = self.open.iter().find(|f| f.since.is_some()) {
            return vec![find.what.clone()];
        }
        self.open.iter().filter(|f| f.left.is_none_or(|(until, _)| now >= until)).map(|f| f.what.clone()).collect()
    }
}

/// What `name` is, as the game speaks of it.
fn kind(name: &str, look: &Look) -> Kind {
    let name = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    match look {
        // (A mound is known by what lies under it, whatever can be done with the dirt.)
        _ if look.at.is_none() || !look.staged || look.packed || has(&SCRIPTS) => Kind::Nothing,
        _ if look.armed || has(&TRAPS) => Kind::Trap,
        _ if treasure::is_mound(&name) => Kind::Mound,
        _ if look.container && look.full => Kind::Holds,
        _ if look.container => Kind::Nothing,
        _ if look.carried => Kind::Carried,
        _ if look.leads => Kind::Way,
        _ if look.usable => Kind::Used,
        _ => Kind::Nothing,
    }
}

/// What the game says of each of `things`.
fn look(player: &Player, things: &[String]) -> Result<Vec<Look>, BridgeError> {
    /// The questions asked of each, its place last.
    const ASKED: [&str; 12] = [
        "IsOnStage",
        "GetInventoryOwner",
        "GetDirectInventoryOwner",
        "IsContainer",
        "IsInventoryEmpty",
        "IsLocked",
        "GetCanPickUp",
        "GetCanInteract",
        "GetDisableUse",
        "IsTrapArmed",
        "GetTeleportTarget",
        "GetOwner",
    ];
    let mut asks = Vec::new();
    for thing in things {
        asks.extend(ASKED.iter().map(|q| json!({ "query": q, "args": [thing, null] })));
        asks.push(json!({ "query": "GetPosition", "args": [thing, null, null, null] }));
    }
    let answers = player.bridge.batch(&asks)?;
    let each = ASKED.len() + 1;
    let arg = |i: usize, k: usize, at: usize| answers.get(each * i + k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer(&format!("/args/{at}")));
    let yes = |i: usize, k: usize| arg(i, k, 1).and_then(Value::as_i64) == Some(1);
    let named = |i: usize, k: usize| arg(i, k, 1).and_then(Value::as_str).is_some_and(|n| !n.is_empty() && !n.starts_with("NULL_"));
    Ok((0..things.len())
        .map(|i| Look {
            at: (1..4).map(|k| arg(i, ASKED.len(), k).and_then(Value::as_f64)).collect::<Option<Vec<f64>>>().map(|p| [p[0], p[1], p[2]]),
            staged: yes(i, 0),
            packed: named(i, 1) || named(i, 2),
            container: yes(i, 3),
            full: arg(i, 4, 1).and_then(Value::as_i64) == Some(0),
            locked: yes(i, 5),
            carried: yes(i, 6),
            usable: yes(i, 7) && !yes(i, 8),
            armed: yes(i, 9),
            leads: named(i, 10),
            owned: named(i, 11),
        })
        .collect())
}

/// Sees to the nearest find not yet seen to, where the objective `o` can wait for it: the step, or None where there is nothing to do.
pub(crate) fn step(player: &mut Player, host: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    for (who, what) in std::mem::take(&mut player.state.finds) {
        if player.story.loot.finds.add(&what) {
            log_info!(LOG, "{who} has noticed {what}");
        }
    }
    let can_wait = !(o.held || o.stays || o.sleepless || o.guided || o.alone);
    if !can_wait || player.travel.solo || player.story.loot.foraging() || player.story.loot.opening() {
        return Ok(None);
    }
    let due = player.story.loot.finds.due(Instant::now());
    if due.is_empty() {
        return Ok(None);
    }
    let (Some(from), Some(level)) = (player.bridge.position(host)?, player.state.level.clone()) else { return Ok(None) };
    if super::super::chart::perilous(player, from) {
        return Ok(None);
    }
    let looks = look(player, &due)?;
    let mut near = Vec::new();
    for (what, look) in due.into_iter().zip(looks) {
        let kind = kind(&what, &look);
        let Some(at) = look.at.filter(|_| !matches!(kind, Kind::Nothing | Kind::Trap | Kind::Way)) else {
            log_info!(
                LOG,
                "{what}: {}",
                if kind == Kind::Trap {
                    "a trap: made safe where it stands in the way"
                } else if kind == Kind::Way {
                    "it leads elsewhere: the exploring's"
                } else {
                    "nothing to be had of it"
                }
            );
            player.story.loot.finds.done(&what);
            continue;
        };
        if (kind == Kind::Used && tinker::let_be(&what)) || off_limits(player, &level, at) {
            log_info!(LOG, "{what}: let be (it is the walkthrough's, or stands where the party keeps out)");
            player.story.loot.finds.done(&what);
            continue;
        }
        let far = flat_distance(at, from);
        if far <= REACH.0 && (at[1] - from[1]).abs() <= REACH.1 {
            near.push((far, what, look, kind, at));
        }
    }
    let Some((far, what, look, kind, at)) = near.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)) else { return Ok(None) };
    see_to(player, host, &level, (far, &what, &look, kind, at))
}

/// Walks to the find and does with it what its kind asks: the step, or None where it is left.
fn see_to(player: &mut Player, host: &str, level: &str, (far, what, look, kind, at): (f64, &str, &Look, Kind, Pos)) -> Result<Option<Step>, BridgeError> {
    let since = player.story.loot.finds.open.iter().find(|f| f.what == what).and_then(|f| f.since);
    let Some(since) = since else {
        if super::guarded(player, host, what)? || !super::near_enough(player, host, what, false, false)? {
            log_info!(LOG, "{what} ({far:.0} m off): no short way to it, or somebody the party is no match for stands by it");
            player.story.loot.finds.put_off(what, Instant::now());
            return Ok(None);
        }
        log_info!(LOG, "{what} was noticed {far:.0} m off ({kind:?}): the party makes use of it");
        if let Some(find) = player.story.loot.finds.open.iter_mut().find(|f| f.what == what) {
            find.since = Some(Instant::now());
        }
        return Ok(Some(Step::Acted(format!("{NAME}: turning to it"))));
    };
    if since.elapsed() > WALK || travel::walk_up_stalled(player, host, what) {
        log_info!(LOG, "{what}: the party does not get to it: left");
        player.story.loot.finds.put_off(what, Instant::now());
        return Ok(None);
    }
    // (Dug open, it is done with, and the next mound is no part of it: the party set out for one 78 m off, turned back for the objective as soon as it was too far from the first, and
    // so on for 48 seconds, 2026-12-25.)
    if kind == Kind::Mound && treasure::dug(player, what) {
        player.story.loot.finds.done(what);
        return Ok(None);
    }
    if kind == Kind::Mound {
        treasure::look_anew(player);
        let step = treasure::hunt(player, host, level, at, NAME, Some(BY_IT.1))?;
        if step.is_none() {
            player.story.loot.finds.done(what);
        }
        return Ok(step);
    }
    if !travel::walk_up(player, host, what, BY_IT.0, BY_IT.1, NAME)? {
        return Ok(Some(Step::Acted(format!("{NAME}: walking up to it"))));
    }
    if look.owned && lock::looked_at(player, what, host)? {
        let again = player.story.loot.finds.put_off(what, Instant::now());
        log_info!(LOG, "{what} is somebody's, and somebody looks: {}", if again { "later" } else { "left" });
        return Ok(None);
    }
    player.story.loot.finds.done(what);
    match kind {
        Kind::Holds => {
            super::caches(player)?;
            player.story.loot.unearthed(what, at, look.locked);
            (player.story.loot.foraging, player.story.loot.nearest) = (Some((what.to_string(), Instant::now())), None);
            Ok(Some(Step::Acted(format!("{NAME}: opening it"))))
        }
        Kind::Carried => {
            jars::pick_up(player, host, what, NAME)?;
            Ok(Some(Step::Acted("picked up what was noticed".into())))
        }
        _ => {
            log_info!(LOG, "{NAME}: {host} uses {what}");
            player.bridge.use_item(host, what, "bg3bot_tinker")?;
            player.story.explore.stood_by.entry(level.to_string()).or_default().insert(what.to_string());
            Ok(Some(Step::Acted(format!("{NAME}: used it"))))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What stands in the open and can be used.
    fn standing() -> Look {
        Look { at: Some([0.0; 3]), staged: true, usable: true, ..Look::default() }
    }

    #[test]
    fn each_find_is_used_as_its_kind_asks() {
        // (As the live game answered of them, 2026-12-22.)
        let plank = Look { container: true, full: true, owned: true, ..standing() };
        assert_eq!(kind("S_LOW_DocksMiniboosters_LoosePlank_48c2156e", &plank), Kind::Holds);
        assert_eq!(kind("S_LOW_Sewers_StoneStash_000_475b82ec", &Look { full: false, ..plank.clone() }), Kind::Nothing, "emptied before");
        assert_eq!(kind("S_LOW_DevilsFee_Cellar_Bust_92e9d1a9", &Look { full: true, ..standing() }), Kind::Used, "a bust is no container");
        assert_eq!(kind("S_LOW_RustyKey", &Look { carried: true, ..standing() }), Kind::Carried);
        assert_eq!(kind("S_LOW_Hole", &Look { leads: true, ..standing() }), Kind::Way);
        assert_eq!(kind("S_LOW_GasPit_01", &standing()), Kind::Trap, "never stepped up to and used");
        assert_eq!(kind("S_LOW_Chest", &Look { armed: true, ..plank.clone() }), Kind::Trap);
        assert_eq!(kind("Helper_InvisibleObject", &standing()), Kind::Nothing);
        assert_eq!(kind("S_LOW_LoosePlank", &Look { packed: true, ..plank.clone() }), Kind::Nothing, "somebody has it");
        assert_eq!(kind("S_LOW_LoosePlank", &Look { staged: false, ..plank }), Kind::Nothing);
    }

    #[test]
    fn a_find_is_seen_to_once_and_one_looked_at_a_few_times() {
        let (mut finds, now) = (Finds::default(), Instant::now());
        assert!(finds.add("plank") && !finds.add("plank") && finds.add("bust"));
        assert_eq!(finds.due(now), ["plank", "bust"]);
        assert!(finds.put_off("bust", now), "somebody looks: later");
        assert_eq!(finds.due(now), ["plank"]);
        finds.open[0].since = Some(now);
        assert_eq!(finds.due(now + LATER.0), ["plank"], "the one walked to is walked on to");
        finds.done("plank");
        assert_eq!(finds.due(now + LATER.0), ["bust"]);
        assert!(finds.put_off("bust", now) && !finds.put_off("bust", now), "the third time it is left for good");
        assert!(finds.due(now + LATER.0).is_empty() && !finds.add("plank"));
        let mut next_run = Finds { seen_to: finds.seen_to.clone(), ..Finds::default() };
        assert!(!next_run.add("plank") && next_run.add("lever"), "the next run knows what was seen to");
        next_run.loaded();
        assert!(!next_run.add("plank") && next_run.add("lever"), "and after a load, of a save made since");
        next_run.rewind(1);
        next_run.loaded();
        assert!(next_run.add("plank"), "an older one has it there again");
    }
}
