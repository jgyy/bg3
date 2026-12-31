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
//! - a trap is gone up to and made safe by [`super::traps`];
//! - a hatch, a tunnel, a door that leads elsewhere is gone through, where the party has not been behind it and comes back out again.
//!
//! ("for all the perception checks when character discovers ANYTHING, just interact with it", the user, 2026-12-27. Of 229 finds 131 were traps the party walked past, eight were
//! ways left to an exploring that such a campaign does not do, and nineteen were out of reach by the time the objective could wait.)
//!
//! What belongs to somebody is only touched while nobody looks; where somebody does, it is come back to a while later, and left after a
//! few times. Nobody stands about for it.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use super::{about, jars, lock, LOG};
use crate::bridge::osi::{flat_distance, guid, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::explore::{off_limits, tinker, treasure};
use crate::play::story::walkthrough::urge::Lead;
use crate::play::story::walkthrough::Objective;
use crate::play::story::{chart, travel};
use crate::play::{Player, Step};

/// How far from the host a find is walked to, in metres: flat, and up or down.
const REACH: (f64, f64) = (60.0, 12.0);
/// How long a way leads through a passage noticed at the most, in metres, to where it sets the party down.
const THROUGH: f64 = 90.0;
/// The longest way still walked to something noticed, once it is turned to, in metres: at most, and for one of the best pieces of the land (or, where that was farther off as it was chosen, how
/// many times that).
const ROUND_BY: (f64, f64) = (70.0, 120.0);
/// See [`ROUND_BY`]. (The step that fetches a land's best goes as far as seven hundred metres for one: every one farther off than 120 was let be as "a long way round" the moment it was turned to, and
/// the four vaults of the monastery's treasury, 258 m off, stayed shut, 2026-12-30.)
/// (The way as it is walked is weighed heavier than as it was chosen: 510, 492 and 493 m for the 388, 377 and 382 to the vaults of the Counting House, all three let be, 2026-12-31.)
const AS_CHOSEN: f64 = 1.6;
/// How near where a passage sets one down the party has been to have been behind it.
const BEEN: f64 = 9.0;
/// How near a piece of equipment the map's way to it must end for the party to be led there, in metres.
const LED_TO: f64 = 7.5;
/// How long the walk to one may take before it is left.
const WALK: Duration = Duration::from_secs(60);
/// How long after the last blow at a crumbling wall it is still being broken down, and how much longer than the walk to it that may take.
const STRUCK_AT: Duration = Duration::from_secs(20);
/// How many times that the walk to one of the best pieces of equipment may take.
const FARTHER: u32 = 5;
/// How near a trapped container is gone up to for its trap to be made safe: as near as that, or as near as it gets within the other; and how long that is given.
const BY_A_TRAP: (f64, f64, Duration) = (3.5, 5.0, Duration::from_secs(25));
/// How long a find somebody looked at is left before it is come back to, and how many times.
const LATER: (Duration, u32) = (Duration::from_secs(180), 3);
/// How long a mound takes to be dug open.
const DUG_UP: Duration = Duration::from_secs(6);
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
    /// a container with a trap on it: gone up to and made safe, then emptied
    Trapped,
    /// it leads elsewhere: gone through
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
    /// where it leads, if elsewhere
    leads: Option<String>,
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
    /// for one of the best pieces of equipment, gone for from far off (see `gear::prizes`): the longest way walked to it, in metres
    prize: Option<f64>,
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
    /// the level those not yet seen to were found in
    level: String,
    /// what is looked for that nobody of the party has noticed, and since when (see [`super::touch::unnoticed`])
    pub(super) looked_for: Option<(String, Instant)>,
    /// since when the whole party has stood by something hidden, for its eyes to find it
    stood_by: BTreeMap<&'static str, Instant>,
}

/// How long the party's eyes take to find what is hidden beside it: the check is thrown some seconds after it comes near. (It left the cover over the Zhentarim's cache as soon as all stood by it,
/// saw through it four seconds later on its way to the next step, and came back for it over a quarter of a kilometre, 2026-12-30.)
const EYES_TAKE: Duration = Duration::from_millis(4500);

impl Finds {
    /// Whether the party, all of it by the hidden thing `what` or not (`near`), has stood there for as long as its eyes take.
    pub(crate) fn looked(&mut self, what: &'static str, near: bool) -> bool {
        if !near {
            self.stood_by.remove(what);
            return false;
        }
        self.stood_by.entry(what).or_insert_with(Instant::now).elapsed() >= EYES_TAKE
    }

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
        self.open.push(Find { what: what.to_string(), since: None, left: None, prize: None });
        let over = self.open.len().saturating_sub(KEPT);
        self.open.drain(..over);
        true
    }

    /// Takes in that `what` is about to be dug up: looked at once it is.
    pub(crate) fn expect(&mut self, what: &str) {
        if self.add(what) {
            if let Some(find) = self.open.last_mut() {
                find.left = Some((Instant::now() + DUG_UP, 0));
            }
        }
    }

    /// Has the party go for `what`, one of the best pieces of equipment (or what holds it), however far off it stands.
    pub(crate) fn go_for(&mut self, what: &str, way: f64) {
        self.known.insert(guid(what).to_string());
        self.open.retain(|f| f.what != what);
        self.open.push(Find { what: what.to_string(), since: None, left: None, prize: Some((way * AS_CHOSEN).max(ROUND_BY.1)) });
    }

    /// The party is in `level`: what it was on its way to in another is let go of. (A skeleton's ring left behind in the well held up the search of the monastery for
    /// fifteen seconds, and that was given up as one that stood still, 2026-12-27.)
    pub(crate) fn arrived(&mut self, level: &str) {
        if self.level != level {
            self.level = level.to_string();
            self.open.retain(|f| f.prize.is_none());
            self.open.iter_mut().for_each(|f| f.since = None);
        }
    }

    /// Whether one of the best pieces of equipment is gone for now.
    pub(crate) fn going_for(&self) -> bool {
        self.open.iter().any(|f| f.prize.is_some())
    }

    /// Whether `what` is gone for as one of the best pieces of equipment.
    fn is_prize(&self, what: &str) -> bool {
        self.round_by(what).is_some()
    }

    /// The longest way walked to `what`, gone for as one of the best pieces of equipment, in metres.
    fn round_by(&self, what: &str) -> Option<f64> {
        self.open.iter().find(|f| f.what == what).and_then(|f| f.prize)
    }

    /// Whether `what`, a thing lying about, was seen to.
    pub(crate) fn was_seen_to(&self, what: &str) -> bool {
        self.seen_to.contains_key(guid(what))
    }

    /// The container `what` was opened by the party: what was laid in it is had.
    pub(super) fn opened(&mut self, what: &str) {
        self.seen_to.insert(format!("{OPENED}{}", guid(what)), now());
    }

    /// Whether the party has opened the container `what`.
    pub(crate) fn was_opened(&self, what: &str) -> bool {
        self.seen_to.contains_key(&format!("{OPENED}{}", guid(what)))
    }

    /// `what` is done with.
    fn done(&mut self, what: &str) {
        self.open.retain(|f| f.what != what);
        self.seen_to.insert(guid(what).to_string(), now());
    }

    /// Takes down that the container `what` did not open to the party: the second time for good. (Two travelling chests of Moonrise's trader were walked to again after every start of the bot,
    /// 2026-12-29.)
    pub(super) fn keeps_shut(&mut self, what: &str) {
        log_info!(LOG, "leaving {what}: it does not open");
        if self.seen_to.insert(format!("shut once {}", guid(what)), now()).is_some() {
            self.seen_to.insert(format!("shut {}", guid(what)), now());
        }
    }

    /// Takes down that `what`, somebody's, was come to with somebody looking: the second time, or at once for a party with nothing left to grow (`grown`), it is gone for no more. (The same staff
    /// was walked to three times in an afternoon and let be each time, the last by 73 m through a crowd, 2026-12-31.)
    fn looked_after(&mut self, what: &str, grown: bool) {
        if self.seen_to.insert(format!("looked after once {}", guid(what)), now()).is_some() || grown {
            self.seen_to.insert(format!("looked after {}", guid(what)), now());
        }
    }

    /// Whether `what` is known to be somebody's who keeps an eye on it.
    pub(crate) fn is_looked_after(&self, what: &str) -> bool {
        self.seen_to.contains_key(&format!("looked after {}", guid(what)))
    }

    /// Whether the container `what` is known to stay shut.
    pub(super) fn stays_shut(&self, what: &str) -> bool {
        self.seen_to.contains_key(&format!("shut {}", guid(what)))
    }

    /// Leaves `what` for a while from `now`; false once it was left often enough, and is done with.
    fn put_off(&mut self, what: &str, now: Instant) -> bool {
        let Some(find) = self.open.iter_mut().find(|f| f.what == what) else { return false };
        // (One of the best pieces is let go of at once, and gone for again from nearer by, or once whoever stands by it is gone.)
        if find.prize.is_some() {
            self.open.retain(|f| f.what != what);
            return false;
        }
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

/// What stands before the GUIDs of the containers opened, among those of what was seen to.
const OPENED: &str = "opened:";

/// The second of the calendar it is.
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// What `name` is, as the game speaks of it.
fn kind(name: &str, look: &Look) -> Kind {
    let name = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    match look {
        // (A mound is known by what lies under it, whatever can be done with the dirt.)
        _ if look.at.is_none() || !look.staged || look.packed || has(&SCRIPTS) => Kind::Nothing,
        _ if look.armed && look.container => Kind::Trapped,
        _ if look.armed || has(&TRAPS) => Kind::Trap,
        _ if treasure::is_mound(&name) => Kind::Mound,
        // (One that is locked was opened by nobody yet, whatever the game says is in it.)
        _ if look.container && (look.full || look.locked) => Kind::Holds,
        _ if look.container => Kind::Nothing,
        _ if look.carried => Kind::Carried,
        _ if look.leads.is_some() => Kind::Way,
        _ if look.usable => Kind::Used,
        _ => Kind::Nothing,
    }
}

/// What the game says of each of `things`.
fn look(player: &Player, things: &[String]) -> Result<Vec<Look>, BridgeError> {
    /// The questions asked of each, its place last.
    const ASKED: [&str; 14] = [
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
        "IsOpened",
        "IsDestroyed",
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
            // (What is broken down already is done with: the monastery's barricade, struck to pieces on the way up, was stood at for six seconds, and its cracked wall walked back to, 2026-12-29.)
            staged: yes(i, 0) && !yes(i, 13),
            packed: named(i, 1) || named(i, 2),
            container: yes(i, 3),
            full: arg(i, 4, 1).and_then(Value::as_i64) == Some(0) || about::sealed(player, &things[i]),
            locked: yes(i, 5),
            // (Nor is what the story lets nobody touch, see [`about::barred`].)
            carried: yes(i, 6) && arg(i, 7, 1).and_then(Value::as_i64) != Some(0),
            // (A door that stands open is made use of already: the hag's hidden one, let open by its lever, was noticed next, used, and shut before the party's nose, 2026-12-28.)
            usable: yes(i, 7) && !yes(i, 8) && !yes(i, 12),
            armed: yes(i, 9),
            leads: named(i, 10).then(|| arg(i, 10, 1).and_then(Value::as_str).unwrap_or_default().to_string()),
            owned: named(i, 11),
        })
        .collect())
}

/// How far from the host a body may lie to be looted by the party of `lead`: a grown one stoops for what it walks by, and no more.
pub(super) fn body_reach(lead: Lead) -> f64 {
    if lead.grown_up() {
        super::AT_HAND
    } else {
        super::NEAR
    }
}

/// Sees to the nearest find not yet seen to, where the objective `o` can wait for it: the step, or None where there is nothing to do.
pub(crate) fn step(player: &mut Player, host: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    if let Some(level) = player.state.level.clone() {
        player.story.loot.finds.arrived(&level);
    }
    for (who, what) in std::mem::take(&mut player.state.finds) {
        if player.story.loot.finds.add(&what) {
            log_info!(LOG, "{who} has noticed {what}");
        }
    }
    let can_wait = !(o.held || o.stays || o.sleepless || o.alone);
    if !can_wait || player.travel.solo || player.story.loot.foraging() || player.story.loot.opening() {
        return Ok(None);
    }
    if player.bridge.position(host)?.is_some_and(|here| player.story.loot.traps.nearly_at(here)) {
        return Ok(None);
    }
    // (The best of the equipment that stands about here, noticed or not, as one who has read of it goes for it.)
    crate::play::story::gear::prizes::by_the_way(player, host)?;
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
        if super::traps::let_be(&what) {
            player.story.loot.finds.done(&what);
            continue;
        }
        if kind == Kind::Trap {
            // (Undone only where it lies beside the way: see [`super::traps::reach`].)
            player.story.loot.finds.done(&what);
            continue;
        }
        let Some(at) = look.at.filter(|_| kind != Kind::Nothing) else {
            log_info!(LOG, "{what}: nothing to be had of it");
            player.story.loot.finds.done(&what);
            continue;
        };
        let prize = player.story.loot.finds.is_prize(&what);
        if prize && off_limits(player, &level, at) || travel::ladder::left_behind(player, at) || look.locked && look.container && super::keys::out_of_hand(player, &what)? {
            player.story.loot.finds.put_off(&what, Instant::now());
            continue;
        }
        if (matches!(kind, Kind::Used | Kind::Way) && tinker::others_business(player, &what)) || off_limits(player, &level, at) {
            log_info!(LOG, "{what}: let be (it is the walkthrough's, or stands where the party keeps out)");
            player.story.loot.finds.done(&what);
            continue;
        }
        if let Some(why) = look.leads.as_deref().filter(|_| kind == Kind::Way).map(|to| not_through(player, host, &level, (&what, from), to)).transpose()?.flatten() {
            log_info!(LOG, "{what}: not gone through: {why}");
            player.story.loot.finds.done(&what);
            continue;
        }
        let far = flat_distance(at, from);
        // (A mound whose shovel is being fetched is not let go of for how far off the shovel lies: up the hill to it and down again to the objective the party went seven times in half a minute,
        // 2026-12-30.)
        let fetching = kind == Kind::Mound && treasure::fetching(player) && player.story.loot.finds.open.iter().any(|f| f.what == what && f.since.is_some());
        if prize || fetching || far <= REACH.0 && (at[1] - from[1]).abs() <= REACH.1 {
            near.push((far, what, look, kind, at));
        }
    }
    let Some((far, what, look, kind, at)) = near.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)) else { return Ok(None) };
    see_to(player, host, &level, (far, &what, &look, kind, at))
}

/// Why the party does not go through the passage `what` to `to`, where it does not: a hole made for the small, ground it has been on, or none it gets to and back from.
fn not_through(player: &mut Player, host: &str, level: &str, (what, from): (&str, Pos), to: &str) -> Result<Option<&'static str>, BridgeError> {
    if chart::a_hole(what) {
        return Ok(Some("it is made for the small"));
    }
    let Some(beyond) = player.bridge.position(to)? else { return Ok(Some("where it leads is not told")) };
    if player.story.explore.been_by(level, beyond, BEEN) {
        return Ok(Some("the party has been where it leads"));
    }
    if off_limits(player, level, beyond) || super::guarded(player, host, to)? {
        return Ok(Some("the party keeps out of there"));
    }
    if chart::way_there(player, host, from, beyond)?.is_none_or(|(short, long)| short > BY_IT.1 || long > THROUGH) || chart::comes_back(player, host, from, beyond)? != Some(true) {
        return Ok(Some("no way there and back"));
    }
    Ok(None)
}

/// Whether the map still leads `host` to a piece of equipment at `at`. (The way to the goblins' hoard goes three hundred metres away from it to the temple's door: it got "no nearer" for as long,
/// and was left halfway there, 2026-12-29.)
fn led_to(player: &mut Player, host: &str, at: Pos) -> Result<bool, BridgeError> {
    let Some(here) = player.bridge.position(host)? else { return Ok(false) };
    Ok(chart::walk_there(player, host, here, at)?.is_some_and(|(short, _)| short <= LED_TO))
}

/// Breaks the crumbling wall or the boards `what` at `at` down from where the host stands: the step, or None once it is down or nothing is done to it.
fn broken(player: &mut Player, host: &str, what: &str, at: Pos) -> Result<Option<Step>, BridgeError> {
    let from = player.bridge.position(host)?.unwrap_or(at);
    if !player.bridge.is("IsDestroyed", what)? && crate::play::story::strikes::blows::break_down(player, host, what, &[from], NAME)? {
        return Ok(Some(Step::Acted(format!("{NAME}: breaking it down"))));
    }
    player.story.loot.finds.done(what);
    Ok(None)
}

/// Walks to the find and does with it what its kind asks: the step, or None where it is left.
fn see_to(player: &mut Player, host: &str, level: &str, (far, what, look, kind, at): (f64, &str, &Look, Kind, Pos)) -> Result<Option<Step>, BridgeError> {
    let since = player.story.loot.finds.open.iter().find(|f| f.what == what).and_then(|f| f.since);
    let prize = player.story.loot.finds.is_prize(what);
    let Some(since) = since else {
        if super::guarded(player, host, what)? || kind != Kind::Way && !prize && !super::about::near_enough(player, host, what, 0, false)? {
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
    // (A wall already struck at is stood before, as near as the way goes: its breaking has a patience of its own. The one in Grymforge was blasted once and left that moment, twice over, 2026-12-30.)
    if player.story.shot.breaks(what, STRUCK_AT) && since.elapsed() < WALK + STRUCK_AT {
        return broken(player, host, what, at);
    }
    if since.elapsed() > WALK * if prize { FARTHER } else { 1 } || (if prize { travel::walk_up_stalled(player, host, what) && !led_to(player, host, at)? } else { travel::in_vain(player, host, what) })
    {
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
    // (Through it, all of them: the map's way to where it leads goes by it, and gathers the party first as before any passage.)
    if let Some(beyond) = look.leads.as_deref().filter(|_| kind == Kind::Way) {
        if travel::walk_up(player, host, beyond, BY_IT.0, BY_IT.1, NAME)? {
            log_info!(LOG, "{NAME}: the party is through {what}");
            player.story.loot.finds.done(what);
            return Ok(None);
        }
        return Ok(Some(Step::Acted(format!("{NAME}: going through it"))));
    }
    // (Made safe by those who see to traps, from a few steps off; it is a container like any other then.)
    // (A trap nobody of the party has spotted is none anybody undoes: to them it is a chest like another, and opened like one while all are hale, as a player would who sees nothing amiss. The
    // masons' treasure, a best helmet in it, was walked up to three times over and left each time "made safe first", 210 m for nothing, 2026-12-29.)
    let unspotted = kind == Kind::Trapped && player.story.loot.traps.bites(what) && !player.story.loot.traps.armed_list().iter().any(|(name, _)| crate::bridge::osi::same(name, what));
    if unspotted && !travel::harm::hale(player)? {
        player.story.loot.finds.put_off(what, Instant::now());
        return Ok(None);
    }
    let kind = if unspotted { Kind::Holds } else { kind };
    if kind == Kind::Trapped {
        // (Its trap was not to be undone: gone back to every ten seconds all the same, from wherever the party had come to, the beach was walked up and down for a minute and a half. "Help to
        // remove the walking back and forth", the user, 2026-12-27.)
        if player.story.loot.traps.is_let_be(what) {
            log_info!(LOG, "{what}: the trap on it stays: let be");
            player.story.loot.finds.done(what);
            return Ok(None);
        }
        // (Nor is one the story springs by itself, which no kit undoes: the masons' bait chest was gone back to twice, 22 m each time, for a trap nobody set about, 2026-12-29.)
        if !player.story.loot.traps.bites(what) {
            log_info!(LOG, "{what}: its trap is none that can be undone: let be");
            player.story.loot.finds.done(what);
            return Ok(None);
        }
        if !travel::walk_up(player, host, what, BY_A_TRAP.0, BY_A_TRAP.1, NAME)? {
            return Ok(Some(Step::Acted(format!("{NAME}: walking up to a trapped one"))));
        }
        log_info!(LOG, "{what}: a trap is on it: made safe first");
        if let Some(find) = player.story.loot.finds.open.iter_mut().find(|f| f.what == what) {
            let times = find.left.map_or(0, |(_, times)| times) + 1;
            (find.since, find.left) = (None, Some((Instant::now() + BY_A_TRAP.2 / 4, times)));
            if times > 2 {
                player.story.loot.finds.done(what);
            }
        }
        return Ok(None);
    }
    if !travel::walk_up(player, host, what, BY_IT.0, BY_IT.1.max(super::about::opened_from(what)), NAME)? {
        // (Not by a long way round, which the way becomes where the short one turns out shut: a wardrobe noticed 16 m off was gone to by 305 m, out of the cellar it stood in, 2026-12-29.)
        let left = player.bridge.position(host)?.and_then(|here| player.travel.chart.left(what, here));
        if left.is_some_and(|left| left > player.story.loot.finds.round_by(what).unwrap_or(ROUND_BY.0)) {
            log_info!(LOG, "{what}: only a long way round leads to it now ({:.0} m): left for now", left.unwrap_or_default());
            player.story.loot.finds.put_off(what, Instant::now());
            player.travel.walk = None;
            return Ok(None);
        }
        return Ok(Some(Step::Acted(format!("{NAME}: walking up to it"))));
    }
    if look.owned && lock::looked_at(player, what, host)? {
        // (By a party with nothing left to grow it is not gone for again: a murdered man's list, with his watch about it, cost two climbs back to his house, 2026-12-30.)
        let grown = player.story.lead.grown_up();
        if prize {
            player.story.loot.finds.looked_after(what, grown);
        } else if grown {
            player.story.loot.finds.done(what);
        }
        let again = player.story.loot.finds.put_off(what, Instant::now());
        log_info!(LOG, "{what} is somebody's, and somebody looks: {}", if again { "later" } else { "left" });
        return Ok(None);
    }
    // (A crumbling wall gives way to blows, not to a hand.)
    if kind == Kind::Used && chart::ladders::is_boarded(what) {
        return broken(player, host, what, at);
    }
    player.story.loot.finds.done(what);
    match kind {
        Kind::Holds => {
            about::caches(player)?;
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
            player.travel.chart.lever_pulled();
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
    fn what_is_looked_after_is_let_be_the_second_time_or_at_once_by_the_grown_up() {
        let mut finds = Finds::default();
        finds.looked_after("staff", false);
        assert!(!finds.is_looked_after("staff"));
        finds.looked_after("staff", false);
        assert!(finds.is_looked_after("staff"));
        finds.looked_after("ring", true);
        assert!(finds.is_looked_after("ring"));
    }

    #[test]
    fn a_container_that_stays_shut_is_let_be_the_second_time() {
        let (mut finds, chest) = (Finds::default(), "S_MOO_ZhentTravelChest_001_b3995121-1ccd-4d3d-83aa-ca2a30a2301c");
        finds.keeps_shut(chest);
        assert!(!finds.stays_shut(chest), "it may have been the moment");
        finds.keeps_shut(chest);
        assert!(finds.stays_shut(chest));
        finds.loaded();
        assert!(finds.stays_shut(chest), "nor after a save is loaded");
    }

    #[test]
    fn each_find_is_used_as_its_kind_asks() {
        // (As the live game answered of them, 2026-12-22.)
        let plank = Look { container: true, full: true, owned: true, ..standing() };
        assert_eq!(kind("S_LOW_DocksMiniboosters_LoosePlank_48c2156e", &plank), Kind::Holds);
        assert_eq!(kind("S_LOW_Sewers_StoneStash_000_475b82ec", &Look { full: false, ..plank.clone() }), Kind::Nothing, "emptied before");
        assert_eq!(kind("S_FOR_MasterworkChest", &Look { full: false, locked: true, ..plank.clone() }), Kind::Holds, "locked, and opened by nobody yet");
        assert_eq!(kind("S_LOW_DevilsFee_Cellar_Bust_92e9d1a9", &Look { full: true, ..standing() }), Kind::Used, "a bust is no container");
        assert_eq!(kind("S_LOW_RustyKey", &Look { carried: true, ..standing() }), Kind::Carried);
        assert_eq!(kind("S_LOW_Hole", &Look { leads: Some("S_LOW_Hole_Destination".into()), ..standing() }), Kind::Way);
        assert_eq!(kind("S_LOW_GasPit_01", &standing()), Kind::Trap, "never stepped up to and used");
        assert_eq!(kind("S_LOW_Chest", &Look { armed: true, ..plank.clone() }), Kind::Trapped);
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
