//! The restoration stations the story sets about (GLO_RestorationStation.txt): a mind flayer's resting device that, used out of a
//! fight, restores every one of the party about its user (hit points, spell slots, all a long rest gives back) at no cost of supplies
//! and no night. The nautiloid of the prologue has four, each again five seconds after it was used; the colony under Moonrise has one;
//! the High Hall has two that serve once each (one in the courtyard, the other ten metres from the brain stem the party climbs to the
//! last battle), none of them in a game played hard (`PROC_Hardcore_Enable` takes them off). (The user's wish, 2026-12-17: the free
//! healing of the prologue and the last battle is made use of. bg3.wiki, High Hall: "an Illithid restoration pod".)

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::budget;
use crate::play::story::travel;
use crate::play::{Player, Step};

use super::{CASTERS, LOG};

/// The stations: the nautiloid's resting stations (TUT_Misc.txt), the colony's (Act2_COL_General.txt) and the High Hall's two pods
/// (Act3c_END_Misc.txt, the story's own spelling).
const STATIONS: [&str; 7] = [
    "S_TUT_Misc_RestingStation_000_e96e33f7-6f59-4058-a5bb-8cd38b502d92",
    "S_TUT_Misc_RestingStation_001_716e7a77-cdba-483f-b5e7-8727e0fe9b78",
    "S_TUT_Misc_RestingStation_002_9dd6015a-ddd2-4719-a456-99abebc90e79",
    "S_TUT_Misc_RestingStation_003_4c29b59f-e549-480a-b062-fc4fde3770ab",
    "S_COL_RegenStation_16382bcc-bff9-419b-a66b-662d98c6abe2",
    "S_END_HighHallExterior_ResotrationPod_424a5497-b958-4360-b826-f93eb9f88690",
    "S_END_HighHallInterior_ResotrationPod_1933944a-7724-4091-9c88-1e501516b890",
];
/// The template a station turns into once used (a spent resting device): a station is to be used while it is not that one.
const SPENT: &str = "823a1b67-0a13-4508-ae67-88312ee386ea";
/// How far off a station is walked to, in metres.
const WALK_TO: f64 = 90.0;
/// How near the user walks up to it, and how near it does where the walking gets no nearer.
const USE_AT: (f64, f64) = (2.0, 4.0);
/// The share of its hit points under which one of the party is worth a station's restoring.
const WORN: f64 = 0.85;
/// The share of their spell slots under which the casters are worth it.
const SPENT_SLOTS: f64 = 0.8;
/// How long a station's use is given to take before it is looked at again (it restores at once: four seconds stood idle).
const TAKES: Duration = Duration::from_millis(800);
/// How long the walk to a station may take before it is given up on.
const WALK_TIME: Duration = Duration::from_secs(90);
/// How many steps in a row the travel finds no way on toward a station before it is left. (The colony's stands on the floor above the lift: ridden
/// down with somebody worn, the host stood ninety seconds below it with "no way on" seven times a second, before Ketheric's door, 2026-12-20:
/// "now character not moving fix it".)
const NO_WAY: u32 = 4;
/// How long a station no walk got to is left be before it is walked to again (from elsewhere a way may lead there).
const LEFT_FOR: Duration = Duration::from_secs(600);
/// The share of the distance it was left at within which it is walked to again all the same, however lately it was left. (The High Hall's inner pod, left from
/// its street door as no way led in yet, was let be 25 m off before the brain stem: Shadowheart went up with none of her sixteen slots, no sanctuary was laid on
/// the Emperor, and the last battle was lost, 2026-12-23.)
const NEARER: f64 = 0.6;

/// What the stations' upkeep remembers.
#[derive(Debug, Clone, Default)]
pub(crate) struct Stations {
    /// when one was last used
    used: Option<Instant>,
    /// the one being walked to, and since when
    walking: Option<(String, Instant)>,
    /// those no walk got to, when that was found and from how far off
    out_of_reach: Vec<(String, Instant, f64)>,
}

/// Whether a station left `age` ago, `left_at` metres off, is let be still by a party `d` metres from it now.
fn let_be(age: Duration, left_at: f64, d: f64) -> bool {
    age < LEFT_FOR && d > left_at * NEARER
}

/// Restores the party at a station it can get to, where it needs it (one of it worn, or the casters short of slots): the host walks up to
/// the nearest that is not spent, the party gathers, and the host uses it. The step, or None where there is none or no need.
pub(super) fn restore(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.story.upkeep.stations.used.is_some_and(|t| t.elapsed() < TAKES) {
        return Ok(Some(Step::Waited("the party is being restored".into())));
    }
    let Some(station) = nearest(player, host)? else {
        player.story.upkeep.stations.walking = None;
        return Ok(None);
    };
    if !needs_it(player)? {
        return Ok(None);
    }
    let since = match &player.story.upkeep.stations.walking {
        Some((was, since)) if *was == station => *since,
        _ => Instant::now(),
    };
    if since.elapsed() > WALK_TIME {
        return leave(player, host, station);
    }
    player.story.upkeep.stations.walking = Some((station.clone(), since));
    if !travel::walk_up(player, host, &station, USE_AT.0, USE_AT.1, "restore the party")? {
        if player.travel.no_way >= NO_WAY || travel::walk_up_stalled(player, host, &station) {
            return leave(player, host, station);
        }
        return Ok(Some(Step::Acted(format!("walking to the restoration station {station}"))));
    }
    // (It restores those about its user only: the party is gathered first.)
    if !travel::together(player, host) {
        travel::look_again(player);
        return Ok(Some(Step::Waited("waiting for the party to gather at the restoration station".into())));
    }
    log_info!(LOG, "{host} uses the restoration station {station}: the party is restored");
    player.bridge.use_item(host, &station, "bg3bot_use")?;
    player.story.upkeep.stations.used = Some(Instant::now());
    player.story.upkeep.stations.walking = None;
    // (What was spent is whole again: the bot's own books of the slots start afresh, as after a long rest.)
    player.combat.ledger.long_rest(false);
    Ok(Some(Step::Acted("used a restoration station".into())))
}

/// Leaves `station` be for [`LEFT_FOR`], or till `host` is much nearer it: no walk gets to it from here. No step is taken for it.
fn leave(player: &mut Player, host: &str, station: String) -> Result<Option<Step>, BridgeError> {
    let off = player.bridge.distance(host, &station)?.unwrap_or(0.0);
    log_info!(LOG, "no walk gets to the restoration station {station} from here: left be for a while");
    let stations = &mut player.story.upkeep.stations;
    stations.out_of_reach.retain(|(left, ..)| *left != station);
    stations.out_of_reach.push((station, Instant::now(), off));
    stations.walking = None;
    player.travel.walk = None;
    Ok(None)
}

/// The nearest station within [`WALK_TO`] of `host` that is in the game here, not spent, and not left be of late.
fn nearest(player: &mut Player, host: &str) -> Result<Option<String>, BridgeError> {
    let asks: Vec<Value> = STATIONS
        .iter()
        .flat_map(|s| [json!({ "query": "GetDistanceTo", "args": [host, s, null] }), json!({ "query": "IsOnStage", "args": [s, null] }), json!({ "query": "GetTemplate", "args": [s, null] })])
        .collect();
    let answers = player.bridge.batch(&asks)?;
    let at = |k: usize, i: usize| answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer(&format!("/args/{i}")).cloned());
    let out_of_reach = &player.story.upkeep.stations.out_of_reach;
    Ok(STATIONS
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let d = at(3 * i, 2)?.as_f64()?;
            let staged = at(3 * i + 1, 1)?.as_i64()? == 1;
            let template = at(3 * i + 2, 1)?.as_str()?.to_string();
            let left = out_of_reach.iter().any(|(left, at, from)| left == s && let_be(at.elapsed(), *from, d));
            (staged && d <= WALK_TO && !left && !template.contains(SPENT)).then_some((d, *s))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, s)| s.to_string()))
}

/// Whether the party is worth restoring: one of it below [`WORN`] of its hit points, or the casters below [`SPENT_SLOTS`] of their slots.
fn needs_it(player: &mut Player) -> Result<bool, BridgeError> {
    let (mut left, mut full) = (0.0, 0.0);
    for member in crate::play::story::party(player)? {
        if let (Some(hp), Some(max)) = (player.bridge.hitpoints(&member)?, player.bridge.max_hitpoints(&member)?) {
            if max > 0 && (hp as f64) < WORN * max as f64 {
                return Ok(true);
            }
        }
        if CASTERS.iter().any(|c| crate::bridge::osi::same(c, &member)) {
            let (has, rested) = budget::slots(player, &member)?;
            left += has;
            full += rested;
        }
    }
    Ok(full > 0.0 && left < SPENT_SLOTS * full)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_station_left_from_afar_is_gone_to_again_from_near() {
        let soon = Duration::from_secs(90);
        assert!(let_be(soon, 88.0, 88.0), "from where no way led");
        assert!(!let_be(soon, 88.0, 25.0), "from the hall it stands in");
        assert!(!let_be(Duration::from_secs(700), 88.0, 88.0), "nor for good");
    }

    #[test]
    fn every_station_is_named_with_its_guid() {
        assert!(STATIONS.iter().all(|s| s.len() > 37 && s.as_bytes()[s.len() - 37] == b'_'));
        assert_eq!(STATIONS.iter().filter(|s| s.contains("_END_")).count(), 2, "the High Hall's two pods");
    }
}
