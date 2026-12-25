//! What the bot is about to ask, asked ahead: a step asks the same questions one after another as it did the last time it asked the first of them, and each asked
//! alone costs a turn of the game's story thread (ten to twenty milliseconds, as much as a batch of hundreds). So what followed a question the last time is sent
//! along with it, and answered from what came back (see [`super::Bridge::query`]).
//!
//! (A quarter of the party's time went by in steps of more than half a second, 2026-12-25: 117 s of the 163 s they took in eleven minutes were such turns, and the
//! party stood meanwhile wherever its walk had ended.)

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use serde_json::Value;

/// How many of the questions that followed are sent along with one, at the most.
const ALONG: usize = 96;
/// How many stretches of questions are kept, at the most: the last few minutes of steps.
const KEPT: usize = 1500;
/// How the queries begin that only read: none other is asked before its time.
const READS: [&str; 7] = ["Get", "Is", "Has", "In", "Can", "TemplateIs", "ItemGet"];
/// The most characters of a question's arguments: a longer one is asked when its time comes.
const LONGEST: usize = 400;

/// A question: its name and its arguments, a null for each value asked for.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Ask {
    /// what its answer is kept under
    pub(super) key: String,
    /// the query's name
    pub(super) name: String,
    /// its arguments
    pub(super) args: Vec<Value>,
}

/// The questions of the steps before, in the order they were asked in.
#[derive(Debug, Default)]
pub(super) struct Habit {
    /// the questions asked since the last break, each once, in order
    now: Vec<Ask>,
    /// their keys
    had: HashSet<String>,
    /// the stretches before, the oldest first, and the number of the first
    before: VecDeque<Arc<Vec<Ask>>>,
    /// the number of the first stretch of `before`
    first: usize,
    /// where each question was asked last: the stretch's number and its place there
    last: HashMap<String, (usize, usize)>,
}

/// Whether the query `name` only reads, and gives the same answer however often it is asked.
fn reads(name: &str) -> bool {
    READS.iter().any(|begins| name.starts_with(begins)) && !super::VOLATILE.contains(&name)
}

impl Habit {
    /// Notes that `ask` was asked now.
    pub(super) fn note(&mut self, key: &str, name: &str, args: &[Value]) {
        if reads(name) && key.len() <= LONGEST && self.had.insert(key.to_string()) {
            self.now.push(Ask { key: key.to_string(), name: name.to_string(), args: args.to_vec() });
        }
    }

    /// A break: what was answered before it holds no longer (a step's end, something done to the game), and what follows it is no part of what came before.
    pub(super) fn end(&mut self) {
        self.had.clear();
        let now = std::mem::take(&mut self.now);
        // (One question alone tells nothing of what follows it.)
        if now.len() < 2 {
            return;
        }
        let number = self.first + self.before.len();
        for (place, ask) in now.iter().enumerate() {
            self.last.insert(ask.key.clone(), (number, place));
        }
        self.before.push_back(Arc::new(now));
        while self.before.len() > KEPT {
            if let Some(oldest) = self.before.pop_front() {
                let number = self.first;
                for ask in oldest.iter() {
                    if self.last.get(&ask.key).is_some_and(|(of, _)| *of == number) {
                        self.last.remove(&ask.key);
                    }
                }
            }
            self.first += 1;
        }
    }

    /// What followed the question kept under `key` the last time it was asked, but for what `known` tells is answered already.
    pub(super) fn after(&self, key: &str, known: &dyn Fn(&str) -> bool) -> Vec<Ask> {
        let Some((number, place)) = self.last.get(key) else { return Vec::new() };
        let Some(stretch) = number.checked_sub(self.first).and_then(|i| self.before.get(i)) else { return Vec::new() };
        stretch.iter().skip(place + 1).filter(|ask| !known(&ask.key)).take(ALONG).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Asks the questions about `who`, one after another.
    fn asks(habit: &mut Habit, about: &[(&str, &str)]) {
        for (name, who) in about {
            habit.note(&format!("{name}[{who}]"), name, &[json!(who), Value::Null]);
        }
    }

    /// The keys of what followed.
    fn keys(found: &[Ask]) -> Vec<&str> {
        found.iter().map(|ask| ask.key.as_str()).collect()
    }

    #[test]
    fn what_followed_a_question_the_last_time_is_told() {
        let mut habit = Habit::default();
        assert!(habit.after("IsDead[a]", &|_| false).is_empty(), "never asked before");
        asks(&mut habit, &[("IsDead", "a"), ("GetHitpoints", "a"), ("IsDead", "b"), ("IsDead", "a")]);
        habit.end();
        assert_eq!(keys(&habit.after("IsDead[a]", &|_| false)), ["GetHitpoints[a]", "IsDead[b]"], "each once");
        assert_eq!(keys(&habit.after("IsDead[a]", &|key| key == "GetHitpoints[a]")), ["IsDead[b]"], "and not what is answered already");
        assert!(habit.after("IsDead[b]", &|_| false).is_empty(), "the last one");
        asks(&mut habit, &[("IsDead", "a"), ("GetLevel", "a")]);
        habit.end();
        assert_eq!(keys(&habit.after("IsDead[a]", &|_| false)), ["GetLevel[a]"], "as it was the last time");
        assert_eq!(keys(&habit.after("GetHitpoints[a]", &|_| false)), ["IsDead[b]"], "and the others as they were before");
    }

    #[test]
    fn nothing_that_does_something_is_asked_before_its_time() {
        let mut habit = Habit::default();
        asks(&mut habit, &[("IsDead", "a"), ("QRY_OnlyOnce", "x"), ("GetHostCharacter", ""), ("FindValidPosition", "x"), ("GetFlag", "a")]);
        habit.end();
        assert_eq!(keys(&habit.after("IsDead[a]", &|_| false)), ["GetFlag[a]"]);
    }

    #[test]
    fn old_stretches_are_forgotten() {
        let mut habit = Habit::default();
        asks(&mut habit, &[("IsDead", "first"), ("GetLevel", "first")]);
        habit.end();
        for i in 0..KEPT {
            asks(&mut habit, &[("IsDead", &i.to_string()), ("GetLevel", "later")]);
            habit.end();
        }
        assert!(habit.after("IsDead[first]", &|_| false).is_empty() && !habit.last.contains_key("IsDead[first]"));
        assert_eq!(keys(&habit.after("IsDead[7]", &|_| false)), ["GetLevel[later]"]);
        assert_eq!(habit.before.len(), KEPT);
    }
}
