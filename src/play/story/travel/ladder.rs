//! Climbing: a ladder under way is left to end before anything else is ordered, one somebody else of the party is on is
//! waited for, and one the engine goes on with, up and down for ever, is cut off.
//!
//! What is under way is what the game says: it gives a climber the status `CLIMBING` from the first rung to the last
//! (`UseStarted` to `UseFinished`, a second and a half for eight metres at the bot's speed), and those who follow the host
//! take a ladder one after another, by themselves, once the host has walked on from its end. The bot used to guess a
//! climb from where the climber stood, and gave any ladder twelve seconds: an order the game dropped (the ladder was
//! taken, a companion coming down it) stood the host at its foot for all twelve, a climb in its last half metre was cut
//! off for a stalled walk, and a host that stopped at a ladder's head to wait for the others waited for good, then
//! went back down for them (the user, 2026-12-15: the ladder trouble happens over and over).

use std::time::{Duration, Instant};

use serde_json::json;

use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::story::party;
use crate::play::Player;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.travel");

/// How long a climb is given to end, at the longest.
const LADDER_BUSY: Duration = Duration::from_secs(12);
/// How near the height a ladder leads to the climber is at its end, in metres.
const OFF_LADDER: f64 = 0.4;
/// How far a climber has stepped from where it took the ladder up once it is off it, in metres.
const STEPPED_OFF: f64 = 0.8;
/// How far from where it took the ladder up a climber is off it whatever its height, in metres (a ladder goes up, not
/// across; a stair that leads elsewhere sets its user down far off).
pub(crate) const WALKED_OFF: f64 = 8.0;
/// The status the engine gives a character while it climbs.
pub(crate) const CLIMBING: &str = "CLIMBING";
/// How long a climb ordered is given to begin, at the game's own speed (its climber walks up to the first rung): one not
/// begun by then the game did not take up.
const BEGINS_IN: Duration = Duration::from_secs(3);
/// The least of that, however fast the game runs.
const BEGINS_LEAST: Duration = Duration::from_millis(1200);
/// How many times in a row a climb the game did not take up is ordered again at once, without counting as a climb.
pub(crate) const AGAIN_MOST: u32 = 2;
/// How near the end of a ladder it has just climbed the host does not stop for those who follow, in metres across: they
/// come after it once it walks on, and stand at the other end while it stands at this one.
const ROOM: f64 = 4.0;
/// How far from that end's height the host stands at it still, in metres.
const ROOM_HEIGHT: f64 = 1.5;
/// How long after a climb its end is kept clear so.
const ROOM_FOR: Duration = Duration::from_secs(20);
/// How long a ladder just taken is not taken back for an errand by the way.
const TURN_BACK: Duration = Duration::from_secs(40);
/// The errands by the way: what the host does between two steps of what it is out for.
const ERRANDS: [&str; 6] = ["loot", "forage", "pick up", "disarm", "a body has something to tell", "somebody has something to say"];

/// A climb ordered.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Climb {
    /// where the climber stood as it was ordered
    pub(crate) foot: Pos,
    /// the height the ladder leads to
    pub(crate) far: f64,
    /// when it was ordered
    pub(crate) since: Instant,
    /// the ladder (or the door that leads elsewhere)
    pub(crate) ladder: String,
    /// what it was climbed for (a walk's name)
    pub(crate) name: String,
    /// how many times in a row before it the game took the order up for nothing
    pub(crate) again: u32,
    /// whether its climber has been seen at the ladder's end
    pub(crate) reached: bool,
    /// the height its climber was last seen at
    pub(crate) height: f64,
    /// whether its climber was told since to use or open something, which the game walks it to on a way of its own
    pub(crate) called: bool,
}

/// How long a climb ordered is given to begin with the game running `speed` times as fast as its own clock.
fn begins(speed: f64) -> Duration {
    BEGINS_IN.div_f64(speed.max(1.0)).max(BEGINS_LEAST)
}

/// Whether a climber standing at `at`, `since` after it was ordered up at `foot` a ladder that leads to the height `far`,
/// is on it still: the game says it `climbs`, or the climb is yet to begin (within `begins` of the order, and not at the
/// ladder's end already). One that has walked [`WALKED_OFF`] from it is off it, as is one ordered longer ago than any
/// climb takes ([`LADDER_BUSY`]: the engine may go on with a ladder for ever).
pub(super) fn on_the_ladder(at: Pos, foot: Pos, far: f64, since: Duration, climbs: bool, begins: Duration) -> bool {
    let across = flat_distance(at, foot);
    let at_its_end = (at[1] - far).abs() <= OFF_LADDER && across >= STEPPED_OFF;
    since < LADDER_BUSY && across < WALKED_OFF && (climbs || (since < begins && !at_its_end))
}

/// Whether `who`, standing at `at`, is on a ladder and has not finished climbing: nothing else is ordered of it meanwhile (an
/// order takes a climber off its ladder half way). One that follows the host up it of itself was ordered up by nobody, and the
/// game's word alone tells: ordered up the ladder it was on, a follower came to its head, went down it and up again at each passing,
/// and the party waited ten seconds for it.
pub(crate) fn on_one(player: &Player, who: &str, at: Pos) -> Result<bool, BridgeError> {
    let climbs = player.bridge.has_status(who, CLIMBING)?;
    let Some(climb) = player.travel.ladders.get(guid(who)).filter(|c| c.since.elapsed() < LADDER_BUSY) else { return Ok(climbs) };
    Ok(on_the_ladder(at, climb.foot, climb.far, climb.since.elapsed(), climbs, begins(player.speed)))
}

/// Whether `who`, standing at `at`, is on a ladder (see [`on_one`]); notes as well whether it has got to the end of the one it
/// climbed last (see [`led_back`]).
pub(crate) fn climbing(player: &mut Player, who: &str, at: Pos) -> Result<bool, BridgeError> {
    if let Some(climb) = player.travel.ladders.get_mut(guid(who)).filter(|c| !c.reached) {
        climb.reached = (at[1] - climb.far).abs() <= OFF_LADDER && (climb.foot[1] - climb.far).abs() > 2.0 * OFF_LADDER;
    }
    on_one(player, who, at)
}

/// Whether `who`, standing at `at`, has climbed the ladder it was last ordered up and come off it at another height than the map has its end at: told once a climb, and
/// the way on is then found afresh from there. (The roots up to the monastery's roof let it out two metres above where the map has it. The climb was taken for one not
/// done, the order given again once the other three were up as well, and it took Karlach down to the foot alone, 2026-12-25.)
pub(crate) fn came_out_elsewhere(player: &mut Player, who: &str, at: Pos) -> Result<bool, BridgeError> {
    let begins = begins(player.speed);
    let Some(climb) = player.travel.ladders.get(guid(who)).filter(|c| !c.reached && c.since.elapsed() > begins && c.since.elapsed() < LED_BACK) else { return Ok(false) };
    if !past_its_end(at[1], climb.foot[1], climb.far) || player.bridge.has_status(who, CLIMBING)? {
        return Ok(false);
    }
    log_info!(LOG, "{who} came off the {} at a height of {:.1}, not {:.1}: the way on is found afresh from there", climb.ladder, at[1], climb.far);
    if let Some(climb) = player.travel.ladders.get_mut(guid(who)) {
        (climb.reached, climb.far) = (true, at[1]);
    }
    Ok(true)
}

/// Whether the height `at` lies off the end `far` of a ladder begun at the height `foot`, but far nearer to it than to the foot.
fn past_its_end(at: f64, foot: f64, far: f64) -> bool {
    let off = (at - far).abs();
    off > OFF_LADDER && 3.0 * off <= (at - foot).abs()
}

/// Whether the climb last ordered of `who`, up `ladder`, came to nothing: the game took the order and dropped it (the
/// ladder was taken by one coming the other way, or its climber was held up), and `who` stands where it stood: how many
/// times in a row it had been ordered again before. Such an order is given again at once, [`AGAIN_MOST`] times, and is no
/// climb counted against going up and down. (Not one whose climber was seen at the ladder's end: see [`led_back`].)
pub(crate) fn came_to_nothing(player: &Player, who: &str, ladder: &str) -> Result<Option<u32>, BridgeError> {
    let Some(climb) = player.travel.ladders.get(guid(who)).filter(|c| c.ladder == ladder && !c.reached && c.since.elapsed() < LADDER_BUSY) else { return Ok(None) };
    if climb.since.elapsed() < begins(player.speed) || player.bridge.has_status(who, CLIMBING)? {
        return Ok(None);
    }
    let stands = player.bridge.position(who)?.is_some_and(|at| (at[1] - climb.far).abs() > OFF_LADDER && (at[1] - climb.foot[1]).abs() <= OFF_LADDER);
    Ok(stands.then_some(climb.again))
}

/// How long after a climb its climber, back at the foot, was led back down it by the engine.
const LED_BACK: Duration = Duration::from_secs(45);

/// Whether `who` climbed `ladder`, was seen at its end, and stands at its foot again, which nobody ordered: the engine has no path
/// from the ladder's end to what it was sent on to there, and walked it back down to look for another. The way over the ladder is
/// none then. (The Elfsong's roof, 2026-12-16: five climbs in a minute for the mugs up there, each taken for an order the game had
/// dropped and given again, uncounted.)
pub(crate) fn led_back(player: &Player, who: &str, ladder: &str) -> Result<bool, BridgeError> {
    let Some(climb) = player.travel.ladders.get(guid(who)).filter(|c| c.ladder == ladder && c.reached && !c.called && c.since.elapsed() < LED_BACK) else { return Ok(false) };
    let Some(at) = player.bridge.position(who)? else { return Ok(false) };
    Ok(at_the_foot(at, climb.foot, climb.far))
}

/// Notes that `who` is told to open something near by, which the game walks it to on a way of its own, over the ladder it has just taken too:
/// found at its foot after that, it was not led back (see [`led_back`]). (Seen at the ladder's end once more a moment later, it counted as led back all the same: a basket and a
/// backpack below were opened from its head, and the only way to the smugglers' cave was shut for half an hour, 2026-12-27.)
pub(crate) fn called_off(player: &mut Player, who: &str) {
    if let Some(climb) = player.travel.ladders.get_mut(guid(who)) {
        (climb.reached, climb.called) = (false, true);
        climb.since = climb.since.checked_sub(LADDER_BUSY).unwrap_or(climb.since);
    }
}

/// Whether one standing at `at` is at the foot, not the end, of the ladder it climbed from `foot` to the height `far`.
fn at_the_foot(at: Pos, foot: Pos, far: f64) -> bool {
    (at[1] - foot[1]).abs() <= ROOM_HEIGHT && (at[1] - far).abs() > ROOM_HEIGHT && flat_distance(at, foot) < WALKED_OFF
}

/// Whether `name` is an errand by the way that would take `who` straight back over the `ladder` it has just taken for
/// something else: left for now. (Down a ladder for what it was out for, the host was sent back up it at once to hear out
/// somebody at its head, into the three who came down after it, and down again: three climbs, and the ladder shut to it.)
pub(crate) fn turned_back(player: &Player, who: &str, ladder: &str, name: &str) -> bool {
    ERRANDS.contains(&name) && player.travel.ladders.get(guid(who)).is_some_and(|c| c.ladder == ladder && c.name != name && c.since.elapsed() < TURN_BACK)
}

/// How long after one of the party set foot on a ladder the next of those linked is on it by itself, in the game's time: a climb of twelve metres, and a moment.
const NEXT_CLIMB: Duration = Duration::from_millis(5500);

/// Whether another is on a ladder that was set foot on `ago`, or off it only now, at this `speed` of the game.
fn next_is_on(ago: Duration, speed: f64) -> bool {
    ago < NEXT_CLIMB.div_f64(speed.max(1.0))
}

/// Whether the party is taking a ladder now, one after another.
pub(super) fn queues(player: &Player) -> bool {
    player.state.climbs.values().any(|(_, _, begun)| next_is_on(begun.elapsed(), player.speed))
}

/// How long after its own climb the host waits at most, at a gap's edge, for those behind it to be off the ladder, in the game's time.
const OFF_THE_LADDER: Duration = Duration::from_secs(20);

/// Whether others of the party are still at the ladder the host has just come by (one after another they climb it by themselves), and the jump ahead waits for them: over the gap already, the
/// host has them unlinked, and each was called down on its own. (Ten seconds at the monastery's roots, and one jumped after the host from the top of them, 2026-12-27.)
pub(crate) fn at_the_ladder(player: &mut Player, host: &str, from: Pos) -> Result<bool, BridgeError> {
    let climbs = &player.state.climbs;
    let lately = climbs.get(guid(host)).is_some_and(|(_, _, begun)| begun.elapsed() < OFF_THE_LADDER.div_f64(player.speed.max(1.0)));
    Ok(lately && queues(player) && !player.travel.solo && !super::all_down(player, host, from, true)?)
}

/// Who of the party climbs now, by the game's word. One who has climbed for longer than any climb takes is on a ladder
/// the engine goes on with, up and down for ever: cut off (its story queue flushed, the climb under way ends where it
/// leads), and not counted.
pub(crate) fn climbers(player: &mut Player) -> Result<Vec<String>, BridgeError> {
    let members = party(player)?;
    if members.is_empty() {
        return Ok(Vec::new());
    }
    let asks: Vec<serde_json::Value> = members.iter().map(|m| json!({ "query": "HasActiveStatus", "args": [m, CLIMBING, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    let on = |i: usize| answers.get(i).is_some_and(|a| a.get("ok").and_then(serde_json::Value::as_bool) == Some(true) && a.pointer("/args/2").and_then(serde_json::Value::as_i64) == Some(1));
    let climbing: Vec<String> = members.into_iter().enumerate().filter(|(i, _)| on(*i)).map(|(_, m)| m).collect();
    player.travel.climbers.retain(|who, _| climbing.iter().any(|m| guid(m) == who));
    let mut still = Vec::new();
    for member in climbing {
        let since = *player.travel.climbers.entry(guid(&member).to_string()).or_insert_with(Instant::now);
        // (Between two climbs of such a round it is off the ladder for a moment, and each look then began the count anew:
        // Shadowheart went up and down one under Wyrm's Rock some forty times over, and the party stood waiting for a climb to end.)
        let loops = player.state.loops_on_a_ladder(&member);
        // (Cut off, the climb under way ends where it leads: only one that leads where its climber was sent is.)
        if loops && since.elapsed() <= LADDER_BUSY && !leads_there(player, &member)? {
            still.push(member);
            continue;
        }
        if since.elapsed() > LADDER_BUSY || loops {
            let how = if loops { "goes up and down one ladder".to_string() } else { format!("has climbed for {} s", since.elapsed().as_secs()) };
            log_warning!(LOG, "{member} {how}: the climb goes on of itself, and is cut off");
            player.bridge.call("FlushOsirisQueue", &[json!(member)])?;
            player.travel.climbers.remove(guid(&member));
            player.state.climbs.remove(guid(&member));
        } else {
            still.push(member);
        }
    }
    Ok(still)
}

/// Whether a climber last seen at the height `before` and at `now` now is on its way to the height `far`.
fn nearing(before: f64, now: f64, far: f64) -> bool {
    (far - before).abs() - (far - now).abs() > 0.05
}

/// Whether `who`, on a ladder the engine goes on with by itself, climbs it now towards the end it was sent to (one nobody sent: either way).
/// (The Iron Throne's duke, struck at as he set foot on the ladder, went up and down it three times over, was cut off on a way down each
/// time, and died at its foot, 2026-12-16.)
fn leads_there(player: &mut Player, who: &str) -> Result<bool, BridgeError> {
    let Some(at) = player.bridge.position(who)? else { return Ok(true) };
    let Some(climb) = player.travel.ladders.get_mut(guid(who)).filter(|c| c.since.elapsed() < 2 * LADDER_BUSY) else { return Ok(true) };
    let before = std::mem::replace(&mut climb.height, at[1]);
    Ok(nearing(before, at[1], climb.far))
}

/// Whether another of the party than `who` is on a ladder now, or was ordered up one a moment ago: none is ordered up one
/// meanwhile (the game drops the order where the ladder is taken, and those who follow the host take one in turn, a second or two
/// each). (Until a climb began nobody counted as on one: four in a fight were sent down the Iron Throne's only ladder within two
/// tenths of a second, three times over, and the first of its eight rounds was gone.)
pub(crate) fn taken(player: &mut Player, who: &str) -> Result<bool, BridgeError> {
    if climbers(player)?.iter().any(|m| !same(m, who)) {
        return Ok(true);
    }
    let soon = begins(player.speed);
    let ordered: Vec<String> = player.travel.ladders.iter().filter(|(other, climb)| !same(other, who) && !climb.reached && climb.since.elapsed() < soon).map(|(other, _)| other.clone()).collect();
    for other in ordered {
        if let Some(at) = player.bridge.position(&other)? {
            if on_one(player, &other, at)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Whether the host is on a ladder, or stands at the end of one it has just climbed: it does not stop there for those
/// who follow. They take the ladder after it by themselves once it walks on (seen in the game's events, the three of
/// them a second and a half apart), and stood at its foot while the host stood at its head and waited for them.
pub(super) fn in_the_way(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let Some(climb) = player.travel.ladders.get(guid(host)).filter(|c| c.since.elapsed() < ROOM_FOR).cloned() else { return Ok(false) };
    let Some(at) = player.bridge.position(host)? else { return Ok(false) };
    if climbing(player, host, at)? {
        return Ok(true);
    }
    Ok((at[1] - climb.far).abs() <= ROOM_HEIGHT && (climb.foot[1] - climb.far).abs() > ROOM_HEIGHT && flat_distance(at, climb.foot) < ROOM)
}

/// For a walker whose walk stalled: one that is climbing still is on a ladder the engine goes on with, up and down
/// again (a use the bridge's purge of its queue did not end). No walk ordered meanwhile stops it; flushing its story
/// queue does, and the climb under way ends where it leads. Whether it was so. (Not a climb ordered a moment ago: that
/// one is under way, and ends by itself.)
pub(crate) fn cut_a_looping_climb(player: &Player, who: &str) -> Result<bool, BridgeError> {
    if player.travel.ladders.get(guid(who)).is_some_and(|c| c.since.elapsed() < LADDER_BUSY) || !player.bridge.has_status(who, CLIMBING)? {
        return Ok(false);
    }
    // (A rock face the map knows is climbed by the game's own path: it is left to end, not cut off half way.)
    if player.bridge.position(who)?.is_some_and(crate::play::story::chart::ladders::near_a_climb) {
        return Ok(false);
    }
    log_warning!(LOG, "{who} climbs still while its walk stands: the climb goes on of itself, and is cut off");
    player.bridge.call("FlushOsirisQueue", &[json!(who)])?;
    Ok(true)
}

/// Whether `who`, told at `told` to use the ladder `item`, is on it yet, or about to be: it is not told again meanwhile. (The flophouse's was asked for anew five seconds on, half way up it, and the
/// host came down again as soon as it was up, and went up once more: "still a lot of going up and down ladder fix it", the user, 2026-12-31.)
pub(crate) fn on_it_still(player: &Player, who: &str, item: &str, told: Instant) -> Result<bool, BridgeError> {
    if !item.contains("Ladder") || told.elapsed() > LADDER_BUSY {
        return Ok(false);
    }
    let lately = player.state.climbs.get(guid(who)).is_some_and(|(_, _, begun)| *begun >= told && begun.elapsed() < STEPS_OFF);
    Ok(lately || player.bridge.has_status(who, CLIMBING)?)
}

/// How long after the game told of a climb's beginning its climber is given to be off the ladder.
const STEPS_OFF: Duration = Duration::from_secs(5);

/// How long nothing of the side on the floor a ladder was just left for is gone back to, how far about the ladder in metres, and how much nearer in height a spot is to that floor than to this one.
const LEFT_BEHIND: (Duration, f64, f64) = (Duration::from_secs(120), 60.0, 1.0);

/// Whether `at` lies on the floor the host has just left by a ladder: what is of the side there was to be seen to before, and is let be for a while. (Down from the flophouse's top floor on the way
/// to Mamzell the party climbed straight back up, a body there having something to tell, 2026-12-31; for a sack, a trap and a doll before that.)
pub(crate) fn left_behind(player: &Player, at: Pos) -> bool {
    let Some(climb) = player.story.host().and_then(|host| player.travel.ladders.get(guid(host))) else { return false };
    climb.since.elapsed() < LEFT_BEHIND.0 && behind(climb.foot, climb.far, at)
}

/// Whether `at` is on the floor of a ladder's `foot`, and not on the one at the height `far` it leads to.
fn behind(foot: Pos, far: f64, at: Pos) -> bool {
    (foot[1] - far).abs() > 2.0 * LEFT_BEHIND.2 && flat_distance(at, foot) < LEFT_BEHIND.1 && (at[1] - foot[1]).abs() + LEFT_BEHIND.2 < (at[1] - far).abs()
}

/// Notes a climb ordered of `who`, standing at `foot`, up `ladder` to the height `far`, for the walk `name`.
pub(crate) fn note(player: &mut Player, who: &str, ladder: &str, foot: Pos, far: f64, name: &str) {
    let again = player.travel.ladders.get(guid(who)).filter(|c| c.ladder == ladder && c.since.elapsed() < LADDER_BUSY).map_or(0, |c| c.again);
    player.story.ground.hold_on();
    log_info!(LOG, "{name}: {who} takes the {ladder} (from a height of {:.1} to one of {far:.1})", foot[1]);
    player
        .travel
        .ladders
        .insert(guid(who).to_string(), Climb { foot, far, since: Instant::now(), ladder: ladder.to_string(), name: name.to_string(), again, reached: false, height: foot[1], called: false });
}

/// Notes that the climb last ordered of `who` came to nothing and is ordered again.
pub(crate) fn again(player: &mut Player, who: &str) {
    if let Some(climb) = player.travel.ladders.get_mut(guid(who)) {
        climb.again += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_floor_a_ladder_was_left_for_is_not_gone_back_to() {
        let (foot, far) = ([-10.0, 50.9, 78.0], 46.9);
        assert!(behind(foot, far, [-14.0, 50.8, 80.0]), "the body up there");
        assert!(!behind(foot, far, [3.0, 46.9, 82.0]), "what lies on this floor");
        assert!(!behind(foot, far, [90.0, 50.9, 78.0]), "a roof a street away");
        assert!(!behind(foot, 50.0, [-14.0, 50.8, 80.0]), "a step, no other floor");
    }

    #[test]
    fn the_next_on_a_ladder_comes_right_after_the_last() {
        let ms = Duration::from_millis;
        assert!(next_is_on(ms(2140), 2.0), "one off it after two seconds, the next on it 60 ms later");
        assert!(!next_is_on(ms(2140), 4.0) && !next_is_on(ms(6000), 1.0), "nobody comes by it any more");
    }

    #[test]
    fn a_climb_is_not_broken_off_half_way() {
        let (foot, top) = ([-41.0, 8.0, -356.5], 18.0);
        let (soon, begins) = (Duration::from_secs(2), Duration::from_millis(1200));
        assert!(on_the_ladder([-41.0, 14.4, -356.5], foot, top, soon, true, begins), "two seconds up a ten metre ladder");
        assert!(on_the_ladder([-41.0, 17.3, -356.5], foot, top, soon, true, begins), "short of its end");
        assert!(on_the_ladder([-39.8, 18.1, -355.6], foot, top, soon, true, begins), "at its end, and the game has it climbing yet: its last step");
        assert!(!on_the_ladder([-39.8, 18.1, -355.6], foot, top, soon, false, begins), "stepped off at the top");
        assert!(!on_the_ladder([-41.0, 14.4, -356.5], foot, top, Duration::from_secs(13), true, begins), "a climb that did not end is given up on");
        assert!(!on_the_ladder([-41.0, 16.9, -340.0], foot, top, soon, false, begins), "walked on down a slope from its top: off it");
    }

    #[test]
    fn one_let_out_above_the_ladder_s_end_has_climbed_it() {
        assert!(past_its_end(24.4, 13.3, 22.5), "two metres above it");
        assert!(!past_its_end(22.5, 13.3, 22.5), "at its end: nothing to find afresh");
        assert!(!past_its_end(13.3, 13.3, 22.5) && !past_its_end(18.0, 13.3, 22.5), "at the foot, or half way up");
        assert!(past_its_end(12.0, 22.5, 13.3), "and down one");
    }

    #[test]
    fn one_led_back_down_stands_at_the_ladder_s_foot() {
        let (foot, top) = ([71.0, 45.9, -5.0], 52.8);
        assert!(at_the_foot([72.25, 45.93, -5.3], foot, top), "back where it was");
        assert!(!at_the_foot([67.9, 52.8, -5.3], foot, top), "up on the roof still");
        assert!(!at_the_foot([84.0, 45.9, 6.0], foot, top), "gone on, down a stair elsewhere");
    }

    #[test]
    fn a_ladder_gone_up_and_down_is_left_at_the_end_meant() {
        assert!(nearing(40.3, 41.5, 44.7), "up, to the dock");
        assert!(!nearing(44.5, 43.0, 44.7), "down again: not to be cut off here");
        assert!(!nearing(44.7, 44.7, 44.7), "between two climbs");
        assert!(nearing(44.0, 42.0, 40.3), "down, where down was meant");
    }

    #[test]
    fn a_climb_the_game_dropped_is_not_waited_for() {
        let (foot, top) = ([-638.75, 14.2, 318.75], 22.0);
        let begins = begins(2.5);
        assert_eq!(begins, Duration::from_millis(1200));
        assert!(on_the_ladder(foot, foot, top, Duration::from_millis(600), false, begins), "ordered a moment ago: its climber walks up to it");
        assert!(!on_the_ladder(foot, foot, top, Duration::from_secs(2), false, begins), "not begun in time: the order came to nothing, and is given again");
        assert!(on_the_ladder([-639.0, 16.0, 318.75], foot, top, Duration::from_secs(2), true, begins), "begun: under way");
        assert_eq!(super::begins(1.0), Duration::from_secs(3), "at the game's own speed its climber takes longer to the first rung");
    }
}
