//! Exploring a level as a thorough player does before moving the story on: every part of its walkable ground is walked
//! to, the nearest unseen by the walk there first, and what stands there is looted, talked to and fought on the way.
//! What is too strong for the party is kept clear of (and come back to once it is stronger), what no walk leads to is
//! left for this pass (by another waypoint where the walker stands cut off from the rest), and what was seen is kept
//! across runs.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::{Duration, Instant};

use super::{guide, travel};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::map::tiles::{tiles, Tile};
use crate::play::{Player, Step};
use crate::{log_info, log_warning};

pub(crate) mod areas;
mod extras;
pub(super) mod focus;
pub(crate) mod limits;
mod report;
pub(crate) mod tinker;
pub(crate) mod treasure;
mod walled;

use extras::{bring, extras, quests};
pub(crate) use limits::{barred, guarded, not_yet, off_limits};
use limits::{closed_off, within, within_flat};
use report::{clusters, picture};
use tinker::{look_again, tinker, TOOL_NEAR};
use treasure::MOUND_NEAR;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.explore");

/// How near a tile's spot the party has seen the tile (farther than the tiles are wide: at less, each was walked to
/// by itself, to and fro between neighbours).
/// (Twenty, a tile's width, to the metre: the neighbour is seen from the middle of a tile, not from five metres off it. At twenty-five the first act's maps were left with
/// corners all black, 2026-12-20: "look at act 1 maps, so many corners all black not explored at all".)
pub(crate) const SEEN: f64 = 20.0;
/// How far apart in height it may stand and still have seen it.
const SEEN_HEIGHT: f64 = 6.0;
/// How long a walk may get no nearer its tile before the tile is left for this pass (a way round goes the wrong way
/// for a while).
const PATIENCE: Duration = Duration::from_secs(60);
/// How long the walk to one tile may take in all (ways that flip to and fro get no nearer for good, yet now and
/// then). Long enough for one to another part of the level, through its doors.
const TILE_TIME: Duration = Duration::from_secs(300);
/// How far short of a tile the map's way may end for the tile to be walked to still (the walk's last steps are felt out;
/// a way that ends farther short gets nowhere near it: walking it to its end is time lost).
const TILE_SHORT: f64 = 10.0;
/// How many times no walk gets the party to a tile before the tile is left for good (across passes and runs: the same
/// tile walked to again and again, as the ground that is left was looked for afresh each pass, cost a third of the time
/// the explorer had).
const FAILED_TIMES: u32 = 2;
/// How many tiles are tried in one look for the next, each asked whether the map's way gets to it.
const CANDIDATES: usize = 8;
/// How near enemies too strong for the party a tile is left for now.
const CLEAR: f64 = 30.0;
/// How near where the party fell (a fight a whole hall joined) a tile is left until it is stronger.
const FALL_CLEAR: f64 = 60.0;
/// How many times the walk to a tile may be stopped by somebody to talk to before the tile is left (a guard who lets
/// nobody by turns the party back every time).
const STOPS: u32 = 2;
/// How long the host may stay about one spot while it explores before it is taken to be stuck there.
const STUCK: Duration = Duration::from_secs(60);
/// How long between two looks the walk is taken to have been interrupted (a fight, loot): its patience starts anew.
/// (A walk under way is looked at only every few seconds.)
const AWAY: Duration = Duration::from_secs(10);
/// How often in a pass the tiles seen are counted, over how long a stretch of exploring they are compared, and the
/// fewest new ones such a stretch must bring for the pass to go on (what is left then lies where the party does not
/// get to quickly: left for a later pass, when it is stronger).
const COUNTED: Duration = Duration::from_secs(60);
/// The stretch of exploring the new tiles are counted over.
const STRETCH: Duration = Duration::from_secs(10 * 60);
/// The fewest new tiles a stretch must bring.
const LEAST_GAIN: usize = 20;
/// How many walks in a row may bring no new ground before the pass is over: what is left then is behind doors that stay
/// shut and walls, and each further try is a walk to one of them and back (twenty minutes of it brought not one tile).
const FRUITLESS: u32 = 4;
/// The same on the prologue's ship, which nothing leads back to: its doors open as the story goes on, and it is small.
const SHIP_FRUITLESS: u32 = 12;
/// How near its ground the party is to have seen it on the ship, and how far apart in height (its rooms are small and walled:
/// at the land's reach a room was seen from the corridor beside it, and its things left untouched; the user's wish of
/// 2026-12-17, the prologue explored in full).
const SHIP_SEEN: (f64, f64) = (8.0, 3.0);
/// How near a tile that no walk got to the tiles are that are left with it for the pass, in metres, and how far apart in
/// height they may stand.
const NEIGHBOURS: f64 = 50.0;
/// How far apart in height such neighbours may stand.
const NEIGHBOUR_HEIGHT: f64 = 12.0;
/// How near a guide's place the party has been to it, in metres, and how far apart in height: what is done in passing
/// (loot, a talk, a trap, a lever) is done from there.
const GUIDE_SEEN: (f64, f64) = (8.0, 4.0);
/// The same as [`NEIGHBOURS`] for a guide's places (the chests of one hidden room, a walk to each in vain, lie within it).
const GUIDE_NEIGHBOURS: f64 = 30.0;
/// The longest walk made for unseen ground, in metres: what is farther is come to by the map, or another time.
const TRIP: f64 = 140.0;
/// The fewest places in a group (see [`GROUP`]) that are worth a long walk or a journey.
const WORTH_A_JOURNEY: usize = 3;
/// How near one another places count as one group, in metres.
const GROUP: f64 = 40.0;
/// The longest walk made for a group, in metres (a land's width: left at 450 m, a party come back to the first act's lands
/// by the map found 375 unseen places a walk led to and called them all scattered, the Underdark among them).
const FAR_TRIP: f64 = 1500.0;
/// The unseen ground the nearest-first walk takes up: none more than this far off by any way (the rest is left for a later pass,
/// so the party does not cross the map for one tile and back for the next).
const NEAREST_CAP: f64 = 350.0;
/// How far short of a tile the map's way may end (from where the walker stands) before the tile is left at once.
const NO_ROUTE_SHORT: f64 = 200.0;
/// What a walk is counted as at least when a group's worth is weighed against it, in metres.
const NO_TRIP: f64 = 60.0;
/// How many times nearer than the next of a guide's places unseen ground must be to be walked to first.
const SWEEP: f64 = 2.0;
/// How much shorter, at least, the walk to a guide's place elsewhere must be for the area toured to be left for it.
const ELSEWHERE: f64 = 50.0;
/// How much farther than unseen ground the next of a guide's places may be and still be walked to first, in metres: a
/// longer walk past ground not yet seen is a walk back for it later.
const PAST_UNSEEN: f64 = 45.0;
/// Where a guide tells what a level holds, how far at most the walk is to a lone patch of bare ground: it is swept in
/// passing. Rafters, pit floors and ledges walked to one by one, up to 190 m off, was roaming about doing nothing.
const GROUND_TRIP: f64 = 40.0;
/// How much farther, in metres, the walks to two of the guide's places may differ and still be as near as one another (the
/// guide's order then says which is first).
const TIE: f64 = 10.0;
/// How many places of bare ground are worth a journey what one of a guide's places is.
const GROUND_PER_PLACE: usize = 4;
/// The fewest places of a guide a stretch must bring (they stand farther apart than tiles of ground): under one a minute,
/// what is left is mostly shut until the story opens it, and the story is the way on.
const GUIDE_GAIN: usize = 10;

/// The side of a tile, in metres (see `crate::map::tiles`).
const TILE_SIDE: f64 = 20.0;
/// How near a waypoint the party stands to have been to it (the game unlocks one as a party member comes by).
const BY_THE_SHRINE: f64 = 4.0;
/// How long a waypoint the exploring brought the party to is not travelled to again.
const BROUGHT: Duration = Duration::from_secs(10 * 60);
/// How many waypoints in a row no walk may lead to before the rest are let be, and for how long.
const SHRINES_FAIL: u32 = 3;
/// How long the waypoints are let be then.
const SHRINES_OFF: Duration = Duration::from_secs(10 * 60);
/// How long a walk to a quest marker may be for it to be gone to before the ground is explored (a short sidequest, in
/// metres): farther ones are come by as the exploring gets there, not walked off to and back from (160 m had the party
/// crossing its own ground again, and 60 m still did: twenty-two such detours in an hour).
const QUEST_WALK: f64 = 15.0;
/// How often the quest markers are looked at for one within a short walk.
const QUEST_LOOK: Duration = Duration::from_secs(25);
/// How many of the nearest quest markers are measured by the walk to them.
const QUEST_CANDIDATES: usize = 3;
/// How many extras in a row no walk may lead to before none is tried for a while.
const CUT_OFF_AFTER: u32 = 3;
/// How long none is tried then.
const EXTRAS_OFF: Duration = Duration::from_secs(10 * 60);
/// How near a quest marker the party comes to have been to it, in metres.
const MARK_NEAR: f64 = 10.0;
/// How long the walk to one quest marker may take before it is given up.
const MARK_TIME: Duration = Duration::from_secs(240);
/// How long the walk to one waypoint may take before it is given up.
const SHRINE_TIME: Duration = Duration::from_secs(150);
/// How long a travel on that cannot be begun is waited for before the pass is ended.
const HELD_UP: Duration = Duration::from_secs(90);

/// What exploring remembers.
#[derive(Debug, Clone, Default)]
pub struct Explorer {
    /// the level's tiles, and which level they are of
    tiles: Option<(String, Vec<Tile>)>,
    /// the area of each of a guide's places (none for tiles of ground)
    areas: BTreeMap<(i32, i32), String>,
    /// where on the guide's route each of its places comes
    route: BTreeMap<(i32, i32), usize>,
    /// the area toured now: finished before the next is begun, not left and come back to for whatever lies nearer
    area: Option<String>,
    /// the tiles seen, by level (kept across runs)
    pub seen: BTreeMap<String, BTreeSet<[i32; 3]>>,
    /// the game's areas the party has set foot in (kept across runs: see [`areas`])
    pub(crate) visits: areas::Visits,
    /// the guarded ground the party was warned off (kept through a load)
    pub(crate) warned: limits::Warned,
    /// when it was last looked whether the ground of `limits::RUINS` is gone, and whether it was
    ruined: Option<(Instant, bool)>,
    /// the tiles no walk led to in this pass, and the objective of the pass
    unreached: (String, BTreeSet<[i32; 3]>),
    /// how many times no walk led to each tile, by level (kept across runs: a tile that was left [`FAILED_TIMES`] times is
    /// no tile to walk to again)
    failed: BTreeMap<String, BTreeMap<[i32; 3], u32>>,
    /// the tile walked to now, the nearest the walk got to it, and when it got that near
    going: Option<(Tile, f64, Instant)>,
    /// how long the walk to it has taken (interruptions aside), and how long a walk the tile was chosen for
    taken: Duration,
    /// the walk the tile was chosen for, in metres (the map's way is asked again once the walk is under way)
    estimate: f64,
    /// when the walk was last looked at
    looked: Option<Instant>,
    /// where the host last moved from, and when
    anchor: Option<(Pos, Instant)>,
    /// how many times it was stuck somewhere
    stuck: u32,
    /// the tile whose walk was stopped by somebody, and how many times
    stopped: ([i32; 3], u32),
    /// where the walk was stopped again and again: kept clear of
    turned_back: Vec<Pos>,
    /// how long this pass has explored (interruptions aside)
    spent: Duration,
    /// the tiles seen, counted now and then in the pass: after how long, and how many
    counts: VecDeque<(Duration, usize)>,
    /// how many walks in a row brought no new ground, and the tiles seen when the last of them was given up
    fruitless: (u32, usize),
    /// the level and the number of tiles left that no walk leads to, as last told in the log
    reported: Option<(String, usize)>,
    /// the waypoints of a level (the objects named so) and where each stands, looked for once for each level
    shrines: Option<(String, Vec<(String, Pos)>)>,
    /// the waypoints the party has stood by (or given up on), by level
    pub(crate) stood_by: BTreeMap<String, BTreeSet<String>>,
    /// whether every pass walks to all the ground left of its land, the bare ground of long-visited areas too (the party short of a gate's level)
    pub(crate) thorough: bool,
    /// what of a level no walk could ever come to (see [`walled`])
    walled: walled::Walled,
    /// the waypoint walked to now, and since when
    shrine: Option<(String, Instant)>,
    /// how many waypoints in a row no walk led to, and since when the waypoints are let be (the party is cut off from them)
    shrine_fails: (u32, Option<Instant>),
    /// the waypoints no walk led to (kept for a while only: unlike those stood by, they are tried again)
    shrines_failed: BTreeSet<String>,
    /// how many of the extras (a quest marker, a waypoint, a lever) in a row no walk led to, and since when none is tried
    /// (the party is cut off from them: the waypoints' fast travel is the way out)
    cut_off: (u32, Option<Instant>),
    /// the levers, switches and buttons of a level (nobody's) and where each stands, looked for once for each level
    tools: Option<(String, Vec<(String, Pos)>)>,
    /// the one walked up to now, and since when
    tool: Option<(String, Instant)>,
    /// the ones left for want of a walk (or of time), to be tried again on a second look
    tools_left: BTreeSet<String>,
    /// the treasure that takes a walk and a tool of its own (see [`treasure`])
    treasure: treasure::Treasure,
    /// the levels given their second look (see `look_again`)
    looked_again: BTreeSet<String>,
    /// the level whose tiles were last pictured, and when
    pictured: Option<(String, Instant)>,
    /// the quest markers (the map's, by 30 m square) the party has been to, or could not get to
    marked: BTreeSet<(String, i32, i32)>,
    /// the quest marker walked to now (its square, the ground nearest it) and since when
    marking: Option<((i32, i32), Pos, Instant)>,
    /// when the map's quest markers were last looked at for a short walk
    looked_markers: Option<Instant>,
    /// the waypoints the exploring brought the party to, and when
    brought: BTreeMap<String, Instant>,
    /// since when a travel on has not been to be had
    held_up: Option<Instant>,
}

impl Explorer {
    /// Forgets the walk under way (a game loaded).
    pub fn loaded(&mut self) {
        (self.going, self.held_up) = (None, None);
        self.brought.clear();
        self.visits.loaded();
    }

    /// Whether the exploring brought the party to `place` of late.
    fn brought_of_late(&self, place: &str) -> bool {
        self.brought.get(place).is_some_and(|t| t.elapsed() < BROUGHT)
    }

    /// Takes up what was kept of the tiles no walk led to, and of the spots the pass under way left.
    pub fn restore(&mut self, kept: &BTreeMap<String, Vec<([i32; 3], u32)>>, left: &(String, BTreeSet<[i32; 3]>)) {
        self.failed = kept.iter().map(|(level, tiles)| (level.clone(), tiles.iter().copied().collect())).collect();
        self.unreached = left.clone();
    }

    /// The pass under way and the spots it left, as they are kept.
    pub fn left_for_pass(&self) -> (String, BTreeSet<[i32; 3]>) {
        self.unreached.clone()
    }

    /// The tiles no walk led to, as they are kept.
    pub fn failures(&self) -> BTreeMap<String, Vec<([i32; 3], u32)>> {
        self.failed.iter().map(|(level, tiles)| (level.clone(), tiles.iter().map(|(k, n)| (*k, *n)).collect())).collect()
    }

    /// Leaves the tile `key` of `level` for this pass, and notes that no walk got to it (left [`FAILED_TIMES`] times, it is
    /// left for good).
    fn leave(&mut self, level: &str, key: [i32; 3]) {
        *self.failed.entry(level.to_string()).or_default().entry(key).or_default() += 1;
        self.set_aside(level, key);
        self.going = None;
    }

    /// Notes a walk of the pass `name` given up with `seen` tiles seen.
    fn in_vain(&mut self, name: &str, seen: usize) {
        self.fruitless = if seen <= self.fruitless.1 { (self.fruitless.0 + 1, seen) } else { (1, seen) };
        let most = self.fruitless_most();
        if self.fruitless.0 == most {
            log_info!(LOG, "{name}: {most} walks in a row brought no new ground: the rest of it is left until more is opened");
        }
    }

    /// How many walks in a row may bring nothing new on the level being explored.
    fn fruitless_most(&self) -> u32 {
        if self.tiles.as_ref().is_some_and(|(level, _)| super::loot::touch::everything_on(level)) {
            SHIP_FRUITLESS
        } else {
            FRUITLESS
        }
    }

    /// How many of the spots of `level` were seen, of how many, and how many no walk got to (or could ever: see [`walled`]): where it
    /// was taken up.
    pub(crate) fn coverage(&self, level: &str) -> Option<(usize, usize, usize)> {
        let (_, all) = self.tiles.as_ref().filter(|(of, _)| of == level)?;
        let seen = self.seen.get(level);
        let seen_n = all.iter().filter(|t| seen.is_some_and(|s| s.contains(&t.key))).count();
        let walls = self.walls(level);
        let unreached = all.iter().filter(|t| (self.unreached.1.contains(&t.key) || walls.is_some_and(|w| w.has(&t.key))) && !seen.is_some_and(|s| s.contains(&t.key))).count();
        Some((seen_n, all.len(), unreached))
    }

    /// Whether the walks to the ground of this pass are over: they bring nothing new any more.
    fn spent_out(&self) -> bool {
        self.fruitless.0 >= self.fruitless_most()
    }

    /// Leaves the tile `key` of `level` and its neighbours for this pass, nothing held against them for another: what bars
    /// the one (a wall, a drop with no way back) bars them as well, and they are not tried one after another, each at the
    /// cost of a search or a walk that ends the same way.
    fn set_aside(&mut self, level: &str, key: [i32; 3]) {
        self.unreached.1.insert(key);
        if let Some((_, all)) = self.tiles.as_ref().filter(|(of, _)| of == level) {
            if let Some(spot) = all.iter().find(|t| t.key == key).map(|t| t.spot) {
                let reach = if guide::guided(key) { GUIDE_NEIGHBOURS } else { NEIGHBOURS };
                self.unreached.1.extend(all.iter().filter(|t| flat_distance(t.spot, spot) <= reach && (t.spot[1] - spot[1]).abs() <= NEIGHBOUR_HEIGHT).map(|t| t.key));
            }
        }
    }

    /// Notes that no walk led to one of the extras: where that happens [`CUT_OFF_AFTER`] times in a row the party is cut off
    /// from them, and none is tried for a while.
    fn extra_failed(&mut self, name: &str) {
        self.cut_off.0 += 1;
        if self.cut_off.0 >= CUT_OFF_AFTER {
            log_info!(LOG, "{name}: no walk leads to {CUT_OFF_AFTER} of the extras in a row: the party is cut off, none is tried for a while");
            self.cut_off = (0, Some(Instant::now()));
        }
    }

    /// Leaves what is walked to now (a tile, a waypoint, a lever, a quest marker) for this pass, the party having stood in one
    /// place for long; whether there was something.
    pub(crate) fn skip_current(&mut self, level: &str) -> bool {
        if self.visits.skip_current() {
            return true;
        }
        if let Some((tile, ..)) = self.going {
            self.leave(level, tile.key);
            return true;
        }
        if let Some((id, _)) = self.shrine.take() {
            self.shrines_failed.insert(id);
            return true;
        }
        if let Some((id, _)) = self.tool.take() {
            self.stood_by.entry(level.to_string()).or_default().insert(id);
            return true;
        }
        if let Some((cell, ..)) = self.marking.take() {
            self.marked.insert((level.to_string(), cell.0, cell.1));
            return true;
        }
        false
    }

    /// Notes `gap` more of exploring with `seen` tiles seen; whether the pass has brought too little of late to go
    /// on with.
    fn barren(&mut self, gap: Duration, seen: usize) -> bool {
        self.spent += gap;
        if self.counts.back().is_none_or(|(at, _)| self.spent >= *at + COUNTED) {
            self.counts.push_back((self.spent, seen));
        }
        while let Some(&(at, then)) = self.counts.front() {
            if self.spent < at + STRETCH {
                break;
            }
            self.counts.pop_front();
            let least = if self.tiles.as_ref().is_some_and(|(_, all)| all.first().is_some_and(|t| guide::guided(t.key))) { GUIDE_GAIN } else { LEAST_GAIN };
            if seen < then + least {
                return true;
            }
        }
        false
    }

    /// Takes up the spots of `level` to see.
    fn take_up(&mut self, level: &str, all: Vec<Tile>) {
        self.areas = guide::areas(level);
        self.route = guide::route(level);
        self.area = None;
        self.tiles = Some((level.to_string(), all));
    }

    /// The area of the spot `key`, where a guide tells.
    fn area_of(&self, key: [i32; 3]) -> Option<&str> {
        self.areas.get(&(key[0], key[1])).map(String::as_str)
    }

    /// The spot of `open` (their walks in `walks`) to go to next: the nearest by the walk of the area toured, else of the
    /// guide's places; but unseen ground much nearer than that is swept on the way, not left to be come back for.
    fn next_of_tour(&self, open: &[Tile], walks: &[Option<f64>], whole: &[Option<f64>]) -> Option<(Tile, f64)> {
        // (The guide's places first, the nearest by the walk and not the next of the guide's own order: that order wanders
        // from one part of a land to another and back, and followed to the letter it walked the party 200 and 300 metres
        // between places of the same two or three areas, over and over. The area toured is finished before the next is
        // begun unless a place elsewhere is much nearer; the guide's order only settles between places about as far.)
        let on_route: Vec<(usize, Tile, f64)> = open
            .iter()
            .zip(whole)
            .filter_map(|(t, walk)| {
                let at = self.route.get(&(t.key[0], t.key[1]))?;
                let walk = walk.filter(|walk| *walk <= FAR_TRIP && !self.unreached.1.contains(&t.key))?;
                Some((*at, *t, walk))
            })
            .collect();
        let nearest_place = |keep: &dyn Fn(&Tile) -> bool| on_route.iter().filter(|(_, t, _)| keep(t)).min_by_key(|(at, _, walk)| ((walk / TIE).floor() as i64, *at)).copied();
        let here = nearest_place(&|t| self.area.is_some() && self.area_of(t.key) == self.area.as_deref());
        let any = nearest_place(&|_| true);
        let pick = match (here, any) {
            (Some(here), Some(any)) if here.2 - any.2 > ELSEWHERE => Some(any),
            (here, any) => here.or(any),
        };
        if let Some((_, tile, walk)) = pick {
            return Some((tile, walk));
        }
        let swept = |t: &Tile, walk: f64| self.route.is_empty() || guide::guided(t.key) || walk <= GROUND_TRIP;
        let walks: &[Option<f64>] = &open.iter().zip(walks).map(|(t, w)| w.filter(|w| swept(t, *w))).collect::<Vec<_>>();
        let only = |keep: &dyn Fn(&Tile) -> bool| -> Vec<Option<f64>> { open.iter().zip(walks).map(|(t, w)| w.filter(|_| keep(t))).collect() };
        let here = only(&|t| self.area.is_some() && self.area_of(t.key) == self.area.as_deref());
        // (What is left of an area may lie right across the map from the party: walked to there and back, it was the to
        // and fro the player saw. A place much nearer comes first, and the rest of the area when it is the nearer one.)
        let place = match (nearest(open, &here), nearest(open, &only(&|t| guide::guided(t.key)))) {
            (Some(here), Some(other)) if here.1 - other.1 > ELSEWHERE => Some(other),
            (here, other) => here.or(other),
        };
        let ground = nearest(open, &only(&|t| !guide::guided(t.key) && self.area_of(t.key).is_none()));
        match (place, ground) {
            (Some(place), Some(ground)) if ground.1 * SWEEP < place.1 || place.1 - ground.1 > PAST_UNSEEN => Some(ground),
            (place, ground) => place.or(ground).or_else(|| nearest(open, walks)),
        }
    }

    /// Leaves every spot of the area of `key` for this pass (the way into it drops where nothing leads back).
    fn set_aside_area(&mut self, level: &str, key: [i32; 3]) {
        self.set_aside(level, key);
        let Some(area) = self.area_of(key).map(str::to_string) else { return };
        if let Some((_, all)) = self.tiles.as_ref().filter(|(of, _)| of == level) {
            let of_it: Vec<[i32; 3]> = all.iter().filter(|t| self.area_of(t.key) == Some(area.as_str())).map(|t| t.key).collect();
            self.unreached.1.extend(of_it);
        }
    }

    /// Notes the tiles seen from `from`.
    fn look(&mut self, level: &str, from: Pos) {
        let Some((of, all)) = &self.tiles else { return };
        if of != level {
            return;
        }
        let ship = super::loot::touch::everything_on(level);
        let near = |t: &Tile| {
            let (reach, height) = walled::sight(t, ship);
            flat_distance(t.spot, from) <= reach && (t.spot[1] - from[1]).abs() <= height
        };
        let looked: Vec<&Tile> = all.iter().filter(|t| near(t)).collect();
        // (A guide's place seen is seen on whichever floor.)
        let places: BTreeSet<(i32, i32)> = looked.iter().filter(|t| guide::guided(t.key)).map(|t| (t.key[0], t.key[1])).collect();
        let seen = self.seen.entry(level.to_string()).or_default();
        seen.extend(looked.iter().map(|t| t.key));
        seen.extend(all.iter().filter(|t| places.contains(&(t.key[0], t.key[1]))).map(|t| t.key));
    }

    /// Notes that somebody stopped the walk to the tile `key` at `at`: stopped [`STOPS`] times, the tile is left and
    /// the spot kept clear of.
    fn stop(&mut self, key: [i32; 3], at: Pos) {
        self.stopped = if self.stopped.0 == key { (key, self.stopped.1 + 1) } else { (key, 1) };
        if self.stopped.1 >= STOPS {
            log_info!(LOG, "stopped {STOPS} times on the way to a tile: left, and the spot kept clear of");
            self.unreached.1.insert(key);
            self.turned_back.push(at);
            self.going = None;
            self.stopped = ([0; 3], 0);
        }
    }

    /// The unseen tiles of the level (those left for this pass, those no walk could ever come to, those by `dangers`, those about
    /// where the party fell, `shunned`, and those in the boxes `closed` off, aside).
    fn unseen(&self, level: &str, dangers: &[Pos], shunned: &[Pos], closed: &[[f64; 6]]) -> Vec<Tile> {
        let Some((_, all)) = self.tiles.as_ref().filter(|(of, _)| of == level) else { return Vec::new() };
        let seen = self.seen.get(level);
        let failed = self.failed.get(level);
        let walls = self.walls(level);
        let near = |spots: &[Pos], t: &Tile, reach: f64| spots.iter().any(|d| flat_distance(*d, t.spot) < reach);
        all.iter()
            .filter(|t| {
                !seen.is_some_and(|s| s.contains(&t.key))
                    && !self.unreached.1.contains(&t.key)
                    && !walls.is_some_and(|w| w.has(&t.key))
                    && !failed.is_some_and(|f| f.get(&t.key).is_some_and(|n| *n >= FAILED_TIMES))
                    && !near(dangers, t, CLEAR)
                    && !near(shunned, t, FALL_CLEAR)
                    && !within(closed, t.spot)
            })
            .copied()
            .collect()
    }
}

/// Sends `who` (the host) on exploring its level; the step, or None when nothing of it is left to see that a walk
/// leads to.
pub fn order(player: &mut Player, who: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    let Some(from) = player.bridge.position(who)? else { return Ok(Some(Step::Waited(format!("{name}: nowhere yet")))) };
    let level = match player.state.level.clone() {
        Some(level) => level,
        None => match player.bridge.region(who)? {
            Some(level) => level,
            None => return Ok(Some(Step::Waited(format!("{name}: in no level yet")))),
        },
    };
    if player.story.explore.tiles.as_ref().is_none_or(|(of, _)| *of != level) {
        let capped = super::levels::capped(player)?;
        let Some(map) = player.travel.chart.maps.of(&level) else {
            log_warning!(LOG, "{name}: no map of {level}: it cannot be explored");
            return Ok(None);
        };
        // (A guide's places where there are some, walked to first: they take the party where there is something to do.
        // Then every part of the ground not seen on the way, so that no corner of the map is left. On the ship, where
        // everything is touched, the ground alone.)
        let guided = if super::loot::touch::everything_on(&level) { Vec::new() } else { guide::spots(&level, &map.grid) };
        let places = guided.len();
        // (Every one of the party at the top level: the guide's places only, where the ground earns nothing. The Lower City's plain ground, a thousand parts of it, was roamed over
        // for experience nobody could be given any more, 2026-12-21.)
        let all: Vec<Tile> = guided.into_iter().chain(if capped { Vec::new() } else { tiles(&map.grid) }).collect();
        log_info!(LOG, "{name}: {} spots of {level} to see ({places} of a guide, then {} parts of its ground)", all.len(), all.len() - places);
        player.story.explore.take_up(&level, all);
    }
    if player.story.explore.unreached.0 != name {
        player.story.explore.unreached = (name.to_string(), BTreeSet::new());
        player.story.explore.going = None;
        player.story.explore.spent = Duration::ZERO;
        player.story.explore.counts.clear();
        player.story.explore.fruitless = (0, 0);
    }
    player.story.explore.look(&level, from);
    walled::look_for(player, who, &level, from)?;
    // (Stuck about one spot, a ledge no walk or jump leaves: by another waypoint.)
    match player.story.explore.anchor {
        Some((at, since)) if flat_distance(at, from) < 2.0 && (at[1] - from[1]).abs() < 2.0 => {
            if since.elapsed() > STUCK {
                player.story.explore.anchor = None;
                player.story.explore.stuck += 1;
                if let Some((tile, _, _)) = player.story.explore.going.take() {
                    player.story.explore.leave(&level, tile.key);
                }
                log_info!(LOG, "{name}: stuck about [{:.0}, {:.0}, {:.0}] for a minute", from[0], from[1], from[2]);
                if super::waypoint::start(player, &format!("unstick {}", player.story.explore.stuck)) {
                    return Ok(Some(Step::Acted(format!("{name}: fast travel on"))));
                }
            }
        }
        _ => player.story.explore.anchor = Some((from, Instant::now())),
    }
    // (A fight or a detour to something to be had between: the walk's patience starts anew.)
    let before = player.story.explore.looked.replace(Instant::now());
    let gap = before.map_or(Duration::ZERO, |t| t.elapsed());
    let count = player.story.explore.seen.get(&level).map_or(0, BTreeSet::len);
    // (Never on the ship, where everything is touched: using a thing brings no new ground, and nothing leads back for it.)
    if player.story.explore.barren(if gap <= AWAY { gap } else { Duration::ZERO }, count) && !super::loot::touch::everything_on(&level) {
        log_info!(LOG, "{name}: little new ground of late ({count} tiles seen): the rest is left for another time");
        player.story.explore.counts.clear();
        return Ok(None);
    }
    if before.is_some_and(|t| t.elapsed() > AWAY) {
        if let Some(going) = player.story.explore.going.as_mut() {
            going.2 = Instant::now();
        }
    }
    if let (Some((tile, _, _)), Some(before)) = (player.story.explore.going, before) {
        // (Not by a talk the bot asked for itself: those were counted as being turned back, and the ground left.)
        if player.story.dialog_seen.is_some_and(|t| t > before) && !player.story.talkers.spoke_since(before) {
            player.story.explore.stop(tile.key, from);
        }
    }
    if player.story.explore.going.is_some() && gap <= AWAY {
        player.story.explore.taken += gap;
    }
    if let Some((tile, best, since)) = player.story.explore.going {
        // (Nearer by what is left of the way: a walk through a door that leads elsewhere gets no nearer in a straight line
        // for its whole first part, and every tile beyond one was given up after a minute.)
        let left = player.travel.chart.left(&format!("explore {:?}", tile.key), from);
        if player.story.explore.seen.get(&level).is_some_and(|s| s.contains(&tile.key)) {
            player.story.explore.going = None;
        } else if let Some(d) = left.filter(|d| best == f64::MAX && *d > TRIP.max(3.0 * player.story.explore.estimate + 100.0) && !super::loot::touch::everything_on(&level)) {
            // (The walk the tile was chosen for was a short one and the map's way is far longer, round doors and drops the first search did not know: not walked for minutes
            // before the patience runs out, 2026-12-21: 176 m chosen, 2,655 m by the way, left after two minutes and forty seconds.)
            log_info!(LOG, "{name}: the map's way to {:?} is {d:.0} m, not the {:.0} m it was chosen for: left for now", tile.spot, player.story.explore.estimate);
            player.story.explore.leave(&level, tile.key);
        } else if let Some(d) = left.filter(|d| *d < best - 2.0 && player.story.explore.taken < TILE_TIME) {
            player.story.explore.going = Some((tile, d, Instant::now()));
        } else if player.travel.chart.short().is_some_and(|short| short > NO_ROUTE_SHORT) {
            // (The map has no way to it from here: left at once, not walked at and about for minutes while the walk's patience
            // keeps starting anew.)
            log_info!(LOG, "{name}: the map has no way to {:?} from here: left for now", tile.spot);
            player.story.explore.leave(&level, tile.key);
            player.story.explore.in_vain(name, count);
        } else if since.elapsed() > PATIENCE || player.story.explore.taken >= TILE_TIME {
            log_info!(LOG, "{name}: no nearer the ground at {:?}: left for now", tile.spot);
            player.story.explore.leave(&level, tile.key);
            player.story.explore.in_vain(name, count);
        }
    }
    if player.story.explore.going.is_none() {
        // (No more roaming after ground that does not come: what is left to do about the level, and then it is done.)
        if player.story.explore.spent_out() {
            return extras(player, who, &level, from, name);
        }
        // (A sidequest a short walk away first: what a quest marker shows is a quest's next place.)
        if let Some(step) = quests(player, who, &level, from, name, Some(QUEST_WALK))? {
            return Ok(Some(step));
        }
        // (A lever, a switch or a button of a puzzle close by is tried as the party comes by: no puzzle is passed.)
        if let Some(step) = tinker(player, who, &level, from, name, Some(TOOL_NEAR))? {
            return Ok(Some(step));
        }
        // (And a mound of dirt not far off is dug open, with the shovel the host fetches for it: no buried chest is passed. Not while the party grows a level: a chest
        // is no experience, and the last pass digs.)
        if !focus::xp_first(player, name, &level) {
            if let Some(step) = treasure::hunt(player, who, &level, from, name, Some(MOUND_NEAR))? {
                return Ok(Some(step));
            }
        }
        // (Clear of what is too strong for the party yet: what it fell to, and what it cannot be expected to beat.)
        let mut dangers = travel::dangers(player, from)?;
        dangers.extend(super::hunt::beyond(player, who, from)?);
        dangers.extend(player.story.explore.turned_back.iter().copied());
        let strength = player.bridge.level(who)?.unwrap_or(1);
        let fell: Vec<Pos> = player.story.hunt.deathly(strength, &level).collect();
        let closed = closed_off(player, &level);
        let open: Vec<Tile> = player.story.explore.unseen(&level, &dangers, &fell, &closed).into_iter().filter(|t| !areas::beyond(player, &level, t.spot)).collect();
        let (open, focused) = focus::narrow(player, name, &level, open);
        if open.is_empty() {
            let step = extras(player, who, &level, from, name)?;
            return Ok(step.or_else(|| look_again(player, &level, name)));
        }
        let spots: Vec<Pos> = open.iter().map(|t| t.spot).collect();
        let Some(mut walks) = super::chart::walks_to(player, who, from, &spots)? else { return Ok(Some(Step::Waited(format!("{name}: standing off the map")))) };
        // (Only what is a short walk off is walked to: spot after spot at the other end of the land, each a long walk
        // or a journey for itself, was the roaming the player saw.)
        let mut whole = walks.clone();
        // (On the ship, which nothing leads back to, however long its corridors wind.)
        let ship = super::loot::touch::everything_on(&level);
        for walk in &mut walks {
            *walk = walk.filter(|walk| ship || *walk <= TRIP);
        }
        // (The nearest by the walk is asked of the map's way itself before it is walked to: a tile the costs reach and the
        // way does not, as it stands now, is left at once, not after a walk of minutes.)
        let mut chosen = None;
        let mut tried = 0;
        while tried < CANDIDATES {
            let Some((tile, walk)) = player.story.explore.next_of_tour(&open, &walks, &whole) else { break };
            tried += 1;
            match super::chart::short_of(player, who, from, tile.spot)? {
                Some(short) if short > TILE_SHORT => {
                    log_info!(LOG, "{name}: the map's way ends {short:.0} m short of the ground at [{:.0}, {:.0}, {:.0}]: left", tile.spot[0], tile.spot[1], tile.spot[2]);
                    player.story.explore.leave(&level, tile.key);
                    if let Some(i) = open.iter().position(|t| t.key == tile.key) {
                        walks[i] = None;
                        whole[i] = None;
                    }
                }
                _ if super::chart::comes_back(player, who, from, tile.spot)? == Some(false) => {
                    log_info!(LOG, "{name}: the way to the ground at [{:.0}, {:.0}, {:.0}] drops into a pit nothing leads back out of: left", tile.spot[0], tile.spot[1], tile.spot[2]);
                    // (For this pass only: the drop may be one right by where the party stands, and every tile beyond it
                    // was counted against so, dozens left for good. Its neighbours lie past the same drop and are left
                    // with it: asked one by one, fifty of them stood the party for half a minute.)
                    player.story.explore.set_aside_area(&level, tile.key);
                    for (i, t) in open.iter().enumerate() {
                        if player.story.explore.unreached.1.contains(&t.key) {
                            walks[i] = None;
                            whole[i] = None;
                        }
                    }
                }
                _ => {
                    chosen = Some((tile, walk));
                    break;
                }
            }
        }
        if chosen.is_none() && tried >= CANDIDATES {
            return Ok(Some(Step::Acted(format!("{name}: looking for the way on"))));
        }
        let (tile, walk) = if let Some(chosen) = chosen {
            chosen
        } else {
            // (Where everything is to be touched, the prologue's ship, what no walk led to is tried once more first.)
            if let Some(step) = look_again(player, &level, name) {
                return Ok(Some(step));
            }
            // (Nothing unseen a short walk off: one journey to where the most of it lies together for the way there, by
            // the map first where that is much shorter; where no such group is left, what is left is scattered or shut,
            // and the story is the way on.)
            log_info!(LOG, "{name}: nothing unseen is a short walk from [{:.0}, {:.0}, {:.0}]", from[0], from[1], from[2]);
            if player.story.explore.pictured.as_ref().is_none_or(|(of, at)| of != &level || at.elapsed() > Duration::from_secs(1800)) {
                player.story.explore.pictured = Some((level.clone(), Instant::now()));
                picture(player, &level, &open, &walks, from);
            }
            // (In a pocket, a ledge a failed jump left the host on, nothing is out of reach yet: out of it by the map
            // first. One run took a whole land to be explored from such a ledge, with 400 places of it unseen.)
            if let Some(step) = super::waypoint::escape(player, who, name)? {
                return Ok(Some(step));
            }
            let left: Vec<usize> = (0..open.len()).filter(|&i| !player.story.explore.unreached.1.contains(&open[i].key)).collect();
            let spots: Vec<Pos> = left.iter().map(|&i| open[i].spot).collect();
            let mut by_map = super::waypoint::nearest_to_each(player, who, &spots)?;
            by_map.iter_mut().for_each(|found| *found = found.take().filter(|(place, _)| !player.story.explore.brought_of_late(place)));
            let walked: Vec<Option<f64>> = left.iter().map(|&i| whole[i]).collect();
            let places: Vec<bool> = left.iter().map(|&i| guide::guided(open[i].key)).collect();
            let (on_foot, mapped) = (walked.iter().flatten().count(), by_map.iter().flatten().count());
            log_info!(LOG, "{name}: of {} places left, {on_foot} have a walk from here and {mapped} one from a waypoint", spots.len());
            let worth = |now: f64, then: f64| super::waypoint::worth_it(player, now, then);
            // (On the ship the nearest of what is left is walked to, however it lies: eleven places of it with a walk to each were
            // called scattered, and the ship left for good, 2026-12-17.)
            let nearest = walked.iter().enumerate().filter_map(|(i, w)| w.map(|w| (i, w))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| (i, None));
            let chosen = if ship { nearest } else { group(&spots, &places, &walked, &by_map, &worth) };
            let Some((best, place)) = chosen else {
                if focused {
                    return Ok(Some(Step::Acted(focus::widen(player, name, &open))));
                }
                if player.story.explore.reported.as_ref() != Some(&(level.clone(), open.len())) {
                    log_info!(LOG, "{name}: the {} places left are scattered or shut: left for later: {}", open.len(), clusters(&open));
                    player.story.explore.reported = Some((level.clone(), open.len()));
                }
                return Ok(None);
            };
            if let Some(place) = place {
                if bring(player, who, &place) {
                    log_info!(LOG, "{name}: by the map to {place}, for the unseen ground about [{:.0}, {:.0}, {:.0}]", spots[best][0], spots[best][1], spots[best][2]);
                    return Ok(Some(Step::Acted(format!("{name}: fast travel on to {place}"))));
                }
            }
            match walked[best] {
                Some(walk) => (open[left[best]], walk),
                // (No walk from here, and the journey cannot be begun now: waited for a while.)
                None if player.story.explore.held_up.get_or_insert_with(Instant::now).elapsed() < HELD_UP => return Ok(Some(Step::Waited(format!("{name}: waiting to travel on")))),
                None => {
                    player.story.explore.held_up = None;
                    return Ok(None);
                }
            }
        };
        // (A long way to the route's next place is begun at the waypoint much nearer it.)
        if walk > TRIP {
            if let Some((place, _, then)) = super::waypoint::shortest_from(player, who, &[tile.spot])? {
                if super::waypoint::worth_it(player, walk, then) && !player.story.explore.brought_of_late(&place) && bring(player, who, &place) {
                    log_info!(LOG, "{name}: by the map to {place}, {then:.0} m from the next place of the route ({walk:.0} m from here)");
                    return Ok(Some(Step::Acted(format!("{name}: fast travel on to {place}"))));
                }
            }
        }
        let area = player.story.explore.area_of(tile.key).map(str::to_string);
        if area != player.story.explore.area {
            if let Some(area) = &area {
                log_info!(LOG, "{name}: on to the area {area}");
            }
            player.story.explore.area.clone_from(&area);
        }
        let seen = player.story.explore.seen.get(&level).map_or(0, BTreeSet::len);
        let what = guide::name(&level, tile.key).unwrap_or_else(|| "the ground".to_string());
        log_info!(LOG, "{name}: on to {what} at [{:.0}, {:.0}, {:.0}] ({walk:.0} m walk; {seen} seen, {} to go)", tile.spot[0], tile.spot[1], tile.spot[2], open.len());
        player.story.explore.going = Some((tile, f64::MAX, Instant::now()));
        (player.story.explore.taken, player.story.explore.estimate) = (Duration::ZERO, walk);
    }
    let Some((tile, _, _)) = player.story.explore.going else { return Ok(Some(Step::Acted(format!("{name}: looking for the way on")))) };
    let towards = format!("explore {:?}", tile.key);
    player.travel.heading(&towards, name);
    let hopped = super::chart::hop(player, who, from, tile.spot, &towards, name)?;
    let short = player.travel.chart.short().filter(|short| *short > TILE_SHORT);
    // (A way dropped for a door that stays shut or a jump not to be made is found again without it: the tile is not held to
    // be out of reach for it, as a dozen were behind one shop door.)
    if (hopped != Some(true) && !(hopped == Some(false) && player.travel.chart.finding_afresh())) || short.is_some() {
        if let Some(short) = short.filter(|_| hopped == Some(true)) {
            log_info!(LOG, "{name}: the map's way ends {short:.0} m short of the ground at {:?}: left for this pass", tile.spot);
        }
        player.story.explore.leave(&level, tile.key);
        if hopped == Some(true) {
            player.story.explore.in_vain(name, count);
        }
    }
    Ok(Some(Step::Acted(format!("{name}: exploring"))))
}

/// The tile of `open` the shortest walk leads to (`walks` in the same order), with that walk.
fn nearest(open: &[Tile], walks: &[Option<f64>]) -> Option<(Tile, f64)> {
    open.iter().zip(walks).filter_map(|(t, w)| w.filter(|w| *w <= NEAREST_CAP).map(|w| (*t, w))).min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Of the unseen `spots`, the one to journey to when none is a short walk off: that of the largest group for the walk to
/// it, walked from here (`walked`) or from a waypoint (`by_map`: its name and the walk). With it the waypoint to go by,
/// where that saves much. Only what a walk leads to counts, a guide's place (`places` says which are) for more than bare
/// ground. None when no group of any size is left within reach.
fn group(spots: &[Pos], places: &[bool], walked: &[Option<f64>], by_map: &[Option<(String, f64)>], worth_it: &dyn Fn(f64, f64) -> bool) -> Option<(usize, Option<String>)> {
    let reached = |i: usize| walked[i].is_some() || by_map[i].is_some();
    let size = |i: usize| {
        let near = (0..spots.len()).filter(|&j| reached(j) && flat_distance(spots[j], spots[i]) <= GROUP);
        let (guided, bare): (Vec<usize>, Vec<usize>) = near.partition(|&j| places[j]);
        guided.len() + bare.len() / GROUND_PER_PLACE
    };
    let trip = |i: usize| match (walked[i], by_map[i].as_ref().map(|(_, walk)| *walk)) {
        (Some(here), Some(there)) => Some(here.min(there)),
        (here, there) => here.or(there),
    };
    let worth = |i: usize| trip(i).filter(|walk| *walk <= FAR_TRIP).map(|walk| (i, size(i) as f64 / walk.max(NO_TRIP), size(i)));
    let (best, _, _) = (0..spots.len()).filter_map(worth).filter(|(_, _, size)| *size >= WORTH_A_JOURNEY).max_by(|a, b| a.1.total_cmp(&b.1))?;
    let place = by_map[best].as_ref().filter(|(_, walk)| walked[best].is_none_or(|here| worth_it(here, *walk))).map(|(place, _)| place.clone());
    Some((best, place))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tile at `east` tiles, its spot on the ground.
    fn tile(east: i32, y: f64) -> Tile {
        Tile { key: [east, 0, (y / 6.0) as i32], spot: [f64::from(east) * 20.0 + 10.0, y, 10.0] }
    }

    #[test]
    fn a_pass_that_brings_little_new_ground_is_left() {
        let mut explorer = Explorer::default();
        let minute = Duration::from_secs(60);
        assert!((0..10).all(|m| !explorer.barren(minute, 100 + 2 * m)), "no verdict before a stretch is out");
        assert!(!explorer.barren(minute, 120), "twenty tiles in ten minutes: on");
        let mut explorer = Explorer::default();
        assert!((0..10).all(|m| !explorer.barren(minute, 400 + m / 4)));
        assert!((0..3).any(|m| explorer.barren(minute, 402 + m / 4)), "a handful in ten minutes: left");
    }

    #[test]
    fn the_way_down_into_the_morgue_lies_in_no_closed_box() {
        assert!(!limits::OFF_LIMITS.iter().any(|(_, boxed, _)| within(&[*boxed], [-260.1, 21.2, 12.5])));
    }
    #[test]
    fn walks_that_bring_nothing_new_end_the_pass() {
        let mut explorer = Explorer::default();
        for seen in [100, 100, 104, 104] {
            explorer.in_vain("pass", seen);
            assert!(!explorer.spent_out(), "new ground in between: counted afresh");
        }
        for _ in 0..FRUITLESS {
            explorer.in_vain("pass", 104);
        }
        assert!(explorer.spent_out(), "so many in a row with nothing new");
    }

    #[test]
    fn a_tile_no_walk_got_to_twice_is_left_for_good_and_remembered() {
        let mut explorer = Explorer { tiles: Some(("A".into(), vec![tile(0, 0.0), tile(1, 0.0)])), ..Explorer::default() };
        explorer.leave("A", [1, 0, 0]);
        assert!(explorer.unreached.1.contains(&[1, 0, 0]), "left for this pass");
        explorer.unreached.1.clear();
        assert_eq!(explorer.unseen("A", &[], &[], &[]).len(), 2, "one failure: tried again in another pass");
        explorer.leave("A", [1, 0, 0]);
        explorer.unreached.1.clear();
        assert_eq!(explorer.unseen("A", &[], &[], &[]).iter().map(|t| t.key).collect::<Vec<_>>(), vec![[0, 0, 0]], "two failures: for good");
        let kept = explorer.failures();
        let mut again = Explorer::default();
        again.restore(&kept, &(String::new(), BTreeSet::new()));
        assert_eq!(again.failures(), kept, "kept across runs");
    }

    #[test]
    fn ground_in_a_closed_off_box_is_no_ground_to_explore() {
        let boxes = [limits::OFF_LIMITS[0].1];
        assert!(within(&boxes, [-150.0, 22.0, -190.0]), "inside Moonrise Towers");
        assert!(!within(&boxes, [-150.0, 22.0, -60.0]), "on the road outside");
        assert!(!within(&[], [-150.0, 22.0, -190.0]), "no box, no ground closed off");
        let gauntlet: Vec<_> = limits::OFF_LIMITS.iter().filter(|(of, b, _)| *of == "SCL_Main_A" && b[5] < 1.0e8).map(|(_, b, _)| *b).collect();
        assert_eq!(gauntlet.len(), 1, "the one box of the lands that holds some heights only");
        assert!(within(&gauntlet, [-766.0, -26.0, -727.0]), "the Faith-Leap's dais");
        assert!(!within(&gauntlet, [-766.0, 25.0, -727.0]), "the lands' surface above the trials");
        assert!(!within_flat(&gauntlet, [-766.0, 0.0, -727.0]), "a marker whose height is not known is not shut out by a box of some heights");
        let explorer = Explorer { tiles: Some(("A".into(), vec![tile(0, 0.0), tile(1, 0.0)])), ..Explorer::default() };
        assert_eq!(explorer.unseen("A", &[], &[], &[[0.0, 20.0, 0.0, 20.0, -1.0e9, 1.0e9]]).iter().map(|t| t.key).collect::<Vec<_>>(), vec![[1, 0, 0]], "the tile in the box is left out");
    }

    #[test]
    fn a_tour_finishes_its_area_before_the_next() {
        let mut explorer = Explorer { tiles: Some(("A".into(), vec![tile(0, 0.0), tile(1, 0.0), tile(2, 0.0)])), ..Explorer::default() };
        explorer.areas = [((0, 0), "village".to_string()), ((1, 0), "cliffs".to_string()), ((2, 0), "village".to_string())].into();
        let open = [tile(0, 0.0), tile(1, 0.0), tile(2, 0.0)];
        let walks = [Some(100.0), Some(20.0), Some(150.0)];
        assert_eq!(explorer.next_of_tour(&open, &walks, &walks).map(|(t, _)| t.key), Some([1, 0, 0]), "no area yet: the nearest");
        explorer.area = Some("village".into());
        assert_eq!(explorer.next_of_tour(&open, &walks, &walks).map(|(t, _)| t.key), Some([0, 0, 0]), "the village first");
        assert_eq!(explorer.next_of_tour(&open, &[None, Some(20.0), None], &[None, Some(20.0), None]).map(|(t, _)| t.key), Some([1, 0, 0]), "nothing of it reached: the nearest");
        explorer.set_aside_area("A", [0, 0, 0]);
        assert!(explorer.unreached.1.contains(&[2, 0, 0]), "the area is left together");
    }

    #[test]
    fn a_guide_s_places_come_first_and_ground_much_nearer_is_swept_on_the_way() {
        let place = Tile { key: [100_001, 100_001, 0], spot: [500.0, 0.0, 10.0] };
        assert!(guide::guided(place.key) && !guide::guided(tile(0, 0.0).key));
        let explorer = Explorer::default();
        let open = [tile(0, 0.0), place];
        assert_eq!(explorer.next_of_tour(&open, &[Some(30.0), Some(50.0)], &[Some(30.0), Some(50.0)]).map(|(t, _)| t.key), Some(place.key), "the guide's place, though a little farther");
        assert_eq!(explorer.next_of_tour(&open, &[Some(20.0), Some(300.0)], &[Some(20.0), Some(300.0)]).map(|(t, _)| t.key), Some([0, 0, 0]), "ground at hand before a long walk");
        assert_eq!(
            explorer.next_of_tour(&open, &[Some(90.0), Some(150.0)], &[Some(90.0), Some(150.0)]).map(|(t, _)| t.key),
            Some([0, 0, 0]),
            "nor sixty metres past unseen ground, though not twice as far"
        );
        assert_eq!(explorer.next_of_tour(&open, &[Some(300.0), None], &[Some(300.0), None]).map(|(t, _)| t.key), Some([0, 0, 0]), "then every part of the ground");
        let other = Tile { key: [100_002, 100_001, 0], spot: [600.0, 0.0, 10.0] };
        let mut touring = Explorer { area: Some("far".into()), ..Explorer::default() };
        touring.areas = [((100_001, 100_001), "far".to_string())].into();
        assert_eq!(touring.next_of_tour(&[place, other], &[Some(170.0), Some(30.0)], &[Some(170.0), Some(30.0)]).map(|(t, _)| t.key), Some(other.key), "not across the map for the area's leftover");
        assert_eq!(touring.next_of_tour(&[place, other], &[Some(70.0), Some(30.0)], &[Some(70.0), Some(30.0)]).map(|(t, _)| t.key), Some(place.key), "a little farther is still the area's");
    }

    #[test]
    fn bare_ground_far_off_is_not_walked_to_where_a_guide_tells_of_the_level() {
        let explorer = Explorer { route: [((100_001, 100_001), 0)].into(), ..Explorer::default() };
        let open = [tile(0, 0.0)];
        assert_eq!(explorer.next_of_tour(&open, &[Some(30.0)], &[Some(30.0)]).map(|(t, _)| t.key), Some([0, 0, 0]), "swept in passing");
        assert_eq!(explorer.next_of_tour(&open, &[Some(90.0)], &[Some(90.0)]), None, "no trip of its own");
    }

    #[test]
    fn with_nothing_near_one_journey_is_made_to_the_largest_group_for_the_way() {
        let mut spots: Vec<Pos> = (0..8).map(|i| [300.0 + f64::from(i), 0.0, 0.0]).collect();
        spots.push([180.0, 0.0, 0.0]);
        let walked: Vec<Option<f64>> = spots.iter().map(|s| Some(s[0])).collect();
        let none: Vec<Option<(String, f64)>> = vec![None; spots.len()];
        let places = vec![true; spots.len()];
        let worth = |now: f64, then: f64| then + 150.0 < now;
        assert_eq!(group(&spots, &places, &walked, &none, &worth).map(|(i, place)| (i < 8, place)), Some((true, None)), "the group, not the lone spot nearer");
        let by_map: Vec<Option<(String, f64)>> = spots.iter().map(|_| Some(("Cliffs".to_string(), 90.0))).collect();
        assert_eq!(group(&spots, &places, &walked, &by_map, &worth).and_then(|(_, place)| place), Some("Cliffs".to_string()), "by the map where that saves much");
        assert_eq!(group(&spots[8..], &places[8..], &walked[8..], &none[8..], &worth), None, "a lone spot is not journeyed for");
        let bare = vec![false; spots.len()];
        assert_eq!(group(&spots[..8], &bare[..8], &walked[..8], &none[..8], &worth), None, "nor a few patches of bare ground");
        let cut_off: Vec<Option<f64>> = walked.iter().enumerate().map(|(i, w)| w.filter(|_| i == 0)).collect();
        assert_eq!(group(&spots[..8], &places[..8], &cut_off[..8], &none[..8], &worth), None, "what no walk leads to is not counted");
    }

    #[test]
    fn the_guide_s_places_are_walked_to_nearest_first_and_its_order_settles_ties() {
        let place = |n: i32| Tile { key: [100_001 + n, 100_001, 0], spot: [500.0 + f64::from(n), 0.0, 10.0] };
        let explorer = Explorer { route: (0..8).map(|n| ((100_001 + n, 100_001), n as usize)).collect(), ..Explorer::default() };
        let open: Vec<Tile> = (0..8).rev().map(place).collect();
        // (The walks in the order of `open`: the last of the route first.)
        let walks = |far: [f64; 8]| far.iter().rev().map(|w| Some(*w)).collect::<Vec<_>>();
        let pick = |far: [f64; 8]| explorer.next_of_tour(&open, &walks(far), &walks(far)).map(|(t, _)| t.key[0] - 100_001);
        assert_eq!(pick([200.0, 90.0, 300.0, 300.0, 300.0, 300.0, 70.0, 65.0]), Some(7), "the nearest, whatever its place in the guide's order");
        assert_eq!(pick([200.0, 90.0, 50.0, 300.0, 30.0, 300.0, 70.0, 65.0]), Some(4));
        assert_eq!(pick([200.0, 55.0, 52.0, 300.0, 300.0, 300.0, 300.0, 300.0]), Some(1), "about as near: the guide's order");
        assert_eq!(pick([200.0, 66.0, 52.0, 300.0, 300.0, 300.0, 300.0, 300.0]), Some(2), "a step nearer than that: the nearer");
        let gone = [None, Some(10.0)];
        assert_eq!(explorer.next_of_tour(&[place(0), place(1)], &gone, &gone).map(|(t, _)| t.key), Some(place(1).key), "what no walk leads to is passed over");
    }

    #[test]
    fn the_area_toured_is_finished_before_the_next_unless_a_place_elsewhere_is_much_nearer() {
        let place = |n: i32| Tile { key: [100_001 + n, 100_001, 0], spot: [500.0 + f64::from(n), 0.0, 10.0] };
        let mut explorer = Explorer { route: (0..2).map(|n| ((100_001 + n, 100_001), n as usize)).collect(), area: Some("village".into()), ..Explorer::default() };
        explorer.areas = [((100_001, 100_001), "village".to_string()), ((100_002, 100_001), "forest".to_string())].into();
        let open = [place(0), place(1)];
        let pick = |village: f64, forest: f64| explorer.next_of_tour(&open, &[Some(village), Some(forest)], &[Some(village), Some(forest)]).map(|(t, _)| t.key[0] - 100_001);
        assert_eq!(pick(60.0, 20.0), Some(0), "forty metres nearer elsewhere: the area first");
        assert_eq!(pick(80.0, 20.0), Some(1), "sixty metres nearer elsewhere: the area is left for it");
        assert_eq!(pick(300.0, 290.0), Some(0), "about as near: the area toured");
    }

    #[test]
    fn the_unseen_ground_the_shortest_walk_leads_to_is_walked_next() {
        let mut explorer = Explorer { tiles: Some(("A".into(), vec![tile(0, 0.0), tile(1, 0.0), tile(2, 0.0), tile(3, 0.0), tile(1, 12.0)])), ..Explorer::default() };
        explorer.look("A", [10.0, 0.0, 10.0]);
        let open = explorer.unseen("A", &[], &[], &[]);
        assert_eq!(open.iter().map(|t| t.key).collect::<Vec<_>>(), vec![[2, 0, 0], [3, 0, 0], [1, 0, 2]], "the neighbour is seen from here, the floor above is not");
        assert_eq!(nearest(&open, &[None, Some(50.0), Some(60.0)]).map(|(t, _)| t.key), Some([3, 0, 0]), "by the walk, not the crow's flight");
        assert_eq!(nearest(&open, &[None; 3]), None);
        let open = explorer.unseen("A", &[[70.0, 0.0, 10.0]], &[], &[]);
        assert_eq!(open.iter().map(|t| t.key).collect::<Vec<_>>(), vec![[1, 0, 2]], "clear of what is too strong");
        explorer.unreached.1.insert([1, 0, 2]);
        assert_eq!(explorer.unseen("A", &[], &[], &[])[0].key, [2, 0, 0]);
        explorer.stop([2, 0, 0], [40.0, 0.0, 10.0]);
        assert!(explorer.turned_back.is_empty(), "one talk stops nothing");
        explorer.stop([2, 0, 0], [40.0, 0.0, 10.0]);
        assert_eq!(explorer.turned_back, vec![[40.0, 0.0, 10.0]]);
        assert!(explorer.unreached.1.contains(&[2, 0, 0]));
    }
}
