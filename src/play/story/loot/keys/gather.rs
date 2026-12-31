//! The keys that lie by the way: taken along, in whatever land, where they open something that is shut still, before a lock is stood at without one.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{lies, Errand, LOG};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::map::objects::Object;
use crate::play::story::loot::lock;
use crate::play::story::walkthrough::{Goal, MAIN_LINE};
use crate::play::story::{chart, party};
use crate::play::Player;

/// How often the keys of the level are looked over.
const EVERY: Duration = Duration::from_secs(10);
/// How far off a key is looked at over the ground, and how far above or below, in metres.
const ABOUT: (f64, f64) = (25.0, 8.0);
/// How long the way to a key taken along may be, in metres. (It was forty: on the way to a fight the party turned round for one thirty metres back, 2026-12-27.)
const WAY: f64 = 20.0;
/// See [`WAY`]: for a party with nothing left to grow, whose thief picks what a key would open. (A vacant house's door was broken down for the key of a hatch nobody goes to, 2026-12-31.)
const WAY_GROWN: f64 = 6.0;

/// The keys of a level, each with what it opens there.
#[derive(Debug, Clone, Default)]
pub(super) struct Ring {
    /// the level
    level: String,
    /// its keys, and the locks of each
    keys: Vec<(String, Vec<String>)>,
    /// when they were looked over last
    looked: Option<Instant>,
}

/// The keys among `objects`, each with what it opens: those that carry the same word.
fn ring(objects: &[Object]) -> Vec<(String, Vec<String>)> {
    let mut words: BTreeMap<&str, (Vec<String>, Vec<String>)> = BTreeMap::new();
    for object in objects {
        if let Some(word) = object.key.as_deref() {
            let (keys, locks) = words.entry(word).or_default();
            if object.is_key() { keys } else { locks }.push(object.id());
        }
    }
    words.into_values().filter(|(_, locks)| !locks.is_empty()).flat_map(|(keys, locks)| keys.into_iter().map(move |key| (key, locks.clone()))).collect()
}

/// Whom or what the answer of a query names, where it names anybody.
fn named(answer: &Value) -> Option<String> {
    answer.pointer("/args/1").and_then(Value::as_str).filter(|name| !name.is_empty() && !name.starts_with("NULL_")).map(str::to_string)
}

/// The spot the answer of a question for one tells.
fn spot(answer: &Value) -> Option<Pos> {
    let part = |i: usize| answer.pointer(&format!("/args/{i}")).and_then(Value::as_f64);
    Some([part(1)?, part(2)?, part(3)?])
}

/// Has the chest `lock`, whose key the party has now, gone to and emptied where a walk hardly longer than the one to the key leads to it. (The first key taken along by the way, a jeweller's,
/// was carried on past the chest it opens, 2026-12-26.)
pub(super) fn open_next(player: &mut Player, host: &str, lock: &str) -> Result<(), BridgeError> {
    if player.story.loot.foraging.is_some() || !player.bridge.is("IsContainer", lock)? || !player.bridge.is("IsLocked", lock)? {
        return Ok(());
    }
    let (Some(from), Some(at)) = (player.bridge.position(host)?, player.bridge.position(lock)?) else { return Ok(()) };
    let way = chart::walks_to(player, host, from, &[at])?.and_then(|ways| ways.first().copied().flatten());
    let Some(way) = way.filter(|way| *way <= WAY * 1.5) else { return Ok(()) };
    log_info!(LOG, "{lock}, {way:.0} m off, is opened with it next");
    let loot = &mut player.story.loot;
    loot.unearthed(lock, at, true);
    (loot.foraging, loot.nearest) = (Some((lock.to_string(), Instant::now())), None);
    Ok(())
}

/// Whether a step of the line that goes unseen takes `key` itself: its ground is that step's, walls and all. (The Soft-Step trial's, taken by the way before its trial was begun: the walls about it
/// had slid for nobody, the party stood shut in between them for a minute and a save was loaded, 2026-12-29.)
fn lines_own(key: &str) -> bool {
    MAIN_LINE.iter().any(|o| !o.unseen.is_empty() && matches!(o.goal, Goal::Take(what) if same(what, key)))
}

/// Sets out for a key that lies near the host and opens something shut still, where a short walk leads to one.
pub(super) fn by_the_way(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    if player.story.loot.keys.ring.looked.is_some_and(|at| at.elapsed() < EVERY) {
        return Ok(());
    }
    player.story.loot.keys.ring.looked = Some(Instant::now());
    let Some(level) = player.state.level.clone() else { return Ok(()) };
    if player.story.loot.keys.ring.level != level {
        let Some(map) = player.travel.chart.maps.peek(&level) else { return Ok(()) };
        let keys = ring(&map.objects);
        log_info!(LOG, "{level}: {} keys in the level's data, for {} locks", keys.len(), keys.iter().flat_map(|(_, locks)| locks).collect::<std::collections::BTreeSet<_>>().len());
        let ring = &mut player.story.loot.keys.ring;
        (ring.level, ring.keys) = (level, keys);
    }
    let Some(from) = player.bridge.position(host)? else { return Ok(()) };
    let left = &player.story.loot.keys.left;
    let all: Vec<(String, Vec<String>)> = player.story.loot.keys.ring.keys.iter().filter(|(key, _)| !left.contains(key) && !lines_own(key)).cloned().collect();
    if all.is_empty() {
        return Ok(());
    }
    let asks: Vec<Value> = all.iter().map(|(key, _)| json!({ "query": "GetInventoryOwner", "args": [key, null] })).collect();
    let holders = player.bridge.batch(&asks)?;
    let places: Vec<String> = all.iter().zip(&holders).map(|((key, _), holder)| named(holder).unwrap_or_else(|| key.clone())).collect();
    let asks: Vec<Value> = places.iter().map(|place| json!({ "query": "GetPosition", "args": [place, null, null, null] })).collect();
    let spots = player.bridge.batch(&asks)?;
    let party = party(player)?;
    // (What a key in the packs opens needs no second one: three were walked to for the armoury of Wyrm's Rock and two for one cell, on the way out with Florrick, 2026-12-30.)
    let had: std::collections::BTreeSet<String> = all.iter().zip(&places).filter(|(_, place)| party.contains(place)).flat_map(|((_, locks), _)| locks.iter().cloned()).collect();
    let mut near: Vec<(String, String, Pos)> = Vec::new();
    for (((key, locks), place), at) in all.into_iter().zip(places).zip(&spots) {
        let Some(at) = spot(at).filter(|at| flat_distance(*at, from) <= ABOUT.0 && (at[1] - from[1]).abs() <= ABOUT.1) else { continue };
        if party.contains(&place) {
            continue;
        }
        let mut shut = None;
        for lock in locks.into_iter().filter(|lock| !had.contains(lock)) {
            if shut.is_none() && player.bridge.is("IsLocked", &lock)? && player.bridge.is("IsOnStage", &lock)? {
                shut = Some(lock);
            }
        }
        // (What it opened is open: nobody needs it.)
        let Some(lock) = shut else {
            player.story.loot.keys.left.insert(key);
            continue;
        };
        // (Somebody's is not walked to while its place is looked at.)
        if lies(player, host, &key)?.is_some() && !(lock::owned(player, &place)? && lock::looked_at(player, &place, &place)?) {
            near.push((key, lock, at));
        }
    }
    if near.is_empty() {
        return Ok(());
    }
    let spots: Vec<Pos> = near.iter().map(|(.., at)| *at).collect();
    let ways = chart::walks_to(player, host, from, &spots)?.unwrap_or_default();
    let most = if player.story.lead.grown_up() { WAY_GROWN } else { WAY };
    let best = near.into_iter().zip(ways).filter_map(|((key, lock, _), way)| way.filter(|way| *way <= most).map(|way| (way, key, lock))).min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((way, key, lock)) = best {
        log_info!(LOG, "{key} lies {way:.0} m off by the way, and {lock}, which it opens, is locked still: taken along");
        player.story.loot.keys.errand = Some(Errand { in_passing: true, ..Errand::new(key, lock, way) });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::classes::of_lock;

    #[test]
    fn a_key_is_told_from_what_it_opens() {
        let object = |name: &str, word: Option<&str>, lock: bool| Object {
            name: name.into(),
            guid: "g".into(),
            key: word.map(str::to_string),
            lock: lock.then(|| of_lock(None, None, "")),
            ..Object::default()
        };
        let objects = [
            object("S_PLA_RoomKey", Some("ROOM"), false),
            object("S_PLA_RoomDoor", Some("ROOM"), true),
            object("S_PLA_RoomChest", Some("ROOM"), false),
            object("S_PLA_OtherKey", Some("OTHER"), false),
            object("S_PLA_Mug", None, false),
        ];
        assert_eq!(ring(&objects), vec![("S_PLA_RoomKey_g".to_string(), vec!["S_PLA_RoomDoor_g".to_string(), "S_PLA_RoomChest_g".to_string()])]);
    }

    #[test]
    fn a_key_a_trial_hides_is_the_trials_own() {
        assert!(lines_own("S_SHA_LightTrialGoalKey_c3daa5ff-0f98-4cff-adcf-cb9cf9d8f993"));
        assert!(!lines_own("S_SCL_Chest_Key_010_0cf86a83-6b66-4371-84a3-334269921dc8"));
    }
}
