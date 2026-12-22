//! "Forged in Blood and Fire" and "A Grym Fate" (Act1_UND_AdamantineForge.txt): the Adamantine Forge of Grymforge is given a mould and a
//! mithral ore, its lava valve calls Grym, the adamantine golem, who is felled without the forge's hammer (nothing harms him but while the
//! lava has him superheated: two turns; then a blunt blow does twice its harm), and with him dead the hammer strikes the ore into a mace.
//! The run left the forge unused: this is played on a branch, from before the pool to the Shadowfell, which closes the first act's lands.

use super::super::{plain, Done, Gap, Goal, Objective, LAEZEL};
use super::{Branch, Leg, BEFORE_THE_POOL};

/// Steam's own name of "Forged in Blood and Fire": something was made in the forge.
const FORGED: &str = "BG3_Quest20";
/// The mace's mould, in the ruins above the forge at (-614, 19, 283).
const MACE_MOULD: &str = "UNI_LOOT_AdamantineForge_MaceKey_000_67daa802-9d18-47b6-82d1-8232d5e665fa";
/// The mithral vein by the way to the mould, and the one by the forge.
const VEINS: [&str; 2] = ["S_UND_MithralVein_df5366a7-aa59-4104-9a1f-f744e8883f06", "S_UND_MithralVein2_ad3e65cc-7174-4ebc-8cd0-976abbe70537"];
/// A mithral ore in one of the party's packs.
const ORE_KIND: &str = "~Ore_Mithral";
/// Whether the party has ore for the crucible, or it is in there.
const ORE: Done = Done::Either(&Done::Held(ORE_KIND), &Done::Flag("UND_AdamantineForge_State_MithralMolten_778a4084-d401-4faf-8d62-4bae36a47354"));
/// Whether the party has the mould, or it is in its chamber.
const MOULD: Done = Done::Either(&Done::Held(MACE_MOULD), &Done::Flag("UND_AdamantineForge_State_InsertedKey_1cb67760-bf35-4999-a717-323a47ba6e12"));

/// The Ancient Forge's waypoint, on a terrace over the hall where Nere was shut in: no walk leads there but by two platforms and their four
/// levers, yet a step through the mists from the hall's floor does (tried 2026-12-22: from the gallery above it the terrace is out of sight).
const ANCIENT_FORGE: Gap = Gap {
    shrine: "S_UND_AdamantineForge_WaypointShrine_cf10a89f-223b-432b-acaa-549ef5c999c6",
    waypoint: "Underdark - Ancient Forge",
    from: [-626.5, 12.2, 300.0],
    spots: &[[-621.5, 18.8, 288.5], [-620.5, 18.9, 289.0]],
};

/// The branch.
pub(super) const FORGE: Branch = Branch {
    name: "forge",
    achievement: FORGED,
    from: BEFORE_THE_POOL,
    legs: &[
        Leg::Own(&[Objective { once: true, ..plain("go to Grymforge for its forge", "SCL_Main_A", Goal::Travel("Underdark - Grymforge"), Done::LeftLevel("SCL_Main_A")) }]),
        Leg::Own(&[
            Objective { optional: true, with: &[LAEZEL], ..plain("cross to the Ancient Forge's waypoint", "WLD_Main_A", Goal::Vanish(&ANCIENT_FORGE), Done::Waypoint(ANCIENT_FORGE.waypoint)) },
            Objective {
                optional: true,
                once: true,
                needs: Some(&Done::Waypoint(ANCIENT_FORGE.waypoint)),
                ..plain("go to the Ancient Forge by the map", "WLD_Main_A", Goal::Travel(ANCIENT_FORGE.waypoint), Done::Either(&Done::AllNear(ANCIENT_FORGE.shrine, 25.0), &MOULD))
            },
            Objective { optional: true, ..plain("take the mace's mould in Grymforge", "WLD_Main_A", Goal::Take(MACE_MOULD), MOULD) },
            Objective { optional: true, ..plain("strike ore from the vein by the mould", "WLD_Main_A", Goal::Attack(VEINS[0]), Done::Either(&ORE, &Done::Destroyed(VEINS[0]))) },
            Objective { optional: true, needs: Some(&Done::Destroyed(VEINS[0])), ..plain("pick up the ore of the vein by the mould", "WLD_Main_A", Goal::Take(ORE_KIND), ORE) },
            Objective { optional: true, ..plain("strike ore from the vein by the forge", "WLD_Main_A", Goal::Attack(VEINS[1]), Done::Either(&ORE, &Done::Destroyed(VEINS[1]))) },
            Objective { optional: true, needs: Some(&Done::Destroyed(VEINS[1])), ..plain("pick up the ore of the vein by the forge", "WLD_Main_A", Goal::Take(ORE_KIND), ORE) },
            Objective { optional: true, needs: Some(&ORE), ..plain("work the Adamantine Forge", "WLD_Main_A", Goal::Forge, Done::Had(FORGED)) },
        ]),
    ],
    says: &[],
    spares: &[],
};
