//! Moonrise's prison: Minthara under the mind flayer's torturers, and beside her the tieflings and the gnomes the cult holds there (the
//! quests `HAV_SaveTieflingPrisoners` and `MOO_GnomeRescue`, closed for good once the Nightsong is freed unless `MOO_Jailbreak_State_Over`
//! is set: `Act2_HAV_Journal.txt`, `Act2_MOO_Journal2.txt`).
//!
//! The way coded is the wiki's safest, "clear the prison first" (bg3.wiki/wiki/Rescue_the_Tieflings, Rescue_Wulbren): Minthara first (her
//! torturers are the fight of her step), then the warden, the guards and the scrying eyes struck down, then the prisoners spoken to through
//! their bars and their cells opened by the levers by the cell gates (`Act2_MOO_Prison.txt`: the levers are the warden's, and open and close
//! their gates; `Act2_MOO_Jailbreak.txt`: an open cell sends every prisoner of it out by the road, the way of `PrisonEscape`, with no tool and
//! no boat). The party then stays in the prison till the jailbreak is over: once it has begun, a party that is out of both of the towers'
//! triggers at once (the map, a night's rest, Minthara walked out) leaves the rest of the prisoners to be killed
//! (`PROC_MOO_Jailbreak_KillRemainingPrisoners`). Minthara is walked out last of all. The freed come back to the Last Light Inn
//! (`PROC_HAV_SavingPrisoners_ReturnPendingEscapees`, at the jailbreak's end), where each has a reward to give.
//!
//! Nothing here sets `MOO_MoonriseTower_State_Outcast` (only Ketheric's hall does: `Act2_MOO_Audience.txt`, `Act2_MOO_Execution.txt`), so
//! the other steps carry no undo for it. The warden's hammer is left where it lies (trespass in his office), and no tool is given to the
//! gnomes (their digging sends them to the tieflings' wall and on to the boat, a longer road than the one the levers open).

use super::*;

/// Wulbren, the gnome of the cells.
const WULBREN: &str = "S_GLO_Wulbren_2d70edbf-1a70-4047-8099-48f3e75d93bf";
/// Lia, Rolan's sister (the first of the tieflings the party speaks to).
const LIA: &str = "S_GLO_ProdigySister_44d09b0b-0568-456c-b18d-559a0a3f981d";
/// Barcus, the gnome who sent the party to Wulbren, and waits at the Last Light Inn.
const BARCUS: &str = "S_FOR_UnfortunateGnome_6e45a00b-bad2-40bb-9403-147b9e92d976";
/// Alfira, the tieflings' bard, at the Last Light Inn.
const ALFIRA: &str = "S_DEN_Bard_4a405fba-3000-4c63-97e5-a8001ebb883c";
/// Rolan, the tieflings' prodigy, at the Last Light Inn.
const ROLAN: &str = "S_GLO_Prodigy_b6a3a9e9-b6eb-4c19-ab3f-4c431178fe1b";
/// Bex, the young lover waiting at the Last Light Inn.
const BEX: &str = "S_GLO_YoungLover_02_dcf597c0-36c5-4c81-957a-6fe9fca50a68";
/// Everyone held in the cells (kept alive: none may die).
const PRISONERS: &[&str] = &[
    WULBREN,
    "S_GLO_GnomePrisoner_001_4fbd62e8-a486-471e-8a65-00966b058dd5",
    "S_GLO_GnomePrisoner_002_c9a7d921-bef0-4829-8792-d48c529daee5",
    LIA,
    "S_GLO_ProdigyBrother_d0187724-c0e2-4019-a01d-a03ee8153f1b",
    "S_DEN_Tiefling_010_23129d6c-8d39-4a4c-a4f6-cfc6637b597c",
    "S_GLO_YoungLover_01_dd9178e7-1e3f-43bc-8a38-666dfcac7d0c",
];
/// The warden of the prison.
const WARDEN: &str = "S_MOO_PrisonWarden_66b3e4c0-2f82-4c0a-9333-73a5194f88c7";
/// The gnomes' cell gate, and the lever by it (the warden's).
const GNOME_GATE: &str = "S_MOO_CellGate_002_35fbdc57-b803-4edb-879f-f678bad6c446";
/// The lever of the gnomes' cell.
const GNOME_LEVER: &str = "S_MOO_CellLever_002_440d8188-fa15-417c-934e-e32f2ea88de2";
/// The tieflings' cell gate.
const TIEFLING_GATE: &str = "S_MOO_CellGate_004_9758a245-c314-4099-94a5-506267cf2a1d";
/// The lever of the tieflings' cell.
const TIEFLING_LEVER: &str = "S_MOO_CellLever_004_9161bdf9-82d8-455e-b4fc-aa831fe29c4d";
/// Where the party waits by the cells for the prisoners to be gone (the ground outside the tieflings' cell, not the cell itself).
const BY_THE_CELLS: &str = "S_MOO_CloseToTieflingsArea_002_00eaf664-f945-467a-8c63-9c8961d544c3";
/// Set when the first of the prisoners takes the way out: from then on the party must stay till the jailbreak is over.
const JAILBREAK_STARTED: &str = "MOO_Jailbreak_Event_StartedJailbreak_4f376a54-949f-433c-b079-4ec14239ee6d";
/// The flag set once every prisoner is out of the prison or dead.
const JAILBREAK_OVER_FLAG: &str = "MOO_Jailbreak_State_Over_ce186cbb-3c45-8cb1-cc4a-b64196290ec3";
/// Set once every prisoner is out of the prison or dead.
const JAILBREAK_OVER: Done = Done::Flag(JAILBREAK_OVER_FLAG);
// (The thanks come once the jailbreak is over, and only then, the freed being back at the Last Light Inn. Done as no jailbreak was made, they ended without it, and the
// journal took a quest lost for good for a won one; held before it, they came to nothing, again and again, 2026-12-20: "now it is looping in last light".)

/// The party is of the level the prison asks (8): the jailbreak's steps in it wait for that, as the rest of the prison's visit does, and the party grinds the first
/// seven levels' quests for it (the user, 2026-12-20: "moonrise prison level 8 is correct", "still going moonrise prison before level 8 and reverting saves fix it.
/// please just grind all quests from 1-7": the steps were taken at 7, the party shut in the prison pocket and a save loaded, twice).
const PRISON_READY: Done = Done::PartyLevel(super::trip::PRISON_LEVEL);

/// Whether the objective `name` is one of the jailbreak's (and of the thanks at Last Light after it): the steps that wait for the prison's level, with no exception.
pub(crate) fn is_of_the_jailbreak(name: &str) -> bool {
    LINE.iter().any(|o| o.name == name)
}

/// Whether the prisoners are still owed their jailbreak: the Nightsong's fate is not decided, the jailbreak not over, and one held in the cells lives. The step into
/// the pool to the Shadowfell is barred meanwhile (see `gate::pool_barred`): the fate decided has the cult kill whoever is left in the cells.
pub(crate) fn captives_owed(player: &crate::play::Player) -> Result<bool, crate::bridge::BridgeError> {
    if player.bridge.flag(NIGHTSONG_FATE, crate::play::story::NULL_GUID)? || player.bridge.flag(JAILBREAK_OVER_FLAG, crate::play::story::NULL_GUID)? {
        return Ok(false);
    }
    for who in PRISONERS {
        if !player.bridge.is("IsDead", who)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the prisoners' chance is gone: the Nightsong's fate is decided (which has the cult kill all that are left in the cells,
/// `PROC_MOO_Jailbreak_KillRemainingPrisoners`), no jailbreak was made, and one held in the cells is dead. (The user, 2026-12-20: "i want as many allies
/// alive as possible": Wulbren, two gnomes, Lia, Cal, a tiefling and Danis were all dead in a game whose party had passed the prison before the jailbreak
/// was coded; the save from before the pool is loaded for them.)
pub(crate) fn chance_lost(player: &crate::play::Player) -> Result<bool, crate::bridge::BridgeError> {
    if !player.bridge.flag(NIGHTSONG_FATE, crate::play::story::NULL_GUID)? || player.bridge.flag(JAILBREAK_OVER_FLAG, crate::play::story::NULL_GUID)? {
        return Ok(false);
    }
    for who in PRISONERS {
        if player.bridge.is("IsDead", who)? {
            return Ok(true);
        }
    }
    Ok(false)
}
/// The jailbreak is over, or its time is: the Nightsong's fate decided purges the prison and closes both quests.
const JAILBREAK_END: Done = Done::Either(&JAILBREAK_OVER, &Done::Flag(NIGHTSONG_FATE));
/// The reward barcus gave (set in his talk with Wulbren).
const BARCUS_THANKED: &str = "HAV_WrootRequest_Event_GaveGift_7b1df8d9-36e9-2de8-3a77-1f1a8c6ff32e";
/// The reward Wulbren gave at Last Light.
const WULBREN_THANKED: &str = "HAV_WrootRequest_Event_WulbrenReward_b313886a-456f-d0bc-8900-0b9ce242717e";
/// Set once Rolan and his brother and sister were gathered and he had thanked the party.
const ROLAN_THANKED: &str = "HAV_ProdigyLament_State_ReunionDone_d71cdc91-884a-c64d-81b7-81a3b43c5270";
/// Set once Bex gave her cookies.
const BEX_THANKED: &str = "HAV_LoneLover_Event_GiveCookies_c5065617-08c1-a514-c509-2d00f3038b42";

/// A lever of the cell block, in the middle of it: what the party's place in the prison is measured from, beside the torturers' room.
const CELL_BLOCK: &str = "S_MOO_CellLever_002_440d8188-fa15-417c-934e-e32f2ea88de2";
/// The party is down in the prison: about the torturers' room or in the cell block. (By the torturers' room alone, 80 m about it, the cell block's far half was not
/// the prison: the host, sent to the second guard there, was 82 m off, sent back to the stairs, 80 m off again and sent to the guard, to and fro every two seconds,
/// 2026-12-20: "now its just there walking back and forth".)
const DOWN_THERE: Done = Done::Either(&Done::Near(MIND_TORTURER, 80.0), &Done::Near(CELL_BLOCK, 50.0));

/// Struck down: one of those who guard the prison (`DB_MOO_Jailbreak_PendingGuards`: the warden, two guards, three of the warehouse and three scrying
/// eyes that see every crime), each done with once dead or the jailbreak is over. Nobody leaves the prison, rests or travels meanwhile.
macro_rules! strike {
    ($name:literal, $who:expr) => {
        Objective {
            optional: true,
            needs: Some(&PRISON_READY),
            stays: true,
            sleepless: true,
            guard: &[MINTHARA],
            ..plain($name, "SCL_Main_A", Goal::Attack($who), Done::Either(&Done::Dead($who), &JAILBREAK_END))
        }
    };
}

/// A cell's lever, pulled once (the lever opens and closes its gate: a second pull would shut it).
macro_rules! lever {
    ($name:literal, $lever:expr, $gate:expr) => {
        Objective {
            optional: true,
            needs: Some(&PRISON_READY),
            stays: true,
            sleepless: true,
            guard: PRISONERS,
            ..plain($name, "SCL_Main_A", Goal::UseOnce($lever), Done::Either(&Done::Opened($gate), &JAILBREAK_END))
        }
    };
}

/// The journey back to the first act's lands to grow to the prison's level, once, where the party stands short of it with the captives still owed (a step of the
/// line: it stops there till it is made; the party comes back by the line's own way back once the first act's lands hold nothing more).
const CAPTIVES: Objective = Objective {
    once: true,
    ..plain(
        super::trip::CAPTIVES_TRIP,
        "SCL_Main_A",
        Goal::Travel("Blighted Village"),
        Done::Either(&Done::LeftLevel("SCL_Main_A"), &Done::Either(&PRISON_READY, &Done::Either(&JAILBREAK_END, &Done::Dead(WULBREN)))),
    )
};
/// What grows the party at the cursed lands to the prison's level, where the journey back has been made and the first act's lands gave all they had: the hunts there.
/// (Optional, so that a hunt with no prey left is retaken twice at most, and not at every tick, as the party stood in the Gauntlet of Shar, 2026-12-20: "fix the time
/// wasting at gauntlet of shar".)
const GROW_FOR_THE_CAPTIVES: Objective = Objective { optional: true, ..plain("grow to level 8 for the prison's captives", "SCL_Main_A", Goal::Hunt, PRISON_READY) };

/// Minthara's rescue and the jailbreak around it, then the Last Light's thanks.
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    CAPTIVES,
    GROW_FOR_THE_CAPTIVES,
    Objective {
        optional: true,
        undo: &[MOONRISE_OUTCAST],
        ..plain(MOONRISE_VISIT[2], "SCL_Main_A", Goal::Use(PRISON_DOOR), Done::Either(&Done::Near(MIND_TORTURER, 80.0), &Done::Either(&Done::Flag(DROW_FOLLOWING), &DROW_SETTLED)))
    },
    Objective {
        optional: true,
        rested: true,
        prefer: &["handle this prisoner", "reshaped her", "fake obedience", "strike the guards down", "putting a stop", "come. we'd better move"],
        avoid: &["erase her", "finish her", "wait here"],
        guard: &[MINTHARA],
        undo: &[DROW_PACIFIED, MOONRISE_OUTCAST],
        ..plain(MOONRISE_VISIT[3], "SCL_Main_A", Goal::Talk(MIND_TORTURER), Done::Either(&Done::Flag(DROW_FOLLOWING), &DROW_SETTLED))
    },
    // (Back down to the prison for the captives, by the map where the party stands elsewhere: the steps below stay in the prison and are not walked to by the map,
    // and the party stood in the Gauntlet of Shar with no way to them, 2026-12-20: "its not even moving at all". Minthara's own steps above are done once she is out.)
    // (Held: not a side matter that waits for a journey owed it while what lies near is done, as the host stood in the Gauntlet with the steps below tried at every tick.)
    Objective {
        optional: true,
        held: true,
        needs: Some(&PRISON_READY),
        ..plain("go back down to Moonrise's prison for its captives", "SCL_Main_A", Goal::Use(PRISON_DOOR), Done::Either(&DOWN_THERE, &Done::Either(&JAILBREAK_END, &Done::Dead(WULBREN))))
    },
    // (She follows the party through the rest. The guards go first: a prisoner spoken to under their eyes, or a cell opened, is a crime
    // they act on, and they spot her on the way out. The torturers' fight is hers; these are the cell block's: the two guards in front of
    // the cells and the warden, the warehouse's, the three eyes. The wiki: "kill the Warden, all the Scrying Eyes and the two guards: no
    // other guards turn hostile".)
    strike!("strike down the prison's first guard", "S_MOO_PrisonGuard_002_0cf357ec-268c-4779-92ad-8d6c7de437d1"),
    strike!("strike down the prison's second guard", "S_MOO_PrisonGuard_004_107c72ca-2a4f-477d-a315-deeea3eea49e"),
    strike!("strike down the prison's warden", WARDEN),
    strike!("strike down the prison's first scrying eye", "S_MOO_PrisonEye_A_fe9333ab-2bbe-4624-978e-56ca9b4c58da"),
    strike!("strike down the prison's second scrying eye", "S_MOO_PrisonEye_B_9bea6db5-8e9a-4277-9813-823b45248022"),
    strike!("strike down the prison's third scrying eye", "S_MOO_PrisonEye_C_89e223c3-52e8-4bbf-9a75-47cbb0b6b65e"),
    strike!("strike down the warehouse's first guard", "S_MOO_WarehouseGuard_000_d161fc7f-801c-463c-bdbd-f638c8499361"),
    strike!("strike down the warehouse's second guard", "S_MOO_WarehouseGuard_001_30de3349-7bcb-4a6e-be2e-3ae7a4c89e6a"),
    strike!("strike down the warehouse's third guard", "S_MOO_WarehouseGuard_002_8360ec17-f888-4745-8b22-351feadb86d1"),
    // (Spoken to through the bars: "I've had better days", "I was planning on rescuing you". The quests open with the talks: `FoundPrisoners`,
    // `FoundGnomePrisoners`.)
    Objective {
        optional: true,
        needs: Some(&PRISON_READY),
        stays: true,
        sleepless: true,
        prefer: &["rescuing you", "have a little faith", "the gnomes have a plan", "had better days"],
        avoid: &["not getting any help", "enjoy your cell", "fight our way out"],
        guard: PRISONERS,
        ..plain("find the tieflings in Moonrise's prison", "SCL_Main_A", Goal::Talk(LIA), Done::Either(&Done::Step("HAV_SaveTieflingPrisoners", "FoundPrisoners"), &JAILBREAK_END))
    },
    // (No tool is given him: the levers open his cell on their own, and a tool sends the gnomes to dig for the tieflings' wall instead.)
    Objective {
        optional: true,
        needs: Some(&PRISON_READY),
        stays: true,
        sleepless: true,
        prefer: &["here to help you escape", "barcus told me", "help you escape"],
        avoid: &["on your own", "don't have time", "promise nothing", "fight our way out", "found this hammer"],
        guard: PRISONERS,
        ..plain("find Wulbren in Moonrise's prison", "SCL_Main_A", Goal::Talk(WULBREN), Done::Either(&Done::Step("MOO_GnomeRescue", "FoundGnomePrisoners"), &JAILBREAK_END))
    },
    lever!("open the gnomes' cell by its lever", GNOME_LEVER, GNOME_GATE),
    lever!("open the tieflings' cell by its lever", TIEFLING_LEVER, TIEFLING_GATE),
    // (Not optional, and done at once where no cell was opened: the party stays till `MOO_Jailbreak_State_Over`, which comes as the last of them
    // is out of the prison and gone down the road. A party that is out of the towers' triggers before that leaves them to die.)
    Objective {
        stays: true,
        sleepless: true,
        guard: PRISONERS,
        ..plain("see the prisoners out of Moonrise's prison", "SCL_Main_A", Goal::Reach(BY_THE_CELLS, 12.0), Done::Either(&JAILBREAK_END, &Done::Unset(JAILBREAK_STARTED)))
    },
    // (Walked, never by the map or the camp: they follow on foot only.)
    Objective {
        optional: true,
        stays: true,
        prefer: &["find your camp", "go to my camp"],
        avoid: &["on your own", "out of my way", "kill you", "will die"],
        guard: &[MINTHARA],
        undo: &[MOONRISE_OUTCAST],
        ..plain(MOONRISE_VISIT[4], "SCL_Main_A", Goal::Reach(DROW_ESCAPE, 4.0), Done::Either(&Done::Unset(DROW_FOLLOWING), &DROW_SETTLED))
    },
    // The thanks at the Last Light Inn, where the freed were sent back to as the jailbreak ended: the road on from Moonrise leads there.
    Objective {
        optional: true,
        needs: Some(&JAILBREAK_OVER),
        ..plain("take Barcus's thanks at the Last Light Inn", "SCL_Main_A", Goal::Talk(BARCUS), Done::Either(&Done::Flag(BARCUS_THANKED), &Done::Dead(BARCUS)))
    },
    Objective {
        optional: true,
        needs: Some(&JAILBREAK_OVER),
        ..plain("take Wulbren's thanks at the Last Light Inn", "SCL_Main_A", Goal::Talk(WULBREN), Done::Either(&Done::Flag(WULBREN_THANKED), &Done::Dead(WULBREN)))
    },
    Objective {
        optional: true,
        needs: Some(&JAILBREAK_OVER),
        prefer: &["being a hero", "sheer dumb luck"],
        avoid: &["killing everyone", "didn't make it", "leave"],
        ..plain(
            "hear Alfira's thanks with her tieflings back",
            "SCL_Main_A",
            Goal::Talk(ALFIRA),
            Done::Either(&Done::Step("HAV_SaveTieflingPrisoners", "GotBardBigReward"), &Done::Either(&Done::Step("HAV_SaveTieflingPrisoners", "GotBardSmallReward"), &Done::Dead(ALFIRA))),
        )
    },
    Objective {
        optional: true,
        needs: Some(&JAILBREAK_OVER),
        prefer: &["don't mention it", "anything to add", "we're all safe"],
        avoid: &["last time i risk", "who is paying me", "getting captured was stupid", "should be grateful"],
        ..plain("hear Rolan's thanks with his brother and sister back", "SCL_Main_A", Goal::Talk(ROLAN), Done::Either(&Done::Flag(ROLAN_THANKED), &Done::Dead(ROLAN)))
    },
    Objective {
        optional: true,
        needs: Some(&JAILBREAK_OVER),
        prefer: &["wanted to help", "the right thing", "come here"],
        avoid: &["convenient", "for the experience", "get too comfortable"],
        ..plain(
            "hear Bex's thanks with Danis back",
            "SCL_Main_A",
            Goal::Talk(BEX),
            Done::Either(&Done::Flag(BEX_THANKED), &Done::Either(&Done::Step("HAV_SaveTieflingPrisoners", "GotLoverReward"), &Done::Dead(BEX))),
        )
    },
];
