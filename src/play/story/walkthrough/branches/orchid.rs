//! "To Bloom in Darkest Night" (GLO_Achievements_Gustav.txt, `ShadowHeart_InParty2`): Shadowheart is given a night orchid, her favourite
//! flower. She must have told of it first, and tells only while she still serves Shar: the run never asked her and she has turned from Shar
//! since. This is played on a branch, from before the pool to the Shadowfell, where three orchids grow in the cursed lands.

use super::super::{plain, Done, Goal, Objective, SHADOWHEART};
use super::{Branch, Leg, BEFORE_THE_POOL, THE_POOL};

/// Steam's own name of the achievement.
const TO_BLOOM: &str = "BG3_Quest48";
/// She told what she likes besides Shar.
const TOLD: Done = Done::Flag("ORI_Shadowheart_Knows_PersonalInfo_abbc836e-07f0-4951-bb7b-beac52d91b2a");
/// The waypoint by Oliver's house, 20 m from the first of the orchids.
const BY_THE_HOUSE: &str = "Shadowed Battlefield";
/// The orchids that grow within a walk of it: by the chasm behind the house, and by the three dead Harpers.
const ORCHIDS: [&str; 2] = ["S_SCL_ShadowheartOrchid_001_00ac5dfa-3f87-4e1b-b5a8-7adf32633461", "S_SCL_ShadowheartOrchid_000_2328fb34-5597-4ca2-a1a8-58cc494b751d"];

/// What is said to her for it: the gift before the question that leads to it, that one before what has her tell of the flower.
pub(crate) const SAID: &[&str] =
    &["i have one right here", "a night orchid - here, take it", "night orchids were your favourite flowers", "yourself besides shar, besides tadpoles", "get to know you more, shadowheart"];
/// The flower is given her (`GLO_Achievements_Gustav.txt`), or can be no more: she serves Shar no longer, nor tells of it.
const GIVEN: Done = Done::Either(&Done::Flag("ORI_Shadowheart_State_NightsongPoint_GaveNightOrchid_cd01256d-93df-4d80-8d94-1233fe16ddf6"), &Done::Flag(super::super::act2::IN_THE_SHADOWFELL));

/// The gift made on the way of a campaign that has it before it: on the second act's line, before the pool to the Shadowfell, with no save gone back to.
pub(crate) const ON_THE_LINE: &[Objective] = &[
    Objective { optional: true, prefer: SAID, with: &[SHADOWHEART], ..plain("ask Shadowheart about herself on the way", "SCL_Main_A", Goal::Talk(SHADOWHEART), Done::Either(&TOLD, &GIVEN)) },
    Objective { optional: true, needs: Some(&TOLD), ..plain("pick a night orchid behind Oliver's house for Shadowheart", "SCL_Main_A", Goal::Take(ORCHIDS[0]), Done::Either(&ORCHID, &GIVEN)) },
    Objective { optional: true, needs: Some(&TOLD), ..plain("pick a night orchid by the dead Harpers for Shadowheart", "SCL_Main_A", Goal::Take(ORCHIDS[1]), Done::Either(&ORCHID, &GIVEN)) },
    Objective { optional: true, prefer: SAID, needs: Some(&ORCHID), with: &[SHADOWHEART], ..plain("give Shadowheart a night orchid on the way", "SCL_Main_A", Goal::Talk(SHADOWHEART), GIVEN) },
];

/// One of them in the party's packs. (By name: what the party carries of a kind is looked at every so often only, and with the first in the
/// pack it set out for the second, 2026-12-22.)
const ORCHID: Done = Done::Either(&Done::Held(ORCHIDS[0]), &Done::Held(ORCHIDS[1]));

/// The branch.
pub(super) const ORCHIDS_GIFT: Branch = Branch {
    name: "orchid",
    achievement: TO_BLOOM,
    from: BEFORE_THE_POOL,
    begins: THE_POOL,
    legs: &[Leg::Own(&[
        Objective { optional: true, with: &[SHADOWHEART], ..plain("ask Shadowheart about herself", "SCL_Main_A", Goal::Talk(SHADOWHEART), TOLD) },
        Objective {
            optional: true,
            once: true,
            needs: Some(&TOLD),
            ..plain("go to the Shadowed Battlefield for an orchid", "SCL_Main_A", Goal::Travel(BY_THE_HOUSE), Done::Either(&Done::Near(ORCHIDS[0], 60.0), &ORCHID))
        },
        // (The host picks it: picked by Shadowheart herself it is hers already, and no gift.)
        Objective { optional: true, needs: Some(&TOLD), ..plain("pick the night orchid behind Oliver's house", "SCL_Main_A", Goal::Take(ORCHIDS[0]), ORCHID) },
        Objective { optional: true, needs: Some(&TOLD), ..plain("pick the night orchid by the dead Harpers", "SCL_Main_A", Goal::Take(ORCHIDS[1]), ORCHID) },
        Objective { optional: true, needs: Some(&ORCHID), with: &[SHADOWHEART], ..plain("give Shadowheart the night orchid", "SCL_Main_A", Goal::Talk(SHADOWHEART), Done::Had(TO_BLOOM)) },
    ])],
    says: SAID,
    spares: &[],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::dialog::{choose, Answer};

    /// What is said of `texts` on the branch.
    fn said<'a>(texts: &[&'a str]) -> Option<&'a str> {
        let offered: Vec<Answer> = texts.iter().zip(0..).map(|(t, id)| Answer { id, text: t.to_string() }).collect();
        choose(&offered, ORCHIDS_GIFT.says, &[]).map(|i| texts[i])
    }

    #[test]
    fn shadowheart_is_asked_about_herself_and_given_the_flower() {
        let hub = ["1. Ketheric Thorm - what do you think of him?", "2. I want to talk about your Shar worship.", "3. I want to get to know you more, Shadowheart.", "4. Leave."];
        assert_eq!(said(&hub), Some(hub[2]));
        let about = ["1. What drew you to Shar worship?", "2. Tell me something about yourself besides Shar, besides tadpoles.", "3. Never mind."];
        assert_eq!(said(&about), Some(about[1]));
        let gift = "2. Remember when you told me Night Orchids were your favourite flowers?";
        assert_eq!(said(&[hub[1], gift, hub[2]]), Some(gift), "the gift comes before what was asked already");
        assert_eq!(said(&["1. No reason.", "2. It just so happens I have one right here."]), Some("2. It just so happens I have one right here."));
        assert_eq!(said(&["1. Nothing, I swear.", "2. A night orchid - here, take it."]), Some("2. A night orchid - here, take it."));
    }
}
