//! What is done to a thing only with another thing in hand: the Orphic Hammer's own spell on Hope's chains, and a plain blow with it on the crystals that hold
//! Orpheus's; so is the cursed portrait of the Lower City struck with the Torch of Revocation.

use serde_json::{json, Value};

use super::super::gear::HANDS;
use super::super::walkthrough::allies::hope;
use super::super::walkthrough::ending::STRUCK_WITH;
use super::super::walkthrough::{Goal, Objective};
use super::super::LOG;
use super::CAST_FROM;
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{Player, Step};

/// The spells only the one with a thing in hand knows, and the thing: the Orphic Hammer's.
const IN_HAND: [(&str, &str); 1] = [(hope::CHAIN_BREAKER, hope::HAMMER)];

/// How near its target one goes to cast such a spell, in metres: the blow's own order steps in the rest, on the target's own floor (Hope's chains are on
/// platforms of their own, a jump from the others: no blow is walked up to from those).
const IN_HAND_FROM: f64 = 4.0;

/// How near its target `spell` is cast from, in metres.
pub(in crate::play::story) fn cast_from(spell: &str) -> f64 {
    if IN_HAND.iter().any(|(known, _)| *known == spell) {
        IN_HAND_FROM
    } else {
        CAST_FROM
    }
}

/// What a plain blow at `obj` is struck with, where not anything will do.
fn struck_with(obj: &str) -> Option<&'static str> {
    STRUCK_WITH.iter().find(|(struck, _)| *struck == obj).map(|(_, thing)| *thing)
}

/// Whether what `goal` casts at is struck with `held`, and with nothing else.
pub(in crate::play::story) fn struck_by(goal: &Goal, held: &str) -> bool {
    matches!(goal, Goal::Cast(_, obj) if struck_with(obj).is_some_and(|thing| same(thing, held)))
}

/// Whether only the host may cast at `obj`: it has in hand what the blow is struck with.
pub(super) fn hosts_alone(obj: &str) -> bool {
    struck_with(obj).is_some()
}

/// Has the host take in hand what `spell` is cast at `obj` with ([`IN_HAND`], [`STRUCK_WITH`]), out of another's pack or hand too; None where it is there, or where the spell needs none.
/// (Lae'zel, who carried the Orphic Hammer, took it in hand two platforms behind Karlach at Hope's chain, and the chain was given up: nobody by it knew the blow, 2026-12-26.)
pub(super) fn taken_in_hand(player: &mut Player, o: &Objective, spell: &str, obj: &str) -> Result<Option<Step>, BridgeError> {
    let (known, struck) = (IN_HAND.iter().find(|(known, _)| *known == spell).map(|(_, thing)| *thing), struck_with(obj));
    let Some(thing) = known.or(struck) else { return Ok(None) };
    let Some(host) = player.story.host.clone() else { return Ok(None) };
    let ready = if known.is_some() {
        player.bridge.has_spell(&host, spell)?
    } else {
        let held = player.bridge.query("GetEquippedItem", &[json!(host), json!(HANDS.0), Value::Null])?;
        held.and_then(|args| args.get(2).and_then(Value::as_str).map(|item| same(item, thing))).unwrap_or(false)
    };
    if ready {
        return Ok(None);
    }
    let Some(holder) = super::super::loot::jars::holder(player, thing)? else { return Ok(None) };
    if !same(&holder, &host) {
        log_info!(LOG, "{}: {holder} hands {thing} to {host}, who is at the place", o.name);
        player.bridge.call("Unequip", &[json!(holder), json!(thing)])?;
        player.bridge.call("ToInventory", &[json!(thing), json!(host), json!(1), json!(0), json!(0)])?;
        return Ok(Some(Step::Acted(format!("{}: {thing} handed over", o.name))));
    }
    log_info!(LOG, "{}: {host} takes {thing} in hand", o.name);
    player.bridge.call("Equip", &[json!(host), json!(thing), json!(0), json!(0), json!(1)])?;
    Ok(Some(Step::Acted(format!("{}: {thing} taken in hand", o.name))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_struck_with_the_hammer_is_the_hosts_alone() {
        assert!(STRUCK_WITH.iter().all(|(obj, thing)| hosts_alone(obj) && !thing.is_empty()));
        assert_eq!(STRUCK_WITH.iter().filter(|(_, thing)| *thing == hope::HAMMER).count(), 2, "Orpheus's chains");
        assert!(!hosts_alone("S_END_BlockingDoor"));
        let (obj, thing) = STRUCK_WITH[2];
        assert!(struck_by(&Goal::Cast("Target_MainHandAttack", obj), thing), "stays in hand till the blow is struck");
        assert!(!struck_by(&Goal::Cast("Target_MainHandAttack", obj), STRUCK_WITH[0].1) && !struck_by(&Goal::Use(obj), thing));
        assert!((cast_from(hope::CHAIN_BREAKER) - IN_HAND_FROM).abs() < f64::EPSILON);
    }
}
