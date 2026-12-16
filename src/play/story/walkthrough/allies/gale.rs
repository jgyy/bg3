//! Gale and the Crown of Karsus (Act3b_ORI_Gale.txt): the Annals read, Elminster heard, Mystra asked. Every answer keeps him from the
//! crown: swayed to it he ends as a god, or dead.

use super::super::act3::{CLASPED_BOOK, FROM_VAULT, TO_VAULT};
use super::super::{plain, Done, Goal, Objective, GALE};

/// The Annals of Karsus, in the Sorcerous Vault.
const ANNALS: &str = "S_LOW_KarsusNotes_0bf067e2-6b9e-4a5e-9c04-e732db3fcc02";
/// Set when they have been read.
const KARSUS_READ: &str = "ORI_Gale_Knows_ReadKarsusNotes_2b0e541f-f49e-7e82-27d6-15fccd6ff1ff";
/// Set when Gale was kept from reading them.
const KARSUS_KEPT: &str = "ORI_Gale_State_PlayersStoppedFromReadingKarsus_568aaa31-b90f-48bc-8f2c-af34b54a1c0c";
/// Set when Elminster has given him Mystra's summons (in Sorcerous Sundries if Gale reads there, else in camp with a "!").
const ELMINSTER_MET: &str = "ORI_Gale_State_Met_ElminsterInWYR_82b0cbde-1d3b-1f67-86a8-d05744462209";
/// Mystra's statue in the Stormshore Tabernacle.
const MYSTRA_STATUE: &str = "S_LOW_MystraStatue_ab6b7142-2333-4b38-9506-fb3e72157145";
/// Set when Gale has been before her.
const MYSTRA_HEARD: &str = "ORI_Gale_State_MystraOM_40a7e59c-2473-504b-27ec-b2903fd5cf96";
/// Set when he was talked out of it.
const MYSTRA_REFUSED: &str = "ORI_Gale_MystraOM_State_RefusedOM_617d8194-0aa8-4fd9-9c8c-c6fd545afd64";
/// Answers that keep Gale from the Crown of Karsus.
const NO_CROWN: &[&str] = &[
    "here - you should read",
    "shall we see what's inside",
    "see what it says",
    "give the book to gale",
    "do what you must",
    "find it chasing karsus' shadow",
    "it just isn't the crown",
    "great man, gale",
    "going to cure you",
    "take up mystra's offer",
    "karsus' magic must be destroyed",
    "seeking a way to destroy it",
    "over-reaching leads",
    "enlightening read",
    "you should meet her",
    "hear gale out",
    "seek her forgiveness",
    "you must hear her out",
    "ready for this, gale",
    "audience with a goddess seems reasonable",
    "if you want to go, you should go",
];
/// Answers that send him after it, or keep the matter from its end.
const CROWN: &[&str] = &[
    "the crown sounds promising",
    "no question - you must do this",
    "the crown must be ours",
    "won't stand in your way",
    "support you, no matter",
    "time to make you a god",
    "too good to pass up",
    "you must take it",
    "more ambitious than this",
    "make her squirm",
    "going to re-forge it",
    "we don't owe her anything",
    "shouldn't go to her",
    "don't need mystra's help",
    "forget about the book",
    "speak no more of this",
    "tell her exactly what's coming",
    "until tonight",
];

/// The stretch, in order.
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    // (Tolna's office is forbidden ground: the host goes in alone.)
    Objective {
        optional: true,
        alone: true,
        apart: true,
        ..plain("wake the vault's portal in Tolna's office", "CTY_Main_A", Goal::UseOnce(CLASPED_BOOK), Done::Either(&Done::SetFoot("CTY_SorcerousSundriesBasement"), &Done::Near(FROM_VAULT, 150.0)))
    },
    Objective { optional: true, alone: true, apart: true, ..plain("go down into the Sorcerous Vault", "CTY_Main_A", Goal::Use(TO_VAULT), Done::SetFoot("CTY_SorcerousSundriesBasement")) },
    Objective { optional: true, alone: true, apart: true, ..plain("take the Annals of Karsus", "CTY_Main_A", Goal::Take(ANNALS), Done::Either(&Done::Held(ANNALS), &Done::Flag(KARSUS_READ))) },
    Objective { optional: true, alone: true, passage: true, ..plain("leave the Sorcerous Vault", "CTY_Main_A", Goal::Use(FROM_VAULT), Done::Far(FROM_VAULT, 150.0)) },
    // (The book is a thing in the pack, where `Goal::Use` walks to things in the world. `Talk(GALE)` does it too, once the book is in the pack.)
    Objective {
        optional: true,
        with: &[GALE],
        prefer: NO_CROWN,
        avoid: CROWN,
        undo: &[KARSUS_KEPT],
        ..plain("let Gale read the Annals of Karsus", "CTY_Main_A", Goal::Talk(GALE), Done::Flag(KARSUS_READ))
    },
    // (He shows a "!" in camp and is heard there by talkers.rs without an objective; this one holds the line till he has been.)
    Objective {
        optional: true,
        needs: Some(&Done::Flag(KARSUS_READ)),
        prefer: NO_CROWN,
        avoid: CROWN,
        ..plain("hear Elminster out for Gale", "CTY_Main_A", Goal::Nights, Done::Either(&Done::Flag(ELMINSTER_MET), &Done::Flag(MYSTRA_HEARD)))
    },
    // (Never before the book is read: there is no audience then. The talk with Gale opens as he comes near the statue; he goes to her alone.)
    Objective {
        optional: true,
        needs: Some(&Done::Flag(ELMINSTER_MET)),
        with: &[GALE],
        prefer: NO_CROWN,
        avoid: CROWN,
        undo: &[MYSTRA_REFUSED],
        ..plain("bring Gale before Mystra", "CTY_Main_A", Goal::Use(MYSTRA_STATUE), Done::Either(&Done::Flag(MYSTRA_HEARD), &Done::Flag(MYSTRA_REFUSED)))
    },
];
