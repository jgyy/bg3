//! The pool of Raphael's boudoir: its spouts make whole whoever stands in the water as one is used, as a night's rest does
//! (Act3b_LOW_HouseOfHope_Gen.txt, "Restoration Pond"). The whole party goes in before.

use std::time::{Duration, Instant};

use super::super::walkthrough::allies::hope::{OTHER_SPOUT, SPOUT};
use super::super::walkthrough::Objective;
use super::super::LOG;
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{Player, Step};

/// The middle of the water (of the trigger that tells who bathes).
const WATER: Pos = [-6481.5, 8.0, 2974.3];
/// How near its middle one stands in the water, in metres.
const IN: f64 = 2.5;
/// Where the bathers stand about its middle, in metres to the east and to the north.
const PLACES: [(f64, f64); 4] = [(1.2, 0.0), (-1.2, 0.0), (0.0, -1.2), (0.0, 1.2)];
/// From how near its middle the party is sent in, in metres.
const BY_IT: f64 = 14.0;
/// How long the bathers are waited for before each use of the spout, how often one that is not in the water is sent there, and how long a use is given to work.
const WAITS: (Duration, Duration, Duration) = (Duration::from_secs(15), Duration::from_secs(3), Duration::from_secs(3));
/// How many times the spout is used at most.
const USES: u32 = 4;

/// A bath under way: for which objective, and how far it is.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bath {
    /// the objective
    name: &'static str,
    /// how many had been made whole before it, of those the events told of
    seen: usize,
    /// since when the bathers are waited for
    since: Instant,
    /// when they were last sent in
    sent: Option<Instant>,
    /// how many times the spout was used, and when last
    uses: (u32, Option<Instant>),
}

/// Has the whole party of `who` bathe, if `item` is one of the pool's spouts and the party is by it: everybody into the water, the spout used by the host, and again until each of them is whole. The step;
/// None while the pool is still to be walked to. (Karlach bathed alone, the other three beside the pool; the next time the party was led off to a body while it was waited for, and Shadowheart alone
/// was made whole: Gale went before Raphael without a slot, 2026-12-26.)
pub(in crate::play::story) fn bathe(player: &mut Player, who: &str, o: &Objective, item: &str) -> Result<Option<Step>, BridgeError> {
    let spout = item == SPOUT || item == OTHER_SPOUT;
    if !spout || player.bridge.position(who)?.is_none_or(|at| flat_distance(at, WATER) > BY_IT) {
        return Ok(None);
    }
    let whole = player.state.whole.len();
    let bath = player.story.shot.bath.filter(|b| b.name == o.name && b.seen <= whole);
    let mut bath = bath.unwrap_or(Bath { name: o.name, seen: whole, since: Instant::now(), sent: None, uses: (0, None) });
    let members = super::super::party(player)?;
    let bathed = player.state.whole.get(bath.seen..).unwrap_or_default();
    let mut owed = Vec::new();
    for member in &members {
        // (The story makes the player's own whole, and none who only goes along: Hope was waited for through four uses.)
        if !bathed.iter().any(|b| same(b, member)) && player.bridge.is("IsPlayer", member)? {
            owed.push(member.clone());
        }
    }
    if owed.is_empty() || bath.uses.0 >= USES && bath.uses.1.is_none_or(|at| at.elapsed() > WAITS.2) {
        log_info!(LOG, "{}: {} of {} are whole after {} uses of the spout", o.name, members.len() - owed.len(), members.len(), bath.uses.0);
        player.story.shot.bath = None;
        player.story.give_up(o.name);
        return Ok(Some(Step::Acted("the party has bathed".into())));
    }
    if bath.uses.1.is_some_and(|at| at.elapsed() < WAITS.2) {
        return Ok(Some(Step::Waited("the pool does its work".into())));
    }
    let mut dry = Vec::new();
    for member in owed {
        if player.bridge.position(&member)?.is_some_and(|at| flat_distance(at, WATER) > IN) {
            dry.push(member);
        }
    }
    if dry.is_empty() || bath.since.elapsed() > WAITS.0 {
        log_info!(LOG, "{}: {who} uses {item}, {} of the party in the water", o.name, members.len() - dry.len());
        player.bridge.use_item(who, item, "bg3bot_bath")?;
        (bath.uses, bath.since, bath.sent) = ((bath.uses.0 + 1, Some(Instant::now())), Instant::now(), None);
    } else if bath.sent.is_none_or(|at| at.elapsed() > WAITS.1) {
        for (member, (east, north)) in dry.iter().zip(PLACES.into_iter().cycle()) {
            let place = [WATER[0] + east, WATER[1], WATER[2] + north];
            let place = player.bridge.valid_position(place, 1.0, member)?.unwrap_or(place);
            player.bridge.move_to(member, place, "Run", "bg3bot_water")?;
        }
        log_info!(LOG, "{}: {} of the party go into the water", o.name, dry.len());
        bath.sent = Some(Instant::now());
    }
    player.story.last_order = Some(Instant::now());
    player.story.shot.bath = Some(bath);
    Ok(Some(Step::Waited("the party bathes".into())))
}
