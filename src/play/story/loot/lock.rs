//! Locks: a locked door or container that stands between the party and where it means to go, or holds what it lives
//! on, is picked as a player picks it: whoever holds the party's thieves' tools rolls Sleight of Hand against the
//! lock (the game's own dice, asked of the story as its own scripts ask for a skill check), and the lock is open when
//! the roll succeeds (a failed one is tried again, a few times). Only where nobody could see it done: lockpicking seen
//! is a crime (the game's `Lockpicking` crime is noticed by whoever can see from within 20 m, or hear from within 6),
//! and what a crime sets off is a town against the party. What belongs to somebody is not picked at all.
//!
//! (The game's own picking is a click on the lock that the story's calls cannot make: `Use` on a locked thing only
//! tells the story it was used locked, `GLO_UsedLockedItem`. The roll and the unlocking are what it comes to.)

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::Player;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.lock");

/// What the party's thieves' tools are made from (the kit the game's own lockpicking asks for).
pub(crate) const KIT: &str = "OBJ_Kit_ThievesTools_e32a200c-5b63-414d-ae57-00e7b38f125b";
/// The name the roll's answer comes by (`RollResult`).
pub(crate) const ROLL: &str = "bg3bot_pick";
/// The skill rolled.
const SKILL: &str = "SleightOfHand";
/// The difficulty of a lock by act (the game's own classes: a medium one).
const DIFFICULTY: [(&str, &str); 3] =
    [("1", "Act1_Medium_fa621d38-6f83-4e42-a55c-6aa651a75d46"), ("2", "Act2_Medium_89f0acd4-346f-479d-8b7a-1a3eb5382f6d"), ("3", "Act3_Medium_77cee1c4-384a-4217-b670-67db3c7add57")];
/// How long a locked container somebody could see picked is left before it is asked about again.
pub(crate) const DEFER: Duration = Duration::from_secs(180);
/// How far from a lock somebody who is alive and not of the party is a witness, in metres (the crime is seen from 20,
/// and a little more is kept: they walk).
pub(crate) const WITNESS: f64 = 26.0;
/// How many times a lock is tried before it is left (a roll may fail).
const TRIES: u32 = 6;
/// How long between two tries, in the game's time.
const BETWEEN: Duration = Duration::from_secs(2);
/// The least of that in the bot's own time.
const LEAST_BETWEEN: Duration = Duration::from_millis(700);
/// How long a roll asked for is waited on before it counts as lost.
const ANSWER: Duration = Duration::from_secs(3);

/// How the picking of a lock stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Picked {
    /// the lock is open (it was never shut, or it has been opened)
    Open,
    /// a try is under way: to be asked again
    Underway,
    /// it is not picked, and why
    No(&'static str),
}

/// One lock's tries.
#[derive(Debug, Clone, Copy)]
struct Tries {
    /// how many rolls were asked for
    n: u32,
    /// when the last was asked for
    at: Instant,
    /// the newest event when the roll in the air was asked for (None: none is)
    asked: Option<i64>,
}

/// What the picking of locks remembers.
#[derive(Debug, Clone, Default)]
pub struct Locks {
    /// the tries, by the lock's name
    tries: HashMap<String, Tries>,
    /// the passages whose lock was not to be picked, and when (see [`Locks::may_pick`])
    refused: HashMap<String, Instant>,
}

/// How long a passage whose lock was not to be picked is left out of the ways.
const PASSAGE_LEFT: Duration = Duration::from_secs(600);

impl Locks {
    /// Notes that the lock of the passage `door` was not to be picked (rolls lost, somebody looking, somebody's).
    pub(crate) fn refuse(&mut self, door: &str) {
        self.refused.insert(door.to_string(), Instant::now());
    }

    /// Whether the lock of the passage `door` may be tried: not refused of late.
    pub(crate) fn may_pick(&self, door: &str) -> bool {
        self.refused.get(door).is_none_or(|at| at.elapsed() >= PASSAGE_LEFT)
    }

    /// How the picking of `what` stands, `gap` being how long between two tries: Some(true) while a try is waited for or
    /// the gap is not out, Some(false) once the tries are used up, None when a try may be made now.
    fn standing(&self, what: &str, gap: Duration) -> Option<bool> {
        match self.tries.get(what) {
            Some(t) if t.asked.is_some() || t.at.elapsed() < gap => Some(true),
            Some(t) if t.n >= TRIES => Some(false),
            _ => None,
        }
    }

    /// Notes a roll asked for at `what`, the newest event being `cursor`; how many there have been.
    fn asked_for(&mut self, what: &str, cursor: i64) -> u32 {
        let entry = self.tries.entry(what.to_string()).or_insert(Tries { n: 0, at: Instant::now(), asked: None });
        *entry = Tries { n: entry.n + 1, at: Instant::now(), asked: Some(cursor) };
        entry.n
    }
}

/// The difficulty class of a lock on `level` (the act's medium one).
pub(super) fn difficulty(level: Option<&str>) -> &'static str {
    let act = match level.unwrap_or_default().split('_').next().unwrap_or_default() {
        "WLD" | "CRE" | "Cre" | "TUT" => "1",
        "SCL" => "2",
        _ => "3",
    };
    DIFFICULTY.iter().find(|(a, _)| *a == act).map_or(DIFFICULTY[2].1, |(_, class)| class)
}

/// Whether `who` holds thieves' tools (a lock is picked by whoever holds them: the host does, or none is picked).
pub(crate) fn equipped(player: &Player, who: &str) -> Result<bool, BridgeError> {
    Ok(player.bridge.query("GetItemByTemplateInInventory", &[json!(KIT), json!(who), Value::Null])?.is_some())
}

/// Why `what` is not to be picked just now, if it is not: it is somebody's, or somebody who is not of the party could
/// see (or hear) it done.
pub(crate) fn forbidden(player: &mut Player, what: &str) -> Result<Option<&'static str>, BridgeError> {
    let owner = player.bridge.query("GetOwner", &[json!(what), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_str).map(str::to_string));
    if owner.is_some_and(|o| !o.is_empty() && !o.starts_with("NULL_")) {
        return Ok(Some("it is somebody's"));
    }
    let party = crate::play::story::party(player)?;
    let around: Vec<String> = player.bridge.characters_around(what, WITNESS)?.into_iter().filter(|c| !party.iter().any(|m| same(m, c))).collect();
    for chunk in around.chunks(40) {
        let asks: Vec<Value> = chunk.iter().map(|c| json!({ "query": "IsDead", "args": [c, null] })).collect();
        let answers = player.bridge.batch(&asks)?;
        if answers.iter().any(|a| a.get("ok").and_then(Value::as_bool) == Some(true) && a.pointer("/args/1").and_then(Value::as_i64) == Some(0)) {
            return Ok(Some("somebody could see it done"));
        }
    }
    Ok(None)
}

/// Picks the lock of `what` (a door or a container), asked again and again until it is open or left: `who` (the host,
/// holding the party's thieves' tools) rolls Sleight of Hand against it, and the lock is open on a success, tried
/// again a moment later on a failure.
pub(crate) fn pick(player: &mut Player, who: &str, what: &str) -> Result<Picked, BridgeError> {
    if !player.bridge.is("IsLocked", what)? {
        player.story.loot.locks.tries.remove(what);
        return Ok(Picked::Open);
    }
    // The answer to the roll asked for, if it came.
    if let Some(since) = player.story.loot.locks.tries.get(what).and_then(|t| t.asked) {
        let answer = player.state.rolls.get(ROLL).filter(|(seq, target, _)| *seq > since && same(target, what)).map(|(_, _, success)| *success);
        let waited = player.story.loot.locks.tries.get(what).is_some_and(|t| t.at.elapsed() < ANSWER);
        match answer {
            Some(true) => {
                log_info!(LOG, "{who} picked the lock of {what}");
                player.bridge.call("Unlock", &[json!(what), json!(who)])?;
                player.story.loot.locks.tries.remove(what);
                return Ok(Picked::Open);
            }
            Some(false) => log_info!(LOG, "{who} failed to pick the lock of {what}"),
            None if waited => return Ok(Picked::Underway),
            None => {}
        }
        if let Some(t) = player.story.loot.locks.tries.get_mut(what) {
            t.asked = None;
            t.at = Instant::now();
        }
    }
    let gap = BETWEEN.div_f64(player.speed.max(1.0)).max(LEAST_BETWEEN);
    match player.story.loot.locks.standing(what, gap) {
        Some(true) => return Ok(Picked::Underway),
        Some(false) => return Ok(Picked::No("the rolls did not open it")),
        None => {}
    }
    if let Some(why) = forbidden(player, what)? {
        return Ok(Picked::No(why));
    }
    if !equipped(player, who)? {
        return Ok(Picked::No("the host holds no thieves' tools"));
    }
    let class = difficulty(player.state.level.as_deref());
    let n = player.story.loot.locks.asked_for(what, player.state.cursor);
    log_info!(LOG, "{who} tries the lock of {what} with the thieves' tools (try {n} of {TRIES}; nobody to see it)");
    player.bridge.call("RequestPassiveRoll", &[json!(who), json!(what), json!("SkillCheck"), json!(SKILL), json!(class), json!(0), json!(ROLL)])?;
    Ok(Picked::Underway)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lock_is_tried_a_few_times_with_a_wait_for_each_roll() {
        let mut locks = Locks::default();
        let gap = Duration::from_secs(60);
        assert_eq!(locks.standing("chest", gap), None, "never tried: a try may be made");
        assert_eq!(locks.asked_for("chest", 10), 1);
        assert_eq!(locks.standing("chest", Duration::ZERO), Some(true), "a roll in the air is waited for");
        locks.tries.get_mut("chest").unwrap().asked = None;
        assert_eq!(locks.standing("chest", gap), Some(true), "and the gap after it");
        assert_eq!(locks.standing("chest", Duration::ZERO), None, "then tried again");
        for _ in 1..TRIES {
            locks.asked_for("chest", 20);
        }
        locks.tries.get_mut("chest").unwrap().asked = None;
        assert_eq!(locks.standing("chest", Duration::ZERO), Some(false), "the tries used up: left");
        assert_eq!(locks.standing("door", Duration::ZERO), None, "another lock has its own");
    }

    #[test]
    fn a_lock_is_as_hard_as_its_act() {
        assert!(difficulty(Some("WLD_Main_A")).starts_with("Act1_"));
        assert!(difficulty(Some("CRE_Main_A")).starts_with("Act1_"));
        assert!(difficulty(Some("SCL_Main_A")).starts_with("Act2_"));
        assert!(difficulty(Some("CTY_Main_A")).starts_with("Act3_"));
        assert!(difficulty(None).starts_with("Act3_"));
    }
}
