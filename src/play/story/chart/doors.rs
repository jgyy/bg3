//! The doors: which closed one stands in a walk's way, and the opening of it (or the striking, where it is jammed).

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::LOG;
use crate::bridge::osi::Pos;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::map::barrier;
use crate::play::Player;

/// How many blows a jammed door is given before the way goes round it.
const DOOR_BLOWS: u32 = 6;
/// How long a door found open is taken to stay open.
const DOOR_AGE: Duration = Duration::from_secs(20);
/// What a door that no hand opens has in its name.
const SECRET_DOOR: &str = "SecretDoor";
/// How many times a door is tried before it counts as one that stays shut.
const DOOR_TRIES: u32 = 3;
/// How long a door tried is given to open before it is tried again (it swings open over a second or two).
const DOOR_SWINGS: Duration = Duration::from_secs(3);
/// How near the line of a walk a closed door stands to bar it.
const DOOR_BARS: f64 = 1.6;
/// How far past a door a walk must lead to go through it (a walk up to a door ends before it).
const PAST_DOOR: f64 = 0.8;

/// Opens the closed `door` (at `at`) in reach of `who`; false once it is taken to stay shut (the way then goes round
/// it, or ends before it, for a while).
pub(super) fn try_door(player: &mut Player, who: &str, door: &str, at: Pos, name: &str) -> Result<bool, BridgeError> {
    let (mut tries, when) = player.travel.chart.tries.get(door).copied().map_or((0, None), |(n, at)| (n, Some(at)));
    // (Tried a moment ago: it may be swinging open yet.)
    if when.is_some_and(|at| at.elapsed() < DOOR_SWINGS) {
        return Ok(true);
    }
    tries += 1;
    player.travel.chart.tries.insert(door.to_string(), (tries, Instant::now()));
    // (One a fire or a blow has jammed gives way to blows, not to a hand: struck instead.)
    if tries > DOOR_TRIES && tries <= DOOR_TRIES + DOOR_BLOWS && !player.bridge.is("IsLocked", door)? && damaged(player, door)? {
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

/// Whether `door` is damaged: it has hit points, and fewer than it was made with.
fn damaged(player: &Player, door: &str) -> Result<bool, BridgeError> {
    let hit = |query: &str| -> Result<i64, BridgeError> { Ok(player.bridge.query(query, &[json!(door), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(0)) };
    let (now, most) = (hit("GetHitpoints")?, hit("GetMaxHitpoints")?);
    Ok(now > 0 && now < most)
}

/// What bars a walk straight from `from` to `to`: a stretch the engine walks nobody through, or a closed door. No walk
/// is ever ordered across either: with no way through, the engine puts the walker on the far side at once, which no
/// player can.
pub(crate) fn barred(player: &Player, from: Pos, to: Pos) -> Result<Option<String>, BridgeError> {
    if player.travel.walls.iter().any(|stretch| barrier::meets(from, to, *stretch)) {
        return Ok(Some("a stretch no walk gets through".to_string()));
    }
    closed_door(player, from, to)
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
