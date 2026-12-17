//! A walk cut off from its target: hop after hop found no way on, the map's way ending far short (a platform's lever on a
//! floor no way here leads up to). Where no waypoint leads on, the ways tried (ledges that did not take the walker, spots
//! kept clear of) are forgotten and the ground looked at afresh. And where a gate fell between the host and the others, what opens it
//! may stand on their side: whoever is nearest goes to it.

use std::time::{Duration, Instant};

use crate::bridge::osi::{flat_distance, same};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::walkthrough::Objective;
use crate::play::{story, Player, Step};

/// How many hops in a row with no way on, far short of the target, make it cut off from here.
const STRANDED: u32 = 3;

/// How long after the ways tried were forgotten for being cut off they are forgotten again.
const FORGET_EVERY: Duration = Duration::from_secs(30);

/// Forgets the ways tried when `name`'s walk is cut off and no waypoint leads on (ledges that did not take the walker, spots
/// kept clear of, may be all that shuts it in); whether they were forgotten now.
fn forget_when_cut_off(player: &mut Player, name: &str) -> bool {
    if !stranded(player, name) || player.travel.forgot.is_some_and(|t| t.elapsed() < FORGET_EVERY) {
        return false;
    }
    player.travel.forget_ways();
    player.travel.forgot = Some(Instant::now());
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
fn trapped(player: &Player) -> bool {
    player.travel.forgets.0 >= TRAPPED_AFTER
}

/// Where the walk for `o` is cut off and no waypoint leads on, has the ways tried forgotten and the ground looked at afresh, not stood by
/// for minutes first; the step, where that has come to nothing over and over: an older save is taken up. (An objective that is not to
/// be left by the map had none of this: the party stood for four minutes in the Foundry's control centre, 2026-12-17.)
pub fn look_afresh(player: &mut Player, o: &Objective) -> Option<Step> {
    if o.level == story::interlude::INTERLUDE || !forget_when_cut_off(player, o.name) {
        return None;
    }
    log_info!(super::LOG, "{}: no way on from here, and no waypoint to go by: the ways tried are forgotten", o.name);
    player.travel.chart.let_all_go();
    // (A side matter no way leads to is left, and is no trap.)
    if o.optional || !trapped(player) {
        return None;
    }
    reset_trapped(player);
    Some(player.take_back_a_trap(o.name))
}

/// Whether the walk for `name` is cut off from where the walker stands: hop after hop found no way on, the map's way
/// ending far short of the target (a platform's lever on a floor no way here leads up to).
pub fn stranded(player: &Player, name: &str) -> bool {
    player.travel.purpose == name && player.travel.stranded >= STRANDED
}

/// Whether the walk for `name` is cut off still after the ways tried were forgotten and the ground looked at afresh:
/// no more standing about makes a way of it. (Looked at afresh for another objective a moment ago, it needs no second look: five side
/// matters no way led to had the party stand fifteen seconds for each, 2026-12-17.)
pub fn still_cut_off(player: &Player, name: &str) -> bool {
    stranded(player, name) && player.travel.forgot.is_some_and(|t| t.elapsed() < FORGET_EVERY)
}

/// Starts the count of the ways forgotten over again (a save was loaded to get out of the trap: what comes of that is counted
/// afresh).
fn reset_trapped(player: &mut Player) {
    player.travel.forgets = (0, None);
}

/// How near one of the party stands to something it uses, in metres.
const AT_HAND: f64 = 2.5;

/// Has whoever of the party stands nearest to `item` go up to it and use it, where that is another than the `host`: the step, and
/// whether it was used now. None where the host stands nearest itself (or the item is nowhere). The Counting House's gates fell between
/// the host and its three companions, the button that opens them in the guards' room on the three's side: it called them, they
/// jumped about before the gate, and so for ever (2026-12-16).
pub fn by_nearest(player: &mut Player, host: &str, item: &str, name: &str) -> Result<Option<(Step, bool)>, BridgeError> {
    let Some(at) = player.bridge.position(item)? else { return Ok(None) };
    let mut nearest: Option<(f64, String)> = None;
    for member in story::party(player)? {
        let Some(d) = player.bridge.position(&member)?.map(|p| super::distance3(p, at)) else { continue };
        if player.bridge.hitpoints(&member)?.is_some_and(|hp| hp > 0) && nearest.as_ref().is_none_or(|(least, _)| d < *least) {
            nearest = Some((d, member));
        }
    }
    let Some((d, member)) = nearest.filter(|(_, member)| !same(member, host)) else { return Ok(None) };
    if d <= AT_HAND {
        log_info!(super::LOG, "{name}: {member} uses {item}, the host cut off from it");
        player.bridge.use_item(&member, item, "bg3bot_use")?;
        return Ok(Some((Step::Acted(format!("{name}: a companion used it")), true)));
    }
    let Some(spot) = player.bridge.valid_position(at, AT_HAND, &member)? else { return Ok(None) };
    log_info!(super::LOG, "{name}: {member} goes to {item} ({d:.0} m), the host cut off from it");
    super::walk_to(player, &member, spot, "bg3bot_walk")?;
    Ok(Some((Step::Acted(format!("{name}: a companion goes to it")), false)))
}
