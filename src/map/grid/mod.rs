//! A level's ground, as the game itself knows it: its walkability grid (`Ai/aigrid.data`).
//!
//! The file holds patches of square cells half a metre wide: each patch has a size in cells, the position of its
//! corner, and its cells, 16 bytes each, packed twice (an LZ4 block inside a zlib stream). A cell has flags (what
//! blocks it: nothing for ground a character walks on) and the height of its floor above the patch's own, in steps of
//! 2 cm. Patches overlap where floors lie above one another (a deck over a hold), so a place of the grid can have
//! several floors. Checked against the running game: a character's own cell is walkable at the character's height (to
//! the centimetre), and a cell under a piece of furniture is blocked.
//!
//! The file knows the level as it is built: a closed door or a lowered lift is not in it (see [`super::route`] for
//! what joins floors, and [`super::objects`] for doors). The cells that are no ground (a wall's foot, a cliff's lip,
//! furniture) are kept too, by their heights: a place with neither ground nor such a cell near a height is a void
//! there (a chasm, the gap of a broken bridge), which a character may jump across where a wall would stop it.
//!
//! Nor does the file know where the story kills: ground inside one of the level's deadly spaces
//! ([`super::zones`]) is taken out of the grid ([`Grid::doom`]), the ground right beside it is marked as an edge
//! (walked only where there is no other, and never in one straight stretch from afar), and no jump goes through
//! such a space.

mod field;
mod line;

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use self::field::{Field, Piles};
use super::pak::{u16_at, u32_at, unlz4, unzlib};
use super::zones::Zone;
use crate::bridge::osi::Pos;

/// The width of a cell, in metres.
pub const CELL: f64 = 0.5;
/// The size of a cell's record.
const RECORD: usize = 16;
/// How much height one step of a cell's height is, in metres.
const HEIGHT_STEP: f32 = 0.02;
/// Flag bits of which any makes a cell no ground to walk on (walls, voids, furniture, what only flies cross).
/// Measured against the running game, flag value by flag value, by asking it whether a character can stand on cells of
/// each: the bits left out (`0x8`, `0x40`, `0x100`, `0x800`, `0x4000`, `0x10000`) mark ground a character does stand
/// on; a band of `0x40` cells lies right across the road down from the Mountain Pass.
const BLOCKED: u32 = 0x0000_80b7;
/// The top byte of a cell's flags is the kind of its surface, and this one alone is deep water nobody stands in. (Asked
/// of the running game: sixty cells of each other kind were all stood on, the mud and the shallows of the wetlands
/// among them, which as walls kept the party from the shadow druids' tree and much of the bog.)
const DEEP_WATER: u32 = 0x19;
/// The flags of a cell with nothing of its own: a patch's filler, written at world height 0 (at the patch's own where
/// that lies above it). Over real ground or water lower down it is nothing that stands in a jump's way (read as walls,
/// these kept every jump near sea level, a stream of the wetlands among them, off the map).
const FILLER: [u32; 2] = [0x8005, 0x1900_8001];
/// The flags of a cell under something low lying across a floor (rubble, a fallen beam: found as a band of such
/// cells across the terrace before Rosymorn Monastery): nobody stands or walks there, but a jump clears it.
const HURDLE: u32 = 0x0100_0000;
/// The flags of a cell under something that stands on the ground (`0x2`) and stops shots (`0x4`): a wall, a pillar, a wardrobe. What is low (a table, a fence, rubble) has the first
/// alone, and deep water and chasms, which are shot over, have neither.
const WALL: u32 = 0x6;
/// The flag of ground the game's own walking shuns: a character stands and walks there, but the engine leads a
/// walk round such cells where it can (the rim of a platform in the Gauntlet of Shar's Faith-Leap trial: a walk
/// ordered straight across it went round it instead, over the hall's deadly floor).
const SHUNNED: u32 = 0x40;
/// How close two floors of one place are to be the same floor (patches overlap at their edges).
const SAME_FLOOR: f32 = 0.3;
/// How far apart in height two neighbouring cells may be and still be walked between (a stair, a slope).
pub const STEP: f32 = 0.75;
/// How high above the ground it starts from or lands on a jump rises at most.
const JUMP_RISE: f64 = 2.5;
/// How wide a berth a jump's line gives a deadly space, in metres.
const JUMP_BERTH: f64 = 1.0;
/// The most cells a patch may have (the game's are 128 by 128 at most).
const MAX_PATCH: usize = 1 << 20;

/// A floor of a place of the grid: east and north in cells, and which of the place's floors (lowest first).
pub type Node = (i32, i32, u8);

/// A floor found at a place, with what a search asks of it next (each a look-up of its own otherwise).
#[derive(Debug, Clone, Copy)]
pub struct Floor {
    /// which floor it is
    pub node: Node,
    /// its height
    pub height: f32,
    /// its number (see [`Grid::number`])
    pub number: usize,
}

impl Floor {
    /// Where it is: the middle of its cell, at its height.
    #[inline(always)]
    pub fn position(&self) -> Pos {
        [(f64::from(self.node.0) + 0.5) * CELL, f64::from(self.height), (f64::from(self.node.1) + 0.5) * CELL]
    }
}

/// A quick hash for the cells' small keys. The standard one, made to withstand keys chosen against it, was most of a
/// search's time: a search looks up some millions of cells, and the party stood while it did.
#[derive(Debug, Default, Clone, Copy)]
pub struct CellHasher(u64);

impl CellHasher {
    /// Mixes one more number of a key in.
    fn add(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl Hasher for CellHasher {
    fn finish(&self) -> u64 {
        self.0.rotate_left(26)
    }

    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.add(u64::from(*b));
        }
    }

    fn write_u8(&mut self, i: u8) {
        self.add(u64::from(i));
    }

    fn write_i32(&mut self, i: i32) {
        self.add(u64::from(i.cast_unsigned()));
    }
}

/// A table by cell or place.
pub type Cells<K, V> = HashMap<K, V, BuildHasherDefault<CellHasher>>;
/// The walkable ground of a level.
#[derive(Debug, Clone, Default)]
pub struct Grid {
    /// the floors' heights, place after place, lowest first
    ground: Piles,
    /// the heights of the cells that are no ground (walls, lips, furniture)
    solid: Piles,
    /// the heights of the cells under something low that a jump clears
    hurdles: Piles,
    /// the heights of the feet of what stops a shot (see [`Grid::open_line`])
    walls: Piles,
    /// the lowest surface of the deep water of each place that has any
    water: Field<Option<f32>>,
    /// the level's deadly spaces
    zones: Vec<Zone>,
    /// whether a place lies right beside ground that a deadly space took out of the grid
    edges: Field<bool>,
    /// whether a place has ground the game's own walking shuns (once the deadly spaces are known: those by one only)
    shunned: Field<bool>,
    /// the outlines of the ground guards watch, by the box about each
    guarded: Vec<([f64; 6], Zone)>,
}

/// Whether a cell of these flags is no ground to walk on (a low thing lying across a floor among them).
fn blocked(flags: u32) -> bool {
    flags & BLOCKED != 0 || flags >> 24 == DEEP_WATER || flags == HURDLE
}

/// The place of the grid a position is in.
pub fn place_of(x: f64, z: f64) -> (i32, i32) {
    ((x / CELL).floor() as i32, (z / CELL).floor() as i32)
}

impl Grid {
    /// Reads an `aigrid.data` file.
    pub fn parse(bytes: &[u8]) -> Result<Grid, String> {
        // The version, the level's GUID (36 characters and a NUL), then how many patches.
        let mut at = 4 + 37;
        let patches = u32_at(bytes, at) as usize;
        at += 4;
        let mut cells: Vec<(i32, i32, f32)> = Vec::new();
        let (mut solid, mut hurdles, mut walls) = (Piles::default(), Piles::default(), Piles::default());
        let mut water: Field<Option<f32>> = Field::default();
        let mut shunned: Field<bool> = Field::default();
        let mut fillers: Vec<((i32, i32), f32)> = Vec::new();
        let mut real: Field<bool> = Field::default();
        let mut wall = |(east, north): (i32, i32), y: f32| {
            if !solid.of(east, north).iter().any(|h| (h - y).abs() < SAME_FLOOR) {
                solid.push(east, north, y);
            }
        };
        for _ in 0..patches {
            let head = bytes.get(at..at + 106).ok_or("the file ends inside a patch")?;
            let (wide, deep) = (u32_at(head, 4) as usize, u32_at(head, 8) as usize);
            let corner = [f32::from_bits(u32_at(head, 12)), f32::from_bits(u32_at(head, 16)), f32::from_bits(u32_at(head, 20))];
            // (Two GUIDs follow, 37 bytes each, then the cells' sizes unpacked and packed.)
            let (unpacked, packed) = (u32_at(head, 98) as usize, u32_at(head, 102) as usize);
            if wide * deep > MAX_PATCH {
                return Err(format!("a patch of {wide} by {deep} cells"));
            }
            let stored = bytes.get(at + 106..at + 106 + packed).ok_or("the file ends inside a patch's cells")?;
            at += 106 + packed;
            let inner = unzlib(stored)?;
            if inner.len() != unpacked {
                return Err("a patch unpacks to another size than it says".into());
            }
            let records = unlz4(&inner, wide * deep * RECORD)?;
            let (east, north) = ((f64::from(corner[0]) / CELL).round() as i32, (f64::from(corner[2]) / CELL).round() as i32);
            for (n, cell) in records.as_chunks::<RECORD>().0.iter().enumerate() {
                let y = corner[1] + f32::from(u16_at(cell, 8)) * HEIGHT_STEP;
                let place = (east + (n % wide) as i32, north + (n / wide) as i32);
                if FILLER.contains(&u32_at(cell, 0)) && (u16_at(cell, 8) == 0 || y.abs() < HEIGHT_STEP) {
                    fillers.push((place, y));
                    continue;
                }
                *real.at(place.0, place.1) = true;
                if u32_at(cell, 0) >> 24 == DEEP_WATER {
                    let low = water.at(place.0, place.1);
                    *low = Some(low.map_or(y, |low| low.min(y)));
                }
                if !blocked(u32_at(cell, 0)) {
                    cells.push((place.0, place.1, y));
                    if u32_at(cell, 0) & SHUNNED != 0 {
                        *shunned.at(place.0, place.1) = true;
                    }
                } else {
                    wall(place, y);
                    if u32_at(cell, 0) & WALL == WALL {
                        walls.push(place.0, place.1, y);
                    }
                    if u32_at(cell, 0) == HURDLE {
                        hurdles.push(place.0, place.1, y);
                    }
                }
            }
        }
        // (Where a place holds nothing but filler it is kept as no ground, not taken for a drop.)
        for (place, y) in fillers.into_iter().filter(|(place, _)| !real.get(place.0, place.1)) {
            wall(place, y);
        }
        let mut grid = Grid::of(cells);
        grid.solid = solid;
        grid.hurdles = hurdles;
        grid.walls = walls;
        grid.water = water;
        grid.shunned = shunned;
        Ok(grid)
    }

    /// A grid of these walkable cells (east, north, floor height).
    pub fn of(mut cells: Vec<(i32, i32, f32)>) -> Grid {
        cells.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(a.2.total_cmp(&b.2)));
        let mut grid = Grid::default();
        for (east, north, y) in cells {
            if grid.ground.of(east, north).last().is_none_or(|last| y - last >= SAME_FLOOR) {
                grid.ground.push(east, north, y);
            }
        }
        grid
    }

    /// How many walkable cells the grid has.
    pub fn len(&self) -> usize {
        self.ground.len()
    }

    /// Every place with ground, and its floors' heights.
    pub fn places(&self) -> impl Iterator<Item = ((i32, i32), &[f32])> {
        self.ground.iter()
    }

    /// The number of a floor of the grid: no two have the same, and all lie under [`Grid::len`].
    #[inline(always)]
    pub fn number(&self, node: Node) -> usize {
        self.ground.first(node.0, node.1) as usize + usize::from(node.2)
    }

    /// The heights of the floors of a place, lowest first.
    #[inline(always)]
    pub fn floors(&self, east: i32, north: i32) -> &[f32] {
        self.ground.of(east, north)
    }

    /// Where a floor is: the middle of its cell, at its height.
    pub fn position(&self, node: Node) -> Pos {
        let y = self.floors(node.0, node.1).get(usize::from(node.2)).copied().unwrap_or(0.0);
        [(f64::from(node.0) + 0.5) * CELL, f64::from(y), (f64::from(node.1) + 0.5) * CELL]
    }

    /// The floor of a place nearest in height to `y`, when it is within `reach` of it.
    #[inline(always)]
    pub fn floor_near(&self, east: i32, north: i32, y: f32, reach: f32) -> Option<Node> {
        self.floor_by(east, north, y, reach).map(|floor| floor.node)
    }

    /// [`Grid::floor_near`], with the floor's height and number.
    #[inline(always)]
    pub fn floor_by(&self, east: i32, north: i32, y: f32, reach: f32) -> Option<Floor> {
        let floors = self.floors(east, north);
        // (Nearly every place has one floor.)
        let (k, h) = match floors {
            [] => return None,
            [h] => (0, *h),
            _ => floors.iter().copied().enumerate().min_by(|a, b| (a.1 - y).abs().total_cmp(&(b.1 - y).abs()))?,
        };
        ((h - y).abs() <= reach).then(|| Floor { node: (east, north, k as u8), height: h, number: self.ground.first(east, north) as usize + k })
    }

    /// The floor `node`, with its height and number.
    #[inline(always)]
    pub fn floor(&self, node: Node) -> Floor {
        Floor { node, height: self.floors(node.0, node.1).get(usize::from(node.2)).copied().unwrap_or(0.0), number: self.number(node) }
    }

    /// The walkable floor nearest a position (height counted), within `reach` metres of it.
    pub fn nearest(&self, at: Pos, reach: f64) -> Option<Node> {
        self.nearest_of(at, reach, |_| true).map(|(_, node)| node)
    }

    /// The walkable floor nearest a position (height counted), within `reach` metres of it, among those `keep` accepts: it and how far
    /// off it is. (`keep` is asked only of a floor nearer than the best so far.)
    pub fn nearest_of(&self, at: Pos, reach: f64, keep: impl Fn(Node) -> bool) -> Option<(f64, Node)> {
        let (east, north) = place_of(at[0], at[2]);
        let span = (reach / CELL).ceil() as i32;
        let mut best: Option<(f64, Node)> = None;
        for de in -span..=span {
            for dn in -span..=span {
                for (k, &h) in self.floors(east + de, north + dn).iter().enumerate() {
                    let node = (east + de, north + dn, k as u8);
                    let p = self.position(node);
                    let d = ((p[0] - at[0]).powi(2) + (p[2] - at[2]).powi(2) + (f64::from(h) - at[1]).powi(2)).sqrt();
                    if d <= reach && best.is_none_or(|(b, _)| d < b) && keep(node) {
                        best = Some((d, node));
                    }
                }
            }
        }
        best
    }

    /// Notes a cell that is no ground (a wall's foot, a lip) at a place and height.
    pub fn block(&mut self, east: i32, north: i32, y: f32) {
        self.solid.push(east, north, y);
    }

    /// Whether a place is a void near a height: neither ground nor a cell that is no ground within `reach` of `y`
    /// (nothing there but a drop).
    pub fn void(&self, east: i32, north: i32, y: f32, reach: f32) -> bool {
        self.floors(east, north).iter().chain(self.solid.of(east, north)).all(|h| (h - y).abs() > reach)
    }

    /// Whether a place holds something low that a jump clears, within `reach` of height `y`.
    pub fn hurdled(&self, east: i32, north: i32, y: f32, reach: f32) -> bool {
        self.hurdles.of(east, north).iter().any(|h| (h - y).abs() <= reach)
    }

    /// Whether deep water lies at a place below height `y` (or up to [`STEP`] above it): who comes down there drowns.
    pub fn drowns(&self, east: i32, north: i32, y: f32) -> bool {
        self.water.get(east, north).is_some_and(|surface| surface <= y + STEP)
    }

    /// Notes deep water at a place, its surface at `y`.
    #[cfg(test)]
    pub fn flood(&mut self, east: i32, north: i32, y: f32) {
        *self.water.at(east, north) = Some(y);
    }

    /// Notes the outlines of the ground guards watch.
    pub fn guard(&mut self, zones: impl Iterator<Item = Zone>) {
        self.guarded = zones.map(|zone| (zone.boxed(), zone)).collect();
    }

    /// Whether a spot of the ground plan in the guarded box `ground` is in the outline the box was drawn about (where there is none, the box is all there is to go by). (The box about the
    /// Counting House's docks held the stairs to its vaults, which the outline leaves out: no way led to the head banker any more, and his gold was not brought him, 2026-12-30.)
    pub fn guards(&self, ground: &[f64; 6], x: f64, z: f64) -> bool {
        let mut drawn = self.guarded.iter().filter(|(boxed, _)| boxed == ground).map(|(_, zone)| zone.over(x, z)).peekable();
        drawn.peek().is_none() || drawn.any(|over| over)
    }

    /// Takes the ground inside the level's deadly spaces out of the grid (it is kept as cells that are no ground:
    /// no void to jump across either), and marks the places right beside it as edges.
    pub fn doom(&mut self, zones: Vec<Zone>) {
        let bounds: Vec<[f64; 4]> = zones.iter().map(Zone::bounds).collect();
        let by: Vec<f64> = zones.iter().map(|zone| zone.berth).collect();
        // (Ground the game's walking shuns matters by a deadly space only: there a walk led round it may kill.)
        let mut shunned: Field<bool> = Field::default();
        for ((east, north), _) in std::mem::take(&mut self.shunned).iter().filter(|(_, shuns)| *shuns) {
            let (x, z) = ((f64::from(east) + 0.5) * CELL, (f64::from(north) + 0.5) * CELL);
            if bounds.iter().zip(&by).any(|(b, by)| x >= b[0] - by && x <= b[1] + by && z >= b[2] - by && z <= b[3] + by) {
                *shunned.at(east, north) = true;
            }
        }
        if zones.is_empty() {
            return;
        }
        let mut kept: Vec<(i32, i32, f32)> = Vec::with_capacity(self.len());
        let mut doomed: Vec<(i32, i32, f32)> = Vec::new();
        for ((east, north), floors) in self.places() {
            let (x, z) = ((f64::from(east) + 0.5) * CELL, (f64::from(north) + 0.5) * CELL);
            let over: Vec<&Zone> = zones.iter().zip(&bounds).filter(|(_, b)| x >= b[0] && x <= b[1] && z >= b[2] && z <= b[3]).map(|(zone, _)| zone).filter(|zone| zone.over(x, z)).collect();
            for &y in floors {
                if over.iter().any(|zone| f64::from(y) >= zone.low && f64::from(y) <= zone.high) {
                    doomed.push((east, north, y));
                } else {
                    kept.push((east, north, y));
                }
            }
        }
        let (solid, hurdles, water) = (std::mem::take(&mut self.solid), std::mem::take(&mut self.hurdles), std::mem::take(&mut self.water));
        // (The walls that stop a shot too: lost here, a level with any deadly space had none, and bolts were loosed at its walls.)
        let walls = std::mem::take(&mut self.walls);
        *self = Grid { solid, hurdles, walls, water, zones, shunned, ..Grid::of(kept) };
        for (east, north, y) in doomed {
            self.block(east, north, y);
            for (de, dn) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                if self.floor_near(east + de, north + dn, y, STEP).is_some() {
                    *self.edges.at(east + de, north + dn) = true;
                }
            }
        }
    }

    /// Whether a place lies right beside ground a deadly space took out of the grid.
    pub fn edgy(&self, east: i32, north: i32) -> bool {
        self.edges.get(east, north)
    }

    /// Whether a spot lies by a deadly space: within its berth of its outline's bounds and of its heights (there only the map's way is walked).
    pub fn perilous(&self, at: Pos) -> bool {
        self.zones.iter().any(|zone| {
            let (b, by) = (zone.bounds(), zone.berth);
            at[0] >= b[0] - by && at[0] <= b[1] + by && at[2] >= b[2] - by && at[2] <= b[3] + by && at[1] >= zone.low - by && at[1] <= zone.high + by
        })
    }

    /// Whether a jump from one spot to another passes through, or right by, a deadly space: anywhere along its line
    /// on the ground plan, at any height between the lower spot's and a jump's rise above the higher one's.
    pub fn deadly(&self, from: Pos, to: Pos) -> bool {
        if self.zones.is_empty() {
            return false;
        }
        let (low, high) = (from[1].min(to[1]), from[1].max(to[1]) + JUMP_RISE);
        let length = ((to[0] - from[0]).powi(2) + (to[2] - from[2]).powi(2)).sqrt();
        let samples = (length / (CELL / 2.0)).ceil().max(1.0) as usize;
        self.zones.iter().filter(|zone| zone.low <= high && zone.high >= low).any(|zone| {
            (0..=samples).any(|i| {
                let t = i as f64 / samples as f64;
                zone.near(from[0] + (to[0] - from[0]) * t, from[2] + (to[2] - from[2]) * t, JUMP_BERTH)
            })
        })
    }

    /// Whether the straight line between two floors is ground all the way: every quarter metre of it lies on a cell
    /// whose floor is a step at most from the one before, and none of it past the walker's own place on a deadly
    /// space's edge, or by such a space on ground the game's walking shuns (there the way is walked cell by cell:
    /// the engine's own way to a spot farther off may leave the line).
    pub fn clear(&self, from: Node, to: Node) -> bool {
        let (a, b) = (self.position(from), self.position(to));
        let length = ((b[0] - a[0]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
        let samples = (length / (CELL / 2.0)).ceil().max(1.0) as usize;
        let mut height = a[1] as f32;
        for i in 1..=samples {
            let t = i as f64 / samples as f64;
            let (east, north) = place_of(a[0] + (b[0] - a[0]) * t, a[2] + (b[2] - a[2]) * t);
            if (east, north) != (from.0, from.1) && (self.edgy(east, north) || self.shunned.get(east, north)) {
                return false;
            }
            match self.floor_near(east, north, height, STEP) {
                Some(node) => height = self.position(node)[1] as f32,
                None => return false,
            }
        }
        (height - b[1] as f32).abs() <= SAME_FLOOR
    }
}

#[cfg(test)]
impl Grid {
    /// Whether the grid has no walkable cell at all.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Notes a cell under something low that a jump clears, at a place and height (it is no ground either).
    pub(crate) fn hurdle(&mut self, east: i32, north: i32, y: f32) {
        self.block(east, north, y);
        self.hurdles.push(east, north, y);
    }

    /// Notes ground the game's own walking shuns at a place.
    fn shun(&mut self, east: i32, north: i32) {
        *self.shunned.at(east, north) = true;
    }

    /// How many places lie right beside ground a deadly space took out of the grid.
    fn edges(&self) -> usize {
        self.edges.iter().filter(|(_, edgy)| *edgy).count()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// One patch as the file has it: `wide` cells a row, its corner, and each cell's flags and height steps.
    fn patch(wide: u32, corner: [f32; 3], cells: &[(u32, u16)]) -> Vec<u8> {
        let mut records = Vec::new();
        for (flags, steps) in cells {
            let mut r = [0u8; RECORD];
            r[..4].copy_from_slice(&flags.to_le_bytes());
            r[8..10].copy_from_slice(&steps.to_le_bytes());
            records.extend(r);
        }
        let inner = lz4_flex::block::compress(&records);
        let stored = miniz_oxide::deflate::compress_to_vec_zlib(&inner, 6);
        let mut out = Vec::new();
        out.extend(7u32.to_le_bytes());
        out.extend(wide.to_le_bytes());
        out.extend((cells.len() as u32 / wide).to_le_bytes());
        for c in corner {
            out.extend(c.to_le_bytes());
        }
        out.extend([b'0'; 36]);
        out.push(0);
        out.extend([b'0'; 36]);
        out.push(0);
        out.extend((inner.len() as u32).to_le_bytes());
        out.extend((stored.len() as u32).to_le_bytes());
        out.extend(stored);
        out
    }

    /// A grid file of these patches.
    pub(crate) fn file(patches: &[Vec<u8>]) -> Vec<u8> {
        let mut out = 21u32.to_le_bytes().to_vec();
        out.extend([b'a'; 36]);
        out.push(0);
        out.extend((patches.len() as u32).to_le_bytes());
        for p in patches {
            out.extend(p);
        }
        out
    }

    #[test]
    fn guarded_ground_is_its_outline_and_not_the_box_about_it() {
        // (A corner's outline, whose box holds the stairs in the angle it leaves out.)
        let zone = Zone { ground: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 4.0], [4.0, 4.0], [4.0, 10.0], [0.0, 10.0]], low: -2.0, high: 6.0, berth: 0.0 };
        let (mut grid, boxed) = (Grid::default(), zone.boxed());
        grid.guard(std::iter::once(zone));
        assert!(grid.guards(&boxed, 2.0, 8.0) && grid.guards(&boxed, 8.0, 2.0));
        assert!(!grid.guards(&boxed, 8.0, 8.0), "the stairs in the angle");
        assert!(grid.guards(&[0.0, 1.0, 0.0, 1.0, 0.0, 1.0], 8.0, 8.0), "a box drawn by hand has no outline: all of it is watched");
    }

    #[test]
    fn mud_and_shallows_are_ground_and_deep_water_and_walls_are_not() {
        for walkable in [0, 0x40, 0x800, 0x0d00_0000, 0x0900_0000, 0x1500_0000, 0x0f00_0000] {
            assert!(!blocked(walkable), "{walkable:#x}");
        }
        for not in [0x8005, 0xc00e, 0x1900_0000, 0x1900_8000, 0x0d00_c006, HURDLE] {
            assert!(blocked(not), "{not:#x}");
        }
    }

    #[test]
    fn the_file_s_cells_become_floors() {
        // A deck at 17 m (3 by 2 cells, one of them a wall) and, under its first cells, a hold at 2 m.
        let deck = patch(3, [10.0, 16.0, -20.0], &[(0, 50), (0, 50), (0x8005, 0), (0, 51), (0x180, 50), (0x800, 52)]);
        let hold = patch(2, [10.0, 1.0, -20.0], &[(0, 50), (0x0001_0000, 50)]);
        let grid = Grid::parse(&file(&[deck, hold])).unwrap();
        assert_eq!(grid.len(), 6);
        // Deep water is no ground; the marks the game puts on ground it lets a character stand on are.
        let shore = patch(4, [50.0, 0.0, 50.0], &[(0x1900_0000, 10), (0x40, 10), (0x8, 10), (0x80, 10)]);
        assert_eq!(Grid::parse(&file(&[shore])).unwrap().len(), 2);
        assert_eq!(grid.floors(20, -40), [2.0, 17.0], "the hold under the deck, lowest first");
        assert_eq!(grid.floors(22, -40), [] as [f32; 0], "a wall");
        assert_eq!(grid.floors(21, -39), [] as [f32; 0], "a cell under furniture");
        assert_eq!(grid.floors(22, -39), [17.04], "a flag that blocks nothing");
        assert_eq!(grid.position((20, -40, 1)), [10.25, 17.0, -19.75]);
        assert_eq!(place_of(10.25, -19.75), (20, -40));
        assert_eq!(grid.nearest([10.3, 16.5, -19.7], 2.0), Some((20, -40, 1)), "the deck, not the hold");
        assert_eq!(grid.nearest([10.3, 3.0, -19.7], 2.0), Some((20, -40, 0)));
        assert_eq!(grid.nearest([30.0, 17.0, -19.7], 2.0), None);
        assert!(!grid.void(22, -40, 16.5, 2.0), "a wall is no void");
        assert!(grid.void(22, -40, 2.0, 2.0), "under the wall, at the hold's height, nothing");
        assert!(grid.void(40, -40, 17.0, 2.0) && !grid.void(20, -40, 17.0, 2.0));
        assert!(Grid::parse(&file(&[])).unwrap().is_empty());
        assert!(Grid::parse(&[0u8; 60]).is_err() || Grid::parse(&[0u8; 60]).unwrap().is_empty());
    }

    #[test]
    fn overlapping_patches_give_one_floor() {
        let grid = Grid::of(vec![(0, 0, 5.0), (0, 0, 5.1), (0, 0, 9.0), (1, 0, 5.0)]);
        assert_eq!(grid.floors(0, 0), [5.0, 9.0]);
        assert_eq!(grid.len(), 3);
    }

    #[test]
    fn a_deadly_space_takes_its_ground_and_marks_its_edge() {
        // A floor of 12 by 12 cells at 3 m, and over its middle a deadly square of 2 m (cells 4 to 7) from 2.5 to
        // 3.5 m; a second, in the air above the whole floor from 5 m up.
        let cells: Vec<(i32, i32, f32)> = (0..12).flat_map(|i| (0..12).map(move |j| (i, j, 3.0))).collect();
        let mut grid = Grid::of(cells);
        grid.doom(vec![crate::map::zones::tests::square(3.0, 3.0, 1.0, 2.5, 3.5), crate::map::zones::tests::square(3.0, 3.0, 4.0, 5.0, 9.0)]);
        assert_eq!(grid.len(), 144 - 16, "the ground inside is gone, the ground under the air above is not");
        assert!(grid.floors(5, 5).is_empty() && !grid.void(5, 5, 3.0, 2.0), "no ground, and no void to jump");
        assert!(grid.edgy(3, 5) && grid.edgy(3, 3) && !grid.edgy(2, 5) && !grid.edgy(5, 5));
        assert_eq!(grid.edges(), 20);
        // A line along the edge is not clear from afar; one a cell farther out is.
        assert!(!grid.clear((3, 0, 0), (3, 11, 0)) && grid.clear((2, 0, 0), (2, 11, 0)));
        assert!(grid.clear((3, 5, 0), (2, 5, 0)), "off the edge, from the walker's own place");
        // No jump through the air above, nor over the deadly ground; one clear of both is none of the grid's worry.
        assert!(grid.deadly([0.25, 3.0, 0.25], [5.75, 3.0, 0.25]), "under the space in the air: a jump rises");
        assert!(!grid.deadly([20.0, 3.0, 20.0], [24.0, 3.0, 20.0]));
        let mut low = Grid::of(vec![(0, 0, 3.0)]);
        low.doom(vec![crate::map::zones::tests::square(3.0, 3.0, 1.0, -9.0, -5.0)]);
        assert!(!low.deadly([0.0, 3.0, 3.0], [6.0, 3.0, 3.0]), "a space far below is not jumped into");
        assert_eq!(low.len(), 1);
        // Ground the game's walking shuns is walked cell by cell by a deadly space, and as any other far from one.
        let mut shy = Grid::of((0..12).flat_map(|i| (0..12).map(move |j| (i, j, 3.0))).chain((200..212).map(|i| (i, 0, 3.0))).collect());
        shy.shun(0, 5);
        shy.shun(205, 0);
        shy.doom(vec![crate::map::zones::tests::square(3.0, 3.0, 1.0, 2.5, 3.5)]);
        assert!(!shy.clear((0, 0, 0), (0, 11, 0)) && shy.clear((0, 5, 0), (0, 6, 0)) && shy.clear((200, 0, 0), (211, 0, 0)));
        assert!(grid.perilous([10.0, 3.0, 3.0]) && !grid.perilous([40.0, 3.0, 3.0]) && !Grid::default().perilous([3.0, 3.0, 3.0]));
    }

    #[test]
    fn a_line_is_clear_only_over_ground() {
        // A floor 10 cells long with a gap at cell 5, and a ramp beside it climbing 0.4 m a cell.
        let mut cells: Vec<(i32, i32, f32)> = (0..10).filter(|i| *i != 5).map(|i| (i, 0, 3.0)).collect();
        cells.extend((0..10).map(|i| (i, 1, 3.0 + 0.4 * i as f32)));
        let grid = Grid::of(cells);
        assert!(grid.clear((0, 0, 0), (4, 0, 0)));
        assert!(!grid.clear((0, 0, 0), (9, 0, 0)), "across the gap");
        assert!(grid.clear((0, 1, 0), (9, 1, 0)), "up the ramp");
        assert!(!grid.clear((0, 0, 0), (9, 1, 0)), "onto the top of the ramp from the floor beside it");
    }
}
