//! The player: one step at a time, it reads what happened and what is on screen, and does one thing.
//!
//! A step reads the story's new events into [`state::GameState`], then the UI ([`crate::bridge::ui::Screen`]), and
//! picks by what it sees: the screens around the game ([`menus`]), a cutscene to skip, a dialog to answer
//! ([`dialog`]), a combat turn to play ([`combat`]), or the next thing the story needs ([`story`], from its
//! walkthrough).

pub mod alchemy;
pub(crate) mod cheat;
pub mod chores;
pub mod combat;
pub(crate) mod dead;
pub mod dialog;
pub mod memory;
pub mod menus;
use menus::shown::{up_long_enough, POPUPS, SHOWN};
pub mod hunger;
pub mod pack;
pub mod party;
mod rollback;
pub mod state;
pub(crate) mod steam;
pub mod story;
pub mod talkers;
pub mod trade;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::bridge::ui::Screen;
use crate::bridge::{Bridge, BridgeError};
use crate::logging::Logger;
use crate::{log_debug, log_info, log_warning};

use combat::defeat::FALL_COUNTED;
use menus::Act;
use state::GameState;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.play");

/// What a step did.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// it did something
    Acted(String),
    /// it waited (loading, a cutscene, an animation)
    Waited(String),
    /// the credits rolled: the playthrough is complete
    Finished,
}

/// The most saves back the bot goes (beyond, it plays on from where it is).
const MAX_FALLS: i64 = 5;
/// How many times a fight won without the one it was fought for is fought again before the win is kept.
const KEPT_TRIES: i64 = 3;
/// How soon after a save was loaded for the party's dead the dead found out of reach again show that save to hold them dead too.
const DEAD_AGAIN: Duration = Duration::from_secs(240);
/// Of how many of the latest saves what the party had spent at each is kept.
const SAVES_KEPT: usize = 40;
/// How long the map is given to close by itself once nothing of the bot's is under way on it.
const MAP_CLOSES: Duration = Duration::from_millis(1500);
/// How long a scene plays before it is skipped (it takes no key as it begins).
const SCENE_SHOWS: Duration = Duration::from_secs(1);
/// How long after a save is asked for the game has it written, if it lives on.
const SAVE_LANDS: Duration = Duration::from_secs(20);
/// How many times the party may fall from the newest save before an older one is loaded.
const SAME_SAVE_FALLS: i64 = 2;

/// How long a dialog the events tell of may stay off the screen before it counts as over.
const STALE_DIALOG: Duration = Duration::from_secs(15);
/// A dialog not on screen for this long may be shown to another party member (`Player::shown_elsewhere` asks the game who speaks: a second and a half of it was standing).
const DIALOG_ELSEWHERE: Duration = Duration::from_millis(700);
/// How often the party is asked who of it is in a conversation.
const DIALOG_SEEK_EVERY: Duration = Duration::from_secs(3);
/// How long the quickload key is given to start loading before the save is loaded by the menus instead.
const QUICKLOAD_TIME: Duration = Duration::from_secs(4);
/// How long after a quickload that did not start the key is not tried again.
const QUICKLOAD_AGAIN: Duration = Duration::from_secs(60);
/// How long the same act on a screen is not repeated (the screen may be changing).
const SAME_ACT: Duration = Duration::from_millis(1200);
/// How often the game is asked whether one of the party's own has turned on it.
const AMONG_OURSELVES_EVERY: Duration = Duration::from_secs(3);
/// How often the party is looked at for a debuff that lasts for good.
const LASTING_EVERY: Duration = Duration::from_secs(15);
/// How long the bot may do nothing but wait before it tries to unstick the game.
const IDLE: Duration = Duration::from_secs(90);

/// The HUD widgets that are up while the game is being played.
const HUD: [&str; 3] = ["HotBar", "PlayerPortraits", "Minimap"];

/// The player.
pub struct Player {
    /// the bridge to the game
    pub bridge: Bridge,
    /// what the bot knows of the game
    pub state: GameState,
    /// since when the screen has shown neither the HUD nor a menu (a cutscene or a loading screen)
    no_hud_since: Option<Instant>,
    /// when Escape was last pressed to skip a cutscene
    last_skip: Option<Instant>,
    /// the story's progress (the walkthrough)
    pub story: story::Story,
    /// the combat player
    pub combat: combat::Combat,
    /// the camera, kept on whoever of the party walks
    pub(crate) camera: crate::bridge::camera::Camera,
    /// the last screen act done, and when (the same click is not repeated while the screen catches up)
    last_act: Option<(Act, Instant)>,
    /// chores done once (the tutorials turned off)
    pub chores: chores::Chores,
    /// where the bot keeps what it writes down (its memory, the screens it could not work)
    pub state_dir: Option<std::path::PathBuf>,
    /// what the walking remembers (the chasms)
    pub travel: story::travel::Travel,
    /// what the trading remembers (the trade under way)
    pub trade: trade::Trade,
    /// what the alchemy has under way
    pub alchemy: alchemy::Alchemy,
    /// the game's Steam achievements had already
    pub(crate) steam: steam::Achievements,
    /// the side branches played for the achievements the run missed
    pub(crate) branches: story::walkthrough::branches::Branches,
    /// the presses for the pause menu, to load a save
    pause_presses: menus::Presses,
    /// the night's supplies picked by hand (see [`menus::larder`])
    pub(crate) larder: menus::larder::Larder,
    /// whether the game is to be started again (it takes no keys), for the supervisor
    pub restart_game: bool,
    /// what the bot knows of the packs (who is laden, the camp's chest)
    pub pack: pack::Pack,
    /// the cheat, where the campaign is played with it
    pub(crate) cheat: cheat::Cheats,
    /// whether the campaign is played for its quests, no land walked over for its own sake
    pub(crate) questing: story::walkthrough::questing::Questing,
    /// how often the party fell since the story last moved on (each fall loads an older save)
    pub falls: i64,
    /// when the bot last did something the game asks it to confirm (a journey to another region, a rest): a yes-or-no
    /// question coming soon after is answered yes, any other no
    pub asked: Option<Instant>,
    /// whether a fight was running at the last step (a fight won is saved)
    fighting: bool,
    /// where the host stood, and at what level, as the fight running began
    fight_began: Option<([f64; 3], i64)>,
    /// when the fight running began
    fighting_since: Option<Instant>,
    /// how many stories (games loaded) the state had seen at the last step
    stories_seen: i64,
    /// whether the bot has looked at the game's stories yet (what runs at its first look was not loaded by it)
    looked: bool,
    /// whether a save is to be loaded (companions fell for good in a fight won without the gold to raise them)
    reload: bool,
    /// since when the host has been out of the fight the state believes in
    no_fight_since: Option<Instant>,
    /// whether a new playthrough is wanted: the game is left for the main menu, and New Game started there
    pub new_game: bool,
    /// the character asked for the next playthrough's creation
    pub(crate) character: menus::creation::Character,
    /// the campaign played
    pub(crate) campaign: crate::campaigns::Now,
    /// how many times faster than normal the game runs now
    pub speed: f64,
    /// when the game's speed last changed (a run at the quicker clock read at the slower one looks like a leap)
    pub speed_changed: Option<Instant>,
    /// whether a cutscene or a conversation plays (the host runs the game at a pace of its own through those)
    pub cutscene: bool,
    /// whether the screen is black (a passage's fade, a loading screen): nobody walks, and the game may go as fast as it can
    pub black: bool,
    /// whether the story is at something that needs the game at its own pace (a walk past watchers)
    pub careful: bool,
    /// since when the bot has done nothing but wait
    waiting_since: Option<Instant>,
    /// since when the events tell of a dialog that the screen does not show
    dialog_unshown: Option<Instant>,
    /// the windows on show ([`SHOWN`]) that are up now, and since when
    windows: std::collections::HashMap<&'static str, Instant>,
    /// when the party was last asked who of it is in a conversation
    dialog_sought: Option<Instant>,
    /// when a game was last loaded
    loaded_at: Option<Instant>,
    /// how many times a save was loaded to take back the objective pursued now
    undone: u32,
    /// whether what the last of them were loaded for was seen to happen (else it was found so, from who knows when)
    undone_seen: bool,
    /// how often Ansur's fight was fought anew for his fall out of the air, and since when he lies fallen on the ground instead
    landings: (u32, Option<Instant>),
    /// the host's passages from one part of a level to another
    pub(crate) arrival: story::travel::ride::Arrival,
    /// when the flags that tell an objective went wrong were last asked about
    undo_asked: Option<Instant>,
    /// when a key was last pressed to unstick the game, and how many so far
    last_nudge: Option<Instant>,
    /// how many keys were pressed to unstick the game
    nudges: u32,
    /// where what the bot keeps across runs is kept, and what was last kept
    memory: Option<(std::path::PathBuf, memory::Memory)>,
    /// when the party last fell
    last_fall: Option<Instant>,
    /// whether the fallen are kept (a fight won at last after falls: no older save is loaded for them)
    keep_fallen: bool,
    /// how many of the newest saves are no place to go on from (party members dead in them, no gold to raise them):
    /// a load skips them
    pub bad_saves: i64,
    /// the save a load picks by its kind (a quicksave or not) and number, whatever stands before it (see `party::load_numbered`)
    exact_save: Option<(bool, u64)>,
    /// whether a game was loaded and not looked at yet (party members dead right after a load: the save is bad)
    just_loaded: bool,
    /// when the quickload key was last pressed
    quickload: Option<Instant>,
    /// what the party had spent when the game was last saved (a save loaded takes the party back to it)
    saved_ledger: combat::budget::Ledger,
    /// the same of the saves before it, the newest last (an older save loaded takes the party back to its own)
    saved_history: Vec<combat::budget::Ledger>,
    /// when the game was last saved by the bot, and the saves before it (seconds of the calendar, 0 where not known)
    saved_epochs: (u64, Vec<u64>),
    /// the quicksave and autosave numbers below which saves are of a timeline gone back from
    save_floor: (u64, u64),
    /// the quicksaves never loaded, first to last (see `menus::Context::skip`)
    skipped_saves: (u64, u64),
    /// the saves of a timeline gone back from, never loaded either
    aside: rollback::Aside,
    /// what the party had spent at the save before the last, and when the last was asked for: kept until the game
    /// is seen to live on past the save (a game that dies as it saves comes back at the save before)
    saved_before: Option<(Instant, combat::budget::Ledger)>,
    /// when the game was last saved (the game hears no key for a moment while it saves)
    pub saved_at: Option<Instant>,
    /// since when a save refused for harm about, or somebody astray, is owed (see [`Player::save`])
    pub(crate) save_owed: Option<Instant>,
    /// whether the save last loaded opened in the middle of a fight
    loaded_into_fight: bool,
    /// those the objective wants kept alive, as the fight found them
    guarded: combat::defeat::Guarded,
    /// when the game was last asked whether one of the party's own has turned on it
    among_ourselves: Option<Instant>,
    /// who of the party's own the game has called an enemy ever since, and since when (a Mind Master's mastery lasts two turns: it is waited out)
    turned_since: Option<(&'static str, Instant)>,
    /// when the party was last looked at for a debuff that lasts for good
    lasting_checked: Option<Instant>,
    /// when the party was last looked at for being in a prison, and how many saves in a row were loaded to have it out
    jail: (Option<Instant>, i64),
    /// what is known of a silence that outlasted its spell
    mute: rollback::Mute,
    /// who of those who may join the camp is alive, and who is being had back
    kept: story::company::Kept,
    /// how many saves were loaded in a row for such a debuff
    lasting_loads: i64,
    /// how many saves were loaded in a row to get out of a trap (ground nothing leads out of)
    trapped_loads: i64,
    /// how many times each objective trapped the party (a save loaded each time)
    trap_counts: BTreeMap<&'static str, u32>,
}

impl Player {
    /// A player using `bridge`, remembering its chores in `state_dir`.
    pub fn new(bridge: Bridge, state_dir: Option<std::path::PathBuf>) -> Self {
        let memory = state_dir.as_deref().map(|d| {
            let path = memory::Memory::path(d);
            let kept = memory::Memory::open(&path);
            (path, kept)
        });
        let mut player = Player {
            bridge,
            state: GameState::default(),
            no_hud_since: None,
            last_skip: None,
            story: story::Story::default(),
            combat: combat::Combat::default(),
            camera: Default::default(),
            last_act: None,
            state_dir: state_dir.clone(),
            chores: chores::Chores::new(state_dir),
            travel: story::travel::Travel::default(),
            trade: trade::Trade::default(),
            alchemy: alchemy::Alchemy::default(),
            steam: steam::Achievements::default(),
            branches: Default::default(),
            pause_presses: menus::Presses::default(),
            larder: menus::larder::Larder::default(),
            restart_game: false,
            pack: pack::Pack::default(),
            cheat: Default::default(),
            questing: Default::default(),
            falls: 0,
            last_fall: None,
            asked: None,
            fighting: false,
            fight_began: None,
            fighting_since: None,
            stories_seen: 0,
            looked: false,
            reload: false,
            no_fight_since: None,
            new_game: false,
            campaign: Default::default(),
            character: menus::creation::Character::default(),
            speed: 1.0,
            speed_changed: None,
            cutscene: false,
            black: false,
            careful: false,
            waiting_since: None,
            dialog_unshown: None,
            windows: std::collections::HashMap::new(),
            dialog_sought: None,
            loaded_at: None,
            undone: 0,
            undone_seen: false,
            landings: (0, None),
            undo_asked: None,
            arrival: story::travel::ride::Arrival::default(),
            last_nudge: None,
            nudges: 0,
            memory: None,
            keep_fallen: false,
            bad_saves: 0,
            exact_save: None,
            just_loaded: false,
            quickload: None,
            saved_ledger: combat::budget::Ledger::default(),
            saved_history: Vec::new(),
            saved_epochs: (0, Vec::new()),
            save_floor: (0, 0),
            skipped_saves: (0, 0),
            aside: rollback::Aside::default(),
            saved_before: None,
            saved_at: None,
            save_owed: None,
            loaded_into_fight: false,
            guarded: combat::defeat::Guarded::default(),
            among_ourselves: None,
            turned_since: None,
            lasting_checked: None,
            jail: (None, 0),
            mute: rollback::Mute::default(),
            kept: story::company::Kept::default(),
            lasting_loads: 0,
            trapped_loads: 0,
            trap_counts: BTreeMap::new(),
        };
        if let Some((_, kept)) = &memory {
            player.take_up(kept);
        }
        player.memory = memory;
        player
    }

    /// Checks the events' word on fighting against the engine's (the bridge keeps the last events only: a bot started
    /// long after a fight began never saw it begin, and one may miss its end): the host in a fight the state does not
    /// know is put in it, and a fight the host is no longer in is over.
    fn check_fight(&mut self) -> Result<(), BridgeError> {
        let Some(host) = self.story.host().map(str::to_string) else { return Ok(()) };
        // (Anybody of the party: a host that is down is in no fight by the engine's word, while the others fight on.)
        let fighters = match self.fighters(&host) {
            Ok(f) => f,
            // The story is paused (a game over, a loading screen): nothing to check against now.
            Err(e) if e.busy() || matches!(e, BridgeError::Unavailable(_)) => return Ok(()),
            Err(e) => return Err(e),
        };
        let fighting = !fighters.is_empty();
        let host = fighters.first().cloned().unwrap_or(host);
        if fighting && !self.state.in_combat() {
            if let Some(c) = self.bridge.query("CombatGetGuidFor", &[json!(host), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(|v| v.as_str()).map(str::to_string)) {
                log_info!(LOG, "the party is in a fight the events did not tell of ({c})");
                self.state.combats.insert(crate::bridge::osi::guid(&c).to_string());
            }
        } else if !fighting && self.state.in_combat() && self.no_fight_since.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(5) {
            log_info!(LOG, "nobody of the party is in a fight: the fight is over");
            self.state.combats.clear();
            self.state.turns.clear();
        }
        if fighting || !self.state.in_combat() {
            self.no_fight_since = None;
        }
        Ok(())
    }

    /// The party members in a fight now (the host first, when it is in it), asked of the game in one go.
    fn fighters(&self, host: &str) -> Result<Vec<String>, BridgeError> {
        let members: Vec<String> = std::iter::once(host.to_string()).chain(self.story.companions()).collect();
        let mut asks = Vec::new();
        for m in &members {
            asks.push(json!({ "query": "IsInCombat", "args": [m, null] }));
            asks.push(json!({ "query": "IsPartyMember", "args": [m, 0, null] }));
        }
        let answers = self.bridge.batch(&asks)?;
        if answers.len() < asks.len() {
            return Err(BridgeError::Unavailable("the story did not answer".into()));
        }
        let yes = |k: usize, at: usize| {
            answers.get(k).filter(|a| a.get("ok").and_then(serde_json::Value::as_bool) == Some(true)).and_then(|a| a.pointer(&format!("/args/{at}"))).and_then(serde_json::Value::as_i64) == Some(1)
        };
        Ok(members.iter().enumerate().filter(|(i, _)| yes(2 * i, 1) && (*i == 0 || yes(2 * i + 1, 2))).map(|(_, m)| m.clone()).collect())
    }

    /// Keeps the camera on the host (not while a turn is being ended: that goes by who is selected, nor in a conversation, which may be a companion's to answer).
    fn watch_with_camera(&mut self) -> Result<(), BridgeError> {
        if self.state.level.is_none() || self.state.in_dialog() || self.combat.ending_turn() {
            return Ok(());
        }
        let Some(host) = self.story.pocket.led(self.story.host()).map(str::to_string) else { return Ok(()) };
        let fight = self.state.in_combat();
        self.camera.follow(&self.bridge, &host, fight)
    }

    /// Whether the game is being played: a level loaded and its HUD up, no scene or conversation (what the frame rate is measured by).
    pub(crate) fn playing(&self) -> bool {
        self.state.level.is_some() && !self.cutscene && !self.state.in_dialog() && self.no_hud_since.is_none()
    }

    /// The save asked for last was given its time to be written: a game started again from now on comes back at it.
    pub fn save_written(&mut self) {
        self.saved_before = None;
    }

    /// Saves the game (quicksave): the newest save is a good one again.
    pub fn save(&mut self) -> Result<(), BridgeError> {
        if let Some(host) = self.story.host().map(str::to_string) {
            if !self.fighters(&host)?.is_empty() || self.state.rest_cut.is_some() || chores::just_asked(&self.chores) {
                // (No save in the middle of a fight, nor of a night called off: it would be no place to go on from. Nor twice in a moment.)
                return Ok(());
            }
            // (Nor with one dead, mid-trial, mid-talk, with a lasting debuff on somebody, alight, in ground that hurts or parted from the party by a door: the save is gone back to.)
            if party::lasting_debuff(self, &host)?.is_some() || story::travel::harm::in_harm(self)? || !story::travel::strays(self, &host, 80.0, true)?.is_empty() {
                // (Owed: Grym's fight was won with the lava still running, and the win stood in no save for four minutes, 2026-12-22.)
                log_info!(LOG, "no save here (harm about, a lasting ill or somebody astray): it is made once that is over");
                self.save_owed = Some(Instant::now());
                return Ok(());
            }
            let mut carried = self.story.current().is_some_and(|o| o.unsaved);
            // (Nor with somebody won over by a spell that wears off: they are an enemy again in a moment.)
            for &who in self.story.current().map_or(&[][..], |o| o.won_over) {
                carried |= self.bridge.has_status(who, "DOMINATE_PERSON")?;
            }
            let mut dead = self.bridge.is("IsDead", &host)?;
            for c in self.story.companions() {
                dead = dead || (self.bridge.in_party(&c)? && self.bridge.is("IsDead", &c)?);
            }
            let wrong = self.gone_wrong(&host)?;
            if carried || dead || wrong.is_some() {
                log_debug!(LOG, "no save now (in the middle of an objective: {carried}; one of the party dead: {dead}; the objective gone wrong: {wrong:?})");
                return Ok(());
            }
        }
        self.lay_aside();
        (self.bad_saves, self.lasting_loads, self.trapped_loads, self.jail.1) = (0, 0, 0, 0);
        self.story.loot.saved();
        self.story.talkers.saved();
        (self.saved_at, self.save_owed) = (Some(Instant::now()), None);
        chores::keep_a_save(&mut self.chores);
        self.saved_history.push(self.saved_ledger.clone());
        self.saved_history.drain(..self.saved_history.len().saturating_sub(SAVES_KEPT));
        self.saved_epochs.1.push(self.saved_epochs.0);
        self.saved_epochs.1.drain(..self.saved_epochs.1.len().saturating_sub(SAVES_KEPT));
        self.saved_epochs.0 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        self.saved_before = Some((Instant::now(), std::mem::replace(&mut self.saved_ledger, self.combat.ledger.clone())));
        combat::budget::save_unmarked(&self.bridge)
    }

    /// Asks the game which level it plays when the events do not say (a level started longer ago than the bridge keeps
    /// events, before the bot was started): the waypoints of a region and what is kept by level go by it.
    fn know_the_level(&mut self) {
        if self.state.level.is_some() {
            return;
        }
        if let Some(host) = self.bridge.host_character().ok().flatten() {
            self.state.level = self.bridge.region(&host).ok().flatten().filter(|l| !l.is_empty());
        }
    }

    /// Reads the story's new events.
    pub fn read_events(&mut self) -> Result<(), BridgeError> {
        loop {
            let page = self.bridge.events(self.state.cursor)?;
            if page.last < self.state.cursor {
                // the game restarted: its events start again from 1
                let made = std::mem::take(&mut self.state.made);
                self.state = GameState { made, ..GameState::default() };
                continue;
            }
            let n = page.events.len();
            if self.state.cursor > 0 && page.events.first().is_some_and(|e| e.seq > self.state.cursor + 1) {
                // The bridge keeps only its newest events, and a level's start sends more than it keeps: what was
                // under way by events that come in pairs (a dialog started, to be ended) may have ended unheard.
                log_warning!(LOG, "{} story events were lost (the game sent more than the bridge keeps): the dialogs believed running are forgotten", page.events[0].seq - self.state.cursor - 1);
                self.state.dialogs.clear();
            }
            let read = self.state.cursor;
            for e in page.events.iter().filter(|e| e.seq > read && e.name == "EnteredChasm") {
                let faller = e.s(0);
                let ours = self.story.companions().iter().any(|c| crate::bridge::osi::same(c, faller)) || self.story.host().is_some_and(|h| crate::bridge::osi::same(h, faller));
                if ours {
                    self.fell_into_a_chasm(faller, e.s(1), [e.f(3), e.f(4), e.f(5)], read > 0 && state::fresh(e.ms));
                }
            }
            if story::chart::jumping(self) {
                // (What the game says about the host while it jumps: why a jump is cut short is read off these.)
                let host = self.story.host().map(str::to_string);
                for e in page.events.iter().filter(|e| e.seq > self.state.cursor && host.as_deref().is_some_and(|h| e.args.iter().any(|a| a.as_str().is_some_and(|a| crate::bridge::osi::same(a, h)))))
                {
                    log_debug!(LOG, "while jumping: event {} {} {:?}", e.seq, e.name, e.args);
                }
            }
            self.steam.hear(&self.state, &page.events);
            self.state.apply_all(&page.events);
            if n < 5000 {
                self.know_the_level();
                return Ok(());
            }
        }
    }

    /// Does one thing.
    pub fn step(&mut self) -> Result<Step, BridgeError> {
        let step = self.decide()?;
        self.watch(&step)?;
        Ok(step)
    }

    /// Notes whether the bot is getting anywhere: after [`IDLE`] of nothing but waiting, the screen is logged and the
    /// keys that close what may hold the game up are tried (Space, then Escape), one every few seconds.
    fn watch(&mut self, step: &Step) -> Result<(), BridgeError> {
        if !matches!(step, Step::Waited(_)) || self.state.in_combat() {
            // A fight waits on the enemies' turns: its own stall handling sees to it.
            self.waiting_since = None;
            return Ok(());
        }
        let since = *self.waiting_since.get_or_insert_with(Instant::now);
        if since.elapsed() < IDLE || self.last_nudge.is_some_and(|t| t.elapsed() < Duration::from_secs(8)) {
            return Ok(());
        }
        let key = if self.nudges.is_multiple_of(2) { "space" } else { "escape" };
        self.nudges += 1;
        self.last_nudge = Some(Instant::now());
        let widgets = Screen::new(self.bridge.ui()?).widgets().join(", ");
        log_warning!(LOG, "nothing but waiting for {} s ({step:?}; on screen: {widgets}): pressing {key}", since.elapsed().as_secs());
        self.bridge.input(&json!([{ "key": key }]))?;
        Ok(())
    }

    /// Notes which of the windows on show ([`SHOWN`]) are up, and since when.
    fn note_windows(&mut self, screen: &Screen) {
        self.windows.retain(|name, _| screen.has_widget(name));
        for name in SHOWN {
            if screen.has_widget(name) {
                self.windows.entry(name).or_insert_with(Instant::now);
            }
        }
    }

    /// Whether the window `name` has been up long enough to be seen ([`menus::shown::SHOW_FOR`]); a window that is not up is none to
    /// wait for.
    pub(crate) fn seen(&self, name: &str) -> bool {
        up_long_enough(&self.windows, name)
    }

    /// Decides and does one thing.
    fn decide(&mut self) -> Result<Step, BridgeError> {
        self.bridge.new_step();
        self.read_events()?;
        combat::budget::keep_books(self);
        self.remember();
        // (A story that is paused, loading or over answers nothing: whoever asks next finds that out for itself.)
        // (Nor under a film or a loading screen, where the last look found no HUD: each question waited four seconds for an answer
        // that never came, and the film played on, unskipped, meanwhile.)
        if self.no_hud_since.is_none() {
            // (Nothing answers in the main menu a branch's credits led back to: every step ended here, before the menu on the screen was
            // looked at, until the bot was started anew, 2026-12-22.)
            match party::foresee(self) {
                Err(e) => log_debug!(LOG, "nothing asked ahead: {e}"),
                Ok(_) => {
                    self.check_fight()?;
                    combat::blasts::call_off(self)?;
                }
            }
        }
        let screen = Screen::new(self.bridge.ui()?);
        // (Not where a new playthrough is asked for or made: the last one's credits, still among the bridge's events, ended the next
        // one again at once, its creation screen and the question over it left standing, 2026-12-17.)
        // (Nor where a save is still to be loaded: started anew after a branch's credits, before the run was loaded back, the bot took them for
        // the run's own, wrote the playthrough down as complete and the branch's last save as the place to go back to, 2026-12-22.)
        if self.state.credits && (self.new_game || self.reload || screen.has_widget("CharacterCreation")) {
            self.state.credits = false;
        }
        if self.state.credits {
            return Ok(Step::Finished);
        }
        self.note_windows(&screen);
        if let Some(step) = cheat::honour::step(self, &screen) {
            return Ok(step);
        }
        // A conversation (played as a scene), the window for a gift it asks for, or a film: the story's own pace.
        self.black = false;
        self.cutscene = screen.has_widget("Dialogue") || screen.has_widget("Donate") || self.state.movie;
        // (A check's dice are the conversation's too: while they roll the screen shows them, and no line.)
        // (And the window for a gift is: with control handed to and fro behind it, it listed the things of whoever was selected, 2026-12-23.)
        if ["Dialogue", "ActiveRoll", "Donate"].iter().any(|w| screen.has_widget(w)) || !self.state.in_dialog() {
            self.dialog_unshown = None;
        } else if let Some(step) = self.shown_elsewhere()? {
            return Ok(step);
        } else if self.dialog_unshown.get_or_insert_with(Instant::now).elapsed() > STALE_DIALOG {
            // A dialog the events tell of and the screen has not shown for long is over, or a remark: not waited for.
            log_info!(LOG, "no dialog on screen for {} s: the {} believed running are over", STALE_DIALOG.as_secs(), self.state.dialogs.len());
            self.state.dialogs.clear();
            self.dialog_unshown = None;
        }
        if self.state.in_dialog() || screen.has_widget("Dialogue") {
            self.story.dialog_seen = Some(Instant::now());
        }
        if let Some(step) = chores::step(self, &screen)? {
            return Ok(step);
        }
        if menus::game_over(&screen) && self.last_fall.is_none_or(|t| t.elapsed() > FALL_COUNTED) {
            self.note_fall();
        }
        if let Some(step) = self.give_up_a_lost_fight()? {
            return Ok(step);
        }
        if self.new_game && (screen.has_widget("DMSettings") || screen.has_widget("CharacterCreation")) {
            self.begin_anew();
        }
        self.never_continue_one_aside(&screen);
        let context = menus::Context {
            saves_back: self.bad_saves,
            exact: self.exact_save,
            floor: self.save_floor,
            skip: self.skipped_saves,
            aside: if screen.has_widget("LoadGame") { self.aside.saves.iter().copied().collect() } else { Vec::new() },
            confirm: self.asked.is_some_and(|t| t.elapsed() < Duration::from_secs(30) && (self.reload || !self.overtaken_by_a_fight(t))),
            new_game: self.new_game,
            difficulty: self.campaign.difficulty,
            reload: self.reload,
            just_did: self.last_act.as_ref().filter(|(_, t)| t.elapsed() < Duration::from_secs(10)).map(|(a, _)| a.why()),
            larder_short: self.trade.larder_short(),
            sparing: self.story.upkeep.sparing,
            hiring: story::upkeep::hire::hiring(self),
        };
        if menus::game_over(&screen) && !screen.has_widget("LoadGame") {
            // The party fell: on from the last quicksave, by its key where that works on this screen.
            if let Some(step) = self.quickload()? {
                return Ok(step);
            }
        }
        if self.reload && screen.has_widget("Dialogue") {
            // A save is to be loaded out of a conversation that must not go on (every answer left sets the party's
            // own against each other): by the quicksave's key, which the game takes in a conversation too.
            if let Some(step) = self.quickload()? {
                return Ok(step);
            }
        }
        if let Some(step) = hunger::feed(self, &screen)? {
            return Ok(step);
        }
        if let Some(step) = story::loot::window(self, &screen)? {
            return Ok(step);
        }
        if let Some(step) = story::loot::reward(self, &screen)? {
            return Ok(step);
        }
        if let Some(step) = chores::panels(self, &screen)? {
            return Ok(step);
        }
        if let Some(step) = story::gear::panel(self, &screen)? {
            return Ok(step);
        }
        if let Some(step) = story::levels::step(self, &screen)? {
            return Ok(step);
        }
        // (Another character than the game's default was asked for: picked on the creation screen first.)
        if let Some(act) = Some(&self.character).filter(|c| !c.is_default()).and_then(|c| menus::creation::step(&screen, c)) {
            self.no_hud_since = None;
            return self.perform(act);
        }
        if let Some(act) = self.find_campaign(&screen) {
            return self.perform(act);
        }
        if let Some(step) = menus::larder::step(self, &screen)? {
            return Ok(step);
        }
        if let Some(act) = menus::decide(&screen, &context) {
            // (A pop-up to answer or close is on show first: the party's fall, the game's own business, is not.)
            if let Some(name) = POPUPS.iter().find(|name| screen.has_widget(name) && !self.seen(name)).filter(|_| !menus::game_over(&screen)) {
                return Ok(Step::Waited(format!("the {name} is on show")));
            }
            self.no_hud_since = None;
            // (What the game asks is written down once, as it is answered: a question whose text nobody has read is one
            // the bot answers blind.)
            let repeated = self.last_act.as_ref().is_some_and(|(a, t)| *a == act && t.elapsed() < SAME_ACT);
            if let (false, Some(w)) = (repeated, screen.widget("Dialog_box")) {
                log_info!(LOG, "the game asks: {:?}", w.texts());
            }
            if act.why() == menus::LOADING {
                self.note_pick(&screen);
            }
            return self.perform(act);
        }
        if let Some(step) = dialog::roll(self, &screen)? {
            self.no_hud_since = None;
            return Ok(step);
        }
        if screen.has_widget("Dialogue") {
            self.no_hud_since = None;
            return dialog::step(self, &screen);
        }
        if let Some(step) = story::waypoint::step(self, &screen)? {
            // A fast travel under way (the map open: no HUD, and no cutscene to skip).
            return Ok(step);
        }
        if let Some(step) = trade::step(self, &screen)? {
            // A trade under way (its window up: no HUD either).
            return Ok(step);
        }
        story::travel::ride::drop_old_orders(self)?;
        let hud = HUD.iter().any(|w| screen.has_widget(w)) && !menus::faded(&screen);
        if !hud {
            return self.no_hud(&screen);
        }
        self.no_hud_since = None;
        self.watch_with_camera()?;
        if self.new_game {
            // The pause menu leads to the main menu, where the new playthrough starts.
            return self.perform(Act::Key { key: "escape", why: "opening the pause menu (a new playthrough)" });
        }
        let first_look = !std::mem::replace(&mut self.looked, true);
        if self.state.stories != self.stories_seen {
            // A game loaded: whatever fight ran is gone with it. (Not the first story the bot sees: it may be the one restarted.)
            let load = !first_look && (self.stories_seen != 0 || self.state.stories == 1);
            if let Some((_, before)) = self.saved_before.take().filter(|_| self.state.stories < self.stories_seen) {
                // The game started afresh moments after a save was asked for: it died saving, and comes back at
                // the save before.
                log_info!(LOG, "the game died as it saved: the party has what it had at the save before");
                self.saved_ledger = before;
            }
            self.stories_seen = self.state.stories;
            combat::odds::tale::told(self, true);
            self.save_owed = None;
            self.fighting = false;
            // (A load asked for before the bot's first look (from the command line) is still to be made.)
            self.reload &= first_look || self.older_next();
            if load && !self.reload && self.exact_save.take().is_some() {
                self.lay_passed();
            }
            self.keep_fallen = false;
            self.just_loaded = true;
            self.loaded_at = Some(Instant::now());
            self.arrival.landed();
            // (A save that opens in the middle of a fight: noted, for a fall from it.)
            self.loaded_into_fight = load && self.state.in_combat();
            (self.quickload, self.kept.before) = (None, None);
            // (An older save holds what the party had then: given the newest save's, three casters rested whole in it were
            // taken to have no spell left, and each retry of a lost fight went the worse for it.)
            let (saved, held) = self.books_of_the_loaded();
            if load && self.combat.ledger != held {
                // What was spent since the save is unspent again: the party is as the save holds it.
                log_info!(LOG, "a save was loaded: the party has what it had when the game was saved");
                self.combat.ledger = held;
            }
            self.story.loaded();
            self.story.boost.loaded(self.state.lost_roll);
            // (What was used once since that save was made is not used in it: its marks are taken back, the use made again.)
            if load {
                self.story.rewind_once_used(saved);
                self.steam.earned.rewind(saved);
                self.story.explore.visits.rewind(saved);
                self.story.loot.finds.rewind(saved);
                let unread = self.story.loot.books.rewind(saved);
                if unread > 0 {
                    log_info!(LOG, "{unread} books read since that save was made are unread in it: to be read again");
                }
            }
            // (What the loaded save holds is looked at afresh: nobody left it since the last look.)
            if load {
                self.kept.team.clear();
                self.kept.leaving = None;
            }
            self.trade.loaded();
            self.travel.loaded();
            self.cheat.loaded();
        } else if self.saved_before.as_ref().is_some_and(|(at, _)| at.elapsed() > SAVE_LANDS) {
            self.saved_before = None;
        }
        if !self.reload && !self.keep_fallen && !self.state.in_combat() && self.last_fall.is_none_or(|t| t.elapsed() > Duration::from_secs(20)) {
            if let Some(host) = self.story.host().map(str::to_string) {
                if story::upkeep::unraisable(self, &host)? {
                    // (Never given up after so many falls: the host lay dead in the burning yard for ten minutes, the bot standing by, 2026-12-18.)
                    // Party members dead and no gold to raise them is no place to go on from: the last save before (a
                    // save that was loaded so is itself bad: the one before it).
                    // (Nor is the newest any better where the dead lay dead in it a moment ago: the night's own save was loaded five
                    // times over, each load a while old by the time the dead were found out of reach again, 2026-12-18.)
                    if self.just_loaded || self.last_fall.is_some_and(|t| t.elapsed() < DEAD_AGAIN) {
                        self.doom_loaded();
                    }
                    log_info!(LOG, "party members lie dead for good: loading a save ({} skipped)", self.bad_saves);
                    // Whoever the party just fought cost it a member: too strong for it, as if the whole party fell.
                    self.story.hunt.fell();
                    for foe in std::mem::take(&mut self.combat.foes) {
                        self.story.hunt.too_strong.insert(foe);
                    }
                    self.falls += 1;
                    self.last_fall = Some(Instant::now());
                    self.reload = true;
                }
            }
        }
        if !self.state.in_combat() {
            self.just_loaded = false;
        }
        if self.reload {
            return self.load_a_save(&screen);
        }
        self.pause_presses = menus::Presses::default();
        if self.fighting && !self.state.in_combat() {
            self.fighting = false;
            // (Nor is it time the objective pursued has taken: it is not given up for its fights.)
            if let Some(since) = self.fighting_since.take() {
                self.story.excuse(since.elapsed());
            }
            // What the fallen carried is the party's to take (a fight lost is loaded away, and its bodies with it).
            let foes = std::mem::take(&mut self.combat.foes);
            self.story.loot.fallen(foes);
            combat::odds::tale::told(self, false);
            self.combat.fight_over();
            combat::budget::rest_once_drained(self)?;
            // (The time the fight took was no walking. Nor is the walk from before it gone on with: sent on by it, the host left the fallen behind, and came back up a ladder for them.)
            self.travel.forget_ways();
            self.travel.walk = None;
            // (Nor are the ladders climbed in it counted against the errands after it: Minsc was not to be reached up the one fought over.)
            self.travel.chart.forget_climbs();
            let host = self.story.host().map(str::to_string);
            if let Some(host) = host {
                story::travel::harm::outlived(self)?;
                let alive = self.bridge.hitpoints(&host)?.is_some_and(|hp| hp > 0);
                let unraisable = story::upkeep::unraisable(self, &host)?;
                let downed = self.downed()?;
                if self.falls < KEPT_TRIES && self.kept_fell()? {
                    log_info!(LOG, "the fight is over, but the one it was fought for lies dead: fighting it again from the last save");
                    self.falls += 1;
                    self.last_fall = Some(Instant::now());
                    self.reload = true;
                } else if unraisable && (!alive || self.falls == 0) {
                    // Lost (the host fell), or won with companions dead for good: fought again from the last save
                    // before it (once; won again so, the win is kept).
                    log_info!(LOG, "the fight is over, but party members fell for good: fighting it again from the last save");
                    self.falls += 1;
                    self.last_fall = Some(Instant::now());
                    self.reload = true;
                } else if unraisable {
                    // A fight the party fell to before, won now: kept, whoever fell in it (they are raised once the party has the gold).
                    log_info!(LOG, "the fight is won at last: kept, fallen companions and all");
                    self.falls = 0;
                    self.keep_fallen = true;
                    if !downed {
                        chores::won_a_fight(&mut self.chores);
                    }
                } else if downed {
                    // Kept unsaved until the downed are up (a save now could hold them dead).
                    log_info!(LOG, "the fight is won: party members are down, helped up before the game is saved");
                    self.falls = 0;
                } else {
                    log_info!(LOG, "the fight is won: saving the game (quicksave)");
                    self.falls = 0;
                    chores::won_a_fight(&mut self.chores);
                }
            }
        }
        if chores::win_to_save(&mut self.chores, self.state.in_combat()) {
            self.save()?;
        }
        if let Some(step) = self.fell_on_the_ground() {
            return Ok(step);
        }
        if let Some(step) = cheat::step(self)? {
            return Ok(step);
        }
        if let Some(step) = self.undo()? {
            return Ok(step);
        }
        if let Some(step) = self.never_among_ourselves()? {
            return Ok(step);
        }
        if let Some(step) = self.never_a_lasting_debuff()? {
            return Ok(step);
        }
        if let Some(step) = self.never_jailed()? {
            return Ok(step);
        }
        if let Some(step) = self.never_left_mute(&screen)? {
            return Ok(step);
        }
        if let Some(step) = self.never_fight_a_keeper()?.map_or_else(|| self.never_lose_a_follower(), |step| Ok(Some(step)))? {
            return Ok(step);
        }
        if let Some(step) = self.never_lose_a_quest()? {
            return Ok(step);
        }
        if self.state.in_combat() && !self.fighting {
            (self.fighting_since, self.guarded) = (Some(Instant::now()), self.guarded_now()?);
            self.fight_began = match self.story.host() {
                Some(host) => self.bridge.position(host)?.zip(self.bridge.level(host)?),
                None => None,
            };
        }
        self.fighting = self.state.in_combat();
        if self.state.in_combat() {
            if let Some(step) = self.arrival.comes_in().or_else(|| self.dragon_stuck()) {
                return Ok(step);
            }
            story::travel::keep_chained_in_fights(self)?;
            if let Some(step) = combat::step(self, &screen)? {
                return Ok(step);
            }
        } else if story::travel::ride::arriving(self)? {
            return Ok(Step::Waited("arriving".into()));
        } else if let Some(step) = combat::take_off(self)? {
            return Ok(step);
        } else {
            story::travel::led_ones_turned_away(self)?;
        }
        story::step(self, &screen)
    }

    /// Neither the HUD nor a menu: a dialog's camera shot (its line skipped with Space), a cutscene (skipped with
    /// Escape after a moment) or a loading screen (waited out). Escape during a dialog would open the pause menu.
    fn no_hud(&mut self, screen: &Screen) -> Result<Step, BridgeError> {
        if self.state.in_dialog() {
            self.no_hud_since = None;
            self.cutscene = true;
            if self.story.last_skip.is_none_or(|t| t.elapsed() >= dialog::SKIP_EVERY) {
                self.story.last_skip = Some(Instant::now());
                self.bridge.input(&json!([{ "key": "space" }]))?;
                return Ok(Step::Acted("skipped a dialog's shot".into()));
            }
            return Ok(Step::Waited("a dialog's shot".into()));
        }
        let since = *self.no_hud_since.get_or_insert_with(Instant::now);
        if let Some(step) = self.stuck_fade(screen, since.elapsed())? {
            return Ok(step);
        }
        // (A fight that began under a look at the map leaves it open, and takes no Escape: closed by its own key, not "skipped" as a cutscene.)
        if screen.has_widget("JournalMap") && since.elapsed() > MAP_CLOSES {
            return self.perform(Act::Key { key: "m", why: "closing the map left open" });
        }
        let in_story = self.state.level.is_some() || self.state.movie;
        // (In a level and no HUD: a scene plays. A loading screen, the game's `root` widget, may go as fast as it can.)
        self.black = screen.has_widget("root");
        self.cutscene |= in_story && !self.black;
        let recently_skipped = self.last_skip.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
        if in_story && since.elapsed() > SCENE_SHOWS && !recently_skipped {
            self.last_skip = Some(Instant::now());
            log_info!(LOG, "skipping a cutscene");
            self.bridge.input(&json!([{ "key": "escape" }]))?;
            return Ok(Step::Acted("skipped a cutscene".into()));
        }
        Ok(Step::Waited(format!("loading or a cutscene ({})", screen.widgets().join(", "))))
    }

    /// Carries out a screen's act (the same one is not repeated at once: the screen may be changing).
    pub fn perform(&mut self, act: Act) -> Result<Step, BridgeError> {
        if !matches!(act, Act::Wait { .. }) {
            if self.last_act.as_ref().is_some_and(|(a, t)| *a == act && t.elapsed() < SAME_ACT) {
                return Ok(Step::Waited("waiting for the screen to change".into()));
            }
            self.last_act = Some((act.clone(), Instant::now()));
        }
        match act {
            Act::Click { id, why } => {
                log_info!(LOG, "{why}");
                if why == menus::CHOOSE_SUPPLIES && !self.steam.had(steam::earned::BOTTOMS_UP) {
                    trade::note_screen(self, "supplies");
                }
                if why == menus::PARTIAL_REST || why == menus::SPARING_REST {
                    self.combat.partial_rest = true;
                    self.story.upkeep.short_of_supplies = (why == menus::PARTIAL_REST).then(Instant::now).or(self.story.upkeep.short_of_supplies);
                }
                self.bridge.ui_act(&json!({ "click": { "id": id } }))?;
                Ok(Step::Acted(why.into()))
            }
            Act::Select { id, index, why } => {
                log_info!(LOG, "{why}");
                self.bridge.ui_act(&json!({ "select": { "id": id, "index": index } }))?;
                Ok(Step::Acted(why.into()))
            }
            Act::Type { id, text, why } => {
                log_info!(LOG, "{why}: {text}");
                self.bridge.ui_act(&json!({ "set_text": { "id": id, "text": text } }))?;
                Ok(Step::Acted(why.into()))
            }
            Act::Key { key, why } => {
                log_info!(LOG, "{why}");
                self.bridge.input(&json!([{ "key": key }]))?;
                Ok(Step::Acted(why.into()))
            }
            Act::Wait { why } => {
                log_debug!(LOG, "{why}");
                Ok(Step::Waited(why.into()))
            }
        }
    }
}
