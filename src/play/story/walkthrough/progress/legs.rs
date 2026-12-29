//! The walks between the stops of a round, as the map has them.
//!
//! The first of the shortest round through all that can be done is what the party walks to next (`act1::nearest`), and how long the round is was told by guesses: a stop is no farther from
//! another than by way of the party, and no nearer than the line between them. Over a land of cliffs, rivers and cellars the guess is short by half and more, and what looks a few steps from
//! the next stop is a way out and back ("help make the walk much more efficient thanks", the user, 2026-12-28). So beside each search for the walks from where the party stands, which is made
//! anyway, those from a few of the stops are looked for at the same time, on cores that have nothing to do, and kept: after a few choices all of them are known.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use crate::bridge::osi::Pos;
use crate::bridge::BridgeError;
use crate::log_debug;
use crate::logging::Logger;
use crate::play::story::chart;
use crate::play::Player;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.story");

/// How many of the stops the walks are looked for from beside those from the party, at the most.
const SIDE_BY_SIDE: usize = 6;
/// How long a look for them may take: one that took longer has the next ask of fewer stops. (Six at once over a land not looked over yet took two and a half seconds, and the party stood.)
const QUICK: Duration = Duration::from_millis(250);
/// How long the walks between stops are kept: a door opened, a bridge lowered since makes them others.
const KEPT: Duration = Duration::from_secs(20 * 60);
/// How large the cells are, in metres, that a stop is known by: who is walked to moves about a little.
const CELL: f64 = 3.0;

/// A stop, by the cell it stands in.
type Cell = [i32; 3];

/// The walks between the stops of a land known so far.
#[derive(Debug, Clone, Default)]
pub(crate) struct Legs {
    /// the land they are of, and since when they are kept
    of: Option<(String, Instant)>,
    /// how long the walk is from one stop to another
    walks: BTreeMap<(Cell, Cell), f64>,
    /// the stops whose walks were looked for
    asked: BTreeSet<Cell>,
    /// how many more than one stop are asked of at a time, as quickly as it went the last times
    more: usize,
    /// where the stops of the round planned last are, in its order
    pub(in crate::play::story) round: Vec<Pos>,
}

/// The cell `at` lies in.
fn cell(at: Pos) -> Cell {
    at.map(|c| (c / CELL).round() as i32)
}

impl Legs {
    /// Forgets what is of another land than `level`, or too old.
    fn keep_to(&mut self, level: &str) {
        if self.of.as_ref().is_none_or(|(of, since)| of != level || since.elapsed() > KEPT) {
            *self = Self { of: Some((level.to_string(), Instant::now())), ..Self::default() };
        }
    }

    /// Notes how long a look for the walks took: the next is for one stop more, or for half as many.
    fn took(&mut self, time: Duration) {
        self.more = if time > QUICK { self.more / 2 } else { (self.more + 1).min(SIDE_BY_SIDE - 1) };
    }

    /// Which of `spots` the walks are looked for from next: the first of them not asked about yet.
    fn next(&self, spots: &[(Pos, f64)]) -> Vec<Pos> {
        let mut taken = BTreeSet::new();
        spots.iter().map(|(at, _)| *at).filter(|at| !self.asked.contains(&cell(*at)) && taken.insert(cell(*at))).take(1 + self.more).collect()
    }

    /// Notes how long the walks are from `from` to each of `spots`, where one gets there.
    fn note(&mut self, from: Pos, spots: &[(Pos, f64)], walks: &[Option<f64>]) {
        self.asked.insert(cell(from));
        for ((to, _), walk) in spots.iter().zip(walks) {
            if let Some(walk) = walk.filter(|_| cell(*to) != cell(from)) {
                self.walks.insert((cell(from), cell(*to)), walk);
            }
        }
    }

    /// How long the walk from `a` to `b` is, where it is known: that way, or else the other way about.
    pub(in crate::play::story::walkthrough) fn between(&self, a: Pos, b: Pos) -> Option<f64> {
        let (a, b) = (cell(a), cell(b));
        self.walks.get(&(a, b)).or_else(|| self.walks.get(&(b, a))).copied()
    }
}

/// How long a walk it is for `host` from `from` to each of `spots` (None where no walk comes as near to one as it asks); the walks from a few of the spots are looked for with them, and kept.
pub(in crate::play::story::walkthrough) fn walks(player: &mut Player, host: &str, from: Pos, spots: &[(Pos, f64)]) -> Result<Vec<Option<f64>>, BridgeError> {
    let level = player.state.level.clone().unwrap_or_default();
    let legs = &mut player.story.explore.nearness.legs;
    legs.keep_to(&level);
    let others = legs.next(spots);
    let froms: Vec<Pos> = std::iter::once(from).chain(others.iter().copied()).collect();
    let began = Instant::now();
    let mut found = chart::walks_from_each(player, host, &froms)?.into_iter();
    let here = found.next().flatten().map(|walks| walks.within(spots)).unwrap_or_default();
    let legs = &mut player.story.explore.nearness.legs;
    for (at, walks) in others.iter().zip(found) {
        legs.note(*at, spots, &walks.map(|walks| walks.within(spots)).unwrap_or_default());
    }
    if !others.is_empty() {
        legs.took(began.elapsed());
        log_debug!(LOG, "the walks from {} of {} stops to the others were looked for in {} ms; {} known now", others.len(), spots.len(), began.elapsed().as_millis(), legs.walks.len());
    }
    Ok(here)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stop `x` metres east, come as near as two metres.
    fn stop(x: f64) -> (Pos, f64) {
        ([x, 0.0, 0.0], 2.0)
    }

    #[test]
    fn each_stop_is_asked_about_once_a_few_at_a_time() {
        let mut legs = Legs::default();
        legs.keep_to("a land");
        assert_eq!(legs.next(&[stop(0.0), stop(20.0)]).len(), 1, "a land not looked over yet");
        for _ in 0..9 {
            legs.took(Duration::from_millis(90));
        }
        let spots: Vec<(Pos, f64)> = (0..9).map(|k| stop(20.0 * f64::from(k))).collect();
        let first = legs.next(&spots);
        assert_eq!(first.len(), SIDE_BY_SIDE);
        for at in first {
            legs.note(at, &spots, &[]);
        }
        assert_eq!(legs.next(&spots).len(), 3, "those left over");
        assert_eq!(legs.next(&[stop(200.0), stop(200.4)]).len(), 1, "two in one place are one");
        legs.took(Duration::from_secs(2));
        assert_eq!(legs.more, 2, "a slow one has the next ask of fewer");
        legs.keep_to("another land");
        assert_eq!(legs.next(&spots).len(), 1);
    }

    #[test]
    fn a_walk_is_known_one_way_and_taken_for_the_other() {
        let mut legs = Legs::default();
        let spots = [stop(0.0), stop(50.0), stop(90.0)];
        legs.note(spots[0].0, &spots, &[Some(0.0), Some(140.0), None]);
        assert_eq!(legs.between(spots[0].0, spots[1].0), Some(140.0));
        assert_eq!(legs.between(spots[1].0, spots[0].0), Some(140.0));
        assert_eq!(legs.between(spots[0].0, spots[2].0), None);
        legs.note(spots[1].0, &spots, &[Some(60.0), None, None]);
        assert_eq!(legs.between(spots[1].0, spots[0].0), Some(60.0), "down a ledge is another way than up it");
    }
}
