//! Reading: every book, note and letter the party carries is opened once, and closed again (by the menus, as any
//! book's window is), as a player who reads what they find does. Some set quests going, and a hundred read make a
//! bookworm.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use crate::bridge::osi::guid;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::{Player, Step};

/// This module's logger.
const LOG: Logger = Logger::new("bg3bot.books");
/// How long between two books taken out to read (the window comes up, is looked at and closed).
const BETWEEN: Duration = Duration::from_secs(5);
/// How long after all carried was read the packs are looked through again.
const LOOK_AGAIN: Duration = Duration::from_secs(60);
/// What the names of things to be read hold. (A treasure map too: read, the Masons' Guild's shows the hidden wall in Moonrise's cellar and
/// the mounds of its prison, `Act2_MOO_HiddenTreasure.txt`.)
const READABLE: [&str; 12] = ["BOOK_", "Book", "Letter", "Note", "Journal", "Diary", "Pamphlet", "Shanty", "TargetList", "AlexanderList", "FrancList", "TreasureMap"];
/// What the names of things that look it and are not to be used hold (a scroll used is a spell cast).
const NOT_READABLE: [&str; 7] = ["SCROLL", "Scroll", "SCR_", "DangerousBook", "Tharchiate", "CursedTome", "Posthouse_MissingLetter"];

/// What the party read.
#[derive(Debug, Clone, Default)]
pub struct Books {
    /// the books read (by GUID), kept across runs
    pub read: BTreeSet<String>,
    /// when the packs are next looked through
    next: Option<Instant>,
}

/// Whether `item` (its name) is something to read.
fn readable(item: &str) -> bool {
    READABLE.iter().any(|w| item.contains(w)) && !NOT_READABLE.iter().any(|w| item.contains(w))
}

/// Takes out the next unread book of the party's, one at a time; None when there is none to read now.
pub fn read(player: &mut Player) -> Result<Option<Step>, BridgeError> {
    // (Not while the party's panel is up for a change of equipment: the book would open over it.)
    if player.story.loot.books.next.is_some_and(|at| Instant::now() < at) || player.story.gear.panel_up {
        return Ok(None);
    }
    for member in crate::play::story::party(player)? {
        let unread = player.bridge.inventory(&member)?.into_iter().find(|item| readable(item) && !player.story.loot.books.read.contains(guid(item)));
        if let Some(item) = unread {
            let books = &mut player.story.loot.books;
            books.read.insert(guid(&item).to_string());
            books.next = Some(Instant::now() + BETWEEN);
            log_info!(LOG, "{member} reads {item} (book {})", books.read.len());
            player.bridge.use_item(&member, &item, "bg3bot_read")?;
            return Ok(Some(Step::Acted(format!("read {item}"))));
        }
    }
    player.story.loot.books.next = Some(Instant::now() + LOOK_AGAIN);
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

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
