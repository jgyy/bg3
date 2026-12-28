//! "Finish the Masterwork Weapon" (Act1_FOR_IncompleteMasterwork.txt): the Blighted Village's smith died over it, his journal and his apprentice's plans lie in his house and its cellar
//! (`after::C1`), and what they lack is the bark of the great Sussur tree in the Underdark.
//!
//! With the bark in the party's packs the cellar's furnace is lit and blown hot, takes the bark, and makes of a plain dagger, sickle or greatsword its masterwork (`gear::forge::smith`, by the
//! game's own Combine window). No run had done it till the audit of 2026-12-28: the window was held to be beyond the bot. It is to be done before the party leaves the first act's lands.

use super::super::*;
use super::after::{DEPTHS_WIDE, WELL_EXIT};

/// The bark on the great tree, some twelve metres up its roots.
const SUSSUR_BARK: &str = "S_UND_SussurBark_ec9aee1d-4965-4620-a81a-a05ccefd8b05";
/// A plain greatsword in the spiders' depths under the village: the one thing the furnace takes that is sure to be had, whatever the party has sold.
const PLAIN_BLADE: &str = "S_FOR_Bottomless_Greatsword_abd9f395-5451-49ed-bbbb-4f167ccd24d4";
/// The smith's furnace and its bellows, with the flags set on the furnace as it is lit and as it comes to heat, and what it makes a masterwork of.
const FURNACE: Smithy = Smithy {
    furnace: ("S_FOR_MasterworkForge_8515bf4e-40eb-460b-a48e-9d48cec16379", "FOR_IncompleteMasterwork_State_FurnaceFirstStage_06d90851-37f8-47bb-9543-e0d33c8929df"),
    bellows: ("S_FOR_MasterworkBellow_e014b6d1-f0f4-415f-9a9c-a22922f512f6", "FOR_IncompleteMasterwork_State_FurnaceSecondStage_5682443b-4907-4fe5-acbd-67ef89a35388"),
    bark: SUSSUR_BARK,
    barked: "FurnaceWithBark",
    weapons: &["WPN_Greatsword", "WPN_Dagger", "WPN_Sickle"],
};

/// The journal's name for the quest.
const QUEST: &str = "FOR_IncompleteMasterwork";
/// A masterwork is made, of whichever of the three.
const MADE: Done = Done::Either(&Done::Step(QUEST, "ObtainedGreatsword"), &Done::Either(&Done::Step(QUEST, "ObtainedDagger"), &Done::Step(QUEST, "ObtainedSickle")));
/// The bark was had, though it is in the furnace by now: the journal's entries of it.
const BARK_HAD: Done = Done::Either(&Done::Held(SUSSUR_BARK), &Done::Either(&Done::Step(QUEST, "FindSussurBark"), &Done::Step(QUEST, "FoundSussurBarkBeforePlans")));

/// The step that brings the bark.
pub(crate) const BARK_TAKEN: &str = "take the bark of the Underdark's great Sussur tree";
/// The step that ends the quest.
pub(crate) const FORGED: &str = "forge the masterwork weapon at the dead smith's furnace";

/// The blade, taken while the party is in the depths for their spiders.
pub(crate) const BLADE: Objective = Objective {
    optional: true,
    needs: Some(&Done::Near(WELL_EXIT, DEPTHS_WIDE)),
    ..plain("take the plain greatsword from the spiders' depths", "WLD_Main_A", Goal::Take(PLAIN_BLADE), Done::Either(&Done::Held(PLAIN_BLADE), &MADE))
};

/// The bark, on the round of the Underdark.
pub(crate) const BARK: &[Objective] = &[Objective { optional: true, ..plain(BARK_TAKEN, "WLD_Main_A", Goal::Take(SUSSUR_BARK), Done::Either(&BARK_HAD, &MADE)) }];

/// The forging, once the party comes back up with the bark.
pub(crate) const LINE: &[Objective] = &[Objective { optional: true, needs: Some(&BARK_HAD), ..plain(FORGED, "WLD_Main_A", Goal::Smith(&FURNACE), MADE) }];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bark_and_the_blade_are_had_before_the_forging() {
        let at = |name: &str| MAIN_LINE.iter().position(|o| o.name == name).unwrap_or_else(|| panic!("no step {name}"));
        assert!(at(BLADE.name) < at(FORGED) && at(BARK_TAKEN) < at(FORGED) && at("take the masterwork cellar's key") < at(FORGED));
        assert!(at(FORGED) < at("take the road to the Mountain Pass"), "the way on ends the quest");
        assert!(needed(PLAIN_BLADE) && needed(SUSSUR_BARK), "neither is sold on the way");
    }
}
