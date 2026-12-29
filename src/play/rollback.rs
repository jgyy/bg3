//! Going back to older saves for the party's company, as a player does who will not play on without one of it.
//!
//! Whoever may join the party or its camp and dies, comes to an end of the story's, thinks so ill of the host that they are about to
//! leave, or walks out of the company is had back by loading a save from before it: the newest, then older and older ones while they are
//! lost in those too ([`company::STEPS_BACK`]). The saves gone back past are of a timeline laid aside: once the game is saved again they
//! are never loaded any more ([`Player::lay_aside`]).

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde_json::json;

use super::combat::{self, budget::Ledger};
use super::menus::{self, Act};
use super::story::company::{self, Loss};
use super::story::explore::areas::{gate, journal};
use super::story::walkthrough;
use super::{Player, Step};
use crate::bridge::osi::Pos;
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.rollback");

/// How soon after a save was loaded for the party's dead the dead found out of reach again show that save to hold them dead too.
pub(super) const DEAD_AGAIN: Duration = Duration::from_secs(240);

/// The story's flag of the Emperor's tadpole eaten (by the host, on the astral shore or out of the pack): nobody else has it then.
const GIFT_EATEN: &str = "GLO_Tadpole_Event_AstralTouchedTadpoleEaten_249a47a8-7c31-8360-7d93-197a3c6b4057";
/// The level of Rivington, where the companions are given the Emperor's gift.
const RIVINGTON: &str = "BGO_Main_A";
/// What the save from before the Emperor's gift is kept under, and how many times it is loaded for a gift eaten.
const GIFT: (&str, u32) = ("the Emperor's gift", 2);

/// How many times the save from before the pool is loaded for the prison's captives left to die.
const JAILED_LOADS: u32 = 2;
/// What those loads are counted under, among the loads kept for the areas and quests (persisted).
const JAILED_KEY: &str = "the prison's captives";
/// How soon after a load a wrong outcome found set means the save itself holds it.
const UNDO_FRESH: Duration = Duration::from_secs(20);
/// How often the flags that tell an objective went wrong are asked about.
const UNDO_EVERY: Duration = Duration::from_secs(5);
/// How often the fight with Ansur is fought anew at most for him to fall out of the air.
const LANDINGS: u32 = 4;
/// How many turns of his in a row run out with nothing done before he is taken to be stuck.
const STUCK_TURNS: u32 = 2;
/// How long after his defeat the game is given to tell that his flight was broken.
const TOLD_LATE: Duration = Duration::from_secs(3);
/// How many times a save is loaded to take one objective back.
const MAX_UNDO: u32 = 10;
/// How many saves older than the last are loaded where that one holds what went wrong as well.
const OLDER_SAVES: u32 = 3;
/// For how many loads to have one of the company back an objective given up for going wrong is tried anew, and how lately that must have been.
const TRIED_ANEW: (usize, Duration) = (2, Duration::from_secs(600));
/// How soon after a save was loaded for one of the company their loss again has an older one loaded, not the same.
const DOOMED: Duration = Duration::from_secs(60);
/// How long after the party is first seen in a land one of the company found dead there, no fight fought in it yet, is not the land's doing: the
/// story had them so before the party came, or reads them so while its people are set on their stage.
const ARRIVING: Duration = Duration::from_secs(180);
/// How long a passage's fade may keep the screen black before the game is asked to lift it, and before a save is loaded.
const FADE_OF_A_PASSAGE: (Duration, Duration) = (Duration::from_secs(10), Duration::from_secs(25));
/// The same for any other fade that takes no input (a load's own takes a few seconds too).
const FADE_STUCK: (Duration, Duration) = (Duration::from_secs(35), Duration::from_secs(60));
/// How many times the game is asked to lift a fade, and how long apart.
const LIFTS: u32 = 3;
/// See [`LIFTS`].
const LIFT_EVERY: Duration = Duration::from_secs(4);
/// How long before the screen turns black a passage may have been made, or a save that holds the fade.
const BEFORE_THE_FADE: Duration = Duration::from_secs(6);
/// How long before it a save may have been loaded that brought it back.
const LOADED_INTO_IT: Duration = Duration::from_secs(30);
/// After how many passages stuck in a row from the newest save the one before it is loaded.
const STUCK_AGAIN: u32 = 3;
/// How often a save is loaded for the same one in all before they are let be: had back each time and lost again in the same fight,
/// Volo was loaded back for four times in seven minutes, and nothing would have ended it.
const LOST_TIMES: u32 = 14;
/// The same for one of the ten companions, who are to be with the party to its end whatever it takes ("make sure no party members leave party or die
/// permanently", the user, 2026-12-23).
const LOST_TIMES_OF_THE_TEN: u32 = 60;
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

/// The save to go on with in place of the newest of `saves` (the newest first), where that one is laid `aside`: the newest that is not. None
/// where the newest is good, or none is.
fn past_the_aside(saves: &[(bool, u64)], aside: &BTreeSet<(bool, u64)>) -> Option<(bool, u64)> {
    saves.first().filter(|newest| aside.contains(newest))?;
    saves.iter().find(|save| !aside.contains(save)).copied()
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
    /// the save last loaded: a quicksave or not, and its number (None where it was not told: the game started, a load by hand)
    loaded: Option<(bool, u64)>,
    /// how many saves in a row were loaded with the party dead for good again soon after, since the game was last saved
    doomed: u32,
    /// when each of the party was last seen alive out of a fight
    alive_at: BTreeMap<String, Instant>,
    /// when the party was last in a fight
    fought: Option<Instant>,
    /// when the party was last looked at for a death out of a fight
    looked: Option<Instant>,
    /// since when somebody of the party has lain down out of a fight, and who
    down_since: Option<(String, Instant)>,
    /// when the copy of Honour mode's single save put back a moment ago was written (seconds of the calendar)
    pub(super) restored: Option<u64>,
}

/// How long one of the party may lie down out of a fight, no hand getting them up, before the party is taken to be where it cannot be got
/// out of (lying in a fire's ground no helper may walk onto, the rest that heals them refused): a save is loaded then.
const DOWN_STUCK: Duration = Duration::from_secs(60);
/// The same for a save loaded a moment ago (within [`FRESH_LOAD`]): where the party is found down in it, no hand getting them up either, the save
/// is the bad one, and the wait is short.
const DOWN_STUCK_LOADED: Duration = Duration::from_secs(25);
/// How long after a load the save is the suspect of what the party is found in.
const FRESH_LOAD: Duration = Duration::from_secs(120);

/// How often the party is looked at for a death out of a fight.
const DEATH_LOOK: Duration = Duration::from_secs(1);

/// Whether a member of the party who lies dead died out of a fight: they were seen alive (`alive`) after the party was last in a fight
/// (`fought`), so no fight killed them. Where they were not seen alive at all (a save loaded with them dead) it is not known.
fn died_out_of_battle(alive: Option<Instant>, fought: Option<Instant>) -> bool {
    alive.is_some_and(|seen| fought.is_none_or(|fight| seen > fight))
}

/// How many more saves are skipped for each save in a row that was loaded and had the party dead again at once (past the saves laid aside by
/// that): the saves made in a fire, one after another, were all one death, and loaded one by one took a quarter of an hour.
const DOOMED_SKIPS: [i64; 4] = [0, 1, 2, 4];

impl Aside {
    /// Notes which saves of the game's list (`named`, newest first) stand before the one picked.
    fn pass(&mut self, named: &[(bool, u64)], picked: usize) {
        self.passed = named.iter().take(picked).copied().collect();
    }

    /// The save last loaded is a bad one (the party fell on it at once): it is laid aside for good with those passed to get to it, which
    /// the party had fallen on as well. The save, and how many were laid aside in all; None where the save loaded is not known.
    fn condemn(&mut self) -> Option<((bool, u64), usize)> {
        let save = self.loaded.take()?;
        self.passed.push(save);
        self.doomed += 1;
        Some((save, self.lay()))
    }

    /// Forgets the saves laid aside whose numbers the game gives out anew, `highest` being the highest quicksave's and autosave's in its folder:
    /// those above are there no more, and the next saves made bear their numbers. How many there were. (A timeline up to quicksave 1199 was moved
    /// out of the folder, the game counted on from 1118, and every quicksave of the new timeline was taken for one laid aside: each load
    /// went past them all to the last autosave, 2026-12-22.)
    fn renumbered(&mut self, highest: (u64, u64)) -> usize {
        let before = self.saves.len();
        self.saves.retain(|(quick, number)| *number <= if *quick { highest.0 } else { highest.1 });
        before - self.saves.len()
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
/// A plaque in the Silent Library's hall, and how far its silence reaches from it: a plane of silence covers the hall, whoever casts in it is mute
/// by the library's design with no status to say so (it was cured by a load, to no end, twice in five minutes there, 2026-12-19).
const LIBRARY: (&str, f64) = ("S_SHA_BookPlaque_906234ec-0dbb-48dc-ae60-74d27e6b07cc", 60.0);
/// How often the hotbar is read for it, and how long it must say so, nobody being silenced, to be believed.
const MUTE_LOOK: (Duration, Duration) = (Duration::from_secs(1), Duration::from_secs(5));
/// How long after the save was asked for it is loaded (it is written by then), and how long such a cure is not tried again (but for a new silence).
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
    /// when the save that is to be loaded was asked for, by this clock and in seconds of the calendar
    saved: Option<(Instant, u64)>,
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
        // (Not tried again for a while where the load did not help; one that came of a new silence is cured as soon as the first was: the party stood mute in camp after the
        // Foundry's laboratory, fought twice, "can't cast spells, silenced", the user, 2026-12-26.)
        if self.reload || self.mute.cured.is_some_and(|t| t.elapsed() < MUTE_CURE.1 && self.state.hushed.is_none_or(|h| h < t)) {
            return Ok(None);
        }
        let fight = self.state.in_combat();
        if let Some((saved, asked)) = self.mute.saved {
            if fight || self.state.in_dialog() {
                self.mute.saved = None;
            } else if saved.elapsed() >= MUTE_CURE.0 && crate::play::story::explore::areas::gate::made_since(asked.saturating_sub(2)).is_empty() {
                log_warning!(LOG, "the save asked for was not made: nothing is loaded for the silence before one is");
                (self.mute.saved, self.save_owed) = (None, Some(Instant::now()));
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
            if warned && self.host_in_library()? {
                (self.mute.since, self.mute.sure) = (None, false);
                return Ok(None);
            }
            let mut silenced = false;
            for member in if warned { crate::play::story::party(self)? } else { Vec::new() } {
                silenced |= self.bridge.silenced(&member)?;
            }
            self.mute.seen(warned, silenced, fight, Instant::now());
        }
        if self.mute.sure && !fight && !self.state.in_dialog() && self.playing() {
            let (before, asked) = (self.saved_at, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()));
            self.save()?;
            // (No save is made in the middle of some things: asked for again at the next look.)
            if self.saved_at != before || super::chores::just_asked(&self.chores) {
                log_warning!(LOG, "the hotbar says somebody is silenced, and nobody is: a silence outlasted its spell: saving the game, to load it again");
                self.mute.saved = Some((Instant::now(), asked));
            }
        }
        Ok(None)
    }

    /// Whether the host stands in the Silent Library's hall, where the silence is the place's.
    fn host_in_library(&self) -> Result<bool, BridgeError> {
        let Some(host) = self.story.host() else { return Ok(false) };
        Ok(self.bridge.distance(host, LIBRARY.0)?.is_some_and(|d| d <= LIBRARY.1))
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

    /// Whether a fight began after what was asked for at `asked`: the game's question about it is answered no. (The gate of the House of Hope, used as the talk
    /// with Raphael ended, asked whether to leave as his fight began: answered yes, the party was out of the fight in its first round, 2026-12-23.)
    pub(super) fn overtaken_by_a_fight(&self, asked: Instant) -> bool {
        self.state.in_combat() && (!self.fighting || self.fighting_since.is_none_or(|began| began > asked))
    }

    /// A fade that takes no input and does not lift, the screen black for `black` now. That of a passage (a hatch, a journey) lifts within seconds: where it
    /// does not, the game is asked to lift it ([`LIFTS`] times), and then a save is loaded: the newest, unless that one was made under the fade
    /// itself or brought it back. (One older than the newest was loaded each time, with an hour's treasures to be fetched again, 2026-12-23.)
    pub(super) fn stuck_fade(&mut self, screen: &Screen, black: Duration) -> Result<Option<Step>, BridgeError> {
        if !menus::faded(screen) {
            return Ok(None);
        }
        let passage = self.arrival.within(black + BEFORE_THE_FADE);
        let (lift, load) = if passage { FADE_OF_A_PASSAGE } else { FADE_STUCK };
        if black > load {
            if !self.reload {
                let made_under = self.saved_at.is_some_and(|t| t.elapsed() < black + BEFORE_THE_FADE) || self.loaded_at.is_some_and(|t| t.elapsed() < black + LOADED_INTO_IT);
                let again = i64::from(self.arrival.stuck_again() / STUCK_AGAIN);
                self.bad_saves = if made_under { self.bad_saves + 1 } else { again };
                log_warning!(LOG, "the screen stays black behind a fade that takes no input: loading a save from before it ({} skipped)", self.bad_saves);
                self.reload = true;
            }
            return self.perform(menus::pause_menu(screen)).map(Some);
        }
        if black > lift + LIFT_EVERY * self.arrival.lifted && self.arrival.lifted < LIFTS {
            if let Some(host) = self.story.host().map(str::to_string) {
                self.arrival.lifted += 1;
                // (Three arguments, as the game's own story has it: called with four the game had refused it every time it was needed.)
                let taken = self.bridge.call("ClearScreenFade", &[json!(host), json!(0.5), json!("")])?;
                log_info!(LOG, "the screen is black for {:.0} s now: the game is asked to lift its fade (taken: {taken})", black.as_secs_f64());
                return Ok(Some(Step::Acted("asked for the fade to be lifted".into())));
            }
        }
        // (Nothing is pressed under a passage's fade: it is no cutscene.)
        self.black = passage;
        Ok(passage.then(|| Step::Waited("a passage's fade".into())))
    }

    /// The main menu's "Continue" goes on with the newest save, one laid aside too: where the game was closed after a save was gone back to and
    /// before it was saved again, the timeline gone back from was played on (2026-12-23: back to quicksave 1431 for the counsellor's life, and the
    /// next morning on from the autosave she had been led to her death from). The newest save not laid aside is asked for by its number then.
    pub(super) fn never_continue_one_aside(&mut self, screen: &Screen) {
        // (Nor is another campaign's gone on with where the one begun was closed before its first save: it is begun again.)
        if screen.has_widget("MainMenu") && !["DMSettings", "CharacterCreation", "LoadGame"].iter().any(|w| screen.has_widget(w)) && self.campaign.lost_unsaved() {
            log_info!(LOG, "the playthrough begun was closed before its first save: it is begun again");
            self.new_game = true;
        }
        if !screen.has_widget("MainMenu") || screen.has_widget("LoadGame") || self.reload || self.new_game || self.branches.under.is_some() || self.aside.picked.is_some() {
            return;
        }
        let saves = gate::newest_first();
        // (The newest gone on with is a load like any other: what came after it was saved is not in it. Taken for the game the bot had left, the Mac shut down ten minutes after the
        // last save, the torches of the Wyrmway were held to be lit, and the party left the prison without the dragon, 2026-12-26.)
        if let Some(newest) = saves.first().filter(|newest| !self.aside.saves.contains(newest)) {
            self.aside.picked = Some(*newest);
            self.looked = true;
            return;
        }
        if let Some((quick, number)) = past_the_aside(&saves, &self.aside.saves) {
            log_info!(LOG, "the newest save is one laid aside: it is not continued");
            self.load_numbered(quick, number);
            // (The game is at its main menu: the next story seen is the one loaded, not one that ran before the bot looked.)
            self.looked |= self.reload;
        }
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

    /// The newest save, `newest`, is loaded by the quicksave's key: none is gone back past. (It may be an autosave: the game writes no quicksave while it makes one of its own. Taken for the
    /// quicksave of before the night's rest, the one before the Stone Lord had the party fight him with one spell slot of sixteen, 2026-12-28.)
    pub(super) fn pick_newest(&mut self, newest: Option<(bool, u64)>) {
        self.aside.pass(&[], 0);
        self.aside.picked = newest;
    }

    /// Whether this save is never loaded any more.
    pub(super) fn laid_aside(&self, save: (bool, u64)) -> bool {
        self.aside.saves.contains(&save)
    }

    /// The save picked is loaded: when it was made (seconds of the calendar; 0 where not known), and what the party had spent then.
    /// (Told by the save's own time: one asked for and never written, or loaded by its number, had the books a save off.)
    pub(super) fn books_of_the_loaded(&mut self) -> (u64, Ledger) {
        (self.aside.alive_at, self.aside.fought) = (BTreeMap::new(), None);
        self.aside.loaded = self.aside.picked.take();
        let made = self.aside.restored.take().unwrap_or_else(|| self.aside.loaded.map_or(0, |(quick, number)| gate::made(quick, number)));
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

    /// Lays these saves aside: a side branch's own.
    pub(crate) fn lay_these(&mut self, saves: Vec<(bool, u64)>) {
        self.aside.saves.extend(saves);
    }

    /// The game is being saved after one before the newest was played on from: the ones between are laid aside, and what the party had
    /// spent at each of them with them.
    pub(super) fn lay_aside(&mut self) {
        self.aside.doomed = 0;
        let laid = self.aside.lay();
        if laid > 0 {
            log_info!(LOG, "{laid} saves of the timeline gone back from are laid aside: never loaded any more");
        }
        let anew = gate::highest().map_or(0, |highest| self.aside.renumbered(highest));
        if anew > 0 {
            log_info!(LOG, "{anew} saves laid aside are in the game's folder no more: their numbers are the next saves' own");
        }
        for _ in 0..std::mem::take(&mut self.aside.back) {
            self.saved_ledger = self.saved_history.pop().unwrap_or_default();
            self.saved_epochs.0 = self.saved_epochs.1.pop().unwrap_or(0);
        }
    }

    /// The save last loaded is bad: the party lies dead for good again soon after it (`DEAD_AGAIN`). It is laid aside for good, and never loaded
    /// again (not by a later fall, not after the bot is started again: the saves laid aside are kept), with the newer ones the party passed
    /// to get to it; the further back the next load goes the more saves in a row proved so. The user's wish, 2026-12-18: "edit the bot code to
    /// skip bad saves otherwise there is no good way to resolve situations".
    pub(super) fn doom_loaded(&mut self) {
        let fresh = self.loaded_at.is_some_and(|t| t.elapsed() < DEAD_AGAIN);
        let Some(((quick, number), laid)) = fresh.then(|| self.aside.condemn()).flatten() else {
            // (A save not told, or loaded long ago: the one before the newest, as it was.)
            self.bad_saves += 1;
            return;
        };
        let more = DOOMED_SKIPS.get(self.aside.doomed as usize - 1).or(DOOMED_SKIPS.last()).copied().unwrap_or(0);
        self.bad_saves = more;
        log_warning!(
            LOG,
            "the {} {number} had the party dead for good again at once: laid aside, never loaded again ({laid} saves laid aside in all, {more} more skipped, {} bad ones in a row)",
            if quick { "quicksave" } else { "save" },
            self.aside.doomed
        );
    }

    /// Nobody of the party dies out of a fight (the user's rule, 2026-12-18: "i cant have any party member dying outside of battle"): fire, a
    /// fall, a trap or a bug of the walking is no death a scroll or a payment to Withers makes good, but one a save is loaded for, from
    /// before it, as a player takes back what must not stand (the host burnt to death in the inn's yard, and four scrolls of revivify were read
    /// over him in the fire he stood in). A save the party dies in again at once is laid aside for good ([`Player::doom_loaded`]).
    pub(super) fn never_die_out_of_battle(&mut self) -> Result<Option<Step>, BridgeError> {
        if self.state.in_combat() || self.fighting {
            self.aside.fought = Some(Instant::now());
            return Ok(None);
        }
        if self.reload || self.state.level.is_none() || self.aside.looked.is_some_and(|t| t.elapsed() < DEATH_LOOK) {
            return Ok(None);
        }
        self.aside.looked = Some(Instant::now());
        let fought = self.aside.fought;
        let dead = super::party::fallen(self)?;
        if let Some(who) = dead.iter().find(|who| died_out_of_battle(self.aside.alive_at.get(who.as_str()).copied(), fought)).cloned() {
            log_warning!(LOG, "{who} died out of a fight: not raised, nothing is spent on it: a save from before is loaded");
            return Ok(Some(self.take_back()));
        }
        let now = Instant::now();
        let mut down = None;
        for member in super::party::party(self)? {
            self.aside.alive_at.insert(member.clone(), now);
            // (At no hit points, down or not: the host stood at none for minutes in a save, no hand lifting them, the rest asked for refused.)
            if down.is_none() && self.bridge.hitpoints(&member)?.is_some_and(|hp| hp == 0 || (hp == 1 && self.bridge.has_status(&member, "DOWNED").unwrap_or(false))) {
                down = Some(member);
            }
        }
        let Some(down) = down else {
            self.aside.down_since = None;
            return Ok(None);
        };
        let since = match self.aside.down_since.take() {
            Some((who, since)) if who == down => since,
            _ => now,
        };
        self.aside.down_since = Some((down.clone(), since));
        let limit = if self.loaded_at.is_some_and(|t| t.elapsed() < FRESH_LOAD) { DOWN_STUCK_LOADED } else { DOWN_STUCK };
        if since.elapsed() < limit {
            return Ok(None);
        }
        log_warning!(LOG, "{down} has lain down out of a fight for {} s and nobody got them up: a save from before it is loaded", since.elapsed().as_secs());
        Ok(Some(self.take_back()))
    }

    /// A death, or a fall nobody gets up from, out of a fight is taken back: the save before it is loaded (one further back where the
    /// save loaded a moment ago had the party fall at once, and that one is laid aside for good).
    fn take_back(&mut self) -> Step {
        if self.loaded_at.is_some_and(|t| t.elapsed() < DEAD_AGAIN) {
            self.doom_loaded();
        } else {
            self.bad_saves = 0;
        }
        (self.aside.alive_at, self.aside.fought, self.aside.down_since, self.last_fall, self.reload) = (BTreeMap::new(), None, None, Some(Instant::now()), true);
        Step::Acted("a death out of a fight is taken back".into())
    }

    /// Nobody who may join the party or its camp is let die, nor a companion walk out of the company or turn its back on the host (the
    /// player wants everyone with the party to the end, Boo among them: a lever once flung the gnome off the windmill, Wyll and Minthara
    /// were lost unnoticed, and Astarion left over a broken bargain): one found lost is had back by loading the last save, an older one
    /// each time they are lost in it too, and let be only once none of them brought them back.
    pub(super) fn never_lose_a_follower(&mut self) -> Result<Option<Step>, BridgeError> {
        // (A campaign played with the cheat is for its end alone: nobody is gone back for, see `cheat`.)
        if self.cheat.on {
            return Ok(None);
        }
        if let Some(step) = self.never_die_out_of_battle()? {
            return Ok(Some(step));
        }
        if let Some(step) = self.never_leave_the_jailed_to_die()? {
            return Ok(Some(step));
        }
        if let Some(step) = self.never_eat_the_gift()? {
            return Ok(Some(step));
        }
        // (Who falls on a side branch is alive in the run, which is loaded again after it: Valeria is the murder god's offering on one.)
        if self.reload || self.branches.under.is_some() || self.kept.looked.is_some_and(|t| t.elapsed() < super::LASTING_EVERY) {
            return Ok(None);
        }
        self.kept.looked = Some(Instant::now());
        let Some(host) = self.story.host().map(str::to_string) else { return Ok(None) };
        let Some(look) = company::look(self, &host)? else { return Ok(None) };
        if look.approvals != self.kept.approvals {
            let told: Vec<String> = look.approvals.iter().filter(|now| !self.kept.approvals.contains(now)).map(|(name, rating)| format!("{name} {rating}")).collect();
            log_info!(LOG, "what they think of the host now: {}", told.join(", "));
            self.kept.approvals.clone_from(&look.approvals);
        }
        // (Another land than at the last look: nobody has left the company by the party's journey.)
        if self.kept.land != self.state.level {
            self.kept.land.clone_from(&self.state.level);
            self.kept.team.clear();
            self.kept.leaving = None;
            self.kept.arrived = Some((Instant::now(), false));
        }
        if let Some((_, fought)) = self.kept.arrived.as_mut() {
            *fought |= self.state.in_combat() || self.fighting_since.is_some();
        }
        if let Some((name, step)) = self.kept.lost.take() {
            if company::still_lost(&self.kept, &look, name) {
                if step + 1 < company::STEPS_BACK.len() {
                    return Ok(Some(self.load_for(name, step + 1)));
                }
                // (One of the ten is looked for in the oldest of them again: the saves made since are laid aside with each load.)
                if company::of_the_ten(name) && *self.kept.times.entry(name).and_modify(|times| *times += 1).or_insert(1) <= LOST_TIMES_OF_THE_TEN {
                    return Ok(Some(self.load_for(name, step)));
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
            } else if self.kept.arrived.is_some_and(|(at, fought)| !fought && at.elapsed() < ARRIVING) && !company::of_the_ten(name) {
                // (Not one of the ten companions: Jaheira, left in camp as the party first came to the Lower City, read dead there, her leaving for
                // good the arrival's own script (GLO_Companion_Jaheira.txt), and was let be, 2026-12-21; a save of the way, the walkthrough taking
                // her along, has her back.)
                // (Voss read dead in the scene that brings the party to Rivington, ten seconds into the land: the last save was loaded, an older
                // one after it, each from the camp of the road, where he reads alive, and each led back to the same scene, 2026-12-20.)
                log_warning!(LOG, "{name} reads dead as the party arrives in this land, with no fight fought in it: nothing done here took them, and no save of the way here has them back: let be");
                self.kept.let_be.insert(name);
            }
        }
        if let Some((name, how)) = company::lost(&self.kept, &look, self.parting()) {
            if how == Loss::Left && company::ran_ahead(self, name)? {
                return Ok(None);
            }
            // (Seen gone at two looks in a row, not once: nobody leaves the company for a moment.)
            if how == Loss::Left && self.kept.leaving != Some(name) {
                log_info!(LOG, "{name} is out of the company at this look: seen again before a save is loaded");
                self.kept.leaving = Some(name);
                return Ok(None);
            }
            self.kept.leaving = None;
            // (One the story takes, or sends away, by what the walkthrough itself was after is let be: the Dark Urge's father accepted.)
            if company::past_saving(self, name)? {
                log_warning!(LOG, "{name} is lost ({how:?}) by the story's own doing (no save would have them back): let be");
                self.kept.let_be.insert(name);
                return Ok(None);
            }
            let times = self.kept.times.entry(name).or_default();
            *times += 1;
            let times = *times;
            let most = if company::of_the_ten(name) { LOST_TIMES_OF_THE_TEN } else { LOST_TIMES };
            if times <= most {
                log_warning!(LOG, "{name} of the company is lost ({how:?}), for the {times}. time");
                // (Lost within moments of the load: the save was made with it on its way. Volo burned as the fight for him was won, and
                // the save made of it had him die two seconds in.)
                let doomed = self.kept.back.take().filter(|(of, _, at)| *of == name && at.elapsed() < DOOMED).map(|(_, step, _)| step);
                self.kept.departed = (how == Loss::Left).then_some(name);
                if doomed.is_some() {
                    if let Some(((_, number), laid)) = self.aside.condemn() {
                        log_warning!(LOG, "the save {number} loaded for {name} had them lost again at once: laid aside, never loaded again ({laid} saves laid aside in all)");
                    }
                }
                return Ok(Some(self.load_for(name, company::first_step(times, doomed))));
            }
            log_warning!(LOG, "{name} was had back {most} times and lost again each time: let be");
            self.kept.let_be.insert(name);
        }
        self.kept.leaving = None;
        self.kept.alive = look.living;
        self.kept.team = look.team;
        Ok(None)
    }

    /// The prison's captives are not left to die (the user, 2026-12-20: "i want as many allies alive as possible"): where the Nightsong's fate is decided
    /// with no jailbreak made, and the cult has killed the tieflings and the gnomes in the cells, the save from before the step into the pool is loaded, the
    /// jailbreak being a step of the line before it. At most [`JAILED_LOADS`] times; then they are let be. (Never on a side branch: the first campaign's
    /// captives were dead, and the run's save was loaded over the branch begun a moment before, 2026-12-22.)
    pub(super) fn never_leave_the_jailed_to_die(&mut self) -> Result<Option<Step>, BridgeError> {
        if self.reload || self.branches.under.is_some() || self.state.in_combat() || self.kept.jailed_looked.is_some_and(|t| t.elapsed() < super::LASTING_EVERY) {
            return Ok(None);
        }
        self.kept.jailed_looked = Some(Instant::now());
        let Some(&(quick, number, _)) = self.story.explore.visits.before.get(gate::CLOSES[0].0) else { return Ok(None) };
        if self.story.explore.visits.reloads.get(JAILED_KEY).is_some_and(|times| *times >= JAILED_LOADS) || !walkthrough::jailed_chance_lost(self)? {
            return Ok(None);
        }
        *self.story.explore.visits.reloads.entry(JAILED_KEY.to_string()).or_insert(0) += 1;
        log_warning!(
            LOG,
            "the prison's captives are dead, the jailbreak never made: going back to the save from before the step into the pool ({} {number})",
            if quick { "quicksave" } else { "autosave" }
        );
        self.load_numbered(quick, number);
        Ok(Some(Step::Acted("the prison's captives are taken back".into())))
    }

    /// The Emperor's gift, the Astral-Touched Tadpole, is never eaten (the user, 2026-12-20: "it got eaten up revert save such that every party member use
    /// it"): opened to, it evolves the host and stays in the pack for every companion who will have it; eaten, it is gone (`GLO_Tadpole_PostEA.txt`). From
    /// the astral shore till Rivington is left the newest save made with it whole is kept in mind; with the gift found eaten, that save is loaded, at most
    /// [`GIFT`]`.1` times (`dialog::allies` has the words that open the mind to it instead). (It was the save from before his scene, and the fourth companion's
    /// slip took three others' talks and two fights with it, 2026-12-27 17:01.)
    pub(super) fn never_eat_the_gift(&mut self) -> Result<Option<Step>, BridgeError> {
        if self.reload || self.branches.under.is_some() || self.state.in_combat() || self.state.in_dialog() || self.kept.gift_looked.is_some_and(|t| t.elapsed() < super::LASTING_EVERY) {
            return Ok(None);
        }
        self.kept.gift_looked = Some(Instant::now());
        if !self.bridge.flag(GIFT_EATEN, super::story::NULL_GUID)? {
            let about = self.state.level.as_deref().is_some_and(|level| level == walkthrough::interlude::INTERLUDE || level == RIVINGTON);
            // (Not kept for good: the game keeps its last saves, and the gift is looked at four times a minute. Nor one of a timeline gone back from, newer
            // by the clock as it is: the gift is eaten in that one.)
            if let Some(save) = about.then(gate::newest_save).flatten().filter(|save| !self.aside.saves.contains(&(save.0, save.1))) {
                self.story.explore.visits.before.insert(GIFT.0.to_string(), save);
            }
            return Ok(None);
        }
        let Some(&(quick, number, _)) = self.story.explore.visits.before.get(GIFT.0) else { return Ok(None) };
        if self.story.explore.visits.reloads.get(GIFT.0).is_some_and(|times| *times >= GIFT.1) {
            return Ok(None);
        }
        *self.story.explore.visits.reloads.entry(GIFT.0.to_string()).or_insert(0) += 1;
        log_warning!(LOG, "the Emperor's tadpole was eaten, and no companion can have it: going back to the last save with it whole ({} {number})", if quick { "quicksave" } else { "autosave" });
        self.load_numbered(quick, number);
        Ok(Some(Step::Acted("the Emperor's gift is taken back".into())))
    }

    /// No quest is lost for good (the user's rule, 2026-12-17: "i want all quests to be completed and coded out, or else revert save"): one
    /// that closes otherwise than it is to has the last save loaded, an older one each time it is lost again. (Save by a Dark Urge, whose campaign is for
    /// the achievements only it can have: no side matter holds it up, nor sends it back.)
    pub(super) fn never_lose_a_quest(&mut self) -> Result<Option<Step>, BridgeError> {
        if self.reload || self.branches.under.is_some() || self.story.lead.urge || self.cheat.on || self.state.in_combat() {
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
    ///
    /// One thrown into it by a trap was led astray by no jump: the ground and the jumps about stay what they were.
    pub(super) fn fell_into_a_chasm(&mut self, faller: &str, by: &str, at: Pos, fresh: bool) {
        let thrown = by.contains("Trap");
        if !thrown {
            self.travel.fell(at);
        }
        // (Not for a fall the bot reads of as it starts: that one is long over, raised or loaded back from.)
        if !fresh || self.state.in_combat() || self.reload {
            return;
        }
        // (Nor in the last battle, whatever the bot has read of it so far: the brain's orbs break the platforms its fighters stand on, and all
        // who fell rise once it is dead. Started anew in the midst of it, the bot took Shadowheart's fall for a jump gone wrong, and the
        // load ended a fight that was being won, 2026-12-22.)
        if self.bridge.flag(walkthrough::ATOP, super::story::NULL_GUID).unwrap_or(false) {
            log_info!(LOG, "{faller} fell in the last battle: fought on without them");
            return;
        }
        // (The crossing noted, or else the host's last jump, whatever the party's state was: this gap took Karlach's life three times in a day
        // before it was barred, because no crossing was noted for two of them, 2026-12-20: "the jumping into chasm issue is still there".)
        let gap = self.travel.across.map(|gap| [gap.from, gap.landing]).or_else(|| self.travel.chart.last_jump());
        if thrown {
            log_warning!(LOG, "{faller} was thrown into a chasm by {by}: the last save is loaded (nothing is paid to raise them)");
            (self.bad_saves, self.reload) = (0, true);
            return;
        }
        if let Some(gap) = gap {
            self.travel.chart.deadly_jump(&gap);
        }
        log_warning!(LOG, "{faller} fell into a chasm out of a fight: no jump is made there again, and the last save is loaded (nothing is paid to raise them)");
        (self.bad_saves, self.reload) = (0, true);
    }

    /// Whether Ansur is beaten without having been struck out of the air, the achievement for that not had, and his fight is to be fought anew.
    pub(super) fn grounded(&self) -> bool {
        self.landings.0 < LANDINGS && !self.state.crashed && self.state.flags.contains(walkthrough::allies::ANSUR_FELL) && self.steam.worth_a_load(combat::plans::CRASH_LANDING)
    }

    /// Takes the fight with Ansur back where he fell on the ground: "Crash Landing" is his being knocked out of the air, and he falls but once in a
    /// playthrough. The save made before the fight is loaded, [`LANDINGS`] times at most; the story goes on after that. None where nothing is to be taken back.
    pub(super) fn fell_on_the_ground(&mut self) -> Option<Step> {
        if self.reload || !self.grounded() {
            self.landings.1 = None;
            return None;
        }
        // (What broke his flight may be told a moment after his death is.)
        if self.landings.1.get_or_insert_with(Instant::now).elapsed() < TOLD_LATE {
            return Some(Step::Waited("whether the dragon fell out of the air is told in a moment".into()));
        }
        self.landings = (self.landings.0 + 1, None);
        log_warning!(LOG, "Ansur fell on the ground, not out of the air: loading the save before his fight for \"Crash Landing\" (try {})", self.landings.0 + 1);
        (self.bad_saves, self.reload) = (0, true);
        Some(Step::Acted("the dragon's fall is taken back".into()))
    }

    /// Takes the fight with Ansur back where the game's own mind for him is stuck (turn after turn of his runs out with nothing done): he never takes wing then,
    /// and the party stands about him for nothing. [`LANDINGS`] times at most, as for his fall on the ground. None where he fights.
    pub(super) fn dragon_stuck(&mut self) -> Option<Step> {
        let turns = self.state.stuck.iter().find(|(who, _)| who.contains(combat::plans::ANSUR)).map(|(_, n)| *n)?;
        if turns < STUCK_TURNS || self.reload || self.landings.0 >= LANDINGS || !self.steam.worth_a_load(combat::plans::CRASH_LANDING) {
            return None;
        }
        self.landings.0 += 1;
        self.state.stuck.clear();
        log_warning!(LOG, "Ansur has let {turns} turns run out with nothing done: he is stuck and will never take wing, loading the save before his fight (try {})", self.landings.0 + 1);
        (self.bad_saves, self.reload) = (0, true);
        Some(Step::Acted("the fight with the stuck dragon is taken back".into()))
    }

    /// What the objective was after went wrong beyond mending (one of its `undo` flags is set: an answer made a
    /// talk a fight): taken back, as a player loads the save before it. Never for a lost roll: the dice stand (see `dialog::fate`). Where the saves themselves hold the wrong
    /// outcome (the flag is found set right after a load, of [`OLDER_SAVES`] older ones too where it was seen to happen), or after [`MAX_UNDO`] tries, the objective is given up and
    /// the story goes on without it. The step, or None when nothing went wrong.
    pub(crate) fn undo(&mut self) -> Result<Option<Step>, BridgeError> {
        // (A fight over is fought for nothing. The next one, before anybody's turn in it, was taken for the last one's still: the alarm that taking the Orphic Hammer
        // raises was held against Haarlep's fall, long past, and the save loaded, 2026-12-23.)
        if !self.state.in_combat() {
            self.story.fought_for = None;
        } else if let Some(name) = self.steam.spoilt() {
            // (As a player after an achievement goes back to before the fight: its own rules, the spider queen's eggs hatched, Gortash's grenades thrown.)
            log_info!(LOG, "\"{name}\" is spoilt in this fight: loading the last save for it");
            self.reload = true;
            return Ok(Some(Step::Acted("a fight is taken back for its achievement".into())));
        }
        if let Some(step) = crate::play::dialog::fate::thrown_again(self) {
            return Ok(Some(step));
        }
        // (In a fight, the objective the fight is fought for, though the story may still believe its talk pursued.)
        let fought = self.story.fought_for.filter(|_| self.state.in_combat()).and_then(|name| walkthrough::MAIN_LINE.iter().find(|o| o.name == name));
        let Some(o) = fought.filter(|o| !o.undo.is_empty()).or_else(|| self.story.current().filter(|o| !o.undo.is_empty() || !self.story.lead.lost_by(o).is_empty())) else {
            return Ok(None);
        };
        let own = if walkthrough::fought_out(self, o) { &[][..] } else { o.undo };
        // (What a lost roll set stands: see `dialog::fate`.)
        let undo: Vec<&'static str> = own.iter().chain(self.story.lead.lost_by(o)).copied().filter(|flag| !self.story.boost.fate.borne.contains(*flag)).collect();
        if undo.is_empty() {
            return Ok(None);
        }
        let mut wrong = undo.iter().copied().find(|flag| self.state.flags.contains(flag));
        if wrong.is_none() && self.undo_asked.is_none_or(|t| t.elapsed() >= UNDO_EVERY) {
            // (Set before the bot looked, or before the save was made: asked about now and then.)
            self.undo_asked = Some(Instant::now());
            for flag in undo {
                if self.bridge.flag(flag, super::story::NULL_GUID)? {
                    wrong = Some(flag);
                    break;
                }
            }
        }
        let Some(flag) = wrong else { return Ok(None) };
        if crate::play::dialog::fate::decided(self) {
            log_info!(LOG, "{flag} is set by a roll lost in {}: the dice stand, and no save is loaded for it", o.name);
            self.story.boost.fate.borne.insert(flag.to_string());
            return Ok(None);
        }
        let fresh = self.loaded_at.is_some_and(|t| t.elapsed() < UNDO_FRESH);
        if !fresh {
            self.undone_seen = self.state.flags.contains(flag);
        }
        // (What was seen to happen is not in the saves from before it: older ones are loaded. The save made as the Stone Lord's fight was won had the guardians
        // that killed him burning still: it brought back the same death, he was given up on for good, and the party went off to look into cellars, 2026-12-22.)
        let older = fresh && self.undone_seen && self.undone <= OLDER_SAVES;
        if fresh && !older || self.undone >= MAX_UNDO {
            log_info!(LOG, "{flag} is set, and no save at hand takes it back ({} loaded for it): {} is given up", self.undone, o.name);
            self.story.give_up(o.name);
            self.undone = 0;
            return Ok(None);
        }
        self.undone += 1;
        log_info!(LOG, "{flag} is set: {} went wrong: loading the last save (try {})", o.name, self.undone + 1);
        if older {
            self.bad_saves = i64::from(self.undone) - 1;
            log_info!(LOG, "the last save holds it too: {} skipped", self.bad_saves);
        }
        self.reload = true;
        Ok(Some(Step::Acted(format!("{}: taken back", o.name))))
    }

    /// Loads the save that stands at `step` of [`company::STEPS_BACK`] to have `name` back.
    fn load_for(&mut self, name: &'static str, step: usize) -> Step {
        let back = company::STEPS_BACK.get(step).or(company::STEPS_BACK.last()).copied().unwrap_or(0);
        log_warning!(LOG, "{name} is lost: loading a save to have them back ({back} skipped)");
        self.kept.lost = Some((name, step));
        self.kept.before = gate::newest_first().into_iter().find(|save| !self.laid_aside(*save));
        // (What went wrong and was given up a moment ago is tried again from the older save, the first times.)
        if step < TRIED_ANEW.0 {
            self.story.try_anew(TRIED_ANEW.1);
        }
        self.bad_saves = back;
        self.reload = true;
        Step::Acted("a death is taken back".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_the_game_gives_out_anew_is_laid_aside_no_more() {
        let mut aside = Aside { saves: [(true, 992), (true, 1117), (true, 1118), (true, 1199), (false, 260), (false, 300)].into(), ..Aside::default() };
        assert_eq!(aside.renumbered((1117, 264)), 3, "the next quicksave is 1118, the next autosave 265");
        assert_eq!(aside.saves, [(true, 992), (true, 1117), (false, 260)].into(), "those still in the folder stay laid aside");
        assert_eq!(aside.renumbered((1118, 265)), 0);
    }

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
    fn a_save_the_party_fell_on_at_once_is_laid_aside_for_good_with_those_passed_to_get_to_it() {
        let mut aside = Aside::default();
        let list = [(true, 294), (true, 293), (false, 84), (true, 292), (true, 291)];
        aside.pass(&list, 2);
        aside.loaded = Some((false, 84));
        assert_eq!(aside.condemn(), Some(((false, 84), 3)), "the save loaded, and the two before it in the list");
        assert!(aside.saves.contains(&(true, 294)) && aside.saves.contains(&(true, 293)) && aside.saves.contains(&(false, 84)));
        assert!(!aside.saves.contains(&(true, 292)), "the older ones are not bad for it");
        assert_eq!(aside.doomed, 1);
        assert_eq!(aside.condemn(), None, "no save is condemned twice, nor one not told");
    }

    #[test]
    fn a_death_is_out_of_a_fight_when_the_one_who_died_was_seen_alive_after_the_last_fight() {
        let (before, after) = (Instant::now(), Instant::now() + Duration::from_secs(5));
        assert!(died_out_of_battle(Some(after), Some(before)), "alive after the fight, dead now: nothing but the world killed them");
        assert!(died_out_of_battle(Some(before), None), "no fight at all since the game was loaded");
        assert!(!died_out_of_battle(Some(before), Some(after)), "last seen alive in the fight: it killed them");
        assert!(!died_out_of_battle(None, Some(before)), "never seen alive: a save loaded with them dead is no death seen");
    }

    #[test]
    fn the_more_saves_in_a_row_proved_bad_the_further_back_the_next_load_goes() {
        assert_eq!(DOOMED_SKIPS[0], 0, "the first bad one: just the next older save");
        assert!(DOOMED_SKIPS.windows(2).all(|w| w[0] < w[1]), "and each bad one in a row goes further");
    }

    #[test]
    fn a_save_laid_aside_is_not_gone_on_with_from_the_main_menu() {
        let saves = [(false, 360), (true, 1439), (true, 1431), (false, 359)];
        assert_eq!(past_the_aside(&saves, &[(false, 360), (true, 1439)].into()), Some((true, 1431)));
        assert_eq!(past_the_aside(&saves, &[(true, 1439)].into()), None, "the newest is good");
        assert_eq!(past_the_aside(&saves, &saves.into()), None, "none is good: the newest it is");
        assert_eq!(past_the_aside(&[], &saves.into()), None);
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
