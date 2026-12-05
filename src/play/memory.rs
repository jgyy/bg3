//! What the bot keeps across runs, in the state folder's `memory.json`: where the chasms are, the enemies too
//! strong for the party or out of its reach, and what the party spent since its rests. A game restarts and the bot
//! with it; neither moves a chasm, nor gives a spell slot back.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::combat::budget::Ledger;
use crate::log_warning;
use crate::logging::Logger;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.memory");

/// What the bot keeps across runs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    /// where party members fell into chasms
    #[serde(default)]
    pub chasms: Vec<[f64; 3]>,
    /// enemies the party fell to or could not reach (names)
    #[serde(default)]
    pub too_strong: BTreeSet<String>,
    /// what the party spent since its rests (spell slots, what else a rest brings back)
    #[serde(default)]
    pub spent: Ledger,
    /// what the party had spent when the game was last saved (a save loaded takes the party back to it)
    #[serde(default)]
    pub saved_spent: Ledger,
    /// the walkthrough's objectives given up, each with when (seconds of the calendar)
    #[serde(default)]
    pub given_up: BTreeMap<String, u64>,
}

impl Memory {
    /// The file it is kept in, in `state_dir`.
    pub fn path(state_dir: &Path) -> PathBuf {
        state_dir.join("memory.json")
    }

    /// Reads it from `path` (nothing remembered when the file is missing or unreadable).
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
                log_warning!(LOG, "{} is unreadable ({e}): starting afresh", path.display());
                Memory::default()
            }),
            Err(_) => Memory::default(),
        }
    }

    /// Writes it to `path` (a failure is logged: the bot plays on without it).
    pub fn save(&self, path: &Path) {
        let written = serde_json::to_string_pretty(self).map_err(|e| e.to_string()).and_then(|text| std::fs::write(path, text + "\n").map_err(|e| e.to_string()));
        if let Err(e) = written {
            log_warning!(LOG, "could not keep the memory in {}: {e}", path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_memory_survives_a_round_trip_and_a_missing_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = Memory::path(dir.path());
        assert_eq!(Memory::load(&path), Memory::default());
        let mut m = Memory { chasms: vec![[-45.7, 6.2, 505.3]], too_strong: ["S_Gnoll".to_string()].into(), ..Memory::default() };
        m.spent.spent.entry("ad9af97d-75da-406a-ae13-7071c563f604".into()).or_default().insert("SpellSlot1".into(), 2);
        m.save(&path);
        assert_eq!(Memory::load(&path), m);
        std::fs::write(&path, "{").unwrap();
        assert_eq!(Memory::load(&path), Memory::default());
    }
}
