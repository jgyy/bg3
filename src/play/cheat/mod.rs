//! A campaign played with a cheat, for the two achievements the bot's fighting is too weak for: "Critical Hit" (the game finished on Tactician) and "Foehammer" (on Honour, which has
//! the first with it). "current bot does not have the capability to do so, so install cheat mods and enable achievements to get the last 2 achievements", "since this is a cheat mod
//! just skip as much as possible" (the user, 2026-12-24).
//!
//! The cheat is no `.pak` in the game's mod list: a session with one is marked as modded, and the game gives no achievement in it. It goes through the bridge instead, by the
//! story's own calls and events, and the mod list stays the plain game's. No achievement is asked for itself: the game is begun where every game begins, in the mode that counts, and
//! seen to its end and its credits, where the game's own check has them.
//!
//! - [`leap`] goes over all that lies between the ship and the end: straight to the last land, and there to the last decision.
//! - [`honour`] is the one save Honour mode keeps: a copy of it is put by each time the game writes it, and put back where another campaign would load an older save.
//!
//! Asked for with `bg3bot run --new-game --cheat`, and of that campaign alone: it is kept in the campaign's own memory.

pub(crate) mod honour;
mod leap;

pub(super) use leap::step;

use crate::logging::Logger;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.cheat");

/// What is known of the cheat.
#[derive(Debug, Default)]
pub(crate) struct Cheats {
    /// whether the campaign under way is played with it
    pub(crate) on: bool,
    /// whether the next one begun is to be
    pub(crate) wished: bool,
    /// the leap last ordered
    leap: Option<leap::Leap>,
    /// the single save of Honour mode
    honour: honour::Kept,
}

impl Cheats {
    /// Those of a campaign begun now: played with the cheat where that was wished for.
    pub(super) fn begun(&self) -> Cheats {
        Cheats { on: self.wished, wished: self.wished, ..Cheats::default() }
    }

    /// A game was loaded: what was ordered since the save was made is ordered anew.
    pub(super) fn loaded(&mut self) {
        self.leap = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_campaign_is_played_with_the_cheat_where_it_was_wished_for() {
        assert!(Cheats { wished: true, ..Cheats::default() }.begun().on);
        assert!(!Cheats { on: true, ..Cheats::default() }.begun().on, "the one before was: this one is not");
    }
}
