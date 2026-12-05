//! Walking the party across a level as a player would: in short walks, together, and clear of chasms.
//!
//! Where the game's files give the level's map, the way is found on it ([`super::chart`]: the real ground, doors and
//! ladders); what follows is the walking that feels its way, for a level without one.
//!
//! The engine walks a character to a spot up to about 56 m away; an order farther than that (60 m and more, as
//! measured), or one whose path winds too far round, puts the character there at once, a teleport no player has. So no
//! order sends anyone farther than [`MAX_ORDER`], a far target is approached one short hop of at most [`HOP`] metres at
//! a time, and a walker seen moving faster than anyone runs is logged as an error and its hop's end never used again. Each hop ends at a spot
//! where the character can stand (`FindValidPosition`), nearer the target, and not deep below both ends of the walk
//! (the floor of a chasm: a fall there kills). When the straight line has no such spot, turns off it are tried, then
//! shorter hops. A hop that stalls (the walker stops short, blocked) marks its end as a dead end for this target, so
//! the next hop goes another way; when every way nearer is a dead end, a step sideways or back around the obstacle is
//! taken, to a spot not stood on yet. The engine also moves a character at once to a spot it has no path to, so every
//! hop goes along a straight line checked for ground to walk on all the way (no wall, gap or ledge across it). The next hop is ordered as soon as the last one arrives or stalls: no waiting.
//! Far targets are walked along a way planned over the ground around the walker ([`super::path`]: A* over a grid of
//! spots to stand on; a fine grid near the target, or when a coarse one leads nowhere), the farthest planned spot
//! within a hop whose straight line stays on the planned grid's ground and is found walkable being the next hop's
//! end; the step-by-step search above is what is left when no way is planned. A chasm a party member fell into
//! (`EnteredChasm`) is remembered, and no hop ends near it again, nor near enemies the party fell to.
//!
//! The companions follow the host by themselves, as a player's party does (the engine walks them along, and makes
//! them jump the gaps the host jumped), for as long as they are linked to the host's group. An order of the bot's own
//! to a companion (a fight's, a call back) unlinks it, so out of a fight every companion near the host is linked
//! again; one the following left far behind (unlinked, or stopped by a gap) is led back by the map's way, a hop at a
//! time, and one that cannot be brought back is left where it is for a while: the host goes on.

use std::time::{Duration, Instant};

use super::walkthrough::Objective;
use super::{party, USE_NEAR, USE_RANGE};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::{Player, Step};
use crate::{log_error, log_info};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.travel");

/// How far one hop goes (short: the engine also moves a character at once when its path, not only the straight line,
/// is too long, and a short hop rarely needs a long way round).
pub const HOP: f64 = 20.0;
/// The farthest a single order may send a character (the engine walks up to about 56 m; farther, it teleports).
pub const MAX_ORDER: f64 = 30.0;
/// Turns off the straight line tried for a hop nearer the target, in degrees, best first.
const TURNS: [f64; 7] = [0.0, 25.0, -25.0, 50.0, -50.0, 75.0, -75.0];
/// Turns tried for a step around an obstacle (sideways or back), in degrees.
const AROUND: [f64; 7] = [100.0, -100.0, 130.0, -130.0, 160.0, -160.0, 180.0];
/// How far below both ends of a walk a spot may be: deeper is the floor of a chasm.
const DROP: f64 = 6.0;
/// How far from a chasm a party member fell into no hop may end.
const CHASM_BERTH: f64 = 12.0;
/// How wide a berth enemies too strong for the party are given (they see the party from about that far).
const DANGER_BERTH: f64 = 25.0;
/// How far from the walker enemies too strong for the party are looked up.
const DANGER_FAR: f64 = 300.0;
/// How near a dead end (or a spot already stood on, for a step around) a hop may not end.
const DEAD_END: f64 = 4.0;
/// How near the end of the walk under way a new walk's end is the same spot (nothing new is ordered).
pub(crate) const SAME_SPOT: f64 = 1.0;
/// How often the log is told where the walking goes.
const SAY_EVERY: Duration = Duration::from_secs(4);
/// How long a walker may stand still before its walk counts as stalled, in the game's time (the faster the game
/// runs, the sooner a walker that stands is one that has stopped: at four times the speed it stood two seconds of
/// the watcher's time, fifty times an hour, before it was sent on).
const STALL: Duration = Duration::from_millis(1800);
/// The least a walker stands, in the bot's own time, before its walk counts as stalled (the bot looks a few times a
/// second: one look that finds it where it stood is none to go by).
const LEAST_STALL: Duration = Duration::from_millis(600);
/// How long after a save was asked for a walker that stands is not stalled (the game stands still while it writes).
const SAVING: Duration = Duration::from_secs(8);
/// How close to its end a walk counts as arrived.
const ARRIVED: f64 = 2.0;
/// How far from its walk's end a walker is when the next walk is ordered, for a game running at normal speed: a
/// walker that is only sent on once it has arrived stands still between two walks (the bot looks a few times a
/// second, and has the party to see to). Scaled by the game's speed: the faster the game, the farther a walker gets
/// between two looks.
const AHEAD: f64 = 3.0;
/// How long a walk ordered is given before the next is ordered ahead of its end (no order upon order).
const ORDERED: Duration = Duration::from_millis(350);
/// How fast a walker may seem to go between two looks before it counts as moved at once (a run is about 5 m/s).
const TOO_FAST: f64 = 12.0;
/// How old the walker's position may be when it is looked at, in seconds (the bridge's answers asked for ahead).
const STALE: f64 = 0.3;
/// A move farther than this between two looks is a level's change (a new map), not a teleport.
const NEW_MAP: f64 = 400.0;
/// How far a companion may be from the host before being called back.
const STRAY: f64 = 25.0;
/// How near the host a companion that is not linked to its group is called before it is linked.
const LINK_NEAR: f64 = 8.0;
/// How long a companion called back is given before it is called again.
const RECALL: Duration = Duration::from_secs(3);
/// How long a companion called back may stand where it is before it is left there (the way back may be long and
/// lead away from the host at first: what counts is that it walks).
const NO_NEARER: Duration = Duration::from_secs(20);
/// How long a companion may be on its way back before it is left where it got to.
const LONG_WAY: Duration = Duration::from_secs(240);
/// How long the host goes back for a companion that does not come when called before it is left where it is.
const FETCH_FOR: Duration = Duration::from_secs(300);
/// How long a companion that could not be brought back is left where it is.
const LEFT_BEHIND: Duration = Duration::from_secs(300);
/// How long the host may get no nearer its target before the ways tried are forgotten and tried afresh.
pub const STUCK: Duration = Duration::from_secs(120);

/// A walk under way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Walk {
    /// where it ends
    pub(crate) to: Pos,
    /// where the walker was last seen
    pub(crate) last: Pos,
    /// when the walker was last seen moving
    pub(crate) moved: Instant,
    /// when the walker was last looked at
    pub(crate) looked: Instant,
    /// whether it is a jump or a climb (the walker moves faster than it runs)
    pub(crate) leap: bool,
    /// when it was ordered
    pub(crate) ordered: Instant,
}

/// A companion being called back to the party.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Recall {
    /// when it was last called
    called: Instant,
    /// since when it is being called
    since: Instant,
    /// where it was last seen to have walked on, and when
    walked: (Pos, Instant),
    /// since when it is left where it is (it could not be brought back)
    left: Option<Instant>,
    /// since when the host goes back for it (it did not come when called)
    fetched: Option<Instant>,
}

/// How the walk under way goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Walking {
    /// no walk was ordered
    Idle,
    /// the walker is on its way
    Underway,
    /// the walker is on its way and near its walk's end: the next walk is ordered now, so that it never stops
    /// between two
    Nearing,
    /// the walker got there
    Arrived,
    /// the walker stopped short (its end is now a dead end)
    Stalled,
}

/// A way planned across the ground (see [`super::path`]).
#[derive(Debug, Clone)]
struct Plan {
    /// the spots still to pass, in order
    steps: Vec<Pos>,
    /// when it was planned
    made: Instant,
}

/// How long a planned way is followed before it is planned again (the ground near the walker is better known).
const PLAN_AGE: Duration = Duration::from_secs(90);
/// How near the target the fine grid plans the way (its square, centred between the walker and the target, holds
/// both and the ground around).
const FINE_NEAR: f64 = 70.0;
/// How much nearer the target a coarse plan must lead to be followed (else the fine grid is tried).
const PROGRESS: f64 = 5.0;
/// How far from the target (height counted) a fine plan may end before the coarse grid is asked for a way round from
/// farther off (out of a valley under the target, say).
const FAR_END: f64 = 15.0;

/// What the walking remembers.
#[derive(Debug, Clone, Default)]
pub struct Travel {
    /// the way planned to the target, if any
    plan: Option<Plan>,
    /// where party members fell into a chasm (kept across loads: the chasms stay where they are)
    pub chasms: Vec<Pos>,
    /// the host's walk under way
    pub(crate) walk: Option<Walk>,
    /// walking by the level's map, where the game's files give one
    pub chart: super::chart::Chart,
    /// the target the dead ends and the spots stood on are for
    towards: String,
    /// what the walk under way is for (an objective's name, or `loot`, `forage` ...: a walk to the body of the prey
    /// just felled is no walk towards the hunt's goal)
    purpose: String,
    /// hop ends the host could not get to, on the way to the target
    dead_ends: Vec<Pos>,
    /// hop ends the host got to, on the way to the target
    visited: Vec<Pos>,
    /// the nearest the host got to the target, and when
    pub nearest: Option<(f64, Instant)>,
    /// where enemies too strong for the party stand (looked up when a way is planned)
    danger: Vec<Pos>,
    /// the ground the fine grid last found (hops and the companions' walks keep to it where it reaches)
    ground: Option<super::path::Ground>,
    /// companions being called back to the party
    recalls: std::collections::HashMap<String, Recall>,
    /// the companion the host goes back for (it did not come when called)
    pub(crate) fetch: Option<String>,
    /// when the walking last told the log where it goes (walks are ordered several a second: the log hears of one
    /// now and then)
    said: Option<Instant>,
    /// who walks up to what (`who>what`), the nearest it got, and how many looks it has been no nearer
    nearing: Option<(String, f64, u32)>,
}

impl Travel {
    /// Notes a chasm a character fell into at `at`.
    pub fn fell(&mut self, at: Pos) {
        if !self.chasms.iter().any(|c| flat_distance(*c, at) < 2.0) {
            log_info!(LOG, "a chasm at {at:?}: hops keep clear of it");
            self.chasms.push(at);
        }
    }

    /// Whether `p` is near a known chasm, or near enemies too strong for the party.
    fn near_chasm(&self, p: Pos) -> bool {
        self.chasms.iter().any(|c| flat_distance(*c, p) < CHASM_BERTH) || self.danger.iter().any(|d| flat_distance(*d, p) < DANGER_BERTH)
    }

    /// Tells the log where the walking goes, now and then (not at every walk ordered).
    pub(crate) fn say(&mut self, what: String) {
        if self.said.is_none_or(|t| t.elapsed() >= SAY_EVERY) {
            self.said = Some(Instant::now());
            log_info!(LOG, "{what}");
        }
    }

    /// The target the walk under way is for.
    pub(crate) fn towards(&self) -> &str {
        &self.towards
    }

    /// What the walk under way is for.
    pub(crate) fn purpose(&self) -> &str {
        &self.purpose
    }

    /// Forgets the walk under way and the ways tried (a game loaded: the party stands elsewhere).
    pub fn loaded(&mut self) {
        self.walk = None;
        self.forget_ways();
    }

    /// Forgets the ways tried (a new target, or a fresh try).
    pub fn forget_ways(&mut self) {
        self.chart.forget_way();
        self.dead_ends.clear();
        self.visited.clear();
        self.nearest = None;
        self.plan = None;
        self.ground = None;
    }
}

/// How the host's walk goes (a stalled walk's end becomes a dead end).
pub fn walking(player: &mut Player, who: &str) -> Result<Walking, BridgeError> {
    let Some(mut w) = player.travel.walk else { return Ok(Walking::Idle) };
    let Some(at) = player.bridge.position(who)? else { return Ok(Walking::Idle) };
    let step = flat_distance(at, w.last);
    // (Height counts: the engine may put a walker on a floor far below, as well as far off.)
    let jump = distance3(at, w.last);
    // (Since the walker was last seen to move: where it stands may be a moment old, and two looks close together
    // then show a run as a leap.)
    let speed = jump / (w.moved.elapsed().as_secs_f64() + STALE).max(0.05);
    w.looked = Instant::now();
    if !w.leap && speed > TOO_FAST * player.speed.max(1.0) && jump > 3.0 && jump < NEW_MAP && !player.travel.chart.watchers.is_empty() {
        // (Set back by a watcher that saw the walker: the story's doing, and nothing against the spot.)
        player.travel.walk = None;
        return Ok(Walking::Stalled);
    }
    if !w.leap && speed > TOO_FAST * player.speed.max(1.0) && jump > 3.0 && jump < NEW_MAP {
        // The engine moved the walker at once (a path too long for it to walk): no hop may end here again.
        log_error!(LOG, "{who} moved {step:.0} m at {speed:.0} m/s: the engine moved it at once, not walking; {:?} is a dead end", w.to);
        player.travel.dead_ends.push(w.to);
    }
    if flat_distance(at, w.to) <= ARRIVED {
        player.travel.walk = None;
        return Ok(Walking::Arrived);
    }
    if step > 0.3 {
        w.last = at;
        w.moved = Instant::now();
        player.travel.walk = Some(w);
        let near = !w.leap && w.ordered.elapsed() >= ORDERED && flat_distance(at, w.to) <= AHEAD * player.speed.max(1.0);
        return Ok(if near { Walking::Nearing } else { Walking::Underway });
    }
    player.travel.walk = Some(w);
    if w.moved.elapsed() < STALL.div_f64(player.speed.max(1.0)).max(LEAST_STALL) {
        return Ok(Walking::Underway);
    }
    if player.saved_at.is_some_and(|t| t.elapsed() < SAVING) {
        // (The game stood still to write its save, and the walker with it: nothing is wrong with its way. Sent on
        // as soon as the game goes on: the order did not outlast the save.)
        player.travel.walk = None;
        return Ok(Walking::Idle);
    }
    player.travel.walk = None;
    player.travel.dead_ends.push(w.to);
    player.travel.chart.forget_way();
    Ok(Walking::Stalled)
}

/// How far apart the line of a hop is sampled for ground to walk on.
const SAMPLE: f64 = 2.0;
/// The heights around the walk's at which each sample of a hop's line must answer somewhere (ground at the walk's
/// height or a little above it).
const ON_GROUND: [f64; 3] = [0.0, 2.0, 4.0];
/// The heights below the walk's at which each sample must not answer somewhere (rock under the ground: a column that
/// answers all the way down is a thin floor over a deep one, or open air).
const UNDER_GROUND: [f64; 4] = [-3.0, -6.0, -9.0, -12.0];
/// How many samples in a row a hop's line may cross that answer all the way down (a bridge or stairs of a few metres).
const MAX_SOFT: usize = 3;

/// Whether the straight line from `from` to `to` can be walked: every [`SAMPLE`] metres there is ground under the line
/// near the walk's height. `FindValidPosition` answers from a little below a floor upwards (over a void, a cliff face
/// or a building's inside, at no height), so a sample must answer at or a little above the walk's height and not
/// answer somewhere below it (else it is open air over a floor far down, where the engine would put the walker at
/// once). The engine moves a character at once to a spot it cannot walk to; a hop is ordered only along a line found
/// walkable.
fn clear_line(player: &Player, who: &str, from: Pos, to: Pos) -> Result<bool, BridgeError> {
    let d = flat_distance(from, to);
    let n = (d / SAMPLE).ceil().max(1.0) as usize;
    let looks: Vec<f64> = ON_GROUND.iter().chain(UNDER_GROUND.iter()).copied().collect();
    let mut asks = Vec::new();
    for i in 1..=n {
        let t = i as f64 / n as f64;
        let (x, z) = (from[0] + (to[0] - from[0]) * t, from[2] + (to[2] - from[2]) * t);
        let y = from[1] + (to[1] - from[1]) * t;
        for dy in &looks {
            asks.push(serde_json::json!({ "query": "FindValidPosition", "args": [x, y + dy, z, 1.0, who, 0, null, null, null] }));
        }
    }
    let answers = player.bridge.batch(&asks)?;
    let answered = |k: usize| answers.get(k).and_then(|a| a.get("ok")).and_then(serde_json::Value::as_bool) == Some(true);
    let k = looks.len();
    // A sample answering all the way down is a thin floor over a deep one, or open air: a few in a row are crossed (a
    // bridge, stairs), more are not, and the line never ends on one.
    let mut soft_run = 0;
    for i in 0..n {
        if !(0..ON_GROUND.len()).any(|h| answered(i * k + h)) {
            return Ok(false);
        }
        if (ON_GROUND.len()..k).any(|h| !answered(i * k + h)) {
            soft_run = 0;
        } else {
            soft_run += 1;
            if soft_run > MAX_SOFT || i + 1 == n {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// Orders `who` to walk to `to` (the engine walks it there; `EntityEvent(who, event)` when it has arrived), unless a
/// closed door stands in the way: every walk the bot orders goes through here, and none goes through a closed
/// door ([`super::chart::barred`]). Whether the walk was ordered.
pub(crate) fn walk_to(player: &Player, who: &str, to: Pos, event: &str) -> Result<bool, BridgeError> {
    if let Some(from) = player.bridge.position(who)? {
        if let Some(door) = super::chart::barred(player, from, to)? {
            log_info!(LOG, "no walk for {who}: the closed door {door} stands in the way");
            return Ok(false);
        }
    }
    player.bridge.move_to(who, to, "Run", event)
}

/// Whether `who` can walk the straight line from `from` to `to`: on the fine grid's ground where the grid reaches, and
/// found walkable ([`clear_line`]).
pub(crate) fn walkable(player: &Player, who: &str, from: Pos, to: Pos) -> Result<bool, BridgeError> {
    // The level's map knows its ground for sure: where there is one, it decides.
    if let Some(clear) = super::chart::clear(player, from, to) {
        return Ok(clear);
    }
    if player.travel.ground.as_ref().and_then(|g| g.clear(from, to)) == Some(false) {
        return Ok(false);
    }
    clear_line(player, who, from, to)
}

/// A spot to walk to on the way from `from` to `to`: where `who` can stand, at most a hop away, not down a chasm and,
/// with `ways` (the host's walk), not a dead end; nearer the target if any is, else (with `ways`) a step around.
fn next_spot(player: &Player, who: &str, from: Pos, to: Pos, ways: bool) -> Result<Option<Pos>, BridgeError> {
    let t = &player.travel;
    let d = flat_distance(from, to);
    let floor = from[1].min(to[1]) - DROP;
    let near = |list: &[Pos], p: &Pos| list.iter().any(|e| flat_distance(*e, *p) < DEAD_END);
    let free = |p: &Pos| p[1] >= floor && !t.near_chasm(*p) && !(ways && near(&t.dead_ends, p)) && flat_distance(from, *p) <= MAX_ORDER;
    if d <= HOP {
        if let Some(p) = player.bridge.valid_position(to, 4.0, who)?.filter(free) {
            if walkable(player, who, from, p)? {
                return Ok(Some(p));
            }
        }
    }
    let heading = (to[2] - from[2]).atan2(to[0] - from[0]);
    let guess = |length: f64, turn: f64| {
        let a = heading + turn.to_radians();
        [from[0] + length * a.cos(), from[1] + (to[1] - from[1]) * length / d.max(1.0), from[2] + length * a.sin()]
    };
    for length in [HOP, HOP / 2.0, HOP / 4.0] {
        let length = length.min(d);
        for turn in TURNS {
            let Some(p) = player.bridge.valid_position(guess(length, turn), 5.0, who)? else { continue };
            if free(&p) && flat_distance(p, to) < d - 1.0 && walkable(player, who, from, p)? {
                return Ok(Some(p));
            }
        }
    }
    if !ways {
        return Ok(None);
    }
    for length in [HOP / 2.0, HOP] {
        for turn in AROUND {
            let Some(p) = player.bridge.valid_position(guess(length, turn), 5.0, who)? else { continue };
            if free(&p) && !near(&t.visited, &p) && walkable(player, who, from, p)? {
                return Ok(Some(p));
            }
        }
    }
    Ok(None)
}

/// Whether `who` can walk straight up to `target` (to a step short of it: the target itself may stand on no ground,
/// an item on a table, a character on a ledge): an order that makes the engine walk there is safe.
pub fn reachable(player: &Player, who: &str, target: &str) -> Result<bool, BridgeError> {
    let (Some(from), Some(to)) = (player.bridge.position(who)?, player.bridge.position(target)?) else { return Ok(false) };
    let d = flat_distance(from, to);
    if d <= 1.5 {
        return Ok(true);
    }
    let k = (d - 1.5) / d;
    let short = [from[0] + (to[0] - from[0]) * k, to[1], from[2] + (to[2] - from[2]) * k];
    walkable(player, who, from, short)
}

/// Walks `who` (a companion) a hop towards `to`; whether it walks.
fn step_towards(player: &mut Player, who: &str, to: Pos) -> Result<bool, BridgeError> {
    let Some(from) = player.bridge.position(who)? else { return Ok(false) };
    if flat_distance(from, to) <= MAX_ORDER - 2.0 && walkable(player, who, from, to)? {
        return walk_to(player, who, to, "bg3bot_follow");
    }
    match next_spot(player, who, from, to, false)? {
        Some(at) => walk_to(player, who, at, "bg3bot_follow"),
        None => Ok(false),
    }
}

/// How near a platform's lever a spot to stand on is looked for.
const BOARD_REACH: f64 = 2.5;

/// Walks `who` onto a platform, to a spot by `at` (the lever on it): a floor no map knows and that hangs over a void,
/// so the line there is only asked for ground at the walk's height. Whether it walks.
pub fn board(player: &mut Player, who: &str, at: Pos) -> Result<bool, BridgeError> {
    let Some(from) = player.bridge.position(who)? else { return Ok(false) };
    let Some(spot) = player.bridge.valid_position(at, BOARD_REACH, who)?.filter(|p| (p[1] - at[1]).abs() <= BOARD_REACH) else { return Ok(false) };
    let n = (flat_distance(from, spot) / SAMPLE).ceil().max(1.0) as usize;
    let mut asks = Vec::new();
    for i in 1..=n {
        let t = i as f64 / n as f64;
        let (x, y, z) = (from[0] + (spot[0] - from[0]) * t, from[1] + (spot[1] - from[1]) * t, from[2] + (spot[2] - from[2]) * t);
        for dy in ON_GROUND {
            asks.push(serde_json::json!({ "query": "FindValidPosition", "args": [x, y + dy, z, 1.0, who, 0, null, null, null] }));
        }
    }
    let answers = player.bridge.batch(&asks)?;
    let answered = |k: usize| answers.get(k).and_then(|a| a.get("ok")).and_then(serde_json::Value::as_bool) == Some(true);
    if !(0..n).all(|i| (0..ON_GROUND.len()).any(|h| answered(i * ON_GROUND.len() + h))) {
        return Ok(false);
    }
    walk_to(player, who, spot, "bg3bot_board")
}

/// The distance between two positions, height counted.
fn distance3(a: Pos, b: Pos) -> f64 {
    (flat_distance(a, b).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// Where the enemies too strong for the party stand now, within a long walk of `from` (the dead are no danger), asked
/// of the game in one go.
pub(crate) fn dangers(player: &Player, from: Pos) -> Result<Vec<Pos>, BridgeError> {
    let names: Vec<String> = player.story.hunt.too_strong.iter().cloned().collect();
    let mut asks = Vec::new();
    for name in &names {
        asks.push(serde_json::json!({ "query": "IsDead", "args": [name, null] }));
        asks.push(serde_json::json!({ "query": "GetPosition", "args": [name, null, null, null] }));
    }
    let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)? };
    let args = |k: usize| answers.get(k).filter(|a| a.get("ok").and_then(serde_json::Value::as_bool) == Some(true)).and_then(|a| a.get("args")).and_then(serde_json::Value::as_array);
    let mut out = Vec::new();
    for i in 0..names.len() {
        if args(2 * i).and_then(|a| a.get(1)).and_then(serde_json::Value::as_i64) == Some(1) {
            continue;
        }
        let Some(at) = args(2 * i + 1).and_then(|a| Some([a.get(1)?.as_f64()?, a.get(2)?.as_f64()?, a.get(3)?.as_f64()?])) else { continue };
        if flat_distance(at, from) < DANGER_FAR {
            out.push(at);
        }
    }
    Ok(out)
}

/// Plans the way from `from` to `to`: over the coarse grid for a far target, over the fine grid (centred between the
/// walker and the target) for a near one or when the coarse way leads no nearer.
fn plan(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<(), BridgeError> {
    // Enemies too strong for the party: where they stand now (the dead are no danger; the far ones no matter).
    let danger = dangers(player, from)?;
    // (The walker's own spot is never ruled out: it must be able to walk away.)
    player.travel.danger = danger.into_iter().filter(|d| flat_distance(*d, from) > DANGER_BERTH).collect();
    let d = flat_distance(from, to);
    let (mut steps, mut fine) = plan_with(player, who, from, to)?;
    let end = |s: &Option<Vec<Pos>>| s.as_ref().and_then(|s| s.last()).map_or(f64::MAX, |e| distance3(*e, to));
    let gain = |s: &Option<Vec<Pos>>| d - s.as_ref().and_then(|s| s.last()).map_or(d, |e| flat_distance(*e, to));
    let blocked = if d <= FINE_NEAR { end(&steps) > FAR_END } else { gain(&steps) < PROGRESS };
    if !player.travel.danger.is_empty() && blocked {
        // The only way on passes enemies the party fell to: it is taken all the same (the story goes on no other way).
        log_info!(LOG, "{who}: no way round the enemies too strong for the party: going past them");
        player.travel.danger.clear();
        (steps, fine) = plan_with(player, who, from, to)?;
    }
    if fine.is_some() {
        log_info!(LOG, "{who}: planned a way of {} spots ({:.0} m short of the target)", steps.as_ref().map_or(0, Vec::len), end(&steps).min(9999.0));
        player.travel.ground = fine;
    }
    player.travel.plan = steps.map(|steps| Plan { steps, made: Instant::now() });
    Ok(())
}

/// Plans the way from `from` to `to` keeping clear of what the walking knows to avoid: the planned spots, and the fine
/// grid's ground when the fine grid was surveyed.
fn plan_with(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<(Option<Vec<Pos>>, Option<super::path::Ground>), BridgeError> {
    let d = flat_distance(from, to);
    let (steps, fine) = {
        let t = &player.travel;
        let bad = |p: Pos| t.near_chasm(p) || t.dead_ends.iter().any(|e| flat_distance(*e, p) < DEAD_END);
        let mut steps = None;
        if d > FINE_NEAR {
            let ground = super::path::survey(&player.bridge, who, super::path::COARSE, from, from, to[1], &bad)?;
            steps = super::path::way(&ground, to).filter(|s| s.last().is_some_and(|end| flat_distance(*end, to) < d - PROGRESS));
        }
        let mut fine = None;
        if steps.is_none() {
            let centre = if d <= FINE_NEAR { [(from[0] + to[0]) / 2.0, from[1], (from[2] + to[2]) / 2.0] } else { from };
            let ground = super::path::survey(&player.bridge, who, super::path::FINE, centre, from, to[1], &bad)?;
            steps = super::path::way(&ground, to);
            fine = Some(ground);
            let end = |s: &Option<Vec<Pos>>| s.as_ref().and_then(|s| s.last()).map_or(f64::MAX, |e| distance3(*e, to));
            if d <= FINE_NEAR && end(&steps) > FAR_END {
                // The fine square holds no way there: the coarse one, wider, may hold one round.
                let ground = super::path::survey(&player.bridge, who, super::path::COARSE, from, from, to[1], &bad)?;
                let wide = super::path::way(&ground, to);
                if end(&wide) < end(&steps) - PROGRESS {
                    log_info!(LOG, "{who}: the fine grid holds no way there; the coarse grid's leads nearer");
                    steps = wide;
                }
            }
        }
        (steps, fine)
    };
    Ok((steps, fine))
}

/// The next spot on the way planned to `to` (planned afresh when there is none, it ran out or grew old): the farthest
/// planned spot within a hop that the walker can walk straight to; None when no way is planned or none is walkable
/// (then the planned way is dropped, its first spot a dead end).
fn follow_plan(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<Option<Pos>, BridgeError> {
    if player.travel.plan.as_ref().is_none_or(|p| p.steps.is_empty() || p.made.elapsed() > PLAN_AGE) {
        plan(player, who, from, to)?;
    }
    let Some(steps) = player.travel.plan.as_ref().map(|p| p.steps.clone()) else { return Ok(None) };
    let within: Vec<usize> = (0..steps.len()).filter(|&i| flat_distance(from, steps[i]) <= HOP).collect();
    for &i in within.iter().rev() {
        if walkable(player, who, from, steps[i])? {
            if let Some(plan) = player.travel.plan.as_mut() {
                plan.steps.drain(..=i);
            }
            return Ok(Some(steps[i]));
        }
    }
    if let Some(first) = steps.first() {
        player.travel.dead_ends.push(*first);
    }
    player.travel.plan = None;
    Ok(None)
}

/// Walks `who` (the host) one hop towards `target`, the companions along; whether a hop was found.
pub fn hop(player: &mut Player, who: &str, target: &str, name: &str) -> Result<bool, BridgeError> {
    let (Some(from), Some(to)) = (player.bridge.position(who)?, player.bridge.position(target)?) else { return Ok(false) };
    if player.travel.towards != target || player.travel.purpose != name {
        player.travel.towards = target.to_string();
        player.travel.purpose = name.to_string();
        player.travel.forget_ways();
    }
    let d = flat_distance(from, to);
    match player.travel.nearest {
        Some((best, _)) if d >= best - 1.0 => {}
        _ => player.travel.nearest = Some((d, Instant::now())),
    }
    // By the level's map, where the game's files give one: the way is known, doors and ladders with it.
    match super::chart::hop(player, who, from, to, target, name)? {
        Some(true) => {
            if let Some(walk) = player.travel.walk {
                player.travel.visited.push(walk.to);
            }
            return Ok(true);
        }
        Some(false) if d > HOP => {
            log_info!(LOG, "{name}: no way on towards {target} from here ({d:.0} m to go)");
            return Ok(false);
        }
        // (By a deadly space only the map's way is walked: the engine's own line may cross what kills.)
        Some(false) | None if super::chart::perilous(player, from) => {
            log_info!(LOG, "{name}: no way on by the map towards {target}, and none felt out by a deadly space ({d:.0} m to go)");
            return Ok(false);
        }
        // (The map's way ends a few steps short: ground the map does not know, a room behind a secret door. The
        // last of it is felt out, along a line the engine says can be walked.)
        Some(false) | None => {}
    }
    let direct = if d <= HOP { next_spot(player, who, from, to, true)? } else { None };
    let planned = match direct {
        Some(p) => Some(p),
        None => follow_plan(player, who, from, to)?,
    };
    let at = match planned {
        Some(p) => Some(p),
        None => next_spot(player, who, from, to, true)?,
    };
    let Some(at) = at else {
        log_info!(LOG, "{name}: no way on towards {target} from here ({d:.0} m to go)");
        return Ok(false);
    };
    if player.travel.walk.is_some_and(|w| flat_distance(w.to, at) < SAME_SPOT) {
        // (Already on its way there: nothing new to order.)
        return Ok(true);
    }
    player.travel.say(format!("{name}: walking towards {target} ({d:.0} m to go)"));
    walk_to(player, who, at, "bg3bot_walk")?;
    player.travel.walk = Some(Walk { to: at, last: from, moved: Instant::now(), looked: Instant::now(), leap: false, ordered: Instant::now() });
    player.travel.visited.push(at);
    Ok(true)
}

/// Whether the host got no nearer its target for longer than [`STUCK`].
pub fn stuck(player: &Player) -> bool {
    player.travel.nearest.is_some_and(|(_, t)| t.elapsed() > STUCK)
}

/// Whether `member` is linked to `host`'s group (linked members follow the host by themselves).
fn linked(player: &Player, member: &str, host: &str) -> Result<bool, BridgeError> {
    Ok(player.bridge.query("InSamePartyGroup", &[serde_json::json!(member), serde_json::json!(host), serde_json::Value::Null])?.and_then(|a| a.get(2).and_then(serde_json::Value::as_i64)) == Some(1))
}

/// Parts the host from the others: each companion linked to its group is unlinked, as a player parts a portrait
/// from the others', and stays where it stands while the host goes on alone.
pub fn part(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    for member in super::party(player)? {
        if !same(&member, host) && linked(player, &member, host)? {
            log_info!(LOG, "{member} is parted from the group: the host goes on alone");
            player.bridge.call("DetachFromPartyGroup", &[serde_json::json!(member)])?;
        }
    }
    Ok(())
}

/// Keeps the party together: every companion out of a fight is linked to the host's group (an order of the bot's own
/// unlinked it), and one the following left behind is led back by the map's way, a hop at a time; whether the host
/// should wait for one being led back.
pub fn regroup(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let Some(at) = player.bridge.position(host)? else { return Ok(false) };
    let mut called = false;
    let mut fetch = None;
    for member in super::party(player)? {
        if same(&member, host) || player.bridge.is("IsInCombat", &member)? {
            continue;
        }
        let d = player.bridge.distance(&member, host)?.unwrap_or(0.0);
        let mut together = linked(player, &member, host)?;
        if !together && d <= STRAY {
            // (The engine links none from afar: then it is called nearer first.)
            player.bridge.call("AttachToPartyGroup", &[serde_json::json!(member), serde_json::json!(host)])?;
            together = linked(player, &member, host)?;
            if together {
                log_info!(LOG, "{member} is linked to the party again");
            }
        }
        if d <= STRAY && (together || d <= LINK_NEAR) {
            player.travel.recalls.remove(&member);
            continue;
        }
        let now = Instant::now();
        let Some(stands) = player.bridge.position(&member)? else { continue };
        let recall = player.travel.recalls.entry(member.clone()).or_insert(Recall { called: now - RECALL, since: now, walked: (stands, now), left: None, fetched: None });
        if recall.left.is_some_and(|t| t.elapsed() < LEFT_BEHIND) {
            continue;
        }
        if recall.left.take().is_some() {
            (recall.since, recall.walked) = (now, (stands, now));
        } else if distance3(stands, recall.walked.0) > 2.0 {
            recall.walked = (stands, now);
        }
        if recall.walked.1.elapsed() > NO_NEARER || recall.since.elapsed() > LONG_WAY {
            // The party stays together: one who does not come when called is gone back for by the host itself
            // (the others follow it), and only where no way leads to it either is it left for a while.
            if recall.fetched.get_or_insert(now).elapsed() < FETCH_FOR {
                if fetch.is_none() {
                    fetch = Some(member.clone());
                }
                called = true;
                continue;
            }
            log_info!(LOG, "{member} cannot be brought back to the party, nor reached ({d:.0} m off): going on without it for a while");
            recall.left = Some(now);
            recall.fetched = None;
            continue;
        }
        called = true;
        if recall.called.elapsed() < RECALL {
            continue;
        }
        recall.called = now;
        log_info!(LOG, "calling {member} back to the party ({d:.0} m off)");
        if super::chart::lead(player, &member, at)?.is_none() {
            step_towards(player, &member, at)?;
        }
    }
    if fetch.is_some() && fetch != player.travel.fetch {
        log_info!(LOG, "{} does not come when called: the host goes back for it", fetch.as_deref().unwrap_or_default());
    }
    player.travel.fetch = fetch;
    Ok(called)
}

/// Whether the party is together: nobody of it farther from the host than a companion strays before it is called
/// back (those in a fight are where the fight is). The party travels by the map, and goes through a door that
/// leads elsewhere, only together: who is not with the host then is left where it stands.
pub fn together(player: &mut Player, host: &str) -> bool {
    strays(player, host, STRAY).map_or(true, |s| s.is_empty())
}

/// Brings `who` (a party member out of a fight) a hop nearer `ally` (one in it).
pub fn join(player: &mut Player, who: &str, ally: &str) -> Result<bool, BridgeError> {
    let Some(at) = player.bridge.position(ally)? else { return Ok(false) };
    // By the map's way where the level has one (round the walls, over the gaps the ally jumped), else straight on.
    match super::chart::lead(player, who, at)? {
        Some(led) => Ok(led),
        None => step_towards(player, who, at),
    }
}

/// How many looks in a row the one walking up to something may be no nearer it before it acts from where it stands.
const NO_NEARER_LOOKS: u32 = 3;

/// Walks `who` up to `target` before it does anything with it (talks to it, uses it, takes it), as a player's
/// character walks up to what the player clicks: the host by its own walking, anybody else led there. Whether `who`
/// stands near enough now: within `near` metres, or within `far` where the walking finds no way nearer (a lever on
/// a wall, somebody on a perch). Until then a walk is ordered and nothing else is to be done.
pub fn walk_up(player: &mut Player, who: &str, target: &str, near: f64, far: f64, name: &str) -> Result<bool, BridgeError> {
    let Some(d) = player.bridge.distance(who, target)? else { return Ok(false) };
    if d <= near {
        player.travel.nearing = None;
        return Ok(true);
    }
    let key = format!("{who}>{target}");
    let (best, looks) = match &player.travel.nearing {
        Some((k, best, looks)) if *k == key => (*best, *looks),
        _ => (f64::MAX, 0),
    };
    let looks = if d < best - 0.3 { 0 } else { looks + 1 };
    player.travel.nearing = Some((key, d.min(best), looks));
    if d <= far && looks >= NO_NEARER_LOOKS {
        return Ok(true);
    }
    let host = player.story.host().is_some_and(|h| same(h, who));
    let walks = if host {
        // (A walk that ended or stalled is done with: the next is ordered afresh.)
        walking(player, who)?;
        hop(player, who, target, name)?
    } else {
        join(player, who, target)?
    };
    // (No way on at all, and near enough to reach out: from here, then.)
    Ok(!walks && d <= far)
}

/// The party members farther than `near` metres from `host` (those in a fight left out: they have their own
/// business).
pub fn strays(player: &mut Player, host: &str, near: f64) -> Result<Vec<String>, BridgeError> {
    let mut out = Vec::new();
    for member in super::party(player)? {
        if same(&member, host) || player.bridge.is("IsInCombat", &member)? {
            continue;
        }
        if player.bridge.distance(&member, host)?.is_some_and(|d| d > near) {
            out.push(member);
        }
    }
    Ok(out)
}

/// How near a platform's lever (flat, and in height) a party member stands when aboard.
const ABOARD: f64 = 3.5;
/// How near a platform's lever the host walks by the map before stepping onto the platform's own floor.
const BOARD_FROM: f64 = 9.0;
/// How long a platform sent or called is given to arrive before another order, in the game's time (the Mountain
/// Pass's cable car crosses in some twenty seconds).
const RIDE_TIME: Duration = Duration::from_secs(32);

/// The platform `what` stands on, as the game tells (None: it stands on none).
fn platform_under(player: &Player, what: &str) -> Result<Option<String>, BridgeError> {
    Ok(player
        .bridge
        .query("GetPlatformUnderObject", &[serde_json::json!(what), serde_json::Value::Null])?
        .and_then(|a| a.get(1).and_then(serde_json::Value::as_str).map(str::to_string))
        .filter(|p| !p.is_empty()))
}

/// Whether a platform sent or called a moment ago is still on its way (the faster the game runs, the sooner it is
/// there).
pub(super) fn riding(player: &Player) -> bool {
    player.story.riding.is_some_and(|t| t.elapsed() < RIDE_TIME.div_f64(player.speed.max(1.0)))
}

/// Rides a platform by the lever on it: where the platform stands at another station (its lever is far off, or far
/// above or below), the nearest of the levers that call it is walked up to and used; else every party member is
/// brought to stand by the platform's lever, and once all are aboard the host uses it. The step, or None when an
/// order was given that the caller reports.
pub(super) fn ride(player: &mut Player, who: &str, o: &Objective, lever: &'static str, calls: &[&'static str]) -> Result<Option<Step>, BridgeError> {
    let (Some(here), Some(at)) = (player.bridge.position(who)?, player.bridge.position(lever)?) else { return Ok(Some(Step::Waited(format!("{}: the platform is nowhere", o.name)))) };
    if riding(player) {
        return Ok(Some(Step::Waited(format!("{}: the platform is on its way", o.name))));
    }
    // Which station the platform stands at, and which one the host is at: each the nearest of the levers that call
    // it (a platform under way is at neither for long).
    let mut stations: Vec<(&'static str, Pos)> = Vec::new();
    for &call in calls {
        if let Some(p) = player.bridge.position(call)? {
            stations.push((call, p));
        }
    }
    let nearest = |to: Pos| stations.iter().min_by(|a, b| distance3(a.1, to).total_cmp(&distance3(b.1, to))).copied();
    if let (Some((ours, _)), Some((its, _))) = (nearest(here), nearest(at)) {
        if ours != its {
            // The platform is at its other station: called from this one.
            if walk_up(player, who, ours, USE_NEAR, USE_RANGE, o.name)? {
                log_info!(LOG, "{}: {who} calls the platform with {ours}", o.name);
                player.bridge.use_item(who, ours, "bg3bot_use")?;
                player.story.riding = Some(Instant::now());
            }
            return Ok(None);
        }
    }
    // Everybody aboard: on the platform's own floor, as the game tells (the platform under the lever is the one
    // under each of them); where it tells of no platform under the lever, by the lever.
    let platform = platform_under(player, lever)?;
    let mut aboard = true;
    for member in party(player)? {
        let Some(stands) = player.bridge.position(&member)? else { continue };
        let on = match &platform {
            Some(platform) => platform_under(player, &member)?.as_ref() == Some(platform),
            None => flat_distance(stands, at) <= ABOARD && (stands[1] - at[1]).abs() <= ABOARD,
        };
        if on {
            continue;
        }
        aboard = false;
        let host = crate::bridge::osi::same(&member, who);
        if host && flat_distance(stands, at) > BOARD_FROM && hop(player, who, lever, o.name)? {
            continue;
        }
        // (The last steps are on the platform's own floor, which no map knows.)
        if flat_distance(stands, at) <= MAX_ORDER && board(player, &member, at)? && host {
            player.travel.say(format!("{}: boarding the platform", o.name));
        }
    }
    if aboard {
        log_info!(LOG, "{}: everybody is aboard: {who} uses {lever}", o.name);
        player.bridge.use_item(who, lever, "bg3bot_use")?;
        player.story.riding = Some(Instant::now());
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chasm_is_noted_once_and_kept_clear_of() {
        let mut t = Travel::default();
        t.fell([-45.7, 6.2, 505.3]);
        t.fell([-45.2, 6.2, 505.0]);
        assert_eq!(t.chasms.len(), 1);
        assert!(t.near_chasm([-40.0, 30.0, 500.0]));
        assert!(!t.near_chasm([-3.9, 33.5, 475.6]));
    }

    /// No order goes as far as the engine teleports.
    const _: () = assert!(HOP < MAX_ORDER && MAX_ORDER < 56.0);
}
