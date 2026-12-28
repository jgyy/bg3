//! The Emerald Grove's smaller matters (Act1_DEN_*.txt) and the goblin camp's (Act1_GOB_*.txt), seen to before the goblins'
//! leaders fall and the tieflings take the road. [`LINE`] is one walk through the grove from its gate (the look-out hill, the
//! Hollow, the passage under it, the druids, the bard's ledge, the cove, the children's hideout), then the two True Souls'
//! bodies the roads hold, then what the goblins' temple holds while it is at peace: each of those waits for the party to
//! stand in the temple, where the camp's own stretch brings it. [`BACK`] is what the grove gives once the leaders are dead
//! and Halsin is home: it stands between the camp's stretch and Zevlor's thanks, whose talk makes the tieflings ready to leave.

use super::*;

/// Nadira, the tiefling at the telescope on the look-out hill east of the grove's gate, about (241, 43, 449).
const NADIRA: &str = "S_GLO_Stargazer_cd442e20-a6de-4497-ac51-8466433a758e";
/// The bugbear sent for her soul coin, hidden by her hill at about (249, 42, 454) (Act1_DEN_Misc.txt, "Bugbear Scout").
const BUGBEAR: &str = "S_DEN_BugbearNinja_4cb29070-a33c-4253-9f57-18d1c9a88523";
/// Set once the bugbear is beaten.
const BUGBEAR_DEAD: &str = "DEN_BugbearNinja_Dead_cc673032-ad3b-484e-b2cb-57f67c901b3d";
/// Nadira's soul coin, which she gives to one she believes.
const SOUL_COIN: &str = "S_DEN_StargazerCoin_9e196a46-527a-4fbb-b7e8-15ec1266fa76";
/// What is said to Nadira, and what is not: the bugbear's fight ends in her talk, so both objectives hold these.
const NADIRA_HEARD: (&[&str], &[&str]) = (
    &["you lost me", "how in the hells could you know", "believe me if i told you", "a mind flayer abducted me", "what exactly is this coin"],
    &["hand the coin over", "coin of yours is mine", "give me the coin", "this is the thanks i get", "it was worth a shot"],
);
/// The name of the talk with Nadira: what tells it had is a journal's step, so it is done with by being given up as well (it is
/// had once, and a step that goes unanswered must not send the party back to her).
const HEAR_NADIRA: &str = "hear Nadira out by her telescope";
/// Nadira is past help: dead, or the grove's peace is over.
const NADIRA_PAST: Done = Done::Either(&Done::Dead(NADIRA), &Done::Flag(LEADERS_DEAD));
/// Rolan, who argues with his sister Lia and his brother Cal by the Hollow's wall, about (205, 26, 531) (GLO_Prodigy.txt).
const ROLAN: &str = "S_GLO_Prodigy_b6a3a9e9-b6eb-4c19-ab3f-4c431178fe1b";
/// Set once the three have agreed to stay with the refugees, and once they have made up their minds to leave the grove.
const ROLAN_MIND: (&str, &str) = ("DEN_Prodigy_State_Staying_479db0b1-cc1b-78bf-3e7b-9840747fbd4f", "DEN_Prodigy_State_Leaving_5f02e553-2798-7837-0a7c-6996c6352bbc");
/// Guex, the tiefling who cannot hit his training dummy, about (206, 26, 556) (dialog DEN_IrritatedTiefling).
const GUEX: &str = "S_GLO_IrritatedTiefling_65ad9da0-0efb-4cc3-bf82-c006f43dda6c";
/// Set once Guex has been shown a better blow, and once he was told something of no use.
const GUEX_TAUGHT: (&str, &str) = ("DEN_IrritatedTiefling_State_Improved_279efec5-2bfe-4272-c0cd-e53ef228341b", "DEN_IrritatedTiefling_State_NoImprovement_d6dba26c-fd6b-ab13-960d-7bb4df49e193");
/// Okta, the tieflings' cook at her pot, about (196, 19, 552) (dialog DEN_General_RefugeeChef).
const OKTA: &str = "S_DEN_Tiefling_FoodTrader_001_1b35671b-e5d7-4943-bbd0-4c816b69b7cb";
/// Set on whoever took the bowl of gruel she offers at the first meeting.
const GRUEL_TAKEN: &str = "DEN_Thieflings_Event_TookGruel_e9166e18-05a7-16da-0b43-dd1ff8674e0a";
/// Aradin, the adventurers' leader: after the quarrel at the gate he drinks in the Hollow's corner, about (163, 20, 545).
const ARADIN: &str = "S_DEN_AdventurerLeader_82d1b843-9e8c-48a5-9d87-caddea5c193c";
/// Set once he has told of his expedition for the Nightsong.
const ARADIN_TOLD: &str = "DEN_AdventurersQuest_Knows_AradinStory_31035679-797f-ae60-533f-17be40a174d3";
/// Zorru, the tiefling scout who met the githyanki patrol: in the Hollow by the storage hut, about (205, 22, 573).
const ZORRU: &str = "S_DEN_Tiefling_011_77439e86-3f60-4456-bd55-931e2f45654f";
/// Set once Lae'zel's scene with him is over, however it went (Act1_OriginMoments_Laezel.txt: it plays once only).
const ZORRU_HEARD: &str = "DEN_ThingLikeMe_State_OMPlayed_43e9e5e6-8445-489b-b062-453cf8c47b49";

/// The druid Findal, beaten down by goblin scouts in the passage under the grove, about (-438.1, 4.6, -180.5).
const FINDAL: &str = "S_DEN_ScoutCaptive_f5b5819f-1636-4f2e-82bb-709522cc399f";
/// The four goblin scouts around him ((-437.3, 4.8, -182.1), (-438.3, 4.9, -185.9), (-432.7, 12.8, -191.9), (-432.5, 6.1, -184.3)).
const SCOUTS: [&str; 4] = [
    "S_DEN_GoblinScout_001_3c9e5843-32a6-49e7-91c2-1f8e6ae2833f",
    "S_DEN_GoblinScout_002_48c2871e-19e4-41da-8846-cc785fef64d3",
    "S_DEN_GoblinScout_003_1dfab0db-e7b5-48b8-9034-59628ddefa76",
    "S_DEN_GoblinScout_004_06a54b04-c141-4929-b21c-5f28737d88f7",
];
/// Set once Findal was healed with one of the party in the passage (Act1_DEN_GoblinScouts.txt:367-392).
const FINDAL_HEALED: &str = "DEN_GoblinScouts_Event_SavedCaptive_3b35e886-d24d-41ed-bc4b-c6950b261212";
/// Set at the end of his thanks, whatever was answered but the threat (dialog DEN_GoblinScouts_Captive), and once he has walked off.
pub(super) const FINDAL_HOME: (&str, &str) = ("DEN_GoblinScouts_State_SavedDruid_3152e5bf-5767-9b96-1997-72f4ca1b4fb5", "DEN_GoblinScouts_Event_Freed_f5dea723-db2a-4e0f-9082-ba9ebc5ef8aa");
/// The scouts are all dead.
const SCOUTS_DEAD: Done = Done::Both(&Done::Both(&Done::Dead(SCOUTS[0]), &Done::Dead(SCOUTS[1])), &Done::Both(&Done::Dead(SCOUTS[2]), &Done::Dead(SCOUTS[3])));
/// Findal's matter is over or lost: thanked, gone home, or the leaders dead (the grove's state moves on and the script kills him
/// unhealed, Act1_DEN_GoblinScouts.txt:222-243; healed late, his greeting is another and the hidden step is not given).
const FINDAL_OVER: Done = Done::Either(&Done::Either(&Done::Flag(FINDAL_HOME.0), &Done::Flag(FINDAL_HOME.1)), &Done::Flag(LEADERS_DEAD));
/// The passage's stone door in the Hollow, on the ledge behind the makeshift prison, about (203.6, 19.7, 602.3) (it sets whoever
/// uses it down inside, at (-433.3, 7.9, -144.8)), and the same door from inside, about (-439.3, 8.1, -138.9).
const PASSAGE_DOORS: (&str, &str) = ("S_DEN_TunnelBackOut_d2ff052a-256f-4014-8345-3ac630f2d1d5", "S_DEN_TunnelBackIn_0d4666c9-f21b-410b-ba45-015237ca5be9");
/// The names of what is done for Findal inside the passage: the scouts struck down, his wounds healed, his thanks heard.
const FINDAL_STEPS: [&str; 3] = ["strike down the goblin scouts under the grove", "heal the druid the scouts beat down", "hear the druid Findal's thanks"];
/// One of those was given up: the passage is not gone into again for the others (the way out is the next step then, and the two
/// would take turns).
const FINDAL_LEFT: Done = Done::Either(&Done::GivenUp(FINDAL_STEPS[0]), &Done::Either(&Done::GivenUp(FINDAL_STEPS[1]), &Done::GivenUp(FINDAL_STEPS[2])));
/// The Rune of the Bear, which stills the passage's bear statue, about (-431.0, 6.4, -173.6): in the passage's middle.
const BEAR_RUNE: &str = "S_DEN_TurretSwitch_Bear_ac99dc86-4b8f-4bb8-917d-9f37b26691b7";
/// How near that rune the whole passage lies, in metres (its far door is 65 m from it; the owlbear's cave begins 79 m from it on
/// the level's map, and the druids' cavern lies within 100 m of the passage's own door: that door is no measure).
const PASSAGE_WIDE: f64 = 70.0;
/// The host stands in the passage.
const IN_PASSAGE: Done = Done::Near(BEAR_RUNE, PASSAGE_WIDE);
/// Set while the bear statue is awake (from the start; a use of its rune clears it, another sets it again).
const BEAR_AWAKE: &str = "DEN_GoblinScouts_State_BearTurretActive_5deca4c4-aa41-4774-927d-ee70b365f807";
/// The Rune of the Wolf, about (-455.5, 2.3, -182.0), on a rocky outcrop west of the passage's way (jumped to from the way): it stills the
/// wolf statue (turret 003), which stands on the ledge below the outcrop, 10 m away (Act1_DEN_GoblinScouts.txt:47).
const WOLF_RUNE: &str = "S_DEN_TurretSwitch_Wolf_2d18c5c0-edd8-48e0-b6ec-323146aaec45";
/// Set while the wolf statue is awake (as [`BEAR_AWAKE`]).
const WOLF_AWAKE: &str = "DEN_GoblinScouts_State_WolfTurretActive_a45384dd-bd1c-40c6-b9e0-8d364de250e4";
/// The Rune of the Eagle, about (-435.9, 14.3, -201.9), on the raised end of the passage 26 m beyond the scouts: it stills both eagle
/// statues (turrets 001 and 004, Act1_DEN_GoblinScouts.txt:46).
const EAGLE_RUNE: &str = "S_DEN_TurretSwitch_Eagle_9b16136b-1d86-48d6-ba24-968c8962db14";
/// Set while the eagle statues are awake (as [`BEAR_AWAKE`]).
const EAGLE_AWAKE: &str = "DEN_GoblinScouts_State_EagleTurretActive_38ffe461-d5c2-4be0-a15e-43f99db3ed7d";

/// Komira, the freed child's mother, who stands with Locke and Arabella at the druids' gate, about (261, 16, 530).
const KOMIRA: &str = "S_DEN_ParentA_d6d88c8b-6ba7-4350-b3b3-d60565a44e90";
/// The name of the talk with her: told had by a journal's step or the locket in a pack, and done with by being given up as well
/// (the thanks are had once: a step unanswered and the locket sold must not send the party back).
pub(super) const PARENTS_THANKS: &str = "take the thanks of the freed child's parents";
/// Komira's Locket, which Locke gives with their thanks (Act1_DEN_SacredPond_GuardedEntrance.txt:57).
const KOMIRA_LOCKET: &str = "S_DEN_SnakeKidReward_3702ac42-c46a-40c6-be73-35041dba50c7";
/// The healer Nettie, Halsin's apprentice, in the druids' chambers, about (-436.2, 1.4, -5.7) (Act1_DEN_Apprentice.txt).
const NETTIE: &str = "S_DEN_Apprentice_7cabf226-e34b-4556-8903-a45d0fe26caf";
/// Set once she was told of the parasite and leads the way to her library (`PROC_DEN_Apprentice_TadpoleSceneSetUp`).
const NETTIE_LEADS: &str = "DEN_DruidLair_Knows_HiddenLibraryEntrance_a883fb97-2402-4ab7-b66b-898c857b0199";
/// Set once her talk in the library has begun (dialog DEN_Apprentice_Cyanide).
const NETTIE_IN_LIBRARY: &str = "DEN_Apprentice_Event_ReachedCyanideDialog_bcc31a3c-72e6-4720-98f1-6b7c2a40c6ba";
/// Set by the oath to swallow her wyvern toxin at the first symptom ("I swear."), and once her scene is over, by the oath or by
/// her death (`PROC_DEN_Apprentice_SetPostScene`).
const NETTIE_SWORN: (&str, &str) = ("DEN_Apprentice_Quest_TookPoison_441540c2-a410-dc95-6b20-ae96109f38c1", "DEN_Apprentice_State_TadpoleSceneDone_694528f9-7991-84b9-2fdd-816daa7dc013");
/// What her scene must never come to: she turns on the party (by an answer, or by her own resolve against the infected), and
/// her thorn poisons somebody ("At Death's Door": worse with every long rest, death at the fourth).
const NETTIE_SPOILT: [&str; 3] = [
    "DEN_Apprentice_Event_NettieTurnsHostile_55b84bac-1247-7b8d-a33f-65491749a02f",
    "DEN_Apprentice_State_HostileToTadpoled_e336c7e3-27b7-4068-adb9-9cf31d310be2",
    "DEN_Apprentice_State_SomeoneGotPoisoned_35ce5ccc-aa41-48f4-aae2-cf0d64572740",
];
/// She was told of the parasite: the journal's step, or the way she leads.
const NETTIE_TOLD: Done = Done::Either(&Done::Step("GLO_Tadpole", "ToldAboutTadpole"), &Done::Flag(NETTIE_LEADS));
/// Her scene is over or can be had no more: sworn, ended, or the leaders dead (her dialog is another from then on).
const NETTIE_OVER: Done = Done::Either(&Done::Either(&Done::Flag(NETTIE_SWORN.0), &Done::Flag(NETTIE_SWORN.1)), &Done::Flag(LEADERS_DEAD));
/// The answers of her talks that lead to the oath with no roll and no thorn, in the order they are asked for, and those that
/// bring her thorn or her staff on (symptoms denied, the arm held out, the oath refused, the door made for).
const OATH: (&[&str], &[&str]) = (
    &[
        "right behind you",
        "less grave cure",
        "i'll take anything that can help",
        "merge my mind",
        "on a mind flayer ship",
        "i swear",
        "should' be changing",
        "what do you want me to do",
        "i'll save halsin",
        "i'll find halsin",
        "already know where to find him",
    ],
    &[
        "just woke up with it",
        "nothing strange",
        "nothing. i'm sure",
        "hold out your arm",
        "pull back",
        "cure me first",
        "hurry up and cure me",
        "you killed him",
        "not taking poison",
        "not going to die",
        "kill myself",
        "lost your mind",
        "don't have time for this",
        "leave",
        "this is a threat",
        "you'll regret it",
    ],
);
/// The parasite jar on the table of the druids' library, about (-446.2, 1.4, 16.2): Nettie's until Halsin is home.
const LIBRARY_JAR: &str = "UNI_TadpolePowerJar_000_828c2d73-e7e9-404b-a10a-f637a2243091";

/// Alfira, the bard on the ledge over the druids' circle, about (283, 22, 494) (dialog DEN_TieflingBard_Bard).
const ALFIRA: &str = "S_DEN_Bard_4a405fba-3000-4c63-97e5-a8001ebb883c";
/// Set once her song is finished, and once she was talked out of it.
const SONG: (&str, &str) = ("DEN_TieflingBard_State_FinishedSong_e8ab958f-015b-f97d-5da4-c599b67e5ba0", "DEN_TieflingBard_State_ConvincedToQuit_43352c49-25c4-1e6c-4531-e6469a9e71c3");
/// Mirkon, the boy the harpies sing to on the cove's shore, about (328, 1, 548) (Act1_DEN_HarpyMeal.txt).
const MIRKON: &str = "S_DEN_CharmedKid_3b92c689-6024-4446-a6c9-584e9e8d77ca";
/// The leader of the cove's four harpies (her perch is at about (342, 3, 542)).
const HARPY: &str = "S_DEN_Harpy_000_e5f24d94-a1a9-40e0-b3ee-fe0480c408d3";
/// Set once the harpies have come down on the shore, and once all four are beaten (or the boy has left it).
const HARPIES_CAME: (&str, &str) = ("DEN_HarpyMeal_Event_HarpiesEntered_97e098b2-74b6-495c-912f-55f23f6842f6", "DEN_HarpyMeal_State_HarpyEncounterOver_48fd55cd-a79a-8b4a-8dd6-901910b5d739");
/// Set once the boy is dead, and once the harpies' leader has killed him as he walked into the water.
const MIRKON_LOST: [&str; 2] = ["DEN_HarpyMeal_State_VictimDead_50cfd9b3-bf92-e441-e166-1466dcf1e185", "DEN_HarpyMeal_Event_LeaderKilledVictim_41f13c54-8ced-cd7c-d77b-448810338340"];
/// The boy is past help, or the grove's peace is over (its end kills him where the harpies still live).
const MIRKON_PAST: Done = Done::Either(&Done::Flag(MIRKON_LOST[0]), &Done::Flag(LEADERS_DEAD));
/// Set once the rescued boy has gone home to the hideout (his thanks heard out, or a night gone by).
const MIRKON_HOME: &str = "DEN_HarpyMeal_Event_KidReturnHideout_8180a3b3-8db8-c60f-4df9-e8b95adb14f4";
/// What is said to the boy before the harpies come and after they are dead, and what is not: the fight ends in his thanks, so
/// all the objectives of the cove hold these.
const MIRKON_HEARD: (&[&str], &[&str]) = (
    &["listen quietly", "struggle against the music", "get back -", "are you all right", "take a breath", "the clever one"],
    &["close your eyes", "pick his pockets", "stop snivelling", "heard enough of your chatter", "not how i usually get paid"],
);
/// The story the boy writes for his rescuer, given in the hideout.
const MIRKON_STORY: &str = "S_DEN_HarpyKidStory_aeb815a0-a504-422e-ac60-8c2f6a588c1b";
/// Doni, the silent boy who keeps the hideout's hatch, about (227, 26, 551) in the Hollow (dialog DEN_General_GruntingKid).
const DONI: &str = "S_GLO_GruntingKid_0f8ef61e-cb63-49e1-a242-677173bff5e0";
/// Set once Doni has opened his hatch.
const HATCH_OPENED: &str = "DEN_GruntingKid_State_HatchOpened_0ff8129d-c04b-4b7d-bf9b-60b55b40fbcc";
/// The hatch behind Doni, about (227, 26, 554), and the ladder that leads back up from the hideout, about (58, 16, 46) there.
pub(super) const HIDEOUT_WAYS: (&str, &str) = ("S_DEN_GruntingKidHatch_4309dd70-89b1-44c7-a000-5790125ae6d1", "S_DEN_GruntingKid_Ladder_8bc74024-f380-4fb4-8c1d-17ecf31a1449");
/// How far from its ladder the hideout reaches, in metres, and no farther (its far end is 51 m from it; Zevlor's cave begins
/// 88 m from it on the level's map, the Underdark's myconids 117 m, the druids' vault 125 m).
pub(super) const HIDEOUT_WIDE: f64 = 70.0;
/// Mol, the children's leader, about (85, 9, 74) in the hideout (dialog DEN_Thieflings_HideoutKid_001).
const MOL: &str = "S_DEN_ThiefHideoutLeader_c8ab1ca6-96bb-467e-91c9-af87bc4d3925";
/// The name of the talk with her.
const MEET_MOL: &str = "meet Mol in the children's hideout";
/// Set once Mol has thanked the party for the boy (the journal's "MetMol": Investigate the Beach is closed by it).
const MOL_THANKED: &str = "DEN_Hideout_Event_ThankedForHarpyKid_ba2e9be4-184d-8fea-09d7-7045d70bc9f1";
/// What a talk with Mol must never come to: her idol's theft agreed to, and her children turned on the party.
const MOL_SPOILT: [&str; 2] = ["DEN_Thieflings_Event_AgreedStealIdol_9d027b80-7b47-5115-2f12-a3b2c9957350", "DEN_Hideout_Event_TurnedKidsHostile_17cfabeb-f1d7-9432-0e29-5aecfcef1a18"];
/// The hideout is not where the host stands (its matters are left for when it is), or the grove's peace is over.
const NOT_IN_HIDEOUT: Done = Done::Either(&Done::Far(HIDEOUT_WAYS.1, HIDEOUT_WIDE), &Done::Flag(LEADERS_DEAD));

/// Edowin, the True Soul who dies before the owlbear's cave as the party comes upon him, about (139, 28, 445)
/// (Act1_FOR_DeathOfATrueSoul.txt), and the gnolls' Flind of the Risen Road, a True Soul too, about (34, 45, 597)
/// (Act1_PLA_ConflictedFlind.txt; the level's file tags it ILLITHID).
const TRUE_SOULS: (&str, &str) = ("S_FOR_PriestConqueringGod_003_21507c79-dfea-421a-b149-4b5646d3941d", "S_PLA_ConflictedFlind_Boss_34464430-fed8-4f50-86d5-bd35846920a0");
/// The names of the two searches: each is done with by being given up (see where they stand in the line).
const SEARCHES: (&str, &str) = ("search the dead True Soul before the owlbear's cave", "search the body of the gnolls' True Soul");
/// What a True Soul's body is answered, the first time one is searched (dialog GLO_Tadpole_TrueSoulCorpse), and what is not.
const BODY_HEARD: (&[&str], &[&str]) = (&["welcome the tadpole"], &["resist it", "force your mind shut"]);

/// How near the drow's war map every hall of the goblins' temple lies, in metres (its door to the camp is 135 m from it), and
/// the height they all lie above. The door is no measure: within `goblins::TEMPLE_WIDE` of it lie, on the level's map, the
/// Zhentarim's hideout (66 m from it), the Underdark from the Selûnite outpost to the myconids (134 m and more) and the druids'
/// vault (192 m); of these only the vault comes near the map (161 m), 52 m below it.
const TEMPLE_REACH: (f64, f64) = (150.0, 20.0);
/// The host stands in the goblins' temple.
const IN_TEMPLE: Done = Done::Both(&Done::Near(WAR_MAP.0, TEMPLE_REACH.0), &Done::Above(TEMPLE_REACH.1));
/// The war chief Dror Ragzlin and the drow Minthara (as `goblins::GOBLIN_LEADERS`, private there).
const CHIEFS: (&str, &str) = ("S_GOB_GoblinKing_11337af0-6a57-426b-a820-c4b00923dd54", "S_GOB_DrowCommander_25721313-0c15-4935-8176-9f134385451b");
/// Set once anybody in the temple has called it to arms: every post is manned, and its small scenes are over
/// (Act1_GOB_BattleStations.txt:184, 315, 498).
const TEMPLE_ALARM: &str = "GOB_BattleStations_Event_ToStation_03a8bd66-c23f-4989-9a7b-775cf475104b";
/// Spike, who with Goblet beats a prisoner on the rack of the goblins' sanctum, about (334, 41, -33) (Act1_GOB_HappyTorturers.txt).
const TORTURER: &str = "S_GOB_Torturers_Spike_3f1fa953-6a0d-4589-adfd-23c69603da2f";
/// Liam, their prisoner: a man of the band that came here with the druid Halsin.
const LIAM: &str = "S_GOB_TorturedAdventurer_0dd6e9f1-d32d-41f1-b230-d540558e0847";
/// One of the torturers' rats, and the mark the script sets on it when the two walk off from their rack, whatever sent them
/// (`PROC_GOB_Torturers_MoveOut`, lines 509-515: a word, a night gone by, the alarm, the prisoner freed).
const TORTURERS_OUT: (&str, &str) = ("S_GOB_Torturers_Rat_000_ccde6943-0165-4885-b888-b4e44c8054bc", "GOB_Torturers_State_MovedOut_a20ec730-dfec-56a7-6cc3-71ff51e16502");
/// Set once they were talked into leaving him, and once both of them are dead.
const TORTURERS_SENT: (&str, &str) = ("GOB_Torturers_State_Persuaded_d68ef3fa-08ba-52b9-8f39-7594dfde5c89", "GOB_Torturers_State_GoblinsDied_3fa02923-ca0b-4f87-9b2d-9f896b523343");
/// Set once they have thrown the host out for good (the parasite's roll lost, a word taken back), and on whoever they turn on.
const TORTURERS_SPOILT: [&str; 2] = ["GOB_Torturers_Failed_c39d86a4-a1dd-d7ec-08cb-7be9ffc7e8a3", "GOB_Torturers_Hostile_a84f8147-fbc2-de26-5149-61147843f2eb"];
/// The torturers have left their prisoner.
const TORTURERS_OFF: Done = Done::Either(&Done::On(TORTURERS_OUT.1, TORTURERS_OUT.0), &Done::Either(&Done::Flag(TORTURERS_SENT.0), &Done::Flag(TORTURERS_SENT.1)));
/// Set once Liam lies on his bedroll in the grove, and once he is dead.
const LIAM_FATE: (&str, &str) = ("GOB_TorturedAdventurer_State_Resting_75e6b157-74c3-4bb1-bba7-c8046cd1486d", "GOB_Torturers_State_PrisonerDied_6208091a-2462-4f0b-abd4-77890be39f11");
/// Set by a lock pick bent on his chains (the roll lost: the pick is gone).
const LIAM_PICK_BENT: &str = "GOB_TorturedAdventurer_Event_RemoveLockpick_f573673e-6fbd-4133-b0eb-57b4a4fa2206";
/// Liam has run from the temple (the step is given as he slips out of sight, Act1_DEN_TorturedAdventurer.txt:24-27), or is dead.
const LIAM_OVER: Done = Done::Either(&Done::Either(&Done::Step("HIDDEN_WLD_Boosters", "GOB_Torturers_Freed"), &Done::Flag(LIAM_FATE.0)), &Done::Either(&Done::Flag(LIAM_FATE.1), &Done::Dead(LIAM)));
/// Set once the war chief's rite over the dead mind flayer has ended, however it ended (Act1_GOB_GoblinKing.txt:228-233), and on
/// whoever he turns on in it (a lie seen through, his mind forced, the truth told: lines 241-251).
const RITE: (&str, &str) = ("GOB_GoblinKing_Event_ScryingEnded_d4740537-1b80-21d2-f2dc-cc875502139a", "GOB_GoblinKing_Event_KingHostile_fa1fd0a0-7815-20a9-04f7-f9bad463d413");
/// The rite was stood through in peace, or is not to be had any more. (Not by its step alone: that is given three answers
/// before the talk ends.)
const RITE_OVER: Done = Done::Either(&Done::Both(&Done::Flag(RITE.0), &Done::Unset(RITE.1)), &Done::Either(&Done::Either(&Done::Dead(CHIEFS.0), &Done::Flag(TEMPLE_ALARM)), &Done::Flag(LEADERS_DEAD)));
/// The drow's war map, on the table of the drow's room off the throne room, about (334, 42, 44) (Act1_GOB_WarMap.txt), and the
/// cache it marks, buried in the forest at about (80, 14, 347): on the stage once dug up.
const WAR_MAP: (&str, &str) = ("S_GOB_WarMap_78c48e45-30f6-47ea-8a53-a3dd960521ac", "S_FOR_WarMap_Stash_876e5a0b-80ed-4f29-a177-e60dbb54e3c5");
/// The drow is down: the same as what ends "strike down the drow who leads the goblins".
const DROW_DOWN: Done = Done::Either(&Done::Dead(CHIEFS.1), &Done::Either(&Done::Status("KNOCKED_OUT", CHIEFS.1), &Done::Flag(LEADERS_DEAD)));
/// The infernal iron in the war chief's hoard behind his throne room, in the treasure pile at about (298, 46, 72).
const HOARD_IRON: &str = "S_ORI_InfernalMetal_001_5f4022b2-848a-4e91-8697-85863f5136c8";
/// Set on every player while one of them (or the camp's chest) holds infernal iron (GLO_Origin_Karlach_PostEA.txt).
pub(super) const HAS_IRON: &str = "GLO_ForgingOfTheHeart_State_HasInfernalMetal_A_0fb4e5c9-f164-4804-88fe-69fc4e88fec1";
/// Set once Dammon has mended Karlach's engine the first time, and (the first unset again) the second time.
const HEART: (&str, &str) =
    ("GLO_ForgingOfTheHeart_State_KarlachUpgraded_a818e2f5-9e0c-4ab3-8c1e-00765d3b892f", "GLO_ForgingOfTheHeart_State_KarlachSecondUpgrade_f6dc0de4-1089-43c0-b392-306a9a44387c");
/// Karlach's engine has been mended, the first time at least.
pub(super) const HEART_MENDED: Done = Done::Either(&Done::Flag(HEART.0), &Done::Flag(HEART.1));

/// Dammon, the tieflings' smith, at the Hollow's forge, about (177, 19, 563).
const DAMMON: &str = "S_DEN_Weaponsmith_e2ad06ec-8034-479a-9f69-b86faea6dc79";
/// Set once the tieflings have taken the road (the long rest after their feast): nobody of theirs is in the grove any more.
const TIEFLINGS_LEFT: &str = "DEN_TieflingRefugees_State_LeftDen_003b304b-f058-4f8a-b9fa-a097e1b6b395";
/// Halsin is back in the grove (the same flag as `goblins::HALSIN_BACK`, private there): he is set down there as soon as he has
/// left the goblins' camp with its leaders dead (Act1_GLO_Halsin.txt:386-393, 209-219), and the library and the vault are
/// unlocked and nobody's from then on (Act1_DEN_DruidLair.txt:393-413).
const HOME: Done = Done::Flag("GLO_Halsin_State_Returned_5af86099-47f9-ba69-199a-fe91292a41bd");
/// The druid Rath, who stood against Kagha, in the druids' cavern, about (-460.5, 0.8, -25.9).
const RATH: &str = "S_DEN_DruidOpposed_322cf8d2-32ee-453f-987e-f12b32652b5d";
/// Set once Rath has promised a reward for Halsin's return (his first talk only, before Kagha stood down), once Halsin, home,
/// has sent the host to him for it (dialog DEN_AttackOnDen_HalsinReturns), and once he has given it: the Rune of the Wolf.
const RATH_REWARD: [&str; 3] = [
    "DEN_ShadowDruid_Knows_RathMentionedReward_786a2868-8dfb-a20f-3910-700f515ef544",
    "DEN_HalsinReturns_Event_SeekRath_07039747-ebb1-9a3f-fb7a-052b6848826f",
    "DEN_ShadowDruid_Event_RathGiveReward_2f353c70-4cb1-6d22-48ca-e313b4ed8d24",
];
/// Set when Rath is dead.
const RATH_DEAD: &str = "DEN_ShadowDruid_State_RathIsPermaDefeated_439d7789-34eb-a928-7881-b557a5f53150";
/// Rath owes the reward and knows it: Halsin is home, and either Rath promised it or Halsin spoke of it.
const RATH_OWES: Done = Done::Both(&HOME, &Done::Either(&Done::Flag(RATH_REWARD[0]), &Done::Flag(RATH_REWARD[1])));
/// Set once Nettie has handed her pouch over, Halsin home (dialog DEN_AttackOnDen_Apprentice), and when she is dead.
const NETTIE_THANKS: (&str, &str) = ("DEN_Apprentice_Event_GiveReward_f7b09592-a221-3414-2ffa-32df23ca4b61", "DEN_Apprentice_State_Dead_900e56ea-6e14-5d93-4425-c2afe466e6f2");
/// The bear Ormn by the water under the Sacred Pool, about (265.2, 1.3, 479.1).
const ORMN: &str = "S_DEN_ZenBear_d4d4bfd2-9639-45bc-a256-2f079e53db29";
/// The name of the word to him: only a journal's step tells it had, so it is done with by being given up as well.
const TELL_ORMN: &str = "tell the bear Ormn that Halsin is home";
/// Set where Halsin had not come home to the grove by the night of the feast: he waits in the party's camp instead
/// (Act1_GLO_Halsin.txt:409-427).
const HALSIN_IN_CAMP: &str = "GLO_Halsin_State_FallbackToCamp_d5ba0fa2-f43e-41ab-a828-960a95c978a7";

/// The grove's talks by a part of the dialog's name: what is said in them and what never, wherever they begin (a walk past sets
/// some of them off, outside any objective: "Say nothing." sent Rolan and his kin out of the grove so, 2026-12-17).
pub(crate) const SCENES: [(&str, &[&str], &[&str]); 20] = [
    // (The quarrel of Aradin and Zevlor at the grove's gate, dialog DEN_RaidingParty_Confrontation, begins of itself as the goblins are driven off: a
    // Persuasion or an Intimidation that stills both is the hidden booster `DEN_Confrontation_PersuadedAradin` (flag `DEN_RaidingParty_State_PeacefulResolution`)
    // and leaves both leaders alive; the blow at either of them is the knocked-out tiefling's way, and no booster.)
    (
        "RaidingParty_Confrontation",
        // (The easy ones first, against 5 and 10; "more violence won't bring back" is against 15.)
        &["you are leaders", "stop bickering", "if you want me to take both", "more violence won't bring back", "stop and think", "want me to knock you both out"],
        &["take a swing at the tiefling", "aim a blow at the human"],
    ),
    ("Prodigy_Group", &["you should all stay", "coin in it if you stay"], &["say nothing", "get out while you can", "why die for", "low blow", "leave"]),
    ("HarpyMeal", MIRKON_HEARD.0, MIRKON_HEARD.1),
    ("General_GruntingKid", &["want to see the dragon"], &["turn around to see", "turn to see", "read his mind", "some gold"]),
    (
        "Thieflings_HideoutKid_001",
        &["happy to help", "shy a few of my belongings", "copy the gesture", "count me out"],
        &["need help with something", "see what i can do", "valuable to me", "criminal gang", "anything to trade", "invest", "pay the fee", "rip your bloody tail off"],
    ),
    ("DEN_Stargazing", NADIRA_HEARD.0, NADIRA_HEARD.1),
    ("TieflingBard", &["let me see if i can help", "the song about", "nod in encouragement"], &["hand me that lute", "snatch", "smash", "blank slate", "worst lyrics"]),
    ("IrritatedTiefling", &["having some trouble", "try this swing"], &["try hitting the target", "read his thoughts"]),
    ("Thieflings_CaughtThief", &["i won't get angry"], &["get out of my sight", "grab her", "lunge"]),
    ("Thieflings_Trainer", &["watch over your kin"], &["soak the battlefield", "bad news, children", "get them killed"]),
    ("GuardedEntrance_ParentsWithKid", &["meet again under better circumstances"], &["more than a thanks", "keep her in line"]),
    ("DEN_Apprentice", OATH.0, OATH.1),
    ("GoblinScouts_Captive", &["how did those goblins slip", "was no one looking"], &["finish what they started"]),
    ("Tadpole_TrueSoulCorpse", BODY_HEARD.0, BODY_HEARD.1),
    // (The side quests' talks that begin of themselves when the party comes near: Mayrina at her husband's grave, the half-elf of the inn, the Zhentarim's
    // shipment guard, the artist in the hideout, the crèche's captain; what each is told is set down where its objective is, in `side`.)
    ("Hag_Hagspawn_ResurrectHusband", super::side::hag::GRAVE_TALK.0, super::side::hag::GRAVE_TALK.1),
    ("PLA_StuckHalfElf_Freed", super::side::zhent::BENRYN_TALK.0, super::side::zhent::BENRYN_TALK.1),
    ("PLA_ZhentShipment_Agent_001", super::side::zhent::RUGAN_TALK.0, super::side::zhent::RUGAN_TALK.1),
    ("PLA_ZhentDungeon_DoubtingArtist", super::side::zhent::ARTIST_FREEING.0, super::side::zhent::ARTIST_FREEING.1),
    ("CRE_ChainOfCommand_Captain", super::side::lathander::CAPTAIN_TALK.0, super::side::lathander::CAPTAIN_TALK.1),
    // (The squirrel Timber, dialog DEN_General_Squirrel: her talk is had once, whoever's objective is pursued when she is come upon. Met
    // while the bear statue was sought, "All right, you win. I'm leaving." was the civil answer and the talk was over for good,
    // 2026-12-18. With Speak with Animals: the classes' threats against 5, the kind word or the plain threat against 10; without it,
    // the creature studied and scolded, against 10, bg3.wiki, Timber.)
    (
        "General_Squirrel",
        &[
            "what was that for",
            "calm down",
            "fry you to a crisp",
            "i will eat you",
            "wonderful patch of land",
            "plenty of room",
            "back off, squirrel",
            "study the creature",
            "scold her",
            "get out of here. now",
            "growl threateningly",
        ],
        &["kick", "i'm leaving", "you win", "last words", "keep quiet", "waste of space"],
    ),
];

/// The stretch, in order: the grove from its gate, the True Souls' bodies, the goblins' temple at peace.
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    // The look-out hill east of the gate. Nadira and the bugbear (bg3.wiki/wiki/Nadira, /Bugbear_Assassin: level 3, 18 hit
    // points on Explorer, a poisoned morningstar). It stands hidden by her since the plea at the gate (Act1_DEN_Misc.txt:
    // 1107-1112); a player inside S_DEN_BugbearNinjaActivateArea, (249, 42, 452), sets it sneaking to her (1138-1150), and a
    // blow from afar starts the fight as well (1187-1197): it is struck from range, before it reaches her 8 hit points. She
    // dies too if the grove's peace ends with nobody of the party in it (1114-1128). Her thanks begin of themselves the
    // moment it is dead (Act1_DEN_Stargazing.txt:39-56), under this objective: it holds her answers.
    Objective {
        optional: true,
        stays: true,
        sleepless: true,
        prefer: NADIRA_HEARD.0,
        avoid: NADIRA_HEARD.1,
        focus: &[BUGBEAR],
        guard: &[NADIRA],
        ..plain("kill the bugbear that stalks Nadira", "WLD_Main_A", Goal::Attack(BUGBEAR), Done::Either(&Done::Either(&Done::Flag(BUGBEAR_DEAD), &Done::Gone(BUGBEAR)), &NADIRA_PAST))
    },
    // (Dialog DEN_Stargazing: her greeting "You have good timing..." writes HIDDEN_WLD_Boosters/DEN_Stargazing_Rescued, 50
    // experience at level 4. She takes Wyll for a devil's man: "Coin? Mistress? You lost me.", "You wouldn't believe me if I
    // told you.", then "[PERSUASION] A mind flayer abducted me, and its ship went straight to Avernus." against 5: she gives
    // her soul coin unasked. Never the lie ("[DECEPTION] You got me. Hand the coin over...") nor a threat.)
    Objective {
        optional: true,
        prefer: NADIRA_HEARD.0,
        avoid: NADIRA_HEARD.1,
        ..plain(
            HEAR_NADIRA,
            "WLD_Main_A",
            Goal::Talk(NADIRA),
            Done::Either(&Done::Either(&Done::Held(SOUL_COIN), &Done::Step("HIDDEN_WLD_Boosters", "DEN_Stargazing_Rescued")), &Done::Either(&Done::GivenUp(HEAR_NADIRA), &NADIRA_PAST)),
        )
    },
    // Down into the Hollow. Rolan, Lia and Cal, (205, 26, 531) (GLO_Prodigy.txt:36-92; dialog DEN_Prodigy_Group, theirs while
    // the grove is at peace and the argument is not over): "[PERSUASION] You should all stay. A single blade could make a
    // difference." against 10 (Staying; HIDDEN_WLD_Boosters/DEN_Prodigy_Persuaded, 25 experience); lost, "You want fortune?
    // There's coin in it if you stay." keeps them all the same. "Say nothing.", "Get out while you can...", "Why die for
    // those who can't defend themselves?", "That's a low blow." and "Leave." all end in Leaving: they walk out of the grove,
    // and the second act is played without them and without the tieflings saved with them (Act2_HAV_TieflingSurvivors.txt:
    // 150-296, "SavedNoRolanSetup"). Leaving said in this talk is a save loaded; found set before it, it is done with (the
    // bot said nothing to them in passing, 2026-12-17: only an older save has them back).
    Objective {
        optional: true,
        guided: true,
        prefer: &["you should all stay", "coin in it if you stay"],
        avoid: &["say nothing", "get out while you can", "why die for", "low blow", "leave"],
        undo: &[ROLAN_MIND.1],
        ..plain(
            "talk Rolan and his kin into staying",
            "WLD_Main_A",
            Goal::Talk(ROLAN),
            Done::Either(&Done::Either(&Done::Flag(ROLAN_MIND.0), &Done::Flag(ROLAN_MIND.1)), &Done::Either(&Done::Gone(ROLAN), &Done::Flag(LEADERS_DEAD))),
        )
    },
    // Guex at his dummy, (206, 26, 556) (dialog DEN_IrritatedTiefling; bg3.wiki/wiki/Guex): "Interesting technique. Having
    // some trouble?", then Wyll's own "Try this swing. A little number I call 'The Legend's Strike'.", which needs no roll:
    // Improved, his battleaxe (S_DEN_IrritatedReward, Act1_DEN_Misc.txt:316-317) and HIDDEN_WLD_Boosters/
    // DEN_IrritatedTiefling_Trained (25 experience). Never "Try hitting the target." (NoImprovement: nothing more is had).
    Objective {
        optional: true,
        prefer: &["having some trouble", "try this swing"],
        avoid: &["try hitting the target", "surrender", "read his thoughts"],
        ..plain("show Guex the Legend's Strike", "WLD_Main_A", Goal::Talk(GUEX), Done::Either(&Done::Either(&Done::Flag(GUEX_TAUGHT.0), &Done::Flag(GUEX_TAUGHT.1)), &Done::Flag(LEADERS_DEAD)))
    },
    // Okta's gruel, (196, 19, 552) (dialog DEN_General_RefugeeChef; Act1_DEN_Misc.txt:872-878): at the first meeting only she
    // offers a bowl, "Take a bowl.": a meal for the camp's supplies, for nothing. Before the traders' round, which is her
    // first meeting otherwise.
    Objective {
        optional: true,
        prefer: &["take a bowl", "take the bowl"],
        avoid: &["not hungry", "beneath me", "i'm good"],
        ..plain("take a bowl of Okta's gruel", "WLD_Main_A", Goal::Talk(OKTA), Done::Either(&Done::Flag(GRUEL_TAKEN), &Done::Flag(LEADERS_DEAD)))
    },
    // Aradin, drinking in the Hollow's corner, (163, 20, 545) (Act1_DEN_AdventurersQuest.txt; dialog DEN_AdventurerLeader):
    // his tale of the Nightsong opens "Find the Nightsong" in the journal (SHA_Nightsong: HeardOf, LearnedLocation) and tells
    // of Lorroakan's bounty. No experience in it: the first to be dropped if the visit is to be shorter.
    Objective {
        optional: true,
        prefer: &["stand up for your crew", "where did the goblins come from", "lost track of the druid", "look at that contract", "where to find the relic", "how'd you end up here", "thanks"],
        avoid: &["attractive faces", "drink to celebrate", "more fun when", "miserable company", "left him to die", "friendlier", "attack", "leave"],
        ..plain("hear Aradin out on the Nightsong", "WLD_Main_A", Goal::Talk(ARADIN), Done::Either(&Done::Flag(ARADIN_TOLD), &Done::Either(&Done::Dead(ARADIN), &Done::Flag(LEADERS_DEAD))))
    },
    // Zorru, by the storage hut, (205, 22, 573) (Act1_OriginMoments_Laezel.txt; bg3.wiki/wiki/Zorru): with Lae'zel there his
    // talk is hers (DEN_ThingLikeMe_OM_Laezel_COM), and he marks the githyanki patrol on the map either way ("The map. Show
    // me.": GLO_Tadpole's step TieflingToldCreche, 60 experience at level 4). She is held back ("Hold it, Lae'zel. I'll see
    // to this one.", "Enough. Stand down", "Information. Where did you see the githyanki?"): made to bow he tells the same,
    // and only who approves differs. "Nothing. We're done with you." loses the mark. He is gone from the grove as soon as the
    // leaders are dead (Act1_DEN_Misc.txt:102-109).
    Objective {
        optional: true,
        with: &[LAEZEL],
        prefer: &["i'll see to this one", "stand down", "you can breathe again", "where did you see the githyanki", "apologies for my companion"],
        avoid: &["do as she says", "menacing glare", "do as you must", "on your knees", "done with you", "snivelling", "leave him bowing", "leave"],
        ..plain("ask Zorru where he met the githyanki", "WLD_Main_A", Goal::Talk(ZORRU), Done::Either(&Done::Flag(ZORRU_HEARD), &Done::Flag(LEADERS_DEAD)))
    },
    // The Underground Passage (the game's area DEN_Tunnels; bg3.wiki/wiki/Underground_Passage): a pocket of the map around
    // (-436, 6, -188), entered by stone doors that set their user down inside. The Hollow's is on the ledge behind the
    // makeshift prison, (203.6, 19.7, 602.3), found by a passive Perception against 5 within 10 m. Findal, whom four goblin
    // scouts have beaten down in it, is killed by the script as soon as the leaders die (Act1_DEN_GoblinScouts.txt:222-243).
    Objective { optional: true, ..plain("enter the passage under the grove", "WLD_Main_A", Goal::Use(PASSAGE_DOORS.0), Done::Either(&IN_PASSAGE, &Done::Either(&FINDAL_OVER, &FINDAL_LEFT))) },
    // (The Rune of the Bear, (-431.0, 6.4, -173.6), on the way and 6 m from the scouts: one use stills the bear statues of
    // this stretch (2d6 fire and Burning on a Dexterity throw lost against 12, by the wiki); a second use would wake them
    // again, so it is done with as soon as the flag is clear. The fight may begin here: Findal is kept alive in it.
    // The statues fire at whoever they see until their rune is used, and the party took three blows on the way to it, and "left" the
    // place: walked back out of the passage, the rune unused, or went off by the map to a waypoint (2026-12-18, twice that day). The
    // rune is what ends the harm, so it is gone to through it: `braves`.)
    Objective {
        optional: true,
        braves: true,
        guard: &[FINDAL],
        needs: Some(&IN_PASSAGE),
        ..plain("still the bear statue under the grove", "WLD_Main_A", Goal::Use(BEAR_RUNE), Done::Either(&Done::Unset(BEAR_AWAKE), &FINDAL_OVER))
    },
    // (The four stand over Findal 40 m in: plain goblins, far below the party. He lies at 1 hit point and is not a target of
    // theirs while the fight lasts (the tag AI_IGNORED_TARGET): only the party's own spells of an area can kill him.)
    Objective { optional: true, guard: &[FINDAL], needs: Some(&IN_PASSAGE), ..plain(FINDAL_STEPS[0], "WLD_Main_A", Goal::Attack(SCOUTS[0]), Done::Either(&SCOUTS_DEAD, &FINDAL_OVER)) },
    // (The other statues of the passage are awake still, the wolf's and the two eagles' (one rune each, Act1_DEN_GoblinScouts.txt:45-47; the
    // bg3.wiki's Underground Passage: "directly interact with the rune that corresponds with the statue's animal shape"), and fire at
    // whoever stands in their sight: the healing of Findal, and every walk through the passage after, went under their fire. The
    // scouts down, the runes are used one after the other, through the fire: they are what ends it. Each is used once: a second use of
    // a rune wakes its statues again, so each is done with as soon as its flag is clear.)
    Objective {
        optional: true,
        braves: true,
        needs: Some(&IN_PASSAGE),
        ..plain("still the wolf statue under the grove", "WLD_Main_A", Goal::Use(WOLF_RUNE), Done::Either(&Done::Unset(WOLF_AWAKE), &FINDAL_OVER))
    },
    Objective {
        optional: true,
        braves: true,
        needs: Some(&IN_PASSAGE),
        ..plain("still the eagle statues under the grove", "WLD_Main_A", Goal::Use(EAGLE_RUNE), Done::Either(&Done::Unset(EAGLE_AWAKE), &FINDAL_OVER))
    },
    // (Any healing that leaves him above 0 hit points with one of the party in the passage sets SavedCaptive (lines 367-392).
    // Cure Wounds is Shadowheart's: where nobody has it ready the cast is given up, and his thanks with it.)
    Objective { optional: true, needs: Some(&IN_PASSAGE), ..plain(FINDAL_STEPS[1], "WLD_Main_A", Goal::Cast("Target_CureWounds", FINDAL), Done::Either(&Done::Flag(FINDAL_HEALED), &FINDAL_OVER)) },
    // (Healed, the scouts dead, he speaks (dialog DEN_GoblinScouts_Captive): "Oh, thank you, thank you. I thought I was going
    // to die down here." gives HIDDEN_WLD_Boosters/DEN_GoblinScouts_SavedDruid with its first line (25 experience at level 4,
    // and a Folk Hero's inspiration); "How did those goblins slip into the grove?", "I must tell the others what happened."
    // sets SavedDruid. Never "Don't thank me yet. I'm here to finish what they started.": he turns on the party.)
    Objective {
        optional: true,
        prefer: &["how did those goblins slip", "was no one looking"],
        avoid: &["finish what they started"],
        needs: Some(&Done::Flag(FINDAL_HEALED)),
        ..plain(FINDAL_STEPS[2], "WLD_Main_A", Goal::Talk(FINDAL), FINDAL_OVER)
    },
    Objective { optional: true, passage: true, ..plain("leave the passage under the grove", "WLD_Main_A", Goal::Use(PASSAGE_DOORS.1), Done::Far(BEAR_RUNE, PASSAGE_WIDE)) },
    // (Dammon, Arron, the hag at her stall, the tieflings' cook and the boy with the rings: all but Arron are gone from here once
    // the goblins' leaders are dead and the tieflings take the road. After the cook's bowl, and before the hideout: a trade
    // shut at the boy's stall sends Silfy for the buyer's pockets (Act1_DEN_Thieflings_Pickpockets.txt:113-136), and what
    // she takes Mol gives back below.)
    Objective { optional: true, ..plain("buy from the grove's traders", "WLD_Main_A", Goal::Shop(shops::GROVE), Done::GivenUp("buy from the grove's traders")) },
    // The freed child's parents at the druids' gate, (261, 16, 530) (Act1_DEN_SacredPond_GuardedEntrance.txt:49-68, 440-480):
    // once Arabella has run to them, the next talk to any of the three is DEN_GuardedEntrance_ParentsWithKid, once:
    // DEN_SnakeCourt/ParentThankful (60 experience at level 4) and Komira's Locket from Locke ("It's not much, but here...").
    Objective {
        optional: true,
        prefer: &["meet again under better circumstances"],
        avoid: &["more than a thanks", "keep her in line", "light-fingered"],
        ..plain(
            PARENTS_THANKS,
            "WLD_Main_A",
            Goal::Talk(KOMIRA),
            Done::Either(
                &Done::Either(&Done::Step("DEN_SnakeCourt", "ParentThankful"), &Done::Either(&Done::Held(KOMIRA_LOCKET), &Done::GivenUp(PARENTS_THANKS))),
                &Done::Either(&Done::Unset(ARABELLA_FREED), &Done::Either(&Done::Flag(ARABELLA_DIED), &Done::Flag(LEADERS_DEAD))),
            ),
        )
    },
    // Get Help from Healer Nettie (journal GLO_Tadpole; Act1_DEN_Apprentice.txt; bg3.wiki/wiki/Nettie). In the druids'
    // chambers, (-436.2, 1.4, -5.7). Dialog DEN_Apprentice, the honest way, with no roll: (the bird first: "Wait patiently.")
    // "Healing. Looks like I came to the right person.", "No good way of putting this. I... uh... have a tadpole in my head.",
    // "You know of them? Can you help me?": "Come, follow me." (ToldAboutTadpole, 60 experience at level 4). Only her
    // hostility is taken back; not `guided` (with `undo` one talk that leaves it undone loads the save: `orders::rolled`).
    Objective {
        optional: true,
        prefer: &["wait patiently", "looking for nettie", "came to the right person", "tadpole in my head", "crawled into my eye", "can you help me", "the very same"],
        avoid: &["more important than some bird", "very tired indeed", "i ask everyone that question", "look elsewhere", "just pets", "prod"],
        undo: &[NETTIE_SPOILT[0], NETTIE_SPOILT[1]],
        ..plain("tell the healer Nettie of the parasite", "WLD_Main_A", Goal::Talk(NETTIE), Done::Either(&NETTIE_TOLD, &NETTIE_OVER))
    },
    // (She walks to her library's door, (-440.1, 1.2, 8.7), and opens it; who is infected and comes in is spoken to at once
    // (dialog DEN_Apprentice_Cyanide). The jar on her table is 1.6 m from her chair: walking to it is walking in; a talk to
    // her on the way is "Let's go, the workshop's this way." and no more. The honest answers lead to the oath with no roll:
    // "Thank you, I'll take anything that can help.", "I can merge my mind with anyone else that's infected.", "On a mind
    // flayer ship - I was kidnapped and infected.", "I swear." (TookPoison: her vial of wyvern toxin is handed over, and the
    // library unlocked), "All right, I'll save Halsin." Symptoms denied bring her thorn, the oath refused her staff: taken back.)
    Objective {
        optional: true,
        prefer: OATH.0,
        avoid: OATH.1,
        undo: &NETTIE_SPOILT,
        needs: Some(&NETTIE_TOLD),
        ..plain("follow the healer Nettie into her library", "WLD_Main_A", Goal::Reach(LIBRARY_JAR, 4.0), Done::Either(&Done::Flag(NETTIE_IN_LIBRARY), &NETTIE_OVER))
    },
    // (Only where that talk ended short of the oath (dialog DEN_Apprentice_LockedUp, the door locked behind the party): "And?
    // Will you swear you'll take the poison?", "I swear, Nettie.")
    Objective {
        optional: true,
        prefer: OATH.0,
        avoid: OATH.1,
        undo: &NETTIE_SPOILT,
        needs: Some(&Done::Flag(NETTIE_IN_LIBRARY)),
        ..plain("swear the healer Nettie's oath", "WLD_Main_A", Goal::Talk(NETTIE), NETTIE_OVER)
    },
    // Alfira's song, on the ledge over the druids' circle, (283, 22, 494) (dialog DEN_TieflingBard_Bard; bg3.wiki/wiki/
    // Alfira). Without a roll: "Stay silent and listen." or "Are you all right?", "Let me see if I can help.", "First things
    // first - what's the song about?", "Nod in encouragement and gesture to her lute.": FinishedSong and HIDDEN_WLD_Boosters/
    // DEN_TieflingBard_Helped (25 experience). Playing along ("Hand me that lute...") is two Performance rolls, 15 and 10, at
    // +4: not taken. She hears one helper only: a second talk is "Sorry, I need to do this on my own."
    Objective {
        optional: true,
        prefer: &["stay silent and listen", "are you all right", "let me see if i can help", "the song about", "nod in encouragement", "cry as much as you need", "sounds terrible"],
        avoid: &[
            "hand me that lute",
            "snatch",
            "smash",
            "into your pack",
            "give up",
            "blank slate",
            "never mind",
            "perfectly awful",
            "worst lyrics",
            "best of luck",
            "not the time for music",
            "your life",
            "toughen up",
        ],
        ..plain("help Alfira finish her song", "WLD_Main_A", Goal::Talk(ALFIRA), Done::Either(&Done::Either(&Done::Flag(SONG.0), &Done::Flag(SONG.1)), &Done::Flag(LEADERS_DEAD)))
    },
    // Investigate the Beach (journal DEN_HarpyMeal; bg3.wiki/wiki/Investigate_the_Beach, /Harpy: level 3, 16 hit points on
    // Explorer, their Luring Song a wisdom throw within 25 m, ended by a blow that breaks the singer's concentration). The
    // boy's talk begins of itself when he sees one of the party in S_DEN_KidDialogZone, (336, 1, 548) (Act1_DEN_HarpyMeal.txt:
    // 100-126). Dialog DEN_HarpyMeal_CharmedVictim: "Listen quietly.", "[WISDOM] Struggle against the music's pull." against 5
    // (won: the speaker cannot be lured in the fight, 256-270), "Get back - it's a trick!". Never "Close your eyes and listen
    // to the song." (the speaker walks into the water with him). Once he is seen, a long rest or leaving the grove kills him
    // (944-962), and so does the end of the grove's peace (965-975): no rest and no map until he has gone home. The fight may
    // begin under this objective: it holds the fight's wishes too, and the host is blessed before the talk.
    Objective {
        optional: true,
        stays: true,
        sleepless: true,
        prefer: MIRKON_HEARD.0,
        avoid: MIRKON_HEARD.1,
        focus: &[HARPY],
        guard: &[crate::play::story::HOST],
        wards: &["Target_Bless"],
        undo: &MIRKON_LOST,
        ..plain("hear the boy on the cove's shore", "WLD_Main_A", Goal::Talk(MIRKON), Done::Either(&Done::Either(&Done::Flag(HARPIES_CAME.0), &Done::Flag(HARPIES_CAME.1)), &MIRKON_PAST))
    },
    // (The four come down around him; their leader kills the boy two seconds after he has walked within 10 m of her, unless
    // the fight is on by then (541-564): she is struck first and at once, from range (they stand on rocks; nobody need go into
    // the water). In the fight he cannot die (612-630). Stepping under her perch, (341, 2, 542), starts it too where the talk
    // never ran (645-659). The boy dead is a save loaded. After the last harpy he runs up and thanks whoever stands nearest
    // (755-767), under this objective: it holds his answers.)
    Objective {
        optional: true,
        stays: true,
        sleepless: true,
        prefer: MIRKON_HEARD.0,
        avoid: MIRKON_HEARD.1,
        focus: &[HARPY],
        guard: &[MIRKON],
        undo: &MIRKON_LOST,
        ..plain("kill the harpies of the cove", "WLD_Main_A", Goal::Attack(HARPY), Done::Either(&Done::Flag(HARPIES_CAME.1), &Done::Flag(LEADERS_DEAD)))
    },
    // (Dialog DEN_HarpyMeal_AfterHarpyEncounter: "They're gone. Are you all right?", "Take a breath, deep and slow. You're safe
    // now.": he names Doni and the "Dragon's Lair" (journal ToldDragonLair, the pass Doni asks for) and goes home. Never "Stop
    // snivelling or they'll be back...": he runs off unthanked and Doni's hatch stays shut; a night before his thanks sends
    // him home unthanked as well (884-894).)
    Objective {
        optional: true,
        stays: true,
        sleepless: true,
        prefer: MIRKON_HEARD.0,
        avoid: MIRKON_HEARD.1,
        ..plain(
            "hear the boy the harpies sang to",
            "WLD_Main_A",
            Goal::Talk(MIRKON),
            Done::Either(&Done::Either(&Done::Flag(MIRKON_HOME), &Done::Step("DEN_HarpyMeal", "ToldDragonLair")), &MIRKON_PAST),
        )
    },
    super::kids::TRICK,
    super::kids::BY_BARTH,
    super::kids::BY_MELI,
    // Back up in the Hollow: Doni, (227, 26, 551) (dialog DEN_General_GruntingKid). "Doni, isn't it? I want to see the Dragon's
    // Lair." is offered once the boy has named him: he opens his hatch (HatchOpened; journal DEN_HarpyMeal/DoniShownWay;
    // HIDDEN_WLD_Boosters/DEN_GruntingKid_Persuaded, 25 experience). Without the boy's word: "[INSIGHT] Where the hells did
    // you disappear to before?" then "[PERSUASION] Is it a chest? A door? Can you show me where it is?", both against 10.
    // Never "Turn around to see what has his attention." (he is gone through the wall until a night has passed), his mind
    // read (a lost roll is a fight with children), nor gold.
    Objective {
        optional: true,
        guided: true,
        prefer: &["want to see the dragon", "where the hells did you disappear", "can you show me where it is"],
        avoid: &["turn around to see", "turn to see", "read his mind", "some gold"],
        ..plain(
            "ask Doni for the Dragon's Lair",
            "WLD_Main_A",
            Goal::Talk(DONI),
            Done::Either(&Done::Either(&Done::Flag(HATCH_OPENED), &Done::Step("DEN_HarpyMeal", "DoniFled")), &Done::Flag(LEADERS_DEAD)),
        )
    },
    // (The hatch, (227, 26, 554), is seen and unlocked once HatchOpened is set, and the ladder below stands then
    // (Act1_DEN_Thieflings_Hideout.txt:556-562). The hideout is another place on the level's map; entering it writes
    // DEN_Thieflings/EnteredHideout (1018-1025). With Arabella freed or the boy home the children are friends and nobody
    // minds the party there (BefriendedThieflings, 141-143).)
    Objective {
        optional: true,
        ..plain(
            "go down Doni's hatch",
            "WLD_Main_A",
            Goal::Use(HIDEOUT_WAYS.0),
            Done::Either(
                &Done::Either(&Done::Near(HIDEOUT_WAYS.1, HIDEOUT_WIDE), &Done::Step("DEN_Thieflings", "EnteredHideout")),
                &Done::Either(&Done::Either(&Done::Unset(HATCH_OPENED), &Done::Flag(MOL_THANKED)), &Done::Either(&Done::GivenUp(MEET_MOL), &Done::Flag(LEADERS_DEAD))),
            ),
        )
    },
    // (Mol, (85, 9, 74) (dialog DEN_Thieflings_HideoutKid_001): her greeting thanks the party for the boy of itself
    // (ThankedForHarpyKid: journal MetMol, Investigate the Beach closed). "Happy to help."; were the party robbed by Silfy,
    // "I'm shy a few of my belongings - one of your associates robbed me." has them back for nothing from a friend
    // (DEN_Thieflings/DoneTookGoods, 60 experience). Never "Thought you might need help with something." nor "I'll see what I
    // can do." (her idol's theft agreed to: a save loaded), her trade, her fee, a threat (her children turn on the party).)
    Objective {
        optional: true,
        prefer: &["happy to help", "shy a few of my belongings", "copy the gesture", "got foresight", "mess with any of your gang", "count me out"],
        avoid: &[
            "need help with something",
            "see what i can do",
            "valuable to me",
            "criminal gang",
            "anything to trade",
            "invest",
            "taking advantage",
            "keep these kids in check",
            "pay the fee",
            "rip your bloody tail off",
            "not giving you anything",
            "flail snail",
            "paying for anything",
            "read her mind",
        ],
        undo: &MOL_SPOILT,
        ..plain(MEET_MOL, "WLD_Main_A", Goal::Talk(MOL), Done::Either(&Done::Flag(MOL_THANKED), &NOT_IN_HIDEOUT))
    },
    // (The boy stands by her, about (90, 12, 73), once he is home; dialog DEN_HarpyMeal_InHideout: "You came! ... So I wrote
    // you a story!", "Aren't you the clever one? That's very kind.": his story is given. A keepsake.)
    Objective {
        optional: true,
        prefer: MIRKON_HEARD.0,
        avoid: MIRKON_HEARD.1,
        ..plain("take the story the rescued boy wrote", "WLD_Main_A", Goal::Talk(MIRKON), Done::Either(&Done::Either(&Done::Held(MIRKON_STORY), &Done::Flag(MIRKON_LOST[0])), &NOT_IN_HIDEOUT))
    },
    super::kids::STASH,
    // (Back up the ladder, which comes out at Doni's hatch.)
    Objective { optional: true, passage: true, ..plain("climb out of the children's hideout", "WLD_Main_A", Goal::Use(HIDEOUT_WAYS.1), Done::Far(HIDEOUT_WAYS.1, HIDEOUT_WIDE)) },
    super::kids::TO_BARTH,
    // The True Souls' bodies the party left unsearched (GLO_Tadpole_PostEA.txt:232-290): a specimen is put on such a body only
    // when it is asked to be searched, and the first one of a game speaks first (dialog GLO_Tadpole_TrueSoulCorpse: "Let
    // your body guide you - welcome the tadpole's influence." has the specimen put in the speaker's pack; the two rolls that
    // resist let the parasite crawl away). No crime in anybody's sight: a True Soul's body answers the search by its own rule,
    // before any rule of theft (_CRIME_CrimeTriggers.txt:6205-6223). No flag and no journal step tells a body searched, and
    // the specimen is not on it before: each search is done with by being given up, which today is five minutes of opening
    // the body (`orders::OPTIONAL_TIME`), and at once when the dead-body arm of `Goal::Attack` gives the objective up as soon
    // as `loot::open_body` has run through (see grove.md). Edowin, (139, 28, 445), on the road west of the grove's gate: he
    // dies in his kin's talk with the party, and Andrick and Brynna stand over him, so the looting in passing leaves him.
    Objective {
        optional: true,
        prefer: BODY_HEARD.0,
        avoid: BODY_HEARD.1,
        needs: Some(&Done::Dead(TRUE_SOULS.0)),
        ..plain(SEARCHES.0, "WLD_Main_A", Goal::Attack(TRUE_SOULS.0), Done::GivenUp(SEARCHES.0))
    },
    // (The Flind, (34, 45, 597), before the cave the Zhentarim hold out in on the Risen Road. Rugan and Olly, at (38, 41, 623)
    // and (40, 41, 620), see the body from their cave's mouth, 17 to 25 m off: the looting in passing left it for them. They
    // are no owners of a gnoll's body.)
    Objective {
        optional: true,
        prefer: BODY_HEARD.0,
        avoid: BODY_HEARD.1,
        needs: Some(&Done::Dead(TRUE_SOULS.1)),
        ..plain(SEARCHES.1, "WLD_Main_A", Goal::Attack(TRUE_SOULS.1), Done::GivenUp(SEARCHES.1))
    },
    // Inside the goblins' temple, while it is at peace: each of these waits for the party to stand there (the camp's stretch
    // brings it in), and is taken up before that stretch goes on. Spike and Goblet beat Liam on their rack in the east wing,
    // (334, 41, -33) (dialog GOB_Torturers_Torture: it begins of itself on whoever steps into the trigger about them,
    // Act1_GOB_HappyTorturers.txt:285-291). They are sent off by a word, never fought and never helped at their work. "Go
    // have yourselves a drink. Your boss sent me to relieve you." is [Deception] against 20, and lost costs nothing; "Leave,
    // both of you." is the parasite's [Wisdom] against 10 (once a long rest). Either won sets GOB_Torturers_Persuaded on the
    // host, and the two walk off to drink (193-195, 500-515). The parasite's roll lost, or "Another time.", has the host
    // thrown out for good (GOB_Torturers_Failed), and "Attack the goblins." makes enemies of them: taken back.
    Objective {
        optional: true,
        guided: true,
        prefer: &["leave, both of you", "sent me to relieve you"],
        avoid: &["through his paces", "master show you", "shut up and watch", "rather watch", "another time", "attack the goblins", "thoughts", "your club", "get results", "real talent"],
        undo: &TORTURERS_SPOILT,
        needs: Some(&IN_TEMPLE),
        ..plain(
            "send the goblins' torturers off their prisoner",
            "WLD_Main_A",
            Goal::Talk(TORTURER),
            Done::Either(&Done::Either(&TORTURERS_OFF, &LIAM_OVER), &Done::Either(&Done::Flag(TORTURERS_SPOILT[0]), &Done::Flag(LEADERS_DEAD))),
        )
    },
    // (Liam, on the rack at (336, 42, -33), once they have left him (dialog GOB_TortureredAdventurer; freed under their eyes he
    // is their enemy: 254-260). He is calmed, promised his freedom, and his chains picked in the talk itself: "Pick the lock."
    // is [Sleight of Hand] against 12, offered while the party holds thieves' tools (739-763): when the talk ends he runs for
    // a crack in the wall, and as he slips out of sight the script gives HIDDEN_WLD_Boosters/GOB_Torturers_Freed (25
    // experience; Act1_DEN_TorturedAdventurer.txt:24-27) and a Folk Hero his inspiration (Act1_GLO_Backgrounds_Goals.txt:
    // 1132-1142). A roll lost bends the pick: taken back. Left on the rack over a night he hangs in a faint, and a healing
    // potion is poured into him first. The alarm sends the torturers off as well: he is freed after the fights then.)
    Objective {
        optional: true,
        guided: true,
        prefer: &["use the key", "pick the lock", "get you free", "not going to leave you", "here to help", "healing potion"],
        avoid: &["pain stops when you answer", "rot down here", "keep trying", "be patient", "thumb", "little pain"],
        undo: &[LIAM_PICK_BENT],
        needs: Some(&Done::Both(&IN_TEMPLE, &TORTURERS_OFF)),
        ..plain("free the torturers' prisoner from the rack", "WLD_Main_A", Goal::Talk(LIAM), LIAM_OVER)
    },
    // (The war chief Dror Ragzlin questions a dead mind flayer before his throne, (297, 42, 44) (dialog GOB_GoblinKing_Scrying:
    // he begins it himself on whoever he spots 15 m before him, Act1_GOB_GoblinKing.txt:203-212, and it is had once only). The
    // strike on him would walk into it: it is stood through first, for the rite's own experience (the node "Riddles, all of
    // it." sets HIDDEN_WLD_Boosters/GOB_GoblinKing_Performed, 50 at level 4). The host lets him ask; the corpse shows its
    // killer's face ("You. You're no True Soul."), and "It's a mistake. I'm a True Soul, remember? We connected." is
    // [Persuasion] against 10; then "Consider it done." to being sent to the drow (a journal's step and no more:
    // Act1_DEN_Journal.txt:450-454). A lost roll, the truth told, or his mind forced turns him on the host: taken back.)
    Objective {
        optional: true,
        guided: true,
        prefer: &["true soul, remember", "feel our", "consider it done", "continue the questioning", "speak freely", "ceremony proceed", "go ahead"],
        avoid: &[
            "tell the truth",
            "drop the ruse",
            "attack the hobgoblin",
            "thrust yourself",
            "penetrate",
            "dig into",
            "detect thoughts",
            "dirty work",
            "you heard me",
            "pathetic god",
            "i speak for",
            "hand me the scroll",
            "need of a healer",
            "leave",
        ],
        undo: &[RITE.1],
        needs: Some(&IN_TEMPLE),
        ..plain("stand through the war chief's rite over the dead mind flayer", "WLD_Main_A", Goal::Talk(CHIEFS.0), RITE_OVER)
    },
    // (The drow's war map, 2 m from where the drow stands: reading it marks a cache buried in the forest on the party's map and
    // brings its mound to light (Act1_GOB_WarMap.txt:9-25), which the treasure hunt then digs. The room is the drow's: read
    // once the drow is down.)
    Objective { optional: true, needs: Some(&Done::Both(&IN_TEMPLE, &DROW_DOWN)), ..plain("read the drow's war map", "WLD_Main_A", Goal::UseOnce(WAR_MAP.0), Done::There(WAR_MAP.1)) },
    // (The Hellion's Heart (GLO_Origin_Karlach_PostEA.txt; bg3.wiki/wiki/Infernal_Iron): of the first act's three pieces of
    // infernal iron this is the one that is nobody's once the war chief is dead. The second is in the Blighted Village smith's
    // cellar, behind a lock; the third in the Zhentarim's vault, theirs. Mended once already, her engine takes this one at Last Light:
    // left lying for the first mending's sake, it would have left the Dark Urge's party without any for the second, 2026-12-23. One who
    // courts her comes back to the temple for it.)
    Objective {
        optional: true,
        needs: Some(&Done::Both(&Done::Dead(CHIEFS.0), &Done::Either(&IN_TEMPLE, &Done::Flag(crate::play::story::walkthrough::urge::COURTING)))),
        ..plain("take the infernal iron out of the war chief's hoard", "WLD_Main_A", Goal::Take(HOARD_IRON), Done::Either(&Done::Held(HOARD_IRON), &Done::Flag(HEART.1)))
    },
];

/// What the grove gives once the goblins' leaders are dead, before Zevlor is thanked: after the goblin camp's stretch in the line.
pub(in crate::play::story::walkthrough) const BACK: &[Objective] = &[
    // The Hellion's Heart: Dammon at the Hollow's forge, (177, 19, 563), with Karlach there (dialog
    // DEN_ForgingOfTheHeart_OM_Karlach_AOM_OOM_COM: the two talk by themselves, and the host has one answer to give,
    // "Absolutely - let's see what he can do.", which hands him the iron; a later talk is "How fares the search?": "I found
    // the infernal iron you mentioned."). His talk is the same once the goblins are beaten (Act1_OriginMoments_Karlach.txt:
    // 529-534), until the tieflings leave: the long rest after their feast, which Zevlor's thanks make ready
    // (Act1_DEN_TieflingRefugees.txt:398-520). Mended here, the engine is mended the second time at Last Light at once.
    Objective {
        optional: true,
        with: &[KARLACH],
        prefer: &["let's see what he can do", "i found the infernal iron", "take a look at karlach's heart"],
        avoid: &["tampering", "keep our eyes open", "is worth", "i'm not sure", "leave"],
        needs: Some(&Done::Flag(HAS_IRON)),
        ..plain("have Dammon mend Karlach's engine in the grove", "WLD_Main_A", Goal::Talk(DAMMON), Done::Either(&HEART_MENDED, &Done::Either(&Done::Dead(DAMMON), &Done::Flag(TIEFLINGS_LEFT))))
    },
    // Halsin, set down at (209.7, 30.8, 471.2), walks to the Sacred Pool, (258.2, 14.5, 522.5), to judge Kagha
    // (Act1_GLO_Halsin.txt:209-277). Dialog DEN_AttackOnDen_HalsinReturns: "As for what you've done for the grove, speak to
    // Rath. He will see to your reward." sets SeekRath (journal DEN_Conflict/HalsinSentToRath). Not needed where Rath
    // promised it himself, and not to be had once Halsin is in the party's camp (never come home, or the tieflings gone).
    Objective {
        optional: true,
        prefer: &["i have a mind flayer parasite", "process was interrupted", "you're welcome. what now", "what happens next"],
        avoid: &["are you mad", "overreacted", "too lenient", "what problem"],
        needs: Some(&HOME),
        ..plain(
            "hear Halsin out in the grove",
            "WLD_Main_A",
            Goal::Talk(HALSIN),
            Done::Either(
                &Done::Either(&Done::Flag(RATH_REWARD[0]), &Done::Flag(RATH_REWARD[1])),
                &Done::Either(&Done::Flag(RATH_REWARD[2]), &Done::Either(&Done::Flag(HALSIN_IN_CAMP), &Done::Flag(TIEFLINGS_LEFT))),
            ),
        )
    },
    // Ormn, by the water under the pool, (265.2, 1.3, 479.1), with the animals' tongue. Dialog DEN_AttackOnDen_ZenBear: his
    // first greeting, "He's back! You brought Halsin back!", gives HIDDEN_WLD_Boosters/DEN_ZenBear_Helped (25 experience at
    // level 4) and ends. The flag it sets is the dialog's own: only the journal tells it, and the word is said once.
    Objective {
        optional: true,
        needs: Some(&HOME),
        ..plain(TELL_ORMN, "WLD_Main_A", Goal::Talk(ORMN), Done::Either(&Done::Step("HIDDEN_WLD_Boosters", "DEN_ZenBear_Helped"), &Done::GivenUp(TELL_ORMN)))
    },
    // Rath, (-460.5, 0.8, -25.9). Dialog DEN_AttackOnDen_DruidOpposed: "You've done it. You brought Halsin back. Thank you.",
    // "I'm just here for the reward." (offered where he promised or Halsin sent the host), "Take this rune - you'll need it.":
    // the Rune of the Wolf, which mends the fourth rune of the library (journal DEN_Conflict/RathRewarded, no experience).
    // The library's runes and the vault under them are left: the bot cannot set the rune in its socket yet (see grove.md).
    Objective {
        optional: true,
        prefer: &["just here for the reward", "think nothing of it"],
        needs: Some(&RATH_OWES),
        ..plain(
            "take the druid Rath's rune",
            "WLD_Main_A",
            Goal::Talk(RATH),
            // (The journal's step, which stays: the event flag alone flipped on and off a dozen times a second, and the line with it, 2026-12-19.)
            Done::Either(&Done::Step("DEN_Conflict", "RathRewarded"), &Done::Either(&Done::Flag(RATH_REWARD[2]), &Done::Flag(RATH_DEAD))),
        )
    },
    // Nettie, in her chamber or her library. Dialog DEN_AttackOnDen_Apprentice: "Blessed day, I was worried I'd never see
    // Master Halsin again.", "Thank you for everything you've done.", "You're very welcome.": her pouch
    // (S_DEN_ApprenticeRewardPouch, Act1_DEN_Apprentice.txt:1271-1293). "Damn right. If not for me, you'd all be dead." gives
    // nothing. Her oath is not asked for.
    Objective {
        optional: true,
        prefer: &["you're very welcome", "a reward is better"],
        avoid: &["damn right"],
        needs: Some(&HOME),
        ..plain("take the healer Nettie's thanks", "WLD_Main_A", Goal::Talk(NETTIE), Done::Either(&Done::Flag(NETTIE_THANKS.0), &Done::Flag(NETTIE_THANKS.1)))
    },
    // The jar on the library's table. The library is Nettie's by its region (Act1_DEN_Misc.txt:29) and its door hers until
    // Halsin is home: then both doors stand open and its things are nobody's (Act1_DEN_DruidLair.txt:393-413). Not before: she
    // sits 1.6 m from it.
    Objective { optional: true, unwatched: true, needs: Some(&HOME), ..plain("take the parasite jar in the druids' library", "WLD_Main_A", Goal::Take(LIBRARY_JAR), Done::Destroyed(LIBRARY_JAR)) },
];
