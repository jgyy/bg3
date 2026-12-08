//! The doors: which closed one stands in a walk's way, and the opening of it (or the striking, where it is jammed).

use std::collections::HashSet;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::LOG;
use crate::bridge::osi::{guid, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::map::grid::Grid;
use crate::map::{barrier, LevelMap};
use crate::play::story::loot::lock::{self, Picked};
use crate::play::Player;

/// How many blows a jammed door is given before the way goes round it.
const DOOR_BLOWS: u32 = 6;
/// How long a door found open is taken to stay open.
const DOOR_AGE: Duration = Duration::from_secs(20);
/// What a door that no hand opens has in its name.
const SECRET_DOOR: &str = "SecretDoor";
/// What the names of membranes grown across a way hold.
const MEMBRANE: &str = "Membrane";
/// How many times a door is tried before it counts as one that stays shut.
const DOOR_TRIES: u32 = 3;
/// How long a door tried is given to open before it is tried again, in the game's time (it swings open over a second
/// or two).
const DOOR_SWINGS: Duration = Duration::from_secs(3);
/// The least of that in the bot's own time.
const LEAST_SWINGS: Duration = Duration::from_millis(1200);
/// The gates no hand opens: their keeper opens them to a party that stands near, else only the winch above does (the
/// Emerald Grove's portcullis, before and after the goblins broke it).
const KEPT_GATES: [&str; 2] = ["S_DEN_Gate_567055bf-ffeb-4236-8a61-e53877397fde", "S_DEN_RepairedGate_de5708cf-758e-47d2-aef7-b7d7162ba69e"];
/// How long the keeper of such a gate is waited for.
const KEEPER: Duration = Duration::from_secs(12);
/// How near the line of a walk a closed door stands to bar it.
const DOOR_BARS: f64 = 1.6;
/// How far past a door a walk must lead to go through it (a walk up to a door ends before it).
const PAST_DOOR: f64 = 0.8;

/// The doors the story names that stand on `level` and that the level's files do not list (the monastery's main gate
/// among them).
pub(super) fn unlisted(player: &Player, map: &LevelMap, level: &str) -> Result<Vec<String>, BridgeError> {
    let listed: HashSet<&str> = map.objects.iter().map(|o| o.guid.as_str()).collect();
    let named: Vec<&String> = map.story_doors.iter().filter(|d| !listed.contains(guid(d))).collect();
    let mut out = Vec::new();
    for chunk in named.chunks(200) {
        let asks: Vec<Value> = chunk.iter().flat_map(|d| [json!({ "query": "IsItem", "args": [d, null] }), json!({ "query": "GetRegion", "args": [d, null] })]).collect();
        let answers = player.bridge.batch(&asks)?;
        let arg = |k: usize| answers.get(k).and_then(|a| a.pointer("/args/1"));
        out.extend(chunk.iter().enumerate().filter(|(i, _)| arg(2 * i).and_then(Value::as_i64) == Some(1) && arg(2 * i + 1).and_then(Value::as_str) == Some(level)).map(|(_, d)| (*d).clone()));
    }
    Ok(out)
}

/// Opens the closed `door` (at `at`) in reach of `who`; false once it is taken to stay shut (the way then goes round
/// it, or ends before it, for a while).
pub(super) fn try_door(player: &mut Player, who: &str, door: &str, at: Pos, name: &str) -> Result<bool, BridgeError> {
    // (The walk that brought the host here is over: it stands before the door while the door opens, and a walker that
    // stands is a walk stalled, its way found again and the door tried again, three times and it was a door that stays
    // shut.)
    player.travel.walk = None;
    // (Used by hand, as it was three times over, a kept gate does nothing: the party then took the long way round.)
    if KEPT_GATES.iter().any(|gate| same(gate, door)) {
        return Ok(wait_for_keeper(player, door, at, name));
    }
    let (mut tries, when) = player.travel.chart.tries.get(door).copied().map_or((0, None), |(n, at)| (n, Some(at)));
    // (Tried a moment ago: it may be swinging open yet.)
    if when.is_some_and(|at| at.elapsed() < DOOR_SWINGS.div_f64(player.speed.max(1.0)).max(LEAST_SWINGS)) {
        return Ok(true);
    }
    // (A membrane is no door to a hand either, and gives way to a blow.)
    if door.contains(MEMBRANE) && tries < DOOR_TRIES {
        player.travel.chart.tries.insert(door.to_string(), (tries + 1, Instant::now()));
        log_info!(LOG, "{name}: {who} strikes the membrane {door}");
        player.bridge.attack(who, door)?;
        return Ok(true);
    }
    // (A locked door is picked first, where nobody could see it done: a try is waited for like a door's swing.)
    if !door.contains(SECRET_DOOR) && player.bridge.is("IsLocked", door)? {
        match lock::pick(player, who, door)? {
            Picked::Underway => {
                player.travel.chart.tries.insert(door.to_string(), (tries, Instant::now()));
                return Ok(true);
            }
            Picked::Open => log_info!(LOG, "{name}: the lock of {door} is open"),
            Picked::No(why) => log_info!(LOG, "{name}: the lock of {door} is not picked: {why}"),
        }
    }
    tries += 1;
    player.travel.chart.tries.insert(door.to_string(), (tries, Instant::now()));
    // (One a fire or a blow has jammed gives way to blows, not to a hand: struck instead, once a hand's try has failed
    // (the party went round the burning inn and back between tries, half a minute each).)
    if tries > 1 && tries <= DOOR_TRIES + DOOR_BLOWS && !player.bridge.is("IsLocked", door)? && damaged(player, door)? {
        log_info!(LOG, "{name}: the door {door} is jammed: {who} strikes it");
        player.bridge.attack(who, door)?;
        return Ok(true);
    }
    // (A secret door is no door to a hand: a device somewhere opens it, or nothing does.)
    if tries > DOOR_TRIES || door.contains(SECRET_DOOR) || player.bridge.is("IsLocked", door)? {
        // Locked, or the story's to open.
        log_info!(LOG, "{name}: the door {door} stays shut: going another way");
        player.travel.chart.tries.remove(door);
        player.travel.chart.shut.insert(door.to_string(), (at, Instant::now()));
        player.travel.chart.way = None;
        return Ok(false);
    }
    log_info!(LOG, "{name}: {who} opens the door {door}");
    player.bridge.use_item(who, door, "bg3bot_door")?;
    Ok(true)
}

/// Waits for the keeper of the gate `door` to open it; false once nobody has in [`KEEPER`] (the way then goes round).
fn wait_for_keeper(player: &mut Player, door: &str, at: Pos, name: &str) -> bool {
    let waited = player.travel.chart.tries.get(door).map(|(_, since)| since.elapsed());
    // (A wait begun on an earlier visit, long past, is none of this one's.)
    if waited.is_none_or(|w| w > KEEPER * 3) {
        log_info!(LOG, "{name}: waiting at {door} for its keeper to open it");
        player.travel.chart.tries.insert(door.to_string(), (1, Instant::now()));
        return true;
    }
    if waited.is_some_and(|w| w < KEEPER) {
        return true;
    }
    log_info!(LOG, "{name}: nobody opens {door}: going another way");
    player.travel.chart.tries.remove(door);
    player.travel.chart.shut.insert(door.to_string(), (at, Instant::now()));
    player.travel.chart.way = None;
    false
}

/// Whether `door` is damaged: it has hit points, and fewer than it was made with.
fn damaged(player: &Player, door: &str) -> Result<bool, BridgeError> {
    let hit = |query: &str| -> Result<i64, BridgeError> { Ok(player.bridge.query(query, &[json!(door), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(0)) };
    let (now, most) = (hit("GetHitpoints")?, hit("GetMaxHitpoints")?);
    Ok(now > 0 && now < most)
}

/// How near a recorded stretch nobody is walked through a walker has to be for its walks not to be taken as across it, in metres.
const AT_WALL: f64 = 2.0;

/// How far `at` is from a stretch (a line between two spots), on the ground.
fn flat_from(at: Pos, stretch: &[Pos; 2]) -> f64 {
    let (a, b) = (stretch[0], stretch[1]);
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let length2 = dx * dx + dz * dz;
    let t = if length2 < 1e-9 { 0.0 } else { (((at[0] - a[0]) * dx + (at[2] - a[2]) * dz) / length2).clamp(0.0, 1.0) };
    ((a[0] + t * dx - at[0]).powi(2) + (a[2] + t * dz - at[2]).powi(2)).sqrt()
}

/// What bars a walk straight from `from` to `to`: a stretch the engine walks nobody through, or a closed door. No walk
/// is ever ordered across either: with no way through, the engine puts the walker on the far side at once, which no
/// player can.
pub(crate) fn barred(player: &Player, from: Pos, to: Pos) -> Result<Option<String>, BridgeError> {
    if walled(player, from, to) {
        return Ok(Some("a stretch no walk gets through".to_string()));
    }
    closed_door(player, from, to)
}

/// Whether a walk straight from `from` to `to` would cross a stretch the engine walks nobody through. (A walker
/// standing at a stretch (the engine put it there) walks off it: only a walk across it from afar is barred.)
fn walled(player: &Player, from: Pos, to: Pos) -> bool {
    player.travel.walls.iter().any(|stretch| flat_from(from, stretch) > AT_WALL && barrier::meets(from, to, *stretch))
}

/// The farthest spot of `walk` (cells of a way, in order) that the walker at `from` (on the cell `here`) has a straight
/// line of ground to, across no stretch that is barred, else the first. (A line cut short across a barred stretch was
/// ordered and refused again and again at one ledge, though the way's own cells led down round it.)
pub(super) fn farthest_clear(player: &Player, grid: &Grid, (from, here): (Pos, crate::map::grid::Node), walk: &[Pos]) -> Option<Pos> {
    walk.iter().rev().find(|p| !walled(player, from, **p) && grid.nearest(**p, 1.0).is_some_and(|n| grid.clear(here, n))).or(walk.first()).copied()
}

/// The closed door a walk straight from `from` to `to` would lead through, if any: through its leaf, or close by its
/// middle. Asked of the game afresh each time: a door may have been shut, or locked, since it was last looked at.
pub(crate) fn closed_door(player: &Player, from: Pos, to: Pos) -> Result<Option<String>, BridgeError> {
    let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
    let length = (dx * dx + dz * dz).sqrt();
    if length < 0.3 {
        return Ok(None);
    }
    for (door, at) in &player.travel.chart.fixtures.doors {
        if !in_height(*at, from, to) {
            continue;
        }
        // (A walk that ends at the door, to open it, does not go through it.)
        let through = player.travel.chart.fixtures.leaves.get(door).and_then(|leaf| barrier::crossing(from, to, *leaf)).is_some_and(|t| t * length < length - PAST_DOOR);
        // (Where the door stands along the walk, and how far to its side.)
        let along = ((at[0] - from[0]) * dx + (at[2] - from[2]) * dz) / length;
        let aside = ((at[0] - from[0]) * dz - (at[2] - from[2]) * dx).abs() / length;
        let close = (-0.3..=length - PAST_DOOR).contains(&along) && aside <= DOOR_BARS;
        if (through || close) && player.bridge.is("IsOnStage", door)? && !player.bridge.is("IsOpened", door)? && !player.bridge.is("IsDestroyed", door)? && !slid(player, door)? {
            return Ok(Some(door.clone()));
        }
    }
    Ok(None)
}

/// The doors the level's files list that stand within `wide` metres of the line from `from` to `to` (at its height), each told
/// with whether it is open and locked now: what a move at once across the line may have been put through.
pub(crate) fn doors_along(player: &Player, from: Pos, to: Pos, wide: f64) -> Result<Vec<String>, BridgeError> {
    let mut out = Vec::new();
    for (door, at) in &player.travel.chart.fixtures.doors {
        if in_height(*at, from, to) && flat_from(*at, &[from, to]) <= wide {
            let (opened, locked) = (player.bridge.is("IsOpened", door)?, player.bridge.is("IsLocked", door)?);
            out.push(format!("{door} (opened: {opened}, locked: {locked})"));
        }
    }
    Ok(out)
}

/// Whether `door` has moved from where it stood: one the story slides away (into the floor, into a wall) is never
/// told as opened.
fn slid(player: &Player, door: &str) -> Result<bool, BridgeError> {
    Ok(player.bridge.position(door)?.is_some_and(|now| slid_from(player, door, now)))
}

/// Whether `door`, standing at `now`, has moved from where it stood when the level's doors were first looked at.
pub(super) fn slid_from(player: &Player, door: &str, now: Pos) -> bool {
    player.travel.chart.fixtures.doors.iter().any(|(d, at)| d == door && barrier::moved(*at, now))
}

/// Whether a door anchored at `at` stands at the height of a walk from `from` to `to` (one that slides up is anchored
/// well above its floor).
pub(super) fn in_height(at: Pos, from: Pos, to: Pos) -> bool {
    at[1] >= from[1].min(to[1]) - barrier::DOOR_BELOW && at[1] <= from[1].max(to[1]) + barrier::DOOR_ABOVE
}

/// Whether a door was told to open a moment ago (it swings open over a second or two: a walker that stands before it
/// meanwhile has not stalled).
pub(crate) fn opening(player: &Player) -> bool {
    let swings = DOOR_SWINGS.div_f64(player.speed.max(1.0)).max(LEAST_SWINGS);
    player.travel.chart.tries.values().any(|(_, at)| at.elapsed() < swings)
}

/// Whether a door is closed (one seen open a moment ago is not asked about again).
pub(super) fn closed(player: &mut Player, door: &str) -> Result<bool, BridgeError> {
    if player.travel.chart.open.get(door).is_some_and(|t| t.elapsed() < DOOR_AGE) {
        return Ok(false);
    }
    // (One the story has taken away is no door in the way: a gate that stands in for another later on. Nor is one
    // broken down.)
    if player.bridge.is("IsOpened", door)? || player.bridge.is("IsDestroyed", door)? || !player.bridge.is("IsOnStage", door)? || slid(player, door)? {
        player.travel.chart.open.insert(door.to_string(), Instant::now());
        player.travel.chart.tries.remove(door);
        return Ok(false);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walker_at_a_stretch_is_not_barred_by_it() {
        let stretch = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
        assert!(flat_from([5.0, 0.0, 1.0], &stretch) < AT_WALL, "a walker beside the stretch");
        assert!((flat_from([5.0, 0.0, 6.0], &stretch) - 6.0).abs() < 1e-9, "and one far from it");
        assert!((flat_from([13.0, 0.0, 4.0], &stretch) - 5.0).abs() < 1e-9, "past its end the end counts");
    }
}
