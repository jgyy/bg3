//! The first act's quest "Find the Blood of Lathander", the peaceful way (Act1b_CRE_WeaponsPuzzle.txt, Act1b_CRE_StatuePuzzle.txt, Act1b_CRE_Lance.txt,
//! Act1b_CRE_ChainOfCommand.txt; bg3.wiki, "Find the Blood of Lathander"): the monastery above the crèche keeps the mace of the Morninglord behind a
//! trap that would bring the crèche down on whoever takes it. The Dawnmaster's Crest, a key to the trap that the monastery hides behind a weapons
//! puzzle, is what makes the taking safe.
//!
//! The way, step by step, each of the steps an experience of the journal (the wiki: 35 for the weapons laid, 30 for the crest, 30 for the note, 30 for
//! the hallway, 30 for the statues, 30 through the traps, 145 for the Blood taken safely):
//!
//! 1. A mace, a warhammer and a battleaxe are laid in three of the Abbots' weapon-stands (their fourth, a longsword, is laid already): the
//!    ceremonial ones of the story, taken where the scripts leave them (the mace off the dead kobold of the brewery that holds it; the warhammer
//!    from the eagles' nest; the battleaxe from the barricaded room where picking it up wakes a Guardian of Faith, which is fought as any fight is).
//!    All four set, the hidden door opens (`CRE_WeaponsPuzzle_GiveReward`) on a bag with the crest and a note to the next Dawnmaster.
//! 2. The captain of the crèche is shown the artefact the party carries: she lets the party go on "to the Inquisitor below" and lowers the barrier that
//!    shuts the way (`CaptainDeactivatesBarrier`). Never attacked, never robbed of her key; the Inquisitor himself is not sought (the way to the western
//!    hallway goes by him, and the party keeps to its edge).
//! 3. The two statues of Lathander in the hallway are turned to face the dawn and the dusk (the sunrise statue by hand, the rusted sunset one once a
//!    blow of ten harm has loosened it), which opens the hidden door to the corridor of the Dawnbreaker's pulse traps.
//! 4. The corridor is crossed and the crest set in the control panel at its end (`Combined(panel, crest)`: the same event the game's own drag of the
//!    crest into the panel raises), which disarms the Lance for good; the Blood is then taken without a fight and without a countdown.
//!
//! The captain's fight and the Lance fired are undone by the save before, as a player would have it.

use super::super::*;
use crate::play::story::gear::Laid;

/// The Dawnmaster's Crest, the key to the panel (Act1b_CRE_Lance.txt:1126; given by the puzzle's bag).
const CREST: &str = "S_CRE_DawnmasterCrest_b0b3322f-c707-4f96-a3c9-ab4265a7452a";
/// The Lance's control panel in the Blood's chamber: what the crest is set in.
const PANEL: &str = "S_CRE_LanceRooftopControlPanel_6f85585b-0c85-4247-b13f-2ce8de6ce7cc";
/// The Blood of Lathander, the amber mace (Act1b_CRE_Lance.txt:376).
const BLOOD: &str = "S_CRE_BloodOfLathander_e26f0c19-6185-43a7-b7f7-7155b936c59c";
/// The note to the next Dawnmaster in the puzzle's bag (Act1b_CRE_WeaponsPuzzle.txt, its use sets "DiscoveredLathanderNote").
const NOTE: &str = "S_CRE_WeaponsPuzzle_Note_4c5bbc63-61f4-43f1-b2a1-de29071fd87c";
/// The hidden door of the weapons puzzle, moved aside when its four weapons lie in their stands.
const PUZZLE_DOOR: &str = "S_CRE_WeaponsPuzzle_HiddenDoor_5e2d9891-0dfb-4d00-9691-6ed69a50c58a";
/// The hidden door of the statue puzzle, which leads to the traps' corridor.
const STATUE_DOOR: &str = "S_CRE_StatuePuzzle_HiddenDoor_8c79df99-d883-4e16-b23b-e25342496562";
/// The ceremonial mace: in the hands of the brewery's twelfth kobold (Act1b_CRE_Brewery.txt:29), which drops it where it dies.
const MACE: &str = "S_CRE_Abbot1_Weapon_fce42526-f518-4727-91f6-c41c234fa053";
/// That kobold.
const KOBOLD: &str = "S_CRE_Brewery_Kobold12_77d44b7f-d078-4b68-8b42-495a1f9e5912";
/// Any warhammer, plain or magic (the stand takes any weapon of its kind: `IsEquipmentWithProficiency`, Act1b_CRE_WeaponsPuzzle.txt:66). The ceremonial one lies in the eagles'
/// nest, on a roof the map has no walk to, and the party was walked to the barricaded room of the battleaxe and stood under it, 12 m below, 2026-12-20; one is bought instead
/// (`trade::kit::arms`): Dammon's Warhammer +1 and Battleaxe +1, Talli's and Jeera's.
const WARHAMMER: &str = "~Warhammer";
/// Any battleaxe, plain or magic.
const BATTLEAXE: &str = "~Battleaxe";
/// The stands the weapons are laid in, with the flag each sets when its weapon of the right kind lies there (Act1b_CRE_WeaponsPuzzle.txt:5-8).
const STANDS: &[Laid] = &[
    (MACE, "S_CRE_WeaponsPuzzle_Abbot1_Trigger_e6f01db1-6d5f-4c12-a194-4f4c821940ee", "CRE_WeaponsPuzzle_HasSpear_d9c14531-51c5-4796-b29b-f44b1ab384c7"),
    (WARHAMMER, "S_CRE_WeaponsPuzzle_Abbot3_Trigger_88fbe285-708f-49fd-8da5-16bcdd64fcba", "CRE_WeaponsPuzzle_HasWarhammer_e813343c-bd7e-41c9-b0d8-db5b9ea57dbf"),
    (BATTLEAXE, "S_CRE_WeaponsPuzzle_Abbot4_Trigger_54605b62-84d6-4ba0-be77-d984627bdc6e", "CRE_WeaponsPuzzle_HasBattleaxe_3049751e-9841-4b34-b8ee-8950d80bf8a9"),
];
/// The captain of the crèche, Kith'rak Therezzyn (Act1b_CRE_ChainOfCommand.txt).
const CAPTAIN: &str = "S_CRE_CrecheCaptain_5093da9b-237a-491f-9402-4f9da73c1565";
/// The captain's shard, the key of her barrier: hers while she lives, on her body after.
const SHARD: &str = "S_CRE_CaptainBarrierKey_c3270804-062d-4550-8eed-e9bc415cc9f3";
/// The device beside the captain's barrier, which her shard is set in (Act1b_CRE_ChainOfCommand.txt:939-960).
const BARRIER_DEVICE: &str = "S_CRE_CaptainQuartersPlanecaster_Placeholder_042cc28c-cbdd-4fe2-9e65-9f144fef1e3d";
/// Set once the captain has lowered the barrier of her office (Act1b_CRE_ChainOfCommand.txt, `CaptainBarrierDeactivated`).
const BARRIER_DOWN: &str = "CRE_ChainOfCommand_State_CaptainBarrierDeactivated_fdfdbc4d-1713-495e-ad74-e969cfaf2b00";
/// Set when the captain turns on the party instead (the answer "Attack." or the refused artefact): the save before is loaded.
const CAPTAIN_FIGHT: &str = "CRE_ChainOfCommand_Event_CaptainCombatStarts_8057c0ff-7254-4dd9-a5e3-8782cb45af15";
/// Set when the Lance's countdown to the crèche's end has begun (Act1b_CRE_Lance.txt:612).
const COUNTDOWN: &str = "CRE_Lance_State_ExplosionCountdownActive_8b52ae9e-0cf3-46e5-924d-64e11aefa0e3";
/// What turns the quest into a loss beyond mending: the save before it is loaded. (Not the crèche's turning hostile as such, which a fight with its guards
/// brings about long before: loaded for it, the same save would be loaded over and over.)
const LOST: [&str; 2] = [CAPTAIN_FIGHT, COUNTDOWN];
/// Set once the Lance is disarmed by the crest (Act1b_CRE_Lance.txt:1131).
const DISARMED: &str = "CRE_Lance_State_Disarmed_a17b9bbd-43e1-4ba2-8f88-a33ecdb07a96";
/// Set once the Blood has been taken (Act1b_CRE_Lance.txt:376).
const BLOOD_TAKEN: &str = "CRE_BloodOfLathander_Event_TakenBlood_baf03563-0160-4e9d-833b-92b42c1a7cb8";
/// Set once the party has the crest (Act1b_CRE_Lance.txt:185, the journal's "DiscoveredGithCrest").
const CREST_FOUND: &str = "CRE_BloodOfLathander_Event_DiscoveredCrest_ee0a2118-032a-43e7-bd5d-e4b98552a081";
/// Set once the party has come out of the traps' corridor (the flag of its exit area, the journal's "GotThroughTraps").
const THROUGH_TRAPS: &str = "CRE_BloodOfLathander_Event_ExitTrapsArea_1803b51d-2cb9-4000-813b-be2f51d4211a";
/// The place the traps' corridor ends in: stood in, it sets [`THROUGH_TRAPS`].
const TRAPS_EXIT: &str = "S_CRE_BloodOfLathander_ExitTrapsArea_6754c8a5-88ff-4503-b8a7-d51f40f7e43e";
/// The statue that faces the sunrise and turns freely (Act1b_CRE_StatuePuzzle.txt:9): its heading is right between -95 and -85 degrees.
const SUNRISE: &str = "S_CRE_LathanderStatue_Sunrise_9bd2faa5-426c-4250-8f8f-3e60618fe2d5";
/// The rusted statue of the sunset (Act1b_CRE_StatuePuzzle.txt:10, 99-108): it turns once a blow of ten harm has loosened it; its heading is right between 85 and 95.
const SUNSET: &str = "S_CRE_LathanderStatue_Sunset_4bb6dfc7-c5ad-474b-b4b6-a265d82c4cba";
/// The name of the blow at the rusted statue (an objective done by its heading or, failing that, by being given up).
const LOOSEN: &str = "loosen the rusted statue of the sunset with a blow";
/// The crest is had: in a pack, or told by the story (the bag's gift).
const CREST_HAD: Done = Done::Either(&Done::Held(CREST), &Done::Flag(CREST_FOUND));
/// The weapons puzzle is solved (its hidden door open).
const PUZZLE_SOLVED: Done = Done::Opened(PUZZLE_DOOR);
/// The Lance is disarmed, or the Blood is in the party's hands.
const BLOOD_SAFE: Done = Done::Either(&Done::Flag(DISARMED), &Done::Flag(BLOOD_TAKEN));
/// What the captain is told (dialog `CRE_ChainOfCommand_Captain`): the weapon is asked after, the party has what she looks for, and it is produced. Never the
/// attack, the loot, the denial that fails a roll, nor the refusal to show it.
pub(crate) const CAPTAIN_TALK: (&[&str], &[&str]) = (
    &["i need a description of the weapon", "i have what you're looking for", "produce the artefact", "i have found the weapon"],
    &["attack", "loot the place", "not exactly", "i don't know anything", "i seek aid", "pocket"],
);

/// The objectives, in order.
pub(crate) const LINE: &[Objective] = &[
    // The weapons (the wiki: any mace, warhammer and battleaxe will do, the ceremonial ones are in hand). The mace is the brewery kobold's, once it lies dead.
    Objective {
        optional: true,
        undo: &LOST,
        needs: Some(&Done::Both(&EGG_SETTLED, &Done::Dead(KOBOLD))),
        ..plain("take the ceremonial mace of the monastery's brewery", "CRE_Main_A", Goal::Take(MACE), Done::Either(&Done::Held(MACE), &PUZZLE_SOLVED))
    },
    // (The warhammer and the battleaxe are any of their kinds, bought where they are sold: see `WARHAMMER`.)
    // Each laid in its stand (a wrong kind is thrown back with a sting, the right one lights its crystals): the door opens when the four stand lit.
    Objective {
        optional: true,
        undo: &LOST,
        needs: Some(&Done::Both(&Done::Held(MACE), &Done::Both(&Done::Held(WARHAMMER), &Done::Held(BATTLEAXE)))),
        ..plain("lay the monastery's three ceremonial weapons in the Abbots' stands", "CRE_Main_A", Goal::Lay(STANDS), PUZZLE_SOLVED)
    },
    Objective { optional: true, undo: &LOST, needs: Some(&PUZZLE_SOLVED), ..plain("take the Dawnmaster's Crest out of the puzzle's bag", "CRE_Main_A", Goal::Take(CREST), CREST_HAD) },
    Objective {
        optional: true,
        undo: &LOST,
        needs: Some(&PUZZLE_SOLVED),
        ..plain("read the note to the next Dawnmaster", "CRE_Main_A", Goal::Use(NOTE), Done::Step("CRE_BloodOfLathander", "DiscoveredLathanderNote"))
    },
    // The captain: she is shown what the party carries and lowers her barrier (Act1b_CRE_ChainOfCommand.txt: `CaptainDeactivatesBarrier`).
    Objective {
        optional: true,
        undo: &LOST,
        prefer: CAPTAIN_TALK.0,
        avoid: CAPTAIN_TALK.1,
        needs: Some(&CREST_HAD),
        ..plain("show the crèche's captain the artefact the party carries", "CRE_Main_A", Goal::Talk(CAPTAIN), Done::Either(&Done::Flag(BARRIER_DOWN), &Done::Dead(CAPTAIN)))
    },
    // The captain dead (the party back from the second act hunts the crèche's githyanki: the user, 2026-12-20, "at least kill the gith and complete questlines since
    // they wont be allies anyway"), her shard is taken off her body and set in the device beside the barrier: the Inquisitor's voice answers, and the barrier falls
    // (CRE_ChainOfCommand_BarrierDeviceDialog sets the same flag).
    Objective {
        optional: true,
        needs: Some(&Done::Dead(CAPTAIN)),
        ..plain("take the captain's shard off her body", "CRE_Main_A", Goal::Take(SHARD), Done::Either(&Done::Held(SHARD), &Done::Flag(BARRIER_DOWN)))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Held(SHARD)),
        ..plain("set the captain's shard in the device of her barrier", "CRE_Main_A", Goal::Socket(BARRIER_DEVICE, &[SHARD], 1), Done::Flag(BARRIER_DOWN))
    },
    // The statues of the hallway (Act1b_CRE_StatuePuzzle.txt:174-232): each use turns one a quarter, and the two are right when the sunrise faces the dawn
    // and the sunset the dusk. The rusted one is freed by a blow of ten harm (99-108), which also turns it the once.
    Objective {
        optional: true,
        undo: &LOST,
        needs: Some(&Done::Flag(BARRIER_DOWN)),
        ..plain("turn the statue of the sunrise to the dawn", "CRE_Main_A", Goal::Use(SUNRISE), Done::Either(&Done::Facing(SUNRISE, -95, -85), &Done::Opened(STATUE_DOOR)))
    },
    Objective {
        optional: true,
        undo: &LOST,
        needs: Some(&Done::Flag(BARRIER_DOWN)),
        ..plain(LOOSEN, "CRE_Main_A", Goal::Attack(SUNSET), Done::Either(&Done::Facing(SUNSET, 85, 95), &Done::Either(&Done::Opened(STATUE_DOOR), &Done::GivenUp(LOOSEN))))
    },
    Objective {
        optional: true,
        undo: &LOST,
        needs: Some(&Done::Flag(BARRIER_DOWN)),
        ..plain("turn the statue of the sunset to the dusk", "CRE_Main_A", Goal::Use(SUNSET), Done::Either(&Done::Facing(SUNSET, 85, 95), &Done::Opened(STATUE_DOOR)))
    },
    // The corridor of the pulse traps (Act1b_CRE_CrecheTraps.txt): walked through at one go, the party gathered; its end sets the journal's "GotThroughTraps".
    Objective {
        optional: true,
        undo: &LOST,
        needs: Some(&Done::Opened(STATUE_DOOR)),
        ..plain("walk through the Dawnbreaker's corridor of traps", "CRE_Main_A", Goal::Reach(TRAPS_EXIT, 2.5), Done::Flag(THROUGH_TRAPS))
    },
    // The crest is set in the panel: the Lance is disarmed (the party never touches the Blood before: taken so it fires the Lance and brings the crèche down).
    Objective {
        optional: true,
        undo: &LOST,
        needs: Some(&Done::Both(&CREST_HAD, &Done::Flag(THROUGH_TRAPS))),
        ..plain("set the Dawnmaster's Crest in the Lance's panel", "CRE_Main_A", Goal::Socket(PANEL, &[CREST], 1), BLOOD_SAFE)
    },
    Objective {
        optional: true,
        undo: &LOST,
        needs: Some(&Done::Flag(DISARMED)),
        ..plain("take the Blood of Lathander from its altar", "CRE_Main_A", Goal::Take(BLOOD), Done::Either(&Done::Held(BLOOD), &Done::Flag(BLOOD_TAKEN)))
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::dialog::{choose, Answer};

    /// The answers offered, as the game shows them.
    fn offered(texts: &[&str]) -> Vec<Answer> {
        texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: (*t).to_string() }).collect()
    }

    #[test]
    fn the_captain_is_shown_the_artefact_and_never_fought() {
        let asked = offered(&["I have what you're looking for.", "[DECEPTION] I don't know anything about it.", "<i>Attack.</i>"]);
        assert_eq!(choose(&asked, CAPTAIN_TALK.0, CAPTAIN_TALK.1), Some(0));
        let shown = offered(&["<i>Produce the artefact.</i>", "No."]);
        assert_eq!(choose(&shown, CAPTAIN_TALK.0, CAPTAIN_TALK.1), Some(0));
    }

    #[test]
    fn the_weapons_are_laid_in_their_stands_by_kind() {
        assert_eq!(STANDS.len(), 3);
        assert!(STANDS
            .iter()
            .all(|(item, stand, flag)| (item.starts_with("S_CRE_Abbot") || item.starts_with('~')) && stand.contains("WeaponsPuzzle_Abbot") && flag.starts_with("CRE_WeaponsPuzzle_Has")));
    }
}
