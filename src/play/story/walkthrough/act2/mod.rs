//! The second act's stretch of the main line: the shadow-cursed lands, from the road in to the Nightsong's fate.

use super::*;

/// The flag set once Marcus has carried Isobel off (the inn falls with her: its people turn on the party).
const ISOBEL_TAKEN: &str = "HAV_TakingIsobel_State_IsobelTakenAway_b1c15a65-8060-4b9e-a73f-bde4cc143f7d";
/// Where a party without the Harpers comes upon the drider's convoy (walking into it brings the convoy to its
/// ambush spot).
const CONVOY_ALONE: &str = "S_SCL_Drider_TriggerCaravanPlayersAlone_25bed88a-dd03-44fd-bd63-a15a0e6fead7";
/// The flag set once the convoy waits for a party that came alone.
const CONVOY_FOUND: &str = "SCL_Drider_Event_PlayersWillFindCaravanAtAmbush_b3f55a3b-4cbd-4181-8c8f-ecc8ff4eaf9c";
/// Where a party waits for the drider's convoy to come by: whoever stands there is the one the drider speaks to.
const AMBUSH_SPOT: &str = "S_SCL_Drider_PlayerAndHarpersAmbushPosition_98361852-5286-4fae-8edb-9b5632876740";
/// The flag set once the drider has laid his lantern down and gone on without it.
const LANTERN_GIVEN: &str = "SCL_Drider_Event_AcquiredMoonlanternWithoutFight_cb3bc317-8358-47f4-831e-44ff812ec2b0";
/// The flag set once the convoy has turned on the party (an answer it did not believe, a blow).
const CONVOY_HOSTILE: &str = "SCL_Drider_Event_CaravanGoesHostile_54a817db-213e-ec80-50e2-d9fb9f7e6ac7";
/// The flag set once the convoy has gone on without a word, to wait, hostile, at the edge of the town's blight.
const CONVOY_GONE: &str = "SCL_Drider_State_WaitingHostileBeforeDeepCurse_11c15680-eb03-460e-96a1-745a3d3a0d56";
/// The flag set while the pixie's ward keeps the curse off the party.
const PIXIE_WARD: &str = "GLO_Pixie_State_ShieldActive_1225b030-2183-4033-8bcd-819be1bb9e61";
/// The answers that cow the drider into laying his lantern down and going on without it, most wished first (a
/// barbarian's own come before the ones anybody has).
const DRIDER_ANSWERS: &[&str] = &[
    "that lantern is mine, by order of the absolute. give it",
    "lantern? is that what protects",
    "the absolute protected me",
    "go. now",
    "the absolute wants you to go",
    "good. you may go now",
    "the absolute has asked me to carry the lantern",
];
/// The answers that would have the party fight the convoy, or follow it lanternless to Moonrise.
const DRIDER_AVOID: &[&str] = &["attack the drider", "let's go", "roar", "take that light", "never mind me"];
/// The bell the pixie gives the party to call her with.
const PIXIE_BELL: &str = "S_GLO_PixieBell_8c99b6c7-51b1-4784-9412-d927c4d77fdc";
/// Answers that free the pixie and ask for her ward.
const PIXIE_ANSWERS: &[&str] = &["free", "release", "protect", "blessing", "curse", "shield"];
/// He Who Was, the Shadar-kai on the ruined battlefield.
const HE_WHO_WAS: &str = "S_SCL_ServantOfTheRaven_ShadarKai_a66dd998-1e87-433b-b147-359c0572e700";
/// The Harpers' ledger, behind the bar of The Waning Moon.
const RAVEN_LEDGER: &str = "S_SCL_ServantOfTheRaven_HarperLedger_c2e4b6e3-5d33-4cdf-afc0-5b583a1aabf0";
/// Set once He Who Was has asked for the ledger.
const RAVEN_ASKED: &str = "SCL_ServantOfTheRaven_State_DialogUnlocked_7d5cc6c3-ea5c-4c5d-bfd7-bfe5d65f02de";
/// Set once his task is done.
const RAVEN_DONE: &str = "SCL_ServantOfTheRaven_State_TaskCompleted_0271ade4-4b59-4287-9fba-10e4aedf013b";
/// The three buttons under the paintings of the Thorm mausoleum, in the order that opens its secret doors
/// (Act2_SHA_Mausoleum.txt: any other order turns the traps on).
const MAUSOLEUM_BUTTONS: &[&str] = &[
    "S_SHA_MausoleumPuzzle_Button_000_fe4be1c0-e975-47b0-a8b0-4c842d9adaba",
    "S_SHA_MausoleumPuzzle_Button_001_d3c4b3b1-8bf7-4e7c-8024-6edb6c4b12d1",
    "S_SHA_MausoleumPuzzle_Button_002_5973dbc4-3094-4a05-9d69-c8a514e4151c",
];
/// What stands by Isobel as Marcus takes her.
const ISOBEL_STOOD_BY: &[&str] = &["touch her", "fight our way out", "aren't going anywhere", "i'm not like you", "protect", "blessing", "curse", "defend", "won't let", "stand with"];
/// What sides with him.
const ISOBEL_BETRAYED: &[&str] = &["take her", "she's yours", "step aside", "say nothing", "with you", "go quietly", "follow marcus", "to ketheric", "meet ketheric", "let's do this", "winged freak"];
/// The flag set once Isobel has given the party her blessing (Marcus comes for her as that talk ends).
const ISOBEL_BLESSED: &str = "HAV_TakingIsobel_Event_GiveOintment_efb6aed5-fd07-433b-b0c5-b980bf77bb2c";
/// The flag set once Marcus and his ghouls have fallen before she did.
const ISOBEL_DEFENDED: &str = "HAV_TakingIsobel_State_DefendedIsobel_0d0255e4-dd08-47d7-9b40-cce21ec4a5bd";
/// Marcus, who comes to carry Isobel off.
const MARCUS: &str = "S_HAV_FlamingSpy_acb1dd9e-952b-4281-8e30-ec6f671493a6";
/// When Isobel needs the party no more: she was defended, or the party is past the pool (where it is too late).
const ISOBEL_SAVED: Done = Done::Either(&Done::Flag(ISOBEL_DEFENDED), &Done::Either(&Done::Flag(IN_THE_SHADOWFELL), &Done::Flag(NIGHTSONG_FATE)));
/// When Isobel is not spoken to: she was taken, or the pixie's ward already keeps the curse off the party.
const ISOBEL_LEFT_BE: Done = Done::Either(&Done::Flag(ISOBEL_TAKEN), &Done::Flag(PIXIE_WARD));
/// The door of the Thorm mausoleum (it leads to the mausoleum's halls, far off on the level's map).
const MAUSOLEUM_DOOR: &str = "S_TELEPORTDOOR_Invisible_A_MausoleumEntry_2716d53b-ec00-4e80-a638-6475576eb5c1";
/// How far from its buttons the mausoleum's halls reach at most.
const MAUSOLEUM_WIDE: f64 = 150.0;
/// The device at the heart of the rings of the Gauntlet's entrance hall, and the door onward it opens.
const DEFUSER: &str = "S_SHA_Crypt_TrapDefuser_03ba50b7-b34d-4416-9e90-72d6d8bb08c4";
/// The door onward from the Gauntlet's entrance hall.
const WEST_CRYPT_DOOR: &str = "S_SHA_Crypt_DoorToWestCrypt_220e44f0-85df-40d1-9519-404837d84ce8";
/// When the party is down in the Gauntlet: by the rings of its entrance hall, or past them. (Not by the story's flag of
/// having entered, which comes some seconds after the teleporter has set the party down there: in between, the party was
/// travelled out again to enter the mausoleum, and could not get back to the rings from the surface.)
const AT_THE_RINGS: Done = Done::Either(&Done::Near(DEFUSER, 300.0), &Done::Opened(WEST_CRYPT_DOOR));
/// When the Harpers are no way to the drider's lantern: Isobel was taken (they fell with the inn), or the convoy
/// already waits for the party alone.
const NO_HARPERS: Done = Done::Either(&Done::Flag(ISOBEL_TAKEN), &Done::Flag(CONVOY_FOUND));
/// Branthos, the Harper who leads the ambush of the drider's convoy.
const BRANTHOS: &str = "S_SCL_Drider_Harper_Melee_000_b9f6bb1e-f4cd-4bb3-a7f0-80aad9bae8c8";
/// Kar'niss, the drider who leads the Absolute's convoys through the shadows by his moonlantern.
const DRIDER: &str = "S_SCL_Drider_aa59ce01-3d2e-42e8-a539-c07e0ea292ab";
/// The drider's moonlantern, a pixie caught inside it.
const MOONLANTERN: &str = "S_GLO_DriderMoonlantern_4591d212-8f1b-4b85-880c-dc94f76702f4";
/// The party the pixie wards against the curse (the town's blight too): the lands it shuts are walked only so. (A party with a torch alone was
/// taken into Reithwin by the exploring, and the curse, 2d4 a turn doubled each turn, killed Shadowheart there, 2026-12-19: "characters now
/// dying to shadow curse".)
const WARDED: Done = Done::Flag(PIXIE_WARD);

/// The statue of the Gauntlet's Faith-Leap trial, and the gem at the trial's end.
const FAITH_LEAP: &str = "S_SHA_PathOfDarknessTrial_ff2af557-dbc2-4e27-9c02-f13b25dbe86e";
/// The Faith-Leap trial's gem.
const FAITH_LEAP_GEM: &str = "S_SHA_TrialGem_002_b8dda6e3-8cb8-4287-81a4-0ac5260859c7";
/// The stone at the end of the Faith-Leap trial's path (it takes its user back to the trial's start).
const FAITH_LEAP_END: &str = "S_SHA_PathOfDarknessTrial_Goal_26c3ff42-4e78-4e4c-a700-bf17052714f6";
/// How far from the stone at its end the Faith-Leap trial's hall reaches (the dais it begins on lies beyond).
const FAITH_LEAP_HALL: f64 = 41.0;
/// The height above which the host is out of the Faith-Leap trial's hall (the stone at the path's end sets its user
/// down on the floor above).
const FAITH_LEAP_ROOF: f64 = -20.0;
/// The key to the door before the Soft-Step trial's gem.
const SOFT_STEP_KEY: &str = "S_SHA_LightTrialGoalKey_c3daa5ff-0f98-4cff-adcf-cb9cf9d8f993";
/// The button that slides open the wall across the dark way through the Soft-Step trial's hall, and the wall.
const SOFT_STEP_BUTTON: &str = "S_SHA_LightTrial_SecretSlidingWallButton_815b344a-0acd-40f8-867b-c0ce1d426aaf";
/// The button that swaps which of the two moving walls across the Soft-Step trial's hall stands open (the way to the key).
const SOFT_STEP_WALLS_BUTTON: &str = "S_SHA_LightTrial_SecretDoorsButton_1802df6c-3f14-4fac-9655-9d50e3b1601e";
/// The moving wall that stands across the way to the key, shut until the walls' button swaps it.
const SOFT_STEP_MOVING_WALL: &str = "S_SHA_LightTrial_SecretDoor_001_df4c4827-5127-43cb-9f15-87631279441b";
/// The lever, in the key's room, that opens the door across the passage to the Soft-Step trial's gem door.
const SOFT_STEP_LEVER: &str = "S_SHA_LightTrial_LockedDoorLever_fffcdfa4-4e99-496f-af72-1de7d43b5ca2";
/// The door across that passage: locked, and opened by the lever alone.
const SOFT_STEP_PASSAGE: &str = "S_SHA_LightTrial_LockedDoor_95be693d-5cdd-4c07-809c-f166a649c331";
/// The wall across the dark way through the Soft-Step trial's hall.
const SOFT_STEP_WALL: &str = "S_SHA_LightTrial_SecretSlidingWall_8b379499-f6c5-479a-9e2b-2e2b51868dde";
/// The locked door before the Soft-Step trial's gem.
const SOFT_STEP_DOOR: &str = "S_SHA_LightTrial_GoalDoor_b4422935-6cb2-4390-82e1-a8d9ad3bc46b";
/// The Soft-Step trial is won.
const SOFT_STEP_OVER: Done = Done::On(TRIAL_PASSED, SOFT_STEP);
/// The wall of the Soft-Step trial is no more in the way: the key is in hand or has opened its door, or the trial is won.
const SOFT_STEP_PAST_WALL: Done = Done::Either(&Done::Either(&Done::Held(SOFT_STEP_KEY), &Done::Opened(SOFT_STEP_DOOR)), &SOFT_STEP_OVER);
/// The gem in the orthon's lair.
const ORTHON_GEM: &str = "S_SHA_TrialGem_006_7fbf6a88-bce1-49e0-a216-0cb2ce23b0eb";
/// The orthon Yurgir.
const ORTHON: &str = "S_GLO_Orthon_1dc8091d-2af6-4d33-9268-998ef266d19c";
/// The altar above the Gauntlet's shaft: one gem in it wakes the disc.
const UPPER_ALTAR: &str = "S_LOW_UpperAltar_a856b852-e53d-4b3a-bfb8-5215d9a77141";
/// The altar at the shaft's foot: three gems in it open the Nightsong's door.
const LOWER_ALTAR: &str = "S_SHA_LowerAltar_1a25fac4-dfb3-4103-91e2-e977c03681de";
/// The gems the altars take.
const UMBRAL_GEMS: [&str; 4] = [SOFT_STEP_GEM, SELF_SAME_GEM, FAITH_LEAP_GEM, ORTHON_GEM];
/// The disc is awake.
const DISC_UNLOCKED: &str = "SHA_Upper_State_DiscUnlocked_4b056ce5-e145-4d90-8451-0ff502e11898";
/// The Nightsong's door is open.
const NIGHTSONG_OPEN: &str = "SHA_Trials_Event_UnlockNightsongChamber_8e857d0c-990b-4029-aa28-f5b935fb8c0f";
/// The pool behind the Nightsong's door: the way into the Shadowfell.
const SHADOWFELL_POOL: &str = "S_SHA_NightsongPrison_ShadowfellEntranceHelper_1fc893ad-277f-4bb3-914c-9bdef4ff0385";
/// The Silent Library's book whose setting on the plaque opens the way to the spear.
const LIBRARY_BOOK: &str = "S_SHA_SilentLibrary_SharranBook_005_40036615-8ed4-45cd-b554-4403bb1f6834";
/// The plaque it is set on.
const PLAQUE: &str = "S_SHA_BookPlaque_906234ec-0dbb-48dc-ae60-74d27e6b07cc";
/// The scroll room's door.
const SCROLL_DOOR: &str = "S_SHA_SilentLibrary_ScrollRoomDoor_3c059324-cb77-4cb2-8917-ad553f9a64d0";
/// The button that opens it.
const SCROLL_BUTTON: &str = "S_SHA_SilentLibrary_ScrollRoomDoorButton_7b0d1404-7908-4f41-93fc-61d8fe137354";
/// The secret door stands open, or the spear is past needing it.
const LIBRARY_IN: Done = Done::Either(&Done::Flag("SHA_SilentLibrary_State_SecretDoorOpened_2c300a57-0b71-4dc5-9a4f-7290cad0c9bc"), &HAS_SPEAR);
/// The Spear of Night, in the Silent Library.
pub(super) const NIGHT_SPEAR: &str = "S_SHA_NightSpear_b2454f89-dc53-48a6-a8cd-92c7a380a6a8";
/// The spear is with the party (or the Nightsong's fate is past caring for it, or it is not there to take: the pool's gate asks for it).
const HAS_SPEAR: Done = Done::Either(&Done::Held(NIGHT_SPEAR), &Done::Either(&Done::Flag(IN_THE_SHADOWFELL), &Done::Either(&Done::Flag(NIGHTSONG_FATE), &Done::GivenUp("take the Spear of Night"))));
/// Down the shaft again, or gone on into the Shadowfell since.
const BACK_DOWN: Done = Done::Either(&Done::Below(SHAFT_MIDWAY), &Done::Either(&Done::Flag(IN_THE_SHADOWFELL), &Done::Flag(NIGHTSONG_FATE)));
/// The portal out of the Shadowfell, there once the Nightsong's fate is decided.
const SHADOWFELL_EXIT: &str = "S_SHA_NightsongPrison_ExitPortal_3e872c6c-95d1-47ef-85b5-bfa835ebb525";
/// The host is not in the Shadowfell (the flag is set once anyone of the party is: the host, left at the pool by its first use, called the three back for ever).
const OUTSIDE: Done = Done::Either(&Done::Unset(IN_THE_SHADOWFELL), &Done::Far(SHADOWFELL_EXIT, 450.0));
/// One of the party has been in the Shadowfell.
const IN_THE_SHADOWFELL: &str = "SHA_NightsongPrison_State_PlayerEnteredPrison_f2cbe7cf-5223-4522-a649-879d08638282";
/// The Nightsong's fate is decided.
const NIGHTSONG_FATE: &str = "SHA_NightsongPrison_State_NightsongFateDecided_4a61bbda-83ef-2738-e366-d3d3a4fa75e3";
/// The Nightsong was killed for good.
const NIGHTSONG_KILLED: &str = "SHA_NightsongPrison_Event_PermanentlyKillNightsong_097792de-6bd1-e7c9-77d3-fe6419e3170a";
/// The party stood against the necromancer.
const NECROMANCER_BETRAYED: &str = "SHA_NightsongPrison_State_PlayerBetrayedNecro_ed6e37a5-ea65-cf0b-f70b-8e9e2a7e4ed2";
/// The necromancer Balthazar.
const NECROMANCER: &str = "S_SHA_Necromancer_53651a9f-7ea8-444f-ba2d-224390b72f7d";
/// The Nightsong.
const NIGHTSONG: &str = "S_GLO_Nightsong_6c55edb0-901b-4ba4-b9e8-3475a8392d9b";
/// The stone on the disc that sends it down the shaft.
const DISC_DOWN: &str = "S_SHA_Disc_ControlStone_Nightsong_ec5dd167-4149-4bf0-a1d5-7c533ec802b1";
/// The stone on the disc that sends it up the shaft.
const DISC_UP: &str = "S_SHA_Disc_ControlStone_Entrance_23c55a79-46b1-4495-b78e-9a2b72839f4d";
/// The stone at the shaft's head that calls the disc up.
const DISC_CALL: &str = "S_SHA_Disc_SummonStone_Entrance_c6487f7b-8dc3-42ac-8e63-b3534be96281";
/// The stone at the shaft's foot that calls the disc down there: it tells the disc that it waits below.
const DISC_CALL_BELOW: &str = "S_SHA_Disc_SummonStone_Nightsong_0a57dca7-ae54-496a-b124-4620c3f458d1";
/// Done when the disc ride was given up: what lies at the shaft's foot (the Nightsong's door, the pool, the Nightsong) is out of
/// the party's reach then, and no step there is tried (each trapped the party three times over).
const NO_DISC: Done = Done::GivenUp("ride the disc down the Gauntlet's shaft");
/// Done when the party is up out of the shaft again for Isobel, she is saved or given up, or the door is not open.
const UP_FOR_ISOBEL: Done =
    Done::Either(&Done::Above(SHAFT_MIDWAY), &Done::Either(&ISOBEL_SAVED, &Done::Either(&Done::Unset(NIGHTSONG_OPEN), &Done::Either(&NO_DISC, &Done::GivenUp("save Isobel before the Shadowfell")))));
/// Done when every one of the party is in the Shadowfell (the pool sends the others at its first use, and the one who used it has
/// to step in again himself: left behind, he stood outside while the three fought without him).
const ALL_IN_THE_SHADOWFELL: Done = Done::Either(&NO_DISC, &Done::Either(&Done::AllNear(SHADOWFELL_EXIT, 450.0), &Done::Flag(NIGHTSONG_FATE)));
/// Done when the library's marked book was given up (no way led to it): the steps after it need it, or the room it opens.
const NO_LIBRARY: Done = Done::GivenUp("take the library's marked book");
/// The necromancer is no matter (any more): the host is not where he waits, he is dead, or the Nightsong's fate is decided.
const NO_NECROMANCER: Done = Done::Either(&OUTSIDE, &Done::Either(&NO_DISC, &Done::Either(&Done::Dead(NECROMANCER), &Done::Flag(NIGHTSONG_FATE))));
/// The Nightsong's fate decided (freed, or killed): the towers' storm may begin.
const NIGHTSONG_SETTLED: Done = Done::Flag(NIGHTSONG_FATE);
/// The mausoleum's temple teleporter: the way down into the Gauntlet of Shar.
const TEMPLE_TELEPORTER: &str = "S_SHA_Mausoleum_TempleTeleporter_d2cf7c3d-d9bb-4ae4-8764-d7e95b62a6b7";
/// The box at the disc's head station, in the Gauntlet's heart.
const DISC_BOUNDS: &str = "S_SHA_Disc_Bounds_ed943df3-d3ca-43e4-890f-4ef9bd30faa1";
/// A height between the shaft's head and its foot.
const SHAFT_MIDWAY: f64 = -40.0;
/// A rat of the temple, by the door the party came in through.
const RAT_BY_THE_DOOR: &str = "S_SHA_LastJusticiar_Rat_Extinguisher_994e54d3-d40a-4381-be80-7dddc6ac8b6d";
/// Another, on guard in the hall behind it.
const RAT_ON_GUARD: &str = "S_SHA_LastJusticiar_Rat_Guard_002_b72a495b-d570-4b7e-bbf9-3ac57ea175ba";
/// The rat the others send to talk.
const RAT_ENVOY: &str = "S_SHA_LastJusticiar_Rat_Diplorat_ab07a441-2d97-493a-b516-7a4094877303";
/// A place the rats watch, by the temple's waypoint: their envoy comes forth to who stands there.
const RATS_PARLEY: &str = "S_SHA_LastJusticiar_NegotiationArea_000_4245d3a0-9469-4c11-9fb4-eed3b22af177";
/// The rats' lair: who walks in is given their last word.
const RATS_LAIR: &str = "S_SHA_LastJusticiar_UltimatumDialogTrigger_2da51c13-8e94-4da2-aef0-9a0802d7b335";
/// The last justiciar, who hides as the rats.
const LAST_JUSTICIAR: &str = "S_SHA_LastJusticiar_594ba359-ce55-4b54-9efc-94eca306c540";
/// The rats have seen one of theirs killed.
const RATS_PANICKED: &str = "SHA_LastJusticiar_State_RatsPanicked_f9d36246-2278-4905-bea1-1452a30cdce7";
/// The rats hide and send their envoy.
const RATS_NEGOTIATION: &str = "SHA_LastJusticiar_State_RatsNegotiation_ae2cc45a-dd79-452c-ad7e-311d867b151d";
/// The rats call the party to their lair.
const RATS_ULTIMATUM: &str = "SHA_LastJusticiar_State_Ultimatum_05b19df2-2521-4fca-a540-41103a267d32";
/// The rats fight.
const RATS_HOSTILE: &str = "SHA_LastJusticiar_State_Hostile_ed6bc07d-6041-49c3-9fc5-bc604bc8543b";
/// The last justiciar stands there himself.
const JUSTICIAR_APPEARED: &str = "SHA_LastJusticiar_State_JusticiarAppeared_1bb2fe4b-2c35-48d8-93ed-3e9e834557f6";
/// The last justiciar is dead.
const JUSTICIAR_KILLED: &str = "SHA_LastJusticiar_State_KilledJusticiar_95b1ac4a-c978-3288-a192-d294b70229c4";
/// The party made its peace with the rats (and the justiciar is not to be had).
const RATS_TRUCE: &str = "SHA_LastJusticiar_State_PlayerTruce_1d54b03b-926a-c36d-7480-e29659f6c506";
/// The party took the rats' treasure for its peace.
const RATS_SHARING: &str = "SHA_LastJusticiar_State_SharedTreasure_bbd04557-5cae-4802-aa7e-9cb86af7b698";
/// The rats fight, or what comes after.
const RATS_AT_WAR: Done = Done::Either(&Done::Flag(RATS_HOSTILE), &Done::Either(&Done::Flag(JUSTICIAR_APPEARED), &Done::Flag(JUSTICIAR_KILLED)));
/// The rats call the party to their lair, or what comes after.
const RATS_CALLING: Done = Done::Either(&Done::Flag(RATS_ULTIMATUM), &RATS_AT_WAR);
/// The rats send their envoy, or what comes after.
const RATS_TALKING: Done = Done::Either(&Done::Flag(RATS_NEGOTIATION), &RATS_CALLING);
/// The rats have seen one of theirs killed, or what comes after.
const RATS_AFRAID: Done = Done::Either(&Done::Flag(RATS_PANICKED), &RATS_TALKING);
/// The orthon is defeated.
const ORTHON_DEFEATED: &str = "SHA_Orthon_State_Defeated_f9b8bab6-c2ce-4051-9a3f-5b6c7846ff34";
/// The answers that keep the talk with the orthon peaceful (his contract is with the last justiciar, not the party).
const ORTHON_ANSWERS: &[&str] = &["justiciar is dead", "killed the last", "last justiciar", "justiciar", "contract", "help you", "no quarrel", "peace", "leave"];
/// The shadows that watch the Soft-Step trial's hall.
const SOFT_STEP_SHADOWS: [&str; 2] = ["S_SHA_LightTrial_Shadow_000_fb9095d7-e399-4cdb-b90a-e4dba3451882", "S_SHA_LightTrial_Shadow_001_f4ef2c8e-02fd-4382-a395-4bebc674881d"];
/// The statue of the Self-Same trial.
const SELF_SAME: &str = "S_SHA_MentalTortureTrial_98811843-1086-4931-a3bd-3fef817347fe";
/// The stone at the end of the Self-Same trial's hall.
const SELF_SAME_END: &str = "S_SHA_MentalTortureTrial_Goal_d2476415-7639-480e-b7da-7afa8c71e4b6";
/// The Self-Same trial's gem.
const SELF_SAME_GEM: &str = "S_SHA_TrialGem_001_3c29b3b3-65ec-4d47-b689-e5eca053602b";
/// The statue of the Soft-Step trial.
const SOFT_STEP: &str = "S_SHA_ObjectOfDarknessTrial_3892d0a6-24f4-402e-8b51-03ba8cfb4429";
/// The Soft-Step trial's gem.
const SOFT_STEP_GEM: &str = "S_SHA_TrialGem_000_5e3d0d3b-6fcf-48b8-a10c-580ff4efd1ff";
/// The flag a trial's statue carries while its trial runs.
const TRIAL_BEGUN: &str = "SHA_Trials_State_TrialInProgress_87772420-50d7-4937-85ec-95c42fd9fd14";
/// The flag a trial's statue carries once its trial is won.
const TRIAL_PASSED: &str = "SHA_Trials_Event_TrialPassed_a2bf1d24-4f81-4bae-ac3f-68a5760d122c";
/// Answers that begin a trial at its statue.
const TRIAL_ANSWERS: &[&str] = &["offer", "blood", "begin", "trial"];

/// The door to the roof of Moonrise Towers.
const ROOF_DOOR: &str = "S_MOO_RoofAccessDoor_0eca4cd0-6fa5-421f-80e9-446c2b758606";
/// The fight on the roof has begun.
const ROOF_FIGHT_BEGUN: &str = "MOO_Assault_Event_BossFightDialogStarted_24b45396-35af-443a-f2fb-8671104ceebd";
/// Ketheric Thorm, the towers' master.
const KETHERIC: &str = "S_MOO_Ketheric_e9918f3e-5b87-40a3-a9bd-61545151573f";
/// Ketheric has gone down into the colony from the roof.
const KETHERIC_FLED: &str = "MOO_Assault_Event_KethericTeleportedAway_ba71e8cd-8922-61a4-a2ff-8c5f5ff8aac6";
/// Ketheric is dead.
const KETHERIC_DEAD: &str = "GLO_Ketheric_State_Dead_668558ed-0052-0777-64f7-a8a197c40cc5";
/// The roof's fight is over: he went below, or what came after.
const KETHERIC_GONE_BELOW: Done = Done::Either(&Done::Flag(KETHERIC_FLED), &Done::Either(&Done::Flag(IN_COLONY), &Done::Flag(KETHERIC_DEAD)));
/// The hole in the roof that leads down into the colony.
const ROOF_HOLE: &str = "S_MOO_TentaclelessTeleporter_c29cec63-82da-4579-b11d-75a5a08bbe1b";
/// The party is in the colony under the towers.
const IN_COLONY: &str = "COL_PartyProgress_EnteredColony_666abe92-f197-4c38-85a8-d879a9e258b6";
/// The control on the colony's lift, and the buttons that call it up and down.
const COLONY_LIFT: &str = "S_COL_Elevator_Controller_38c76a3f-beaf-417b-be7e-62773c705c8f";
/// The button that calls the colony's lift up.
const COLONY_LIFT_UP: &str = "S_COL_Elevator_Controller_Up_9d984a5b-a8b5-47e0-b4a0-f7b559f6d401";
/// The button that calls the colony's lift down.
const COLONY_LIFT_DOWN: &str = "S_COL_Elevator_Controller_Down_3caa8daf-2cf4-4f16-9f35-7398063cd7b6";
/// The door of the hall where Ketheric stands with the other two chosen.
const SHOWDOWN_DOOR: &str = "S_COL_KethericShowdown_Door_378bd363-b818-4326-9883-d5a9cd5a1fcc";
/// How near that door the host is once the lift has taken the party down to its floor.
const COLONY_DEPTHS: f64 = 70.0;
/// How far from that door the colony reaches at most (the towers above are farther off on the level's map).
const COLONY_WIDE: f64 = 350.0;
/// The party stands before the three chosen.
const SHOWDOWN_BEGUN: &str = "COL_KethericShowdown_State_Started_33489af3-23b7-4340-bbf6-19033c9dae03";
/// The pod in the colony's tadpole chamber that holds Mizora, Wyll's patron (its control panel frees her or kills her).
const MIZORA_POD: &str = "S_COL_TadpoleChamber_Thralls_Pod_003_b051e95c-8a5d-4cf3-badd-5c9112cb5739";
/// She was freed.
const MIZORA_SAVED: &str = "COL_MizorasRescue_State_SavedMizora_148bcec2-5367-2b72-3c93-29fb32fc0181";
/// She was killed, and Wyll with her: the save before is loaded.
const MIZORA_KILLED: &str = "COL_MizorasRescue_State_KilledMizora_55d5833a-c07d-3461-8c88-a98da5207674";
/// Wyll is of the company.
const WYLL_ON_TEAM: &str = "GLO_Origin_PartOfTheTeam_Wyll_24e24ca7-3446-440b-b645-19404845e108";
/// Nothing more to do for her: freed, or Wyll is none of the company (his pact is all she is to the party).
const MIZORA_SETTLED: Done = Done::Either(&Done::Flag(MIZORA_SAVED), &Done::Unset(WYLL_ON_TEAM));
/// A height between the colony's upper halls (about 11 to 17) and its depths (about -44), where its lift goes.
const COLONY_MIDWAY: f64 = -15.0;
/// Ketheric's Netherstone.
const NETHERSTONE: &str = "S_COL_CrownController_Ketheric_06b8891b-e71c-423b-8482-2680c3c16a4d";
/// The scene that follows the stone's taking is over: the way out of the colony is there.
const DEBRIEFED: &str = "SCE_Debrief_State_Setup_0ebc6b35-0f07-4a73-b6b8-9782ecbcaccf";
/// The portal out of the colony.
const COLONY_PORTAL: &str = "S_SCE_Portal_ce5f1b20-6e3b-4fe9-9137-8c4ea3d025af";
/// The flags set once Halsin, Jaheira and Minthara travel with the party (the origin companions').
const HALSIN_IN_PARTY: &str = "ORI_Halsin_State_IsInParty_9a3ea4cd-3a44-40f7-9d63-2b29bdb28725";
/// Jaheira's.
const JAHEIRA_IN_PARTY: &str = "ORI_Jaheira_State_IsInParty_1b86aa78-a2db-4faa-b4a6-c5591c03bac9";
/// The flags set while each later companion is of the party's company (in the party or waiting in camp: "Meet me at
/// camp" recruits as well as "Join me now", and a recruit step that asked for the party alone stood waiting).
const HALSIN_ON_TEAM: &str = "GLO_Origin_PartOfTheTeam_Halsin_77382f4f-8302-4642-b6ba-6f0bc8acf5c3";
/// Jaheira's.
const JAHEIRA_ON_TEAM: &str = "GLO_Origin_PartOfTheTeam_Jaheira_d7d29efe-70bb-47c2-9db3-bc8a10347bc6";
/// Minthara's.
const MINTHARA_ON_TEAM: &str = "GLO_Origin_PartOfTheTeam_Minthara_fa0e4e0b-08f9-4094-bfed-5205481c683c";
/// Set while she is in the party.
const MINTHARA_IN_PARTY: &str = "ORI_Minthara_State_IsInParty_766b8981-eb17-3ec5-5d30-2626509c550f";

// The visit to Moonrise before the assault, for Minthara, held in its prison (Act2_MOO_MintharaFate): freed and walked out
// they go to the camp; once the Nightsong's fate is decided the prison is cleared out and they are lost.
/// Where the guards at the towers' bridge ask the party who it is.
const MOONRISE_GATE: &str = "S_MOO_EntranceSpotBox_c61282a8-def0-4a81-8085-84f366db0a76";
/// Set once they have let the party in.
const MOONRISE_ADMITTED: &str = "MOO_EntranceCheckpoint_AllowedIn_eaac9acc-ec76-fb91-edc4-a694fc9c8156";
/// Where the towers' master's judgement is held (walking in is how the party is received).
const JUDGEMENT_HALL: &str = "S_MOO_ExecutionArea_12abecc1-49d4-4253-a435-01d82d00abda";
/// Set once the judgement is over.
const JUDGEMENT_OVER: &str = "MOO_GroundFloor_State_ExecutionOver_1560c0ae-5fec-4e7c-a6e7-35e9c33bbbeb";
/// The stairs down to the prison, in the antechamber west of the judgement hall (not the docks' door: no walk joins the docks to the hall, and Minthara was lost for it).
const PRISON_DOOR: &str = "S_MOO_StairsToPrison_78b1cd2c-0edb-441d-a389-6163ba7dba48";
/// The mind flayer's servant at work on Minthara.
const MIND_TORTURER: &str = "S_MOO_MindTorturer_001_480b89b1-ae6c-46e7-ad79-1b3babe3655e";
/// Where Minthara, following, takes their leave of the towers.
const DROW_ESCAPE: &str = "S_MOO_DrowEscapeArea_b2805435-6f50-4f8b-afa4-a1370e8f1fc6";
/// Set while they follow the party out.
const DROW_FOLLOWING: &str = "MOO_MintharaFate_State_Following_f745cd7c-b3e6-cca7-10f3-a68efc02c4d3";
/// Set once their mind was broken (nothing mends it: the save before is loaded).
const DROW_PACIFIED: &str = "MOO_MintharaFate_State_Pacified_bddd4113-9486-84fe-a88b-70ad9d87d00c";
/// Set once they have gone to the camp.
const DROW_TO_CAMP: &str = "MOO_MintharaFate_State_ToCamp_4e0701b1-c16d-4017-8be6-5781c3c682f4";
/// Set once the towers have turned on the party (the save before is loaded).
const MOONRISE_OUTCAST: &str = "MOO_MoonriseTower_State_Outcast_93565546-9052-4776-8563-2a1aca8d899e";
/// Nothing more to do for them there: in the camp (the first flag goes out after a night there) or the party, dead, or too late.
const DROW_SETTLED: Done = Done::Either(&Done::Flag(DROW_TO_CAMP), &Done::Either(&Done::Flag(MINTHARA_ON_TEAM), &Done::Either(&Done::Dead(MINTHARA), &Done::Flag(NIGHTSONG_FATE))));
/// The steps of that visit inside the towers, where the party is let be though it is kept out of them otherwise.
pub(crate) const MOONRISE_VISIT: [&str; 5] =
    ["present the party at Moonrise's gate", "see the judgement in Moonrise's hall", "go down to Moonrise's prison", "free Minthara from the mind's torturer", "walk Minthara out of Moonrise"];
/// Answers that lose a companion who is asked along (a refusal, a threat, a farewell).
const ASKED_ALONG_AVOID: &[&str] = &["leave", "not yet", "no thanks", "attack", "kill", "send you away", "go away", "stay behind"];
/// The road out of the cursed lands, to Baldur's Gate.
const ACT_EXIT: &str = "S_TWN_ActExit_4df293a7-c9b7-4be4-b4a9-42400ddbe209";

/// Gerringothe Thorm, the toll collector in Reithwin's tollhouse.
const TOLL_COLLECTOR: &str = "S_TWN_Tollhouse_TollhouseMaster_3b460226-8ca2-4bbc-9bd7-8bb947aa2c06";
/// The tollhouse is done with: she let go of her toll, or she and her faces fell.
const TOLLHOUSE_OVER: Done = Done::Either(
    &Done::Flag("TWN_Tollhouse_State_Safe_35ef29da-a7d1-435f-9fd9-7a03f828a903"),
    &Done::Either(&Done::Flag("TWN_Tollhouse_State_PeacefulResolution_2eb42178-c700-4742-9325-8fef38ed46ca"), &Done::Dead(TOLL_COLLECTOR)),
);
/// The one-time journey back to the first act's lands, made before the Shadowfell: stepping into its pool sets
/// `Act2_PointOfNoReturnReached` (a compound of `SHA_NightsongPrison_State_PlayerEnteredPrison`, Act2_SHA_NightsongPrison.txt),
/// and with it the wilderness and the Mountain Pass are gone from the map for good (`_Gustavs_Little_Helpers.txt`:
/// `PROC_LevelBecameUnreachable`). Found on 2026-12-11: a party at Moonrise's gate was shown no waypoint of them. Once
/// the journey is made, or given up, a gate of the cursed lands that finds the party short is gone on short, not taken
/// back by older saves (see `progress`): what both acts' lands hold has then been had.
pub(crate) const TRIP: &str = "go back to the first act's lands for all they still hold";

/// The journey on from the wilderness to the Mountain Pass, for what the pass and its crèche still hold, before the way
/// back (a party of level 7 had seen 39 parts of the pass).
pub(super) const ON_TO_THE_PASS: &str = "go on to the Mountain Pass for all it still holds";
/// A waypoint of the Mountain Pass.
const PASS_WAYPOINT: &str = "Trielta Crags";
/// The names of the ways back from the wilderness and from the Mountain Pass.
pub(super) const WILDERNESS_BACK: &str = "go back to the cursed lands from the wilderness";
/// The waypoint the ways back travel to.
pub(super) const BACK_TO: &str = "Last Light Inn";
/// The way back from the Mountain Pass.
pub(super) const PASS_BACK: &str = "go back to the cursed lands from the Mountain Pass";

/// The way back to the cursed lands from the wilderness, once the journey to it is made and nothing there is left but the
/// road on (taken up by [`super::progress::objective_now`], and last in the line, so that the walkthrough as it stands
/// is not changed by it).
const BACK_FROM_WILDERNESS: Objective = plain(WILDERNESS_BACK, "WLD_Main_A", Goal::Travel(BACK_TO), Done::LeftLevel("WLD_Main_A"));
/// The journey on to the Mountain Pass from the wilderness, by the map (where the map shows no waypoint of the pass, by
/// the road's own teleporter: see `orders`), once.
const TO_THE_PASS: Objective = Objective { once: true, ..plain(ON_TO_THE_PASS, "WLD_Main_A", Goal::Travel(PASS_WAYPOINT), Done::LeftLevel("WLD_Main_A")) };
/// The same from the Mountain Pass: by the map, whatever the pass asks of a party that came by.
const BACK_FROM_PASS: Objective = plain(PASS_BACK, "CRE_Main_A", Goal::Travel(BACK_TO), Done::LeftLevel("CRE_Main_A"));

/// The stretch, in order.
pub(super) const LINE: &[Objective] = &[
    // (No journey back to the first act's lands on arriving: made at once, it found nothing the passes there would walk,
    // and the way back to these lands, whose first waypoint was not found yet, was the whole road again. The one made for
    // Karlach comes later, below.)
    // (GLO_Pixie.txt: the pixie's ward ends when the party leaves these lands, and her bell calls her back. Rung
    // before anything else here: without the ward the curse wears the party down, and much of what follows takes
    // the ward for granted. She wants her rhyme said, "Oh, my lovely Dolly thrice ...": nothing else moves her.)
    Objective {
        prefer: &["lovely dolly thrice", "dolly dolly dolly"],
        ..plain("ring the pixie's bell for her ward", "SCL_Main_A", Goal::Use(PIXIE_BELL), Done::Either(&Done::Flag(PIXIE_WARD), &Done::Lacks(PIXIE_BELL)))
    },
    // Act 2 (SCL_Main_A): the shadow-cursed lands. Act2_SCL_Drider.txt: the drider's convoy carries the moonlantern
    // that crosses the town's blight, a pixie caught inside it. A party that walks the road in from the pass alone
    // brings the convoy to its ambush spot, and the drider speaks to whoever stands there (SCL_Drider_PlayersAmbush):
    // a True Soul may follow him, fight him, or cow him into laying the lantern down and walking on without it, two
    // rolls of intimidation (a barbarian's with advantage) against 14. A convoy the party walks past without a word
    // goes on to wait, hostile, at the blight's edge, seven strong: so this comes first of all, and a roll that fails
    // is taken back as a player takes it back, by the save made on arriving.
    // (First to the spot the convoy comes by: walking the road there is what brings it out.)
    Objective {
        prefer: DRIDER_ANSWERS,
        avoid: DRIDER_AVOID,
        undo: &[CONVOY_HOSTILE, CONVOY_GONE],
        ..plain(
            "meet the drider's convoy on the road",
            "SCL_Main_A",
            Goal::Reach(AMBUSH_SPOT, 2.0),
            Done::Either(&Done::Flag(CONVOY_FOUND), &Done::Either(&Done::Dead(DRIDER), &Done::Flag(PIXIE_WARD))),
        )
    },
    Objective {
        prefer: DRIDER_ANSWERS,
        avoid: DRIDER_AVOID,
        undo: &[CONVOY_HOSTILE, CONVOY_GONE],
        unsaved: true,
        ..plain("talk the drider out of his lantern", "SCL_Main_A", Goal::Talk(DRIDER), Done::Either(&Done::Flag(LANTERN_GIVEN), &Done::Either(&Done::Dead(DRIDER), &Done::Flag(PIXIE_WARD))))
    },
    // GLO_Pixie.txt: the pixie in the lantern speaks as it is picked up; freed and asked, she wards the whole party
    // against the curse, the town's blight too, for as long as it stays in these lands. (Here for the lantern laid
    // down; the one fought for is taken further down.)
    Objective {
        prefer: PIXIE_ANSWERS,
        avoid: &["keep you", "stay in"],
        ..plain("take the lantern the drider laid down and free its pixie", "SCL_Main_A", Goal::Take(MOONLANTERN), Done::Either(&Done::Flag(PIXIE_WARD), &Done::Unset(LANTERN_GIVEN)))
    },
    // The Last Light Inn (Act2_HAV_EnteringHaven.txt): Jaheira holds the party at the gate until it has talked its
    // way in.
    Objective {
        prefer: &["artefact", "not your enemy", "mean no harm", "truth"],
        ..plain(
            "enter the Last Light Inn",
            "SCL_Main_A",
            Goal::Reach(JAHEIRA, 5.0),
            Done::Either(&Done::Flag("HAV_EnteringHaven_State_GainedAccess_07c776da-353a-9050-e9be-c42d51a99412"), &Done::Flag(ISOBEL_TAKEN)),
        )
    },
    // (A party the pixie already wards has no need of the blessing, and leaves Isobel be for now: the talk brings
    // Marcus, 126 hit points strong, and his ghouls down on her at once; a party of level 4 lost her within a
    // minute, and the inn with her, whose every defender then turned on it. To do before the Shadowfell, by a
    // stronger party: she dies when the party enters it with her unsaved.)
    // Act2_HAV_TakingIsobel.txt: Isobel's blessing keeps the curse off the party outside the inn (not in the town's
    // blight), and the Harpers at the bridge only take a blessed party along. Marcus comes for her as that
    // conversation ends, with six winged ghouls, and strikes her first: so before it she is warded (a warding bond
    // halves what she takes for the day, a sanctuary turns the first blows away from her).
    Objective {
        // (No "moonrise": an offer to bring her to Ketheric at Moonrise Towers is the other side's.)
        prefer: &["protect", "blessing", "curse"],
        avoid: ISOBEL_BETRAYED,
        guard: &[ISOBEL],
        focus: &[MARCUS],
        wards: &["Target_WardingBond", "Target_Sanctuary"],
        rested: true,
        ..plain("ask Isobel for her blessing", "SCL_Main_A", Goal::Talk(ISOBEL), Done::Either(&Done::Flag(ISOBEL_BLESSED), &ISOBEL_LEFT_BE))
    },
    // The inn stands only if Marcus and every one of his ghouls fall before she does
    // (Act2_HAV_TakingIsobel_Capture.txt); when she falls its people turn on the party, the shadows lay siege to
    // it, and the story goes on without them.
    Objective {
        prefer: ISOBEL_STOOD_BY,
        avoid: ISOBEL_BETRAYED,
        guard: &[ISOBEL],
        focus: &[MARCUS],
        undo: &[ISOBEL_TAKEN],
        ..plain("defend Isobel", "SCL_Main_A", Goal::Talk(ISOBEL), Done::Either(&Done::Flag(ISOBEL_DEFENDED), &ISOBEL_LEFT_BE))
    },
    // A party without the lantern still has the Harpers' way to it, where the story left it open: a party that
    // walked the road into these lands before meeting any Harper has brought the convoy out alone (the Harpers'
    // offer is then gone from their talk: SCL_Drider_HarpersAtInn). Else the Harpers go to the bridge once Isobel or
    // Jaheira has spoken of the way to Moonrise, offer the ambush to a party that has Isobel's blessing, and spring
    // it, four of them beside the party, when spoken to at its place.
    Objective {
        prefer: &["moonrise", "lantern", "harpers", "ambush", "plan", "help"],
        ..plain("take the Harpers' mission", "SCL_Main_A", Goal::Talk(JAHEIRA), Done::Either(&Done::Flag("SCL_Drider_State_HarpersWaitingAtBridge_94c5a554-2eee-470c-ab0a-c69264a25eb0"), &NO_HARPERS))
    },
    Objective { optional: true, ..plain("buy from Last Light's traders", "SCL_Main_A", Goal::Shop(shops::LAST_LIGHT), Done::GivenUp("buy from Last Light's traders")) },
    Objective {
        prefer: &["lead the way", "ambush", "join", "help", "ready", "with you"],
        avoid: &["side with the drider", "warn", "wait here", "too late", "need time"],
        ..plain("ambush the drider with the Harpers", "SCL_Main_A", Goal::Talk(BRANTHOS), Done::Either(&Done::Dead(DRIDER), &NO_HARPERS))
    },
    // The lantern of a drider fallen in the ambush (or laid down) is taken before anything else of these lands is walked.
    Objective {
        prefer: PIXIE_ANSWERS,
        avoid: &["keep you", "stay in"],
        needs: Some(&Done::Either(&Done::Dead(DRIDER), &Done::Flag(LANTERN_GIVEN))),
        ..plain("take the fallen drider's moonlantern and free its pixie", "SCL_Main_A", Goal::Take(MOONLANTERN), Done::Flag(PIXIE_WARD))
    },
    // The lands the curse does not shut, once the party walks them warded.
    Objective { optional: true, needs: Some(&WARDED), ..plain("explore the shadow-cursed lands", "SCL_Main_A", Goal::Explore, Done::GivenUp("explore the shadow-cursed lands")) },
    // (Every enemy left in it, for its experience.)
    Objective {
        optional: true,
        needs: Some(&WARDED),
        ..plain("hunt down what is left in the shadow-cursed lands", "SCL_Main_A", Goal::Hunt, Done::GivenUp("hunt down what is left in the shadow-cursed lands"))
    },
    // The drider (level 6, with a convoy of goblins) and what lies beyond are meant for a party of level 5 and more,
    // the temple under the town for one of level 6: experience first, from what these lands hold that the party can
    // take on.
    Objective { optional: true, needs: Some(&WARDED), ..plain("gain experience in the shadow-cursed lands", "SCL_Main_A", Goal::Hunt, Done::PartyLevel(6)) },
    // Without the Harpers: the convoy comes to its ambush spot for a party that walks into the road alone, and is
    // fought there for the lantern.
    plain("find the drider's convoy", "SCL_Main_A", Goal::Reach(CONVOY_ALONE, 3.0), Done::Either(&Done::Flag(CONVOY_FOUND), &Done::Dead(DRIDER))),
    // A convoy that was not talked out of its lantern (it went on unseen, or the talk was given up) waits, hostile,
    // at the edge of the town's blight, and there it only fights: two goblins, an archer, a worg and two half-orcs
    // of little life, and the drider of much. The party goes in rested, and strikes the weak ones down first (each
    // one down is blows the party is spared; the drider last).
    Objective {
        rested: true,
        guard: &[crate::play::story::HOST],
        wards: &["Target_Bless"],
        ..plain("fight the drider's convoy for his lantern", "SCL_Main_A", Goal::Attack(DRIDER), Done::Either(&Done::Dead(DRIDER), &Done::Flag(LANTERN_GIVEN)))
    },
    Objective { prefer: PIXIE_ANSWERS, avoid: &["keep you", "stay in"], ..plain("take the drider's moonlantern and free its pixie", "SCL_Main_A", Goal::Take(MOONLANTERN), Done::Flag(PIXIE_WARD)) },
    // (Warded, the town is walked: its House of Healing's nurse sells while the house is at peace, before the town's hunts. Never gone
    // back to once the Nightsong is free.)
    Objective {
        optional: true,
        ..plain("buy from the House of Healing's nurse", "SCL_Main_A", Goal::Shop(shops::REITHWIN), Done::Either(&Done::GivenUp("buy from the House of Healing's nurse"), &Done::Flag(NIGHTSONG_OPEN)))
    },
    // The visit to Moonrise, while the Nightsong is yet held: in by the front, the judgement watched, down to the prison
    // by its stairs, Minthara freed from their torturer and walked out. Nothing is struck, taken or opened that the
    // towers' own would see; if they turn on the party the save is loaded.
    Objective {
        optional: true,
        rested: true,
        prefer: &["in her name", "true soul", "absolute"],
        avoid: &["take your head", "attack", "fight"],
        undo: &[MOONRISE_OUTCAST],
        ..plain(MOONRISE_VISIT[0], "SCL_Main_A", Goal::Reach(MOONRISE_GATE, 3.0), Done::Either(&Done::Flag(MOONRISE_ADMITTED), &DROW_SETTLED))
    },
    Objective {
        optional: true,
        prefer: &["release them", "free them", "loyal servant", "watch and say nothing"],
        avoid: &["fight me", "kill her", "beg! choke!", "split yourselves"],
        undo: &[MOONRISE_OUTCAST],
        ..plain(MOONRISE_VISIT[1], "SCL_Main_A", Goal::Reach(JUDGEMENT_HALL, 4.0), Done::Either(&Done::Flag(JUDGEMENT_OVER), &DROW_SETTLED))
    },
    // (The towers' traders sell while the party walks them as one of the cult's own: the halberd that guards its bearer, the bow
    // that burns, the drow's potions.)
    Objective {
        optional: true,
        ..plain("buy from Moonrise's traders", "SCL_Main_A", Goal::Shop(shops::MOONRISE), Done::Either(&Done::GivenUp("buy from Moonrise's traders"), &Done::Unset(MOONRISE_ADMITTED)))
    },
    trip::FARM,
    Objective {
        optional: true,
        undo: &[MOONRISE_OUTCAST],
        ..plain(MOONRISE_VISIT[2], "SCL_Main_A", Goal::Use(PRISON_DOOR), Done::Either(&Done::Near(MIND_TORTURER, 80.0), &Done::Either(&Done::Flag(DROW_FOLLOWING), &DROW_SETTLED)))
    },
    Objective {
        optional: true,
        rested: true,
        prefer: &["handle this prisoner", "reshaped her", "fake obedience", "strike the guards down", "putting a stop", "come. we'd better move"],
        avoid: &["erase her", "finish her", "wait here"],
        guard: &[MINTHARA],
        undo: &[DROW_PACIFIED, MOONRISE_OUTCAST],
        ..plain(MOONRISE_VISIT[3], "SCL_Main_A", Goal::Talk(MIND_TORTURER), Done::Either(&Done::Flag(DROW_FOLLOWING), &DROW_SETTLED))
    },
    // (Walked, never by the map or the camp: they follow on foot only.)
    Objective {
        optional: true,
        stays: true,
        prefer: &["find your camp", "go to my camp"],
        avoid: &["on your own", "out of my way", "kill you", "will die"],
        guard: &[MINTHARA],
        undo: &[MOONRISE_OUTCAST],
        ..plain(MOONRISE_VISIT[4], "SCL_Main_A", Goal::Reach(DROW_ESCAPE, 4.0), Done::Either(&Done::Unset(DROW_FOLLOWING), &DROW_SETTLED))
    },
    // The mausoleum's halls lie far off on the level's map, behind its door (a way in that is no walk): the door is
    // walked up to and used. (Done only while the party is in them: gone out again, it goes back in, even with the
    // secret doors open already.)
    plain(
        "enter the Thorm mausoleum",
        "SCL_Main_A",
        Goal::Use(MAUSOLEUM_DOOR),
        Done::Either(&Done::Near("S_SHA_MausoleumPuzzle_Button_000_fe4be1c0-e975-47b0-a8b0-4c842d9adaba", MAUSOLEUM_WIDE), &AT_THE_RINGS),
    ),
    // Act2_SHA_Mausoleum.txt: the Thorm mausoleum in the cursed town (the pixie's ward holds there). Its three
    // buttons pressed in order open the secret doors; behind them a gem takes the party down into the Gauntlet of
    // Shar, where the Nightsong is kept. Nothing at Moonrise is needed first (Act2_MOO_Misc.txt: the assault only
    // needs the Nightsong freed).
    plain(
        "open the Thorm mausoleum's secret doors",
        "SCL_Main_A",
        Goal::UseEach(MAUSOLEUM_BUTTONS),
        Done::Either(&Done::Opened("S_SHA_Mausoleum_SecretDoor_000_5c9a72eb-fe02-404c-ad4f-4cb44c6fae73"), &AT_THE_RINGS),
    ),
    plain("go down into the Gauntlet of Shar", "SCL_Main_A", Goal::Use(TEMPLE_TELEPORTER), AT_THE_RINGS),
    // Act2_SHA_Crypt.txt: the entrance hall's rings throw back whoever crosses them until the device at their heart
    // is used; then the doors onward open.
    plain("still the rings of the Gauntlet's entrance", "SCL_Main_A", Goal::Use(DEFUSER), Done::Opened(WEST_CRYPT_DOOR)),
    // (The Nightsong's door open, the party stands at the shaft's foot, where no map or waypoint leads up to Isobel at the inn: it stood
    // there for good. The disc takes it up first, and the step is done once she is saved or given up, or it rode up and down for ever.)
    plain("ride the disc up to go to Isobel", "SCL_Main_A", Goal::Ride(DISC_UP, &[DISC_CALL, DISC_CALL_BELOW]), UP_FOR_ISOBEL),
    // Isobel, before the Shadowfell: she dies when the party enters it with her unsaved, and the inn's Harpers with
    // her, who would storm the towers beside the party. A party of level 5 that strikes twice a turn stands where
    // one of level 4 fell: it goes back for her now. Marcus comes down on her as her talk ends (or as the party
    // walks in, where she has said her piece before): he is struck first, she is warded and kept on her feet, and
    // a fight in which she is taken is taken back. One objective for the talk and the fight: no moment lies
    // between the two.
    // (Taken up once the Nightsong's door is open, and listed before the step back down into the Gauntlet: after it, the
    // party went to the inn for her, was sent 1600 m back down for being out of the Gauntlet, went to the inn again, and so on.)
    Objective {
        // (In the talk as Marcus takes her, "Say nothing.", "Sounds like fun - I'm with you." and "Just go quietly,
        // Isobel." side with him, and so does an offer to bring her to Ketheric at Moonrise: no "moonrise" is wished for.)
        prefer: ISOBEL_STOOD_BY,
        avoid: ISOBEL_BETRAYED,
        guard: &[ISOBEL],
        focus: &[MARCUS],
        wards: &["Target_WardingBond", "Target_Sanctuary"],
        rested: true,
        undo: &[ISOBEL_TAKEN],
        ..plain("save Isobel before the Shadowfell", "SCL_Main_A", Goal::Talk(ISOBEL), Done::Either(&ISOBEL_SAVED, &Done::Unset(NIGHTSONG_OPEN)))
    },
    // (Outside the Gauntlet with its steps ahead (a save loaded) the party goes back down by the teleporter, no map link knows it: once, an explore had it taken again
    // and again; and not when those steps are done, the surface errands come first: `trip::DOWN_AGAIN` is the way down after them.)
    plain(
        "go back down into the Gauntlet of Shar",
        "SCL_Main_A",
        Goal::UseOnce(TEMPLE_TELEPORTER),
        Done::Either(&Done::Near(DISC_BOUNDS, 250.0), &Done::Either(&Done::Flag(IN_THE_SHADOWFELL), &Done::Either(&Done::Flag(NIGHTSONG_FATE), &trip::STEPS_DONE))),
    ),
    // Act2_SHA_Trials_Generics.txt: the Gauntlet's three trials, each begun by an offering of blood at its statue, each won by taking the umbral gem
    // at its end; the gems open the way down to the Nightsong. The Faith-Leap trial is a walk over a path no eye sees (the map knows it: what is not
    // the path lies in the level's deadly spaces, and the air above the hall's floor does too: nobody jumps there); the Self-Same trial a fight with
    // the party's doubles (the gem is not there to take before the last of them falls); the Soft-Step trial a walk past watching shadows (seen, the
    // walker is set back at the start: the party goes hidden, and veiled if it can).
    Objective {
        prefer: TRIAL_ANSWERS,
        ..plain("begin the Faith-Leap trial", "SCL_Main_A", Goal::Use(FAITH_LEAP), Done::Either(&Done::On(TRIAL_BEGUN, FAITH_LEAP), &Done::On(TRIAL_PASSED, FAITH_LEAP)))
    },
    Objective { unsaved: true, alone: true, apart: true, ..plain("take the Faith-Leap trial's gem", "SCL_Main_A", Goal::Take(FAITH_LEAP_GEM), Done::On(TRIAL_PASSED, FAITH_LEAP)) },
    // (Back by the stone at the path's end, lit once the trial is won: it sets its user down where the trial began.
    // Alone still: the others wait there, and would cross the hall's floor to a host they are linked to.)
    Objective {
        unsaved: true,
        alone: true,
        apart: true,
        // (Used from the gem, 7.3 m off up a ramp the map has no ground for: the engine walks it up; the host stood there otherwise, 2026-12-19. Done for
        // good once the Nightsong's door stands open: walking past later, the way back would be taken again, throwing the party to the trial's start.)
        reach: 8.5,
        ..plain(
            "come back from the Faith-Leap trial",
            "SCL_Main_A",
            Goal::Use(FAITH_LEAP_END),
            Done::Either(&Done::Flag(NIGHTSONG_OPEN), &Done::Either(&Done::Far(FAITH_LEAP_END, FAITH_LEAP_HALL), &Done::Above(FAITH_LEAP_ROOF))),
        )
    },
    Objective {
        prefer: TRIAL_ANSWERS,
        rested: true,
        ..plain(
            "begin the Self-Same trial",
            "SCL_Main_A",
            Goal::Use(SELF_SAME),
            Done::Either(&Done::On(TRIAL_BEGUN, SELF_SAME), &Done::Either(&Done::On(TRIAL_PASSED, SELF_SAME), &Done::There(SELF_SAME_GEM))),
        )
    },
    // (The doubles wait in ambush down the trial's hall: the party walks up to the stone at its end, and the gem
    // is brought forth when the last of them falls.)
    Objective {
        unsaved: true,
        ..plain("face the doubles of the Self-Same trial", "SCL_Main_A", Goal::Use(SELF_SAME_END), Done::Either(&Done::There(SELF_SAME_GEM), &Done::On(TRIAL_PASSED, SELF_SAME)))
    },
    Objective { unsaved: true, ..plain("take the Self-Same trial's gem", "SCL_Main_A", Goal::Take(SELF_SAME_GEM), Done::On(TRIAL_PASSED, SELF_SAME)) },
    Objective { prefer: TRIAL_ANSWERS, ..plain("begin the Soft-Step trial", "SCL_Main_A", Goal::Use(SOFT_STEP), Done::Either(&Done::On(TRIAL_BEGUN, SOFT_STEP), &Done::On(TRIAL_PASSED, SOFT_STEP))) },
    // (The gem lies behind a locked door at the hall's far end. Its key lies by the hall's middle, in the light of a
    // shadow that sees whoever stands there; the dark way to it leads through a wall that a button beside it slides
    // open: the button first. The key taken first, the walker was set back to the start for twenty minutes.)
    // (The way to the key runs through one of two moving walls: the button swaps which one stands open. Pressed once: a
    // second press swaps them back, and the wall's state does not read as open, so it is not waited for.)
    Objective {
        unsaved: true,
        unseen: &SOFT_STEP_SHADOWS,
        ..plain("swap the moving walls of the Soft-Step trial", "SCL_Main_A", Goal::UseOnce(SOFT_STEP_WALLS_BUTTON), Done::Either(&Done::Opened(SOFT_STEP_MOVING_WALL), &SOFT_STEP_PAST_WALL))
    },
    Objective {
        unsaved: true,
        unseen: &SOFT_STEP_SHADOWS,
        ..plain("open the hidden wall of the Soft-Step trial", "SCL_Main_A", Goal::Use(SOFT_STEP_BUTTON), Done::Either(&Done::Opened(SOFT_STEP_WALL), &SOFT_STEP_PAST_WALL))
    },
    Objective {
        unsaved: true,
        unseen: &SOFT_STEP_SHADOWS,
        ..plain("take the key of the Soft-Step trial", "SCL_Main_A", Goal::Take(SOFT_STEP_KEY), Done::Either(&Done::Held(SOFT_STEP_KEY), &SOFT_STEP_OVER))
    },
    // (A locked door across the passage to the gem's door is opened by a lever in the key's room: without it the way ran round the
    // level to a dead end 13 m short, and the party stood there until older saves were loaded. Found by pulling it by hand,
    // 2026-12-14. The walls need no second swap.)
    Objective {
        unsaved: true,
        unseen: &SOFT_STEP_SHADOWS,
        ..plain("open the Soft-Step trial's passage door by its lever", "SCL_Main_A", Goal::Use(SOFT_STEP_LEVER), Done::Either(&Done::Opened(SOFT_STEP_PASSAGE), &SOFT_STEP_OVER))
    },
    Objective {
        unsaved: true,
        unseen: &SOFT_STEP_SHADOWS,
        ..plain("unlock the door to the Soft-Step trial's gem", "SCL_Main_A", Goal::Use(SOFT_STEP_DOOR), Done::Either(&Done::Opened(SOFT_STEP_DOOR), &SOFT_STEP_OVER))
    },
    Objective { unsaved: true, unseen: &SOFT_STEP_SHADOWS, ..plain("take the Soft-Step trial's gem", "SCL_Main_A", Goal::Take(SOFT_STEP_GEM), Done::On(TRIAL_PASSED, SOFT_STEP)) },
    // Act2_SHA_Trials_Generics.txt: the altar above the temple's shaft takes one gem and wakes the disc that rides
    // down it; the altar at the shaft's foot takes three and opens the Nightsong's door. Four gems in all: the
    // trials gave three, and the first goes into the upper altar.
    plain("wake the Gauntlet's disc with a gem", "SCL_Main_A", Goal::Socket(UPPER_ALTAR, &UMBRAL_GEMS, 1), Done::Flag(DISC_UNLOCKED)),
    // Act2_SHA_OrthonLair.txt, Act2_SHA_LastJusticiar.txt: the fourth gem lies in the lair of the orthon Yurgir,
    // who owns it: level 10, with eight merregons and a displacer beast, and a party of level 4 fell to him each
    // time it took the gem or failed the check his talk turns on. But he is bound here by a contract, to kill the
    // last of the temple's dark justiciars, who hides from him as the rats that run about the temple. Rats die at a
    // touch: after the first the others panic, after the second they hide and send an envoy; the envoy dead, they
    // call the party down to their lair for a last word, then come at it in waves (one or two hit points each),
    // and when the last has fallen the justiciar himself stands there. With him dead the orthon's contract is
    // done: told of it he is fetched home by his master with all his band, and the gem is nobody's.
    plain("kill a rat of the Gauntlet", "SCL_Main_A", Goal::Attack(RAT_BY_THE_DOOR), Done::Either(&Done::Dead(RAT_BY_THE_DOOR), &RATS_AFRAID)),
    plain("kill another rat of the Gauntlet", "SCL_Main_A", Goal::Attack(RAT_ON_GUARD), Done::Either(&Done::Dead(RAT_ON_GUARD), &RATS_TALKING)),
    // (The envoy comes forth where the party stands in one of the places the rats watch, out of a fight.)
    plain("wait for the rats' envoy", "SCL_Main_A", Goal::Reach(RATS_PARLEY, 3.0), Done::Either(&Done::There(RAT_ENVOY), &RATS_CALLING)),
    Objective {
        prefer: &["attack", "no deal", "never", "refuse", "i'd rather"],
        avoid: &["truce", "deal", "share", "agree", "accept", "peace", "leave you"],
        undo: &[RATS_TRUCE, RATS_SHARING],
        ..plain("kill the rats' envoy", "SCL_Main_A", Goal::Attack(RAT_ENVOY), Done::Either(&Done::Dead(RAT_ENVOY), &RATS_CALLING))
    },
    // (Their lair lies under the hall of the trials: down the broken floor to a ledge and down again, climbs the
    // map knows from the walkthrough's own table, `chart::CLIMBS`.)
    Objective { rested: true, ..plain("go down to the rats' lair", "SCL_Main_A", Goal::Reach(RATS_LAIR, 6.0), RATS_AT_WAR) },
    Objective {
        prefer: &["attack", "die", "kill", "end this"],
        avoid: &["ally", "help you", "together", "spare", "agree", "deal", "join"],
        ..plain("kill the last justiciar", "SCL_Main_A", Goal::Attack(LAST_JUSTICIAR), Done::Flag(JUSTICIAR_KILLED))
    },
    // (His lair is a pocket entered by a drop over deep water, jumped one at a time: see `chart::ladders::DROPS`.)
    Objective {
        prefer: ORTHON_ANSWERS,
        avoid: &["attack", "kill you", "fight", "die", "shar"],
        ..plain("tell the orthon the last justiciar is dead", "SCL_Main_A", Goal::Talk(ORTHON), Done::Either(&Done::Gone(ORTHON), &Done::Either(&Done::Flag(ORTHON_DEFEATED), &Done::Held(ORTHON_GEM))))
    },
    // (His hoarding merregon sells at a campfire of the lair once its master is pacified, where it stays: never before the talk, which
    // the lair's door opens on.)
    Objective {
        optional: true,
        ..plain("buy from the hoarding merregon", "SCL_Main_A", Goal::Shop(shops::GAUNTLET), Done::Either(&Done::GivenUp("buy from the hoarding merregon"), &Done::Flag(NIGHTSONG_OPEN)))
    },
    plain("take the orthon's gem", "SCL_Main_A", Goal::Take(ORTHON_GEM), Done::Either(&Done::Held(ORTHON_GEM), &Done::Flag(NIGHTSONG_OPEN))),
    plain("ride the disc down the Gauntlet's shaft", "SCL_Main_A", Goal::Ride(DISC_DOWN, &[DISC_CALL, DISC_CALL_BELOW]), Done::Either(&Done::Below(SHAFT_MIDWAY), &Done::Flag(NIGHTSONG_OPEN))),
    plain("open the Nightsong's door with three gems", "SCL_Main_A", Goal::Socket(LOWER_ALTAR, &UMBRAL_GEMS, 3), Done::Either(&NO_DISC, &Done::Flag(NIGHTSONG_OPEN))),
    // The Silent Library's Spear of Night, which Shadowheart was sent to bring: entering the Shadowfell without it,
    // and insisting, turns her against the party for good (she leaves it and fights). Act2_SHA_SilentLibrary.txt:
    // it lies behind a secret door that opens as the right book is set on the plaque (any other springs traps); the
    // scroll room's door before it opens by its button.
    // (The party stands at the shaft's foot after the Nightsong's door: the library lies above, and no map knows the disc.)
    plain(
        "ride the disc back up the Gauntlet's shaft",
        "SCL_Main_A",
        Goal::Ride(DISC_UP, &[DISC_CALL, DISC_CALL_BELOW]),
        Done::Either(&Done::Above(SHAFT_MIDWAY), &Done::Either(&HAS_SPEAR, &NO_DISC)),
    ),
    plain("take the library's marked book", "SCL_Main_A", Goal::Take(LIBRARY_BOOK), Done::Either(&Done::Held(LIBRARY_BOOK), &LIBRARY_IN)),
    plain("open the library's scroll room", "SCL_Main_A", Goal::Use(SCROLL_BUTTON), Done::Either(&NO_LIBRARY, &Done::Either(&Done::Opened(SCROLL_DOOR), &LIBRARY_IN))),
    plain("set the book on the library's plaque", "SCL_Main_A", Goal::Socket(PLAQUE, &[LIBRARY_BOOK], 1), Done::Either(&NO_LIBRARY, &LIBRARY_IN)),
    plain("take the Spear of Night", "SCL_Main_A", Goal::Take(NIGHT_SPEAR), Done::Either(&NO_LIBRARY, &HAS_SPEAR)),
    // The pool lies behind the Nightsong's door at the shaft's foot: back from Isobel at the inn, the disc takes the
    // party down again.
    // The first act's lands, gone back to by the map while the way is open (the Shadowfell's pool closes it): what was
    // left unseen and unfought there, the Underdark first of all, is the experience the stages ahead ask for (the user's
    // word of 2026-12-11: the party is under-levelled, older saves if need be; a party of level 7 stood at this act's end
    // with nothing left to hunt, 930 places of the first act's lands unseen behind it). The first act's own line is taken
    // up there as far as it is not done, and the way back once only its road on is left (`progress::way_back`).
    Objective { once: true, ..plain(TRIP, "SCL_Main_A", Goal::Travel("Blighted Village"), Done::Either(&Done::LeftLevel("SCL_Main_A"), &Done::Flag(IN_THE_SHADOWFELL))) },
    // Act2_TWN_Tollhouse.txt: Gerringothe Thorm, the toll collector of Reithwin (level 8), whom no hunt takes on (she stands
    // peaceably until spoken to) and whose fall is a good part of a level: talked out of her toll where the dice allow (told
    // she is free of it, or replaced), fought where they do not, her six faces first (each felled strips her of a plate of her
    // gold: `combat::plans`). The surgeon and the brewer, her brother and sister, fall to the town's hunts.
    Objective {
        optional: true,
        rested: true,
        guided: true,
        prefer: &["be free", "replace you", "you're corrupt", "stand down", "not anymore"],
        avoid: &["no more money", "this ends now", "take it all"],
        focus: &["S_TWN_Tollhouse_Face_"],
        ..plain("face the toll collector of Reithwin", "SCL_Main_A", Goal::Talk(TOLL_COLLECTOR), TOLLHOUSE_OVER)
    },
    // (The party is of level 7 before the Shadowfell: hunted for here, before the ride back down, since the ride is done by
    // standing below and a hunt that walks the party up again would send it down and up for ever.)
    // (Last Light's wares are new by now, and the purse fuller.)
    Objective { optional: true, ..plain("buy from Last Light's traders once more", "SCL_Main_A", Goal::Shop(shops::LAST_LIGHT), Done::GivenUp("buy from Last Light's traders once more")) },
    grow!("grow to level 7 for the Shadowfell", "SCL_Main_A", 7),
    trip::DOWN_AGAIN,
    Objective {
        needs: Some(&grown!("grow to level 7 for the Shadowfell", 7)),
        ..plain("go back down to the Nightsong's door", "SCL_Main_A", Goal::Ride(DISC_DOWN, &[DISC_CALL, DISC_CALL_BELOW]), Done::Either(&NO_DISC, &BACK_DOWN))
    },
    // Act2_SHA_NightsongPrison.txt: behind the door a pool leads into the Shadowfell, where the Nightsong is held.
    // Using it asks whether the party is gathered, then whether it is ready (there is no way back to what the
    // lands still held: the act's point of no return), and takes all of it there. Without the spear Shadowheart
    // has her say at the pool: she is agreed with (insisting loses her), and the spear fetched first.
    Objective {
        prefer: &["enter", "step into", "ready", "go on", "let's go", "go look", "back to the library"],
        avoid: &["not yet", "wait", "turn back", "leave", "forget", "don't care"],
        rested: true,
        alone: true,
        // (Not before the Spear of Night is held: at the pool without it Shadowheart has her say, and insisting loses her for good.
        // The line stops here until it is, and what was given up (the library) is tried again.)
        needs: Some(&Done::Both(&HAS_SPEAR, &grown!("grow to level 7 for the Shadowfell", 7))),
        ..plain("step into the pool to the Shadowfell", "SCL_Main_A", Goal::Use(SHADOWFELL_POOL), ALL_IN_THE_SHADOWFELL)
    },
    // The necromancer Balthazar stands by her, come to take her to Moonrise. Struck from afar before he speaks he has 63 hit points, nobody by him
    // and one spell to raise his dead with, if he lives to his turn; his talk ends with twenty of them around the party (lost, 2026-12-15).
    Objective {
        focus: &[NECROMANCER],
        held: true,
        ..plain("strike the necromancer before he raises his dead", "SCL_Main_A", Goal::Attack(NECROMANCER), Done::Either(&Done::Flag(NECROMANCER_BETRAYED), &NO_NECROMANCER))
    },
    // (Where that comes to nothing.)
    Objective {
        prefer: &["won't let", "not let you", "stop you", "free her", "over my", "no."],
        avoid: &["take her", "help you", "agree", "as you wish", "she's yours"],
        focus: &[NECROMANCER],
        held: true,
        ..plain("refuse the necromancer the Nightsong", "SCL_Main_A", Goal::Talk(NIGHTSONG), Done::Either(&Done::Flag(NECROMANCER_BETRAYED), &NO_NECROMANCER))
    },
    // (He is struck first, and kept from casting where his will fails him: nothing in that fight strikes as he does.)
    Objective { focus: &[NECROMANCER], held: true, ..plain("kill the necromancer", "SCL_Main_A", Goal::Reach(SHADOWFELL_EXIT, 8.0), NO_NECROMANCER) },
    // With him dead her fate is Shadowheart's to decide (she was sent to kill her): left to choose for herself,
    // told twice that the choice is hers, she spares her. Forbidding her turns on a hard check and may lose her. (Held only inside: a save from before the pool was held by it.)
    Objective {
        prefer: &["your choice", "trust you", "up to you", "your decision", "you decide", "free her", "release"],
        avoid: &["kill", "do it", "shar", "persuasion", "stop", "don't", "forbid"],
        undo: &[NIGHTSONG_KILLED],
        held: true,
        ..plain("see the Nightsong freed", "SCL_Main_A", Goal::Talk(NIGHTSONG), Done::Either(&OUTSIDE, &Done::Either(&NO_DISC, &Done::Flag(NIGHTSONG_FATE))))
    },
    // (Held: given up from inside, the exploring and hunting after it were judged there, where nothing is reached, and
    // dropped. Out is told by the distance too: the story keeps its flag of having entered.)
    Objective { held: true, ..plain("leave the Shadowfell", "SCL_Main_A", Goal::Use(SHADOWFELL_EXIT), OUTSIDE) },
    // Before the towers are stormed (there is no going back from the roof): all the lands still hold.
    plain("explore what is left of the shadow-cursed lands", "SCL_Main_A", Goal::Explore, Done::GivenUp("explore what is left of the shadow-cursed lands")),
    // (Every enemy left in it, for its experience.)
    plain("hunt down the last of the shadow-cursed lands", "SCL_Main_A", Goal::Hunt, Done::GivenUp("hunt down the last of the shadow-cursed lands")),
    // The side quests still open, before the towers are stormed (the act's end closes them). Act2_SCL_Raven.txt, "Punish the
    // Wicked": He Who Was, on the ruined battlefield, asks for the Harpers' ledger behind the bar of The Waning Moon, then for
    // his judgement of Madeline, who is made to stab herself and told to stop (forgiving her turns him on the party).
    Objective {
        optional: true,
        prefer: &["what do i have to do", "where is this ledger", "fine"],
        avoid: &["attack", "kill"],
        ..plain("hear He Who Was out", "SCL_Main_A", Goal::Talk(HE_WHO_WAS), Done::Either(&Done::Flag(RAVEN_ASKED), &Done::Flag(RAVEN_DONE)))
    },
    Objective { optional: true, ..plain("take the Harpers' ledger from The Waning Moon", "SCL_Main_A", Goal::Take(RAVEN_LEDGER), Done::Either(&Done::Held(RAVEN_LEDGER), &Done::Flag(RAVEN_DONE))) },
    Objective {
        optional: true,
        prefer: &["here - take it", "here, take it", "sees justice", "witness her", "stab yourself", "start stabbing", "stop. you've done enough", "done enough"],
        avoid: &["that is enough for me", "willing to hurt yourself", "attack", "kill"],
        ..plain("hand He Who Was the ledger and judge Madeline", "SCL_Main_A", Goal::Talk(HE_WHO_WAS), Done::Flag(RAVEN_DONE))
    },
    // Act2_MOO_Assault.txt: with the Nightsong freed the towers' master can die, and the Harpers storm Moonrise
    // (those of Last Light, if the inn still stands: Jaheira waits at the bridge and joins the party for the asking).
    // The gate's guards are dead already; inside, the towers' own stand in the hall, on the stairs and before the
    // door to the roof. None of them bars that door: the party goes up to it, fights whoever comes at it on the
    // way, and uses it. (Rested first: there is no rest between the hall and the roof.)
    grow!("grow to level 8 for Moonrise Towers", "SCL_Main_A", 8),
    Objective {
        prefer: &["join", "with us", "together", "fight beside", "ready", "let's go"],
        rested: true,
        // (Jaheira fights beside the party here, and can die for good.)
        guard: &[JAHEIRA],
        // (Not before the Nightsong's fate is settled: with her held, the towers' master cannot die, the Harpers do not storm
        // the gate, and a party at its guarded gate is taken to the prison pocket from which only a deadly portal leads.)
        needs: Some(&Done::Both(&NIGHTSONG_SETTLED, &grown!("grow to level 8 for Moonrise Towers", 8))),
        ..plain("storm Moonrise Towers up to the door of its roof", "SCL_Main_A", Goal::Use(ROOF_DOOR), Done::Either(&Done::Flag(ROOF_FIGHT_BEGUN), &KETHERIC_GONE_BELOW))
    },
    // Act2_MOO_Assault_BossFight.txt: on the roof Ketheric fights with the Nightsong at the party's side until he
    // has lost more than half his life; then he takes her down into the colony under the towers, and a hole opens
    // where he stood.
    Objective { focus: &[KETHERIC], guard: &[JAHEIRA], rested: true, ..plain("fight Ketheric on the roof of Moonrise", "SCL_Main_A", Goal::Attack(KETHERIC), KETHERIC_GONE_BELOW) },
    // (Ketheric and his god's avatar below are the act's hardest fight: the party grows to the level Moonrise asked for
    // first, on the smaller fights left in these lands (the user's wish, 2026-12-10: a level-7 party lost Moonrise's
    // hall), the roof being walked down from as long as nobody has jumped.)
    grow!("grow to level 8 before the colony", "SCL_Main_A", 8),
    // (The hole asks whether the party is gathered and ready, and takes all of it down: no way leads back up
    // before the towers' master is dead.)
    Objective {
        needs: Some(&grown!("grow to level 8 before the colony", 8)),
        prefer: &["jump", "go down", "follow", "ready", "let's go"],
        avoid: &["not yet", "wait", "turn back", "leave"],
        rested: true,
        ..plain("jump down after Ketheric into the colony", "SCL_Main_A", Goal::Use(ROOF_HOLE), Done::Either(&Done::Flag(IN_COLONY), &Done::Flag(KETHERIC_DEAD)))
    },
    // Act2_COL_General.txt: the colony's one device on the way is its lift (it starts at the top, the party
    // aboard uses the control on it); then the way leads to the door of the hall where the three chosen stand.
    // Act2_COL_KethericShowdown.txt ("Mizora Rescue: Wyll death"): with Mizora left in her pod, the hall's door kills
    // Wyll for her pact as the party goes in (the bot loaded its save over and over at the door). She is freed first,
    // through the pod's panel: the device on the right lets her out, the one on the left (or "annihilate") kills her,
    // and Wyll with her. (Act2_OriginMoments_Wyll.txt, COL_MizorasRescue.)
    Objective {
        avoid: &["not yet", "wait", "turn back", "leave"],
        ..plain(
            "ride the colony's lift back up for Mizora",
            "SCL_Main_A",
            Goal::Ride(COLONY_LIFT, &[COLONY_LIFT_UP, COLONY_LIFT_DOWN]),
            Done::Either(&Done::Above(COLONY_MIDWAY), &Done::Either(&MIZORA_SETTLED, &Done::Either(&Done::Flag(SHOWDOWN_BEGUN), &Done::Flag(KETHERIC_DEAD)))),
        )
    },
    Objective {
        prefer: &["device on the right and activate", "'unleash' device", "examine the device on the right", "poor thing", "let's get on with it", "smash the pod", "smash your foot"],
        avoid: &["annihilate", "device on the left", "leave her there", "half a mind to kill", "infect you", "abi, diabole"],
        undo: &[MIZORA_KILLED],
        ..plain("free Mizora from her pod for Wyll", "SCL_Main_A", Goal::Use(MIZORA_POD), Done::Either(&MIZORA_SETTLED, &Done::Either(&Done::Flag(SHOWDOWN_BEGUN), &Done::Flag(KETHERIC_DEAD))))
    },
    // (No hunt down here, though the necromancy room's raised dead are smaller fights: the colony allows no camp, and a
    // party that hunted them walked into Ketheric's hall with none of its eleven spell slots left.)
    plain(
        "ride the colony's lift down",
        "SCL_Main_A",
        Goal::Ride(COLONY_LIFT, &[COLONY_LIFT_UP, COLONY_LIFT_DOWN]),
        Done::Either(&Done::Near(SHOWDOWN_DOOR, COLONY_DEPTHS), &Done::Either(&Done::Flag(SHOWDOWN_BEGUN), &Done::Flag(KETHERIC_DEAD))),
    ),
    // Act2_COL_KethericShowdown.txt: the door asks whether to go in, and takes in whoever stands before it. Gale
    // is the one who speaks in the scene that follows, and is offered to end it all there with the orb in his
    // chest: that ends the game (its credits roll over the party's graves).
    Objective {
        prefer: &["trust me, gale", "stand down", "condemn us", "enter", "go in", "open", "ready", "let's go"],
        avoid: &["detonate", "orb", "do it", "blow", "explode", "sacrifice", "ignite", "end of ends", "end this together", "no other choice", "go ahead", "not yet", "wait", "leave"],
        rested: true,
        ..plain("go in to where Ketheric stands with the chosen", "SCL_Main_A", Goal::Use(SHOWDOWN_DOOR), Done::Either(&Done::Flag(SHOWDOWN_BEGUN), &Done::Flag(KETHERIC_DEAD)))
    },
    // (Ketheric, then what his god makes of him: one fight, the second the harder. The Nightsong is freed from
    // the fight's first rounds on and fights beside the party.)
    Objective {
        prefer: &["trust me, gale", "stand down", "condemn us"],
        avoid: &["detonate", "orb", "do it", "blow", "explode", "sacrifice", "ignite", "end of ends", "end this together", "no other choice", "go ahead"],
        focus: &[KETHERIC],
        // (The Nightsong lies in her soul cage at the fight's start: a helping hand frees her, and she fights beside the
        // party. Left caged, the party fell four times running.)
        guard: &[NIGHTSONG],
        ..plain("kill Ketheric and the avatar of his god", "SCL_Main_A", Goal::Attack(KETHERIC), Done::Flag(KETHERIC_DEAD))
    },
    // (His stone lies on his body: taking it starts the scene that ends the act's story, and brings forth the way
    // out of the colony.)
    plain("take Ketheric's Netherstone", "SCL_Main_A", Goal::Take(NETHERSTONE), Done::Either(&Done::Held(NETHERSTONE), &Done::Flag(DEBRIEFED))),
    Objective { passage: true, ..plain("leave the colony by its portal", "SCL_Main_A", Goal::Use(COLONY_PORTAL), Done::Far(SHOWDOWN_DOOR, COLONY_WIDE)) },
    // The debrief at Last Light once the curse is lifted (Act2_SCE_*.txt): Halsin, Jaheira and Minthara (if she lives)
    // are asked along, each when it can be, before the road is taken (there is no way back).
    Objective {
        optional: true,
        prefer: RECRUIT,
        avoid: ASKED_ALONG_AVOID,
        ..plain("recruit Halsin", "SCL_Main_A", Goal::Talk(HALSIN), Done::Either(&Done::InParty(HALSIN), &Done::Either(&Done::Flag(HALSIN_IN_PARTY), &Done::Flag(HALSIN_ON_TEAM))))
    },
    Objective {
        optional: true,
        prefer: RECRUIT,
        avoid: ASKED_ALONG_AVOID,
        ..plain("recruit Jaheira", "SCL_Main_A", Goal::Talk(JAHEIRA), Done::Either(&Done::InParty(JAHEIRA), &Done::Either(&Done::Flag(JAHEIRA_IN_PARTY), &Done::Flag(JAHEIRA_ON_TEAM))))
    },
    Objective {
        optional: true,
        prefer: RECRUIT,
        avoid: ASKED_ALONG_AVOID,
        ..plain("recruit Minthara", "SCL_Main_A", Goal::Talk(MINTHARA), Done::Either(&Done::InParty(MINTHARA), &Done::Either(&Done::Flag(MINTHARA_IN_PARTY), &Done::Flag(MINTHARA_ON_TEAM))))
    },
];

/// The act's end, after the shadow curse's chain (`super::curse`): what is left to grow, and the road on.
pub(super) const EXIT: &[Objective] = &[
    // GLO_LevelSwap_PostEA.txt, Act2_TWN_LiftingTheCurse_Finale.txt: the road west out of the cursed lands, to
    // Baldur's Gate. It asks whether the party is ready (there is no way back), and companions with business left
    // in these lands have their say. (Level 9 for the third act: the user's table, and what the guides read on
    // 2026-12-11 say of it, "at least level eight or nine", ten for a party that left nothing behind.)
    grow!("grow strong enough to leave the shadow-cursed lands", "SCL_Main_A", 9),
    Objective {
        needs: Some(&grown!("grow strong enough to leave the shadow-cursed lands", 9)),
        prefer: &["leave", "ready", "let's go", "go on", "baldur's gate", "onward"],
        avoid: &["not yet", "wait", "stay", "turn back"],
        ..plain("take the road to Baldur's Gate", "SCL_Main_A", Goal::Use(ACT_EXIT), Done::LeftLevel("SCL_Main_A"))
    },
    // (The ways back from the first act's lands: taken up by `progress::objective_now` once the journey to them is made.)
    TO_THE_PASS,
    BACK_FROM_WILDERNESS,
    BACK_FROM_PASS,
];

pub(super) mod trip;
pub(crate) use trip::{FARM_REOPENED, FARM_TRIP, PRISON_LEVEL, QUESTS_REOPENED, QUESTS_TRIP, RESCUE};

#[cfg(test)]
mod tests;
