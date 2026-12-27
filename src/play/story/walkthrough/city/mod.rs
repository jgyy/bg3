//! The third act's quests that the story itself does not ask for (the user's wish, 2026-12-17: every quest completed), each with the steps
//! that bring it about, and the table of them the gates go by (see `explore::areas::journal`).

use super::{plain, Done, Goal, Objective, Quest};

pub(crate) mod questing;
pub(super) mod rivington;
pub(in crate::play::story::walkthrough) mod road;
pub(crate) mod urge;
pub(super) mod valeria;
pub(super) mod wheel;
pub(super) mod wyrmway;

/// The journey back to Rivington and Wyrm's Rock from the Lower City.
pub(crate) const BACK_OVER_THE_BRIDGE: &str = "go back over the bridge for the quests left there";
/// The boat to the Morphic Pool, which closes the act.
pub(crate) const THE_BOAT: &str = "take the boat to the Morphic Pool";

/// That journey, made only while a quest has a step to be taken there.
pub(super) const TRIP: &[Objective] =
    &[Objective { once: true, optional: true, needs: Some(&Done::Owed("BGO_Main_A")), ..plain(BACK_OVER_THE_BRIDGE, "CTY_Main_A", Goal::Travel("Wyrm's Rock"), Done::LeftLevel("CTY_Main_A")) }];

/// The quests.
pub(crate) const QUESTS: &[Quest] = &[
    Quest {
        id: "ORI_COM_Wyll",
        title: "The Blade of Frontiers",
        before: THE_BOAT,
        by: &[
            "light the Wyrmway's torches",
            "go into the Wyrmway",
            "answer Balduran's statue",
            "pass the trial of Insight",
            "pass the trial of Strategy",
            "break the painting of Justice",
            "hold the torch of Courage",
            "go down to the wyrm's sanctum",
            "have the sanctum's door opened",
            "wake and beat Ansur",
            "hear what Wyll will be",
        ],
    },
    Quest { id: "ORI_COM_Wyll_SUB_Wyrmway", title: "Wyrmway", before: THE_BOAT, by: &["light the Wyrmway's torches", "go into the Wyrmway", "wake and beat Ansur"] },
];
