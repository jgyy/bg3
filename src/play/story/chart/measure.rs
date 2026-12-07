//! How far the map's way leads: whether it gets to a target, and how long a walk it is.

use std::time::Duration;

use super::{kept_off, leap, ready, shut_secrets, usable, way_to};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::map::route::{Leg, Route};
use crate::play::Player;

/// How far short of its target a way may end and still get there.
const THERE: f64 = 6.0;
/// A stretch longer than this is a door that sets its user down elsewhere.
const LEAP: f64 = 25.0;
/// What using such a door counts as, in metres.
const DOOR_USED: f64 = 10.0;
/// How long a spot where the party was turned back is kept clear of.
pub(super) const TURNED_AGE: Duration = Duration::from_secs(900);
/// How wide about it, in metres.
const TURNED_BERTH: i32 = 5;

/// The spots about `at`, a metre apart, kept off to keep every walk clear of it.
pub(super) fn around(at: Pos) -> impl Iterator<Item = Pos> {
    (-TURNED_BERTH..=TURNED_BERTH).flat_map(move |east| {
        (-TURNED_BERTH..=TURNED_BERTH).filter(move |north| east * east + north * north <= TURNED_BERTH * TURNED_BERTH).map(move |north| [at[0] + f64::from(east), at[1], at[2] + f64::from(north)])
    })
}

/// The map's way from `from` to `to` for `who` (None when the level has no map or the walker stands off it).
fn way(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<Option<Route>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(None) };
    let jumps = leap(player, who)?;
    // (The secret doors and walls that stand shut across the map's way are kept off here as they are in the walk itself:
    // else a tile the walk's way cannot reach is one the measure says it can.)
    shut_secrets(player, from)?;
    way_to(player, who, &map, from, to, &kept_off(player, &map.grid), &[], jumps)
}

/// How far from `to` the map's way from `from` ends, for `who`: about nothing when a walk (with its ladders and
/// jumps, jumps down where no fall hurts among them) leads there, a long way when none does (an island, a cellar
/// entered through a door that is no walk). None when the level has no map or the walker stands off it.
pub fn short_of(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<Option<f64>, BridgeError> {
    Ok(way(player, who, from, to)?.map(|way| way.short))
}

/// Whether a spot lies in, or right by, one of the deadly spaces of the level read last (the ground the map took off is the
/// engine's still).
pub fn deadly_at(player: &Player, at: Pos) -> bool {
    player.travel.chart.maps.peek(&player.travel.chart.fixtures.level).is_some_and(|map| map.grid.deadly(at, at))
}

/// How far down a jump goes to be a drop the walker might not climb back up (what a ledge jump up clears, 2.2 m, is no
/// drop that matters: the way back is searched for all the same).
const DROP: f64 = 1.5;

/// The first drop or passage on a way from `from` that is easily one way: where it is jumped or used from and where it comes
/// out (a drop down, or a door or teleport ladder that sets its user down elsewhere).
fn first_drop(from: Pos, legs: &[Leg]) -> Option<(Pos, Pos)> {
    let mut before = from;
    for leg in legs {
        match leg {
            Leg::Jump(landing) if before[1] - landing[1] > DROP => return Some((before, *landing)),
            Leg::Use(_, far) if flat_distance(before, *far) > LEAP => return Some((before, *far)),
            Leg::Walk(p) | Leg::Use(_, p) | Leg::Jump(p) => before = *p,
        }
    }
    None
}

/// Whether the walk from `from` to `to` can be walked back: false where it drops down or through a door that leads elsewhere
/// (a jump down or a door no walk, ladder or jump up leads back from, as the map and the jumps banned stand now) into ground
/// that holds no way back to where it was jumped or used from, a pit the walker would stand in for good (the explorer once dropped 3 m into one, 160 m² of ground,
/// for a tile at its foot). A player does not jump into a hole he cannot climb out of. None when the level has no map or
/// no way leads to `to` at all.
pub fn comes_back(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<Option<bool>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(None) };
    let Some(found) = way(player, who, from, to)? else { return Ok(None) };
    let Some((takeoff, landing)) = first_drop(from, &found.legs) else { return Ok(Some(true)) };
    let jumps = leap(player, who)?;
    shut_secrets(player, from)?;
    let back = way_to(player, who, &map, landing, takeoff, &kept_off(player, &map.grid), &[], jumps)?;
    Ok(Some(back.is_some_and(|back| back.short <= THERE)))
}

/// How long a walk the map's way from `from` to `to` is, for `who`, in metres; None when no way gets there.
pub fn walk_length(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<Option<f64>, BridgeError> {
    Ok(way(player, who, from, to)?.filter(|way| way.short <= THERE).map(|way| length(from, &way.legs)))
}

/// How far the walk from `from` to each of `spots` is for `who`, where one gets there (None when the level has no
/// map or the walker stands off it).
pub fn walks_to(player: &mut Player, who: &str, from: Pos, spots: &[Pos]) -> Result<Option<Vec<Option<f64>>>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(None) };
    let jumps = leap(player, who)?;
    shut_secrets(player, from)?;
    let links = usable(player)?;
    let no_jump = player.travel.chart.no_jumps();
    let Some(costs) = crate::map::route::costs(&map.grid, from, &links, &kept_off(player, &map.grid), &no_jump, jumps) else { return Ok(None) };
    Ok(Some(spots.iter().map(|s| map.grid.nearest(*s, THERE).and_then(|n| costs.get(&n)).map(|c| f64::from(*c))).collect()))
}

/// The length of a way's stretches, walked from `from`.
fn length(from: Pos, legs: &[Leg]) -> f64 {
    let ends = legs.iter().map(|leg| match leg {
        Leg::Walk(p) | Leg::Use(_, p) | Leg::Jump(p) => *p,
    });
    let (mut sum, mut last) = (0.0, from);
    for p in ends {
        let step = flat_distance(last, p);
        sum += if step > LEAP { DOOR_USED } else { step };
        last = p;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_s_length_counts_a_door_used_as_a_few_steps() {
        let legs = [Leg::Walk([3.0, 0.0, 0.0]), Leg::Use("door".into(), [500.0, 0.0, 0.0]), Leg::Walk([504.0, 0.0, 0.0])];
        assert_eq!(length([0.0, 0.0, 0.0], &legs), 3.0 + DOOR_USED + 4.0);
        assert_eq!(length([0.0, 0.0, 0.0], &[]), 0.0);
    }

    #[test]
    fn the_first_drop_of_a_way_is_found() {
        let legs = [Leg::Walk([3.0, 5.0, 0.0]), Leg::Jump([6.0, 4.9, 0.0]), Leg::Walk([8.0, 4.9, 0.0]), Leg::Jump([11.0, 1.5, 0.0]), Leg::Walk([14.0, 1.5, 0.0])];
        assert_eq!(first_drop([0.0, 5.0, 0.0], &legs), Some(([8.0, 4.9, 0.0], [11.0, 1.5, 0.0])), "a jump across a gap is no drop, the one down 3.4 m is");
        assert_eq!(first_drop([0.0, 5.0, 0.0], &legs[..3]), None);
        let door = [Leg::Walk([3.0, 5.0, 0.0]), Leg::Use("door".into(), [300.0, 5.0, 40.0]), Leg::Walk([303.0, 5.0, 40.0])];
        assert_eq!(first_drop([0.0, 5.0, 0.0], &door), Some(([3.0, 5.0, 0.0], [300.0, 5.0, 40.0])), "a door that sets its user down elsewhere is one way");
        assert_eq!(first_drop([0.0, 5.0, 0.0], &[Leg::Walk([3.0, 5.0, 0.0]), Leg::Use("ladder".into(), [3.0, 9.0, 1.0])]), None, "a ladder up is no passage");
        assert_eq!(first_drop([0.0, 5.0, 0.0], &[]), None);
    }

    #[test]
    fn a_turned_back_spot_is_kept_clear_of_all_round() {
        let spots: Vec<Pos> = around([10.0, 2.0, 10.0]).collect();
        assert!(spots.contains(&[10.0, 2.0, 10.0]) && spots.contains(&[15.0, 2.0, 10.0]) && spots.contains(&[10.0, 2.0, 5.0]));
        assert!(!spots.contains(&[14.0, 2.0, 14.0]), "a disc, not a square");
    }
}
