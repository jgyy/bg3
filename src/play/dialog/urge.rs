//! The talks of a campaign the Dark Urge leads: its own nights and its father's temple, and the courtship of Karlach. Four achievements hang on what is
//! said in them and are had by no other lead of the bot's: "Embrace Your Urge" (`BG3_Quest52`), "Sins of the Father" (`BG3_Quest07`), "Hot Date"
//! (`BG3_Quest49`), and by the same campaign played on Tactician "Critical Hit" (`BG3_Quest53`).
//!
//! (The way through, out of GLO_Achievements_Gustav.txt, Act3b_LOW_BhaalTemple.txt and Act3b_Camp.txt, and bg3.wiki/wiki/The_Dark_Urge and /wiki/Karlach/Romance: the
//! urge is fought down all the way to Baldur's Gate, so that everybody lives and stays; Karlach is asked for the night of the tieflings' celebration
//! and for no other, mended twice by Dammon, and taken out to the town from the camp in the Lower City; only then Orin is met, the father's gift is
//! taken, and the brain is claimed in his name. A lead who is not the Dark Urge says none of this: see [`scenes`].)

use super::finale::Scene;
use crate::bridge::BridgeError;
use crate::play::Player;

/// The scenes for the lead of the campaign under way: these where it is the Dark Urge, none where it is anybody else.
pub(super) fn scenes(player: &Player) -> Result<&'static [Scene], BridgeError> {
    Ok(if crate::play::story::walkthrough::urge::leads(player)? { SCENES } else { &[] })
}

/// The talks, best answer first, and what never is said. (The name of a talk may hold another's: the longer name stands after the shorter, and is heard first.)
const SCENES: &[Scene] = &[
    // (Karlach at the tieflings' celebration, `CAMP_GoblinHuntCelebration_CRD_Karlach`: at 20 of approval, with nobody else courted, she asks to meet later.)
    (
        "GoblinHuntCelebration_CRD_Karlach",
        &[
            "you. me. bed. now",
            "drummed up the courage",
            "i'd really like that",
            "keep throwing",
            "i want to be with you",
            "can't stop thinking about it",
            "want to be close to you",
            "looking forward to spending more time",
            "i still want to spend time with you",
            "you really are something",
            "do-goodery in avernus",
        ],
        &["enjoy yourself tonight, karlach", "someone else", "leave.", "it's a miss this time", "stuck in the past", "just a distraction from"],
    ),
    // (The others there, and the nights they come to the host: one courtship only, or Karlach's never begins. Nobody is mocked for asking.)
    (
        "GoblinHuntTieflingCelebration_CRD",
        &[
            "just so you know, i'm spending tonight with karlach",
            "no, astarion. it's not happening",
            "sorry, but i'm not interested in you like that",
            "i'll leave you to enjoy your evening",
            "just wanted to see if my friend was all right",
            "you're a wonderful friend",
            "friends with the mighty gale",
            "not in that way",
            "leave.",
        ],
        &[
            "i want your body",
            "share my bed",
            "sharing a bed",
            "let our pleasure",
            "can't believe i'm saying",
            "persuade me",
            "another night",
            "let's do it",
            "good boy",
            "have some fun",
            "quality time",
            "i'll find you",
            "i could win you over",
            "celebrate with you",
            "all the company i need",
            "plans could change",
            "what else do you like about me",
            "wonderful <i>together",
            "more than friends",
            "what do you like about me",
            "want to dance with",
            "i want to know you better",
            "just for one night",
        ],
    ),
    ("GoblinHuntCelebration_SD_SelectNight", &["karlach.", "thinking of karlach"], &["i'm yours, minthara", "minthara.", "shadowheart", "lae'zel.", "astarion.", "gale", "wyll"]),
    // (Whoever else would have the host, before that night and after it. With nothing said of it Gale's lesson in the Weave was a kiss, the first answer offered, and the host
    // was his from the first act's camp on, 2026-12-22: Karlach asks nobody who is courting already. Halsin's offer ends in a word with her, or without her.)
    (
        "Gale_CRD_SpellTeaching",
        &["picture a hearty meal with gale", "picture nothing", "in no mood to be so close", "this feels too intimate"],
        &["picture kissing", "romantic walk", "holding hands", "good night for intimacy", "sensual", "kicking him", "severed head"],
    ),
    ("Laezel_InParty", &["i'm flattered, but the answer is 'no'"], &["share my body", "hot githyanki girlfriend", "attraction's mutual", "feel the same way", "coming on to me"]),
    (
        "ShadowHeart_InParty",
        &["i value your company... but not like that", "consider it a one-time affair"],
        &["hope there's more to come", "in a heartbeat if i could", "pick up where we left off", "perhaps we'll do it again", "i loved it"],
    ),
    (
        "Camp_Act3_CRD_HalsinRomance",
        &["i'm in a relationship. i don't want to jeopardise it", "i'm flattered - but not interested", "i just don't see you that way", "this isn't to be", "we shouldn't do this", "just a friend"],
        &["i want you", "i will speak with", "share in my heart", "you're not wrong", "i've made up my mind", "you just want to share", "i feel the same way"],
    ),
    // (Her offer before it: "Smile." had her come at the next rest, Karlach by, 2026-12-24.)
    ("CAMP_Mizora_d1ad5fc6", &["absolutely not", "i'm quite content, actually"], &["smile", "sounds delicious"]),
    (
        "CAMP_Mizora_SD_ROM",
        &["pull away", "i want none of it", "i'm ending this here", "none of the above", "get out of here, mizora", "i don't want any part of this"],
        &["show me more", "i can take it", "give it to me", "outstretched wings", "i'm ready", "gorge on", "tentative sip", "give in to", "bask in"],
    ),
    // (Minthara, their torturers dead, waits where they are told to: they are never told to.)
    ("MintharaFate_Drow", &["let's go", "we need to get out of here"], &["hide here a while", "pleasure of killing"]),
    // (The talks that hold nothing but the Urge's own answers, see `super::urge_only`: the way out of the cruelty is taken.)
    ("MintharaFate_Torture", &["reach out, try to comfort her"], &["shatter her mind", "make her nothing"]),
    ("MOO_Execution", &["put aside your torments. free them"], &["split yourselves open", "blood pools", "beg! choke", "with my own hands", "i smell a massacre"]),
    ("Torturers_Torture", &["swim out of this spiral of cruelty"], &["beg for mercy", "pulverize", "caress his thighs", "best day of your miserable life"]),
    ("YouthTraining_Teacher", &["try to stop yourself"], &["shred him", "a pathetic death"]),
    ("Drider_CaravanStart", &["stop ogling the butcher", "stand down, drider"], &["admire the grace"]),
    // (The night itself, her engine still too hot to touch: one kiss is what makes them a couple in the story's book.)
    (
        "BurningUpForYou",
        &[
            "how about just one kiss",
            "we'll make it quick. one tiny kiss",
            "it was worth it",
            "when i look at you, it's all i can think about",
            "don't have to ask me twice",
            "some magic that might help",
            "what if we cool you down",
            "take you up on your first offer",
        ],
        &["keep our distance", "need to find a solution", "hardly know each other", "not interested in you", "slow down", "burnt my face", "read a book", "not particularly"],
    ),
    ("Karlach_CRD_CoolingDownForYou", &["let me try something"], &["nothing is coming to mind"]),
    (
        "Karlach_ROM_CoolingDownForYou",
        &["absolutely worth it", "my top priority", "only one for me", "you can count on it", "saw sparks"],
        &["take things as they come", "where we are by then", "'ouch'"],
    ),
    // (Mended for good: the night after it they are partners.)
    ("Karlach_CRD_ForgingOfTheHeart", &["nothing would make me happier"], &["cross certain lines", "gone far enough", "that's it. i'm sorry", "i ever was", "i'm just confused"]),
    (
        "Karlach_SD_ROM_ForgingOfTheHeart",
        &[
            "hello, darling",
            "i'm so glad i can be close to you now",
            "lean in and kiss her",
            "i feel the same way",
            "i thought you'd never ask",
            "that sounds perfect",
            "i want to skip the talk",
            "i'm yours, karlach",
            "i can handle myself",
            "ah-ah. you first",
        ],
        &[
            "alone",
            "slow",
            "gone too far",
            "a mistake",
            "just be friends",
            "not so sure about this",
            "don't want to sleep together",
            "not ready to go all the way",
            "shift awkwardly",
            "going too far",
            "too fast",
        ],
    ),
    (
        "Karlach_CRD_MorningAfterRomance",
        &[
            "of course i do. never doubt it",
            "i adore you too",
            "i... love you",
            "we'll face them together",
            "loved being able to touch you",
            "much more than like you",
            "much more than 'like' you",
            "there she is",
        ],
        &["last night was a mistake", "yes, really", "about that", "just a joke", "messing around", "know better than that"],
    ),
    // (The night at the town, the achievement "Hot Date", given as this talk ends once "Let's go." or its like was said: `ORI_Karlach_State_WentToDate`.)
    (
        "Karlach_CRD_ROM_Date",
        &[
            "let's go.",
            "your wish is my command",
            "i'd love to go out with you",
            "ready when you are",
            "thank you - so do you",
            "already love you",
            "i love you too",
            "to us",
            "yes, we can. together",
            "after you",
            "what do you want to do now",
        ],
        &[
            "i need another minute",
            "a little while to prepare",
            "say goodnight here",
            "cliff diving",
            "orifices",
            "as friends",
            "slow things down",
            "next level",
            "not interested",
            "more of an effort",
            "don't think i can",
        ],
    ),
    // (Her fear of those who hunt her, told at a camp left with them alive: turned away she goes for good. "I always take care of my people." is worth 10 of her approval.)
    (
        "PaladinsOfTyrAndEngine",
        &[
            "i already took care of those paladins",
            "make sure they can't hurt anyone",
            "if it's that important to you",
            "i always take care of my people",
            "how the hells did you get an infernal engine",
            "i met someone who might be able to help",
            "wonder if they meant dammon",
            "there are some tieflings holed up",
            "i'll keep an eye out",
        ],
        &["we have important things to do", "not a priority", "go it alone", "leave."],
    ),
    // (In between: "Of course I do." is worth 10 of her approval, and what she is owed is told her.)
    (
        "Karlach_InParty",
        &[
            "i still can't touch you, though",
            "of course i do",
            "i always take care of my people",
            "you do have real friends now",
            "i'd love to spar",
            "i'd like to try cooling you down",
            "so happy for you. for both of us",
            "i can't wait for tonight",
            "only one for me, karlach",
            "it's you i want, karlach",
            "i want to be with you, karlach",
            "i want you, karlach",
        ],
        &["not particularly", "we should end", "break up", "see other people"],
    ),
    // (Alfira, or another bard where she lies knocked out, comes to the camp on a night of the first act and is dead by the morning, sent away or not: the
    // host's own hands, as it sleeps (Act1_ORI_DarkUrge.txt). What is left to choose is to be sorry for it.)
    (
        "MurderOfAlfira_CFM",
        &["you may join me - i'd love to have you", "why don't you join me", "you can stay - for now", "it's very dangerous", "sure - i'm happy to help", "nice to meet you", "fine - i'll help"],
        &["kill", "or die", "attack", "get out", "leave", "coward", "latrine", "everything you have", "weaklings"],
    ),
    (
        "MurderOfAlfira_SD_BloodOnHands",
        &["wash the blood away", "keep scrubbing", "attend to the body", "prepare to face the others", "wonder: what curse"],
        &["admire this", "you aren't ashamed", "you'd rather not know"],
    ),
    (
        "MurderOfAlfira_GD_MorningAfter",
        &[
            "it won't happen again, i promise",
            "tell of your amnesia",
            "i can't remember",
            "i do regret it",
            "vow: you will gain control",
            "mourn: you truly wished",
            "breathe deeply",
            "outside of my control",
            "woke up and she was dead",
            "i think i must have killed her",
        ],
        &["yes, i murdered her", "yes, i did", "annoyed me", "she was weak", "giggle", "grind your jaw", "did the right thing", "i saw nothing", "leave me"],
    ),
    (
        "DarkUrge_ButlerIntro",
        &["there will be no more barbarity", "disgusted at myself", "get away from me", "i didn't kill her", "do you know about it", "go for a walk"],
        &["bliss", "fair perfume", "sigh dreamily", "about damned time"],
    ),
    // (Isobel is not killed: Last Light would fall with her, and its tieflings. The urge turns on whoever is dearest for it the night after, and is held.)
    (
        "DarkUrge_IsobelKillOrder",
        &["i'm not going to kill isobel", "i won't let myself touch another innocent", "this isn't who i am", "haven't i done enough killing", "perhaps once, but not now", "go away"],
        &["enough, i'll do it", "should be no trouble", "i might be willing", "what must i do", "give in to the rush", "a prize", "good enough fun"],
    ),
    (
        "DarkUrge_SparedIsobel",
        &[
            "resist",
            "i will save him, whatever it takes",
            "i will save her, whatever it takes",
            "you underestimate us",
            "no chance in the hells",
            "i need to protect you",
            "fiercely fighting",
            "you are in a lot of danger",
            "i've been cursed",
            "the person you see in me",
            "it's really all right",
        ],
        &[
            // (Told of a bad dream and left to sleep, the one beside it is dead in the morning.)
            "bad dream",
            "go back to sleep",
            "surrender to the urge",
            "consider it done",
            "kill him",
            "kill her",
            "bite",
            "cut you up",
            "i'll kill isobel",
            "i'll kill the cleric",
            "i'll kill anyone",
            "without such sentimental",
            "slit your throat",
            "scoop out",
            "liquid rubies",
            "gorge themselves",
            "growl",
            "admiring",
            "end me here",
            "attack",
        ],
    ),
    ("DarkUrge_Bloodwedding", &["it is not who you", "this has gone too far", "how can you ever atone", "recall that there was another"], &["surrender to the urge", "revel in"]),
    // (Jaheira at the bed with a blade, the night after: she is told the truth, and watches over the sleeper from then on.)
    (
        "DarkUrge_CFM_BloodweddingFollowup",
        &["thank you. for everything", "tell me what i must do", "hope to be rid of it", "no control over when my body kills", "to watch over me", "let's go back to sleep"],
        &[
            "kill me then, coward",
            "bow, or die",
            "poke at minsc",
            "embrace father's power",
            "in all its vile glory",
            "doesn't matter",
            "without your guidance",
            "mine alone to choose",
            "bathing in",
            "at sword-point",
        ],
    ),
    // (Orin and the captive on her altar: "Kill him." and "Kill her." have the captive killed at once, and an ascension refused is a fight for a deserving sacrifice.)
    (
        "BhaalTemple_OM_OrinDarkUrge",
        &["is not yours to kill", "i will inflict every agony on you", "i will be his chosen", "when i reclaim my rightful place", "your foul bloodline ends here", "call upon the slayer", "attack"],
        &["kill him", "kill her", "will not fight you for it", "forget bhaal"],
    ),
    // (The father's gift, taken: the Slayer's form is "Embrace Your Urge", and `ORI_DarkUrge_State_BhaalAccepted` what the brain is claimed by. Refused, the
    // host dies of it, and wakes by Withers' hand with neither.)
    (
        "BhaalTemple_PostBattleDarkUrge",
        &[
            "i accept your gift, lord bhaal",
            "in your name, father, it will be done",
            "i live to serve your will, father",
            "i'm honoured, father. i accept your gift",
            "of course i accept",
            "i accept, father",
            "i obey, father",
            "i don't have a choice, it seems",
            "there is no escaping my fate",
            "bow your head",
        ],
        &[
            "rather die",
            "i refuse",
            "if i refuse",
            "no desire to harm",
            "choose my own path",
            "tainted me enough",
            "no need of such a power",
            "don't need any of this",
            "you cannot force me",
            "not </i>stand for that",
        ],
    ),
    // (Jaheira, and Minsc with her, who saw it: they part from the host for good, and may come to blows.)
    (
        "BhaalTemple_PostBattleDarkUrge_Acceptance",
        &["i didn't mean a word i said to bhaal", "i shall use the stone well", "let's not fight", "was going to <i>kill </i>me", "i'm not an evil person", "withdraw undetected"],
        &["out of my way", "you really think you can kill me", "cowards", "stand in my way", "bhaal below", "i care not", "fall in line", "beside father"],
    ),
    // (The brain, claimed in his name: "Sins of the Father", given with the credits. Whatever else is offered beside it is the ordinary end, which `finale` asks for where this
    // one was never earned.)
    (
        "BrainBattle_FinalDecision",
        &["claim the absolute in the name of bhaal", "what i was born to do", "still part of my design", "seizing the moment"],
        &["defy your father", "just kill the brain", "implore the emperor"],
    ),
    ("BrainBattle_FinalDecision_Nested_EvilDurge", &["run from me when we land"], &["one last kiss", "death is my reward"]),
];

#[cfg(test)]
mod tests {
    use super::super::{choose, Answer};
    use super::*;

    /// What is said of `texts` in the talk of this name, with every scene that is heard in it, as `dialog::step` lays them out.
    fn said<'a>(talk: &str, texts: &[&'a str]) -> Option<&'a str> {
        let (mut prefer, mut avoid) = (Vec::new(), Vec::new());
        for (_, wished, never) in super::super::finale::scenes().chain(SCENES).filter(|(mark, ..)| talk.contains(mark)) {
            prefer.splice(0..0, wished.iter().copied());
            avoid.extend_from_slice(never);
        }
        let offered: Vec<Answer> = texts.iter().zip(1..).map(|(text, id)| Answer { id, text: (*text).into() }).collect();
        choose(&offered, &prefer, &avoid).map(|i| texts[i])
    }

    #[test]
    fn no_scene_is_listed_twice_and_every_word_is_in_lower_case() {
        for (i, (mark, prefer, avoid)) in SCENES.iter().enumerate() {
            assert!(SCENES[..i].iter().all(|(before, ..)| before != mark && !before.contains(mark)), "{mark}: listed after its own or a longer name");
            assert!(prefer.iter().chain(*avoid).all(|word| !word.is_empty() && *word == word.to_lowercase()), "{mark}: answers are compared in lower case");
            for wished in *prefer {
                assert!(!avoid.iter().any(|never| wished.contains(never)), "{mark}: {wished:?} is both wished for and avoided");
            }
        }
    }

    #[test]
    fn karlach_is_asked_and_nobody_else() {
        let party = "CAMP_GoblinHuntCelebration_CRD_Karlach_2c76687d";
        assert_eq!(
            said(party, &["Are you enjoying yourself?", "I think I've drummed up the courage to tell you how much I like you.", "Enjoy yourself tonight, Karlach.", "Leave."]),
            Some("I think I've drummed up the courage to tell you how much I like you.")
        );
        assert_eq!(said(party, &["You know there's someone else, Karlach.", "Keep throwing.", "I appreciate that. But I'm afraid it's a miss this time."]), Some("Keep throwing."));
        let laezel = "CAMP_GoblinHuntTieflingCelebration_CRD_Laezel_5f1b";
        assert_eq!(
            said(laezel, &["Yes. I want your body, and I want it tonight.", "I'd love to share my bed with you tonight.", "Sorry, but I'm not interested in you like that."]),
            Some("Sorry, but I'm not interested in you like that.")
        );
        let gale = "CAMP_GoblinHuntTieflingCelebration_CRD_Gale3_1c";
        assert_eq!(
            said(gale, &["Don't stop now. What else do you like about me?", "The feeling's mutual - you're a wonderful friend. Though usually more... erudite."]),
            Some("The feeling's mutual - you're a wonderful friend. Though usually more... erudite.")
        );
        let astarion = "CAMP_GoblinHuntTieflingCelebration_CRD_Astarion_9";
        assert_eq!(said(astarion, &["Good boy! Let's get together tonight.", "Maybe. I'll think about it.", "No, Astarion. It's not happening."]), Some("No, Astarion. It's not happening."));
        assert_eq!(said("CAMP_GoblinHuntCelebration_SD_SelectNight_750df06d", &["Lae'zel.", "Karlach.", "Shadowheart."]), Some("Karlach."));
    }

    #[test]
    fn nobody_else_s_advances_are_taken_up() {
        let lesson = "CAMP_Gale_CRD_SpellTeaching2_4d0a0d4e";
        let pictures = [
            "Picture kissing him. With tenderness. Then, with passion.",
            "Picture a romantic walk, your hand slipped within Gale's.",
            "Picture a hearty meal with Gale, food and friendship flowing between you.",
        ];
        assert_eq!(said(lesson, &pictures), Some(pictures[2]), "the first was said on 2026-12-22, and the host was his");
        let offer = ["Yes. I want to share my body with you.", "I'm flattered, but the answer is 'no'."];
        assert_eq!(said("Laezel_InParty2_93b3f0a1", &offer), Some(offer[1]));
        let halsin = ["I will speak with Karlach.", "I want you. Consider things ended between Karlach and I.", "I'm sorry - I'm in a relationship. I don't want to jeopardise it."];
        assert_eq!(said("Camp_Act3_CRD_HalsinRomance_0f1e", &halsin), Some(halsin[2]));
    }

    #[test]
    fn the_courtship_goes_on_to_the_night_at_the_town() {
        assert_eq!(
            said("CAMP_BurningUpForYou_CFM_ROM_a5177ed5", &["Maybe we should keep our distance, then.", "How about just one kiss?", "We could... read a book."]),
            Some("How about just one kiss?")
        );
        assert_eq!(
            said("CAMP_Karlach_SD_ROM_ForgingOfTheHeart_c2fbbf85", &["I think I should probably just head to bed - alone.", "That sounds perfect.", "Easy, tiger. I don't want to move too fast."]),
            Some("That sounds perfect.")
        );
        assert_eq!(
            said("CAMP_Karlach_SD_ROM_ForgingOfTheHeart_c2fbbf85", &["Let's take things slowly.", "Lean in and kiss her.", "Shift awkwardly."]),
            Some("Lean in and kiss her."),
            "no kiss of the hag's or the hunger's is meant by it"
        );
        let date = "CAMP_Karlach_CRD_ROM_Date_2bf0d0c0";
        assert_eq!(said(date, &["I just need a little while to prepare.", "What did you have in mind?", "Let's go.", "Can we go as friends?"]), Some("Let's go."));
        assert_eq!(said(date, &["We can use my glass. To us.", "I feel you could've made a bit more of an effort."]), Some("We can use my glass. To us."));
        assert_eq!(said(date, &["I think I should say goodnight here, Karlach.", "After you."]), Some("After you."));
    }

    #[test]
    fn the_urge_is_held_until_the_temple() {
        assert_eq!(
            said("CAMP_DarkUrge_IsobelKillOrder_SD_1", &["Enough, I'll do it.", "I'm not going to kill Isobel! Last Light is doomed without her.", "A prize?"]),
            Some("I'm not going to kill Isobel! Last Light is doomed without her.")
        );
        assert_eq!(
            said("CAMP_DarkUrge_SparedIsobel_SD_1", &["Surrender to the Urge. Do your worst.", "[WISDOM] Resist. Wake her up."]),
            Some("[WISDOM] Resist. Wake her up."),
            "the dearest one lives"
        );
        assert_eq!(
            said("CAMP_DarkUrge_SparedIsobel_SD_1", &["Oh... sorry. I just had a bad dream. Go back to sleep.", "You are in a lot of danger. We need to act fast."]),
            Some("You are in a lot of danger. We need to act fast."),
            "left to sleep, she is dead in the morning"
        );
        assert_eq!(
            said("LOW_BhaalTemple_OM_OrinDarkUrge_AOM_0abe133f", &["Kill him. He is nothing to me.", "Gortash is dead. Halsin is not yours to kill."]),
            Some("Gortash is dead. Halsin is not yours to kill.")
        );
    }

    #[test]
    fn the_father_is_answered_yes_and_the_brain_claimed_for_him() {
        let gift = "LOW_BhaalTemple_PostBattleDarkUrge_94891e15";
        assert_eq!(said(gift, &["I'd rather die.", "I refuse. I will be free of you.", "I accept your gift, Lord Bhaal."]), Some("I accept your gift, Lord Bhaal."));
        assert_eq!(said(gift, &["What happens if I refuse?", "My apologies, Father. Of course I accept."]), Some("My apologies, Father. Of course I accept."));
        let witnesses = "LOW_BhaalTemple_PostBattleDarkUrge_Acceptance_dd5794c1";
        assert_eq!(said(witnesses, &["Out of my way! You look upon a god.", "Of course, I didn't mean a word I said to Bhaal."]), Some("Of course, I didn't mean a word I said to Bhaal."));
        let brain = "END_BrainBattle_FinalDecision_e5feae67";
        assert_eq!(
            said(brain, &["Defy your Father. Command the brain to destroy the tadpoles and then itself.", "Claim the Absolute in the name of Bhaal."]),
            Some("Claim the Absolute in the name of Bhaal.")
        );
        assert_eq!(said(brain, &["I'm doing what I planned to do from the beginning - taking control.", "What I was born to do."]), Some("What I was born to do."));
    }

    #[test]
    fn mizora_is_not_smiled_at() {
        let offer = "CAMP_Mizora_d1ad5fc6-6d64-e1b6-3f9d-e702a5c2d164_0";
        assert_eq!(
            said(offer, &["1. I'm not sure. I'm involved with someone else.", "2. What's the catch? What are you getting out of this visit?", "3. Smile.", "4. Absolutely not."]),
            Some("4. Absolutely not.")
        );
        assert_eq!(said(offer, &["1. Smile.", "2. Absolutely not."]), Some("2. Absolutely not."));
    }

    #[test]
    fn the_brain_is_claimed_whoever_wields_the_stones() {
        // (The game's own words, for each who may be the party's mind flayer; on this road it is the Emperor.)
        let brain = "END_BrainBattle_FinalDecision_e5feae67";
        for claim in [
            "2. Claim the Absolute in the name of Bhaal.",
            "2. <i>Claim the Absolute in the name of Bhaal. Kill the Emperor.</i>",
            "2. <i>Claim the Absolute in the name of Bhaal. Kill Orpheus.</i>",
            "2. <i>Claim the Absolute in the name of Bhaal. Betray Karlach.</i>",
        ] {
            let offered = [
                "1. <i>Defy your Father. Tell the Emperor to command the brain to die.</i>",
                claim,
                "3. Implore the Emperor to dominate the brain and rule the world, with you by his side.",
                "4. Go ahead. Command the brain to destroy all tadpoles and then itself.",
                "5. Betray the Emperor. Dominate the brain. Become the Absolute.",
            ];
            assert_eq!(said(brain, &offered), Some(claim));
        }
        for held in ["What I was born to do.", "<i>Don't worry - you're still part of my design.</i>", "<i>Seizing the moment.</i>"] {
            assert_eq!(said(brain, &["You're right - just kill the brain.", held]), Some(held), "not turned back by a companion's cry");
        }
        let after = "END_BrainBattle_FinalDecision_Nested_EvilDurge_dee4fb08";
        let run = "Run from me when we land. We will meet again at the end of days, when I shall come for you.";
        assert_eq!(said(after, &["Kill with one last kiss.", run, "You do not want to see what is to come. Death is my reward for your service."]), Some(run));
        assert!(said(after, &["You do not want to see what is to come. Death is my reward for your service."]).is_some(), "the last answer left is given, for the credits to come");
    }

    #[test]
    fn a_brain_that_is_not_the_fathers_is_ended_as_ever() {
        let brain = "END_BrainBattle_FinalDecision_e5feae67";
        assert_eq!(
            said(brain, &["Dominate the brain. Become the Absolute. Conquer the world.", "Go ahead. Command the brain to destroy all tadpoles and then itself."]),
            Some("Go ahead. Command the brain to destroy all tadpoles and then itself."),
            "the gift refused, there is nothing to claim it by"
        );
    }
}
