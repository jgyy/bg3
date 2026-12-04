//! The way across a level's ground: an A* search over the walkable cells of its grid ([`super::grid`]).
//!
//! Two cells join when they are neighbours (corners too, if both cells beside the corner are ground) and a step at
//! most apart in height. Floors that no walk joins are joined by what a character climbs ([`Link`]: a ladder, used at
//! one end to come out at the other), and ground parted by a void no wider than anyone jumps (the gap of a broken
//! bridge, a crack in a floor) is joined by a jump straight across it: from the ground's edge, over places with
//! nothing at that height, to ground at about that height (a wall is no void: its foot is in the grid). The search is
//! for the shortest way that keeps a little off the walls and walks where it can; when the target cannot be reached,
//! it ends at the ground that leaves the least to go.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use super::grid::{Grid, Node, CELL, STEP};
use crate::bridge::osi::Pos;

/// How far from a target its ground may be (a device on a wall, a character on a perch).
const GOAL_REACH: f64 = 6.0;
/// How far from its own position a walker's ground is looked for.
const START_REACH: f64 = 4.0;
/// How far from a link's end the ground it joins is looked for.
const LINK_REACH: f64 = 3.0;
/// The most cells one search looks at.
const MAX_CELLS: usize = 1_500_000;
/// What a cell beside a wall costs more than open ground, in metres (the way keeps off the walls where it can).
const WALL_COST: f32 = 0.6;
/// What climbing costs besides its height, in metres.
const CLIMB_COST: f32 = 4.0;
/// How far around a spot to keep off (a door that stays shut, a jump that failed) no cell is walked or landed on.
const KEEP_OFF: f64 = 1.5;
/// The farthest a jump goes, between the middles of the cells it joins (anyone's jump goes this far).
pub const MAX_JUMP: f64 = 5.0;
/// What a jump costs besides its length, in metres (a walk not much longer is taken instead).
const JUMP_COST: f32 = 6.0;
/// How far above the ground jumped from a jump may land.
const JUMP_UP: f32 = 1.0;
/// How far below the ground jumped from a jump may land.
const JUMP_DOWN: f32 = 2.5;
/// How near the jump's height a cell is in its way (ground, or a wall's foot).
const IN_THE_WAY: f32 = 2.0;
/// How many cells that are no ground a void's edge may have at each end (a bridge's broken lip).
const LIP: i32 = 3;
/// The mark of a jump among the links a cell was reached by.
const JUMPED: usize = usize::MAX;

/// Something a character uses at one place to come out at another: a ladder.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// the item to use
    pub item: String,
    /// its one end
    pub low: Pos,
    /// its other end
    pub high: Pos,
}

/// A stretch of a way.
#[derive(Debug, Clone, PartialEq)]
pub enum Leg {
    /// walk to this spot
    Walk(Pos),
    /// use this item, standing by it, to come out at this spot
    Use(String, Pos),
    /// jump from the spot before to this one, across a void
    Jump(Pos),
}

/// A way found.
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    /// its stretches, in order (the walker's own spot left out)
    pub legs: Vec<Leg>,
    /// how far from the target it ends (height counted)
    pub short: f64,
}

/// A cell waiting in the search, by its estimated cost.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Open {
    /// cost so far plus the estimate of what is left
    estimate: f32,
    /// the cell
    node: Node,
}

impl Eq for Open {}

impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        other.estimate.total_cmp(&self.estimate).then_with(|| self.node.cmp(&other.node))
    }
}

impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The distance between two positions, height counted.
fn distance(a: Pos, b: Pos) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The ground of a link's two ends, when the grid has both.
fn ends(grid: &Grid, link: &Link) -> Option<(Node, Node)> {
    Some((grid.nearest(link.low, LINK_REACH)?, grid.nearest(link.high, LINK_REACH)?))
}

/// Where a jump from `node` (at `height`) in the direction (`de`, `dn`) lands, and how many cells off: the first ground
/// at about that height past a void, the void's lips aside; None when ground, a wall or nothing within a jump is there.
fn jump(grid: &Grid, node: Node, height: f32, de: i32, dn: i32) -> Option<(Node, i32)> {
    let length = if de != 0 && dn != 0 { std::f64::consts::SQRT_2 } else { 1.0 } * CELL;
    let reach = (MAX_JUMP / length).floor() as i32;
    // Past the take-off's lip, the void, then the landing's lip: in that order only.
    let (mut lip, mut voids, mut far_lip) = (0, 0, 0);
    for k in 1..=reach {
        let (east, north) = (node.0 + k * de, node.1 + k * dn);
        let landing =
            grid.floors(east, north).iter().enumerate().filter(|(_, h)| **h - height <= JUMP_UP && height - **h <= JUMP_DOWN).min_by(|a, b| (a.1 - height).abs().total_cmp(&(b.1 - height).abs()));
        if let Some((floor, _)) = landing {
            return (voids > 0 && k >= 2).then_some(((east, north, floor as u8), k));
        }
        if grid.void(east, north, height, IN_THE_WAY) {
            if far_lip > 0 {
                return None;
            }
            voids += 1;
        } else if voids == 0 {
            lip += 1;
            if lip > LIP {
                return None;
            }
        } else {
            far_lip += 1;
            if far_lip > LIP {
                return None;
            }
        }
    }
    None
}

/// The way from `from` to `to` over `grid`, using `links` where no walk joins the floors and keeping off the spots
/// in `shut` (doors that stay shut, jumps that failed); None when the walker stands on no ground the grid knows.
pub fn route(grid: &Grid, from: Pos, to: Pos, links: &[Link], shut: &[Pos]) -> Option<Route> {
    let start = grid.nearest(from, START_REACH)?;
    let goal = grid.nearest(to, GOAL_REACH);
    let joins: Vec<(Node, Node, usize)> = links.iter().enumerate().filter_map(|(i, l)| ends(grid, l).map(|(a, b)| (a, b, i))).collect();
    // What each cell reached cost, where it was reached from, and by which link (if by one).
    let mut reached: HashMap<Node, (f32, Node, Option<usize>)> = HashMap::from([(start, (0.0, start, None))]);
    let mut open = BinaryHeap::from([Open { estimate: distance(grid.position(start), to) as f32, node: start }]);
    let mut best = (start, distance(grid.position(start), to));
    let mut looked = 0;
    while let Some(Open { node, estimate }) = open.pop() {
        let here = grid.position(node);
        let cost = reached[&node].0;
        if estimate > cost + distance(here, to) as f32 + 0.01 {
            continue; // reached more cheaply since it was queued
        }
        let left = distance(here, to);
        if left < best.1 {
            best = (node, left);
        }
        looked += 1;
        if Some(node) == goal || looked > MAX_CELLS {
            break;
        }
        let height = here[1] as f32;
        let beside = |de: i32, dn: i32| grid.floor_near(node.0 + de, node.1 + dn, height, STEP);
        let mut next: Vec<(Node, f32, Option<usize>)> = Vec::with_capacity(10);
        for (de, dn) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let Some(n) = beside(de, dn) else { continue };
            if !shut.is_empty() && shut.iter().any(|s| distance(grid.position(n), *s) <= KEEP_OFF) {
                continue;
            }
            if de != 0 && dn != 0 && (beside(de, 0).is_none() || beside(0, dn).is_none()) {
                continue; // no cutting a wall's corner
            }
            let rise = (grid.position(n)[1] as f32 - height).abs();
            let walls = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|(e, d)| grid.floor_near(n.0 + e, n.1 + d, height, STEP).is_none()).count();
            let length = if de != 0 && dn != 0 { std::f32::consts::SQRT_2 } else { 1.0 } * CELL as f32;
            next.push((n, length + 0.3 * rise + if walls > 0 { WALL_COST } else { 0.0 }, None));
        }
        // Where the ground ends: a jump across the void, if ground lies within one.
        for (de, dn) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            if beside(de, dn).is_some() {
                continue;
            }
            let Some((n, cells)) = jump(grid, node, height, de, dn) else { continue };
            if !shut.is_empty() && shut.iter().any(|s| distance(grid.position(n), *s) <= KEEP_OFF) {
                continue;
            }
            let length = if de != 0 && dn != 0 { std::f32::consts::SQRT_2 } else { 1.0 } * CELL as f32 * cells as f32;
            next.push((n, length + JUMP_COST, Some(JUMPED)));
        }
        for &(a, b, i) in &joins {
            for (near, far) in [(a, b), (b, a)] {
                if near == node {
                    next.push((far, (grid.position(far)[1] as f32 - height).abs() + CLIMB_COST, Some(i)));
                }
            }
        }
        for (n, step, link) in next {
            let c = cost + step;
            if reached.get(&n).is_none_or(|&(old, _, _)| c < old) {
                reached.insert(n, (c, node, link));
                open.push(Open { estimate: c + distance(grid.position(n), to) as f32, node: n });
            }
        }
    }
    let mut legs = Vec::new();
    let mut at = best.0;
    while at != start {
        let (_, before, link) = reached[&at];
        legs.push(match link {
            Some(JUMPED) => Leg::Jump(grid.position(at)),
            Some(i) => Leg::Use(links[i].item.clone(), grid.position(at)),
            None => Leg::Walk(grid.position(at)),
        });
        at = before;
    }
    legs.reverse();
    Some(Route { legs, short: best.1 })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A room of `wide` by `deep` cells at height `y`, its corner at cell (`east`, `north`).
    fn room(east: i32, north: i32, wide: i32, deep: i32, y: f32) -> Vec<(i32, i32, f32)> {
        (0..wide).flat_map(|i| (0..deep).map(move |j| (east + i, north + j, y))).collect()
    }

    /// The middle of a cell at a height.
    fn spot(east: i32, north: i32, y: f64) -> Pos {
        [(f64::from(east) + 0.5) * CELL, y, (f64::from(north) + 0.5) * CELL]
    }

    #[test]
    fn the_way_goes_through_the_doorway() {
        // Two rooms side by side, a wall between them (no cells at east 10) but for a doorway at north 18.
        let mut cells = room(0, 0, 10, 20, 5.0);
        cells.extend(room(11, 0, 10, 20, 5.0));
        cells.push((10, 18, 5.0));
        let mut grid = Grid::of(cells);
        for north in (0..20).filter(|n| *n != 18) {
            grid.block(10, north, 5.0);
        }
        let way = route(&grid, spot(2, 2, 5.0), spot(18, 2, 5.0), &[], &[]).unwrap();
        assert!(way.short < 0.1, "it gets there");
        assert!(way.legs.contains(&Leg::Walk(spot(10, 18, 5.0))), "through the doorway");
        assert!(way.legs.iter().all(|l| matches!(l, Leg::Walk(_))));
        // The straight line is no way: the grid says so.
        assert!(!grid.clear((2, 2, 0), (18, 2, 0)));
        // A door that stays shut in the doorway: the way ends before it.
        let shut = route(&grid, spot(2, 2, 5.0), spot(18, 2, 5.0), &[], &[spot(10, 18, 5.0)]).unwrap();
        assert!(shut.short > 3.0 && shut.legs.iter().all(|l| !matches!(l, Leg::Walk(p) if p[0] > 5.0)), "it stays in the first room");
    }

    #[test]
    fn a_floor_above_is_reached_by_its_ladder() {
        // A hold at 2 m and a deck at 12 m right above it; a ladder at the hold's far end.
        let mut cells = room(0, 0, 20, 4, 2.0);
        cells.extend(room(0, 0, 20, 4, 12.0));
        let grid = Grid::of(cells);
        let (from, to) = (spot(1, 1, 2.0), spot(1, 2, 12.0));
        let stuck = route(&grid, from, to, &[], &[]).unwrap();
        assert!(stuck.short > 9.0, "no walk leads up: it ends under the target");
        let ladder = Link { item: "TOOL_Ladder_x".into(), low: spot(18, 1, 2.0), high: spot(18, 1, 12.0) };
        let way = route(&grid, from, to, std::slice::from_ref(&ladder), &[]).unwrap();
        assert!(way.short < 0.1);
        let climbs: Vec<&Leg> = way.legs.iter().filter(|l| matches!(l, Leg::Use(..))).collect();
        assert_eq!(climbs, [&Leg::Use("TOOL_Ladder_x".into(), spot(18, 1, 12.0))]);
        // And down again by the same ladder.
        let down = route(&grid, to, from, &[ladder], &[]).unwrap();
        assert!(down.short < 0.1 && down.legs.contains(&Leg::Use("TOOL_Ladder_x".into(), spot(18, 1, 2.0))));
    }

    #[test]
    fn a_void_is_jumped_and_a_wall_is_not() {
        // A road 4 cells wide running north, broken by a gap of 7 cells (3.5 m) with a lip of 1 cell at each end.
        let mut cells = room(0, 0, 4, 20, 30.0);
        cells.extend(room(0, 29, 4, 20, 30.0));
        let mut grid = Grid::of(cells.clone());
        for east in 0..4 {
            grid.block(east, 20, 30.0);
            grid.block(east, 28, 30.0);
        }
        let (from, to) = (spot(1, 2, 30.0), spot(1, 45, 30.0));
        let way = route(&grid, from, to, &[], &[]).unwrap();
        assert!(way.short < 0.1, "across the gap");
        let jumps: Vec<&Leg> = way.legs.iter().filter(|l| matches!(l, Leg::Jump(_))).collect();
        assert_eq!(jumps.len(), 1);
        let Leg::Jump(landing) = jumps[0] else { panic!() };
        assert!((landing[2] - spot(1, 29, 30.0)[2]).abs() < 0.01, "it lands on the first ground past the gap");
        let before = way.legs.iter().position(|l| matches!(l, Leg::Jump(_))).unwrap();
        assert!(matches!(&way.legs[before - 1], Leg::Walk(p) if (p[2] - spot(1, 19, 30.0)[2]).abs() < 0.01), "from the last ground before it");
        // A jump that failed is not tried again: the way ends before the gap.
        let kept_off = route(&grid, from, to, &[], &[*landing, spot(0, 29, 30.0), spot(2, 29, 30.0), spot(3, 29, 30.0)]).unwrap();
        assert!(kept_off.short > 7.0 && kept_off.legs.iter().all(|l| matches!(l, Leg::Walk(_))));
        // The same gap filled with a wall (cells that are no ground all the way) is no jump.
        let mut walled = Grid::of(cells.clone());
        for east in 0..4 {
            for north in 20..29 {
                walled.block(east, north, 30.0);
            }
        }
        assert!(route(&walled, from, to, &[], &[]).unwrap().short > 7.0, "a wall stops the way");
        // A gap wider than a jump (6 m) is none either, nor is ground far below a landing.
        let mut wide = room(0, 0, 4, 20, 30.0);
        wide.extend(room(0, 32, 4, 20, 30.0));
        assert!(route(&Grid::of(wide), from, spot(1, 45, 30.0), &[], &[]).unwrap().short > 7.0);
        let mut deep = room(0, 0, 4, 20, 30.0);
        deep.extend(room(0, 27, 4, 20, 20.0));
        assert!(route(&Grid::of(deep), from, spot(1, 45, 20.0), &[], &[]).unwrap().short > 7.0);
    }

    #[test]
    fn a_walker_off_the_grid_has_no_way() {
        let grid = Grid::of(room(0, 0, 4, 4, 0.0));
        assert_eq!(route(&grid, [500.0, 0.0, 500.0], [1.0, 0.0, 1.0], &[], &[]), None);
        // A target off the ground is walked towards as far as the ground goes.
        let way = route(&grid, spot(0, 0, 0.0), [30.0, 0.0, 0.75], &[], &[]).unwrap();
        assert_eq!(way.legs.last(), Some(&Leg::Walk(spot(3, 1, 0.0))));
    }
}
