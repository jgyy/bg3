//! What the party's members carry, what each may, and what the strong take over from the weak.
//!
//! Strength is what a load is borne by, and the loot is the host's, who may have none: Wyll, with a Strength of 8, went into the fight at
//! Wyrm's Rock laden with 118 kg, a clown's torso, his hand and a chest of the Zhentarim's among them, which the story keeps out of the camp's
//! chest, and Karlach, with one of 22, beside him with 17 (the user, 2026-12-23: "i dont want encumbered during battle"). So what weighs much
//! and must stay with the party goes to whoever has the most room for it, as a player drags it from one pack to another.

use std::time::Duration;

use serde_json::{json, Value};

use super::{things, weights, Stats, Thing, LOG, NEVER, UNKNOWN};
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::budget::companion;
use crate::play::{story, Player, Step};

/// The statuses of one who carries too much, the lightest first.
const LADEN: [&str; 3] = ["ENCUMBERED_LIGHT", "ENCUMBERED_HEAVY", "ENCUMBERED_MAX"];
/// What a character may carry, in kilograms, before the game's first weight status, as a share of its capacity (40 kg and
/// 10 kg for each point of Strength; the guides put the first status at 70% of it and the second at 90%: a barbarian was
/// laden at 153 kg with Strength 17, whose 70% is 147). Spare things go to the camp's chest from this share on, before the
/// status comes and the walk turns into a stroll.
const SOFT_SHARE: f64 = 0.5;
/// The Strength counted at most: a potion of giant strength lifts it for a day, and what was loaded under it is still
/// carried when it ends.
const STRENGTH_COUNTED: i64 = 17;
/// What `holder` carries in all, in kilograms: the weight of each thing in its pack and the size of each stack.
pub(super) fn carried(player: &Player, weights: &Stats, holder: &str) -> Result<f64, BridgeError> {
    held_weight(player, weights, holder, BAGS_DEEP)
}

/// How deep bags in bags are weighed (a pouch in a sack in a pack).
pub(super) const BAGS_DEEP: u32 = 2;

/// What all that `holder` (a character or a bag) holds weighs, in kilograms, what lies in its bags with it down to `deep` bags in.
/// (What a bag holds weighs on its carrier: the camp's supply sack held food worth 630 gold, never weighed, and Wyll stayed laden
/// for a quarter of an hour at "30 kg" while things of no weight went off one by one, 2026-12-19: "be more active in clearing encumbered
/// status".)
pub(super) fn held_weight(player: &Player, weights: &Stats, holder: &str, deep: u32) -> Result<f64, BridgeError> {
    let mut total = 0.0;
    let items = player.bridge.inventory(holder)?;
    let asks: Vec<Value> = items
        .iter()
        .flat_map(|i| [json!({ "query": "GetStatString", "args": [i, null] }), json!({ "query": "GetStackAmount", "args": [i, null, null] }), json!({ "query": "IsContainer", "args": [i, null] })])
        .collect();
    let answers = player.bridge.batch(&asks)?;
    if deep > 0 {
        // (Its bags are listed together: one after the other they took more than a second at each look, the party standing by, 2026-12-26.)
        let bags = items.iter().zip(answers.chunks(3)).filter(|(_, three)| three.get(2).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64) == Some(1));
        player.bridge.inventories_ahead(&bags.map(|(item, _)| item.clone()).collect::<Vec<_>>())?;
    }
    for (item, three) in items.iter().zip(answers.chunks(3)) {
        let stat = three.first().and_then(|a| a.pointer("/args/1")).and_then(Value::as_str);
        let weight = stat.and_then(|stat| weights.field(stat, "Weight")).and_then(|w| w.parse::<f64>().ok()).unwrap_or(UNKNOWN);
        total += weight * three.get(1).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64).unwrap_or(1).max(1) as f64;
        if deep > 0 && three.get(2).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64) == Some(1) {
            total += held_weight(player, weights, item, deep - 1)?;
        }
    }
    Ok(total)
}

/// How much `who` may carry before the game's first weight status, in kilograms, with a little to spare: its capacity (40 kg and 10 kg for each
/// point of Strength as it is now, a drain of the Shadow-Cursed Lands' shadows counted) times [`UNLADEN_SHARE`].
pub(super) fn unladen(player: &Player, who: &str) -> Result<f64, BridgeError> {
    let strength = player.bridge.query("GetAbility", &[json!(who), json!("Strength"), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)).unwrap_or(10);
    Ok(UNLADEN_SHARE * (40.0 + 10.0 * strength.clamp(0, STRENGTH_COUNTED) as f64))
}

/// The share of its capacity a laden member is brought down to: under the game's first weight status (80% of it, bg3.wiki "Carrying capacity";
/// 70% in older guides), with room for what is picked up next.
const UNLADEN_SHARE: f64 = 0.6;

/// How much `who` may carry before spare things are sent to the camp: [`SOFT_SHARE`] of its capacity.
pub(super) fn soft_limit(player: &Player, who: &str) -> Result<f64, BridgeError> {
    let strength = player.bridge.query("GetAbility", &[json!(who), json!("Strength"), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)).unwrap_or(10);
    Ok(SOFT_SHARE * (40.0 + 10.0 * strength.clamp(6, STRENGTH_COUNTED) as f64))
}

/// Who of `members` is laden, asked of the game in one go.
pub(super) fn laden(player: &Player, members: &[String]) -> Result<Vec<String>, BridgeError> {
    let asks: Vec<Value> = members.iter().flat_map(|m| LADEN.iter().map(move |status| json!({ "query": "HasActiveStatus", "args": [m, status, null] }))).collect();
    let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)? };
    let has = |k: usize| answers.get(k).and_then(|a| a.pointer("/args/2")).and_then(Value::as_i64) == Some(1);
    Ok(members.iter().enumerate().filter(|(i, _)| (0..LADEN.len()).any(|s| has(LADEN.len() * i + s))).map(|(_, m)| m.clone()).collect())
}

/// How much of its reach a jumper keeps under what it carries: all of it, half when laden, none when laden heavily
/// (the game's own rule: a player's Jump is greyed out then).
pub(crate) fn jump_share(player: &Player, who: &str) -> Result<f64, BridgeError> {
    let asks: Vec<Value> = LADEN.iter().map(|status| json!({ "query": "HasActiveStatus", "args": [who, status, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    let has = |k: usize| answers.get(k).and_then(|a| a.pointer("/args/2")).and_then(Value::as_i64) == Some(1);
    Ok(if has(1) || has(2) {
        0.0
    } else if has(0) {
        0.5
    } else {
        1.0
    })
}

/// The least a stack weighs to change hands for its weight alone, in kilograms.
const LENT_FROM: f64 = 1.5;
/// The same of the camp's food. (Thirty-six kilograms of it in the host's sack kept Shadowheart at her limit: each thing picked up opened the packs to send one other to the camp's chest, seven
/// times in forty seconds after one fight, two companions beside her with 60 kg to spare, 2026-12-29.)
const FOOD_FROM: f64 = 0.8;
/// How often the loads are looked at in a fight.
const FIGHT_EVERY: Duration = Duration::from_secs(4);

impl Thing {
    /// Whether another of the party may carry it for its holder: heavy, not worn, and not what whoever holds it is to have at hand (tools, light,
    /// gold, scrolls). In a fight (`pressed`) whatever nobody drinks nor wears; else only what may not go to the camp's chest, where the rest goes.
    fn lendable(&self, pressed: bool) -> bool {
        let at_hand = NEVER.iter().any(|w| self.item.contains(w));
        let from = if self.supply > 0 { FOOD_FROM } else { LENT_FROM };
        !self.worn && !at_hand && self.load() >= from && if pressed { !self.used_up } else { self.kept() || self.supply > 0 }
    }
}

/// Who takes over which of a giver's `stacks` (their weights), the members carrying and bearing `loads` (kilograms carried, and the most each is to
/// carry): the heaviest first, each to whoever has the most room and room enough, until the giver is under its own. Pairs of stack and taker.
fn shared_out(stacks: &[f64], loads: &[(f64, f64)], giver: usize) -> Vec<(usize, usize)> {
    let mut loads = loads.to_vec();
    let mut heaviest: Vec<usize> = (0..stacks.len()).collect();
    heaviest.sort_by(|a, b| stacks[*b].total_cmp(&stacks[*a]));
    let mut out = Vec::new();
    for stack in heaviest {
        if loads[giver].0 <= loads[giver].1 {
            break;
        }
        let room = |i: usize| loads[i].1 - loads[i].0;
        let taker = (0..loads.len()).filter(|i| *i != giver && room(*i) >= stacks[stack]).max_by(|a, b| room(*a).total_cmp(&room(*b)));
        if let Some(taker) = taker {
            loads[giver].0 -= stacks[stack];
            loads[taker].0 += stacks[stack];
            out.push((stack, taker));
        }
    }
    out
}

/// Has the strongest of `members` take over what weighs most on the one farthest over what it is to carry (see [`Thing::lendable`]): the step, or
/// None where nobody is over it, has such things, or has room for them.
pub(super) fn lend(player: &mut Player, members: &[String], pressed: bool) -> Result<Option<Step>, BridgeError> {
    // (Nor while things are laid where the story wants them: handed on as the host stood by its place, each of the monastery's three weapons was laid two and three times over, 2026-12-30.)
    if !pressed && player.story.current().is_some_and(|o| matches!(o.goal, story::walkthrough::Goal::Lay(_))) {
        return Ok(None);
    }
    let weights = weights(player);
    let mut loads = Vec::with_capacity(members.len());
    for member in members {
        let bears = carried(player, &weights, member)?;
        // (Whoever walks with the party for a while only bears nothing of it: they go off with it. Hope kept the Orphic Hammer so, 2026-12-28.)
        loads.push((bears, if companion(member) { soft_limit(player, member)? } else { bears }));
    }
    let over = |i: &usize| loads[*i].0 - loads[*i].1;
    let Some(giver) = (0..members.len()).filter(|i| over(i) > 0.0).max_by(|a, b| over(a).total_cmp(&over(b))) else { return Ok(None) };
    let heavy: Vec<Thing> = things(player, &weights, &members[giver])?.into_iter().filter(|t| t.lendable(pressed)).collect();
    let shares = shared_out(&heavy.iter().map(Thing::load).collect::<Vec<_>>(), &loads, giver);
    for (stack, taker) in &shares {
        let thing = &heavy[*stack];
        log_info!(LOG, "{} hands {} {} to carry ({:.0} kg; it bears {:.0} kg of {:.0})", members[giver], members[*taker], thing.item, thing.load(), loads[giver].0, loads[giver].1);
        player.bridge.call("ToInventory", &[json!(thing.item), json!(members[*taker]), json!(thing.amount.max(1)), json!(0), json!(0)])?;
    }
    if shares.is_empty() {
        return Ok(None);
    }
    player.pack.weighed = None;
    player.trade.recount();
    Ok(Some(Step::Acted(format!("shared out {} heavy things", shares.len()))))
}

/// In a fight, whoever of the party is laden is lightened at once (a stroll for a run, and in a fight three times the metres for every step):
/// what weighs most goes to the strong; the step, or None where nobody is laden or nobody can take anything.
pub(crate) fn in_battle(player: &mut Player) -> Result<Option<Step>, BridgeError> {
    if player.pack.fought.is_some_and(|t| t.elapsed() < FIGHT_EVERY) {
        return Ok(None);
    }
    player.pack.fought = Some(std::time::Instant::now());
    let members = story::party(player)?;
    if story::host(player)?.is_some() && super::hand_round(player, &members)? {
        return Ok(Some(Step::Acted("handed scrolls round".into())));
    }
    if laden(player, &members)?.is_empty() {
        return Ok(None);
    }
    lend(player, &members, true)
}

/// Before `who` is left in camp, what it carries of the story's and the food goes back to `host`: held out of the party, a thing is not the party's.
pub(crate) fn take_back(player: &mut Player, who: &str, host: &str) -> Result<(), BridgeError> {
    if same(who, host) {
        return Ok(());
    }
    let weights = weights(player);
    for thing in things(player, &weights, who)?.into_iter().filter(|t| !t.worn && (t.story || t.supply > 0 || story::walkthrough::needed(&t.item))) {
        log_info!(LOG, "{who} hands {host} back {}", thing.item);
        player.bridge.call("ToInventory", &[json!(thing.item), json!(host), json!(thing.amount.max(1)), json!(0), json!(0)])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_food_is_shared_out_too() {
        let food = Thing { item: "CONS_FOOD_Apple".into(), amount: 12, weight: 0.09, used_up: true, supply: 1, ..Thing::default() };
        assert!(food.lendable(false));
        assert!(!food.lendable(true), "nobody opens a sack in a fight");
        assert!(!Thing { amount: 2, ..food }.lendable(false), "a bite or two stay where they are");
    }

    #[test]
    fn the_strong_carry_for_the_weak() {
        // (Wyll, Shadowheart, Lae'zel and Karlach at Wyrm's Rock: the clown's torso and hand, the chest, three warhammers and an axe.)
        let loads = [(98.0, 60.0), (23.0, 85.0), (31.0, 105.0), (17.0, 105.0)];
        let shares = shared_out(&[2.7, 15.0, 11.5, 8.0, 2.7, 2.7, 1.8], &loads, 0);
        assert_eq!(&shares[..3], &[(1, 3), (2, 2), (3, 3)], "the heaviest first, each to whoever has the most room");
        let given: f64 = shares.iter().map(|(s, _)| [2.7, 15.0, 11.5, 8.0, 2.7, 2.7, 1.8][*s]).sum();
        assert!(loads[0].0 - given <= loads[0].1, "{given}");
        assert!(shared_out(&[5.0], &[(50.0, 60.0), (0.0, 85.0)], 0).is_empty(), "nobody is over what it bears");
        assert!(shared_out(&[30.0], &[(90.0, 60.0), (70.0, 85.0)], 0).is_empty(), "nobody has the room");
    }
}
