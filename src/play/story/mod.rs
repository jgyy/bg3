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
pub mod gear;
pub mod hunt;
pub mod loot;
pub mod path;
pub mod travel;
pub mod upkeep;
pub mod walkthrough;
pub mod waypoint;

pub use super::party::{party, COMPANIONS};
use super::state::GameState;
use super::{Player, Step};
use crate::bridge::osi::flat_distance;
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::{log_info, log_warning};
use walkthrough::{Done, Goal, Objective, MAIN_LINE};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.story");

/// How long an order other than a walk (a use, a talk, an attack) is given before it is given again.
const REORDER: Duration = Duration::from_secs(3);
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
/// How far short of its target the map's way ends when no walk leads there from where the host stands.
const CUT_OFF: f64 = 80.0;
/// How often the map is asked whether a walk leads to the objective's target at all.
const CUT_OFF_EVERY: Duration = Duration::from_secs(20);
/// How long an objective given up stays given up across runs of the bot.
const GIVEN_UP_KEPT: Duration = Duration::from_secs(2 * 3600);
/// How long an objective may be pursued before it is given up.
const GIVE_UP: Duration = Duration::from_secs(1800);
/// How often the party is seen to (rests, loot, stragglers) while the host walks.
const SEE_TO_EVERY: Duration = Duration::from_secs(6);
/// How far from a character the host may ask them to talk at most, where no walk leads nearer (a caged or perched
/// character is a few metres off the ground).
const TALK_RANGE: f64 = 6.5;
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
const ALWAYS_AVOID: &[&str] = &["[attack]", "attack them", "prepare to attack", "attack him", "attack her", "draw your weapon", "kill", "find what you need yourself"];
/// Answers every objective wants: Gale given the magic artefact he asks for (refused over and over he leaves the
/// party for good), and peace made between companions who have come to blows.
const ALWAYS_PREFER: &[&str] =
    &["give gale a magic artefact", "no sense in us fighting", "before you do something you'll regret", "stand down, lae'zel", "stand down, shadowheart", "you don't have to do this"];

/// The walkthrough's progress.
#[derive(Debug, Clone, Default)]
pub struct Story {
    /// the answer last clicked in a dialog, and when (so a slow dialog is not clicked twice)
    pub last_answer: Option<(i64, Instant)>,
    /// when a dialog line was last skipped
    pub last_skip: Option<Instant>,
    /// the objective pursued now, and since when
    current: Option<(&'static str, Instant)>,
    /// when the last order was given
    last_order: Option<Instant>,
    /// objectives given up, and when (as the bot's clock tells it, and as the calendar does: the second is kept
    /// across runs)
    given_up: BTreeMap<&'static str, (Instant, u64)>,
    /// the host character (GUID), once known
    pub(crate) host: Option<String>,
    /// when a dialog was last seen running (a companion joins a moment after their dialog ends)
    pub dialog_seen: Option<Instant>,
    /// the party's upkeep (levels, rests)
    pub upkeep: upkeep::Upkeep,

    /// the hunt for experience
    pub hunt: hunt::Hunt,
    /// the bodies to loot
    pub loot: loot::Loot,
    /// the armour the party wears
    pub gear: gear::Gear,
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
    /// when the map was last asked whether a walk leads to the objective's target at all
    cut_off: Option<Instant>,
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
    /// Forgets what was under way (a game loaded: its orders, rests and travels are gone with the old story).
    pub fn loaded(&mut self) {
        self.last_order = None;
        self.errand = None;
        self.upkeep.loaded();
        self.waypoints.loaded();
        self.loot.loaded();
        self.gear.loaded();
        self.saved_for = None;
        self.party = None;
        self.sequence = None;
        self.riding = None;
        self.warded.clear();
    }

    /// Gives the objective `name` up: the story goes on with what comes after it.
    pub fn give_up(&mut self, name: &'static str) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        self.given_up.insert(name, (Instant::now(), now));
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
            if age < GIVEN_UP_KEPT {
                self.given_up.insert(o.name, (Instant::now().checked_sub(age).unwrap_or_else(Instant::now), *at));
            }
        }
    }

    /// Takes the hunts given up up again (the party is stronger: what it left may be fair prey now).
    pub fn hunt_again(&mut self) {
        self.given_up.retain(|name, _| !MAIN_LINE.iter().any(|o| o.name == *name && o.goal == Goal::Hunt));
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
        COMPANIONS.iter().map(|c| c.to_string()).chain(self.roster.iter().cloned()).collect()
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

/// The level the host is in.
fn level(player: &mut Player, host: &str) -> Result<Option<String>, BridgeError> {
    if let Some(l) = player.state.level.clone() {
        return Ok(Some(l));
    }
    player.bridge.region(host)
}

/// Whether a done-test holds.
fn holds(player: &mut Player, host: &str, level: &str, done: &Done) -> Result<bool, BridgeError> {
    Ok(match *done {
        Done::LeftLevel(l) => level != l,
        Done::InParty(c) => player.bridge.in_party(c)?,
        Done::Step(q, s) => player.state.has_step(q, s) || player.bridge.quest_step(host, q, s)?,
        Done::Near(obj, r) => player.bridge.distance(host, obj)?.is_some_and(|d| d <= r),
        Done::Destroyed(obj) => player.bridge.is("IsDestroyed", obj)?,
        Done::Dead(who) => player.bridge.is("IsDead", who)?,
        Done::Either(a, b) => holds(player, host, level, a)? || holds(player, host, level, b)?,
        Done::Flag(flag) => {
            // (A flag found set is kept as if its setting had been heard: not asked about again at every step.)
            let set = player.state.flags.contains(flag) || player.bridge.flag(flag, NULL_GUID)?;
            if set {
                player.state.flags.insert(flag.to_string());
            }
            set
        }
        Done::Level(n) => player.bridge.level(host)?.is_some_and(|l| l >= n),
        Done::Under(n) => player.bridge.level(host)?.is_some_and(|l| l < n),
        Done::GivenUp(name) => player.story.given_up.contains_key(name),
        Done::Unset(flag) => !(player.state.flags.contains(flag) || player.bridge.flag(flag, NULL_GUID)?),
        Done::Opened(door) => player.bridge.is("IsOpened", door)?,
        Done::Below(height) => player.bridge.position(host)?.is_some_and(|at| at[1] < height),
        Done::Above(height) => player.bridge.position(host)?.is_some_and(|at| at[1] > height),
        Done::Far(obj, r) => player.bridge.distance(host, obj)?.is_some_and(|d| d > r),
        Done::On(flag, obj) => player.bridge.flag(flag, obj)?,
        Done::There(item) => player.bridge.is("IsOnStage", item)?,
        Done::Gone(obj) => !player.bridge.is("IsOnStage", obj)?,
        Done::Held(item) => held(player, item)?,
        Done::Lacks(item) => !held(player, item)?,
    })
}

/// Whether an objective is done.
fn done(player: &mut Player, host: &str, level: &str, o: &Objective) -> Result<bool, BridgeError> {
    holds(player, host, level, &o.done)
}

/// The first objective of the current level not done (nor given up); when every one is done or given up, the one
/// given up longest ago, taken up again.
pub fn objective_now(player: &mut Player) -> Result<Option<(&'static Objective, String)>, BridgeError> {
    let Some(host) = host(player)? else { return Ok(None) };
    let Some(level) = level(player, &host)? else { return Ok(None) };
    for o in MAIN_LINE.iter().filter(|o| o.level == level) {
        if !player.story.given_up.contains_key(o.name) && !done(player, &host, &level, o)? {
            return Ok(Some((o, host)));
        }
    }
    let mut oldest: Option<(&'static Objective, Instant)> = None;
    for o in MAIN_LINE.iter().filter(|o| o.level == level) {
        let Some(&(when, _)) = player.story.given_up.get(o.name) else { continue };
        if oldest.is_none_or(|(_, t)| when < t) && !done(player, &host, &level, o)? {
            oldest = Some((o, when));
        }
    }
    if let Some((o, _)) = oldest {
        log_info!(LOG, "every objective here is done or given up: taking up {} again", o.name);
        player.story.given_up.remove(o.name);
        return Ok(Some((o, host)));
    }
    Ok(None)
}

/// Finds out which objective the party is at when the bot does not know yet (it was started in the middle of a
/// conversation: the answers the walkthrough wishes for are the objective's, and a bot that answered before it
/// knew its objective gave the first answer offered, once, where a roll was wished for).
pub fn recall(player: &mut Player) -> Result<(), BridgeError> {
    if player.story.current.is_none() {
        if let Some((o, _)) = objective_now(player)? {
            log_info!(LOG, "objective (taken up in the middle of things): {}", o.name);
            player.story.current = Some((o.name, Instant::now()));
        }
    }
    Ok(())
}

/// The target of a goal (a hunt's changes as it goes).
fn target(goal: &Goal) -> Option<&'static str> {
    match *goal {
        Goal::Use(t) | Goal::Talk(t) | Goal::Reach(t, _) | Goal::Attack(t) | Goal::Take(t) | Goal::TryEach(t) | Goal::Ride(t, _) | Goal::Socket(t, ..) => Some(t),
        Goal::UseEach(items) => items.first().copied(),
        Goal::Hunt | Goal::Travel(_) => None,
    }
}

/// Casts the next of the objective's wards on those it wants kept alive, before the talk that brings the fight on:
/// each spell once on each, by a party member who knows it and has what it costs (written down as in a fight: the
/// story's calls charge nothing). The step, or None when all are cast or beyond the party's means.
fn ward(player: &mut Player, o: &Objective) -> Result<Option<Step>, BridgeError> {
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    for &spell in o.wards {
        for &kept in o.guard {
            if player.story.warded.contains(&(o.name, spell, kept)) {
                continue;
            }
            player.story.warded.push((o.name, spell, kept));
            let cost = player.combat.costs.of(spell);
            // (`host`: the party's own leader, who goes into the fight first.)
            let on = match kept {
                HOST => player.story.host.clone().unwrap_or_default(),
                other => other.to_string(),
            };
            for member in party(player)? {
                if !player.bridge.has_spell(&member, spell)? {
                    continue;
                }
                let Some(paid) = crate::play::combat::budget::payable(player, &member, spell, &cost, 0.0)? else { continue };
                log_info!(LOG, "{}: {member} casts {spell} on {on}", o.name);
                player.combat.ledger.charge(&member, &paid, spell);
                player.bridge.use_spell(&member, spell, &on)?;
                return Ok(Some(Step::Acted(format!("cast {spell} on {on}"))));
            }
            log_info!(LOG, "{}: nobody in the party can cast {spell} now", o.name);
        }
    }
    Ok(None)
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

/// Orders `who` towards the objective's goal (one order; the engine carries it out over the next moments).
pub fn order(player: &mut Player, who: &str, o: &Objective) -> Result<Step, BridgeError> {
    player.story.last_order = Some(Instant::now());
    if o.rested && player.story.saved_for != Some(o.name) && !player.state.in_combat() {
        // A hard fight ahead: the game is kept at its door (some way off: what waits there may come out to meet
        // the party), so that the fight lost is taken up again from here and not from a land away.
        if let Some(d) = target(&o.goal).map(|t| player.bridge.distance(who, t)).transpose()?.flatten().filter(|d| *d <= DOOR) {
            player.story.saved_for = Some(o.name);
            log_info!(LOG, "{}: a hard fight ahead ({d:.0} m off): saving the game (quicksave)", o.name);
            player.save()?;
        }
    }
    match o.goal {
        Goal::Use(_) if matches!(o.done, Done::InParty(c) if player.bridge.distance(who, c)?.is_some_and(|d| d < REJOIN) && !player.bridge.is("IsInvisible", c)?) => {
            // A companion met before and left behind (in camp): asked to come along again. (One not met yet may
            // stand right here unseen, as Gale does inside his portal until the shrine is used: that one is no one
            // to ask.)
            let Done::InParty(c) = o.done else { return Ok(Step::Waited("no companion".into())) };
            if player.state.in_dialog() || player.story.dialog_seen.is_some_and(|t| t.elapsed() < Duration::from_secs(6)) {
                return Ok(Step::Waited("a dialog is running or just ended".into()));
            }
            if travel::walk_up(player, who, c, TALK_NEAR, TALK_RANGE, o.name)? {
                log_info!(LOG, "{}: asking {c} to come along again", o.name);
                player.bridge.talk(c, who)?;
            }
        }
        Goal::Use(item) => {
            // What the party carries is used out of the pack of whoever has it (a bell rung, a potion drunk).
            let holder = player.bridge.query("GetInventoryOwner", &[serde_json::json!(item), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(serde_json::Value::as_str).map(str::to_string));
            if let Some(holder) = holder.filter(|h| !h.is_empty() && !h.starts_with("NULL_")) {
                if player.bridge.in_party(&holder)? {
                    if player.state.in_dialog() || player.story.dialog_seen.is_some_and(|t| t.elapsed() < Duration::from_secs(6)) {
                        return Ok(Step::Waited("a dialog is running or just ended".into()));
                    }
                    log_info!(LOG, "{}: {holder} uses {item} out of its pack", o.name);
                    player.bridge.use_item(&holder, item, "bg3bot_use")?;
                    player.story.last_order = Some(Instant::now());
                    return Ok(Step::Acted(o.name.to_string()));
                }
            }
            // The character walks right up to the item first, as a player's does (the engine's use reaches it from
            // where the character stands).
            if travel::walk_up(player, who, item, USE_NEAR, USE_RANGE, o.name)? {
                if !o.alone && !travel::together(player, who) {
                    // (A door or a device may lead elsewhere: used with the party gathered, not ahead of it.)
                    return Ok(Step::Waited(format!("{}: waiting for the party to gather", o.name)));
                }
                log_info!(LOG, "{}: {who} uses {item}", o.name);
                if matches!(o.done, Done::LeftLevel(_)) || item.contains("Teleporter") || item.contains("EntranceHelper") {
                    // A level's exit asks whether the party is ready to go: the bot is.
                    player.asked = Some(Instant::now());
                }
                player.bridge.use_item(who, item, "bg3bot_use")?;
            }
        }
        Goal::Talk(npc) => {
            if player.state.in_dialog() || player.story.dialog_seen.is_some_and(|t| t.elapsed() < Duration::from_secs(6)) {
                return Ok(Step::Waited("a dialog is running or just ended".into()));
            }
            let d = player.bridge.distance(who, npc)?.unwrap_or(f64::MAX);
            // (What the objective wants cast before the talk is cast from a few steps off, then the host walks
            // right up.)
            if d <= TALK_RANGE {
                if let Some(step) = ward(player, o)? {
                    return Ok(step);
                }
            }
            if travel::walk_up(player, who, npc, TALK_NEAR, TALK_RANGE, o.name)? {
                log_info!(LOG, "{}: talking to {npc}", o.name);
                player.bridge.talk(npc, who)?;
            }
        }
        Goal::Reach(obj, _) => {
            travel::hop(player, who, obj, o.name)?;
        }
        Goal::UseEach(items) => {
            let (used, since) = match player.story.sequence {
                Some((name, used, since)) if name == o.name => (used, since),
                _ => (0, Instant::now() - SEQUENCE_STEP),
            };
            if since.elapsed() < SEQUENCE_STEP {
                return Ok(Step::Waited(format!("{}: the last one is settling", o.name)));
            }
            let Some(&item) = items.get(used) else {
                // All used and the objective not done (a wrong start, a use that did not take): once more from the first.
                if since.elapsed() > SEQUENCE_AGAIN {
                    log_info!(LOG, "{}: all used and nothing came of it: once more from the first", o.name);
                    player.story.sequence = Some((o.name, 0, Instant::now() - SEQUENCE_STEP));
                }
                return Ok(Step::Waited(format!("{}: all used", o.name)));
            };
            player.story.sequence = Some((o.name, used, since));
            if travel::walk_up(player, who, item, USE_NEAR, USE_RANGE, o.name)? {
                log_info!(LOG, "{}: {who} uses {item} ({} of {})", o.name, used + 1, items.len());
                player.bridge.use_item(who, item, "bg3bot_use")?;
                player.story.sequence = Some((o.name, used + 1, Instant::now()));
            }
        }
        Goal::TryEach(item) => {
            let (tried, since) = match player.story.sequence {
                Some((name, tried, since)) if name == o.name => (tried, since),
                _ => (0, Instant::now() - TRY_STEP),
            };
            if since.elapsed() < TRY_STEP || player.state.in_dialog() {
                return Ok(Step::Waited(format!("{}: the last try is settling", o.name)));
            }
            let members = party(player)?;
            let Some(member) = members.get(tried) else {
                player.story.sequence = None;
                if player.undone < TRY_AGAIN {
                    // Every roll failed: taken back, as a player loads the save before it and tries again.
                    player.undone += 1;
                    log_info!(LOG, "{}: everybody has tried, and nothing came of it: loading the last save to try again (try {})", o.name, player.undone + 1);
                    player.reload = true;
                    return Ok(Step::Acted(format!("{}: taken back", o.name)));
                }
                log_info!(LOG, "{}: everybody has tried, and nothing came of it: given up", o.name);
                player.story.give_up(o.name);
                return Ok(Step::Acted(format!("gave up on {}", o.name)));
            };
            player.story.sequence = Some((o.name, tried, since));
            // (Whoever's try it is walks right up to it first.)
            if !travel::walk_up(player, member, item, USE_NEAR, USE_RANGE, o.name)? {
                return Ok(Step::Acted(format!("{}: walking up", o.name)));
            }
            if let Some(guide) = guidance(player, member, &members)? {
                // (A cleric's guidance first: a die more on the roll.)
                log_info!(LOG, "{}: {guide} guides {member}", o.name);
                player.bridge.use_spell(&guide, GUIDANCE.0, member)?;
                player.story.sequence = Some((o.name, tried, Instant::now() - TRY_STEP + GUIDANCE_TIME));
            } else {
                log_info!(LOG, "{}: {member} tries {item} ({} of {})", o.name, tried + 1, members.len());
                player.bridge.use_item(member, item, "bg3bot_use")?;
                player.story.sequence = Some((o.name, tried + 1, Instant::now()));
            }
        }
        Goal::Ride(lever, calls) => {
            if let Some(step) = travel::ride(player, who, o, lever, calls)? {
                return Ok(step);
            }
        }
        Goal::Socket(altar, gems, count) => {
            if let Some(step) = gear::socket(player, who, o.name, altar, gems, count)? {
                return Ok(step);
            }
        }
        Goal::Take(item) => {
            // Where it is: lying in the world, or in something (a body, a chest), which is walked up to instead.
            let holder = player.bridge.query("GetInventoryOwner", &[serde_json::json!(item), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(serde_json::Value::as_str).map(str::to_string));
            let holder = holder.filter(|h| !h.is_empty() && !h.starts_with("NULL_"));
            match holder {
                Some(holder) if player.bridge.in_party(&holder)? => return Ok(Step::Waited(format!("{}: the party has it", o.name))),
                Some(holder) if !travel::walk_up(player, who, &holder, USE_NEAR, TAKE_RANGE, o.name)? => {}
                Some(holder) => {
                    log_info!(LOG, "{}: {who} takes {item} out of {holder}", o.name);
                    player.bridge.call("ToInventory", &[serde_json::json!(item), serde_json::json!(who), serde_json::json!(1), serde_json::json!(1), serde_json::json!(1)])?;
                }
                // (What is not there to see is not there to take: a prize the story has yet to bring forth.)
                None if !player.bridge.is("IsOnStage", item)? => return Ok(Step::Waited(format!("{}: {item} is not there yet", o.name))),
                None if !travel::walk_up(player, who, item, USE_NEAR, TAKE_RANGE, o.name)? => {}
                None => {
                    log_info!(LOG, "{}: {who} picks up {item}", o.name);
                    player.bridge.call("Pickup", &[serde_json::json!(who), serde_json::json!(item), serde_json::json!("bg3bot_take"), serde_json::json!(1)])?;
                }
            }
        }
        Goal::Travel(place) => {
            if !o.alone && !travel::together(player, who) {
                return Ok(Step::Waited(format!("{}: waiting for the party to gather", o.name)));
            }
            return Ok(match waypoint::travel(player, place) {
                true => Step::Acted(format!("{}: travelling to {place} by the map", o.name)),
                false => Step::Waited(format!("{}: the travel to {place} is under way or was refused", o.name)),
            });
        }
        Goal::Hunt => {
            if let Some(step) = hunt::order(player, who, o.name)? {
                return Ok(step);
            }
            log_info!(LOG, "{}: no prey left that the party can take on: moving on", o.name);
            player.story.give_up(o.name);
        }
        Goal::Attack(obj) if player.bridge.distance(who, obj)?.unwrap_or(f64::MAX) > ATTACK_RANGE => {
            // (What the objective wants cast before the fight is cast as the party comes near, short of where the
            // enemy sees it.)
            if player.bridge.distance(who, obj)?.unwrap_or(f64::MAX) < WARD_RANGE {
                if let Some(step) = ward(player, o)? {
                    return Ok(step);
                }
            }
            travel::hop(player, who, obj, o.name)?;
        }
        Goal::Attack(obj) => {
            // Out of reach (a hanging cage): a ranged cantrip the character knows, else a plain attack.
            let reach = match (player.bridge.position(who)?, player.bridge.position(obj)?) {
                (Some(a), Some(b)) => flat_distance(a, b) < 2.0 && (a[1] - b[1]).abs() < 2.0,
                _ => false,
            };
            let mut ranged = None;
            if !reach {
                for spell in RANGED_CANTRIPS {
                    if player.bridge.has_spell(who, spell)? {
                        ranged = Some(spell);
                        break;
                    }
                }
            }
            match ranged {
                Some(spell) => {
                    log_info!(LOG, "{}: {who} casts {spell} at {obj}", o.name);
                    player.bridge.use_spell(who, spell, obj)?;
                }
                None => {
                    log_info!(LOG, "{}: {who} attacks {obj}", o.name);
                    player.bridge.attack(who, obj)?;
                }
            }
        }
    }
    Ok(Step::Acted(o.name.to_string()))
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
fn stalker(player: &mut Player, host: &str) -> Result<String, BridgeError> {
    for member in party(player)? {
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

/// Whether an item is in the pack of one of the party.
fn held(player: &mut Player, item: &str) -> Result<bool, BridgeError> {
    let holder = player.bridge.query("GetInventoryOwner", &[serde_json::json!(item), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(serde_json::Value::as_str).map(str::to_string));
    match holder.filter(|h| !h.is_empty() && !h.starts_with("NULL_")) {
        Some(holder) => player.bridge.in_party(&holder),
        None => Ok(false),
    }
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
    if player.state.in_camp(&host) && !matches!(o.done, Done::InParty(_)) {
        // In camp nothing of the walkthrough is pursued but a companion asked along again: the camp is another
        // place (what an objective tells by where the host stands does not hold there), and it is only seen to: its
        // night, the rest, the way out.
        return Ok(upkeep::step(player, screen, &host)?.unwrap_or_else(|| Step::Waited("in camp".into())));
    }
    if player.story.current.is_none_or(|(n, _)| n != o.name) {
        let before = player.story.current.replace((o.name, Instant::now()));
        // (Kept when the one before is done; not when it was only left, a hunt with no prey: nothing is won then,
        // and the hunts of a level take turns every few seconds when none has prey.)
        let won = match before.and_then(|(name, _)| MAIN_LINE.iter().find(|b| b.name == name)) {
            Some(b) => done(player, &host, o.level, b)?,
            None => false,
        };
        if won && !o.unsaved {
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
    if o.alone {
        travel::part(player, &host)?;
    }
    // Where the host must not be seen, the game is played at its own pace (what watches moves faster than the bot
    // looks, otherwise), and the walking knows where each watcher stands and looks.
    player.careful = !o.unseen.is_empty();
    player.travel.chart.watchers = chart::watchers(player, o.unseen)?;
    // Who goes: the host, or past watchers whoever in the party veils itself (the veil is its caster's own, and
    // the others would only be seen), alone.
    let goer = if o.unseen.is_empty() { host.clone() } else { stalker(player, &host)? };
    if !o.unseen.is_empty() {
        travel::part(player, &host)?;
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
    if since > GIVE_UP && o.goal != Goal::Hunt {
        log_warning!(LOG, "giving up on {} after {} minutes", o.name, since.as_secs() / 60);
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    }
    // The host walks on without a stop: the next walk is ordered as it nears the end of the one under way, and the
    // party is seen to (rests, loot, stragglers) now and then while it walks, not each time it arrives.
    let walk = travel::walking(player, &host)?;
    // (A walk for something else, to the body of the prey just felled, is none towards the goal, whatever it is
    // named after: the host is not sent on from it.)
    let towards_goal = player.travel.purpose() == o.name && target(&o.goal).or(player.story.hunt.prey()).is_some_and(|goal| goal == player.travel.towards());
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
            log_info!(LOG, "{}: the walk stalled: another way", o.name);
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
    ask_ahead(player, &host)?;
    if let Some(step) = waypoint::step(player, screen)? {
        return Ok(step);
    }
    if let Some(goal_target) = target(&o.goal) {
        // (A host that waits for watchers to look away is not stuck: it is not sent elsewhere for it.)
        if travel::stuck(player) && o.unseen.is_empty() {
            log_warning!(LOG, "{}: no nearer the target for {} s", o.name, travel::STUCK.as_secs());
            player.travel.forget_ways();
            if waypoint::start(player, goal_target) {
                return Ok(Step::Acted("fast travel".into()));
            }
        } else if !player.state.in_combat() && player.story.cut_off.is_none_or(|t| t.elapsed() >= CUT_OFF_EVERY) {
            // The level's map shows no walk from here to anywhere near the target (halls behind a door that is
            // no walk, left by a travel): no walking up to a dead end first; another waypoint of the region now.
            player.story.cut_off = Some(Instant::now());
            if let (Some(from), Some(to)) = (player.bridge.position(&host)?, player.bridge.position(goal_target)?) {
                // (By the map only together: who is not with the host is left behind by the journey.)
                if chart::short_of(player, &host, from, to)?.is_some_and(|short| short > CUT_OFF) && (o.alone || travel::together(player, &host)) && waypoint::start(player, goal_target) {
                    log_info!(LOG, "{}: no walk leads from here to {goal_target}: by the map to another waypoint", o.name);
                    return Ok(Step::Acted("fast travel".into()));
                }
            }
        }
    }
    if !on_its_way && player.story.last_order.is_some_and(|t| t.elapsed() < REORDER) {
        return Ok(Step::Waited(format!("{} under way", o.name)));
    }
    // A fight hands control to each party member in turn: it goes back to the host (the party follows who is under
    // control, and the game's menus act for them).
    if player.bridge.host_character()?.is_some_and(|c| !crate::bridge::osi::same(&c, &host)) {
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
        if let Some(step) = loot::step(player, &host)? {
            return Ok(step);
        }
        if let Some(step) = loot::belongings(player, &host)? {
            return Ok(step);
        }
        if let Some(step) = gear::arms(player, &host)? {
            return Ok(step);
        }
        if let Some(step) = gear::wear(player, &host)? {
            return Ok(step);
        }
        if let Some(step) = gear::step(player, &host)? {
            return Ok(step);
        }
        if let Some(step) = crate::play::pack::tidy(player, &host)? {
            return Ok(step);
        }
        if let Some(step) = loot::keep(player, &host, o)? {
            return Ok(step);
        }
    }
    let after_gear = began.elapsed();
    // (In camp everybody stands where they like: nobody is called.)
    // (Nor does a host that must not be seen stand and wait for one who was: it goes on.)
    if !o.alone && o.unseen.is_empty() && !player.state.in_camp(&host) && travel::regroup(player, &host)? {
        player.story.last_order = Some(Instant::now());
        if let Some(stray) = player.travel.fetch.clone() {
            // (The party stays together: the host walks back to whoever did not come. Where no walk leads back to
            // it (it stayed below when a platform left), the party travels by the map to a waypoint of the region:
            // a journey takes everybody of the host's group along, from wherever each stands, and sets them down
            // together. A way to camp and back does not: each comes back to where it stood.)
            if !travel::hop(player, &host, &stray, "going back for a companion")? && waypoint::start(player, GATHERING) {
                log_info!(LOG, "no walk leads back to {stray}: by the map to a waypoint, where the party is set down together");
                return Ok(Step::Acted("fast travel to gather the party".into()));
            }
            return Ok(Step::Acted("going back for a companion".into()));
        }
        return Ok(Step::Acted("called the party together".into()));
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
