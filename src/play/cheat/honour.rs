//! Honour mode's single save. The game keeps one there and writes over it, on the quicksave's key, by itself now and then and as it is quit, and has no older one to load: what
//! the bot does elsewhere about a stuck screen or a talk gone wrong (an older save is loaded) has nothing to load.
//!
//! So a copy of it is put by each time the game has written it, and where a save is to be loaded the game is stopped (not quit by its menu: that writes the save over once more), the copy put in
//! its place, and the game started again, which continues it. A party that falls whole is no campaign for the achievement any more (`HasBeenDishonoured`): that is gone back from the same way.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::LOG;
use crate::bridge::ui::Screen;
use crate::campaigns::{self, Difficulty};
use crate::play::menus::{self, Presses};
use crate::play::story::explore::areas::gate;
use crate::play::{Player, Step};
use crate::{log_info, log_warning};

/// How often the save is looked at.
const EVERY: Duration = Duration::from_secs(3);
/// How long the save's files are left alone after the game wrote them, before they are copied.
const WRITTEN: Duration = Duration::from_secs(4);
/// How many copies are kept.
const COPIES: usize = 60;
/// What the name of a copy made in the middle of a fight ends with: none to go back to.
const FIGHT: &str = "-fight";
/// What the name of one that was gone back past ends with.
const LEFT: &str = "-left";
/// How soon after a copy was put back the next goes a copy further back.
const AGAIN: Duration = Duration::from_secs(5 * 60);

/// What is known of the single save.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    /// when it was last looked at
    looked: Option<Instant>,
    /// whether a copy is being made (on a thread of its own: the game's folder is in Documents, which the system may ask the user about)
    copying: Arc<AtomicBool>,
    /// how many copies before the newest is to be put back once the game is stopped
    back: Option<usize>,
    /// which was put back last, and when
    restored: Option<(usize, Instant)>,
}

/// Whether the campaign played is one of a single save.
fn single(player: &Player) -> bool {
    player.cheat.on && player.campaign.difficulty == Difficulty::Honour && !player.new_game && player.branches.under.is_none()
}

/// The folder of the copies kept of the campaign played.
fn copies_of(player: &Player) -> Option<PathBuf> {
    Some(player.state_dir.as_ref()?.join("saves-aside").join("honour").join(player.campaign.id.as_ref()?))
}

/// The campaign's single save in `dir`: the folder of it that has no number.
fn save_in(dir: &Path) -> Option<PathBuf> {
    let folders = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir());
    folders.into_iter().find(|p| p.file_name().is_some_and(|name| gate::save_of(&name.to_string_lossy()).is_none()) && campaigns::ours(p))
}

/// When the newest file in `folder` was written.
fn written(folder: &Path) -> Option<SystemTime> {
    std::fs::read_dir(folder).ok()?.flatten().filter_map(|f| f.metadata().ok()?.modified().ok()).max()
}

/// `at` in seconds of the calendar.
fn seconds(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The copies in `dir`, the newest first: when each was written, and its folder.
fn copies(dir: &Path) -> Vec<(u64, PathBuf)> {
    let folders = std::fs::read_dir(dir).ok().into_iter().flatten().flatten().map(|e| e.path());
    let mut all: Vec<_> = folders.filter_map(|p| Some((p.file_name()?.to_str()?.split('-').next()?.parse().ok()?, p))).collect();
    all.sort();
    all.reverse();
    all
}

/// Whether a copy may be gone back to.
fn good(copy: &Path) -> bool {
    copy.file_name().and_then(|n| n.to_str()).is_some_and(|name| !name.ends_with(FIGHT) && !name.ends_with(LEFT))
}

/// Copies every file of `from` into `to`, each with the time it was written.
fn copy_files(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for file in std::fs::read_dir(from)?.flatten() {
        let copy = to.join(file.file_name());
        std::fs::copy(file.path(), &copy)?;
        std::fs::File::options().write(true).open(&copy)?.set_modified(file.metadata()?.modified()?)?;
    }
    Ok(())
}

/// Puts a copy of `save` by in `into`, unless it is there or still being written; the oldest past [`COPIES`] give way. Whether one was made.
fn put_by(save: &Path, into: &Path, fighting: bool) -> std::io::Result<bool> {
    let Some(at) = written(save) else { return Ok(false) };
    if at.elapsed().unwrap_or_default() < WRITTEN || copies(into).iter().any(|(of, _)| *of == seconds(at)) {
        return Ok(false);
    }
    let name = format!("{}{}", seconds(at), if fighting { FIGHT } else { "" });
    // (Whole or not at all: under another name until every file is there.)
    let beside = into.join("under way");
    if beside.exists() {
        std::fs::remove_dir_all(&beside)?;
    }
    copy_files(save, &beside)?;
    std::fs::rename(&beside, into.join(name))?;
    for (_, old) in copies(into).into_iter().skip(COPIES) {
        std::fs::remove_dir_all(old)?;
    }
    Ok(true)
}

/// Puts the copy `back` before the newest good one of `from` in the place of `save`, the game being stopped, those after it marked as gone back past: when it was written, or None where
/// there is no copy.
fn put_back(save: &Path, from: &Path, back: usize) -> std::io::Result<Option<u64>> {
    // (What stands there now is kept too, whatever it is: nothing of the campaign is thrown away.)
    let now = written(save).map(seconds).unwrap_or_default();
    let all = copies(from);
    if now > 0 && !all.iter().any(|(at, _)| *at == now) {
        copy_files(save, &from.join(format!("{now}{LEFT}")))?;
    }
    let standing: Vec<&(u64, PathBuf)> = all.iter().filter(|(_, copy)| good(copy)).collect();
    let Some((at, copy)) = standing.get(back).or(standing.last()) else { return Ok(None) };
    for file in std::fs::read_dir(save)?.flatten() {
        std::fs::remove_file(file.path())?;
    }
    copy_files(copy, save)?;
    for (later, newer) in all.iter().filter(|(later, copy)| later > at && good(copy)) {
        std::fs::rename(newer, from.join(format!("{later}{LEFT}")))?;
    }
    Ok(Some(*at))
}

/// How many copies back is gone where `asked` are asked for, `last` having been put back and how long ago: one further than that while it was a moment ago.
fn how_far(asked: usize, last: Option<(usize, Duration)>) -> usize {
    match last {
        // (Those gone back past are not counted any more: the same number again is a copy further back.)
        Some((_, ago)) if ago < AGAIN => asked.max(1),
        _ => asked,
    }
}

/// Keeps copies of the single save, and where a save is to be loaded (or the party has fallen) has the game stopped for a copy to be put back. The step, or None where nothing is to be loaded.
pub(in crate::play) fn step(player: &mut Player, screen: &Screen) -> Option<Step> {
    if !single(player) {
        return None;
    }
    let copies = copies_of(player);
    if let Some(into) = copies.clone().filter(|_| player.cheat.honour.looked.is_none_or(|t| t.elapsed() >= EVERY)) {
        player.cheat.honour.looked = Some(Instant::now());
        // (What is written as the whole party falls is no save to go back to either.)
        let fighting = player.state.in_combat() || menus::game_over(screen);
        let busy = player.cheat.honour.copying.clone();
        if !busy.swap(true, Ordering::SeqCst) {
            std::thread::spawn(move || {
                match save_in(&campaigns::saves_dir()).map(|save| put_by(&save, &into, fighting)) {
                    Some(Ok(true)) => log_info!(LOG, "a copy of the single save is put by{}", if fighting { " (one from the middle of a fight)" } else { "" }),
                    Some(Err(e)) => log_warning!(LOG, "no copy of the single save is put by: {e}"),
                    Some(Ok(false)) | None => {}
                }
                busy.store(false, Ordering::SeqCst);
            });
        }
    }
    let fallen = menus::game_over(screen);
    if !player.reload && !fallen || player.restart_game {
        return None;
    }
    let asked = usize::try_from(player.bad_saves).unwrap_or(0);
    let back = how_far(asked, player.cheat.honour.restored.map(|(back, at)| (back, at.elapsed())));
    log_warning!(LOG, "{}: the game is stopped, and the copy of its single save {back} before the newest put back", if fallen { "the party has fallen" } else { "a save is to be loaded" });
    (player.reload, player.exact_save, player.campaign.pick, player.pause_presses, player.bad_saves) = (false, None, None, Presses::default(), 0);
    player.cheat.honour.back = Some(back);
    player.restart_game = true;
    Some(Step::Acted("the game is stopped for its single save to be put back".into()))
}

impl Player {
    /// The game is stopped: the copy of the single save asked for is put in its place, if one was.
    pub(crate) fn put_the_single_save_back(&mut self) {
        let Some(back) = self.cheat.honour.back.take() else { return };
        let (Some(from), Some(save)) = (copies_of(self), save_in(&campaigns::saves_dir())) else {
            log_warning!(LOG, "the campaign's single save is not found: the game goes on with what it has");
            return;
        };
        match put_back(&save, &from, back) {
            Ok(Some(at)) => {
                log_info!(LOG, "the single save of {} s ago is put back", gate::now().saturating_sub(at));
                self.cheat.honour.restored = Some((back, Instant::now()));
                self.aside.restored = Some(at);
            }
            Ok(None) => log_warning!(LOG, "no copy of the single save is kept: the game goes on with what it has"),
            Err(e) => log_warning!(LOG, "the single save could not be put back: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes the save with this in it, as of `at` seconds of the calendar.
    fn write(save: &Path, what: &str, at: u64) {
        std::fs::create_dir_all(save).unwrap();
        std::fs::write(save.join("HonourMode.lsv"), what).unwrap();
        std::fs::File::options().write(true).open(save.join("HonourMode.lsv")).unwrap().set_modified(UNIX_EPOCH + Duration::from_secs(at)).unwrap();
    }

    /// What the save holds.
    fn held(save: &Path) -> String {
        std::fs::read_to_string(save.join("HonourMode.lsv")).unwrap()
    }

    #[test]
    fn the_single_save_is_gone_back_to_by_its_copies() {
        let dir = tempfile::tempdir().unwrap();
        let (save, kept) = (dir.path().join("Lead-1__HonourMode"), dir.path().join("kept"));
        for (what, at, fighting) in [("first", 1000, false), ("second", 1100, false), ("a fight", 1200, true), ("third", 1300, false)] {
            write(&save, what, at);
            assert!(put_by(&save, &kept, fighting).unwrap(), "{what}");
            assert!(!put_by(&save, &kept, fighting).unwrap(), "once");
        }
        write(&save, "spoilt", 1400);
        assert_eq!(put_back(&save, &kept, 0).unwrap(), Some(1300));
        assert_eq!(held(&save), "third");
        assert!(kept.join(format!("1400{LEFT}")).exists(), "what stood there is kept, and never gone back to");
        assert!(!put_by(&save, &kept, false).unwrap(), "it is known by its time");
        assert_eq!(put_back(&save, &kept, 1).unwrap(), Some(1100), "past the fight's");
        assert_eq!(held(&save), "second");
        assert_eq!(put_back(&save, &kept, 0).unwrap(), Some(1100), "the third was gone back past");
        assert_eq!(put_back(&save, &kept, 9).unwrap(), Some(1000), "the oldest there is");
    }

    #[test]
    fn a_save_still_being_written_is_let_be() {
        let dir = tempfile::tempdir().unwrap();
        let save = dir.path().join("Lead-1__HonourMode");
        write(&save, "half", seconds(SystemTime::now()));
        assert!(!put_by(&save, &dir.path().join("kept"), false).unwrap());
    }

    #[test]
    fn loaded_again_at_once_it_is_a_copy_further_back() {
        assert_eq!(how_far(0, None), 0);
        assert_eq!(how_far(0, Some((0, Duration::from_secs(60)))), 1);
        assert_eq!(how_far(3, Some((0, Duration::from_secs(60)))), 3);
        assert_eq!(how_far(0, Some((2, AGAIN))), 0, "long ago");
    }
}
