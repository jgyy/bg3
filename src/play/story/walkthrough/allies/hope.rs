//! The House of Hope, Raphael's in the Hells: Helsik of the Devil's Fee, who breaks people into the Hells, gives free passage for a promise
//! to bring her a pair of gauntlets; the ritual is laid upstairs in her shop; and the party steps through. In there Hope's likeness asks to be
//! freed and dresses the party as debtors, the archivist is frightened out of his invitation to the boudoir, Haarlep there falls for the key of
//! Raphael's safe, the word in the safe uncovers the Orphic Hammer, the hammer breaks Hope's chains in the prison below, and with her the
//! party faces Raphael at the gate. (Act3b_LOW_DevilsFee.txt, Act3b_LOW_HouseOfHope2.txt, Act3b_LOW_HouseOfHope_Gen.txt and the talks they name;
//! bg3.wiki "House of Hope", "Raphael/Combat", "Haarlep".) Nobody in it can go to camp or travel by the map: the pool in the boudoir is the
//! only rest. The house is at peace until somebody in it is robbed or struck (Haarlep is not of it): until the hammer is taken an alarm is taken
//! back by the save.

use super::super::{plain, Ability, Done, Goal, Objective, ASTARION, GALE, LAEZEL, SHADOWHEART};
use super::hammer::{OFFER_HEARD, RAPHAEL_HEARD_OUT};
use crate::play::story::gear::Laid;

/// Helsik.
const HELSIK: &str = "S_LOW_Helsik_299a1c00-ff53-415e-ad8e-9bcbbae55597";
/// Set as the gauntlets are promised her, for which she hands over her key, her pouch and the ritual.
const PROMISED: Done = Done::Flag("LOW_DevilsFee_Helsik_PromisedGauntlets_152884fe-d029-32dc-05e8-64a107be3ce9");
/// Whether the party has been in the house (it was looked into, and left again, before the way through it was known).
pub(super) const SEEN: Done = Done::SetFoot("CTY_HouseOfHope");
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

/// Whether the host is in the house (it lies in the city's own level, two kilometres off its streets).
const INSIDE: Done = Done::Near(GATE_BACK, 400.0);
/// Whether it is out of it.
const OUTSIDE: Done = Done::Far(GATE_BACK, 500.0);
/// How the deal with Helsik ends: the gauntlets are kept, paid for, or hers.
const SETTLED: Done = Done::Either(
    &Done::Flag("LOW_DevilsFee_Event_KeptGauntlets_993d6fe6-6055-c4ae-2033-23ecf60ac787"),
    &Done::Either(
        &Done::Flag("LOW_DevilsFee_Event_PaidMoneyInsteadGauntlets_9c2d69df-250a-2dbe-edcd-390ee2af295d"),
        &Done::Flag("LOW_DevilsFee_Event_GivingStolenItem_3b893839-951a-460c-96d6-d57bd6eb8dba"),
    ),
);
/// Set as Raphael falls.
const FELL: Done = Done::Flag("LOW_HouseOfHope_State_RaphaelIsDead_655d7d21-99a2-4138-9a7a-af1850932e75");
/// Hope's likeness, in the foyer.
const SPIRIT: &str = "S_LOW_HopeSpirit01_bd1a71ec-0cea-4caf-9ead-be7e1cc84ede";
/// Set as her help is promised: she dresses the party as debtors and opens the foyer's door.
const AGREED: Done = Done::Flag("LOW_HouseOfHope_Event_AgreedToHelpHope_525e29e1-58c6-2320-aba9-832d0ca8ff33");
/// The archivist, among Raphael's treasures.
const ARCHIVIST: &str = "S_LOW_HouseOfHope_Archivist_d2d4a5ac-4a57-40dd-a317-f749146da306";
/// The invitation to the boudoir he gives up, before which its magic curtain parts.
const INVITATION: &str = "S_LOW_HouseOfHope_BoudoirKey_b54922ae-91cd-4cc4-b9bf-4de932ee5b8c";
/// The curtain.
const CURTAIN: &str = "S_LOW_HouseOfHope_BoudoirMagicField_938fd73b-e975-4907-8cd8-3755daa5dddc";
/// Haarlep, the incubus who wears Raphael's face, in the boudoir.
const HAARLEP: &str = "S_LOW_HouseOfHope_Incubus_3947e0e2-3b4c-4a39-ac53-454e95665b26";
/// The key of Raphael's safe, which Haarlep has.
const SAFE_KEY: &str = "S_LOW_HouseOfHope_SoulVesselKey_0519bffd-55d0-47be-a39f-d24f10260b56";
/// The button under Raphael's portrait, which uncovers the safe (and lets a ball of fire go).
const PORTRAIT: &str = "S_LOW_HouseOfHope_PortraitButton_71a0ee93-bbbd-4fff-89ff-b7bb11c14e67";
/// The safe.
const SAFE: &str = "S_LOW_HouseOfHope_SoulVesselSafe_adb5581e-b1cf-4d3e-9ace-5c75adfa2f47";
/// Raphael's notes in it, which hold the word that uncovers his treasures.
const NOTES: &str = "S_LOW_HouseOfHope_MasterKeyword_dcd74338-b779-4387-9748-8f8a2b29230e";
/// Set as they are read.
const WORD: Done = Done::Flag("LOW_HouseOfHope_Knows_MasterKeyword_e18062be-03c7-7249-bca2-e7a71159020a");
/// One of the two spouts over the boudoir's pool: used, it makes whoever stands in the water whole, as a night's rest does, as often as wanted
/// (until Raphael comes).
pub(crate) const SPOUT: &str = "S_LOW_HouseOfHope_BedroomRestorationDevice1_6a3d622b-9478-45bc-b45c-84f036bf8160";
/// The other.
pub(crate) const OTHER_SPOUT: &str = "S_LOW_HouseOfHope_BedroomRestorationDevice2_935ca9e3-4c4b-4e60-8d53-617a7870bfe8";
/// The bathe before the hammer is taken.
const BATHE: &str = "bathe in the pool of Raphael's boudoir";
/// The one once the alarm's fights are fought, before the prison's guards: what they took is had back for a minute's walk. (Shadowheart went down there without a slot, 2026-12-26.)
const BATHE_BETWEEN: &str = "bathe before Hope's prison is gone down to";
/// The one before the party faces him.
const BATHE_AGAIN: &str = "bathe again before Raphael is faced";
/// The plinth in the archive that keeps his treasures until it is told the word.
const PLINTH: &str = "S_LOW_HouseOfHope_TreasureBlocker_40c7e0ff-b89e-4141-a1bd-7993de1a7fcf";
/// Set as it gives way.
const UNCOVERED: Done = Done::Flag("LOW_HouseOfHope_State_TreasureBlockerRemoved_e6b12fcb-de35-47c1-cd3a-427680bbc32c");
/// The Orphic Hammer.
pub(in crate::play::story) const HAMMER: &str = "S_GLO_OrphicHammer_9013ef0d-c6ee-4137-b17a-c1934079e10d";
/// Whether the party has it.
const HAMMERED: Done = Done::Held(HAMMER);
/// The spell whoever holds it breaks infernal chains with.
pub(in crate::play::story) const CHAIN_BREAKER: &str = "Target_MAG_OrphicHammer_ChainBreaker";
/// Raphael's Gauntlets of Hill Giant Strength.
const GAUNTLETS: &str = "S_LOW_HouseOfHope_Treasures_Gauntlets_HillGiantStrength_1cb8450d-016f-43d4-bb44-79688170f073";
/// His Amulet of Greater Health.
const AMULET: &str = "S_LOW_HouseOfHope_Treasures_Amulet_50c4fc37-881c-4ced-9940-7f3757943475";
/// The hatch in the main corridor that goes down to the prison.
const HATCH: &str = "S_DOOR_HoH_HatchToEngine_1b108f4d-190c-4d17-aabe-80e8aa9e7089";
/// Below what height one stands in the prison.
const PRISON: Done = Done::Below(-30.0);
/// The button that opens the cell.
const CELL_BUTTON: &str = "S_LOW_HouseOfHope_PrisonDoorButton_74f9b2b5-204c-4f8c-9fef-499c67ab3ac0";
/// The cell's door.
const CELL: &str = "S_DOOR_HoH_Metal_Single_A_000_641d6a8a-1376-4232-a65f-71e06d3b48dd";
/// Hope's chains.
const CHAINS: (&str, &str) = ("LOW_HouseOfHope_HopeChain01_72fe50a0-0e3d-44f5-ab1b-b1789984a0ff", "LOW_HouseOfHope_HopeChain02_9961735c-df6f-4146-bbae-7d778f8e96c5");
/// Set once both are broken: Hope goes with the party.
const RESCUED: Done = Done::Flag("LOW_HouseOfHope_Event_HopeRescued_119342c6-2a7b-8c90-e96e-3f3a5930e91a");
/// Hope herself.
const HOPE: &str = "S_LOW_RealHope_1947e869-a95d-43c6-81f7-b4c4f90d95ce";
/// Set when she has fallen.
const HOPE_LOST: &str = "LOW_HouseOfHope_State_HopeDefeated_98f3ca61-a2dd-4d17-81b8-c516c5ce9e4d";
/// Yurgir, let out of his contract in the Gauntlet of Shar: he turns on Raphael.
const YURGIR: &str = "S_GLO_Orthon_1dc8091d-2af6-4d33-9268-998ef266d19c";
/// Set as he takes his leave.
const YURGIR_LEFT: Done = Done::Flag("LOW_HouseOfHope_Event_OrthonLeaves_21f49b19-2a45-72b1-fbb7-ce817ce8a1cc");
/// Raphael, as he is told in his own house.
const RAPHAEL: &str = "S_GLO_Monitor_f65becd6-5cd7-4c88-b85e-6dd06b60f7b8";

/// The gem over Raphael's stash, south of the boudoir: an easy roll of Wisdom wakes it, a hard one of Arcana has it open the stash, and a roll lost only throws one back a step
/// (Act3b_LOW_HouseOfHope_Hideout.txt).
const STASH_GEM: &str = "S_LOW_HouseOfHope_SecretStashKeyhole_4fa176d6-ca4b-42bc-b4a5-772e130f8595";
/// The stash's door.
const STASH: &str = "S_LOW_HouseOfHope_ClosetDoor_b38ebbed-e087-474b-9647-09688c60b57b";
/// The contract Mol signed with him, on a shelf in it.
const MOLS_CONTRACT: &str = "S_LOW_HouseOfHope_MolContract_5fa7c7b9-cdf0-42ef-b75a-96b1f34073c3";
/// The step that has the stash opened, and the one that has the contract out of it.
const STASH_OPENED: &str = "open Raphael's stash by its gem";
/// The step that has the Orphic Hammer back from Hope.
const HAMMER_LIFTED: &str = "lift the Orphic Hammer out of Hope's pack";
/// See [`STASH_OPENED`].
const CONTRACT_TAKEN: &str = "take Mol's contract out of Raphael's stash";
/// Mol, with the Fetcher's Brats in the Guildhall by then.
pub(in crate::play::story::walkthrough) const MOL: &str = "S_DEN_ThiefHideoutLeader_c8ab1ca6-96bb-467e-91c9-af87bc4d3925";
/// Set as she promises to stand by the party in the last battle.
const MOL_HELPS: Done = Done::Flag("LOW_Guildhall_State_MolHelpsPlayerInEND_5c4d5b0f-a9bb-4fe0-8003-2af9213a64b0");
/// Set when she will not: the roll with her was lost, or she was told that her patron is dead.
const MOL_LOST: &[&str] = &["LOW_Guildhall_State_MolWillNotHelpInEND_0679c4ff-799b-cbe2-b5b2-2abcbe35d9d9", MOL_KNOWS];
/// Set when she knows who killed Raphael.
const MOL_KNOWS: &str = "LOW_Guildhall_ThiefHideoutLeader_KnowsRaphaelDead_6fa72d7b-dd9d-bdeb-c13e-cf159315964e";

/// Answers to Raphael that have Korrilla leave him, and end in the fight.
const DEFIANT: &[&str] = &["chance to be free", "let's finish this", "it's over, raphael", "freeing hope", "hoping to kill you"];
/// Answers that would give the hammer back, or in.
const YIELDING: &[&str] = &["let me leave", "one final proposition", "never get the crown", "if i die"];

/// Answers that win Hope's likeness over.
const TO_HOPE: &[&str] = &[
    "of course",
    "if i can, i will",
    "what is it?",
    "find the orphic hammer",
    "any way i can help you",
    "don't go",
    "don't leave",
    "maybe i can help you",
    "bring the hammer",
    "make sure i'm ready",
    "let's do this",
    "i'll go find it",
];
/// Answers that lose her.
const NOT_TO_HOPE: &[&str] = &["not telling you", "don't have time", "i'm done with this", "good riddance", "more trouble than", "without you"];
/// Answers that end in blows with Haarlep.
const TO_HAARLEP: &[&str] = &["not going to play", "not happening", "to kill you", "enough of your sick game", "attack", "fight your way out"];
/// Answers that end in Haarlep's bed, or worse.
const NOT_TO_HAARLEP: &[&str] = &["heart and soul", "lie down", "remove your garments", "have my body", "my body is now yours", "surrender your body", "do as they please"];

/// A step inside the house before anybody in it is robbed: at once, before all else, and an alarm is taken back.
const fn quiet(name: &'static str, needs: &'static Done, goal: Goal, done: Done) -> Objective {
    Objective { needs: Some(needs), held: true, hurried: true, optional: true, undo: &[ALARM], ..plain(name, "CTY_Main_A", goal, done) }
}

/// A step inside it once the hammer is taken: the halls burn, and what burns is walked through.
const fn loud(name: &'static str, needs: &'static Done, goal: Goal, done: Done) -> Objective {
    Objective { needs: Some(needs), held: true, hurried: true, optional: true, braves: true, undo: &[HOPE_LOST], ..plain(name, "CTY_Main_A", goal, done) }
}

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
    // (The papers below her shop name her; a hundred gold has her say what she does; the rest is one roll. But she has nothing on offer save her wares for a party that has not heard of the
    // hammer: 330 m were walked to her for that, 2026-12-30.)
    Objective {
        optional: true,
        needs: Some(&Done::Either(&OFFER_HEARD, &Done::GivenUp(RAPHAEL_HEARD_OUT))),
        prefer: &[
            "waive the fee",
            "skilled thief",
            "infernal items is impressive",
            "perchance a diabolist",
            "reading material downstairs",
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
    // (Rested, for nobody rests in there but in the boudoir's pool, and with the strongest three beside Wyll. Once inside it is done for good: the way
    // out is Raphael's to bar, and a party come out again owes the house nothing. No passage: what stands later in the line was under way already.)
    Objective {
        optional: true,
        rested: true,
        once: true,
        // (Karlach was asked for too: she stood in the sewers in the sixth run, sent home and never got there, and the house would have been given up for her.)
        with: &[GALE, LAEZEL, SHADOWHEART],
        // (Nor while Gale waits at Mystra's shrine: asked along as he walked out of the camp to it, he answered nobody, and the house was given up for want of him, 2026-12-31.)
        needs: Some(&Done::Both(&GATE_OPEN, &super::gale::GALE_AT_HAND)),
        undo: &[ALARM],
        ..plain("break into the House of Hope", "CTY_Main_A", Goal::Use(GATE), Done::Either(&INSIDE, &FELL))
    },
    Objective { prefer: TO_HOPE, avoid: NOT_TO_HOPE, ..quiet("promise Hope to free her", &Done::Both(&INSIDE, &Done::There(SPIRIT)), Goal::Talk(SPIRIT), AGREED) },
    // (Her likeness comes, and speaks, as somebody walks up to where it will stand.)
    Objective { prefer: TO_HOPE, avoid: NOT_TO_HOPE, ..quiet("walk up to where Hope calls", &INSIDE, Goal::Reach(SPIRIT, 1.5), AGREED) },
    // (Struck, or dead, he alarms the house: he is only frightened. Lost, the roll is taken back.)
    Objective {
        guided: true,
        retries: 8,
        prefer: &["come for the hammer", "karlach demonsbane", "how about i break bits of you", "verillius receptor"],
        avoid: &["leave", "admire", "confiscate", "take a look at the crown", "highlights", "met hope", "attack"],
        ..quiet("frighten the archivist out of his invitation", &Done::Both(&INSIDE, &AGREED), Goal::Talk(ARCHIVIST), Done::Either(&Done::Held(INVITATION), &Done::Gone(CURTAIN)))
    },
    quiet("part the boudoir's curtain", &Done::Both(&INSIDE, &Done::Held(INVITATION)), Goal::Use(CURTAIN), Done::Gone(CURTAIN)),
    Objective { prefer: TO_HAARLEP, avoid: NOT_TO_HAARLEP, focus: &[HAARLEP], ..quiet("strike Haarlep down", &Done::Both(&INSIDE, &Done::Gone(CURTAIN)), Goal::Attack(HAARLEP), Done::Dead(HAARLEP)) },
    quiet("take the key of Raphael's safe off Haarlep", &Done::Both(&INSIDE, &Done::Dead(HAARLEP)), Goal::Take(SAFE_KEY), Done::Either(&Done::Held(SAFE_KEY), &Done::Opened(SAFE))),
    quiet("press the button under Raphael's portrait", &Done::Both(&INSIDE, &Done::Held(SAFE_KEY)), Goal::Use(PORTRAIT), Done::There(SAFE)),
    quiet("open Raphael's safe", &Done::Both(&INSIDE, &Done::Both(&Done::Held(SAFE_KEY), &Done::There(SAFE))), Goal::Use(SAFE), Done::Either(&Done::Opened(SAFE), &Done::Held(NOTES))),
    quiet("take Raphael's notes", &Done::Both(&INSIDE, &Done::Opened(SAFE)), Goal::Take(NOTES), Done::Either(&Done::Held(NOTES), &WORD)),
    quiet("read the word in Raphael's notes", &Done::Both(&INSIDE, &Done::Held(NOTES)), Goal::Use(NOTES), WORD),
    quiet(BATHE, &Done::Both(&INSIDE, &Done::Dead(HAARLEP)), Goal::UseOnce(SPOUT), Done::Either(&Done::GivenUp(BATHE), &HAMMERED)),
    Objective { prefer: &["heart's desire", "it is i, raphael"], avoid: &["leave"], ..quiet("tell the plinth Raphael's word", &Done::Both(&INSIDE, &WORD), Goal::Use(PLINTH), UNCOVERED) },
    // (Here the house wakes, and fire runs through its halls. The hammer is what brings the alarm about: no undoing it from here on.)
    Objective { prefer: &["heart's desire"], undo: &[], ..quiet("take the Orphic Hammer", &Done::Both(&INSIDE, &UNCOVERED), Goal::Take(HAMMER), Done::Either(&HAMMERED, &RESCUED)) },
    loud(
        "take Raphael's gauntlets of a giant's strength",
        &Done::Both(&INSIDE, &Done::Flag(ALARM)),
        Goal::Take(GAUNTLETS),
        Done::Either(&Done::Held(GAUNTLETS), &Done::GivenUp("take Raphael's gauntlets of a giant's strength")),
    ),
    loud(
        "take Raphael's amulet of greater health",
        &Done::Both(&INSIDE, &Done::Flag(ALARM)),
        Goal::Take(AMULET),
        Done::Either(&Done::Held(AMULET), &Done::GivenUp("take Raphael's amulet of greater health")),
    ),
    Objective {
        stays: true,
        sleepless: true,
        optional: true,
        ..loud(BATHE_BETWEEN, &Done::Both(&INSIDE, &HAMMERED), Goal::UseOnce(SPOUT), Done::Either(&Done::GivenUp(BATHE_BETWEEN), &Done::Either(&PRISON, &Done::Either(&RESCUED, &FELL))))
    },
    loud("go down to Hope's prison", &Done::Both(&INSIDE, &HAMMERED), Goal::Use(HATCH), Done::Either(&PRISON, &RESCUED)),
    loud("open Hope's cell", &Done::Both(&INSIDE, &Done::Both(&HAMMERED, &PRISON)), Goal::Use(CELL_BUTTON), Done::Either(&Done::Opened(CELL), &RESCUED)),
    // (By the one with the hammer alone, the others at the ladder: the guards are beaten by then, and the platforms are small and a jump apart. Called back
    // for those who had not jumped after it, Wyll was turned round in the middle of each blow, and the chain was given up, 2026-12-23.)
    Objective {
        alone: true,
        apart: true,
        ..loud("break Hope's first chain", &Done::Both(&INSIDE, &Done::Both(&HAMMERED, &Done::Opened(CELL))), Goal::Cast(CHAIN_BREAKER, CHAINS.0), Done::Either(&Done::Destroyed(CHAINS.0), &RESCUED))
    },
    Objective {
        alone: true,
        apart: true,
        ..loud("break Hope's second chain", &Done::Both(&INSIDE, &Done::Both(&HAMMERED, &Done::Opened(CELL))), Goal::Cast(CHAIN_BREAKER, CHAINS.1), Done::Either(&Done::Destroyed(CHAINS.1), &RESCUED))
    },
    // (Not hurried: what was taken is put on here. Nobody goes to camp from the house, and none of its nights are to be had.)
    Objective { hurried: false, stays: true, sleepless: true, ..loud(BATHE_AGAIN, &Done::Both(&INSIDE, &RESCUED), Goal::UseOnce(OTHER_SPOUT), Done::Either(&Done::GivenUp(BATHE_AGAIN), &FELL)) },
    // (He comes as all of the party stand in the foyer again, or as one of them uses the gate. Once he is there the gate is let be: used again as the talk
    // with him ended, it took the party out of the house in the fight's first round, and left him standing, 2026-12-23.)
    Objective {
        passage: true,
        prefer: DEFIANT,
        avoid: YIELDING,
        ..loud("call Raphael out at the gate", &Done::Both(&INSIDE, &RESCUED), Goal::Use(GATE_BACK), Done::Either(&Done::There(RAPHAEL), &FELL))
    },
    // (Each of the four pillars of souls gives his blows a die of fire, but without any of them he takes his greater shape: they are let stand, and all
    // strike at him.)
    Objective {
        guard: &[HOPE, YURGIR],
        focus: &[RAPHAEL],
        prefer: DEFIANT,
        avoid: YIELDING,
        ..loud("beat Raphael", &Done::Both(&INSIDE, &Done::Both(&RESCUED, &Done::There(RAPHAEL))), Goal::Attack(RAPHAEL), FELL)
    },
    // (Hope speaks up of herself as he falls, over whatever is pursued then, and takes her leave in that talk: gone up to afterwards, she had six times over
    // only a word to say, 2026-12-23.)
    Objective {
        prefer: &["good luck, yurgir", "earned a break", "my own frontline", "farewell. and good luck", "we're fine, hope", "can reconcile", "what will you do", "where will you go"],
        avoid: &["you included", "hideous", "killed her", "didn't deserve", "your tears", "made her choice"],
        ..loud("bid Yurgir farewell", &Done::Both(&INSIDE, &Done::Both(&FELL, &Done::There(YURGIR))), Goal::Talk(YURGIR), Done::Either(&YURGIR_LEFT, &Done::GivenUp("bid Yurgir farewell")))
    },
    // (With the house's master dead nobody in it minds any more: Mol's contract out of his stash, which is what she is won by. "all allies must be available for the final battle", the
    // user, 2026-12-24. Held as the way out below is: not held, they were never come to, the held one first, and two campaigns left without it, 2026-12-28. A gem that will not open is given up
    // after its patience, and keeps nobody in the Hells.)
    Objective {
        guided: true,
        hurried: false,
        each: Some(Ability::Intelligence),
        retries: 16,
        ..loud(
            STASH_OPENED,
            &Done::Both(&INSIDE, &FELL),
            Goal::Use(STASH_GEM),
            Done::Either(&Done::Opened(STASH), &Done::Either(&Done::Held(MOLS_CONTRACT), &Done::Either(&MOL_HELPS, &Done::GivenUp(STASH_OPENED)))),
        )
    },
    loud(
        CONTRACT_TAKEN,
        &Done::Both(&INSIDE, &Done::Both(&FELL, &Done::Opened(STASH))),
        Goal::Take(MOLS_CONTRACT),
        Done::Either(&Done::Held(MOLS_CONTRACT), &Done::Either(&MOL_HELPS, &Done::GivenUp(CONTRACT_TAKEN))),
    ),
    // (Handed to her while she walked with the party, she stays behind with it: the party's loads were shared out with her in the prison, the hammer among them, and Voss and the last battle were
    // to do without it, 2026-12-28. The story has her mind no theft, and Astarion's hand is sure enough for the dice to be no matter.)
    Objective {
        retries: 12,
        hurried: false,
        undo: &[],
        ..loud(HAMMER_LIFTED, &Done::Both(&INSIDE, &Done::Both(&FELL, &Done::Lacks(HAMMER))), Goal::Pocket(HOPE, HAMMER), Done::Either(&Done::Held(HAMMER), &Done::GivenUp(HAMMER_LIFTED)))
    },
    Objective { passage: true, undo: &[], ..loud("step back out of the House of Hope", &Done::Both(&INSIDE, &FELL), Goal::Use(GATE_BACK), OUTSIDE) },
    // (Gone out without the contract, the gate above Helsik's shop stands open still.)
    Objective {
        passage: true,
        undo: &[],
        ..loud(
            "go back into the House of Hope for Mol's contract",
            &Done::Both(&GATE_OPEN, &Done::Both(&FELL, &OUTSIDE)),
            Goal::Use(GATE),
            Done::Either(&INSIDE, &Done::Either(&Done::Held(MOLS_CONTRACT), &Done::Either(&MOL_HELPS, &Done::Either(&Done::GivenUp(STASH_OPENED), &Done::GivenUp(CONTRACT_TAKEN))))),
        )
    },
    Objective {
        with: &[ASTARION],
        hurried: false,
        passage: true,
        undo: &[],
        ..loud(
            "go back into the House of Hope for the Orphic Hammer",
            &Done::Both(&GATE_OPEN, &Done::Both(&FELL, &Done::Both(&OUTSIDE, &Done::Lacks(HAMMER)))),
            Goal::Use(GATE),
            Done::Either(&INSIDE, &Done::Either(&Done::Held(HAMMER), &Done::GivenUp(HAMMER_LIFTED))),
        )
    },
    // (Her fee is the gauntlets, the best there are for a giant's strength: they are kept, by a word on what became of the devil in his own home. The one more word that ends the quest
    // LOW_HelsikDeal, which no campaign had gone back for (the audit of all journals, 2026-12-27); the gate leads out right above her shop.)
    Objective {
        optional: true,
        guided: true,
        needs: Some(&Done::Both(&PROMISED, &Done::Both(&FELL, &OUTSIDE))),
        prefer: &["everything i took from the house is mine", "i just killed a devil in his own home"],
        avoid: &["all yours", "take them", "not anymore", "with the gauntlets", "can't afford", "yes i do", "attack", "usual wares", "leave"],
        ..plain("settle up with Helsik for the gauntlets", "CTY_Main_A", Goal::Talk(HELSIK), SETTLED)
    },
    // (She is not told that he is dead: he was her patron, and she never forgives it.)
    Objective {
        optional: true,
        guided: true,
        retries: 8,
        needs: Some(&Done::Held(MOLS_CONTRACT)),
        undo: MOL_LOST,
        prefer: &["found the contract you signed", "is this how you survived", "i'm impressed. you saw an opportunity", "make sure we're all on the winning team", "lend me the power of your pact"],
        avoid: &["raphael's dead", "i killed raphael", "leave"],
        ..plain("show Mol the contract she signed with Raphael", "CTY_Main_A", Goal::Talk(MOL), MOL_HELPS)
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alarm_is_taken_back_until_the_hammer_is_taken_and_hope_s_death_after() {
        let at = |name: &str| LINE.iter().position(|o| o.name == name).unwrap();
        let hammer = at("take the Orphic Hammer");
        assert!(LINE[at("promise Hope to free her")..hammer].iter().all(|o| o.held && o.undo.contains(&ALARM)));
        assert!(LINE[hammer].undo.is_empty(), "it raises the alarm itself");
        assert!(LINE[hammer + 1..at("open Raphael's stash by its gem")].iter().all(|o| o.held && o.braves && o.undo.contains(&HOPE_LOST)));
    }

    #[test]
    fn every_step_inside_waits_for_the_party_to_be_there() {
        let into = LINE.iter().position(|o| o.name == "break into the House of Hope").unwrap();
        let out = LINE.iter().position(|o| o.name == "step back out of the House of Hope").unwrap();
        assert!(LINE[into + 1..=out].iter().all(|o| matches!(o.needs, Some(need) if *need == INSIDE || matches!(need, Done::Both(inside, _) if **inside == INSIDE))));
        assert!(LINE[..=into].iter().all(|o| !o.held), "and none before it holds the city's line up");
    }

    #[test]
    fn no_answer_wished_for_is_also_kept_from() {
        for o in LINE {
            assert!(o.prefer.iter().all(|p| !o.avoid.iter().any(|a| p.contains(a))), "{}", o.name);
        }
    }
}
