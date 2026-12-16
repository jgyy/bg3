//! Going back to older saves for the party's company, as a player does who will not play on without one of it.
//!
//! Whoever may join the party or its camp and dies, comes to an end of the story's, thinks so ill of the host that they are about to
//! leave, or walks out of the company is had back by loading a save from before it: the newest, then older and older ones while they are
//! lost in those too ([`company::STEPS_BACK`]). The saves gone back past are of a timeline laid aside: once the game is saved again they
//! are never loaded any more ([`Player::lay_aside`]).

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use super::combat::budget::Ledger;
use super::menus::{self, Act};
use super::story::company::{self, Loss};
use super::story::explore::areas::gate;
use super::{Player, Step};
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.rollback");

/// How soon after a save was loaded for one of the company their loss again has an older one loaded, not the same.
const DOOMED: Duration = Duration::from_secs(60);
/// How often a save is loaded for the same one in all before they are let be: had back each time and lost again in the same fight,
/// Volo was loaded back for four times in seven minutes, and nothing would have ended it.
const LOST_TIMES: u32 = 14;
/// How long the game may bar its pause menu before the newest save is loaded by its key, to reach the older one from there.
const BARRED: Duration = Duration::from_secs(3);
/// How many saves laid aside are remembered (the game's list holds fewer).
const ASIDE_KEPT: usize = 400;

/// How long after it was asked for a save is in the game's folder at the latest, in seconds.
const LANDS: u64 = 3;

/// How many saves before the newest the books of the save made at `made` are, where the newest was asked for at `newest` and those
/// before it at `earlier` (the newest last), all in seconds of the calendar: none where the time of either is not known.
fn books_back(newest: u64, earlier: &[u64], made: u64) -> usize {
    if made == 0 {
        return 0;
    }
    std::iter::once(&newest).chain(earlier.iter().rev()).take_while(|asked| **asked > made + LANDS).count()
}

/// The saves of a timeline gone back from.
#[derive(Debug, Clone, Default)]
pub(crate) struct Aside {
    /// those never loaded any more: a quicksave or not, and its number
    pub(crate) saves: BTreeSet<(bool, u64)>,
    /// those that stood before the one last picked from the game's list: laid aside once the game is saved again
    passed: Vec<(bool, u64)>,
    /// since when the game bars its pause menu while a save is to be picked there
    barred: Option<Instant>,
    /// whether the load under way is only the way to the older save wanted (the newest's key, a game started again)
    older: bool,
    /// the save about to be loaded: a quicksave or not, and its number
    pub(super) picked: Option<(bool, u64)>,
    /// how many of the books kept are newer than the save played on from
    back: usize,
}

impl Aside {
    /// Notes which saves of the game's list (`named`, newest first) stand before the one picked.
    fn pass(&mut self, named: &[(bool, u64)], picked: usize) {
        self.passed = named.iter().take(picked).copied().collect();
    }

    /// The game is saved again: those passed are of a timeline laid aside. How many there were.
    fn lay(&mut self) -> usize {
        let passed = std::mem::take(&mut self.passed);
        let before = self.saves.len();
        self.saves.extend(passed);
        let laid = self.saves.len() - before;
        while self.saves.len() > ASIDE_KEPT {
            self.saves.pop_first();
        }
        laid
    }
}

impl Player {
    /// A save is to be loaded: the last quicksave by its key, any other by the pause menu's Load (the menus pick the save). Where the
    /// game bars that menu (the fight for the Guild, from its first turn to its last), the newest is loaded by its key and the older one
    /// from there; a game that hears no key is started again, and the older one loaded then.
    pub(super) fn load_a_save(&mut self, screen: &Screen) -> Result<Step, BridgeError> {
        if let Some(step) = self.quickload()? {
            return Ok(step);
        }
        if !screen.named("GameMenuBtn").is_some_and(|b| b.enabled == Some(false)) {
            self.aside.barred = None;
        } else if self.aside.barred.get_or_insert_with(Instant::now).elapsed() > BARRED {
            (self.aside.barred, self.aside.older, self.asked) = (None, true, Some(Instant::now()));
            return self.perform(Act::Key { key: "f8", why: "the game bars its menu: the newest save is loaded by its key, the older one from there" });
        }
        if self.pause_presses.unanswered() {
            (self.restart_game, self.aside.older) = (true, true);
            return Ok(Step::Acted("the game is to be started again".into()));
        }
        self.perform(menus::pause_menu(screen))
    }

    /// Whether the save just loaded was only the way to the older one wanted.
    pub(super) fn older_next(&mut self) -> bool {
        self.pause_presses = menus::Presses::default();
        std::mem::take(&mut self.aside.older)
    }

    /// Notes the save about to be loaded from the game's Load screen, where `screen` is that one: those listed before it are gone
    /// back past.
    pub(super) fn note_pick(&mut self, screen: &Screen) {
        let Some(list) = screen.named("PlaythroughSavegames").filter(|_| screen.has_widget("LoadGame")) else { return };
        let named: Vec<(bool, u64)> = list.texts().into_iter().filter_map(menus::save_number).collect();
        let at = usize::try_from(list.selected.unwrap_or(0)).unwrap_or(0);
        self.aside.pass(&named, at);
        self.aside.picked = list.texts().into_iter().filter_map(menus::save_number).nth(at);
    }

    /// The newest quicksave, `number`, is loaded by its key: none is gone back past.
    pub(super) fn pick_newest(&mut self, number: Option<u64>) {
        self.aside.pass(&[], 0);
        self.aside.picked = number.map(|number| (true, number));
    }

    /// Whether the quicksave of this number is never loaded any more.
    pub(super) fn laid_aside(&self, number: u64) -> bool {
        self.aside.saves.contains(&(true, number))
    }

    /// The save picked is loaded: when it was made (seconds of the calendar; 0 where not known), and what the party had spent then.
    /// (Told by the save's own time: one asked for and never written, or loaded by its number, had the books a save off.)
    pub(super) fn books_of_the_loaded(&mut self) -> (u64, Ledger) {
        let made = self.aside.picked.take().map_or(0, |(quick, number)| gate::made(quick, number));
        let skipped = usize::try_from(self.bad_saves).unwrap_or(0);
        let back = if made > 0 { books_back(self.saved_epochs.0, &self.saved_epochs.1, made) } else { skipped };
        self.aside.back = back.min(self.saved_history.len());
        let Some(before) = self.aside.back.checked_sub(1) else { return (if made > 0 { made } else { self.saved_epochs.0 }, self.saved_ledger.clone()) };
        let held = self.saved_history.iter().rev().nth(before).cloned().unwrap_or_default();
        (if made > 0 { made } else { self.saved_epochs.1.iter().rev().nth(before).copied().unwrap_or(0) }, held)
    }

    /// A save asked for by its number is loaded: those after it are another timeline's from now on, not only once the game is saved.
    pub(super) fn lay_passed(&mut self) {
        let laid = self.aside.lay();
        log_info!(LOG, "the save asked for is loaded: {laid} after it are laid aside");
    }

    /// The game is being saved after one before the newest was played on from: the ones between are laid aside, and what the party had
    /// spent at each of them with them.
    pub(super) fn lay_aside(&mut self) {
        let laid = self.aside.lay();
        if laid > 0 {
            log_info!(LOG, "{laid} saves of the timeline gone back from are laid aside: never loaded any more");
        }
        for _ in 0..std::mem::take(&mut self.aside.back) {
            self.saved_ledger = self.saved_history.pop().unwrap_or_default();
            self.saved_epochs.0 = self.saved_epochs.1.pop().unwrap_or(0);
        }
    }

    /// Nobody who may join the party or its camp is let die, nor a companion walk out of the company or turn its back on the host (the
    /// player wants everyone with the party to the end, Boo among them: a lever once flung the gnome off the windmill, Wyll and Minthara
    /// were lost unnoticed, and Astarion left over a broken bargain): one found lost is had back by loading the last save, an older one
    /// each time they are lost in it too, and let be only once none of them brought them back.
    pub(super) fn never_lose_a_follower(&mut self) -> Result<Option<Step>, BridgeError> {
        if self.reload || self.kept.looked.is_some_and(|t| t.elapsed() < super::LASTING_EVERY) {
            return Ok(None);
        }
        self.kept.looked = Some(Instant::now());
        let Some(host) = self.story.host().map(str::to_string) else { return Ok(None) };
        let Some(look) = company::look(self, &host)? else { return Ok(None) };
        // (Another land than at the last look: nobody has left the company by the party's journey.)
        if self.kept.land != self.state.level {
            self.kept.land.clone_from(&self.state.level);
            self.kept.team.clear();
            self.kept.leaving = None;
        }
        if let Some((name, step)) = self.kept.lost.take() {
            if company::still_lost(&self.kept, &look, name) {
                if step + 1 < company::STEPS_BACK.len() {
                    return Ok(Some(self.load_for(name, step + 1)));
                }
                log_warning!(LOG, "{name} is lost in every save gone back to: let be");
                self.kept.let_be.insert(name);
            } else {
                self.kept.back = Some((name, step, Instant::now()));
            }
        }
        self.kept.departed = None;
        let newly: Vec<&'static str> = look.dead.iter().copied().filter(|name| self.kept.alive.contains(name) && !self.kept.let_be.contains(name)).collect();
        for name in newly {
            if company::past_saving(self, name)? {
                log_warning!(LOG, "{name} died as the story had it since a time long past (no later save would have them back): let be");
                self.kept.let_be.insert(name);
            }
        }
        if let Some((name, how)) = company::lost(&self.kept, &look, self.parting()) {
            // (Seen gone at two looks in a row, not once: nobody leaves the company for a moment.)
            if how == Loss::Left && self.kept.leaving != Some(name) {
                log_info!(LOG, "{name} is out of the company at this look: seen again before a save is loaded");
                self.kept.leaving = Some(name);
                return Ok(None);
            }
            self.kept.leaving = None;
            let times = self.kept.times.entry(name).or_default();
            *times += 1;
            let times = *times;
            if times <= LOST_TIMES {
                log_warning!(LOG, "{name} of the company is lost ({how:?}), for the {times}. time");
                // (Lost within moments of the load: the save was made with it on its way. Volo burned as the fight for him was won, and
                // the save made of it had him die two seconds in.)
                let doomed = self.kept.back.take().filter(|(of, _, at)| *of == name && at.elapsed() < DOOMED).map(|(_, step, _)| step);
                self.kept.departed = (how == Loss::Left).then_some(name);
                return Ok(Some(self.load_for(name, company::first_step(times, doomed))));
            }
            log_warning!(LOG, "{name} was had back {LOST_TIMES} times and lost again each time: let be");
            self.kept.let_be.insert(name);
        }
        self.kept.leaving = None;
        self.kept.alive = look.living;
        self.kept.team = look.team;
        Ok(None)
    }

    /// Loads the save that stands at `step` of [`company::STEPS_BACK`] to have `name` back.
    fn load_for(&mut self, name: &'static str, step: usize) -> Step {
        let back = company::STEPS_BACK.get(step).or(company::STEPS_BACK.last()).copied().unwrap_or(0);
        log_warning!(LOG, "{name} is lost: loading a save to have them back ({back} skipped)");
        self.kept.lost = Some((name, step));
        self.bad_saves = back;
        self.reload = true;
        Step::Acted("a death is taken back".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_books_are_those_of_the_save_that_was_made_then() {
        let earlier = [100, 200, 300];
        assert_eq!(books_back(400, &earlier, 401), 0, "the newest");
        assert_eq!(books_back(400, &earlier, 301), 1, "the one before it");
        assert_eq!(books_back(400, &earlier, 299), 1, "asked for a moment before the folder tells");
        assert_eq!(books_back(400, &earlier, 150), 3);
        assert_eq!(books_back(400, &earlier, 0), 0, "no time known: the newest's, as ever");
    }

    #[test]
    fn the_saves_gone_back_past_are_laid_aside_once_the_game_is_saved_again() {
        let mut aside = Aside::default();
        aside.pass(&[(true, 9), (false, 4), (true, 8), (true, 7)], 2);
        assert!(aside.saves.is_empty(), "the newest may still be gone back to until the game is saved");
        assert_eq!(aside.lay(), 2);
        assert_eq!(aside.saves, [(false, 4), (true, 9)].into());
        assert_eq!(aside.lay(), 0, "once");
        aside.pass(&[(true, 10), (true, 7)], 0);
        assert_eq!(aside.lay(), 0, "the newest save gone on from");
    }
}
