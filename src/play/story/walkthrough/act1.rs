//! The first act's stretch of the main line: the Nautiloid, the wilderness and its goblin camp, and the Mountain
//! Pass (the game's Act 1 and Act 1b).

use super::*;

/// Answers that pull Gale out of the portal and bring him along.
const GALE_ANSWERS: &[&str] = &["pull", "grab", "help", "join", "come with", "travel with", "together", "with me", "stay with me", "rejoin"];
/// The flags set once each of them is of the party's company (in the party, or waiting in its camp).
const ON_THE_TEAM: [&str; 3] = [
    "GLO_Origin_PartOfTheTeam_Astarion_24ae9cee-0516-47c6-8291-cb143256264d",
    "GLO_Origin_PartOfTheTeam_Wyll_24e24ca7-3446-440b-b645-19404845e108",
    "GLO_Origin_PartOfTheTeam_Karlach_b1e6f12a-600a-4e2e-9871-b08a9fe3a617",
];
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
/// When the party has no business at the monastery and in the crèche (any more): it has the level the pass's hunts
/// are for, or the crèche's hunt found nothing left that the party can take on.
const MONASTERY_DONE: Done = Done::Either(&Done::Level(5), &Done::GivenUp("gain experience in the githyanki crèche"));

/// The two death shepherds among the undead on the Mountain Pass's trail down to Act 2.
const DEATH_SHEPHERDS: [&str; 2] = ["S_CRE_CultistsUndead_GiantSkeleton_000_09f52656-f262-48a2-bdbb-949264077dc4", "S_CRE_CultistsUndead_GiantSkeleton_001_d5aec90b-aa86-4c8a-b27d-53002d0f659e"];

/// The stretch, in order.
pub(super) const LINE: &[Objective] = &[
    // The Nautiloid (TUT_Helm.txt): using the helm's control panel (the transponder) starts the crash.
    Objective {
        in_combat: true,
        ..plain("use the Nautiloid's transponder", "TUT_Avernus_C", Goal::Use("S_TUT_Helm_ControlPanel_bcbba417-6403-40a6-aef6-6785d585df2a"), Done::LeftLevel("TUT_Avernus_C"))
    },
    // The crash site (WLD_Main_A): three companions for a party of four.
    Objective { prefer: RECRUIT, ..plain("recruit Shadowheart", "WLD_Main_A", Goal::Talk(SHADOWHEART), Done::InParty(SHADOWHEART)) },
    // Act1_CHA_LaezelRecruit.txt: the tieflings sent off (the dialog), the cage's bottom is broken to let her down.
    plain("break Lae'zel's cage", "WLD_Main_A", Goal::Attack(LAEZEL_CAGE), Done::Either(&Done::Destroyed(LAEZEL_CAGE), &Done::InParty(LAEZEL))),
    Objective { prefer: RECRUIT, ..plain("recruit Lae'zel", "WLD_Main_A", Goal::Talk(LAEZEL), Done::InParty(LAEZEL)) },
    // Act1_ORI_Gale_PostEA.txt (it replaces the older spotting in Act1_ORI_Gale.txt): using the waypoint's shrine,
    // where Gale's hand reaches out of a portal, starts his recruitment dialog.
    Objective { prefer: GALE_ANSWERS, ..plain("recruit Gale", "WLD_Main_A", Goal::Use("S_CHA_WaypointShrine_Top_PreRecruitment_b3c94e77-15ab-404c-b215-0340e398dac0"), Done::InParty(GALE)) },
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
    Objective { prefer: COMPANY, avoid: COMPANY_AVOID, ..plain("recruit Wyll", "WLD_Main_A", Goal::Talk(WYLL), Done::Flag(ON_THE_TEAM[1])) },
    // The Mountain Pass warns a party below level 5 ("bitterly difficult"): experience first.
    plain("gain experience", "WLD_Main_A", Goal::Hunt, Done::Level(5)),
    // Act1_PLA_KarlachRecruitment.txt: three of Zariel's own wait at the tollhouse for her head, dressed as
    // paladins of Tyr. They fall first (she is told so, and comes along gladly; left alive they come between her
    // and the party at the next change of land: GLO_Origin_Karlach_PostEA.txt), then she is asked along at the
    // river.
    Objective { focus: &FALSE_PALADINS, rested: true, ..plain("strike down the false paladins at the tollhouse", "WLD_Main_A", Goal::Attack(FALSE_PALADINS[0]), Done::Flag(PALADINS_DEFEATED)) },
    Objective { prefer: COMPANY, avoid: COMPANY_AVOID, ..plain("recruit Karlach", "WLD_Main_A", Goal::Talk(KARLACH), Done::Flag(ON_THE_TEAM[2])) },
    // The goblin camp (Act1_GOB_*.txt): its three leaders are what the first act is about, and the experience the
    // lands beyond are meant to be entered with (a party that walked past them stood at their gates three levels
    // short). The camp lets a marked one walk in; each leader is struck where it stands, the priestess first (she
    // has the fewest about her), after a night's rest and with the game saved at the door. With all three dead the
    // druid Halsin, whom they hold, is free.
    // (Their temple is another place on the level's map: its door in the camp's yard leads there, and the door
    // inside leads back.)
    plain("enter the goblins' temple", "WLD_Main_A", Goal::Use(TEMPLE_DOORS.0), Done::Either(&Done::Near(TEMPLE_DOORS.1, TEMPLE_WIDE), &Done::Flag(LEADERS_DEAD))),
    Objective {
        focus: &[GOBLIN_LEADERS[0]],
        rested: true,
        ..plain("strike down the goblins' priestess", "WLD_Main_A", Goal::Attack(GOBLIN_LEADERS[0]), Done::Either(&Done::Dead(GOBLIN_LEADERS[0]), &Done::Flag(LEADERS_DEAD)))
    },
    Objective {
        focus: &[GOBLIN_LEADERS[1]],
        rested: true,
        ..plain("strike down the goblins' war chief", "WLD_Main_A", Goal::Attack(GOBLIN_LEADERS[1]), Done::Either(&Done::Dead(GOBLIN_LEADERS[1]), &Done::Flag(LEADERS_DEAD)))
    },
    Objective {
        focus: &[GOBLIN_LEADERS[2]],
        rested: true,
        ..plain("strike down the drow who leads the goblins", "WLD_Main_A", Goal::Attack(GOBLIN_LEADERS[2]), Done::Either(&Done::Dead(GOBLIN_LEADERS[2]), &Done::Flag(LEADERS_DEAD)))
    },
    plain("leave the goblins' temple", "WLD_Main_A", Goal::Use(TEMPLE_DOORS.1), Done::Far(TEMPLE_DOORS.1, TEMPLE_WIDE)),
    // GLO_LevelSwap_PostEA.txt: the plains' teleporter to the Mountain Pass (CRE_Main_A). The road passes the bridge
    // where a githyanki patrol questions the party (Lae'zel answers for it): told the truth, the patrol's captain has
    // the party killed; played along with, the patrol flies off.
    Objective {
        prefer: &["play along"],
        ..plain("take the road to the Mountain Pass", "WLD_Main_A", Goal::Use("S_PLA_TeleporterToCrecheFromPlains_016525f4-0ddd-4cf1-85ab-3feaa6f6292a"), Done::LeftLevel("WLD_Main_A"))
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
    Objective { ground: Ground::Below(CAR_MIDWAY), ..plain("gain experience in the Mountain Pass", "CRE_Main_A", Goal::Hunt, Done::Level(5)) },
    // Under the monastery lies the githyanki crèche: its warriors are of level 5 and more and worth much, and on
    // the story's easiest difficulty of little life. Its two guards lock the gate behind them; the lever beside it
    // opens it, and the door behind leads in. (Hunted by what the party can take on, like anywhere; left when
    // nothing is.)
    plain("open the gate of the githyanki crèche", "CRE_Main_A", Goal::Use(CRECHE_GATE_LEVER), Done::Either(&Done::Opened(CRECHE_GATE), &Done::Either(&IN_CRECHE, &MONASTERY_DONE))),
    plain("enter the githyanki crèche", "CRE_Main_A", Goal::Use(CRECHE_WAY_IN), Done::Either(&IN_CRECHE, &MONASTERY_DONE)),
    Objective { ground: Ground::Around(CRECHE_WAYPOINT, CRECHE_WIDE), ..plain("gain experience in the githyanki crèche", "CRE_Main_A", Goal::Hunt, Done::Level(5)) },
    plain("leave the githyanki crèche", "CRE_Main_A", Goal::Use(CRECHE_WAY_OUT), Done::Far(CRECHE_WAYPOINT, CRECHE_WIDE)),
    // (Back up from the monastery: the trail down to Act 2 starts above.)
    plain("ride the cable car back up to the trail", "CRE_Main_A", Goal::Ride(CAR_LEVER, &[CAR_UP_LEVER, CAR_DOWN_LEVER]), Done::Above(CAR_MIDWAY)),
    // The Mountain Pass's way down into the Shadow-Cursed Lands (SCL_Main_A): Act 2.
    // (The trail passes undead that fell a party of level 3 every time it came by: the party goes rested, and
    // strikes down the two death shepherds first, giant skeletons that raise every ghoul felled beside them.)
    Objective {
        rested: true,
        focus: &DEATH_SHEPHERDS,
        ..plain("go down to the Shadow-Cursed Lands", "CRE_Main_A", Goal::Use("S_CRE_TeleporterToSCL02_45ddbbd7-9316-477a-8e37-1d11256b40f6"), Done::LeftLevel("CRE_Main_A"))
    },
];
