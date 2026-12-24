//! What stands in the way of a look or a shot from one place to another, as the level's own ground tells it: the floors above and below (the edge of a roof, a ledge), and the cells the
//! game marks as stopping shots, which are walls and whatever is tall, and not a table, a fence or a heap of rubble. (The game itself says of an enemy behind the corner of a roof or a
//! doorpost that it is in sight, and the bolt loosed at it bursts on the wall: "sometimes ranged attacks have walls blocking in between fix that", the user, 2026-12-24, when ten shots
//! of forty-five had come to nothing.)

use super::{place_of, Grid};
use crate::bridge::osi::{flat_distance, Pos};

/// How high above its feet one looks and shoots from, and what of another it has to reach, in metres.
const EYE: (f64, f64) = (1.6, 1.1);
/// How thick a floor is taken for, in metres.
const THICK: f64 = 0.4;
/// How far apart the points of a line lie that are looked at, in metres.
const POINT: f64 = 0.25;
/// From how far under its foot to how far over it a wall stops a shot, in metres. (The file tells where a wall stands, not how high it is: past this it may be shot over.)
const WALL: (f64, f64) = (0.3, 2.2);
/// How much of either end of a line is not looked at, in metres: one stands by a doorpost, or against a pillar, and is hit all the same.
const ENDS: f64 = 0.8;
/// How many points of a line in a row lie in walls for it to be stopped there: one alone is a corner brushed.
const POINTS: usize = 2;

/// The points of the line from one who stands `from` to one who stands at `to`: how far along it each is (0 to 1), and the heights the line has about it, the lower first.
fn points(from: Pos, to: Pos) -> impl Iterator<Item = (f64, f64, f64)> {
    let count = (flat_distance(from, to) / POINT).ceil().max(1.0) as usize;
    let (eye, chest) = (from[1] + EYE.0, to[1] + EYE.1);
    let height = move |i: usize| eye + (chest - eye) * i as f64 / count as f64;
    (0..count).map(move |i| ((i as f64 + 0.5) / count as f64, height(i).min(height(i + 1)), height(i).max(height(i + 1))))
}

/// Whether a floor of `floors` (their heights at a place) cuts the line between one who stands `from` and one who stands at `to`.
fn cut(floors: impl Fn(f64, f64) -> Vec<f64>, from: Pos, to: Pos) -> bool {
    points(from, to).any(|(k, low, high)| floors(from[0] + (to[0] - from[0]) * k, from[2] + (to[2] - from[2]) * k).into_iter().any(|floor| (low..=high + THICK).contains(&floor)))
}

/// Whether a wall of `walls` (the heights of their feet at a place) stops the line between one who stands `from` and one who stands at `to`.
fn stopped(walls: impl Fn(f64, f64) -> Vec<f64>, from: Pos, to: Pos) -> bool {
    let long = flat_distance(from, to);
    let mut run = 0;
    for (k, low, high) in points(from, to).filter(|(k, ..)| k * long >= ENDS && (1.0 - k) * long >= ENDS) {
        let in_wall = walls(from[0] + (to[0] - from[0]) * k, from[2] + (to[2] - from[2]) * k).into_iter().any(|foot| high >= foot - WALL.0 && low <= foot + WALL.1);
        run = if in_wall { run + 1 } else { 0 };
        if run >= POINTS {
            return true;
        }
    }
    false
}

impl Grid {
    /// Whether nothing the map knows stands between one who stands `from` and one who stands at `to`: a shot gets there.
    pub fn open_line(&self, from: Pos, to: Pos) -> bool {
        let of = |heights: &[f32]| heights.iter().map(|h| f64::from(*h)).collect::<Vec<f64>>();
        let at = |x: f64, z: f64| place_of(x, z);
        !cut(|x, z| of(self.floors(at(x, z).0, at(x, z).1)), from, to) && !stopped(|x, z| of(self.walls.of(at(x, z).0, at(x, z).1)), from, to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A yard at no height with a roof six metres up from ten metres east on.
    fn yard(x: f64, _z: f64) -> Vec<f64> {
        if x >= 10.0 {
            vec![0.0, 6.0]
        } else {
            vec![0.0]
        }
    }

    #[test]
    fn a_roof_s_edge_hides_who_stands_back_from_it() {
        let archer = [11.0, 6.0, 0.0];
        assert!(cut(yard, [9.0, 0.0, 0.0], archer), "close under the edge");
        assert!(!cut(yard, [0.0, 0.0, 0.0], archer), "eleven metres off");
        assert!(cut(yard, [0.0, 0.0, 0.0], [16.0, 6.0, 0.0]), "six metres back from the edge it is hidden from there too");
        assert!(cut(yard, [12.0, 0.0, 0.0], archer), "right below it");
        assert!(cut(yard, archer, [9.0, 0.0, 0.0]) && !cut(yard, archer, [0.0, 0.0, 0.0]), "and the archer sees no better");
    }

    #[test]
    fn level_ground_hides_nobody_and_a_rise_does() {
        assert!(!cut(yard, [0.0, 0.0, 0.0], [8.0, 0.0, 5.0]));
        let ridge = |x: f64, _z: f64| vec![(3.0 - (x - 5.0).abs()).max(0.0)];
        assert!(cut(ridge, [0.0, 0.0, 0.0], [10.0, 0.0, 0.0]), "behind the ridge");
        assert!(!cut(ridge, [0.0, 0.0, 0.0], [5.0, 3.0, 0.0]), "on top of it");
    }

    #[test]
    fn a_wall_stops_a_shot_and_its_corner_does_not() {
        // (A wall half a metre thick, five metres east, with a doorway a metre and a half wide in it.)
        let wall = |x: f64, z: f64| if (5.0..5.5).contains(&x) && !(3.0..4.5).contains(&z) { vec![0.0] } else { Vec::new() };
        assert!(stopped(wall, [0.0, 0.0, 0.0], [10.0, 0.0, 0.0]), "straight at the wall");
        assert!(!stopped(wall, [0.0, 0.0, 3.7], [10.0, 0.0, 3.7]), "through the doorway");
        assert!(!stopped(wall, [4.8, 0.0, 0.0], [4.8, 0.0, 8.0]), "along it");
        assert!(!stopped(wall, [0.0, 5.0, 0.0], [10.0, 5.0, 0.0]), "from floor to floor above it");
        assert!(!stopped(wall, [0.0, 0.0, 0.0], [5.7, 0.0, 0.0]), "at one who leans on it");
    }
}
