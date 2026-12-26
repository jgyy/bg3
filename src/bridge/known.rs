//! What the game has said already and is not asked again: within a step, any answer that does not change by itself; for as long as a level is played, what a thing is.
//!
//! (Each batch costs a turn of the game's story thread however small it is, 15 to 60 ms, and the party stands meanwhile wherever its walk has ended: a step that weighed the
//! packs sent fifty of them for the stat names of the same things, and two hours of the last day held 192 steps of more than a second, 394 s in all, 2026-12-26.)

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::{Bridge, BridgeError, Event, AHEAD, VOLATILE};

/// The queries about a thing that are answered the same for as long as it is there: what it is, not how it fares.
const LASTING: [&str; 6] = ["GetStatString", "GetEquipmentSlotForItem", "IsEquipable", "IsContainer", "IsConsumable", "ItemGetSupplyValue"];
/// The queries whose answers change by themselves from one moment to the next: a batch that asks them asks the game.
const MOVING: [&str; 3] = ["GetPosition", "GetDistanceTo", "GetRotation"];
/// The events at which what is known of the things is forgotten: a thing of a level that was not there yet was said to be nothing.
const FORGOTTEN_AT: [&str; 2] = ["LevelGameplayStarted", "LevelUnloading"];
/// How many of the lasting answers are kept at the most, before they are gathered anew.
const MOST: usize = 40_000;

/// The answers that last, each by its question (see [`Bridge::ahead_key`]).
pub(super) type Lasting = Arc<Mutex<HashMap<String, Vec<Value>>>>;

/// The query of `request` and its arguments; None for a call.
fn question(request: &Value) -> Option<(&str, &[Value])> {
    Some((request.get("query")?.as_str()?, request.get("args").and_then(Value::as_array).map_or(&[][..], Vec::as_slice)))
}

/// An answer as a batch gives it: the values, or the engine's "no".
fn as_told(answer: Option<Vec<Value>>) -> Value {
    answer.map_or_else(|| json!({ "ok": false }), |values| json!({ "ok": true, "args": values }))
}

/// The answers to all the questions, those known already (None for each that was asked) filled up in order with what was `said`; cut off where that ran short.
fn filled(known: Vec<Option<Value>>, said: Vec<Value>) -> Vec<Value> {
    let mut said = said.into_iter();
    known.into_iter().map_while(|answer| answer.or_else(|| said.next())).collect()
}

impl Bridge {
    /// Runs several calls and queries in one pass of the story's thread; each one's answer (`{ok, args}` or `{error}`). What the game has said already is not asked again.
    pub fn batch(&self, requests: &[Value]) -> Result<Vec<Value>, BridgeError> {
        if requests.iter().any(|request| question(request).is_none()) {
            // (What is done may change any answer.)
            let said = self.batch_anew(requests);
            self.forget_ahead();
            return said;
        }
        let known: Vec<Option<Value>> = requests.iter().map(|request| self.known(request)).collect();
        let open: Vec<Value> = requests.iter().zip(&known).filter(|(_, answer)| answer.is_none()).map(|(request, _)| request.clone()).collect();
        if open.is_empty() {
            if !requests.is_empty() {
                self.count("batch known already");
            }
            return Ok(known.into_iter().flatten().collect());
        }
        let said = self.batch_anew(&open)?;
        self.keep(&open, &said);
        Ok(filled(known, said))
    }

    /// The answer to `request`, if the game has given it already and it still holds.
    fn known(&self, request: &Value) -> Option<Value> {
        let (name, args) = question(request)?;
        let key = Self::ahead_key(name, args);
        if let Some(values) = self.lasting(name, &key) {
            return Some(as_told(Some(values)));
        }
        if MOVING.contains(&name) {
            return None;
        }
        self.kept(&key).map(as_told)
    }

    /// The lasting answer to the query `name` kept under `key`, if it is one and was given.
    pub(super) fn lasting(&self, name: &str, key: &str) -> Option<Vec<Value>> {
        if !LASTING.contains(&name) {
            return None;
        }
        self.lasting.lock().ok()?.get(key).cloned()
    }

    /// Keeps `values`, the answer to the query `name`, for as long as the level is played, if it is one that lasts.
    pub(super) fn keep_lasting(&self, name: &str, key: &str, values: &[Value]) {
        if !LASTING.contains(&name) {
            return;
        }
        if let Ok(mut lasting) = self.lasting.lock() {
            if lasting.len() >= MOST {
                lasting.clear();
            }
            lasting.insert(key.to_string(), values.to_vec());
        }
    }

    /// Keeps what the game `said` to `asked`: for the step, or for good.
    fn keep(&self, asked: &[Value], said: &[Value]) {
        let now = std::time::Instant::now();
        let mut fresh = Vec::new();
        // (One the game could not answer is asked again when it is wanted again.)
        for ((name, args), answer) in asked.iter().filter_map(question).zip(said).filter(|(_, answer)| answer.get("error").is_none()) {
            let key = Self::ahead_key(name, args);
            let values = (answer.get("ok").and_then(Value::as_bool) == Some(true)).then(|| answer.get("args").and_then(Value::as_array).cloned().unwrap_or_default());
            if let Some(values) = &values {
                self.keep_lasting(name, &key, values);
            }
            if !VOLATILE.contains(&name) && !MOVING.contains(&name) {
                fresh.push((key, (now, values)));
            }
        }
        if let Ok(mut ahead) = self.ahead.lock() {
            ahead.retain(|_, (at, _)| at.elapsed() < AHEAD);
            ahead.extend(fresh);
        }
    }

    /// Forgets what the things are once `events` tell of another level, or the same one loaded again.
    pub(super) fn heed_levels(&self, events: &[Event]) {
        if events.iter().any(|event| FORGOTTEN_AT.contains(&event.name.as_str())) {
            if let Ok(mut lasting) = self.lasting.lock() {
                lasting.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A question about `item`.
    fn ask(name: &str, item: &str) -> Value {
        json!({ "query": name, "args": [item, null] })
    }

    /// A bridge nobody listens at: whatever is answered was known.
    fn alone() -> Bridge {
        Bridge::new(1)
    }

    #[test]
    fn what_a_thing_is_is_asked_once_a_level_and_how_it_fares_once_a_step() {
        let bridge = alone();
        let asked = [ask("GetStatString", "sword"), ask("GetStackAmount", "sword"), ask("GetPosition", "sword")];
        let said = [json!({ "ok": true, "args": ["sword", "WPN_Longsword"] }), json!({ "ok": true, "args": ["sword", 1] }), json!({ "ok": true, "args": ["sword", 1.0] })];
        bridge.keep(&asked, &said);
        assert_eq!(bridge.batch(&asked[..2]).unwrap(), said[..2], "answered without the game");
        assert!(bridge.batch(&asked).is_err(), "where it lies is asked of the game each time");
        bridge.new_step();
        assert_eq!(bridge.batch(&asked[..1]).unwrap(), said[..1], "what it is holds from step to step");
        assert!(bridge.batch(&asked[..2]).is_err(), "how many there are is asked anew at each step");
        assert_eq!(bridge.query("GetStatString", &[json!("sword"), Value::Null]).unwrap(), Some(vec![json!("sword"), json!("WPN_Longsword")]), "asked alone as well");
        let event = Event { name: "LevelGameplayStarted".into(), ..Event::default() };
        bridge.heed_levels(&[event]);
        assert!(bridge.batch(&asked[..1]).is_err(), "another level: asked again");
    }

    #[test]
    fn a_no_holds_for_the_step_alone_and_an_error_not_at_all() {
        let bridge = alone();
        let asked = [ask("GetStatString", "ghost"), ask("IsContainer", "ghost")];
        bridge.keep(&asked, &[json!({ "ok": false }), json!({ "error": "no such thing" })]);
        assert_eq!(bridge.batch(&asked[..1]).unwrap(), [json!({ "ok": false })]);
        assert!(bridge.batch(&asked[1..]).is_err());
        bridge.new_step();
        assert!(bridge.batch(&asked[..1]).is_err());
    }

    #[test]
    fn known_answers_and_new_ones_stand_in_the_order_asked() {
        let known = vec![Some(json!(1)), None, Some(json!(3)), None, Some(json!(5))];
        assert_eq!(filled(known.clone(), vec![json!(2), json!(4)]), [json!(1), json!(2), json!(3), json!(4), json!(5)]);
        assert_eq!(filled(known, vec![json!(2)]), [json!(1), json!(2), json!(3)], "never put against the wrong question");
    }
}
