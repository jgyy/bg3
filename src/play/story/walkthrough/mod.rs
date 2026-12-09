//! The walkthrough's data: the objectives of the story's main line, in order, as read from the game's story scripts
//! (`Mods/Gustav*/Story/RawFiles/Goals/*.txt` in `Gustav.pak`).
//!
//! Each objective belongs to a level; the player pursues the first one of the current level that is not done. Objects
//! are named by their story name and GUID (the GUID is what counts).

use crate::bridge::osi::same;

/// What an objective needs done.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Goal {
    /// use an item: a device, a door, a level's exit (the character walks to it first)
    Use(&'static str),
    /// use an item once: a lever the story answers to only the first time, done with as soon as it was used
    UseOnce(&'static str),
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
    /// walk every part of the level the party can get to (see [`super::explore`])
    Explore,
}

/// When an objective is done.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Done {
    /// the party is in another level than this one
    LeftLevel(&'static str),
    /// the character is in the party
    InParty(&'static str),
    /// the character is not in the party (left behind on purpose: a companion may journey on separately)
    Apart(&'static str),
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
    /// every member of the party is at least this level (what an act is not left without: see [`ACT_LEVELS`])
    PartyLevel(i64),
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
    /// somebody has a status (the status, then who)
    Status(&'static str, &'static str),
    /// an item is there to see (the story has brought it forth)
    There(&'static str),
    /// an item is in the pack of one of the party
    Held(&'static str),
    /// an item is in nobody's pack of the party
    Lacks(&'static str),
    /// somebody (or something) is not there to see any more (the story has taken it away)
    Gone(&'static str),
}

/// Where a hunt seeks its prey.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ground {
    /// anywhere in the level (by the map's waypoints too, where no walk leads to the prey)
    Anywhere,
    /// within some metres of an object, on foot from where the party stands
    Around(&'static str, f64),
    /// lower than a height, on foot from where the party stands
    Below(f64),
}

/// The level the whole party has reached before each act is left, by the player's XP table for each stage (the XP a level
/// takes: 6,500 for the 5th, 34,000 for the 8th, 64,000 for the 10th): the first act's lands (Goblin Camp, late Act 1), the
/// second act's end (Moonrise Towers, Ketheric Thorm), and Lower City before the brain, which nothing leads back from (an
/// act whose hunt finds nothing more to hunt is left as the party is).
pub(crate) const ACT_LEVELS: [i64; 3] = [5, 8, 10];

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
    /// pursued in combat too, before fighting, in the fights against enemies whose names hold this ("" for every
    /// fight): the Nautiloid's transponder is used under the helm's fire, not while fighting the imps on the way
    pub in_combat: Option<&'static str>,
    /// the round of such a fight from which it is pursued so (until it, the fight is fought: its experience and
    /// spoils are had first)
    pub after_round: i64,
    /// enemies (names holding these) not worth fighting for: with only they left, it is pursued so at once
    pub spare: &'static [&'static str],
    /// enemies struck first in the fights met while pursuing it (a fight's leader: it ends with him)
    pub focus: &'static [&'static str],
    /// enemies knocked out rather than killed: the party strikes them with blows only, non-lethal ones (one to be
    /// recruited later)
    pub knock_out: &'static [&'static str],
    /// who is kept alive in those fights beside the party (healed when hurt)
    pub guard: &'static [&'static str],
    /// spells cast on each of those kept alive before the talk that brings the fight on (by whoever in the party
    /// knows them and has the slots)
    pub wards: &'static [&'static str],
    /// spells its fights need cast, each on whom or what: whoever of the party has one casts it on its turn before
    /// anything else (the final fight is won by dominating the brain's crown)
    pub casts: &'static [(&'static str, &'static str)],
    /// whether it leads into a hard fight: the party takes a long rest first when it is worn
    pub rested: bool,
    /// global story flags that tell the objective went wrong beyond mending (a roll failed and turned a talk into a
    /// fight the party cannot win): the last save is loaded, as a player loads one
    pub undo: &'static [&'static str],
    /// what must hold before this objective, and everything after it in its level, is taken up (a gate: while it does not,
    /// the line stops here, and what was given up is tried again)
    pub needs: Option<&'static Done>,
    /// whether the game is left unsaved when this objective begins (it carries on what the one before began, and
    /// what goes wrong in it is taken back to before both)
    pub unsaved: bool,
    /// whether the host pursues it alone: the party is not gathered for it (a walk only one may take)
    pub alone: bool,
    /// whether the others are parted from the host's group and stay where they stand while it goes on (a path only one may
    /// take: those who follow take their own way, and where every step off the way kills, they die; the Faith-Leap trial's
    /// three falls are the whole party's, and the fourth kills)
    pub apart: bool,
    /// who must not see the host while it pursues it (they set back whom they see: the host goes hidden, and
    /// steps on only where none of them looks)
    pub unseen: &'static [&'static str],
    /// whether a check of the host's lies ahead (a talk that turns on one roll): the cleric's guidance is kept on
    /// it while it walks there
    pub guided: bool,
    /// whether it is a side matter: left sooner when nothing comes of it (see `story::OPTIONAL_TIME`), rather
    /// than the story waiting half an hour for it
    pub optional: bool,
    /// whether the map is never taken while it is pursued (what it is after is lost once the party leaves: a
    /// burning inn)
    pub stays: bool,
    /// whether it is done for good once it is done, though it holds only in another level than its own (a journey to
    /// another land: not taken up again when the party comes back)
    pub once: bool,
    /// whether it is only a way out of a part of the level, taken up no more once a later step has been under way
    /// (exploring back that way would otherwise march the party out again and again)
    pub passage: bool,
    /// where a hunt seeks its prey (a hunt kept to one part of a level goes nowhere by the map: a journey to prey
    /// elsewhere would undo what brought the party here, and the objective before it would bring it back)
    pub ground: Ground,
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
        in_combat: None,
        after_round: 0,
        spare: &[],
        focus: &[],
        knock_out: &[],
        guard: &[],
        wards: &[],
        casts: &[],
        rested: false,
        undo: &[],
        needs: None,
        unsaved: false,
        alone: false,
        apart: false,
        unseen: &[],
        guided: false,
        optional: false,
        stays: false,
        once: false,
        passage: false,
        ground: Ground::Anywhere,
    }
}

mod act1;
mod act2;
pub(crate) use act2::MOONRISE_VISIT;
mod act3;
pub(crate) mod interlude;
pub mod progress;

/// Answers that bring a companion along.
pub(crate) const RECRUIT: &[&str] = &["join", "come with", "travel with", "together", "with me", "come along", "we could use", "need all the help", "stay with me", "rejoin"];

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
/// Isobel, the cleric whose light shelters the Last Light Inn from the shadow curse.
pub const ISOBEL: &str = "S_GLO_Isobel_263bfbfc-6160-46f4-a9e1-1089cdb5c211";
/// Jaheira, who leads the Harpers at the Last Light Inn.
pub const JAHEIRA: &str = "S_Player_Jaheira_91b6b200-7d00-4d62-8dc9-99e8339dfa1a";
/// The druid Halsin: a companion from the second act on.
pub const HALSIN: &str = "S_GLO_Halsin_7628bc0e-52b8-42a7-856a-13a6fd413323";
/// Minthara, the drow commander of the goblins (knocked out in the first act, not killed).
pub const MINTHARA: &str = "S_GOB_DrowCommander_25721313-0c15-4935-8176-9f134385451b";
/// The courier's dog, Scratch: a pet of the camp.
pub const SCRATCH: &str = "S_FOR_Courier_Dog_3059f69c-068d-4e28-8491-55953c027901";
/// The owlbear's cub: a pet of the camp.
pub const OWLBEAR_CUB: &str = "S_FOR_OwlBear_Cub_001_c66b2865-6613-4372-b97a-e330c1d75d09";

/// The stretches of the main line, in order: one for each part of the story.
const PARTS: [&[Objective]; 4] = [act1::LINE, act2::LINE, interlude::LINE, act3::LINE];
/// How many objectives the main line has.
const COUNT: usize = act1::LINE.len() + act2::LINE.len() + interlude::LINE.len() + act3::LINE.len();

/// The stretches laid end to end.
const fn joined() -> [Objective; COUNT] {
    let mut out = [PARTS[0][0]; COUNT];
    let (mut part, mut at) = (0, 0);
    while part < PARTS.len() {
        let mut i = 0;
        while i < PARTS[part].len() {
            out[at] = PARTS[part][i];
            at += 1;
            i += 1;
        }
        part += 1;
    }
    out
}

/// The main line laid end to end.
static WHOLE: [Objective; COUNT] = joined();

/// The main line, in order.
pub static MAIN_LINE: &[Objective] = &WHOLE;

/// Whether the main line needs `item` as it is: a thing it takes, uses, sets somewhere or looks for in the party's
/// packs.
pub(crate) fn needed(item: &str) -> bool {
    /// Whether a condition looks for the item.
    fn looked_for(done: &Done, item: &str) -> bool {
        match done {
            Done::Held(i) | Done::Lacks(i) => same(i, item),
            Done::Either(a, b) => looked_for(a, item) || looked_for(b, item),
            _ => false,
        }
    }
    MAIN_LINE.iter().any(|o| {
        looked_for(&o.done, item)
            || match o.goal {
                Goal::Take(t) | Goal::Use(t) | Goal::UseOnce(t) => same(t, item),
                Goal::Socket(_, things, _) => things.iter().any(|t| same(t, item)),
                _ => false,
            }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_act_is_left_below_its_level() {
        for (name, level) in [
            ("take the road to the Mountain Pass", ACT_LEVELS[0]),
            ("go down to the Shadow-Cursed Lands", ACT_LEVELS[0]),
            ("take the road to Baldur's Gate", ACT_LEVELS[1]),
            ("take the boat to the Morphic Pool", ACT_LEVELS[2]),
        ] {
            let at = MAIN_LINE.iter().position(|o| o.name == name).unwrap();
            let grow = &MAIN_LINE[at - 1];
            // (Or the hunt left with nothing more to hunt: a gate no foe is left to open would hold the party for good.)
            let Some(&Done::Either(&Done::PartyLevel(needed), &Done::GivenUp(left))) = MAIN_LINE[at].needs else { panic!("{name}: gated by the level") };
            assert_eq!((needed, left), (level, grow.name), "{name}");
            assert!(grow.goal == Goal::Hunt && grow.done == Done::PartyLevel(level) && grow.level == MAIN_LINE[at].level, "{name}: a hunt grows to it first");
        }
    }

    #[test]
    fn what_the_story_needs_is_known() {
        assert!(needed("S_SHA_NightSpear_b2454f89-dc53-48a6-a8cd-92c7a380a6a8"), "the Spear of Night");
        assert!(!needed("WPN_Longsword_00000000-0000-0000-0000-000000000000"));
    }

    #[test]
    fn the_faith_leap_walks_part_the_party() {
        // (The trial's three falls are the whole party's and the fourth kills: companions linked to the host follow it over the
        // void. One run lost the party in seconds so.)
        for name in ["take the Faith-Leap trial's gem", "come back from the Faith-Leap trial"] {
            let o = MAIN_LINE.iter().find(|o| o.name == name).expect("the objective is in the line");
            assert!(o.apart && o.alone, "{name}: the host goes alone, the others wait");
        }
    }

    #[test]
    fn every_objective_names_a_guid() {
        for o in MAIN_LINE {
            let target = match o.goal {
                Goal::Use(t) | Goal::UseOnce(t) | Goal::Talk(t) | Goal::Reach(t, _) | Goal::Attack(t) | Goal::Take(t) | Goal::TryEach(t) | Goal::Ride(t, _) | Goal::Socket(t, ..) => t,
                Goal::UseEach(items) => {
                    assert!(!items.is_empty() && items.iter().all(|t| t.len() > 36 && t.as_bytes()[t.len() - 37] == b'_'), "{}", o.name);
                    continue;
                }
                Goal::Hunt | Goal::Explore | Goal::Travel(_) => continue,
            };
            assert!(target.len() > 36 && target.as_bytes()[target.len() - 37] == b'_', "{}: {target}", o.name);
        }
    }

    #[test]
    fn the_main_line_is_its_stretches_in_order() {
        assert_eq!(MAIN_LINE.len(), act1::LINE.len() + act2::LINE.len() + interlude::LINE.len() + act3::LINE.len());
        assert_eq!(MAIN_LINE.first().map(|o| o.name), act1::LINE.first().map(|o| o.name));
        assert_eq!(MAIN_LINE.last().map(|o| o.name), act3::LINE.last().map(|o| o.name));
        let mut names: Vec<&str> = MAIN_LINE.iter().map(|o| o.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), MAIN_LINE.len(), "every objective has a name of its own");
    }
}
