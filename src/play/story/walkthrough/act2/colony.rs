//! The colony's morgue: Us, the intellect devourer freed in the nautiloid's laboratory, is caged there by Chop (the script's Butcher), and is killed by him
//! as the party goes in to the three chosen unless the cage was opened first (`Act2_COL_Morgue.txt`: "COL_Morgue_Us_KilledAfterChosenThree" kills it when
//! "COL_Morgue_State_UsSaved" is not set and Chop can still act). The bot loaded its saves over and over at Ketheric's door for it, three times in two
//! minutes, 2026-12-20: the loss is of the company ("Us of the company is lost (Dead)"), the door's scene kills it every time.

use super::*;

/// The cage Us is held in.
const US_CAGE: &str = "S_COL_Morgue_Cage_Us_5f3613eb-f290-4828-80dc-167ed16134d4";
/// Us is in the colony (it was freed in the laboratory and lived on).
const US_IN_COLONY: &str = "COL_Morgue_State_UsInColony_8e0a2351-4e88-0b3f-4088-6de33da0ddd4";
/// The cage was opened.
const US_FREED: &str = "COL_Morgue_State_UsFreed_ac8042af-6b62-4d54-ad2c-44cf7aaa107f";
/// Us is out and safe: the door's scene leaves it be.
const US_SAVED: &str = "COL_Morgue_State_UsSaved_14440266-df48-ff1b-b65a-b661d79f523c";

/// Nothing to do for Us: it is none of the colony's, or the hall of the three chosen is entered, or Ketheric has fallen.
const US_SETTLED: Done = Done::Either(&Done::Unset(US_IN_COLONY), &Done::Either(&Done::Flag(SHOWDOWN_BEGUN), &Done::Flag(KETHERIC_DEAD)));

/// The cage opened, 2026-12-20: Chop's own talk offers nothing of Us (the bot answered it in a loop), the cage does: used in his sight it starts the talk where the
/// key is asked for (Chop, the script's Butcher, the morgue's keeper and holder of the key, bg3.wiki "Chop": Persuasion 14, "I'll take the creature with me. It won't disrupt the hivemind anymore."; Intimidation 18, "Free the
/// creature or I'll kill you and every one of your creations."; an illithid's "Let it come with me. We sing the same song." needs no roll). A failed
/// roll, or the lock picked in his sight, turns him hostile, and a bugbear of 31 hit points is a short fight (with him down the door's scene leaves Us
/// be). Us is out and safe once the cage is open: it follows the party out of the morgue and is thanked there ([`US_SAVED`] is set at the end).
pub(super) const FREE_US: Objective = Objective {
    prefer: &["take the creature with me", "let it come with me", "free the creature", "creature", "key", "release", "thank", "come with us", "glad"],
    avoid: &["attack", "kill", "never mind", "leave", "stay out", "stay"],
    ..plain("open Us' cage in the morgue and free it", "SCL_Main_A", Goal::Use(US_CAGE), Done::Either(&Done::Flag(US_SAVED), &Done::Either(&Done::Flag(US_FREED), &US_SETTLED)))
};

/// Mizora freed from her pod for Wyll (see the walkthrough's note on the colony; the pod's control panel frees her or kills her, and Wyll with her).
pub(super) const FREE_MIZORA: Objective = Objective {
    prefer: &[
        "device on the right and activate",
        "'unleash' device",
        "examine the device on the right",
        "poor thing",
        "let's get on with it",
        "smash the pod",
        "smash your foot",
        "not a single reward",
        "get a reward",
    ],
    avoid: &["annihilate", "device on the left", "leave her there", "half a mind to kill", "infect you", "abi, diabole"],
    undo: &[MIZORA_KILLED],
    ..plain("free Mizora from her pod for Wyll", "SCL_Main_A", Goal::Use(MIZORA_POD), Done::Either(&MIZORA_SETTLED, &Done::Either(&Done::Flag(SHOWDOWN_BEGUN), &Done::Flag(KETHERIC_DEAD))))
};
