//! "Forged in Blood and Fire" and "A Grym Fate" (Act1_UND_AdamantineForge.txt): the Adamantine Forge of Grymforge is given a mould and a
//! mithral ore, its lava valve calls Grym, the adamantine golem, who is felled without the forge's hammer (nothing harms him but while the
//! lava has him superheated: two turns; then a blunt blow does twice its harm), and with him dead the hammer strikes the ore into a mace.
//! The run left the forge unused: this is played on a branch, from before the pool to the Shadowfell, which closes the first act's lands.

use super::super::{plain, Done, Gap, Goal, Ground, Objective, LAEZEL};
use super::{Branch, Leg, BEFORE_THE_POOL, THE_POOL};
use crate::play::story::gear::forge::GRYM;
use crate::play::story::walkthrough::act1::side::underdark::GLUT_FOLLOWS;

/// Steam's own name of "Forged in Blood and Fire": something was made in the forge.
const FORGED: &str = "BG3_Quest20";
/// The mace's mould, in the ruins above the forge at (-614, 19, 283).
pub(in crate::play::story::walkthrough) const MACE_MOULD: &str = "UNI_LOOT_AdamantineForge_MaceKey_000_67daa802-9d18-47b6-82d1-8232d5e665fa";
/// The mithral vein by the way to the mould, and the one by the forge.
pub(in crate::play::story::walkthrough) const VEINS: [&str; 2] = ["S_UND_MithralVein_df5366a7-aa59-4104-9a1f-f744e8883f06", "S_UND_MithralVein2_ad3e65cc-7174-4ebc-8cd0-976abbe70537"];
/// A mithral ore in one of the party's packs.
pub(in crate::play::story::walkthrough) const ORE_KIND: &str = "~Ore_Mithral";
/// Whether the party has ore for the crucible, or it is in there.
pub(in crate::play::story::walkthrough) const ORE: Done = Done::Either(&Done::Held(ORE_KIND), &Done::Flag("UND_AdamantineForge_State_MithralMolten_778a4084-d401-4faf-8d62-4bae36a47354"));
/// Whether the party has the mould, or it is in its chamber.
pub(in crate::play::story::walkthrough) const MOULD: Done = Done::Either(&Done::Held(MACE_MOULD), &Done::Flag("UND_AdamantineForge_State_InsertedKey_1cb67760-bf35-4999-a717-323a47ba6e12"));

/// The Ancient Forge's waypoint, on a terrace over the hall where Nere was shut in: no walk leads there but by two platforms and their four
/// levers, yet a step through the mists does (tried 2026-12-22: from the gallery above it the terrace is out of sight). Lava runs between the hall
/// and the terrace, and Wyll, sent to the spot in the midst of it the step was made from that day, burnt to death there. It is made from the dry
/// bank between its two arms, which is a jump of 5.4 m from the hall for whoever has the strength (every spot here lies a metre and more off the lava).
pub(in crate::play::story::walkthrough) const ANCIENT_FORGE: Gap = Gap {
    shrine: "S_UND_AdamantineForge_WaypointShrine_cf10a89f-223b-432b-acaa-549ef5c999c6",
    waypoint: "Underdark - Ancient Forge",
    from: [-621.25, 14.7, 312.75],
    // (The terrace's western edge first, from the bank's south-west: from where one lands the shrine is out of sight.)
    stone: Some(([-619.75, 14.7, 310.25], [-617.75, 14.95, 305.25], &[[-620.25, 14.75, 300.75], [-621.25, 14.75, 301.25], [-619.75, 14.75, 301.25], [-618.75, 14.75, 302.25]])),
    spots: &[[-620.75, 18.88, 288.75], [-621.25, 18.8, 288.75], [-611.75, 18.34, 293.75], [-610.75, 18.34, 294.75]],
};

/// How near its shrine the party is at the forge, in metres: the hall across the lava lies no more than seventeen off it.
pub(in crate::play::story::walkthrough) const BY_IT: f64 = 12.0;

/// The branch.
pub(super) const FORGE: Branch = Branch {
    name: "forge",
    achievement: FORGED,
    from: BEFORE_THE_POOL,
    begins: THE_POOL,
    legs: &[
        Leg::Own(&[Objective { once: true, ..plain("go to Grymforge for its forge", "SCL_Main_A", Goal::Travel("Underdark - Grymforge"), Done::LeftLevel("SCL_Main_A")) }]),
        Leg::Own(&[
            Objective { optional: true, with: &[LAEZEL], ..plain("cross to the Ancient Forge's waypoint", "WLD_Main_A", Goal::Vanish(&ANCIENT_FORGE), Done::Waypoint(ANCIENT_FORGE.waypoint)) },
            Objective {
                optional: true,
                once: true,
                needs: Some(&Done::Waypoint(ANCIENT_FORGE.waypoint)),
                ..plain("go to the Ancient Forge by the map", "WLD_Main_A", Goal::Travel(ANCIENT_FORGE.waypoint), Done::Either(&Done::AllNear(ANCIENT_FORGE.shrine, BY_IT), &MOULD))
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

/// The level a branch that comes here for experience grows to.
const GROWN: Done = Done::PartyLevel(6);
/// Whether Grym is beaten, or the party has grown enough without him.
const GRYM_OR_GROWN: Done = Done::Either(&Done::Dead(GRYM), &GROWN);

/// The same forge for the experience it holds, for a branch whose party is still to grow: Grym is a boss of the tenth level and worth 875 of the 6,500
/// between the fifth level and the sixth (`ExperienceRewards.lsx`), the elemental and the mephits of the lava about him some hundreds more, where a
/// day's walking for the last side matters above ground brought a few dozen (2026-12-22).
pub(super) const GROWTH: &[Objective] = &[
    // (Not while Glut goes with the party, who will not have it leave the Underdark and speaks up against the journey.)
    Objective {
        optional: true,
        with: &[LAEZEL],
        needs: Some(&Done::Unset(GLUT_FOLLOWS)),
        ..plain("cross to the Ancient Forge's waypoint to grow", "WLD_Main_A", Goal::Vanish(&ANCIENT_FORGE), Done::Either(&Done::Waypoint(ANCIENT_FORGE.waypoint), &GROWN))
    },
    Objective {
        optional: true,
        once: true,
        needs: Some(&Done::Waypoint(ANCIENT_FORGE.waypoint)),
        ..plain("go to the Ancient Forge by the map to grow", "WLD_Main_A", Goal::Travel(ANCIENT_FORGE.waypoint), Done::Either(&Done::AllNear(ANCIENT_FORGE.shrine, BY_IT), &GRYM_OR_GROWN))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Waypoint(ANCIENT_FORGE.waypoint)),
        ground: Ground::Around(ANCIENT_FORGE.shrine, 130.0),
        ..plain("hunt about the Ancient Forge", "WLD_Main_A", Goal::Hunt, GROWN)
    },
    Objective {
        optional: true,
        needs: Some(&Done::Waypoint(ANCIENT_FORGE.waypoint)),
        ..plain("take the mace's mould to call Grym with", "WLD_Main_A", Goal::Take(MACE_MOULD), Done::Either(&MOULD, &GRYM_OR_GROWN))
    },
    Objective {
        optional: true,
        needs: Some(&MOULD),
        ..plain("strike the ore to call Grym with from the vein by the mould", "WLD_Main_A", Goal::Attack(VEINS[0]), Done::Either(&Done::Either(&ORE, &Done::Destroyed(VEINS[0])), &GRYM_OR_GROWN))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Destroyed(VEINS[0])),
        ..plain("pick up the ore to call Grym with by the mould", "WLD_Main_A", Goal::Take(ORE_KIND), Done::Either(&ORE, &GRYM_OR_GROWN))
    },
    Objective {
        optional: true,
        needs: Some(&MOULD),
        ..plain("strike the ore to call Grym with from the vein by the forge", "WLD_Main_A", Goal::Attack(VEINS[1]), Done::Either(&Done::Either(&ORE, &Done::Destroyed(VEINS[1])), &GRYM_OR_GROWN))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Destroyed(VEINS[1])),
        ..plain("pick up the ore to call Grym with by the forge", "WLD_Main_A", Goal::Take(ORE_KIND), Done::Either(&ORE, &GRYM_OR_GROWN))
    },
    Objective { optional: true, rested: true, needs: Some(&Done::Both(&MOULD, &ORE)), ..plain("call Grym at the Adamantine Forge and beat him", "WLD_Main_A", Goal::Forge, GRYM_OR_GROWN) },
    // (The hammer that felled him struck the ore as well: the journal pays 120 for taking the mace.)
    Objective {
        optional: true,
        needs: Some(&Done::Dead(GRYM)),
        ..plain("take what was cast at the Adamantine Forge", "WLD_Main_A", Goal::Forge, Done::Either(&Done::Step("UND_AdamantineForge", "ItemPickedUp"), &GROWN))
    },
];
