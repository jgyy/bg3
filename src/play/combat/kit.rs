//! What the party carries into its fights and uses in them, as a player would (the alchemy brews most of it:
//! `crate::play::alchemy`):
//! - spell scrolls: a fighter's pack fills with the scrolls the loot brings (a run's host carried twenty, and a party of
//!   level 7 lost Moonrise's hall with every one of them unread): one with nothing better to do with its action this
//!   turn (no enemy in its weapon's reach) reads one at an enemy rather than loose an arrow: one of an area (a fireball,
//!   an ice storm, a web ...) where enemies crowd clear of the party, else one of a single enemy (a disintegrate, a hold,
//!   a ray ...). The scroll is spent with the reading (the story's call that casts it takes nothing out of the pack);
//! - elixirs, drunk out of a fight, one a member (each lasts until the next long rest, and a second takes the place of
//!   the first): a giant's strength, bloodlust or viciousness for those who fight with weapons, battlemage's power or
//!   peerless focus for the casters, barkskin or vigilance for whoever is left;
//! - a potion of speed, drunk with the bonus action at a hard fight by one who fights with weapons: haste's second
//!   action is a second weapon attack a turn, for three turns;
//! - a weapon coating, put on with the bonus action once a fight by one who fights with weapons: a poison, but an oil
//!   against the undead (no poison takes on them);
//! - a grenade, thrown with the action by one who fights with weapons where two enemies or more stand in its burst and
//!   none of the party: its burst is cast where it lands, and it is spent, as a scroll is.

use serde_json::{json, Value};

use super::budget::{Cooldown, Cost};
use super::tactics::{self, Bonus, Foe};
use crate::bridge::osi::{guid, same};
use crate::bridge::BridgeError;
use crate::play::Player;

/// What a scroll holds and how it is read: its item's template, the spell, whether it is for a humanoid only, whether
/// its caster keeps its mind on it, whether the undead shrug it off, and the radius of its burst (an area's spell).
struct Scroll {
    /// the scroll's template
    template: &'static str,
    /// the spell it casts
    spell: &'static str,
    /// whether only a humanoid falls to it
    humanoid: bool,
    /// whether it lasts while its reader keeps its mind on it
    concentration: bool,
    /// whether it does nothing to the undead (poison, necrotic withering, a hold, a charm)
    poison: bool,
    /// the radius of its burst, for one that strikes an area (read where two enemies or more stand in it)
    radius: Option<f64>,
}

/// A scroll by its fields (see [`Scroll`]).
const fn scroll(template: &'static str, spell: &'static str, humanoid: bool, concentration: bool, poison: bool, radius: Option<f64>) -> Scroll {
    Scroll { template, spell, humanoid, concentration, poison, radius }
}

/// The scrolls read at enemies, best first: those of an area (where enemies crowd), then those of one enemy.
const SCROLLS: [Scroll; 18] = [
    scroll("LOOT_SCROLL_CircleOfDeath_ad31110a-aa9a-4427-925a-9952bfbef45a", "Target_CircleOfDeath", false, false, true, Some(9.0)),
    scroll("LOOT_SCROLL_Fireball_79d2bb95-53fc-4e41-a004-5e1b83db8de7", "Projectile_Fireball_FromScroll", false, false, false, Some(4.0)),
    scroll("LOOT_SCROLL_IceStorm_e8c3ad4e-37f0-46c8-bf25-0ddc2dcb0139", "Target_IceStorm", false, false, false, Some(6.0)),
    scroll("LOOT_SCROLL_HypnoticPattern_bdf15fb0-d9df-4509-ad70-42b5fad11971", "Target_HypnoticPattern", false, true, true, Some(6.0)),
    scroll("LOOT_SCROLL_StinkingCloud_0f0a7a12-1c77-423a-b16e-4a9a5480c05e", "Target_StinkingCloud", false, true, true, Some(6.0)),
    scroll("LOOT_SCROLL_Web_2eedb4ac-47fa-4039-9684-8b4bb0923a26", "Target_Web", false, true, false, Some(4.0)),
    scroll("LOOT_SCROLL_Shatter_2ad118cb-b11f-45ca-a206-7575bbbaccc6", "Target_Shatter", false, false, false, Some(3.0)),
    scroll("LOOT_SCROLL_Disintegrate_3f737706-57ca-45e6-b0d1-45238da76329", "Projectile_Disintegrate", false, false, false, None),
    // (One held loses its turns, and every blow at it beside it lands hard.)
    scroll("LOOT_SCROLL_HoldMonster_d621c19f-d5c8-433c-bc75-7f2eb87d2f0a", "Target_HoldMonster", false, true, true, None),
    scroll("LOOT_SCROLL_HoldPerson_5e077657-8b5e-4e69-ae2e-95eab691fa41", "Target_HoldPerson", true, true, true, None),
    scroll("LOOT_SCROLL_ChainLightning_13105f7d-55fa-4292-abfe-b9d80054b48e", "Projectile_ChainLightning", false, false, false, None),
    scroll("LOOT_SCROLL_Banishment_82719943-71e0-4eb2-bc4f-c8c0dd02c47c", "Target_Banishment", false, true, false, None),
    scroll("LOOT_SCROLL_Blight_e0ee9263-3740-44fe-80da-4315cb836aef", "Target_Blight", false, false, true, None),
    scroll("LOOT_SCROLL_ScorchingRay_577a83c9-0bb7-4670-b0e9-d9a4738f6a0a", "Projectile_ScorchingRay", false, false, false, None),
    scroll("LOOT_SCROLL_ChromaticOrb_c6aef37e-bc4d-46e7-a963-15b4cd8163bd", "Projectile_ChromaticOrb", false, false, false, None),
    scroll("LOOT_SCROLL_AcidArrow_0fa4bdab-9ef1-4575-b063-b3e9d359d593", "Projectile_AcidArrow", false, false, false, None),
    scroll("LOOT_SCROLL_MagicMissile_945cd4f0-991b-4663-b72e-790d49fee27e", "Projectile_MagicMissile", false, false, false, None),
    scroll("LOOT_SCROLL_RayOfSickness_22ef638a-206f-4874-8f68-e2a378df1158", "Projectile_RayOfSickness", false, false, true, None),
];
/// The templates of the scrolls read at enemies (handed round to those who read them: see `crate::play::pack`).
pub(crate) fn templates() -> Vec<&'static str> {
    SCROLLS.iter().map(|s| s.template).collect()
}

/// How far a scroll's spell reaches, in metres.
const REACH: f64 = 17.0;
/// How many hit points an enemy has at least to be worth a scroll (the weak are struck down by anything).
const WORTH: i64 = 25;
/// How many hit points a humanoid has at least to be worth holding.
const HOLD_WORTH: i64 = 35;

/// The scroll `who` reads now, the spell, its cost and the enemy it is read at, if any: it carries one, and an enemy
/// worth it is in reach and sight (the one the party focuses first, else the one with the most life); for one of an area,
/// two enemies or more within its burst and none of the party (see [`tactics::blast_at`]).
pub(super) fn pick(player: &mut Player, who: &str, foes: &[Foe], focus: &[&str]) -> Result<Option<(&'static str, &'static str, Cost, String)>, BridgeError> {
    let near: Vec<&Foe> = foes.iter().filter(|e| e.seen && !e.asleep && e.hp >= WORTH && e.distance <= REACH).collect();
    if near.is_empty() {
        return Ok(None);
    }
    let carried = player.bridge.items_in_inventories(&SCROLLS.iter().map(|s| (s.template, who)).collect::<Vec<_>>())?;
    for (scroll, item) in SCROLLS.iter().zip(carried) {
        if item.is_none() || (scroll.concentration && player.combat.concentrating.contains(guid(who))) {
            continue;
        }
        let cost = Cost { action: true, range: Some(REACH), concentration: scroll.concentration, cooldown: Cooldown::None, ..Cost::default() };
        if let Some(radius) = scroll.radius {
            let fit: Vec<Foe> = foes.iter().filter(|e| !e.asleep && !(scroll.poison && tactics::undead(&e.name))).cloned().collect();
            if let Some(enemy) = tactics::blast_at(player, who, &fit, radius, REACH, None)? {
                return Ok(Some((scroll.template, scroll.spell, cost, enemy)));
            }
            continue;
        }
        let fits = |e: &&&Foe| (!scroll.humanoid || (tactics::humanoid(&e.name) && e.hp >= HOLD_WORTH)) && !(scroll.poison && tactics::undead(&e.name));
        let focused = near.iter().filter(fits).find(|e| focus.iter().any(|f| e.name.contains(f)));
        let Some(enemy) = focused.or_else(|| near.iter().filter(fits).max_by_key(|e| e.hp)) else { continue };
        return Ok(Some((scroll.template, scroll.spell, cost, enemy.name.clone())));
    }
    Ok(None)
}

/// Takes the scroll read out of `who`'s pack.
pub(super) fn spend(player: &Player, who: &str, template: &str) -> Result<(), BridgeError> {
    player.bridge.call("TemplateRemoveFrom", &[json!(template), json!(who), json!(1)])?;
    Ok(())
}

/// An elixir: its template, the status it gives, whom it suits, and the strength it gives (a giant's: drunk only by one
/// weaker than that).
struct Elixir {
    /// the elixir's template
    template: &'static str,
    /// the status it gives (until the next long rest)
    status: &'static str,
    /// whether one who fights with weapons drinks it
    striker: bool,
    /// whether a caster drinks it
    caster: bool,
    /// the strength it gives, if it is a giant's
    strength: Option<i64>,
}

/// The elixirs, best first.
const ELIXIRS: [Elixir; 8] = [
    Elixir { template: "CONS_Potion_Cloud_Giant_Strength_e6490cc8-7f81-4aac-95e8-a58ce5e88a31", status: "POTION_OF_STRENGTH_CLOUD_GIANT", striker: true, caster: false, strength: Some(27) },
    Elixir { template: "CONS_Potion_Hill_Giant_Strength_c69fb092-2f4f-4688-82b6-7d92405626b1", status: "POTION_OF_STRENGTH_HILL_GIANT", striker: true, caster: false, strength: Some(21) },
    Elixir { template: "ALCH_Solution_Elixir_Bloodlust_45a775f8-2cf9-440d-b9eb-4ee5f17efca8", status: "ALCH_ELIXIR_BLOODLUST", striker: true, caster: false, strength: None },
    Elixir { template: "ALCH_Solution_Elixir_Criticals_44cd95a7-4791-4ace-bea0-a5ca4421171b", status: "ALCH_ELIXIR_CRITICALS", striker: true, caster: false, strength: None },
    Elixir { template: "ALCH_Solution_Elixir_ArcaneAcuity_7d1699d9-c3fa-4761-9718-28230f78420b", status: "ALCH_ELIXIR_ARCANE_ACUITY", striker: false, caster: true, strength: None },
    Elixir { template: "ALCH_Solution_Elixir_Concentration_45cdcf69-bfd2-4311-a883-3f3631ab3959", status: "ALCH_ELIXIR_CONCENTRATION", striker: false, caster: true, strength: None },
    Elixir { template: "ALCH_Soultion_Elixir_Barkskin_cc1a8802-675a-426b-a791-ec1d5a5b6328", status: "ALCH_ELIXIR_BARKSKIN", striker: false, caster: true, strength: None },
    Elixir { template: "ALCH_Solution_Elixir_Alertness_17066367-7b64-402e-951d-9dcc1407c278", status: "ALCH_ELIXIR_ALERTNESS", striker: true, caster: true, strength: None },
];
/// The potion of speed.
pub(crate) const SPEED: &str = "CONS_Potion_Speed_ad9f3f24-d755-48b6-aa7b-c34da068209f";
/// The status a potion of speed gives (haste's, under a name of its own).
pub(super) const SPEEDY: &str = "POTION_OF_SPEED";
/// The weapon coatings, best first, and whether each is a poison (nothing to the undead).
const COATINGS: [(&str, bool); 8] = [
    ("CONS_Poison_Purple_Worm_56e531e9-78e4-430b-bc98-611c1b1ccd08", true),
    ("CONS_Poison_Serpent_Venom_b0385b93-f525-4740-8126-471a76fa31a2", true),
    ("CONS_Poison_Basic_28645376-e6e8-436a-8e9a-c62877fae07d", true),
    ("Solution_Toxin_Basic_8b5f7965-6cd1-42c1-8449-c6562a270ad9", true),
    ("ALCH_Solution_Oil_DamageAttackBuff_955d3880-3d10-4fb5-845b-96b6b52aef9a", false),
    ("ALCH_Solution_Oil_AttackBuff_3383e241-4d1c-41ad-bc81-fc548fa9062d", false),
    ("ALCH_Solution_Oil_Combustion_bb750807-895b-468d-81e1-4378797d11ca", false),
    ("ALCH_Solution_Oil_Frost_3e4ce3e8-fbae-4e78-9198-e4c15485a928", false),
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

/// The bonus action of the kit `who` takes now, if any: `before` the others are thought of, a potion of speed at a hard
/// fight; after them, a coating on its weapon (once each a fight, by one who fights with weapons, with an enemy near;
/// from its own pack).
pub(super) fn bonus(player: &mut Player, who: &str, foes: &[Foe], before: bool) -> Result<Option<Bonus>, BridgeError> {
    if tactics::caster(who) || !foes.iter().any(|e| e.seen && !e.asleep && e.distance <= KIT_NEAR) {
        return Ok(None);
    }
    let speed = (guid(who).to_string(), "kit:speed".to_string());
    if before && hard(foes) && !player.combat.used.contains(&speed) && !player.bridge.has_status(who, SPEEDY)? {
        if let Some(item) = player.bridge.items_in_inventories(&[(SPEED, who)])?.into_iter().flatten().next() {
            player.combat.used.insert(speed);
            return Ok(Some(Bonus::Use(item, "a potion of speed", true)));
        }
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

/// Out of a fight: one party member without an elixir drinks the best that suits it from its own pack, or is handed
/// one from another's (drunk at the next look); what was done, if anything.
pub(crate) fn elixirs(player: &Player, members: &[String]) -> Result<Option<String>, BridgeError> {
    let asks: Vec<Value> = members.iter().flat_map(|m| ELIXIRS.iter().map(move |e| json!({ "query": "HasActiveStatus", "args": [m, e.status, null] }))).collect();
    let answers = player.bridge.batch(&asks)?;
    let on = |k: usize| answers.get(k).and_then(|a| a.pointer("/args/2")).and_then(Value::as_i64) == Some(1);
    let without: Vec<usize> = (0..members.len()).filter(|i| !(0..ELIXIRS.len()).any(|k| on(i * ELIXIRS.len() + k))).collect();
    if without.is_empty() {
        return Ok(None);
    }
    let asked: Vec<(&str, &str)> = members.iter().flat_map(|m| ELIXIRS.iter().map(move |e| (e.template, m.as_str()))).collect();
    let held = player.bridge.items_in_inventories(&asked)?;
    let n = ELIXIRS.len();
    if !held.iter().any(Option::is_some) {
        return Ok(None);
    }
    for i in without {
        let member = &members[i];
        let striker = !tactics::caster(member);
        let strength = player.bridge.query("GetAbility", &[json!(member), json!("Strength"), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)).unwrap_or(10);
        let suits = |e: &Elixir| (if striker { e.striker } else { e.caster }) && e.strength.is_none_or(|s| s > strength);
        for (k, elixir) in ELIXIRS.iter().enumerate().filter(|(_, e)| suits(e)) {
            if let Some(item) = &held[i * n + k] {
                player.bridge.use_item(member, item, "bg3bot_elixir")?;
                return Ok(Some(format!("{member} drinks {}", short(elixir.template))));
            }
            let other = (0..members.len()).filter(|o| *o != i && !same(&members[*o], member)).find_map(|o| held[o * n + k].as_ref());
            if let Some(item) = other {
                player.bridge.call("ToInventory", &[json!(item), json!(member), json!(1), json!(0), json!(0)])?;
                return Ok(Some(format!("{member} is handed {}", short(elixir.template))));
            }
        }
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
    fn each_scroll_casts_a_spell_of_its_own() {
        for s in &SCROLLS {
            assert!(s.template.starts_with("LOOT_SCROLL_") && s.template.len() > 36, "{}", s.template);
            assert!(s.spell.contains('_'), "{}", s.spell);
        }
        let hold = SCROLLS.iter().find(|s| s.spell == "Target_HoldPerson").map(|s| s.humanoid && s.concentration);
        assert_eq!(hold, Some(true), "hold person: humanoids, and the reader's mind");
        let areas = SCROLLS.iter().take_while(|s| s.radius.is_some()).count();
        assert!(SCROLLS[areas..].iter().all(|s| s.radius.is_none()), "the scrolls of an area come first");
    }

    #[test]
    fn an_elixir_suits_someone_and_a_hard_fight_is_told() {
        for e in &ELIXIRS {
            assert!(e.striker || e.caster, "{}", e.template);
            assert_eq!(short(e.template).len() + 37, e.template.len(), "{}", e.template);
        }
        assert_eq!(short(SPEED), "CONS_Potion_Speed");
        for g in &GRENADES {
            assert!(g.spell.starts_with("Projectile_") && g.radius > 0.0 && short(g.template).len() + 37 == g.template.len(), "{}", g.template);
        }
        let foe = |hp: i64| Foe { name: "ogre".into(), distance: 5.0, hp, seen: true, at: [0.0; 3], asleep: false };
        assert!(!hard(&[foe(30), foe(30)]), "two weak ones");
        assert!(hard(&[foe(95)]), "one strong one");
        assert!(hard(&[foe(10), foe(10), foe(10), foe(10)]), "many");
    }
}
