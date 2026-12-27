//! The fights of the shadow-cursed lands no other step sets off, for their experience ("try to farm all possible exp in act 2", the user, 2026-12-27). Asked in Lae'zel's run which of the
//! act's enemies were alive with everything else done, the game named these: an ambush in the caves under the morgue, the morgue's six sleepers, the hunters Vlaakith sends after a party that
//! crossed her, the brewer's dead, the mastiffs the poachers' torches keep off, a mimic and the oubliette's two hook horrors. A hunt sees none of the first kind: they are off the stage, or at
//! peace, until something is done.
//!
//! What sets them off is in the act's scripts: `Act2_TWN_Misc.txt` (`AasimarSurvivor`, `Morgue Zombies`, `Vlaakith Attack`), `Act2_SCL_MastiffPoachers.txt` (all five torches broken: they
//! burn on for ever, put out or not), `Act2_MOO_Mimic.txt`. Reithwin's four lie between Oliver's night-dome and the road west, so they come after the one and before the other.

use super::super::{plain, Done, Goal, Objective};

/// The box the ambush in the pit under the morgue is sprung by: a hollow armour and three fetid oozes.
const PIT: &str = "S_TWN_AasimarSurvivor_ArmorHostilityBox_d600c6b0-0279-487b-b065-37fae3763347";
/// The pit's oozes, all dead.
const PIT_CLEARED: Done = Done::Both(
    &Done::Dead("S_TWN_AasimarSurvivor_FetidOoze_001_95cd289a-33f3-4221-bf65-45efe3329762"),
    &Done::Both(&Done::Dead("S_TWN_AasimarSurvivor_FetidOoze_002_2689011e-9c19-42a5-a44e-990ca571261a"), &Done::Dead("S_TWN_AasimarSurvivor_FetidOoze_003_41afd575-f2d1-4f05-98c4-baa140f684a4")),
);
/// The nearest to its door of the six who sleep in the morgue: one struck wakes them all.
const MORGUE_SLEEPER: &str = "S_TWN_MorgueZombie_06_1fbcbafb-edd6-4bab-bcfc-61d649e9804a";
/// Where Vlaakith's hunters fall on the party, at the town's west end.
const HUNTERS_SPOT: &str = "S_TWN_VlaakithAttack_SpawnTrigger_0cff9ad6-11b6-423b-87a4-514431f67554";
/// Their caster.
const HUNTERS_CASTER: &str = "S_TWN_VlaakithAttack_Caster_000_e4141a02-f5e7-4a0c-a7af-d3dda6610c1b";
/// The party crossed Vlaakith in the crèche, and is hunted for it.
const HUNTED: Done = Done::Flag("CRE_ChainOfCommand_State_HuntedByVlaakith_dd45fe4c-894b-4c3a-8a81-f3ea3186cf82");
/// The chest in Moonrise Towers that is none.
const MIMIC_CHEST: &str = "S_MOO_MimicChest_75c62599-7d9e-4dbf-a95a-198bfa3901dc";
/// What it is.
const MIMIC: &str = "S_MOO_Mimic_8571d22f-7e86-4f29-8a41-220c2ef3473f";
/// The hook horror nearer to the oubliette's ladder.
const HOOK_HORROR: &str = "S_MOO_OublietteHookHorror_000_eda129f0-b54b-4b05-95a3-ba626e4b765a";

/// The poachers' camp is on the way to the square with its night-dome still up; missed then, it waits till Vlaakith's hunters, who pay twice as much and stand nearer to the square, are dealt with.
const ON_THE_WAY: Done = Done::Either(&Done::Unset("SCL_LiftingTheCurse_State_NightdomeDestroyed_ea76f9be-6d12-441d-8c63-de999d5b3e0c"), &Done::Dead(HUNTERS_CASTER));

/// A step that breaks one of the torches in the poachers' camp: by a cantrip from where the walk to it ends (the one by the wagon was walked up to for half a minute, seven metres short, 2026-12-27).
const fn torch(name: &'static str, torch: &'static str, broken: Done) -> Objective {
    Objective { optional: true, needs: Some(&ON_THE_WAY), ..plain(name, "SCL_Main_A", Goal::Attack(torch), broken) }
}

/// The poachers' camp, between Oliver's house and Reithwin's square: with the last of its five torches broken, four shadow mastiffs come.
pub(in crate::play::story::walkthrough) const TORCHES: [Objective; 5] = [
    torch("shoot out the poachers' first torch", "S_SCL_PoachersTorch03_3cd4a92d-d830-473e-9b7c-9b5f21a8bfcb", Done::Destroyed("S_SCL_PoachersTorch03_3cd4a92d-d830-473e-9b7c-9b5f21a8bfcb")),
    torch("shoot out the poachers' second torch", "S_SCL_PoachersTorch05_6072e164-4f78-418c-b856-cc452b018df7", Done::Destroyed("S_SCL_PoachersTorch05_6072e164-4f78-418c-b856-cc452b018df7")),
    torch("shoot out the poachers' third torch", "S_SCL_PoachersTorch02_6f8e23d2-a706-49b2-9c86-53ac6a003616", Done::Destroyed("S_SCL_PoachersTorch02_6f8e23d2-a706-49b2-9c86-53ac6a003616")),
    torch("shoot out the poachers' fourth torch", "S_SCL_PoachersTorch01_0f948dfc-cc51-42a6-824b-4a34f6839241", Done::Destroyed("S_SCL_PoachersTorch01_0f948dfc-cc51-42a6-824b-4a34f6839241")),
    torch("shoot out the poachers' last torch", "S_SCL_PoachersTorch04_01a2bee3-feb7-48f4-b09a-55b88c4eb87a", Done::Destroyed("S_SCL_PoachersTorch04_01a2bee3-feb7-48f4-b09a-55b88c4eb87a")),
];

/// A step that strikes down one of the brewer's dead, who stand at peace in The Waning Moon with their master gone.
const fn brewer(name: &'static str, who: &'static str) -> Objective {
    Objective { optional: true, ..plain(name, "SCL_Main_A", Goal::Attack(who), Done::Dead(who)) }
}

/// The town's fights, as one round from the night-dome to the road west: the pit from the lake's shore, the morgue over it, and out by its door, 48 m from the hunters ("where is the last bit of exp to hit level 10", the user, 2026-12-27).
pub(in crate::play::story::walkthrough) const REITHWIN: &[Objective] = &[
    Objective { optional: true, ..plain("spring the ambush in the pit under Reithwin's morgue", "SCL_Main_A", Goal::Reach(PIT, 3.0), PIT_CLEARED) },
    Objective { optional: true, ..plain("strike down the sleepers of Reithwin's morgue", "SCL_Main_A", Goal::Attack(MORGUE_SLEEPER), Done::Dead(MORGUE_SLEEPER)) },
    // (Five githyanki of the ninth level, Lae'zel's to answer for: rested before them.)
    Objective {
        optional: true,
        rested: true,
        needs: Some(&HUNTED),
        ..plain("meet Vlaakith's hunters at Reithwin's west end", "SCL_Main_A", Goal::Reach(HUNTERS_SPOT, 3.0), Done::Dead(HUNTERS_CASTER))
    },
    brewer("strike down the first of the brewer's dead", "S_TWN_Distillery_Brewer_Zombie_04_d00c35ae-1e20-4006-b667-5fb4f8c8728d"),
    brewer("strike down the second of the brewer's dead", "S_TWN_Distillery_Brewer_Zombie_03_025180c7-4394-4118-8318-c0cf7169d0d6"),
    brewer("strike down the third of the brewer's dead", "S_TWN_Distillery_Brewer_Zombie_01_36fc4cbc-9723-40b2-b06a-d4c704cdc007"),
    brewer("strike down the last of the brewer's dead", "S_TWN_Distillery_Brewer_Zombie_02_cf1bda85-2948-4dc2-8a2e-fdadb5ac7ff3"),
];

/// The towers' two, on the visit to Balthazar's rooms with Gale.
pub(in crate::play::story::walkthrough) const MOONRISE: &[Objective] = &[
    Objective { optional: true, ..plain("open the chest in Moonrise Towers that bites", "SCL_Main_A", Goal::Use(MIMIC_CHEST), Done::Dead(MIMIC)) },
    Objective { optional: true, ..plain("strike down the hook horrors of Moonrise's oubliette", "SCL_Main_A", Goal::Attack(HOOK_HORROR), Done::Dead(HOOK_HORROR)) },
];
