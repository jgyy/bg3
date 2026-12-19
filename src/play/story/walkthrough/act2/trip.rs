//! The journey back to the first act's lands made early, for the quests they still hold: the cave-in over Nere, Sovereign Spaw's refuge, the Arcane Tower,
//! the crèche's keeper (the user, 2026-12-19: "fix these 2 thanks", of the first act's quests given up and not done). The one before the Shadowfell
//! ([`TRIP`]) is for the areas not set foot in, and stays as it was.

use super::*;

/// The journey back to the wild country for the first act's quests, made once, as soon as the pixie wards the party and the Last Light Inn is entered
/// (the inn's waypoint is where the way back leads to).
pub(crate) const QUESTS_TRIP: &str = "go back to the wild country to finish the first act's quests from the cursed lands";
/// The mark that the quests given up were taken up again for that journey, kept across runs as a one-time objective that never comes up.
pub(crate) const QUESTS_REOPENED: &str = "took up the first act's quests given up again, from the cursed lands";
/// The party was let into the Last Light Inn.
const INN_ENTERED: Done = Done::Flag("HAV_EnteringHaven_State_GainedAccess_07c776da-353a-9050-e9be-c42d51a99412");

/// The stretch, first of the second act's: skipped (optional) until its needs hold.
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    Objective { once: true, optional: true, needs: Some(&Done::Both(&WARDED, &INN_ENTERED)), ..plain(QUESTS_TRIP, "SCL_Main_A", Goal::Travel("Blighted Village"), Done::LeftLevel("SCL_Main_A")) },
    Objective { once: true, optional: true, needs: Some(&Done::Level(99)), ..plain(QUESTS_REOPENED, "SCL_Main_A", Goal::Hunt, Done::Level(99)) },
];

/// The Gauntlet's steps above the Nightsong's door are done: the door is open and the Silent Library's spear had (or the library given up).
pub(in crate::play::story::walkthrough) const STEPS_DONE: Done = Done::Both(&Done::Flag(NIGHTSONG_OPEN), &Done::Either(&HAS_SPEAR, &NO_LIBRARY));
/// The way down by the teleporter once the surface errands are done (the toll collector, the traders, the level): to the disc and the Nightsong's door. Before them
/// the party went down, 900 m up again for the toll collector and down again after it, 2026-12-19.
pub(in crate::play::story::walkthrough) const DOWN_AGAIN: Objective = Objective {
    needs: Some(&grown!("grow to level 7 for the Shadowfell", 7)),
    ..plain("go back down into the Gauntlet for the Nightsong's door", "SCL_Main_A", Goal::Use(TEMPLE_TELEPORTER), Done::Either(&Done::Near(DISC_BOUNDS, 250.0), &Done::Either(&NO_DISC, &BACK_DOWN)))
};
