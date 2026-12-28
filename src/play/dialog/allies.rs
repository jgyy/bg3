//! The talks in which an ally of the party is won or lost by what is said (the user's wish, 2026-12-20: as many allies alive as possible).
//! Each is met by the story's own doing wherever it happens, so each is known by a part of its name, as the scenes of `answers` are; every
//! word below is the game's own, out of the dialog named (read from the game's data with `probes/dialog.py`).

use super::finale::Scene;

/// The talks, best answer first, and what never is said.
pub(super) const SCENES: &[Scene] = &[
    // (Orin, as a githyanki, in the camp at night (Act3_GEN_OrinsAbduction.txt): Lae'zel holds Yenna, a child in the camp, for the shapeshifter
    // she is told of, and kills her at "Do it.", at "We can't take the risk, Yenna.", at "It's your decision" and at "Kill her" (the flag
    // `LOW_BhaalTemple_State_OrinLaezelKillsYenna`), and at a failed "Let her go, Lae'zel." (Intimidation) or "There's something we're not
    // seeing here." (Persuasion), the two rolls that stop her. The girl lost is a save loaded (`company::lost`); these are what goes before.)
    (
        "CAMP_OrinAbduction_CFM_Laezel",
        &["let her go, lae'zel.", "there's something we're not seeing here", "explain yourself, yenna", "what in the hells is going on here"],
        &["do it.", "can't take the risk", "no part in this", "kill her", "get it over with", "i don't care if she's orin"],
    ),
    // (Sarevok's court (Act3b_LOW_MurderTribunal.txt): "I brought Jaheira here as an offering", "But I do bring an offering, Sarevok.
    // You've already met Minsc", "Let Minsc and Jaheira be my offerings" and "take him as my offering instead" each set the flag of an
    // offered sacrifice, and the blood baptism that follows kills whom they name: Minsc, Jaheira, or both, and with Minsc dead Jaheira leaves.
    // The fight with him is the way on that costs nobody: "I will not worship Bhaal." ends the talk in it.)
    ("LOW_MurderTribunal_Sarevok_", &["i will not worship bhaal"], &["my offering", "my offerings", "an offering", "as an offering", "i will make bhaal proud"]),
    // (The kuo-toa's high priest, once the false god is down: "Go out and build me an army." is the one answer that sets
    // `END_GatherYourAllies_Event_KuotoaPromisedENDSupport`, and the kuo-toa stand by the party in the last battle. Every other commandment
    // is harmless and gains nothing; the sacrifices of the old rites are never chosen, see `scenes::SCENES`.)
    ("UND_KuoToaGod_HighPriest", &["go out and build me an army"], &["sacrifice"]),
    // (Gale's night under the stars, the Annals of Karsus read: every kiss after "whatever you need of me" and every yes to his godhood is a push towards the crown
    // (`ORI_Gale_Event_PushTowardsCrown`), and he is the harder to talk out of it at the end; three were given by the first answers of the list, 2026-12-28. Loved as he is, he is pushed away
    // from it, and the night ends no worse for it.)
    (
        "CAMP_Gale_CRD_ROM_BeMyGod",
        &[
            "you should forget it",
            "close your eyes",
            "you're still determined to do this",
            "i don't need the stars, gale",
            "are you saying you want to ascend",
            "for the man that you are",
            "stop his protests with a kiss",
            "perhaps you're overreaching",
            "this is best forgotten",
            "plenty, in time",
            "already everything i need you to be",
            "you will match karsus' folly",
            "to me than magic, gale",
        ],
        &[
            "whatever you need of me",
            "kiss him",
            "answer him with a kiss",
            "say nothing",
            "make us a new world",
            "the crown must be ours",
            "then i will believe too",
            "voiced my support",
            "no matter what you want",
            "always have, always will",
        ],
    ),
    // (The Foundry once the Steel Watch is down (LOW_SteelWatchFoundry_Outcome): Wulbren wants the Gondians dead. "I won't let you hurt the
    // Gondians.", "Toobin has suffered enough" and every Intimidation to make him walk away fail into his fight and his death, and
    // "Wulbren makes a good point", "Sorry, Toobin" and "You owe me" side with him, and Zanner Toobin and the Gondians die. Barcus talked into
    // taking Wulbren's place ("What say you, Barcus?", a Persuasion that sets `LOW_SteelWatchFoundry_BarcusIsLeader`) ends the talk without
    // a blow whether the roll holds or not: the Ironhands go with Barcus, or Wulbren leaves the city alive.)
    (
        "LOW_SteelWatchFoundry_Outcome",
        &["what say you, barcus", "need a new leader", "excellent leader", "lead the ironhand gnomes", "take wulbren's place", "you've won", "i won't watch as you poison your soul"],
        &[
            "i won't let you hurt the gondians",
            "toobin has suffered enough",
            "wulbren makes a good point",
            "this is it for you",
            "you owe me",
            "i know a hundred ways",
            "walk away",
            "retreat",
            "leave, wulbren",
            "burn you",
            "split you",
            "slit your throat",
        ],
    ),
    // (The owlbear cub at the camp's fire, its first night (`CAMP_OwlbearCub_CRD_1`): food held out and handed over sets
    // `CAMP_OwlbearCub_State_Friend`, which makes it and Dammon allies in the last battle. "Go ahead. Eat." and every blow, charge or
    // standing the ground are rolls that end in its attack and its loss, and "On second thought, I'll have it myself." in one too.)
    (
        "CAMP_OwlbearCub_CRD_1",
        &["i have food", "come on, then. take it", "are you injured", "you are strong", "fetch a piece of food", "toss the food", "keep your distance"],
        &["go ahead. eat", "on second thought", "eat the food", "attack him", "go away", "brace yourself", "meet his charge", "prove it", "don't look very strong", "keep the food held"],
    ),
    // (Its second and last night, back with a wound (`CAMP_OwlbearCub_CRD_2`): calmed, the wound shown and tended, it sets
    // `CAMP_OwlbearCub_State_BecameCampFollower` and stays for good; left, scared off or struck it is put off the stage as the talk ends and never
    // comes again (GLO_CAMP_OwlbearCub.txt, "Owlbear fooping/running away after camp night dialog"). Whatever objective the night falls in: the
    // walkthrough's own wishes for it held only while its nights were the step played, and the cub of the second run was lost alive, off the
    // stage by its wander trigger, 2026-12-20: "is owlbear alive? if not can help fix the code".)
    (
        "CAMP_OwlbearCub_CRD_2",
        &[
            "whisper to calm",
            "let me see",
            "i can help you. just stay calm",
            "let me take a look",
            "attempt to heal",
            "hold still. i'll make it better",
            "try cleaning the wound",
            "come here. i'll clean it for you",
            "go on, then. you're all better",
            "pet him",
        ],
        &["wave your arms", "attack", "get out of here", "out of my camp", "leave", "barely a scratch", "leg will fall off", "end up like mother"],
    ),
    // (The Emperor's gift on the astral shore, the Astral-Touched Tadpole (INT_EmperorRevealed_AfterOrpheus): "Open your mind to the tadpole." evolves the host
    // and leaves the tadpole in the pack for the companions (`INT_EmperorRevealed_Event_GiveAstralTadpole`); "Eat it." evolves the host alone and sets
    // `GLO_Tadpole_Event_AstralTouchedTadpoleEaten`: "if you had opened your mind to it rather than consuming it, your allies could have taken advantage of
    // its power as well". Eaten on 2026-12-20; the user: "it got eaten up revert save such that every party member use it".)
    ("INT_EmperorRevealed_AfterOrpheus", &["open your mind to the tadpole"], &["eat it", "stomp on it", "i'd rather not", "won't do it", "changed my mind"]),
    // (The same gift taken out of the pack, or communed with by a companion who has agreed to (GLO_Tadpole_UseAstralTadpole, begun by the story a moment
    // after their talk): opened to, never eaten, crushed or put away.)
    (
        "GLO_Tadpole_UseAstralTadpole",
        &["open your mind to it", "let the tadpole transform you", "let the tadpole in"],
        &["eat the tadpole", "crush it", "stomp on the tadpole", "put it away", "put the tadpole away"],
    ),
    // (Moonrise's guards and masters, whatever errand brings the party to them: Minthara awaits her judgement in the hall and lies in the prison under it, and
    // a fight with the towers takes her. The guard of the bridge spoke first, on the way to a vat on the docks, and with no step of the visit under way was told
    // "Great news: I'm here to take your head.", which Karlach likes: the whole hall rose, and Minthara died in it, 2026-12-23. The user: "cannot save minthara
    // that way. rescue her first then fight".)
    ("MOO_EntranceCheckpoint", &["in her name", "what news inside"], &["take your head", "imminent death"]),
    ("MOO_Docks_Checkpoint", &["in her name", "what news inside"], &["take your head", "imminent death"]),
    ("MOO_Executioner", &[], &["send you to join him", "running your errands", "yet to kill you", "free the rest of the prisoners"]),
    (
        "MOO_Execution",
        &["release them", "free them", "loyal servant", "watch and say nothing"],
        &["fight me", "trial by combat", "decide in", "true strength", "with my own hands", "kill her", "beg! choke!", "split yourselves", "ever stopped you"],
    ),
    ("MOO_Jailbreak_Warden", &[], &["snuck the prisoners out"]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_scene_is_listed_twice_and_none_is_empty() {
        let mut marks: Vec<&str> = SCENES.iter().map(|(mark, ..)| *mark).collect();
        marks.sort_unstable();
        marks.dedup();
        assert_eq!(marks.len(), SCENES.len());
        assert!(SCENES.iter().all(|(mark, prefer, avoid)| !mark.is_empty() && !(prefer.is_empty() && avoid.is_empty())));
    }

    #[test]
    fn nothing_wished_for_is_also_avoided() {
        for (mark, prefer, avoid) in SCENES {
            for wished in *prefer {
                assert!(!avoid.iter().any(|never| wished.contains(never) || never.contains(wished)), "{mark}: {wished:?} is both wished for and avoided");
            }
        }
    }

    #[test]
    fn every_fragment_is_in_lower_case() {
        for (_, prefer, avoid) in SCENES {
            assert!(prefer.iter().chain(*avoid).all(|f| *f == f.to_lowercase()), "answers are compared in lower case");
        }
    }

    #[test]
    fn the_wishes_pick_the_answers_that_spare_the_ally() {
        use super::super::{choose, Answer};
        let offered = |texts: &[&str]| -> Vec<Answer> { texts.iter().zip(1..).map(|(text, id)| Answer { id, text: (*text).into() }).collect() };
        let (_, prefer, avoid) = SCENES.iter().find(|(mark, ..)| mark.contains("Laezel")).copied().unwrap();
        let menu = offered(&["Do it.", "We can't take the risk, Yenna. I'm sorry.", "Let her go, Lae'zel.", "It's your decision Lae'zel. I want no part in this."]);
        assert_eq!(choose(&menu, prefer, avoid), Some(2), "the one that stops her, not the three that let her");
        let (_, prefer, avoid) = SCENES.iter().find(|(mark, ..)| mark.contains("Sarevok")).copied().unwrap();
        let menu = offered(&["But I do bring an offering, Sarevok. You've already met Jaheira.", "I will not worship Bhaal. Though I am his spawn, he is no father of mine."]);
        assert_eq!(choose(&menu, prefer, avoid), Some(1));
        let menu = offered(&["Fine, Sarevok. If he won't obey - take him as my offering instead.", "We're not here to dig up old feuds. I seek a path to the Temple of Bhaal."]);
        assert_eq!(choose(&menu, &[], avoid), Some(1), "no offering is made when another answer is there");
        let (_, prefer, avoid) = SCENES.iter().find(|(mark, ..)| mark.contains("Foundry")).copied().unwrap();
        let menu =
            offered(&["Toobin has suffered enough - I won't let him hurt him.", "Walk away, Wulbren - I won't ask twice.", "Perhaps the Ironhand Gnomes need a new leader. What say you, Barcus?"]);
        assert_eq!(choose(&menu, prefer, avoid), Some(2), "Barcus is made leader: no blow, and nobody dies");
        let menu = offered(&["I won't let you hurt the Gondians.", "Wulbren makes a good point - you must die for the city, Gondians.", "Wulbren - enough! I won't watch as you poison your soul."]);
        assert_eq!(choose(&menu, prefer, avoid), Some(2), "and the one that talks on, not the two that fight or side with him");
        let (_, prefer, avoid) = SCENES.iter().find(|(mark, ..)| mark.contains("EmperorRevealed")).copied().unwrap();
        let menu = offered(&["What is it?", "Eat it.", "Open your mind to the tadpole.", "[DETECT THOUGHTS] Probe at the tadpole's intentions.", "[WISDOM] No, I won't do it."]);
        assert_eq!(choose(&menu, prefer, avoid), Some(2), "the gift is opened to, and left for the companions");
        let menu = offered(&["Eat it.", "Open your mind to the tadpole.", "[WISDOM] No, I won't do it."]);
        assert_eq!(choose(&menu, &[], avoid), Some(1), "never eaten, whatever else is wished for");
        let (_, prefer, avoid) = SCENES.iter().find(|(mark, ..)| mark.contains("UseAstralTadpole")).copied().unwrap();
        let menu = offered(&["Let the tadpole transform you.", "Put the tadpole away - you don't need it right now."]);
        assert_eq!(choose(&menu, prefer, avoid), Some(0));
        let menu = offered(&["Open your mind to it.", "Eat the tadpole.", "Drop it on the ground and crush it.", "Put it away  - out of sight, out of mind."]);
        assert_eq!(choose(&menu, prefer, avoid), Some(0));
        let (_, prefer, avoid) = SCENES.iter().find(|(mark, ..)| mark.contains("EntranceCheckpoint")).copied().unwrap();
        let menu = offered(&["Great news: I'm here to take your head.", "'Welcome back'? I've never been here before.", "Little from the field. What news inside?"]);
        assert_eq!(choose(&menu, prefer, avoid), Some(2), "Moonrise is walked into in peace: Minthara is in it");
        assert_eq!(choose(&menu[..2], &[], avoid), Some(1));
        let (_, prefer, avoid) = SCENES.iter().find(|(mark, ..)| mark.contains("KuoToa")).copied().unwrap();
        let menu = offered(&["A better name than 'Mahkloompah', for one.", "Go out and build me an army.", "No more blood rituals."]);
        assert_eq!(choose(&menu, prefer, avoid), Some(1));
    }
}
