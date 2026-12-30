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

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::travel::{Walk, HOP};
mod bridges;
mod climbing;
use bridges::{open_hop, FOLLOW_HOP, OPEN_WALL_REACH};
use climbing::jump_led;
pub(crate) use climbing::{climb, look_for_the_landing, mid_jump, off_the_lip, stalled as climb_stalled, LIFT_RING};
mod diag;
mod doors;
mod jumps;
pub(in crate::play::story) mod ladders;
mod measure;
pub(crate) mod passages;
mod watch;

use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::map::barrier::{self, Line};
use crate::map::falls;
use crate::map::grid::Grid;
use crate::map::route::{route_for, Avoid, Kept, Leg, Link, Route, FALL, KEEP_OFF, LEAP};
use crate::map::LevelMap;
use crate::play::story::walkthrough::Goal;
use crate::play::Player;
use crate::{log_debug, log_info, log_warning};
pub(crate) use diag::{pocket_of_its_own, unbar, unpen};
pub(crate) use doors::{barred, closed_door, doors_along, open_in_the_way, opening, round, stands_aside};
use doors::{closed, farthest_clear, in_height, led_spot, open_for, shut_bars, try_door};
pub(crate) use jumps::{across_a_drop, floats, jumping, leap, leap_to, off_a_perch, one_ground, over_a_gap, refused, Boost, Stretch};
pub(super) use jumps::{in_company, in_the_air};
use jumps::{jump, LONG_FALL};
pub(crate) use ladders::CHAMBER_LIP;
use ladders::{doorways, foot, other_end, CLIMBS, GATES, LEAPS};
use measure::stood_on;
pub(crate) use measure::{afoot, approach_anyhow, approach_within, climb_towards, every_way, footholds, ground, ground_about, kept_about, walks_within, walks_within_each, FOOTHOLDS, THERE};
pub(crate) use measure::{ahead, as_walked, comes_by, gets_there, walk_and_leaps, walk_there};
pub use measure::{approach, comes_back, cramped, deadly_at, on_foot, passes_by, short_of, walk_length, walked_length, walks_from, walks_from_each, walks_to, way_end, way_there, Walks};
pub(crate) use passages::{a_hole, doors_into, keys_to, leads_elsewhere, locked_into, locks_anew, passing, stood_by, try_gaps, unlock_to_use, ways_anew, TOWER_ABOVE};
use passages::{party_at, passages, usable};
pub(crate) use watch::things_by;
use watch::{lit, watched};
pub use watch::{watchers, Watcher};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.chart");

/// How near the way a closed door must be to be in it.
const DOOR_ON_WAY: f64 = 2.5;
/// How close the host walks to a door before opening it.
const DOOR_REACH: f64 = 3.0;
/// How near a door in a jump's way is opened from.
const DOOR_CLICK: f64 = 5.0;
/// How close to a ladder's end the host is to use it.
const LADDER_USE: f64 = 2.0;
/// How long a way found is followed before it is found again.
const WAY_AGE: Duration = Duration::from_secs(30);
/// How far off its way the host may be before the way is found again.
const OFF_WAY: f64 = 4.0;
/// How far short of its target the map's way for one who is led may end before the engine's own way is taken.
const LED_SHORT: f64 = 3.0;
/// How far short of its target the map's way for one who is led may end for the last steps to be walked straight on.
const LED_STRAIGHT: f64 = 8.0;
/// How near its end one who is led stands when the map's way is used up.
const WAY_USED_UP: f64 = 2.5;
/// The longest step past watchers, in metres.
const STALK: f64 = 8.0;
/// How near a lit spot a cell is lit itself (the spots are a metre apart).
const LIT_NEAR: f64 = 0.8;
/// How far short of its target a way in the dark may end and still be the way taken.
const DARK_SHORT: f64 = 3.5;
/// How far from a step through the light every watcher has to be, whichever way it looks.
const LIT_BERTH: f64 = 9.0;
/// The same for one who is led there alone: being seen costs it a walk of half a minute, no more.
const LED_BERTH: f64 = 5.0;
/// How far around the walker lit spots are not kept off (the light it stands in is left through itself).
const OWN_LIGHT: f64 = 7.0;
/// How long a door that stays shut (locked, or the story's to open) is walked around before it is tried again.
const SHUT_AGE: Duration = Duration::from_secs(300);
/// How long the spots of a jump that did not happen are kept from.
const JUMP_SHUT_AGE: Duration = Duration::from_secs(60);
/// How long those of a jump that did not happen twice are: tried again each minute, it turned the party to and fro.
const MISSED_AGE: Duration = Duration::from_secs(20 * 60);
/// How often it is looked at again which doors that lead elsewhere are locked.
const LOCKS_AGE: Duration = Duration::from_secs(20);
/// How long a door that stays shut (locked, or the story's to open) is walked around before it is tried again. and still be on the walker's floor.
const SAME_FLOOR: f64 = 2.5;
/// How near the ground's edge the jumper stands to jump (the jump is measured from the edge).
const TAKE_OFF: f64 = 1.0;
/// How much nearer the landing the ground's edge is to be than the jumper for it to step up to the edge, in metres.
const EDGE_GAIN: f64 = 0.25;
/// The shortest walk worth ordering, in metres.
const LEAST_ORDER: f64 = 2.0;
/// How near a cell of the way the host stands to have walked to it, in metres (no nearer than a jump is taken from).
const CELL_REACHED: f64 = TAKE_OFF;
/// How many times in a row the same walk is ordered from the same spot before it counts as one nobody carries out (the
/// engine has no path to the spot, or the walker is as near as it gets).
const REPEATS: u32 = 6;
/// How long the same walk is ordered from the same spot, in the game's time, before that is so (a walker takes a moment
/// to start, and a game that is saving stands still).
const REPEAT_FOR: Duration = Duration::from_secs(3);
/// The least of that in the bot's own time.
const LEAST_REPEAT: Duration = Duration::from_millis(1200);
/// How long after a save was asked for the game stands still (the walkers with it).
const SAVING: Duration = Duration::from_secs(8);
/// How near two orders' ends, and two walkers' spots, are the same.
const SAME_ORDER: f64 = 0.5;
/// How long the spots a walk went to and fro between, or was ordered in vain to, are kept off.
const LOOP_AGE: Duration = Duration::from_secs(180);
/// How long a spot that stopped walks on two visits is kept off, and how long a stop is remembered for that.
const STUCK_AGE: Duration = Duration::from_secs(45 * 60);
/// How many walks ordered of late are remembered.
const ORDERS_KEPT: usize = 16;
/// How long a spot where a jump did not land is kept from for the first time, for the second, and for one the game
/// refused outright (a wall, bars or a rail the map took for a gap: they do not go). (The first is short: Karlach's jump over the 4 m gap east of
/// the Underdark's beach, which the host had just made, came to nothing with Astarion on the landing, and for the three minutes it was kept from she
/// was sent a way of 2,800 m round and by the map while the party stood and waited, 2026-12-19. A second miss at the spot keeps it for the half hour.)
const NO_JUMP_AGE: [Duration; 3] = [Duration::from_secs(30), Duration::from_secs(1800), Duration::from_secs(12 * 3600)];
/// How near the spots of two jumps that did not land are the same.
const SAME_MISS: f64 = 6.0;
/// How far short of its target a walked way ends before jumps down are looked for.
const FALL_SHORT: f64 = 6.0;

/// What the level's objects join and block, asked of the game once a level.
#[derive(Debug, Clone, Default)]
struct Fixtures {
    /// the level they are of
    level: String,
    /// its ladders
    links: Vec<Link>,
    /// its doors: each one's name and where it is
    doors: Vec<(String, Pos)>,
    /// each door's leaf, as it stands when closed
    leaves: BTreeMap<String, Line>,
    /// the height of the floor each door stands on, where the map has one by it
    floors: BTreeMap<String, f64>,
    /// the gaps between its pieces of ground a bridge may span ([`bridges`]), and which of them the game lets a character
    /// stand along (as of when it was looked at)
    gaps: (Vec<Link>, Option<(Instant, Vec<bool>)>),
    /// when the game was last asked about every one of those gaps
    gaps_asked: Option<Instant>,
    /// which doors that lead elsewhere are locked, and when that was looked at
    locked: Option<(Instant, std::collections::BTreeSet<String>)>,
    /// those of them whose key one of the party holds
    keyed: std::collections::BTreeSet<String>,
    /// its ladders that are no more (burnt or broken in a fight) and its passages that are not there to be used, as of the last look at
    /// the locks
    gone: std::collections::BTreeSet<String>,
    /// the doors that lead elsewhere found to lead nowhere for the party, each with when (for a while: [`passages::NOWHERE_FOR`])
    nowhere: std::collections::BTreeMap<String, Instant>,
    /// its secret doors and walls (no hand opens them: a device somewhere does, and they may move): their names
    secrets: Vec<String>,
    /// where its traps are set off (pressure plates, the pits of gas and grease) and where creatures lie in wait (the brain's tentacles),
    /// each with how far about it
    traps: Vec<Kept>,
    /// its ground that is on the map and no more in the game
    lost: bridges::Lost,
    /// the gaps the game names no ground along that are tried all the same, where nothing else leads on (by their place in `gaps`), and
    /// when they were chosen
    trial: Option<(Instant, Vec<usize>)>,
}

/// A way being followed.
#[derive(Debug, Clone)]
struct Way {
    /// the target it leads to
    target: String,
    /// where the target was when it was found
    to: Pos,
    /// where the walker stood when it was found
    from: Pos,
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
    /// the target a way was searched for afresh in vain, and how many times in a row: each search found only a way that
    /// ends too far short of it (see [`Chart::finding_afresh`])
    fruitless: (String, u32),
    /// the climbs and gaps without an item that the party was ordered over again and again and got nowhere by, by the place
    /// they lead to (to a metre), and when: no way leads over them for hours (kept across runs). The ladders whose climb the
    /// game never took up too, by their names, for minutes
    pub(crate) tired: BTreeMap<String, Instant>,
    /// where the spots kept off were last let go of to get out, how often in a row, and when (see `diag::penned_in`)
    let_go: Option<(Pos, u32, Instant)>,
    /// the grounds guards watch who would jail the party (see [`watch::learn_watched`]), and when they were last asked for
    watched: watch::Watched,
    /// doors seen open, and when
    open: HashMap<String, Instant>,
    /// how often each closed door was tried, and when last
    tries: HashMap<String, (u32, Instant)>,
    /// where walks were stopped of late, and when
    halted: Vec<(Pos, Instant)>,
    /// doors that stay shut and landings of jumps that failed: where each is, and since when it is kept off
    shut: HashMap<String, (Pos, Instant)>,
    /// how the level's doors were last found to stand (see [`doors::survey`])
    survey: doors::Survey,
    /// the door that leads elsewhere the host waits at for the others, and since when
    waiting: Option<(String, Instant)>,
    /// how many times each jump's spot has been missed (by its key in `shut`)
    missed: HashMap<String, u32>,
    /// the host's jump under way: where it lands, and when it was ordered
    jumping: Option<jumps::Jumping>,
    /// the ladders taken of late: who took which, and when
    climbs: Vec<(String, String, Instant)>,
    /// when something that may work a door or a wall was last used (see [`Chart::lever_pulled`])
    worked: Option<Instant>,
    /// where each walker stood as it was last ordered over a climb or gap without an item, and that one's other end (by its guid)
    climbed_from: HashMap<String, (Pos, Pos)>,
    /// who must not see the host on the walk under way (none: nobody)
    pub watchers: Vec<Watcher>,
    /// whether the walk past them no longer waits for a watcher to look away (where being seen costs a point of damage and the
    /// walk back, as in the Soft-Step trial, and the waiting has gone on too long): the light is crossed at once
    pub bold: bool,
    /// the lit spots between the host and the target it walks to past watchers (the target, then the spots)
    lit: Option<(String, Vec<Pos>)>,
    /// how far each walker asked about jumps now, and when
    leaps: HashMap<String, (Instant, f64)>,
    /// the target the way goes to by jumps all of the party can make, how far those are, and since when
    together: Option<(String, f64, Instant)>,
    /// the longest jump over a drop the host's followers can make, when asked, and how many they are
    followers: Option<(Instant, Option<f64>, u8)>,
    /// whether anybody of the party can cast a spell for a longer jump, and when asked
    helper: Option<(Instant, bool)>,
    /// the jumps ordered of each walker from where it stands
    ordered: HashMap<String, climbing::Ordered>,
    /// who goes through a passage by itself, unlinked from the others: where it comes out, and since when
    passing: HashMap<String, (Pos, Instant)>,
    /// the walk last ordered by the map: where to, from where, how many times in a row, and since when
    repeat: Option<(Pos, Pos, u32, Instant)>,
    /// the walks ordered of late: where to, and when (the newest last)
    orders: std::collections::VecDeque<(Pos, Instant)>,
    /// where jumps did not land: the spot, when it last happened, how many times about there, and the level (the levels' grounds lie over one another)
    missed_jumps: Vec<(Pos, Instant, usize, String)>,
    /// the landings the game has said no to, and when
    no_landings: Vec<(Pos, Instant)>,
    /// the jumps the game refused of late: where to, the spots it refused each from, and when
    refusals: Vec<climbing::Refusal>,
    /// the level and the spots where one led was told a jump three times in vain: no jump is made about them for the rest of the run
    /// (not let go of with the misses, and not kept across runs)
    given_up: Vec<(String, Pos)>,
    /// when those were last lifted, for the host to get off where they penned it in
    lifted: Option<Instant>,
}

impl Chart {
    /// Forgets the way being followed (a walk stalled, a game loaded: it is found again from where the host stands).
    pub fn forget_way(&mut self) {
        self.way = None;
    }

    /// Forgets who went through which passage, and who waits at one (a game loaded: the party stands where the save has it, and a
    /// passage it took before the load took it nowhere only by the load). (The prison's stairs up, taken half a minute before a save
    /// was loaded, were found to "lead nowhere" as the host stood at their foot again, and left out of the ways: the party was shut in
    /// the prison with no way out, 2026-12-20.)
    pub fn loaded(&mut self) {
        self.climbs.clear();
        self.passing.clear();
        self.waiting = None;
        self.way = None;
    }

    /// Keeps every walk off `spot` for a while (a walk went to and fro about it, or was ordered there in vain), and
    /// finds the way again.
    pub(crate) fn keep_off(&mut self, spot: Pos) {
        // (Stopped there on an earlier visit too: kept off far longer. The party walked back to one shut gate trip after trip.)
        self.halted.retain(|(_, at)| at.elapsed() < STUCK_AGE);
        let kind = if self.halted.iter().any(|(s, at)| flat_distance(*s, spot) < 1.5 && at.elapsed() > LOOP_AGE) { "stuck" } else { "loop" };
        self.halted.push((spot, Instant::now()));
        self.shut.insert(format!("{kind} {:.1} {:.1} {:.1}", spot[0], spot[1], spot[2]), (spot, Instant::now()));
        self.way = None;
    }

    /// Notes a walk ordered to `spot`.
    fn ordered_to(&mut self, spot: Pos) {
        self.orders.push_back((spot, Instant::now()));
        while self.orders.len() > ORDERS_KEPT {
            self.orders.pop_front();
        }
    }

    /// The ends of the walks ordered within the last `within` that lie within `reach` of `at`.
    pub(crate) fn lately_ordered(&self, at: Pos, reach: f64, within: Duration) -> Vec<Pos> {
        self.orders.iter().filter(|(spot, when)| when.elapsed() <= within && flat_distance(*spot, at) <= reach).map(|(spot, _)| *spot).collect()
    }

    /// How much of the way being followed to `target` is left to walk from `from`, with what it ends short of it, in metres
    /// (None where none is followed to it). What is nearer is told by this: through a door that leads elsewhere the
    /// straight line to a target grows as the walk gets to it.
    pub(crate) fn left(&self, target: &str, from: Pos) -> Option<f64> {
        let way = self.way.as_ref().filter(|w| w.target == target)?;
        Some(measure::left_of(from, &way.legs) + way.short)
    }

    /// The spots the way being followed goes by from `from`, for the next `within` metres of it (`from` first; a door that
    /// leads elsewhere ends them).
    pub(crate) fn ahead(&self, from: Pos, within: f64) -> Vec<Pos> {
        let mut spots = vec![from];
        let Some(way) = &self.way else { return spots };
        let begin = (0..way.legs.len()).min_by(|&a, &b| apart(end(&way.legs[a]), from).total_cmp(&apart(end(&way.legs[b]), from))).unwrap_or(0);
        let (mut last, mut length) = (from, 0.0);
        for leg in &way.legs[begin..] {
            let next = end(leg);
            length += flat_distance(last, next);
            if length > within && spots.len() > 1 || matches!(leg, Leg::Use(..)) && flat_distance(last, next) > within {
                break;
            }
            spots.push(next);
            last = next;
        }
        spots
    }

    /// How far short of its target the way being followed ends, if one is.
    pub fn short(&self) -> Option<f64> {
        self.way.as_ref().map(|w| w.short)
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

/// Takes `who` over a link of the way: up or down a ladder by using it, over a climb without one by walking on to
/// its other end (the game's own path between the two takes the climb), through a gate by walking on likewise,
/// while it stands open (through a shut one the engine has no path, and would put the walker there at once), and
/// through a door that leads elsewhere by using it.
pub(super) fn take(player: &mut Player, who: &str, ladder: &str, far: Pos) -> Result<bool, BridgeError> {
    if ladder.is_empty() {
        return super::travel::walk_to(player, who, far, "bg3bot_walk");
    }
    if GATES.iter().any(|g| g.1 == ladder) {
        return Ok(!closed(player, ladder)? && super::travel::walk_to(player, who, far, "bg3bot_walk")?);
    }
    player.bridge.climb(who, ladder, "bg3bot_climb")
}

/// How near a passage's far end a move ends to be taken as through it, and how near its near end it begins (the party is
/// brought along from some way off).
const THROUGH: (f64, f64) = (10.0, 40.0);

/// Whether a move from `from` to `to` is one a door that leads elsewhere (a hatch, a mushroom ring) makes.
pub(crate) fn through_a_passage(player: &Player, from: Pos, to: Pos) -> bool {
    player.travel.chart.fixtures.links.iter().any(|l| l.one_way && flat_distance(l.high, to) <= THROUGH.0 && flat_distance(l.low, from) <= THROUGH.1)
}

/// Asks the game which of the level's objects are ladders and doors, and where they are.
fn fixtures(player: &Player, map: &LevelMap, level: &str) -> Result<Fixtures, BridgeError> {
    let named = |word: &str| -> Vec<String> { map.objects.iter().filter(|o| o.name.to_ascii_lowercase().contains(word)).map(|o| o.id()).collect() };
    // The doors, hatches and ladders that lead elsewhere, and where to: used from their side, and no doors to open on the way.
    let leading: Vec<(String, String)> = map.objects.iter().filter_map(|o| Some((o.id(), o.teleport.clone()?))).collect();
    let leads = |id: &String| leading.iter().any(|(door, _)| door == id);
    let ladders: Vec<String> = named("ladder").into_iter().filter(|id| !leads(id)).collect();
    // (A button or a lever that works doors is none itself, nor is a gate's mechanism. A gate is a door: the
    // Emerald Grove's stands across the only way in.)
    let mut doors: Vec<String> = map.objects.iter().filter(|o| doors::is_called_one(&o.name)).map(|o| o.id()).collect();
    doors.retain(|id| !leads(id) && !passages::story_way(id));
    // (And the doors the story alone names: nothing is walked through that the game stands in the way.)
    doors.extend(doors::unlisted(player, map, level)?);
    // (And what is listed as a gate though its name says no door.)
    doors.extend(GATES.iter().filter(|g| g.0 == level).map(|g| g.1.to_string()));
    doors.sort();
    doors.dedup();
    doors::leave_slid(player, &mut doors)?;
    let mut asks = Vec::new();
    for id in ladders.iter().chain(&doors) {
        asks.push(json!({ "query": "GetPosition", "args": [id, null, null, null] }));
        asks.push(json!({ "query": "IsLadder", "args": [id, null] }));
        asks.push(json!({ "query": "GetRotation", "args": [id, null, null, null] }));
    }
    let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)? };
    let position = |i: usize| -> Option<Pos> {
        let a = answers.get(3 * i)?;
        let args = a.get("args").and_then(Value::as_array).filter(|_| a.get("ok").and_then(Value::as_bool) == Some(true))?;
        Some([args.get(1)?.as_f64()?, args.get(2)?.as_f64()?, args.get(3)?.as_f64()?])
    };
    // (What each ladder is made as, which tells how high it is where its story name does not.)
    let made: Vec<Value> = ladders.iter().map(|id| json!({ "query": "GetTemplate", "args": [id, null] })).collect();
    let made = if made.is_empty() { Vec::new() } else { player.bridge.batch(&made)? };
    let is_ladder = |i: usize| answers.get(3 * i + 1).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64) == Some(1);
    let yaw = |i: usize| answers.get(3 * i + 2).and_then(|a| a.pointer("/args/2")).and_then(Value::as_f64);
    let mut out = Fixtures { level: level.to_string(), ..Fixtures::default() };
    for (i, id) in ladders.iter().enumerate() {
        let Some(at) = position(i).filter(|_| is_ladder(i)) else { continue };
        let template = made.get(i).and_then(|a| a.pointer("/args/1")).and_then(Value::as_str).unwrap_or_default();
        match other_end(&map.grid, at, &format!("{id}_{template}")) {
            Some(far) => out.links.push(Link { item: id.clone(), low: foot(&map.grid, at, far), high: far, one_way: false }),
            None => log_warning!(LOG, "the ladder {id} at {at:?} leads to no floor the map knows"),
        }
    }
    out.links.extend(CLIMBS.iter().filter(|c| c.0 == level).map(|c| Link { item: String::new(), low: c.1, high: c.2, one_way: false }));
    out.links.extend(LEAPS.iter().filter(|c| c.0 == level).map(|c| Link { item: LEAP.to_string(), low: c.1, high: c.2, one_way: false }));
    out.gaps.0 = bridges::gaps(&map.grid).into_iter().chain(ladders::seen_through(level)).collect();
    out.links.extend(GATES.iter().filter(|g| g.0 == level).map(|g| Link { item: g.1.to_string(), low: g.2, high: g.3, one_way: false }));
    out.links.extend(passages(player, &leading, map)?);
    let mut turned = Vec::new();
    for (i, id) in doors.iter().enumerate() {
        if let Some(at) = position(ladders.len() + i).filter(|_| !is_ladder(ladders.len() + i)) {
            out.doors.push((id.clone(), at));
            out.floors.extend(doors::floor_of(&map.grid, at).map(|floor| (id.clone(), floor)));
            if let Some(yaw) = yaw(ladders.len() + i) {
                out.leaves.insert(id.clone(), barrier::leaf(at, yaw));
                turned.push((id.clone(), at, yaw));
            }
        }
    }
    // (Doorways without ground on the grid are gaps as the others are: a way while the game says a character can stand in them.)
    turned.retain(|(id, _, _)| !GATES.iter().any(|g| g.1 == id));
    out.gaps.0.extend(doorways(&map.grid, &turned));
    // (The tentacles on the brain's back rise under whoever walks across it: the Emperor went for the crown that way, alone, and was
    // down in his first turn, the party after him, 2026-12-17. The ridges about it lead there as near.)
    out.traps = measure::plates(player, map)?.into_iter().map(|at| (at, crate::play::story::loot::traps::PLATE)).chain(map.lurks.iter().copied()).collect();
    out.secrets = map.objects.iter().filter(|o| ladders::is_secret(&o.name, o.teleport.is_some())).map(|o| o.id()).collect();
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
        player.bridge.learn_ids(&map.parts, &map.places)?;
        player.travel.chart.fixtures = fixtures(player, &map, &level)?;
        player.travel.chart.way = None;
        player.travel.chart.open.clear();
        player.travel.chart.tries.clear();
        player.travel.chart.shut.clear();
        player.travel.chart.survey = doors::Survey::default();
        player.travel.chart.jumping = None;
    }
    // (A jump that did not happen may well another time: kept from for less long than a door that stays shut.)
    let missed = &player.travel.chart.missed;
    player.travel.chart.shut.retain(|id, (_, since)| {
        let age = match id.starts_with("jump ") {
            true if missed.get(id).is_some_and(|&n| n > 1) => MISSED_AGE,
            true => JUMP_SHUT_AGE,
            false if id.starts_with("loop ") => LOOP_AGE,
            false if id.starts_with("stuck ") => STUCK_AGE,
            false => SHUT_AGE,
        };
        since.elapsed() < age
    });
    doors::survey(player)?;
    watch::learn_watched(player, &level)?;
    Ok(Some(map))
}

/// The spots a way from `from` to `to` keeps off: those any way does ([`kept_off`]), and past watchers the lit ones
/// too: in the light whoever a watcher looks at is seen, hidden or not (the light the walker stands in at the outset
/// aside: it has to leave it).
fn in_the_dark(player: &mut Player, grid: &Grid, from: Pos, to: Pos, target: &str, name: &str) -> Result<Vec<Kept>, BridgeError> {
    let mut off = kept_off(player, grid);
    if !player.travel.chart.watchers.is_empty() && !bridges::bold(player) {
        let target = format!("{target} at {:.0}, {:.0}", to[0], to[2]);
        if player.travel.chart.lit.as_ref().is_none_or(|(of, _)| *of != target) {
            let lit = lit(player, from, to)?;
            log_info!(LOG, "{name}: {} lit spots between here and {target}: the way keeps to the dark", lit.len());
            player.travel.chart.lit = Some((target, lit));
        }
        let spots: Vec<Pos> = player.travel.chart.lit.iter().flat_map(|(_, spots)| spots.iter().copied()).collect();
        let own = spots.iter().any(|s| flat_distance(*s, from) <= LIT_NEAR);
        off.extend(spots.iter().copied().filter(|s| !own || flat_distance(*s, from) > OWN_LIGHT).map(|s| (s, KEEP_OFF)));
    }
    Ok(off)
}

/// The spots the way keeps off now: doors that stay shut (across their leaves), landings of jumps that failed,
/// stretches nobody walks through, and the level's traps (the plates and pits that set them off).
fn kept_off(player: &Player, grid: &Grid) -> Vec<Kept> {
    let chart = &player.travel.chart;
    let mut off: Vec<Pos> = Vec::new();
    for (id, (at, _)) in &chart.shut {
        // (A door's anchor may be well above its floor: the way keeps off the floor under its leaf.)
        // (A door with a leaf bars what crosses it: see `shut_bars`.)
        if !chart.fixtures.leaves.contains_key(id) {
            off.push(doors::floor_under(grid, *at));
        }
    }
    off.extend(watch::watched_spots(&chart.watched, grid));
    off.extend(player.travel.walls.iter().flat_map(|stretch| barrier::along(*stretch)));
    off.extend(player.story.turned.iter().filter(|(_, at)| at.elapsed() < measure::TURNED_AGE).flat_map(|(spot, _)| measure::around(*spot)));
    // (Not for an objective of the story's line that goes to one place: its way leads through the harm, if there is no other.)
    let line = player.story.current().is_some_and(|o| !o.optional && !matches!(o.goal, Goal::Explore | Goal::Hunt));
    if !line && !player.story.ground.braved {
        off.extend(player.story.harmed.iter().filter(|(_, at)| at.elapsed() < measure::HARMED_AGE).flat_map(|(spot, _)| measure::wide(*spot)));
    }
    off.into_iter().map(|spot| (spot, KEEP_OFF)).chain(measure::trap_spots(player)).chain(player.story.lava.kept()).chain(chart.fixtures.lost.kept()).chain(measure::fence(player, grid)).collect()
}

/// The way on the map from `from` to `to` for `who`: walked, climbed and jumped; where that ends well short and no
/// fall hurts `who`, by jumps down too ([`falls::falls`]).
#[allow(clippy::too_many_arguments)]
fn way_to(player: &mut Player, who: &str, map: &Arc<LevelMap>, from: Pos, to: Pos, off: &[Kept], danger: &[Pos], reach: f64) -> Result<Option<Route>, BridgeError> {
    let usable = usable(player)?;
    let (no_jump, lips) = (player.travel.chart.no_jumps(), player.travel.chart.lips());
    let avoid = Avoid { shut: off, no_jump: &no_jump, lips: &lips, danger, drop_leap: jumps::drop_leap(player, who)?, company: jumps::company(player, who)?, bars: &shut_bars(player, &map.grid) };
    let walked = route_for(&map.grid, from, to, &usable, avoid, reach);
    let walked = diag::retry(map, from, to, &usable, avoid, reach, walked);
    if walked.as_ref().is_some_and(|way| way.short <= FALL_SHORT) || !floats(player, who)? {
        return ladders::or_a_short_drop(player, &map.grid, (from, to), &usable, avoid, reach, walked.map(|way| jumps::without_drops(way, from, to)));
    }
    // (Drops the weakest of those who follow can make too, where there are such: the host over one they cannot is alone beyond it.)
    let follow = avoid.drop_leap.map_or(reach, |most| reach.min(most + jumps::FOLLOWER_SPARE));
    let mut jumps = falls::falls(&map.grid, from, to, follow, &no_jump);
    if jumps.is_empty() && follow < reach {
        jumps = falls::falls(&map.grid, from, to, reach, &no_jump);
    }
    if jumps.is_empty() {
        return Ok(walked);
    }
    let mut links = usable;
    links.extend(jumps.into_iter().map(|(high, low)| Link { item: FALL.to_string(), low, high, one_way: false }));
    Ok(match (walked, route_for(&map.grid, from, to, &links, avoid, reach)) {
        (Some(walked), Some(fallen)) if walked.short <= fallen.short + 1.0 => Some(walked),
        (walked, fallen) => fallen.or(walked),
    })
}

/// How long a way round the gap the host has just jumped is, in metres, for nobody to be led it while the others come over.
const ROUND_THE_GAP: f64 = 60.0;

/// Orders `who` (a party member left behind) the next stretch of the map's way to `to`: a walk of a hop at most, a
/// jump, a ladder (the doors on the way are the host's to open). None when the level has no map or `who` stands off
/// it; Some(false) when the map shows no way on.
pub fn lead(player: &mut Player, who: &str, to: Pos) -> Result<Option<bool>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(None) };
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    if mid_jump(player, who) || super::travel::ladder::climbing(player, who, from)? || climbing::on_its_way_up(player, who, from)? {
        return Ok(Some(true));
    }
    let Some(here) = crate::map::route::start_near(&map.grid, from) else { return Ok(None) };
    let off = in_the_dark(player, &map.grid, from, to, who, "a walk past watchers")?;
    let reach = leap(player, who)?;
    let Some(found) = way_to(player, who, &map, from, to, &off, &[], reach)? else { return Ok(None) };
    let mut found = measure::past_traps(player, who, &map, (from, to), who, found, &[], reach)?;
    // (One before the gap the host has just jumped comes over it, or waits: Gale, seven metres from the host, was led 300 m round, through a door that came out
    // 780 m off, and the party travelled the map twice to have him back, 2026-12-24.)
    if super::travel::before_the_gap(player, from) && measure::length(from, &found.legs) > ROUND_THE_GAP {
        return Ok(Some(true));
    }
    // (Where no way in the dark leads there, the light is crossed, while no watcher looks. One led stood for good in the dark, a locked door's key in its pack and the door across a lit floor.)
    let watchers = player.travel.chart.watchers.clone();
    let mut through_light = false;
    if !watchers.is_empty() && (found.short > LED_SHORT || measure::length(from, &found.legs) > measure::DARK_ROUND) {
        if let Some(lit_way) = way_to(player, who, &map, from, to, &kept_off(player, &map.grid), &[], reach)? {
            let lit_way = measure::past_traps(player, who, &map, (from, to), who, lit_way, &[], reach)?;
            if measure::worth_the_light(from, &found, &lit_way) {
                (found, through_light) = (lit_way, true);
            }
        }
    }
    // (Where the way's first jump is taken off from, kept before the cells stood on are dropped: a follower must come to it.)
    let lip = found.legs.iter().position(|l| matches!(l, Leg::Jump(_))).and_then(|i| i.checked_sub(1)).map(|i| end(&found.legs[i]));
    // (The cells stood on are walked already: ordered there again, one led stood for good before the jump after them.)
    found.legs.drain(..stood_on(&found.legs, from));
    // (Led to the lip of a jump and the walk there done, the jump it is: ordered to the lip again and again, Lae'zel stood
    // at it for good while the party waited 16.9 m below in the Shadowfell.)
    if let Some(landing) = jumps::lip_of_a_jump(&found.legs, from) {
        if from[1] - landing[1] > LONG_FALL && in_the_air(player) {
            return Ok(Some(true));
        }
        return jump_led(player, &map.grid, who, from, landing, lip);
    }
    match found.legs.first() {
        None => Ok(Some(false)),
        Some(Leg::Use(ladder, far)) => {
            let (ladder, far) = (ladder.clone(), *far);
            climb(player, who, &ladder, far, "led").map(Some)
        }
        Some(Leg::Jump(landing)) if from[1] - landing[1] > LONG_FALL && in_the_air(player) => Ok(Some(true)),
        Some(Leg::Jump(landing)) => jump_led(player, &map.grid, who, from, *landing, lip),
        Some(Leg::Walk(_)) => {
            // (A follower's order is a short hop: the engine moves a walker at once where it finds no path.)
            let stride = if watchers.is_empty() { FOLLOW_HOP } else { STALK };
            let walk: Vec<Pos> = found.legs.iter().take_while(|l| matches!(l, Leg::Walk(_))).map(end).collect();
            let spot = led_spot(player, &map.grid, (from, here), &walk, stride);
            let bright = |spot| player.travel.chart.lit.as_ref().is_some_and(|(_, lit)| watch::into_the_light(lit, from, spot));
            if through_light && !player.travel.chart.bold && spot.is_some_and(|spot| bright(spot) && watched(&watchers, &map.grid, from, spot, LED_BERTH)) {
                return Ok(Some(true));
            }
            log_debug!(LOG, "{who} is led from [{:.1}, {:.1}] to {:?} (a way of {} cells, ending {:.1} m short)", from[0], from[2], spot.map(|p| [p[0], p[2]]), found.legs.len(), found.short);
            // (A way that ends no nearer than where the walker stands is none: under the posthouse's roof three were led off from the host above them, further with every call, 2026-12-29.)
            let nearer = found.legs.last().is_none_or(|l| flat_distance(end(l), to) < flat_distance(from, to));
            if found.short > LED_SHORT && !nearer && !map.grid.perilous(from) {
                return Ok(Some(false));
            }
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
                if bridges::wall_slid_open(player)? && flat_distance(from, to) <= OPEN_WALL_REACH {
                    let hop = open_hop(from, to);
                    log_info!(LOG, "{who}: the way is shut on the map but the sliding wall is open: a short hop towards {:?}", to);
                    return super::travel::walk_to(player, who, hop, "bg3bot_follow").map(Some);
                }
                return Ok(Some(false));
            }
            match spot {
                // (One led who comes up against a door opens it, or pulls its lever: three stood shut out behind a gate.)
                Some(spot) if open_for(player, who, from, spot)? || !bridges::holds(player, &map.grid, who, from, &walk, spot)? => Ok(Some(true)),
                Some(spot) => super::travel::led_to(player, who, from, spot).map(Some),
                None => Ok(Some(false)),
            }
        }
    }
}

/// Whether one `far` metres from where a passage comes out and `near` metres from where it was entered has been through it: no ladder is so long. (Set down 2.5 m from
/// where the map has the grove's tunnel come out, the party was told to use its door again, which took it back in, three times over, 2026-12-24.)
fn set_down(far: f64, near: f64) -> bool {
    near > far + 25.0
}

/// Whether a walker at `at` has left a way of `legs` found from `start`: it is by none of its spots. (Where the way
/// begins with a door that sets its user down elsewhere, all of its spots lie there: where it was found from counts too,
/// or the way was taken for left at once, and the door for one already used.)
fn left_it(start: Pos, legs: &[Leg], at: Pos) -> bool {
    apart(start, at) > OFF_WAY && legs.iter().all(|l| apart(end(l), at) > OFF_WAY)
}

/// Orders `who` (the host) the next stretch of the way to `target` at `to` on the level's map: a walk of a hop at
/// most, a door opened, a ladder taken. None when the level has no map (the walking feels its way); Some(false) when
/// the map shows no way on from where the host stands.
pub fn hop(player: &mut Player, who: &str, from: Pos, to: Pos, target: &str, name: &str) -> Result<Option<bool>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(None) };
    let to = passages::aimed_through(player, target, from, to);
    if super::travel::ladder::climbing(player, who, from)? || jumps::in_flight(player, who, from, name) {
        return Ok(Some(true));
    }
    let Some(here) = crate::map::route::start_near(&map.grid, from) else {
        // The host stands where the map has no ground near (a ledge): the walking feels its way from here.
        return Ok(None);
    };
    // The way: found afresh when there is none for this target, it grew old, the target moved or the host left it.
    let let_out = super::travel::ladder::came_out_elsewhere(player, who, from)?;
    let stale = let_out
        || player.travel.chart.way.as_ref().is_none_or(|w| w.target != target || w.found.elapsed() > WAY_AGE || flat_distance(w.to, to) > 2.0 || w.legs.is_empty() || left_it(w.from, &w.legs, from));
    if stale {
        // (Clear of the enemies the party fell to, where another way is not much longer. Past watchers the way is
        // the plain one: it is the stepping that minds them.)
        let danger = if player.travel.chart.watchers.is_empty() { super::travel::dangers(player, from)? } else { Vec::new() };
        let off = in_the_dark(player, &map.grid, from, to, target, name)?;
        let reach = jumps::planned(player, who, target)?;
        let dark = way_to(player, who, &map, from, to, &off, &danger, reach)?;
        // (Where no way leads there in the dark, the way through the light it is: crossed in one go, when no watcher is near or looks.)
        let found = match dark {
            Some(way) if way.short <= DARK_SHORT || player.travel.chart.watchers.is_empty() => Some(way),
            _ => way_to(player, who, &map, from, to, &kept_off(player, &map.grid), &danger, reach)?,
        };
        let Some(found) = found else { return Ok(None) };
        let found = measure::past_traps(player, who, &map, (from, to), name, found, &danger, reach)?;
        if measure::too_far_short(name, target, found.short) {
            measure::note_kept_off(player, name, from);
            player.travel.chart.searched_in_vain(target);
            return diag::cut_off(player, who, &map, (from, to), reach).map(Some);
        }
        player.travel.chart.searched_with_luck(target);
        if diag::on_as_ordered(player, who, (from, to), found.short)? {
            return Ok(Some(true));
        }
        let length = measure::on_the_ground(from, &found.legs);
        log_info!(LOG, "{name}: a way of {length:.0} m on the map, ending {:.0} m from {target}", found.short);
        log_debug!(LOG, "{name}: that way ends at {:?}; its first legs: {:?}", found.legs.last().map(end), found.legs.iter().take(4).collect::<Vec<_>>());
        player.travel.chart.way = Some(Way { target: target.to_string(), to, from, legs: found.legs, short: found.short, found: Instant::now() });
    }
    let Some(way) = player.travel.chart.way.clone() else { return Ok(None) };
    if way.legs.is_empty() {
        log_info!(LOG, "{name}: the map's way ends here, {:.0} m from {target}", way.short);
        return Ok(Some(diag::penned_in(player, from, way.short)));
    }
    // The stretches behind the host are done with: the way goes on after the one nearest it (a ladder's far end is
    // nearest only once the climb is done; a host still on its way up is told to climb again). None is done with while
    // the host stands where the way was found from.
    let nearest = (0..way.legs.len()).min_by(|&a, &b| apart(end(&way.legs[a]), from).total_cmp(&apart(end(&way.legs[b]), from))).unwrap_or(0);
    let untrodden = apart(way.from, from) < apart(end(&way.legs[nearest]), from);
    let takeoff = nearest.checked_sub(1).map(|before| end(&way.legs[before]));
    let far = apart(end(&way.legs[nearest]), from);
    let climbing = !untrodden && matches!(way.legs[nearest], Leg::Use(..)) && far > LADDER_USE && !set_down(far, apart(takeoff.unwrap_or(way.from), from));
    // (So a jump not yet made: its far end may lie nearest while the walker still stands at the edge.)
    let jumping =
        !untrodden && matches!(way.legs[nearest], Leg::Jump(_)) && apart(end(&way.legs[nearest]), from) > takeoff.map_or(jumps::LANDED / 2.0, |edge| jumps::made(edge, end(&way.legs[nearest])));
    let mut start = match () {
        () if untrodden => 0,
        () if climbing || jumping => nearest,
        () => (nearest + 1).min(way.legs.len()),
    };
    if !climbing && !jumping {
        // (The cells of the walk the host stands on are done with too: one a step off is no walk the engine starts, and
        // ordered again and again it kept the host from the door, the ladder or the jump right after it.)
        start += stood_on(&way.legs[start..], from);
    }
    let ahead = &way.legs[start..];
    let Some(first) = ahead.first() else {
        log_info!(LOG, "{name}: the map's way ends here, {:.0} m from {target}", way.short);
        return Ok(Some(diag::penned_in(player, from, way.short)));
    };
    // (Over a gap just jumped: nobody walks on, into whatever waits there, before the others have come over. The host walked on
    // into the fight with Orpheus's royal guard with two of the party on the rock behind, who stood there all through it.)
    if super::travel::holds_for_others(player, who, matches!(first, Leg::Walk(_)))? {
        player.travel.say(format!("{name}: holding at the landing until the others are across"));
        // (A few steps on: on a small landing there is no room for those who jump after it, and the game refuses them.)
        let on: Vec<Pos> = ahead.iter().map_while(|leg| if let Leg::Walk(p) = leg { Some(*p) } else { None }).collect();
        if let Some(aside) = super::travel::make_room(player, from, &on) {
            super::travel::walk_to(player, who, aside, "bg3bot_walk")?;
        }
        return Ok(Some(true));
    }
    if let Leg::Use(ladder, top) = first {
        if !party_at(player, who, ladder)? {
            player.travel.walk = None;
            return Ok(Some(true));
        }
        if !climb(player, who, ladder, *top, name)? {
            return Ok(Some(false));
        }
        player.travel.walk = Some(Walk { to: *top, last: from, moved: Instant::now(), looked: Instant::now(), leap: true, ordered: Instant::now() });
        return Ok(Some(true));
    }
    if let Leg::Jump(landing) = first {
        // From the ground's very edge (the cell the jump was measured from): walked up to first.
        // (Or, where the jump is the way's first leg, the cell the way was found from.)
        let edge = if climbing { from } else { start.checked_sub(1).map_or(map.grid.position(here), |before| end(&way.legs[before])) };
        // (And from nearer than a take-off where the jump is longer from here than the walker's reach: on the broken bridge on the road
        // to the tollhouse Wyll stood a metre short of the edge, and the jump planned for 3.5 m was 4.5 m and never made, 2026-12-17.)
        let long = flat_distance(from, *landing) > jumps::leap(player, who)? + jumps::LEAP_SLACK && flat_distance(edge, *landing) + EDGE_GAIN < flat_distance(from, *landing);
        if flat_distance(edge, from) > TAKE_OFF || long {
            if !super::travel::walk_to(player, who, edge, "bg3bot_walk")? {
                return Ok(Some(false));
            }
            player.travel.walk = Some(Walk { to: edge, last: from, moved: Instant::now(), looked: Instant::now(), leap: false, ordered: Instant::now() });
            return Ok(Some(true));
        }
        // (A long way down waits for the others to have come down so far: nobody goes back up it.)
        if from[1] - landing[1] > LONG_FALL && (in_the_air(player) || !super::travel::all_down(player, who, from, false)?) || super::travel::at_the_ladder(player, who, from)? {
            return Ok(Some(true));
        }
        // (A closed door in the jump's way is opened first, as one in a walk's: a click on it walks up to it.)
        if let Some(door) = closed_door(player, from, *landing)?.filter(|door| door != target) {
            if let Some(at) = player.travel.chart.fixtures.doors.iter().find(|(d, _)| *d == door).map(|(_, at)| *at) {
                if flat_distance(from, at) <= DOOR_CLICK && barred(player, from, at)?.is_none_or(|other| other == door) {
                    return Ok(Some(try_door(player, who, &door, at, name)?));
                }
            }
        }
        if jumps::helps_over(player, &map, who, (from, *landing), (target, to))? {
            return Ok(Some(true));
        }
        let Some(spot) = jump(player, &map.grid, who, *landing)? else {
            // (Planned when the walker could make it, and not to be made now: the way is found afresh, for what
            // the walker can do now.)
            player.travel.chart.way = None;
            return Ok(Some(false));
        };
        log_info!(LOG, "{name}: {who} jumps the gap to {spot:?} ({:.1} m, {:.1} m down; {} spots kept from jumps)", flat_distance(from, spot), from[1] - spot[1], player.travel.chart.no_jumps().len());
        player.travel.chart.jumping = Some(jumps::Jumping { landing: spot, from, since: Instant::now(), seq: player.state.cursor, moved: (from, Instant::now()) });
        player.travel.walk = Some(Walk { to: spot, last: from, moved: Instant::now(), looked: Instant::now(), leap: true, ordered: Instant::now() });
        return Ok(Some(true));
    }
    // The walk ahead: the cells up to the next ladder, a hop at most from the host.
    let walk: Vec<Pos> = ahead.iter().take_while(|l| matches!(l, Leg::Walk(_))).map(end).take_while(|p| flat_distance(*p, from) <= HOP).collect();
    if walk.is_empty() {
        // (A ladder's end right ahead, a step off the way: the next order takes it.)
        if let Some(Leg::Use(ladder, top)) = ahead.iter().find(|l| matches!(l, Leg::Use(..))) {
            if flat_distance(end(&ahead[0]), from) <= LADDER_USE * 2.0 {
                if !party_at(player, who, ladder)? {
                    player.travel.walk = None;
                    return Ok(Some(true));
                }
                if !climb(player, who, ladder, *top, name)? {
                    return Ok(Some(false));
                }
                player.travel.walk = Some(Walk { to: *top, last: from, moved: Instant::now(), looked: Instant::now(), leap: true, ordered: Instant::now() });
                return Ok(Some(true));
            }
        }
        log_debug!(LOG, "{name}: no walk ahead from [{:.2}, {:.2}, {:.2}]: the way goes on with {:?}", from[0], from[1], from[2], ahead.first());
        return Ok(Some(false));
    }
    // A closed door on the walk ahead: opened from beside it, walked up to first when it is farther off.
    let mut limit = walk.len();
    for (door, at) in player.travel.chart.fixtures.doors.clone() {
        let (leaf, floor) = (player.travel.chart.fixtures.leaves.get(&door).copied(), player.travel.chart.fixtures.floors.get(&door).copied());
        let on_way = |k: usize| {
            let before = if k == 0 { from } else { walk[k - 1] };
            in_height(at, floor, before, walk[k]) && (flat_distance(walk[k], at) <= DOOR_ON_WAY || leaf.is_some_and(|leaf| barrier::crossing(before, walk[k], leaf).is_some()))
        };
        let Some(first_near) = (0..walk.len()).find(|&k| on_way(k)) else { continue };
        // (The door walked to is the walker's own business at its end: used, with a key or without.)
        if door == target || player.travel.chart.shut.contains_key(&door) || !closed(player, &door)? {
            continue;
        }
        if flat_distance(from, at) <= DOOR_REACH {
            return Ok(Some(try_door(player, who, &door, at, name)?));
        }
        limit = limit.min(first_near + 1);
    }
    // (Past watchers in short steps: each is looked at afresh. A stretch of light on the way is crossed in one step, to the first dark cell past it.)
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
    let Some(spot) = farthest_clear(player, &map.grid, (from, here), &walk[..limit.max(1)]) else {
        log_debug!(LOG, "{name}: no spot of the walk can be walked to straight from [{:.2}, {:.2}, {:.2}]", from[0], from[1], from[2]);
        return Ok(Some(false));
    };
    // (Or, where that is near, one farther along the way, round the bends.)
    let spot = measure::on_along(player, &map.grid, from, &walk[..limit.max(1)], spot)?;
    if crossing && !player.travel.chart.bold && watched(&watchers, &map.grid, from, spot, LIT_BERTH) {
        // A watcher looks at the step through the light ahead, or is near it: the host stays where it is, in
        // the dark, until it looks away. (In the dark it walks on, hidden: there its hiding holds.)
        player.travel.say(format!("{name}: waiting for a watcher to look away"));
        return Ok(Some(true));
    }
    if player.travel.walk.is_some_and(|w| flat_distance(w.to, spot) < super::travel::SAME_SPOT) {
        // (Already on its way there: nothing new to order.)
        return Ok(Some(true));
    }
    // (The same walk ordered from the same spot again and again moves nobody: the engine has no path to it, or the walker
    // is as near as it gets. The spot is kept off and the way found again, where it was waited on for half a minute.)
    let saving = player.saved_at.is_some_and(|t| t.elapsed() < SAVING);
    let (times, since) = match player.travel.chart.repeat {
        Some((was, at, times, since)) if flat_distance(was, spot) < SAME_ORDER && flat_distance(at, from) < SAME_ORDER && !saving => (times + 1, since),
        _ => (1, Instant::now()),
    };
    player.travel.chart.repeat = Some((spot, from, times, since));
    if times > REPEATS && since.elapsed() >= REPEAT_FOR.div_f64(player.speed.max(1.0)).max(LEAST_REPEAT) {
        log_info!(
            LOG,
            "{name}: the walk to [{:.1}, {:.1}, {:.1}] was ordered {times} times from where {who} stands, and it did not go: no way is walked across there for a while",
            spot[0],
            spot[1],
            spot[2]
        );
        player.travel.chart.repeat = None;
        player.travel.chart.keep_off(spot);
        return Ok(Some(false));
    }
    // (A second go at the same walk from the same place is a short step along the way: the engine finds no path to a far
    // cell at times, though it walks to a near one, and from there on.)
    let near_step = (times == 2).then(|| walk.iter().find(|p| flat_distance(**p, from) >= LEAST_ORDER).copied()).flatten();
    let spot = near_step.unwrap_or(spot);
    if !bridges::holds(player, &map.grid, who, from, &walk, spot)? {
        return Ok(Some(true));
    }
    player.travel.say(format!("{name}: walking towards {target} by the map ({:.0} m to go)", flat_distance(from, to)));
    log_debug!(LOG, "{name}: from [{:.2}, {:.2}, {:.2}] to [{:.2}, {:.2}, {:.2}]", from[0], from[1], from[2], spot[0], spot[1], spot[2]);
    player.travel.chart.ordered_to(spot);
    if !super::travel::walk_to(player, who, spot, "bg3bot_walk")? {
        // (Barred: this way is not walked.)
        return Ok(Some(false));
    }
    player.travel.walk = Some(Walk { to: spot, last: from, moved: Instant::now(), looked: Instant::now(), leap: false, ordered: Instant::now() });
    Ok(Some(true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jumps_that_did_not_land_close_the_wall_they_were_along() {
        let mut chart = Chart::default();
        chart.missed_jump(&[[33.0, -1.0, -738.0], [31.0, -1.0, -738.0]], false);
        assert_eq!(chart.missed_jumps.len(), 1, "the two ends of a short jump are one place");
        assert_eq!(chart.missed_jumps[0].2, 1, "and one miss");
        assert!(chart.failing_jumps().0.is_empty(), "one miss is not kept across runs");
        chart.missed_jump(&[[33.5, -1.0, -741.0]], false);
        chart.missed_jump(&[[10.0, -1.0, -738.0]], false);
        assert_eq!(chart.missed_jumps.len(), 2, "two spots about one another are one");
        assert_eq!(chart.missed_jumps[0].2, 2);
        assert_eq!(chart.failing_jumps().0, [(String::new(), vec![[33.0, -1.0, -738.0]])].into(), "the one that failed twice is kept");
        let mut again = Chart::default();
        again.restore_jumps(&chart.failing_jumps().0, &jumps::Spots::new());
        assert_eq!(again.no_jumps(), vec![[33.0, -1.0, -738.0]], "and no jump is planned about it after a restart");
        assert_eq!(chart.no_jumps().len(), 2);
        assert_eq!(chart.lately_ordered([0.0; 3], 5.0, Duration::from_secs(5)), Vec::<Pos>::new());
        chart.ordered_to([1.0, 0.0, 1.0]);
        chart.ordered_to([40.0, 0.0, 1.0]);
        assert_eq!(chart.lately_ordered([0.0; 3], 5.0, Duration::from_secs(5)), vec![[1.0, 0.0, 1.0]], "the ones near, of late");
        for i in 0..40 {
            chart.ordered_to([f64::from(i), 0.0, 0.0]);
        }
        assert_eq!(chart.orders.len(), ORDERS_KEPT);
        chart.keep_off([5.0, 0.0, 5.0]);
        assert!(chart.shut.keys().any(|id| id.starts_with("loop ")), "kept off for a while");
        // (A jump the game refused outright twice is kept from for hours, and kept across runs as such.)
        let mut refused = Chart::default();
        refused.missed_jump(&[[50.0, -1.0, -700.0]], true);
        assert_eq!(refused.failing_jumps(), Default::default(), "once: somebody may have stood in the way");
        refused.missed_jump(&[[50.0, -1.0, -700.0]], true);
        assert_eq!(refused.failing_jumps().1, [(String::new(), vec![[50.0, -1.0, -700.0]])].into());
        let landing = [77.75, 17.0, -238.25];
        let (here, there) = ([40.0, 0.0, 40.0], [90.0, 0.0, 90.0]);
        assert!((1..climbing::REFUSALS).all(|_| refused.once_more(here, landing, false)), "refused a few times: ordered again");
        assert!(refused.once_more(there, [0.0, 0.0, 0.0], false) && !refused.once_more(here, landing, false) && refused.once_more(here, landing, false), "each on its own, afresh once given up");
        assert!((2..climbing::REFUSALS).all(|_| refused.once_more(here, [60.0, 0.0, 0.0], false)), "wherever to, from one spot");
        assert!(!refused.once_more(here, [0.0, 0.0, 60.0], false), "the last time in a row from one spot it is none, wherever to");
        assert_eq!(refused.no_jumps().len(), 1);
        let mut again = Chart::default();
        let kept: (jumps::Spots, jumps::Spots) = ([(String::new(), vec![[1.0, 0.0, 1.0]])].into(), [("other".to_string(), vec![[50.0, -1.0, -700.0]])].into());
        again.restore_jumps(&kept.0, &kept.1);
        assert_eq!((again.failing_jumps(), again.no_jumps()), (kept, vec![[1.0, 0.0, 1.0]]), "each on its own level");
    }

    #[test]
    fn a_way_left_is_one_by_none_of_its_spots() {
        let passage = [Leg::Use("door".into(), [-400.0, 0.0, -300.0]), Leg::Walk([-402.0, 0.0, -300.0])];
        assert!(!left_it([0.0, 0.0, 0.0], &passage, [0.5, 0.0, 0.0]), "at the door the way starts with: not left");
        assert!(!left_it([0.0, 0.0, 0.0], &passage, [-401.0, 0.0, -300.0]), "beyond it: not left");
        assert!(left_it([0.0, 0.0, 0.0], &passage, [30.0, 0.0, 0.0]), "off it altogether");
    }
}
