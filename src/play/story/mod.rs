//! The walkthrough: what the story needs next, and how to get there.
//!
//! The objectives are in [`walkthrough`]; the walking is [`travel`]'s. The player pursues the first objective of the level it is in that is
//! not done: it orders the host to use the item (the engine walks there first), or walks up to the character and asks
//! them to talk, and re-orders now and then until the objective is done. Dialogs and fights on the way are handled by
//! the player's other parts. A host that has not moved for a long while is moved next to the target (the walk could
//! not get there), and an objective pursued for far too long is given up.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

pub mod hunt;
pub mod travel;
pub mod upkeep;
pub mod walkthrough;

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

/// How long an order is given before it is given again (a hop takes a few seconds at a run).
const REORDER: Duration = Duration::from_secs(8);
/// How long an objective may be pursued before it is given up.
const GIVE_UP: Duration = Duration::from_secs(1800);
/// How close the host walks to a character before asking them to talk (a caged or perched character is a few
/// metres off the ground).
const TALK_RANGE: f64 = 6.5;

/// The null GUID (the owner of global flags).
const NULL_GUID: &str = "NULL_00000000-0000-0000-0000-000000000000";
/// How close the character must be to use an item.
const USE_RANGE: f64 = 12.0;

/// Ranged cantrips that can hit an object out of reach, best first.
const RANGED_CANTRIPS: [&str; 4] = ["Projectile_FireBolt", "Projectile_RayOfFrost", "Projectile_EldritchBlast", "Target_SacredFlame"];

/// Answers no objective wants: they start a fight or end a conversation that may matter.
const ALWAYS_AVOID: &[&str] = &["[attack]", "attack them", "kill"];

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
    /// objectives given up
    given_up: BTreeSet<&'static str>,
    /// the host character (GUID), once known
    host: Option<String>,
    /// when a dialog was last seen running (a companion joins a moment after their dialog ends)
    pub dialog_seen: Option<Instant>,
    /// the party's upkeep (levels, rests)
    pub upkeep: upkeep::Upkeep,
    /// the hunt for experience
    pub hunt: hunt::Hunt,
}

impl Story {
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
        let prefer = match self.current() {
            Some(o) => {
                avoid.extend_from_slice(o.avoid);
                o.prefer.to_vec()
            }
            None => Vec::new(),
        };
        (prefer, avoid)
    }
}

/// The host character, asked of the game once.
pub fn host(player: &mut Player) -> Result<Option<String>, BridgeError> {
    if player.story.host.is_none() {
        player.story.host = player.bridge.host_character()?;
    }
    Ok(player.story.host.clone())
}

/// The companions the walkthrough recruits.
pub const COMPANIONS: [&str; 3] = [walkthrough::SHADOWHEART, walkthrough::LAEZEL, walkthrough::GALE];

/// The party: the host and the companions in it.
pub fn party(player: &mut Player) -> Result<Vec<String>, BridgeError> {
    let mut out: Vec<String> = host(player)?.into_iter().collect();
    for c in COMPANIONS {
        if player.bridge.in_party(c)? {
            out.push(c.to_string());
        }
    }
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
fn holds(player: &Player, host: &str, level: &str, done: &Done) -> Result<bool, BridgeError> {
    Ok(match *done {
        Done::LeftLevel(l) => level != l,
        Done::InParty(c) => player.bridge.in_party(c)?,
        Done::Step(q, s) => player.state.has_step(q, s) || player.bridge.quest_step(host, q, s)?,
        Done::Near(obj, r) => player.bridge.distance(host, obj)?.is_some_and(|d| d <= r),
        Done::Destroyed(obj) => player.bridge.is("IsDestroyed", obj)?,
        Done::Either(a, b) => holds(player, host, level, a)? || holds(player, host, level, b)?,
        Done::Flag(flag) => player.state.flags.contains(flag) || player.bridge.flag(flag, NULL_GUID)?,
        Done::Level(n) => player.bridge.level(host)?.is_some_and(|l| l >= n),
    })
}

/// Whether an objective is done.
fn done(player: &Player, host: &str, level: &str, o: &Objective) -> Result<bool, BridgeError> {
    holds(player, host, level, &o.done)
}

/// The first objective of the current level not done (nor given up).
pub fn objective_now(player: &mut Player) -> Result<Option<(&'static Objective, String)>, BridgeError> {
    let Some(host) = host(player)? else { return Ok(None) };
    let Some(level) = level(player, &host)? else { return Ok(None) };
    for o in MAIN_LINE.iter().filter(|o| o.level == level && !player.story.given_up.contains(o.name)) {
        if !done(player, &host, &level, o)? {
            return Ok(Some((o, host)));
        }
    }
    Ok(None)
}

/// The target of a goal (a hunt's changes as it goes).
fn target(goal: &Goal) -> Option<&'static str> {
    match *goal {
        Goal::Use(t) | Goal::Talk(t) | Goal::Reach(t, _) | Goal::Attack(t) => Some(t),
        Goal::Hunt => None,
    }
}

/// Orders `who` towards the objective's goal (one order; the engine carries it out over the next moments).
pub fn order(player: &mut Player, who: &str, o: &Objective) -> Result<Step, BridgeError> {
    player.story.last_order = Some(Instant::now());
    match o.goal {
        Goal::Use(item) => {
            if player.bridge.distance(who, item)?.unwrap_or(f64::MAX) > USE_RANGE {
                travel::hop(player, who, item, o.name)?;
            } else {
                log_info!(LOG, "{}: {who} uses {item}", o.name);
                if matches!(o.done, Done::LeftLevel(_)) {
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
            } else {
                log_info!(LOG, "{}: talking to {npc}", o.name);
                player.bridge.talk(npc, who)?;
            }
        }
        Goal::Reach(obj, _) => {
            travel::hop(player, who, obj, o.name)?;
        }
        Goal::Hunt => {
            if let Some(step) = hunt::order(player, who, o.name)? {
                return Ok(step);
            }
            log_info!(LOG, "{}: no prey left that the party can take on: moving on", o.name);
            player.story.given_up.insert(o.name);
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

/// Does the next thing the story needs.
pub fn step(player: &mut Player, screen: &Screen) -> Result<Step, BridgeError> {
    let Some((o, host)) = objective_now(player)? else {
        player.story.current = None;
        return Ok(Step::Waited("no objective in this level".into()));
    };
    if player.story.current.is_none_or(|(n, _)| n != o.name) {
        if player.story.current.is_some() {
            // An objective was done: keep it (quicksave), so that a fall later costs little.
            player.falls = 0;
            log_info!(LOG, "saving the game (quicksave)");
            player.bridge.input(&serde_json::json!([{ "key": "f5" }]))?;
        }
        log_info!(LOG, "objective: {}", o.name);
        player.story.current = Some((o.name, Instant::now()));
        player.story.last_order = None;
        player.travel.last_move = None;
    }
    let since = player.story.current.map(|(_, t)| t.elapsed()).unwrap_or_default();
    if since > GIVE_UP && o.goal != Goal::Hunt {
        log_warning!(LOG, "giving up on {} after {} minutes", o.name, since.as_secs() / 60);
        player.story.given_up.insert(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    }
    if let Some(goal_target) = target(&o.goal) {
        let far = player.bridge.distance(&host, goal_target)?.is_none_or(|d| d > 8.0);
        if far && travel::stuck(player, &host)? {
            if let Some(to) = player.bridge.position(goal_target)? {
                log_warning!(LOG, "{}: the host has not moved for {} s: placing it next to the target", o.name, travel::STUCK.as_secs());
                let at = player.bridge.valid_position([to[0] + 1.5, to[1], to[2] + 1.5], 4.0, &host)?.unwrap_or(to);
                player.bridge.teleport(&host, at)?;
                player.travel.last_move = None;
                return Ok(Step::Acted("moved the host next to the target".into()));
            }
        }
    }
    if player.story.last_order.is_some_and(|t| t.elapsed() < REORDER) {
        return Ok(Step::Waited(format!("{} under way", o.name)));
    }
    if let Some(step) = upkeep::step(player, screen, &host)? {
        return Ok(step);
    }
    if travel::regroup(player, &host)? {
        player.story.last_order = Some(Instant::now());
        return Ok(Step::Acted("called the party together".into()));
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
        assert_eq!(target(&Goal::Talk("S_x")), Some("S_x"));
        assert_eq!(target(&Goal::Hunt), None);
    }
}
