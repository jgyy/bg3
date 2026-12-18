//! How far the walkthrough has come: which objectives are done, and which is pursued now.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{act2, city, Done, Goal, Objective, MAIN_LINE};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::story::explore::areas::gate::{self, Gate};
use crate::play::story::explore::areas::journal;
use crate::play::story::{chart, host, NULL_GUID};
use crate::play::Player;
use crate::{log_debug, log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.story");

/// The level the host is in.
fn level(player: &mut Player, host: &str) -> Result<Option<String>, BridgeError> {
    if let Some(l) = player.state.level.clone() {
        return Ok(Some(l));
    }
    player.bridge.region(host)
}

/// How long a flag found not set is taken to stay so (the story's own telling of its setting comes sooner).
const UNSET_HOLDS: Duration = Duration::from_secs(10);

/// How long the objective a fight goes on for, once the one pursued is done, is taken to hold.
const NEXT_HOLDS: Duration = Duration::from_secs(60);

/// Whether the story flag `flag` is set, for the world or on the host (what a talk or a find tells the one who had it:
/// the squirrel's friendship is the host's). A flag found set is kept as if its setting had been heard, one found not
/// set is taken to be so for a moment: not asked about again at every step.
fn flag_set(player: &mut Player, host: &str, flag: &str) -> Result<bool, BridgeError> {
    if player.state.flags.contains(flag) {
        return Ok(true);
    }
    if player.state.unset.get(flag).is_some_and(|t| t.elapsed() < UNSET_HOLDS) {
        return Ok(false);
    }
    let set = player.bridge.flag(flag, NULL_GUID)? || player.bridge.flag(flag, host)?;
    if set {
        player.state.flags.insert(flag.to_string());
    } else {
        player.state.unset.insert(flag.to_string(), Instant::now());
    }
    Ok(set)
}

/// The questions [`holds`] will put to the game for `done`, as it puts them (a flag already known is not asked about).
fn asks(player: &Player, host: &str, done: &Done, out: &mut Vec<(&'static str, Vec<Value>)>) {
    let about = |query: &'static str, obj: &str| (query, vec![json!(obj), Value::Null]);
    match *done {
        Done::Either(a, b) | Done::Both(a, b) => {
            asks(player, host, a, out);
            asks(player, host, b, out);
        }
        Done::Flag(flag) | Done::Unset(flag) => {
            let known = player.state.flags.contains(flag) || player.state.unset.get(flag).is_some_and(|t| t.elapsed() < UNSET_HOLDS);
            if !known {
                out.extend([NULL_GUID, host].map(|owner| ("GetFlag", vec![json!(flag), json!(owner), Value::Null])));
            }
        }
        Done::InParty(c) | Done::Apart(c) => out.push(("IsPartyMember", vec![json!(c), json!(0), Value::Null])),
        Done::Near(obj, _) | Done::Far(obj, _) => out.push(("GetDistanceTo", vec![json!(host), json!(obj), Value::Null])),
        Done::Destroyed(obj) => out.push(about("IsDestroyed", obj)),
        Done::Dead(who) => out.push(about("IsDead", who)),
        Done::Opened(door) => out.extend([about("IsOpened", door), about("IsDestroyed", door), about("IsLocked", door)]),
        Done::There(obj) | Done::Gone(obj) => out.push(about("IsOnStage", obj)),
        Done::Level(_) | Done::PartyLevel(_) => out.push(about("GetLevel", host)),
        Done::On(flag, obj) => out.push(("GetFlag", vec![json!(flag), json!(obj), Value::Null])),
        Done::Status(status, who) => out.push(("HasActiveStatus", vec![json!(who), json!(status), Value::Null])),
        Done::Step(quest, step) => out.push(("QuestUpdateIsUnlocked", vec![json!(host), json!(quest), json!(step), Value::Null])),
        Done::Below(_) | Done::Above(_) => out.push(("GetPosition", vec![json!(host), Value::Null, Value::Null, Value::Null])),
        Done::LeftLevel(_) | Done::GivenUp(_) | Done::Held(_) | Done::Lacks(_) | Done::AllNear(..) | Done::SetFoot(_) | Done::Waypoint(_) | Done::Emptied(_) | Done::Owed(_) => {}
    }
}

/// Asks in one request what the level's objectives will be told done by: asked one by one at every step, each a tick of
/// the game, they made each step a large part of a second, the party standing meanwhile.
fn foresee(player: &Player, host: &str, level: &str) -> Result<(), BridgeError> {
    let mut all = Vec::new();
    for o in MAIN_LINE.iter().filter(|o| o.level == level && !player.story.given_up.contains_key(o.name)) {
        asks(player, host, &o.done, &mut all);
        if let Some(need) = o.needs {
            asks(player, host, need, &mut all);
        }
    }
    player.bridge.ask_ahead(&all)
}

/// The party level a gate asks for, if it asks for one.
fn asked_level(need: &Done) -> Option<i64> {
    match *need {
        Done::PartyLevel(level) => Some(level),
        Done::Either(a, b) | Done::Both(a, b) => asked_level(a).or_else(|| asked_level(b)),
        _ => None,
    }
}

/// How many times a stage's gate that finds the party short of its level has the level taken up again before the party goes on
/// short. (Twelve: the level is the user's own rule, "the level gate is correct", 2026-12-18; with three the party left the first
/// act's wild country 1,200 experience short of the fifth level, side quests not yet coded still to be done there.)
const SHORT_TRIES: u32 = 12;

/// The user's rule (2026-12-10): each stage is entered at its level. Where the party comes to it short with nothing left to hunt,
/// all it gave up, let be or kept off on that level is taken up again, where it stands: the side matters, the hunts, the areas no
/// way led into, the locks somebody looked at, the jumps that fell short, and, from the second time on, the enemies it fell to.
/// Whether it was, or false once that was done [`SHORT_TRIES`] times for this gate and the party is but one level short. (An older save was loaded for it before, one
/// further back each time. All of what it is to find again is the bot's own to take up, and a load only undid what was won
/// since: ten of them cost the run of 2026-12-10 an afternoon and not one level, and two that of 2026-12-16 two cellars it had
/// just come into, and the fight with Sarevok, fought over each time.)
fn taken_up_again(player: &mut Player, o: &Objective, level_asked: i64) -> Result<bool, BridgeError> {
    // (Not in the cursed lands once the journey back to the first act's lands was made, or given up, the map listing them
    // no more after Ketheric's fall: there is no experience there the hunts of both acts did not find.)
    if o.level == "SCL_Main_A" && player.story.given_up.contains_key(act2::TRIP) {
        return Ok(false);
    }
    // (Never two levels short or more: at level 10 the party went on into the undercity of level 12 so, 2026-12-16.)
    let near = party_at_least(player, level_asked - 1)?;
    let times = player.story.hunt.short.entry(o.name.to_string()).or_insert(0);
    if *times >= SHORT_TRIES && near {
        return Ok(false);
    }
    *times += 1;
    let times = *times;
    log_warning!(
        LOG,
        "{}: the party is below level {level_asked} and nothing is left to hunt: all that was given up in the act of {} is taken up again, its lands explored to the last (time {times}, {SHORT_TRIES} at most once one level short)",
        o.name,
        o.level
    );
    // (Its side matters with them: given up from a house the party was shut up in, the murders of the city were not looked
    // into again. Not what is done once for all. All of the act's lands, not this one's alone: short of the sixth level at the
    // Mountain Pass, the party took up the pass's hunts and explorings again twelve times in half a minute, the wild country's hag,
    // Nere and forge waiting, and would have gone down into the cursed lands short (the user, 2026-12-18: "impossible to have nothing
    // left to do ... i want all these fully explored surely can hit next level"). The quests given up with them: what was given up for
    // want of the bot's means may be had now.)
    for m in MAIN_LINE.iter().filter(|m| same_act(m.level, o.level) && !m.once && short_retaken(m) && !player.story.fruitless.contains_key(m.name)) {
        player.story.given_up.remove(m.name);
    }
    player.story.explore.thorough = true;
    // (From the Mountain Pass the wild country is a journey away, which only the line's own leads to: see [`SHORT_AT_THE_PASS`].)
    if o.level == "CRE_Main_A" {
        player.story.give_up(SHORT_AT_THE_PASS);
    }
    // (The enemies it fell to are taken up again on the second and third time only, as before the tries were twelve: each further time
    // would send the party at them anew, short of the level that beat them.)
    player.story.hunt.afresh((2..=3).contains(&times));
    player.story.explore.loaded();
    player.story.loot.locks.look_again();
    player.travel.chart.let_all_go();
    player.travel.forget_ways();
    Ok(true)
}

/// Whether a step given up is taken up again when the party is short of the level a gate asks: the required ones, and the hunts and
/// explorations that look for fights. Not a side matter that ran its course minutes ago: with all of the first act's given up again
/// the party walked 537 m to a trader it had nothing to buy from, and 419 m to a body it had searched, to and fro across the wild
/// country for a quarter of an hour (the user: "characters are just wasting time roaming around", 2026-12-18).
pub(super) fn retaken(o: &Objective) -> bool {
    !o.optional || matches!(o.goal, Goal::Hunt | Goal::Explore)
}

/// Marked (as given up) when the party comes to the road down from the Mountain Pass short of its level: the journey back to the wild
/// country, for all it holds, is to be made (`act1`'s line; the party went in and out of the crèche and round the pass's hunts, the wild
/// country's side matters taken up again and never come to, 2026-12-18: "now its just going back and forth").
pub(crate) const SHORT_AT_THE_PASS: &str = "came to the road down short of its level";

/// Whether a step given up is taken up again when the party is short of a gate's level: what [`retaken`] takes up, and the act's quests
/// besides, but for shopping (a trader the party has nothing to buy from was walked to across the land).
fn short_retaken(o: &Objective) -> bool {
    retaken(o) || !matches!(o.goal, Goal::Shop(_))
}

/// The act a land of the game is of (the nautiloid's of none: it is gone after the first minutes).
fn act_of(land: &str) -> u8 {
    match land.get(..3) {
        Some("TUT") => 0,
        Some("SCL") => 2,
        Some("BGO" | "CTY" | "IRN" | "END") => 3,
        _ => 1,
    }
}

/// Whether the lands `a` and `b` are of the same act.
fn same_act(a: &str, b: &str) -> bool {
    act_of(a) != 0 && act_of(a) == act_of(b)
}

/// Whether a done-test holds.
fn holds(player: &mut Player, host: &str, level: &str, done: &Done) -> Result<bool, BridgeError> {
    Ok(match *done {
        Done::LeftLevel(l) => level != l,
        Done::InParty(c) => player.bridge.in_party(c)?,
        Done::Apart(c) => !player.bridge.in_party(c)?,
        Done::Near(obj, r) => player.bridge.distance(host, obj)?.is_some_and(|d| d <= r),
        Done::AllNear(obj, r) => {
            let mut all = true;
            for member in std::iter::once(host.to_string()).chain(player.story.companions()) {
                // (One down goes nowhere: the others are not kept waiting on it, outside the brain's mind while its clock runs.)
                if (crate::bridge::osi::same(&member, host) || player.bridge.in_party(&member)?)
                    && player.bridge.hitpoints(&member)? != Some(0)
                    && !player.bridge.distance(&member, obj)?.is_some_and(|d| d <= r)
                {
                    all = false;
                    break;
                }
            }
            all
        }
        Done::Destroyed(obj) => player.bridge.is("IsDestroyed", obj)?,
        Done::Dead(who) => player.bridge.is("IsDead", who)?,
        Done::Either(a, b) => holds(player, host, level, a)? || holds(player, host, level, b)?,
        Done::Both(a, b) => holds(player, host, level, a)? && holds(player, host, level, b)?,
        Done::Flag(flag) => flag_set(player, host, flag)?,
        Done::Level(n) => player.bridge.level(host)?.is_some_and(|l| l >= n),
        Done::PartyLevel(n) => party_at_least(player, n)?,
        Done::GivenUp(name) => player.story.given_up.contains_key(name),
        Done::Unset(flag) => !flag_set(player, host, flag)?,
        // (A door the party broke down is open for good. One that sets its user down elsewhere never stands open: unlocked, it is as open as
        // it gets. The party went through the Foundry's control centre's, back by the next and through it again for a minute, 2026-12-17.)
        Done::Opened(door) => player.bridge.is("IsOpened", door)? || player.bridge.is("IsDestroyed", door)? || chart::leads_elsewhere(player, door) && !player.bridge.is("IsLocked", door)?,
        Done::Below(height) => player.bridge.position(host)?.is_some_and(|at| at[1] < height),
        Done::Above(height) => player.bridge.position(host)?.is_some_and(|at| at[1] > height),
        Done::Far(obj, r) => player.bridge.distance(host, obj)?.is_some_and(|d| d > r),
        Done::On(flag, obj) => player.bridge.flag(flag, obj)?,
        // (One knocked out is at one hit point and awake again a moment after, out of a fight: the drow stood so, and was struck at for minutes.)
        Done::Status(status, who) => player.bridge.has_status(who, status)? || status == "KNOCKED_OUT" && !player.state.in_combat() && player.bridge.hitpoints(who)? == Some(1),
        Done::Step(quest, step) => player.bridge.query("QuestUpdateIsUnlocked", &[json!(host), json!(quest), json!(step), Value::Null])?.and_then(|a| a.get(3).and_then(Value::as_i64)) == Some(1),
        Done::There(item) => player.bridge.is("IsOnStage", item)?,
        Done::Gone(obj) => !player.bridge.is("IsOnStage", obj)?,
        Done::Held(item) => held(player, item)?,
        Done::Lacks(item) => !held(player, item)?,
        Done::Emptied(holder) => crate::play::story::loot::jars::held(player, holder)? == 0,
        Done::SetFoot(area) => player.story.explore.visits.stood.contains_key(area),
        Done::Waypoint(name) => player.story.waypoints.places.contains_key(name),
        Done::Owed(land) => journal::owed_in(player, host, level, land)?,
    })
}

/// Whether every member of the party is at least level `n`.
fn party_at_least(player: &mut Player, n: i64) -> Result<bool, BridgeError> {
    let members = crate::play::story::party(player)?;
    let asks: Vec<Value> = members.iter().map(|m| json!({ "query": "GetLevel", "args": [m, null] })).collect();
    if asks.is_empty() {
        return Ok(false);
    }
    Ok(player.bridge.batch(&asks)?.iter().all(|a| a.pointer("/args/1").and_then(Value::as_i64).is_some_and(|level| level >= n)))
}

/// Adds to `places` what `done` is told by standing near.
fn stood_near(done: &Done, places: &mut Vec<&'static str>) {
    match done {
        Done::Near(obj, _) | Done::AllNear(obj, _) => places.push(obj),
        Done::Either(a, b) | Done::Both(a, b) => {
            stood_near(a, places);
            stood_near(b, places);
        }
        _ => {}
    }
}

/// Whether an objective is done.
pub(crate) fn done(player: &mut Player, host: &str, level: &str, o: &Objective) -> Result<bool, BridgeError> {
    holds(player, host, level, &o.done)
}

/// Whether an objective could be taken up: it is not done, and what it needs holds.
pub(crate) fn open(player: &mut Player, host: &str, level: &str, o: &Objective) -> Result<bool, BridgeError> {
    // (A journey to a quest's step is no step itself: what it needs would ask for the quests again.)
    if matches!(o.needs, Some(Done::Owed(_))) || holds(player, host, level, &o.done)? {
        return Ok(false);
    }
    match o.needs {
        Some(need) => holds(player, host, level, need),
        None => Ok(true),
    }
}

/// The objectives of the Mountain Pass that only lead out of it, down to the cursed lands.
const OUT_OF_THE_PASS: [&str; 2] = ["grow strong enough to leave the Mountain Pass", "go down to the Shadow-Cursed Lands"];

/// The objective that takes the party on, where it stands in one of the first act's lands after the journey back to them
/// (`first` is the first objective of the level not done): from the wilderness, once nothing is left there but the road
/// on, to the Mountain Pass by the map (once), then back to the cursed lands; from the pass back to them once nothing is
/// left there but the way down. What either land still holds is its own line's, taken up as far as it is not done.
fn way_back(player: &Player, level: &str, first: &Objective) -> Option<&'static Objective> {
    if !player.story.given_up.contains_key(act2::TRIP) {
        return None;
    }
    // (By the map to the inn only where the map shows the inn: the party that came down once and went straight back has not found
    // its waypoint, and goes the way it came, by the pass.)
    if player.story.waypoints.missing(act2::BACK_TO) {
        return None;
    }
    let name = match level {
        "CRE_Main_A" if OUT_OF_THE_PASS.contains(&first.name) => act2::PASS_BACK,
        "WLD_Main_A" if first.name == "take the road to the Mountain Pass" && !player.story.given_up.contains_key(act2::ON_TO_THE_PASS) => act2::ON_TO_THE_PASS,
        "WLD_Main_A" if first.name == "take the road to the Mountain Pass" => act2::WILDERNESS_BACK,
        _ => return None,
    };
    MAIN_LINE.iter().find(|o| o.name == name)
}

/// Whether the party is back in `level`, one of the first act's lands, from the cursed lands: for an area it has still to set
/// foot in, and nothing else. It goes there and back; the ground is not explored, hunted over and foraged once more.
/// (The user, 2026-12-15: "dont keep on roaming around wilderness doing nothing".)
pub(crate) fn revisiting(player: &Player, level: &str) -> bool {
    matches!(level, "WLD_Main_A" | "CRE_Main_A") && player.story.given_up.contains_key(act2::TRIP)
}

/// Whether the party has been over the ground of `level` already: it is back there (see [`revisiting`]), or it has come to the
/// step that closes the first act's lands once, which the cursed lands lead up to, or it is done with exploring that part of
/// the city. What it explores there is the areas it has
/// not set foot in, and no more.
pub(crate) fn gone_over(player: &Player, level: &str) -> bool {
    // (Four hundred places of a guide were left of the city the party had explored once, three hours of them, when all it looked in again
    // for was the cellars it could not get into before: 2026-12-16.)
    let explored = match level {
        "CTY_Main_A" => player.story.given_up.contains_key("explore the Lower City"),
        "BGO_Main_A" => player.story.given_up.contains_key("explore Rivington"),
        "SCL_Main_A" => player.story.explore.visits.before.contains_key(gate::CLOSES[0].0),
        _ => false,
    };
    explored || revisiting(player, level)
}

/// Takes up again what brings the party what a gate sends it back to `lands` for, from where it stands (`here`): for an area,
/// everything given up in its land but the hunts (the exploring, which goes into such areas alone, see [`gone_over`], and what
/// was beyond the party when it gave it up: a boat, a cave); for somebody missed, the objectives that bring them; and from the
/// cursed lands the journey back to the first act's.
fn back_for(player: &mut Player, here: &str, lands: &[&'static str]) {
    let (areas, names) = player.story.explore.visits.reopen.clone();
    // (Whoever is held in Moonrise's prison is come to by the whole of the visit there.)
    let visit = act2::MOONRISE_VISIT.iter().any(|name| names.contains(name));
    let brings = |m: &Objective| names.contains(m.name) || visit && act2::MOONRISE_VISIT.contains(&m.name);
    for m in MAIN_LINE.iter().filter(|m| lands.contains(&m.level)) {
        if brings(m) || areas.contains(m.level) && !m.once && m.goal != Goal::Hunt {
            player.story.given_up.remove(m.name);
        }
    }
    if here == "CTY_Main_A" && lands.contains(&"BGO_Main_A") {
        player.story.given_up.remove(city::BACK_OVER_THE_BRIDGE);
    }
    if here == "SCL_Main_A" && lands.iter().any(|land| matches!(*land, "WLD_Main_A" | "CRE_Main_A")) {
        player.story.given_up.remove(act2::TRIP);
        // (On to the pass only where the pass is owed an area: else straight back from the wilderness.)
        if lands.contains(&"CRE_Main_A") {
            player.story.given_up.remove(act2::ON_TO_THE_PASS);
        }
    }
}

/// How far back before an objective was first found fruitless a save must have been made for the objective to be tried again in it,
/// in seconds.
const LONG_BEFORE: u64 = 3600;

impl crate::play::story::Story {
    /// A talk froze: where the objective under way is an optional one to talk to somebody, it is given up.
    pub(crate) fn give_up_the_talk(&mut self) {
        if let Some(o) = self.current().filter(|o| o.optional && matches!(o.goal, Goal::Talk(_))) {
            self.give_up(o.name);
        }
    }

    /// A game saved at `saved` (seconds of the calendar, 0 where not known) was loaded: an objective done by being used once
    /// since then ([`Goal::UseOnce`]: done with whatever came of it), or an exploring ended since, is not done in that game, and is
    /// taken up again. (A walls'
    /// button pressed before the load was never pressed again in the replay, and the trial could not be solved from it.)
    pub fn rewind_once_used(&mut self, saved: u64) {
        let undone: Vec<&'static str> = self
            .given_up
            .iter()
            .filter(|(name, (_, at))| saved > 0 && *at > saved && MAIN_LINE.iter().any(|o| o.name == **name && !o.once && matches!(o.goal, Goal::UseOnce(_) | Goal::Shop(_) | Goal::Explore)))
            .map(|(name, _)| *name)
            .collect();
        for name in undone {
            log_info!(LOG, "{name}: used since the save loaded was made: to be used again");
            self.given_up.remove(name);
        }
    }

    /// Gives the objective `name` up as one nothing came of: the one talked to had nothing to say, the thing used did nothing, what
    /// was to be taken was not there. Such a one is not gone back to: not after a load, not when all that a land's stage gave up is
    /// taken up again, not after a day. (The user, 2026-12-18: "characters kept going back old places whereby there is no more new
    /// quests, fix it"; Timber the squirrel had been walked to three times that morning, Jergal's open tomb and Volo's guard twice each.)
    pub(crate) fn give_up_for_nothing(&mut self, name: &'static str) {
        self.give_up(name);
        let at = self.given_up.get(name).map_or(0, |(_, at)| *at);
        self.fruitless.entry(name).or_insert(at);
    }

    /// The objectives nothing came of, each with when that was first found (seconds of the calendar), to be kept across runs.
    pub fn fruitless_kept(&self) -> BTreeMap<String, u64> {
        self.fruitless.iter().map(|(name, at)| (name.to_string(), *at)).collect()
    }

    /// Takes over the objectives a run before this one found fruitless: they stay given up, however long ago that was.
    pub fn restore_fruitless(&mut self, kept: &BTreeMap<String, u64>) {
        for (name, at) in kept {
            let Some(o) = MAIN_LINE.iter().find(|o| o.name == name) else { continue };
            self.fruitless.insert(o.name, *at);
            self.given_up.entry(o.name).or_insert((Instant::now(), *at));
        }
    }
}

/// Takes back what was given up or stood in since the save to be loaded was `made` (0 where not known): it is neither in that game.
/// (The Iron Throne's rescue was to be played again from a save before it: the way down to it, given up in the game gone back from,
/// counted as done, and the party went on past it to Gortash, 2026-12-16.)
pub(crate) fn rewind_to(player: &mut Player, made: u64) {
    if made == 0 {
        return;
    }
    let before = player.story.given_up.len();
    // (Not what nothing came of, unless the save is from long before that was found: it comes to nothing in that game too.)
    let fruitless = player.story.fruitless.clone();
    player.story.given_up.retain(|name, (_, at)| *at <= made || fruitless.get(name).is_some_and(|first| *first <= made + LONG_BEFORE));
    player.story.fruitless.retain(|_, first| *first <= made + LONG_BEFORE);
    log_info!(LOG, "{} objectives given up since that save was made are taken up again", before - player.story.given_up.len());
    player.story.explore.visits.rewind(made);
}

/// How long after it was given up the objective that brings what a later one needs is taken up again before all others.
const NEEDED_AGAIN: Duration = Duration::from_secs(60);

/// How many times each given up objective is taken up again while the gate before a point of no return holds.
const AGAIN_MOST: u32 = 2;

/// Whether an objective of `level` after the one at `i` of the line was given up: the party has been that far.
fn given_up_beyond(player: &Player, level: &str, i: usize) -> bool {
    MAIN_LINE.iter().skip(i + 1).any(|o| o.level == level && player.story.given_up.contains_key(o.name))
}

/// How long an objective before the one pursued, done when that one was taken up, must be found not done before the party turns
/// back to it.
const REOPEN_HOLDS: Duration = Duration::from_secs(5);

/// The objective pursued, kept on where `o`, at `i` of the line and before it, was done when it was taken up and is found not done
/// only a moment: what tells it done may flicker. (In the Wyrmway the host's step onto the sanctum's teleporter read as being out of
/// the Wyrmway for a moment: back to its torches the party went, and through the teleporter again, and so on until it was given
/// up, Ansur with it, 2026-12-17.)
fn held_back(player: &mut Player, host: &str, level: &str, i: usize, o: &'static Objective) -> Result<Option<&'static Objective>, BridgeError> {
    let cur = player.story.current().filter(|cur| cur.name != o.name && cur.level == level && !player.story.given_up.contains_key(cur.name));
    let Some(cur) = cur.filter(|cur| MAIN_LINE.iter().position(|m| m.name == cur.name).is_some_and(|j| j > i)) else {
        player.story.reopened = None;
        return Ok(None);
    };
    let since = match player.story.reopened {
        Some((name, since)) if name == o.name => since,
        _ => {
            player.story.reopened = Some((o.name, Instant::now()));
            Instant::now()
        }
    };
    if since.elapsed() >= REOPEN_HOLDS || done(player, host, level, cur)? {
        player.story.reopened = None;
        return Ok(None);
    }
    log_debug!(LOG, "{}: found not done again a moment ago: {} goes on meanwhile", o.name, cur.name);
    Ok(Some(cur))
}

/// The first objective of the current level not done (nor given up); when every one is done or given up, the one
/// given up longest ago, taken up again.
pub fn objective_now(player: &mut Player) -> Result<Option<(&'static Objective, String)>, BridgeError> {
    let Some(host) = host(player)? else { return Ok(None) };
    let Some(level) = level(player, &host)? else { return Ok(None) };
    crate::play::story::explore::areas::note(player, &host, &level)?;
    foresee(player, &host, &level)?;
    // (The burning inn holds the party till the counsellor is out: its objectives come before all else, the ones given up taken up again, the one given up
    // longest ago first. Without, the party went to buy from the grove's traders, and the counsellor burnt, 2026-12-18.)
    if player.story.holding_inn.0 {
        let mut pick: Option<(&'static Objective, Option<Instant>)> = None;
        for o in MAIN_LINE.iter().filter(|o| o.level == level && super::act1::inn_objective(o)) {
            if done(player, &host, &level, o)? {
                continue;
            }
            let at = player.story.given_up.get(o.name).map(|(at, _)| *at);
            if pick.is_none_or(|(_, best)| matches!((at, best), (None, Some(_))) || matches!((at, best), (Some(a), Some(b)) if a < b)) {
                pick = Some((o, at));
            }
        }
        if let Some((o, at)) = pick {
            if at.is_some() {
                player.story.given_up.remove(o.name);
            }
            return Ok(Some((o, host)));
        }
    }
    // (What holds the party where it is comes before all else, given up or not: the ones not given up first, in their order.)
    for left in [false, true] {
        for o in MAIN_LINE.iter().filter(|o| o.level == level && o.held) {
            if player.story.given_up.contains_key(o.name) != left || done(player, &host, &level, o)? {
                continue;
            }
            // (Not before what it needs: the docks after the brain's end held the party on the Morphic Pool's shore, the Emperor a
            // kilometre off, 2026-12-17.)
            if match o.needs {
                Some(need) => holds(player, &host, &level, need)?,
                None => true,
            } {
                return Ok(Some((o, host)));
            }
        }
    }
    let mut held_at: Option<&'static str> = None;
    // (The first side matter of the line owed a journey by the map: `waypoint::owed`.)
    let mut owed_first: Option<&'static Objective> = None;
    for (i, o) in MAIN_LINE.iter().enumerate().filter(|(_, o)| o.level == level) {
        // (Past a passage: the party came farther along, this run or, as a later one given up shows, an earlier one. Not
        // remembered across a restart, the exit of the goblins' temple marched the party out of it while its exploring of
        // it went on, and straight back in.)
        let past = o.passage && !o.hurried && (player.story.furthest.get(o.level).is_some_and(|&reached| reached > i) || given_up_beyond(player, o.level, i));
        if !past && !player.story.given_up.contains_key(o.name) && !done(player, &host, &level, o)? {
            if let Some(cur) = held_back(player, &host, &level, i, o)? {
                return Ok(Some((cur, host)));
            }
            // (A side matter whose place lies in an area above the party's level waits: none is entered below its level. So does
            // one that only leads there, done by standing near something of that area: the stairs down to Moonrise's prison
            // were taken at level 7 for a prison of level 8 whose own step waited, the party sent on to the Gauntlet at once,
            // and back to the stairs from there, to and fro by the map for a quarter of an hour, 2026-12-15.)
            if o.optional {
                let mut places: Vec<&'static str> = crate::play::story::target(&o.goal).into_iter().collect();
                stood_near(&o.done, &mut places);
                if crate::play::story::explore::areas::waits(player, &level, o.name, &places)? {
                    continue;
                }
                if o.unwatched && crate::play::story::target(&o.goal).is_some_and(|what| !player.story.loot.locks.may_pick(what)) {
                    continue;
                }
                // (One owed a journey by the map waits while what lies near is done, the line going on past it: the party had come to
                // Grymforge to explore it, and was off to the goblins' camp a minute later for the owlbear's cub, 2026-12-18.)
                if player.story.waypoints.owed.owes(o.name) {
                    if o.needs.map_or(Ok(true), |need| holds(player, &host, &level, need))? {
                        owed_first.get_or_insert(o);
                    }
                    continue;
                }
            }
            // (Not past a step of the main story, which may lead out of the land for good: what is owed is gone to first.)
            if let Some(owed) = owed_first.filter(|_| crate::play::story::waypoint::main_story(o)) {
                return Ok(Some((release(player, owed), host)));
            }
            // (A gate: nothing from here on is taken up before what it needs holds.)
            if let Some(need) = o.needs {
                if !holds(player, &host, &level, need)? {
                    // (A side matter waits for what it needs alone: the rest of the line goes on. The pass shown to the Counting House's
                    // guards waited on a clerk who had fled the town, and he was taken up and given up again twice a second, 2026-12-16.)
                    if o.optional {
                        continue;
                    }
                    // (What brings it was given up a while ago: taken up again before anything else that was.)
                    let brings = |m: &&Objective| m.level == level && m.done == *need && player.story.given_up.get(m.name).is_some_and(|(at, _)| at.elapsed() > NEEDED_AGAIN);
                    if let Some(again) = MAIN_LINE.iter().find(brings) {
                        log_info!(LOG, "{}: not before what {} brings: taken up again", o.name, again.name);
                        player.story.given_up.remove(again.name);
                        player.story.camp_talks.retain(|name| *name != again.name);
                        return Ok(Some((again, host)));
                    }
                    log_debug!(LOG, "{}: not before what it needs holds: the line stops here", o.name);
                    break;
                }
            }
            if let Some(level_asked) = o.needs.and_then(asked_level) {
                if !party_at_least(player, level_asked)? {
                    if taken_up_again(player, o, level_asked)? {
                        return Ok(None);
                    }
                    if player.story.short.insert(o.name) {
                        log_warning!(LOG, "{}: the party is below level {level_asked} after all of it was taken up again {SHORT_TRIES} times: going on short", o.name);
                    }
                } else {
                    player.story.hunt.short.remove(o.name);
                }
            }
            // (A point of no return: not before every area behind it was set foot in.)
            let newly = player.story.current().is_none_or(|current| current.name != o.name);
            match gate::check(player, &level, o, newly)? {
                Gate::Pass => {}
                Gate::Back(lands) => {
                    back_for(player, &level, &lands);
                    return Ok(None);
                }
                Gate::Load(save) => {
                    player.load_numbered(save.0, save.1);
                    return Ok(None);
                }
                // (Held: what was given up here is taken up again meanwhile, below.)
                Gate::Hold => {
                    held_at = Some(o.name);
                    break;
                }
            }
            // (Never into the pool without the Spear of Night: Shadowheart turns on a party that insists, for good.)
            if o.name == gate::CLOSES[0].0 && !held(player, act2::NIGHT_SPEAR)? {
                if player.story.short.insert("the Spear of Night") {
                    log_warning!(LOG, "{}: held: the Spear of Night is not with the party (it is to be found again: a trader's, the camp's chest)", o.name);
                }
                break;
            }
            // (The journey back to the first act's lands is made: what is left of them is not walked again on the way
            // back, the walkthrough of the pass is not played over; the party goes back by the map.)
            if let Some(back) = way_back(player, &level, o) {
                return Ok(Some((back, host)));
            }
            let reached = player.story.furthest.entry(o.level).or_insert(i);
            *reached = (*reached).max(i);
            return Ok(Some((o, host)));
        }
    }
    // (Nothing near is left but what is owed a journey: the first of it now, and the rest from where that sets the party down.)
    if let Some(owed) = owed_first {
        return Ok(Some((release(player, owed), host)));
    }
    let mut oldest: Option<(&'static Objective, Instant)> = None;
    for o in MAIN_LINE.iter().filter(|o| o.level == level) {
        let Some(&(when, _)) = player.story.given_up.get(o.name) else { continue };
        // (While a gate holds, each is taken up again a few times and no more.)
        if held_at.is_some() && player.story.explore.visits.again.get(o.name).is_some_and(|times| *times >= AGAIN_MOST) {
            continue;
        }
        if o.optional && o.needs.is_some() && !open(player, &host, &level, o)? {
            continue;
        }
        // (The required ones first: a side matter that failed is no better the next time round, and each costs a walk and a stand.)
        let better = oldest.is_none_or(|(held, t)| (held.optional && !o.optional) || (held.optional == o.optional && when < t));
        if better && !done(player, &host, &level, o)? {
            oldest = Some((o, when));
        }
    }
    if let Some((o, _)) = oldest {
        log_info!(LOG, "every objective here is done or given up: taking up {} again", o.name);
        player.story.given_up.remove(o.name);
        if held_at.is_some() {
            *player.story.explore.visits.again.entry(o.name).or_insert(0) += 1;
        }
        return Ok(Some((o, host)));
    }
    if let Some(step) = held_at {
        gate::let_pass(player, step);
    }
    Ok(None)
}

/// Gives the side matter `o`, owed a journey by the map, leave for it (see `waypoint::owed`): `o`.
fn release(player: &mut Player, o: &'static Objective) -> &'static Objective {
    if player.story.waypoints.owed.release(o.name) {
        log_info!(LOG, "{}: what lies near is done, or the main story goes on next: the journey it is owed is made now", o.name);
    }
    o
}

/// Finds out which objective the party is at when the bot does not know yet (it was started in the middle of a
/// conversation: the answers the walkthrough wishes for are the objective's, and a bot that answered before it
/// knew its objective gave the first answer offered, once, where a roll was wished for). Nor does it once a save was loaded: what was
/// pursued before is another place's (the wizard's fight in his tower was fought for the vault under the shop, and Rolan killed in it).
pub fn recall(player: &mut Player) -> Result<(), BridgeError> {
    if player.story.current.is_none() || player.story.known_in != player.state.stories {
        player.story.known_in = player.state.stories;
        let foes = match host(player)? {
            Some(host) if player.bridge.is("IsInCombat", &host)? => crate::play::combat::against(player, &host)?,
            _ => Vec::new(),
        };
        let found = match fought_now(player, &foes)? {
            Some(o) => Some(o),
            None => objective_now(player)?.map(|(o, _)| o),
        };
        if let Some(o) = found {
            log_info!(LOG, "objective (taken up in the middle of things): {}", o.name);
            player.story.current = Some((o.name, Instant::now()));
        }
    }
    Ok(())
}

/// The objective of the level not done whose enemy is among `foes`, the enemies of the fight under way, by their names: a bot started in
/// the middle of a boss fight fought it by the rules of whatever came first in the list, none of its own.
fn fought_now(player: &mut Player, foes: &[String]) -> Result<Option<&'static Objective>, BridgeError> {
    let Some(host) = host(player)?.filter(|_| !foes.is_empty()) else { return Ok(None) };
    let Some(level) = level(player, &host)? else { return Ok(None) };
    for o in MAIN_LINE.iter().filter(|o| o.level == level && names_one(o, foes)) {
        if !done(player, &host, &level, o)? {
            return Ok(Some(o));
        }
    }
    Ok(None)
}

/// Whether one of `foes` is an enemy the objective names: whom it attacks, or who leads the fights met while pursuing it.
fn names_one(o: &Objective, foes: &[String]) -> bool {
    let attacked = match o.goal {
        Goal::Attack(foe) => Some(foe),
        _ => None,
    };
    o.focus.iter().copied().chain(attacked).any(|named| foes.iter().any(|foe| foe.contains(named)))
}

/// Takes up the objective whose own enemy is among `foes`, those of the fight under way, where the one pursued has none there (looked up
/// now and then).
pub fn match_the_fight(player: &mut Player, foes: &[String]) -> Result<(), BridgeError> {
    if player.story.matched.is_some_and(|at| at.elapsed() < NEXT_HOLDS) {
        return Ok(());
    }
    player.story.matched = Some(Instant::now());
    let spares = |o: &Objective| !(o.knock_out.is_empty() && o.won_over.is_empty());
    if player.story.current().is_none_or(|o| spares(o) || names_one(o, foes)) {
        return Ok(());
    }
    if let Some(o) = fought_now(player, foes)? {
        log_info!(LOG, "this fight is another objective's: {}", o.name);
        player.story.current = Some((o.name, Instant::now()));
    }
    Ok(())
}

/// The objective a fight is fought for: the one pursued, or, once that is done (the fight outlasts it, or is what
/// ends it: the intermezzo's sleep is done as the ambush comes, whose portal the next objective takes), the first not
/// done now. The one pursued stays as it was (the story takes the next up, and saves, once the fight is over).
pub fn fought_for(player: &mut Player) -> Result<Option<&'static Objective>, BridgeError> {
    recall(player)?;
    let Some(o) = player.story.current() else { return Ok(None) };
    let Some(host) = host(player)? else { return Ok(Some(o)) };
    let Some(level) = level(player, &host)? else { return Ok(Some(o)) };
    // (Whoever is to be knocked out is spared till the fight is over: Lorroakan fell before his elementals did, the next objective spared
    // nobody, and the blow after that killed Rolan, 2026-12-16.)
    let spares = !(o.knock_out.is_empty() && o.won_over.is_empty()) && player.state.in_combat();
    if o.level == level && (spares || !done(player, &host, &level, o)?) {
        return Ok(Some(o));
    }
    // (Finding the next out asks about every objective before it, seconds of a slow fight: once is enough.)
    if let Some((_, next, _)) = player.story.fought_next.filter(|(of, _, at)| *of == o.name && at.elapsed() < NEXT_HOLDS) {
        return Ok(next);
    }
    let next = objective_now(player)?.map(|(o, _)| o);
    player.story.fought_next = Some((o.name, next, Instant::now()));
    Ok(next)
}

/// Whether an item is in the pack of one of the party.
fn held(player: &mut Player, item: &str) -> Result<bool, BridgeError> {
    let holder = player.bridge.query("GetInventoryOwner", &[serde_json::json!(item), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(serde_json::Value::as_str).map(str::to_string));
    match holder.filter(|h| !h.is_empty() && !h.starts_with("NULL_")) {
        Some(holder) => player.bridge.in_party(&holder),
        None => Ok(false),
    }
}
