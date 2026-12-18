//! The first act's side quests of the githyanki crèche's own: the three loose parasites of the infirmary and the plaque of the Blood of
//! Lathander (Act1b_CRE_GithInfirmary.txt, Act1b_CRE_Journal.txt, Act1b_CRE_Monastery_Misc.txt).
//!
//! Every step waits for the crèche's last egg to be settled (`EGG_SETTLED`): the egg is had of its keeper in a talk that the hatchery's
//! peace is a condition of, and a crèche turned hostile sends its caretaker to his battle station (Act1b_CRE_Creche_Misc.txt:205,
//! `PROC_CRE_BattleStations`). The steps stand before the egg's own in the line, but as side matters waiting for what they need they are
//! passed over until the egg is in the pack; the line then comes back to them, ahead of "leave the githyanki crèche", with the party still
//! inside.
//!
//! Left out on purpose: the zaith'isk (the healer's machine that draws a parasite out and gives the Awakened passive: three saves of 12, 15
//! and 18 that a host of the fourth level passes four times in a hundred, each failure a lasting debuff that the bot answers by loading the
//! last save, so the step would be loaded and sat in again without end, Act1b_CRE_GithInfirmary.txt:482-508), the captain's and the
//! Inquisitor's chain (it ends in `PROC_CRE_CrecheHostile` and a fight the party of the fourth level cannot win,
//! Act1b_CRE_ChainOfCommand.txt:1266-1270, 1395-1415), the astral prison, the Blood of Lathander itself (three weapons from eagles' and
//! guardians' ground, then a trap room that turns the crèche hostile), the blue jay (it speaks only to who has Speak with Animals,
//! Act1b_CRE_Exterior.txt:5) and the second Orpheus disc (a child beaten by his teacher, a Persuasion check of 21, and a script that has the
//! teacher kill the child once the party leaves the room unanswered, Act1b_CRE_YouthTraining.txt:128-134).

use super::super::*;

/// The three loose parasites of the infirmary (objects/CRE_Main_A.txt:519, 149, 171): githyanki-owned, on tables of the office and the ward.
const JARS: [&str; 3] =
    ["UNI_TadpolePowerJar_000_57fb4c9e-a764-42da-83a2-34c932f02991", "UNI_TadpolePowerJar_001_19428f57-4a23-433d-bb51-9a7d996a5fe9", "UNI_TadpolePowerJar_002_1bbf5e35-7876-49ca-8562-e1f5db300611"];

/// The sign of the monastery's empty display of the Blood of Lathander (Act1b_CRE_Monastery_Misc.txt:5, 100-118; objects/CRE_Main_A.txt:1231):
/// reading it is a step of the quest of the Blood, and puts nothing in danger.
const PLAQUE: &str = "S_CRE_FakeBloodPlaque_dc0ee6fd-c2b8-4b58-b28d-9dc2704a06b7";

/// The step that takes up the specimen `jar` where it lies (as `walkthrough::tadpoles` does: owned, so taken only out of sight, and only once
/// the crèche's egg is settled).
const fn jar(name: &'static str, jar: &'static str) -> Objective {
    Objective { optional: true, unwatched: true, needs: Some(&EGG_SETTLED), ..plain(name, "CRE_Main_A", Goal::Take(jar), Done::Destroyed(jar)) }
}

/// Its objectives, in order.
pub(crate) const LINE: &[Objective] = &[
    // Objects of the infirmary (objects/CRE_Main_A.txt:519, 149, 171): the single one on the office's table and the pair in the ward. Taken out of
    // sight of the githyanki (`lock::unseen`), the way the third act's are.
    jar("take the parasite of the infirmary's office", JARS[0]),
    jar("take the first parasite of the infirmary's ward", JARS[1]),
    jar("take the second parasite of the infirmary's ward", JARS[2]),
    // Act1b_CRE_Journal.txt:35-38: the plaque (an item with a narrator's talk, Act1b_CRE_Monastery_Misc.txt:5, 105-118) is read, and the quest of
    // the Blood of Lathander has its first step (30 experience, bg3.wiki "Find the Blood of Lathander"). It lies in the monastery, so it waits for
    // the party to be out of the crèche again, which "leave the githyanki crèche" brings about; the road back up to the trail comes after it.
    Objective {
        optional: true,
        needs: Some(&Done::Both(&EGG_SETTLED, &Done::Far(CRECHE_WAYPOINT, CRECHE_WIDE))),
        ..plain("read the plaque of the Blood of Lathander", "CRE_Main_A", Goal::Use(PLAQUE), Done::Step("CRE_BloodOfLathander", "ReadLathanderPlaque"))
    },
];
