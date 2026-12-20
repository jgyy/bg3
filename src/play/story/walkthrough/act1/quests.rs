//! The first act's quests of the journal that the Shadowfell's pool is not stepped into without (the user's wish, 2026-12-20: every quest of the first
//! act completed before the second), each with the objectives that bring it about; the table the journal's gate goes by (see `explore::areas::journal`).
//!
//! Only the quests whose end the story closes of itself on being brought about are listed: a quest that goes on into a later act ("Free the Artist" is
//! the one of the portrait in the third) or that was lost to the party long ago ("Rescue the Trapped Man": Benryn died in the first save) is never closed
//! in this act, and the gate would hold the party for hours at the pool for it.

use super::super::Quest;

/// The step of the line that the gate guards: the way into the second act.
const THE_POOL: &str = "step into the pool to the Shadowfell";

/// The quests.
pub(crate) const QUESTS: &[Quest] = &[
    // Mayrina (Act1_HAG_HagSpawn.txt): freed from the hag's cage, and her husband's wand given her at his grave, the journal's "LeftHusband" (which closes it).
    Quest { id: "HAG_HagSpawn", title: "Save Mayrina", before: THE_POOL, by: &["hear Mayrina out in the lair", "give Mayrina the wand at her husband's grave"] },
    // The Missing Shipment (Act1_PLA_ZhentShipment_Journal.txt:637-728): Rugan heard out in the gnolls' cave and Zarys reported to in the hideout under the barn;
    // the journal closes it with whichever of its `Rewarded_*` steps the talk ends in (so the story closes it of itself, as a live read of the journal
    // showed it closed once these steps were had; the shipment's chest is never opened, nor Rugan forced).
    Quest {
        id: "PLA_ZhentShipment",
        title: "Find the Missing Shipment",
        before: THE_POOL,
        // (The way into the hideout is a step of it too: Zarys's report waits for the party to stand in the cave, and a quest whose last step waited for
        // a place nothing took the party back to would be held at the pool for hours.)
        by: &[
            "hear the shipment's guard Rugan out in the gnolls' cave",
            "go down the hatch in the barn at Waukeen's Rest",
            "slide the Zhentarim's wardrobe aside",
            "go down the stairs behind the wardrobe to the Zhentarim's hideout",
            "report to Zarys in the Zhentarim's hideout",
        ],
    },
    // Avenge Glut's Circle (Act1_UND_MyconidCircle_BroodingMyconid.txt; `side::underdark::LATE`): Gekh put down and Spaw told, Glut shown the body and his war on
    // Spaw's circle refused, which the journal closes at once with its "RefusedCircle" (the last step is the refusal, not Glut's death after it: the quest is closed
    // before he falls, and a last step done only then would have it taken for lost). An earlier live read of the journal showed it closed once these were had.
    Quest {
        id: "UND_BroodingSovereign",
        title: "Avenge Glut's Circle",
        before: THE_POOL,
        by: &[
            "tell the myconids' sentinel the truth of the parasite",
            "hear Sovereign Spaw out on the duergar by the lake",
            "put down Gekh Coal, the lone duergar of the Decrepit Village",
            "ask Glut along to see the duergar dead",
            "show Glut the lone duergar's body",
            "refuse Glut his war on Spaw's circle",
        ],
    },
    // The Blood of Lathander (Act1b_CRE_Lance.txt, Act1b_CRE_WeaponsPuzzle.txt): the crest set in the Lance's panel and the Blood taken without a fight.
    Quest {
        id: "CRE_BloodOfLathander",
        title: "Find the Blood of Lathander",
        before: THE_POOL,
        by: &["lay the monastery's three ceremonial weapons in the Abbots' stands", "set the Dawnmaster's Crest in the Lance's panel", "take the Blood of Lathander from its altar"],
    },
];
