//! The walkthrough's data: the objectives of the story's main line, in order, as read from the game's story scripts
//! (`Mods/Gustav*/Story/RawFiles/Goals/*.txt` in `Gustav.pak`).
//!
//! Each objective belongs to a level; the player pursues the first one of the current level that is not done. Objects
//! are named by their story name and GUID (the GUID is what counts).

/// What an objective needs done.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Goal {
    /// use an item: a device, a door, a level's exit (the character walks to it first)
    Use(&'static str),
    /// talk to a character (walk up, then ask them to talk as a click on them does)
    Talk(&'static str),
    /// get within some metres of an object
    Reach(&'static str, f64),
    /// attack an object (a cage to break, a door to smash)
    Attack(&'static str),
    /// take an item: picked up where it lies, or out of whatever holds it (a body, a chest)
    Take(&'static str),
    /// use these items one after another, in this order (the buttons of a puzzle); begun again when the objective is
    /// not done after the last
    UseEach(&'static [&'static str]),
    /// hunt the enemies the party can beat, for their experience (see [`super::hunt`])
    Hunt,
    /// travel to a waypoint the party has found, by the map (its name there), whatever region it is in
    Travel(&'static str),
    /// an item each party member tries once, one after another, until the objective is done (a stuck lever each may
    /// put their strength to once); given up when all have tried
    TryEach(&'static str),
    /// ride a platform: the whole party stands by the lever on it, then the host uses it; where the platform stands
    /// elsewhere, the nearest of the levers that call it is used first
    Ride(&'static str, &'static [&'static str]),
    /// set gems the party carries in an altar's sockets: the altar, the gems that fit it, and how many it takes
    Socket(&'static str, &'static [&'static str], usize),
}

/// When an objective is done.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Done {
    /// the party is in another level than this one
    LeftLevel(&'static str),
    /// the character is in the party
    InParty(&'static str),
    /// a quest step is unlocked
    Step(&'static str, &'static str),
    /// the host is within some metres of an object
    Near(&'static str, f64),
    /// an object is destroyed
    Destroyed(&'static str),
    /// a character is dead
    Dead(&'static str),
    /// either is done
    Either(&'static Done, &'static Done),
    /// a global story flag is set
    Flag(&'static str),
    /// the host is at least this level
    Level(i64),
    /// the named objective was given up (nothing more to gain from it)
    GivenUp(&'static str),
    /// a global story flag is not set (an objective of one branch of the story is done with where the other is played)
    Unset(&'static str),
    /// a door (or whatever opens) is open
    Opened(&'static str),
    /// the host stands lower than this height
    Below(f64),
    /// the host stands higher than this height
    Above(f64),
    /// the host is farther than some metres from an object
    Far(&'static str, f64),
    /// a story flag is set on an object (the flag, then the object)
    On(&'static str, &'static str),
    /// an item is there to see (the story has brought it forth)
    There(&'static str),
    /// an item is in the pack of one of the party
    Held(&'static str),
    /// an item is in nobody's pack of the party
    Lacks(&'static str),
    /// the host is below this level (what the objective asks is beyond the party for now: it is left until then)
    Under(i64),
    /// somebody (or something) is not there to see any more (the story has taken it away)
    Gone(&'static str),
}

/// One objective.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Objective {
    /// its name, for the log
    pub name: &'static str,
    /// the level it is pursued in
    pub level: &'static str,
    /// what to do
    pub goal: Goal,
    /// when it is done
    pub done: Done,
    /// dialog answers to prefer while pursuing it (words found in the answer, case ignored)
    pub prefer: &'static [&'static str],
    /// dialog answers to avoid while pursuing it
    pub avoid: &'static [&'static str],
    /// pursued in combat too, before fighting (the Nautiloid's transponder is used under fire)
    pub in_combat: bool,
    /// enemies struck first in the fights met while pursuing it (a fight's leader: it ends with him)
    pub focus: &'static [&'static str],
    /// who is kept alive in those fights beside the party (healed when hurt)
    pub guard: &'static [&'static str],
    /// spells cast on each of those kept alive before the talk that brings the fight on (by whoever in the party
    /// knows them and has the slots)
    pub wards: &'static [&'static str],
    /// whether it leads into a hard fight: the party takes a long rest first when it is worn
    pub rested: bool,
    /// global story flags that tell the objective went wrong beyond mending (a roll failed and turned a talk into a
    /// fight the party cannot win): the last save is loaded, as a player loads one
    pub undo: &'static [&'static str],
    /// whether the game is left unsaved when this objective begins (it carries on what the one before began, and
    /// what goes wrong in it is taken back to before both)
    pub unsaved: bool,
    /// whether the host pursues it alone: the others are parted from its group and stay where they stand (a walk
    /// only one may take: those who follow take their own way, and where every step off the way kills, they die)
    pub alone: bool,
    /// who must not see the host while it pursues it (they set back whom they see: the host goes hidden, and
    /// steps on only where none of them looks)
    pub unseen: &'static [&'static str],
    /// whether a check of the host's lies ahead (a talk that turns on one roll): the cleric's guidance is kept on
    /// it while it walks there
    pub guided: bool,
}

/// An objective with nothing wished for in dialogs or fights.
const fn plain(name: &'static str, level: &'static str, goal: Goal, done: Done) -> Objective {
    Objective {
        name,
        level,
        goal,
        done,
        prefer: &[],
        avoid: &[],
        in_combat: false,
        focus: &[],
        guard: &[],
        wards: &[],
        rested: false,
        undo: &[],
        unsaved: false,
        alone: false,
        unseen: &[],
        guided: false,
    }
}

/// Answers that bring a companion along.
pub(crate) const RECRUIT: &[&str] = &["join", "come with", "travel with", "together", "with me", "come along", "we could use", "need all the help", "stay with me", "rejoin"];

/// Answers that pull Gale out of the portal and bring him along.
const GALE_ANSWERS: &[&str] = &["pull", "grab", "help", "join", "come with", "travel with", "together", "with me", "stay with me", "rejoin"];

/// Shadowheart.
pub const SHADOWHEART: &str = "S_Player_ShadowHeart_3ed74f06-3c60-42dc-83f6-f034cb47c679";
/// Lae'zel.
pub const LAEZEL: &str = "S_Player_Laezel_58a69333-40bf-8358-1d17-fff240d7fb12";
/// The bottom of the cage Lae'zel hangs in at the crash site.
pub const LAEZEL_CAGE: &str = "S_CHA_CageBottom_S_LT_PLT_CHA_CageBottom_106fde0f-c09d-8920-3204-dc169a0ef008";
/// Gale.
pub const GALE: &str = "S_Player_Gale_ad9af97d-75da-406a-ae13-7071c563f604";
/// Astarion, who waylays the party on the hill above the crash site.
pub const ASTARION: &str = "S_Player_Astarion_c7c13742-bacd-460a-8f65-f864fe41f255";
/// Wyll, who fights at the grove's gate and then trains the tieflings' children inside.
pub const WYLL: &str = "S_Player_Wyll_c774d764-4a17-48dc-b470-32ace9ce447d";
/// Karlach, who hides by the river north of the risen road.
pub const KARLACH: &str = "S_Player_Karlach_2c76687d-93a2-477b-8b18-8a14b549304c";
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
/// Isobel, the cleric whose light shelters the Last Light Inn from the shadow curse.
pub const ISOBEL: &str = "S_GLO_Isobel_263bfbfc-6160-46f4-a9e1-1089cdb5c211";
/// Jaheira, who leads the Harpers at the Last Light Inn.
pub const JAHEIRA: &str = "S_Player_Jaheira_91b6b200-7d00-4d62-8dc9-99e8339dfa1a";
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
/// The flag set once the party has gone down from the Thorm mausoleum into the Gauntlet of Shar.
const IN_GAUNTLET: &str = "SHA_PartyProgress_EnteredSharTemple_d212e499-d006-4043-9dee-8aac504098e5";
/// The three buttons under the paintings of the Thorm mausoleum, in the order that opens its secret doors
/// (Act2_SHA_Mausoleum.txt: any other order turns the traps on).
const MAUSOLEUM_BUTTONS: &[&str] = &[
    "S_SHA_MausoleumPuzzle_Button_000_fe4be1c0-e975-47b0-a8b0-4c842d9adaba",
    "S_SHA_MausoleumPuzzle_Button_001_d3c4b3b1-8bf7-4e7c-8024-6edb6c4b12d1",
    "S_SHA_MausoleumPuzzle_Button_002_5973dbc4-3094-4a05-9d69-c8a514e4151c",
];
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
/// When the Harpers are no way to the drider's lantern: Isobel was taken (they fell with the inn), or the convoy
/// already waits for the party alone.
const NO_HARPERS: Done = Done::Either(&Done::Flag(ISOBEL_TAKEN), &Done::Flag(CONVOY_FOUND));
/// Branthos, the Harper who leads the ambush of the drider's convoy.
const BRANTHOS: &str = "S_SCL_Drider_Harper_Melee_000_b9f6bb1e-f4cd-4bb3-a7f0-80aad9bae8c8";
/// Kar'niss, the drider who leads the Absolute's convoys through the shadows by his moonlantern.
const DRIDER: &str = "S_SCL_Drider_aa59ce01-3d2e-42e8-a539-c07e0ea292ab";
/// The drider's moonlantern, a pixie caught inside it.
const MOONLANTERN: &str = "S_GLO_DriderMoonlantern_4591d212-8f1b-4b85-880c-dc94f76702f4";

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
/// The wall across the dark way through the Soft-Step trial's hall.
const SOFT_STEP_WALL: &str = "S_SHA_LightTrial_SecretSlidingWall_8b379499-f6c5-479a-9e2b-2e2b51868dde";
/// The locked door before the Soft-Step trial's gem.
const SOFT_STEP_DOOR: &str = "S_SHA_LightTrial_GoalDoor_b4422935-6cb2-4390-82e1-a8d9ad3bc46b";
/// The Soft-Step trial is won.
const SOFT_STEP_OVER: Done = Done::On(TRIAL_PASSED, SOFT_STEP);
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
/// The portal out of the Shadowfell, there once the Nightsong's fate is decided.
const SHADOWFELL_EXIT: &str = "S_SHA_NightsongPrison_ExitPortal_3e872c6c-95d1-47ef-85b5-bfa835ebb525";
/// The party is in the Shadowfell.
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
/// The stone at the shaft's head that calls the disc up.
const DISC_CALL: &str = "S_SHA_Disc_SummonStone_Entrance_c6487f7b-8dc3-42ac-8e63-b3534be96281";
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

/// The main line, in order.
pub const MAIN_LINE: &[Objective] = &[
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
    plain("gain experience in the Mountain Pass", "CRE_Main_A", Goal::Hunt, Done::Level(5)),
    // Under the monastery lies the githyanki crèche: its warriors are of level 5 and more and worth much, and on
    // the story's easiest difficulty of little life. Its two guards lock the gate behind them; the lever beside it
    // opens it, and the door behind leads in. (Hunted by what the party can take on, like anywhere; left when
    // nothing is.)
    plain("open the gate of the githyanki crèche", "CRE_Main_A", Goal::Use(CRECHE_GATE_LEVER), Done::Either(&Done::Opened(CRECHE_GATE), &Done::Either(&IN_CRECHE, &MONASTERY_DONE))),
    plain("enter the githyanki crèche", "CRE_Main_A", Goal::Use(CRECHE_WAY_IN), Done::Either(&IN_CRECHE, &MONASTERY_DONE)),
    plain("gain experience in the githyanki crèche", "CRE_Main_A", Goal::Hunt, Done::Level(5)),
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
    // (GLO_Pixie.txt: the pixie's ward ends when the party leaves these lands, and her bell calls her back. Rung
    // before anything else here: without the ward the curse wears the party down, and much of what follows takes
    // the ward for granted. She wants her rhyme said, "Oh, my lovely Dolly thrice ...": nothing else moves her.)
    Objective { prefer: &["lovely dolly thrice"], ..plain("ring the pixie's bell for her ward", "SCL_Main_A", Goal::Use(PIXIE_BELL), Done::Either(&Done::Flag(PIXIE_WARD), &Done::Lacks(PIXIE_BELL))) },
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
        prefer: &["protect", "blessing", "curse", "moonrise"],
        guard: &[ISOBEL],
        wards: &["Target_WardingBond", "Target_Sanctuary"],
        rested: true,
        ..plain("ask Isobel for her blessing", "SCL_Main_A", Goal::Talk(ISOBEL), Done::Either(&Done::Flag(ISOBEL_BLESSED), &ISOBEL_LEFT_BE))
    },
    // The inn stands only if Marcus and every one of his ghouls fall before she does
    // (Act2_HAV_TakingIsobel_Capture.txt); when she falls its people turn on the party, the shadows lay siege to
    // it, and the story goes on without them.
    Objective {
        prefer: &["protect", "defend", "won't let", "stand with"],
        avoid: &["take her", "she's yours", "step aside"],
        guard: &[ISOBEL],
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
    Objective {
        prefer: &["lead the way", "ambush", "join", "help", "ready", "with you"],
        avoid: &["side with the drider", "warn", "wait here", "too late", "need time"],
        ..plain("ambush the drider with the Harpers", "SCL_Main_A", Goal::Talk(BRANTHOS), Done::Either(&Done::Dead(DRIDER), &NO_HARPERS))
    },
    // The drider (level 6, with a convoy of goblins) and what lies beyond are meant for a party of level 5 and more,
    // the temple under the town for one of level 6: experience first, from what these lands hold that the party can
    // take on.
    plain("gain experience in the shadow-cursed lands", "SCL_Main_A", Goal::Hunt, Done::Level(6)),
    // Without the Harpers: the convoy comes to its ambush spot for a party that walks into the road alone, and is
    // fought there for the lantern.
    plain("find the drider's convoy", "SCL_Main_A", Goal::Reach(CONVOY_ALONE, 3.0), Done::Either(&Done::Flag(CONVOY_FOUND), &Done::Dead(DRIDER))),
    // A convoy that was not talked out of its lantern (it went on unseen, or the talk was given up) waits, hostile,
    // at the edge of the town's blight, and there it only fights: two goblins, an archer, a worg and two half-orcs
    // of little life, and the drider of much. The party goes in rested, and strikes the weak ones down first (each
    // one down is blows the party is spared; the drider last).
    Objective {
        rested: true,
        guard: &[super::HOST],
        wards: &["Target_Bless"],
        ..plain("fight the drider's convoy for his lantern", "SCL_Main_A", Goal::Attack(DRIDER), Done::Either(&Done::Dead(DRIDER), &Done::Flag(LANTERN_GIVEN)))
    },
    Objective { prefer: PIXIE_ANSWERS, avoid: &["keep you", "stay in"], ..plain("take the drider's moonlantern and free its pixie", "SCL_Main_A", Goal::Take(MOONLANTERN), Done::Flag(PIXIE_WARD)) },
    // The mausoleum's halls lie far off on the level's map, behind its door (a way in that is no walk): the door is
    // walked up to and used.
    plain(
        "enter the Thorm mausoleum",
        "SCL_Main_A",
        Goal::Use(MAUSOLEUM_DOOR),
        Done::Either(
            &Done::Near("S_SHA_MausoleumPuzzle_Button_000_fe4be1c0-e975-47b0-a8b0-4c842d9adaba", MAUSOLEUM_WIDE),
            &Done::Either(&Done::Opened("S_SHA_Mausoleum_SecretDoor_000_5c9a72eb-fe02-404c-ad4f-4cb44c6fae73"), &Done::Flag(IN_GAUNTLET)),
        ),
    ),
    // Act2_SHA_Mausoleum.txt: the Thorm mausoleum in the cursed town (the pixie's ward holds there). Its three
    // buttons pressed in order open the secret doors; behind them a gem takes the party down into the Gauntlet of
    // Shar, where the Nightsong is kept. Nothing at Moonrise is needed first (Act2_MOO_Misc.txt: the assault only
    // needs the Nightsong freed).
    plain(
        "open the Thorm mausoleum's secret doors",
        "SCL_Main_A",
        Goal::UseEach(MAUSOLEUM_BUTTONS),
        Done::Either(&Done::Opened("S_SHA_Mausoleum_SecretDoor_000_5c9a72eb-fe02-404c-ad4f-4cb44c6fae73"), &Done::Flag(IN_GAUNTLET)),
    ),
    plain("go down into the Gauntlet of Shar", "SCL_Main_A", Goal::Use("S_SHA_Mausoleum_TempleTeleporter_d2cf7c3d-d9bb-4ae4-8764-d7e95b62a6b7"), Done::Flag(IN_GAUNTLET)),
    // Act2_SHA_Crypt.txt: the entrance hall's rings throw back whoever crosses them until the device at their heart
    // is used; then the doors onward open.
    plain(
        "still the rings of the Gauntlet's entrance",
        "SCL_Main_A",
        Goal::Use("S_SHA_Crypt_TrapDefuser_03ba50b7-b34d-4416-9e90-72d6d8bb08c4"),
        Done::Opened("S_SHA_Crypt_DoorToWestCrypt_220e44f0-85df-40d1-9519-404837d84ce8"),
    ),
    // Act2_SHA_Trials_Generics.txt: the Gauntlet's three trials, each begun by an offering of blood at its statue,
    // each won by taking the umbral gem at its end; the gems open the way down to the Nightsong. The Faith-Leap
    // trial is a walk over a path no eye sees (the map knows it: what is not the path lies in the level's deadly
    // spaces, and the air above the hall's floor does too: nobody jumps there); the Self-Same trial a fight with
    // the party's doubles (the gem is not there to take before the last of them falls); the Soft-Step trial a walk
    // past watching shadows (seen, the walker is set back at the start: the party goes hidden, and veiled if it can).
    Objective {
        prefer: TRIAL_ANSWERS,
        ..plain("begin the Faith-Leap trial", "SCL_Main_A", Goal::Use(FAITH_LEAP), Done::Either(&Done::On(TRIAL_BEGUN, FAITH_LEAP), &Done::On(TRIAL_PASSED, FAITH_LEAP)))
    },
    Objective { unsaved: true, alone: true, ..plain("take the Faith-Leap trial's gem", "SCL_Main_A", Goal::Take(FAITH_LEAP_GEM), Done::On(TRIAL_PASSED, FAITH_LEAP)) },
    // (Back by the stone at the path's end, lit once the trial is won: it sets its user down where the trial began.
    // Alone still: the others wait there, and would cross the hall's floor to a host they are linked to.)
    Objective {
        unsaved: true,
        alone: true,
        ..plain("come back from the Faith-Leap trial", "SCL_Main_A", Goal::Use(FAITH_LEAP_END), Done::Either(&Done::Far(FAITH_LEAP_END, FAITH_LEAP_HALL), &Done::Above(FAITH_LEAP_ROOF)))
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
    // (The gem lies behind a locked door at the hall's far end. Its key lies by the hall's middle; the dark way
    // there leads through a wall that a button beside it slides open.)
    Objective {
        unsaved: true,
        unseen: &SOFT_STEP_SHADOWS,
        ..plain("take the key of the Soft-Step trial", "SCL_Main_A", Goal::Take(SOFT_STEP_KEY), Done::Either(&Done::Held(SOFT_STEP_KEY), &SOFT_STEP_OVER))
    },
    Objective {
        unsaved: true,
        unseen: &SOFT_STEP_SHADOWS,
        ..plain("open the hidden wall of the Soft-Step trial", "SCL_Main_A", Goal::Use(SOFT_STEP_BUTTON), Done::Either(&Done::Opened(SOFT_STEP_WALL), &SOFT_STEP_OVER))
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
    Objective {
        prefer: ORTHON_ANSWERS,
        avoid: &["attack", "kill you", "fight", "die", "shar"],
        ..plain("tell the orthon the last justiciar is dead", "SCL_Main_A", Goal::Talk(ORTHON), Done::Either(&Done::Gone(ORTHON), &Done::Either(&Done::Flag(ORTHON_DEFEATED), &Done::Held(ORTHON_GEM))))
    },
    plain("take the orthon's gem", "SCL_Main_A", Goal::Take(ORTHON_GEM), Done::Either(&Done::Held(ORTHON_GEM), &Done::Flag(NIGHTSONG_OPEN))),
    plain("ride the disc down the Gauntlet's shaft", "SCL_Main_A", Goal::Ride(DISC_DOWN, &[DISC_CALL]), Done::Either(&Done::Below(SHAFT_MIDWAY), &Done::Flag(NIGHTSONG_OPEN))),
    plain("open the Nightsong's door with three gems", "SCL_Main_A", Goal::Socket(LOWER_ALTAR, &UMBRAL_GEMS, 3), Done::Flag(NIGHTSONG_OPEN)),
    // Isobel, before the Shadowfell: she dies when the party enters it with her unsaved, and the inn's Harpers with
    // her, who would storm the towers beside the party. A party of level 5 that strikes twice a turn stands where
    // one of level 4 fell: it goes back for her now. Marcus comes down on her as her talk ends (or as the party
    // walks in, where she has said her piece before): he is struck first, she is warded and kept on her feet, and
    // a fight in which she is taken is taken back. One objective for the talk and the fight: no moment lies
    // between the two.
    Objective {
        prefer: &["protect", "blessing", "curse", "moonrise", "defend", "won't let", "stand with"],
        avoid: &["take her", "she's yours", "step aside"],
        guard: &[ISOBEL],
        focus: &[MARCUS],
        wards: &["Target_WardingBond", "Target_Sanctuary"],
        rested: true,
        undo: &[ISOBEL_TAKEN],
        ..plain("save Isobel before the Shadowfell", "SCL_Main_A", Goal::Talk(ISOBEL), ISOBEL_SAVED)
    },
    // Act2_SHA_NightsongPrison.txt: behind the door a pool leads into the Shadowfell, where the Nightsong is held.
    // Using it asks whether the party is gathered, then whether it is ready (there is no way back to what the
    // lands still held: the act's point of no return), and takes all of it there. Shadowheart has her say at the
    // pool when the party never fetched the spear she was to kill with: the party goes on without it.
    Objective {
        prefer: &["enter", "step into", "ready", "go on", "let's go", "insist", "without"],
        avoid: &["not yet", "wait", "look for", "find the spear", "turn back", "leave"],
        rested: true,
        ..plain("step into the pool to the Shadowfell", "SCL_Main_A", Goal::Use(SHADOWFELL_POOL), Done::Either(&Done::Flag(IN_THE_SHADOWFELL), &Done::Flag(NIGHTSONG_FATE)))
    },
    // The necromancer Balthazar stands by her, come to take her to Moonrise for his master (who cannot die while
    // she is held): the party refuses him, and he raises his dead against it.
    Objective {
        prefer: &["won't let", "not let you", "stop you", "free her", "over my", "no."],
        avoid: &["take her", "help you", "agree", "as you wish", "she's yours"],
        focus: &[NECROMANCER],
        ..plain(
            "refuse the necromancer the Nightsong",
            "SCL_Main_A",
            Goal::Talk(NIGHTSONG),
            Done::Either(&Done::Flag(NECROMANCER_BETRAYED), &Done::Either(&Done::Dead(NECROMANCER), &Done::Flag(NIGHTSONG_FATE))),
        )
    },
    // (He is struck first, and kept from casting where his will fails him: the dead he raises fall with him no
    // sooner, but nothing in that fight strikes as he does.)
    Objective { focus: &[NECROMANCER], ..plain("kill the necromancer", "SCL_Main_A", Goal::Attack(NECROMANCER), Done::Either(&Done::Dead(NECROMANCER), &Done::Flag(NIGHTSONG_FATE))) },
    // With him dead her fate is Shadowheart's to decide (she was sent to kill her): left to choose for herself,
    // told twice that the choice is hers, she spares her. Forbidding her turns on a hard check and may lose her.
    Objective {
        prefer: &["your choice", "trust you", "up to you", "your decision", "you decide", "free her", "release"],
        avoid: &["kill", "do it", "shar", "persuasion", "stop", "don't", "forbid"],
        undo: &[NIGHTSONG_KILLED],
        ..plain("see the Nightsong freed", "SCL_Main_A", Goal::Talk(NIGHTSONG), Done::Flag(NIGHTSONG_FATE))
    },
    plain("leave the Shadowfell", "SCL_Main_A", Goal::Use(SHADOWFELL_EXIT), Done::Unset(IN_THE_SHADOWFELL)),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drider_is_talked_out_of_his_lantern() {
        use crate::play::dialog::{choose, Answer};
        let pick = |texts: &[&'static str]| {
            let offered: Vec<Answer> = texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: t.to_string() }).collect();
            choose(&offered, DRIDER_ANSWERS, DRIDER_AVOID).map(|i| texts[i])
        };
        // (The lines of SCL_Drider_PlayersAmbush, as a barbarian is offered them.)
        assert_eq!(
            pick(&["1. The Absolute protected me.", "2. Never mind me, how have you survived the curse?", "3. [BARBARIAN] ROAR.", "4. Attack the drider."]),
            Some("1. The Absolute protected me.")
        );
        assert_eq!(
            pick(&["1. [DECEPTION] The Absolute guided me to you. She said I was to take yours.", "2. Lantern? Is that what protects you out here?", "3. Attack the drider."]),
            Some("2. Lantern? Is that what protects you out here?")
        );
        assert_eq!(
            pick(&[
                "1. [INTIMIDATION] That lantern is mine - by order of the Absolute. Drop it, or I'll boil your brain inside your skull.",
                "2. [BARBARIAN] [INTIMIDATION] No - that lantern is mine, by order of the Absolute. Give it - now.",
                "3. Thank you - let's go.",
                "4. Or I could kill you and take that light.",
            ]),
            Some("2. [BARBARIAN] [INTIMIDATION] No - that lantern is mine, by order of the Absolute. Give it - now.")
        );
        assert_eq!(pick(&["1. Good. You may go now.", "2. So how does this work, exactly?", "3. Attack the drider."]), Some("1. Good. You may go now."));
        assert_eq!(
            pick(&["1. [DECEPTION] The Absolute has blessed you. You will be safe.", "2. [BARBARIAN] [INTIMIDATION] GO. NOW.", "3. Attack the drider."]),
            Some("2. [BARBARIAN] [INTIMIDATION] GO. NOW.")
        );
        // (Anybody else's: the lines without a class.)
        assert_eq!(
            pick(&["1. [DECEPTION] The Absolute has blessed you. You will be safe.", "2. [INTIMIDATION] The Absolute wants you to go. Now!", "3. Attack the drider."]),
            Some("2. [INTIMIDATION] The Absolute wants you to go. Now!")
        );
    }

    #[test]
    fn every_objective_names_a_guid() {
        for o in MAIN_LINE {
            let target = match o.goal {
                Goal::Use(t) | Goal::Talk(t) | Goal::Reach(t, _) | Goal::Attack(t) | Goal::Take(t) | Goal::TryEach(t) | Goal::Ride(t, _) | Goal::Socket(t, ..) => t,
                Goal::UseEach(items) => {
                    assert!(!items.is_empty() && items.iter().all(|t| t.len() > 36 && t.as_bytes()[t.len() - 37] == b'_'), "{}", o.name);
                    continue;
                }
                Goal::Hunt | Goal::Travel(_) => continue,
            };
            assert!(target.len() > 36 && target.as_bytes()[target.len() - 37] == b'_', "{}: {target}", o.name);
        }
    }
}
