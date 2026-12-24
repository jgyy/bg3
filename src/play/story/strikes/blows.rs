//! Blows by hand at things: struck from beside them, by all who stand there, and left off once they do nothing ("dont spam attack on something that does
//! not work", the user, 2026-12-23).

use std::time::{Duration, Instant};

use super::super::{chart, travel, Objective, ATTACK_RANGE, LOG};
use super::Shot;
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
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
    if o.stays || flat_distance(from, at) <= AT_IT || open_line(player, from, at) != Some(false) {
        return Ok(None);
    }
    let sought = player.story.shot.vantage.clone().filter(|(thing, ..)| same(thing, obj));
    let (spot, since) = match sought {
        Some((_, spot, since)) => (spot, since),
        None => {
            let spots: Vec<Pos> =
                chart::footholds(player, at, ATTACK_RANGE - 1.0, chart::FOOTHOLDS).into_iter().filter(|spot| flat_distance(*spot, at) > AT_IT && open_line(player, *spot, at) == Some(true)).collect();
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
        if !same(&member, who)
            && player.bridge.distance(&member, obj)?.is_some_and(|d| d <= near)
            && player.bridge.hitpoints(&member)?.is_some_and(|hp| hp > 0)
            && (near <= BESIDE.0 + BESIDE.1 || clear_shot(player, &member, obj)?)
        {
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

/// Whether `who` has nothing of the level's map between itself and the thing `obj`, within a shot of it.
fn clear_shot(player: &Player, who: &str, obj: &str) -> Result<bool, BridgeError> {
    let (Some(from), Some(at)) = (player.bridge.position(who)?, player.bridge.position(obj)?) else { return Ok(false) };
    Ok(flat_distance(from, at) < ATTACK_RANGE && open_line(player, from, at) == Some(true))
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
