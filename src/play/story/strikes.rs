//! Where a thing or somebody is struck from: what is hit from one spot only, and who is not in sight from here.

use crate::bridge::osi::{same, Pos};
use crate::bridge::BridgeError;
use crate::play::Player;

/// Whether `obj` is somebody alive whom `who` does not see from where it stands: a wall or a shut door is between them, and the way
/// leads on. (Eighteen fire bolts were cast at Dolor through the door whose opening starts his scene, 2026-12-16.)
pub(super) fn out_of_sight(player: &Player, who: &str, obj: &str) -> Result<bool, BridgeError> {
    Ok(player.bridge.is("IsCharacter", obj)? && !player.bridge.is("IsDead", obj)? && !player.bridge.sees(who, obj)?)
}

/// What is struck from one spot only, with the spot: the Selûnite outpost's moonstone hangs on its statue's staff over the
/// gate and is hit from before the gate, on the bridge's side (tried 2026-12-14: from inside the fort fire bolts, magic
/// missiles and crossbow bolts were all loosed at it and none landed, the statue standing between; one bolt from here broke it).
const STANDS: [(&str, Pos); 1] = [("S_UND_Gem_42fed6e4-c2b9-415f-be94-0e4a0d873c7f", [154.0, 58.8, -219.3])];
/// How far from such a thing the walk to its spot begins (farther off, the thing itself is journeyed to).
pub(super) const STAND_NEAR: f64 = 40.0;
/// How near its spot the striker stands to strike from it.
pub(super) const ON_THE_SPOT: f64 = 1.5;
/// The shot with the bow or crossbow in hand.
pub(super) const WEAPON_SHOT: &str = "Projectile_MainHandAttack";

/// The spot `obj` is struck from, where it is struck from one only.
pub(super) fn stand(obj: &str) -> Option<Pos> {
    STANDS.iter().find(|(thing, _)| same(thing, obj)).map(|(_, spot)| *spot)
}
