//! The journey back to the first act's lands made early, for the quests they still hold: the cave-in over Nere, Sovereign Spaw's refuge, the Arcane Tower,
//! the crèche's keeper (the user, 2026-12-19: "fix these 2 thanks", of the first act's quests given up and not done). The one before the Shadowfell
//! ([`TRIP`]) is for the areas not set foot in, and stays as it was. The last ([`FARM`]) is made where the party is short of the level of Moonrise's
//! prison while Minthara is held there: the first act's quests not done and enemies standing are gone to for their experience, her rescue waiting on
//! it.

use super::*;

/// The journey back to the wild country for the first act's quests, made once, as soon as the Last Light Inn is entered (its waypoint is where the way back leads to, and no
/// ward is asked for by the map).
pub(crate) const QUESTS_TRIP: &str = "go back to the wild country to finish the first act's quests from the cursed lands";
/// The mark that the first act comes before all else of the second: set (as given up, `probes/steps.py`) for a campaign played for its quests that went down with ground of the first act
/// unseen and quests of it open, which makes [`QUESTS_TRIP`] at once, for the exploring and the hunts as well, and not at all else ("the game is now in act 2 and some act 1 quests and areas
/// unexplored, help to explore the entire act 1 first finish up the quests", the user, 2026-12-31).
pub(crate) const ACT_ONE_FIRST: &str = "the first act's lands come first: walked over whole, their quests ended";
/// The mark that the quests given up were taken up again for that journey, kept across runs as a one-time objective that never comes up.
pub(crate) const QUESTS_REOPENED: &str = "took up the first act's quests given up again, from the cursed lands";
/// The journey back to the first act's lands for experience, while the party is short of the level of Moonrise's prison (an area of level 8) and
/// Minthara is held in it: she dies once the Nightsong's fate is decided without her rescue (`Act2_SCE_MintharaFollowUp.txt`), and no area is
/// entered below its level. The user, 2026-12-19: "if level insufficient go back previous map or something to farm exp", "scan through 1-7 level map
/// and focus on farming exp, surely there are places not fully explored to level up", "Minthara // if she died revert save".
pub(crate) const FARM_TRIP: &str = "go back to the first act's lands to grow to level 8 for Minthara's prison";
/// The mark that the first act's lands were taken up again for that journey (their exploring, hunts and quests), kept across runs.
pub(crate) const FARM_REOPENED: &str = "took up the first act's lands again to grow for Minthara's prison";
/// The journey back to the first act's lands for experience, made once more for the prison's captives: the jailbreak (Wulbren, the gnomes, Lia, Cal, Danis and the
/// tieflings of the cells, who die once the Nightsong's fate is decided) is made at the prison's level, 8, and not before. The user, 2026-12-20: "moonrise prison
/// level 8 is correct", "go act 1 clear all the quests get all exp sure can hit level 8 there", "please just grind all quests from 1-7".
pub(crate) const CAPTIVES_TRIP: &str = "go back to the first act's lands to grow to level 8 for the prison's captives";
/// The mark that the first act's lands were taken up again for that journey, kept across runs.
pub(crate) const CAPTIVES_REOPENED: &str = "took up the first act's lands again to grow for the prison's captives";
/// The level of Moonrise's prison (`MOO_MoonriseDungeon`), asked of the party for every step in it, Minthara's and the jailbreak's alike, with no exception. The user,
/// 2026-12-20: "if act 1 bug fixed and all quest there completed there is no need to even make any exceptions for moonrise prison level 7 at all": the experience
/// comes from the first act's quests, done to the end, and no last resort lowers the level.
pub(crate) const PRISON_LEVEL: i64 = 8;
/// That journey, made once, from wherever in the cursed lands the party stands before it goes on to the Nightsong (a step of the line: it stops
/// there till it is made). The party comes back by the line's own way back once the first act's lands hold nothing more.
pub(in crate::play::story::walkthrough) const FARM: Objective = Objective {
    once: true,
    ..plain(FARM_TRIP, "SCL_Main_A", Goal::Travel("Blighted Village"), Done::Either(&Done::LeftLevel("SCL_Main_A"), &Done::Either(&Done::PartyLevel(PRISON_LEVEL), &DROW_SETTLED)))
};

/// The party was let into the Last Light Inn.
const INN_ENTERED: Done = Done::Flag("HAV_EnteringHaven_State_GainedAccess_07c776da-353a-9050-e9be-c42d51a99412");

/// The stretch, first of the second act's: skipped (optional) until its needs hold.
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    Objective { once: true, optional: true, needs: Some(&INN_ENTERED), ..plain(QUESTS_TRIP, "SCL_Main_A", Goal::Travel("Blighted Village"), Done::LeftLevel("SCL_Main_A")) },
    Objective { once: true, optional: true, needs: Some(&Done::Level(99)), ..plain(QUESTS_REOPENED, "SCL_Main_A", Goal::Hunt, Done::Level(99)) },
    Objective { once: true, optional: true, needs: Some(&Done::Level(99)), ..plain(ACT_ONE_FIRST, "SCL_Main_A", Goal::Hunt, Done::Level(99)) },
    Objective { once: true, optional: true, needs: Some(&Done::Level(99)), ..plain(FARM_REOPENED, "SCL_Main_A", Goal::Hunt, Done::Level(99)) },
    Objective { once: true, optional: true, needs: Some(&Done::Level(99)), ..plain(CAPTIVES_REOPENED, "SCL_Main_A", Goal::Hunt, Done::Level(99)) },
];

/// The Gauntlet's steps above the Nightsong's door are done: the door is open and the Silent Library's spear had (or the library given up).
pub(in crate::play::story::walkthrough) const STEPS_DONE: Done = Done::Both(&Done::Flag(NIGHTSONG_OPEN), &Done::Either(&HAS_SPEAR, &NO_LIBRARY));
/// The same way down by the map, where the party has found the waypoint by the Gauntlet's shaft. (From the inn it ran 600 m through the cursed streets to the mausoleum and took the
/// teleporter, 2026-12-27.)
pub(in crate::play::story::walkthrough) const DOWN_BY_THE_MAP: Objective = Objective {
    optional: true,
    needs: Some(&Done::Both(&grown!("grow to level 8 for the Shadowfell", 8), &Done::Waypoint("Gauntlet of Shar"))),
    ..plain(
        "travel to the Gauntlet's waypoint for the Nightsong's door",
        "SCL_Main_A",
        Goal::Travel("Gauntlet of Shar"),
        Done::Either(&Done::Near(DISC_BOUNDS, 250.0), &Done::Either(&NO_DISC, &BACK_DOWN)),
    )
};
/// The way down by the teleporter once the surface errands are done (the toll collector, the traders, the level): to the disc and the Nightsong's door. Before them
/// the party went down, 900 m up again for the toll collector and down again after it, 2026-12-19.
pub(in crate::play::story::walkthrough) const DOWN_AGAIN: Objective = Objective {
    needs: Some(&grown!("grow to level 8 for the Shadowfell", 8)),
    ..plain("go back down into the Gauntlet for the Nightsong's door", "SCL_Main_A", Goal::Use(TEMPLE_TELEPORTER), Done::Either(&Done::Near(DISC_BOUNDS, 250.0), &Done::Either(&NO_DISC, &BACK_DOWN)))
};
