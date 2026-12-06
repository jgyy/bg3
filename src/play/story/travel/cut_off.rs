//! A walk cut off from its target: hop after hop found no way on, the map's way ending far short (a platform's lever on a
//! floor no way here leads up to). Where no waypoint leads on, the ways tried (ledges that did not take the walker, spots
//! kept clear of) are forgotten and the ground looked at afresh.

use std::time::{Duration, Instant};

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
    true
}

/// Whether the walk for `name` is cut off from where the walker stands: hop after hop found no way on, the map's way
/// ending far short of the target (a platform's lever on a floor no way here leads up to).
pub fn stranded(player: &Player, name: &str) -> bool {
    player.travel.purpose == name && player.travel.stranded >= STRANDED
}
