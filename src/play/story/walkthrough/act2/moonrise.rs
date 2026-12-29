//! What Moonrise Towers holds besides its master, once its hall is taken and before its roof is gone up to: the Masons' treasure map's hidden wall in the cellar, Balthazar's rooms (the heart on
//! the altar that opens his bookcase, his secret book, the ritual circle Gale may destroy), all its floors walked, and the beasts the story left in it. All of it is optional (the user,
//! 2026-12-20: "go online search and code all of it out", `probes/audit/quests_act2_gaps.md`). Not before the hall is taken, as the towers' scrying eyes judge a theft or a lock picked a crime
//! while the party is the guest of Z'rell; and no longer after the roof, which had the party walk all the way up, down to the cellar and up again ("no wasted movements", the user, 2026-12-29).
//!
//! Evidence (`Act2_MOO_BalthazarsSecrets.txt`, `Act2_MOO_HiddenTreasure.txt`, `Act2_MOO_BalthazarLab.txt`, bg3.wiki "Balthazar's Secrets"): the necromancer's
//! rooms are behind two doors off the upper floor (the outer one is Z'rell's, the key to it given in the audience before the assault, and is a lock
//! otherwise); the one safe one of the four trapped books on the shelf pulls the heart box's lever; a body part (the script takes any item: its list of valid
//! ones is commented out) set on the box's altar opens the bookcase; the secret room holds the book that tells the Nightsong's secret and a chest.

use super::prison::HALL_TAKEN;
use super::*;

/// The outer door of Balthazar's rooms (Z'rell's key opens it; else its lock is picked).
const LAB_OUTER: &str = "S_MOO_NecroRoomDoor_001_fa33a896-363c-49a0-8618-7d9555bafaae";
/// The inner door.
const LAB_INNER: &str = "S_MOO_NecroRoomDoor_002_d4e4c212-d279-4ed9-8d88-7be3c870dc0d";
/// The one safe one of the shelf's four trapped books (the second and third spring spikes, the fourth wakes zombies and gas).
const SAFE_BOOK: &str = "S_MOO_TrapBook_001_bb48a971-aad4-4c10-8907-addb6d32ba94";
/// Set once the safe book was pulled: the altar is live.
const HEART_BOX_ACTIVE: &str = "MOO_BalthazarsSecrets_State_HeartBoxActive_23f22a42-3fc4-491b-aefd-4a4b52257735";
/// The body part that lies in the rooms (a heart), to be set on the altar.
const HEART: &str = "S_MOO_HeartKey_79c71f06-0999-48b3-bed8-eca4e1e8c1a1";
/// The altar the heart is set on.
const HEART_BOX: &str = "S_MOO_HeartBox_93307c10-c4ac-4b05-aa8e-bc1436f21bb3";
/// Set once the altar has taken it and the bookcase stands open.
const BOOKCASE_OPENED: &str = "MOO_BalthazarsSecrets_State_BookcaseOpened_f24ceb4a-5095-4509-8daa-406dbf8f8685";
/// The book in the secret room behind the bookcase.
const SECRET_BOOK: &str = "S_MOO_BalthazarSecretBook_8f90de22-6a7c-4579-a966-73c0d80d7a54";
/// Set once it was read.
const SECRET_KNOWN: &str = "MOO_BalthazarsSecrets_Knows_NightsongSecret_3599ecf9-382d-46b7-8c72-c7d99303d7c4";
/// The ritual circle of Balthazar's laboratory, in which his Moonlanterns were made.
const CIRCLE: &str = "S_MOO_BalthazarLab_Circle_fa45ff4b-27d6-45dc-85eb-488e5d3c6a77";
/// Set once the circle's sigils are erased.
const CIRCLE_RUINED: &str = "SCL_BalthazarLab_Circle_State_Ruined_12ad3f4a-d592-bb4e-fc31-bf93094a0b75";
/// The Masons' treasure map, found in their hidden cellar (read, it marks Moonrise's hidden wall and the prison's mounds).
pub(super) const MASONS_MAP: &str = "S_TWN_MasonsGuild_TreasureMap_cbd3d1da-eae7-4714-8fd8-3e32b53e6134";
/// The spot the map marks, in the towers' cellar: setting foot in it is a Perception roll that makes the wall below it known.
const HIDDEN_BOX: &str = "S_MOO_HiddenTreasureBox_1ec4fdb0-6913-453a-a87f-ec271ead1ea0";
/// The wall that hides the treasure, once known.
const HIDDEN_WALL: &str = "S_MOO_HiddenTreasureWall_46216bdb-1fee-491c-9405-2679f0e44099";

/// The Masons' map is in a pack and the party about the towers, before Ketheric's end or after it: they are open again then. (With the map come by after the colony the wall was held for past, and
/// Act 2 left with its chest unopened, 2026-12-29.)
const MAP_AT_HAND: Done = Done::Both(&HALL_TAKEN, &Done::Both(&Done::Held(MASONS_MAP), &Done::Near(HIDDEN_BOX, 250.0)));

/// The party jumped down after Ketheric, or he is dead: no way leads back up to the towers.
const PAST: Done = Done::Either(&Done::Flag(IN_COLONY), &Done::Flag(KETHERIC_DEAD));

/// The pass over the towers' own floors, to the ground of which it keeps: `explore::focus`.
pub(crate) const TOWERS_WALK: &str = "explore all of Moonrise Towers";

/// The towers between their hall taken and the door to their roof: from the cellar up.
pub(in crate::play::story::walkthrough) const TOWERS: &[Objective] = &[
    // (The Masons' treasure map, read, marks the hidden wall of the towers' cellar (`Act2_MOO_HiddenTreasure.txt`): setting foot on the marked spot is a Perception
    // roll, repeated by every later visit, and the wall that is found is broken with a blow.)
    Objective {
        optional: true,
        needs: Some(&MAP_AT_HAND),
        ..plain("go to the spot the Masons' map marks in Moonrise's cellar", "SCL_Main_A", Goal::Reach(HIDDEN_BOX, 2.5), Done::Either(&Done::Near(HIDDEN_BOX, 3.0), &Done::Destroyed(HIDDEN_WALL)))
    },
    Objective { optional: true, needs: Some(&MAP_AT_HAND), ..plain("break the hidden wall in Moonrise's cellar", "SCL_Main_A", Goal::Attack(HIDDEN_WALL), Done::Destroyed(HIDDEN_WALL)) },
    // (Balthazar's rooms: the outer door's key is Z'rell's, given in the audience; a party without it picks the lock, the towers' guards being dead or hostile now.)
    Objective { optional: true, needs: Some(&HALL_TAKEN), ..plain("open the door to Balthazar's rooms", "SCL_Main_A", Goal::Use(LAB_OUTER), Done::Either(&Done::Opened(LAB_OUTER), &PAST)) },
    Objective { optional: true, needs: Some(&HALL_TAKEN), ..plain("open the inner door of Balthazar's rooms", "SCL_Main_A", Goal::Use(LAB_INNER), Done::Either(&Done::Opened(LAB_INNER), &PAST)) },
    // (Perception hides the book: where the party cannot use it the objective is left after a while, and the altar below works without it.)
    Objective {
        optional: true,
        needs: Some(&Done::Opened(LAB_INNER)),
        ..plain("pull the safe book on Balthazar's shelf", "SCL_Main_A", Goal::Use(SAFE_BOOK), Done::Either(&Done::Flag(HEART_BOX_ACTIVE), &Done::Either(&Done::Flag(BOOKCASE_OPENED), &PAST)))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Opened(LAB_INNER)),
        ..plain("take the heart from Balthazar's rooms", "SCL_Main_A", Goal::Take(HEART), Done::Either(&Done::Held(HEART), &Done::Either(&Done::Flag(BOOKCASE_OPENED), &PAST)))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Held(HEART)),
        ..plain("set the heart on Balthazar's altar", "SCL_Main_A", Goal::Socket(HEART_BOX, &[HEART], 1), Done::Either(&Done::Flag(BOOKCASE_OPENED), &PAST))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(BOOKCASE_OPENED)),
        ..plain("read Balthazar's secret book behind the bookcase", "SCL_Main_A", Goal::Use(SECRET_BOOK), Done::Either(&Done::Flag(SECRET_KNOWN), &PAST))
    },
    // (All its floors: no pass went over them before the sixth run, a hundred places of the land.)
    Objective { optional: true, needs: Some(&HALL_TAKEN), ..plain(TOWERS_WALK, "SCL_Main_A", Goal::Explore, Done::Either(&Done::GivenUp(TOWERS_WALK), &PAST)) },
    // (What the towers still hold that lives, taken on where it lies: the flying ghouls on their perch, the tentacled ogress in the wall, the kitchen's gnolls. The
    // hunt takes only those the game itself counts the party's enemies, and the fair ones among them, as every hunt does.)
    Objective {
        optional: true,
        needs: Some(&HALL_TAKEN),
        ground: Ground::Lair(ROOF_DOOR, LAIR_REACH),
        ..plain("clear Moonrise Towers of what is left", "SCL_Main_A", Goal::Hunt, Done::Either(&Done::GivenUp("clear Moonrise Towers of what is left"), &PAST))
    },
];

/// Balthazar's ritual circle, with Gale fetched for it: nobody but he, or somebody with him at their side, gets a word out of it (`Act2_ORI_Gale.txt`,
/// `QRY_ORI_Gale_BalthazarLab_Circle_GaleDialog`). Used by a party without him it was given up twice, in Karlach's run and in Lae'zel's, 2026-12-27. So once the colony is behind the party,
/// before it leaves these lands.
pub(in crate::play::story::walkthrough) const WITH_GALE: &[Objective] = &[
    // (Looked over first and left as it is: only so does the journal open "Balthazar's Experiment", whose end the erasing is (`Act2_ORI_Gale.txt:770-812`). Erased in the first talk, as in
    // four campaigns, the quest was never heard of.)
    Objective {
        optional: true,
        needs: Some(&Done::Both(&Done::Opened(LAB_INNER), &Done::Flag(KETHERIC_DEAD))),
        with: &[GALE],
        prefer: &["leave it", "leave the thing", "leave alone"],
        avoid: &["craft", "lantern", "go for it", "pick up", "erase", "destroy", "yourself", "deal with the circle", "my own way", "attempt", "pull rank"],
        ..plain("look over Balthazar's ritual circle with Gale", "SCL_Main_A", Goal::Use(CIRCLE), Done::Either(&Done::Step("ORI_COM_Gale", "FoundCircle"), &Done::Flag(CIRCLE_RUINED)))
    },
    // (Gale is asked "What is its purpose?" and given the answer that destroys the thing, Mystra noting his service. Never the lantern: the Shadow Weave, and a failed Arcana roll that blows
    // the circle up.)
    Objective {
        optional: true,
        needs: Some(&Done::Both(&Done::Opened(LAB_INNER), &Done::Flag(KETHERIC_DEAD))),
        with: &[GALE],
        prefer: &["what is its purpose", "destroy this foul thing", "erase the shadow sigils", "very well. destroy the circle"],
        avoid: &["craft", "lantern", "go for it", "pick up", "leave it be", "leave the thing", "yourself", "deal with the circle", "my own way", "attempt", "pull rank"],
        ..plain("erase the sigils of Balthazar's ritual circle with Gale", "SCL_Main_A", Goal::Use(CIRCLE), Done::Flag(CIRCLE_RUINED))
    },
];

/// How far from the roof's door the towers' beasts are hunted, in metres (the kitchen, the cellar and the perch of the flying ghouls lie within it; the prison
/// pocket 800 m off does not).
const LAIR_REACH: f64 = 110.0;
