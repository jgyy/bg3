//! The company's own quests in the third act, each with the one it is about along: what they came with is settled before the end.

use super::act3::ULMA;
use super::allies::hope::MOL;
use super::{plain, Done, Goal, Objective, ASTARION, JAHEIRA, KARLACH, MINSC, RECRUIT};

/// Dammon, the smith from the Grove and the Last Light, at his forge in the Lower City.
pub(super) const DAMMON: &str = "S_DEN_Weaponsmith_e2ad06ec-8034-479a-9f69-b86faea6dc79";
/// Infernal iron in a crate of the Guild's smugglers.
const IRON_CRATE: &str = "S_LOW_InfernalPlate_000_d760af79-fd44-4516-81c3-02e599c9bfe0";
/// Infernal iron in the cellar by the submersible's dock.
const IRON_CELLAR: &str = "S_LOW_InfernalPlate_001_7eb7e570-a5f7-4630-be02-8ae107fc02c5";
/// Karlach's heart was mended once.
pub(super) const HEART_ONE: &str = "GLO_ForgingOfTheHeart_State_KarlachUpgraded_a818e2f5-9e0c-4ab3-8c1e-00765d3b892f";
/// It was mended a second time: she may be touched again.
pub(super) const HEART_TWO: &str = "GLO_ForgingOfTheHeart_State_KarlachSecondUpgrade_f6dc0de4-1089-43c0-b392-306a9a44387c";
/// It was mended once or twice (the second mending takes the first one's mark away).
pub(super) const MENDED: Done = Done::Either(&Done::Flag(HEART_ONE), &Done::Flag(HEART_TWO));
/// The second mending may be asked for (after a night).
pub(super) const HEART_READY: &str = "HAV_ForgingOfTheHeart_State_ReadyForSecondUpgrade_edce0ffd-21d1-7a6c-2b55-a3e749d06fca";
/// The grave of Karlach's father.
const FATHER_GRAVE: &str = "S_LOW_KarlachParents_Father_0b5f891e-88b9-4632-8191-5dbe65e4ca64";
/// She stood at her parents' graves.
const GRAVE_SEEN: &str = "LOW_Karlach_State_VisitedParentsGrave_010b0502-962f-4927-aecb-6b539c528afb";
/// What is said to Dammon.
pub(super) const HEART_YES: &[&str] = &["let's see what his upgrade involves", "let's do it", "good news", "give him the iron", "bad news", "let dammon speak", "karlach"];
/// What is not (the last three give the iron away for wares).
pub(super) const HEART_NO: &[&str] = &["can wait", "fall in line", "think about it first", "tampering", "material you could work with", "i found this metal", "i've got this metal"];

/// Karlach's heart (GLO_Origin_Karlach_PostEA.txt): two pieces of infernal iron, and a night between the smith's two mendings.
pub(super) const HEART: &[Objective] = &[
    Objective { optional: true, unwatched: true, ..plain("take the infernal iron out of the Guild's crate", "CTY_Main_A", Goal::Take(IRON_CRATE), Done::Either(&Done::Held(IRON_CRATE), &MENDED)) },
    Objective { optional: true, unwatched: true, ..plain("take the infernal iron from the dock's cellar", "CTY_Main_A", Goal::Take(IRON_CELLAR), Done::Either(&Done::Held(IRON_CELLAR), &MENDED)) },
    Objective {
        optional: true,
        with: &[KARLACH],
        prefer: HEART_YES,
        avoid: HEART_NO,
        ..plain("have Dammon mend Karlach's heart", "CTY_Main_A", Goal::Talk(DAMMON), Done::Either(&MENDED, &Done::Dead(DAMMON)))
    },
    Objective {
        optional: true,
        with: &[KARLACH],
        prefer: &["glad we came"],
        avoid: &["attack"],
        ..plain("visit the graves of Karlach's parents", "CTY_Main_A", Goal::Use(FATHER_GRAVE), Done::Flag(GRAVE_SEEN))
    },
    Objective {
        optional: true,
        ..plain("sleep until Karlach's heart can be mended further", "CTY_Main_A", Goal::Nights, Done::Either(&Done::Flag(HEART_READY), &Done::Either(&Done::Flag(HEART_TWO), &Done::Unset(HEART_ONE))))
    },
    Objective {
        optional: true,
        with: &[KARLACH],
        prefer: HEART_YES,
        avoid: HEART_NO,
        ..plain("have Dammon finish Karlach's heart", "CTY_Main_A", Goal::Talk(DAMMON), Done::Either(&Done::Flag(HEART_TWO), &Done::Either(&Done::Dead(DAMMON), &Done::Unset(HEART_ONE))))
    },
];

/// The first of the charmed guards atop the Central Watch Tower, who speaks for them.
const TOWER_GUARD: &str = "S_LOW_CazadorsPalace_GuardTower_Guard_001_e0f6ebdc-e19a-4ae4-a487-f192b9edcfac";
/// They let the party by.
const TOWER_PASSED: &str = "LOW_CazadorsPalace_GuardTower_State_GainedAccess_02559dde-4560-4244-8d18-ccde95a19ade";
/// Szarr Palace's door on the ramparts (it opens to Astarion).
const RAMPARTS_DOOR: &str = "S_LOW_CazadorsPalace_BackHallDoor_5021c572-3a48-4fc4-ad7e-40e48fc3f8ed";
/// The party has been in the palace.
const IN_PALACE: &str = "LOW_CazadorsPalace_State_EnteredMansion_97df5c27-5740-4277-96e1-5fdd4c5e6699";
/// Astarion was carried off in the night.
const KIDNAPPED: &str = "LOW_VampireAmbush_State_AstarionKidnapped_b52d681f-4722-4f43-ba95-ac9f49c173d8";
/// The same, as the night's own script has it.
const AMBUSH_LOST: &str = "LOW_VampireAmbush_State_AmbushSucceded_6cf85531-c098-475c-9dba-528c039125ad";
/// Godey, the skeleton who keeps the palace's kennel.
const GODEY: &str = "S_LOW_CazadorsPalace_Kennel_Skeleton_f2a457d8-f2e5-430b-9a53-85746171482f";
/// He was talked round.
const GODEY_CONVINCED: &str = "LOW_CazadorsPalace_Kennel_State_ConvincedSkeleton_3f7c5b5a-1ae3-4cab-811e-9280c0d9bb14";
/// The Szarr family's ring, which he has.
const SZARR_RING: &str = "S_LOW_CazadorsPalace_Kennel_SzarrRing_9fd82243-7e92-4fd1-847c-f4fe215c583f";
/// The Kozakuran dictionary in the cursed guest room.
const DICTIONARY: &str = "S_LOW_CazadorsPalace_Bedrooms_AncientLanguageBook_7d0f3b3d-afcf-49a7-af68-b51fbb83a01f";
/// It was read.
const DICTIONARY_READ: &str = "LOW_CazadorsPalace_State_ReadBook_c5709b91-cd0f-4a8a-9400-777234670180";
/// The ballroom's door.
const SINISTER_DOOR: &str = "S_LOW_CazadorsPalace_Ballroom_MainDoor_0dac6bdf-5f34-4bd9-bcc2-2dbe3e7aac37";
/// It has been opened.
const BALLROOM_OPEN: &str = "LOW_CazadorsPalace_Ballroom_State_DoorOpenedOnce_ce614a26-b07b-4c51-a493-436c65281e8c";
/// The werewolves behind it.
const WEREWOLVES: [&str; 3] = [
    "S_LOW_CazadorsPalace_Ballroom_Werewolf_001_59ee488e-b73a-4501-8a2d-4cb2a079e4d6",
    "S_LOW_CazadorsPalace_Ballroom_Werewolf_002_278ba30a-5902-4802-a569-89da39d3ab3a",
    "S_LOW_CazadorsPalace_Ballroom_Werewolf_003_f21aa31f-4b01-405d-a54e-4fa1ca0b64ab",
];
/// They are dead.
const BALLROOM_CLEAR: Done = Done::Both(&Done::Dead(WEREWOLVES[0]), &Done::Both(&Done::Dead(WEREWOLVES[1]), &Done::Dead(WEREWOLVES[2])));
/// The dais that goes down to Cazador's dungeon.
const LIFT_DOWN: &str = "S_LOW_CazadorsPalace_ElevatorDown_aeaa018b-5f69-450a-a35d-bf725f990eff";
/// The party has been down there.
const IN_DUNGEON: &str = "LOW_CazadorsPalace_EnteredDungeon_740ea5cd-7ada-4610-aadb-f52026782700";
/// The gate to the cells.
const CELLS_GATE: &str = "S_LOW_CazadorsPalace_Cells_EntranceDoor_197240c8-d485-4e84-aede-ba1fed46b2fa";
/// It has opened.
const CELLS_OPEN: &str = "LOW_CazadorsPalace_Dungeon_Event_OpenDoorToCells_86b7569a-04e9-486a-a90d-989d80807731";
/// The door beyond the cells, to the hall of the ritual.
const RITUAL_DOOR: &str = "S_LOW_CazadorsPalace_RitualRoom_EntranceDoor_d449f04d-dadb-42ce-9b3a-10c80187aafd";
/// The prisoners were heard.
const PRISONERS_HEARD: &str = "LOW_CazadorsPalace_Cells_State_OMHappened_58ce1207-c80e-462d-8a6a-48e1cd0b2fd4";
/// They cursed Astarion.
const PRISONERS_HOSTILE: &str = "LOW_CazadorsPalace_Cells_State_HostileToAstarion_29824693-4f15-4d4a-a288-18ee9d42dea5";
/// Cazador Szarr.
const CAZADOR: &str = "S_GLO_Cazador_2f1880e6-1297-4ca3-a79c-9fabc7f179d3";
/// He lies beaten in his coffin.
const IN_COFFIN: &str = "LOW_CazadorsPalace_RitualRoom_State_CazadorInCoffin_15322f0b-da2e-48f8-b7d0-a6418c58893c";
/// Its lid.
const COFFIN_LID: &str = "S_LOW_CazadorsPalace_RitualRoom_CoffinLid_82b2b28f-c1cd-4baa-9341-71b465afd853";
/// He is dead for good.
const CAZADOR_DEAD: &str = "ORI_Astarion_State_CazadorPermaDefeated_5258c8d8-09a3-4343-bb6e-13ff5b8e3438";
/// His seven thousand prisoners were let go.
const RELEASED: &str = "LOW_CazadorsPalace_RitualRoom_State_ReleasedPrisoners_5784cf70-bff9-467c-b150-39d1f5a78240";
/// They were killed.
const PUT_DOWN: &str = "LOW_CazadorsPalace_RitualRoom_State_KilledPrisoners_a138792f-04ae-410b-afce-1bf661e9c868";
/// Cazador's ritual was completed: Astarion was given up to it.
const ASCENDED: &str = "LOW_CazadorsPalace_RitualRoom_State_CazadorAscended_68cf8d54-b6f2-468b-925d-5f4610e93c04";
/// Astarion is dead for good.
const ASTARION_LOST: &str = "ORI_Astarion_State_PermaDefeated_7dbd9bb9-f0fd-c786-9860-256b9938bb31";
/// Astarion ascended himself.
const ASTARION_LORD: &str = "ORI_Astarion_State_BecameVampireLord_c446ce94-efd8-45d5-b407-284177b6b57e";
/// He left, or turned on the party, at the coffin.
const ASTARION_GONE: &str = "LOW_CazadorsPalace_RitualRoom_State_IPRDsBlocked_ae62ff68-2cb2-4756-aaa1-a2d6662f5407";
/// He attacks the party.
const ASTARION_HOSTILE: &str = "LOW_CazadorsPalace_RitualRoom_State_AstarionBecameHostile_2be0fce2-329e-4ee0-bb41-27b970ad35b3";
/// The Gur are at peace with the party, and stand by it at the end.
const GUR_PEACE: &str = "LOW_GurFollowUp_State_PeacefulResolution_260836ee-6f67-4ea4-9e2c-ccae94a75035";
/// Their leader is dead.
const GUR_DEAD: &str = "LOW_GurFollowUp_State_GurPermaDefeated_7e06a146-ffc8-4491-bed2-9de18acf4883";

/// The palace of Cazador, Astarion's master (Act3b_LOW_CazadorsPalace.txt and _RitualRoom.txt): he dies, Astarion stays what he is and with
/// the party, the seven thousand in the cells go free, and the Gur have their answer. Astarion is along from the door to the end.
pub(super) const PALE_ELF: &[Objective] = &[
    Objective {
        optional: true,
        guided: true,
        with: &[ASTARION],
        prefer: &["i'll hurry up", "on your master's orders", "fly out of this tower", "cazador hired me for a job"],
        avoid: &["i'm here to kill cazador", "free of 'the master'", "attack"],
        ..plain("talk past the guards of the Central Watch Tower", "CTY_Main_A", Goal::Talk(TOWER_GUARD), Done::Either(&Done::Flag(TOWER_PASSED), &Done::Flag(IN_PALACE)))
    },
    // (Not rested: a night now could be the ambush's.)
    Objective { optional: true, with: &[ASTARION], undo: &[KIDNAPPED, AMBUSH_LOST], ..plain("enter Szarr Palace by the ramparts", "CTY_Main_A", Goal::Use(RAMPARTS_DOOR), Done::Flag(IN_PALACE)) },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(IN_PALACE)),
        guided: true,
        with: &[ASTARION],
        focus: &[GODEY],
        prefer: &["cazador hired me to capture astarion", "lay a hand on me and lose it", "your master needs astarion", "cazador gave me orders too", "start breaking bones"],
        ..plain("deal with Godey in the palace's kennel", "CTY_Main_A", Goal::Talk(GODEY), Done::Either(&Done::Dead(GODEY), &Done::Either(&Done::Flag(GODEY_CONVINCED), &Done::Flag(BALLROOM_OPEN))))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(IN_PALACE)),
        with: &[ASTARION],
        ..plain("take the Szarr ring", "CTY_Main_A", Goal::Take(SZARR_RING), Done::Either(&Done::Held(SZARR_RING), &Done::Flag(IN_DUNGEON)))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(IN_PALACE)),
        alone: true,
        braves: true,
        with: &[ASTARION],
        ..plain("take the Kozakuran dictionary", "CTY_Main_A", Goal::Take(DICTIONARY), Done::Either(&Done::Held(DICTIONARY), &Done::Flag(DICTIONARY_READ)))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Both(&Done::Flag(IN_PALACE), &Done::Held(DICTIONARY))),
        with: &[ASTARION],
        ..plain("read the Kozakuran dictionary", "CTY_Main_A", Goal::Use(DICTIONARY), Done::Either(&Done::Flag(DICTIONARY_READ), &Done::Flag(BALLROOM_OPEN)))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(IN_PALACE)),
        with: &[ASTARION],
        prefer: &["press the szarr signet ring"],
        avoid: &["leave"],
        ..plain("open the palace's ballroom", "CTY_Main_A", Goal::Use(SINISTER_DOOR), Done::Flag(BALLROOM_OPEN))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(BALLROOM_OPEN)),
        with: &[ASTARION],
        focus: &WEREWOLVES,
        ..plain("clear the palace's ballroom", "CTY_Main_A", Goal::Attack(WEREWOLVES[2]), BALLROOM_CLEAR)
    },
    // (`rested` here, not below: from the dungeon no camp is to be had.)
    Objective {
        optional: true,
        needs: Some(&Done::Flag(BALLROOM_OPEN)),
        rested: true,
        with: &[ASTARION],
        prefer: &["descend into the depths"],
        avoid: &["leave"],
        ..plain("ride the dais down to Cazador's dungeon", "CTY_Main_A", Goal::Use(LIFT_DOWN), Done::Flag(IN_DUNGEON))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(IN_DUNGEON)),
        with: &[ASTARION],
        prefer: &["press the szarr signet ring"],
        avoid: &["leave"],
        ..plain("open the gate to Cazador's cells", "CTY_Main_A", Goal::Use(CELLS_GATE), Done::Flag(CELLS_OPEN))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(IN_DUNGEON)),
        guided: true,
        with: &[ASTARION],
        prefer: &["these poor people", "let astarion answer", "let us help", "we'll set you free", "we'll find a way", "sit tight"],
        avoid: &["ravenous spawn"],
        undo: &[PRISONERS_HOSTILE],
        ..plain("hear Cazador's prisoners", "CTY_Main_A", Goal::Reach(RITUAL_DOOR, 6.0), Done::Flag(PRISONERS_HEARD))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(IN_DUNGEON)),
        stays: true,
        with: &[ASTARION],
        guard: &[ASTARION],
        focus: &[CAZADOR],
        prefer: &["he doesn't owe you", "we're here to stop the ritual", "we're here for justice"],
        avoid: &["bring astarion to you", "discuss handing him over"],
        undo: &[ASCENDED, ASTARION_LOST],
        ..plain("beat Cazador into his coffin", "CTY_Main_A", Goal::Reach(CAZADOR, 8.0), Done::Either(&Done::Flag(IN_COFFIN), &Done::Flag(CAZADOR_DEAD)))
    },
    // (The host opens it, and at once: a long rest makes him whole. One lost Persuasion loses Astarion: taken back.)
    Objective {
        optional: true,
        needs: Some(&Done::Either(&Done::Flag(IN_COFFIN), &Done::Flag(CAZADOR_DEAD))),
        stays: true,
        sleepless: true,
        guided: true,
        with: &[ASTARION],
        prefer: &[
            "this power will trap you",
            "try to see what's driving this",
            "you can't be proud of this",
            "kill all these people",
            "he'll be free",
            "he'll be a hero",
            "just kill him already",
            "it means you're free",
            "what do you want it to mean",
            "let's release them",
        ],
        avoid: &[
            "what do you need",
            "enter astarion's mind",
            "let the ritual continue",
            "stop astarion",
            "i can't. i'm sorry",
            "i'm not doing this",
            "i won't help you",
            "i won't do it",
            "just leave them",
            "they need to die",
            "didn't you hear him",
        ],
        undo: &[ASTARION_GONE, ASTARION_HOSTILE, ASTARION_LORD, ASCENDED, ASTARION_LOST],
        ..plain("talk Astarion out of the ritual", "CTY_Main_A", Goal::Use(COFFIN_LID), Done::Both(&Done::Flag(CAZADOR_DEAD), &Done::Either(&Done::Flag(RELEASED), &Done::Flag(PUT_DOWN))))
    },
    // (He dies in the scene by his coffin, when the fight's fallen are gone through already: his dagger Rhapsody was left on him, 2026-12-31.)
    Objective {
        optional: true,
        needs: Some(&Done::Both(&Done::Flag(CAZADOR_DEAD), &Done::Dead(CAZADOR))),
        ..plain("search Cazador's body", "CTY_Main_A", Goal::Attack(CAZADOR), Done::GivenUp("search Cazador's body"))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(CAZADOR_DEAD)),
        stays: true,
        guided: true,
        with: &[ASTARION],
        prefer: &["say nothing", "they died as vampire spawn", "they likely died as vampire spawn"],
        avoid: &["attack"],
        undo: &[GUR_DEAD, ASTARION_LOST],
        ..plain("tell the Gur that Cazador is dead", "CTY_Main_A", Goal::Talk(ULMA), Done::Flag(GUR_PEACE))
    },
];

/// The bank's robbers got away: the Stone Lord's people are in their hideout.
const ROBBERS_ESCAPED: &str = "LOW_CountingHouse_State_RobbersEscaped_16197488-9cc2-48e2-94ae-36225025d4d8";
/// The valve that lets the water into the sluice gate's pipes.
const WATER_VALVE: &str = "S_LOW_MinscHideout_WaterValve_b7aacda4-3cfe-4cec-8c5b-8d78b3361087";
/// The valve that heats it.
const TEMPERATURE_VALVE: &str = "S_LOW_MinscHideout_TemperatureValve_2491b6ee-1538-44bf-8e1a-9edf131185a8";
/// The gate's own valve, which the strong can force.
const SLUICE_VALVE: &str = "S_LOW_MinscHideout_SluiceValve_Entrance_cffe260f-c4ae-4138-ace0-263c8603dfea";
/// The sluice gate stands open.
const SLUICE_OPEN: &str = "LOW_MinscHideout_State_SluiceValveUnlocked_3501c02d-a13b-632a-0469-3625ac234715";
/// Where the Stone Lord's people meet.
const MEETING: &str = "S_LOW_MinscHideout_MeetingSceneDialogTrigger_8796be50-6ccc-40f9-8c79-03e1467c80bb";
/// Minsc, the Stone Lord, was knocked out.
const STONE_LORD_DOWN: &str = "LOW_MinscHideout_State_StoneLordDisabled_1a138353-72eb-4442-80bf-d99baf3daa5d";
/// The Emperor shields him from the Absolute.
const SAVED: &str = "ORI_Minsc_State_SavedFromAbsolute_62e1d5ec-7c7e-70c2-68de-cadc7c7f5f20";
/// The wall of the cell Boo is kept in.
const BOO_CELL: &str = "S_LOW_MinscHideout_CorrectBooPrisonCell_b4674779-e4ee-4378-94c1-4013dc4e546b";
/// It is down, and Boo is free.
const BOO_SAVED: &str = "ORI_Minsc_State_BooSaved_86765e52-75f0-4b7a-a346-c55265ec4af9";
/// Boo is dead.
const BOO_DEAD: &str = "GLO_Boo_State_Dead_547e9b0b-f638-409a-889a-e4b35374a71b";
/// Minsc is of the company.
pub(super) const MINSC_JOINED: &str = "GLO_Origin_PartOfTheTeam_Minsc_3510cd49-7ff6-475c-829b-d4d68a07b085";
/// The Emperor would not shield him.
const NOT_SAVED: &str = "ORI_Minsc_State_NotSavedFromAbsolute_c8fdabdd-a9fa-4dbb-b693-9c7b12e1f56b";
/// He was turned down.
const NOT_RECRUITED: &str = "ORI_Minsc_State_SavedButNotRecruited_8d437b31-7b27-478a-8c76-4cc095006d3f";
/// He is dead for good.
const MINSC_DEAD: &str = "ORI_Minsc_State_PermaDefeated_e61d7a9c-5c7c-4149-809d-49ca73ebf5ef";
/// He left for good.
const MINSC_LEFT: &str = "ORI_Minsc_State_LeftPermanently_e2deaab0-bcd6-4dfa-9e53-26e3b764035b";
/// Jaheira left for good.
const JAHEIRA_LEFT: &str = "ORI_Jaheira_State_LeftPermanently_f463d0a1-87d7-4cff-978f-a1834bfd551c";
/// Nine-Fingers Keene, who leads the Guild.
const NINE_FINGERS: &str = "S_LOW_Guildhall_NineFingers_ef1b7a12-6439-470a-885c-fa47851728cd";
/// The Zhentarim's coup against her was beaten.
const COUP_WON: &str = "LOW_Guildhall_State_CoupZhentDefeated_e02bbc9a-fcdb-4003-a601-1550c65fb03a";
/// The Guildhall is hers still.
const GUILD_STANDS: &str = "LOW_Guildhall_State_PostCoup_GuildControlled_596f7f8b-2de2-4550-87fd-9535c2a07635";
/// She stands by the party at the end.
const GUILD_ALLY: &str = "LOW_Guildhall_State_NinefingersWillHelpEND_bdab2f3d-d878-4367-9519-c52117dcf915";
/// The party turned on her.
const BETRAYED_HER: &str = "LOW_Guildhall_State_BetrayedNineFingers_2467deb6-1692-46b0-291f-fb52416b8366";
/// The party sided with the Zhentarim.
const SIDED_WITH_ZHENT: &str = "LOW_Guildhall_Event_PickSideZhent_d2db099b-9bf8-4f51-bac4-cb3c1732884e";
/// The Guildhall is theirs.
const ZHENT_HALL: &str = "LOW_Guildhall_State_PostCoup_ZhentControlled_bd914804-54c7-4de2-b51e-988919c2e644";
/// It is the party's own, her being dead.
const OWN_HALL: &str = "LOW_Guildhall_State_PostCoup_PlayerControlled_fd323316-a97e-4b00-8570-50552715b43b";
/// Rion, the eldest of Jaheira's children.
const RION: &str = "S_LOW_JaheirasHouse_JaheirasEldestDaughter_8f5ab254-2d62-4115-a4d4-3b84e6d1896c";
/// Jaheira met them.
const MET_FAMILY: &str = "LOW_JaheirasHouse_State_JaheiraMetFamily_9486cabf-8113-47f8-a03f-4a9aba46d140";
/// The party struck one of them.
const FAMILY_STRUCK: &str = "LOW_JaheirasHouse_State_PlayerAttackedFamily_f505ff06-486a-4d8d-9986-95f4f91f9094";
/// What takes the party back while Minsc is being won.
const LOSES_MINSC: &[&str] = &[MINSC_DEAD, NOT_SAVED, NOT_RECRUITED, MINSC_LEFT, JAHEIRA_LEFT, BOO_DEAD];
/// What takes the party back while the Guild is being stood by.
const LOSES_GUILD: &[&str] = &[BETRAYED_HER, SIDED_WITH_ZHENT, ZHENT_HALL, OWN_HALL, MINSC_LEFT, JAHEIRA_LEFT];
/// What is said for Minsc to the Emperor, who would rather let him die.
/// (None of the first two was on offer when Karlach was asked, and "He's too far gone. Better to end it" was said for want of a word to go by, 2026-12-25.)
const FOR_MINSC: &[&str] = &["his chaos saved the city before", "you will do as i command", "extend your protection to him", "it doesn't matter - help him"];
/// What is not.
const AGAINST_MINSC: &[&str] =
    &["too dangerous", "too far gone", "better to end it", "doom us all", "his chaos will upset our plans", "you're right", "kill him", "let him die", "leave him", "attack"];

/// Jaheira's search for the Stone Lord (Act3b_LOW_MinscHideout.txt, Act3b_OriginMoments_Minsc.txt, Act3b_LOW_Guildhall.txt): the sluice gate,
/// Minsc knocked out with her by and shielded by the Emperor, Boo set free, the Guild stood by in the Zhentarim's coup, and her children seen.
pub(super) const HIGH_HARPER: &[Objective] = &[
    Objective {
        optional: true,
        with: &[JAHEIRA],
        needs: Some(&Done::Flag(ROBBERS_ESCAPED)),
        ..plain("open the Stone Lord's sluice gate by its valves", "CTY_Main_A", Goal::UseEach(&[WATER_VALVE, TEMPERATURE_VALVE]), Done::Flag(SLUICE_OPEN))
    },
    Objective {
        optional: true,
        guided: true,
        with: &[JAHEIRA],
        needs: Some(&Done::Flag(ROBBERS_ESCAPED)),
        ..plain("force the Stone Lord's sluice gate", "CTY_Main_A", Goal::TryEach(SLUICE_VALVE), Done::Flag(SLUICE_OPEN))
    },
    Objective {
        optional: true,
        rested: true,
        stays: true,
        with: &[JAHEIRA],
        needs: Some(&Done::Flag(SLUICE_OPEN)),
        focus: &["S_LOW_CountingHouse_JaheiraClone", "S_LOW_MinscHideout_Cultist"],
        knock_out: &[MINSC],
        undo: LOSES_MINSC,
        prefer: FOR_MINSC,
        avoid: AGAINST_MINSC,
        ..plain("knock out the Stone Lord", "CTY_Main_A", Goal::Reach(MEETING, 2.0), Done::Either(&Done::Flag(STONE_LORD_DOWN), &Done::Flag(SAVED)))
    },
    // (He may lie there while others still fight: the blows stay harmless to him.)
    Objective {
        optional: true,
        guided: true,
        stays: true,
        with: &[JAHEIRA],
        needs: Some(&Done::Flag(STONE_LORD_DOWN)),
        knock_out: &[MINSC],
        undo: LOSES_MINSC,
        prefer: FOR_MINSC,
        avoid: AGAINST_MINSC,
        ..plain("speak for Minsc to the Emperor", "CTY_Main_A", Goal::Talk(MINSC), Done::Flag(SAVED))
    },
    Objective {
        optional: true,
        stays: true,
        with: &[JAHEIRA],
        needs: Some(&Done::Flag(SAVED)),
        undo: LOSES_MINSC,
        prefer: RECRUIT,
        ..plain("break the wall of Boo's cell", "CTY_Main_A", Goal::Attack(BOO_CELL), Done::Either(&Done::Flag(BOO_SAVED), &Done::Flag(MINSC_JOINED)))
    },
    Objective {
        optional: true,
        stays: true,
        with: &[JAHEIRA],
        needs: Some(&Done::Flag(BOO_SAVED)),
        undo: LOSES_MINSC,
        prefer: RECRUIT,
        ..plain("ask Minsc along", "CTY_Main_A", Goal::Talk(MINSC), Done::Flag(MINSC_JOINED))
    },
    Objective {
        optional: true,
        rested: true,
        with: &[MINSC, JAHEIRA],
        needs: Some(&Done::Flag(MINSC_JOINED)),
        guard: &[NINE_FINGERS],
        undo: LOSES_GUILD,
        prefer: &["always knows the right thing", "high harper jaheira", "side with the guild"],
        avoid: &["for myself", "take over"],
        ..plain("stand by the Guild against the Zhentarim", "CTY_Main_A", Goal::Reach(NINE_FINGERS, 6.0), Done::Either(&Done::Flag(COUP_WON), &Done::Flag(GUILD_STANDS)))
    },
    Objective {
        optional: true,
        guided: true,
        with: &[MINSC, JAHEIRA],
        needs: Some(&Done::Flag(GUILD_STANDS)),
        undo: LOSES_GUILD,
        prefer: &["potential for good", "trying not to die", "help", "ally"],
        avoid: &["do it", "kill her", "attack", "she deserves"],
        ..plain("hear Nine-Fingers' thanks", "CTY_Main_A", Goal::Talk(NINE_FINGERS), Done::Flag(GUILD_ALLY))
    },
    // (Mol, gone from Last Light by a contract with Raphael, has made her way up in the Guildhall: found there, the search for her is over but for the contract itself, which lies in the House
    // of Hope. Only with the party in the Guildhall for its mistress anyhow: from Szarr Palace it set out for her over 800 m, 2026-12-28. No run had spoken with her, the audit of 2026-12-28.)
    Objective {
        optional: true,
        needs: Some(&Done::Both(&Done::Step("LOW_FindMol", "LearnedMolDisappeared"), &Done::Near(NINE_FINGERS, 80.0))),
        prefer: &["good to see you again", "i found your eye patch", "how did you escape"],
        avoid: &["raphael's dead", "i killed raphael", "attack", "leave"],
        ..plain("meet Mol in the Guildhall", "CTY_Main_A", Goal::Talk(MOL), Done::Either(&Done::Step("LOW_FindMol", "MolInGuildhall"), &Done::Dead(MOL)))
    },
    Objective {
        optional: true,
        with: &[JAHEIRA],
        undo: &[FAMILY_STRUCK, JAHEIRA_LEFT],
        prefer: &["listen to", "refugees behind the wall"],
        avoid: &["attack"],
        ..plain("bring Jaheira home to her children", "CTY_Main_A", Goal::Talk(RION), Done::Flag(MET_FAMILY))
    },
];

/// The street music, for the achievement "Busker". (Of its own, once Minsc is had: tied to the city's exploring before, it would have gone with that at the
/// twelfth level, and hired by the way the bard took the place Jaheira was needed in, 2026-12-22.)
pub(super) const BUSKING: &[Objective] =
    &[Objective { optional: true, needs: Some(&Done::Level(12)), ..plain("play in the streets for a hundred coins", "CTY_Main_A", Goal::Busk, Done::Had(crate::play::story::upkeep::busk::BUSKER)) }];
