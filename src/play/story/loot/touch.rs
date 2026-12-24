//! Where everything is touched: the prologue's ship, which nothing leads back to once it has crashed. Every thing of the story on
//! it that may hold something or do something is used once (corpses, jars, levers, chests, strange loot), and whatever can be carried is
//! picked up. Left alone is what gives nothing for the walk and the wait (chairs to sit on, pods, signs, the lift the walks take by themselves,
//! and what is in the pack already: twenty of the forty things tried there on 2026-12-24, "be more efficient in it", the user), and what hurts or ends the prologue: the helm (using it crashes the ship), the brine pool and the explosive devices,
//! the acid maw, the mind-drain machine's lever that kills its captives and the one that makes a mind flayer of a captive (those that free
//! them and set them on the party are the walkthrough's), and what is no thing to a hand (helpers, points and effects).

/// The level where everything is touched.
const SHIP: &str = "TUT_Avernus_C";
/// What the names of its things that are used begin with (or hold).
const TOUCHED: [&str; 6] = ["s_tut_", "loot_mf_", "s_chest", "s_backpack", "s_low_mindflayerchest", "puz_mf_nautiloid_mind_draining"];
/// What is left alone whatever it begins with.
const NOT_TOUCHED: [&str; 32] = [
    "chair",
    "playerpod",
    "laezelpod",
    "corpsepod",
    "chamber_pod",
    "_sign_",
    "elevator",
    "lab_book",
    "restingstation",
    "loosebulb",
    // (A door is opened by the walks that need it: "used" when it stood open, it shut, and the walk beyond it was refused and every
    // room past it left unseen, 2026-12-17.)
    "door",
    "helm",
    "brinepool",
    "explosive",
    "contraption",
    "acidmaw",
    "transformpod",
    "transformchamber_lever_001",
    "transformchamber_lever_002",
    "transformchamber_lever_005",
    // (Shadowheart's pod's console is the walkthrough's: poked in passing, a roll lost on it would lock it for good.)
    "podlock",
    "helper",
    "point",
    "blocker",
    "speaker",
    "firerain",
    "dragon",
    "cine_",
    "stalkbulb",
    "tentacle",
    "rubble",
    "trigger",
];

/// Whether everything on `level` is touched.
pub(crate) fn everything_on(level: &str) -> bool {
    level == SHIP
}

/// Whether the thing named `name` is one used on such a level.
pub(crate) fn touched(name: &str) -> bool {
    let name = name.to_lowercase();
    TOUCHED.iter().any(|t| name.starts_with(t)) && !NOT_TOUCHED.iter().any(|n| name.contains(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ships_things_are_touched_and_what_hurts_or_ends_it_is_not() {
        for yes in ["S_TUT_Start_Corpse_001", "S_TUT_TransformChamber_Lever_003", "S_TUT_Lab_AdventurerBrainJar", "LOOT_MF_StrangeLoot_A_005", "S_Chest_Potions", "S_LOW_MindFlayerChest"] {
            assert!(touched(yes), "{yes}");
        }
        for no in [
            "S_TUT_Helm_ControlPanel",
            "S_TUT_PlayerPod_003",
            "S_TUT_MindflayerRoom_Chair_005",
            "S_TUT_TransformChamber_Sign_005",
            "S_TUT_Misc_Elevator002_UpLever",
            "S_TUT_Lab_Book_002",
            "LOOT_GEM_Onyx_A",
            "WPN_HUM_Battleaxe_A",
            "S_TUT_Helm_Door_001",
            "S_TUT_Start_Door_004",
            "S_TUT_Start_Brinepool",
            "PUZ_MF_Explosive_Contraption_A",
            "S_TUT_Lab_AcidMaw",
            "S_TUT_TransformChamber_Lever_001",
            "S_TUT_TransformChamber_Lever_002",
            "S_TUT_TransformChamber_Lever_005",
            "S_TUT_TransformChamber_PodLock",
            "S_TUT_UpperDeck_FireRainHelper",
            "FUR_MF_Chair_A",
            "DEC_MF_Brain_Jar_C",
            "Quest_CMB_StalkBulb",
        ] {
            assert!(!touched(no), "{no}");
        }
        assert!(everything_on("TUT_Avernus_C") && !everything_on("WLD_Main_A"));
    }
}
