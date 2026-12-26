//! What of a trader's wares would serve one of the party better than what it wears or holds, and is worth its gold.

use std::collections::{BTreeSet, HashMap};

use serde_json::{json, Value};

use super::{
    armours_known, foresee_slots, gifts_known, int, modifier, numbers, same, stat_names, text, theirs, walkthrough, weapons_known, wearable_by_name, worth_to, BODY, GIFT_ARMOUR, HANDS, HOST_FIRST,
    MAIN_HAND, RANGED_HAND, SHIELD_HAND, WORN,
};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::tactics::caster;
use crate::play::trade::wishes;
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
/// The least a thing wished for by name has to bring over what is worn in its place: it is worth its gold wherever it is better.
const LEAST_WISHED: f64 = 0.5;
/// What sets a thing wished for by name before all that is bought for its numbers.
const WISHED: f64 = 100.0;

/// Something worth buying.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::play) struct Buy {
    /// its place among the wares
    pub(in crate::play) ware: usize,
    /// for whom
    pub(in crate::play) member: String,
    /// for which place, by the game's number for it
    pub(in crate::play) slot: i64,
    /// how much gold the purse is to hold still once it is paid for
    pub(in crate::play) keep: i64,
}

/// How much is gained for the gold by what brings `gain` and is worth `worth`, with so much `gold` to spend: None where it is not worth
/// buying.
fn bargain(gain: f64, worth: i64, gold: i64) -> Option<f64> {
    (gain >= LEAST && worth > 0).then(|| gain - worth as f64 / GOLD_A_POINT.max(SHARE_A_POINT * gold as f64)).filter(|left| *left > 0.0)
}

/// The best buy among `wares` (each with the gold it is expected to cost; 0: not to be had) for one of the party, out of a purse of so
/// much `gold` of which so much is `kept` back, leaving out the places already bought for (`dressed`); None when nothing there is worth
/// its gold. What is wished for by name ([`wishes`]) is bought for the one it is for, wherever it is better than what is worn: the most
/// wanted with the last of the purse (and nothing else, where `first`), the less wanted with what the reserve leaves, or twice the
/// reserve.
pub(in crate::play) fn best(player: &mut Player, host: &str, wares: &[(&str, i64)], (gold, kept): (i64, i64), first: bool, dressed: &BTreeSet<(String, i64)>) -> Result<Option<Buy>, BridgeError> {
    let open: Vec<(usize, String, i64)> = wares
        .iter()
        .enumerate()
        .filter(|(_, (item, worth))| *worth > 0 && *worth <= gold && wearable_by_name(item) && !walkthrough::needed(item))
        .map(|(i, (item, w))| (i, item.to_string(), *w))
        .collect();
    let items: Vec<String> = open.iter().map(|(_, item, _)| item.clone()).collect();
    let (stats, slots, wearable) = (stat_names(player, &items)?, numbers(player, "GetEquipmentSlotForItem", &items)?, numbers(player, "IsEquipable", &items)?);
    let (weapons, gifts, armours) = (weapons_known(player), gifts_known(player), armours_known(player));
    let (members, land) = (super::bare::dressed(player)?, player.state.level.clone().unwrap_or_default());
    foresee_slots(player, &members)?;
    let mut found: Vec<(f64, f64, Option<&'static str>, Buy)> = Vec::new();
    for member in &members {
        let casts = caster(member);
        let brings = |stat: &str| worth_to(&gifts, stat, member, &members);
        let worn = |name: &str| -> Result<Option<String>, BridgeError> {
            let Some(item) = text(player, "GetEquippedItem", &[json!(member), json!(name), Value::Null], 2)? else { return Ok(None) };
            Ok(Some(stat_names(player, std::slice::from_ref(&item))?.pop().flatten().unwrap_or_default()))
        };
        // What each place brings as it is now.
        let mut now: HashMap<i64, f64> = HashMap::new();
        for (slot, names) in WORN {
            let mut least = f64::MAX;
            for name in names {
                least = least.min(worn(name)?.map_or(0.0, |stat| brings(&stat)));
            }
            now.insert(slot, least);
        }
        let (struck_with, shield) = (worn(HANDS.0)?, worn(HANDS.2)?);
        let dexterity = modifier(player, member, "Dexterity")?;
        let able = (modifier(player, member, "Strength")?, dexterity);
        let free = shield.is_none();
        for (slot, held, free) in [(MAIN_HAND, struck_with.clone(), free), (RANGED_HAND, worn(HANDS.1)?, true)] {
            now.insert(slot, held.and_then(|stat| weapons.get(&stat).and_then(|w| w.of(&stat, &gifts, &members).serves_to(member, able, free))).unwrap_or(0.0));
        }
        // (A shield for the arm of one who casts from the back with a weapon for one hand, as it is worn: see `wear`.)
        if casts && struck_with.is_none_or(|stat| weapons.get(&stat).is_some_and(|w| !w.two_handed)) {
            now.insert(SHIELD_HAND, shield.map_or(0.0, |stat| brings(&stat)));
        }
        let barbarian = int(player, "HasPassive", &[json!(member), json!("UnarmouredDefence_Barbarian"), Value::Null], 2)? == Some(1);
        let unarmoured = if barbarian { modifier(player, member, "Constitution")?.max(0) } else { 0 };
        let dressed_in = |stat: &str| armours.get(stat).map(|a| a.worn(dexterity, unarmoured) as f64 + GIFT_ARMOUR * brings(stat));
        now.insert(BODY_SLOT, worn(BODY)?.and_then(|stat| dressed_in(&stat)).unwrap_or((10 + dexterity + unarmoured) as f64));
        for (k, (ware, _, worth)) in open.iter().enumerate() {
            let (Some(stat), Some(slot)) = (&stats[k], slots[k]) else { continue };
            let wish = wishes::wish(stat).filter(|w| same(w.who, member));
            let keep = reserve(wish.map(|w| w.rank), kept);
            // (Nor is anything bought for its numbers for a place that something wished for by name is to fill.)
            if !theirs(stat, member, &members) || (first && keep > 0) || worth + keep > gold || (wish.is_none() && wishes::spoken_for(&land, member, slot)) {
                continue;
            }
            let Some(before) = now.get(&slot).filter(|_| wearable[k] == Some(1) && !dressed.contains(&(member.clone(), slot))) else { continue };
            let after = match slot {
                MAIN_HAND | RANGED_HAND => {
                    weapons.get(stat).filter(|w| w.ranged == (slot == RANGED_HAND)).and_then(|w| w.of(stat, &gifts, &members).serves_to(member, able, free || slot == RANGED_HAND))
                }
                BODY_SLOT => dressed_in(stat),
                _ => Some(brings(stat)),
            };
            let Some(after) = after else { continue };
            let gain = (after - before) * if slot == BODY_SLOT { CLASS } else { 1.0 };
            let left = match wish {
                Some(w) => (gain >= LEAST_WISHED).then(|| WISHED * f64::from(4 - w.rank.min(3)) + gain),
                None => bargain(gain, *worth, gold).map(|left| left * if same(member, host) { HOST_FIRST } else { 1.0 }),
            };
            if let Some(left) = left {
                found.push((left, gain, wish.map(|w| w.name), Buy { ware: *ware, member: member.clone(), slot, keep }));
            }
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, gain, wished, buy) in found {
        let (item, price) = wares[buy.ware];
        if int(player, "IsProficientWith", &[json!(buy.member), json!(item), Value::Null], 2)? == Some(1) {
            let what = wished.map_or(String::new(), |name| format!("{name}, wished for by name: "));
            log_info!(super::LOG, "{item} ({what}some {price} gold, {} kept back) would serve {} better by {gain:.1}", buy.keep, buy.member);
            return Ok(Some(buy));
        }
    }
    Ok(None)
}

/// How much gold stays in the purse behind a thing wished for with this rank (None: one bought for its numbers), where a round of the
/// shops keeps back `kept`: nothing behind the most wanted, the reserve behind most, twice that behind what is only good to have.
fn reserve(rank: Option<u8>, kept: i64) -> i64 {
    match rank {
        Some(1) => 0,
        Some(2) | None => kept,
        Some(_) => 2 * kept,
    }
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

    #[test]
    fn the_most_wanted_is_paid_with_the_last_of_the_purse() {
        assert_eq!(reserve(Some(1), 300), 0);
        assert_eq!((reserve(Some(2), 300), reserve(None, 300)), (300, 300));
        assert_eq!(reserve(Some(3), 300), 600, "what is only good to have, when gold is plenty");
    }
}
