//! Reading: every book, note and letter the party carries is opened once, out of the party's packs, which are opened first (the user, 2026-12-22:
//! "whenever character reads letter at least open inventory first"), and closed again (by the menus, as any book's window is), as a player who reads
//! what they find does. Some set quests going, and a hundred read make a bookworm.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use crate::bridge::osi::guid;
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::pack::PACKS;
use crate::play::{Player, Step};
use crate::{log_debug, log_info};

/// This module's logger.
const LOG: Logger = Logger::new("bg3bot.books");
/// How long between two books taken out to read (the window comes up, is looked at and closed).
const BETWEEN: Duration = Duration::from_secs(5);
/// How many books are read one after another while the packs are open: the party stands for it.
const AT_ONCE: u32 = 4;
/// How long a book is given to come up once it was taken out of the pack.
const COMES_UP: Duration = Duration::from_millis(1500);
/// How long after all carried was read the packs are looked through again.
const LOOK_AGAIN: Duration = Duration::from_secs(60);
/// What the names of things to be read hold. (A treasure map too: read, the Masons' Guild's shows the hidden wall in Moonrise's cellar and
/// the mounds of its prison, `Act2_MOO_HiddenTreasure.txt`. And the Arcane Tower's poems, whose lines its automaton answers to.)
const READABLE: [&str; 13] = ["BOOK_", "Poem", "Book", "Letter", "Note", "Journal", "Diary", "Pamphlet", "Shanty", "TargetList", "AlexanderList", "FrancList", "TreasureMap"];
/// What the names of things that look it and are not to be used hold (a scroll used is a spell cast).
/// (The notes of the Nautiloid's laboratory tell of nothing any quest asks for: five seconds each, 2026-12-24.)
const NOT_READABLE: [&str; 8] = ["SCROLL", "Scroll", "SCR_", "DangerousBook", "Tharchiate", "CursedTome", "Posthouse_MissingLetter", "TUT_Lab_Book"];

/// What the party read.
#[derive(Debug, Clone, Default)]
pub struct Books {
    /// the books read (by GUID), kept across runs
    pub read: BTreeSet<String>,
    /// when each was read (seconds of the calendar): the game counts distinct books in its save (the achievement "Bookworm", `DB_Achievements_BG3_Quest43_BookRead`),
    /// so a save loaded forgets the books read after it was made, and these are to be read again
    pub read_at: BTreeMap<String, u64>,
    /// when the packs are next looked through
    next: Option<Instant>,
    /// the reading under way, out of the open packs
    reading: Option<Reading>,
}

/// Books being read out of the party's packs, which are opened for it.
#[derive(Debug, Clone)]
struct Reading {
    /// when the packs' key was pressed
    opened: Instant,
    /// when the last book was taken out (None: none yet)
    taken: Option<Instant>,
    /// whether that one's window was seen up
    shown: bool,
    /// how many were taken out
    count: u32,
}

impl Books {
    /// Takes up the books read that were kept: those whose time was kept too. (A book kept with no time was read before times were kept, through
    /// loads of older saves that took it from the game's count: Steam's count stood at 78 of the 100 with 191 books marked read, 2026-12-21. Those
    /// are read again, once; a book read twice is counted once.) How many were forgotten.
    pub fn restore(&mut self, read: &BTreeSet<String>, read_at: &BTreeMap<String, u64>) -> usize {
        self.read_at = read_at.clone();
        self.read = read.iter().filter(|g| read_at.contains_key(*g)).cloned().collect();
        read.len() - self.read.len()
    }

    /// A save made at second `saved` of the calendar was loaded: the books read after it were read in another timeline, and are unread in this
    /// one. How many were forgotten.
    pub fn rewind(&mut self, saved: u64) -> usize {
        if saved == 0 {
            return 0;
        }
        let undone: Vec<String> = self.read_at.iter().filter(|(_, at)| **at > saved).map(|(g, _)| g.clone()).collect();
        for g in &undone {
            self.read.remove(g);
            self.read_at.remove(g);
        }
        undone.len()
    }
}

/// Whether `item` (its name) is something to read.
pub(crate) fn readable(item: &str) -> bool {
    READABLE.iter().any(|w| item.contains(w)) && !NOT_READABLE.iter().any(|w| item.contains(w))
}

/// Whether `a` and `b` are copies of one text: something to read, called the same but for the number at the end.
pub(super) fn a_copy(a: &str, b: &str) -> bool {
    let title = |item: &str| {
        let named = item.strip_suffix(guid(item)).unwrap_or(item);
        named.trim_end_matches(|c: char| c == '_' || c.is_ascii_digit()).to_string()
    };
    readable(a) && title(a) == title(b)
}

/// The next unread book the party carries, and who carries it.
fn unread(player: &mut Player) -> Result<Option<(String, String)>, BridgeError> {
    for member in crate::play::story::party(player)? {
        let read = &player.story.loot.books.read;
        if let Some(item) = player.bridge.inventory(&member)?.into_iter().find(|item| readable(item) && !read.contains(guid(item))) {
            return Ok(Some((member, item)));
        }
    }
    Ok(None)
}

/// Opens the party's packs where one of them holds an unread book: [`out_of_the_packs`] reads it once they are on show. None when there is none to
/// read now.
pub fn read(player: &mut Player) -> Result<Option<Step>, BridgeError> {
    // (Not while the party's panel is up for a change of equipment: it is closed first.)
    if player.story.loot.books.next.is_some_and(|at| Instant::now() < at) || player.story.gear.panel_up {
        return Ok(None);
    }
    let Some((member, item)) = unread(player)? else {
        player.story.loot.books.next = Some(Instant::now() + LOOK_AGAIN);
        return Ok(None);
    };
    log_debug!(LOG, "{member} opens the packs to read {item}");
    player.bridge.input(&serde_json::json!([{ "key": PACKS.0 }]))?;
    player.story.loot.books.reading = Some(Reading { opened: Instant::now(), taken: None, shown: false, count: 0 });
    Ok(Some(Step::Acted(format!("opened the party's packs to read {item}"))))
}

/// Reads the unread books out of the party's packs once their panel is up (`up`) and was on show for a moment, or did not come up in time: one after
/// another, each once the window of the one before (`book`: it is up) was closed, [`AT_ONCE`] at the most. The step; None when no reading is under way,
/// a book is on show (the menus close it), or the last was read: whoever closes the game's panels closes the packs then.
pub(crate) fn out_of_the_packs(player: &mut Player, up: bool, book: bool) -> Result<Option<Step>, BridgeError> {
    let Some(mut reading) = player.story.loot.books.reading.take() else { return Ok(None) };
    // (A fight or a talk that began meanwhile comes first.)
    if player.state.in_combat() || player.state.in_dialog() {
        return Ok(None);
    }
    if book {
        reading.shown = true;
        player.story.loot.books.reading = Some(reading);
        return Ok(None);
    }
    if reading.taken.is_none() && reading.opened.elapsed() < if up { PACKS.1 } else { PACKS.2 } {
        player.story.loot.books.reading = Some(reading);
        return Ok(Some(Step::Waited("the party's packs open for a book to read".into())));
    }
    if !reading.shown && reading.taken.is_some_and(|at| at.elapsed() < COMES_UP) {
        player.story.loot.books.reading = Some(reading);
        return Ok(Some(Step::Waited("the book is taken out of the pack".into())));
    }
    player.story.loot.books.next = Some(Instant::now() + BETWEEN);
    if reading.count >= AT_ONCE {
        return Ok(None);
    }
    let Some((member, item)) = unread(player)? else { return Ok(None) };
    let books = &mut player.story.loot.books;
    books.read.insert(guid(&item).to_string());
    books.read_at.insert(guid(&item).to_string(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()));
    log_info!(LOG, "{member} reads {item} (book {}), the packs {}", books.read.len(), if up { "open" } else { "not come up" });
    books.reading = Some(Reading { taken: Some(Instant::now()), shown: false, count: reading.count + 1, ..reading });
    player.bridge.use_item(&member, &item, "bg3bot_read")?;
    Ok(Some(Step::Acted(format!("read {item}"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_copy_of_a_text_is_enough() {
        let one = "S_LOW_NightsongPamphlet_001_ff7fa76b-a555-4c37-a32a-e4834153a6cf";
        assert!(a_copy("S_LOW_NightsongPamphlet_000_40ad72cb-ae54-4b45-a4ce-d9c85d61611d", one));
        assert!(!a_copy("S_LOW_FireworksHouse_AveryNote_40ad72cb-ae54-4b45-a4ce-d9c85d61611d", one));
    }

    #[test]
    fn a_save_loaded_forgets_the_books_read_after_it() {
        let mut books = Books::default();
        let kept: BTreeSet<String> = ["old", "early", "late"].iter().map(|s| s.to_string()).collect();
        let times: BTreeMap<String, u64> = [("early".to_string(), 100), ("late".to_string(), 300)].into();
        assert_eq!(books.restore(&kept, &times), 1, "the one with no time is read again");
        assert_eq!(books.rewind(200), 1);
        assert!(books.read.contains("early") && !books.read.contains("late") && !books.read.contains("old"));
        assert_eq!(books.rewind(0), 0, "a save of no known time forgets nothing");
    }

    #[test]
    fn books_and_letters_are_read_scrolls_never() {
        for item in ["BOOK_GEN_World_GatekeeperPamphlet", "S_FOR_Courier_Letter1_e599", "UNI_FOR_Bottomless_HermitBook3", "S_HAG_NoteAboutSnacks", "S_LOW_SerialKiller_AlexanderList_8a5c66a4"] {
            assert!(readable(item), "{item}");
        }
        for item in ["LOOT_SCROLL_Revivify_2f1", "UNI_GOB_Scroll_GoblinDrawingBook", "OBJ_Potion_Healing", "S_GOB_Key"] {
            assert!(!readable(item), "{item}");
        }
    }
}
