//! "Murder in Baldur's Gate": to become an Unholy Assassin of Bhaal, the party is judged by Sarevok's court and slaughters the creature it
//! has hung up, Valeria (Act3b_LOW_MurderTribunal.txt). The run fought the court instead and means to have her at its side in the last battle:
//! this is played on a branch, from before the court was met, and the run, in which she lives, is loaded again after it.

use super::super::act3::SAREVOK;
use super::super::city::valeria::VALERIA;
use super::super::{plain, Done, Goal, Objective};
use super::{Branch, Leg};
use crate::play::story::HOST;

/// The quicksave made before the death knight at the court's door (2026-12-22, `saves-aside/kept`): five victims' hands, which Dolor carried,
/// are in the host's pack.
const BEFORE_THE_COURT: (bool, u64) = (true, 1201);
/// Steam's own name of the achievement.
const MURDER: &str = "BG3_Quest25";
/// Set as the court has found its aspirant worthy: the door of the slaughterhouse opens, and all go there.
const FOUND_WORTHY: &str = "LOW_MurderTribunal_State_StartedBaptism_9231a565-3cf9-4754-a9c4-db02e7f0eeb8";
/// Set as Sarevok has named the offering.
const OFFERING_NAMED: &str = "LOW_MurderTribunal_Valeria_Knows_IsBaptismSacrifice_dc320d5b-ed30-4744-8163-efd94e52844f";
/// Set on who has bathed in the blood of the offering.
const BATHED: &str = "LOW_MurderTribunal_State_PerformedBaptism_3e61965d-3413-13fc-efab-46adb1a20060";
/// The font beneath the offering.
const FONT: &str = "S_LOW_MurderTribunal_Baptism_Bloodbath_Box_d84bf38f-0f7b-4100-9f5c-f6ad2144daa0";

/// The branch.
pub(super) const ASSASSIN: Branch = Branch {
    name: "assassin",
    achievement: MURDER,
    from: BEFORE_THE_COURT,
    begins: "get past the death knight",
    legs: &[
        Leg::Main(&["get past the death knight"]),
        Leg::Own(&[
            plain("be judged by the Murder Tribunal", "CTY_Main_A", Goal::Talk(SAREVOK), Done::Flag(FOUND_WORTHY)),
            Objective {
                needs: Some(&Done::Flag(FOUND_WORTHY)),
                ..plain("hear what offering the murder god is owed", "CTY_Main_A", Goal::Talk(SAREVOK), Done::Either(&Done::Flag(OFFERING_NAMED), &Done::Dead(VALERIA)))
            },
            Objective { needs: Some(&Done::Flag(FOUND_WORTHY)), focus: &[VALERIA], ..plain("slaughter the murder god's offering", "CTY_Main_A", Goal::Attack(VALERIA), Done::Dead(VALERIA)) },
            Objective {
                optional: true,
                needs: Some(&Done::Dead(VALERIA)),
                ..plain("bathe in the font of blood", "CTY_Main_A", Goal::Reach(FONT, 0.5), Done::Either(&Done::On(BATHED, HOST), &Done::Had(MURDER)))
            },
            Objective { needs: Some(&Done::On(BATHED, HOST)), ..plain("rise as an Unholy Assassin", "CTY_Main_A", Goal::Talk(SAREVOK), Done::Had(MURDER)) },
        ]),
    ],
    // (In the court's order. The victim was Dolor's, not the party's: what is said of its death is a roll of Deception. "The deed is done",
    // "In combat. Honourably." and every offer of Jaheira or Minsc end in a fight, or in theirs.)
    says: &[
        "become an unholy assassin",
        "baptised by bhaal",
        "i am ready to be judged",
        "i will make bhaal proud",
        "very well, lead on",
        "first, i ended its sorry existence",
        "with a smile on my face",
        "slowly and painfully",
        "i will sacrifice the creature to bhaal",
        "i will sacrifice this creature",
    ],
    spares: &[],
};
