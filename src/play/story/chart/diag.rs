//! A walked way on the map that ends well short of its target: where a drop is too long for the followers, the way is
//! taken at their whole reach when that reaches the target; otherwise the way is diagnosed in the log, constraint by
//! constraint, so that what cuts it shows.

use std::time::{Duration, Instant};

use crate::bridge::osi::Pos;
use crate::log_info;
use crate::map::grid::Grid;
use crate::map::route::{route_for, Avoid, Leg, Link, Route};

use super::jumps::FOLLOWER_SPARE;
use super::LOG;

/// A walked way that ends this far short of its target (or none) is diagnosed.
const DIAG_SHORT: f64 = 30.0;
/// How often a diagnosis (or a note on a way taken anyway) is logged at most.
const DIAG_EVERY: Duration = Duration::from_secs(20);

/// The walked way from `from` to `to`, as planned (`walked`): where it ends well short or not at all, a drop beyond the
/// followers' spare is taken at their whole reach when the way then reaches its target (the spare is a margin; where no
/// other way on exists it is the only one); otherwise the way is diagnosed in the log and `walked` is kept.
pub(super) fn retry(grid: &Grid, from: Pos, to: Pos, usable: &[Link], avoid: Avoid, reach: f64, walked: Option<Route>) -> Option<Route> {
    if walked.as_ref().is_some_and(|way| way.short <= DIAG_SHORT) {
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
    diagnose(grid, from, to, usable, avoid, reach, walked.as_ref().map(|way| way.short));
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

/// Logs, once in a while, how far the walked way from `from` to `to` ends short with each of its constraints taken away
/// in turn (the kept-off spots, the walled lines, the enemy zones, the jump limit), and with none, and the jumps the way
/// takes with none: which of them cuts the way on the map.
fn diagnose(grid: &Grid, from: Pos, to: Pos, usable: &[Link], avoid: Avoid, reach: f64, short: Option<f64>) {
    if !diag_due() {
        return;
    }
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
