//! The way across a level's ground: an A* search over the walkable cells of its grid ([`super::grid`]).
//!
//! Two cells join when they are neighbours (corners too, if both cells beside the corner are ground) and a step at
//! most apart in height. Floors that no walk joins are joined by what a character climbs ([`Link`]: a ladder, used at
//! one end to come out at the other), and ground parted by a void no wider than anyone jumps (the gap of a broken
//! bridge, a crack in a floor) is joined by a jump straight across it: from the ground's edge, over places with
//! nothing at that height, to ground at about that height (a wall is no void: its foot is in the grid). The search is
//! for the shortest way that keeps a little off the walls and walks where it can; when the target cannot be reached,
//! it ends at the ground that leaves the least to go. Ground inside a deadly space is no ground ([`Grid::doom`]):
//! the way keeps to the middle of the ground beside one, and no jump goes through one.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use super::barrier::{crossing, Line, HALF_DOOR};
use super::falls::off_a_sliver;
use super::grid::{Cells, Floor, Grid, Node, CELL, STEP};
use crate::bridge::osi::Pos;

/// How far from a target its ground may be (a device on a wall, a character on a perch).
const GOAL_REACH: f64 = 6.0;
/// How far from its own position a walker's ground is looked for.
const START_REACH: f64 = 4.0;
/// How far off the ground a way starts from may be, for a walker that stands where the map has none (a lift's platform):
/// at about its own height.
const OFF_MAP_REACH: f64 = 12.0;
/// How much higher or lower than such a walker that ground may lie.
const OFF_MAP_HEIGHT: f64 = 2.5;
/// How far from a link's end the ground it joins is looked for.
pub const LINK_REACH: f64 = 3.0;
/// The most cells one search looks at.
const MAX_CELLS: usize = 1_500_000;
/// What a cell beside a wall costs more than open ground, in metres (the way keeps off the walls where it can).
const WALL_COST: f32 = 0.6;
/// What climbing costs besides its height, in metres.
const CLIMB_COST: f32 = 4.0;
/// What a door, a hatch or a ladder that sets its user down elsewhere costs, in metres: it carries the whole party off at once, which to
/// whoever watches is a teleport, so it is taken where no walk of about that length leads there. (At a climb's 4 m the party was whisked
/// up the Elfsong's ladder onto the roofs and down its hatch again for a barrel or to cut a corner, ten times in a day, 2026-12-16.)
pub const PASSAGE_COST: f32 = 60.0;
/// How far around a spot to keep off (a door that stays shut, a jump that failed) no cell is walked or landed on.
pub const KEEP_OFF: f64 = 1.5;
/// A spot no cell near is walked or landed on, and how near one comes to it at most, in metres.
pub type Kept = (Pos, f64);
/// How far beyond the berth of a spot that is passed closely ground costs more, in metres, and what it costs more there: the way
/// goes by it wide where there is room (those who follow walk beside its line), and narrowly where there is not.
const SHY: (f64, f32) = (1.0, 3.0);
/// What a floor is marked as: ground like any other.
const FREE: u8 = 0;
/// Ground beside a spot that is passed closely.
const BESIDE_IT: u8 = 1;
/// Ground kept off.
const OFF: u8 = 2;
/// What a cell on a deadly space's edge costs more than open ground, in metres (the way keeps to the middle of what
/// ground there is beside such a space).
const EDGE_COST: f32 = 4.0;
/// How wide a berth the way gives a danger (enemies too strong for the walker's party see it from about that far).
pub const DANGER_BERTH: f64 = 32.0;
/// What a cell within a danger's berth costs more than open ground, in metres: a way round that is not some six
/// times as long is taken instead; where there is none, the way passes the danger all the same.
const DANGER_COST: f32 = 2.5;
/// How near a spot where a jump did not land no jump starts or lands (the next spot along a wall mistaken for a gap
/// is no better than the last).
pub const NO_JUMP: f64 = 6.0;
/// How near an end of a leap known by hand such a spot must lie to shut it, in metres: a miss of its own, not one of the ledges beside it.
const LEAP_MISSED: f64 = 1.0;
/// How near a spot a jump was refused from no other starts, in metres.
const SAME_LIP: f64 = 0.6;
/// The farthest a jump goes on any way, between the middles of the cells it joins (whoever jumps farther is not
/// asked to: the map does not tell what a longer leap would clear).
pub const MAX_JUMP: f64 = 5.0;
/// The least a walker must be able to jump to take a ledge (a step too high to walk).
const LEDGE_JUMP: f64 = 2.0;
/// What a jump costs besides its length, in metres (a walk not much longer is taken instead).
const JUMP_COST: f32 = 6.0;
/// What a jump or a ledge costs more for each one who comes after the walker over it, in metres: they are led to its lip and jump one
/// after another, some two seconds each, the leader holding at the landing meanwhile. (A gap of five metres took a party of four five
/// to nine seconds, the time of a walk of thirty to fifty metres; hopped over and back for a spot ten metres off, it cost the party a
/// quarter of a minute, 2026-12-18.)
const FOLLOWER_COST: f32 = 10.0;
/// What a climb costs more for each one who comes after the walker up or down it, in metres: they go one after another, and the walker waits. (Twenty-seven ladders of a party of four in five hours
/// cost it seven seconds of standing each, the time of a walk of some thirty metres, 2026-12-28.)
const CLIMBER_COST: f32 = 8.0;
/// How far apart in height a link's ends are at the least for it to be a climb and no gate or plank walked over, in metres.
const A_CLIMB: f32 = 1.5;
/// How far above the ground jumped from a jump may land.
const JUMP_UP: f32 = 1.0;
/// How far below the take-off there must be nothing for a gap to be one over a deadly drop: who comes up short falls to
/// its death. (Taken as two and a half metres, nearly every ledge of the land was one, and the land was cut apart: of
/// nine hundred places unseen, a walk led to three.)
const DEADLY_FALL: f32 = 8.0;
/// How far below the ground jumped from a jump may land (a drop no deeper hurts nobody: the way down into the
/// orthon's lair in the Gauntlet of Shar is one of 2.8 m).
const JUMP_DOWN: f32 = 3.2;
/// How near the jump's height a cell is in its way (ground, or a wall's foot).
const IN_THE_WAY: f32 = 2.0;
/// How far above the ground jumped from a jump up a ledge may land (a step too high to walk: a low wall's top, a
/// terrace's edge).
const LEDGE_UP: f32 = 2.2;
/// What a jump up or down a ledge costs besides its height, in metres (a walk round is taken where there is one: the
/// map does not tell what stands on a ledge's edge).
const LEDGE_COST: f32 = 14.0;
/// How many cells that are no ground a void's edge may have at each end (a bridge's broken lip).
const LIP: i32 = 3;
/// How a cell was reached: not at all, by a step, by a jump, or (from this number on) by a link.
const UNREACHED: u32 = 0;
/// See [`UNREACHED`].
const WALKED: u32 = 1;
/// See [`UNREACHED`].
const JUMPED: u32 = 2;
/// See [`UNREACHED`].
const LINKED: u32 = 3;
/// How many bits of a place's coordinates tell where it is within a block of [`barred`]'s.
const BAR_BLOCK: i32 = 4;
/// The item of a link that is no climb but a jump down ([`super::falls`]): taken one way, from its high end to its low.
pub const FALL: &str = "fall";
/// The item of a link that is a jump made by hand both ways (a ledge higher than the router's own jumps climb).
pub const LEAP: &str = "leap";

/// Something a character uses at one place to come out at another: a ladder, or a door that leads elsewhere.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Link {
    /// the item to use
    pub item: String,
    /// its one end
    pub low: Pos,
    /// its other end
    pub high: Pos,
    /// whether it leads only from its one end to its other (a door that sets its user down elsewhere: the way back is
    /// the other door's)
    pub one_way: bool,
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

/// How much a metre of height counts against a metre along the ground where no walk gets to a target: a spot on the
/// target's own floor some metres off serves better than one right below it (nothing is used or talked to through a
/// floor).
const FLOOR_WEIGHT: f64 = 2.0;
/// How far above or below a target ground may lie and be of its floor (a lever or a lamp stands above its floor).
const FLOOR_SPAN: f64 = 2.0;

/// How near `p` counts as to the target `to` when no walk gets there.
fn nearness(p: Pos, to: Pos) -> f64 {
    ((p[0] - to[0]).powi(2) + (p[2] - to[2]).powi(2)).sqrt() + FLOOR_WEIGHT * (p[1] - to[1]).abs()
}

/// The ground of a link's two ends, when the grid has both.
fn ends(grid: &Grid, link: &Link) -> Option<(Node, Node)> {
    Some((grid.nearest(link.low, LINK_REACH)?, grid.nearest(link.high, LINK_REACH)?))
}

/// Where a jump from `node` (at `height`) in the direction (`de`, `dn`) lands, and how many cells off: the first ground
/// at about that height past a void, the void's lips aside, or the first ground a drop below past a ledge's lip; None
/// when ground, a wall or nothing within a jump of `most` metres is there, or the jump goes over a drop and is longer
/// than `over_drop` metres.
fn jump(grid: &Grid, node: Node, height: f32, de: i32, dn: i32, most: f64, over_drop: f64) -> Option<(Node, i32)> {
    let length = if de != 0 && dn != 0 { std::f64::consts::SQRT_2 } else { 1.0 } * CELL;
    let reach = (most / length).floor() as i32;
    // Past the take-off's lip, the void, then the landing's lip: in that order only.
    let (mut lip, mut voids, mut far_lip) = (0, 0, 0);
    let mut falls = false;
    for k in 1..=reach {
        let (east, north) = (node.0 + k * de, node.1 + k * dn);
        // (No jump over deep water: one who comes up short drowns, and the party's weaker jumpers follow the leader's
        // leap from wherever they stand. One companion drowned so.)
        if grid.drowns(east, north, height) && grid.floor_near(east, north, height, STEP).is_none() {
            return None;
        }
        let landing =
            grid.floors(east, north).iter().enumerate().filter(|(_, h)| **h - height <= JUMP_UP && height - **h <= JUMP_DOWN).min_by(|a, b| (a.1 - height).abs().total_cmp(&(b.1 - height).abs()));
        if let Some((floor, h)) = landing {
            // (Across a void; or, with no void between, down off a ledge whose lip the walker cannot stand on: a
            // drop too deep to step down, the lower floor right past the lip. A wall has a foot like a lip's: the
            // engine lets nobody jump through one, and a jump that does not land is not tried again.)
            let drop = voids == 0 && height - *h > STEP;
            let safe = !falls || f64::from(k) * length <= over_drop;
            return ((voids > 0 || drop) && k >= 2 && safe).then_some(((east, north, floor as u8), k));
        }
        // (Ground higher than a leap comes up to is no gap: the leap would go through it. Under the sewers' broken arch, by the Stone
        // Lord's sluice gate, one of five metres was planned straight through its top, and the game refused it each time, 2026-12-16.)
        if grid.floors(east, north).iter().any(|h| *h - height > JUMP_UP && *h - height <= IN_THE_WAY) {
            return None;
        }
        falls |= grid.void(east, north, height - DEADLY_FALL / 2.0, DEADLY_FALL / 2.0);
        // (What lies low across a floor is cleared as a void is.)
        if grid.void(east, north, height, IN_THE_WAY) || grid.hurdled(east, north, height, STEP) {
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

/// Where a jump from `node` (at `height`) over the ledge right beside it in the direction (`de`, `dn`) lands: on the
/// floor a step too high to walk onto, or on the one below a drop too deep to walk down, a cell in from the ledge's
/// edge where the floor goes on (not on its very lip); None when no such floor is there.
fn ledge(grid: &Grid, node: Node, height: f32, de: i32, dn: i32) -> Option<Node> {
    let (east, north) = (node.0 + de, node.1 + dn);
    let over = |h: f32| (h - height > STEP && h - height <= LEDGE_UP) || (height - h > STEP && height - h <= JUMP_DOWN);
    let floor = grid.floors(east, north).iter().copied().filter(|h| over(*h)).min_by(|a, b| (a - height).abs().total_cmp(&(b - height).abs()))?;
    let lip = grid.floor_near(east, north, floor, 0.01)?;
    Some(grid.floor_near(east + de, north + dn, floor, STEP).unwrap_or(lip))
}

/// What a way keeps clear of.
#[derive(Debug, Clone, Copy, Default)]
pub struct Avoid<'a> {
    /// spots no cell near is walked or landed on (doors that stay shut, jumps that failed, walks that led nowhere)
    pub shut: &'a [Kept],
    /// spots no jump starts or lands near ([`NO_JUMP`] about them: where jumps did not land, a wall that is no gap)
    pub no_jump: &'a [Pos],
    /// spots the game has just refused a jump from: none starts within [`SAME_LIP`] of them (a step along the edge one may well be made)
    pub lips: &'a [Pos],
    /// where enemies too strong for the walker's party stand (kept clear of where another way is not much longer)
    pub danger: &'a [Pos],
    /// the longest jump made over a drop, where it is shorter than the walker's own: its weakest follower's (None: any)
    pub drop_leap: Option<f64>,
    /// how many come after the walker over each of its jumps (each makes a jump dearer by [`FOLLOWER_COST`])
    pub company: u8,
    /// lines no step or jump crosses: the leaves of doors that stay shut (walking past one is another matter)
    pub bars: &'a [Line],
}

/// How far above or below the floor stepped from a bar still bars, in metres.
const BAR_HEIGHT: f64 = 2.5;

/// The way from `from` to `to` over `grid`, using `links` where no walk joins the floors and keeping off the spots in
/// `avoid`, for a walker that jumps `leap` metres at most (its strength's reach, less under a heavy pack: none at all for
/// one laden heavily, which then takes no ledge either): the way holds no jump the walker could not make itself. None
/// when the walker stands on no ground the grid knows.
pub fn route_for(grid: &Grid, from: Pos, to: Pos, links: &[Link], avoid: Avoid, leap: f64) -> Option<Route> {
    // (A danger by the target is walked up to.)
    let danger: Vec<Pos> = avoid.danger.iter().copied().filter(|d| distance(*d, to) > DANGER_BERTH).collect();
    let (reached, start, best) = search(grid, from, Some(to), links, Avoid { danger: &danger, ..avoid }, leap, f32::INFINITY)?;
    let mut legs = Vec::new();
    let mut at = best.0;
    while at != start {
        let (before, how) = reached.came[grid.number(at)];
        legs.push(match how {
            JUMPED => Leg::Jump(grid.position(at)),
            UNREACHED | WALKED => Leg::Walk(grid.position(at)),
            link => Leg::Use(links[(link - LINKED) as usize].item.clone(), grid.position(at)),
        });
        at = before;
    }
    legs.reverse();
    Some(Route { legs, short: best.1 })
}

/// The cell a way from `from` starts at: the ground under the walker, else (one on a lift's platform, which the map does not
/// hold: every way from the colony's lift came back empty, and the host stood on it for good) the nearest ground at about
/// its height a few strides off.
pub fn start_near(grid: &Grid, from: Pos) -> Option<Node> {
    grid.nearest(from, START_REACH).or_else(|| {
        let (east, north) = super::grid::place_of(from[0], from[2]);
        let span = (OFF_MAP_REACH / CELL).ceil() as i32;
        let mut best: Option<(f64, Node)> = None;
        for de in -span..=span {
            for dn in -span..=span {
                for (k, &h) in grid.floors(east + de, north + dn).iter().enumerate() {
                    let node = (east + de, north + dn, k as u8);
                    let p = grid.position(node);
                    let d = ((p[0] - from[0]).powi(2) + (p[2] - from[2]).powi(2)).sqrt();
                    if d <= OFF_MAP_REACH && (f64::from(h) - from[1]).abs() <= OFF_MAP_HEIGHT && best.is_none_or(|(b, _)| d < b) {
                        best = Some((d, node));
                    }
                }
            }
        }
        best.map(|(_, node)| node)
    })
}

/// How far the walk is to every cell of a grid that a search reached.
#[derive(Debug)]
pub struct Costs(Vec<u32>);

impl Costs {
    /// How far the walk to `node` of the same `grid` is, if one gets there.
    pub fn get(&self, grid: &Grid, node: Node) -> Option<f32> {
        self.0.get(grid.number(node)).map(|&cost| f32::from_bits(!cost)).filter(|cost| !cost.is_nan())
    }

    /// How many cells were reached.
    pub fn reached(&self) -> usize {
        self.0.iter().filter(|cost| **cost != 0).count()
    }
}

/// How far the walk is from `from` to every cell it reaches (links and jumps with it), for a walker that jumps `leap`
/// metres at most.
pub fn costs(grid: &Grid, from: Pos, links: &[Link], avoid: Avoid, leap: f64) -> Option<Costs> {
    costs_within(grid, from, links, avoid, leap, f64::INFINITY)
}

/// [`costs`], of the cells no more than `most` metres of walk off alone: a search that far takes a moment, where one of a whole level takes most
/// of a second.
pub fn costs_within(grid: &Grid, from: Pos, links: &[Link], avoid: Avoid, leap: f64, most: f64) -> Option<Costs> {
    let (reached, ..) = search(grid, from, None, links, Avoid { danger: &[], ..avoid }, leap, most as f32)?;
    Some(Costs(reached.cost))
}

/// Whether the grid joins `a` and `b` by walking alone: no jump, no ladder, no door elsewhere.
pub fn joined(grid: &Grid, a: Pos, b: Pos) -> bool {
    joined_within(grid, a, b, f64::INFINITY)
}

/// Whether the grid joins `a` and `b` by walking alone, no farther than `within` metres from `a` on the way.
pub fn joined_within(grid: &Grid, a: Pos, b: Pos, within: f64) -> bool {
    let (Some(start), Some(goal)) = (grid.nearest(a, START_REACH), grid.nearest(b, START_REACH)) else { return false };
    let mut seen = vec![false; grid.len()];
    seen[grid.number(start)] = true;
    let mut open = vec![start];
    while let Some(node) = open.pop() {
        if node == goal {
            return true;
        }
        let height = grid.position(node)[1] as f32;
        for (de, dn) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            if let Some(next) = grid.floor_near(node.0 + de, node.1 + dn, height, STEP) {
                if !std::mem::replace(&mut seen[grid.number(next)], true) && crate::bridge::osi::flat_distance(grid.position(next), a) <= within {
                    open.push(next);
                }
            }
        }
    }
    false
}

/// What a search has reached, by the floors' numbers: all of it nothing at first, so that a table over half a million floors
/// costs a short search no more than the pages it touches.
struct Reached {
    /// what each floor cost: the bits of the number turned over, so that a floor not reached (0) reads as no number at all, less
    /// than nothing and more than nothing
    cost: Vec<u32>,
    /// where each was reached from, and how ([`UNREACHED`])
    came: Vec<(Node, u32)>,
}

impl Reached {
    /// Nothing reached yet of a grid of `floors` floors.
    fn new(floors: usize) -> Reached {
        Reached { cost: vec![0; floors], came: vec![((0, 0, 0), UNREACHED); floors] }
    }

    /// What floor `number` cost; not a number where it was not reached (no comparison with that holds).
    #[inline(always)]
    fn cost(&self, number: usize) -> f32 {
        f32::from_bits(!self.cost[number])
    }

    /// Notes that floor `number` was reached from `before` for `cost`.
    #[inline(always)]
    fn set(&mut self, number: usize, cost: f32, before: Node, how: u32) {
        self.cost[number] = !cost.to_bits();
        self.came[number] = (before, how);
    }
}

/// Which floors are to be kept off: those within a spot's berth. (Marked once on the floors themselves: every cell looked at
/// used to be asked for among the spots.)
fn kept_off(grid: &Grid, shut: &[Kept], start: Pos) -> Vec<u8> {
    let mut off = vec![FREE; grid.len()];
    for (s, own) in shut {
        // (A walker that stands within a spot's keep-off already is kept no nearer to it than it stands: it has to get
        // away from there.)
        let berth = own.min(distance(*s, start) - 0.25);
        if berth <= 0.0 {
            continue;
        }
        let shy = if *own < KEEP_OFF { berth + SHY.0 } else { berth };
        let (east, north) = super::grid::place_of(s[0], s[2]);
        let span = (shy / CELL).ceil() as i32;
        for (e, n) in (-span..=span).flat_map(|de| (-span..=span).map(move |dn| (east + de, north + dn))) {
            for k in 0..grid.floors(e, n).len() {
                let node = (e, n, k as u8);
                let d = distance(grid.position(node), *s);
                if d <= shy {
                    let mark = &mut off[grid.number(node)];
                    *mark = (*mark).max(if d <= berth { OFF } else { BESIDE_IT });
                }
            }
        }
    }
    off
}

/// The bars by the blocks of places a step or a jump from which may meet them. (Every cell looked at used to be measured
/// against every shut door of the level.)
fn barred(bars: &[Line]) -> Cells<(i32, i32), Vec<Line>> {
    let mut out: Cells<(i32, i32), Vec<Line>> = Cells::default();
    for bar in bars {
        let (x, z, reach) = ((bar[0][0] + bar[1][0]) / 2.0, (bar[0][2] + bar[1][2]) / 2.0, MAX_JUMP + HALF_DOOR + CELL);
        let (low, high) = (super::grid::place_of(x - reach, z - reach), super::grid::place_of(x + reach, z + reach));
        for e in low.0 >> BAR_BLOCK..=high.0 >> BAR_BLOCK {
            for n in low.1 >> BAR_BLOCK..=high.1 >> BAR_BLOCK {
                out.entry((e, n)).or_default().push(*bar);
            }
        }
    }
    out
}

/// Whether a step or a jump from `here` to `there` goes through one of `bars` (those near enough for one to meet).
fn through(bars: &[Line], here: Pos, there: Pos) -> bool {
    bars.iter().any(|bar| {
        (bar[0][1] - here[1]).abs() <= BAR_HEIGHT
            && crate::bridge::osi::flat_distance(here, [(bar[0][0] + bar[1][0]) / 2.0, here[1], (bar[0][2] + bar[1][2]) / 2.0]) <= MAX_JUMP + HALF_DOOR
            && crossing(here, there, *bar).is_some()
    })
}

/// The neighbours of a place, those straight across first.
const AROUND: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];
/// For each of the corners among [`AROUND`], which two of it lie beside the corner.
const BESIDE: [(usize, usize); 8] = [(0, 0), (1, 1), (2, 2), (3, 3), (0, 2), (0, 3), (1, 2), (1, 3)];

/// The search of the walks from `from`: towards `to` (and no farther than it takes to get there), or, with none,
/// all of them, as far as `most` metres off. What was reached, where it started, and the cell nearest `to` with how near it is.
fn search(grid: &Grid, from: Pos, to: Option<Pos>, links: &[Link], avoid: Avoid, leap: f64, most: f32) -> Option<(Reached, Node, (Node, f64))> {
    let leap = leap.min(MAX_JUMP);
    let over_drop = avoid.drop_leap.map_or(leap, |most| most.min(leap));
    let company = FOLLOWER_COST * f32::from(avoid.company);
    // (A danger the walker already stands within the berth of is kept no nearer to than the walker stands now: it
    // has to get away, and may not go deeper in.)
    let danger: Vec<(Pos, f64)> = avoid.danger.iter().map(|d| (*d, DANGER_BERTH.min(distance(*d, from) - 1.0))).collect();
    let wary = |p: Pos| if danger.iter().any(|(d, berth)| distance(p, *d) <= *berth) { DANGER_COST } else { 0.0 };
    let toward = |p: Pos| to.map_or(0.0, |to| distance(p, to));
    let start = off_a_sliver(grid, start_near(grid, from)?, avoid.no_jump);
    let off = kept_off(grid, avoid.shut, grid.position(start));
    let bars = barred(avoid.bars);
    // (No jump starts or lands about the spots where jumps did not: they are a wall, a rail or a door the map does not
    // know, taken for a gap, and the next spot along it is no better than the last.)
    let missed = |p: Pos, near: f64| avoid.no_jump.iter().any(|z| distance(p, *z) <= near);
    let no_jump = |p: Pos| missed(p, NO_JUMP);
    let no_start = |p: Pos| no_jump(p) || avoid.lips.iter().any(|z| distance(p, *z) <= SAME_LIP);
    // (Ground on another floor than the target's is no place to stop at: the whole way is looked for the better.)
    let goal = to.and_then(|to| grid.nearest(to, GOAL_REACH).filter(|g| (grid.position(*g)[1] - to[1]).abs() <= FLOOR_SPAN));
    let joins: Vec<(Node, Node, usize)> = links.iter().enumerate().filter_map(|(i, l)| ends(grid, l).map(|(a, b)| (a, b, i))).collect();
    // (The floors a link has an end on: the links are gone through there alone.)
    let mut linked = vec![false; if joins.is_empty() { 0 } else { grid.len() }];
    for (a, b, _) in &joins {
        linked[grid.number(*a)] = true;
        linked[grid.number(*b)] = true;
    }
    let mut reached = Reached::new(grid.len());
    reached.set(grid.number(start), 0.0, start, WALKED);
    let mut open = BinaryHeap::from([Open { estimate: toward(grid.position(start)) as f32, node: start }]);
    let near = |p: Pos| to.map_or(0.0, |to| nearness(p, to));
    let mut best = (start, toward(grid.position(start)));
    let mut best_near = near(grid.position(start));
    let mut looked = 0;
    // What is come to from a cell: the floor, what it costs to, and how it is come to.
    let mut next: Vec<(Floor, f32, u32)> = Vec::with_capacity(32);
    while let Some(Open { node, estimate }) = open.pop() {
        let this = grid.floor(node);
        let (here, height) = (this.position(), this.height);
        let (cost, left) = (reached.cost(this.number), toward(here));
        if estimate > cost + left as f32 + 0.01 {
            continue; // reached more cheaply since it was queued
        }
        let nearer = near(here);
        if nearer < best_near || Some(node) == goal {
            best_near = nearer;
            best = (node, left);
        }
        looked += 1;
        if Some(node) == goal || looked > MAX_CELLS {
            break;
        }
        next.clear();
        let beside = AROUND.map(|(de, dn)| grid.floor_by(node.0 + de, node.1 + dn, height, STEP));
        for (k, n) in beside.iter().enumerate() {
            let Some(n) = n.filter(|n| off[n.number] != OFF) else { continue };
            let corner = k >= 4;
            if corner && (beside[BESIDE[k].0].is_none() || beside[BESIDE[k].1].is_none()) {
                continue; // no cutting a wall's corner
            }
            let rise = (n.height - height).abs();
            let length = if corner { std::f32::consts::SQRT_2 } else { 1.0 } * CELL as f32;
            // (Reached as cheaply already as this step could be at best: its walls and edges are not looked up, which
            // only add to it.)
            if reached.cost(n.number) <= cost + length + 0.3 * rise {
                continue;
            }
            let walls = AROUND[..4].iter().any(|(e, d)| grid.floor_by(n.node.0 + e, n.node.1 + d, height, STEP).is_none());
            let edge = if grid.edgy(n.node.0, n.node.1) { EDGE_COST } else { 0.0 };
            let shy = if off[n.number] == BESIDE_IT { SHY.1 } else { 0.0 };
            next.push((n, length + 0.3 * rise + if walls { WALL_COST } else { 0.0 } + edge + shy + wary(n.position()), WALKED));
        }
        if beside.iter().any(Option::is_none) {
            // Where the ground ends: a jump across the void, if ground lies within one.
            for (k, (de, dn)) in AROUND.into_iter().enumerate().filter(|(k, _)| beside[*k].is_none()) {
                let Some((n, cells)) = jump(grid, node, height, de, dn, leap, over_drop) else { continue };
                let n = grid.floor(n);
                // (No jump through a space the story kills in.)
                if off[n.number] == OFF || no_start(here) || no_jump(n.position()) || grid.deadly(here, n.position()) {
                    continue;
                }
                let length = if k >= 4 { std::f32::consts::SQRT_2 } else { 1.0 } * CELL as f32 * cells as f32;
                // (A drop off a ledge costs what a ledge costs: a walk round is taken where there is one.)
                let drop = height - n.height > STEP;
                next.push((n, length + company + if drop { LEDGE_COST } else { JUMP_COST }, JUMPED));
            }
            // Where a ledge parts two floors: a jump up onto it, or down off it.
            for (_, (de, dn)) in AROUND[..4].iter().enumerate().filter(|(k, _)| leap >= LEDGE_JUMP && beside[*k].is_none()) {
                let Some(n) = ledge(grid, node, height, *de, *dn).map(|n| grid.floor(n)) else { continue };
                if off[n.number] == OFF || no_start(here) || no_jump(n.position()) || grid.deadly(here, n.position()) {
                    continue;
                }
                next.push((n, (n.height - height).abs() + company + LEDGE_COST, JUMPED));
            }
        }
        if !linked.is_empty() && linked[this.number] {
            // (A leap known by hand has one edge to start from: refused once, it is made from there again.)
            along(grid, links, &joins, &this, avoid.company, |far, near| near.is_none_or(|near| off[far.number] != OFF && !missed(here, near) && !missed(far.position(), near)), &mut next);
        }
        if next.is_empty() {
            continue;
        }
        let about = if bars.is_empty() { &[][..] } else { bars.get(&(node.0 >> BAR_BLOCK, node.1 >> BAR_BLOCK)).map_or(&[][..], Vec::as_slice) };
        for &(n, step, how) in &next {
            let c = cost + step;
            if reached.cost(n.number) <= c || c > most {
                continue;
            }
            // (Nothing is stepped or jumped through a door that stays shut; a ladder or a door used is no such step.)
            if how < LINKED && !about.is_empty() && through(about, here, n.position()) {
                continue;
            }
            reached.set(n.number, c, node, how);
            open.push(Open { estimate: c + toward(n.position()) as f32, node: n.node });
        }
    }
    Some((reached, start, best))
}

/// Adds to `next` what the links lead to from the floor `this`, an end of one or more of them; `may` tells whether the far end
/// may be landed on (asked of a jump, with how near its ends one that did not land shuts it, and, which it always may, of a climb), `company` how many come after the walker.
fn along(grid: &Grid, links: &[Link], joins: &[(Node, Node, usize)], this: &Floor, company: u8, may: impl Fn(&Floor, Option<f64>) -> bool, next: &mut Vec<(Floor, f32, u32)>) {
    for &(a, b, i) in joins.iter().filter(|(a, b, _)| *a == this.node || *b == this.node) {
        let link = &links[i];
        for (near, far) in [(a, b), (b, a)] {
            if near != this.node {
                continue;
            }
            let far = grid.floor(far);
            if link.item == LEAP || link.item == FALL {
                // (A fall is taken one way, from its high end.)
                if may(&far, Some(if link.item == LEAP { LEAP_MISSED } else { NO_JUMP })) && (link.item == LEAP || near == b) {
                    // (A leap known by hand is sure: taken before a ledge's jump the game may refuse.)
                    let dear = if link.item == LEAP { JUMP_COST } else { LEDGE_COST };
                    next.push((far, distance(this.position(), far.position()) as f32 + dear + FOLLOWER_COST * f32::from(company), JUMPED));
                }
                if link.item == FALL && a == b {
                    break;
                }
            } else if !(link.one_way && near != a) && may(&far, None) {
                // (A door that leads elsewhere is used from its own side only, and costs its using wherever it leads.)
                let rise = (far.height - this.height).abs();
                let queue = if !link.item.is_empty() && rise >= A_CLIMB { CLIMBER_COST * f32::from(company) } else { 0.0 };
                let cost = if link.one_way { PASSAGE_COST } else { rise + CLIMB_COST + queue };
                next.push((far, cost, LINKED + i as u32));
            }
        }
    }
}

#[cfg(test)]
/// The way from `from` to `to` over `grid`, using `links` where no walk joins the floors and keeping off the spots
/// in `shut` (doors that stay shut, jumps that failed); None when the walker stands on no ground the grid knows.
pub fn route(grid: &Grid, from: Pos, to: Pos, links: &[Link], shut: &[Pos]) -> Option<Route> {
    route_wary(grid, from, to, links, shut, &[])
}

#[cfg(test)]
/// [`route`], keeping clear of the spots in `danger` where another way is not much longer.
pub fn route_wary(grid: &Grid, from: Pos, to: Pos, links: &[Link], shut: &[Pos], danger: &[Pos]) -> Option<Route> {
    let shut: Vec<Kept> = shut.iter().map(|spot| (*spot, KEEP_OFF)).collect();
    route_for(grid, from, to, links, Avoid { shut: &shut, danger, ..Avoid::default() }, MAX_JUMP)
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
    fn a_way_starts_from_the_ground_beside_a_lift_the_map_does_not_hold() {
        // A hall at 11 m; the lift's platform stands 6 m off its edge, where the map has no ground.
        let grid = Grid::of(room(0, 0, 10, 10, 11.0));
        let lift = [(10.0 + 6.0 / CELL).mul_add(CELL, 0.0), 11.4, 2.5];
        assert!(grid.nearest(lift, START_REACH).is_none());
        assert!(start_near(&grid, lift).is_some(), "the hall's edge, a few strides off");
        assert!(route(&grid, lift, spot(2, 2, 11.0), &[], &[]).is_some_and(|r| r.short < 0.1));
        assert!(start_near(&grid, [lift[0], 30.0, lift[2]]).is_none(), "nor ground far below one up in the air");
    }

    #[test]
    fn a_gap_is_jumped_and_a_stream_of_deep_water_is_not() {
        // Two banks at 5 m with a gap of 2 m between them.
        let mut cells = room(0, 0, 10, 6, 5.0);
        cells.extend(room(14, 0, 10, 6, 5.0));
        let mut grid = Grid::of(cells);
        let (near, far) = (spot(2, 3, 5.0), spot(20, 3, 5.0));
        assert!(route(&grid, near, far, &[], &[]).unwrap().short < 0.1, "a dry gap is jumped");
        for east in 10..14 {
            for north in 0..6 {
                grid.flood(east, north, 1.0);
            }
        }
        assert!(route(&grid, near, far, &[], &[]).unwrap().short > 4.0, "over deep water nobody jumps");
    }

    #[test]
    fn what_a_gap_parts_is_not_joined_by_walking() {
        // Two banks at 5 m with a gap between them, and a third reached from the first by walking.
        let mut cells = room(0, 0, 10, 6, 5.0);
        cells.extend(room(14, 0, 10, 6, 5.0));
        cells.extend(room(0, 6, 4, 8, 5.2));
        let grid = Grid::of(cells);
        assert!(joined(&grid, spot(2, 3, 5.0), spot(2, 12, 5.2)), "walked");
        assert!(!joined(&grid, spot(2, 3, 5.0), spot(20, 3, 5.0)), "only jumped");
    }

    #[test]
    fn a_jump_over_a_drop_is_no_longer_than_the_weakest_follower_s() {
        // Two banks at 5 m with 3 m of nothing between them.
        let mut cells = room(0, 0, 10, 6, 5.0);
        cells.extend(room(16, 0, 10, 6, 5.0));
        let grid = Grid::of(cells);
        let (near, far) = (spot(2, 3, 5.0), spot(22, 3, 5.0));
        assert!(route_for(&grid, near, far, &[], Avoid::default(), MAX_JUMP).unwrap().short < 0.1, "alone it jumps it");
        let led = Avoid { drop_leap: Some(2.5), ..Avoid::default() };
        assert!(route_for(&grid, near, far, &[], led, MAX_JUMP).unwrap().short > 4.0, "not with one who would fall short");
    }

    #[test]
    fn a_party_walks_round_a_gap_that_one_alone_jumps() {
        // Two banks at 5 m with a gap of 2 m between them, and a walk round it some twenty metres longer.
        let mut cells = room(0, 0, 10, 6, 5.0);
        cells.extend(room(14, 0, 10, 6, 5.0));
        cells.extend(room(0, 6, 4, 20, 5.0));
        cells.extend(room(20, 6, 4, 20, 5.0));
        cells.extend(room(4, 24, 16, 2, 5.0));
        let grid = Grid::of(cells);
        let jumped = |company: u8| {
            route_for(&grid, spot(2, 3, 5.0), spot(22, 3, 5.0), &[], Avoid { company, ..Avoid::default() }, MAX_JUMP).map(|r| (r.short < 0.1, r.legs.iter().any(|l| matches!(l, Leg::Jump(_)))))
        };
        assert_eq!(jumped(0), Some((true, true)), "alone, over the gap");
        assert_eq!(jumped(3), Some((true, false)), "with three who would each jump after it, round by the walk");
    }

    #[test]
    fn a_gap_with_ground_not_far_below_is_jumped_with_followers_all_the_same() {
        // Two banks at 5 m, the same gap between them, with ground 4 m below it.
        let mut cells = room(0, 0, 10, 6, 5.0);
        cells.extend(room(16, 0, 10, 6, 5.0));
        cells.extend(room(10, 0, 6, 6, 1.0));
        let grid = Grid::of(cells);
        let led = Avoid { drop_leap: Some(2.5), ..Avoid::default() };
        assert!(route_for(&grid, spot(2, 3, 5.0), spot(22, 3, 5.0), &[], led, MAX_JUMP).unwrap().short < 0.1, "a fall there kills nobody");
    }

    #[test]
    fn a_shut_door_bars_the_way_through_it_and_not_the_way_past_it() {
        // One hall, with a door's leaf across its middle that leaves room at the far side.
        let grid = Grid::of(room(0, 0, 20, 12, 0.0));
        let (from, to) = (spot(2, 2, 0.0), spot(18, 2, 0.0));
        let leaf = [[5.0, 0.0, -1.0], [5.0, 0.0, 3.0]];
        let round = route_for(&grid, from, to, &[], Avoid { bars: &[leaf], ..Avoid::default() }, 0.0).unwrap();
        assert!(round.short < 0.1, "round its end");
        let whole = [[5.0, 0.0, -1.0], [5.0, 0.0, 7.0]];
        let stopped = route_for(&grid, from, to, &[], Avoid { bars: &[whole], ..Avoid::default() }, 0.0).unwrap();
        assert!(stopped.short > 3.0, "and not through it: {}", stopped.short);
    }

    #[test]
    fn a_trap_is_gone_by_wide_where_there_is_room_and_narrowly_where_there_is_not() {
        let spot = |way: &Route| way.legs.iter().map(|leg| if let Leg::Walk(p) = leg { (p[2] - 1.5).abs().max((p[0] - 5.0).abs()) } else { 0.0 }).fold(f64::MAX, f64::min);
        let trap = [([5.0, 0.0, 1.5], 0.75)];
        let past = |cells: u32, berth: f64| {
            let grid = Grid::of(room(0, 0, 20, cells as i32, 0.0));
            route_for(&grid, [0.5, 0.0, 1.5], [9.5, 0.0, 1.5], &[], Avoid { shut: &[(trap[0].0, berth)], ..Avoid::default() }, 0.0).unwrap()
        };
        assert!(past(6, KEEP_OFF).short > 2.0, "a corridor of three metres is shut by a berth of a metre and a half");
        let narrow = past(6, trap[0].1);
        assert!(narrow.short < 0.6 && spot(&narrow) >= 0.5, "and one walks by what is trodden on: {narrow:?}");
        assert!(spot(&past(20, trap[0].1)) > 1.2, "in a hall well clear of it");
    }

    #[test]
    fn a_drop_past_a_ledge_s_lip_is_jumped_down_and_not_up() {
        // A terrace at 5 m and a yard 2.8 m below it, the terrace's lip (two cells nobody stands on) between.
        let mut cells = room(0, 0, 10, 6, 5.0);
        cells.extend(room(12, 0, 10, 6, 2.2));
        let mut grid = Grid::of(cells);
        for north in 0..6 {
            grid.block(10, north, 5.0);
            grid.block(11, north, 5.0);
        }
        let (up, down) = (spot(2, 3, 5.0), spot(18, 3, 2.2));
        let way = route(&grid, up, down, &[], &[]).unwrap();
        assert!(way.short < 0.1 && way.legs.iter().filter(|l| matches!(l, Leg::Jump(_))).count() == 1, "one jump down: {way:?}");
        assert!(route(&grid, down, up, &[], &[]).unwrap().short > 4.0, "and no way back up it");
    }

    #[test]
    fn no_jump_is_planned_about_a_spot_where_one_did_not_land() {
        // A terrace at 5 m and a yard 2.8 m below it, the terrace's lip between: a jump down, but not near a spot where
        // a jump did not land (the lip is a rail the map does not know).
        let mut cells = room(0, 0, 10, 6, 5.0);
        cells.extend(room(12, 0, 10, 6, 2.2));
        let mut grid = Grid::of(cells);
        for north in 0..6 {
            grid.block(10, north, 5.0);
            grid.block(11, north, 5.0);
        }
        let (up, down) = (spot(2, 3, 5.0), spot(18, 3, 2.2));
        let free = route_for(&grid, up, down, &[], Avoid::default(), MAX_JUMP).unwrap();
        assert!(free.short < 0.1);
        let missed = [spot(12, 3, 2.2)];
        let blocked = route_for(&grid, up, down, &[], Avoid { no_jump: &missed, ..Avoid::default() }, MAX_JUMP).unwrap();
        assert!(blocked.short > 4.0 && blocked.legs.iter().all(|l| !matches!(l, Leg::Jump(_))), "no jump down there: {blocked:?}");
        let far = [spot(2, 3, 5.0).map(|c| c + 100.0)];
        assert!(route_for(&grid, up, down, &[], Avoid { no_jump: &far, ..Avoid::default() }, MAX_JUMP).unwrap().short < 0.1, "one far off closes nothing");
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
    fn where_no_walk_gets_there_the_target_s_own_floor_serves_before_the_one_below() {
        // A yard at 2 m and a deck 4 m above its near end, joined by a ladder; the target is past the deck's end.
        let mut cells = room(0, 0, 30, 4, 2.0);
        cells.extend(room(0, 0, 10, 4, 6.0));
        let grid = Grid::of(cells);
        let ladder = Link { item: "TOOL_Ladder_x".into(), low: spot(1, 1, 2.0), high: spot(1, 1, 6.0), one_way: false };
        let way = route(&grid, spot(25, 1, 2.0), spot(18, 1, 6.0), std::slice::from_ref(&ladder), &[]).unwrap();
        let end = way.legs.last().map(|leg| match leg {
            Leg::Walk(p) | Leg::Jump(p) | Leg::Use(_, p) => *p,
        });
        assert!(end.is_some_and(|p| (p[1] - 6.0).abs() < 0.1), "up on the deck, not underneath: {way:?}");
        assert!((way.short - 4.5).abs() < 0.6, "and says how far off that is: {}", way.short);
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
        let ladder = Link { item: "TOOL_Ladder_x".into(), low: spot(18, 1, 2.0), high: spot(18, 1, 12.0), one_way: false };
        let way = route(&grid, from, to, std::slice::from_ref(&ladder), &[]).unwrap();
        assert!(way.short < 0.1);
        let climbs: Vec<&Leg> = way.legs.iter().filter(|l| matches!(l, Leg::Use(..))).collect();
        assert_eq!(climbs, [&Leg::Use("TOOL_Ladder_x".into(), spot(18, 1, 12.0))]);
        // And down again by the same ladder.
        let down = route(&grid, to, from, &[ladder], &[]).unwrap();
        assert!(down.short < 0.1 && down.legs.contains(&Leg::Use("TOOL_Ladder_x".into(), spot(18, 1, 2.0))));
    }

    #[test]
    fn a_door_that_leads_elsewhere_is_used_from_its_side_only() {
        // Two rooms far apart; a door in the first sets its user down in the second.
        let mut cells = room(0, 0, 20, 4, 2.0);
        cells.extend(room(200, 0, 20, 4, 2.0));
        let grid = Grid::of(cells);
        let door = Link { item: "S_Door".into(), low: spot(18, 1, 2.0), high: spot(201, 1, 2.0), one_way: true };
        let in_ = route(&grid, spot(1, 1, 2.0), spot(215, 1, 2.0), std::slice::from_ref(&door), &[]).unwrap();
        assert!(in_.short < 0.1 && in_.legs.contains(&Leg::Use("S_Door".into(), spot(201, 1, 2.0))), "{in_:?}");
        let out = route(&grid, spot(215, 1, 2.0), spot(1, 1, 2.0), &[door], &[]).unwrap();
        assert!(out.short > 50.0 && out.legs.iter().all(|l| !matches!(l, Leg::Use(..))), "no way back by it: {out:?}");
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
        // One who cannot jump that far (a weak arm, a heavy pack) has no way across; one laden heavily jumps nothing.
        assert!(route_for(&grid, from, to, &[], Avoid::default(), 4.5).unwrap().short > 7.0, "5 m from ground to ground is no jump of 4.5 m");
        assert!(route_for(&grid, from, to, &[], Avoid::default(), 5.0).unwrap().short < 0.1);
        assert!(route_for(&grid, from, to, &[], Avoid::default(), 0.0).unwrap().legs.iter().all(|l| matches!(l, Leg::Walk(_))));
        // A gap wider than a jump (6 m) is none either, nor is ground far below a landing.
        let mut wide = room(0, 0, 4, 20, 30.0);
        wide.extend(room(0, 32, 4, 20, 30.0));
        assert!(route(&Grid::of(wide), from, spot(1, 45, 30.0), &[], &[]).unwrap().short > 7.0);
        let mut deep = room(0, 0, 4, 20, 30.0);
        deep.extend(room(0, 27, 4, 20, 20.0));
        assert!(route(&Grid::of(deep), from, spot(1, 45, 20.0), &[], &[]).unwrap().short > 7.0);
    }

    #[test]
    fn a_ledge_is_jumped_up_and_down_where_no_walk_leads_round() {
        // A yard at 10 m and a terrace at 11.7 m right beside it (a ledge too high to step up).
        let mut cells = room(0, 0, 20, 8, 10.0);
        cells.extend(room(20, 0, 20, 8, 11.7));
        let grid = Grid::of(cells.clone());
        let (below, above) = (spot(2, 4, 10.0), spot(38, 4, 11.7));
        let up = route(&grid, below, above, &[], &[]).unwrap();
        assert!(up.short < 0.1, "up the ledge");
        let jumps: Vec<&Leg> = up.legs.iter().filter(|l| matches!(l, Leg::Jump(_))).collect();
        assert_eq!(jumps.len(), 1);
        assert!(matches!(jumps[0], Leg::Jump(p) if (p[1] - 11.7).abs() < 0.01 && (p[0] - spot(21, 4, 11.7)[0]).abs() < 0.01), "it lands a cell in from the edge");
        let down = route(&grid, above, below, &[], &[]).unwrap();
        assert!(down.short < 0.1 && down.legs.iter().filter(|l| matches!(l, Leg::Jump(_))).count() == 1, "and down it");
        assert!(route_for(&grid, below, above, &[], Avoid::default(), 0.0).unwrap().short > 5.0, "no ledge for one too laden to jump");
        // A ramp not far round is walked instead.
        let mut ramped = cells;
        for i in 0..8 {
            ramped.extend(room(19, 8 + i, 2, 1, 10.0 + 0.24 * (i + 1) as f32));
        }
        ramped.extend(room(0, 8, 19, 8, 10.0));
        ramped.extend(room(21, 8, 19, 8, 11.7));
        let round = route(&Grid::of(ramped), spot(2, 4, 10.0), spot(38, 12, 11.7), &[], &[]).unwrap();
        assert!(round.short < 0.1);
        // A wall 4 m high is no ledge.
        let mut high = room(0, 0, 20, 8, 10.0);
        high.extend(room(20, 0, 20, 8, 14.0));
        assert!(route(&Grid::of(high), below, spot(38, 4, 14.0), &[], &[]).unwrap().short > 5.0);
    }

    #[test]
    fn what_lies_low_across_a_floor_is_jumped() {
        // A terrace 8 cells wide running east, a band of rubble 4 cells (2 m) thick right across it.
        let mut cells = room(0, 0, 20, 8, 15.0);
        cells.extend(room(24, 0, 20, 8, 15.0));
        let mut walled = Grid::of(cells.clone());
        let mut grid = Grid::of(cells);
        for east in 20..24 {
            for north in 0..8 {
                grid.hurdle(east, north, 15.0);
                walled.block(east, north, 15.0);
            }
        }
        let (from, to) = (spot(2, 4, 15.0), spot(40, 4, 15.0));
        let way = route(&grid, from, to, &[], &[]).unwrap();
        assert!(way.short < 0.1, "over the rubble");
        assert_eq!(way.legs.iter().filter(|l| matches!(l, Leg::Jump(_))).count(), 1);
        assert!(route(&walled, from, to, &[], &[]).unwrap().short > 7.0, "a wall of the same width stops the way");
    }

    #[test]
    fn a_danger_is_given_a_berth_where_another_way_is_not_much_longer() {
        // A field 200 cells (100 m) square; the straight way from south to north passes a danger at its middle.
        let grid = Grid::of(room(0, 0, 200, 200, 0.0));
        let (from, to, danger) = (spot(100, 2, 0.0), spot(100, 197, 0.0), spot(100, 100, 0.0));
        let nearest = |way: &Route| way.legs.iter().map(|l| if let Leg::Walk(p) = l { distance(*p, danger) } else { f64::MAX }).fold(f64::MAX, f64::min);
        let straight = route(&grid, from, to, &[], &[]).unwrap();
        assert!(straight.short < 0.1 && nearest(&straight) < 2.0);
        let round = route_wary(&grid, from, to, &[], &[], &[danger]).unwrap();
        assert!(round.short < 0.1 && nearest(&round) > DANGER_BERTH - 1.0, "round it: {}", nearest(&round));
        // A corridor 10 cells wide leaves no way round: the danger is passed.
        let corridor = Grid::of(room(95, 0, 10, 200, 0.0));
        let past = route_wary(&corridor, from, to, &[], &[], &[danger]).unwrap();
        assert!(past.short < 0.1 && nearest(&past) < 3.0);
        // A danger by the target is walked up to.
        let hunted = route_wary(&grid, from, to, &[], &[], &[spot(100, 190, 0.0)]).unwrap();
        assert!(hunted.short < 0.1);
        // A walker within a shut spot's keep-off gets away from it, and round it.
        let beside = spot(108, 100, 0.0);
        let round = route(&grid, beside, to, &[], &[spot(110, 100, 0.0)]).unwrap();
        assert!(round.short < 0.1 && !round.legs.is_empty(), "away from the spot and on: {round:?}");
        // A walker already within a danger's berth goes no nearer it on its way.
        let inside = spot(100, 60, 0.0);
        let away = route_wary(&grid, inside, to, &[], &[], &[danger]).unwrap();
        let start = distance(inside, danger);
        assert!(away.short < 0.1 && nearest(&away) > start - 2.0, "no deeper in: {} against {start}", nearest(&away));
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
