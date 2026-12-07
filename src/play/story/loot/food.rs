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
}

/// Whether the camp is short of supplies for a night's rest (counted now and then).
pub(super) fn hungry(player: &mut Player) -> Result<bool, BridgeError> {
    Ok(crate::play::trade::supplies(player)? < crate::play::trade::NIGHT)
}

/// Looks into the few nearest of `caches` (those of `level`) not looked into yet, and notes which hold food.
pub(super) fn look(player: &mut Player, level: &str, caches: &[(String, Pos)], here: Pos) -> Result<(), BridgeError> {
    if player.story.loot.food.level != level {
        player.story.loot.food = Food { level: level.to_string(), held: BTreeMap::new() };
    }
    let mut unseen: Vec<&(String, Pos)> = caches.iter().filter(|(cache, _)| !player.story.loot.food.held.contains_key(cache)).collect();
    unseen.sort_by(|a, b| flat_distance(a.1, here).total_cmp(&flat_distance(b.1, here)));
    for (cache, _) in unseen.into_iter().take(LOOKED_A_STEP) {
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
