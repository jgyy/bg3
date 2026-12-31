//! A campaign played for its quests: every quest of the journal is done and every fight on the way fought, the nearest first, and no land is walked over for the sake of having seen it.
//!
//! "make the run as efficient as possible while doing all quests, no cheating this time" (the user, 2026-12-24). The quests and fights come first, and each map is then walked over once, to its
//! last corner, before its land is left: "make sure every single map in all acts are fully explored" (the user, 2026-12-27). What is left out is what shows nothing new: the first looks round a
//! land that its last sweep repeats, and the camps and waypoints stood in for having stood in them.

use super::super::act1::fights::unfought::{CAMP_LEFT, TEMPLE_LEFT};
use super::super::act1::side::forge;
use super::super::gone::AREAS_LEFT;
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
    /// whether every part of every land is walked over as well in the campaign under way, once its quests are done, and in the next one begun ("every part of the map must be explored and no
    /// wasted moevements must be made", the user, 2026-12-29)
    pub(crate) everywhere: (bool, bool),
}

impl Questing {
    /// Those of a campaign begun now: played for its quests where that was wished for.
    pub(crate) fn begun(self) -> Questing {
        Questing { on: self.wished, everywhere: (self.everywhere.1, self.everywhere.1), ..self }
    }
}

/// The first looks round a land, gone by: its last sweep, once its quests are done, walks over all they would have shown, and in one round. (Every other sweep of a map is walked in full whatever
/// the party's level: "make sure every single map in all acts are fully explored", the user, 2026-12-27. Until then a sweep ended with the level its land was to be left with.)
const FIRST_LOOKS: [&str; 2] = ["explore the wild country", "explore the shadow-cursed lands"];

/// The explorings of the Lower City that a party of the last level goes by, its quests before it: no experience is left to be had by them, and the ground its errands lead over is seen as they are
/// run. What is left then is walked as the last thing before Gortash ("walk what is left of the Lower City"). (Four hundred places were walked to and off again, an hour of it, with Orin, the
/// cloister, the Foundry and the shops' tower still to be gone to over the same streets: "fix all the idling and walking around doing nothing", "try make walking even more efficient", the user,
/// 2026-12-28.)
const LAST_LOOKS: (i64, [&str; 3]) = (12, ["explore the Lower City", "look into the Lower City's depths", "look into the cellars by Gortash's people"]);

/// The journeys back from the cursed lands into the first act's for what was left there: such a campaign goes down with those lands' quests done, and what it gave up there was tried as often as
/// it is worth. (The journeys for the prison's level stay, for a party that is short of it. So does the last one, before the Shadowfell shuts those lands for good: "it went back to act 1 take
/// all needed", the user, 2026-12-29, when the best of the wild country's equipment had been left lying.)
const TRIPS_BACK: [&str; 1] = [act2::QUESTS_TRIP];

/// Whether the party of `lead`, in a campaign played for its quests, goes by the step `o` at the level it has.
pub(super) fn goes_by(lead: Lead, o: &Objective) -> bool {
    // (The forge is worked for its quest's sake, and Grym's experience: the other campaigns have branches of their own for it.)
    if !lead.quests && forge::WORKED.iter().any(|m| m.name == o.name) {
        return true;
    }
    if !lead.quests || o.level == SHIP || o.level == INTERLUDE {
        return false;
    }
    // (Nor the hunt over the cursed lands before the Gauntlet, by a party of the prison's level that is to walk every part of them afterwards: all it found was the meenlocks under the inn, 440 m
    // back from Reithwin, where the last exploring leads anyway, 2026-12-29.)
    if lead.everywhere && lead.level >= act2::PRISON_LEVEL && o.name == HUNT_BEFORE {
        return true;
    }
    // (Withers' bard was fetched for a hundred coins in the street, one of the four sent to the camp for it, and taken through ten levels first, a night's fight away from Orin, 2026-12-25: it is
    // neither a quest nor a fight.)
    if o.goal == Goal::Busk {
        return true;
    }
    if o.goal == Goal::Explore {
        // (Nor that last walk over the city, but where every part of every land is wished for: no quest and no experience is left in it. "try reduce aimless roaming around", the user, 2026-12-31.)
        let last = LAST_LOOKS.1.contains(&o.name) || o.name == AREAS_LEFT && !lead.everywhere;
        return FIRST_LOOKS.contains(&o.name) || lead.level >= LAST_LOOKS.0 && last;
    }
    // (Nor the last of those journeys, once the first act was ended from here before all else: nothing was left to go for, and the party was back 25 s later, 2026-12-31. One an area is owed for is
    // made all the same: `urge::goes_by`.)
    for_its_own_sake(o) || o.name == OUT_ON_FOOT || TRIPS_BACK.contains(&o.name) && !lead.act_one_first || o.name == act2::TRIP && lead.act_one_first
}

/// The walk out of the crèche's halls before the road down: the map takes the party from inside them to the road as well.
const OUT_ON_FOOT: &str = "come out of the githyanki crèche before the road down";

/// The hunt over the cursed lands that comes before their last exploring, which has one of its own after it.
const HUNT_BEFORE: &str = "hunt down what is left in the shadow-cursed lands";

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
        // (But for one whose own ground holds nobody alive, and those for the goblins' last: weaker than the party then as now. Three guards no walk led to had it set out by the map from the
        // Underdark, Glut in the party, at the fifth level, 2026-12-28.)
        let last_of_them = [CAMP_LEFT, TEMPLE_LEFT].contains(&name);
        if !last_of_them && player.story.given_up.contains_key(name) && !hunt::empty(player, host, name)? {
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
    use super::super::super::allies::saving::{Cover, LEDGER};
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
    fn every_map_is_swept_once_whatever_the_level() {
        assert!(FIRST_LOOKS.iter().all(|name| passes(3, name)), "the quests first");
        for land in ["WLD_Main_A", "CRE_Main_A", "SCL_Main_A", "BGO_Main_A", "CTY_Main_A"] {
            let whole = |level: i64| Lead { quests: true, everywhere: true, level, ..Lead::default() };
            let walked = |level: i64| MAIN_LINE.iter().filter(|o| o.level == land && o.goal == Goal::Explore && !goes_by(whole(level), o)).count();
            assert!(walked(1) > 0 && walked(12) > 0, "{land}");
            assert!(land == "CTY_Main_A" || walked(1) == walked(12), "{land}");
        }
    }

    #[test]
    fn no_step_that_wins_an_ally_of_the_last_battle_is_gone_by() {
        for keeper in &LEDGER {
            if let Cover::Walk(name) = keeper.cover {
                assert!((1..=12).all(|level| !passes(level, name)), "{}: {name}", keeper.who);
            }
        }
    }

    #[test]
    fn a_party_of_the_last_level_walks_the_city_s_leftovers_once_its_errands_are_run_where_that_is_wished_for() {
        assert!(LAST_LOOKS.1.iter().all(|name| passes(12, name) && !passes(11, name)));
        let at = |name: &str| MAIN_LINE.iter().position(|o| o.name == name).unwrap_or_else(|| panic!("no step {name}"));
        let last = at("walk what is left of the Lower City");
        let whole = Lead { quests: true, everywhere: true, level: 12, ..Lead::default() };
        assert!(
            passes(12, AREAS_LEFT)
                && !passes(11, AREAS_LEFT)
                && !goes_by(whole, &MAIN_LINE[last])
                && last > at("kill Orin")
                && last > at("climb out of the submersible")
                && last < at("go back to Wyrm's Rock for Gortash")
        );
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
        assert!(TRIPS_BACK.iter().all(|name| passes(8, name)) && !passes(6, act2::FARM_TRIP) && !passes(9, act2::TRIP));
    }

    #[test]
    fn the_first_act_ended_from_the_cursed_lands_is_not_gone_back_to() {
        let swept = Lead { quests: true, level: 9, act_one_first: true, ..Lead::default() };
        let gone_by = |name: &str| MAIN_LINE.iter().find(|o| o.name == name).is_some_and(|o| goes_by(swept, o));
        assert!(gone_by(act2::TRIP) && !gone_by(act2::QUESTS_TRIP));
    }

    #[test]
    fn a_campaign_is_played_for_its_quests_where_that_was_wished_for() {
        assert!(Questing { wished: true, ..Questing::default() }.begun().on);
        assert!(Questing { everywhere: (false, true), ..Questing::default() }.begun().everywhere.0);
        assert!(!Questing { on: true, ..Questing::default() }.begun().on, "the one before was: this one is not");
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
