//! The small quests of the third act nobody else's line has: the cook's rats, Balduran's sword, Mystic Carrion, the clown's pieces, the
//! newborn in the windmill, Ffion, the toys.

use super::super::{plain, Done, Goal, Objective};

/// The Elfsong's cook, whose cellar had the rats (he is called Reevor by his talk: LOW_Elfsong_Reevor).
const ROVEER: &str = "S_LOW_Elfsong_Roveer_3e5b30c3-ae3a-48b6-9394-11adde54ad57";
/// Set when he paid for the rats.
const RATS_PAID: &str = "LOW_Elfsong_State_CellarRats_ReceivedReward_821a1d4c-1042-88af-e2b9-3490f55e8889";
/// The sword the Emperor wore as Balduran, in the hideout behind the Elfsong's wine cask (Act3b_LOW_ElfsongTavern.txt): taking it ends the
/// quest of the hideout.
const BALDURAN_SWORD: &str = "S_LOW_Elfsong_EmperorSword_5e46d5b5-0a24-4e01-adc9-96914091cdbe";
/// The Counting House's head banker, Rakath Glitterbeard, in his office.
const RAKATH: &str = "S_LOW_CountingHouse_HeadBanker_f56697d0-7318-488c-852c-7c43ecdfde57";
/// Set when he was talked down to half of it.
const RAKATH_HALVED: &str = "LOW_CountingHouse_State_SuccessfullyBargainedWithRakath_b3d83f9e-51e9-4546-82bb-8ffaacb8f322";
/// Set when he has his gold back.
const RAKATH_PAID: &str = "LOW_CountingHouse_State_ReturnedGoldToRakath_51f7eda8-3170-43d9-9ecf-eabea3a31f2d";
/// Mystic Carrion's letter by Bruc and Pishe's, which has the password in it.
const CARRION_LETTER: &str = "S_LOW_PhilgravesMansion_LetterFatherCarrion_003_6e985e7d-017c-45af-b197-255a6763d940";
/// Set when one of his letters was read.
const CARRION_WORD: &str = "LOW_OskarsBeloved_State_ReadLetter_ee3f0fae-416f-4511-a2e6-30e79685f730";
/// The wall of his house that is a door.
const CARRION_DOOR: &str = "S_LOW_StreetDoor_8f8f545c-5718-47a1-9c3a-f23d10b4e5ab";
/// Set when the word opened it.
const CARRION_OPEN: &str = "LOW_PhilgravesMansion_Event_OpenMagicDoor_020ec7ce-3094-4f4d-bebe-51d298a10128";
/// Mystic Carrion, a mummy lord.
const CARRION: &str = "S_LOW_FatherCarrion_b003409c-364f-4065-94bf-7436001d890e";
/// Set when he was beaten, if only until dawn.
const CARRION_BEATEN: &str = "LOW_FatherCarrion_State_HasBeenKilled_34a30ab8-c0e4-44a1-b2b4-31a5cc65bcea";
/// Set when he is dead for good.
const CARRION_DEAD: &str = "LOW_FatherCarrion_State_IsFullyDead_683c08ad-358d-400f-8dc8-c1a93f31dcac";
/// The drawings in his workshop that tell where his jars are.
const CARRION_DRAWINGS: &str = "S_LOW_CarrionJarDiagrams_c8a2228a-adff-4fcd-b60a-81f81c033e2f";
/// Set when they were read.
const CARRION_DRAWN: &str = "LOW_PhilgravesMansion_State_JarsInBodiesDiscovered_3b3d84a4-7b4f-4c9b-a669-95ba915a603d";
/// Thrumbo, hidden in a wardrobe of the house on the strand.
const THRUMBO: &str = "S_LOW_Thrumbo_c20c1d4e-eea9-473b-b26e-abe5973ba0eb";
/// Set while the heart is in him.
const THRUMBO_HEART: &str = "LOW_PhilgravesMansion_State_HeartInThrumbosInventory_46beba15-84e7-47ac-bc46-922cf0345b1a";
/// The jar with Carrion's heart.
const CARRION_HEART: &str = "S_LOW_UNI_CarrionJar_Heart_13d8bafe-6614-4ae8-be27-2e1e1d294492";
/// Set when it is broken.
const HEART_BROKEN: &str = "LOW_PhilgravesMansion_State_HeartIsDestroyed_fcf8164a-742d-4ef4-af61-3773d8891a44";
/// The Torch of Revocation, in the gilded chest behind him.
const REVOCATION: &str = "S_UNI_LOW_TorchOfRevocation_a042774f-ae71-4d19-9554-ba90cf34d046";
/// Set when the ringmaster paid for her clown.
const CLOWN_PAID: Done = Done::Flag("WYR_Circus_Ringmaster_State_Rewarded_7a42ebcf-255e-853b-bad6-30cf36746c10");
/// The clown's pelvis, by a murdered halfling in the empty lodging behind the Tabernacle.
const CLOWN_WAIST: &str = "S_WYR_Circus_ClownWaist_d5a69e93-7a9b-460d-b580-4e7cee01cfd3";
/// His arm, in the cellar of Peartree's house.
const CLOWN_ARM: &str = "S_WYR_Circus_ClownArm_6a4f25a0-c4af-4227-85b3-25635cae8f0d";
/// His foot, in the cellar of Rainforest's home.
const CLOWN_FOOT: &str = "S_WYR_Circus_ClownFoot_79b4649e-2c56-4494-b50f-6a6cf3642bb9";
/// His leg, in the cellar of Lavernica's home.
const CLOWN_LEG: &str = "S_WYR_Circus_ClownLeg_4cf94219-541b-4fd7-95b4-7e2a0dad47ab";
/// His head, on one of the hanged by Bhaal's temple.
const CLOWN_HEAD: &str = "S_WYR_Circus_ClownHead_3f6d0022-b6ea-4867-8b17-e02994c779b6";
/// His hand, which the circus's shopkeeper calls his special one.
const CLOWN_HAND: &str = "S_WYR_Circus_DribblesBodyPart_Hand_dedf021f-478c-4a06-9150-f442e1cd2ecd";
/// His torso, in the caves under the Open Hand.
const CLOWN_TORSO: &str = "S_WYR_Circus_DribblesBodyPart_Torso_ffb44db4-4573-4ddd-89f9-24b790e0c838";
/// Popper, the kobold who keeps the circus's shop.
const POPPER: &str = "S_WYR_Circus_Merchant_60e4431d-dee5-4af4-a05e-65896ec64f2f";
/// The mind flayer that has just been born in the windmill's cellar.
const NEWBORN: &str = "S_WYR_Windmill_MF_2084666f-59fb-470f-bb68-4523cf881d17";
/// Set when it is dead.
const NEWBORN_DEAD: &str = "WYR_Windmill_State_MindflayerPermaDefeated_bff439da-9df0-4b19-9590-0679d80aa856";
/// The bed of the murderers' den in the flophouse, with a dead dwarf under it.
const KILLERS_BED: &str = "S_WYR_Flophouse_KillersBed_9e7a4562-f03e-4bf3-8835-4a9ab7276d1d";
/// Set when she was found: Ffion, the Caress's Stern Librarian.
const FFION_FOUND: &str = "WYR_Flophouse_State_FoundMother_db3f08a3-0365-498f-a12d-6d39feb6e1aa";
/// Mamzell Amira of Sharess' Caress.
const MAMZELL: &str = "S_WYR_SharessCaress_Mamzell_fff7fecf-d6c0-478d-92fb-3aa854298cd2";
/// Set when she knows.
const FFION_TOLD: &str = "WYR_Mamzell_Knows_FfionnDead_aa6c9b49-5d59-4143-9660-6ce4fd879d8e";
/// The letter in the cellar of Arfur's house that tells who has a hold on him.
const ARFUR_LETTER: &str = "S_WYR_MerchantsHouse_BlackmailLetter_de06faf4-6d56-426b-abbc-e64f86de3951";
/// Set when it was read.
const ARFUR_SECRET: &str = "WYR_MerchantsHouse_Knows_SecretInBasement_8f53ab96-0dff-ec9e-d9e8-30620e8733d3";
/// The crate of toys in the refugees' barn; it is trapped.
const TOYS: &str = "S_WYR_RefugeeCamp_ToysCrate_94a76661-93eb-4f7f-9e33-bcd987cb72e3";
/// Set when the trap in them was seen.
const TOYS_FOUND: &str = "WYR_RefugeeCamp_State_FoundTrappedToys_c132806f-00ab-955d-9338-348663af1712";
/// Set when they blew up.
const TOYS_BLOWN: &str = "WYR_RefugeeCamp_State_ToysExploded_2994074b-ac48-4702-a750-b56e69e940e0";
/// Arfur Gregorio.
const ARFUR: &str = "S_WYR_MerchantsHouse_Merchant_b2a50d09-709a-483c-9818-acebcff2b977";
/// Set when he told of it.
const ARFUR_CONFESSED: &str = "WYR_MerchantsHouse_State_MerchantConfessed_b9c702f4-ed9c-4fe5-0250-8bd96d21a044";
/// Set when the party knows the word for Felogyr's upper floors.
const FELOGYR_WORD: &str = "LOW_FireworksHouse_Knows_Password_dcf4bb90-caf1-079f-d9bb-c51c3463b79e";
/// The one at the counter of Felogyr's Fireworks, Avery Sonshal.
const AVERY: &str = "S_LOW_FireworksHouse_AverySonshal_21359690-36ec-43d3-bfed-98c24f523fc7";
/// Set when the word was given.
const FELOGYR_LET_IN: &str = "LOW_FireworksHouse_Event_UsedPassword_a1db6ba2-5535-4c96-aa27-b7736625fa6c";
/// The order for explosives on the top floor, with Gortash's name on it.
const FELOGYR_ORDER: &str = "S_LOW_FireworksHouse_IronThroneExplosives_91807efb-a734-4e10-9020-3eef1f938dc5";
/// Set when it was read.
const GORTASH_BEHIND: &str = "LOW_FireworksHouse_Knows_GortashBehind_2aece2e5-2a24-4e5b-a67f-670fb4173c76";

/// In the Lower City, before Gortash.
pub(in crate::play::story::walkthrough) const CITY: &[Objective] = &[
    // LOW_Elfsong_Reevor: the rats are dead already (RatsKilledGlobal); he was never spoken to. (Live: alive, in his kitchen.)
    Objective {
        optional: true,
        prefer: &["good news, chef", "i already killed the rats", "it would be my pleasure"],
        avoid: &["keep your paltry reward", "i don't eat rats", "never kill an innocent"],
        ..plain("tell the Elfsong's cook that his rats are dead", "CTY_Main_A", Goal::Talk(ROVEER), Done::Either(&Done::Flag(RATS_PAID), &Done::Dead(ROVEER)))
    },
    // (Live: it still lies there, the githyanki are dead. A good finesse weapon, too.)
    Objective { optional: true, ..plain("take Balduran's old sword from the Emperor's hideout", "CTY_Main_A", Goal::Take(BALDURAN_SWORD), Done::Held(BALDURAN_SWORD)) },
    // LOW_CountingHouse_HeadBanker: he wants 10,000 gold, or 5,000 after a roll (persuasion or intimidation 20) that pleases Astarion, Gale,
    // Karlach, Minsc, Halsin and Jaheira; he pays with a vault's key. The gold the Stone Lord took was found (RetrievedStolenGold), and went
    // vain; and the last stock before the brain is worth more than his key. LAST of the group.
    Objective {
        optional: true,
        guided: true,
        prefer: &["here's the coin", "a lot of people will suffer", "the guild ought to swallow some"],
        avoid: &["keeping it for myself", "i don't care about the coin", "tell nine-fingers about your failure"],
        ..plain("bring Rakath his gold back", "CTY_Main_A", Goal::Talk(RAKATH), Done::Either(&Done::Flag(RAKATH_PAID), &Done::Dead(RAKATH)))
    },
];

/// Mystic Carrion's end, his servant spared.
pub(in crate::play::story::walkthrough) const CARRION_LINE: &[Objective] = &[
    Objective { optional: true, ..plain("read Mystic Carrion's letter", "CTY_Main_A", Goal::UseOnce(CARRION_LETTER), Done::Flag(CARRION_WORD)) },
    Objective {
        optional: true,
        prefer: &["secreta mortuorum"],
        avoid: &["hello? anybody there", "long live gortash", "praise the absolute", "butter knife"],
        ..plain("give Mystic Carrion's door its word", "CTY_Main_A", Goal::Use(CARRION_DOOR), Done::Either(&Done::Flag(CARRION_OPEN), &Done::Either(&Done::Opened(CARRION_DOOR), &Done::Flag(CARRION_BEATEN))))
    },
    // (Level 12, 143 hit points; necrotic and poison do nothing to them, fire hurts the mummies. Best fought in the doorway.)
    Objective {
        optional: true,
        rested: true,
        prefer: &["cleanse your stain", "your carcass i'm interested in", "put you back in the grave"],
        avoid: &["you've got a deal", "hand over", "i'll bring you thrumbo", "necromancy of thay"],
        focus: &[CARRION],
        ..plain("put Mystic Carrion in his grave", "CTY_Main_A", Goal::Attack(CARRION), Done::Flag(CARRION_BEATEN))
    },
    // (Below the house, past the alarm door on the first floor, S_LOW_PhilgravesBasementGuardedDoor_717a919a-e1e0-4ca3-b2da-eac784afae00: its alarm
    // only wakes a household that is dead by then.) `sleepless`: no long rest from here to the broken jar.
    Objective {
        optional: true,
        sleepless: true,
        needs: Some(&Done::Flag(CARRION_BEATEN)),
        ..plain("read what Mystic Carrion drew of his jars", "CTY_Main_A", Goal::UseOnce(CARRION_DRAWINGS), Done::Either(&Done::Flag(CARRION_DRAWN), &Done::Flag(HEART_BROKEN)))
    },
    // LOW_PhilgravesMansion_Thrumbo: once the drawings were read he brings it up by himself.
    Objective {
        optional: true,
        sleepless: true,
        needs: Some(&Done::Flag(CARRION_DRAWN)),
        prefer: &["i know where carrion keeps his canopic jar", "i already found his lair", "i killed mystic carrion", "i'll help you. what can i do", "i killed carrion myself", "don't worry - i killed mystic carrion"],
        avoid: &["attack", "i'd rather just kill you", "will you die quietly", "offered a generous price", "you're the price he demanded", "bring you home", "not getting involved", "jar grants immortality"],
        ..plain("have Thrumbo bring up Carrion's heart", "CTY_Main_A", Goal::Talk(THRUMBO), Done::Either(&Done::Unset(THRUMBO_HEART), &Done::Either(&Done::Flag(HEART_BROKEN), &Done::Dead(THRUMBO))))
    },
    Objective {
        optional: true,
        sleepless: true,
        needs: Some(&Done::Unset(THRUMBO_HEART)),
        ..plain("break the jar with Carrion's heart", "CTY_Main_A", Goal::Attack(CARRION_HEART), Done::Either(&Done::Flag(HEART_BROKEN), &Done::Flag(CARRION_DEAD)))
    },
    Objective { optional: true, ..plain("take the Torch of Revocation from Carrion's chest", "CTY_Main_A", Goal::Take(REVOCATION), Done::Held(REVOCATION)) },
];

/// The clown's pieces.
pub(in crate::play::story::walkthrough) const CLOWN: &[Objective] = &[
    Objective { optional: true, ..plain("take Dribbles' pelvis from the empty lodging", "CTY_Main_A", Goal::Take(CLOWN_WAIST), Done::Either(&Done::Held(CLOWN_WAIST), &CLOWN_PAID)) },
    Objective { optional: true, ..plain("take Dribbles' arm from Peartree's cellar", "CTY_Main_A", Goal::Take(CLOWN_ARM), Done::Either(&Done::Held(CLOWN_ARM), &CLOWN_PAID)) },
    Objective { optional: true, ..plain("take Dribbles' foot from Rainforest's cellar", "CTY_Main_A", Goal::Take(CLOWN_FOOT), Done::Either(&Done::Held(CLOWN_FOOT), &CLOWN_PAID)) },
    Objective { optional: true, ..plain("take Dribbles' leg from Lavernica's cellar", "CTY_Main_A", Goal::Take(CLOWN_LEG), Done::Either(&Done::Held(CLOWN_LEG), &CLOWN_PAID)) },
    // (Six dead hang there on one chain, each over a blast mine: one goes for it, the others stay back.)
    Objective { optional: true, alone: true, ..plain("take Dribbles' head from the hanged by the temple", "CTY_Main_A", Goal::Take(CLOWN_HEAD), Done::Either(&Done::Held(CLOWN_HEAD), &CLOWN_PAID)) },
    // --- BGO_Main_A, after Gortash ---
    // WYR_Circus_Merchant: 10,000 gold, 100 once his bluff is called (deception 15), nothing once he is frightened (intimidation 15); both please
    // all ten companions. Never stolen: it is a crime.
    Objective {
        optional: true,
        prefer: &["i need that hand", "give it to me now, or i'll cut off your hands", "i can get a hand for much cheaper elsewhere", "you drive a hard bargain", "what's this about a 'hand'"],
        avoid: &["fine. here's your money", "keep the hand", "forget the hand"],
        ..plain("talk Popper out of Dribbles' hand", "BGO_Main_A", Goal::Talk(POPPER), Done::Either(&Done::Held(CLOWN_HAND), &Done::Either(&CLOWN_PAID, &Done::Dead(POPPER))))
    },
    // (The doppelgangers there are dead: AllShiftersDefeated.)
    Objective { optional: true, ..plain("take Dribbles' torso from under the Open Hand", "BGO_Main_A", Goal::Take(CLOWN_TORSO), Done::Either(&Done::Held(CLOWN_TORSO), &CLOWN_PAID)) },
    Objective {
        optional: true,
        needs: Some(&Done::Both(&Done::Held(CLOWN_TORSO), &Done::Both(&Done::Held(CLOWN_HAND), &Done::Both(&Done::Held(CLOWN_HEAD), &Done::Both(&Done::Held(CLOWN_LEG), &Done::Both(&Done::Held(CLOWN_ARM), &Done::Both(&Done::Held(CLOWN_FOOT), &Done::Held(CLOWN_WAIST)))))))),
        prefer: &["this is every part of dribbles", "it was a pleasure to meet you", "you wouldn't happen to be hiring"],
        avoid: &["dribbles is probably dead", "i'm expensive"],
        ..plain("bring the ringmaster all of her clown", "BGO_Main_A", Goal::Talk(RINGMASTER), CLOWN_PAID)
    },
];

/// In Rivington, after Gortash.
pub(in crate::play::story::walkthrough) const RIVINGTON: &[Objective] = &[
    // Act3_WYR_Windmill.txt: asleep it is an easy kill (surprised for two rounds), and the Emperor holds nothing against it. Fed, it hunts people
    // and shows up in the Lower City. The windmill's door is locked (15), its hatch is DOOR_GEN_Hatch_Wood_C_004_af638a20-e3b0-449d-aea4-42f9c44a0a3c.
    Objective {
        optional: true,
        prefer: &["attack the creature before it wakes up", "end its sorry existence", "attack!", "i will not let you feed"],
        avoid: &["wake the newborn", "i can fetch you a corpse", "offer the mind flayer", "i'll see what i can do", "eat"],
        ..plain("kill the newborn mind flayer in the windmill", "BGO_Main_A", Goal::Attack(NEWBORN), Done::Either(&Done::Flag(NEWBORN_DEAD), &Done::Dead(NEWBORN)))
    },
    // Act3_WYR_SerialKiller_Flophouse.txt: the bed in the den behind the secret door S_WYR_Flophouse_SecretDoor_4f29f629-5ab2-414c-a8a8-d64f1cde75b8 (the
    // flower key is in the pack) is broken, and she lies under it.
    Objective { optional: true, ..plain("look under the bed in the flophouse's den", "BGO_Main_A", Goal::Attack(KILLERS_BED), Done::Either(&Done::Flag(FFION_FOUND), &Done::Destroyed(KILLERS_BED))) },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(FFION_FOUND)),
        prefer: &["i found ffion's corpse", "in the flophouse lies a fresh-killed corpse", "a woman is dead, and you're concerned about money", "on to other matters"],
        avoid: &["you have drow escorts on hand"],
        ..plain("tell Mamzell what became of Ffion", "BGO_Main_A", Goal::Talk(MAMZELL), Done::Either(&Done::Flag(FFION_TOLD), &Done::Dead(MAMZELL)))
    },
];

/// The toys with smokepowder in them.
pub(in crate::play::story::walkthrough) const TOYS_LINE: &[Objective] = &[
    Objective { optional: true, unseen: &[ARFUR], ..plain("read the letter in Arfur's cellar", "BGO_Main_A", Goal::UseOnce(ARFUR_LETTER), Done::Flag(ARFUR_SECRET)) },
    // (Only looked at from close by: whoever opens or strikes it kills the refugees.)
    Objective { optional: true, undo: &[TOYS_BLOWN], ..plain("look at the toys in the refugees' barn", "BGO_Main_A", Goal::Reach(TOYS, 2.5), Done::Flag(TOYS_FOUND)) },
    Objective {
        optional: true,
        guided: true,
        needs: Some(&Done::Both(&Done::Flag(ARFUR_SECRET), &Done::Flag(TOYS_FOUND))),
        prefer: &["i found the explosive toy bears", "i've found the toys you donated", "keep your gold - i want answers", "tell me who 'they' are", "who's this 'they'", "sounds like you're in over your head", "i could just kill you, but i'm giving you a chance"],
        avoid: &["give me the gold", "then i have no use for you. die", "now you die", "no. you'll die here", "you're going to jail", "i'll need all your gold too"],
        ..plain("have Arfur tell who sent the toys", "BGO_Main_A", Goal::Talk(ARFUR), Done::Either(&Done::Flag(FELOGYR_WORD), &Done::Either(&Done::Flag(ARFUR_CONFESSED), &Done::Dead(ARFUR))))
    },
    // --- CTY_Main_A ---
    Objective {
        optional: true,
        needs: Some(&Done::Flag(FELOGYR_WORD)),
        prefer: &["uncle felogyr"],
        avoid: &["are you felogyr"],
        ..plain("give Felogyr's the word", "CTY_Main_A", Goal::Talk(AVERY), Done::Flag(FELOGYR_LET_IN))
    },
    Objective {
        optional: true,
        rested: true,
        needs: Some(&Done::Flag(FELOGYR_LET_IN)),
        focus: &["S_LOW_FireworksHouse_BaniteWizard"],
        ..plain("read the order on Felogyr's top floor", "CTY_Main_A", Goal::UseOnce(FELOGYR_ORDER), Done::Flag(GORTASH_BEHIND))
    },
];
