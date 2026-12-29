//! How far the map's way leads: whether it gets to a target, and how long a walk it is.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{end, kept_off, leap, ready, shut_bars, usable, way_to, Chart, CELL_REACHED, DARK_SHORT, LEAST_ORDER, SAME_FLOOR};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::map::grid::Grid;
use crate::map::route::{route_for, Avoid, Costs, Kept, Leg, Link, Route, KEEP_OFF};
use crate::map::LevelMap;
use crate::play::story::walkthrough::Goal;
use crate::play::Player;

/// How far short of its target a way on the map may end and still be walked (beyond it the map leads nowhere near).
use crate::{log_info, logging::Logger};

/// The logger of the chart's measures.
static LOG: Logger = Logger::new("bg3bot.chart");

/// How far short of its target a way on the map may end and still be walked (beyond it the map leads nowhere near).
pub(super) const FAR_SHORT: f64 = 15.0;

/// How far short of its target a way may end and still get there.
pub(crate) const THERE: f64 = 6.0;
/// A stretch longer than this is a door that sets its user down elsewhere.
const LEAP: f64 = 25.0;
/// How long a spot where the party was turned back is kept clear of.
pub(super) const TURNED_AGE: Duration = Duration::from_secs(900);
/// How wide about it, in metres.
const TURNED_BERTH: i32 = 5;

/// The spots about `at`, a metre apart, kept off to keep every walk clear of it.
pub(super) fn around(at: Pos) -> impl Iterator<Item = Pos> {
    (-TURNED_BERTH..=TURNED_BERTH).flat_map(move |east| {
        (-TURNED_BERTH..=TURNED_BERTH).filter(move |north| east * east + north * north <= TURNED_BERTH * TURNED_BERTH).map(move |north| [at[0] + f64::from(east), at[1], at[2] + f64::from(north)])
    })
}

/// The ground guards watch who jail or fight whoever steps on it, until the story lets the party through: the level, the box
/// (east and west, north and south, low and high, in metres: the triggers of the story's checkpoint), and the global flag that
/// lifts it; and the guard whose death lifts it too, and whom an objective of the walkthrough's own goes in to fight.
const WATCHED: [(&str, [f64; 6], &str, Option<&str>); 4] = [
    // (The South Span checkpoint.)
    ("BGO_Main_A", [-22.0, 27.0, 27.0, 62.0, 41.0, 66.0], crate::play::story::walkthrough::SOUTH_PASSED, None),
    // (The yard behind the circus's gate.)
    ("BGO_Main_A", [-32.0, -25.0, -81.0, -71.0, 46.0, 51.0], crate::play::story::walkthrough::CIRCUS_ENTERED, None),
    // (Below the stairs of the Counting House, and before its vaults: its guards draw on who has no pass, 2026-12-16.)
    ("CTY_Main_A", [-126.0, -78.0, -196.6, -160.0, -5.0, 10.5], crate::play::story::walkthrough::BANK_STAIRS, Some(BANK_GUARD)),
    ("CTY_Main_A", [-111.7, -84.6, -180.8, -163.0, -5.0, 10.5], crate::play::story::walkthrough::BANK_VAULTS, Some(BANK_GUARD)),
];
/// The guard before the Counting House's vaults.
const BANK_GUARD: &str = crate::play::story::walkthrough::BANK_GUARDS[1];
/// How often the flags that lift it are asked for.
const WATCHED_EVERY: Duration = Duration::from_secs(2);
/// How far apart the spots that keep the ways off it lie, in metres (each keeps a metre and a half about it clear).
const WATCHED_STEP: f64 = 2.0;

/// Learns which of the grounds in [`WATCHED`] are watched still in `level`.
pub(super) fn learn_watched(player: &mut Player, level: &str) -> Result<(), BridgeError> {
    if player.travel.chart.watched.0.is_some_and(|t| t.elapsed() < WATCHED_EVERY) {
        return Ok(());
    }
    let mut watched = Vec::new();
    for (of, ground, until, guard) in &WATCHED {
        if *of != level || player.bridge.flag(until, crate::play::story::NULL_GUID)? {
            continue;
        }
        let met = |guard: &str| player.story.current().is_some_and(|o| matches!(o.goal, Goal::Attack(foe) if foe == guard));
        if match guard {
            Some(guard) => !met(guard) && !player.bridge.is("IsDead", guard)?,
            None => true,
        } {
            watched.push(*ground);
        }
    }
    if player.travel.chart.watched.1 != watched {
        log_info!(LOG, "{level}: {} grounds are watched by guards who would jail the party: every way keeps off them", watched.len());
        player.travel.chart.way = None;
    }
    player.travel.chart.watched = (Some(Instant::now()), watched);
    Ok(())
}

/// The spots that keep a way off the grounds guards watch, on every floor of theirs.
pub(super) fn watched_spots<'a>(grounds: &'a [[f64; 6]], grid: &'a Grid) -> impl Iterator<Item = Pos> + 'a {
    let steps = |from: f64, to: f64| (0..((to - from) / WATCHED_STEP).ceil() as i32).map(move |k| from + WATCHED_STEP * (f64::from(k) + 0.5));
    grounds.iter().flat_map(move |&[west, east, south, north, low, high]| {
        steps(west, east).flat_map(move |x| steps(south, north).map(move |z| (x, z))).flat_map(move |(x, z)| {
            let (e, n) = crate::map::grid::place_of(x, z);
            grid.floors(e, n).iter().map(move |&h| [x, f64::from(h), z]).filter(move |p| p[1] >= low && p[1] <= high)
        })
    })
}

/// How long a place that harmed the party out of a fight is kept clear of (the party comes back stronger, or not at all).
pub(super) const HARMED_AGE: Duration = Duration::from_secs(45 * 60);
/// How wide about it, in metres: what harms from a turret's height or a statue's eyes reaches farther than a blast.
const HARMED_BERTH: i32 = 14;

/// The spots about `at`, two metres apart, kept off to keep every walk clear of a place that harms (a way that passed it
/// was walked, and fled from, three times within a quarter of an hour).
pub(super) fn wide(at: Pos) -> impl Iterator<Item = Pos> {
    let steps = HARMED_BERTH / 2;
    (-steps..=steps)
        .flat_map(move |east| (-steps..=steps).filter(move |north| east * east + north * north <= steps * steps).map(move |north| [at[0] + f64::from(2 * east), at[1], at[2] + f64::from(2 * north)]))
}

/// The map's way from `from` to `to` for `who` (None when the level has no map or the walker stands off it).
pub(super) fn way(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<Option<Route>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(None) };
    let jumps = super::jumps::in_company(player, who)?;
    // (The secret doors and walls that stand shut across the map's way are kept off here as they are in the walk itself:
    // else a tile the walk's way cannot reach is one the measure says it can.)
    way_to(player, who, &map, from, to, &kept_off(player, &map.grid), &[], jumps)
}

/// How far from `to` the map's way from `from` ends, for `who`: about nothing when a walk (with its ladders and
/// jumps, jumps down where no fall hurts among them) leads there, a long way when none does (an island, a cellar
/// entered through a door that is no walk). None when the level has no map or the walker stands off it.
pub fn short_of(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<Option<f64>, BridgeError> {
    Ok(way(player, who, from, to)?.map(|way| way.short))
}

/// Whether a spot lies in, or right by, one of the deadly spaces of the level read last (the ground the map took off is the
/// engine's still).
pub fn deadly_at(player: &Player, at: Pos) -> bool {
    player.travel.chart.maps.peek(&player.travel.chart.fixtures.level).is_some_and(|map| map.grid.deadly(at, at))
}

/// How far down a jump goes to be a drop the walker might not climb back up (what a ledge jump up clears, 2.2 m, is no
/// drop that matters: the way back is searched for all the same).
const DROP: f64 = 1.5;

/// The first drop or passage on a way from `from` that is easily one way: where it is jumped or used from and where it comes
/// out (a drop down, or a door or teleport ladder that sets its user down elsewhere).
fn first_drop(from: Pos, legs: &[Leg]) -> Option<(Pos, Pos)> {
    let mut before = from;
    for leg in legs {
        match leg {
            Leg::Jump(landing) if before[1] - landing[1] > DROP => return Some((before, *landing)),
            Leg::Use(_, far) if flat_distance(before, *far) > LEAP => return Some((before, *far)),
            Leg::Walk(p) | Leg::Use(_, p) | Leg::Jump(p) => before = *p,
        }
    }
    None
}

/// Whether the walk from `from` to `to` can be walked back: false where it drops down or through a door that leads elsewhere
/// (a jump down or a door no walk, ladder or jump up leads back from, as the map and the jumps banned stand now) into ground
/// that holds no way back to where it was jumped or used from, a pit the walker would stand in for good (the explorer once dropped 3 m into one, 160 m² of ground,
/// for a tile at its foot). A player does not jump into a hole he cannot climb out of. None when the level has no map or
/// no way leads to `to` at all.
pub fn comes_back(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<Option<bool>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(None) };
    let Some(found) = way(player, who, from, to)? else { return Ok(None) };
    let Some((takeoff, landing)) = first_drop(from, &found.legs) else { return Ok(Some(true)) };
    let jumps = leap(player, who)?;
    let back = way_to(player, who, &map, landing, takeoff, &kept_off(player, &map.grid), &[], jumps)?;
    Ok(Some(back.is_some_and(|back| back.short <= THERE)))
}

/// How the map's way from `from` to `to` goes for `who`: how far short of `to` it ends and how long a walk it is, both
/// from one search (None when the level has no map or the walker stands off it).
pub fn way_there(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<Option<(f64, f64)>, BridgeError> {
    Ok(way(player, who, from, to)?.map(|way| (way.short, length(from, &way.legs))))
}

/// [`way_there`], of the walk only what is walked: not how far off its doors, hatches and ladders set one down.
pub(crate) fn walk_there(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<Option<(f64, f64)>, BridgeError> {
    Ok(way(player, who, from, to)?.map(|way| (way.short, on_the_ground(from, &way.legs))))
}

/// How long a walk the map's way from `from` to `to` is, for `who`, in metres; None when no way gets there.
pub fn walk_length(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<Option<f64>, BridgeError> {
    Ok(way(player, who, from, to)?.filter(|way| way.short <= THERE).map(|way| length(from, &way.legs)))
}

/// How far short of `target`, at `to`, the way ends that a step of the story's is walked by, with the jumps that walk counts on and past the traps it disarms, and how many metres of it
/// are walked (the sun door behind the statues of Lathander sets one down 190 m on); None without a map.
pub(crate) fn as_walked(player: &mut Player, who: &str, from: Pos, to: Pos, target: &str) -> Result<Option<(f64, f64)>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(None) };
    let jumps = super::jumps::planned(player, who, target)?;
    let off = kept_off(player, &map.grid);
    let Some(found) = way_to(player, who, &map, from, to, &off, &[], jumps)? else { return Ok(None) };
    let found = past_traps(player, who, &map, (from, to), "how far it is on foot", found, &[], jumps)?;
    Ok(Some((found.short, on_the_ground(from, &found.legs))))
}

/// Whether `who` comes from `from` to `to` by the map's way, past the traps and what harms where nothing keeps off them: what parts two of the party for good, and what only slows one.
pub(crate) fn gets_there(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<bool, BridgeError> {
    if walk_length(player, who, from, to)?.is_some() {
        return Ok(true);
    }
    let Some(map) = ready(player, who)? else { return Ok(false) };
    let jumps = super::jumps::in_company(player, who)?;
    let slows: Vec<Kept> = trap_spots(player).into_iter().chain(harmed_spots(player)).collect();
    let off: Vec<Kept> = kept_off(player, &map.grid).into_iter().filter(|spot| !slows.contains(spot)).collect();
    Ok(way_to(player, who, &map, from, to, &off, &[], jumps)?.is_some_and(|way| way.short <= THERE))
}

/// The spots kept off about where the party was harmed of late, as the ways have them.
fn harmed_spots(player: &Player) -> Vec<Kept> {
    player.story.harmed.iter().filter(|(_, at)| at.elapsed() < HARMED_AGE).flat_map(|(spot, _)| wide(*spot)).map(|spot| (spot, KEEP_OFF)).collect()
}

/// How far `who` walks and jumps itself on the map's way from `from` to `to`, in metres, where its doors, hatches and ladders set it down not
/// counted (see [`on_the_ground`]); None when no way gets there.
pub fn walked_length(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<Option<f64>, BridgeError> {
    Ok(way(player, who, from, to)?.filter(|way| way.short <= THERE).map(|way| on_the_ground(from, &way.legs)))
}

/// Whether the map's way from `from` to `to` for `who` gets there by walking and climbing alone, with no jump: what a
/// thing passed by is worth (a herb was jumped down a ledge for, and the ledge jumped back up).
pub fn on_foot(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<bool, BridgeError> {
    Ok(way(player, who, from, to)?.is_some_and(|way| !way.legs.iter().any(|leg| matches!(leg, Leg::Jump(_)))))
}

/// How far the walk from `from` to each of `spots` is for `who`, where one gets there (None when the level has no
/// map or the walker stands off it).
pub fn walks_to(player: &mut Player, who: &str, from: Pos, spots: &[Pos]) -> Result<Option<Vec<Option<f64>>>, BridgeError> {
    Ok(walks_from(player, who, from)?.map(|walks| walks.to(spots)))
}

/// The spots of the way being walked that are still ahead of `from`; None where none is under way.
pub(crate) fn ahead(player: &Player, from: Pos) -> Option<Vec<Pos>> {
    let way = player.travel.chart.way.as_ref()?;
    let spots: Vec<Pos> = way
        .legs
        .iter()
        .map(|leg| match leg {
            Leg::Walk(p) | Leg::Use(_, p) | Leg::Jump(p) => *p,
        })
        .collect();
    let here = (0..spots.len()).min_by(|&a, &b| flat_distance(spots[a], from).total_cmp(&flat_distance(spots[b], from)))?;
    Some(spots[here..].to_vec())
}

/// Whether the way being walked, from where `from` stands on it, passes within `near` metres of `at` on its floor: what
/// is on the way costs next to nothing to stop at.
pub fn passes_by(player: &Player, from: Pos, at: Pos, near: f64) -> bool {
    ahead(player, from).is_some_and(|ahead| passes(&ahead, from, at, near))
}

/// [`passes_by`] over a way's spots: only those after the one nearest `from` are still to be walked.
fn passes(way: &[Pos], from: Pos, at: Pos, near: f64) -> bool {
    let Some(here) = (0..way.len()).min_by(|&a, &b| flat_distance(way[a], from).total_cmp(&flat_distance(way[b], from))) else { return false };
    way[here..].iter().any(|p| flat_distance(*p, at) <= near && (p[1] - at[1]).abs() <= SAME_STOREY)
}

/// How far above or below a way somebody may stand and still be on it.
const SAME_STOREY: f64 = 4.0;

/// How far the walk is from one spot to everywhere on the level it reaches: one search of the map, answering for any
/// number of targets after.
#[derive(Debug, Clone)]
pub struct Walks {
    /// the level's map
    map: Arc<LevelMap>,
    /// each cell reached, and how long the walk to it is
    costs: Arc<Costs>,
}

impl Walks {
    /// How far the walk to each of `spots` is, where one gets there.
    pub fn to(&self, spots: &[Pos]) -> Vec<Option<f64>> {
        spots.iter().map(|s| self.map.grid.nearest(*s, THERE).and_then(|n| self.costs.get(&self.map.grid, n)).map(f64::from)).collect()
    }

    /// How far the walk to the ground by each of `spots` is, where the walks come within so many metres of it: [`THERE`] for most, as far as a way to it is held to get there (see [`way`]).
    /// ([`Walks::to`] asks for the one cell nearest the spot, which on top of a hay stack or a chest is no ground a walk comes to: the steps of the whole grove were "with no walk to any",
    /// 2026-12-24. And what is struck may be a heap metres wide, whose middle no walk comes near: the way to the cave-in over Nere ends 6.4 m from it, and the party left Grymforge with the
    /// smokepowder for it in the pack, 2026-12-25.)
    pub(crate) fn within(&self, spots: &[(Pos, f64)]) -> Vec<Option<f64>> {
        let reached = |node| self.costs.get(&self.map.grid, node);
        spots.iter().map(|(at, reach)| self.map.grid.nearest_of(*at, *reach, |node| reached(node).is_some()).and_then(|(_, node)| reached(node)).map(f64::from)).collect()
    }

    /// Whether the map holds ground at `spot` (what stands off it is told nothing of).
    pub(crate) fn knows(&self, spot: Pos) -> bool {
        self.map.grid.nearest(spot, THERE).is_some()
    }

    /// How far `spot` stands from the nearest ground the walks reach, when that is within `reach` metres of it (None where no
    /// ground the walks reach lies so near: an island, a cellar behind a door that is no walk). What one search answers for every
    /// enemy about, where the way's end for each was a search of its own, most of a second each (six prey out of reach stood the
    /// party for six seconds, 2026-12-18).
    pub fn gap(&self, spot: Pos, reach: f64) -> Option<f64> {
        self.map.grid.nearest_of(spot, reach, |node| self.costs.get(&self.map.grid, node).is_some()).map(|(d, _)| d)
    }
}

/// The walks from `from` for `who` (None when the level has no map or the walker stands off it).
pub fn walks_from(player: &mut Player, who: &str, from: Pos) -> Result<Option<Walks>, BridgeError> {
    Ok(walks_from_each(player, who, &[from])?.pop().flatten())
}

/// The walks from each of `froms` for `who`, searched side by side: a search of a level takes most of a second, and a
/// fast travel weighed from every waypoint one after another stood the party for nine.
pub fn walks_from_each(player: &mut Player, who: &str, froms: &[Pos]) -> Result<Vec<Option<Walks>>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(vec![None; froms.len()]) };
    let jumps = super::jumps::in_company(player, who)?;
    let (drop_leap, company) = (super::jumps::drop_leap(player, who)?, super::jumps::company(player, who)?);
    let links = usable(player)?;
    let no_jump = player.travel.chart.no_jumps();
    let (shut, bars) = (kept_off(player, &map.grid), super::shut_bars(player, &map.grid));
    let found: Vec<Option<Costs>> = std::thread::scope(|scope| {
        let (grid, links, no_jump, shut, bars) = (&map.grid, &links, &no_jump, &shut, &bars);
        let searches: Vec<_> =
            froms.iter().map(|&from| scope.spawn(move || crate::map::route::costs(grid, from, links, Avoid { shut, no_jump, lips: &[], danger: &[], drop_leap, company, bars }, jumps))).collect();
        searches.into_iter().map(|search| search.join().ok().flatten()).collect()
    });
    Ok(found.into_iter().map(|costs| costs.map(|costs| Walks { map: map.clone(), costs: Arc::new(costs) })).collect())
}

/// The walks and jumps `who` makes itself from `from`, `most` metres of them at most (None when the level has no map or it stands off it).
pub(crate) fn walks_within(player: &mut Player, who: &str, from: Pos, most: f64) -> Result<Option<Walks>, BridgeError> {
    Ok(walks_within_each(player, who, &[from], most)?.pop().flatten())
}

/// [`walks_within`] from each of `froms`, searched side by side.
pub(crate) fn walks_within_each(player: &mut Player, who: &str, froms: &[Pos], most: f64) -> Result<Vec<Option<Walks>>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(vec![None; froms.len()]) };
    let (jumps, links, no_jump) = (leap(player, who)?, usable(player)?, player.travel.chart.no_jumps());
    let (shut, bars) = (kept_off(player, &map.grid), super::shut_bars(player, &map.grid));
    let found: Vec<Option<Costs>> = std::thread::scope(|scope| {
        let (grid, links, avoid) = (&map.grid, &links, Avoid { shut: &shut, no_jump: &no_jump, bars: &bars, ..Avoid::default() });
        let searches: Vec<_> = froms.iter().map(|&from| scope.spawn(move || crate::map::route::costs_within(grid, from, links, avoid, jumps, most))).collect();
        searches.into_iter().map(|search| search.join().ok().flatten()).collect()
    });
    Ok(found.into_iter().map(|costs| costs.map(|costs| Walks { map: map.clone(), costs: Arc::new(costs) })).collect())
}

/// A level's map and every way of it ([`every_way`]).
pub(crate) type EveryWay = (Arc<LevelMap>, Vec<Link>);

/// The map of the level `who` is on and every way of it the chart knows: its doors locked or not, its ladders burnt or not, every gap a
/// bridge may span. What a walk could ever come to, as against what one comes to now (None when the level has no map or the walker
/// stands off it).
pub(crate) fn every_way(player: &mut Player, who: &str) -> Result<Option<EveryWay>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(None) };
    let fixtures = &player.travel.chart.fixtures;
    Ok(Some((map, fixtures.links.iter().chain(&fixtures.gaps.0).cloned().collect())))
}

/// Where the map's way from `from` towards `to` ends for `who`, and how long a walk it is: what a walk to something
/// off the ground (up a tree, out on the water) comes to. None when the level has no map or no way sets out.
pub fn way_end(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<Option<(Pos, f64)>, BridgeError> {
    let end = |leg: &Leg| match leg {
        Leg::Walk(p) | Leg::Use(_, p) | Leg::Jump(p) => *p,
    };
    Ok(way(player, who, from, to)?.and_then(|way| way.legs.last().map(end).map(|last| (last, length(from, &way.legs)))))
}

/// The fewest cells of ground (half a metre each way) a walker reaches that stands in no pocket: 500 m2.
const POCKET: usize = 2000;

/// Whether `who`, standing at `from`, stands in a pocket: the walks from there reach hardly any ground (a ledge a jump
/// that failed left it on, the jumps off it banned a while). Nothing found out of reach from there is out of reach.
pub fn cramped(player: &mut Player, who: &str, from: Pos) -> Result<bool, BridgeError> {
    let Some(walks) = walks_from(player, who, from)? else { return Ok(false) };
    if walks.costs.reached() < POCKET {
        return Ok(true);
    }
    // (Ground of any size with no round trip to a waypoint the party has found is a pocket as well: a collapsed
    // corridor of the Underdark held the party for minutes, more than 500 m2 of it, shut off from every waypoint.)
    Ok(super::super::waypoint::round_trip(player, who, from, &walks)? == Some(false))
}

/// How much of a way's stretches is left to walk from `from`: from the one nearest it on. A door that leads elsewhere counts as the search for ways counts it, however far
/// off it sets its user down. (Counted as far as it leads, the village 187 m from the spiders' depths by the ladder out of them was "1,037 m, not the 187 m it was chosen
/// for", and a dozen stops above were left one after another, 2026-12-23.)
pub(super) fn left_of(from: Pos, legs: &[Leg]) -> f64 {
    let spot = |leg: &Leg| match leg {
        Leg::Walk(p) | Leg::Use(_, p) | Leg::Jump(p) => *p,
    };
    let here = (0..legs.len()).min_by(|&a, &b| super::apart(spot(&legs[a]), from).total_cmp(&super::apart(spot(&legs[b]), from)));
    let mut last = from;
    let stretch = |leg: &Leg| {
        let d = flat_distance(last, spot(leg));
        last = spot(leg);
        if matches!(leg, Leg::Use(..)) {
            d.min(f64::from(crate::map::route::PASSAGE_COST))
        } else {
            d
        }
    };
    here.map_or(0.0, |here| legs[here..].iter().map(stretch).sum())
}

/// The length of a way's stretches, walked from `from`.
pub(super) fn length(from: Pos, legs: &[Leg]) -> f64 {
    let ends = legs.iter().map(|leg| match leg {
        Leg::Walk(p) | Leg::Use(_, p) | Leg::Jump(p) => *p,
    });
    let (mut sum, mut last) = (0.0, from);
    for p in ends {
        // (A door that leads elsewhere counts as far as it sets its user down: counted as a few steps, a potion on the
        // floor below was picked up by way of a mushroom ring and back.)
        sum += flat_distance(last, p);
        last = p;
    }
    sum
}

/// How far is walked and jumped on a way from `from`, for the log: where a door, a hatch or a ladder sets its user down is not
/// counted (a cellar lies hundreds of metres off on the map: the way down one hatch was told as a walk of 1,205 m).
pub(super) fn on_the_ground(from: Pos, legs: &[Leg]) -> f64 {
    let (mut sum, mut last) = (0.0, from);
    for leg in legs {
        let (Leg::Walk(p) | Leg::Use(_, p) | Leg::Jump(p)) = leg;
        if !matches!(leg, Leg::Use(..)) {
            sum += flat_distance(last, *p);
        }
        last = *p;
    }
    sum
}

/// Whether a way on the map ends too far short of its target to be walked (walked, it would stop at the nearest ground
/// there is: the teleporter 758 m off did so), with the reason logged.
pub(super) fn too_far_short(name: &str, target: &str, short: f64) -> bool {
    let far = short > FAR_SHORT;
    if far {
        crate::log_info!(LOG, "{name}: the map's way ends {short:.0} m from {target}: no way on from here");
    }
    far
}

/// How much nearer its target a way past the traps must end than the way that keeps off them, in metres, to be the one taken.
const TRAP_GAIN: f64 = 6.0;

/// How near the end of a way that falls short a trap's spot is for the trap to be what cut it, in metres.
const TRAP_NEAR_END: f64 = 6.0;

/// The spots of the traps the ways keep off: those of the level's files (the plates and pits that set traps off), what sets off each
/// armed trap, and the ground that hurts now. (Lava is none of these: no way goes past it for want of another.)
pub(super) fn trap_spots(player: &Player) -> Vec<Kept> {
    player.travel.chart.fixtures.traps.iter().copied().chain(player.story.loot.traps.spots()).chain(player.story.ground.spots()).collect()
}

/// What the names of the things that set off a level's traps hold (in small letters: the game spells them in half a dozen ways, and only
/// "PressurePlate" and "GasPit" were known for what they are).
const PLATES: [&str; 3] = ["pressureplate", "pressure_plate", "gaspit"];

/// Where the level's traps are set off that the game does not call traps themselves (those it does are seen to by `loot::traps`, armed or not).
pub(super) fn plates(player: &Player, map: &LevelMap) -> Result<Vec<Pos>, BridgeError> {
    let ids = map.objects.iter().filter(|o| PLATES.iter().any(|w| o.name.to_ascii_lowercase().contains(w))).map(|o| o.id());
    let asks: Vec<Value> = ids.flat_map(|id| [json!({ "query": "IsTrap", "args": [id, null] }), json!({ "query": "GetPosition", "args": [id, null, null, null] })]).collect();
    let answers = player.bridge.batch(&asks)?;
    let spot = |a: &Value| (1..4).map(|k| a.pointer(&format!("/args/{k}")).and_then(Value::as_f64)).collect::<Option<Vec<f64>>>().map(|at| [at[0], at[1], at[2]]);
    Ok(answers.chunks(2).filter(|pair| pair[0].pointer("/args/1").and_then(Value::as_i64) != Some(1)).filter_map(|pair| spot(pair.get(1)?)).collect())
}

/// Whether a way that ends `past` m short of its target, past the traps, is taken for one that ends `kept` m short while
/// keeping off them: only where the one that keeps off them falls short of the target, and the other gets well nearer.
fn worth_the_traps(kept: f64, past: f64) -> bool {
    kept > DARK_SHORT && past + TRAP_GAIN <= kept
}

/// How long a way that keeps off the traps one led after the host is led before the one past them is looked for, and how much longer it is than that one to be left for it, in metres.
const LED_ROUND: f64 = 40.0;

/// How much longer, in metres, a way that keeps out of the light may be than the plain one: being seen costs whoever is led past watchers a walk of half a minute.
pub(super) const DARK_ROUND: f64 = 30.0;

/// Whether one led past watchers takes the plain way `lit` rather than `dark`, the one that keeps out of the light: it gets nearer, or the dark one leads far round. (To the door of
/// the Soft-Step trial's gem the dark way led out of the hall: Astarion broke down its door and walked about the corridors, 2026-12-27.)
pub(super) fn worth_the_light(from: Pos, dark: &Route, lit: &Route) -> bool {
    lit.short < dark.short || lit.short <= dark.short + DARK_SHORT && length(from, &lit.legs) + DARK_ROUND < length(from, &dark.legs)
}

/// The way for a step of the story's line (one that has to be done: no side matter, no exploring or hunting): where the way
/// that keeps off every trap ends short and another past them gets well nearer, the latter. A plate in a corridor two metres
/// wide is no wall for a party that has to go through, and the bot's own disarming walks were kept off it too: the party
/// stood at the end of a trial, shut in by the plate at its door, until the game was restarted and again.
#[allow(clippy::too_many_arguments)]
pub(super) fn past_traps(player: &mut Player, who: &str, map: &Arc<LevelMap>, (from, to): (Pos, Pos), name: &str, found: Route, danger: &[Pos], reach: f64) -> Result<Route, BridgeError> {
    // (One led after the host goes past them whatever the step is: the host is over there already. Behind a gas pit of the hag's lair no kit had disarmed, on a side matter, Lae'zel and Astarion
    // were led to its edge and back, held for walled off, and the host met Ethel alone: "characters not following each other fix it", the user, 2026-12-29.)
    let led = player.story.host().is_some_and(|host| !same(host, who));
    let line = led || player.story.current().is_some_and(|o| !o.optional && !matches!(o.goal, Goal::Explore | Goal::Hunt));
    // (Nor is one led far round them: 26 steps from the host, three spore vents between, Lae'zel was sent off on 486 m by the beach, and the party then by the map to have her back, 2026-12-29.)
    let round = led && length(from, &found.legs) > LED_ROUND;
    if found.short <= DARK_SHORT && !round {
        return Ok(found);
    }
    // (A way cut by a trap ends beside it: no trap by where this one ends, and the cut is something else's.)
    let end = found.legs.last().map_or(from, |leg| match leg {
        Leg::Walk(p) | Leg::Use(_, p) | Leg::Jump(p) => *p,
    });
    // (A trap the party has spotted is disarmed, side matter or not, where it is what cuts the way.)
    if let (Some(trap), Some(objective)) = (player.story.loot.traps.barring(end, TRAP_NEAR_END).map(str::to_string), player.story.current().map(|o| o.name)) {
        let own: Vec<Kept> = player.story.loot.traps.spots().collect();
        let off: Vec<Kept> = kept_off(player, &map.grid).into_iter().filter(|spot| !own.contains(spot)).collect();
        if way_to(player, who, map, from, to, &off, danger, reach)?.is_some_and(|past| worth_the_traps(found.short, past.short)) {
            player.story.loot.traps.bar(&trap, objective);
        }
    }
    // (No side matter goes past a trap. Ground that burns is nothing it is given up for: it burns out.)
    let mut traps = if line { trap_spots(player) } else { player.story.ground.spots().collect() };
    if led {
        traps.extend(harmed_spots(player));
    }
    if !round && !traps.iter().any(|(spot, _)| flat_distance(*spot, end) <= TRAP_NEAR_END) {
        return Ok(found);
    }
    let off: Vec<Kept> = kept_off(player, &map.grid).into_iter().filter(|spot| !traps.contains(spot)).collect();
    Ok(match way_to(player, who, map, from, to, &off, danger, reach)? {
        Some(past) if worth_the_traps(found.short, past.short) || round && past.short <= found.short.max(DARK_SHORT) && length(from, &past.legs) + LED_ROUND < length(from, &found.legs) => {
            crate::log_info!(LOG, "{name}: no way keeps off the traps: the way past them ends {:.0} m short, not {:.0}", past.short, found.short);
            past
        }
        _ => found,
    })
}

/// How often what the ways keep off is told of in the log at most.
const KEPT_NOTE_EVERY: Duration = Duration::from_secs(30);
/// How far from the walker what the ways keep off is told of, in metres.
const KEPT_NOTE_RANGE: f64 = 40.0;

/// Tells, once in a while, what the ways keep off near `from`, by what keeps it off: where a way ends far short, this is what
/// shows which of them shut it (a corridor cut at a trial's door stood the party for a quarter of an hour, and the log held
/// nothing to say what by).
pub(super) fn note_kept_off(player: &Player, name: &str, from: Pos) {
    thread_local! {
        static LAST: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
    }
    if !LAST.with(|last| last.get().is_none_or(|at| at.elapsed() >= KEPT_NOTE_EVERY)) {
        return;
    }
    LAST.with(|last| last.set(Some(std::time::Instant::now())));
    crate::log_info!(LOG, "{name}: kept off within {KEPT_NOTE_RANGE:.0} m: {}", kept_about(player, from));
}

/// What the ways are kept off about `from`, for the log.
pub(crate) fn kept_about(player: &Player, from: Pos) -> String {
    let near = |at: &Pos| flat_distance(*at, from) <= KEPT_NOTE_RANGE;
    let round = |at: &Pos| format!("[{:.0}, {:.0}, {:.0}]", at[0], at[1], at[2]);
    let chart = &player.travel.chart;
    let shut: Vec<String> = chart.shut.iter().filter(|(_, (at, _))| near(at)).map(|(id, (at, _))| format!("{} {}", id.split('_').take(3).collect::<Vec<_>>().join("_"), round(at))).collect();
    let level: Vec<String> = chart.fixtures.traps.iter().filter(|(at, _)| near(at)).map(|(at, _)| round(at)).collect();
    let armed: Vec<String> =
        player.story.loot.traps.armed_list().iter().filter(|(_, at)| near(at)).map(|(id, at)| format!("{} {}", id.split('_').take(3).collect::<Vec<_>>().join("_"), round(at))).collect();
    let turned: Vec<String> = player.story.turned.iter().filter(|(at, since)| near(at) && since.elapsed() < TURNED_AGE).map(|(at, _)| round(at)).collect();
    let harmed: Vec<String> = player.story.harmed.iter().filter(|(at, since)| near(at) && since.elapsed() < HARMED_AGE).map(|(at, _)| round(at)).collect();
    let walls = player.travel.walls.len();
    let (lava, hot, lost) =
        (player.story.lava.kept().filter(|(at, _)| near(at)).count(), player.story.ground.spots().filter(|(at, _)| near(at)).count(), chart.fixtures.lost.kept().filter(|(at, _)| near(at)).count());
    format!(
        "shut doors {shut:?}; level traps {level:?}; armed traps seen {armed:?}; turned-away spots {turned:?}; harmed spots {harmed:?}; {walls} walls learnt; \
         {lava} spots of lava, {hot} of ground that hurts now, {lost} of ground that is gone"
    )
}

/// The first climb of `legs`, walked from `from`, when `reach` metres of walking (and no jump) get to it.
pub(super) fn next_climb(legs: &[Leg], from: Pos, reach: f64) -> Option<(String, Pos)> {
    let (mut walked, mut last) = (0.0, from);
    for leg in legs {
        match leg {
            Leg::Walk(p) => {
                walked += flat_distance(last, *p);
                last = *p;
                if walked > reach {
                    return None;
                }
            }
            Leg::Use(ladder, far) => return Some((ladder.clone(), *far)),
            Leg::Jump(_) => return None,
        }
    }
    None
}

/// How many searches in a row for a way to one target may find only a way ending far short of it before the target is
/// taken to be out of reach (a way dropped for a jump that did not land is searched for afresh, and not held against it
/// at the first of them).
const FRUITLESS_SEARCHES: u32 = 3;

impl Chart {
    /// Whether the way just followed was dropped to be found afresh (a door that stays shut, a lock not picked, a jump not
    /// to be made): no hop on it then is no sign that nothing leads to its end.
    ///
    /// Only for the first few searches: a way dropped for a jump that did not land is found again, and where that search
    /// finds nothing but a way ending far short of the target, the third time is the last (the walker stood at the edge
    /// for forty seconds, searching again every three).
    pub(crate) fn finding_afresh(&self) -> bool {
        self.way.is_none() && self.fruitless.1 < FRUITLESS_SEARCHES
    }

    /// Notes that a search for a way to `target` found only one that ends too far short of it.
    pub(super) fn searched_in_vain(&mut self, target: &str) {
        self.fruitless = if self.fruitless.0 == target { (self.fruitless.0.clone(), self.fruitless.1 + 1) } else { (target.to_string(), 1) };
    }

    /// Notes that a search for a way to `target` found one worth walking.
    pub(super) fn searched_with_luck(&mut self, target: &str) {
        if self.fruitless.0 == target {
            self.fruitless.1 = 0;
        }
    }
}

/// How near a spot the map's ground must lie to be the ground there, in metres.
const SNAP: f64 = 0.75;

/// Whether the map's ground leads from `from` to `to` on foot, never farther than `most` metres from `from` on the way; None where it has no
/// ground at one of them, or a ladder, a climb or a gap stands by both.
pub(crate) fn afoot(player: &Player, from: Pos, to: Pos, most: f64) -> Option<bool> {
    let (fixtures, reach) = (&player.travel.chart.fixtures, flat_distance(from, to) + LINK_BY);
    let grid = &player.travel.chart.maps.peek(&fixtures.level)?.grid;
    let by = |l: &Link| [l.low, l.high].iter().all(|end| flat_distance(*end, from).min(flat_distance(*end, to)) <= LINK_BY) && flat_distance(l.low, l.high) <= reach + LINK_BY;
    let here = |at: Pos| grid.nearest(at, SNAP * 2.0).is_some();
    if !here(from) || !here(to) || fixtures.links.iter().chain(&fixtures.gaps.0).any(by) {
        return None;
    }
    Some(crate::map::route::joined_within(grid, from, to, most))
}

/// How near a ladder's or a gap's ends one stands to have come by it, in metres.
const LINK_BY: f64 = 4.0;

/// The spot of the map's ground at `at`, on its floor and away from the deadly spaces: None where there is none (off a ship's side,
/// through a hole in its deck). ([`super::clear`] looks for the ground farther about: of a spot over the water beside the docks' ship
/// it told the deck's, and one sent there drowned, 2026-12-16.)
pub(crate) fn ground(player: &Player, at: Pos) -> Option<Pos> {
    let grid = &player.travel.chart.maps.peek(&player.travel.chart.fixtures.level)?.grid;
    let spot = grid.position(grid.nearest(at, SNAP)?);
    (flat_distance(spot, at) <= SNAP && (spot[1] - at[1]).abs() <= SNAP && !grid.perilous(spot)).then_some(spot)
}

/// The map's ground within `reach` metres of `from` (height and all), away from its deadly spaces, one spot of it every `every` metres:
/// where one could set foot who does not walk there.
pub(crate) fn footholds(player: &Player, from: Pos, reach: f64, every: f64) -> Vec<Pos> {
    ground_about(player, from, reach, every).into_iter().filter(|at| !super::perilous(player, *at)).collect()
}

/// The same, the spots by a deadly space among them: for one who has business there.
pub(crate) fn ground_about(player: &Player, from: Pos, reach: f64, every: f64) -> Vec<Pos> {
    let Some(map) = player.travel.chart.maps.peek(&player.travel.chart.fixtures.level) else { return Vec::new() };
    let (east, north) = crate::map::grid::place_of(from[0], from[2]);
    let span = (reach / crate::map::grid::CELL).ceil() as i32;
    let step = (every / crate::map::grid::CELL).round().max(1.0) as usize;
    // (Always the same spots of the level, wherever one stands: what was asked of them can be told anew the next time. Counted from where the host stood they were others each time, and the
    // fires of a fight by the Ancient Forge, taken for lava, stayed on the map when they were out, the one way to the mithral shut by them, 2026-12-25.)
    let first = |at: i32| at - span + (-(at - span)).rem_euclid(step as i32);
    let mut found = Vec::new();
    for e in (first(east)..=east + span).step_by(step) {
        for n in (first(north)..=north + span).step_by(step) {
            for k in 0..map.grid.floors(e, n).len() {
                let at = map.grid.position((e, n, k as u8));
                let off = ((at[0] - from[0]).powi(2) + (at[1] - from[1]).powi(2) + (at[2] - from[2]).powi(2)).sqrt();
                if off <= reach {
                    found.push(at);
                }
            }
        }
    }
    found
}

/// How far apart the footholds told of lie, in metres.
pub(crate) const FOOTHOLDS: f64 = 1.5;

/// How many of the walk's cells at the head of `legs` the walker at `from` stands on already (each within
/// [`CELL_REACHED`] of it, on its floor).
pub(super) fn stood_on(legs: &[Leg], from: Pos) -> usize {
    legs.iter().take_while(|leg| matches!(leg, Leg::Walk(p) if flat_distance(*p, from) < CELL_REACHED && (p[1] - from[1]).abs() <= SAME_FLOOR)).count()
}

/// How far short of an enemy a way ends that gets to it no more than from where the walker stands.
const OUT_OF_WALKS: f64 = 3.0;

/// The spot `reach` metres along the map's way from `who` to `to` (a fight's walk nearer an enemy: round the corner
/// where the straight line is a wall); None when the level has no map, `who` stands off it, or the way starts with a
/// jump or a climb.
pub fn approach(player: &mut Player, who: &str, to: Pos, reach: f64) -> Result<Option<Pos>, BridgeError> {
    approached(player, who, to, reach, (true, OUT_OF_WALKS))
}

/// [`approach`] to where `to` can be shot at: the way may end as far as `short` metres from it.
pub(crate) fn approach_within(player: &mut Player, who: &str, to: Pos, reach: f64, short: f64) -> Result<Option<Pos>, BridgeError> {
    approached(player, who, to, reach, (true, short))
}

/// [`approach`] over the spots kept off too (where harm lay, where a way failed): for who has to get there whatever it costs. (Atop the brain a hundred such spots shut the Emperor's way
/// to the crown nine metres short of it, 2026-12-24.)
pub(crate) fn approach_anyhow(player: &mut Player, who: &str, to: Pos, reach: f64) -> Result<Option<Pos>, BridgeError> {
    approached(player, who, to, reach, (false, OUT_OF_WALKS))
}

/// [`approach`], round the spots kept off where `round` is set, by a way that ends at most `short` metres from it.
fn approached(player: &mut Player, who: &str, to: Pos, reach: f64, (round, short): (bool, f64)) -> Result<Option<Pos>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(None) };
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    let jumps = leap(player, who)?;
    let (links, shut, no_jump) = (usable(player)?, if round { kept_off(player, &map.grid) } else { Vec::new() }, player.travel.chart.no_jumps());
    let Some(found) = route_for(&map.grid, from, to, &links, Avoid { shut: &shut, no_jump: &no_jump, bars: &shut_bars(player, &map.grid), ..Avoid::default() }, jumps) else {
        return Ok(None);
    };
    if found.short > short {
        // (No walk gets to it: an enemy on a ledge, in the air. Walking about below it gets nowhere.)
        return Ok(None);
    }
    let (mut walked, mut last, mut spot) = (0.0, from, None);
    for p in found.legs.iter().take_while(|l| matches!(l, Leg::Walk(_))).map(end) {
        walked += flat_distance(last, p);
        if walked > reach {
            break;
        }
        (last, spot) = (p, Some(p));
    }
    Ok(spot)
}

/// The ladder (or climb) the map's way from `who` to `to` takes next, with where it comes out, when `reach` metres
/// of walking get to it: a fight's way to an enemy on another floor.
pub(crate) fn climb_towards(player: &mut Player, who: &str, to: Pos, reach: f64) -> Result<Option<(String, Pos)>, BridgeError> {
    let Some(map) = ready(player, who)? else { return Ok(None) };
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    let jumps = leap(player, who)?;
    // (By the ladders that stand still: both of the lone duergar's house were smashed in the fight, and four of the party ordered themselves down them for eight rounds, the last of the
    // enemies at their foot, 2026-12-27.)
    let (links, shut, no_jump) = (usable(player)?, kept_off(player, &map.grid), player.travel.chart.no_jumps());
    let Some(found) = route_for(&map.grid, from, to, &links, Avoid { shut: &shut, no_jump: &no_jump, bars: &shut_bars(player, &map.grid), ..Avoid::default() }, jumps) else {
        return Ok(None);
    };
    Ok(next_climb(&found.legs, from, reach))
}

/// How near the farthest spot in a straight line is, in metres, for one farther along the way to be looked for.
const NEAR_BEND: f64 = 13.0;
/// How far along the way one order goes round its bends at the most, and how much farther than the spot in a straight line at the least, in metres of walk.
const ROUND_BENDS: (f64, f64) = (20.0, 3.0);
/// How wide of the cells of such a stretch nothing is that ways keep off, in metres: the engine finds its own path along it, and may cut its corners.
const CLEAR_OF: f64 = 4.0;

/// Where the walk along `walk` (the cells of the way ahead, in order) is ordered to from `from`: `spot`, the farthest of them in a straight line, or a cell farther on round the bends, to
/// which the engine finds the same path by itself, no other ground being shorter. (On winding ground the line ended a few metres on: two orders in five came less than half a second after the
/// one before, and the walker lost its pace at each, 2026-12-28: "make walking as efficient as possible", the user.) Only where nothing the ways keep off lies by the stretch.
pub(super) fn on_along(player: &mut Player, grid: &Grid, from: Pos, walk: &[Pos], spot: Pos) -> Result<Pos, BridgeError> {
    let straight = flat_distance(from, spot);
    // (A step or two is no walk the game starts: the cell of the way a few metres on is made for, where the game's own path leads round to it.)
    let least = || if straight < LEAST_ORDER { walk.iter().find(|p| flat_distance(**p, from) >= LEAST_ORDER).copied().unwrap_or(spot) } else { spot };
    let within = strides(from, walk).iter().take_while(|along| **along <= ROUND_BENDS.0).count();
    if straight >= NEAR_BEND || !player.travel.chart.watchers.is_empty() || player.state.in_combat() || within == 0 {
        return Ok(least());
    }
    let off = kept_off(player, grid);
    let clear = clear_cells(&walk[..within], &off);
    let farther = strides(from, &walk[..clear]).last().copied().unwrap_or(0.0) >= straight + ROUND_BENDS.1;
    let Some(&far) = walk[..clear].last().filter(|_| farther) else { return Ok(least()) };
    // (Nor by a drop that kills: there the cells of the way are kept to.)
    let deadly = |p: &Pos| grid.perilous(*p) || player.travel.chasms.iter().any(|c| flat_distance(*c, *p) < ROUND_BENDS.0);
    if walk[..clear].iter().any(deadly) || flat_distance(from, far) < LEAST_ORDER || super::doors::walled(player, from, far) || super::barred(player, from, far)?.is_some() {
        return Ok(least());
    }
    Ok(far)
}

/// How far along `walk` from `from` each of its cells is, in metres of walk.
fn strides(from: Pos, walk: &[Pos]) -> Vec<f64> {
    let (mut sum, mut last) = (0.0, from);
    walk.iter()
        .map(|p| {
            sum += flat_distance(last, *p);
            last = *p;
            sum
        })
        .collect()
}

/// How many cells of `walk`, from its first, have none of the spots `off` by them (within [`CLEAR_OF`] beyond what each is kept off by).
fn clear_cells(walk: &[Pos], off: &[Kept]) -> usize {
    let by = |p: &Pos| off.iter().any(|(spot, berth)| (spot[1] - p[1]).abs() < SAME_FLOOR && flat_distance(*spot, *p) < berth + CLEAR_OF);
    walk.iter().take_while(|p| !by(p)).count()
}

/// How far to either side of a fenced line no way goes, in metres: wider across than the longest jump, so that none leaps it.
const FENCE_BERTH: f64 = 3.0;

/// The spots along the lines the objective pursued now is fenced by (see `Objective::fenced`), on every floor the map has under them: no
/// way crosses there, on foot or by a jump. (The way to Moonrise's docks, where the freed prisoners waited, was planned out by the
/// towers' gate and round by the road: the party left the towers' ground, and the cult killed all seven, 2026-12-20.)
pub(super) fn fence(player: &Player, grid: &Grid) -> Vec<Kept> {
    let Some(o) = player.story.current().filter(|o| !o.fenced.is_empty()) else { return Vec::new() };
    let mut spots = Vec::new();
    for line in o.fenced {
        for at in crate::map::barrier::along(*line) {
            let (east, north) = crate::map::grid::place_of(at[0], at[2]);
            spots.extend(grid.floors(east, north).iter().map(|floor| ([at[0], f64::from(*floor), at[2]], FENCE_BERTH)));
        }
    }
    spots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_in_the_dark_is_taken_unless_it_leads_far_round_or_ends_farther_off() {
        let way = |east: f64, short: f64| Route { legs: vec![Leg::Walk([east, 0.0, 0.0])], short };
        let from = [0.0, 0.0, 0.0];
        assert!(!worth_the_light(from, &way(40.0, 0.5), &way(20.0, 0.5)), "twenty metres more to stay unseen");
        assert!(worth_the_light(from, &way(120.0, 0.5), &way(20.0, 0.5)), "out of the hall and round");
        assert!(worth_the_light(from, &way(10.0, 9.0), &way(20.0, 0.5)), "the dark way ends short");
    }

    #[test]
    fn the_cells_a_walker_stands_on_are_done_with_so_the_door_after_them_is_next() {
        // The last cell of the walk is a door's own, half a metre off: the door is what is taken, not a step to it.
        let legs = [Leg::Walk([0.4, 0.0, 0.0]), Leg::Walk([0.9, 0.1, 0.0]), Leg::Walk([3.0, 0.0, 0.0]), Leg::Use("door".into(), [3.0, -20.0, 0.0])];
        assert_eq!(stood_on(&legs, [0.0, 0.0, 0.0]), 2, "the two within a metre");
        assert_eq!(stood_on(&legs[2..], [2.9, 0.0, 0.0]), 1);
        assert!(matches!(legs[2 + stood_on(&legs[2..], [2.9, 0.0, 0.0])], Leg::Use(..)), "and the door is next");
        assert_eq!(stood_on(&legs, [0.0, 4.0, 0.0]), 0, "nor those on another floor");
        assert_eq!(stood_on(&[Leg::Jump([0.2, 0.0, 0.0])], [0.0, 0.0, 0.0]), 0, "a jump is made, not stood on");
    }

    #[test]
    fn a_way_past_the_traps_is_taken_only_where_it_gets_well_nearer() {
        assert!(worth_the_traps(13.0, 0.2), "a corridor shut by a plate, the way past it reaches the door");
        assert!(!worth_the_traps(2.0, 0.0), "the way that keeps off them gets there");
        assert!(!worth_the_traps(13.0, 9.0), "hardly nearer: not worth the risk");
        assert!(worth_the_traps(104.0, 1.5));
    }

    #[test]
    fn an_order_goes_round_a_bend_as_far_as_nothing_is_kept_off_by_it() {
        let walk = [[4.0, 0.0, 0.0], [8.0, 0.0, 0.0], [8.0, 0.0, 6.0], [8.0, 0.0, 12.0]];
        assert_eq!(strides([0.0, 0.0, 0.0], &walk), [4.0, 8.0, 14.0, 20.0]);
        assert_eq!(clear_cells(&walk, &[]), 4);
        assert_eq!(clear_cells(&walk, &[([8.0, 0.0, 14.0], 1.5)]), 3, "a trap by the last of them");
        assert_eq!(clear_cells(&walk, &[([8.0, 9.0, 12.0], 1.5)]), 4, "one on the floor above");
        assert_eq!(clear_cells(&walk, &[([4.0, 0.0, 1.0], 1.5)]), 0);
    }

    #[test]
    fn what_the_way_ahead_passes_is_on_the_way_and_what_lies_behind_is_not() {
        let way = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [20.0, 0.0, 0.0], [30.0, 0.0, 0.0]];
        let from = [11.0, 0.0, 0.0];
        assert!(passes(&way, from, [22.0, 0.0, 6.0], 8.0), "beside the way ahead");
        assert!(!passes(&way, from, [0.0, 0.0, 6.0], 8.0), "behind the walker: no turning back for it");
        assert!(!passes(&way, from, [22.0, 7.0, 0.0], 8.0), "on another storey");
        assert!(!passes(&[], from, [11.0, 0.0, 0.0], 8.0));
    }

    #[test]
    fn a_search_that_finds_nothing_worth_walking_is_made_afresh_only_a_few_times() {
        let mut chart = Chart::default();
        assert!(chart.finding_afresh(), "no way and nothing searched yet: a way dropped, to be found again");
        for _ in 0..FRUITLESS_SEARCHES - 1 {
            chart.searched_in_vain("explore [1, 2, 0]");
            assert!(chart.finding_afresh());
        }
        chart.searched_in_vain("explore [1, 2, 0]");
        assert!(!chart.finding_afresh(), "the last search came to nothing too: the target is out of reach");
        chart.searched_with_luck("another target");
        assert!(!chart.finding_afresh(), "a way found to another target says nothing of this one");
        chart.searched_in_vain("another target");
        assert!(chart.finding_afresh(), "a target of its own starts its own count");
        chart.searched_with_luck("another target");
        chart.searched_in_vain("explore [1, 2, 0]");
        assert!(chart.finding_afresh(), "and a way found worth walking starts the count again");
    }

    #[test]
    fn a_walk_s_length_counts_a_door_that_leads_elsewhere_as_far_as_it_leads() {
        let legs = [Leg::Walk([3.0, 0.0, 0.0]), Leg::Use("door".into(), [500.0, 0.0, 0.0]), Leg::Walk([504.0, 0.0, 0.0])];
        assert_eq!(length([0.0, 0.0, 0.0], &legs), 504.0);
        assert_eq!(length([0.0, 0.0, 0.0], &[]), 0.0);
        assert!(on_the_ground([0.0, 0.0, 0.0], &legs) < 10.0, "the way through the ring is no walk");
    }

    #[test]
    fn what_is_left_of_a_way_shrinks_as_it_is_walked_however_far_its_door_leads() {
        let legs = [Leg::Walk([10.0, 0.0, 0.0]), Leg::Walk([20.0, 0.0, 0.0]), Leg::Use("door".into(), [900.0, 0.0, 0.0]), Leg::Walk([930.0, 0.0, 0.0])];
        let start = left_of([0.0, 0.0, 0.0], &legs);
        let on = left_of([19.0, 0.0, 0.0], &legs);
        let through = left_of([901.0, 0.0, 0.0], &legs);
        assert!(on < start && through < on, "{start} {on} {through}");
        assert!(start < 120.0, "{start}: the door leads 880 m off, which nobody walks");
        assert_eq!(left_of([0.0, 0.0, 0.0], &[]), 0.0);
    }

    #[test]
    fn the_first_drop_of_a_way_is_found() {
        let legs = [Leg::Walk([3.0, 5.0, 0.0]), Leg::Jump([6.0, 4.9, 0.0]), Leg::Walk([8.0, 4.9, 0.0]), Leg::Jump([11.0, 1.5, 0.0]), Leg::Walk([14.0, 1.5, 0.0])];
        assert_eq!(first_drop([0.0, 5.0, 0.0], &legs), Some(([8.0, 4.9, 0.0], [11.0, 1.5, 0.0])), "a jump across a gap is no drop, the one down 3.4 m is");
        assert_eq!(first_drop([0.0, 5.0, 0.0], &legs[..3]), None);
        let door = [Leg::Walk([3.0, 5.0, 0.0]), Leg::Use("door".into(), [300.0, 5.0, 40.0]), Leg::Walk([303.0, 5.0, 40.0])];
        assert_eq!(first_drop([0.0, 5.0, 0.0], &door), Some(([3.0, 5.0, 0.0], [300.0, 5.0, 40.0])), "a door that sets its user down elsewhere is one way");
        assert_eq!(first_drop([0.0, 5.0, 0.0], &[Leg::Walk([3.0, 5.0, 0.0]), Leg::Use("ladder".into(), [3.0, 9.0, 1.0])]), None, "a ladder up is no passage");
        assert_eq!(first_drop([0.0, 5.0, 0.0], &[]), None);
    }

    #[test]
    fn a_turned_back_spot_is_kept_clear_of_all_round() {
        let spots: Vec<Pos> = around([10.0, 2.0, 10.0]).collect();
        assert!(spots.contains(&[10.0, 2.0, 10.0]) && spots.contains(&[15.0, 2.0, 10.0]) && spots.contains(&[10.0, 2.0, 5.0]));
        assert!(!spots.contains(&[14.0, 2.0, 14.0]), "a disc, not a square");
    }

    #[test]
    fn a_place_that_harms_is_kept_clear_of_far_and_wide() {
        let spots: Vec<Pos> = wide([10.0, 2.0, 10.0]).collect();
        assert!(spots.contains(&[10.0, 2.0, 10.0]) && spots.contains(&[24.0, 2.0, 10.0]) && spots.contains(&[10.0, 2.0, -4.0]));
        assert!(!spots.contains(&[22.0, 2.0, 22.0]), "a disc, not a square");
        // Two metres apart, each keeping off a metre and a half round it: no gap a walk could go through.
        assert!(spots.iter().all(|s| (s[0] - 10.0).rem_euclid(2.0) == 0.0 && (s[2] - 10.0).rem_euclid(2.0) == 0.0));
    }

    #[test]
    fn a_climb_within_reach_is_the_next_to_take() {
        let legs = [Leg::Walk([3.0, 0.0, 0.0]), Leg::Use("ladder".into(), [3.0, 8.0, 0.0]), Leg::Walk([5.0, 8.0, 0.0])];
        assert_eq!(next_climb(&legs, [0.0, 0.0, 0.0], 4.0), Some(("ladder".to_string(), [3.0, 8.0, 0.0])));
        assert_eq!(next_climb(&legs, [0.0, 0.0, 0.0], 2.0), None, "the walk to it is more than is left");
        assert_eq!(next_climb(&[Leg::Walk([1.0, 0.0, 0.0]), Leg::Jump([6.0, 0.0, 0.0])], [0.0, 0.0, 0.0], 9.0), None);
    }
}
