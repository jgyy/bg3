//! What the explorer tells of the ground it cannot get to: a picture of the level's tiles by reach, and where the unreached
//! lie.

use std::collections::BTreeMap;

use super::{guide, LOG, TILE_SIDE};
use crate::bridge::osi::Pos;
use crate::log_info;
use crate::map::tiles::Tile;
use crate::play::Player;

/// How wide, in metres, an area is that the tiles no walk leads to are told by.
const AREA: f64 = 50.0;
/// How many such areas are told.
const MOST_AREAS: usize = 12;

/// Writes a picture of the level's tiles into the state folder (`screens/reach-<level>-<time>.txt`), a character to each: `.` seen,
/// `#` unseen with a walk to it, `x` unseen with none, ` ` no ground; north up, all floors laid over one another (what none leads
/// to shows over the rest). Where the party's walk gives out is read off it.
pub(super) fn picture(player: &Player, level: &str, open: &[Tile], walks: &[Option<f64>], from: Pos) {
    let Some(dir) = player.state_dir.as_ref().map(|d| d.join("screens")) else { return };
    let Some((_, all)) = player.story.explore.tiles.as_ref().filter(|(of, _)| of == level) else { return };
    // (A guide's places make no picture of tiles.)
    if all.first().is_some_and(|t| guide::guided(t.key)) {
        return;
    }
    let seen = player.story.explore.seen.get(level);
    let (mut lo, mut hi) = ([i32::MAX; 2], [i32::MIN; 2]);
    for t in all {
        lo = [lo[0].min(t.key[0]), lo[1].min(t.key[1])];
        hi = [hi[0].max(t.key[0]), hi[1].max(t.key[1])];
    }
    let mut rows = vec![vec![' '; (hi[0] - lo[0] + 1).max(0) as usize]; (hi[1] - lo[1] + 1).max(0) as usize];
    let rank = |c: char| match c {
        'x' => 3,
        '#' => 2,
        '.' => 1,
        _ => 0,
    };
    for t in all {
        let c = match open.iter().position(|o| o.key == t.key) {
            Some(i) if walks.get(i).copied().flatten().is_some() => '#',
            Some(_) => 'x',
            None if seen.is_some_and(|s| s.contains(&t.key)) => '.',
            None => 'x',
        };
        let cell = &mut rows[(hi[1] - t.key[1]) as usize][(t.key[0] - lo[0]) as usize];
        if rank(c) > rank(*cell) {
            *cell = c;
        }
    }
    let here = ((from[0] / TILE_SIDE).floor() as i32, (from[2] / TILE_SIDE).floor() as i32);
    if let Some(cell) = rows.get_mut((hi[1] - here.1).max(0) as usize).and_then(|r| r.get_mut((here.0 - lo[0]).max(0) as usize)) {
        *cell = '@';
    }
    let text: String = rows.iter().map(|r| r.iter().collect::<String>() + "\n").collect();
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let file = dir.join(format!("reach-{level}-{at}.txt"));
    let header = format!("{level}: one character a tile of {TILE_SIDE} m, west {} north {} (tile {} {}), '@' the party\n", lo[0], hi[1], lo[0], hi[1]);
    if std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&file, header + &text).is_ok() {
        log_info!(LOG, "the level's tiles by reach are written to {}", file.display());
    }
}

/// Where the tiles of `open` lie, in the log's words: the biggest areas (50 m squares, any floor) with the tiles each holds
/// and the spot of one of them.
pub(super) fn clusters(open: &[Tile]) -> String {
    let mut areas: BTreeMap<(i32, i32), (usize, Pos)> = BTreeMap::new();
    for tile in open {
        let area = areas.entry(((tile.spot[0] / AREA).floor() as i32, (tile.spot[2] / AREA).floor() as i32)).or_insert((0, tile.spot));
        area.0 += 1;
    }
    let mut areas: Vec<(usize, Pos)> = areas.into_values().collect();
    areas.sort_by_key(|a| std::cmp::Reverse(a.0));
    areas.iter().take(MOST_AREAS).map(|(n, at)| format!("{n} about [{:.0}, {:.0}, {:.0}]", at[0], at[1], at[2])).collect::<Vec<_>>().join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_no_walk_leads_to_is_told_by_the_area() {
        let open: Vec<Tile> =
            [(0, 0), (1, 0), (2, 0), (10, 10)].iter().map(|(east, north)| Tile { key: [*east, *north, 0], spot: [f64::from(*east) * 20.0 + 10.0, 0.0, f64::from(*north) * 20.0 + 10.0] }).collect();
        let told = clusters(&open);
        assert_eq!(told, "2 about [10, 0, 10]; 1 about [50, 0, 10]; 1 about [210, 0, 210]", "the bigger area first");
        assert_eq!(clusters(&[]), "");
    }
}
