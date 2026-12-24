//! What the party and its enemies see of one another past the edge of a roof, a ledge or a floor, as far as the level's map tells it: it knows every floor, and a line of sight
//! that goes through one is cut. (Of walls it knows nothing: whether an enemy is in sight is asked of the game once the walk is made.)
//!
//! Two things a good player does are done with it: one with nobody in sight steps back to where those above can be seen, before its action, and one badly hurt whose action is spent steps
//! to where fewer of them see it. (On the High Hall's stair goblins on a roof six metres up shot at the party round after round; it stood close under them with nobody in sight,
//! walked up to the wall below them, and passed its actions, 2026-12-24.)

use super::{free_blows, party, standing, steps_out, A_BLOW_COSTS, LEDGE};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::map::grid::{place_of, Grid};
use crate::play::combat::tactics::{self, Foe};
use crate::play::combat::{mind, Turn, LOG, MAX_WALKS};
use crate::play::{story, Player, Step};

/// How high above its feet one looks from, and what of another it has to see, in metres.
const EYE: (f64, f64) = (1.6, 1.1);
/// How thick a floor is taken for, in metres.
const THICK: f64 = 0.4;
/// How far apart the points of a line of sight lie that are looked at, in metres.
const POINT: f64 = 0.25;
/// How far spells and shots are aimed at the most, in metres.
const AIMED: f64 = 17.0;
/// How near a place found walled off in this fight an enemy is taken to stand behind the same wall, in metres.
const WALLED: f64 = 3.0;
/// How many metres of walk more one enemy more in sight is worth, and how many enemies are counted so at the most.
const SIGHT: (f64, usize) = (3.0, 2);
/// The farthest one goes for it, in metres, and how near the nearest of the party a spot costs nothing: each metre more counts as one of walk. (Karlach went eleven metres for one goblin,
/// and the party stood in two groups, 2026-12-24.)
const KEEPS: (f64, f64) = (8.0, 5.0);
/// How many spots are tried, the best first.
const SPOTS: usize = 6;
/// The fewest metres left of a turn worth a step for the sight.
const LEAST: f64 = 1.5;
/// The share of its life under which one goes into cover once its action is spent (on Explorer: see `crate::rules`).
const BADLY: f64 = 0.35;
/// How many enemies in sight send it there at the least, and what share of them may see it still.
const SEEN_BY: (usize, f64) = (2, 0.5);

/// Whether a floor of `floors` (their heights at a place) cuts the line of sight between one who stands `from` and one who stands at `to`.
fn cut(floors: impl Fn(f64, f64) -> Vec<f64>, from: Pos, to: Pos) -> bool {
    let long = flat_distance(from, to);
    let (eye, chest) = (from[1] + EYE.0, to[1] + EYE.1);
    let points = (long / POINT).ceil().max(1.0) as usize;
    let height = |i: usize| eye + (chest - eye) * i as f64 / points as f64;
    (0..points).any(|i| {
        let k = (i as f64 + 0.5) / points as f64;
        let (low, high) = (height(i).min(height(i + 1)), height(i).max(height(i + 1)) + THICK);
        floors(from[0] + (to[0] - from[0]) * k, from[2] + (to[2] - from[2]) * k).into_iter().any(|floor| (low..=high).contains(&floor))
    })
}

/// [`cut`], by the floors of the level's `grid`.
fn hidden(grid: &Grid, from: Pos, to: Pos) -> bool {
    let floors = |x: f64, z: f64| {
        let (east, north) = place_of(x, z);
        grid.floors(east, north).iter().map(|f| f64::from(*f)).collect()
    };
    cut(floors, from, to)
}

/// The enemies able to strike.
fn awake(foes: &[Foe]) -> impl Iterator<Item = &Foe> {
    foes.iter().filter(|e| !e.asleep && e.hp > 0)
}

/// Walks `who` to the best of `spots` (each with what it costs, the least first) its metres get it to; the way there, where a step was ordered.
fn step_to(player: &mut Player, who: &str, t: &mut Turn, foes: usize, from: Pos, walk: f64, mut spots: Vec<(f64, f64, Pos)>) -> Result<Option<f64>, BridgeError> {
    spots.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, way, spot) in spots.into_iter().take(SPOTS) {
        let Some(at) = story::chart::approach(player, who, spot, walk)?.filter(|at| flat_distance(*at, spot) < 1.0) else { continue };
        if !party::strays(player, who, foes, from, at)? && steps_out(player, who, t, from, at)? {
            return Ok(Some(way));
        }
    }
    Ok(None)
}

/// The spots `who` can walk to with `walk` metres, each with how long its way is.
fn in_walk(player: &mut Player, who: &str, from: Pos, walk: f64) -> Result<Vec<(f64, Pos)>, BridgeError> {
    let spots = story::chart::footholds(player, from, walk, story::chart::FOOTHOLDS);
    let ways = story::chart::walks_to(player, who, from, &spots)?.unwrap_or_default();
    Ok(spots.into_iter().zip(ways).filter_map(|(spot, way)| way.filter(|way| *way <= walk && *way >= LEAST / 2.0).map(|way| (way, spot))).collect())
}

/// Brings `who`, its action unspent and none of `foes` in its sight, to where it sees one of those that stand higher or lower than it, for a spell or a shot; once a turn. One who fights
/// with a weapon goes to those on its own floor instead, where there are any. The step, when a walk was ordered.
pub(in crate::play::combat) fn into_sight(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64) -> Result<Option<Step>, BridgeError> {
    let walk = movement - 0.2;
    // (Stepped to where one was to be seen, and none is: a wall the map does not know stands before those, and nobody steps out for them again in this fight.)
    let unseen = std::mem::take(&mut t.hoped);
    if !unseen.is_empty() && !awake(foes).any(|e| e.seen) {
        log_info!(LOG, "{who} sees none of them from there either: {} spots taken for walled off", unseen.len());
        player.combat.walled.extend(unseen);
    }
    if t.sought || t.actions == 0 || t.blows > 0 || t.walks >= MAX_WALKS || walk < LEAST || awake(foes).next().is_none() || awake(foes).any(|e| e.seen) || mind::inside(foes) {
        return Ok(None);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    if !tactics::caster(who) && awake(foes).any(|e| e.distance <= AIMED && (e.at[1] - from[1]).abs() < LEDGE) {
        return Ok(None);
    }
    t.sought = true;
    let Some(map) = player.state.level.as_deref().and_then(|level| player.travel.chart.maps.peek(level)) else { return Ok(None) };
    let above: Vec<Pos> = awake(foes).map(|e| e.at).filter(|at| hidden(&map.grid, from, *at) && !player.combat.walled.iter().any(|w| flat_distance(*w, *at) <= WALLED)).collect();
    let company = standing(player, who)?;
    let apart = |at: Pos| company.iter().map(|c| flat_distance(*c, at)).fold(f64::INFINITY, f64::min);
    let mut spots = Vec::new();
    for (way, spot) in in_walk(player, who, from, walk.min(KEEPS.0))? {
        let shown = above.iter().filter(|at| flat_distance(**at, spot) <= AIMED && !hidden(&map.grid, spot, **at)).count();
        if shown > 0 {
            let alone = if company.is_empty() { 0.0 } else { (apart(spot) - KEEPS.1).max(0.0) };
            spots.push((way + alone + A_BLOW_COSTS * free_blows(foes, from, spot) as f64 - SIGHT.0 * shown.min(SIGHT.1) as f64, way, spot));
        }
    }
    let found = spots.len();
    let Some(way) = step_to(player, who, t, foes.len(), from, walk, spots)? else { return Ok(None) };
    log_info!(LOG, "{who} has none of {} enemies in sight: it steps {way:.0} m to where the edge above them hides them no more ({found} such spots)", foes.len());
    t.hoped = above;
    Ok(Some(Step::Acted("stepped to where an enemy is in sight".into())))
}

/// Brings `who`, badly hurt and with its action spent, out of the sight of most of `foes` that see it, under a roof or behind an edge, once a turn: not past an enemy that would strike at
/// it as it goes, nor nearer to any. The step, when a walk was ordered.
pub(in crate::play::combat) fn into_cover(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64) -> Result<Option<Step>, BridgeError> {
    let walk = movement - 0.2;
    let seen = awake(foes).filter(|e| e.seen).count();
    if t.covered || t.actions > 0 || t.blows > 0 || t.walks >= MAX_WALKS || walk < LEAST || seen < SEEN_BY.0 || mind::inside(foes) {
        return Ok(None);
    }
    t.covered = true;
    if tactics::health(player, who)?.is_none_or(|share| share >= player.campaign.difficulty.share(BADLY)) {
        return Ok(None);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    let Some(map) = player.state.level.as_deref().and_then(|level| player.travel.chart.maps.peek(level)) else { return Ok(None) };
    let nearest = |at: Pos| awake(foes).map(|e| flat_distance(e.at, at)).fold(f64::INFINITY, f64::min);
    let mut spots = Vec::new();
    for (way, spot) in in_walk(player, who, from, walk)? {
        let still = awake(foes).filter(|e| !hidden(&map.grid, spot, e.at)).count();
        if still as f64 <= SEEN_BY.1 * seen as f64 && free_blows(foes, from, spot) == 0 && nearest(spot) + 1.0 >= nearest(from).min(AIMED / 2.0) {
            spots.push((way + SIGHT.0 * still as f64, way, spot));
        }
    }
    Ok(step_to(player, who, t, foes.len(), from, walk, spots)?.map(|way| {
        log_info!(LOG, "{who}, badly hurt, steps {way:.0} m into cover ({seen} enemies had it in sight)");
        Step::Acted("stepped into cover".into())
    }))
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
}
