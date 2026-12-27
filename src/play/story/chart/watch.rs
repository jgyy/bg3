//! Walking past watchers: where each one stands and looks, what it sees, and which spots of the ground are lit (a
//! walker who hides is seen in the light, not in the dark).

use serde_json::{json, Value};

use super::{LIT_NEAR, SAME_FLOOR};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::map::grid::Grid;
use crate::play::Player;

/// How far a watcher sees one who hides, in metres.
const SIGHT: f64 = 13.0;
/// How far to either side of where it looks a watcher sees, in degrees.
const SIGHT_SIDE: f64 = 70.0;
/// How near a watcher anyone is seen, whichever way it looks.
const SIGHT_NEAR: f64 = 4.0;
/// How far a watcher walks on before the one who hides has taken its next step.
const WATCHER_STRIDE: f64 = 3.0;
/// What the game calls a spot where nothing hides who stands there.
const CLEAR: &str = "Clear";
/// How far around the two ends of a walk past watchers the ground is asked about its light, in metres.
const LIT_MARGIN: f64 = 12.0;
/// The most metres either way the ground is asked about its light.
const LIT_SPAN: usize = 90;

/// One who watches: where it stands and which way it looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Watcher {
    /// where it stands
    pub at: Pos,
    /// which way it looks, in degrees about the height's axis (0: towards lesser norths; 90: towards lesser easts)
    pub yaw: f64,
}

impl Watcher {
    /// Whether the watcher sees a spot from where it stands, or from where it will stand a stride on: within its
    /// sight and to no more than seventy degrees of where it looks with nothing of the map in between, or right by
    /// it whichever way it looks.
    pub fn sees(&self, grid: &Grid, spot: Pos) -> bool {
        let ahead = [-self.yaw.to_radians().sin(), -self.yaw.to_radians().cos()];
        [0.0, WATCHER_STRIDE].iter().any(|stride| {
            let eye = [self.at[0] + ahead[0] * stride, self.at[1], self.at[2] + ahead[1] * stride];
            let (dx, dz) = (spot[0] - eye[0], spot[2] - eye[2]);
            let d = (dx * dx + dz * dz).sqrt();
            if (spot[1] - eye[1]).abs() > SAME_FLOOR || d > SIGHT {
                return false;
            }
            if d <= SIGHT_NEAR {
                return true;
            }
            let in_view = (dx * ahead[0] + dz * ahead[1]) / d >= SIGHT_SIDE.to_radians().cos();
            in_view && grid.nearest(eye, 2.0).zip(grid.nearest(spot, 2.0)).is_none_or(|(a, b)| grid.clear(a, b))
        })
    }
}

/// The things and marks of the level's files within `reach` metres of `at` on its floor (their GUIDs), the nearest first, `most` of them at the most: what the game is asked about to learn of
/// a spot nobody stands on.
pub(crate) fn things_by(player: &Player, at: Pos, reach: f64, most: usize) -> Vec<String> {
    let Some(map) = player.travel.chart.maps.peek(&player.travel.chart.fixtures.level) else { return Vec::new() };
    let mut about: Vec<(f64, &String)> = map
        .spots
        .iter()
        .map(|(thing, spot)| (flat_distance(*spot, at), spot, thing))
        .filter(|(d, spot, _)| *d <= reach && (spot[1] - at[1]).abs() < SAME_FLOOR)
        .map(|(d, _, thing)| (d, thing))
        .collect();
    about.sort_by(|a, b| a.0.total_cmp(&b.0));
    about.into_iter().take(most).map(|(_, thing)| thing.clone()).collect()
}

/// Whether a step from `from` to `to` is watched: a watcher sees its end or its middle, or stands within `berth` metres of
/// one of them with nothing of the map in between.
pub(super) fn watched(watchers: &[Watcher], grid: &Grid, from: Pos, to: Pos, berth: f64) -> bool {
    let halfway = [(from[0] + to[0]) / 2.0, to[1], (from[2] + to[2]) / 2.0];
    let in_sight = |at: Pos, p: Pos| grid.nearest(at, 2.0).zip(grid.nearest(p, 2.0)).is_none_or(|(a, b)| grid.clear(a, b));
    watchers.iter().any(|w| [to, halfway].iter().any(|p| w.sees(grid, *p) || (flat_distance(w.at, *p) <= berth && in_sight(w.at, *p))))
}

/// Whether one who hides steps out of the dark into the light between `from` and `to`, `lit` being the lit spots about: only there does it matter who looks. (In the dark a shadow of the
/// Soft-Step trial passed a metre from Astarion and saw nothing, who had stood for minutes before a button in the dark until no shadow was within 14 m of it, 2026-12-27; and one in the
/// light already is no better off standing.)
pub(super) fn into_the_light(lit: &[Pos], from: Pos, to: Pos) -> bool {
    let bright = |p: Pos| lit.iter().any(|s| flat_distance(*s, p) <= LIT_NEAR);
    let along = |k: u32| std::array::from_fn(|i| from[i] + (to[i] - from[i]) * f64::from(k) / 8.0);
    !bright(from) && (1..=8).any(|k| bright(along(k)))
}

/// The lit spots of the ground between two positions, a metre apart, at the first one's height (the game tells of
/// each spot how well it hides who stands there: in the clear, nothing does).
pub(super) fn lit(player: &Player, from: Pos, to: Pos) -> Result<Vec<Pos>, BridgeError> {
    let (west, east) = (from[0].min(to[0]) - LIT_MARGIN, from[0].max(to[0]) + LIT_MARGIN);
    let (south, north) = (from[2].min(to[2]) - LIT_MARGIN, from[2].max(to[2]) + LIT_MARGIN);
    let (wide, deep) = (((east - west).ceil() as usize).min(LIT_SPAN), ((north - south).ceil() as usize).min(LIT_SPAN));
    let spots: Vec<Pos> = (0..wide).flat_map(|i| (0..deep).map(move |j| [west + i as f64 + 0.25, from[1], south + j as f64 + 0.25])).collect();
    let mut out = Vec::new();
    let asks: Vec<Value> = spots.iter().map(|p| json!({ "query": "GetObscuredStateAtPosition", "args": [p[0], p[1], p[2], null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    for (spot, answer) in spots.iter().zip(&answers) {
        if answer.pointer("/args/3").and_then(Value::as_str) == Some(CLEAR) {
            out.push(*spot);
        }
    }
    Ok(out)
}

/// Where each of `names` stands and looks now (those the game does not place are left out).
pub fn watchers(player: &Player, names: &[&str]) -> Result<Vec<Watcher>, BridgeError> {
    let mut out = Vec::new();
    for name in names {
        let turned = player.bridge.query("GetRotation", &[json!(name), serde_json::Value::Null, serde_json::Value::Null, serde_json::Value::Null])?;
        if let (Some(at), Some(yaw)) = (player.bridge.position(name)?, turned.and_then(|a| a.get(2).and_then(serde_json::Value::as_f64))) {
            out.push(Watcher { at, yaw });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_step_out_of_the_dark_is_looked_at() {
        let lit = [[4.0, 0.0, 0.0], [5.0, 0.0, 0.0], [6.0, 0.0, 0.0]];
        assert!(into_the_light(&lit, [0.0, 0.0, 0.0], [6.0, 0.0, 0.0]), "from the dark into the light");
        assert!(!into_the_light(&lit, [0.0, 0.0, 0.0], [2.0, 0.0, 0.0]), "in the dark all along");
        assert!(!into_the_light(&lit, [5.0, 0.0, 0.0], [0.0, 0.0, 0.0]), "out of the light at once");
    }
}
