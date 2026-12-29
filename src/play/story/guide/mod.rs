//! The places a guide sends a completionist to, level by level, in the order they are walked (one route through each level:
//! area after area with no coming back, minding what is gated and what is deadly): chests, people, quests, secrets, books, levers and ways in,
//! as bg3.wiki's location pages give them (gathered 2026-12-07; `actN.json` beside this file: east, north, kind, name and
//! area).
//! The coordinates are the in-game map's, which are the engine's east and north (checked against where the waypoints set
//! the party down). Where a level has them, exploring walks them and not every patch of ground.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use serde::Deserialize;

use crate::bridge::osi::Pos;
use crate::map::grid::{place_of, Grid, CELL};
use crate::map::tiles::Tile;

/// One place of a guide: east, north, what is there (a chest, a person, a way in ...), its name and its area.
#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Point(f64, f64, String, String, String);

/// The guides' files, by act: each a level's places by the level's name.
const FILES: [&str; 3] = [include_str!("act1.json"), include_str!("act2.json"), include_str!("act3.json")];
/// What is added to a place's metres to make the key of its spot, so that no key of a guide's is a tile's of the ground.
const APART: i32 = 100_000;
/// How far about a place ground is looked for, in metres (a chest stands on no ground of its own).
const ABOUT: f64 = 5.0;
/// How far apart in height two floors at one place are spots of their own, in metres.
const STOREY: f32 = 3.0;

/// The places of `level` in the guides.
fn points(level: &str) -> Vec<Point> {
    FILES.iter().filter_map(|text| serde_json::from_str::<BTreeMap<String, Vec<Point>>>(text).ok()).filter_map(|mut file| file.remove(level)).flatten().collect()
}

/// The ground nearest the place at `east`, `north` of the grid: where it stands and the heights of its floors there
/// (none where no ground lies about it).
pub(crate) fn ground(grid: &Grid, east: f64, north: f64) -> Option<(f64, f64, Vec<f32>)> {
    let (e, n) = place_of(east, north);
    let reach = (ABOUT / CELL).ceil() as i32;
    let mut nearest: Option<(i32, i32, i32)> = None;
    for de in -reach..=reach {
        for dn in -reach..=reach {
            let far = de * de + dn * dn;
            if far <= reach * reach && nearest.is_none_or(|(d, ..)| far < d) && !grid.floors(e + de, n + dn).is_empty() {
                nearest = Some((far, e + de, n + dn));
            }
        }
    }
    let (_, e, n) = nearest?;
    Some(((f64::from(e) + 0.5) * CELL, (f64::from(n) + 0.5) * CELL, grid.floors(e, n).to_vec()))
}

/// The spots of `level`'s guide on its ground: one for each floor a place has (none where the level has no guide). The
/// spots of one place share the first two numbers of their keys: seen one, seen the place.
pub(crate) fn spots(level: &str, grid: &Grid) -> Vec<Tile> {
    let mut found: BTreeMap<[i32; 3], Pos> = BTreeMap::new();
    for Point(east, north, ..) in points(level) {
        let Some((x, z, floors)) = ground(grid, east, north) else { continue };
        let mut last: Option<f32> = None;
        let mut floor = 0;
        for height in floors {
            if last.is_some_and(|below| height - below < STOREY) {
                continue;
            }
            last = Some(height);
            found.insert([east.round() as i32 + APART, north.round() as i32 + APART, floor], [x, f64::from(height), z]);
            floor += 1;
        }
    }
    found.into_iter().map(|(key, spot)| Tile { key, spot }).collect()
}

/// Whether a key is a guide spot's.
pub(crate) fn guided(key: [i32; 3]) -> bool {
    key[0] > APART / 2
}

/// The name of the guide's place a spot of `level` is for, with what is there.
pub(crate) fn name(level: &str, key: [i32; 3]) -> Option<String> {
    points(level).into_iter().find(|p| p.0.round() as i32 + APART == key[0] && p.1.round() as i32 + APART == key[1]).map(|Point(_, _, kind, name, _)| format!("{name} ({kind})"))
}

/// Whether the guide's place of `level` that a spot with this `key` stands for is a mere way in: nothing is had there, and what it leads into has places of its own.
pub(crate) fn a_way_in(level: &str, key: [i32; 3]) -> bool {
    /// The ways in, by level, by the first two numbers of their spots' keys.
    static WAYS_IN: OnceLock<BTreeMap<String, BTreeSet<(i32, i32)>>> = OnceLock::new();
    WAYS_IN.get_or_init(|| of_kinds(&["entrance"])).get(level).is_some_and(|spots| spots.contains(&(key[0], key[1])))
}

/// Whether the guide's place of `level` that a spot with this `key` stands for is a chest: nothing is seen there but what the chest holds.
pub(crate) fn a_chest(level: &str, key: [i32; 3]) -> bool {
    /// The chests, by level, by the first two numbers of their spots' keys.
    static CHESTS: OnceLock<BTreeMap<String, BTreeSet<(i32, i32)>>> = OnceLock::new();
    CHESTS.get_or_init(|| of_kinds(&["chest"])).get(level).is_some_and(|spots| spots.contains(&(key[0], key[1])))
}

/// Whether the guide's place of `level` that a spot with this `key` stands for is a way in, somebody or a fight: with the ground about it seen there is nothing to come for but what the story
/// and the hunts have in hand themselves.
pub(crate) fn nothing_to_see(level: &str, key: [i32; 3]) -> bool {
    /// Such places, by level, by the first two numbers of their spots' keys.
    static NOTHING: OnceLock<BTreeMap<String, BTreeSet<(i32, i32)>>> = OnceLock::new();
    NOTHING.get_or_init(|| of_kinds(&["entrance", "npc", "fight"])).get(level).is_some_and(|spots| spots.contains(&(key[0], key[1])))
}

/// Whether the guide's place of `level` that a spot with this `key` stands for is a quest's: its steps go there themselves.
pub(crate) fn a_quest_s(level: &str, key: [i32; 3]) -> bool {
    /// The quests' places, by level, by the first two numbers of their spots' keys.
    static QUESTS: OnceLock<BTreeMap<String, BTreeSet<(i32, i32)>>> = OnceLock::new();
    QUESTS.get_or_init(|| of_kinds(&["quest"])).get(level).is_some_and(|spots| spots.contains(&(key[0], key[1])))
}

/// Whether the guide's place of `level` that a spot with this `key` stands for is a secret or a lever: it is looked for close by.
pub(crate) fn hidden(level: &str, key: [i32; 3]) -> bool {
    /// The secrets and levers, by level, by the first two numbers of their spots' keys.
    static HIDDEN: OnceLock<BTreeMap<String, BTreeSet<(i32, i32)>>> = OnceLock::new();
    HIDDEN.get_or_init(|| of_kinds(&["secret", "lever"])).get(level).is_some_and(|spots| spots.contains(&(key[0], key[1])))
}

/// The guides' places of `kinds`, by level, by the first two numbers of their spots' keys.
fn of_kinds(kinds: &[&str]) -> BTreeMap<String, BTreeSet<(i32, i32)>> {
    let mut by_level: BTreeMap<String, BTreeSet<(i32, i32)>> = BTreeMap::new();
    for text in FILES {
        let Ok(file) = serde_json::from_str::<BTreeMap<String, Vec<Point>>>(text) else { continue };
        for (level, points) in file {
            let found = points.into_iter().filter(|Point(_, _, kind, ..)| kinds.contains(&kind.as_str()));
            by_level.entry(level).or_default().extend(found.map(|Point(east, north, ..)| (east.round() as i32 + APART, north.round() as i32 + APART)));
        }
    }
    by_level
}

/// Where on the route through `level` each of its places comes, by the first two numbers of its spots' keys.
pub(crate) fn route(level: &str) -> BTreeMap<(i32, i32), usize> {
    let mut route = BTreeMap::new();
    for (at, Point(east, north, ..)) in points(level).into_iter().enumerate() {
        route.entry((east.round() as i32 + APART, north.round() as i32 + APART)).or_insert(at);
    }
    route
}

/// The area of each of `level`'s places, by the first two numbers of its spots' keys: a tour finishes one before the next.
pub(crate) fn areas(level: &str) -> BTreeMap<(i32, i32), String> {
    points(level).into_iter().map(|Point(east, north, _, _, area)| ((east.round() as i32 + APART, north.round() as i32 + APART), area)).collect()
}

/// The kinds of a guide's places that pay in experience: a quest, a fight, a person to talk to, a secret, a lever (a puzzle). A chest, a thing lying about and a book do
/// not, and a way in is only a way.
const PAYING: [&str; 5] = ["quest", "fight", "npc", "secret", "lever"];

/// Whether the guide's place of `level` that a spot with this `key` stands for pays in experience (see [`PAYING`]); false for ground, which is no place of the guide's.
pub(crate) fn pays(level: &str, key: [i32; 3]) -> bool {
    /// The places that pay, by level, by the first two numbers of their spots' keys.
    static PAYING_PLACES: OnceLock<BTreeMap<String, BTreeSet<(i32, i32)>>> = OnceLock::new();
    let places = PAYING_PLACES.get_or_init(|| of_kinds(&PAYING));
    places.get(level).is_some_and(|set| set.contains(&(key[0], key[1])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_quest_a_fight_a_person_a_secret_or_a_lever_pays_in_experience() {
        // (Of the Mountain Pass: Blue Jay and nest (quest), the Blue Jay's stash (chest), the cable car wheel (lever), a waypoint (entrance), the broken effigy (loot).)
        let key = |east: i32, north: i32| [east + APART, north + APART, 0];
        assert!(pays("CRE_Main_A", key(-59, -19)) && pays("CRE_Main_A", key(-44, -74)));
        assert!(!pays("CRE_Main_A", key(-6, -29)) && !pays("CRE_Main_A", key(-63, -147)) && !pays("CRE_Main_A", key(-17, 23)));
        assert!(!pays("CRE_Main_A", [-22, -19, 1]), "ground is no place of the guide's");
        assert!(!pays("NO_SUCH_LEVEL", key(-59, -19)));
    }

    #[test]
    fn every_guide_file_is_read_and_each_act_has_its_places() {
        for file in FILES {
            assert!(serde_json::from_str::<BTreeMap<String, Vec<Point>>>(file).is_ok());
        }
        for level in ["WLD_Main_A", "CRE_Main_A", "SCL_Main_A", "BGO_Main_A", "CTY_Main_A"] {
            assert!(points(level).len() > 50, "{level}: {}", points(level).len());
        }
        assert!(points("TUT_Avernus_C").is_empty(), "the ship is touched all over instead");
        assert!(points("WLD_Main_A").iter().any(|p| p.3.contains("Blighted Village") && (p.0 - 34.0).abs() < 2.0 && (p.1 - 394.0).abs() < 2.0), "its waypoint");
    }

    #[test]
    fn a_place_s_spots_are_its_floors_near_it() {
        let mut cells: Vec<(i32, i32, f32)> = (0..20).flat_map(|e| (0..20).map(move |n| (e, n, 2.0))).collect();
        cells.extend((0..20).flat_map(|e| (0..20).map(move |n| (e, n, 9.0))));
        let grid = Grid::of(cells);
        let (x, z, floors) = ground(&grid, 3.0, 3.0).unwrap();
        assert!((x - 3.25).abs() < 0.3 && (z - 3.25).abs() < 0.3 && floors == vec![2.0, 9.0]);
        let (x, _, _) = ground(&grid, 13.0, 3.0).unwrap();
        assert!(x < 10.0, "the nearest ground to a place off it");
        assert!(ground(&grid, 40.0, 40.0).is_none(), "none about it");
        assert!(guided([APART + 5, APART - 3, 0]) && !guided([-22, -19, 1]));
    }
}
