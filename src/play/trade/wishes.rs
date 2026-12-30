//! The wares worth their gold by name: what the traders of the three acts sell that does more for one of the party than its price
//! or its plain numbers tell, and for whom each is.
//!
//! Researched from the game's own trade tables and bg3.wiki (2026-12-18; the whole of it, trader by trader, with every ware's
//! template and base value, is kept in the bot's state directory as `probes/audit/vendors.md`). The party had bought nothing to wear
//! before the last act, and there only by what the game's numbers tell ([`crate::play::story::gear::market`]): a ring that blesses
//! whoever its wearer heals, gloves that let a warlock cast twice, a bow that adds its archer's strength are none of them told by
//! an armour class or a weapon's dice. Each is bought where it is sold, when a round of the shops comes by it ([`super::tour`]),
//! and worn by the one it is for ([`meant`]).
//!
//! Plain body armour is not on the list: every armourer sells every tier that fits the party's level, and what is worth buying of it is
//! told by its class. Nor is what lies free somewhere on the party's way ([`crate::play::story::gear::prizes`]). The Risky Ring is for the rogue alone, whose sneak attack wants the
//! advantage it gives on every attack; its price in saving throws is too high for the others.

use crate::bridge::osi::same;
use crate::play::story::walkthrough::{ASTARION, GALE, KARLACH, LAEZEL, SHADOWHEART, WYLL};

/// A ware worth its gold by name.
pub(crate) struct Wish {
    /// its entry in the game's stats (what the story answers for the thing itself)
    pub(crate) stat: &'static str,
    /// whom it is for
    pub(crate) who: &'static str,
    /// where it is worn or held, by the game's number for the place
    pub(crate) slot: i64,
    /// the act it is sold in
    pub(crate) act: u8,
    /// how much it is wanted: 1 before all else, with the last of the purse; 2 with what a round of the shops may spend; 3 when
    /// gold is plenty
    pub(crate) rank: u8,
    /// what it is worth in gold, as the game's data tells (a trader asks more)
    pub(crate) worth: i64,
    /// who sells it (the GUID of the trader)
    pub(crate) trader: &'static str,
    /// what the game calls it
    pub(crate) name: &'static str,
}

/// The game's number for the place of a ring: there are two of them, and a ring wished for leaves the other hand's to any other.
const RING: i64 = 7;
/// The game's number for body armour: a plain one of the next tier is bought all the same where one is wished for by name.
const BODY: i64 = 1;

/// The wishes, act by act, the most wanted and the cheapest first.
pub(crate) const WISHES: [Wish; 65] = [
    // Act 1.
    Wish { stat: "UNI_MassHealRing", who: SHADOWHEART, slot: 7, act: 1, rank: 1, worth: 42, trader: "3c9f9d17-835c-46bf-929d-240e3b4adb55", name: "The Whispering Promise" },
    Wish { stat: "MAG_Safeguard_Shield", who: WYLL, slot: 4, act: 1, rank: 1, worth: 54, trader: "e2ad06ec-8034-479a-9f69-b86faea6dc79", name: "Safeguard Shield" },
    Wish { stat: "MAG_BasicEnchanted_Quarterstaff", who: WYLL, slot: 3, act: 1, rank: 1, worth: 102, trader: "db424bf6-81ad-463d-8974-f73f1df5af09", name: "Melf's First Staff" },
    Wish { stat: "MAG_Invisible_Pike", who: LAEZEL, slot: 3, act: 1, rank: 1, worth: 192, trader: "ffb0ec61-5739-4b34-8d27-e61b1f4500ad", name: "Unseen Menace" },
    Wish { stat: "MAG_StrongString_Longbow", who: LAEZEL, slot: 5, act: 1, rank: 1, worth: 307, trader: "8f63a70b-93e1-4841-8dea-b1f1542fd3c1", name: "Titanstring Bow" },
    Wish { stat: "MAG_Acid_AcidDamageOnWeaponAttack_Ring", who: LAEZEL, slot: 7, act: 1, rank: 2, worth: 42, trader: "2b537d2a-14c8-43b3-ab71-d537c925a2a7", name: "Caustic Band" },
    Wish { stat: "MAG_PHB_ofPower_Pearl_Amulet", who: SHADOWHEART, slot: 11, act: 1, rank: 2, worth: 45, trader: "1f9937ef-9207-4db6-a833-e4083d571f53", name: "Pearl of Power Amulet" },
    Wish { stat: "MAG_Healer_TempHPOnHeal_Boots", who: SHADOWHEART, slot: 9, act: 1, rank: 2, worth: 72, trader: "3c9f9d17-835c-46bf-929d-240e3b4adb55", name: "Boots of Aid and Comfort" },
    Wish { stat: "WPN_Greatsword_1", who: LAEZEL, slot: 3, act: 1, rank: 2, worth: 83, trader: "3c9f9d17-835c-46bf-929d-240e3b4adb55", name: "Greatsword +1" },
    Wish { stat: "MAG_PHB_PeriaptofWoundClosure_Amulet", who: KARLACH, slot: 11, act: 1, rank: 2, worth: 126, trader: "5f4048ba-72ef-43c2-9528-1c9a12f3f82f", name: "Periapt of Wound Closure" },
    Wish { stat: "MAG_CQCaster_CloseRangedSpellMastery_Gloves", who: WYLL, slot: 10, act: 1, rank: 2, worth: 240, trader: "ffb0ec61-5739-4b34-8d27-e61b1f4500ad", name: "Daredevil Gloves" },
    Wish { stat: "MAG_BG_OfDexterity_Gloves", who: KARLACH, slot: 10, act: 1, rank: 2, worth: 292, trader: "ffb0ec61-5739-4b34-8d27-e61b1f4500ad", name: "Gloves of Dexterity" },
    Wish { stat: "MAG_LowHP_IncreaseDamage_Greataxe", who: KARLACH, slot: 3, act: 1, rank: 2, worth: 384, trader: "646936f3-8d8d-484e-9361-cd1ed484c615", name: "Blooded Greataxe" },
    Wish { stat: "UND_SocietyOfBrilliance_DarkvisionRing", who: WYLL, slot: 7, act: 1, rank: 3, worth: 42, trader: "db424bf6-81ad-463d-8974-f73f1df5af09", name: "Sunwalker's Gift" },
    Wish { stat: "UND_SocietyOfBrilliance_PullingRing", who: SHADOWHEART, slot: 7, act: 1, rank: 3, worth: 42, trader: "1f9937ef-9207-4db6-a833-e4083d571f53", name: "Ring of Salving" },
    Wish { stat: "MAG_Hunting_Shortbow", who: SHADOWHEART, slot: 5, act: 1, rank: 3, worth: 64, trader: "e2ad06ec-8034-479a-9f69-b86faea6dc79", name: "Hunting Shortbow" },
    Wish { stat: "UNI_DoomHammer", who: KARLACH, slot: 3, act: 1, rank: 3, worth: 64, trader: "3c9f9d17-835c-46bf-929d-240e3b4adb55", name: "Doom Hammer" },
    Wish { stat: "MAG_OfAwareness_Bow", who: WYLL, slot: 5, act: 1, rank: 3, worth: 64, trader: "646936f3-8d8d-484e-9361-cd1ed484c615", name: "Bow of Awareness" },
    Wish { stat: "WPN_Longbow_1", who: LAEZEL, slot: 5, act: 1, rank: 3, worth: 67, trader: "3c9f9d17-835c-46bf-929d-240e3b4adb55", name: "Longbow +1" },
    Wish { stat: "MAG_Healer_HPRestoration_Amulet", who: SHADOWHEART, slot: 11, act: 1, rank: 3, worth: 164, trader: "2b537d2a-14c8-43b3-ab71-d537c925a2a7", name: "Amulet of Restoration" },
    Wish { stat: "MAG_TerrainWalkers_Boots", who: LAEZEL, slot: 9, act: 1, rank: 3, worth: 192, trader: "db424bf6-81ad-463d-8974-f73f1df5af09", name: "Boots of Genial Striding" },
    Wish { stat: "MAG_Gish_TempHPWhileConcentrating_Boots", who: WYLL, slot: 9, act: 1, rank: 3, worth: 240, trader: "ffb0ec61-5739-4b34-8d27-e61b1f4500ad", name: "Vital Conduit Boots" },
    Wish { stat: "ARM_CircletOfBlasting", who: WYLL, slot: 0, act: 1, rank: 3, worth: 300, trader: "db424bf6-81ad-463d-8974-f73f1df5af09", name: "Circlet of Blasting" },
    Wish { stat: "MAG_Colossal_Greatsword", who: LAEZEL, slot: 3, act: 1, rank: 3, worth: 384, trader: "473ae3b0-d8e9-428d-9129-bbffe449b8ec", name: "Jorgoral's Greatsword" },
    Wish { stat: "UNI_ARM_OfArchery_Gloves", who: ASTARION, slot: 10, act: 1, rank: 2, worth: 58, trader: "3c9f9d17-835c-46bf-929d-240e3b4adb55", name: "Gloves of Archery" },
    Wish { stat: "MAG_Duergar_Sword_KingsKnife", who: ASTARION, slot: 3, act: 1, rank: 2, worth: 480, trader: "ffb0ec61-5739-4b34-8d27-e61b1f4500ad", name: "Knife of the Undermountain King" },
    // Act 2.
    Wish { stat: "MAG_PHB_CloakOfProtection_Cloak", who: SHADOWHEART, slot: 2, act: 2, rank: 1, worth: 202, trader: "f769815c-d437-4a45-9ae4-aebd53ec8f7c", name: "Cloak of Protection" },
    // (A die of an element and a point to hit on every blow for the day: `upkeep::day`. Its trader is gone once Moonrise is stormed.)
    Wish { stat: "MAG_BG_DragonsBreath_Glaive", who: LAEZEL, slot: 3, act: 2, rank: 1, worth: 960, trader: "646936f3-8d8d-484e-9361-cd1ed484c615", name: "Drakethroat Glaive" },
    // (Three bolts that never miss, once between short rests.)
    Wish { stat: "MAG_MagicMissile_HandCrossbow", who: ASTARION, slot: 5, act: 2, rank: 2, worth: 307, trader: "646936f3-8d8d-484e-9361-cd1ed484c615", name: "Ne'er Misser" },
    Wish { stat: "MAG_PHB_OfLifestealing_Shortsword", who: ASTARION, slot: 3, act: 2, rank: 1, worth: 480, trader: "e2ad06ec-8034-479a-9f69-b86faea6dc79", name: "Sword of Life Stealing" },
    Wish { stat: "MAG_PoR_OfVigilance_Halberd", who: LAEZEL, slot: 3, act: 2, rank: 2, worth: 960, trader: "8cb1cace-ef98-4387-8b76-2e8efc5cfe89", name: "Halberd of Vigilance" },
    Wish { stat: "MAG_BarbMonk_Cloth_Hat_A_1_Late", who: SHADOWHEART, slot: 0, act: 2, rank: 2, worth: 72, trader: "8cb1cace-ef98-4387-8b76-2e8efc5cfe89", name: "Fistbreaker Helm" },
    // (Clothes: with the Gloves of Dexterity on, no hide protects a barbarian as well, and her blows gain with every turn of her rage.)
    Wish { stat: "MAG_Barbarian_Magic_Armor_1", who: KARLACH, slot: 1, act: 2, rank: 2, worth: 800, trader: "8cb1cace-ef98-4387-8b76-2e8efc5cfe89", name: "Enraging Heart Garb" },
    Wish { stat: "MAG_Evasive_Shoes", who: WYLL, slot: 9, act: 2, rank: 2, worth: 96, trader: "e1fda08b-45d4-41db-84b5-20e9931ba5af", name: "Evasive Shoes" },
    Wish { stat: "MAG_PHB_OfFreeAction_Ring", who: LAEZEL, slot: 7, act: 2, rank: 2, worth: 156, trader: "511c9413-25fe-449c-a81d-4b09bc20745a", name: "Ring of Free Action" },
    Wish { stat: "MAG_BG_Harmonium_Halberd", who: KARLACH, slot: 3, act: 2, rank: 2, worth: 384, trader: "e2ad06ec-8034-479a-9f69-b86faea6dc79", name: "Harmonium Halberd" },
    Wish { stat: "MAG_BG_Darkfire_Shortbow", who: WYLL, slot: 5, act: 2, rank: 2, worth: 480, trader: "e2ad06ec-8034-479a-9f69-b86faea6dc79", name: "Darkfire Shortbow" },
    Wish { stat: "MAG_BG_OfDevotion_Shield", who: SHADOWHEART, slot: 4, act: 2, rank: 2, worth: 562, trader: "f769815c-d437-4a45-9ae4-aebd53ec8f7c", name: "Shield of Devotion" },
    Wish { stat: "MAG_Harpers_RingOfAttraction", who: WYLL, slot: 7, act: 2, rank: 3, worth: 42, trader: "6e45a00b-bad2-40bb-9403-147b9e92d976", name: "Ring of Geniality" },
    Wish {
        stat: "MAG_Fighter_ActionSurge_AttackBonus_Gloves",
        who: LAEZEL,
        slot: 10,
        act: 2,
        rank: 3,
        worth: 300,
        trader: "8cb1cace-ef98-4387-8b76-2e8efc5cfe89",
        name: "Gauntlets of Surging Accuracy",
    },
    Wish { stat: "MAG_PHB_Defender_Greataxe", who: KARLACH, slot: 3, act: 2, rank: 3, worth: 384, trader: "f769815c-d437-4a45-9ae4-aebd53ec8f7c", name: "Defender Greataxe" },
    Wish { stat: "MAG_PHB_Sentinel_Shield", who: WYLL, slot: 4, act: 2, rank: 3, worth: 562, trader: "8cb1cace-ef98-4387-8b76-2e8efc5cfe89", name: "Sentinel Shield" },
    Wish { stat: "MAG_RiskyAttack_Ring", who: ASTARION, slot: 7, act: 2, rank: 2, worth: 192, trader: "511c9413-25fe-449c-a81d-4b09bc20745a", name: "Risky Ring" },
    Wish { stat: "MAG_Shadow_FogOfCloudDisengage_Cloak", who: ASTARION, slot: 2, act: 2, rank: 3, worth: 72, trader: "e1fda08b-45d4-41db-84b5-20e9931ba5af", name: "Cloak of Cunning Brume" },
    // Act 3.
    Wish { stat: "MAG_Stalker_Gloves", who: ASTARION, slot: 10, act: 3, rank: 2, worth: 156, trader: "b0caa965-537c-4d10-a672-4943825b73ea", name: "Stalker Gloves" },
    Wish { stat: "MAG_DeadShot_Longbow", who: ASTARION, slot: 5, act: 3, rank: 1, worth: 768, trader: "3c4ebba4-d2ba-4f07-98ed-bc523845ce3b", name: "The Dead Shot" },
    Wish { stat: "MAG_Critical_HidingCritical_Cloak", who: ASTARION, slot: 2, act: 3, rank: 2, worth: 360, trader: "3352a47c-4259-464d-8047-65bc8a2adff9", name: "Shade-Slayer Cloak" },
    Wish { stat: "MAG_PHB_CloakOfDisplacement_Cloak", who: LAEZEL, slot: 2, act: 3, rank: 1, worth: 192, trader: "3570c049-effb-4839-aaae-c628b5d01456", name: "Cloak of Displacement" },
    Wish { stat: "MAG_Warlock_Quickened_Gloves", who: WYLL, slot: 10, act: 3, rank: 1, worth: 292, trader: "7929fdf5-73f4-43e4-9375-13c965685af2", name: "Quickspell Gloves" },
    Wish { stat: "MAG_EndGameCaster_Cloak", who: WYLL, slot: 2, act: 3, rank: 1, worth: 292, trader: "299a1c00-ff53-415e-ad8e-9bcbbae55597", name: "Cloak of The Weave" },
    Wish { stat: "MAG_GleamingSorcery_Hat", who: WYLL, slot: 0, act: 3, rank: 1, worth: 405, trader: "7929fdf5-73f4-43e4-9375-13c965685af2", name: "Birthright" },
    Wish { stat: "MAG_BG_OfTheMasters_Legacy_Gauntlet", who: KARLACH, slot: 10, act: 3, rank: 1, worth: 562, trader: "e2ad06ec-8034-479a-9f69-b86faea6dc79", name: "Legacy of the Masters" },
    Wish { stat: "MAG_OfWarMaster_Gloves", who: LAEZEL, slot: 10, act: 3, rank: 1, worth: 1600, trader: "3570c049-effb-4839-aaae-c628b5d01456", name: "Gauntlets of the Warmaster" },
    Wish { stat: "MAG_Hat_Barbarian_Hide", who: KARLACH, slot: 0, act: 3, rank: 2, worth: 225, trader: "3570c049-effb-4839-aaae-c628b5d01456", name: "Horns of the Berserker" },
    Wish { stat: "MAG_PHB_OfRegeneration_Ring", who: KARLACH, slot: 7, act: 3, rank: 2, worth: 360, trader: "7929fdf5-73f4-43e4-9375-13c965685af2", name: "Ring of Regeneration" },
    Wish { stat: "MAG_OfRevivify_Gloves", who: SHADOWHEART, slot: 10, act: 3, rank: 2, worth: 562, trader: "32ec6ad3-c085-4fc5-943b-e2e3a05d9f2b", name: "The Reviving Hands" },
    Wish { stat: "MAG_EndGame_Metal_Boots", who: LAEZEL, slot: 9, act: 3, rank: 2, worth: 1280, trader: "e2ad06ec-8034-479a-9f69-b86faea6dc79", name: "Boots of Persistence" },
    Wish { stat: "MAG_Barbarian_BoneSpike_Armor", who: KARLACH, slot: 1, act: 3, rank: 2, worth: 1600, trader: "b0caa965-537c-4d10-a672-4943825b73ea", name: "Bonespike Garb" },
    Wish { stat: "MAG_EndGame_HalfPlate", who: SHADOWHEART, slot: 1, act: 3, rank: 3, worth: 2880, trader: "dc7d1866-a206-4029-81a4-ad18ffbcf3ea", name: "Armour of Agility" },
    // (Until Raphael's own is had.)
    Wish { stat: "MAG_EndGame_Plate_Armor", who: LAEZEL, slot: 1, act: 3, rank: 3, worth: 6400, trader: "e2ad06ec-8034-479a-9f69-b86faea6dc79", name: "Armour of Persistence" },
    Wish { stat: "MAG_EndGameCaster_Hood", who: WYLL, slot: 0, act: 3, rank: 2, worth: 1440, trader: "b003409c-364f-4065-94bf-7436001d890e", name: "Hood of the Weave" },
    Wish { stat: "MAG_Barbarian_BoneSpike_Helmet", who: KARLACH, slot: 0, act: 3, rank: 3, worth: 450, trader: "f4039bb7-7456-4c35-a45a-20aa2f23ccf5", name: "Bonespike Helmet" },
    Wish { stat: "MAG_Warlock_Twinned_Gloves", who: WYLL, slot: 10, act: 3, rank: 3, worth: 450, trader: "299a1c00-ff53-415e-ad8e-9bcbbae55597", name: "Gemini Gloves" },
    Wish { stat: "MAG_WYR_Hellrider_Longbow", who: LAEZEL, slot: 5, act: 3, rank: 3, worth: 768, trader: "b2cf2efe-ec06-48cd-8fb7-ad596d61164f", name: "Hellrider Longbow" },
    Wish { stat: "MAG_RadiantLight_Morningstar", who: SHADOWHEART, slot: 3, act: 3, rank: 3, worth: 768, trader: "32ec6ad3-c085-4fc5-943b-e2e3a05d9f2b", name: "The Sacred Star" },
];

/// The wish for the thing of this entry in the game's stats, where there is one.
pub(crate) fn wish(stat: &str) -> Option<&'static Wish> {
    WISHES.iter().find(|w| w.stat == stat)
}

/// What serves nobody but a warlock of those wished for for Wyll: a hat that makes its wearer the more winning, by which no wizard casts.
const HIS_ALONE: [&str; 1] = ["MAG_GleamingSorcery_Hat"];

/// Whom of `party` a thing wished for for `who` is for: them, or Gale in Wyll's place where the one is of it and the other is not. (The staves, gloves and cloaks of one who casts were wished for
/// for Wyll by name, whose campaign it was as the list was made: in the campaigns without him Gale, who casts as he does, had none of them bought, 2026-12-28.)
fn stands_for(stat: &str, who: &'static str, party: &[String]) -> &'static str {
    let there = |c: &str| party.iter().any(|member| same(member, c));
    if same(who, WYLL) && !there(WYLL) && there(GALE) && !HIS_ALONE.contains(&stat) {
        GALE
    } else {
        who
    }
}

/// Whether what `wish` tells of is wished for for `member` of `party`.
pub(crate) fn wished_for(wish: &Wish, member: &str, party: &[String]) -> bool {
    same(stands_for(wish.stat, wish.who, party), member)
}

/// What a wished thing is worth to the one it is for, beside what else the party wears (see `gear::worth`: a rare thing with a boost
/// or two comes to two or three points): more the later in the story it is sold, and the more it is wanted.
pub(crate) fn points(wish: &Wish) -> f64 {
    2.5 + f64::from(wish.act) + 0.5 * f64::from(3 - wish.rank.min(3))
}

/// What the party comes by on its way that does more for one of it than its numbers tell: its entry in the game's stats, whom it is for, and what it is worth to them. A thing listed more than
/// once is for the first of those who is of the party. ("Make sure all the best gears are coded out on how to get and equip and use it all", the user, 2026-12-30: a dozen of these belonged to one
/// member alone, and to nobody by name in a campaign without them.)
const FOUND: [(&str, &str, f64); 32] = [
    // (The Blood of Lathander: a beam of 6d8 a day, its bearer raised once a day, and a light that blinds the undead of the second act.)
    ("CRE_BloodOfLathander", SHADOWHEART, 6.5),
    // (Killer's Sweetheart: a kill makes the next blow a critical one, once a rest; with a greatsword the most.)
    ("MAG_Critical_CriticalExecution_Ring", LAEZEL, 6.0),
    ("MAG_Critical_CriticalExecution_Ring", KARLACH, 6.0),
    // What a thankful one lets the party choose from: Counsellor Florrick's staff, charged by every ray that hits, ...
    ("MAG_ChargedLightning_Quarterstaff", WYLL, 5.5),
    ("MAG_ChargedLightning_Quarterstaff", GALE, 5.0),
    // ... and Alfira's robe, their charisma on every ray of a cantrip. (Armour: a point here is a third of one of its class.)
    ("MAG_CharismaCaster_Robe", WYLL, 12.0),
    // (The rapier of Wyll's own patron: a point on his spells, and a cambion called up for the day.)
    ("ORI_Wyll_Infernal_Rapier", WYLL, 7.0),
    // The last act's, off those the party beats (bg3.wiki, "Legendary items"): Ansur's greatsword, that adds its bearer's strength to every blow twice; ...
    ("MAG_Giantslayer_Greatsword", LAEZEL, 9.0),
    ("MAG_Giantslayer_Greatsword", KARLACH, 9.0),
    // ... the githyanki's own, a die of the mind on every blow of one of them; ...
    ("MAG_GreaterSilver_Greatsword", LAEZEL, 7.5),
    // ... Raphael's armour, worn by anybody; ...
    ("MAG_Infernal_Plate_Armor", LAEZEL, 9.0),
    ("MAG_Infernal_Plate_Armor", SHADOWHEART, 9.0),
    // ... his gloves, a point to hit and a die of fire on every blow, the more the more blows there are; ...
    ("MAG_Infernal_Metal_Gloves", ASTARION, 9.0),
    ("MAG_Infernal_Metal_Gloves", KARLACH, 9.0),
    // ... the gauntlets of the House of Hope, a strength of 23; ...
    ("UNI_ARM_OfGiantHillStrength_Gloves", LAEZEL, 7.0),
    ("UNI_ARM_OfGiantHillStrength_Gloves", KARLACH, 7.0),
    // ... Sarevok's helmet, whose wearer strikes true more often and fears nothing; ...
    ("UNI_ARM_Sarevok_Horned_Helmet", LAEZEL, 7.0),
    ("UNI_ARM_Sarevok_Horned_Helmet", KARLACH, 7.0),
    // ... Viconia's shield, that throws spells back; ...
    ("MAG_TheBulwark_Shield", SHADOWHEART, 9.0),
    // ... the devout's amulet, two points on every spell nobody of Shar's house withstands; ...
    ("MAG_OfTheDevout_Amulet", SHADOWHEART, 8.0),
    // ... the amulet of the House of Hope, a constitution of 23: her life and, unarmoured, her armour; ...
    ("MAG_ofGreaterHealth_Amulet", KARLACH, 8.0),
    ("MAG_ofGreaterHealth_Amulet", LAEZEL, 6.5),
    // ... Balduran's helmet, whose wearer heals every turn and is neither stunned nor struck critically; ...
    ("MAG_WYRM_OfBalduran_Helmet", KARLACH, 7.5),
    ("MAG_WYRM_OfBalduran_Helmet", SHADOWHEART, 7.5),
    // ... Cazador's dagger, stronger with each kill; ...
    ("UNI_Cazador_RitualDagger", ASTARION, 8.5),
    // ... Orin's dagger, whose victims take every thrust twice over, her shortsword for the other hand, and the mask that sees every blow come; ...
    ("MAG_WYR_Orin_Bhaalist_Dagger", ASTARION, 8.7),
    ("MAG_TheCrimson_Shortsword", ASTARION, 8.0),
    ("MAG_Monk_SoulPerception_Hat", ASTARION, 6.0),
    // ... the dagger of Dolor, the murderer, ...
    ("MAG_Vicious_Dagger", ASTARION, 4.5),
    // ... the rapier Lora gives for her daughter (it wants the other hand empty: good till there are two blades to hold), ...
    ("MAG_TheDueller_Rapier", ASTARION, 4.5),
    // ... and the bow the Steel Watch's Titan guards: it hastens its archer once a day.
    ("MAG_TheVictory_Longbow", ASTARION, 8.0),
    ("MAG_TheVictory_Longbow", LAEZEL, 8.0),
];

/// Whom of `party` the thing of this entry is meant for, and what it is worth to them: None where it is on no list, or the one it is
/// for is not of the party (it is anybody's then, for what its numbers tell).
pub(crate) fn meant(stat: &str, party: &[String]) -> Option<(&'static str, f64)> {
    let there = |who: &str| party.iter().any(|member| same(member, who));
    let found = FOUND.iter().find(|(name, who, _)| *name == stat && there(who)).map(|&(_, who, worth)| (who, worth));
    found.or_else(|| wish(stat).map(|wish| (stands_for(stat, wish.who, party), points(wish))).filter(|(who, _)| there(who)))
}

/// The act a land of the game is of.
fn act(land: &str) -> u8 {
    match land.get(..3) {
        Some("SCL") => 2,
        Some("BGO" | "CTY" | "IRN" | "END") => 3,
        _ => 1,
    }
}

/// Whether something is wished for by name, and wanted, for `member`'s `slot` in the act of this `land`: nothing else is bought for the
/// place then (a staff bought for its numbers at the first trader, 2026-12-18, and the one wished for two traders on).
pub(crate) fn spoken_for(land: &str, member: &str, slot: i64, party: &[String]) -> bool {
    ![BODY, RING].contains(&slot) && WISHES.iter().any(|w| w.act == act(land) && w.rank <= 2 && w.slot == slot && wished_for(w, member, party))
}

/// What the things wanted most that `traders` sell in the act of this `land`, for those of `party`, are worth together in gold: what is kept for them while
/// anything else is bought on the way to those traders.
pub(crate) fn ahead(land: &str, traders: &[&str], party: &[String]) -> i64 {
    let sold = |w: &Wish| w.act == act(land) && traders.iter().any(|trader| trader.ends_with(w.trader));
    WISHES.iter().filter(|w| w.rank == 1 && sold(w) && party.iter().any(|member| wished_for(w, member, party))).map(|w| w.worth).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_wish_is_one_thing_for_one_of_the_party() {
        for (i, w) in WISHES.iter().enumerate() {
            assert!(WISHES[..i].iter().all(|other| other.stat != w.stat), "{} is wished for twice", w.name);
            assert!((1..=3).contains(&w.act) && (1..=3).contains(&w.rank), "{}", w.name);
            assert!([WYLL, SHADOWHEART, LAEZEL, KARLACH, ASTARION].contains(&w.who), "{}", w.name);
        }
    }

    #[test]
    fn a_wished_thing_is_its_owners_while_the_owner_is_there() {
        let party = vec![WYLL.to_string(), SHADOWHEART.to_string()];
        assert_eq!(meant("UNI_MassHealRing", &party).map(|(who, _)| who), Some(SHADOWHEART));
        assert_eq!(meant("MAG_Invisible_Pike", &party), None, "its fighter is not of the party");
        assert_eq!(meant("ARM_Plate_Body", &party), None, "on no list");
        assert_eq!(meant("CRE_BloodOfLathander", &party).map(|(who, _)| who), Some(SHADOWHEART), "found, not bought");
        assert_eq!(meant("MAG_Infernal_Plate_Armor", &party).map(|(who, _)| who), Some(SHADOWHEART), "the next in line where its first is away");
        assert_eq!(meant("MAG_TheCrimson_Shortsword", &party), None, "nobody's by name");
        let (ring, gloves) = (wish("UNI_MassHealRing").map(points), wish("MAG_Warlock_Quickened_Gloves").map(points));
        assert!(gloves > ring, "what the last act sells is worth more than the first's");
    }

    #[test]
    fn gold_is_kept_for_what_is_wanted_most_at_the_traders_ahead() {
        let party = vec![WYLL.to_string(), LAEZEL.to_string()];
        let dammon = "S_DEN_Weaponsmith_e2ad06ec-8034-479a-9f69-b86faea6dc79";
        assert_eq!(ahead("WLD_Main_A", &[dammon], &party), 54, "the shield of the first act");
        assert_eq!(ahead("CTY_Main_A", &[dammon], &party), 0, "what he sells Karlach in the last act is not this party's");
        assert_eq!(ahead("WLD_Main_A", &[], &party), 0);
        let spoken = |land: &str, member: &str, slot: i64| spoken_for(land, member, slot, &party);
        assert!(spoken("WLD_Main_A", WYLL, 3) && !spoken("WLD_Main_A", WYLL, 1), "a staff is wished for; no armour is");
        assert!(!spoken("WLD_Main_A", SHADOWHEART, 7), "a ring wished for leaves the other hand's");
        assert!(!spoken("SCL_Main_A", WYLL, 3) && spoken("CTY_Main_A", WYLL, 10));
    }

    #[test]
    fn gale_has_what_a_caster_wishes_for_where_wyll_is_not() {
        let without = vec![SHADOWHEART.to_string(), LAEZEL.to_string(), GALE.to_string(), KARLACH.to_string()];
        let mut both = without.clone();
        both.push(WYLL.to_string());
        let of = |stat: &str, party: &[String]| meant(stat, party).map(|(who, _)| who);
        assert_eq!((of("MAG_EndGameCaster_Cloak", &without), of("MAG_EndGameCaster_Cloak", &both)), (Some(GALE), Some(WYLL)));
        assert_eq!(of("MAG_GleamingSorcery_Hat", &without), None, "it makes a warlock's spells the better, no wizard's");
        assert!(spoken_for("WLD_Main_A", GALE, 3, &without) && !spoken_for("WLD_Main_A", GALE, 3, &both));
    }
}
