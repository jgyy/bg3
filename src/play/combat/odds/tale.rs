//! What came of each fight, a line each in the state folder's `fights.jsonl`: how many enemies, how many rounds, how whole the party went in and how near
//! death the worst off of it came. What a harder difficulty would have made of the same fight is told from it (`bg3bot fights`), and so is whether a change in how the
//! party fights did any good.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::campaigns::Difficulty;
use crate::logging::Logger;
use crate::play::Player;
use crate::rules::DOWN_ON_BALANCED;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.fights");

/// A fight, as the party's turns in it found it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Tale {
    /// when it ended (seconds of the calendar)
    #[serde(default)]
    pub(crate) at: u64,
    /// how hard the campaign is
    #[serde(default)]
    pub(crate) difficulty: Difficulty,
    /// what the party was after
    #[serde(default)]
    pub(crate) after: String,
    /// the land it was fought in (the game's level)
    #[serde(default)]
    pub(crate) land: String,
    /// how many of the party fought
    #[serde(default)]
    pub(crate) members: usize,
    /// the rounds it took
    #[serde(default)]
    pub(crate) rounds: i64,
    /// the most enemies there were at once
    #[serde(default)]
    pub(crate) foes: usize,
    /// the share of their life the worst off of the party went in with
    #[serde(default)]
    pub(crate) began: f64,
    /// the least share of their life anybody of the party had at the beginning of a turn
    #[serde(default)]
    pub(crate) lowest: f64,
    /// the most of the party who lay down at once
    #[serde(default)]
    pub(crate) down: usize,
    /// whether it was lost: a save was loaded for it
    #[serde(default)]
    pub(crate) lost: bool,
}

impl Tale {
    /// Takes in how the party stands at one of its turns: the `round`, the enemies, and the share of their life each member has.
    fn turn(&mut self, round: i64, foes: usize, shares: &[f64]) {
        let lowest = shares.iter().copied().fold(1.0, f64::min);
        if self.members == 0 {
            (self.began, self.lowest) = (lowest, lowest);
        }
        self.members = self.members.max(shares.len());
        self.rounds = self.rounds.max(round);
        self.foes = self.foes.max(foes);
        self.lowest = self.lowest.min(lowest);
        self.down = self.down.max(shares.iter().filter(|s| **s <= 0.0).count());
    }

    /// Whether somebody who came through it on Explorer would have lain down on Balanced: by the party's life alone, or `longer`, the enemies' longer lives counted too.
    fn down_on_balanced(&self, longer: bool) -> bool {
        self.difficulty == Difficulty::Explorer && self.lowest < if longer { DOWN_ON_BALANCED.1 } else { DOWN_ON_BALANCED.0 }
    }

    /// It in a line.
    fn line(&self) -> String {
        let end = match () {
            () if self.lost => "lost".to_string(),
            () if self.down > 0 => format!("{} down", self.down),
            () if self.down_on_balanced(false) => "somebody down on Balanced".to_string(),
            () if self.down_on_balanced(true) => "close on Balanced".to_string(),
            () => String::new(),
        };
        format!("{:>3} rounds {:>3} foes  in at {:>3.0}%  lowest {:>3.0}%  {:<26} {} ({})", self.rounds, self.foes, 100.0 * self.began, 100.0 * self.lowest, end, self.after, self.land)
    }
}

/// The file they are kept in, in `state_dir`.
pub(crate) fn path(state_dir: &Path) -> PathBuf {
    state_dir.join("fights.jsonl")
}

/// Takes in how the party (each one's share of its life) and its enemies stand as one of its turns begins.
pub(in crate::play::combat) fn note(player: &mut Player, foes: usize, shares: &[f64]) {
    let round = player.state.round;
    player.combat.tale.get_or_insert_with(Tale::default).turn(round, foes, shares);
    if let Err(e) = super::super::budget::tell_low(player) {
        log_info!(LOG, "what the party is low on could not be told: {e}");
    }
}

/// Writes down the fight that is over, `lost` where a save is loaded in the midst of it; nothing where the party had no turn in one.
pub(crate) fn told(player: &mut Player, lost: bool) {
    let Some(mut tale) = player.combat.tale.take() else { return };
    tale.at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    tale.difficulty = player.campaign.difficulty;
    tale.after = player.story.current().map_or(String::new(), |o| o.name.to_string());
    tale.land = player.state.level.clone().unwrap_or_default();
    tale.lost = lost || player.reload || tale.members > 0 && tale.down >= tale.members;
    log_info!(LOG, "the fight: {}", tale.line().trim_start());
    if !lost {
        match super::super::budget::left_over(player) {
            Ok(left) if !left.is_empty() => log_info!(LOG, "left of what a rest gives back: {left}"),
            Ok(_) => {}
            Err(e) => log_info!(LOG, "what the party has left could not be asked: {e}"),
        }
    }
    let Some(file) = player.state_dir.as_deref().map(path) else { return };
    let written = serde_json::to_string(&tale).map_err(std::io::Error::from).and_then(|line| std::fs::OpenOptions::new().create(true).append(true).open(&file).and_then(|mut f| writeln!(f, "{line}")));
    if let Err(e) = written {
        log_warning!(LOG, "the fight could not be written down in {}: {e}", file.display());
    }
}

/// The fights written down in `state_dir`, the oldest first (a line that is none is passed over).
pub(crate) fn all(state_dir: &Path) -> Vec<Tale> {
    let text = std::fs::read_to_string(path(state_dir)).unwrap_or_default();
    text.lines().filter_map(|line| serde_json::from_str(line).ok()).collect()
}

/// The last `last` of `tales` in a line each, and what all of them come to.
pub(crate) fn overview(tales: &[Tale], last: usize) -> String {
    let count = |which: &dyn Fn(&Tale) -> bool| tales.iter().filter(|t| which(t)).count();
    let mut lines: Vec<String> = tales.iter().skip(tales.len().saturating_sub(last)).map(Tale::line).collect();
    lines.push(format!(
        "{} fights: {} lost, {} with somebody down; on Balanced {} more would have had somebody down, {} with the enemies' longer lives; {} were gone into with somebody under two thirds of their life",
        tales.len(),
        count(&|t| t.lost),
        count(&|t| !t.lost && t.down > 0),
        count(&|t| !t.lost && t.down == 0 && t.down_on_balanced(false)),
        count(&|t| !t.lost && t.down == 0 && t.down_on_balanced(true)),
        count(&|t| t.began < 2.0 / 3.0)
    ));
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fight_is_told_by_its_worst_moment() {
        let mut tale = Tale::default();
        tale.turn(1, 5, &[1.0, 0.9, 1.0, 1.0]);
        tale.turn(2, 7, &[0.4, 0.9, 1.0, 0.8]);
        tale.turn(3, 2, &[0.7, 0.9, 1.0, 0.8]);
        assert_eq!((tale.rounds, tale.foes, tale.members, tale.down), (3, 7, 4, 0));
        assert_eq!((tale.began, tale.lowest), (0.9, 0.4), "what a healing word gave back since does not count");
        assert!(tale.down_on_balanced(false));
        assert!(!Tale { difficulty: Difficulty::Balanced, ..tale }.down_on_balanced(true), "fought there already");
    }

    #[test]
    fn what_is_written_is_read_back_and_a_torn_line_passed_over() {
        let dir = tempfile::tempdir().expect("a folder");
        let tale = Tale { rounds: 4, foes: 3, lowest: 0.6, began: 0.5, members: 4, after: "kill Orin".into(), ..Tale::default() };
        std::fs::write(path(dir.path()), format!("{}\n{{\"rounds\": 2, \"fo\n", serde_json::to_string(&tale).expect("a line"))).expect("written");
        assert_eq!(all(dir.path()), std::slice::from_ref(&tale));
        let told = overview(&[tale], 5);
        assert!(told.contains("kill Orin") && told.contains("close on Balanced") && told.contains("1 were gone into"), "{told}");
    }
}
