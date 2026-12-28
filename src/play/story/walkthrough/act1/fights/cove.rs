//! The Festering Cove's fight: BOOOAL, the redcap the kuo-toa worship as their god of murder, and the dozen zealots about him (Act1_UND_KuoToaGod.txt,
//! Act1_UND_KuoToaGod_Combat.txt; bg3.wiki, "BOOOAL", "Pooldripp the Zealous", "The Festering Cove", "Kuo-Toa").
//!
//! What the scripts and the wiki say of it:
//!
//! - Past the cragged rock's climb the party stands in the cove far from the altar; at the altar (about (-421, 284)) Pooldripp's talk starts of itself
//!   when a party member enters the trigger `SpeakWithBOOOALTrigger` (once only: `QRY_OnlyOnce("UND_KuoToaGod_SpokeWithBOOOAL")`), the speaker rolling a
//!   passive Nature DC 10 that tells a fake god.
//! - Three ways out of the talk: the speaker becomes BOOOAL's Chosen (a Sickle of BOOOAL, nobody fights); a Bard's Performance challenge (a duel with
//!   BOOOAL alone, after which Pooldripp makes the speaker his new god and may be asked for an army); or a fight with BOOOAL "and all his zealots".
//!   The dialog's own files show the duel to be anybody's: "I'll just kill you and claim it for myself." sets `UND_KuoToaGod_Event_ChallengedBOOOAL`, BOOOAL
//!   fights the party alone, and his priest, alive and never hostile, speaks to the winner as the fight ends: the kuo-toa are allies of the last battle
//!   ("try to get as much allies as possible for final battle", the user, 2026-12-28). Up to then "I won't let you enslave them any longer" was said, the
//!   zealots fought with their god, and no priest was left to ask: that answer stays as the one after it.
//! - A companion offered to BOOOAL is gone for good ("A party member sacrificed in this manner is permanently removed from the game", the wiki, and
//!   `UND_KuoToaGod_State_SacrificedCompanion`): the answers that offer one ("Take Astarion." and the rest) are refused and the flags are `undo`ne
//!   by the last save as a guard.
//!
//! The fight (researched for the lost-fights rule, so that the code uses what the wiki advises):
//!
//! - BOOOAL: a level-5 redcap, 65 hit points (45 on Explorer, 97 on Tactician), armour class 14, empowered by the kuo-toa's worship: `Avatar of BOOOAL`
//!   gives him three attacks a turn ("devastating damage in one turn", the wiki), `Ironbound Pursuit` and `Open Wounds` are his. He cannot be knocked
//!   out: a melee blow that brings him to nought kills him at once, non-lethal or not. He is the fight's `focus`: while he stands the zealots are
//!   a nuisance (level 2, 12-23 hit points each: "Kuo-Toa" and "Kuo-Toa Hunter"), once he falls they are frightened (`UND_BOOOALSERVANT` is removed
//!   and `FRIGHTENED` applied for twelve seconds when he is killed by the party, Act1_UND_KuoToaGod_Combat.txt:6-18) and fall to the party's blows.
//! - The party rests first (`rested`) so that every spell slot is there, and the combat module's own spare actions (grenades, ward scrolls) are spent on
//!   the fight as in any other; nothing in the wiki gives BOOOAL a weakness to play on, so no spell is singled out.
//! - The reward: the zealots (level 2) and BOOOAL (level 5) are counted at the cove's level, 5, when they are "combatants" (the bg3.wiki Experience
//!   table: 75 each; a creature below its area's level is counted at the area's), and the cove's loot (the Slippery Chain Shirt and the offerings at the
//!   rock by the beach, bg3.wiki, "The Festering Cove") is left for the explorer's looting. The Chosen path's hidden step (`UND_KuoToaGod_Blessed`,
//!   a "HIDDEN_WLD_Boosters" step) is not had: it asks that nobody be fought.
//!
//! Where a check fails the answers lead on the same way (his demand for blood, then a second chance at the checks), and the last of them ("I won't do
//! that.") is the same fight again, so that no answer here is a dead end.

use super::super::*;

/// The trigger at the altar that starts Pooldripp's talk with the party (the talk is begun by the script, not by a click).
const ALTAR_TALK: &str = "S_UND_KuoToaGod_SpeakWithBOOOALTrigger_52658a25-6c89-45a2-ad12-f713b41cadf6";
/// Set when BOOOAL is perma-defeated (Act1_UND_KuoToaGod.txt:297-300): he is dead, by whichever way the fight went.
const USURPED: &str = "UND_KuoToaGod_State_UsurpedBOOOAL_215b8fc4-936f-4de1-a186-dfe5b88fec0a";
/// Set when the party's speaker was made BOOOAL's Chosen: nobody fights, and BOOOAL leaves.
const CHOSEN: &str = "UND_KuoToaGod_State_PlayerIsChosen_fffbe2b1-beee-a2cb-5e91-78e17bc71c05";
/// Set when a companion has been offered to BOOOAL (the companion is gone for good): a save from before is loaded.
const SACRIFICED: &str = "UND_KuoToaGod_State_SacrificedCompanion_1c40155d-1859-313e-cd78-c80a238d3dd5";
/// Set when the sacrifice has been made (the kuo-toa's blood ritual on the party's own).
const SACRIFICE_DONE: &str = "UND_KuoToaGod_State_SacrificeComplete_8716b20b-607b-494c-be58-ebd167512b9d";

/// The talk's answers wished for, the best first (words of the game's own lines, the apostrophes left out where the game may set a curled one):
/// that the god is no god (the passive check's free answer), the three checks that unmask him (Persuasion, Intelligence and Strength, each 15, so
/// the host's charm counts first), the answers that begin the fight (the duel's first), then the checks of his demand for blood, and last his sacrifice menu's way out.
const TALK: &[&str] = &[
    "give it a rest",
    "fabrication",
    "feed you a good lie",
    "god of death here",
    "kill you and claim it",
    "enslave them any longer",
    "get your bearings",
    "to determine who",
    "redcaps love violence",
    "rabid little fey",
    "do that",
];

/// The answers never to give: a companion offered up, the Chosen's bow, and the surrender of one's own blood.
const NEVER_SAID: &[&str] = &["take astarion", "take shadowheart", "take lae", "take karlach", "take wyll", "take gale", "sacrifice one of my friends", "bow before", "offering"];

/// BOOOAL's fight, a side matter of the Underdark's cove: the party stands at its landing from the climb before it, and the objective after climbs
/// back up whatever came of this one.
pub(crate) const DUEL: &[Objective] = &[Objective {
    optional: true,
    guided: true,
    rested: true,
    prefer: TALK,
    avoid: NEVER_SAID,
    focus: &["S_UND_KuoToaGod_BOOOAL"],
    undo: &[SACRIFICED, SACRIFICE_DONE],
    ..plain(
        "unmask BOOOAL at the kuo-toa's altar and put the false god down",
        "WLD_Main_A",
        Goal::Reach(ALTAR_TALK, 3.0),
        Done::Either(&Done::Either(&Done::Flag(USURPED), &Done::Flag(CHOSEN)), &super::super::after::OUT_OF_COVE),
    )
}];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::dialog::{choose, Answer};

    /// Answers with these texts, numbered as the game numbers them.
    fn offered(texts: &[&str]) -> Vec<Answer> {
        texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: format!("{}. {t}", i + 1) }).collect()
    }

    #[test]
    fn the_priests_first_menu_goes_for_the_check_that_tells_the_truth() {
        let asked = offered(&[
            "'BOOOAL'? Bhaal is the god of murder.",
            "I'm no one's offering.",
            "Get your bearings. What have you stumbled in on? [Investigation 15]",
            "Try to determine who - or what - they're talking to. [Arcana 20]",
        ]);
        assert_eq!(choose(&asked, DUEL[0].prefer, DUEL[0].avoid), Some(2));
    }

    #[test]
    fn the_unmasking_is_done_by_the_host_s_charm_and_the_redcap_is_then_fought_alone() {
        let truth = offered(&[
            "He's a fabrication. Whatever you created him for, you don't need him. [Persuasion 15]",
            "Look at me. If there's any god of death here, it's me. [Strength 15]",
            "Seriously - 'BOOOAL'? Whatever this thing is, he didn't even feed you a good lie. [Intelligence 15]",
        ]);
        assert_eq!(choose(&truth, DUEL[0].prefer, DUEL[0].avoid), Some(0));
        let offer = offered(&["What kind of power?", "[To priest] Well? Bow before BOOOAL's Chosen!", "I'll just kill you and claim it for myself.", "I won't let you enslave them any longer."]);
        assert_eq!(choose(&offer, DUEL[0].prefer, DUEL[0].avoid), Some(2), "the challenge leaves the kuo-toa alive and won over");
        let unchallenged = offered(&["[To priest] Well? Bow before BOOOAL's Chosen!", "I won't let you enslave them any longer."]);
        assert_eq!(choose(&unchallenged, DUEL[0].prefer, DUEL[0].avoid), Some(1));
    }

    #[test]
    fn no_companion_is_ever_offered_up() {
        let menu = offered(&["Take Astarion.", "Take Shadowheart.", "Take Lae'zel.", "Take Karlach.", "Take Wyll.", "Take Gale.", "I won't do that."]);
        assert_eq!(choose(&menu, DUEL[0].prefer, DUEL[0].avoid), Some(6));
        // (Without the wished-for answer among them, none of the six is picked either.)
        let only = offered(&["Take Astarion.", "Take Wyll.", "Never mind."]);
        assert_eq!(choose(&only, &[], DUEL[0].avoid), Some(2));
    }

    #[test]
    fn the_fight_has_a_way_out_when_nothing_comes_of_it() {
        assert!(DUEL[0].optional && DUEL[0].rested && DUEL[0].undo.len() == 2);
    }
}
