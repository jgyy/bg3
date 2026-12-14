//! Chores: turning the game's tutorials off, once, at a quiet moment (the HUD up, no fight, no dialog); and keeping a
//! copy of a save aside now and then.
//!
//! The tutorial pop-ups stop the game until they are closed, and the bot needs none: it opens the pause menu, the
//! options, unticks "Show Tutorials" (Gameplay), and goes back. The setting is the profile's, so it is done once; a
//! file in the bot's state folder remembers it. While a chore runs, it comes before the screens' own handling (which
//! would close the menus it opens).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use serde_json::json;

use super::{Player, Step};
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.chores");

/// What is done in the game's own panels now and then, out of fights and talks: brewing, and the spending of the tadpoles
/// the party has found. The step, or None when neither is under way or due.
pub(super) fn panels(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    if let Some(step) = super::alchemy::step(player, screen)? {
        return Ok(Some(step));
    }
    super::menus::tadpoles::step(player, screen)
}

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
    /// the folder the copies of saves are kept in
    saves: Option<PathBuf>,
    /// when a save was last copied
    kept_save: Option<Instant>,
    /// whether a copy is under way (on a thread of its own: the game's folder is in Documents, and the system may be asking
    /// the user whether the bot may read it, which is a wait of any length that the playing is not to share)
    copying: Arc<AtomicBool>,
}

impl Chores {
    /// Chores remembered in `state_dir`.
    pub fn new(state_dir: Option<PathBuf>) -> Self {
        let marker = state_dir.as_ref().map(|d| d.join("tutorials_off"));
        let stage = if marker.as_ref().is_some_and(|m| m.exists()) { Stage::Done } else { Stage::Idle };
        let saves = state_dir.map(|d| d.join("saves-aside").join("milestones"));
        Chores { stage, since: None, dropped: None, marker, saves, kept_save: None, copying: Arc::default() }
    }

    /// Moves to `stage`.
    fn go(&mut self, stage: Stage) {
        self.stage = stage;
        self.since = Some(Instant::now());
    }
}

/// How often a save is copied aside.
const KEEP_EVERY: Duration = Duration::from_secs(30 * 60);
/// How many copies are kept, the newest.
const COPIES: usize = 80;

/// Keeps a copy of the newest save aside, now and then: the game keeps only its last fifty, and the way back to before
/// a companion was lost unnoticed was once only in Steam's cloud copy, an act and more further back.
pub(super) fn keep_a_save(chores: &mut Chores) {
    let Some(into) = chores.saves.clone() else { return };
    if chores.kept_save.is_some_and(|t| t.elapsed() < KEEP_EVERY) {
        return;
    }
    // (A copy still under way is not begun again: on macOS it waits on the system's question about the Documents folder, the
    // first time, and the bot once stood a quarter of an hour at "saving the game" for the answer.)
    if chores.copying.swap(true, Ordering::SeqCst) {
        return;
    }
    chores.kept_save = Some(Instant::now());
    let (from, busy) = (crate::base::game_home().join("PlayerProfiles/Public/Savegames/Story"), chores.copying.clone());
    std::thread::spawn(move || {
        if let Err(e) = copy_newest(&from, &into, COPIES) {
            log_warning!(LOG, "no copy of a save is kept: {e}");
        }
        busy.store(false, Ordering::SeqCst);
    });
}

/// The folders in `dir`, oldest first by when each was last written.
fn by_age(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut folders: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(dir)?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p))).collect();
    folders.sort();
    Ok(folders.into_iter().map(|(_, p)| p).collect())
}

/// Copies the newest save folder of `from` into `into` (once), and drops the oldest copies past `most`.
fn copy_newest(from: &Path, into: &Path, most: usize) -> std::io::Result<()> {
    let Some(newest) = by_age(from)?.pop() else { return Ok(()) };
    let Some(name) = newest.file_name() else { return Ok(()) };
    let to = into.join(name);
    if !to.exists() {
        std::fs::create_dir_all(&to)?;
        for file in std::fs::read_dir(&newest)?.flatten() {
            std::fs::copy(file.path(), to.join(file.file_name()))?;
        }
        log_info!(LOG, "a copy of the save {} is kept in {}", name.to_string_lossy(), into.display());
    }
    let copies = by_age(into)?;
    for old in copies.iter().take(copies.len().saturating_sub(most)) {
        std::fs::remove_dir_all(old)?;
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_save_is_copied_and_only_so_many_copies_are_kept() {
        let root = std::env::temp_dir().join(format!("bg3bot-saves-{}", std::process::id()));
        let (from, into) = (root.join("story"), root.join("kept"));
        for name in ["one", "two", "three"] {
            std::fs::create_dir_all(from.join(name)).unwrap();
            std::fs::write(from.join(name).join("save.lsv"), name).unwrap();
            copy_newest(&from, &into, 2).unwrap();
            // (Folder times a tick apart, so that the newest is told.)
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(std::fs::read_to_string(into.join("three").join("save.lsv")).unwrap(), "three");
        assert_eq!(by_age(&into).unwrap().len(), 2, "the oldest copy is dropped");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
