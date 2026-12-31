//! The Steel Watch's Foundry (Act3b_LOW_SteelWatchFoundry.txt): its workroom freed, its Titan beaten, and the whole of it blown up by Zanner
//! Toobin's hand. With him and most of the Gondians alive, and eight of the thirteen out of the Iron Throne, a Steel Watcher stands by the
//! party in the last battle. A fallen Banite's motivator burns every collared Gondian two rounds after it drops: the fight
//! itself sees to it that it is taken apart (`play::combat::arts::fuses`).

use super::super::act3::THRONE_GONE;
use super::super::{plain, Done, Goal, Objective, ASTARION};

/// Zanner Toobin, the Gondians' eldest, who built the Steel Watch and can end it.
const TOOBIN: &str = "S_LOW_GondianWorker08_Leader_3607ec31-f939-41aa-a7d2-e32f8c46979d";
/// Set when the Foundry is destroyed, and with it every Steel Watcher.
const FOUNDRY_GONE: Done = Done::Flag("LOW_SteelWatchFoundry_State_Destroyed_cdfffe24-5082-4e41-b7c2-f1fef6da3a8a");
/// Set when a motivator burnt the Gondians in their collars.
const COLLARS_BURNT: &str = "LOW_SteelWatchFoundry_State_KillSwitchKilledGondians_8930425e-fa90-41b2-a222-67eacf8753f5";
/// Set when more than half of the Foundry's Gondians are dead.
const GONDIANS_DEAD: &str = "LOW_SteelWatchFoundry_State_MajorityGondiansDead_74e0d621-1910-4661-821b-b0ca522b3abe";
/// Set when Toobin is dead for good.
const TOOBIN_DEAD: &str = "LOW_SteelWatchFoundry_State_FundangoPermadefeated_8fbcef5a-d738-4a7a-be04-58e6ae551b9b";
/// Set when the Banites who came to the workroom after the Throne are beaten.
const WORKROOM_FREE: Done = Done::Either(&Done::Flag("LOW_SteelWatchFoundry_State_PostIRNWorkroomBaneitesDefeated_1c0a4b23-9bc2-4d25-9c89-c066ee42f6c7"), &FOUNDRY_GONE);
/// Set when Toobin has been told how his daughter fares.
const TOOBIN_TOLD: &str = "LOW_SteelWatchFoundry_State_ReportedToToobin_f23820a0-e614-475a-9fd4-4ff8920b6ffc";
/// Set while Toobin follows the party.
const TOOBIN_FOLLOWS: &str = "LOW_SteelWatchFoundry_State_FundangoFollower_a3021d6d-9cc1-3545-54f3-53a35d44d89b";
/// Set while he waits before the control centre, brought along before its Titan is beaten.
const TOOBIN_WAITS: Done = Done::Flag("LOW_SteelWatchFoundry_State_FundangoWaitingInBrainRoom_4db9b98c-8867-4cc3-8371-47dc227ab044");
/// Set when he stands at the switchboard.
const TOOBIN_READY: Done = Done::Flag("LOW_SteelWatchFoundry_State_FundangoBySwitchBoard_d4ba6a0d-8233-4fdc-999b-8c75d598a375");
/// The gate in the fence about the Foundry's yard, locked till the workers walk out (a hard lock, 20).
const FENCE_GATE: &str = "S_LOW_FoundryFenceGateFront_2a65f70a-40a1-42e2-bff1-100c3a7fc506";
/// The Foundry's front door behind it, locked as long.
const FRONT_DOOR: &str = "S_LOW_FoundryFrontDoor_98556121-7aba-4b50-9336-e183b9906650";
/// The Security Office's door, behind the workroom.
const FOUNDRY_OFFICE: &str = "S_LOW_SecurityOfficeDoor02_49fe647b-5f63-4511-8e77-3ff3b199a17d";
/// The key to the control centre, on the leader of the Banites below.
const CENTRE_KEY: &str = "S_LOW_KeyToControlCentre_a7a31259-8e33-4fb7-810b-028de14b3571";
/// That leader.
const CENTRE_KEEPER: &str = "S_LOW_BaneiteOfficer10_Leader_a2db5bf9-03a9-408e-971f-fc63741308bb";
/// He is dead: the halls about the laboratory are free.
pub(in crate::play::story::walkthrough) const KEEPER_DEAD: Done = Done::Dead(CENTRE_KEEPER);
/// The control centre's door.
const CENTRE_DOOR: &str = "S_LOW_DoorToControlCentre_cc6552ec-c827-4708-bc18-9fe54b96a507";
/// Set when the Titan and the watchers by it are beaten.
const TITAN_DOWN: Done = Done::Either(&Done::Flag("LOW_SteelWatchFoundry_State_ControlCentreWatchersDefeated_c4eb7726-fdb8-4e53-84a3-9ec1e955d154"), &FOUNDRY_GONE);
/// The machine's switchboard, at the far end of the control centre.
const SWITCHBOARD: &str = "S_LOW_NeuralSwitchboard_b8d9d7e5-dd97-4946-83e3-66ae22cd7a81";
/// Whoever of the laboratory's Banites is struck first: their leader and the two other priests, whose auras wither the Gondians about them
/// (two hundred of the four hundred points that killed most of the Gondians in the second round, 2026-12-17).
const PRIESTS: &[&str] = &["S_LOW_BaneiteOfficer10_Leader", "S_LOW_BaneiteOfficer09", "S_LOW_BaneiteOfficer07"];
/// What undoes the Foundry: the Gondians burnt or dead, or Toobin.
const FOUNDRY_LOST: &[&str] = &[COLLARS_BURNT, GONDIANS_DEAD, TOOBIN_DEAD];

/// The Foundry, from the workroom to its end.
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    // (Both are picked, as players do while the watcher before them is round the corner; a lock is only picked where the step is done by its
    // opening. Without these the way to the workroom ended 36 m short of it, behind them, 2026-12-21.)
    // (The watcher goes its rounds: seen at the lock, the party comes back to it, and gives it up no more, 2026-12-30.)
    Objective {
        needs: Some(&THRONE_GONE),
        optional: true,
        unwatched: true,
        with: &[ASTARION],
        ..plain("pick the gate in the Foundry's fence", "CTY_Main_A", Goal::Use(FENCE_GATE), Done::Either(&Done::Opened(FENCE_GATE), &WORKROOM_FREE))
    },
    Objective {
        needs: Some(&THRONE_GONE),
        optional: true,
        unwatched: true,
        with: &[ASTARION],
        ..plain("pick the Foundry's front door", "CTY_Main_A", Goal::Use(FRONT_DOOR), Done::Either(&Done::Opened(FRONT_DOOR), &WORKROOM_FREE))
    },
    Objective {
        needs: Some(&THRONE_GONE),
        rested: true,
        prefer: &["no more", "free you"],
        guard: &[TOOBIN],
        undo: FOUNDRY_LOST,
        ..plain("free the Foundry's workroom", "CTY_Main_A", Goal::Reach(TOOBIN, 6.0), WORKROOM_FREE)
    },
    Objective {
        optional: true,
        prefer: &["she is - don't worry", "i got everyone out", "your daughter wasn't one of them", "she survived", "not yet"],
        avoid: &["safe and sound", "didn't make it", "i don't need you", "let's finish this", "let's go"],
        undo: FOUNDRY_LOST,
        ..plain("tell Toobin that his daughter lives", "CTY_Main_A", Goal::Talk(TOOBIN), Done::Either(&Done::Flag(TOOBIN_TOLD), &FOUNDRY_GONE))
    },
    Objective { ..plain("open the Foundry's security office", "CTY_Main_A", Goal::Use(FOUNDRY_OFFICE), Done::Either(&Done::Opened(FOUNDRY_OFFICE), &TITAN_DOWN)) },
    // (From the office a plain door at (-327, -149) leads down to the laboratory. It has no name in the story: where no walk is found, the
    // lift does it, called by `S_LOW_ElevatorLever_9bffd091-34f5-4f86-9530-3c3eff20a13a` in the office's gallery and worked by
    // `S_LOW_WorkRoomElevator_Lever_ed121edc-6bad-4be9-8fd6-badce076f1e3`: Goal::Ride(that, &[the call]).)
    // (Gone into rested: thirteen Banites, the fight of the Foundry lost most often, and the workroom's before it leaves the healer without a spell, 2026-12-31.)
    Objective {
        rested: true,
        focus: PRIESTS,
        undo: FOUNDRY_LOST,
        ..plain("take the control centre's key from the Banites' leader", "CTY_Main_A", Goal::Attack(CENTRE_KEEPER), Done::Either(&Done::Dead(CENTRE_KEEPER), &TITAN_DOWN))
    },
    Objective { focus: PRIESTS, undo: FOUNDRY_LOST, ..plain("take the control centre's key", "CTY_Main_A", Goal::Take(CENTRE_KEY), Done::Either(&Done::Held(CENTRE_KEY), &TITAN_DOWN)) },
    // (Without the key in the hand of the one who opens it the door asks for a roll of 30, and its handle rings the alarm.)
    Objective {
        prefer: &["open it with the key"],
        avoid: &["door handle", "pick the lock"],
        undo: FOUNDRY_LOST,
        ..plain("unlock the Foundry's control centre", "CTY_Main_A", Goal::Use(CENTRE_DOOR), Done::Either(&Done::Opened(CENTRE_DOOR), &TITAN_DOWN))
    },
    // (Asked along on the way in from the night's rest, past the workroom he waits in: before the centre he stops by himself, and once the Titan is down he walks to the board unasked. Fetched
    // after that fight, he cost a walk of 165 m back and as much again to the board, 2026-12-31: "a lot of walking back forth fix it", the user.)
    Objective {
        stays: true,
        rested: true,
        prefer: &["let's finish this", "let's go", "she is - don't worry", "your daughter wasn't one of them", "got everyone out", "not leaving you behind"],
        avoid: &["not yet", "i don't need you", "didn't make it", "safe and sound"],
        undo: FOUNDRY_LOST,
        ..plain(
            "fetch Toobin to the switchboard",
            "CTY_Main_A",
            Goal::Talk(TOOBIN),
            Done::Either(&Done::Either(&Done::Flag(TOOBIN_FOLLOWS), &TOOBIN_WAITS), &Done::Either(&TOOBIN_READY, &FOUNDRY_GONE)),
        )
    },
    // (Watchers near their end blow themselves up: the party stands apart. Lightning and bludgeoning hurt them most.)
    Objective { rested: true, focus: &["S_LOW_SteelWatcher_Prototype"], undo: FOUNDRY_LOST, ..plain("beat the Steel Watcher Titan", "CTY_Main_A", Goal::Reach(SWITCHBOARD, 25.0), TITAN_DOWN) },
    // (No map till he is there: a journey by it sends him back. Come with him into the centre, he walks to the board by himself.)
    Objective {
        stays: true,
        sleepless: true,
        guard: &[TOOBIN],
        undo: FOUNDRY_LOST,
        ..plain("bring Toobin to the switchboard", "CTY_Main_A", Goal::Reach(SWITCHBOARD, 5.0), Done::Either(&Done::Either(&TOOBIN_READY, &FOUNDRY_GONE), &Done::Unset(TOOBIN_FOLLOWS)))
    },
    Objective {
        optional: true,
        prefer: &["do it"],
        avoid: &["not yet"],
        ..plain(
            "have Toobin destroy the Foundry",
            "CTY_Main_A",
            Goal::Talk(TOOBIN),
            Done::Either(&FOUNDRY_GONE, &Done::Unset("LOW_SteelWatchFoundry_State_FundangoBySwitchBoard_d4ba6a0d-8233-4fdc-999b-8c75d598a375")),
        )
    },
    // (Should he not come: the code word, once both books are read, his own notes in his pocket and "The Many Faces of Gond" in the
    // laboratory's study at (-1941, 442). One very easy roll, asked again when lost.)
    Objective {
        guided: true,
        prefer: &["recall the code", "nebelun", "do it", "just glad it's over", "won't let you hurt", "suffered enough"],
        avoid: &["press a button", "you owe me", "must die for the city", "this is it for you", "you got what you wanted"],
        ..plain("overload the Steel Watch's switchboard", "CTY_Main_A", Goal::Use(SWITCHBOARD), FOUNDRY_GONE)
    },
];
