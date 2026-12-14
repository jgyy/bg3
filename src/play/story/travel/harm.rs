//! Harm that comes from the place, not from a fight: a statue's beams, a trap's gas, exploding mushrooms. The spot is kept
//! clear of until the party is stronger (a one-off blast is over by then; a statue struck again is kept clear of again)
//! and the party leaves by the map (it once stood picking a lock in the beams of the Selûnite outpost's statues until all
//! four were dead, and saved the game in them).

use crate::bridge::osi::flat_distance;
use crate::bridge::BridgeError;
use crate::log_warning;
use crate::logging::Logger;
use crate::play::story::waypoint;
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.harm");

/// How many blows out of a fight, within the time they are kept, are harm of the place.
const HITS: usize = 3;
/// What the journey away is made for.
const AWAY: &str = "away from harm";

/// Leaves a place that harms the party: the step, or None while nothing does.
pub(in crate::play::story) fn flee(player: &mut Player, host: &str, level: &str) -> Result<Option<Step>, BridgeError> {
    if player.state.in_combat() || player.state.in_dialog() || player.state.hurts() < HITS {
        return Ok(None);
    }
    // (Stood, where what the party is about ends the harm: fled from, the outpost's beams were never put out.)
    if player.story.current().is_some_and(|o| o.braves) {
        return Ok(None);
    }
    let Some(at) = player.bridge.position(host)? else { return Ok(None) };
    log_warning!(LOG, "the party is harmed out of a fight about [{:.0}, {:.0}, {:.0}]: the place is kept clear of, and left", at[0], at[1], at[2]);
    let strength = player.bridge.level(host)?.unwrap_or(1);
    player.story.hunt.fell_at(at, strength, level);
    // (No way goes through the place for a while: a way that led past it was walked, and fled from, three times in a quarter of an hour.)
    player.story.harmed.retain(|(spot, _)| flat_distance(*spot, at) > 6.0);
    player.story.harmed.push((at, std::time::Instant::now()));
    player.story.explore.skip_current(level);
    player.state.forget_hurts();
    player.travel.walk = None;
    player.travel.forget_ways();
    Ok(waypoint::start(player, AWAY).then(|| Step::Acted("fast travel away from harm".into())))
}
