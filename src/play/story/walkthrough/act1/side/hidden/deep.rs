//! Grymforge's hidden boosters (`Act1_UND_DuergarCamp_Misc.txt`, `Act1_UND_HarperSpy.txt`, `Act1_UND_DuergarCamp_DeadInTheWater.txt`; bg3.wiki,
//! "Grymforge", "Keth'eric City"): the four Merregon masks, the Harper spy's stash and the trinket of a gnome's corpse. Each is optional and told done by
//! the journal's own step (or by what the game sets for the party's own deed, where the step is the same deed's).
//!
//! The masks (`UND_MerregonMask_FoundAll`): the step is given when the fourth of four is added to a pack of the party (a counter); two lie in the open,
//! two are worn by the Lost Merregon, and those are taken only once the one whose mask the script puts on him is dead (nobody's pockets are picked
//! while he lives).
//!
//! The Harper stash (`UND_HarperSpy_OpenedStash`, and `..AvoidedMimics` for the party that fought no mimic first): the Inquisitor's diary, read, shows
//! where the secret chest is hidden (the engine makes the roll that shows it); the chest used brings the stash on the stage, and the stash opened is
//! the step. The mimics beside it are the loot pass's to leave alone (`Mimic` is in `loot::NOT_CACHES`).
//!
//! The corpse disposers (`UND_DeadInTheWater_AcquiredTrinket`): two duergar push a heap of gnomes' corpses into the lake; the trinket lies on one. Their
//! talk starts of itself, and the answers are the ones a thief and a friend of the dead would give: look the corpses over, reach for the trinket (a Sleight
//! of Hand roll), and if it fails the price is not paid (a trade window is no place for the party), nor a blow struck.

use super::super::super::*;
use super::BOOSTERS;

/// The leader of the two duergar who dispose of the gnomes' corpses at the lake of the duergar camp.
const DISPOSER: &str = "S_UND_CorpseDisposer_Leader_5df19256-efcc-44c5-8fba-0add58492ccf";
/// Set once the corpses are pushed into the lake (whatever was said in the talk), and once the duergar were sent away.
const DISPOSED: (&str, &str) = ("UND_DeadInTheWater_Event_CorpseToTheWater_65a804d5-7dd1-d847-060b-3f1821119a89", "UND_DeadInTheWater_Event_DuergarsLeave_7ac09f4c-77c5-43dd-87c1-56d6bc3b834f");
/// The scene is over, in one way or another (a trinket in a pack is the step's own).
const DISPOSAL_OVER: Done = Done::Either(&Done::Either(&Done::Flag(DISPOSED.0), &Done::Flag(DISPOSED.1)), &Done::Dead(DISPOSER));

/// Stonemason Kith by Grymforge's statue: the duergar rebel who asks for a quick look at the ruins (dialog `UND_DuergarRebelMason_01`). The step is given when
/// the three rolls of his talk are passed: History on the statue, Investigation on the rubble, Perception on the cave (each is asked once).
const KITH: &str = "S_UND_DuergarRebelMason_01_d09aecce-fad1-4aa8-9c40-c370a0ac8835";

/// Thulla, the gnome the party cured on Spaw's platform (dialog `UND_MyconidCircle_InjuredGnome`).
const THULLA: &str = "S_GLO_InjuredGnome_fcf53ac7-1805-4e57-b6ed-4f7b0f90cf96";
/// Set once she is cured, and once the gnome workers of Grymforge are all dead (what she may be told of her kin, `Act1_UND_MyconidCircle_InjuredGnome.txt`).
const GNOME_FATE: (&str, &str) = ("UND_MyconidCircle_InjuredGnome_Healed_6dd9c64e-a6b0-47d5-87f6-b1a1c49d3ab4", "UND_GnomeWorkers_State_PermaDefeated_99fa547a-d3c9-46fe-b53f-7cceb510cd6f");

/// The Merregon masks that lie in the open.
const OPEN_MASKS: [&str; 2] = ["S_UND_MerregonMask_000_20c9e7bb-06a6-482a-aa0d-1c0164c484de", "S_UND_MerregonMask_001_21a065e1-87a8-4e4a-95a5-0037215aa012"];
/// The masks the Lost Merregon wear: a grunt's, and an officer's.
const WORN_MASKS: [&str; 2] = ["S_UND_KethericCity_LostMerregon_GruntMask_2997fa95-789a-4d5d-94d1-04ca0a658250", "S_UND_KethericCity_LostMerregon_OfficerMask_7010450b-24d6-4c0c-a592-e6e2701a4e88"];
/// The Lost Merregon whom the script (`Act1_UND_KethericCity_Environment.txt:98`) has put the grunt's mask on.
const MERREGON: &str = "S_UND_KethericCity_LostMerregon_07e9b38f-624c-45db-b3fa-b45737314796";
/// The step given when all four are collected.
const MASKS_STEP: Done = Done::Step(BOOSTERS, "UND_MerregonMask_FoundAll");

/// The Harper spy's Inquisitor's diary.
const DIARY: &str = "S_UND_HarperSpy_InquisitorDiary_d28ea463-d12a-4474-aea9-ee923382af83";
/// Set once the diary was read (what then shows the chest's rune without a roll to lose).
const DIARY_READ: &str = "UND_HarperSpy_State_PlayerReadDiary_69c8f7e3-d1ca-4b59-89f3-0d7f68fd9fa7";
/// The diary is had, or was read.
const DIARY_HAD: Done = Done::Either(&Done::Held(DIARY), &Done::Flag(DIARY_READ));
/// The spot on the walkway of Grymforge's hall from which the broken platforms towards the diary are come to, by a pool of lava.
const BY_THE_LAVA: &str = "S_PartyBanterTrigger_UND_DuergarInCleared_b5dbac59-3f23-4ed2-b448-83014d61f5ef";
/// The secret chest that hides the stash, about (-700, 371) (the guide's "Harper cache").
const SECRET_CHEST: &str = "S_UND_HarperSpy_SecretChest_aa7de76b-23da-4928-85d6-71d4adcc10d5";
/// The Harper spy's stash itself: not on the stage until the secret chest was touched.
const STASH: &str = "S_UND_HarperSpy_HarperStash_e776f2aa-0a7f-40b7-a4ec-7f951c7a5724";
/// The stash is opened (the step given for the party that fought no mimic first, or for the one that did).
const STASH_STEP: Done = Done::Either(&Done::Step(BOOSTERS, "UND_HarperSpy_OpenedStash"), &Done::Step(BOOSTERS, "UND_HarperSpy_OpenedStashAvoidedMimics"));

/// Its objectives, in order.
pub(crate) const LINE: &[Objective] = &[
    // The disposers' talk (dialog UND_DeadInTheWater_CorpseDisposers): "Inspect the corpses." (Perception), then "Reach for the trinket." (Sleight of Hand);
    // never "Attack." (the duergar turn on the party), "Lend a hand." (the corpses go into the lake with the trinket) or "Fine. Let's trade."
    Objective {
        optional: true,
        once: true,
        guided: true,
        prefer: &["inspect the corpses", "reach for the trinket", "stay your hand", "go on"],
        avoid: &["attack", "gather yourself to strike", "lend a hand", "let's trade", "leave"],
        ..plain(
            "inspect the gnomes' corpses the duergar push into the lake",
            "WLD_Main_A",
            Goal::Talk(DISPOSER),
            Done::Either(&Done::Step(BOOSTERS, "UND_DeadInTheWater_AcquiredTrinket"), &DISPOSAL_OVER),
        )
    },
    // Kith's three checks (a History roll on the statue, an Investigation on the rubble, a Perception over the cave): each is asked once, the three passed
    // give the step. He is a seller and a rebel of the duergar camp, lost when the camp is fought: asked at once, and given up where he is not to be found.
    Objective {
        optional: true,
        once: true,
        guided: true,
        prefer: &["assess the statue", "examine the fallen rubble", "survey the area", "a quick look"],
        avoid: &["leave", "i know everything about this place"],
        ..plain(
            "look over Grymforge's ruins with Stonemason Kith",
            "WLD_Main_A",
            Goal::Talk(KITH),
            Done::Either(&Done::Step(BOOSTERS, "UND_DuergarCamp_Stonemason_SucceededChecks"), &Done::Dead(KITH)),
        )
    },
    // The masks: two in the open at once, the other two once the Merregon is dead.
    Objective { optional: true, once: true, ..plain("take the first Merregon mask of Grymforge", "WLD_Main_A", Goal::Take(OPEN_MASKS[0]), Done::Either(&Done::Held(OPEN_MASKS[0]), &MASKS_STEP)) },
    Objective { optional: true, once: true, ..plain("take the second Merregon mask of Grymforge", "WLD_Main_A", Goal::Take(OPEN_MASKS[1]), Done::Either(&Done::Held(OPEN_MASKS[1]), &MASKS_STEP)) },
    Objective {
        optional: true,
        once: true,
        needs: Some(&Done::Dead(MERREGON)),
        ..plain("take the grunt mask off the dead Lost Merregon", "WLD_Main_A", Goal::Take(WORN_MASKS[0]), Done::Either(&Done::Held(WORN_MASKS[0]), &MASKS_STEP))
    },
    Objective {
        optional: true,
        once: true,
        needs: Some(&Done::Dead(MERREGON)),
        ..plain("take the officer mask of the Lost Merregon", "WLD_Main_A", Goal::Take(WORN_MASKS[1]), Done::Either(&Done::Held(WORN_MASKS[1]), &MASKS_STEP))
    },
    // The stash: the diary taken (it is read by the book pass once carried: `loot::books`), the secret chest used, the stash opened.
    // (It lies five jumps off over the broken platforms, the first past a pool of lava: Astarion did not come to that one's edge, and the whole party went by the map to look for him, twice,
    // 2026-12-29. The others stay on the walkway, and the host goes for it alone.)
    Objective {
        optional: true,
        once: true,
        ..plain("gather before the broken platforms of Grymforge", "WLD_Main_A", Goal::Reach(BY_THE_LAVA, 5.0), Done::Either(&Done::Near(BY_THE_LAVA, 6.0), &DIARY_HAD))
    },
    Objective { optional: true, once: true, alone: true, apart: true, unsaved: true, ..plain("take the Harper spy's Inquisitor diary", "WLD_Main_A", Goal::Take(DIARY), DIARY_HAD) },
    Objective {
        optional: true,
        once: true,
        needs: Some(&Done::Flag(DIARY_READ)),
        ..plain("touch the Harper spy's secret chest in Grymforge", "WLD_Main_A", Goal::Use(SECRET_CHEST), Done::Either(&Done::There(STASH), &STASH_STEP))
    },
    Objective { optional: true, once: true, needs: Some(&Done::There(STASH)), ..plain("open the Harper spy's stash", "WLD_Main_A", Goal::Use(STASH), Done::Either(&Done::Opened(STASH), &STASH_STEP)) },
];

/// Thulla's report, taken up once the Underdark's other errands are done (the party is at the myconid circle then: no journey of its own), after the
/// Grymforge matters are over: told what became of her kin ("The duergar are all dead, but your kin didn't survive." or "I found your people. I'm afraid
/// they didn't survive.": either sets the step `UND_MyconidCircle_InjuredGnome_ReportedGrymforgeFate`, 25 experience at the fifth level). Never the
/// harsh answers ("What did you expect? You left them behind."), which give the step all the same but leave a gnome the party is not unkind to.
pub(crate) const REPORT: &[Objective] = &[Objective {
    optional: true,
    once: true,
    prefer: &["the duergar are all dead", "i found your people", "i'm afraid they didn't survive", "i'm sorry. i did everything i could"],
    avoid: &["what did you expect", "you left them behind", "leave"],
    needs: Some(&Done::Both(&Done::Flag(GNOME_FATE.0), &Done::Flag(GNOME_FATE.1))),
    ..plain(
        "tell Thulla what became of her kin in Grymforge",
        "WLD_Main_A",
        Goal::Talk(THULLA),
        Done::Either(&Done::Step(BOOSTERS, "UND_MyconidCircle_InjuredGnome_ReportedGrymforgeFate"), &Done::Dead(THULLA)),
    )
}];
