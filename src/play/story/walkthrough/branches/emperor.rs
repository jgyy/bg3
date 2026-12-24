//! "Mind Blown" (GLO_DaisyDreams_PostEA.txt, `CAMP_DaisyAcknowledgement_AvD_ROM`): the night the Emperor comes to whoever has set foot in his old
//! lair under the Elfsong and trusted him along the way. The run turned him down on that night (2026-12-22 12:07, "Pull away."), as it is meant
//! to: he is let come closer on a branch, from the morning before it, and the run is loaded again after it.

use super::super::{plain, Done, Goal, Objective};
use super::{Branch, Leg};

/// Steam's own name of the achievement.
const MIND_BLOWN: &str = "BG3_Quest26";
/// The last quicksave kept from before that night (2026-12-22 12:02, `saves-aside/kept`): his lair was entered at 11:45, and no night slept since. (From
/// the morning's autosave, made a minute and a half before the lair was, six nights were slept and he never came.)
const BEFORE_HIS_NIGHT: (bool, u64) = (true, 1219);
/// The ground of his lair, behind the Knights of the Shield's hideout.
const LAIR: &str = "S_LOW_Elfsong_Basement_EmperorLair_ab5deea7-35fc-46dd-a908-745f94f6c07c";
/// Set by the first foot in it: his night asks for nothing else.
const LAIR_ENTERED: Done = Done::Flag("GLO_Daisy_State_TriggerDaisyAcknowledgement_502407ba-c92f-47fa-b3fc-c00d1fecbf9d");

/// The branch.
pub(super) const EMPEROR: Branch = Branch {
    name: "emperor",
    achievement: MIND_BLOWN,
    from: BEFORE_HIS_NIGHT,
    begins: "open the Elfsong's wine cask",
    // (The way into his lair first, where the save is from before it.)
    legs: &[
        Leg::Main(&["open the Elfsong's wine cask", "fight the githyanki behind the Elfsong's wine cask"]),
        Leg::Own(&[
            Objective { optional: true, ..plain("set foot in the Emperor's old lair", "CTY_Main_A", Goal::Reach(LAIR, 1.5), LAIR_ENTERED) },
            Objective {
                needs: Some(&LAIR_ENTERED),
                avoid: &["pull away", "second thoughts", "just isn't the time", "misread the signs", "you freak", "stick to business", "have to be allies", "rip your head off"],
                ..plain("sleep until the Emperor comes in a dream", "CTY_Main_A", Goal::Nights, Done::Had(MIND_BLOWN))
            },
        ]),
    ],
    // (The tentacle taken tells where to go on from there; leaning in asks for a roll of History first.)
    says: &[
        "true.",
        "very much.",
        "take its tentacle",
        "lean in towards it",
        "kiss the tentacle and hope",
        "do it again",
        "please do.",
        "i just don't know what i'm doing",
        "i want to kiss you but i have no idea where",
        "to business, then",
    ],
    spares: &[],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::dialog::{choose, Answer};

    /// What is said of `texts` on the branch.
    fn said<'a>(texts: &[&'a str]) -> Option<&'a str> {
        let offered: Vec<Answer> = texts.iter().zip(0..).map(|(t, id)| Answer { id, text: t.to_string() }).collect();
        choose(&offered, EMPEROR.says, EMPEROR.legs[1].own()[1].avoid).map(|i| texts[i])
    }

    #[test]
    fn the_emperor_is_not_turned_down_on_the_branch() {
        let night = ["1. Lean in towards it.", "2. Take its tentacle in your hand, invite it in.", "3. Pull away."];
        assert_eq!(
            said(&["1. True.", "2. You're trying to flirt with me now?", "3. I think you misread the signs - I'm fine with what we have now.", "4. Absolutely not, you freak!"]),
            Some("1. True.")
        );
        assert_eq!(said(&night), Some(night[1]));
        let kiss = "1. Kiss the tentacle and hope that it's an erogenous appendage.";
        assert_eq!(said(&[kiss, "2. Would you mind parting those tentacles?", "3. Actually, I'm having second thoughts."]), Some(kiss));
        assert_eq!(said(&["1. Was that... a good sound?", "2. Do it again.", "3. Pull away."]), Some("2. Do it again."));
        // (Off the branch he is.)
        let offered: Vec<Answer> = night.iter().zip(0..).map(|(t, id)| Answer { id, text: t.to_string() }).collect();
        assert_eq!(choose(&offered, &[], &[]), Some(2));
    }
}
