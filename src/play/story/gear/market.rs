//! What of a trader's wares would serve one of the party better than what it wears or holds, and is worth its gold.

use std::collections::{BTreeSet, HashMap};

use serde_json::{json, Value};

use super::{
    armours_known, foresee_slots, gifts_known, int, modifier, numbers, same, stat_names, text, walkthrough, weapons_known, wearable_by_name, BODY, GIFT_ARMOUR, HANDS, HOST_FIRST, MAIN_HAND,
    RANGED_HAND, WORN,
};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::tactics::caster;
use crate::play::Player;

/// The slot of body armour, as the game numbers it.
const BODY_SLOT: i64 = 1;
/// How much a point of armour class counts beside a point of a blow.
const CLASS: f64 = 2.0;
/// The least a thing has to bring, over what is worn in its place, to be bought.
const LEAST: f64 = 1.5;
/// How much gold a point is paid with at the most, at the least...
const GOLD_A_POINT: f64 = 500.0;
/// ... and the share of the purse that may go for one, where that is more (gold is worth nothing once the story is over).
const SHARE_A_POINT: f64 = 0.1;

/// Something worth buying.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::play) struct Buy {
    /// its place among the wares
    pub(in crate::play) ware: usize,
    /// for whom
    pub(in crate::play) member: String,
    /// for which place, by the game's number for it
    pub(in crate::play) slot: i64,
}

/// How much is gained for the gold by what brings `gain` and is worth `worth`, with so much `gold` to spend: None where it is not worth
/// buying.
fn bargain(gain: f64, worth: i64, gold: i64) -> Option<f64> {
    (gain >= LEAST && worth > 0).then(|| gain - worth as f64 / GOLD_A_POINT.max(SHARE_A_POINT * gold as f64)).filter(|left| *left > 0.0)
}

/// The best buy among `wares` (each with its worth in gold; 0: not to be had) for one of the party, with so much gold to spend, leaving
/// out the places already bought for (`dressed`); None when nothing there is worth its gold.
pub(in crate::play) fn best(player: &mut Player, host: &str, wares: &[(&str, i64)], gold: i64, dressed: &BTreeSet<(String, i64)>) -> Result<Option<Buy>, BridgeError> {
    let open: Vec<(usize, String, i64)> = wares
        .iter()
        .enumerate()
        .filter(|(_, (item, worth))| *worth > 0 && *worth <= gold && wearable_by_name(item) && !walkthrough::needed(item))
        .map(|(i, (item, w))| (i, item.to_string(), *w))
        .collect();
    let items: Vec<String> = open.iter().map(|(_, item, _)| item.clone()).collect();
    let (stats, slots, wearable) = (stat_names(player, &items)?, numbers(player, "GetEquipmentSlotForItem", &items)?, numbers(player, "IsEquipable", &items)?);
    let (weapons, gifts, armours) = (weapons_known(player), gifts_known(player), armours_known(player));
    let brings = |stat: &str, caster: bool| gifts.get(stat).map_or(0.0, |gift| gift.to(caster));
    let members = crate::play::story::party(player)?;
    foresee_slots(player, &members)?;
    let mut found: Vec<(f64, f64, usize, String, i64)> = Vec::new();
    for member in &members {
        let casts = caster(member);
        let worn = |name: &str| -> Result<Option<String>, BridgeError> {
            let Some(item) = text(player, "GetEquippedItem", &[json!(member), json!(name), Value::Null], 2)? else { return Ok(None) };
            Ok(Some(stat_names(player, std::slice::from_ref(&item))?.pop().flatten().unwrap_or_default()))
        };
        // What each place brings as it is now.
        let mut now: HashMap<i64, f64> = HashMap::new();
        for (slot, names) in WORN {
            let mut least = f64::MAX;
            for name in names {
                least = least.min(worn(name)?.map_or(0.0, |stat| brings(&stat, casts)));
            }
            now.insert(slot, least);
        }
        let free = worn(HANDS.2)?.is_none();
        for (slot, name, free) in [(MAIN_HAND, HANDS.0, free), (RANGED_HAND, HANDS.1, true)] {
            now.insert(slot, worn(name)?.and_then(|stat| weapons.get(&stat).and_then(|w| w.with(gifts.get(&stat)).serves(free, casts))).unwrap_or(0.0));
        }
        let dexterity = modifier(player, member, "Dexterity")?;
        let barbarian = int(player, "HasPassive", &[json!(member), json!("UnarmouredDefence_Barbarian"), Value::Null], 2)? == Some(1);
        let unarmoured = if barbarian { modifier(player, member, "Constitution")?.max(0) } else { 0 };
        let dressed_in = |stat: &str| armours.get(stat).map(|a| a.worn(dexterity, unarmoured) as f64 + GIFT_ARMOUR * brings(stat, casts));
        now.insert(BODY_SLOT, worn(BODY)?.and_then(|stat| dressed_in(&stat)).unwrap_or((10 + dexterity + unarmoured) as f64));
        for (k, (ware, _, worth)) in open.iter().enumerate() {
            let (Some(stat), Some(slot)) = (&stats[k], slots[k]) else { continue };
            let Some(before) = now.get(&slot).filter(|_| wearable[k] == Some(1) && !dressed.contains(&(member.clone(), slot))) else { continue };
            let after = match slot {
                MAIN_HAND | RANGED_HAND => weapons.get(stat).filter(|w| w.ranged == (slot == RANGED_HAND)).and_then(|w| w.with(gifts.get(stat)).serves(free || slot == RANGED_HAND, casts)),
                BODY_SLOT => dressed_in(stat),
                _ => Some(brings(stat, casts)),
            };
            let Some(after) = after else { continue };
            let gain = (after - before) * if slot == BODY_SLOT { CLASS } else { 1.0 };
            if let Some(left) = bargain(gain, *worth, gold) {
                found.push((left * if same(member, host) { HOST_FIRST } else { 1.0 }, gain, *ware, member.clone(), slot));
            }
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, gain, ware, member, slot) in found {
        let item = wares[ware].0;
        if int(player, "IsProficientWith", &[json!(member), json!(item), Value::Null], 2)? == Some(1) {
            log_info!(super::LOG, "{item} (worth {} gold) would serve {member} better by {gain:.1}", wares[ware].1);
            return Ok(Some(Buy { ware, member, slot }));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_is_bought_for_what_it_brings_not_for_its_price() {
        assert_eq!(bargain(1.0, 10, 3_000), None, "too little gained");
        assert_eq!(bargain(2.0, 1_000, 3_000), None, "too dear for it");
        assert!(bargain(2.0, 1_000, 15_000).is_some(), "not for a full purse");
        assert!(bargain(4.0, 1_000, 3_000) > bargain(4.0, 1_500, 3_000), "the cheaper of two alike");
        assert_eq!(bargain(4.0, 0, 3_000), None, "not to be had");
    }
}
