//! Where everything is touched: the prologue's ship, which nothing leads back to once it has crashed. Every thing of the story on
//! it that may hold something or do something is used once (corpses, jars, levers, chests, strange loot), and whatever can be carried is
//! picked up. Left alone is what gives nothing for the walk and the wait (chairs to sit on, pods, signs, the lift the walks take by themselves,
//! and what is in the pack already: twenty of the forty things tried there on 2026-12-24, "be more efficient in it", the user), and what hurts or ends the prologue: the helm (using it crashes the ship), the brine pool and the explosive devices,
//! the acid maw, the mind-drain machine's lever that kills its captives and the one that makes a mind flayer of a captive (those that free
//! them and set them on the party are the walkthrough's), and what is no thing to a hand (helpers, points and effects).

use std::time::{Duration, Instant};

use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::story::walkthrough::MAIN_LINE;
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.touch");

/// How long the party stands by what none of it has noticed before it is left, in the game's time: the game throws for each of them as they come near.
const LOOKS: Duration = Duration::from_secs(8);

/// Somebody's locks that nobody minds picked, by their names: the sewers' door into the Guildhall, "No Entry - No Exit" (bg3.wiki, "Guildhall": there are no repercussions to picking it, nor to
/// going by it either way). Not the double doors near it, of Nine-Fingers' own room: those are hers.
const NOBODY_MINDS: [&str; 1] = ["S_Door_GuildHallBackway_fe16d8f0-d05b-4d48-a1cf-a567f85c2f5d"];

/// Whether nobody minds the lock of `what` picked, though it is somebody's.
pub(super) fn nobody_minds(what: &str) -> bool {
    NOBODY_MINDS.contains(&what)
}

/// Whether `what` is hidden from the party still: a lever behind a loose brick, a mound, a hatch under straw. The step while one of them may notice it yet, or as `name` is given up for it;
/// None where it is there for all to see. (Every such thing the guides tell of was used whether or not anybody had noticed it, which no player's hand can do, 2026-12-29.)
pub(crate) fn unnoticed(player: &mut Player, what: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    if !player.bridge.is("IsInvisible", what)? {
        player.story.loot.finds.looked_for = None;
        return Ok(None);
    }
    let since = player.story.loot.finds.looked_for.as_ref().filter(|(of, _)| of == what).map_or_else(Instant::now, |(_, since)| *since);
    if since.elapsed() < LOOKS.div_f64(player.speed.max(1.0)) {
        player.story.loot.finds.looked_for = Some((what.to_string(), since));
        return Ok(Some(Step::Waited(format!("{name}: looking about for what is hidden there"))));
    }
    log_info!(LOG, "{name}: nobody of the party notices {what}: given up");
    player.story.loot.finds.looked_for = None;
    if let Some(o) = MAIN_LINE.iter().find(|o| o.name == name) {
        player.story.give_up(o.name);
    }
    Ok(Some(Step::Acted(format!("gave up on {name}"))))
}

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
