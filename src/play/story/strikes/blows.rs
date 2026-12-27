//! Blows by hand at things: struck from beside them, by all who stand there, and left off once they do nothing ("dont spam attack on something that does
//! not work", the user, 2026-12-23).

use std::time::{Duration, Instant};

use super::super::{chart, travel, Objective, ATTACK_RANGE, LOG};
use super::Shot;
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::things::{self, Way};
use crate::play::{Player, Step};

/// How many rounds of blows in a row that leave a thing as whole as it was it is given, before it is struck no more.
const IN_VAIN: u32 = 3;
/// How near a thing's middle one who strikes it by hand is to stand, and how near does where no walk leads nearer (big ones have theirs metres in).
const REACH: (f64, f64) = (1.5, 6.0);
/// How near a thing the others of the party are to stand to strike along, in metres, and by how much more than the one who leads the blows they may.
const BESIDE: (f64, f64) = (3.0, 1.0);

/// How near its middle a thing is struck past whatever stands about it, in metres: what is so near is the thing itself.
const AT_IT: f64 = 3.0;
/// How far one walks at most for a clear shot at a thing, in metres, and how near the spot is near enough.
const WALKS: (f64, f64) = (45.0, 1.0);
/// How much nearer the thing one goes who does not see it from where the map has the line open, in metres.
const NEARER: f64 = 3.0;
/// How long the walk to a clear shot may take.
const WALK_TIME: Duration = Duration::from_secs(20);
/// How much of the line to a thing, at its end, is the thing's own: rubble and doors are walls to the map themselves, in metres.
const OWN: f64 = 2.0;

/// Whether the level's map has nothing between one who stands `from` and the thing at `at` (None where the level has no map).
fn open_line(player: &Player, from: Pos, at: Pos) -> Option<bool> {
    let map = player.state.level.as_deref().and_then(|level| player.travel.chart.maps.peek(level))?;
    let long = flat_distance(from, at).max(0.1);
    let short = 1.0 - (OWN / long).min(0.5);
    Some(map.grid.open_line(from, [from[0] + (at[0] - from[0]) * short, from[1] + (at[1] - from[1]) * short, from[2] + (at[2] - from[2]) * short]))
}

/// Brings `who` to where nothing of the level's map stands between it and the thing `obj` it is to shoot at, the nearest such spot by its walk: the step, or None where it has a clear shot
/// already, or no spot has one. (Three spells and two arrows went into the wall before the barrel in the counsellor's way, and the party climbed the inn's yard for a minute to come at it:
/// "characters just cannot reach the barrel", the user, 2026-12-24.)
pub(super) fn vantage(player: &mut Player, o: &Objective, who: &str, obj: &str) -> Result<Option<Step>, BridgeError> {
    let (Some(from), Some(at)) = (player.bridge.position(who)?, player.bridge.position(obj)?) else { return Ok(None) };
    if flat_distance(from, at) <= AT_IT || o.stays && player.bridge.is("IsCharacter", obj)? {
        return Ok(None);
    }
    // (The map knows no thin wall: what it holds for open is asked of the game, and one who sees nothing from an open spot goes nearer.)
    let walled = open_line(player, from, at) == Some(false);
    let balked = player.story.shot.walled.as_deref().is_some_and(|thing| same(thing, obj));
    if !walled && !balked && player.bridge.sees(who, obj)? {
        return Ok(None);
    }
    let nearer = if walled { f64::MAX } else { flat_distance(from, at) - NEARER };
    let sought = player.story.shot.vantage.clone().filter(|(thing, ..)| same(thing, obj));
    let (spot, since) = match sought {
        Some((_, spot, since)) => (spot, since),
        None => {
            let spots: Vec<Pos> = chart::footholds(player, at, ATTACK_RANGE - 1.0, chart::FOOTHOLDS)
                .into_iter()
                .filter(|spot| (AT_IT..nearer).contains(&flat_distance(*spot, at)) && open_line(player, *spot, at) == Some(true))
                .collect();
            let ways = chart::walks_to(player, who, from, &spots)?.unwrap_or_default();
            let best = spots.iter().zip(ways).filter_map(|(spot, way)| way.filter(|way| *way <= WALKS.0).map(|way| (way, *spot))).min_by(|a, b| a.0.total_cmp(&b.0));
            match best {
                Some((way, _)) => log_info!(LOG, "{}: something stands between {who} and {obj}: it walks {way:.0} m to a clear shot at it ({} such spots)", o.name, spots.len()),
                None => log_info!(LOG, "{}: something stands between {who} and {obj}, and no spot with a clear shot is to be walked to", o.name),
            }
            let spot = best.map(|(_, spot)| spot);
            player.story.shot.vantage = Some((obj.to_string(), spot, Instant::now()));
            (spot, Instant::now())
        }
    };
    let Some(spot) = spot.filter(|spot| flat_distance(from, *spot) > WALKS.1 && since.elapsed() < WALK_TIME) else { return Ok(None) };
    let towards = format!("a clear shot at {obj}");
    player.travel.heading(&towards, o.name);
    if chart::hop(player, who, from, spot, &towards, o.name)? != Some(true) {
        travel::walk_to(player, who, spot, "bg3bot_stand")?;
    }
    Ok(Some(Step::Acted(format!("{}: walking to a clear shot", o.name))))
}

impl Shot {
    /// Whether `member` is off to where it shoots at a crystal or a wall from: not called back, nor waited for. (Wyll was sent to such a spot and called back to the party every two seconds,
    /// 2026-12-25: "stuck in secret chamber fix it", the user.)
    pub(in crate::play::story) fn sent_off(&self, member: &str) -> bool {
        self.sent.as_ref().is_some_and(|(sent, at)| same(sent, member) && at.elapsed() < LET_GO)
    }

    /// Whether the last rounds of blows at `obj`, which has `life` hit points now, did nothing to it: it is struck no more.
    pub(in crate::play::story) fn struck_in_vain(&self, obj: &str, life: Option<i64>) -> bool {
        self.blows.as_ref().is_some_and(|(at, had, rounds)| same(at, obj) && *had == life && *rounds >= IN_VAIN)
    }

    /// A round of blows at `obj` is ordered, which has `life` hit points before it.
    fn struck(&mut self, obj: &str, life: Option<i64>) {
        let before = self.blows.take().filter(|(at, had, _)| same(at, obj) && *had == life).map_or(0, |(_, _, rounds)| rounds);
        self.blows = Some((obj.to_string(), life, before + 1));
        self.blow = Some(Instant::now());
    }
}

/// Orders a round of blows at the thing `obj`: `who` and all of the party who stand beside it or have it in sight each do what harms it most, a blow, a shot or a cantrip (see
/// [`things::way`]). False, and nothing ordered, where the last rounds did nothing to it.
pub(in crate::play::story) fn round(player: &mut Player, who: &str, obj: &str, name: &str) -> Result<bool, BridgeError> {
    let life = player.bridge.hitpoints(obj)?;
    if player.story.shot.struck_in_vain(obj, life) {
        log_info!(LOG, "{name}: {IN_VAIN} rounds of blows did nothing to {obj} ({life:?} hit points): it is struck no more");
        return Ok(false);
    }
    let mut told = Vec::new();
    let members = crate::play::story::party(player)?;
    for member in std::iter::once(who.to_string()).chain(members.into_iter().filter(|m| !same(m, who))) {
        let Some(far) = player.bridge.distance(&member, obj)?.filter(|far| *far <= ATTACK_RANGE) else { continue };
        if player.bridge.hitpoints(&member)?.is_none_or(|hp| hp <= 0) {
            continue;
        }
        // (The host has come up to it as near as the map leads: what is big has its middle metres in.)
        let beside = far <= BESIDE.0 + BESIDE.1 || same(&member, who) && far <= REACH.1;
        let sees = player.bridge.sees(&member, obj)?;
        let Some((way, does)) = things::way(player, &member, obj, (beside, sees), |player, spell| player.story.shot.useless(spell, obj))? else { continue };
        let with = match &way {
            Way::Hand => {
                player.bridge.use_spell(&member, BY_HAND, obj)?;
                "a blow".to_string()
            }
            Way::Shot => {
                player.bridge.use_spell_here(&member, crate::play::combat::tactics::SHOT, obj)?;
                "a shot".to_string()
            }
            Way::Spell(spell) => {
                player.bridge.use_spell_here(&member, &spell.order, obj)?;
                spell.order.clone()
            }
        };
        told.push(format!("{member} with {with} ({does:.0})"));
    }
    // (Nothing the data know harms it: the game's own order is tried.)
    if told.is_empty() {
        player.bridge.attack(who, obj)?;
        told.push(format!("{who} as the game has it"));
    }
    log_info!(LOG, "{name}: {obj} is struck ({life:?} hit points) by {}", told.join(", "));
    player.story.shot.struck(obj, life);
    Ok(true)
}

/// Whether the last round of blows at `obj` has landed and harmed it: the next is struck at once, not when so many seconds are over.
pub(in crate::play::story) fn landed(player: &Player, obj: &str) -> Result<bool, BridgeError> {
    let shot = &player.story.shot;
    if shot.blow.is_none_or(|at| at.elapsed() < LANDS.div_f64(player.speed.max(1.0))) {
        return Ok(false);
    }
    let Some((_, had, _)) = shot.blows.as_ref().filter(|(at, ..)| same(at, obj)) else { return Ok(false) };
    Ok(player.bridge.hitpoints(obj)? != *had)
}

/// How long the blows of a round, and the bolts of those who stand farther off, take to land at the least.
const LANDS: Duration = Duration::from_millis(1500);

/// The blow with the weapon in hand at what stands beside one.
const BY_HAND: &str = "Target_MainHandAttack";

/// How near the ground right before a wall one stands who blasts it, in metres.
const BEFORE: f64 = 1.2;
/// How often one sent there is ordered on, and how long after the last such order nobody calls it back. (The game's own following takes one who stands idle back to the leader within half a
/// second: ordered on every 1.3 s, Wyll was on the ledge he was to shoot from and walked back up from it, 2026-12-25.)
const ORDERED_ON: Duration = Duration::from_millis(300);
/// (See [`ORDERED_ON`].)
const LET_GO: Duration = Duration::from_secs(3);

/// Breaks the way through the boards or the crumbling wall `obj` open: with the blast of force, which costs nothing and to which stone is weak, by whoever of the party knows it, then with
/// the weapons in hand. False once neither has done anything to it. (The game's own order to attack took the bow for it, from two metres off, and the shot failed at every one of nine
/// tries: the monastery's barricade stood whole, 2026-12-25.) The blast is cast from one of the `spots` before it, the next after two in vain: from round the corner, four of them went into the corner, and a stone wall
/// takes no harm of a blade ("still didnt manage to destroy wall fix it", the user, 2026-12-25).
pub(in crate::play::story) fn break_down(player: &mut Player, who: &str, obj: &str, spots: &[Pos], name: &str) -> Result<bool, BridgeError> {
    let life = player.bridge.hitpoints(obj)?;
    let vain = player.story.shot.blows.as_ref().filter(|(at, had, _)| same(at, obj) && *had == life).map_or(0, |(_, _, rounds)| *rounds);
    if vain >= 2 * IN_VAIN {
        log_info!(LOG, "{name}: {vain} rounds of blasts and blows did nothing to {obj} ({life:?} hit points): it is let be");
        return Ok(false);
    }
    let struck_just_now = player.story.shot.blow.is_some_and(|at| at.elapsed() < super::BLOW_EVERY.div_f64(player.speed.max(1.0)));
    let mut able = Vec::new();
    for member in crate::play::story::party(player)? {
        if player.bridge.hitpoints(&member)?.is_some_and(|hp| hp > 0) {
            able.push(member);
        }
    }
    // (What is out of an arm's reach of the host, a crystal on the rocks, is blasted alone.)
    let by_hand = player.bridge.distance(who, obj)?.is_some_and(|d| d <= BESIDE.0 + BESIDE.1);
    let mut caster = None;
    for member in &able {
        if caster.is_none() && player.bridge.has_spell(member, super::FORCE)? {
            caster = Some((member.clone(), super::FORCE.to_string()));
        }
    }
    // (Nobody knows the blast: whoever's shot or cantrip harms it most, where the blows by hand did nothing. The crystal of the first barrier before the Blood of Lathander was struck at from
    // behind the barrier six times over, each blow refused at once, and the Blood was given up, 2026-12-27.)
    if caster.is_none() && (!by_hand || vain > 0) {
        let mut most = 0.0;
        for member in &able {
            let shot = things::way(player, member, obj, (false, true), |player, spell| player.story.shot.useless(spell, obj))?;
            let Some((way, does)) = shot.filter(|(_, does)| *does > most) else { continue };
            let order = match way {
                Way::Hand => continue,
                Way::Shot => crate::play::combat::tactics::SHOT.to_string(),
                Way::Spell(spell) => spell.order.clone(),
            };
            (most, caster) = (does, Some((member.clone(), order)));
        }
    }
    player.story.shot.breaking = caster.is_some().then(|| (who.to_string(), obj.to_string(), spots.to_vec(), name.to_string(), Instant::now()));
    // (Between two shots too the caster is held where it shoots from.)
    if struck_just_now && (by_hand || caster.is_none()) {
        return Ok(true);
    }
    match caster {
        Some((caster, order)) if vain % 3 != 2 || !by_hand => {
            let Some(before) = spots.get((vain / 2) as usize % spots.len().max(1)).copied() else { return Ok(false) };
            // (Up to it first, by the map's way: over a jump, where the spot is on a ledge. Nobody calls it back meanwhile.)
            let off = player.bridge.position(&caster)?.map_or(0.0, |at| flat_distance(at, before).max((at[1] - before[1]).abs()));
            if off > BEFORE && player.story.shot.up_to.as_ref().is_none_or(|(at, round, since)| !same(at, obj) || *round != vain / 2 || since.elapsed() < WALK_TIME) {
                if player.story.shot.up_to.as_ref().is_none_or(|(at, round, _)| !same(at, obj) || *round != vain / 2) {
                    log_info!(LOG, "{name}: {caster} walks {off:.0} m to where {obj} is blasted from");
                    player.story.shot.up_to = Some((obj.to_string(), vain / 2, Instant::now()));
                }
                if player.story.shot.sent.as_ref().is_none_or(|(member, at)| !same(member, &caster) || at.elapsed() >= ORDERED_ON) {
                    player.story.shot.sent = Some((caster.clone(), Instant::now()));
                    if same(&caster, who) || chart::lead(player, &caster, before)? != Some(true) {
                        travel::walk_to(player, &caster, before, "bg3bot_stand")?;
                    }
                }
                return Ok(true);
            }
            player.story.shot.sent = Some((caster.clone(), Instant::now()));
            if struck_just_now {
                return Ok(true);
            }
            // (What only that spot sees is not shot at from another: the next is tried.)
            if off > BEFORE && !by_hand {
                log_info!(LOG, "{name}: {caster} does not get to where {obj} is blasted from ({off:.0} m off)");
                (0..2).for_each(|_| player.story.shot.struck(obj, life));
                return Ok(true);
            }
            log_info!(LOG, "{name}: {caster} casts {order} at {obj} ({life:?} hit points)");
            if order == super::FORCE {
                player.bridge.use_spell(&caster, &order, obj)?;
            } else {
                player.bridge.use_spell_here(&caster, &order, obj)?;
            }
        }
        _ => {
            able.retain(|member| same(member, who) || player.bridge.distance(member, obj).ok().flatten().is_some_and(|d| d <= BESIDE.0 + BESIDE.1));
            log_info!(LOG, "{name}: {} strikes {obj} by hand ({life:?} hit points)", able.join(", "));
            for member in &able {
                player.bridge.use_spell(member, BY_HAND, obj)?;
            }
        }
    }
    player.story.shot.struck(obj, life);
    Ok(true)
}

/// Goes on with the breaking of a way through that is under way ([`break_down`]), at every step until the thing is broken or let be: the step, or None while none is. (Seen to only as often as
/// the host, stood before the barrier, was found not to get on, every 1.3 s, the caster was led off by the game's own following each time.)
pub(in crate::play::story) fn go_on(player: &mut Player, name: &str) -> Result<Option<Step>, BridgeError> {
    let Some((who, obj, spots, by, since)) = player.story.shot.breaking.take() else { return Ok(None) };
    if by != name || since.elapsed() > LET_GO || player.state.in_combat() || player.bridge.hitpoints(&obj)?.is_none_or(|life| life <= 0) {
        return Ok(None);
    }
    Ok(break_down(player, &who, &obj, &spots, &by)?.then(|| Step::Acted(format!("{by}: breaking a way through"))))
}

/// Whether `who` has the thing `obj` in sight, by the game and with nothing of the level's map between them, within a shot of it.
fn clear_shot(player: &Player, who: &str, obj: &str) -> Result<bool, BridgeError> {
    let (Some(from), Some(at)) = (player.bridge.position(who)?, player.bridge.position(obj)?) else { return Ok(false) };
    Ok(flat_distance(from, at) < ATTACK_RANGE && open_line(player, from, at) == Some(true) && player.bridge.sees(who, obj)?)
}

/// Orders `who`'s blow at `obj` for the objective `o`: a thing is shot at where the shot is clear and harms it, else walked up to first. False once blows do nothing to it: the objective is given up. (The rusted
/// statue of the sunset, loosened by the first blast at it, was struck at for a minute more, its step done by the statue's facing alone: the user, 2026-12-20,
/// "character standing there doing nothing". The barrel in the counsellor's way was struck at ten times over from a ledge ten metres off, and whole still.)
pub(in crate::play::story) fn strike(player: &mut Player, o: &Objective, who: &str, obj: &str) -> Result<bool, BridgeError> {
    if player.bridge.is("IsCharacter", obj)? {
        log_info!(LOG, "{}: {who} attacks {obj}", o.name);
        player.bridge.attack(who, obj)?;
        player.story.shot.blow = Some(Instant::now());
        return Ok(true);
    }
    let life = player.bridge.hitpoints(obj)?;
    let tried = player.story.shot.blows.as_ref().is_some_and(|(at, had, _)| same(at, obj) && *had == life);
    if (tried || !clear_shot(player, who, obj)?) && !travel::walk_up(player, who, obj, REACH.0, REACH.1, o.name)? {
        return Ok(true);
    }
    if round(player, who, obj, o.name)? {
        return Ok(true);
    }
    player.story.give_up(o.name);
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_no_blow_harms_is_left_after_three_rounds() {
        let mut shot = Shot::default();
        for _ in 0..IN_VAIN {
            assert!(!shot.struck_in_vain("S_Barrel", Some(35)), "struck still");
            shot.struck("S_Barrel", Some(35));
        }
        assert!(shot.struck_in_vain("S_Barrel", Some(35)), "whole after three rounds");
        assert!(!shot.struck_in_vain("S_Barrel", Some(12)), "the last round harmed it");
        assert!(!shot.struck_in_vain("S_Door", Some(35)), "another thing");
        shot.struck("S_Barrel", Some(12));
        assert!(!shot.struck_in_vain("S_Barrel", Some(12)), "counted afresh once harmed");
    }
}
