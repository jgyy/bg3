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
//! - a grenade, thrown with the action where two enemies or more stand in its burst and none of the party nor anybody
//!   standing by: its burst is cast where it lands, and it is spent, as a scroll is (bg3.wiki, Grenades, Throw).
//!
//! (Healing potions are drunk by `super::tactics`, the scroll of revivify is read by `super::closing` and
//! `crate::play::story::upkeep`, the potion of animal speaking is drunk by `crate::play::talkers`. A thrown healing potion
//! heals all within a metre of where it breaks (bg3.wiki, Potion of Healing), but the game's burst for it reaches a metre
//! from its thrower (`Projectile_POTIONS`: `TargetRadius` 1), so no story call throws it from afar: a downed member is
//! helped up by hand.)

mod arrows;
mod bide;
mod days;
mod draughts;
mod elixirs;
mod feats;
mod hurl;
mod scrolls;
mod volley;
mod wards;

use serde_json::json;

use super::blasts::Packed;
use super::budget::{Cooldown, Cost};
use super::tactics::{self, Bonus, Foe};
use super::LOG;
use crate::bridge::osi::guid;
use crate::bridge::BridgeError;
use crate::play::Player;

pub(crate) use arrows::arrows;
pub(super) use arrows::nock;
pub(super) use bide::{bide, LIGHTNING_WARD};
pub(crate) use days::{days, feathers, has_feathers, read_out, small};
pub(super) use draughts::draught;
pub(crate) use elixirs::elixirs;
pub(super) use feats::{armed_again, fists, spare_bonus};
pub(super) use hurl::{flask, hurl};
pub(super) use scrolls::pick;
pub(crate) use volley::TWO_BIRDS;
pub(super) use volley::{burst, mend, open, MEND};
pub(super) use wards::read as ward;

/// The last land of the game: nothing is worth keeping once the party is in it.
const LAST_LAND: &str = "END_Main";

/// Whether the party keeps nothing back any more: in the last land every scroll, bomb, arrow, potion and spell slot is spent as soon as it
/// tells at all, whatever the fight ("its already closing in final battle just spam all the finite items resources", the user, 2026-12-22).
pub(crate) fn all_out(player: &Player) -> bool {
    player.state.level.as_deref() == Some(LAST_LAND)
}

/// The last land with shops in it, where the party is full grown and what its packs still hold is for the fights there.
const LAST_SHOPS: &str = "CTY_Main_A";

/// Whether the packs are emptied at `foes`: whatever tells at all is used in the last land, and at any worthy fight of the city before it, whose shops fill the packs again
/// before the end ("try to be even more active in using up the items", the user, 2026-12-25).
pub(super) fn spends(player: &Player, foes: &[Foe]) -> bool {
    all_out(player) || player.state.level.as_deref() == Some(LAST_SHOPS) && worthy(foes)
}

/// The templates of the scrolls read in a fight, at enemies or on oneself (handed round to those who read them: see
/// `crate::play::pack`).
pub(crate) fn templates() -> Vec<&'static str> {
    let mut all = scrolls::templates();
    all.extend(wards::templates());
    all
}

/// Whether the thing `template` names is one the party still uses in the last land, in a fight or before one: kept there when all else is sold for gold.
pub(crate) fn of_use(template: &str) -> bool {
    static LIST: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    let list = LIST.get_or_init(|| {
        let mut all = templates();
        all.extend(shopping().iter().map(|(t, _)| *t));
        all.extend(grenades());
        all.extend(arrows());
        all.extend(coatings());
        all.extend(elixirs::templates());
        all.extend(days::templates());
        all.extend([SOUL_COIN, HASTE_FLASK.0]);
        all
    });
    list.iter().any(|t| template.ends_with(crate::bridge::osi::guid(t)))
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
        list.extend(GRENADES.iter().filter(|g| !g.undead && g.crowd <= 2).map(|g| (g.template, 3)));
        list.extend(days::shopping());
        list.extend(COATINGS[1..7].iter().map(|(t, _)| (*t, 1)));
        list.extend(arrows::shopping());
        list
    })
}

/// Takes one thing made from `template` that was used up (a scroll read, a tool broken) out of `who`'s pack.
pub(crate) fn spend(player: &Player, who: &str, template: &str) -> Result<(), BridgeError> {
    player.bridge.call("TemplateRemoveFrom", &[json!(template), json!(who), json!(1)])?;
    Ok(())
}

/// How many scrolls that raise the dead the party keeps.
const RAISERS: i64 = 2;
/// The potion of speed.
pub(crate) const SPEED: &str = "CONS_Potion_Speed_ad9f3f24-d755-48b6-aa7b-c34da068209f";
/// Karlach's fuel, a soul coin: a drink of it (a bonus action, hers alone) sets every blow of her rage on fire until the next long rest; and the status it leaves.
pub(crate) const SOUL_COIN: &str = "LOOT_SoulCoin_8c68e68d-96d4-45d6-804c-5f31ac948ff3";
/// The status it leaves.
const FURY: &str = "ORI_KARLACH_INFERNAL_FURY";
/// The flask of haste spores and the spell it bursts into: whoever stands within its two metres is hasted for a turn (one more action, two more to its armour), with no lethargy after it.
pub(super) const HASTE_FLASK: (&str, &str) = ("ALCH_Solution_Grenade_SporesHaste_6008231b-9f5a-44f6-8050-14586b7626fd", "Projectile_WhiteSporeCloud_Grenade");
/// The status a potion of speed gives (haste's, under a name of its own).
pub(super) const SPEEDY: &str = "POTION_OF_SPEED";
/// The weapon coatings, best first, and whether each is a poison (nothing to the undead): the toxins by the harm they
/// add to a blow, the poisons that take a turn from who fails against them, then the oils.
const COATINGS: [(&str, bool); 17] = [
    // (Karabasan's: whoever fails against it is paralysed, and struck by nothing but telling blows.)
    ("LOW_Poison_Paralytic_KarabasansGift_ac9e04d9-c43c-45f2-9922-a17675ef98b5", true),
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

/// A grenade: its template, the spell it bursts into where it lands, the blast's radius, whether it harms only the undead
/// (holy water), and how many enemies its burst catches at least to be thrown.
struct Grenade {
    /// the grenade's template
    template: &'static str,
    /// the spell of its burst
    spell: &'static str,
    /// the burst's radius, in metres
    radius: f64,
    /// whether only the undead take harm of it
    undead: bool,
    /// how many enemies the burst catches at least
    crowd: usize,
}

/// A grenade of `template` bursting into `spell` over `radius` metres, thrown where two enemies stand in it.
const fn grenade_of(template: &'static str, spell: &'static str, radius: f64) -> Grenade {
    Grenade { template, spell, radius, undead: false, crowd: 2 }
}

/// The grenades, best first, by the game's data (`Spell_Projectile.txt`; bg3.wiki, Grenades): the frozen orb, the orthons' bombs, the
/// smokepowder bomb (3d4+9 force over 4 m), the alchemist's fire (burning ground over 3 m), the acid vial (2d6 acid over 2 m), the
/// grease bottle (grease over its 3 m, whoever fails its save prone: the grease spell's burst is the bottle's, a metre wider), holy
/// water (the undead's bane), the spiked bulb (a point and a bleeding over 4 m: only where three stand in it). (The vacuum bulb pulls
/// whoever is within 6 m five metres in, the party's own too, and is left in the pack.)
const GRENADES: [Grenade; 10] = [
    grenade_of("LOOT_Throwable_Spell_FrozenOrb_e4478067-bd82-4586-a68f-e03a087a494c", "Projectile_FreezingSphere_Hurl_Bomb", 6.0),
    grenade_of("WPN_Grenade_Orthon_A_f8a1cb8d-3e40-4c33-8a92-92ee742b6439", "Projectile_MineExplosion_Orthon", 4.0),
    grenade_of("GRN_Bomb_Orthon_29d32b36-390f-4fe8-b27b-931393d76c2a", "Projectile_MineExplosion_Orthon", 4.0),
    grenade_of("GRN_UNI_BrilliantRetort_11f7c9b6-6210-44f2-ae59-2f61f6ad7563", "Projectile_UNI_BrilliantRetort", 4.0),
    grenade_of("GRN_Bomb_A_278271f9-3fbc-4cf7-a5dc-b36527f521b2", "Projectile_Grenade_Bomb", 4.0),
    grenade_of("GRN_FireFlask_A_0b1aa718-fe45-4e4c-8811-ced51c581075", "Projectile_AlchemistFire", 3.0),
    grenade_of("GRN_AcidBottle_A_3850ec1a-d951-45b7-9363-dc82e20bd28a", "Projectile_Grenade_AcidBottle", 2.0),
    grenade_of("GRN_GreaseBottle_A_e2968a2e-bc83-4d50-99ef-39ce78d2d630", "Target_Grease", 4.0),
    Grenade { undead: true, ..grenade_of("GRN_HolyWaterFlask_A_b878380f-7248-4b06-83f8-2d26055497c8", "Projectile_HolyWater", 2.0) },
    Grenade { crowd: 3, ..grenade_of("GRN_Alchemy_Device_B_249ff64e-818b-4dc8-919b-7f297f64a2a3", "Projectile_SpikedBulb", 4.0) },
];
/// The templates of the grenades (handed round to those who fight with weapons: see `crate::play::pack`).
pub(crate) fn grenades() -> Vec<&'static str> {
    GRENADES.iter().map(|g| g.template).collect()
}
/// How far a grenade is thrown, in metres (a thrown flask's reach goes by the thrower's strength: the least of it).
const THROW: f64 = 9.0;

/// The grenade `who` throws now, the spell of its burst, its cost and the enemy it is thrown at, if any: it carries
/// one, and two enemies or more (its crowd, or `least` where that is more) stand within its burst (the undead, for holy water) with
/// none of the party or of those standing by (a thrown flask is no spell: one in a rage throws it as well).
pub(super) fn grenade(player: &mut Player, who: &str, foes: &[Foe], least: usize) -> Result<Option<(&'static str, &'static str, Cost, String)>, BridgeError> {
    // (In the last lands one enemy is enough: see [`spends`].)
    let free = spends(player, foes);
    if foes.iter().filter(|e| e.seen && e.distance <= THROW + 4.0).count() < if free { 1 } else { 2 } {
        return Ok(None);
    }
    let carried = player.bridge.items_in_inventories(&GRENADES.iter().map(|g| (g.template, who)).collect::<Vec<_>>())?;
    for (grenade, item) in GRENADES.iter().zip(carried) {
        if item.is_none() {
            continue;
        }
        // (The smokepowder bombs are kept for the cave-in over Nere while it stands: nothing else the party has breaks it.)
        if !free && grenade.template.starts_with(crate::play::story::BOMB_KIND) && crate::play::story::bombs_owed(player)? {
            continue;
        }
        let fit: Vec<Foe> = foes.iter().filter(|e| !e.asleep && (!grenade.undead || tactics::undead(&e.name)) && super::arts::harms(grenade.spell, &e.name, foes)).cloned().collect();
        let Some(enemy) = tactics::blast_at(player, who, &fit, grenade.radius, THROW, free.then_some(1))? else { continue };
        if fit.iter().find(|e| e.name == enemy).is_some_and(|at| crowd(&fit, at.at, grenade.radius).0 >= if free { least.max(1) } else { grenade.crowd.max(least) }) {
            let cost = Cost { action: true, range: Some(THROW), cooldown: Cooldown::None, ..Cost::default() };
            return Ok(Some((grenade.template, grenade.spell, cost, enemy)));
        }
    }
    Ok(None)
}

/// The grenades in `who`'s pack it may throw now at `foes`, for the one that does the most to be thrown (see `blasts::packed`).
pub(super) fn flasks(player: &mut Player, who: &str, foes: &[Foe]) -> Result<Vec<Packed>, BridgeError> {
    let carried = player.bridge.items_in_inventories(&GRENADES.iter().map(|g| (g.template, who)).collect::<Vec<_>>())?;
    let mut out = Vec::new();
    for (grenade, _) in GRENADES.iter().zip(carried).filter(|(_, item)| item.is_some()) {
        // (The smokepowder bombs are kept for the cave-in over Nere while it stands: nothing else the party has breaks it.)
        if grenade.template.starts_with(crate::play::story::BOMB_KIND) && !spends(player, foes) && crate::play::story::bombs_owed(player)? {
            continue;
        }
        let fit = foes.iter().filter(|e| !e.asleep && (!grenade.undead || tactics::undead(&e.name))).cloned().collect();
        let cost = Cost { action: true, range: Some(THROW), cooldown: Cooldown::None, ..Cost::default() };
        out.push(Packed { template: grenade.template, spell: grenade.spell, cost, crowd: grenade.crowd, fit });
    }
    Ok(out)
}

/// How many of `foes` a burst of `radius` metres over `at` catches, and their life together (as `tactics::blast_at` counts them:
/// across the ground, and no farther above or below than a weapon reaches).
pub(super) fn crowd(foes: &[Foe], at: crate::bridge::osi::Pos, radius: f64) -> (usize, i64) {
    let caught = foes.iter().filter(|o| crate::bridge::osi::flat_distance(o.at, at) <= radius && (o.at[1] - at[1]).abs() <= tactics::MELEE_HEIGHT);
    caught.fold((0, 0), |(n, life), o| (n + 1, life.saturating_add(o.hp)))
}

/// How many enemies make a fight hard (a potion of speed drunk for it).
const HARD_MANY: usize = 4;
/// How much life the enemies have together for a fight to be hard.
const HARD_LIFE: i64 = 150;
/// How much life one enemy has to make a fight hard alone.
const HARD_ONE: i64 = 90;
/// How near an enemy is for a potion of speed or a coating to be worth it now, in metres.
const KIT_NEAR: f64 = 20.0;

/// Whether a fight against `foes` is hard: many of them (and more life among them than a round or two take: five goblins of four to ten hit points each were called hard, and a scroll read against
/// them for the whole of a turn, 2026-12-30), much life among them, or one strong one.
pub(super) fn hard(foes: &[Foe]) -> bool {
    let life = foes.iter().map(|e| e.hp).sum::<i64>();
    foes.len() >= HARD_MANY && life >= HARD_LIFE / 4 || life >= HARD_LIFE || foes.iter().any(|e| e.hp >= HARD_ONE)
}

/// How much life enemies have together for what a rest gives back to be spent on them: more than a round's blows take anyway.
const WORTHY_LIFE: i64 = 25;

/// Whether a fight against `foes` is worth what costs no blow and comes back with a rest (a bonus action's power, a die): every one but the last breath of it. (Only the
/// hard ones were till 2026-12-25: "make sure characters fully utilise all replenishable resources in battle".)
pub(super) fn worthy(foes: &[Foe]) -> bool {
    hard(foes) || foes.iter().map(|e| e.hp).sum::<i64>() >= WORTHY_LIFE
}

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
    let free = spends(player, foes);
    if before && (free || hard(foes) && !player.combat.used.contains(&speed)) && !player.bridge.has_status(who, SPEEDY)? && !player.bridge.has_status(who, "HASTE")? {
        if let Some(item) = player.bridge.items_in_inventories(&[(SPEED, who)])?.into_iter().flatten().next() {
            player.combat.used.insert(speed);
            return Ok(Some(Bonus::Use(item, "a potion of speed", true)));
        }
    }
    if tactics::caster(who) {
        return Ok(None);
    }
    if free && crate::bridge::osi::same(who, crate::play::story::walkthrough::KARLACH) && !player.bridge.has_status(who, FURY)? {
        if let Some(item) = player.bridge.items_in_inventories(&[(SOUL_COIN, who)])?.into_iter().flatten().next() {
            return Ok(Some(Bonus::Use(item, "a soul coin", false)));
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

/// A template's name without its GUID, for the log.
pub(super) fn short(template: &str) -> &str {
    template.get(..template.len().saturating_sub(37)).unwrap_or(template)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scrolls_a_host_hands_round_are_those_read_on_oneself_and_those_read_at_enemies() {
        let all = templates();
        let wards = wards::templates();
        assert!(!wards.is_empty() && wards.iter().all(|w| all.contains(w)), "every ward is a scroll of the kit");
        assert!(wards.iter().any(|w| w.contains("Haste")) && wards.iter().any(|w| w.contains("MirrorImage")) && wards.iter().any(|w| w.contains("Stoneskin")), "the ones Wyll held unread");
        assert!(wards.iter().all(|w| !scrolls::templates().contains(w)), "none is a scroll read at an enemy");
        assert!(all.iter().any(|s| s.contains("Fireball")) && all.iter().any(|s| s.contains("IceStorm")) && all.iter().any(|s| s.contains("Banishment")), "the ones he held unread next");
    }

    #[test]
    fn the_kit_is_named_whole_and_a_hard_fight_is_told() {
        assert_eq!(short(SPEED), "CONS_Potion_Speed");
        for (coating, _) in &COATINGS {
            assert_eq!(short(coating).len() + 37, coating.len(), "{coating}");
        }
        assert!(COATINGS.iter().take_while(|(_, poison)| *poison).count() == 9 && COATINGS[9..].iter().all(|(_, poison)| !poison), "the poisons first, then the oils");
        for g in &GRENADES {
            assert!(g.spell.contains('_') && g.radius > 0.0 && g.crowd >= 2 && short(g.template).len() + 37 == g.template.len(), "{}", g.template);
        }
        let all = templates();
        assert_eq!(all.iter().collect::<std::collections::BTreeSet<_>>().len(), all.len(), "no scroll is both read at an enemy and on oneself");
        let bought: Vec<&str> = shopping().iter().map(|(t, _)| *t).collect();
        assert_eq!(bought.iter().collect::<std::collections::BTreeSet<_>>().len(), bought.len(), "nothing is on the list twice");
        assert!(bought.iter().any(|t| t.starts_with("GRN_Bomb_A")), "smokepowder bombs are bought");
        let foe = |hp: i64| Foe { name: "ogre".into(), distance: 5.0, hp, seen: true, at: [0.0; 3], asleep: false, controller: false, level: 1, whole: 1, guard: 0 };
        assert!(!hard(&[foe(30), foe(30)]), "two weak ones");
        assert!(worthy(&[foe(30), foe(30)]) && !worthy(&[foe(9), foe(12)]), "worth a bonus action, and as good as over");
        assert!(hard(&[foe(95)]), "one strong one");
        assert!(hard(&[foe(10), foe(10), foe(10), foe(10)]), "many");
        assert!(!hard(&[foe(3), foe(9), foe(4), foe(9), foe(4)]), "as many, and next to nothing left of them");
    }

    #[test]
    fn a_burst_catches_who_stands_in_it_on_its_floor() {
        let foe = |x: f64, y: f64, hp: i64| Foe { name: "goblin".into(), distance: x, hp, seen: true, at: [x, y, 0.0], asleep: false, controller: false, level: 1, whole: 1, guard: 0 };
        let foes = [foe(0.0, 0.0, 10), foe(2.0, 0.0, 20), foe(3.5, 0.0, 5), foe(1.0, 6.0, 40)];
        assert_eq!(crowd(&foes, [0.0; 3], 2.0), (2, 30), "the one beside it, not the one farther off nor the one on a ledge above");
        assert_eq!(crowd(&foes, [0.0; 3], 4.0), (3, 35));
        let spiked = GRENADES.iter().find(|g| g.spell == "Projectile_SpikedBulb").map(|g| g.crowd);
        assert_eq!(spiked, Some(3), "a point of harm and a bleeding: only over three");
    }
}
