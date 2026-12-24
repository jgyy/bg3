//! Walking where the map has no ground: a flood of the engine's own ground.
//!
//! The level's map is baked from the game's files and misses ground the engine walks (the Gauntlet of Shar's orthon's lair:
//! a closed pocket to the map, walkable out to the west for the engine). Where the map's way ends far short of the target,
//! the ground is flooded best-first from the walker's spot towards the target on a lattice of 2 m, each cell asked of the
//! engine's `FindValidPosition`, and the way to the cell nearest the target is walked a few cells at a time, each hop only
//! along a line the engine says can be walked (the engine puts a walker it cannot walk to somewhere at once, which no player
//! can).

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::felt::engine_line;
use super::{walk_to, Walk};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::Player;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.flood");

/// How far short of its target the map's way may end for the engine's own ground to be looked over for a way on.
const WORTH: f64 = 40.0;
/// How near the walker a target lies, in a straight line, for the engine's own ground to be looked over for a way to it however far
/// short the map's way ends, in metres. (The map of the Morphic Pool lacks the stairs and planks of the path up from the boat: its way
/// ended 59 m short of where the Netherbrain is confronted, and every objective of the end was left one after another, 2026-12-17.)
const NEAR: f64 = 150.0;
/// Where the map is known to lack a path the engine's ground has, looked over by a deadly space too (the level, the middle, how wide, in metres):
/// the shore of the Morphic Pool up to where the Netherbrain is confronted. (Kept from it by the rule for the brinks of pits, the party stood on the ledge
/// above the ramp for a minute and a half, jumping in vain, and a save was loaded; told to walk there, the engine went straight down, 2026-12-23.)
const LACKING: (&str, Pos, f64) = ("END_Main", [-936.45, -10.95, 3834.07], NEAR);
/// How near the middle of [`LACKING`] the engine's ground is walked before the map is asked, in metres: down the ramp itself, from the ledge above it. (From the boat's landing on the flood
/// led to the nearest it came, a pocket by the water a hundred metres short that nothing leads out of, while the map knew the way, 2026-12-24.)
const RAMP: f64 = 45.0;
/// Metres between the cells of the flood.
const LATTICE: f64 = 2.0;
/// The most a step of the flood may climb or drop, in metres (stairs, a ramp).
const STEP: f64 = 1.1;
/// The most asks of the engine one flood spends.
const MOST_ASKS: usize = 9000;
/// The longest one flood runs.
const MOST_TIME: Duration = Duration::from_secs(25);
/// How many cells a round of the flood looks at (their neighbours are asked of the engine in one request: one of 768
/// spots takes no longer than one of 96, a tick of the story's, and by 96 a flood stood the party for ten seconds).
const ROUND: usize = 192;
/// How much nearer the target than its start the flood's best cell must be to be walked to, in metres.
const GAIN: f64 = 8.0;
/// How long a flood's way is held for its target (one that found none the same).
const HELD: Duration = Duration::from_secs(300);
/// How many cells ahead of the walker one order may reach (the farthest of them along a line found walkable).
const AHEAD: usize = 3;
/// How near a cell of the way the walker must stand for the way to be the one it is on, in metres.
const ON_THE_WAY: f64 = 6.0;
/// How many orders may leave the walker within [`STALLED_WITHIN`] metres of where it stood before the way is dropped (cells the
/// engine names valid are not always cells it walks to: the floor of a hall it only places things on).
const STALL_ORDERS: u32 = 12;
/// How far the walker must have got in [`STALL_ORDERS`] orders, in metres.
const STALLED_WITHIN: f64 = 6.0;

/// How long the walker is given to go the hop ordered last before the same one is ordered again. (A cell is two metres off, which counts as come to: it was ordered anew at every look,
/// thirteen times in a second, each order taking back the one before, and the party stood on the ledge above the Morphic Pool's ramp for two minutes, 2026-12-24.)
const HOP_TAKES: Duration = Duration::from_millis(1800);
/// How far from where a flood found nothing, or was walked in vain, the ground is flooded anew, in metres (what barred the boat's landing says nothing of the ramp a hundred metres on).
const ELSEWHERE: f64 = 15.0;

/// A way found by flooding, held for its target.
#[derive(Debug, Clone)]
pub(crate) struct Flood {
    /// where it leads (the target's spot)
    target: Pos,
    /// its cells in order, the walker's own first (none: the flood found nothing nearer)
    path: Vec<Pos>,
    /// when it was found
    at: Instant,
    /// how many orders were given since the walker last was found six metres from where it stood, and where that was
    orders: (u32, Pos),
    /// the hop ordered last, and when
    hop: Option<(Pos, Instant)>,
}

impl Flood {
    /// Whether it still tells the way to `to` for a walker at `from`: one that found none only about where that was found out.
    fn holds(&self, from: Pos, to: Pos) -> bool {
        let here = if self.path.is_empty() { flat_distance(self.orders.1, from) < ELSEWHERE } else { self.path.iter().any(|c| flat_distance(*c, from) < ON_THE_WAY) };
        flat_distance(self.target, to) < 3.0 && self.at.elapsed() < HELD && here
    }

    /// Whether the hop to `at` was ordered a moment ago, and is let go on.
    fn going(&self, at: Pos) -> bool {
        self.hop.is_some_and(|(to, since)| flat_distance(to, at) < 0.1 && since.elapsed() < HOP_TAKES)
    }
}

/// A cell of the lattice, by its east and north index.
type Cell = (i32, i32);

/// The cell of a spot.
fn cell_of(p: Pos) -> Cell {
    ((p[0] / LATTICE).round() as i32, (p[2] / LATTICE).round() as i32)
}

/// A cell waiting in the flood, by its distance to the target (the nearest first).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Open {
    /// how far from the target it lies (height counted a little)
    nearness: f64,
    /// the cell
    cell: Cell,
}

impl Eq for Open {}

impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        other.nearness.total_cmp(&self.nearness).then(self.cell.cmp(&other.cell))
    }
}

impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// How near `p` lies to `to`, for the flood's order: flat distance and a part of the height between.
fn nearness(p: Pos, to: Pos) -> f64 {
    flat_distance(p, to) + 0.4 * (p[1] - to[1]).abs()
}

/// The way over the engine's ground from `start` to the cell nearest `to`, flooding best-first: `ground` answers, for each
/// spot asked, the engine's valid position there (None: none). At most `most` spots are asked. Empty when the nearest cell
/// reached is not [`GAIN`] nearer the target than the start.
pub(super) fn search(start: Pos, to: Pos, most: usize, mut ground: impl FnMut(&[Pos]) -> Vec<Option<Pos>>) -> Vec<Pos> {
    let mut seen: HashMap<Cell, (Option<Cell>, Pos)> = HashMap::from([(cell_of(start), (None, start))]);
    let mut open = BinaryHeap::from([Open { nearness: nearness(start, to), cell: cell_of(start) }]);
    let mut best = cell_of(start);
    let mut asked = 0;
    let began = Instant::now();
    while !open.is_empty() && asked < most && began.elapsed() < MOST_TIME {
        // (The neighbours of the nearest cells waiting, each asked from the height of the cell it comes from.)
        let mut probes: Vec<(Cell, Pos, Cell)> = Vec::new();
        for _ in 0..ROUND {
            let Some(Open { cell, .. }) = open.pop() else { break };
            let at = seen[&cell].1;
            for (de, dn) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let next = (cell.0 + de, cell.1 + dn);
                if !seen.contains_key(&next) && !probes.iter().any(|(c, ..)| *c == next) {
                    probes.push((next, [at[0] + f64::from(de) * LATTICE, at[1], at[2] + f64::from(dn) * LATTICE], cell));
                }
            }
        }
        let spots: Vec<Pos> = probes.iter().map(|(_, p, _)| *p).collect();
        asked += spots.len();
        let answers = ground(&spots);
        for ((next, asked_at, parent), answer) in probes.iter().zip(answers) {
            let Some(found) = answer.filter(|f| (f[1] - asked_at[1]).abs() <= STEP && flat_distance(*f, *asked_at) <= LATTICE) else { continue };
            if seen.contains_key(next) {
                continue;
            }
            seen.insert(*next, (Some(*parent), found));
            open.push(Open { nearness: nearness(found, to), cell: *next });
            if nearness(found, to) < nearness(seen[&best].1, to) {
                best = *next;
            }
        }
    }
    if nearness(seen[&best].1, to) + GAIN > nearness(start, to) {
        return Vec::new();
    }
    let mut path = Vec::new();
    let mut at = Some(best);
    while let Some(cell) = at {
        let (parent, spot) = seen[&cell];
        path.push(spot);
        at = parent;
    }
    path.reverse();
    path
}

/// The engine's valid positions for `spots`, in one request (None where it names none).
fn ground(player: &Player, who: &str, spots: &[Pos]) -> Result<Vec<Option<Pos>>, BridgeError> {
    if spots.is_empty() {
        return Ok(Vec::new());
    }
    let asks: Vec<Value> = spots.iter().map(|p| json!({ "query": "FindValidPosition", "args": [p[0], p[1], p[2], 0.5, who, 0, null, null, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    Ok((0..spots.len())
        .map(|i| {
            let a = answers.get(i)?;
            let at = |k: usize| a.pointer(&format!("/args/{k}")).and_then(Value::as_f64);
            if a.get("ok").and_then(Value::as_bool) != Some(true) {
                return None;
            }
            // (Never ground the story kills in: the map took it off, the engine still walks it.)
            Some([at(6)?, at(7)?, at(8)?]).filter(|p| !super::super::chart::deadly_at(player, *p))
        })
        .collect())
}

/// Whether the engine's own ground is worth looking over for a way from `from` to `to`, the map's way ending `short` metres short of it
/// (None: no way at all): not where it ends a long way off and the target lies far, in another part of the level, which "nearer"
/// over the ground does not tell of.
pub(in crate::play::story) fn worth(short: Option<f64>, from: Pos, to: Pos) -> bool {
    short.is_none_or(|short| short <= WORTH) || flat_distance(from, to) <= NEAR
}

/// Whether the engine's ground leads nearer `to` than `from` (flooded once, the way held for the target): where the map has no
/// way to a target, the objective is not given up for want of one before this is asked.
pub(in crate::play::story) fn leads(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<bool, BridgeError> {
    if player.state.in_combat() {
        return Ok(false);
    }
    let held = player.travel.flood.as_ref().is_some_and(|f| flat_distance(f.target, to) < 3.0 && f.at.elapsed() < HELD);
    if !held {
        let mut failed = None;
        let path = search(from, to, MOST_ASKS, |spots| match ground(player, who, spots) {
            Ok(found) => found,
            Err(e) => {
                failed = Some(e);
                vec![None; spots.len()]
            }
        });
        if let Some(e) = failed {
            return Err(e);
        }
        log_info!(LOG, "the map has no way to {to:?}: the engine's ground leads {} cells nearer", path.len());
        player.travel.flood = Some(Flood { target: to, path, at: Instant::now(), orders: (0, from), hop: None });
    }
    Ok(player.travel.flood.as_ref().is_some_and(|f| !f.path.is_empty()))
}

/// Whether `at`, on `level`, is ground of [`LACKING`].
fn lacking(level: Option<&str>, at: Pos) -> bool {
    level == Some(LACKING.0) && flat_distance(at, LACKING.1) <= LACKING.2
}

/// Whether the ground the party is on is known to be missing from the map, and looked over though it lies by a deadly space.
pub(super) fn known(player: &Player, from: Pos) -> bool {
    lacking(player.state.level.as_deref(), from)
}

/// Whether a walk on `level` from `from` to `to` is the last stretch to where the map lacks the way ([`RAMP`]).
fn on_the_ramp(level: Option<&str>, from: Pos, to: Pos) -> bool {
    lacking(level, from) && flat_distance(from, LACKING.1) <= RAMP && flat_distance(to, LACKING.1) <= LATTICE
}

/// Walks `who` on over the engine's ground to where the map is known to lack the way, before the map is asked: the jumps it makes of the ramp's steps are
/// shorter than any the game allows (two metres), and lead nowhere. Whether an order was given.
pub(super) fn under_way(player: &mut Player, who: &str, from: Pos, to: Pos, name: &str) -> Result<bool, BridgeError> {
    if !on_the_ramp(player.state.level.as_deref(), from, to) {
        return Ok(false);
    }
    step(player, who, from, to, name)
}

/// Walks `who` a hop along a way found by flooding the engine's ground towards `to`, where the map has none; whether an order was
/// given. The way is found once and held for its target.
pub(super) fn step(player: &mut Player, who: &str, from: Pos, to: Pos, name: &str) -> Result<bool, BridgeError> {
    if player.state.in_combat() {
        return Ok(false);
    }
    if !player.travel.flood.as_ref().is_some_and(|f| f.holds(from, to)) {
        let mut failed = None;
        let path = search(from, to, MOST_ASKS, |spots| match ground(player, who, spots) {
            Ok(found) => found,
            Err(e) => {
                failed = Some(e);
                vec![None; spots.len()]
            }
        });
        if let Some(e) = failed {
            return Err(e);
        }
        match path.len() {
            0 => log_info!(LOG, "{name}: the engine's ground leads no nearer {to:?} than the map's way"),
            n => log_info!(LOG, "{name}: the map has no way on: the engine's ground leads {n} cells on towards {to:?}"),
        }
        player.travel.flood = Some(Flood { target: to, path, at: Instant::now(), orders: (0, from), hop: None });
    }
    let Some(flood) = player.travel.flood.clone() else { return Ok(false) };
    // The walker's place on the way: its cell nearest it; the hop ahead is the farthest of the next few along a line the engine
    // says can be walked.
    let Some(i) = flood.path.iter().enumerate().min_by(|a, b| flat_distance(*a.1, from).total_cmp(&flat_distance(*b.1, from))).map(|(i, _)| i) else { return Ok(false) };
    let last = flood.path.len().saturating_sub(1);
    if i >= last {
        return Ok(false);
    }
    // (Cells two or more ahead only along a line the engine says can be walked; else the next cell, which the flood itself
    // found valid, a step of 2 m.)
    let mut ahead = None;
    for j in (i + 2..=(i + AHEAD).min(last)).rev() {
        if engine_line(player, who, from, flood.path[j])? {
            ahead = Some(flood.path[j]);
            break;
        }
    }
    let at = ahead.unwrap_or(flood.path[i + 1]);
    if flood.going(at) {
        return Ok(true);
    }
    // (A walker the orders do not move: the way is no way, and not asked for again for a while.)
    if let Some(f) = player.travel.flood.as_mut() {
        if flat_distance(f.orders.1, from) >= STALLED_WITHIN {
            f.orders = (0, from);
        }
        f.orders.0 += 1;
        if f.orders.0 > STALL_ORDERS {
            log_info!(LOG, "{name}: {} orders left the walker where it stood: the engine's ground is no way", f.orders.0);
            f.path.clear();
            f.at = Instant::now();
            return Ok(false);
        }
    }
    player.travel.say(format!("{name}: walking on the engine's ground towards {to:?}"));
    if !walk_to(player, who, at, "bg3bot_walk")? {
        return Ok(false);
    }
    if let Some(f) = player.travel.flood.as_mut() {
        f.hop = Some((at, Instant::now()));
    }
    player.travel.walk = Some(Walk { to: at, last: from, moved: Instant::now(), looked: Instant::now(), leap: false, ordered: Instant::now() });
    player.travel.visited.push(at);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A floor of 60 by 60 metres with a wall across it (east 10 to 12, north from -10 to 20): the way round lies north of 20 or south of -10.
    fn floor(p: Pos) -> Option<Pos> {
        let wall = (10.0..=12.0).contains(&p[0]) && (-10.0..=20.0).contains(&p[2]);
        ((-30.0..=30.0).contains(&p[0]) && (-30.0..=30.0).contains(&p[2]) && !wall).then_some([(p[0] / 0.5).round() * 0.5, 0.0, (p[2] / 0.5).round() * 0.5])
    }

    #[test]
    fn the_flood_finds_the_way_round_a_wall() {
        let path = search([0.0, 0.0, 0.0], [20.0, 0.0, 0.0], 4000, |spots| spots.iter().map(|p| floor(*p)).collect());
        assert!(path.len() > 10, "a way round: {} cells", path.len());
        let end = path.last().copied().unwrap_or_default();
        assert!(flat_distance(end, [20.0, 0.0, 0.0]) <= LATTICE, "it ends by the target");
        assert!(path.windows(2).all(|w| flat_distance(w[0], w[1]) <= LATTICE * 1.01), "each step is a cell's");
        assert!(path.iter().all(|p| floor(*p).is_some()), "all on the floor");
    }

    #[test]
    fn a_hop_is_let_go_on_and_a_way_barred_far_off_is_no_word_on_this_one() {
        let (landing, ledge, confront) = ([-890.0, -22.3, 3712.0], [-912.0, -7.7, 3830.0], [-936.45, -10.95, 3834.07]);
        let mut flood = Flood { target: confront, path: Vec::new(), at: Instant::now(), orders: (0, landing), hop: Some(([-914.0, -8.0, 3830.0], Instant::now())) };
        assert!(flood.holds([-892.0, -22.0, 3713.0], confront), "walked in vain here: not flooded again at once");
        assert!(!flood.holds(ledge, confront), "a hundred metres on it is");
        assert!(flood.going([-914.0, -8.0, 3830.0]), "ordered a moment ago");
        assert!(on_the_ramp(Some("END_Main"), ledge, confront) && !on_the_ramp(Some("END_Main"), landing, confront), "the map knows the way up from the boat");
        assert!(!flood.going([-916.0, -9.0, 3830.0]), "the next one is ordered at once");
        flood.path = vec![ledge, [-914.0, -8.0, 3830.0]];
        assert!(flood.holds(ledge, confront));
        assert!(!flood.holds(landing, confront), "off the way");
    }

    #[test]
    fn a_flood_that_gets_no_nearer_walks_nowhere() {
        // (A pocket: ground only within 6 m of the start, the target beyond it.)
        let pocket = |p: Pos| ((p[0].abs() <= 6.0) && (p[2].abs() <= 6.0)).then_some(p);
        let path = search([0.0, 0.0, 0.0], [40.0, 0.0, 0.0], 4000, |spots| spots.iter().map(|p| pocket(*p)).collect());
        assert!(path.is_empty(), "no gain: {} cells", path.len());
    }

    #[test]
    fn the_pool_s_shore_is_looked_over_by_its_brink_too() {
        let (dock, ledge) = ([-894.85, -22.29, 3719.29], [-911.5, -7.6, 3828.0]);
        assert!(lacking(Some("END_Main"), dock) && lacking(Some("END_Main"), ledge));
        assert!(!lacking(Some("SCL_Main_A"), ledge), "another land, the same numbers");
        assert!(!lacking(Some("END_Main"), [5573.05, 10.54, 478.68]), "the brain's arena");
        assert!(!lacking(None, ledge));
    }

    #[test]
    fn the_engine_is_asked_where_the_map_falls_short_near_its_target_only() {
        let (dock, confront, far) = ([-894.85, -22.29, 3719.29], [-936.45, -10.95, 3834.07], [5573.05, 10.54, 478.68]);
        assert!(worth(None, dock, far), "no way at all");
        assert!(worth(Some(30.0), dock, far), "a short way's end");
        assert!(worth(Some(59.3), dock, confront), "the Morphic Pool's path up from the boat");
        assert!(!worth(Some(5166.0), dock, far), "the brain's arena, in another part of the level");
    }
}
