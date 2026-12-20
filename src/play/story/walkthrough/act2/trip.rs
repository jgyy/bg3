//! The journey back to the first act's lands made early, for the quests they still hold: the cave-in over Nere, Sovereign Spaw's refuge, the Arcane Tower,
//! the crèche's keeper (the user, 2026-12-19: "fix these 2 thanks", of the first act's quests given up and not done). The one before the Shadowfell
//! ([`TRIP`]) is for the areas not set foot in, and stays as it was. The last ([`FARM`]) is made where the party is short of the level of Moonrise's
//! prison while Minthara is held there: the first act's quests not done and enemies standing are gone to for their experience, her rescue waiting on
//! it.

use super::*;

/// The journey back to the wild country for the first act's quests, made once, as soon as the pixie wards the party and the Last Light Inn is entered
/// (the inn's waypoint is where the way back leads to).
pub(crate) const QUESTS_TRIP: &str = "go back to the wild country to finish the first act's quests from the cursed lands";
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
/// The level of Moonrise's prison (`MOO_MoonriseDungeon`).
pub(crate) const PRISON_LEVEL: i64 = 8;
/// The level the prison is lowered to as the last resort: once the gate before the Shadowfell's pool has held for Minthara with every step given up taken up
/// again as often as it may be (the cursed lands' and the first act's hunts, exploring and quests, [`FARM`] included), and the party still short of
/// [`PRISON_LEVEL`]. The user, 2026-12-20: "if you really farmed through all 1-7 maps and still cannot level up then lower the moonrise prison to
/// level 7, as last resort though cause there are still act 1 and act 2 content not fully explored".
pub(crate) const PRISON_LAST_RESORT: i64 = 7;
/// The mark that the prison was lowered to [`PRISON_LAST_RESORT`], kept across runs as a one-time objective that never comes up.
pub(crate) const PRISON_LOWERED: &str = "lowered Moonrise's prison to level 7 for Minthara, all else gone over";
/// The name of the prison's area in the game's table.
pub(crate) const PRISON_AREA: &str = "MOO_MoonriseDungeon";
/// That journey, made once, from wherever in the cursed lands the party stands before it goes on to the Nightsong (a step of the line: it stops
/// there till it is made). The party comes back by the line's own way back once the first act's lands hold nothing more.
pub(in crate::play::story::walkthrough) const FARM: Objective = Objective {
    once: true,
    ..plain(FARM_TRIP, "SCL_Main_A", Goal::Travel("Blighted Village"), Done::Either(&Done::LeftLevel("SCL_Main_A"), &Done::Either(&Done::PartyLevel(PRISON_LEVEL), &DROW_SETTLED)))
};
/// Minthara's steps in Moonrise's prison, which wait for the prison's level until the journey for it was made: past that she is gone in for short
/// of it, as she would die otherwise.
pub(crate) const RESCUE: [&str; 3] = [MOONRISE_VISIT[2], MOONRISE_VISIT[3], MOONRISE_VISIT[4]];

/// The party was let into the Last Light Inn.
const INN_ENTERED: Done = Done::Flag("HAV_EnteringHaven_State_GainedAccess_07c776da-353a-9050-e9be-c42d51a99412");

/// The stretch, first of the second act's: skipped (optional) until its needs hold.
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    Objective { once: true, optional: true, needs: Some(&Done::Both(&WARDED, &INN_ENTERED)), ..plain(QUESTS_TRIP, "SCL_Main_A", Goal::Travel("Blighted Village"), Done::LeftLevel("SCL_Main_A")) },
    Objective { once: true, optional: true, needs: Some(&Done::Level(99)), ..plain(QUESTS_REOPENED, "SCL_Main_A", Goal::Hunt, Done::Level(99)) },
    Objective { once: true, optional: true, needs: Some(&Done::Level(99)), ..plain(FARM_REOPENED, "SCL_Main_A", Goal::Hunt, Done::Level(99)) },
    Objective { once: true, optional: true, needs: Some(&Done::Level(99)), ..plain(CAPTIVES_REOPENED, "SCL_Main_A", Goal::Hunt, Done::Level(99)) },
    Objective { once: true, optional: true, needs: Some(&Done::Level(99)), ..plain(PRISON_LOWERED, "SCL_Main_A", Goal::Hunt, Done::Level(99)) },
];

/// The Gauntlet's steps above the Nightsong's door are done: the door is open and the Silent Library's spear had (or the library given up).
pub(in crate::play::story::walkthrough) const STEPS_DONE: Done = Done::Both(&Done::Flag(NIGHTSONG_OPEN), &Done::Either(&HAS_SPEAR, &NO_LIBRARY));
/// The way down by the teleporter once the surface errands are done (the toll collector, the traders, the level): to the disc and the Nightsong's door. Before them
/// the party went down, 900 m up again for the toll collector and down again after it, 2026-12-19.
pub(in crate::play::story::walkthrough) const DOWN_AGAIN: Objective = Objective {
    needs: Some(&grown!("grow to level 7 for the Shadowfell", 7)),
    ..plain("go back down into the Gauntlet for the Nightsong's door", "SCL_Main_A", Goal::Use(TEMPLE_TELEPORTER), Done::Either(&Done::Near(DISC_BOUNDS, 250.0), &Done::Either(&NO_DISC, &BACK_DOWN)))
};
