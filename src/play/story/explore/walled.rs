//! The ground of a level no walk could ever come to, which is no ground left to explore: looked for once a level, in the background,
//! from each of the level's waypoints by every way the chart knows (doors locked or not, every gap a bridge may span, the longest
//! jump), nothing refused or kept off. (The Mountain Pass was "left" with 89 places of it and a walk to none, and the Underdark's lake
//! raft, stood on only on the boat's ride, was "no way into" all evening, a waypoint by it travelled to again and again, 2026-12-18.)

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use super::{guide, Explorer, GUIDE_SEEN, HIDDEN_SEEN, LOG, SEEN, SEEN_HEIGHT, SHIP_SEEN};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::map::grid::Grid;
use crate::map::route::{costs, Avoid, Link, MAX_JUMP};
use crate::map::tiles::Tile;
use crate::play::Player;

/// How near a start the floor a walk from it begins on lies, for a start to be one a walk from another came to.
const ON_IT: f64 = 1.0;

/// What of a level no walk could ever come to: its tiles, by key and by spot (the bits of each of its spot's numbers).
#[derive(Debug, Default)]
pub(super) struct Walls {
    /// the tiles' keys
    keys: BTreeSet<[i32; 3]>,
    /// the tiles' spots
    spots: BTreeSet<[u64; 3]>,
}

impl Walls {
    /// Whether the tile `key` is walled off.
    pub(super) fn has(&self, key: &[i32; 3]) -> bool {
        self.keys.contains(key)
    }

    /// Whether the tile whose spot is `spot` is walled off.
    pub(super) fn has_spot(&self, spot: Pos) -> bool {
        self.spots.contains(&spot.map(f64::to_bits))
    }
}

/// What is found walled off on a level, as it is looked for in the background: the level, and the walls once found.
pub(super) type Walled = Option<(String, Arc<OnceLock<Walls>>)>;

impl Explorer {
    /// What of `level` no walk could ever come to, once it is found.
    pub(super) fn walls(&self, level: &str) -> Option<&Walls> {
        self.walled.as_ref().filter(|(of, _)| of == level).and_then(|(_, found)| found.get())
    }
}

/// How near a tile the party has been to have seen it, across and up or down: a guide's secret or lever from nearer than plain ground, and on the ship, where everything is
/// touched, everything from nearer still.
pub(super) fn sight(level: &str, tile: &Tile, ship: bool) -> (f64, f64) {
    // (Every other place of a guide's is seen as the ground about it is: who stood there was met, what was fought is dead, and a chest or a mound that holds something still is a stop of
    // its own. Seen from 8 m alone, 31 of 57 stops of a tour brought nothing, 3.7 km of walks back to people met and bodies searched: "i still seeing it revisiting back old places", the
    // user, 2026-12-29.)
    if ship {
        if guide::guided(tile.key) {
            GUIDE_SEEN
        } else {
            SHIP_SEEN
        }
    } else if guide::hidden(level, tile.key) {
        HIDDEN_SEEN
    } else {
        (SEEN, SEEN_HEIGHT)
    }
}

/// Starts looking for what of `level` (the level `who` stands on, at `from`, with its tiles taken up) no walk could ever come to,
/// once a level and run: the chart's ways grow as the code does, and what is walled off today is not for good.
pub(super) fn look_for(player: &mut Player, who: &str, level: &str, from: Pos) -> Result<(), BridgeError> {
    if player.story.explore.walled.as_ref().is_some_and(|(of, _)| of == level) {
        return Ok(());
    }
    let explore = &player.story.explore;
    let Some((_, all)) = explore.tiles.as_ref().filter(|(of, _)| of == level) else { return Ok(()) };
    let seen = explore.seen.get(level);
    let ship = super::super::loot::touch::everything_on(level);
    let wanted: Vec<(Tile, (f64, f64))> = all
        .iter()
        .filter(|t| !seen.is_some_and(|s| s.contains(&t.key)))
        .map(|t| (*t, if guide::guided(t.key) && !guide::a_way_in(level, t.key) { GUIDE_SEEN } else { sight(level, t, ship) }))
        .collect();
    let Some((map, links)) = crate::play::story::chart::every_way(player, who)? else { return Ok(()) };
    let ids: Vec<String> = map.objects.iter().filter(|o| o.name.to_lowercase().contains("waypoint")).map(|o| o.id()).collect();
    let at = player.bridge.positions(&ids.iter().map(String::as_str).collect::<Vec<_>>())?;
    let starts: Vec<Pos> = std::iter::once(from).chain(at.into_iter().flatten()).collect();
    let found = Arc::new(OnceLock::new());
    player.story.explore.walled = Some((level.to_string(), found.clone()));
    let level = level.to_string();
    std::thread::spawn(move || {
        let walls = walled_off(&map.grid, &links, &starts, &wanted);
        log_info!(
            LOG,
            "{level}: {} of the {} spots not seen yet lie where no walk could ever come to (from the {} waypoints and the host, by every way the map knows): none of them is left to explore",
            walls.keys.len(),
            wanted.len(),
            starts.len() - 1
        );
        let off: Vec<Tile> = wanted.iter().map(|(tile, _)| *tile).filter(|tile| walls.has(&tile.key)).collect();
        if !off.is_empty() {
            log_info!(LOG, "{level}: walled off: {}", super::report::clusters(&off));
        }
        // (Set once: the level is looked at once a run.)
        let _ = found.set(walls);
    });
    Ok(())
}

/// Of the tiles `wanted` (each with its [`sight`]), those near which no floor of `grid` lies that a walk from one of `starts` comes
/// to, by `links` and the longest jump, nothing avoided.
fn walled_off(grid: &Grid, links: &[Link], starts: &[Pos], wanted: &[(Tile, (f64, f64))]) -> Walls {
    let mut reached = vec![false; grid.len()];
    for start in starts {
        // (A start a walk from another came to adds nothing: whatever a walk from it comes to, the other's did.)
        if grid.nearest(*start, ON_IT).is_some_and(|n| reached[grid.number(n)]) {
            continue;
        }
        let Some(walk) = costs(grid, *start, links, Avoid::default(), MAX_JUMP) else { continue };
        for ((east, north), floors) in grid.places() {
            for k in 0..floors.len() {
                let node = (east, north, k as u8);
                if walk.get(grid, node).is_some() {
                    reached[grid.number(node)] = true;
                }
            }
        }
    }
    let mut walls = Walls::default();
    for (tile, (across, up)) in wanted {
        let near = |n| {
            let p = grid.position(n);
            reached[grid.number(n)] && flat_distance(p, tile.spot) <= *across && (p[1] - tile.spot[1]).abs() <= *up
        };
        if grid.nearest_of(tile.spot, across.hypot(*up), near).is_none() {
            walls.keys.insert(tile.key);
            walls.spots.insert(tile.spot.map(f64::to_bits));
        }
    }
    walls
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_is_walled_off_by_its_bits_and_its_key_alike() {
        let spot = [1.25, 2.5, -3.75];
        let mut walls = Walls::default();
        walls.keys.insert([0, -1, 0]);
        walls.spots.insert(spot.map(f64::to_bits));
        assert!(walls.has(&[0, -1, 0]) && walls.has_spot(spot));
        assert!(!walls.has(&[0, 0, 0]) && !walls.has_spot([1.25, 2.5, -3.5]));
    }

    #[test]
    fn a_guide_s_secret_is_seen_from_nearer_than_plain_ground() {
        let ground = Tile { key: [1, 1, 0], spot: [0.0; 3] };
        assert_eq!(sight("CTY_Main_A", &ground, false), (SEEN, SEEN_HEIGHT));
        assert_eq!(sight("CTY_Main_A", &ground, true), SHIP_SEEN);
        // (Of the Mountain Pass: the cable car's wheel, a lever, and the broken effigy, a thing lying about.)
        let place = |east: i32, north: i32| Tile { key: [east + 100_000, north + 100_000, 0], spot: [0.0; 3] };
        assert_eq!(sight("CRE_Main_A", &place(-44, -74), false), HIDDEN_SEEN);
        assert_eq!(sight("CRE_Main_A", &place(-17, 23), false), (SEEN, SEEN_HEIGHT), "what it has is a stop of its own");
    }
}
