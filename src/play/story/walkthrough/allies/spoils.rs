//! What the dead wizard Lorroakan kept on the lowest floor of Ramazith's Tower: the staff Markoheshkir and the Robe of the Weave, each under a globe no hand reaches through, with a lever
//! before it that nobody sees. The way down is the button "Below" of the middle floor (`chart::passages`, `STORY_WAYS`), to which the floating furniture leads; the levers show to one
//! under the spell that sees the unseen, whose scroll lies in Lady Jannath's estate, and each is an Arcana check of 20: whoever fails it is shot at by the statue and has no second try, so
//! that one after another of the party uses it, the cleverest first (bg3.wiki, Ramazith's Tower). In no run had the party come down there: the audit of the unseen ground, 2026-12-27.

use super::super::*;
use super::LORROAKAN_DEAD;
use crate::play::story::chart::TOWER_ABOVE;

/// The scroll of the spell that sees the unseen, in Lady Jannath's estate.
const SCROLL: &str = "S_LOW_OskarsBeloved_Scroll_SeeInvisibility_001_24d6b908-de71-41bb-935a-d1b7896bb09f";
/// The spell's status, on whoever reads it.
const SEES: &str = "SEE_INVISIBILITY";
/// The staff and the robe.
const TREASURES: [&str; 2] = ["S_LOW_MagicItemRamazith_000_7a15ab31-e722-4ce0-8f1c-907025e3bef0", "S_LOW_MagicItemRamazith_001_8ed5daac-b55f-40df-938c-34dc189101ad"];
/// The levers before them.
const LEVERS: [&str; 2] = ["S_LOW_MagicItemRamazith_Lever_000_c24e48f1-a1c8-497c-9f76-a312024c293d", "S_LOW_MagicItemRamazith_Lever_001_f4792dc6-f5bc-4b95-9d19-540d82a868b3"];
/// The globe over the staff is gone.
const STAFF_BARE: Done = Done::Gone("S_LOW_MagicItemRamazith_Barrier_000_62b8513b-2e9f-405e-8f7e-7ea590a1e93c");
/// The globe over the robe is gone.
const ROBE_BARE: Done = Done::Gone("S_LOW_MagicItemRamazith_Barrier_001_1c250ae9-3ea6-43f8-b0a9-33da13d8c2f0");
/// The party stands on the tower's lowest floor.
const BELOW: Done = Done::Near(TOWER_ABOVE, 20.0);
/// Somebody of the party sees the unseen there.
const SEEING: Done =
    Done::Both(&BELOW, &Done::Either(&Done::Either(&Done::Status(SEES, LAEZEL), &Done::Status(SEES, GALE)), &Done::Either(&Done::Status(SEES, SHADOWHEART), &Done::Status(SEES, ASTARION))));

/// What is done there, in order, once the wizard is dead (the party leaves by the map).
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    Objective {
        optional: true,
        unwatched: true,
        needs: Some(&Done::Flag(LORROAKAN_DEAD)),
        ..plain("take the scroll that shows the unseen from the Jannath estate", "CTY_Main_A", Goal::Take(SCROLL), Done::Either(&Done::Held(SCROLL), &Done::Held(TREASURES[0])))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Both(&Done::Flag(LORROAKAN_DEAD), &Done::Held(SCROLL))),
        with: &[GALE],
        ..plain("go down to the lowest floor of Ramazith's Tower", "CTY_Main_A", Goal::Reach(TOWER_ABOVE, 8.0), Done::Either(&BELOW, &Done::Held(TREASURES[0])))
    },
    Objective { optional: true, needs: Some(&Done::Both(&BELOW, &Done::Held(SCROLL))), ..plain("read the scroll that shows the unseen", "CTY_Main_A", Goal::Use(SCROLL), Done::Lacks(SCROLL)) },
    Objective {
        optional: true,
        guided: true,
        needs: Some(&SEEING),
        each: Some(Ability::Intelligence),
        ..plain("pull the hidden lever before the staff", "CTY_Main_A", Goal::Use(LEVERS[0]), STAFF_BARE)
    },
    Objective { optional: true, needs: Some(&Done::Both(&BELOW, &STAFF_BARE)), ..plain("take the staff Markoheshkir", "CTY_Main_A", Goal::Take(TREASURES[0]), Done::Held(TREASURES[0])) },
    Objective {
        optional: true,
        guided: true,
        needs: Some(&SEEING),
        each: Some(Ability::Intelligence),
        ..plain("pull the hidden lever before the robe", "CTY_Main_A", Goal::Use(LEVERS[1]), ROBE_BARE)
    },
    Objective { optional: true, needs: Some(&Done::Both(&BELOW, &ROBE_BARE)), ..plain("take the Robe of the Weave", "CTY_Main_A", Goal::Take(TREASURES[1]), Done::Held(TREASURES[1])) },
];
