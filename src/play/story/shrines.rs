//! The waypoints' shrines and their names on the map, from the game's own data (`DB_WaypointInfo` in the story's
//! waypoint goals, the names from the shrines' localisation). A party that comes by a shrine knows where that waypoint
//! stands, so a travel to it can be weighed before one was ever made: without that, every long way was walked.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::Player;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.waypoint");

/// How near its shrine the host has found a waypoint, in metres, and how much above or below.
const BY: (f64, f64) = (10.0, 4.0);
/// How long the host has been by a shrine for its waypoint to be taken as unlocked though the game said nothing of it (it was unlocked before).
const UNLOCKS: Duration = Duration::from_secs(4);

/// Each shrine of the game and its waypoint's name on the map.
pub(crate) const SHRINES: [(&str, &str); 40] = [
    ("S_CHA_WaypointShrine_5107e6b4-5725-43b2-b3c4-f4b05ccbc65d", "Overgrown Ruins"),
    ("S_CHA_WaypointShrine_Top_8ebd584c-97e3-42fd-b81f-80d7841ebdf3", "Roadside Cliffs"),
    ("S_DEN_WaypointShrine_ebf0904f-2664-45c9-8e9d-dcd8333097c8", "Emerald Grove Environs"),
    ("S_FOR_Bottomless_WaypointShrine_0ceff944-8055-4ed0-aff6-5b30571e92e7", "Whispering Depths"),
    ("S_FOR_WaypointShrine_3884f144-3777-468d-88c9-b7115f0c4f50", "Blighted Village"),
    ("S_GOB_WaypointShrine_28452bb5-8d27-4514-acb8-34c453e2cac4", "Goblin Camp"),
    ("S_HAG_WaypointShrine_f48ce8dd-1412-4c30-b108-a90bfdd05c15", "Riverside Teahouse"),
    ("S_PLA_Tavern_WaypointShrine_43e1743d-8f9d-4fb7-8c01-0270b91657a4", "Waukeen's Rest"),
    ("S_PLA_WaypointShrine_f68dedbb-a256-40f6-a01e-ab261851df5d", "The Risen Road"),
    ("S_PLA_WaypointShrine_ZhentDungeon_d1337745-a031-4b7c-b612-5a0814b51f60", "Zhentarim Hideout"),
    ("S_UND_AdamantineForge_Waypoint_cf10a89f-223b-432b-acaa-549ef5c999c6", "Underdark - Ancient Forge"),
    ("S_UND_Beach_WaypointShrine_2acb1470-a608-430b-b2c8-52e2f7a2bf02", "Underdark - Beach"),
    ("S_UND_Duergar_WaypointShrine_c0199c79-f849-4bdd-ba3b-8886c9b1572e", "Underdark - Grymforge"),
    ("S_UND_Fort_WaypointShrine_bc4712ae-a62d-41ac-9783-a203843544be", "Underdark - Selûnite Outpost"),
    ("S_UND_Myconid_WaypointShrine_38490336-56cc-4578-aa86-d8864a669b70", "Underdark - Myconid Colony"),
    ("S_UND_Sussur_WaypointShrine_4784ae8e-e3e3-4f7b-9db8-32ebdbd21a65", "Underdark - Sussur Tree"),
    ("S_CRE_Creche_Waypoint_b1af9325-0132-412e-b30a-c1a23d815ead", "Crèche Y'llek"),
    ("S_CRE_Exterior_Waypoint_3e2b07ef-4e70-41ee-a9c9-efc885553a97", "Trielta Crags"),
    ("S_CRE_Monastery_Waypoint_78747efb-8756-4c83-b526-b0792dab9945", "Rosymorn Monastery"),
    ("S_HAV_Waypoint_606182af-c8ad-4727-a584-c29c44e2918c", "Last Light Inn"),
    ("S_MOO_TowerExterior_Waypoint_7f36ae4d-f794-4ed2-923a-6f60bbe4d873", "Moonrise Towers"),
    ("S_SCL_RoadToBaldursGate_WaypointShrine_2f6f630d-bd04-46b2-8ab7-b19b89d11780", "Road to Baldur's Gate"),
    ("S_SCL_OliverHouse_WaypointShrine_82f24972-bfb0-4eb8-aaef-91f21b57a3a4", "Shadowed Battlefield"),
    ("S_SHA_NightsongPrison_EntranceWaypoint_b73a851d-b186-4f73-a1f9-ba9d54c43cb6", "Verge of the Shadows"),
    ("S_SHA_Temple_WaypointShrine_b7753131-7544-4bc6-85ef-e03ac590462a", "Gauntlet of Shar"),
    ("S_TWN_Waypoint_a3bc9d4c-f48c-443f-a332-5a7f182b7ced", "Reithwin Town"),
    ("S_TWN_Mausoleum_Waypoint_46a88c9f-de74-41cb-8849-174f4cdb8774", "Grand Mausoleum"),
    ("S_WYR_Rivington_WaypointShrine_a6fc2763-0721-4509-ad5d-097266d50ee9", "Rivington"),
    ("S_WYR_SharessCaress_WaypointShrine_afe388e1-dc13-41ec-a5df-7bfdc8048637", "South Span of Wyrm's Crossing"),
    ("S_WYR_WyrmRock_WaypointShrine_14b3b68b-fcfb-4e12-9601-bc9784c96026", "Wyrm's Rock"),
    ("S_LOW_Waypoint_HeapsideBarracks_1a563b67-61b2-42d0-b578-293947fdfab9", "Basilisk Gate"),
    ("S_LOW_Waypoint_CentralWall_4a4128bf-43d2-4740-91ed-f73a539f026a", "Lower City Central Wall"),
    ("S_LOW_Waypoint_BaldursGateArea_daabc785-6c47-4b5c-a3d8-d4bea24128b7", "Baldur's Gate"),
    ("S_LOW_Waypoint_DocksArea_b212e754-993a-4cb1-87a4-6837637cb92d", "Grey Harbour Docks"),
    ("S_LOW_Waypoint_BhaalTemple_0a20cf3b-246e-428c-8bef-96f4dd14e0a9", "Temple of Bhaal"),
    ("S_LOW_CazadorsPalace_Dungeon_Waypoint_33e1d474-9343-41dd-b16e-be006160296d", "Cazador's Dungeon"),
    ("S_LOW_Waypoint_Cesspool_ee8328b3-fd43-4ccd-81fe-9f088e5d1c1e", "City Sewers"),
    ("S_LOW_Waypoint_CityBeach_b8feaab1-4913-4b3e-9f96-1901b7a8358a", "Heapside Strand"),
    ("S_LOW_Waypoint_MorphicPoolDock_a3af0ac8-dcb0-4321-b0db-8e08ce713cd9", "Morphic Pool Dock"),
    ("S_LOW_Waypoint_UndercityRuins_3f0b72a1-c27c-48a7-94b3-eeba2b3abfcb", "Undercity Ruins"),
];

/// What is known of the shrines: the level, and each of its shrines' map name and place.
#[derive(Debug, Clone, Default)]
pub struct Shrines {
    /// the level the places were asked in, and each of its shrines
    found: Option<(String, Vec<(&'static str, Pos)>)>,
    /// the waypoint the host is by, not known to be unlocked yet, and since when
    by: Option<(&'static str, Instant)>,
    /// the land, and where on it the host stood last with the way to camp lit on the HUD
    pub(crate) lit: Option<(String, Pos)>,
    /// since when Gale, said to wait at Mystra's shrine, is seen not to be there
    pub(crate) gale_off: Option<Instant>,
}

impl Shrines {
    /// Where the shrine of the waypoint the map calls `name` stands in `level`, as far as the level's shrines were asked.
    pub(crate) fn place(&self, level: &str, name: &str) -> Option<Pos> {
        self.found.as_ref().filter(|(of, _)| of == level).and_then(|(_, here)| here.iter().find(|(shrine, _)| *shrine == name).map(|(_, at)| *at))
    }
}

/// The map's name of the waypoint whose shrine is `item`, where it is one of the game's.
pub(crate) fn name_of(item: &str) -> Option<&'static str> {
    SHRINES.iter().find(|(shrine, _)| same(shrine, item)).map(|(_, name)| *name)
}

/// Asks where the shrines of the level the party is in stand, once for each level.
pub(crate) fn ask(player: &mut Player) -> Result<(), BridgeError> {
    let Some(level) = player.state.level.clone() else { return Ok(()) };
    if player.story.shrines.found.as_ref().is_none_or(|(of, _)| *of != level) {
        let asks: Vec<Value> =
            SHRINES.iter().flat_map(|(item, _)| [json!({ "query": "GetRegion", "args": [item, null] }), json!({ "query": "GetPosition", "args": [item, null, null, null] })]).collect();
        let answers = player.bridge.batch(&asks)?;
        let args = |k: usize| answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.get("args")).and_then(Value::as_array);
        let here: Vec<(&'static str, Pos)> = SHRINES
            .iter()
            .enumerate()
            .filter(|(i, _)| args(2 * i).and_then(|a| a.get(1)).and_then(Value::as_str) == Some(level.as_str()))
            .filter_map(|(i, (_, name))| args(2 * i + 1).and_then(|a| Some((*name, [a.get(1)?.as_f64()?, a.get(2)?.as_f64()?, a.get(3)?.as_f64()?]))))
            .collect();
        set_right(&mut player.story.waypoints.places, &here);
        player.story.shrines.found = Some((level, here));
    }
    Ok(())
}

/// How far from its shrine a waypoint is held to be, in metres, for that to be wrong.
const ASTRAY: f64 = 60.0;

/// Sets the `places` waypoints are held to be at right by where their shrines stand (`here`). (A journey that never was had left Grymforge's
/// waypoint, in the memory kept, in the myconids' colony seven hundred metres off, 2026-12-22.)
fn set_right(places: &mut std::collections::BTreeMap<String, Pos>, here: &[(&'static str, Pos)]) {
    for (name, shrine) in here {
        if let Some(at) = places.get_mut(*name).filter(|at| flat_distance(**at, *shrine) > ASTRAY) {
            log_info!(LOG, "the waypoint {name} is at {shrine:.0?}, not at {at:.0?}");
            *at = *shrine;
        }
    }
}

/// Notes the waypoint the host stands by, if any, as one the map can take the party back to; and where it stands, while the `screen` shows the way to camp lit.
pub(crate) fn learn(player: &mut Player, screen: &Screen, host: &str) -> Result<(), BridgeError> {
    ask(player)?;
    let Some(at) = player.bridge.position(host)? else { return Ok(()) };
    if screen.named("GoToCampItem").is_some_and(|n| n.enabled == Some(true)) && !player.state.in_camp(host) {
        player.story.shrines.lit = player.state.level.clone().map(|level| (level, at));
    }
    let Some((_, here)) = &player.story.shrines.found else { return Ok(()) };
    let by = here.iter().find(|(name, place)| flat_distance(*place, at) <= BY.0 && (place[1] - at[1]).abs() <= BY.1 && !player.story.waypoints.places.contains_key(*name));
    let Some((name, place)) = by.copied() else {
        player.story.shrines.by = None;
        return Ok(());
    };
    // (Unlocked by the game's own word, `WaypointDiscovered`, which comes a moment after the party does: the Morphic Pool's was taken as had from five metres off and left within the second.
    // The map did not list it an hour later, and the party walked 446 m to it again, 2026-12-28.)
    let since = player.story.shrines.by.filter(|(of, _)| *of == name).map_or_else(Instant::now, |(_, since)| since);
    player.story.shrines.by = Some((name, since));
    let told = SHRINES.iter().any(|(item, of)| *of == name && player.state.use_ended(item, 0));
    if told || since.elapsed() >= UNLOCKS {
        log_info!(LOG, "by the waypoint {name}: the map can bring the party back to it{}", if told { "" } else { " (as far as the bot knows: the game said nothing)" });
        player.story.waypoints.places.insert(name.to_string(), place);
        // (Looked for on the map before it was found, it counted as not on it for twenty minutes more: the party, spent, saw no way out to a camp 45 m from it, and went on to Gortash's men with
        // three of sixteen spell slots, 2026-12-31.)
        player.story.waypoints.found(name);
        player.story.shrines.by = None;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_waypoint_held_to_be_elsewhere_is_set_right_by_its_shrine() {
        let (colony, grymforge, by_it) = ([55.0, 40.0, -109.0], [-640.0, 5.0, 380.0], [-645.75, 5.1, 383.25]);
        let mut places = std::collections::BTreeMap::from([("Underdark - Grymforge".to_string(), colony)]);
        set_right(&mut places, &[("Underdark - Grymforge", grymforge), ("Underdark - Beach", colony)]);
        assert_eq!(places["Underdark - Grymforge"], grymforge);
        assert_eq!(places.len(), 1, "one not found yet stays unknown");
        places.insert("Underdark - Grymforge".into(), by_it);
        set_right(&mut places, &[("Underdark - Grymforge", grymforge)]);
        assert_eq!(places["Underdark - Grymforge"], by_it, "where the party was set down is left");
    }

    #[test]
    fn every_shrine_is_named_by_a_guid_and_has_a_name_of_its_own() {
        let mut names = std::collections::BTreeSet::new();
        for (item, name) in SHRINES {
            assert!(item.len() > 36 && item.as_bytes()[item.len() - 37] == b'_', "{item}");
            assert!(!name.is_empty() && names.insert(name), "{name}");
        }
    }
}
