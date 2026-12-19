//! The first act's hidden experience boosters that need no fight (quest `HIDDEN_WLD_Boosters`; the scripts are in `probes/goals`): each one object or one
//! talk, worth 35 to 80 experience at the fifth level, taken while the party is short of the sixth. Each is optional: a roll lost is a booster lost.
//!
//! (The party stood about the Mountain Pass 175 experience short of the sixth level with nothing left to hunt, 2026-12-19; the user: "i dont want any
//! loophole, MUST BE LEVEL 6+ before entering act 2". These three are 195 together.)

use super::super::*;

/// The quest the boosters are steps of.
const BOOSTERS: &str = "HIDDEN_WLD_Boosters";

/// The Book of Dead Gods, in the Dank Crypt's side chamber about (-315, 19, -272) (`GLO_BookOfRestoredGods.txt`; `Act1_CHA_Chapel.txt:2417`): a locked
/// book, opened by a roll (a caster's own stat against 10, Arcana or Strength against 15), which gives a scroll of Ray of Enfeeblement and the booster.
const DEAD_GODS_BOOK: &str = "S_CHA_Crypt_BookOfRestoredGods_a480a240-b8ea-4e6a-b4b9-a8edc8fd4a3d";
/// Set once its lock is open.
const DEAD_GODS_OPENED: &str = "GLO_BookOfRestoredGods_State_BookOpened_4f33a346-8ae4-47a9-8787-79126046827f";
/// Set on the book by a lost Strength roll and by a lost magic or Arcana roll: each is made once, and with both lost the lock never opens.
const DEAD_GODS_TRIED: (&str, &str) = ("GLO_BookofRestoredGods_TriedForce_ba2408b3-e843-dd04-5718-13208e4ca960", "GLO_BookOfRestoredGods_TriedMagic_39d5024e-ae47-ef46-cd44-d4150d19e538");
/// The book is open, or both its rolls are lost.
const DEAD_GODS_DONE: Done = Done::Either(
    &Done::Either(&Done::Flag(DEAD_GODS_OPENED), &Done::Step(BOOSTERS, "GLO_BookOfRestoredGods_Opened")),
    &Done::Both(&Done::On(DEAD_GODS_TRIED.0, DEAD_GODS_BOOK), &Done::On(DEAD_GODS_TRIED.1, DEAD_GODS_BOOK)),
);

/// The crevice of the Roadside Cliffs about (146, 37, 363), a bag in it among spiders (`Act1_CHA_Forest.txt`; dialog `CHA_Outpost_Crevice`).
const CREVICE: &str = "S_CHA_OutpostCrevice_bf96b1d4-011f-4f0c-960d-5fdd530bc375";
/// Set once the bag is out of the crevice (the booster's quest flag is set with it).
const CREVICE_BAG_OUT: &str = "CHA_Outpost_State_BagOut_d2d60ca2-d8af-4d88-9d85-5b2e014610d4";
/// Set once the spiders have come out (a lost roll, or a hand put in to crush them): the bag is then there for the taking.
const CREVICE_SPIDERS_OUT: &str = "CHA_Outpost_Event_SnakeOut_3502d0b6-0ff4-2892-2a9e-c3d907454d48";

/// The frightened ox in the stable of Waukeen's Rest about (-121, 38, 600) (`Act1_PLA_TavernInvestigation_Surroundings.txt:955-993`; dialog `PLA_Tavern_OxAlive`).
const OX: &str = "S_PLA_Tavern_OxAlive_c69aa4c1-bac2-401f-b4ec-cce8d545ba7c";
/// Set once the ox is calmed: the step `PLA_Tavern_CalmedOx` is that flag's (`DB_QuestDef_State`, line 82).
const OX_CALMED: &str = "PLA_Tavern_State_OxPacified_cc948928-15b4-2dd1-5fe4-11b5fa79d78f";

/// Its objectives, in order.
pub(crate) const LINE: &[Objective] = &[
    // The lock: the caster's own stat is the easy roll (Wyll, a warlock: Charisma against 10), Arcana or Strength the hard one (15); a roll lost is lost for good
    // (80 experience at the fifth level; `GLO_BookOfRestoredGods.txt`, dialog `GLO_BookOfRestoredGods`).
    Objective {
        optional: true,
        guided: true,
        prefer: &["channel your patron", "channel a spark", "muster your will", "knock the lock", "search for an arcane rune", "smash the lock", "shatter the lock"],
        avoid: &["leave"],
        ..plain("open the Book of Dead Gods in the crypt's side chamber", "WLD_Main_A", Goal::Use(DEAD_GODS_BOOK), DEAD_GODS_DONE)
    },
    // The bag: calmed first (Animal Handling, or a lullaby of a bard), else a hand in for it (Sleight of Hand); a lost roll brings the spiders out
    // (four, small), and the bag is taken after them ("Take the bag"); never "crush the spiders" (35 experience; dialog `CHA_Outpost_Crevice`).
    Objective {
        optional: true,
        guided: true,
        prefer: &["boldly reach", "take the bag", "speak softly", "soothe the spiders", "survey the spiders", "dart your hand"],
        avoid: &["crush the spiders", "leave"],
        ..plain(
            "take the coin pouch from the spiders' crevice",
            "WLD_Main_A",
            Goal::Use(CREVICE),
            Done::Either(&Done::Either(&Done::Flag(CREVICE_BAG_OUT), &Done::Step(BOOSTERS, "CRA_HarperBooster_Looted")), &Done::Flag(CREVICE_SPIDERS_OUT)),
        )
    },
    // The ox (80 experience): the stable's ox is terrified of the goblins' kind. One who speaks with animals is answered in words and calms it with a Persuasion or
    // Intimidation roll; without the tongue, Animal Handling to read it once, then Persuasion or Intimidation. "Back away" and "Defend yourself" turn it on the party.
    Objective {
        optional: true,
        guided: true,
        prefer: &["look at me", "not a monster", "calm, friend", "stay back", "interpret his", "hold out your hands", "square your stance", "bow deeply"],
        avoid: &["back away", "defend yourself", "attack first", "kill", "leave"],
        ..plain("calm the frightened ox in the stable at Waukeen's Rest", "WLD_Main_A", Goal::Talk(OX), Done::Either(&Done::Flag(OX_CALMED), &Done::Dead(OX)))
    },
];
