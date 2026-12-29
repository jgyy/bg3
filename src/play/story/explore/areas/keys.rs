//! Keys fetched for the areas' locked hatches.
//!
//! Many of the Lower City's cellars are shut by a hatch on a busy street, where no lock is picked unseen. Their keys are the
//! level's items that carry the lock's own word: one that lies about, or in a chest, or on a body, is gone to and taken as a
//! player takes it; one somebody alive carries is theirs. What belongs to somebody is taken only where nobody could see it.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::LOG;
use crate::bridge::osi::{same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::map::Area;
use crate::play::story::loot::lock;
use crate::play::story::{chart, travel, TAKE_RANGE, USE_NEAR};
use crate::play::{Player, Step};

/// How long one key is gone for before it is left.
const PATIENCE: Duration = Duration::from_secs(120);
/// How long a key not to be had is let be before it is tried again.
const LEFT: Duration = Duration::from_secs(20 * 60);

/// What is kept of the keys.
#[derive(Debug, Clone, Default)]
pub(super) struct Keys {
    /// the key gone for now, what is walked up to for it (itself, or what holds it), the area it opens, and since when
    going: Option<(String, String, String, Instant)>,
    /// the keys not to be had, and when that was found
    left: BTreeMap<String, Instant>,
}

/// Whom or what the answer of a query names at its second place, where it names anybody.
fn named(answer: Option<Vec<Value>>) -> Option<String> {
    answer.and_then(|a| a.get(1).and_then(Value::as_str).map(str::to_string)).filter(|n| !n.is_empty() && !n.starts_with("NULL_"))
}

/// What is walked up to for `key`: itself where it lies about, or the chest or the body it is in; None where somebody alive
/// carries it, or it is not there.
fn lies_at(player: &Player, key: &str) -> Result<Option<String>, BridgeError> {
    match named(player.bridge.query("GetInventoryOwner", &[json!(key), Value::Null])?) {
        Some(holder) if player.bridge.is("IsCharacter", &holder)? && !player.bridge.is("IsDead", &holder)? => Ok(None),
        Some(holder) => Ok(Some(holder).filter(|holder| !player.bridge.is("IsInvisible", holder).unwrap_or(false))),
        None if player.bridge.is("IsOnStage", key)? && !player.bridge.is("IsInvisible", key)? => Ok(Some(key.to_string())),
        None => Ok(None),
    }
}

/// Sets out for the key of a locked hatch that leads into one of `wanted`, where one can be had from `from`: the step, or None.
pub(super) fn fetch(player: &mut Player, who: &str, name: &str, from: Pos, wanted: &[&Area]) -> Result<Option<Step>, BridgeError> {
    for area in wanted {
        for (door, keys, _) in chart::locked_into(player, &|at| area.holds(at)) {
            for key in keys {
                if player.story.explore.visits.keys.left.get(&key).is_some_and(|at| at.elapsed() < LEFT) {
                    continue;
                }
                let target = lies_at(player, &key)?;
                let spot = match &target {
                    Some(target) => player.bridge.position(target)?,
                    None => None,
                };
                let walk = match spot {
                    Some(spot) => chart::short_of(player, who, from, spot)?.is_some_and(|short| short <= TAKE_RANGE),
                    None => false,
                };
                let Some(target) = target.filter(|_| walk) else {
                    player.story.explore.visits.keys.left.insert(key, Instant::now());
                    continue;
                };
                log_info!(LOG, "{name}: {door} into {} is locked: going for its key {key}", area.name);
                player.story.explore.visits.keys.going = Some((key, target, area.name.clone(), Instant::now()));
                return Ok(Some(Step::Acted(format!("{name}: going for a key"))));
            }
        }
    }
    Ok(None)
}

/// Goes on for the key under way: the step, or None when none is (or it was just left).
pub(super) fn under_way(player: &mut Player, who: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    let Some((key, target, area, since)) = player.story.explore.visits.keys.going.clone() else { return Ok(None) };
    let holder = named(player.bridge.query("GetFirstInventoryOwnerCharacter", &[json!(key), Value::Null])?);
    if let Some(holder) = holder {
        if crate::play::story::party(player)?.iter().any(|member| same(member, &holder)) {
            log_info!(LOG, "{name}: the party has {key}: on into {area}");
            player.story.explore.visits.keys.going = None;
            player.story.explore.visits.aside.remove(&area);
            chart::locks_anew(player);
            return Ok(Some(Step::Acted(format!("{name}: took a key"))));
        }
    }
    let leave = |player: &mut Player, why: &str| {
        log_info!(LOG, "{name}: leaving {key}: {why}");
        player.story.explore.visits.keys.going = None;
        player.story.explore.visits.keys.left.insert(key.clone(), Instant::now());
    };
    if since.elapsed() > PATIENCE {
        leave(player, "no nearer it");
        return Ok(None);
    }
    player.travel.heading(&target, name);
    if !travel::walk_up(player, who, &target, USE_NEAR, TAKE_RANGE, name)? {
        if travel::in_vain(player, who, &target) {
            leave(player, "no way to it");
            return Ok(None);
        }
        return Ok(Some(Step::Acted(format!("{name}: walking to a key"))));
    }
    let owned = named(player.bridge.query("GetOwner", &[json!(key), Value::Null])?).is_some() || named(player.bridge.query("GetOwner", &[json!(target), Value::Null])?).is_some();
    if owned {
        if let Some(why) = lock::forbidden(player, &target, who)? {
            leave(player, why);
            return Ok(None);
        }
    }
    // (Out of a chest only once it stands open, as a player's hand would have it.)
    if !same(&key, &target) && player.bridge.is("IsLocked", &target)? {
        return Ok(match lock::pick(player, who, &target)? {
            lock::Picked::Open => Some(Step::Acted(format!("{name}: a key's chest is open"))),
            lock::Picked::Underway => Some(Step::Waited(format!("{name}: a key's chest is picked"))),
            lock::Picked::No(why) => {
                leave(player, why);
                None
            }
        });
    }
    log_info!(LOG, "{name}: {who} takes {key}");
    if same(&key, &target) {
        player.bridge.call("Pickup", &[json!(who), json!(key), json!("bg3bot_take"), json!(1)])?;
    } else {
        player.bridge.call("ToInventory", &[json!(key), json!(who), json!(1), json!(1), json!(0)])?;
    }
    Ok(Some(Step::Acted(format!("{name}: taking a key"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_names_somebody_or_nobody() {
        let said = |who: &str| named(Some(vec![json!("key"), json!(who)]));
        assert_eq!(said("S_LOW_Golbraith_86b3c253-a6ab-445b-830a-3ecaab137fff").as_deref(), Some("S_LOW_Golbraith_86b3c253-a6ab-445b-830a-3ecaab137fff"));
        assert!(said("").is_none() && said("NULL_00000000-0000-0000-0000-000000000000").is_none() && named(None).is_none());
    }
}
