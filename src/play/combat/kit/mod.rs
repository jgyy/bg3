//! What the party carries into its fights and uses in and between them, as a player would (the alchemy brews most of
//! it: `crate::play::alchemy`). Every potion, elixir, coating and scroll the game holds has its use here, or is one the
//! party has no use for and a trader may have (see `crate::play::pack`):
//! - spell scrolls read at enemies (`scrolls`): by a fighter with no enemy in its weapon's reach, by a caster whose
//!   slots are spent;
//! - scrolls read on oneself at a hard fight, a potion of invulnerability near death, an antidote when poisoned
//!   (`wards`);
//! - elixirs, drunk out of a fight, one a member (`elixirs`);
//! - cures, the spells that last the day, the potions that give a rest's worth back, the helpers called before a hard
//!   fight (`days`);
//! - a potion of speed, drunk with the bonus action at a hard fight by one who fights with weapons: haste's second
//!   action is a second weapon attack a turn, for three turns;
//! - a weapon coating, put on with the bonus action once a fight by one who fights with weapons: a poison, but an oil
//!   against the undead (no poison takes on them);
//! - a grenade, thrown with the action by one who fights with weapons where two enemies or more stand in its burst and
//!   none of the party: its burst is cast where it lands, and it is spent, as a scroll is.
//!
//! (Healing potions are drunk by `super::tactics`, the scroll of revivify is read by `super::closing` and
//! `crate::play::story::upkeep`, the potion of animal speaking is drunk by `crate::play::talkers`.)

mod days;
mod elixirs;
mod scrolls;
mod wards;

use serde_json::json;

use super::budget::{Cooldown, Cost};
use super::tactics::{self, Bonus, Foe};
use crate::bridge::osi::guid;
use crate::bridge::BridgeError;
use crate::play::Player;

pub(crate) use days::{days, read_out, small};
pub(crate) use elixirs::elixirs;
pub(super) use scrolls::pick;
pub(super) use wards::read as ward;

/// The templates of the scrolls read in a fight, at enemies or on oneself (handed round to those who read them: see
/// `crate::play::pack`).
pub(crate) fn templates() -> Vec<&'static str> {
    let mut all = scrolls::templates();
    all.extend(wards::templates());
    all
}

/// What the party buys for its hard fights when it has the gold, the most telling first: each thing's template and how many of it the
/// party keeps. (Nothing the fights do not use is on it: a trader's shelf is full of that.)
pub(crate) fn shopping() -> &'static [(&'static str, i64)] {
    static LIST: std::sync::OnceLock<Vec<(&'static str, i64)>> = std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        // (The scroll that raises the dead before all: it is what keeps the whole company alive, and no gold goes to Withers for it.)
        let mut list = vec![(crate::play::story::upkeep::REVIVIFY_SCROLL, RAISERS), (SPEED, 4)];
        list.extend(wards::shopping());
        list.extend(scrolls::shopping());
        list.extend(elixirs::shopping());
        list.extend(GRENADES.iter().filter(|g| !g.undead).map(|g| (g.template, 3)));
        list.extend(days::shopping());
        list.extend(COATINGS[..6].iter().map(|(t, _)| (*t, 1)));
        list
    })
}

/// Takes the scroll read out of `who`'s pack.
pub(super) fn spend(player: &Player, who: &str, template: &str) -> Result<(), BridgeError> {
    player.bridge.call("TemplateRemoveFrom", &[json!(template), json!(who), json!(1)])?;
    Ok(())
}

/// How many scrolls that raise the dead the party keeps.
const RAISERS: i64 = 2;
/// The potion of speed.
pub(crate) const SPEED: &str = "CONS_Potion_Speed_ad9f3f24-d755-48b6-aa7b-c34da068209f";
/// The status a potion of speed gives (haste's, under a name of its own).
pub(super) const SPEEDY: &str = "POTION_OF_SPEED";
/// The weapon coatings, best first, and whether each is a poison (nothing to the undead): the toxins by the harm they
/// add to a blow, the poisons that take a turn from who fails against them, then the oils.
const COATINGS: [(&str, bool); 16] = [
    ("CONS_Poison_Purple_Worm_56e531e9-78e4-430b-bc98-611c1b1ccd08", true),
    ("CONS_Poison_Wyvern_eca393b0-3f8e-4862-814b-9e236a0d4129", true),
    ("CONS_Poison_Serpent_Venom_b0385b93-f525-4740-8126-471a76fa31a2", true),
    ("CONS_Poison_Crawler_Mucus_5865caed-4a5d-45b7-b365-1113334a8e7b", true),
    ("CONS_Poison_Malice_d990fefe-e0f3-46ba-915e-35aebc6c6599", true),
    ("CONS_Poison_Drow_f528a334-bdb3-4cf1-b74c-0e08942daeb1", true),
    ("CONS_Poison_Basic_28645376-e6e8-436a-8e9a-c62877fae07d", true),
    ("Solution_Toxin_Basic_8b5f7965-6cd1-42c1-8449-c6562a270ad9", true),
    ("ALCH_Solution_Oil_Combustion_bb750807-895b-468d-81e1-4378797d11ca", false),
    ("ALCH_Solution_Oil_DamageAttackBuff_955d3880-3d10-4fb5-845b-96b6b52aef9a", false),
    ("ALCH_Solution_Oil_AttackBuff_3383e241-4d1c-41ad-bc81-fc548fa9062d", false),
    ("ALCH_Solution_Oil_Frost_3e4ce3e8-fbae-4e78-9198-e4c15485a928", false),
    ("ALCH_Solution_Oil_Wizardsbane_e4f7cb7f-1cb3-411b-b078-f4ac25b750a8", false),
    ("ALCH_Solution_Oil_Bane_08789f74-3f63-4e7c-8288-b8d873542c15", false),
    ("ALCH_Solution_Oil_Reduce_01985597-fceb-47d1-93ae-9cc9928ed9e7", false),
    ("ALCH_Soultion_Oil_RemoveResistanceFire_bd118cc0-eb90-412d-8229-6749f42df5c6", false),
];
/// The templates of the weapon coatings (handed round to those who fight with weapons: see `crate::play::pack`).
pub(crate) fn coatings() -> Vec<&'static str> {
    COATINGS.iter().map(|(t, _)| *t).collect()
}

/// A grenade: its template, the spell it bursts into where it lands, the blast's radius, and whether it harms only the
/// undead (holy water).
struct Grenade {
    /// the grenade's template
    template: &'static str,
    /// the spell of its burst
    spell: &'static str,
    /// the burst's radius, in metres
    radius: f64,
    /// whether only the undead take harm of it
    undead: bool,
}

/// The grenades, best first (the smokepowder bomb's burst is no spell of its own: it is left to the barrels).
const GRENADES: [Grenade; 6] = [
    Grenade { template: "LOOT_Throwable_Spell_FrozenOrb_e4478067-bd82-4586-a68f-e03a087a494c", spell: "Projectile_FreezingSphere_Hurl_Bomb", radius: 6.0, undead: false },
    Grenade { template: "WPN_Grenade_Orthon_A_f8a1cb8d-3e40-4c33-8a92-92ee742b6439", spell: "Projectile_MineExplosion_Orthon", radius: 4.0, undead: false },
    Grenade { template: "GRN_Bomb_Orthon_29d32b36-390f-4fe8-b27b-931393d76c2a", spell: "Projectile_MineExplosion_Orthon", radius: 4.0, undead: false },
    Grenade { template: "GRN_FireFlask_A_0b1aa718-fe45-4e4c-8811-ced51c581075", spell: "Projectile_AlchemistFire", radius: 3.0, undead: false },
    Grenade { template: "GRN_AcidBottle_A_3850ec1a-d951-45b7-9363-dc82e20bd28a", spell: "Projectile_Grenade_AcidBottle", radius: 2.0, undead: false },
    Grenade { template: "GRN_HolyWaterFlask_A_b878380f-7248-4b06-83f8-2d26055497c8", spell: "Projectile_HolyWater", radius: 2.0, undead: true },
];
/// The templates of the grenades (handed round to those who fight with weapons: see `crate::play::pack`).
pub(crate) fn grenades() -> Vec<&'static str> {
    GRENADES.iter().map(|g| g.template).collect()
}
/// How far a grenade is thrown, in metres (a thrown flask's reach goes by the thrower's strength: the least of it).
const THROW: f64 = 9.0;

/// The grenade `who` throws now, the spell of its burst, its cost and the enemy it is thrown at, if any: it carries
/// one, and two enemies or more stand within its burst (the undead, for holy water) with none of the party or of those
/// standing by (a thrown flask is no spell: one in a rage throws it as well).
pub(super) fn grenade(player: &mut Player, who: &str, foes: &[Foe]) -> Result<Option<(&'static str, &'static str, Cost, String)>, BridgeError> {
    if foes.iter().filter(|e| e.seen && e.distance <= THROW + 4.0).count() < 2 {
        return Ok(None);
    }
    let carried = player.bridge.items_in_inventories(&GRENADES.iter().map(|g| (g.template, who)).collect::<Vec<_>>())?;
    for (grenade, item) in GRENADES.iter().zip(carried) {
        if item.is_none() {
            continue;
        }
        let fit: Vec<Foe> = foes.iter().filter(|e| !e.asleep && (!grenade.undead || tactics::undead(&e.name))).cloned().collect();
        if let Some(enemy) = tactics::blast_at(player, who, &fit, grenade.radius, THROW, None)? {
            let cost = Cost { action: true, range: Some(THROW), cooldown: Cooldown::None, ..Cost::default() };
            return Ok(Some((grenade.template, grenade.spell, cost, enemy)));
        }
    }
    Ok(None)
}

/// How many enemies make a fight hard (a potion of speed drunk for it).
const HARD_MANY: usize = 4;
/// How much life the enemies have together for a fight to be hard.
const HARD_LIFE: i64 = 150;
/// How much life one enemy has to make a fight hard alone.
const HARD_ONE: i64 = 90;
/// How near an enemy is for a potion of speed or a coating to be worth it now, in metres.
const KIT_NEAR: f64 = 20.0;

/// Whether a fight against `foes` is hard: many of them, much life among them, or one strong one.
fn hard(foes: &[Foe]) -> bool {
    foes.len() >= HARD_MANY || foes.iter().map(|e| e.hp).sum::<i64>() >= HARD_LIFE || foes.iter().any(|e| e.hp >= HARD_ONE)
}

/// Whether the fight against `foes` is one the party wins with what costs it nothing: not a hard one, and nobody of the party below
/// half its life. The casters then keep their spell slots and cast a cantrip: every slot spent on goblins is a night's rest, forty
/// of the camp's supplies, before the next hard fight (a cleric went into each of three with none left, 2026-12-18).
pub(super) fn easy(player: &mut Player, foes: &[Foe]) -> Result<bool, BridgeError> {
    if hard(foes) {
        return Ok(false);
    }
    for member in crate::play::story::party(player)? {
        if tactics::health(player, &member)?.is_some_and(|share| share < EASY_LIFE) {
            return Ok(false);
        }
    }
    Ok(true)
}
/// The share of its life every member has in a fight that is easy still.
const EASY_LIFE: f64 = 0.5;

/// The bonus action of the kit `who` takes now, if any: `before` the others are thought of, a potion against what ails
/// it or what is about to kill it (see [`wards::drink`]), then a potion of speed at a hard fight; after them, a coating on
/// its weapon (speed and coating once each a fight, by one who fights with weapons, with an enemy near; from its own
/// pack).
pub(super) fn bonus(player: &mut Player, who: &str, foes: &[Foe], before: bool) -> Result<Option<Bonus>, BridgeError> {
    if before {
        if let Some(bonus) = wards::drink(player, who, foes)? {
            return Ok(Some(bonus));
        }
    }
    if !foes.iter().any(|e| e.seen && !e.asleep && e.distance <= KIT_NEAR) {
        return Ok(None);
    }
    // (A caster drinks one it holds as well: its second action is a second spell. They are handed to those who fight
    // with weapons first, see `crate::play::pack`.)
    let speed = (guid(who).to_string(), "kit:speed".to_string());
    if before && hard(foes) && !player.combat.used.contains(&speed) && !player.bridge.has_status(who, SPEEDY)? && !player.bridge.has_status(who, "HASTE")? {
        if let Some(item) = player.bridge.items_in_inventories(&[(SPEED, who)])?.into_iter().flatten().next() {
            player.combat.used.insert(speed);
            return Ok(Some(Bonus::Use(item, "a potion of speed", true)));
        }
    }
    if tactics::caster(who) {
        return Ok(None);
    }
    let coated = (guid(who).to_string(), "kit:coating".to_string());
    if before || player.combat.used.contains(&coated) {
        return Ok(None);
    }
    // (Against the undead, the nearest enemy one, an oil: no poison takes on them.)
    let undead = foes.iter().filter(|e| e.seen).min_by(|a, b| a.distance.total_cmp(&b.distance)).is_some_and(|e| tactics::undead(&e.name));
    let fit: Vec<&str> = COATINGS.iter().filter(|(_, poison)| !(undead && *poison)).map(|(t, _)| *t).collect();
    let asked: Vec<(&str, &str)> = fit.iter().map(|t| (*t, who)).collect();
    if let Some(item) = player.bridge.items_in_inventories(&asked)?.into_iter().flatten().next() {
        player.combat.used.insert(coated);
        return Ok(Some(Bonus::Use(item, "a coating on its weapon", false)));
    }
    Ok(None)
}

/// A template's name without its GUID, for the log.
pub(super) fn short(template: &str) -> &str {
    template.get(..template.len().saturating_sub(37)).unwrap_or(template)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kit_is_named_whole_and_a_hard_fight_is_told() {
        assert_eq!(short(SPEED), "CONS_Potion_Speed");
        for (coating, _) in &COATINGS {
            assert_eq!(short(coating).len() + 37, coating.len(), "{coating}");
        }
        assert!(COATINGS.iter().take_while(|(_, poison)| *poison).count() == 8 && COATINGS[8..].iter().all(|(_, poison)| !poison), "the poisons first, then the oils");
        for g in &GRENADES {
            assert!(g.spell.starts_with("Projectile_") && g.radius > 0.0 && short(g.template).len() + 37 == g.template.len(), "{}", g.template);
        }
        let all = templates();
        assert_eq!(all.iter().collect::<std::collections::BTreeSet<_>>().len(), all.len(), "no scroll is both read at an enemy and on oneself");
        let foe = |hp: i64| Foe { name: "ogre".into(), distance: 5.0, hp, seen: true, at: [0.0; 3], asleep: false };
        assert!(!hard(&[foe(30), foe(30)]), "two weak ones");
        assert!(hard(&[foe(95)]), "one strong one");
        assert!(hard(&[foe(10), foe(10), foe(10), foe(10)]), "many");
    }
}
