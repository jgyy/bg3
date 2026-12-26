//! The first act's stretch of the main line: the Nautiloid, the wilderness and its goblin camp, and the Mountain
//! Pass (the game's Act 1 and Act 1b).

use super::*;
use crate::play::story::explore::rooms;

pub(super) mod after;
pub(crate) mod fights;
pub(super) mod goblins;
pub(crate) mod grove;
pub(crate) mod nearest;
pub(crate) mod quests;
pub(super) mod side;
pub(crate) mod sweep;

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
/// Damays, who speaks for the two tieflings that caged Lae'zel by the crash site (Nymessa stands by with her bow).
const CAGER: &str = "S_CHA_CagerLaezel2_863d6788-5887-45c8-bafa-87128631904e";
/// Set once the two are talked into leaving her to the party: they walk off alive.
const CAGERS_LEFT: &str = "CHA_LaezelRecruitment_Event_TieflingsLeaveAlone_9cfe5720-e50c-8cae-cd23-f61aaf75499f";
/// Set once both of them are dead.
const CAGERS_DEAD: &str = "CHA_LaezelRecruitment_State_CagersAreDead_80d4178f-e95f-41dd-a17c-5f757481331f";
/// What tells the talk with them went wrong: they turned on the party, they did not believe the lie, they were left to take her away, or they
/// were talked into killing her.
const CAGERS_WRONG: &[&str] = &[
    "CHA_LaezelRecruitment_Event_TieflingsHostile_856bc630-9ad2-d2ed-db8c-7baafee77404",
    "CHA_LaezelRecruitment_Quest_FailedPersuasion_7549fc4a-2910-d780-6a3a-1265d0df3f12",
    "CHA_LaezelRecruitment_Event_TieflingsGetLaezel_5e8867b9-67e5-dc2d-934f-4471a25a5ddf",
    "CHA_LaezelRecruitment_Event_PersuadedKillLaezel_a3a395fa-8744-8e7b-0bd4-eaf0fee1736a",
];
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
    "ending you",
    "you're finished",
    "on your own",
    "not getting involved",
];
/// The flag set once all three are dead.
pub(crate) const LEADERS_DEAD: &str = "GOB_State_LeadersAreDead_a1c5b01f-4b7f-47ab-82b0-d24d9c6d8bc6";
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
/// The hunt of the crèche's halls.
const CRECHE_HUNT: &str = "gain experience in the githyanki crèche";
/// Whether the party is inside the crèche.
const IN_CRECHE: Done = Done::Near(CRECHE_WAYPOINT, CRECHE_WIDE);
/// When the party has no business at the monastery and in the crèche (any more): its hunt of the crèche is done with
/// (every fight the party can win is fought, for all the experience there is).
const MONASTERY_DONE: Done = Done::GivenUp("gain experience in the githyanki crèche");
/// When the way down to the crèche is behind the party for good: it has set foot in the crèche (or is done there). (Told by where the
/// party stood, the cable car and the crèche's gate were to be done again each time the shopping took the party up the trail to Lady
/// Esther, and it went to and fro by waypoint, the trader never reached, 2026-12-18.)
const PAST_THE_CAR: Done = Done::Either(&Done::SetFoot("CRE_GithDungeon"), &MONASTERY_DONE);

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
/// What talks its keeper out of the egg.
const TALK_KEEPER: &str = "talk the hatchery's keeper out of the egg";
/// The egg is with the party or with Lady Esther, or was given up, or its keeper's talk was (the rolls lost: nothing is taken without it, a theft
/// turns the crèche hostile; and the party that went in and out of the crèche's door, the egg never settled, 2026-12-19: "characters still going
/// back and forth the door").
const EGG_SETTLED: Done = Done::Either(&EGG_TAKEN, &Done::Either(&EGG_DELIVERED, &Done::Either(&Done::GivenUp(TAKE_EGG), &Done::GivenUp(TALK_KEEPER))));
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
/// The mind-drain machine's lever that sets its captives on whoever pulls it.
const DRAIN_HOSTILE_LEVER: &str = "S_TUT_TransformChamber_Lever_001_7dff92d1-6954-434a-a336-dd3933782314";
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
/// The key of the counsellor's door, in the pack of the innkeeper who lies dead at the west end of the inn (Act1_PLA_TavernInvestigation.txt).
const INN_KEY: &str = "S_PLA_TavernInvestigation_DesireDoorKey_c8feace1-e292-4fb9-bb98-2bae35020fc5";
/// Whether the party holds the key of the counsellor's door.
const HAS_INN_KEY: Done = Done::Held(INN_KEY);
/// The great barrel that stands where the counsellor jumps down to.
const INN_BARREL: &str = "S_PLA_ObstructionBoulder_37482bca-5618-4877-a70f-82f0cdb6ceb3";
/// The jammed door between the halves of the burning inn's upper floor.
const DESIRE_DOOR2: &str = "S_PLA_TavernInvestigation_DesireDoor2_e6b2f9ca-a59b-4842-8c1b-1b6499b884f7";
/// The burnt door of the room Benryn lies in, in the south.
pub(crate) const INN_DOOR: &str = "S_PLA_TavernInvestigation_RoomDoor3_9fff6aeb-8bd1-43bd-b215-ef218729e0b1";
/// Whether the counsellor was got out, or the inn burnt down. (Not the flag of their being out, which goes on and
/// off as they walk about.)
const INN_OVER: Done =
    Done::Either(&Done::Flag("GLO_Desire_State_FreedInAct1_1c35d0f4-4a04-4153-9310-19b5e87f3c92"), &Done::Flag("PLA_TavernInvestigation_State_BurntDown_ad34c392-4499-402c-ae51-8c3d40985f8b"));
/// The flags that tell the counsellor stands in a place where the burning inn's end spares them (they go on and off as they walk about).
const INN_FREED_NOW: [&str; 2] = ["PLA_Desire_State_Freed_1c015349-190c-d49f-1d93-227886976509", "PLA_Desire_State_Freed2_46dbc8ef-61fa-42c4-bc89-4a8f53d53e5b"];
/// The burning inn as an objective to ask about, done once the counsellor is out or the inn burnt down.
const INN_PROBE: Objective = plain("the burning inn is over", "WLD_Main_A", Goal::Explore, INN_OVER);
/// How near the burning inn the host is for it to hold the party, in metres.
const INN_HOLD_NEAR: f64 = 150.0;
/// The middle of the burning inn's inner trigger (`BurnDownTrigger_Inner`): the inn is set to burn down once somebody of the party has been in it.
const INN_INNER: crate::bridge::osi::Pos = [-81.7, 37.6, 612.3];
/// How near that middle the host is, in metres, for the inn to be counted as entered.
const INN_INNER_NEAR: f64 = 14.0;

/// The flag the game sets when somebody of the party first enters the inn's inner trigger: the inn is primed to burn down from then on
/// (`DB_PLA_TavernInvestigation_PrimeForFire`, with it) when the party leaves, rests long or leaves the land.
const INN_PRIMED: &str = "PLA_Tavern_Knows_Burning_f1d6e5cf-e8d4-4095-a6ef-17dfcd4521b0";

/// Whether the burning inn holds the party: the counsellor alive in it, not out, the inn not burnt down yet, and the host about the place. The
/// inn burns down, killing them, when the party goes from it, takes a long rest or leaves the land (`PROC_PLA_BurnDownTavern`): no fast travel is
/// made, no journey to camp, no rest, till they are out. (The party went to camp for a companion at the very moment the counsellor's door
/// was open, and the counsellor was lost three times running, 2026-12-18.)
pub(crate) fn inn_holds(player: &mut crate::play::Player, host: &str) -> Result<bool, crate::bridge::BridgeError> {
    if player.state.level.as_deref() != Some("WLD_Main_A") {
        return Ok(false);
    }
    let (Some(there), Some(here)) = (player.bridge.position(FLORRICK)?, player.bridge.position(host)?) else { return Ok(false) };
    // (Held only once the inn is entered: before it, the party rests and travels as it likes. The game itself notes the entering, in a flag a
    // save keeps: the party loaded back into the yard at one hit point, and took the long rest that burnt the inn down, 2026-12-18.)
    player.story.inn_entered |= crate::bridge::osi::flat_distance(here, INN_INNER) < INN_INNER_NEAR || player.bridge.flag(INN_PRIMED, "NULL_00000000-0000-0000-0000-000000000000")?;
    if !player.story.inn_entered || crate::bridge::osi::flat_distance(here, there) > INN_HOLD_NEAR || player.bridge.is("IsDead", FLORRICK)? {
        return Ok(false);
    }
    let level = player.state.level.clone().unwrap_or_default();
    if super::progress::done(player, host, &level, &INN_PROBE)? {
        return Ok(false);
    }
    for flag in INN_FREED_NOW {
        if player.bridge.flag(flag, "NULL_00000000-0000-0000-0000-000000000000")? {
            return Ok(false);
        }
    }
    // (Not for ever: a rescue that cannot be made is given up after a while, the counsellor lost, and the party goes on.)
    Ok(player.story.upkeep.inn_since.get_or_insert_with(std::time::Instant::now).elapsed() < INN_HOLD_MAX)
}

/// How long the burning inn holds the party at the most.
const INN_HOLD_MAX: std::time::Duration = std::time::Duration::from_secs(20 * 60);

/// Whether `at` lies in the yard and the buildings of the burning inn (Waukeen's Rest): where walls learnt from the party's moves at once, which were
/// loads, are forgotten.
pub(crate) fn in_inn_yard(at: [f64; 3]) -> bool {
    (-95.0..=-40.0).contains(&at[0]) && (590.0..=620.0).contains(&at[2])
}

/// Whether the objective of this name is one of the burning inn's.
pub(crate) fn inn_named(name: &str) -> bool {
    name.contains("burning inn") || name.contains("counsellor") || name.contains("innkeeper") || name.contains("Benryn")
}

/// Whether `o` is one of the objectives of the burning inn (what holds the party only once the inn is entered, [`inn_holds`]). (The burnt door before Benryn was none by its name: it was
/// passed over, he was freed by the other door, and burned, 2026-12-24.)
pub(crate) fn inn_objective(o: &Objective) -> bool {
    o.level == "WLD_Main_A" && inn_named(o.name)
}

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
pub(crate) const CAVE_IN_CLEARED: &str = "UND_DuergarCamp_State_CaveInCleared_e0d8a48b-e0cf-4cc8-96bc-b637b79ce9bd";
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
        // (The second night's talk, CAMP_OwlbearCub_CRD_2: the wound tended is what keeps it.)
        "let me see",
        "hold still. i'll make it better",
        "come here. i'll clean it for you",
        "i can help you. just stay calm",
        "go on, then. you're all better",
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
/// Set on whoever met the squirrel, by her greeting: met once, she has only "What did I tell you? Clear out!" for them after.
const SQUIRREL_MET: &str = "DEN_Squirrel_HasMet_7d5747f1-8f79-12b6-108d-959defe0da09";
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
/// Set once Barth's quarrel with Meli is over, however it ended; and set then if she got away with the locket (she runs to her stash in
/// the tieflings' hideout and puts it there, Act1_DEN_Thieflings_Pickpockets.txt:549-554).
const LOCKET_QUARREL: (&str, &str) =
    ("DEN_Thieflings_State_AfterRobberKidConfront_081b5119-aa6c-8b1e-b321-d622cbe162d7", "DEN_Thieflings_Event_RobberKidSucceeded_32a8833a-dc7b-4a32-b4f5-5cefea340b5f");
/// Set once Barth has his locket back from the party.
const LOCKET_RETURNED: &str = "DEN_Thieflings_Event_ItemReturned_6c915bf1-176e-8c98-4804-b1b841bfe6ae";
/// Benryn, pinned under a beam in the burning inn.
pub(crate) const BENRYN: &str = "S_PLA_StuckHalfElf_5fcc3167-5a0c-41e7-b44c-d629d34370cb";
/// Set once the beam is off Benryn (they then make their own way out).
const BENRYN_FREED: &str = "PLA_StuckHalfElf_State_Freed_b45d2b7b-a865-4612-8138-e19c7ae17044";
/// The inner door of the chapel in the Overgrown Ruins, about (-178, -330), and the hunt of the looters behind it.
const SANCTUM_DOOR: &str = "S_CHA_FL1_InnerSanctumDoor_6d33d273-9582-4242-b7f5-fe68c0de6f78";
/// See [`SANCTUM_DOOR`].
const LOOTERS: &str = "fight the looters in the chapel";
/// One of them.
const LOOTER: &str = "S_CHA_FL1_BanditSanctum_f0945b85-3cfe-4312-b49a-3741b1f0bfc7";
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
/// Zevlor, the tieflings' leader: the goblin hunt's reward is handed over in his talk (`Act1_DEN_TieflingRefugees.txt`).
pub(in crate::play::story::walkthrough) const ZEVLOR: &str = "S_DEN_TieflingLeader_475200ee-cc3c-4dbe-84b1-1820c02ea26a";
/// Set once the reward for the goblin hunt was offered.
const HUNT_REWARD_OFFERED: &str = "DEN_TieflingRefugees_Quest_HuntRewardOffered_96430a31-db3e-976c-5369-896db4aa3bea";
/// Set where Withers was met, and the flag he carries while he is in the camp: he walks out of his tomb as soon as the party sets
/// foot in the goblins' camp, and the lid is a plain one from then on.
const JERGAL_MET: (&str, &str) = ("GLO_Jergal_HasMet_c8c4ec60-7a6a-4ab6-a6f8-3e6b75df1bc6", "CAMP_GLO_State_InCamp_161b7223-039d-4ebe-986f-1dcd9a66733f");
/// Whether the snake had the child.
const ARABELLA_DIED: &str = "DEN_ShadowDruid_State_KidDied_5b5de896-e733-47ae-81df-85a4b25ebfd1";
/// Set once Karlach turns on the party (`Act1_PLA_KarlachRecruitment.txt`).
const KARLACH_HOSTILE: &str = "PLA_KarlachRecruitment_Event_KarlachHostile_cb16919b-08da-485c-a9df-7911ba1572d1";
/// Set as Wyll, met at the grove, tells Karlach, the party's leader, that he will come for her.
const WYLL_THREATENED: &str = "Wyll_Recruitment_Event_ThreatenedKarlach_dae4c6fe-2a15-0050-916e-fb31bb15cab5";
/// Set as Wyll goes his own way after that night.
const WYLL_LEFT: &str = "ORI_WyllConfrontation_State_WyllLeft_9d982de1-c1dd-d766-8626-9c7a598f4c90";
/// The night he comes for her.
const WYLLS_NIGHT: &str = "sleep for the night Wyll comes for Karlach";
/// Set once she leaves the confrontation with him in anger.
const KARLACH_LEFT_HOSTILE: &str = "ORI_WyllConfrontation_State_KarlachLeftHostile_7571e7ce-ed9c-4495-a8c7-1bba1fc01c74";
/// Whom the helm's fight is fought against for their experience, in order: the weak devils (a blow each), then Commander Zhalk while the mind flayer is at him (on
/// Explorer he has 105 hit points of his 150, bg3.wiki/wiki/Commander_Zhalk), and the mind flayer, who turns on the party as soon as he has fallen
/// (TUT_Helm.txt).
const HELM_DEVILS: &[&str] = &[
    "S_TUT_Helm_Devil_000_1650c758-c9c2-d487-387d-22a269fd7918",
    "S_TUT_Helm_Devil_001_8262153a-b469-d119-2041-8316e0648ae0",
    "S_TUT_Helm_Devil_003_139971a8-86c5-4ee9-b201-18da4a2cb0ed",
    "S_TUT_Helm_DevilBackUp_001_c6b3a323-d7cf-4b02-8a21-fefeaf3e7a0a",
    "S_TUT_Helm_DevilBackUp_002_4afad8cc-436e-4d16-8b33-7e59a470d4a8",
    "S_TUT_Helm_DevilBackUp_003_a73bd45a-99b6-4486-a280-846ddd586b78",
    "S_TUT_Helm_Devil_005_ed103005-fd71-457d-ae6c-39654bbd8f2e",
    "S_TUT_Helm_MindFlayer_22a400ec-5f01-4659-82e1-aed0b203c846",
    "S_TUT_Helm_BackUpCambion_002_5a7d3c96-3b98-4601-85ba-67f6bea52959",
    "S_TUT_Helm_BackUpCambion_001_dfd44248-1212-4eb9-a6b4-8d7335ad57f7",
];

/// The stretch's beginning, in order: the Nautiloid, the company, the grove's gate and the child the druids hold.
pub(super) const LINE: &[Objective] = &[
    // The Nautiloid: the experience (and help) it holds before the helm, from which nothing leads back. (Room by room, so that no walk goes back: `explore::rooms`.)
    plain(rooms::PODS, "TUT_Avernus_C", Goal::Explore, Done::GivenUp(rooms::PODS)),
    Objective {
        optional: true,
        // (Never left for want of a walk from the first room: the lab's doors open later, and nothing leads back once the ship has crashed.)
        stays: true,
        // (Once out, the brain asks to come along: "All right, let's go." Never a bare "help": it picked "I helped you once, but
        // that's all I can do", which turns the brain away, kills it by the story, and sent the party back to the same roll for ever.)
        // (The Dark Urge alone may "imagine a brain full of holes" once it is out: the first answer offered, it crippled the brain, 2026-12-23.)
        prefer: &["prise", "extraction", "spare the creature", "let's go", "free", "pull", "remove"],
        avoid: &["destroy", "break", "kill", "mutilate", "crush", "stab", "leave", "attack", "full of holes", "i helped you once", "not with you"],
        // (A roll failed and the brain damaged: taken back. Not `TUT_Lab_State_TryKillBrain`: it is set when the brain comes out
        // whole too, the body it leaves dying of it.)
        undo: &["TUT_Lab_State_LobotomizedBrain_d303b55f-b9b1-4acc-b052-26622a337867"],
        ..plain("free the brain in the laboratory", "TUT_Avernus_C", Goal::Talk(DEVOURER_VICTIM), Done::Flag(US_FOLLOWS))
    },
    plain(rooms::LABORATORY, "TUT_Avernus_C", Goal::Explore, Done::GivenUp(rooms::LABORATORY)),
    plain(rooms::DECK, "TUT_Avernus_C", Goal::Explore, Done::GivenUp(rooms::DECK)),
    // (Done too once the pod is open: the console swallows the rune. Taken, set in and the pod opened, the rune was sought again
    // while Shadowheart was not yet asked along, and given up as not there, 2026-12-17.)
    Objective {
        optional: true,
        stays: true,
        ..plain(
            "take the pod's rune",
            "TUT_Avernus_C",
            Goal::Take(POD_RUNE),
            Done::Either(&Done::Held(POD_RUNE), &Done::Either(&Done::Flag(SHADOWHEART_OUT), &Done::Either(&Done::InParty(SHADOWHEART), &Done::Dead(SHADOWHEART)))),
        )
    },
    plain(rooms::EAST, "TUT_Avernus_C", Goal::Explore, Done::GivenUp(rooms::EAST)),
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
    // (The "Free" lever only has them spoken of: the two stay in their seats, their minds drained, and die with the ship. The lever beside it sets them on the party, for ten points of
    // experience a head: "i wanted prologue to be fully explored thanks and maximise exp gain", the user, 2026-12-24.)
    Objective {
        optional: true,
        stays: true,
        once: true,
        ..plain("fight the captives the mind-drain machine sets loose", "TUT_Avernus_C", Goal::UseOnce(DRAIN_HOSTILE_LEVER), Done::Flag(DRAIN_MACHINE_GONE))
    },
    // What is left of the ship is walked before the helm: nothing leads back to it once it has crashed (the crash site, the beach,
    // is the wilderness's, and explored with it).
    plain("explore the Nautiloid", "TUT_Avernus_C", Goal::Explore, Done::GivenUp("explore the Nautiloid")),
    // The Nautiloid (TUT_Helm.txt): using the helm's control panel (the transponder) starts the crash.
    Objective {
        in_combat: Some("TUT_Helm"),
        // (All are fought for their experience, the user's wish, 2026-12-23: "eat up all possible exp there", and 2026-12-24: "maximise exp gain": with the devils, Zhalk and the mind
        // flayer dead by the 7th round and nobody hurt, the party was 42 points short of the second level, which the two cambions have. They come last, and one of the party
        // makes for the transponder in time (the ship crashes as the 16th round begins): see `combat::closing::helm`, asked from the 8th on.)
        focus: HELM_DEVILS,
        after_round: 8,
        // ("If you really tried all form of strategy really cannot defeat everyone then just farm whatever you can and move on", the user, 2026-12-26.)
        yields: &["BackUpCambion"],
        spare: &["Helm_Dead_"],
        ..plain("use the Nautiloid's transponder", "TUT_Avernus_C", Goal::Use("S_TUT_Helm_ControlPanel_bcbba417-6403-40a6-aef6-6785d585df2a"), Done::LeftLevel("TUT_Avernus_C"))
    },
    // The crash site (WLD_Main_A): three companions for a party of four.
    Objective { prefer: RECRUIT, ..plain("recruit Shadowheart", "WLD_Main_A", Goal::Talk(SHADOWHEART), SHADOWHEART_JOINED) },
    // Act1_CHA_LaezelRecruit.txt: the two tieflings who caged her (Damays and Nymessa) are sent off alive, never fought (the user, 2026-12-20: "when freeing
    // laezel in act 1, try to avoid killing the 2 tieflings who trapped her"): the lie that she is dangerous and best left to the party sets
    // `TieflingsLeaveAlone`, and they walk away (the answers are the scene's own, in `dialog::scenes::SCENES`). A lie they did not believe, a
    // blow, or her handed over to them is taken back by the save made as this step began, and the lie told again; given up after the tries
    // `undo` has, the cage is broken as before.
    Objective {
        optional: true,
        undo: CAGERS_WRONG,
        ..plain(
            "send the tieflings away from Lae'zel's cage",
            "WLD_Main_A",
            Goal::Talk(CAGER),
            Done::Either(&Done::Flag(CAGERS_LEFT), &Done::Either(&LAEZEL_JOINED, &Done::Either(&Done::Destroyed(LAEZEL_CAGE), &Done::Flag(CAGERS_DEAD)))),
        )
    },
    // (The cage's bottom is broken to let her down.)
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
    Objective {
        rested: true,
        ..plain(
            "drive the goblin raid off the grove's gate",
            "WLD_Main_A",
            Goal::Reach("S_DEN_ApproachingGatesVB_211654fb-d641-4d84-a8f6-52b32de8320a", 4.0),
            Done::Flag("DEN_RaidingParty_Quest_GoblinRaidOver_98712d90-c46b-20c4-c4df-02c0117e85a5"),
        )
    },
    // Act1_DEN_WyllRecruitment.txt: after the fight at the gate Wyll stands inside the grove, by the tieflings'
    // cave, and is asked along there. Before Karlach, and before the Mountain Pass: he leaves the grove for good
    // when she is recruited first, and when the pass is entered without him.
    grow!("grow to level 2 for the grove", "WLD_Main_A", 2),
    Objective {
        needs: Some(&grown!("grow to level 2 for the grove", 2)),
        prefer: COMPANY,
        avoid: COMPANY_AVOID,
        ..plain("recruit Wyll", "WLD_Main_A", Goal::Talk(WYLL), Done::Either(&Done::Flag(ON_THE_TEAM[1]), &Done::Flag(WYLL_THREATENED)))
    },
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
];

/// The wild country around the grove, up to Karlach: after the grove's own stretch in the line.
pub(super) const WILDS: &[Objective] = &[
    // The burning inn at Waukeen's Rest (Act1_PLA_TavernInvestigation.txt): Counsellor Florrick is shut in upstairs.
    // The counsellor's way out is cleared first (nothing sends them on again once it is shut): the rubble in the
    // entrance, and a great barrel where the counsellor jumps down to ("We can talk when you get me out of here!").
    // Then up: a door on the way is jammed by the fire and gives way only to blows, and the locked door of the
    // counsellor's room, used, brings on a talk in which it is broken down. Gone to at once: the inn burns down as
    // soon as the party leaves. (The whole party goes in, chained as everywhere: the host went alone, the others were unlinked in the yard forty metres off and gone back for between
    // the one step and the next: "dont separate the party thanks", the user, 2026-12-24.)
    // (The rubble used brings on the Flaming Fists' talk, where Wyll's "you heard her" pushes it down with no roll, else a roll of strength
    // (bg3.wiki, Rescue the Grand Duke); struck at, it stood half a minute, 2026-12-17. Struck only where that came to nothing.)
    Objective {
        optional: true,
        stays: true,
        prefer: &["you heard her", "push against", "onward", "push!"],
        ..plain("push the rubble out of the burning inn's door", "WLD_Main_A", Goal::Use(INN_RUBBLE), Done::Either(&Done::Flag(INN_RUBBLE_GONE), &INN_OVER))
    },
    Objective { optional: true, stays: true, ..plain("clear the way into the burning inn", "WLD_Main_A", Goal::Attack(INN_RUBBLE), Done::Either(&Done::Flag(INN_RUBBLE_GONE), &INN_OVER)) },
    Objective { optional: true, stays: true, ..plain("smash the barrel in the counsellor's way", "WLD_Main_A", Goal::Attack(INN_BARREL), Done::Either(&Done::Destroyed(INN_BARREL), &INN_OVER)) },
    // The key of the counsellor's door lies in the pack of the innkeeper, dead at the inn's west end: taken first, the door gives way to it with no
    // roll and no blow (without it the door was used four times and nothing came of it, and the party stood in the fire by it, 2026-12-18). Only after the
    // rubble and the barrel are cleared: the way to the innkeeper leads through the inn, and the key was walked towards from the yard in vain.
    Objective { optional: true, stays: true, braves: true, ..plain("take the innkeeper's key to the counsellor's door", "WLD_Main_A", Goal::Take(INN_KEY), Done::Either(&HAS_INN_KEY, &INN_OVER)) },
    // Benryn, the half-elf pinned under a beam in the same inn (Act1_PLA_TavernInvestigation_Surroundings.txt): the inn's end is his, as it is the counsellor's.
    // Before the counsellor: whichever door of his room gives way first sets it on fire (`PROC_PLA_Tavern_StartCollapse`), and he, five hit points in all, is
    // dead a quarter of a minute later ("i think someone ally died fix it", the user, 2026-12-23). By the burnt door in the south, struck down by all: he lies
    // three metres behind it ([`super::super::strikes::beam`]), and once it is down (`Door3Destroyed`) he makes his own way out, by a passage with no fire in it. Freed by
    // the door in the north he asks to be led, and burned to death following the party through the flames. At the game's own pace till he is out.
    Objective {
        optional: true,
        stays: true,
        braves: true,
        ..plain("break down the burnt door before Benryn", "WLD_Main_A", Goal::Attack(INN_DOOR), Done::Either(&Done::Destroyed(INN_DOOR), &Done::Either(&Done::Flag(BENRYN_FREED), &INN_OVER)))
    },
    Objective {
        optional: true,
        stays: true,
        braves: true,
        hurried: true,
        prefer: &["lift the wreckage", "grip the wreckage", "the door's that way", "on your own", "lift", "pull", "help", "free"],
        avoid: &["leave", "abandon", "kill", "ignore", "pretend"],
        // (Done once the beam is off. By where the host stood near the spot Benryn runs to, it came and went with each step
        // of the walk after the counsellor, and the party turned back and forth between the two.)
        ..plain("free Benryn from the beam in the burning inn", "WLD_Main_A", Goal::Talk(BENRYN), Done::Either(&Done::Flag(BENRYN_FREED), &INN_OVER))
    },
    // The door, used with the key in the pack, unlocks (the door's talk, with its rolls, is for those without one).
    Objective {
        optional: true,
        stays: true,
        braves: true,
        prefer: &["unlock", "open"],
        ..plain("unlock the counsellor's door with the innkeeper's key", "WLD_Main_A", Goal::Use(FLORRICK_DOOR), Done::Either(&Done::Opened(FLORRICK_DOOR), &INN_OVER))
    },
    Objective {
        optional: true,
        stays: true,
        braves: true,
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
        stays: true,
        braves: true,
        ..plain("break down the counsellor's door", "WLD_Main_A", Goal::Attack(FLORRICK_DOOR), Done::Either(&Done::Destroyed(FLORRICK_DOOR), &INN_OVER))
    },
    // (The counsellor is out once past the entrance; the host stays by them till then.)
    // (Spoken to, not stood by: the talk once they are out is what sets the inn over, and the host stood ten metres off in the fire, with no way to them, 2026-12-18.)
    Objective { optional: true, stays: true, braves: true, ..plain("see the counsellor out of the burning inn", "WLD_Main_A", Goal::Talk(FLORRICK), INN_OVER) },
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
    // (Her answers are the grove's scene `General_Squirrel`, whatever is pursued when she speaks. Done too once the host has met her: the
    // talk is had once, and the host's own is spent; the squirrel was sought and given up for the rest of the day, 2026-12-18.)
    Objective {
        optional: true,
        avoid: &["punch", "kill", "attack", "punt", "kick", "hit", "stomp", "squash", "i'm leaving", "you win"],
        ..plain("make friends with the squirrel Timber", "WLD_Main_A", Goal::Talk(SQUIRREL), Done::Either(&Done::Flag(SQUIRREL_FRIEND), &Done::Flag(SQUIRREL_MET)))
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
    // (Her talk is the quarrel with Barth and nothing else: after it she has no word of the locket, "I'm waiting on someone" or "get
    // lost". Done once the quarrel is over, or with Barth dead: talked to twice for nothing, and stood by for 15 s, three times on
    // 2026-12-18, Barth having his locket back since the quarrel and lying dead with it since the tieflings left.)
    Objective {
        optional: true,
        prefer: &["give it back", "return", "give the locket", "give him", "persuade", "convince", "please"],
        avoid: &["threaten", "intimidate", "kill", "attack", "keep it", "steal"],
        ..plain("get the locket back from the kid Meli", "WLD_Main_A", Goal::Talk(MELI), Done::Either(&Done::Held(LOCKET), &Done::Either(&Done::Flag(LOCKET_QUARREL.0), &Done::Dead(BARTH))))
    },
    // (Got away with it, she leaves it in her stash in the hideout: it is taken from there, bg3.wiki, Barth.)
    Objective {
        optional: true,
        needs: Some(&Done::Flag(LOCKET_QUARREL.1)),
        ..plain("take Barth's locket from Meli's stash", "WLD_Main_A", Goal::Take(LOCKET), Done::Either(&Done::Held(LOCKET), &Done::Either(&Done::Flag(LOCKET_RETURNED), &Done::Dead(BARTH))))
    },
    Objective {
        optional: true,
        prefer: &["give", "here", "return", "locket", "found"],
        avoid: &["keep", "kill", "attack", "intimidate", "threaten"],
        ..plain("give the locket back to Barth", "WLD_Main_A", Goal::Talk(BARTH), Done::Either(&Done::Lacks(LOCKET), &Done::Dead(BARTH)))
    },
    // The Dank Crypt's tomb of Jergal (Act1_CHA_Chapel.txt, GLO_Jergal.txt): Withers, the camp's reviver, is freed by
    // opening the side chamber, putting the five skeletons it wakes down, and opening the lid; he comes to the camp a
    // rest later.
    // (The flag of the open chamber is cleared as the lid is opened: the button was pressed four times more for it, 2026-12-24.)
    Objective { optional: true, ..plain("open the crypt's secret chamber", "WLD_Main_A", Goal::Use(JERGAL_BUTTON), Done::Either(&Done::Flag(JERGAL_ROOM_OPEN), &Done::Flag(CRYPT_SKELETONS_DOWN))) },
    Objective { optional: true, rested: true, focus: &[CRYPT_SKELETON], ..plain("put down the crypt's skeletons", "WLD_Main_A", Goal::Attack(CRYPT_SKELETON), Done::Flag(CRYPT_SKELETONS_DOWN)) },
    Objective {
        optional: true,
        avoid: &["attack", "strike", "fight", "kill"],
        ..plain("open Jergal's tomb", "WLD_Main_A", Goal::Use(JERGAL_LID), Done::Either(&Done::Flag(JERGAL_SPOKEN), &Done::Either(&Done::Flag(JERGAL_MET.0), &Done::On(JERGAL_MET.1, WITHERS))))
    },
    // (The looters behind the chapel's inner door, a floor above the tomb, while the party is there.)
    Objective { optional: true, ground: Ground::Around(SANCTUM_DOOR, 45.0), ..plain(LOOTERS, "WLD_Main_A", Goal::Hunt, Done::Either(&Done::GivenUp(LOOTERS), &Done::Dead(LOOTER))) },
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
    // (With Karlach the leader Wyll does not come along at the grove: he knows her for the devil he hunts, stays his blade for the children's sake and "won't be far behind". A night after, he
    // stands in the camp (`CAMP_WyllConfrontation_NotRecruited_CFM`), sees the truth and is asked along. Talked to at the grove twelve times: "now stuck talking to wyll", the user, 2026-12-24.)
    Objective { optional: true, needs: Some(&Done::Flag(WYLL_THREATENED)), ..plain(WYLLS_NIGHT, "WLD_Main_A", Goal::Nights, Done::Either(&Done::Flag(ON_THE_TEAM[1]), &Done::Flag(WYLL_LEFT))) },
];

/// The way out of the wild country, and the Mountain Pass up to the githyanki crèche.
pub(super) const EXIT_A: &[Objective] = &[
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
    plain("free the cable car's lever", "CRE_Main_A", Goal::TryEach(CAR_UP_LEVER), Done::Either(&Done::Flag(CAR_FREE), &Done::Either(&Done::Below(CAR_MIDWAY), &PAST_THE_CAR))),
    plain(
        "ride the cable car down to the monastery",
        "CRE_Main_A",
        Goal::Ride(CAR_LEVER, &[CAR_UP_LEVER, CAR_DOWN_LEVER]),
        Done::Either(&Done::Below(CAR_MIDWAY), &Done::Either(&Done::GivenUp("free the cable car's lever"), &PAST_THE_CAR)),
    ),
    // Its undead (a ghast, ghouls and giant skeletons of level 6) guard the trail down to Act 2: experience first,
    // from what the pass has that the party can take on (given up when nothing is left).
    // (Hunted on the monastery's side only: what the trail above holds is fought on the way down to Act 2.)
    Objective { ground: Ground::Below(CAR_MIDWAY), ..plain("gain experience in the Mountain Pass", "CRE_Main_A", Goal::Hunt, Done::GivenUp("gain experience in the Mountain Pass")) },
];

/// The way into the githyanki crèche under the monastery, and its traders.
pub(super) const CRECHE_IN: &[Objective] = &[
    // Under the monastery lies the githyanki crèche: its warriors are of level 5 and more and worth much, and on
    // the story's easiest difficulty of little life. Its two guards lock the gate behind them; the lever beside it
    // opens it, and the door behind leads in. (Hunted by what the party can take on, like anywhere; left when
    // nothing is.)
    plain("open the gate of the githyanki crèche", "CRE_Main_A", Goal::Use(CRECHE_GATE_LEVER), Done::Either(&Done::Opened(CRECHE_GATE), &Done::Either(&IN_CRECHE, &PAST_THE_CAR))),
    plain("enter the githyanki crèche", "CRE_Main_A", Goal::Use(CRECHE_WAY_IN), Done::Either(&IN_CRECHE, &PAST_THE_CAR)),
    // (The crèche's quartermistress sells until the crèche turns on the party; Lady Esther stands on the trail up: see `EXIT_B`.)
    Objective { optional: true, ..plain("buy from the crèche's quartermistress", "CRE_Main_A", Goal::Shop(shops::CRECHE), Done::GivenUp("buy from the crèche's quartermistress")) },
];

/// The crèche's hunt, and its last egg.
pub(super) const CRECHE_EGG: &[Objective] = &[
    Objective { ground: Ground::Around(CRECHE_WAYPOINT, CRECHE_WIDE), ..plain(CRECHE_HUNT, "CRE_Main_A", Goal::Hunt, Done::GivenUp(CRECHE_HUNT)) },
    // The crèche's last egg, for Lady Esther (Act1b_CRE_Hatchery.txt, Act1b_CRE_Exterior.txt; bg3.wiki "Steal a Githyanki
    // Egg"): its keeper is talked into parting with it (Persuasion 18, or the lie that his kith'rak sent for it, Deception 10),
    // which ends his watch over it and the claim of theft. (The guards at the crèche's gate on the way let nobody past who says
    // nothing: Lae'zel speaks for the party, or it is told that it has business with their commander.)
    Objective { optional: true, ..plain("go into the githyanki crèche for its last egg", "CRE_Main_A", Goal::Use(CRECHE_WAY_IN), Done::Either(&IN_CRECHE, &EGG_SETTLED)) },
    // (Its waypoint first, in the main corridor with no acid on the way to it: found before anyone wades, 2026-12-19.)
    super::waypoints::CRECHE,
    // (The lake of acid lies between the party and the keeper: crossed whole, every member at 70% or more, rested first; the walk was walled off
    // from the map before and ended 32 m short, 2026-12-19.)
    Objective {
        optional: true,
        guided: true,
        braves: true,
        rested: true,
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
        ..plain(TALK_KEEPER, "CRE_Main_A", Goal::Talk(EGG_KEEPER), Done::Either(&Done::Flag(EGG_GRANTED), &EGG_SETTLED))
    },
    // (The host alone takes it, the others wait where the keeper stands on the dry cliff; and not at all where the keeper's talk was given up: a
    // theft turns the crèche hostile.)
    Objective { optional: true, braves: true, alone: true, apart: true, unsaved: true, undo: &[HATCHERY_HOSTILE, EGG_DESTROYED], ..plain(TAKE_EGG, "CRE_Main_A", Goal::Take(GITH_EGG), EGG_SETTLED) },
];

/// The way out of the crèche, and the road down to the Shadow-Cursed Lands.
pub(super) const EXIT_B: &[Objective] = &[
    Objective { passage: true, ..plain("leave the githyanki crèche", "CRE_Main_A", Goal::Use(CRECHE_WAY_OUT), Done::Far(CRECHE_WAYPOINT, CRECHE_WIDE)) },
    // (Back up from the monastery: the trail down to Act 2 starts above.)
    Objective { passage: true, ..plain("ride the cable car back up to the trail", "CRE_Main_A", Goal::Ride(CAR_LEVER, &[CAR_UP_LEVER, CAR_DOWN_LEVER]), Done::Above(CAR_MIDWAY)) },
    Objective {
        optional: true,
        prefer: &["here is the egg", "have the egg", "i have it", "githyanki egg", "egg"],
        avoid: &["destroyed", "owlbear", "keep it", "not giving", "attack", "crush", "kick", "upfront", "up front"],
        ..plain("hand Lady Esther the githyanki egg", "CRE_Main_A", Goal::Talk(ESTHER), Done::Either(&EGG_DELIVERED, &Done::Lacks(GITH_EGG)))
    },
    Objective { optional: true, ..plain("buy from the trader of the monastery's trail", "CRE_Main_A", Goal::Shop(shops::TRAIL), Done::GivenUp("buy from the trader of the monastery's trail")) },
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
    // (Short of the sixth level at the road down, with nothing left in the pass: back to the wild country by the map, once, for all it
    // still holds, its lands explored to the last; its road to the pass, the line's last step there, brings the party back. The user,
    // 2026-12-18: "impossible to have nothing left to do ... i want all these fully explored surely can hit next level".)
    // (A side matter of the line's: one that needs what does not hold yet stops the line, and stood the party at the pass, 2026-12-18.)
    Objective {
        once: true,
        optional: true,
        needs: Some(&Done::GivenUp(super::progress::SHORT_AT_THE_PASS)),
        ..plain("go back to the wild country for all it still holds", "CRE_Main_A", Goal::Travel("Blighted Village"), Done::Either(&Done::LeftLevel("CRE_Main_A"), &Done::PartyLevel(6)))
    },
    // (The mark of that sweep, kept across runs as a one-time objective that never comes up: see `progress::SWEPT_ACT_ONE`.)
    Objective { once: true, optional: true, needs: Some(&Done::Level(99)), ..plain(super::progress::SWEPT_ACT_ONE, "CRE_Main_A", Goal::Hunt, Done::Level(99)) },
    // (Once the party's level is made, the first act's quests given up are taken up again before the way down, the party back in the wild country by
    // the map: see `progress::SWEPT_ACT_ONE`.)
    Objective {
        once: true,
        optional: true,
        needs: Some(&Done::GivenUp(super::progress::SWEPT_ACT_ONE)),
        ..plain(super::progress::BACK_FOR_LOOSE_ENDS, "CRE_Main_A", Goal::Travel("Blighted Village"), Done::LeftLevel("CRE_Main_A"))
    },
    // (The seventh where the act has it to give, the crèche's warriors the most of it: "so close to level 7 go farm it all in act 1", 2026-12-25. Short of that alone the
    // act is gone over once more and no oftener: see `progress::taken_up_again`.)
    grow!("grow strong enough to leave the Mountain Pass", "CRE_Main_A", 7),
    Objective {
        needs: Some(&grown!("grow strong enough to leave the Mountain Pass", 7)),
        rested: true,
        focus: &DEATH_SHEPHERDS,
        ..plain("go down to the Shadow-Cursed Lands", "CRE_Main_A", Goal::Use("S_CRE_TeleporterToSCL02_45ddbbd7-9316-477a-8e37-1d11256b40f6"), Done::LeftLevel("CRE_Main_A"))
    },
];
