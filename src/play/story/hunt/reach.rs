//! Which of the prey there is the hunt goes to: the nearest by the walk to it, and, for a party that hunts to grow, none that is not worth its walk.

use super::super::chart::Walks;
use super::{DETOUR_ADD, DETOUR_TIMES};
use crate::bridge::osi::{flat_distance, Pos, Sighting};

/// How many levels beneath the host prey is little to a party that hunts to grow: a goblin of the second level is worth a quarter of a hook horror.
const LITTLE: i64 = 2;
/// How far a party that hunts to grow walks for prey that is little to it, and for the rest, in metres. (A hunt for the last hundred points of the fourth level set out over 322 m of
/// the Underdark for three goblins of the second, past a duergar whose quest was open, 2026-12-25. What is farther is met on the quests' own ways.)
const FOR_LITTLE: f64 = 60.0;
/// See [`FOR_LITTLE`].
const FOR_THE_REST: f64 = 300.0;

/// Whether prey of `level`, a walk of `walk` metres off, is worth it to a party that hunts to grow, its host of level `growing` (None: any is).
fn worth_the_walk(growing: Option<i64>, level: i64, walk: f64) -> bool {
    growing.is_none_or(|host| walk <= if level <= host - LITTLE { FOR_LITTLE } else { FOR_THE_REST })
}

/// The nearest of `prey` by the walk from `from` to it where the level's walks are known (one no walk reaches counts as a detour's
/// length away), else as the crow flies; for a party that hunts to grow (`growing`: its host's level) none that is not worth its walk.
pub(super) fn by_walk(prey: Vec<Sighting>, from: Pos, walks: Option<&Walks>, growing: Option<i64>) -> Option<Sighting> {
    let spots: Vec<Pos> = prey.iter().map(|s| s.at.unwrap_or(from)).collect();
    let lengths = walks.map_or_else(|| vec![None; spots.len()], |w| w.to(&spots));
    let far = |s: &Sighting, walk: Option<f64>| {
        let straight = flat_distance(from, s.at.unwrap_or(from));
        walk.unwrap_or(DETOUR_TIMES * straight + DETOUR_ADD).max(straight)
    };
    let reached = prey.into_iter().zip(lengths).map(|(s, walk)| (far(&s, walk), s));
    reached.filter(|(walk, s)| worth_the_walk(growing, s.level, *walk)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, s)| s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy of this level so far off.
    fn enemy(name: &str, level: i64, x: f64) -> Sighting {
        Sighting { name: name.into(), enemy: true, dead: false, level, hp: 20, at: Some([x, 0.0, 0.0]) }
    }

    #[test]
    fn with_no_walks_known_the_nearest_as_the_crow_flies_is_chosen() {
        let prey = vec![enemy("far", 3, 80.0), enemy("near", 3, 20.0)];
        assert_eq!(by_walk(prey, [0.0; 3], None, None).map(|s| s.name), Some("near".to_string()));
    }

    #[test]
    fn a_party_that_hunts_to_grow_crosses_no_land_for_a_goblin() {
        assert!(!worth_the_walk(Some(4), 2, 322.0));
        assert!(worth_the_walk(Some(4), 2, 40.0), "one by the way is taken");
        assert!(worth_the_walk(Some(4), 3, 280.0));
        assert!(!worth_the_walk(Some(4), 5, 1274.0), "the gnolls' chief is a step of his own");
        assert!(worth_the_walk(None, 1, 1274.0), "any other hunt goes on to the last of them");
    }
}
