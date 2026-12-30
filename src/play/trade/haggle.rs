//! Who of the party asks for a trade: whoever has the best way with words, for the prices go by it.
//!
//! What a trader asks is a thing's worth times 2.5, less a tenth for each point of the Persuasion of whoever began the trade, less a half on Explorer, and never under the worth itself; what is
//! paid for a thing is its worth divided by the same (bg3.wiki, "Trading and item pricing"). The window says so: "Shadowheart is trading, Persuasion: -1", 5% off the usual, 99 gold paid for 207
//! gold's worth; Astarion, who stood by with a Persuasion of 10, is paid the whole of it. ("try to farm as much and be as rich as possible", the user, 2026-12-29.) The window shows the packs of
//! all the party, whoever trades, but pays out of the trader's own: they are handed the purse for it.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::LOG;
use crate::bridge::osi::{flat_distance, guid, same};
use crate::bridge::BridgeError;
use crate::play::story;
use crate::play::Player;
use crate::{log_debug, log_info};

/// By how much the Persuasion of another of the party must be over the host's for them to do the trading.
const BETTER_BY: i64 = 2;
/// How near the trader they must have come, in metres.
const BESIDE: f64 = 5.0;
/// How long they are waited for, the host standing by the trader.
const COMES_UP: Duration = Duration::from_secs(4);
/// How near the trader they walk up to on their own, and how near they are left standing where no way leads nearer, in metres.
const UP_TO: (f64, f64) = (3.0, BESIDE);
/// How long after an order to walk up to the trader the next is given.
const SENT_EVERY: Duration = Duration::from_millis(500);
/// What the name of a heap of gold has in it.
const GOLD: &str = "LOOT_Gold";
/// How many trades another asked for may come to nothing before the host does the asking again.
const IN_VAIN: u32 = 2;

/// Who trades in the host's stead.
#[derive(Debug, Clone, Default)]
pub(super) struct Haggle {
    /// the one who asked for the trade under way, and what they carried before it (item GUIDs)
    by: Option<(String, BTreeSet<String>)>,
    /// since when the host waits by the trader for them to come up
    waits: Option<Instant>,
    /// how many trades they asked for whose window never came
    in_vain: u32,
    /// the trader the party is on its way to, who does the trading there (None: the host), and when they were last sent on
    sent: Option<(String, Option<String>, Instant)>,
}

/// Who of `members`, each with their Persuasion and how far they are from the trader, does the trading: the first of them, the host, but where another is the better by [`BETTER_BY`].
fn best(members: &[(String, i64, f64)]) -> Option<&(String, i64, f64)> {
    let host = members.first()?;
    let other = members.iter().skip(1).filter(|(_, persuasion, _)| *persuasion >= host.1 + BETTER_BY).max_by_key(|(_, persuasion, _)| *persuasion);
    Some(other.unwrap_or(host))
}

/// Has whoever does the trading walk up to `trader` with the host, who is on the way there. (In the camp nobody follows the host, and nobody was told to come: the host stood by each of the
/// camp's traders for four seconds, and then asked for the trade itself, at the worse price, 2026-12-30.)
pub(super) fn set_off(player: &mut Player, host: &str, trader: &str) -> Result<(), BridgeError> {
    let sent = player.trade.haggle.sent.clone().filter(|(to, ..)| same(to, trader));
    if sent.as_ref().is_some_and(|(_, who, at)| who.is_none() || at.elapsed() < SENT_EVERY) {
        return Ok(());
    }
    let who = match sent {
        Some((_, who, _)) => who,
        None => best(&members(player, host, trader)?).filter(|_| player.trade.haggle.in_vain < IN_VAIN).map(|(who, ..)| who.clone()).filter(|who| !same(who, host)),
    };
    if let Some(who) = &who {
        story::travel::walk_up(player, who, trader, UP_TO.0, UP_TO.1, "the trader")?;
    }
    player.trade.haggle.sent = Some((trader.to_string(), who, Instant::now()));
    Ok(())
}

/// Those of the party who may do the trading with `trader`, the `host` first: each with their Persuasion and how far they are from the trader.
fn members(player: &mut Player, host: &str, trader: &str) -> Result<Vec<(String, i64, f64)>, BridgeError> {
    let mut members: Vec<(String, i64, f64)> = Vec::new();
    let at = player.bridge.position(trader)?;
    for member in std::iter::once(host.to_string()).chain(story::party(player)?.into_iter().filter(|m| !same(m, host))) {
        let persuasion = player.bridge.query("CalculatePassiveSkill", &[json!(member), json!("Persuasion"), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)).unwrap_or(0);
        let off = at.zip(player.bridge.position(&member)?).map_or(f64::MAX, |(a, b)| flat_distance(a, b));
        if same(&member, host) || player.bridge.hitpoints(&member)?.is_some_and(|hp| hp > 0) {
            members.push((member, persuasion, off));
        }
    }
    Ok(members)
}

/// Asks `trader` for a trade, `host` standing by them: whether it was asked for (not yet, where the one who does the trading is still coming up).
pub(super) fn ask(player: &mut Player, host: &str, trader: &str) -> Result<bool, BridgeError> {
    let members = members(player, host, trader)?;
    let haggler = best(&members).filter(|_| player.trade.haggle.in_vain < IN_VAIN).cloned();
    player.trade.haggle.by = None;
    let mut asker = host.to_string();
    if let Some((who, persuasion, off)) = haggler.filter(|(who, ..)| !same(who, host)) {
        if off <= BESIDE {
            log_info!(LOG, "{who} does the trading: Persuasion {} to the host's {}", persuasion - 10, members[0].1 - 10);
            let carried = player.bridge.inventory(&who)?.iter().map(|item| guid(item).to_string()).collect();
            // (The game shows a trade only to the one in it, who is selected as a player clicks their portrait.)
            player.bridge.control(&who)?;
            for (member, ..) in members.iter().filter(|(member, ..)| !same(member, &who)) {
                purse(player, member, &who)?;
            }
            player.trade.haggle.by = Some((who.clone(), carried));
            asker = who;
        } else if player.trade.haggle.waits.get_or_insert_with(Instant::now).elapsed() < COMES_UP {
            set_off(player, host, trader)?;
            return Ok(false);
        }
    }
    (player.trade.haggle.waits, player.trade.haggle.sent) = (None, None);
    // (As the game's own button for it does: the story fills a merchant's shelves, once between two nights, when a trade is asked for
    // so, and opens the window then. Opened past it, with `ActivateTrade`, every shop the party ever went to stood all but empty:
    // Dammon with five things, the city's dealer in weapons with one, 2026-12-16.)
    // (What the event answers is not to be gone by: it says no where the story did all of it.)
    player.bridge.raise("RequestTrade", &[json!(asker), json!(trader), json!(1), json!("")])?;
    Ok(true)
}

/// Hands the gold `from` carries to `to`. (The window shows the gold of all the party, and pays an offer out of the pack of the one who trades alone: with Shadowheart's 1,791 pieces beside him
/// Astarion had none, the offer for a pike of 190 was never balanced, and the round of the shop was given up after eleven seconds, 2026-12-29.)
fn purse(player: &mut Player, from: &str, to: &str) -> Result<(), BridgeError> {
    for gold in player.bridge.inventory(from)?.into_iter().filter(|item| item.contains(GOLD)) {
        let many = player.bridge.query("GetStackAmount", &[json!(gold), Value::Null, Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(0);
        if many > 0 {
            log_debug!(LOG, "{from} hands {to} the purse, {many} gold");
            player.bridge.call("ToInventory", &[json!(gold), json!(to), json!(many), json!(0), json!(0)])?;
        }
    }
    Ok(())
}

/// Whose pack what is bought comes into: that of whoever trades.
pub(super) fn buyer(player: &Player, host: &str) -> String {
    player.trade.haggle.by.as_ref().map_or_else(|| host.to_string(), |(who, _)| who.clone())
}

/// What was bought for the one who trades stays with them.
pub(super) fn keeps(player: &mut Player, item: &str) {
    if let Some((_, carried)) = player.trade.haggle.by.as_mut() {
        carried.insert(guid(item).to_string());
    }
}

/// The trade is over (`opened`: its window did come up): what was bought is handed to `host`, who is taken back under control.
pub(super) fn over(player: &mut Player, host: &str, opened: bool) -> Result<(), BridgeError> {
    let Some((who, carried)) = player.trade.haggle.by.take() else { return Ok(()) };
    player.trade.haggle.in_vain = if opened { 0 } else { player.trade.haggle.in_vain + 1 };
    player.bridge.forget_packs();
    purse(player, &who, host)?;
    let mut handed = 0;
    for item in player.bridge.inventory(&who)?.into_iter().filter(|item| !carried.contains(guid(item)) && !item.contains(GOLD)) {
        let int = |name: &str, more: &[Value]| -> Result<i64, BridgeError> {
            let asked: Vec<Value> = std::iter::once(json!(item)).chain(more.iter().cloned()).collect();
            Ok(player.bridge.query(name, &asked)?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(0))
        };
        if int("IsEquipped", &[Value::Null])? == 0 {
            let many = int("GetStackAmount", &[Value::Null, Value::Null])?.max(1);
            player.bridge.call("ToInventory", &[json!(item), json!(host), json!(many), json!(0), json!(0)])?;
            handed += 1;
        }
    }
    if handed > 0 {
        log_info!(LOG, "{who} hands the host the {handed} things of the trade");
    }
    player.bridge.control(host)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_persuades_best_does_the_trading() {
        let of = |all: &[(&str, i64)]| -> Vec<(String, i64, f64)> { all.iter().map(|(who, p)| (who.to_string(), *p, 3.0)).collect() };
        let party = of(&[("Shadowheart", 9), ("Laezel", 14), ("Gale", 16), ("Astarion", 20)]);
        assert_eq!(best(&party).map(|(who, ..)| who.as_str()), Some("Astarion"));
        let party = of(&[("Wyll", 19), ("Laezel", 14), ("Astarion", 20)]);
        assert_eq!(best(&party).map(|(who, ..)| who.as_str()), Some("Wyll"), "a point is not worth the change");
        assert_eq!(best(&[]), None);
    }
}
