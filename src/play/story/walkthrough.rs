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
}

/// An objective with nothing wished for in dialogs or fights.
const fn plain(name: &'static str, level: &'static str, goal: Goal, done: Done) -> Objective {
    Objective { name, level, goal, done, prefer: &[], avoid: &[], in_combat: false, focus: &[], guard: &[], wards: &[], rested: false, undo: &[], unsaved: false }
}

/// Answers that bring a companion along.
const RECRUIT: &[&str] = &["join", "come with", "travel with", "together", "with me", "come along", "we could use", "need all the help", "stay with me", "rejoin"];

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
/// When the Harpers are no way to the drider's lantern: Isobel was taken (they fell with the inn), or the convoy
/// already waits for the party alone.
const NO_HARPERS: Done = Done::Either(&Done::Flag(ISOBEL_TAKEN), &Done::Flag(CONVOY_FOUND));
/// Branthos, the Harper who leads the ambush of the drider's convoy.
const BRANTHOS: &str = "S_SCL_Drider_Harper_Melee_000_b9f6bb1e-f4cd-4bb3-a7f0-80aad9bae8c8";
/// Kar'niss, the drider who leads the Absolute's convoys through the shadows by his moonlantern.
const DRIDER: &str = "S_SCL_Drider_aa59ce01-3d2e-42e8-a539-c07e0ea292ab";
/// The drider's moonlantern, a pixie caught inside it.
const MOONLANTERN: &str = "S_GLO_DriderMoonlantern_4591d212-8f1b-4b85-880c-dc94f76702f4";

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
    // Act1_DEN_RaidingParty.txt: goblins raid the Emerald Grove's gate as the party comes near; driving them off is the
    // first real fight (the experience is needed: Act 2 is meant for level 5).
    plain(
        "drive the goblin raid off the grove's gate",
        "WLD_Main_A",
        Goal::Reach("S_DEN_ApproachingGatesVB_211654fb-d641-4d84-a8f6-52b32de8320a", 4.0),
        Done::Flag("DEN_RaidingParty_Quest_GoblinRaidOver_98712d90-c46b-20c4-c4df-02c0117e85a5"),
    ),
    // The Mountain Pass warns a party below level 5 ("bitterly difficult"): experience first.
    plain("gain experience", "WLD_Main_A", Goal::Hunt, Done::Level(5)),
    // GLO_LevelSwap_PostEA.txt: the plains' teleporter to the Mountain Pass (CRE_Main_A). The road passes the bridge
    // where a githyanki patrol questions the party (Lae'zel answers for it): told the truth, the patrol's captain has
    // the party killed; played along with, the patrol flies off.
    Objective {
        prefer: &["play along"],
        ..plain("take the road to the Mountain Pass", "WLD_Main_A", Goal::Use("S_PLA_TeleporterToCrecheFromPlains_016525f4-0ddd-4cf1-85ab-3feaa6f6292a"), Done::LeftLevel("WLD_Main_A"))
    },
    // The Mountain Pass: its undead (a ghast and giant skeletons of level 6) guard the trail down to Act 2: experience
    // first, from what the pass has that the party can take on (given up when nothing is left).
    plain("gain experience in the Mountain Pass", "CRE_Main_A", Goal::Hunt, Done::Level(5)),
    // The Mountain Pass's way down into the Shadow-Cursed Lands (SCL_Main_A): Act 2.
    plain("go down to the Shadow-Cursed Lands", "CRE_Main_A", Goal::Use("S_CRE_TeleporterToSCL02_45ddbbd7-9316-477a-8e37-1d11256b40f6"), Done::LeftLevel("CRE_Main_A")),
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
    // Act2_HAV_TakingIsobel.txt: Isobel's blessing keeps the curse off the party outside the inn (not in the town's
    // blight), and the Harpers at the bridge only take a blessed party along. Marcus comes for her as that
    // conversation ends, with six winged ghouls, and strikes her first: so before it she is warded (a warding bond
    // halves what she takes for the day, a sanctuary turns the first blows away from her).
    Objective {
        prefer: &["protect", "blessing", "curse", "moonrise"],
        guard: &[ISOBEL],
        wards: &["Target_WardingBond", "Target_Sanctuary"],
        rested: true,
        ..plain(
            "ask Isobel for her blessing",
            "SCL_Main_A",
            Goal::Talk(ISOBEL),
            Done::Either(&Done::Flag("HAV_TakingIsobel_Event_GiveOintment_efb6aed5-fd07-433b-b0c5-b980bf77bb2c"), &Done::Flag(ISOBEL_TAKEN)),
        )
    },
    // The inn stands only if Marcus and every one of his ghouls fall before she does
    // (Act2_HAV_TakingIsobel_Capture.txt); when she falls its people turn on the party, the shadows lay siege to
    // it, and the story goes on without them.
    Objective {
        prefer: &["protect", "defend", "won't let", "stand with"],
        avoid: &["take her", "she's yours", "step aside"],
        guard: &[ISOBEL],
        ..plain("defend Isobel", "SCL_Main_A", Goal::Talk(ISOBEL), Done::Either(&Done::Flag("HAV_TakingIsobel_State_DefendedIsobel_0d0255e4-dd08-47d7-9b40-cce21ec4a5bd"), &Done::Flag(ISOBEL_TAKEN)))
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
    // The drider (level 6, with a convoy of goblins) and what lies beyond are meant for a party of level 5 and more:
    // experience first, from what these lands hold that the party can take on.
    plain("gain experience in the shadow-cursed lands", "SCL_Main_A", Goal::Hunt, Done::Level(5)),
    // A party still short of that level, with nothing left here that it can take on, goes back by the map to where
    // it can still grow: the wilderness it hurried through (its hunt there is the wilderness's own objective, and
    // the road back the same as the first time). Once that hunt too has nothing left, the party makes do.
    plain("go back to the wilderness for experience", "SCL_Main_A", Goal::Travel("Blighted Village"), Done::Either(&Done::Level(5), &Done::GivenUp("gain experience"))),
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
                Goal::Use(t) | Goal::Talk(t) | Goal::Reach(t, _) | Goal::Attack(t) | Goal::Take(t) => t,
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
