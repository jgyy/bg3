//! "Shove Off": an enemy killed by a fall. A shove takes a bonus action and sends its target a few metres straight away: where the ground ends behind an
//! enemy beside one of the strong, and the fall to what lies below takes the life it has left, it is shoved over. (The fall's harm goes by its height, as the
//! game's wiki measured it: a fiftieth of the whole life at four metres, and a hundredth more for every fifth of a metre from there.)

use super::super::super::budget::Cost;
use super::super::super::tactics::{Bonus, Foe};
use super::super::super::Turn;
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::map::grid::{place_of, Grid};
use crate::play::steam::earned::SHOVE_OFF;
use crate::play::story::walkthrough::{KARLACH, LAEZEL};
use crate::play::Player;

/// Who shoves: the strong.
const STRONG: [&str; 2] = [KARLACH, LAEZEL];
/// The shove, as the game names it.
const SHOVE: &str = "Target_Shove";
/// How near the one shoved stands, in metres.
const BESIDE: f64 = 1.9;
/// How far a shove is sure to send its target, and how far apart the places on the way are that are looked at, in metres.
const SENT: (f64, f64) = (2.5, 0.25);
/// How far under its feet the ground may lie for the one shoved to be still on it, in metres.
const LEDGE: f64 = 1.5;
/// The most life one has when whole that is shoved so: a chief is not tried for with a roll of the arms.
const SMALL: i64 = 60;

/// The share of its whole life a fall of `height` metres takes, reckoned low.
fn harm(height: f64) -> f64 {
    if height < 4.0 {
        0.0
    } else {
        (0.02 + 0.01 * ((height - 4.0) / 0.2 - 1.0).max(0.0)).min(1.0)
    }
}

/// How far one who stands `at` falls, shoved away by one who stands `from`: to the highest ground under the first place without any by its feet. None where the
/// ground goes on, or nothing is known to lie below.
fn fall(grid: &Grid, from: Pos, at: Pos) -> Option<f64> {
    let far = flat_distance(from, at);
    if far < 0.1 {
        return None;
    }
    let (east, north) = ((at[0] - from[0]) / far, (at[2] - from[2]) / far);
    let steps = (SENT.0 / SENT.1) as usize;
    (1..=steps).find_map(|k| {
        let on = k as f64 * SENT.1;
        let (e, n) = place_of(at[0] + east * on, at[2] + north * on);
        let feet = at[1] as f32;
        // (What is no ground there, a wall's foot or a parapet, stops the one shoved: the place has to be a void.)
        if !grid.void(e, n, feet, LEDGE as f32) {
            return None;
        }
        Some(grid.floors(e, n).iter().map(|floor| at[1] - f64::from(*floor)).filter(|down| *down > LEDGE).fold(None, |least: Option<f64>, down| Some(least.map_or(down, |l| l.min(down)))))
    })?
}

/// The shove that sends one of `foes` beside `who`, one of the strong standing at `here`, over an edge to its death, if any, while the campaign lacks [`SHOVE_OFF`].
pub(super) fn over_the_edge(player: &mut Player, who: &str, t: &Turn, foes: &[Foe], here: Pos) -> Option<Bonus> {
    if t.bonus == 0 || !STRONG.iter().any(|s| same(s, who)) || t.used.iter().any(|spell| spell == SHOVE) {
        return None;
    }
    let map = player.state.level.as_deref().and_then(|level| player.travel.chart.maps.peek(level))?;
    let beside = foes.iter().filter(|e| e.seen && !e.asleep && e.hp > 0 && e.whole <= SMALL && e.distance <= BESIDE);
    let over = beside.filter(|e| fall(&map.grid, here, e.at).is_some_and(|down| harm(down) * e.whole as f64 >= e.hp as f64)).min_by_key(|e| e.hp)?.name.clone();
    if player.steam.had(SHOVE_OFF) {
        return None;
    }
    Some(Bonus::Spell(SHOVE, over, Cost { bonus: true, range: Some(BESIDE), ..Cost::default() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fall_takes_more_the_deeper_it_is() {
        assert_eq!(harm(3.0), 0.0, "a hop down");
        assert!(harm(8.0) > 0.15 && harm(8.0) < 0.25);
        assert!(harm(14.0) > 0.45);
        assert_eq!(harm(60.0), 1.0);
    }

    #[test]
    fn one_is_shoved_only_where_the_ground_ends_behind_it() {
        // (A ledge ten metres up over the cells from 0 to 5, the ground below it from 6 on.)
        let mut cells: Vec<(i32, i32, f32)> = Vec::new();
        for east in -10..=5 {
            cells.extend((-6..=6).map(|north| (east, north, 10.0)));
        }
        for east in 6..=20 {
            cells.extend((-6..=6).map(|north| (east, north, 0.0)));
        }
        let grid = Grid::of(cells);
        let (inner, edge) = ([0.25, 10.0, 0.25], [2.0, 10.0, 0.25]);
        assert_eq!(fall(&grid, inner, edge).map(|down| down.round()), Some(10.0), "over the edge");
        assert_eq!(fall(&grid, edge, inner), None, "the other way the ledge goes on");
    }
}
