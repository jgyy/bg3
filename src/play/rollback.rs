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
use super::story::explore::areas::{gate, journal};
use super::{Player, Step};
use crate::bridge::osi::Pos;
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

/// The hotbar's block of what keeps the character shown from acting, and what it says of one who is silenced.
const WARNED: (&str, &str) = ("CapabilitiesErrors", "Silenced");
/// How often the hotbar is read for it, and how long it must say so, nobody being silenced, to be believed.
const MUTE_LOOK: (Duration, Duration) = (Duration::from_secs(1), Duration::from_secs(5));
/// How long after the save was asked for it is loaded (it is written by then), and how long such a cure is not tried again.
const MUTE_CURE: (Duration, Duration) = (Duration::from_secs(6), Duration::from_secs(30 * 60));

/// What is known of a silence that outlasted its spell (see [`Player::never_left_mute`]).
#[derive(Debug, Clone, Default)]
pub(super) struct Mute {
    /// when the hotbar was last read
    looked: Option<Instant>,
    /// since when it says so though nobody is silenced
    since: Option<Instant>,
    /// whether that is certain: it is cured as soon as no fight is on
    sure: bool,
    /// when the save that is to be loaded was asked for
    saved: Option<Instant>,
    /// when it was last cured so
    cured: Option<Instant>,
}

impl Mute {
    /// Takes in a look at the hotbar: whether it warns of a silence, whether one of the party is silenced indeed, and whether a fight is on
    /// (in which the hotbar is another's each turn: one who is not mute says nothing of the rest).
    fn seen(&mut self, warned: bool, silenced: bool, fight: bool, now: Instant) {
        match (warned && !silenced, fight) {
            (true, _) => self.sure |= now.duration_since(*self.since.get_or_insert(now)) >= MUTE_LOOK.1,
            (false, false) => self.since = None,
            (false, true) => {}
        }
    }
}

/// Whether the hotbar `screen` shows says its character cannot speak a spell's words.
fn warned(screen: &Screen) -> bool {
    screen.walk().into_iter().filter(|n| n.name == WARNED.0).any(|block| block.texts().iter().any(|text| text.contains(WARNED.1)))
}

impl Player {
    /// Nobody is left mute by a silence that is over: the game at times takes a silence's status away and leaves what it did (no word of a
    /// spell or a scroll can be spoken, whoever asks is told of no status at all), through rests, journeys and lands; only a load
    /// clears it. Once the fight is over the game is saved and that save loaded. (Tav, silenced in the Foundry, was mute for half an hour
    /// after it with "Can't cast spells: Silenced" over the hotbar, and sound again after a load: 2026-12-17.)
    pub(super) fn never_left_mute(&mut self, screen: &Screen) -> Result<Option<Step>, BridgeError> {
        if self.reload || self.mute.cured.is_some_and(|t| t.elapsed() < MUTE_CURE.1) {
            return Ok(None);
        }
        let fight = self.state.in_combat();
        if let Some(saved) = self.mute.saved {
            if fight || self.state.in_dialog() {
                self.mute.saved = None;
            } else if saved.elapsed() >= MUTE_CURE.0 {
                log_info!(LOG, "the save is made: loading it, to be rid of a silence that outlasted its spell");
                (self.mute, self.bad_saves, self.reload) = (Mute { cured: Some(Instant::now()), ..Mute::default() }, 0, true);
                return Ok(Some(Step::Acted("a silence that outlasted its spell is cured".into())));
            }
            return Ok(None);
        }
        if self.mute.looked.is_none_or(|t| t.elapsed() >= MUTE_LOOK.0) {
            self.mute.looked = Some(Instant::now());
            let warned = warned(screen);
            let mut silenced = false;
            for member in if warned { crate::play::story::party(self)? } else { Vec::new() } {
                silenced |= self.bridge.silenced(&member)?;
            }
            self.mute.seen(warned, silenced, fight, Instant::now());
        }
        if self.mute.sure && !fight && !self.state.in_dialog() && self.playing() {
            let before = self.saved_at;
            self.save()?;
            // (No save is made in the middle of some things: asked for again at the next look.)
            if self.saved_at != before {
                log_warning!(LOG, "the hotbar says somebody is silenced, and nobody is: a silence outlasted its spell: saving the game, to load it again");
                self.mute.saved = Some(Instant::now());
            }
        }
        Ok(None)
    }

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

    /// No quest is lost for good (the user's rule, 2026-12-17: "i want all quests to be completed and coded out, or else revert save"): one
    /// that closes otherwise than it is to has the last save loaded, an older one each time it is lost again.
    pub(super) fn never_lose_a_quest(&mut self) -> Result<Option<Step>, BridgeError> {
        if self.reload || self.state.in_combat() {
            return Ok(None);
        }
        let Some(lost) = journal::lost(self)? else { return Ok(None) };
        // (The last save first; lost in it too, the one from before the step that closes it for good.)
        if let Some((quick, number, _)) = lost.before.filter(|_| lost.times > 0) {
            log_warning!(LOG, "the quest {} was lost: going back to before its chance was taken", lost.title);
            self.load_numbered(quick, number);
            return Ok(Some(Step::Acted("a quest's loss is taken back".into())));
        }
        let back = company::STEPS_BACK.get(usize::try_from(lost.times).unwrap_or(0)).or(company::STEPS_BACK.last()).copied().unwrap_or(0);
        log_warning!(LOG, "the quest {} was lost: loading a save to have it back ({back} skipped)", lost.title);
        self.bad_saves = back;
        self.reload = true;
        Ok(Some(Step::Acted("a quest's loss is taken back".into())))
    }

    /// One of the party fell into a chasm at `at`. Out of a fight it is the walking's own doing (it came after a jump of the host's and
    /// fell short), and is taken back as a player takes it back, by loading the game from before it: nothing is paid to raise them
    /// (the user's rule, 2026-12-18: "revert to a save whereby reviving is never used at all i dont want to waste a single gold on this
    /// bug"; Withers had been paid three times that morning for Lae'zel, who fell into the bog's deep water after each of Wyll's jumps
    /// over it). The jump that led there, the host's last, is none from then on.
    pub(super) fn fell_into_a_chasm(&mut self, faller: &str, at: Pos, fresh: bool) {
        self.travel.fell(at);
        // (Not for a fall the bot reads of as it starts: that one is long over, raised or loaded back from.)
        if !fresh || self.state.in_combat() || self.reload {
            return;
        }
        if let Some(gap) = self.travel.across {
            self.travel.chart.deadly_jump(&[gap.from, gap.landing]);
        }
        log_warning!(LOG, "{faller} fell into a chasm out of a fight: no jump is made there again, and the last save is loaded (nothing is paid to raise them)");
        (self.bad_saves, self.reload) = (0, true);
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
    fn a_silence_that_outlasts_its_spell_is_told_from_one_that_holds() {
        let start = Instant::now();
        let at = |secs: u64| start + Duration::from_secs(secs);
        let mut mute = Mute::default();
        mute.seen(true, true, true, at(0));
        mute.seen(true, true, true, at(20));
        assert!(!mute.sure && mute.since.is_none(), "silenced indeed");
        mute.seen(true, false, false, at(21));
        mute.seen(false, false, false, at(23));
        mute.seen(true, false, false, at(27));
        assert!(!mute.sure, "the warning was on its way out");
        mute.seen(true, false, true, at(28));
        mute.seen(false, false, true, at(31));
        assert!(mute.since.is_some(), "another's turn, another's hotbar");
        mute.seen(true, false, true, at(33));
        assert!(mute.sure);
    }

    #[test]
    fn the_hotbar_tells_of_a_silence() {
        let shown = |cause: &str| {
            let block = serde_json::json!({"view": 1, "tree": {"id": 1, "type": "ls.UICanvas", "children": [{"id": 2, "type": "ItemsControl", "name": "CapabilitiesErrors",
                "children": [{"id": 3, "type": "TextBlock", "text": "Can't cast spells"}, {"id": 4, "type": "TextBlock", "text": cause}]}]}});
            Screen::new(vec![crate::base::lenient::model(&block)])
        };
        assert!(warned(&shown(": Silenced")));
        assert!(!warned(&shown(": Raging")) && !warned(&Screen::default()));
    }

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
