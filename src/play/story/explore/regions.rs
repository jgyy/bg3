//! What is left of a land by the regions of its waypoints: with nothing unseen a short walk off, a pass finishes the region it is in and goes on to another, each of them once. (With the best
//! group of the whole land taken each time, the party was brought by the map to the swamp, the Risen Road, the hideout, the grove, the village and the Risen Road again within ten minutes, for a
//! patch or two of bare ground at each: "still a lot of walking back and forth fix it", the user, 2026-12-29.)

use std::collections::{BTreeMap, BTreeSet};

use super::{focus, guide, BOUND_WALK, GROUND_PER_PLACE, GROUP, LOG, WORTH_WALKING};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::map::tiles::Tile;
use crate::play::story::waypoint::{homes, LONG_WALK};
use crate::play::story::{chart, loot::touch::everything_on};
use crate::play::Player;

/// How many patches of bare ground make a region worth a journey where none of a guide's places is left in it.
const BARE_REGION: usize = 2 * GROUND_PER_PLACE;
/// How far the walk is to one of the leftovers of a ground at most, in metres.
pub(super) const LEFT_TRIP: f64 = 45.0;
/// How many times as much of a ground as is left of it must have been seen for the rest to be leftovers.
const ALL_BUT: usize = 3;

/// Whether the `left` places the pass `name` of `level` has before it (those of its own areas alone where `focused`) are but leftovers: a party that plays for its quests has seen
/// all but these of the ground. They are taken where they lie at hand, and nothing is set out for: no walk across the land, no journey by the map. (With 1,340 spots of the wild country and
/// the Underdark seen, the party went 177 m through Grymforge for a mould, 533 m back the way it had come for a bare patch, and by the map to the beach for the place Astarion had been met
/// at: "still walking back and forth fix it", the user, 2026-12-30.)
pub(super) fn leftovers(player: &Player, name: &str, level: &str, left: usize, focused: bool) -> bool {
    let (lead, explorer) = (&player.story.lead, &player.story.explore);
    if !lead.quests || lead.everywhere || everything_on(level) {
        return false;
    }
    let (Some((of, all)), Some(seen)) = (&explorer.tiles, explorer.seen.get(level)) else { return false };
    let own = if focused { focus::own(player, name, level) } else { Vec::new() };
    of == level && all_but_seen(all.iter().filter(|t| seen.contains(&t.key) && (own.is_empty() || own.iter().any(|a| a.holds(t.spot)))).count(), left)
}

/// Whether with `seen` places of a ground seen the `left` ones are but leftovers.
fn all_but_seen(seen: usize, left: usize) -> bool {
    seen >= ALL_BUT * left
}

/// The place the last journey by the map was made for, of those `open`, where a walk leads to it from `from`: the party goes there first. (It chose anew from the waypoint, went for a mound, a
/// crypt and a rock at the other end of the land, and came back for the cove it had travelled for by a walk of 880 m: "i still seeing it revisiting back old places", the user, 2026-12-29.)
pub(super) fn arrived_for(player: &mut Player, who: &str, name: &str, level: &str, from: Pos, open: &[Tile]) -> Result<Option<super::tour::Next>, BridgeError> {
    let Some(key) = player.story.explore.bound.take() else { return Ok(None) };
    let Some(tile) = open.iter().find(|t| t.key == key).copied() else { return Ok(None) };
    let walk = chart::walks_to(player, who, from, &[tile.spot])?.and_then(|walks| walks.first().copied().flatten());
    match walk {
        Some(walk) if walk <= BOUND_WALK => Ok(Some(super::tour::Next::Ground(tile, walk))),
        _ => {
            log_info!(LOG, "{name}: no walk leads from here to the place the journey was made for ([{:.0}, {:.0}, {:.0}]): left", tile.spot[0], tile.spot[1], tile.spot[2]);
            player.story.explore.set_aside(level, key);
            Ok(None)
        }
    }
}

/// A place left.
#[derive(Debug, Clone, Default)]
struct Left {
    /// where it is
    spot: Pos,
    /// which of a guide's places it is, if it is one
    guided: Option<(i32, i32)>,
    /// the waypoint nearest to it by the walk, and that walk
    home: Option<(String, f64)>,
    /// the walk to it from where the party stands
    walk: Option<f64>,
    /// whether the party was brought to its waypoint for it of late
    brought: bool,
}

/// What is done about what is left.
#[derive(Debug, Clone, PartialEq)]
enum Next {
    /// the place is walked to
    Walk(usize),
    /// the region is travelled to by the map, for the place
    Journey(String, usize),
    /// nothing left in the region is worth a walk
    Finished(String),
    /// nor is anything elsewhere
    Nothing,
}

/// How much is left at the `of` places: each of a guide's for one, and so many patches of bare ground.
fn size(left: &[Left], of: &[usize]) -> usize {
    let places: BTreeSet<(i32, i32)> = of.iter().filter_map(|&i| left[i].guided).collect();
    places.len() + of.iter().filter(|&&i| left[i].guided.is_none()).count() / GROUND_PER_PLACE
}

/// What is done next, the party being about the region `at`.
fn next(left: &[Left], at: Option<&str>) -> Next {
    let region = |i: usize| left[i].home.as_ref().map(|(name, _)| name.as_str());
    let reached = |i: usize| left[i].walk.is_some() || left[i].home.is_some();
    // (How long a walk what lies together there is worth: a lone patch none.)
    let worth = |i: usize| {
        let about: Vec<usize> = (0..left.len()).filter(|&j| reached(j) && flat_distance(left[i].spot, left[j].spot) <= GROUP).collect();
        LONG_WALK.min(WORTH_WALKING.0 * size(left, &about) as f64)
    };
    let nearest = |keep: &dyn Fn(usize) -> bool, walk: &dyn Fn(usize) -> Option<f64>| {
        (0..left.len()).filter(|&i| keep(i)).filter_map(|i| walk(i).filter(|walk| *walk <= worth(i)).map(|walk| (i, walk))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    };
    let on_foot = |i: usize| left[i].walk;
    let from_home = |i: usize| left[i].home.as_ref().map(|(_, walk)| *walk).filter(|_| !left[i].brought);
    if let Some(at) = at {
        if let Some(i) = nearest(&|i| region(i) == Some(at), &on_foot) {
            return Next::Walk(i);
        }
        // (An errand may have led the party off it, to a shop or the camp: it is gone back to for what is worth it there, on foot where that is no long walk.)
        if let Some(i) = nearest(&|i| region(i) == Some(at), &from_home) {
            return if left[i].walk.is_some_and(|walk| walk <= LONG_WALK) { Next::Walk(i) } else { Next::Journey(at.to_string(), i) };
        }
        if (0..left.len()).any(|i| region(i) == Some(at)) {
            return Next::Finished(at.to_string());
        }
    }
    let mut regions: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for i in 0..left.len() {
        if let Some(name) = region(i) {
            regions.entry(name).or_default().push(i);
        }
    }
    regions.retain(|_, of| of.iter().any(|&i| left[i].guided.is_some()) || of.len() >= BARE_REGION);
    // (The next one on foot, where a walk leads there, else the one with the most left in it.)
    if let Some(i) = nearest(&|i| region(i).is_none_or(|name| regions.contains_key(name)), &on_foot) {
        return Next::Walk(i);
    }
    let journeys = regions.iter().filter_map(|(name, of)| nearest(&|i| region(i) == Some(*name), &from_home).map(|i| (size(left, of), *name, i)));
    journeys.max_by_key(|(size, ..)| *size).map_or(Next::Nothing, |(_, name, i)| Next::Journey(name.to_string(), i))
}

/// Of the places `open`, the one the pass `name` goes to next, nothing unseen being a short walk off (`walks`: how far each is from here), with the waypoint to travel to first; None when nothing
/// left is worth it. A region nothing more is walked to in is left for the pass, and not come back to.
pub(super) fn chosen(player: &mut Player, who: &str, name: &str, open: &[Tile], walks: &[Option<f64>]) -> Result<Option<(usize, Option<String>)>, BridgeError> {
    loop {
        // (Bare ground is no end of a walk nor of a journey where a guide tells what the land holds: it is seen in passing, or not.)
        let explore = &player.story.explore;
        let of: Vec<usize> = (0..open.len()).filter(|&i| !explore.unreached.1.contains(&open[i].key) && (explore.route.is_empty() || guide::guided(open[i].key))).collect();
        let homes = homes(player, who, &of.iter().map(|&i| open[i].spot).collect::<Vec<_>>())?;
        let mut left: Vec<Left> = Vec::new();
        for (&i, home) in of.iter().zip(homes) {
            let key = open[i].key;
            let brought = home.as_ref().is_some_and(|(place, _)| player.story.explore.brought_of_late(place, key));
            left.push(Left { spot: open[i].spot, guided: guide::guided(key).then_some((key[0], key[1])), home, walk: walks[i], brought });
        }
        let told = |i: usize| left[i].home.as_ref().map(|(name, _)| name.clone());
        // (A bot begun anew takes the region its walks lead to first for the one it was about.)
        let about = player.story.explore.region.clone().or_else(|| {
            let first = (0..left.len()).filter_map(|i| left[i].walk.map(|walk| (i, walk))).min_by(|a, b| a.1.total_cmp(&b.1))?;
            told(first.0)
        });
        match next(&left, about.as_deref()) {
            Next::Walk(i) => {
                player.story.explore.region = told(i);
                return Ok(Some((of[i], None)));
            }
            Next::Journey(place, i) => {
                log_info!(LOG, "{name}: on to the region of {place}, with {} of the {} places left", left.iter().filter(|l| l.home.as_ref().is_some_and(|(n, _)| *n == place)).count(), left.len());
                return Ok(Some((of[i], Some(place))));
            }
            Next::Finished(place) => {
                let rest: Vec<[i32; 3]> = (0..left.len()).filter(|&i| told(i).as_deref() == Some(place.as_str())).map(|i| open[of[i]].key).collect();
                log_info!(LOG, "{name}: done with the region of {place}: {} patches no walk is worth are left there, and not come back for", rest.len());
                player.story.explore.unreached.1.extend(rest);
                player.story.explore.region = None;
            }
            Next::Nothing => return Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A patch of bare ground at `x`, `home` its waypoint and the walk from there, `walk` metres from the party.
    fn patch(x: f64, home: (&str, f64), walk: Option<f64>) -> Left {
        Left { spot: [x, 0.0, 0.0], guided: None, home: Some((home.0.to_string(), home.1)), walk, brought: false }
    }

    /// The same, one of a guide's places.
    fn place(x: f64, home: (&str, f64), walk: Option<f64>) -> Left {
        Left { guided: Some((x as i32, 0)), ..patch(x, home, walk) }
    }

    #[test]
    fn a_land_is_all_but_seen_with_a_quarter_of_it_left() {
        assert!(all_but_seen(1349, 308) && all_but_seen(150, 44), "the wild country and Grymforge, 2026-12-30");
        assert!(!all_but_seen(200, 300), "a land the party has come to but lately");
    }

    #[test]
    fn a_region_is_finished_before_another_is_begun() {
        let left = [place(0.0, ("Road", 100.0), Some(200.0)), place(500.0, ("Grove", 50.0), Some(90.0))];
        assert_eq!(next(&left, Some("Road")), Next::Walk(0), "what is left of the region at hand, though another's is nearer");
        assert_eq!(next(&left, None), Next::Walk(1), "the nearest where none is at hand");
    }

    #[test]
    fn a_region_the_party_was_called_away_from_is_gone_back_to_once() {
        let mut left = [place(0.0, ("Road", 100.0), Some(900.0))];
        assert_eq!(next(&left, Some("Road")), Next::Journey("Road".into(), 0));
        left[0].brought = true;
        assert_eq!(next(&left, Some("Road")), Next::Finished("Road".into()), "brought there for it already");
        left[0] = place(0.0, ("Road", 100.0), Some(300.0));
        assert_eq!(next(&left, Some("Road")), Next::Walk(0));
    }

    #[test]
    fn no_lone_patch_is_walked_or_journeyed_for() {
        let left = [patch(0.0, ("Road", 100.0), Some(200.0)), patch(500.0, ("Grove", 50.0), None), patch(900.0, ("Grove", 90.0), None)];
        assert_eq!(next(&left, Some("Road")), Next::Finished("Road".into()));
        assert_eq!(next(&left[1..], None), Next::Nothing);
    }

    #[test]
    fn the_region_with_the_most_left_is_travelled_to() {
        let mut left: Vec<Left> = (0..8).map(|i| patch(f64::from(i), ("Grove", 50.0), None)).collect();
        left.push(place(500.0, ("Swamp", 120.0), None));
        assert_eq!(next(&left, None), Next::Journey("Grove".into(), 0), "eight patches together before one place");
        assert_eq!(next(&left[4..], None), Next::Journey("Swamp".into(), 4), "four are no journey");
    }
}
