//! Taking a ladder, a climb or a door that leads elsewhere, once: used again while its climber is still on it, the game
//! takes it straight back the way it came, and a walker sent to and fro between two floors is stopped.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::doors::{closed, try_door};
use super::jumps::TAKEN_UP;
use super::ladders::GATES;
use super::{jumps, passages, take, LOG};
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::map::falls;
use crate::map::grid::Grid;
use crate::play::story::travel::{self, ladder};
use crate::play::Player;
use crate::{log_debug, log_info};

/// How long after a climb or gap without an item was ordered a walker that has not stirred from where it stood is taken to be on none.
const CLIMB_BEGINS: Duration = Duration::from_millis(1500);
/// How far a walker gets from where it was ordered, to have begun a climb or gap, in metres.
const NOT_STIRRED: f64 = 0.6;
/// How long a climb ordered is left to end before its ladder is used again.
const CLIMB_TIME: Duration = Duration::from_secs(5);
/// How many times one walker is ordered over one climb or gap without an item within [`CLIMBS_WITHIN`].
const GAP_ORDERS: usize = 2;
/// How many times one walker takes one ladder within [`CLIMBS_WITHIN`].
const CLIMBS_MOST: usize = 3;
/// How long a ladder taken counts against [`CLIMBS_MOST`].
const CLIMBS_WITHIN: Duration = Duration::from_secs(150);

/// How long a ladder with no way on from its end is left out of the ways, beyond what one is left out for anyway.
const NO_WAY_ON: Duration = Duration::from_secs(25 * 60);

/// The longest a jump the game has taken up is left to end, in the bot's time (one of sixteen metres took 1.1 s).
const ALOFT_MOST: Duration = Duration::from_secs(4);

/// Whether one told to jump `age` ago is over the gap still: the game has said nothing of the jump's end (`word`: whether it refused it), nor passed the
/// order over (`unheard`).
fn aloft(age: Duration, word: Option<bool>, unheard: bool) -> bool {
    age < ALOFT_MOST && word.is_none() && !unheard
}

/// Whether `who` is in the middle of a jump it was told to make: no other order is given it till it lands. (An order to walk takes one out of the air, back
/// to where it jumped from. Called back to the party half a second after each jump, Gale and Lae'zel jumped nine and six times over one gap of the astral
/// prism and never came down on its far side, the host alone beyond it, 2026-12-23: "the jumping is buggy", "i dont want party to split".)
pub(crate) fn mid_jump(player: &Player, who: &str) -> bool {
    let Some(last) = player.travel.chart.ordered.get(guid(who)) else { return false };
    let word = player.state.outcome(who, last.seq, |spell| spell == "Projectile_Jump");
    aloft(last.at.elapsed(), word, player.state.unanswered(who, last.seq, last.at, TAKEN_UP))
}

/// Whether `who` stands where it was last ordered over a climb or gap without an item, and climbs nothing: the order was not taken up.
fn not_begun(player: &mut Player, who: &str) -> Result<bool, BridgeError> {
    let Some(from) = player.travel.chart.climbed_from.get(guid(who)).copied() else { return Ok(false) };
    let Some(at) = player.bridge.position(who)? else { return Ok(false) };
    Ok(flat_distance(from, at) < NOT_STIRRED && (from[1] - at[1]).abs() < NOT_STIRRED && !player.bridge.has_status(who, ladder::CLIMBING)?)
}

/// Ends the wait on the climbs without an item `who` was ordered over of late, its walk stalled: the walker is not on its way over
/// (a way found the next moment led it off the other way), and the next step orders it again at once (the host stood four seconds
/// before the defiled temple's doorway, the climb taken as under way, 2026-12-18). The orders still count against [`GAP_ORDERS`].
pub(crate) fn stalled(player: &mut Player, who: &str) {
    let Some(long_ago) = Instant::now().checked_sub(CLIMB_TIME) else { return };
    for (w, _, at) in player.travel.chart.climbs.iter_mut().filter(|(w, _, at)| same(w, who) && at.elapsed() < CLIMB_TIME) {
        log_debug!(LOG, "{w}'s climb ordered {:.1} s ago is not under way: its walk stalled", at.elapsed().as_secs_f64());
        *at = long_ago;
    }
}

/// Takes `who` over a link as [`take`] does, but a ladder (or a door that leads elsewhere) only once a climb: used again while
/// the climber is still on it, the game takes it straight back the way it came, up and down for as long as the
/// order is repeated. So a climb ordered is left [`CLIMB_TIME`] to end (true: under way), and a walker that has
/// taken one ladder [`CLIMBS_MOST`] times within [`CLIMBS_WITHIN`] is going back and forth between two things on
/// two floors: the ladder is not taken again for now (false: no way on, and what was walked to is left).
pub(crate) fn climb(player: &mut Player, who: &str, ladder: &str, far: Pos, name: &str) -> Result<bool, BridgeError> {
    // (A door the grid has no ground under is opened, or struck where jammed, before it is walked through.)
    if GATES.iter().any(|g| g.1 == ladder) {
        if let Some(at) = player.travel.chart.fixtures.doors.iter().find(|(door, _)| door == ladder).map(|(_, at)| *at) {
            if closed(player, ladder)? {
                return try_door(player, who, ladder, at, name);
            }
        }
        return take(player, who, ladder, far);
    }
    if let Some(waiting) = passages::unlock(player, who, ladder, name)? {
        return Ok(waiting);
    }
    if ladder.is_empty() {
        // (A climb or a gap crossed on the game's own path: an order the engine does not carry out (no path over it after all) was
        // repeated every step for a minute, the party stood by it. Ordered once in a while, and only so often.)
        let key = format!("{:.0},{:.0}", far[0], far[2]);
        let climbs = &mut player.travel.chart.climbs;
        climbs.retain(|(_, _, at)| at.elapsed() < CLIMBS_WITHIN);
        let mine: Vec<Instant> = climbs.iter().filter(|(w, l, _)| same(w, who) && *l == key).map(|(_, _, at)| *at).collect();
        if let Some(ordered) = mine.last().filter(|at| at.elapsed() < CLIMB_TIME) {
            // (An order the walker stands where it was given for, a moment on, is none under way: the engine has no path over it. It was waited
            // five seconds for, twice, on the Knights of the Shield's secret wall, 2026-12-21.)
            if ordered.elapsed() < CLIMB_BEGINS || !not_begun(player, who)? {
                return Ok(true);
            }
            log_debug!(LOG, "{who}'s climb ordered {:.1} s ago did not begin: the walker stands where it was ordered", ordered.elapsed().as_secs_f64());
        }
        if mine.len() >= GAP_ORDERS {
            log_info!(LOG, "{name}: {who} was ordered over to [{key}] {} times of late and is no further: not again for now", mine.len());
            player.travel.chart.tired.insert(key, Instant::now());
            // (The way found is dropped, with the climb in it: the next is found without.)
            player.travel.chart.way = None;
            return Ok(false);
        }
        log_info!(LOG, "{name}: {who} takes the climb to [{key}]");
        if let Some(at) = player.bridge.position(who)? {
            player.travel.chart.climbed_from.insert(guid(who).to_string(), at);
        }
        player.travel.chart.climbs.push((who.to_string(), key, Instant::now()));
        return take(player, who, ladder, far);
    }
    // (An errand by the way takes nobody straight back over the ladder it has just taken.)
    if ladder::turned_back(player, who, ladder, name) {
        log_info!(LOG, "{name}: not back over the {ladder} {who} has just taken: left for now");
        return Ok(false);
    }
    if ladder::led_back(player, who, ladder)? {
        log_info!(LOG, "{name}: {who} was up the {ladder} and is at its foot again, led back by the game: no way on from its end, left out of the ways for half an hour");
        player.travel.ladders.remove(guid(who));
        let chart = &mut player.travel.chart;
        // (Noted ahead of time: a ladder so noted is left out for `passages::LADDER_TIRED` after it.)
        chart.tired.insert(ladder.to_string(), Instant::now() + NO_WAY_ON);
        chart.way = None;
        return Ok(false);
    }
    // (A climb the game took up for nothing is ordered again, and was none. One it takes up never is no way for the host now:
    // the party stood by the Selûnite outpost's fishnet for five seconds at a time, for each of the baskets above it.)
    let nothing = ladder::came_to_nothing(player, who, ladder)?;
    if nothing.is_some_and(|times| times >= ladder::AGAIN_MOST) && player.story.host.as_deref().is_some_and(|host| same(host, who)) {
        let foot = player.travel.ladders.remove(guid(who)).map(|climb| climb.foot);
        if foot.is_some_and(|foot| flat_distance(foot, far) < ladder::WALKED_OFF) {
            log_info!(LOG, "{name}: the game took up no climb of the {ladder} for {who} however often it was ordered: left out of the ways for now");
            player.travel.chart.tired.insert(ladder.to_string(), Instant::now());
            player.travel.chart.way = None;
            return Ok(false);
        }
    }
    if nothing.is_some_and(|times| times < ladder::AGAIN_MOST) {
        log_info!(LOG, "{name}: the game took up no climb of the {ladder} for {who}: ordered again");
        ladder::again(player, who);
        let climbs = &mut player.travel.chart.climbs;
        if let Some(last) = climbs.iter().rposition(|(w, l, _)| same(w, who) && l == ladder) {
            climbs.remove(last);
        }
    }
    let climbs = &mut player.travel.chart.climbs;
    climbs.retain(|(_, _, at)| at.elapsed() < CLIMBS_WITHIN);
    let mine: Vec<Instant> = climbs.iter().filter(|(w, l, _)| same(w, who) && l == ladder).map(|(_, _, at)| *at).collect();
    if mine.last().is_some_and(|at| at.elapsed() < CLIMB_TIME) {
        return Ok(true);
    }
    // (Only where it was the last thing the walker took: back by another door at the foot of one it went through a minute
    // before, the host took the way out of the grove's inner room for one that led nowhere, and stood shut in.)
    let last_taken = climbs.iter().filter(|(w, _, _)| same(w, who)).max_by_key(|(_, _, at)| *at).is_some_and(|(_, l, _)| l == ladder);
    let nowhere = match mine.last().filter(|_| last_taken) {
        Some(used) => passages::did_nothing(player, who, ladder, *used)?,
        None => false,
    };
    if nowhere {
        log_info!(LOG, "{name}: {ladder} leads {who} nowhere (too small for it, perhaps): not taken again");
        return Ok(false);
    }
    if mine.len() >= CLIMBS_MOST {
        log_info!(LOG, "{name}: {who} has taken the {ladder} {} times of late: not again for now (no going up and down it)", mine.len());
        // (One sent up and down so climbs on of itself, by the orders the game still holds: cut off. A companion led stood
        // at a ladder's head for seven minutes, climbing, and the party waited for it.)
        ladder::cut_a_looping_climb(player, who)?;
        return Ok(false);
    }
    // (Nor is one taken while another of the party is on a ladder: the game drops the order, and the rest follow in turn.)
    if ladder::taken(player, who)? {
        return Ok(true);
    }
    player.travel.chart.climbs.push((who.to_string(), ladder.to_string(), Instant::now()));
    passages::by_itself(player, who, ladder, far)?;
    let foot = player.bridge.position(who)?.unwrap_or_default();
    ladder::note(player, who, ladder, foot, far[1], name);
    if player.story.host().is_some_and(|host| same(host, who)) {
        player.arrival.order(foot, far, Instant::now());
    }
    take(player, who, ladder, far)
}

/// How far apart the ground under a jump's line is asked about, in metres; how many such spots in a row with none make the jump one
/// over a chasm.
const CHASM: (f64, usize) = (0.5, 3);

/// Whether a jump of `who` from `from` to `to` goes over a chasm: a stretch of its line under which the game has no ground to stand
/// on at any height, so that who comes up short there is dead on the spot, as in deep water. Those linked to a leader jump after it
/// of themselves, from wherever they stand, and come up short: Lae'zel went into the bog's deep water so twice within ten minutes,
/// a third of a second after Wyll had jumped its 4.3 m and before the bot had told her anything (2026-12-18). So such a jump is made
/// as one over deep water is: the others unlinked first, then led to its lip and over one at a time.
pub(super) fn over_a_chasm(player: &Player, who: &str, from: Pos, to: Pos) -> Result<bool, BridgeError> {
    let length = flat_distance(from, to);
    let spots = (length / CHASM.0).floor() as usize;
    if spots <= CHASM.1 {
        return Ok(false);
    }
    let asks: Vec<Value> = (1..spots)
        .map(|i| {
            let along = i as f64 * CHASM.0 / length;
            json!({ "query": "FindValidPosition", "args": [from[0] + (to[0] - from[0]) * along, from[1], from[2] + (to[2] - from[2]) * along, CHASM.0 * 0.8, who, 0, null, null, null] })
        })
        .collect();
    let ground: Vec<bool> = player.bridge.batch(&asks)?.iter().map(|a| a.get("ok").and_then(Value::as_bool) == Some(true) && a.get("args").is_some_and(Value::is_array)).collect();
    Ok(falls::bare_stretch(&ground) >= CHASM.1)
}

impl super::Chart {
    /// Forgets the ladders climbed of late (a fight won: its climbs up and down were no loop of an errand's).
    pub(crate) fn forget_climbs(&mut self) {
        self.climbs.clear();
    }
}

/// The jump of one led, from where it stands: ordered when the landing is within what it jumps (the game refuses a jump from
/// farther: three followers stood a metre and more behind the lip of a 4 m gap, a metre short of their 4.5 m, were told to jump
/// three times each, and were sent 500 m round while the host waited across, 2026-12-19), else it is led to the `lip` first.
pub(super) fn jump_led(player: &mut Player, grid: &Grid, who: &str, from: Pos, landing: Pos, lip: Option<Pos>) -> Result<Option<bool>, BridgeError> {
    let reach = jumps::leap(player, who)?;
    let drop = from[1] - landing[1];
    let allowed = if drop > 1.0 && jumps::floats(player, who)? { falls::reach_down(reach, drop) } else { reach };
    let apart = flat_distance(from, landing);
    if let Some(lip) = lip.filter(|lip| apart > allowed && flat_distance(*lip, landing) + LIP_GAIN < apart) {
        log_debug!(LOG, "{who} stands {apart:.1} m from the landing, and jumps {allowed:.1}: led to the lip first");
        return travel::walk_to(player, who, lip, "bg3bot_walk").map(Some);
    }
    if jumps::jump(player, grid, who, landing)?.is_some() {
        return Ok(Some(true));
    }
    // (Every free spot too far from where it stands: from the lip itself more are in reach.)
    let nearer = lip.filter(|lip| flat_distance(*lip, from) > LIP_GAIN * 2.0 && flat_distance(*lip, landing) + LIP_GAIN < apart && !jumps::awaits_a_boost(player, who));
    match nearer {
        Some(lip) => travel::walk_to(player, who, lip, "bg3bot_walk").map(Some),
        None => Ok(Some(false)),
    }
}

/// How much nearer the landing the lip of a jump must be than where the follower stands for it to be led there, in metres.
const LIP_GAIN: f64 = 0.2;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jumper_is_let_be_till_it_lands() {
        let soon = Duration::from_millis(500);
        assert!(aloft(soon, None, false), "in the air");
        assert!(!aloft(soon, Some(false), false), "landed");
        assert!(!aloft(soon, Some(true), false), "refused");
        assert!(!aloft(soon, None, true), "the order passed over");
        assert!(!aloft(Duration::from_secs(5), None, false), "nothing is waited for for good");
    }
}
