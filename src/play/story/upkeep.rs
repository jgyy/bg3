//! Keeping the party fit: the levels it earned, and rest when it is hurt or out of spells.
//!
//! Levels are taken with `RequestAutoLevel` (the engine checks the experience and takes each level's default choices,
//! as the level-up screen's defaults would). Out of fights and dialogs, a party member below half their hit points
//! calls for a rest: a short rest while the game allows one (two between long rests), else a long rest; casters out of
//! spell slots call for a long rest too. Rests are asked for as the HUD's Rest menu does (its items), and the game's
//! question ("Do you want to end the day?") is confirmed by the menus, since the bot asked (see
//! [`crate::play::Player::asked`]). A long rest takes the party to camp and plays the night's scenes (dialogs, answered
//! as any other); the party wakes in camp and leaves it by the same menu's camp item.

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
/// How long after asking to leave camp it is not asked again (the party is moved out over a few seconds).
const LEAVE_EVERY: Duration = Duration::from_secs(20);
/// The companions whose spells the fights lean on.
const CASTERS: [&str; 2] = [GALE, SHADOWHEART];

/// What the upkeep remembers.
#[derive(Debug, Clone, Default)]
pub struct Upkeep {
    /// when the party was last offered its levels
    last_level_up: Option<Instant>,
    /// when a rest was last asked for
    last_rest: Option<Instant>,
    /// when leaving camp was last asked for
    last_leave: Option<Instant>,
}

/// A kind of rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rest {
    /// a short rest (half the hit points back, some abilities)
    Short,
    /// a long rest (everything back; it ends the day, in camp)
    Long,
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
            if max > 0 && (hp as f64) < HURT * max as f64 && hurt.is_none() {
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
    if player.state.in_combat() || player.state.in_dialog() {
        return Ok(None);
    }
    level_up(player)?;
    if player.state.in_camp(host) {
        if player.story.upkeep.last_leave.is_some_and(|t| t.elapsed() < LEAVE_EVERY) {
            return Ok(Some(Step::Waited("leaving camp".into())));
        }
        player.story.upkeep.last_leave = Some(Instant::now());
        if click(player, screen, "GoToCampItem")? {
            log_info!(LOG, "the party rested: leaving camp");
            return Ok(Some(Step::Acted("left camp".into())));
        }
        return Ok(None);
    }
    if player.story.upkeep.last_rest.is_some_and(|t| t.elapsed() < REST_EVERY) {
        return Ok(None);
    }
    let Some(rest) = rest_needed(player, host)? else { return Ok(None) };
    player.story.upkeep.last_rest = Some(Instant::now());
    player.asked = Some(Instant::now());
    let item = match rest {
        Rest::Short => "ShortRestItem",
        Rest::Long => "LongRestItem",
    };
    if click(player, screen, item)? {
        return Ok(Some(Step::Acted(format!("asked for a {} rest", if rest == Rest::Short { "short" } else { "long" }))));
    }
    Ok(None)
}
