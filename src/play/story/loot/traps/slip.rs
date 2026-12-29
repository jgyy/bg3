//! A disarming that fails: the trap goes off under the hand that slipped, as it does for a player (bg3.wiki, "Trap Disarm Toolkit"). The roll the bot asks the game for has no such end of its
//! own: the trap stayed as it was, and only the kit was lost, till 2026-12-29.

use std::time::{Duration, Instant};

use super::is_box;
use crate::bridge::BridgeError;
use crate::play::{Player, Step};

/// How long whoever failed to disarm a trap is given to set it off, in the game's time.
const SLIPS: Duration = Duration::from_secs(5);

/// Has `who`, whose roll against `trap` was lost, set it off: a trapped chest by opening it, any other by going onto it.
pub(super) fn sets_off(player: &mut Player, who: &str, trap: &str) -> Result<(), BridgeError> {
    if is_box(trap) {
        player.bridge.use_item(who, trap, "bg3bot_slip")?;
    } else if let Some(at) = player.bridge.position(trap)? {
        player.bridge.move_to(who, at, "Run", "bg3bot_slip")?;
        player.story.loot.traps.slipped = Some((trap.to_string(), Instant::now()));
    }
    Ok(())
}

/// Waits for the trap somebody goes onto to go off: the step meanwhile, None once it has, or where it does not.
pub(super) fn goes_off(player: &mut Player) -> Result<Option<Step>, BridgeError> {
    let Some((trap, since)) = player.story.loot.traps.slipped.take() else { return Ok(None) };
    if since.elapsed() >= SLIPS.div_f64(player.speed.max(1.0)) || !player.bridge.is("IsTrapArmed", &trap)? {
        return Ok(None);
    }
    player.story.loot.traps.slipped = Some((trap, since));
    Ok(Some(Step::Waited("a trap goes off".into())))
}
