//! Valeria, the hollyphant of the Fist, hung up in the Murder Tribunal (Act3b_LOW_MurderTribunal.txt): freed, she comes to the last battle.

use super::super::act3::SAREVOK_DEAD;
use super::super::{plain, Done, Goal, Objective};

/// Valeria, the hollyphant of the Fist, hung up in the Murder Tribunal.
pub(in crate::play::story::walkthrough) const VALERIA: &str = "S_GLO_HollyphantDetective_acf70307-3bb9-4b91-b894-fa2120916f58";
/// Her chain.
const VALERIAS_CHAIN: &str = "S_LOW_MurderTribunal_Baptism_Chain01_ef46f601-3e37-442e-8ed4-b835873ac45f";
/// Set when she is out of it.
const VALERIA_FREE: &str = "LOW_MurderTribunal_State_FreedValeria_bc52002a-08fd-0b96-a273-f949e73353f9";
/// Set when she goes, and will stand by the party at the end.
const VALERIA_ALLY: &str = "LOW_MurderTribunal_Event_ValeriaLeavesTribunal_57a75bf2-2648-c9f8-e75e-8366c582225e";

/// The stretch, in order.
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    Objective {
        optional: true,
        needs: Some(&Done::Flag(SAREVOK_DEAD)),
        ..plain("break Valeria's chain", "CTY_Main_A", Goal::Attack(VALERIAS_CHAIN), Done::Either(&Done::Flag(VALERIA_FREE), &Done::Dead(VALERIA)))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(VALERIA_FREE)),
        prefer: &["best you get out of here", "if i know bhaal, this isn't over", "ritual was just the beginning", "it's about to get worse"],
        avoid: &["i didn't do it for you", "how did you end up here"],
        ..plain("send Valeria on her way", "CTY_Main_A", Goal::Talk(VALERIA), Done::Either(&Done::Flag(VALERIA_ALLY), &Done::Dead(VALERIA)))
    },
];
