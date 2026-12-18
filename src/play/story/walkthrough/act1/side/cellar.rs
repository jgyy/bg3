//! The first act's side quests of the cellars under the Blighted Village and the Risen Road: the windmill's cellar, the Toll House's
//! basement, and the apothecary's cellar with the necromancer's lab behind its bookcase and mirror (Act1_FOR_ThayanCellar.txt), the
//! dangerous tome of Thay (FOR_DangerousBook.txt) and the dark amethyst that unlocks it, which lies in the spiders' den of the Whispering
//! Depths (Act1_FOR_BottomlessWell.txt).
//!
//! Every one is optional and told done by what the game shows (an area stood in, a flag, an item in a pack), so a party that has done it
//! is not sent again, and none holds the line: what cannot be done is given up within five minutes. No fight is begun for any of
//! them: the amethyst is taken only once the Matriarch is down (the hunts of the Whispering Depths are the line's own).

use super::super::*;

/// The wooden hatch behind the windmill, which leads down to its cellar (area `FOR_MillCellar`; the bot's log of 2026-12-13 22:50 has
/// it taken: `probes/access/act1.md`; `probes/objects/WLD_Main_A.txt:2075`).
const MILL_HATCH: &str = "S_FOR_UnfortunateGnome_BasementEntrance_31c9e6b2-c0f4-463b-ae54-36320646ffb4";
/// The trap door in the Toll House that leads to its basement (area `PLA_TollhouseCellar`; `probes/objects/WLD_Main_A.txt:9838`). It is
/// owned, and taken for stealing, until the false paladins are dead.
const TOLLHOUSE_HATCH: &str = "S_PLA_ToTollhouseBasementHatch_f0f19da0-a0be-4980-9ff6-40d75ef242f6";
/// Set once the three false paladins of the Toll House are down for good (`Act1_PLA_KarlachRecruitment.txt:380`).
const PALADINS_DOWN: &str = "PLA_KarlachRecruitmentTollhouse_State_PaladinsPermaDefeated_d78dbc95-8d8e-4b3a-b618-ccfb48c31375";
/// The hatch behind the apothecary's counter, down to the Thayan cellar (area `FOR_ThayanCellar`; `probes/objects/WLD_Main_A.txt:430`).
const APOTHECARY_HATCH: &str = "S_FOR_HiddenGardenHatch_0b0b8659-41f1-480a-bacb-910247ffb4df";
/// The lever behind the crates at the cellar's far end, about (-704, -353), which a Perception check (DC 15) shows. The script calls it
/// `S_FOR_SecretWallLever_8f2afbad-...` (the same GUID; `Act1_FOR_ThayanCellar.txt:31`), the level's file `S_SecretBookcaseLever_...`
/// (`probes/objects/WLD_Main_A.txt:5878`). Each use moves the bookcase, open and shut by turns (`Act1_FOR_ThayanCellar.txt:95-122`).
const CELLAR_LEVER: &str = "S_SecretBookcaseLever_8f2afbad-fe57-4574-b8c2-6c0ae0bff0cf";
/// The bookcase the lever moves, about (-695, -350), which leads on to the cemetery and the lab (`probes/objects/WLD_Main_A.txt:9589`).
const CELLAR_BOOKCASE: &str = "S_FOR_MovingBookCase_eb1fa168-7b0e-4d17-9d54-03b74365ac84";
/// The ornate mirror before the lab, about (-654, -346): its use starts the dialog `FOR_ThayanCellar_MagicMirror_f899b723-...`, whose right
/// answers open the mirror like a door (`Act1_FOR_ThayanCellar.txt:190-217`; `probes/objects/WLD_Main_A.txt:5074`).
const LAB_MIRROR: &str = "S_FOR_MagicMirror_7b0d83fb-8cda-4b55-b1b7-fa5073ae5c89";
/// Set once the mirror let the party in (`Act1_FOR_ThayanCellar.txt:214-217`; it also earns a hidden experience step, line 70).
const MIRROR_OPENED: &str = "FOR_ThayanCellar_Event_OpenMirror_d1da5931-fb01-4f5d-940a-74d2b1e7aff8";
/// Set once a party member is in the lab (`Act1_FOR_ThayanCellar.txt:525`).
const LAB_FOUND: &str = "FOR_ThayanCellar_State_LabDiscovered_72e17f62-be19-4277-be42-01a6f62afbf3";
/// The Phase Spider Matriarch of the Whispering Depths (`Act1_FOR_BottomlessWell.txt`), and the flag set when she is down for good.
const MATRIARCH_DOWN: &str = "FOR_Bottomless_SpiderQueen_State_PermaDefeated_b749271f-fbee-43ec-bbc7-b1199d0f794a";
/// The dark amethyst in the Matriarch's den, about (-565, -356): the key of the tome (`probes/goals/FOR_DangerousBook.txt:20`, the item
/// the story tracks; `probes/objects/WLD_Main_A.txt:743`).
const DARK_AMETHYST: &str = "S_FOR_DangerousBook_Key_000_123c268d-ad0c-4df5-905b-a78dacbed80b";
/// The Necromancy of Thay, on its altar in the lab's east wing (`probes/goals/FOR_DangerousBook.txt:12`; `probes/objects/WLD_Main_A.txt:4809`).
const THAY_TOME: &str = "S_FOR_DangerousBook_Tome_73ea8888-ed82-4ca5-b9f9-0c9119873507";
/// Set once the amethyst sits in the tome's cover: the tome is unlocked (`probes/goals/FOR_DangerousBook.txt:37`).
const TOME_UNLOCKED: &str = "FOR_DangerousBook_State_BookUnlocked_fd215551-a14c-8cfa-ba34-7ac32d1ada28";

/// The answers the mirror wishes for (the guides of Search the Cellar: bg3.wiki, PC Gamer, SegmentNext): its name told, an ally of its master,
/// Szass Tam "a foul lich" (praise brings the fire sphere), balsam ointment "to clean a wound" (not for burns), and a reflection of one's own.
/// (Unverified wording: the dialog's text is not in the probes. A wrong answer costs 2d6 fire, half on a Dexterity save, and may be tried again.)
const MIRROR_ANSWERS: &[&str] = &["tell it your name", "ally of your master", "foul", "clean a wound", "begging for mercy", "rid me of this worm"];
/// What the mirror's answers are never: praise of the lich Szass Tam, the old tricks the audit named (unverified wording).
const MIRROR_NEVER: &[&str] = &["great and powerful", "time for games"];
/// The tome's dialog: the amethyst set in the cover, the book opened (bg3.wiki, Unlock the Ancient Tome; unverified wording). Never the
/// answers that give the book away or drop it, which end in the book's destruction (the quest "Destroy the Ancient Tome").
const TOME_ANSWERS: &[&str] = &["place the amethyst", "open the book"];
/// The tome's answers to be shunned (unverified wording).
const TOME_NEVER: &[&str] = &["drop", "destroy", "burn", "give", "close the book"];

/// Its objectives, in order.
pub(crate) const LINE: &[Objective] = &[
    // The windmill's cellar (area FOR_MillCellar, "Windmill Cellar"): visited on 2026-12-13 (the bot's log); only to be sure of the area.
    Objective { optional: true, ..plain("go down into the windmill's cellar", "WLD_Main_A", Goal::Use(MILL_HATCH), Done::SetFoot("FOR_MillCellar")) },
    // The Toll House's basement (area PLA_TollhouseCellar, "Risen Road Toll House"): its hatch is owned until the paladins are down.
    Objective {
        optional: true,
        needs: Some(&Done::Flag(PALADINS_DOWN)),
        ..plain("go down into the Toll House's basement", "WLD_Main_A", Goal::Use(TOLLHOUSE_HATCH), Done::SetFoot("PLA_TollhouseCellar"))
    },
    // Search the Cellar (area FOR_ThayanCellar, "Apothecary's Cellar", level 3): the hatch behind the counter.
    Objective { optional: true, ..plain("go down into the apothecary's cellar", "WLD_Main_A", Goal::Use(APOTHECARY_HATCH), Done::SetFoot("FOR_ThayanCellar")) },
    // (Once: the lever moves the bookcase open and shut by turns. Shown by a Perception check as the party comes near; where nobody
    // sees it, the objective gives itself up. The cemetery behind has seven skeletons in its caskets: none is opened, the walks go by.)
    Objective {
        optional: true,
        needs: Some(&Done::SetFoot("FOR_ThayanCellar")),
        ..plain("pull the lever behind the crates in the apothecary's cellar", "WLD_Main_A", Goal::UseOnce(CELLAR_LEVER), Done::Either(&Done::Opened(CELLAR_BOOKCASE), &Done::Flag(LAB_FOUND)))
    },
    // The ornate mirror before the lab (Act1_FOR_ThayanCellar.txt:190-217): asked for the party's name, whether it is an ally, what it
    // thinks of Szass Tam, what balsam ointment is for, and what it sees in the host. (Astarion has no reflection: the mirror does not
    // speak to him, so the host asks.)
    Objective {
        optional: true,
        prefer: MIRROR_ANSWERS,
        avoid: MIRROR_NEVER,
        needs: Some(&Done::Opened(CELLAR_BOOKCASE)),
        ..plain("answer the ornate mirror before the necromancer's lab", "WLD_Main_A", Goal::Use(LAB_MIRROR), Done::Either(&Done::Flag(MIRROR_OPENED), &Done::Flag(LAB_FOUND)))
    },
    // Unlock the Ancient Tome: the amethyst lies in the den of the Matriarch, who is hunted down by the dens' hunt; taken once she is down.
    Objective {
        optional: true,
        needs: Some(&Done::Flag(MATRIARCH_DOWN)),
        ..plain("take the dark amethyst from the Matriarch's den", "WLD_Main_A", Goal::Take(DARK_AMETHYST), Done::Either(&Done::Held(DARK_AMETHYST), &Done::Flag(TOME_UNLOCKED)))
    },
    // (On its altar in the lab, behind a gate (lock DC 15) and a marble plate (Perception DC 15) that shuts the cell and wakes four turrets:
    // the walks keep off plates and the gate is picked; whoever cannot, gives it up within five minutes.)
    Objective {
        optional: true,
        needs: Some(&Done::Both(&Done::Held(DARK_AMETHYST), &Done::Flag(LAB_FOUND))),
        ..plain("take the Necromancy of Thay from its altar in the lab", "WLD_Main_A", Goal::Take(THAY_TOME), Done::Either(&Done::Held(THAY_TOME), &Done::Flag(TOME_UNLOCKED)))
    },
    // (Read once: the amethyst set in the cover, the book opened; the Wisdom saves of the pages bring only a madness that wears off. The
    // reader learns Speak with Dead, which the walkthrough's talks with the dead use.)
    Objective {
        optional: true,
        prefer: TOME_ANSWERS,
        avoid: TOME_NEVER,
        needs: Some(&Done::Both(&Done::Held(THAY_TOME), &Done::Held(DARK_AMETHYST))),
        ..plain("read the Necromancy of Thay with the dark amethyst", "WLD_Main_A", Goal::Use(THAY_TOME), Done::Flag(TOME_UNLOCKED))
    },
];
