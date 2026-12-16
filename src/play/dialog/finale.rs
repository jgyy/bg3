//! The talks of the last battle, the docks and the party six months after: what is said in each for the best of the story's ends, and
//! what never is. Whoever is pursued, they are met by the story's own doing, so they are known by the talk's name.
//!
//! (The end aimed at, the user's wish of 2026-12-16 and bg3.wiki/wiki/Endings: the Emperor wields the stones and nobody of the party
//! turns mind flayer; the brain is told to destroy the tadpoles and itself; Lae'zel stays in Faerûn, Gale hands the crown to Mystra,
//! Karlach goes back to Avernus with Wyll. Every word below is the game's own, out of the dialogs named.)

/// A talk known by a part of its name: what to say in it, best first, and what never to say (see `super::answers::SCENES`).
pub(super) type Scene = (&'static str, &'static [&'static str], &'static [&'static str]);

/// The level the last battle and the docks are in.
pub(super) const LEVEL: &str = "END_Main";
/// The talks of the finale whose failed checks are not rolled again: the points of inspiration are kept for the one check that counts, a 30
/// on the docks that keeps Lae'zel in Faerûn. (The brain at the pool cannot be beaten, its last roll asks for 99; the guards who run and
/// Voss' ambush go on either way.)
const POINTS_KEPT: &[&str] = &["MorphicPool_NetherbrainConfrontation", "END_LastStand", "VossEncounter_VossAmbush"];

/// Whether the points of inspiration are kept, whatever is rolled, in one of the talks `running`.
pub(super) fn keeps_points<'a>(mut running: impl Iterator<Item = &'a String>) -> bool {
    running.any(|d| POINTS_KEPT.iter().any(|mark| d.contains(mark)))
}

/// Every scene of the two, in order.
pub(super) fn scenes() -> impl Iterator<Item = &'static Scene> {
    FINALE.iter().chain(PARTY)
}

/// The talks before the last battle, atop the brain and on the docks.
const FINALE: &[Scene] = &[
    // (The brain at the Morphic Pool: no roll beats it, and the party wakes in the prism whatever is said but these.)
    ("MorphicPool_NetherbrainConfrontation", &["dominate the brain", "nothing is immune"], &["allow the brain", "bow before", "submit", "give up"]),
    // (The companions' own fears of it, on the way there and in the prism.)
    (
        "IllithidOptions_WRD",
        &[
            "we're not considering it",
            "we came this far together",
            "never ask you to make such a sacrifice",
            "give the stones to the emperor",
            "i'll give the stones",
            "none of us is turning",
            "our only option",
            "i know what i need to do",
        ],
        &["call on you to use the orb", "if this is what you really want", "if the time comes", "karlach wants to transform", "free orpheus", "sacrifice to make", "want it to be me", "attack"],
    ),
    // (The Emperor takes the stones and the prince's mind. Refused, he goes over to the brain; a devil then bargains for the crown.)
    (
        "IllithidOptions_Assimilation",
        &[
            "take the stones. i trust you",
            "release the netherstones to the emperor",
            "do as the emperor says",
            "give the stones to the emperor",
            "not going to be a mind flayer",
            "assimilation is our only option",
            "you can't defeat the netherbrain and end",
            "i'll do it later",
            "when you say 'assimilate'",
        ],
        &[
            "free orpheus",
            "never trust you",
            "kill you",
            "i want to be a mind flayer",
            "make me a mind flayer",
            "will become",
            "i accept",
            "open your mind",
            "wield the stones myself",
            "let me wield",
            "gale's orb",
            "attack",
            "becoming an illithid",
        ],
    ),
    ("RaphaelLastChance", &["never", "not a chance"], &["deal.", "i don't have a choice", "willing to negotiate"]),
    // (The speech before the allies: the one of them best heard speaks, or the party does. The crown is not what it is fought for.)
    ("GatherYourAllies_GatheredAllies", &["look to jaheira", "look to minsc", "guardians of the city", "embrace your courage"], &["take control of its crown"]),
    // (The guards who run from the Upper City: talked round, they stand with the party.)
    ("END_LastStand", &["fight with us", "not too late", "[persuasion]"], &["attack", "cowards", "[intimidation]"]),
    ("VossEncounter_VossAmbush", &["go ahead, kill me", "how could you know", "we need your help, voss"], &["just try and take it", "ready when you are", "had no choice but to kill him"]),
    // (Gale before the stem: no orb, no farewell; a crown he is set on is talked out of him.)
    (
        "BrainBattle_Intro",
        &[
            "your sacrifice isn't necessary",
            "this isn't necessary",
            "end this together - and live",
            "how dangerous the crown is",
            "gathering myself",
            "reminding myself of our plan",
            "carry on and end this",
            "won't try to force you",
        ],
        &[
            "your orb",
            "unleash",
            "never forgive you",
            "counting on us",
            "goodbye, gale",
            "farewell",
            "if this is truly what you want",
            "stay together, right to the end",
            "get you that crown",
            "getting you that crown",
        ],
    ),
    // (The brain is the party's: it is told to end the tadpoles and itself, and nobody rules by it.)
    (
        "BrainBattle_FinalDecision",
        &["destroy all tadpoles and then itself", "command it to die", "just kill the brain"],
        &["implore the emperor", "betray the emperor", "dominate the brain", "become the absolute", "claim the absolute", "i believe in us", "finish what we started", "seizing the moment"],
    ),
    // (The docks. Lae'zel, still the lich queen's, is eaten by her if she flies: one roll of 30 keeps her. Gale brings the crown up for
    // Mystra, who makes him whole for it.)
    (
        "BrainBattle_CombatOver",
        &[
            "i did. completely",
            "thank you",
            "could not have done it without your help",
            "your own way as your own master",
            "turn your back on your queen",
            "please stay. for me",
            "that must count for something",
            "give the crown to mystra",
            "give it to mystra",
            "be her chosen again",
            "seek out elminster",
            "you go ahead. i want to do some good",
            "a celebration is in order",
            "a celebration sounds perfect",
            "help to rebuild it",
        ],
        &[
            "ascend, lae'zel",
            "vlaakith will welcome you",
            "this is your decision, lae'zel",
            "good luck, lae'zel",
            "become a god",
            "you could be a god",
            "when you're a god",
            "leave it where it is",
            "sounds like a fine plan",
            "godsforsaken city",
            "part ways",
        ],
    ),
    // (Karlach's engine gives out: she lives by going back to Avernus, with Wyll where he is the Blade of it, else with the host.)
    (
        "DeathofKarlach",
        &[
            "wyll will be with you",
            "it's your decision, karlach",
            "returning to avernus",
            "i know why you're afraid",
            "i'll be with you this time",
            "i won't watch you die",
            "spectacular in every way",
            "did what needed doing",
        ],
        &["goodbye", "stay with her", "made her choice", "die here", "take me", "face it. proudly", "it should be me who goes", "you've done enough", "the three of us"],
    ),
];

/// The talks of the party six months after (bg3.wiki/wiki/Epilogue): everybody is met as the friend they are, hugged where they would
/// be, and heard to the end; nobody is turned from before.
const PARTY: &[Scene] = &[
    (
        "EPI_Epilogue_Astarion",
        &[
            "hug him",
            "wanted to keep helping people",
            "what have you been up to",
            "how's my favourite",
            "running from the sun",
            "i'd be happy to kill him",
            "acceptance looks good",
            "what's next for you",
        ],
        &["been drinking", "other people's dirty work", "more worse than better", "in it for you", "that's a shame", "should probably go"],
    ),
    (
        "EPI_Epilogue_Gale",
        &["hug him", "who wouldn't want to hear me speak", "it would be my pleasure", "that i can manage", "you're an excellent teacher", "far better students", "convince me", "a little too quiet"],
        &["didn't smite", "wouldn't last a day", "sorry, gale", "cannot accept", "respectfully decline", "hardly say you set the best example", "kiss him", "leave."],
    ),
    (
        "EPI_Epilogue_Halsin",
        &[
            "volunteered you for something",
            "need a hug",
            "may i have a hug",
            "feeling's mutual",
            "you first, halsin",
            "tell me how you've been faring",
            "sounds wonderful",
            "see this place for myself",
            "let me see what i have",
            "it's lovely, thank you",
            "still want to hear what i have been up to",
            "thaniel and oliver",
            "what of the grove",
            "partial to roaming",
        ],
        &[
            "poor taste",
            "later, perhaps",
            "a little longer",
            "status quo",
            "don't want to talk about it",
            "didn't really get along",
            "turn to leave",
            "from an illithid",
            "let's talk about me",
            "leave.",
        ],
    ),
    (
        "EPI_Epilogue_Jaheira",
        &["learned a lot since last we met", "what are the harpers up to", "grown so fond of the city", "we'd be welcomed", "like when back home in rashemen", "in a zhentarim cell"],
        &["start tomorrow", "leave."],
    ),
    (
        "EPI_Epilogue_Karlach",
        &["can i have a hug", "missed you too", "able to fix your heart", "how have things been in avernus", "survive avernus twice", "i'll hunt you down myself", "i hope not. good luck"],
        &["say our goodbyes now", "miss what we had", "too many holes"],
    ),
    (
        "EPI_Epilogue_Laezel",
        &["good to see you", "your tongue is as learned as your blade", "enemy of my enemy", "topple vlaakith", "when will i see you again", "good luck, lae'zel"],
        &["sounds like a trap", "as if the word means anything", "what's the hold up"],
    ),
    (
        "EPI_Epilogue_Minsc",
        &[
            "give me a hug",
            "good to see you, minsc",
            "good to see you too, minsc",
            "glad you came",
            "good to see you too",
            "what have you been up to",
            "missing all of you",
            "adventure where",
            "who is this, then",
        ],
        &["off the leash", "not sure i even want to know", "look terrible", "tidied yourself up", "bring guests", "get yourself killed", "lady shar"],
    ),
    // (Asked whether she was right to want the brain: the kind answer is no lie, and no insult.)
    ("EPI_Epilogue_Minthara", &["i fear we would not have survived", "what mark have you been making", "causing trouble"], &["sickens me", "leave."]),
    (
        "EPI_Epilogue_Shadowheart",
        &[
            "counting down the days",
            "you look good too",
            "the feeling's mutual",
            "another hug",
            "tell me what you've been up to",
            "how are your parents",
            "just glad you're happy",
            "sounds wonderful",
            "you must be wondering",
            "living a quiet existence",
            "any more terrible jokes",
            "we'll keep in touch",
        ],
        &["worst joke", "not get too sentimental", "isn't it...?", "your home must smell", "spoilsport", "a little sedate", "brains", "leave."],
    ),
    (
        "EPI_Epilogue_Wyll",
        &[
            "legendary blade of avernus",
            "a tale of battle told by",
            "story about a dragon",
            "tell me - i'm listening",
            "missed travelling with you",
            "wish i'd been there",
            "your father must be proud",
        ],
        &["not interested in any stories", "still pacted", "surprised mizora", "leave."],
    ),
    ("EPI_Epilogue_Volo", &["wonderful to see you, volo", "i love it"], &["can do better", "trouble, i presume", "seeking a statement"]),
    ("EPI_Epilogue_Tara", &["a greeting from tara", "good to see you again", "a pleasure to meet you", "i'd love to", "snuggle up in my lap", "a fuss from me"], &["impractical", "you can't"]),
    (
        "EPI_Epilogue_Owlbear",
        // (With the druid's children, who have the room for him.)
        &["how about halsin", "how about with halsin", "good to see you", "glad withers brought you", "since last we met", "you've earned it", "pet him"],
        &["stop whining", "kick you out", "leave."],
    ),
    (
        "EPI_Epilogue_Scratch",
        &["what have you got there", "what've you got this time", "want to play fetch", "i'd be happy to", "c'mere, boy", "glad withers remembered", "fared well since", "pet your old friend"],
        &["dangerous object", "leave."],
    ),
    (
        "EPI_Epilogue_DivineBard",
        &["i'd have got fancier wine", "an honour", "how do you know withers", "in the fugue plane", "towards fellow bards", "something lively", "carry on as you were", "i'll leave you be"],
        &["expected some better music", "such high expectations", "uninvited guests", "a bit dramatic", "you seem glum"],
    ),
    // (A word with him first; the end is asked of him only by the objective that wishes for it, when everybody was talked with.)
    ("EPI_Epilogue_Withers", &["accomplished everything i wanted", "i did my duty"], &["what she deserved"]),
    ("EPI_Epilogue_FinalToast", &["to the greatest friends", "to baldur's gate"], &[]),
];

#[cfg(test)]
mod tests {
    use super::super::answers::{choose, BLOOD, CAMP_INVITES, KINDNESS, NEWS, PROMISES};
    use super::super::Answer;
    use super::*;

    /// What is said in the talk named `talk` to these answers, with nothing of the objective's own wished for.
    fn said(talk: &str, texts: &[&str]) -> String {
        wished(talk, texts, &[])
    }

    /// The same, with the objective's wishes behind the scene's.
    fn wished(talk: &str, texts: &[&str], wishes: &[&'static str]) -> String {
        let offered: Vec<Answer> = texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: format!("{}. {t}", i + 1) }).collect();
        let (mut prefer, mut avoid) = (wishes.to_vec(), Vec::new());
        for (_, yes, no) in scenes().filter(|(mark, _, _)| talk.contains(mark)) {
            prefer.splice(0..0, yes.iter().copied());
            avoid.extend_from_slice(no);
        }
        for more in [KINDNESS, BLOOD, PROMISES, CAMP_INVITES, NEWS] {
            prefer.extend_from_slice(more);
        }
        texts[choose(&offered, &prefer, &avoid).expect("an answer")].to_string()
    }

    #[test]
    fn the_emperor_wields_the_stones_and_nobody_turns() {
        let asked = [
            "Make me a mind flayer.",
            "We have another option. Gale's orb is still powerful enough to destroy the brain.",
            "It will let me wield the stones. I accept.",
            "Take the stones. I trust you to wield them.",
            "I'm not going to be a mind flayer. Not in a million years.",
            "What would happen to me?",
            "No. I'm going to free Orpheus.",
        ];
        assert_eq!(said("END_IllithidOptions_Assimilation_0", &asked), asked[3]);
        let tadpole = [
            "What will it do to me exactly?",
            "Would the change be permanent?",
            "Open your mind to the parasite.",
            "If Gale's solution doesn't work, you have my word - I will do what is necessary.",
            "I'll do it later.",
        ];
        assert_eq!(said("END_IllithidOptions_Assimilation_0", &tadpole), tadpole[4], "a promise elsewhere, not here");
    }

    #[test]
    fn neither_gale_nor_karlach_is_given_up_on_the_way() {
        let gale =
            ["I could never ask you to make such a sacrifice, Gale.", "Very well. If the time comes - I'll call on you to use the orb.", "No, Gale - we're not considering it. End of discussion."];
        assert_eq!(said("END_IllithidOptions_WRD_GaleBombOption_0", &gale), gale[2]);
        let karlach = [
            "All right. If this is what you really want, all I can say is thank you.",
            "I can't, Karlach. I'm sorry. I want it to be me, not you.",
            "No - none of us is turning into a mind flayer. If that means giving them the stones, then so be it.",
            "Leave",
        ];
        assert_eq!(said("END_IllithidOptions_WRD_KarlachTadpoleChoice_0", &karlach), karlach[2]);
    }

    #[test]
    fn gale_does_not_climb_the_stem_alone() {
        let plotting = [
            "Just reminding myself of our plan - we attack the brain, then comes the Emperor's part.",
            "Your orb - the fight we're facing could be over before it even begins... if you're willing to make the sacrifice.",
            "It's nothing - just gathering myself. Let's proceed.",
        ];
        assert_eq!(said("END_BrainBattle_Intro_0", &plotting), plotting[2]);
        let offers = ["No, Gale. We're going to end this together - and live to tell the tale.", "I won't stand in your way, then. Farewell, Gale."];
        assert_eq!(said("END_BrainBattle_Intro_0", &offers), offers[0]);
        let last = ["You know there's always another way.", "If this is truly what you want..."];
        assert_eq!(said("END_BrainBattle_Intro_0", &last), last[0]);
    }

    #[test]
    fn the_brain_is_destroyed_and_not_ruled() {
        let asked = [
            "Betray the Emperor. Dominate the brain. Become the Absolute.",
            "Implore the Emperor to dominate the brain and rule the world, with you by his side.",
            "Go ahead. Command the brain to destroy all tadpoles and then itself.",
        ];
        assert_eq!(said("END_BrainBattle_FinalDecision_0", &asked), asked[2]);
        let turned = ["We can do it. I believe in us.", "You're right - just kill the brain."];
        assert_eq!(said("END_BrainBattle_FinalDecision_Nested_Rule_0", &turned), turned[1]);
    }

    #[test]
    fn laezel_is_asked_to_stay_and_gale_to_give_the_crown_up() {
        let laezel =
            ["Ascend, Lae'zel. Fulfil your duty to Vlaakith.", "What makes you so sure Vlaakith will welcome you?", "[PERSUASION] Forget ascension. Stay here. Make your own way as your own master."];
        assert_eq!(said("END_BrainBattle_CombatOver_Nested_VlaakithLaezel_0", &laezel), laezel[2]);
        let gale = ["Wear it, and become a god?", "Such power was not meant for mortals. Retrieve the Crown, and give it to Mystra, as she asked.", "Perhaps it's best to leave it where it is."];
        assert_eq!(said("END_BrainBattle_CombatOver_0", &gale), gale[1]);
    }

    #[test]
    fn karlach_goes_back_to_avernus_with_wyll() {
        let mark = "END_GameFinale_DeathofKarlach_e419b950-b6ba-64bc-f041-1d07a602dfc4";
        let asked = [
            "No! No Karlach! I won't allow this. You're going to live. We're returning to Avernus. Together.",
            "No, Wyll. Karlach's made her choice time and again. She's ready to go.",
            "Go Karlach. Wyll will be with you; you won't be alone anymore.",
            "Wyll, you've done enough. It should be me who goes.",
        ];
        assert_eq!(said(mark, &asked), asked[2]);
        let alone = ["No! No Karlach! I won't allow this. You're going to live. We're returning to Avernus. Together.", "Goodbye, Karlach.", "Stay with her. Watch her. Be here."];
        assert_eq!(said(mark, &alone), alone[0], "with the host where there is no Blade of Avernus");
    }

    #[test]
    fn the_party_is_not_ended_before_it_is_asked_to_be() {
        let first = ["I feel satisfied. I accomplished everything I wanted to do.", "I did my duty. No more, no less.", "I'm getting tired... I might just go to bed.", "Leave."];
        let then = ["I suppose I'll return to the party.", "I think I've caught up with everyone. What comes next?"];
        let line = |name: &str| crate::play::story::walkthrough::MAIN_LINE.iter().find(|o| o.name == name).expect("the objective");
        let (word, end) = (line("have a word with Withers at the party"), line("end the party with Withers"));
        assert_eq!(wished("EPI_Epilogue_Withers_0", &first, word.prefer), first[0]);
        assert_eq!(wished("EPI_Epilogue_Withers_0", &then, word.prefer), then[0]);
        assert_eq!(wished("EPI_Epilogue_Withers_0", &then, end.prefer), then[1]);
    }

    #[test]
    fn friends_are_met_as_friends() {
        let gale = ["I see Mystra didn't smite you in the end...", "Hug him.", "You found a job where you can talk as much as you like and people have to listen? Well done."];
        assert_eq!(said("EPI_Epilogue_Gale_0", &gale), gale[1]);
        let lecture = ["It would be my pleasure.", "But of course! Who wouldn't want to hear me speak?", "I'll respectfully decline. Sounds too much like hard work to me."];
        assert_ne!(said("EPI_Epilogue_Gale_0", &lecture), lecture[2]);
        let cub = ["Stop whining.", "You need someone to look after you. How about Halsin?", "It sounds like you need someone to look after you. How about Shadowheart?", "Leave."];
        assert_eq!(said("EPI_Epilogue_Owlbear_0", &cub), cub[1]);
        let halsin = [
            "Tell me how you've been faring - you wanted to form a new settlement, didn't you?",
            "I may have volunteered you for something, if you'll forgive me. Might your new community have room for a well-behaved owlbear?",
            "Turn to leave.",
            "Leave.",
        ];
        assert_eq!(said("EPI_Epilogue_Halsin_0", &halsin), halsin[1]);
    }

    #[test]
    fn inspiration_is_kept_for_the_docks() {
        let running = |name: &str| keeps_points([name.to_string()].iter());
        assert!(running("END_MorphicPool_NetherbrainConfrontation_4f6a0d6a-0000-0000-0000-000000000000"));
        assert!(!running("END_BrainBattle_CombatOver_8cb159d3-3390-4e58-a0ae-8414628bb813"));
    }
}
