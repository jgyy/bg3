//! The things lying about that nobody owns, as a thorough player picks them up: food for the camp, gold, potions,
//! scrolls, books, keys, gems, rings and amulets, and weapons and armour worth wearing or selling. Each is walked up to
//! and picked up (as a click on it does), those nearby in passing and all about when the party is out exploring.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::about::{a_stop, near_enough, Had};
use super::{guarded, travel, SAME_FLOOR, SAME_FLOORS};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.pickup");

/// How near the host a thing is picked up from (the game walks it the last step, as it does for a click).
const REACH: f64 = 3.0;
/// How far off a thing is picked up on the way, and when the party is out exploring (what it walks the whole level
/// for, it comes by anyway).
const REACHES: (f64, f64) = (6.0, 10.0);
/// The same for what is found nowhere else, arms, scrolls and what the story put down by hand, for a party that plays for its quests.
const RARE_REACH: f64 = 15.0;
/// The least a thing is worth to be picked up, when it is no food and nothing worn.
const WORTH: i64 = 5;
/// The least a weapon or a suit of armour is worth to be carried off (to wear or to sell).
const GEAR_WORTH: i64 = 30;
/// How long the host may walk towards one thing before it is left (a thing a few steps off that takes longer lies
/// somewhere awkward, and is not worth more).
const PATIENCE: Duration = Duration::from_secs(15);
/// How many metres off a thing is for each second more it is walked towards.
const PACE: f64 = 2.0;
/// How long a walk to a thing may get no nearer it before the thing is left.
const NO_NEARER: Duration = Duration::from_secs(6);
/// How many things are asked about in one go.
const CHUNK: usize = 600;
/// How long a step asks the level's names about before it goes on with the rest on a later step.
const SWEEP_SLICE: Duration = Duration::from_millis(120);
/// How many things lying about are weighed in one go (eight questions each).
const WEIGHED: usize = 300;

/// A sweep of a level's names for what lies about worth picking up, a slice at a step.
#[derive(Debug, Clone, Default)]
struct Sweep {
    /// the level swept
    level: String,
    /// the next name to ask about
    next: usize,
    /// the names that lie about
    lying: Vec<String>,
    /// how many of those have been weighed
    weighed: usize,
    /// the things worth picking up among them
    found: Vec<Thing>,
}
/// What names of things say they are kept whatever they are worth.
// (A night orchid is one of the achievement "To Bloom in Darkest Night": Shadowheart is given it in a camp talk.)
const KEPT: [&str; 8] = ["Key", "BOOK_", "Scroll", "SCR_", "Gold", "Rune", "TadpolePowerJar", "NightOrchid"];
/// What names of trinkets hold (crockery, tools, empty bottles), and the least one is worth, in gold, to a party that plays for its quests. (Five demijohns, flasks and a drum of five coins each,
/// on the stairs up to Isobel's fight, took twenty seconds, and the selling of them more, 2026-12-27.)
const TRINKETS: ([&str; 4], i64) = (["CONS_Drink", "LOOT_", "TOOL_", "JNK_"], 20);
/// What names of books say they tell of the world and of nothing the party needs, and what those among them say that are read for more. (Three of them on the way to the tollhouse's fight
/// took a quarter of a minute, 2026-12-26.)
const LORE: (&str, [&str; 3]) = ("BOOK_GEN_", ["Recipe", "Alchem", "Extract"]);
/// What names of things say they are no thing to carry off: furniture, ornaments, a puzzle's pieces, barrels and
/// crates.
const SCENERY: [&str; 6] = ["FUR_", "DEC_", "PUZ_", "CONT_", "Barrel", "Crate"];
/// The most a thing weighs to be carried off (what is worn or eaten may weigh more), in kilograms.
const WEIGHS: f64 = 3.0;
/// The most a piece of gear or of food weighs to be carried off, in kilograms.
const GEAR_WEIGHS: f64 = 12.0;
/// How many floors off food is walked to then, in metres of height.
const HUNGRY_FLOORS: f64 = 40.0;
/// What names of worn things say they are light to carry whatever they are worth.
const LIGHT: [&str; 3] = ["Ring", "Amulet", "Necklace"];

/// A thing lying about, where it lies, and how many camp supplies it is worth.
type Thing = (String, [f64; 3], i64);

/// What picking up remembers.
#[derive(Debug, Clone, Default)]
pub(super) struct Loose {
    /// the level's things worth picking up, and the level they lie in
    things: Option<(String, Vec<Thing>)>,
    /// the sweep of the level's names under way
    sweep: Option<Sweep>,
    /// those picked up, or left
    done: Vec<String>,
    /// the one walked to now, and since when
    going: Option<(String, Instant)>,
    /// the nearest the walk got to it, and when it got that near
    best: Option<(f64, Instant)>,
    /// the one the host was told to pick up, when, and whether that was its second telling: nothing else is ordered till it has it
    taking: Option<(String, Instant, bool)>,
}

/// How long one told to pick a thing up is given to have it, in the bot's time.
const TAKES: Duration = Duration::from_millis(2500);

/// Notes that the host was told to pick up `thing` now: see [`taking`].
fn told_to_take(player: &mut Player, thing: &str) {
    player.story.loot.loose.taking = Some((thing.to_string(), Instant::now(), false));
}

/// Whether the host is picking something up still: the order after it, given a fifth of a second later, took it back. (Seven of ninety things so ordered lay where they had been, the
/// Ever-Seeing Eye of the hag's lair among them, and the poem that opens the Arcane Tower's hidden floor, 2026-12-29.) One not had in time is ordered once more.
pub(in crate::play::story) fn taking(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let Some((thing, since, again)) = player.story.loot.loose.taking.take() else { return Ok(false) };
    if player.state.in_combat() || player.state.in_dialog() || super::jars::holder(player, &thing)?.is_some() || !player.bridge.is("IsOnStage", &thing)? {
        return Ok(false);
    }
    if since.elapsed() < TAKES {
        player.story.loot.loose.taking = Some((thing, since, again));
        return Ok(true);
    }
    if again || player.bridge.distance(host, &thing)?.is_none_or(|d| d > 2.0 * REACH) {
        log_info!(LOG, "{thing} was not to be picked up: it lies where it lay");
        return Ok(false);
    }
    log_info!(LOG, "{host} has not got {thing} yet: told to pick it up once more");
    player.bridge.call("Pickup", &[json!(host), json!(thing), json!("bg3bot_take"), json!(1)])?;
    player.story.loot.loose.taking = Some((thing, Instant::now(), true));
    Ok(true)
}

impl Loose {
    /// Whether `thing` was picked up or left for good.
    pub(super) fn done(&self, thing: &String) -> bool {
        self.done.contains(thing)
    }

    /// Leaves `thing` for good.
    pub(super) fn leave(&mut self, thing: &str) {
        self.done.push(thing.to_string());
    }

    /// Whether something is walked to.
    pub(super) fn under_way(&self) -> bool {
        self.going.is_some()
    }

    /// Has `thing` walked to and picked up next.
    pub(super) fn make_for(&mut self, thing: &str) {
        (self.going, self.best) = (Some((thing.to_string(), Instant::now())), None);
    }

    /// Forgets which things were picked up or left (see `Loot::look_again`).
    pub(super) fn forget_done(&mut self) {
        self.done.clear();
        self.going = None;
    }
}

/// What is never picked up whatever it is worth: the grove's idol, whose taking seals the grove for good.
/// (The monastery's Blood of Lathander is taken only once the Dawnmaster's Crest is set in its altar: without it a
/// lance brings the monastery and the crèche down within a few turns. Nor are its Abbots' weapons, which lie in their stands for its puzzle: the steps that want one take it.)
/// (Nor the Dark Justiciar's gauntlets in the orthon's lair: taken from under his eyes they set his whole band on the party, a second before it would have told him that he is free, and the
/// fight, won, had to be taken back for his sake, 2026-12-31. `gear::prizes` fetches them once he is gone.)
const NEVER_TAKEN: [&str; 4] = ["SilvanusIdol", "S_CRE_BloodOfLathander_e26f0c19", "S_CRE_Abbot", "S_SHA_JusticiarArmor_Gloves"];

/// Whether a thing of this name is left where it lies whatever it is worth (a Sussur bloom among them: nobody casts about it).
fn never(name: &str) -> bool {
    NEVER_TAKEN.iter().any(|w| name.contains(w)) || crate::play::pack::blooms::is_one(name)
}

/// Whether a thing of this name, worth, supply value and weight is worth picking up.
fn wanted(name: &str, worth: i64, supply: i64, worn: bool, weight: f64) -> bool {
    if never(name) {
        return false;
    }
    if name.contains(LORE.0) && !LORE.1.iter().any(|w| name.contains(w)) {
        return false;
    }
    if KEPT.iter().any(|w| name.contains(w)) {
        return true;
    }
    if SCENERY.iter().any(|w| name.contains(w)) {
        return false;
    }
    if supply > 0 {
        return weight <= GEAR_WEIGHS;
    }
    match worn {
        true => (worth >= GEAR_WORTH && weight <= GEAR_WEIGHS) || LIGHT.iter().any(|w| name.contains(w)),
        false => worth >= WORTH && weight <= WEIGHS,
    }
}

/// Whether a thing of this name and worth is a trinket not worth its pick-up: see [`TRINKETS`].
fn trinket(name: &str, worth: i64) -> bool {
    worth < TRINKETS.1 && TRINKETS.0.iter().any(|w| name.contains(w)) && !KEPT.iter().any(|w| name.contains(w))
}

/// The answer's argument `at`, when the query succeeded.
fn arg(answer: Option<&Value>, at: usize) -> Option<&Value> {
    answer.filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer(&format!("/args/{at}")))
}

/// Whether an answer naming somebody names nobody.
fn nobody(answer: Option<&Value>) -> bool {
    arg(answer, 1).and_then(Value::as_str).is_none_or(|o| o.is_empty() || o.starts_with("NULL_"))
}

/// The names among `names` that lie about unowned, asked of the game (a chunk at a time).
fn lying_among(player: &mut Player, names: &[String]) -> Result<Vec<String>, BridgeError> {
    let mut lying = Vec::new();
    let asks: Vec<Value> = names
        .iter()
        .flat_map(|n| {
            [
                json!({ "query": "IsItem", "args": [n, null] }),
                json!({ "query": "IsOnStage", "args": [n, null] }),
                json!({ "query": "GetInventoryOwner", "args": [n, null] }),
                json!({ "query": "GetCanPickUp", "args": [n, null] }),
                json!({ "query": "IsInvisible", "args": [n, null] }),
                json!({ "query": "GetCanInteract", "args": [n, null] }),
            ]
        })
        .collect();
    let answers = player.bridge.batch(&asks)?;
    let yes = |k: usize| arg(answers.get(k), 1).and_then(Value::as_i64) == Some(1);
    let barred = |k: usize| arg(answers.get(k), 1).and_then(Value::as_i64) == Some(0);
    let free = |i: usize| yes(6 * i) && yes(6 * i + 1) && nobody(answers.get(6 * i + 2)) && yes(6 * i + 3) && !yes(6 * i + 4) && !barred(6 * i + 5);
    lying.extend(names.iter().enumerate().filter(|(i, _)| free(*i)).map(|(_, n)| n.clone()));

    Ok(lying)
}

/// The least a thing is to be worth, in gold, where whatever can be carried is picked up.
const LITTLE_WORTH: i64 = 5;

/// The things among `lying` that are worth picking up, with where each lies.
fn worth(player: &mut Player, lying: &[String], everything: bool) -> Result<Vec<Thing>, BridgeError> {
    let weights = crate::play::pack::weights(player);
    let mut found = Vec::new();
    let asks: Vec<Value> = lying
        .iter()
        .flat_map(|n| {
            [
                json!({ "query": "GetOwner", "args": [n, null] }),
                json!({ "query": "ItemGetGoldValue", "args": [n, null] }),
                json!({ "query": "ItemGetSupplyValue", "args": [n, null] }),
                json!({ "query": "IsEquipable", "args": [n, null] }),
                json!({ "query": "IsContainer", "args": [n, null] }),
                json!({ "query": "IsStoryItem", "args": [n, null] }),
                json!({ "query": "GetPosition", "args": [n, null, null, null] }),
                json!({ "query": "GetStatString", "args": [n, null] }),
            ]
        })
        .collect();
    let answers = player.bridge.batch(&asks)?;
    for (i, n) in lying.iter().enumerate() {
        let at = |k: usize| answers.get(8 * i + k);
        let int = |k: usize| arg(at(k), 1).and_then(Value::as_i64).unwrap_or(0);
        let weight = arg(at(7), 1).and_then(Value::as_str).and_then(|stat| weights.field(stat, "Weight")).and_then(|w| w.parse().ok()).unwrap_or(0.0);
        // (A container is emptied where it stands, a story's thing is the story's to hand out.)
        // (Where everything is touched, whatever can be carried and sold is. Not what is worth nothing: a book of the laboratory's was walked back to over 271 m, 2026-12-24.)
        let kept = wanted(n, int(1), int(2), int(3) == 1, weight)
            || (everything && int(1) >= LITTLE_WORTH && !super::books::readable(n) && !n.contains("Lab_Book") && !never(n) && weight <= GEAR_WEIGHS && !n.to_lowercase().contains("explosive"));
        let trifle = player.story.lead.quests && int(2) == 0 && int(3) != 1 && trinket(n, int(1));
        if !nobody(at(0)) || int(4) == 1 || int(5) == 1 || !kept || trifle {
            continue;
        }
        if let Some(p) = (1..4).map(|k| arg(at(6), k).and_then(Value::as_f64)).collect::<Option<Vec<f64>>>() {
            found.push((n.clone(), [p[0], p[1], p[2]], int(2)));
        }
    }

    Ok(found)
}

/// The things of the level worth picking up, asked of the game once a level.
pub(super) fn things(player: &mut Player) -> Result<Vec<Thing>, BridgeError> {
    let (level, names) = crate::play::story::chart::objects_named(player, &[""]);
    if level.is_empty() {
        return Ok(Vec::new());
    }
    if let Some((of, known)) = &player.story.loot.loose.things {
        if *of == level {
            return Ok(known.clone());
        }
    }
    // (The names are asked about a slice at a step, the sweep kept from step to step: a whole level in one step held the
    // party still for tens of seconds. What lies about is weighed so too: in one go it took four and a half.)
    let mut sweep = player.story.loot.loose.sweep.take().filter(|sweep| sweep.level == level).unwrap_or_else(|| Sweep { level: level.clone(), ..Sweep::default() });
    let started = Instant::now();
    let everything = super::touch::everything_on(&level);
    while started.elapsed() < SWEEP_SLICE && (sweep.next < names.len() || sweep.weighed < sweep.lying.len()) {
        if sweep.next < names.len() {
            let end = (sweep.next + CHUNK).min(names.len());
            sweep.lying.extend(lying_among(player, &names[sweep.next..end])?);
            sweep.next = end;
        } else {
            let end = (sweep.weighed + WEIGHED).min(sweep.lying.len());
            sweep.found.extend(worth(player, &sweep.lying[sweep.weighed..end], everything)?);
            sweep.weighed = end;
        }
    }
    if sweep.next < names.len() || sweep.weighed < sweep.lying.len() {
        player.story.loot.loose.sweep = Some(sweep);
        return Ok(Vec::new());
    }
    let found = sweep.found;
    log_info!(LOG, "{level}: {} things lying about worth picking up", found.len());
    player.story.loot.loose.things = Some((level, found.clone()));
    Ok(found)
}

/// How far off things are picked up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reach {
    /// on the way somewhere the story wants the party
    Passing,
    /// out exploring or hunting
    Afield,
}

/// Leaves `thing` where it lies from now on, whatever it is worth: the party laid it there itself.
pub(in crate::play::story) fn leave_lying(player: &mut Player, thing: &str) {
    player.story.loot.loose.done.push(thing.to_string());
}

/// Picks up the nearest thing worth it within `reach` of the host: at hand or by the way being walked, unless the party
/// is free to go anywhere for it (`anywhere`: a hunt); the step, or None when there is none.
pub(super) fn pick(player: &mut Player, host: &str, reach: Reach, food_reach: f64, anywhere: bool) -> Result<Option<Step>, BridgeError> {
    let Some(here) = player.bridge.position(host)? else { return Ok(None) };
    let (far, floors) = match reach {
        Reach::Passing => (REACHES.0, SAME_FLOOR),
        // (No farther off at a hunt or exploring, where the party plays for its quests: see `about::worth_going`.)
        Reach::Afield if player.story.lead.quests => (REACHES.0, SAME_FLOOR),
        Reach::Afield => (REACHES.1, SAME_FLOORS),
    };
    let all = things(player)?;
    let (state, round) = (&player.story.loot.loose, &player.story.loot.round);
    let here_and_now = |n: &String| !round.contains(n) && !player.story.loot.is_put_off(n);
    let underway = state.going.as_ref().map(|(t, _)| t.clone()).filter(|t| !state.done.contains(t) && all.iter().any(|(n, _, _)| n == t));
    let by_distance = |a: &&Thing, b: &&Thing| flat_distance(a.1, here).total_cmp(&flat_distance(b.1, here));
    // (While the larder is not full, food is walked to from farther off than anything else (see `food::reach`): what brings most for its walk first.)
    // (Off to another floor, or a long way round, only where the camp is short of it: on the way up to Isobel eight mugs of beer on the floor below, each under eight metres off and fifty by the
    // stairs, were set out for one after the other, two minutes and a half, with eighteen nights in hand, 2026-12-25.)
    let short_of_food = food_reach > super::food::NEAR;
    let food_floors = if short_of_food { HUNGRY_FLOORS } else { floors };
    let food = all
        .iter()
        .filter(|(n, at, supply)| {
            *supply > 0 && !state.done.contains(n) && here_and_now(n) && (at[1] - here[1]).abs() <= food_floors && flat_distance(*at, here) <= food_reach.min(super::food::worth_walking(*supply))
        })
        .min_by(|a, b| super::food::cost(a.2, flat_distance(a.1, here)).total_cmp(&super::food::cost(b.2, flat_distance(b.1, here))));
    let on_the_way = |at: Pos| anywhere || flat_distance(at, here) <= super::AT_HAND || super::super::chart::passes_by(player, here, at, super::AT_HAND);
    let rare = |n: &str, at: Pos| player.story.lead.quests && !player.story.lead.urge && flat_distance(at, here) <= RARE_REACH && a_stop(Had::Loose, n);
    let nearest = all
        .iter()
        .filter(|(n, at, supply)| {
            (*supply == 0 || food_reach > 0.0)
                && !state.done.contains(n)
                && here_and_now(n)
                && (at[1] - here[1]).abs() <= floors
                && (flat_distance(*at, here) <= far && on_the_way(*at) || rare(n, *at))
        })
        .min_by(by_distance);
    let Some(thing) = underway.or(food.or(nearest).map(|(n, _, _)| n.clone())) else { return Ok(None) };
    let supplies = all.iter().find(|(n, ..)| short_of_food && *n == thing).map_or(0, |(_, _, supply)| *supply);
    let done = |player: &mut Player, thing: String| {
        player.story.loot.loose.done.push(thing);
        player.story.loot.loose.going = None;
    };
    // (Gone since it was looked at: taken, or used up.)
    let Some(d) = player.bridge.distance(host, &thing)?.filter(|_| player.bridge.is("IsOnStage", &thing).unwrap_or(false)) else {
        done(player, thing);
        return Ok(None);
    };
    let new = player.story.loot.loose.going.as_ref().is_none_or(|(t, _)| *t != thing);
    if new && guarded(player, host, &thing)? {
        player.story.loot.put_off(&thing);
        player.story.loot.loose.going = None;
        return Ok(None);
    }
    if new && d > REACH && (!near_enough(player, host, &thing, supplies, true)? || out_of_reach(player, host, &thing)?) {
        player.story.loot.round.insert(thing);
        return Ok(None);
    }
    // (Not through a closed door: the walk to it goes by the map, and the door is opened on the way.)
    if d <= REACH && !travel::behind_a_door(player, host, &thing)? {
        log_info!(LOG, "{host} picks up {thing}");
        player.travel.got_something();
        player.bridge.call("Pickup", &[json!(host), json!(thing), json!("bg3bot_take"), json!(1)])?;
        player.story.gear.check = true;
        told_to_take(player, &thing);
        // (One copy of a text is enough: three of the same pamphlet were picked up in the street one after another, ten seconds, 2026-12-29.)
        let copies = all.iter().filter(|(n, ..)| *n != thing && super::books::a_copy(n, &thing)).map(|(n, ..)| n.clone()).collect::<Vec<_>>();
        player.story.loot.loose.done.extend(copies);
        done(player, thing);
        return Ok(Some(Step::Acted("picked something up".into())));
    }
    let since = match &player.story.loot.loose.going {
        Some((t, since)) if *t == thing => *since,
        _ => {
            player.story.loot.loose.going = Some((thing.clone(), Instant::now()));
            player.story.loot.loose.best = None;
            Instant::now()
        }
    };
    // (No nearer for a few seconds: the way ends short of it (a gap, a ledge), and the walk is not stood at for the whole of the patience.)
    let best = match player.story.loot.loose.best {
        Some((b, at)) if d >= b - 1.0 => (b.min(d), at),
        _ => (d, Instant::now()),
    };
    player.story.loot.loose.best = Some(best);
    if best.1.elapsed() > NO_NEARER {
        log_info!(LOG, "leaving {thing} ({d:.0} m off): no nearer in {} s", NO_NEARER.as_secs());
        done(player, thing);
        return Ok(None);
    }
    if since.elapsed() > PATIENCE + Duration::from_secs_f64(d / PACE) || !travel::hop(player, host, &thing, "pick up")? {
        log_info!(LOG, "leaving {thing} ({d:.0} m off): no quick way to it");
        done(player, thing);
        return Ok(None);
    }
    Ok(Some(Step::Acted("walking to something worth picking up".into())))
}

/// How far short of a thing the map's way may end for the thing to be picked up from there, in metres (less than [`REACH`]: the way's
/// end is a spot of the map's grid, the walker stops about it).
const WAY_ENDS_WITHIN: f64 = 2.0;

/// Whether the map's way to `thing` ends too far short of it to pick it up from there. (Three bottles on the shelves behind the
/// Waning Moon's bar were walked to in a row, thirty metres each, the way ending three metres short of each, and each was left there:
/// nothing is felt out for a trifle, 2026-12-19, "character looping around".)
fn out_of_reach(player: &mut Player, host: &str, thing: &str) -> Result<bool, BridgeError> {
    let (Some(from), Some(to)) = (player.bridge.position(host)?, player.bridge.position(thing)?) else { return Ok(false) };
    Ok(super::super::chart::short_of(player, host, from, to)?.is_some_and(|short| short > WAY_ENDS_WITHIN))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn food_keys_and_what_is_worth_something_are_picked_up() {
        assert!(wanted("S_CONS_Food_Cheese", 0, 4, false, 0.5), "food for the camp");
        assert!(trinket("CONS_Drink_DemiJohn_B_000_69fbaf8e", 5) && trinket("TOOL_GEN_Music_Drum_Big_A_000_6309f675", 5) && !trinket("LOOT_GEN_Dining_Plate_Silver_Rich_I_000_5e0314d4", 30));
        assert!(!trinket("CONS_Potion_Healing_A_Greater_002_b8ebc194", 5) && !trinket("LOOT_Rune_000_1", 1) && !trinket("LOOT_GEN_Gold_000_1", 1));
        assert!(!wanted("S_DEN_SilvanusIdol_a841", 500, 0, false, 1.0), "never the grove's idol");
        assert!(!wanted("S_UND_SussurFlower_001_bc63faa4-22d4-4103-a37f-302a95ce563c", 500, 0, false, 0.1), "nor a bloom that lets nobody cast");
        assert!(!wanted("S_CRE_BloodOfLathander_e26f0c19-6185-43a7-b7f7-7155b936c59c", 900, 0, true, 2.0), "nor the monastery's mace");
        assert!(wanted("S_TUT_PodKey", 0, 0, false, 0.1) && wanted("BOOK_Diary", 1, 0, false, 0.5), "keys and books whatever their worth");
        assert!(!wanted("BOOK_GEN_World_GuideRisenRoad_000", 20, 0, false, 0.5), "the world's lore stays where it lies");
        assert!(wanted("GEN_Gem_Ruby", 40, 0, false, 0.1));
        assert!(!wanted("S_Plate", 2, 0, false, 0.5) && !wanted("FUR_Vase", 20, 0, false, 1.0), "no crockery, no furniture");
        assert!(!wanted("CONT_Barrel_Oil_A", 20, 0, false, 1.0) && !wanted("S_Anvil", 20, 0, false, 80.0), "no barrels, nothing heavy");
        assert!(!wanted("WPN_Rusty_Sword", 8, 0, true, 2.0), "no junk of a weapon");
        assert!(wanted("WPN_Longsword_1", 60, 0, true, 2.0) && wanted("ARM_Ring_A", 2, 0, true, 0.1), "good gear and rings");
    }
}
