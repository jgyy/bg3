//! Moonrise's prison: Minthara under the mind flayer's torturers, and beside her the tieflings and the gnomes the cult holds there (the
//! quests `HAV_SaveTieflingPrisoners` and `MOO_GnomeRescue`, closed for good once the Nightsong is freed unless `MOO_Jailbreak_State_Over`
//! is set: `Act2_HAV_Journal.txt`, `Act2_MOO_Journal2.txt`).
//!
//! The way coded is the wiki's safest, "clear the prison first" (bg3.wiki/wiki/Rescue_the_Tieflings, Rescue_Wulbren): Minthara first (her
//! torturers are the fight of her step), then the docks' guards, the cell block's guards and its scrying eyes struck down (not the warden: no walk leads onto
//! her platform over the pit, and she sees neither the cells nor the door the freed leave by), then the prisoners spoken to through
//! their bars and their cells opened by hand, the gates' locks picked (`Act2_MOO_Prison.txt`: the levers that open and close the gates are
//! the warden's, on his platform over the pit, where no walk leads; `Act2_MOO_Jailbreak.txt`: an open cell sends every prisoner of it out by
//! the road, the way of `PrisonEscape`, with no tool and no boat). That road leads up out of the prison to the towers' docks, and the freed are gone only from the docks' far end
//! (`PROC_MOO_Jailbreak_RoadEscape`, `S_MOO_Jailbreak_DocksDisappearPos`): the game moves them on only while one of the party is about, so the
//! party follows them out to the docks and stands by them there till they are gone. (Waited for by the cells, they stood at the docks for good, all seven on one
//! spot 840 m from the party, the jailbreak begun and never over, 2026-12-20.) The party stays in the towers till the jailbreak is over: once
//! it has begun, a party that is out of both of the towers' triggers at once (the map, a night's rest, Minthara walked out) leaves the rest of
//! the prisoners to be killed (`PROC_MOO_Jailbreak_KillRemainingPrisoners`; the docks lie in the towers' own). Minthara is walked out last of
//! all. The freed come back to the Last Light Inn (`PROC_HAV_SavingPrisoners_ReturnPendingEscapees`, at the jailbreak's end), where each has a
//! reward to give.
//!
//! Nothing here sets `MOO_MoonriseTower_State_Outcast` (only Ketheric's hall does: `Act2_MOO_Audience.txt`, `Act2_MOO_Execution.txt`), so
//! the other steps carry no undo for it. The warden's hammer is left where it lies (trespass in his office), and no tool is given to the
//! gnomes (their digging sends them to the tieflings' wall and on to the boat, a longer road than the one the levers open).

use super::*;

/// Wulbren, the gnome of the cells.
const WULBREN: &str = "S_GLO_Wulbren_2d70edbf-1a70-4047-8099-48f3e75d93bf";
/// Lia, Rolan's sister (the first of the tieflings the party speaks to).
const LIA: &str = "S_GLO_ProdigySister_44d09b0b-0568-456c-b18d-559a0a3f981d";
/// The two of Wulbren's gnomes who share his cell.
const HIS_GNOMES: [&str; 2] = ["S_GLO_GnomePrisoner_001_4fbd62e8-a486-471e-8a65-00966b058dd5", "S_GLO_GnomePrisoner_002_c9a7d921-bef0-4829-8792-d48c529daee5"];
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
/// The prison's guards the freed pass on their road: the two before the cells, the cell block's two scrying eyes, the warehouse's three (of
/// `DB_MOO_Jailbreak_PendingGuards`). Not the warden, nor the third eye over her: they stand on her platform over the prison's pit, which no
/// walk leads onto, out of sight of the cells and of the side door the freed leave by (two jailbreaks went by with both alive and neither stirred),
/// and the host, sent to strike her, walked off the brink into the pit and died, a save loaded each time, again and again (the user, 2026-12-20:
/// "still dropping to chasm fix it", "now walking back and forth fix it").
const JAILERS: [&str; 7] = [
    "S_MOO_PrisonGuard_002_0cf357ec-268c-4779-92ad-8d6c7de437d1",
    "S_MOO_PrisonGuard_004_107c72ca-2a4f-477d-a315-deeea3eea49e",
    "S_MOO_PrisonEye_A_fe9333ab-2bbe-4624-978e-56ca9b4c58da",
    "S_MOO_PrisonEye_B_9bea6db5-8e9a-4277-9813-823b45248022",
    "S_MOO_WarehouseGuard_000_d161fc7f-801c-463c-bdbd-f638c8499361",
    "S_MOO_WarehouseGuard_001_30de3349-7bcb-4a6e-be2e-3ae7a4c89e6a",
    "S_MOO_WarehouseGuard_002_8360ec17-f888-4745-8b22-351feadb86d1",
];
/// The guards of Moonrise's docks (`DB_MOO_Docks_Guards`, `Act2_MOO_Docks.txt`), where the freed come out by the prison's side door: one of them
/// who sees a prisoner turns the docks on the prisoners and the party (`Act2_MOO_Jailbreak.txt`, "a guard seeing a prisoner"), "another fight" by
/// the wiki, in which the prisoners, of the third to the fifth level, fell within two rounds, five times over (2026-12-20). They go before a cell
/// is opened, as the prison's own do.
const DOCKERS: [&str; 4] = [
    "S_MOO_DockObserver_5d1de164-5969-4593-87b7-1fcb5b54f00f",
    "S_MOO_DockPatroller_000_646fba8c-6972-4162-aa7a-f0df28bb1f51",
    "S_MOO_DockPatroller_001_352693eb-0ef0-4949-86c5-ba78081d9fb4",
    "S_MOO_DockJumper_fd7e05e2-3d4a-4de9-baf5-2be25b21441f",
];
/// Two of them dead.
macro_rules! both_dead {
    ($a:expr, $b:expr) => {
        Done::Both(&Done::Dead($a), &Done::Dead($b))
    };
}
/// Every guard of the prison on the road of the freed is dead.
const JAILERS_DOWN: Done = Done::Both(&Done::Both(&both_dead!(JAILERS[0], JAILERS[1]), &both_dead!(JAILERS[2], JAILERS[3])), &Done::Both(&both_dead!(JAILERS[4], JAILERS[5]), &Done::Dead(JAILERS[6])));
/// Every guard of the docks is dead.
const DOCKERS_DOWN: Done = Done::Both(&both_dead!(DOCKERS[0], DOCKERS[1]), &both_dead!(DOCKERS[2], DOCKERS[3]));
/// The gnomes' cell gate.
const GNOME_GATE: &str = "S_MOO_CellGate_002_35fbdc57-b803-4edb-879f-f678bad6c446";
/// A spot in the gnomes' cell, behind its gate (where Wulbren stands to plot: `MOO_Jailbreak_Prisoner.ann`).
const IN_GNOME_CELL: &str = "S_MOO_PrisonerGnomePos_002_68e7fc10-1756-470b-acc9-ca7604e7c9fd";
/// The tieflings' cell gate.
const TIEFLING_GATE: &str = "S_MOO_CellGate_004_9758a245-c314-4099-94a5-506267cf2a1d";
/// A spot in the tieflings' cell, behind its gate (where Lia stands).
const IN_TIEFLING_CELL: &str = "S_MOO_PrisonerTieflingPos_001_9c279042-4963-490c-8f2e-6476c2aea716";
/// Where the freed come out onto Moonrise's docks, by the docks' door (`PROC_CharacterMoveTo` in the jailbreak's "dock escape"): what the party
/// stays about till the last of them is gone from the docks' far end (`PROC_MOO_Jailbreak_RoadEscape`, `S_MOO_Jailbreak_DocksDisappearPos`,
/// which the map has no ground to: its ways from within the towers end 29 m short of it).
const ONTO_THE_DOCKS: &str = "S_MOO_Jailbreak_GroundEscapePos_001_374e15c2-38d4-49a5-b957-5aab360fe39c";
/// How far about that spot the docks reach, in metres (the freed stand 42 m up the shore from it till one of the party is about).
const ABOUT_THE_DOCKS: f64 = 50.0;
/// How near the host comes to the freed where they stand on their road, in metres.
const BY_THE_FREED: f64 = 6.0;
/// The corners of the towers' ground the party is not to be out of while the jailbreak runs, east and north in metres, in order
/// (`S_MOO_MoonriseTowerNoRoof_SUB` in the level's `Triggers/_merged.lsf`: its six `Points` about its place at [-152.1, -173.11]). The
/// docks and their way out lie within it; the bridge before the gate leaves it some twenty metres out.
const TOWERS: [[f64; 2]; 6] = [[-147.27, -101.76], [-64.36, -91.08], [-5.77, -228.82], [-207.36, -250.83], [-209.8, -158.26], [-164.08, -125.2]];
/// A side of the towers' ground, from one of its corners to the next (the height is no matter: the fence stands on every floor).
const fn side(from: usize) -> crate::map::barrier::Line {
    let (a, b) = (TOWERS[from], TOWERS[(from + 1) % TOWERS.len()]);
    [[a[0], 0.0, a[1]], [b[0], 0.0, b[1]]]
}
/// The bounds of the towers' ground: no way of the party's crosses them while the freed are on their road.
const TOWERS_BOUNDS: [crate::map::barrier::Line; 6] = [side(0), side(1), side(2), side(3), side(4), side(5)];
/// Set when the first of the prisoners takes the way out: from then on the party must stay till the jailbreak is over.
const JAILBREAK_STARTED: &str = "MOO_Jailbreak_Event_StartedJailbreak_4f376a54-949f-433c-b079-4ec14239ee6d";
/// The flag set once every prisoner is out of the prison or dead.
const JAILBREAK_OVER_FLAG: &str = "MOO_Jailbreak_State_Over_ce186cbb-3c45-8cb1-cc4a-b64196290ec3";
/// Set once every prisoner is out of the prison or dead.
const JAILBREAK_OVER: Done = Done::Flag(JAILBREAK_OVER_FLAG);
// (The thanks come once the jailbreak is over, and only then, the freed being back at the Last Light Inn. Done as no jailbreak was made, they ended without it, and the
// journal took a quest lost for good for a won one; held before it, they came to nothing, again and again, 2026-12-20: "now it is looping in last light".)

/// The party is of the level the prison asks (8, but see `Lead::prison_level`): the jailbreak's steps in it wait for that, as the rest of the prison's visit does, and the party grinds the first
/// seven levels' quests for it (the user, 2026-12-20: "moonrise prison level 8 is correct", "still going moonrise prison before level 8 and reverting saves fix it.
/// please just grind all quests from 1-7": the steps were taken at 7, the party shut in the prison pocket and a save loaded, twice).
const PRISON_READY: Done = Done::PrisonLevel;
/// Minthara is out of their torturers' hands (following the party, or safe already) and the party of the prison's level: no guard of the prison or the docks is struck before. (The side
/// matters taken by their nearness, the docks' patroller was shot at with her still in the chair, 2026-12-23: "rescue her first then fight", the user, the same day.)
const HER_FIRST: Done = Done::Both(&PRISON_READY, &Done::Either(&Done::Flag(DROW_FOLLOWING), &DROW_SETTLED));
/// The road out is clear: the party is of the prison's level and nobody who guards the prison or the docks is left alive. No prisoner is spoken to
/// before (the walk up to one opens the cell's gate where it stands in the way) and no cell opened: a strike given up leaves them shut, the
/// prisoners in them alive.
const ROAD_CLEAR: Done = Done::Both(&PRISON_READY, &Done::Both(&JAILERS_DOWN, &DOCKERS_DOWN));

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
/// Set while Barcus is at the Last Light Inn (he is there only if he was saved at the windmill and again in Grymforge).
const BARCUS_AT_THE_INN: &str = "GLO_UnfortunateGnome_State_InHaven_a5673d70-d182-4dee-a93b-a2d7715856dc";
/// The moods of the Last Light Inn in which Wulbren has one line for the party and no thanks: on alert once Ketheric's men came for Isobel, and in the Nightsong's
/// light (`HAV_WrootRequest_Wulbren`: both greetings end the talk, before any question is offered).
const WULBREN_CURT: Done = Done::Either(&Done::Flag("HAV_Mood_State_Alert_b073eeb9-1d29-449f-baf5-74307e63d085"), &Done::Flag("HAV_Mood_State_NightsongFreed_92fd7d61-0eec-480f-8c1e-0cabfc4074a6"));
/// Barcus is at the inn to thank the party, the jailbreak over.
const BARCUS_THERE: Done = Done::Both(&JAILBREAK_OVER, &Done::Flag(BARCUS_AT_THE_INN));
/// Set as Barcus, told of it, runs to his friend.
const BARCUS_TOLD: &str = "HAV_WrootRequest_Event_BarcusGoesToWulbren_01da3925-f97b-c096-e15b-615fc03f2934";
/// Barcus stands by Wulbren at the inn: only now do both speak with the party, and he gives what he has for it. (Told of the rescue, he was spoken to again three seconds later, on his way
/// there, and his thanks were given up as "nothing came of it", 2026-12-31.)
const BARCUS_WITH_WULBREN: Done = Done::Both(&BARCUS_THERE, &Done::Flag("HAV_WrootRequest_State_WithWulbren_35bd10c9-fb1f-4670-8069-191282c0da34"));
/// Bex's Danis, and where at the inn he goes to stand once he is back.
const DANIS: (&str, &str) = ("S_GLO_YoungLover_01_dd9178e7-1e3f-43bc-8a38-666dfcac7d0c", "S_HAV_LoverPos_001_42ef3169-e468-43b2-b467-6fb55184e5f0");
/// Danis is back with Bex: the two speak with the party only together. (Asked while he was still fifty metres off, Bex told of losing him all over again, 2026-12-31.)
const DANIS_WITH_BEX: Done = Done::Both(&JAILBREAK_OVER, &Done::Laid(DANIS.0, DANIS.1, 5.0));
/// Set once Rolan and his brother and sister were gathered and he had thanked the party.
const ROLAN_THANKED: &str = "HAV_ProdigyLament_State_ReunionDone_d71cdc91-884a-c64d-81b7-81a3b43c5270";
/// Set once Bex gave her cookies.
const BEX_THANKED: &str = "HAV_LoneLover_Event_GiveCookies_c5065617-08c1-a514-c509-2d00f3038b42";

/// A lever of the cell block, in the middle of it: what the party's place in the prison is measured from, beside the torturers' room. (Never
/// gone to: the levers stand on the warden's platform over the prison's pit, no walk of the map's leads onto it, and the host, sent the last
/// eight metres by the game's own walk, fell into the pit and died, a save loaded each time, three times in two minutes, 2026-12-20.)
const CELL_BLOCK: &str = "S_MOO_CellLever_002_440d8188-fa15-417c-934e-e32f2ea88de2";
/// How far about the cell block the prison's last enemies are hunted, in metres (the torturers' room, the cells, the docks and the oubliette's shore lie within it).
const PRISON_REACH: f64 = 90.0;
/// The prison walked in full once the towers' master is dead (the user, 2026-12-20, by its row of the game's table, "MOO_MoonriseDungeon ... Moonrise Towers
/// Prison": "edit code to make sure it is fully explored and kill all enemies etc"). The pass walks to this area's ground alone: `explore::focus`.
pub(super) const EXPLORE_ALL: Objective = Objective { optional: true, ..plain("explore all of Moonrise's prison", "SCL_Main_A", Goal::Explore, Done::GivenUp("explore all of Moonrise's prison")) };
/// And what is left alive in it struck down: the hunt takes those the game itself counts the party's enemies, about the cell block alone.
pub(super) const CLEAR_ALL: Objective = Objective {
    optional: true,
    ground: Ground::Lair(CELL_BLOCK, PRISON_REACH),
    ..plain("clear Moonrise's prison of what is left", "SCL_Main_A", Goal::Hunt, Done::GivenUp("clear Moonrise's prison of what is left"))
};
/// The party is down in the prison: about the torturers' room, in the cell block or on the docks before its side door. (By the torturers' room alone, 80 m about it, the cell block's far half was not
/// the prison: the host, sent to the second guard there, was 82 m off, sent back to the stairs, 80 m off again and sent to the guard, to and fro every two seconds,
/// 2026-12-20: "now its just there walking back and forth".)
/// (Nor were the docks, which the prison's side door opens on and whose guards are struck down from it: the host went out by that door for the docks' observer, was
/// sent back down by the docks' door, and out again, every six seconds, 2026-12-20.)
const DOWN_THERE: Done = Done::Either(&Done::Near(MIND_TORTURER, 80.0), &Done::Either(&Done::Near(CELL_BLOCK, 50.0), &Done::Near(ONTO_THE_DOCKS, 80.0)));
/// The flag set once the towers' hall and throne room are taken in the assault.
const HALL_TAKEN_FLAG: &str = "MOO_Assault_State_MainFloorEnemiesDefeated_1016055f-387a-4564-b3f9-cac9d2735b9d";
/// The towers' hall and throne room are taken.
pub(super) const HALL_TAKEN: Done = Done::Flag(HALL_TAKEN_FLAG);

/// Whether the towers' hall is taken: the prison's stairs are then a way down and up like any other, and no trap. (The party went down them against the dead who hold the prison, and a save was
/// loaded for it at once, 2026-12-24.)
pub(crate) fn hall_taken(player: &crate::play::Player) -> Result<bool, crate::bridge::BridgeError> {
    player.bridge.flag(HALL_TAKEN_FLAG, crate::play::story::NULL_GUID)
}
/// The dead who hold the prison while the towers are stormed have fallen, or Ketheric has fled his roof, at which the story takes them off the level (`PROC_MOO_Assault_ClearSkeletons`).
const DEAD_ROUTED: Done = Done::Either(&Done::Flag("MOO_Assault_State_PrisonCombatDefeated_3ca7d513-98ff-4a47-9a7a-7fb8b2b42377"), &KETHERIC_GONE_BELOW);
/// Their leaders, in the order they are gone up to: the shepherd in the lobby at the stairs' foot, who raises the fallen, and the three Masters of Souls in the cells' corridor.
const PRISON_DEAD: [&str; 4] = [
    "S_MOO_Assault_PrisonDeathShepard_01_8f1f3be9-d6be-4348-be20-6c291213af78",
    "S_MOO_Assault_PrisonMasterOfSouls_01_344388be-2ae5-4296-93f9-0c8f3451f436",
    "S_MOO_Assault_PrisonMasterOfSouls_02_11570320-e45b-480c-a92a-4734f560edcf",
    "S_MOO_Assault_PrisonMasterOfSouls_03_67e8eb20-2428-4c24-bdbd-bb19b962182a",
];

/// One of [`PRISON_DEAD`] struck down.
macro_rules! rout {
    ($name:literal, $who:expr) => {
        Objective { optional: true, needs: Some(&HALL_TAKEN), ..plain($name, "SCL_Main_A", Goal::Attack($who), Done::Either(&Done::Dead($who), &DEAD_ROUTED)) }
    };
}

/// The prison as the towers are stormed (`Act2_MOO_PreAssault.txt`, `DB_MOO_Assault_PrisonEnemies`): a Death Shepherd, three Masters of Souls of level 8 and twelve necromites come on stage in it
/// with the assault, and go as Ketheric flees his roof. So between the hall taken and the door to the roof. (The party went by them to the roof, and they were gone when it was to clear the
/// prison: "make sure these places are fully farmed for exp so that character can hit level 9", the user, 2026-12-24.)
pub(in crate::play::story::walkthrough) const STORMED: &[Objective] = &[
    Objective {
        optional: true,
        needs: Some(&HALL_TAKEN),
        rested: true,
        ..plain("go down against the dead who hold Moonrise's prison", "SCL_Main_A", Goal::Use(PRISON_DOOR), Done::Either(&DEAD_ROUTED, &DOWN_THERE))
    },
    rout!("strike down the Death Shepherd in Moonrise's prison", PRISON_DEAD[0]),
    rout!("strike down the prison's first Master of Souls", PRISON_DEAD[1]),
    rout!("strike down the prison's second Master of Souls", PRISON_DEAD[2]),
    rout!("strike down the prison's third Master of Souls", PRISON_DEAD[3]),
    Objective {
        optional: true,
        needs: Some(&HALL_TAKEN),
        ground: Ground::Lair(CELL_BLOCK, PRISON_REACH),
        ..plain("strike down the last necromites in Moonrise's prison", "SCL_Main_A", Goal::Hunt, Done::Either(&DEAD_ROUTED, &Done::GivenUp("strike down the last necromites in Moonrise's prison")))
    },
];

/// The jailbreak has begun (a cell stands open, its prisoners on their road out) or is over: nothing is left to do down in the cells.
const CELLS_DONE_WITH: Done = Done::Either(&JAILBREAK_END, &Done::Flag(JAILBREAK_STARTED));
/// Moonrise's captives are out of their cells for good, or past help: the party may leave the cursed lands.
pub(crate) const CAPTIVES_OUT: Done = Done::Either(&JAILBREAK_END, &Done::Dead(WULBREN));

/// Struck down: one of those who guard the prison on the road of the freed (of `DB_MOO_Jailbreak_PendingGuards`: two guards, three of the warehouse and
/// two scrying eyes that see every crime) or the docks they leave by, each done with once dead or the jailbreak is over. Nobody leaves the towers, rests or
/// travels meanwhile. One of them who holds the party up for the blow is fought ("Attack."): talked round, he stood whole, and the talk gone wrong left
/// jail or a save loaded (the warehouse's third guard, 2026-12-20).
macro_rules! strike {
    ($name:literal, $who:expr) => {
        Objective {
            optional: true,
            needs: Some(&HER_FIRST),
            stays: true,
            sleepless: true,
            prefer: &["attack."],
            guard: &[MINTHARA],
            wards: &["Target_WardingBond", "Target_Sanctuary"],
            ..plain($name, "SCL_Main_A", Goal::Attack($who), Done::Either(&Done::Dead($who), &JAILBREAK_END))
        }
    };
}

/// A cell opened by hand: the host walks into it, and its gate, which stands in the way, is opened as any door on a walk is (the lock picked
/// where it is locked). The story takes a gate opened by hand as it takes one opened by its lever (`Opened` in `Act2_MOO_Jailbreak.txt`).
/// No save is made before it: with the first gate open the freed are on their road.
macro_rules! cell {
    ($name:literal, $within:expr, $gate:expr) => {
        Objective {
            optional: true,
            needs: Some(&ROAD_CLEAR),
            stays: true,
            sleepless: true,
            unsaved: true,
            guard: PRISONERS,
            ..plain($name, "SCL_Main_A", Goal::Reach($within, 1.5), Done::Either(&Done::Opened($gate), &JAILBREAK_END))
        }
    };
}

/// The jailbreak is over, its time is, or none was begun: nobody is on the road out.
const JAILBREAK_RUN_OUT: Done = Done::Either(&JAILBREAK_END, &Done::Unset(JAILBREAK_STARTED));

/// One of the freed gone to where they stand on their road out, and stood by till they are gone from there (or dead, or the jailbreak over):
/// the host within the towers' bounds all the way, and nowhere by the map. No save is made on the way: the freed are on a road.
macro_rules! see_off {
    ($name:literal, $who:expr) => {
        Objective {
            stays: true,
            sleepless: true,
            unsaved: true,
            guard: PRISONERS,
            fenced: &TOWERS_BOUNDS,
            ..plain($name, "SCL_Main_A", Goal::Reach($who, BY_THE_FREED), Done::Either(&JAILBREAK_RUN_OUT, &Done::Either(&Done::Dead($who), &Done::Gone($who))))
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
const GROW_FOR_THE_CAPTIVES: Objective = Objective { optional: true, ..plain("grow to level 8 for the prison's captives", "SCL_Main_A", Goal::Hunt, Done::PartyLevel(super::trip::PRISON_LEVEL)) };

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
    // (Their torturers dead by the party's hand, she speaks at once, and follows only if she is told to: with nobody left to talk to the step above was done, the next had the host tell her
    // "Hide here a while - I'll come back.", and the party went to the Last Light Inn without her, 2026-12-23.)
    Objective {
        optional: true,
        needs: Some(&Done::Either(&Done::Dead(MIND_TORTURER), &Done::Flag(DROW_WAITING))),
        stays: true,
        sleepless: true,
        prefer: &["let's go", "we need to get out of here", "come. we'd better move"],
        avoid: &["hide here", "wait here", "pleasure of killing"],
        guard: &[MINTHARA],
        undo: &[MOONRISE_OUTCAST],
        ..plain(MOONRISE_VISIT[4], "SCL_Main_A", Goal::Talk(MINTHARA), Done::Either(&Done::Flag(DROW_FOLLOWING), &DROW_SETTLED))
    },
    // (The docks' guards first, from the prison by its side door and back: the way back down below is not undone by them so.)
    strike!("strike down the docks' observer", DOCKERS[0]),
    strike!("strike down the docks' first patroller", DOCKERS[1]),
    strike!("strike down the docks' second patroller", DOCKERS[2]),
    strike!("strike down the docks' jumper", DOCKERS[3]),
    // (Back down to the prison for the captives, by the map where the party stands elsewhere: the steps below stay in the prison and are not walked to by the map,
    // and the party stood in the Gauntlet of Shar with no way to them, 2026-12-20: "its not even moving at all". Minthara's own steps above are done once she is out.)
    // (Held: not a side matter that waits for a journey owed it while what lies near is done, as the host stood in the Gauntlet with the steps below tried at every tick.)
    Objective {
        optional: true,
        held: true,
        needs: Some(&HER_FIRST),
        ..plain("go back down to Moonrise's prison for its captives", "SCL_Main_A", Goal::Use(PRISON_DOOR), Done::Either(&DOWN_THERE, &Done::Either(&CELLS_DONE_WITH, &Done::Dead(WULBREN))))
    },
    // (She follows the party through the rest. The guards go first: a prisoner spoken to under their eyes, or a cell opened, is a crime
    // they act on, and they spot her on the way out. The torturers' fight is hers; these are the cell block's: the two guards in front of
    // the cells, the warehouse's, the cell block's two eyes. The wiki: "kill the Warden, all the Scrying Eyes and the two guards: no
    // other guards turn hostile".)
    strike!("strike down the prison's first guard", JAILERS[0]),
    strike!("strike down the prison's second guard", JAILERS[1]),
    strike!("strike down the prison's first scrying eye", JAILERS[2]),
    strike!("strike down the prison's second scrying eye", JAILERS[3]),
    strike!("strike down the warehouse's first guard", JAILERS[4]),
    strike!("strike down the warehouse's second guard", JAILERS[5]),
    strike!("strike down the warehouse's third guard", JAILERS[6]),
    // (Spoken to through the bars: "I've had better days", "I was planning on rescuing you". The quests open with the talks: `FoundPrisoners`,
    // `FoundGnomePrisoners`.)
    Objective {
        optional: true,
        needs: Some(&ROAD_CLEAR),
        stays: true,
        sleepless: true,
        prefer: &["rescuing you", "have a little faith", "the gnomes have a plan", "had better days"],
        avoid: &["not getting any help", "enjoy your cell", "fight our way out"],
        guard: PRISONERS,
        ..plain("find the tieflings in Moonrise's prison", "SCL_Main_A", Goal::Talk(LIA), Done::Either(&Done::Step("HAV_SaveTieflingPrisoners", "FoundPrisoners"), &CELLS_DONE_WITH))
    },
    // (No tool is given him: his cell is opened by hand, and a tool sends the gnomes to dig for the tieflings' wall instead.)
    Objective {
        optional: true,
        needs: Some(&ROAD_CLEAR),
        stays: true,
        sleepless: true,
        prefer: &["here to help you escape", "barcus told me", "help you escape"],
        avoid: &["on your own", "don't have time", "promise nothing", "fight our way out", "found this hammer"],
        guard: PRISONERS,
        ..plain("find Wulbren in Moonrise's prison", "SCL_Main_A", Goal::Talk(WULBREN), Done::Either(&Done::Step("MOO_GnomeRescue", "FoundGnomePrisoners"), &CELLS_DONE_WITH))
    },
    cell!("open the gnomes' cell", IN_GNOME_CELL, GNOME_GATE),
    cell!("open the tieflings' cell", IN_TIEFLING_CELL, TIEFLING_GATE),
    // (Not optional, and done at once where no cell was opened: the party stays in the towers till `MOO_Jailbreak_State_Over`, which comes as the
    // last of them is gone from the docks' far end. A party that is out of the towers' triggers before that leaves them to die. The party follows
    // them up out of the prison to the docks, on foot: the freed stand there, on their road, all on one spot, till one of the party is about (the
    // game moves those far from every player along their road at once, and plays what they do at its end only before a player). Each cell's leader
    // is gone to where they stand, then the docks are kept to till all are gone. No save is made on the way: the freed are on a road.)
    see_off!("see the gnomes off at Moonrise's docks", WULBREN),
    see_off!("see the tieflings off at Moonrise's docks", LIA),
    // (Whoever of the gnomes fell behind is gone back for: one stood at the prison's upper door, the party down at the docks without him, for as long as it waited there, 2026-12-31.)
    see_off!("go back for the first of Wulbren's gnomes", HIS_GNOMES[0]),
    see_off!("go back for the second of Wulbren's gnomes", HIS_GNOMES[1]),
    Objective {
        stays: true,
        sleepless: true,
        unsaved: true,
        guard: PRISONERS,
        fenced: &TOWERS_BOUNDS,
        ..plain("see the prisoners out of Moonrise's prison", "SCL_Main_A", Goal::Reach(ONTO_THE_DOCKS, ABOUT_THE_DOCKS), JAILBREAK_RUN_OUT)
    },
    // (Walked, never by the map or the camp: they follow on foot only.)
    Objective {
        optional: true,
        stays: true,
        prefer: &["find your camp", "go to my camp"],
        avoid: &["on your own", "out of my way", "kill you", "will die"],
        guard: &[MINTHARA],
        undo: &[MOONRISE_OUTCAST],
        ..plain(MOONRISE_VISIT[5], "SCL_Main_A", Goal::Reach(DROW_ESCAPE, 4.0), Done::Either(&Done::Unset(DROW_FOLLOWING), &DROW_SETTLED))
    },
    // The thanks at the Last Light Inn, where the freed were sent back to as the jailbreak ended: the road on from Moonrise leads there.
    // (Barcus's only where he is at the inn, and Wulbren's only while the inn's mood leaves him more than one line: with Barcus never come to the inn and the
    // inn on alert, neither thanks was to be had, the quest "Rescue Wulbren" stayed open (the story closes it itself, as a success, on the way to the city), and the
    // pool's gate sent the party from the Gauntlet to the inn and back for them, round after round, 2026-12-20: "character still looping in last light inn".)
    Objective {
        optional: true,
        needs: Some(&BARCUS_THERE),
        ..plain("tell Barcus that his friends are free", "SCL_Main_A", Goal::Talk(BARCUS), Done::Either(&Done::Flag(BARCUS_TOLD), &Done::Either(&Done::Flag(BARCUS_THANKED), &Done::Dead(BARCUS))))
    },
    Objective {
        optional: true,
        needs: Some(&BARCUS_WITH_WULBREN),
        ..plain("take Barcus's thanks at the Last Light Inn", "SCL_Main_A", Goal::Talk(BARCUS), Done::Either(&Done::Flag(BARCUS_THANKED), &Done::Dead(BARCUS)))
    },
    Objective {
        optional: true,
        needs: Some(&JAILBREAK_OVER),
        prefer: &["thank me for saving your life", "question or two", "state your business"],
        ..plain("take Wulbren's thanks at the Last Light Inn", "SCL_Main_A", Goal::Talk(WULBREN), Done::Either(&Done::Either(&Done::Flag(WULBREN_THANKED), &Done::Dead(WULBREN)), &WULBREN_CURT))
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
        needs: Some(&DANIS_WITH_BEX),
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
