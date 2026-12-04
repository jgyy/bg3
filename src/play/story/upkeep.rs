//! Keeping the party fit: the levels it earned, and rest when it is hurt or out of spells.
//!
//! Levels are taken with `RequestAutoLevel` (the engine checks the experience and takes each level's default choices,
//! as the level-up screen's defaults would). Out of fights and dialogs, a party member below half their hit points
//! calls for a rest: a short rest while the game allows one (two between long rests), else a long rest; casters out of
//! spell slots call for a long rest too. Rests are asked for as the HUD's Rest menu does (its items), and the game's
//! question ("Do you want to end the day?") is confirmed by the menus, since the bot asked (see
//! [`crate::play::Player::asked`]). A long rest takes the party to camp and plays the night's scenes (dialogs, answered
//! as any other); a rest asked for in camp goes by the camp's supplies screen and its night (whoever wishes to speak
//! is talked to, then the day is ended); the party wakes in camp and leaves it by the same menu's camp item.

use std::time::{Duration, Instant};

use serde_json::json;

use super::walkthrough::{GALE, SHADOWHEART};
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.upkeep");

/// How often the party is offered the levels it earned.
const LEVEL_EVERY: Duration = Duration::from_secs(60);
/// Below this share of their hit points, a party member calls for a rest.
const HURT: f64 = 0.5;
/// How long after asking for a rest it is not asked again (the rest takes a while to start).
const REST_EVERY: Duration = Duration::from_secs(90);
/// How long a long rest asked for may take before the bot stops waiting for it (camp, the night's scenes, the rest).
const REST_TIMEOUT: Duration = Duration::from_secs(300);
/// How long after asking to leave camp it is not asked again (the party is moved out over a few seconds).
const LEAVE_EVERY: Duration = Duration::from_secs(20);
/// The companions whose spells the fights lean on.
const CASTERS: [&str; 2] = [GALE, SHADOWHEART];
/// The flag the camp sets for its night (talks around the fire, then sleep).
const NIGHT: &str = "GLO_CAMP_State_NightMode_fb53edc2-9a89-4ad2-af83-20b5fe425cdd";
/// Withers, who comes to camp with words for the party.
const WITHERS: &str = "S_GLO_JergalAvatar_0133f2ad-e121-4590-b5f0-a79413919805";
/// Answers that ask Withers to raise the fallen.
const RAISE: &[&str] = &["resurrect", "raise", "revive", "bring back", "fallen"];

/// How far around the host the camp's people are.
const CAMP: f64 = 40.0;
/// How long the bot leaves the camp's night between two of its doings (a talk takes a moment to start).
const NIGHT_PACE: Duration = Duration::from_secs(6);

/// How long a helper is given to reach a downed party member and help them up before being asked again.
const HELP_EVERY: Duration = Duration::from_secs(6);
/// How near a downed party member the helper walks before helping (Help is a touch).
const HELP_REACH: f64 = 3.0;

/// What the upkeep remembers.
#[derive(Debug, Clone, Default)]
pub struct Upkeep {
    /// when the party was last offered its levels
    last_level_up: Option<Instant>,
    /// when a rest was last asked for
    last_rest: Option<Instant>,
    /// when leaving camp was last asked for
    last_leave: Option<Instant>,
    /// whether the rest last asked for was a long one
    long: bool,
    /// how many long rests had ended when the last was asked for
    rests_ended: i64,
    /// those talked to this night
    talked: Vec<String>,
    /// when the bot last did something in the camp's night
    last_night: Option<Instant>,
    /// when the bot last did something to raise a fallen companion
    last_raise: Option<Instant>,
    /// when a downed party member was last helped up
    last_help: Option<Instant>,
    /// whether someone was helped up since the last save (the save waits until all are up)
    helped: bool,
}

impl Upkeep {
    /// Forgets what was under way (a game loaded: a rest asked for, a night's talks, a raising are gone with it).
    pub fn loaded(&mut self) {
        *self = Upkeep { last_level_up: self.last_level_up, ..Upkeep::default() };
    }
}

/// A kind of rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rest {
    /// a short rest (half the hit points back, some abilities)
    Short,
    /// a long rest (everything back; it ends the day, in camp)
    Long,
}

/// Helps a downed party member up, as a player does out of a fight (a living member walks over and uses Help); once
/// nobody is down, the game is saved if a fight's save waited for it. The step, or None when nobody is down.
fn help_up(player: &mut Player) -> Result<Option<Step>, BridgeError> {
    let mut down = None;
    let mut helper = None;
    for member in super::party(player)? {
        match player.bridge.hitpoints(&member)? {
            Some(0) if down.is_none() => down = Some(member),
            Some(hp) if hp > 0 && helper.is_none() => helper = Some(member),
            _ => {}
        }
    }
    let Some(down) = down else {
        if std::mem::take(&mut player.story.upkeep.helped) {
            log_info!(LOG, "everybody is up: saving the game (quicksave)");
            player.save()?;
        }
        return Ok(None);
    };
    let Some(helper) = helper else { return Ok(None) };
    if player.story.upkeep.last_help.is_some_and(|t| t.elapsed() < HELP_EVERY) {
        return Ok(Some(Step::Waited(format!("{helper} helps {down} up"))));
    }
    player.story.upkeep.last_help = Some(Instant::now());
    player.story.upkeep.helped = true;
    if player.bridge.distance(&helper, &down)?.is_some_and(|d| d > HELP_REACH) {
        log_info!(LOG, "{helper} goes over to {down}, who is down");
        super::travel::join(player, &helper, &down)?;
        return Ok(Some(Step::Acted("went over to a downed ally".into())));
    }
    log_info!(LOG, "{helper} helps {down} up");
    player.bridge.call("UseSpell", &[json!(helper), json!("Target_Help"), json!(down), json!(down), json!(0)])?;
    Ok(Some(Step::Acted("helped a downed ally up".into())))
}

/// Levels up every party member who has earned it.
fn level_up(player: &mut Player) -> Result<(), BridgeError> {
    if player.story.upkeep.last_level_up.is_some_and(|t| t.elapsed() < LEVEL_EVERY) {
        return Ok(());
    }
    player.story.upkeep.last_level_up = Some(Instant::now());
    for member in super::party(player)? {
        let before = player.bridge.level(&member)?;
        player.bridge.call("RequestAutoLevel", &[json!(member)])?;
        let after = player.bridge.level(&member)?;
        if before != after {
            log_info!(LOG, "{member} levelled up: {after:?}");
            if !player.story.hunt.too_strong.is_empty() {
                // Stronger now: the enemies the party fell to are worth another try.
                log_info!(LOG, "the party is stronger: the enemies it fell to may be fought again");
                player.story.hunt.too_strong.clear();
            }
        }
    }
    Ok(())
}

/// The rest the party needs now, if any.
fn rest_needed(player: &mut Player, host: &str) -> Result<Option<Rest>, BridgeError> {
    let mut hurt = None;
    let mut slots = 0.0;
    let mut casters = 0;
    for member in super::party(player)? {
        if let (Some(hp), Some(max)) = (player.bridge.hitpoints(&member)?, player.bridge.max_hitpoints(&member)?) {
            // (The dead need raising, not rest: a rest does not bring them back.)
            if max > 0 && hp > 0 && (hp as f64) < HURT * max as f64 && hurt.is_none() {
                hurt = Some(format!("{member} is at {hp}/{max} hit points"));
            }
        }
        if CASTERS.iter().any(|c| crate::bridge::osi::same(c, &member)) {
            casters += 1;
            slots += player.bridge.resource(&member, "SpellSlot", 1)?.unwrap_or(0.0);
        }
    }
    if let Some(why) = hurt {
        let short = player.state.short_rest.contains(crate::bridge::osi::guid(host));
        log_info!(LOG, "{why}: {} rest", if short { "short" } else { "long" });
        return Ok(Some(if short { Rest::Short } else { Rest::Long }));
    }
    if casters > 0 && slots < 1.0 {
        log_info!(LOG, "the casters are out of spell slots: long rest");
        return Ok(Some(Rest::Long));
    }
    Ok(None)
}

/// The camp's night: nobody may sleep while someone in camp wishes to speak, so whoever may (Withers, then the
/// companions) is talked to once, then the day is ended as the HUD's End Day does (`EndTheDayRequested`); the step,
/// or None when it is not night in camp.
fn night(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if !player.state.flags.contains(NIGHT) || !player.state.in_camp(host) {
        // (The camp's night lasts while the party is away; it is seen to when the party is back in camp.)
        player.story.upkeep.talked.clear();
        return Ok(None);
    }
    if player.story.upkeep.last_night.is_some_and(|t| t.elapsed() < NIGHT_PACE) || player.story.dialog_seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
        return Ok(Some(Step::Waited("the camp's night".into())));
    }
    player.story.upkeep.last_night = Some(Instant::now());
    // Whoever wishes to speak (a visitor: Withers, Raphael ...; a companion) is someone of the story, near the fire:
    // visitors first.
    let party = super::party(player)?;
    let mut campers: Vec<String> = player.bridge.characters_around(host, CAMP)?.into_iter().filter(|c| c.starts_with("S_") && !party.iter().any(|m| crate::bridge::osi::same(m, c))).collect();
    campers.push(WITHERS.to_string());
    campers.extend(party.into_iter().filter(|m| !crate::bridge::osi::same(m, host)));
    campers.dedup();
    for who in campers {
        if player.story.upkeep.talked.contains(&who) || !player.bridge.distance(host, &who)?.is_some_and(|d| d < CAMP) || player.bridge.is("IsDead", &who)? {
            continue;
        }
        log_info!(LOG, "the camp's night: talking to {who}");
        player.story.upkeep.talked.push(who.clone());
        player.bridge.talk(&who, host)?;
        return Ok(Some(Step::Acted(format!("talked to {who} in camp"))));
    }
    log_info!(LOG, "the camp's night: ending the day");
    player.story.upkeep.talked.clear();
    player.bridge.raise("EndTheDayRequested", &[json!(host)])?;
    Ok(Some(Step::Acted("ended the day".into())))
}

/// A companion who fell for good (dead, not down) is raised by Withers in camp (for gold): the party goes to camp
/// and he is asked; the step, or None when no companion is dead.
fn raise_the_fallen(player: &mut Player, screen: &Screen, host: &str, in_camp: bool) -> Result<Option<Step>, BridgeError> {
    let mut fallen = Vec::new();
    for c in super::COMPANIONS {
        if player.bridge.in_party(c)? && player.bridge.is("IsDead", c)? {
            fallen.push(c);
        }
    }
    let gold = player.bridge.query("PartyGetGold", &[json!(host), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(serde_json::Value::as_i64)).unwrap_or(0);
    if fallen.is_empty() || gold < 200 * fallen.len() as i64 {
        // (Without the gold, Withers can raise nobody: the player loads an older save instead.)
        player.story.errand = None;
        return Ok(None);
    }
    if player.story.upkeep.last_raise.is_some_and(|t| t.elapsed() < NIGHT_PACE * 2) {
        return Ok(Some(Step::Waited("raising the fallen".into())));
    }
    player.story.upkeep.last_raise = Some(Instant::now());
    if !in_camp {
        log_info!(LOG, "{fallen:?} fell for good: to camp, where Withers raises the dead");
        player.asked = Some(Instant::now());
        click(player, screen, "GoToCampItem")?;
        return Ok(Some(Step::Acted("went to camp to raise the fallen".into())));
    }
    if player.bridge.distance(host, WITHERS)?.is_some_and(|d| d < CAMP) {
        log_info!(LOG, "asking Withers to raise {fallen:?}");
        player.story.errand = Some(RAISE);
        player.asked = Some(Instant::now());
        player.bridge.talk(WITHERS, host)?;
        return Ok(Some(Step::Acted("asked Withers to raise the fallen".into())));
    }
    Ok(None)
}

/// Clicks a menu item of the HUD by name; whether it was there.
fn click(player: &mut Player, screen: &Screen, name: &str) -> Result<bool, BridgeError> {
    let Some(id) = screen.named(name).map(|n| n.id) else { return Ok(false) };
    player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
    Ok(true)
}

/// Keeps the party fit (levels, rests, the way out of camp); the step, or None when nothing is needed now.
pub fn step(player: &mut Player, screen: &Screen, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.state.resting {
        return Ok(Some(Step::Waited("the party rests".into())));
    }
    if !player.state.in_dialog() {
        if let Some(step) = night(player, host)? {
            return Ok(Some(step));
        }
    }
    let u = &player.story.upkeep;
    if u.long && u.last_rest.is_some_and(|t| t.elapsed() < REST_TIMEOUT) && player.state.rests_ended == u.rests_ended {
        // A long rest asked for takes the party to camp, then the night's scenes, then the rest itself: no other
        // order (and no leaving camp) until it ends, or it would be called off.
        return Ok(Some(Step::Waited("the long rest is under way".into())));
    }
    if player.state.in_combat() || player.state.in_dialog() {
        return Ok(None);
    }
    if let Some(step) = help_up(player)? {
        return Ok(Some(step));
    }
    level_up(player)?;
    let in_camp = player.state.in_camp(host);
    if let Some(step) = raise_the_fallen(player, screen, host, in_camp)? {
        return Ok(Some(step));
    }
    let rest = if player.story.upkeep.last_rest.is_some_and(|t| t.elapsed() < REST_EVERY) { None } else { rest_needed(player, host)? };
    if let Some(rest) = rest {
        // In camp, a long rest whatever the need (the camp is where the day ends).
        let rest = if in_camp { Rest::Long } else { rest };
        player.story.upkeep.last_rest = Some(Instant::now());
        player.story.upkeep.long = rest == Rest::Long;
        player.story.upkeep.rests_ended = player.state.rests_ended;
        player.asked = Some(Instant::now());
        let item = match rest {
            Rest::Short => "ShortRestItem",
            Rest::Long => "LongRestItem",
        };
        if click(player, screen, item)? {
            return Ok(Some(Step::Acted(format!("asked for a {} rest", if rest == Rest::Short { "short" } else { "long" }))));
        }
        return Ok(None);
    }
    if in_camp {
        // A companion waiting in camp (left behind) is asked along again before the camp is left (the walkthrough's
        // recruiting objective does the asking).
        for c in super::COMPANIONS {
            if !player.bridge.in_party(c)? && player.bridge.distance(host, c)?.is_some_and(|d| d < CAMP) {
                return Ok(None);
            }
        }
        if player.story.upkeep.last_leave.is_some_and(|t| t.elapsed() < LEAVE_EVERY) {
            return Ok(Some(Step::Waited("leaving camp".into())));
        }
        player.story.upkeep.last_leave = Some(Instant::now());
        if click(player, screen, "GoToCampItem")? {
            log_info!(LOG, "the party rested: leaving camp");
            return Ok(Some(Step::Acted("left camp".into())));
        }
    }
    Ok(None)
}
