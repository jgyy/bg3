//! "Reclaim the Blue Jay's Nest" (Act1b_CRE_Exterior.txt, Act1b_CRE_Monastery_Roof.txt): the great eagles of the monastery's roof have thrown a blue jay out of its nest. It tells whoever
//! speaks with animals, from its perch above the trail's ferry dock; the eagles dead, it goes back up, and tells of something buried by the dock.
//!
//! Heard out on the way up, it is on the roof of itself the moment the last eagle falls (`PROC_CRE_FlyBirdToRoof`), and gives its thanks there. Met only afterwards (as in the campaigns before
//! this was coded), it is told on its perch, on the way down to the trail.

use super::super::*;

/// The blue jay.
const JAY: &str = "S_CRE_MonasteryApproach_Bird_c85a9bab-49d6-476b-a07b-15e920c3cc24";
/// The party took on the eagles for it.
const PROMISED: Done = Done::Flag("CRE_HungryBird_State_QuestAccepted_788e3e27-ca09-4e2d-ba24-edf768905b0b");
/// The last of the eagles is dead.
const EAGLES_DEAD: Done = Done::Flag("CRE_Eagles_State_AllDefeated_7028c3aa-86be-43e6-a7ea-86c129c75188");
/// The blue jay is back on the roof.
const ON_THE_ROOF: &str = "CRE_HungryBird_State_OnRoof_6412736a-0194-4415-a624-8778583fe65c";
/// It has told where to dig: the quest's end.
const THANKED: Done = Done::Flag("CRE_HungryBird_State_RewardGiven_e155685d-9e99-4eff-874a-1f2754a29ac9");
/// It is dead, or was driven off.
const JAY_GONE: Done = Done::Either(&Done::Dead(JAY), &Done::Flag("CRE_HungryBird_Event_FlewAway_112d706e-28a1-4829-9a04-d9c3f2bc8c11"));
/// The mound by the ferry dock.
const MOUND: &str = "S_CRE_BuriedMound_06_b996fbf6-9620-4b0f-937c-460d0e9b99c4";
/// The chest under it, off the stage until it is dug up.
const CHEST: &str = "S_CRE_BuriedChest_06_3adcadb4-dab8-4d8f-9654-89bfee75c406";

/// The objective of telling the blue jay on the monastery's roof.
const TOLD_UP_THERE: &str = "hear the blue jay's thanks on the monastery's roof";
/// The objective of telling it on its perch.
const TOLD_DOWN_HERE: &str = "tell the blue jay by the trail that the eagles are dead";

/// What the blue jay is told (dialog CRE_MonasteryApproach_Bird_SWA), and what it is never told: nothing that drives it off its perch.
const JAY_TOLD: (&[&str], &[&str]) = (
    &[
        "did someone steal something from you",
        "i can't help but notice you have a nest",
        "i've already killed the eagles",
        "i finished off those eagles",
        "you're in luck, the eagles are dead",
        "i can fight the eagles",
        "i'll see what i can do",
        "is that it? no reward",
        "glad i could help",
        "do you want me to go and deal with the eagles",
    ],
    &["dinner", "stew", "perfect portion", "time to shove off", "time to die", "leave this nest now", "whiny bird", "it's mine", "petty bird squabbles", "not running your errands", "leave"],
);

/// The blue jay heard out, on the way up to the monastery.
pub(crate) const ASKED: &[Objective] = &[Objective {
    optional: true,
    prefer: JAY_TOLD.0,
    avoid: JAY_TOLD.1,
    ..plain("hear the blue jay by the monastery's trail out", "CRE_Main_A", Goal::Talk(JAY), Done::Either(&PROMISED, &Done::Either(&EAGLES_DEAD, &JAY_GONE)))
}];

/// Its thanks, on the roof, once the eagles of the nest are dead.
pub(crate) const THANKS: &[Objective] = &[Objective {
    optional: true,
    needs: Some(&Done::Both(&EAGLES_DEAD, &Done::Flag(ON_THE_ROOF))),
    prefer: JAY_TOLD.0,
    avoid: JAY_TOLD.1,
    ..plain(TOLD_UP_THERE, "CRE_Main_A", Goal::Talk(JAY), Done::Either(&THANKED, &JAY_GONE))
}];

/// On the way out of the pass: the blue jay told, where it was not heard before, and what it saw buried dug up.
pub(crate) const LATE: &[Objective] = &[
    Objective {
        optional: true,
        needs: Some(&Done::Both(&EAGLES_DEAD, &Done::Unset(ON_THE_ROOF))),
        prefer: JAY_TOLD.0,
        avoid: JAY_TOLD.1,
        ..plain(TOLD_DOWN_HERE, "CRE_Main_A", Goal::Talk(JAY), Done::Either(&THANKED, &JAY_GONE))
    },
    Objective { optional: true, needs: Some(&THANKED), ..plain("dig up what the blue jay saw buried by the ferry", "CRE_Main_A", Goal::Use(MOUND), Done::There(CHEST)) },
    // (Dug up, it was walked away from unopened, 2026-12-27: whoever stands by it empties it.)
    Objective { optional: true, once: true, needs: Some(&Done::There(CHEST)), ..plain("empty the chest by the ferry", "CRE_Main_A", Goal::Reach(CHEST, 2.5), Done::Near(CHEST, 3.5)) },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::dialog::{choose, Answer};

    /// What is picked of the answers offered.
    fn told(texts: &[&str]) -> Option<String> {
        let offered: Vec<Answer> = texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: (*t).to_string() }).collect();
        choose(&offered, JAY_TOLD.0, JAY_TOLD.1).map(|i| texts[i].to_string())
    }

    #[test]
    fn the_blue_jay_is_told_of_the_eagles_and_never_driven_off() {
        assert_eq!(told(&["Did someone steal something from you?", "That's a lot of attitude from a little bird.", "Leave."]).as_deref(), Some("Did someone steal something from you?"));
        let nest = "I can't help but notice you have a nest right there.";
        assert_eq!(told(&[nest, "That's exactly how it works, and it's my turn. Get out, or I'll turn you into stew.", "That doesn't sound very fair."]).as_deref(), Some(nest));
        let dead = "I've already killed the eagles, luckily for you.";
        assert_eq!(told(&[dead, "Why the roof?", "Wait, so if that's not your nest, whose is it?", "Leave."]).as_deref(), Some(dead));
        let paid = "Is that it? No reward for my heroic deed?";
        assert_eq!(told(&[paid, "What will you do if more eagles return to the roof?", "Leave."]).as_deref(), Some(paid));
        assert_eq!(told(&["Glad I could help.", "Who said it's your nest? I killed the eagles. It's mine."]).as_deref(), Some("Glad I could help."));
    }
}
