//! Party members moved at once: the engine, told to walk somebody where it has no way to (a door the map does not show, a
//! locked one, a barrier of the story's), puts the walker on the far side as if it had walked there, which no player can. The
//! host's own walk is judged as it goes ([`super::walking`]); here every member of the party is looked at, now and then, for a
//! move too long for a run in the time between two looks. Where one is found, it is told (with the doors that stand about the
//! line it moved along, open and locked), and the stretch is kept as one the engine walks nobody through: no walk is ordered
//! across it again ([`super::super::chart::barred`]).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::super::chart;
use super::{Recall, LEFT_BEHIND};
use serde_json::json;

use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::Player;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.travel");

/// How often the party is looked at.
const EVERY: Duration = Duration::from_millis(500);
/// The least a move is, in metres, to be judged.
const LEAST: f64 = 8.0;
/// The most a move is, in metres, to be a walk by the party's own order, whose hops are 20 m at most (past it, a journey
/// by the map, a camp or a scene: kept as walls, such moves cut lines of a hundred metres and more off the map).
pub(crate) const MOST: f64 = 40.0;
/// The longest time between two looks over which a move is still judged (over a longer one the party was loading, in a
/// scene or on its way by the map).
const LOOK_GAP: f64 = 3.0;
/// How fast a character may run, in metres a second at the game's normal clock (sprinting).
const RUN: f64 = 6.5;
/// How far from the line a move went along a door counts as standing about it, in metres.
const ABOUT: f64 = 4.0;

/// Unlinks every member of the party from every other, as before a long way down or over deep water: a linked member
/// follows the leader's jump from wherever it stands, and one chained to another linked again comes along with it.
pub(crate) fn scatter(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    for member in crate::play::story::party(player)? {
        if !same(&member, host) {
            player.bridge.call("DetachFromPartyGroup", &[json!(member)])?;
        }
    }
    Ok(())
}

/// Leaves `who` where it stands for a while, neither called back nor gone back for: one that cannot make a jump the
/// others made (calling it across, the engine would move it at once).
pub(crate) fn leave_behind(player: &mut Player, who: &str) {
    let now = Instant::now();
    let recall = Recall { called: now, since: now, walked: ([0.0; 3], now, 0.0), left: Some(now + LEFT_BEHIND * 5), fetched: None };
    player.travel.recalls.insert(who.to_string(), recall);
}

/// What the watch remembers: where each member was last seen, and when.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    /// each member's spot at the last look, and the time of it
    last: BTreeMap<String, (Pos, Instant)>,
    /// when the party was last looked at
    looked: Option<Instant>,
}

/// Whether a move of `jump` metres (height counted) in `seconds` of the bot's time, at the game's clock `speed`, is more than a run.
pub(crate) fn too_much_for_a_run(jump: f64, seconds: f64, speed: f64) -> bool {
    (LEAST..=MOST).contains(&jump) && jump > RUN * speed.max(1.0) * seconds + 3.0
}

/// Looks at where the party's members are, and tells of any that was moved at once since the last look.
pub(crate) fn watch(player: &mut Player) -> Result<(), BridgeError> {
    if player.travel.seen.looked.is_some_and(|t| t.elapsed() < EVERY) {
        return Ok(());
    }
    player.travel.seen.looked = Some(Instant::now());
    // (Not while the game is being saved, loaded, ridden through a shaft or timed anew: the positions then tell nothing.)
    let quiet = player.saved_at.is_some_and(|t| t.elapsed() < Duration::from_secs(8)) || super::riding(player) || chart::jumping(player) || player.reload;
    for member in crate::play::story::party(player)? {
        let Some(at) = player.bridge.position(&member)? else { continue };
        let now = Instant::now();
        let before = player.travel.seen.last.insert(member.clone(), (at, now));
        let Some((from, when)) = before else { continue };
        let seconds = now.duration_since(when).as_secs_f64();
        let jump = (flat_distance(at, from).powi(2) + (at[1] - from[1]).powi(2)).sqrt();
        let clock_changed = player.speed_changed.is_some_and(|t| t > when);
        // (Nor a move through a door that leads elsewhere: a player's character is brought so too.)
        if quiet || clock_changed || seconds > LOOK_GAP || !too_much_for_a_run(jump, seconds, player.speed) || chart::through_a_passage(player, from, at) {
            continue;
        }
        // (Nor a jump of one no fall hurts, down or across the astral plane's rocks: a companion's is seen as a move at
        // once, and the line of it taken for a wall afterwards.)
        if chart::floats(player, &member)? {
            continue;
        }
        let doors = chart::doors_along(player, from, at, ABOUT)?;
        log_warning!(
            LOG,
            "{member} was moved {jump:.0} m in {seconds:.1} s, which no run is (the engine moved it at once): from [{:.0}, {:.0}, {:.0}] to [{:.0}, {:.0}, {:.0}]; doors about the line: {}",
            from[0],
            from[1],
            from[2],
            at[0],
            at[1],
            at[2],
            if doors.is_empty() { "none the map lists".to_string() } else { doors.join(", ") }
        );
        // (No walk is ordered across the stretch again, by the host or by those it leads.)
        if !player.travel.walls.iter().any(|w| flat_distance(w[0], from) < 2.0 && flat_distance(w[1], at) < 2.0) {
            player.travel.walls.push([from, at]);
            player.travel.chart.forget_way();
        }
    }
    Ok(())
}

/// How much farther from the end of its walk than it has been a walker gets before it is taken to be led round, in metres.
const LED_ROUND: f64 = 5.0;

/// How near the end of its walk a walker has come.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Closing {
    /// the walk's end
    to: Pos,
    /// the least distance to it yet
    least: f64,
    /// where the walker stood then
    at: Pos,
}

/// Where a walker, now at `at`, was nearest the end of its walk, `to`, once it has gone [`LED_ROUND`] farther from it than that.
/// A walk is ordered along clear ground, straight: one that turns away from its end is led another way by the engine, round
/// something the map does not know of (a wall that slides, in the cellar of the Open Hand Temple: eight metres from a sack, the
/// host was led up a ladder out of the cellar, and walked a thousand metres back to it, time after time).
fn led_round(closing: &mut Option<Closing>, at: Pos, to: Pos) -> Option<Pos> {
    let away = flat_distance(at, to);
    match closing {
        Some(c) if flat_distance(c.to, to) < 0.1 && away >= c.least => (away > c.least + LED_ROUND).then_some(c.at),
        _ => {
            *closing = Some(Closing { to, least: away, at });
            None
        }
    }
}

/// Whether the host, `who`, now at `at`, was led away from the end of its walk, `to` (see [`led_round`]): it is stopped where it
/// stands, and no way is found across there for a while.
pub(super) fn turned_away(player: &mut Player, who: &str, at: Pos, to: Pos) -> Result<bool, BridgeError> {
    let Some(nearest) = led_round(&mut player.travel.closing, at, to) else { return Ok(false) };
    log_info!(LOG, "{who} was led away from the end of its walk, [{:.0}, {:.0}, {:.0}]: something bars the way there, and the walk is ended", to[0], to[1], to[2]);
    super::walk_to(player, who, at, "bg3bot_walk")?;
    let middle = [(nearest[0] + to[0]) / 2.0, (nearest[1] + to[1]) / 2.0, (nearest[2] + to[2]) / 2.0];
    for spot in [to, middle] {
        player.travel.chart.keep_off(spot);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walker_that_turns_away_from_its_end_is_led_round() {
        // (The cellar of the Open Hand Temple: to a sack behind the wall, and off to the ladder.)
        let (to, mut closing) = ([23.75, -7.6, -1006.75], None);
        assert_eq!(led_round(&mut closing, [18.2, -7.3, -1003.2], to), None);
        assert_eq!(led_round(&mut closing, [19.0, -7.3, -1003.6], to), None);
        assert_eq!(led_round(&mut closing, [15.5, -7.3, -1003.0], to), None, "a step aside");
        assert_eq!(led_round(&mut closing, [9.0, -7.3, -998.0], to), Some([19.0, -7.3, -1003.6]));
        assert_eq!(led_round(&mut closing, [9.0, -7.3, -998.0], [2.0, -7.3, -990.0]), None, "another walk");
    }

    #[test]
    fn a_run_is_no_leap_and_a_move_of_seventeen_metres_in_half_a_second_is() {
        assert!(!too_much_for_a_run(6.0, 0.5, 1.0), "short moves are not judged");
        assert!(!too_much_for_a_run(24.0, 2.0, 2.0), "a run at the quicker clock covers that");
        assert!(too_much_for_a_run(17.0, 0.5, 2.0), "seventeen metres in half a second, even at twice the clock");
        assert!(too_much_for_a_run(19.0, 1.0, 1.75), "the move seen by the Gauntlet's entrance, over a slow look");
        assert!(!too_much_for_a_run(400.0, 0.5, 1.0), "a journey by the map or a camp is no walk");
    }
}
