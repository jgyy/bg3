//! Shopping for the fights: healing potions, and the kit a hard fight takes from the packs (potions of speed, scrolls, elixirs,
//! coatings, grenades). Only what the fight code uses is bought ([`crate::play::combat::kit::shopping`]), the most telling of it first,
//! and gold is kept back for the camp's food and for raising the fallen.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{passing_by, pick, story, verdicts_mut, waypoint, Picked, Stage, Want, Ware, LOG};
use crate::bridge::osi::guid;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::kit::shopping;
use crate::play::{Player, Step};

/// How many healing potions the party keeps for each of its members (a barbarian at death's door, its last potion drunk,
/// was kept standing by healing words of ten hit points a round, the party's gold unspent).
const POTIONS_EACH: i64 = 2;
/// The same with a full purse: a hard fight of the last act empties a belt of two in a round or two.
const POTIONS_EACH_RICH: i64 = 4;
/// The gold that is a full purse.
const RICH: i64 = 3_000;
/// The least gold the party goes for potions with (the camp's food comes first: it buys them with what is over).
const POTION_PURSE: i64 = 500;
/// The most one potion may be worth to be bought (the plain and the greater; the dearer ones are for the luck of the loot).
const POTION_DEAREST: i64 = 150;

/// The gold kept back from buying a fight's kit.
pub(super) const KEPT_BACK: i64 = 1_200;
/// The most one piece of a fight's kit may be worth to be bought.
const KIT_DEAREST: i64 = 900;
/// How long what the party holds of a fight's kit is taken to be as counted.
const HELD_AGE: Duration = Duration::from_secs(120);
/// How long after one journey for a fight's needs the party makes another (a trader passed by is bought from at any time).
const TRIP_EVERY: Duration = Duration::from_secs(40 * 60);

/// What the party holds of a fight's kit.
#[derive(Debug, Clone, Default)]
pub(super) struct Held {
    /// how many of each, in the order of the shopping list
    each: Vec<i64>,
    /// when they were counted
    at: Option<Instant>,
    /// when a journey for a fight's needs was last begun
    trip: Option<Instant>,
}

impl Held {
    /// How many of the `i`th of the list are lacking.
    fn lacking(&self, i: usize) -> bool {
        shopping().get(i).is_some_and(|(_, keep)| self.each.get(i).copied().unwrap_or(0) < *keep)
    }

    /// The place among the wares of the one to buy for a fight (the first of the list the party lacks), and its worth.
    pub(super) fn choose(&self, wares: &[Ware]) -> Option<(usize, i64)> {
        let fit = wares.iter().enumerate().filter(|(_, w)| w.worth > 0 && w.worth <= KIT_DEAREST).filter_map(|(i, w)| w.kit.filter(|k| self.lacking(*k)).map(|k| (k, w.worth, i)));
        fit.min().map(|(_, worth, i)| (i, worth))
    }
}

/// The place of `template` in the shopping list.
pub(super) fn place(template: &str) -> Option<usize> {
    shopping().iter().position(|(t, _)| template.ends_with(guid(t)))
}

/// Whether `price` may be paid for a fight's kit out of `purse`.
pub(super) fn affordable(price: i64, purse: i64) -> bool {
    price + KEPT_BACK <= purse
}

/// How many things of a fight's kit the party holds in all, counted afresh when they were counted long ago (or where `anew`).
pub(super) fn count(player: &mut Player, anew: bool) -> Result<i64, BridgeError> {
    if anew || player.trade.held.at.is_none_or(|at| at.elapsed() >= HELD_AGE) {
        let members = story::party(player)?;
        let list = shopping();
        let asks: Vec<Value> = list.iter().flat_map(|(t, _)| members.iter().map(move |m| json!({ "query": "TemplateIsInInventory", "args": [t, m, null] }))).collect();
        let answers = player.bridge.batch(&asks)?;
        let many: Vec<i64> = answers.iter().map(|a| a.pointer("/args/2").and_then(Value::as_i64).unwrap_or(0).max(0)).collect();
        player.trade.held.each = many.chunks(members.len().max(1)).map(|c| c.iter().sum()).collect();
        player.trade.held.at = Some(Instant::now());
    }
    Ok(player.trade.held.each.iter().sum())
}

/// Whether more of what the trade under way is for is to be bought, with so much of it in hand and such a purse.
pub(super) fn more(player: &mut Player, have: i64, purse: i64) -> Result<bool, BridgeError> {
    Ok(match player.trade.want {
        Want::Potions => have < potions_wanted(story::party(player)?.len(), purse) && purse >= POTION_PURSE,
        _ => purse > KEPT_BACK,
    })
}

/// The place among the wares of the healing potion to buy (the best one not too dear), and its worth.
pub(super) fn choose_potion(wares: &[Ware]) -> Option<(usize, i64)> {
    wares.iter().enumerate().filter(|(_, w)| w.potion && w.worth > 0 && w.worth <= POTION_DEAREST).max_by(|a, b| a.1.worth.cmp(&b.1.worth).then(b.0.cmp(&a.0))).map(|(i, w)| (i, w.worth))
}

/// The healing potions in the party's packs: how many of each kind each member carries, by the game's own count (a pack
/// may hold several stacks of a kind, and counted by the first of them a potion bought never seemed to come).
pub(super) fn potions(player: &mut Player) -> Result<i64, BridgeError> {
    let members = story::party(player)?;
    let asks: Vec<Value> = members.iter().flat_map(|m| crate::play::combat::tactics::POTIONS.iter().map(move |p| json!({ "query": "TemplateIsInInventory", "args": [p, m, null] }))).collect();
    if asks.is_empty() {
        return Ok(0);
    }
    Ok(player.bridge.batch(&asks)?.iter().map(|a| a.pointer("/args/2").and_then(Value::as_i64).unwrap_or(0).max(0)).sum())
}

/// How many healing potions a party of so many with such a purse means to carry.
pub(super) fn potions_wanted(members: usize, purse: i64) -> i64 {
    members as i64 * if purse >= RICH { POTIONS_EACH_RICH } else { POTIONS_EACH }
}

/// With the camp's food in hand: goes for healing potions when the packs hold too few of them, then for a fight's kit, where the purse
/// allows: at a trader passed by, or about when the party is free to go; the step, or None.
pub(super) fn errand(player: &mut Player, host: &str, region: &str, purse: i64, free: bool) -> Result<Option<Step>, BridgeError> {
    if purse < POTION_PURSE {
        return Ok(None);
    }
    let (have, wanted) = (potions(player)?, potions_wanted(story::party(player)?.len(), purse));
    if have < wanted {
        if let Some(step) = go(player, host, region, free, Want::Potions, 2 * have < wanted)? {
            log_info!(LOG, "the party carries {have} healing potions (it keeps {wanted}) and has {purse} gold");
            return Ok(Some(step));
        }
    }
    if purse <= KEPT_BACK {
        return Ok(None);
    }
    let have = count(player, false)?;
    let step = go(player, host, region, free, Want::Kit, purse >= RICH)?;
    if step.is_some() {
        log_info!(LOG, "the party carries {have} things for a hard fight and has {purse} gold");
    }
    Ok(step)
}

/// Sets out to a trader who sells what is wanted: one passed by, one a walk away when the party is free to go, and where it is `pressing`
/// one a journey by the map away, once in a while; the step, or None.
fn go(player: &mut Player, host: &str, region: &str, free: bool, want: Want, pressing: bool) -> Result<Option<Step>, BridgeError> {
    player.trade.want = want;
    let Some(Picked { trader, place, at }) = pick(player, host, region)? else { return Ok(None) };
    let passing = player.bridge.position(host)?.is_some_and(|here| passing_by(here, at));
    if !(free || passing) {
        return Ok(None);
    }
    let rested = player.trade.held.trip.is_none_or(|t| t.elapsed() >= TRIP_EVERY);
    if !passing && !(pressing && rested) {
        return Ok(None);
    }
    let place = match place {
        Some(place) => Some(place),
        None => match waypoint::reach(player, host, &trader, true)? {
            waypoint::Reach::Nowhere => {
                verdicts_mut(&mut player.trade, want).insert(trader, (Instant::now(), false));
                return Ok(None);
            }
            waypoint::Reach::Travel(place) => Some(place),
            waypoint::Reach::Walk => None,
        },
    };
    if !passing {
        player.trade.held.trip = Some(Instant::now());
    }
    log_info!(LOG, "to {trader} for {}", want.name());
    player.trade.with = Some(trader.clone());
    player.trade.place = place;
    player.trade.stage = Stage::Going(Instant::now());
    Ok(Some(Step::Acted(format!("going to {trader} for {}", want.name()))))
}

#[cfg(test)]
mod tests {
    use super::super::choose_for;
    use super::*;

    #[test]
    fn the_potion_bought_is_the_best_not_too_dear() {
        let plain = Ware { supply: 0, worth: 50, potion: true, kit: None, stack: 1 };
        let greater = Ware { supply: 0, worth: 100, potion: true, kit: None, stack: 1 };
        let superior = Ware { supply: 0, worth: 400, potion: true, kit: None, stack: 1 };
        let pack = Ware { supply: 40, worth: 40, potion: false, kit: None, stack: 1 };
        assert_eq!(choose_potion(&[pack, plain, greater, superior]), Some((2, 100)));
        assert_eq!(choose_potion(&[pack, superior]), None, "none at a price for the luck of the loot");
        assert_eq!(choose_for(Want::Supplies, &[plain, pack], &Held::default()), Some((1, 40)));
        assert_eq!((potions_wanted(4, 900), potions_wanted(4, 7_979)), (8, 16));
    }

    #[test]
    fn the_first_of_the_list_the_party_lacks_is_bought() {
        let ware = |k: usize, worth: i64| Ware { supply: 0, worth, potion: false, kit: Some(k), stack: 1 };
        let mut held = Held { each: vec![0; shopping().len()], ..Held::default() };
        assert_eq!(held.choose(&[ware(5, 40), ware(0, 300), ware(0, 200)]), Some((2, 200)), "the cheaper of two alike");
        held.each[0] = 99;
        assert_eq!(held.choose(&[ware(5, 40), ware(0, 300)]), Some((0, 40)), "enough of the first");
        assert_eq!(held.choose(&[ware(5, KIT_DEAREST + 1)]), None, "too dear");
        assert!(affordable(500, 1_700) && !affordable(501, 1_700));
    }

    #[test]
    fn the_shopping_list_names_each_thing_once() {
        let list = shopping();
        for (i, (template, keep)) in list.iter().enumerate() {
            assert!(*keep > 0 && guid(template).len() == 36, "{template}");
            assert_eq!(place(template), Some(i), "{template}");
        }
    }
}
