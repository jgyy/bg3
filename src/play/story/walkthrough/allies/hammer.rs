//! What frees Orpheus: Raphael, on the upper floor of Sharess' Caress, tells what the Orphic Hammer is and offers it for the Crown (no deal: the
//! party takes it out of his house, see [`super::hope`]); Kith'rak Voss, who waits in the taproom below afterwards, is promised the prince's
//! freedom and goes down into the sewers of the Lower City, where he gives the silver sword of Gith for the sight of the hammer.
//! (Act3_WYR_RaphaelTango.txt, Act3b_OriginMoments_Laezel.txt, GLO_Voss.txt and the talks `WYR_RaphaelTango_...`, `LOW_VossSewers`.) Both are gone from
//! the Caress once the party has been in the House of Hope, and Helsik leads nobody there who does not know what they want of it.

use super::super::{plain, Done, Goal, Objective, LAEZEL};
use super::hope::{HAMMER, SEEN};

/// Raphael.
const RAPHAEL: &str = "S_GLO_Monitor_f65becd6-5cd7-4c88-b85e-6dd06b60f7b8";
/// Kith'rak Voss.
const VOSS: &str = "S_GLO_GithKnight_2adce2df-0799-49dc-b867-ba7ca21e9aea";
/// Set once Raphael's offer was heard to its end.
pub(super) const OFFER_HEARD: Done = Done::Flag("WYR_RaphaelTango_State_DiscussedDeal_9896c94b-431e-4b0e-90ce-80293ffb1198");
/// The step that has him tell it.
pub(super) const RAPHAEL_HEARD_OUT: &str = "hear Raphael out in Sharess' Caress";
/// Set while Voss waits in the sewers for the hammer.
const VOSS_WAITS: &str = "ORI_Laezel_State_VossWaitingForHammerInSewers_47b30289-c885-46a9-ab6e-82b5460c161d";
/// Set as he has left the Caress.
const VOSS_LEFT: Done = Done::Flag("WYR_RaphaelTango_Voss_State_Left_946e15d2-1ef0-455e-88a0-e8ca0e2653d6");
/// Set as he sees the hammer.
const HAMMER_SHOWN: Done = Done::Flag("ORI_Laezel_State_ShowedVossTheHammer_5588f6a2-bb8c-4f91-a152-168492b9c09f");

/// The two in Sharess' Caress.
pub(in crate::play::story::walkthrough) const CARESS: &[Objective] = &[
    Objective {
        optional: true,
        with: &[LAEZEL],
        prefer: &["what do you have that i could possibly want", "so what do you want", "tell me why you're so eager", "dream on, devil", "you think i'd", "no deal", "i'm leaving"],
        avoid: &["sign the contract", "where do i sign", "accept your", "agree to the deal", "attack", "fantastic archdevil"],
        ..plain(RAPHAEL_HEARD_OUT, "BGO_Main_A", Goal::Talk(RAPHAEL), Done::Either(&OFFER_HEARD, &SEEN))
    },
    // (He is told the truth: who lies that the bargain was struck has his sword at once, and his anger once he learns of it.)
    Objective {
        optional: true,
        needs: Some(&OFFER_HEARD),
        with: &[LAEZEL],
        prefer: &["i will find a way to liberate orpheus", "any idea where raphael", "wants a powerful crown"],
        avoid: &["attack", "kill you", "your head", "not my cost", "took the bargain", "did not offer"],
        ..plain("promise Voss to free Orpheus", "BGO_Main_A", Goal::Talk(VOSS), Done::Either(&Done::Flag(VOSS_WAITS), &Done::Either(&VOSS_LEFT, &SEEN)))
    },
];

/// Voss in the sewers, once the hammer is the party's.
pub(in crate::play::story::walkthrough) const SEWERS: &[Objective] = &[Objective {
    optional: true,
    needs: Some(&Done::Both(&Done::Held(HAMMER), &Done::Flag(VOSS_WAITS))),
    with: &[LAEZEL],
    prefer: &["i've retrieved the hammer"],
    avoid: &["attack", "your head", "haven't recovered"],
    ..plain("show Voss the Orphic Hammer", "CTY_Main_A", Goal::Talk(VOSS), HAMMER_SHOWN)
}];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_bargain_is_struck_and_nobody_is_lied_to() {
        for o in CARESS.iter().chain(SEWERS) {
            assert!(o.optional && o.prefer.iter().all(|p| !o.avoid.iter().any(|a| p.contains(a))), "{}", o.name);
        }
        assert!(["sign the contract", "agree to the deal"].iter().all(|a| CARESS[0].avoid.contains(a)));
        assert!(CARESS[1].avoid.contains(&"took the bargain"));
    }
}
