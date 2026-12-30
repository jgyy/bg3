//! What the bot knows of a level before walking it, read from the game's own files as a player reads the map: the
//! ground a character can walk on ([`grid`]), the level's objects ([`objects`]: its doors and ladders are among
//! them), how hard their locks and traps are ([`classes`]), the spaces its story kills in and the areas it gives a level of their own ([`zones`]) and the way across it ([`route`]); and its rules' data ([`stats`]: armours, spells). The files are in the game's
//! packages ([`pak`]).

pub mod barrier;
pub mod classes;
pub mod falls;
pub mod grid;
pub mod objects;
pub mod pak;
pub mod route;
pub mod stats;
pub mod tiles;
pub mod zones;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::logging::Logger;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.map");

/// The mods a level's files are in, the one whose files count first (it is loaded last).
const MODS: [&str; 3] = ["GustavX", "GustavDev", "Gustav"];

/// Why a level's map could not be read.
#[derive(Debug, thiserror::Error)]
pub enum MapError {
    /// No package holds the level's grid.
    #[error("no package in {0} holds the ground of level {1}")]
    NoGrid(PathBuf, String),
    /// A package could not be read.
    #[error(transparent)]
    Pak(#[from] pak::PakError),
    /// The grid is not what this reads.
    #[error("the ground of level {0}: {1}")]
    Grid(String, String),
}

/// A level's map.
#[derive(Debug, Default)]
pub struct LevelMap {
    /// its walkable ground
    pub grid: grid::Grid,
    /// its objects
    pub objects: Vec<objects::Object>,
    /// the doors and gates the story names, of any level (see [`objects::story_doors`])
    pub story_doors: Vec<String>,
    /// where its triggers stand, by GUID (the spots a door that leads elsewhere sets its user down at, many of them)
    pub spots: HashMap<String, crate::bridge::osi::Pos>,
    /// its guarded ground (see [`zones::guarded`])
    pub guarded: Vec<(String, [f64; 6])>,
    /// where creatures lie in wait for the party to step near (see [`zones::lurking`]): each place and how far about it
    pub lurks: Vec<(crate::bridge::osi::Pos, f64)>,
    /// the things and the creatures (name and id) of each of the sub-levels it is built from, as their files have them
    pub parts: Vec<Vec<String>>,
    /// the ids of the places sub-levels are set in: what stands in some of them goes by another id for it (see `bridge::renamed`)
    pub places: Vec<String>,
}

/// Reads the map of `level` from the packages of the game in `game_dir`.
pub fn load(game_dir: &Path, level: &str) -> Result<LevelMap, MapError> {
    let data = pak::data_dir(game_dir);
    let paks = pak::packages(&data);
    // The grid: of the package of the highest priority that has one, and there of the mod that counts first.
    let mut ground: Option<((u8, usize), &pak::Pak, &pak::Entry)> = None;
    let mut items: Vec<objects::Object> = Vec::new();
    let mut deadly: Vec<zones::Zone> = Vec::new();
    let mut story_doors = std::collections::BTreeSet::new();
    let mut spots: HashMap<String, crate::bridge::osi::Pos> = HashMap::new();
    let mut guarded: Vec<(String, zones::Zone)> = Vec::new();
    let mut lurks: Vec<(crate::bridge::osi::Pos, f64)> = Vec::new();
    let mut parted: std::collections::BTreeMap<&str, Vec<String>> = std::collections::BTreeMap::new();
    let mut places: Vec<String> = Vec::new();
    for pak in &paks {
        for entry in pak.entries.iter().filter(|e| e.name.contains("/Story/RawFiles/Goals/") && e.name.ends_with(".txt")) {
            match pak.read(entry) {
                Ok(bytes) => story_doors.extend(objects::story_doors(&String::from_utf8_lossy(&bytes))),
                Err(e) => log_warning!(LOG, "the story script {}: {e}", entry.name),
            }
        }
        for (rank, name) in MODS.iter().rev().enumerate() {
            if let Some(entry) = pak.find(&format!("Mods/{name}/Levels/{level}/Ai/aigrid.data")) {
                if ground.as_ref().is_none_or(|(best, _, _)| (pak.priority, rank) > *best) {
                    ground = Some(((pak.priority, rank), pak, entry));
                }
            }
            // The objects: every mod's and every package's, each object once; those of the region's own files and of the
            // sub-levels it is built from.
            let own = ["Levels", "Globals"].map(|kind| format!("Mods/{name}/{kind}/{level}/Items/_merged.lsf"));
            let parts = objects::parts_of(level).iter().map(|part| (Some(*part), format!("Mods/{name}/Levels/{part}/Items/_merged.lsf")));
            for (part, path) in own.into_iter().map(|path| (None, path)).chain(parts) {
                let Some(entry) = pak.find(&path) else { continue };
                match pak.read(entry).map_err(|e| e.to_string()).and_then(|bytes| objects::parse(&bytes)) {
                    Ok(found) => {
                        if let Some(part) = part {
                            parted.entry(part).or_default().extend(found.iter().map(objects::Object::id));
                        }
                        items.extend(found);
                    }
                    Err(e) => log_warning!(LOG, "the objects of {level} in {}: {e}", entry.name),
                }
            }
            for part in objects::parts_of(level) {
                let Some(entry) = pak.find(&format!("Mods/{name}/Levels/{part}/Characters/_merged.lsf")) else { continue };
                match pak.read(entry).map_err(|e| e.to_string()).and_then(|bytes| objects::parse(&bytes)) {
                    Ok(found) => parted.entry(part).or_default().extend(found.iter().map(objects::Object::id)),
                    Err(e) => log_warning!(LOG, "the creatures of {level} in {}: {e}", entry.name),
                }
            }
            if let Some(entry) = pak.find(&format!("Mods/{name}/Levels/{level}/LevelTemplates/_merged.lsf")) {
                match pak.read(entry).map_err(|e| e.to_string()).and_then(|bytes| objects::places(&bytes)) {
                    Ok(found) => places.extend(found),
                    Err(e) => log_warning!(LOG, "the sub-levels of {level} in {}: {e}", entry.name),
                }
            }
            // The deadly spaces: every mod's and every package's.
            if let Some(entry) = pak.find(&format!("Mods/{name}/Levels/{level}/Triggers/_merged.lsf")) {
                match pak.read(entry).map_err(|e| e.to_string()) {
                    Ok(bytes) => {
                        match zones::parse(&bytes) {
                            Ok(found) => deadly.extend(found),
                            Err(e) => log_warning!(LOG, "the triggers of {level} in {}: {e}", entry.name),
                        }
                        match zones::guarded(&bytes) {
                            Ok(found) => guarded.extend(found),
                            Err(e) => log_warning!(LOG, "the guarded ground of {level} in {}: {e}", entry.name),
                        }
                        match zones::spots(&bytes) {
                            Ok(found) => spots.extend(found),
                            Err(e) => log_warning!(LOG, "the trigger spots of {level} in {}: {e}", entry.name),
                        }
                        match zones::lurking(&bytes) {
                            Ok(found) => lurks.extend(found),
                            Err(e) => log_warning!(LOG, "the lurking places of {level} in {}: {e}", entry.name),
                        }
                    }
                    Err(e) => log_warning!(LOG, "the triggers of {level} in {}: {e}", entry.name),
                }
            }
        }
    }
    let (_, pak, entry) = ground.ok_or_else(|| MapError::NoGrid(data.clone(), level.to_string()))?;
    let mut grid = grid::Grid::parse(&pak.read(entry)?).map_err(|e| MapError::Grid(level.to_string(), e))?;
    deadly.extend(zones::by_hand(level));
    deadly.dedup();
    let (zones, ground) = (deadly.len(), grid.len());
    grid.doom(deadly);
    grid.guard(guarded.iter().map(|(_, zone)| zone.clone()));
    let guarded = guarded.into_iter().map(|(name, zone)| (name, zone.boxed())).collect();
    if zones > 0 {
        log_info!(LOG, "{level}: {zones} deadly spaces take {} m2 of ground off the map", (ground - grid.len()) / 4);
    }
    items.sort_by(|a, b| a.guid.cmp(&b.guid));
    items.dedup_by(|a, b| a.guid == b.guid);
    lurks.dedup_by(|a, b| a.0 == b.0);
    places.sort();
    places.dedup();
    Ok(LevelMap { grid, objects: items, story_doors: story_doors.into_iter().collect(), spots, guarded, lurks, parts: parted.into_values().collect(), places })
}

/// A part of a land with a level of its own (see [`zones::Bounds`]), with what the game's table says of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    /// the game's level (the land) it lies in
    pub land: String,
    /// its trigger's name (`WYR_Farm`)
    pub name: String,
    /// the name of its entry in the game's table (`WYR_WyrmsCrossing`)
    pub listed: String,
    /// the level the table gives it
    pub level: i64,
    /// the space it takes up
    pub zone: zones::Zone,
}

impl Area {
    /// Whether the spot `at` lies inside.
    pub fn holds(&self, at: crate::bridge::osi::Pos) -> bool {
        at[1] >= self.zone.low && at[1] <= self.zone.high && self.zone.over(at[0], at[2])
    }

    /// The level the spot `at` inside asks for: the area's, but for the ground its foes do not come to ([`ASKS_NO_MORE`]).
    pub fn level_at(&self, at: crate::bridge::osi::Pos) -> i64 {
        let [x, _, z] = at;
        let spared = ASKS_NO_MORE.iter().find(|(name, _, [west, south, east, north])| *name == self.listed && x >= *west && x <= *east && z >= *south && z <= *north);
        spared.map_or(self.level, |(_, level, _)| self.level.min(*level))
    }
}

/// Reads every area with a level of its own, of every land, from the packages of the game in `game_dir`: the game's
/// table of area levels (each mod's, the mod that counts first last) and the triggers that name its entries (each land's,
/// of the package and the mod that count).
pub fn areas(game_dir: &Path) -> Vec<Area> {
    let paks = pak::packages(&pak::data_dir(game_dir));
    let rank = |name: &str| MODS.iter().rev().position(|m| *m == name);
    let mut tables: Vec<((u8, usize), Vec<zones::Entry>)> = Vec::new();
    let mut bounds: HashMap<(String, String), ((u8, usize), zones::Bounds)> = HashMap::new();
    for pak in &paks {
        for entry in &pak.entries {
            let parts: Vec<&str> = entry.name.split('/').collect();
            match parts[..] {
                ["Public", name, "Levelmaps", "AreaLevelOverrides.lsx"] => {
                    let Some(rank) = rank(name) else { continue };
                    match pak.read(entry) {
                        Ok(bytes) => tables.push(((pak.priority, rank), zones::levels(&String::from_utf8_lossy(&bytes)))),
                        Err(e) => log_warning!(LOG, "the table of area levels in {}: {e}", entry.name),
                    }
                }
                ["Mods", name, "Levels", land, "Triggers", "_merged.lsf"] => {
                    let Some(rank) = rank(name) else { continue };
                    match pak.read(entry).map_err(|e| e.to_string()).and_then(|bytes| zones::areas(&bytes)) {
                        Ok(found) => {
                            for area in found {
                                let key = (land.to_string(), area.name.clone());
                                if bounds.get(&key).is_none_or(|(best, _)| (pak.priority, rank) > *best) {
                                    bounds.insert(key, ((pak.priority, rank), area));
                                }
                            }
                        }
                        Err(e) => log_warning!(LOG, "the areas of {land} in {}: {e}", entry.name),
                    }
                }
                _ => {}
            }
        }
    }
    tables.sort_by_key(|(order, _)| *order);
    let table: HashMap<String, zones::Entry> = tables.into_iter().flat_map(|(_, entries)| entries).map(|e| (e.uuid.clone(), e)).collect();
    let mut found: Vec<Area> =
        bounds.into_iter().filter_map(|((land, name), (_, area))| table.get(&area.of).map(|entry| Area { land, name, listed: entry.name.clone(), level: entry.level, zone: area.zone })).collect();
    found.sort_by(|a, b| (&a.land, &a.name).cmp(&(&b.land, &b.name)));
    found
}

/// The areas whose foes ask more of the party than the game's table tells, by their entries there, and the level they are entered at: the Whispering Depths, where the phase
/// spiders' matriarch and her brood wait, stand in the table at 3 like the village above them. (A party of level 3 met twelve of them there, half of it down by the sixth
/// round, 2026-12-23.)
const ASK_MORE: [(&str, i64); 1] = [("FOR_Bottomless", 5)];

/// The ground of those areas that their foes do not come to, by the area's entry, with the level the table gives it and its corners (west, south, east, north): the Blighted Village
/// smith's forge cellar, walled off from the spiders. (The infernal iron in it is Karlach's heart, and waited with the spiders for level 5, 2026-12-23.)
const ASKS_NO_MORE: [(&str, i64, [f64; 4]); 1] = [("FOR_Bottomless", 3, [-450.0, -415.0, -420.0, -355.0])];

/// Whether the area is one that asks more than the game's table tells ([`ASK_MORE`]): it waits for its level though the party has been in it.
pub fn asks_more(area: &Area) -> bool {
    ASK_MORE.iter().any(|(name, _)| *name == area.listed)
}

/// The maps read so far, by level: each is read once, when the party first walks the level.
#[derive(Debug, Clone, Default)]
pub struct Maps {
    /// the game's folder (None: no maps, the walking feels its way)
    pub game_dir: Option<PathBuf>,
    /// the levels read (None for one that could not be)
    read: HashMap<String, Option<Arc<LevelMap>>>,
    /// the areas with a level of their own, of every land (read once, when first asked for)
    areas: Option<Arc<Vec<Area>>>,
}

impl Maps {
    /// The map of `level`, read the first time it is asked for; None when the game's files do not give one.
    pub fn of(&mut self, level: &str) -> Option<Arc<LevelMap>> {
        if let Some(known) = self.read.get(level) {
            return known.clone();
        }
        let map = self.game_dir.as_ref().and_then(|dir| match load(dir, level) {
            Ok(map) => {
                log_info!(LOG, "the map of {level}: {} m2 of ground to walk on, {} objects, {} doors named by the story", map.grid.len() / 4, map.objects.len(), map.story_doors.len());
                Some(Arc::new(map))
            }
            Err(e) => {
                log_warning!(LOG, "no map of {level} ({e}): the walking feels its way");
                None
            }
        });
        self.read.insert(level.to_string(), map.clone());
        map
    }

    /// The map of `level` if it was read already.
    pub fn peek(&self, level: &str) -> Option<Arc<LevelMap>> {
        self.read.get(level).cloned().flatten()
    }

    /// The areas with a level of their own if they were read already.
    pub fn areas_read(&self) -> Option<Arc<Vec<Area>>> {
        self.areas.clone()
    }

    /// The areas with a level of their own, of every land (none without the game's folder).
    pub fn areas(&mut self) -> Arc<Vec<Area>> {
        if let Some(known) = &self.areas {
            return known.clone();
        }
        let mut found = self.game_dir.as_deref().map(areas).unwrap_or_default();
        for area in &mut found {
            area.level = ASK_MORE.iter().find(|(name, _)| *name == area.listed).map_or(area.level, |(_, level)| area.level.max(*level));
        }
        let found = Arc::new(found);
        if !found.is_empty() {
            log_info!(LOG, "{} areas with a level of their own in the game's files", found.len());
        }
        self.areas = Some(found.clone());
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_smith_s_cellar_asks_less_than_the_spiders() {
        let lair = Area { land: "WLD_Main_A".into(), name: "Lair".into(), listed: "FOR_Bottomless".into(), level: 5, zone: zones::tests::square(-500.0, -380.0, 120.0, -50.0, 50.0) };
        let (iron, brood) = ([-434.0, 15.7, -368.8], [-549.0, 0.0, -375.0]);
        assert!(lair.holds(iron) && lair.holds(brood));
        assert_eq!((lair.level_at(iron), lair.level_at(brood)), (3, 5));
    }

    #[test]
    fn a_level_s_map_comes_from_the_mod_and_the_package_that_count() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("Data");
        std::fs::create_dir_all(&data).unwrap();
        let ground = |cells: &[(i32, i32, f32)]| {
            // (One patch at the origin: each cell a record with no flags and its height in steps of 2 cm.)
            let wide = cells.iter().map(|c| c.0).max().unwrap_or(0) + 1;
            let deep = cells.iter().map(|c| c.1).max().unwrap_or(0) + 1;
            let mut records = vec![0u8; (wide * deep) as usize * 16];
            for r in records.as_chunks_mut::<16>().0 {
                r[..4].copy_from_slice(&0x8005u32.to_le_bytes());
            }
            for &(e, n, y) in cells {
                let at = (e + n * wide) as usize * 16;
                records[at..at + 4].copy_from_slice(&0u32.to_le_bytes());
                records[at + 8..at + 10].copy_from_slice(&((y / 0.02) as u16).to_le_bytes());
            }
            let inner = lz4_flex::block::compress(&records);
            let stored = miniz_oxide::deflate::compress_to_vec_zlib(&inner, 6);
            let mut patch = 1u32.to_le_bytes().to_vec();
            patch.extend((wide as u32).to_le_bytes());
            patch.extend((deep as u32).to_le_bytes());
            patch.extend([0u8; 12]);
            patch.extend([b'0'; 36]);
            patch.push(0);
            patch.extend([b'0'; 36]);
            patch.push(0);
            patch.extend((inner.len() as u32).to_le_bytes());
            patch.extend((stored.len() as u32).to_le_bytes());
            patch.extend(stored);
            grid::tests::file(&[patch])
        };
        let old = ground(&[(0, 0, 1.0)]);
        let new = ground(&[(0, 0, 1.0), (1, 0, 1.0), (2, 0, 1.0)]);
        let door = objects::tests::file(&[("S_Door", "691bc533-4696-4df1-aaca-55fe647b8678")]);
        let ladder = objects::tests::file(&[("TOOL_Ladder", "a8e40469-0efa-4077-b125-47058511202e"), ("S_Door", "691bc533-4696-4df1-aaca-55fe647b8678")]);
        pak::tests::write_package(
            &data.join("Gustav.pak"),
            &[
                ("Mods/Gustav/Levels/L_A/Ai/aigrid.data", old),
                ("Mods/GustavDev/Levels/L_A/Ai/aigrid.data", new),
                ("Mods/Gustav/Levels/L_A/Items/_merged.lsf", door),
                ("Mods/GustavDev/Levels/L_A/Items/_merged.lsf", ladder),
            ],
            0,
            true,
        );
        let map = load(dir.path(), "L_A").unwrap();
        assert_eq!(map.grid.len(), 3, "the later mod's ground");
        assert_eq!(map.objects.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(), ["S_Door", "TOOL_Ladder"], "every mod's objects, each once");
        assert!(matches!(load(dir.path(), "L_B"), Err(MapError::NoGrid(..))));
        // Read once, and remembered when there is none.
        let mut maps = Maps { game_dir: Some(dir.path().to_path_buf()), ..Maps::default() };
        assert!(maps.of("L_A").is_some() && maps.of("L_B").is_none() && maps.of("L_B").is_none());
        assert!(Maps::default().of("L_A").is_none(), "without the game's folder there are no maps");
    }
}
