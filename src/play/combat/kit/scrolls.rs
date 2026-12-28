//! The scrolls read at enemies. A pack fills with the scrolls the loot brings (a run's host carried twenty, and a party
//! of level 7 lost Moonrise's hall with every one of them unread): one with nothing better to do with its action this
//! turn reads one at an enemy: a fighter with no enemy in its weapon's reach rather than loose an arrow, a caster whose
//! slots are spent rather than cast a cantrip. Every scroll the game holds that harms or hinders an enemy is here, with
//! where its spell strikes as the game's data tell it (`Spell_*.txt`: `TargetRadius`, `AreaRadius`, `Shape`, `Range`):
//! - one of an area (a fireball, an ice storm, a web ...) is read where two enemies or more stand in it clear of the
//!   party; a cone (a cone of cold, burning hands) or a line (a lightning bolt, a sunbeam) starts at its reader, and is
//!   read towards the enemy that lines most of them up with none of the party in it;
//! - one of a single enemy (a disintegrate, a hold, a ray ...) at the one the party focuses, else the one with the most
//!   life; a hold or a domination only at a humanoid, poison and charms not at the undead;
//! - a cantrip's scroll only by one with no shot of its own.
//!
//! The scroll is spent with the reading (the story's call that casts it takes nothing out of the pack).

use super::super::budget::{Cooldown, Cost};
use super::super::tactics::{self, Foe};
use crate::bridge::osi::{flat_distance, guid, Pos};
use crate::bridge::BridgeError;
use crate::play::Player;

/// Where a scroll's spell strikes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    /// one enemy
    One,
    /// one enemy, and whoever stands within this many metres of it
    Splash(f64),
    /// all within this many metres of where it lands
    Burst(f64),
    /// all in a cone of sixty degrees from its reader, this many metres long
    Cone(f64),
    /// all in a line from its reader, this many metres long and this many wide
    Line(f64, f64),
}

/// What a scroll holds and how it is read.
#[derive(Debug, Clone, Copy)]
struct Scroll {
    /// the scroll's template
    template: &'static str,
    /// the spell it casts
    spell: &'static str,
    /// where the spell strikes
    shape: Shape,
    /// how far it reaches, in metres
    range: f64,
    /// whether only a humanoid falls to it
    humanoid: bool,
    /// whether it lasts while its reader keeps its mind on it
    concentration: bool,
    /// whether it does nothing to the undead (poison, necrotic withering, a hold, a charm, a fright)
    living: bool,
    /// whether it is a cantrip's (read only by one with no shot of its own, at any enemy)
    cantrip: bool,
}

/// A scroll of `spell` striking in `shape` from within `range` metres.
const fn scroll(template: &'static str, spell: &'static str, shape: Shape, range: f64) -> Scroll {
    Scroll { template, spell, shape, range, humanoid: false, concentration: false, living: false, cantrip: false }
}

impl Scroll {
    /// One that lasts while its reader keeps its mind on it.
    const fn minded(mut self) -> Scroll {
        self.concentration = true;
        self
    }

    /// One that does nothing to the undead.
    const fn living(mut self) -> Scroll {
        self.living = true;
        self
    }

    /// One that only a humanoid falls to.
    const fn humanoid(mut self) -> Scroll {
        self.humanoid = true;
        self
    }

    /// A cantrip's.
    const fn cantrip(mut self) -> Scroll {
        self.cantrip = true;
        self
    }
}

/// How far most spells reach, in metres.
const FAR: f64 = 18.0;
/// The scrolls read at enemies, best first: those of an area (where enemies crowd), then those of one enemy, then the
/// cantrips'.
const SCROLLS: [Scroll; 46] = [
    scroll("LOOT_SCROLL_CircleOfDeath_ad31110a-aa9a-4427-925a-9952bfbef45a", "Target_CircleOfDeath", Shape::Burst(9.0), FAR).living(),
    scroll("LOOT_SCROLL_FreezingSphere_74d0e4f0-de97-4097-a7e7-f5759a375c81", "Projectile_FreezingSphere_Hurl", Shape::Burst(6.0), FAR),
    scroll("LOOT_SCROLL_Sunbeam_049d70c4-7ea3-4b6c-af6f-44dab7813a89", "Zone_Sunbeam", Shape::Line(18.0, 2.0), FAR).minded(),
    scroll("LOOT_SCROLL_Cloudkill_0e793d2d-1cd7-4b90-a71b-821423e50969", "Target_Cloudkill", Shape::Burst(6.0), FAR).minded().living(),
    scroll("LOOT_SCROLL_ConeOfCold_e81e7b31-8e7a-4fc1-977d-9a9a58fdd4a0", "Zone_ConeOfCold", Shape::Cone(9.0), 9.0),
    scroll("LOOT_SCROLL_IceStorm_e8c3ad4e-37f0-46c8-bf25-0ddc2dcb0139", "Target_IceStorm", Shape::Burst(6.0), FAR),
    scroll("LOOT_SCROLL_Fireball_79d2bb95-53fc-4e41-a004-5e1b83db8de7", "Projectile_Fireball_FromScroll", Shape::Burst(4.0), FAR),
    // (The bolt runs thirty metres: aimed only at who is in a spell's usual reach, it is clear of the party as far.)
    scroll("LOOT_SCROLL_LightningBolt_83600284-8f78-409f-a0e0-d262b2bdea64", "Zone_LightningBolt", Shape::Line(30.0, 2.0), FAR),
    scroll("LOOT_SCROLL_Confusion_7634cc33-d16b-4640-ba7c-8c6a26653591", "Target_Confusion", Shape::Burst(6.0), FAR).minded(),
    scroll("LOOT_SCROLL_BlackTentacles_e9fae419-8c7a-4d5d-950f-94675a2aff07", "Target_BlackTentacles", Shape::Burst(6.0), FAR).minded(),
    scroll("LOOT_SCROLL_HypnoticPattern_bdf15fb0-d9df-4509-ad70-42b5fad11971", "Target_HypnoticPattern", Shape::Burst(9.0), FAR).minded().living(),
    scroll("LOOT_SCROLL_Fear_4cdb2434-0ffa-4fb1-9c42-d6451978f35b", "Zone_Fear", Shape::Cone(9.0), 9.0).minded().living(),
    scroll("LOOT_SCROLL_StinkingCloud_0f0a7a12-1c77-423a-b16e-4a9a5480c05e", "Target_StinkingCloud", Shape::Burst(6.0), FAR).minded().living(),
    scroll("LOOT_SCROLL_Web_2eedb4ac-47fa-4039-9684-8b4bb0923a26", "Target_Web", Shape::Burst(4.0), FAR).minded(),
    scroll("LOOT_SCROLL_Shatter_2ad118cb-b11f-45ca-a206-7575bbbaccc6", "Target_Shatter", Shape::Burst(3.0), FAR),
    scroll("LOOT_SCROLL_CloudOfDaggers_33421d4f-1cac-4196-a85e-0b07bcb3ecf2", "Target_CloudOfDaggers", Shape::Burst(2.0), FAR).minded(),
    // (A square of five metres before its reader: aimed as a cone that long.)
    scroll("LOOT_SCROLL_Thunderwave_94caa680-50b8-46b1-b775-19150d783b2f", "Zone_Thunderwave", Shape::Cone(5.0), 5.0),
    scroll("LOOT_SCROLL_BurningHands_bc00df72-3c98-4bf2-9650-28e08f79b57c", "Zone_BurningHands", Shape::Cone(5.0), 5.0),
    scroll("LOOT_SCROLL_Grease_094c9b7f-0b7d-4813-92ea-7267afb62b07", "Target_Grease", Shape::Burst(4.0), FAR),
    scroll("LOOT_SCROLL_Disintegrate_3f737706-57ca-45e6-b0d1-45238da76329", "Projectile_Disintegrate", Shape::One, 9.0),
    scroll("LOOT_SCROLL_ChainLightning_13105f7d-55fa-4292-abfe-b9d80054b48e", "Projectile_ChainLightning", Shape::One, FAR),
    // (One held loses its turns, and every blow at it beside it lands hard.)
    scroll("LOOT_SCROLL_HoldMonster_d621c19f-d5c8-433c-bc75-7f2eb87d2f0a", "Target_HoldMonster", Shape::One, FAR).minded().living(),
    scroll("LOOT_SCROLL_DominatePerson_3b447e07-3e73-4906-9f7e-63a87e2da909", "Target_DominatePerson", Shape::One, FAR).humanoid().minded().living(),
    scroll("LOOT_SCROLL_FleshToStone_a9135751-3a8a-4070-9f3a-11d24d123a3f", "Target_FleshToStone", Shape::One, FAR).minded(),
    scroll("LOOT_SCROLL_IrresistibleDance_3c8db4fb-c10b-415d-b9cd-c3254265b778", "Target_IrresistibleDance", Shape::One, 9.0).minded().living(),
    scroll("LOOT_SCROLL_Banishment_82719943-71e0-4eb2-bc4f-c8c0dd02c47c", "Target_Banishment", Shape::One, FAR).minded(),
    scroll("LOOT_SCROLL_Polymorph_389da9ab-bee7-447c-9bed-f1021ddc94d4", "Target_Polymorph", Shape::One, FAR).minded(),
    scroll("LOOT_SCROLL_HoldPerson_5e077657-8b5e-4e69-ae2e-95eab691fa41", "Target_HoldPerson", Shape::One, FAR).humanoid().minded().living(),
    scroll("LOOT_SCROLL_Blight_e0ee9263-3740-44fe-80da-4315cb836aef", "Target_Blight", Shape::One, 9.0).living(),
    scroll("LOOT_SCROLL_PhantasmalKiller_3b802734-ad6e-45a4-988b-f7241636e5e9", "Target_PhantasmalKiller", Shape::One, FAR).minded().living(),
    scroll("LOOT_SCROLL_HideousLaughter_8bc1a0d8-af28-45b2-b1ca-1f15e3c47b1b", "Target_HideousLaughter", Shape::One, FAR).minded().living(),
    scroll("LOOT_SCROLL_Blindness_2c6caac0-1684-4324-abba-0b849a9add74", "Target_Blindness", Shape::One, FAR),
    scroll("LOOT_SCROLL_ScorchingRay_577a83c9-0bb7-4670-b0e9-d9a4738f6a0a", "Projectile_ScorchingRay", Shape::One, FAR),
    scroll("LOOT_SCROLL_ChromaticOrb_c6aef37e-bc4d-46e7-a963-15b4cd8163bd", "Projectile_ChromaticOrb", Shape::One, FAR),
    scroll("LOOT_SCROLL_ChromaticOrb_d338fcb9-aaf5-48b1-8333-2dd4d9f70e1b", "Projectile_ChromaticOrb", Shape::One, FAR),
    scroll("LOOT_SCROLL_AcidArrow_0fa4bdab-9ef1-4575-b063-b3e9d359d593", "Projectile_AcidArrow", Shape::One, FAR),
    scroll("LOOT_SCROLL_MagicMissile_945cd4f0-991b-4663-b72e-790d49fee27e", "Projectile_MagicMissile", Shape::One, FAR),
    scroll("LOOT_SCROLL_IceKnife_f26320fa-9a25-4f79-80fc-e356268cf474", "Projectile_IceKnife", Shape::Splash(2.0), FAR),
    scroll("LOOT_SCROLL_WitchBolt_e69f52a4-3d86-4f08-a9b4-c70ba4cc3070", "Projectile_WitchBolt", Shape::One, FAR).minded(),
    scroll("LOOT_SCROLL_RayOfSickness_22ef638a-206f-4874-8f68-e2a378df1158", "Projectile_RayOfSickness", Shape::One, FAR).living(),
    scroll("LOOT_SCROLL_PhantasmalForce_2eb2147d-5bcb-4b0e-ac73-b2a4d1deeb77", "Target_PhantasmalForce", Shape::One, FAR).minded().living(),
    scroll("LOOT_SCROLL_RayOfEnfeeblement_cd1da9c5-c9ea-4d2a-93ce-e201c97eded9", "Projectile_RayOfEnfeeblement", Shape::One, FAR).minded(),
    scroll("LOOT_SCROLL_CrownOfMadness_701a7df0-728e-494a-ab2f-146aed4e8c7f", "Target_CrownOfMadness", Shape::One, FAR).humanoid().minded().living(),
    scroll("LOOT_SCROLL_FireBolt_fdfe5d75-0e8b-47f8-b128-d57081cb8981", "Projectile_FireBolt", Shape::One, FAR).cantrip(),
    scroll("LOOT_SCROLL_RayOfFrost_f6cbfbb3-7eab-4f78-afde-073756c4e26d", "Projectile_RayOfFrost", Shape::One, FAR).cantrip(),
    scroll("LOOT_SCROLL_ChillTouch_79faf049-d503-46eb-a018-69e1975777d7", "Target_ChillTouch", Shape::One, FAR).cantrip().living(),
];

/// Those of one enemy bought for hard fights: the ones that take its turns or the most of its life.
const BOUGHT: [&str; 6] = ["Projectile_ChainLightning", "Target_HoldMonster", "Projectile_Disintegrate", "Target_Banishment", "Target_HoldPerson", "Target_IrresistibleDance"];

/// The scrolls bought for hard fights, and how many of each: the darts that strip a shield, the bursts that tell, then the best at one enemy.
pub(super) fn shopping() -> Vec<(&'static str, i64)> {
    let darts = std::iter::once((super::super::arts::DARTS_SCROLL, 6));
    let bursts = SCROLLS[..8].iter().map(|s| (s.template, 2));
    darts.chain(bursts).chain(SCROLLS.iter().filter(|s| BOUGHT.contains(&s.spell)).map(|s| (s.template, 2))).collect()
}

/// The templates of the scrolls read at enemies (handed round to those who read them: see `crate::play::pack`).
pub(crate) fn templates() -> Vec<&'static str> {
    SCROLLS.iter().map(|s| s.template).collect()
}

/// How far an enemy is at most for a scroll to be thought of, in metres.
const REACH: f64 = 18.0;
/// How many hit points an enemy has at least to be worth a scroll (the weak are struck down by anything).
const WORTH: i64 = 25;
/// How many hit points an enemy has at least to be worth a spell its reader keeps its mind on (a hold, a banishment).
const HOLD_WORTH: i64 = 35;
/// Those kept for the strong: four to six hundred gold each. (One of disintegration went on an ooze in the sewers, the day it was bought.)
const PRECIOUS: [&str; 5] = ["Projectile_ChainLightning", "Target_HoldMonster", "Projectile_Disintegrate", "Target_Banishment", "Target_IrresistibleDance"];
/// How many hit points an enemy has at least to be worth one of them.
const PRECIOUS_WORTH: i64 = 80;
/// Half a cone's angle, in radians (the game's cones are sixty degrees wide).
const HALF_CONE: f64 = std::f64::consts::FRAC_PI_6;
/// The spell that leaps on from the one it is read at, and how far at most, in metres (with some to spare).
const LEAPING: (&str, f64) = ("Projectile_ChainLightning", 20.0);
/// How far outside a cone, a line or a splash one of the party stands at least for it to be read, in metres.
const CLEAR: f64 = 1.5;
/// How far above or below its reader a cone or a line still strikes, in metres.
const HEIGHT: f64 = 3.0;

/// The scroll `who` reads now, the spell, its cost and the enemy it is read at, if any: it carries one, and an enemy
/// worth it is in reach and sight (see the module's notes for where each is read); a cantrip's only with `cantrips`
/// (its reader has no shot of its own).
pub(in crate::play::combat) fn pick(player: &mut Player, who: &str, foes: &[Foe], focus: &[&str], cantrips: bool) -> Result<Option<(&'static str, &'static str, Cost, String)>, BridgeError> {
    let near: Vec<&Foe> = foes.iter().filter(|e| e.seen && !e.asleep && e.distance <= REACH).collect();
    // (In the last lands any enemy is worth any of them: see [`super::spends`].)
    let free = super::spends(player, foes);
    if near.is_empty() || !(cantrips || free || near.iter().any(|e| e.hp >= WORTH)) {
        return Ok(None);
    }
    let carried = player.bridge.items_in_inventories(&SCROLLS.iter().map(|s| (s.template, who)).collect::<Vec<_>>())?;
    if !carried.iter().any(Option::is_some) {
        return Ok(None);
    }
    let minded = player.combat.concentrating.contains(guid(who));
    // (Where its reader and its friends stand: asked once, for the first scroll that goes by it.)
    let mut around: Option<(Pos, Vec<Pos>)> = None;
    for (scroll, item) in SCROLLS.iter().zip(carried) {
        if item.is_none() || (scroll.concentration && minded) || (scroll.cantrip && !cantrips) {
            continue;
        }
        let cost = Cost { action: true, range: Some(scroll.range), concentration: scroll.concentration, cooldown: Cooldown::None, ..Cost::default() };
        // (One that leaps is read at nobody near enough to whom the party spares for it to leap to them.)
        let clear = |e: &Foe| scroll.spell != LEAPING.0 || !player.combat.spared.iter().any(|at| flat_distance(*at, e.at) <= LEAPING.1);
        let fit: Vec<Foe> = foes.iter().filter(|e| !e.asleep && clear(e) && fits(scroll, &e.name) && super::super::arts::harms(scroll.spell, &e.name, foes)).cloned().collect();
        let enemy = match scroll.shape {
            Shape::Burst(radius) => tactics::blast_at(player, who, &fit, radius, scroll.range, free.then_some(1))?,
            Shape::One => single(scroll, &fit, focus, &[], free),
            Shape::Splash(_) | Shape::Cone(_) | Shape::Line(..) => {
                if around.is_none() {
                    let Some(here) = player.bridge.position(who)? else { return Ok(None) };
                    around = Some((here, tactics::friends(player, who, foes)?));
                }
                let Some((here, friends)) = around.as_ref() else { continue };
                // (Its reader is one of the friends: it stands in no cone of its own.)
                let others: Vec<Pos> = friends.iter().filter(|f| flat_distance(**f, *here) > 0.3).copied().collect();
                if matches!(scroll.shape, Shape::Splash(_)) {
                    single(scroll, &fit, focus, &others, free)
                } else {
                    swept(scroll.shape, *here, &fit, &others, if free { 1 } else { 2 })
                }
            }
        };
        if let Some(enemy) = enemy {
            return Ok(Some((scroll.template, scroll.spell, cost, enemy)));
        }
    }
    Ok(None)
}

/// The scroll of a burst `who` reads now where it catches `least` of `foes` or more and none of the party: the scroll, its spell, its
/// cost and the enemy it is read at, if its pack holds one (the best first; one its reader keeps its mind on only with its mind free).
pub(super) fn burst(player: &mut Player, who: &str, foes: &[Foe], least: usize) -> Result<Option<(&'static str, &'static str, Cost, String)>, BridgeError> {
    let bursts: Vec<(&Scroll, f64)> = SCROLLS.iter().filter_map(|s| if let Shape::Burst(radius) = s.shape { Some((s, radius)) } else { None }).collect();
    let carried = player.bridge.items_in_inventories(&bursts.iter().map(|(s, _)| (s.template, who)).collect::<Vec<_>>())?;
    let minded = player.combat.concentrating.contains(guid(who));
    for ((scroll, radius), item) in bursts.into_iter().zip(carried) {
        if item.is_none() || (scroll.concentration && minded) {
            continue;
        }
        let fit: Vec<Foe> = foes.iter().filter(|e| !e.asleep && fits(scroll, &e.name) && super::super::arts::harms(scroll.spell, &e.name, foes)).cloned().collect();
        let Some(enemy) = tactics::blast_at(player, who, &fit, radius, scroll.range, None)? else { continue };
        if fit.iter().find(|e| e.name == enemy).is_some_and(|at| super::crowd(&fit, at.at, radius).0 >= least) {
            let cost = Cost { action: true, range: Some(scroll.range), concentration: scroll.concentration, cooldown: Cooldown::None, ..Cost::default() };
            return Ok(Some((scroll.template, scroll.spell, cost, enemy)));
        }
    }
    Ok(None)
}

/// Whether `scroll` does anything to the enemy called `name`: a humanoid for a hold, none of the undead for poison.
fn fits(scroll: &Scroll, name: &str) -> bool {
    (!scroll.humanoid || tactics::humanoid(name)) && !(scroll.living && tactics::undead(name))
}

/// The enemy a scroll of one enemy is read at: in sight and reach and worth it, the one the party focuses first, else
/// the one with the most life (whatever life it has, where the party keeps nothing back: `free`); for one that splashes, none of the
/// `friends` within its splash.
fn single(scroll: &Scroll, foes: &[Foe], focus: &[&str], friends: &[Pos], free: bool) -> Option<String> {
    let least = if scroll.cantrip || free {
        1
    } else if PRECIOUS.contains(&scroll.spell) {
        PRECIOUS_WORTH
    } else if scroll.concentration {
        HOLD_WORTH
    } else {
        WORTH
    };
    let splash = if let Shape::Splash(radius) = scroll.shape { radius + CLEAR } else { 0.0 };
    let fit = |e: &&Foe| e.seen && e.distance <= scroll.range.min(REACH) && e.hp >= least && friends.iter().all(|f| flat_distance(*f, e.at) > splash);
    let focused = foes.iter().filter(fit).find(|e| focus.iter().any(|f| e.name.contains(f)));
    focused.or_else(|| foes.iter().filter(fit).max_by_key(|e| e.hp)).map(|e| e.name.clone())
}

/// Whether one standing `at` is struck by a cone or a line (`shape`) that starts `here` and is aimed `towards`, or
/// stands within `spare` metres of it.
fn struck(shape: Shape, here: Pos, towards: Pos, at: Pos, spare: f64) -> bool {
    let (dx, dz) = (towards[0] - here[0], towards[2] - here[2]);
    let (px, pz) = (at[0] - here[0], at[2] - here[2]);
    let long = dx.hypot(dz);
    if long < 0.1 || (at[1] - here[1]).abs() > HEIGHT {
        return false;
    }
    let along = (px * dx + pz * dz) / long;
    let across = (px * dz - pz * dx).abs() / long;
    match shape {
        Shape::Cone(length) => along > -spare && px.hypot(pz) <= length + spare && across <= along.max(0.0) * HALF_CONE.tan() + spare,
        Shape::Line(length, width) => along > -spare && along <= length + spare && across <= width / 2.0 + spare,
        _ => false,
    }
}

/// The enemy a cone or a line from `here` is aimed at: the one in sight and within it that lines up the most enemies
/// (`least` or more) with none of the `friends` in it or beside it; None when there is none.
fn swept(shape: Shape, here: Pos, foes: &[Foe], friends: &[Pos], least: usize) -> Option<String> {
    let length = match shape {
        Shape::Cone(length) | Shape::Line(length, _) => length.min(REACH),
        _ => return None,
    };
    let mut best: Option<(usize, i64, &Foe)> = None;
    for enemy in foes.iter().filter(|e| e.seen && e.distance <= length) {
        let caught: Vec<&Foe> = foes.iter().filter(|o| struck(shape, here, enemy.at, o.at, 0.0)).collect();
        if caught.len() < least || friends.iter().any(|f| struck(shape, here, enemy.at, *f, CLEAR)) {
            continue;
        }
        let life: i64 = caught.iter().map(|o| o.hp).sum();
        if best.is_none_or(|(n, hp, _)| (caught.len(), life) > (n, hp)) {
            best = Some((caught.len(), life, enemy));
        }
    }
    best.map(|(_, _, e)| e.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy of this name and life standing there, the reader at the origin.
    fn foe(name: &str, hp: i64, x: f64, z: f64) -> Foe {
        Foe { name: name.into(), distance: x.hypot(z), hp, seen: true, at: [x, 0.0, z], asleep: false, controller: false, level: 1, whole: 1, guard: 0 }
    }

    #[test]
    fn each_scroll_casts_a_spell_of_its_own() {
        for s in &SCROLLS {
            assert!(s.template.starts_with("LOOT_SCROLL_") && super::super::short(s.template).len() + 37 == s.template.len(), "{}", s.template);
            assert!(s.spell.contains('_') && s.range > 0.0 && s.range <= REACH, "{}", s.spell);
        }
        let templates: std::collections::BTreeSet<&str> = SCROLLS.iter().map(|s| s.template).collect();
        assert_eq!(templates.len(), SCROLLS.len(), "no scroll twice");
        let hold = SCROLLS.iter().find(|s| s.spell == "Target_HoldPerson").map(|s| s.humanoid && s.concentration && s.living);
        assert_eq!(hold, Some(true), "hold person: humanoids, the living, and the reader's mind");
        let areas = SCROLLS.iter().take_while(|s| !matches!(s.shape, Shape::One | Shape::Splash(_))).count();
        assert!(SCROLLS[areas..].iter().all(|s| matches!(s.shape, Shape::One | Shape::Splash(_))), "the scrolls of an area come first");
        let cantrips = SCROLLS.iter().rev().take_while(|s| s.cantrip).count();
        assert!(cantrips == 3 && SCROLLS.iter().filter(|s| s.cantrip).count() == 3, "the cantrips' come last");
    }

    #[test]
    fn a_cone_is_aimed_where_it_catches_enemies_and_none_of_the_party() {
        let cone = Shape::Cone(9.0);
        let foes = [foe("a", 30, 5.0, 0.0), foe("b", 30, 6.0, 1.0), foe("c", 30, -6.0, 0.0)];
        assert!(swept(cone, [0.0; 3], &foes, &[], 2).is_some(), "two enemies before the reader");
        assert_eq!(swept(cone, [0.0; 3], &foes, &[[4.0, 0.0, 0.5]], 2), None, "one of the party stands among them");
        assert!(swept(cone, [0.0; 3], &foes, &[[-3.0, 0.0, 0.0]], 2).is_some(), "one of the party behind the reader is clear of it");
        assert_eq!(swept(cone, [0.0; 3], &foes[1..], &[], 2), None, "one enemy is no crowd");
        assert!(!struck(cone, [0.0; 3], [5.0, 0.0, 0.0], [5.0, 0.0, 4.0], 0.0), "wide of a cone of sixty degrees");
        assert!(!struck(cone, [0.0; 3], [5.0, 0.0, 0.0], [5.0, 6.0, 0.0], 0.0), "on a ledge far above it");
    }

    #[test]
    fn a_line_is_narrow_and_long() {
        let line = Shape::Line(30.0, 2.0);
        assert!(struck(line, [0.0; 3], [5.0, 0.0, 0.0], [15.0, 0.0, 0.8], 0.0), "behind the one aimed at");
        assert!(!struck(line, [0.0; 3], [5.0, 0.0, 0.0], [15.0, 0.0, 1.5], 0.0), "beside the line");
        assert!(struck(line, [0.0; 3], [5.0, 0.0, 0.0], [15.0, 0.0, 1.5], CLEAR), "too near it for one of the party");
        let foes = [foe("a", 30, 5.0, 0.0), foe("b", 30, 12.0, 0.5)];
        assert_eq!(swept(line, [0.0; 3], &foes, &[], 2).as_deref(), Some("a"));
    }

    #[test]
    fn a_scroll_of_one_enemy_goes_to_one_worth_it() {
        let bolt = SCROLLS.iter().find(|s| s.spell == "Projectile_FireBolt").copied().unwrap();
        let ray = SCROLLS.iter().find(|s| s.spell == "Projectile_ScorchingRay").copied().unwrap();
        let hold = SCROLLS.iter().find(|s| s.spell == "Target_HoldMonster").copied().unwrap();
        let knife = SCROLLS.iter().find(|s| s.spell == "Projectile_IceKnife").copied().unwrap();
        let foes = [foe("rat", 8, 5.0, 0.0), foe("ogre", 30, 9.0, 0.0), foe("Skeleton", 60, 10.0, 0.0)];
        assert_eq!(single(&bolt, &foes[..1], &[], &[], false).as_deref(), Some("rat"), "a cantrip at anything");
        assert_eq!(single(&ray, &foes[..1], &[], &[], false), None, "no scroll for a rat");
        assert_eq!(single(&ray, &foes, &["ogre"], &[], false).as_deref(), Some("ogre"), "the one the party focuses");
        assert_eq!(single(&ray, &foes, &[], &[], false).as_deref(), Some("Skeleton"), "else the one with the most life");
        assert_eq!(single(&hold, &foes, &[], &[], false), None, "a dear one at nobody weak");
        assert_eq!(single(&hold, &[foe("ogre", 30, 9.0, 0.0), foe("Dragon", 120, 10.0, 0.0)], &[], &[], false).as_deref(), Some("Dragon"), "at one with much life");
        assert!(!fits(&hold, "Skeleton") && fits(&hold, "ogre"), "the undead are not held");
        assert_eq!(single(&knife, &foes[1..2], &[], &[[10.0, 0.0, 0.0]], false), None, "one of the party within the splash");
        assert_eq!(single(&knife, &foes[1..2], &[], &[[15.0, 0.0, 0.0]], false).as_deref(), Some("ogre"));
    }
}
