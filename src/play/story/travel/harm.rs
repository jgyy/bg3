//! Harm that comes from the place, not from a fight: a statue's beams, a trap's gas. The spot is kept clear of until the
//! party is stronger (a statue struck again is kept clear of again; what blew itself up in striking is no harm any more)
//! and the party leaves: on foot, back the way it came, as a player walks out of a cloud; by the map only where no way
//! back is known, or where it is harmed again about the same place a moment later (it once stood picking a lock in the
//! beams of the Selûnite outpost's statues until all four were dead, and saved the game in them). (It used to leave by the
//! map at the first sting: out of a puff of spores in the Underdark it travelled to the Roadside Cliffs, a land away, and
//! the exploring of the Underdark it was at was taken for done from there.)

use std::time::{Duration, Instant};

use super::Walk;
use crate::bridge::osi::flat_distance;
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::story::waypoint;
use crate::play::{Player, Step};
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.harm");

/// How many blows out of a fight, within the time they are kept, are harm of the place.
const HITS: usize = 3;
/// What the journey away is made for.
const AWAY: &str = "away from harm";
/// How far back along its way the party walks out of a place that harms it, at the least, in metres.
const BACK: f64 = 10.0;
/// How near a place it was harmed at, and how soon after, the party harmed again is one that did not get out on foot.
const AGAIN: (f64, Duration) = (20.0, Duration::from_secs(40));

/// Leaves a place that harms the party: the step, or None while nothing does.
pub(in crate::play::story) fn flee(player: &mut Player, host: &str, level: &str) -> Result<Option<Step>, BridgeError> {
    // (What is about to harm it is put out of the way from afar first.)
    if let Some(step) = super::bursts::clear(player, host, level)? {
        return Ok(Some(step));
    }
    if player.state.in_combat() || player.state.in_dialog() || player.state.hurts() < HITS {
        return Ok(None);
    }
    // (Stood, where what the party is about ends the harm: fled from, the outpost's beams were never put out.)
    if player.story.current().is_some_and(|o| o.braves) {
        return Ok(None);
    }
    let Some(at) = player.bridge.position(host)? else { return Ok(None) };
    // (What struck has spent itself, an exploding mushroom, a trap gone off: the place harms no more, and is neither fled
    // from nor kept clear of. A mushroom that blew up by the rift into the kuo-toa's cove singed the four for a few points
    // each, and the mushroom's cap they cross the rift by, the one way in, was kept clear of as a deadly place.)
    let by = player.state.hurt_by();
    let mut spent = !by.is_empty();
    for what in &by {
        spent &= player.bridge.is("IsDestroyed", what)?;
    }
    if spent {
        log_info!(LOG, "the party was struck out of a fight about [{:.0}, {:.0}, {:.0}] by what is no more ({}): on with it", at[0], at[1], at[2], by.into_iter().collect::<Vec<_>>().join(", "));
        player.state.forget_hurts();
        return Ok(None);
    }
    log_warning!(LOG, "the party is harmed out of a fight about [{:.0}, {:.0}, {:.0}]: the place is kept clear of, and left", at[0], at[1], at[2]);
    let strength = player.bridge.level(host)?.unwrap_or(1);
    player.story.hunt.fell_at(at, strength, level);
    // (No way goes through the place for a while: a way that led past it was walked, and fled from, three times in a quarter of an hour.)
    let again = player.story.harmed.iter().any(|(spot, since)| flat_distance(*spot, at) <= AGAIN.0 && since.elapsed() < AGAIN.1);
    player.story.harmed.retain(|(spot, _)| flat_distance(*spot, at) > 6.0);
    player.story.harmed.push((at, Instant::now()));
    player.story.explore.skip_current(level);
    player.state.forget_hurts();
    // (Back the way it came, to the last spot of its walk well clear of here.)
    let back = player.travel.visited.iter().rev().find(|spot| flat_distance(**spot, at) >= BACK).copied();
    player.travel.walk = None;
    player.travel.forget_ways();
    if let Some(to) = back.filter(|_| !again) {
        if super::walk_to(player, host, to, "bg3bot_walk")? {
            log_info!(LOG, "the party walks back out of it, to [{:.0}, {:.0}, {:.0}]", to[0], to[1], to[2]);
            player.travel.walk = Some(Walk { to, last: at, moved: Instant::now(), looked: Instant::now(), leap: false, ordered: Instant::now() });
            return Ok(Some(Step::Acted("walking back out of a place that harms the party".into())));
        }
    }
    Ok(waypoint::start(player, AWAY).then(|| Step::Acted("fast travel away from harm".into())))
}
