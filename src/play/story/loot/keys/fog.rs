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

/// The spot for a cloud over `hand` that none of `folk` stands in: right there, or a few steps aside.
fn clear_of(hand: Pos, folk: &[Pos]) -> Option<Pos> {
    let around = (0..8).map(|i| f64::from(i) * std::f64::consts::FRAC_PI_4).map(|turn| [hand[0] + ASIDE * turn.cos(), hand[1], hand[2] + ASIDE * turn.sin()]);
    std::iter::once(hand).chain(around).find(|spot| folk.iter().all(|at| flat_distance(*at, *spot) > OUTSIDE))
}

/// The spot for a cloud over `hand`, at work at `what`, that nobody stands in but the party: None where somebody is too near.
pub(in crate::play::story::loot) fn clear_of_folk(player: &mut Player, what: &str, hand: Pos) -> Result<Option<Pos>, BridgeError> {
    let party = player.bridge.players()?;
    let around: Vec<String> = player.bridge.characters_around(what, WITNESS)?.into_iter().filter(|c| !party.iter().any(|m| same(m, c))).collect();
    let asks: Vec<Value> = around.iter().map(|c| json!({ "query": "IsDead", "args": [c, null] })).collect();
    let dead = player.bridge.batch(&asks)?;
    let living: Vec<&String> = around.iter().zip(&dead).filter(|(_, a)| a.pointer("/args/1").and_then(Value::as_i64) != Some(1)).map(|(c, _)| c).collect();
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
}
