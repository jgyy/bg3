//! Counsellor Florrick (Act3_WYR_WyrmRock_Prison.txt), under sentence of death below Wyrm's Rock. She waits for ever: the nights to her
//! execution are counted only once somebody has heard of it (her own first talk), so the talk and the escape are one trip. The outer door,
//! unlocked from the side of its sleeping guard, makes the place free to walk. She goes out by the crack in the storeroom's wall, to the
//! river's shore, and by no other way.

use super::super::{plain, waypoints, Done, Goal, Objective};

/// Counsellor Florrick, under sentence in Wyrm's Rock's prison.
const FLORRICK: &str = "S_GLO_Desire_8b9fa503-7205-4ddd-bdfa-bfaa781d9ea9";
/// The prison's outer door, below the fortress's ground hall.
const PRISON_DOOR: &str = "S_WYR_WyrmRockPrison_EntranceDoor_ec90dfc0-becb-4918-b003-603d6e7a3ffa";
/// The door of her cell.
const FLORRICKS_CELL: &str = "S_WYR_WyrmRockPrison_PrisonCell_002_Door_682d19a1-a0dc-4488-9a4d-d276e9d2062c";
/// The crack in the storeroom's wall, out to the river's shore.
const PRISON_CRACK: &str = "S_WYR_WyrmRockPrison_SecretExit_53a99caf-ff0c-4000-946d-1db4cfbe6ac4";
/// Set while she follows the party.
const FLORRICK_FOLLOWS: &str = "WYR_WyrmRockPrison_State_FlorrickFollowing_191938a2-5aa3-439b-b7b9-5b7485d436cd";
/// Set when she is out and away (what brings her to the last battle).
const FLORRICK_FREE: Done = Done::Flag("WYR_WyrmRockPrison_State_FlorrickEscaped_a84a5b16-ca29-43c3-91bf-17def670ba07");
/// Set when she was put to death.
const FLORRICK_EXECUTED: &str = "LOW_BasiliskGate_State_FlorrickExecuted_32a5fd87-95c0-255a-3473-ac288c798df8";
/// Set when she is dead for good.
const FLORRICK_DEAD: &str = "GLO_Florrick_State_PermaDefeated_c190fb1f-4c27-4948-87f0-29dc5a9b5b55";
/// What wins her over, the lines without a roll first (the first needs her duke saved from the Throne).
const FLORRICK_YES: &[&str] = &[
    "all is not lost",
    "gorion's ward overcame",
    "ravengard's safe",
    "my father is safe",
    "i'll lead you to safety",
    "follow me",
    "i'll help you",
    "wouldn't give up",
    "breaking you out",
    "get you out of here",
    "get you to safety",
];
/// What loses her, or leaves her where she is.
const FLORRICK_NO: &[&str] = &["won't help you", "turn your back", "good luck", "leave", "remind me", "is dead", "wait here", "attack"];

/// The door the fortress's roof is come to by.
const ROOF_DOOR: &str = "S_WYR_WyrmRock_DoorToRoof_99cede9e-36e3-49cc-97c0-b6799d498e91";

/// Her freeing, with whoever is along. (Wyll was fetched from camp for it, and taken back for Karlach at Gortash's door five minutes on: she follows the host without him, 2026-12-31.)
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    // (Act3_WYR_WyrmRock.txt: "only South bridge can be actually lowered / raised". From the Lower City the party comes to the fortress's north
    // side, over a bridge that is always down; gone on from there to Rivington by the map, it stood south of the raised bridge, and the
    // prison, Florrick and Gortash were all given up for want of a way, 2026-12-17. So round by the city, and first of all to the waypoint
    // in the fortress, from which all of it is come to ever after.)
    Objective {
        optional: true,
        ..plain("go round by the Lower City to Wyrm's Rock", "BGO_Main_A", Goal::Travel("Basilisk Gate"), Done::Either(&Done::Waypoint("Wyrm's Rock"), &Done::Near(ROOF_DOOR, 120.0)))
    },
    waypoints::WYRMS_ROCK,
    Objective { optional: true, ..plain("unlock Wyrm's Rock's prison", "BGO_Main_A", Goal::Use(PRISON_DOOR), Done::Either(&Done::Opened(PRISON_DOOR), &FLORRICK_FREE)) },
    // (The cell first, then the talk inside it: through the bars nobody comes near enough. The party stood before the closed door for a
    // quarter of a minute, gave the talk up, opened the cell after it and left her standing in it, 2026-12-17.)
    Objective {
        optional: true,
        stays: true,
        prefer: FLORRICK_YES,
        avoid: FLORRICK_NO,
        guard: &[FLORRICK],
        undo: &[FLORRICK_DEAD, FLORRICK_EXECUTED],
        // (Pressed for once Wyll was along, while the prison's own door was a journey away yet, it had the party stand fifteen seconds and was given up, 2026-12-31.)
        needs: Some(&Done::Opened(PRISON_DOOR)),
        ..plain("open Counsellor Florrick's cell", "BGO_Main_A", Goal::Use(FLORRICKS_CELL), Done::Either(&Done::Either(&Done::Opened(FLORRICKS_CELL), &Done::Flag(FLORRICK_FOLLOWS)), &FLORRICK_FREE))
    },
    Objective {
        optional: true,
        guided: true,
        prefer: FLORRICK_YES,
        avoid: FLORRICK_NO,
        undo: &[FLORRICK_DEAD, FLORRICK_EXECUTED],
        ..plain("talk Counsellor Florrick out of her despair", "BGO_Main_A", Goal::Talk(FLORRICK), Done::Either(&Done::Flag(FLORRICK_FOLLOWS), &FLORRICK_FREE))
    },
    // (Outside she speaks by herself, and is gone: any answer will do but a cold one.)
    Objective {
        optional: true,
        stays: true,
        sleepless: true,
        prefer: FLORRICK_YES,
        avoid: FLORRICK_NO,
        guard: &[FLORRICK],
        undo: &[FLORRICK_DEAD, FLORRICK_EXECUTED],
        ..plain("lead Counsellor Florrick out to the shore", "BGO_Main_A", Goal::Use(PRISON_CRACK), Done::Either(&FLORRICK_FREE, &Done::Unset(FLORRICK_FOLLOWS)))
    },
];
