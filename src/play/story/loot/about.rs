//! What stands and lies about a level to be had still, for the exploring to walk to in the order of its tour ([`crate::play::story::explore`]), not
//! after it on a second round of the land.

use std::time::Instant;

use super::{caches, forage, guarded, lock, loose, LOG, ROUND_ABOUT};
use crate::bridge::osi::Pos;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{story, Player, Step};

/// What is to be had.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Had {
    /// a container to empty
    Cache,
    /// a thing lying loose
    Loose,
}

/// What of the level is to be had still, with where each stands: the containers not emptied yet (those locked only where the host can pick them) and the
/// things worth picking up.
pub(crate) fn to_be_had(player: &mut Player, host: &str) -> Result<Vec<(Had, String, Pos)>, BridgeError> {
    let containers = caches(player)?;
    let picks = lock::equipped(player, host)?;
    let lying = loose::things(player)?;
    let loot = &player.story.loot;
    let open = |n: &String| !loot.emptied.contains(n) && !loot.traps.bites(n) && (picks || !loot.locked.contains(n)) && !loot.is_put_off(n);
    let containers = containers.into_iter().filter(|(n, _)| open(n)).map(|(n, at)| (Had::Cache, n, at));
    let lying = lying.into_iter().filter(|(n, _, _)| !loot.loose.done(n) && !loot.is_put_off(n)).map(|(n, at, _)| (Had::Loose, n, at));
    Ok(containers.chain(lying).collect())
}

/// Goes after `thing`, at `at`, from now on (the looting walks there and takes it): whether it does. Where the way there leads nowhere back it is left for good, and
/// for a while where somebody stands by it. (A dozen things about the chapel's bandits were left for good eight seconds before the bandits were dead, 2026-12-23.)
pub(crate) fn go_after(player: &mut Player, host: &str, kind: Had, thing: &str, at: Pos) -> Result<bool, BridgeError> {
    let Some(from) = player.bridge.position(host)? else { return Ok(false) };
    if guarded(player, host, thing)? {
        player.story.loot.put_off(thing);
        return Ok(false);
    }
    let left = story::chart::comes_back(player, host, from, at)? == Some(false);
    let locked = kind == Had::Cache && player.story.loot.locked.iter().any(|l| l == thing) && player.bridge.is("IsLocked", thing)?;
    if locked {
        if let Some(why) = lock::forbidden_hidden(player, thing, thing)? {
            log_info!(LOG, "leaving {thing}, locked: {why}");
            player.story.loot.put_off(thing);
            return Ok(false);
        }
    }
    let loot = &mut player.story.loot;
    match kind {
        Had::Cache if left => loot.emptied.push(thing.to_string()),
        Had::Loose if left => loot.loose.leave(thing),
        Had::Cache => (loot.foraging, loot.nearest) = (Some((thing.to_string(), Instant::now())), None),
        Had::Loose => loot.loose.make_for(thing),
    }
    Ok(!left)
}

/// Goes on after what is being gone after ([`go_after`]), to its end: the step, or None where nothing is. (Seen to by the exploring itself: what it had chosen was
/// left to whoever else had a turn, and two who choose pull the party two ways.)
pub(crate) fn follow(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.story.loot.foraging.is_none() && player.story.loot.loose.under_way() {
        if let Some(step) = loose::pick(player, host, loose::Reach::Afield, 0.0, false)? {
            return Ok(Some(step));
        }
    }
    if player.story.loot.foraging.is_some() {
        return forage(player, host, ROUND_ABOUT, false);
    }
    Ok(None)
}
