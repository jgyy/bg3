//! Auntie Ethel in the city, three quests no campaign had ended (the audit of all journals, 2026-12-27): "Help the Hag Survivors", "Save Vanra" and "Avenge the Hag Survivors"
//! (Act3b_LOW_HagSurvivorsSupportGroup.txt, Act3b_LOW_HagKidnappedChildsMother.txt, Act3b_LOW_BlushingMermaid.txt). The survivors hide at Old Garlow's Place with the hag's spy among
//! them, told by the doll that hexes Mayrina; the hag keeps the Blushing Mermaid as its captain, with a child in her belly and three mushrooms in the cellar that raise her again.
//!
//! The mushrooms are broken before she is met: the first of them brings her down to the cellar, away from the tavern's guests, and with all three gone she cannot come back. She is
//! knocked out, not killed: killed, the child dies with her; out cold, the child is cut free.

use super::super::*;

/// Mayrina, whom the party freed from the hag in the wetlands: a sheep till the hex is broken.
const MAYRINA: &str = "S_HAG_Hagspawn_SurrogateMother_08c970d7-3138-45e8-8965-68eadf4b07cd";
/// Two more of the survivors: the dwarf who prays, and the paladin.
const SURVIVORS: [&str; 2] = ["S_LOW_HagSurvivors_Adrielle_aa38af5c-9c75-4b2e-89e3-0cc1b995dbd6", "S_LOW_HagSurvivors_Kleidunn_54acca8b-2dab-4132-883e-6948bd11b8f0"];
/// Jatlo, a redcap in a dragonborn's shape.
const JATLO: &str = "S_LOW_HagSurvivors_HagSpy_0cb0a73b-1f97-4481-b320-b8fff88cfe0f";
/// The doll of the hex: struck, it is somewhere else in the house, until it breaks.
const DOLL: &str = "S_LOW_HagSurvivors_VoodooDoll_5b0a0081-d158-4c19-8796-5628cc03672a";
/// It is broken.
const DOLL_BROKEN: Done = Done::Flag("LOW_HagSurvivors_State_DollDestroyed_e99c5e75-57c4-4a7a-be5c-0ce8e3724e60");
/// The survivors were met.
const MET: Done = Done::Flag("LOW_HagSurvivors_State_MetSurvivors_e60750e6-26bc-4b80-a782-32dcc7d1e397");
/// Auntie Ethel.
const ETHEL: &str = "S_HAG_Hag_c457d064-83fb-4ec6-b74d-1f30dfafd12d";
/// She is dead for good.
const ETHEL_DEAD: Done = Done::Flag("LOW_BlushingMermaid_State_HagIsTrulyDead_c7c3e64d-dcfc-431b-a224-535a0c4a8e9c");
/// The three mushrooms that raise her.
const MUSHROOMS: [&str; 3] = [
    "S_LOW_BlushingMermaid_HagRegenShroom_01_cd00e76d-ed4b-494f-a42e-877cb79cf4f2",
    "S_LOW_BlushingMermaid_HagRegenShroom_02_dde4a500-970e-4866-ac0b-bbd07d61dfe2",
    "S_LOW_BlushingMermaid_HagRegenShroom_03_9005b647-c8c6-43b5-ab76-ac9f5636b30a",
];
/// All three are gone.
const NO_MUSHROOMS: Done = Done::Flag("LOW_BlushingMermaid_State_AllHagShroomsDefeated_20d9c78c-6f9d-4de8-8ee1-cdc13206ae33");
/// Lora, the child's mother.
const LORA: &str = "S_LOW_BlushingMermaid_MissingKidsMother_58ece4ba-e097-4b3b-ac71-7abe8706d3a8";
/// The child is out of the hag, alive or dead.
const CHILD_OUT: Done = Done::Flag("LOW_BlushingMermaid_State_VanraOutOfHag_80a69cad-828a-4d92-9bc3-9acf206f9739");
/// The child is dead: what is taken back.
const CHILD_DEAD: &[&str] = &["LOW_BlushingMermaid_State_VanraIsDead_085595a2-d5d8-4379-ba50-5d92dbbbaa17"];
/// What is answered to the hag, and over her as she lies out cold: the child goes free.
const FREED: &[&str] = &["cut vanra out", "let the child go"];
/// What is not answered to her.
const BARGAINS: &[&str] = &["a deal", "keep the child"];
/// The level the hag is met at: her fight is one of the city's hardest.
const STRONG: Done = Done::PartyLevel(11);

/// The answers to the survivors: nobody is threatened, and no doll is laughed at.
const KIND: &[&str] = &["i seek no trouble", "a hag is after you? i can help", "we're on the same side", "i saved her and her child", "let me have a look at this hex", "study the doll"];
/// What is not said to them.
const UNKIND: &[&str] = &["i could do with a warm-up", "i will eat your souls", "touch me and", "screwed", "attack", "made a deal"];

/// Breaks one of the mushrooms (its name, and which).
macro_rules! mushroom {
    ($name:literal, $n:literal) => {
        Objective {
            optional: true,
            guided: true,
            needs: Some(&STRONG),
            knock_out: &[ETHEL],
            undo: CHILD_DEAD,
            // (She comes down as the first of them breaks, and may lie out cold before the last is reached: asked then, the bot left the child in her twice, 2026-12-28.)
            prefer: FREED,
            avoid: BARGAINS,
            // (And broken under fire: while one stands she is woken every round, and the party knocked her out again a dozen rounds long, the last two in sight, 2026-12-28.)
            in_combat: Some("S_HAG_Hag_c457d064"),
            ..plain($name, "CTY_Main_A", Goal::Attack(MUSHROOMS[$n]), Done::Either(&Done::Destroyed(MUSHROOMS[$n]), &Done::Either(&NO_MUSHROOMS, &ETHEL_DEAD)))
        }
    };
}

/// The lever within the hag's lair, by the door it opens.
const LEVER: &str = "S_LOW_BlushingMermaid_BasementExitSecretDoor_Lever_1f1c1092-47a1-42f6-a04e-ef4b1b2bc60f";
/// The hidden door between her lair and the Mermaid's cellar.
const HIDDEN_DOOR: &str = "S_LOW_BlushingMermaid_BasementExitSecretDoor_d4532c40-dc9d-4fe7-a956-f54655453133";

/// The survivors helped, the child saved, the hag ended.
pub(crate) const LINE: &[Objective] = &[
    Objective { optional: true, prefer: KIND, avoid: UNKIND, ..plain("meet the hag's survivors at Old Garlow's Place", "CTY_Main_A", Goal::Reach(SURVIVORS[0], 5.0), MET) },
    Objective {
        optional: true,
        needs: Some(&MET),
        prefer: &["tell me who you are", "it ends here"],
        avoid: UNKIND,
        guard: &[MAYRINA, SURVIVORS[0], SURVIVORS[1]],
        ..plain("break the doll that hexes Mayrina", "CTY_Main_A", Goal::Attack(DOLL), DOLL_BROKEN)
    },
    Objective {
        optional: true,
        needs: Some(&DOLL_BROKEN),
        prefer: &["tell me who you are", "it ends here"],
        guard: &[MAYRINA, SURVIVORS[0], SURVIVORS[1]],
        ..plain("strike down the hag's spy", "CTY_Main_A", Goal::Attack(JATLO), Done::Dead(JATLO))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Dead(JATLO)),
        prefer: &["i'll kill", "hag"],
        avoid: UNKIND,
        ..plain("hear Mayrina out on the hag", "CTY_Main_A", Goal::Talk(MAYRINA), Done::Either(&Done::Step("LOW_AvengeHagSurvivors", "QuestStarted_AskedByMayrina"), &ETHEL_DEAD))
    },
    Objective {
        optional: true,
        prefer: &["your child is missing", "what is going on here", "i'm listening", "tell me everything you know", "i will find your daughter", "i'll do my best"],
        avoid: &["not my problem", "on your own", "for a price", "pay me", "infuriating", "not very responsible"],
        ..plain("promise Lora to find her daughter", "CTY_Main_A", Goal::Talk(LORA), Done::Either(&Done::Step("LOW_SaveHaggedChild", "TalkedWithLora"), &Done::Either(&CHILD_OUT, &ETHEL_DEAD)))
    },
    mushroom!("break the mushroom by the hag's stair", 0),
    mushroom!("break the mushroom behind the hag's circle", 1),
    mushroom!("break the mushroom over the hag's chasm", 2),
    Objective {
        optional: true,
        rested: true,
        needs: Some(&NO_MUSHROOMS),
        focus: &["S_HAG_Hag_c457d064"],
        knock_out: &[ETHEL],
        undo: CHILD_DEAD,
        prefer: FREED,
        avoid: BARGAINS,
        ..plain("knock out Auntie Ethel", "CTY_Main_A", Goal::Attack(ETHEL), Done::Either(&CHILD_OUT, &Done::Either(&Done::Status("KNOCKED_OUT", ETHEL), &ETHEL_DEAD)))
    },
    Objective {
        optional: true,
        guided: true,
        needs: Some(&Done::Status("KNOCKED_OUT", ETHEL)),
        knock_out: &[ETHEL],
        undo: CHILD_DEAD,
        prefer: FREED,
        ..plain("cut the child out of the hag", "CTY_Main_A", Goal::Talk(ETHEL), CHILD_OUT)
    },
    // (The child free and nothing left to raise her: both Lora and Mayrina wait for her end.)
    Objective {
        optional: true,
        needs: Some(&Done::Both(&CHILD_OUT, &NO_MUSHROOMS)),
        focus: &["S_HAG_Hag_c457d064"],
        avoid: BARGAINS,
        ..plain("end Auntie Ethel", "CTY_Main_A", Goal::Attack(ETHEL), ETHEL_DEAD)
    },
    // (The way in is up over the cellar's crates and down a ladder behind a wall that is none, four jumps for each of the party; the way out is a door, opened from within.)
    Objective {
        optional: true,
        needs: Some(&Done::Both(&ETHEL_DEAD, &Done::Near(LEVER, 60.0))),
        ..plain("open the hag's hidden door from within", "CTY_Main_A", Goal::Use(LEVER), Done::Opened(HIDDEN_DOOR))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Both(&CHILD_OUT, &ETHEL_DEAD)),
        ..plain("take Lora's thanks for her daughter", "CTY_Main_A", Goal::Talk(LORA), Done::Step("LOW_SaveHaggedChild", "LoraGaveReward"))
    },
    Objective {
        optional: true,
        needs: Some(&ETHEL_DEAD),
        prefer: &["yes - finally", "traumatised, but alive", "give yourself time to celebrate", "damn right"],
        avoid: &["let him go", "i expect a reward", "of the coin variety"],
        ..plain("tell Mayrina that the hag is dead", "CTY_Main_A", Goal::Talk(MAYRINA), Done::Flag("LOW_HagSurvivors_State_KillHagQuestCompleted_300469ac-2022-4b4b-85f1-b611ba4abfee"))
    },
];
