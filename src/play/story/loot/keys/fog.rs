//! Where the cloud that hides the party's hand is called up: over the hand, and over nobody else.
//!
//! A cloud called up over somebody is an attack on them for the game: Derryth, the keeper of the Bonecloaks' counter, stood in the one that was to hide a key's taking, was at war with the
//! party a second later, and died of the wizard's next spell (2026-12-26).

use serde_json::{json, Value};

use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::loot::lock::WITNESS;
use crate::play::Player;

/// How far from the middle of the cloud everybody else has to stand, in metres: outside of it, and a step more.
const OUTSIDE: f64 = 6.0;
/// How far aside the cloud may be set for that, in metres: whose hand it hides stands in it still.
const ASIDE: f64 = 3.0;

/// How far above or below the hand one stands on another floor, where the cloud does not come. (The necromancer of Sorcerous Sundries at his corpse, four metres under the door of Tolna's office,
/// kept the party from its cloud there three times in a day, 2026-12-30.)
const FLOOR: f64 = 3.0;

/// The spot for a cloud over `hand` that none of `folk` stands in: right there, or a few steps aside.
fn clear_of(hand: Pos, folk: &[Pos]) -> Option<Pos> {
    let around = (0..8).map(|i| f64::from(i) * std::f64::consts::FRAC_PI_4).map(|turn| [hand[0] + ASIDE * turn.cos(), hand[1], hand[2] + ASIDE * turn.sin()]);
    std::iter::once(hand).chain(around).find(|spot| folk.iter().all(|at| (at[1] - spot[1]).abs() > FLOOR || flat_distance(*at, *spot) > OUTSIDE))
}

/// The spot for a cloud over `hand`, at work at `what`, that nobody stands in but the party: None where somebody is too near.
pub(in crate::play::story::loot) fn clear_of_folk(player: &mut Player, what: &str, hand: Pos) -> Result<Option<Pos>, BridgeError> {
    let party = player.bridge.players()?;
    let around: Vec<String> = player.bridge.characters_around(what, WITNESS)?.into_iter().filter(|c| !party.iter().any(|m| same(m, c))).collect();
    // (Nor are those the party has called up any strangers: a deva, Us and an elemental stood about Astarion at Rainforest's door, and no cloud was called up for a quarter of a minute,
    // 2026-12-30.)
    let asks: Vec<Value> = around.iter().flat_map(|c| [json!({ "query": "IsDead", "args": [c, null] }), json!({ "query": "IsPartyMember", "args": [c, 1, null] })]).collect();
    let told = player.bridge.batch(&asks)?;
    let yes = |k: usize, at: &str| told.get(k).and_then(|a| a.pointer(at)).and_then(Value::as_i64) == Some(1);
    let living: Vec<&String> = around.iter().enumerate().filter(|(i, _)| !yes(2 * i, "/args/1") && !yes(2 * i + 1, "/args/2")).map(|(_, c)| c).collect();
    let mut folk = Vec::new();
    for one in living {
        folk.extend(player.bridge.position(one)?);
    }
    let spot = clear_of(hand, &folk);
    if spot.is_none() {
        log_info!(super::LOG, "no fog is called up at {what}: somebody would stand in it");
    }
    Ok(spot)
}

/// How far to the side of the way they face somebody is taken to see one who hides, as the cosine of the angle: all before them, and a little behind the line of their shoulders (the game's own cone is the narrower).
const ASKANCE: f64 = -0.2;

/// Whether somebody at `from`, turned by `turned` degrees (as the game's `GetRotation` gives it: one turned by none looks down the
/// map), has `to` before it.
pub(in crate::play::story::loot) fn faces(from: Pos, turned: f64, to: Pos) -> bool {
    let (east, north) = (to[0] - from[0], to[2] - from[2]);
    let far = east.hypot(north);
    let turned = turned.to_radians();
    far < 1.0 || -(east * turned.sin() + north * turned.cos()) / far >= ASKANCE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cloud_is_over_nobody_but_the_hand_it_hides() {
        let hand = [10.0, 0.0, 10.0];
        assert_eq!(clear_of(hand, &[]), Some(hand));
        assert_eq!(clear_of(hand, &[[20.0, 0.0, 10.0]]), Some(hand), "far enough off");
        let aside = clear_of(hand, &[[14.0, 0.0, 10.0]]).unwrap();
        assert!(flat_distance(aside, [14.0, 0.0, 10.0]) > OUTSIDE && flat_distance(aside, hand) <= ASIDE + 0.01, "set aside from somebody at the counter");
        assert_eq!(clear_of(hand, &[[11.0, 0.0, 10.0]]), None, "beside the hand itself");
        assert_eq!(clear_of(hand, &[[15.0, 0.0, 10.0], [5.0, 0.0, 10.0]]), None, "from both sides");
    }

    #[test]
    fn whoever_stands_a_floor_below_is_not_in_the_cloud() {
        assert_eq!(clear_of([11.3, 30.2, -79.0], &[[14.3, 26.2, -77.1], [12.6, 26.2, -75.4]]), Some([11.3, 30.2, -79.0]));
        assert_eq!(clear_of([0.0, 1.0, 0.0], &[[1.0, 0.0, 0.0], [-1.0, 2.0, 0.0]]), None, "a step or two up is the same floor");
    }

    #[test]
    fn one_faces_what_lies_before_it() {
        // (The Tabernacle's vicar, as the game had him: the hatch lies behind him; and Gale, who looked at the host.)
        assert!(!faces([109.2, 45.1, -14.6], -179.1, [102.9, 44.4, -30.3]));
        assert!(faces([109.2, 45.1, -14.6], -179.1, [109.0, 44.4, -2.0]));
        assert!(faces([109.2, 45.1, -14.6], -179.1, [125.0, 44.4, -14.0]), "at its side it counts as seen");
    }
}
