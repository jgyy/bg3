//! A level's walkable ground in tiles, each with a spot to walk to: what an explorer walks one after another until it
//! has seen the level.

use std::collections::BTreeMap;

use super::grid::{Grid, CELL};
use crate::bridge::osi::{flat_distance, Pos};

/// A tile's side, in metres.
const TILE: f64 = 20.0;
/// How far apart in height two floors are tiles of their own.
const STOREY: f64 = 6.0;
/// The least cells of ground a tile holds to be worth a walk (a ledge, a sliver by a wall is none).
const ENOUGH: usize = 160;

/// A tile of ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tile {
    /// where it is: how many tiles east, north and up
    pub key: [i32; 3],
    /// the walkable spot nearest its middle
    pub spot: Pos,
}

/// The tiles of `grid` that hold ground enough to be worth a walk.
pub fn tiles(grid: &Grid) -> Vec<Tile> {
    let mut found: BTreeMap<[i32; 3], (usize, f64, Pos)> = BTreeMap::new();
    for ((east, north), floors) in grid.places() {
        let (x, z) = ((f64::from(east) + 0.5) * CELL, (f64::from(north) + 0.5) * CELL);
        for &height in floors {
            let h = f64::from(height);
            let key = [(x / TILE).floor() as i32, (z / TILE).floor() as i32, (h / STOREY).floor() as i32];
            let middle = [(f64::from(key[0]) + 0.5) * TILE, h, (f64::from(key[1]) + 0.5) * TILE];
            // (A spot by a drop is walked to only where none away from one is.)
            let off = flat_distance([x, h, z], middle) + if grid.edgy(east, north) { TILE } else { 0.0 };
            let tile = found.entry(key).or_insert((0, f64::MAX, [x, h, z]));
            tile.0 += 1;
            if off < tile.1 || (off == tile.1 && (x, z) < (tile.2[0], tile.2[2])) {
                (tile.1, tile.2) = (off, [x, h, z]);
            }
        }
    }
    found.into_iter().filter(|(_, (cells, _, _))| *cells >= ENOUGH).map(|(key, (_, _, spot))| Tile { key, spot }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_stretch_of_ground_big_enough_is_a_tile_with_a_spot_on_it() {
        // A hall of 20 by 20 m on the ground, a deck over part of it at 10 m, and a sliver far off.
        let mut cells: Vec<(i32, i32, f32)> = Vec::new();
        for i in 0..40 {
            for j in 0..40 {
                cells.push((i, j, 0.0));
                if i < 20 {
                    cells.push((i, j, 10.0));
                }
            }
        }
        cells.push((400, 400, 0.0));
        let found = tiles(&Grid::of(cells));
        assert_eq!(found.iter().map(|t| t.key).collect::<Vec<_>>(), vec![[0, 0, 0], [0, 0, 1]], "{found:?}");
        assert!(flat_distance(found[0].spot, [10.0, 0.0, 10.0]) < 1.0, "the spot by the middle");
        assert!(found[1].spot[0] < 10.0, "on the deck");
    }
}
