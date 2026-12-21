//! The party kept together in a fight: no member walks off from the others, and one that stands far from all of them is called back. (The user,
//! 2026-12-20: "i dont want battle to be separated"; 2026-12-21: "i dont want party members separated during battle fix it thanks": the leash was
//! thirty metres, and what stood beyond it was never called back.)

use super::{beside, free_blows, stage, standing, steps_out};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::tactics::Foe;
use crate::play::combat::{arts, can_cast, cast, tactics, Turn, LEAST_WALK, LOG, MAX_WALKS};
use crate::play::{story, Player};

/// How far from every one of the party's other members a member does not walk in a fight, in metres (height counted: a floor off is far).
const PARTY_LEASH: f64 = 12.0;

/// How far from every one of the others a member does not walk in a fight against a crowd, in metres: a crowd takes apart whoever stands off from the
/// rest (the cloister's two dozen cut the party up one by one, a dasher among them chasing a different far target each round, 2026-12-21).
const CROWD_LEASH: f64 = 10.0;
/// How many enemies make a crowd for the leash.
const CROWD: usize = 8;
/// How much farther than the leash a member stands from the others before it is called back, in metres (a step beyond is no straying).
const SLACK: f64 = 3.0;

/// The party leash in a fight against `foes` enemies: [`CROWD_LEASH`] against a crowd, else [`PARTY_LEASH`].
pub(super) fn leash(foes: usize) -> f64 {
    if foes >= CROWD {
        CROWD_LEASH
    } else {
        PARTY_LEASH
    }
}

/// The nearest of `allies` to `p` and how far it is (height counted).
fn nearest(allies: &[Pos], p: Pos) -> Option<(f64, Pos)> {
    allies.iter().map(|a| ((flat_distance(*a, p).powi(2) + (a[1] - p[1]).powi(2)).sqrt(), *a)).min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Whether a walk from `from` to `at` leaves the walker farther than `leash` from every one of `allies` (those standing and able),
/// and farther than it stands from the nearest now: a walk back to them is none that leaves them. Nobody to leave: it does not.
pub(super) fn leaves_the_party(allies: &[Pos], from: Pos, at: Pos, leash: f64) -> bool {
    let far = |p: Pos| nearest(allies, p).map_or(0.0, |(d, _)| d);
    !allies.is_empty() && far(at) > leash && far(at) > far(from)
}

/// Whether a move of `who`'s from `from` to `at` (a flight, a leap, a step through the air) leaves the party in a fight against `foes` enemies.
pub(in crate::play::combat) fn strays(player: &mut Player, who: &str, foes: usize, from: Pos, at: Pos) -> Result<bool, BridgeError> {
    Ok(leaves_the_party(&standing(player, who)?, from, at, leash(foes)))
}

/// The share of its hit points at or under which a member is hurt: it leaves the fight's front ([`ebb`]).
const HURT: f64 = 0.3;
/// How many enemies make a crowd a hurt member leaves the front of.
const EBB_CROWD: usize = 3;
/// The action that lets a member walk out of an enemy's reach without its free blow, and the status it gives.
const DISENGAGE: (&str, &str) = ("Shout_Disengage", "DISENGAGE");
/// The action that makes every blow at its taker a disadvantaged one, for a turn.
const DODGE: &str = "Shout_Dodge";

/// Takes a hurt member (at [`HURT`] of its hit points or less, in a fight against [`EBB_CROWD`] enemies or more) out of the front: to the objective's staging spot where it
/// has one (it disengages first where an enemy stands in its reach, then falls back as far as its turn goes), else it dodges with its action. Where its turn has been left
/// with nothing to do the party's near-dead stood in the thick of two dozen cultists and fell one by one, drinking a potion a turn (the cloister, 2026-12-21).
/// Whether it did something.
fn ebb(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64) -> Result<bool, BridgeError> {
    let (Some(hp), Some(max)) = (player.bridge.hitpoints(who)?, player.bridge.max_hitpoints(who)?) else { return Ok(false) };
    if hp <= 0 || max <= 0 || hp as f64 > max as f64 * HURT || foes.len() < EBB_CROWD || t.freeing || t.walks >= MAX_WALKS {
        return Ok(false);
    }
    let in_reach = foes.iter().any(|e| e.seen && e.distance <= tactics::MELEE_REACH);
    let staged = t.objective.flatten().is_some_and(|o| o.stage.is_some());
    if staged && in_reach && !player.bridge.has_status(who, DISENGAGE.1)? {
        if t.actions == 0 {
            return Ok(false);
        }
        if let Some(cost) = can_cast(player, who, t, DISENGAGE.0, 0.0)? {
            log_info!(LOG, "{who} disengages ({hp} of {max} hit points), to fall back from the front");
            cast(player, who, t, DISENGAGE.0, &cost, who)?;
            return Ok(true);
        }
    }
    if staged && stage(player, who, t, foes, movement, true)? {
        return Ok(true);
    }
    if t.actions > 0 && in_reach {
        if let Some(cost) = can_cast(player, who, t, DODGE, 0.0)? {
            log_info!(LOG, "{who} dodges ({hp} of {max} hit points): nothing better is to be done");
            cast(player, who, t, DODGE, &cost, who)?;
            return Ok(true);
        }
    }
    Ok(false)
}

/// The nearest of `allies` and its distance, where `from` stands beyond the leash and its slack from every one of them (None where it does not, or
/// nobody else is standing).
fn adrift(allies: &[Pos], from: Pos, leash: f64) -> Option<(f64, Pos)> {
    nearest(allies, from).filter(|(d, _)| *d > leash + SLACK)
}

/// Calls `who` back to the party when it stands beyond the leash and its slack from every other member able to stand: the map's way towards the
/// nearest of them, as far as its turn's movement goes (a dash first where that does not bring it back within the leash and an action is left).
/// Not for one with an enemy in its reach (the walk would draw its free blow, it strikes), one whose walk passes an able enemy, nor where the
/// walkthrough has the fight guard somebody (the guard stands by them wherever they are). Whether a step was ordered.
pub(in crate::play::combat) fn regroup(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64) -> Result<bool, BridgeError> {
    if ebb(player, who, t, foes, movement)? {
        return Ok(true);
    }
    let walk = movement - 0.2;
    if t.freeing || t.walks >= MAX_WALKS || walk < LEAST_WALK || foes.iter().any(beside) || !player.combat.guarded.is_empty() {
        return Ok(false);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(false) };
    let leash = leash(foes.len());
    let Some((apart, ally)) = adrift(&standing(player, who)?, from, leash) else { return Ok(false) };
    if apart - walk > leash && !t.dashed && t.actions > 0 {
        if let Some((dash, cost)) = arts::dash(player, who, t)? {
            t.dashed = true;
            log_info!(LOG, "{who} dashes back to the party ({apart:.0} m from the nearest of them, the leash is {leash:.0})");
            cast(player, who, t, dash, &cost, who)?;
            return Ok(true);
        }
    }
    let Some(at) = story::chart::approach(player, who, ally, walk)? else { return Ok(false) };
    if free_blows(foes, from, at) > 0 || !steps_out(player, who, t, from, at)? {
        return Ok(false);
    }
    log_info!(LOG, "{who} falls back to the party ({apart:.0} m from the nearest of them, the leash is {leash:.0}; {walk:.0} m of the way now)");
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_that_takes_a_member_far_from_all_the_others_leaves_the_party() {
        let allies = [[0.0, 0.0, 0.0], [5.0, 0.0, 3.0]];
        // (Near them, or walking back to them: not leaving.)
        let few = leash(2);
        assert!(!leaves_the_party(&allies, [10.0, 0.0, 0.0], [14.0, 0.0, 0.0], few));
        assert!(!leaves_the_party(&allies, [60.0, 0.0, 0.0], [45.0, 0.0, 0.0], few));
        // (Out of reach of them all: leaving. A floor far above counts as far.)
        assert!(leaves_the_party(&allies, [10.0, 0.0, 0.0], [45.0, 0.0, 0.0], few));
        assert!(leaves_the_party(&allies, [10.0, 0.0, 0.0], [10.0, 40.0, 0.0], few));
        // (Alone: nobody to leave.)
        assert!(!leaves_the_party(&[], [0.0; 3], [100.0, 0.0, 0.0], few));
        // (Against a crowd the leash is shorter: seventeen metres off the rest is leaving, where against two it is not.)
        assert!(!leaves_the_party(&allies, [10.0, 0.0, 0.0], [16.0, 0.0, 6.0], leash(2)));
        assert!(leaves_the_party(&allies, [10.0, 0.0, 0.0], [18.0, 0.0, 6.0], leash(CROWD)));
        assert!(!leaves_the_party(&allies, [10.0, 0.0, 0.0], [16.0, 0.0, 6.0], leash(2)));
    }

    #[test]
    fn a_member_beyond_the_leash_and_its_slack_is_adrift_and_makes_for_the_nearest() {
        let allies = [[0.0, 0.0, 0.0], [30.0, 0.0, 0.0]];
        assert_eq!(adrift(&allies, [8.0, 0.0, 0.0], PARTY_LEASH), None, "near the first");
        assert_eq!(adrift(&allies, [PARTY_LEASH + SLACK, 0.0, 0.0], PARTY_LEASH), None, "at the slack's edge: not straying yet");
        assert_eq!(adrift(&allies, [0.0, 0.0, 20.0], PARTY_LEASH).map(|(_, a)| a), Some([0.0; 3]), "off at one side: the nearest is the first");
        assert_eq!(adrift(&allies, [30.0, 0.0, 25.0], PARTY_LEASH).map(|(_, a)| a), Some([30.0, 0.0, 0.0]), "off at the other");
        assert_eq!(adrift(&[], [100.0, 0.0, 0.0], PARTY_LEASH), None, "alone: nobody to go back to");
        assert!(adrift(&allies, [0.0, 0.0, 14.0], CROWD_LEASH).is_some(), "the crowd's leash is shorter");
        assert!(adrift(&allies, [0.0, 0.0, 14.0], PARTY_LEASH).is_none());
    }
}
