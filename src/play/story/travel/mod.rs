//! Walking the party across a level as a player would: in short walks, together, and clear of chasms.
//!
//! Where the game's files give the level's map, the way is found on it ([`super::chart`]: the real ground, doors and ladders); what follows is the walking that feels its way, for a level without.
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

mod bursts;
mod cut_off;
pub(in crate::play::story) use cut_off::{muster, mustered_in_vain};
mod felt;
mod flood;
mod group;
pub(crate) use group::{before_the_gap, clear_the_landing, comes_no_more, holds_for_others, make_room, others_about, to_follow, waits_for_others, Across};
use group::{comes, left_behind};
pub(in crate::play::story) use group::{gather, goes_alone, gone_ahead, hurried, linked, look_again};
pub use group::{join, keep_chained, keep_chained_in_fights, part, together, trailing};
pub(crate) mod ladder;
mod leaps;
mod nearing;
pub(crate) use leaps::{came_back, leave_behind, led_ones_turned_away, may_be_a_wall, over, scatter, sent_over};
pub use nearing::{in_vain, on_its_own_way, walk_up_stalled};
pub(crate) mod ride;

pub use cut_off::{burns_out, by_nearest, by_the_next, look_afresh, still_cut_off, stranded, stranded_now, to_the_ablest};
use felt::{board, next_spot, step_towards};
pub(crate) use felt::{reachable, walkable};
pub(in crate::play::story) use flood::{leads as flood_leads, worth as flood_worth};
pub(crate) use ladder::{at_the_ladder, cut_a_looping_climb};
pub(in crate::play::story) use leaps::{led_to, watch as watch_for_leaps};
pub(crate) mod harm;
pub(in crate::play::story) use ride::{call_stone, ride, riding};

use super::walkthrough::Objective;
use super::{party, USE_NEAR, USE_RANGE};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::{Player, Step};
use crate::{log_error, log_info};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.travel");

/// How far about a spot where one of the party fell into a chasm no way is felt out beyond the map's, in metres.
const CHASM_LAND: f64 = 40.0;
/// How far short of its target the map's way may end for the rest to be felt out.
const FELT: f64 = 12.0;
/// How far one hop goes (short: the engine also moves a character at once when its path, not only the straight line, is too long, and a short hop rarely needs a long way round).
pub const HOP: f64 = 20.0;
/// The farthest a single order may send a character (the engine walks up to about 56 m; farther, it teleports).
pub const MAX_ORDER: f64 = 30.0;
/// How far from a chasm a party member fell into no hop may end.
const CHASM_BERTH: f64 = 12.0;
/// How wide a berth enemies too strong for the party are given (they see the party from about that far).
const DANGER_BERTH: f64 = 25.0;
/// How far from the walker enemies too strong for the party are looked up.
const DANGER_FAR: f64 = 300.0;
/// How near a dead end (or a spot already stood on, for a step around) a hop may not end.
const DEAD_END: f64 = 4.0;
/// How near the walker the ground is, whatever dead end it lies by: it must be able to walk away from where it stands.
const WALKER_BERTH: f64 = 3.0;
/// How near the end of the walk under way a new walk's end is the same spot (nothing new is ordered).
pub(crate) const SAME_SPOT: f64 = 1.0;
/// How often the log is told where the walking goes.
const SAY_EVERY: Duration = Duration::from_secs(4);
/// How long a walker may stand still before its walk counts as stalled, in the game's time (the faster the game
/// runs, the sooner a walker that stands is one that has stopped: at four times the speed it stood two seconds of the watcher's time, fifty times an hour, before it was sent on).
const STALL: Duration = Duration::from_millis(1800);
/// The least a walker stands, in the bot's own time, before its walk counts as stalled (the bot looks a few times a second: one look that finds it where it stood is none to go by).
const LEAST_STALL: Duration = Duration::from_millis(600);
/// How long after a jump has landed a walker that stands is not stalled (it picks itself up first).
const LANDING: Duration = Duration::from_millis(2000);
/// How long after a save was asked for a walker that stands is not stalled (the game stands still while it writes).
const SAVING: Duration = Duration::from_secs(8);
/// How far a walker gets from where it was to have got somewhere.
const GOT_AWAY: f64 = 3.5;
/// How long a walker may be about one spot, walking, before its walk counts as stalled, in the game's time (a walk
/// that takes it to and fro there, or not at all, gets it nowhere: it moves, so it never stands still).
const HEMMED: Duration = Duration::from_secs(9);
/// The least of that in the bot's own time.
const LEAST_HEMMED: Duration = Duration::from_secs(3);
/// How long between two looks counts as the walk going on (a fight, a talk, a save between: the time is not counted).
const HEMMED_GAP: Duration = Duration::from_millis(1500);
/// How close to its end a walk counts as arrived.
const ARRIVED: f64 = 2.0;
/// How far from its walk's end a walker is when the next walk is ordered, for a game running at normal speed: a
/// walker that is only sent on once it has arrived stands still between two walks (the bot looks a few times a
/// second, and has the party to see to). Scaled by the game's speed: the faster the game, the farther a walker gets between two looks.
const AHEAD: f64 = 3.0;
/// How long a walk ordered is given before the next is ordered ahead of its end (no order upon order).
const ORDERED: Duration = Duration::from_millis(350);
/// How fast a walker may seem to go between two looks before it counts as moved at once, per unit of the game's speed (a run is
/// about 5 m/s; looks come unevenly while the clock changes, and three false leaps of 13 to 35 m/s were seen in a night, while what the engine does at once is hundreds).
const TOO_FAST: f64 = 25.0;
/// How old the walker's position may be when it is looked at, in seconds (the bridge's answers asked for ahead).
const STALE: f64 = 0.3;
/// A move farther than this between two looks is a level's change (a new map), not a teleport.
const NEW_MAP: f64 = 400.0;
/// How near where it was ordered a walker moved at once lands, when it was the order that moved it.
const AT_ONCE_NEAR: f64 = 8.0;
/// How long after a jump down a long way only those on the host's own ledge are linked to it.
const FALLING_FOR: Duration = Duration::from_secs(60);
/// How far apart in height two may stand on one ledge, where no walk joins them (the drop into the orthon's lair is 2.6 m).
const SAME_LEDGE: f64 = 2.0;
/// How far a companion may be from the host before being called back.
const STRAY: f64 = 25.0;
/// How far behind the host a member may be before the host stops for it (the party sticks together, close: the user asked for
/// it twice; a door and a journey by the map are gone through only with everybody within [`STRAY`]).
const TRAILING: f64 = 12.0;
/// How near the host one led across a spotted trap is across it (the trap lies between the two no more).
const ACROSS_NEAR: f64 = 4.0;
/// How often at most whether anybody trails is asked while the host walks.
const TRAIL_LOOK: Duration = Duration::from_millis(700);
/// How long one linked to the party is left to follow by itself before it is called (a call unlinks it).
const FOLLOW_FOR: Duration = Duration::from_secs(6);
/// How long one that stands still meanwhile is left to: the engine is not walking it (three stood 28 m off for six seconds).
const FOLLOW_STILL: Duration = Duration::from_millis(1200);
/// How far one has gone to be walking, in metres.
const A_STEP: f64 = 0.5;
/// How near the host a companion that is not linked to its group is called before it is linked.
const LINK_NEAR: f64 = 8.0;
/// How long a companion called back is given before it is called again.
const RECALL: Duration = Duration::from_secs(3);
/// The least that lasts for the bot (a faster game has the companion at its hop's end sooner).
const RECALL_LEAST: Duration = Duration::from_millis(900);
/// How soon one before the gap the host has just jumped is told on, to its lip and over it (each stood at the lip a second and more).
const AT_THE_GAP: Duration = Duration::from_millis(450);
/// How soon one called while another of the party is in the air is called again.
const NEXT_JUMP: Duration = Duration::from_millis(250);
/// How far from the host a companion called back may be, in metres, before the host walks to meet it rather than stand and wait (the party was parted for the
/// crèche's egg, which the host took alone: it stood 46 s at the egg while three came 81 m at a walk, "it took the egg and stopped", 2026-12-20).
const MEET_FAR: f64 = 30.0;
/// How long a companion called back from beyond [`MEET_FAR`] is given before the host goes to meet it.
const MEET_AFTER: Duration = Duration::from_secs(3);
/// How long a companion called back may stand where it is before it is left there (the way back may be long and lead away from the host at first: what counts is that it walks).
const NO_NEARER: Duration = Duration::from_secs(9);
/// How long it may stand there before it is seen whether it stands where no walk leads from.
const PERCHED: Duration = Duration::from_secs(2);
/// How much nearer the host a companion must come for that to count as coming, in metres.
const NEARER_BY: f64 = 2.0;
/// How far from where it was last noted a companion must have walked for that to count as coming, in metres (those in camp wander about their corners, a few metres a way).
const WALKED_OFF: f64 = 8.0;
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
    /// where it was last seen to have walked on, and when (a real walk: it milling about, as the companions do in camp, is none), and how near the host it has come
    walked: (Pos, Instant, f64),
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
    /// the walker is on its way and near its walk's end: the next walk is ordered now, so that it never stops between two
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
    /// each time the host set out back for a companion that did not come, and where that one stood
    gone_back: Vec<group::Fetched>,
    /// who comes over to the host by a way of its own: since when, when last told on, and whether it had one then
    coming: Option<(String, Instant, Instant, bool)>,
    /// how near the end of its walk the host has come
    closing: leaps::Closings,
    /// when the host last landed a jump (it takes a moment to get going again)
    pub(crate) landed: Option<Instant>,
    /// whether the host goes on without the others now: the last steps of an errand only one may go on (see [`goes_alone`])
    pub(crate) solo: bool,
    /// the gap the host jumped last, while others of the party have yet to come over it
    pub(crate) across: Option<Across>,
    /// the party coming together before a fight, if one is
    mustering: Option<cut_off::Muster>,
    /// the way planned to the target, if any
    plan: Option<Plan>,
    /// where party members fell into a chasm (kept across loads: the chasms stay where they are)
    pub chasms: Vec<Pos>,
    /// what goes off as somebody comes near (see [`bursts`])
    bursts: bursts::Bursts,
    /// stretches the engine walked nobody through: it moved the walker across at once (kept across runs; no walk is
    /// ordered across one again)
    pub walls: Vec<crate::map::barrier::Line>,
    /// the jump spell last cast on each
    pub(crate) boosted: Vec<super::chart::Boost>,
    /// the climb last ordered of each walker (see [`ladder`])
    pub(crate) ladders: std::collections::BTreeMap<String, ladder::Climb>,
    /// who of the party the game has climbing, and since when it was seen so
    pub(crate) climbers: std::collections::BTreeMap<String, Instant>,
    /// where the party's members were last seen (see [`leaps`])
    pub(crate) seen: leaps::Seen,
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
    /// steps in a row a walk to its target found no way on by the map (the objective is given up after too many)
    pub no_way: u32,
    /// where enemies too strong for the party stand (looked up when a way is planned)
    danger: Vec<Pos>,
    /// the ground the fine grid last found (hops and the companions' walks keep to it where it reaches)
    ground: Option<super::path::Ground>,
    /// companions being called back to the party
    recalls: std::collections::HashMap<String, Recall>,
    /// when whether anybody trails was last asked, and the answer
    trail: Option<(Instant, bool)>,
    /// when living enemies about the host were last looked for, and whether there were any
    foes_near: Option<(Instant, bool)>,
    /// when one last jumped down a long way: meanwhile nobody is linked to another (a linked one follows the leader's
    /// jump, and may fall short of its ground)
    pub(crate) falling: Option<Instant>,
    /// whom the log told of as chained to the party in the fight under way
    chained_in: std::collections::BTreeSet<String>,
    /// since when that is kept
    chained_told: Option<Instant>,
    /// when the companions were last looked at to be chained to the host's group
    chain_looked: Option<Instant>,
    /// the companion the host goes back for (it did not come when called)
    pub(crate) fetch: Option<String>,
    /// when the walking last told the log where it goes (of the several a second it hears of one now and then)
    said: Option<Instant>,
    /// the walks up to things
    pub(in crate::play::story) nearing: nearing::Walks,
    /// how many hops in a row found no way on, the map's way ending far short of the target
    stranded: u32,
    /// when the ways tried were last forgotten for being cut off (no waypoint leads on)
    forgot: Option<Instant>,
    /// the way found by flooding the engine's ground where the map has none, held for its target
    flood: Option<flood::Flood>,
    /// how many times in a row they were forgotten with the host held about one spot, and where
    forgets: (u32, Option<Pos>),
    /// where the host has been walking about, how long it has been about there while it walked, and when it was
    /// last looked at
    hemmed: Option<(Pos, Duration, Instant)>,
}

impl Travel {
    /// Notes a chasm a character fell into at `at`.
    pub fn fell(&mut self, at: Pos) {
        if !self.chasms.iter().any(|c| flat_distance(*c, at) < 2.0) {
            log_info!(LOG, "a chasm at {at:?}: hops keep clear of it");
            self.chasms.push(at);
        }
    }

    /// Notes that the walker is at `at`, walking; whether it has been about one spot for [`HEMMED`] of walking (a
    /// walk that takes it to and fro there gets it nowhere, and moving, it never stands still to be found stalled).
    fn hemmed(&mut self, at: Pos, speed: f64) -> bool {
        let now = Instant::now();
        let gap = self.hemmed.map_or(Duration::ZERO, |(_, _, looked)| now.duration_since(looked));
        match self.hemmed {
            Some((spot, spent, _)) if flat_distance(spot, at) < GOT_AWAY && (spot[1] - at[1]).abs() < SAME_LEDGE => {
                let spent = if gap <= HEMMED_GAP { spent + gap } else { spent };
                self.hemmed = Some((spot, spent, now));
                spent >= HEMMED.div_f64(speed.max(1.0)).max(LEAST_HEMMED)
            }
            _ => {
                self.hemmed = Some((at, Duration::ZERO, now));
                false
            }
        }
    }

    /// Whether `p` is near a known chasm, or near enemies too strong for the party.
    fn near_chasm(&self, p: Pos) -> bool {
        self.chasms.iter().any(|c| flat_distance(*c, p) < CHASM_BERTH) || self.danger.iter().any(|d| flat_distance(*d, p) < DANGER_BERTH)
    }

    /// Whether one of the party fell into a chasm about `p` before: ground where no way is felt out beyond the map's own.
    fn fell_about(&self, p: Pos) -> bool {
        self.chasms.iter().any(|c| flat_distance(*c, p) < CHASM_LAND)
    }

    /// Notes that something was got where the walker is: its steps about there were no walk in vain.
    pub(crate) fn got_something(&mut self) {
        self.hemmed = None;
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

    /// Notes that the walk now leads `towards`, for `purpose`: what was tried on another way is forgotten.
    pub(super) fn heading(&mut self, towards: &str, purpose: &str) {
        if self.towards != towards || self.purpose != purpose {
            self.towards = towards.to_string();
            self.purpose = purpose.to_string();
            self.forget_ways();
        }
    }

    /// Forgets the walk under way and the ways tried (a game loaded: the party stands elsewhere).
    pub fn loaded(&mut self) {
        self.walk = None;
        self.falling = None;
        // (Where each member stood before the load tells nothing of the move to where the save has them: the jump was taken for a move at once, and
        // its line for a wall, the three of them across the burning inn's yard, 2026-12-18.)
        self.seen = leaps::Seen::default();
        self.forget_ways();
        self.chart.loaded();
    }

    /// Forgets the ways tried (a new target, or a fresh try).
    pub fn forget_ways(&mut self) {
        self.stranded = 0;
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
    // (Since the walker was last seen to move: where it stands may be a moment old, and two looks close together then show a run as a leap.)
    let speed = jump / (w.moved.elapsed().as_secs_f64() + STALE).max(0.05);
    w.looked = Instant::now();
    // (Not judged when the game's clock changed since the walker was last seen to move: a run at the quicker clock, looked at after a talk at the slower one, reads as a leap.)
    let clock_changed = player.speed_changed.is_some_and(|t| t > w.moved);
    if !w.leap && !clock_changed && speed > TOO_FAST * player.speed.max(1.0) && jump > 3.0 && jump < NEW_MAP && !player.travel.chart.watchers.is_empty() {
        // (Set back by a watcher that saw the walker: the story's doing, and nothing against the spot.)
        player.travel.walk = None;
        return Ok(Walking::Stalled);
    }
    if !w.leap && !clock_changed && speed > TOO_FAST * player.speed.max(1.0) && jump > 3.0 && jump < NEW_MAP {
        // (Moved elsewhere than where it was ordered: a journey by the map or a scene, nothing against the walk.)
        if flat_distance(at, w.to) > AT_ONCE_NEAR {
            player.travel.walk = None;
            return Ok(Walking::Stalled);
        }
        // The engine moved the walker at once (a path too long for it to walk): no hop may end here again.
        log_error!(LOG, "{who} moved {step:.0} m at {speed:.0} m/s: the engine moved it at once, not walking; no walk is ordered across there again");
        player.travel.dead_ends.push(w.to);
        player.travel.walls.extend(Some([w.last, at]).filter(may_be_a_wall));
        player.travel.chart.forget_way();
    }
    if !w.leap && !player.saved_at.is_some_and(|t| t.elapsed() < SAVING) && player.travel.hemmed(at, player.speed) {
        // (Walking to and fro about one spot, or ordered the same step again and again: the spots it was sent to
        // there are kept off, and the way is found again.)
        let sent = player.travel.chart.lately_ordered(at, GOT_AWAY * 2.0, HEMMED * 2);
        log_info!(
            LOG,
            "{who} has walked about [{:.0}, {:.0}, {:.0}] and got nowhere ({} orders there): its walk is dropped and no way is found across there for a while",
            at[0],
            at[1],
            at[2],
            sent.len()
        );
        for spot in sent.iter().chain(std::iter::once(&w.to)) {
            player.travel.chart.keep_off(*spot);
        }
        player.travel.dead_ends.push(w.to);
        player.travel.hemmed = None;
        player.travel.walk = None;
        return Ok(Walking::Stalled);
    }
    if flat_distance(at, w.to) <= ARRIVED {
        player.travel.walk = None;
        return Ok(Walking::Arrived);
    }
    if (w.leap && super::chart::refused(player, who)) || (!w.leap && leaps::turned_away(player, who, at, w.to)?) {
        player.travel.walk = None;
        return Ok(Walking::Stalled);
    }
    if step > 0.3 {
        // (One seen to walk away stands no more where it stood, though it comes by there again.)
        player.story.stood = player.story.stood.filter(|(_, was, ..)| flat_distance(*was, at) < super::STOOD_NEAR);
        w.last = at;
        w.moved = Instant::now();
        player.travel.walk = Some(w);
        let near = !w.leap && w.ordered.elapsed() >= ORDERED && flat_distance(at, w.to) <= AHEAD * player.speed.max(1.0);
        return Ok(if near { Walking::Nearing } else { Walking::Underway });
    }
    player.travel.walk = Some(w);
    if !w.leap && leaps::cut_by_a_cast(player, who, &w) {
        (player.travel.walk, player.story.last_order) = (None, None);
        return Ok(Walking::Idle);
    }
    // (A jump ordered stands still a moment before it leaves the ground: judged by the chart, not as a walk. A climber goes up, not across: taken for stalled half a second up a ladder, its
    // climb was cut off half way, and up and down the same ladder the host went three times; only one on it longer than a climb takes is one the engine loops.)
    let landing = player.travel.landed.is_some_and(|t| t.elapsed() < LANDING);
    let climbing = ladder::climbing(player, who, at)?;
    if w.moved.elapsed() < STALL.div_f64(player.speed.max(1.0)).max(LEAST_STALL) || landing || climbing || super::chart::jumping(player) || super::chart::opening(player) {
        return Ok(Walking::Underway);
    }
    if player.saved_at.is_some_and(|t| t.elapsed() < SAVING) {
        // (The game stood still to write its save, and the walker with it: nothing is wrong with its way. Sent on as soon as the game goes on: the order did not outlast the save.)
        player.travel.walk = None;
        return Ok(Walking::Idle);
    }
    player.travel.walk = None;
    player.travel.dead_ends.push(w.to);
    player.travel.chart.forget_way();
    Ok(Walking::Stalled)
}

/// Orders `who` to walk to `to` (the engine walks it there; `EntityEvent(who, event)` when it has arrived), unless a
/// closed door stands in the way: every walk the bot orders goes through here, and none goes through a closed
/// door ([`super::chart::barred`]). Whether the walk was ordered.
pub(crate) fn walk_to(player: &Player, who: &str, to: Pos, event: &str) -> Result<bool, BridgeError> {
    if let Some(from) = player.bridge.position(who)? {
        // (On a ladder: an order now takes the climber off it half way, down it falls, and up it climbs again, for ever. The climb
        // is left to end, as is a jump.)
        if super::chart::mid_jump(player, who) || ladder::on_one(player, who, from)? {
            return Ok(true);
        }
        if let Some(door) = super::chart::barred(player, from, to)? {
            log_info!(LOG, "no walk for {who}: the closed door {door} stands in the way");
            cut_off::refused(who, from, to);
            return Ok(false);
        }
    }
    player.bridge.move_to(who, to, "Run", event)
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
    // (And where it fell, until it is stronger.)
    if let Some(level) = player.story.host().map(|host| player.bridge.level(host)).transpose()?.flatten() {
        let region = player.state.level.as_deref().unwrap_or_default();
        out.extend(player.story.hunt.deathly(level, region).filter(|at| flat_distance(*at, from) < DANGER_FAR));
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
        // (The ground by the walker is never ruled out for a dead end: stood within the berth of one, the walker had no ground to start from, "a way of 0 spots", and
        // stood in the House of Grief for a quarter of a minute, 2026-12-21.)
        let bad = |p: Pos| t.near_chasm(p) || (flat_distance(from, p) > WALKER_BERTH && t.dead_ends.iter().any(|e| flat_distance(*e, p) < DEAD_END));
        let mut steps = None;
        if d > FINE_NEAR {
            let ground = super::path::survey(&player.bridge, who, super::path::COARSE, from, from, to[1], &bad)?;
            steps = super::path::way(&ground, to).filter(|s| s.last().is_some_and(|end| flat_distance(*end, to) < d - PROGRESS));
        }
        let mut fine = None;
        if steps.is_none() {
            let centre = if d <= FINE_NEAR { [(from[0] + to[0]) / 2.0, from[1], (from[2] + to[2]) / 2.0] } else { from };
            let fine_grid = if d <= FINE_NEAR { super::path::Grid::near(d) } else { super::path::FINE };
            let ground = super::path::survey(&player.bridge, who, fine_grid, centre, from, to[1], &bad)?;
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

/// The errands whose thing is left.
const TRIFLES: [&str; 2] = ["pick up", "forage"];

/// Walks `who` (the host) one hop towards `target`, the companions along; whether a hop was found.
pub fn hop(player: &mut Player, who: &str, target: &str, name: &str) -> Result<bool, BridgeError> {
    let before = player.travel.no_way;
    let went = hop_towards(player, who, target, name)? || cut_off::door_opened(player, who)?;
    // (A way that ends too far short is not kept, and has no length to ask for: the hops it failed are counted. The gaps are asked about for any: Raphael's stash stood open for half a minute, 2026-12-30.)
    let cut_off = !went && (player.travel.no_way > before || player.travel.chart.short().is_some_and(|short| short > FELT));
    player.travel.stranded = if cut_off { player.travel.stranded + 1 } else { 0 };
    if cut_off || !went && player.travel.chart.short().is_some() {
        super::chart::passages::gaps_for_one_cut_off(player);
    }
    Ok(went)
}

/// Orders the hop [`hop`] counts.
fn hop_towards(player: &mut Player, who: &str, target: &str, name: &str) -> Result<bool, BridgeError> {
    let (Some(from), Some(to)) = (player.bridge.position(who)?, player.bridge.position(target)?) else { return Ok(false) };
    // (Nor is a way planned from a ladder: a climber half way up stands off the map, and the way planned from there leads down.)
    if ladder::climbing(player, who, from)? || flood::under_way(player, who, from, to, name)? {
        return Ok(true);
    }
    if player.travel.towards != target || player.travel.purpose != name {
        player.travel.towards = target.to_string();
        player.travel.purpose = name.to_string();
        player.travel.forget_ways();
    }
    let d = flat_distance(from, to);
    // By the level's map, where the game's files give one: the way is known, doors and ladders with it. (Not a detour for an errand.)
    let mapped = super::chart::hop(player, who, from, to, target, name)?;
    let mapped = if super::hunt::detour(player, target, name, from, to) { return Ok(false) } else { mapped };
    // (Nearer by what is left of the map's way: through a door that leads elsewhere the straight line grows. Only where
    // there is no map is the straight line the measure.)
    if let Some(left) = player.travel.chart.left(target, from).or_else(|| mapped.is_none().then_some(d)) {
        match player.travel.nearest {
            Some((best, _)) if left >= best - 1.0 => {}
            _ => player.travel.nearest = Some((left, Instant::now())),
        }
    }
    // (By a deadly space, and where the party fell into a chasm before, only the map's way is walked: the engine's own ground and its own line
    // may cross what kills. The host, with no way of the map's on to the warden of Moonrise's prison, was walked along the engine's ground and
    // then a line felt out, over the brink of the prison's pit, a save loaded and the same again, five times in four minutes, 2026-12-20:
    // "character jump off chasm and die fix it".)
    let deadly = super::chart::perilous(player, from) || player.travel.fell_about(from);
    match mapped {
        Some(true) => {
            player.travel.no_way = 0;
            if let Some(walk) = player.travel.walk {
                player.travel.visited.push(walk.to);
            }
            return Ok(true);
        }
        Some(false) if d > HOP => {
            player.travel.no_way += 1;
            // (The map's way ends far short: the engine's own ground may lead on where the map has none.)
            if (flood::known(player, from) || !deadly && player.travel.chart.short().is_some_and(|short| short > FELT)) && flood::step(player, who, from, to, name)? {
                return Ok(true);
            }
            log_info!(LOG, "{name}: no way on towards {target} from here ({d:.0} m to go)");
            return Ok(false);
        }
        // (Nor towards what lies far below or above where the map has no way: a body at the foot of Grymforge's chasm, twenty metres
        // down and seven off, was felt for along the engine's line, and Wyll walked over the brink, 2026-12-18. And counted as no way on: a jar four metres over its head had Shadowheart pace to
        // and fro under it for a minute and more, 2026-12-30.)
        Some(false) if felt::other_floor(from, to) => {
            player.travel.no_way += 1;
            log_info!(LOG, "{name}: {target} lies {:.0} m {} and the map has no way there", (to[1] - from[1]).abs(), if to[1] < from[1] { "below" } else { "above" });
            return Ok(false);
        }
        Some(false) | None if deadly => {
            log_info!(LOG, "{name}: no way on by the map towards {target}, and none felt out by a deadly space ({d:.0} m to go)");
            return Ok(false);
        }
        // (The map's way ends a long way short: nothing felt out gets there either, and feeling about only led the
        // walker to and fro between the map's way and its own.)
        Some(false) if player.travel.chart.short().is_some_and(|short| short > FELT) => {
            // (The engine's own ground may lead on where the map's does not.)
            if flood::step(player, who, from, to, name)? {
                return Ok(true);
            }
            log_info!(LOG, "{name}: the map leads no nearer {target} ({d:.0} m to go)");
            return Ok(false);
        }
        // (Nothing is felt out for a trifle: of twenty-nine things and containers the map's way ended short of, two were come to, and
        // the others took five seconds each, a bottle on a shelf ten: 2026-12-15.)
        Some(false) if TRIFLES.contains(&name) => {
            log_info!(LOG, "{name}: the map's way ends short of {target}: not worth feeling for ({d:.0} m to go)");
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
    if !walk_to(player, who, at, "bg3bot_walk")? {
        return Ok(false);
    }
    player.travel.walk = Some(Walk { to: at, last: from, moved: Instant::now(), looked: Instant::now(), leap: false, ordered: Instant::now() });
    player.travel.visited.push(at);
    Ok(true)
}

/// Whether the host got no nearer its target for longer than [`STUCK`].
pub fn stuck(player: &Player) -> bool {
    player.travel.nearest.is_some_and(|(_, t)| t.elapsed() > STUCK)
}

/// Whether one at `p` stands on the ledge of the host at `at`: about as high, or on ground a walk joins to it (a floating
/// rock slopes by more than a ledge's height: followers 3 m up the host's own rock were waited for for good).
fn on_the_ledge(player: &mut Player, host: &str, p: Pos, at: Pos) -> Result<bool, BridgeError> {
    Ok((p[1] - at[1]).abs() < SAME_LEDGE || super::chart::one_ground(player, host, p, at)?)
}

/// Whether nobody of the party still stands up on a ledge above `at`, or `below` it either (one given up on for a while aside, and one down: it cannot follow, and the party waited at the next
/// drop for it, walking back and forth, for good). One sent out alone waits for nobody (Lae'zel stood over the djinni's chest for those left at the circus, 2 km off, 2026-12-27).
pub(super) fn all_down(player: &mut Player, host: &str, at: Pos, below: bool) -> Result<bool, BridgeError> {
    let others = if player.travel.solo { Vec::new() } else { super::party(player)? };
    for member in others {
        let left = player.travel.recalls.get(&member).is_some_and(|r| r.left.is_some_and(|t| t.elapsed() < LEFT_BEHIND));
        if same(&member, host) || left || player.bridge.hitpoints(&member)? == Some(0) {
            continue;
        }
        let Some(p) = player.bridge.position(&member)? else { continue };
        if (below || p[1] > at[1]) && !on_the_ledge(player, host, p, at)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Keeps the party together: every companion out of a fight is linked to the host's group (an order of the bot's own
/// unlinked it), and one the following left behind is led back by the map's way, a hop at a time; whether the host
/// should wait for one being led back.
pub fn regroup(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let Some(at) = player.bridge.position(host)?.filter(|_| !leaps::over(player, host)) else { return Ok(false) };
    let mut called = false;
    let mut fetch = None;
    let falling = player.travel.falling.is_some_and(|t| t.elapsed() < FALLING_FOR);
    // (Those who follow take a ladder one after another, a second or two each: while one of the party is on one the rest
    // are on their way, and none is called. A call takes one out of the following, and the bot's own orders, a ladder
    // each, got in one another's way: two came up, the third walked off from the ladder's foot and was gone back for.)
    let queueing = !ladder::climbers(player)?.is_empty();
    for member in super::party(player)? {
        // (Nor is one down called or gone back for: it is helped up where a walk gets to it.)
        if same(&member, host) || player.story.shot.sent_off(&member) || player.bridge.hitpoints(&member)? == Some(0) {
            continue;
        }
        if player.bridge.is("IsInCombat", &member)? {
            // (A fight is no time spent not coming: two who had stood cut off through one were given up on the moment it ended, and never called.)
            if !left_behind(player, &member) {
                player.travel.recalls.remove(&member);
            }
            continue;
        }
        let d = player.bridge.distance(&member, host)?.unwrap_or(0.0);
        let mut together = linked(player, &member, host)?;
        // (Linked again as soon as it is on the host's own ledge: one still up on a ledge above would jump after the host from where it stands.)
        let here = !falling || matches!(player.bridge.position(&member)?, Some(p) if on_the_ledge(player, host, p, at)?);
        if !together && d <= STRAY && here && !leaps::over(player, &member) && !super::chart::passing(player, &member)? && !super::chart::across_a_drop(player, &member, host)? {
            // (The engine links none from afar: then it is called nearer first.)
            player.bridge.call("AttachToPartyGroup", &[serde_json::json!(member), serde_json::json!(host)])?;
            together = linked(player, &member, host)?;
            if together {
                log_info!(LOG, "{member} is linked to the party again");
            }
        }
        let Some(stands) = player.bridge.position(&member)? else { continue };
        // (One beyond a trap the party has spotted is led right across: the following walked it back from the trap's edge each time.)
        // (Nor one on the far side of the gap the host has just jumped, however near: they come over one at a time.)
        // (One who jumps after the host by itself, called by nobody, is neither called nor waited for.)
        if !player.travel.recalls.contains_key(&member) && super::chart::mid_jump(player, &member) {
            continue;
        }
        if group::let_be(player, host, &member, stands)? {
            called = true;
            continue;
        }
        let at_the_gap = group::beyond(player, stands);
        let held_back = d > ACROSS_NEAR && player.story.loot.traps.between(stands, at) || at_the_gap || group::gone_for(player, &member, stands, d);
        if d <= TRAILING && (together || d <= LINK_NEAR) && !held_back {
            player.travel.recalls.remove(&member);
            continue;
        }
        let now = Instant::now();
        let recall = player.travel.recalls.entry(member.clone()).or_insert(Recall { called: now - RECALL, since: now, walked: (stands, now, d), left: None, fetched: None });
        if recall.left.is_some_and(|t| t.elapsed() < LEFT_BEHIND) {
            continue;
        }
        // (One following comes by itself: the host waits for it a while before it is called.)
        if together && queueing && recall.left.is_none() {
            recall.since = now;
        }
        if together && recall.since.elapsed() < FOLLOW_FOR && recall.left.is_none() && !held_back {
            if distance3(stands, recall.walked.0) > A_STEP {
                recall.walked = (stands, now, d.min(recall.walked.2));
            }
            if queueing || recall.walked.1.elapsed() < FOLLOW_STILL {
                called = true;
                continue;
            }
        }
        if recall.left.take().is_some() {
            (recall.since, recall.walked) = (now, (stands, now, d));
        } else if comes(recall, stands, d) {
            recall.walked = (stands, now, d.min(recall.walked.2));
        }
        let far = d > MEET_FAR && recall.since.elapsed() > MEET_AFTER;
        if recall.walked.1.elapsed() > NO_NEARER || recall.since.elapsed() > LONG_WAY || far {
            // The party stays together: one who does not come when called is gone back for by the host itself, and left for a while where no way leads.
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
        // (A hop is walked the sooner the faster the game runs: the next is ordered as soon.)
        if recall.called.elapsed() < group::next_call(recall, player.state.arrived.get(crate::bridge::osi::guid(&member)), at_the_gap, player.speed) {
            continue;
        }
        if group::comes_by_itself(player, &member, together, now)? {
            continue;
        }
        log_info!(LOG, "calling {member} back to the party ({d:.0} m off)");
        let perched = player.travel.recalls.get(&member).is_some_and(|r| r.walked.1.elapsed() > PERCHED);
        if !(perched && super::chart::off_a_perch(player, &member, at)?) && super::chart::lead(player, &member, at)?.is_none() {
            step_towards(player, &member, at)?;
        }
    }
    group::goes_back(player, fetch)?;
    Ok(called)
}

/// How many looks in a row the one walking up to something may be no nearer it before it acts from where it stands.
const NO_NEARER_LOOKS: u32 = 3;

/// Walks `who` up to `target` before it does anything with it (talks to it, uses it, takes it), as a player's
/// character walks up to what the player clicks: the host by its own walking, anybody else led there. Whether `who`
/// stands near enough now: within `near` metres, or within `far` where the walking finds no way nearer (a lever on
/// a wall, somebody on a perch). Until then a walk is ordered and nothing else is to be done.
pub fn walk_up(player: &mut Player, who: &str, target: &str, near: f64, far: f64, name: &str) -> Result<bool, BridgeError> {
    let Some(d) = player.bridge.distance(who, target)? else { return Ok(false) };
    if d <= near && !behind_a_door(player, who, target)? {
        player.travel.nearing.there(who, target);
        return Ok(true);
    }
    let looks = nearing::looked(player, who, target, d)?;
    if d <= far + nearing::last_steps(player, who, target) && looks >= NO_NEARER_LOOKS && !behind_a_door(player, who, target)? {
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
    // (A walk that could not even be ordered, a locked door in its way, is soon taken for none.)
    if !walks {
        player.travel.nearing.not_ordered();
    }
    // (No way on at all, and near enough to reach out: from here, then.)
    Ok(!walks && d <= far && !behind_a_door(player, who, target)?)
}

/// Whether a closed door stands between `who` and `target` (other than the target itself): the engine, told to use
/// what lies behind one, walks its user through it.
pub(crate) fn behind_a_door(player: &Player, who: &str, target: &str) -> Result<bool, BridgeError> {
    let (Some(from), Some(to)) = (player.bridge.position(who)?, player.bridge.position(target)?) else { return Ok(false) };
    Ok(super::chart::closed_door(player, from, to)?.is_some_and(|door| !same(&door, target)))
}

/// The party members farther than `near` metres from `host` (those in a fight left out: they have their own
/// business); those left behind for a while among them when `all`.
pub fn strays(player: &mut Player, host: &str, near: f64, all: bool) -> Result<Vec<String>, BridgeError> {
    let others: Vec<String> = super::party(player)?.into_iter().filter(|member| !same(member, host) && !player.story.shot.sent_off(member)).collect();
    // (All in one request: each is a wait for the game's next story tick.)
    let asks: Vec<serde_json::Value> =
        others.iter().flat_map(|m| [serde_json::json!({ "query": "IsInCombat", "args": [m, null] }), serde_json::json!({ "query": "GetDistanceTo", "args": [m, host, null] })]).collect();
    if asks.is_empty() {
        return Ok(Vec::new());
    }
    let answers = player.bridge.batch(&asks)?;
    let at = |k: usize, i: usize| {
        answers.get(k).filter(|a| a.get("ok").and_then(serde_json::Value::as_bool) == Some(true)).and_then(|a| a.pointer(&format!("/args/{i}"))).and_then(serde_json::Value::as_f64)
    };
    let left: Vec<bool> = others.iter().map(|m| !all && player.travel.recalls.get(m).is_some_and(|r| r.left.is_some_and(|t| t.elapsed() < LEFT_BEHIND))).collect();
    Ok(others.into_iter().enumerate().filter(|(i, _)| !left[*i] && at(2 * i, 1) != Some(1.0) && at(2 * i + 1, 2).is_some_and(|d| d > near)).map(|(_, member)| member).collect())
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

    #[test]
    fn a_walker_about_one_spot_for_long_is_hemmed_in_and_one_that_gets_away_is_not() {
        let mut t = Travel::default();
        assert!(!t.hemmed([0.0, 0.0, 0.0], 1.0), "the first look starts the count");
        // (Looks close together add up; the spot it was first seen at is the anchor, and a step or two about it
        // changes nothing.)
        t.hemmed = Some(([0.0, 0.0, 0.0], HEMMED, Instant::now()));
        assert!(t.hemmed([2.0, 0.5, 1.0], 1.0), "to and fro within a few metres for nine seconds: hemmed in");
        t.hemmed = Some(([0.0, 0.0, 0.0], HEMMED, Instant::now()));
        assert!(!t.hemmed([20.0, 0.0, 0.0], 1.0), "got away: the count starts anew");
        assert!(!t.hemmed([21.0, 0.0, 0.0], 1.0));
        // (A break between two looks, a fight or a talk, is not time spent walking about.)
        t.hemmed = Some(([0.0, 0.0, 0.0], Duration::from_secs(1), Instant::now().checked_sub(Duration::from_secs(60)).unwrap()));
        assert!(!t.hemmed([1.0, 0.0, 0.0], 1.0), "the minute away adds nothing to the second spent");
        t.hemmed = Some(([0.0, 0.0, 0.0], Duration::from_secs(4), Instant::now()));
        assert!(t.hemmed([1.0, 0.0, 0.0], 3.0), "four seconds of a game three times as fast is a dozen");
        assert!(!t.hemmed([1.0, 9.0, 0.0], 3.0), "another floor is no spot about it");
    }

    /// No order goes as far as the engine teleports.
    const _: () = assert!(HOP < MAX_ORDER && MAX_ORDER < 56.0);
}
