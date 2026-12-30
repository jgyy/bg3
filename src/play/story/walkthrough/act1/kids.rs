//! The tieflings' children in the Hollow (Act1_DEN_Thieflings_*.txt): Mattis's ring trick seen through, and the locket the kid Meli lifts off the adventurer Barth.
//!
//! The locket's way (quest DEN_RobbedAdventurer, none of the five runs closed it): the quarrel at the grove's gate ends in peace, one of the party comes near Barth by the Hollow's bridge, and
//! Meli robs him; she gets away with it by the party's word, hides it in her stash in the children's hideout, and Barth is given it back for nothing ("ReturnedLocketFree"). All of it before
//! the tieflings leave the grove.

use super::super::*;

/// The kid Meli, who robs the adventurer Barth.
const MELI: &str = "S_DEN_RobberKid_94e865e9-790d-4633-a378-8fb50832b5e9";
/// Barth, the robbed adventurer.
const BARTH: &str = "S_DEN_RobbedAdventurer_534bceaf-678c-40a0-8ca9-e1134f95ba0d";
/// His locket.
const LOCKET: &str = "S_DEN_AdventurerLocket_dbfd4598-a941-4169-927c-9e823aad81c5";
/// Set where the quarrel of Aradin and Zevlor was stilled by a word: only then does Barth walk about in the Hollow.
const PEACEFUL: Done = Done::Flag("DEN_RaidingParty_State_PeacefulResolution_f4529d52-b459-6545-b4bf-8b2fb2cd6f2f");
/// Set while the two quarrel over it.
const QUARRELLING: Done = Done::Flag("DEN_Thieflings_State_InKidConfrontation_1b4d990d-fa82-4bb5-b2ae-b910aeccbdf7");
/// Set once their quarrel is over, however it ended; and set then if she got away with the locket.
const LOCKET_QUARREL: (&str, &str) =
    ("DEN_Thieflings_State_AfterRobberKidConfront_081b5119-aa6c-8b1e-b321-d622cbe162d7", "DEN_Thieflings_Event_RobberKidSucceeded_32a8833a-dc7b-4a32-b4f5-5cefea340b5f");
/// Set once Barth has his locket back from the party.
const LOCKET_RETURNED: &str = "DEN_Thieflings_Event_ItemReturned_6c915bf1-176e-8c98-4804-b1b841bfe6ae";
/// The quarrel is over, or nobody is left to have it.
const QUARREL_OVER: Done = Done::Either(&Done::Flag(LOCKET_QUARREL.0), &Done::Dead(BARTH));
/// The locket is his again, or he needs it no more.
const LOCKET_SETTLED: Done = Done::Either(&Done::Flag(LOCKET_RETURNED), &Done::Dead(BARTH));

/// Mattis, who sells a "magic" ring by a coin that always falls the same way.
const MATTIS: &str = "S_DEN_PickpocketTrader_e1fda08b-45d4-41db-84b5-20e9931ba5af";
/// The children are the party's friends or its foes already: he has no trick to play any more.
const CHILDREN_SETTLED: &str = "DEN_Hideout_State_ResolvedThieflings_97712596-cf53-341f-160e-d2a83dbf98ff";

/// The step that sees through Mattis's trick.
pub(crate) const TRICK_SEEN: &str = "see through Mattis's ring trick";
/// The step in which Meli is helped to get away.
pub(crate) const MELI_HELPED: &str = "stand between Barth and the kid Meli";
/// The step that takes the locket out of her stash.
pub(crate) const STASH_EMPTIED: &str = "take Barth's locket from Meli's stash";
/// The step in which Barth begins his quarrel.
pub(crate) const BARTH_JOINED: &str = "stand by Barth till the kid Meli robs him";

/// Mattis's trick, and the quarrel over the locket: all before the children's hideout is gone down into.
pub(crate) const TRICK: Objective = Objective {
    optional: true,
    needs: Some(&Done::Unset(CHILDREN_SETTLED)),
    // (The con is named before the ring: "take the ring" is in "Fine. Take the ring. I just want to trade." too, and he was never seen through, 2026-12-30.)
    prefer: &[
        "then what kind of con",
        "take the ring",
        "heads",
        "this is no magic ring",
        "this sounds like a scam",
        "tinker's trash",
        "it's when a scammer",
        "then rigs a game",
        "count yourself lucky",
    ],
    avoid: &["trade", "never mind", "don't have time", "keeping the ring", "one coin toss", "leave"],
    ..plain(TRICK_SEEN, "WLD_Main_A", Goal::Talk(MATTIS), Done::Step("DEN_Thieflings", "DoneOutsmartedKids"))
};

/// Barth is come up to, whom Meli robs as one of the party stands within seven metres of him.
pub(crate) const BY_BARTH: Objective = Objective { optional: true, needs: Some(&PEACEFUL), ..plain(BARTH_JOINED, "WLD_Main_A", Goal::Reach(BARTH, 4.0), Done::Either(&QUARRELLING, &QUARREL_OVER)) };

/// The quarrel: he lets go of her, and she keeps what she has, for the party to give back to him. (Told to give it back she does, and the quest ends with nothing done for either; told on, she
/// is struck. Outside of it she has no word of the locket: talked to twice for nothing, three times on 2026-12-18.)
pub(crate) const BY_MELI: Objective = Objective {
    optional: true,
    needs: Some(&QUARRELLING),
    prefer: &[
        "don't you dare lay a finger",
        "raise a hand to that child",
        "you're the one making threats",
        "just warning",
        "strike the child, go on",
        "whatever you do to the child",
        "there's no locket",
    ],
    avoid: &["better do what he says", "keep quiet and watch", "give it back", "not fooling anyone", "take a beating", "don't want any trouble", "kill", "attack"],
    ..plain(MELI_HELPED, "WLD_Main_A", Goal::Talk(MELI), QUARREL_OVER)
};

/// Got away with it, she lays it in her stash in the hideout: taken from there while the party is down there.
pub(crate) const STASH: Objective = Objective {
    optional: true,
    needs: Some(&Done::Both(&Done::Flag(LOCKET_QUARREL.1), &Done::Near(super::grove::HIDEOUT_WAYS.1, super::grove::HIDEOUT_WIDE))),
    ..plain(STASH_EMPTIED, "WLD_Main_A", Goal::Take(LOCKET), Done::Either(&Done::Held(LOCKET), &LOCKET_SETTLED))
};

/// And given back to Barth, who offers coin for it: told to forget that.
pub(crate) const TO_BARTH: Objective = Objective {
    optional: true,
    needs: Some(&Done::Held(LOCKET)),
    prefer: &["here's the locket", "forget the coin", "locket's yours", "this</i> locket", "hand it over to him"],
    avoid: &["keep", "on second thought", "lots of coin", "thank you kindly", "kill", "attack", "if you don't want another beating", "quit whining"],
    ..plain("give the locket back to Barth", "WLD_Main_A", Goal::Talk(BARTH), LOCKET_SETTLED)
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::dialog::{choose, Answer};

    /// The answer picked of `texts` in the step `o`.
    fn picked(o: &Objective, texts: &[&str]) -> Option<usize> {
        let offered: Vec<Answer> = texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: (*t).to_string() }).collect();
        choose(&offered, o.prefer, o.avoid)
    }

    #[test]
    fn the_locket_goes_back_to_barth_for_nothing() {
        let offers = ["Thank you kindly.", "Forget the coin. The locket's yours. Take it.", "On second thought, I quite like this bauble. Think I'll keep it for myself."];
        assert_eq!(picked(&TO_BARTH, &offers), Some(1));
        let asked = ["You mean <i>this</i> locket? How much is it worth to you?", "Quit whining, and give me the locket. It'll save me the effort of picking your pocket later.", "<i>Leave.</i>"];
        assert_eq!(picked(&TO_BARTH, &asked), Some(0));
    }

    #[test]
    fn the_children_are_seen_to_before_their_hideout() {
        let at = |name: &str| MAIN_LINE.iter().position(|o| o.name == name).unwrap_or_else(|| panic!("no step {name}"));
        let down = at("go down Doni's hatch");
        assert!(at(BARTH_JOINED) < at(MELI_HELPED) && at(MELI_HELPED) < down && at(TRICK_SEEN) < down, "she hides it there once she got away");
        assert!(down < at(STASH_EMPTIED) && at(STASH_EMPTIED) < at("climb out of the children's hideout"));
        assert!(at("climb out of the children's hideout") < at(TO_BARTH.name));
        assert!(needed(LOCKET), "it is not sold on the way");
    }
}
