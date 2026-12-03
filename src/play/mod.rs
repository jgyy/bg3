//! The player: one step at a time, it reads what happened and what is on screen, and does one thing.
//!
//! A step reads the story's new events into [`state::GameState`], then the UI ([`crate::bridge::ui::Screen`]), and
//! picks by what it sees: the screens around the game ([`menus`]), a cutscene to skip, a dialog to answer
//! ([`dialog`]), a combat turn to play ([`combat`]), or the next thing the story needs ([`story`], from its
//! walkthrough).

pub mod chores;
pub mod combat;
pub mod dialog;
pub mod menus;
pub mod state;
pub mod story;

use std::time::{Duration, Instant};

use serde_json::json;

use crate::bridge::ui::Screen;
use crate::bridge::{Bridge, BridgeError};
use crate::logging::Logger;
use crate::{log_debug, log_info};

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
    /// the last screen act done, and when (the same click is not repeated while the screen catches up)
    last_act: Option<(Act, Instant)>,
    /// chores done once (the tutorials turned off)
    pub chores: chores::Chores,
    /// what the walking remembers (the chasms)
    pub travel: story::travel::Travel,
    /// how often the party fell since the story last moved on (each fall loads an older save)
    pub falls: i64,
    /// when the bot last did something the game asks it to confirm (a journey to another region, a rest): a yes-or-no
    /// question coming soon after is answered yes, any other no
    pub asked: Option<Instant>,
    /// whether a fight was running at the last step (a fight won is saved)
    fighting: bool,
    /// when the party last fell
    last_fall: Option<Instant>,
}

impl Player {
    /// A player using `bridge`, remembering its chores in `state_dir`.
    pub fn new(bridge: Bridge, state_dir: Option<std::path::PathBuf>) -> Self {
        Player {
            bridge,
            state: GameState::default(),
            no_hud_since: None,
            last_skip: None,
            story: story::Story::default(),
            combat: combat::Combat::default(),
            last_act: None,
            chores: chores::Chores::new(state_dir),
            travel: story::travel::Travel::default(),
            falls: 0,
            last_fall: None,
            asked: None,
            fighting: false,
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
            for e in page.events.iter().filter(|e| e.seq > self.state.cursor && e.name == "EnteredChasm") {
                let faller = e.s(0);
                let ours = story::COMPANIONS.iter().any(|c| crate::bridge::osi::same(c, faller)) || self.story.host().is_some_and(|h| crate::bridge::osi::same(h, faller));
                if ours {
                    self.travel.fell([e.f(3), e.f(4), e.f(5)]);
                }
            }
            self.state.apply_all(&page.events);
            if n < 5000 {
                return Ok(());
            }
        }
    }

    /// Does one thing.
    pub fn step(&mut self) -> Result<Step, BridgeError> {
        self.read_events()?;
        if self.state.credits {
            return Ok(Step::Finished);
        }
        let screen = Screen::new(self.bridge.ui()?);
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
            log_info!(LOG, "the party fell ({} times since the story last moved on)", self.falls);
        }
        let context = menus::Context { saves_back: (self.falls - 1).max(0), confirm: self.asked.is_some_and(|t| t.elapsed() < Duration::from_secs(30)) };
        if let Some(act) = menus::decide(&screen, &context) {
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
        let hud = HUD.iter().any(|w| screen.has_widget(w));
        if !hud {
            return self.no_hud(&screen);
        }
        self.no_hud_since = None;
        if self.fighting && !self.state.in_combat() {
            self.fighting = false;
            let host = self.story.host().map(str::to_string);
            if let Some(host) = host {
                if self.bridge.hitpoints(&host)?.is_some_and(|hp| hp > 0) {
                    log_info!(LOG, "the fight is won: saving the game (quicksave)");
                    self.falls = 0;
                    self.bridge.input(&json!([{ "key": "f5" }]))?;
                }
            }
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
            if self.story.last_skip.is_none_or(|t| t.elapsed() >= Duration::from_millis(1500)) {
                self.story.last_skip = Some(Instant::now());
                self.bridge.input(&json!([{ "key": "space" }]))?;
                return Ok(Step::Acted("skipped a dialog's shot".into()));
            }
            return Ok(Step::Waited("a dialog's shot".into()));
        }
        let since = *self.no_hud_since.get_or_insert_with(Instant::now);
        let in_story = self.state.level.is_some() || self.state.movie;
        let recently_skipped = self.last_skip.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
        if in_story && since.elapsed() > Duration::from_secs(2) && !recently_skipped {
            self.last_skip = Some(Instant::now());
            log_info!(LOG, "skipping a cutscene");
            self.bridge.input(&json!([{ "key": "escape" }]))?;
            return Ok(Step::Acted("skipped a cutscene".into()));
        }
        Ok(Step::Waited(format!("loading or a cutscene ({})", screen.widgets().join(", "))))
    }

    /// Carries out a screen's act (the same one is not repeated within three seconds: the screen may be changing).
    pub fn perform(&mut self, act: Act) -> Result<Step, BridgeError> {
        if !matches!(act, Act::Wait { .. }) {
            if self.last_act.as_ref().is_some_and(|(a, t)| *a == act && t.elapsed() < Duration::from_secs(3)) {
                return Ok(Step::Waited("waiting for the screen to change".into()));
            }
            self.last_act = Some((act.clone(), Instant::now()));
        }
        match act {
            Act::Click { id, why } => {
                log_info!(LOG, "{why}");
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
