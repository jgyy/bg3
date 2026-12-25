//! The Wyrmway under Wyrm's Rock and the dragon Ansur, with Wyll (Act3_WYR_Wyrmway.txt), and what Wyll will be after it. The duke sends him
//! there once he was heard in camp.

use super::super::allies::{ANSUR_DOWN, DUKE_IN_CAMP, WYRM_TOLD};
use super::super::{plain, Done, Goal, Objective, Struck, GALE, WYLL};
use crate::play::story::gear::Laid;

/// The two torches by the prison's end: lightning on both opens the wall between them, for about a quarter of a minute.
const WYRMWAY_TORCHES: Struck = Struck {
    things: &["S_WYR_Wyrmway_EntranceTorch1_41d2664a-a8f2-4350-b208-2d05a13e56ea", "S_WYR_Wyrmway_EntranceTorch2_8e463282-657a-4c84-a37c-ec40691613ea"],
    wall: WYRMWAY_WALL,
    before: [37.25, 11.3, -734.25],
    beyond: [20.25, 11.3, -731.25],
};
/// The wall between them, a door that only they open.
const WYRMWAY_WALL: &str = "S_WYR_Wyrmway_AccessDoor_52b29031-e2aa-48b0-9a8f-62b6b64591f4";
/// A wall in the cavern behind it, some ten metres from where the party comes to.
const WYRMWAY_CAVERN: &str = "S_DOOR_WyrmwayReturnPoint_SecretSlidingWall_A_000_a61030a0-da9f-448f-b697-ec3df1d5e4f5";
/// The party stands behind the wall, or below already. (All of the cavern counts: the torches stand 27 m from its far wall. A mushroom picked up 20 m from it had the party counted out of it,
/// and it looked for a way back to the city from there, 2026-12-26.)
const THROUGH_THE_WALL: Done = Done::Either(&Done::AllNear(WYRMWAY_CAVERN, 24.0), &Done::Either(&Done::Near(WYRMWAY_IN, 20.0), &Done::Either(&BELOW, &ANSUR_DOWN)));
/// The Wyrmway's way in, behind it.
const WYRMWAY_IN: &str = "S_WYR_WyrmWay_DungeonEntrance_973100f8-670a-4194-9256-4bf2169bc8d5";
/// Where one comes out below.
const WYRMWAY_FOOT: &str = "S_WYR_Wyrmway_VB_Arrival_54b5a191-e83d-4cf5-9901-64705e74147a";
/// Balduran's statue, which asks who is worthy.
const WYRMWAY_STATUE: &str = "S_WYR_EntranceStatue_750036f3-7abc-41b8-8cd0-9b977500d5b3";
/// Set when it let the party pass.
const WYRMWAY_OPEN: &str = "WYR_Wyrmway_State_EntryOpened_d8cad828-82f3-4a9b-ad0d-6f1637792d4e";
/// Set when a trial was failed, which opens the way down as well.
const TRIAL_LOST: &str = "WYR_WyrmwayTrials_State_Failed_ffea8f23-3d08-4c57-9675-823a826b4357";
/// The murderer among Insight's three suspects.
const INSIGHT_GUILTY: &str = "S_WYR_InsightPuzzle_Suspect1_2d8b3b34-8856-4adc-8cde-349e1f281674";
/// Set when Insight was shown.
const INSIGHT_SHOWN: &str = "WYR_InsightPuzzle_State_Succeeded_379b403f-502a-e979-a3cc-f3bff8f83bed";
/// The black king of Strategy's board, to fall within two blows.
const BLACK_KING: &str = "S_WYR_Chess_King1_cd2393b5-fccc-4e0f-8592-16f85f078edf";
/// Set when Strategy was shown.
const STRATEGY_SHOWN: &str = "WYR_Chess_State_Succeeded_fe3b0e63-6f5f-4683-4fa9-3bca0f878470";
/// The painting of Justice's answer, the Cell (bg3.wiki, The Wyrmway: of its three paintings the thief jailed is the just one): hung in
/// the empty frame it wins the trial; broken, it fails it, which opens the way down too.
const JUSTICE_PAINTING: &str = "S_WYR_PaintingPuzzle_SolutionPainting3_38e88703-d24d-462e-8032-98a2d77465d4";
/// That painting as it hangs in the frame (off stage until it does).
const JUSTICE_HUNG: &str = "S_WYR_PaintingPuzzle_SolutionPainting3_Solved_9a7d7b30-c119-43d4-9408-2049283a1be1";
/// The empty frame by the judge.
const JUSTICE_FRAME: &str = "S_WYR_PaintingPuzzle_PaintingSlot_12834a10-c7f1-4ca5-9e66-13fe5f1d8c8a";
/// The shadow of a judge whose curse shrouds the paintings: none of them is taken while it is there (Act3_WYR_Wyrmway.txt).
const JUSTICE_JUDGE: &str = "S_WYR_PaintingShadow1_bbb26d9b-df5a-49a9-b63a-3db13317ba0d";
/// Set when the judge is gone.
const JUDGE_GONE: &str = "WYR_PaintingShadow1_State_Gone_e232d01e-02db-49b7-bfde-7b90dd7c36aa";
/// Justice is won (its painting hangs in the frame), or the way down is open.
const JUSTICE_DONE: Done = Done::Either(&Done::There(JUSTICE_HUNG), &WAY_DOWN);
/// The painting hung in the frame.
const JUSTICE_LAID: &[Laid] = &[(JUSTICE_PAINTING, JUSTICE_FRAME, "")];
/// The objective that hangs it, which breaking it waits on.
const HANG_JUSTICE: &str = "hang the painting of Justice";
/// The way down to the sanctum.
const SANCTUM_DOWN: &str = "S_WYR_Wyrmway_DoorDown_bea67866-f75a-4526-a9cc-750d0efa3153";
/// The sanctum's last statue, by its door.
const SANCTUM_STATUE: &str = "S_WYR_FinalRoomEntrance_Statue_Indestructible_3bcbf351-946b-4c72-b313-ce4b491b5902";
/// That door.
const SANCTUM_DOOR: &str = "S_WYR_Wyrmway_FinalRoomDoor_0462ed30-eb7e-4086-bb16-a17026e0c36a";
/// Ansur, the bronze dragon's bones.
const ANSUR: &str = "S_WYR_SkeletalDragon_67770922-5e0a-40c5-b3f0-67e8eb50493a";
/// Balduran's helmet, behind him.
const BALDURANS_HELMET: &str = "S_WYR_HelmetOfBalduran_36a4f0eb-1ac7-4fc5-87f5-f74ec49afec0";
/// The way down stands open, the trials passed or failed; or Ansur is beaten.
const WAY_DOWN: Done = Done::Either(&Done::Flag(TRIAL_LOST), &Done::Either(&Done::Flag("WYR_WyrmwayTrials_State_AllSucceeded_af019736-1d77-4609-a33b-dcd8360e5191"), &ANSUR_DOWN));
/// Set when Wyll chose the Blade of Avernus.
const WYLL_BLADE: &str = "GLO_Wyll_State_BladeOfAvernus_faeb73da-a609-dc56-7745-ac07f795c137";
/// Set when Wyll the hero says he stays the Blade of Frontiers (the choice is his own then, `CAMP_Ravengard`).
const WYLL_FRONTIERS: &str = "GLO_Wyll_State_BladeOfFrontiers_8c46322f-7965-94c7-1318-62c391f1c8f1";
/// Set when he chose the ducal seat.
const WYLL_DUKE: &str = "GLO_Wyll_State_GrandDuke_0e223e4d-be63-89f4-380f-5cc755817abd";

/// The party is in the Wyrmway (counted out of it, it went back to the torches from the dragon's hall, over and over: 2026-12-17): about its trials, or in the sanctum under them.
const BELOW: Done = Done::Either(&Done::Near(WYRMWAY_FOOT, 250.0), &Done::Either(&Done::Near(SANCTUM_STATUE, 120.0), &Done::Near(ANSUR, 150.0)));

/// Down to the dragon and back with Balduran's helmet.
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    // (bg3.wiki, Wyrmway: at the west end of the prison's corridor two dragons' heads flank a wall; lightning on both, and the wall is gone.)
    Objective {
        optional: true,
        needs: Some(&Done::Flag(WYRM_TOLD)),
        with: &[WYLL, GALE],
        rested: true,
        ..plain("light the Wyrmway's torches", "BGO_Main_A", Goal::Shock(&WYRMWAY_TORCHES), THROUGH_THE_WALL)
    },
    Objective {
        optional: true,
        needs: Some(&THROUGH_THE_WALL),
        with: &[WYLL],
        // (Done in the sanctum too, which lies far from the trials: counted not done there, the party went back up from the dragon to go
        // in once more, four times, and gave it up, and went to and fro between the torches and the way to the brain, 2026-12-17.)
        ..plain("go into the Wyrmway", "BGO_Main_A", Goal::Use(WYRMWAY_IN), Done::Either(&BELOW, &ANSUR_DOWN))
    },
    Objective {
        optional: true,
        needs: Some(&BELOW),
        with: &[WYLL],
        prefer: &["i think it means you", "i am worthy", "free the city's great protector"],
        avoid: &["leave", "what magic might be at work"],
        ..plain("answer Balduran's statue", "BGO_Main_A", Goal::Talk(WYRMWAY_STATUE), Done::Either(&Done::Flag(WYRMWAY_OPEN), &ANSUR_DOWN))
    },
    Objective {
        optional: true,
        needs: Some(&BELOW),
        with: &[WYLL],
        undo: &[TRIAL_LOST],
        ..plain("pass the trial of Insight", "BGO_Main_A", Goal::Attack(INSIGHT_GUILTY), Done::Either(&Done::Flag(INSIGHT_SHOWN), &WAY_DOWN))
    },
    // (50 hit points, weak to lightning; whoever is left standing after two blows is whole again and costs one of three lives.)
    Objective {
        optional: true,
        needs: Some(&BELOW),
        with: &[WYLL],
        undo: &[TRIAL_LOST],
        ..plain("pass the trial of Strategy", "BGO_Main_A", Goal::Attack(BLACK_KING), Done::Either(&Done::Flag(STRATEGY_SHOWN), &WAY_DOWN))
    },
    // (bg3.wiki, The Wyrmway: Remove Curse cast on the judge lifts the shroud off every painting; the Cell is hung in the empty frame. Fire
    // bolts at the painting, which fail the trial if anything does, were cast fifteen times and did nothing, 2026-12-17.)
    Objective {
        optional: true,
        needs: Some(&BELOW),
        with: &[WYLL],
        rested: true,
        ..plain("lift the judge's curse off the paintings", "BGO_Main_A", Goal::Cast("Target_RemoveCurse", JUSTICE_JUDGE), Done::Either(&Done::Flag(JUDGE_GONE), &JUSTICE_DONE))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Both(&BELOW, &Done::Flag(JUDGE_GONE))),
        with: &[WYLL],
        ..plain("take the painting of Justice", "BGO_Main_A", Goal::Take(JUSTICE_PAINTING), Done::Either(&Done::Held(JUSTICE_PAINTING), &JUSTICE_DONE))
    },
    Objective { optional: true, needs: Some(&Done::Both(&BELOW, &Done::Held(JUSTICE_PAINTING))), with: &[WYLL], ..plain(HANG_JUSTICE, "BGO_Main_A", Goal::Lay(JUSTICE_LAID), JUSTICE_DONE) },
    Objective {
        optional: true,
        needs: Some(&Done::Both(&BELOW, &Done::Either(&Done::GivenUp(HANG_JUSTICE), &Done::GivenUp("lift the judge's curse off the paintings")))),
        with: &[WYLL],
        rested: true,
        ..plain("break the painting of Justice", "BGO_Main_A", Goal::Attack(JUSTICE_PAINTING), WAY_DOWN)
    },
    // (The door down opens by itself once the trials are over; behind it a step takes whoever goes there to the sanctum.)
    Objective {
        optional: true,
        needs: Some(&Done::Both(&BELOW, &Done::Either(&WAY_DOWN, &Done::Opened(SANCTUM_DOWN)))),
        with: &[WYLL],
        ..plain("go down to the wyrm's sanctum", "BGO_Main_A", Goal::Reach(SANCTUM_STATUE, 8.0), Done::Either(&Done::Near(SANCTUM_STATUE, 60.0), &Done::Either(&Done::Near(ANSUR, 60.0), &ANSUR_DOWN)))
    },
    Objective {
        optional: true,
        needs: Some(&BELOW),
        with: &[WYLL],
        avoid: &["leave"],
        ..plain("have the sanctum's door opened", "BGO_Main_A", Goal::Talk(SANCTUM_STATUE), Done::Either(&Done::Opened(SANCTUM_DOOR), &ANSUR_DOWN))
    },
    Objective {
        optional: true,
        needs: Some(&BELOW),
        with: &[WYLL],
        rested: true,
        prefer: &["my father sent me - duke ulder ravengard", "i am no thrall, ansur", "i mean you no harm", "i never shy away"],
        avoid: &["this is tiresome", "answer the question, mind flayer", "try to scream", "search your mind"],
        focus: &["S_WYR_SkeletonDragon_Minion"],
        ..plain("wake and beat Ansur", "BGO_Main_A", Goal::Attack(ANSUR), ANSUR_DOWN)
    },
    Objective { optional: true, with: &[WYLL], ..plain("take Balduran's helmet", "BGO_Main_A", Goal::Take(BALDURANS_HELMET), Done::Held(BALDURANS_HELMET)) },
];

/// What Wyll will be: the Blade of Avernus, who stays with Karlach, not a duke who stays behind.
pub(in crate::play::story::walkthrough) const CHOICE: &[Objective] = &[Objective {
    optional: true,
    needs: Some(&ANSUR_DOWN),
    with: &[WYLL],
    prefer: &["battle with ansur", "a hero, not a", "dangerous influence", "follow your heart", "blade of avernus", "i am the blade of frontiers"],
    avoid: &["grand duke", "can't refuse such", "can't turn down", "lust for power", "just want this tadpole gone", "the blade of frontiers is dead"],
    undo: &[WYLL_DUKE],
    ..plain("hear what Wyll will be", "CTY_Main_A", Goal::Nights, Done::Either(&Done::Either(&Done::Flag(WYLL_BLADE), &Done::Flag(WYLL_FRONTIERS)), &Done::Unset(DUKE_IN_CAMP)))
}];
