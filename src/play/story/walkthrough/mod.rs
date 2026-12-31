//! The walkthrough's data: the objectives of the story's main line, in order, as read from the game's story scripts
//! (`Mods/Gustav*/Story/RawFiles/Goals/*.txt` in `Gustav.pak`).
//!
//! Each objective belongs to a level; the player pursues the first one of the current level that is not done. Objects
//! are named by their story name and GUID (the GUID is what counts).

use crate::bridge::osi::same;
use crate::play::dialog::checks::Ability;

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
    /// stand on a spot, turned towards something (the pain priest strikes only one who faces his wall; the spot, then what is
    /// faced, as near or far as it may be)
    Stand(&'static str, &'static str),
    /// attack an object (a cage to break, a door to smash)
    Attack(&'static str),
    /// cast a spell at an object (a curse lifted off a ghost): by whoever of the party knows it and can pay for it, the host walked up to
    /// it first; given up where nobody can, or the casts bring nothing about
    Cast(&'static str, &'static str),
    /// take an item: picked up where it lies, or out of whatever holds it (a body, a chest)
    Take(&'static str),
    /// take the mind flayers' parasites, all of them, out of what holds them (see [`super::loot`])
    Specimens(&'static str),
    /// use these items one after another, in this order (the buttons of a puzzle); begun again when the objective is
    /// not done after the last
    UseEach(&'static [&'static str]),
    /// strike things with lightning that open a wall for a moment, and go through it at once
    Shock(&'static Struck),
    /// work the Adamantine Forge: mould and ore set in, the platform down, the lava in, Grym beaten, the hammer brought down
    Forge,
    /// move the pieces of a board as its riddle is solved (see [`super::strikes::board`])
    Play(&'static [Game]),
    /// tread the code of a lock on the numbered plates before it, the host alone (see [`super::strikes::plates`])
    Tread(&'static Code),
    /// forge a weapon at a smith's furnace: light it, blow it hot, and set what it asks for into it by the game's own window
    Smith(&'static Smithy),
    /// have whoever of the party can step through the mists do so over a gap nobody walks round, and find the waypoint beyond it
    Vanish(&'static Gap),
    /// have whoever of the party carries a thing throw it to a spot (see [`super::strikes::gap::throw`]): the thing, the spot's trigger, and where they stand to throw
    Throw(&'static str, &'static str, crate::bridge::osi::Pos),
    /// have whoever of the party has the surest hand take a thing out of somebody's pocket (see [`super::pocket`]): whose, and the thing
    Pocket(&'static str, &'static str),
    /// open a container and take all it holds, whoever goes for it alone and unseen or not (see [`super::loot::empty_out`])
    Empty(&'static str),
    /// drag a thing a step aside, off what lies under it (see [`super::gear::drag_aside`]); done with then
    Aside(&'static str),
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
    /// lay things out of the party's packs where the story wants them
    Lay(&'static [crate::play::story::gear::Laid]),
    /// walk every part of the level the party can get to (see [`super::explore`])
    Explore,
    /// go through the streets with Withers' bard, who plays to whoever stands about (see [`super::upkeep::busk`])
    Busk,
    /// rest a night in camp, and another, until the objective is done (what the story brings only as the party sleeps: the
    /// owlbear's cub comes to the camp over three nights and more)
    Nights,
    /// go to camp from beside an object (which of a land's campsites the party comes to is told by where it goes to camp from),
    /// and come back
    Camp(&'static str),
    /// go round these traders (a round of `trade::shops`) and buy what the party lacks and wishes for (see `trade::tour`); given up
    /// when the round is over
    Shop(&'static [&'static str]),
    /// go for the best of the land's equipment that is not had yet (see `gear::prizes`), the nearest first; given up when there is none left a walk leads to
    Prizes,
}

/// A wall that stands open for a moment once lightning has struck what opens it (see [`super::strikes`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Struck {
    /// what is struck, one after the other
    pub things: &'static [&'static str],
    /// the wall
    pub wall: &'static str,
    /// the spot the party gathers at before it
    pub before: crate::bridge::osi::Pos,
    /// the spot it goes to behind it
    pub beyond: crate::bridge::osi::Pos,
}

/// One of the ways a board may be set up, and what solves it (see [`super::strikes::board`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Game {
    /// the global flag that tells the board is set up so ("" for the one no flag tells of, the last)
    pub told_by: &'static str,
    /// the party's own moves, one after the other (the board makes the other side's)
    pub moves: &'static [Move],
}

/// A move on a board.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move {
    /// the piece, used as a player clicks on it
    pub piece: &'static str,
    /// what using it has its user cast at the square it is to go to
    pub spell: &'static str,
    /// the square it stands on before the move
    pub from: &'static str,
    /// the square it goes to
    pub to: &'static str,
}

/// A lock whose code is trodden on numbered plates in the floor (see [`super::strikes::plates`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Code {
    /// what stands before the plates, journeyed to
    pub sign: &'static str,
    /// the spot off the plates where the others stay
    pub before: crate::bridge::osi::Pos,
    /// the spots walked to one after the other from there: the plates of the code, and those between them that keep off the rest
    pub first: &'static [crate::bridge::osi::Pos],
    /// the spots of a round after one that opened nothing, from its last plate on: one plate too many first, then the code (a number put in by a stray foot before the first
    /// round shifts all that come after it)
    pub again: &'static [crate::bridge::osi::Pos],
}

/// A smith's furnace a weapon is forged at (see [`super::gear::forge::smith`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Smithy {
    /// the furnace, and the flag set on it once it is lit
    pub furnace: (&'static str, &'static str),
    /// its bellows, and the flag set on the furnace once it is hot
    pub bellows: (&'static str, &'static str),
    /// what is burnt in it first
    pub bark: &'static str,
    /// a part of the furnace's template once that is in
    pub barked: &'static str,
    /// the plain weapons it makes something of, by their names in the game's stats
    pub weapons: &'static [&'static str],
}

/// A gap with a waypoint beyond it (see [`super::strikes`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gap {
    /// the waypoint's shrine, or what is picked up beyond it
    pub shrine: &'static str,
    /// the waypoint's name on the map (empty: no shrine stands there, and what does is picked up)
    pub waypoint: &'static str,
    /// the spot the party gathers at before it, and the one who crosses does so from where there is no `stone`
    pub from: crate::bridge::osi::Pos,
    /// a stepping stone in it, where it is wider than a step through the mists: the edge the one who crosses jumps from, where on it they land,
    /// and the spots of it the step is tried from, each once (the first to the first of `spots`, and so on)
    pub stone: Option<(crate::bridge::osi::Pos, crate::bridge::osi::Pos, &'static [crate::bridge::osi::Pos])>,
    /// the spots beyond it they may come to, tried one after the other (the shrine is walked to from there)
    pub spots: &'static [crate::bridge::osi::Pos],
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
    /// a companion is neither of the party nor in camp (sent home, and left standing on the way there)
    Astray(&'static str),
    /// a companion is of the party or in camp
    Home(&'static str),
    /// the host is within some metres of an object
    Near(&'static str, f64),
    /// every member of the party is within some metres of an object (one left behind keeps it from being done)
    AllNear(&'static str, f64),
    /// every member of the party has been within some metres of an object for as long as their eyes take to find what is hidden about it
    Looked(&'static str, f64),
    /// an object is destroyed
    Destroyed(&'static str),
    /// a character is dead
    Dead(&'static str),
    /// either is done
    Either(&'static Done, &'static Done),
    /// both are done
    Both(&'static Done, &'static Done),
    /// a global story flag is set
    Flag(&'static str),
    /// the host is at least this level
    Level(i64),
    /// every member of the party is at least this level (what a stage of the story is not entered without)
    PartyLevel(i64),
    /// every member of the party is of the level Moonrise's prison asks of it (see `urge::Lead::prison_level`)
    PrisonLevel,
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
    /// the journal holds a step of a quest (the quest, then the step, as the story's scripts name them in `QuestUpdate`): what
    /// many a side quest's turns are told by, where no flag of the whole game is set for them
    Step(&'static str, &'static str),
    /// an item is there to see (the story has brought it forth)
    There(&'static str),
    /// an item is in the pack of one of the party
    Held(&'static str),
    /// an item is in nobody's pack of the party
    Lacks(&'static str),
    /// the party has this much gold for a round of the shops to be begun, or this much for the one under way to go on
    Purse(i64, i64),
    /// an item lies out of every pack within some metres of an object (laid there: the item, the object, the metres)
    Laid(&'static str, &'static str, f64),
    /// somebody (or something) is not there to see any more (the story has taken it away)
    Gone(&'static str),
    /// what is there holds none of the mind flayers' parasites (any more)
    Emptied(&'static str),
    /// the party has set foot in one of the game's areas, by its name in the game's table (see [`super::explore::areas`])
    SetFoot(&'static str),
    /// the party has found the waypoint of this name on the map
    Waypoint(&'static str),
    /// Steam has the achievement of this name (its English name)
    Had(&'static str),
    /// a quest of the journal still open has a step to be taken in this land (see [`super::explore::areas::journal`])
    Owed(&'static str),
    /// a companion the lead of the campaign courts thinks this well of it (their approval; held to be so where the lead courts nobody, see `urge::liked`)
    Liked(&'static str, i64),
    /// an item (a statue on its plinth) is turned about its upright axis to a heading between two angles, in degrees (the item, the lowest, the highest)
    Facing(&'static str, i64, i64),
}

impl Done {
    /// Whether it may come about by the party leaving the level: the game asks before it lets the party go, and is told yes. (Asked
    /// whether to dive to the Iron Throne, the bot said no four times and gave the rescue up: the dive was done with either by leaving
    /// the level or by the Throne's end, and only the one alone was known, 2026-12-16.)
    pub(crate) fn leaves(&self) -> bool {
        match self {
            Done::LeftLevel(_) => true,
            Done::Either(a, b) | Done::Both(a, b) => a.leaves() || b.leaves(),
            _ => false,
        }
    }

    /// Whether it comes about by `door` standing open.
    pub(crate) fn opens(&self, door: &str) -> bool {
        match self {
            Done::Opened(what) => *what == door,
            Done::Either(a, b) | Done::Both(a, b) => a.opens(door) || b.opens(door),
            _ => false,
        }
    }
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
    /// anywhere in the level, the dens too that the other hunts leave alone (the Underdark, the Zhentarim's hideout, the
    /// spiders' depths): for a party come to dig a land out, every enemy of theirs it can take on, however long the walk
    Dens,
    /// within some metres of an object, on foot, the lairs of the story's own places too that the other hunts leave alone (what the
    /// towers of Moonrise and the colony under them still hold once their story is told): for a party that is done with the story of
    /// the place and clears it of the rest
    Lair(&'static str, f64),
    /// inside the areas the game's table lists under these names, on foot, and nowhere else (the user, 2026-12-20, of the areas by
    /// their rows of that table: "explore everything there kill all enemies there")
    In(&'static [&'static str]),
}

/// A hunt that grows the party to `$level` before the stage ahead (the stages are listed in the tests below).
macro_rules! grow {
    ($name:literal, $map:literal, $level:expr) => {
        plain($name, $map, Goal::Hunt, Done::PartyLevel($level))
    };
}

/// What a stage waits on: the party at `$level`, or no experience left to be had (its hunt `$grow` given up).
macro_rules! grown {
    ($grow:literal, $level:expr) => {
        Done::Either(&Done::PartyLevel($level), &Done::GivenUp($grow))
    };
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
    /// pursued in combat too, before fighting, in the fights against enemies whose names hold this ("" for every
    /// fight): the Nautiloid's transponder is used under the helm's fire, not while fighting the imps on the way
    pub in_combat: Option<&'static str>,
    /// the round of such a fight from which it is pursued so (until it, the fight is fought: its experience and
    /// spoils are had first)
    pub after_round: i64,
    /// enemies (names holding these) not worth fighting for: with only they left, it is pursued so at once
    pub spare: &'static [&'static str],
    /// enemies (names holding these) left alone once the party has fallen in this fight a few times: with only they left it is pursued so at once
    pub yields: &'static [&'static str],
    /// enemies struck first in the fights met while pursuing it (a fight's leader: it ends with him)
    pub focus: &'static [&'static str],
    /// enemies knocked out rather than killed: the party strikes them with blows only, non-lethal ones (one to be
    /// recruited later)
    pub knock_out: &'static [&'static str],
    /// enemies no blow of the party's is meant for, not even one that spares: won over by one of the spells under `casts` till the fight
    /// ends (Rolan, knocked out in his master's tower, counts as dead for the story: he is the party's enemy for good there)
    pub won_over: &'static [&'static str],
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
    /// global story flags that tell the objective went wrong beyond mending (an answer turned a talk into a
    /// fight the party cannot win): the last save is loaded, as a player loads one, but never for a lost roll (see `dialog::fate`)
    pub undo: &'static [&'static str],
    /// whether a roll lost with one of its `prefer` answers is had again by the last save, against the rule that the dice stand (the user, 2026-12-26: "save scum if needed
    /// to get all party members to use tadpoles"; see `dialog::fate::thrown_again`)
    pub rethrown: bool,
    /// what must hold before this objective, and everything after it in its level, is taken up (a gate: while it does not,
    /// the line stops here, and what was given up is tried again)
    pub needs: Option<&'static Done>,
    /// whether the game is left unsaved when this objective begins (it carries on what the one before began, and
    /// what goes wrong in it is taken back to before both)
    pub unsaved: bool,
    /// whether the host makes the last steps of it alone: the party is not gathered there (a walk only one may take; see
    /// `travel::goes_alone`)
    pub alone: bool,
    /// whether the others are parted from the host's group and stay where they stand while it goes on (a path only one may
    /// take: those who follow take their own way, and where every step off the way kills, they die; the Faith-Leap trial's
    /// three falls are the whole party's, and the fourth kills)
    pub apart: bool,
    /// whether whoever of the party stands nearest to what is used goes and uses it (the host may be cut off from it)
    pub anyone: bool,
    /// the ability what is used is rolled with, where each member has a throw of their own: they use it one after the other, the ablest first (with `retries`, the ablest every time)
    pub each: Option<Ability>,
    /// who of the company must be in the party while it is pursued (a companion's own quest): fetched from camp, another of the
    /// four staying there meanwhile (see [`super::roster`])
    pub with: &'static [&'static str],
    /// whether what is attacked is broken open only while nobody who would mind sees the host before it (boards nailed over a door in a
    /// patrolled street): with somebody looking it is left for some minutes, the rest of the line going on meanwhile
    pub unwatched: bool,
    /// who must not see the host while it pursues it (they set back whom they see: the host goes hidden, and
    /// steps on only where none of them looks)
    pub unseen: &'static [&'static str],
    /// whether a check of the host's lies ahead (a talk that turns on one roll): the cleric's guidance is kept on
    /// it while it walks there
    pub guided: bool,
    /// how many times its thing is used before it is left (0: the usual few): a use that is one roll of somebody's, had as often as wanted
    pub retries: u32,
    /// whether it is a side matter: left sooner when nothing comes of it (see `story::orders::patience`), rather
    /// than the story waiting half an hour for it
    pub optional: bool,
    /// whether the map is never taken while it is pursued (what it is after is lost once the party leaves: a
    /// burning inn)
    pub stays: bool,
    /// whether no long rest is taken while it is pursued (what the party has just beaten would be whole again by the morning)
    pub sleepless: bool,
    /// whether it is done for good once it is done, though it holds only in another level than its own (a journey to
    /// another land: not taken up again when the party comes back)
    pub once: bool,
    /// whether it is only a way out of a part of the level, taken up no more once a later step has been under way
    /// (exploring back that way would otherwise march the party out again and again)
    pub passage: bool,
    /// where a hunt seeks its prey (a hunt kept to one part of a level goes nowhere by the map: a journey to prey
    /// elsewhere would undo what brought the party here, and the objective before it would bring it back)
    pub ground: Ground,
    /// whether nothing after it can be taken up until it is done (it leads out of a place that only it is the way out of):
    /// it is not skipped though given up
    pub held: bool,
    /// whether the party stands the harm of the place while it is pursued, not leaving by the map (it is what ends the harm:
    /// the Selûnite outpost's moonstone, whose statues' beams stop when it breaks), nor going round ground that hurts (what it is
    /// out for lies in it)
    pub braves: bool,
    /// how far from its item the host uses it at most where no walk leads nearer, in metres (0: the usual; the engine walks it the rest)
    pub reach: f64,
    /// whether it is gone about at once and at the game's own pace: no rest, no looting, no change of gear, no save before it (who was won
    /// over by a spell is an enemy again when it wears off)
    pub hurried: bool,
    /// whether the story may stall on it: standing by its target with nothing coming of it loads a save from before it (the
    /// shadows' waves at Halsin's portal come on the portal's own turns, and now and then the portal never joins the fight)
    pub stalls: bool,
    /// whether the host goes about it with nothing on its chest (the pain priest's strokes fall on a bare back only): its body armour
    /// is taken off while it is pursued, and put on again after (see `gear::bare`)
    pub bare: bool,
    /// lines on the ground no way of the party's crosses while it is pursued, at whatever height (the bounds of ground the story punishes
    /// the party for leaving: Moonrise's towers while its prisoners flee, whom the cult kills once the party is out of them)
    pub fenced: &'static [crate::map::barrier::Line],
    /// where the fights met while pursuing it are first fought from: against a crowd the party falls back to this spot in the opening rounds (a one-wide
    /// corridor behind a door, a stair's head), and the enemies come to it a few at a time, as a player pulls a hall's two dozen
    pub stage: Option<crate::bridge::osi::Pos>,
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
        yields: &[],
        spare: &[],
        focus: &[],
        knock_out: &[],
        won_over: &[],
        guard: &[],
        wards: &[],
        casts: &[],
        rested: false,
        undo: &[],
        rethrown: false,
        needs: None,
        unsaved: false,
        alone: false,
        apart: false,
        anyone: false,
        each: None,
        with: &[],
        unwatched: false,
        unseen: &[],
        guided: false,
        retries: 0,
        optional: false,
        stays: false,
        sleepless: false,
        once: false,
        passage: false,
        ground: Ground::Anywhere,
        held: false,
        braves: false,
        reach: 0.0,
        hurried: false,
        stalls: false,
        bare: false,
        fenced: &[],
        stage: None,
    }
}

pub(crate) mod act1;
pub(crate) use act1::after::{DEPTHS_HUNT, PATROL_MET, RAN_AHEAD};
pub(crate) use act1::grove::SCENES as GROVE_SCENES;
pub(crate) use act1::side::inquisitor::{TURNED_HALLS, TURNED_HUNT};
pub(crate) use act1::side::lathander::BLOOD_TAKEN;
pub(crate) use act1::side::underdark::{BLOOMS, FOR_THE_TOWER, TAKEN_BY};
pub(crate) use act1::sweep::{at_peace, fought_out, prey_at_peace, spared, BY_MAP};
pub(crate) use act1::{BENRYN, CAVE_IN_CLEARED, INN_DOOR, LEADERS_DEAD};
mod act2;
mod curse;
pub(in crate::play::story) mod ending;
mod fought;
pub(crate) mod gone;
pub(crate) use act2::moonrise::TOWERS_WALK;
pub(crate) use act2::sweep::CHAMBER_LOOK;
pub(crate) use act2::{captives_owed, hall_taken, is_of_the_jailbreak, jailed_chance_lost, MOONRISE_VISIT, PRISON_LEVEL, TRIP};
pub(crate) use ending::ATOP;
pub(crate) use gone::{ahead_of_us, bound_to_a_place, note_come_to, shops_about};
mod act3;
pub(crate) use act3::{BANK_GUARDS, BANK_STAIRS, BANK_VAULTS, CIRCUS_ENTERED, OX, SOUTH_PASSED, ULMA};
pub(crate) mod allies;
pub mod branches;
mod city;
pub(crate) use crate::play::story::explore::areas::journal::Quest;
pub(crate) use crate::play::trade::shops;
pub(in crate::play::story) use act3::{BY_HELSIK, TO_LOWER_CITY, TO_WYRMS_ROCK};
pub(crate) use city::{questing, urge, BACK_OVER_THE_BRIDGE, THE_BOAT};
pub(crate) mod interlude;
pub(crate) mod ledger;
pub mod progress;
mod quests;
pub(super) mod tadpoles;
mod undone;
pub(crate) use tadpoles::{call_awaited, missed};
pub(crate) use undone::city::THE_CAMP;
mod waypoints;
pub(crate) use waypoints::BARRED;

/// Answers that bring a companion along.
pub(crate) const RECRUIT: &[&str] =
    &["heading out", "in my party", "by my side", "follow me", "join", "come with", "travel with", "together", "with me", "come along", "we could use", "need all the help", "stay with me", "rejoin"];

/// Withers, who keeps the party's camp, and sees the epilogue off.
pub const WITHERS: &str = "S_GLO_JergalAvatar_0133f2ad-e121-4590-b5f0-a79413919805";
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
/// Minsc, the Stone Lord until Jaheira finds him.
pub(crate) const MINSC: &str = "S_Player_Minsc_0de603c5-42e2-4811-9dad-f652de080eba";
/// The courier's dog, Scratch: a pet of the camp.
pub const SCRATCH: &str = "S_FOR_Courier_Dog_3059f69c-068d-4e28-8491-55953c027901";
/// Boo, Minsc's miniature giant space hamster.
pub const BOO: &str = "S_GLO_Boo_d49e3b49-a089-4465-b453-28dc79e82bb3";
/// The owlbear's cub: a pet of the camp.
pub const OWLBEAR_CUB: &str = "S_FOR_OwlBear_Cub_001_c66b2865-6613-4372-b97a-e330c1d75d09";

/// The stretches of the main line, in order: one for each part of the story.
const PARTS: [&[Objective]; 132] = [
    act1::LINE,
    act1::grove::LINE,
    tadpoles::ACT1,
    act1::WILDS,
    act1::goblins::LINE,
    act1::fights::unfought::GOBLINS,
    act1::grove::BACK,
    city::urge::FEAST,
    act1::after::A,
    act1::fights::bulette::LINE,
    act1::fights::sword::LINE,
    act1::side::underdark::LINE,
    act1::masterwork::BARK,
    // (Baelen's field lies by the same tree.)
    undone::trip::RESCUE,
    act1::after::B,
    act1::fights::cove::DUEL,
    act1::after::B1,
    act1::side::forge::BOOTS_LINE,
    act1::after::B2,
    act1::side::forge::LINE,
    act1::side::forge::WORKED,
    act1::fights::unfought::LINE,
    act1::side::hidden::deep::LINE,
    act1::side::underdark::HEAD,
    act1::after::C1,
    act1::masterwork::LINE,
    act1::side::cellar::LINE,
    act1::side::boosters::LINE,
    act1::side::hidden::forest::LINE,
    act1::side::hidden::vault::LINE,
    act1::after::PATROL,
    act1::side::zhent::LINE,
    act1::side::hag::LINE,
    act1::side::underdark::LATE,
    act1::side::hidden::deep::REPORT,
    act1::after::C2,
    waypoints::WILD,
    undone::best::WILDS,
    act1::EXIT_A,
    undone::nest::ASKED,
    act1::side::lathander::MONASTERY,
    undone::nest::THANKS,
    act1::CRECHE_IN,
    act1::side::creche::LINE,
    act1::side::lathander::LINE,
    act1::CRECHE_EGG,
    act1::side::inquisitor::LINE,
    act1::side::creche::SPECIMENS,
    act1::side::inquisitor::HALLS,
    undone::best::MONASTERY,
    undone::nest::LATE,
    act1::EXIT_B,
    tadpoles::ACT2,
    act2::trip::LINE,
    act2::LINE,
    act2::side::LINE,
    // (The night orchid for Shadowheart, while she still serves Shar and tells of it: "To Bloom in Darkest Night".)
    branches::orchid::ON_THE_LINE,
    act2::LINE_B,
    act2::prison::LINE,
    act2::prison::STORMED,
    undone::best::SHADOWS,
    undone::trip::JOURNEY,
    act2::LINE_C,
    act2::moonrise::TOWERS,
    act2::ROOF,
    act2::descent::LINE_D,
    act2::descent::VERMIN,
    act2::descent::LAB,
    act2::descent::LINE_E,
    curse::LINE,
    act2::sweep::PAID,
    act2::sweep::REITHWIN,
    act2::moonrise::WITH_GALE,
    act2::sweep::MOONRISE,
    waypoints::SHADOWS,
    act2::EXIT,
    interlude::LINE,
    city::wheel::JUNGLED,
    tadpoles::RIVINGTON,
    tadpoles::BEACH,
    tadpoles::WINDMILL,
    tadpoles::ROUND,
    tadpoles::CITY,
    city::rivington::GNOMES,
    act3::LINE,
    // (The first thing done in the Lower City: Karlach asked for it on the first night there, 2026-12-24, with ten Banites next in the line.)
    urge::TOWN,
    city::wheel::LINE,
    city::rivington::LINE,
    undone::best::RIVINGTON,
    act3::ACROSS,
    act3::ELFSONG,
    tadpoles::LINE,
    act3::SHOPS_ON,
    allies::errands::CITY,
    allies::errands::CARRION_LINE,
    undone::artist::LINE,
    act3::TRIBUNAL,
    // (She hangs a few steps from where Sarevok fell: at the line's end the party came back for her over the whole city.)
    city::valeria::LINE,
    act3::SEWERS,
    undone::city::HEADLINE,
    quests::HIGH_HARPER,
    undone::city::GOLD,
    quests::BUSKING,
    act3::LAST,
    quests::HEART,
    quests::PALE_ELF,
    waypoints::CITY,
    tadpoles::IRON,
    act3::THRONE,
    undone::city::THANKS,
    allies::DUKE,
    allies::TOWER,
    allies::spoils::LINE,
    allies::florrick::LINE,
    allies::foundry::LINE,
    // (Before the cellars, the House of Hope and the rest: Ansur is an achievement, "Crash Landing", and those come first (the user, 2026-12-22).)
    city::wyrmway::LINE,
    city::wyrmway::CHOICE,
    allies::cellars::LINE,
    undone::hag::LINE,
    undone::best::CITY,
    allies::hope::LINE,
    undone::city::ASTRAY,
    allies::hammer::SEWERS,
    allies::gale::LINE,
    act3::GORTASH_FALL,
    allies::hammer::CARESS,
    city::road::PACT_LINE,
    city::rivington::CITY,
    city::TRIP,
    act3::END,
    ending::LINE,
    ending::party::LINE,
];
/// How many objectives the main line has.
const COUNT: usize = {
    let (mut count, mut part) = (0, 0);
    while part < PARTS.len() {
        count += PARTS[part].len();
        part += 1;
    }
    count
};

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

/// The quests of the journal the line completes, act by act.
pub(crate) const QUESTS: [&[Quest]; 4] = [act2::QUESTS, city::QUESTS, city::rivington::QUESTS, act1::quests::QUESTS];

/// The main line, in order.
pub static MAIN_LINE: &[Objective] = &WHOLE;

/// Whether a roll lost in the step `name` is had again by the last save.
pub(crate) fn rethrown(name: &str) -> bool {
    MAIN_LINE.iter().any(|o| o.rethrown && o.name == name)
}

/// Whether the main line, or a side branch, needs `item` as it is: a thing it takes, uses, sets somewhere or looks for in the party's
/// packs. (The forge's mould, of 6 kg, went to the camp's chest and was fetched out of it three times in two minutes, 2026-12-22.)
pub(crate) fn needed(item: &str) -> bool {
    /// Whether a condition looks for the item.
    fn looked_for(done: &Done, item: &str) -> bool {
        match done {
            Done::Held(i) | Done::Lacks(i) => i.strip_prefix('~').map_or_else(|| same(i, item), |kind| item.contains(kind)),
            Done::Either(a, b) | Done::Both(a, b) => looked_for(a, item) || looked_for(b, item),
            _ => false,
        }
    }
    // (Boots of speed, but another's: on the feet of one of the party, or of a guest, they were not there to be given back to the duergar who lost them, 2026-12-27.)
    if same(act1::side::forge::BOOTS, item) {
        return true;
    }
    MAIN_LINE.iter().chain(branches::steps()).any(|o| {
        looked_for(&o.done, item)
            || match o.goal {
                Goal::Take(t) | Goal::Use(t) | Goal::UseOnce(t) | Goal::Throw(t, ..) | Goal::Pocket(_, t) => same(t, item),
                Goal::Socket(_, things, _) => things.iter().any(|t| same(t, item)),
                _ => false,
            }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The level the whole party has reached at each stage of the story (the user's table, by the game's own experience table: 300,
    /// 900, 2,700, 6,500, 14,000, 23,000, 34,000, 48,000, 64,000, 84,000 and 108,000 XP for levels 2 to 12), with the objective
    /// that begins the stage: a hunt grows the party before it, and it is not taken up until the level is had, or no experience
    /// is left to be had where the party stands (a gate no foe can open would hold the playthrough for good).
    const STAGES: [(i64, &str); 14] = [
        (2, "recruit Wyll"),                                    // arrival at the Emerald Grove
        (3, "strike down the false paladins at the tollhouse"), // the Risen Road, the wetlands, the owlbear's cave
        (4, "enter the goblins' temple"),                       // the Underdark, the goblin camp
        (5, "take the road to the Mountain Pass"),              // late first act: the githyanki patrol, the hag's swamp
        (7, "go down to the Shadow-Cursed Lands"),              // the end of the first act
        (8, "go back down to the Nightsong's door"),            // the middle of the second act: the Shadowfell
        (8, "step into the pool to the Shadowfell"),
        (8, "storm Moonrise Towers up to the door of its roof"), // Moonrise Towers and Ketheric Thorm
        (8, "jump down after Ketheric into the colony"),
        (10, "take the road to Baldur's Gate"), // the start of the third act
        (10, "go on into the Lower City"),      // the middle of the third act
        (11, "get past the death knight"),      // late third act
        (12, "go to Orin in her temple"),       // the last stretch
        (12, "take the boat to the Morphic Pool"),
    ];

    /// The level a gate asks for, and the hunt it may be left by.
    fn asked(done: &Done) -> Option<(i64, &'static str)> {
        match *done {
            Done::Either(&Done::PartyLevel(level), &Done::GivenUp(left)) => Some((level, left)),
            Done::Both(a, b) => asked(a).or_else(|| asked(b)),
            _ => None,
        }
    }

    #[test]
    fn each_stage_is_entered_at_its_level() {
        for (level, name) in STAGES {
            let at = MAIN_LINE.iter().position(|o| o.name == name).unwrap_or_else(|| panic!("{name}: in the line"));
            let stage = &MAIN_LINE[at];
            let (needed, left) = stage.needs.and_then(asked).unwrap_or_else(|| panic!("{name}: gated by the level"));
            assert_eq!(needed, level, "{name}");
            let hunt = MAIN_LINE[..at].iter().find(|o| o.name == left).unwrap_or_else(|| panic!("{name}: its hunt comes before it"));
            assert!(hunt.goal == Goal::Hunt && hunt.done == Done::PartyLevel(level) && hunt.level == stage.level, "{name}: a hunt grows to it first");
        }
    }

    #[test]
    fn jaheira_goes_into_the_city_with_the_party() {
        // (Left in camp at the first arrival in the Lower City she leaves the company for good: GLO_Companion_Jaheira.txt.)
        let at = |name: &str| MAIN_LINE.iter().position(|o| o.name == name).unwrap_or_else(|| panic!("{name}: in the line"));
        let (with, plain) = (at("go on into the Lower City with Jaheira"), at("go on into the Lower City"));
        assert!(with < plain, "the crossing with her is tried first");
        let o = &MAIN_LINE[with];
        assert!(o.with == [JAHEIRA] && o.optional && o.once && o.goal == MAIN_LINE[plain].goal, "with her, or given up for the crossing as it is");
        assert!(crate::play::story::company::of_the_ten("Jaheira") && !crate::play::story::company::of_the_ten("Voss"));
        // (Both crossings are held while the party is short of the city's level: a name that left the line would let one through short.)
        assert_eq!(act3::INTO_THE_CITY, [MAIN_LINE[with].name, MAIN_LINE[plain].name]);
    }

    #[test]
    fn what_pays_in_the_lower_city_comes_before_its_cellars_are_looked_into() {
        let at = |name: &str| MAIN_LINE.iter().position(|o| o.name == name).unwrap_or_else(|| panic!("{name}: in the line"));
        let explored = at("explore the Lower City");
        for paid in [
            "kill Sarevok at the Murder Tribunal",
            "stop the Bhaalists who shoot at refugees",
            "fight the guards of the sluice gate",
            "knock out the Stone Lord",
            "stand by the Guild against the Zhentarim",
        ] {
            assert!(at(paid) < explored, "{paid}");
        }
        // (At the twelfth level nobody is hunted for the experience; its ground is walked in full whatever the level.)
        for roamed in MAIN_LINE.iter().filter(|o| o.level == "CTY_Main_A" && matches!(o.goal, Goal::Explore | Goal::Hunt) && !matches!(o.done, Done::Level(_) | Done::PartyLevel(_))) {
            assert_eq!(matches!(roamed.done, Done::Either(&Done::Level(12) | &Done::PartyLevel(_), _)), roamed.goal == Goal::Hunt, "{}", roamed.name);
        }
        let coins = at("play in the streets for a hundred coins");
        assert!(coins > at("ask Minsc along") && coins < explored, "the bard has the place of none who is needed");
        // (What asks for the twelfth level comes after: by then it is had.)
        assert!(at("fight Viconia for Shadowheart") > explored && at("open Bhaal's temple with the amulet") > explored);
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
                Goal::Take(kind) if kind.starts_with('~') => continue,
                Goal::Use(t)
                | Goal::UseOnce(t)
                | Goal::Talk(t)
                | Goal::Reach(t, _)
                | Goal::Stand(t, _)
                | Goal::Attack(t)
                | Goal::Cast(_, t)
                | Goal::Take(t)
                | Goal::Specimens(t)
                | Goal::TryEach(t)
                | Goal::Ride(t, _)
                | Goal::Socket(t, ..)
                | Goal::Vanish(&Gap { shrine: t, .. })
                | Goal::Tread(&Code { sign: t, .. })
                | Goal::Smith(&Smithy { furnace: (t, _), .. })
                | Goal::Throw(_, t, _)
                | Goal::Pocket(t, _)
                | Goal::Empty(t)
                | Goal::Aside(t)
                | Goal::Camp(t) => t,
                Goal::UseEach(items) | Goal::Shock(&Struck { things: items, .. }) => {
                    assert!(!items.is_empty() && items.iter().all(|t| t.len() > 36 && t.as_bytes()[t.len() - 37] == b'_'), "{}", o.name);
                    continue;
                }
                Goal::Hunt | Goal::Explore | Goal::Travel(_) | Goal::Nights | Goal::Shop(_) | Goal::Prizes | Goal::Forge | Goal::Lay(_) | Goal::Busk | Goal::Play(_) => continue,
            };
            assert!(target.len() > 36 && target.as_bytes()[target.len() - 37] == b'_', "{}: {target}", o.name);
        }
    }

    #[test]
    fn a_journey_out_of_the_level_is_known_whatever_else_ends_it() {
        let dive = MAIN_LINE.iter().find(|o| o.name == "take the submersible to the Iron Throne").expect("the objective");
        assert!(dive.done.leaves());
        assert!(!Done::Either(&Done::Level(3), &Done::Flag("X")).leaves());
    }

    #[test]
    fn the_main_line_is_its_stretches_in_order() {
        assert_eq!(MAIN_LINE.len(), PARTS.iter().map(|part| part.len()).sum::<usize>());
        assert_eq!(MAIN_LINE.first().map(|o| o.name), act1::LINE.first().map(|o| o.name));
        assert_eq!(MAIN_LINE.last().map(|o| o.name), ending::party::LINE.last().map(|o| o.name));
        let mut names: Vec<&str> = MAIN_LINE.iter().map(|o| o.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), MAIN_LINE.len(), "every objective has a name of its own");
    }

    #[test]
    fn a_party_short_of_a_level_takes_up_fights_again_not_errands() {
        let by = |name: &str| MAIN_LINE.iter().find(|o| o.name == name).unwrap_or_else(|| panic!("no objective {name}"));
        // (The trips that ran their course minutes before are not walked again: a trader with nothing to sell, a body already searched.)
        assert!(!progress::retaken(by("buy from the grove's traders")));
        assert!(!progress::retaken(by("search the dead True Soul before the owlbear's cave")));
        // (What looks for fights is, and what the line itself needs.)
        assert!(progress::retaken(by("hunt down what is left in the wild country")));
        assert!(progress::retaken(by("explore the wild country")));
        assert!(MAIN_LINE.iter().filter(|o| !o.optional).all(progress::retaken));
    }
}
