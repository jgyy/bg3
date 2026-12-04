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
    /// hunt the enemies the party can beat, for their experience (see [`super::hunt`])
    Hunt,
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
    /// either is done
    Either(&'static Done, &'static Done),
    /// a global story flag is set
    Flag(&'static str),
    /// the host is at least this level
    Level(i64),
    /// the named objective was given up (nothing more to gain from it)
    GivenUp(&'static str),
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

/// The main line, in order.
pub const MAIN_LINE: &[Objective] = &[
    // The Nautiloid (TUT_Helm.txt): using the helm's control panel (the transponder) starts the crash.
    Objective {
        name: "use the Nautiloid's transponder",
        level: "TUT_Avernus_C",
        goal: Goal::Use("S_TUT_Helm_ControlPanel_bcbba417-6403-40a6-aef6-6785d585df2a"),
        done: Done::LeftLevel("TUT_Avernus_C"),
        prefer: &[],
        avoid: &[],
        in_combat: true,
    },
    // The crash site (WLD_Main_A): three companions for a party of four.
    Objective { name: "recruit Shadowheart", level: "WLD_Main_A", goal: Goal::Talk(SHADOWHEART), done: Done::InParty(SHADOWHEART), prefer: RECRUIT, avoid: &[], in_combat: false },
    // Act1_CHA_LaezelRecruit.txt: the tieflings sent off (the dialog), the cage's bottom is broken to let her down.
    Objective {
        name: "break Lae'zel's cage",
        level: "WLD_Main_A",
        goal: Goal::Attack(LAEZEL_CAGE),
        done: Done::Either(&Done::Destroyed(LAEZEL_CAGE), &Done::InParty(LAEZEL)),
        prefer: &[],
        avoid: &[],
        in_combat: false,
    },
    Objective { name: "recruit Lae'zel", level: "WLD_Main_A", goal: Goal::Talk(LAEZEL), done: Done::InParty(LAEZEL), prefer: RECRUIT, avoid: &[], in_combat: false },
    // Act1_ORI_Gale_PostEA.txt (it replaces the older spotting in Act1_ORI_Gale.txt): using the waypoint's shrine,
    // where Gale's hand reaches out of a portal, starts his recruitment dialog.
    Objective {
        name: "recruit Gale",
        level: "WLD_Main_A",
        goal: Goal::Use("S_CHA_WaypointShrine_Top_PreRecruitment_b3c94e77-15ab-404c-b215-0340e398dac0"),
        done: Done::InParty(GALE),
        prefer: GALE_ANSWERS,
        avoid: &[],
        in_combat: false,
    },
    // Act1_DEN_RaidingParty.txt: goblins raid the Emerald Grove's gate as the party comes near; driving them off is the
    // first real fight (the experience is needed: Act 2 is meant for level 5).
    Objective {
        name: "drive the goblin raid off the grove's gate",
        level: "WLD_Main_A",
        goal: Goal::Reach("S_DEN_ApproachingGatesVB_211654fb-d641-4d84-a8f6-52b32de8320a", 4.0),
        done: Done::Flag("DEN_RaidingParty_Quest_GoblinRaidOver_98712d90-c46b-20c4-c4df-02c0117e85a5"),
        prefer: &[],
        avoid: &[],
        in_combat: false,
    },
    // The Mountain Pass warns a party below level 5 ("bitterly difficult"): experience first.
    Objective { name: "gain experience", level: "WLD_Main_A", goal: Goal::Hunt, done: Done::Level(5), prefer: &[], avoid: &[], in_combat: false },
    // GLO_LevelSwap_PostEA.txt: the plains' teleporter to the Mountain Pass (CRE_Main_A).
    Objective {
        name: "take the road to the Mountain Pass",
        level: "WLD_Main_A",
        goal: Goal::Use("S_PLA_TeleporterToCrecheFromPlains_016525f4-0ddd-4cf1-85ab-3feaa6f6292a"),
        done: Done::LeftLevel("WLD_Main_A"),
        prefer: &[],
        avoid: &[],
        in_combat: false,
    },
    // The Mountain Pass: its undead (a ghast and giant skeletons of level 6) guard the trail down to Act 2: experience
    // first, from what the pass has that the party can take on (given up when nothing is left).
    Objective { name: "gain experience in the Mountain Pass", level: "CRE_Main_A", goal: Goal::Hunt, done: Done::Level(5), prefer: &[], avoid: &[], in_combat: false },
    // The Mountain Pass's way down into the Shadow-Cursed Lands (SCL_Main_A): Act 2.
    Objective {
        name: "go down to the Shadow-Cursed Lands",
        level: "CRE_Main_A",
        goal: Goal::Use("S_CRE_TeleporterToSCL02_45ddbbd7-9316-477a-8e37-1d11256b40f6"),
        done: Done::LeftLevel("CRE_Main_A"),
        prefer: &[],
        avoid: &[],
        in_combat: false,
    },
    // Act 2 (SCL_Main_A): the shadow-cursed lands; the Last Light Inn (Act2_HAV_*.txt), where Isobel's light keeps the
    // curse off, is where the Harpers are and the act's quests start.
    Objective { name: "reach the Last Light Inn", level: "SCL_Main_A", goal: Goal::Reach(ISOBEL, 20.0), done: Done::Near(ISOBEL, 25.0), prefer: &[], avoid: &[], in_combat: false },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_objective_names_a_guid() {
        for o in MAIN_LINE {
            let target = match o.goal {
                Goal::Use(t) | Goal::Talk(t) | Goal::Reach(t, _) | Goal::Attack(t) => t,
                Goal::Hunt => continue,
            };
            assert!(target.len() > 36 && target.as_bytes()[target.len() - 37] == b'_', "{}: {target}", o.name);
        }
    }
}
