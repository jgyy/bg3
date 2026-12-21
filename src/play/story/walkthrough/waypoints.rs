//! The game's waypoints, each walked to before its land is left for good (the user's wish, 2026-12-16: every one of them found). Most are
//! come by on the way; what was not stayed unfound, as the exploring tries each only where a walk leads to it from where the party
//! stands: seven of forty, two of them in the Underdark. An objective of its own is gone to by the map, ladders and doors like any other.

use super::{plain, Done, Goal, Objective};

/// The objective of finding one waypoint: its land, its shrine, and its name on the map.
macro_rules! waypoint {
    ($level:literal, $shrine:literal, $name:literal) => {
        Objective { optional: true, ..plain(concat!("find the waypoint ", $name), $level, Goal::Reach($shrine, 3.0), Done::Waypoint($name)) }
    };
}

/// Those of the wild country and the Underdark.
pub(super) const WILD: &[Objective] = &[
    waypoint!("WLD_Main_A", "S_CHA_WaypointShrine_5107e6b4-5725-43b2-b3c4-f4b05ccbc65d", "Overgrown Ruins"),
    waypoint!("WLD_Main_A", "S_CHA_WaypointShrine_Top_8ebd584c-97e3-42fd-b81f-80d7841ebdf3", "Roadside Cliffs"),
    waypoint!("WLD_Main_A", "S_DEN_WaypointShrine_ebf0904f-2664-45c9-8e9d-dcd8333097c8", "Emerald Grove Environs"),
    waypoint!("WLD_Main_A", "S_FOR_Bottomless_WaypointShrine_0ceff944-8055-4ed0-aff6-5b30571e92e7", "Whispering Depths"),
    waypoint!("WLD_Main_A", "S_FOR_WaypointShrine_3884f144-3777-468d-88c9-b7115f0c4f50", "Blighted Village"),
    waypoint!("WLD_Main_A", "S_GOB_WaypointShrine_28452bb5-8d27-4514-acb8-34c453e2cac4", "Goblin Camp"),
    waypoint!("WLD_Main_A", "S_HAG_WaypointShrine_f48ce8dd-1412-4c30-b108-a90bfdd05c15", "Riverside Teahouse"),
    waypoint!("WLD_Main_A", "S_PLA_Tavern_WaypointShrine_43e1743d-8f9d-4fb7-8c01-0270b91657a4", "Waukeen's Rest"),
    waypoint!("WLD_Main_A", "S_PLA_WaypointShrine_f68dedbb-a256-40f6-a01e-ab261851df5d", "The Risen Road"),
    waypoint!("WLD_Main_A", "S_PLA_WaypointShrine_ZhentDungeon_d1337745-a031-4b7c-b612-5a0814b51f60", "Zhentarim Hideout"),
    waypoint!("WLD_Main_A", "S_UND_AdamantineForge_Waypoint_cf10a89f-223b-432b-acaa-549ef5c999c6", "Underdark - Ancient Forge"),
    waypoint!("WLD_Main_A", "S_UND_Beach_WaypointShrine_2acb1470-a608-430b-b2c8-52e2f7a2bf02", "Underdark - Beach"),
    waypoint!("WLD_Main_A", "S_UND_Duergar_WaypointShrine_c0199c79-f849-4bdd-ba3b-8886c9b1572e", "Underdark - Grymforge"),
    waypoint!("WLD_Main_A", "S_UND_Fort_WaypointShrine_bc4712ae-a62d-41ac-9783-a203843544be", "Underdark - Selûnite Outpost"),
    waypoint!("WLD_Main_A", "S_UND_Myconid_WaypointShrine_38490336-56cc-4578-aa86-d8864a669b70", "Underdark - Myconid Colony"),
    waypoint!("WLD_Main_A", "S_UND_Sussur_WaypointShrine_4784ae8e-e3e3-4f7b-9db8-32ebdbd21a65", "Underdark - Sussur Tree"),
];

/// The one by the cable car.
pub(super) const CRAGS: Objective = waypoint!("CRE_Main_A", "S_CRE_Exterior_Waypoint_3e2b07ef-4e70-41ee-a9c9-efc885553a97", "Trielta Crags");

/// The one before the monastery.
pub(super) const MONASTERY: Objective = waypoint!("CRE_Main_A", "S_CRE_Monastery_Waypoint_78747efb-8756-4c83-b526-b0792dab9945", "Rosymorn Monastery");

/// The one in the crèche, found before the party comes out of it.
pub(super) const CRECHE: Objective = waypoint!("CRE_Main_A", "S_CRE_Creche_Waypoint_b1af9325-0132-412e-b30a-c1a23d815ead", "Crèche Y'llek");

/// Those of the shadow-cursed lands.
pub(super) const SHADOWS: &[Objective] = &[
    waypoint!("SCL_Main_A", "S_HAV_Waypoint_606182af-c8ad-4727-a584-c29c44e2918c", "Last Light Inn"),
    waypoint!("SCL_Main_A", "S_MOO_TowerExterior_Waypoint_7f36ae4d-f794-4ed2-923a-6f60bbe4d873", "Moonrise Towers"),
    waypoint!("SCL_Main_A", "S_SCL_RoadToBaldursGate_WaypointShrine_2f6f630d-bd04-46b2-8ab7-b19b89d11780", "Road to Baldur's Gate"),
    waypoint!("SCL_Main_A", "S_SCL_OliverHouse_WaypointShrine_82f24972-bfb0-4eb8-aaef-91f21b57a3a4", "Shadowed Battlefield"),
    waypoint!("SCL_Main_A", "S_SHA_NightsongPrison_EntranceWaypoint_b73a851d-b186-4f73-a1f9-ba9d54c43cb6", "Verge of the Shadows"),
    waypoint!("SCL_Main_A", "S_SHA_Temple_WaypointShrine_b7753131-7544-4bc6-85ef-e03ac590462a", "Gauntlet of Shar"),
    waypoint!("SCL_Main_A", "S_TWN_Waypoint_a3bc9d4c-f48c-443f-a332-5a7f182b7ced", "Reithwin Town"),
    waypoint!("SCL_Main_A", "S_TWN_Mausoleum_Waypoint_46a88c9f-de74-41cb-8849-174f4cdb8774", "Grand Mausoleum"),
];

/// The one in Rivington.
pub(super) const RIVINGTON: Objective = waypoint!("BGO_Main_A", "S_WYR_Rivington_WaypointShrine_a6fc2763-0721-4509-ad5d-097266d50ee9", "Rivington");

/// The one on the crossing.
pub(super) const SOUTH_SPAN: Objective = waypoint!("BGO_Main_A", "S_WYR_SharessCaress_WaypointShrine_afe388e1-dc13-41ec-a5df-7bfdc8048637", "South Span of Wyrm's Crossing");

/// The one in Wyrm's Rock.
pub(super) const WYRMS_ROCK: Objective = waypoint!("BGO_Main_A", "S_WYR_WyrmRock_WaypointShrine_14b3b68b-fcfb-4e12-9601-bc9784c96026", "Wyrm's Rock");

/// The Morphic Pool's way across is shut: the Emperor's cave does not let the party by yet (`Act3b_END_EmperorPreludeCave.txt`,
/// `QRY_END_EmperorPreludeCave_CanTraverseToMorphicPool` asks for the pool unlocked, and every stone in the party's packs or Gortash's two with his pact).
const CROSSING_SHUT: Done = Done::Either(
    &Done::Unset("END_MorphicPool_State_UnlockedAccess_b65fedb8-ed89-4ccf-b20f-3338474bda18"),
    &Done::Both(
        &Done::Unset("GLO_EmperorPrelude_State_AllStonesInPartyInventory_1106e99b-273e-4d19-b3cc-7a9667cf3d53"),
        &Done::Either(
            &Done::Unset("WYR_KillDirectorGortash_State_AgreedToMeetInUndercity_1375d542-cf0a-49fd-927b-5c6bbce13ce4"),
            &Done::Unset("GLO_EmperorPrelude_State_GortashPactAndBothStoneInInventory_07352366-dcc0-4424-a9df-c94512ba76c0"),
        ),
    ),
);

/// The waypoints not gone to while their ground turns on the party: the shrine, and what keeps it off. The Morphic Pool Dock's
/// stands in the Emperor's cave, whose thirty cranium rats turn on a party that comes in before it can cross to the pool (the brain's quake, then all of
/// them at once); their fight stood on an enemy's turn that never ended, and the save before it was loaded, 2026-12-21.
pub(crate) const BARRED: [(&str, Done); 1] = [("S_LOW_Waypoint_MorphicPoolDock_a3af0ac8-dcb0-4321-b0db-8e08ce713cd9", CROSSING_SHUT)];

/// Those of the Lower City and what lies under it.
pub(super) const CITY: &[Objective] = &[
    waypoint!("CTY_Main_A", "S_LOW_Waypoint_HeapsideBarracks_1a563b67-61b2-42d0-b578-293947fdfab9", "Basilisk Gate"),
    waypoint!("CTY_Main_A", "S_LOW_Waypoint_CentralWall_4a4128bf-43d2-4740-91ed-f73a539f026a", "Lower City Central Wall"),
    waypoint!("CTY_Main_A", "S_LOW_Waypoint_BaldursGateArea_daabc785-6c47-4b5c-a3d8-d4bea24128b7", "Baldur's Gate"),
    waypoint!("CTY_Main_A", "S_LOW_Waypoint_DocksArea_b212e754-993a-4cb1-87a4-6837637cb92d", "Grey Harbour Docks"),
    waypoint!("CTY_Main_A", "S_LOW_Waypoint_BhaalTemple_0a20cf3b-246e-428c-8bef-96f4dd14e0a9", "Temple of Bhaal"),
    waypoint!("CTY_Main_A", "S_LOW_CazadorsPalace_Dungeon_Waypoint_33e1d474-9343-41dd-b16e-be006160296d", "Cazador's Dungeon"),
    waypoint!("CTY_Main_A", "S_LOW_Waypoint_Cesspool_ee8328b3-fd43-4ccd-81fe-9f088e5d1c1e", "City Sewers"),
    waypoint!("CTY_Main_A", "S_LOW_Waypoint_CityBeach_b8feaab1-4913-4b3e-9f96-1901b7a8358a", "Heapside Strand"),
    Objective {
        done: Done::Either(&Done::Waypoint("Morphic Pool Dock"), &CROSSING_SHUT),
        ..waypoint!("CTY_Main_A", "S_LOW_Waypoint_MorphicPoolDock_a3af0ac8-dcb0-4321-b0db-8e08ce713cd9", "Morphic Pool Dock")
    },
    waypoint!("CTY_Main_A", "S_LOW_Waypoint_UndercityRuins_3f0b72a1-c27c-48a7-94b3-eeba2b3abfcb", "Undercity Ruins"),
];

#[cfg(test)]
mod tests {
    use super::super::MAIN_LINE;
    use super::*;

    #[test]
    fn every_waypoint_of_the_game_is_gone_to_once() {
        for (shrine, name) in crate::play::story::shrines::SHRINES {
            // (One barred for a while is done too while its ground would turn on the party: [`BARRED`].)
            let found: Vec<&Objective> =
                MAIN_LINE.iter().filter(|o| o.done == Done::Waypoint(name) || matches!(o.goal, Goal::Reach(..)) && matches!(o.done, Done::Either(Done::Waypoint(n), _) if *n == name)).collect();
            assert_eq!(found.len(), 1, "{name}");
            assert!(matches!(found[0].goal, Goal::Reach(at, _) if at == shrine), "{name}");
        }
    }
}
