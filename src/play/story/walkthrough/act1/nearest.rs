//! Which of the first act's side matters is taken up next, the first time over its land: the nearest by the walk, not the first the line names.
//!
//! The line names them place by place, and one that opened late (the courier's dog, out in the forest, once the party was of the forest's level) or that was written down
//! later stands before what lies at the party's feet: from the grove to the dog and back to the grove's healer, two hundred metres each way ("a lot of back and forth fix
//! it, i want overall exploration to be as efficient as possible", and "character kept going back and forth fix it", the user, 2026-12-23). So of all that can be done
//! before the main story's next step the nearest is done first; what the line names later in the same place still waits for what it names before, and so does a step that
//! builds on one done elsewhere ([`AFTER`]). And while the land is explored or hunted over, a step of any quest a short walk off is done as the party comes by.

use std::time::Duration;
use std::time::Instant;

use super::super::progress::{done, farming, open};
use super::super::{urge, Goal, Objective, MAIN_LINE};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::story::{chart, explore, target};
use crate::play::Player;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.story");

/// The land whose side matters are taken by their nearness.
const LAND: &str = "WLD_Main_A";
/// How near one another two steps are of one place, in metres: there they are done in the line's order.
const ONE_PLACE: f64 = 60.0;
/// How long a walk a step is done for by the way while the land is explored or hunted over, in metres.
const BY_THE_WAY: f64 = 90.0;
/// How often such steps are looked for.
const LOOKED_FOR: Duration = Duration::from_secs(6);
/// How far off a step that has only now come open may be for the exploring under way to be left for it, in metres: farther ones wait for its end.
const WORTH_LEAVING: f64 = 200.0;
/// How long the finding that all of them are farther holds, and how long a choice made does while it is not taken up.
const HOLDS: Duration = Duration::from_secs(20);

/// The step that ends the beams at the Selûnite outpost, which every way down into the Underdark comes out at, and how far about it, in metres, it goes before all else. (The
/// party went by it for the myconids' trader: shot at, it left by the map, and that quest was given up and eleven more put off, 2026-12-23.)
const BEAMS: (&str, f64) = ("break the moonstone of the Selûnite outpost", 100.0);

/// The steps that build on another done elsewhere, which no flag of the story asks for: each with the one it comes after.
const AFTER: [(&str, &str); 16] = [
    ("go down Doni's hatch", "ask Doni for the Dragon's Lair"),
    ("meet Mol in the children's hideout", "go down Doni's hatch"),
    ("take the story the rescued boy wrote", "meet Mol in the children's hideout"),
    // (Nettie lets the party into the library the jar stands in, and minds a hand on it before.)
    ("take the parasite from the druids' library", "tell the healer Nettie of the parasite"),
    ("denounce Kagha before the druids", "find the shadow druids' letter in the swamp"),
    ("open Jergal's tomb", "put down the crypt's skeletons"),
    ("go to Volo's cage", "talk Volo's guard into giving him up"),
    ("see Volo out of his cage", "go to Volo's cage"),
    ("stand bare before the pain priest's strokes", "agree to the pain priest's penance"),
    ("take Zevlor's reward for the goblin hunt", "hear Halsin out in the grove"),
    ("slay the owlbear in its cave", "enter the owlbear's cave"),
    ("take the blacksmith's apprentice's plans from the cellar", "take the masterwork cellar's key"),
    ("take the infernal iron from the smith's cellar", "take the masterwork cellar's key"),
    ("unmask BOOOAL at the kuo-toa's altar and put the false god down", "climb down the cragged rock into the kuo-toa's cove"),
    ("sail on to the duergar's shore", "sail out on the Underdark's dark lake"),
    // (The elder's duergar fight Nere at the party's side once his offer is taken; with the rubble the nearer of the two it was broken first, and four of the party stood against Nere's
    // men and the elder's, eleven of them, 2026-12-23.)
    ("break the cave-in over Nere", "take up the duergar elder's offer"),
];

/// What was found of the steps about, kept from one look to the next.
#[derive(Debug, Clone, Default)]
pub(crate) struct Nearness {
    /// the step done by the way now
    by_the_way: Option<&'static str>,
    /// when steps to do by the way were last looked for
    looked: Option<Instant>,
    /// the step last chosen as the nearest, and when
    chosen: Option<(&'static str, Instant)>,
    /// when all the steps that came open were last found too far off to leave the exploring for
    far_off: Option<Instant>,
}

/// Whether `o` is a side matter with a place of its own, taken up by its nearness: a quest's step or a trader. (Exploring, hunting, resting and journeys are none.)
pub(in crate::play::story::walkthrough) fn gathers(player: &Player, o: &Objective) -> bool {
    o.level == LAND && o.optional && !matches!(o.goal, Goal::Explore | Goal::Hunt | Goal::Travel(_) | Goal::Nights | Goal::Busk | Goal::Forge | Goal::Camp(_)) && !farming(player, LAND)
}

/// Whether the land is roamed in `o`: explored or hunted over.
fn roams(o: &Objective) -> bool {
    matches!(o.goal, Goal::Explore | Goal::Hunt)
}

/// Where each of `steps` is done, where it is told: its target, or the first of its traders.
fn places(player: &Player, steps: &[&'static Objective]) -> Result<Vec<Option<Pos>>, BridgeError> {
    let named: Vec<Option<&str>> = steps.iter().map(|o| if let Goal::Shop(traders) = o.goal { traders.first().copied() } else { target(&o.goal) }).collect();
    let mut found = player.bridge.positions(&named.iter().flatten().copied().collect::<Vec<_>>())?.into_iter();
    Ok(named.iter().map(|name| name.and_then(|_| found.next().flatten())).collect())
}

/// Which of the steps (their places in the line's order) may be taken up first: those no step named before them in the line is done near by.
fn first_of_their_place(places: &[Option<Pos>]) -> Vec<usize> {
    let near = |a: &Option<Pos>, b: &Option<Pos>| matches!((a, b), (Some(a), Some(b)) if flat_distance(*a, *b) <= ONE_PLACE);
    (0..places.len()).filter(|&k| !places[..k].iter().any(|before| near(before, &places[k]))).collect()
}

/// Whether `o` waits for a step it builds on (see [`AFTER`]) that is neither done nor given up.
fn builds_on(player: &mut Player, host: &str, o: &Objective) -> Result<bool, BridgeError> {
    for (_, before) in AFTER.iter().filter(|(step, _)| *step == o.name) {
        let Some(before) = MAIN_LINE.iter().find(|m| m.name == *before) else { continue };
        if !player.story.given_up.contains_key(before.name) && !done(player, host, before.level, before)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The nearest of the `candidates` (their places in the line, and the steps) that waits for no other, and how long a walk it is: the one under way where it is one of them.
/// Where no walk leads to any, the first the line names.
pub(in crate::play::story::walkthrough) fn nearest(player: &mut Player, host: &str, candidates: &[(usize, &'static Objective)]) -> Result<(&'static Objective, f64), BridgeError> {
    let among = |name: &str| candidates.iter().find(|(_, o)| o.name == name).map(|(_, o)| *o);
    if let Some(beams) = among(BEAMS.0) {
        let what: Vec<&str> = [host].into_iter().chain(target(&beams.goal)).collect();
        if matches!(player.bridge.positions(&what)?[..], [Some(from), Some(at)] if flat_distance(from, at) <= BEAMS.1) {
            return Ok((beams, 0.0));
        }
    }
    let chosen = player.story.explore.nearness.chosen.filter(|(_, at)| at.elapsed() < HOLDS).map(|(name, _)| name);
    if let Some(same) = player.story.current().and_then(|o| among(o.name)).or_else(|| chosen.and_then(among)) {
        return Ok((same, 0.0));
    }
    let mut free: Vec<&'static Objective> = Vec::new();
    for (_, o) in candidates {
        if !builds_on(player, host, o)? {
            free.push(o);
        }
    }
    let places = places(player, &free)?;
    let placed: Vec<(&'static Objective, Pos)> = first_of_their_place(&places).into_iter().filter_map(|k| Some((free[k], places[k]?))).collect();
    let spots: Vec<Pos> = placed.iter().map(|(_, at)| *at).collect();
    let walks = match player.bridge.position(host)? {
        Some(from) => chart::walks_to(player, host, from, &spots)?.unwrap_or_default(),
        None => Vec::new(),
    };
    let best = placed.iter().zip(walks).filter_map(|((o, _), walk)| walk.map(|walk| (*o, walk))).min_by(|a, b| a.1.total_cmp(&b.1));
    let (o, walk) = best.unwrap_or((free.first().copied().unwrap_or(candidates[0].1), f64::MAX));
    if candidates.len() > 1 {
        let told = if walk < f64::MAX { format!("the nearest, a walk of {walk:.0} m") } else { "the first, with no walk to any".to_string() };
        log_info!(LOG, "{}: {told}, of the {} steps that can be done now", o.name, candidates.len());
    }
    player.story.explore.nearness.chosen = Some((o.name, Instant::now()));
    Ok((o, walk))
}

/// Which of the `candidates` goes before `o`, the next step of the main story: the nearest; none where that step is under way already, and none worth leaving the exploring
/// or the hunt for where `o` is one and all of them lie far off.
pub(in crate::play::story::walkthrough) fn before(player: &mut Player, host: &str, candidates: &[(usize, &'static Objective)], o: &Objective) -> Result<Option<&'static Objective>, BridgeError> {
    let under_way = player.story.current().is_some_and(|current| current.name == o.name);
    if !under_way {
        return Ok(Some(nearest(player, host, candidates)?.0));
    }
    if !roams(o) || player.story.explore.nearness.far_off.is_some_and(|at| at.elapsed() < HOLDS) {
        return Ok(None);
    }
    let (step, walk) = nearest(player, host, candidates)?;
    if walk <= WORTH_LEAVING {
        return Ok(Some(step));
    }
    player.story.explore.nearness.far_off = Some(Instant::now());
    player.story.explore.nearness.chosen = None;
    Ok(None)
}

/// The step of a quest to do by the way while the land is roamed for `o`: one that can be done now a short walk off, wherever the line names it, kept to its end.
pub(in crate::play::story::walkthrough) fn by_the_way(player: &mut Player, host: &str, o: &Objective) -> Result<Option<&'static Objective>, BridgeError> {
    if o.level != LAND || !roams(o) || farming(player, LAND) {
        return Ok(None);
    }
    let nearness = &mut player.story.explore.nearness;
    let going = nearness.by_the_way.take();
    if going.is_none() && (nearness.looked.is_some_and(|at| at.elapsed() < LOOKED_FOR) || player.state.in_combat()) {
        return Ok(None);
    }
    nearness.looked = Some(Instant::now());
    let Some(from) = player.bridge.position(host)? else { return Ok(None) };
    let wanted = |o: &&'static Objective| going.is_none_or(|name| name == o.name) && gathers(player, o) && !urge::goes_by(player, o) && !o.passage && !matches!(o.goal, Goal::Shop(_));
    let steps: Vec<&'static Objective> =
        MAIN_LINE.iter().filter(wanted).filter(|o| !player.story.given_up.contains_key(o.name) && !player.story.fruitless.contains_key(o.name) && !player.story.waypoints.owed.owes(o.name)).collect();
    let mut about: Vec<(&'static Objective, Pos)> = Vec::new();
    for (step, at) in steps.iter().zip(places(player, &steps)?) {
        let Some(at) = at.filter(|at| going.is_some() || flat_distance(*at, from) <= BY_THE_WAY) else { continue };
        let waits = target(&step.goal).map_or(Ok(false), |what| explore::areas::waits(player, LAND, step.name, &[what]))?;
        if !waits && open(player, host, LAND, step)? && !builds_on(player, host, step)? {
            about.push((step, at));
        }
    }
    if about.is_empty() {
        return Ok(None);
    }
    if going.is_some() {
        player.story.explore.nearness.by_the_way = going;
        return Ok(about.first().map(|(step, _)| *step));
    }
    let places: Vec<Option<Pos>> = about.iter().map(|(_, at)| Some(*at)).collect();
    let first: Vec<(&'static Objective, Pos)> = first_of_their_place(&places).into_iter().map(|k| about[k]).collect();
    let Some(walks) = chart::walks_within(player, host, from, BY_THE_WAY)? else { return Ok(None) };
    let spots: Vec<Pos> = first.iter().map(|(_, at)| *at).collect();
    let best = first.iter().zip(walks.to(&spots)).filter_map(|((step, _), walk)| walk.map(|walk| (*step, walk))).min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((step, walk)) = best else { return Ok(None) };
    log_info!(LOG, "{}: {} is a walk of {walk:.0} m off: done by the way", o.name, step.name);
    player.story.explore.nearness.by_the_way = Some(step.name);
    Ok(Some(step))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_that_builds_on_another_is_named_after_it() {
        let at = |name: &str| MAIN_LINE.iter().position(|o| o.name == name).unwrap_or_else(|| panic!("{name}: no step of the line"));
        for (step, before) in AFTER {
            assert!(MAIN_LINE[at(step)].level == LAND && MAIN_LINE[at(step)].optional, "{step}: a side matter of the land");
            assert!(at(before) < at(step), "{step}: named after {before}");
        }
    }

    #[test]
    fn the_beams_over_the_way_down_are_a_step_with_a_place() {
        let step = MAIN_LINE.iter().find(|o| o.name == BEAMS.0).expect("in the line");
        assert!(step.level == LAND && step.optional && target(&step.goal).is_some());
    }

    #[test]
    fn what_is_done_in_one_place_is_done_in_the_line_s_order() {
        let place = |x: f64| Some([x, 0.0, 0.0]);
        assert_eq!(first_of_their_place(&[place(0.0), place(30.0), place(200.0), None, place(230.0)]), [0, 2, 3], "one of each place, and what has none");
        assert_eq!(first_of_their_place(&[place(0.0), place(50.0), place(100.0)]), [0], "a row of them, each waiting for the one before");
        assert!(first_of_their_place(&[]).is_empty());
    }
}
