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

use super::story::explore::areas::gate;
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
    /// when the save asked for last was asked for, by this clock and by the calendar's seconds, until it is looked for in the game's folder
    asked: Option<(Instant, u64)>,
    /// how many saves on end the game did not write
    refused: u32,
    /// when a fight was won whose win is still to be saved
    won: Option<Instant>,
}

impl Chores {
    /// Chores remembered in `state_dir`.
    pub fn new(state_dir: Option<PathBuf>) -> Self {
        let marker = state_dir.as_ref().map(|d| d.join("tutorials_off"));
        let stage = if marker.as_ref().is_some_and(|m| m.exists()) { Stage::Done } else { Stage::Idle };
        let saves = state_dir.map(|d| d.join("saves-aside").join("milestones"));
        Chores { stage, since: None, dropped: None, marker, saves, kept_save: None, copying: Arc::default(), asked: None, refused: 0, won: None }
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
    chores.asked = Some((Instant::now(), SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())));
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

/// How long after one save was asked for another is asked for by a key press of its own.
const ONE_PRESS: Duration = Duration::from_millis(1500);

/// Whether a save was asked for so short a while ago that the key is not to be pressed again: that one holds the same, and pressed twice in a moment the game makes neither. (A fight won
/// in the Foundry's laboratory was saved twice within 26 ms, no save was written, and the one from before the fight was loaded for the win's, 2026-12-26.)
pub(super) fn just_asked(chores: &Chores) -> bool {
    chores.asked.is_some_and(|(at, _)| at.elapsed() < ONE_PRESS)
}

/// How long after a fight is won its win is saved.
const FIGHT_ENDS: Duration = Duration::from_millis(1200);

/// A fight was just won: its win is to be saved in a moment. (The game makes no save in the moment a fight ends: 30 of the 121 asked for right then in one day were never written, against 13 of
/// the 302 asked for at other times, and each was missed for eight seconds, 2026-12-26.)
pub(super) fn won_a_fight(chores: &mut Chores) {
    chores.won = Some(Instant::now());
}

/// Whether the win of the last fight is to be saved now; not while the party is `fighting` again (that fight's own win is saved).
pub(super) fn win_to_save(chores: &mut Chores, fighting: bool) -> bool {
    if fighting {
        chores.won = None;
    }
    chores.won.take_if(|won| won.elapsed() >= FIGHT_ENDS).is_some()
}

/// How long after a save was asked for it is in the game's folder, where the game made it.
const WRITTEN_BY: Duration = Duration::from_secs(8);
/// How many saves on end the game is asked for again.
const ASKED_AGAIN: u32 = 5;

/// Whether the save asked for last is not in the game's folder though it had its time: the game said nothing and made none, and it is to be asked for again. (Twice after the fight over the
/// Nightsong's soul cage, 2026-12-25: a fall into the chasm five seconds later was gone back for to before the fight, and all of it fought again.)
pub(super) fn unwritten(chores: &mut Chores) -> bool {
    let Some((_, at)) = chores.asked.filter(|(since, _)| since.elapsed() >= WRITTEN_BY) else { return false };
    chores.asked = None;
    // (A second's grace: the folder's time and the clock are rounded apart.)
    if !super::story::explore::areas::gate::made_since(at.saturating_sub(1)).is_empty() {
        chores.refused = 0;
        return false;
    }
    chores.refused += 1;
    let again = chores.refused <= ASKED_AGAIN;
    log_warning!(LOG, "the save asked for {} s ago was not made by the game ({} on end){}", WRITTEN_BY.as_secs(), chores.refused, if again { ": asked for again" } else { "" });
    again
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
    if !into.join(name).exists() {
        copy_save(&newest, into)?;
        log_info!(LOG, "a copy of the save {} is kept in {}", name.to_string_lossy(), into.display());
    }
    let copies = by_age(into)?;
    for old in copies.iter().take(copies.len().saturating_sub(most)) {
        std::fs::remove_dir_all(old)?;
    }
    Ok(())
}

/// Where, among the saves laid aside, those from before the story's points of no return are kept for good.
const FOR_GOOD: &str = "gates";
/// Where those put by by hand are.
const BY_HAND: &str = "kept";
/// How long a save is given to be copied back into the game's folder.
const PUT_BACK: Duration = Duration::from_secs(10);

/// The folder of the save of this kind and number in `dir`, the newest where there are several, of the campaign played ([`crate::campaigns::ours`]).
fn folder_of(dir: &Path, quick: bool, number: u64) -> Option<PathBuf> {
    let named = |p: &PathBuf| p.file_name().is_some_and(|name| gate::save_of(&name.to_string_lossy()) == Some((quick, number)));
    by_age(dir).ok()?.into_iter().rfind(|p| named(p) && crate::campaigns::ours(p))
}

/// Copies the save folder `save` into `into`, unless it is there.
fn copy_save(save: &Path, into: &Path) -> std::io::Result<()> {
    let Some(name) = save.file_name() else { return Ok(()) };
    let to = into.join(name);
    if !to.exists() {
        std::fs::create_dir_all(&to)?;
        for file in std::fs::read_dir(save)?.flatten() {
            let copy = to.join(file.file_name());
            std::fs::copy(file.path(), &copy)?;
            // (The copy keeps the time its save was made: what was given up since is told by it when it is loaded again. A copy
            // put back bore the time of the copying, and what had been given up after its save stayed given up, 2026-12-18.)
            if let Ok(made) = file.metadata().and_then(|m| m.modified()) {
                std::fs::File::options().write(true).open(&copy)?.set_modified(made)?;
            }
        }
    }
    Ok(())
}

/// Keeps the save of this kind and number for good, from before a step that closes lands and quests behind the party: the game keeps its
/// last fifty and the copies made now and then give way to newer ones. (No save of the first two acts was left when their quests were to be
/// gone back for, 2026-12-17.)
pub(crate) fn keep_for_good(chores: &Chores, quick: bool, number: u64) {
    let Some(into) = chores.saves.as_ref().and_then(|s| s.parent()).map(|aside| aside.join(FOR_GOOD)) else { return };
    let from = crate::base::game_home().join("PlayerProfiles/Public/Savegames/Story");
    std::thread::spawn(move || {
        let Some(save) = folder_of(&from, quick, number) else { return };
        match copy_save(&save, &into) {
            Ok(()) => log_info!(LOG, "{} is kept for good in {}", save.display(), into.display()),
            Err(e) => log_warning!(LOG, "{} is not kept for good: {e}", save.display()),
        }
    });
}

/// The newest save of the game's folder: a quicksave or not, and its number.
pub(crate) fn newest() -> Option<(bool, u64)> {
    let story = crate::base::game_home().join("PlayerProfiles/Public/Savegames/Story");
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let found = by_age(&story).ok().and_then(|folders| folders.iter().rev().filter(|p| crate::campaigns::ours(p)).find_map(|p| gate::save_of(&p.file_name()?.to_string_lossy())));
        let _ = tell.send(found);
    });
    told.recv_timeout(PUT_BACK).ok().flatten()
}

/// Puts the save of this kind and number back into the game's folder out of the copies kept, where the game has dropped it. Whether it is
/// there to be loaded.
pub(crate) fn put_back(chores: &Chores, quick: bool, number: u64) -> bool {
    let story = crate::base::game_home().join("PlayerProfiles/Public/Savegames/Story");
    let copies: Vec<PathBuf> =
        chores.saves.iter().flat_map(|kept| [kept.parent().map(|aside| aside.join(FOR_GOOD)), kept.parent().map(|aside| aside.join(BY_HAND)), Some(kept.clone())]).flatten().collect();
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let there = folder_of(&story, quick, number).is_some();
        let copied = || copies.iter().filter_map(|dir| folder_of(dir, quick, number)).any(|save| copy_save(&save, &story).is_ok());
        let _ = tell.send(there || copied());
    });
    told.recv_timeout(PUT_BACK).unwrap_or(false)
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
    fn a_save_is_found_again_by_its_number() {
        let root = std::env::temp_dir().join(format!("bg3bot-kept-{}", std::process::id()));
        let (story, kept) = (root.join("story"), root.join("gates"));
        for name in ["Tav-1__QuickSave_445", "Tav-2__AutoSave_445", "Tav-3__QuickSave_446"] {
            std::fs::create_dir_all(story.join(name)).unwrap();
            std::fs::write(story.join(name).join("save.lsv"), name).unwrap();
        }
        let save = folder_of(&story, true, 445).unwrap();
        assert!(save.ends_with("Tav-1__QuickSave_445"));
        copy_save(&save, &kept).unwrap();
        assert!(folder_of(&kept, true, 445).is_some() && folder_of(&kept, true, 446).is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }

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
