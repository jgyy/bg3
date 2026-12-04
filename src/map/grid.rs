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

use std::collections::HashMap;

use super::pak::{u16_at, u32_at, unlz4, unzlib};
use crate::bridge::osi::Pos;

/// The width of a cell, in metres.
pub const CELL: f64 = 0.5;
/// The size of a cell's record.
const RECORD: usize = 16;
/// How much height one step of a cell's height is, in metres.
const HEIGHT_STEP: f32 = 0.02;
/// Flag bits of which any makes a cell no ground to walk on (walls, voids, furniture, what only flies cross, and in
/// the top byte the deep water nobody stands in). Measured against the running game, flag value by flag value, by
/// asking it whether a character can stand on cells of each: the bits left out (`0x8`, `0x40`, `0x100`, `0x800`,
/// `0x4000`, `0x10000`) mark ground a character does stand on; a band of `0x40` cells lies right across the road
/// down from the Mountain Pass.
const BLOCKED: u32 = 0xff00_80b7;
/// How close two floors of one place are to be the same floor (patches overlap at their edges).
const SAME_FLOOR: f32 = 0.3;
/// How far apart in height two neighbouring cells may be and still be walked between (a stair, a slope).
pub const STEP: f32 = 0.75;
/// The most cells a patch may have (the game's are 128 by 128 at most).
const MAX_PATCH: usize = 1 << 20;

/// A floor of a place of the grid: east and north in cells, and which of the place's floors (lowest first).
pub type Node = (i32, i32, u8);

/// The walkable ground of a level.
#[derive(Debug, Clone, Default)]
pub struct Grid {
    /// each place with ground: where its floors start in `heights`, and how many they are
    places: HashMap<(i32, i32), (u32, u8)>,
    /// the floors' heights, place after place, lowest first
    heights: Vec<f32>,
    /// each place with cells that are no ground (walls, lips, furniture): the heights of those cells
    solid: HashMap<(i32, i32), Vec<f32>>,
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
        let mut solid: HashMap<(i32, i32), Vec<f32>> = HashMap::new();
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
                if u32_at(cell, 0) & BLOCKED == 0 {
                    cells.push((place.0, place.1, y));
                } else {
                    let at = solid.entry(place).or_default();
                    if !at.iter().any(|h| (h - y).abs() < SAME_FLOOR) {
                        at.push(y);
                    }
                }
            }
        }
        let mut grid = Grid::of(cells);
        grid.solid = solid;
        Ok(grid)
    }

    /// A grid of these walkable cells (east, north, floor height).
    pub fn of(mut cells: Vec<(i32, i32, f32)>) -> Grid {
        cells.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(a.2.total_cmp(&b.2)));
        let mut grid = Grid::default();
        for (east, north, y) in cells {
            match grid.places.get_mut(&(east, north)) {
                Some((start, count)) => {
                    let last = grid.heights[*start as usize + usize::from(*count) - 1];
                    if y - last >= SAME_FLOOR && *count < u8::MAX {
                        grid.heights.push(y);
                        *count += 1;
                    }
                }
                None => {
                    grid.places.insert((east, north), (grid.heights.len() as u32, 1));
                    grid.heights.push(y);
                }
            }
        }
        grid
    }

    /// How many walkable cells the grid has.
    pub fn len(&self) -> usize {
        self.heights.len()
    }

    /// Whether the grid has no walkable cell at all.
    pub fn is_empty(&self) -> bool {
        self.heights.is_empty()
    }

    /// The heights of the floors of a place, lowest first.
    pub fn floors(&self, east: i32, north: i32) -> &[f32] {
        match self.places.get(&(east, north)) {
            Some(&(start, count)) => &self.heights[start as usize..start as usize + usize::from(count)],
            None => &[],
        }
    }

    /// Where a floor is: the middle of its cell, at its height.
    pub fn position(&self, node: Node) -> Pos {
        let y = self.floors(node.0, node.1).get(usize::from(node.2)).copied().unwrap_or(0.0);
        [(f64::from(node.0) + 0.5) * CELL, f64::from(y), (f64::from(node.1) + 0.5) * CELL]
    }

    /// The floor of a place nearest in height to `y`, when it is within `reach` of it.
    pub fn floor_near(&self, east: i32, north: i32, y: f32, reach: f32) -> Option<Node> {
        let floors = self.floors(east, north);
        let (k, h) = floors.iter().enumerate().min_by(|a, b| (a.1 - y).abs().total_cmp(&(b.1 - y).abs()))?;
        ((h - y).abs() <= reach).then_some((east, north, k as u8))
    }

    /// The walkable floor nearest a position (height counted), within `reach` metres of it.
    pub fn nearest(&self, at: Pos, reach: f64) -> Option<Node> {
        let (east, north) = place_of(at[0], at[2]);
        let span = (reach / CELL).ceil() as i32;
        let mut best: Option<(f64, Node)> = None;
        for de in -span..=span {
            for dn in -span..=span {
                for (k, &h) in self.floors(east + de, north + dn).iter().enumerate() {
                    let node = (east + de, north + dn, k as u8);
                    let p = self.position(node);
                    let d = ((p[0] - at[0]).powi(2) + (p[2] - at[2]).powi(2) + (f64::from(h) - at[1]).powi(2)).sqrt();
                    if d <= reach && best.is_none_or(|(b, _)| d < b) {
                        best = Some((d, node));
                    }
                }
            }
        }
        best.map(|(_, node)| node)
    }

    /// Notes a cell that is no ground (a wall's foot, a lip) at a place and height.
    pub fn block(&mut self, east: i32, north: i32, y: f32) {
        self.solid.entry((east, north)).or_default().push(y);
    }

    /// Whether a place is a void near a height: neither ground nor a cell that is no ground within `reach` of `y`
    /// (nothing there but a drop).
    pub fn void(&self, east: i32, north: i32, y: f32, reach: f32) -> bool {
        self.floors(east, north).iter().all(|h| (h - y).abs() > reach) && self.solid.get(&(east, north)).is_none_or(|cells| cells.iter().all(|h| (h - y).abs() > reach))
    }

    /// Whether the straight line between two floors is ground all the way: every quarter metre of it lies on a cell
    /// whose floor is a step at most from the one before.
    pub fn clear(&self, from: Node, to: Node) -> bool {
        let (a, b) = (self.position(from), self.position(to));
        let length = ((b[0] - a[0]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
        let samples = (length / (CELL / 2.0)).ceil().max(1.0) as usize;
        let mut height = a[1] as f32;
        for i in 1..=samples {
            let t = i as f64 / samples as f64;
            let (east, north) = place_of(a[0] + (b[0] - a[0]) * t, a[2] + (b[2] - a[2]) * t);
            match self.floor_near(east, north, height, STEP) {
                Some(node) => height = self.position(node)[1] as f32,
                None => return false,
            }
        }
        (height - b[1] as f32).abs() <= SAME_FLOOR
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
