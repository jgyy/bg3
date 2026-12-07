//! The player: one step at a time, it reads what happened and what is on screen, and does one thing.
//!
//! A step reads the story's new events into [`state::GameState`], then the UI ([`crate::bridge::ui::Screen`]), and
//! picks by what it sees: the screens around the game ([`menus`]), a cutscene to skip, a dialog to answer
//! ([`dialog`]), a combat turn to play ([`combat`]), or the next thing the story needs ([`story`], from its
//! walkthrough).

pub mod chores;
pub mod combat;
pub mod dialog;
pub mod memory;
pub mod menus;
pub mod pack;
pub mod party;
pub mod state;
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
/// How long after a save is asked for the game has it written, if it lives on.
const SAVE_LANDS: Duration = Duration::from_secs(20);
/// How many times the party may fall from the newest save before an older one is loaded.
const SAME_SAVE_FALLS: i64 = 2;

/// How long a dialog the events tell of may stay off the screen before it counts as over.
const STALE_DIALOG: Duration = Duration::from_secs(15);
/// How soon after a load a wrong outcome found set means the save itself holds it.
const UNDO_FRESH: Duration = Duration::from_secs(20);
/// How often the flags that tell an objective went wrong are asked about.
const UNDO_EVERY: Duration = Duration::from_secs(5);
/// How many times a save is loaded to take one objective back.
const MAX_UNDO: u32 = 10;
/// A dialog not on screen for this long may be shown to another party member (see `Player::shown_elsewhere`).
const DIALOG_ELSEWHERE: Duration = Duration::from_millis(1500);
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

/// How long a window the bot opens or comes upon is on show before it acts in it, answers it or closes it: long
/// enough to be seen, as a player takes in what a window holds before the next click.
pub(crate) const SHOW_FOR: Duration = Duration::from_millis(1500);
/// The windows that are on show first (by their widgets' names).
const SHOWN: [&str; 8] = ["Book", "RewardPanel", "MessageBox", "GenericMessageBox", "Dialog_box", "ContainerWidget", "PartyPanel", "Trade"];
/// Those of them that are pop-ups: answered or closed by the menus once they have been on show.
const POPUPS: [&str; 5] = ["Book", "RewardPanel", "MessageBox", "GenericMessageBox", "Dialog_box"];

/// Whether the window `name` has been up long enough to be seen, by when each window was first seen up ([`SHOW_FOR`]); a
/// window that is not up is none to wait for.
fn up_long_enough(windows: &std::collections::HashMap<&'static str, Instant>, name: &str) -> bool {
    windows.get(name).is_none_or(|since| since.elapsed() >= SHOW_FOR)
}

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
    /// what the bot knows of the packs (who is laden, the camp's chest)
    pub pack: pack::Pack,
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
    /// how many times faster than normal the game runs now
    pub speed: f64,
    /// when the game's speed last changed (a run at the quicker clock read at the slower one looks like a leap)
    pub speed_changed: Option<Instant>,
    /// whether a cutscene or a conversation plays (the host runs the game at normal speed through those)
    pub cutscene: bool,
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
    /// whether a game was loaded and not looked at yet (party members dead right after a load: the save is bad)
    just_loaded: bool,
    /// when the quickload key was last pressed
    quickload: Option<Instant>,
    /// what the party had spent when the game was last saved (a save loaded takes the party back to it)
    saved_ledger: combat::budget::Ledger,
    /// what the party had spent at the save before the last, and when the last was asked for: kept until the game
    /// is seen to live on past the save (a game that dies as it saves comes back at the save before)
    saved_before: Option<(Instant, combat::budget::Ledger)>,
    /// when the game was last saved (the game hears no key for a moment while it saves)
    pub saved_at: Option<Instant>,
    /// whether the save last loaded opened in the middle of a fight
    loaded_into_fight: bool,
    /// when the game was last asked whether one of the party's own has turned on it
    among_ourselves: Option<Instant>,
    /// when the party was last looked at for a debuff that lasts for good
    lasting_checked: Option<Instant>,
    /// when the host was last looked at for standing in the prison pocket
    jail_checked: Option<Instant>,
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
            let kept = memory::Memory::load(&path);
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
            pack: pack::Pack::default(),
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
            speed: 1.0,
            speed_changed: None,
            cutscene: false,
            careful: false,
            waiting_since: None,
            dialog_unshown: None,
            windows: std::collections::HashMap::new(),
            dialog_sought: None,
            loaded_at: None,
            undone: 0,
            undo_asked: None,
            last_nudge: None,
            nudges: 0,
            memory: None,
            keep_fallen: false,
            bad_saves: 0,
            just_loaded: false,
            quickload: None,
            saved_ledger: combat::budget::Ledger::default(),
            saved_before: None,
            saved_at: None,
            loaded_into_fight: false,
            among_ourselves: None,
            lasting_checked: None,
            jail_checked: None,
            lasting_loads: 0,
            trapped_loads: 0,
            trap_counts: BTreeMap::new(),
        };
        if let Some((_, kept)) = &memory {
            player.saved_ledger = kept.saved_spent.clone();
            player.story.restore_given_up(&kept.given_up);
            player.travel.chasms = kept.chasms.clone();
            player.story.waypoints.places = kept.waypoints.clone();
            player.travel.walls = kept.walls.clone();
            player.story.explore.seen = kept.explored.clone();
            player.story.explore.stood_by = kept.shrines.clone();
            player.story.explore.restore(&kept.failed);
            player.travel.chart.restore_jumps(&kept.failed_jumps, &kept.refused_jumps);
            player.travel.chart.tired.extend(kept.tired_climbs.iter().map(|key| (key.clone(), std::time::Instant::now())));
            player.story.loot.books.read = kept.read.clone();
            player.story.hunt.too_strong = kept.too_strong.clone();
            player.story.hunt.fell_at = kept.fell_at.clone();
            player.combat.ledger = kept.spent.clone();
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

    /// Whether party members lie dead for good (the host among them) and the party has neither the scrolls of
    /// revivify nor the gold to raise them (200 each, with Withers).
    fn unraisable(&self, host: &str) -> Result<bool, BridgeError> {
        let mut fallen = i64::from(self.bridge.is("IsDead", host)?);
        if fallen > 0 && self.story.current().is_some_and(|o| o.alone) {
            // (Fallen where only one may walk: nobody comes to raise it.)
            return Ok(true);
        }
        for c in self.story.companions() {
            if self.bridge.in_party(&c)? && self.bridge.is("IsDead", &c)? {
                fallen += 1;
            }
        }
        if fallen == 0 {
            return Ok(false);
        }
        // (A scroll of revivify in a living member's pack raises one.)
        let scrolls = story::upkeep::revivify_scrolls(self, host)? as i64;
        if scrolls >= fallen {
            return Ok(false);
        }
        let gold = self.bridge.query("PartyGetGold", &[json!(host), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(serde_json::Value::as_i64)).unwrap_or(0);
        if gold < 200 * fallen {
            log_debug!(LOG, "{fallen} of the party dead, {scrolls} scrolls of revivify among the living, {gold} gold");
        }
        Ok(gold < 200 * fallen)
    }

    /// Whether a living party member is down (no hit points, not dead).
    fn downed(&self) -> Result<bool, BridgeError> {
        let mut members: Vec<String> = self.story.host().map(str::to_string).into_iter().collect();
        members.extend(self.story.companions());
        for m in members {
            if self.bridge.in_party(&m)? && self.bridge.hitpoints(&m)? == Some(0) && !self.bridge.is("IsDead", &m)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Keeps the camera on whoever of the party walks (not while a turn is being ended: that goes by who is
    /// selected, nor in a conversation).
    fn watch_with_camera(&mut self) -> Result<(), BridgeError> {
        if self.state.level.is_none() || self.state.in_dialog() || self.combat.ending_turn() {
            return Ok(());
        }
        let party = story::party(self)?;
        let fight = self.state.in_combat();
        self.camera.follow(&self.bridge, &party, fight)
    }

    /// Whether the game is being played: a level loaded and its HUD up, no scene or conversation (what the frame
    /// rate is measured by).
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
            if !self.fighters(&host)?.is_empty() {
                // (No save in the middle of a fight: it would be no place to go on from.)
                return Ok(());
            }
            // (Nor with one of the party dead, nor in the middle of what an objective carries on from the one
            // before: a trial begun, a talk that may yet go wrong.)
            // (None with a debuff that lasts for good on somebody: the save is the one to go back to.)
            if party::lasting_debuff(self, &host)?.is_some() {
                return Ok(());
            }
            let carried = self.story.current().is_some_and(|o| o.unsaved);
            let mut dead = self.bridge.is("IsDead", &host)?;
            for c in self.story.companions() {
                dead = dead || (self.bridge.in_party(&c)? && self.bridge.is("IsDead", &c)?);
            }
            // (Nor once what the objective was after has gone wrong: that is to be taken back, not kept.)
            let mut wrong = false;
            for flag in self.story.current().map_or(&[][..], |o| o.undo) {
                wrong = wrong || self.state.flags.contains(*flag) || self.bridge.flag(flag, story::NULL_GUID)?;
            }
            // (Nor with one of the party's own turned against it: that is never kept.)
            wrong = wrong || party::turned(self, &host)?.is_some();
            if carried || dead || wrong {
                log_debug!(LOG, "no save now (in the middle of an objective: {carried}; one of the party dead: {dead}; the objective gone wrong: {wrong})");
                return Ok(());
            }
        }
        self.bad_saves = 0;
        self.lasting_loads = 0;
        self.trapped_loads = 0;
        self.story.loot.saved();
        self.story.talkers.saved();
        self.saved_at = Some(Instant::now());
        self.saved_before = Some((Instant::now(), std::mem::replace(&mut self.saved_ledger, self.combat.ledger.clone())));
        self.bridge.input(&json!([{ "key": "f5" }]))?;
        Ok(())
    }

    /// Keeps what the bot learned across runs, when it changed.
    fn remember(&mut self) {
        let (failed_jumps, refused_jumps) = self.travel.chart.failing_jumps();
        let Some((path, kept)) = &mut self.memory else { return };
        let now = memory::Memory {
            chasms: self.travel.chasms.clone(),
            too_strong: self.story.hunt.too_strong.clone(),
            fell_at: self.story.hunt.fell_at.clone(),
            spent: self.combat.ledger.clone(),
            saved_spent: self.saved_ledger.clone(),
            given_up: self.story.given_up(),
            waypoints: self.story.waypoints.places.clone(),
            walls: self.travel.walls.clone(),
            explored: self.story.explore.seen.clone(),
            read: self.story.loot.books.read.clone(),
            failed: self.story.explore.failures(),
            failed_jumps,
            refused_jumps,
            tired_climbs: self.travel.chart.tired.keys().cloned().collect(),
            shrines: self.story.explore.stood_by.clone(),
        };
        if now != *kept {
            now.save(path);
            *kept = now;
        }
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
                self.state = GameState::default();
                continue;
            }
            let n = page.events.len();
            if self.state.cursor > 0 && page.events.first().is_some_and(|e| e.seq > self.state.cursor + 1) {
                // The bridge keeps only its newest events, and a level's start sends more than it keeps: what was
                // under way by events that come in pairs (a dialog started, to be ended) may have ended unheard.
                log_warning!(LOG, "{} story events were lost (the game sent more than the bridge keeps): the dialogs believed running are forgotten", page.events[0].seq - self.state.cursor - 1);
                self.state.dialogs.clear();
            }
            for e in page.events.iter().filter(|e| e.seq > self.state.cursor && e.name == "EnteredChasm") {
                let faller = e.s(0);
                let ours = self.story.companions().iter().any(|c| crate::bridge::osi::same(c, faller)) || self.story.host().is_some_and(|h| crate::bridge::osi::same(h, faller));
                if ours {
                    self.travel.fell([e.f(3), e.f(4), e.f(5)]);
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

    /// What the objective was after went wrong beyond mending (one of its `undo` flags is set: a roll failed and a
    /// talk became a fight): taken back, as a player loads the save before it. Where the save itself holds the wrong
    /// outcome (the flag is found set right after a load), or after [`MAX_UNDO`] tries, the objective is given up and
    /// the story goes on without it. The step, or None when nothing went wrong.
    fn undo(&mut self) -> Result<Option<Step>, BridgeError> {
        // (In a fight, the objective the fight is fought for: the talk that brought it on may still be the one the
        // story believes pursued.)
        let fought = self.story.fought_for.filter(|_| self.state.in_combat()).and_then(|name| story::walkthrough::MAIN_LINE.iter().find(|o| o.name == name));
        let Some(o) = fought.filter(|o| !o.undo.is_empty()).or_else(|| self.story.current().filter(|o| !o.undo.is_empty())) else { return Ok(None) };
        let mut wrong = o.undo.iter().copied().find(|flag| self.state.flags.contains(*flag));
        if wrong.is_none() && self.undo_asked.is_none_or(|t| t.elapsed() >= UNDO_EVERY) {
            // (Set before the bot looked, or before the save was made: asked about now and then.)
            self.undo_asked = Some(Instant::now());
            for flag in o.undo {
                if self.bridge.flag(flag, story::NULL_GUID)? {
                    wrong = Some(flag);
                    break;
                }
            }
        }
        let Some(flag) = wrong else { return Ok(None) };
        if self.loaded_at.is_some_and(|t| t.elapsed() < UNDO_FRESH) || self.undone >= MAX_UNDO {
            log_info!(LOG, "{flag} is set, and no save at hand takes it back ({} loaded for it): {} is given up", self.undone, o.name);
            self.story.give_up(o.name);
            self.undone = 0;
            return Ok(None);
        }
        self.undone += 1;
        log_info!(LOG, "{flag} is set: {} went wrong: loading the last save (try {})", o.name, self.undone + 1);
        self.reload = true;
        Ok(Some(Step::Acted(format!("{}: taken back", o.name))))
    }

    /// A conversation the events tell of that the screen does not show may be a companion's: somebody spoke to it in
    /// passing, and the game shows a conversation only to the one in it (meanwhile that companion cannot move, and
    /// the party can leave for nowhere). The player clicks that companion's portrait: so does the bot, and answers.
    /// The step, or None when no other party member is in a conversation.
    fn shown_elsewhere(&mut self) -> Result<Option<Step>, BridgeError> {
        let unshown = self.dialog_unshown.get_or_insert_with(Instant::now).elapsed();
        if unshown < DIALOG_ELSEWHERE || self.dialog_sought.is_some_and(|t| t.elapsed() < DIALOG_SEEK_EVERY) {
            return Ok(None);
        }
        self.dialog_sought = Some(Instant::now());
        let selected = self.bridge.host_character()?.unwrap_or_default();
        for member in story::party(self)? {
            if crate::bridge::osi::same(&member, &selected) {
                continue;
            }
            let Some(instance) = self.bridge.speaks_in(&member)? else { continue };
            if !self.state.dialogs.contains_key(&instance) {
                continue;
            }
            log_info!(LOG, "{member} is in a conversation the screen does not show: selecting it to answer");
            self.bridge.control(&member)?;
            self.dialog_unshown = None;
            return Ok(Some(Step::Acted("selected the party member somebody speaks to".into())));
        }
        Ok(None)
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

    /// Whether the window `name` has been up long enough to be seen ([`SHOW_FOR`]); a window that is not up is none to
    /// wait for.
    pub(crate) fn seen(&self, name: &str) -> bool {
        up_long_enough(&self.windows, name)
    }

    /// Decides and does one thing.
    fn decide(&mut self) -> Result<Step, BridgeError> {
        self.bridge.new_step();
        self.read_events()?;
        self.combat.rested(self.state.short_rests, self.state.long_rests);
        self.remember();
        // (A story that is paused, loading or over answers nothing: whoever asks next finds that out for itself.)
        if let Err(e) = party::foresee(self) {
            log_debug!(LOG, "nothing asked ahead: {e}");
        }
        self.check_fight()?;
        if self.state.credits {
            return Ok(Step::Finished);
        }
        let screen = Screen::new(self.bridge.ui()?);
        self.note_windows(&screen);
        // A conversation (they are played as scenes) or a film: the story's own pace. (A scene without the HUD is
        // told in `no_hud`.)
        // (So is the window for a gift a conversation asks for: the conversation waits on it.)
        self.cutscene = screen.has_widget("Dialogue") || screen.has_widget("Donate") || self.state.movie;
        // (A check's dice are the conversation's too: while they roll the screen shows them, and no line.)
        if screen.has_widget("Dialogue") || screen.has_widget("ActiveRoll") || !self.state.in_dialog() {
            self.dialog_unshown = None;
        } else if let Some(step) = self.shown_elsewhere()? {
            return Ok(step);
        } else if self.dialog_unshown.get_or_insert_with(Instant::now).elapsed() > STALE_DIALOG {
            // A dialog the events tell of that the screen has not shown for this long is over (its end went unheard)
            // or is no conversation (a remark in passing): the bot does not stand waiting for it.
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
        if menus::game_over(&screen) && self.last_fall.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
            self.falls += 1;
            self.last_fall = Some(Instant::now());
            self.story.hunt.fell();
            // (Where it fell is kept clear of until it is stronger: noted as the fight began, since the story is not
            // to be asked once it is over.)
            if let Some((at, level)) = self.fight_began.take() {
                self.story.hunt.fell_at(at, level);
            }
            // Whoever the party fought is too strong for it: kept clear of from now on.
            for foe in std::mem::take(&mut self.combat.foes) {
                self.story.hunt.too_strong.insert(foe);
            }
            log_info!(LOG, "the party fell ({} times since the story last moved on)", self.falls);
            if std::mem::take(&mut self.loaded_into_fight) {
                // The save just loaded opened in the middle of this fight, and the fight was lost from it: no place
                // to go on from. The one before it next.
                self.bad_saves += 1;
                log_info!(LOG, "the save loaded held a fight already lost: an older one next ({} skipped)", self.bad_saves);
            } else if self.falls > SAME_SAVE_FALLS {
                // Fallen again and again from the newest save: an older one, each time one further back.
                self.bad_saves = (self.falls - SAME_SAVE_FALLS).min(MAX_FALLS);
                log_info!(LOG, "fallen {} times from the newest save: an older one next ({} skipped)", self.falls, self.bad_saves);
            }
        }
        if self.new_game && (screen.has_widget("DMSettings") || screen.has_widget("CharacterCreation")) {
            log_info!(LOG, "a new playthrough is starting");
            self.new_game = false;
            // (What the bot learnt of the old one is not true of this one: who was too strong for that party, what
            // it had spent, what it gave up.)
            self.story = story::Story::default();
            self.combat = combat::Combat::default();
            self.saved_ledger = combat::budget::Ledger::default();
            self.falls = 0;
            self.bad_saves = 0;
        }
        let context = menus::Context {
            saves_back: self.bad_saves,
            confirm: self.asked.is_some_and(|t| t.elapsed() < Duration::from_secs(30)),
            new_game: self.new_game,
            reload: self.reload,
            just_did: self.last_act.as_ref().filter(|(_, t)| t.elapsed() < Duration::from_secs(10)).map(|(a, _)| a.why()),
            larder_short: self.trade.larder_short(),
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
        if let Some(step) = party::feed(self, &screen)? {
            return Ok(step);
        }
        if let Some(step) = story::loot::window(self, &screen)? {
            return Ok(step);
        }
        if let Some(step) = story::loot::reward(self, &screen)? {
            return Ok(step);
        }
        if let Some(step) = story::gear::panel(self, &screen)? {
            return Ok(step);
        }
        if let Some(step) = story::levels::step(self, &screen)? {
            return Ok(step);
        }
        if let Some(act) = menus::decide(&screen, &context) {
            // (A pop-up to answer or close is on show first: the party's fall, the game's own business, is not.)
            if let Some(name) = POPUPS.iter().find(|name| screen.has_widget(name) && !self.seen(name)).filter(|_| !menus::game_over(&screen)) {
                return Ok(Step::Waited(format!("the {name} is on show")));
            }
            self.no_hud_since = None;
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
        let hud = HUD.iter().any(|w| screen.has_widget(w));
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
            // A game loaded: whatever fight was running is gone with it, neither won nor lost.
            // (The first story the bot sees is the one that was running when it started: no load, even when it is
            // the first the game loaded: the bot may be the one that was started again.)
            let load = !first_look && (self.stories_seen != 0 || self.state.stories == 1);
            if let Some((_, before)) = self.saved_before.take().filter(|_| self.state.stories < self.stories_seen) {
                // The game started afresh moments after a save was asked for: it died saving, and comes back at
                // the save before.
                log_info!(LOG, "the game died as it saved: the party has what it had at the save before");
                self.saved_ledger = before;
            }
            self.stories_seen = self.state.stories;
            self.fighting = false;
            self.reload = false;
            self.keep_fallen = false;
            self.just_loaded = true;
            self.loaded_at = Some(Instant::now());
            // (A save that opens in the middle of a fight: noted, for a fall from it.)
            self.loaded_into_fight = load && self.state.in_combat();
            self.quickload = None;
            if load && self.combat.ledger != self.saved_ledger {
                // What was spent since the save is unspent again: the party is as the save holds it.
                log_info!(LOG, "a save was loaded: the party has what it had when the game was saved");
                self.combat.ledger = self.saved_ledger.clone();
            }
            self.story.loaded();
            self.trade.loaded();
            self.travel.loaded();
        } else if self.saved_before.as_ref().is_some_and(|(at, _)| at.elapsed() > SAVE_LANDS) {
            self.saved_before = None;
        }
        if !self.reload && !self.keep_fallen && !self.state.in_combat() && self.falls < MAX_FALLS && self.last_fall.is_none_or(|t| t.elapsed() > Duration::from_secs(20)) {
            if let Some(host) = self.story.host().map(str::to_string) {
                if self.unraisable(&host)? {
                    // Party members dead and no gold to raise them is no place to go on from: the last save before (a
                    // save that was loaded so is itself bad: the one before it).
                    if self.just_loaded {
                        self.bad_saves += 1;
                    }
                    log_info!(LOG, "party members lie dead with no gold to raise them: loading a save ({} skipped)", self.bad_saves);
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
            // A save is to be loaded: the last quicksave by its key, any other by the pause menu's Load (the menus
            // pick the save).
            if let Some(step) = self.quickload()? {
                return Ok(step);
            }
            return self.perform(Act::Key { key: "escape", why: "opening the pause menu (to load a save)" });
        }
        if self.fighting && !self.state.in_combat() {
            self.fighting = false;
            // (Nor is it time the objective pursued has taken: it is not given up for its fights.)
            if let Some(since) = self.fighting_since.take() {
                self.story.excuse(since.elapsed());
            }
            // What the fallen carried is the party's to take (a fight lost is loaded away, and its bodies with it).
            let foes = std::mem::take(&mut self.combat.foes);
            self.story.loot.fallen(foes);
            self.combat.fight_over();
            // (The time the fight took was no walking: the walk is not stuck for it.)
            self.travel.forget_ways();
            let host = self.story.host().map(str::to_string);
            if let Some(host) = host {
                let alive = self.bridge.hitpoints(&host)?.is_some_and(|hp| hp > 0);
                let unraisable = self.unraisable(&host)?;
                let downed = self.downed()?;
                if unraisable && (!alive || self.falls == 0) {
                    // Lost (the host fell), or won with companions dead for good: fought again from the last save
                    // before it (once; won again so, the win is kept).
                    log_info!(LOG, "the fight is over, but party members fell for good and there is no gold to raise them: fighting it again from the last save");
                    self.falls += 1;
                    self.last_fall = Some(Instant::now());
                    self.reload = true;
                } else if unraisable {
                    // A fight the party fell to before, won now: kept, whoever fell in it (they are raised once the
                    // party has the gold).
                    log_info!(LOG, "the fight is won at last: kept, fallen companions and all");
                    self.falls = 0;
                    self.keep_fallen = true;
                    if !downed {
                        self.save()?;
                    }
                } else if downed {
                    // Kept unsaved until the downed are up (a save now could hold them dead).
                    log_info!(LOG, "the fight is won: party members are down, helped up before the game is saved");
                    self.falls = 0;
                } else {
                    log_info!(LOG, "the fight is won: saving the game (quicksave)");
                    self.falls = 0;
                    self.save()?;
                }
            }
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
        if self.state.in_combat() && !self.fighting {
            self.fighting_since = Some(Instant::now());
            self.fight_began = match self.story.host() {
                Some(host) => self.bridge.position(host)?.zip(self.bridge.level(host)?),
                None => None,
            };
        }
        self.fighting = self.state.in_combat();
        if self.state.in_combat() {
            if let Some(step) = combat::step(self, &screen)? {
                return Ok(step);
            }
        }
        story::step(self, &screen)
    }

    /// Neither the HUD nor a menu: a dialog's camera shot (its line skipped with Space), a cutscene (skipped with
    /// Escape after a moment) or a loading screen (waited out). Escape during a dialog would open the pause menu.
    fn no_hud(&mut self, screen: &Screen) -> Result<Step, BridgeError> {
        if self.state.in_dialog() {
            self.no_hud_since = None;
            self.cutscene = true;
            if self.story.last_skip.is_none_or(|t| t.elapsed() >= Duration::from_millis(1500)) {
                self.story.last_skip = Some(Instant::now());
                self.bridge.input(&json!([{ "key": "space" }]))?;
                return Ok(Step::Acted("skipped a dialog's shot".into()));
            }
            return Ok(Step::Waited("a dialog's shot".into()));
        }
        let since = *self.no_hud_since.get_or_insert_with(Instant::now);
        let in_story = self.state.level.is_some() || self.state.movie;
        // (In a level and no HUD: a scene plays. A loading screen, the game's `root` widget, may go as fast as it
        // can.)
        self.cutscene |= in_story && !screen.has_widget("root");
        let recently_skipped = self.last_skip.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
        if in_story && since.elapsed() > Duration::from_secs(2) && !recently_skipped {
            self.last_skip = Some(Instant::now());
            log_info!(LOG, "skipping a cutscene");
            self.bridge.input(&json!([{ "key": "escape" }]))?;
            return Ok(Step::Acted("skipped a cutscene".into()));
        }
        Ok(Step::Waited(format!("loading or a cutscene ({})", screen.widgets().join(", "))))
    }

    /// Loads the last quicksave by its key, where the newest save is the one wanted: the game then loads at once,
    /// where its Load screen first reads every save there is (some eight seconds with thirty of them). The step, or
    /// None when the key is no way now (an older save is wanted, or the key was pressed and nothing came of it: the
    /// menus load the save).
    fn quickload(&mut self) -> Result<Option<Step>, BridgeError> {
        if self.bad_saves > 0 {
            return Ok(None);
        }
        match self.quickload {
            Some(pressed) if pressed.elapsed() < QUICKLOAD_TIME => Ok(Some(Step::Waited("the last quicksave is asked for".into()))),
            Some(pressed) if pressed.elapsed() < QUICKLOAD_AGAIN => Ok(None),
            _ => {
                self.quickload = Some(Instant::now());
                // (The game asks whether to load: the bot is the one asking.)
                self.asked = Some(Instant::now());
                self.perform(Act::Key { key: "f8", why: "loading the last quicksave" }).map(Some)
            }
        }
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
                if why == menus::PARTIAL_REST {
                    self.combat.partial_rest = true;
                    self.story.upkeep.short_of_supplies = Some(Instant::now());
                }
                self.bridge.ui_act(&json!({ "click": { "id": id } }))?;
                Ok(Step::Acted(why.into()))
            }
            Act::Select { id, index, why } => {
                log_info!(LOG, "{why}");
                self.bridge.ui_act(&json!({ "select": { "id": id, "index": index } }))?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_on_show_for_a_moment_before_it_is_acted_in() {
        let mut windows = std::collections::HashMap::new();
        assert!(up_long_enough(&windows, "Book"), "a window that is not up is none to wait for");
        windows.insert("Book", Instant::now());
        assert!(!up_long_enough(&windows, "Book"), "just opened: on show");
        windows.insert("Book", Instant::now().checked_sub(SHOW_FOR + Duration::from_millis(10)).unwrap());
        assert!(up_long_enough(&windows, "Book"), "up long enough to be seen");
        assert!(POPUPS.iter().all(|w| SHOWN.contains(w)), "every pop-up is tracked");
    }
}
