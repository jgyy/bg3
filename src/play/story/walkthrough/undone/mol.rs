//! "Find Mol", which begins at the Last Light Inn after the attack on it: Mol is gone, and her four friends stand together and talk of going after her to Moonrise. Told to stay put, they have
//! the party promise to bring her home; every later step of the quest (her contract in the House of Hope, Mol herself in the Guildhall) is one of the line's already. No campaign had spoken to
//! them (the audit of all journals, 2026-12-27). Said on the last visit to the inn's traders, a few steps from where they stand. (Act2_HAV_TieflingSurvivors.txt; the dialog
//! HAV_TieflingSurvivors_KidsAfterGhoulAttack.)

use super::super::*;

/// Mattis, who keeps the children's stall at the inn: spoken to while they talk of Mol, all of them answer.
const MATTIS: &str = "S_DEN_PickpocketTrader_e1fda08b-45d4-41db-84b5-20e9931ba5af";
/// Mol was carried off in the attack.
const GONE: Done = Done::Flag("HAV_TakingIsobel_Event_MolKidnapped_1a87fee7-163a-477c-b84d-cc0fbb74dbe2");
/// The party has promised to find her.
const PROMISED: Done = Done::Flag("HAV_TieflingSurvivors_State_PromisedToSaveMol_9b927edd-a5e7-4462-bea6-ff1969c8c00f");

/// The promise that begins the quest.
pub(crate) const ASKED: Objective = Objective {
    optional: true,
    needs: Some(&GONE),
    prefer: &["you stay put - i'll bring mol home"],
    avoid: &["she's probably dead", "mol's resourceful", "nature of your bond"],
    ..plain("promise the children at Last Light to bring Mol home", "SCL_Main_A", Goal::Talk(MATTIS), Done::Either(&PROMISED, &Done::Dead(MATTIS)))
};
