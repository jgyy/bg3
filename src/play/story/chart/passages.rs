//! The doors, hatches and holes that lead elsewhere: where each sets its user down (the level's files tell), which can
//! be used now (not the locked, not those too small for anybody, not those found to lead nowhere).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{LOCKS_AGE, LOG};
use crate::bridge::osi::{flat_distance, guid, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::map::route::Link;
use crate::play::Player;

/// What the names of holes too small for the party's characters say.
const TOO_SMALL: [&str; 2] = ["SmallHole", "TinyHole"];
/// How near where it was used a user is still found when a door that leads elsewhere did nothing.
const STILL_THERE: f64 = 4.0;

/// The links of the doors that lead elsewhere (`leading`: each one and where it sets its user down), where both
/// ends stand now (where the game does not say, a trigger's spot is the level's file's: `spots`).
pub(super) fn passages(player: &Player, leading: &[(String, String)], spots: &HashMap<String, Pos>) -> Result<Vec<Link>, BridgeError> {
    let mut out = Vec::new();
    let leading: Vec<&(String, String)> = leading.iter().filter(|(door, _)| !TOO_SMALL.iter().any(|w| door.contains(w))).collect();
    for chunk in leading.chunks(40) {
        let asks: Vec<Value> = chunk.iter().flat_map(|(door, to)| [door, to].map(|id| json!({ "query": "GetPosition", "args": [id, null, null, null] }))).collect();
        let answers = player.bridge.batch(&asks)?;
        let spot = |k: usize| {
            let said = answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) != Some(false));
            (1..4).map(|i| said.and_then(|a| a.pointer(&format!("/args/{i}"))).and_then(Value::as_f64)).collect::<Option<Vec<f64>>>().map(|v| [v[0], v[1], v[2]])
        };
        for (i, (door, to)) in chunk.iter().enumerate() {
            if let (Some(at), Some(to)) = (spot(2 * i), spot(2 * i + 1).or_else(|| spots.get(guid(to)).copied())) {
                out.push(Link { item: door.clone(), low: at, high: to, one_way: true });
            }
        }
    }
    Ok(out)
}

/// The level's links as they can be used now: without the doors that lead elsewhere and are locked (which doors
/// are is looked at again every [`LOCKS_AGE`]).
pub(super) fn usable(player: &mut Player) -> Result<Vec<Link>, BridgeError> {
    let bridges = open_gaps(player)?;
    if player.travel.chart.fixtures.locked.as_ref().is_none_or(|(at, _)| at.elapsed() > LOCKS_AGE) {
        let doors: Vec<String> = player.travel.chart.fixtures.links.iter().filter(|l| l.one_way).map(|l| l.item.clone()).collect();
        let mut locked = std::collections::BTreeSet::new();
        for chunk in doors.chunks(40) {
            let asks: Vec<Value> = chunk.iter().map(|d| json!({ "query": "IsLocked", "args": [d, null] })).collect();
            let answers = player.bridge.batch(&asks)?;
            locked.extend(chunk.iter().zip(&answers).filter(|(_, a)| a.pointer("/args/1").and_then(Value::as_i64) == Some(1)).map(|(d, _)| d.clone()));
        }
        player.travel.chart.fixtures.locked = Some((Instant::now(), locked));
    }
    let fixtures = &player.travel.chart.fixtures;
    // (A link that sets the party down in a fortress the party is to keep out of: Oliver's portal in Reithwin leads into
    // Moonrise's dungeon, where a walk for the belongings once led the party to its death within a minute.)
    // (A climb or a gap the party was ordered over again and again to no avail: left out for a while, whichever way it is crossed.)
    let worn = |l: &Link| l.item.is_empty() && [l.low, l.high].iter().any(|p| player.travel.chart.tired.get(&format!("{:.0},{:.0}", p[0], p[2])).is_some_and(|at| at.elapsed() < TIRED));
    let shut = |l: &Link| fixtures.locked.as_ref().is_some_and(|(_, locked)| locked.contains(&l.item)) || fixtures.nowhere.contains(&l.item) || worn(l) || KEPT_OUT.iter().any(|k| l.item.contains(k));
    Ok(fixtures.links.iter().filter(|l| !shut(l)).cloned().chain(bridges.into_iter().filter(|l| !worn(l))).collect())
}

/// How long a climb or gap that led the party nowhere is left out of the ways (the engine does not carry out an order over it).
const TIRED: Duration = Duration::from_secs(12 * 3600);

/// How long what the game said of a gap (a bridge there, or none) holds, before it is asked again.
const GAPS_AGE: Duration = Duration::from_secs(10 * 60);

/// The gaps of the level the game lets a character stand along now (asked again every [`GAPS_AGE`]: the story puts a bridge
/// up and takes it away).
fn open_gaps(player: &mut Player) -> Result<Vec<Link>, BridgeError> {
    let fixtures = &player.travel.chart.fixtures;
    if fixtures.gaps.0.is_empty() {
        return Ok(Vec::new());
    }
    if fixtures.gaps.1.as_ref().is_none_or(|(at, _)| at.elapsed() > GAPS_AGE) {
        let Some(who) = player.story.host.clone() else { return Ok(Vec::new()) };
        let asked = Instant::now();
        let open = super::bridges::walkable(player, &who, &player.travel.chart.fixtures.gaps.0)?;
        log_info!(
            LOG,
            "{}: {} of {} gaps in the ground can be walked across now ({} ms)",
            player.travel.chart.fixtures.level,
            open.iter().filter(|o| **o).count(),
            open.len(),
            asked.elapsed().as_millis()
        );
        player.travel.chart.fixtures.gaps.1 = Some((Instant::now(), open));
    }
    let (links, looked) = &player.travel.chart.fixtures.gaps;
    Ok(looked.iter().flat_map(|(_, open)| links.iter().zip(open)).filter(|(_, open)| **open).map(|(link, _)| link.clone()).collect())
}

/// Links never taken (by their name): they lead into ground the party keeps out of.
const KEPT_OUT: [&str; 1] = ["S_SCL_OliverPortal"];

/// Whether `door` (one that leads elsewhere), used by `who` a while ago, left it where it was: it leads nowhere for
/// the party, and is taken no more.
pub(super) fn did_nothing(player: &mut Player, who: &str, door: &str) -> Result<bool, BridgeError> {
    let Some(link) = player.travel.chart.fixtures.links.iter().find(|l| l.one_way && l.item == door).cloned() else { return Ok(false) };
    if !player.bridge.position(who)?.is_some_and(|at| flat_distance(at, link.low) < STILL_THERE && (at[1] - link.low[1]).abs() < STILL_THERE) {
        return Ok(false);
    }
    player.travel.chart.fixtures.nowhere.insert(link.item);
    player.travel.chart.way = None;
    Ok(true)
}
