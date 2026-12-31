//! The walks from the waypoints the party has found: which of them a spot is nearest to, and whether a journey by the map to it is worth
//! making at all.

use std::time::{Duration, Instant};

use super::{kept_from, not_now, APART, TRAVELLED};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::play::story::chart;
use crate::play::Player;

/// How far short of a matter of the main line the way may end and still be walked, in metres.
pub(super) const FAR_SHORT: f64 = 40.0;
/// How far short of a side matter's target a walk may end and still be taken.
pub(crate) const NEAR_ENOUGH: f64 = 25.0;
/// How near its target a walk that does not get there must end for a waypoint to be judged by that end.
const NEAR_WALK_END: f64 = 60.0;
/// How long a walk must be before a waypoint nearer its end is looked for. (The user's wish, 2026-12-18: "keep waypoint usage to minimum": a walk
/// of 400 m was walked; and 2026-12-19: "using waypoint a little too much": 600 m, two minutes of the game's time. Then, 2026-12-28: "reduce all the
/// roaming around", "reduce walking around next time": the 458 m to Voss and as many back were walked that afternoon. 400 m again.)
pub const LONG_WALK: f64 = 400.0;
/// How many metres of walking a journey to a waypoint must save to be worth it: ever, and so soon after the last one. (A journey is
/// half a minute's walk at the speed the game runs at, and to who watches it is the party vanishing and standing elsewhere: saving
/// 120 m was enough, twenty-nine were made in half an hour, one of them eight seconds after another, 2026-12-16. It takes six seconds by now, and with 500 m to be saved the 739 m to
/// the Cloister were walked past the wall's waypoint, half the way there, 2026-12-26: "help to be more efficient in walking around", the user.)
/// (So soon after another, 600 m: 714 m were walked to a cove's bottle on the far shore with a waypoint by it, 2026-12-29.)
const SAVES: (f64, f64) = (200.0, 400.0);
/// How many metres of walking each jump on a way stands for, the first aside: all four make it, one after another, and some are refused. (The way out of the hag's lair, 163 m with four jumps among
/// the cellar's crates, was begun three times in a quarter of an hour, three quarters of a minute each time, and ended in a journey by the map: 86 m on foot from there, 2026-12-30.)
const A_LEAP: f64 = 100.0;
/// How long after a journey the next has to save that much more.
const SOON: Duration = Duration::from_secs(180);
/// How many of the waypoints nearest a spot are asked whether a walk from them leads to it (each asking searches the
/// map, a second or so when no walk does).
pub(super) const ASKED: usize = 4;

/// A waypoint found from which a walk ends within `within` metres of `to`, if there is one (of the nearest `ASKED`).
/// (By the walks searched from each waypoint and held a while: a search of its own for each waypoint and each spot stood the hunt a second
/// for every prey no walk led to, seventeen of them one after another, 2026-12-18.)
/// (The one with the shortest walk right to it before any other: a cellar lies far off on the level's map, and the one nearest the Last Light Inn's as the crow
/// flies was Reithwin's, 466 m on foot, with the inn's own at its door, 2026-12-24.)
pub fn leading_to(player: &mut Player, host: &str, to: Pos, within: f64) -> Result<Option<String>, BridgeError> {
    let mut walks = walks_of(player, host)?;
    let right_to_it = walks.iter().filter_map(|(name, walks)| walks.to(&[to])[0].map(|walk| (name, walk)));
    if let Some((name, _)) = right_to_it.min_by(|a, b| a.1.total_cmp(&b.1)) {
        return Ok(Some(name.clone()));
    }
    let at = |name: &str| player.story.waypoints.places.get(name).map_or(f64::MAX, |at| flat_distance(*at, to));
    walks.sort_by(|a, b| at(&a.0).total_cmp(&at(&b.0)));
    Ok(walks.into_iter().take(ASKED).find(|(_, walks)| walks.gap(to, within).is_some()).map(|(name, _)| name))
}

/// A walk that ended short of its target with no way on: where the target lies, where the walk ended, and when.
#[derive(Debug, Clone)]
pub(super) struct DeadEnd {
    /// where the target lies
    to: Pos,
    /// where the walk to it ended
    end: Pos,
    /// when
    at: Instant,
}

/// How long a walk that came to a dead end is held to end there, and how soon after it the same step may look at it afresh.
const DEAD: (Duration, Duration) = (Duration::from_secs(1800), Duration::from_secs(60));
/// How far short of its target a walk may end for its end to tell of the ways to the target, in metres.
const DEAD_NEAR: f64 = 60.0;
/// How near a target that came to a dead end another lies for the ways to it to end there too, in metres.
const SAME_PLACE: f64 = 12.0;
/// How near a dead end a way comes by that leads up to it, across and in height, and how long a walk joins the two at the most, in metres. (A ledge beside the way, shut off from it, is none.)
const COMES_BY: (f64, f64, f64) = (10.0, 8.0, 40.0);

/// Notes that the walk to `to` ended at `end` with no way on.
pub(super) fn note_dead_end(player: &mut Player, end: Pos, to: Pos) {
    if flat_distance(end, to) > DEAD_NEAR {
        return;
    }
    let dead = &mut player.story.waypoints.dead;
    dead.retain(|d| d.at.elapsed() < DEAD.0 && (flat_distance(d.to, to) > 1.0 || flat_distance(d.end, end) > SAME_PLACE));
    dead.push(DeadEnd { to, end, at: Instant::now() });
}

/// Whether the way from `from` to `to` only leads up to where a walk to it ended with no way on at least `ago` before. (The map took the walled belfry of the Open Hand Temple for the way to the
/// tressym's nest on its roof: the party stood in it, went off to two waypoints and walked back into it from each, and a third time for the letters beside her: 600 m in three minutes, 2026-12-29.)
fn into_a_dead_end(player: &mut Player, host: &str, from: Pos, to: Pos, ago: Duration) -> Result<bool, BridgeError> {
    let of_it = |d: &&DeadEnd| (ago..DEAD.0).contains(&d.at.elapsed()) && flat_distance(d.to, to) <= SAME_PLACE;
    let ends: Vec<Pos> = player.story.waypoints.dead.iter().filter(of_it).map(|d| d.end).collect();
    for end in ends {
        let Some(by) = chart::comes_by(player, host, (from, to), end, (COMES_BY.0, COMES_BY.1))? else { continue };
        if flat_distance(by, end) < 1.0 || chart::walk_length(player, host, end, by)?.is_some_and(|walk| walk <= COMES_BY.2) {
            crate::log_info!(super::LOG, "the way to [{:.0}, {:.0}, {:.0}] leads to the dead end at [{:.0}, {:.0}, {:.0}] again: not taken", to[0], to[1], to[2], end[0], end[1], end[2]);
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether a journey to the waypoint at `at` only leads up to a dead end the party has just come to on its way to `to`.
pub(super) fn leads_back(player: &mut Player, host: &str, at: Pos, to: Pos) -> Result<bool, BridgeError> {
    into_a_dead_end(player, host, at, to, Duration::ZERO)
}

/// How a target is come to.
pub enum Reach {
    /// by a walk from where the party stands (or the map cannot tell)
    Walk,
    /// by a walk from this waypoint, travelled to first
    Travel(String),
    /// by no walk, from here or from any waypoint found
    Nowhere,
}

/// How long the walks searched from a waypoint hold (doors opened since change them).
const WALKS_HOLD: Duration = Duration::from_secs(600);

/// The walks searched from a waypoint.
#[derive(Debug, Clone)]
pub(super) struct Searched {
    /// when
    since: Instant,
    /// how far the jumps on them go at most
    jumps: f64,
    /// the walks
    walks: chart::Walks,
}

/// The waypoints known and shown that the party does not stand at already (a journey to the one under its feet only
/// stands it a while: judged by a search's weighted cost, it once seemed shorter than the walk from the very same spot). Those of the land the party stands in alone, where its shrines are
/// known: the lands' maps lie over one another, and the party went out of Moonrise's prison to rest "towards Underdark - Myconid Colony", 2026-12-24.
pub(super) fn elsewhere(player: &mut Player, host: &str) -> Result<Vec<(String, Pos)>, BridgeError> {
    farther_than(player, host, TRAVELLED)
}

/// How near a waypoint is the one the party stands at, on a walk to it, in metres.
const UNDER_FOOT: f64 = 3.0;

/// The waypoints to walk to, out of where the game lets nobody travel or go to camp from: the near ones too. (Left out within thirty metres, as for a journey, the towers' own was walked
/// towards up to there, then the inn's 400 m off until it was thirty-one metres away again, to and fro for two minutes before Ketheric's roof, 2026-12-27.)
pub(super) fn ways_out(player: &mut Player, host: &str) -> Result<Vec<(String, Pos)>, BridgeError> {
    farther_than(player, host, UNDER_FOOT)
}

/// What the place where a camp was to be had last is called on the way there.
const LIT: &str = "where a camp was to be had last";

/// Puts `places` in the order they are walked to from `from` for a night: first where a camp was to be had last on this land ([`crate::play::story::shrines::learn`]), then the nearest
/// waypoint. (All of Wyrm's Rock, its waypoint too, is a place of danger while Gortash lives: the party walked to that waypoint, had no camp there, and went up to him spent, 2026-12-31.)
pub(super) fn lit_first(player: &Player, places: &mut Vec<(String, Pos)>, from: Pos) {
    places.sort_by(|a, b| flat_distance(a.1, from).total_cmp(&flat_distance(b.1, from)));
    let lit = player.story.shrines.lit.as_ref().filter(|(level, _)| player.state.level.as_ref() == Some(level)).map(|(_, at)| *at);
    if let Some(at) = lit.filter(|at| flat_distance(*at, from) > UNDER_FOOT && !player.story.waypoints.no_walk_out.contains(LIT)) {
        places.insert(0, (LIT.to_string(), at));
    }
}

impl super::Waypoints {
    /// Notes that the waypoint `place` is found: the map shows it from now on.
    pub(crate) fn found(&mut self, place: &str) {
        self.missing.remove(place);
    }
}

/// The waypoints known and shown farther than `least` metres from `host`, those of the land it stands in alone where its shrines are known.
fn farther_than(player: &mut Player, host: &str, least: f64) -> Result<Vec<(String, Pos)>, BridgeError> {
    let here = player.bridge.position(host)?;
    let level = player.state.level.clone().unwrap_or_default();
    let (of_the_land, others): (Vec<_>, Vec<_>) =
        player.story.waypoints.shown().filter(|(_, at)| here.is_none_or(|here| flat_distance(here, *at) > least)).partition(|(name, _)| player.story.shrines.place(&level, name).is_some());
    Ok(if of_the_land.is_empty() { others } else { of_the_land })
}

/// The waypoints found elsewhere that may be travelled to, each with the walks from it (searched once, and held a
/// while: each search takes a second or two).
fn walks_of(player: &mut Player, host: &str) -> Result<Vec<(String, chart::Walks)>, BridgeError> {
    let places = elsewhere(player, host)?;
    walks_out_of(player, host, places)
}

/// For each of `spots`, the waypoint the walk to it is the shortest from, that by which the party stands among them, and that walk.
pub(crate) fn homes(player: &mut Player, host: &str, spots: &[Pos]) -> Result<Vec<Option<(String, f64)>>, BridgeError> {
    let places = farther_than(player, host, 0.0)?;
    let walks: Vec<(String, Vec<Option<f64>>)> = walks_out_of(player, host, places)?.into_iter().map(|(name, walks)| (name, walks.to(spots))).collect();
    let nearest = |i: usize| walks.iter().filter_map(|(name, walks)| walks[i].map(|walk| (name.clone(), walk))).min_by(|a, b| a.1.total_cmp(&b.1));
    Ok((0..spots.len()).map(nearest).collect())
}

/// The walks from each of the waypoints `places` the party is not kept from, those searched of late not anew.
fn walks_out_of(player: &mut Player, host: &str, places: Vec<(String, Pos)>) -> Result<Vec<(String, chart::Walks)>, BridgeError> {
    let level = player.state.level.clone().unwrap_or_default();
    let places: Vec<(String, Pos)> = places.into_iter().filter(|(name, _)| !kept_from(player, name)).collect();
    // (Searched for jumps as far as are planned now: with those of a moment before, the spell for a longer one to be had, 179 m from a
    // waypoint were 579 on arrival, and the party travelled on, 2026-12-16.)
    let jumps = chart::in_company(player, host)?;
    let holds = |walks: &Searched| walks.since.elapsed() < WALKS_HOLD && (walks.jumps - jumps).abs() < 0.1;
    let stale: Vec<(String, Pos)> = places.iter().map(|(name, at)| (format!("{level}/{name}"), *at)).filter(|(key, _)| !player.story.waypoints.walks.get(key).is_some_and(holds)).collect();
    let froms: Vec<Pos> = stale.iter().map(|(_, at)| *at).collect();
    for ((key, _), walks) in stale.into_iter().zip(chart::walks_from_each(player, host, &froms)?) {
        if let Some(walks) = walks {
            player.story.waypoints.walks.insert(key, Searched { since: Instant::now(), jumps, walks });
        }
    }
    Ok(places.into_iter().filter_map(|(name, _)| player.story.waypoints.walks.get(&format!("{level}/{name}")).map(|searched| (name.clone(), searched.walks.clone()))).collect())
}

/// Whether some waypoint the party has found walks to `spot` and `spot` back to it (`back`: the walks from the spot):
/// None when none is known (nothing can then say the spot is shut off). Ground come into one way only, down a drop into
/// the orthon's lair, is shut off though a walk leads into it.
pub(crate) fn round_trip(player: &mut Player, host: &str, spot: Pos, back: &chart::Walks) -> Result<Option<bool>, BridgeError> {
    let walks = walks_of(player, host)?;
    if walks.is_empty() {
        return Ok(None);
    }
    // (Ground a land away from every waypoint found is a place of its own, come into by a door that sets one down there (the githyanki
    // crèche, 1,500 m off the pass's waypoints on the map): none of those leads to it, nor was meant to, and the party was taken
    // out of it by the map a second after it had come in, again and again.)
    let near = walks.iter().filter_map(|(name, _)| player.story.waypoints.places.get(name)).any(|at| flat_distance(*at, spot) <= APART);
    if !near {
        return Ok(None);
    }
    let there = |name: &str, from: &chart::Walks| from.to(&[spot])[0].is_some() && player.story.waypoints.places.get(name).is_some_and(|at| back.to(&[*at])[0].is_some());
    Ok(Some(walks.iter().any(|(name, from)| there(name, from))))
}

/// Of the waypoints found, the one from which a walk to one of `spots` is the shortest, with the spot's index and the
/// walk, asked of the level's map.
pub fn shortest_from(player: &mut Player, host: &str, spots: &[Pos]) -> Result<Option<(String, usize, f64)>, BridgeError> {
    let mut best: Option<(String, usize, f64)> = None;
    for (name, walks) in walks_of(player, host)? {
        for (i, walk) in walks.to(spots).iter().enumerate() {
            if let Some(walk) = walk.filter(|walk| best.as_ref().is_none_or(|(_, _, b)| walk < b)) {
                best = Some((name.clone(), i, walk));
            }
        }
    }
    Ok(best)
}

/// Of the waypoints named `names`, the one from which the walk to `to` is the shortest, with that walk (None where no walk from any of
/// them gets there, or the level has no map).
pub(super) fn nearest_by_walk(player: &mut Player, host: &str, to: Pos, names: &[String]) -> Result<Option<(String, f64)>, BridgeError> {
    let walks = walks_of(player, host)?;
    let reached = walks.into_iter().filter(|(name, _)| names.contains(name)).filter_map(|(name, walks)| walks.to(&[to])[0].map(|walk| (name, walk)));
    Ok(reached.min_by(|a, b| a.1.total_cmp(&b.1)))
}

/// Puts the one of `places` with the shortest walk to `to` before all others, wherever it lies; those the party stands by are not asked. (The Guildhall's front door is in the city, and its hall
/// on the map lies beside the sewers, 800 m off. Come to by the sewers, their way in locked, the party left the Guild to the Zhentarim, the waypoint with the walk to its door never asked, 2026-12-30.)
pub(super) fn shortest_first(player: &mut Player, host: &str, to: Pos, places: &mut [(String, Pos)]) -> Result<(), BridgeError> {
    let elsewhere: Vec<String> = places.iter().map(|(name, _)| name.clone()).filter(|name| !super::already_there(player, name)).collect();
    if let Some((best, _)) = nearest_by_walk(player, host, to, &elsewhere)? {
        places.sort_by_key(|(name, _)| *name != best);
    }
    Ok(())
}

/// For each of `spots`, the waypoint found from which the walk to it is the shortest, and that walk (none a journey could not be
/// begun to now: one the party stands by or was brought to a moment ago was chosen, refused and waited for, for a minute and more).
pub(crate) fn nearest_to_each(player: &mut Player, host: &str, spots: &[Pos]) -> Result<Vec<Option<(String, f64)>>, BridgeError> {
    nearest_within_each(player, host, &spots.iter().map(|at| (*at, chart::THERE)).collect::<Vec<_>>())
}

/// [`nearest_to_each`], each of the spots with how near it the walk to it may end.
pub(crate) fn nearest_within_each(player: &mut Player, host: &str, spots: &[(Pos, f64)]) -> Result<Vec<Option<(String, f64)>>, BridgeError> {
    let mut best: Vec<Option<(String, f64)>> = vec![None; spots.len()];
    for (name, walks) in walks_of(player, host)? {
        if not_now(player, &name) {
            continue;
        }
        for (kept, walk) in best.iter_mut().zip(walks.within(spots)) {
            if let Some(walk) = walk.filter(|walk| kept.as_ref().is_none_or(|(_, b)| walk < b)) {
                *kept = Some((name.clone(), walk));
            }
        }
    }
    Ok(best)
}

/// Which of the `ways` (each the waypoint it goes from, whether that lies on the walker's side of the ground, and the walk from there) is made first: on this side before the other, from the
/// waypoint that the most of them go from, the shortest of those.
pub(crate) fn first_by_the_map(ways: &[(&str, bool, f64)]) -> Option<usize> {
    let about = |place: &str| ways.iter().filter(|(at, ..)| *at == place).count();
    (0..ways.len()).min_by(|&a, &b| {
        let ((at, side, walk), (other, others, further)) = (ways[a], ways[b]);
        others.cmp(&side).then(about(other).cmp(&about(at))).then(walk.total_cmp(&further))
    })
}

/// Whether a journey to a waypoint that leaves a walk of `then` metres saves enough over a walk of `now` ([`SAVES`]).
pub fn worth_it(player: &Player, now: f64, then: f64) -> bool {
    saves_enough(now, then, player.story.waypoints.journeyed.is_some_and(|at| at.elapsed() < SOON))
}

/// [`worth_it`], the last journey made a moment ago (`soon`) or not. (Never for a walk of [`LONG_WALK`] or less, whatever it would
/// save: that is walked, the user's rule of 2026-12-18.)
fn saves_enough(now: f64, then: f64, soon: bool) -> bool {
    now > LONG_WALK && then + if soon { SAVES.1 } else { SAVES.0 } < now
}

/// How `target` is come to from where `host` stands, asked of the level's map: a long walk is begun from the waypoint
/// nearest its end, and a side matter no walk comes near is left (walking to where a way ends short of it, then
/// travelling to try the next waypoint, went to and fro for nothing).
pub fn reach(player: &mut Player, host: &str, target: &str, side: bool) -> Result<Reach, BridgeError> {
    let (Some(from), Some(to)) = (player.bridge.position(host)?, player.bridge.position(target)?) else { return Ok(Reach::Walk) };
    // (A side matter whose target stands in another land (a companion left behind in the last one) is not walked to.)
    if side && matches!((player.bridge.region(host)?, player.bridge.region(target)?), (Some(here), Some(there)) if here != there) {
        return Ok(Reach::Nowhere);
    }
    if side && into_a_dead_end(player, host, from, to, DEAD.1)? {
        return Ok(Reach::Nowhere);
    }
    let (here, rough) = chart::walk_and_leaps(player, host, from, to)?.map_or((None, 0.0), |(walk, leaps)| (Some(walk), leaps.saturating_sub(1) as f64 * A_LEAP));
    if here.is_some_and(|walk| walk + rough <= LONG_WALK) {
        return Ok(Reach::Walk);
    }
    // (Weighed as the walks from the waypoints are, a door that leads elsewhere counted as its using: by its length on the
    // ground, such a way from here seemed far longer, and the party went back to a waypoint to walk it all again.)
    let weighed = |player: &mut Player, at: Pos| -> Result<Option<f64>, BridgeError> { Ok(chart::walks_to(player, host, from, &[at])?.and_then(|walks| walks.first().copied().flatten())) };
    if let Some((name, _, walk)) = shortest_from(player, host, &[to])? {
        if weighed(player, to)?.is_none_or(|now| worth_it(player, now + rough, walk)) {
            return Ok(Reach::Travel(name));
        }
    }
    // (Nor does a walk get right to what stands off the ground, a mark on a tree: judged then by where the walk from
    // here ends. A letter in the swamp was walked 360 m to, past a waypoint 90 m from it.)
    if here.is_none() {
        if let Some((end, _)) = chart::way_end(player, host, from, to)?.filter(|(end, _)| flat_distance(*end, to) <= NEAR_WALK_END) {
            if let Some((name, _, walk)) = shortest_from(player, host, &[end])? {
                if weighed(player, end)?.is_none_or(|now| worth_it(player, now, walk)) {
                    return Ok(Reach::Travel(name));
                }
            }
        }
    }
    // (A matter of the main line is walked towards though the way ends short of it, but not where it ends a long way
    // off: one was walked 300, 180 and 120 metres towards, ending 73 short each time.)
    let enough = if side { NEAR_ENOUGH } else { FAR_SHORT };
    if here.is_some() || chart::short_of(player, host, from, to)?.is_none_or(|short| short <= enough) {
        return Ok(Reach::Walk);
    }
    Ok(leading_to(player, host, to, NEAR_ENOUGH)?.map_or(Reach::Nowhere, Reach::Travel))
}

/// How long it is taken to hold whether a target is walked to.
const ON_FOOT_HOLDS: Duration = Duration::from_secs(20);

/// Whether `target` is walked to from where `host` stands, however barred the journeys are there: a walk leads to it that is no long one, or to within [`NEAR_ENOUGH`] of it. (Two hundred and
/// seventy metres from the traps before the Blood of Lathander, the party turned round for the monastery at each look, to travel from there, and back again at the next, eight times through
/// one barrier, 2026-12-29.)
pub(super) fn on_foot(player: &mut Player, host: &str, target: &str) -> Result<bool, BridgeError> {
    if let Some((_, walked, _)) = player.story.waypoints.on_foot.as_ref().filter(|(of, _, since)| of == target && since.elapsed() < ON_FOOT_HOLDS) {
        return Ok(*walked);
    }
    let (Some(from), Some(to)) = (player.bridge.position(host)?, player.bridge.position(target)?) else { return Ok(false) };
    // (By the way the step is walked, past the traps it disarms: one that keeps off them ended before the first.)
    let way = chart::as_walked(player, host, from, to, target)?;
    let walked = way.is_some_and(|(short, long)| short <= NEAR_ENOUGH && long <= LONG_WALK);
    crate::log_info!(super::LOG, "no journey from here: {target} is {} on foot ({way:.0?}: how far short the way ends, and how long it is)", if walked { "gone to" } else { "not come to" });
    player.story.waypoints.on_foot = Some((target.to_string(), walked, Instant::now()));
    Ok(walked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_journey_right_after_another_has_to_save_far_more() {
        assert!(saves_enough(706.0, 179.0, false), "a first one to ground that much nearer");
        assert!(saves_enough(739.0, 380.0, false), "half the way to the Cloister");
        assert!(!saves_enough(700.0, 312.0, true) && !saves_enough(550.0, 179.0, true), "and not on from there for what is walked in a minute");
        assert!(saves_enough(714.0, 179.0, true), "but not two minutes on foot either");
        assert!(saves_enough(1800.0, 40.0, true), "over the whole city and back it is");
    }

    #[test]
    fn a_walk_of_a_long_walk_or_less_is_walked() {
        assert!((0..=40).map(|m| f64::from(m) * 10.0).all(|now| !saves_enough(now, 0.0, false) && !saves_enough(now, 0.0, true)), "walked, however near the waypoint");
        assert!(saves_enough(LONG_WALK + SAVES.0 + 1.0, 0.0, false), "a longer one saved by a journey to the target's feet is not");
    }
}
