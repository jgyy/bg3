//! The story's flags as the bot knows them, each by its id, whatever it is called where it is told of.
//!
//! (The game's events call some flags by another name than its scripts do: "PLA_StuckDwarf_State_Freed" is the scripts' "PLA_StuckHalfElf_State_Freed", the id behind it the same. Kept by the
//! whole name, such a flag was not heard as it was set, and what waited for it stood until it was asked about again: ten seconds beside a man already free, 2026-12-28.)

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::bridge::osi::guid;

/// The flags seen set, and those found not set.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Flags {
    /// those seen set and not cleared since: the name each was told by, by its id
    set: BTreeMap<String, String>,
    /// those found not set, by their ids, and when: not asked about again for a while, unless the story sets them (each question costs a pass of the story's thread, and the walkthrough asks
    /// about its objectives' flags at every step)
    unset: BTreeMap<String, Instant>,
}

impl Flags {
    /// Whether `flag` was seen set.
    pub fn contains(&self, flag: &str) -> bool {
        self.set.contains_key(guid(flag))
    }

    /// `flag` is set.
    pub fn insert(&mut self, flag: &str) {
        self.unset.remove(guid(flag));
        self.set.insert(guid(flag).to_string(), flag.to_string());
    }

    /// `flag` is cleared.
    pub fn remove(&mut self, flag: &str) {
        self.set.remove(guid(flag));
    }

    /// `flag` was asked about and is not set.
    pub fn found_unset(&mut self, flag: &str) {
        self.unset.insert(guid(flag).to_string(), Instant::now());
    }

    /// Whether `flag` was found not set no longer than `within` ago, and not heard of since.
    pub fn unset_within(&self, flag: &str, within: Duration) -> bool {
        self.unset.get(guid(flag)).is_some_and(|at| at.elapsed() < within)
    }

    #[cfg(test)]
    /// Whether a flag told by `name`, with or without its id behind it, was seen set.
    pub fn named(&self, name: &str) -> bool {
        self.set.values().any(|flag| flag.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with('_')))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flag_is_known_by_its_id_whatever_the_event_calls_it() {
        let (ours, told) = ("PLA_StuckHalfElf_State_Freed_b45d2b7b-a865-4612-8138-e19c7ae17044", "PLA_StuckDwarf_State_Freed_b45d2b7b-a865-4612-8138-e19c7ae17044");
        let mut flags = Flags::default();
        flags.found_unset(ours);
        assert!(flags.unset_within(ours, Duration::from_secs(10)), "asked about a moment ago");
        flags.insert(told);
        assert!(flags.contains(ours) && !flags.unset_within(ours, Duration::from_secs(10)), "heard as it is set");
        assert!(flags.named("PLA_StuckDwarf_State_Freed") && !flags.named("PLA_StuckDw"), "by the name it was told by");
        flags.remove(ours);
        assert!(!flags.contains(told), "and cleared by either name");
    }
}
