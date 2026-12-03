//! Chores done once, at a quiet moment (the HUD up, no fight, no dialog): turning the game's tutorials off.
//!
//! The tutorial pop-ups stop the game until they are closed, and the bot needs none: it opens the pause menu, the
//! options, unticks "Show Tutorials" (Gameplay), and goes back. The setting is the profile's, so it is done once; a
//! file in the bot's state folder remembers it. While a chore runs, it comes before the screens' own handling (which
//! would close the menus it opens).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::json;

use super::{Player, Step};
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.chores");

/// How long a stage may take before the chore is dropped (and tried again later).
const STAGE_TIME: Duration = Duration::from_secs(15);
/// How long after a dropped chore it is tried again.
const RETRY: Duration = Duration::from_secs(300);

/// Where the tutorials chore is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stage {
    /// not started
    #[default]
    Idle,
    /// Escape pressed, waiting for the pause menu
    PauseMenu,
    /// the options asked for, waiting for them
    Options,
    /// the tick seen to, going back to the pause menu
    Back,
    /// done
    Done,
}

/// The chores' progress.
#[derive(Debug, Clone, Default)]
pub struct Chores {
    /// the tutorials chore's stage, and since when
    pub stage: Stage,
    /// when the stage started
    since: Option<Instant>,
    /// when the chore was last dropped
    dropped: Option<Instant>,
    /// the file that marks the tutorials as turned off
    pub marker: Option<PathBuf>,
}

impl Chores {
    /// Chores remembered in `state_dir`.
    pub fn new(state_dir: Option<PathBuf>) -> Self {
        let marker = state_dir.map(|d| d.join("tutorials_off"));
        let stage = if marker.as_ref().is_some_and(|m| m.exists()) { Stage::Done } else { Stage::Idle };
        Chores { stage, since: None, dropped: None, marker }
    }

    /// Moves to `stage`.
    fn go(&mut self, stage: Stage) {
        self.stage = stage;
        self.since = Some(Instant::now());
    }
}

/// Does the next part of a chore; None when no chore is under way or due.
pub fn step(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    let c = &mut player.chores;
    match c.stage {
        Stage::Done => return Ok(None),
        Stage::Idle => {
            let quiet = (screen.has_widget("HotBar") || screen.has_widget("GameMenu")) && !player.state.in_combat() && !player.state.in_dialog() && !screen.has_widget("Dialogue");
            if !quiet || c.dropped.is_some_and(|t| t.elapsed() < RETRY) {
                return Ok(None);
            }
            log_info!(LOG, "turning the tutorials off");
            c.go(Stage::PauseMenu);
            if !screen.has_widget("GameMenu") {
                player.bridge.input(&json!([{ "key": "escape" }]))?;
            }
            return Ok(Some(Step::Acted("opened the pause menu".into())));
        }
        _ => {}
    }
    if c.since.is_some_and(|t| t.elapsed() > STAGE_TIME) {
        log_warning!(LOG, "the tutorials chore stalled at {:?}: trying again later", c.stage);
        c.stage = Stage::Idle;
        c.dropped = Some(Instant::now());
        return Ok(None);
    }
    match c.stage {
        Stage::PauseMenu => {
            let Some(b) = screen.button("OptionsButton").filter(|_| screen.has_widget("GameMenu")) else { return Ok(Some(Step::Waited("waiting for the pause menu".into()))) };
            let id = b.id;
            c.go(Stage::Options);
            player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
            Ok(Some(Step::Acted("opened the options".into())))
        }
        Stage::Options => {
            if !screen.has_widget("GameOptions") {
                return Ok(Some(Step::Waited("waiting for the options".into())));
            }
            let Some(tick) = screen.row_control("Show Tutorials") else { return Ok(Some(Step::Waited("waiting for the gameplay options".into()))) };
            let (id, checked) = (tick.id, tick.checked());
            if checked {
                player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
                log_info!(LOG, "unticked Show Tutorials");
            }
            let back = screen.button("CloseButtonBottom").or_else(|| screen.button_with_text("Back")).map(|b| b.id);
            c.go(Stage::Back);
            if let Some(back) = back {
                player.bridge.ui_act(&json!({ "click": { "id": back } }))?;
            }
            Ok(Some(Step::Acted("set the tutorials off".into())))
        }
        Stage::Back => {
            if screen.has_widget("GameOptions") {
                return Ok(Some(Step::Waited("leaving the options".into())));
            }
            if let Some(b) = screen.button("ResumeButton") {
                let id = b.id;
                player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
            }
            c.stage = Stage::Done;
            if let Some(m) = &c.marker {
                let _ = std::fs::write(m, "the game's tutorials were turned off by the bot\n");
            }
            log_info!(LOG, "tutorials are off");
            Ok(Some(Step::Acted("back to the game".into())))
        }
        Stage::Idle | Stage::Done => Ok(None),
    }
}
