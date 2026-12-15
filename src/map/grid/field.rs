//! Tables over a level's places (its cells, by how many lie east and north), in flat memory.
//!
//! A level is some half a million cells scattered over ten million places, and a search for a way looks up tens of
//! millions of them: each a walk through a hash table, it took more than a second a way, the party standing meanwhile.
//! So the places are kept in blocks of 64 by 64, the blocks that hold anything one after another, and a look-up is two
//! reads of an array.

/// How many bits of a coordinate tell the place within its block.
const BITS: i32 = 6;
/// How many places a block is wide.
const SIDE: i32 = 1 << BITS;
/// How many places a block holds.
const BLOCK: usize = (SIDE * SIDE) as usize;
/// How many blocks of room are left on every side when a table grows.
const ROOM: i32 = 4;

/// A value for every place of a level: the type's default where none was set.
#[derive(Debug, Clone)]
pub(super) struct Field<T> {
    /// the first block the table reaches to, east and north
    corner: (i32, i32),
    /// how many blocks it reaches, east and north
    size: (i32, i32),
    /// which block of `cells` each block of the level is (0: one nothing was set in)
    blocks: Vec<u32>,
    /// the blocks' values, block after block; the first block is the one of defaults
    cells: Vec<T>,
}

impl<T: Copy + Default> Default for Field<T> {
    fn default() -> Self {
        Field { corner: (0, 0), size: (0, 0), blocks: Vec::new(), cells: vec![T::default(); BLOCK] }
    }
}

impl<T: Copy + Default> Field<T> {
    /// Where a place is within its block.
    #[inline(always)]
    fn within(east: i32, north: i32) -> usize {
        (((east & (SIDE - 1)) << BITS) | (north & (SIDE - 1))) as usize
    }

    /// Which of `blocks` a place is in, if the table reaches there.
    #[inline(always)]
    fn block(&self, east: i32, north: i32) -> Option<usize> {
        let (be, bn) = ((east >> BITS) - self.corner.0, (north >> BITS) - self.corner.1);
        (be >= 0 && bn >= 0 && be < self.size.0 && bn < self.size.1).then_some((be * self.size.1 + bn) as usize)
    }

    /// The value of a place.
    #[inline(always)]
    pub(super) fn get(&self, east: i32, north: i32) -> T {
        match self.block(east, north) {
            Some(b) => self.cells[self.blocks[b] as usize * BLOCK + Self::within(east, north)],
            None => T::default(),
        }
    }

    /// The value of a place, to be changed.
    pub(super) fn at(&mut self, east: i32, north: i32) -> &mut T {
        let b = match self.block(east, north) {
            Some(b) => b,
            None => {
                self.grow(east >> BITS, north >> BITS);
                self.block(east, north).unwrap_or_default()
            }
        };
        if self.blocks[b] == 0 {
            self.blocks[b] = (self.cells.len() / BLOCK) as u32;
            self.cells.resize(self.cells.len() + BLOCK, T::default());
        }
        &mut self.cells[self.blocks[b] as usize * BLOCK + Self::within(east, north)]
    }

    /// Has the table reach the block (`be`, `bn`), with room around it.
    fn grow(&mut self, be: i32, bn: i32) {
        let (first, last) = if self.blocks.is_empty() {
            ((be, bn), (be, bn))
        } else {
            let end = (self.corner.0 + self.size.0 - 1, self.corner.1 + self.size.1 - 1);
            ((self.corner.0.min(be), self.corner.1.min(bn)), (end.0.max(be), end.1.max(bn)))
        };
        let corner = (first.0 - ROOM, first.1 - ROOM);
        let size = (last.0 + ROOM - corner.0 + 1, last.1 + ROOM - corner.1 + 1);
        let mut blocks = vec![0; (size.0 * size.1) as usize];
        for e in 0..self.size.0 {
            for n in 0..self.size.1 {
                let to = (self.corner.0 + e - corner.0) * size.1 + (self.corner.1 + n - corner.1);
                blocks[to as usize] = self.blocks[(e * self.size.1 + n) as usize];
            }
        }
        (self.corner, self.size, self.blocks) = (corner, size, blocks);
    }

    /// Every place of the blocks something was set in, from west to east and from south to north within a block, with its value.
    pub(super) fn iter(&self) -> impl Iterator<Item = ((i32, i32), T)> + '_ {
        self.blocks.iter().enumerate().filter(|(_, at)| **at != 0).flat_map(move |(b, at)| {
            let (be, bn) = (self.corner.0 + b as i32 / self.size.1, self.corner.1 + b as i32 % self.size.1);
            let cells = &self.cells[*at as usize * BLOCK..(*at as usize + 1) * BLOCK];
            cells.iter().enumerate().map(move |(k, v)| (((be << BITS) + k as i32 / SIDE, (bn << BITS) + k as i32 % SIDE), *v))
        })
    }
}

/// Heights by place: none, one or several at each.
#[derive(Debug, Clone, Default)]
pub(super) struct Piles {
    /// where each place's heights start in `heights`, and how many they are
    at: Field<(u32, u8)>,
    /// the heights, a place's one after another
    heights: Vec<f32>,
}

impl Piles {
    /// The heights of a place, in the order they were put there.
    #[inline(always)]
    pub(super) fn of(&self, east: i32, north: i32) -> &[f32] {
        let (start, count) = self.at.get(east, north);
        &self.heights[start as usize..start as usize + usize::from(count)]
    }

    /// The number of a place's first height: no two heights have the same, and all lie under [`Piles::len`].
    #[inline(always)]
    pub(super) fn first(&self, east: i32, north: i32) -> u32 {
        self.at.get(east, north).0
    }

    /// Puts one more height at a place (the 256th and later ones are left out: no place of a level has as many).
    pub(super) fn push(&mut self, east: i32, north: i32, y: f32) {
        let end = self.heights.len() as u32;
        let (start, count) = self.at.at(east, north);
        if *count == u8::MAX {
            return;
        }
        // (A place's heights lie together: those put there before others' are moved to the end.)
        let moved = (*count > 0 && *start + u32::from(*count) != end).then_some(*start as usize..*start as usize + usize::from(*count));
        if *count == 0 || moved.is_some() {
            *start = end;
        }
        *count += 1;
        if let Some(before) = moved {
            self.heights.extend_from_within(before);
        }
        self.heights.push(y);
    }

    /// One more than the greatest number a height has.
    pub(super) fn len(&self) -> usize {
        self.heights.len()
    }

    /// Every place with a height, and its heights.
    pub(super) fn iter(&self) -> impl Iterator<Item = ((i32, i32), &[f32])> {
        self.at.iter().filter(|(_, (_, count))| *count > 0).map(move |(place, (start, count))| (place, &self.heights[start as usize..start as usize + usize::from(count)]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_keeps_its_value_however_far_the_table_grows() {
        let mut field: Field<u32> = Field::default();
        let places = [(0, 0), (-1, -1), (63, 64), (-5000, 7000), (12_000, -9_000), (64, 63)];
        for (k, (east, north)) in places.iter().enumerate() {
            *field.at(*east, *north) = k as u32 + 1;
        }
        for (k, (east, north)) in places.iter().enumerate() {
            assert_eq!(field.get(*east, *north), k as u32 + 1);
        }
        assert_eq!(field.get(1, 0), 0, "nothing was set there");
        assert_eq!(field.get(900_000, -900_000), 0, "nor beyond the table");
        let mut told: Vec<((i32, i32), u32)> = field.iter().filter(|(_, v)| *v != 0).collect();
        told.sort_by_key(|(_, v)| *v);
        assert_eq!(told.iter().map(|(place, _)| *place).collect::<Vec<_>>(), places);
    }

    #[test]
    fn a_place_s_heights_lie_together_in_the_order_they_came() {
        let mut piles = Piles::default();
        piles.push(3, 4, 1.0);
        piles.push(3, 5, 9.0);
        piles.push(3, 4, 2.0);
        piles.push(3, 4, 3.0);
        assert_eq!(piles.of(3, 4), [1.0, 2.0, 3.0]);
        assert_eq!(piles.of(3, 5), [9.0]);
        assert!(piles.of(3, 6).is_empty());
        assert_ne!(piles.first(3, 4), piles.first(3, 5), "each has numbers of its own");
        assert_eq!(piles.iter().count(), 2);
    }
}
