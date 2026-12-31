//! The Sorcerous Vault with the djinni's lamp in it (Act3b_LOW_DjinniTrap.txt), and Gale and the Crown of Karsus (Act3b_ORI_Gale.txt): the
//! Annals read, Elminster heard, Mystra asked. Every answer keeps him from the crown: swayed to it he ends as a god, or dead.

use super::super::act1::side::cellar::{THAY_TOME, TOME_FINISHED};
use super::super::act3::{BY_HELSIK, CLASPED_BOOK, FROM_VAULT, TO_VAULT};
use super::super::{plain, Done, Goal, Objective, ASTARION, GALE};

/// The step that takes the party out of Tolna's office by the map, once it was in the vault.
pub(in crate::play::story::walkthrough) const OUT_OF_THE_OFFICE: &str = "leave Tolna's office by the map";
/// The door of Tolna's office, on the first floor of Sorcerous Sundries.
const OFFICE: &str = "S_Door_SorcererSundriesTop_A_07f823ca-2e2f-412d-91e5-7895aef2d11a";
/// Whether it stands open, or the vault behind it has been come to.
const OFFICE_OPEN: Done = Done::Either(&Done::Opened(OFFICE), &Done::SetFoot("CTY_SorcerousSundriesBasement"));
/// The Annals of Karsus, in the Sorcerous Vault.
const ANNALS: &str = "S_LOW_KarsusNotes_0bf067e2-6b9e-4a5e-9c04-e732db3fcc02";
/// Set when they have been read.
const KARSUS_READ: &str = "ORI_Gale_Knows_ReadKarsusNotes_2b0e541f-f49e-7e82-27d6-15fccd6ff1ff";
/// Set when Gale was kept from reading them.
const KARSUS_KEPT: &str = "ORI_Gale_State_PlayersStoppedFromReadingKarsus_568aaa31-b90f-48bc-8f2c-af34b54a1c0c";
/// Set when Elminster has given him Mystra's summons (in Sorcerous Sundries if Gale reads there, else in camp with a "!").
const ELMINSTER_MET: &str = "ORI_Gale_State_Met_ElminsterInWYR_82b0cbde-1d3b-1f67-86a8-d05744462209";
/// Mystra's statue in the Stormshore Tabernacle.
pub(in crate::play::story) const MYSTRA_STATUE: &str = "S_LOW_MystraStatue_ab6b7142-2333-4b38-9506-fb3e72157145";
/// Set while Gale, told of her summons, has gone ahead to her shrine and waits there, out of the party.
pub(in crate::play::story) const GALE_AHEAD: &str = "ORI_Gale_State_SentToMystraShrine_0dd4342b-02ab-e50e-0e63-d11bce159625";
/// The step that goes to him there.
pub(in crate::play::story::walkthrough) const TO_MYSTRA: &str = "bring Gale before Mystra";
/// Set when Gale has been before her.
const MYSTRA_HEARD: &str = "ORI_Gale_State_MystraOM_40a7e59c-2473-504b-27ec-b2903fd5cf96";
/// Set when he was talked out of it.
const MYSTRA_REFUSED: &str = "ORI_Gale_MystraOM_State_RefusedOM_617d8194-0aa8-4fd9-9c8c-c6fd545afd64";
/// Gale is with the party or in its camp: not gone ahead to her shrine, or been there. (Asked for while he waited there, the Wyrmway's torches were given up for good, 2026-12-31.)
pub(in crate::play::story::walkthrough) const GALE_AT_HAND: Done = Done::Either(&Done::Unset(GALE_AHEAD), &Done::Either(&Done::Flag(MYSTRA_HEARD), &Done::Flag(MYSTRA_REFUSED)));
/// The button that slides the brick wall north of the vault's portal room aside.
const WALL_BUTTON: &str = "PUZ_GEN_CONST_Button_B_000_c1a0e3cd-8e37-48b6-8518-8389668471c3";
/// The party is in the Sorcerous Vault, with the way out of it near.
const IN_VAULT: Done = Done::Near(FROM_VAULT, 150.0);
/// The levers behind the vault's doors of Silver and of Wish.
const SILVER_LEVER: &str = "S_Lever_PortalActivation_cdd37cac-d2ed-4869-9c9b-277664fb3b09";
/// (See [`SILVER_LEVER`].)
const WISH_LEVER: &str = "S_Lever_PortalActivation_000_4bf8c89d-4249-4be0-952f-786aedbe57ad";
/// The doors they open: no lock-pick does it, only the spell.
const KARSUS_ROOM: &str = "S_DOOR_Karsus_Locked_fc3cf07f-3c43-4a41-a9e4-75c86fee7669";
/// (See [`KARSUS_ROOM`].)
const ELMINSTERS_ROOM: &str = "S_DOOR_Elminster_Locked_caa5ad9a-c348-478b-91b7-4ae972e6c109";
/// The brick wall.
const BRICK_WALL: &str = "S_SlideWall_A_0e42521f-3864-4f45-a30e-b3f1b49399c5";
/// The lamp of the djinni Yafeu.
const LAMP: &str = "S_LOW_DjinniTrap_Lamp_41743414-bbea-4f42-8c2f-9c9fe3de1d1e";
/// Whether the party has been in it.
const IN_LAMP: Done = Done::SetFoot("CTY_DjinniLamp");
/// The gilded chest in it.
const LAMPS_CHEST: &str = "CONT_GEN_Chest_Jewel_A_Small_A_007_7558997a-ef25-49ed-a953-06da29d87b75";
/// Whether the host is shut up in the lamp.
const SHUT_IN: Done = Done::Near(LAMPS_CHEST, 100.0);
/// The scroll in that chest that calls a quasit.
const QUASIT: &str = "S_LOW_DjinniTrap_Scroll_SummonQuasit_5a51cd6e-3069-47cf-b718-28c040676564";
/// The Tharchiate Codex, the key to the Necromancy of Thay's last page, and the glass case it lies under, locked, in the vault's wing of Elminster.
const CODEX: (&str, &str) = ("S_UNI_TharchiateCypher_0addb171-6e14-4b4c-8d97-c9af9ba1dcb8", "S_LOW_DisplayCase_Tharchiate_60b8b79c-ac17-4e7f-8616-f2a2f9c4cc81");
/// The Codex has been read.
const CODEX_READ: Done = Done::Flag("LOW_SorcerousSundries_Event_CypherRead_2dd1c3d5-53b1-4884-849d-b0b72d3602b0");
/// It is had, or was.
const CODEX_HAD: Done = Done::Either(&Done::Held(CODEX.0), &CODEX_READ);
/// The party carries the tome of Thay, read as far as it can be without the Codex.
const TOME_WAITS: Done = Done::Both(&Done::Held(THAY_TOME), &Done::Flag(TOME_FINISHED));
/// The tome's answers on its last page: read on, whatever it costs (a lost roll sets back nobody but by a curse the spell lifts), never shut or thrown away.
const LAST_PAGE: (&[&str], &[&str]) = (&["read on"], &["close the book", "put the book away", "drop", "destroy", "give the book"]);
/// The djinni's answer that is none.
const ATTACK: &[&str] = &["attack"];
/// Answers that keep Gale from the Crown of Karsus.
const NO_CROWN: &[&str] = &[
    "here - you should read",
    "shall we see what's inside",
    "see what it says",
    "give the book to gale",
    "do what you must",
    "find it chasing karsus' shadow",
    "it just isn't the crown",
    "great man, gale",
    "going to cure you",
    "take up mystra's offer",
    "karsus' magic must be destroyed",
    "seeking a way to destroy it",
    "over-reaching leads",
    "enlightening read",
    "you should meet her",
    "hear gale out",
    "seek her forgiveness",
    "you must hear her out",
    "ready for this, gale",
    "audience with a goddess seems reasonable",
    "if you want to go, you should go",
];
/// Answers that send him after it, or keep the matter from its end.
const CROWN: &[&str] = &[
    "the crown sounds promising",
    "no question - you must do this",
    "the crown must be ours",
    "won't stand in your way",
    "support you, no matter",
    "time to make you a god",
    "too good to pass up",
    "you must take it",
    "more ambitious than this",
    "make her squirm",
    "going to re-forge it",
    "we don't owe her anything",
    "shouldn't go to her",
    "don't need mystra's help",
    "forget about the book",
    "speak no more of this",
    "tell her exactly what's coming",
    "until tonight",
];

/// The stretch, in order.
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    // (Its door is locked, and the host stood seven metres from the portal behind it, 2026-12-17: opened by Astarion's hand, unseen.)
    Objective { optional: true, unwatched: true, with: &[ASTARION], ..plain("open Tolna's office", "CTY_Main_A", Goal::Use(OFFICE), OFFICE_OPEN) },
    // (Tolna's office is forbidden ground: the host goes in alone.)
    Objective {
        optional: true,
        alone: true,
        apart: true,
        needs: Some(&OFFICE_OPEN),
        ..plain("wake the vault's portal in Tolna's office", "CTY_Main_A", Goal::UseOnce(CLASPED_BOOK), Done::Either(&Done::SetFoot("CTY_SorcerousSundriesBasement"), &Done::Near(FROM_VAULT, 150.0)))
    },
    Objective {
        optional: true,
        alone: true,
        apart: true,
        needs: Some(&OFFICE_OPEN),
        ..plain("go down into the Sorcerous Vault", "CTY_Main_A", Goal::Use(TO_VAULT), Done::SetFoot("CTY_SorcerousSundriesBasement"))
    },
    // The vault's riddle of doors, each of which leads to another room (bg3.wiki "Sorcerous Vault", and the level's own data): Silverhand, Abjuration, and Silver, where a lever opens the
    // room of Karsus; Silverhand, Evocation, and Wish, where one opens Elminster's. The map knows where each leads, and the plates before them as the traps they are.
    Objective {
        optional: true,
        alone: true,
        apart: true,
        needs: Some(&IN_VAULT),
        ..plain(
            "pull the lever behind the vault's door of Silver",
            "CTY_Main_A",
            Goal::UseOnce(SILVER_LEVER),
            Done::Either(&Done::Opened(KARSUS_ROOM), &Done::Either(&Done::Held(ANNALS), &Done::Flag(KARSUS_READ))),
        )
    },
    Objective {
        optional: true,
        alone: true,
        apart: true,
        needs: Some(&IN_VAULT),
        ..plain("pull the lever behind the vault's door of Wish", "CTY_Main_A", Goal::UseOnce(WISH_LEVER), Done::Either(&Done::Opened(ELMINSTERS_ROOM), &CODEX_HAD))
    },
    Objective {
        optional: true,
        alone: true,
        apart: true,
        needs: Some(&Done::SetFoot("CTY_SorcerousSundriesBasement")),
        ..plain("take the Annals of Karsus", "CTY_Main_A", Goal::Take(ANNALS), Done::Either(&Done::Held(ANNALS), &Done::Flag(KARSUS_READ)))
    },
    // The djinni's lamp, behind the brick wall that a button slides aside and a wall that is none. Whoever touches it is shut up in it,
    // alone; the djinni, thrown out with nobody about to hear him, is gone; and whatever is called inside takes their place.
    Objective { optional: true, alone: true, apart: true, ..plain("slide the vault's brick wall aside", "CTY_Main_A", Goal::UseOnce(WALL_BUTTON), Done::Either(&Done::Opened(BRICK_WALL), &IN_LAMP)) },
    Objective { optional: true, alone: true, apart: true, avoid: ATTACK, ..plain("touch the djinni's lamp", "CTY_Main_A", Goal::Use(LAMP), IN_LAMP) },
    Objective {
        optional: true,
        alone: true,
        apart: true,
        needs: Some(&SHUT_IN),
        avoid: ATTACK,
        ..plain("take the quasit's scroll in the lamp", "CTY_Main_A", Goal::Take(QUASIT), Done::Either(&Done::Held(QUASIT), &Done::Far(LAMPS_CHEST, 100.0)))
    },
    Objective {
        optional: true,
        alone: true,
        apart: true,
        needs: Some(&SHUT_IN),
        avoid: ATTACK,
        ..plain("call the quasit in the party's place", "CTY_Main_A", Goal::Use(QUASIT), Done::Far(LAMPS_CHEST, 100.0))
    },
    // (What the tome of Thay's last page waits for since the first act. The curse the Codex lays on its reader is lifted by the spell, `combat::kit::days`. The way back down is for a party that
    // left the vault without it, as the one of 2026-12-28 had.)
    Objective {
        optional: true,
        alone: true,
        apart: true,
        needs: Some(&Done::Both(&TOME_WAITS, &OFFICE_OPEN)),
        ..plain("go down into the Sorcerous Vault for the Tharchiate Codex", "CTY_Main_A", Goal::Use(TO_VAULT), Done::Either(&CODEX_HAD, &Done::Near(FROM_VAULT, 150.0)))
    },
    Objective {
        optional: true,
        alone: true,
        apart: true,
        needs: Some(&TOME_WAITS),
        ..plain("break the glass over the Tharchiate Codex", "CTY_Main_A", Goal::Attack(CODEX.1), Done::Either(&Done::Destroyed(CODEX.1), &CODEX_HAD))
    },
    Objective { optional: true, alone: true, apart: true, needs: Some(&TOME_WAITS), ..plain("take the Tharchiate Codex", "CTY_Main_A", Goal::Take(CODEX.0), CODEX_HAD) },
    Objective { optional: true, alone: true, passage: true, ..plain("leave the Sorcerous Vault", "CTY_Main_A", Goal::Use(FROM_VAULT), Done::Far(FROM_VAULT, 150.0)) },
    // (Out of the office by the map at once: its door stands open, and one of the shop's armours, eleven metres down the gallery, falls upon whoever it sees in there without a word. Four fights with
    // the whole shop, each taken back by a save, 2026-12-30. To the waypoint nearest to the shop: the tower's portal, eight metres from that door, comes next, and from the docks it was a walk of 243 m
    // back, 2026-12-31: "a lot of walking back forth fix it", the user.)
    Objective {
        optional: true,
        needs: Some(&Done::Both(&Done::Near(CLASPED_BOOK, 12.0), &Done::SetFoot("CTY_SorcerousSundriesBasement"))),
        ..plain(OUT_OF_THE_OFFICE, "CTY_Main_A", Goal::Travel(BY_HELSIK), Done::Far(CLASPED_BOOK, 40.0))
    },
    // (Read by whoever the tome is bound to, and handed to them for it: `travel::cut_off::BOUND`.)
    Objective { optional: true, needs: Some(&Done::Both(&TOME_WAITS, &Done::Held(CODEX.0))), ..plain("read the Tharchiate Codex", "CTY_Main_A", Goal::Use(CODEX.0), CODEX_READ) },
    Objective {
        optional: true,
        guided: true,
        prefer: LAST_PAGE.0,
        avoid: LAST_PAGE.1,
        needs: Some(&Done::Both(&TOME_WAITS, &CODEX_READ)),
        ..plain("read the Necromancy of Thay's last secret", "CTY_Main_A", Goal::Use(THAY_TOME), Done::Step("FOR_DangerousBook", "FinishedTome"))
    },
    // (The book is a thing in the pack, where `Goal::Use` walks to things in the world. `Talk(GALE)` does it too, once the book is in the pack.)
    Objective {
        optional: true,
        needs: Some(&Done::Either(&Done::Held(ANNALS), &Done::Flag(KARSUS_READ))),
        with: &[GALE],
        prefer: NO_CROWN,
        avoid: CROWN,
        undo: &[KARSUS_KEPT],
        ..plain("let Gale read the Annals of Karsus", "CTY_Main_A", Goal::Talk(GALE), Done::Flag(KARSUS_READ))
    },
    // (He shows a "!" in camp and is heard there by talkers.rs without an objective; this one holds the line till he has been.)
    Objective {
        optional: true,
        needs: Some(&Done::Flag(KARSUS_READ)),
        prefer: NO_CROWN,
        avoid: CROWN,
        ..plain("hear Elminster out for Gale", "CTY_Main_A", Goal::Nights, Done::Either(&Done::Flag(ELMINSTER_MET), &Done::Flag(MYSTRA_HEARD)))
    },
    // (Never before the book is read: there is no audience then. The talk with Gale opens as he comes near the statue; he goes to her alone.)
    Objective {
        optional: true,
        needs: Some(&Done::Flag(ELMINSTER_MET)),
        with: &[GALE],
        prefer: NO_CROWN,
        avoid: CROWN,
        undo: &[MYSTRA_REFUSED],
        ..plain(TO_MYSTRA, "CTY_Main_A", Goal::Use(MYSTRA_STATUE), Done::Either(&Done::Flag(MYSTRA_HEARD), &Done::Flag(MYSTRA_REFUSED)))
    },
];
