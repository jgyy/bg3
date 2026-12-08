//! A walk cut off from its target: hop after hop found no way on, the map's way ending far short (a platform's lever on a
//! floor no way here leads up to). Where no waypoint leads on, the ways tried (ledges that did not take the walker, spots
//! kept clear of) are forgotten and the ground looked at afresh.

use std::time::{Duration, Instant};

use crate::bridge::osi::flat_distance;
use crate::play::Player;

/// How many hops in a row with no way on, far short of the target, make it cut off from here.
const STRANDED: u32 = 3;

/// How long after the ways tried were forgotten for being cut off they are forgotten again.
const FORGET_EVERY: Duration = Duration::from_secs(30);

/// Forgets the ways tried when `name`'s walk is cut off and no waypoint leads on (ledges that did not take the walker, spots
/// kept clear of, may be all that shuts it in); whether they were forgotten now.
pub fn forget_when_cut_off(player: &mut Player, name: &str) -> bool {
    if !stranded(player, name) || player.travel.forgot.is_some_and(|t| t.elapsed() < FORGET_EVERY) {
        return false;
    }
    player.travel.forget_ways();
    player.travel.forgot = Some(Instant::now());
    player.travel.forgot_for = name.to_string();
    // (How long the host has been held about one spot: the same series of forgetting while it moves no farther.)
    let here = player.story.host().and_then(|host| player.bridge.position(host).ok().flatten());
    player.travel.forgets = match (player.travel.forgets, here) {
        ((n, Some(at)), Some(here)) if flat_distance(at, here) < HELD => (n + 1, Some(at)),
        (_, here) => (1, here),
    };
    true
}

/// How many times in a row the ways are forgotten, the host held about one spot, before it is taken to be trapped.
const TRAPPED_AFTER: u32 = 4;
/// How far the host may move in that time and still be held about one spot, in metres.
const HELD: f64 = 25.0;

/// Whether the host is trapped: the ways tried forgotten over and over, and it still stands about one spot.
pub fn trapped(player: &Player) -> bool {
    player.travel.forgets.0 >= TRAPPED_AFTER
}

/// Whether the walk for `name` is cut off from where the walker stands: hop after hop found no way on, the map's way
/// ending far short of the target (a platform's lever on a floor no way here leads up to).
pub fn stranded(player: &Player, name: &str) -> bool {
    player.travel.purpose == name && player.travel.stranded >= STRANDED
}

/// Whether the walk for `name` is cut off still after the ways tried were forgotten and the ground looked at afresh:
/// no more standing about makes a way of it.
pub fn still_cut_off(player: &Player, name: &str) -> bool {
    stranded(player, name) && player.travel.forgot_for == name && player.travel.forgot.is_some_and(|t| t.elapsed() < FORGET_EVERY)
}

/// Starts the count of the ways forgotten over again (a save was loaded to get out of the trap: what comes of that is counted
/// afresh).
pub fn reset_trapped(player: &mut Player) {
    player.travel.forgets = (0, None);
}
