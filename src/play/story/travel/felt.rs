//! Walking where no map says how: spots felt out with the engine's `FindValidPosition`, walked to only along a line
//! found walkable, none far above or below the walker (the engine puts a walker it cannot walk somewhere there at once,
//! which no player can).

use super::{walk_to, DEAD_END, HOP, MAX_ORDER};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::play::Player;

/// Turns off the straight line tried for a hop nearer the target, in degrees, best first.
const TURNS: [f64; 7] = [0.0, 25.0, -25.0, 50.0, -50.0, 75.0, -75.0];
/// Turns tried for a step around an obstacle (sideways or back), in degrees.
const AROUND: [f64; 7] = [100.0, -100.0, 130.0, -130.0, 160.0, -160.0, 180.0];
/// How far below both ends of a walk a spot may be: deeper is the floor of a chasm.
const DROP: f64 = 6.0;
/// The height a walk of no length may still climb (a step, a ledge's lip).
const STEEP_STEP: f64 = 1.5;
/// The height a walk climbs at most per metre it goes (stairs).
const STEEPEST: f64 = 0.8;
/// How far below or above the walker a target the map has no way to lies on another floor, not to be felt for, in metres: wherever it is, and at the least where it stands steeper over it than
/// ground is walked.
const OTHER_FLOOR: (f64, f64) = (6.0, 3.0);

/// Whether what stands at `to` is on another floor than `from`.
pub(super) fn other_floor(from: Pos, to: Pos) -> bool {
    (to[1] - from[1]).abs() > OTHER_FLOOR.0.min(OTHER_FLOOR.1.max(STEEPEST * flat_distance(from, to)))
}
/// How far apart the line of a hop is sampled for ground to walk on.
const SAMPLE: f64 = 2.0;
/// The heights around the walk's at which each sample of a hop's line must answer somewhere (ground at the walk's
/// height or a little above it).
const ON_GROUND: [f64; 3] = [0.0, 2.0, 4.0];
/// The heights below the walk's at which each sample must not answer somewhere (rock under the ground: a column that
/// answers all the way down is a thin floor over a deep one, or open air).
const UNDER_GROUND: [f64; 4] = [-3.0, -6.0, -9.0, -12.0];
/// How many samples in a row a hop's line may cross that answer all the way down (a bridge or stairs of a few metres).
const MAX_SOFT: usize = 3;

/// Whether the straight line from `from` to `to` can be walked: every [`SAMPLE`] metres there is ground under the line
/// near the walk's height. `FindValidPosition` answers from a little below a floor upwards (over a void, a cliff face
/// or a building's inside, at no height), so a sample must answer at or a little above the walk's height and not
/// answer somewhere below it (else it is open air over a floor far down, where the engine would put the walker at
/// once). The engine moves a character at once to a spot it cannot walk to; a hop is ordered only along a line found
/// walkable.
fn clear_line(player: &Player, who: &str, from: Pos, to: Pos) -> Result<bool, BridgeError> {
    let d = flat_distance(from, to);
    let n = (d / SAMPLE).ceil().max(1.0) as usize;
    let looks: Vec<f64> = ON_GROUND.iter().chain(UNDER_GROUND.iter()).copied().collect();
    let mut asks = Vec::new();
    for i in 1..=n {
        let t = i as f64 / n as f64;
        let (x, z) = (from[0] + (to[0] - from[0]) * t, from[2] + (to[2] - from[2]) * t);
        let y = from[1] + (to[1] - from[1]) * t;
        for dy in &looks {
            asks.push(serde_json::json!({ "query": "FindValidPosition", "args": [x, y + dy, z, 1.0, who, 0, null, null, null] }));
        }
    }
    let answers = player.bridge.batch(&asks)?;
    let answered = |k: usize| answers.get(k).and_then(|a| a.get("ok")).and_then(serde_json::Value::as_bool) == Some(true);
    let k = looks.len();
    // A sample answering all the way down is a thin floor over a deep one, or open air: a few in a row are crossed (a
    // bridge, stairs), more are not, and the line never ends on one.
    let mut soft_run = 0;
    for i in 0..n {
        if !(0..ON_GROUND.len()).any(|h| answered(i * k + h)) {
            return Ok(false);
        }
        if (ON_GROUND.len()..k).any(|h| !answered(i * k + h)) {
            soft_run = 0;
        } else {
            soft_run += 1;
            if soft_run > MAX_SOFT || i + 1 == n {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// Whether `to` lies farther above or below `from` than a walk of that length climbs (stairs rise less than they go):
/// the engine, told to walk somewhere it has no way to, puts the walker there at once.
pub(super) fn too_steep(from: Pos, to: Pos) -> bool {
    (to[1] - from[1]).abs() > STEEP_STEP + STEEPEST * flat_distance(from, to)
}

/// Whether the engine's own ground lies all along the straight line from `from` to `to` ([`clear_line`], the map not asked:
/// where the map lacks ground the engine has).
pub(super) fn engine_line(player: &Player, who: &str, from: Pos, to: Pos) -> Result<bool, BridgeError> {
    if too_steep(from, to) {
        return Ok(false);
    }
    clear_line(player, who, from, to)
}

/// Whether `who` can walk the straight line from `from` to `to`: on the fine grid's ground where the grid reaches, and
/// found walkable ([`clear_line`]).
pub(crate) fn walkable(player: &Player, who: &str, from: Pos, to: Pos) -> Result<bool, BridgeError> {
    if too_steep(from, to) {
        return Ok(false);
    }
    // The level's map knows its ground for sure: where there is one, it decides.
    if let Some(clear) = crate::play::story::chart::clear(player, from, to) {
        return Ok(clear);
    }
    if player.travel.ground.as_ref().and_then(|g| g.clear(from, to)) == Some(false) {
        return Ok(false);
    }
    clear_line(player, who, from, to)
}

/// A spot to walk to on the way from `from` to `to`: where `who` can stand, at most a hop away, not down a chasm and,
/// with `ways` (the host's walk), not a dead end; nearer the target if any is, else (with `ways`) a step around.
pub(super) fn next_spot(player: &Player, who: &str, from: Pos, to: Pos, ways: bool) -> Result<Option<Pos>, BridgeError> {
    let t = &player.travel;
    let d = flat_distance(from, to);
    let floor = from[1].min(to[1]) - DROP;
    let near = |list: &[Pos], p: &Pos| list.iter().any(|e| flat_distance(*e, *p) < DEAD_END);
    let free = |p: &Pos| p[1] >= floor && !t.near_chasm(*p) && !(ways && near(&t.dead_ends, p)) && flat_distance(from, *p) <= MAX_ORDER;
    if d <= HOP {
        if let Some(p) = player.bridge.valid_position(to, 4.0, who)?.filter(free) {
            if walkable(player, who, from, p)? {
                return Ok(Some(p));
            }
        }
    }
    let heading = (to[2] - from[2]).atan2(to[0] - from[0]);
    let guess = |length: f64, turn: f64| {
        let a = heading + turn.to_radians();
        [from[0] + length * a.cos(), from[1] + (to[1] - from[1]) * length / d.max(1.0), from[2] + length * a.sin()]
    };
    for length in [HOP, HOP / 2.0, HOP / 4.0] {
        let length = length.min(d);
        for turn in TURNS {
            let Some(p) = player.bridge.valid_position(guess(length, turn), 5.0, who)? else { continue };
            if free(&p) && flat_distance(p, to) < d - 1.0 && walkable(player, who, from, p)? {
                return Ok(Some(p));
            }
        }
    }
    if !ways {
        return Ok(None);
    }
    for length in [HOP / 2.0, HOP] {
        for turn in AROUND {
            let Some(p) = player.bridge.valid_position(guess(length, turn), 5.0, who)? else { continue };
            if free(&p) && !near(&t.visited, &p) && walkable(player, who, from, p)? {
                return Ok(Some(p));
            }
        }
    }
    Ok(None)
}

/// Whether `who` can walk straight up to `target` (to a step short of it: the target itself may stand on no ground,
/// an item on a table, a character on a ledge): an order that makes the engine walk there is safe.
pub fn reachable(player: &Player, who: &str, target: &str) -> Result<bool, BridgeError> {
    let (Some(from), Some(to)) = (player.bridge.position(who)?, player.bridge.position(target)?) else { return Ok(false) };
    let d = flat_distance(from, to);
    if d <= 1.5 {
        return Ok(true);
    }
    let k = (d - 1.5) / d;
    let short = [from[0] + (to[0] - from[0]) * k, to[1], from[2] + (to[2] - from[2]) * k];
    walkable(player, who, from, short)
}

/// Walks `who` (a companion) a hop towards `to`; whether it walks.
pub(super) fn step_towards(player: &mut Player, who: &str, to: Pos) -> Result<bool, BridgeError> {
    let Some(from) = player.bridge.position(who)? else { return Ok(false) };
    if flat_distance(from, to) <= MAX_ORDER - 2.0 && walkable(player, who, from, to)? {
        return walk_to(player, who, to, "bg3bot_follow");
    }
    match next_spot(player, who, from, to, false)? {
        Some(at) => walk_to(player, who, at, "bg3bot_follow"),
        None => Ok(false),
    }
}

/// How near a platform's lever a spot to stand on is looked for.
const BOARD_REACH: f64 = 2.5;
/// How short a last step onto a platform may be to be ordered whatever the ground along it is asked to be (one who
/// stands by its edge: the game knows no ground under the gap, and the line over it came to nothing).
const BOARD_STEP: f64 = 6.0;

/// How far from a platform's lever its passengers stand, nearest first, in metres.
const BOARD_RINGS: [f64; 3] = [1.5, 2.5, 3.5];
/// How near another of the party a spot on a platform is taken.
const BOARD_TAKEN: f64 = 1.0;

/// The spots by a platform's lever at `at` to stand on, the nearest to the lever first and of those the nearest to `from`.
fn berths(at: Pos, from: Pos) -> Vec<Pos> {
    BOARD_RINGS
        .iter()
        .flat_map(|ring| {
            let mut spots: Vec<Pos> = (0..8).map(|k| f64::from(k) * std::f64::consts::FRAC_PI_4).map(|turn| [at[0] + ring * turn.cos(), at[1], at[2] + ring * turn.sin()]).collect();
            spots.sort_by(|a, b| flat_distance(*a, from).total_cmp(&flat_distance(*b, from)));
            spots
        })
        .collect()
}

/// Walks `who` onto a platform, to a free spot by `at` (the lever on it): a floor no map knows and that hangs over a void,
/// so the line there is only asked for ground at the walk's height. Whether it walks. (The game names one spot by the lever
/// to everybody: with Lae'zel on it, the host was never ordered aboard the colony's lift, and stood by it for two minutes.)
pub fn board(player: &mut Player, who: &str, at: Pos) -> Result<bool, BridgeError> {
    let Some(from) = player.bridge.position(who)? else { return Ok(false) };
    let stand = |p: Pos, reach: f64| serde_json::json!({ "query": "FindValidPosition", "args": [p[0], p[1], p[2], reach, who, 0, null, null, null] });
    let mut others = Vec::new();
    for member in crate::play::story::party(player)?.iter().filter(|m| !crate::bridge::osi::same(m, who)) {
        others.extend(player.bridge.position(member)?);
    }
    let answers = player.bridge.batch(&berths(at, from).iter().map(|p| stand(*p, 0.4)).collect::<Vec<_>>())?;
    let named = |a: &serde_json::Value| (6..9).map(|k| a.pointer(&format!("/args/{k}")).and_then(serde_json::Value::as_f64)).collect::<Option<Vec<f64>>>().map(|p| [p[0], p[1], p[2]]);
    let free = |p: &Pos| (p[1] - at[1]).abs() <= BOARD_REACH && others.iter().all(|o| flat_distance(*o, *p) > BOARD_TAKEN);
    let spots: Vec<Pos> = answers.iter().filter(|a| a.get("ok").and_then(serde_json::Value::as_bool) == Some(true)).filter_map(named).filter(free).collect();
    for spot in spots {
        let n = (flat_distance(from, spot) / SAMPLE).ceil().max(1.0) as usize;
        let asks: Vec<serde_json::Value> = (1..n)
            .flat_map(|i| {
                let t = i as f64 / n as f64;
                let on = [from[0] + (spot[0] - from[0]) * t, from[1] + (spot[1] - from[1]) * t, from[2] + (spot[2] - from[2]) * t];
                ON_GROUND.map(|dy| stand([on[0], on[1] + dy, on[2]], 1.0))
            })
            .collect();
        let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)? };
        let answered = |k: usize| answers.get(k).and_then(|a| a.get("ok")).and_then(serde_json::Value::as_bool) == Some(true);
        if flat_distance(from, spot) <= BOARD_STEP || (0..n - 1).all(|i| (0..ON_GROUND.len()).any(|h| answered(i * ON_GROUND.len() + h))) {
            return walk_to(player, who, spot, "bg3bot_board");
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stands_steeply_overhead_is_on_another_floor() {
        let under = [-2335.25, 8.13, -115.25];
        assert!(other_floor(under, [-2335.2, 12.29, -119.28]), "the Mermaid's jar, four metres over its head");
        assert!(other_floor(under, [-2335.2, 14.5, -100.0]), "nor what lies six metres up, however far off");
        assert!(!other_floor(under, [-2335.2, 10.5, -116.0]), "a shelf is reached from below");
        assert!(!other_floor(under, [-2335.2, 12.29, -108.0]), "up a stair of seven metres");
    }

    #[test]
    fn a_platform_has_a_berth_for_each_of_the_party() {
        let (at, from) = ([751.9, 11.4, -22.5], [747.25, 11.4, -28.25]);
        let spots = berths(at, from);
        assert_eq!(spots.len(), 24);
        assert!((flat_distance(spots[0], at) - BOARD_RINGS[0]).abs() < 0.01, "by the lever first");
        assert!(flat_distance(spots[0], from) < flat_distance(spots[7], from), "and the near side of it");
        assert!((0..8).all(|i| (0..i).all(|j| flat_distance(spots[i], spots[j]) > BOARD_TAKEN)), "room for one on each");
    }

    #[test]
    fn no_walk_is_felt_out_far_above_or_below() {
        let from = [-48.6, 38.6, 615.25];
        assert!(!too_steep(from, [-52.0, 38.6, 616.0]), "level ground");
        assert!(!too_steep(from, [-40.0, 43.0, 615.25]), "stairs");
        assert!(too_steep(from, [-46.5, 42.8, 612.9]), "the floor above, right overhead");
        assert!(too_steep(from, [-41.5, 48.6, 622.6]), "the roof");
    }
}
