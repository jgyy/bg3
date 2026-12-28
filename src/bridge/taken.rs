//! What the bot has taken off the game's own count of what a character's rests give it (spell slots, rages, dice ...).
//!
//! The game charges nothing for what the story orders, and so its HUD showed every slot and rage as unspent, whatever the bot had written down as spent. ("on the existing UI do update the
//! replenishable resources there", the user, 2026-12-26.) So what is spent is spent of the game's own count too, by the function the game itself spends it with ([`Bridge::settle`], the bridge's
//! `POST /resources`): the HUD shows a square of four left empty, a save holds what was left, and a rest brings it back as it does a player's.
//!
//! Where the bridge cannot do that (one of before, or another build of the game), it is taken off by a boost of the game's own (`ActionResource(Rage,-1,0)`, one for each), lifted as a rest brings
//! the thing back. Such a boost lowers the most there may be with what there is: three slots, one of them spent, were shown as two full ones and none empty, and so "always not updated when spell
//! slot is used" (the user, 2026-12-28).
//!
//! The bot's own reckoning goes on from what the game would say had it spent nothing ([`Bridge::resource`]).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{json, Value};

use super::osi::guid;
use super::{Bridge, BridgeError};
use crate::base::lenient;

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

/// The resources by the ids the game's data give them (`ActionResourceDefinitions.lsx`).
const IDS: [(&str, &str); 20] = [
    ("BonusActionPoint", "420c8df5-45c2-4253-93c2-7ec44e127930"),
    ("SpellSlot", "d136c5d9-0ff0-43da-acce-a74a07f8d6bf"),
    ("WarlockSpellSlot", "e9127b70-22b7-42a1-b172-d02f828f260a"),
    ("Rage", "6740f9f4-125d-4321-89e0-771fccd64622"),
    ("SuperiorityDie", "f82e9e53-1391-4555-95b3-ad52c3b8e259"),
    ("ChannelDivinity", "028304ef-e4b7-4dfb-a7ec-cd87865cdb16"),
    ("ChannelOath", "c0503ecf-c3cd-4719-9cfd-05460a1db95a"),
    ("KiPoint", "46d3d228-04e0-4a43-9a2e-78137e858c14"),
    ("SorceryPoint", "46886ba5-6505-4875-a747-ac14118e1e08"),
    ("BardicInspiration", "46bbeb43-9973-40fb-a11f-e386bc425a8e"),
    ("LayOnHandsCharge", "c2d059f8-7369-4701-9a4c-f85c55d04db3"),
    ("WildShape", "68542019-178b-4f43-b9d3-51ab8e7b286b"),
    ("WarPriestActionPoint", "30cca4c5-a808-4c96-bd1c-f57bbb92dc1d"),
    ("ArcaneRecoveryPoint", "74737a08-7a77-457b-9740-ae363be2b80f"),
    ("NaturalRecoveryPoint", "d1abb9dc-817c-4a4c-8044-d86c6670b937"),
    ("LuckPoint", "754141b8-98d5-4345-8031-eaa5a0df214d"),
    ("TidesOfChaos", "733e3365-082c-4a0a-8df9-98273c23186e"),
    ("WeaponActionPoint", "efd09352-551d-4f4f-9382-2e510a0f6dba"),
    ("ArcaneShot", "2de674bc-8f69-4b57-8fea-ca7632f20935"),
    ("FungalInfestationCharge", "281f289d-3c0b-433a-a7ed-0505be88ec9e"),
];
/// How often the game's own counts are looked at though nothing was spent: what it gave back twice over (a spell that recovers slots gives them back itself) is taken off again.
const LOOKED: Duration = Duration::from_secs(2);

/// One of the things a character's rests give it, and how many of it are spent by the bot's count.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Spent {
    /// whose
    pub(crate) who: String,
    /// which, by the game's name
    pub(crate) name: &'static str,
    /// of what level (0 for what has none)
    pub(crate) level: i64,
    /// how many are spent
    pub(crate) spent: u32,
}

impl Spent {
    /// What it is noted under.
    fn key(&self) -> (String, String, i64) {
        (guid(&self.who).to_string(), self.name.to_string(), self.level)
    }
}

/// How many of one thing are spent of the game's own count.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Real {
    /// how many the bot's count said were
    told: u32,
    /// how many were (no more than there were)
    off: u32,
}

/// What the game counts of one thing: how many are left, and the most there may be.
#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(default)]
struct Count {
    /// how many are left (None: the character has no such thing)
    #[serde(deserialize_with = "lenient::float_opt")]
    value: Option<f64>,
    /// the most there may be
    #[serde(deserialize_with = "lenient::float_opt")]
    most: Option<f64>,
}

/// By how many the game's count (`value` of `most`) is to change for `spent` to be spent where `off` were: what was spent since goes, what is spent no more comes back unless the game brought it
/// back itself, and never is there more than what is spent leaves.
fn change(value: f64, most: f64, off: u32, spent: u32) -> f64 {
    let (off, spent) = (f64::from(off), f64::from(spent));
    let then = if spent > off { value - (spent - off) } else { value + (off - spent).min((most - value - spent).max(0.0)) };
    let then = if spent > 0.0 { then.min(most - spent) } else { then };
    then.max(0.0) - value
}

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
    /// what is, by boosts
    off: HashMap<(String, String, i64), Off>,
    /// what is spent of the game's own count
    real: HashMap<(String, String, i64), Real>,
    /// when that count was looked at last
    looked: Option<Instant>,
    /// whether the bridge cannot spend of it, so that boosts are to do
    by_boosts: bool,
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
        let key = (guid(who).to_string(), name.to_string(), level);
        let by_boosts = counts.off.get(&key).map_or(0, |off| off.lacks(off.changed.elapsed()));
        f64::from(by_boosts + counts.real.get(&key).map_or(0, |real| real.off))
    }

    /// Whether what is spent has been told to the game's counts since the bot started: before that they are not to be reckoned with.
    pub(crate) fn reckoned(&self) -> bool {
        self.taken.0.lock().is_ok_and(|counts| counts.by_boosts || counts.looked.is_some())
    }

    /// What the game counts of each of `asks` once it is changed by as many as stand beside it; None where the bridge has no part in the game's own count.
    fn counts(&self, asks: &[(&Spent, f64)]) -> Result<Option<Vec<Count>>, BridgeError> {
        let ids: HashMap<&str, &str> = HashMap::from(IDS);
        let asked: Vec<Value> = asks.iter().map(|(s, by)| json!({ "who": guid(&s.who), "resource": ids.get(s.name), "level": s.level, "by": by })).collect();
        match self.post("/resources", &Value::from(asked)) {
            Ok(said) => Ok(Some(said.as_array().map(|all| all.iter().map(lenient::model).collect()).unwrap_or_default())),
            Err(BridgeError::Refused { status: 404, .. }) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Has the game's own counts tell what is spent of each of `all`: by the function the game spends them with. Looked at where the bot's count has changed, and now and then besides where `often`.
    /// What was changed, for the log; None where the bridge cannot (boosts are to do then, [`Bridge::take_off`]).
    pub(crate) fn settle(&self, all: &[Spent], often: bool) -> Result<Option<Vec<String>>, BridgeError> {
        let known: Vec<Option<Real>> = {
            let Ok(counts) = self.taken.0.lock() else { return Ok(None) };
            if counts.by_boosts {
                return Ok(None);
            }
            let known: Vec<Option<Real>> = all.iter().map(|s| counts.real.get(&s.key()).copied()).collect();
            let due = often && counts.looked.is_none_or(|at| at.elapsed() >= LOOKED);
            if !due && all.iter().zip(&known).all(|(s, real)| real.map_or(s.spent == 0, |real| real.told == s.spent)) {
                return Ok(Some(Vec::new()));
            }
            known
        };
        let asks: Vec<(&Spent, f64)> = all.iter().map(|s| (s, 0.0)).collect();
        let Some(now) = self.counts(&asks)? else {
            if let Ok(mut counts) = self.taken.0.lock() {
                counts.by_boosts = true;
            }
            return Ok(None);
        };
        let (mut noted, mut changes) = (Vec::new(), Vec::new());
        for ((s, known), count) in all.iter().zip(known).zip(now) {
            let (Some(value), Some(most)) = (count.value, count.most) else {
                noted.push((s.key(), Real { told: s.spent, off: 0 }));
                continue;
            };
            // (Not looked at before in this story: what a save lacks of the most is what was spent as it was made.)
            let off = known.map_or_else(|| s.spent.min((most - value).max(0.0) as u32), |real| real.off);
            let by = change(value, most, off, s.spent);
            if by != 0.0 {
                changes.push((s, by, value, most));
            }
            noted.push((s.key(), Real { told: s.spent, off: s.spent.min((value + f64::from(off)).min(most.max(value)) as u32) }));
        }
        if !changes.is_empty() {
            self.counts(&changes.iter().map(|(s, by, ..)| (*s, *by)).collect::<Vec<_>>())?;
        }
        if let Ok(mut counts) = self.taken.0.lock() {
            counts.real.extend(noted);
            if often {
                counts.looked = Some(Instant::now());
            }
        }
        Ok(Some(
            changes
                .iter()
                .map(|(s, by, value, most)| format!("{} {}{}: {value} to {} of {most}", guid(&s.who), s.name, if s.level > 0 { s.level.to_string() } else { String::new() }, value + by))
                .collect(),
        ))
    }

    /// Whether some count was changed a moment ago, so that the game may not show it yet: what is left is told too low then. (All of them are, as they are taken off again after a save: Shadowheart, three of
    /// her seven slots left, was said to have "0 of its 3" and a long rest asked for, 2026-12-28.)
    pub(crate) fn unsettled(&self) -> bool {
        self.taken.0.lock().is_ok_and(|counts| counts.off.values().any(|off| off.changed.elapsed() < SHOWS))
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
    pub(crate) fn take_off(&self, who: &str, name: &'static str, level: i64, wanted: u32) -> Result<bool, BridgeError> {
        if let Some(changed) = self.settle(&[Spent { who: who.to_string(), name, level, spent: wanted }], false)? {
            return Ok(!changed.is_empty());
        }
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
    fn the_games_own_count_follows_the_bots() {
        assert_eq!(change(4.0, 4.0, 0, 1), -1.0, "a slot spent");
        assert_eq!(change(1.0, 4.0, 3, 0), 3.0, "all of them back, by the bot's count alone");
        assert_eq!(change(4.0, 4.0, 3, 0), 0.0, "a rest brought them back already");
        assert_eq!(change(1.0, 4.0, 3, 2), 1.0, "a spell refused: its slot is there again");
        assert_eq!(change(3.0, 4.0, 2, 2), -1.0, "a slot recovered by the bot's count and by the spell too: once is enough");
        assert_eq!(change(1.0, 4.0, 1, 1), 0.0, "two dice more went as the blows landed: the game's own affair");
        assert_eq!(change(1.0, 4.0, 0, 2), -1.0, "no more than there are");
        assert_eq!(change(2.0, 1.0, 0, 0), 0.0, "an action given beyond the most stays");
    }

    #[test]
    fn a_count_that_is_none_is_read_as_none() {
        let read = |v: Value| lenient::model::<Count>(&v);
        assert_eq!(read(json!({ "value": 3.0, "most": 4.0 })), Count { value: Some(3.0), most: Some(4.0) });
        assert_eq!((read(json!({ "value": null, "most": null })), read(json!({ "error": "no character" }))), (Count::default(), Count::default()));
    }

    #[test]
    fn the_boost_takes_one_off() {
        assert_eq!(boost("SpellSlot", 3), "ActionResource(SpellSlot,-1,3)");
        assert_eq!(lift("k", "Rage", 0, true)["args"][2], 1);
    }
}
