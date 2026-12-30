//! "A Familiar Face" (GLO_Origin_ShadowHeart_PostEA.txt, region "SUB - Old Friend"): Nocturne, whom Shadowheart grew up with, is quartermaster of the Cloister of Sombre Embrace. The journal
//! has the two of them met only as their talk ends, Shadowheart standing by.

use super::super::act3::IN_CLOISTER;
use super::super::{plain, Done, Goal, Objective, SHADOWHEART};

/// Nocturne, Shadowheart's friend.
const NOCTURNE: &str = "S_LOW_ShadowheartFriend_2c10ff0f-d2ff-4dcb-8f8b-c6f870044f5d";
/// The two have met, whichever way Shadowheart went, as a companion or as the hero herself, whose journal has a quest of its own for it. (Told by the companion's alone, the hero spoke with her
/// friend six times over and gave the reunion up, had as it was, 2026-12-30.)
const MET: Done = Done::Either(
    &Done::Either(&Done::Step("ORI_COM_ShadowHeart", "EnemyOfShar_MetNocturne"), &Done::Step("ORI_COM_ShadowHeart", "SharPath_MetNocturne")),
    &Done::Either(&Done::Step("ORI_Avatar_ShadowHeart", "EnemyOfShar_MetNocturne"), &Done::Step("ORI_Avatar_ShadowHeart", "SharPath_MetNocturne")),
);
/// Nothing comes of it any more: Nocturne is dead. (She lives through the cloister's fight and is no enemy after it: the fight won was taken for the end of it, and
/// she was left forty metres off in five campaigns, 2026-12-28.)
const TOO_LATE: Done = Done::Dead(NOCTURNE);

/// The reunion, once the cloister is won. What Shadowheart is told is a friend's word; never that the two are enemies.
pub(crate) const REUNION: Objective = Objective {
    optional: true,
    // (Down there only: taken up in Bhaal's temple, with the way down owed a journey still, it was given up for want of a walk, 2026-12-28.)
    needs: Some(&IN_CLOISTER),
    with: &[SHADOWHEART],
    prefer: &["catching-up to do", "reminisce after", "up to you what happens", "what happens is your choice"],
    avoid: &["you two are enemies", "can't trust her", "shouldn't trust her", "attack"],
    ..plain("bring Shadowheart to her old friend in the cloister", "CTY_Main_A", Goal::Talk(NOCTURNE), Done::Either(&MET, &TOO_LATE))
};
