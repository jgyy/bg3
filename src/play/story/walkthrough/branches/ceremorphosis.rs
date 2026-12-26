//! "Ceremorphosis": the host turns mind flayer to wield the stones, the brain is ended all the same, and the credits roll
//! (GLO_Achievements_Gustav.txt: `BG3_Quest08`, given with the credits where the host is one and nobody took the brain for their own).
//! Nobody of the run turns, so it is had from the campaign played before it: its party of level 12 stands in the astral prism, the stones
//! not given away yet. What is said there is in END_IllithidOptions_Assimilation.

use super::super::ending::party::EPILOGUE;
use super::super::ending::{DESTROYED, EMPEROR, LEFT_PRISM, PRISM_EXIT};
use super::super::{plain, Done, Goal, Objective, WITHERS};
use super::{Branch, Leg};

/// The achievement's name with Steam.
const CEREMORPHOSIS: &str = "BG3_Quest08";
/// The autosave made as the party came into the prism (2026-12-17, `saves-aside/kept`): the first campaign's, not the run's.
const IN_THE_PRISM: (bool, u64) = (false, 345);
/// Set while the party is in the astral prism.
const IN_PRISM: Done = Done::Flag("END_General_State_CurrentlyInAstralPlane_b3cf6c91-4d1c-4dcf-bc57-262f7d0f02b9");
/// Set once the host is a mind flayer.
const TURNED: Done = Done::Flag("END_General_State_PlayerIsMindFlayer_d138f537-2268-49a6-8dc4-256bd9cf5633");
/// Set once the way out of the prism is open.
const WAY_OUT: Done = Done::Flag("END_IllithidOptions_State_ExitPortalAvailable_b97872a1-59cc-40cd-8963-e06be614adc0");
/// What spoils it: the Emperor crossed, or the party the brain's.
const SPOILT: &[&str] = &["END_IllithidOptions_Event_EmperorBetrayal_411c2575-bfbc-449c-9762-edad4285aafd", "GLO_ThrallOfTheAbsolute_Event_AstralPrism_4d658c40-92a9-4c2b-9828-acc604789025"];

/// The branch.
pub(super) const CEREMORPH: Branch = Branch {
    name: "ceremorphosis",
    achievement: CEREMORPHOSIS,
    from: IN_THE_PRISM,
    begins: "refuse the Emperor the stones",
    legs: &[
        Leg::Own(&[
            Objective {
                needs: Some(&IN_PRISM),
                avoid: &["free orpheus", "attack", "kill you", "never trust you", "put the tadpole away", "do it later"],
                undo: SPOILT,
                ..plain("become a mind flayer in the astral prism", "END_Main", Goal::Talk(EMPEROR), TURNED)
            },
            Objective { needs: Some(&WAY_OUT), ..plain("leave the astral prism as a mind flayer", "END_Main", Goal::Use(PRISM_EXIT), Done::Flag(LEFT_PRISM)) },
        ]),
        Leg::Main(&[
            "confront the Netherbrain",
            "sell and buy all there is at the last trader among the allies",
            "walk out past the gathered allies",
            "topple the crumbling statue on the High Hall's stair",
            "break the High Hall's blocking door",
            "fight through to the High Hall",
            "climb the brain stem",
            "dominate the crown atop the brain",
            "go into the brain's mind",
            "destroy the brain",
            "look in on the party",
        ]),
        Leg::Own(&[
            // (Whoever leaves on the docks leaves this campaign only: nothing there is taken back.)
            Objective {
                needs: Some(&DESTROYED),
                held: true,
                sleepless: true,
                prefer: &["thank you", "celebration"],
                avoid: &["part ways", "goodbye", "kill yourself", "take your own life"],
                ..plain("see the docks through as a mind flayer", "END_Main", Goal::Talk(EMPEROR), Done::LeftLevel("END_Main"))
            },
            Objective {
                prefer: &["caught up with everyone", "what comes next"],
                avoid: &["leave.", "return to the party", "come with you", "kill", "end my life"],
                ..plain("end the party with Withers as a mind flayer", EPILOGUE, Goal::Talk(WITHERS), Done::Had(CEREMORPHOSIS))
            },
        ]),
    ],
    says: &[
        "make me a mind flayer",
        "open your mind to the parasite",
        "embrace the parasite",
        "i want to be a mind flayer",
        "i want to wield the stones myself",
        "becoming an illithid is what it will take",
        "let me wield the stones. i accept",
        "wield the stones myself if i become illithid",
        "this is the only way, lae'zel",
        "assimilation is our only option",
        "i want it to be me, not you",
        "live on, soldier",
    ],
    spares: &[],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::dialog::{choose, Answer};

    /// What is said of `texts` on the branch, in the talk of its first step.
    fn said<'a>(texts: &[&'a str]) -> Option<&'a str> {
        let offered: Vec<Answer> = texts.iter().zip(0..).map(|(t, id)| Answer { id, text: t.to_string() }).collect();
        choose(&offered, CEREMORPH.says, CEREMORPH.legs[0].own()[0].avoid).map(|i| texts[i])
    }

    #[test]
    fn the_host_asks_to_be_turned_and_opens_its_mind_to_it() {
        assert_eq!(
            said(&["1. When you say 'assimilate' Orpheus - what do you mean by that?", "2. I trust you. But I want to wield the stones - I want to be a mind flayer.", "3. Do as the Emperor says."]),
            Some("2. I trust you. But I want to wield the stones - I want to be a mind flayer.")
        );
        assert_eq!(said(&["1. Let's take a moment, think about this.", "2. Make me a mind flayer."]), Some("2. Make me a mind flayer."));
        assert_eq!(said(&["1. What will it do to me exactly?", "2. Open your mind to the parasite.", "3. I'll do it later."]), Some("2. Open your mind to the parasite."));
        assert_eq!(said(&["1. Give the stones to the Emperor.", "2. It will let me wield the stones. I accept."]), Some("2. It will let me wield the stones. I accept."));
        assert_eq!(said(&["1. Put the tadpole away.", "2. Embrace the parasite - evolve."]), Some("2. Embrace the parasite - evolve."));
    }
}
