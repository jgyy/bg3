//! The game's Steam achievements, as Steam keeps them on this machine: its cache of the account's stats for the game
//! (`appcache/stats/UserGameStats_<account>_1086940.bin` in Steam's folder) and the schema that names their bits
//! (`UserGameStatsSchema_1086940.bin`), both in Valve's binary key-values. Read only, once a minute at most, and never sent
//! anywhere: an achievement had already is no errand of the bot's any more (the user, 2026-12-21: "keep on coding out all the
//! steam achievements as detailed as possible"). Steam writes the cache a moment after the game tells it of an unlock.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::log_info;
use crate::logging::Logger;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.steam");

/// The game's number in Steam.
const APP: &str = "1086940";
/// How long what was read stands before the cache is read again.
const AGAIN: Duration = Duration::from_secs(60);

/// A value of Valve's binary key-values.
#[derive(Debug, Clone, PartialEq)]
enum Kv {
    /// keys and their values
    Tree(BTreeMap<String, Kv>),
    /// a string
    Text(String),
    /// a whole number (a 32- or 64-bit one)
    Int(i64),
    /// a fraction
    Float(f32),
}

impl Kv {
    /// The value under `key`, where this is a tree that holds one.
    fn get(&self, key: &str) -> Option<&Kv> {
        match self {
            Kv::Tree(map) => map.get(key),
            _ => None,
        }
    }

    /// The keys and values of a tree (none for anything else).
    fn entries(&self) -> impl Iterator<Item = (&String, &Kv)> {
        let map = match self {
            Kv::Tree(map) => Some(map),
            _ => None,
        };
        map.into_iter().flatten()
    }

    /// The text, where this is one.
    fn text(&self) -> Option<&str> {
        match self {
            Kv::Text(text) => Some(text),
            _ => None,
        }
    }

    /// The number, where this is a whole one.
    fn int(&self) -> Option<i64> {
        match self {
            Kv::Int(n) => Some(*n),
            _ => None,
        }
    }
}

/// The string that ends at the next zero byte from `at`, and the place after that byte.
fn c_string(bytes: &[u8], at: usize) -> Option<(String, usize)> {
    let end = at + bytes.get(at..)?.iter().position(|b| *b == 0)?;
    Some((String::from_utf8_lossy(&bytes[at..end]).into_owned(), end + 1))
}

/// The `N` bytes at `at`.
fn take<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    bytes.get(at..at + N)?.try_into().ok()
}

/// Reads a tree from `at` up to its end mark (or the end of the bytes): the tree, and the place after it. None where the bytes
/// are not key-values.
fn tree(bytes: &[u8], mut at: usize) -> Option<(BTreeMap<String, Kv>, usize)> {
    let mut map = BTreeMap::new();
    while let Some(&kind) = bytes.get(at) {
        at += 1;
        if kind == 8 {
            return Some((map, at));
        }
        let (key, next) = c_string(bytes, at)?;
        at = next;
        let value = match kind {
            0 => {
                let (sub, next) = tree(bytes, at)?;
                at = next;
                Kv::Tree(sub)
            }
            1 => {
                let (text, next) = c_string(bytes, at)?;
                at = next;
                Kv::Text(text)
            }
            2 => {
                at += 4;
                Kv::Int(i64::from(i32::from_le_bytes(take(bytes, at - 4)?)))
            }
            3 => {
                at += 4;
                Kv::Float(f32::from_le_bytes(take(bytes, at - 4)?))
            }
            7 => {
                at += 8;
                Kv::Int(u64::from_le_bytes(take(bytes, at - 8)?) as i64)
            }
            _ => return None,
        };
        map.insert(key, value);
    }
    Some((map, at))
}

/// Reads a file of binary key-values.
fn read_file(path: &Path) -> Option<Kv> {
    let bytes = std::fs::read(path).ok()?;
    tree(&bytes, 0).map(|(map, _)| Kv::Tree(map))
}

/// Each achievement of the schema: Steam's name of it (`BG3_Quest28`) and its English one ("Busker"), and whether the stats have
/// its bit set.
fn achievements(schema: &Kv, stats: &Kv) -> Vec<(String, String, bool)> {
    let root = schema.get(APP).or_else(|| schema.entries().next().map(|(_, v)| v));
    let cache = stats.get("cache").unwrap_or(stats);
    let mut out = Vec::new();
    for (id, stat) in root.and_then(|r| r.get("stats")).into_iter().flat_map(Kv::entries) {
        let data = cache.get(id).and_then(|s| s.get("data")).and_then(Kv::int).unwrap_or(0);
        for (bit, info) in stat.get("bits").into_iter().flat_map(Kv::entries) {
            let Ok(bit) = bit.parse::<u32>() else { continue };
            let api = info.get("name").and_then(Kv::text).unwrap_or_default().to_string();
            let display = info.get("display").and_then(|d| d.get("name"));
            let english = display.and_then(|n| n.get("english").and_then(Kv::text).or_else(|| n.text())).unwrap_or(&api).trim().to_string();
            out.push((api, english, bit < 64 && (data >> bit) & 1 == 1));
        }
    }
    out
}

/// Steam's folder of stats caches.
fn stats_dir() -> PathBuf {
    crate::base::home().join(crate::host::os::game::STEAM_LIBRARY).join("appcache/stats")
}

/// The account's stats cache for the game in `dir`: the newest where more than one account played it.
fn stats_file(dir: &Path) -> Option<PathBuf> {
    let suffix = format!("_{APP}.bin");
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_str().is_some_and(|n| n.starts_with("UserGameStats_") && n.ends_with(&suffix)))
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path())
}

/// What Steam's caches in `dir` tell: each achievement's two names and whether it is had. None where they cannot be read.
fn read(dir: &Path) -> Option<Vec<(String, String, bool)>> {
    let schema = read_file(&dir.join(format!("UserGameStatsSchema_{APP}.bin")))?;
    let stats = read_file(&stats_file(dir)?)?;
    let all = achievements(&schema, &stats);
    (!all.is_empty()).then_some(all)
}

/// The achievements had, as last read.
#[derive(Debug, Default)]
pub(crate) struct Achievements {
    /// when the caches were last read
    read: Option<Instant>,
    /// the names of those had, both of each, in lower case
    had: BTreeSet<String>,
}

impl Achievements {
    /// Reads the caches again where what was read is a minute old.
    pub(crate) fn refresh(&mut self) {
        if self.read.is_some_and(|t| t.elapsed() < AGAIN) {
            return;
        }
        let first = self.read.is_none();
        self.read = Some(Instant::now());
        let Some(all) = read(&stats_dir()) else { return };
        let mut had = BTreeSet::new();
        let mut locked = Vec::new();
        for (api, english, got) in &all {
            if *got {
                had.insert(api.to_lowercase());
                had.insert(english.to_lowercase());
                if !first && !self.had.contains(&english.to_lowercase()) {
                    log_info!(LOG, "Steam: the achievement \"{english}\" ({api}) is had now");
                }
            } else {
                locked.push(english.clone());
            }
        }
        if first {
            log_info!(LOG, "Steam: {} of {} achievements had; still to get: {}", all.len() - locked.len(), all.len(), locked.join(", "));
        }
        self.had = had;
    }

    /// [`Self::had`] as last read, the caches left alone.
    pub(crate) fn known(&self, name: &str) -> bool {
        self.had.contains(&name.to_lowercase())
    }

    /// Whether the achievement of this name (its English name, "Fetch Quest", or Steam's, `BG3_Quest28`, case ignored) is had
    /// already. False where Steam's caches cannot be read: the errand for it is run.
    pub(crate) fn had(&mut self, name: &str) -> bool {
        self.refresh();
        self.had.contains(&name.to_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Key-values written as Steam writes them.
    enum W<'a> {
        /// a tree
        Tree(&'a str, Vec<W<'a>>),
        /// a string
        Text(&'a str, &'a str),
        /// a 32-bit number
        Int(&'a str, i32),
    }

    /// Writes `items` into `out`.
    fn write(items: &[W], out: &mut Vec<u8>) {
        for item in items {
            let (kind, key) = match item {
                W::Tree(k, _) => (0u8, k),
                W::Text(k, _) => (1, k),
                W::Int(k, _) => (2, k),
            };
            out.push(kind);
            out.extend_from_slice(key.as_bytes());
            out.push(0);
            match item {
                W::Tree(_, sub) => {
                    write(sub, out);
                    out.push(8);
                }
                W::Text(_, text) => {
                    out.extend_from_slice(text.as_bytes());
                    out.push(0);
                }
                W::Int(_, n) => out.extend_from_slice(&n.to_le_bytes()),
            }
        }
    }

    /// The key-values `items` written and read back.
    fn kv(items: &[W]) -> Kv {
        let mut bytes = Vec::new();
        write(items, &mut bytes);
        bytes.push(8);
        Kv::Tree(tree(&bytes, 0).unwrap().0)
    }

    /// An achievement's bit in the schema.
    fn bit<'a>(n: &'a str, api: &'a str, english: &'a str) -> W<'a> {
        W::Tree(n, vec![W::Text("name", api), W::Tree("display", vec![W::Tree("name", vec![W::Text("english", english)])])])
    }

    #[test]
    fn the_bits_set_are_the_achievements_had() {
        let schema =
            kv(&[W::Tree(APP, vec![W::Tree("stats", vec![W::Tree("1", vec![W::Int("type", 4), W::Tree("bits", vec![bit("0", "BG3_Quest1", "First Blood"), bit("3", "BG3_Quest28", "Busker ")])])])])]);
        let stats = kv(&[W::Tree("cache", vec![W::Int("crc", 7), W::Tree("1", vec![W::Int("data", 0b0001)])])]);
        let all = achievements(&schema, &stats);
        assert_eq!(all, vec![("BG3_Quest1".to_string(), "First Blood".to_string(), true), ("BG3_Quest28".to_string(), "Busker".to_string(), false)]);
    }

    #[test]
    fn what_is_no_key_value_is_not_read() {
        assert!(tree(&[9, b'a', 0], 0).is_none());
        assert!(tree(&[2, b'a', 0, 1], 0).is_none(), "a number cut short");
        assert!(tree(&[1, b'a'], 0).is_none(), "a key with no end");
    }
}
