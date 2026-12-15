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

use crate::bridge::osi::Pos;
use crate::log_info;
use crate::map::grid::Grid;
use crate::map::route::{route_for, Avoid, Leg, Link, Route};
use crate::map::LevelMap;

use super::jumps::FOLLOWER_SPARE;
use super::LOG;

/// A walked way that ends this far short of its target (or none) is diagnosed.
const DIAG_SHORT: f64 = 30.0;
/// A walked way that ends this far short of its target (and not as far as [`DIAG_SHORT`]) is only told of in the log: which
/// constraint cuts it shows there, and the way itself is kept.
const DIAG_NOTE: f64 = 8.0;
/// How often a diagnosis (or a note on a way taken anyway) is logged at most.
const DIAG_EVERY: Duration = Duration::from_secs(20);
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
        told(&map.grid, from, to, &usable, Avoid { shut: &shut, no_jump: &no_jump, danger: &danger, drop_leap, bars: &bars }, reach, short);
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
        for spot in avoid.shut {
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
        "diagnosis: the way on ends {short:?} m short; {:?} without the kept-off spots ({}); {:?} without the walled lines ({}); {:?} without the enemy zones ({}); {:?} without the jump limit; {:?} without any",
        ends(Avoid { shut: &[], ..avoid }),
        avoid.shut.len(),
        ends(Avoid { bars: &[], ..avoid }),
        avoid.bars.len(),
        ends(Avoid { danger: &[], ..avoid }),
        avoid.danger.len(),
        ends(Avoid { drop_leap: None, ..avoid }),
        ends(open)
    );
}
