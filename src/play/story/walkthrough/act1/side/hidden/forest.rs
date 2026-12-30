//! The wild country's hidden boosters (`Act1_FOR_Boosters.txt`; bg3.wiki, "Forest", "Owlbear Nest", "Risen Road"): the backpack in a hollow tree, the
//! ogre's dagger in its meat, the Zhentarim's cache under its cover and the Selûnite stash. Each is optional and told done by the journal's own step.
//!
//! The Selûnite stash (`FOR_SeluneStash_*`): a gilded chest by the Selûnite shrine in the owlbear's nest, sealed by a status (`FOR_SELUNESTASH_CHESTSEAL`)
//! that a Selûnite looter takes off at once and anyone else by reading the prayer sheet that lies by it within 6 m of the chest (a reader not of Shar, and
//! the book closed again) or by a Religion roll in the talk the closing starts (lines 474-500 of the script); opened any other way, picked up, moved,
//! struck or destroyed, the chest blows up under the one who touched it (`Projectile_FOR_SeluneStash_ChestTrap`). So the party goes up to the chest, reads
//! the sheet there, and only once the step is given opens the chest (`loot::NOT_CACHES` keeps the loot pass from opening it before).

use super::super::super::*;
use super::BOOSTERS;

/// The tree-trunk burrow about (73, 358) (`Act1_FOR_Boosters.txt:675`): a hidden perception check, rolled for each of the party as it comes near, shows
/// the backpack in it.
const TREE_HOLE: &str = "S_FOR_TreeHole_bf6ac50c-ba1f-4798-b895-4680cc156c5d";
/// How near a hidden thing the whole party stands for each one's passive check to be rolled (the engine's reveal radius is a few metres).
const EYES_NEAR: f64 = 8.0;
/// The ogre's meat about (21, 482), with a dagger stuck in it (dialog `FOR_KnifeInMeat`).
const MEAT: &str = "S_FOR_KnifeInMeatMeat_aa7495b9-088d-40e9-bffe-0a008ff6f9aa";
/// Set once the dagger is out, and once it broke (the blade snapped by a roll lost on the strong-arm ways): either way the meat has no more to give.
const KNIFE_OUT: (&str, &str) = ("FOR_KnifeInMeat_State_KnifeTaken_606820f4-dc66-8733-c9ef-febc8f7e529a", "FOR_KnifeInMeat_State_KnifeBroken_5e718932-f772-c0cb-5fdf-50435d32478c");
/// The cover over the Zhentarim's cache (a hidden perception check shows what is under it: `Act1_FOR_Boosters.txt:709-728`).
const ZHENT_COVER: &str = "S_FOR_ZhentCover_4ac2bc10-833e-47c5-9135-21e0dbd76de0";
/// The name of the step that drags it off.
const COVER_OFF: &str = "drag the cover off what the Zhentarim hid";
/// The Zhentarim's cache: on the stage once the cover has been noticed, opened once it was moved.
const ZHENT_CACHE: &str = "S_FOR_ZhentCache_0d88a72b-e7b9-4609-8f56-ccb4a15e61bd";
/// The Selûnite stash's chest, about (-328, -136).
const SELUNE_CHEST: &str = "S_FOR_SeluneStash_Chest_3121a64d-b19f-43eb-aade-b641429366c4";
/// The prayer sheet that lies by it.
const SELUNE_SHEET: &str = "S_FOR_SeluneStash_PrayerSheet_41d8320f-0720-44d3-89d0-bb9cd5f43d9f";
/// How near the chest the host stands once it has gone up to it (the script asks for less than 6 m of the one who reads: `QRY_FOR_SeluneStash_NearChest`).
const SELUNE_NEAR: f64 = 4.5;
/// How near it the prayer is read, in metres.
const SELUNE_HEARS: f64 = 5.5;
/// The step given when the seal is off the chest.
const SELUNE_STEP: Done = Done::Step(BOOSTERS, "FOR_SeluneStash_Opened");

/// Its objectives, in the order a walk from the Blighted Village's cellars takes them: the nest first, then east to the burrow, the meat and the cache.
pub(crate) const LINE: &[Objective] = &[
    // The sheet is taken from where it lies, some fifteen metres from the chest and a jump above it, the chest gone up to, and the prayer read there: the script asks for its reader within
    // 6 m of the chest. (Read where it lay, and twice more out of the pack on the spot, it did nothing, and the chest was left with its seal on, 2026-12-30.)
    Objective { optional: true, once: true, ..plain("take the prayer sheet by the Selûnite stash", "WLD_Main_A", Goal::Take(SELUNE_SHEET), Done::Either(&SELUNE_STEP, &Done::Held(SELUNE_SHEET))) },
    Objective {
        optional: true,
        once: true,
        needs: Some(&Done::Held(SELUNE_SHEET)),
        ..plain("go up to the Selûnite shrine's sealed chest", "WLD_Main_A", Goal::Reach(SELUNE_CHEST, 3.5), Done::Either(&SELUNE_STEP, &Done::Near(SELUNE_CHEST, SELUNE_NEAR)))
    },
    // Its book is closed again by the menus: the step is given by that (a reader not of Shar), or by the Religion roll of the talk that follows.
    Objective {
        optional: true,
        once: true,
        guided: true,
        needs: Some(&Done::Both(&Done::Held(SELUNE_SHEET), &Done::Near(SELUNE_CHEST, SELUNE_HEARS))),
        ..plain("read the prayer sheet by the Selûnite stash's chest", "WLD_Main_A", Goal::Use(SELUNE_SHEET), SELUNE_STEP)
    },
    // The seal off, the chest is opened and emptied as any other (nothing of Shadowheart's to say: the roll for her is the script's).
    Objective {
        optional: true,
        once: true,
        needs: Some(&SELUNE_STEP),
        ..plain("open the Selûnite stash's chest once its seal is off", "WLD_Main_A", Goal::Use(SELUNE_CHEST), Done::Opened(SELUNE_CHEST))
    },
    // The burrow: nothing to do but come near, all of the party together (each rolls a Perception check once); the host is done when all are by it.
    Objective {
        optional: true,
        once: true,
        ..plain(
            "look into the tree-trunk burrow for the hidden backpack",
            "WLD_Main_A",
            Goal::Reach(TREE_HOLE, 3.0),
            Done::Either(&Done::Step(BOOSTERS, "FOR_Backpack_SucceededCheck"), &Done::Looked(TREE_HOLE, EYES_NEAR)),
        )
    },
    // The dagger (dialog FOR_KnifeInMeat): the Investigation roll first shows the way ("Align the dagger with the meat's grain and pull" is then no roll at
    // all); the Sleight of Hand and Strength ways break the blade on a lost roll, and a broken blade is no step.
    Objective {
        optional: true,
        once: true,
        guided: true,
        prefer: &["align the dagger", "examine the meat", "carefully wiggle"],
        avoid: &["grasp the handle", "leave"],
        ..plain(
            "draw the dagger out of the ogre's meat",
            "WLD_Main_A",
            Goal::Use(MEAT),
            Done::Either(&Done::Either(&Done::Flag(KNIFE_OUT.0), &Done::Flag(KNIFE_OUT.1)), &Done::Step(BOOSTERS, "FOR_KnifeMeat_SucceededCheck")),
        )
    },
    // The cache: its cover is noticed by the passing eye of one of the party (a hidden perception check, as the burrow's), and the cache is then on the stage.
    Objective {
        optional: true,
        once: true,
        ..plain(
            "look for what the Zhentarim hid under the cover",
            "WLD_Main_A",
            Goal::Reach(ZHENT_COVER, 3.0),
            Done::Either(&Done::There(ZHENT_CACHE), &Done::Either(&Done::Step(BOOSTERS, "PLA_ZhentCache_SucceededCheck"), &Done::Looked(ZHENT_COVER, EYES_NEAR))),
        )
    },
    // Its cover is dragged off it: the cache takes no hand before (`Moved` of the cover is what the script waits for).
    Objective {
        optional: true,
        once: true,
        needs: Some(&Done::There(ZHENT_CACHE)),
        ..plain(COVER_OFF, "WLD_Main_A", Goal::Aside(ZHENT_COVER), Done::Either(&Done::GivenUp(COVER_OFF), &Done::Opened(ZHENT_CACHE)))
    },
    // Opened (an unlocked chest of their agent's: the loot pass takes what is in it).
    Objective {
        optional: true,
        once: true,
        needs: Some(&Done::Both(&Done::There(ZHENT_CACHE), &Done::GivenUp(COVER_OFF))),
        ..plain("open the Zhentarim's cache", "WLD_Main_A", Goal::Empty(ZHENT_CACHE), Done::Either(&Done::Opened(ZHENT_CACHE), &Done::Step(BOOSTERS, "PLA_ZhentCache_SucceededCheck")))
    },
];
