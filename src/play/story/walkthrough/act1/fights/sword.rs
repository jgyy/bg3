//! The Underdark's two hidden experience boosters that nothing else of the line reaches (`Act1_UND_General.txt`, the "HIDDEN_WLD_Boosters" quest
//! steps `UND_SwordInStone_SucceededCheck` and `UND_WormWall_SucceededCheck`; bg3.wiki, "Underdark", "Selûnite Outpost", "Carrion crawler nest").
//!
//! The sword in the stone, Phalar Aluve (about (116, -192), the high cliff by the Selûnite outpost): the remains of a rite of Eilistraee, a blade in its
//! stone cradle. Using it starts the dialog `UND_SwordInStone`; the wiki's three ways to free it are a Religion check (DC 15) to know the rite and then
//! blood on the stone, a Strength check, or a paladin's own options; blood on the stone alone frees it too ("hitting one another"). The booster step is
//! given when the blade is freed (`UND_SwordInStone_State_RewardGiven`, for the Strength answers; `SwordUnlocked` for the blood ones), and the blade is
//! then in the party's pack (Phalar Aluve). The Strength answer is the one wished for: no blood to shed and a fighter's roll.
//! While the Sussur tree's anti-magic is on the blade (`UND_SUSSURTREEANTIMAGIC`) the use only says that it is blocked: the objective is a side matter
//! given up when nothing comes of it.
//!
//! The carrion crawlers' wall (the holes at about (30, -238), the Decrepit Village's south-eastern slope) is left alone: reaching into the hole that
//! holds the gem asks a *short* party member (the wiki: "if the party member is a short-height character (or disguised as one via Disguise Self)"), and the
//! company has none (Wyll, Gale, Astarion, Shadowheart, Lae'zel, Karlach, Halsin, Jaheira, Minsc and Minthara: none is a halfling, a gnome or a dwarf); Disguise Self is
//! not one of the spells the party holds. Its hidden step is not reachable by any other answer.

use super::super::*;

/// The sword in its stone: the item the party uses to begin the talk (it goes off stage when the blade is freed and a reward item takes its place).
const SWORD: &str = "S_UND_SwordInStone_SwordTalkable_6941c335-1b36-4edb-8ba1-94dbc7302850";
/// Set once the blade is freed by one of the answers that earn the booster (Act1_UND_General.txt:96, 750-761).
const FREED: &str = "UND_SwordInStone_State_RewardGiven_81840ad9-58d0-1714-167a-20493daed3c9";
/// Set once blood has been shed on the stone (the bleeding answers; `StatusApplied(sword, "INSURFACE")` of blood does it too).
const UNLOCKED: &str = "UND_SwordInStone_SwordUnlocked_6698f98a-cde7-d515-47ff-68d269d54eba";

/// The answers wished for, the best first: a Strength check, then the rite's Religion check and the blood it asks.
const ANSWERS: &[&str] = &["[strength]", "strength", "[religion]", "blood", "free the", "pull"];

/// The blade in the stone: freed by whoever of the party is nearest to it.
pub(crate) const LINE: &[Objective] = &[Objective {
    optional: true,
    prefer: ANSWERS,
    // (Both rolls are lost for good to whoever lost them, and to nobody else: Lae'zel lost both, and the sword stayed where it was, 2026-12-27.)
    each: Some(Ability::Strength),
    ..plain("free the sword of the dark dancer from its stone", "WLD_Main_A", Goal::Use(SWORD), Done::Either(&Done::Flag(FREED), &Done::Either(&Done::Flag(UNLOCKED), &Done::Gone(SWORD))))
}];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::dialog::{choose, Answer};

    #[test]
    fn the_strength_answer_is_taken_before_the_blood_is_shed() {
        let asked: Vec<Answer> = ["1. [Religion] Recognise the rite.", "2. [Strength] Pull the sword from the stone.", "3. Leave it be."]
            .iter()
            .enumerate()
            .map(|(i, t)| Answer { id: i as i64, text: t.to_string() })
            .collect();
        assert_eq!(choose(&asked, LINE[0].prefer, LINE[0].avoid), Some(1));
    }

    #[test]
    fn it_is_a_side_matter_done_by_the_flag_or_the_blade_gone() {
        assert!(LINE[0].optional);
        assert!(matches!(LINE[0].done, Done::Either(Done::Flag(FREED), Done::Either(Done::Flag(UNLOCKED), Done::Gone(SWORD)))));
    }
}
