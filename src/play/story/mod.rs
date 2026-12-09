//! The walkthrough: what the story needs next, and how to get there.
//!
//! The objectives are in [`walkthrough`]; the walking is [`travel`]'s. The player pursues the first objective of the level it is in that is
//! not done: it orders the host to use the item (the engine walks there first), or walks up to the character and asks
//! them to talk, and re-orders as soon as a walk ends until the objective is done. Dialogs and fights on the way are
//! handled by the player's other parts. A host that gets no nearer for a while tries every way afresh (it never
//! teleports: a player cannot), and an objective pursued for far too long is given up. When every objective of the
//! level is done or given up, the one given up longest ago is taken up again: the bot never stands about.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

pub mod chart;
pub(crate) mod company;
pub mod explore;
pub mod gear;
pub(crate) mod guide;
pub mod hunt;
pub mod levels;
pub mod loot;
mod orders;
pub mod path;
pub mod shrines;
pub mod travel;
pub mod upkeep;
pub mod walkthrough;
pub mod waypoint;

pub use super::party::party;
use super::state::GameState;
use super::{Player, Step};
use crate::bridge::osi::{flat_distance, same};
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::{log_debug, log_info, log_warning};
use walkthrough::interlude;
use walkthrough::progress::done;
use walkthrough::{Done, Goal, Ground, Objective, MAIN_LINE};

pub use orders::order;
pub use walkthrough::progress::{fought_for, objective_now, recall};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.story");

/// How long an order other than a walk (a use, a talk, an attack) is given before it is given again.
const REORDER: Duration = Duration::from_secs(3);
/// How long after the game told a use was over the next order waits (what the use opens, a talk or a window, begins).
const AFTER_USE: Duration = Duration::from_millis(900);
/// The action by which a character hides, and the status of one who is hidden.
const HIDE: &str = "Shout_Hide";
/// The status of a character who is hidden.
const SNEAKING: &str = "SNEAKING";
/// The statuses of a character nobody sees (by a spell, by a potion).
const INVISIBLE: [&str; 3] = ["INVISIBLE", "INVISIBILITY", "POTION_OF_INVISIBILITY"];
/// The spell that veils its caster and those near it (their hiding is all but sure).
const VEIL: &str = "Shout_PassWithoutTrace";
/// The status of one the veil covers, and of the veil's caster.
const VEILED: &str = "PASS_WITHOUT_TRACE";
/// The status of the veil's caster.
const VEIL_AURA: &str = "PASS_WITHOUT_TRACE_AURA";
/// The potion of invisibility.
const INVISIBILITY_POTION: &str = "CONS_Potion_Invisible_A_809d5026-4896-4b3a-986e-95da58da77e2";
/// How often at most the host is told to drink a potion of invisibility before it hides instead.
const DRINKS: u32 = 3;
/// How often at most the host is told to hide.
const HIDE_EVERY: Duration = Duration::from_secs(3);
/// How long an objective past watchers is pursued, waiting for them to look away, before the light is crossed at once.
const BOLD_AFTER: Duration = Duration::from_secs(3 * 60);
/// How far short of its target the map's way ends when no walk leads there from where the host stands.
const CUT_OFF: f64 = 80.0;
/// How far short of its target the map's way may end for the engine's own ground to be looked over for a way on.
const FLOOD_WORTH: f64 = 40.0;
/// How often the map is asked whether a walk leads to the objective's target at all.
const CUT_OFF_EVERY: Duration = Duration::from_secs(20);
/// How long an objective given up stays given up across runs of the bot, and a side matter: its walk there and its
/// failure are not paid for again at every restart (once nothing else of its level is left it is taken up again anyway).
const GIVEN_UP_KEPT: (Duration, Duration) = (Duration::from_secs(2 * 3600), Duration::from_secs(48 * 3600));
/// How near a spot the host stands to be taken to stand there still (metres).
const STOOD_NEAR: f64 = 3.0;
/// How long the host may stand so, an order under way, before the objective is given up.
const STOOD_FOR: Duration = Duration::from_secs(40);
/// How long a needed step may see the host stand so (an order under way), before it is given up.
const STOOD_LONG: Duration = Duration::from_secs(300);
/// How long the host waits for the party to be together before it goes on without waiting (long: the party stays together,
/// and this is for a companion who cannot be got back, never for one who is slow).
const GATHER_PATIENCE: Duration = Duration::from_secs(4 * 60);
/// How long the host waits for a companion no walk leads back to, where no travel is to be had either (the Shadowfell).
const NO_WAY_PATIENCE: Duration = Duration::from_secs(45);
/// How long it goes on for, before it waits for the party again.
const GATHER_HOLD: Duration = Duration::from_secs(3 * 60);
/// How long a side matter is pursued before it is given up.
pub(crate) const OPTIONAL_TIME: Duration = Duration::from_secs(5 * 60);
/// How long a level is explored before the rest of it is left (the first act's lands hold some four hundred places of
/// a guide; a pass that brings little ends of itself long before this).
const EXPLORE_TIME: Duration = Duration::from_secs(3 * 3600);
/// How long an objective may be pursued before it is given up.
const GIVE_UP: Duration = Duration::from_secs(1800);
/// How long a hunt is given its experience before the story goes on (a level of some thousands of experience is not
/// to be had from the prey about: the story's own quests give it faster, and the hunt is taken up again when nothing
/// else is left).
const HUNT_TIME: Duration = Duration::from_secs(20 * 60);
/// How often the party is seen to (rests, loot, stragglers) while the host walks.
const SEE_TO_EVERY: Duration = Duration::from_secs(6);
/// How far from a character the host may ask them to talk at most, where no walk leads nearer (a caged or perched
/// character is a few metres off the ground).
pub(crate) const TALK_RANGE: f64 = 6.5;
/// How close the host walks to a character before asking them to talk, as a player's character walks up to whom
/// the player clicks.
pub(crate) const TALK_NEAR: f64 = 3.0;
/// How close a character walks to an item before using it or taking it.
const USE_NEAR: f64 = 2.5;

/// How near the target of an objective that leads into a hard fight the game is saved.
const DOOR: f64 = 45.0;
/// The null GUID (the owner of global flags).
pub(crate) const NULL_GUID: &str = "NULL_00000000-0000-0000-0000-000000000000";
/// What a journey by the map that only gathers the party is made for (the waypoints tried for it are kept under it).
const GATHERING: &str = "the party's gathering";
/// How near a companion met before must be to be asked to come along again (rather than met afresh).
const REJOIN: f64 = 40.0;
/// How far from an item a character may use it at most, where no walk leads nearer (a lever on a wall, one on a
/// platform's own floor).
const USE_RANGE: f64 = 6.0;
/// How long one use of a sequence is given before the next.
const SEQUENCE_STEP: Duration = Duration::from_secs(4);
/// How long after the last use of a sequence it is begun again, the objective not being done.
const SEQUENCE_AGAIN: Duration = Duration::from_secs(15);
/// A cleric's guidance, and the status it leaves on the one guided.
const GUIDANCE: (&str, &str) = ("Target_Guidance", "GUIDANCE");
/// How far the guidance reaches (a touch, walked up to by the engine: the party stands together).
const GUIDANCE_REACH: f64 = 12.0;
/// How long the guidance is given to be cast before the one guided tries.
const GUIDANCE_TIME: Duration = Duration::from_secs(3);
/// How many times a save is loaded for the whole party to try something again.
const TRY_AGAIN: u32 = 4;
/// How long one party member's try at something is given before the next member's.
const TRY_STEP: Duration = Duration::from_secs(8);
/// How far from an item, or from what holds it, the character may take it at most, where no walk leads nearer.
const TAKE_RANGE: f64 = 6.0;
/// How close the character walks before attacking an object (a cantrip reaches 18 m).
const ATTACK_RANGE: f64 = 15.0;

/// How near the enemy it walks up to a party casts what its objective wants cast before the fight.
const WARD_RANGE: f64 = 48.0;
/// In an objective's list of those kept alive: the party's own leader.
pub const HOST: &str = "host";
/// Ranged cantrips that can hit an object out of reach, best first.
const RANGED_CANTRIPS: [&str; 4] = ["Projectile_FireBolt", "Projectile_RayOfFrost", "Projectile_EldritchBlast", "Target_SacredFlame"];

/// Answers no objective wants: they start a fight, end a conversation that may matter, or open a screen that asks
/// for something the bot has not chosen (Gale asking for a magic item out of the packs).
const ALWAYS_AVOID: &[&str] = &[
    "[attack]",
    "attack them",
    "prepare to attack",
    "attack him",
    "attack her",
    "draw your weapon",
    "kill",
    "find what you need yourself",
    // (The githyanki patrol at the bridge kills whoever owns to the tadpole, and wants the artefact.)
    "silent command to lae'zel: 'truth'",
    "you're looking for this",
];
/// Answers every objective wants: Gale given the magic artefact he asks for (refused over and over he leaves the
/// party for good), and peace made between companions who have come to blows.
const ALWAYS_PREFER: &[&str] = &[
    "give gale a magic artefact",
    "no sense in us fighting",
    "before you do something you'll regret",
    "stand down, lae'zel",
    "stand down, shadowheart",
    "you don't have to do this",
    // (The githyanki patrol at the bridge: talked past, without a fight the party would lose.)
    "'play along'",
    // (A companion to be recruited, asked: Halsin, Jaheira, Minthara, Minsc.)
    "join us",
    "join me",
    "join the party",
    "come with us",
];

/// The walkthrough's progress.
#[derive(Debug, Clone, Default)]
pub struct Story {
    /// the answers last offered and which were picked from them
    pub menu: Option<crate::play::dialog::Menu>,
    /// the conversations taken back for having nothing left but jail or blows (kept through a load)
    pub(crate) dead_ends: std::collections::BTreeSet<String>,
    /// the line a conversation shows without answers
    pub line: Option<crate::play::dialog::Line>,
    /// when a dialog line was last skipped
    pub last_skip: Option<Instant>,
    /// the objective pursued now, and since when
    current: Option<(&'static str, Instant)>,
    /// the objective pursued before that one
    previous: Option<&'static str>,
    /// what a fight goes on for once the objective pursued is done: of which one, which, and when found
    pub(crate) fought_next: Option<(&'static str, Option<&'static Objective>, Instant)>,
    /// when the last order was given
    last_order: Option<Instant>,
    /// the objective whose item was used last, and how many times running (an optional one no use brings about is left)
    uses: (&'static str, u32),
    /// when the objective's item was last used
    used_at: Option<Instant>,
    /// the talks asked for of an objective: its name and how many
    talks: (&'static str, u32),
    /// when the objective's talk was last asked for
    asked_to_talk: Option<Instant>,
    /// objectives given up, and when (as the bot's clock tells it, and as the calendar does: the second is kept
    /// across runs)
    given_up: BTreeMap<&'static str, (Instant, u64)>,
    /// the host character (GUID), once known
    pub(crate) host: Option<String>,
    /// when a dialog was last seen running (a companion joins a moment after their dialog ends)
    pub dialog_seen: Option<Instant>,
    /// the party's upkeep (levels, rests)
    pub upkeep: upkeep::Upkeep,
    /// the level-ups under way
    pub levels: levels::Levels,
    /// who has something to say
    pub talkers: crate::play::talkers::Talkers,
    /// when an artefact was last taken to hand, to be given
    pub readied: Option<Instant>,
    /// the conversation last left, how many times in a row, and when
    pub left: Option<(String, u32, Instant)>,
    /// where conversations turned the party back again and again, and when: kept clear of for a while
    pub turned: Vec<(crate::bridge::osi::Pos, Instant)>,

    /// the hunt for experience
    pub hunt: hunt::Hunt,
    /// the exploring of levels
    pub explore: explore::Explorer,
    /// the bodies to loot
    pub loot: loot::Loot,
    /// the armour the party wears
    pub gear: gear::Gear,
    /// where the level's waypoint shrines stand
    pub shrines: shrines::Shrines,
    /// the items of a sequence used so far: the objective, how many, and when the last was used
    sequence: Option<(&'static str, usize, Instant)>,
    /// the party as last asked of the game, and when (asked afresh after a moment: each question costs a tick of
    /// the story's thread, and the party is asked about many times a step)
    pub(crate) party: Option<(Instant, Vec<String>)>,
    /// fast travel (by the map's waypoints)
    pub waypoints: waypoint::Waypoints,
    /// the answers an errand under way looks for in dialogs (a companion to raise: Withers' resurrection)
    pub errand: Option<&'static [&'static str]>,
    /// the wards cast (or found beyond the party's means) for the objective pursued: the objective, the spell, on whom
    pub(crate) warded: Vec<(&'static str, &'static str, &'static str)>,
    /// when the party was last seen to (rests, loot, stragglers) on its way
    seen_to: Option<Instant>,
    /// when a platform was last sent or called (it takes a while to arrive)
    riding: Option<Instant>,
    /// since when everybody has been aboard the platform about to be sent
    boarded: Option<Instant>,
    /// when the map was last asked whether a walk leads to the objective's target at all
    cut_off: Option<Instant>,
    /// how far into the walkthrough each level's steps have been under way (the index of the farthest)
    pub(crate) furthest: std::collections::BTreeMap<&'static str, usize>,
    /// the objective and what it walks to whose way was last weighed (a walk, a journey first, or no way)
    reach_asked: Option<(&'static str, String)>,
    /// when the wait for the party to be together was last told in the log
    last_gathering: Option<Instant>,
    /// since when the host has waited for the party to be together (None: it does not wait)
    gather_since: Option<Instant>,
    /// the objective whose order is under way, where the host stood, and since when (it standing there for long is an order
    /// that moves nobody)
    stood: Option<(&'static str, crate::bridge::osi::Pos, Instant)>,
    /// when the host last went on without waiting for the party, its patience being out
    gather_held: Option<Instant>,
    /// the check whose dice the bot is clicking, and how often it has
    pub(crate) rolling: Option<String>,
    /// how often the dice of that check were clicked
    pub(crate) rolls: u32,
    /// which measure of the screen the clicks on the dice are given in (the one that rolled them last)
    pub(crate) click_scale: usize,
    /// when the host was last told to hide
    hid: Option<Instant>,
    /// how often the host was told to drink a potion of invisibility (a drink that does not take is not asked for
    /// for ever)
    drinks: u32,
    /// the objective the fight under way is fought for, as the fight last asked (a talk that ends in a fight
    /// leaves no moment between the two for the story to look)
    pub(crate) fought_for: Option<&'static str>,
    /// the objective whose hard fight the game was saved before, at its door
    saved_for: Option<&'static str>,
    /// when a party member was last given what it asked for (or the window for the gift closed with nothing to give)
    pub(crate) fed: Option<Instant>,
    /// who has been in the party beside the walkthrough's own companions (a Harper who joins for the assault, a
    /// hireling), as the game named them
    pub(crate) roster: Vec<String>,
    /// when the game was last asked who is in the party
    pub(crate) roster_asked: Option<Instant>,
}

impl Story {
    /// Leaves `time` out of what the objective pursued now has taken: a fight's time is no failing of the objective.
    pub fn excuse(&mut self, time: Duration) {
        if let Some((_, since)) = self.current.as_mut() {
            *since += time;
        }
    }

    /// Forgets what was under way (a game loaded: its orders, rests and travels are gone with the old story).
    pub fn loaded(&mut self) {
        // (What is pursued is pursued afresh: the game loaded, or started again after a crash.)
        if let Some((_, since)) = self.current.as_mut() {
            *since = Instant::now();
        }
        self.last_order = None;
        self.errand = None;
        self.upkeep.loaded();
        self.levels.loaded();
        self.talkers.loaded();
        self.waypoints.loaded();
        self.loot.loaded();
        self.gear.loaded();
        self.saved_for = None;
        self.party = None;
        self.sequence = None;
        self.riding = None;
        self.warded.clear();
        self.reach_asked = None;
        self.furthest.clear();
        self.fought_next = None;
        self.explore.loaded();
    }

    /// Gives the objective `name` up: the story goes on with what comes after it.
    pub fn give_up(&mut self, name: &'static str) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        self.given_up.insert(name, (Instant::now(), now));
    }

    /// A talk froze: where the objective under way is an optional one to talk to somebody, it is given up.
    pub(crate) fn give_up_the_talk(&mut self) {
        if let Some(o) = self.current().filter(|o| o.optional && matches!(o.goal, Goal::Talk(_))) {
            self.give_up(o.name);
        }
    }

    /// The objectives given up, each with when (seconds of the calendar), to be kept across runs.
    pub fn given_up(&self) -> BTreeMap<String, u64> {
        self.given_up.iter().map(|(name, (_, at))| (name.to_string(), *at)).collect()
    }

    /// Takes over the objectives a run before this one gave up not long ago (a bot started again does not try at
    /// once what it just found beyond it).
    pub fn restore_given_up(&mut self, kept: &BTreeMap<String, u64>) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        for (name, at) in kept {
            let age = Duration::from_secs(now.saturating_sub(*at));
            let Some(o) = MAIN_LINE.iter().find(|o| o.name == name) else { continue };
            // (A journey made, a one-time objective, stays done for good: a bot started again must not set out on it afresh.)
            if age < if o.optional { GIVEN_UP_KEPT.1 } else { GIVEN_UP_KEPT.0 } || o.once {
                self.given_up.insert(o.name, (Instant::now().checked_sub(age).unwrap_or_else(Instant::now), *at));
            }
        }
    }

    /// The objective pursued now, if any.
    pub fn current(&self) -> Option<&'static Objective> {
        let name = self.current.as_ref()?.0;
        MAIN_LINE.iter().find(|o| o.name == name)
    }

    /// The host character (GUID), once known.
    pub fn host(&self) -> Option<&str> {
        self.host.as_deref()
    }

    /// Everybody who may be in the party beside the host: the walkthrough's companions, then whoever else the game
    /// was seen to count among it.
    pub fn companions(&self) -> Vec<String> {
        let walking = super::party::walking_with(self.host().unwrap_or_default());
        walking.iter().map(|c| c.to_string()).chain(self.roster.iter().filter(|r| !walking.iter().any(|w| same(w, r))).cloned()).collect()
    }

    /// The answers the walkthrough wants picked (texts to prefer) and avoided, for the dialog running now.
    pub fn dialog_wishes(&self, _state: &GameState) -> (Vec<&'static str>, Vec<&'static str>) {
        let mut avoid = ALWAYS_AVOID.to_vec();
        if let Some(wished) = self.errand {
            // An errand (a companion to raise) has its own answers to look for.
            return (wished.to_vec(), avoid);
        }
        let mut prefer = match self.current() {
            Some(o) => {
                avoid.extend_from_slice(o.avoid);
                o.prefer.to_vec()
            }
            None => Vec::new(),
        };
        prefer.extend_from_slice(ALWAYS_PREFER);
        (prefer, avoid)
    }

    /// Whether the conversations met now are the objective's own (a companion to recruit, someone to talk to, an
    /// errand's): those are seen through; any other is left when a way out is offered.
    pub fn in_talks(&self) -> bool {
        self.errand.is_some() || self.current().is_some_and(|o| matches!(o.goal, Goal::Talk(_) | Goal::Take(_)) || matches!(o.done, Done::InParty(_)))
    }
}

/// The host character (the player's avatar), asked of the game once.
pub fn host(player: &mut Player) -> Result<Option<String>, BridgeError> {
    if player.story.host.is_none() {
        player.story.host = player.bridge.avatar()?;
    }
    Ok(player.story.host.clone())
}

/// The target of a goal (a hunt's changes as it goes).
fn target(goal: &Goal) -> Option<&'static str> {
    match *goal {
        Goal::Use(t) | Goal::UseOnce(t) | Goal::Talk(t) | Goal::Reach(t, _) | Goal::Attack(t) | Goal::Take(t) | Goal::TryEach(t) | Goal::Ride(t, _) | Goal::Socket(t, ..) => Some(t),
        Goal::UseEach(items) => items.first().copied(),
        Goal::Hunt | Goal::Explore | Goal::Travel(_) => None,
    }
}

/// Who of `members` can give `who` a cleric's guidance now (a cantrip: a die more on `who`'s next roll of an
/// ability), if `who` has none on.
fn guidance(player: &Player, who: &str, members: &[String]) -> Result<Option<String>, BridgeError> {
    if player.bridge.has_status(who, GUIDANCE.1)? {
        return Ok(None);
    }
    for member in members {
        if player.bridge.has_spell(member, GUIDANCE.0)? && player.bridge.distance(member, who)?.is_some_and(|d| d <= GUIDANCE_REACH) {
            return Ok(Some(member.clone()));
        }
    }
    Ok(None)
}

/// Asks the game in one go what seeing to the party is about to ask one thing at a time (who is in the party, how
/// each member is, where, what its casters have left): the host is walking meanwhile, and should not have to stand
/// while the bot asks.
fn ask_ahead(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    use serde_json::{json, Value};
    let companions = player.story.companions();
    let mut asks: Vec<(&str, Vec<Value>)> = Vec::new();
    for c in &companions {
        asks.push(("IsPartyMember", vec![json!(c), json!(0), Value::Null]));
        asks.push(("IsDead", vec![json!(c), Value::Null]));
    }
    player.bridge.ask_ahead(&asks)?;
    let members = party(player)?;
    let mut asks: Vec<(&str, Vec<Value>)> = vec![
        ("GetHostCharacter", vec![Value::Null]),
        ("PartyGetGold", vec![json!(host), Value::Null]),
        ("GetPosition", vec![json!(host), Value::Null, Value::Null, Value::Null]),
        ("GetEquippedWeapon", vec![json!(host), Value::Null]),
    ];
    for c in &companions {
        asks.push(("IsPartyMember", vec![json!(c), json!(0), Value::Null]));
        asks.push(("IsDead", vec![json!(c), Value::Null]));
    }
    for m in &members {
        for query in ["GetHitpoints", "GetMaxHitpoints", "IsDead", "IsInForceTurnBasedMode", "IsInCombat"] {
            asks.push((query, vec![json!(m), Value::Null]));
        }
        asks.push(("GetDistanceTo", vec![json!(m), json!(host), Value::Null]));
        asks.push(("InSamePartyGroup", vec![json!(m), json!(host), Value::Null]));
        for level in 1..=4 {
            asks.push(("GetActionResourceValuePersonal", vec![json!(m), json!("SpellSlot"), json!(level), Value::Null]));
        }
    }
    player.bridge.ask_ahead(&asks)
}

/// Who of the party goes where it must not be seen: whoever knows the veil (pass without trace: it is its caster's
/// own wherever it goes), else the host.
pub(super) fn stalker(player: &mut Player, host: &str) -> Result<String, BridgeError> {
    let soft_step = player.story.current().is_some_and(|o| o.name.contains("Soft-Step"));
    // (The Soft-Step trial is walked by one: the stealthiest, Astarion, as the guides have it; the rest wait out of it.)
    if soft_step {
        for member in party(player)? {
            if crate::play::story::walkthrough::ASTARION == member.as_str() && !player.bridge.is("IsDead", &member)? {
                return Ok(member);
            }
        }
    }
    for member in party(player)? {
        if soft_step && crate::play::story::walkthrough::SHADOWHEART == member.as_str() {
            continue;
        }
        if player.bridge.has_spell(&member, VEIL)? && !player.bridge.is("IsDead", &member)? {
            return Ok(member);
        }
    }
    Ok(host.to_string())
}

/// Keeps `who` from being seen where what watches sets back whom it sees, as a player would: a potion of
/// invisibility in its pack is drunk; without one it veils itself if it can (pass without trace) and hides. The
/// step, or None when it is as unseen as it can be.
fn unseen(player: &mut Player, who: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    for status in INVISIBLE {
        if player.bridge.has_status(who, status)? {
            return Ok(None);
        }
    }
    if let Some(potion) = player.bridge.item_in_inventory(INVISIBILITY_POTION, who)?.filter(|_| player.story.drinks < DRINKS) {
        log_info!(LOG, "{name}: {who} drinks a potion of invisibility");
        player.story.drinks += 1;
        player.bridge.use_item(who, &potion, "bg3bot_drink")?;
        return Ok(Some(Step::Acted(format!("{name}: drinking a potion of invisibility"))));
    }
    if player.bridge.has_spell(who, VEIL)? && !player.bridge.has_status(who, VEILED)? && !player.bridge.has_status(who, VEIL_AURA)? {
        log_info!(LOG, "{name}: {who} veils itself (pass without trace)");
        player.bridge.use_spell(who, VEIL, who)?;
        return Ok(Some(Step::Acted(format!("{name}: veiling"))));
    }
    if !player.bridge.has_status(who, SNEAKING)? {
        log_info!(LOG, "{name}: {who} hides");
        player.bridge.use_spell(who, HIDE, who)?;
        return Ok(Some(Step::Acted(format!("{name}: hiding"))));
    }
    Ok(None)
}

/// Does the next thing the story needs.
pub fn step(player: &mut Player, screen: &Screen) -> Result<Step, BridgeError> {
    if travel::riding(player) {
        // A platform carries the party: nobody is ordered anywhere meanwhile (a walk ordered off a moving floor is
        // one the engine has no path for, and it would put the walker there at once).
        return Ok(Step::Waited("a platform is on its way".into()));
    }
    if player.state.in_dialog() && !player.state.in_combat() {
        // A conversation runs (its window is off the screen for a moment, between two of its scenes): nothing of
        // the walkthrough is looked at meanwhile. A scene may have taken the party elsewhere for its length (a
        // visitor's fireside), and what an objective tells by where the host stands does not hold there: a
        // journey by the map was once begun from such a place, for a platform a land away.
        return Ok(Step::Waited("a conversation is running".into()));
    }
    let Some((o, host)) = objective_now(player)? else {
        player.story.current = None;
        return Ok(Step::Waited("no objective in this level".into()));
    };
    if o.level == interlude::INTERLUDE {
        interlude::camp(player, &host)?;
    }
    if player.state.in_camp(&host) && !matches!(o.done, Done::InParty(_)) {
        // In camp nothing of the walkthrough is pursued but a companion asked along again: the camp is another
        // place (what an objective tells by where the host stands does not hold there), and it is only seen to: its
        // night, the rest, the way out.
        if o.level == interlude::INTERLUDE && player.story.current.is_none_or(|(n, _)| n != o.name) {
            // (But in the intermezzo's camp the fight that wakes the party is fought for the objective.)
            log_info!(LOG, "objective: {}", o.name);
            player.story.current = Some((o.name, Instant::now()));
        }
        return Ok(upkeep::step(player, screen, &host)?.unwrap_or_else(|| Step::Waited("in camp".into())));
    }
    if player.story.current.is_none_or(|(n, _)| n != o.name) {
        let before = player.story.current.replace((o.name, Instant::now()));
        // (Kept when the one before is done; not when it was only left, a hunt with no prey: nothing is won then,
        // and the hunts of a level take turns every few seconds when none has prey.)
        let was = before.and_then(|(name, _)| MAIN_LINE.iter().find(|b| b.name == name));
        let won = match was {
            Some(b) => done(player, &host, o.level, b)?,
            None => false,
        };
        // (A journey to another land, made: it is not made again when the party is back.)
        if let Some(b) = was.filter(|b| b.once && won) {
            player.story.give_up(b.name);
        }
        // (Nor when it only flickered in between, one the party is back from: a companion stepped out of the party for
        // a moment of a scene, a flag that goes on and off. A save in the middle of such a scene is one to fall back
        // on into the same fight.)
        let flickered = player.story.previous == Some(o.name);
        player.story.previous = before.map(|(name, _)| name);
        if won && !o.unsaved && !flickered {
            // An objective was done: keep it (quicksave), so that a fall later costs little.
            player.falls = 0;
            log_info!(LOG, "saving the game (quicksave)");
            player.save()?;
        }
        log_info!(LOG, "objective: {}", o.name);
        player.undone = 0;
        player.story.warded.clear();
        player.story.last_order = None;
        player.travel.forget_ways();
    }
    // (The host that goes on "alone" (the burning inn) no longer parts the party: the user asked for all four chained
    // together, and sees no reason to break off; only walking past watchers, a long jump down and a path that only one may
    // walk (`apart`: the Faith-Leap trial) part it, below and in `chart::jumps`, and then the companions stay chained to
    // one another.)
    // Where the host must not be seen, the game is played at its own pace (what watches moves faster than the bot
    // looks, otherwise), and the walking knows where each watcher stands and looks.
    // (The Soft-Step trial is played at 1x from its first step to its gem: the trial is not raced.)
    player.careful = !o.unseen.is_empty() || o.name.contains("Soft-Step");
    player.travel.chart.watchers = chart::watchers(player, o.unseen)?;
    // (Past watchers who only set the walker back (a point of damage, the walk begun again), the waiting for them to look away
    // is given up after a while: one trial's key cost twenty minutes of it.)
    player.travel.chart.bold = !o.unseen.is_empty() && player.story.current.is_some_and(|(name, since)| name == o.name && since.elapsed() > BOLD_AFTER);
    // Who goes: the host, or past watchers whoever in the party veils itself (the veil is its caster's own, and
    // the others would only be seen), alone.
    // (A member at no hit points, not dead, lies there until a rest mends it: upkeep is looked to before the objective's own steps.)
    if !player.state.in_combat() && someone_at_no_hp(player)? {
        if let Some(step) = upkeep::step(player, screen, &host)? {
            return Ok(step);
        }
    }
    let goer = if o.unseen.is_empty() { host.clone() } else { stalker(player, &host)? };
    if !o.unseen.is_empty() || o.apart {
        travel::part(player, &host)?;
    } else if !player.state.in_combat() && !player.state.in_camp(&host) {
        travel::keep_chained(player, &host)?;
    }
    if !o.unseen.is_empty() && !player.state.in_combat() && !player.state.in_dialog() && player.story.hid.is_none_or(|t| t.elapsed() >= HIDE_EVERY) {
        if let Some(step) = unseen(player, &goer, o.name)? {
            player.story.hid = Some(Instant::now());
            return Ok(step);
        }
    }
    if o.guided && !player.state.in_combat() && !player.state.in_dialog() && player.story.hid.is_none_or(|t| t.elapsed() >= HIDE_EVERY) {
        let members = party(player)?;
        if let Some(guide) = guidance(player, &host, &members)? {
            // (A check ahead: a die more on it, cast again as often as it wears off on the way.)
            log_info!(LOG, "{}: {guide} guides {host}", o.name);
            player.story.hid = Some(Instant::now());
            player.bridge.use_spell(&guide, GUIDANCE.0, &host)?;
        }
    }
    if goer != host {
        // (The host stands where it is; the one who goes is led there, a hop of the map's way at a time.)
        return order(player, &goer, o);
    }
    let since = player.story.current.map(|(_, t)| t.elapsed()).unwrap_or_default();
    let patience = match o.goal {
        Goal::Hunt => HUNT_TIME,
        Goal::Explore => EXPLORE_TIME,
        _ if o.optional => OPTIONAL_TIME,
        _ => GIVE_UP,
    };
    if since > patience {
        log_warning!(LOG, "giving up on {} after {} minutes", o.name, since.as_secs() / 60);
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    }
    // The host walks on without a stop: the next walk is ordered as it nears the end of the one under way, and the
    // party is seen to (rests, loot, stragglers) now and then while it walks, not each time it arrives.
    let walk = travel::walking(player, &host)?;
    // (The camp, found by the map where no event told of it, before anybody is called out of it.)
    upkeep::camp_by_the_map(player, screen, &host)?;
    // (A place that harms the party is left before anything else is done there.)
    if let Some(step) = travel::harm::flee(player, &host, o.level)? {
        return Ok(step);
    }
    // (Nobody is walked away from: one trailing is waited for, or gone back for, before the next stretch.)
    if !player.state.in_combat() && travel::trailing(player, &host)? {
        if let Some(step) = gather(player, &host, o)? {
            return Ok(step);
        }
    }
    // (A walk for something else, to the body of the prey just felled, is none towards the goal, whatever it is
    // named after: the host is not sent on from it.)
    // (Exploring has no one thing to walk to, and its walks are the objective's own all the same: without being sent on
    // before it arrived, the party stopped at the end of every stretch while it was seen to, half its time standing.)
    let towards_goal = player.travel.purpose() == o.name && (o.goal == Goal::Explore || target(&o.goal).or(player.story.hunt.prey()).is_some_and(|goal| goal == player.travel.towards()));
    let due = player.story.seen_to.is_none_or(|t| t.elapsed() >= SEE_TO_EVERY);
    let on_its_way = match walk {
        travel::Walking::Nearing if towards_goal && !due => return order(player, &host, o),
        travel::Walking::Underway | travel::Walking::Nearing if !due => return Ok(Step::Waited(format!("{}: walking", o.name))),
        travel::Walking::Underway | travel::Walking::Nearing => {
            if towards_goal {
                // (The party is seen to now, which takes a moment: the host is sent on first, to have road enough
                // under its feet meanwhile.)
                order(player, &host, o)?;
            }
            true
        }
        travel::Walking::Stalled => {
            if travel::cut_a_looping_climb(player, &host)? {
                return Ok(Step::Acted("cut off a climb that went on of itself".into()));
            }
            // (The walk stalled may be one made for something else, a chest, a trader: named by its own purpose.)
            log_info!(LOG, "{}: the walk stalled: another way", player.travel.purpose());
            player.story.last_order = None;
            false
        }
        travel::Walking::Arrived => {
            player.story.last_order = None;
            if towards_goal && !due {
                // (Arrived with the party seen to a moment ago: straight on.)
                return order(player, &host, o);
            }
            false
        }
        travel::Walking::Idle => false,
    };
    player.story.seen_to = Some(Instant::now());
    let began = Instant::now();
    // (Any of the party moved at once, where the engine had no way to walk it: told, and the stretch kept from.)
    travel::watch_for_leaps(player)?;
    ask_ahead(player, &host)?;
    shrines::learn(player, &host)?;
    if let Some(step) = waypoint::step(player, screen)? {
        return Ok(step);
    }
    // (A long walk is begun from the waypoint nearest its end, a hunt's to its prey too, one kept to no part of the
    // level, and a side matter no walk comes near is left.)
    if !o.alone && !o.stays && o.unseen.is_empty() && o.level != interlude::INTERLUDE && !player.state.in_combat() {
        let bound = target(&o.goal).map(str::to_string).or_else(|| player.story.hunt.prey().filter(|_| o.goal == Goal::Hunt && o.ground == Ground::Anywhere).map(str::to_string));
        if let Some(bound) = bound.filter(|bound| player.story.reach_asked.as_ref().is_none_or(|(name, asked)| *name != o.name || asked != bound)) {
            player.story.reach_asked = Some((o.name, bound.clone()));
            match waypoint::reach(player, &host, &bound, o.optional)? {
                waypoint::Reach::Walk => {}
                waypoint::Reach::Travel(place) => {
                    if travel::together(player, &host) && waypoint::travel(player, &place) {
                        log_info!(LOG, "{}: walked to {bound} from {place}", o.name);
                        return Ok(Step::Acted("fast travel".into()));
                    }
                    // (Asked again once the party can go: asked once only, with a companion far off at that moment, the
                    // host walked on towards a part of the level no walk leads to.)
                    log_debug!(LOG, "{}: {bound} is come to from {place}, and the party is not ready to travel", o.name);
                    player.story.reach_asked = None;
                }
                waypoint::Reach::Nowhere => {
                    // (The engine's own ground may lead there where the map's does not: the walk is tried then. Not where
                    // the map's way ends a long way off: there the target is in another part of the level, which "nearer" over
                    // the ground does not tell of.)
                    let leads = match (player.bridge.position(&host)?, player.bridge.position(&bound)?) {
                        (Some(from), Some(to)) => chart::short_of(player, &host, from, to)?.is_none_or(|short| short <= FLOOD_WORTH) && travel::flood_leads(player, &host, from, to)?,
                        _ => false,
                    };
                    if !leads {
                        // (Not from a pocket: out of it first, and asked again from there.)
                        if let Some(step) = waypoint::escape(player, &host, o.name)? {
                            player.story.reach_asked = None;
                            return Ok(step);
                        }
                        log_warning!(LOG, "{}: no walk comes near {bound}, from here or from any waypoint found: left", o.name);
                        player.story.give_up(o.name);
                        return Ok(Step::Acted(format!("gave up on {}", o.name)));
                    }
                }
            }
        }
    }
    // (Never by the map where leaving loses what is pursued.)
    if let Some(goal_target) = target(&o.goal).filter(|_| !o.stays) {
        // (A host that waits for watchers to look away is not stuck: it is not sent elsewhere for it.)
        if travel::stuck(player) && o.unseen.is_empty() {
            log_warning!(LOG, "{}: no nearer the target for {} s", o.name, travel::STUCK.as_secs());
            player.travel.forget_ways();
            if (o.alone || travel::together(player, &host)) && waypoint::start_towards(player, &host, goal_target)? {
                return Ok(Step::Acted("fast travel".into()));
            }
        } else if o.level != interlude::INTERLUDE && travel::stranded(player, o.name) && (o.alone || travel::together(player, &host)) && waypoint::start_towards(player, &host, goal_target)? {
            player.travel.forget_ways();
            log_info!(LOG, "{}: no way on from here: by the map to another waypoint", o.name);
            return Ok(Step::Acted("fast travel".into()));
        } else if o.optional && o.level != interlude::INTERLUDE && travel::still_cut_off(player, o.name) {
            // (A side matter no way leads to, looked at afresh: left at once, not stood by for the most of a minute.)
            if let Some(step) = waypoint::escape(player, &host, o.name)? {
                return Ok(step);
            }
            log_info!(LOG, "{}: no way on, looked at afresh: left", o.name);
            player.story.give_up(o.name);
            return Ok(Step::Acted(format!("gave up on {}", o.name)));
        } else if o.level != interlude::INTERLUDE && travel::forget_when_cut_off(player, o.name) {
            // (Cut off, and no waypoint leads on: a fresh look at the ground, not two minutes of standing first.)
            log_info!(LOG, "{}: no way on from here, and no waypoint to go by: the ways tried are forgotten", o.name);
            if travel::trapped(player) {
                travel::reset_trapped(player);
                return Ok(player.take_back_a_trap(o.name));
            }
        } else if !player.state.in_combat() && o.level != interlude::INTERLUDE && !player.story.waypoints.places.is_empty() && player.story.cut_off.is_none_or(|t| t.elapsed() >= CUT_OFF_EVERY) {
            // The level's map shows no walk from here to anywhere near the target (halls behind a door that is
            // no walk, left by a travel): no walking up to a dead end first; another waypoint of the region now.
            // (None in the intermezzo: its astral plane has no waypoint, its gaps are the walk's to jump.)
            player.story.cut_off = Some(Instant::now());
            if let (Some(from), Some(to)) = (player.bridge.position(&host)?, player.bridge.position(goal_target)?) {
                // (By the map only together: who is not with the host is left behind by the journey.)
                if chart::short_of(player, &host, from, to)?.is_some_and(|short| short > CUT_OFF)
                    && (o.alone || travel::together(player, &host))
                    && waypoint::start_towards(player, &host, goal_target)?
                {
                    log_info!(LOG, "{}: no walk leads from here to {goal_target}: by the map to another waypoint", o.name);
                    return Ok(Step::Acted("fast travel".into()));
                }
            }
        }
    }
    // (A use the game has told is over is not waited out: the ship's sixty things stood the party for three seconds each.)
    let over = player.state.used_at.zip(player.story.last_order).is_some_and(|(done, ordered)| done >= ordered && done.elapsed() >= AFTER_USE);
    if !on_its_way && !over && player.story.last_order.is_some_and(|t| t.elapsed() < REORDER) {
        // (An order under way that moves nobody: the host stands where it stood for this long, and the objective is
        // given up, not waited on for the two minutes after which a walk is taken to be stuck, and again after them.)
        if let Some(at) = player.bridge.position(&host)? {
            match player.story.stood {
                Some((name, was, since)) if name == o.name && crate::bridge::osi::flat_distance(was, at) < STOOD_NEAR => {
                    // (Not for what the story cannot go on without, for long: felt out, and the host may stand while scenes play.)
                    let minor = o.optional || (matches!(o.goal, Goal::Explore | Goal::Hunt | Goal::Take(_)) && o.unseen.is_empty());
                    if (minor && since.elapsed() > STOOD_FOR || since.elapsed() > STOOD_LONG) && !player.state.in_combat() && !player.state.in_dialog() && !player.state.in_camp(&host) {
                        if let Some(step) = waypoint::escape(player, &host, o.name)? {
                            player.story.stood = None;
                            return Ok(step);
                        }
                        log_info!(LOG, "{}: the host has stood about [{:.0}, {:.0}, {:.0}] for {} s with an order under way: given up", o.name, at[0], at[1], at[2], since.elapsed().as_secs());
                        player.story.stood = None;
                        // (Exploring goes on without what held it: one tile or lever lost, not the objective for two hours.)
                        if o.goal == Goal::Explore && player.story.explore.skip_current(o.level) {
                            return Ok(Step::Acted(format!("{}: left what held the party", o.name)));
                        }
                        player.story.give_up(o.name);
                        return Ok(Step::Acted(format!("gave up on {}", o.name)));
                    }
                }
                _ => player.story.stood = Some((o.name, at, Instant::now())),
            }
        }
        return Ok(Step::Waited(format!("{} under way", o.name)));
    }
    // A fight hands control to each party member in turn: it goes back to the host (the party follows who is under
    // control, and the game's menus act for them). Not while the camera is with one of the others for its walk. (Asked of
    // the one selected: with the freed brain selected, the host walked back to it after every ladder, up and down for ever.)
    if !player.camera.following() && !player.bridge.controlled(&host)? && player.bridge.hitpoints(&host)?.is_some_and(|hp| hp > 0) {
        log_info!(LOG, "taking the host back under control");
        player.bridge.control(&host)?;
    }
    let before_upkeep = began.elapsed();
    if let Some(step) = upkeep::step(player, screen, &host)? {
        return Ok(step);
    }
    let after_upkeep = began.elapsed();
    if !player.state.in_combat() && !player.state.in_dialog() && !o.alone {
        // The turn-based mode the game forces on the party as the shadow curse first touches it is left, as a
        // player leaves it (in it every walk ends after a few metres).
        for member in party(player)? {
            if player.bridge.is("IsInForceTurnBasedMode", &member)? {
                log_info!(LOG, "{member} leaves the forced turn-based mode");
                player.bridge.call("ForceTurnBasedMode", &[serde_json::json!(member), serde_json::json!(0)])?;
            }
        }
        if let Some(step) = gear::light(player, &host)? {
            return Ok(step);
        }
        // (A walk to a container under way is finished before a body is walked to: no going there, away and back.)
        if player.story.loot.foraging() {
            if let Some(step) = loot::keep(player, &host, o)? {
                return Ok(step);
            }
        }
        if let Some(step) = loot::step(player, &host)? {
            return Ok(step);
        }
        if let Some(step) = loot::belongings(player, &host)? {
            return Ok(step);
        }
        if let Some(step) = gear::arms(player, &host)? {
            return Ok(step);
        }
        // (One of the three checks a pass: each lists the packs, and all three at once stood the party for five seconds
        // after every looting.)
        if !player.story.gear.seen_to_since(began) {
            if let Some(step) = gear::wear(player, &host)? {
                return Ok(step);
            }
        }
        if !player.story.gear.seen_to_since(began) {
            if let Some(step) = gear::step(player, &host)? {
                return Ok(step);
            }
        }
        if let Some(step) = crate::play::pack::tidy(player, &host)? {
            return Ok(step);
        }
        if o.unseen.is_empty() && !o.unsaved {
            if let Some(step) = loot::books::read(player)? {
                return Ok(step);
            }
        }
        if let Some(step) = loot::keep(player, &host, o)? {
            return Ok(step);
        }
        // (Whoever has something to say is heard, where the objective under way is none that must not wait.)
        if o.unseen.is_empty() && !o.unsaved && o.wards.is_empty() {
            if let Some(step) = crate::play::talkers::step(player, &host, matches!(o.goal, Goal::Explore | Goal::Hunt))? {
                return Ok(step);
            }
        }
    }
    let after_gear = began.elapsed();
    // (In camp everybody stands where they like: nobody is called.)
    // (Nor does a host that must not be seen stand and wait for one who was: it goes on.)
    upkeep::camp_by_the_map(player, screen, &host)?;
    if let Some(step) = gather(player, &host, o)? {
        return Ok(step);
    }
    crate::log_debug!(
        LOG,
        "the party seen to in {} ms (before its upkeep {}, upkeep done {}, gear and loot done {})",
        began.elapsed().as_millis(),
        before_upkeep.as_millis(),
        after_upkeep.as_millis(),
        after_gear.as_millis()
    );
    if on_its_way {
        // (Seen to, and nothing to do: the walk under way goes on.)
        return Ok(Step::Waited(format!("{}: walking", o.name)));
    }
    order(player, &host, o)
}

/// Keeps the party together: where one lags or has been left behind the host waits for it, calls it or goes back for
/// it ([`travel::regroup`]); None when everybody is with it.
fn gather(player: &mut Player, host: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    // (In camp everybody stands where they like: nobody is called. Nor does a host that must not be seen stand and
    // wait for one who was: it goes on.)
    if o.alone || !o.unseen.is_empty() || player.state.in_camp(host) || player.story.gather_held.is_some_and(|t| t.elapsed() < GATHER_HOLD) {
        return Ok(None);
    }
    if !travel::regroup(player, host)? {
        player.story.gather_since = None;
        return Ok(None);
    }
    player.story.last_order = Some(Instant::now());
    if let Some(stray) = player.travel.fetch.clone() {
        // (The party stays together: the host walks back to whoever did not come. Where no walk leads back to it (it
        // stayed below when a platform left), the party travels by the map to a waypoint of the region: a journey
        // takes everybody of the host's group along, from wherever each stands, and sets them down together. A way
        // to camp and back does not: each comes back to where it stood.)
        if travel::hop(player, host, &stray, "going back for a companion")? {
            return Ok(Some(Step::Acted("going back for a companion".into())));
        }
        if waypoint::start(player, GATHERING) {
            log_info!(LOG, "no walk leads back to {stray}: by the map to a waypoint, where the party is set down together");
            return Ok(Some(Step::Acted("fast travel to gather the party".into())));
        }
        // (Nor does the wait go on for ever where there is neither: the host goes on for a while without it, as below.)
        let since = *player.story.gather_since.get_or_insert_with(Instant::now);
        if since.elapsed() > NO_WAY_PATIENCE {
            log_info!(LOG, "no walk leads back to {stray}, and no travel is to be had: the party goes on for a while without waiting");
            player.story.gather_since = None;
            player.story.gather_held = Some(Instant::now());
            return Ok(None);
        }
        return Ok(Some(Step::Waited(format!("no walk leads back to {stray}, and no travel is to be had yet"))));
    }
    // (A host that has waited this long for companions who do not come nearer, nor can be gone back for, goes on: a wait
    // that does not end is a party that stands still for ever.)
    let since = *player.story.gather_since.get_or_insert_with(Instant::now);
    if since.elapsed() > GATHER_PATIENCE {
        log_info!(LOG, "the party has waited {} s to be together: it goes on for a while without waiting", since.elapsed().as_secs());
        player.story.gather_since = None;
        player.story.gather_held = Some(Instant::now());
        return Ok(None);
    }
    if player.story.last_gathering.is_none_or(|t| t.elapsed() >= Duration::from_secs(20)) {
        player.story.last_gathering = Some(Instant::now());
        log_info!(LOG, "the party waits to be together (in camp: {}, in a fight: {}, in a dialog: {})", player.state.in_camp(host), player.state.in_combat(), player.state.in_dialog());
    }
    Ok(Some(Step::Acted("the party waits to be together".into())))
}

/// Whether a party member lies at no hit points and is not dead (a rest is what mends it).
fn someone_at_no_hp(player: &mut Player) -> Result<bool, BridgeError> {
    for member in party(player)? {
        if player.bridge.hitpoints(&member)? == Some(0) && !player.bridge.is("IsDead", &member)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether a party member lies down (at no hit points, not dead) within a few metres of the host: helped up where it lies,
/// even where the host goes alone (nobody walks anywhere for it then).
pub(super) fn downed_near(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    for member in party(player)? {
        if player.bridge.hitpoints(&member)? == Some(0) && !player.bridge.is("IsDead", &member)? && player.bridge.distance(host, &member)?.is_some_and(|d| d < 4.0) {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_current_objective_s_wishes_apply_to_dialogs() {
        let mut s = Story::default();
        assert_eq!(s.dialog_wishes(&GameState::default()).0, ALWAYS_PREFER.to_vec(), "Gale is fed whatever is pursued");
        s.current = Some(("recruit Shadowheart", Instant::now()));
        let (prefer, avoid) = s.dialog_wishes(&GameState::default());
        assert!(prefer.contains(&"join"));
        assert!(avoid.contains(&"[attack]"));
        assert!(s.in_talks(), "a companion's recruiting is seen through");
        s.current = Some(("take the road to the Mountain Pass", Instant::now()));
        assert!(!s.in_talks() && s.dialog_wishes(&GameState::default()).0.contains(&"play along"));
        assert_eq!(target(&Goal::Talk("S_x")), Some("S_x"));
        assert_eq!(target(&Goal::Hunt), None);
    }
}
