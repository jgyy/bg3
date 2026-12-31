//! A walked way on the map that ends well short of its target: where a drop is too long for the followers, the way is
//! taken at their whole reach when that reaches the target; otherwise the way is diagnosed in the log, constraint by
//! constraint, so that what cuts it shows.
//!
//! The diagnosis is six searches of the whole map more, three to six seconds of them on the first act's lands, and it is
//! for whoever reads the log, not for the party: it is made on a thread of its own, one at a time, while the party goes
//! on (made in the step that asked for it, the party stood through every one: a tenth of the standing the idle watch
//! counted on 2026-12-14).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::map::grid::Grid;
use crate::map::route::{route_for, Avoid, Kept, Leg, Link, Route, NO_JUMP};
use crate::map::LevelMap;

use super::jumps::FOLLOWER_SPARE;
use super::LOG;
use crate::play::story::travel::{Walk, HOP};
use crate::play::Player;

/// For a way that ends where the host stands, at `from`, `short` metres from its target: where walks that came to nothing had the
/// spots about it kept off ([`super::Chart::keep_off`]), those are what ends it, and they are let go of, for the walk to be tried
/// again. Whether they were. (Whatever stood in the way has walked on by then, as a guest of Cora Highberry's did: the host stood
/// behind her wine table for half a minute with the way out free, and would have for three, 2026-12-16. One that stands there for
/// good has them kept off again by the next walks, and let go of after twice as long each time.)
pub(super) fn penned_in(player: &mut Player, from: Pos, short: f64) -> bool {
    if short < PENNED_SHORT {
        return false;
    }
    // (And where a talk turned the party back: standing within one with no way on, it has nothing to lose by asking again. It stood on the docks for half a minute instead, 2026-12-29.)
    let before = player.story.turned.len();
    player.story.turned.retain(|(spot, since)| flat_distance(*spot, from) > PENNED || since.elapsed() < TURNED_LET_GO);
    if player.story.turned.len() < before {
        log_info!(LOG, "the way ends at [{:.0}, {:.0}, {:.0}], where a talk turned the party back: the spot is let go of, and the walk is tried again", from[0], from[1], from[2]);
        player.travel.forget_ways();
        crate::play::story::travel::look_again(player);
        return true;
    }
    let chart = &mut player.travel.chart;
    let times = chart.let_go.filter(|(at, _, when)| flat_distance(*at, from) <= PENNED && when.elapsed() < LET_GO_AGE).map_or(0, |(_, times, _)| times);
    let about = |id: &str, spot: Pos| (id.starts_with("loop ") || id.starts_with("stuck ")) && flat_distance(spot, from) <= PENNED;
    let ages: Vec<Duration> = chart.shut.iter().filter(|(id, (spot, _))| about(id, *spot)).map(|(_, (_, at))| at.elapsed()).collect();
    if !ages.iter().min().is_some_and(|age| *age >= LET_GO.0 * 2u32.pow(times.min(LET_GO.1))) {
        return false;
    }
    log_info!(LOG, "the way ends at [{:.0}, {:.0}, {:.0}] for {} spots kept off about it: they are let go of, and the walk is tried again", from[0], from[1], from[2], ages.len());
    chart.shut.retain(|id, (spot, _)| !about(id, *spot));
    chart.let_go = Some((from, times + 1, Instant::now()));
    player.travel.forget_ways();
    crate::play::story::travel::look_again(player);
    true
}

/// Lets go of the spots kept off about `from`, where no walk leads to any of what is left to do; whether there were any. (Shadowheart stood on the docks where no call brought them back, four
/// spots of the quay were kept off for it, and the party, shut in by them, took every step of the round for a journey by the map, 2026-12-27.)
pub(crate) fn unpen(player: &mut Player, from: Pos) -> bool {
    let chart = &mut player.travel.chart;
    let before = chart.shut.len();
    chart.shut.retain(|id, (spot, _)| !((id.starts_with("loop ") || id.starts_with("stuck ")) && flat_distance(*spot, from) <= PENNED));
    // (Nor does ground that hurts for a while shut the party in: it melts, burns out or is gone through. Ice across the gate of Bloomridge Park had thirty steps put off for the map one after
    // another, eleven seconds long, and the party taken by it to where it would have walked, 2026-12-31.)
    let gone = before - chart.shut.len() + player.story.ground.let_go(from, PENNED);
    if gone > 0 {
        log_info!(LOG, "no walk leads anywhere from [{:.0}, {:.0}, {:.0}] with {gone} spots kept off about it: they are let go of", from[0], from[1], from[2]);
        player.travel.forget_ways();
    }
    gone > 0
}

/// How long a spot is kept off in a hall whose walls slide and whose watchers set whoever they see back to its door.
const MOMENT: Duration = Duration::from_secs(10);

impl super::Chart {
    /// Keeps every walk off `spot` for [`MOMENT`] only, and finds the way again: what bars the way there moves.
    pub(crate) fn keep_off_a_moment(&mut self, spot: Pos) {
        let since = Instant::now().checked_sub(super::LOOP_AGE.saturating_sub(MOMENT)).unwrap_or_else(Instant::now);
        self.shut.insert(format!("loop {:.1} {:.1} {:.1}", spot[0], spot[1], spot[2]), (spot, since));
        self.way = None;
    }
}

/// How long after a walk was ordered it is still finished as it was ordered (see [`on_as_ordered`]), and how much nearer the target than the way found now its end must lie, in metres.
const AS_ORDERED: (Duration, f64) = (Duration::from_secs(8), 3.0);

/// Has `who` (the host) at `from` finish the walk it was ordered last, where the way to `to` found from where it stands now ends `short` metres off and that walk's end lies nearer; whether it does.
/// The engine walks by ground the map does not hold, and found there halfway, with the way asked for afresh, no way leads on: between the barrels of the Elfsong's cellar the party stood for a
/// quarter of a minute, then left by the map and came back on foot, 2026-12-29. (Only halfway of a walk under way, which the engine has a path for. Not through what hurts.)
pub(super) fn on_as_ordered(player: &mut Player, who: &str, (from, to): (Pos, Pos), short: f64) -> Result<bool, BridgeError> {
    let Some((spot, when)) = player.travel.chart.orders.back().copied() else { return Ok(false) };
    let left = flat_distance(from, spot);
    if when.elapsed() > AS_ORDERED.0 || flat_distance(spot, to) + AS_ORDERED.1 > short || !(AS_ORDERED.1..=HOP).contains(&left) {
        return Ok(false);
    }
    if player.story.ground.between(from, spot) {
        return Ok(false);
    }
    log_info!(LOG, "no way is found from [{:.0}, {:.0}, {:.0}], halfway of a walk to [{:.0}, {:.0}, {:.0}]: it is finished as ordered", from[0], from[1], from[2], spot[0], spot[1], spot[2]);
    if !crate::play::story::travel::walk_to(player, who, spot, "bg3bot_walk")? {
        return Ok(false);
    }
    player.travel.walk = Some(Walk { to: spot, last: from, moved: Instant::now(), looked: Instant::now(), leap: false, ordered: Instant::now() });
    Ok(true)
}

/// For a way of `who`'s from `from` to `to` that ends too far short of its target, at whatever distance from the host it is cut: where
/// the spots that walks in vain had kept off are all that cuts it, those by the way are let go of, for it to be walked again. Whether
/// they were. (Led away once from a spot on the stairs by the tombstone shop, the host stood fourteen metres from it for over two minutes, with
/// no other way to the death knight, until the bot was started again, 2026-12-16. Searched for, and let go of, after twice as long
/// each time, as [`penned_in`] has it: while another way is had, they are not looked at.)
pub(super) fn cut_off(player: &mut Player, who: &str, map: &LevelMap, (from, to): (Pos, Pos), reach: f64) -> Result<bool, BridgeError> {
    let chart = &player.travel.chart;
    let times = chart.let_go.filter(|(at, _, when)| flat_distance(*at, from) <= PENNED && when.elapsed() < LET_GO_AGE).map_or(0, |(_, times, _)| times);
    let wait = LET_GO.0 * 2u32.pow(times.min(LET_GO.1));
    let ours = |id: &str| id.starts_with("loop ") || id.starts_with("stuck ");
    let kept: Vec<(String, Pos, Duration)> = chart.shut.iter().filter(|(id, _)| ours(id)).map(|(id, (spot, at))| (id.clone(), *spot, at.elapsed())).collect();
    // (And the jumps that did not land, but for those that do not go for good: let go of when nothing else is left to try.)
    let missed: Vec<(Pos, Duration)> =
        chart.missed_jumps.iter().filter(|(_, _, times, on)| *times < super::NO_JUMP_AGE.len() && *on == chart.fixtures.level).map(|(spot, at, ..)| (*spot, at.elapsed())).collect();
    let rested = times == 0 || chart.let_go.is_some_and(|(_, _, when)| when.elapsed() >= wait);
    // (And those given up for one led, about the host itself: Wyll missed the jump up to a ledge of Moonrise's hall three times, and the other three, up there already, had no way down again for
    // minutes, 2026-12-25. Lifted for a moment, for them to get off.)
    let given_up = chart.given_up_about(from, PENNED);
    let ages = kept.iter().map(|(_, _, age)| *age).chain(missed.iter().map(|(_, age)| *age));
    if !rested || !ages.min().map_or(!given_up.is_empty(), |age| age >= wait) {
        return Ok(false);
    }
    let links = super::usable(player)?;
    let off: Vec<Kept> = super::kept_off(player, &map.grid).into_iter().filter(|(spot, _)| !kept.iter().any(|(_, own, _)| own == spot)).collect();
    let (mut no_jump, bars) = (player.travel.chart.no_jumps(), super::shut_bars(player, &map.grid));
    no_jump.retain(|spot| !missed.iter().any(|(own, _)| own == spot));
    let avoid = Avoid { shut: &off, no_jump: &no_jump, lips: &[], danger: &[], drop_leap: super::jumps::drop_leap(player, who)?, company: 0, bars: &bars };
    let freed = route_for(&map.grid, from, to, &links, avoid, reach).filter(|way| way.short <= DIAG_NOTE);
    player.travel.chart.let_go = Some((from, times + 1, Instant::now()));
    let Some(way) = freed else {
        no_jump.retain(|spot| !given_up.contains(spot));
        let avoid = Avoid { shut: &off, no_jump: &no_jump, lips: &[], danger: &[], drop_leap: super::jumps::drop_leap(player, who)?, company: 0, bars: &bars };
        if given_up.is_empty() || route_for(&map.grid, from, to, &links, avoid, reach).is_none_or(|way| way.short > DIAG_NOTE) {
            return Ok(false);
        }
        log_info!(LOG, "only the jumps given up for one led pen {who} in at [{:.0}, {:.0}, {:.0}]: they are lifted for a moment, for it to get off", from[0], from[1], from[2]);
        player.travel.chart.lifted = Some(Instant::now());
        player.travel.chart.shut.retain(|id, _| !kept.iter().any(|(own, ..)| own == id));
        player.travel.forget_ways();
        crate::play::story::travel::look_again(player);
        return Ok(true);
    };
    let by_it = |spot: Pos| {
        way.legs.iter().any(|leg| match leg {
            Leg::Walk(p) | Leg::Use(_, p) | Leg::Jump(p) => near(*p, spot, 2.0 * CUTS),
        })
    };
    let cutting: Vec<String> = kept.into_iter().filter(|(_, spot, _)| by_it(*spot)).map(|(id, ..)| id).collect();
    let jumped: Vec<Pos> = missed.into_iter().map(|(spot, _)| spot).filter(|spot| by_it(*spot)).collect();
    log_info!(
        LOG,
        "only {} spots kept off after walks in vain, and {} of jumps that did not land, cut the way ({cutting:?}, {jumped:?}): they are let go of, and it is walked again",
        cutting.len(),
        jumped.len()
    );
    player.travel.chart.shut.retain(|id, _| !cutting.contains(id));
    player.travel.chart.missed_jumps.retain(|(spot, ..)| !jumped.contains(spot));
    player.travel.forget_ways();
    crate::play::story::travel::look_again(player);
    Ok(!cutting.is_empty() || !jumped.is_empty())
}

/// For a pocket `who` stands in at `from`: where nothing but the spots kept off after walks in vain makes it one, they are let go of. Whether they were; once for each place, for one that stands
/// barred in truth to be left by the map the next time. (Five books and scrolls picked up in one corner of the Open Hand's cellar were a walk to and fro there, the room's one way out was kept
/// off, and the party left by a waypoint, to walk back 460 metres for the caves' last chest, 2026-12-27.)
pub(crate) fn pocket_of_its_own(player: &mut Player, who: &str, from: Pos) -> Result<bool, BridgeError> {
    let chart = &mut player.travel.chart;
    if chart.let_go.is_some_and(|(at, _, when)| flat_distance(at, from) <= PENNED && when.elapsed() < LET_GO_AGE) {
        return Ok(false);
    }
    let own = |id: &str| id.starts_with("loop ") || id.starts_with("stuck ");
    let held = chart.shut.clone();
    chart.shut.retain(|id, _| !own(id));
    if held.len() == chart.shut.len() || super::cramped(player, who, from)? {
        player.travel.chart.shut = held;
        return Ok(false);
    }
    log_info!(LOG, "only spots kept off after walks in vain make a pocket of the ground about [{:.0}, {:.0}, {:.0}]: they are let go of", from[0], from[1], from[2]);
    player.travel.chart.let_go = Some((from, 1, Instant::now()));
    player.travel.forget_ways();
    crate::play::story::travel::look_again(player);
    Ok(true)
}

impl super::Chart {
    /// Lets go of every spot kept off, and of the jumps that did not land but for those that do not go for good, for all the level's ways
    /// to be asked afresh; not of those that came to nothing just now where the matter is a `side` one. (Let go of too, the wall of Lavernica's house was
    /// jumped at all over again, four times more, before her cellar was left, 2026-12-25.)
    pub(crate) fn let_all_go(&mut self, side: bool) {
        self.shut.clear();
        self.missed_jumps.retain(|(_, when, times, _)| *times >= super::NO_JUMP_AGE.len() || side && when.elapsed() < super::climbing::VAIN_AGE);
        self.let_go = None;
        // (Ground found gone in error, the walker on a climb, kept the party in the Wyrmway until a save was loaded, 2026-12-17.)
        self.fixtures.lost.forget();
    }
}

/// Lets go of the jumps held against the ways (missed, or refused by the game) that alone keep a way from each of `spots` (with how near it the way may end): from one of `froms` it is come to
/// with them and to none without. Which of the spots a way is open to now. (A jump is held against all that is six metres about it, and one refused is kept across runs. One by the bridge
/// before the Arcane Tower shut that tower off for good, and with it nine quest steps of 28 "with no walk to any", while the party walked the land over for experience, 2026-12-25.)
pub(crate) fn unbar(player: &mut Player, who: &str, froms: &[Pos], spots: &[(Pos, f64)]) -> Result<Vec<bool>, BridgeError> {
    let none = vec![false; spots.len()];
    if player.travel.chart.missed_jumps.is_empty() || froms.is_empty() {
        return Ok(none);
    }
    let held = std::mem::take(&mut player.travel.chart.missed_jumps);
    let walks = super::measure::walks_from_each(player, who, froms);
    let ways = walks.and_then(|walks| {
        let mut ways = Vec::new();
        for (at, reach) in spots {
            let walked = walks.iter().zip(froms).filter_map(|(walks, from)| walks.as_ref()?.within(&[(*at, *reach)])[0].map(|walk| (walk, *from)));
            let way = match walked.min_by(|a, b| a.0.total_cmp(&b.0)) {
                Some((_, from)) => super::measure::way(player, who, from, *at)?.map(|way| (from, way)),
                None => None,
            };
            ways.push(way);
        }
        Ok(ways)
    });
    player.travel.chart.missed_jumps = held;
    let level = player.travel.chart.fixtures.level.clone();
    let mut open = none;
    for (k, way) in ways?.into_iter().enumerate() {
        let Some((from, way)) = way else { continue };
        let jumped = jumps_of(from, &way.legs);
        let in_the_way = |spot: Pos| jumped.iter().any(|at| (at[0] - spot[0]).hypot(at[2] - spot[2]).hypot(at[1] - spot[1]) <= NO_JUMP);
        let before = player.travel.chart.missed_jumps.len();
        player.travel.chart.missed_jumps.retain(|(spot, _, _, on)| *on != level || !in_the_way(*spot));
        open[k] = player.travel.chart.missed_jumps.len() < before;
    }
    if open.contains(&true) {
        player.travel.chart.way = None;
    }
    Ok(open)
}

/// Where the jumps among `legs`, walked from `from`, are made from and land.
fn jumps_of(from: Pos, legs: &[Leg]) -> Vec<Pos> {
    let (mut at, mut spots) = (from, Vec::new());
    for leg in legs {
        if let Leg::Jump(to) = leg {
            spots.extend([at, *to]);
        }
        at = super::end(leg);
    }
    spots
}

/// A walked way that ends this far short of its target (or none) is diagnosed.
const DIAG_SHORT: f64 = 30.0;
/// A walked way that ends this far short of its target (and not as far as [`DIAG_SHORT`]) is only told of in the log: which
/// constraint cuts it shows there, and the way itself is kept.
const DIAG_NOTE: f64 = 8.0;
/// How often a diagnosis (or a note on a way taken anyway) is logged at most.
const DIAG_EVERY: Duration = Duration::from_secs(20);
/// How near the host a spot kept off pens it in, in metres.
const PENNED: f64 = 10.0;
/// How far short of its target a way ends at the least for the host to be penned in, in metres.
const PENNED_SHORT: f64 = 3.0;
/// How long a spot a talk turned the party back from is kept clear of at the least, the party standing by it with no way on.
const TURNED_LET_GO: Duration = Duration::from_secs(6);
/// How long a spot is kept off at the least before it is let go of, twice as long each time in a row, and how often it is doubled.
const LET_GO: (Duration, u32) = (Duration::from_millis(1500), 6);
/// How long after they were let go of the count begins anew.
const LET_GO_AGE: Duration = Duration::from_secs(600);
/// How near a spot the unconstrained way passes for the spot to be told as one that cuts the way, in metres.
const CUTS: f64 = 1.5;

/// Whether two spots are within `reach` of each other on the ground, on about the same floor.
fn near(a: Pos, b: Pos, reach: f64) -> bool {
    (a[0] - b[0]).hypot(a[2] - b[2]) <= reach && (a[1] - b[1]).abs() <= 2.0
}

/// The walked way from `from` to `to`, as planned (`walked`): where it ends well short or not at all, a drop beyond the
/// followers' spare is taken at their whole reach when the way then reaches its target (the spare is a margin; where no
/// other way on exists it is the only one); otherwise the way is diagnosed in the log and `walked` is kept.
pub(super) fn retry(map: &Arc<LevelMap>, from: Pos, to: Pos, usable: &[Link], avoid: Avoid, reach: f64, walked: Option<Route>) -> Option<Route> {
    let grid = &map.grid;
    if walked.as_ref().is_some_and(|way| way.short <= DIAG_SHORT) {
        // (A way that ends well short, though not far, is diagnosed in the log, and kept: a corridor cut off by a lock 13 m
        // from a trial's door stood the party for a quarter of an hour with nothing in the log to say what shut it.)
        if let Some(way) = walked.as_ref().filter(|way| way.short > DIAG_NOTE) {
            diagnose(map, from, to, usable, avoid, reach, Some(way.short));
        }
        return walked;
    }
    if let Some(limit) = avoid.drop_leap {
        let whole = Avoid { drop_leap: Some(limit + FOLLOWER_SPARE), ..avoid };
        if let Some(way) = route_for(grid, from, to, usable, whole, reach).filter(|way| way.short <= DIAG_SHORT) {
            if diag_due() {
                log_info!(LOG, "the way from {from:?} to {to:?} needs a drop beyond the followers' spare: taken at their whole reach ({:.1} m)", limit + FOLLOWER_SPARE);
            }
            return Some(way);
        }
    }
    diagnose(map, from, to, usable, avoid, reach, walked.as_ref().map(|way| way.short));
    walked
}

/// Whether a diagnosis is due: at most once per [`DIAG_EVERY`].
fn diag_due() -> bool {
    thread_local! {
        static LAST: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
    }
    let due = LAST.with(|last| last.get().is_none_or(|at| at.elapsed() >= DIAG_EVERY));
    if due {
        LAST.with(|last| last.set(Some(Instant::now())));
    }
    due
}

/// Whether a diagnosis is being made on its thread: one at a time.
static DIAGNOSING: AtomicBool = AtomicBool::new(false);

/// Has the way from `from` to `to` diagnosed in the log ([`told`]), once in a while and one at a time, on a thread of its
/// own: the party does not stand while it is made.
fn diagnose(map: &Arc<LevelMap>, from: Pos, to: Pos, usable: &[Link], avoid: Avoid, reach: f64, short: Option<f64>) {
    if DIAGNOSING.load(Ordering::Relaxed) || !diag_due() {
        return;
    }
    DIAGNOSING.store(true, Ordering::Relaxed);
    let map = Arc::clone(map);
    let (usable, shut, no_jump, danger, bars, drop_leap) = (usable.to_vec(), avoid.shut.to_vec(), avoid.no_jump.to_vec(), avoid.danger.to_vec(), avoid.bars.to_vec(), avoid.drop_leap);
    let made = std::thread::Builder::new().name("bg3bot-diagnosis".into()).spawn(move || {
        told(&map.grid, from, to, &usable, Avoid { shut: &shut, no_jump: &no_jump, lips: &[], danger: &danger, drop_leap, company: 0, bars: &bars }, reach, short);
        DIAGNOSING.store(false, Ordering::Relaxed);
    });
    if made.is_err() {
        DIAGNOSING.store(false, Ordering::Relaxed);
    }
}

/// Logs how far the walked way from `from` to `to` ends short with each of its constraints taken away in turn (the
/// kept-off spots, the walled lines, the enemy zones, the jump limit), and with none, and the jumps the way takes with
/// none: which of them cuts the way on the map.
fn told(grid: &Grid, from: Pos, to: Pos, usable: &[Link], avoid: Avoid, reach: f64, short: Option<f64>) {
    let ends = |a: Avoid| route_for(grid, from, to, usable, a, reach).map(|way| way.short);
    let open = Avoid { shut: &[], bars: &[], danger: &[], drop_leap: None, ..avoid };
    if let Some(way) = route_for(grid, from, to, usable, open, reach) {
        let jumps: Vec<Pos> = way
            .legs
            .iter()
            .filter_map(|leg| match leg {
                Leg::Jump(p) => Some(*p),
                _ => None,
            })
            .collect();
        log_info!(LOG, "diagnosis: the way with no constraints jumps at {jumps:?} (the jump limit {:?})", avoid.drop_leap);
        let across: Vec<Pos> = way
            .legs
            .iter()
            .map(|leg| match leg {
                Leg::Walk(p) | Leg::Use(_, p) | Leg::Jump(p) => *p,
            })
            .collect();
        let mut cut: Vec<Pos> = Vec::new();
        for (spot, _) in avoid.shut {
            if across.iter().any(|p| near(*p, *spot, CUTS)) && !cut.iter().any(|c| near(*c, *spot, 2.0 * CUTS)) {
                cut.push(*spot);
            }
        }
        if !cut.is_empty() {
            log_info!(LOG, "diagnosis: kept-off spots on that way: {:?}", &cut[..cut.len().min(6)]);
        }
    }
    log_info!(
        LOG,
        "diagnosis: the way on ends {short:?} m short; {:?} without the kept-off spots ({}); {:?} without the walled lines ({}); {:?} without the enemy zones ({}); {:?} without the jump limit; {:?} without the jumps that did not land ({}); {:?} without any",
        ends(Avoid { shut: &[], ..avoid }),
        avoid.shut.len(),
        ends(Avoid { bars: &[], ..avoid }),
        avoid.bars.len(),
        ends(Avoid { danger: &[], ..avoid }),
        avoid.danger.len(),
        ends(Avoid { drop_leap: None, ..avoid }),
        ends(Avoid { no_jump: &[], ..avoid }),
        avoid.no_jump.len(),
        ends(Avoid { no_jump: &[], ..open })
    );
}
