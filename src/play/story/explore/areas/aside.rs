//! Unseen ground beside the way of a quest's walk, looked at as the party passes it.
//!
//! What was not seen by the way was left to the exploring pass at the end of a land, which came back for it over ground already walked, a patch here and a place there: 4.7 km of the 17.5 km of
//! 2026-12-29's morning were walked twice, 25 to 48 metres in a hundred of its two passes, where one round of the same land without such leftovers walks 4 in a hundred twice ("be even more
//! efficient in walking around", the user, that day). A patch thirty metres off the way costs some twenty more to look at now, and a walk of its own later.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use super::super::{guide, limits, rooms, walled, within, Tile, CLEAR, LOG};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::walkthrough::progress::holds;
use crate::play::story::walkthrough::{Goal, Objective, MAIN_LINE};
use crate::play::story::{chart, travel};
use crate::play::{Player, Step};

/// How far off unseen ground may lie to be looked at in passing, in metres, and how far above or below.
const ASIDE: (f64, f64) = (80.0, 8.0);
/// How many more metres, at most, are walked for a lone piece of it, how many more for each other piece about it, and up to what in all. (Seventeen pieces about Oliver's house and twenty-six
/// north of the battlefield were left by the way for a journey of their own, one piece after the other a little too far off: "be more efficient when roaming", the user, 2026-12-29. But 115 metres more for two scrolls on a table, on the way to the fight that gave the eleventh level, that evening: a step out of the way, and no
/// walk of its own.)
const MORE: (f64, f64, f64) = (20.0, 4.0, 45.0);
/// How many more metres, at most, are walked for a piece of bare ground, with none of a guide's places on it: a step out of the way. ("still quite a lot of roaming around not doing much fix it",
/// the user, 2026-12-29: up to forty-five were, and there was nothing there.)
const BARE_MORE: f64 = 12.0;
/// How many more metres, at most, are walked aside on the way of one objective, all its looks aside taken together. (Each was measured from where the last had led: 115, 58, 46, 103, 27, 52 and 50
/// metres more, one after another, made a way of 193 m to the Elfsong one of over five hundred: "a lot of back and forth fix it", the user, 2026-12-29.)
const IN_ALL: f64 = 40.0;
/// The level at which the Lower City's fights no longer go before all else there: till then nothing is looked at aside (see `nearest`'s fights first).
const FIGHTS_OVER: (&str, i64) = ("CTY_Main_A", 12);
/// How far from a piece of ground another counts as being about it, in metres, and how far above or below.
const ABOUT: (f64, f64) = (40.0, 10.0);
/// How near the end of the way one of the round's stops is the one walked to, in metres.
const AT_THE_STOP: f64 = 15.0;
/// How many metres fewer it must cost from farther along the way to be left till then.
const LATER: f64 = 8.0;
/// How many metres fewer it must cost from a later stretch of the round planned to be left till then, the walks there being guessed at by the lines between its stops, and how much longer than
/// that line a walk is, roughly. (On the way to Arfur's cellar, two houses off, the party turned aside for the camp's far side and came back, 77 m, and was to walk past there to the Gur next:
/// "be more efficient when roaming around i dont want wasted walking around", the user, 2026-12-29.)
const LATER_ON: (f64, f64) = (12.0, 1.3);
/// How long the walk to one may take, what was done meanwhile left out. (With the plates of a kitchen, a book and a locked door by the way counted in, the party turned round halfway to the cloaker's
/// cave, forty metres for nothing, 2026-12-29.)
const WALK_TIME: Duration = Duration::from_secs(30);
/// How long the walk goes without a word before something else is being done.
const BUSY: Duration = Duration::from_millis(500);
/// How many of the nearest are measured by the walk to them in one look.
const MEASURED: usize = 3;

/// What the looks aside remember.
#[derive(Debug, Clone, Default)]
pub(in crate::play::story::explore) struct Aside {
    /// the ground walked to now, since when, and when it was last gone on with
    going: Option<(Tile, Instant, Instant)>,
    /// those tried, and those found too long a walk, of this level
    tried: (String, BTreeSet<[i32; 3]>),
    /// how many metres more were walked for them on the way of which objective
    spent: (&'static str, f64),
}

impl Aside {
    /// Forgets the walk under way (a game loaded).
    pub(in crate::play::story::explore) fn loaded(&mut self) {
        self.going = None;
    }
}

/// How many more metres the way `ahead` (its spots from here on) comes to by way of `spot`, seen from `reach` metres off, for a walker at `from`; and the least that would be from farther along.
pub(crate) fn costs(ahead: &[Pos], from: Pos, spot: Pos, reach: f64) -> (f64, f64) {
    let mut along = 0.0;
    let mut last = from;
    // (Where the way is come back to: the spot of it where what was walked aside and what is left out of the way weigh each other up best.)
    let off = |at: Pos| (flat_distance(at, spot) - reach).max(0.0);
    let (mut back, mut later) = (off(from), f64::INFINITY);
    for &at in ahead {
        along += flat_distance(last, at);
        last = at;
        back = back.min(off(at) + reach.min(flat_distance(at, spot)) - along);
        if (at[1] - spot[1]).abs() <= ASIDE.1 {
            later = later.min(2.0 * off(at));
        }
    }
    (off(from) + back.max(0.0), later)
}

/// The least that a look at `spot`, seen from `reach` metres off, costs from any later stretch of the round: from the end of the way under way, `end`, through its `stops`. Infinite where the round
/// goes on nowhere.
fn from_the_round(end: Pos, stops: &[Pos], spot: Pos, reach: f64) -> f64 {
    // (The way under way ends at the first of them, or by it: what was planned before it is done.)
    let done = stops.iter().position(|at| flat_distance(*at, end) <= AT_THE_STOP).map_or(0, |k| k + 1);
    let mut last = end;
    let mut least = f64::INFINITY;
    for &at in &stops[done..] {
        // (Of one floor only: under the land lie its cellars.)
        if (last[1].min(at[1]) - ASIDE.1..=last[1].max(at[1]) + ASIDE.1).contains(&spot[1]) {
            least = least.min(2.0 * LATER_ON.1 * (aside_of(last, at, spot) - reach).max(0.0));
        }
        last = at;
    }
    least
}

/// How far `spot` lies from the line from `a` to `b`.
fn aside_of(a: Pos, b: Pos, spot: Pos) -> f64 {
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let along = (((spot[0] - a[0]) * dx + (spot[2] - a[2]) * dz) / (dx * dx + dz * dz).max(1e-6)).clamp(0.0, 1.0);
    flat_distance([a[0] + along * dx, spot[1], a[2] + along * dz], spot)
}

/// Whether the objective `o` leaves room for something beside its way, and the land's round of that kind (`round`: its exploring, its hunt) is still to come.
pub(crate) fn leaves_room(player: &Player, o: &Objective, level: &str, round: Goal) -> bool {
    let lead = player.story.lead;
    let waits = !(o.held || o.stays || o.sleepless || o.guided || o.alone || o.apart || o.hurried || o.unsaved) && o.unseen.is_empty() && o.wards.is_empty();
    let fights = level == FIGHTS_OVER.0 && lead.level < FIGHTS_OVER.1;
    lead.everywhere && !lead.urge && !fights && waits && o.level == level && o.goal != round && !player.travel.solo && to_come(player, level, round).is_some()
}

/// The first of the land's own rounds of the kind `round` that is still to come.
fn to_come(player: &Player, level: &str, round: Goal) -> Option<&'static Objective> {
    MAIN_LINE.iter().find(|x| x.goal == round && x.level == level && !player.story.given_up.contains_key(x.name))
}

/// Whether what that round waits for is had: the cursed lands are not strayed over before the pixie's ward is on, for a glove by the road either.
pub(crate) fn open(player: &mut Player, who: &str, level: &str, round: Goal) -> Result<bool, BridgeError> {
    match to_come(player, level, round).and_then(|x| x.needs) {
        Some(need) => holds(player, who, level, need),
        None => Ok(true),
    }
}

/// Whether the ground looked at aside has just come into sight: the walk for the objective goes on at once (not where a chest beside it is being walked to), and the next patch is looked for from
/// there. (Looked for six seconds on, each found the party twenty metres back on its way, eleven times over about Rivington, 2026-12-29.)
pub(crate) fn seen(player: &mut Player) -> bool {
    let Some((tile, ..)) = player.story.explore.aside.going else { return false };
    let Some(level) = player.state.level.as_deref() else { return false };
    if !player.story.explore.seen.get(level).is_some_and(|s| s.contains(&tile.key)) {
        return false;
    }
    player.story.explore.aside.going = None;
    player.story.seen_to = None;
    if player.story.loot.foraging() {
        return false;
    }
    player.story.last_order = None;
    true
}

/// Since when a walk begun at `since` counts, with `gap` gone by since it was last gone on with: what else was done in it is none of its time.
fn walked_since(since: Instant, gap: Duration) -> Instant {
    if gap > BUSY {
        since + gap
    } else {
        since
    }
}

/// Walks `who` aside for unseen ground near the way of `o`; None when there is none worth it.
pub(crate) fn step(player: &mut Player, who: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    let Some(level) = player.state.level.clone() else { return Ok(None) };
    if !leaves_room(player, o, &level, Goal::Explore) {
        player.story.explore.aside.going = None;
        return Ok(None);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    if seen(player) {
        return Ok(None);
    }
    let (tile, since) = match player.story.explore.aside.going {
        Some((tile, since, last)) => (tile, walked_since(since, last.elapsed())),
        // (Nor away from somebody who is being walked up to: between Father Lorgan's body and the circus's fence the party was turned round three times in six seconds, 2026-12-29.)
        None if player.story.talkers.walks_up() => return Ok(None),
        None => {
            let spent = Some(player.story.explore.aside.spent).filter(|(of, _)| *of == o.name).map_or(0.0, |(_, metres)| metres);
            let Some((tile, more)) = chosen(player, who, &level, from, IN_ALL - spent)? else { return Ok(None) };
            player.story.explore.aside.spent = (o.name, spent + more);
            let what = guide::name(&level, tile.key).unwrap_or_else(|| "the ground".to_string());
            log_info!(LOG, "{}: a look aside at {what} at [{:.0}, {:.0}, {:.0}], {more:.0} m more of a walk", o.name, tile.spot[0], tile.spot[1], tile.spot[2]);
            player.story.explore.aside.tried.1.insert(tile.key);
            (tile, Instant::now())
        }
    };
    let towards = format!("explore {:?}", tile.key);
    player.travel.heading(&towards, o.name);
    if since.elapsed() > WALK_TIME || chart::hop(player, who, from, tile.spot, &towards, o.name)? != Some(true) {
        player.story.explore.aside.going = None;
        player.story.last_order = None;
        return Ok(None);
    }
    player.story.explore.aside.going = Some((tile, since, Instant::now()));
    Ok(Some(Step::Acted(format!("{}: a look aside", o.name))))
}

/// How many more metres are walked at the most for the piece of unseen ground at `spot`, of those at `unseen`.
fn worth(unseen: &[Pos], spot: Pos) -> f64 {
    let (lone, each, most) = MORE;
    let about = unseen.iter().filter(|at| flat_distance(**at, spot) <= ABOUT.0 && (at[1] - spot[1]).abs() <= ABOUT.1).count();
    #[allow(clippy::cast_precision_loss)]
    let more = lone + each * about.saturating_sub(1) as f64;
    more.min(most)
}

/// The unseen ground near the way under way that costs the fewest metres more to look at now, with how many; None when none is worth it, or it is come nearer to farther on.
fn chosen(player: &mut Player, who: &str, level: &str, from: Pos, left: f64) -> Result<Option<(Tile, f64)>, BridgeError> {
    let Some(ahead) = chart::ahead(player, from) else { return Ok(None) };
    if !open(player, who, level, Goal::Explore)? {
        return Ok(None);
    }
    let explore = &mut player.story.explore;
    explore.everywhere = true;
    if explore.aside.tried.0 != level {
        explore.aside.tried = (level.to_string(), BTreeSet::new());
    }
    let mut closed = limits::closed_off(player, level);
    closed.extend(rooms::shut("", level));
    let explore = &player.story.explore;
    let unseen = explore.unseen(level, &explore.turned_back, &[], &closed);
    let spots: Vec<Pos> = unseen.iter().map(|t| t.spot).collect();
    let (end, stops) = (ahead.last().copied().unwrap_or(from), &explore.nearness.legs.round);
    let mut near: Vec<(Tile, f64, f64, f64)> = unseen
        .into_iter()
        .filter(|t| !explore.aside.tried.1.contains(&t.key) && !guide::a_way_in(level, t.key))
        .filter(|t| flat_distance(t.spot, from) <= ASIDE.0 && (t.spot[1] - from[1]).abs() <= ASIDE.1 && !super::beyond(player, level, t.spot))
        .map(|t| {
            let reach = walled::sight(level, &t, false).0;
            let (more, later) = costs(&ahead, from, t.spot, reach);
            // (What a quest does is a step of its own, and gone to as such.)
            let most = if guide::guided(t.key) && !guide::nothing_to_see(level, t.key) && !guide::a_quest_s(level, t.key) { left } else { BARE_MORE.min(left) };
            let worth = if from_the_round(end, stops, t.spot, reach) + LATER_ON.0 < more { 0.0 } else { worth(&spots, t.spot).min(most) };
            (t, more, later, worth)
        })
        // (What the way itself brings into sight costs nothing, and what it comes nearer to is looked at from there.)
        .filter(|(_, more, later, worth)| more <= worth && *later > 0.0 && *later + LATER > *more)
        .collect();
    if near.is_empty() {
        return Ok(None);
    }
    near.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut dangers = travel::dangers(player, from)?;
    dangers.extend(crate::play::story::hunt::beyond(player, who, from)?);
    for (tile, more, _, worth) in near.into_iter().take(MEASURED) {
        if within(&closed, tile.spot) || dangers.iter().any(|d| flat_distance(*d, tile.spot) < CLEAR) {
            continue;
        }
        // (By the walk itself, and without a jump: a wall between makes a long way of a short one, and a ledge jumped down to is no look aside.)
        let round = chart::walk_length(player, who, from, tile.spot)?.map(|walk| walk - flat_distance(from, tile.spot));
        let more = more + 2.0 * round.unwrap_or(f64::INFINITY).max(0.0);
        if more <= worth && chart::on_foot(player, who, from, tile.spot)? {
            return Ok(Some((tile, more)));
        }
        if round.is_none_or(|round| round > worth) {
            player.story.explore.aside.tried.1.insert(tile.key);
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A way of `n` spots ten metres apart to the east.
    fn east(n: u32) -> Vec<Pos> {
        (1..=n).map(|i| [f64::from(i) * 10.0, 0.0, 0.0]).collect()
    }

    #[test]
    fn ground_beside_the_way_costs_the_walk_there_and_back() {
        let (more, later) = costs(&east(10), [0.0; 3], [0.0, 0.0, 35.0], 20.0);
        assert!((15.0..=30.0).contains(&more), "fifteen metres aside, and on from there: {more}");
        assert!(later > more - LATER, "no nearer farther on");
    }

    #[test]
    fn what_is_done_by_the_way_is_no_part_of_the_walk() {
        let begun = Instant::now();
        assert_eq!(walked_since(begun, Duration::from_millis(100)), begun, "a tick like any other");
        assert_eq!(walked_since(begun, Duration::from_secs(9)), begun + Duration::from_secs(9), "a door was picked");
    }

    #[test]
    fn what_the_way_comes_nearer_to_is_left_till_then() {
        let (more, later) = costs(&east(10), [0.0; 3], [40.0, 0.0, 30.0], 20.0);
        assert!(later + LATER <= more, "twenty metres from beside it, not {more} from here: {later}");
        let (_, later) = costs(&east(10), [0.0; 3], [40.0, 0.0, 10.0], 20.0);
        assert!(later <= 0.0, "seen from the way itself");
    }

    #[test]
    fn a_whole_field_unseen_is_worth_a_longer_way_than_one_corner_of_it() {
        let field: Vec<Pos> = (0..5).flat_map(|x| (0..5).map(move |z| [f64::from(x) * 15.0, 0.0, f64::from(z) * 15.0])).collect();
        let middle = [30.0, 0.0, 30.0];
        assert!(worth(&[middle], middle) <= MORE.0 && worth(&field[..3], field[0]) > MORE.0);
        assert!((worth(&field, middle) - MORE.2).abs() < 1e-9, "as far as any is worth");
        assert!(worth(&field, [30.0, 40.0, 30.0]) <= MORE.0, "another floor's is none of it");
    }

    #[test]
    fn what_the_round_comes_by_later_is_left_till_then() {
        let (end, stops) = ([100.0, 0.0, 0.0], [[95.0, 0.0, 0.0], [100.0, 0.0, 90.0], [0.0, 0.0, 90.0]]);
        assert!(from_the_round(end, &stops, [100.0, 0.0, 60.0], 20.0) < 1e-9, "on the way to the next stop");
        assert!((from_the_round(end, &stops, [50.0, 0.0, 50.0], 20.0) - 52.0).abs() < 1e-6, "forty metres off the last stretch, twenty of them seen over");
        assert!(from_the_round(end, &stops, [100.0, 30.0, 60.0], 20.0).is_infinite(), "another floor's");
        assert!(from_the_round(end, &stops[..1], [100.0, 0.0, 60.0], 20.0).is_infinite(), "the round goes on nowhere");
    }

    #[test]
    fn what_lies_behind_costs_twice_the_way_back() {
        let (more, _) = costs(&east(10), [0.0; 3], [-45.0, 0.0, 0.0], 20.0);
        assert!(more >= 45.0, "{more}");
    }
}
