//! Steps whose speaker is dead: nothing is left to talk to, and the step is done with.

use super::{Goal, Objective};
use crate::bridge::BridgeError;
use crate::play::Player;

/// Whether `o` is a talk with somebody who is dead (the host walked up to the body of Benryn, "ask the freed Benryn whom he looks for", and back
/// again for minutes: the quest's steps could never be reached, and the step's own done-test knew nothing of his death, 2026-12-20): a talk of that
/// kind is done with, whatever its own test says, as no dead man answers. (A conversation with the dead by a spell is the corpse's own
/// business, `play::dead`.)
pub(super) fn nobody_to_talk_to(player: &Player, o: &Objective) -> Result<bool, BridgeError> {
    match o.goal {
        Goal::Talk(who) => player.bridge.is("IsDead", who),
        _ => Ok(false),
    }
}
