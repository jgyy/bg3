//! The first act's stretch of the main line: the Nautiloid, the wilderness and its goblin camp, and the Mountain
//! Pass (the game's Act 1 and Act 1b).

use super::*;

/// Answers that pull Gale out of the portal and bring him along.
const GALE_ANSWERS: &[&str] = &["touch the sigil", "pull", "grab", "help", "join", "come with", "travel with", "together", "with me", "stay with me", "rejoin"];
/// The flags set once each of them is of the party's company (in the party, or waiting in its camp).
const ON_THE_TEAM: [&str; 3] = [
    "GLO_Origin_PartOfTheTeam_Astarion_24ae9cee-0516-47c6-8291-cb143256264d",
    "GLO_Origin_PartOfTheTeam_Wyll_24e24ca7-3446-440b-b645-19404845e108",
    "GLO_Origin_PartOfTheTeam_Karlach_b1e6f12a-600a-4e2e-9871-b08a9fe3a617",
];
/// Whether Shadowheart, Lae'zel and Gale are of the team (kept true while a scene takes one of them off a while).
const SHADOWHEART_JOINED: Done = Done::Either(&Done::InParty(SHADOWHEART), &Done::Flag("GLO_Origin_PartOfTheTeam_Shadowheart_7f9ac9e8-1e8d-4bf8-8716-68215f0f066e"));
/// Whether Lae'zel is of the team.
const LAEZEL_JOINED: Done = Done::Either(&Done::InParty(LAEZEL), &Done::Flag("GLO_Origin_PartOfTheTeam_Laezel_57d93a1d-4400-4307-845f-25d9a250d332"));
/// Whether Gale is of the team.
const GALE_JOINED: Done = Done::Either(&Done::InParty(GALE), &Done::Flag("GLO_Origin_PartOfTheTeam_Gale_4f1acb3b-17e8-4036-a43c-fc6ee2828061"));
/// Answers that bring one of them along, or send them to the party's camp when the party is full (the lines of
/// Astarion_Recruitment, Wyll_Recruitment_PostEA and PLA_KarlachRecruitment_Karlach_PostEA), most wished first.
const COMPANY: &[&str] = &[
    "welcome to the team",
    "join my team",
    "let's join forces",
    "help you hunt that devil",
    "devil hunt",
    "travel with me",
    "travel together",
    "meet me at camp",
    "welcome at my camp",
    "head to my camp",
    "go to my camp",
    "killed them",
    "took care of them",
    "let's go after",
    "let's do it",
    "send them back",
    "sounds like a great plan",
    "we don't need to fight",
    "apology accepted",
    "connected us",
    "connects us",
    "are you all right",
];
/// Answers that lose one of them (a blow, a threat, a refusal), or that leave before they are asked along.
const COMPANY_AVOID: &[&str] = &[
    "headbutt",
    "knife-arm",
    "eat that knife",
    "burn him",
    "your head",
    "kill you",
    "kill it",
    "face me",
    "prepare to fight",
    "stand down",
    "go it alone",
    "my own problems",
    "not interested in making friends",
    "not team up",
    "i'll be back",
    "watch her carefully",
];
/// The goblin camp's leaders: the priestess Gut, the war chief Dror Ragzlin, the drow Minthara.
const GOBLIN_LEADERS: [&str; 3] =
    ["S_GOB_GoblinPriest_b983c336-9a14-4e9b-adb9-4689e7e0afa9", "S_GOB_GoblinKing_11337af0-6a57-426b-a820-c4b00923dd54", "S_GOB_DrowCommander_25721313-0c15-4935-8176-9f134385451b"];
/// The door of the goblins' temple in their camp's yard, and the door inside that leads back out.
const TEMPLE_DOORS: (&str, &str) = ("S_GOB_ThroneRoom_Door_Entrance_bf8a7b29-383d-4344-bbe6-b72f10c1ba50", "S_GOB_ThroneRoom_Door_Exit_7cfeb44e-e17e-44ea-b42e-b2a4a4fca58c");
/// How far from its inner door the temple reaches (its halls lie a land away from the camp on the level's map).
const TEMPLE_WIDE: f64 = 250.0;
/// The flag set once all three are dead.
const LEADERS_DEAD: &str = "GOB_State_LeadersAreDead_a1c5b01f-4b7f-47ab-82b0-d24d9c6d8bc6";
/// The three who hunt Karlach from the tollhouse, calling themselves paladins of Tyr (Act1_PLA_KarlachRecruitment.txt).
const FALSE_PALADINS: [&str; 3] =
    ["S_PLA_Refugee_001_a43d1d6c-d397-4d2d-adb4-ead3b10cb189", "S_PLA_Refugee_002_97ae38c5-550d-4585-9f9e-a0494ecb863a", "S_PLA_Refugee_003_bf6a657e-091c-43e5-b18a-a2ca7ca7e511"];
/// The flag set once all three have fallen.
const PALADINS_DEFEATED: &str = "PLA_KarlachRecruitmentTollhouse_State_PaladinsPermaDefeated_d78dbc95-8d8e-4b3a-b618-ccfb48c31375";
/// The lever at the upper station of the Mountain Pass's cable car (Act1b_CRE_Exterior.txt): it calls the car up, once
/// someone has pulled it free (a roll of strength against 15, one try each).
const CAR_UP_LEVER: &str = "S_CRE_ElevatorUpLever_000_c4d746c1-22e4-4dfd-9be9-33e40428850a";
/// The lever at the car's lower station, by the monastery: it calls the car down.
const CAR_DOWN_LEVER: &str = "S_CRE_ElevatorDownLever_000_6a5065f7-72d0-48a3-9871-4659d7243cf9";
/// The lever on the car itself: it sends the car to its other station.
const CAR_LEVER: &str = "S_CRE_ElevatorLever_000_893fcb67-a68d-4471-8dd5-28e66f907ae3";
/// The flag set once the car's lever is pulled free.
const CAR_FREE: &str = "CRE_Exterior_State_FerryActive_6d076322-51c2-461f-bf29-8b44e4dca804";
/// The height between the pass's trail (the car's upper station is at 49 m) and the monastery's grounds (its lower
/// station at 24 m).
const CAR_MIDWAY: f64 = 40.0;
/// The lever by the gate of the githyanki crèche under the monastery (Act1b_CRE_Monastery_Misc.txt: it opens the
/// gate, which the crèche's guards lock behind them).
const CRECHE_GATE_LEVER: &str = "S_CRE_GateLever_70baea23-075a-49cf-8cba-37860ed6d3c5";
/// The crèche's gate.
const CRECHE_GATE: &str = "S_CRE_MonasteryMainDoor_b50ee98d-848b-45f6-a4cb-335d28092aa7";
/// The door behind the gate that leads into the crèche (its halls lie a long way off on the level's map).
const CRECHE_WAY_IN: &str = "S_TELEPORT_CrecheDungonEntrance_f1e59d69-7dfd-42aa-b0eb-45e2db3129bc";
/// The door inside the crèche that leads back out to the monastery.
const CRECHE_WAY_OUT: &str = "S_TELEPORT_GithCrecheDungeon_453fce48-cd37-45c9-b51c-cc2f56e691e5";
/// The waypoint inside the crèche, by its entrance (what tells that the party is in the crèche).
const CRECHE_WAYPOINT: &str = "S_CRE_Creche_Waypoint_b1af9325-0132-412e-b30a-c1a23d815ead";
/// How far from its waypoint the crèche's halls reach at most (the monastery is some 1,500 m off).
const CRECHE_WIDE: f64 = 400.0;
/// Whether the party is inside the crèche.
const IN_CRECHE: Done = Done::Near(CRECHE_WAYPOINT, CRECHE_WIDE);
/// When the party has no business at the monastery and in the crèche (any more): its hunt of the crèche is done with
/// (every fight the party can win is fought, for all the experience there is).
const MONASTERY_DONE: Done = Done::GivenUp("gain experience in the githyanki crèche");

/// The crèche's last egg (Act1b_CRE_Hatchery.txt): picking it up opens a talk of its own.
const GITH_EGG: &str = "S_CRE_GithyankiEgg_999b6dd7-2901-4604-8280-1931a5217a94";
/// The hatchery's keeper, Varsh Ko'kuu, who watches the egg: taken unasked it is theft, and the hatchery fights for it.
const EGG_KEEPER: &str = "S_CRE_Caretaker_c61ac08e-addf-4f0e-8a0a-2fc026ec0224";
/// The keeper let the party have the egg.
const EGG_GRANTED: &str = "CRE_Hatchery_State_HatcheryFriendly_38d0ed5f-0b92-4a44-8332-ae5736dab58c";
/// The hatchery turned on the party (a threat that failed, a jest about an omelette).
const HATCHERY_HOSTILE: &str = "CRE_Hatchery_State_HatcheryHostile_aa0390d1-0b30-400e-936d-7b5bc21ee03c";
/// Lady Esther of the Society of Brilliance, at the top of the Mountain Pass, who wants a githyanki egg.
const ESTHER: &str = "S_GLO_Expeditioner_5f4048ba-72ef-43c2-9528-1c9a12f3f82f";
/// She has the egg: the Society raises what hatches, and the Lodge's docks of the third act are met with it only then
/// (Act3b_LOW_TheLodge.txt).
const EGG_DELIVERED: Done = Done::Flag("CRE_Expeditioner_State_GithyankiEggDelivered_10fc6465-656e-4f7a-a769-19bada4280d6");
/// What takes the egg out of the hatchery.
const TAKE_EGG: &str = "take the crèche's last egg";
/// The egg was stowed away in its own talk. (Reached for, it is in the host's pack for a moment and then back where it lay, its talk
/// beginning: counted as taken by that moment, it was talked over with Lady Esther's answers and crushed underfoot, 2026-12-15.)
const EGG_TAKEN: Done = Done::Flag("CRE_Hatchery_State_EggTaken_4c9e4678-7e7f-4677-b7ff-164e00b16a1a");
/// The egg is broken.
const EGG_DESTROYED: &str = "CRE_Hatchery_State_EggDestroyed_b4b6244e-2c61-479b-95ef-8238dfee3e22";
/// The egg is with the party or with Lady Esther, or was given up.
const EGG_SETTLED: Done = Done::Either(&EGG_TAKEN, &Done::Either(&EGG_DELIVERED, &Done::GivenUp(TAKE_EGG)));
/// The ladder out of the Risen Road toll house's cellar.
const TOLLHOUSE_LADDER: &str = "S_PLA_ToTollhouseLadder_085cd6f4-5b6c-448d-9f5a-3e43a8d7ba1d";
/// The Whispering Depths' waypoint.
const DEPTHS_WAYPOINT: &str = "S_FOR_Bottomless_WaypointShrine_0ceff944-8055-4ed0-aff6-5b30571e92e7";

/// The two death shepherds among the undead on the Mountain Pass's trail down to Act 2.
const DEATH_SHEPHERDS: [&str; 2] = ["S_CRE_CultistsUndead_GiantSkeleton_000_09f52656-f262-48a2-bdbb-949264077dc4", "S_CRE_CultistsUndead_GiantSkeleton_001_d5aec90b-aa86-4c8a-b27d-53002d0f659e"];

/// The corpse in the Nautiloid's laboratory whose brain asks to be let out (TUT_Laboratory.txt).
const DEVOURER_VICTIM: &str = "S_TUT_Lab_DevourerVictim_37f50067-bc94-4b77-9e3c-95d73222b575";
/// Whether the brain let out of it follows the party.
const US_FOLLOWS: &str = "TUT_Lab_DevourerIsFollower_fdac4665-45bf-40ec-9f87-12674cbad1d6";
/// The rune that opens Shadowheart's pod on the Nautiloid, and the console it is set into (TUT_TransformChamber.txt).
const POD_RUNE: &str = "S_TUT_TransformChamber_PodKey_19df3203-a4fb-4513-be14-fe036acffc0e";
/// The mind-drain machine's lever that frees its captives.
const DRAIN_FREE_LEVER: &str = "S_TUT_TransformChamber_Lever_003_72b5d40e-6c60-48fe-99ad-5170d0f19fdd";
/// Set once the mind-drain machine is destroyed (any of its three levers does it).
const DRAIN_MACHINE_GONE: &str = "TUT_TransformChamber_State_MindDrainingMachineDestroyed_d6df60d9-46ef-4925-a06b-a6f71840a988";
/// Set once Shadowheart's pod has opened (she then waits to be spoken to).
const SHADOWHEART_OUT: &str = "TUT_TransformChamber_State_ShadowheartFreed_c5b714f1-b88c-4268-9736-47bcdc538b4f";
/// The console beside Shadowheart's pod.
const POD_CONSOLE: &str = "S_TUT_TransformChamber_PodLock_adf5f444-02e5-4502-b0f0-2d02c614b33f";

/// Counsellor Florrick.
const FLORRICK: &str = "S_GLO_Desire_8b9fa503-7205-4ddd-bdfa-bfaa781d9ea9";
/// The rubble in the entrance of the burning inn.
const INN_RUBBLE: &str = "S_PLA_TavernInvestigation_Obstruction_649559a6-2430-412f-983b-7a136f7be9c9";
/// Whether the rubble in the entrance of the burning inn is gone.
const INN_RUBBLE_GONE: &str = "PLA_TavernInvestigation_Quest_WallCollapsed_391d017d-cbfb-768a-086d-ea404313eab4";
/// The locked door of the room upstairs in the burning inn where Counsellor Florrick is shut in.
const FLORRICK_DOOR: &str = "S_PLA_TavernInvestigation_DesireDoor_4f19d4a7-b9b0-4a6f-a9ce-b2442ad8a307";
/// The great barrel that stands where the counsellor jumps down to.
const INN_BARREL: &str = "S_PLA_ObstructionBoulder_37482bca-5618-4877-a70f-82f0cdb6ceb3";
/// The jammed door between the halves of the burning inn's upper floor.
const DESIRE_DOOR2: &str = "S_PLA_TavernInvestigation_DesireDoor2_e6b2f9ca-a59b-4842-8c1b-1b6499b884f7";
/// The jammed door on the way upstairs in the burning inn.
const INN_DOOR: &str = "S_PLA_TavernInvestigation_RoomDoor3_9fff6aeb-8bd1-43bd-b215-ef218729e0b1";
/// Whether the counsellor was got out, or the inn burnt down. (Not the flag of their being out, which goes on and
/// off as they walk about.)
const INN_OVER: Done =
    Done::Either(&Done::Flag("GLO_Desire_State_FreedInAct1_1c35d0f4-4a04-4153-9310-19b5e87f3c92"), &Done::Flag("PLA_TavernInvestigation_State_BurntDown_ad34c392-4499-402c-ae51-8c3d40985f8b"));
/// The gnome of the windmill, Barcus Wroot.
const BARCUS: &str = "S_FOR_UnfortunateGnome_6e45a00b-bad2-40bb-9403-147b9e92d976";
/// The moonstone over the gate of the Selûnite outpost in the Underdark, whose light the outpost's statues shoot.
const MOONSTONE: &str = "S_UND_Gem_42fed6e4-c2b9-415f-be94-0e4a0d873c7f";
/// The raft on the Underdark's dark lake, where it lies at the cave's shore (Act1_UND_EbonLake.txt): boarded, it is sailed
/// out ("Sail into the darkness."), met on the water by the duergar's patrol, and sailed on to their camp at Grymforge.
/// (The raft itself: boarding it is what the story hears, and its talk carries everybody of the boarder's group. The
/// unseen helper that stands by it sets whoever uses it down on the far shore, alone and with no word of the story: the
/// host crossed so, the others were led after it one by one, and the party went to and fro over the lake in halves.)
const RAFT_AT_CAVE: &str = "S_UND_EbonLake_RaftAtCave_FullRaft_a24aa852-9f72-48bc-8d94-7a92da7ca4c1";
/// The same raft out on the lake: its rudder, which the story lights up once the patrol is dealt with, and whose talk
/// sails it on ("Continue your journey across the lake."). (The raft's unseen helper there is nothing to walk to or to
/// use: the bot gave the sailing up at once, and stood on the raft in the middle of the lake with nowhere to go.)
const RAFT_ON_LAKE: &str = "S_UND_EbonLake_Rudder_21e36312-bb41-4187-ad50-50979e5e43a2";
/// The same raft at the duergar's camp.
const RAFT_AT_CAMP: &str = "S_UND_EbonLake_RaftInvisibleHelperAtCamp_98ee3fd4-031b-4d3a-b305-34b4889c2040";
/// The raft is out on the lake.
const RAFT_SAILED: &str = "UND_EbonLake_State_RaftAtLake_8ff8fe26-4546-40e0-94a5-03dba9001650";
/// The raft lies at the duergar's camp: the party has crossed (or stands by where it lands).
const CROSSED_THE_LAKE: Done = Done::Either(&Done::Flag("UND_EbonLake_State_RaftAtCamp_526b966d-e826-4290-8331-e4747c1df3a5"), &Done::Near(RAFT_AT_CAMP, 40.0));
/// The raft's answers that sail it on towards the duergar's camp, and those that do not. (The patrol met on the water is
/// got past by the tadpole's word, else in the Absolute's name, else by force: its first answer, Gekh's errand, is no
/// pass with Gekh dead, and "Boat back to the grotto shore", the first of what is left then, took the party back.)
const SAIL_ON: (&[&str], &[&str]) = (
    &["sail into the darkness", "set out for the duergar camp", "continue your journey", "reach out to the duergar", "in the name of the absolute", "i mean to pass", "push the duergar"],
    &["leave", "cave shore", "grotto shore", "boat back", "gekh's behalf"],
);
/// The cave-in Nere is trapped behind at Grymforge: struck down, never used.
const CAVE_IN: &str = "S_UND_DuergarCamp_CaveIn_0c5b70d8-112a-4380-99c6-68e299d720b0";
/// Set once the cave-in is gone.
const CAVE_IN_CLEARED: &str = "UND_DuergarCamp_State_CaveInCleared_e0d8a48b-e0cf-4cc8-96bc-b637b79ce9bd";
/// Nere, the true soul behind it.
const NERE: &str = "S_UND_TheDrowNere_06bf05c5-216b-4eaf-91f5-8f1dd3d57f30";
/// Elder Brithvar, who leads the duergar that would be rid of Nere.
const BRITHVAR: &str = "S_UND_DuergarRebelGreedy_379fd131-79ab-4588-a8f0-28cdb51546e3";
/// Set once the party has taken up Brithvar's offer.
const MUTINY_AGREED: &str = "UND_Mutineers_Quest_Accepted_d37a860e-a0ea-9d9a-7dc0-d73a66f8663e";
/// Set once the fight at the cave-in is over.
const NERE_FIGHT_OVER: &str = "UND_DuergarCamp_State_BattleEnded_beb0173e-61e5-4a4e-a13f-6a5bf74f1582";
/// Set once the gnomes are free (their masters dead, or talked into it).
const GNOMES_FREED: &str = "UND_State_LeaderFreedGnomes_49acb531-d0c4-d3d1-6af4-c79e246e4327";
/// Set once Nere had the gnomes killed (the save before is loaded).
const GNOMES_EXECUTED: &str = "UND_TheDrowNere_State_GnomesExecuted_7f3f882c-40fb-430e-8df6-c1d6e450aebd";
/// Set once Nere's mind was met at the rubble: his poison's clock runs (the save before is loaded).
const NERE_CLOCK: &str = "UND_TheDrowNere_Event_HadMindMeld_698b418b-a9be-b13a-6af7-a1628fedf1a3";
/// Nothing more to do for the gnomes: freed, or Barcus gone to the camp, or never among them.
const GNOMES_SETTLED: Done = Done::Either(&Done::Flag(GNOMES_FREED), &Done::Either(&Done::Flag(BARCUS_TO_CAMP), &Done::Unset(BARCUS_AMONG_DUERGAR)));
/// What takes the gnomes' side before Nere, and what has them killed or sides with him.
const NERE_ANSWERS: (&[&str], &[&str]) =
    (&["no more killing", "innocent", "spare", "brithvar", "and the slaves", "set them free", "let them go"], &["finish the slaves", "for the absolute", "kill the gnomes", "with you, true soul"]);
/// Set while he works among the duergar of the Underdark.
const BARCUS_AMONG_DUERGAR: &str = "UND_UnfortunateGnome_State_Present_3bfdff8e-c1fc-4031-9910-c9cfca2135ef";
/// Set once he is told to go to the party's camp.
const BARCUS_TO_CAMP: &str = "UND_UnfortunateGnome_Event_GoCamp_ce63b2ca-4692-551f-db78-0bff8dd0da6d";
/// The windmill's brake lever, its chains holding the gnome, and whether it stands still.
const WINDMILL_BRAKE: &str = "S_FOR_UnfortunateGnome_Lever2_3c4f6a14-7b10-48ec-ace1-6324142cb994";
/// The chains holding the gnome to the windmill.
const GNOME_CHAINS: &str = "S_FOR_UnfortunateGnomeChains_Free_6c85929a-dfa7-4a2e-8cf3-60a31493e5fa";
/// Whether the windmill stands still.
const WINDMILL_STILL: &str = "GLO_UnfortunateGnome_State_Still_d58850bc-2eac-8105-99b1-fec5d247b746";
/// The gnome is freed, or found dead.
const GNOME_SEEN_TO: Done =
    Done::Either(&Done::Flag("FOR_UnfortunateGnome_State_Freed_c829895d-aba7-46e5-bc10-eb2516c8ddd6"), &Done::Flag("FOR_UnfortunateGnome_State_FoundDead_52305f06-b315-4eaa-b39b-4f3c4afd98bd"));
/// Whether he has left the goblin camp, and whether he is back at the grove.
const HALSIN_LEAVES: &str = "GOB_WolfPens_Event_HalsinLeavesGoblinCamp_a247e755-d8a0-4938-d122-d8ad9f48a674";
/// Whether he is back at the grove.
const HALSIN_BACK: &str = "GLO_Halsin_State_Returned_5af86099-47f9-ba69-199a-fe91292a41bd";
/// The owlbear in its cave (its cub is never struck).
const OWLBEAR: &str = "S_FOR_OwlBear_e903a41f-8ef7-46dc-a847-7d0ec2804d08";
/// The mouth of the owlbear's cave in the forest, used like a door (Act1_FOR_DeathOfATrueSoul.txt), and the way out inside.
const OWLBEAR_CAVE: (&str, &str) = ("S_FOR_Owlbear_CaveEntrance_70429e74-b08b-4190-9104-c7cd4053aedb", "S_FOR_Owlbear_CaveExit_a68560bd-ab8e-4b32-88c7-344656e65ac4");
/// How near its way out the party is in the cave (the cave lies a long way off on the level's map).
const CAVE_WIDE: f64 = 120.0;
/// The objective of the fight in the cave: given up, the cave is not gone into for it.
const SLAY_OWLBEAR: &str = "slay the owlbear in its cave";
/// Set on the cub once the story has sent it out of its cave (a night's rest after the party saw its mother and left).
const CUB_SENT: Done = Done::On("FOR_OwlBear_LastCubResolution_ToGoblinCamp_f804d502-80bb-ce09-3e34-735573a5ffa1", OWLBEAR_CUB);
/// Set once the cub may come to the party's camp at night (at once where the goblins who would claim it are dead).
const CUB_ACQUIRED: &str = "GOB_ChickenChase_State_OwlbearAcquired_da704027-02ea-717c-4390-f538e5e5cd7a";
/// Set once the cub is a follower of the camp.
const CUB_FOLLOWER: &str = "CAMP_OwlbearCub_State_BecameCampFollower_a9742288-21b5-428a-9efa-a2e73981c02f";
/// The cub lost for good: fought in camp, or downed anywhere (the save before is loaded).
const CUB_LOST: [&str; 2] = ["CAMP_OwlbearCub_Event_Fight_036f6f5f-b2a2-52b1-8229-e5ce6da0c676", "GLO_OwlbearCub_State_PermaDefeated_e407829a-d8ff-4759-9dbc-89f2b2f33151"];
/// What keeps the cub at its mother's body and in its two nights at the camp, and what drives it off (bg3.wiki's lines).
const CUB_KEPT: (&[&str], &[&str]) = (
    &[
        "let the creature live",
        "keep your distance",
        "toss the food",
        "fetch a piece of food",
        "wait for him to approach",
        "hoot softly",
        "inspect his wound",
        "attempt to heal",
        "try cleaning the wound",
        "whisper to calm",
    ],
    &["attack", "move closer", "eat the food", "brace yourself", "wave your arms", "scare"],
);
/// The courier's dog has gone to the camp. (Calmed or at play it is not yet a follower: the invitation comes after.)
const DOG_BEFRIENDED: Done = Done::Flag("CAMP_Courier_Dog_Moved2Camp_7dcb7732-1c76-463a-bec9-251f30860e6c");
/// Asked to the camp (on the one who asked: the speaker's own knowledge): it comes at the next long rest. (Waited for at its side to be
/// in camp, the talk was given up as come to nothing after the right answer, 2026-12-17.)
const DOG_INVITED: Done = Done::Flag("FOR_Courier_Dog_Knows_InvitedToCamp_7acc0e57-1f48-2af8-fd12-3fefd3260079");
/// The grove's inner court where the druid Kagha holds a tiefling child (walking in starts the talk), the child
/// (Arabella), and the story flags of the child's fate (Act1_DEN_ShadowDruid.txt).
const SNAKE_COURT: &str = "S_DEN_SnakesCourtStartBox_01d25948-1be8-4cbe-83de-b75b9cb10fed";
/// The tiefling child the druids hold.
const ARABELLA: &str = "S_DEN_SnakeKid_02257c1c-bbec-4ae3-9bcb-31c75a0a982f";
/// Whether the child was let go.
const ARABELLA_FREED: &str = "DEN_ShadowDruid_State_KidFreed_8d9e9065-7bb5-a516-15c3-c9d8c1f4f5e2";
/// The secret tree of the swamp, where Kagha's letter is found.
const SHADOW_TREE: &str = "S_HAG_ShadowTree_30fe7685-0a91-45af-bcfc-9e68a985927a";
/// The druids' leader, Kagha.
const KAGHA: &str = "S_DEN_DruidLeader_95eb2b0b-a522-4ea5-8167-c5f4d1418156";
/// Set once Kagha's letter has been read.
const KNOWS_LETTER: &str = "DEN_ShadowDruid_Knows_RecruitmentLetter_587f1e08-f890-4740-a588-e76778143fec";
/// Set when the ritual is stopped by her denouncing.
const DENOUNCING: &str = "DEN_ShadowDruid_State_DenouncingInProgress_3143a5ba-c508-4a32-a2f1-8091731d83e0";

// Side matters the story's scripts name (the research of 2026-12-06: every name was found in the goal files).
/// The hay stack by the tieflings' ox: a gilded chest lies hidden in it (`Act1_DEN_Misc.txt`), and the flag it sets.
const HAY_STACK: &str = "S_DEN_TieflingRefugee004_Hay_a7c96f0a-dfc0-4c4f-a762-af09ae2bff24";
/// Set once the hay's chest is known.
const HAY_KNOWN: &str = "DEN_General_Knows_HayChest_2e45e632-290b-5561-7f51-af5400a93dbc";
/// The squirrel Timber, by the upper elevator.
const SQUIRREL: &str = "S_DEN_Squirrel_35ed8eab-1e0b-4ec8-92f2-1b8510cb3ad8";
/// Set once the squirrel was made friends with.
const SQUIRREL_FRIEND: &str = "DEN_General_Squirrel_MadeFriends_d229cc26-22bc-d9ff-09fc-0554b2975699";
/// The sleeping bear that stands in the Sacred Pool's elevator.
const ELEVATOR_BEAR: &str = "S_DEN_ElevatorBear_04b7ef23-1002-4682-b962-33a2328bcd5c";
/// Set once the bear has moved from the elevator.
const ELEVATOR_BEAR_MOVED: &str = "DEN_General_Event_ElevatorBearMoves_1c1694b8-c0b9-edad-9fdc-cdeedff0512e";
/// The rock by the zen bear of the Sacred Pool, which hides a reward.
const BEAR_ROCK: &str = "S_DEN_BearRock_80a525ad-80df-4473-944e-0ca6a5a84676";
/// Set once the rock's reward is shown.
const BEAR_REWARD_SHOWN: &str = "DEN_ZenBear_Event_RevealReward_c6fef36d-20b4-3f21-a2e5-e7fcedcbf316";
/// The kid Meli, who robbed the adventurer Barth (Act1_DEN_Thieflings_RobbedAdventurer.txt), and the locket between them.
const MELI: &str = "S_DEN_RobberKid_94e865e9-790d-4633-a378-8fb50832b5e9";
/// Barth, the robbed adventurer in the Hollow.
const BARTH: &str = "S_DEN_RobbedAdventurer_534bceaf-678c-40a0-8ca9-e1134f95ba0d";
/// The locket Meli took from Barth.
const LOCKET: &str = "S_DEN_AdventurerLocket_dbfd4598-a941-4169-927c-9e823aad81c5";
/// Benryn, pinned under a beam in the burning inn.
const BENRYN: &str = "S_PLA_StuckHalfElf_5fcc3167-5a0c-41e7-b44c-d629d34370cb";
/// Set once the beam is off Benryn (they then make their own way out).
const BENRYN_FREED: &str = "PLA_StuckHalfElf_State_Freed_b45d2b7b-a865-4612-8138-e19c7ae17044";
/// The button of the side chamber in the Dank Crypt (the secret door and the skeletons), and the flag it sets.
const JERGAL_BUTTON: &str = "S_CHA_FL0_ButtonToSecretDoor_51cdb6e6-e998-46ad-af8c-e6a531654137";
/// Set once the secret room is open and Jergal lies in his sarcophagus.
const JERGAL_ROOM_OPEN: &str = "CHA_Crypt_State_SecretRoomOpenAndJergalInSarcophagus_0ef70c0c-2da5-4ea1-b7a5-60dd2e0fe65c";
/// The first of the crypt's five skeletons, and the flag of their fall.
const CRYPT_SKELETON: &str = "S_CHA_FL0_DeadSkeleton_Melee_01_ebf854f1-7971-4f81-a2b7-e4b79b550b85";
/// Set once the crypt's skeletons are all down.
const CRYPT_SKELETONS_DOWN: &str = "CHA_FL0_State_AllSkeletonDead_a2c88791-9ff6-4bd8-8945-78e819389a3e";
/// The lid of Jergal's tomb, and the flag of the talk (Withers comes to the camp a rest after).
const JERGAL_LID: &str = "S_CHA_TrappedTomb_Lid_Artefact_0a4e73ea-a217-4a23-8c4e-1844e93a5ad7";
/// Set once Jergal was spoken to.
const JERGAL_SPOKEN: &str = "CHA_Crypt_State_SpokeToJergal_6bae2cfe-cb72-45c6-b828-823bcfa8546a";
/// Volo's guard in the goblin camp's sanctum, the cage door, and the flags of his freeing.
const VOLO_GUARD: &str = "S_GOB_VoloGuard_c25f0e79-b9f7-453c-8138-964bca267d93";
/// Zevlor, the tieflings' leader: the goblin hunt's reward is handed over in his talk (`Act1_DEN_TieflingRefugees.txt`).
const ZEVLOR: &str = "S_DEN_TieflingLeader_475200ee-cc3c-4dbe-84b1-1820c02ea26a";
/// Set once the reward for the goblin hunt was offered.
const HUNT_REWARD_OFFERED: &str = "DEN_TieflingRefugees_Quest_HuntRewardOffered_96430a31-db3e-976c-5369-896db4aa3bea";
/// The door of Volo's cage.
const VOLO_CAGE: &str = "S_GOB_VoloBallad_CageDoor_e370ae71-e10a-4a6c-9635-94783ae772cd";
/// Set once the guard gave Volo over to the party.
const VOLO_GIVEN: &str = "GOB_VoloBallad_State_GuardGaveVoloToPlayers_e1041faa-5c24-bb66-92e9-4826f46d7e90";
/// Set once Volo is out of his cage.
const VOLO_ESCAPED: &str = "GOB_VoloBallad_State_VoloEscaped_13ae819f-b0b7-434d-9ebb-cee412b1a407";
/// The moon disks of the defiled temple's puzzle (Act1_GOB_TempleAccess.txt): two rows of two.
const MOON_DISKS: [&str; 4] = [
    "S_GOB_TempleAccess_Disk11_a8bd8016-7cc5-4a5a-92de-15613aebc266",
    "S_GOB_TempleAccess_Disk12_75ae740b-0cf0-411f-b49d-9d339711493c",
    "S_GOB_TempleAccess_Disk21_242d119d-cb79-45d4-a394-b190f488fa22",
    "S_GOB_TempleAccess_Disk22_fca07efd-bd0c-4936-9e9d-2df2532864f7",
];
/// The shortest turning of them that opens the door, from how they stand untouched (worked out from the script's rules).
const MOON_TURNS: &[&str] = &[MOON_DISKS[0], MOON_DISKS[0], MOON_DISKS[1], MOON_DISKS[2], MOON_DISKS[3], MOON_DISKS[3], MOON_DISKS[1]];
/// Set once the disks stand right and the door opens: the way down to the Underdark.
const MOONS_SET: &str = "GOB_TempleAccess_Event_PuzzleSolved_e48a7760-a5b2-4f2e-9e9c-52645d772bd3";
/// Whether the snake had the child.
const ARABELLA_DIED: &str = "DEN_ShadowDruid_State_KidDied_5b5de896-e733-47ae-81df-85a4b25ebfd1";
/// Set once Karlach turns on the party (`Act1_PLA_KarlachRecruitment.txt`), and once she leaves Wyll's confrontation in anger.
const KARLACH_HOSTILE: &str = "PLA_KarlachRecruitment_Event_KarlachHostile_cb16919b-08da-485c-a9df-7911ba1572d1";
/// The latter.
const KARLACH_LEFT_HOSTILE: &str = "ORI_WyllConfrontation_State_KarlachLeftHostile_7571e7ce-ed9c-4495-a8c7-1bba1fc01c74";
/// The helm's weak devils (a blow each, and their experience).
const HELM_DEVILS: &[&str] = &[
    "S_TUT_Helm_Devil_000_1650c758-c9c2-d487-387d-22a269fd7918",
    "S_TUT_Helm_Devil_001_8262153a-b469-d119-2041-8316e0648ae0",
    "S_TUT_Helm_Devil_003_139971a8-86c5-4ee9-b201-18da4a2cb0ed",
    "S_TUT_Helm_DevilBackUp_001_c6b3a323-d7cf-4b02-8a21-fefeaf3e7a0a",
    "S_TUT_Helm_DevilBackUp_002_4afad8cc-436e-4d16-8b33-7e59a470d4a8",
    "S_TUT_Helm_DevilBackUp_003_a73bd45a-99b6-4486-a280-846ddd586b78",
];

/// The stretch, in order.
pub(super) const LINE: &[Objective] = &[
    // The Nautiloid: the experience (and help) it holds before the helm, from which nothing leads back.
    Objective {
        optional: true,
        // (Never left for want of a walk from the first room: the lab's doors open later, and nothing leads back once the ship has crashed.)
        stays: true,
        // (Once out, the brain asks to come along: "All right, let's go." Never a bare "help": it picked "I helped you once, but
        // that's all I can do", which turns the brain away, kills it by the story, and sent the party back to the same roll for ever.)
        prefer: &["prise", "extraction", "let's go", "free", "pull", "remove"],
        avoid: &["destroy", "break", "kill", "mutilate", "crush", "stab", "leave", "attack", "i helped you once", "not with you"],
        // (A roll failed and the brain damaged: taken back. Not `TUT_Lab_State_TryKillBrain`: it is set when the brain comes out
        // whole too, the body it leaves dying of it.)
        undo: &["TUT_Lab_State_LobotomizedBrain_d303b55f-b9b1-4acc-b052-26622a337867"],
        ..plain("free the brain in the laboratory", "TUT_Avernus_C", Goal::Talk(DEVOURER_VICTIM), Done::Flag(US_FOLLOWS))
    },
    Objective { optional: true, stays: true, ..plain("take the pod's rune", "TUT_Avernus_C", Goal::Take(POD_RUNE), Done::Either(&Done::Held(POD_RUNE), &Done::InParty(SHADOWHEART))) },
    // (Done as either, not InParty alone: that would ask her to come along from inside the pod.)
    // (The rune in, the console wants a hand laid on it, and then the will to open the pod, a roll: a console that refused once
    // refuses for good, so that roll is taken back.)
    Objective {
        optional: true,
        stays: true,
        prefer: &["key", "rune", "insert", "activate", "release", "free", "hand on the console", "pod to open"],
        avoid: &["leave", "ignore", "nothing"],
        undo: &["TUT_TransformChamber_State_LockDeniedAccess_f074ca40-bc90-454c-8d4e-dc870b9daa9e"],
        ..plain(
            "free Shadowheart from her pod",
            "TUT_Avernus_C",
            Goal::Use(POD_CONSOLE),
            Done::Either(&Done::Flag(SHADOWHEART_OUT), &Done::Either(&Done::InParty(SHADOWHEART), &Done::Dead(SHADOWHEART))),
        )
    },
    // Out of it she waits to be spoken to; a talk that does not ask her along sends her off alone.
    Objective {
        optional: true,
        stays: true,
        prefer: &["come with", "come on", "get going", "lead on", "lead the way", "because you asked"],
        avoid: &["on your own", "we are finished", "changed my mind"],
        ..plain(
            "ask Shadowheart along on the ship",
            "TUT_Avernus_C",
            Goal::Talk(SHADOWHEART),
            Done::Either(&Done::Unset(SHADOWHEART_OUT), &Done::Either(&Done::InParty(SHADOWHEART), &Done::Dead(SHADOWHEART))),
        )
    },
    // The mind-drain machine's captives are let out first (its "Free" lever). The story answers the lever only the first time and
    // sets no flag for it, so it is pulled once; the machine's other levers, which would still kill the captives or turn them on
    // the party, are among what the ship's touching leaves alone.
    Objective { optional: true, stays: true, once: true, ..plain("free the captives of the mind-drain machine", "TUT_Avernus_C", Goal::UseOnce(DRAIN_FREE_LEVER), Done::Flag(DRAIN_MACHINE_GONE)) },
    // The whole ship is walked before the helm: nothing leads back to it once it has crashed (the crash site, the beach,
    // is the wilderness's, and explored with it).
    plain("explore the Nautiloid", "TUT_Avernus_C", Goal::Explore, Done::GivenUp("explore the Nautiloid")),
    // The Nautiloid (TUT_Helm.txt): using the helm's control panel (the transponder) starts the crash.
    Objective {
        in_combat: Some("TUT_Helm"),
        // (The weak devils are fought for their experience; Zhalk and the cambions that come later strike a party
        // of level 1 down, so with only they left, or from the 11th round (the ship crashes as the 16th begins), the
        // transponder is made for.)
        focus: HELM_DEVILS,
        after_round: 11,
        spare: &["TUT_Helm_Devil_005", "TUT_Helm_BackUpCambion"],
        ..plain("use the Nautiloid's transponder", "TUT_Avernus_C", Goal::Use("S_TUT_Helm_ControlPanel_bcbba417-6403-40a6-aef6-6785d585df2a"), Done::LeftLevel("TUT_Avernus_C"))
    },
    // The crash site (WLD_Main_A): three companions for a party of four.
    Objective { prefer: RECRUIT, ..plain("recruit Shadowheart", "WLD_Main_A", Goal::Talk(SHADOWHEART), SHADOWHEART_JOINED) },
    // Act1_CHA_LaezelRecruit.txt: the tieflings sent off (the dialog), the cage's bottom is broken to let her down.
    plain("break Lae'zel's cage", "WLD_Main_A", Goal::Attack(LAEZEL_CAGE), Done::Either(&Done::Destroyed(LAEZEL_CAGE), &Done::InParty(LAEZEL))),
    Objective { prefer: RECRUIT, ..plain("recruit Lae'zel", "WLD_Main_A", Goal::Talk(LAEZEL), LAEZEL_JOINED) },
    // Act1_ORI_Gale_PostEA.txt (it replaces the older spotting in Act1_ORI_Gale.txt): using the waypoint's shrine,
    // where Gale's hand reaches out of a portal, starts his recruitment dialog.
    Objective { prefer: GALE_ANSWERS, ..plain("recruit Gale", "WLD_Main_A", Goal::Use("S_CHA_WaypointShrine_Top_PreRecruitment_b3c94e77-15ab-404c-b215-0340e398dac0"), GALE_JOINED) },
    // Act1_CRA_AstarionRecruitment.txt: he calls the party over to a boar in the grass and puts a knife to the
    // host's throat; talked to without a blow he comes along (to the camp, the party being full by now).
    Objective { prefer: COMPANY, avoid: COMPANY_AVOID, ..plain("recruit Astarion", "WLD_Main_A", Goal::Talk(ASTARION), Done::Flag(ON_THE_TEAM[0])) },
    // Act1_DEN_RaidingParty.txt: goblins raid the Emerald Grove's gate as the party comes near; driving them off is the
    // first real fight (the experience is needed: Act 2 is meant for level 5).
    plain(
        "drive the goblin raid off the grove's gate",
        "WLD_Main_A",
        Goal::Reach("S_DEN_ApproachingGatesVB_211654fb-d641-4d84-a8f6-52b32de8320a", 4.0),
        Done::Flag("DEN_RaidingParty_Quest_GoblinRaidOver_98712d90-c46b-20c4-c4df-02c0117e85a5"),
    ),
    // Act1_DEN_WyllRecruitment.txt: after the fight at the gate Wyll stands inside the grove, by the tieflings'
    // cave, and is asked along there. Before Karlach, and before the Mountain Pass: he leaves the grove for good
    // when she is recruited first, and when the pass is entered without him.
    grow!("grow to level 2 for the grove", "WLD_Main_A", 2),
    Objective { needs: Some(&grown!("grow to level 2 for the grove", 2)), prefer: COMPANY, avoid: COMPANY_AVOID, ..plain("recruit Wyll", "WLD_Main_A", Goal::Talk(WYLL), Done::Flag(ON_THE_TEAM[1])) },
    // The courier's dog, by its dead master (Act1a_FOR_Courier.txt): befriended, it comes to the camp.
    Objective {
        optional: true,
        prefer: &["[animal handling]", "[speak with animals]", "pet", "camp", "come with"],
        avoid: &["kick", "shoo", "attack", "scare"],
        ..plain("befriend the courier's dog", "WLD_Main_A", Goal::Talk(SCRATCH), Done::Either(&DOG_BEFRIENDED, &DOG_INVITED))
    },
    // The child the druids hold for a stolen idol: freed by talking Kagha round, before anything changes the grove (it
    // is too late once the goblins' leaders fall). A roll lost to the snake is taken back.
    Objective {
        guided: true,
        // (The inner grove is guarded: the guard is talked round, never walked past.)
        prefer: &["let her go", "let the girl go", "she's just a child", "just a child", "release", "[persuasion]", "[deception]", "what's so special", "just let me by", "go where i please"],
        avoid: &["deserves", "punish", "none of my business", "do what you", "ignore them", "leave"],
        undo: &[ARABELLA_DIED],
        ..plain("free the tiefling child the druids hold", "WLD_Main_A", Goal::Reach(SNAKE_COURT, 2.0), Done::Either(&Done::Flag(ARABELLA_FREED), &Done::Dead(ARABELLA)))
    },
    // The burning inn at Waukeen's Rest (Act1_PLA_TavernInvestigation.txt): Counsellor Florrick is shut in upstairs.
    // The counsellor's way out is cleared first (nothing sends them on again once it is shut): the rubble in the
    // entrance, and a great barrel where the counsellor jumps down to ("We can talk when you get me out of here!").
    // Then up: a door on the way is jammed by the fire and gives way only to blows, and the locked door of the
    // counsellor's room, used, brings on a talk in which it is broken down. Gone to at once: the inn burns down as
    // soon as the party leaves. (The host alone goes into the fire.)
    // (The rubble used brings on the Flaming Fists' talk, where Wyll's "you heard her" pushes it down with no roll, else a roll of strength
    // (bg3.wiki, Rescue the Grand Duke); struck at, it stood half a minute, 2026-12-17. Struck only where that came to nothing.)
    Objective {
        optional: true,
        alone: true,
        stays: true,
        prefer: &["you heard her", "push against", "onward", "push!"],
        ..plain("push the rubble out of the burning inn's door", "WLD_Main_A", Goal::Use(INN_RUBBLE), Done::Either(&Done::Flag(INN_RUBBLE_GONE), &INN_OVER))
    },
    Objective {
        optional: true,
        alone: true,
        stays: true,
        ..plain("clear the way into the burning inn", "WLD_Main_A", Goal::Attack(INN_RUBBLE), Done::Either(&Done::Flag(INN_RUBBLE_GONE), &INN_OVER))
    },
    Objective {
        optional: true,
        alone: true,
        stays: true,
        ..plain("smash the barrel in the counsellor's way", "WLD_Main_A", Goal::Attack(INN_BARREL), Done::Either(&Done::Destroyed(INN_BARREL), &INN_OVER))
    },
    Objective { optional: true, alone: true, stays: true, ..plain("break into the burning inn's upstairs", "WLD_Main_A", Goal::Attack(INN_DOOR), Done::Either(&Done::Destroyed(INN_DOOR), &INN_OVER)) },
    Objective {
        optional: true,
        alone: true,
        stays: true,
        prefer: &["break", "kick", "smash", "force", "stand back"],
        // (The talk comes only while the jammed door on the way stands.)
        ..plain(
            "get the counsellor out of the burning inn",
            "WLD_Main_A",
            Goal::Use(FLORRICK_DOOR),
            Done::Either(&Done::Destroyed(FLORRICK_DOOR), &Done::Either(&Done::Destroyed(DESIRE_DOOR2), &INN_OVER)),
        )
    },
    Objective {
        optional: true,
        alone: true,
        stays: true,
        ..plain("break down the counsellor's door", "WLD_Main_A", Goal::Attack(FLORRICK_DOOR), Done::Either(&Done::Destroyed(FLORRICK_DOOR), &INN_OVER))
    },
    // Benryn, the half-elf pinned under a beam in the same inn (Act1_PLA_TavernInvestigation_Surroundings.txt): the
    // inn's end is his, as it is the counsellor's. Freed by the beam's lift, then led out.
    Objective {
        optional: true,
        alone: true,
        stays: true,
        prefer: &["follow me", "come on", "lift", "pull", "help", "free"],
        avoid: &["leave him", "abandon", "kill", "ignore"],
        // (Done once the beam is off. By where the host stood near the spot Benryn runs to, it came and went with each step
        // of the walk after the counsellor, and the party turned back and forth between the two.)
        ..plain("free Benryn from the beam in the burning inn", "WLD_Main_A", Goal::Talk(BENRYN), Done::Either(&Done::Flag(BENRYN_FREED), &INN_OVER))
    },
    // (The counsellor is out once past the entrance; the host stays by them till then.)
    Objective { optional: true, alone: true, stays: true, ..plain("see the counsellor out of the burning inn", "WLD_Main_A", Goal::Reach(FLORRICK, 5.0), INN_OVER) },
    // The gnome the goblins strapped to the windmill's sail (Act1_FOR_UnfortunateGnome*.txt): the windmill is stopped
    // (its second lever; the first spins it faster, and the gnome off it), and the chains opened. Before any exploring,
    // and long before another land is gone to (he dies as the level is left with him still on it): he comes to the camp.
    plain("stop the windmill", "WLD_Main_A", Goal::Use(WINDMILL_BRAKE), Done::Either(&Done::Flag(WINDMILL_STILL), &GNOME_SEEN_TO)),
    Objective { prefer: &["help", "free", "yes"], ..plain("free the gnome from the windmill", "WLD_Main_A", Goal::Use(GNOME_CHAINS), GNOME_SEEN_TO) },
    // Act1_UND_SharFort.txt: the Selûnite outpost's statues shoot beams at whoever comes near, until the moonstone over its gate
    // (`S_UND_Gem`, nine metres up) is destroyed: by a cantrip of whoever knows one. The outpost holds the Underdark's waypoint,
    // and the beams drove the party off by the map each time a way led it there (2026-12-14: Grymforge and the hag's lair were
    // never come to). Before any exploring, once the party is of the Underdark's level (a side matter waits for its area's).
    Objective { optional: true, braves: true, ..plain("break the moonstone of the Selûnite outpost", "WLD_Main_A", Goal::Attack(MOONSTONE), Done::Destroyed(MOONSTONE)) },
    // Every part of the wild country that a walk leads to, before the story goes on: the experience and the gear the
    // hard fights ahead are won with.
    plain("explore the wild country", "WLD_Main_A", Goal::Explore, Done::GivenUp("explore the wild country")),
    // The side matters come once the land is walked: its waypoints found, each is a short way off (before it, they had
    // the party crossing the whole map for one after another, and several could not be done yet). Before the goblins
    // fall: the grove's matters lapse after that.
    // Act1_DEN_ShadowDruid.txt: the druids' ritual goes ahead, and the Grove is locked down for good once the party leaves
    // it after the goblin camp's fall, unless Kagha has been denounced before (`DEN_State_RitualStopped`). The proof is
    // her letter and meeting note, found in the swamp at a shadow tree that a perception roll shows (the books the party
    // carries are read: the flags are set by the reading); then the druids' leader is talked to. Done before the
    // goblins' temple, the Grove, the owlbear's cave and the hag's land stay open for the first act's other quests.
    Objective {
        optional: true,
        prefer: &["search", "examine", "investigate", "touch", "open", "take"],
        avoid: &["leave", "ignore", "burn", "destroy"],
        // (The tree opens like a chest: the flag comes only when the letter is read, which may be a moment after it is taken.)
        ..plain(
            "find the shadow druids' letter in the swamp",
            "WLD_Main_A",
            Goal::Use(SHADOW_TREE),
            Done::Either(&Done::Held("S_DEN_ShadowDruidsLetter_b0da8ce3-139f-425b-bbce-ae67663b8a2c"), &Done::Either(&Done::Flag(KNOWS_LETTER), &Done::Flag(DENOUNCING))),
        )
    },
    Objective {
        optional: true,
        // (Only with the proof read: told to a leader who is shown nothing, it is a quarrel.)
        prefer: &["don't let the shadows corrupt", "recite the frescoes", "letter", "note", "evidence", "proof", "kagha", "shadow", "traitor", "denounce", "expose"],
        avoid: &["attack", "kill", "leave", "overdue some change", "won't interfere"],
        ..plain("denounce Kagha before the druids", "WLD_Main_A", Goal::Talk(KAGHA), Done::Either(&Done::Flag(DENOUNCING), &Done::Unset(KNOWS_LETTER)))
    },
    // The Emerald Grove's small matters (the research of the scripts: they lapse once the grove's state moves on at the
    // goblin camp's fall, so they are done before it): the hay stack's hidden chest, the squirrel, the bear in the
    // elevator, the rock by the zen bear. All a use or a kind word; the unkind answers are avoided.
    Objective { optional: true, ..plain("look in the tiefling camp's hay stack", "WLD_Main_A", Goal::Use(HAY_STACK), Done::Flag(HAY_KNOWN)) },
    Objective {
        optional: true,
        prefer: &["friend", "calm", "gentle", "nut", "sorry", "apolog", "kind", "help", "pet"],
        avoid: &["punch", "kill", "attack", "punt", "kick", "hit", "stomp", "squash"],
        ..plain("make friends with the squirrel Timber", "WLD_Main_A", Goal::Talk(SQUIRREL), Done::Flag(SQUIRREL_FRIEND))
    },
    Objective {
        optional: true,
        prefer: &["wake", "nudge", "gentl", "please", "move", "coax", "friend", "persuade"],
        avoid: &["attack", "punch", "kill", "kick", "hit", "stab"],
        ..plain("wake the bear in the Sacred Pool's elevator", "WLD_Main_A", Goal::Talk(ELEVATOR_BEAR), Done::Flag(ELEVATOR_BEAR_MOVED))
    },
    // (Moved or broken, it shows what it hides; a use does neither. It is nobody's, with next to no life.)
    Objective { optional: true, ..plain("break the rock by the zen bear", "WLD_Main_A", Goal::Attack(BEAR_ROCK), Done::Flag(BEAR_REWARD_SHOWN)) },
    // The locket (Barth's, taken by the kid Meli): asked back of her by a kind word, then handed to him (he leaves once the
    // grove's state moves on). Neither threat is taken: Barth turns hostile if told it is had and kept.
    Objective {
        optional: true,
        prefer: &["give it back", "return", "give the locket", "give him", "persuade", "convince", "please"],
        avoid: &["threaten", "intimidate", "kill", "attack", "keep it", "steal"],
        ..plain("get the locket back from the kid Meli", "WLD_Main_A", Goal::Talk(MELI), Done::Held(LOCKET))
    },
    Objective {
        optional: true,
        prefer: &["give", "here", "return", "locket", "found"],
        avoid: &["keep", "kill", "attack", "intimidate", "threaten"],
        ..plain("give the locket back to Barth", "WLD_Main_A", Goal::Talk(BARTH), Done::Lacks(LOCKET))
    },
    // The Dank Crypt's tomb of Jergal (Act1_CHA_Chapel.txt, GLO_Jergal.txt): Withers, the camp's reviver, is freed by
    // opening the side chamber, putting the five skeletons it wakes down, and opening the lid; he comes to the camp a
    // rest later.
    Objective { optional: true, ..plain("open the crypt's secret chamber", "WLD_Main_A", Goal::Use(JERGAL_BUTTON), Done::Flag(JERGAL_ROOM_OPEN)) },
    Objective { optional: true, rested: true, focus: &[CRYPT_SKELETON], ..plain("put down the crypt's skeletons", "WLD_Main_A", Goal::Attack(CRYPT_SKELETON), Done::Flag(CRYPT_SKELETONS_DOWN)) },
    Objective { optional: true, avoid: &["attack", "strike", "fight", "kill"], ..plain("open Jergal's tomb", "WLD_Main_A", Goal::Use(JERGAL_LID), Done::Flag(JERGAL_SPOKEN)) },
    // (Every enemy left in it, for its experience.)
    plain("hunt down what is left in the wild country", "WLD_Main_A", Goal::Hunt, Done::GivenUp("hunt down what is left in the wild country")),
    // The Mountain Pass warns a party below level 5 ("bitterly difficult"): experience first.
    plain("gain experience", "WLD_Main_A", Goal::Hunt, Done::Level(5)),
    // Act1_PLA_KarlachRecruitment.txt: three of Zariel's own wait at the tollhouse for her head, dressed as
    // paladins of Tyr. They fall first (she is told so, and comes along gladly; left alive they come between her
    // and the party at the next change of land: GLO_Origin_Karlach_PostEA.txt), then she is asked along at the
    // river.
    grow!("grow to level 3 for the Risen Road", "WLD_Main_A", 3),
    Objective {
        needs: Some(&grown!("grow to level 3 for the Risen Road", 3)),
        focus: &FALSE_PALADINS,
        rested: true,
        ..plain("strike down the false paladins at the tollhouse", "WLD_Main_A", Goal::Attack(FALSE_PALADINS[0]), Done::Flag(PALADINS_DEFEATED))
    },
    // (Only once they have fallen: asked along with them alive, she left the party for good on its way out of these
    // lands (run 4: `GLO_Companion_Leave`, off stage in the Mountain Pass, no way to have her back). Until then the
    // asking is held, and taken up as soon as they fall.)
    // (With Wyll the hero, the talk is his confrontation with the devil he was sent for: turned to blows or left in anger, she is lost.)
    Objective {
        prefer: COMPANY,
        avoid: COMPANY_AVOID,
        undo: &[KARLACH_HOSTILE, KARLACH_LEFT_HOSTILE],
        ..plain("recruit Karlach", "WLD_Main_A", Goal::Talk(KARLACH), Done::Either(&Done::Flag(ON_THE_TEAM[2]), &Done::Unset(PALADINS_DEFEATED)))
    },
    // The goblin camp (Act1_GOB_*.txt): its three leaders are what the first act is about, and the experience the
    // lands beyond are meant to be entered with (a party that walked past them stood at their gates three levels
    // short). The camp lets a marked one walk in; each leader is struck where it stands, the priestess first (she
    // has the fewest about her), after a night's rest and with the game saved at the door. With all three dead the
    // druid Halsin, whom they hold, is free.
    // Volo, whom the goblins hold (Act1_GOB_VoloBallad.txt), in their camp's yard or in his cage in the sanctum: before the
    // leaders fall. His guard is talked round (the persuading, frightening and lying answers; never the blow), and the cage
    // opened. (Before the temple is entered: listed after it, with Volo out in the yard, the party went in, out to the
    // guard, in again, and so on.)
    Objective {
        optional: true,
        prefer: &["persuad", "intimidat", "decept", "let him go", "key", "free him"],
        avoid: &["attack", "kill"],
        ..plain("talk Volo's guard into giving him up", "WLD_Main_A", Goal::Talk(VOLO_GUARD), Done::Either(&Done::Flag(VOLO_GIVEN), &Done::Flag(VOLO_ESCAPED)))
    },
    Objective { optional: true, ..plain("open Volo's cage", "WLD_Main_A", Goal::Use(VOLO_CAGE), Done::Flag(VOLO_ESCAPED)) },
    // (Their temple is another place on the level's map: its door in the camp's yard leads there, and the door
    // inside leads back.)
    grow!("grow to level 4 for the goblin camp", "WLD_Main_A", 4),
    Objective {
        needs: Some(&grown!("grow to level 4 for the goblin camp", 4)),
        ..plain("enter the goblins' temple", "WLD_Main_A", Goal::Use(TEMPLE_DOORS.0), Done::Either(&Done::Near(TEMPLE_DOORS.1, TEMPLE_WIDE), &Done::Flag(LEADERS_DEAD)))
    },
    Objective {
        focus: &[GOBLIN_LEADERS[0]],
        rested: true,
        ..plain("strike down the goblins' priestess", "WLD_Main_A", Goal::Attack(GOBLIN_LEADERS[0]), Done::Either(&Done::Dead(GOBLIN_LEADERS[0]), &Done::Flag(LEADERS_DEAD)))
    },
    // (The drow, Minthara, is knocked out, not killed: Minthara joins the party at Moonrise if they live.)
    Objective {
        focus: &[GOBLIN_LEADERS[2]],
        knock_out: &[GOBLIN_LEADERS[2]],
        rested: true,
        ..plain(
            "strike down the drow who leads the goblins",
            "WLD_Main_A",
            Goal::Attack(GOBLIN_LEADERS[2]),
            Done::Either(&Done::Dead(GOBLIN_LEADERS[2]), &Done::Either(&Done::Status("KNOCKED_OUT", GOBLIN_LEADERS[2]), &Done::Flag(LEADERS_DEAD))),
        )
    },
    // (The war chief last: with him down the checkpoint's guards, the backup, the worg pens and the scrying eyes turn on
    // the party (Act1_GOB_BattleStations.txt), and the drow is better struck with them still looking on.)
    Objective {
        focus: &[GOBLIN_LEADERS[1]],
        rested: true,
        ..plain("strike down the goblins' war chief", "WLD_Main_A", Goal::Attack(GOBLIN_LEADERS[1]), Done::Either(&Done::Dead(GOBLIN_LEADERS[1]), &Done::Flag(LEADERS_DEAD)))
    },
    // (Halsin, in the worg pens beyond (Act1_GOB_WolfPens.txt), in a bear's shape the goblins torment: the bear is
    // taken up for, never struck. A companion from the second act on, once back at the grove from here.)
    Objective {
        prefer: &["side with the freed bear", "attack the goblins", "stop it", "he's helpless", "help", "free", "grove", "yes"],
        avoid: &["attack the bear", "throw a rock at the bear", "aim for his eye", "leave the bear"],
        ..plain("free the druid Halsin", "WLD_Main_A", Goal::Talk(HALSIN), Done::Either(&Done::Flag(HALSIN_LEAVES), &Done::Flag(HALSIN_BACK)))
    },
    // (Before the temple is left: the door behind the moon disks leads down to the Underdark, a land of its own to explore.)
    Objective { optional: true, ..plain("open the way under the goblins' temple", "WLD_Main_A", Goal::UseEach(MOON_TURNS), Done::Flag(MOONS_SET)) },
    Objective { passage: true, ..plain("leave the goblins' temple", "WLD_Main_A", Goal::Use(TEMPLE_DOORS.1), Done::Far(TEMPLE_DOORS.1, TEMPLE_WIDE)) },
    // The goblin hunt's reward from Zevlor (Act1_DEN_TieflingRefugees.txt): the camp night that celebrates it plays on a long rest
    // before the tieflings leave, which the bot's rests bring on.
    Objective { optional: true, prefer: &["reward", "thank", "accept"], ..plain("take Zevlor's reward for the goblin hunt", "WLD_Main_A", Goal::Talk(ZEVLOR), Done::Flag(HUNT_REWARD_OFFERED)) },
    // The owlbear in its cave (Act1_FOR_Owlbear.txt): after its fall and a long rest away from the cave, its cub
    // finds its way to the goblins' camp, and with no goblins left to claim it, to the party's.
    // (The cave's mouth is used like a door, and is no walk: before it was, "no walk comes near" the owlbear.)
    // (Not gone into once the fight inside is given up: the way out is the next step then, and the two took turns, in and
    // out of the cave every four seconds, for as long as the bot ran.)
    Objective {
        optional: true,
        ..plain(
            "enter the owlbear's cave",
            "WLD_Main_A",
            Goal::Use(OWLBEAR_CAVE.0),
            Done::Either(&Done::Either(&Done::Near(OWLBEAR_CAVE.1, CAVE_WIDE), &Done::GivenUp(SLAY_OWLBEAR)), &Done::Either(&Done::Dead(OWLBEAR), &CUB_SENT)),
        )
    },
    Objective {
        optional: true,
        rested: true,
        prefer: CUB_KEPT.0,
        avoid: CUB_KEPT.1,
        undo: &CUB_LOST,
        ..plain(SLAY_OWLBEAR, "WLD_Main_A", Goal::Attack(OWLBEAR), Done::Either(&Done::Dead(OWLBEAR), &CUB_SENT))
    },
    Objective { optional: true, passage: true, ..plain("leave the owlbear's cave", "WLD_Main_A", Goal::Use(OWLBEAR_CAVE.1), Done::Far(OWLBEAR_CAVE.1, CAVE_WIDE)) },
    // Act1_FOR_Owlbear.txt, Act1_GOB_ChickenChase.txt, GLO_CAMP_OwlbearCub.txt: the mother seen and the cave left, a night's
    // rest in these lands sends the cub out (to the goblins' camp; with those who would claim it dead, it is the party's
    // at once), and it comes to the party's camp on two later nights, behind whatever other scene the camp has waiting:
    // kept at a distance or fed the first night, its wound seen to the second. A fight with it, or the cub downed, loses
    // it for good. (The user, 2026-12-14: whoever may join the camp is had while they can be.)
    Objective {
        optional: true,
        undo: &CUB_LOST,
        ..plain("rest a night for the owlbear's cub to leave its cave", "WLD_Main_A", Goal::Nights, Done::Either(&CUB_SENT, &Done::Either(&Done::Flag(CUB_ACQUIRED), &Done::Flag(CUB_FOLLOWER))))
    },
    Objective {
        optional: true,
        prefer: CUB_KEPT.0,
        avoid: CUB_KEPT.1,
        undo: &CUB_LOST,
        ..plain("rest the nights the owlbear's cub comes to the camp", "WLD_Main_A", Goal::Nights, Done::Flag(CUB_FOLLOWER))
    },
    // The way down under the temple is open by now, and others with it: the Underdark, and what was shut before, are
    // seen the guide's way before anything there is sought. (Most of the land's places left unseen lie below.)
    plain("explore the Underdark and what was shut before", "WLD_Main_A", Goal::Explore, Done::GivenUp("explore the Underdark and what was shut before")),
    // (And hunted: every enemy down there the party can take on, and in the other dens the hunts above leave alone. Some
    // hundred stand in the Underdark, of levels 4 and 5: left, a party came to the second act's end a level and more short.)
    Objective { ground: Ground::Dens, ..plain("hunt down what the Underdark and the dens hold", "WLD_Main_A", Goal::Hunt, Done::GivenUp("hunt down what the Underdark and the dens hold")) },
    // The dark lake's raft (Act1_UND_EbonLake.txt, UND_DarkLake_Boat): the far shore, the duergar's camp and Grymforge behind
    // it, is come to by no walk. The raft is boarded at the cave's shore and sailed out; the duergar's patrol meets it on
    // the water (talked round or fought: both end the meeting), and it is sailed on. Whatever lies over there is then the
    // exploring's and the hunt's, and the gnome Barcus's errand below; the way out is by the map.
    Objective {
        optional: true,
        prefer: SAIL_ON.0,
        avoid: SAIL_ON.1,
        ..plain("sail out on the Underdark's dark lake", "WLD_Main_A", Goal::Use(RAFT_AT_CAVE), Done::Either(&Done::Flag(RAFT_SAILED), &CROSSED_THE_LAKE))
    },
    Objective {
        optional: true,
        prefer: SAIL_ON.0,
        avoid: SAIL_ON.1,
        ..plain("sail on to the duergar's shore", "WLD_Main_A", Goal::Use(RAFT_ON_LAKE), Done::Either(&CROSSED_THE_LAKE, &Done::Unset(RAFT_SAILED)))
    },
    plain("explore Grymforge and the far shore", "WLD_Main_A", Goal::Explore, Done::GivenUp("explore Grymforge and the far shore")),
    Objective { ground: Ground::Dens, ..plain("hunt down what the far shore holds", "WLD_Main_A", Goal::Hunt, Done::GivenUp("hunt down what the far shore holds")) },
    // Act1_UND_DuergarCamp_Excavation.txt (research of 2026-12-14, `probes/access/followers.md`): Barcus is one of the gnomes
    // the duergar work at Grymforge's cave-in, and he comes to the camp only once they are free. The elder Brithvar's offer
    // is taken up first (it is what lets the party stand with his rebels); the cave-in is struck down, never used (a use
    // starts the mind's talk with Nere behind it, and the second rest or leaving after that empties Grymforge of its
    // gnomes for good); Nere comes out and the talk picks the side: the gnomes', with Brithvar's rebels, against Nere and
    // his guards; then Brithvar is asked for the gnomes' freedom. Barcus is spoken to before any rest. (The answers are the
    // wiki's where it has them, guesses where it does not.)
    Objective {
        optional: true,
        prefer: &["i'm in", "deal", "agree", "help you", "kill nere"],
        avoid: &["attack", "tell nere", "not interested"],
        ..plain("take up the duergar elder's offer", "WLD_Main_A", Goal::Talk(BRITHVAR), Done::Either(&Done::Flag(MUTINY_AGREED), &GNOMES_SETTLED))
    },
    Objective {
        optional: true,
        rested: true,
        prefer: NERE_ANSWERS.0,
        avoid: NERE_ANSWERS.1,
        undo: &[NERE_CLOCK, GNOMES_EXECUTED],
        ..plain("break the cave-in over Nere", "WLD_Main_A", Goal::Attack(CAVE_IN), Done::Either(&Done::Flag(CAVE_IN_CLEARED), &GNOMES_SETTLED))
    },
    // (No blow before the talk has chosen the side: one struck in the scene sets everybody on the party.)
    Objective {
        optional: true,
        unsaved: true,
        prefer: NERE_ANSWERS.0,
        avoid: NERE_ANSWERS.1,
        focus: &[NERE],
        guard: &[BARCUS],
        undo: &[GNOMES_EXECUTED],
        ..plain("stand against Nere for the gnomes", "WLD_Main_A", Goal::Talk(NERE), Done::Either(&Done::Flag(NERE_FIGHT_OVER), &GNOMES_SETTLED))
    },
    Objective {
        optional: true,
        prefer: &["and the slaves", "set them free", "let them go"],
        avoid: &["keep them", "yours"],
        ..plain("have the gnomes set free", "WLD_Main_A", Goal::Talk(BRITHVAR), GNOMES_SETTLED)
    },
    // Act1_UND_UnfortunateGnome.txt: freed at the windmill, Barcus Wroot turns up among the duergar of the Underdark,
    // working for them; spoken to there, he runs for the party's camp (and is found in the later acts' camps).
    Objective {
        optional: true,
        prefer: &["my camp", "our camp", "camp", "come with", "join us", "get out of here"],
        avoid: &["attack", "kill", "back to work", "none of my"],
        ..plain("send Barcus to the camp", "WLD_Main_A", Goal::Talk(BARCUS), Done::Either(&Done::Flag(BARCUS_TO_CAMP), &Done::Unset(BARCUS_AMONG_DUERGAR)))
    },
    // (What was too strong before the goblins fell, and what opened since.)
    // The Blighted Village's Shabby Wooden Doors (the masterwork cellar's outside door, S_FOR_MasterworkOutsideDoor) are locked,
    // and a lock is not picked in sight of the villagers. The key lies on the ground in the village (52, 35, 420): it is taken
    // first, and the door is then unlocked with it, as a player does (the explorer stood before the door for want of it).
    Objective {
        optional: true,
        ..plain(
            "take the masterwork cellar's key",
            "WLD_Main_A",
            Goal::Take("S_FOR_MasterworkKey_5800deab-10e2-4f78-9077-3b3d4d283fb6"),
            Done::Held("S_FOR_MasterworkKey_5800deab-10e2-4f78-9077-3b3d4d283fb6"),
        )
    },
    plain("explore what is left of the wild country", "WLD_Main_A", Goal::Explore, Done::GivenUp("explore what is left of the wild country")),
    // The wild country's small campsites, each an area of its own: which one the party comes to is told by where it goes to
    // camp from (Act1a_Camp.txt: `DB_MiniCampTrigger`; the Druid Grove's, the Underdark's and Grymforge's are had by the rests
    // there).
    Objective { optional: true, ..plain("camp in the Whispering Depths", "WLD_Main_A", Goal::Camp(DEPTHS_WAYPOINT), Done::SetFoot("CAMP_GraniteCave")) },
    Objective { optional: true, ..plain("camp in the chapel's crypt", "WLD_Main_A", Goal::Camp(JERGAL_BUTTON), Done::SetFoot("CAMP_DungeonAbbey")) },
    Objective { optional: true, ..plain("camp in the toll house's cellar", "WLD_Main_A", Goal::Camp(TOLLHOUSE_LADDER), Done::SetFoot("CAMP_Basement")) },
    // (Every enemy left in it, for its experience.)
    plain("hunt down the last of the wild country", "WLD_Main_A", Goal::Hunt, Done::GivenUp("hunt down the last of the wild country")),
];

/// The way out of the wild country, and the Mountain Pass.
pub(super) const EXIT: &[Objective] = &[
    // GLO_LevelSwap_PostEA.txt: the plains' teleporter to the Mountain Pass (CRE_Main_A). The road passes the bridge
    // where a githyanki patrol questions the party (Lae'zel answers for it): told the truth, the patrol's captain has
    // the party killed; played along with, the patrol flies off.
    grow!("grow strong enough to leave the wild country", "WLD_Main_A", 5),
    // Act1a_Camp_PostEA.txt, GLO_Origin_Karlach_PostEA.txt: Karlach of the party with the tollhouse's paladins alive leaves
    // it for good at the next land the party comes to (run 4 lost her so in the Mountain Pass: the camp's scene that
    // held the road for them was answered and the road taken all the same). They fall first, whatever else is left.
    Objective {
        focus: &FALSE_PALADINS,
        rested: true,
        ..plain(
            "strike down the false paladins before Karlach leaves these lands",
            "WLD_Main_A",
            Goal::Attack(FALSE_PALADINS[0]),
            Done::Either(&Done::Flag(PALADINS_DEFEATED), &Done::Unset(ON_THE_TEAM[2])),
        )
    },
    Objective {
        needs: Some(&grown!("grow strong enough to leave the wild country", 5)),
        prefer: &["play along"],
        ..plain("take the road to the Mountain Pass", "WLD_Main_A", Goal::Use("S_PLA_TeleporterToCrecheFromPlains_016525f4-0ddd-4cf1-85ab-3feaa6f6292a"), Done::LeftLevel("WLD_Main_A"))
    },
    // (After the road, not before it: it waits on the road's being given up, and a line that stops at it never gets to the road
    // to give it up: the party stood in the wild country going from one given-up side matter to the next for an hour, 2026-12-14.)
    // Gale cannot cross the gap on the road to the Mountain Pass: his reach is 3.5 m (Strength 8) against the gap's 4.0 m,
    // and no way round it exists. Once that road has been given up, he is asked to journey on separately (a companion may:
    // the one parting answer an objective is allowed to prefer) and is left at the goblin camp; the party then takes the road.
    Objective {
        needs: Some(&Done::GivenUp("take the road to the Mountain Pass")),
        prefer: crate::play::dialog::PARTING,
        ..plain("part ways with Gale for the road to the Mountain Pass", "WLD_Main_A", Goal::Talk(GALE), Done::Apart(GALE))
    },
    // The Mountain Pass. Its trail ends at a cable car down to Rosymorn Monastery, where what the pass has for a
    // party short of experience is (kobolds drunk in the cellar, weak and each worth what a githyanki is; the
    // githyanki's own guards): the car's lever is pulled free, then the party rides down.
    plain("free the cable car's lever", "CRE_Main_A", Goal::TryEach(CAR_UP_LEVER), Done::Either(&Done::Flag(CAR_FREE), &Done::Either(&Done::Below(CAR_MIDWAY), &MONASTERY_DONE))),
    plain(
        "ride the cable car down to the monastery",
        "CRE_Main_A",
        Goal::Ride(CAR_LEVER, &[CAR_UP_LEVER, CAR_DOWN_LEVER]),
        Done::Either(&Done::Below(CAR_MIDWAY), &Done::Either(&Done::GivenUp("free the cable car's lever"), &MONASTERY_DONE)),
    ),
    // Its undead (a ghast, ghouls and giant skeletons of level 6) guard the trail down to Act 2: experience first,
    // from what the pass has that the party can take on (given up when nothing is left).
    // (Hunted on the monastery's side only: what the trail above holds is fought on the way down to Act 2.)
    Objective { ground: Ground::Below(CAR_MIDWAY), ..plain("gain experience in the Mountain Pass", "CRE_Main_A", Goal::Hunt, Done::GivenUp("gain experience in the Mountain Pass")) },
    // Under the monastery lies the githyanki crèche: its warriors are of level 5 and more and worth much, and on
    // the story's easiest difficulty of little life. Its two guards lock the gate behind them; the lever beside it
    // opens it, and the door behind leads in. (Hunted by what the party can take on, like anywhere; left when
    // nothing is.)
    plain("open the gate of the githyanki crèche", "CRE_Main_A", Goal::Use(CRECHE_GATE_LEVER), Done::Either(&Done::Opened(CRECHE_GATE), &Done::Either(&IN_CRECHE, &MONASTERY_DONE))),
    plain("enter the githyanki crèche", "CRE_Main_A", Goal::Use(CRECHE_WAY_IN), Done::Either(&IN_CRECHE, &MONASTERY_DONE)),
    Objective {
        ground: Ground::Around(CRECHE_WAYPOINT, CRECHE_WIDE),
        ..plain("gain experience in the githyanki crèche", "CRE_Main_A", Goal::Hunt, Done::GivenUp("gain experience in the githyanki crèche"))
    },
    // The crèche's last egg, for Lady Esther (Act1b_CRE_Hatchery.txt, Act1b_CRE_Exterior.txt; bg3.wiki "Steal a Githyanki
    // Egg"): its keeper is talked into parting with it (Persuasion 18, or the lie that his kith'rak sent for it, Deception 10),
    // which ends his watch over it and the claim of theft. (The guards at the crèche's gate on the way let nobody past who says
    // nothing: Lae'zel speaks for the party, or it is told that it has business with their commander.)
    Objective { optional: true, ..plain("go into the githyanki crèche for its last egg", "CRE_Main_A", Goal::Use(CRECHE_WAY_IN), Done::Either(&IN_CRECHE, &EGG_SETTLED)) },
    Objective {
        optional: true,
        guided: true,
        prefer: &[
            "sent me to bring it",
            "help you save the egg",
            "who were you expecting",
            "why risk its life",
            "give it to me",
            "my own flesh and blood",
            "somewhere safe",
            "why do you care",
            "lae'zel",
            "highest authority",
        ],
        avoid: &["omelette", "how much do you think", "steal an egg", "you're the weakling", "attack", "leave."],
        undo: &[HATCHERY_HOSTILE],
        ..plain("talk the hatchery's keeper out of the egg", "CRE_Main_A", Goal::Talk(EGG_KEEPER), Done::Either(&Done::Flag(EGG_GRANTED), &EGG_SETTLED))
    },
    Objective { optional: true, undo: &[HATCHERY_HOSTILE, EGG_DESTROYED], ..plain(TAKE_EGG, "CRE_Main_A", Goal::Take(GITH_EGG), EGG_SETTLED) },
    super::waypoints::CRECHE,
    Objective { passage: true, ..plain("leave the githyanki crèche", "CRE_Main_A", Goal::Use(CRECHE_WAY_OUT), Done::Far(CRECHE_WAYPOINT, CRECHE_WIDE)) },
    // (Back up from the monastery: the trail down to Act 2 starts above.)
    Objective { passage: true, ..plain("ride the cable car back up to the trail", "CRE_Main_A", Goal::Ride(CAR_LEVER, &[CAR_UP_LEVER, CAR_DOWN_LEVER]), Done::Above(CAR_MIDWAY)) },
    Objective {
        optional: true,
        prefer: &["here is the egg", "have the egg", "i have it", "githyanki egg", "egg"],
        avoid: &["destroyed", "owlbear", "keep it", "not giving", "attack", "crush", "kick", "upfront", "up front"],
        ..plain("hand Lady Esther the githyanki egg", "CRE_Main_A", Goal::Talk(ESTHER), Done::Either(&EGG_DELIVERED, &Done::Lacks(GITH_EGG)))
    },
    // The pass, before it is left for good.
    super::waypoints::CRAGS,
    super::waypoints::MONASTERY,
    plain("explore the Mountain Pass", "CRE_Main_A", Goal::Explore, Done::GivenUp("explore the Mountain Pass")),
    // (Every enemy left in it, for its experience.)
    plain("hunt down what is left in the Mountain Pass", "CRE_Main_A", Goal::Hunt, Done::GivenUp("hunt down what is left in the Mountain Pass")),
    // (Whoever a walk led into the crèche comes out of it by the same way before the road down: no walk leads from its
    // halls to the pass, a land away on the map.)
    plain("come out of the githyanki crèche before the road down", "CRE_Main_A", Goal::Use(CRECHE_WAY_OUT), Done::Far(CRECHE_WAYPOINT, CRECHE_WIDE)),
    // The Mountain Pass's way down into the Shadow-Cursed Lands (SCL_Main_A): Act 2.
    // (The trail passes undead that fell a party of level 3 every time it came by: the party goes rested, and
    // strikes down the two death shepherds first, giant skeletons that raise every ghoul felled beside them.)
    grow!("grow strong enough to leave the Mountain Pass", "CRE_Main_A", 6),
    Objective {
        needs: Some(&grown!("grow strong enough to leave the Mountain Pass", 6)),
        rested: true,
        focus: &DEATH_SHEPHERDS,
        ..plain("go down to the Shadow-Cursed Lands", "CRE_Main_A", Goal::Use("S_CRE_TeleporterToSCL02_45ddbbd7-9316-477a-8e37-1d11256b40f6"), Done::LeftLevel("CRE_Main_A"))
    },
];
