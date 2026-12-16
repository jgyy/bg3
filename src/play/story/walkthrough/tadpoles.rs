//! The mind flayers' parasites still to be had in the third act, gathered for the host's illithid powers (where each lies:
//! bg3.wiki/wiki/Illithid_powers, checked against the game's scripts and the live game, 2026-12-16). The party picked up what lay in
//! its way and belonged to nobody; those on somebody's desk, behind an illusion or in a chest of somebody's it passed by.
//!
//! Not gathered: what only a murder brings (the two Flymms, slaves of their own son; the healer Darbonna and 'Deadeye' Mibbs, of the
//! Flaming Fist): none of them does the party harm, and the Fists jail whoever kills their own.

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
    Objective { needs: Some(&Done::GivenUp("look into the Steel Watch's foundry")), ..jar("take the parasite from the Steel Watch's laboratory", "CTY_Main_A", LABORATORY) },
    jar("take the smugglers' parasite at Rivington's beach", "BGO_Main_A", SMUGGLERS),
    jars("take the parasites aboard the smugglers' ship", "BGO_Main_A", SHIP_STORE),
    // (His rooms are guarded ground while he lives: with him dead nobody is left to mind.)
    Objective { needs: Some(&Done::Dead(GORTASH)), ..jars("take the parasite out of Gortash's chest", "BGO_Main_A", GORTASH_CHEST) },
];
