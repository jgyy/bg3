//! The way down where no walk goes on: from a ledge, jumps to ground far below. A jump reaches farther the farther it
//! falls (the game's `Projectile_Jump` has its high-ground range extension: past `HighGroundThreshold`,
//! `HighGroundRangeMultiplier` = 1 metre across for each metre down; a little less is asked of it here), and with
//! Feather Fall no landing hurts: the Shadowfell's floating rocks are made to be crossed so.

use std::collections::{HashMap, VecDeque};

use super::grid::{Grid, Node, CELL, STEP};
use crate::bridge::osi::{flat_distance, Pos};

/// The height past which a fall adds to a jump's reach (the game's `HighGroundThreshold`).
const THRESHOLD: f64 = 2.3;
/// How much farther across a jump is asked to go for each metre fallen past that.
const PER_METRE: f64 = 0.9;
/// The farthest across a jump down is asked to go.
const ACROSS: f64 = 20.0;
/// The deepest.
const DEEPEST: f64 = 45.0;
/// The shallowest drop that is a jump down (a lower step is the walking's and the router's).
const SHALLOWEST: f64 = 1.0;
/// The most cells of one stretch of walked ground looked over.
const MOST: usize = 20_000;
/// How far around a landing the ground goes on, for a landing there to slip off no lip.
const ROOM: f64 = 1.5;
/// How near another a landing is taken to be a landing on them (who is knocked off the ledge by it, and hurt: a landing a metre from
/// another took some twenty hit points off them, six times over on the way down to the Nightsong, 2026-12-20).
pub const CROWDED: f64 = 1.8;
/// How far from a planned landing another is looked for.
const SHIFT: f64 = 3.0;

/// How far across a walker that jumps `reach` metres may jump to ground `drop` metres below.
pub fn reach_down(reach: f64, drop: f64) -> f64 {
    (reach + PER_METRE * (drop - THRESHOLD).max(0.0)).min(ACROSS.max(reach))
}

/// The stretches of ground found so far: each cell's, and each one's cells.
#[derive(Default)]
struct Grounds {
    /// the stretch a cell belongs to
    of: HashMap<Node, usize>,
    /// the cells of each
    cells: Vec<Vec<Node>>,
}

impl Grounds {
    /// The stretch of walked ground `node` belongs to, walked over when it is new.
    fn find(&mut self, grid: &Grid, node: Node) -> usize {
        if let Some(&ground) = self.of.get(&node) {
            return ground;
        }
        let ground = self.cells.len();
        let mut cells = vec![node];
        self.of.insert(node, ground);
        let mut open = VecDeque::from([node]);
        while let Some(n) = open.pop_front() {
            let height = grid.position(n)[1] as f32;
            for (de, dn) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if let Some(next) = grid.floor_near(n.0 + de, n.1 + dn, height, STEP) {
                    if cells.len() < MOST && !self.of.contains_key(&next) {
                        self.of.insert(next, ground);
                        cells.push(next);
                        open.push_back(next);
                    }
                }
            }
        }
        self.cells.push(cells);
        ground
    }
}

/// Whether the ground ends beside a cell.
fn at_edge(grid: &Grid, n: Node) -> bool {
    let height = grid.position(n)[1] as f32;
    [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(de, dn)| grid.floor_near(n.0 + de, n.1 + dn, height, STEP).is_none())
}

/// Whether the ground goes on all round a cell.
fn roomy(grid: &Grid, n: Node) -> bool {
    let height = grid.position(n)[1] as f32;
    let span = (ROOM / CELL).ceil() as i32;
    let within = |de: i32, dn: i32| f64::from(de * de + dn * dn) * CELL * CELL <= ROOM * ROOM;
    (-span..=span).all(|de| (-span..=span).all(|dn| !within(de, dn) || grid.floor_near(n.0 + de, n.1 + dn, height, STEP).is_some()))
}

/// Where to land for a jump planned at `planned`: the spot nearest it with room all round that nobody of `taken` stands
/// by; where a small rock has none, the nearest nobody stands by (the game refuses a jump onto a companion: three stood
/// above for good, their one landing occupied); the planned one when there is none.
pub fn landing(grid: &Grid, planned: Pos, taken: &[Pos]) -> Pos {
    let Some(at) = grid.nearest(planned, 1.0) else { return planned };
    let height = grid.position(at)[1] as f32;
    let span = (SHIFT / CELL).ceil() as i32;
    let free: Vec<Node> = (-span..=span)
        .flat_map(|de| (-span..=span).map(move |dn| (de, dn)))
        .filter_map(|(de, dn)| grid.floor_near(at.0 + de, at.1 + dn, height, 1.0))
        .filter(|&n| {
            let p = grid.position(n);
            taken.iter().all(|t| (t[1] - p[1]).abs() > 2.0 || flat_distance(*t, p) > CROWDED)
        })
        .collect();
    let nearest = |roomy_only: bool| free.iter().filter(|&&n| !roomy_only || roomy(grid, n)).map(|&n| grid.position(n)).min_by(|a, b| distance(*a, planned).total_cmp(&distance(*b, planned)));
    nearest(true).or_else(|| nearest(false)).unwrap_or(planned)
}

/// The map's ground about `planned` (within `AROUND` metres, about its height) that one at `from` reaches with a jump of `reach`, the
/// nearest to `planned` first: where the game has no ground for a jumper at the very spot, the next spots are asked of it.
pub fn around(grid: &Grid, planned: Pos, from: Pos, reach: f64) -> Vec<Pos> {
    let Some(at) = grid.nearest(planned, 1.0) else { return vec![planned] };
    let span = (AROUND / CELL).ceil() as i32;
    let mut spots: Vec<Pos> = (-span..=span)
        .flat_map(|de| (-span..=span).map(move |dn| (de, dn)))
        .filter_map(|(de, dn)| grid.floor_near(at.0 + de, at.1 + dn, planned[1] as f32, STEP))
        .map(|n| grid.position(n))
        .filter(|p| flat_distance(*p, planned) <= AROUND && flat_distance(from, *p) <= reach)
        .collect();
    spots.sort_by(|a, b| flat_distance(*a, planned).total_cmp(&flat_distance(*b, planned)));
    spots
}

/// The spot on the landing's floor nearest `landing` that nobody of `taken` stands within `room` metres of and `from` can reach with a
/// jump of `reach` metres (the shortest and the longest it makes); where there is none, the one of them farthest from everybody; `landing`
/// itself where no ground is in reach.
pub fn free_near(grid: &Grid, landing: Pos, taken: &[Pos], from: Pos, reach: (f64, f64), room: f64) -> Pos {
    let (east, north) = super::grid::place_of(landing[0], landing[2]);
    let apart = |a: Pos| (flat_distance(a, landing).powi(2) + (2.0 * (a[1] - landing[1])).powi(2)).sqrt();
    // (How near the nearest of them stands, those on another floor aside.)
    let berth = |p: Pos| taken.iter().filter(|t| (t[1] - p[1]).abs() <= 2.0).map(|t| flat_distance(*t, p)).fold(f64::MAX, f64::min);
    let span = 3.max(((room + 1.0) / CELL).ceil() as i32);
    let spots: Vec<Pos> = (-span..=span)
        .flat_map(|de| (-span..=span).map(move |dn| (de, dn)))
        .filter_map(|(de, dn)| grid.floor_near(east + de, north + dn, landing[1] as f32, STEP))
        .map(|node| grid.position(node))
        .filter(|p| (reach.0..=reach.1).contains(&flat_distance(from, *p)))
        .collect();
    let free = spots.iter().copied().filter(|p| berth(*p) > room).min_by(|a, b| apart(*a).total_cmp(&apart(*b)));
    free.or_else(|| spots.iter().copied().max_by(|a, b| berth(*a).total_cmp(&berth(*b)))).unwrap_or(landing)
}

/// The longest run of spots with no ground among those asked about (under a jump: a long one is a chasm).
pub fn bare_stretch(ground: &[bool]) -> usize {
    ground.split(|has| *has).map(<[bool]>::len).max().unwrap_or(0)
}

/// How far from a planned landing other spots are tried, in metres.
const AROUND: f64 = 2.5;

/// The jumps down that bring a walker from `from` to the ground at `to`, or as near it as jumps down lead, in order:
/// each from the edge of the ground walked to ground below. Empty when no jump down leads nearer.
pub fn falls(grid: &Grid, from: Pos, to: Pos, reach: f64) -> Vec<(Pos, Pos)> {
    let Some(start) = grid.nearest(from, 4.0) else { return Vec::new() };
    let mut grounds = Grounds::default();
    let first = grounds.find(grid, start);
    let goal = grid.nearest(to, 6.0).map(|n| grounds.find(grid, n));
    // Each stretch reached: the one it is jumped to from, where from and where to (the shortest such jump).
    let mut reached: HashMap<usize, (usize, Pos, Pos)> = HashMap::new();
    let mut order = VecDeque::from([first]);
    let span = (ACROSS / CELL).ceil() as i32;
    while let Some(ground) = order.pop_front() {
        if Some(ground) == goal {
            break;
        }
        let mut found: HashMap<usize, (f64, Pos, Pos)> = HashMap::new();
        let edges: Vec<Node> = grounds.cells[ground].iter().copied().filter(|&n| at_edge(grid, n)).collect();
        for &edge in edges.iter().step_by(2) {
            let a = grid.position(edge);
            for de in (-span..=span).step_by(2) {
                for dn in (-span..=span).step_by(2) {
                    for (k, &h) in grid.floors(edge.0 + de, edge.1 + dn).iter().enumerate() {
                        let drop = a[1] - f64::from(h);
                        if !(SHALLOWEST..=DEEPEST).contains(&drop) {
                            continue;
                        }
                        let land = (edge.0 + de, edge.1 + dn, k as u8);
                        let b = grid.position(land);
                        let flat = ((b[0] - a[0]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
                        if flat > reach_down(reach, drop) {
                            continue;
                        }
                        let other = grounds.find(grid, land);
                        if other == ground || other == first || reached.contains_key(&other) || found.get(&other).is_some_and(|(c, ..)| flat >= *c) {
                            continue;
                        }
                        // (A landing with room all round is better than one by the lip, which a jumper slips off.)
                        let cost = flat + if roomy(grid, land) { 0.0 } else { 8.0 };
                        if found.get(&other).is_none_or(|(c, ..)| cost < *c) {
                            found.insert(other, (cost, a, b));
                        }
                    }
                }
            }
        }
        let mut news: Vec<(usize, (f64, Pos, Pos))> = found.into_iter().collect();
        news.sort_by(|a, b| a.1 .0.total_cmp(&b.1 .0));
        for (other, (_, a, b)) in news {
            reached.insert(other, (ground, a, b));
            order.push_back(other);
        }
    }
    // The goal's ground when jumps reach it, else the one they reach nearest to the target.
    let near = |ground: usize| grounds.cells[ground].iter().map(|&n| distance(grid.position(n), to)).fold(f64::MAX, f64::min);
    let end = match goal.filter(|g| reached.contains_key(g)) {
        Some(goal) => Some(goal),
        None => reached.keys().copied().map(|g| (g, near(g))).min_by(|a, b| a.1.total_cmp(&b.1)).filter(|&(_, d)| d < near(first)).map(|(g, _)| g),
    };
    let mut jumps = Vec::new();
    let mut at = end;
    while let Some(&(before, a, b)) = at.and_then(|g| reached.get(&g)) {
        jumps.push((a, b));
        at = Some(before);
    }
    jumps.reverse();
    jumps
}

/// The distance between two positions, height counted.
fn distance(a: Pos, b: Pos) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square of cells at height `y`, `size` a side, its corner at (`east`, `north`).
    fn rock(east: i32, north: i32, size: i32, y: f32) -> impl Iterator<Item = (i32, i32, f32)> {
        (0..size).flat_map(move |i| (0..size).map(move |j| (east + i, north + j, y)))
    }

    #[test]
    fn floating_rocks_are_crossed_by_jumps_down() {
        // A rock at 20 m, one 10 m lower and 8 m across, another 12 m below that and 10 m on (too far across from the
        // first), and one far off level.
        let cells: Vec<(i32, i32, f32)> = rock(0, 0, 12, 20.0).chain(rock(28, 0, 12, 10.0)).chain(rock(60, 0, 12, -2.0)).chain(rock(0, 80, 8, 20.0)).collect();
        let grid = Grid::of(cells);
        let jumps = falls(&grid, [2.0, 20.0, 2.0], [33.0, -2.0, 3.0], 5.0);
        assert_eq!(jumps.len(), 2, "{jumps:?}");
        assert_eq!((jumps[0].0[1], jumps[0].1[1]), (20.0, 10.0));
        assert_eq!(jumps[1].1[1], -2.0);
        assert!(falls(&grid, [2.0, 20.0, 2.0], [2.0, 20.0, 42.0], 5.0).is_empty(), "no jump down leads to a level rock far off");
        assert!(reach_down(5.0, 2.0) < 5.1 && reach_down(5.0, 17.0) > 15.0, "a fall adds to the reach");
        // The landing: in from the lip, and not on one who stands there.
        let spot = landing(&grid, jumps[0].1, &[]);
        assert!(grid.nearest(spot, 0.3).is_some_and(|n| roomy(&grid, n)), "{spot:?}");
        let beside = landing(&grid, jumps[0].1, &[spot]);
        assert!(flat_distance(beside, spot) > CROWDED, "{beside:?} {spot:?}");
        // A rock too small to have room all round: a second jumper still lands beside the first.
        let small = Grid::of(rock(0, 0, 7, 0.0).collect::<Vec<_>>());
        let first = landing(&small, [1.75, 0.0, 1.75], &[]);
        let second = landing(&small, first, &[first]);
        assert!(flat_distance(second, first) > CROWDED && small.nearest(second, 0.3).is_some(), "{first:?} {second:?}");
    }

    #[test]
    fn a_jump_with_a_long_stretch_of_no_ground_under_it_is_one_over_a_chasm() {
        assert_eq!(bare_stretch(&[true, false, false, false, false, true]), 4, "the bog's deep water under Wyll's jump");
        assert_eq!(bare_stretch(&[true, false, true, false, false, true]), 2, "a fence, a table's legs");
        assert_eq!(bare_stretch(&[]), 0);
        assert_eq!(bare_stretch(&[true, true]), 0);
    }

    #[test]
    fn nobody_lands_on_one_who_stands_or_is_in_flight_there() {
        let grid = Grid::of(rock(0, 0, 16, 0.0).collect::<Vec<_>>());
        let host = [4.25, 0.0, 4.25];
        let spot = free_near(&grid, host, &[host], [4.25, 6.0, -2.0], (0.0, 20.0), CROWDED);
        assert!(flat_distance(spot, host) > CROWDED, "{spot:?}");
        // (A second, told a second later: clear of the first one's landing too.)
        let next = free_near(&grid, host, &[host, spot], [4.25, 6.0, -2.0], (0.0, 20.0), CROWDED);
        assert!(flat_distance(next, host) > CROWDED && flat_distance(next, spot) > CROWDED, "{next:?}");
        // (On a rock too small for that, the spot farthest from everybody: never the one stood on.)
        let small = Grid::of(rock(0, 0, 4, 0.0).collect::<Vec<_>>());
        let at = [0.25, 0.0, 0.25];
        let far = free_near(&small, at, &[at], [0.25, 6.0, -2.0], (0.0, 20.0), CROWDED);
        assert!(flat_distance(far, at) > 1.0, "{far:?}");
        // (One right below the ledge: no spot nearer than a jump the game makes, and not the host's.)
        let ledge = free_near(&grid, host, &[host], [4.25, -1.4, 2.75], (1.5, 5.0), 0.9);
        assert!(flat_distance(ledge, host) > 0.9 && flat_distance(ledge, [4.25, -1.4, 2.75]) >= 1.5, "{ledge:?}");
    }
}
