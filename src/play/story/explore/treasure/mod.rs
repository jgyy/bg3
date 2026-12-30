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

impl Treasure {
    /// Leaves the mound walked to or dug at now for good, if there is one: whether there was.
    pub(super) fn leave_mound(&mut self) -> bool {
        self.digs.leave()
    }
}

/// Whether `name` (in lower case) is one of the game's mounds of dirt.
pub(crate) fn is_mound(name: &str) -> bool {
    mounds::MOUNDS.iter().any(|(mound, _)| crate::bridge::osi::same(mound, name))
}

/// What lies under the mound `name`, once it is dug up (None: it is no mound of the game's).
pub(crate) fn under(name: &str) -> Option<&'static str> {
    mounds::MOUNDS.iter().find(|(mound, _)| crate::bridge::osi::same(mound, name)).map(|(_, under)| *under)
}

/// Has the mounds the party has noticed asked for anew: one more was noticed a moment ago.
pub(crate) fn look_anew(player: &mut Player) {
    player.story.explore.treasure.digs.look_anew();
}

/// Whether the mound `what` is done with: dug open, or left for good.
pub(crate) fn dug(player: &Player, what: &str) -> bool {
    player.story.explore.treasure.digs.is_done(what)
}

/// Whether the party is on its way to a shovel, to dig with.
pub(crate) fn fetching(player: &Player) -> bool {
    player.story.explore.treasure.digs.is_fetching()
}

/// Goes after the treasure of the level that takes a walk and a tool of its own: what is within `near` metres as the party explores,
/// all that is left once the level's ground is seen (None). The step, or None where nothing is left to go after.
pub(crate) fn hunt(player: &mut Player, who: &str, level: &str, from: Pos, name: &str, near: Option<f64>) -> Result<Option<Step>, BridgeError> {
    dig::dig(player, who, level, from, name, near)
}
