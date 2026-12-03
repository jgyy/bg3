//! Walking the party across a level: in hops, together, and clear of chasms.
//!
//! A far target is approached one hop at a time (at most [`HOP`] metres): a single far order makes the engine put the
//! character there at once, alone, and the party should meet what is on the way. Each hop's end is a spot where the
//! character can stand (`FindValidPosition`), nearer the target, and not deep below both ends of the walk: that is
//! the floor of a chasm, and a fall into one kills. When the straight line has no such spot (a chasm or a cliff in
//! the way), turns off it are tried, then shorter hops. A chasm a party member fell into (`EnteredChasm`) is
//! remembered, and no hop ends near it again. The companions walk along to spots around the host's.

use std::time::{Duration, Instant};

use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::Player;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.travel");

/// How far one walking order goes.
pub const HOP: f64 = 30.0;
/// Turns off the straight line tried for a hop, in degrees, best first (around a chasm or a cliff).
const TURNS: [f64; 7] = [0.0, 30.0, -30.0, 60.0, -60.0, 80.0, -80.0];
/// How far below both ends of a walk a spot may be: deeper is the floor of a chasm.
const DROP: f64 = 6.0;
/// How far from a chasm a party member fell into no hop may end.
const CHASM_BERTH: f64 = 12.0;
/// How near a target must be for the engine's own path to it to be used when no hop is found.
const NEAR_ENOUGH: f64 = 150.0;
/// How far a companion may be from the host before being called back.
const STRAY: f64 = 25.0;
/// How long the host may stand still while walking to a target before it is moved next to it.
pub const STUCK: Duration = Duration::from_secs(180);

/// What the walking remembers.
#[derive(Debug, Clone, Default)]
pub struct Travel {
    /// where party members fell into a chasm (kept across loads: the chasms stay where they are)
    pub chasms: Vec<Pos>,
    /// where the host was last seen moving, and when
    pub last_move: Option<(Pos, Instant)>,
}

impl Travel {
    /// Notes a chasm a character fell into at `at`.
    pub fn fell(&mut self, at: Pos) {
        if !self.chasms.iter().any(|c| flat_distance(*c, at) < 2.0) {
            log_info!(LOG, "a chasm at {at:?}: hops keep clear of it");
            self.chasms.push(at);
        }
    }

    /// Whether `p` is near a known chasm.
    fn near_chasm(&self, p: Pos) -> bool {
        self.chasms.iter().any(|c| flat_distance(*c, p) < CHASM_BERTH)
    }
}

/// A spot to walk to on the way from `from` to `to`: where `who` can stand, nearer the target, not down a chasm;
/// None when there is none around.
fn next_spot(player: &Player, who: &str, from: Pos, to: Pos) -> Result<Option<Pos>, BridgeError> {
    let d = flat_distance(from, to);
    let floor = from[1].min(to[1]) - DROP;
    let safe = |p: &Pos| p[1] >= floor && !player.travel.near_chasm(*p);
    if d <= HOP {
        if let Some(p) = player.bridge.valid_position(to, 4.0, who)?.filter(safe) {
            return Ok(Some(p));
        }
    }
    let heading = (to[2] - from[2]).atan2(to[0] - from[0]);
    for length in [HOP, HOP / 2.0, HOP / 4.0] {
        let length = length.min(d);
        for turn in TURNS {
            let a = heading + turn.to_radians();
            let guess = [from[0] + length * a.cos(), from[1] + (to[1] - from[1]) * length / d.max(1.0), from[2] + length * a.sin()];
            let Some(p) = player.bridge.valid_position(guess, 5.0, who)? else { continue };
            if safe(&p) && flat_distance(p, to) < d - 1.0 {
                return Ok(Some(p));
            }
        }
    }
    Ok(None)
}

/// Walks `who` one hop towards `target`, the companions along; whether a hop was found.
pub fn hop(player: &mut Player, who: &str, target: &str, name: &str) -> Result<bool, BridgeError> {
    let (Some(from), Some(to)) = (player.bridge.position(who)?, player.bridge.position(target)?) else { return Ok(false) };
    let d = flat_distance(from, to);
    let Some(at) = next_spot(player, who, from, to)? else {
        if d < NEAR_ENOUGH {
            // No spot found on the way: the engine's own path to the target (it walks around what is in the way).
            log_info!(LOG, "{name}: no spot on the way: walking straight to {target} ({d:.0} m to go)");
            return player.bridge.move_to_object(who, target, "Run", "bg3bot_walk");
        }
        log_info!(LOG, "{name}: no safe spot towards {target} ({d:.0} m to go)");
        return Ok(false);
    };
    log_info!(LOG, "{name}: walking towards {target} ({d:.0} m to go)");
    player.bridge.move_to(who, at, "Run", "bg3bot_walk")?;
    let floor = at[1] - DROP;
    let mut slot = 0.0;
    for member in super::party(player)? {
        if same(&member, who) || player.bridge.is("IsInCombat", &member)? {
            continue;
        }
        slot += 1.0;
        let around = [at[0] + 1.8 * (slot * 2.1_f64).cos(), at[1], at[2] + 1.8 * (slot * 2.1_f64).sin()];
        let spot = player.bridge.valid_position(around, 4.0, &member)?.filter(|p| p[1] >= floor && !player.travel.near_chasm(*p)).unwrap_or(at);
        player.bridge.move_to(&member, spot, "Run", "bg3bot_follow")?;
    }
    Ok(true)
}

/// Whether the host stood still for longer than [`STUCK`] (and notes where it is now).
pub fn stuck(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let Some(pos) = player.bridge.position(host)? else { return Ok(false) };
    match player.travel.last_move {
        Some((p, t)) if flat_distance(p, pos) < 1.0 => Ok(t.elapsed() > STUCK),
        _ => {
            player.travel.last_move = Some((pos, Instant::now()));
            Ok(false)
        }
    }
}

/// Calls back companions that strayed (a recruited companion stays where they were met until told to come along);
/// whether any was called.
pub fn regroup(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let mut called = false;
    for member in super::party(player)? {
        if same(&member, host) || player.bridge.is("IsInCombat", &member)? {
            continue;
        }
        if player.bridge.distance(&member, host)?.is_some_and(|d| d > STRAY) {
            log_info!(LOG, "calling {member} back to the party");
            player.bridge.move_to_object(&member, host, "Run", "bg3bot_regroup")?;
            called = true;
        }
    }
    Ok(called)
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
}
