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

/// How many metres a walk for food is worth, for each camp supply it brings. (Four: with eight, and the walk itself let be three times as long as it looked and sixty metres more, ninety metres
/// were walked for the five of a berry bush, and the party went from bush to beehive for a minute and a half in the Blighted Village, 2026-12-28.)
const PER_SUPPLY: f64 = 4.0;
/// How much longer than that the walk may be on the ground.
const ROUND: f64 = 1.5;
/// How many metres of walking the stop at a container is worth.
const STOP: f64 = 15.0;

/// The longest walk made for food of `supplies` camp supplies, by the map.
pub(super) fn longest_walk(supplies: i64) -> f64 {
    worth_walking(supplies) * ROUND
}

/// What a container `flat` metres off costs for the `supplies` it is known to hold: the least first. What lies at hand comes before all, and what holds no food after all that does.
pub(super) fn cost(supplies: i64, flat: f64) -> f64 {
    match supplies {
        _ if flat <= super::AT_HAND => flat / f64::from(u16::MAX),
        1.. => (flat + STOP) / supplies as f64,
        _ => f64::from(u16::MAX) + flat,
    }
}

/// How far off food of `supplies` camp supplies is worth walking to: never a long way for a mushroom (one 196 m round was
/// walked for, a fortieth of a night's rest).
pub(super) fn worth_walking(supplies: i64) -> f64 {
    (supplies as f64 * PER_SUPPLY).clamp(NEAR, FAR)
}

/// How far off food is walked to when the stock is low and the party is free to go, and how far off on the way when the larder is
/// only not full, in metres.
pub(super) const FAR: f64 = 200.0;
/// How far off food is walked to, off the way or not, while the larder is not full (farther food waits to be come by).
pub(super) const NEAR: f64 = 8.0;
/// The camp's stock under which food is gone after from far off (seven nights: two, and the party sat at one night's food for hours,
/// 2026-12-18; the user, that day: "make more prep to gather more camp supplies"). Each thing is still walked to no farther than it
/// is worth, see [`worth_walking`].
const HUNGRY: i64 = crate::play::trade::SPARE;
/// How far off food is walked to while the stock is that low and the story waits, in metres.
const BY_THE_WAY: f64 = 30.0;

/// How far off food is worth walking to now, in metres: far where the camp's stock is short (under two nights) and the party is free to
/// go, a little way off while the larder is not full (ten nights), and no farther than anything else once it is (0).
pub(super) fn reach(player: &mut Player, host: &str, afield: bool) -> Result<f64, BridgeError> {
    let supplies = crate::play::trade::supplies(player)?;
    let last_act = player.state.level.as_deref().is_some_and(|level| crate::play::story::walkthrough::progress::act_of(level) == 3);
    if player.story.lead.quests && supplies >= if last_act { LAST_NIGHTS } else { NIGHTS_ENOUGH } {
        return Ok(0.0);
    }
    // (Nor for any by a party of the last level whose purse buys it: with two nights' food and 884 gold it left its way out of the House of Hope for a bottle of wine 17 m off, and paced to
    // another and back while Gale threw his dice: "a lot of roaming around fix it", the user, 2026-12-31.)
    if player.story.lead.grown_up() && buys_it(super::gold(player, host)?) {
        return Ok(0.0);
    }
    Ok(reach_for(supplies, afield, if player.story.lead.quests { FEW_NIGHTS } else { HUNGRY }))
}

/// The stock from which a party that plays for its quests leaves food where it lies: six nights (ten, and a dozen half-eaten apples were picked up one by one on the way to Karlach, 14 seconds
/// long, with seven nights in hand, 2026-12-30). (Two dozen mugs and bottles of an inn's bar were picked up one by one, half a minute long, with
/// eleven nights in hand, 2026-12-27.)
const NIGHTS_ENOUGH: i64 = 240;

/// The same in the last act, whose nights are few: four. (Ten bottles and a jug of the Elfsong's cellar were picked up on the way through it, with six nights in hand: "fix all the idling and
/// walking around doing nothing", the user, 2026-12-28.)
const LAST_NIGHTS: i64 = 160;

/// The stock under which a party that plays for its quests goes after food: three nights. (Two bottles of the goblins' were gone 29 m for, and back, with four nights in hand: "still quite a
/// lot of wasted walking fix it", the user, 2026-12-24.)
const FEW_NIGHTS: i64 = 120;

/// The gold that buys a few nights' food of any trader.
const BUYS_FOOD: i64 = 200;

/// Whether a purse of `gold` buys the food the party still needs.
fn buys_it(gold: i64) -> bool {
    gold >= BUYS_FOOD
}

/// The reach for a larder holding `supplies` (see [`reach`]) that is low under `hungry` of them.
fn reach_for(supplies: i64, afield: bool, hungry: i64) -> f64 {
    // (Not with nights in hand: mushrooms a hundred metres off, one after another, were most of an hour's roaming.)
    if supplies < hungry && afield {
        FAR
    } else if supplies < hungry {
        // (The story waiting, a camp with under a week's food still goes a little way round for more.)
        BY_THE_WAY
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
        assert_eq!(reach_for(0, true, HUNGRY), FAR, "nothing to eat, free to go");
        assert_eq!(reach_for(0, false, HUNGRY), BY_THE_WAY, "nothing to eat, the story waiting: a little way round");
        assert_eq!(reach_for(100, true, HUNGRY), FAR, "two nights held: still short");
        assert_eq!(reach_for(crate::play::trade::SPARE, true, HUNGRY), NEAR, "a week held: no long walk");
        assert_eq!(reach_for(crate::play::trade::LARDER, true, HUNGRY), 0.0, "a full larder");
        assert_eq!((reach_for(156, false, FEW_NIGHTS), reach_for(100, false, FEW_NIGHTS)), (NEAR, BY_THE_WAY), "a run for the quests goes round for food only when it runs out");
        assert_eq!((worth_walking(1), worth_walking(10), worth_walking(60)), (NEAR, 40.0, FAR), "the more food, the longer the walk it is worth");
        assert!(buys_it(884) && !buys_it(60), "bought by who has the gold, gone after by who has none");
        assert!(longest_walk(5) < 35.0, "no ninety metres for a berry bush");
        assert!(cost(40, 60.0) < cost(5, 14.0) && cost(5, 14.0) < cost(5, 30.0), "the full crate before the bush by the way");
        assert!(cost(0, 3.0) < cost(40, 20.0) && cost(3, 190.0) < cost(0, 20.0), "what is at hand first, what holds no food last");
    }
}
