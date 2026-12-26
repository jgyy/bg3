//! What the dice decide stands (the user, 2026-12-26: "i cant be save scumming for 20 critical success fix it"): no save is loaded to throw a lost roll again.
//! Where one is loaded for something else (a death, somebody of the company lost), the answer that lost its roll is not given a second time: another way is
//! taken through the talk.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use super::answers::CHECKS;
use super::Answer;
use crate::play::Player;

/// How long after a roll was lost what goes wrong in the story is put down to it.
const ITS_DOING: Duration = Duration::from_secs(120);

/// What the dice have decided.
#[derive(Debug, Clone, Default)]
pub(crate) struct Fate {
    /// the answer given last that hangs on a check
    thrown: Option<String>,
    /// when the lost roll taken down last was lost
    heard: Option<Instant>,
    /// the answers that lost their roll since the last load
    lost: BTreeSet<String>,
    /// the answers that lost their roll before a load: given no more
    pub(crate) barred: BTreeSet<String>,
    /// the story's flags a lost roll set: nothing is taken back for them
    pub(crate) borne: BTreeSet<String>,
}

/// An answer's words without its number, in lower case.
fn words(text: &str) -> String {
    let bare = text.split_once(". ").filter(|(number, _)| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())).map_or(text, |(_, rest)| rest);
    bare.trim().to_lowercase()
}

impl Fate {
    /// Takes down the roll lost at `lost`, if it is not taken down yet, against the answer that brought it.
    fn heed(&mut self, lost: Option<Instant>) {
        if lost.is_some() && lost != self.heard {
            self.heard = lost;
            self.lost.extend(self.thrown.take());
        }
    }

    /// The answer `text` is given, the newest lost roll being the one at `lost`.
    pub(super) fn answered(&mut self, text: &str, lost: Option<Instant>) {
        self.heed(lost);
        let said = words(text);
        self.thrown = CHECKS.iter().any(|check| said.contains(check)).then_some(said);
    }

    /// A save was loaded, the newest lost roll being the one at `lost`: what lost its roll is not said again.
    pub(super) fn loaded(&mut self, lost: Option<Instant>) {
        self.heed(lost);
        self.thrown = None;
        self.barred.append(&mut self.lost);
    }

    /// Of the answers `offered` those that have not lost their roll before a load (all of them where no other is left).
    pub(super) fn unthrown(&self, offered: Vec<Answer>) -> Vec<Answer> {
        let left: Vec<Answer> = offered.iter().filter(|a| !self.barred.contains(&words(&a.text))).cloned().collect();
        if left.is_empty() {
            offered
        } else {
            left
        }
    }
}

/// Whether a roll of the party's was lost a moment ago, in the game as it is loaded now: what goes wrong is its doing, and stands.
pub(crate) fn decided(player: &Player) -> bool {
    player.state.lost_roll.is_some_and(|at| at.elapsed() < ITS_DOING && player.loaded_at.is_none_or(|loaded| loaded < at))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The answers of `texts`.
    fn offered(texts: &[&str]) -> Vec<Answer> {
        texts.iter().zip(0..).map(|(text, id)| Answer { id, text: text.to_string() }).collect()
    }

    #[test]
    fn a_roll_lost_is_not_thrown_again_after_a_load() {
        let asked = ["1. Wait - we can still free Orpheus.", "2. [PERSUASION] Fool. You can't defeat the Netherbrain on your own.", "3. Attack Lae'zel."];
        let mut fate = Fate::default();
        fate.answered(asked[1], None);
        let lost = Some(Instant::now());
        assert_eq!(fate.unthrown(offered(&asked)).len(), 3, "nothing is lost yet");
        fate.loaded(lost);
        let left: Vec<String> = fate.unthrown(offered(&asked)).into_iter().map(|a| a.text).collect();
        assert_eq!(left, [asked[0], asked[2]]);
        assert_eq!(fate.unthrown(offered(&asked[1..2])).len(), 1, "the only one left is said all the same");
        // (The number before an answer changes with what else is offered.)
        assert!(fate.unthrown(offered(&["1. [PERSUASION] Fool. You can't defeat the Netherbrain on your own.", "2. Leave."])).len() == 1);
    }

    #[test]
    fn a_roll_won_or_a_plain_answer_bars_nothing() {
        let mut fate = Fate::default();
        fate.answered("1. [PERSUASION] Stay.", None);
        fate.answered("2. Farewell.", None);
        fate.loaded(Some(Instant::now()));
        assert!(fate.barred.is_empty(), "the check was passed, and what was lost after it was no answer's");
        fate.answered("1. [INSIGHT] You lie.", fate.heard);
        fate.loaded(fate.heard);
        assert!(fate.barred.is_empty());
    }
}
