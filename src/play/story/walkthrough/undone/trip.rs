//! The one journey back from the cursed lands for the quests of the first act that no campaign had ended, made once the party is of the eighth level and before the Shadowfell shuts the way:
//! "Find the Mushroom Picker" (Act1_UND_MushroomHunter.txt), "Search the Cellar"'s tome (the steps of `act1::side::cellar`, taken up again for it) and the mind flayer Omeluum's errand.
//!
//! Baelen stands in a hollow full of bibberbang north of the Sussur tree, with no wits left and his pack out of his reach: the scroll in it takes him home. Whoever walks in sets off the
//! mushrooms and their fumes kill him, at four hit points. So the host goes down off the rim alone, steps through the mists from the field's edge into the clearing where the pack lies, and
//! throws it over to him (a Strength check of 10). His wife Derryth, at the myconids', is told of it.

use super::super::act1::side::forge::{BEATS_ELEMENTAL, TAKES_AMULET, TAKES_MACE};
use super::super::act1::side::underdark::{BAELEN, DERRYTH};
use super::super::act2::{CAPTIVES_OUT, IN_THE_SHADOWFELL};
use super::super::*;
use crate::play::story::gear::forge::TO_THE_CAVE;
use crate::play::story::strikes::gap::OVER_LAVA;
use crate::play::Player;

/// The journey back.
pub(crate) const BACK_FOR_QUESTS: &str = "go back to the Underdark for the first act's last quests";
/// Baelen's pack, two scrolls of Misty Step in it.
const PACK: &str = "S_UND_MushroomHunter_Backpack_152dcb1d-1906-4f6c-aa9c-014dc0c289fa";
/// Where the pack comes down by him (the story's own spot for it, 2 m from him, on ground where no mushroom stands).
const LANDING: &str = "S_UND_MushroomHunter_BackpackLandingSpot_8073ab00-71a7-40e0-9756-c8f344574811";
/// Whence the throw goes clear of every mushroom: from where the pack lies, the cap of one is in the way.
const CLEAR_STAND: crate::bridge::osi::Pos = [-29.0, 24.6, -62.0];
/// Where he waits for whoever saved him, at the field's edge.
const WAITS: &str = "S_UND_MushroomHunter_WaitingPosition_518a7b72-ea89-4654-a44e-55513c962de5";
/// He is home with his wife.
const IN_THE_VILLAGE: Done = Done::Flag("UND_MushroomHunter_State_InVillage_b9b27a52-e27b-481f-b483-8fcb95ff2f65");
/// He stands there or is home: no mushroom that bursts reaches him any more. Or he is dead.
const OUT_OF_IT: Done = Done::Either(&Done::Dead(BAELEN), &Done::Both(&SAVED, &Done::Either(&IN_THE_VILLAGE, &Done::Laid(BAELEN, WAITS, 5.5))));
/// Baelen is out of the field.
const SAVED: Done = Done::Flag("UND_MushroomHunter_State_Saved_cd1f8012-322b-4135-bb40-54580bf5cea1");
/// Nothing is to be done for him any more: he is saved, or dead.
const SETTLED: Done = Done::Either(&SAVED, &Done::Dead(BAELEN));
/// The way into the clearing his pack lies in, from the edge of the field where he runs to safety: 13 m through the mists, no mushroom within 2.5 m of where one comes out.
const INTO_THE_CLEARING: Gap =
    Gap { shrine: PACK, waypoint: "", from: [-22.3, 25.1, -79.0], stone: None, spots: &[[-27.0, 24.5, -66.4], [-26.0, 24.5, -66.9], [-28.0, 25.1, -65.0], [-25.0, 24.5, -66.4]] };

/// When it is made: by a party that can stand the fumes, once Moonrise's captives are out of their cells or past help, and only where a quest of the wild country is still open with a step to be
/// taken there. (With nothing owed it went from Moonrise's docks to the Underdark, on to the Mountain Pass and back, two and a half minutes for nothing, the captives still in their cells, 2026-12-29.)
const WORTH_IT: Done = Done::Both(&Done::PartyLevel(8), &Done::Both(&CAPTIVES_OUT, &Done::Owed("WLD_Main_A")));

/// The journey, by the map.
pub(crate) const JOURNEY: &[Objective] = &[Objective {
    once: true,
    optional: true,
    needs: Some(&WORTH_IT),
    ..plain(BACK_FOR_QUESTS, "SCL_Main_A", Goal::Travel("Underdark - Sussur Tree"), Done::Either(&Done::LeftLevel("SCL_Main_A"), &Done::Flag(IN_THE_SHADOWFELL)))
}];

/// Baelen's rescue: on the journey, or by a campaign that comes by the field with a party that can stand the fumes.
pub(crate) const RESCUE: &[Objective] = &[
    Objective {
        optional: true,
        alone: true,
        with: &[LAEZEL],
        needs: Some(&Done::PartyLevel(6)),
        ..plain("step through the mists to Baelen's pack", "WLD_Main_A", Goal::Vanish(&INTO_THE_CLEARING), Done::Either(&Done::Held(PACK), &SETTLED))
    },
    // (Not handed over: whoever walks to him sets the mushrooms off, and he is dead of it. And stood still for till he waits at the field's edge: the host set out while he read his scroll,
    // and he died of the mushrooms burst on the way, 2026-12-27 13:51.)
    Objective {
        optional: true,
        alone: true,
        needs: Some(&Done::Either(&Done::Held(PACK), &Done::Near(LANDING, 12.0))),
        ..plain("throw Baelen his pack", "WLD_Main_A", Goal::Throw(PACK, LANDING, CLEAR_STAND), OUT_OF_IT)
    },
    Objective {
        optional: true,
        needs: Some(&SAVED),
        prefer: &["i went to quite some effort", "you owe me", "i met derryth"],
        avoid: &["attack", "leave"],
        ..plain(
            "hear Baelen's thanks at the field's edge",
            "WLD_Main_A",
            Goal::Talk(BAELEN),
            Done::Either(&Done::Dead(BAELEN), &Done::Either(&Done::Step("UND_MushroomHunter", "TalkedToBaelen"), &IN_THE_VILLAGE)),
        )
    },
    // (Told once he is home with her: at the myconids' before him, she had her husband "out there" still, and the talk was had for nothing, 2026-12-27.)
    Objective {
        optional: true,
        needs: Some(&IN_THE_VILLAGE),
        prefer: &["i freed baelen", "useless old man", "freed", "he should be back"],
        avoid: &["attack", "died", "dead"],
        ..plain("tell Derryth that Baelen is free", "WLD_Main_A", Goal::Talk(DERRYTH), Done::Either(&Done::Step("UND_MushroomHunter", "ReportedToDerryth_BaelenIsAlive"), &Done::Dead(DERRYTH)))
    },
];

/// The steps given up before the party left the first act's lands: the scholar Blurg's, who was asked for his wares and never told of the tadpole, without which Omeluum is not met again under
/// Baldur's Gate ("Save Omeluum"); the blooms that give the Arcane Tower its power, whose mushrooms Omeluum asks for; and the tome's in the necromancer's cellar, the spiders' matriarch only
/// just dead then: the amethyst that opens it lies in her den.
const AGAIN: [&str; 7] = [
    "have Blurg send for Omeluum, the mind flayer of the Society",
    "take a Sussur bloom from the Arcane Tower's garden",
    "take the other Sussur bloom from the Arcane Tower's garden",
    "take the dark amethyst from the Matriarch's den",
    "take the Necromancy of Thay from its altar in the lab",
    "read the Necromancy of Thay with the dark amethyst",
    "read the Necromancy of Thay to its last page",
];

/// What a campaign that went down short of the first act's end still finds to do there beside the steps it never gave up, on the journey made for it at once (see [`act2::ACT_ONE_FIRST`]): the
/// monk's amulet, whose elemental beat a party not rested yet, what the forge cast, and the best equipment left. (All that was given up is not taken up again: most of it is over, a lever that
/// answers once, a body searched, a trader seen, and each was a walk for nothing.)
const OPEN_YET: [&str; 7] =
    [TO_THE_CAVE, OVER_LAVA, BEATS_ELEMENTAL, TAKES_AMULET, TAKES_MACE, "fetch the best equipment left in the wild country", "fetch the best equipment left about the monastery"];

/// Takes up again for that journey what is open there yet ([`OPEN_YET`]), and neither the exploring nor the hunts ("check what quests is not done in act 1 faster finish it dont just roam
/// around", the user, 2026-12-31); how many steps it was.
pub(crate) fn whole(player: &mut Player) -> usize {
    let mut reopened = 0;
    for m in MAIN_LINE.iter().filter(|m| matches!(m.level, "WLD_Main_A" | "CRE_Main_A") && !m.once && OPEN_YET.contains(&m.name)) {
        player.story.fruitless.remove(m.name);
        super::super::gone::go_again(player, m.name);
        reopened += usize::from(player.story.given_up.remove(m.name).is_some());
    }
    player.story.loot.locks.look_again();
    player.travel.chart.let_all_go(false);
    player.travel.forget_ways();
    reopened
}

/// A save was loaded: Baelen's rescue is taken up again, whatever came of it in the game left behind (he stands there alive once more, and it stayed given up all the same, 2026-12-27).
pub(crate) fn rewound(player: &mut Player) {
    for o in RESCUE {
        player.story.given_up.remove(o.name);
        player.story.fruitless.remove(o.name);
    }
}

/// The journey is set out on: what it is made for is taken up again.
pub(crate) fn taken_up(player: &mut Player, o: &Objective) {
    if o.name == BACK_FOR_QUESTS {
        for name in AGAIN.iter().copied().chain(RESCUE.iter().map(|o| o.name)) {
            player.story.given_up.remove(name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_journey_takes_up_again_is_of_the_line() {
        assert!(AGAIN.iter().chain(&OPEN_YET[..6]).all(|name| MAIN_LINE.iter().any(|o| o.name == *name && o.level == "WLD_Main_A")));
        let at = |name: &str| MAIN_LINE.iter().position(|o| o.name == name).unwrap_or_else(|| panic!("no step {name}"));
        assert!(at(RESCUE[0].name) < at(RESCUE[1].name) && at(RESCUE[2].name) < at("take the road to the Mountain Pass"));
        assert!(at(BACK_FOR_QUESTS) < at("step into the pool to the Shadowfell"), "the way back is shut by it");
    }
}
