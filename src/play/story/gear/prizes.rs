//! The best of the equipment that is nobody's to sell: where each piece lies, land by land, and the party's going for it.
//!
//! "help to do online research for the best equipments in game and write the code to farm it all" (the user, 2026-12-27). The pieces are those bg3.wiki ("List of magic items in Act One", "... Two",
//! "... Three") and the guides to each act's best name; what holds each was then read out of the game's own files (the levels' objects, their treasure tables), as the wiki tells a spot and not a
//! thing. What the traders sell is wished for elsewhere ([`crate::play::trade::wishes`]), and what an enemy wears is had off its body.
//!
//! A piece is gone for as the party comes by it, the better from the farther off, and the best that are left of a land by a step of their own before the land's hardest fight
//! ([`Goal::Prizes`](super::walkthrough::Goal)). The walk, the lock, the trap and the picking up are those of whatever a check of the party's has shown ([`crate::play::story::loot::finds`]); who
//! wears it is weighed as for any other thing ([`super::gear`](super)). Nothing is stolen: what belongs to somebody alive is let be.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::wardrobe::Wardrobe;
use super::LOG;
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::play::story::chart;
use crate::play::story::explore::off_limits;
use crate::play::story::loot::{about::barred, keys};
use crate::play::story::walkthrough::Objective;
use crate::play::story::{company, travel, waypoint};
use crate::play::{Player, Step};
use crate::{log_debug, log_info};

/// One of the best pieces of equipment, and where it lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Prize {
    /// the land it lies in
    land: &'static str,
    /// how good it is: 1 for the best of the land, 2 for a good one, 3 for one taken along
    rank: usize,
    /// what holds it (a chest, a body long dead), or the piece itself where it lies open
    held: &'static str,
    /// what the piece is called
    piece: &'static str,
    /// the entries of its pieces in the game's stats, each with the game's number for where it is worn or held
    wear: &'static [(&'static str, i64)],
}

/// How far off a piece of the first, the second and the third rank is gone for as the party comes by, in metres: as the crow flies, and by the way there.
const NEAR: [(f64, f64); 3] = [(130.0, 220.0), (70.0, 110.0), (30.0, 45.0)];
/// See [`NEAR`]: for a party with nothing left to grow. (Of level twelve, it went back and forth over the Lower City for the last ten pieces, 1,900 m in six minutes: "try reduce aimless roaming
/// around", the user, 2026-12-31. Its quests lead it by most of them.)
const NEAR_GROWN: [(f64, f64); 3] = [(60.0, 90.0), (30.0, 45.0), (15.0, 25.0)];
/// How near pieces lie that no journey is made away from while a cloud lies on the way to them, in metres: flat, and up or down.
const AT_HAND: (f64, f64) = (60.0, 6.0);
/// How long a way is walked for one by the step made for them.
const FAR: [f64; 3] = [700.0, 300.0, 60.0];
/// How near the map's way must end to a piece for the party to get at it.
const SHORT: f64 = 7.5;
/// How near it must end for one gone for already, in metres: come to the end of a longer way short of it once, the party finds no other the next time.
const SHORT_AGAIN: f64 = 3.0;
/// How often the pieces about are looked at.
const LOOK_EVERY: Duration = Duration::from_secs(5);
/// How long one no way was found to is left, unless the party has walked as far as this from where that was asked.
const LEFT: (Duration, f64) = (Duration::from_secs(120), 35.0);
/// How many times one is gone for, and how long after the last time it is gone for again.
const TRIES: (u32, Duration) = (3, Duration::from_secs(240));

/// The pieces, land by land, the best first.
const PRIZES: [Prize; 120] = [
    // WLD_Main_A.
    Prize { land: "WLD_Main_A", rank: 1, held: "S_FOR_VillageFightReward_5c487da2-cda8-4af9-bab7-ed491da20911", piece: "Haste Helm", wear: &[("MAG_Mobility_MomentumOnCombatStart_Helmet", 0)] },
    Prize {
        land: "WLD_Main_A",
        rank: 1,
        held: "CONT_TreasurePile_B_Full_000_53392dc8-8627-4455-bae8-de4834cd7e31",
        piece: "Amulet of Selûne's Chosen and Gloves of the Growling Underdog and Springstep Boots",
        wear: &[("UNI_GOB_SeluneAmulet", 11), ("MAG_ZOC_AdvantageOnMeleeAttackWhileSurounded_Gloves", 10), ("MAG_Mobility_MomentumOnDash_Boots", 9)],
    },
    Prize { land: "WLD_Main_A", rank: 1, held: "CONT_GEN_Chest_Jewel_B_006_c904401f-f2e4-4947-95cf-1a6f71f67be6", piece: "Amulet of Misty Step", wear: &[("GOB_DrowCommander_Amulet", 11)] },
    Prize { land: "WLD_Main_A", rank: 1, held: "CONT_GEN_Chest_Common_A_001_0775d7c3-e650-4588-8485-e08b23b18f2f", piece: "Luminous Armour", wear: &[("MAG_Radiant_RadiatingOrb_Armor", 1)] },
    Prize { land: "WLD_Main_A", rank: 1, held: "S_PLA_BanditCave_LootChest_000_fc573b66-d580-488f-a003-333eb9cd7f13", piece: "Reason's Grasp", wear: &[("MAG_Rage_TempHPOnExit_Gloves", 10)] },
    Prize { land: "WLD_Main_A", rank: 1, held: "S_HAG_WoodWoadChest_239f0f63-e042-46bc-b98f-a068704555ee", piece: "The Sparkle Hands", wear: &[("MAG_ChargedLightning_AbilityCheckBoost_Gloves", 10)] },
    Prize { land: "WLD_Main_A", rank: 2, held: "CONT_GEN_Chest_Jewel_A_002_36d1ffed-dbc1-4bce-9414-27b7e1344c15", piece: "Bracers of Defence", wear: &[("UNI_ARM_OfDefense_Gloves", 10)] },
    Prize { land: "WLD_Main_A", rank: 2, held: "CONT_GEN_Chest_Jewel_B_1bfd965c-17b8-4ae1-9635-c53d992c7cdb", piece: "Helmet of Smiting", wear: &[("MAG_Paladin_SmiteSpellsSupport_Helmet", 0)] },
    Prize {
        land: "WLD_Main_A",
        rank: 2,
        held: "FOR_UnfortunateGnome_MillCellarChest_91bfab76-65b9-4d3e-82ce-221f9e2f984e",
        piece: "The Speedy Lightfeet",
        wear: &[("MAG_ChargedLightning_Dash_Boots", 9)],
    },
    Prize { land: "WLD_Main_A", rank: 2, held: "S_GOB_MintharaChest_2d7674da-8ce7-4599-a313-e1a9658480ca", piece: "The Watersparkers", wear: &[("MAG_ChargedLightning_ElectricSurface_Boots", 9)] },
    Prize { land: "WLD_Main_A", rank: 2, held: "CONT_GEN_Chest_Jewel_B_007_edc0d79b-3032-435a-aeec-6812d5eb0459", piece: "The Protecty Sparkswall", wear: &[("MAG_ChargedLightning_BonusAC_Robe", 1)] },
    Prize {
        land: "WLD_Main_A",
        rank: 2,
        held: "S_UND_DrowResupply_HeavyChest_e8f726d4-aacd-4397-adaa-27ebdf6a0f5b",
        piece: "Drow Studded Leather Armour",
        wear: &[("ARM_StuddedLeather_Body_Drow", 1)],
    },
    Prize { land: "WLD_Main_A", rank: 2, held: "S_PLA_TavernInvestigation_DukesRiches_003cce23-b6ac-4442-a968-cd3430cb150c", piece: "Hamarhraft", wear: &[("MAG_Mobility_ExplosionOnJump_Maul", 3)] },
    Prize { land: "WLD_Main_A", rank: 2, held: "FOR_SpiderNest_SpiderHermitChest_94eb0770-dfb1-41c3-ac12-3d5d7bd01cd1", piece: "Spiderstep Boots", wear: &[("FOR_SpiderstepBoots", 9)] },
    Prize { land: "WLD_Main_A", rank: 2, held: "CONT_GEN_Chest_Common_A_1f333f82-dc48-4785-9eb0-69cd5d2a28e8", piece: "Glowing Shield", wear: &[("MAG_LowHP_TemporaryHP_Shield", 4)] },
    Prize { land: "WLD_Main_A", rank: 2, held: "S_FOR_WarMap_Stash_876e5a0b-80ed-4f29-a177-e60dbb54e3c5", piece: "Fleetfingers", wear: &[("MAG_Mobility_JumpOnDash_Gloves", 10)] },
    Prize {
        land: "WLD_Main_A",
        rank: 2,
        held: "CONT_GEN_Chest_Rich_C_7064180e-06e3-4f3b-a133-c48e223ad663",
        piece: "Firestoker",
        wear: &[("MAG_Fire_IncreasePiercingDamageToBurning_HandCrossbow", 5)],
    },
    Prize { land: "WLD_Main_A", rank: 2, held: "S_UND_FairyRings_Skeleton_000_1ef41a0f-360f-4826-9766-d45f640684a8", piece: "Helmet of Autonomy", wear: &[("UND_FairyRing_AntiCharmHelmet", 0)] },
    Prize { land: "WLD_Main_A", rank: 2, held: "S_CHA_Crypt_SwDAmuletContainer_01a2d8b6-1f4b-4b8c-b463-55aea56113d3", piece: "The Amulet of Lost Voices", wear: &[("ARM_TalismanOfJergal", 11)] },
    Prize { land: "WLD_Main_A", rank: 2, held: "S_CHA_OutpostJewelry_6e2132e1-3d3d-4271-9337-c695d6f4cbb4", piece: "Silver Pendant", wear: &[("CHA_OutpostJewelry", 11)] },
    Prize {
        land: "WLD_Main_A",
        rank: 2,
        held: "S_UND_KuoToa_MushroomChest_9d890cf3-9d9f-43fd-8207-53d447a03f02",
        piece: "Slippery Chain Shirt",
        wear: &[("MAG_Healer_DisengageOnHeal_ChainShirt", 1)],
    },
    Prize {
        land: "WLD_Main_A",
        rank: 2,
        held: "S_FOR_Village_Blacksmith_FineWeapon_Chest_b4f5a340-baf5-452c-a9c9-e5402397ed91",
        piece: "Steelforged Sword",
        wear: &[("FOR_Village_Blacksmith_FineSword", 3)],
    },
    Prize { land: "WLD_Main_A", rank: 3, held: "REF_CONT_Chest_A_Gold_000_9c3d365e-c45b-4447-b1f1-68930c2f2f00", piece: "Abyss Beckoners", wear: &[("MAG_Zhentarim_Demonspirit_Gloves", 10)] },
    Prize {
        land: "WLD_Main_A",
        rank: 3,
        held: "S_UND_DuergarCamp_TrappedChest_f0b18a19-3194-4abf-95c5-78efcdfc37af",
        piece: "The Real Sparky Sparkswall",
        wear: &[("MAG_ChargedLightning_StaticDischarge_Shield", 4)],
    },
    Prize { land: "WLD_Main_A", rank: 3, held: "S_DEN_HarpyNest_a5c87ab6-b38b-4c2b-bf4f-a1f5f391f79f", piece: "Ring of Colour Spray", wear: &[("DEN_HarpyMeal_NestRing", 7)] },
    Prize {
        land: "WLD_Main_A",
        rank: 3,
        held: "CONT_GEN_Chest_Common_B_Small_A_001_51765477-7425-46b0-8e9d-00cbde9d9f93",
        piece: "Gloves of Heroism",
        wear: &[("MAG_Paladin_LayOnHandsSupport_Gloves", 10)],
    },
    Prize { land: "WLD_Main_A", rank: 3, held: "UND_DuergarBlacksmith_Chest_c02cdd47-28c7-413f-b556-95e6a7329dae", piece: "Skybreaker", wear: &[("UND_DuergarBlacksmithHammer", 3)] },
    Prize { land: "WLD_Main_A", rank: 3, held: "S_UND_ArcaneTower_JewelChest_0c773732-c392-4e13-8006-73050f2c2c07", piece: "Uncovered Mysteries", wear: &[("UND_Tower_AmuletDetectThoughts", 11)] },
    Prize { land: "WLD_Main_A", rank: 3, held: "S_UND_ClericSecretChest_99ef091e-23b0-4dea-8c5e-956e73500543", piece: "The Sparkswall", wear: &[("MAG_ChargedLightning_Resistance_Ring", 7)] },
    Prize { land: "WLD_Main_A", rank: 3, held: "S_FOR_Bottomless_Skeleton_001_736161e2-d963-d933-3a37-9fa3e02d9a68", piece: "Spurred Band", wear: &[("MAG_Mobility_LowHP_Momentum_Ring", 7)] },
    Prize { land: "WLD_Main_A", rank: 3, held: "S_GOB_WolfPens_BeastmasterChest_7370befd-3cd1-4edd-875e-3667e0094b6a", piece: "Beastmaster's Chain", wear: &[("GOB_Pens_BeastmasterAmulet", 11)] },
    Prize { land: "WLD_Main_A", rank: 3, held: "CONT_Emerald_Enclave_Crate_Wood_C_001_8fb2b66d-9bc4-4550-97e7-21a1e3594985", piece: "Robe of Summer", wear: &[("UNI_RobeOfSummer", 1)] },
    Prize { land: "WLD_Main_A", rank: 3, held: "S_HAG_HagLair_EyeballRing_a4da2777-a911-4a0e-970e-c7cb42c6771b", piece: "The Ever-Seeing Eye", wear: &[("HAG_EyeballNecklace", 11)] },
    Prize {
        land: "WLD_Main_A",
        rank: 3,
        held: "CONT_GEN_Chest_Jewel_A_Small_A_000_070a769c-6ca8-4e31-a387-7bf95eb21041",
        piece: "Cap of Curing",
        wear: &[("MAG_Bard_HealingBardicInspiration_Hat", 0)],
    },
    Prize { land: "WLD_Main_A", rank: 3, held: "S_UND_ArcaneTower_SecretRing_a5903973-28eb-4d41-a0b9-478680492145", piece: "Guiding Light", wear: &[("UND_Tower_RingLight", 7)] },
    // CRE_Main_A.
    Prize { land: "CRE_Main_A", rank: 1, held: "CONT_GEN_Chest_Wood_Painted_A_001_4bf6d779-37b7-49c6-9098-69d65475a171", piece: "Holy Lance Helm", wear: &[("MAG_Radiant_Radiating_Helmet", 0)] },
    Prize { land: "CRE_Main_A", rank: 1, held: "MAG_ZOC_ForceConduit_Halberd_000_e47eb807-f2b2-45b1-9af5-5c3793756021", piece: "The Skinburster", wear: &[("MAG_ZOC_ForceConduit_Halberd", 3)] },
    Prize { land: "CRE_Main_A", rank: 1, held: "CONT_GTY_Chest_A_001_ed3a9e57-e75f-41c6-89de-977cd0d641cf", piece: "Gloves of Belligerent Skies", wear: &[("MAG_Thunder_Reverberation_Gloves", 10)] },
    Prize {
        land: "CRE_Main_A",
        rank: 1,
        held: "CONT_GTY_Chest_C_001_ae7fdf6a-cf83-400f-9d35-a5443f3c4cb6",
        piece: "Strange Conduit Ring",
        wear: &[("MAG_Gish_PsychicDamageBonusWhileConcentrating_Ring", 7)],
    },
    Prize {
        land: "CRE_Main_A",
        rank: 2,
        held: "S_CRE_BuriedChest_01_9dc16fc4-9f80-448f-ad43-74c6a9ffb5a0",
        piece: "Gloves of the Growling Underdog",
        wear: &[("MAG_ZOC_AdvantageOnMeleeAttackWhileSurounded_Gloves", 10)],
    },
    Prize {
        land: "CRE_Main_A",
        rank: 2,
        held: "FUR_GEN_Display_Case_A_003_4cc49b94-40e0-4781-92a3-3429518b0962",
        piece: "Necklace of Elemental Augmentation",
        wear: &[("MAG_ElementalGish_CantripBooster_Amulet", 11)],
    },
    Prize { land: "CRE_Main_A", rank: 3, held: "FUR_GEN_Display_Case_A_002_b5600045-8709-4078-988b-f6c0e4207f3a", piece: "Hoarfrost Boots", wear: &[("MAG_Frost_IceSurfaceProneImmunity_Boots", 9)] },
    // SCL_Main_A.
    Prize {
        land: "SCL_Main_A",
        rank: 1,
        held: "S_TWN_MasonsGuild_TreasureChest_Main_32495d2a-f93b-44e0-bac7-69927d48258d",
        piece: "Helmet of Arcane Acuity",
        wear: &[("MAG_ElementalGish_ArcaneAcuity_Helmet", 0)],
    },
    // (Not the Luminous Gloves: their chest stands on top of a wall of the ruined potter's house, bg3.wiki. The map's way ends seven metres from it, the game refused every jump over from there, and
    // the party was led to it and off again for a minute at a time, 2026-12-31.)
    Prize {
        land: "SCL_Main_A",
        rank: 1,
        held: "REF_CONT_Chest_A_Gold_003_37ea3415-45a6-4a94-b1d4-8575a8fdbd16",
        piece: "Callous Glow Ring",
        wear: &[("MAG_Radiant_DamageBonusOnIlluminatedTarget_Ring", 7)],
    },
    Prize { land: "SCL_Main_A", rank: 1, held: "CONT_GEN_Chest_Heavy_A_011_8a628fa5-e19d-4887-b9c4-863b9194eea2", piece: "Coruscation Ring", wear: &[("MAG_Radiant_RadiatingOrb_Ring", 7)] },
    Prize { land: "SCL_Main_A", rank: 1, held: "S_SHA_JusticiarArmor_Gloves_07cd36b0-45f0-4105-af80-75bc138d3419", piece: "Dark Justiciar Gauntlets", wear: &[("MAG_JusticiarArmor_Gloves", 10)] },
    Prize { land: "SCL_Main_A", rank: 1, held: "S_SHA_SilentLibrary_HiddenStash_53386d8f-683c-43f1-8a25-e0065a62cb03", piece: "Dark Justiciar Helmet", wear: &[("UNI_DarkJusticiar_Helmet", 0)] },
    Prize {
        land: "SCL_Main_A",
        rank: 1,
        held: "S_SHA_JusticiarArmor_Breastplate_474441f3-5dea-4669-a6f0-57c8406f445b",
        piece: "Dark Justiciar Half-Plate",
        wear: &[("MAG_DarkJusticiar_HalfPlate", 1)],
    },
    Prize { land: "SCL_Main_A", rank: 1, held: "S_SCL_Chest_010_10d124d5-b536-4544-bfb4-3a2c3a9e66ae", piece: "Ring of Twilight", wear: &[("MAG_Harpers_RingOfTwilight", 7)] },
    Prize { land: "SCL_Main_A", rank: 2, held: "CONT_GEN_Chest_Rich_A_000_dc40b9c3-b3ca-482d-a29e-7040e69f7682", piece: "Gloves of Battlemage's Power", wear: &[("MAG_Gish_ArcaneAcuity_Gloves", 10)] },
    Prize {
        land: "SCL_Main_A",
        rank: 2,
        held: "S_MOO_KethericPersonalChest_8d8f8f18-f19b-4964-b5da-c2c100d01601",
        piece: "Cloak of Elemental Absorption",
        wear: &[("MAG_ElementalGish_AbsorbElements_Cloak", 2)],
    },
    Prize { land: "SCL_Main_A", rank: 2, held: "CONT_GEN_Chest_Jewel_B_001_56ec273a-e973-46fd-9874-30471d2b6c2a", piece: "Least Expected", wear: &[("MAG_Shadow_Blinding_Bow", 5)] },
    Prize {
        land: "SCL_Main_A",
        rank: 2,
        held: "CONT_GEN_Chest_Rich_A_004_034cec26-4512-4594-90ce-be54135169c2",
        piece: "Penumbral Armour",
        wear: &[("MAG_Shadow_StealthBonusWhileObscured_Armor", 1)],
    },
    Prize {
        land: "SCL_Main_A",
        rank: 2,
        held: "MAG_Illithid_MindOverload_Weapon_Longsword_000_e03d245e-63e0-49bd-b3ea-db221156a9ce",
        piece: "Blade of Oppressed Souls",
        wear: &[("MAG_Illithid_MindOverload_Weapon_Longsword", 3)],
    },
    Prize {
        land: "SCL_Main_A",
        rank: 2,
        held: "DEC_Dungeon_Skeleton_Crawling_B_000_e88228ab-683a-472f-bb7a-877c1158c6c7",
        piece: "Braindrain Gloves and Circlet of Mental Anguish",
        wear: &[("MAG_Psychic_MentalFatigue_Gloves", 10), ("MAG_Illithid_Regen_Circlet", 0)],
    },
    Prize { land: "SCL_Main_A", rank: 2, held: "CONT_GEN_Chest_Wood_A_000_dd1992e0-4efe-455f-98ef-b8a19ff8569b", piece: "Rippling Force Mail", wear: &[("MAG_ZOC_ForceConduit_ChainMail", 1)] },
    Prize { land: "SCL_Main_A", rank: 2, held: "S_TWN_LidWithBootsOfApparentDeath_b4fa446c-cfa2-47a8-a5c1-1411ebd0b436", piece: "Boots of Apparent Death", wear: &[("TWN_BootsOfApparentDeath", 9)] },
    Prize { land: "SCL_Main_A", rank: 2, held: "CONT_GEN_Chest_Heavy_A_015_25d7692c-7ba3-4f9e-ba8c-ebd6cf97ca65", piece: "Ring of Exalted Marrow", wear: &[("MAG_Myrkulites_RingofMyrkul_Ring", 7)] },
    Prize {
        land: "SCL_Main_A",
        rank: 2,
        held: "CONT_GEN_Chest_Common_A_small_A_000_b091d1f5-440c-46be-8248-d47ba0d4924d",
        piece: "Ring of Mental Inhibition",
        wear: &[("MAG_Psychic_MentalOverload_Ring", 7)],
    },
    Prize { land: "SCL_Main_A", rank: 3, held: "S_MOO_SecretRoomChest_2074503c-8854-49c6-9e1d-3e296299c3f4", piece: "Coldbrim Hat", wear: &[("MAG_Frost_GenerateFrostOnStatusApply_Hat", 0)] },
    Prize { land: "SCL_Main_A", rank: 3, held: "CONT_GEN_Chest_Common_B_000_0a9ee94b-4754-4b66-944a-f046a3e5e450", piece: "Strange Tendril Amulet", wear: &[("MAG_BlackTentacle_Amulet", 11)] },
    Prize { land: "SCL_Main_A", rank: 3, held: "S_TWN_AasimarSurvivor_Chest_763997ba-7efa-4692-8762-c30869e3db8a", piece: "Bided Time", wear: &[("MAG_CQCaster_GainArcaneChargeOnDamaged_Robe", 1)] },
    Prize { land: "SCL_Main_A", rank: 3, held: "CONT_GEN_Chest_Rich_B_002_759af1f2-7aa3-4c91-bb0a-41cbd2c8be54", piece: "Eversight Ring", wear: &[("MAG_Shadow_BlindImmunity_Ring", 7)] },
    Prize { land: "SCL_Main_A", rank: 3, held: "S_TWN_TombLid_000_ec9f28cf-f9d9-4e12-b1d6-3aded6316df2", piece: "Icebite Robe", wear: &[("MAG_Frost_GenerateFrostOnDamage_Robe", 1)] },
    Prize {
        land: "SCL_Main_A",
        rank: 3,
        held: "S_MOO_PrisonChest_3c6a641f-169e-453c-b4ee-234ca670abcc",
        piece: "Browbeaten Circlet",
        wear: &[("MAG_CQCaster_SpellDCBonusWhileThreatened_Circlet", 0)],
    },
    Prize {
        land: "SCL_Main_A",
        rank: 3,
        held: "S_HAV_TieflingSurvivors_TreasureHunters_LoosePlank_ae2fca2e-7318-49e2-ba8d-dec73c605c17",
        piece: "Snowburst Ring",
        wear: &[("MAG_Frost_GenerateSurfaceOnColdDamage_Ring", 7)],
    },
    Prize { land: "SCL_Main_A", rank: 3, held: "CONT_GEN_Chest_Jewel_A_000_6547caea-cd2c-4c12-a7a7-52588313bb08", piece: "Fleshmelter Cloak", wear: &[("MAG_Acid_AcidMeleeCounter_Cloak", 2)] },
    Prize { land: "SCL_Main_A", rank: 3, held: "S_SCL_ForgottenHunter_Chest_1c0f7fe3-d7d0-4e95-9f90-1106a8343770", piece: "Ring of Self Immolation", wear: &[("MAG_Fire_SelfImmolation_Ring", 7)] },
    Prize { land: "SCL_Main_A", rank: 3, held: "S_SCL_Chest_005_5ea8a94c-962c-4ab5-8841-950951b2ed35", piece: "Gloomstrand Shield", wear: &[("MAG_Harpers_ShieldsOfShadows", 4)] },
    Prize { land: "SCL_Main_A", rank: 3, held: "CONT_GEN_Chest_Jewel_C_000_0b69c5d1-b514-4260-aed2-423895cb0c6a", piece: "Frost Prince", wear: &[("MAG_Frost_Frostbite_Amulet", 11)] },
    Prize { land: "SCL_Main_A", rank: 3, held: "S_TWN_Tollhouse_ConfiscatedItems_9bb4a600-0da0-4e75-acb7-d1aa8ecde3d5", piece: "Fireheart", wear: &[("MAG_Fire_HeatOnTakingFireDamage_Amulet", 11)] },
    Prize { land: "SCL_Main_A", rank: 3, held: "S_TWN_Tollhouse_Tolls_2b1ace93-a0ea-49a3-9328-b62117a62753", piece: "Ironvine Shield", wear: &[("MAG_Druid_Ironvine_Shield", 4)] },
    Prize { land: "SCL_Main_A", rank: 3, held: "CONT_GEN_Chest_Heavy_A_007_4adc039d-ace8-41f0-950b-0fbbeca653a9", piece: "Ichorous Gloves", wear: &[("MAG_Acid_NoxiousFumes_Gloves", 10)] },
    Prize {
        land: "SCL_Main_A",
        rank: 3,
        held: "CONT_GEN_Chest_Wood_Painted_A_000_a10522a1-d3dc-4744-bd0d-1cf5ca122471",
        piece: "Poisoner's Gloves",
        wear: &[("MAG_Poison_PoisonExposure_Gloves", 10)],
    },
    Prize {
        land: "SCL_Main_A",
        rank: 3,
        held: "CONT_GEN_Chest_Travel_A_Small_A_001_f334b968-0eb7-44e6-9fd4-1c8d609e2382",
        piece: "Vivacious Cloak",
        wear: &[("MAG_CQCaster_TempHPAfterCast_Cloak", 2)],
    },
    Prize { land: "SCL_Main_A", rank: 3, held: "CONT_GEN_Chest_Heavy_A_010_d4dda137-bac2-49a2-87c2-b6cf212a6b26", piece: "Derivation Cloak", wear: &[("MAG_Poison_InflictPoisonHealSelf_Cloak", 2)] },
    Prize { land: "SCL_Main_A", rank: 3, held: "S_TWN_Hospital_LostAndFound_485f5497-f97e-4f05-a85a-f35c0c18d283", piece: "Shar's Temptation", wear: &[("TWN_NecklaceOfCharming", 11)] },
    Prize { land: "SCL_Main_A", rank: 3, held: "S_TWN_Distillery_BrewerChest_d2117c64-e338-461e-b39a-ba771560ce37", piece: "Punch-Drunk Bastard", wear: &[("MAG_TWN_Brewery_Greatclub", 3)] },
    Prize { land: "SCL_Main_A", rank: 3, held: "S_SCL_Chest_009_ac903ca3-8dc9-428c-9c6a-f9e07bd9bc65", piece: "Hammergrim Mist Amulet", wear: &[("MAG_Shadow_FogCloud_Amulet", 11)] },
    // BGO_Main_A.
    Prize { land: "BGO_Main_A", rank: 1, held: "S_WYR_Jungle_TreasureChest_01_91bf2e82-e204-4610-b23a-da76b781968e", piece: "Nyrulna", wear: &[("MAG_TheThorns_Trident", 3)] },
    Prize {
        land: "BGO_Main_A",
        rank: 1,
        held: "LOOT_GEN_Backpack_C_Posed_A_000_a4741ca2-d772-4f28-9578-07b940c2de25",
        piece: "Band of the Mystic Scoundrel",
        wear: &[("MAG_ArcaneTrickster_Ring", 7)],
    },
    Prize { land: "BGO_Main_A", rank: 1, held: "CONT_GEN_Chest_Heavy_A_000_fbc027e1-3718-4828-8ee2-99c13972c775", piece: "Flame Enamelled Armour", wear: &[("MAG_FlamingFist_Flame_Armor", 1)] },
    Prize { land: "BGO_Main_A", rank: 1, held: "S_WYR_KillDirectorGortash_GortashsChest_5065d932-5680-4c2b-8a9b-b94c5f524f82", piece: "Helldusk Boots", wear: &[("MAG_Infernal_Metal_Boots", 9)] },
    Prize { land: "BGO_Main_A", rank: 1, held: "CONT_GEN_Chest_Common_A_000_817c90d2-34c7-41fd-8e35-cbb5b88176b0", piece: "Bonespike Boots", wear: &[("MAG_Barbarian_BoneSpike_Shoes", 9)] },
    Prize { land: "BGO_Main_A", rank: 1, held: "S_WYR_OpenHand_DaggerOfParalyzing_b255824c-d3f6-4fd4-93f0-901a699a4b44", piece: "Stillmaker", wear: &[("MAG_Bhaalist_Paralyzing_Dagger", 3)] },
    Prize { land: "BGO_Main_A", rank: 2, held: "CONT_GEN_Chest_Rich_A_000_e1161722-0a61-4ded-99be-aa6a341ab49b", piece: "Servitor of the Black Hand Gloves", wear: &[("MAG_Banites_Gloves", 10)] },
    Prize { land: "BGO_Main_A", rank: 2, held: "CONT_GEN_Chest_Common_A_20dc23cf-2540-4b9e-a5eb-8a21bbd70a99", piece: "Seraphic Pugilist Gloves", wear: &[("MAG_OpenHand_Radiant_Gloves", 10)] },
    // CTY_Main_A.
    Prize { land: "CTY_Main_A", rank: 1, held: "S_LOW_GenericGodChest_8c43197d-6bfa-4ddf-9ee5-d3f75b1444d3", piece: "Amulet of The Devout", wear: &[("MAG_OfTheDevout_Amulet", 11)] },
    Prize { land: "CTY_Main_A", rank: 1, held: "S_LOW_HelmChest_7c134a77-9e01-4505-a0e8-d17618433198", piece: "Shield of Shielding", wear: &[("MAG_OfShielding_Shield", 4)] },
    Prize { land: "CTY_Main_A", rank: 1, held: "S_LOW_TyrChest_8deff203-fc4c-4af0-8964-760570a6f0b6", piece: "Hammer of the Just", wear: &[("MAG_Tyrrant_Warhammer", 3)] },
    Prize { land: "CTY_Main_A", rank: 1, held: "S_LOW_JaheirasHouse_Belm_d208f4bc-fba4-40a6-8450-cd8e63ed3822", piece: "Belm", wear: &[("MAG_PHB_OfSpeed_Scimitar", 3)] },
    Prize { land: "CTY_Main_A", rank: 1, held: "S_LOW_JaheirasHouse_KhalidsGiftDisplayCase_c681a4f4-46f8-45b8-a2da-746896434f53", piece: "Khalid's Gift", wear: &[("SCE_KhalidsGift", 11)] },
    Prize { land: "CTY_Main_A", rank: 1, held: "CONT_GEN_Chest_Jewel_B_001_935f9e4e-e56b-49c9-9523-6946e4dd3a40", piece: "Foebreaker", wear: &[("MAG_TheDestroyer_Maul", 3)] },
    Prize { land: "CTY_Main_A", rank: 1, held: "CONT_GEN_Chest_Jewel_D_000_00e0926f-48e7-459c-821e-70e94db802b9", piece: "Hellfire Greataxe", wear: &[("MAG_WATCHER_Human_Greataxe", 3)] },
    Prize { land: "CTY_Main_A", rank: 1, held: "CONT_GEN_Chest_Rich_C_001_82521a55-6ded-41b1-b843-1868e3f10051", piece: "Pyroquickness Hat", wear: &[("MAG_Fire_BonusActionOnFireSpell_Circlet", 0)] },
    Prize { land: "CTY_Main_A", rank: 1, held: "S_LOW_MagicItemRamazith_000_7a15ab31-e722-4ce0-8f1c-907025e3bef0", piece: "Markoheshkir", wear: &[("MAG_TheChromatic_Staff", 3)] },
    Prize { land: "CTY_Main_A", rank: 1, held: "S_LOW_MagicItemRamazith_001_8ed5daac-b55f-40df-938c-34dc189101ad", piece: "Robe of the Weave", wear: &[("MAG_EndGameCaster_Robe", 1)] },
    Prize { land: "CTY_Main_A", rank: 1, held: "S_LOW_HouseOfHope_TreasurePile01_0278d4ae-3e7c-4c1e-a4bc-fbf99db35e02", piece: "Helldusk Helmet", wear: &[("MAG_Infernal_Metal_Helmet", 0)] },
    Prize {
        land: "CTY_Main_A",
        rank: 1,
        held: "S_LOW_CazadorsPalace_Bedrooms_DeadGirlsChest_e286f307-7be5-4101-b4cd-63a03f4eaa5b",
        piece: "Helmet of Grit",
        wear: &[("MAG_LowHP_BonusAction_Helmet", 0)],
    },
    Prize { land: "CTY_Main_A", rank: 1, held: "S_LOW_DevilsFee_HelsikChest_1c0871bc-209c-4dae-a1d0-9c97051247ce", piece: "Mask of Soul Perception", wear: &[("MAG_Monk_SoulPerception_Hat", 0)] },
    Prize {
        land: "CTY_Main_A",
        rank: 1,
        held: "CONT_GEN_Chest_Jewel_C_7e548696-1d16-44dc-8cfd-08d0e9e4a776",
        piece: "Unwanted Masterwork Gauntlets and Unwanted Masterwork Greaves",
        wear: &[("MAG_DevilsBlackmith_Gloves", 10), ("MAG_DevilsBlackmith_Boots", 9)],
    },
    Prize {
        land: "CTY_Main_A",
        rank: 1,
        held: "S_LOW_Elfsong_EmperorWardrobe_aa5db69a-19b3-4ef2-b8a5-910d1ae7c6da",
        piece: "Cerebral Citadel Armour and Cerebral Citadel Gloves",
        wear: &[("MAG_Illithid_Carapace_Armor", 1), ("MAG_Illithid_Carapace_Gloves", 10)],
    },
    Prize { land: "CTY_Main_A", rank: 1, held: "MAG_Helmet_Watcher_A_000_f2b2b44d-241d-474e-bd11-bb4cecbd4448", piece: "Steel Watcher Helmet", wear: &[("MAG_Helmet_Human_Watcher", 0)] },
    Prize { land: "CTY_Main_A", rank: 1, held: "S_LOW_CountingHouse_Vault9_6ba6a3cd-56ef-410a-a2b3-508fbde47e55", piece: "Elegant Studded Leather", wear: &[("MAG_EndGame_StuddedLeather_Armor", 1)] },
    Prize { land: "CTY_Main_A", rank: 2, held: "S_LOW_JaheirasHouse_StaffOfTheRam_f6b9701c-66ca-43d1-adea-2e5b443fa35d", piece: "Staff of the Ram", wear: &[("MAG_LC_OfTheRam_Quarterstaff", 3)] },
    Prize {
        land: "CTY_Main_A",
        rank: 2,
        held: "S_LOW_WaterQueensHouse_AllandrasChest_f624287a-4051-4377-a1ae-a0b55d74c1d0",
        piece: "Wavemother's Cloak",
        wear: &[("MAG_LC_Umberlee_Protection_Cape", 2)],
    },
    Prize {
        land: "CTY_Main_A",
        rank: 2,
        held: "S_LOW_JaheirasHouse_JaheiraChest_a5a3e6ae-ee96-4cb6-b069-fef38ff19cd1",
        piece: "Quarterstaff +2 and Scimitar +2",
        wear: &[("WPN_Quarterstaff_2", 3), ("WPN_Scimitar_2", 3)],
    },
    Prize { land: "CTY_Main_A", rank: 2, held: "CONT_GEN_Chest_Heavy_A_001_adc54092-fb7a-44ec-8c3c-1ed30af5b74d", piece: "Amulet of Restoration", wear: &[("MAG_Healer_HPRestoration_Amulet", 11)] },
    Prize {
        land: "CTY_Main_A",
        rank: 2,
        held: "S_LOW_CountingHouse_Vault1_a7062175-0a33-4ad4-a171-fc68270fd282",
        piece: "Nymph Cloak and Spell Savant Amulet",
        wear: &[("MAG_LC_Nymph_Cloak", 2), ("MAG_LC_TheAmplifier_Amulet", 11)],
    },
    Prize { land: "CTY_Main_A", rank: 2, held: "S_LOW_CountingHouse_Vault2_eacbddbe-676a-4b5e-8e95-338de36dc10a", piece: "Jannath's Hat", wear: &[("MAG_LC_Jannath_Hat", 0)] },
    Prize { land: "CTY_Main_A", rank: 2, held: "S_LOW_CountingHouse_Vault3_b0df3609-7395-48cc-a419-63e8172629d8", piece: "Undead Slayer Crossbow", wear: &[("MAG_LC_UndeadSlayer_Crossbow", 5)] },
    Prize { land: "CTY_Main_A", rank: 2, held: "S_LOW_CountingHouse_Vault5_859ec79c-8f81-44e1-b044-bc834cf33acc", piece: "Ravengard's Scourger", wear: &[("MAG_LC_OfTheFist_MorningStar", 3)] },
    Prize {
        land: "CTY_Main_A",
        rank: 2,
        held: "LOW_Peartree_BasementSafe_b8770738-0577-4241-8805-7d744a30ccf4",
        piece: "Half Plate Armour +2 and Shortsword +2",
        wear: &[("ARM_HalfPlate_Body_2", 1), ("WPN_Shortsword_2", 3)],
    },
    Prize { land: "CTY_Main_A", rank: 2, held: "LOW_Jannath_Safe_762cde37-8b25-47d1-9119-5baea6bb9004", piece: "Hand Crossbow +2", wear: &[("WPN_HandCrossbow_2", 5)] },
    Prize { land: "CTY_Main_A", rank: 2, held: "S_LOW_HouseOfHope_Treasures_Staff_eb4d555c-6eb0-43a6-8bb2-94daea9b406d", piece: "Staff of Spell Power", wear: &[("MAG_OfSpellPower_Quarterstaff", 3)] },
    Prize {
        land: "CTY_Main_A",
        rank: 3,
        held: "S_LOW_PhilgravesMansion_ClientChest_ee7e8c08-5359-4cc2-932a-42edd01c4de6",
        piece: "Torch of Revocation",
        wear: &[("LOW_OskarsBeloved_TorchOfRevocation", 3)],
    },
    Prize { land: "CTY_Main_A", rank: 3, held: "S_LOW_PhilgravesMansion_AncientLairObject_021_73fdd8fe-7f19-4ee5-b6af-61bf42ae065c", piece: "Breaching Pikestaff", wear: &[("MAG_Force_Pike", 3)] },
    Prize { land: "CTY_Main_A", rank: 3, held: "WPN_HUM_Longsword_A_2_6d04cc8e-a1cb-424e-aa63-b32adbc007c3", piece: "Longsword +2", wear: &[("WPN_Longsword_2", 3)] },
    Prize { land: "CTY_Main_A", rank: 3, held: "WPN_HUM_Mace_A_2_77c50548-586e-42aa-a405-462550fad039", piece: "Mace +2", wear: &[("WPN_Mace_2", 3)] },
    Prize {
        land: "CTY_Main_A",
        rank: 3,
        held: "MAG_Fire_FireDamage_Quarterstaff_000_906c1725-84f7-4745-ae44-e832f607904d",
        piece: "Gold Wyrmling Staff",
        wear: &[("MAG_Fire_FireDamage_Quarterstaff", 3)],
    },
];

/// What is remembered of the pieces.
#[derive(Debug, Clone, Default)]
pub(crate) struct Prizes {
    /// when those about were last looked at
    looked: Option<Instant>,
    /// those no way was found to, or that somebody owns: when that was, and where the party stood
    left: HashMap<&'static str, (Instant, Pos)>,
    /// since when a journey by the map waits for the best pieces about (see [`before_leaving`])
    leaving: Option<Instant>,
    /// how many times each was gone for, and when last
    tried: HashMap<&'static str, (u32, Instant)>,
    /// those the party was taken towards by the map
    brought: Vec<&'static str>,
    /// how good each piece of a land is to those of the party as they are dressed: the land, when that was weighed, and each one's rank
    ranks: Option<(String, Instant, HashMap<&'static str, usize>)>,
}

impl Prizes {
    /// Whether `prize` may be gone for by a party that stands at `here`.
    fn open(&self, prize: &Prize, here: Pos) -> bool {
        let left = self.left.get(prize.held).is_some_and(|(at, from)| at.elapsed() < LEFT.0 && flat_distance(*from, here) < LEFT.1);
        let tried = self.tried.get(prize.held).is_some_and(|(times, at)| *times >= TRIES.0 || at.elapsed() < TRIES.1);
        !left && !tried
    }
}

/// How often the pieces of a land are weighed anew against what the party wears.
const WEIGHED_EVERY: Duration = Duration::from_secs(60);
/// What a piece must bring one of the party over what they wear in its place to be gone for as far as its fame allows, and to be gone for farther.
const GAINS: (f64, f64) = (0.3, 2.5);

/// How far a piece is gone for that is ranked `rank` by its fame and brings `gain` to whom it serves most, into a place that is `bare` or not (None: it serves nobody of the party): one that
/// serves nobody is taken along at the most, one for a bare place or that brings much is worth the farther way. (A minute went twice on a chest of studded leather out of reach, no better
/// than what Astarion wore, while three of the four had no cloak, 2026-12-27.)
fn ranked(rank: usize, gain: Option<(f64, bool)>) -> usize {
    match gain {
        Some((gain, bare)) if gain >= GAINS.1 || (bare && gain >= GAINS.0) => (rank - 1).max(1),
        Some((gain, _)) if gain >= GAINS.0 => rank,
        _ => 3,
    }
}

/// Weighs the pieces of `land` against what the party wears, now and then.
fn weigh(player: &mut Player, land: &str) -> Result<(), BridgeError> {
    if player.story.gear.prizes.ranks.as_ref().is_some_and(|(of, at, _)| of == land && at.elapsed() < WEIGHED_EVERY) {
        return Ok(());
    }
    let wardrobe = Wardrobe::read(player)?;
    let best = |prize: &Prize| prize.wear.iter().filter_map(|(stat, slot)| wardrobe.best_gain(stat, *slot)).max_by(|a, b| a.0.total_cmp(&b.0));
    let ranks: HashMap<&'static str, usize> = PRIZES.iter().filter(|p| p.land == land).map(|p| (p.held, ranked(p.rank, best(p)))).collect();
    if player.story.gear.prizes.ranks.as_ref().is_none_or(|(of, _, before)| of != land || *before != ranks) {
        let of = |rank: usize| PRIZES.iter().filter(|p| ranks.get(p.held) == Some(&rank) && !had(player, p)).map(|p| p.piece).collect::<Vec<_>>().join(", ");
        log_info!(LOG, "the best pieces of {land} still to be had, for this party as it is dressed: worth a long way {}; a short one {}; taken along {}", of(1), of(2), of(3));
    }
    player.story.gear.prizes.ranks = Some((land.to_string(), Instant::now(), ranks));
    Ok(())
}

/// Whether the piece was had already, or what held it opened.
fn had(player: &Player, prize: &Prize) -> bool {
    let finds = &player.story.loot.finds;
    finds.was_opened(prize.held) || player.story.loot.is_emptied(prize.held) || finds.was_seen_to(prize.held) && !player.story.loot.is_sealed(player, prize.held)
}

/// Those of `land` to be had still that stand on its stage and are nobody's, with where each is and how good it is to this party: of those `open` from where the party is alone, or of all.
fn standing(player: &mut Player, land: &str, here: Pos, open: bool) -> Result<Vec<(&'static Prize, Pos, usize)>, BridgeError> {
    let of: Vec<&Prize> = PRIZES.iter().filter(|p| p.land == land && (!open || player.story.gear.prizes.open(p, here)) && !had(player, p)).collect();
    if of.is_empty() {
        return Ok(Vec::new());
    }
    weigh(player, land)?;
    let ranks = player.story.gear.prizes.ranks.as_ref().map(|(_, _, ranks)| ranks.clone()).unwrap_or_default();
    let rank = |p: &Prize| ranks.get(p.held).copied().unwrap_or(p.rank);
    let asks: Vec<Value> = of
        .iter()
        .flat_map(|p| {
            let one = |query: &str| json!({ "query": query, "args": [p.held, null] });
            [one("IsOnStage"), one("GetDirectInventoryOwner"), one("GetOwner"), json!({ "query": "GetPosition", "args": [p.held, null, null, null] }), one("IsInvisible"), one("GetCanInteract")]
        })
        .collect();
    let answers = player.bridge.batch(&asks)?;
    let arg = |i: usize, k: usize, at: usize| answers.get(6 * i + k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer(&format!("/args/{at}")));
    let named = |i: usize, k: usize| arg(i, k, 1).and_then(Value::as_str).filter(|n| !n.is_empty() && !n.starts_with("NULL_"));
    let mut out = Vec::new();
    for (i, prize) in of.into_iter().enumerate() {
        let at = (1..4).map(|k| arg(i, 3, k).and_then(Value::as_f64)).collect::<Option<Vec<f64>>>().map(|p| [p[0], p[1], p[2]]);
        let (Some(at), Some(1), None) = (at, arg(i, 0, 1).and_then(Value::as_i64), named(i, 1)) else { continue };
        // (Buried, or behind what nobody has seen through yet: there once somebody of the party notices it.)
        // (Nor what the story lets nobody touch: the robe under its globe in Ramazith's Tower.)
        if arg(i, 4, 1).and_then(Value::as_i64) == Some(1) || arg(i, 5, 1).and_then(Value::as_i64) == Some(0) {
            continue;
        }
        if let Some(owner) = named(i, 2) {
            if minds(player, owner)? {
                continue;
            }
        }
        if keys::out_of_hand(player, prize.held)? || watched_over(player, prize)? {
            continue;
        }
        out.push((prize, at, rank(prize)));
    }
    Ok(out)
}

/// What lies under the eyes of somebody who fights for it though the game names nobody for its owner, and who that is: the gauntlets in the lair of the orthon Yurgir, who is to be told of the last
/// justiciar's death, not fought (he stands by the party in the House of Hope).
const UNDER_HIS_EYES: [(&str, &str); 1] = [("S_SHA_JusticiarArmor_Gloves", "S_GLO_Orthon_1dc8091d-2af6-4d33-9268-998ef266d19c")];

/// Whether whoever watches over `prize` ([`UNDER_HIS_EYES`]) is there still, and alive.
fn watched_over(player: &Player, prize: &Prize) -> Result<bool, BridgeError> {
    let Some((_, who)) = UNDER_HIS_EYES.iter().find(|(held, _)| prize.held.starts_with(held)) else { return Ok(false) };
    Ok(player.bridge.is("IsOnStage", who)? && !player.bridge.is("IsDead", who)?)
}

/// Whether `owner` of a chest is somebody it is no loot from: alive, about, and neither of the party's company nor its enemy. (The Amulet of Misty Step lay in the chest of an ogre long taken
/// off the stage and the Watersparkers in that of Minthara, who was in the party's own camp: both were left as another's, 2026-12-29.)
fn minds(player: &Player, owner: &str) -> Result<bool, BridgeError> {
    if company::is_ours(owner) || player.bridge.is("IsDead", owner)? || !player.bridge.is("IsOnStage", owner)? {
        return Ok(false);
    }
    let Some(host) = player.story.host() else { return Ok(true) };
    let foe = player.bridge.query("IsEnemy", &[json!(owner), json!(host), Value::Null])?;
    Ok(foe.and_then(|a| a.get(2).and_then(Value::as_i64)) != Some(1))
}

/// Has the party go for the nearest of `standing` whose way there is at most as long as `most` says for its rank; whether there is one. No more than one way is looked for that leads nowhere
/// where the party only comes `by`.
fn go_for(player: &mut Player, host: &str, here: Pos, mut standing: Vec<(&'static Prize, Pos, usize)>, most: impl Fn(usize) -> f64, by: bool) -> Result<bool, BridgeError> {
    let Some(level) = player.state.level.clone() else { return Ok(false) };
    standing.sort_by(|a, b| flat_distance(a.1, here).total_cmp(&flat_distance(b.1, here)));
    for (prize, at, rank) in standing {
        // (Of the walk what is walked: the goblins' temple lies six hundred metres from its own door on the map, and its hoard, 269 m on foot, was "873 m off", 2026-12-29.)
        let raw = if off_limits(player, &level, at) { None } else { chart::walk_there(player, host, here, at)? };
        let reach = if player.story.gear.prizes.tried.contains_key(prize.held) { SHORT_AGAIN } else { SHORT };
        let way = raw.filter(|(short, long)| *short <= reach && *long <= most(rank));
        let back = way.is_some() && chart::comes_back(player, host, here, at)? != Some(false);
        let Some((_, long)) = way.filter(|_| back) else {
            log_debug!(LOG, "no way from {here:.0?} to {} at {at:.0?} (rank {rank}): {raw:?}, back: {back}", prize.held);
            player.story.gear.prizes.left.insert(prize.held, (Instant::now(), here));
            if by {
                return Ok(false);
            }
            continue;
        };
        log_info!(LOG, "one of the best pieces of the land, {}, is to be had {long:.0} m off: the party goes for it ({})", prize.piece, prize.held);
        let tried = player.story.gear.prizes.tried.entry(prize.held).or_insert((0, Instant::now()));
        *tried = (tried.0 + 1, Instant::now());
        player.story.loot.finds.go_for(prize.held, long);
        return Ok(true);
    }
    Ok(false)
}

/// How far off the pieces of each rank are gone for as the party comes by, as [`NEAR`] has it.
fn near(player: &Player) -> [(f64, f64); 3] {
    if player.story.lead.grown_up() {
        NEAR_GROWN
    } else {
        NEAR
    }
}

/// The two pieces that lie under globes no hand reaches through, in Ramazith's Tower, till the lever before each is pulled.
const UNDER_GLOBES: [&str; 2] = ["S_LOW_MagicItemRamazith_000_7a15ab31-e722-4ce0-8f1c-907025e3bef0", "S_LOW_MagicItemRamazith_001_8ed5daac-b55f-40df-938c-34dc189101ad"];

/// Has what was taken out from under its globe with the globe still standing laid down again: no player could have it. (See [`barred`]; "find all forms of cheating and fix it", the
/// user, 2026-12-29.)
fn laid_down_again(player: &mut Player) -> Result<(), BridgeError> {
    for piece in UNDER_GLOBES {
        let Some(holder) = player.bridge.query("GetInventoryOwner", &[json!(piece), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_str).map(str::to_string)) else { continue };
        if player.bridge.in_party(&holder)? && barred(player, piece)? {
            log_info!(LOG, "{holder} lays {piece} down again: it was taken through the globe over it, which no player's hand reaches through");
            player.bridge.call("Drop", &[json!(piece)])?;
        }
    }
    Ok(())
}

/// Has the party go for the best piece of equipment it comes by, if there is one near enough for how good it is.
pub(crate) fn by_the_way(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    if player.story.loot.finds.going_for() || player.story.gear.prizes.looked.is_some_and(|at| at.elapsed() < LOOK_EVERY) {
        return Ok(());
    }
    player.story.gear.prizes.looked = Some(Instant::now());
    let (Some(here), Some(land)) = (player.bridge.position(host)?, player.state.level.clone()) else { return Ok(()) };
    if land == "CTY_Main_A" {
        laid_down_again(player)?;
    }
    let reach = near(player);
    let near = about(player, &land, here)?;
    go_for(player, host, here, near, |rank| reach[rank - 1].1, true)?;
    Ok(())
}

/// How long the party looks after the best pieces about before a journey by the map is made all the same, and how long after one no other waits for them.
const LEAVING: (Duration, Duration) = (Duration::from_secs(90), Duration::from_secs(300));

/// Whether the party, about to leave by the map for `o`, goes for one of the best pieces near by first. (The step for the jar in the Counting House's sixth vault lets nothing else come between:
/// the moment it was done the party went off by the map, past five vaults of the best equipment six to twenty metres from it, and came back for them over half a kilometre, 2026-12-31.)
pub(crate) fn before_leaving(player: &mut Player, host: &str, o: &Objective) -> Result<bool, BridgeError> {
    let since = player.story.gear.prizes.leaving.filter(|at| at.elapsed() < LEAVING.1);
    if o.held || o.stays || o.sleepless || o.alone || player.travel.solo || player.branches.under.is_some() || since.is_some_and(|at| at.elapsed() >= LEAVING.0) {
        return Ok(false);
    }
    if !player.story.loot.finds.going_for() {
        let (Some(here), Some(land)) = (player.bridge.position(host)?, player.state.level.clone()) else { return Ok(false) };
        let reach = near(player);
        let near = about(player, &land, here)?;
        if !go_for(player, host, here, near, |rank| reach[rank - 1].1, false)? {
            return Ok(false);
        }
    }
    player.story.gear.prizes.leaving = Some(since.unwrap_or_else(Instant::now));
    Ok(true)
}

/// The best pieces to be had in `land` as near `here` as each is worth, but for those that are looked after.
fn about(player: &mut Player, land: &str, here: Pos) -> Result<Vec<(&'static Prize, Pos, usize)>, BridgeError> {
    let reach = near(player);
    let mut near = standing(player, land, here, true)?;
    near.retain(|(prize, at, rank)| flat_distance(*at, here) <= reach[*rank - 1].0 && !player.story.loot.finds.is_looked_after(prize.held));
    Ok(near)
}

/// Takes the party by the map to the waypoint the shortest walk leads from to one of `left`, once for each of them. (From the myconids' colony no walk led to any of the wild country's, and
/// all eight were given up, a waypoint a minute's walk from most of them, 2026-12-29.)
fn by_the_map(player: &mut Player, host: &str, name: &str, land: &str, left: &[(&'static Prize, Pos, usize)]) -> Result<Option<Step>, BridgeError> {
    let fresh: Vec<_> = left.iter().filter(|(prize, at, _)| !player.story.gear.prizes.brought.contains(&prize.held) && !off_limits(player, land, *at)).copied().collect();
    let spots: Vec<(Pos, f64)> = fresh.iter().map(|(_, at, _)| (*at, SHORT)).collect();
    let ways = waypoint::nearest_within_each(player, host, &spots)?;
    for (prize, at, _) in left.iter().filter(|(prize, ..)| !fresh.iter().any(|(other, ..)| other.held == prize.held)) {
        log_debug!(LOG, "{name}: {} at {at:.0?} is kept out of, or was travelled for", prize.held);
    }
    for ((prize, at, rank), way) in fresh.iter().zip(&ways) {
        log_debug!(LOG, "{name}: {} at {at:.0?} (rank {rank}): {way:?}", prize.held);
    }
    let near = fresh.iter().zip(ways).filter_map(|((prize, _, rank), way)| way.filter(|(_, walk)| *walk <= FAR[rank - 1]).map(|(place, walk)| (*prize, place, walk)));
    let Some((prize, place, walk)) = near.min_by(|a, b| a.2.total_cmp(&b.2)) else { return Ok(None) };
    if !travel::together(player, host) || !waypoint::travel(player, &place) {
        return Ok(Some(Step::Waited(format!("{name}: waiting to travel on"))));
    }
    log_info!(LOG, "{name}: by the map to {place}, a walk of {walk:.0} m from {} ({})", prize.piece, prize.held);
    let prizes = &mut player.story.gear.prizes;
    prizes.brought.push(prize.held);
    prizes.left.clear();
    Ok(Some(Step::Acted(format!("{name}: fast travel on to {place}"))))
}

/// The step `name` that fetches the best equipment left in the land, the nearest first: None once there is none left a walk leads to.
pub(crate) fn farm(player: &mut Player, host: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    let (Some(here), Some(land)) = (player.bridge.position(host)?, player.state.level.clone()) else { return Ok(Some(Step::Waited(format!("{name}: nowhere yet")))) };
    player.story.loot.finds.arrived(&land);
    if player.story.loot.finds.going_for() || player.story.loot.foraging() {
        return Ok(Some(Step::Waited(format!("{name}: going for a piece"))));
    }
    let left = standing(player, &land, here, true)?;
    let many = left.len();
    // (On foot no farther than any other walk, then by the map to the waypoint nearest one, and on foot all the way only where the map helps none: from Moonrise's docks the party set out for a
    // ring 628 m off in the cellar of the inn, whose waypoint it knew, 2026-12-31.)
    let (grown, reach) = (player.story.lead.grown_up(), near(player));
    if go_for(player, host, here, left.clone(), |rank| if grown { reach[rank - 1].1 } else { FAR[rank - 1].min(waypoint::LONG_WALK) }, false)? {
        return Ok(Some(Step::Acted(format!("{name}: on to the next of {many}"))));
    }
    // (The gas of the vaults' trap lay between the ninth and the four others: with no way to them the party was off by the map to the other end of the city, and back over 413 m, 2026-12-31.)
    if player.story.ground.passing() && left.iter().any(|(_, at, _)| flat_distance(*at, here) <= AT_HAND.0 && (at[1] - here[1]).abs() <= AT_HAND.1) {
        player.story.gear.prizes.left.clear();
        return Ok(Some(Step::Waited(format!("{name}: a cloud lies on the way to the next"))));
    }
    if grown {
        log_info!(LOG, "{name}: none of the {many} left lies near enough for a party with nothing left to grow: they are taken as its quests lead by them");
        return Ok(None);
    }
    // (All of them: no way led to the goblins' hoard from the room next to it, and it was not looked at from the camp's waypoint either, 2026-12-29.)
    let all = standing(player, &land, here, false)?;
    if let Some(step) = by_the_map(player, host, name, &land, &all)? {
        return Ok(Some(step));
    }
    if go_for(player, host, here, left, |rank| FAR[rank - 1], false)? {
        return Ok(Some(Step::Acted(format!("{name}: on to the next of {many}, a long way"))));
    }
    let still = PRIZES.iter().filter(|p| p.land == land && !had(player, p)).map(|p| p.piece).collect::<Vec<_>>().join(", ");
    log_info!(LOG, "{name}: no way leads to any more of them ({many} stand somewhere still; not had: {still})");
    Ok(None)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn every_piece_is_named_once_by_what_holds_it() {
        let ids: BTreeSet<&str> = PRIZES.iter().map(|p| crate::bridge::osi::guid(p.held)).collect();
        assert_eq!(ids.len(), PRIZES.len());
        assert!(PRIZES.iter().all(|p| p.held.len() > 37 && (1..=3).contains(&p.rank) && !p.piece.is_empty()));
        for land in ["WLD_Main_A", "CRE_Main_A", "SCL_Main_A", "BGO_Main_A", "CTY_Main_A"] {
            assert!(PRIZES.iter().any(|p| p.land == land && p.rank == 1), "{land}");
        }
    }

    #[test]
    fn a_party_with_nothing_left_to_grow_goes_less_far() {
        assert!(NEAR.iter().zip(NEAR_GROWN).all(|(young, grown)| grown.0 < young.0 && grown.1 < young.1));
    }

    #[test]
    fn a_piece_is_gone_for_as_far_as_it_serves_this_party() {
        assert_eq!(ranked(1, Some((1.0, false))), 1);
        assert_eq!(ranked(2, Some((1.0, true))), 1, "a cloak where none is worn");
        assert_eq!((ranked(3, Some((3.0, false))), ranked(2, Some((0.5, false)))), (2, 2));
        assert_eq!((ranked(1, Some((0.0, false))), ranked(2, None), ranked(1, Some((-3.0, false)))), (3, 3, 3), "nobody would wear it");
        assert!(PRIZES.iter().all(|p| !p.wear.is_empty() && p.wear.iter().all(|(stat, slot)| !stat.is_empty() && (0..=11).contains(slot))));
    }

    #[test]
    fn a_piece_no_way_led_to_is_looked_at_again_from_elsewhere() {
        let (prize, now) = (&PRIZES[0], Instant::now());
        let mut prizes = Prizes::default();
        assert!(prizes.open(prize, [0.0; 3]));
        prizes.left.insert(prize.held, (now, [0.0; 3]));
        assert!(!prizes.open(prize, [5.0, 0.0, 0.0]) && prizes.open(prize, [80.0, 0.0, 0.0]));
        prizes.tried.insert(prize.held, (1, now));
        assert!(!prizes.open(prize, [80.0, 0.0, 0.0]), "gone for a moment ago");
    }
}
