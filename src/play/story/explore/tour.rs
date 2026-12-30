//! The order in which what is left of a land's ground, and what stands and lies on it, is walked to.
//!
//! The nearest first was how it went, and a party that goes for the nearest leaves a pocket behind it at every turn, to be come back for from the other end: on
//! the Nautiloid, seven of whose walks were of a hundred metres and more, one of them back over the whole ship; and what lay more than ten metres off the way was
//! left for a second round of the land once its ground was seen ("a lot of back and forth fix it, i want overall exploration to be as efficient as possible", the
//! user, 2026-12-23). So the nearest dozen of what is left, ground, chests, things lying about and levers alike, are put in the order that makes the walk through
//! all of them the shortest, by the walks between them and not the straight lines, and the first of that order is walked to; there the next dozen are looked at.

use std::collections::BTreeMap;
use std::time::Instant;

use super::*;
use crate::log_debug;
use crate::play::story::chart;
use crate::play::story::loot::about::{go_after, to_be_had, Had};
use crate::play::story::walkthrough::progress::revisiting;

/// How many places of a stretch are put in order at a time (every order of them is weighed: twice the work for each one more).
const STRETCH_OF: usize = 12;
/// How many things that are not gone after once looked at are passed over in one step.
const PASSED_OVER: usize = 12;
/// How near one another two places are one stop, in metres, and how far apart in height at most.
const ONE_STOP: (f64, f64) = (8.0, 3.0);
/// How far beyond the farthest of the stretch the walks between its places are looked for, in metres.
const ROUND_IT: f64 = 40.0;
/// The longest walk between two of them that is looked for, in metres: a search that far takes a moment.
const BETWEEN: f64 = 300.0;
/// How long a walk between two places is taken to hold (a door opened since, a bridge lowered, makes it another).
const HOLDS: Duration = Duration::from_secs(180);
/// How much of the walk to the first of an order counts once more: of two orders about as long, the one that begins at hand.
const AT_HAND_FIRST: f64 = 0.05;
/// The unseen ground the nearest-first walk takes up: none more than this far off by any way (the rest is left for a later pass,
/// so the party does not cross the map for one tile and back for the next).
const NEAREST_CAP: f64 = 350.0;
/// How many times nearer than the next of a guide's places unseen ground must be to be walked to first.
const SWEEP: f64 = 2.0;
/// How much shorter, at least, the walk to a guide's place elsewhere must be for the area toured to be left for it.
const ELSEWHERE: f64 = 50.0;
/// How much farther than unseen ground the next of a guide's places may be and still be walked to first, in metres: a
/// longer walk past ground not yet seen is a walk back for it later.
const PAST_UNSEEN: f64 = 45.0;
/// How much farther, in metres, the walks to two of the guide's places may differ and still be as near as one another (the
/// guide's order then says which is first).
const TIE: f64 = 10.0;

/// How long a walk a journey by the map counts as, in metres, besides the walk from the waypoint: it is not made for less.
const JOURNEY: f64 = 200.0;

/// How far a party that plays for its quests walks for a thing lying loose, in metres: from farther off it is had as the ground about it is come by. (A logbook was gone for through the temple's
/// stairs, 120 m, and the party came straight back up them: "no wasted moevements must be made", the user, 2026-12-29.)
const LOOSE_TRIP: f64 = 45.0;

/// What the party stops for.
#[derive(Debug, Clone, PartialEq)]
enum Stop {
    /// ground not seen yet
    Ground(Tile),
    /// something to be had
    Thing(Had, String),
    /// a lever, a switch or a button to try
    Tool(String),
}

/// One place to walk to.
#[derive(Debug, Clone, PartialEq)]
struct Place {
    /// what for
    stop: Stop,
    /// where it is
    at: Pos,
    /// how long the walk there is from where the party stands, or what a journey by the map to the waypoint nearest it comes to where that is the shorter way
    walk: f64,
    /// how long the walk there is on foot
    on_foot: f64,
}

/// What comes next of a tour.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Next {
    /// this ground, that long a walk off
    Ground(Tile, f64),
    /// the party goes after something on the way
    Errand(String),
}

/// The walks between places, kept from one stop to the next.
#[derive(Debug, Clone, Default)]
pub(super) struct Between {
    /// the level they are of, and since when they are kept
    of: Option<(String, Instant)>,
    /// how long each is, by the two places (the lesser first)
    walks: BTreeMap<([i32; 3], [i32; 3]), f64>,
}

/// A place's spot to the metre: what its walks are kept by.
fn spot_key(at: Pos) -> [i32; 3] {
    at.map(|c| c.round() as i32)
}

/// Two places' key, whichever way the walk goes.
fn pair(a: Pos, b: Pos) -> ([i32; 3], [i32; 3]) {
    let (a, b) = (spot_key(a), spot_key(b));
    (a.min(b), a.max(b))
}

/// The nearest [`STRETCH_OF`] stops among `places` (sorted by the walk there): those a few steps from one another are one, the nearest of them named for it.
/// With them, whatever of `places` is not of the stretch.
fn stretch(places: &[Place]) -> (Vec<&Place>, Vec<&Place>) {
    let (mut stops, mut beyond): (Vec<&Place>, Vec<&Place>) = (Vec::new(), Vec::new());
    for place in places {
        let beside = |s: &&Place| flat_distance(s.at, place.at) <= ONE_STOP.0 && (s.at[1] - place.at[1]).abs() <= ONE_STOP.1 && (s.walk - place.walk).abs() <= 2.0 * ONE_STOP.0;
        match () {
            () if stops.iter().any(beside) => {}
            () if stops.len() < STRETCH_OF => stops.push(place),
            () => beyond.push(place),
        }
    }
    (stops, beyond)
}

/// Which of a stretch's places is walked to first, so that the walk through all of them is the shortest: `first` the walks to each from here, `between` those from
/// one to another, `after` what is walked from each to the nearest of what is left beyond the stretch, where the walk ends there. None of an empty stretch.
fn first_of(first: &[f64], between: &[Vec<f64>], after: &[f64]) -> Option<usize> {
    let n = first.len();
    if n == 0 {
        return None;
    }
    // (`left[seen][at]`: the shortest walk through all not in the set `seen` from `at`, one of it.)
    let full = (1usize << n) - 1;
    let mut left = vec![vec![f64::INFINITY; n]; full + 1];
    left[full].copy_from_slice(after);
    for seen in (1..full).rev() {
        for at in (0..n).filter(|at| seen & (1 << at) != 0) {
            left[seen][at] = (0..n).filter(|to| seen & (1 << to) == 0).map(|to| between[at][to] + left[seen | (1 << to)][to]).fold(f64::INFINITY, f64::min);
        }
    }
    (0..n).min_by(|&a, &b| {
        let whole = |i: usize| first[i] * (1.0 + AT_HAND_FIRST) + left[1 << i][i];
        whole(a).total_cmp(&whole(b))
    })
}

/// The walks between `stops`, those not known yet looked for on the map now.
fn between(player: &mut Player, who: &str, level: &str, stops: &[&Place]) -> Result<Vec<Vec<f64>>, BridgeError> {
    let kept = &mut player.story.explore.between;
    if kept.of.as_ref().is_none_or(|(of, since)| of != level || since.elapsed() > HOLDS) {
        *kept = Between { of: Some((level.to_string(), Instant::now())), walks: BTreeMap::new() };
    }
    let known = |walks: &BTreeMap<([i32; 3], [i32; 3]), f64>, a: &Place, b: &Place| spot_key(a.at) == spot_key(b.at) || walks.contains_key(&pair(a.at, b.at));
    // (One search tells the walks from a place to all the others: only from those whose walks are not all known by a search before it.)
    let mut from: Vec<Pos> = Vec::new();
    let mut searched: Vec<usize> = Vec::new();
    for (i, a) in stops.iter().enumerate() {
        if stops.iter().enumerate().any(|(j, b)| i != j && !searched.contains(&j) && !known(&kept.walks, a, b)) {
            from.push(a.at);
            searched.push(i);
        }
    }
    let most = (2.0 * stops.iter().map(|s| s.walk).fold(0.0, f64::max) + ROUND_IT).min(BETWEEN);
    // (Where no walk that long joins two: longer than that.)
    let apart = |a: &Place, b: &Place| most + flat_distance(a.at, b.at);
    if !from.is_empty() {
        let began = Instant::now();
        let found = chart::walks_within_each(player, who, &from, most)?;
        let spots: Vec<Pos> = stops.iter().map(|s| s.at).collect();
        for (&i, walks) in searched.iter().zip(&found) {
            let to = walks.as_ref().map_or_else(|| vec![None; spots.len()], |walks| walks.to(&spots));
            for (b, walk) in stops.iter().zip(to) {
                let walk = walk.unwrap_or_else(|| apart(stops[i], b));
                player.story.explore.between.walks.entry(pair(stops[i].at, b.at)).and_modify(|w| *w = w.min(walk)).or_insert(walk);
            }
        }
        log_debug!(LOG, "the walks between {} places were looked for from {} of them in {} ms", stops.len(), from.len(), began.elapsed().as_millis());
    }
    let walks = &player.story.explore.between.walks;
    Ok(stops.iter().map(|a| stops.iter().map(|b| if spot_key(a.at) == spot_key(b.at) { 0.0 } else { walks.get(&pair(a.at, b.at)).copied().unwrap_or_else(|| apart(a, b)) }).collect()).collect())
}

/// What is walked to next in `level` from `from`, of the ground `open` and of what is to be had or tried still, clear of `dangers` and of the ground `closed` off; None
/// where nothing of it is a walk of [`TRIP`] off (see [`Explorer::next_of_tour`] then).
pub(super) fn next(player: &mut Player, who: &str, name: &str, level: &str, from: Pos, open: &[Tile], (dangers, closed): (&[Pos], &[[f64; 6]])) -> Result<Option<Next>, BridgeError> {
    let clear = |at: Pos| !dangers.iter().any(|d| flat_distance(*d, at) < CLEAR) && !within(closed, at);
    let mut stops: Vec<(Stop, Pos)> = open.iter().map(|t| (Stop::Ground(*t), t.spot)).collect();
    // (Back in a land for an area alone, the party picks up nothing by the way. Nor does a Dark Urge's, which is there for the foes: a chest chosen here was let go of by the
    // looting's upkeep (`loot::keep`) each time, chosen again, and after fifteen seconds of standing the whole colony was given up as explored, 2026-12-24.)
    let had = if revisiting(player, level) || player.story.lead.urge { Vec::new() } else { to_be_had(player, who)? };
    stops.extend(had.into_iter().filter(|(_, _, at)| clear(*at)).map(|(kind, thing, at)| (Stop::Thing(kind, thing), at)));
    let tried = player.story.explore.stood_by.get(level);
    let tools = player.story.explore.tools.iter().filter(|(of, _)| of == level).flat_map(|(_, all)| all).filter(|(id, at)| !tried.is_some_and(|t| t.contains(id)) && clear(*at));
    stops.extend(tools.map(|(id, at)| (Stop::Tool(id.clone()), *at)));
    let spots: Vec<Pos> = stops.iter().map(|(_, at)| *at).collect();
    let Some(walks) = chart::walks_to(player, who, from, &spots)? else { return Ok(None) };
    let ship = crate::play::story::loot::touch::everything_on(level);
    // (With a waypoint by it, a place is no farther than that and a journey: 627 m were walked to a chest from the smugglers' hideout, others nearer it by the map left behind, 2026-12-29.)
    let from_waypoints = if player.story.explore.everywhere { crate::play::story::waypoint::nearest_to_each(player, who, &spots)? } else { vec![None; spots.len()] };
    let on_foot: Vec<Option<f64>> = walks;
    let walks: Vec<Option<f64>> = on_foot
        .iter()
        .zip(&from_waypoints)
        .map(|(walk, by_map)| {
            let journey = |walk: &f64| by_map.as_ref().filter(|(_, then)| crate::play::story::waypoint::worth_it(player, *walk, *then)).map(|(_, then)| then + JOURNEY);
            walk.map(|walk| journey(&walk).unwrap_or(walk))
        })
        .collect();
    let explorer = &player.story.explore;
    let quests = player.story.lead.quests;
    // (A guide's place farther off is weighed with what is at hand where all of a land is to be seen: gone for only once nothing was within 140 m, the nearest first, the apothecary's ledger
    // was left for a hole in the forest, 147 m off, and come back for over 116 m: "help reduce wasted movements", the user, 2026-12-29.)
    let far = |t: &Tile, walk: f64| {
        explorer.everywhere && walk <= FAR_TRIP && explorer.route.contains_key(&(t.key[0], t.key[1])) && !explorer.unreached.1.contains(&t.key) && worth_walking(Some(level), open, t, walk, true)
    };
    let taken = |stop: &Stop, walk: f64| match stop {
        _ if explorer.leftovers && !ship && walk > super::regions::LEFT_TRIP => false,
        Stop::Tool(_) if quests && !ship => walk <= super::tinker::TOOL_TRIP,
        Stop::Thing(Had::Loose, _) if quests && !ship => walk <= LOOSE_TRIP,
        // (Bare ground far off is no trip of its own where a guide tells what the land holds, nor is a mere way in: what it leads into has places of its own.)
        Stop::Ground(t) if explorer.everywhere && !ship && !explorer.route.is_empty() && !guide::guided(t.key) => walk <= BARE_TRIP,
        Stop::Ground(t) => {
            ship || walk <= TRIP
                && (explorer.everywhere && worth_walking(Some(level), open, t, walk, true)
                    || explorer.route.is_empty()
                    || guide::guided(t.key) && !guide::a_way_in(level, t.key)
                    || walk <= GROUND_TRIP)
                || far(t, walk)
        }
        _ => ship || walk <= TRIP,
    };
    let mut places: Vec<Place> = stops
        .into_iter()
        .zip(walks.into_iter().zip(on_foot))
        .filter_map(|((stop, at), (walk, on_foot))| walk.zip(on_foot).filter(|(walk, _)| taken(&stop, *walk)).map(|(walk, on_foot)| Place { stop, at, walk, on_foot }))
        .collect();
    places.sort_by(|a, b| a.walk.total_cmp(&b.walk));
    // (What is not gone after once it is looked at, somebody standing by it, is passed over there and then: a step for each was eight seconds of standing before
    // the chapel's dozen, 2026-12-23.)
    for _ in 0..PASSED_OVER {
        let (stops, beyond) = stretch(&places);
        let between = between(player, who, level, &stops)?;
        let first: Vec<f64> = stops.iter().map(|s| s.walk).collect();
        let after: Vec<f64> = stops.iter().map(|s| beyond.iter().map(|b| flat_distance(s.at, b.at)).min_by(f64::total_cmp).unwrap_or(0.0)).collect();
        let Some(place) = first_of(&first, &between, &after).map(|i| stops[i].clone()) else { return Ok(None) };
        let about = stops_told(stops.len(), beyond.len());
        match &place.stop {
            Stop::Ground(tile) => {
                let told = |s: &&Place| {
                    format!("{} {:.0} m", if let Stop::Ground(t) = &s.stop { guide::name(level, t.key).unwrap_or_else(|| format!("{:?}", t.spot.map(f64::round))) } else { "a thing".into() }, s.walk)
                };
                log_debug!(LOG, "{name}: the {about} stops about, by the walk: {}", stops.iter().map(told).collect::<Vec<_>>().join("; "));
                return Ok(Some(Next::Ground(*tile, place.on_foot)));
            }
            Stop::Thing(kind, thing) => {
                if go_after(player, who, *kind, thing, place.at)? {
                    log_info!(LOG, "{name}: on to {thing} ({:.0} m walk), next of the {about} stops about", place.walk);
                    return Ok(Some(Next::Errand(format!("{name}: after something on the way"))));
                }
            }
            Stop::Tool(id) => {
                log_info!(LOG, "{name}: on to {id} ({:.0} m walk), to try it, next of the {about} stops about", place.walk);
                player.story.explore.tool = Some((id.clone(), Instant::now()));
                return Ok(Some(Next::Errand(format!("{name}: on to something to try"))));
            }
        }
        places.retain(|p| *p != place);
    }
    Ok(Some(Next::Errand(format!("{name}: after something on the way"))))
}

/// How many stops there are, told with how many places lie beyond them.
fn stops_told(stops: usize, beyond: usize) -> String {
    if beyond == 0 {
        stops.to_string()
    } else {
        format!("{stops} nearest (of {} more)", beyond)
    }
}

/// The tile of `open` the shortest walk leads to (`walks` in the same order), with that walk.
pub(super) fn nearest(open: &[Tile], walks: &[Option<f64>]) -> Option<(Tile, f64)> {
    open.iter().zip(walks).filter_map(|(t, w)| w.filter(|w| *w <= NEAREST_CAP).map(|w| (*t, w))).min_by(|a, b| a.1.total_cmp(&b.1))
}

impl Explorer {
    /// The spot of `open` (their walks in `walks`) to go to next: the nearest by the walk of the area toured, else of the
    /// guide's places; but unseen ground much nearer than that is swept on the way, not left to be come back for.
    pub(super) fn next_of_tour(&self, open: &[Tile], walks: &[Option<f64>], whole: &[Option<f64>]) -> Option<(Tile, f64)> {
        // (The guide's places first, the nearest by the walk and not the next of the guide's own order: that order wanders
        // from one part of a land to another and back, and followed to the letter it walked the party 200 and 300 metres
        // between places of the same two or three areas, over and over. The area toured is finished before the next is
        // begun unless a place elsewhere is much nearer; the guide's order only settles between places about as far.)
        let level = self.tiles.as_ref().map(|(of, _)| of.as_str());
        let on_route: Vec<(usize, Tile, f64)> = open
            .iter()
            .zip(whole)
            .filter_map(|(t, walk)| {
                let at = self.route.get(&(t.key[0], t.key[1]))?;
                let walk = walk.filter(|walk| *walk <= FAR_TRIP && !self.unreached.1.contains(&t.key) && worth_walking(level, open, t, *walk, self.everywhere))?;
                Some((*at, *t, walk))
            })
            .collect();
        let nearest_place = |keep: &dyn Fn(&Tile) -> bool| on_route.iter().filter(|(_, t, _)| keep(t)).min_by_key(|(at, _, walk)| ((walk / TIE).floor() as i64, *at)).copied();
        let here = nearest_place(&|t| self.area.is_some() && self.area_of(t.key) == self.area.as_deref());
        let any = nearest_place(&|_| true);
        let pick = match (here, any) {
            (Some(here), Some(any)) if here.2 - any.2 > ELSEWHERE => Some(any),
            (here, any) => here.or(any),
        };
        if let Some((_, tile, walk)) = pick {
            return Some((tile, walk));
        }
        let swept = |t: &Tile, walk: f64| {
            self.everywhere && worth_walking(level, open, t, walk, true) || self.route.is_empty() || guide::guided(t.key) || walk <= if self.everywhere { BARE_TRIP } else { GROUND_TRIP }
        };
        let walks: &[Option<f64>] = &open.iter().zip(walks).map(|(t, w)| w.filter(|w| swept(t, *w))).collect::<Vec<_>>();
        let only = |keep: &dyn Fn(&Tile) -> bool| -> Vec<Option<f64>> { open.iter().zip(walks).map(|(t, w)| w.filter(|_| keep(t))).collect() };
        let here = only(&|t| self.area.is_some() && self.area_of(t.key) == self.area.as_deref());
        // (What is left of an area may lie right across the map from the party: walked to there and back, it was the to
        // and fro the player saw. A place much nearer comes first, and the rest of the area when it is the nearer one.)
        let place = match (nearest(open, &here), nearest(open, &only(&|t| guide::guided(t.key)))) {
            (Some(here), Some(other)) if here.1 - other.1 > ELSEWHERE => Some(other),
            (here, other) => here.or(other),
        };
        let ground = nearest(open, &only(&|t| !guide::guided(t.key) && self.area_of(t.key).is_none()));
        match (place, ground) {
            (Some(place), Some(ground)) if ground.1 * SWEEP < place.1 || place.1 - ground.1 > PAST_UNSEEN => Some(ground),
            (place, ground) => place.or(ground).or_else(|| nearest(open, walks)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tile at `east` tiles, its spot on the ground.
    fn tile(east: i32, y: f64) -> Tile {
        Tile { key: [east, 0, (y / 6.0) as i32], spot: [f64::from(east) * 20.0 + 10.0, y, 10.0] }
    }

    /// The walks between places on one line, and the first walked to from `here`.
    fn on_a_line(here: f64, places: &[f64], beyond: Option<f64>) -> Option<usize> {
        let first: Vec<f64> = places.iter().map(|p| (p - here).abs()).collect();
        let between: Vec<Vec<f64>> = places.iter().map(|a| places.iter().map(|b| (a - b).abs()).collect()).collect();
        let after: Vec<f64> = places.iter().map(|p| beyond.map_or(0.0, |b| (b - p).abs())).collect();
        first_of(&first, &between, &after)
    }

    #[test]
    fn no_pocket_is_left_behind_to_be_come_back_for() {
        // (The ship: from the middle of its corridor the nearest lay to the east, with four more beyond it, and one to the west that was walked back to from
        // the far end.)
        assert_eq!(on_a_line(0.0, &[9.0, 30.0, 50.0, 65.0, -32.0], None), Some(4), "the one to the west first, then all of the east");
        assert_eq!(on_a_line(0.0, &[9.0, -5.0, -40.0, -80.0], None), Some(0), "the few steps east, then all of the west");
        assert_eq!(on_a_line(0.0, &[20.0, -25.0], Some(200.0)), Some(1), "what lies beyond is to the east: there last");
        assert_eq!(on_a_line(0.0, &[], None), None);
        assert_eq!(on_a_line(0.0, &[7.0], None), Some(0));
    }

    #[test]
    fn a_whole_stretch_is_put_in_order() {
        let places: Vec<f64> = (0..STRETCH_OF).map(|k| if k % 2 == 0 { 10.0 + k as f64 } else { -10.0 - 10.0 * k as f64 }).collect();
        assert_eq!(on_a_line(0.0, &places, None), Some(0), "the short side first, from its near end");
    }

    #[test]
    fn what_stands_side_by_side_is_one_stop() {
        let place = |name: &str, at: Pos, walk: f64| Place { stop: Stop::Tool(name.into()), at, walk, on_foot: walk };
        let places = [place("a", [0.0; 3], 10.0), place("b", [4.0, 0.0, 3.0], 13.0), place("above", [2.0, 6.0, 0.0], 40.0), place("behind the wall", [5.0, 0.0, 0.0], 90.0)];
        let (stops, beyond) = stretch(&places);
        assert_eq!(stops.iter().map(|p| p.walk).collect::<Vec<_>>(), vec![10.0, 40.0, 90.0], "not what is another floor's, nor what is a long way round");
        assert!(beyond.is_empty());
        let many: Vec<Place> = (0..STRETCH_OF + 3).map(|k| place("x", [20.0 * k as f64, 0.0, 0.0], 20.0 * k as f64)).collect();
        assert_eq!(stretch(&many).1.len(), 3, "the farthest are for the next stretch");
    }

    #[test]
    fn a_walk_is_the_same_both_ways() {
        assert_eq!(pair([1.2, 0.0, 3.0], [9.0, 0.0, 0.0]), pair([9.0, 0.0, 0.0], [1.0, 0.0, 3.1]));
    }

    #[test]
    fn a_tour_finishes_its_area_before_the_next() {
        let mut explorer = Explorer { tiles: Some(("A".into(), vec![tile(0, 0.0), tile(1, 0.0), tile(2, 0.0)])), ..Explorer::default() };
        explorer.areas = [((0, 0), "village".to_string()), ((1, 0), "cliffs".to_string()), ((2, 0), "village".to_string())].into();
        let open = [tile(0, 0.0), tile(1, 0.0), tile(2, 0.0)];
        let walks = [Some(100.0), Some(20.0), Some(150.0)];
        assert_eq!(explorer.next_of_tour(&open, &walks, &walks).map(|(t, _)| t.key), Some([1, 0, 0]), "no area yet: the nearest");
        explorer.area = Some("village".into());
        assert_eq!(explorer.next_of_tour(&open, &walks, &walks).map(|(t, _)| t.key), Some([0, 0, 0]), "the village first");
        assert_eq!(explorer.next_of_tour(&open, &[None, Some(20.0), None], &[None, Some(20.0), None]).map(|(t, _)| t.key), Some([1, 0, 0]), "nothing of it reached: the nearest");
        explorer.set_aside_area("A", [0, 0, 0]);
        assert!(explorer.unreached.1.contains(&[2, 0, 0]), "the area is left together");
    }

    #[test]
    fn a_guide_s_places_come_first_and_ground_much_nearer_is_swept_on_the_way() {
        let place = Tile { key: [100_001, 100_001, 0], spot: [500.0, 0.0, 10.0] };
        assert!(guide::guided(place.key) && !guide::guided(tile(0, 0.0).key));
        let explorer = Explorer::default();
        let open = [tile(0, 0.0), place];
        assert_eq!(explorer.next_of_tour(&open, &[Some(30.0), Some(50.0)], &[Some(30.0), Some(50.0)]).map(|(t, _)| t.key), Some(place.key), "the guide's place, though a little farther");
        assert_eq!(explorer.next_of_tour(&open, &[Some(20.0), Some(300.0)], &[Some(20.0), Some(300.0)]).map(|(t, _)| t.key), Some([0, 0, 0]), "ground at hand before a long walk");
        assert_eq!(
            explorer.next_of_tour(&open, &[Some(90.0), Some(150.0)], &[Some(90.0), Some(150.0)]).map(|(t, _)| t.key),
            Some([0, 0, 0]),
            "nor sixty metres past unseen ground, though not twice as far"
        );
        assert_eq!(explorer.next_of_tour(&open, &[Some(300.0), None], &[Some(300.0), None]).map(|(t, _)| t.key), Some([0, 0, 0]), "then every part of the ground");
        let other = Tile { key: [100_002, 100_001, 0], spot: [600.0, 0.0, 10.0] };
        let mut touring = Explorer { area: Some("far".into()), ..Explorer::default() };
        touring.areas = [((100_001, 100_001), "far".to_string())].into();
        assert_eq!(touring.next_of_tour(&[place, other], &[Some(170.0), Some(30.0)], &[Some(170.0), Some(30.0)]).map(|(t, _)| t.key), Some(other.key), "not across the map for the area's leftover");
        assert_eq!(touring.next_of_tour(&[place, other], &[Some(70.0), Some(30.0)], &[Some(70.0), Some(30.0)]).map(|(t, _)| t.key), Some(place.key), "a little farther is still the area's");
    }

    #[test]
    fn bare_ground_far_off_is_not_walked_to_where_a_guide_tells_of_the_level() {
        let explorer = Explorer { route: [((100_001, 100_001), 0)].into(), ..Explorer::default() };
        let open = [tile(0, 0.0)];
        assert_eq!(explorer.next_of_tour(&open, &[Some(30.0)], &[Some(30.0)]).map(|(t, _)| t.key), Some([0, 0, 0]), "swept in passing");
        assert_eq!(explorer.next_of_tour(&open, &[Some(90.0)], &[Some(90.0)]), None, "no trip of its own");
    }

    #[test]
    fn the_guide_s_places_are_walked_to_nearest_first_and_its_order_settles_ties() {
        let place = |n: i32| Tile { key: [100_001 + n, 100_001, 0], spot: [500.0 + f64::from(n), 0.0, 10.0] };
        let explorer = Explorer { route: (0..8).map(|n| ((100_001 + n, 100_001), n as usize)).collect(), ..Explorer::default() };
        let open: Vec<Tile> = (0..8).rev().map(place).collect();
        // (The walks in the order of `open`: the last of the route first.)
        let walks = |far: [f64; 8]| far.iter().rev().map(|w| Some(*w)).collect::<Vec<_>>();
        let pick = |far: [f64; 8]| explorer.next_of_tour(&open, &walks(far), &walks(far)).map(|(t, _)| t.key[0] - 100_001);
        assert_eq!(pick([200.0, 90.0, 300.0, 300.0, 300.0, 300.0, 70.0, 65.0]), Some(7), "the nearest, whatever its place in the guide's order");
        assert_eq!(pick([200.0, 90.0, 50.0, 300.0, 30.0, 300.0, 70.0, 65.0]), Some(4));
        assert_eq!(pick([200.0, 55.0, 52.0, 300.0, 300.0, 300.0, 300.0, 300.0]), Some(1), "about as near: the guide's order");
        assert_eq!(pick([200.0, 66.0, 52.0, 300.0, 300.0, 300.0, 300.0, 300.0]), Some(2), "a step nearer than that: the nearer");
        let gone = [None, Some(10.0)];
        assert_eq!(explorer.next_of_tour(&[place(0), place(1)], &gone, &gone).map(|(t, _)| t.key), Some(place(1).key), "what no walk leads to is passed over");
    }

    #[test]
    fn the_area_toured_is_finished_before_the_next_unless_a_place_elsewhere_is_much_nearer() {
        let place = |n: i32| Tile { key: [100_001 + n, 100_001, 0], spot: [500.0 + f64::from(n), 0.0, 10.0] };
        let mut explorer = Explorer { route: (0..2).map(|n| ((100_001 + n, 100_001), n as usize)).collect(), area: Some("village".into()), ..Explorer::default() };
        explorer.areas = [((100_001, 100_001), "village".to_string()), ((100_002, 100_001), "forest".to_string())].into();
        let open = [place(0), place(1)];
        let pick = |village: f64, forest: f64| explorer.next_of_tour(&open, &[Some(village), Some(forest)], &[Some(village), Some(forest)]).map(|(t, _)| t.key[0] - 100_001);
        assert_eq!(pick(60.0, 20.0), Some(0), "forty metres nearer elsewhere: the area first");
        assert_eq!(pick(80.0, 20.0), Some(1), "sixty metres nearer elsewhere: the area is left for it");
        assert_eq!(pick(190.0, 180.0), Some(0), "about as near: the area toured");
        assert_eq!(explorer.next_of_tour(&open, &[None, None], &[Some(300.0), Some(290.0)]), None, "no walk of three hundred metres for two places");
    }
}
