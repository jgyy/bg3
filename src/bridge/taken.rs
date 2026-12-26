//! What the bot has taken off the game's own count of what a character's rests give it (spell slots, rages, dice ...).
//!
//! The game charges nothing for what the story orders, and so its HUD showed every slot and rage as unspent, whatever the bot had written down as spent. What
//! is spent is taken off by a boost of the game's own (`ActionResource(Rage,-1,0)`, one for each), which the HUD's icons show at once and which is lifted as a rest
//! brings the thing back. ("on the existing UI do update the replenishable resources there", the user, 2026-12-26.) The bot's own reckoning goes on from what the game
//! would say without them ([`Bridge::resource`]).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::osi::guid;
use super::{Bridge, BridgeError};

/// What the bot's boosts are told apart by from the game's own.
const SOURCE: &str = "bg3bot";
/// No character as their cause.
const NOBODY: &str = "NULL_00000000-0000-0000-0000-000000000000";
/// How long the game is given to show a change (three frames of it were seen, under a twelfth of a second).
const SHOWS: Duration = Duration::from_millis(250);

/// How long the game takes to lift a boost, waited for before a save is asked for.
const FRAMES: Duration = Duration::from_millis(100);
/// How long it is given to take down what a save holds.
const SAVES: Duration = Duration::from_millis(2500);

/// How many of one thing are taken off a character's count.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Off {
    /// how many
    now: u32,
    /// how many before the last change
    before: u32,
    /// when that was
    changed: Instant,
}

impl Off {
    /// How many the game's answer lacks: while a change may not have reached it yet the fewer of the two, so that nothing spent is taken for unspent.
    fn lacks(&self, since: Duration) -> u32 {
        if since < SHOWS {
            self.now.min(self.before)
        } else {
            self.now
        }
    }
}

/// What is taken off, by whose (GUID), which and of what level, in the story `story` (every loaded game is one of its own).
#[derive(Debug, Default)]
struct Counts {
    /// the story it was taken off in
    story: Option<i64>,
    /// what is
    off: HashMap<(String, String, i64), Off>,
    /// till when nothing is taken off: a save is being made, and is to hold none of it
    paused: Option<Instant>,
}

/// What is taken off, for all that share the connection.
#[derive(Debug, Clone, Default)]
pub(super) struct Taken(Arc<Mutex<Counts>>);

/// The boost that takes one of `name`, of `level`, off a character's count.
fn boost(name: &str, level: i64) -> String {
    format!("ActionResource({name},-1,{level})")
}

/// The call that lifts such boosts off `who`: one, or all.
fn lift(who: &str, name: &str, level: i64, one: bool) -> Value {
    json!({ "call": "RemoveBoosts", "args": [who, boost(name, level), i64::from(one), SOURCE, NOBODY] })
}

impl Bridge {
    /// How many of `name`, of `level`, the game's count of `who` lacks because the bot took them off.
    pub(crate) fn taken_off(&self, who: &str, name: &str, level: i64) -> f64 {
        let Ok(counts) = self.taken.0.lock() else { return 0.0 };
        counts.off.get(&(guid(who).to_string(), name.to_string(), level)).map_or(0.0, |off| f64::from(off.lacks(off.changed.elapsed())))
    }

    /// Whether what is taken off is known for the story of the number `story`: not until [`Bridge::give_all_back`] is through in it.
    pub(crate) fn taken_in(&self, story: i64) -> bool {
        self.taken.0.lock().is_ok_and(|counts| counts.story == Some(story))
    }

    /// Lifts whatever the bot took off `everybody`'s counts of `things` (a name and a level each), in a story just loaded, whose save may hold any of it, or as the bot stops.
    pub(crate) fn give_all_back(&self, story: Option<i64>, everybody: &[String], things: &[(&str, i64)]) -> Result<(), BridgeError> {
        if let Ok(mut counts) = self.taken.0.lock() {
            *counts = Counts::default();
        }
        let calls: Vec<Value> = everybody.iter().flat_map(|who| things.iter().map(move |(name, level)| lift(who, name, *level, false))).collect();
        self.batch(&calls)?;
        if let Ok(mut counts) = self.taken.0.lock() {
            counts.story = story;
        }
        Ok(())
    }

    /// Lifts all that is taken off in the story under way for a save to be made, and takes nothing off for a while: loaded without the bot, a save that held the boosts would leave a character
    /// short for good. Waits the moment the game needs for it; whether there was anything to lift.
    pub(crate) fn lift_for_a_save(&self) -> Result<bool, BridgeError> {
        let Ok(off) = self.taken.0.lock().map(|counts| counts.off.iter().filter(|(_, off)| off.now > 0).map(|(what, _)| what.clone()).collect::<Vec<_>>()) else { return Ok(false) };
        if off.is_empty() {
            return Ok(false);
        }
        self.batch(&off.iter().map(|(who, name, level)| lift(who, name, *level, false)).collect::<Vec<_>>())?;
        if let Ok(mut counts) = self.taken.0.lock() {
            counts.off.clear();
            counts.paused = Some(Instant::now() + SAVES);
        }
        std::thread::sleep(FRAMES);
        Ok(true)
    }

    /// Has the game's count of `who` lack `wanted` of `name`, of `level` (no more than there are); whether anything changed.
    pub(crate) fn take_off(&self, who: &str, name: &str, level: i64, wanted: u32) -> Result<bool, BridgeError> {
        let key = (guid(who).to_string(), name.to_string(), level);
        let (now, paused) = self.taken.0.lock().map_or((0, true), |counts| (counts.off.get(&key).map_or(0, |off| off.now), counts.paused.is_some_and(|till| Instant::now() < till)));
        if wanted == now || paused {
            return Ok(false);
        }
        let has = self.resource(who, name, level)?.unwrap_or(0.0).max(0.0);
        // (Read as a whole number: the game counts none of these in parts.)
        let wanted = wanted.min(has as u32);
        if wanted == now {
            return Ok(false);
        }
        let calls: Vec<Value> = if wanted > now {
            (now..wanted).map(|_| json!({ "call": "AddBoosts", "args": [who, boost(name, level), SOURCE, NOBODY] })).collect()
        } else {
            (wanted..now).map(|_| lift(who, name, level, true)).collect()
        };
        self.batch(&calls)?;
        if let Ok(mut counts) = self.taken.0.lock() {
            counts.off.insert(key, Off { now: wanted, before: now, changed: Instant::now() });
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_the_game_may_not_show_yet_counts_for_the_fewer() {
        let spent = Off { now: 2, before: 1, changed: Instant::now() };
        assert_eq!((spent.lacks(Duration::ZERO), spent.lacks(SHOWS)), (1, 2), "one more spent: not added back twice while the game counts it still");
        let rested = Off { now: 0, before: 3, changed: Instant::now() };
        assert_eq!((rested.lacks(Duration::ZERO), rested.lacks(SHOWS)), (0, 0));
    }

    #[test]
    fn the_boost_takes_one_off() {
        assert_eq!(boost("SpellSlot", 3), "ActionResource(SpellSlot,-1,3)");
        assert_eq!(lift("k", "Rage", 0, true)["args"][2], 1);
    }
}
