//! What stands and lies about a level to be had still, for the exploring to walk to in the order of its tour ([`crate::play::story::explore`]), not
//! after it on a second round of the land; and what is chosen of the things a quest offers for its reward.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{caches, forage, guarded, lock, loose, LOG, ROUND_ABOUT};
use crate::bridge::osi::Pos;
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

/// Whether the body is walked to, or worth the party's jumping to it (see [`WORTH_A_JUMP`]). One no way is known to is left to the walk to find out.
pub(super) fn worth_the_way(player: &mut Player, host: &str, body: &str) -> Result<bool, BridgeError> {
    let (Some(from), Some(to)) = (player.bridge.position(host)?, player.bridge.position(body)?) else { return Ok(true) };
    if story::chart::on_foot(player, host, from, to)? || story::chart::walk_length(player, host, from, to)?.is_none() {
        return Ok(true);
    }
    if player.bridge.max_hitpoints(body)?.is_some_and(|most| most >= WORTH_A_JUMP.0) {
        return Ok(true);
    }
    let gold = player.bridge.query("GetGold", &[json!(body), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(0);
    Ok(gold >= WORTH_A_JUMP.1)
}

/// Whether `name` is a stop of its own on the round of a land for a party that plays for its quests: a chest, or a thing put down by hand. The rest is had as the round comes by it: nine
/// hundred sacks, bottles and plates of the shadow-cursed lands would be a stop each.
fn a_stop(kind: Had, name: &str) -> bool {
    match kind {
        Had::Cache => CHESTS.iter().any(|c| name.contains(c)),
        Had::Loose => name.starts_with("S_") || RARE.iter().any(|r| name.contains(r)),
    }
}

/// What of the level is to be had still, with where each stands: the containers not emptied yet (those locked only where the host can pick them) and the
/// things worth picking up.
pub(crate) fn to_be_had(player: &mut Player, host: &str) -> Result<Vec<(Had, String, Pos)>, BridgeError> {
    let containers = caches(player)?;
    let picks = lock::equipped(player, host)?;
    let lying = loose::things(player)?;
    let loot = &player.story.loot;
    let open = |n: &String| !loot.emptied.contains(n) && !loot.traps.bites(n) && (picks || !loot.locked.contains(n)) && !loot.is_put_off(n);
    let containers = containers.into_iter().filter(|(n, _)| open(n)).map(|(n, at)| (Had::Cache, n, at));
    let lying = lying.into_iter().filter(|(n, _, _)| !loot.loose.done(n) && !loot.is_put_off(n)).map(|(n, at, _)| (Had::Loose, n, at));
    // (All of it on the ship, which nothing leads back to.)
    let quests = player.story.lead.quests && !player.state.level.as_deref().is_some_and(super::touch::everything_on);
    Ok(containers.chain(lying).filter(|(kind, n, _)| !quests || a_stop(*kind, n)).collect())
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
    fn a_chest_is_worth_a_walk_and_a_sack_is_not() {
        assert_eq!(worth_going(true, "CONT_GEN_Burlap_Sack_G_027_dee8f395", 30.0), 10.0);
        assert_eq!(worth_going(true, "CONT_GEN_Chest_Wood_A_84ec6a8d", 30.0), 30.0);
        assert_eq!(worth_going(false, "CONT_GEN_Burlap_Sack_G_027_dee8f395", 30.0), 30.0);
        assert_eq!(worth_going(true, "CONT_GEN_Burlap_Sack_G_027_dee8f395", f64::MAX), f64::MAX);
        assert!(a_stop(Had::Loose, "S_TWN_Hospital_SurgeonTeachingMethods_84eff29e") && !a_stop(Had::Loose, "CONS_Drink_Wine_A_016_3eae796c"));
        assert!(a_stop(Had::Cache, "CONT_GEN_Chest_Heavy_A") && !a_stop(Had::Cache, "CONT_GEN_Basket_Wicker_A_007"));
    }
}
