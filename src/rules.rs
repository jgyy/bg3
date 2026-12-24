//! What each difficulty makes of a fight, and how much more careful the party is for it.
//!
//! The bot learnt to fight on Explorer, where everybody of the party has twice their life, the enemies three tenths less of theirs and every
//! proficiency is two points higher (bg3.wiki/wiki/Difficulty). None of that holds from Balanced on: the same blow takes twice the share of a member's life,
//! and the fight that deals it lasts longer. So a share of life at which the party heals, drinks or rests is no number of its own: each is written down as it
//! was learnt on Explorer, and [`Difficulty::share`] tells what it comes to where the game is harder. On Explorer nothing changes.
//!
//! (Of the 119 fights the Dark Urge's party fought in the logs of 2026-12-23 and 24, somebody fell under half of their life in 31, though in six only did anybody lie down: on
//! Balanced those under half are down. In thirteen of the 31 somebody had gone into the fight with less than two thirds of their life.)

use crate::campaigns::Difficulty;

/// Under how much of an Explorer's life somebody would have been down on Balanced, for the enemies' longer lives as well: 1 - 1 / (2 × 0.7).
/// (Half of it by the party's life alone.)
pub(crate) const DOWN_ON_BALANCED: (f64, f64) = (0.5, 0.65);
/// How many enemies about a barbarian in a rage, and about one in none, let it bare itself for a surer blow, from Balanced on.
const BARED: (usize, usize) = (3, 1);

impl Difficulty {
    /// How much of the way from a share of life learnt on Explorer up to a whole life the party goes on this one.
    fn care(self) -> f64 {
        match self {
            Difficulty::Explorer => 0.0,
            Difficulty::Balanced => 0.25,
            Difficulty::Tactician => 0.35,
            Difficulty::Honour => 0.4,
        }
    }

    /// What the share `learnt` (of a member's life, or of the casters' slots) at which something is done on Explorer comes to on this difficulty.
    pub(crate) fn share(self, learnt: f64) -> f64 {
        learnt + (1.0 - learnt).max(0.0) * self.care()
    }

    /// Whether a barbarian (`raging` or not) with so many enemies `about` it strikes recklessly: its blow lands more often, and so does every blow at it till its
    /// next turn. With an Explorer's life always worth it; else while few are there to use it, the rage halving what they do.
    pub(crate) fn reckless(self, raging: bool, about: usize) -> bool {
        self == Difficulty::Explorer || about <= if raging { BARED.0 } else { BARED.1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_changes_on_explorer_and_each_difficulty_is_more_careful_than_the_one_before() {
        for learnt in [0.0, 0.2, 0.4, 0.65, 0.9, 1.0] {
            assert_eq!(Difficulty::Explorer.share(learnt), learnt);
            let shares: Vec<f64> = Difficulty::ALL.iter().map(|d| d.share(learnt)).collect();
            assert!(shares.windows(2).all(|w| w[0] <= w[1]) && shares.iter().all(|s| (learnt..=1.0).contains(s)), "{shares:?}");
        }
        assert!((Difficulty::Balanced.share(0.4) - 0.55).abs() < 1e-9, "healed at over half");
    }

    #[test]
    fn a_barbarian_bares_itself_to_a_few_only_where_its_life_is_not_doubled() {
        assert!(Difficulty::Explorer.reckless(false, 9));
        assert!(Difficulty::Balanced.reckless(true, 3) && !Difficulty::Balanced.reckless(true, 4));
        assert!(Difficulty::Balanced.reckless(false, 1) && !Difficulty::Balanced.reckless(false, 2));
    }
}
