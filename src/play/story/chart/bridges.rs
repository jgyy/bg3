//! Ground the level's file does not hold but the game walks: a bridge the story puts up (the stone bridge into the
//! Sunlit Wetlands is the hag's illusion), a plank, a log across a stream. The file knows the level as it is built, so
//! such ground is a gap between two pieces of ground the grid joins no way; the game's own question "can a character
//! stand here" (`valid_position` of the bridge) says whether it is ground now.
//!
//! Every gap of a level between two pieces of ground, narrow enough to be a bridge, is a link without an item (as the
//! hand-made climbs are): where the game says a character can stand all along it, at about the height of its two ends,
//! and only while it says so (the story may take a bridge away again), the way may lead over it.

use std::collections::HashMap;
use std::time::Duration;

use serde_json::{json, Value};

use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::map::grid::{Grid, Node, CELL, STEP};
use crate::map::route::Link;
use crate::play::Player;

/// The fewest cells a piece of ground has to be looked at (a crate's top or a rock is no place to build a bridge to).
const MIN_PIECE: usize = 40;
/// The Soft-Step trial's sliding wall (opened by its button): the way through it is the game's, not the map's.
pub(super) const SOFT_STEP_WALL_ID: &str = "S_SHA_LightTrial_SecretSlidingWall_8b379499-f6c5-479a-9e2b-2e2b51868dde";
/// How far off a led one may be for the short hops through an open wall, and each hop's length.
pub(super) const OPEN_WALL_REACH: f64 = 25.0;
/// The length of each short hop through an open wall.
pub(super) const OPEN_WALL_HOP: f64 = 4.0;
/// The short hop of a walk from `from` towards `to`: at most [`OPEN_WALL_HOP`] metres along the line.
pub(super) fn open_hop(from: Pos, to: Pos) -> Pos {
    let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
    let len = (dx * dx + dz * dz).sqrt().max(1e-6);
    let step = OPEN_WALL_HOP.min(len);
    [from[0] + dx / len * step, from[1], from[2] + dz / len * step]
}

/// How near a shadow the objective waits out must stand to the spot a walk is taken to, for the walk to wait.
const SHADOW_NEAR: f64 = 14.0;

/// How long the walk to the Soft-Step trial's moving-walls button may stall before it crosses the light for it.
const BOLD_AFTER: Duration = Duration::from_secs(20);

/// Whether the walk to the moving walls' button has stalled for [`BOLD_AFTER`]: the way then crosses the light, where
/// it kept to the dark before (being seen sets the party back to the start, a stall in the dark is worse).
pub(super) fn bold(player: &Player) -> bool {
    player.story.current.is_some_and(|(name, since)| name.contains("moving walls") && since.elapsed() > BOLD_AFTER)
}

/// Whether one of the shadows the objective in hand waits out stands near `to`: the walk waits for it to pass by.
pub(in crate::play::story) fn shadow_near(player: &mut Player, to: Pos) -> Result<bool, BridgeError> {
    let Some(objective) = player.story.current() else { return Ok(false) };
    for shadow in objective.unseen.iter() {
        if player.bridge.position(shadow)?.is_some_and(|at| flat_distance(at, to) < SHADOW_NEAR) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The hop of one order to a follower (the engine moves a walker at once where it finds no path).
pub(super) const FOLLOW_HOP: f64 = 4.0;

/// The narrowest a gap is, in metres (nearer than that is the grid's own seam).
const MIN_GAP: f64 = 1.5;
/// The widest a gap is that a bridge may span, in metres (Wyrm's Rock's southern drawbridge spans 13.5 m).
const MAX_GAP: f64 = 16.0;
/// How far apart in height the two ends of a gap are at most, in metres.
const MAX_RISE: f64 = 1.5;
/// How much a crossing rises at most for each metre it spans, beside a step of [`LEVEL`]: what is walked over (a
/// bridge, a plank, a log) lies nearly level. A ledge 1.3 m down and 1.5 m across passed for one in the druids' woods,
/// the game naming ground all along it, and no walk ordered over it ever moved the party.
const MAX_SLOPE: f64 = 0.35;
/// The rise that is a step, whatever the width.
const LEVEL: f64 = 0.25;
/// How many cells wide the squares are that the cells at a piece's rim are sorted into.
const SQUARE: i32 = 16;
/// How many squares off the two ends of a gap may lie: as many as the widest gap spans. (With the neighbouring squares
/// alone, a gap wider than one square, 8 m, was found only where its ends happened to lie in squares side by side: the
/// northern drawbridge of Wyrm's Rock, 9.5 m, was none.)
const SQUARES_OFF: i32 = (MAX_GAP / (SQUARE as f64 * CELL)).ceil() as i32;
/// How many gaps a level has at most (the narrowest first).
const MOST: usize = 2500;
/// How many gaps are asked about for each pair of pieces in a square of rim: the narrowest is not always the one with
/// the bridge (a bridge north of the village stood beside a narrower hole, and the land past it was never reached).
const EACH: usize = 4;
/// How far apart two such gaps start, in metres, to be two.
const APART: f64 = 2.5;
/// How far apart along a gap the game is asked whether a character can stand, in metres.
const SAMPLE: f64 = 0.5;
/// How far from the sample the spot the game names may be, in metres (a bridge's deck is where the line runs).
const ACCEPT: f64 = 0.45;
/// How many questions are asked of the game in one go.
const ASKS: usize = 1000;

/// Which gap of a pair of pieces: their roots and the 16 m square of the rim it lies in.
type Spot = (usize, usize, i32, i32);
/// A gap: its width and its two ends.
type Span = (f64, Pos, Pos);

/// Finds the root of a piece in a union-find forest.
fn root(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

/// The gaps of a grid between two of its pieces of ground (cells joined by steps a walk takes), as links: for each pair
/// of pieces and each 16 m of rim, the narrowest. The game says which of them can be walked ([`walkable`]).
pub(super) fn gaps(grid: &Grid) -> Vec<Link> {
    let mut nodes: Vec<Node> = Vec::new();
    let mut index: HashMap<Node, usize> = HashMap::new();
    for ((east, north), floors) in grid.places() {
        for i in 0..floors.len() {
            index.insert((east, north, i as u8), nodes.len());
            nodes.push((east, north, i as u8));
        }
    }
    let mut parent: Vec<usize> = (0..nodes.len()).collect();
    let mut rim = vec![false; nodes.len()];
    for (k, node) in nodes.iter().enumerate() {
        let height = grid.floors(node.0, node.1)[node.2 as usize];
        for (de, dn) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (east, north) = (node.0 + de, node.1 + dn);
            let joined: Vec<usize> =
                grid.floors(east, north).iter().enumerate().filter(|(_, h)| (**h - height).abs() <= STEP).filter_map(|(j, _)| index.get(&(east, north, j as u8)).copied()).collect();
            rim[k] |= joined.is_empty();
            for m in joined {
                let (a, b) = (root(&mut parent, k), root(&mut parent, m));
                parent[a] = b;
            }
        }
    }
    let mut size: HashMap<usize, usize> = HashMap::new();
    for k in 0..nodes.len() {
        *size.entry(root(&mut parent, k)).or_default() += 1;
    }
    // The cells at the rim of the pieces that are big enough, by square.
    let mut squares: HashMap<(i32, i32), Vec<(Pos, usize)>> = HashMap::new();
    for (k, node) in nodes.iter().enumerate() {
        let piece = root(&mut parent, k);
        if rim[k] && size[&piece] >= MIN_PIECE {
            squares.entry((node.0.div_euclid(SQUARE), node.1.div_euclid(SQUARE))).or_default().push((grid.position(*node), piece));
        }
    }
    let mut best: HashMap<Spot, Vec<Span>> = HashMap::new();
    for ((east, north), list) in &squares {
        for (p, a) in list {
            for (de, dn) in (-SQUARES_OFF..=SQUARES_OFF).flat_map(|de| (-SQUARES_OFF..=SQUARES_OFF).map(move |dn| (de, dn))) {
                for (q, b) in squares.get(&(east + de, north + dn)).into_iter().flatten() {
                    let d = flat_distance(*p, *q);
                    if a >= b || (p[1] - q[1]).abs() > MAX_RISE || !(MIN_GAP..=MAX_GAP).contains(&d) {
                        continue;
                    }
                    let key = (*a, *b, (p[0] / 16.0).floor() as i32, (p[2] / 16.0).floor() as i32);
                    keep(best.entry(key).or_default(), (d, *p, *q));
                }
            }
        }
    }
    // (Steepness is judged against the narrowest of them: a ledge steep there is a ledge, though farther cells of it make a
    // gentler line.)
    let mut found: Vec<Span> = Vec::new();
    for kept in best.into_values() {
        let narrowest = kept.iter().map(|span| span.0).fold(f64::MAX, f64::min);
        found.extend(kept.into_iter().filter(|(_, p, q)| (p[1] - q[1]).abs() <= LEVEL + MAX_SLOPE * narrowest));
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1[0].total_cmp(&b.1[0])).then(a.1[2].total_cmp(&b.1[2])));
    found.truncate(MOST);
    found.into_iter().map(|(_, low, high)| Link { item: String::new(), low, high, one_way: false }).collect()
}

/// Keeps `span` among the narrowest few `kept` that start apart from one another, where it belongs there.
fn keep(kept: &mut Vec<Span>, span: Span) {
    if let Some(near) = kept.iter().position(|k| flat_distance(k.1, span.1) < APART) {
        if span.0 < kept[near].0 {
            kept[near] = span;
        }
        return;
    }
    kept.push(span);
    if kept.len() > EACH {
        if let Some(widest) = (0..kept.len()).max_by(|&a, &b| kept[a].0.total_cmp(&kept[b].0)) {
            kept.remove(widest);
        }
    }
}

/// The spots along a link, `SAMPLE` metres apart, at the height of the line between its ends.
fn samples(link: &Link) -> Vec<Pos> {
    let n = ((flat_distance(link.low, link.high) / SAMPLE).ceil() as usize).max(2);
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            [0, 1, 2].map(|k| link.low[k] + (link.high[k] - link.low[k]) * t)
        })
        .collect()
}

/// Which of the links the game lets `who` stand along all the way, at about the height of the line: a bridge is there
/// now; a gap with water, a chasm or a wall in it is not (the game names no spot, or one off the line). The middle of
/// each is asked about first, and only those with ground there all along: nearly every gap is air in the middle, and the
/// wide ones (a drawbridge's) are many spots each.
pub(super) fn walkable(player: &Player, who: &str, links: &[Link]) -> Result<Vec<bool>, BridgeError> {
    let middles: Vec<Vec<Pos>> = links.iter().map(|l| vec![[0, 1, 2].map(|k| (l.low[k] + l.high[k]) / 2.0)]).collect();
    let likely: Vec<usize> = stood_on(player, who, &middles)?.iter().enumerate().filter(|(_, open)| **open).map(|(i, _)| i).collect();
    let along: Vec<Vec<Pos>> = likely.iter().map(|&i| samples(&links[i])).collect();
    let mut open = vec![false; links.len()];
    for (i, stood) in likely.iter().zip(stood_on(player, who, &along)?) {
        open[*i] = stood;
    }
    Ok(open)
}

/// For each list of spots, whether the game lets `who` stand on every one of them (the spot it names is the spot asked
/// about, to within [`ACCEPT`]).
fn stood_on(player: &Player, who: &str, spots: &[Vec<Pos>]) -> Result<Vec<bool>, BridgeError> {
    let asks: Vec<Value> = spots.iter().flatten().map(|p| json!({ "query": "FindValidPosition", "args": [p[0], p[1], p[2], 0.5, who, 0, null, null, null] })).collect();
    let mut answers: Vec<Value> = Vec::new();
    for chunk in asks.chunks(ASKS) {
        answers.extend(player.bridge.batch(chunk)?);
    }
    let mut next = 0;
    Ok(spots
        .iter()
        .map(|along| {
            let said = &answers[next.min(answers.len())..(next + along.len()).min(answers.len())];
            next += along.len();
            said.len() == along.len()
                && along.iter().zip(said).all(|(p, a)| {
                    let at = |k: usize| a.pointer(&format!("/args/{k}")).and_then(Value::as_f64);
                    a.get("ok").and_then(Value::as_bool) == Some(true)
                        && matches!((at(6), at(7), at(8)), (Some(x), Some(y), Some(z)) if flat_distance([x, y, z], *p) <= ACCEPT && (y - p[1]).abs() <= ACCEPT)
                })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square piece of ground `side` cells wide with its corner at (`east`, `north`), flat at `height`.
    fn piece(east: i32, north: i32, side: i32, height: f32) -> Vec<(i32, i32, f32)> {
        (0..side).flat_map(|e| (0..side).map(move |n| (east + e, north + n, height))).collect()
    }

    #[test]
    fn a_gap_between_two_pieces_is_a_link() {
        // Two pieces of 144 cells, a gap of 12 cells (6 m) between them.
        let mut cells = piece(0, 0, 12, 0.0);
        cells.extend(piece(24, 0, 12, 0.2));
        let found = gaps(&Grid::of(cells));
        assert!(!found.is_empty(), "the gap is found");
        let link = &found[0];
        let width = flat_distance(link.low, link.high);
        assert!((5.0..=7.0).contains(&width), "it is the width of the gap: {width}");
        assert!(link.item.is_empty(), "it is a link without an item");
    }

    #[test]
    fn a_gap_too_wide_or_a_piece_too_small_is_none() {
        let mut far = piece(0, 0, 12, 0.0);
        far.extend(piece(50, 0, 12, 0.0));
        assert!(gaps(&Grid::of(far)).is_empty(), "a gap of 19 m is no bridge");
        // (A drawbridge's 14 m, its ends two squares of rim apart.)
        let mut drawbridge = piece(0, 0, 12, 0.0);
        drawbridge.extend(piece(40, 0, 12, 0.0));
        let found = gaps(&Grid::of(drawbridge));
        assert!(found.iter().any(|l| (13.5..=15.0).contains(&flat_distance(l.low, l.high))), "a gap of 14 m is one: {found:?}");
        let mut small = piece(0, 0, 12, 0.0);
        small.extend(piece(20, 0, 5, 0.0));
        assert!(gaps(&Grid::of(small)).is_empty(), "a rock of 25 cells is no place to build a bridge to");
        let mut steep = piece(0, 0, 12, 0.0);
        steep.extend(piece(24, 0, 12, 4.0));
        assert!(gaps(&Grid::of(steep)).is_empty(), "a bridge does not climb 4 m");
        let mut ledge = piece(0, 0, 12, 0.0);
        ledge.extend(piece(14, 0, 12, 1.3));
        assert!(gaps(&Grid::of(ledge)).is_empty(), "a ledge 1.3 m up and 1.5 m across is no crossing to walk");
    }

    #[test]
    fn a_wider_gap_beside_a_narrower_one_is_asked_about_too() {
        // Two banks that come nearest at one end (a hole there, as it may be) and run wider apart farther along.
        let mut cells = piece(0, 0, 12, 0.0);
        cells.extend((14..26).flat_map(|e| (0..4).map(move |n| (e, n, 0.0))));
        cells.extend((20..32).flat_map(|e| (4..12).map(move |n| (e, n, 0.0))));
        let found = gaps(&Grid::of(cells));
        let widths: Vec<f64> = found.iter().map(|l| flat_distance(l.low, l.high)).collect();
        assert!(widths.iter().any(|w| *w < 2.0) && widths.iter().any(|w| *w > 4.0), "both the narrow place and the wide one: {widths:?}");
    }

    #[test]
    fn a_link_is_sampled_along_the_line_between_its_ends() {
        let link = Link { item: String::new(), low: [0.0, 0.0, 0.0], high: [4.0, 1.0, 0.0], one_way: false };
        let along = samples(&link);
        assert_eq!(along.len(), 9, "a spot every half metre, both ends too");
        assert_eq!(along[0], link.low);
        assert_eq!(along[8], link.high);
        assert!((along[4][1] - 0.5).abs() < 1e-9, "at the height of the line");
    }
}
