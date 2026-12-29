//! The camp's chest and the market: what lies in the chest and is of no use to the party goes to the traders, a load at a time.

use serde_json::{json, Value};

use super::loads::{carried, unladen};
use super::{things, weights, Thing, LOG};
use crate::bridge::osi::guid;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::Player;

/// By the camp's chest, takes plain things nobody wears worth `worth` gold together out of it into `host`'s pack, the dearest
/// first: how many (none out of camp or away from the chest, or where the chest is not known).
pub(crate) fn from_the_chest(player: &mut Player, host: &str, worth: i64) -> Result<usize, BridgeError> {
    if !crate::play::story::gear::by_the_chest(player, host)? {
        return Ok(0);
    }
    let Some(chest) = player.pack.chest.clone() else { return Ok(0) };
    let mut priced = priced(player, &chest, Thing::sellable)?;
    priced.sort_by_key(|(gold, _)| -gold);
    let (mut taken, mut sum) = (0, 0);
    for (gold, thing) in priced {
        if sum >= worth {
            break;
        }
        player.bridge.call("ToInventory", &[json!(thing.item), json!(host), json!(thing.amount.max(1)), json!(0), json!(0)])?;
        (taken, sum) = (taken + 1, sum + gold * thing.amount.max(1));
    }
    if taken > 0 {
        log_info!(LOG, "{taken} things nobody wears are taken out of the camp's chest, worth {sum} gold");
    }
    Ok(taken)
}

/// The things of `chest` that are `wanted`, each with what one of it is worth in gold (those worth something).
fn priced(player: &mut Player, chest: &str, wanted: fn(&Thing) -> bool) -> Result<Vec<(i64, Thing)>, BridgeError> {
    let weights = weights(player);
    let lying: Vec<Thing> = things(player, &weights, chest)?.into_iter().filter(wanted).collect();
    let asks: Vec<Value> = lying.iter().map(|t| json!({ "query": "ItemGetGoldValue", "args": [t.item, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    Ok(answers.iter().map(|a| a.pointer("/args/1").and_then(Value::as_i64).unwrap_or(0)).zip(lying).filter(|(gold, _)| *gold > 0).collect())
}

/// How many things are taken to market at most, and what a stack of them is worth at the least, in gold. (Of 260 things worth 3,965 gold in the chest eight were worth forty and more: the rest,
/// plain arms and armour of ten to thirty gold each, was never sold at all; "be as rich as possible", the user, 2026-12-29.)
const MARKET: (usize, i64) = (44, 10);

/// Which of the things of a chest go to market, each told by what it is worth in all and what it weighs: as many as `room` kilograms hold, what brings the most gold for its weight first.
fn worth_carrying(lying: &[(i64, f64)], mut room: f64) -> Vec<usize> {
    let dense = |i: &usize| lying[*i].0 as f64 / lying[*i].1.max(0.01);
    let mut order: Vec<usize> = (0..lying.len()).filter(|i| lying[*i].0 >= MARKET.1).collect();
    order.sort_by(|a, b| dense(b).total_cmp(&dense(a)));
    order.retain(|i| {
        let fits = lying[*i].1 <= room;
        room -= if fits { lying[*i].1 } else { 0.0 };
        fits
    });
    order.truncate(MARKET.0);
    order
}

/// By the open `chest` of the camp, takes into `host`'s pack what the next traders are to buy, as much of it as `host` carries without being laden: how many things. (What the party has
/// no use for was laid in the chest night after night before any trader saw it: 96,000 gold's worth lay there while the party went up to Gortash with a thousand in its purse and three
/// small potions, and lost to him twice, 2026-12-26.) What finds no buyer is laid in again the next night.
pub(crate) fn to_market(player: &mut Player, host: &str, chest: &str) -> Result<usize, BridgeError> {
    let weights = weights(player);
    let room = unladen(player, host)? - carried(player, &weights, host)?;
    let lying = priced(player, chest, Thing::for_market)?;
    let told: Vec<(i64, f64)> = lying.iter().map(|(gold, thing)| (gold * thing.amount.max(1), thing.load())).collect();
    let chosen = worth_carrying(&told, room);
    player.pack.market.clear();
    for &i in &chosen {
        let thing = &lying[i].1;
        player.bridge.call("ToInventory", &[json!(thing.item), json!(host), json!(thing.amount.max(1)), json!(0), json!(0)])?;
        player.pack.market.insert(guid(&thing.item).to_string());
    }
    let sum = |of: &[usize]| of.iter().fold((0, 0.0), |(gold, load), &i| (gold + told[i].0, load + told[i].1));
    let (all, (gold, load)) = (told.iter().map(|(gold, _)| gold).sum::<i64>(), sum(&chosen));
    log_info!(LOG, "{} things worth {gold} gold ({load:.0} kg) go to market out of the camp's chest, of {} worth {all} ({host} has room for {room:.0} kg)", chosen.len(), lying.len());
    Ok(chosen.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_brings_the_most_gold_for_its_weight_goes_to_market() {
        let lying = [(400, 29.0), (300, 0.1), (8, 0.01), (250, 2.0), (600, 27.0)];
        assert_eq!(worth_carrying(&lying, 30.0), [1, 3, 4], "the gem, the sword and one plate; not the trifle, nor the plate there is no room for");
        assert!(worth_carrying(&lying, 0.0).is_empty(), "nothing for one who carries all it can");
        let ring = Thing { wearable: true, rarity: "Uncommon".into(), item: "MAG_Ring_0e2b1c0f-0000-0000-0000-000000000000".into(), ..Thing::default() };
        assert!(ring.for_market() && !ring.sellable(), "a small magic thing out of the chest only");
        assert!(!Thing { rarity: "VeryRare".into(), ..ring.clone() }.for_market() && !Thing { worn: true, ..ring.clone() }.for_market());
    }
}
