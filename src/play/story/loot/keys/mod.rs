//! The keys of the locks: used where the party holds one, and fetched where one lies near a lock no thief is sure of.
//!
//! A locked thing and the item that opens it carry the same word in the level's data (`map::objects`), so what opens a lock need not be looked up in a guide, and
//! where it is the game tells: in somebody's pack, in a chest, on a body, or lying about. Of the Lower City's keys some seventy are carried by the living, who are
//! let be; the rest are there to be taken. (Six sets of tools broke on a door of 30, 2026-12-25; the user: "go online search for ALL KEYS to all locks".)

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde_json::json;

use super::{jars, lock};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::story::{self, chart, travel};
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.keys");

/// From which difficulty on a lock's key is fetched before the lock is tried, in what the roll has to come to: under it a set of tools is spent sooner.
const HARD: i64 = 20;
/// How far the host walks for a key, in metres of the way there.
const WALK: f64 = 60.0;
/// How long the walk to a key and the taking of it are given.
const PATIENCE: Duration = Duration::from_secs(45);
/// How soon a lock's keys are asked about again.
const AGAIN: Duration = Duration::from_secs(20);
/// How near the host stands to what a key is taken out of: as near as it gets, and as far as it may be.
const REACH: (f64, f64) = (1.5, 3.5);
/// How much higher than who stands before it a door's own place may lie, in metres: a gate is placed by its lintel.
const TALL: f64 = 7.0;
/// What the errand is called in the log.
const NAME: &str = "a lock's key";

/// A key gone for.
#[derive(Debug, Clone)]
struct Errand {
    /// the key
    key: String,
    /// the lock it opens
    lock: String,
    /// since when
    since: Instant,
}

/// What the fetching of keys remembers.
#[derive(Debug, Clone, Default)]
pub struct Keys {
    /// the key gone for now
    errand: Option<Errand>,
    /// the keys left where they are: no way to them, or not to be taken
    left: BTreeSet<String>,
    /// the lock whose keys were asked about last, and when
    asked: Option<(String, Instant)>,
}

/// How far `who` stands from the lock of `what`: over the ground alone where the thing's own place is up above it. (The gate to the Chamber of Loss has its
/// place six metres up: Minsc, at its foot, "did not come to the lock", and the host with the poorest hand picked at it, 2026-12-25.)
pub(super) fn from_lock(player: &Player, who: &str, what: &str) -> Result<Option<f64>, BridgeError> {
    let asked = player.bridge.distance(who, what)?;
    let (Some(from), Some(at)) = (player.bridge.position(who)?, player.bridge.position(what)?) else { return Ok(asked) };
    Ok(asked.map(|d| d.min(past_lintel(from, at).unwrap_or(d))))
}

/// How far `from` is from a thing placed at `at` over the ground, where that lies above it by no more than a gate's height.
fn past_lintel(from: Pos, at: Pos) -> Option<f64> {
    (0.0..=TALL).contains(&(at[1] - from[1])).then(|| flat_distance(from, at))
}

/// Has the lock of `what`, which `who` stands before, opened with its key where one of the party holds it, or its key gone for where it lies near and the lock
/// is a hard one. Whether the lock is to wait for either.
pub(super) fn first(player: &mut Player, who: &str, what: &str) -> Result<bool, BridgeError> {
    if player.story.loot.keys.asked.as_ref().is_some_and(|(lock, at)| lock == what && at.elapsed() < AGAIN) {
        return Ok(player.story.loot.keys.errand.is_some());
    }
    player.story.loot.keys.asked = Some((what.to_string(), Instant::now()));
    let keys = chart::keys_to(player, what);
    let mut near = Vec::new();
    for key in keys {
        let holder = jars::holder(player, &key)?;
        if let Some(holder) = &holder {
            if player.bridge.in_party(holder)? {
                log_info!(LOG, "{what} is unlocked with its key, {key}");
                player.bridge.call("Unlock", &[json!(what), json!(who)])?;
                return Ok(true);
            }
        }
        if player.state.in_combat() || lock::class(player, what).dc < HARD || player.story.loot.keys.left.contains(&key) {
            continue;
        }
        let place = holder.as_deref().unwrap_or(&key);
        // (What a living person carries is theirs; a chest that is locked itself is another lock.)
        let shut = holder.is_some() && (player.bridge.is("IsCharacter", place)? && !player.bridge.is("IsDead", place)? || player.bridge.is("IsLocked", place)?);
        if !shut && player.bridge.is("IsOnStage", place)? {
            if let Some(at) = player.bridge.position(place)? {
                near.push((key, at));
            }
        }
    }
    let (Some(host), false) = (player.story.host().map(str::to_string), near.is_empty()) else { return Ok(false) };
    let Some(from) = player.bridge.position(&host)? else { return Ok(false) };
    let spots: Vec<Pos> = near.iter().map(|(_, at)| *at).collect();
    let ways = story::chart::walks_to(player, &host, from, &spots)?.unwrap_or_default();
    let best = near.into_iter().zip(ways).filter_map(|((key, _), way)| way.filter(|way| *way <= WALK).map(|way| (way, key))).min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((way, key)) = best else { return Ok(false) };
    log_info!(LOG, "the key of {what} lies {way:.0} m off: {key} is fetched before the lock is picked");
    player.story.loot.keys.errand = Some(Errand { key, lock: what.to_string(), since: Instant::now() });
    Ok(true)
}

/// Goes on with the key gone for: walked up to and picked up, or taken out of the chest or off the body it lies in, unseen where that is somebody's. The step;
/// None where no key is gone for.
pub(super) fn step(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    let Some(Errand { key, lock, since }) = player.story.loot.keys.errand.clone() else { return Ok(None) };
    if player.state.in_combat() {
        return Ok(None);
    }
    let holder = jars::holder(player, &key)?;
    if let Some(holder) = &holder {
        if player.bridge.in_party(holder)? {
            log_info!(LOG, "the party has {key}, the key of {lock}");
            (player.story.loot.keys.errand, player.story.loot.keys.asked) = (None, None);
            chart::locks_anew(player);
            return Ok(Some(Step::Acted("took a lock's key".into())));
        }
    }
    let place = holder.clone().unwrap_or_else(|| key.clone());
    if since.elapsed() >= PATIENCE || travel::walk_up_stalled(player, host, &place) {
        log_info!(LOG, "{key}, the key of {lock}, is left where it is: it was not come by");
        player.story.loot.keys.left.insert(key);
        player.story.loot.keys.errand = None;
        return Ok(None);
    }
    if !travel::walk_up(player, host, &place, REACH.0, REACH.1, NAME)? {
        return Ok(Some(Step::Acted("walking to a lock's key".into())));
    }
    if lock::owned(player, &place)? {
        if let Some(step) = lock::unseen(player, host, &place, NAME)? {
            return Ok(Some(step));
        }
    }
    if holder.is_none() {
        return Ok(Some(jars::pick_up(player, host, &key, NAME)?.unwrap_or_else(|| Step::Acted("picking up a lock's key".into()))));
    }
    log_info!(LOG, "{host} takes {key} out of {place}");
    player.bridge.call("ToInventory", &[json!(key), json!(host), json!(1), json!(1), json!(1)])?;
    Ok(Some(Step::Acted("took a lock's key out of what held it".into())))
}

/// The spells that hold a door locked until whoever cast them is dead or its lock is picked (`Boosts "Lock()"`, `RemoveEvents
/// "OnLockpickingSucceeded"` in the game's data).
const SEALS: [&str; 3] = ["ARCANE_LOCK", "LOW_BHAALCULTIST_BLOCKEDDOOR", "LOW_CAZADORSPALACE_SINISTERDOOR_ARCANE_LOCK"];

/// No one, as the game's story names it: whoever cast the spell.
const NOBODY: &str = "NULL_00000000-0000-0000-0000-000000000000";

/// Ends the spells that hold `what` locked, its lock picked: the game does so for a lock picked by a click on it, not for one the story
/// unlocks. (The door on the way to Bhaal's temple, sealed by the Farslayer, was picked three times over and stayed locked, and the party
/// was held to be trapped before it, 2026-12-22.)
pub(super) fn unseal(player: &mut Player, what: &str) -> Result<(), BridgeError> {
    for seal in SEALS {
        if player.bridge.has_status(what, seal)? {
            log_info!(LOG, "the spell {seal} on {what} ends with its lock picked");
            player.bridge.call("RemoveStatus", &[json!(what), json!(seal), json!(NOBODY)])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gate_placed_by_its_lintel_is_stood_at_from_its_foot() {
        let gate = [-422.3, 35.2, -1651.0];
        assert!(past_lintel([-421.2, 29.6, -1652.7], gate).is_some_and(|d| d < 2.5));
        assert_eq!(past_lintel([-421.2, 20.0, -1652.7], gate), None, "a floor further down is not at its foot");
        assert_eq!(past_lintel([-421.2, 39.0, -1652.7], gate), None, "nor is the roof over it");
    }
}
