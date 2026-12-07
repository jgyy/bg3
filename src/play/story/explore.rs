//! Exploring a level as a thorough player does before moving the story on: every part of its walkable ground is walked
//! to, the nearest unseen by the walk there first, and what stands there is looted, talked to and fought on the way.
//! What is too strong for the party is kept clear of (and come back to once it is stronger), what no walk leads to is
//! left for this pass (by another waypoint where the walker stands cut off from the rest), and what was seen is kept
//! across runs.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::{Duration, Instant};

use super::travel;
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::map::tiles::{tiles, Tile};
use crate::play::{Player, Step};
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.explore");

/// How near a tile's spot the party has seen the tile.
const SEEN: f64 = 18.0;
/// How far apart in height it may stand and still have seen it.
const SEEN_HEIGHT: f64 = 6.0;
/// How long a walk may get no nearer its tile before the tile is left for this pass (a way round goes the wrong way
/// for a while).
const PATIENCE: Duration = Duration::from_secs(60);
/// How many waypoints are tried when no walk leads on and none is known to (every waypoint of the region, the places
/// the walks from the others do not come to being among them).
const EXPLORE_TRIES: usize = 12;
/// How long the walk to one tile may take in all (ways that flip to and fro get no nearer for good, yet now and
/// then).
const TILE_TIME: Duration = Duration::from_secs(180);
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
/// How near a tile that no walk got to the tiles are that are left with it for the pass, in metres, and how far apart in
/// height they may stand.
const NEIGHBOURS: f64 = 50.0;
/// How far apart in height such neighbours may stand.
const NEIGHBOUR_HEIGHT: f64 = 12.0;

/// Ground kept out of until an objective is reached, by level: the level, the box (east and west, north and south, in
/// metres), and the objective whose coming lifts it. Moonrise Towers is the Absolute's fortress: its guards turn on
/// trespassers (a fight the party at the level it has then cannot win: the first run fell there again and again), and
/// storming it is an objective of its own.
const OFF_LIMITS: [(&str, [f64; 6], &str); 6] = [
    ("SCL_Main_A", [-260.0, -40.0, -310.0, -95.0, -1.0e9, 1.0e9], "storm Moonrise Towers up to the door of its roof"),
    // (The road to the towers' gate, where an army's guards take the party and a scene sets it down in the prison pocket far to the
    // east, its belongings taken and the only way out a portal that kills: the explorer went in at about [-282, -20] on 2026-12-07.)
    ("SCL_Main_A", [-345.0, -255.0, -60.0, 60.0, -1.0e9, 1.0e9], "storm Moonrise Towers up to the door of its roof"),
    // (The ground before the towers' gate to the south, where a bag of supplies lies by the road (the hunt for food went for it on 2026-12-07):
    // the gate's watchers are the party's jailers, and no food is worth the prison pocket.)
    ("SCL_Main_A", [-140.0, -40.0, -105.0, -40.0, -1.0e9, 1.0e9], "storm Moonrise Towers up to the door of its roof"),
    // (The prison pocket of the towers: no walk of the explorer's is to lead there before the assault, by the gate or the portal.)
    ("SCL_Main_A", [480.0, 720.0, -740.0, -540.0, -1.0e9, 1.0e9], "storm Moonrise Towers up to the door of its roof"),
    // (The githyanki crèche's halls lie a land away from the pass on the map: the pass is not explored from inside them, where its
    // warriors are above the party's level and no walk leads back out to the trail.)
    ("CRE_Main_A", [1000.0, 3000.0, -3000.0, 3000.0, -1.0e9, 1.0e9], "storm Moonrise Towers up to the door of its roof"),
    // (The Gauntlet of Shar's trial halls and the library beneath them, below the surface of the lands (the box's last two numbers are the
    // heights it holds): the Faith-Leap's path runs over a void, and the party that explored there fell to its death again and again; the
    // trials are the walkthrough's, each begun at its statue, and no ground of theirs is walked for the sake of seeing it.)
    ("SCL_Main_A", [-870.0, -660.0, -800.0, -690.0, -70.0, 8.0], "storm Moonrise Towers up to the door of its roof"),
];

/// The boxes of `level` the party keeps out of now (those whose objective it has not come to).
fn closed_off(player: &Player, level: &str) -> Vec<[f64; 6]> {
    let reached = player.story.furthest.get(level).copied();
    OFF_LIMITS
        .iter()
        .filter(|(of, _, until)| *of == level && super::walkthrough::MAIN_LINE.iter().position(|o| o.name == *until).is_some_and(|at| reached.is_none_or(|reached| reached < at)))
        .map(|(_, boxed, _)| *boxed)
        .collect()
}

/// Whether the party has not come yet to the objective `until` in `level` (its furthest there is short of it).
pub(crate) fn not_yet(player: &Player, level: &str, until: &str) -> bool {
    let reached = player.story.furthest.get(level).copied();
    super::walkthrough::MAIN_LINE.iter().position(|o| o.name == until).is_some_and(|at| reached.is_none_or(|reached| reached < at))
}

/// Whether `at` lies in one of `boxes` (east, north and height each between the box's two numbers for it).
fn within(boxes: &[[f64; 6]], at: Pos) -> bool {
    boxes.iter().any(|b| at[0] >= b[0] && at[0] <= b[1] && at[2] >= b[2] && at[2] <= b[3] && at[1] >= b[4] && at[1] <= b[5])
}

/// Whether the east and north of `at` lie in one of the boxes that hold every height (a point whose height is not known is
/// left out of the boxes that hold some: a marker's spot may lie above the cellar that is closed off).
fn within_flat(boxes: &[[f64; 6]], at: Pos) -> bool {
    boxes.iter().filter(|b| b[4] <= -1.0e8 && b[5] >= 1.0e8).any(|b| at[0] >= b[0] && at[0] <= b[1] && at[2] >= b[2] && at[2] <= b[3])
}

/// Whether `at` in `level` is ground the party keeps out of now.
pub(crate) fn off_limits(player: &Player, level: &str, at: Pos) -> bool {
    within(&closed_off(player, level), at)
}

/// The side of a tile, in metres (see `crate::map::tiles`).
const TILE_SIDE: f64 = 20.0;
/// How near a waypoint the party stands to have been to it (the game unlocks one as a party member comes by).
const BY_THE_SHRINE: f64 = 4.0;
/// How many waypoints in a row no walk may lead to before the rest are let be, and for how long.
const SHRINES_FAIL: u32 = 3;
/// How long the waypoints are let be then.
const SHRINES_OFF: Duration = Duration::from_secs(10 * 60);
/// How long a walk to a quest marker may be for it to be gone to before the ground is explored (a short sidequest, in metres).
const QUEST_WALK: f64 = 160.0;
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

/// What is pulled and pressed once each, as the party comes by (their names tell: a lever, a switch, a button, what a puzzle
/// is made of).
const PULLED: [&str; 12] = ["lever", "switch", "button", "crank", "wheel", "valve", "handle", "pedestal", "orb", "sigil", "glyph", "idol"];
/// What is left alone whatever it is called: traps and bombs, the ship's helm (it starts the crash), a gate's or a platform's
/// own (the walkthrough works those), what holds somebody's, the Silent Library's armed false buttons, the mind-drain machine's
/// levers (one kills its captives) and the Morgue's cliff door lever (it opens only after a hidden one in the lab).
const LEFT_ALONE: [&str; 17] = [
    "trap",
    "bomb",
    "explosive",
    "grenade",
    "mimic",
    "helm",
    "transponder",
    "console",
    "panel",
    "gate",
    "elevator",
    "cable",
    "falsebutton",
    "transformchamber",
    "cliffdoorlever",
    // (The githyanki infirmary's device takes a point off three abilities for good.)
    "infirmary",
    "device",
];
/// How long the walk up to one of them may take before it is left.
const TOOL_TIME: Duration = Duration::from_secs(90);
/// How near one is, as the party explores, to be gone to at once, in metres (the rest wait for the ground to be seen).
const TOOL_NEAR: f64 = 40.0;

/// How wide, in metres, an area is that the tiles no walk leads to are told by.
const AREA: f64 = 50.0;
/// How many such areas are told.
const MOST_AREAS: usize = 12;

/// What exploring remembers.
#[derive(Debug, Clone, Default)]
pub struct Explorer {
    /// the level's tiles, and which level they are of
    tiles: Option<(String, Vec<Tile>)>,
    /// the tiles seen, by level (kept across runs)
    pub seen: BTreeMap<String, BTreeSet<[i32; 3]>>,
    /// the tiles no walk led to in this pass, and the objective of the pass
    unreached: (String, BTreeSet<[i32; 3]>),
    /// how many times no walk led to each tile, by level (kept across runs: a tile that was left [`FAILED_TIMES`] times is
    /// no tile to walk to again)
    failed: BTreeMap<String, BTreeMap<[i32; 3], u32>>,
    /// the tile walked to now, the nearest the walk got to it, and when it got that near
    going: Option<(Tile, f64, Instant)>,
    /// how long the walk to it has taken (interruptions aside)
    taken: Duration,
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
    /// the level and the number of tiles left that no walk leads to, as last told in the log
    reported: Option<(String, usize)>,
    /// the waypoints of a level (the objects named so) and where each stands, looked for once for each level
    shrines: Option<(String, Vec<(String, Pos)>)>,
    /// the waypoints the party has stood by (or given up on), by level
    pub(crate) stood_by: BTreeMap<String, BTreeSet<String>>,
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
}

impl Explorer {
    /// Forgets the walk under way (a game loaded).
    pub fn loaded(&mut self) {
        self.going = None;
    }

    /// Takes up what was kept of the tiles no walk led to.
    pub fn restore(&mut self, kept: &BTreeMap<String, Vec<([i32; 3], u32)>>) {
        self.failed = kept.iter().map(|(level, tiles)| (level.clone(), tiles.iter().copied().collect())).collect();
    }

    /// The tiles no walk led to, as they are kept.
    pub fn failures(&self) -> BTreeMap<String, Vec<([i32; 3], u32)>> {
        self.failed.iter().map(|(level, tiles)| (level.clone(), tiles.iter().map(|(k, n)| (*k, *n)).collect())).collect()
    }

    /// Leaves the tile `key` of `level` for this pass, and notes that no walk got to it (left [`FAILED_TIMES`] times, it is
    /// left for good).
    fn leave(&mut self, level: &str, key: [i32; 3]) {
        self.unreached.1.insert(key);
        *self.failed.entry(level.to_string()).or_default().entry(key).or_default() += 1;
        // (What no walk got to lies behind a barrier that bars its neighbours as well: they are left for this pass too,
        // not tried one after another, each at the cost of a walk that ends at the same wall.)
        if let Some(spot) = self.tiles.as_ref().filter(|(of, _)| of == level).and_then(|(_, all)| all.iter().find(|t| t.key == key)).map(|t| t.spot) {
            if let Some((_, all)) = self.tiles.as_ref().filter(|(of, _)| of == level) {
                self.unreached.1.extend(all.iter().filter(|t| flat_distance(t.spot, spot) <= NEIGHBOURS && (t.spot[1] - spot[1]).abs() <= NEIGHBOUR_HEIGHT).map(|t| t.key));
            }
        }
        self.going = None;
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
            if seen < then + LEAST_GAIN {
                return true;
            }
        }
        false
    }

    /// Notes the tiles seen from `from`.
    fn look(&mut self, level: &str, from: Pos) {
        let Some((of, all)) = &self.tiles else { return };
        if of != level {
            return;
        }
        let seen = self.seen.entry(level.to_string()).or_default();
        seen.extend(all.iter().filter(|t| flat_distance(t.spot, from) <= SEEN && (t.spot[1] - from[1]).abs() <= SEEN_HEIGHT).map(|t| t.key));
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

    /// The unseen tiles of the level (those left for this pass, those by `dangers`, those about where the party
    /// fell, `shunned`, and those in the boxes `closed` off, aside).
    fn unseen(&self, level: &str, dangers: &[Pos], shunned: &[Pos], closed: &[[f64; 6]]) -> Vec<Tile> {
        let Some((_, all)) = self.tiles.as_ref().filter(|(of, _)| of == level) else { return Vec::new() };
        let seen = self.seen.get(level);
        let failed = self.failed.get(level);
        let near = |spots: &[Pos], t: &Tile, reach: f64| spots.iter().any(|d| flat_distance(*d, t.spot) < reach);
        all.iter()
            .filter(|t| {
                !seen.is_some_and(|s| s.contains(&t.key))
                    && !self.unreached.1.contains(&t.key)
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
        let Some(map) = player.travel.chart.maps.of(&level) else {
            log_warning!(LOG, "{name}: no map of {level}: it cannot be explored");
            return Ok(None);
        };
        let all = tiles(&map.grid);
        log_info!(LOG, "{name}: {} tiles of ground in {level}", all.len());
        player.story.explore.tiles = Some((level.clone(), all));
    }
    if player.story.explore.unreached.0 != name {
        player.story.explore.unreached = (name.to_string(), BTreeSet::new());
        player.story.explore.going = None;
        player.story.explore.spent = Duration::ZERO;
        player.story.explore.counts.clear();
    }
    player.story.explore.look(&level, from);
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
        if player.story.dialog_seen.is_some_and(|t| t > before) {
            player.story.explore.stop(tile.key, from);
        }
    }
    if player.story.explore.going.is_some() && gap <= AWAY {
        player.story.explore.taken += gap;
    }
    if let Some((tile, best, since)) = player.story.explore.going {
        let d = flat_distance(tile.spot, from);
        if player.story.explore.seen.get(&level).is_some_and(|s| s.contains(&tile.key)) {
            player.story.explore.going = None;
        } else if d < best - 2.0 && player.story.explore.taken < TILE_TIME {
            player.story.explore.going = Some((tile, d, Instant::now()));
        } else if since.elapsed() > PATIENCE || player.story.explore.taken >= TILE_TIME {
            log_info!(LOG, "{name}: no nearer the ground at {:?}: left for now", tile.spot);
            player.story.explore.leave(&level, tile.key);
        }
    }
    if player.story.explore.going.is_none() {
        // (A sidequest a short walk away first: what a quest marker shows is a quest's next place.)
        if let Some(step) = quests(player, who, &level, from, name, Some(QUEST_WALK))? {
            return Ok(Some(step));
        }
        // (A lever, a switch or a button of a puzzle close by is tried as the party comes by: no puzzle is passed.)
        if let Some(step) = tinker(player, who, &level, from, name, Some(TOOL_NEAR))? {
            return Ok(Some(step));
        }
        // (Clear of what is too strong for the party yet: what it fell to, and what it cannot be expected to beat.)
        let mut dangers = travel::dangers(player, from)?;
        dangers.extend(super::hunt::beyond(player, who, from)?);
        dangers.extend(player.story.explore.turned_back.iter().copied());
        let strength = player.bridge.level(who)?.unwrap_or(1);
        let fell: Vec<Pos> = player.story.hunt.deathly(strength).collect();
        let closed = closed_off(player, &level);
        let open = player.story.explore.unseen(&level, &dangers, &fell, &closed);
        if open.is_empty() {
            let step = extras(player, who, &level, from, name)?;
            return Ok(step.or_else(|| look_again(player, &level, name)));
        }
        let spots: Vec<Pos> = open.iter().map(|t| t.spot).collect();
        let Some(mut walks) = super::chart::walks_to(player, who, from, &spots)? else { return Ok(Some(Step::Waited(format!("{name}: standing off the map")))) };
        // (The nearest by the walk is asked of the map's way itself before it is walked to: a tile the costs reach and the
        // way does not, as it stands now, is left at once, not after a walk of minutes.)
        let mut chosen = None;
        let mut tried = 0;
        while tried < CANDIDATES {
            let Some((tile, walk)) = nearest(&open, &walks) else { break };
            tried += 1;
            match super::chart::short_of(player, who, from, tile.spot)? {
                Some(short) if short > TILE_SHORT => {
                    log_info!(LOG, "{name}: the map's way ends {short:.0} m short of the ground at [{:.0}, {:.0}, {:.0}]: left", tile.spot[0], tile.spot[1], tile.spot[2]);
                    player.story.explore.leave(&level, tile.key);
                    if let Some(i) = open.iter().position(|t| t.key == tile.key) {
                        walks[i] = None;
                    }
                }
                _ if super::chart::comes_back(player, who, from, tile.spot)? == Some(false) => {
                    log_info!(LOG, "{name}: the way to the ground at [{:.0}, {:.0}, {:.0}] drops into a pit nothing leads back out of: left", tile.spot[0], tile.spot[1], tile.spot[2]);
                    player.story.explore.leave(&level, tile.key);
                    if let Some(i) = open.iter().position(|t| t.key == tile.key) {
                        walks[i] = None;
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
        let Some((tile, walk)) = chosen else {
            // (Nothing unseen a walk leads to from here: by the map to a waypoint a walk leads on from, and where
            // there is none, that is all of it.)
            log_info!(LOG, "{name}: no walk leads on from [{:.0}, {:.0}, {:.0}]", from[0], from[1], from[2]);
            if player.story.explore.pictured.as_ref().is_none_or(|(of, at)| of != &level || at.elapsed() > Duration::from_secs(1800)) {
                player.story.explore.pictured = Some((level.clone(), Instant::now()));
                picture(player, &level, &open, &walks, from);
            }
            if let Some(step) = extras(player, who, &level, from, name)? {
                return Ok(Some(step));
            }
            if let Some(step) = look_again(player, &level, name) {
                return Ok(Some(step));
            }
            if let Some((place, _, _)) = super::waypoint::shortest_from(player, who, &spots)? {
                return Ok((super::travel::together(player, who) && super::waypoint::travel(player, &place)).then(|| Step::Acted(format!("{name}: fast travel on to {place}"))));
            }
            // (No waypoint known leads on: the party may stand in a pocket (a cellar behind a door that stays shut), and
            // the waypoints it has not travelled to are not known by their place. Those are tried, not the others.)
            if super::waypoint::start_unknown(player, "explore", EXPLORE_TRIES) {
                return Ok(Some(Step::Acted(format!("{name}: fast travel on"))));
            }
            if super::waypoint::tour_over(player, "explore") && player.story.explore.reported.as_ref() != Some(&(level.clone(), open.len())) {
                log_info!(LOG, "{name}: no walk leads to the {} tiles left, from here or from any waypoint: {}", open.len(), clusters(&open));
                player.story.explore.reported = Some((level.clone(), open.len()));
            }
            return Ok(None);
        };
        // (A long walk to the nearest of it: by the map to the waypoint nearest what is unseen, where that saves much.)
        if walk > super::waypoint::LONG_WALK {
            if let Some((place, i, then)) = super::waypoint::shortest_from(player, who, &spots)? {
                if super::waypoint::worth_it(walk, then) && super::travel::together(player, who) && super::waypoint::travel(player, &place) {
                    log_info!(LOG, "{name}: the ground at {:?} is {then:.0} m from {place} ({walk:.0} m from here)", spots[i]);
                    return Ok(Some(Step::Acted(format!("{name}: fast travel on"))));
                }
            }
        }
        let seen = player.story.explore.seen.get(&level).map_or(0, BTreeSet::len);
        log_info!(LOG, "{name}: on to the ground at [{:.0}, {:.0}, {:.0}] ({walk:.0} m walk; {seen} tiles seen, {} to go)", tile.spot[0], tile.spot[1], tile.spot[2], open.len());
        player.story.explore.going = Some((tile, flat_distance(tile.spot, from), Instant::now()));
        player.story.explore.taken = Duration::ZERO;
    }
    let Some((tile, _, _)) = player.story.explore.going else { return Ok(Some(Step::Acted(format!("{name}: looking for the way on")))) };
    let towards = format!("explore {:?}", tile.key);
    player.travel.heading(&towards, name);
    let hopped = super::chart::hop(player, who, from, tile.spot, &towards, name)?;
    let short = player.travel.chart.short().filter(|short| *short > TILE_SHORT);
    if hopped != Some(true) || short.is_some() {
        if let Some(short) = short.filter(|_| hopped == Some(true)) {
            log_info!(LOG, "{name}: the map's way ends {short:.0} m short of the ground at {:?}: left for this pass", tile.spot);
        }
        player.story.explore.leave(&level, tile.key);
    }
    Ok(Some(Step::Acted(format!("{name}: exploring"))))
}

/// Writes a picture of the level's tiles into the state folder (`screens/reach-<level>-<time>.txt`), a character to each: `.` seen,
/// `#` unseen with a walk to it, `x` unseen with none, ` ` no ground; north up, all floors laid over one another (what none leads
/// to shows over the rest). Where the party's walk gives out is read off it.
fn picture(player: &Player, level: &str, open: &[Tile], walks: &[Option<f64>], from: Pos) {
    let Some(dir) = player.state_dir.as_ref().map(|d| d.join("screens")) else { return };
    let Some((_, all)) = player.story.explore.tiles.as_ref().filter(|(of, _)| of == level) else { return };
    let seen = player.story.explore.seen.get(level);
    let (mut lo, mut hi) = ([i32::MAX; 2], [i32::MIN; 2]);
    for t in all {
        lo = [lo[0].min(t.key[0]), lo[1].min(t.key[1])];
        hi = [hi[0].max(t.key[0]), hi[1].max(t.key[1])];
    }
    let mut rows = vec![vec![' '; (hi[0] - lo[0] + 1).max(0) as usize]; (hi[1] - lo[1] + 1).max(0) as usize];
    let rank = |c: char| match c {
        'x' => 3,
        '#' => 2,
        '.' => 1,
        _ => 0,
    };
    for t in all {
        let c = match open.iter().position(|o| o.key == t.key) {
            Some(i) if walks.get(i).copied().flatten().is_some() => '#',
            Some(_) => 'x',
            None if seen.is_some_and(|s| s.contains(&t.key)) => '.',
            None => 'x',
        };
        let cell = &mut rows[(hi[1] - t.key[1]) as usize][(t.key[0] - lo[0]) as usize];
        if rank(c) > rank(*cell) {
            *cell = c;
        }
    }
    let here = ((from[0] / TILE_SIDE).floor() as i32, (from[2] / TILE_SIDE).floor() as i32);
    if let Some(cell) = rows.get_mut((hi[1] - here.1).max(0) as usize).and_then(|r| r.get_mut((here.0 - lo[0]).max(0) as usize)) {
        *cell = '@';
    }
    let text: String = rows.iter().map(|r| r.iter().collect::<String>() + "\n").collect();
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let file = dir.join(format!("reach-{level}-{at}.txt"));
    let header = format!("{level}: one character a tile of {TILE_SIDE} m, west {} north {} (tile {} {}), '@' the party\n", lo[0], hi[1], lo[0], hi[1]);
    if std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&file, header + &text).is_ok() {
        log_info!(LOG, "the level's tiles by reach are written to {}", file.display());
    }
}

/// Walks to the quest markers of the map one after another (each a quest's next place: a person to speak to, a thing to find or to
/// use), nearest first, once each: what is to be done there is done by the talking, the looting and the picking up that go on
/// wherever the party is. The step, or None when no marker is left that a walk leads to.
fn quests(player: &mut Player, who: &str, level: &str, from: Pos, name: &str, walk_cap: Option<f64>) -> Result<Option<Step>, BridgeError> {
    let square = |at: [f64; 2]| ((at[0] / 30.0).floor() as i32, (at[1] / 30.0).floor() as i32);
    if let Some((cell, spot, since)) = player.story.explore.marking {
        let there = flat_distance(from, spot) <= MARK_NEAR && (from[1] - spot[1]).abs() <= SEEN_HEIGHT;
        if there || since.elapsed() > MARK_TIME {
            let why = if there { "come to" } else { "not got to in time" };
            log_info!(LOG, "{name}: the quest marker at about [{:.0}, {:.0}] is {why}", spot[0], spot[2]);
            player.story.explore.marked.insert((level.to_string(), cell.0, cell.1));
            player.story.explore.marking = None;
            if there {
                player.story.explore.cut_off.0 = 0;
            }
            return Ok(Some(Step::Acted(format!("{name}: at a quest marker"))));
        }
    }
    if player.story.explore.marking.is_none() {
        if walk_cap.is_some() {
            if player.story.explore.looked_markers.is_some_and(|t| t.elapsed() < QUEST_LOOK) {
                return Ok(None);
            }
            player.story.explore.looked_markers = Some(Instant::now());
        }
        let markers = player.bridge.map_markers()?;
        // (Not into what the party is no match for yet, nor into ground it keeps out of: as the tiles are left.)
        let mut dangers = travel::dangers(player, from)?;
        dangers.extend(super::hunt::beyond(player, who, from)?);
        let closed = closed_off(player, level);
        let mut open: Vec<([f64; 2], (i32, i32))> = markers
            .iter()
            .filter(|m| m.kind == "QuestMarker")
            .filter_map(|m| m.at)
            .map(|at| (at, square(at)))
            .filter(|(_, cell)| !player.story.explore.marked.contains(&(level.to_string(), cell.0, cell.1)))
            .filter(|(at, _)| !dangers.iter().any(|d| flat_distance(*d, [at[0], 0.0, at[1]]) < CLEAR) && !within_flat(&closed, [at[0], 0.0, at[1]]))
            .collect();
        open.sort_by(|a, b| flat_distance([a.0[0], 0.0, a.0[1]], [from[0], 0.0, from[2]]).total_cmp(&flat_distance([b.0[0], 0.0, b.0[1]], [from[0], 0.0, from[2]])));
        // (The nearest few, by the walk where only a short one counts: the others wait for the ground to be seen.)
        let count = open.len();
        let mut chosen = None;
        for (at, cell) in open.into_iter().take(QUEST_CANDIDATES) {
            // (The ground nearest the marker, for its height: a marker tells north and east only.)
            let ground = player
                .story
                .explore
                .tiles
                .as_ref()
                .filter(|(of, _)| of == level)
                .and_then(|(_, all)| all.iter().min_by(|a, b| flat_distance(a.spot, [at[0], 0.0, at[1]]).total_cmp(&flat_distance(b.spot, [at[0], 0.0, at[1]]))).map(|t| t.spot));
            let Some(spot) = ground.filter(|g| flat_distance(*g, [at[0], 0.0, at[1]]) <= 60.0) else {
                player.story.explore.marked.insert((level.to_string(), cell.0, cell.1));
                continue;
            };
            if let Some(most) = walk_cap {
                if super::chart::walk_length(player, who, from, spot)?.is_none_or(|walk| walk > most) {
                    continue;
                }
            }
            chosen = Some((at, cell, spot));
            break;
        }
        let Some((at, cell, spot)) = chosen else { return Ok(None) };
        log_info!(LOG, "{name}: on to the quest marker at about [{:.0}, {:.0}] ({count} on the map)", at[0], at[1]);
        player.story.explore.marking = Some((cell, spot, Instant::now()));
    }
    let Some((cell, spot, _)) = player.story.explore.marking else { return Ok(None) };
    let towards = format!("quest marker {cell:?}");
    player.travel.heading(&towards, name);
    if super::chart::hop(player, who, from, spot, &towards, name)? != Some(true) {
        log_info!(LOG, "{name}: no walk leads to the quest marker at about [{:.0}, {:.0}]: left", spot[0], spot[2]);
        player.story.explore.marked.insert((level.to_string(), cell.0, cell.1));
        player.story.explore.marking = None;
        player.story.explore.extra_failed(name);
    }
    Ok(Some(Step::Acted(format!("{name}: walking to a quest marker"))))
}

/// Walks to the waypoints of the level the party has not stood by yet, one after another (a waypoint is unlocked as a party
/// member comes by it, and what a level holds to be seen includes them); the step, or None when none is left.
fn shrines(player: &mut Player, who: &str, level: &str, from: Pos, name: &str) -> Result<Option<Step>, BridgeError> {
    match player.story.explore.shrine_fails.1 {
        Some(t) if t.elapsed() < SHRINES_OFF => return Ok(None),
        Some(_) => {
            player.story.explore.shrine_fails = (0, None);
            player.story.explore.shrines_failed.clear();
        }
        None => {}
    }
    if player.story.explore.shrines.as_ref().is_none_or(|(of, _)| of != level) {
        let Some(map) = player.travel.chart.maps.of(level) else { return Ok(None) };
        let ids: Vec<String> = map.objects.iter().filter(|o| o.name.to_lowercase().contains("waypoint")).map(|o| o.id()).collect();
        let mut found = Vec::new();
        for id in ids {
            if let Some(at) = player.bridge.position(&id)? {
                found.push((id, at));
            }
        }
        log_info!(LOG, "{name}: {} waypoints on {level}", found.len());
        player.story.explore.shrines = Some((level.to_string(), found));
    }
    let Some((_, all)) = player.story.explore.shrines.clone() else { return Ok(None) };
    let stood = player.story.explore.stood_by.entry(level.to_string()).or_default();
    for (id, at) in &all {
        if flat_distance(*at, from) <= BY_THE_SHRINE && (at[1] - from[1]).abs() <= SEEN_HEIGHT {
            stood.insert(id.clone());
        }
    }
    if let Some((id, since)) = player.story.explore.shrine.clone() {
        if since.elapsed() > SHRINE_TIME {
            log_info!(LOG, "{name}: no getting to {id} in {} s: left", SHRINE_TIME.as_secs());
            player.story.explore.shrines_failed.insert(id);
            player.story.explore.shrine = None;
        }
    }
    let stood = player.story.explore.stood_by.get(level).cloned().unwrap_or_default();
    let failed = player.story.explore.shrines_failed.clone();
    // (The one walked to stays the one, to its end or its time.)
    let current = player.story.explore.shrine.as_ref().map(|(id, _)| id.clone());
    let next = all
        .iter()
        .find(|(id, _)| current.as_ref() == Some(id) && !stood.contains(id) && !failed.contains(id))
        .or_else(|| all.iter().filter(|(id, _)| !stood.contains(id) && !failed.contains(id)).min_by(|a, b| flat_distance(a.1, from).total_cmp(&flat_distance(b.1, from))));
    let Some((id, at)) = next.cloned() else { return Ok(None) };
    if player.story.explore.shrine.as_ref().is_none_or(|(of, _)| *of != id) {
        log_info!(LOG, "{name}: on to the waypoint {id} ({:.0} m off)", flat_distance(at, from));
        player.story.explore.shrine = Some((id.clone(), Instant::now()));
    }
    let towards = format!("waypoint {id}");
    player.travel.heading(&towards, name);
    if super::chart::hop(player, who, from, at, &towards, name)? != Some(true) {
        log_info!(LOG, "{name}: no walk leads to the waypoint {id}: left for now");
        player.story.explore.shrines_failed.insert(id);
        player.story.explore.shrine = None;
        player.story.explore.extra_failed(name);
        player.story.explore.shrine_fails.0 += 1;
        if player.story.explore.shrine_fails.0 >= SHRINES_FAIL {
            log_info!(LOG, "{name}: no walk leads to {SHRINES_FAIL} waypoints in a row: the party is cut off, the rest are let be for a while");
            player.story.explore.shrine_fails = (0, Some(Instant::now()));
        }
    }
    Ok(Some(Step::Acted(format!("{name}: walking to a waypoint"))))
}

/// What a level's ground seen, the party still comes to: its waypoints, and the levers, switches and buttons nobody owns.
fn extras(player: &mut Player, who: &str, level: &str, from: Pos, name: &str) -> Result<Option<Step>, BridgeError> {
    match player.story.explore.cut_off.1 {
        // (Not on the ship, where everything is touched and nothing is left for later: there is no later.)
        Some(t) if t.elapsed() < EXTRAS_OFF && !super::loot::touch::everything_on(level) => return Ok(None),
        Some(_) => player.story.explore.cut_off.1 = None,
        None => {}
    }
    if let Some(step) = quests(player, who, level, from, name, None)? {
        return Ok(Some(step));
    }
    if let Some(step) = shrines(player, who, level, from, name)? {
        return Ok(Some(step));
    }
    tinker(player, who, level, from, name, None)
}

/// Pulls the levers, flips the switches and presses the buttons of the level that nobody owns, one after another, each walked
/// up to and used once: what a player who tries everything does, with what sets a trap or the story off left alone.
fn tinker(player: &mut Player, who: &str, level: &str, from: Pos, name: &str, near: Option<f64>) -> Result<Option<Step>, BridgeError> {
    if player.story.explore.tools.as_ref().is_none_or(|(of, _)| of != level) {
        let Some(map) = player.travel.chart.maps.of(level) else { return Ok(None) };
        let ids: Vec<String> = map
            .objects
            .iter()
            .filter(|o| {
                // (On the ship everything of the story's is touched: nothing leads back to it.)
                if super::loot::touch::everything_on(level) {
                    return super::loot::touch::touched(&o.name);
                }
                let n = o.name.to_lowercase();
                PULLED.iter().any(|p| n.contains(p)) && !LEFT_ALONE.iter().any(|l| n.contains(l))
            })
            .map(|o| o.id())
            .collect();
        let mut found = Vec::new();
        for id in ids {
            let free = player
                .bridge
                .query("GetOwner", &[serde_json::json!(id), serde_json::Value::Null])?
                .and_then(|a| a.get(1).and_then(serde_json::Value::as_str).map(|o| o.is_empty() || o.starts_with("NULL_")))
                .unwrap_or(true);
            if let (true, Some(at)) = (free || super::loot::touch::everything_on(level), player.bridge.position(&id)?) {
                found.push((id, at));
            }
        }
        log_info!(
            LOG,
            "{name}: {} levers, switches and buttons to try on {level}: {}",
            found.len(),
            found.iter().map(|(id, _)| id.split('_').take(4).collect::<Vec<_>>().join("_")).collect::<Vec<_>>().join(", ")
        );
        player.story.explore.tools = Some((level.to_string(), found));
    }
    let Some((_, all)) = player.story.explore.tools.clone() else { return Ok(None) };
    if let Some((id, since)) = player.story.explore.tool.clone() {
        if since.elapsed() > TOOL_TIME {
            log_info!(LOG, "{name}: no getting to {id} in {} s: left", TOOL_TIME.as_secs());
            player.story.explore.tools_left.insert(id.clone());
            player.story.explore.stood_by.entry(level.to_string()).or_default().insert(id);
            player.story.explore.tool = None;
        }
    }
    let done = player.story.explore.stood_by.get(level).cloned().unwrap_or_default();
    // (Not by what the party is no match for yet, nor in ground it keeps out of; and, as the party explores, only what is near.)
    let mut dangers = travel::dangers(player, from)?;
    dangers.extend(super::hunt::beyond(player, who, from)?);
    let closed = closed_off(player, level);
    let busy = player.story.explore.tool.as_ref().map(|(id, _)| id.clone());
    // (The one walked to stays the one, to its end or its time: the nearest, picked afresh at each step, swapped between two
    // buttons on different floors of one hall, each "0 m off" and out of reach, and the time of neither ran out.)
    let next = all.iter().find(|(id, _)| busy.as_ref() == Some(id) && !done.contains(id)).or_else(|| {
        all.iter()
            .filter(|(id, _)| !done.contains(id))
            .filter(|(_, at)| near.is_none_or(|n| flat_distance(*at, from) <= n) && !dangers.iter().any(|d| flat_distance(*d, *at) < CLEAR) && !within(&closed, *at))
            .min_by(|a, b| flat_distance(a.1, from).total_cmp(&flat_distance(b.1, from)))
    });
    let Some((id, at)) = next.cloned() else { return Ok(None) };
    if player.story.explore.tool.as_ref().is_none_or(|(of, _)| *of != id) {
        log_info!(LOG, "{name}: on to {id} ({:.0} m off), to try it", flat_distance(at, from));
        player.story.explore.tool = Some((id.clone(), Instant::now()));
    }
    if !travel::walk_up(player, who, &id, 2.5, 5.0, name)? {
        if travel::walk_up_stalled(player, who, &id) {
            // (No walk leads nearer: the party stood for TOOL_TIME before a lever across a drop, the standstill gave the
            // exploring up.)
            log_info!(LOG, "{name}: no walk leads nearer {id}: left");
            player.story.explore.tools_left.insert(id.clone());
            player.story.explore.stood_by.entry(level.to_string()).or_default().insert(id);
            player.story.explore.tool = None;
            player.story.explore.extra_failed(name);
            return Ok(Some(Step::Acted(format!("{name}: left a lever no walk leads to"))));
        }
        return Ok(Some(Step::Acted(format!("{name}: walking up to something to use"))));
    }
    player.story.explore.cut_off.0 = 0;
    log_info!(LOG, "{name}: {who} uses {id}");
    player.bridge.use_item(who, &id, "bg3bot_tinker")?;
    player.story.explore.stood_by.entry(level.to_string()).or_default().insert(id);
    player.story.explore.tool = None;
    Ok(Some(Step::Acted(format!("{name}: used something"))))
}

/// Where everything is touched (the prologue's ship), a second look once all of it seems done: the ground and the things no walk led to
/// are tried again (doors opened and ladders climbed since may lead to them now), once. The second time nothing is left to try, what was
/// never reached is told, and None.
fn look_again(player: &mut Player, level: &str, name: &str) -> Option<Step> {
    if !super::loot::touch::everything_on(level) {
        return None;
    }
    let explorer = &mut player.story.explore;
    if !explorer.looked_again.insert(level.to_string()) {
        if explorer.tools_left.is_empty() {
            return None;
        }
        log_info!(LOG, "{name}: never reached on a second look: {}", std::mem::take(&mut explorer.tools_left).into_iter().collect::<Vec<_>>().join(", "));
        return None;
    }
    log_info!(LOG, "{name}: a second look about {level}: {} things and what ground no walk led to are tried again", explorer.tools_left.len());
    explorer.unreached.1.clear();
    explorer.failed.remove(level);
    if let Some(stood) = explorer.stood_by.get_mut(level) {
        for id in &explorer.tools_left {
            stood.remove(id);
        }
    }
    explorer.tools_left.clear();
    explorer.cut_off = (0, None);
    player.story.loot.look_again();
    Some(Step::Acted(format!("{name}: a second look about")))
}

/// Where the tiles of `open` lie, in the log's words: the biggest areas (50 m squares, any floor) with the tiles each holds
/// and the spot of one of them.
fn clusters(open: &[Tile]) -> String {
    let mut areas: BTreeMap<(i32, i32), (usize, Pos)> = BTreeMap::new();
    for tile in open {
        let area = areas.entry(((tile.spot[0] / AREA).floor() as i32, (tile.spot[2] / AREA).floor() as i32)).or_insert((0, tile.spot));
        area.0 += 1;
    }
    let mut areas: Vec<(usize, Pos)> = areas.into_values().collect();
    areas.sort_by_key(|a| std::cmp::Reverse(a.0));
    areas.iter().take(MOST_AREAS).map(|(n, at)| format!("{n} about [{:.0}, {:.0}, {:.0}]", at[0], at[1], at[2])).collect::<Vec<_>>().join("; ")
}

/// The tile of `open` the shortest walk leads to (`walks` in the same order), with that walk.
fn nearest(open: &[Tile], walks: &[Option<f64>]) -> Option<(Tile, f64)> {
    open.iter().zip(walks).filter_map(|(t, w)| w.map(|w| (*t, w))).min_by(|a, b| a.1.total_cmp(&b.1))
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
        again.restore(&kept);
        assert_eq!(again.failures(), kept, "kept across runs");
    }

    #[test]
    fn ground_in_a_closed_off_box_is_no_ground_to_explore() {
        let boxes = [OFF_LIMITS[0].1];
        assert!(within(&boxes, [-150.0, 22.0, -190.0]), "inside Moonrise Towers");
        assert!(!within(&boxes, [-150.0, 22.0, -60.0]), "on the road outside");
        assert!(!within(&[], [-150.0, 22.0, -190.0]), "no box, no ground closed off");
        let gauntlet = [OFF_LIMITS[OFF_LIMITS.len() - 1].1];
        assert!(within(&gauntlet, [-766.0, -26.0, -727.0]), "the Faith-Leap's dais");
        assert!(!within(&gauntlet, [-766.0, 25.0, -727.0]), "the lands' surface above the trials");
        assert!(!within_flat(&gauntlet, [-766.0, 0.0, -727.0]), "a marker whose height is not known is not shut out by a box of some heights");
        let explorer = Explorer { tiles: Some(("A".into(), vec![tile(0, 0.0), tile(1, 0.0)])), ..Explorer::default() };
        assert_eq!(explorer.unseen("A", &[], &[], &[[0.0, 20.0, 0.0, 20.0, -1.0e9, 1.0e9]]).iter().map(|t| t.key).collect::<Vec<_>>(), vec![[1, 0, 0]], "the tile in the box is left out");
    }

    #[test]
    fn the_ground_no_walk_leads_to_is_told_by_the_area() {
        let open: Vec<Tile> =
            [(0, 0), (1, 0), (2, 0), (10, 10)].iter().map(|(east, north)| Tile { key: [*east, *north, 0], spot: [f64::from(*east) * 20.0 + 10.0, 0.0, f64::from(*north) * 20.0 + 10.0] }).collect();
        let told = clusters(&open);
        assert_eq!(told, "2 about [10, 0, 10]; 1 about [50, 0, 10]; 1 about [210, 0, 210]", "the bigger area first");
        assert_eq!(clusters(&[]), "");
    }

    #[test]
    fn the_unseen_ground_the_shortest_walk_leads_to_is_walked_next() {
        let mut explorer = Explorer { tiles: Some(("A".into(), vec![tile(0, 0.0), tile(1, 0.0), tile(2, 0.0), tile(3, 0.0), tile(1, 12.0)])), ..Explorer::default() };
        explorer.look("A", [10.0, 0.0, 10.0]);
        let open = explorer.unseen("A", &[], &[], &[]);
        assert_eq!(open.iter().map(|t| t.key).collect::<Vec<_>>(), vec![[1, 0, 0], [2, 0, 0], [3, 0, 0], [1, 0, 2]]);
        assert_eq!(nearest(&open, &[Some(300.0), None, Some(50.0), Some(60.0)]).map(|(t, _)| t.key), Some([3, 0, 0]), "by the walk, not the crow's flight");
        assert_eq!(nearest(&open, &[None; 4]), None);
        let open = explorer.unseen("A", &[[70.0, 0.0, 10.0]], &[], &[]);
        assert_eq!(open.iter().map(|t| t.key).collect::<Vec<_>>(), vec![[1, 0, 0], [1, 0, 2]], "clear of what is too strong");
        explorer.unreached.1.insert([1, 0, 0]);
        assert_eq!(explorer.unseen("A", &[], &[], &[])[0].key, [2, 0, 0]);
        explorer.stop([2, 0, 0], [40.0, 0.0, 10.0]);
        assert!(explorer.turned_back.is_empty(), "one talk stops nothing");
        explorer.stop([2, 0, 0], [40.0, 0.0, 10.0]);
        assert_eq!(explorer.turned_back, vec![[40.0, 0.0, 10.0]]);
        assert!(explorer.unreached.1.contains(&[2, 0, 0]));
    }
}
