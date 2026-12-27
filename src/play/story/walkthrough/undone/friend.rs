//! "A Familiar Face" (GLO_Origin_ShadowHeart_PostEA.txt, region "SUB - Old Friend"): Nocturne, whom Shadowheart grew up with, is quartermaster of the Cloister of Sombre Embrace. The journal
//! has the two of them met only as their talk ends, Shadowheart standing by: the party had bought from Nocturne in four campaigns without a word, and fought her with the rest.

use super::super::{plain, Done, Goal, Objective, SHADOWHEART};

/// Nocturne, Shadowheart's friend.
const NOCTURNE: &str = "S_LOW_ShadowheartFriend_2c10ff0f-d2ff-4dcb-8f8b-c6f870044f5d";
/// The two have met, whichever way Shadowheart went.
const MET: Done = Done::Either(&Done::Step("ORI_COM_ShadowHeart", "EnemyOfShar_MetNocturne"), &Done::Step("ORI_COM_ShadowHeart", "SharPath_MetNocturne"));
/// Nothing comes of it any more: Nocturne is dead, or the cloister was fought through.
const TOO_LATE: Done = Done::Either(&Done::Dead(NOCTURNE), &Done::Flag("LOW_Grotto_State_ViconiaDefeated_8e27eb4e-8d52-4966-8aa4-e658ff595097"));

/// The reunion, while the cloister is at peace. What Shadowheart is told is a friend's word; never that the two are enemies.
pub(crate) const REUNION: Objective = Objective {
    optional: true,
    with: &[SHADOWHEART],
    prefer: &["catching-up to do", "reminisce after", "up to you what happens", "what happens is your choice"],
    avoid: &["you two are enemies", "can't trust her", "shouldn't trust her", "attack"],
    ..plain("bring Shadowheart to her old friend in the cloister", "CTY_Main_A", Goal::Talk(NOCTURNE), Done::Either(&MET, &TOO_LATE))
};
