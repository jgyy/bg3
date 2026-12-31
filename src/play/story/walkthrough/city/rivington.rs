//! The quests of Rivington and Wyrm's Crossing, with the parts of them that lie over the bridge in the Lower City: the clown's pieces
//! (Act3_WYR_Circus.txt), the newborn in the windmill (Act3_WYR_Windmill.txt), Ffion (Act3_WYR_SerialKiller_Flophouse.txt), the toys with
//! smokepowder in them (Act3_WYR_MerchantsHouse.txt, Act3_WYR_BigBarn.txt, Act3b_LOW_FireworksHouse.txt) and the gnomes' two, which hang on
//! Wulbren Bongle having been brought out of Moonrise's prison (Act3_GLO_Ironhand_Journal.txt, Act3_WYR_South_GoldQuest.txt).

use super::super::act1::side::forge::{MONKS_AMULET, MONK_ASKED};
use super::super::allies::cellars::RAINFOREST_OPEN;
use super::super::{plain, Done, Goal, Objective, Quest, GALE};

/// The boat to the Morphic Pool, which closes the act.
const THE_BOAT: &str = "take the boat to the Morphic Pool";

/// The search for the postmaster's letters was promised him.
const LETTERS_PROMISED: &str = "WYR_Posthouse_State_PromisePostmasterToFindLetters_0a76dd26-b8c8-3cb7-994a-99de5d3df658";
/// Tara, Gale's tressym, on the posthouse's roof.
const TARA: &str = "S_GLO_Gale_Tressym_ada7ee81-829d-48c7-ba73-9c9ec191d236";
/// She has flown off.
const TARA_AWAY: &str = "WYR_Posthouse_Event_TressymFliesAway_ceb74fcd-4eea-645b-79a4-6c31cde125e1";
/// She has flown to the camp.
const TARA_IN_CAMP: &str = "WYR_Posthouse_Event_TressymFliesToCamp_20c421d6-7aad-9576-14e2-5a000038a570";
/// Set when the ringmaster paid for her clown.
const CLOWN_PAID: Done = Done::Flag("WYR_Circus_Ringmaster_State_Rewarded_7a42ebcf-255e-853b-bad6-30cf36746c10");
/// The clown's pelvis, on a murdered halfling in the empty lodging at (123, 4).
const CLOWN_WAIST: &str = "S_WYR_Circus_ClownWaist_d5a69e93-7a9b-460d-b580-4e7cee01cfd3";
/// His arm, on a body in the cellar of Peartree's house.
const CLOWN_ARM: &str = "S_WYR_Circus_ClownArm_6a4f25a0-c4af-4227-85b3-25635cae8f0d";
/// His foot, in the cellar of Rainforest's home.
const CLOWN_FOOT: &str = "S_WYR_Circus_ClownFoot_79b4649e-2c56-4494-b50f-6a6cf3642bb9";
/// His leg, on a body in the cave under Lavernica's home.
const CLOWN_LEG: &str = "S_WYR_Circus_ClownLeg_4cf94219-541b-4fd7-95b4-7e2a0dad47ab";
/// His head, on one of the hanged by the Undercity's ruins.
const CLOWN_HEAD: &str = "S_WYR_Circus_ClownHead_3f6d0022-b6ea-4867-8b17-e02994c779b6";
/// His torso, on a body in the caves under the Open Hand.
const CLOWN_TORSO: &str = "S_WYR_Circus_DribblesBodyPart_Torso_ffb44db4-4573-4ddd-89f9-24b790e0c838";
/// Father Lorgan's chest in his cell at the Open Hand; whoever opens it looks for its false bottom (Investigation, Act3_WYR_SerialKiller_OpenHand.txt).
const LORGANS_CHEST: &str = "S_WYR_OpenHand_LorgansChest_fa41b720-f976-41ab-81bb-5d2b70b9136e";
/// Set when the false bottom is found: the diary under it is laid into the chest that moment, after it was emptied.
const DIARY_FOUND: Done = Done::Flag("WYR_OpenHand_State_LorgansDiaryDiscovered_24e7c296-dc27-49b1-8afb-c6ac87702728");
/// The diary, which tells how the tunnels under the temple are opened.
const LORGANS_DIARY: &str = "S_WYR_OpenHand_LorgansDiary_eb5a34ae-57a6-4071-952e-723f8e8e60e6";
/// Set when it was read.
const DIARY_READ: Done = Done::Flag("WYR_OpenHand_Knows_HowToOpenSecretTunnels_74184bb0-edd1-73a0-3d63-fe07b78c9e4b");
/// The plaque on the tomb of Shirra Clarwen, the mad monk's daughter, in the crypt under the Open Hand.
const SHIRRAS_PLAQUE: &str = "S_WYR_SentientAmulet_Tomb_Plaque_641ec497-4208-4f57-a01b-40c9997edfae";
/// The lid of her tomb.
const SHIRRAS_LID: &str = "S_WYR_SentientAmulet_Tomb_Lid_97f1280f-f052-4988-b59d-5f972c9651d6";
/// The spirit is out of the amulet and by her body.
const MONK_WOKE: Done = Done::Flag("WYR_SentientAmulet_State_StartedShirraPossession_3debb5ae-a0a9-41cd-aeee-26695a103a78");
/// The party has the amulet with it, and was asked to bring it here.
const BRINGS_THE_MONK: Done = Done::Both(&Done::Flag(MONK_ASKED), &Done::Held(MONKS_AMULET));
/// The spirit is at peace, its madness taken on, or beaten.
const MONK_LAID: Done = Done::Either(&Done::Step("UND_MonkAmulet", "AcceptedMadness"), &Done::Step("UND_MonkAmulet", "FoughtMadMonk"));
/// The step that opens her tomb.
pub(crate) const SHIRRAS_TOMB: &str = "push the lid off Shirra's tomb";
/// The step that ends "Help the Cursed Monk".
pub(crate) const HEARS_THE_MONK: &str = "hear the monk out by Shirra's tomb";
/// His hand, which the circus's shopkeeper calls his special one and keeps on a plate.
const CLOWN_HAND: &str = "S_WYR_Circus_DribblesBodyPart_Hand_dedf021f-478c-4a06-9150-f442e1cd2ecd";
/// Every piece of him is in the party's packs.
const CLOWN_WHOLE: Done = Done::Both(
    &Done::Both(&Done::Both(&Done::Held(CLOWN_WAIST), &Done::Held(CLOWN_ARM)), &Done::Both(&Done::Held(CLOWN_FOOT), &Done::Held(CLOWN_LEG))),
    &Done::Both(&Done::Held(CLOWN_HEAD), &Done::Both(&Done::Held(CLOWN_TORSO), &Done::Held(CLOWN_HAND))),
);
/// Lucretious, the ringmaster.
const RINGMASTER: &str = "S_WYR_Circus_Ringmaster_c95af77b-6fc3-4c73-ac7c-087124f4b1e4";
/// The mound behind the circus's stage: a click on it digs where whoever clicks holds a shovel (__GLO_Shovel.txt).
const RATS_MOUND: &str = "S_WYR_BuriedMound_01_5c94b467-e56f-4627-832a-494baa8f8d35";
/// The chest under it, off the stage until it is dug up; it has no lock and no owner.
const RATS_CHEST: &str = "S_WYR_BuriedChest_01_e103309e-14c9-423b-9dd9-faa070bc2dd4";
/// The note in it, by a rat that Popper owed a hand.
const RATS_NOTE: &str = "S_WYR_Circus_RatNote_df0a0f97-5306-4cd2-a2f0-375eda71d27a";
/// Popper, the kobold who keeps the circus's shop.
const POPPER: &str = "S_WYR_Circus_Merchant_60e4431d-dee5-4af4-a05e-65896ec64f2f";
/// Whether the party can speak to Popper of the hand: it read the note, or has seen what he keeps on his plate. He says nothing of it
/// to whoever knows of neither.
const HAND_KNOWN: Done =
    Done::Either(&Done::Flag("WYR_Circus_Merchant_Knows_RatNote_be3e481d-0710-095e-a60d-aad444bc8515"), &Done::Flag("WYR_Circus_Knows_MerchantHasHand_ae4d6d60-9541-388b-7e32-4233567480f1"));
/// The hand is had, or is asked for no more.
const HAND_HAD: Done = Done::Either(&Done::Held(CLOWN_HAND), &CLOWN_PAID);

/// The mind flayer that has just been born in the windmill's cellar.
const NEWBORN: &str = "S_WYR_Windmill_MF_2084666f-59fb-470f-bb68-4523cf881d17";
/// Set when it is dead.
const NEWBORN_DEAD: &str = "WYR_Windmill_State_MindflayerPermaDefeated_bff439da-9df0-4b19-9590-0679d80aa856";
/// The brain it leaves, which a tadpoled character eats for a tadpole point (`Act3_WYR_Windmill.txt`: `PROC_BlockUseOfItem`, the research of 2026-12-21).
const NEWBORN_BRAIN: &str = "S_WYR_Windmill_MF_Brain_09c288c0-bcba-45d5-bdfe-bbbc01a3dbc8";
/// Set once somebody of the party has eaten that brain.
const BRAIN_EATEN: &str = "WYR_Windmill_State_AteMindflayerBrain_cc9adfb3-9456-4ad1-b11c-d5f461fe779f";

/// The ladder up to the flophouse's top floor, where the wardrobe stands (bg3.wiki, Fraygo's Flophouse: "a ladder at X: -12 Y: 87"
/// from the second floor; a wooden one of three metres, its foot at (-10.6, 47.6, 86.7)).
const FLOPHOUSE_LADDER: &str = "S_TOOL_Ladder_Flophouse_d7b1fe58-d5f2-4337-8f1e-5e95a75526fb";
/// A height just under the flophouse's top floor (50.88 m, the wardrobe's and the den's; the second floor lies at 46.9). (At 50 m the host still hangs on the ladder: "up there" then, the next step
/// cut its climb off and it stood at the foot again, up and down for two minutes and a half and the wardrobe given up on, 2026-12-31, and for one minute the run before.)
const TOP_FLOOR: f64 = 50.8;
/// How near the wardrobe the top floor's ground lies, in metres: the ladder's end is 9.5 m off, the Caress's roof next door, as high, 14 m and more.
const BY_THE_WARDROBE: f64 = 10.0;
/// How high its roof begins, in metres. (Taken for the top floor's ground, the roof had the party leap at the room under it, again and again, for forty seconds, 2026-12-27.)
const ROOF: f64 = 51.4;
/// The host stands on the flophouse's top floor, by the wardrobe. (The level's ground holds that floor, with the ladder's landing joined
/// to the wardrobe's room; walked to from the floor under it, the map's way ended under the wardrobe, on a bed's top four metres below
/// it, and the host stood there a quarter of a minute, the den never come to, 2026-12-21: "characters not moving fix it".)
const ON_TOP_FLOOR: Done = Done::Both(&Done::Both(&Done::Above(TOP_FLOOR), &Done::Below(ROOF)), &Done::Near(DEN_WARDROBE, BY_THE_WARDROBE));
/// The wardrobe before the murderers' den in the flophouse: locked; unlocked, it lets whoever uses it into the den (the bloodied flower
/// key in the party's packs fits it).
const DEN_WARDROBE: &str = "S_WYR_Flophouse_SecretWardrobe_9da01dcb-0501-4125-9855-ce69ecc86df3";
/// The den's door, behind it, which lets whoever uses it out again.
const DEN_DOOR: &str = "S_WYR_Flophouse_SecretDoor_4f29f629-5ab2-414c-a8a8-d64f1cde75b8";
/// Set when the party is in the den.
const DEN_SEEN: &str = "LOW_SerialKiller_State_LairDiscovered_eff76e55-2409-4318-b036-dd8693686aa9";
/// The den's bed, with a dead dwarf under it.
const KILLERS_BED: &str = "S_WYR_Flophouse_KillersBed_9e7a4562-f03e-4bf3-8835-4a9ab7276d1d";
/// How near the bed one is in the den: its door is 7.9 m from the bed, the wardrobe on the other side of the wall 8.6 m.
const IN_THE_DEN: f64 = 8.3;
/// Set when she was found: Ffion, the Caress's Stern Librarian.
const FFION_FOUND: &str = "WYR_Flophouse_State_FoundMother_db3f08a3-0365-498f-a12d-6d39feb6e1aa";
/// Mamzell Amira of Sharess' Caress.
const MAMZELL: &str = "S_WYR_SharessCaress_Mamzell_fff7fecf-d6c0-478d-92fb-3aa854298cd2";
/// Set when she knows.
const FFION_TOLD: &str = "WYR_Mamzell_Knows_FfionnDead_aa6c9b49-5d59-4143-9660-6ce4fd879d8e";

/// The key to the chest in Arfur's cellar, which lies about down there.
const ARFUR_KEY: &str = "S_WYR_MerchantsHouse_BasementChestKey_1558e201-8a0b-480b-93b4-27107d7b1604";
/// The letter in that chest, which tells who has a hold on him.
const ARFUR_LETTER: &str = "S_WYR_MerchantsHouse_BlackmailLetter_de06faf4-6d56-426b-abbc-e64f86de3951";
/// Set when it was read.
const ARFUR_SECRET: &str = "WYR_MerchantsHouse_Knows_SecretInBasement_8f53ab96-0dff-ec9e-d9e8-30620e8733d3";
/// Manip Nestor, who keeps the barn with the gifts for the refugees.
const NESTOR: &str = "S_WYR_RefugeeCamp_FlamingFistManip_c5ed5400-53e6-4201-813c-d4b107be7a75";
/// Set when he lets the party into it: without his leave it is trespassing, and ends in an arrest.
const BARN_OPEN: &str = "WYR_RefugeeCamp_State_BigBarnGainedAccess_fa205e14-8af0-4f11-056f-5dd467a12417";
/// Set when he is beaten.
const NESTOR_DOWN: &str = "WYR_RefugeeCamp_FlamingFistManip_State_Defeated_78c7480e-4c5f-1eb7-3042-6adf1c2e382c";
/// The crate of toys in the barn; it is trapped.
const TOYS: &str = "S_WYR_RefugeeCamp_ToysCrate_94a76661-93eb-4f7f-9e33-bcd987cb72e3";
/// Set when the trap in them was seen.
const TOYS_FOUND: &str = "WYR_RefugeeCamp_State_FoundTrappedToys_c132806f-00ab-955d-9338-348663af1712";
/// Set when they blew up, the refugees about them.
const TOYS_BLOWN: &str = "WYR_RefugeeCamp_State_ToysExploded_2994074b-ac48-4702-a750-b56e69e940e0";
/// Arfur Gregorio, the toymaker.
const ARFUR: &str = "S_WYR_MerchantsHouse_Merchant_b2a50d09-709a-483c-9818-acebcff2b977";
/// Set when he owned to it, which the fight at Felogyr's counts for nothing without.
const ARFUR_CONFESSED: &str = "WYR_MerchantsHouse_State_MerchantConfessed_b9c702f4-ed9c-4fe5-0250-8bd96d21a044";
/// Set when he lets the refugees stay in his house.
const ARFUR_YIELDS: &str = "WYR_MerchantsHouse_Merchant_State_Intimidated_74338e62-6273-1d74-5609-90c9eccdabcc";
/// Set when the Guild's thugs he hired against them are gone.
const THUGS_GONE: &str = "WYR_MerchantsHouse_State_ThugsGone_eb05b8a4-44a1-4a0a-98aa-f70cea57b541";
/// What undoes the talk with him: he strikes, sits in prison, or is dead.
const ARFUR_LOST: &[&str] = &[
    "WYR_MerchantsHouse_Merchant_Event_Hostility_6d08b67a-cb24-8d83-afbb-dff50da31dae",
    "WYR_MerchantsHouse_Merchant_State_InPrison_e96b73b9-1e15-75f1-e61d-af9b713d6b25",
    "WYR_MerchantsHouse_Merchant_State_PermaDefeated_9c5cdc84-7fa5-8499-dc3b-63df44288d3c",
];
/// Set when the party knows the word for Felogyr's upper floors.
const FELOGYR_WORD: &str = "LOW_FireworksHouse_Knows_Password_dcf4bb90-caf1-079f-d9bb-c51c3463b79e";
/// Set when the word was given: the door upstairs is unlocked, and the first floor is no trespass any more.
const FELOGYR_LET_IN: &str = "LOW_FireworksHouse_Event_UsedPassword_a1db6ba2-5535-4c96-aa27-b7736625fa6c";
/// The one at the counter of Felogyr's Fireworks, Avery Sonshal; a Banite like the other ten.
const AVERY: &str = "S_LOW_FireworksHouse_AverySonshal_21359690-36ec-43d3-bfed-98c24f523fc7";
/// The wizard on the top floor: spoken to, he turns on the party himself, and the household with him.
const FELOGYR_WIZARD: &str = "S_LOW_FireworksHouse_BaniteWizard_8844fff4-b1a7-499b-9c63-0ceb581672cc";
/// The two who are only shopping there, one of them a child.
const CUSTOMERS: &[&str] = &["S_LOW_FireworksHouse_ChildCustomer_7564dced-44e3-41f0-8e1f-0c19c0f36585", "S_LOW_FireworksHouse_AdultCustomer_de41b3b2-f958-4c32-9c72-b69d60520462"];

/// Wulbren Bongle, the Ironhands' leader.
const WULBREN: &str = "S_GLO_Wulbren_2d70edbf-1a70-4047-8099-48f3e75d93bf";
/// Set where he came to the city: he was brought out of Moonrise's prison alive.
const WULBREN_HERE: Done = Done::Flag("WYR_Ironhand_InAct3_Wulbren_3097cdd8-33eb-4ca0-956b-b2826bb01f8a");
/// Set when he went his way from the Foundry's ruin, nobody dead.
const WULBREN_LEFT: Done = Done::Flag("LOW_SteelWatchFoundry_State_Outcome_WulbrenLeft_498c6f1b-871e-4c2a-9c23-a85df85cfe5c");
/// Set when the gnomes of either house have made their peace.
const GNOMES_PEACE: Done = Done::Flag("LOW_SteelWatchFoundry_GondianIronhandPeace_34d84919-7ad8-a715-d8a9-abc24e8a4800");
/// Set when the Foundry is destroyed.
const FOUNDRY_GONE: Done = Done::Flag("LOW_SteelWatchFoundry_State_Destroyed_cdfffe24-5082-4e41-b7c2-f1fef6da3a8a");
/// Manip Falcäo on the South Span, who wants the Ironhands' leader's head.
const FALCAO: &str = "S_WYR_South_GoldQuestGiver_ad4a43f4-a86c-4946-a696-43a4ba4e6b45";
/// Set when the party may pass the South Span: he speaks of it to nobody else.
const SPAN_OPEN: Done = Done::Flag("WYR_South_State_AccessGranted_3339af4f-3214-4d10-aaab-3d3511b9ab74");
/// Set when his task is taken.
const FALCAOS_TASK: Done = Done::Flag("WYR_South_Event_GotTaskToTrackGnomes_717dceb3-3a0d-427d-b07d-77537a22439d");

/// On the way into the city, where Wulbren lives. (Its one step waits for him and for the leave to pass the Span: laid before the act's
/// own line it is skipped until both hold.)
pub(in crate::play::story::walkthrough) const GNOMES: &[Objective] = &[
    // (The head is never brought: Wulbren sent on his way alive closes the quest.)
    Objective {
        optional: true,
        needs: Some(&Done::Both(&WULBREN_HERE, &SPAN_OPEN)),
        prefer: &["i'll take the job"],
        avoid: &["i won't do it", "a problem", "provide wulbren's head"],
        ..plain("take Manip Falcäo's task", "BGO_Main_A", Goal::Talk(FALCAO), Done::Either(&FALCAOS_TASK, &WULBREN_LEFT))
    },
];

/// The clown's pieces in the Lower City, before the journey back over the bridge.
pub(in crate::play::story::walkthrough) const CITY: &[Objective] = &[
    Objective { optional: true, ..plain("take Dribbles' pelvis from the empty lodging", "CTY_Main_A", Goal::Take(CLOWN_WAIST), Done::Either(&Done::Held(CLOWN_WAIST), &CLOWN_PAID)) },
    Objective { optional: true, ..plain("take Dribbles' arm from Peartree's cellar", "CTY_Main_A", Goal::Take(CLOWN_ARM), Done::Either(&Done::Held(CLOWN_ARM), &CLOWN_PAID)) },
    // (Its house stands locked: before that is opened every way in is a jump at a wall, 2026-12-30.)
    Objective {
        optional: true,
        needs: Some(&RAINFOREST_OPEN),
        ..plain("take Dribbles' foot from Rainforest's cellar", "CTY_Main_A", Goal::Take(CLOWN_FOOT), Done::Either(&Done::Held(CLOWN_FOOT), &CLOWN_PAID))
    },
    Objective { optional: true, ..plain("take Dribbles' leg from Lavernica's cellar", "CTY_Main_A", Goal::Take(CLOWN_LEG), Done::Either(&Done::Held(CLOWN_LEG), &CLOWN_PAID)) },
    // (Six dead hang there on one chain, each over a blast mine: one goes for it, the others stay back. At level 12 as all of the Undercity: its patrols and snipers cut the party down
    // at 11, in the seventeenth round, for a clown's head, 2026-12-25.)
    Objective {
        optional: true,
        alone: true,
        rested: true,
        needs: Some(&Done::PartyLevel(12)),
        ..plain("take Dribbles' head from the hanged by the ruins", "CTY_Main_A", Goal::Take(CLOWN_HEAD), Done::Either(&Done::Held(CLOWN_HEAD), &CLOWN_PAID))
    },
];

/// One more of Felogyr's Banites. (Their wizard fell in a fight he began: the whole household is the party's enemy then, and nobody who
/// is not is struck at.)
macro_rules! banite {
    ($name:literal, $who:expr) => {
        Objective { optional: true, needs: Some(&Done::Dead(FELOGYR_WIZARD)), guard: CUSTOMERS, ..plain($name, "CTY_Main_A", Goal::Attack($who), Done::Dead($who)) }
    };
}

/// Over the bridge, then what is left of it in the Lower City.
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    // --- The posthouse's roof ---
    // (Act3_WYR_Posthouse.txt: Tara sits by the nest the letters lie in and counts them hers: whoever takes one under her eyes has a fireball for it. Told by Gale to let the pigeons be she
    // gives him a ring and flies off, and the letters are nobody's. Before the letters by the leg's order: the party stood before her and them until both were given up, 2026-12-29.)
    Objective {
        optional: true,
        needs: Some(&Done::Flag(LETTERS_PROMISED)),
        with: &[GALE],
        prefer: &[
            "tell her to stop",
            "stop </i>eating",
            "stop eating",
            "eating them",
            "missing messenger pigeons",
            "missing courier pigeons",
            "leave the pigeons be",
            "what's your tressym",
            "happily leave you be",
        ],
        avoid: &["leave.", "very sorry", "i'll</i> eat", "abrupt", "taken in for questioning"],
        ..plain("have Tara leave the posthouse's pigeons be", "BGO_Main_A", Goal::Talk(TARA), Done::Either(&Done::Flag(TARA_AWAY), &Done::Flag(TARA_IN_CAMP)))
    },
    // --- The flophouse and the Caress, by the bridge ---
    // (Up the ladder first, as a player goes: the wardrobe's own room is the top floor's, and only from there is the wardrobe walked up to.
    // The bloodied flower key the Shifters under the Open Hand carried opens it; used, it sets the party down in the den, the linked
    // with whoever uses it (Act3_WYR_SerialKiller_Flophouse.txt).)
    Objective {
        optional: true,
        ..plain("climb the flophouse's ladder to its top floor", "BGO_Main_A", Goal::Use(FLOPHOUSE_LADDER), Done::Either(&ON_TOP_FLOOR, &Done::Either(&Done::Flag(DEN_SEEN), &Done::Flag(FFION_FOUND))))
    },
    Objective {
        optional: true,
        needs: Some(&ON_TOP_FLOOR),
        ..plain("go through the wardrobe in the flophouse", "BGO_Main_A", Goal::Use(DEN_WARDROBE), Done::Either(&Done::Flag(DEN_SEEN), &Done::Flag(FFION_FOUND)))
    },
    // (Only from inside the den, which the wardrobe lets the party into: from the room under it the bed was struck at through the floor, by
    // spells and by hand, for half a minute, nothing touched, 2026-12-21: "characters not moving fix it".)
    Objective {
        optional: true,
        needs: Some(&Done::Flag(DEN_SEEN)),
        ..plain("look under the bed in the flophouse's den", "BGO_Main_A", Goal::Attack(KILLERS_BED), Done::Either(&Done::Flag(FFION_FOUND), &Done::Destroyed(KILLERS_BED)))
    },
    Objective {
        optional: true,
        passage: true,
        needs: Some(&Done::Near(KILLERS_BED, IN_THE_DEN)),
        ..plain("come back out of the flophouse's den", "BGO_Main_A", Goal::Use(DEN_DOOR), Done::Far(KILLERS_BED, IN_THE_DEN))
    },
    // (Asked for something for it she names the drow twins of her house, or gives a little gold: either ends it well.)
    Objective {
        optional: true,
        needs: Some(&Done::Flag(FFION_FOUND)),
        prefer: &["i found ffion's corpse", "in the flophouse lies a fresh-killed corpse", "spare a little something for me", "spare a reward for this information", "leave."],
        avoid: &["drow escorts", "there other options", "tempting"],
        ..plain("tell Mamzell what became of Ffion", "BGO_Main_A", Goal::Talk(MAMZELL), Done::Either(&Done::Flag(FFION_TOLD), &Done::Dead(MAMZELL)))
    },
    // --- The toys ---
    Objective {
        optional: true,
        ..plain("find the key to Arfur's chest", "BGO_Main_A", Goal::Take(ARFUR_KEY), Done::Either(&Done::Held(ARFUR_KEY), &Done::Either(&Done::Held(ARFUR_LETTER), &Done::Flag(ARFUR_SECRET))))
    },
    // (The order takes it out whatever the chest's lock says: only with its key in hand is it given.)
    Objective {
        optional: true,
        needs: Some(&Done::Held(ARFUR_KEY)),
        ..plain("take the letter out of Arfur's chest", "BGO_Main_A", Goal::Take(ARFUR_LETTER), Done::Either(&Done::Held(ARFUR_LETTER), &Done::Flag(ARFUR_SECRET)))
    },
    Objective { optional: true, needs: Some(&Done::Held(ARFUR_LETTER)), ..plain("read the letter from Arfur's cellar", "BGO_Main_A", Goal::UseOnce(ARFUR_LETTER), Done::Flag(ARFUR_SECRET)) },
    // WYR_RefugeeCamp_FlamingFistManip: a persuasion of 10, offered to whoever read the letter and has not seen the toys; another of 20 after it.
    Objective {
        optional: true,
        guided: true,
        needs: Some(&Done::Flag(ARFUR_SECRET)),
        prefer: &["something dangerous might be among the donations", "donations for what", "take the donation into the barn myself", "leave."],
        avoid: &["stuff to steal", "see what was inside", "lulabelle", "take a donation", "donate", "reporting for duty", "toss it"],
        undo: &[TOYS_BLOWN, NESTOR_DOWN],
        ..plain("have Manip Nestor let the party into the barn", "BGO_Main_A", Goal::Talk(NESTOR), Done::Either(&Done::Flag(BARN_OPEN), &Done::Flag(TOYS_FOUND)))
    },
    // (Only looked at from close by: whoever opens or strikes the crate kills the refugees. The trap once spotted is disarmed as any is, and
    // brings Nestor, who has agreed to the search and asks for nothing.)
    Objective {
        optional: true,
        needs: Some(&Done::Flag(BARN_OPEN)),
        prefer: &["why would i disarm my own explosives"],
        avoid: &["stuff to steal", "see what was inside", "toss it", "sent by the council"],
        undo: &[TOYS_BLOWN, NESTOR_DOWN],
        ..plain("look at the toys in the refugees' barn", "BGO_Main_A", Goal::Reach(TOYS, 2.5), Done::Flag(TOYS_FOUND))
    },
    // WYR_MerchantsHouse_Merchant_Conflict: with his thugs and the refugees still at odds in the house he hears of nothing else, and whoever speaks of the cellar is set upon. Talked into
    // letting them stay, he goes to Sharess' Caress, and may be asked about the toys there. (Four saves were loaded for the want of it, 2026-12-25.)
    Objective {
        optional: true,
        guided: true,
        retries: 6,
        needs: Some(&Done::Both(&Done::Flag(ARFUR_SECRET), &Done::Flag(TOYS_FOUND))),
        prefer: &[
            "let them stay, a nearby church",
            "you make them leave",
            "live and let live",
            "let them stay",
            "flaming fist to mediate",
            "a little on edge",
            "tried talking it out",
            "this house looks huge",
            "calm down and tell me",
        ],
        avoid: &["in your basement", "for free", "for half", "half as much", "lending a helping hand", "willing to lend", "eager", "get rid of them", "delve", "attack"],
        undo: ARFUR_LOST,
        ..plain(
            "have Arfur let the refugees stay in his house",
            "BGO_Main_A",
            Goal::Talk(ARFUR),
            Done::Either(&Done::Flag(ARFUR_YIELDS), &Done::Either(&Done::Flag(THUGS_GONE), &Done::Flag(ARFUR_CONFESSED))),
        )
    },
    // WYR_MerchantsHouse_Merchant: told of the cellar alone he strikes, so both must be known. He goes free: neither prison nor death.
    Objective {
        optional: true,
        guided: true,
        needs: Some(&Done::Both(&Done::Both(&Done::Flag(ARFUR_SECRET), &Done::Flag(TOYS_FOUND)), &Done::Either(&Done::Flag(ARFUR_YIELDS), &Done::Flag(THUGS_GONE)))),
        prefer: &[
            "i found the explosive toy bears you 'donated' to the refugees",
            "i've found the toys you donated",
            "keep your gold - i want answers",
            "'they'? who's this 'they'",
            "tell me who 'they' are",
            "you still haven't told me who 'they' are",
            "so you'd rather kill children",
            "get out of my sight",
            "all right, just run",
            "sounds like you're in over your head",
        ],
        avoid: &[
            "jail",
            "prison",
            "gold",
            "die",
            "taking you down",
            "brought to justice",
            "killing you myself",
            "don't think i can let you go",
            "sinister things in your basement",
            "get to the bottom of this",
            "after gold",
        ],
        undo: ARFUR_LOST,
        ..plain("have Arfur tell who sent the toys", "BGO_Main_A", Goal::Talk(ARFUR), Done::Both(&Done::Flag(FELOGYR_WORD), &Done::Flag(ARFUR_CONFESSED)))
    },
    // --- The circus ---
    Objective { optional: true, ..plain("take Dribbles' torso from under the Open Hand", "BGO_Main_A", Goal::Take(CLOWN_TORSO), Done::Either(&Done::Held(CLOWN_TORSO), &CLOWN_PAID)) },
    // --- Father Lorgan's diary, under the false bottom of his chest ---
    Objective { optional: true, ..plain("open Father Lorgan's chest", "BGO_Main_A", Goal::Empty(LORGANS_CHEST), Done::Either(&Done::Opened(LORGANS_CHEST), &DIARY_FOUND)) },
    Objective {
        optional: true,
        needs: Some(&DIARY_FOUND),
        ..plain("take Father Lorgan's diary from under the false bottom", "BGO_Main_A", Goal::Take(LORGANS_DIARY), Done::Either(&Done::Held(LORGANS_DIARY), &DIARY_READ))
    },
    Objective { optional: true, needs: Some(&Done::Held(LORGANS_DIARY)), ..plain("read Father Lorgan's diary", "BGO_Main_A", Goal::UseOnce(LORGANS_DIARY), DIARY_READ) },
    // --- Help the Cursed Monk (Act3_WYR_SentientAmulet.txt), for a party that brought the amulet from Grymforge: his daughter lies in the crypt under the Open Hand. Her plaque read and
    // her lid pushed off, he goes into her body and speaks (`dialog::scenes` has the answers). (Written from the game's scripts, 2026-12-28, and not yet seen in the game.) ---
    Objective { optional: true, needs: Some(&BRINGS_THE_MONK), ..plain("read the plaque on Shirra's tomb", "BGO_Main_A", Goal::UseOnce(SHIRRAS_PLAQUE), MONK_WOKE) },
    Objective { optional: true, needs: Some(&BRINGS_THE_MONK), ..plain(SHIRRAS_TOMB, "BGO_Main_A", Goal::Use(SHIRRAS_LID), MONK_WOKE) },
    Objective { optional: true, stays: true, needs: Some(&MONK_WOKE), ..plain(HEARS_THE_MONK, "BGO_Main_A", Goal::Reach(SHIRRAS_PLAQUE, 5.0), MONK_LAID) },
    Objective { optional: true, ..plain("dig behind the circus's stage", "BGO_Main_A", Goal::Use(RATS_MOUND), Done::Either(&Done::Either(&Done::There(RATS_CHEST), &HAND_KNOWN), &HAND_HAD)) },
    Objective {
        optional: true,
        needs: Some(&Done::There(RATS_CHEST)),
        ..plain("take the rat's note out of the chest", "BGO_Main_A", Goal::Take(RATS_NOTE), Done::Either(&Done::Either(&Done::Held(RATS_NOTE), &HAND_KNOWN), &HAND_HAD))
    },
    Objective { optional: true, needs: Some(&Done::Held(RATS_NOTE)), ..plain("read the rat's note", "BGO_Main_A", Goal::UseOnce(RATS_NOTE), Done::Either(&HAND_KNOWN, &HAND_HAD)) },
    // WYR_Circus_Merchant: 10,000 gold, a hundred once he has been haggled with, nothing once he is persuaded, frightened or fooled (15). Never
    // taken from its plate: caught with it, a wrong word has him at the party's throat.
    Objective {
        optional: true,
        guided: true,
        needs: Some(&HAND_KNOWN),
        prefer: &[
            "i found a dead rat and your note",
            "i need that hand - i think it belonged to dribbles",
            "i think that belongs to dribbles",
            "give it to me now, or i'll cut off",
            "working for lucretious",
            "i can get a hand for",
            "you drive a hard bargain",
        ],
        avoid: &["fine. here's your money", "it's a deal", "keep the hand", "forget the hand", "cold, dead corpse", "keep it", "i don't want it"],
        ..plain("talk Popper out of Dribbles' hand", "BGO_Main_A", Goal::Talk(POPPER), Done::Either(&HAND_HAD, &Done::Dead(POPPER)))
    },
    Objective {
        optional: true,
        needs: Some(&CLOWN_WHOLE),
        prefer: &["this is every part of dribbles", "it was a pleasure to meet you", "you wouldn't happen to be hiring", "leave."],
        avoid: &["dribbles is probably dead", "i'm expensive"],
        ..plain("bring the ringmaster all of her clown", "BGO_Main_A", Goal::Talk(RINGMASTER), CLOWN_PAID)
    },
    // --- The windmill ---
    // (Asleep it is an easy kill, and the Emperor holds nothing against it. Fed it feeds on the city's people, and sent off it hunts them.)
    Objective {
        optional: true,
        prefer: &["attack the creature before it wakes up", "end its sorry existence", "attack!", "i will not let you feed"],
        avoid: &["wake the newborn", "wake it up", "wake up", "fetch you a corpse", "offer the mind flayer", "i'll see what i can do", "leave."],
        ..plain("kill the newborn mind flayer in the windmill", "BGO_Main_A", Goal::Attack(NEWBORN), Done::Either(&Done::Flag(NEWBORN_DEAD), &Done::Dead(NEWBORN)))
    },
    // (Killed, it is no more fed on the city's people: its brain is a point for the powers, the more as a tadpoled host eats it fresh.)
    Objective {
        optional: true,
        needs: Some(&Done::Either(&Done::Flag(NEWBORN_DEAD), &Done::Dead(NEWBORN))),
        ..plain("eat the newborn's brain for a tadpole point", "BGO_Main_A", Goal::UseOnce(NEWBORN_BRAIN), Done::Flag(BRAIN_EATEN))
    },
    // --- Felogyr's Fireworks, in the Lower City ---
    Objective {
        optional: true,
        needs: Some(&Done::Flag(FELOGYR_WORD)),
        prefer: &["uncle felogyr"],
        avoid: &["are you felogyr", "gortash sent me"],
        ..plain("give Felogyr's the word", "CTY_Main_A", Goal::Talk(AVERY), Done::Either(&Done::Flag(FELOGYR_LET_IN), &Done::Dead(AVERY)))
    },
    // (The quest ends only with all eleven of them beaten. Smokepowder barrels stand about up there: no fire. The word given lets nobody past the guard of the middle
    // floor: he turns the party back, and turned back twice it found no way up any more, 2026-12-25. So he is struck at where he stands in the way.)
    Objective {
        optional: true,
        rested: true,
        prefer: &["attack"],
        needs: Some(&Done::Both(&Done::Flag(FELOGYR_LET_IN), &Done::Flag(ARFUR_CONFESSED))),
        focus: &["S_LOW_FireworksHouse_BaniteWizard"],
        guard: CUSTOMERS,
        ..plain("face the wizard on Felogyr's top floor", "CTY_Main_A", Goal::Talk(FELOGYR_WIZARD), Done::Dead(FELOGYR_WIZARD))
    },
    banite!("beat the first guard at Felogyr's", "S_LOW_FireworksHouse_BaniteGuard01_cb956cc3-0e77-4a2b-8500-7a37486348b4"),
    banite!("beat the second guard at Felogyr's", "S_LOW_FireworksHouse_BaniteGuard02_2dc8b619-4962-4da9-9ab9-011c2f08133e"),
    banite!("beat the third guard at Felogyr's", "S_LOW_FireworksHouse_BaniteGuard03_af2dde9a-b304-4656-b871-6804ff8247a9"),
    banite!("beat the fourth guard at Felogyr's", "S_LOW_FireworksHouse_BaniteGuard04_c6e81e27-210c-4a62-8a1b-f1f9bd075d24"),
    banite!("beat the fifth guard at Felogyr's", "S_LOW_FireworksHouse_BaniteGuard05_5e5fb7e4-1a2a-4072-b658-ec0707dda401"),
    banite!("beat the sixth guard at Felogyr's", "S_LOW_FireworksHouse_BaniteGuard06_dc8648df-b19d-4739-9104-0a39bb054470"),
    banite!("beat the seventh guard at Felogyr's", "S_LOW_FireworksHouse_BaniteGuard07_f1af5341-9a65-4000-bce5-184dff7af2e6"),
    banite!("beat the clerk at Felogyr's", "S_LOW_FireworksHouse_BaniteClerk02_3d69c599-5218-4b3d-9845-3c19b8a14278"),
    banite!("beat the worker at Felogyr's", "S_LOW_FireworksHouse_BaniteWorker01_f6575645-22d7-48e7-bbcc-24dab827e02d"),
    banite!("beat Avery Sonshal at Felogyr's", AVERY),
    // --- The gnomes ---
    // LOW_SteelWatchFoundry_Outcome: it begins by itself as the Foundry falls, where Wulbren lives; this is for one broken off.
    Objective {
        optional: true,
        guided: true,
        needs: Some(&Done::Both(&WULBREN_HERE, &FOUNDRY_GONE)),
        prefer: &["what say you, barcus", "toobin has suffered enough", "i won't let you hurt the gondians", "walk away, wulbren", "you've won, wulbren"],
        avoid: &["you must die for the city", "this is it for you", "you owe me", "makes a good point"],
        ..plain("make peace between the Gondians and the Ironhands", "CTY_Main_A", Goal::Talk(WULBREN), Done::Either(&Done::Either(&GNOMES_PEACE, &WULBREN_LEFT), &Done::Dead(WULBREN)))
    },
];

/// The quests.
pub(crate) const QUESTS: &[Quest] = &[
    Quest {
        id: "WYR_Posthouse",
        title: "Solve the Open Hand Temple Pigeons' Loss",
        before: THE_BOAT,
        by: &["have Tara leave the posthouse's pigeons be", "take the first of the missing letters", "hand the postmaster his letters"],
    },
    Quest {
        id: "WYR_Clown",
        title: "Find Dribbles the Clown",
        before: THE_BOAT,
        by: &[
            "take Dribbles' pelvis from the empty lodging",
            "take Dribbles' arm from Peartree's cellar",
            "take Dribbles' foot from Rainforest's cellar",
            "take Dribbles' leg from Lavernica's cellar",
            "take Dribbles' head from the hanged by the ruins",
            "take Dribbles' torso from under the Open Hand",
            "dig behind the circus's stage",
            "take the rat's note out of the chest",
            "read the rat's note",
            "talk Popper out of Dribbles' hand",
            "bring the ringmaster all of her clown",
        ],
    },
    Quest { id: "UND_MonkAmulet", title: "Help the Cursed Monk", before: THE_BOAT, by: &["read the plaque on Shirra's tomb", SHIRRAS_TOMB, HEARS_THE_MONK] },
    // (Who killed the priest is long known; Valeria told of it, or sent on to Devella, closes it.)
    Quest {
        id: "WYR_OpenHandMurder",
        title: "Solve the Open Hand Temple Murders",
        before: THE_BOAT,
        by: &["open Father Lorgan's chest", "take Father Lorgan's diary from under the false bottom", "read Father Lorgan's diary", "break Valeria's chain", "send Valeria on her way"],
    },
    // (Fed or sent off hunting, the newborn closes it too, at the price of the city's people: neither counts. It closes as the newborn falls, before its brain is eaten: held to the eating,
    // it was taken for a quest lost, and the save from before the fight was loaded, 2026-12-25. The step that ends a quest stands last.)
    Quest { id: "WYR_Windmill", title: "Feed the Mind Flayer", before: THE_BOAT, by: &["eat the newborn's brain for a tadpole point", "kill the newborn mind flayer in the windmill"] },
    Quest {
        id: "WYR_Donations",
        title: "Investigate the Suspicious Toys",
        before: THE_BOAT,
        by: &[
            "find the key to Arfur's chest",
            "take the letter out of Arfur's chest",
            "read the letter from Arfur's cellar",
            "have Manip Nestor let the party into the barn",
            "look at the toys in the refugees' barn",
            "have Arfur let the refugees stay in his house",
            "have Arfur tell who sent the toys",
            "give Felogyr's the word",
            "face the wizard on Felogyr's top floor",
            "beat the first guard at Felogyr's",
            "beat the second guard at Felogyr's",
            "beat the third guard at Felogyr's",
            "beat the fourth guard at Felogyr's",
            "beat the fifth guard at Felogyr's",
            "beat the sixth guard at Felogyr's",
            "beat the seventh guard at Felogyr's",
            "beat the clerk at Felogyr's",
            "beat the worker at Felogyr's",
            "beat Avery Sonshal at Felogyr's",
        ],
    },
    Quest {
        id: "WYR_RedDwarfMother",
        title: "Find the 'Stern Librarian' Ffion",
        before: THE_BOAT,
        by: &["climb the flophouse's ladder to its top floor", "go through the wardrobe in the flophouse", "look under the bed in the flophouse's den", "tell Mamzell what became of Ffion"],
    },
    // (Wulbren left alive, his head unfetched, ends it: "NoHead".)
    Quest { id: "WYR_GnomeHeads", title: "Deal with the Gnomes", before: THE_BOAT, by: &["take Manip Falcäo's task", "make peace between the Gondians and the Ironhands"] },
    Quest {
        id: "LOW_Foundry",
        title: "Avenge the Ironhands",
        before: THE_BOAT,
        by: &["have Toobin destroy the Foundry", "overload the Steel Watch's switchboard", "make peace between the Gondians and the Ironhands"],
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::dialog::{choose, Answer};

    /// Every step of this file.
    fn steps() -> impl Iterator<Item = &'static Objective> {
        GNOMES.iter().chain(CITY).chain(LINE)
    }

    /// Which of the answers `texts` the step `name` gives.
    fn says(name: &str, texts: &[&str]) -> Option<usize> {
        let o = steps().find(|o| o.name == name).expect("a step of this file");
        let offered: Vec<Answer> = texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: format!("{}. {t}", i + 1) }).collect();
        choose(&offered, o.prefer, o.avoid)
    }

    #[test]
    fn no_step_holds_the_story_and_each_serves_a_quest() {
        for o in steps() {
            assert!(o.optional, "{}: left when nothing comes of it", o.name);
            assert!(o.passage || QUESTS.iter().any(|quest| quest.by.contains(&o.name)), "{}: named by a quest", o.name);
        }
    }

    #[test]
    fn all_of_felogyrs_household_is_dealt_with() {
        let beaten: std::collections::BTreeSet<&str> = LINE.iter().filter_map(|o| if let Done::Dead(who) = o.done { Some(who) } else { None }).collect();
        assert_eq!(beaten.len(), 11, "the quest ends only with the last of them: {beaten:?}");
        assert!(beaten.iter().all(|who| who.starts_with("S_LOW_FireworksHouse_")));
        assert!(CUSTOMERS.iter().all(|who| !beaten.contains(who)), "who only shops there is let be");
    }

    #[test]
    fn the_barn_is_asked_for_and_nothing_is_owned_to() {
        let barn = "have Manip Nestor let the party into the barn";
        assert_eq!(says(barn, &["Donations for what?", "It looks like you have plenty already.", "I'll take a donation, please.", "I'll make a donation - what do you need?"]), Some(0));
        let asked =
            ["I need to get into the barn - right now. Something dangerous might be among the donations.", "Donate some gold. (500)", "I'd like to take the donation into the barn myself.", "Leave."];
        assert_eq!(says(barn, &asked), Some(0));
        assert_eq!(says(barn, &asked[1..]), Some(1), "the first roll lost, the second is tried, and no gold is given");
        let toys = "look at the toys in the refugees' barn";
        let found = [
            "I just wanted to see what was inside the barn.",
            "All right, all right - I was looking for stuff to steal.",
            "Why would I disarm my own explosives? I just want to find whoever's responsible.",
        ];
        assert_eq!(says(toys, &found), Some(2));
    }

    #[test]
    fn arfur_tells_and_goes_free() {
        let stay = "have Arfur let the refugees stay in his house";
        let first = [
            "I've been in your basement - I know what you've been up to.",
            "This house looks huge - are you sure you don't have any spare rooms?",
            "I could help you get rid of them if you like.",
            "Leave.",
        ];
        assert_eq!(says(stay, &first), Some(1), "nothing of the cellar before his thugs");
        assert_eq!(says(stay, &["You seem to be a little on edge - are you all right?", "Fine - but you make them leave. No thugs.", "Leave."]), Some(1));
        let arfur = "have Arfur tell who sent the toys";
        assert_eq!(says(arfur, &["You're going to jail - I found the explosive toy bears you 'donated'.", "I found the explosive toy bears you 'donated' to the refugees.", "Leave."]), Some(1));
        assert_eq!(
            says(
                arfur,
                &[
                    "I'm here to see you are brought to justice.",
                    "Keep your gold - I want answers.",
                    "If I were after gold, I would have gutted you and taken it.",
                    "Give me the gold and we'll call it quits."
                ]
            ),
            Some(1)
        );
        assert_eq!(
            says(arfur, &["'They'? Who's this 'they'?", "Sounds like you're in over your head. All right - get going.", "Fine - just give me the gold and I'll let you go."]),
            Some(0),
            "he is not let go before he has told"
        );
        assert_eq!(
            says(arfur, &["Tell me who 'they' are or you'll be dead before they even get to you.", "Sounds like you're in over your head. All right - get going.", "Then I have no use for you. Die."]),
            Some(0)
        );
        assert_eq!(
            says(
                arfur,
                &[
                    "Get out of my sight.",
                    "Thanks, but I'll need all your gold too.",
                    "What's this, bribery? The only place you're going is prison.",
                    "Appreciate it. But now I know all that, I don't think I can let you go - sorry."
                ]
            ),
            Some(0)
        );
    }

    #[test]
    fn popper_gives_the_hand_for_a_word() {
        let popper = "talk Popper out of Dribbles' hand";
        let asked = [
            "Fine. Here's your money.",
            "Give it to me now, or I'll cut off your hands.",
            "I think that belongs to Dribbles. I need it - your ringmaster needs it.",
            "I'd rather take it from your cold, dead corpse.",
            "Keep the hand. I don't want it.",
        ];
        assert_eq!(says(popper, &asked), Some(2));
        assert_eq!(says(popper, &["It's a deal.", "Here. You drive a hard bargain.", "Keep the hand. I don't want it."]), Some(1));
    }

    #[test]
    fn the_newborn_is_not_woken_and_mamzell_is_told() {
        assert_eq!(says("kill the newborn mind flayer in the windmill", &["Wake the newborn mind flayer.", "Attack the creature before it wakes up.", "Leave."]), Some(1));
        let mamzell = "tell Mamzell what became of Ffion";
        assert_eq!(says(mamzell, &["You have drow escorts on hand? That does sound tempting.", "I found Ffion's corpse. She's been murdered.", "Leave."]), Some(1));
        assert_eq!(says(mamzell, &["I'm sure you can spare a little something for me, at least.", "On to other matters...", "Leave."]), Some(0));
    }
}
