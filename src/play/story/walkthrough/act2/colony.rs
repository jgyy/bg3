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

/// The door of the vault behind the colony's great brain. (Two ways open it: the four parts of the brain's mind linked each to its like (`Act2_COL_Vault.txt`), or its lock picked, difficulty 18.
/// The brain's nodes are touched with the mouse from a circle on the ground: a use ordered of the game walks up to them, out of the circle, and the mind goes dull again, seen twice 2026-12-29.
/// The lock took two tries.)
const VAULT_DOOR: &str = "S_COL_Vault_Door_79a34731-3a47-4a1a-83ef-d6ccb46e9590";
/// The vault stands open, or the hall of the three chosen is entered.
const VAULT_OPEN: Done = Done::Either(&Done::Opened(VAULT_DOOR), &Done::Either(&Done::Flag(SHOWDOWN_BEGUN), &Done::Flag(KETHERIC_DEAD)));
/// The jar of the vault behind the brain, with a mind in it that remembers.
const VAULT_JAR: &str = "S_COL_Vault_MemoryJar_193f87db-6a26-4f00-a289-63e247740176";

/// The vault opened: the longsword Blade of Oppressed Souls and the Braindrain Gloves lie in it, and the jar.
pub(super) const OPEN_VAULT: Objective = Objective { optional: true, ..plain("open the colony's vault", "SCL_Main_A", Goal::Use(VAULT_DOOR), VAULT_OPEN) };

/// The reader of minds in the colony's archive, and what is seen of the jar set in it.
const READER: &str = "S_COL_BrainReadingDevice_Input_4ebddd96-48b3-4707-8560-d973777a59fe";
/// (See [`READER`].)
const JAR_IN_IT: &str = "S_COL_BrainReader_Jar_Dummy_f1adcfc6-7657-48a7-b89a-c0e347327719";
/// The head the reader speaks by.
const READER_HEAD: &str = "S_COL_BrainReader_Head_Item_27d9da55-c1e8-484e-9710-81e3d88e2f90";
/// The mind in the vault's jar is purged, and what it knew is had.
const MIND_FREED: &str = "COL_BrainReader_Memory_Vault_MindWiped_76e8d105-ef7d-4cf8-6f18-74af7a343fd0";
/// The mind in the jar is done with: freed, or the hall of the three chosen entered.
const MIND_SETTLED: Done = Done::Either(&Done::Flag(MIND_FREED), &Done::Either(&Done::Flag(SHOWDOWN_BEGUN), &Done::Flag(KETHERIC_DEAD)));

/// What the vault behind the brain holds: a githzerai's mind in a jar, taken along.
pub(super) const TAKE_MIND: Objective = Objective {
    optional: true,
    needs: Some(&Done::Opened(VAULT_DOOR)),
    ..plain("take the jar out of the colony's vault", "SCL_Main_A", Goal::Take(VAULT_JAR), Done::Either(&Done::Held(VAULT_JAR), &Done::Either(&Done::There(JAR_IN_IT), &MIND_SETTLED)))
};

/// The jar set in the reader of minds.
pub(super) const SET_MIND: Objective = Objective {
    optional: true,
    needs: Some(&Done::Held(VAULT_JAR)),
    ..plain("set the vault's jar in the reader of minds", "SCL_Main_A", Goal::Socket(READER, &[VAULT_JAR], 1), Done::Either(&Done::There(JAR_IN_IT), &MIND_SETTLED))
};

/// The mind heard, and purged as it asks: its technique stays with whoever freed it.
pub(super) const FREE_MIND: Objective = Objective {
    optional: true,
    needs: Some(&Done::There(JAR_IN_IT)),
    prefer: &["tell me the truth", "i'll do it", "purge her mind", "erase her mind", "remarkably sane"],
    avoid: &["leave", "consume", "no psionic power", "smash your brain"],
    ..plain("free the githzerai's mind in the vault's jar", "SCL_Main_A", Goal::Use(READER_HEAD), MIND_SETTLED)
};
