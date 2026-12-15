//! What stands across a walk though the map's ground goes on: a closed door's leaf, and a stretch the engine was found
//! to walk nobody through. No walk may be ordered across either: the engine, with no way through, puts the walker on
//! the far side at once, which no player can.

use crate::bridge::osi::{flat_distance, Pos};

/// How far to either side of a door's middle its leaf reaches (a stone slab across a library's corridor is some four
/// metres wide).
pub const HALF_DOOR: f64 = 2.5;
/// How far above or below a walk a door's anchor may lie and still stand in it (a door that slides up is anchored well
/// above its floor).
pub const DOOR_BELOW: f64 = 2.5;
/// How far above.
pub const DOOR_ABOVE: f64 = 6.0;
/// How far above a walk the floor a door stands on may lie for the door to stand in it (a step, a slope).
pub const FLOOR_ABOVE: f64 = 1.5;
/// How far a door must have moved from where it stood to stand there no more.
const SLID: f64 = 1.5;
/// How near a walk may pass a stretch nobody walks through.
pub const STRETCH_BERTH: f64 = 1.5;
/// How far apart in height a walk and such a stretch must be not to meet.
const STRETCH_HEIGHT: f64 = 3.0;

/// A line across the ground, between two spots.
pub type Line = [Pos; 2];

/// The leaf of a door standing at `at`, turned `yaw` degrees (it faces along (-sin, -cos) on east and north: its leaf
/// lies across that).
pub fn leaf(at: Pos, yaw: f64) -> Line {
    let (sin, cos) = yaw.to_radians().sin_cos();
    let right = [cos * HALF_DOOR, -sin * HALF_DOOR];
    [[at[0] - right[0], at[1], at[2] - right[1]], [at[0] + right[0], at[1], at[2] + right[1]]]
}

/// Whether a door that stood at `at` and stands at `now` has moved away.
pub fn moved(at: Pos, now: Pos) -> bool {
    at.iter().zip(now).any(|(a, b)| (a - b).abs() > SLID)
}

/// Where along the walk from `from` to `to` (0 to 1) it crosses `line`, if it does (flat: heights left out).
pub fn crossing(from: Pos, to: Pos, line: Line) -> Option<f64> {
    let (r, s) = ([to[0] - from[0], to[2] - from[2]], [line[1][0] - line[0][0], line[1][2] - line[0][2]]);
    let denominator = r[0] * s[1] - r[1] * s[0];
    if denominator.abs() < 1e-9 {
        return None;
    }
    let q = [line[0][0] - from[0], line[0][2] - from[2]];
    let t = (q[0] * s[1] - q[1] * s[0]) / denominator;
    let u = (q[0] * r[1] - q[1] * r[0]) / denominator;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

/// How far flat `p` is from `line`.
fn off(p: Pos, line: Line) -> f64 {
    let (a, b) = (line[0], line[1]);
    let ab = [b[0] - a[0], b[2] - a[2]];
    let length = ab[0] * ab[0] + ab[1] * ab[1];
    let t = if length < 1e-9 { 0.0 } else { (((p[0] - a[0]) * ab[0] + (p[2] - a[2]) * ab[1]) / length).clamp(0.0, 1.0) };
    flat_distance(p, [a[0] + ab[0] * t, 0.0, a[2] + ab[1] * t])
}

/// Whether a walk from `from` to `to` meets a stretch nobody walks through (`stretch`): crossing it, or passing close
/// by along it, at its height.
pub fn meets(from: Pos, to: Pos, stretch: Line) -> bool {
    let (low, high) = (stretch[0][1].min(stretch[1][1]), stretch[0][1].max(stretch[1][1]));
    if from[1].max(to[1]) < low - STRETCH_HEIGHT || from[1].min(to[1]) > high + STRETCH_HEIGHT {
        return false;
    }
    if crossing(from, to, stretch).is_some() {
        return true;
    }
    // (Along it: the walk's middle by the stretch, or the stretch's middle by the walk.)
    let middle = |l: Line| [(l[0][0] + l[1][0]) / 2.0, (l[0][1] + l[1][1]) / 2.0, (l[0][2] + l[1][2]) / 2.0];
    off(middle([from, to]), stretch) < STRETCH_BERTH || off(middle(stretch), [from, to]) < STRETCH_BERTH
}

/// Spots a metre apart along `line` (for a way to keep off it).
pub fn along(line: Line) -> impl Iterator<Item = Pos> {
    let [a, b] = line;
    let n = flat_distance(a, b).ceil().max(1.0) as usize;
    (0..=n).map(move |i| {
        let t = i as f64 / n as f64;
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_door_s_leaf_bars_a_walk_through_it_and_not_one_past() {
        // The Silent Library's secret door, facing east: its leaf runs north and south.
        let door = leaf([-806.5, -34.8, -755.1], -90.0);
        assert!((door[0][0] + 806.5).abs() < 0.01 && (door[1][0] + 806.5).abs() < 0.01, "{door:?}");
        assert!(crossing([-801.25, -34.7, -756.75], [-817.75, -34.7, -754.25], door).is_some(), "the walk that phased through it");
        assert!(crossing([-794.25, -34.5, -759.25], [-811.75, -34.7, -756.25], door).is_some(), "two metres from its middle, through it still");
        assert!(crossing([-801.25, -34.7, -756.75], [-801.25, -34.7, -745.0], door).is_none(), "past it");
    }

    #[test]
    fn a_door_that_sank_or_slid_aside_stands_no_more() {
        // The library's secret door: down twelve metres into the floor once the book is on the plaque.
        assert!(moved([-806.49, -34.76, -755.1], [-807.1, -47.0, -755.1]));
        assert!(!moved([-806.49, -34.76, -755.1], [-806.49, -34.76, -755.1]));
    }

    #[test]
    fn a_stretch_nobody_walks_through_is_met_from_either_side() {
        let stretch = [[-781.75, -36.65, -756.25], [-801.25, -34.69, -756.75]];
        assert!(meets([-801.25, -34.7, -756.75], [-781.75, -36.6, -756.25], stretch), "back along it");
        assert!(meets([-790.0, -35.0, -750.0], [-790.0, -35.0, -762.0], stretch), "across it");
        assert!(!meets([-790.0, -5.0, -750.0], [-790.0, -5.0, -762.0], stretch), "a floor far above");
        assert!(!meets([-790.0, -35.0, -740.0], [-780.0, -35.0, -740.0], stretch), "well to the side");
    }
}
