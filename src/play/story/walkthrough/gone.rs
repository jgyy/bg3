//! Steps done with whatever their own test says: a talk whose speaker is dead (nothing is left to talk to), and a side matter done by coming to a place, once the
//! party came to it.

use std::collections::BTreeMap;

use super::{Done, Goal, Objective, MAIN_LINE};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::Player;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.story");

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

/// Whether `done` is told by where the party stands, and it stands so now: an alternative of the test, never one of two that must both hold.
fn stands_by(player: &mut Player, host: &str, done: &Done) -> Result<bool, BridgeError> {
    Ok(match *done {
        Done::Near(obj, r) => player.bridge.distance(host, obj)?.is_some_and(|d| d <= r),
        // (All of the party were there a moment ago, as the test held: the host's place tells it now, a little more widely.)
        Done::AllNear(obj, r) => player.bridge.distance(host, obj)?.is_some_and(|d| d <= r + 2.0),
        Done::Either(a, b) => stands_by(player, host, a)? || stands_by(player, host, b)?,
        _ => false,
    })
}

/// The party goes on from `o`, found done: where `o` is a side matter done by standing at a place and the host stands there, it stays done wherever the party goes
/// next. (Such a step was done only while the host stood there: the spot the Masons' map marks, 3 m wide, was walked to, left for the exploring as the wall behind it
/// had been given up, found not done 15 m off and walked to again, every four seconds for as long as the bot ran, 2026-12-20: "the game is looping too fix it".)
pub(crate) fn note_come_to(player: &mut Player, host: &str, o: &'static Objective) -> Result<(), BridgeError> {
    if o.optional && !o.stays && !o.held && !player.story.came_to.contains_key(o.name) && stands_by(player, host, &o.done)? {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        player.story.came_to.insert(o.name, now);
        log_info!(LOG, "{}: come to: done with, wherever the party goes next", o.name);
    }
    Ok(())
}

/// Whether the party came to the place `o` is done by coming to (see [`note_come_to`]).
pub(super) fn came_to(player: &Player, o: &Objective) -> bool {
    player.story.came_to.contains_key(o.name)
}

/// Takes the mark off `name` (see [`note_come_to`]): its step is taken up again with the rest of what a journey back takes up.
pub(super) fn go_again(player: &mut Player, name: &str) {
    player.story.came_to.remove(name);
}

/// A game saved at `made` (seconds of the calendar) is loaded: what the party came to since, it has not come to in that game.
pub(super) fn rewind(player: &mut Player, made: u64) {
    player.story.came_to.retain(|_, at| *at <= made);
}

impl crate::play::story::Story {
    /// The side matters done by coming to a place, each with when the party came to it (seconds of the calendar), to be kept across runs.
    pub fn came_to_kept(&self) -> BTreeMap<String, u64> {
        self.came_to.iter().map(|(name, at)| (name.to_string(), *at)).collect()
    }

    /// Takes over the places a run before this one came to.
    pub fn restore_came_to(&mut self, kept: &BTreeMap<String, u64>) {
        self.came_to = kept.iter().filter_map(|(name, at)| MAIN_LINE.iter().find(|o| o.name == name).map(|o| (o.name, *at))).collect();
    }
}
