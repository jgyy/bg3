//! A campaign played for its quests: every quest of the journal is done and every fight on the way fought, the nearest first, and no land is walked over for the sake of having seen it.
//!
//! "make the run as efficient as possible while doing all quests, no cheating this time" (the user, 2026-12-24). What is left out is what brings neither: the sweeps of a land for its unseen
//! ground, the camps and waypoints stood in for having stood in them, and the caches no quest leads to. The sweeps a land ends with, and those caches, are gone for all the same by a party
//! that is short of the level the next land asks: what they hold is experience then. The prologue's ship is walked to its last corner, as nothing leads back to it ("i wanted prologue to be
//! fully explored thanks and maximise exp gain", the user, the same day).

use super::super::act1::side::{boosters, forge, hidden};
use super::super::interlude::INTERLUDE;
use super::super::{act2, Done, Goal, Ground, Objective, MAIN_LINE};
use super::urge::{for_its_own_sake, Lead};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::story::hunt;
use crate::play::Player;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.story");

/// The prologue's land.
const SHIP: &str = "TUT_Avernus_C";

/// Whether the campaigns are played for their quests: the one under way, and the next one begun.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Questing {
    /// whether the campaign under way is
    pub(crate) on: bool,
    /// whether the next one begun is to be
    pub(crate) wished: bool,
}

impl Questing {
    /// Those of a campaign begun now: played for its quests where that was wished for.
    pub(crate) fn begun(self) -> Questing {
        Questing { on: self.wished, wished: self.wished }
    }
}

/// The sweeps that stand at the end of what a land holds, each with the level the party is to leave with: walked while its least member is short of it. (The wild country is left at the sixth:
/// with its quests and fights done, 1,133 spots of unseen ground stood before the Mountain Pass and the crèche, where the seventh level is had by fighting: "still a lot of walking back and
/// forth fix it", the user, 2026-12-25.)
const LAST_SWEEPS: [(&str, i64); 8] = [
    ("explore what is left of the wild country", 6),
    ("explore all of Moonrise's prison", 9),
    ("explore all of the mind flayer colony", 9),
    ("explore what is left of the shadow-cursed lands", 9),
    ("explore Rivington", 10),
    ("explore the Lower City", 12),
    ("look into the Lower City's depths", 12),
    ("look into the cellars by Gortash's people", 12),
];

/// The journeys back from the cursed lands into the first act's for what was left there: such a campaign goes down with those lands' quests done, and what it gave up there was tried as often as
/// it is worth. (The journeys for the prison's level stay, for a party that is short of it.)
const TRIPS_BACK: [&str; 2] = [act2::QUESTS_TRIP, act2::TRIP];

/// The level the first act's caches are left at.
const CACHES_UNTIL: i64 = 6;

/// Whether the party of `lead`, in a campaign played for its quests, goes by the step `o` at the level it has.
pub(super) fn goes_by(lead: Lead, o: &Objective) -> bool {
    // (The forge is worked for its quest's sake, and Grym's experience: the other campaigns have branches of their own for it.)
    if !lead.quests && forge::WORKED.iter().any(|m| m.name == o.name) {
        return true;
    }
    if !lead.quests || o.level == SHIP || o.level == INTERLUDE {
        return false;
    }
    // (Withers' bard was fetched for a hundred coins in the street, one of the four sent to the camp for it, and taken through ten levels first, a night's fight away from Orin, 2026-12-25: it is
    // neither a quest nor a fight.)
    if o.goal == Goal::Busk {
        return true;
    }
    if o.goal == Goal::Explore {
        return !LAST_SWEEPS.iter().any(|(name, until)| *name == o.name && lead.level < *until);
    }
    let cache = [boosters::LINE, hidden::forest::LINE, hidden::deep::LINE].iter().any(|line| line.iter().any(|m| m.name == o.name));
    for_its_own_sake(o) || o.name == OUT_ON_FOOT || TRIPS_BACK.contains(&o.name) || cache && lead.level >= CACHES_UNTIL
}

/// The walk out of the crèche's halls before the road down: the map takes the party from inside them to the road as well.
const OUT_ON_FOOT: &str = "come out of the githyanki crèche before the road down";

/// The hunt the wild country's line ends with, before the road out of it.
const GROWN: &str = "grow strong enough to leave the wild country";

/// What becomes of a step in the first pass over a land's line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::play::story::walkthrough) enum First {
    /// it is taken up
    Taken,
    /// it waits for the second pass
    Later,
    /// the pass ends before it
    Over,
}

/// The level a party grows to by the hunt before it goes on with its errands, and the hunt it does so by: the one over the whole of the first act's land, its dens with it. ("close to level 5
/// now help farm more xp", the user, 2026-12-25: at the fifth level every fighter strikes twice, and the gnolls, the spiders' matriarch and the hag, a quest each, are met on even terms.)
pub(in crate::play::story::walkthrough) const GROWS_BY: (&str, i64) = ("hunt down what the Underdark and the dens hold", 5);

/// Whether the party of `lead` goes to the hunt `o` before its errands: see [`GROWS_BY`].
pub(in crate::play::story::walkthrough) fn grows_by(lead: Lead, o: &Objective) -> bool {
    hunts_to_grow(lead, o.name)
}

/// Whether the hunt `name` is one the party of `lead` grows by: see [`GROWS_BY`].
pub(crate) fn hunts_to_grow(lead: Lead, name: &str) -> bool {
    lead.quests && lead.level < GROWS_BY.1 && name == GROWS_BY.0
}

/// Takes the hunts over the first act's land up again that were given up, once for each level the party has grown since: what was out of reach or too strong
/// then may not be now, and prey is worth more than ground not seen yet. (Four hunts were done with by the fifth level, and for an hour the party walked over what was left of the land with
/// forty enemies alive in it, 2026-12-25: "picking items is good but still a lot of roaming around not gaing exp fix it".) Not on a journey back there from the cursed lands, which is for the
/// quest it was made for.
pub(in crate::play::story::walkthrough) fn hunts_again(player: &mut Player, host: &str, land: &str) -> Result<(), BridgeError> {
    if !player.story.lead.quests
        || land != super::super::act1::nearest::LAND
        || super::super::progress::revisiting(player, land)
        || player.state.in_combat()
        || !player.story.hunt.grown(player.story.lead.level)
    {
        return Ok(());
    }
    let hunts = MAIN_LINE.iter().filter(|o| o.level == land && o.goal == Goal::Hunt && matches!(o.done, Done::GivenUp(_)));
    let mut again: Vec<&str> = Vec::new();
    for name in hunts.map(|o| o.name) {
        // (But for one whose own ground holds nobody alive.)
        if player.story.given_up.contains_key(name) && !hunt::empty(player, host, name)? {
            player.story.given_up.remove(name);
            again.push(name);
        }
    }
    if !again.is_empty() {
        log_info!(LOG, "the party is of level {}: taken up again: {}", player.story.lead.level, again.join("; "));
    }
    Ok(())
}

/// Whom no hunt of a campaign played for its quests goes for: the Zhentarim of the hideout, enemies till the pass-phrase is said, whose shipment and artist are quests.
pub(crate) fn spares(lead: Lead, name: &str) -> bool {
    lead.quests && name.starts_with("S_PLA_ZhentDungeon_")
}

/// What becomes of `o` in a pass over the land's line, the `first` or not: the quests and the main story's steps are gone through first, the hunts and explorings only where none of those can be
/// done now, or the next one asks for a level the party has not. The way out of the land is no matter of the first pass.
pub(in crate::play::story::walkthrough) fn in_the_first_pass(first: bool, lead: Lead, o: &Objective) -> First {
    match o.goal {
        Goal::Hunt if grows_by(lead, o) => First::Taken,
        Goal::Explore | Goal::Hunt if first && o.name == GROWN => First::Over,
        // (The hunt of a place gone down into for it, as the spiders' depths are, is what the step before it was for; the Blighted Village's is a stop of the round, once the party is ripe
        // for it.)
        Goal::Hunt if matches!(o.needs, Some(Done::Near(..))) || matches!(o.ground, Ground::Around(..)) => First::Taken,
        Goal::Explore | Goal::Hunt if first => First::Later,
        _ => First::Taken,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether a party of level `level` goes by the step `name`.
    fn passes(level: i64, name: &str) -> bool {
        let o = MAIN_LINE.iter().find(|o| o.name == name).unwrap_or_else(|| panic!("no step {name}"));
        goes_by(Lead { quests: true, level, ..Lead::default() }, o)
    }

    #[test]
    fn the_prologues_ship_is_walked_to_its_last_corner() {
        assert!(MAIN_LINE.iter().filter(|o| o.level == SHIP).all(|o| !passes(1, o.name)));
    }

    #[test]
    fn a_land_is_swept_only_at_its_end_and_only_for_the_level() {
        assert!(passes(3, "explore the wild country"), "the quests first");
        assert!(!passes(5, "explore what is left of the wild country") && passes(6, "explore what is left of the wild country"));
        assert!(LAST_SWEEPS.iter().all(|(name, until)| !passes(until - 1, name) && passes(*until, name)));
    }

    #[test]
    fn nobody_plays_in_the_streets() {
        assert!(passes(12, "play in the streets for a hundred coins"));
    }

    #[test]
    fn no_step_of_a_quest_is_gone_by() {
        for quest in crate::play::story::explore::areas::journal::all_steps() {
            assert!(!passes(12, quest), "{quest}");
        }
    }

    #[test]
    fn no_other_campaign_goes_by_anything() {
        let forge = |o: &Objective| forge::WORKED.iter().any(|m| m.name == o.name);
        assert!(MAIN_LINE.iter().all(|o| goes_by(Lead::default(), o) == forge(o)), "but the forge, which it has a branch for");
        assert!(TRIPS_BACK.iter().all(|name| passes(8, name)) && !passes(6, act2::FARM_TRIP));
    }

    #[test]
    fn a_campaign_is_played_for_its_quests_where_that_was_wished_for() {
        assert!(Questing { on: false, wished: true }.begun().on);
        assert!(!Questing { on: true, wished: false }.begun().on, "the one before was: this one is not");
    }

    #[test]
    fn a_party_short_of_the_fifth_level_hunts_first() {
        let hunt = MAIN_LINE.iter().find(|o| o.name == GROWS_BY.0).expect("in the line");
        let lead = |quests: bool, level: i64| Lead { quests, level, ..Lead::default() };
        assert_eq!((hunt.goal, hunt.ground), (Goal::Hunt, Ground::Dens));
        assert_eq!(in_the_first_pass(true, lead(true, 4), hunt), First::Taken);
        assert_eq!(in_the_first_pass(true, lead(true, 5), hunt), First::Later);
        assert!(!grows_by(lead(false, 4), hunt));
        assert!(spares(lead(true, 4), "S_PLA_ZhentDungeon_Zhent06_x") && !spares(lead(true, 4), "S_PLA_ConflictedFlind_Boss_x"), "the artist is freed by words");
    }

    #[test]
    fn the_quests_come_before_the_hunts_until_the_way_out_of_the_land() {
        let lead = Lead { quests: true, level: 5, ..Lead::default() };
        let of = |name: &str| in_the_first_pass(true, lead, MAIN_LINE.iter().find(|o| o.name == name).unwrap_or_else(|| panic!("no step {name}")));
        assert_eq!(of("hunt down what is left in the wild country"), First::Later, "sought by a party of the first level off the beach, 2026-12-24");
        assert_eq!(of("recruit Shadowheart"), First::Taken, "the main story's steps are taken as they come");
        assert_eq!(of(GROWN), First::Over);
        assert_eq!(of("clear the spiders' depths under the Blighted Village"), First::Taken, "the well is climbed down for it");
        let at = |name: &str| MAIN_LINE.iter().position(|o| o.name == name).expect("in the line");
        assert!(at(GROWN) < at("take the road to the Mountain Pass"), "no land is left with its hunts undone");
        assert_eq!(in_the_first_pass(false, lead, MAIN_LINE.iter().find(|o| o.name == GROWN).expect("in the line")), First::Taken);
    }
}
