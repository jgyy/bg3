//! What the party was at when the game crashed, so that it is not gone back to for ever.
//!
//! A crash is lived with: the game is started again and goes on from its last save, half a minute lost. But the bot goes on with what it
//! was at, too, and where that is what crashes the game, so does the next start: a trade window opened against a merchant who had left the
//! world crashed it sixteen times in forty minutes (2026-12-18, one and the same stack in every report of the system's). So what the game
//! crashes at twice within the hour is put off (`play::story::sides`), whatever it is and whatever the cause.

use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

/// How long a crash is remembered.
const REMEMBERED: Duration = Duration::from_secs(60 * 60);
/// How many crashes at the same thing within that time put it off.
pub(crate) const TOO_MANY: usize = 2;

/// The crashes of the last hour: when each was, and what the party was at.
#[derive(Debug, Default)]
pub(crate) struct Crashes(Vec<(Instant, &'static str)>);

impl Crashes {
    /// Takes in a crash at `now` with the party at `what`: how many there were at it within the hour, this one among them.
    pub(crate) fn note(&mut self, what: &'static str, now: Instant) -> usize {
        self.0.retain(|(at, _)| now.saturating_duration_since(*at) < REMEMBERED);
        self.0.push((now, what));
        self.0.iter().filter(|(_, w)| *w == what).count()
    }
}

/// What the names of the system's reports of the game's crashes begin with.
const REPORT: &str = "Baldur's Gate 3-";

/// Where the system keeps its reports of crashes, under the user's home.
pub(crate) const REPORTS: &str = "Library/Logs/DiagnosticReports";

/// Whether the system has written a report of a crash of the game's into `folder` at `since` or after. (A game quit, or force-quit from
/// Activity Monitor, is gone just as a crashed one is, but leaves none: it was taken for a crash by nobody and told by nobody, 2026-12-22.)
pub(crate) fn reported(folder: &Path, since: SystemTime) -> bool {
    let Ok(files) = std::fs::read_dir(folder) else { return false };
    files.flatten().filter(|f| f.file_name().to_string_lossy().starts_with(REPORT)).any(|f| f.metadata().and_then(|m| m.modified()).is_ok_and(|at| at >= since))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_new_report_of_the_game_s_tells_of_a_crash() {
        let folder = std::env::temp_dir().join(format!("bg3bot-reports-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let before = SystemTime::now() - Duration::from_secs(60);
        std::fs::write(folder.join("ExcUserFault_steam_osx-1.ips"), "").unwrap();
        assert!(!reported(&folder, before), "another program's");
        std::fs::write(folder.join("Baldur's Gate 3-2026-12-22-093004.ips"), "").unwrap();
        assert!(reported(&folder, before));
        assert!(!reported(&folder, SystemTime::now() + Duration::from_secs(60)), "one of an earlier crash");
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(!reported(&folder, before), "no folder, no report");
    }

    #[test]
    fn what_the_game_crashes_at_again_within_the_hour_is_told() {
        let (mut crashes, start) = (Crashes::default(), Instant::now());
        let after = |minutes: u64| start + Duration::from_secs(minutes * 60);
        assert_eq!(crashes.note("buy from the grove's traders", after(0)), 1, "one crash is no pattern");
        assert_eq!(crashes.note("foraging", after(1)), 1, "nor is one at something else");
        assert_eq!(crashes.note("buy from the grove's traders", after(3)), TOO_MANY, "the second at the same thing is");
        assert_eq!(crashes.note("buy from the grove's traders", after(90)), 1, "two in a day's play are not");
    }
}
