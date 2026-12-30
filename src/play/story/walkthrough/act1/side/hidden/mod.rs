//! The first act's hidden experience boosters that [`super::boosters`] and the Underdark's `fights::sword` leave (quest `HIDDEN_WLD_Boosters`; each a step
//! the game's scripts give for one small deed, read in `probes/goals/*.txt`, and worth 25 experience at the fourth level, 50 at the seventh). The party
//! used to pass most of them by: the explorer walks to their places (the guide lists them) and the loot pass opens what stands there, but a step that is
//! given for a roll won in a talk, a thing read near a chest, or a hidden object noticed by a passing eye is given for those, not for a walk by.
//!
//! [`forest::LINE`] is the wild country's (the tree-trunk burrow's backpack, the ogre's dagger in its meat, the Zhentarim's cache under its cover, the
//! Selûnite stash), [`vault::LINE`] the vault under the druids' library, [`deep::LINE`] Grymforge's (the Merregon masks, the Harper spy's stash, the corpse disposers' trinket).
//!
//! Every objective here is `once`: it is tried one time, and what came of it (a roll won, a roll lost, nothing to be seen) is final. A trip back to the first act
//! does not walk to it again, and a position it was done by (the burrow's party all by it) is not asked of the party again once the line has gone on.
//!
//! Left out on purpose, each for its reason (`probes/audit/quests_act1_gaps.md`, 2026-12-20):
//! - the chicken chase (`GOB_ChickenChase_Won`): a real-time game of the goblin camp, no objective can play it;
//! - Crusher's duel and his ring (`GOB_DrunkGoblin_*`): his talk asks the host to kiss his foot, and the ring is a rogue's theft in front of his friends;
//! - Smythin's rescue (`GOB_SpiderNest_Saved`), the goblin heretic (`GOB_Heretic_Saved`) and the poisoned toast (`GOB_GoblinToast_Poisoned`): each a
//!   scene of the goblin camp that ends in fighting its crowd or in a murder, and none is worth the camp's anger;
//! - Piddle's book (`GOB_NerdyGoblinSage_GotBook`): the script names the quest and the step the wrong way about (`Act1_GOB_NerdySage.txt:57`), so the
//!   game never gives the experience, whatever is said to him;
//! - the four fairy circles (`HAG_FairyRing_*`): no script of the game sets those steps;
//! - the firewall corridor's end (`UND_DuergarCamp_FirewallTraps_ReachedEnd`): given where the corridor's reward box is entered, which is a trigger
//!   and no object a walk can name, and only with the gargoyle's turret disarmed;
//! - the ambush at the Blighted Village and the githyanki chokepoint talks: the party fights them anyway.

pub(crate) mod deep;
pub(crate) mod forest;
pub(crate) mod vault;

/// The quest the boosters are steps of.
pub(super) const BOOSTERS: &str = "HIDDEN_WLD_Boosters";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::story::walkthrough::{Done, Goal, Objective};

    /// Every objective of the module.
    fn all() -> impl Iterator<Item = &'static Objective> {
        forest::LINE.iter().chain(deep::LINE).chain(deep::REPORT).chain(vault::LINE)
    }

    /// Whether a condition holds on a step of the boosters' quest or on something the story sets for itself, never on a bare wait.
    fn real(done: &Done) -> bool {
        match done {
            Done::Step(quest, _) => *quest == BOOSTERS,
            Done::Flag(_) | Done::Held(_) | Done::Lacks(_) | Done::Opened(_) | Done::There(_) | Done::AllNear(..) | Done::Looked(..) => true,
            Done::Either(a, b) => real(a) || real(b),
            Done::Both(a, b) => real(a) && real(b),
            _ => false,
        }
    }

    #[test]
    fn the_boosters_are_side_matters_that_strike_no_blow() {
        assert!(all().count() >= 10);
        for o in all() {
            assert!(o.optional, "{}: a side matter, left when nothing comes of it", o.name);
            assert!(o.once, "{}: tried once, whatever its roll: a trip back to the first act does not walk to it again", o.name);
            assert!(!matches!(o.goal, Goal::Attack(_) | Goal::Hunt | Goal::Explore), "{}: no fight is begun for a booster", o.name);
            assert_eq!(o.level, "WLD_Main_A", "{}", o.name);
        }
    }

    #[test]
    fn each_is_done_by_a_journal_step_or_what_the_story_sets() {
        for o in all() {
            assert!(real(&o.done), "{}: a Done that comes about by itself, and not by what the story gives", o.name);
        }
    }

    #[test]
    fn what_waits_on_the_stage_or_a_step_is_gated() {
        // (An opening of what the story has not yet brought out is no use to try: the stash, the cache and the sealed chest wait for their reveal or seal.)
        for name in ["open the Harper spy's stash", "open the Zhentarim's cache", "open the Selûnite stash's chest once its seal is off", "touch the Harper spy's secret chest in Grymforge"] {
            let o = all().find(|o| o.name == name).unwrap_or_else(|| panic!("{name}: in the module"));
            assert!(o.needs.is_some(), "{name}: waits for what shows it");
        }
    }
}
