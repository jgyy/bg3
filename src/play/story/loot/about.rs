//! What stands and lies about a level to be had still, for the exploring to walk to in the order of its tour ([`crate::play::story::explore`]), not
//! after it on a second round of the land; and what is chosen of the things a quest offers for its reward.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{forage, guarded, lock, loose, Cache, CACHES, LOG, NOT_CACHES, ROUND_ABOUT};
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{story, Player, Step};

/// The window a reward is given in.
const REWARD: &str = "RewardPanel";
/// How long a choice clicked there is given to show before the next.
const CHOICE_TIME: Duration = Duration::from_secs(2);

/// What is to be had.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Had {
    /// a container to empty
    Cache,
    /// a thing lying loose
    Loose,
}

/// What a container looks like that is worth a walk off the way by itself: somebody's chest, not a sack or a basket.
const CHESTS: [&str; 8] = ["Chest", "Safe", "Coffer", "Strongbox", "Casket", "Sarcophagus", "Coffin", "Reliquary"];
/// What the names of things are like that are found nowhere else: put down by hand, or to wear and to fight with.
const RARE: [&str; 5] = ["UNI_", "MAG_", "WPN_", "ARM_", "Scroll"];

/// What the names of things say that hang on a wall to be looked at: had in passing, and no stop. (Two posters and a painting were a walk of a hundred metres and more each, 2026-12-27.)
const HUNG: [&str; 3] = ["Poster", "Painting", "Leaflet"];

/// Whether a treasure was laid in `what` that nobody has opened yet: the game tells it is empty, and rolls what is in it as its lid goes up.
///
/// (Half of the second act's best pieces lie so: the helmet of arcane acuity in the Masons' Guild, the ring of callous glow by the Gauntlet's necromancer, the dark justiciar's helmet in its
/// library. Told "empty", each was walked past in four playthroughs, and one opened after all counted as emptied before its window was up, 2026-12-27.)
pub(super) fn sealed(player: &Player, what: &str) -> bool {
    let laid = player.state.level.as_deref().and_then(|level| player.travel.chart.maps.peek(level)).is_some_and(|map| map.objects.iter().any(|o| o.treasure && same(&o.guid, guid(what))));
    laid && !player.story.loot.finds.was_opened(what)
}

/// How far above or below the host what it opens from where it stands may be, in metres, and how long it has come no nearer to what is farther up or down when it is opened from there
/// all the same (nothing to stand on lies beside it).
const ON_THIS_FLOOR: (f64, Duration) = (2.0, Duration::from_millis(1000));

/// Whether the container `cache`, `d` metres from the `host`, is opened from where the host stands. Not one on another floor: told to open it, the game walks its user there on a way of its own,
/// however long. (Up a ladder, the party was told to open a basket at its foot, and went back down, 2026-12-27.) The walk there goes by the map, where it is worth it.
pub(super) fn in_reach(player: &Player, host: &str, cache: &str, d: f64) -> Result<bool, BridgeError> {
    if d > super::OPEN_REACH || super::travel::behind_a_door(player, host, cache)? {
        return Ok(false);
    }
    let (Some(from), Some(to)) = (player.bridge.position(host)?, player.bridge.position(cache)?) else { return Ok(true) };
    let loot = &player.story.loot;
    let walked = loot.foraging.as_ref().is_some_and(|(c, _)| c == cache) && loot.nearest.is_some_and(|(_, at)| at.elapsed() > ON_THIS_FLOOR.1);
    Ok((from[1] - to[1]).abs() <= ON_THIS_FLOOR.0 || walked)
}

/// How far one who walks comes in a step of the bot, at the least, in metres; how long one who came no farther is on its way still; and how long the walk up to a container may take.
const WALKS_UP: (f64, Duration, Duration) = (0.15, Duration::from_millis(1300), Duration::from_secs(7));

/// Whether `who`, told `since` to open something, is on its way to it still: no verdict on what does not open until it stands beside it. (Of the seventy-eight containers left as "does not open"
/// on 2026-12-27, six in seven were left with the host walking up to them, three to seven metres in that time.)
pub(super) fn walks_up(player: &mut Player, who: &str, since: Duration) -> Result<bool, BridgeError> {
    let Some(at) = player.bridge.position(who)? else { return Ok(false) };
    if player.story.loot.walking_up.is_none_or(|(was, _)| flat_distance(was, at) > WALKS_UP.0) {
        player.story.loot.walking_up = Some((at, Instant::now()));
    }
    Ok(since < WALKS_UP.2 && player.story.loot.walking_up.is_some_and(|(_, last)| last.elapsed() < WALKS_UP.1.min(since)))
}

/// How long what a Take All takes is given to leave the container, and how many times one that holds something still is opened anew.
const TAKEN_OUT: (Duration, u32) = (Duration::from_millis(800), 2);

/// Whether the container `what`, whose window's Take All was pressed, is not done with: something is in it still, so what was taken is waited for a moment, and then it is
/// opened anew (it is left with what is in it after [`TAKEN_OUT`] times). (The press alone counted as "emptied": the djinni's chest was left by the portal with the trident Nyrulna
/// in it, after thirteen tries at its lock, 2026-12-27.)
pub(super) fn full_still(player: &mut Player, what: &str) -> Result<bool, BridgeError> {
    if player.bridge.is("IsInventoryEmpty", what)? {
        return Ok(false);
    }
    let loot = &mut player.story.loot;
    if loot.took.is_some_and(|t| t.elapsed() < TAKEN_OUT.0) {
        return Ok(true);
    }
    if !same(&loot.reopened.0, what) {
        loot.reopened = (what.to_string(), 0);
    }
    loot.reopened.1 += 1;
    let again = loot.reopened.1 <= TAKEN_OUT.1;
    log_info!(LOG, "{what} holds something still after its Take All: {}", if again { "opened anew" } else { "left so" });
    if again {
        (loot.opened, loot.took) = (None, None);
    }
    Ok(again)
}

/// Which of `names`, containers of the level, are [`sealed`]: the chests and what the story put down by hand (a village's sacks and crates by the hundred are worth no stop each).
fn unopened(player: &Player, names: &[String]) -> BTreeSet<String> {
    let Some(map) = player.state.level.as_deref().and_then(|level| player.travel.chart.maps.peek(level)) else { return BTreeSet::new() };
    let laid: BTreeSet<&str> = map.objects.iter().filter(|o| o.treasure).map(|o| o.guid.as_str()).collect();
    let stop = |n: &str| a_stop(Had::Cache, n) || n.starts_with("S_");
    names.iter().filter(|n| stop(n) && laid.contains(guid(n)) && !player.story.loot.finds.was_opened(n)).cloned().collect()
}

/// The level from which a party played for its quests passes the land's barrels, sacks and crates by.
const PAST_BARRELS: i64 = 9;
/// What such containers have in their names.
const POOR: [&str; 5] = ["Barrel", "Burlap_Sack", "Crate_", "Basket", "Bucket"];

/// Whether the container `name` is one of the land's own barrels, sacks and crates. (Sixty-seven of them in an hour and a half of the Lower City gave twenty-six gold between them, two seconds
/// each, five on the way to one fight: "so close gogo fast farm it", the user, 2026-12-27.)
fn poor(name: &str) -> bool {
    name.starts_with("CONT_") && POOR.iter().any(|w| name.contains(w))
}

/// The level's containers worth a walk, asked of the game once a level: nobody's, with something in them (those that
/// stand locked are noted in `Loot::locked`).
pub(super) fn caches(player: &mut Player) -> Result<Vec<Cache>, BridgeError> {
    let (level, mut names) = story::chart::objects_named(player, &CACHES);
    let grown = player.story.lead.quests && player.story.lead.level >= PAST_BARRELS;
    names.retain(|n| !NOT_CACHES.iter().any(|w| n.contains(w)) && !(grown && poor(n)));
    if let Some((of, known)) = &player.story.loot.caches {
        if *of == level {
            return Ok(known.clone());
        }
    }
    let mut found = Vec::new();
    let mut locked = Vec::new();
    let mut asks = Vec::new();
    for n in &names {
        asks.push(json!({ "query": "IsInventoryEmpty", "args": [n, null] }));
        asks.push(json!({ "query": "GetOwner", "args": [n, null] }));
        asks.push(json!({ "query": "IsLocked", "args": [n, null] }));
        asks.push(json!({ "query": "GetPosition", "args": [n, null, null, null] }));
        asks.push(json!({ "query": "IsContainer", "args": [n, null] }));
    }
    let answers = player.bridge.batch(&asks)?;
    let unopened = unopened(player, &names);
    for (i, n) in names.iter().enumerate() {
        let arg = |k: usize, at: usize| answers.get(5 * i + k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer(&format!("/args/{at}")));
        let full = arg(0, 1).and_then(Value::as_i64) == Some(0) || unopened.contains(n);
        let free = arg(1, 1).and_then(Value::as_str).is_none_or(|o| o.is_empty() || o.starts_with("NULL_"));
        let shut = arg(2, 1).and_then(Value::as_i64) == Some(1);
        let at = (1..4).map(|k| arg(3, k).and_then(Value::as_f64)).collect::<Option<Vec<f64>>>();
        // (A crate that is scenery holds things and opens for nobody: the ship's two on its platforms were walked
        // to again at every start, down a ladder and back up.)
        let opens = arg(4, 1).and_then(Value::as_i64) == Some(1);
        if let (true, true, Some(at)) = (full && opens, free, at) {
            found.push((n.clone(), [at[0], at[1], at[2]]));
            // (A locked one is picked, where nobody could see it done: see `lock`.)
            if shut {
                locked.push(n.clone());
            }
        }
    }

    if !level.is_empty() {
        log_info!(LOG, "{level}: {} containers worth a walk (nobody's, not empty; {} of them locked, {} with a treasure not opened yet)", found.len(), locked.len(), unopened.len());
        player.story.loot.caches = Some((level, found.clone()));
        player.story.loot.locked = locked;
    }
    Ok(found)
}

/// How far off the container `name` is walked to by a party free to go up to `reach` metres: a sack or a basket only as far as in passing, where the party plays for its quests. (On the way from
/// one shadow to the next the hunt went 27 m for a pile of sacks and 21 m for one that would not open, a dozen of them in a minute, 2026-12-25; the user, that day: "picking items is good but
/// still a lot of roaming around".)
pub(super) fn worth_going(quests: bool, name: &str, reach: f64) -> f64 {
    if !quests || reach == f64::MAX || CHESTS.iter().any(|c| name.contains(c)) {
        reach
    } else {
        reach.min(super::IN_PASSING)
    }
}

/// Of a body only a jump leads to: how many hit points its owner had at the least, or how much gold is on it, for the party to jump there. (The whole of it jumps after the host, one after
/// another: over a ledge of the goblins' gate that took 25 seconds, for one guard's piece of gold, 2026-12-26. That guard had 10 hit points, on Explorer.)
const WORTH_A_JUMP: (i64, i64) = (25, 25);
/// The same for a party that wants for nothing ([`well_off`]): a captain's body, not a watchdog's. (Half a minute went by for one of the docks' worgs, which had nothing on it, 2026-12-28.)
const WORTH_ITS_JUMP: (i64, i64) = (100, 100);

/// Whether the body is walked to, or worth the party's jumping to it (see [`WORTH_A_JUMP`]). One no way is known to is left to the walk to find out.
pub(super) fn worth_the_way(player: &mut Player, host: &str, body: &str) -> Result<bool, BridgeError> {
    let (Some(from), Some(to)) = (player.bridge.position(host)?, player.bridge.position(body)?) else { return Ok(true) };
    if story::chart::on_foot(player, host, from, to)? || story::chart::walk_length(player, host, from, to)?.is_none() {
        return Ok(true);
    }
    let least = if well_off(player, host)? { WORTH_ITS_JUMP } else { WORTH_A_JUMP };
    if player.bridge.max_hitpoints(body)?.is_some_and(|most| most >= least.0) {
        return Ok(true);
    }
    let gold = player.bridge.query("GetGold", &[json!(body), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(0);
    Ok(gold >= least.1)
}

/// Whether `name` is a stop of its own on the round of a land for a party that plays for its quests: a chest, or a thing put down by hand. The rest is had as the round comes by it: nine
/// hundred sacks, bottles and plates of the shadow-cursed lands would be a stop each.
fn a_stop(kind: Had, name: &str) -> bool {
    match kind {
        Had::Cache => CHESTS.iter().any(|c| name.contains(c)),
        Had::Loose => (name.starts_with("S_") || RARE.iter().any(|r| name.contains(r))) && !HUNG.iter().any(|h| name.contains(h)),
    }
}

/// From which level on, and with how much gold in the purse, a party that plays for its quests makes no stop of its own for what is worth some gold alone.
const WANTS_FOR_NOTHING: (i64, i64) = (12, 5000);

/// Whether the party plays for its quests, at the top level, with a full purse (see [`WANTS_FOR_NOTHING`]).
fn well_off(player: &Player, host: &str) -> Result<bool, BridgeError> {
    Ok(player.story.lead.quests && player.story.lead.level >= WANTS_FOR_NOTHING.0 && super::gold(player, host)? >= WANTS_FOR_NOTHING.1)
}

/// Whether the stop `name` is worth some gold alone: one of the land's own chests, or plain arms. What is worth more is the story's by its name, or gone for by itself (`gear::prizes`). (Five
/// chests of the sewers were walked to for twenty-odd gold each, eleven thousand in the purse: "fix all the idling and walking around doing nothing", the user, 2026-12-28.)
fn gold_alone(name: &str) -> bool {
    ["CONT_", "WPN_", "ARM_"].iter().any(|w| name.starts_with(w))
}

/// How near a guide's chest one of the level's must stand to be that one, in metres, and how far off in height at most.
const THE_CHEST: (f64, f64) = (8.0, 3.0);

/// Which of `spots`, where a guide tells of a chest, have one not emptied yet that is nobody's: whether each does. (A guide tells no height: the flophouse's chest, under its roof, was looked for on
/// that roof, by three jumps and a climb, 2026-12-27.)
pub(crate) fn chests_at(player: &mut Player, spots: &[Pos]) -> Result<Vec<bool>, BridgeError> {
    let all = caches(player)?;
    let host = player.story.host().unwrap_or_default().to_string();
    let well_off = well_off(player, &host)?;
    let left: Vec<Pos> = all
        .into_iter()
        .filter(|(n, _)| (n.starts_with("S_") || CHESTS.iter().any(|c| n.contains(c))) && !(well_off && gold_alone(n)) && !player.story.loot.emptied.contains(n))
        .map(|(_, at)| at)
        .collect();
    Ok(spots.iter().map(|spot| left.iter().any(|at| flat_distance(*at, *spot) <= THE_CHEST.0 && (at[1] - spot[1]).abs() <= THE_CHEST.1)).collect())
}

/// What of the level is to be had still, with where each stands: the containers not emptied yet (those locked only where the host can pick them) and the
/// things worth picking up.
pub(crate) fn to_be_had(player: &mut Player, host: &str) -> Result<Vec<(Had, String, Pos)>, BridgeError> {
    let containers = caches(player)?;
    let picks = lock::equipped(player, host)?;
    let lying = loose::things(player)?;
    let well_off = well_off(player, host)?;
    let loot = &player.story.loot;
    let open = |n: &String| !loot.emptied.contains(n) && !loot.traps.bites(n) && (picks || !loot.locked.contains(n)) && !loot.is_put_off(n);
    let containers = containers.into_iter().filter(|(n, _)| open(n)).map(|(n, at)| (Had::Cache, n, at));
    let lying = lying.into_iter().filter(|(n, _, _)| !loot.loose.done(n) && !loot.is_put_off(n)).map(|(n, at, _)| (Had::Loose, n, at));
    // (All of it on the ship, which nothing leads back to.)
    let quests = player.story.lead.quests && !player.state.level.as_deref().is_some_and(super::touch::everything_on);
    Ok(containers.chain(lying).filter(|(kind, n, _)| (!quests || a_stop(*kind, n)) && !(well_off && gold_alone(n))).collect())
}

/// Goes after `thing`, at `at`, from now on (the looting walks there and takes it): whether it does. Where the way there leads nowhere back it is left for good, and
/// for a while where somebody stands by it. (A dozen things about the chapel's bandits were left for good eight seconds before the bandits were dead, 2026-12-23.)
pub(crate) fn go_after(player: &mut Player, host: &str, kind: Had, thing: &str, at: Pos) -> Result<bool, BridgeError> {
    let Some(from) = player.bridge.position(host)? else { return Ok(false) };
    if guarded(player, host, thing)? {
        player.story.loot.put_off(thing);
        return Ok(false);
    }
    let left = story::chart::comes_back(player, host, from, at)? == Some(false);
    let locked = kind == Had::Cache && player.story.loot.locked.iter().any(|l| l == thing) && player.bridge.is("IsLocked", thing)?;
    if locked {
        if let Some(why) = lock::forbidden_hidden(player, thing, thing)? {
            log_info!(LOG, "leaving {thing}, locked: {why}");
            player.story.loot.put_off(thing);
            return Ok(false);
        }
    }
    let loot = &mut player.story.loot;
    match kind {
        Had::Cache if left => loot.emptied.push(thing.to_string()),
        Had::Loose if left => loot.loose.leave(thing),
        Had::Cache => (loot.foraging, loot.nearest) = (Some((thing.to_string(), Instant::now())), None),
        Had::Loose => loot.loose.make_for(thing),
    }
    Ok(!left)
}

/// Goes on after what is being gone after ([`go_after`]), to its end: the step, or None where nothing is. (Seen to by the exploring itself: what it had chosen was
/// left to whoever else had a turn, and two who choose pull the party two ways.)
pub(crate) fn follow(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.story.loot.foraging.is_none() && player.story.loot.loose.under_way() {
        if let Some(step) = loose::pick(player, host, loose::Reach::Afield, 0.0, false)? {
            return Ok(Some(step));
        }
    }
    if player.story.loot.foraging.is_some() {
        return forage(player, host, ROUND_ABOUT, false);
    }
    Ok(None)
}

/// The window a quest or an act gives its reward in, when it asks which of its things to take (its Accept stays shut
/// until one is chosen): the most valuable is chosen, one at a time. The window is accepted as any pop-up is. The
/// step, or None when there is nothing to choose.
pub fn reward(player: &mut Player, screen: &crate::bridge::ui::Screen) -> Result<Option<Step>, BridgeError> {
    let Some(shown) = screen.widget(REWARD) else {
        player.story.loot.chosen.clear();
        return Ok(None);
    };
    if shown.named("CloseButton").is_some_and(|b| b.is_button()) {
        return Ok(None);
    }
    if !player.seen(REWARD) {
        return Ok(Some(Step::Waited("a reward is on show".into())));
    }
    if player.story.loot.choosing.is_some_and(|t| t.elapsed() < CHOICE_TIME) {
        return Ok(Some(Step::Waited("a reward is being chosen".into())));
    }
    let options: Vec<i64> = shown.walk().into_iter().filter(|n| n.is_button() && n.name.is_empty()).map(|n| n.id).collect();
    let mut best: Option<(i64, i64)> = None;
    let chosen = player.story.loot.chosen.clone();
    for &id in options.iter().filter(|id| !chosen.contains(id)) {
        let worth = worth_of(player, id)?;
        if best.is_none_or(|(w, _)| worth > w) {
            best = Some((worth, id));
        }
    }
    let Some((worth, id)) = best else {
        player.story.loot.chosen.clear();
        return Ok(Some(Step::Waited("no reward to choose".into())));
    };
    log_info!(LOG, "choosing a reward worth {worth} gold");
    player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
    player.story.loot.chosen.push(id);
    player.story.loot.choosing = Some(Instant::now());
    Ok(Some(Step::Acted("chose a reward".into())))
}

/// The gold the thing a reward's choice (the button `id`) holds is worth, 0 when that cannot be told.
fn worth_of(player: &mut Player, id: i64) -> Result<i64, BridgeError> {
    let Ok(data) = player.bridge.ui_data_at(id, &["Object"]) else { return Ok(0) };
    let Some(item) = data.value("EntityUUID").and_then(Value::as_str) else { return Ok(0) };
    Ok(player.bridge.query("ItemGetGoldValue", &[json!(item), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_land_s_own_barrels_are_poor_and_a_story_s_or_a_chest_is_not() {
        assert!(poor("CONT_Barrel_A_096_x") && poor("CONT_GEN_Burlap_Sack_I_000_x") && poor("CONT_GEN_Crate_Wood_A_x"));
        assert!(!poor("S_LOW_Crate_Wood_x") && !poor("CONT_GEN_Chest_Travel_A_Small_x") && !poor("CONT_GEN_Mailbox_x"));
    }

    #[test]
    fn a_chest_is_worth_a_walk_and_a_sack_is_not() {
        assert_eq!(worth_going(true, "CONT_GEN_Burlap_Sack_G_027_dee8f395", 30.0), 10.0);
        assert_eq!(worth_going(true, "CONT_GEN_Chest_Wood_A_84ec6a8d", 30.0), 30.0);
        assert_eq!(worth_going(false, "CONT_GEN_Burlap_Sack_G_027_dee8f395", 30.0), 30.0);
        assert_eq!(worth_going(true, "CONT_GEN_Burlap_Sack_G_027_dee8f395", f64::MAX), f64::MAX);
        assert!(a_stop(Had::Loose, "S_TWN_Hospital_SurgeonTeachingMethods_84eff29e") && !a_stop(Had::Loose, "CONS_Drink_Wine_A_016_3eae796c"));
        assert!(!a_stop(Had::Loose, "S_WYR_Painting_Memorial_da6cfed1") && !a_stop(Had::Loose, "BOOK_UNI_WYR_GortashPoster_f09e456a"), "what hangs on a wall");
        assert!(gold_alone("CONT_GEN_Chest_Heavy_A") && !gold_alone("S_LOW_Sewers_AncientChest_00") && !gold_alone("MAG_Harpers_HarpersAmulet"));
        assert!(a_stop(Had::Cache, "CONT_GEN_Chest_Heavy_A") && !a_stop(Had::Cache, "CONT_GEN_Basket_Wicker_A_007"));
    }
}
