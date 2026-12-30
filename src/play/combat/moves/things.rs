//! What breaks a thing: of the spells the party can cast at it from afar, the one that takes most off it by the game's data. (Two casts of frost, two of a fire bolt with the wall between and
//! two of a cleric's radiance went at the wine barrel before the burning inn, wood that fire, force and a mace hurt twice over, radiance by half and a rapier not at all: "find skills that can
//! actually damage the wine barrel", the user, 2026-12-26.)

use super::super::budget::{self, Cost};
use super::super::odds::sums;
use super::super::tactics::{CANTRIPS, SLOT_SPELLS};
use super::{book, odds};
use crate::bridge::osi::flat_distance;
use crate::bridge::BridgeError;
use crate::play::Player;

/// A spell to be cast at a thing.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Breaker {
    /// who casts it
    pub(crate) by: String,
    /// the spell, by its own name
    pub(crate) spell: &'static str,
    /// the spell as it is ordered, from the slot it takes
    pub(crate) order: String,
    /// what it costs
    pub(crate) paid: Cost,
    /// what a cast of it takes off the thing on the whole
    pub(crate) does: f64,
}

/// The best of `found`: the one that does the most, a slot being spent only in `haste` or where nothing that is free does anything.
fn best(found: Vec<Breaker>, haste: bool) -> Option<Breaker> {
    let free = found.iter().any(|b| b.paid.slot.is_none());
    found.into_iter().filter(|b| haste || !free || b.paid.slot.is_none()).max_by(|a, b| a.does.total_cmp(&b.does))
}

/// The spell of one of `casters` that does the most to the thing `obj`, of those not `left_off` for doing nothing to it; from a slot too where the party is in `haste`, or where nothing else harms it.
pub(crate) fn breaker(player: &mut Player, casters: &[String], obj: &str, haste: bool, left_off: impl Fn(&Player, &str) -> bool) -> Result<Option<Breaker>, BridgeError> {
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    let has = player.bridge.hitpoints(obj)?.unwrap_or(1).max(1) as f64;
    sums::thing(player, obj)?;
    let mut found = Vec::new();
    for by in casters {
        sums::ready(player, by, &[])?;
        for (spell, keep) in SLOT_SPELLS.into_iter().chain(CANTRIPS.map(|spell| (spell, 0.0))) {
            let Some(skill) = book().find(|m| m.spell == spell) else { continue };
            let odds = odds(player, by, skill, obj, false);
            let does = odds.lands * (skill.hurt * odds.takes).min(has);
            if does <= 0.0 || left_off(player, spell) || !player.bridge.has_spell(by, spell)? {
                continue;
            }
            let cost = player.combat.costs.of(spell);
            let Some(paid) = budget::payable(player, by, spell, &cost, keep)? else { continue };
            let order = player.combat.costs.ordered(spell, paid.slot);
            if !left_off(player, &order) {
                found.push(Breaker { by: by.clone(), spell, order, paid, does });
            }
        }
    }
    Ok(best(found, haste))
}

/// How one of the party sets about breaking a thing.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Way {
    /// a blow of the weapon in hand
    Hand,
    /// a shot
    Shot,
    /// a spell
    Spell(Breaker),
}

/// How `by`, who stands `beside` the thing `obj` or not and `sees` it or not, does the most to it for nothing, and how much; None where it has no way to harm it. (The game's own order to attack
/// takes the bow, from beside a door too: a sword that does twenty to its wood stayed in hand while the shots did two or three each and the inn burnt about the party, "character just standing
/// there taking fire damage", the user, 2026-12-26.)
pub(crate) fn way(player: &mut Player, by: &str, obj: &str, (beside, sees): (bool, bool), left_off: impl Fn(&Player, &str) -> bool) -> Result<Option<(Way, f64)>, BridgeError> {
    let mut ways = Vec::new();
    if sees {
        ways.extend(breaker(player, &[by.to_string()], obj, false, left_off)?.filter(|b| b.paid.slot.is_none()).map(|b| {
            let does = b.does;
            (Way::Spell(b), does)
        }));
    }
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    sums::thing(player, obj)?;
    sums::ready(player, by, &[])?;
    let (arms, sheet, has) = (player.combat.sums.arms(by), player.combat.sums.sheet(obj), player.bridge.hitpoints(obj)?.unwrap_or(1).max(1));
    if beside {
        ways.push((Way::Hand, arms.hand.lands(&sheet, false, false) * arms.hand.blow(&sheet).min(has as f64)));
    }
    if let Some(shot) = arms.shot.as_ref().filter(|_| sees && !beside) {
        ways.push((Way::Shot, shot.does(&sheet, has, false)));
    }
    Ok(ways.into_iter().filter(|(_, does)| *does > 0.0).max_by(|a, b| a.1.total_cmp(&b.1)))
}

/// What a thing bears that is whole again at each turn it has, every few seconds out of a fight as well: the hag's mushrooms. (Broken within one of them or never: sixteen fire bolts, one after
/// another, went at two of the three, each healed in between, 2026-12-30.)
const MENDS: &str = "LOW_HAG_MUSHROOM_HEALINGPEARL";
/// The spells that do most to such a thing, each with the least slot it takes and what a level more adds to it, as a share of what it does from that one.
const GRAND: [(&str, i64, f64); 3] = [("Projectile_ScorchingRay", 2, 1.0 / 3.0), ("Projectile_GuidingBolt", 1, 0.25), ("Projectile_MagicMissile", 1, 1.0 / 3.0)];
/// The slot they are cast from.
const GRAND_SLOT: i64 = 3;

/// Whether the thing `obj` is whole again a few seconds after it was struck.
pub(crate) fn mends(player: &Player, obj: &str) -> Result<bool, BridgeError> {
    Ok(obj.contains("Shroom") && player.bridge.has_status(obj, MENDS)?)
}

/// What `by` has that does the most at once to the thing `obj`, slot or none; None where nothing harms it.
pub(crate) fn grandest(player: &mut Player, by: &str, obj: &str) -> Result<Option<Breaker>, BridgeError> {
    let mut best = breaker(player, &[by.to_string()], obj, true, |_, _| false)?;
    for (spell, least, more) in GRAND {
        let Some(skill) = book().find(|m| m.spell == spell) else { continue };
        if !player.bridge.has_spell(by, spell)? {
            continue;
        }
        let asked = Cost { slot: Some(GRAND_SLOT), ..player.combat.costs.of(spell) };
        let Some(paid) = budget::payable(player, by, spell, &asked, 0.0)? else { continue };
        let odds = odds(player, by, skill, obj, false);
        let levels = (paid.slot.unwrap_or(GRAND_SLOT) - least).max(0) as f64;
        let does = odds.lands * skill.hurt * odds.takes * (1.0 + more * levels);
        if best.as_ref().is_none_or(|b| b.does < does) {
            let order = player.combat.costs.ordered(spell, paid.slot);
            best = Some(Breaker { by: by.to_string(), spell, order, paid, does });
        }
    }
    Ok(best.filter(|b| b.does > 0.0))
}

/// How `by` does the most at once to the thing `obj`, which mends itself, a slot spent on it or not; as [`way`] else.
pub(crate) fn all_out(player: &mut Player, by: &str, obj: &str, (beside, sees): (bool, bool)) -> Result<Option<(Way, f64)>, BridgeError> {
    let plain = way(player, by, obj, (beside, sees), |_, _| false)?;
    let grand = if sees { grandest(player, by, obj)? } else { None };
    Ok(match (plain, grand) {
        (Some((way, does)), Some(grand)) if does >= grand.does => Some((way, does)),
        (_, Some(grand)) => {
            let does = grand.does;
            Some((Way::Spell(grand), does))
        }
        (plain, None) => plain,
    })
}

/// The spells tried at a thing that no light blow harms: each strikes with all it does at once. (Not the three rays of fire, nor the darts: each of them is a light blow of its own.)
const HEAVY: [&str; 11] = [
    "Projectile_WitchBolt",
    "Projectile_ChromaticOrb_Lightning",
    "Projectile_ChromaticOrb_Thunder",
    "Projectile_GuidingBolt",
    "Target_Shatter",
    "Target_InflictWounds",
    "Target_SacredFlame",
    "Projectile_RayOfFrost",
    "Projectile_FireBolt",
    "Target_TollTheDead",
    "Projectile_AcidSplash",
];
/// How far to each side of its mean a blow's hurt goes, as a share of it.
const SWING: f64 = 0.75;
/// What a spell slot's level is worth beside the hurt it does to a thing.
const SLOT_WORTH: f64 = 1.5;

/// How often a blow that does `mean` on the whole does `least` or more.
fn reaches(mean: f64, least: f64) -> f64 {
    if mean <= 0.0 {
        return 0.0;
    }
    ((mean * (1.0 + SWING) - least) / (2.0 * SWING * mean)).clamp(0.0, 1.0)
}

/// The one of [`HEAVY`] that bursts, and how near the thing it takes in whoever stands by, in metres.
const BURST: (&str, f64) = ("Target_Shatter", 5.0);

/// Whether one of the party stands where a burst at the thing `obj` would take them in.
fn party_by(player: &mut Player, obj: &str) -> Result<bool, BridgeError> {
    let Some(at) = player.bridge.position(obj)? else { return Ok(false) };
    let members = crate::play::story::party(player)?;
    let members: Vec<&str> = members.iter().map(String::as_str).collect();
    Ok(player.bridge.positions(&members)?.into_iter().flatten().any(|p| flat_distance(p, at) <= BURST.1 && (p[1] - at[1]).abs() <= BURST.1))
}

/// How `by`, who stands `beside` the thing `obj` or not and `sees` it or not, best harms it where a blow under `least` does nothing to it, from a slot too, and how much that does on the whole;
/// None where nothing it has comes through. (The Arcane Tower's turret, eleven hit points behind such a guard, was struck three times over by all five with swords, a dagger and a staff that
/// did nothing to it, while it shot at them; Gale stood by with lightning, which harms it twice over, 2026-12-28.)
pub(crate) fn through(player: &mut Player, by: &str, obj: &str, (beside, sees): (bool, bool), least: f64) -> Result<Option<(Way, f64)>, BridgeError> {
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    sums::thing(player, obj)?;
    sums::ready(player, by, &[])?;
    let has = player.bridge.hitpoints(obj)?.unwrap_or(1).max(1) as f64;
    let mut ways = Vec::new();
    // (What bursts is for a thing none of the party stands by: the rusted statue of the creche took a shatter of Wyll's with Lae'zel and Astarion beside it, 25 points of harm to the two of them
    // to loosen it, 2026-12-30.)
    let crowded = party_by(player, obj)?;
    for spell in HEAVY.into_iter().filter(|spell| sees && !(crowded && *spell == BURST.0)) {
        let Some(skill) = book().find(|m| m.spell == spell) else { continue };
        let odds = odds(player, by, skill, obj, false);
        let does = odds.lands * reaches(skill.hurt * odds.takes, least) * (skill.hurt * odds.takes).min(has);
        if does <= 0.0 || !player.bridge.has_spell(by, spell)? {
            continue;
        }
        let cost = player.combat.costs.of(spell);
        let Some(paid) = budget::payable(player, by, spell, &cost, 0.0)? else { continue };
        let order = player.combat.costs.ordered(spell, paid.slot);
        let price = SLOT_WORTH * paid.slot.unwrap_or(0) as f64;
        ways.push((Way::Spell(Breaker { by: by.to_string(), spell, order, paid, does }), does, does - price));
    }
    let (arms, sheet) = (player.combat.sums.arms(by), player.combat.sums.sheet(obj));
    if beside {
        let blow = arms.hand.blow(&sheet);
        let does = arms.hand.lands(&sheet, false, false) * reaches(blow, least) * blow.min(has);
        ways.push((Way::Hand, does, does));
    }
    if let Some(shot) = arms.shot.as_ref().filter(|_| sees && !beside) {
        let blow = shot.blow(&sheet);
        let does = shot.lands(&sheet, true, false) * reaches(blow, least) * blow.min(has);
        ways.push((Way::Shot, does, does));
    }
    Ok(ways.into_iter().filter(|(_, does, _)| *does > 0.0).max_by(|a, b| a.2.total_cmp(&b.2)).map(|(way, does, _)| (way, does)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_light_blow_never_comes_through_and_a_heavy_one_mostly_does() {
        assert_eq!(reaches(5.25, 10.0), 0.0, "a greatsword the turret takes by half");
        assert_eq!(reaches(0.0, 10.0), 0.0);
        assert!((0.5..0.8).contains(&reaches(13.0, 10.0)), "a witch's bolt, taken twice over");
        assert_eq!(reaches(60.0, 10.0), 1.0);
    }

    #[test]
    fn a_slot_is_spent_on_a_thing_in_haste_or_where_nothing_free_harms_it() {
        let spell = |spell: &'static str, slot: Option<i64>, does: f64| Breaker { by: "Gale".into(), spell, order: spell.into(), paid: Cost { slot, ..Cost::action() }, does };
        let (bolt, frost, ray) = (spell("Projectile_FireBolt", None, 8.8), spell("Projectile_RayOfFrost", None, 3.6), spell("Projectile_ScorchingRay", Some(2), 28.0));
        assert_eq!(best(vec![frost.clone(), bolt.clone(), ray.clone()], false), Some(bolt));
        assert_eq!(best(vec![frost, ray.clone()], true), Some(ray.clone()), "the inn burns");
        assert_eq!(best(vec![ray.clone()], false), Some(ray), "nothing free harms it");
    }
}
