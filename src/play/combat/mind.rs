//! The last stage of the last battle: the brain in its own mind, to be killed within five of its rounds or the game is lost
//! (`Act3c_END_BrainBattle.txt`: `END_MindCountdown`, thirty seconds of turns; bg3.wiki, Confront the Elder Brain).
//!
//! Every action goes into the brain: nobody is raised, warded, held or gone back to, and a caster throws whatever takes the most off this
//! one enemy, from its highest slot. The first try ended with ninety-eight of the brain's hit points left, two halts, two stage frights, a
//! scroll of revivify and three walks back to the party after it began (2026-12-22). Its three hit proxies stand in for it: a blow at one
//! is a blow at the brain (`AttachHitProxy`), so what the game refuses at one is thrown at the next (a caster out of a spell's reach of all flies nearer first). Its orbs burst at their turn's end and
//! take the platform and all on it with them: whoever has struck walks or leaps to one no orb hangs over.

use super::budget;
use super::closing;
use super::tactics::{self, Foe};
use super::{arts, can_cast, cast, Turn, LOG};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{story, Player, Step};

/// What the brain's name holds, and those of its hit proxies.
const BRAIN: [&str; 2] = ["S_END_MindBrain", "S_END_Netherbrain_HitboxProxy"];
/// How far most spells reach, in metres.
const SHOT: f64 = 18.0;
/// The highest slot a spell is thrown from.
const TOP: i64 = 6;

/// A spell thrown at the brain.
struct Bolt {
    /// the spell
    spell: &'static str,
    /// the level of the slot it takes at least
    level: i64,
    /// what it takes off the brain on the average, its saves (good but for dexterity) and misses counted
    hurt: f64,
    /// how much more for each level its slot is higher
    more: f64,
    /// from how far off it is thrown at most, in metres
    range: f64,
}

/// The spell `spell` from a slot of `level` on, that takes `hurt` off the brain and `more` for each level above, from `range` metres.
const fn bolt(spell: &'static str, level: i64, hurt: f64, more: f64, range: f64) -> Bolt {
    Bolt { spell, level, hurt, more, range }
}

/// The Emperor's chain lightning.
const EMPERORS: &str = "Projectile_END_Emperor_ChainLightning";
/// The spells thrown at it.
const BOLTS: [Bolt; 13] = [
    // (The Emperor's own, once a short rest and at no slot.)
    bolt(EMPERORS, 0, 39.0, 0.0, 18.0),
    bolt("Projectile_Disintegrate", 6, 56.0, 0.0, 18.0),
    bolt("Projectile_ChainLightning", 6, 39.0, 0.0, 18.0),
    bolt("Target_FlameStrike", 5, 30.0, 3.0, 18.0),
    bolt("Projectile_Fireball", 3, 24.5, 3.0, 18.0),
    bolt("Zone_LightningBolt", 3, 24.0, 3.0, 18.0),
    bolt("Target_IceStorm", 4, 20.0, 4.0, 18.0),
    bolt("Zone_ConeOfCold", 5, 20.0, 2.5, 8.0),
    bolt("Projectile_ScorchingRay", 2, 15.0, 5.0, 18.0),
    bolt("Projectile_MagicMissile", 1, 10.5, 3.5, 18.0),
    bolt("Projectile_GuidingBolt", 1, 10.0, 2.5, 18.0),
    bolt("Projectile_ChromaticOrb", 1, 9.7, 3.2, 18.0),
    bolt("Target_Blight", 4, 18.0, 2.2, 9.0),
];
/// The spells' names, for what a turn asks the game about (see [`tactics::known`]).
pub(super) const SPELLS: [&str; 3] = [EMPERORS, "Projectile_Disintegrate", "Target_Blight"];

/// The platforms of the brain's mind.
const PLATFORMS: [&str; 12] = [
    "2da5a0c4-62ca-88f2-3f60-20d38121806f",
    "398bc36d-2ced-8a8b-4912-2c9cbda4da37",
    "8bddcb2c-99a1-870b-30b0-2cca1722e3ef",
    "b9296fb4-6be8-8f9b-1b2c-b028b13b2236",
    "08d3956e-25cd-8c80-52a3-a468c4253b2f",
    "b766d97e-bfa2-89c4-5df1-5c7280aad288",
    "8e2f3234-191d-8e82-5165-42ac324dca32",
    "8b039516-e8c5-8b2b-3870-56825dc9c8d9",
    "2d4c079b-82c4-84a5-3747-a5e9c15cfeed",
    "203647d9-4dd0-87a4-4c7e-e380e3cfd12e",
    "e9298a75-1d23-8e5b-2404-d6bbe3216776",
    "cb8d4098-98ad-8054-2625-846d16835521",
];
/// The status of all an orb is about to take with it.
const DOOMED: &str = "OBLITERATIONORB";
/// How near a platform's middle one stands to be on it, in metres.
const ON_IT: f64 = 4.0;
/// How many of the platforms no orb hangs over are tried, the nearest first.
const TRIED: usize = 3;

/// Whether the enemy called `name` is the brain in its mind, or one of its hit proxies.
fn brain(name: &str) -> bool {
    BRAIN.iter().any(|part| name.contains(part))
}

/// Whether a fight against `foes` is the one in the brain's mind.
pub(super) fn inside(foes: &[Foe]) -> bool {
    foes.iter().any(|f| f.name.contains(BRAIN[0]))
}

/// Whether the fight against `foes` is the one in the brain's mind and no spell gets at the brain from here: neither it nor a proxy of it is in sight and in reach.
pub(super) fn out_of_shot(foes: &[Foe]) -> bool {
    inside(foes) && aim(foes, SHOT, 0).is_none()
}

/// Where a spell that reaches `range` metres is thrown after `refused` refusals this turn: its proxies first, then the brain itself, each in
/// sight and in range, one after the other. (The game refused every spell at the brain itself and took the next at a proxy, 2026-12-23.)
fn aim(foes: &[Foe], range: f64, refused: usize) -> Option<&Foe> {
    let mut marks: Vec<&Foe> = foes.iter().filter(|f| f.seen && f.distance <= range && brain(&f.name)).collect();
    marks.sort_by(|a, b| a.name.contains(BRAIN[0]).cmp(&b.name.contains(BRAIN[0])).then(a.distance.total_cmp(&b.distance)));
    (!marks.is_empty()).then(|| marks[refused % marks.len()])
}

/// Has `who`, a caster in the brain's mind, throw at it whatever takes the most off it now; the step, None where it has nothing but a
/// cantrip left, or the brain is not in sight.
pub(super) fn strike(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    let throws = tactics::caster(who) || t.knows.as_ref().is_some_and(|known| known.contains(&EMPERORS));
    if !inside(foes) || t.actions == 0 || t.blows > 0 || t.silenced || !throws {
        return Ok(None);
    }
    let refused = t.refused as usize;
    let mut best: Option<(f64, &Bolt, budget::Cost, String)> = None;
    for bolt in &BOLTS {
        let Some(mark) = aim(foes, bolt.range, refused) else { continue };
        let Some(cost) = can_cast(player, who, t, bolt.spell, 0.0)? else { continue };
        let cost = budget::dearest(player, who, &cost, TOP)?;
        let hurt = bolt.hurt + bolt.more * (cost.slot.unwrap_or(bolt.level) - bolt.level).max(0) as f64;
        if best.as_ref().is_none_or(|(most, ..)| hurt > *most) {
            best = Some((hurt, bolt, cost, mark.name.clone()));
        }
    }
    let Some((hurt, bolt, cost, mark)) = best else { return Ok(None) };
    log_info!(LOG, "{who} throws {} at {mark} (slot {}, about {hurt:.0} hit points off the brain)", bolt.spell, cost.slot.unwrap_or(0));
    player.combat.foes.insert(mark.clone());
    player.combat.strikes(player.state.round);
    cast(player, who, t, bolt.spell, &cost, &mark)?;
    Ok(Some(Step::Acted(format!("struck at {mark}"))))
}

/// Brings `who`, its action spent, off a platform an orb is about to destroy: to the nearest no orb hangs over, by a walk of the map or
/// through the air. The step, when one was ordered.
pub(super) fn off_the_orb(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64) -> Result<Option<Step>, BridgeError> {
    if !inside(foes) || t.walks >= super::MAX_WALKS || !player.bridge.has_status(who, DOOMED)? {
        return Ok(None);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    let mut safe: Vec<(f64, Pos, &str)> = Vec::new();
    for platform in PLATFORMS {
        let Some(at) = player.bridge.position(platform)? else { continue };
        if flat_distance(from, at) > ON_IT && !player.bridge.has_status(platform, DOOMED)? && !player.bridge.is("IsDestroyed", platform)? {
            safe.push((flat_distance(from, at), at, platform));
        }
    }
    safe.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (off, at, platform) in safe.iter().take(TRIED) {
        let step = story::chart::approach(player, who, *at, (movement - 0.2).max(0.0))?.filter(|step| flat_distance(*step, *at) <= ON_IT);
        if let Some(step) = step {
            if closing::steps_out(player, who, t, from, step)? {
                log_info!(LOG, "{who} walks off a platform an orb hangs over ({off:.0} m to the next)");
                return Ok(Some(Step::Acted("walked off a doomed platform".into())));
            }
        }
        if arts::over_to(player, who, t, platform, *at, movement)? {
            return Ok(Some(Step::Acted("leapt off a doomed platform".into())));
        }
    }
    log_info!(LOG, "{who} stands on a platform an orb hangs over, and gets to none of the {} safe ones this turn", safe.len());
    t.walks = super::MAX_WALKS;
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy in sight so far off.
    fn foe(name: &str, distance: f64) -> Foe {
        Foe { name: name.into(), distance, hp: 168, seen: true, at: [distance, 0.0, 0.0], asleep: false, controller: false, level: 1, whole: 1 }
    }

    #[test]
    fn the_brain_s_proxies_are_struck_first_and_itself_where_the_game_refuses_that() {
        let foes = [foe("S_END_Netherbrain_HitboxProxy_003_37f2b1cc", 12.0), foe("S_END_MindBrain_f8bb04a3", 14.0), foe("S_END_MindBattleHelper_be50f7cd", 3.0)];
        assert!(inside(&foes) && !inside(&foes[..1]));
        assert_eq!(aim(&foes, 18.0, 0).map(|f| f.distance), Some(12.0));
        assert_eq!(aim(&foes, 18.0, 1).map(|f| f.distance), Some(14.0));
        assert_eq!(aim(&foes, 18.0, 2).map(|f| f.distance), Some(12.0));
        assert!(aim(&foes, 9.0, 0).is_none(), "its helper is no mark");
        assert!(!out_of_shot(&foes));
        assert!(out_of_shot(&[foe("S_END_MindBrain_f8bb04a3", 23.0)]), "too far for a spell: nearer it first");
        assert!(!out_of_shot(&[foe("S_END_Dragon_823861a5", 23.0)]), "another fight");
    }

    #[test]
    fn a_spell_named_for_the_turn_is_one_of_the_bolts() {
        assert!(SPELLS.iter().all(|s| BOLTS.iter().any(|b| b.spell == *s)));
    }
}
