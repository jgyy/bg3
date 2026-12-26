//! The last stage of the last battle: the brain in its own mind, to be killed within five of its rounds or the game is lost
//! (`Act3c_END_BrainBattle.txt`: `END_MindCountdown`, thirty seconds of turns; bg3.wiki, Confront the Elder Brain).
//!
//! Every action goes into the brain: nobody is raised, warded, held or gone back to, and a caster throws whatever takes the most off this
//! one enemy, from its highest slot. The first try ended with ninety-eight of the brain's hit points left, two halts, two stage frights, a
//! scroll of revivify and three walks back to the party after it began (2026-12-22). Its three hit proxies stand in for it: a blow at one
//! is a blow at the brain (`AttachHitProxy`), so what the game refuses at one is thrown at the next (a caster out of a spell's reach of all flies nearer first). Its orbs burst at their turn's end and
//! take the platform and all on it with them: whoever stands on such a one walks or leaps to one no orb hangs over, before it strikes (what is struck at the brain halves the striker's step)
//! and once more after it. Six platforms make a ring about the brain, a walk from one to the next: who fights with a weapon goes to those.

use super::budget;
use super::closing;
use super::tactics::{self, Foe};
use super::{arts, can_cast, cast, Turn, LOG};
use serde_json::{json, Value};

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
/// What a mind flayer throws at it: the blast, and the hole that draws all about its middle to it.
pub(super) const FLAYERS: [&str; 2] = ["Target_MF_ConcentratedBlast", "Target_MF_BlackHole"];
/// How far from the hole's middle one of the party is not drawn to it, in metres.
const DRAWN: f64 = 11.0;
/// The mark of a turn in which one more action was found left than the bot had counted.
const ONE_MORE: &str = "mind:one more";
/// The mark of a turn in which no way off a doomed platform was found before the blow.
const STAYS: &str = "mind:stays";
/// The spells thrown at it.
const BOLTS: [Bolt; 15] = [
    // (A mind flayer's own, Orpheus's: the blast once a turn; the hole draws all about its middle to it, see [`strike`].)
    bolt(FLAYERS[0], 0, 31.0, 0.0, 9.0),
    bolt(FLAYERS[1], 0, 20.0, 0.0, 18.0),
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

/// The platforms of the brain's mind, the ring about the brain last.
const PLATFORMS: [&str; 17] = [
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
    "98ea3072-a835-862e-3c5b-f43bef56aea7",
    "afb0b7dc-17e3-89ac-31c0-19ef0afaa1fe",
    "17e4819b-1d1b-876c-2bdc-1db0aa8af71d",
    "23171853-c4e3-80e8-4717-62fecc9682ad",
    "75d2c2f6-242b-8b2b-5a96-9175321845d1",
];
/// The level the brain's mind is a part of, the middle of the brain in it, and how far from there it goes, in metres.
const ARENA: (&str, Pos, f64) = ("END_Main", [214.66, -60.74, 4259.01], 45.0);
/// How far from the brain's middle the platforms of the ring lie at most, in metres.
const RING: f64 = 6.0;
/// How near the brain's middle nobody flies past or lands, in metres. (Karlach, sent over the corner of the pit about it to a landing at 2.7 metres, fell in; the flights that ended at 3.4 and
/// more went well, 2026-12-26.)
const CLEAR: f64 = 3.0;
/// The status of all an orb is about to take with it.
const DOOMED: &str = "OBLITERATIONORB";
/// How near a platform's middle a walk has to end to be on it, in metres.
const ON_IT: f64 = 2.5;
/// How many of the platforms no orb hangs over are tried, the best first.
const TRIED: usize = 6;

/// A platform of the brain's mind.
#[derive(Debug, Clone, Copy)]
struct Platform {
    /// its GUID
    name: &'static str,
    /// its middle
    at: Pos,
    /// whether it stands, and no orb hangs over it
    safe: bool,
}

/// All the platforms, as they are now.
fn platforms(player: &Player) -> Result<Vec<Platform>, BridgeError> {
    let asks: Vec<Value> = PLATFORMS
        .iter()
        .flat_map(|p| {
            [json!({ "query": "GetPosition", "args": [p, null, null, null] }), json!({ "query": "HasActiveStatus", "args": [p, DOOMED, null] }), json!({ "query": "IsDestroyed", "args": [p, null] })]
        })
        .collect();
    let answers = player.bridge.batch(&asks)?;
    let of = |answer: &Value, i: usize| answer.get("args").and_then(|a| a.get(i)).and_then(Value::as_f64);
    Ok(PLATFORMS
        .iter()
        .zip(answers.chunks(3))
        .filter_map(|(name, told)| {
            let at = [of(&told[0], 1)?, of(&told[0], 2)?, of(&told[0], 3)?];
            Some(Platform { name, at, safe: of(&told[1], 2) != Some(1.0) && of(&told[2], 1) != Some(1.0) })
        })
        .collect())
}

/// Where nobody who flies in the brain's mind is to land: nowhere out of it.
#[derive(Debug, Default)]
pub(super) struct Pit(Vec<Platform>);

impl Pit {
    /// What is to be kept clear of by one who flies from `from`.
    pub(super) fn about(player: &Player, from: Pos) -> Result<Pit, BridgeError> {
        let here = player.state.level.as_deref() == Some(ARENA.0) && flat_distance(from, ARENA.1) <= ARENA.2;
        Ok(Pit(if here { platforms(player)? } else { Vec::new() }))
    }

    /// Whether a flight from `from` to `at` ends in it: on a platform that goes, or over the brain's own pit.
    pub(super) fn takes(&self, from: Pos, at: Pos) -> bool {
        let under = self.0.iter().min_by(|a, b| flat_distance(a.at, at).total_cmp(&flat_distance(b.at, at)));
        under.is_some_and(|platform| !platform.safe || passes(from, at, ARENA.1) < CLEAR)
    }
}

/// How near the straight way from `from` to `to` comes to `spot`, heights apart, in metres.
fn passes(from: Pos, to: Pos, spot: Pos) -> f64 {
    let (x, z) = (to[0] - from[0], to[2] - from[2]);
    let along = (((spot[0] - from[0]) * x + (spot[2] - from[2]) * z) / (x * x + z * z).max(0.01)).clamp(0.0, 1.0);
    flat_distance([from[0] + along * x, spot[1], from[2] + along * z], spot)
}

/// The platforms one at `from` leaves the one it stands on for, the best first: before its blow (`first`) one of the ring for who `fights` there and one within a spell's reach of the brain for
/// who does not, the nearest of those; after it the nearest of all.
fn ways_off(all: &[Platform], from: Pos, fights: bool, first: bool) -> Vec<Platform> {
    let own = all.iter().min_by(|a, b| flat_distance(a.at, from).total_cmp(&flat_distance(b.at, from))).map(|p| p.name);
    let mut ways: Vec<Platform> = all.iter().filter(|p| p.safe && Some(p.name) != own).copied().collect();
    let key = |p: &Platform| {
        let astray = match (first, fights) {
            (true, true) => (flat_distance(p.at, ARENA.1) - RING).max(0.0),
            (true, false) => (arts::apart(p.at, ARENA.1) - SHOT).max(0.0),
            _ => 0.0,
        };
        (astray, flat_distance(p.at, from))
    };
    ways.sort_by(|a, b| {
        let (a, b) = (key(a), key(b));
        a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
    });
    ways
}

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
    let throws = tactics::caster(who) || t.knows.as_ref().is_some_and(|known| known.contains(&EMPERORS) || known.contains(&FLAYERS[0]));
    if !inside(foes) || t.blows > 0 || t.silenced || !throws {
        return Ok(None);
    }
    // (The game's own count where the bot's is done: a spell it called failed, though it hurt the brain, left Gale the action for one more, 2026-12-26.)
    if t.actions == 0 && !t.used.iter().any(|u| u == ONE_MORE) && player.bridge.resource(who, "ActionPoint", 0)?.is_some_and(|left| left >= 1.0) {
        t.used.push(ONE_MORE.to_string());
        t.actions = 1;
    }
    if t.actions == 0 {
        return Ok(None);
    }
    let refused = t.refused as usize;
    let mut best: Option<(f64, &Bolt, budget::Cost, String)> = None;
    for bolt in &BOLTS {
        let Some(mark) = aim(foes, bolt.range, refused) else { continue };
        let Some(cost) = can_cast(player, who, t, bolt.spell, 0.0)? else { continue };
        // (The hole draws the party's own to it as well, into the pit about the brain.)
        if bolt.spell == FLAYERS[1] && story::party(player)?.iter().map(|member| player.bridge.distance(member, &mark.name)).collect::<Result<Vec<_>, _>>()?.into_iter().flatten().any(|d| d <= DRAWN) {
            continue;
        }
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

/// Brings `who` off a platform an orb is about to destroy, by a walk of the map or through the air: before its blow (`first`) to one it strikes from, after it to the nearest that stays. The
/// step, when one was ordered.
pub(super) fn off_the_orb(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64, first: bool) -> Result<Option<Step>, BridgeError> {
    let done = t.walks >= super::MAX_WALKS || first && t.used.iter().any(|u| u == STAYS);
    if !inside(foes) || done || !player.bridge.has_status(who, DOOMED)? {
        return Ok(None);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    let ways = ways_off(&platforms(player)?, from, !tactics::caster(who), first);
    for Platform { name, at, .. } in ways.iter().take(TRIED) {
        let off = flat_distance(from, *at);
        let step = story::chart::approach(player, who, *at, (movement - 0.2).max(0.0))?.filter(|step| flat_distance(*step, *at) <= ON_IT);
        if let Some(step) = step {
            if closing::steps_out(player, who, t, from, step)? {
                log_info!(LOG, "{who} walks off a platform an orb hangs over ({off:.0} m to the next)");
                return Ok(Some(Step::Acted("walked off a doomed platform".into())));
            }
        }
        if arts::over_to(player, who, t, name, *at, movement)? {
            return Ok(Some(Step::Acted("leapt off a doomed platform".into())));
        }
    }
    log_info!(LOG, "{who} stands on a platform an orb hangs over, and gets to none of the {} safe ones {}", ways.len(), if first { "before it strikes" } else { "this turn" });
    if first {
        t.used.push(STAYS.to_string());
    } else {
        t.walks = super::MAX_WALKS;
    }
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
    fn whoever_stands_under_an_orb_goes_where_it_can_strike_from() {
        let at = |name, x: f64, z: f64, safe| Platform { name, at: [x, -61.0, z], safe };
        let all = [at("under it", 219.9, 4260.4, false), at("ring, gone", 218.8, 4255.4, false), at("ring", 215.5, 4253.8, true), at("near", 224.4, 4253.4, true), at("far", 235.1, 4261.5, true)];
        let first = |fights, first| ways_off(&all, [220.8, -61.5, 4258.8], fights, first).first().map(|p| p.name);
        assert_eq!(first(true, true), Some("ring"), "who fights with a weapon");
        assert_eq!(first(false, true), Some("near"), "who throws, the nearest it has the brain in reach from");
        assert_eq!(first(true, false), Some("near"), "after the blow the nearest of all");
        assert_eq!(ways_off(&all, [235.0, -55.0, 4261.0], true, false).len(), 2, "not the one it stands on");
    }

    #[test]
    fn nobody_flies_over_the_brain_s_pit_or_to_what_goes() {
        let at = |x: f64, z: f64, safe| Platform { name: "", at: [x, -61.0, z], safe };
        let pit = Pit(vec![at(219.9, 4260.4, true), at(215.1, 4263.5, true), at(218.8, 4255.4, false)]);
        assert!(pit.takes([221.0, -60.0, 4262.7], [214.75, -61.4, 4261.75]), "Karlach's last");
        assert!(!pit.takes([232.8, -55.5, 4258.8], [217.8, -61.7, 4260.2]), "Orpheus's");
        assert!(pit.takes([232.8, -55.5, 4258.8], [218.5, -61.7, 4255.8]), "an orb hangs over it");
        assert!(pit.takes([221.0, -60.0, 4258.8], [209.0, -61.4, 4260.0]), "across to the other side");
        assert!(!Pit::default().takes([0.0; 3], [5.0, 0.0, 5.0]), "anywhere else");
    }

    #[test]
    fn a_spell_named_for_the_turn_is_one_of_the_bolts() {
        assert!(SPELLS.iter().chain(&FLAYERS).all(|s| BOLTS.iter().any(|b| b.spell == *s)));
    }
}
