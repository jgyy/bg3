//! The game's stats data (`Public/<mod>/Stats/Generated/Data/*.txt` in its packages): what an armour protects, what
//! a spell costs. The files are text, an entry after another:
//!
//! ```text
//! new entry "Target_FrenziedStrike"
//! type "SpellData"
//! using "Target_MainHandAttack"
//! data "UseCosts" "BonusActionPoint:1"
//! ```
//!
//! An entry takes what it does not say from the entry it is `using`. A later mod's entry of the same name replaces
//! the earlier one (and may be `using` it, by its own name).

use std::collections::HashMap;
use std::path::Path;

use super::pak;
use crate::log_warning;
use crate::logging::Logger;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.stats");

/// The mods whose data are read, a later one's entries replacing an earlier one's.
const MODS: [&str; 5] = ["Shared", "SharedDev", "Gustav", "GustavDev", "GustavX"];

/// One entry of the data as written: what it is `using`, and its own fields.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    /// the entry it takes the rest from
    using: Option<String>,
    /// its own fields
    fields: HashMap<String, String>,
}

/// The entries of the data, by name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    /// the entries (one replaced by a later mod's is kept under its name with `~` and a number after it)
    entries: HashMap<String, Entry>,
}

impl Stats {
    /// Reads the entries of one file's text (an entry read again replaces the one before, which it may be `using`).
    pub fn parse(&mut self, text: &str) {
        let quoted = |line: &str| -> Vec<String> { line.split('"').skip(1).step_by(2).map(str::to_string).collect() };
        let mut name: Option<String> = None;
        let mut replaced: Option<String> = None;
        for line in text.lines() {
            let line = line.trim();
            let words = quoted(line);
            if line.starts_with("new entry") {
                name = words.first().cloned();
                replaced = None;
                if let Some(n) = &name {
                    if let Some(old) = self.entries.remove(n) {
                        let kept = format!("{n}~{}", self.entries.keys().filter(|k| k.starts_with(&format!("{n}~"))).count());
                        self.entries.insert(kept.clone(), old);
                        replaced = Some(kept);
                    }
                    self.entries.insert(n.clone(), Entry::default());
                }
            } else if let Some((n, entry)) = name.as_ref().and_then(|n| self.entries.get_mut(n).map(|e| (n, e))) {
                if line.starts_with("using") {
                    // (An entry using its own name builds on the one it replaces.)
                    entry.using = words.first().map(|u| if u == n { replaced.clone().unwrap_or_else(|| u.clone()) } else { u.clone() });
                } else if line.starts_with("data") && words.len() >= 2 {
                    entry.fields.insert(words[0].clone(), words[1].clone());
                }
            }
        }
    }

    /// A field of an entry, its own or that of the entries it is using.
    pub fn field(&self, name: &str, key: &str) -> Option<&str> {
        let mut at = self.entries.get(name)?;
        for _ in 0..12 {
            if let Some(value) = at.fields.get(key) {
                return Some(value);
            }
            at = self.entries.get(at.using.as_deref()?)?;
        }
        None
    }

    /// The names of the entries (those replaced by a later mod's left out).
    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.entries.keys().filter(|k| !k.contains('~'))
    }

    /// Whether there is an entry of that name.
    pub fn has(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    /// How many entries there are.
    pub fn len(&self) -> usize {
        self.names().count()
    }
}

/// The entries of `files` (names such as `Armor.txt`) of the game in `game_dir`, read from its packages.
pub fn read(game_dir: &Path, files: &[&str]) -> Stats {
    let paks = pak::packages(&pak::data_dir(game_dir));
    let mut stats = Stats::default();
    for name in MODS {
        for file in files {
            let path = format!("Public/{name}/Stats/Generated/Data/{file}");
            // (A patch's copy of the file, in a package of a higher priority, is read after the one it patches.)
            let mut found: Vec<(&pak::Pak, &pak::Entry)> = paks.iter().filter_map(|p| p.find(&path).map(|e| (p, e))).collect();
            found.sort_by_key(|(p, _)| p.priority);
            for (pak, entry) in found {
                match pak.read(entry) {
                    Ok(bytes) => stats.parse(&String::from_utf8_lossy(&bytes)),
                    Err(e) => log_warning!(LOG, "{path}: {e}"),
                }
            }
        }
    }
    stats
}

#[cfg(test)]
impl Stats {
    /// Whether there is no entry.
    fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_takes_from_what_it_is_using_and_from_the_one_it_replaces() {
        let mut stats = Stats::default();
        stats.parse(
            r#"
new entry "Target_MainHandAttack"
type "SpellData"
data "UseCosts" "ActionPoint:1"
data "TargetRadius" "MeleeMainWeaponRange"

new entry "Target_FrenziedStrike"
using "Target_MainHandAttack"
data "Cooldown" "OncePerTurn"
data "UseCosts" "BonusActionPoint:1"
"#,
        );
        assert_eq!(stats.field("Target_FrenziedStrike", "UseCosts"), Some("BonusActionPoint:1"));
        assert_eq!(stats.field("Target_FrenziedStrike", "TargetRadius"), Some("MeleeMainWeaponRange"));
        assert_eq!(stats.field("Target_FrenziedStrike", "Nothing"), None);
        assert_eq!(stats.field("Nothing", "UseCosts"), None);
        // A later mod's entry of the same name, using the one it replaces.
        stats.parse("new entry \"Target_FrenziedStrike\"\nusing \"Target_FrenziedStrike\"\ndata \"Cooldown\" \"OncePerCombat\"\n");
        assert_eq!(stats.field("Target_FrenziedStrike", "Cooldown"), Some("OncePerCombat"));
        assert_eq!(stats.field("Target_FrenziedStrike", "UseCosts"), Some("BonusActionPoint:1"), "from the one replaced");
        assert_eq!(stats.field("Target_FrenziedStrike", "TargetRadius"), Some("MeleeMainWeaponRange"), "and from what that one is using");
        assert_eq!(stats.len(), 2);
        assert!(stats.has("Target_MainHandAttack") && !stats.is_empty());
    }
}
