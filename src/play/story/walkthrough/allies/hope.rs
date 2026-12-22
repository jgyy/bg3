//! The House of Hope, Raphael's in the Hells, seen from its foyer: Helsik of the Devil's Fee, who breaks people into the Hells, gives free
//! passage for a promise to bring her a pair of gauntlets; the ritual is laid upstairs in her shop; and the party steps through, and back
//! by the same gate before anybody in there has seen it. (Act3b_LOW_DevilsFee.txt, Act3b_LOW_HouseOfHope2.txt; her talk,
//! LOW_DevilsFee_Helsik. The house is at peace until somebody in it is robbed, struck or sees the party: then it lets nobody go.)

use super::super::{plain, Done, Goal, Objective};
use crate::play::story::gear::Laid;

/// Helsik.
const HELSIK: &str = "S_LOW_Helsik_299a1c00-ff53-415e-ad8e-9bcbbae55597";
/// Set as the gauntlets are promised her, for which she hands over her key, her pouch and the ritual.
const PROMISED: Done = Done::Flag("LOW_DevilsFee_Helsik_PromisedGauntlets_152884fe-d029-32dc-05e8-64a107be3ce9");
/// Whether the party has been in the house.
const SEEN: Done = Done::SetFoot("CTY_HouseOfHope");
/// Set once all five things of the ritual lie in their places: the gate stands open.
const GATE_OPEN: Done = Done::Flag("LOW_DevilsFee_Event_OpeningPortal_4dfbe814-2457-40ae-bead-b997d0724af2");
/// The gate, in the ritual's circle.
const GATE: &str = "S_LOW_DevilsFee_PortalToHouseOfHope_839e5ee7-1793-4a43-9e91-6da575e188ac";
/// The door of the room upstairs in Helsik's shop the circle is drawn in, which her key opens.
const UPPER_ROOM: &str = "S_LOW_DevilsFee_SecondFroorDoor_b1d7e2eb-209f-497c-8cb0-45876edda4e2";
/// Its other end, in the foyer.
const GATE_BACK: &str = "S_LOW_DevilsFee_ReceivingPortalHoH_e87812da-a916-4d8c-bef7-73040524e587";
/// Set when the house is alarmed: its master waits at the gate.
const ALARM: &str = "LOW_HouseOfHope_State_RaphaelAlerted_f83c3d6b-d6cf-41a1-a03d-c31df5ea44fe";
/// Set when Helsik's shop is shut to the party, and when she fights it.
const SHOP_LOST: &[&str] = &["LOW_DevilsFee_State_ShopClosed_Global_39027e13-ac18-4eb4-952c-e0efee2a244a", "LOW_DevilsFee_Event_CombatWithHelsik_27017c85-df88-4c89-b20e-e153720819b7"];

/// What the ritual takes, all of it in Helsik's pouch, and where each is laid.
const RITUAL: &[Laid] = &[
    ("BONE_4ab2ef8c-8766-45bb-b3bb-cacc82865889", "S_LOW_DevilsFee_DropZone_Skull_01dff637-9b70-4d31-a8da-2e1c9a0b0172", "LOW_DevilsFee_State_RitualPlaced_Skull_9cb9d1aa-014a-45ed-a310-994d1c63d950"),
    (
        "ACT3_LOW_DEVILSFEE_COINOFMAMMON_41a50e74-133f-4ac0-997d-9c98da47d313",
        "S_LOW_DevilsFee_DropZone_Coin_268d604e-d290-4380-8002-f5163448a47d",
        "LOW_DevilsFee_State_RitualPlaced_Coin_2f735686-e357-43ac-81cc-4aa90ce4ec27",
    ),
    (
        "DIAMOND_c602daff-1e6b-45d3-a41d-e4ec332652f3",
        "S_LOW_DevilsFee_DropZone_Diamond_05eeffd2-07ea-43a4-aade-1f90db788526",
        "LOW_DevilsFee_State_RitualPlaced_Diamond_df248b83-44e8-4f71-9c18-6c533ecd850d",
    ),
    (
        "INCENSE_cb78c689-21b5-49a2-ad0e-a44a83dbb8d7",
        "S_LOW_DevilsFee_DropZone_Incense_1c9ff409-1432-4fdc-ae7f-2757a4fa0dfe",
        "LOW_DevilsFee_State_RitualPlaced_Incense_685b224a-c6e6-4086-abac-0e96f2d93c8d",
    ),
    (
        "LOW_DEVILSFEE_INFERNALMARBLE_e924da8f-2778-40d9-af7e-0e08722ec791",
        "S_LOW_DevilsFee_CircleOfInvocation_8841f33a-d17b-475e-848f-8f256407e7d0",
        "LOW_DevilsFee_State_RitualPlaced_InfernalMarble_5086a34b-d556-48f1-87f0-4f95bda16828",
    ),
];

/// The stretch, in order.
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    // (The papers below her shop name her; a hundred gold has her say what she does; the rest is one roll.)
    Objective {
        optional: true,
        prefer: &[
            "waive the fee",
            "skilled thief",
            "let's do this",
            "house of hope",
            "did you help lord gortash",
            "some of his correspondence",
            "here's",
            "diabolist who worked for gortash",
            "free sample",
        ],
        avoid: &["too dangerous", "can't afford", "usual wares", "leave", "scam", "everything", "toss", "half", "attack"],
        undo: SHOP_LOST,
        ..plain("promise Helsik the gauntlets for a way into the House of Hope", "CTY_Main_A", Goal::Talk(HELSIK), Done::Either(&PROMISED, &SEEN))
    },
    // (First the door: while it is shut the ways lead over the roofs of half the street to the room's balcony, 2026-12-17.)
    Objective {
        optional: true,
        needs: Some(&PROMISED),
        undo: SHOP_LOST,
        ..plain("unlock the room above Helsik's shop", "CTY_Main_A", Goal::Use(UPPER_ROOM), Done::Either(&Done::Opened(UPPER_ROOM), &Done::Either(&GATE_OPEN, &SEEN)))
    },
    Objective { optional: true, needs: Some(&PROMISED), undo: SHOP_LOST, ..plain("lay Helsik's ritual", "CTY_Main_A", Goal::Lay(RITUAL), Done::Either(&GATE_OPEN, &SEEN)) },
    Objective { optional: true, needs: Some(&GATE_OPEN), undo: &[ALARM], ..plain("step into the House of Hope", "CTY_Main_A", Goal::Use(GATE), SEEN) },
    // (At once, before all else: nothing in there is touched, nobody spoken to. But not before the house counts as seen: ordered out as the
    // gate set the party down, it was owed the way in still, and went in and out twice over, 2026-12-22: "characters going back and forth hells".)
    Objective {
        needs: Some(&SEEN),
        hurried: true,
        held: true,
        passage: true,
        undo: &[ALARM],
        ..plain("step back out of the House of Hope", "CTY_Main_A", Goal::Use(GATE_BACK), Done::Far(GATE_BACK, 500.0))
    },
];
