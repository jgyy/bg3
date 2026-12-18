//! Treasure hunting: what a land hides, and how the party gets at each kind of it, as a player does who leaves nothing behind.
//!
//! - Buried under a mound of dirt: dug up with a shovel the host carries ([`dig`]).
//! - In a chest, a crate, a sack, on a body: emptied as the party comes by (`story::loot`), a lock picked with thieves' tools, opened
//!   with its key or broken down by the party (`story::loot::lock`), a trap on it made safe first (`story::loot::traps`).
//! - Behind what only a blow opens (a sturdy door, a wall built to be broken, rubble): struck down by whoever of the party harms it
//!   (`story::strikes`).
//! - Behind a lever, a switch or a button: each tried once as the party comes by (`explore::tinker`).
//! - Lying about loose, or written in a book: picked up and read (`story::loot::loose`, `story::loot::books`).

mod dig;
mod mounds;

pub(super) use dig::MOUND_NEAR;

use crate::bridge::osi::Pos;
use crate::bridge::BridgeError;
use crate::play::{Player, Step};

/// What treasure hunting remembers.
#[derive(Debug, Clone, Default)]
pub(crate) struct Treasure {
    /// the mounds dug and to dig, and the shovel for them
    digs: dig::Digs,
}

/// Goes after the treasure of the level that takes a walk and a tool of its own: what is within `near` metres as the party explores,
/// all that is left once the level's ground is seen (None). The step, or None where nothing is left to go after.
pub(super) fn hunt(player: &mut Player, who: &str, level: &str, from: Pos, name: &str, near: Option<f64>) -> Result<Option<Step>, BridgeError> {
    dig::dig(player, who, level, from, name, near)
}
