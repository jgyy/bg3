//! The djinni's wheel of fortune at Rivington's circus (`Act3_WYR_Circus.txt`, `WYR_Circus_FortuneWheelWorker`), which no run had touched before the fifth: Akabi
//! rigs it with the ring in his pocket, and whoever spins it with that ring in hand wins the grand prize, for which he throws them, alone, into a jungle of Chult.
//! By the portal out of it stands the chest with Nyrulna, a trident beyond compare, and in a dead traveller's backpack lies the Band of the Mystic Scoundrel; and whoever leaves without one of its six dinosaurs having noticed them has the
//! experience of all six (the script's "peaceful resolution"), some 250 a head each for the whole party.
//!
//! The one sent arrives crouched, and goes as the Soft-Step trial is gone through: a potion of invisibility, hidden, and never where a watcher looks.

use super::{plain, Done, Goal, Objective};
use crate::play::story::walkthrough::ASTARION;

/// Akabi the djinni.
const AKABI: &str = "S_WYR_Circus_FortuneWheelWorker_21aa8a76-40ac-4d3a-881f-d6871487df6f";
/// The ring he rigs his wheel with.
const RING: &str = "S_WYR_Circus_DjinniWheelRing_f5b64ba3-3ad2-461d-a4e6-993aed1a738d";
/// The grand prize was won.
const WON: Done = Done::Flag("WYR_Circus_FortuneWheelWorker_State_WonGrandPrize_70949ccb-0be4-d4a0-86b3-421939e1b17e");
/// The portal out of the jungle.
const PORTAL: &str = "S_WYR_Jungle_Portal_21b6cd38-39b9-4369-9838-c0e4e5e7acce";
/// The chest beside it.
const CHEST: &str = "S_WYR_Jungle_TreasureChest_01_91bf2e82-e204-4610-b23a-da76b781968e";
/// The backpack of one who won here before, up on the rocks: the Band of the Mystic Scoundrel lies in it.
const BACKPACK: &str = "LOOT_GEN_Backpack_C_Posed_A_000_a4741ca2-d772-4f28-9578-07b940c2de25";
/// The dinosaurs: the sleeper in the cave, its mate, and the four that roam.
const DINOSAURS: &[&str] = &[
    "S_WYR_Jungle_Alioramus_01_b2bdcb69-3a93-4200-b64e-154f44723b71",
    "S_WYR_Jungle_Alioramus_02_5b798267-0f14-4563-885c-f7afc6798b81",
    "S_WYR_Jungle_Alioramus_03_3d73e2c7-4e52-443b-a016-2035b677c21a",
    "S_WYR_Jungle_Alioramus_04_76f78311-aa65-4108-84b6-61f5f033ac0d",
    "S_WYR_Jungle_Alioramus_05_c6df7a48-97c7-4138-9ec4-a1e2a9dbad87",
    "S_WYR_Jungle_Alioramus_Female_60a49df8-b266-40b4-bc44-2ac1ec36a7cc",
];
/// How far from the portal the jungle ends, in metres: the circus lies more than a kilometre off.
const JUNGLE: f64 = 200.0;
/// Whether the host is in the jungle.
const IN_THE_JUNGLE: Done = Done::Near(PORTAL, JUNGLE);
/// What a spin costs.
const SPIN: i64 = 500;

/// A step in the jungle: alone, the others where they are, unseen by its beasts, nothing saved in the middle of it.
const fn in_the_jungle(name: &'static str, goal: Goal, done: Done) -> Objective {
    Objective { optional: true, alone: true, apart: true, unseen: DINOSAURS, unsaved: true, stays: true, needs: Some(&IN_THE_JUNGLE), ..plain(name, "BGO_Main_A", goal, done) }
}

/// The jungle, from the backpack to the chest to the portal back: before all else of Rivington in the line, as everything there is more than a kilometre off.
pub(in crate::play::story::walkthrough) const JUNGLED: &[Objective] = &[
    in_the_jungle("search the lost traveller's backpack in the djinni's jungle", Goal::Empty(BACKPACK), Done::GivenUp("search the lost traveller's backpack in the djinni's jungle")),
    in_the_jungle("take the trident from the djinni's chest", Goal::Empty(CHEST), Done::GivenUp("take the trident from the djinni's chest")),
    in_the_jungle("go home from the djinni's jungle by its portal", Goal::Use(PORTAL), Done::Far(PORTAL, JUNGLE)),
];

/// The ring and the wheel, on the round over Rivington (`progress::rounds`).
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    Objective { optional: true, with: &[ASTARION], ..plain("pick Akabi's pocket for the djinni's ring", "BGO_Main_A", Goal::Pocket(AKABI, RING), Done::Either(&Done::Held(RING), &WON)) },
    Objective {
        optional: true,
        needs: Some(&Done::Both(&Done::Held(RING), &Done::Purse(SPIN, SPIN))),
        prefer: &["like to spin the wheel", "to spin the wheel. let's do it", "i'll spin the wheel", "can i spin again", "i just evened the odds"],
        avoid: &["cheat", "rigged", "rigging", "swindling", "do your worst", "opportunity to distract", "nothing but junk", "no thanks", "are fine - thanks"],
        ..plain("spin the djinni's wheel with the djinni's ring in hand", "BGO_Main_A", Goal::Talk(AKABI), WON)
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::dialog::{choose, Answer};

    /// The answer picked of `texts`.
    fn said<'a>(texts: &[&'a str], prefer: &[&str], avoid: &[&str]) -> &'a str {
        let offered: Vec<Answer> = texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: t.to_string() }).collect();
        choose(&offered, prefer, avoid).map_or("", |i| texts[i])
    }

    #[test]
    fn the_wheel_is_spun_and_its_owner_never_called_a_cheat() {
        let spin = &LINE[1];
        let menu = ["What kind of things can I win?", "I'd like to spin the wheel.", "Me and my 'miserable' life are fine - thanks."];
        assert_eq!(said(&menu, spin.prefer, spin.avoid), menu[1]);
        let accused = ["So did you - I just evened the odds.", "I have no idea what you're talking about.", "HOW DOES IT FEEL, SUCKER?"];
        assert_eq!(said(&accused, spin.prefer, spin.avoid), accused[0]);
    }

    #[test]
    fn nobody_is_seen_in_the_jungle() {
        assert!(JUNGLED.iter().all(|o| o.unseen.len() == 6 && o.alone && o.apart && o.optional));
    }
}
