//! Finding a way across the ground: an A* search over the spots a character can stand on, on a grid.
//!
//! The bot has no map of a level's ground; the engine's `FindValidPosition` tells, for a point, whether a character
//! could be put there. It is no ground probe (it answers the point itself, not the ground below it), but its answers
//! have a shape: over walkable ground they start a little below the ground (about 0.85 m) and go on upwards; under a
//! floor (inside rock) and over a void, a cliff face or a building's inside they stop. So a column of questions at
//! heights a few metres apart, from well below the walker's and the target's heights to well above, tells whether the
//! column is walkable (some height answers) and roughly where its floors are (where the answers start going up). The
//! columns are also asked well below the walk's heights: one answering even there is a thin floor over some deep one
//! (a bridge, stairs or a ledge over a cavern) or open air over it, which the answers cannot tell apart. Such a column
//! is crossed only near known ground (a few metres from it, at its height: a bridge between two known floors), and
//! no walk ends on one (an order there may go down to the deep floor, at once). Two neighbouring spots join unless
//! their known floors are a cliff apart (the floors
//! seen this way can sit some metres below the ground on hollow ledges: only a big step counts). A* over them finds
//! the shortest way towards the target (to the target itself when it lies inside the grid, else to the spot that
//! leaves the least to walk). The engine walks each hop of it (finding its own way over slopes and stairs); a hop it
//! cannot walk shows up (the walker stalls) and makes the walk plan again.
//!
//! Two grids: a coarse one (a spot every 4 m, about 200 m across) for open ground and far targets, and a fine one (a
//! spot every metre, about 90 m across, centred between the walker and its target) for mountain paths, ledges and
//! doorways a coarse grid steps over.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap, VecDeque};

use serde_json::{json, Value};

use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::{Bridge, BridgeError};

/// A grid to survey.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    /// metres between neighbouring spots
    pub cell: f64,
    /// how many spots the grid reaches from its centre each way
    pub reach: i32,
    /// metres between the heights each column is asked at
    pub layer: f64,
}

/// The coarse grid: a spot every 4 m, about 200 m across (open ground, far targets).
pub const COARSE: Grid = Grid { cell: 4.0, reach: 25, layer: 4.0 };
/// The fine grid: a spot every metre, about 90 m across (mountain paths, ledges, doorways).
pub const FINE: Grid = Grid { cell: 1.0, reach: 45, layer: 3.0 };

/// How far around its place on the grid a spot's question looks.
const OFF_CELL: f64 = 0.5;
/// How far apart two known floors of neighbouring spots may be (the floors seen sit up to some metres below the
/// ground on hollow ledges: only a cliff is ruled out).
const STEP: f64 = 7.0;
/// The most heights a column is asked at.
const LAYERS: usize = 18;
/// How far above and below the walk's own heights the ground is sampled.
const BAND: f64 = 14.0;
/// How close two floors found in one column are to be the same.
const SAME: f64 = 1.5;
/// How near the walker a column without answers still counts as walkable (party members standing there block the
/// questions; they make way).
const CROWD: f64 = 2.5;
/// How many questions go to the game at once (each request waits for a pass of the story's thread: the fewer the
/// better).
const BATCH: usize = 2500;
/// How far below the band of heights each column is also asked (a column answering even there has no floor seen near
/// the walk: a thin one over a deep one, or open air).
const DEEP: [f64; 3] = [12.0, 8.0, 4.0];
/// How far from known ground a column of unseen floor may be crossed (a bridge or stairs over a cavern; open air
/// stretches farther).
const SOFT_REACH: f64 = 5.0;

/// How far past the walker and its target a fine grid near them reaches, and the least it reaches each way.
const AROUND: (f64, i32) = (12.0, 15);

impl Grid {
    /// The fine grid made only as wide as a walk of `d` metres needs (a survey of the whole square asks the game a
    /// hundred thousand questions, seconds of standing for a few metres of walk).
    pub fn near(d: f64) -> Grid {
        Grid { reach: (((d / 2.0 + AROUND.0) / FINE.cell).ceil() as i32).clamp(AROUND.1, FINE.reach), ..FINE }
    }
}

/// A spot of the grid: east and north, in cells from the grid's centre, and which of its floors.
type Spot = (i32, i32, usize);

/// A floor found in a column.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Floor {
    /// where (its height an estimate)
    at: Pos,
    /// whether its height was seen (not taken from a neighbour's)
    known: bool,
}

/// The ground of the square around a walker.
#[derive(Debug, Clone, Default)]
pub struct Ground {
    /// the grid's centre
    centre: Pos,
    /// where the walker stood
    start: Pos,
    /// metres between neighbouring spots
    cell: f64,
    /// how many spots the grid reaches from its centre each way
    reach: i32,
    /// the floors at each place of the grid that has some, lowest first
    places: BTreeMap<(i32, i32), Vec<Floor>>,
}

impl Ground {
    /// An empty grid of `cell` metres reaching `reach` spots each way from `centre`, for a walker at `start`.
    fn new(centre: Pos, start: Pos, cell: f64, reach: i32) -> Self {
        Ground { centre, start, cell, reach, places: BTreeMap::new() }
    }

    /// The place of the grid a position falls in.
    fn index(&self, p: Pos) -> (i32, i32) {
        (((p[0] - self.centre[0]) / self.cell).round() as i32, ((p[2] - self.centre[2]) / self.cell).round() as i32)
    }

    /// Whether a place lies inside the grid.
    fn inside(&self, (i, j): (i32, i32)) -> bool {
        i.abs() <= self.reach && j.abs() <= self.reach
    }

    /// The position of a grid place at height `y`.
    fn position(&self, (i, j): (i32, i32), y: f64) -> Pos {
        [self.centre[0] + f64::from(i) * self.cell, y, self.centre[2] + f64::from(j) * self.cell]
    }

    /// The floor of a spot.
    fn at(&self, s: Spot) -> Option<Floor> {
        self.places.get(&(s.0, s.1)).and_then(|g| g.get(s.2)).copied()
    }

    /// The spots of a grid place.
    fn spots(&self, i: i32, j: i32) -> impl Iterator<Item = (Spot, Floor)> + '_ {
        self.places.get(&(i, j)).into_iter().flat_map(move |g| g.iter().enumerate().map(move |(k, f)| ((i, j, k), *f)))
    }

    /// Notes a floor found at a place of the grid (once: a floor close to one known is the same).
    fn add(&mut self, i: i32, j: i32, at: Pos, known: bool) {
        let floors = self.places.entry((i, j)).or_default();
        if !floors.iter().any(|g| (g.at[1] - at[1]).abs() < SAME) {
            floors.push(Floor { at, known });
            floors.sort_by(|a, b| a.at[1].partial_cmp(&b.at[1]).unwrap_or(Ordering::Equal));
        }
    }

    /// Whether the straight line from `a` to `b` stays on walkable ground of the grid (sampled every half cell; the
    /// first metres off `a`, where the party crowds, are not looked at); None when it leaves the grid.
    pub fn clear(&self, a: Pos, b: Pos) -> Option<bool> {
        let d = flat_distance(a, b);
        let n = (d / (self.cell / 2.0)).ceil().max(1.0) as usize;
        let mut all = true;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            let p = [a[0] + (b[0] - a[0]) * t, 0.0, a[2] + (b[2] - a[2]) * t];
            let place = self.index(p);
            if !self.inside(place) {
                return None;
            }
            if flat_distance(a, p) > CROWD && !self.places.contains_key(&place) {
                all = false;
            }
        }
        Some(all)
    }

    /// Whether the grid covers a position.
    pub fn covers(&self, p: Pos) -> bool {
        self.inside(self.index(p))
    }
}

/// The heights each column is asked at, lowest first: from the walker's and the target's heights and a good way past
/// each (a way between two spots at one height may climb to a plateau above, or go down into a valley, first).
fn heights(from: f64, to: f64, layer: f64) -> Vec<f64> {
    let (lo, hi) = (from.min(to) - BAND, from.max(to) + BAND);
    let n = (((hi - lo) / layer).ceil() as usize + 1).min(LAYERS);
    let mut hs: Vec<f64> = (0..n).map(|k| lo + (hi - lo) * k as f64 / (n - 1).max(1) as f64).collect();
    hs.push(from);
    hs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    hs.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    hs
}

/// The floors a column's answers show (by height, lowest first): where the answers start going up, each given as the
/// lowest height that answered there (a point the engine places on that floor: an order to it goes to that floor, not
/// to one below it, which a height under where the answers start would); a column answering at its lowest height has a
/// floor of unknown height (None) below the rest.
fn floors(hs: &[f64], answers: &[bool]) -> Vec<Option<f64>> {
    let mut out = Vec::new();
    for k in 0..hs.len().min(answers.len()) {
        if !answers[k] {
            continue;
        }
        if k == 0 {
            out.push(None);
        } else if !answers[k - 1] {
            out.push(Some(hs[k]));
        }
    }
    out
}

/// Samples the ground of `grid` centred on `centre` for `who` walking from `from` towards a target at `to_height`
/// (batches of questions); `bad` rules spots out (chasms, dead ends, enemies too strong).
pub fn survey(bridge: &Bridge, who: &str, grid: Grid, centre: Pos, from: Pos, to_height: f64, bad: &dyn Fn(Pos) -> bool) -> Result<Ground, BridgeError> {
    let band = heights(from[1], to_height, grid.layer);
    let lowest = band.first().copied().unwrap_or(from[1]);
    let hs: Vec<f64> = DEEP.iter().map(|d| lowest - d).chain(band.iter().copied()).collect();
    let mut ground = Ground::new(centre, from, grid.cell, grid.reach);
    let mut columns = Vec::new();
    for i in -grid.reach..=grid.reach {
        for j in -grid.reach..=grid.reach {
            columns.push((i, j));
        }
    }
    let mut asks = Vec::with_capacity(columns.len() * hs.len());
    for &(i, j) in &columns {
        let p = ground.position((i, j), 0.0);
        for h in &hs {
            asks.push(json!({ "query": "FindValidPosition", "args": [p[0], h, p[2], OFF_CELL, who, 0, null, null, null] }));
        }
    }
    let mut answers = Vec::with_capacity(asks.len());
    for chunk in asks.chunks(BATCH) {
        answers.extend(bridge.batch(chunk)?.iter().map(|a| a.get("ok").and_then(Value::as_bool) == Some(true)));
    }
    let mut unseen = Vec::new();
    for (c, &(i, j)) in columns.iter().enumerate() {
        let column = answers.get(c * hs.len()..(c + 1) * hs.len()).unwrap_or(&[]);
        let mut found = floors(&hs, column);
        let near_walker = flat_distance(ground.position((i, j), 0.0), from) <= CROWD;
        if found.is_empty() && near_walker {
            found.push(Some(from[1]));
        }
        for f in found {
            match f {
                Some(y) => {
                    let p = ground.position((i, j), y);
                    if !bad(p) {
                        ground.add(i, j, p, true);
                    }
                }
                None => unseen.push((i, j)),
            }
        }
    }
    let steps = (SOFT_REACH / grid.cell).ceil() as usize;
    fill(&mut ground, unseen, steps, bad);
    Ok(ground)
}

/// Gives the columns whose floor was not seen, within `steps` cells of known ground, the height of the nearest known
/// floor (as floors of unknown height: crossed, never ended on); the farther ones are left out.
fn fill(ground: &mut Ground, unseen: Vec<(i32, i32)>, steps: usize, bad: &dyn Fn(Pos) -> bool) {
    let mut waiting: BTreeMap<(i32, i32), ()> = unseen.into_iter().map(|p| (p, ())).collect();
    let mut queue: VecDeque<((i32, i32), f64, usize)> = VecDeque::new();
    for (&place, floors) in &ground.places {
        if let Some(f) = floors.first() {
            queue.push_back((place, f.at[1], 0));
        }
    }
    while let Some(((i, j), y, d)) = queue.pop_front() {
        if d >= steps {
            continue;
        }
        for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let next = (i + di, j + dj);
            if waiting.remove(&next).is_some() {
                let p = ground.position(next, y);
                if !bad(p) {
                    ground.add(next.0, next.1, p, false);
                }
                queue.push_back((next, y, d + 1));
            }
        }
    }
}

/// A spot waiting in the search, by its estimated cost.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Open {
    /// cost so far plus the estimate of what is left
    f: f64,
    /// the spot (None: the walker's own)
    spot: Option<Spot>,
}

impl Eq for Open {}

impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        other.f.partial_cmp(&self.f).unwrap_or(Ordering::Equal).then_with(|| self.spot.cmp(&other.spot))
    }
}

impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// How far a position is from the target, height counted (a plateau above is not "there").
fn left(p: Pos, to: Pos) -> f64 {
    (flat_distance(p, to).powi(2) + (p[1] - to[1]).powi(2)).sqrt()
}

/// The way from the walker towards `to`: the spots to pass, in order (the last is the target's spot when the target
/// is inside the grid, else the spot that leaves the least to walk); None when no way leaves the walker's spot.
pub fn way(ground: &Ground, to: Pos) -> Option<Vec<Pos>> {
    let start = ground.index(ground.start);
    let mut cost: BTreeMap<Option<Spot>, f64> = BTreeMap::from([(None, 0.0)]);
    let mut came: BTreeMap<Spot, Option<Spot>> = BTreeMap::new();
    let mut open = BinaryHeap::from([Open { f: left(ground.start, to), spot: None }]);
    let mut best: (Option<Spot>, f64) = (None, left(ground.start, to));
    while let Some(Open { spot, .. }) = open.pop() {
        let here = cost[&spot];
        let (ci, cj, p) = match spot {
            None => (start.0, start.1, Floor { at: ground.start, known: true }),
            Some(s) => match ground.at(s) {
                Some(f) => (s.0, s.1, f),
                None => continue,
            },
        };
        if spot.is_some() && left(p.at, to) < SAME * 2.0 {
            best = (spot, 0.0);
            break;
        }
        for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            for (next, q) in ground.spots(ci + di, cj + dj) {
                let rise = (q.at[1] - p.at[1]).abs();
                if p.known && q.known && rise > STEP {
                    continue;
                }
                // A smooth way is better than one up and down steps.
                let c = here + flat_distance(p.at, q.at) + 0.3 * if p.known && q.known { rise } else { 0.0 };
                if cost.get(&Some(next)).is_none_or(|&old| c < old) {
                    cost.insert(Some(next), c);
                    came.insert(next, spot);
                    let h = left(q.at, to);
                    if h < best.1 {
                        best = (Some(next), h);
                    }
                    open.push(Open { f: c + h, spot: Some(next) });
                }
            }
        }
    }
    let mut at = best.0?;
    let mut spots = vec![at];
    while let Some(&Some(prev)) = came.get(&at) {
        spots.push(prev);
        at = prev;
    }
    spots.reverse();
    // (Spots of unseen floor are crossed, never walked to: only the known ones are the way's.)
    Some(spots.iter().filter_map(|s| ground.at(*s).filter(|f| f.known).map(|f| f.at)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The coarse cell, for the tests' grids.
    const CELL: f64 = 4.0;
    /// The tests' grids' reach.
    const REACH: i32 = 25;

    /// An empty test grid round the origin, the walker there.
    fn grid() -> Ground {
        Ground::new([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], CELL, REACH)
    }

    /// Flat ground with a wall of no ground across it (east 3, from north -10 to 6), the walker at the centre.
    fn walled() -> Ground {
        let mut g = grid();
        for i in -REACH..=REACH {
            for j in -REACH..=REACH {
                if i == 3 && (-10..=6).contains(&j) {
                    continue;
                }
                g.add(i, j, [f64::from(i) * CELL, 0.0, f64::from(j) * CELL], true);
            }
        }
        g
    }

    #[test]
    fn the_way_goes_round_a_wall() {
        let g = walled();
        let way = way(&g, [10.0 * CELL, 0.0, 0.0]).unwrap();
        assert_eq!(way.last(), Some(&[10.0 * CELL, 0.0, 0.0]));
        assert!(way.iter().all(|p| !(p[0] == 3.0 * CELL && p[2] >= -10.0 * CELL && p[2] <= 6.0 * CELL)), "never through the wall");
        assert!(way.iter().any(|p| p[2] >= 7.0 * CELL || p[2] <= -11.0 * CELL), "round one end of it");
        assert_eq!(g.clear([0.0, 0.0, 0.0], [10.0 * CELL, 0.0, 0.0]), Some(false), "the straight line crosses the wall");
        assert_eq!(g.clear([0.0, 0.0, 0.0], [0.0, 0.0, 10.0 * CELL]), Some(true));
        assert_eq!(g.clear([0.0, 0.0, 0.0], [0.0, 0.0, 1000.0]), None, "off the grid");
    }

    #[test]
    fn a_far_target_is_walked_towards_to_the_grid_s_edge() {
        let g = walled();
        let way = way(&g, [0.0, 0.0, 1000.0]).unwrap();
        assert_eq!(way.last().map(|p| p[2]), Some(f64::from(REACH) * CELL));
    }

    #[test]
    fn a_plateau_is_reached_by_its_ramp_not_up_its_cliff() {
        // A valley at height 0, a plateau at 30 east of a cliff (east 5 on), a ramp up along the north edge (2.5 m a
        // cell, from east -8).
        let mut g = grid();
        for i in -REACH..=REACH {
            for j in -REACH..=REACH {
                let ramp = j >= 15 && (-8..5).contains(&i);
                let h = if i >= 5 {
                    30.0
                } else if ramp {
                    (f64::from(i + 9) * 2.5).min(30.0)
                } else {
                    0.0
                };
                g.add(i, j, [f64::from(i) * CELL, h, f64::from(j) * CELL], true);
                if ramp {
                    g.add(i, j, [f64::from(i) * CELL, 0.0, f64::from(j) * CELL], true);
                }
            }
        }
        let way = way(&g, [10.0 * CELL, 30.0, 0.0]).unwrap();
        assert_eq!(way.last().map(|p| p[1]), Some(30.0), "up on the plateau");
        assert!(way.iter().any(|p| p[2] >= 15.0 * CELL), "by the ramp");
    }

    #[test]
    fn a_ledge_of_unknown_height_joins_its_neighbours() {
        // A path at 10 m (the walker on it), its middle a ledge over a hollow (the answers start below the band: height
        // unknown), a cliff of 20 m beside it.
        let mut g = Ground::new([0.0, 0.0, 0.0], [0.0, 10.0, 0.0], CELL, REACH);
        for i in -REACH..=REACH {
            g.add(i, 0, [f64::from(i) * CELL, 10.0, 0.0], (i - 5).abs() > 2);
            g.add(i, 1, [f64::from(i) * CELL, 30.0, CELL], true);
        }
        let way = way(&g, [20.0 * CELL, 10.0, 0.0]).unwrap();
        assert_eq!(way.last(), Some(&[20.0 * CELL, 10.0, 0.0]), "along the path, over the ledge");
        assert!(way.iter().all(|p| p[1] == 10.0), "never up the cliff");
    }

    #[test]
    fn floors_are_where_the_answers_start() {
        let hs = [40.0, 43.0, 46.0, 49.0, 52.0, 55.0];
        assert_eq!(floors(&hs, &[false, false, true, true, true, true]), vec![Some(46.0)], "the lowest height that answered");
        assert_eq!(floors(&hs, &[true, true, false, false, true, true]), vec![None, Some(52.0)], "a hollow under a ledge, the ledge's floor");
        assert_eq!(floors(&hs, &[false; 6]), Vec::<Option<f64>>::new());
    }

    #[test]
    fn unseen_floors_near_known_ground_are_crossed_the_far_ones_not() {
        let mut g = grid();
        g.add(1, 0, [CELL, 12.0, 0.0], true);
        fill(&mut g, vec![(2, 0), (3, 0), (9, 9)], 2, &|_| false);
        assert_eq!(g.at((3, 0, 0)).map(|f| (f.at[1], f.known)), Some((12.0, false)), "two cells from known ground");
        assert_eq!(g.at((9, 9, 0)), None, "too far from any known floor");
    }

    #[test]
    fn the_heights_sampled_span_the_walk() {
        let hs = heights(-31.0, 46.0, COARSE.layer);
        assert!(hs.len() <= LAYERS + 1 && hs.iter().any(|h| *h <= -31.0) && hs.iter().any(|h| *h >= 46.0));
        assert!(hs.windows(2).all(|w| w[0] < w[1]), "lowest first");
        let flat = heights(10.0, 10.0, FINE.layer);
        assert!(flat.iter().any(|h| *h <= -3.0) && flat.iter().any(|h| *h >= 23.0), "a flat walk still looks for plateaus and valleys");
    }
}
