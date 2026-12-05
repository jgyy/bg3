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
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::map::grid::Grid;
use crate::map::route::{route_for, Leg, Link, MAX_JUMP};
use crate::map::LevelMap;
use crate::play::Player;
use crate::{log_debug, log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.chart");

/// How far from a ladder the floor it leads to is looked for.
const LADDER_REACH: f64 = 3.0;
/// How much higher or lower than a ladder's own end its other end is at least.
const LADDER_RISE: f64 = 1.5;
/// How near the way a closed door must be to be in it.
const DOOR_ON_WAY: f64 = 2.5;
/// How close the host walks to a door before opening it.
const DOOR_REACH: f64 = 3.0;
/// How close to a ladder's end the host is to use it.
const LADDER_USE: f64 = 2.0;
/// How long a climb ordered is left to end before its ladder is used again.
const CLIMB_TIME: Duration = Duration::from_secs(5);
/// How many times one walker takes one ladder within [`CLIMBS_WITHIN`].
const CLIMBS_MOST: usize = 3;
/// How long a ladder taken counts against [`CLIMBS_MOST`].
const CLIMBS_WITHIN: Duration = Duration::from_secs(150);
/// How long a way found is followed before it is found again.
const WAY_AGE: Duration = Duration::from_secs(30);
/// How far off its way the host may be before the way is found again.
const OFF_WAY: f64 = 4.0;
/// How long a door found open is taken to stay open.
const DOOR_AGE: Duration = Duration::from_secs(20);
/// What a door that no hand opens has in its name.
const SECRET_DOOR: &str = "SecretDoor";
/// How far short of its target the map's way for one who is led may end before the engine's own way is taken.
const LED_SHORT: f64 = 3.0;
/// How far short of its target the map's way for one who is led may end for the last steps to be walked straight on.
const LED_STRAIGHT: f64 = 8.0;
/// How near its end one who is led stands when the map's way is used up.
const WAY_USED_UP: f64 = 2.5;
/// What the things that set off a level's traps have in their names.
const TRAPS: [&str; 2] = ["PressurePlate", "GasPit"];
/// What the level's secret doors and walls have in their names.
const SECRET: &str = "Secret";
/// How near the walker a secret door or wall is minded, in metres.
const SECRETS_NEAR: f64 = 90.0;
/// How far a watcher sees one who hides, in metres.
const SIGHT: f64 = 13.0;
/// How far to either side of where it looks a watcher sees, in degrees.
const SIGHT_SIDE: f64 = 70.0;
/// How near a watcher anyone is seen, whichever way it looks.
const SIGHT_NEAR: f64 = 4.0;
/// How far a watcher walks on before the one who hides has taken its next step.
const WATCHER_STRIDE: f64 = 3.0;
/// The longest step past watchers, in metres.
const STALK: f64 = 5.0;
/// What the game calls a spot where nothing hides who stands there.
const CLEAR: &str = "Clear";
/// How far around the two ends of a walk past watchers the ground is asked about its light, in metres.
const LIT_MARGIN: f64 = 12.0;
/// The most metres either way the ground is asked about its light.
const LIT_SPAN: usize = 90;
/// How near a lit spot a cell is lit itself (the spots are a metre apart).
const LIT_NEAR: f64 = 0.8;
/// How far short of its target a way in the dark may end and still be the way taken.
const DARK_SHORT: f64 = 3.5;
/// How far from a step through the light every watcher has to be, whichever way it looks.
const LIT_BERTH: f64 = 9.0;
/// How far around the walker lit spots are not kept off (the light it stands in is left through itself).
const OWN_LIGHT: f64 = 7.0;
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
    /// its secret doors and walls (no hand opens them: a device somewhere does, and they may move): their names
    secrets: Vec<String>,
    /// where its traps are set off (pressure plates, the pits of gas and grease)
    traps: Vec<Pos>,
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
    /// the ladders taken of late: who took which, and when
    climbs: Vec<(String, String, Instant)>,
    /// who must not see the host on the walk under way (none: nobody)
    pub watchers: Vec<Watcher>,
    /// the lit spots between the host and the target it walks to past watchers (the target, then the spots)
    lit: Option<(String, Vec<Pos>)>,
    /// how far each walker asked about jumps now, and when it was asked
    leaps: HashMap<String, (Instant, f64)>,
}

/// One who watches: where it stands and which way it looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Watcher {
    /// where it stands
    pub at: Pos,
    /// which way it looks, in degrees about the height's axis (0: towards lesser norths; 90: towards lesser easts)
    pub yaw: f64,
}

impl Watcher {
    /// Whether the watcher sees a spot from where it stands, or from where it will stand a stride on: within its
    /// sight and to no more than seventy degrees of where it looks with nothing of the map in between, or right by
    /// it whichever way it looks.
    pub fn sees(&self, grid: &Grid, spot: Pos) -> bool {
        let ahead = [-self.yaw.to_radians().sin(), -self.yaw.to_radians().cos()];
        [0.0, WATCHER_STRIDE].iter().any(|stride| {
            let eye = [self.at[0] + ahead[0] * stride, self.at[1], self.at[2] + ahead[1] * stride];
            let (dx, dz) = (spot[0] - eye[0], spot[2] - eye[2]);
            let d = (dx * dx + dz * dz).sqrt();
            if (spot[1] - eye[1]).abs() > SAME_FLOOR || d > SIGHT {
                return false;
            }
            if d <= SIGHT_NEAR {
                return true;
            }
            let in_view = (dx * ahead[0] + dz * ahead[1]) / d >= SIGHT_SIDE.to_radians().cos();
            in_view && grid.nearest(eye, 2.0).zip(grid.nearest(spot, 2.0)).is_none_or(|(a, b)| grid.clear(a, b))
        })
    }
}

/// The lit spots of the ground between two positions, a metre apart, at the first one's height (the game tells of
/// each spot how well it hides who stands there: in the clear, nothing does).
fn lit(player: &Player, from: Pos, to: Pos) -> Result<Vec<Pos>, BridgeError> {
    let (west, east) = (from[0].min(to[0]) - LIT_MARGIN, from[0].max(to[0]) + LIT_MARGIN);
    let (south, north) = (from[2].min(to[2]) - LIT_MARGIN, from[2].max(to[2]) + LIT_MARGIN);
    let (wide, deep) = (((east - west).ceil() as usize).min(LIT_SPAN), ((north - south).ceil() as usize).min(LIT_SPAN));
    let spots: Vec<Pos> = (0..wide).flat_map(|i| (0..deep).map(move |j| [west + i as f64 + 0.25, from[1], south + j as f64 + 0.25])).collect();
    let mut out = Vec::new();
    for chunk in spots.chunks(200) {
        let asks: Vec<Value> = chunk.iter().map(|p| json!({ "query": "GetObscuredStateAtPosition", "args": [p[0], p[1], p[2], null] })).collect();
        let answers = player.bridge.batch(&asks)?;
        for (spot, answer) in chunk.iter().zip(&answers) {
            if answer.pointer("/args/3").and_then(Value::as_str) == Some(CLEAR) {
                out.push(*spot);
            }
        }
    }
    Ok(out)
}

/// Where each of `names` stands and looks now (those the game does not place are left out).
pub fn watchers(player: &Player, names: &[&str]) -> Result<Vec<Watcher>, BridgeError> {
    let mut out = Vec::new();
    for name in names {
        let turned = player.bridge.query("GetRotation", &[json!(name), serde_json::Value::Null, serde_json::Value::Null, serde_json::Value::Null])?;
        if let (Some(at), Some(yaw)) = (player.bridge.position(name)?, turned.and_then(|a| a.get(2).and_then(serde_json::Value::as_f64))) {
            out.push(Watcher { at, yaw });
        }
    }
    Ok(out)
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

/// The climbs no file of the game lists among a level's objects (a rock face, the rubble of a fallen floor: scenery
/// a character climbs as the game's own path-finding takes it): the level, the foot and the head of each, both
/// places the game was seen to walk a character between.
const CLIMBS: [(&str, Pos, Pos); 2] = [
    // (The Gauntlet of Shar: from the hall of the trials down the broken floor to a ledge, and from that ledge
    // down into the chamber of the rats under it.)
    ("SCL_Main_A", [-721.2, -38.3, -749.1], [-732.8, -20.7, -752.3]),
    ("SCL_Main_A", [-716.5, -48.1, -731.5], [-714.1, -38.3, -741.9]),
];

/// The gates whose ground the level's grid leaves out (the gate stands on it, shut, in the game's files): the
/// level, the gate, and the two spots either side of it between which a character walks while it stands open.
const GATES: [(&str, &str, Pos, Pos); 1] = [
    // (The Emerald Grove's, opened by its keepers once the goblin raid is driven off.)
    ("WLD_Main_A", "S_DEN_Gate_567055bf-ffeb-4236-8a61-e53877397fde", [208.75, 24.6, 435.75], [208.25, 24.7, 439.25]),
];

/// The doors that lead to a part of a level no ground joins to the rest (the game sets whoever uses one down by its
/// twin, as it does a player who clicks it): the level, the door, its twin, and the ground before each.
const PASSAGES: [(&str, &str, &str, Pos, Pos); 1] = [
    // (The goblins' temple: from its hall to the worg pens and the prison beyond them.)
    ("WLD_Main_A", "S_GOB_WolfPens_Entrance_c7d9a571-9c25-4da3-a3b5-ee9dd582cec1", "S_GOB_WolfPens_Exit_67d8b37a-4e5e-4548-b35c-785b7f504038", [341.25, 41.1, 31.25], [392.75, 38.4, -64.25]),
];

/// Takes `who` over a link of the way: up or down a ladder by using it, over a climb without one by walking on to
/// its other end (the game's own path between the two takes the climb), through a gate by walking on likewise,
/// while it stands open (through a shut one the engine has no path, and would put the walker there at once), and
/// through a passage by using its door.
fn take(player: &Player, who: &str, ladder: &str, far: Pos) -> Result<bool, BridgeError> {
    if ladder.is_empty() {
        return super::travel::walk_to(player, who, far, "bg3bot_walk");
    }
    if GATES.iter().any(|g| g.1 == ladder) {
        return Ok(player.bridge.is("IsOpened", ladder)? && super::travel::walk_to(player, who, far, "bg3bot_walk")?);
    }
    if let Some(passage) = PASSAGES.iter().find(|p| p.1 == ladder) {
        // (The door of the two on the walker's side: used, it sets the walker down by the other.)
        let (here, there) = (player.bridge.distance(who, passage.1)?, player.bridge.distance(who, passage.2)?);
        let door = if there.unwrap_or(f64::MAX) < here.unwrap_or(f64::MAX) { passage.2 } else { passage.1 };
        return player.bridge.climb(who, door, "bg3bot_climb");
    }
    player.bridge.climb(who, ladder, "bg3bot_climb")
}

/// Takes `who` over a link as [`take`] does, but a ladder (or a passage's door) only once a climb: used again while
/// the climber is still on it, the game takes it straight back the way it came, up and down for as long as the
/// order is repeated. So a climb ordered is left [`CLIMB_TIME`] to end (true: under way), and a walker that has
/// taken one ladder [`CLIMBS_MOST`] times within [`CLIMBS_WITHIN`] is going back and forth between two things on
/// two floors: the ladder is not taken again for now (false: no way on, and what was walked to is left).
fn climb(player: &mut Player, who: &str, ladder: &str, far: Pos, name: &str) -> Result<bool, BridgeError> {
    if ladder.is_empty() || GATES.iter().any(|g| g.1 == ladder) {
        return take(player, who, ladder, far);
    }
    let climbs = &mut player.travel.chart.climbs;
    climbs.retain(|(_, _, at)| at.elapsed() < CLIMBS_WITHIN);
    let mine: Vec<Instant> = climbs.iter().filter(|(w, l, _)| same(w, who) && l == ladder).map(|(_, _, at)| *at).collect();
    if mine.last().is_some_and(|at| at.elapsed() < CLIMB_TIME) {
        return Ok(true);
    }
    if mine.len() >= CLIMBS_MOST {
        log_info!(LOG, "{name}: {who} has taken the {ladder} {} times of late: not again for now (no going up and down it)", mine.len());
        return Ok(false);
    }
    climbs.push((who.to_string(), ladder.to_string(), Instant::now()));
    let height = player.bridge.position(who)?.map_or(f64::NAN, |p| p[1]);
    log_info!(LOG, "{name}: {who} takes the {ladder} (from a height of {height:.1} to one of {:.1})", far[1]);
    take(player, who, ladder, far)
}

/// Asks the game which of the level's objects are ladders and doors, and where they are.
fn fixtures(player: &Player, map: &LevelMap, level: &str) -> Result<Fixtures, BridgeError> {
    let named = |word: &str| -> Vec<String> { map.objects.iter().filter(|o| o.name.to_ascii_lowercase().contains(word)).map(|o| o.id()).collect() };
    let ladders = named("ladder");
    // (A button or a lever that works doors is none itself, nor is a gate's mechanism. A gate is a door: the
    // Emerald Grove's stands across the only way in.)
    let mut doors: Vec<String> = named("door").into_iter().chain(named("gate")).filter(|id| !["Button", "Lever", "Mechanism", "BOOK_", "Key"].iter().any(|w| id.contains(w))).collect();
    doors.sort();
    doors.dedup();
    let traps: Vec<String> = map.objects.iter().filter(|o| TRAPS.iter().any(|w| o.name.contains(w))).map(|o| o.id()).collect();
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
    out.links.extend(CLIMBS.iter().filter(|c| c.0 == level).map(|c| Link { item: String::new(), low: c.1, high: c.2 }));
    out.links.extend(GATES.iter().filter(|g| g.0 == level).map(|g| Link { item: g.1.to_string(), low: g.2, high: g.3 }));
    out.links.extend(PASSAGES.iter().filter(|p| p.0 == level).map(|p| Link { item: p.1.to_string(), low: p.3, high: p.4 }));
    for (i, id) in doors.iter().enumerate() {
        if let Some(at) = position(ladders.len() + i).filter(|_| !is_ladder(ladders.len() + i)) {
            out.doors.push((id.clone(), at));
        }
    }
    if !traps.is_empty() {
        let asks: Vec<Value> = traps.iter().map(|id| json!({ "query": "GetPosition", "args": [id, null, null, null] })).collect();
        for answer in player.bridge.batch(&asks)? {
            if let Some(at) = (1..4).map(|k| answer.pointer(&format!("/args/{k}")).and_then(Value::as_f64)).collect::<Option<Vec<f64>>>() {
                out.traps.push([at[0], at[1], at[2]]);
            }
        }
    }
    out.secrets = map
        .objects
        .iter()
        .filter(|o| o.name.contains(SECRET) && [SECRET_DOOR, "Wall"].iter().any(|w| o.name.contains(w)) && !["Button", "Lever"].iter().any(|w| o.name.contains(w)))
        .map(|o| o.id())
        .collect();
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

/// The level read last and those of its objects whose names hold one of `words` (none when there is no map).
pub fn objects_named(player: &Player, words: &[&str]) -> (String, Vec<String>) {
    let level = player.travel.chart.fixtures.level.clone();
    let found = player.travel.chart.maps.peek(&level).map(|map| map.objects.iter().filter(|o| words.iter().any(|w| o.name.contains(w))).map(|o| o.id()).collect()).unwrap_or_default();
    (level, found)
}

/// Whether a spot lies by one of the deadly spaces of the level read last (false when there is no map).
pub fn perilous(player: &Player, at: Pos) -> bool {
    player.travel.chart.maps.peek(&player.travel.chart.fixtures.level).is_some_and(|map| map.grid.perilous(at))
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

/// The spots a way from `from` to `to` keeps off: those any way does ([`kept_off`]), and past watchers the lit ones
/// too: in the light whoever a watcher looks at is seen, hidden or not (the light the walker stands in at the outset
/// aside: it has to leave it).
fn in_the_dark(player: &mut Player, from: Pos, to: Pos, target: &str, name: &str) -> Result<Vec<Pos>, BridgeError> {
    let mut off = kept_off(player);
    if !player.travel.chart.watchers.is_empty() {
        if player.travel.chart.lit.as_ref().is_none_or(|(of, _)| of != target) {
            let lit = lit(player, from, to)?;
            log_info!(LOG, "{name}: {} lit spots between here and {target}: the way keeps to the dark", lit.len());
            player.travel.chart.lit = Some((target.to_string(), lit));
        }
        let spots: Vec<Pos> = player.travel.chart.lit.iter().flat_map(|(_, spots)| spots.iter().copied()).collect();
        let own = spots.iter().any(|s| flat_distance(*s, from) <= LIT_NEAR);
        off.extend(spots.iter().copied().filter(|s| !own || flat_distance(*s, from) > OWN_LIGHT));
    }
    Ok(off)
}

/// Notes the secret doors and walls near `from` that stand shut across a way the map shows open (where each stands
/// now: some slide): the way keeps off them until whatever opens them has.
fn shut_secrets(player: &mut Player, from: Pos) -> Result<(), BridgeError> {
    let names = player.travel.chart.fixtures.secrets.clone();
    if names.is_empty() {
        return Ok(());
    }
    let asks: Vec<Value> = names.iter().flat_map(|id| [json!({ "query": "GetPosition", "args": [id, null, null, null] }), json!({ "query": "IsOpened", "args": [id, null] })]).collect();
    let answers = player.bridge.batch(&asks)?;
    for (i, id) in names.iter().enumerate() {
        let at = (1..4).map(|k| answers.get(2 * i).and_then(|a| a.pointer(&format!("/args/{k}"))).and_then(Value::as_f64)).collect::<Option<Vec<f64>>>();
        let opened = answers.get(2 * i + 1).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64) == Some(1);
        match at {
            Some(at) if !opened && flat_distance([at[0], at[1], at[2]], from) <= SECRETS_NEAR => {
                player.travel.chart.shut.insert(id.clone(), ([at[0], at[1], at[2]], Instant::now()));
            }
            _ => {
                player.travel.chart.shut.remove(id);
            }
        }
    }
    Ok(())
}

/// The spots the way keeps off now: doors that stay shut, landings of jumps that failed, and the level's traps
/// (the plates and pits that set them off).
fn kept_off(player: &Player) -> Vec<Pos> {
    player.travel.chart.shut.values().map(|(at, _)| *at).chain(player.travel.chart.fixtures.traps.iter().copied()).collect()
}

/// How far from `to` the map's way from `from` ends, for `who`: about nothing when a walk (with its ladders and
/// jumps) leads there, a long way when none does (an island, a cellar entered through a door that is no walk). None
/// when the level has no map or the walker stands off it.
pub fn short_of(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<Option<f64>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(None) };
    let leap = leap(player, who)?;
    Ok(route_for(&map.grid, from, to, &player.travel.chart.fixtures.links, &kept_off(player), &[], leap).map(|way| way.short))
}

/// What anyone jumps, in metres, before its strength adds to it (the game's `Projectile_Jump`: a range of 4.5 m and
/// a metre for each point of the jumper's strength modifier).
const JUMP_BASE: f64 = 4.5;
/// How long what a walker was found to jump is taken to hold.
const LEAP_AGE: Duration = Duration::from_secs(5);
/// How much farther than its reach a jump may be measured (the jumper takes off a step from where it was measured).
const LEAP_SLACK: f64 = 0.6;

/// How far `who` can jump now, as the game lets a player's character jump: [`JUMP_BASE`] and its strength's
/// modifier, half of that under a heavy pack and nothing under a heavier one (see [`crate::play::pack`]), and no
/// farther than the map plans a jump. No jump is planned, nor ordered, that the walker could not make itself: the
/// story's order to jump is carried out whatever the jumper could do, and a jump it could not make sets it down
/// where it was told to land, at once, as nothing a player does.
pub(crate) fn leap(player: &mut Player, who: &str) -> Result<f64, BridgeError> {
    let key = crate::bridge::osi::guid(who).to_string();
    if let Some((at, leap)) = player.travel.chart.leaps.get(&key) {
        if at.elapsed() < LEAP_AGE {
            return Ok(*leap);
        }
    }
    let strength = player.bridge.query("GetAbility", &[json!(who), json!("Strength"), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)).unwrap_or(10);
    let reach = (JUMP_BASE + (strength - 10).div_euclid(2) as f64) * crate::play::pack::jump_share(player, who)?;
    let leap = reach.clamp(0.0, MAX_JUMP);
    player.travel.chart.leaps.insert(key, (Instant::now(), leap));
    Ok(leap)
}

/// Makes `who` jump to `landing` (the jump every character has: a player's click on the far side of a gap), where
/// it can jump that far now ([`leap`]); whether the jump was ordered.
fn jump(player: &mut Player, who: &str, landing: Pos) -> Result<bool, BridgeError> {
    let (reach, from) = (leap(player, who)?, player.bridge.position(who)?);
    if from.is_none_or(|from| flat_distance(from, landing) > reach + LEAP_SLACK) {
        log_info!(LOG, "{who} cannot jump to {landing:?} now (it jumps {reach:.1} m): no jump is ordered");
        return Ok(false);
    }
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
    shut_secrets(player, from)?;
    let off = in_the_dark(player, from, to, who, "a walk past watchers")?;
    let reach = leap(player, who)?;
    let Some(found) = route_for(&map.grid, from, to, &player.travel.chart.fixtures.links, &off, &[], reach) else { return Ok(None) };
    match found.legs.first() {
        None => Ok(Some(false)),
        Some(Leg::Use(ladder, far)) => {
            let (ladder, far) = (ladder.clone(), *far);
            climb(player, who, &ladder, far, "led").map(Some)
        }
        Some(Leg::Jump(landing)) => jump(player, who, *landing).map(Some),
        Some(Leg::Walk(_)) => {
            let walk: Vec<Pos> = found.legs.iter().take_while(|l| matches!(l, Leg::Walk(_))).map(end).take_while(|p| flat_distance(*p, from) <= HOP).collect();
            let spot = farthest_clear(&map.grid, here, &walk);
            log_debug!(LOG, "{who} is led from [{:.1}, {:.1}] to {:?} (a way of {} cells, ending {:.1} m short)", from[0], from[2], spot.map(|p| [p[0], p[2]]), found.legs.len(), found.short);
            let used_up = found.legs.last().is_none_or(|l| flat_distance(end(l), from) <= WAY_USED_UP);
            if found.short > LED_SHORT && used_up && !map.grid.perilous(from) {
                // The map's way ends here, short (the walker stands where the map has no way out: by a table the
                // engine walked it up to): the last steps straight on, where they are few and the line there is
                // one the engine can walk. (Never from afar: an order the engine has no path for it carries out
                // by setting the walker down at its end, and one left below a cliff stood beside the host at once.)
                if found.short <= LED_STRAIGHT && super::travel::walkable(player, who, from, to)? {
                    log_info!(LOG, "{who}: the map's way ends here, {:.0} m short: the last steps straight on", found.short);
                    return super::travel::walk_to(player, who, to, "bg3bot_follow").map(Some);
                }
                return Ok(Some(false));
            }
            match spot {
                Some(spot) => super::travel::walk_to(player, who, spot, "bg3bot_follow").map(Some),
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
    let jumps = leap(player, who)?;
    let Some(found) = route_for(&map.grid, from, to, &player.travel.chart.fixtures.links, &kept_off(player), &[], jumps) else { return Ok(None) };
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

/// How near the line of a walk a closed door stands to bar it.
const DOOR_BARS: f64 = 1.6;
/// How far past a door a walk must lead to go through it (a walk up to a door ends before it).
const PAST_DOOR: f64 = 0.8;

/// The closed door a walk straight from `from` to `to` would lead through, if any. No walk is ever ordered through
/// one: the engine has no path through a closed door, and an order it has no path for it carries out by putting
/// the walker there at once, through the door (a locked cell was left so, which no player could do). Asked of the
/// game afresh each time: a door may have been shut, or locked, since it was last looked at.
pub(crate) fn barred(player: &Player, from: Pos, to: Pos) -> Result<Option<String>, BridgeError> {
    let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
    let length = (dx * dx + dz * dz).sqrt();
    if length < 0.3 {
        return Ok(None);
    }
    for (door, at) in &player.travel.chart.fixtures.doors {
        if (at[1] - from[1]).abs() > SAME_FLOOR && (at[1] - to[1]).abs() > SAME_FLOOR {
            continue;
        }
        // (Where the door stands along the walk, and how far to its side.)
        let along = ((at[0] - from[0]) * dx + (at[2] - from[2]) * dz) / length;
        let aside = ((at[0] - from[0]) * dz - (at[2] - from[2]) * dx).abs() / length;
        if along < -0.3 || along > length - PAST_DOOR || aside > DOOR_BARS {
            continue;
        }
        if player.bridge.is("IsOnStage", door)? && !player.bridge.is("IsOpened", door)? {
            return Ok(Some(door.clone()));
        }
    }
    Ok(None)
}

/// Whether a door is closed (one seen open a moment ago is not asked about again).
fn closed(player: &mut Player, door: &str) -> Result<bool, BridgeError> {
    if player.travel.chart.open.get(door).is_some_and(|t| t.elapsed() < DOOR_AGE) {
        return Ok(false);
    }
    // (One the story has taken away is no door in the way: a gate that stands in for another later on.)
    if player.bridge.is("IsOpened", door)? || !player.bridge.is("IsOnStage", door)? {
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
        // (Height counted: a jump up a ledge lands barely a step off, on another floor.)
        if apart(from, landing) <= LANDED {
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
        // (Clear of the enemies the party fell to, where another way is not much longer. Past watchers the way is
        // the plain one: it is the stepping that minds them.)
        let danger = if player.travel.chart.watchers.is_empty() { super::travel::dangers(player, from)? } else { Vec::new() };
        shut_secrets(player, from)?;
        let off = in_the_dark(player, from, to, target, name)?;
        let reach = leap(player, who)?;
        let dark = route_for(&map.grid, from, to, &player.travel.chart.fixtures.links, &off, &danger, reach);
        // (Where no way leads there in the dark, the way through the light it is: crossed in one go, when no
        // watcher is near or looks.)
        let found = match dark {
            Some(way) if way.short <= DARK_SHORT || player.travel.chart.watchers.is_empty() => Some(way),
            _ => route_for(&map.grid, from, to, &player.travel.chart.fixtures.links, &kept_off(player), &danger, reach),
        };
        let Some(found) = found else { return Ok(None) };
        let length: f64 = std::iter::once(from).chain(found.legs.iter().map(end)).collect::<Vec<Pos>>().windows(2).map(|w| flat_distance(w[0], w[1])).sum();
        log_info!(LOG, "{name}: a way of {length:.0} m on the map, ending {:.0} m from {target}", found.short);
        player.travel.chart.way = Some(Way { target: target.to_string(), to, legs: found.legs, short: found.short, found: Instant::now() });
    }
    let Some(way) = player.travel.chart.way.clone() else { return Ok(None) };
    if way.legs.is_empty() {
        // (The ground nearest the target is where the host stands: nothing leads nearer.)
        log_info!(LOG, "{name}: the map's way ends here, {:.0} m from {target}", way.short);
        return Ok(Some(false));
    }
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
        if ladder.is_empty() {
            log_info!(LOG, "{name}: {who} takes the climb");
        }
        if !climb(player, who, ladder, *top, name)? {
            return Ok(Some(false));
        }
        player.travel.walk = Some(Walk { to: *top, last: from, moved: Instant::now(), looked: Instant::now(), leap: true, ordered: Instant::now() });
        return Ok(Some(true));
    }
    if let Leg::Jump(landing) = first {
        // From the ground's very edge (the cell the jump was measured from): walked up to first.
        let edge = if climbing || nearest >= way.legs.len() { from } else { end(&way.legs[nearest]) };
        if flat_distance(edge, from) > TAKE_OFF {
            super::travel::walk_to(player, who, edge, "bg3bot_walk")?;
            player.travel.walk = Some(Walk { to: edge, last: from, moved: Instant::now(), looked: Instant::now(), leap: false, ordered: Instant::now() });
            return Ok(Some(true));
        }
        if !jump(player, who, *landing)? {
            // (Planned when the walker could make it, and not to be made now: the way is found afresh, for what
            // the walker can do now.)
            player.travel.chart.way = None;
            return Ok(Some(false));
        }
        log_info!(LOG, "{name}: {who} jumps the gap to {landing:?} ({:.1} m)", flat_distance(from, *landing));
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
                if !climb(player, who, ladder, *top, name)? {
                    return Ok(Some(false));
                }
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
        // (The door walked to is the walker's own business at its end: used, with a key or without.)
        if door == target || player.travel.chart.shut.contains_key(&door) || !closed(player, &door)? {
            continue;
        }
        if flat_distance(from, at) <= DOOR_REACH {
            let tries = player.travel.chart.tries.entry(door.clone()).or_insert(0);
            *tries += 1;
            // (A secret door is no door to a hand: a device somewhere opens it, or nothing does.)
            if *tries > DOOR_TRIES || door.contains(SECRET_DOOR) || player.bridge.is("IsLocked", &door)? {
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
        // (Up to the first cell by the door: from there it is within reach.)
        limit = limit.min(first_near + 1);
    }
    // (Past watchers in short steps: each is looked at afresh. A stretch of light on the way is crossed in one step,
    // to the first dark cell past it.)
    let watchers = player.travel.chart.watchers.clone();
    let lit_spots: Vec<Pos> = if watchers.is_empty() { Vec::new() } else { player.travel.chart.lit.iter().flat_map(|(_, spots)| spots.iter().copied()).collect() };
    let lit = |p: Pos| lit_spots.iter().any(|s| flat_distance(*s, p) <= LIT_NEAR);
    let mut crossing = false;
    if !watchers.is_empty() {
        let short = walk.iter().position(|p| flat_distance(*p, from) > STALK).unwrap_or(walk.len());
        match walk[..short.min(walk.len())].iter().position(|p| lit(*p)) {
            Some(first) if !lit(from) => {
                let past = walk[first..].iter().position(|p| !lit(*p)).map_or(walk.len(), |k| first + k + 1);
                crossing = true;
                limit = limit.min(past);
            }
            _ => limit = limit.min(short),
        }
    }
    // The farthest cell of the walk the host can walk straight to.
    let Some(spot) = farthest_clear(&map.grid, here, &walk[..limit.max(1)]) else { return Ok(Some(false)) };
    let halfway = [(from[0] + spot[0]) / 2.0, spot[1], (from[2] + spot[2]) / 2.0];
    // (A watcher behind a wall is none to mind.)
    let in_sight = |w: &Watcher, p: Pos| map.grid.nearest(w.at, 2.0).zip(map.grid.nearest(p, 2.0)).is_none_or(|(a, b)| map.grid.clear(a, b));
    let near = |w: &Watcher| crossing && [spot, halfway].iter().any(|p| flat_distance(w.at, *p) <= LIT_BERTH && in_sight(w, *p));
    if crossing && watchers.iter().any(|w| near(w) || w.sees(&map.grid, spot) || w.sees(&map.grid, halfway)) {
        // A watcher looks at the step through the light ahead, or is near it: the host stays where it is, in
        // the dark, until it looks away. (In the dark it walks on, hidden: there its hiding holds.)
        player.travel.say(format!("{name}: waiting for a watcher to look away"));
        return Ok(Some(true));
    }
    if player.travel.walk.is_some_and(|w| flat_distance(w.to, spot) < super::travel::SAME_SPOT) {
        // (Already on its way there: nothing new to order.)
        return Ok(Some(true));
    }
    player.travel.say(format!("{name}: walking towards {target} by the map ({:.0} m to go)", flat_distance(from, to)));
    log_debug!(LOG, "{name}: from [{:.2}, {:.2}, {:.2}] to [{:.2}, {:.2}, {:.2}]", from[0], from[1], from[2], spot[0], spot[1], spot[2]);
    super::travel::walk_to(player, who, spot, "bg3bot_walk")?;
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
