//! The rooms of the prologue's ship, each explored to its end before the party goes on to the next.
//!
//! The ship was explored as one land once its errands were done, which left its first two rooms behind and had the party walk back to them from the far end, on to
//! the helm's corridor, and back once more for a second look: four minutes of its seven, over the same two hundred metres ("cut down walking back and forth in
//! prologue", the user, 2026-12-26). Now each room has a pass of its own, in the order the way to the helm leads through them; nothing outside it is walked to
//! while it lasts, and a room gone through is not gone back to.

use super::limits::within;
use crate::bridge::osi::Pos;
use crate::play::story::loot::touch::everything_on;

/// The pass of the room of the pods, where the host wakes.
pub(crate) const PODS: &str = "look about the Nautiloid's first room";
/// The pass of the laboratory, with the brain in its chair.
pub(crate) const LABORATORY: &str = "look about the Nautiloid's laboratory";
/// The pass of the torn deck outside, where the imps feed.
pub(crate) const DECK: &str = "look about the Nautiloid's torn deck";
/// The pass of the rooms east of the mind-drain machine, where the pod's rune lies.
pub(crate) const EAST: &str = "look about the Nautiloid's eastern rooms";

/// The ship's rooms, by the pass that explores each: its ground, as the boxes of [`super::limits`] have it (east and west, north and south, and the heights). What
/// lies in none of them (the machine's chamber and the corridor to the helm) is the last pass's.
const ROOMS: [(&str, [f64; 6]); 4] = [
    (PODS, [23.0, 90.0, -470.0, -395.0, 13.5, 60.0]),
    (LABORATORY, [-23.0, 23.0, -470.0, -395.0, 13.5, 60.0]),
    (DECK, [-90.0, -20.0, -470.0, -345.0, -60.0, 13.5]),
    (EAST, [21.0, 90.0, -394.0, -330.0, 13.5, 60.0]),
];

/// As far as any ground lies, in metres.
const EVERYWHERE: f64 = 1.0e9;

/// Everything outside `room`, as boxes.
fn outside(room: [f64; 6]) -> Vec<[f64; 6]> {
    (0..6)
        .map(|side| {
            let mut all = [-EVERYWHERE, EVERYWHERE, -EVERYWHERE, EVERYWHERE, -EVERYWHERE, EVERYWHERE];
            // (Below the lesser bound, or above the greater.)
            all[side ^ 1] = room[side];
            all
        })
        .collect()
}

/// The ground of `level` the pass `name` does not walk to: all but its own room, or, where it is no room's, the rooms, which have passes of their own.
pub(super) fn shut(name: &str, level: &str) -> Vec<[f64; 6]> {
    if !everything_on(level) {
        return Vec::new();
    }
    ROOMS.iter().find(|(pass, _)| *pass == name).map_or_else(|| ROOMS.iter().map(|(_, room)| *room).collect(), |(_, room)| outside(*room))
}

/// Whether the pass `name` of `level` may walk to `at`.
pub(super) fn open(name: &str, level: &str, at: Pos) -> bool {
    !within(&shut(name, level), at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::story::walkthrough::{Goal, MAIN_LINE};

    /// The ship.
    const SHIP: &str = "TUT_Avernus_C";
    /// The last pass over it.
    const LAST: &str = "explore the Nautiloid";

    #[test]
    fn each_thing_of_the_ship_is_one_pass_s_and_no_pass_goes_back_for_it() {
        for (at, pass) in [
            ([51.2, 23.6, -407.4], PODS),
            ([34.3, 22.3, -411.2], PODS),
            ([31.0, 18.0, -429.0], PODS),
            ([3.1, 17.6, -408.5], LABORATORY),
            ([-11.0, 18.0, -431.0], LABORATORY),
            ([-33.3, 2.7, -382.3], DECK),
            ([-49.4, 2.7, -401.8], DECK),
            ([60.6, 18.6, -360.5], EAST),
            ([46.2, 19.6, -354.9], EAST),
            ([5.8, 18.3, -362.5], LAST),
            ([-2.5, 17.9, -345.1], LAST),
            ([-10.0, 19.0, -390.0], LAST),
            ([-32.0, 18.0, -353.0], LAST),
        ] {
            for of in [PODS, LABORATORY, DECK, EAST, LAST] {
                assert_eq!(open(of, SHIP, at), of == pass, "{of} and {at:?}");
            }
        }
        assert!(open(LAST, "WLD_Main_A", [51.2, 23.6, -407.4]) && shut("explore the wild country", "WLD_Main_A").is_empty(), "the ship alone has rooms");
    }

    #[test]
    fn the_rooms_come_in_the_order_of_the_way_to_the_helm() {
        let at = |name: &str| MAIN_LINE.iter().position(|o| o.name == name).unwrap_or_else(|| panic!("{name}: no step of the line"));
        let order = [PODS, "free the brain in the laboratory", LABORATORY, DECK, "take the pod's rune", EAST, "free Shadowheart from her pod", LAST];
        assert!(order.windows(2).all(|two| at(two[0]) < at(two[1])), "{order:?}");
        for (pass, _) in ROOMS {
            assert!(MAIN_LINE.iter().any(|o| o.name == pass && o.level == SHIP && o.goal == Goal::Explore), "{pass}: a pass of the line");
        }
    }
}
