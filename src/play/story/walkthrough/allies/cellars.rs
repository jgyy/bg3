//! The Lower City's cellars behind the doors of two strangers: Rainforest's, murdered in his own house (its front door locked, on a street
//! the Flaming Fist walks: picked under a darkness of the party's own), and Mystic Carrion's, by the hole in his river wall that only the
//! small creep through. (Act3b_LOW_SerialKiller_General.txt, Act3b_LOW_PhilgravesMansion.txt.)

use super::super::{plain, Done, Goal, Objective, ASTARION};

/// The front door of Rainforest's house.
const RAINFOREST_DOOR: &str = "S_SSFHC_DOOR_LowerFloorB_d3557528-5308-44a0-bb29-2c53d6b45df8";
/// The hatch under its stairs.
const RAINFOREST_HATCH: &str = "S_DOOR_GEN_Hatch_Wood_SerialKiller_f08c45e7-7c7d-4fb4-8d70-39d7f703e5ca";
/// Whether the party has been below it.
const RAINFOREST_SEEN: Done = Done::SetFoot("CTY_Rainforest_Basement");
/// Whether the house stands open, or was gone through.
pub(in crate::play::story::walkthrough) const RAINFOREST_OPEN: Done = Done::Either(&Done::Opened(RAINFOREST_DOOR), &RAINFOREST_SEEN);
/// The hole in the river wall of Mystic Carrion's house, and its other end, in the cellar.
const CARRIONS_HOLE: &str = "S_TeleporterHole_Small_Invisible_Philgrave_001_fdc1a23a-9264-4d1c-8d96-3d52c9b588c2";
/// Its end in the cellar.
const HOLE_WITHIN: &str = "S_TeleporterHole_Small_Invisible_Philgrave_000_c23f361b-bf2e-48fb-98f9-16d23fa9f803";
/// Set when the household of Mystic Carrion was alarmed: mummies, ghouls, a ghast and himself.
const ALARM: &str = "LOW_PhilgravesMansion_Event_ReactToAlarm_5f888172-7806-47c4-bdfe-dd5631a670d2";

/// The stretch, in order.
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    Objective { optional: true, unwatched: true, with: &[ASTARION], ..plain("unlock Rainforest's house", "CTY_Main_A", Goal::Use(RAINFOREST_DOOR), RAINFOREST_OPEN) },
    Objective { optional: true, needs: Some(&RAINFOREST_OPEN), with: &[ASTARION], ..plain("go down the hatch of Rainforest's house", "CTY_Main_A", Goal::Use(RAINFOREST_HATCH), RAINFOREST_SEEN) },
    // (The host alone: the others are no smaller than the host is. No door is tried in there: one of them rings the alarm.)
    Objective {
        optional: true,
        alone: true,
        apart: true,
        undo: &[ALARM],
        ..plain("creep into Mystic Carrion's cellar", "CTY_Main_A", Goal::Use(CARRIONS_HOLE), Done::SetFoot("CTY_PhilgraveBasement"))
    },
    Objective {
        optional: true,
        alone: true,
        passage: true,
        needs: Some(&Done::Near(HOLE_WITHIN, 60.0)),
        ..plain("creep back out of Mystic Carrion's cellar", "CTY_Main_A", Goal::Use(HOLE_WITHIN), Done::Far(HOLE_WITHIN, 150.0))
    },
];
