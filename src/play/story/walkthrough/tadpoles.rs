//! The mind flayers' parasites still to be had in the third act, gathered for the party's illithid powers (where each lies:
//! bg3.wiki/wiki/Illithid_powers, checked against the game's scripts and the live game, 2026-12-16). The party picked up what lay in
//! its way and belonged to nobody; those on somebody's desk, behind an illusion or in a chest of somebody's it passed by.
//!
//! Not gathered: what only a murder brings (the two Flymms, slaves of their own son; the healer Darbonna and 'Deadeye' Mibbs, of the
//! Flaming Fist): none of them does the party harm, and the Fists jail whoever kills their own.
//!
//! And the Emperor's gift, the Astral-Touched Tadpole, shared with every companion who has a tadpole of their own (the user, 2026-12-20:
//! "all party member obtain illithid powers", "revert save such that every party member use it"): the host opens their mind to it on the
//! astral shore (`dialog::allies`), it stays in the pack, and each companion of the party is talked into it ([`SHORE`], [`RIVINGTON`],
//! [`CITY`]). One who agrees communes with it a moment later by the story's own doing, has the powers it brings, and with them a say in
//! the plain ones (`GLO_Tadpole_PostEA.txt`: "Astral acceptance is automatic regular acceptance"): `menus::tadpoles` shares those out.
//! Every word is the game's own, out of each companion's talk (read with `probes/dialog.py`).

use super::*;

/// The specimen on the desk in the Lodge's upper floor.
const LODGE: &str = "S_LOW_TheLodge_TadpoleJar_095cd8f1-4b14-4121-b672-94802ffd7c90";
/// The one on the alchemist's counter in Sorcerous Sundries.
const SUNDRIES: &str = "UNI_TadpolePowerJar_002_a27e968b-2214-48c9-a4c9-b7a2d58cdddc";
/// The one by the cauldron in the cellar of the Blushing Mermaid.
const MERMAID: &str = "UNI_TadpolePowerJar_000_e3e9cb2a-4618-44a6-aeae-489ea71c07bc";
/// The one on a table of the Steel Watch's laboratory, under its foundry.
const LABORATORY: &str = "S_LOW_LabRoomTadpole_1921681c-3d59-4384-96fd-396d1a55a2d5";
/// A wooden trunk on the ship by the foundry's docks: an illusion, gone as soon as a hand is laid on it.
const TRUNK: &str = "S_LOW_TadpoleTransport_SolidCrate01_9c036c50-d32e-4e32-8ccd-eaec2dac7620";
/// What it hides: Ketheric's shipment to Gortash, six specimens in a nursery that no blow may hit (all in it break with it).
const NURSERY: &str = "S_LOW_TadpoleTransport_Nursery_0dceaf04-93ff-41dd-8497-3dd833f30527";
/// The specimen on a barrel of the smugglers of Rivington's beach.
const SMUGGLERS: &str = "S_WYR_SmugglersCave_TadpolePowerJar_01_29ee35b4-01ea-4f34-b52a-de673903f5b1";
/// The store aboard their ship, with two more.
const SHIP_STORE: &str = "BLD_Ship_Xebec_A_Booth_000_b5383213-4fbd-4f91-aa73-387ad63f6676";
/// The chest by Gortash's bed on the top floor of Wyrm's Rock.
const GORTASH_CHEST: &str = "S_WYR_KillDirectorGortash_GortashsChest_5065d932-5680-4c2b-8a9b-b94c5f524f82";
/// Enver Gortash.
const GORTASH: &str = "S_GLO_Gortash_b878a854-f790-4999-95c4-3f20f00f65ac";

/// The object flag of one who has agreed to the Emperor's tadpole.
const EVOLVES: &str = "GLO_Daisy_State_AstralIndividualAccepted_9c5367df-18c8-4450-9156-b818b9b94975";
/// The story's flag of the gift handed to the party.
const RECEIVED: &str = "GLO_Tadpole_State_ReceivedAstralTadpole_390b8985-7256-42c0-a205-62e5f275d55d";
/// The gift itself, by its kind: whichever thing of the party's packs is one.
const ASTRAL: &str = "~LOOT_MF_Tadpole_Astral";
/// The gift is not there to be shared: never handed over, or in nobody's pack.
const NO_GIFT: Done = Done::Either(&Done::Unset(RECEIVED), &Done::Lacks(ASTRAL));
/// What is said to a companion for the gift, the opening first and then each one's own words (the rolls among them: a failed one ends the talk).
const EVOLVE: &[&str] = &[
    "astral-touched tadpole",
    "special tadpole",
    "discuss the tadpole",
    // (Astarion, of a host who has evolved: his mind is entered, and he is told it is to protect himself.)
    "enter his mind",
    "push into his fear",
    "become part-illithid. to protect yourself",
    // (Gale, by how well he thinks of the host.)
    "don't be coy",
    "truly unique power",
    "wield this power well",
    // (Karlach, the same; then the freedom she is after, not the threat.)
    "every advantage we can get",
    "consider it, karlach",
    "really think we should do this",
    "we'll be free",
    // (Lae'zel, Minsc, Minthara, Shadowheart.)
    "connect with lae",
    "you'll be unstoppable",
    "make all the difference",
    "become greater",
    "going to love what you can do",
];
/// What is not said in those talks: what lets the matter drop for good, and what wounds.
const LET_BE: &[&str] = &[
    "sever the connection",
    "let's drop this",
    "drop the matter",
    "speak no more",
    "won't speak of it again",
    "don't need to use it",
    "don't have to use",
    "not yet",
    "wasn't going to ask",
    "won't try to change it",
    "feeble coward",
    "forgotten wretch",
    "you're nothing",
    "weakest moment",
];

/// Declares when a companion is done with the gift: agreed to it, out of the party, the gift not there, or the asking given up in any of the three lands
/// (asked in one, they are not asked again in the next: each refusal costs their regard for the host).
macro_rules! shared {
    ($done:ident, $who:ident, $nick:literal) => {
        #[doc = concat!("When ", $nick, " is done with the Emperor's gift.")]
        const $done: Done = Done::Either(
            &Done::On(EVOLVES, $who),
            &Done::Either(
                &Done::Apart($who),
                &Done::Either(
                    &NO_GIFT,
                    &Done::Either(
                        &Done::GivenUp(concat!("share the Emperor's gift with ", $nick, " on the astral shore")),
                        &Done::Either(
                            &Done::GivenUp(concat!("share the Emperor's gift with ", $nick, " at Rivington")),
                            &Done::GivenUp(concat!("share the Emperor's gift with ", $nick, " in the city")),
                        ),
                    ),
                ),
            ),
        );
    };
}
shared!(ASTARION_DONE, ASTARION, "Astarion");
shared!(GALE_DONE, GALE, "Gale");
shared!(KARLACH_DONE, KARLACH, "Karlach");
shared!(LAEZEL_DONE, LAEZEL, "Lae'zel");
shared!(SHADOWHEART_DONE, SHADOWHEART, "Shadowheart");
shared!(MINSC_DONE, MINSC, "Minsc");
shared!(MINTHARA_DONE, MINTHARA, "Minthara");

/// The steps that share the gift with the companions of the party in the land `$level`, named by `$place` (Halsin and Jaheira carry no tadpole).
macro_rules! sharing {
    ($level:expr, $place:literal) => {
        &[
            gift(concat!("share the Emperor's gift with ", "Karlach", $place), $level, KARLACH, KARLACH_DONE),
            gift(concat!("share the Emperor's gift with ", "Astarion", $place), $level, ASTARION, ASTARION_DONE),
            gift(concat!("share the Emperor's gift with ", "Gale", $place), $level, GALE, GALE_DONE),
            gift(concat!("share the Emperor's gift with ", "Shadowheart", $place), $level, SHADOWHEART, SHADOWHEART_DONE),
            gift(concat!("share the Emperor's gift with ", "Lae'zel", $place), $level, LAEZEL, LAEZEL_DONE),
            gift(concat!("share the Emperor's gift with ", "Minthara", $place), $level, MINTHARA, MINTHARA_DONE),
            gift(concat!("share the Emperor's gift with ", "Minsc", $place), $level, MINSC, MINSC_DONE),
        ]
    };
}

/// The step that talks the companion `who` into the Emperor's gift.
const fn gift(name: &'static str, level: &'static str, who: &'static str, done: Done) -> Objective {
    Objective { optional: true, prefer: EVOLVE, avoid: LET_BE, ..plain(name, level, Goal::Talk(who), done) }
}

/// The gift shared on the astral shore, as soon as it is in the pack: before the way back is taken.
pub const SHORE: &[Objective] = sharing!(interlude::INTERLUDE, " on the astral shore");
/// And with whoever comes into the party after: at Rivington and Wyrm's Crossing.
pub const RIVINGTON: &[Objective] = sharing!("BGO_Main_A", " at Rivington");
/// And in the Lower City.
pub const CITY: &[Objective] = sharing!("CTY_Main_A", " in the city");

/// The step that takes up the specimen `jar` where it lies.
const fn jar(name: &'static str, level: &'static str, jar: &'static str) -> Objective {
    Objective { optional: true, unwatched: true, ..plain(name, level, Goal::Take(jar), Done::Destroyed(jar)) }
}

/// The step that takes the specimens out of `holder`.
const fn jars(name: &'static str, level: &'static str, holder: &'static str) -> Objective {
    Objective { optional: true, unwatched: true, ..plain(name, level, Goal::Specimens(holder), Done::Emptied(holder)) }
}

/// The parasites of the third act, gathered before the Lower City is gone through: every fight after it has their powers.
pub const LINE: &[Objective] = &[
    // Act3b_LOW_Boosters.txt: a trunk is used, never struck (the blow goes through it into the nursery). Its two Steel Watchers fell
    // in the fight for Volo on these docks.
    Objective { optional: true, ..plain("see through the trunks on the foundry's ship", "CTY_Main_A", Goal::Use(TRUNK), Done::Either(&Done::There(NURSERY), &Done::Emptied(NURSERY))) },
    Objective { needs: Some(&Done::There(NURSERY)), ..jars("take the parasites of the foundry's shipment", "CTY_Main_A", NURSERY) },
    jar("take the parasite from the Lodge", "CTY_Main_A", LODGE),
    jar("take the parasite from Sorcerous Sundries", "CTY_Main_A", SUNDRIES),
    jar("take the parasite from the Mermaid's cellar", "CTY_Main_A", MERMAID),
    Objective { needs: Some(&super::allies::foundry::KEEPER_DEAD), ..jar("take the parasite from the Steel Watch's laboratory", "CTY_Main_A", LABORATORY) },
    jar("take the smugglers' parasite at Rivington's beach", "BGO_Main_A", SMUGGLERS),
    jars("take the parasites aboard the smugglers' ship", "BGO_Main_A", SHIP_STORE),
    // (His rooms are guarded ground while he lives: with him dead nobody is left to mind.)
    Objective { needs: Some(&Done::Dead(GORTASH)), ..jars("take the parasite out of Gortash's chest", "BGO_Main_A", GORTASH_CHEST) },
];
