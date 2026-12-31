//! "Free the Artist" to its end, which no campaign had come to (the audit of all journals, 2026-12-27): Oskar Fevras, bought free of the Zhentarim in the first act, is home at Lady
//! Jannath's estate in the Lower City and possessed. The spirits about him are put down and he is knocked out, never killed; the note by the hidden door of his atelier tells of it, and his own likeness, set
//! on the easel before it, opens it; the cursed portrait in there is struck with the Torch of Revocation (out of Mystic Carrion's chest); and the ghost that comes out of it is talked round. (Act3b_LOW_OskarsBeloved.txt; the
//! dialogs LOW_OskarsBeloved_PossessionScene, _Kerri, _OskarPostCombat.) Nobody leaves the house between the portrait and the talk: Oskar dies of it.

use super::super::allies::errands::REVOCATION;
use super::super::allies::spoils::SCROLL;
use super::super::allies::LORROAKAN_DEAD;
use super::super::ending::BLOW;
use super::super::*;

/// Oskar Fevras, the painter.
const OSKAR: &str = "S_GLO_DoubtingArtist_3ae152be-8ff6-420c-81a0-68d6a55cd5bd";
/// Lady Jannath, who loves him.
const JANNATH: &str = "S_LOW_Jannath_f64fa57e-8061-4eb4-8d46-1ac743e1852d";
/// The note that tells of the hidden door, once it is read.
const DOOR_NOTE: &str = "S_LOW_AtelierDoorNote_eda67de2-1682-4fda-9402-2bd948a3e3ab";
/// The easel before the hidden door of the atelier, which opens it once Oskar's own likeness stands on it.
const EASEL: &str = "S_UNI_OskarInteractableEasel_bf01a01b-5d2d-46f7-9e1f-32358d231908";
/// Oskar's likeness, by the easel. (Any other of the portraits there burns, and calls a fiend up.)
const LIKENESS: &str = "S_UNI_LOW_OskarPortrait_1836435f-a6c0-4ed0-9be3-7a64bd391e85";
/// The cursed portrait behind it.
pub(crate) const PORTRAIT: &str = "S_LOW_KerriPortrait_5815b9d5-052d-480a-a207-c455eda33f92";
/// The house is haunted: Oskar is home, and possessed.
const HAUNTED: Done = Done::Flag("LOW_OskarsBeloved_State_HauntingHappening_a93014c2-fca7-4ab1-b2f3-ee674737fc7d");
/// The party has seen him so, and the spirits fight.
const SEEN: Done = Done::Flag("LOW_OskarsBeloved_State_TurnBasedPossession_ddb51d84-4944-48b7-9322-d9e41ff43e4a");
/// He was brought to his senses' end, alive: the haunting rests.
const QUELLED: Done = Done::Both(&SEEN, &Done::Unset("LOW_OskarsBeloved_State_HauntingHappening_a93014c2-fca7-4ab1-b2f3-ee674737fc7d"));
/// Jannath has asked the party to look in the atelier.
const ASKED: Done = Done::Flag("LOW_Jannath_State_GivenQuestToCheckAtelier_a85271fa-cbd8-4f9a-97f3-23dd0776fe4e");
/// The hidden door stands open.
const PORTRAIT_SEEN: Done = Done::Flag("LOW_OskarsBeloved_State_SeenKerriPortrait_33e38cf7-eede-4085-a0da-8d90205af858");
/// The portrait is gone, and what was in it is out.
const PORTRAIT_GONE: Done = Done::Flag("LOW_OskarsBeloved_State_PortraitDestroyedRevocation_52748963-091f-4be5-994a-bb95da0d98ac");
/// The ghost has left, talked round or beaten.
const GHOST_GONE: Done = Done::Either(
    &Done::Flag("LOW_OskarsBeloved_Event_ConvincedKerriToLeave_eb5b448c-1d84-4b98-bd79-4f1e8627ae71"),
    &Done::Flag("LOW_OskarsBeloved_State_AllFinalEnemiesPermaDefeated_5c1eeb4a-b09d-42f2-bbc2-f606fcbfc899"),
);
/// Oskar has thanked the party: he stays with Jannath, or goes his way.
const THANKED: Done =
    Done::Either(&Done::Flag("LOW_Oskar_State_StayedAfterPosession_4e309497-441c-49ee-a4dc-991f8865f85e"), &Done::Flag("LOW_Oskar_State_Leaving_da5734d2-74ad-4e35-92e6-d477ece23571"));

/// The artist's quest in the Lower City.
pub(crate) const LINE: &[Objective] = &[
    // (The spirits of the corridor throw what lies about at whoever comes by, till Oskar is quelled: gone through, not kept clear of. The party turned back at the bedroom's door, 2026-12-28.)
    Objective {
        optional: true,
        rested: true,
        braves: true,
        needs: Some(&HAUNTED),
        knock_out: &[OSKAR],
        focus: &["S_LOW_Poltergeist"],
        ..plain("look for Oskar at Lady Jannath's estate", "CTY_Main_A", Goal::Reach(OSKAR, 6.0), Done::Either(&SEEN, &Done::Dead(OSKAR)))
    },
    Objective {
        optional: true,
        needs: Some(&SEEN),
        knock_out: &[OSKAR],
        focus: &["S_LOW_Poltergeist"],
        ..plain("quell what has hold of Oskar", "CTY_Main_A", Goal::Attack(OSKAR), Done::Either(&QUELLED, &Done::Dead(OSKAR)))
    },
    Objective {
        optional: true,
        needs: Some(&QUELLED),
        prefer: &["what happened", "how can i help", "i'll help", "i'll look", "atelier"],
        avoid: &["attack", "leave him", "not my problem", "kill"],
        ..plain("ask Lady Jannath what ails Oskar", "CTY_Main_A", Goal::Talk(JANNATH), Done::Either(&ASKED, &Done::Either(&PORTRAIT_GONE, &Done::Dead(JANNATH))))
    },
    Objective { optional: true, needs: Some(&QUELLED), ..plain("read the note by Oskar's hidden atelier", "CTY_Main_A", Goal::UseOnce(DOOR_NOTE), PORTRAIT_SEEN) },
    // (Locked, and pulled at four times over in vain. The house's skulls clap their thunder at whoever goes by until the cursed portrait is no more, Oskar quelled or not: gone in for with the
    // torch in hand, and through to the portrait with no night between. With one of the party at 110 of 187 it went to camp from the corridor, and had to come back through it, 2026-12-28.)
    Objective {
        optional: true,
        sleepless: true,
        needs: Some(&Done::Both(&QUELLED, &Done::Held(REVOCATION))),
        ..plain("take Oskar's likeness by the easel", "CTY_Main_A", Goal::Take(LIKENESS), Done::Either(&Done::Held(LIKENESS), &PORTRAIT_SEEN))
    },
    Objective {
        optional: true,
        sleepless: true,
        needs: Some(&Done::Held(LIKENESS)),
        ..plain("set Oskar's likeness on the easel of his atelier", "CTY_Main_A", Goal::Socket(EASEL, &[LIKENESS], 1), PORTRAIT_SEEN)
    },
    Objective {
        optional: true,
        sleepless: true,
        needs: Some(&Done::Both(&PORTRAIT_SEEN, &Done::Held(REVOCATION))),
        ..plain("strike the cursed portrait with the Torch of Revocation", "CTY_Main_A", Goal::Cast(BLOW, PORTRAIT), PORTRAIT_GONE)
    },
    Objective {
        optional: true,
        held: true,
        sleepless: true,
        needs: Some(&PORTRAIT_GONE),
        prefer: &["calm yourself, shade", "what happened to you", "you had a message", "kind and gentle", "share it - let it set you free"],
        avoid: &["attack", "leave oskar to his fate", "i'll destroy", "take him"],
        ..plain("talk round the ghost that was in the portrait", "CTY_Main_A", Goal::Reach(OSKAR, 4.0), Done::Either(&GHOST_GONE, &Done::Dead(OSKAR)))
    },
    Objective {
        optional: true,
        needs: Some(&GHOST_GONE),
        prefer: &["long and happy marriage", "what will you do now", "about my payment"],
        avoid: &["attack", "make me sick"],
        ..plain("hear Oskar's thanks", "CTY_Main_A", Goal::Talk(OSKAR), Done::Either(&THANKED, &Done::Dead(OSKAR)))
    },
    // (Five metres from where Oskar was quelled, for the levers of Ramazith's Tower: fetched after the wizard's death it was a way across the city and back, 2026-12-31.)
    Objective {
        optional: true,
        unwatched: true,
        needs: Some(&QUELLED),
        ..plain("take the scroll that shows the unseen from the Jannath estate", "CTY_Main_A", Goal::Take(SCROLL), Done::Either(&Done::Held(SCROLL), &Done::Flag(LORROAKAN_DEAD)))
    },
];
