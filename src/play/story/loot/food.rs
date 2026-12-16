//! Food for the camp: where the supplies run short and no trader sells them (the Last Light Inn's quartermaster fell
//! with the inn), the party goes after what the land holds, from farther off than it goes for anything else: the food
//! lying about, and the containers that hold some (each is looked into, as a player opens a chest to see).

use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::play::Player;

/// How many containers are looked into in one step (a listing takes a pass of the story each).
const LOOKED_A_STEP: usize = 5;

/// What the looking into containers remembers.
#[derive(Debug, Clone, Default)]
pub(super) struct Food {
    /// the level the containers stand on
    level: String,
    /// the containers looked into, and how many camp supplies each holds
    held: BTreeMap<String, i64>,
}

impl Food {
    /// Whether the container is known to hold food.
    pub(super) fn holds(&self, cache: &str) -> bool {
        self.held.get(cache).is_some_and(|supplies| *supplies > 0)
    }

    /// How many camp supplies the container is known to hold.
    pub(super) fn supplies_in(&self, cache: &str) -> i64 {
        self.held.get(cache).copied().unwrap_or(0)
    }
}

/// How many metres a walk for food is worth, for each camp supply it brings.
const PER_SUPPLY: f64 = 8.0;

/// How far off food of `supplies` camp supplies is worth walking to: never a long way for a mushroom (one 196 m round was
/// walked for, a fortieth of a night's rest).
pub(super) fn worth_walking(supplies: i64) -> f64 {
    (supplies as f64 * PER_SUPPLY).clamp(NEAR, FAR)
}

/// How far off food is walked to when the stock is low and the party is free to go, and how far off on the way when the larder is
/// only not full, in metres.
pub(super) const FAR: f64 = 200.0;
/// How far off food is walked to, off the way or not, while the larder is not full (farther food waits to be come by).
const NEAR: f64 = 8.0;
/// The camp's stock under which food is gone after from far off (two nights; more of it is bought, not roamed for).
const HUNGRY: i64 = 2 * crate::play::trade::NIGHT;

/// How far off food is worth walking to now, in metres: far where the camp's stock is short (under two nights) and the party is free to
/// go, a little way off while the larder is not full (ten nights), and no farther than anything else once it is (0).
pub(super) fn reach(player: &mut Player, afield: bool) -> Result<f64, BridgeError> {
    let supplies = crate::play::trade::supplies(player)?;
    Ok(reach_for(supplies, afield))
}

/// The reach for a larder holding `supplies` (see [`reach`]).
fn reach_for(supplies: i64, afield: bool) -> f64 {
    // (Not with nights in hand: mushrooms a hundred metres off, one after another, were most of an hour's roaming.)
    if supplies < HUNGRY && afield {
        FAR
    } else if supplies < crate::play::trade::LARDER {
        NEAR
    } else {
        0.0
    }
}

/// Looks into the few nearest of `caches` (those of `level`) not looked into yet, and notes which hold food.
pub(super) fn look(player: &mut Player, level: &str, caches: &[(String, Pos)], here: Pos) -> Result<(), BridgeError> {
    if player.story.loot.food.level != level {
        player.story.loot.food = Food { level: level.to_string(), held: BTreeMap::new() };
    }
    let mut unseen: Vec<&(String, Pos)> = caches.iter().filter(|(cache, _)| !player.story.loot.food.held.contains_key(cache)).collect();
    unseen.sort_by(|a, b| flat_distance(a.1, here).total_cmp(&flat_distance(b.1, here)));
    unseen.truncate(LOOKED_A_STEP);
    player.bridge.inventories_ahead(&unseen.iter().map(|(cache, _)| cache.clone()).collect::<Vec<_>>())?;
    for (cache, _) in unseen {
        let mut supplies = 0;
        for chunk in player.bridge.inventory(cache)?.chunks(40) {
            let asks: Vec<Value> = chunk.iter().flat_map(|i| [json!({ "query": "ItemGetSupplyValue", "args": [i, null] }), json!({ "query": "GetStackAmount", "args": [i, null, null] })]).collect();
            let answers = player.bridge.batch(&asks)?;
            for i in 0..chunk.len() {
                let int = |k: usize| answers.get(2 * i + k).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64).unwrap_or(0);
                supplies += int(0) * int(1).max(1);
            }
        }
        if supplies > 0 {
            crate::log_info!(LOG, "{cache} holds {supplies} camp supplies");
        }
        player.story.loot.food.held.insert(cache.clone(), supplies);
    }
    Ok(())
}

/// The logger of this module.
static LOG: crate::logging::Logger = crate::logging::Logger::new("bg3bot.loot");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lower_the_larder_the_farther_food_is_gone_for() {
        assert_eq!(reach_for(0, true), FAR, "nothing to eat, free to go");
        assert_eq!(reach_for(0, false), NEAR, "nothing to eat, the story waiting: on the way only");
        assert_eq!(reach_for(100, true), NEAR, "two nights held: no long walk");
        assert_eq!(reach_for(crate::play::trade::LARDER, true), 0.0, "a full larder");
        assert_eq!((worth_walking(1), worth_walking(10), worth_walking(60)), (NEAR, 80.0, FAR), "the more food, the longer the walk it is worth");
    }
}
