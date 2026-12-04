//! The events the engine sent the story, kept for the bot (`GET /events?since=N`): the newest 20,000, each with a
//! sequence number so the bot reads every event once.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::Value;

/// One event.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Event {
    /// its sequence number (from 1)
    pub seq: u64,
    /// the event's name (`bg3bot:` and a name for the bridge's own notes, such as a story load)
    pub name: String,
    /// its arguments
    pub args: Vec<Value>,
    /// when it came, in milliseconds since the Unix epoch
    pub ms: u64,
}

/// How many events are kept.
const CAP: usize = 20_000;

/// The kept events and the last sequence number given out.
static LOG: Mutex<(VecDeque<Event>, u64)> = Mutex::new((VecDeque::new(), 0));

/// Keeps an event from the engine.
pub fn push(name: String, args: Vec<Value>) {
    if NOISE.contains(&name.as_str()) {
        return;
    }
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or_default();
    if let Ok(mut log) = LOG.lock() {
        log.1 += 1;
        let seq = log.1;
        log.0.push_back(Event { seq, name, args, ms });
        while log.0.len() > CAP {
            log.0.pop_front();
        }
    }
}

/// Events not kept: an aura retried every frame floods the log with them (hundreds a second), and the bot needs none.
const NOISE: [&str; 2] = ["StatusAttempt", "StatusAttemptFailed"];

/// Keeps a note of the bridge's own (named `bg3bot:NAME`).
pub fn push_bridge(name: &str, args: Vec<Value>) {
    push(format!("bg3bot:{name}"), args);
}

/// The events after sequence number `seq`, at most `max` of them (oldest first), and the newest sequence number.
pub fn since(seq: u64, max: usize) -> (Vec<Event>, u64) {
    match LOG.lock() {
        Ok(log) => (log.0.iter().filter(|e| e.seq > seq).take(max).cloned().collect(), log.1),
        Err(_) => (Vec::new(), 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_read_once_in_order() {
        let (_, start) = since(u64::MAX, 0);
        push("A".into(), vec![Value::from(1)]);
        push_bridge("B", vec![]);
        let (got, last) = since(start, 10);
        let names: Vec<&str> = got.iter().map(|e| e.name.as_str()).filter(|n| *n == "A" || *n == "bg3bot:B").collect();
        assert_eq!(names, ["A", "bg3bot:B"]);
        assert!(since(last, 10).0.is_empty());
    }
}
