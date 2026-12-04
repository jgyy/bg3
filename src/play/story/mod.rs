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
/// How long an objective may be pursued before it is given up.
const GIVE_UP: Duration = Duration::from_secs(1800);
/// How often the party is seen to (rests, loot, stragglers) while the host walks.
const SEE_TO_EVERY: Duration = Duration::from_secs(6);
/// How close the host walks to a character before asking them to talk (a caged or perched character is a few
/// metres off the ground).
const TALK_RANGE: f64 = 6.5;

/// The null GUID (the owner of global flags).
pub(crate) const NULL_GUID: &str = "NULL_00000000-0000-0000-0000-000000000000";
/// How near a companion met before must be to be asked to come along again (rather than met afresh).
const REJOIN: f64 = 40.0;
/// How close the character walks before using an item (a player's character walks up to it; the engine's use does not
/// walk).
const USE_RANGE: f64 = 6.0;
/// How long one use of a sequence is given before the next.
const SEQUENCE_STEP: Duration = Duration::from_secs(4);
/// How long after the last use of a sequence it is begun again, the objective not being done.
const SEQUENCE_AGAIN: Duration = Duration::from_secs(15);
/// How close the character walks to an item, or to what holds it, before taking it.
const TAKE_RANGE: f64 = 3.0;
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
const ALWAYS_AVOID: &[&str] = &["[attack]", "attack them", "prepare to attack", "attack him", "attack her", "draw your weapon", "kill", "give gale"];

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
    /// objectives given up, and when
    given_up: BTreeMap<&'static str, Instant>,
    /// the host character (GUID), once known
    host: Option<String>,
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
    party: Option<(Instant, Vec<String>)>,
    /// fast travel (by the map's waypoints)
    pub waypoints: waypoint::Waypoints,
    /// the answers an errand under way looks for in dialogs (a companion to raise: Withers' resurrection)
    pub errand: Option<&'static [&'static str]>,
    /// the wards cast (or found beyond the party's means) for the objective pursued: the objective, the spell, on whom
    warded: Vec<(&'static str, &'static str, &'static str)>,
    /// when the party was last seen to (rests, loot, stragglers) on its way
    seen_to: Option<Instant>,
}

impl Story {
    /// Forgets what was under way (a game loaded: its orders, rests and travels are gone with the old story).
    pub fn loaded(&mut self) {
        self.last_order = None;
        self.errand = None;
        self.upkeep.loaded();
        self.waypoints.loaded();
        self.loot.loaded();
        self.party = None;
        self.sequence = None;
        self.warded.clear();
    }

    /// Gives the objective `name` up: the story goes on with what comes after it.
    pub fn give_up(&mut self, name: &'static str) {
        self.given_up.insert(name, Instant::now());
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

    /// The answers the walkthrough wants picked (texts to prefer) and avoided, for the dialog running now.
    pub fn dialog_wishes(&self, _state: &GameState) -> (Vec<&'static str>, Vec<&'static str>) {
        let mut avoid = ALWAYS_AVOID.to_vec();
        if let Some(wished) = self.errand {
            // An errand (a companion to raise) has its own answers to look for.
            return (wished.to_vec(), avoid);
        }
        let prefer = match self.current() {
            Some(o) => {
                avoid.extend_from_slice(o.avoid);
                o.prefer.to_vec()
            }
            None => Vec::new(),
        };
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

/// The companions the walkthrough recruits.
pub const COMPANIONS: [&str; 3] = [walkthrough::SHADOWHEART, walkthrough::LAEZEL, walkthrough::GALE];

/// How long the party's list is taken to hold.
const PARTY_AGE: Duration = Duration::from_millis(1500);

/// The party: the host and the living companions in it.
pub fn party(player: &mut Player) -> Result<Vec<String>, BridgeError> {
    if let Some((asked, list)) = &player.story.party {
        if asked.elapsed() < PARTY_AGE {
            return Ok(list.clone());
        }
    }
    let mut out: Vec<String> = host(player)?.into_iter().collect();
    for c in COMPANIONS {
        if player.bridge.in_party(c)? && !player.bridge.is("IsDead", c)? {
            out.push(c.to_string());
        }
    }
    player.story.party = Some((Instant::now(), out.clone()));
    Ok(out)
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
        Done::GivenUp(name) => player.story.given_up.contains_key(name),
        Done::Unset(flag) => !(player.state.flags.contains(flag) || player.bridge.flag(flag, NULL_GUID)?),
        Done::Opened(door) => player.bridge.is("IsOpened", door)?,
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
        let Some(&when) = player.story.given_up.get(o.name) else { continue };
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

/// The target of a goal (a hunt's changes as it goes).
fn target(goal: &Goal) -> Option<&'static str> {
    match *goal {
        Goal::Use(t) | Goal::Talk(t) | Goal::Reach(t, _) | Goal::Attack(t) | Goal::Take(t) => Some(t),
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

/// Orders `who` towards the objective's goal (one order; the engine carries it out over the next moments).
pub fn order(player: &mut Player, who: &str, o: &Objective) -> Result<Step, BridgeError> {
    player.story.last_order = Some(Instant::now());
    match o.goal {
        Goal::Use(_) if matches!(o.done, Done::InParty(c) if player.bridge.distance(who, c)?.is_some_and(|d| d < REJOIN) && !player.bridge.is("IsInvisible", c)?) => {
            // A companion met before and left behind (in camp): asked to come along again. (One not met yet may
            // stand right here unseen, as Gale does inside his portal until the shrine is used: that one is no one
            // to ask.)
            let Done::InParty(c) = o.done else { return Ok(Step::Waited("no companion".into())) };
            if player.state.in_dialog() || player.story.dialog_seen.is_some_and(|t| t.elapsed() < Duration::from_secs(6)) {
                return Ok(Step::Waited("a dialog is running or just ended".into()));
            }
            if player.bridge.distance(who, c)?.unwrap_or(f64::MAX) > TALK_RANGE {
                travel::hop(player, who, c, o.name)?;
            } else {
                log_info!(LOG, "{}: asking {c} to come along again", o.name);
                player.bridge.talk(c, who)?;
            }
        }
        Goal::Use(item) => {
            // The character walks up to the item first, as a player's does (the engine's use reaches it from where the
            // character stands).
            if player.bridge.distance(who, item)?.unwrap_or(f64::MAX) > USE_RANGE {
                travel::hop(player, who, item, o.name)?;
            } else {
                log_info!(LOG, "{}: {who} uses {item}", o.name);
                if matches!(o.done, Done::LeftLevel(_)) || item.contains("Teleporter") {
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
            if d > TALK_RANGE {
                travel::hop(player, who, npc, o.name)?;
            } else if let Some(step) = ward(player, o)? {
                return Ok(step);
            } else {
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
            if player.bridge.distance(who, item)?.unwrap_or(f64::MAX) > USE_RANGE {
                player.story.sequence = Some((o.name, used, since));
                travel::hop(player, who, item, o.name)?;
            } else {
                log_info!(LOG, "{}: {who} uses {item} ({} of {})", o.name, used + 1, items.len());
                player.bridge.use_item(who, item, "bg3bot_use")?;
                player.story.sequence = Some((o.name, used + 1, Instant::now()));
            }
        }
        Goal::Take(item) => {
            // Where it is: lying in the world, or in something (a body, a chest), which is walked up to instead.
            let holder = player.bridge.query("GetInventoryOwner", &[serde_json::json!(item), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(serde_json::Value::as_str).map(str::to_string));
            let holder = holder.filter(|h| !h.is_empty() && !h.starts_with("NULL_"));
            match holder {
                Some(holder) if player.bridge.in_party(&holder)? => return Ok(Step::Waited(format!("{}: the party has it", o.name))),
                Some(holder) if player.bridge.distance(who, &holder)?.unwrap_or(f64::MAX) > TAKE_RANGE => {
                    travel::hop(player, who, &holder, o.name)?;
                }
                Some(holder) => {
                    log_info!(LOG, "{}: {who} takes {item} out of {holder}", o.name);
                    player.bridge.call("ToInventory", &[serde_json::json!(item), serde_json::json!(who), serde_json::json!(1), serde_json::json!(1), serde_json::json!(1)])?;
                }
                None if player.bridge.distance(who, item)?.unwrap_or(f64::MAX) > TAKE_RANGE => {
                    travel::hop(player, who, item, o.name)?;
                }
                None => {
                    log_info!(LOG, "{}: {who} picks up {item}", o.name);
                    player.bridge.call("Pickup", &[serde_json::json!(who), serde_json::json!(item), serde_json::json!("bg3bot_take"), serde_json::json!(1)])?;
                }
            }
        }
        Goal::Travel(place) => {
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
            player.story.given_up.insert(o.name, Instant::now());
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
    let mut asks: Vec<(&str, Vec<Value>)> = Vec::new();
    for c in COMPANIONS {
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
    for c in COMPANIONS {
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

/// Does the next thing the story needs.
pub fn step(player: &mut Player, screen: &Screen) -> Result<Step, BridgeError> {
    let Some((o, host)) = objective_now(player)? else {
        player.story.current = None;
        return Ok(Step::Waited("no objective in this level".into()));
    };
    if player.story.current.is_none_or(|(n, _)| n != o.name) {
        if player.story.current.is_some() && !o.unsaved {
            // An objective was done: keep it (quicksave), so that a fall later costs little.
            player.falls = 0;
            log_info!(LOG, "saving the game (quicksave)");
            player.save()?;
        }
        log_info!(LOG, "objective: {}", o.name);
        player.undone = 0;
        player.story.warded.clear();
        player.story.current = Some((o.name, Instant::now()));
        player.story.last_order = None;
        player.travel.forget_ways();
    }
    let since = player.story.current.map(|(_, t)| t.elapsed()).unwrap_or_default();
    if since > GIVE_UP && o.goal != Goal::Hunt {
        log_warning!(LOG, "giving up on {} after {} minutes", o.name, since.as_secs() / 60);
        player.story.given_up.insert(o.name, Instant::now());
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    }
    // The host walks on without a stop: the next walk is ordered as it nears the end of the one under way, and the
    // party is seen to (rests, loot, stragglers) now and then while it walks, not each time it arrives.
    let walk = travel::walking(player, &host)?;
    let towards_goal = target(&o.goal).or(player.story.hunt.prey()).is_some_and(|goal| goal == player.travel.towards());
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
        if travel::stuck(player) {
            log_warning!(LOG, "{}: no nearer the target for {} s", o.name, travel::STUCK.as_secs());
            player.travel.forget_ways();
            if waypoint::start(player, goal_target) {
                return Ok(Step::Acted("fast travel".into()));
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
    if !player.state.in_combat() && !player.state.in_dialog() {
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
        if let Some(step) = gear::step(player, &host)? {
            return Ok(step);
        }
    }
    let after_gear = began.elapsed();
    // (In camp everybody stands where they like: nobody is called.)
    if !player.state.in_camp(&host) && travel::regroup(player, &host)? {
        player.story.last_order = Some(Instant::now());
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
        assert_eq!(s.dialog_wishes(&GameState::default()).0, Vec::<&str>::new());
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
