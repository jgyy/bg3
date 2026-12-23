//! Blows by hand at things: struck from beside them, by all who stand there, and left off once they do nothing ("dont spam attack on something that does
//! not work", the user, 2026-12-23).

use std::time::Instant;

use super::super::{travel, Objective, LOG};
use super::Shot;
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::Player;

/// How many rounds of blows in a row that leave a thing as whole as it was it is given, before it is struck no more.
const IN_VAIN: u32 = 3;
/// How near a thing's middle one who strikes it by hand is to stand, and how near does where no walk leads nearer (big ones have theirs metres in).
const REACH: (f64, f64) = (1.5, 6.0);
/// How near a thing the others of the party are to stand to strike along, in metres, and by how much more than the one who leads the blows they may.
const BESIDE: (f64, f64) = (3.0, 1.0);

impl Shot {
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

/// Orders a round of blows at the thing `obj`, by `who` and by all of the party who stand beside it. False, and nothing ordered, where the last rounds did
/// nothing to it.
pub(in crate::play::story) fn round(player: &mut Player, who: &str, obj: &str, name: &str) -> Result<bool, BridgeError> {
    let life = player.bridge.hitpoints(obj)?;
    if player.story.shot.struck_in_vain(obj, life) {
        log_info!(LOG, "{name}: {IN_VAIN} rounds of blows did nothing to {obj} ({life:?} hit points): it is struck no more");
        return Ok(false);
    }
    let near = player.bridge.distance(who, obj)?.map_or(BESIDE.0, |d| (d + BESIDE.1).max(BESIDE.0));
    let mut strikers = vec![who.to_string()];
    for member in crate::play::story::party(player)? {
        if !same(&member, who) && player.bridge.distance(&member, obj)?.is_some_and(|d| d <= near) && player.bridge.hitpoints(&member)?.is_some_and(|hp| hp > 0) {
            strikers.push(member);
        }
    }
    log_info!(LOG, "{name}: {} attacks {obj} ({life:?} hit points)", strikers.join(", "));
    for striker in &strikers {
        player.bridge.attack(striker, obj)?;
    }
    player.story.shot.struck(obj, life);
    Ok(true)
}

/// Orders `who`'s blow at `obj` for the objective `o`: a thing is walked up to first. False once blows do nothing to it: the objective is given up. (The rusted
/// statue of the sunset, loosened by the first blast at it, was struck at for a minute more, its step done by the statue's facing alone: the user, 2026-12-20,
/// "character standing there doing nothing". The barrel in the counsellor's way was struck at ten times over from a ledge ten metres off, and whole still.)
pub(in crate::play::story) fn strike(player: &mut Player, o: &Objective, who: &str, obj: &str) -> Result<bool, BridgeError> {
    if player.bridge.is("IsCharacter", obj)? {
        log_info!(LOG, "{}: {who} attacks {obj}", o.name);
        player.bridge.attack(who, obj)?;
        player.story.shot.blow = Some(Instant::now());
        return Ok(true);
    }
    if !travel::walk_up(player, who, obj, REACH.0, REACH.1, o.name)? {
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
