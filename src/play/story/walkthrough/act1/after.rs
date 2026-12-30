//! The first act's stretch after the goblin camp's fall: the owlbear's cub, the Underdark and Grymforge, the wild country's last
//! corners. It is cut where the side quests of `side` belong, each in the land it is done in.

use super::grove::{HAS_IRON, HEART_MENDED};
use super::*;
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::Player;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.story");

/// Set once the story has brought the cub, sent out of its cave, to the goblins' camp in the chicken's place (Act1_GOB_ChickenChase.txt:
/// 84-130): the goblins who would claim it were not all dead then, and it waits there to be asked along.
const CUB_IN_GOBLIN_CAMP: &str = "GOB_ChickenChase_State_OwlbearReplacedChicken_aabd6c48-57e4-12bb-8123-912f747f1f07";
/// Set once the cub was asked to the party's camp (dialog GOB_ChickenChase_Owlbear): it is the party's at the talk's end, once its
/// goblins are dealt with (Act1_GOB_ChickenChase.txt:211-243, 1198-1208).
const CUB_INVITED: &str = "GOB_OwlbearCub_Event_InvitedToCamp_2b4acc5e-fe2f-0f0b-8945-043403b50e2f";
/// Set once the cub's second and last camp night has played (GLO_CAMP_OwlbearCub.txt:27-44): it stays from then on only if that
/// night's talk made it a follower; otherwise it ran off, and no night more brings it. (Rested for again and again after it, the
/// party went to camp and back six times in two minutes, 2026-12-18: "character is spamming campsite".)
const CUB_LAST_NIGHT: &str = "NIGHT_OwlbearCub2_5cc6fbd5-0b70-4fb5-a29c-9b7ed9e39fcc";

/// Philomeen, the gnome who fled the excavation with the runepowder, in the hidden room of Grymforge about (-526, 29, 464)
/// (Act1_UND_PanicRoom.txt:4).
const PHILOMEEN: &str = "S_GLO_HiddenGnome_6cacd488-c479-47a9-9a39-1cfb2bf6836e";
/// The vial of runepowder she spares (Act1_UND_PanicRoom.txt:10-11): the explosive that breaks the cave-in over Nere (bg3.wiki, Free True
/// Soul Nere: the cave-in takes harm of force, bludgeoning and piercing alone, none under 22 a blow, and an explosive's twice over).
const RUNEPOWDER_VIAL: &str = "S_UND_Runepowder_Vial_9e5ca2ed-e305-44b7-a65f-35d39fe5fa2a";
/// The hidden button high on the wall of Grymforge's old refectory (behind the locked iron doors across the water from the boats; a Perception check shows it), and the
/// secret door it opens in that wall: the corridor behind it, with two more iron doors, is the way to her (primagames.com, "How to find Philomeen's hiding spot";
/// Act1_UND_KethericCity_Environment.txt:81-89, its other button on the inner side).
const REFECTORY: (&str, &str) = ("S_UND_KethericCity_NightFall_Button_001_b3fcc599-93c9-44e7-8eb3-1bdf49c0aa77", "S_UND_KethericCity_NightFall_SecretDoor_7a557400-ca26-4421-ab48-8a99c59ae81f");
/// The step that opens the way to her room, and the one that hears her out.
const TO_HER_ROOM: &str = "press the hidden button in Grymforge's old refectory";
/// See [`TO_HER_ROOM`].
const ASKS_PHILOMEEN: &str = "talk the runaway gnome Philomeen out of her runepowder";
/// How near her the party has been when no walk leads up to her for the talk to be waited for no longer, in metres.
const BY_HER: f64 = 250.0;

/// Gives up the word with Philomeen, which the rubble over Nere waits for, where it is waited for in vain, `here`: her secret door stands open, and still no walk leads up to her from near by, as
/// the steps `cut` off tell. Whether it was given up now. (With two satchels of smokepowder in its packs the party left Grymforge for the goblins' camp, Nere behind his rubble and Grym in his forge, for the gnome it could not get to, 2026-12-29.)
pub(super) fn waits_in_vain(player: &mut Player, here: Option<Pos>, cut: &[&str]) -> Result<bool, BridgeError> {
    if !cut.contains(&ASKS_PHILOMEEN) || player.story.given_up.contains_key(ASKS_PHILOMEEN) || !player.bridge.is("IsOpened", REFECTORY.1)? {
        return Ok(false);
    }
    if here.zip(player.bridge.position(PHILOMEEN)?).is_none_or(|(here, at)| flat_distance(here, at) > BY_HER) {
        return Ok(false);
    }
    log_info!(LOG, "{ASKS_PHILOMEEN}: her door stands open and no walk leads up to her: what waits for her word goes on without it");
    player.story.give_up(ASKS_PHILOMEEN);
    Ok(true)
}

/// Her errand is over: the vial had, she herself saved, or nothing left for it to break.
const POWDER_OVER: Done = Done::Either(&Done::Held(RUNEPOWDER_VIAL), &Done::Either(&Done::Flag(PHILOMEEN_SAVED), &Done::Either(&Done::Flag(CAVE_IN_CLEARED), &GNOMES_SETTLED)));
/// The button that slides open the wall of the hidden smokepowder stash in Grymforge's lower docks (bg3.wiki, Find the Explosives: a Perception
/// check shows it; the wall is already open in the live save, 2026-12-19), and the wall.
const STASH_BUTTON: &str = "S_UND_KethericCity_SmokepowderStash_Button_001_1439b1b5-52fc-49d8-bfcd-9c2acda01108";
/// The stash's sliding wall.
const STASH_WALL: &str = "S_UND_KethericCity_SmokepowderStash_SecretWall_77119f24-1313-4f71-ac0e-2986d60bc54e";
/// The stash's two satchels of smokepowder (unowned, about (-579, 1.5, 375); `strikes::EXPLOSIVES` knows them: carried to the rubble, laid,
/// backed off from, set off with a cantrip).
const SATCHELS: [&str; 2] = ["S_UND_Satchel_Smokepowder_01_dc4b21ae-2483-476b-8a7c-00ee136ce8f9", "S_UND_Satchel_Smokepowder_02_b6222ce2-e4cb-4ede-abfe-83b2c14c9837"];
/// Each satchel lies laid at the cave-in (within the laying distance of it, and a metre over): the party backs off from it and sets it off.
const SATCHEL_LAID: [Done; 2] = [Done::Laid(SATCHELS[0], CAVE_IN, 9.0), Done::Laid(SATCHELS[1], CAVE_IN, 9.0)];
/// The rubble over Nere is down, or the matter of the gnomes is settled without it.
const RUBBLE_OVER: Done = Done::Either(&Done::Flag(CAVE_IN_CLEARED), &GNOMES_SETTLED);
/// Set as she blows herself up (a lost roll, or a word that dares her): the save before is loaded.
const PHILOMEEN_BLOWN: &str = "UND_PanicRoom_Event_GnomeSuicide_b230716c-ca7d-4a41-9980-e0c8b8655a72";
/// Set once she leaves for the surface (spared, the vial given or not).
const PHILOMEEN_SAVED: &str = "UND_EscapedGnome_State_GnomeSaved_c5fe7588-a178-3d13-7303-332689b4941a";
/// What she is told (UND_PanicRoom_HiddenGnome, 2026-12-18): read her mind or talk her down (the rolls are taken back where she blows
/// herself up), the deal for a vial taken, and she is sent off; never the dares, the threats or the attack.
const PHILOMEEN_HEARD: (&[&str], &[&str]) = (
    &[
        "[detect thoughts]",
        "laridda sent me",
        "smile sincerely",
        "are you sure about this",
        "serve him in life",
        "beldron's trapped in a cave-in, and i need",
        "beldron's trapped - i need",
        "deal.",
        "i accept",
        "take the vial",
        "laridda needs you",
        "freed and gathering",
        "where will you go now",
        "calm down. let's talk",
        "i'm not here to hurt you",
        // (Her talk once the barrel is put by, UND_PanicRoom_HiddenGnome ad244789 and 47e2da2e: the party wants her powder, not her.)
        "i will take that smokepowder",
        "i just wanted the smokepowder",
    ],
    &["blow us up", "i could do with a show", "kill the fire", "kill you", "pleasure of killing", "take it all", "attack", "no deal", "your head", "wouldn't dare", "ate you", "mighty cruel"],
);
/// Set as the elder Brithvar's chums fall on the party (a lost reading of his mind, or the sergeant told): the save before is loaded.
const MUTINEERS_SKIRMISH: &str = "UND_DuergarCamp_Event_MutineersSkirmish_14ed75cc-41a2-fa96-da3a-18c161e139a7";
/// What the elder is told when he smells the tadpole (UND_DuergarCamp_Mutineers, 2026-12-18): it is denied, by his own mind read or a
/// lie, until he offers a cut of Nere's gold, and the offer is taken. ("Fine - I'm a True Soul" had him draw on the party and send it
/// off, the offer gone for good, 2026-12-18; "I want Nere out" leads only to a paladin's line.)
const BRITHVAR_HEARD: (&[&str], &[&str]) = (
    &[
        "not me you smell",
        "what gold",
        "i'm in",
        "[detect thoughts]",
        "i <i>was</i> a true soul",
        "i was a true soul",
        "you're imagining things",
        "psionic resonance",
        "a stench? ridiculous",
        "why would you think i'm a true soul",
        "any ideas on getting nere out",
        "i asked about a lead",
    ],
    &["fine - i'm a true soul", "itching for a fight", "fight me for it", "spill are your guts", "thrinn should know", "count me out", "i expect half", "i want half"],
);
/// The scrying eye that floats over the duergar's camp and tells the Absolute's own what the party does there (a character of the story's, nine to hit), the flag of its end, and the one set
/// as Brithvar asks for it ("Put it out", the journal's `MutineersTaskedKillEye`).
const EYE: (&str, &str, &str) =
    ("S_UND_ScryingEye_0bdd9214-953c-427a-87fa-7fdc25ef3b73", "UND_ScryingEye_PermaDefeated_dc0f5dbb-36df-46c1-af81-6428a8733e9a", "UND_Mutineers_Quest_KillEye_4d6b2dfd-ec3e-0a9d-c180-7dc064981566");
/// Set as the duergar of the camp fall on the party.
const DUERGAR_ROUSED: &str = "UND_DuergarCamp_State_BattleStarted_ff6b8579-5926-4406-a983-b9843f875159";
/// Set where the elder would not let the gnomes go (a lost roll): the save before is loaded, the line that dares him is never said.
const GNOMES_REFUSED: &str = "UND_Mutineers_Event_FailedtoFreeGnomes_398183e3-8ffa-607a-65b0-f71c7745e270";
/// What the elder is told of the gnomes once Nere is dead (UND_DuergarCamp_Mutineers_FollowUp, 2026-12-18): asked, then talked round by
/// the roll that is taken back where lost; never the threats of the two Intimidation lines, whose loss is a fight, nor the gnomes left him.
const GNOMES_HEARD: (&[&str], &[&str]) = (
    &["and the slaves", "let the gnomes go", "take the slaves with you", "leave - and take", "get moving"],
    &["thrash you", "release. the. gnomes", "valuable asset", "won't interfere", "corpse to the pile", "just try and stop me", "and the gold you owe"],
);

/// Set once the tieflings have left the grove for the road (grove.rs keeps its own name for it).
const TIEFLINGS_GONE: &str = "DEN_TieflingRefugees_State_LeftDen_003b304b-f058-4f8a-b9fa-a097e1b6b395";

/// The owlbear, the cub, and the Underdark explored and hunted (its traders among the myconids and the Zhentarim).
pub(crate) const A: &[Objective] = &[
    // The goblin hunt's reward from Zevlor (Act1_DEN_TieflingRefugees.txt): the camp night that celebrates it plays on a long rest
    // before the tieflings leave, which the bot's rests bring on.
    Objective { optional: true, prefer: &["reward", "thank", "accept"], ..plain("take Zevlor's reward for the goblin hunt", "WLD_Main_A", Goal::Talk(ZEVLOR), Done::Flag(HUNT_REWARD_OFFERED)) },
    // (The grove's last call: Mol trades once the goblin hunt is over, the smith and the cook until the tieflings' party in camp, after
    // which they take the road. Not the boy with the rings.)
    Objective {
        optional: true,
        ..plain(
            "buy from the grove's traders before the tieflings leave",
            "WLD_Main_A",
            Goal::Shop(shops::GROVE_LAST),
            Done::Either(&Done::GivenUp("buy from the grove's traders before the tieflings leave"), &Done::Flag(TIEFLINGS_GONE)),
        )
    },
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
    // (Brought to the goblins' camp, it is asked along there: "I have a camp. You're welcome there.", "Offer him your hand...", or
    // without the tongue of animals "Beckon him closer." Never set on the goblins: a roll, and the cub in a fight. Not asked, it
    // stood at the camp's chicken pen while six nights were rested for it, twice, 2026-12-18.)
    Objective {
        optional: true,
        prefer: &["i have a camp", "offer him your hand", "beckon him closer", "kneel down"],
        avoid: &["kill them", "crush them", "what hurt really means", "run toward them", "run to those posts", "leave"],
        undo: &CUB_LOST,
        needs: Some(&Done::Flag(CUB_IN_GOBLIN_CAMP)),
        ..plain(
            "ask the owlbear's cub to the camp from the goblins' pen",
            "WLD_Main_A",
            Goal::Talk(OWLBEAR_CUB),
            Done::Either(&Done::Flag(CUB_INVITED), &Done::Either(&Done::Flag(CUB_ACQUIRED), &Done::Flag(CUB_FOLLOWER))),
        )
    },
    // (Only once it is the party's: the camp's nights with it ask for that, and each night not had is forty of the camp's supplies.)
    Objective {
        optional: true,
        prefer: CUB_KEPT.0,
        avoid: CUB_KEPT.1,
        undo: &CUB_LOST,
        needs: Some(&Done::Flag(CUB_ACQUIRED)),
        ..plain("rest the nights the owlbear's cub comes to the camp", "WLD_Main_A", Goal::Nights, Done::Either(&Done::Flag(CUB_FOLLOWER), &Done::Flag(CUB_LAST_NIGHT)))
    },
    // The Blighted Village first, for the experience the party is short of: every goblin and whatever else stands in the village is fought before any
    // errand is run or ground walked (the user, 2026-12-20: "the blighted village just kill goblins and everything there for exp").
    Objective { optional: true, ground: Ground::Around(BLIGHTED_WAYPOINT, BLIGHTED_WIDE), ..plain(BLIGHTED_HUNT, "WLD_Main_A", Goal::Hunt, Done::GivenUp(BLIGHTED_HUNT)) },
    // (The bugbear and the ogre behind the barn's door, who stand at peace till it is opened on them: the hunt's blows only brought up the talk at the door.)
    Objective { optional: true, ..plain(BARN, "WLD_Main_A", Goal::Use(BARN_DOOR), Done::Either(&Done::Dead(BARN_OGRE), &Done::Flag(BARN_LEFT))) },
    // (The gnolls on the road's edge above it: four of level 4 with some 14 hit points each, the best paid of all a party of level 3 can take on.)
    Objective { optional: true, ground: Ground::Around(GNOLL, 35.0), ..plain(GNOLLS, "WLD_Main_A", Goal::Hunt, Done::Either(&Done::GivenUp(GNOLLS), &Done::PartyLevel(5))) },
    // Then the spiders' depths under the village (the user, 2026-12-20: "there are underground maps below blighted village clear these too"): the well in the village's
    // square is climbed down (dialog FOR_BottomlessWell_InteractWithWell: a coin thrown in or a look down shows there is a floor, then "Climb down the bucket rope",
    // which sets the flag and has the story set the party down by the well's wall, Act1_FOR_BottomlessWell.txt:66-76; no walk of the map leads there, and the
    // Matriarch stood "out of reach" for every hunt). From then on the well is a way down of its own. Down there every spider is hunted, the Matriarch with them: her
    // death opens the dark amethyst, the thief's journal and the tome of Thay (`side::cellar`).
    Objective {
        optional: true,
        needs: Some(&DEPTHS_LEVEL),
        prefer: WELL_ANSWERS,
        avoid: &["Leave"],
        ..plain(DOWN_THE_WELL, "WLD_Main_A", Goal::Use(VILLAGE_WELL), Done::Either(&Done::Flag(WELL_DESCENDED), &DEPTHS_DONE))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Both(&Done::Flag(WELL_DESCENDED), &DEPTHS_LEVEL)),
        ..plain(DOWN_AGAIN, "WLD_Main_A", Goal::Use(WELL_WAY_DOWN), Done::Either(&IN_THE_DEPTHS, &DEPTHS_DONE))
    },
    Objective { optional: true, needs: Some(&IN_THE_DEPTHS), ground: Ground::Around(WELL_EXIT, DEPTHS_WIDE), ..plain(DEPTHS_HUNT, "WLD_Main_A", Goal::Hunt, Done::GivenUp(DEPTHS_HUNT)) },
    super::masterwork::BLADE,
    // The way down under the temple is open by now, and others with it: the Underdark, and what was shut before, are
    // seen the guide's way before anything there is sought. (Most of the land's places left unseen lie below.)
    plain("explore the Underdark and what was shut before", "WLD_Main_A", Goal::Explore, Done::GivenUp("explore the Underdark and what was shut before")),
    // (And hunted: every enemy down there the party can take on, and in the other dens the hunts above leave alone. Some
    // hundred stand in the Underdark, of levels 4 and 5: left, a party came to the second act's end a level and more short.)
    Objective { ground: Ground::Dens, ..plain("hunt down what the Underdark and the dens hold", "WLD_Main_A", Goal::Hunt, Done::GivenUp("hunt down what the Underdark and the dens hold")) },
    // (Blurg, Derryth and Omeluum among the myconids; Brem in the Zhentarim's hideout, who sells the bow that adds its archer's strength.)
    Objective { optional: true, ..plain("buy from the traders among the myconids", "WLD_Main_A", Goal::Shop(shops::MYCONIDS), Done::GivenUp("buy from the traders among the myconids")) },
    Objective { optional: true, ..plain("buy from the Zhentarim's trader", "WLD_Main_A", Goal::Shop(shops::ZHENTARIM), Done::GivenUp("buy from the Zhentarim's trader")) },
];

/// The Blighted Village's waypoint shrine, the centre of its hunt.
const BLIGHTED_WAYPOINT: &str = "S_FOR_WaypointShrine_3884f144-3777-468d-88c9-b7115f0c4f50";
/// How far about the waypoint the village's hunt looks for its prey, in metres (the village, the farm, the ruins and the houses about it).
const BLIGHTED_WIDE: f64 = 170.0;
/// The hunt of the Blighted Village, taken before any other errand of the first act when the party is back for experience.
pub(crate) const BLIGHTED_HUNT: &str = "clear the Blighted Village of its goblins and all else there";
/// One of the gnoll pack at the edge of the Risen Road, by the dying hyenas (Act1_PLA_DyingHyenas.txt), and the hunt of the pack.
const GNOLL: &str = "S_PLA_DyingHyena_GnollPack_C_Gnawer_01_3348d3cd-745e-419e-a0a7-e4ae94cf496e";
/// The step to the couple in the Blighted Village's barn (Act1_FOR_BugbearLove.txt).
pub(crate) const BARN: &str = "open the barn's door on the bugbear and the ogre";
/// The barn's door, whose use brings up the talk before it.
const BARN_DOOR: &str = "S_FOR_CottageDoor_a3083cd4-313e-88a3-5bfe-1b04df964376";
/// The ogre behind it.
const BARN_OGRE: &str = "S_FOR_OgreMate_489c7f56-b461-41a6-b519-7ef5f1a1bbdc";
/// Set once the two were laughed out of it.
const BARN_LEFT: &str = "FOR_BugBear_Event_Intimidated_21daed99-a2dc-4895-9bb2-8f6fec083e59";
/// See [`GNOLL`].
pub(crate) const GNOLLS: &str = "hunt down the gnolls at the edge of the Risen Road";

/// The well in the Blighted Village's square, about (24, 401): the way down into the Whispering Depths (Act1_FOR_BottomlessWell.txt).
const VILLAGE_WELL: &str = "S_FOR_VillageWell_21be1469-8f1c-4934-9235-112364aa3df9";
/// What stands in the well's place once it was climbed down: used, it sets the party down in the depths (Act1_FOR_BottomlessWell.txt:74-76, 87-88).
const WELL_WAY_DOWN: &str = "S_FOR_VillageWell_Teleporter_695ed0cb-8afb-499b-83f4-289f0eddb23e";
/// The climb back up inside the well, by which the party is set down in the depths, about (-476, -401).
pub(super) const WELL_EXIT: &str = "S_FOR_Bottomless_WellExit_1a2eebce-4d20-47ce-a6a9-997aa1dafe2e";
/// Set once the well was climbed down (the dialog's "Climb down the bucket rope").
const WELL_DESCENDED: &str = "FOR_Bottomless_Event_DescendedWell_919fd0e7-ae61-4520-b869-9b19db7b88a6";
/// Set once the Phase Spider Matriarch is down for good.
const MATRIARCH_DOWN: &str = "FOR_Bottomless_SpiderQueen_State_PermaDefeated_b749271f-fbee-43ec-bbc7-b1199d0f794a";
/// How far about the well's foot the depths reach, in metres (the caves lie between (-476, -401) and (-569, -337), far from all else of the land).
pub(super) const DEPTHS_WIDE: f64 = 140.0;
/// The party stands in the depths.
const IN_THE_DEPTHS: Done = Done::Near(WELL_EXIT, DEPTHS_WIDE);
/// The depths are done with: the Matriarch is dead, or their hunt was given up.
const DEPTHS_DONE: Done = Done::Either(&Done::Flag(MATRIARCH_DOWN), &Done::GivenUp(DEPTHS_HUNT));
/// The depths' own level, their area's (FOR_Bottomless): below it their spiders are let be, and the party that came down the well climbed out again at once, at level 3 and at level 4
/// (2026-12-26: "try to be more efficient in roaming around", the user).
const DEPTHS_LEVEL: Done = Done::PartyLevel(5);
/// The well's dialog: the rope is climbed down once a coin or a look has shown the floor below.
const WELL_ANSWERS: &[&str] = &["Climb down the bucket rope", "Throw a coin into the well", "Peer into the well"];
/// The climb down the village's well, the first time.
pub(crate) const DOWN_THE_WELL: &str = "climb down the Blighted Village's well into the spiders' depths";
/// The way down the well once it was climbed.
pub(crate) const DOWN_AGAIN: &str = "go down the Blighted Village's well again";
/// The hunt of the spiders' depths under the Blighted Village.
pub(crate) const DEPTHS_HUNT: &str = "clear the spiders' depths under the Blighted Village";

/// The cragged rock by the waterfall rift south-east of the Underdark's beach (about 70 metres from its waypoint): the climb down into the kuo-toa's
/// cove, the area "The Festering Cove" (Act1_UND_KuoToaGod.txt:8-9, 378-398, which names it the one item the rift's trigger does not swallow).
const COVE_LADDER: &str = "S_UND_KuoToa_EntranceLadder_0f909361-5e0c-4ca7-b06d-d3216e63d073";
/// The ladder that leads back up out of the cove (the objects of the wild country's level).
const COVE_EXIT: &str = "S_UND_KuoToa_LairExitLadder_119bb3a7-f319-418c-bd21-eb7d29915738";
/// Where the climb sets the party down in the cove, far from the altar where the kuo-toa's priest and the voice of their god are (the cove's box is some
/// 120 metres by 160; the altar at about (-421, 284)).
const COVE_LANDING: &str = "S_UND_KuoToa_LairFallEntranceTrigger_9f26ec07-c5d4-40c9-bfba-b6fbe0855bde";
/// How far from that landing the party is when it is out of the cove: the cove lies far from the beach in the level's own coordinates, but Grymforge begins 114 metres
/// from it. (At 250 the far shore, 230 off, was taken for the cove: the party that had just crossed the lake went to look for BOOOAL there, found itself in a pocket, left by the
/// map, and gave Grymforge's errands up one after another, 2026-12-22.)
const COVE_OUT: f64 = 105.0;
/// The height the whole cove lies above, in metres (its altar at 4, its landing at 10): the Adamantine Forge's platform is within [`COVE_OUT`] of the landing too, at -6
/// and let down at -21. (Taken for the cove as the lever let the party down, it had them taken away by the map with Grym to be called, 2026-12-22.)
pub(crate) const COVE_FLOOR: f64 = -3.0;
/// Whether the party is out of the cove.
pub(crate) const OUT_OF_COVE: Done = Done::Either(&Done::Far(COVE_LANDING, COVE_OUT), &Done::Below(COVE_FLOOR));
/// Grymforge's waypoint by the docks (the duergar's shrine).
const GRYMFORGE_WAYPOINT: &str = "S_UND_Duergar_WaypointShrine_c0199c79-f849-4bdd-ba3b-8886c9b1572e";
/// The dark lake and Grymforge as far as its traders (the duergar sell while they are at peace with the party).
pub(crate) const B: &[Objective] = &[
    // The kuo-toa's cove, a level-5 area of the Underdark the explorer's walks never lead into (the wiki: "the cragged rock", across the rift by the illusory
    // mushroom wall, 70 metres south-east of the beach's waypoint): down the rock to its landing and up again at once, the altar and its priest not neared (his
    // talk with the god's voice begins of itself near it, and a wrong word in it is a fight; "Unless Pooldripp and those close to him are approached, none
    // of them pay attention to the party", bg3.wiki). The visit is what the area gate asks of UND_KuotoaVillage.
    Objective { optional: true, passage: true, ..plain("climb down the cragged rock into the kuo-toa's cove", "WLD_Main_A", Goal::Use(COVE_LADDER), Done::SetFoot("UND_KuotoaVillage")) },
];

/// The way out of the kuo-toa's cove and the dark lake with Grymforge behind it: the first of them comes after the cove's fight (`fights::cove`).
pub(crate) const B1: &[Objective] = &[
    Objective {
        optional: true,
        passage: true,
        needs: Some(&Done::Both(&Done::Near(COVE_LANDING, COVE_OUT), &Done::Above(COVE_FLOOR))),
        ..plain("climb back up out of the kuo-toa's cove", "WLD_Main_A", Goal::Use(COVE_EXIT), OUT_OF_COVE)
    },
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
    // (The duergar sell while they are at peace with the party: before Nere is dug out.)
    Objective { optional: true, ..plain("buy from Grymforge's traders", "WLD_Main_A", Goal::Shop(shops::GRYMFORGE), Done::GivenUp("buy from Grymforge's traders")) },
    // (The game's own campsite of Grymforge, `CAMP_DungeonShar`, is had by going to camp anywhere in it, probes/access/act1.md: from the waypoint by the
    // docks, which the party has stood at to buy.)
    Objective { optional: true, ..plain("camp in Grymforge", "WLD_Main_A", Goal::Camp(GRYMFORGE_WAYPOINT), Done::SetFoot("CAMP_DungeonShar")) },
];

/// What Brithvar asks of whoever will stand with him.
pub(crate) const PUT_OUT_THE_EYE: &str = "put out the scrying eye for Brithvar";

/// The dark lake's far shore from the elder Brithvar's offer on: the cave-in, Nere, and the gnomes set free.
pub(crate) const B2: &[Objective] = &[
    // Act1_UND_DuergarCamp_Excavation.txt (research of 2026-12-14, `probes/access/followers.md`): Barcus is one of the gnomes
    // the duergar work at Grymforge's cave-in, and he comes to the camp only once they are free. The elder Brithvar's offer
    // is taken up first (it is what lets the party stand with his rebels); the cave-in is struck down, never used (a use
    // starts the mind's talk with Nere behind it, and the second rest or leaving after that empties Grymforge of its
    // gnomes for good); Nere comes out and the talk picks the side: the gnomes', with Brithvar's rebels, against Nere and
    // his guards; then Brithvar is asked for the gnomes' freedom. Barcus is spoken to before any rest. (The answers are the
    // wiki's where it has them, guesses where it does not.)
    Objective {
        optional: true,
        guided: true,
        prefer: BRITHVAR_HEARD.0,
        avoid: BRITHVAR_HEARD.1,
        undo: &[MUTINEERS_SKIRMISH],
        ..plain("take up the duergar elder's offer", "WLD_Main_A", Goal::Talk(BRITHVAR), Done::Either(&Done::Flag(MUTINY_AGREED), &GNOMES_SETTLED))
    },
    // The eye he wants put out before Nere is dug out, struck by the whole party at once while no duergar of Nere's looks: his rebels let it pass, the others draw on whoever they see at it
    // (Act1_UND_DuergarCamp_Excavation.txt:286-296; the journal's "KilledEye", which no run had, audit of 2026-12-28).
    Objective {
        optional: true,
        unwatched: true,
        needs: Some(&Done::Both(&Done::Flag(EYE.2), &Done::Unset(DUERGAR_ROUSED))),
        undo: &[DUERGAR_ROUSED],
        ..plain(PUT_OUT_THE_EYE, "WLD_Main_A", Goal::Attack(EYE.0), Done::Either(&Done::Flag(EYE.1), &Done::Either(&Done::Flag(CAVE_IN_CLEARED), &GNOMES_SETTLED)))
    },
    // (The way to her goes by the secret door. With none known the party was ordered across the shelves beside it, which no walk leads over, and the engine set it down
    // behind them: the user, 2026-12-22, "characters teleporting through bookshelf fix it".)
    Objective { optional: true, ..plain(TO_HER_ROOM, "WLD_Main_A", Goal::Use(REFECTORY.0), Done::Either(&Done::Opened(REFECTORY.1), &POWDER_OVER)) },
    // Philomeen and her runepowder (bg3.wiki, Find the Explosives; dialog UND_PanicRoom_HiddenGnome): the way the game gives to break the cave-in
    // over Nere, which no spell of this party's harms (thunder was cast at it and given up, 2026-12-18). She is talked down and spares a vial.
    // (Laying the vial at the cave-in and setting it off is not done yet: the party has no throw, and a blow struck beside it is the striker's
    // death; the vial is kept for it.)
    Objective {
        optional: true,
        guided: true,
        prefer: PHILOMEEN_HEARD.0,
        avoid: PHILOMEEN_HEARD.1,
        undo: &[PHILOMEEN_BLOWN],
        needs: Some(&Done::Opened(REFECTORY.1)),
        ..plain(ASKS_PHILOMEEN, "WLD_Main_A", Goal::Talk(PHILOMEEN), POWDER_OVER)
    },
    // Find the Explosives, the way that needs nobody's leave (bg3.wiki; the explorer found the stash and its wall stands open): the satchels lie free
    // behind it, two of them, and the party's `strikes::blast` lays one at the rubble.
    Objective { optional: true, ..plain("slide Grymforge's hidden stash open", "WLD_Main_A", Goal::UseOnce(STASH_BUTTON), Done::Either(&Done::Opened(STASH_WALL), &RUBBLE_OVER)) },
    // (Also done once the satchel lies laid at the rubble, or is gone: it was picked up again as soon as it was laid, the line going back to this step
    // while the party backed off, and laid again, round and round, 2026-12-19.)
    Objective {
        optional: true,
        ..plain("take the first satchel of smokepowder", "WLD_Main_A", Goal::Take(SATCHELS[0]), Done::Either(&Done::Held(SATCHELS[0]), &Done::Either(&RUBBLE_OVER, &SATCHEL_LAID[0])))
    },
    Objective {
        optional: true,
        ..plain("take the second satchel of smokepowder", "WLD_Main_A", Goal::Take(SATCHELS[1]), Done::Either(&Done::Held(SATCHELS[1]), &Done::Either(&RUBBLE_OVER, &SATCHEL_LAID[1])))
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
    // (Not before the rubble is down: the map's way ended 14 m short of Nere behind it, 2026-12-19.)
    Objective {
        optional: true,
        unsaved: true,
        needs: Some(&RUBBLE_OVER),
        prefer: NERE_ANSWERS.0,
        avoid: NERE_ANSWERS.1,
        focus: &[NERE],
        guard: &[BARCUS],
        undo: &[GNOMES_EXECUTED],
        ..plain("stand against Nere for the gnomes", "WLD_Main_A", Goal::Talk(NERE), Done::Either(&Done::Flag(NERE_FIGHT_OVER), &GNOMES_SETTLED))
    },
    // Nere's body: opened once he is dead, as the True Souls' bodies are in `grove` (dialog GLO_Tadpole_TrueSoulCorpse), and his head taken for
    // Spaw (dialog UND_MyconidRevenge_NereHeadLoot: "Remove its head.", a Strength check; Act1_UND_MyconidRevenge.txt:5-12).
    Objective {
        optional: true,
        prefer: &["welcome the tadpole", "remove its head"],
        avoid: &["resist it", "force your mind shut"],
        needs: Some(&Done::Dead(NERE)),
        ..plain("search Nere's body for his parasite and his head", "WLD_Main_A", Goal::Attack(NERE), Done::GivenUp("search Nere's body for his parasite and his head"))
    },
    // (Only once Nere is dead: before it the elder's talk is the offer's, and has nothing of the gnomes; it was asked twice for nothing and given
    // up, 2026-12-18.)
    Objective {
        optional: true,
        guided: true,
        prefer: GNOMES_HEARD.0,
        avoid: GNOMES_HEARD.1,
        undo: &[GNOMES_REFUSED],
        needs: Some(&Done::Dead(NERE)),
        ..plain("have the gnomes set free", "WLD_Main_A", Goal::Talk(BRITHVAR), GNOMES_SETTLED)
    },
    // Act1_UND_UnfortunateGnome.txt: freed at the windmill, Barcus Wroot turns up among the duergar of the Underdark,
    // working for them; spoken to there, he runs for the party's camp (and is found in the later acts' camps).
    // (Only once Nere is dead or the gnomes are free: before it his talk is of the cave-in and his captors, and has no way to the camp, "You should
    // rest at my camp" being said only after (dialog UND_UnfortunateGnome); he was talked to among the diggers and given up, 2026-12-18.)
    Objective {
        optional: true,
        needs: Some(&Done::Either(&Done::Dead(NERE), &Done::Flag(GNOMES_FREED))),
        prefer: &["rest at my camp", "my camp", "our camp", "camp", "come with", "join us", "get out of here"],
        avoid: &["attack", "kill", "back to work", "none of my"],
        ..plain("send Barcus to the camp", "WLD_Main_A", Goal::Talk(BARCUS), Done::Either(&Done::Flag(BARCUS_TO_CAMP), &Done::Unset(BARCUS_AMONG_DUERGAR)))
    },
    // (Talked out of it, Nere lets the gnomes go and stands by the rubble, no enemy, his duergar dead before that: 93 hit points, the head the sovereign asks for, his sword and his parasite
    // were left standing there, 2026-12-25. With the gnomes off he is struck down after all, before he goes to the Towers.)
    Objective {
        optional: true,
        rested: true,
        needs: Some(&Done::Both(&Done::Flag(CAVE_IN_CLEARED), &GNOMES_SETTLED)),
        focus: &[NERE],
        guard: &[BARCUS],
        ..plain("strike Nere down with the gnomes free", "WLD_Main_A", Goal::Attack(NERE), Done::Either(&Done::Dead(NERE), &Done::Gone(NERE)))
    },
];

/// The masterwork's journal, in the blacksmith Highcliff's house in the Blighted Village: reading it starts "Finish the Masterwork Weapon".
const MASTERWORK_JOURNAL: &str = "S_FOR_MasterworkJournal_cee097d0-630e-494d-839d-e8340bba8f84";
/// The apprentice's plans of the masterwork weapon, in that house's cellar: they tell of the Sussur bark (a Nature check of 15).
const MASTERWORK_PLANS: &str = "S_FOR_MasterworkPlans_e2496600-f704-4160-be88-8cb38f001d0f";

/// The infernal iron in a locked chest of the same cellar, at about (-434, 16, -369).
const CELLAR_IRON: &str = "S_ORI_InfernalMetal_002_e9ad4534-e879-4a61-971e-ef6466889672";

/// The masterwork cellar's key, and the masterwork's journal and plans.
pub(crate) const C1: &[Objective] = &[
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
    // "Finish the Masterwork Weapon" (Act1_FOR_IncompleteMasterwork.txt; bg3.wiki/wiki/Finish_the_Masterwork_Weapon): the blacksmith Highcliff's journal in
    // the village's house starts it, his apprentice's plans in that house's cellar tell of the Sussur bark ("FindJournal", "FindPlans" are the quest's
    // steps: read the book, and the quest is in the journal). The bark itself (the tree in Dread Hollow, picked up while the quest is on) and the forging
    // (the bark combined with the furnace in the Whispering Depths, then a dagger, a greatsword or a sickle on it) are combines the bridge has no action
    // for: the weapon is left unmade, the quest open (it is one of Act 1's side journal entries that need no closing).
    Objective { optional: true, ..plain("take the blacksmith Highcliff's journal", "WLD_Main_A", Goal::Take(MASTERWORK_JOURNAL), Done::Held(MASTERWORK_JOURNAL)) },
    Objective { optional: true, ..plain("take the blacksmith's apprentice's plans from the cellar", "WLD_Main_A", Goal::Take(MASTERWORK_PLANS), Done::Held(MASTERWORK_PLANS)) },
    // The infernal iron in the locked chest of that cellar, the one piece to be had before the goblins fall: Dammon mends Karlach's engine with it while the grove stands as it
    // is ("Absolutely - let's see what he can do." is worth 10 of her approval, and what she says of it after 10 more).
    Objective { optional: true, ..plain("take the infernal iron from the smith's cellar", "WLD_Main_A", Goal::Take(CELLAR_IRON), Done::Either(&Done::Flag(HAS_IRON), &HEART_MENDED)) },
];

/// The wild country's last corners, its camps, and the last hunt.
pub(crate) const C2: &[Objective] = &[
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

/// Set as Lae'zel runs off to the patrol of her people on the road to the mountain pass (`Act1_PLA_GithChokepoint.txt`): whatever she is told, she leaves the party for it...
pub(crate) const RAN_AHEAD: &str = "PLA_GithChokepoint_Event_LaezelRunsToKnight_5f5d15e8-ecbb-4b3f-8ac8-da29ef763d92";
/// ... and set as the party walks into the patrol's sight, the story putting her in its free place again before a word is said.
pub(crate) const PATROL_MET: &str = "PLA_GithChokepoint_Event_ConfrontationStarts_81a6ce09-a457-4eb8-aacc-676778a6d9e7";

/// Lae'zel gone after to the patrol, before all else and with nobody fetched in her stead: her place filled from the camp, she would have none to come back to. (With three left the party went to
/// camp for Karlach, she was taken for lost, and a save was loaded, 2026-12-29.)
pub(crate) const PATROL: &[Objective] = &[Objective {
    optional: true,
    held: true,
    stays: true,
    needs: Some(&Done::Both(&Done::Flag(RAN_AHEAD), &Done::Unset(PATROL_MET))),
    ..plain("follow Lae'zel to the patrol of her people", "WLD_Main_A", Goal::Reach("S_GLO_GithKnight_2adce2df-0799-49dc-b867-ba7ca21e9aea", 4.0), Done::Flag(PATROL_MET))
}];

/// What is owed to the party for a quest seen through, and pays by the party's own level, twice as much from the fifth on (60 points for 120, 100 for 200: the game's `ExperienceRewards`), while a
/// foe pays the same whenever it falls: none of these is gone to before that level while anything else is left to do. ("it is possible to level 7 by end of act 1", the user, 2026-12-28.)
pub(super) const PAY_DOUBLE: (i64, [&str; 7]) = (
    5,
    [
        super::grove::PARENTS_THANKS,
        // (The Zhentarim's hideout is gone down into once, by either of its ways, with its trader, its artist and Zarys in it.)
        "go down the hatch in the barn at Waukeen's Rest",
        "slide the Zhentarim's wardrobe aside",
        "go down the stairs behind the wardrobe to the Zhentarim's hideout",
        "report to Zarys in the Zhentarim's hideout",
        "read the Necromancy of Thay to its last page",
        super::fights::unfought::TRUE_SOULS,
    ],
);

/// Whether the step called `name` is put off by a party of this `level` for what it pays more later on.
pub(super) fn waits_to_pay_more(name: &str, level: i64) -> bool {
    level < PAY_DOUBLE.0 && PAY_DOUBLE.1.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::dialog::{choose, Answer};

    /// The answers offered, as the game shows them.
    fn offered(texts: &[&str]) -> Vec<Answer> {
        texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: (*t).to_string() }).collect()
    }

    #[test]
    fn the_elder_is_never_told_the_party_is_true_souls() {
        // (The options of 2026-12-18, live: the first was picked, and the offer lost.)
        let stench = offered(&[
            "Fine - I'm a True Soul. What do you plan to do about it?",
            "[DECEPTION] You're imagining things. I would never bow to the Absolute.",
            "[DECEPTION] I was a True Soul. That cult lied to me - now I want revenge.",
            "[DETECT THOUGHTS] Cast Detect Thoughts.",
            "Leave.",
        ]);
        let picked = choose(&stench, BRITHVAR_HEARD.0, BRITHVAR_HEARD.1);
        assert!(matches!(picked, Some(1..=3)), "{picked:?}");
        let first = offered(&[
            "Why would you think I'm a True Soul?",
            "You want my gold? Then you'll have to fight me for it.",
            "Don't be absurd. I hate these True Soul cultists.",
            "I want Nere out - and it sounds like you have a lead.",
            "Leave.",
        ]);
        assert_eq!(choose(&first, BRITHVAR_HEARD.0, BRITHVAR_HEARD.1), Some(0));
        let offer = offered(&["I'm in.", "Count me out.", "Good plan. I think Sergeant Thrinn should know about it.", "[PERSUASION] Sounds good. I expect half the spoils."]);
        assert_eq!(choose(&offer, BRITHVAR_HEARD.0, BRITHVAR_HEARD.1), Some(0));
    }

    #[test]
    fn the_gnomes_are_asked_for_without_a_threat() {
        let slaves = offered(&[
            "[INTIMIDATION] Set them free, or I will thrash you like I thrashed Nere.",
            "[PERSUASION] Let the gnomes go. They'll just slow you down.",
            "Good idea. They're a valuable asset.",
            "Understood. I won't interfere.",
        ]);
        assert_eq!(choose(&slaves, GNOMES_HEARD.0, GNOMES_HEARD.1), Some(1));
    }

    #[test]
    fn philomeen_is_talked_down_and_never_dared() {
        let threat = offered(&[
            "[PERSUASION] <i>Smile sincerely and hold out your hand.</i>",
            "[PERSUASION] Are you sure about this? Once you're dead, that's it. It's over.",
            "I don't care. Go on, blow us up.",
        ]);
        assert_eq!(choose(&threat, PHILOMEEN_HEARD.0, PHILOMEEN_HEARD.1), Some(0));
        let deal = offered(&["What use is a single vial?", "Deal.", "No deal."]);
        assert_eq!(choose(&deal, PHILOMEEN_HEARD.0, PHILOMEEN_HEARD.1), Some(1));
        // (Once she is talked down: the powder asked for, never her taken to Moonrise, nor killed.)
        let after =
            offered(&["I'm not taking you anywhere. You're free to go.", "I'd rather have the pleasure of killing you with my own hands.", "I don't want you. I will take that smokepowder, though."]);
        assert_eq!(choose(&after, PHILOMEEN_HEARD.0, PHILOMEEN_HEARD.1), Some(2));
    }
}
