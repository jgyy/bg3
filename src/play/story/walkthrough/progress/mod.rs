//! How far the walkthrough has come: which objectives are done, and which is pursued now.

mod asks;
pub(crate) mod legs;
pub(super) mod rounds;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use asks::{foresee, whom};

use super::undone::trip::{self, BACK_FOR_QUESTS};
use super::{act2, city, Done, Goal, Objective, MAIN_LINE};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::story::explore::areas::gate::{self, Gate};
use crate::play::story::explore::areas::journal;
use crate::play::story::explore::limits;
use crate::play::story::{chart, host, NULL_GUID};
use crate::play::Player;
use crate::{log_debug, log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.story");
pub use super::fought::{fought_for, match_the_fight, recall};

/// The level the host is in.
pub(super) fn level(player: &mut Player, host: &str) -> Result<Option<String>, BridgeError> {
    if let Some(l) = player.state.level.clone() {
        return Ok(Some(l));
    }
    player.bridge.region(host)
}

/// How long a flag found not set is taken to stay so (the story's own telling of its setting comes sooner).
const UNSET_HOLDS: Duration = Duration::from_secs(10);

/// How long the objective a fight goes on for, once the one pursued is done, is taken to hold.
pub(super) const NEXT_HOLDS: Duration = Duration::from_secs(60);

/// Whether the story flag `flag` is set, for the world or on the host (what a talk or a find tells the one who had it:
/// the squirrel's friendship is the host's). A flag found set is kept as if its setting had been heard, one found not
/// set is taken to be so for a moment: not asked about again at every step.
pub(crate) fn flag_set(player: &mut Player, host: &str, flag: &str) -> Result<bool, BridgeError> {
    if player.state.flags.contains(flag) {
        return Ok(true);
    }
    if player.state.flags.unset_within(flag, UNSET_HOLDS) {
        return Ok(false);
    }
    let set = player.bridge.flag(flag, NULL_GUID)? || player.bridge.flag(flag, host)?;
    if set {
        player.state.flags.insert(flag);
    } else {
        player.state.flags.found_unset(flag);
    }
    Ok(set)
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

/// The level the party must be at to go down into the second act.
pub(super) const ACT_TWO_LEVEL: i64 = 6;
/// How often, while it is held, the party goes back to the wild country for what it still holds.
const TRIP_EVERY: Duration = Duration::from_secs(20 * 60);
/// Given up once the first act's loose ends were taken up again at the road down, the party's level made (it is not done twice).
pub(crate) const SWEPT_ACT_ONE: &str = "took up the first act's loose ends before the way down";
/// The journey back to the wild country it sends the party on.
pub(crate) const BACK_FOR_LOOSE_ENDS: &str = "go back to the wild country to finish the first act's quests";
/// The line's step that goes back to the wild country (once, and again as the way down is held).
const BACK_TO_THE_WILD: &str = "go back to the wild country for all it still holds";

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
    // (The way down from the Mountain Pass is not taken short of the level for the twelve rounds alone: they were over in forty-five seconds, nothing
    // reachable left to do, and the party went down into the second act at level 5, 2026-12-19. The first act's quests are what the level
    // stands for, the user: "i wanted all quests completed in act 1 thats why level 6 is set". It is held for [`ACT_HOLDS`] at the most.)
    // (Told by the calendar, not the clock: what a run before gave up an hour ago is as old as what this one did.)
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // (The journey back to the wild country is due at once the first time and every [`TRIP_EVERY`] after: where it is, the side matters
    // are taken up again for it whatever their rest, else the party stood at the pass doing nothing, 2026-12-19: "characters still standing
    // there doing nothing".)
    let trip_due = player.story.hunt.short_at.get(o.name).is_none_or(|at| at.elapsed() >= TRIP_EVERY);
    let at_the_pass = o.level == "CRE_Main_A";
    let again: Vec<&'static Objective> = MAIN_LINE
        .iter()
        .filter(|m| same_act(m.level, o.level) && !m.once && short_retaken(m) && !player.story.fruitless.contains_key(m.name))
        .filter(|m| retaken(m) || (at_the_pass && trip_due) || player.story.given_up.get(m.name).is_none_or(|(_, at)| now.saturating_sub(*at) >= SIDE_REST.as_secs()))
        .collect();
    // (At the pass the rounds go on as long as the party is short: no round gives the way down, whatever [`SHORT_TRIES`] says. Nor the
    // Lower City: its level is farmed in the lands before it, the user, 2026-12-21: "farm the exp in level 9 map only for level 9 to 10".)
    // (With the sixth level made, what is short is the seventh the act may not have to give: gone over once more, no oftener.)
    let made = at_the_pass && party_at_least(player, ACT_TWO_LEVEL)?;
    let held_out = at_the_pass && !made || super::act3::INTO_THE_CITY.contains(&o.name);
    let tries = if made { 1 } else { SHORT_TRIES };
    let times = player.story.hunt.short.entry(o.name.to_string()).or_insert(0);
    if *times >= tries && near && !held_out {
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
    // (A side matter given up a minute ago is let be this time: the crèche's egg was walked in for, found unreachable, and walked out
    // of, and the next time round walked in for again, the door passed twelve times in three minutes, 2026-12-19: "characters still
    // going back and forth the door".)
    for m in again {
        player.story.given_up.remove(m.name);
    }
    player.story.explore.thorough = true;
    // (From the Mountain Pass the wild country is a journey away, which only the line's own leads to: see [`SHORT_AT_THE_PASS`].)
    if o.level == "CRE_Main_A" {
        player.story.give_up(SHORT_AT_THE_PASS);
        // (The journey back to the wild country, for what it still holds, is made again every [`TRIP_EVERY`] while the way down is held:
        // its quests' steps were given up in the lands they lie in, and the party is at the pass.)
        // (Only where a side matter there was taken up again: the party went to the wild country each time, and found each step fail as it
        // had before, 2026-12-19: "character are still wasting time roaming around".)
        if trip_due {
            player.story.given_up.remove(BACK_TO_THE_WILD);
            player.story.hunt.short_at.insert(o.name.to_string(), Instant::now());
        }
    }
    // (The enemies it fell to are taken up again on the second and third time only, as before the tries were twelve: each further time
    // would send the party at them anew, short of the level that beat them.)
    player.story.hunt.afresh((2..=3).contains(&times));
    player.story.explore.loaded();
    player.story.loot.locks.look_again();
    player.travel.chart.let_all_go(false);
    player.travel.forget_ways();
    Ok(true)
}

/// How long a side matter (not a hunt or an exploring) given up is let be when the party is short of a gate's level and all that was given up is taken up again.
const SIDE_REST: Duration = Duration::from_secs(60 * 60);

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
/// besides, but for shopping (a trader the party has nothing to buy from was walked to across the land; the required rounds of Rivington's and Wyrm's
/// Crossing's traders were walked again for nothing, the party short of the Lower City's level, 2026-12-21: "so much walking around not taking exp").
fn short_retaken(o: &Objective) -> bool {
    !matches!(o.goal, Goal::Shop(_) | Goal::Prizes)
}

/// The quests of the first act that nothing is to be had of a second time: the inn burnt, the locket a child's, the duergar elder's offer spent.
const SPENT: [&str; 5] = [
    "get the counsellor out of the burning inn",
    "get the locket back from the kid Meli",
    "take up the duergar elder's offer",
    // (The two True Souls' bodies were searched on the first trip back, a walk of a minute in all, and the searches only brought the story's talk again.)
    "search the dead True Soul before the owlbear's cave",
    "search the body of the gnolls' True Soul",
];

/// Takes up again every quest of the first act that was given up, the ones found fruitless included (all but [`SPENT`], the exploring, the hunts and the
/// shops: those the line takes at its own time); how many it was. Whatever the walks had learnt against them is let go of.
fn reopen_act_one(player: &mut Player) -> usize {
    let mut reopened = 0;
    for m in MAIN_LINE.iter().filter(|m| act_of(m.level) == 1 && !m.once && !SPENT.contains(&m.name) && !matches!(m.goal, Goal::Explore | Goal::Hunt | Goal::Shop(_) | Goal::Prizes)) {
        player.story.fruitless.remove(m.name);
        super::gone::go_again(player, m.name);
        if player.story.given_up.remove(m.name).is_some() {
            reopened += 1;
        }
    }
    player.story.loot.locks.look_again();
    player.travel.chart.let_all_go(false);
    player.travel.forget_ways();
    reopened
}

/// Takes up again what of the cursed lands and the first act's lands still gives experience and was given up (see `act2::FARM`): the hunts, the
/// enemies the party fell to with them, the exploring of the ground not seen yet, and the first act's quests nothing was found to come of and not tried
/// of late. Not the shops; how many steps it was.
pub(crate) fn reopen_for_experience(player: &mut Player) -> usize {
    let mut reopened = 0;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // (The cursed lands' own hunts with them, before the journey: they come earlier in the line, and are gone over where the party stands. Not their exploring: the
    // last handful of places a walk leads to held the journey up for minutes each time, the party walking the cursed lands with the first act's fights and quests
    // waiting, 2026-12-20: "still roaming around not even gaining any exp from act 1".)
    let here = |m: &Objective| m.level == "SCL_Main_A" && matches!(m.goal, Goal::Hunt);
    for m in MAIN_LINE.iter().filter(|m| (act_of(m.level) == 1 || here(m)) && !m.once && !SPENT.contains(&m.name) && !matches!(m.goal, Goal::Shop(_) | Goal::Prizes)) {
        // (The hunts all: enemies standing are the experience to be had. A quest only where nothing was found to come of it and it was not tried of
        // late: the first journey of the kind took up all twenty steps given up, and the party walked from the Arcane Tower's generator, which no
        // walk reaches, to a barn 900 m off for a dowry chest, 2026-12-19: "its just looping around act 1 not farming exp at all".)
        let lately = player.story.given_up.get(m.name).is_some_and(|(_, at)| now.saturating_sub(*at) < TRIED_LATELY && *at >= MENDED_AT);
        let quest = !matches!(m.goal, Goal::Hunt | Goal::Explore);
        // (A first act's quest marked fruitless is tried again on this journey: the mark was made before the walks and the steps were mended, and these are the very quests
        // left undone, the cave-in over Nere and Sovereign Spaw's refuge among them, 2026-12-20: "at least finish up act 1 quests first".)
        if quest && act_of(m.level) == 1 {
            player.story.fruitless.remove(m.name);
        }
        if quest && (lately || player.story.fruitless.contains_key(m.name)) {
            continue;
        }
        super::gone::go_again(player, m.name);
        if player.story.given_up.remove(m.name).is_some() {
            reopened += 1;
        }
    }
    // (The Mountain Pass too, on the way back: a land of the fifth level.)
    player.story.given_up.remove(act2::ON_TO_THE_PASS);
    player.story.hunt.afresh(true);
    player.story.loot.locks.look_again();
    player.travel.chart.let_all_go(false);
    player.travel.forget_ways();
    reopened
}

/// Sets the journey back to the first act's lands going again, for the quests and the goblins still standing there (the user, 2026-12-20: "go clear act 1 quests, sure have enough to
/// hit level 8"): the marks that it was made are taken off, and the line takes it up at its next look. Whether any mark was on.
pub(crate) fn rearm_the_trip(player: &mut Player) -> bool {
    let marks = [act2::CAPTIVES_TRIP, act2::CAPTIVES_REOPENED, act2::FARM_TRIP, act2::FARM_REOPENED];
    marks.into_iter().filter(|mark| player.story.given_up.remove(*mark).is_some()).count() > 0
}

/// The act a land of the game is of (the nautiloid's of none: it is gone after the first minutes).
pub(crate) fn act_of(land: &str) -> u8 {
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
pub(crate) fn holds(player: &mut Player, host: &str, level: &str, done: &Done) -> Result<bool, BridgeError> {
    Ok(match *done {
        Done::LeftLevel(l) => level != l,
        Done::InParty(c) => player.bridge.in_party(c)?,
        Done::Apart(c) => !player.bridge.in_party(c)?,
        Done::Home(c) => !holds(player, host, level, &Done::Astray(c))?,
        Done::Astray(c) => !player.bridge.in_party(c)? && player.bridge.distance(c, super::WITHERS)?.is_some_and(|d| d > super::undone::city::THE_CAMP),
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
        Done::Looked(obj, r) => {
            let near = holds(player, host, level, &Done::AllNear(obj, r))?;
            player.story.loot.finds.looked(obj, near)
        }
        Done::Destroyed(obj) => player.bridge.is("IsDestroyed", obj)?,
        Done::Dead(who) => player.bridge.is("IsDead", who)?,
        Done::Either(a, b) => holds(player, host, level, a)? || holds(player, host, level, b)?,
        Done::Both(a, b) => holds(player, host, level, a)? && holds(player, host, level, b)?,
        Done::Flag(flag) => flag_set(player, host, flag)?,
        Done::Level(n) => player.bridge.level(host)?.is_some_and(|l| l >= n),
        Done::PartyLevel(n) => party_at_least(player, player.story.lead.asked(n))?,
        Done::PrisonLevel => party_at_least(player, player.story.lead.prison_level())?,
        Done::GivenUp(name) => player.story.given_up.contains_key(name),
        Done::Unset(flag) => !flag_set(player, host, flag)?,
        // (A door the party broke down is open for good. One that sets its user down elsewhere never stands open: unlocked, it is as open as
        // it gets. The party went through the Foundry's control centre's, back by the next and through it again for a minute, 2026-12-17.)
        Done::Opened(door) => {
            player.bridge.is("IsOpened", door)?
                || player.bridge.is("IsDestroyed", door)?
                || chart::stands_aside(player, door)?
                || chart::leads_elsewhere(player, door) && !player.bridge.is("IsLocked", door)?
        }
        Done::Below(height) => player.bridge.position(host)?.is_some_and(|at| at[1] < height),
        Done::Above(height) => player.bridge.position(host)?.is_some_and(|at| at[1] > height),
        Done::Far(obj, r) => player.bridge.distance(host, obj)?.is_some_and(|d| d > r),
        Done::On(flag, obj) => player.bridge.flag(flag, whom(obj, host))?,
        // (One knocked out is at one hit point and awake again a moment after, out of a fight: the drow stood so, and was struck at for minutes.)
        Done::Status(status, who) => player.bridge.has_status(who, status)? || status == "KNOCKED_OUT" && !player.state.in_combat() && player.bridge.hitpoints(who)? == Some(1),
        Done::Step(quest, step) => player.bridge.query("QuestUpdateIsUnlocked", &[json!(host), json!(quest), json!(step), Value::Null])?.and_then(|a| a.get(3).and_then(Value::as_i64)) == Some(1),
        Done::There(item) => player.bridge.is("IsOnStage", item)?,
        Done::Gone(obj) => !player.bridge.is("IsOnStage", obj)?,
        Done::Held(item) => held(player, item)?,
        Done::Lacks(item) => !held(player, item)?,
        Done::Purse(begin, go_on) => {
            crate::play::story::loot::gold(player, host)? >= if player.story.current().is_some_and(|o| matches!(o.goal, Goal::Shop(_) | Goal::Prizes)) { go_on } else { begin }
        }
        Done::Laid(item, obj, r) => !held(player, item)? && player.bridge.is("IsOnStage", item)? && player.bridge.distance(item, obj)?.is_some_and(|d| d <= r),
        Done::Emptied(holder) => crate::play::story::loot::jars::held(player, holder)? == 0,
        Done::SetFoot(area) => player.story.explore.visits.stood.contains_key(area),
        Done::Waypoint(name) => player.story.waypoints.places.contains_key(name),
        Done::Had(achievement) => player.steam.had(achievement),
        Done::Owed(land) => journal::owed_in(player, host, level, land)?,
        Done::Liked(who, least) => super::urge::liked(player, host, who, least)?,
        Done::Facing(item, low, high) => player.bridge.yaw(item)?.is_some_and(|y| y >= low as f64 && y <= high as f64),
    })
}

/// What the names of Withers' hirelings hold, and of Minthara, who comes out of Moonrise's prison a level short of the party.
pub(crate) const GUESTS: [&str; 2] = ["_Hirelings_", "_GOB_DrowCommander_"];

/// Whether `member` walks with the party for a while only: one of [`GUESTS`], or somebody of the story's own who follows it.
pub(crate) fn guest(member: &str) -> bool {
    GUESTS.iter().any(|g| member.contains(g)) || member.starts_with("S_") && !member.contains("_Player_") && !member.contains("_GLO_Halsin_")
}

/// Whether every member of the party is at least level `n`, but for a guest. (Withers' bard had the party of the twelfth level grow to the eleventh again,
/// 2026-12-22; with Minthara, of the sixth, no step of the prison held any more, 2026-12-23; and with Toobin the hunt for level 11 began anew, 2026-12-28.)
pub(crate) fn party_at_least(player: &mut Player, n: i64) -> Result<bool, BridgeError> {
    let party = crate::play::story::party(player)?;
    let members: Vec<String> = party.into_iter().filter(|m| !guest(m) && !crate::play::story::roster::fetched_for_a_step(player, m)).collect();
    let asks: Vec<Value> = members.iter().map(|m| json!({ "query": "GetLevel", "args": [m, null] })).collect();
    if asks.is_empty() {
        return Ok(false);
    }
    Ok(player.bridge.batch(&asks)?.iter().all(|a| a.pointer("/args/1").and_then(Value::as_i64).is_some_and(|level| level >= n)))
}

/// Whether an objective is done.
pub(crate) fn done(player: &mut Player, host: &str, level: &str, o: &Objective) -> Result<bool, BridgeError> {
    Ok(super::gone::came_to(player, o) || holds(player, host, level, &o.done)? || super::gone::nobody_to_talk_to(player, o)? || super::gone::with_one_away(player, o)?)
}

/// Whether an objective could be taken up: it is not done, and what it needs holds.
pub(crate) fn open(player: &mut Player, host: &str, level: &str, o: &Objective) -> Result<bool, BridgeError> {
    // (A journey to a quest's step is no step itself: what it needs would ask for the quests again.)
    if o.needs.is_some_and(asks::for_quests) || done(player, host, level, o)? {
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
    if ![act2::TRIP, act2::QUESTS_TRIP, BACK_FOR_QUESTS].iter().any(|trip| player.story.given_up.contains_key(*trip)) {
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
    // (Not on a side branch: the mark is the run's own, and the branch's older save has its prey yet.)
    player.branches.under.is_none() && matches!(level, "WLD_Main_A" | "CRE_Main_A") && [act2::TRIP, BACK_FOR_QUESTS].iter().any(|trip| player.story.given_up.contains_key(*trip))
}

/// Whether the party is back in `level`, one of the first act's lands, for the experience they still hold (see `act2::FARM`): it goes to the
/// quests not done and the enemies still standing, and to the areas not set foot in; the ground walked already is not walked again (the user,
/// 2026-12-19: "when goign back act 1, focus only on going to places where quest is not complete or still have exp to farm").
pub(crate) fn farming(player: &Player, level: &str) -> bool {
    // (The cursed lands too, where the journey is taken up: the user, 2026-12-19: "act 2 level 6 and 7 places surely there are areas to farm for exp".)
    // (Never a Dark Urge's party: it makes no such journey, `urge::TRIPS_BACK`.)
    !player.story.lead.urge && (revisiting(player, level) || level == "SCL_Main_A") && player.story.given_up.contains_key(act2::FARM_REOPENED)
}

/// Whether the party has been over the ground of `level` already: it is back there (see [`revisiting`]), or it has come to the
/// step that closes the first act's lands once, which the cursed lands lead up to, or it is done with exploring that part of
/// the city. What it explores there is the areas it has
/// not set foot in, and no more.
pub(crate) fn gone_over(player: &Player, level: &str) -> bool {
    // (Four hundred places of a guide were left of the city the party had explored once, three hours of them, when all it looked in again
    // for was the cellars it could not get into before: 2026-12-16.)
    let explored = match level {
        "CTY_Main_A" => ["explore the Lower City", "walk what is left of the Lower City"].iter().any(|name| player.story.given_up.contains_key(*name)),
        "BGO_Main_A" => player.story.given_up.contains_key("explore Rivington"),
        // (Not where every part of the map is to be seen: its last sweep ended after one cave of a cellar, with 127 places it could walk to unseen, 2026-12-29.)
        "SCL_Main_A" => !player.questing.everywhere.0 && player.story.explore.visits.before.contains_key(gate::CLOSES[0].0),
        _ => false,
    };
    // (On the journey back for experience the ground not seen yet is walked as well: the user, 2026-12-19, "not all places explored and not all
    // enemies killed not all quest done there also fix it". What was seen is not walked again.)
    (explored || revisiting(player, level)) && !farming(player, level)
}

/// Takes up again what brings the party what a gate sends it back to `lands` for, from where it stands (`here`): for an area,
/// everything given up in its land but the hunts (the exploring, which goes into such areas alone, see [`gone_over`], and what
/// was beyond the party when it gave it up: a boat, a cave); for somebody missed, the objectives that bring them; and from the
/// cursed lands the journey back to the first act's.
fn back_for(player: &mut Player, here: &str, lands: &[&'static str]) {
    let (areas, names) = player.story.explore.visits.reopen.clone();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // (Whoever is held in Moonrise's prison is come to by the whole of the visit there.)
    let visit = act2::MOONRISE_VISIT.iter().any(|name| names.contains(name));
    let brings = |m: &Objective| names.contains(m.name) || visit && act2::MOONRISE_VISIT.contains(&m.name);
    for m in MAIN_LINE.iter().filter(|m| lands.contains(&m.level)) {
        // (Not what nothing came of, nor what was tried a few hours ago: it was taken up again for each journey, the cave-in over Nere twenty-five times
        // in an afternoon, the hatchery keeper's talk three times, 2026-12-19: "still looping".)
        let lately = player.story.given_up.get(m.name).is_some_and(|(_, at)| now.saturating_sub(*at) < TRIED_LATELY && *at >= MENDED_AT);
        if (brings(m) || areas.contains(m.level) && !m.once && m.goal != Goal::Hunt) && !lately && !player.story.fruitless.contains_key(m.name) {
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
        } else {
            player.story.give_up(act2::ON_TO_THE_PASS);
        }
    }
}

/// How long after an objective was given up a journey back does not take it up again, in seconds.
const TRIED_LATELY: u64 = 6 * 3600;
/// When the walks, the fights and the hunts were last mended (seconds of the calendar, 2026-12-20 19:40: the monastery's weapons bought, cracked walls and rubble broken
/// with force and bombs, the Blighted Village's people and the spiders under it hunted): what was given up before then was given up by the code of before, and is tried once
/// more at the next journey for experience, whatever the hours since (the user, 2026-12-20: "act 1 have uncompleted quests and areas enough to hit level 8").
pub(super) const MENDED_AT: u64 = 1_797_768_612;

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
            .filter(|(name, (_, at))| {
                saved > 0 && *at > saved && MAIN_LINE.iter().any(|o| o.name == **name && !o.once && matches!(o.goal, Goal::UseOnce(_) | Goal::Empty(_) | Goal::Shop(_) | Goal::Prizes | Goal::Explore))
            })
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
    // (Not a side matter nothing came of, unless the save is from long before that was found: it comes to nothing in that game too. A step the story
    // needs is tried again: the drider's talk, lost by one bad answer, was passed over on the way down after the load, 2026-12-23.)
    player.story.fruitless.retain(|name, first| *first <= made || MAIN_LINE.iter().any(|o| o.name == *name && o.optional));
    let fruitless = player.story.fruitless.clone();
    // (Nor the journeys to the first act's lands: each load of an older save made them due again, and the party went back and forth between the acts after
    // every load of an afternoon, 2026-12-19: "kept on spamming waypoint back and forth act 1 and 2".)
    let journeys = [act2::ACT_ONE_FIRST, act2::TRIP, BACK_FOR_QUESTS, act2::QUESTS_TRIP, act2::QUESTS_REOPENED, act2::ON_TO_THE_PASS, SWEPT_ACT_ONE];
    player.story.given_up.retain(|name, (_, at)| *at <= made || journeys.contains(name) || fruitless.get(name).is_some_and(|first| *first <= made + LONG_BEFORE));
    player.story.fruitless.retain(|_, first| *first <= made + LONG_BEFORE);
    super::gone::rewind(player, made);
    super::undone::trip::rewound(player);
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

/// The objective the party is to pursue now: [`line_now`]'s, but never one that goes down into the second act short of the sixth level,
/// the user's absolute rule, 2026-12-19: "MUST BE LEVEL 6+ before entering act 2". (The line's own gate holds it back already; this is
/// the last guard, for any objective that gets by it.)
pub fn objective_now(player: &mut Player) -> Result<Option<(&'static Objective, String)>, BridgeError> {
    let found = if let Some(step) = super::branches::now(player)? { step } else { line_now(player)? };
    if let Some((o, _)) = &found {
        // (The pool is never stepped into without Minthara saved, the user's hard rule, 2026-12-20: "if mintharal not saved do not go into the pool". The last guard of all.)
        if gate::pool_barred(player, o.name)? {
            if player.story.short.insert("the pool without Minthara") {
                log_warning!(LOG, "{}: refused, Minthara or the prison's captives are not saved or the party is short of level 8: not to the pool", o.name);
            }
            return Ok(None);
        }
        if matches!(o.goal, Goal::Use(item) if item.contains("TeleporterToSCL")) && !party_at_least(player, ACT_TWO_LEVEL)? {
            log_warning!(LOG, "{}: refused, the party is below level {ACT_TWO_LEVEL}: not down into the second act", o.name);
            return Ok(None);
        }
    }
    Ok(found)
}

/// The first objective of the current level not done (nor given up); when every one is done or given up, the one
/// given up longest ago, taken up again.
fn line_now(player: &mut Player) -> Result<Option<(&'static Objective, String)>, BridgeError> {
    let Some(host) = host(player)? else { return Ok(None) };
    let Some(level) = level(player, &host)? else { return Ok(None) };
    crate::play::story::explore::areas::note(player, &host, &level)?;
    foresee(player, &host, &level)?;
    // (The first act's steps are counted now and then while the party is back there for experience: which are open, which wait, which were given up.)
    if farming(player, &level) && player.story.hunt.short_at.get(super::act1::sweep::ACCOUNTED).is_none_or(|since| since.elapsed() >= super::act1::sweep::ACCOUNT_EVERY) {
        player.story.hunt.short_at.insert(super::act1::sweep::ACCOUNTED.to_string(), Instant::now());
        if let Err(e) = super::act1::sweep::account_for_act_one(player) {
            log_info!(LOG, "the first act's steps could not be counted: {e}");
        }
    }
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
            if player.story.given_up.contains_key(o.name) != left || done(player, &host, &level, o)? || gate::pool_barred(player, o.name)? {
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
    if let Some(step) = super::gone::pressing(player, &host, &level)? {
        return Ok(Some((step, host)));
    }
    super::questing::hunts_again(player, &host, &level)?;
    crate::play::story::waypoint::come_to(player, &host)?;
    let mut held_at: Option<&'static str> = None;
    let enough = super::urge::enough(player, &level)?;
    // (The first side matter of the line owed a journey by the map: `waypoint::owed`.)
    let mut owed_first: Option<&'static Objective> = None;
    // (The first act's quests swept before the way down: the quests only, no exploring, hunting or shopping on the way. The user, 2026-12-19: "i dont
    // mind going back act 1, but it must be focused on completing quests instead of just walking around".)
    // (Not on the journey back for experience: it is for the hunts above all, and the sweep's mark, kept for good, had them all passed over, the
    // party going back to the cursed lands with no enemy sought, 2026-12-19: "its just looping around act 1 not farming exp at all".)
    // (Nor in a campaign played for its quests, which is not sent back for them: the crèche that had turned on the party, twelve enemies of it alive, was passed over for the road down to the
    // cursed lands, 2026-12-25.)
    let sweeping = act_of(&level) == 1 && player.story.given_up.contains_key(SWEPT_ACT_ONE) && !player.story.lead.quests && !farming(player, &level);
    // (Back in the first act's lands for experience, the quests come first: the line is gone through once for the side matters not done, none of the exploring, hunting or shopping
    // before them, and only where none is left again for all of it. The explorings that stand earlier in the line held every quest behind them for the half hour a pass took, the party
    // walking the lands with the quests undone, 2026-12-20: "can just go straight to finishing act 1 quests grab the exp quick?")
    // (A Dark Urge's too: from the feast it went 280 m for one goblin of the first level, "character is wasting time walking around", the user, 2026-12-23.)
    let skims: &[bool] = if farming(player, &level) || (player.story.lead.urge || player.story.lead.quests) && level == "WLD_Main_A" { &[true, false] } else { &[false] };
    // (The side matters that can be taken up now, in the first pass: the nearest is taken first, not the first of the line, which wanders the whole map, 2026-12-20: "still roaming back and forth".)
    let homeward = super::gone::homeward(player, &host, &level)?;
    let mut candidates: Vec<(usize, &'static Objective)> = Vec::new();
    // (A campaign played for its quests goes through the main story's steps too in that pass, and leaves out the hunts and explorings alone.)
    let quests_first = player.story.lead.quests && !farming(player, &level);
    for &skim in skims {
        let (skim, first) = (skim && !quests_first, skim && quests_first);
        owed_first = None;
        held_at = None;
        for (i, o) in super::act1::nearest::ordered(player, &level).into_iter().filter(|(_, o)| !homeward.lets_be(o)) {
            if super::urge::goes_by(player, o) || enough && super::urge::left(player, o) {
                continue;
            }
            let side = o.optional || super::act1::nearest::gathers(player, o);
            match super::questing::in_the_first_pass(first, player.story.lead, o) {
                super::questing::First::Taken => {}
                super::questing::First::Later => continue,
                super::questing::First::Over => break,
            }
            if skim && !super::act1::sweep::FIRST.contains(&o.name) && (!o.optional || matches!(o.goal, Goal::Explore | Goal::Hunt | Goal::Shop(_) | Goal::Prizes | Goal::Travel(_))) {
                continue;
            }
            if sweeping && matches!(o.goal, Goal::Explore | Goal::Hunt | Goal::Shop(_) | Goal::Prizes) {
                continue;
            }
            // (Past a passage: the party came farther along, this run or, as a later one given up shows, an earlier one. Not
            // remembered across a restart, the exit of the goblins' temple marched the party out of it while its exploring of
            // it went on, and straight back in.)
            // (A land with a round of its own is not gone through in the line's order, nor explored back into: there a way out is taken wherever the party is still within.)
            let past = o.passage
                && !o.hurried
                && rounds::over(player.story.lead, &level).is_none()
                && !(super::act1::nearest::gathers(player, o) && super::gone::leads_in(&o.done))
                && o.name != act2::OUT_OF_THE_COLONY
                && (player.story.furthest.get(o.level).is_some_and(|&reached| reached > i) || given_up_beyond(player, o.level, i));
            if !past && !super::gone::comes_through(player, &level, o) && !player.story.given_up.contains_key(o.name) && !done(player, &host, &level, o)? {
                if let Some(cur) = super::gone::held_back(player, &host, &level, i, o)? {
                    return Ok(Some((cur, host)));
                }
                // (The first act's side matters, the first time over its land: gathered up to the main story's next step, and the nearest of them done first.)
                if !skim && !candidates.is_empty() && !super::act1::nearest::gathers(player, o) {
                    if o.optional && level == super::act1::nearest::LAND {
                        continue;
                    }
                    if let Some(step) = super::act1::nearest::before(player, &host, &candidates, o)? {
                        return Ok(Some((step, host)));
                    }
                    candidates.clear();
                }
                // (A side matter whose place lies in an area above the party's level waits: none is entered below its level. So does
                // one that only leads there, done by standing near something of that area: the stairs down to Moonrise's prison
                // were taken at level 7 for a prison of level 8 whose own step waited, the party sent on to the Gauntlet at once,
                // and back to the stairs from there, to and fro by the map for a quarter of an hour, 2026-12-15.)
                if side {
                    let mut places: Vec<&'static str> = crate::play::story::target(&o.goal).into_iter().collect();
                    super::gone::stood_near(&o.done, &mut places);
                    if crate::play::story::explore::areas::waits(player, &level, o.name, &places)? {
                        // (Minthara's rescue waits for the prison's level 8 until the pool's gate has held for her with all else gone over: only then is the prison lowered to 7,
                        // for her steps alone (`areas::asks`). The user, 2026-12-20: "for the moonrise prison at level 7, the only sole purpose is to save teammember".)
                        continue;
                    }
                    if o.unwatched && crate::play::story::target(&o.goal).is_some_and(|what| !player.story.loot.locks.may_pick(what)) {
                        continue;
                    }
                    // (One owed a journey by the map waits while what lies near is done, the line going on past it: the party had come to
                    // Grymforge to explore it, and was off to the goblins' camp a minute later for the owlbear's cub, 2026-12-18.)
                    if player.story.waypoints.owed.owes(o.name) {
                        if o.needs.map_or(Ok(true), |need| holds(player, &host, &level, need))? {
                            owed_first = player.story.waypoints.owed.busier(owed_first, o);
                        }
                        continue;
                    }
                }
                // (Not past a step of the main story, which may lead out of the land for good: what is owed is gone to first.)
                // (Nor past exploring that has had its while: it has no end, and what is owed is worth more than a place seen.)
                let exploring = matches!(o.goal, Goal::Explore);
                if let Some(owed) =
                    owed_first.filter(|owed| crate::play::story::waypoint::main_story(o) || (exploring && player.story.waypoints.owed.waited(owed.name, crate::play::story::waypoint::EXPLORE_YIELDS)))
                {
                    return Ok(Some((release(player, owed), host)));
                }
                // (A gate: nothing from here on is taken up before what it needs holds.)
                if let Some(need) = o.needs {
                    if !holds(player, &host, &level, need)? {
                        // (A side matter waits for what it needs alone: the rest of the line goes on. The pass shown to the Counting House's
                        // guards waited on a clerk who had fled the town, and he was taken up and given up again twice a second, 2026-12-16.)
                        if side {
                            continue;
                        }
                        if first {
                            break;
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
                if let Some(level_asked) = o.needs.and_then(asked_level).map(|level| player.story.lead.asked(level)) {
                    if !party_at_least(player, level_asked)? {
                        if first {
                            break;
                        }
                        if taken_up_again(player, o, level_asked)? {
                            return Ok(None);
                        }
                        // (No loophole: never down into the second act short of the sixth level, however many rounds were made. The user, 2026-12-19:
                        // "i dont want any loophole, MUST BE LEVEL 6+ before entering act 2". The line stops here; what was given up is taken up
                        // again below, the oldest first, as the party never stands about.)
                        if o.level == "CRE_Main_A" {
                            break;
                        }
                        if player.story.short.insert(o.name) {
                            log_warning!(LOG, "{}: the party is below level {level_asked} after all of it was taken up again: going on short", o.name);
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
                if newly {
                    super::branches::mark(player, o.name);
                }
                // (The ride and the walk down to the pool are barred as the pool is: held, and what was given up is taken up again meanwhile.)
                if !gate::is_the_pool(o.name) && gate::pool_barred(player, o.name)? {
                    held_at = Some(gate::CLOSES[0].0);
                    break;
                }
                // (Never into the pool without the Spear of Night: Shadowheart turns on a party that insists, for good.)
                if gate::is_the_pool(o.name) && !held(player, act2::NIGHT_SPEAR)? {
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
                // (Once, at the road down to the second act, with the level made: all the first act's quests given up are taken up again, the party
                // back to the wild country for them, before it goes down for good. The user, 2026-12-19: "there are quite a few quests in act 1 not
                // completed, go online research edit code focus on completing them all".)
                if matches!(o.goal, Goal::Use(item) if item.contains("TeleporterToSCL")) && !enough && !player.story.given_up.contains_key(SWEPT_ACT_ONE) {
                    player.story.give_up(SWEPT_ACT_ONE);
                    // (A campaign played for its quests has gone over the wild country's twice by then, each as it came near: what failed there both times is no journey back. Traders to be
                    // sold to, a satchel no walk leads to and a corpse without a parasite had the party in the Blighted Village again from the pass, 2026-12-25: "a lot of wasted movements".)
                    let here_alone = player.story.lead.quests;
                    if here_alone {
                        player.story.give_up(BACK_FOR_LOOSE_ENDS);
                    }
                    let again: Vec<&'static Objective> = MAIN_LINE
                        .iter()
                        .filter(|m| if here_alone { m.level == o.level } else { same_act(m.level, o.level) })
                        // (Nor the hunts and the explorings, gone over to their ends: with them, the party went out of the crèche, back into it by the map for a hunt with nobody left alive, and
                        // out again, 2026-12-25: "a lot walking back and forth fix it".)
                        .filter(|m| !here_alone || !matches!(m.goal, Goal::Hunt | Goal::Explore))
                        .filter(|m| !m.once && short_retaken(m) && !player.story.fruitless.contains_key(m.name))
                        .collect();
                    let reopened = again.into_iter().filter(|m| player.story.given_up.remove(m.name).is_some()).count();
                    log_warning!(LOG, "{}: before the way down, the first act's {reopened} steps given up are taken up again, once", o.name);
                    player.story.explore.thorough = true;
                    player.story.hunt.afresh(false);
                    player.story.explore.loaded();
                    player.story.loot.locks.look_again();
                    player.travel.chart.let_all_go(false);
                    player.travel.forget_ways();
                    if reopened > 0 {
                        return Ok(None);
                    }
                }
                // (Once, as the journey back to the wild country for the first act's quests is taken up from the cursed lands: the quests given up, and
                // those found fruitless before they were mended, are taken up again for it; with none, no journey is made.)
                // (Once, as the journey back for the experience Moonrise's prison asks for is taken up: everything of the first act's lands is gone over
                // again, the ground explored and hunted over to the last, the quests given up taken up again.)
                let for_the_captives = o.name == act2::CAPTIVES_TRIP;
                if (o.name == act2::FARM_TRIP && !player.story.given_up.contains_key(act2::FARM_REOPENED)) || (for_the_captives && !player.story.given_up.contains_key(act2::CAPTIVES_REOPENED)) {
                    [act2::FARM_REOPENED, if for_the_captives { act2::CAPTIVES_REOPENED } else { act2::FARM_REOPENED }].into_iter().for_each(|mark| player.story.give_up(mark));
                    let reopened = reopen_for_experience(player);
                    log_warning!(
                        LOG,
                        "{}: the party is short of level {}: the first act's quests not done and enemies standing are gone to for experience ({reopened} steps taken up again)",
                        o.name,
                        act2::PRISON_LEVEL
                    );
                    return Ok(None);
                }
                trip::taken_up(player, o);
                if o.name == act2::QUESTS_TRIP && !player.story.given_up.contains_key(act2::QUESTS_REOPENED) {
                    player.story.give_up(act2::QUESTS_REOPENED);
                    let whole = player.story.lead.act_one_first;
                    let reopened = if whole { super::undone::trip::whole(player) } else { reopen_act_one(player) };
                    log_warning!(LOG, "{}: the first act's {reopened} quests given up are taken up again for the journey back", o.name);
                    if reopened == 0 {
                        player.story.give_up(o.name);
                    } else if !whole {
                        // (Straight back to the inn from the wild country, not on to the pass first: the pass is owed nothing.)
                        player.story.give_up(act2::ON_TO_THE_PASS);
                    }
                    return Ok(None);
                }
                if skim || super::act1::nearest::gathers(player, o) {
                    candidates.push((i, o));
                    continue;
                }
                if let Some(step) = super::act1::nearest::by_the_way(player, &host, o)? {
                    return Ok(Some((step, host)));
                }
                limits::come_to(player, o, i);
                return Ok(Some((o, host)));
            }
        }
        if skim && !candidates.is_empty() {
            let (i, o) = super::act1::sweep::nearest_step(player, &host, &candidates)?;
            limits::come_to(player, o, i);
            return Ok(Some((o, host)));
        }
        if let Some(step) = super::act1::nearest::last(player, &host, &candidates, first)? {
            return Ok(Some((step, host)));
        }
        // (No side matter near is left, and some are owed a journey (Grymforge's: the forge, the gnomes, the masks, the cave-in): the journey is made now and
        // they are finished there, not left behind the explorings of the whole line. The user, 2026-12-20: "grymforge have quests there not completed just finish it all".)
        if (skim || first) && candidates.is_empty() {
            if let Some(owed) = owed_first {
                return Ok(Some((release(player, owed), host)));
            }
        }
    }
    // (Nothing near is left but what is owed a journey: the first of it now, and the rest from where that sets the party down.)
    if let Some(owed) = owed_first {
        return Ok(Some((release(player, owed), host)));
    }
    // (Full-grown, the party takes up again what a quest still open needs, and no other side matter: across the city for a jar in a cellar, 2026-12-31: "a lot of roaming around fix it", the user.)
    let owed = player.story.lead.grown_up().then(|| crate::play::story::explore::areas::journal::steps_left(player));
    let mut oldest: Option<(&'static Objective, Instant)> = None;
    for o in MAIN_LINE.iter().filter(|o| o.level == level) {
        let Some(&(when, _)) = player.story.given_up.get(o.name) else { continue };
        let asked_for = owed.as_ref().is_some_and(|steps| steps.contains(&o.name));
        // (With no quest and no prey left, and the party short of the second act's level, a Dark Urge explores after all.)
        if o.optional && owed.is_some() && !asked_for
            || enough && super::urge::left(player, o)
            || super::urge::goes_by(player, o) && (o.goal != Goal::Explore || party_at_least(player, ACT_TWO_LEVEL)?)
            || sweeping && matches!(o.goal, Goal::Explore | Goal::Hunt | Goal::Shop(_) | Goal::Prizes)
        {
            continue;
        }
        // (While a gate holds, each is taken up again a few times and no more; a side matter likewise, gate or none: one that came to nothing twice stood
        // the party at it half a minute each time round, 2026-12-20.)
        if (held_at.is_some() || o.optional) && player.story.explore.visits.again.get(o.name).is_some_and(|times| *times >= AGAIN_MOST) {
            continue;
        }
        // (Never what nothing came of, nor a side matter given up a few hours ago: each was walked to again, by the map where it lay far, twice every few minutes for
        // as long as a gate held, Halsin's talk with Art Cullagh, Jaheira and the ritual circle among them, 2026-12-20: "now looping at lastlight inn fix it".)
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        if player.story.fruitless.contains_key(o.name)
            || (o.optional
                && !asked_for
                && !matches!(o.goal, Goal::Hunt | Goal::Explore)
                && player.story.given_up.get(o.name).is_some_and(|(_, at)| now.saturating_sub(*at) < TRIED_LATELY && *at >= MENDED_AT))
        {
            continue;
        }
        // (Never a journey made once, to another land and back: the gate has sent the party as often as it may, and a hold that took the journey up again
        // sent it back for the same each time, to and fro all afternoon, 2026-12-19: "still looping".)
        if o.once && matches!(o.goal, Goal::Travel(_)) {
            continue;
        }
        if o.optional && o.needs.is_some() && !open(player, &host, &level, o)? {
            continue;
        }
        // (The required ones first: a side matter that failed is no better the next time round, and each costs a walk and a stand.)
        let better = oldest.is_none_or(|(held, t)| (held.optional && !o.optional) || (held.optional == o.optional && when < t));
        // (Taken up again by no gate at all: the pool is not stepped into this way without Minthara.)
        if better && !gate::pool_barred(player, o.name)? && !done(player, &host, &level, o)? {
            oldest = Some((o, when));
        }
    }
    if let Some((o, _)) = oldest {
        log_info!(LOG, "every objective here is done or given up: taking up {} again", o.name);
        player.story.given_up.remove(o.name);
        *player.story.explore.visits.again.entry(o.name).or_insert(0) += 1;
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

/// Whether an item is in the pack of one of the party.
fn held(player: &mut Player, item: &str) -> Result<bool, BridgeError> {
    // (A "~" asks for any thing of a kind among the party's packs, not for one by its name.)
    if let Some(kind) = item.strip_prefix('~') {
        return Ok(crate::play::story::gear::kind_held(player, kind)?.is_some());
    }
    let holder = player.bridge.query("GetInventoryOwner", &[serde_json::json!(item), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(serde_json::Value::as_str).map(str::to_string));
    match holder.filter(|h| !h.is_empty() && !h.starts_with("NULL_")) {
        Some(holder) => player.bridge.in_party(&holder),
        None => Ok(false),
    }
}
