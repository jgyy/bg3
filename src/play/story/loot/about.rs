//! What stands and lies about a level to be had still, for the exploring to walk to in the order of its tour ([`crate::play::story::explore`]), not
//! after it on a second round of the land; and what is chosen of the things a quest offers for its reward.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{caches, forage, guarded, lock, loose, LOG, ROUND_ABOUT};
use crate::bridge::osi::Pos;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{story, Player, Step};

/// The window a reward is given in.
const REWARD: &str = "RewardPanel";
/// How long a choice clicked there is given to show before the next.
const CHOICE_TIME: Duration = Duration::from_secs(2);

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

/// The window a quest or an act gives its reward in, when it asks which of its things to take (its Accept stays shut
/// until one is chosen): the most valuable is chosen, one at a time. The window is accepted as any pop-up is. The
/// step, or None when there is nothing to choose.
pub fn reward(player: &mut Player, screen: &crate::bridge::ui::Screen) -> Result<Option<Step>, BridgeError> {
    let Some(shown) = screen.widget(REWARD) else {
        player.story.loot.chosen.clear();
        return Ok(None);
    };
    if shown.named("CloseButton").is_some_and(|b| b.is_button()) {
        return Ok(None);
    }
    if !player.seen(REWARD) {
        return Ok(Some(Step::Waited("a reward is on show".into())));
    }
    if player.story.loot.choosing.is_some_and(|t| t.elapsed() < CHOICE_TIME) {
        return Ok(Some(Step::Waited("a reward is being chosen".into())));
    }
    let options: Vec<i64> = shown.walk().into_iter().filter(|n| n.is_button() && n.name.is_empty()).map(|n| n.id).collect();
    let mut best: Option<(i64, i64)> = None;
    let chosen = player.story.loot.chosen.clone();
    for &id in options.iter().filter(|id| !chosen.contains(id)) {
        let worth = worth_of(player, id)?;
        if best.is_none_or(|(w, _)| worth > w) {
            best = Some((worth, id));
        }
    }
    let Some((worth, id)) = best else {
        player.story.loot.chosen.clear();
        return Ok(Some(Step::Waited("no reward to choose".into())));
    };
    log_info!(LOG, "choosing a reward worth {worth} gold");
    player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
    player.story.loot.chosen.push(id);
    player.story.loot.choosing = Some(Instant::now());
    Ok(Some(Step::Acted("chose a reward".into())))
}

/// The gold the thing a reward's choice (the button `id`) holds is worth, 0 when that cannot be told.
fn worth_of(player: &mut Player, id: i64) -> Result<i64, BridgeError> {
    let Ok(data) = player.bridge.ui_data_at(id, &["Object"]) else { return Ok(0) };
    let Some(item) = data.value("EntityUUID").and_then(Value::as_str) else { return Ok(0) };
    Ok(player.bridge.query("ItemGetGoldValue", &[json!(item), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(0))
}
