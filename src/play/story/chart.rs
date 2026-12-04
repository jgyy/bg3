//! Walking by the map: where the game's files give a level's ground, its doors and its ladders ([`crate::map`]), the
//! way to a target is found on it and walked as a player walks it.
//!
//! The way is a chain of the grid's cells; the host is ordered to the farthest cell of it within a hop that lies
//! straight ahead over ground, and the engine walks there (an order along known ground is one the engine can walk:
//! it never has to put the walker there at once). A closed door on the way is opened first (a walk ordered through
//! one would have no path), where the way goes up or down a ladder the host uses it, and where it crosses a void (a
//! broken bridge) the host jumps, from the ground's edge. A jump that does not land (too far for the jumper, a wall
//! the map does not know) is not tried again for a while. The map knows the level as it is built; what the story
//! changes (a door, where an object stands now) is asked of the game. A party member left behind is led back along
//! the map's way too ([`lead`]).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::travel::{Walk, HOP};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::map::grid::Grid;
use crate::map::route::{route, Leg, Link};
use crate::map::LevelMap;
use crate::play::Player;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.chart");

/// How far from a ladder the floor it leads to is looked for.
const LADDER_REACH: f64 = 3.0;
/// How much higher or lower than a ladder's own end its other end is at least.
const LADDER_RISE: f64 = 1.5;
/// How near the way a closed door must be to be in it.
const DOOR_ON_WAY: f64 = 2.5;
/// How close the host walks to a door before opening it.
const DOOR_REACH: f64 = 4.0;
/// How close to a ladder's end the host is to use it.
const LADDER_USE: f64 = 2.0;
/// How long a way found is followed before it is found again.
const WAY_AGE: Duration = Duration::from_secs(30);
/// How far off its way the host may be before the way is found again.
const OFF_WAY: f64 = 4.0;
/// How long a door found open is taken to stay open.
const DOOR_AGE: Duration = Duration::from_secs(20);
/// How many times a door is tried before it counts as one that stays shut.
const DOOR_TRIES: u32 = 3;
/// How long a door that stays shut (locked, or the story's to open) is walked around before it is tried again.
const SHUT_AGE: Duration = Duration::from_secs(300);
/// How far above or below the way a door or a stretch may be and still be on the walker's floor.
const SAME_FLOOR: f64 = 2.5;
/// How near the ground's edge the jumper stands to jump (the jump is measured from the edge).
const TAKE_OFF: f64 = 0.8;
/// How near its landing a jumper counts as landed.
const LANDED: f64 = 2.0;
/// How long a jump is given to land before it counts as failed.
const JUMP_TIME: Duration = Duration::from_secs(4);

/// What the level's objects join and block, asked of the game once a level.
#[derive(Debug, Clone, Default)]
struct Fixtures {
    /// the level they are of
    level: String,
    /// its ladders
    links: Vec<Link>,
    /// its doors: each one's name and where it is
    doors: Vec<(String, Pos)>,
}

/// A way being followed.
#[derive(Debug, Clone)]
struct Way {
    /// the target it leads to
    target: String,
    /// where the target was when it was found
    to: Pos,
    /// the stretches still ahead
    legs: Vec<Leg>,
    /// how far from the target it ends
    short: f64,
    /// when it was found
    found: Instant,
}

/// What walking by the map remembers.
#[derive(Debug, Clone, Default)]
pub struct Chart {
    /// the maps read
    pub maps: crate::map::Maps,
    /// the level's ladders and doors
    fixtures: Fixtures,
    /// the way being followed
    way: Option<Way>,
    /// doors seen open, and when
    open: HashMap<String, Instant>,
    /// how often each closed door was tried
    tries: HashMap<String, u32>,
    /// doors that stay shut and landings of jumps that failed: where each is, and since when it is kept off
    shut: HashMap<String, (Pos, Instant)>,
    /// the host's jump under way: where it lands, and when it was ordered
    jumping: Option<(Pos, Instant)>,
}

impl Chart {
    /// Forgets the way being followed (a walk stalled, a game loaded: it is found again from where the host stands).
    pub fn forget_way(&mut self) {
        self.way = None;
    }
}

/// The distance between two positions, a difference in height counted double (the floor above is far).
fn apart(a: Pos, b: Pos) -> f64 {
    (flat_distance(a, b).powi(2) + (2.0 * (a[1] - b[1])).powi(2)).sqrt()
}

/// Where a leg ends.
fn end(leg: &Leg) -> Pos {
    match leg {
        Leg::Walk(p) | Leg::Use(_, p) | Leg::Jump(p) => *p,
    }
}

/// The floor a ladder standing at `at` leads to: the nearest one above within reach, else the nearest one below.
fn other_end(grid: &Grid, at: Pos) -> Option<Pos> {
    let (east, north) = crate::map::grid::place_of(at[0], at[2]);
    let span = (LADDER_REACH / crate::map::grid::CELL).ceil() as i32;
    let mut above: Option<Pos> = None;
    let mut below: Option<Pos> = None;
    for de in -span..=span {
        for dn in -span..=span {
            for k in 0..grid.floors(east + de, north + dn).len() {
                let p = grid.position((east + de, north + dn, k as u8));
                if flat_distance(p, at) > LADDER_REACH {
                    continue;
                }
                let rise = p[1] - at[1];
                // (The lowest floor above, the highest below; of those the nearest.)
                let better = |old: &Option<Pos>, up: bool| {
                    old.is_none_or(|o| {
                        let closer_height = if up { p[1] < o[1] - 0.5 } else { p[1] > o[1] + 0.5 };
                        closer_height || ((p[1] - o[1]).abs() <= 0.5 && flat_distance(p, at) < flat_distance(o, at))
                    })
                };
                if rise > LADDER_RISE && better(&above, true) {
                    above = Some(p);
                } else if rise < -LADDER_RISE && better(&below, false) {
                    below = Some(p);
                }
            }
        }
    }
    above.or(below)
}

/// Asks the game which of the level's objects are ladders and doors, and where they are.
fn fixtures(player: &Player, map: &LevelMap, level: &str) -> Result<Fixtures, BridgeError> {
    let named = |word: &str| -> Vec<String> { map.objects.iter().filter(|o| o.name.to_ascii_lowercase().contains(word)).map(|o| o.id()).collect() };
    let ladders = named("ladder");
    let doors = named("door");
    let mut asks = Vec::new();
    for id in ladders.iter().chain(&doors) {
        asks.push(json!({ "query": "GetPosition", "args": [id, null, null, null] }));
        asks.push(json!({ "query": "IsLadder", "args": [id, null] }));
    }
    let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)? };
    let position = |i: usize| -> Option<Pos> {
        let a = answers.get(2 * i)?;
        let args = a.get("args").and_then(Value::as_array).filter(|_| a.get("ok").and_then(Value::as_bool) == Some(true))?;
        Some([args.get(1)?.as_f64()?, args.get(2)?.as_f64()?, args.get(3)?.as_f64()?])
    };
    let is_ladder = |i: usize| answers.get(2 * i + 1).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64) == Some(1);
    let mut out = Fixtures { level: level.to_string(), ..Fixtures::default() };
    for (i, id) in ladders.iter().enumerate() {
        let Some(at) = position(i).filter(|_| is_ladder(i)) else { continue };
        match other_end(&map.grid, at) {
            Some(far) => out.links.push(Link { item: id.clone(), low: at, high: far }),
            None => log_warning!(LOG, "the ladder {id} at {at:?} leads to no floor the map knows"),
        }
    }
    for (i, id) in doors.iter().enumerate() {
        if let Some(at) = position(ladders.len() + i).filter(|_| !is_ladder(ladders.len() + i)) {
            out.doors.push((id.clone(), at));
        }
    }
    log_info!(LOG, "{level}: {} ladders and {} doors on the map", out.links.len(), out.doors.len());
    Ok(out)
}

/// The map of the level `who` is in, read when first asked for (None: the game's files give none).
fn map_here(player: &mut Player, who: &str) -> Result<Option<(String, Arc<LevelMap>)>, BridgeError> {
    let level = match player.state.level.clone() {
        Some(l) => l,
        None => match player.bridge.region(who)? {
            Some(l) => l,
            None => return Ok(None),
        },
    };
    Ok(player.travel.chart.maps.of(&level).map(|map| (level, map)))
}

/// Whether the straight line between two spots is ground all the way on the map of the level read last; None when
/// there is no map or a spot is off it.
pub fn clear(player: &Player, from: Pos, to: Pos) -> Option<bool> {
    let map = player.travel.chart.maps.peek(&player.travel.chart.fixtures.level)?;
    let (a, b) = (map.grid.nearest(from, 3.0)?, map.grid.nearest(to, 3.0)?);
    Some(map.grid.clear(a, b))
}

/// The map of the level `who` is in, its ladders and doors asked of the game when the level is new (what was learnt
/// of the last level's doors and jumps is dropped). None when the game's files give no map.
fn ready(player: &mut Player, who: &str) -> Result<Option<Arc<LevelMap>>, BridgeError> {
    let Some((level, map)) = map_here(player, who)? else { return Ok(None) };
    if player.travel.chart.fixtures.level != level {
        player.travel.chart.fixtures = fixtures(player, &map, &level)?;
        player.travel.chart.way = None;
        player.travel.chart.open.clear();
        player.travel.chart.tries.clear();
        player.travel.chart.shut.clear();
        player.travel.chart.jumping = None;
    }
    player.travel.chart.shut.retain(|_, (_, since)| since.elapsed() < SHUT_AGE);
    Ok(Some(map))
}

/// The spots the way keeps off now: doors that stay shut, landings of jumps that failed.
fn kept_off(player: &Player) -> Vec<Pos> {
    player.travel.chart.shut.values().map(|(at, _)| *at).collect()
}

/// How far from `to` the map's way from `from` ends, for `who`: about nothing when a walk (with its ladders and
/// jumps) leads there, a long way when none does (an island, a cellar entered through a door that is no walk). None
/// when the level has no map or the walker stands off it.
pub fn short_of(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<Option<f64>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(None) };
    Ok(route(&map.grid, from, to, &player.travel.chart.fixtures.links, &kept_off(player)).map(|way| way.short))
}

/// Makes `who` jump to `landing` (the jump every character has: a player's click on the far side of a gap).
fn jump(player: &mut Player, who: &str, landing: Pos) -> Result<bool, BridgeError> {
    player.bridge.call("UseSpellAtPosition", &[json!(who), json!("Projectile_Jump"), json!(landing[0]), json!(landing[1]), json!(landing[2]), json!(0)])
}

/// The farthest spot of `walk` (cells of a way, in order) that `here` has a straight line of ground to, else the
/// first.
fn farthest_clear(grid: &Grid, here: crate::map::grid::Node, walk: &[Pos]) -> Option<Pos> {
    walk.iter().rev().find(|p| grid.nearest(**p, 1.0).is_some_and(|n| grid.clear(here, n))).or(walk.first()).copied()
}

/// Orders `who` (a party member left behind) the next stretch of the map's way to `to`: a walk of a hop at most, a
/// jump, a ladder (the doors on the way are the host's to open). None when the level has no map or `who` stands off
/// it; Some(false) when the map shows no way on.
pub fn lead(player: &mut Player, who: &str, to: Pos) -> Result<Option<bool>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(None) };
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    let Some(here) = map.grid.nearest(from, 4.0) else { return Ok(None) };
    let Some(found) = route(&map.grid, from, to, &player.travel.chart.fixtures.links, &kept_off(player)) else { return Ok(None) };
    match found.legs.first() {
        None => Ok(Some(false)),
        Some(Leg::Use(ladder, _)) => player.bridge.climb(who, ladder, "bg3bot_climb").map(Some),
        Some(Leg::Jump(landing)) => jump(player, who, *landing).map(Some),
        Some(Leg::Walk(_)) => {
            let walk: Vec<Pos> = found.legs.iter().take_while(|l| matches!(l, Leg::Walk(_))).map(end).take_while(|p| flat_distance(*p, from) <= HOP).collect();
            match farthest_clear(&map.grid, here, &walk) {
                Some(spot) => player.bridge.move_to(who, spot, "Run", "bg3bot_follow").map(Some),
                None => Ok(Some(false)),
            }
        }
    }
}

/// The spot `reach` metres along the map's way from `who` to `to` (a fight's walk nearer an enemy: round the corner
/// where the straight line is a wall); None when the level has no map, `who` stands off it, or the way starts with a
/// jump or a climb.
pub fn approach(player: &mut Player, who: &str, to: Pos, reach: f64) -> Result<Option<Pos>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(None) };
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    let Some(found) = route(&map.grid, from, to, &player.travel.chart.fixtures.links, &kept_off(player)) else { return Ok(None) };
    let (mut walked, mut last, mut spot) = (0.0, from, None);
    for p in found.legs.iter().take_while(|l| matches!(l, Leg::Walk(_))).map(end) {
        walked += flat_distance(last, p);
        if walked > reach {
            break;
        }
        (last, spot) = (p, Some(p));
    }
    Ok(spot)
}

/// Whether a door is closed (one seen open a moment ago is not asked about again).
fn closed(player: &mut Player, door: &str) -> Result<bool, BridgeError> {
    if player.travel.chart.open.get(door).is_some_and(|t| t.elapsed() < DOOR_AGE) {
        return Ok(false);
    }
    if player.bridge.is("IsOpened", door)? {
        player.travel.chart.open.insert(door.to_string(), Instant::now());
        player.travel.chart.tries.remove(door);
        return Ok(false);
    }
    Ok(true)
}

/// Orders `who` (the host) the next stretch of the way to `target` at `to` on the level's map: a walk of a hop at
/// most, a door opened, a ladder taken. None when the level has no map (the walking feels its way); Some(false) when
/// the map shows no way on from where the host stands.
pub fn hop(player: &mut Player, who: &str, from: Pos, to: Pos, target: &str, name: &str) -> Result<Option<bool>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(None) };
    if let Some((landing, when)) = player.travel.chart.jumping {
        if flat_distance(from, landing) <= LANDED {
            player.travel.chart.jumping = None;
        } else if when.elapsed() < JUMP_TIME {
            return Ok(Some(true));
        } else {
            // It did not land: too far for the jumper, or something the map does not know is in the way.
            log_info!(LOG, "{name}: the jump to {landing:?} did not land: going another way");
            player.travel.chart.jumping = None;
            player.travel.chart.shut.insert(format!("jump {:.1} {:.1} {:.1}", landing[0], landing[1], landing[2]), (landing, Instant::now()));
            player.travel.chart.way = None;
        }
    }
    let Some(here) = map.grid.nearest(from, 4.0) else {
        // The host stands where the map has no ground (a ledge, a lift): the walking feels its way from here.
        return Ok(None);
    };
    // The way: found afresh when there is none for this target, it grew old, the target moved or the host left it.
    let stale = player
        .travel
        .chart
        .way
        .as_ref()
        .is_none_or(|w| w.target != target || w.found.elapsed() > WAY_AGE || flat_distance(w.to, to) > 2.0 || w.legs.is_empty() || w.legs.iter().all(|l| apart(end(l), from) > OFF_WAY));
    if stale {
        let Some(found) = route(&map.grid, from, to, &player.travel.chart.fixtures.links, &kept_off(player)) else { return Ok(None) };
        let length: f64 = std::iter::once(from).chain(found.legs.iter().map(end)).collect::<Vec<Pos>>().windows(2).map(|w| flat_distance(w[0], w[1])).sum();
        log_info!(LOG, "{name}: a way of {length:.0} m on the map, ending {:.0} m from {target}", found.short);
        player.travel.chart.way = Some(Way { target: target.to_string(), to, legs: found.legs, short: found.short, found: Instant::now() });
    }
    let Some(way) = player.travel.chart.way.clone() else { return Ok(None) };
    // The stretches behind the host are done with: the way goes on after the one nearest it (a ladder's far end is
    // nearest only once the climb is done; a host still on its way up is told to climb again).
    let nearest = (0..way.legs.len()).min_by(|&a, &b| apart(end(&way.legs[a]), from).total_cmp(&apart(end(&way.legs[b]), from))).unwrap_or(0);
    let climbing = matches!(way.legs[nearest], Leg::Use(..)) && apart(end(&way.legs[nearest]), from) > LADDER_USE;
    let ahead = &way.legs[if climbing { nearest } else { (nearest + 1).min(way.legs.len()) }..];
    let Some(first) = ahead.first() else {
        log_info!(LOG, "{name}: the map's way ends here, {:.0} m from {target}", way.short);
        return Ok(Some(false));
    };
    if let Leg::Use(ladder, top) = first {
        log_info!(LOG, "{name}: {who} takes the ladder {ladder}");
        player.bridge.climb(who, ladder, "bg3bot_climb")?;
        player.travel.walk = Some(Walk { to: *top, last: from, moved: Instant::now(), looked: Instant::now(), leap: true, ordered: Instant::now() });
        return Ok(Some(true));
    }
    if let Leg::Jump(landing) = first {
        // From the ground's very edge (the cell the jump was measured from): walked up to first.
        let edge = if climbing || nearest >= way.legs.len() { from } else { end(&way.legs[nearest]) };
        if flat_distance(edge, from) > TAKE_OFF {
            player.bridge.move_to(who, edge, "Run", "bg3bot_walk")?;
            player.travel.walk = Some(Walk { to: edge, last: from, moved: Instant::now(), looked: Instant::now(), leap: false, ordered: Instant::now() });
            return Ok(Some(true));
        }
        log_info!(LOG, "{name}: {who} jumps the gap to {landing:?} ({:.1} m)", flat_distance(from, *landing));
        jump(player, who, *landing)?;
        player.travel.chart.jumping = Some((*landing, Instant::now()));
        player.travel.walk = Some(Walk { to: *landing, last: from, moved: Instant::now(), looked: Instant::now(), leap: true, ordered: Instant::now() });
        return Ok(Some(true));
    }
    // The walk ahead: the cells up to the next ladder, a hop at most from the host.
    let walk: Vec<Pos> = ahead.iter().take_while(|l| matches!(l, Leg::Walk(_))).map(end).take_while(|p| flat_distance(*p, from) <= HOP).collect();
    if walk.is_empty() {
        // (A ladder's end right ahead, a step off the way: the next order takes it.)
        if let Some(Leg::Use(ladder, top)) = ahead.iter().find(|l| matches!(l, Leg::Use(..))) {
            if flat_distance(end(&ahead[0]), from) <= LADDER_USE * 2.0 {
                log_info!(LOG, "{name}: {who} takes the ladder {ladder}");
                player.bridge.climb(who, ladder, "bg3bot_climb")?;
                player.travel.walk = Some(Walk { to: *top, last: from, moved: Instant::now(), looked: Instant::now(), leap: true, ordered: Instant::now() });
                return Ok(Some(true));
            }
        }
        return Ok(Some(false));
    }
    // A closed door on the walk ahead: opened from beside it, walked up to first when it is farther off.
    let mut limit = walk.len();
    for (door, at) in player.travel.chart.fixtures.doors.clone() {
        let Some(first_near) = walk.iter().position(|p| flat_distance(*p, at) <= DOOR_ON_WAY && (p[1] - at[1]).abs() <= SAME_FLOOR) else { continue };
        if player.travel.chart.shut.contains_key(&door) || !closed(player, &door)? {
            continue;
        }
        if flat_distance(from, at) <= DOOR_REACH {
            let tries = player.travel.chart.tries.entry(door.clone()).or_insert(0);
            *tries += 1;
            if *tries > DOOR_TRIES || player.bridge.is("IsLocked", &door)? {
                // Locked, or the story's to open: the way goes round it (or ends before it) for a while.
                log_info!(LOG, "{name}: the door {door} stays shut: going another way");
                player.travel.chart.tries.remove(&door);
                player.travel.chart.shut.insert(door, (at, Instant::now()));
                player.travel.chart.way = None;
                return Ok(Some(false));
            }
            log_info!(LOG, "{name}: {who} opens the door {door}");
            player.bridge.use_item(who, &door, "bg3bot_door")?;
            return Ok(Some(true));
        }
        limit = limit.min(first_near);
    }
    // The farthest cell of the walk the host can walk straight to.
    let Some(spot) = farthest_clear(&map.grid, here, &walk[..limit.max(1)]) else { return Ok(Some(false)) };
    if player.travel.walk.is_some_and(|w| flat_distance(w.to, spot) < super::travel::SAME_SPOT) {
        // (Already on its way there: nothing new to order.)
        return Ok(Some(true));
    }
    player.travel.say(format!("{name}: walking towards {target} by the map ({:.0} m to go)", flat_distance(from, to)));
    player.bridge.move_to(who, spot, "Run", "bg3bot_walk")?;
    player.travel.walk = Some(Walk { to: spot, last: from, moved: Instant::now(), looked: Instant::now(), leap: false, ordered: Instant::now() });
    Ok(Some(true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ladder_leads_to_the_next_floor_up_or_else_down() {
        // A hold at 2 m, a deck at 12 m over it, and a mast top at 30 m.
        let mut cells: Vec<(i32, i32, f32)> = Vec::new();
        for i in 0..8 {
            for j in 0..8 {
                cells.extend([(i, j, 2.0), (i, j, 12.0), (i, j, 30.0)]);
            }
        }
        let grid = Grid::of(cells);
        let up = other_end(&grid, [2.25, 2.1, 2.25]).unwrap();
        assert_eq!(up, [2.25, 12.0, 2.25], "from the hold: the deck, right above, not the mast top");
        let top = other_end(&grid, [2.25, 30.2, 2.25]).unwrap();
        assert_eq!(top[1], 12.0, "from the top: the floor below");
        assert_eq!(other_end(&Grid::of(vec![(0, 0, 5.0)]), [0.25, 5.0, 0.25]), None, "one floor: no ladder's end");
    }
}
