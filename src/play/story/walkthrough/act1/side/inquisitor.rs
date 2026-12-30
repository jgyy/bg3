//! The end of the githyanki crèche's questline: the Inquisitor, Vlaakith, the astral prison and the fight out of it (Act1b_CRE_ChainOfCommand.txt, Act1b_CRE_AstralPrison.txt; dialogs
//! `CRE_ChainOfCommand_Templar`, `..._Vlaakith`, `CRE_AstralPrison_DaisyCaveEntrance`, `..._Daisy`; bg3.wiki, "Find the Githyanki Crèche"). "The creche questline always unable to
//! complete fix that too": the user, 2026-12-25.
//!
//! The way, step by step:
//!
//! 1. The Inquisitor W'wargaz, behind the captain's barrier, is shown the artefact. Vlaakith herself appears then, and has whoever kneels and obeys enter the artefact to kill the one inside
//!    it. Who refuses her or mocks her is wished dead (`VlaakithWish`), and the last save is loaded. Lae'zel is asked to follow the party's lead: won over, she stands by it in what follows.
//! 2. The planecaster beside him takes the party into the Astral Prism. It is not left before: the room left with the planecaster lit turns the crèche on the party (`LeftTrigger`,
//!    the script's line 1829).
//! 3. A gap of 21 m is jumped in the gravity of that place (`chart::ladders::LEAPS`), and the guardian in the cave is heard out and spared: the oldest ally there is (`company::ALLIES`).
//! 4. The portal beside the cave, there only after that talk, leads back, where the Inquisitor calls it treason (`Betrayal`): the fight with him and his four, after which the whole crèche
//!    is the party's enemy, whatever was said. Its warriors are the largest experience left in the first act, and hunted down for it.
//!
//! So it comes last of all there is to do in the crèche: after its egg, its infirmary, its traders and the Blood of Lathander, and before "leave the githyanki crèche".

use super::super::*;
use super::lathander::BARRIER_DOWN;

/// The Inquisitor Ch'r'ai W'wargaz (Act1b_CRE_ChainOfCommand.txt).
const INQUISITOR: &str = "S_CRE_Templar_378ac93e-03a0-40b4-904c-f37989ac7a8c";
/// The planecaster of his office, the way into the Astral Prism.
const PLANECASTER: &str = "S_CRE_SecurtiyOfficePlanecaster_9144098a-c9c7-4425-a99d-d7375069e7b7";
/// Set once Vlaakith has lit the planecaster.
const LIT: &str = "CRE_ChainOfCommand_State_PlanecasterActive_5e5e9cb6-41d8-4a93-942d-3dca4d357561";
/// Vlaakith wishes the party dead.
const WISHED_DEAD: &str = "CRE_ChainOfCommand_Event_VlaakithWish_cbcac30e-421f-4cb3-a715-e5d047306fbc";
/// The Inquisitor's office turned on the party before it was in the Prism.
const OFFICE_HOSTILE: &str = "CRE_ChainOfCommand_State_SecurityOfficeHostile_04a08ea2-98de-4711-8cd1-9fa6e145a841";
/// The office was left with the planecaster lit and not gone through: the crèche is hostile, and Lae'zel with it (Act1b_CRE_ChainOfCommand.txt:1828-1840).
const OFFICE_LEFT: &str = "CRE_ChainOfCommand_State_LeftInquisitorOfficeBeforeEnteringAstral_f4049c49-d505-4ddf-a790-45cc29eafabb";
/// The party has entered the Astral Prism.
const ENTERED: &str = "CRE_AstralPrison_State_AstralPrisonWasEntered_2203e87a-6c7b-4aba-b2e8-e22ed96b9762";
/// The book of Orpheus's monks beside the cave.
const MONKS_BOOK: &str = "S_CRE_OrpheusMonksBook_000_88b9e680-3812-477b-8967-46d8bce18769";
/// The cave of the guardian.
const CAVE: &str = "S_CRE_DaisyCaveEntrance_446c526d-d3a0-4b22-b0b7-93713b467ff2";
/// The guardian has been talked to in the cave.
const HEARD: &str = "CRE_AstralPrison_State_DaisyDialogDone_040dd254-113c-48b5-aa2e-87ec799e7141";
/// The guardian was struck down in that talk.
const GUARDIAN_KILLED: &str = "CRE_AstralPrison_State_KilledDaisyDuringDialog_f19ad2b1-a8b8-48b8-8f38-f3c83e580f1e";
/// The portal back out of the Prism, on stage once the guardian has been talked to.
const PORTAL: &str = "S_CRE_ExitPortal_87ca4464-d8ab-4fd2-b578-678b64666939";
/// The party has left the Prism.
const LEFT: &str = "CRE_AstralPrison_Event_LeftAstralPlane_58ec28f6-be1a-4044-8fbf-4229d8482bac";
/// The Inquisitor has fallen.
const FALLEN: &str = "CRE_Templar_State_Defeated_72fed344-b60d-44f3-a895-4bfb3fee7426";
/// The crèche has turned on the party.
const TURNED: &str = "CRE_General_State_CrecheTurnedHostile_e183e7dc-c07a-4093-91dc-7814375c9582";
/// The hunt of the crèche that has turned.
pub(crate) const TURNED_HUNT: &str = "fight down the crèche that has turned on the party";
/// The walk through the halls of the crèche that has turned, once its warriors have fallen.
pub(crate) const TURNED_HALLS: &str = "explore the halls of the crèche that has turned";
/// The Inquisitor has nothing (more) to be shown.
const INQUISITOR_DONE: Done = Done::Either(&Done::Flag(LIT), &Done::Either(&Done::Flag(ENTERED), &Done::Dead(INQUISITOR)));

/// What the Inquisitor and Vlaakith are told: the artefact is brought back, the party kneels and does her will. Nobody mocks her, refuses her, keeps the artefact or
/// speaks of the voice in it: each of these ends in her wish, or in the fight before the Prism was entered. Lae'zel is asked to follow the party's lead (Persuasion).
const VLAAKITH_TOLD: (&[&str], &[&str]) = (
    &[
        "follow my lead",
        "remember the",
        "produce the artefact",
        "kneel.",
        "kneel before",
        "does it matter? i brought it back",
        "friend - i came to bring it back",
        "i didn't take the weapon from you",
        "i'm the hero who found your weapon",
        "who found your weapon",
        "i will go in and kill them",
        "i will enter the prism and kill the occupant",
        "i will do as you wish",
        "i shall do as you wish",
        "it is my greatest honour",
        "i am at your command",
        "i spoke too hastily",
    ],
    &[
        "attack",
        "never.",
        "i won't let you take it",
        "we are keeping the artefact",
        "it protects me",
        "protects me from",
        "the dark?",
        "the voice of the absolute",
        "the tadpole in my head",
        "stand tall",
        "remain standing",
        "stay standing",
        "wave politely",
        "peer into",
        "not subject to your whims",
        "maybe i'll free the one inside",
        "if you're a god",
        "a real god",
        "false god",
        "i do not 'obey'",
        "not your servant",
        "githyanki queen's bidding",
        "tyrants",
        "can't you kill",
        "can you not strike down",
        "cannot kill someone",
        "is mine",
        "but shadowheart here",
        "i cannot allow that",
        "i can't do that",
        "extraplanar entities",
    ],
);

/// What the voice at the cave and the guardian in it are told: the party comes in, has not come to kill, and lets it live. (Its mind is not probed either: that roll wins nothing.)
const GUARDIAN_TOLD: (&[&str], &[&str]) = (
    &[
        "follow the voice in",
        "yes.",
        "i haven't come to murder you",
        "i just want to talk",
        "i told vlaakith i wouldn't kill you",
        "i'm not going to kill the one",
        "you have some explaining to do",
        "perhaps i should hear you out",
        "get up",
        "i protect my allies",
        "let's get you out of here",
        "i stand by my choice",
        "let her try",
        "what's the power",
        "want you dead",
    ],
    &[
        "give me a moment",
        "no.",
        "i'm here to kill you",
        "prepare to die",
        "prepare for death",
        "stab",
        "try to kill",
        "you have to die",
        "i should have killed you",
        "shirk my duty",
        "you must perish",
        "let it be done",
        "probe into",
        "i have regrets",
        "aren't you going to resist",
    ],
);

/// The objectives, in order.
pub(crate) const LINE: &[Objective] = &[
    Objective {
        optional: true,
        rested: true,
        guided: true,
        with: &[LAEZEL],
        undo: &[WISHED_DEAD, OFFICE_HOSTILE],
        prefer: VLAAKITH_TOLD.0,
        avoid: VLAAKITH_TOLD.1,
        needs: Some(&Done::Both(&Done::PartyLevel(6), &Done::Both(&EGG_SETTLED, &Done::Flag(BARRIER_DOWN)))),
        ..plain("show the Inquisitor and Vlaakith the artefact", "CRE_Main_A", Goal::Talk(INQUISITOR), INQUISITOR_DONE)
    },
    // (At once, with nothing else gone to on the way: see the module's second point.)
    // (Held: Lae'zel waits by the planecaster, out of the party, from Vlaakith's order on, comes back as the artefact is set in it, and turns on the party for good
    // the moment one of it leaves the office before (Act1b_OriginMoments_Laezel.txt:222-306). Given up for a question declined four times, it was walked out on
    // and she was lost, 2026-12-25: "i cannot have laezel turn against us at all cost". That office left so is taken back by the last save, whatever else is on.)
    Objective {
        optional: true,
        held: true,
        unsaved: true,
        stays: true,
        sleepless: true,
        undo: &[WISHED_DEAD, OFFICE_LEFT],
        prefer: VLAAKITH_TOLD.0,
        avoid: VLAAKITH_TOLD.1,
        needs: Some(&Done::Flag(LIT)),
        ..plain("enter the Astral Prism by the Inquisitor's planecaster", "CRE_Main_A", Goal::Use(PLANECASTER), Done::Flag(ENTERED))
    },
    // (Held: nothing else leads out of the Prism, and given up it would stand there for good.)
    Objective {
        optional: true,
        held: true,
        stays: true,
        undo: &[GUARDIAN_KILLED],
        prefer: GUARDIAN_TOLD.0,
        avoid: GUARDIAN_TOLD.1,
        needs: Some(&Done::Both(&Done::Flag(ENTERED), &Done::Near(CAVE, PRISM_WIDE))),
        ..plain("hear the guardian of the Astral Prism out in the cave", "CRE_Main_A", Goal::Use(CAVE), Done::Either(&Done::Flag(HEARD), &Done::Flag(LEFT)))
    },
    // (On the way to the portal, and worth its experience: Orpheus's monks tell of him.)
    Objective {
        optional: true,
        stays: true,
        needs: Some(&Done::Both(&Done::Flag(HEARD), &Done::Near(CAVE, PRISM_WIDE))),
        ..plain("read the book of Orpheus's monks in the Astral Prism", "CRE_Main_A", Goal::Use(MONKS_BOOK), Done::Either(&Done::Held(MONKS_BOOK), &Done::Flag(LEFT)))
    },
    // (The fight waits at its other end: healed and fed before it, as at any hard one.)
    Objective {
        optional: true,
        held: true,
        needs: Some(&Done::Both(&Done::Flag(HEARD), &Done::Near(CAVE, PRISM_WIDE))),
        ..plain("leave the Astral Prism by its portal", "CRE_Main_A", Goal::Use(PORTAL), Done::Either(&Done::Flag(LEFT), &Done::Far(CAVE, PRISM_WIDE)))
    },
    Objective {
        optional: true,
        stays: true,
        sleepless: true,
        needs: Some(&Done::Both(&Done::Flag(LEFT), &IN_CRECHE)),
        focus: &["S_CRE_SecurityOfficer01", "S_CRE_SecurityOfficer02", "S_CRE_IntelligenceOfficer03", "S_CRE_IntelligenceOfficer04", "S_CRE_Templar_"],
        ..plain("strike the Inquisitor down", "CRE_Main_A", Goal::Attack(INQUISITOR), Done::Either(&Done::Flag(FALLEN), &Done::Dead(INQUISITOR)))
    },
    // (Not from the chamber of the Blood, which no walk leads out of: taken up there with the mace in hand, it had six of the warriors out of reach and was given up, and the party came back among
    // them for the infirmary's parasites a minute later, 2026-12-30.)
    Objective {
        optional: true,
        ground: Ground::Around(CRECHE_WAYPOINT, CRECHE_WIDE),
        needs: Some(&Done::Both(&Done::Flag(TURNED), &Done::Far(super::lathander::PANEL, BLOOD_WIDE))),
        ..plain(TURNED_HUNT, "CRE_Main_A", Goal::Hunt, Done::GivenUp(TURNED_HUNT))
    },
];

/// Its halls, dormitories and stores with nobody left to mind: come back for later they are a land away. (After the infirmary's parasites, where the hunt ends: explored first, the party went out
/// by the upper floor, by the map to the entrance and 146 m back down for them, 2026-12-29.)
pub(crate) const HALLS: &[Objective] = &[Objective { optional: true, needs: Some(&Done::Flag(TURNED)), ..plain(TURNED_HALLS, "CRE_Main_A", Goal::Explore, Done::GivenUp(TURNED_HALLS)) }];

/// How far the chamber of the Blood of Lathander and the corridor before it reach from its panel, in metres (the crèche's halls begin some 150 m off).
const BLOOD_WIDE: f64 = 100.0;

/// How far the rocks of the Astral Prism reach from the guardian's cave, in metres (the crèche lies some 1,100 m off).
const PRISM_WIDE: f64 = 150.0;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::dialog::{choose, Answer};

    /// The answers offered, as the game shows them.
    fn offered(texts: &[&str]) -> Vec<Answer> {
        texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: (*t).to_string() }).collect()
    }

    /// The answer the lists `told` pick among `texts`.
    fn picked(told: (&[&str], &[&str]), texts: &[&'static str]) -> Option<&'static str> {
        choose(&offered(texts), told.0, told.1).and_then(|id| texts.get(id).copied())
    }

    #[test]
    fn vlaakith_is_knelt_to_and_obeyed() {
        // (`CRE_ChainOfCommand_Vlaakith_OM_Laezel_COM`, its answers as the game's files have them.)
        assert_eq!(picked(VLAAKITH_TOLD, &["<i>Stay standing, exactly as you are.</i>", "<i>Kneel.</i>", "<i>Wave politely.</i>"]), Some("<i>Kneel.</i>"));
        let order = [
            "If you're a god, do it yourself.",
            "No. In fact, maybe I'll free the one inside. ",
            "Yes. I will enter the Prism and kill the occupant. ",
            "I just think a real god could kill whoever she wants.",
        ];
        assert_eq!(picked(VLAAKITH_TOLD, &order), Some(order[2]));
        let taken = ["Neither. It is mine by rights.", "I didn't take the weapon from you, but I <i>am</i> returning it. "];
        assert_eq!(picked(VLAAKITH_TOLD, &taken), Some(taken[1]));
        let laezel = ["Can't you kill them yourself? I thought 'gods' were all-powerful. ", "[PERSUASION] Follow my lead. You need to trust me, whatever comes next."];
        assert_eq!(picked(VLAAKITH_TOLD, &laezel), Some(laezel[1]));
        let hasty = ["No. I am not your servant to be commanded on whim.", "I spoke too hastily - please forgive me. "];
        assert_eq!(picked(VLAAKITH_TOLD, &hasty), Some(hasty[1]));
    }

    #[test]
    fn the_guardian_is_heard_out_and_lives() {
        assert_eq!(picked(GUARDIAN_TOLD, &["Give me a moment first. ", "<i>Follow the voice in. </i>"]), Some("<i>Follow the voice in. </i>"));
        assert_eq!(picked(GUARDIAN_TOLD, &["Yes. ", "No. "]), Some("Yes. "));
        let come = ["<i>Stab them.</i>", "I haven't come to murder you. I just want to talk. ", "A goddess asked me to kill you. I have no choice. You have to die."];
        assert_eq!(picked(GUARDIAN_TOLD, &come), Some(come[1]));
        let end = ["Then let it be done. Prepare for death.", "Get up. You will not die today.", "I will not shirk my duty."];
        assert_eq!(picked(GUARDIAN_TOLD, &end), Some(end[1]));
    }

    #[test]
    fn the_crèche_is_turned_on_the_party_only_once_its_egg_is_settled() {
        assert!(matches!(LINE[0].needs, Some(Done::Both(_, Done::Both(egg, _))) if **egg == EGG_SETTLED));
        let at = |name: &str| super::super::super::MAIN_LINE.iter().position(|o| o.name == name);
        assert_eq!(LINE.last().map(|o| o.name), Some(TURNED_HUNT));
        assert!(at(TURNED_HUNT) < at("take the parasite of the infirmary's office") && at("take the parasite of the infirmary's office") < at(TURNED_HALLS), "where the hunt ends");
    }
}
