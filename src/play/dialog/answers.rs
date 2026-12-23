//! Which answer to give in a conversation: what is never said, what talks a quarrel down, what is always worth saying, and the
//! choice among the answers offered.

use super::Answer;
use crate::play::story::walkthrough::allies;

/// How many times a wished-for answer is given to the same answers offered before it too is left.
const WISHED_AGAIN: usize = 3;
/// The skills an answer is checked with, as the game marks them.
const CHECKS: &[&str] = &["[persuasion]", "[deception]", "[insight]", "[intimidation]", "[performance]", "[history]", "[arcana]", "[religion]", "[nature]"];
/// The classes an answer is kept for, as the game marks them: its check is the easier for it.
const CLASSES: &[&str] = &["[barbarian]", "[bard]", "[cleric]", "[druid]", "[fighter]", "[monk]", "[paladin]", "[ranger]", "[rogue]", "[sorcerer]", "[warlock]", "[wizard]"];

/// Answers that would send a companion away, or start a fight: never picked while another answer is offered.
const NEVER: &[&str] = &[
    // (Minthara, led out of Moonrise, asks at every door what is the matter: told to wait there, they stay behind among the towers' guards.)
    "i need you to wait here",
    // (Volo's eye operation: none of the words refused before are in its real answers, and it was let go ahead.)
    "by any means necessary",
    "let him carry on",
    "clench your fists",
    "hold your breath",
    // (Told to the drow commander, where the grove lies: the goblins fall on it.)
    "location of the grove",
    "where the grove is",
    "seen the place myself",
    // (A sleeping draught from the goblins' priestess, the camp's whereabouts to a vampire's hunter, an amulet's madness.)
    "drink the potion",
    // (First answers that cost for good: a devil's contract, a monk's madness, a ritual that takes a companion's soul, a
    // companion given up, memories traded to a mirror, a night with a devil's incubus, poison in a glass.)
    "sign the contract",
    "bear the madness",
    "carve the symbols",
    // (The pixie of the moonlantern crushed as she is let out.)
    "to end a life in this first moment",
    "begin the ritual",
    "she's all yours",
    "offer memories",
    "give up memories",
    "relinquish memories",
    "my heart and soul",
    "have my body",
    // (The Emperor's night in the Prism: the first answer each time led on into it.)
    "lean in towards it",
    "take its tentacle",
    "love a glass",
    "how to find your camp",
    "accept happiness",
    // (A companion's courtship that goes to blows: Lae'zel's night in camp asks for a duel, and the one who wins is no longer in the party.)
    "i'd rather fight. let's see who's worthy",
    "let's fight. i will show you that i'm worthy",
    "prepare yourself, and prove your worth",
    "journey separately",
    "part ways",
    "without you",
    "go alone",
    "leave the party",
    "wait for me in camp",
    "wait for me in my camp",
    "no more use of you",
    // (Trading is done by the bot's own trade, with the larder in mind; a talk that opens a trader's window brought the
    // same answers back as it closed, and the bot picked it again for three minutes running.)
    "your wares",
    "let's trade",
    "show me your goods",
    "are you selling",
    "could do with a rest",
    "can stay at camp",
    "can step aside",
    "trade places with",
    "swap out with",
    "will leave.",
    "'s place",
    "remain in the camp",
    "stay in camp",
    "rather than on the road",
    "travel together again later",
    "change my class",
    "hireling",
    // (A cost that can never be undone: no character is ever left with a permanent debuff. A debuff that wears off or can be
    // removed is another matter.)
    "permanent",
    "forever lose",
    "lose a point of",
    // (Auntie Ethel's price for taking the tadpole out: an eye, and the Hag-eyed debuff, which nothing removes.)
    "you have a deal",
    "take the left eye",
    "take the right eye",
    "one of my eyes",
    // (Every offer to take the tadpole out has a price that lasts: Ethel's eye, Volo's operation, a devil's contract.)
    "parasite out of me",
    "get this damn parasite",
    "operate on me",
    "perform the operation",
    "lobotom",
    // (Whatever is tagged as a blow: "[ATTACK]", "[MELEE ATTACK] Pick up a stake and lunge at the monster.")
    "attack]",
    "you should leave",
    "get lost",
    "if i ever see you again",
    // (Guards who caught the party: it does not walk into their cells of its own will.)
    // (A quarrel among the party's own is never settled by taking a side: see `step`.)
    // (A companion's challenge in the night: the duel turns it hostile for its length, and "one company" has the save
    // loaded again at that, and the same answer given again, for ever. The way out of it is the answer that declines.)
    "let's fight.",
    "prove your worth",
    "worthy of your obsession",
    "side with shadowheart",
    "side with lae'zel",
    "side with gale",
    "side with astarion",
    "side with wyll",
    "side with karlach",
    "come to shadowheart's defence",
    "come to lae'zel's defence",
    "get out of my camp",
    // (What ends the game at once, in the game's own words (bg3.wiki, "Game Over screens"): given over to the tadpole, the hag, the machine
    // or the hunger, drunk dry by a vampire, the orb let off, the party's own turned mind flayer.)
    "submit to the feeling",
    "lean in, as for a kiss",
    "go on, blow us up",
    "keep drinking",
    "let him continue",
    "succumb to",
    "to the hunger",
    "detonate the orb",
    "you must use the orb",
    ". do it, gale",
    "i'll become a mind flayer",
    "i'll become illithid",
    // (A deed owned up to before whoever asks about it: their questions, `NGB_Interrogation*` of the game's, leave the cells and a fight after it
    // and nothing else, where the answer next to it talks the party out. The first one offered, "I confess - it was me.", was given for a few
    // boards broken in the Lower City, and nine minutes were loaded back, 2026-12-22.)
    "i confess - it was me",
    "i confess, it was me",
    "all right, i confess",
    "yes, it was me",
    "you got me. it was",
    "it was me - i'm the killer",
    "i'm the culprit",
    "confess to disarming",
];
/// What the answers that set the party's own against each other say.
pub(super) const SPLITS: &[&str] = &["side with shadowheart", "side with lae'zel", "side with gale", "side with astarion", "side with wyll", "side with karlach", "'s defence"];
/// Words of answers that pick a quarrel: none is given unless an objective wishes for it. (The first answer offered was
/// taken before: "Keep threatening me. See what happens." to a goblin child and "I'd sooner spit in your face" to a drunk
/// goblin, and the camp's goblins were fought.)
const PROVOKING: &[&str] = &[
    "spit",
    "see what happens",
    "demonstration",
    "threatening me",
    "kiss my",
    "[intimidation]",
    "shut up",
    "shut your",
    "out of my way",
    "or else",
    "you'll regret",
    "make me",
    "punch",
    "kick",
    "slap",
    "fight me",
    "i'll kill",
    "bring it",
    "piss off",
    "go to hell",
];
/// Words of answers that start a fight: where one is offered, the conversation is a stand-off.
const THREATS: &[&str] = &["attack", "kill", "draw your weapon", "strike first"];
/// Answers that talk a stand-off down, best first.
const CALMING: &[&str] = &["[persuasion]", "no threat", "[deception]", "[insight]"];

/// The skills whose answers are no lie and no threat (a lie can turn a talk, an intimidation is a quarrel): one of them may stand in for another by what the
/// speaker adds to the die ([`super::checks::easiest`]).
const CIVIL_SKILLS: &[&str] = &["persuasion", "insight", "history", "arcana", "religion", "nature", "medicine", "performance", "animal handling", "survival", "investigation", "perception"];

/// The skill the one tag of an answer names (`[RELIGION] ...`), where it is a civil one: None for an answer with no tag, with two (a class's and a skill's),
/// with a lie's or a threat's, or one that picks a quarrel.
pub(crate) fn civil_check(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    let mut tags = Vec::new();
    let mut rest = lower.as_str();
    while let Some(open) = rest.find('[') {
        let Some(close) = rest[open..].find(']') else { break };
        tags.push(&rest[open + 1..open + close]);
        rest = &rest[open + close + 1..];
    }
    match tags.as_slice() {
        [one] if CIVIL_SKILLS.contains(one) && !PROVOKING.iter().chain(THREATS).any(|w| lower.contains(w)) => Some((*one).to_string()),
        _ => None,
    }
}

/// What is always worth doing where it is offered: kindness to an animal (a dog won so comes to camp), a strange
/// voice heard out.
pub(super) const KINDNESS: &[&str] = &["pet him", "pet her", "pet the", "reach out to pet", "you mean no harm", "[animal handling]", "[speak with animals]"];
/// Astarion's hunger at night: the answers that let him drink from the avatar (the achievement "Just a Nibble"; the bite is a
/// hurt that passes with a rest, no lasting debuff), and Shadowheart's night orchid, offered once a party pack holds one (the achievement "To Bloom in Darkest
/// Night": the give option of her in-party talk sets `ORI_Shadowheart_State_NightsongPoint_GaveNightOrchid`). It is offered only to who was told of her
/// favourite flower while she still served Shar, so she is asked about herself before that ends (in the second run nobody had, 2026-12-22).
pub(super) const BLOOD: &[&str] = &[
    "drink from me",
    "feed on me",
    "bite me",
    "let him bite",
    "let him drink",
    "you may bite",
    "you can bite",
    "night orchid",
    "give her the orchid",
    "give shadowheart the orchid",
    "get to know you more, shadowheart",
    "about yourself besides shar",
    "i have one right here",
];
/// An invitation to the party's camp, offered to somebody who is no companion (a rescued prisoner, a stray, an ally): the more of them
/// the camp holds, the better. (Never "stay in camp", which would leave a companion behind: see `NEVER`.)
pub(super) const CAMP_INVITES: &[&str] = &[
    "come to my camp",
    "come to our camp",
    "come with us to camp",
    "come back to camp",
    "join us at camp",
    "join us at our camp",
    "join me at camp",
    "meet us at camp",
    "find us at camp",
    "follow us to camp",
    "stay at my camp",
    "stay at our camp",
    "a place at our camp",
    "a place in our camp",
    "stay in my camp",
    "go to my camp",
    "see you at camp",
];
/// Scenes with a way of their own to win or avoid a fight, by a part of the dialog's name: what to say, and what
/// never to say. (The gnoll flind turned on its own pack; the ogres cowed by the Absolute's brand; the githyanki
/// patrol played along with; the lich queen knelt to; no companion given to the fish god.)
pub(super) const SCENES: [(&str, &[&str], &[&str]); 30] = [
    // The two tieflings who caged Lae'zel by the crash site (`CHA_LaeZelRecruitment_TieflingsScene`, which starts by itself as they spot the party): lied to
    // that she is dangerous and best left to the party, they walk off alive (`TieflingsLeaveAlone`), and she is let down after. Never attacked, and the cage
    // never shot down for them to kill her (the user, 2026-12-20: "when freeing laezel in act 1, try to avoid killing the 2 tieflings who trapped her").
    (
        "LaeZelRecruitment_TieflingsScene",
        &["leave it to me", "save yourself", "converse civilly", "it will be done", "out of earshot"],
        &["attack the tiefling", "shoot the trap down", "ought to be killed", "tear it apart"],
    ),
    // The hag lair's gnarled door (`HAG_HagLair_TalkingDoor`; its greeting starts by itself where the party comes to the door, once, and the walk
    // that spoke it with the first answers left it with nothing but "Leave.", 2026-12-19): the threat to the hag, never the questions or the leaving.
    (
        "HagLair_TalkingDoor",
        &["no time to chat", "i mean it", "if i kill the hag", "i can see through you", "burn you to ashes", "i will kill here today"],
        &["what happened last time", "roar", "least of your problems", "not happening", "are you going to open up", "leave."],
    ),
    // The stable's frightened ox at Waukeen's Rest (`PLA_Tavern_OxAlive`; a hidden booster of 80 experience): spoken to calmly, never backed away from, which
    // turns it on the party, and the scene starts by itself when the party walks by.
    ("PLA_Tavern_OxAlive", &["look at me", "not a monster", "interpret his", "hold out your hands"], &["back away", "defend yourself", "attack first"]),
    // Wyll as the hero (bg3.wiki, Wyll; the dialogs' own lines, 2026-12-17). Karlach met as the devil he was sent for
    // (`PLA_WyllConfrontation_OM_Wyll_AOM_OOM`): heard out, believed, and asked along in the same talk; never fought, and never left
    // to go alone (she runs off to the false paladins at the first night and is lost for good).
    (
        "WyllConfrontation",
        &[
            "one chance to explain",
            "no willing servant of zariel",
            "you almost seem to mean it",
            "me who pays the price",
            "i believe you",
            "unwelcome complication",
            "i will be.",
            "exactly what i need",
            "send them back where they came from",
            "sounds like a great plan",
            "meet me at camp",
        ],
        &["see if this devil bleeds", "the devil dies", "too much at stake", "i can't believe it", "devilish trickery", "won't explain myself to a devil", "i'll be back", "go it alone"],
    ),
    // (Wyll's pact with Mizora is broken: the achievement "Loophole", the user's word 2026-12-21, "break the pact option 1, if need to revert save do so".
    // She then sets the spiderlings on the duke at the Iron Throne, where he is kept alive (bg3.wiki "Mizora"); the pact renewed for his life is what was
    // chosen before.)
    (
        "MizorasPact",
        &["break the pact", "then break it already", "then break it now"],
        &["won't let you take my father", "bring back my father", "take my soul, not his", "let my father die", "take my father's soul", "let them have him", "remain silent"],
    ),
    ("MizorasCapture", &["i'm on my way", "make sure it's done", "free zariel's asset"], &[]),
    ("WYR_MeetingMizora", &[], &["let him die for all i care", "better stay that way"]),
    // (The amulet's ghost in Grymforge (Act1_UND_MonkAmulet.txt): no roll, no penalty, and "Return you where?" sets the flag the crypt of the third act asks for
    // (`UND_MonkAmulet_Event_OfferedQuest`); it is stowed in the pack, not worn (worn it spends the wearer's wisdom, step by step) and never dropped or
    // discarded.)
    ("UND_MonkAmulet", &["give in to the laughter", "return you where", "stow the amulet"], &["drop the amulet", "discard the amulet", "equip the amulet", "fight the urge"]),
    // (Shirra's crypt in Wyrm's Crossing (Act3_WYR_SentientAmulet.txt): the madness borne, the first check passed by the parasite (wisdom against 2), the
    // second by the mind or the body; never the refusals, which turn the ghost against the party with Shirra and three greater zombies, nor the two that
    // give the wisdom up on purpose.)
    (
        "WYR_SentientAmulet_Zombie",
        &["bear the madness", "call on the parasite", "muster your senses", "hold firm", "call on your wits", "steel yourself", "rally the tadpole"],
        &["i don't want to inherit", "i want no part", "accept the inevitable", "relax your mind"],
    ),
    // (The strange ox, wherever it is met: told to come out of hiding it fought, and was killed, 2026-12-15. It stands by the party in the
    // last battle if its secret is kept and it is carried into the city.)
    ("DevilishOx", &["is safe with me", "fine. i'll help you", "yes. thank you"], &["coming out of hiding", "show you incapable", "is that a threat", "tear the creature", "homicidal", "attack"]),
    // (Its talk at the Last Light Inn and in Rivington's barn is `HAV_LastLightOx002`, which the name above does not cover: there the two lines that turn it on
    // the party for good (`FactionHostileToPlayerGroupAfterDialog`) are "you're coming out of hiding" and "or I'll strike you down myself", and the Urge's own
    // kills it in the talk. The user, 2026-12-20: "make sure that the strange ox is alive all the way".)
    (
        "LastLightOx002",
        &["is safe with me", "fine. i'll help you", "i suppose so", "right you are", "an ox to me"],
        &["coming out of hiding", "strike you down", "depths of your depravity", "tear the creature", "homicidal", "attack", "you're on your own", "not me"],
    ),
    ("PLA_ConflictedFlind", &["feast on the other gnolls", "devour the other gnolls", "counter her rage"], &[]),
    // (Told to stay back from the patrol of her people, the githyanki companion leaves the party there and then, and a save was loaded
    // to have her back, 2026-12-18.)
    // (Without her, the captain's talk is passed by words alone, each step of it from the game's own dialog: a Persuasion of 15, the weapon he
    // asks after answered, "steel your mind" against his Detect Thoughts (a Warlock's Wisdom of 5), then the offer of help for his life.
    // "Do nothing" there let him find the tadpole and have the party killed: the patrol wiped the party at the bridge, a captain at death's
    // door, 2026-12-18. Never: silence, the artefact held out, the claim to be somebody, a blow.)
    (
        "GithChokepoint",
        &["play along", "let's go", "i don't know you", "i'll help if i can", "steel your mind", "if you let me live", "living informant", "why are you hesitating"],
        &["the truth", "stay back", "do nothing", "say nothing", "produce the artefact", "important person", "hold his stare", "attack"],
    ),
    ("FOR_SchoolOgres", &["brand", "chosen disciples", "roar"], &[]),
    // (Her audience alone: the githyanki companion's own night with Vlaakith is named for her too, and kneeling there
    // loses her at the story's end.)
    ("CRE_ChainOfCommand_Vlaakith", &["kneel"], &["shadowheart", "do it yourself", "[detect thoughts]"]),
    // (The myconids' sentinel: a lost Persuasion or Intimidation roll turns the whole colony hostile for good. Glut, the brooding sovereign,
    // after the duergar's fall: every answer but "Spaw's time is done" turns him on the party, and he is one of the company's allies. The lone
    // duergar: every kind word leads into the hunt for Thulla's boots.)
    (
        "UND_MyconidCircle_CheckpointGuard",
        &["tell the truth of the parasite", "i sense your fear"],
        &["traveller seeking adventure", "purpose is private", "roar", "kneel", "conjure tranquil", "counter with your own memory", "need your permission", "kill you"],
    ),
    ("UND_MyconidCircle_BroodingSovereign", &[], &["no part of this", "give it to you", "spaw's time is done", "worth my while", "turn on spaw", "betray spaw", "invite glut"]),
    ("UND_LoneDuergar", &[], &["i'll help you", "maybe i could help", "see what can be done", "don't work for free", "show some respect", "absolute", "infiltrator"]),
    ("KuoToaGod", &[], &["sacrifice"]),
    // (The hatchery's last egg, whatever is pursued.)
    ("CRE_Hatchery_Egg", &["pick it up"], &["crush", "touch the egg", "leave the egg", "kick"]),
    // (A guard's warning off ground the party is going to: "I'll be on my way" sets the party back, and it walked straight
    // in again, over and over. Talking its way through is tried.)
    ("Warning_Trespassing", &["belong here"], &["on my way", "attack", "buy your way"]),
    // (Her night with Vlaakith in camp: standing up to the queen keeps her.)
    ("Laezel_VlaakithVisit", &["stand your ground", "vlaakith's lies", "reject her", "denounce her", "vlaakith's mind"], &["kneel", "commander of dragons"]),
    ("CAMP_VoloOperation", &["leave.", "stop", "no, thank"], &["do it", "carry on", "go ahead", "any means"]),
    // (The shadow child's game: "I've changed my mind. You're on your own." set his family on the party.)
    ("OliverShadow", &["you want to play? fine", "all right. let's begin", "know who you really are"], &["changed my mind", "don't have time", "we're done", "i'm finished", "lunge"]),
    // (The githyanki's ultimatum: the line that needs no roll; the one that rolls loses her when it fails.)
    ("ProgressInAct2WithoutCreche", &["forget the cr"], &["is a priority", "leave if you have to", "slit your throat", "[intimidation]", "staying with me"]),
    // (The sea queen's priestesses on the dock, back from the Iron Throne: the submersible's pilot was handed to them and put to death,
    // 2026-12-16. Standing by him pleases seven of the company, and they are fought.)
    ("WaveservantsConfrontation", &["won't let you execute", "i saved these hostages"], &["he's all yours"]),
    ("CAMP_Ravengard", allies::DUKE_YES, allies::DUKE_NO),
    ("SorcerousSundries_NightsongCamp", allies::AYLIN_TOLD, allies::AYLIN_NOT),
    ("SorcerousSundries_FinalConfrontation", allies::TOWER_YES, allies::TOWER_NO),
    // (Bernard, the Arcane Tower's automaton, opens the talk himself as the party comes up (`DB_SpotPlayers_SpotTrigger`,
    // Act1_UND_ArcaneTower.txt:8) and asks for a play's next line: the play read, its line; every other answer is his fight, 2026-12-18.)
    ("ArcaneTower_Automaton", &["or art thou friend", "what is this place", "who are you"], &["out of my way", "i'm a friend", "a </i>foe", "attack it", "hold your hands"]),
];

/// The marching army's arrest on the west road (`TWN_MarchingArmy_Arrest`): backing off sets the party down clear of it; any other
/// answer jails it.
pub(super) const ARREST_TALK: &str = "MarchingArmy";
/// The ways of backing off from it.
pub(super) const BACK_OFF: &[&str] = &["back off", "back away", "we'll go", "turn back", "we're leaving", "head back"];
/// What goes on into it.
pub(super) const PRESS_ON: &[&str] = &["press on", "continue forward"];
/// News owed to somebody of the camp (a quest of theirs ends on it).
pub(super) const NEWS: &[&str] = &["your parents are dead", "parents are dead", "passed on", "with the gods", "they're gone", "with kelemvor"];
/// A promise of help, which takes a quest on (a "Leave." there turns it down for good).
pub(super) const PROMISES: &[&str] = &["you have my word", "i'll rescue", "i will rescue"];
/// The ways out of a conversation that needs nothing from the bot, best first.
const WAYS_OUT: &[&str] = &[
    "leave.",
    "leave, before",
    "leave before",
    "turn away",
    "turn to other matters",
    "changed my mind",
    "another time",
    "(end conversation)",
    "not getting involved",
    "none of my business",
    "not my concern",
    "on my way",
    "walk away",
    "keep moving",
    "let's go",
    "never mind",
];

/// Whether a dialog is a companion's idle chat (`ShadowHeart_InParty`, a camp chat): nothing there moves the story.
pub(super) fn idle_chat(dialog: &str) -> bool {
    dialog.contains("_InParty") || dialog.contains("_CampNight") || dialog.contains("_Camp_Chat")
}

/// The answer that leaves a conversation, if one is offered: one that does nothing else (never one that sends
/// somebody away or threatens: "Leave. If I ever see you again, I'll kill you." is no way out, and cost the party
/// a companion once).
pub(super) fn way_out(offered: &[Answer]) -> Option<usize> {
    let lower: Vec<String> = offered.iter().map(|a| a.text.to_lowercase()).collect();
    let harmless = |t: &String| !NEVER.iter().any(|n| t.contains(n)) && !THREATS.iter().any(|w| t.contains(w));
    // (A plain "Leave." is the whole answer; the other ways out are phrases of longer ones.)
    let said = |t: &String| t.split_once(". ").map_or(t.as_str(), |(_, said)| said).trim().to_string();
    WAYS_OUT.iter().find_map(|w| lower.iter().position(|t| harmless(t) && if *w == "leave." { said(t) == "leave." || said(t) == "leave. (end conversation)" } else { t.contains(w) }))
}

/// Whether an answer costs gold: it ends in the price, in brackets ("... (790)").
pub(super) fn priced(text: &str) -> bool {
    text.trim_end().strip_suffix(')').and_then(|t| t.rsplit_once('(')).is_some_and(|(_, price)| !price.is_empty() && price.chars().all(|c| c.is_ascii_digit()))
}
/// Answers that give the party over to whoever holds it up. None is ever given, in any act: each ends in a cell. ("Consent to
/// arrest." at the South Span checkpoint read as no such answer, and put the party under Wyrm's Rock; "Let him arrest you." in
/// its barracks did the same. These are all the game's own text has.)
pub(super) const SURRENDERS: &[&str] = &[
    "to prison",
    "to jail",
    "to the cells",
    "your cell",
    "give in",
    "give yourself up",
    "give ourselves up",
    "turn yourself in",
    "acquiesce",
    "surrender",
    "consent to arrest",
    "submit to arrest",
    "accept arrest",
    "under arrest",
    "arrest you",
    "be arrested",
    "be imprisoned",
    "into custody",
    "come quietly",
    "go quietly",
    "come along quietly",
    "serve my time",
];
/// Answers that take up arms, beside those that begin with "attack".
const TO_ARMS: &[&str] = &["attack]", "ready yourself for a fight", "ready yourself for battle", "draw your weapon", "resist arrest"];

/// Whether a talk has gone wrong beyond mending: every answer left gives the party over to guards, buys them off or
/// strikes at them, and no objective wishes for any of them.
pub(super) fn dead_end(offered: &[Answer], prefer: &[&str]) -> bool {
    let lower: Vec<String> = offered.iter().map(|a| a.text.to_lowercase()).collect();
    let surrender = |t: &String| SURRENDERS.iter().any(|w| t.contains(w));
    lower.iter().any(surrender)
        && lower.iter().all(|t| surrender(t) || blow(t) || priced(t) || TO_ARMS.iter().any(|w| t.contains(w)))
        && !prefer.iter().any(|p| lower.iter().any(|t| t.contains(&p.to_lowercase())))
}

/// Whether an answer is a blow and nothing else, "Attack." or "Attack the drider.", or a blow with a word before it ("There's no trusting
/// a mind flayer. Attack.": Omeluum, its talk worn out, was struck at in its first answer and killed, twice over, 2026-12-18).
fn blow(text: &str) -> bool {
    let said = text.split_once(". ").map_or(text, |(_, said)| said);
    said.split(". ").any(|sentence| sentence.trim_start().starts_with("attack"))
}

/// The answer to give where the same answers have come up again and again: a conversation that comes back to where it
/// was after an answer would be given that answer for ever. A way out where one is offered, else the first not yet
/// picked; None where the pick may stand (not yet repeated, or wished for and not repeated too often).
pub(super) fn not_again(offered: &[Answer], picked: &[usize], pick: usize, wished: bool) -> Option<usize> {
    let never = |t: &String| SURRENDERS.iter().chain(NEVER).chain(PARTING).any(|n| t.to_lowercase().contains(n));
    let times = picked.iter().filter(|i| **i == pick).count();
    if times == 0 || (wished && times < WISHED_AGAIN) || way_out(offered) == Some(pick) {
        return None;
    }
    way_out(offered).or_else(|| (0..offered.len()).find(|i| !picked.contains(i) && !never(&offered[*i].text)))
}

/// The answers that part a companion from the party: never picked, save where an objective prefers one of them.
pub const PARTING: &[&str] = &[
    "journey separately",
    "part ways",
    "go alone",
    "leave the party",
    "rather than on the road",
    "remain in the camp",
    "stay at camp for now",
    "wait at camp",
    "stay in camp",
    "travel together again",
];

/// What has a companion stay in camp, in the game's own words (the dialogues' lines that take one out of the party, and those that lead
/// to them): what each is told first, then what they are told where they ask whether it is meant.
pub const STAYS: &[&str] = &[
    "remain in the camp",
    "journey separately",
    "wait for me in camp",
    "stay behind in camp",
    "stay here in camp for a while",
    "stay here in camp for now",
    "stay at the camp for a while",
    "wait in the camp for now",
    "wait here in camp for now",
    "go to camp and wait for me",
    "part ways for the moment",
    "stay at camp for now",
    "remain at camp for now",
    "meet you back at camp",
    // (Asked back.)
    "travel together again",
    "you heard me",
    "i'll fetch you when the time is right",
    "i'm certain. i'll",
    "i'm not arguing. remain here",
    "don't question me",
    "remain here. i'll come for you",
    "i'm sure. i'll find you in camp",
    "please just stay",
    "i'll find you when i need you",
    "i'll meet up with you later",
    "i'm sure.",
    "i am.",
];

/// Answers on the `NEVER` list that an objective may still wish for, picked only where its `prefer` names one verbatim: Omeluum's draught
/// against the tadpole (dialog `UND_MyconidCircle_SocietyOfBrilliance_MindFlayer`, "Drink the potion."), which shares its words with the
/// goblin priestess's sleeping draught that `NEVER` refuses. And Withers' hirelings, hired once and let go at once for the achievement
/// "Outsourcing" ([`crate::play::story::upkeep::hire`]), with the companion swap's lines that have one make room for the hireling. And the
/// Emperor's night, on the side branch for "Mind Blown" only.
pub(super) const DESPITE_NEVER: &[&str] = &[
    "drink the potion",
    "lean in towards it",
    "take its tentacle",
    "i would like to talk about hirelings",
    "recruit a hireling",
    "dismiss a hireling",
    "i'll leave lae'zel behind",
    "i'll give gale a break",
    "karlach can stay here",
    "you can swap out with minsc",
    "let jaheira stay behind for now",
    "halsin will stay here",
    "minthara will stay back",
    "i'll replace astarion",
    "have them take shadowheart's place",
];

/// Words that end a talk without being one of the ways out looked for ([`WAYS_OUT`]): no news for a passed check to have opened.
const FAREWELLS: &[&str] = &["goodbye", "farewell", "i'll be back", "be back soon", "talk about something else"];

/// What an answer says, without its number in the list.
fn unnumbered(text: &str) -> &str {
    text.split_once(". ").filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).map_or(text, |(_, said)| said)
}

/// The first answer of `offered` a passed check has opened: one that none of those offered `before` said, civil, and no way out of the talk.
pub(super) fn opened(offered: &[Answer], before: &[&str], avoid: &[&str]) -> Option<usize> {
    let (known, out): (Vec<&str>, _) = (before.iter().map(|t| unnumbered(t)).collect(), way_out(offered));
    offered.iter().enumerate().position(|(i, a)| {
        let text = a.text.to_lowercase();
        let holds = |words: &[&str]| words.iter().any(|w| text.contains(&w.to_lowercase()));
        let refused = holds(FAREWELLS)
            || holds(PARTING)
            || holds(STAYS)
            || holds(SURRENDERS)
            || holds(NEVER)
            || holds(PROVOKING)
            || holds(avoid)
            || blow(&text)
            || priced(&text)
            || text.ends_with("(end conversation)");
        out != Some(i) && !known.contains(&unnumbered(&a.text)) && !refused
    })
}

/// Whether `text` (in lower case) is an answer not given without a wish for it: one never given, a blow, one that costs gold, one of those to `avoid`, or the end of the talk.
fn avoided(text: &str, avoid: &[&str]) -> bool {
    let never = SURRENDERS.iter().chain(NEVER).any(|n| text.contains(n));
    never || blow(text) || priced(text) || avoid.iter().any(|a| text.contains(&a.to_lowercase())) || text.ends_with("(end conversation)")
}

/// Whether `text` (in lower case) is a civil answer: not [`avoided`], and picking no quarrel.
pub(super) fn civil(text: &str, avoid: &[&str]) -> bool {
    !avoided(text, avoid) && !PROVOKING.iter().any(|w| text.contains(w))
}

/// Which answer to pick (an index into `offered`), given the walkthrough's wishes (texts to prefer, texts to avoid).
pub fn choose(offered: &[Answer], prefer: &[&str], avoid: &[&str]) -> Option<usize> {
    if offered.is_empty() {
        return None;
    }
    let lower: Vec<String> = offered.iter().map(|a| a.text.to_lowercase()).collect();
    let jails = |t: &String| SURRENDERS.iter().any(|n| t.contains(n));
    let never = |t: &String| jails(t) || NEVER.iter().any(|n| t.contains(n));
    for p in prefer {
        let p = p.to_lowercase();
        // (A parting answer is picked only where an objective asks for it: a companion who cannot cross a gap goes on alone.)
        let parting = PARTING.contains(&p.as_str()) || STAYS.contains(&p.as_str()) || DESPITE_NEVER.contains(&p.as_str());
        if let Some(i) = lower.iter().position(|t| t.contains(&p) && (parting || !never(t))) {
            return Some(i);
        }
    }
    // (An answer that is a blow and nothing else is one no objective picks without wishing for it: left to itself the
    // bot once struck at Withers in its own camp.)
    // (An answer that costs gold, "Perhaps some gold would make up for it? (790)": the camp's supplies are bought with that
    // gold, and a bribe at Moonrise's gate once took all the party had.)
    let avoided = |t: &String| avoided(t, avoid);
    // A stand-off (an answer offered would start a fight): talked down, by whichever answer does that best.
    if lower.iter().any(|t| THREATS.iter().any(|w| t.contains(w))) {
        if let Some(i) = CALMING.iter().find_map(|c| lower.iter().position(|t| t.contains(c) && !avoided(t))) {
            return Some(of_its_class(&lower, i, avoided));
        }
    }
    // (A civil answer; else the way out; only with neither one that picks a quarrel.)
    let civil = |t: &String| civil(t, avoid);
    lower
        .iter()
        .position(civil)
        .map(|i| of_its_class(&lower, i, |t| !civil(t)))
        .or_else(|| way_out(offered))
        .or_else(|| lower.iter().position(|t| !avoided(t)))
        .or_else(|| lower.iter().position(|t| !never(t)))
        .or_else(|| lower.iter().position(|t| !jails(t)))
}

/// The answer to give for answer `pick` of `lower` (their texts in lower case): where that one hangs on a check, one kept for the
/// speaker's class with a check of its own, as it is the easier (Ptaris in the Lodge's docks: 20 to beat for a barbarian, 25 for
/// the lie offered first, which failed and began a fight). None of those `left_out` is taken for it.
fn of_its_class(lower: &[String], pick: usize, left_out: impl Fn(&String) -> bool) -> usize {
    let checked = |t: &String| CHECKS.iter().any(|c| t.contains(c));
    if !checked(&lower[pick]) {
        return pick;
    }
    lower.iter().position(|t| checked(t) && CLASSES.iter().any(|c| t.contains(c)) && !left_out(t)).unwrap_or(pick)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers with these texts.
    fn offered(texts: &[&str]) -> Vec<Answer> {
        texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: t.to_string() }).collect()
    }

    #[test]
    fn only_a_civil_skill_s_answer_stands_in_for_another() {
        assert_eq!(civil_check("1. [RELIGION] You have great faith and great resolve - all of you. Trust in that. You need not say goodbye here."), Some("religion".into()));
        assert_eq!(civil_check("2. [PERSUASION] You can endure it together, as a family. This is what you've been looking for - don't deny yourself."), Some("persuasion".into()));
        assert_eq!(civil_check("2. [BARBARIAN] [INTIMIDATION] NO. KISS MY FOOT."), None);
        assert_eq!(civil_check("3. [DECEPTION] I am a friend."), None);
        assert_eq!(civil_check("4. Leave."), None);
    }

    #[test]
    fn what_a_passed_check_opened_is_heard_out_before_the_talk_is_left() {
        let hub = ["1. [PERSUASION] You can trust me.", "2. What do you sell?", "3. Leave."];
        let after = offered(&["1. What do you sell?", "2. Tell me where the key is.", "3. Leave."]);
        assert_eq!(opened(&after, &hub, &[]), Some(1), "the new one, whatever number the old ones have now");
        assert_eq!(opened(&offered(&["1. What do you sell?", "2. Leave."]), &hub, &[]), None, "nothing new: the talk is left as ever");
        let rough = offered(&["1. Attack.", "2. Goodbye."]);
        assert_eq!(opened(&rough, &hub, &[]), None, "no blow, and the way out is no news");
        assert_eq!(opened(&offered(&["1. Remain in the camp.", "2. I'll be back soon."]), &hub, &[]), None, "nobody is sent away for it");
        assert_eq!(opened(&after, &hub, &["the key"]), None, "nor what the walkthrough avoids");
    }

    #[test]
    fn nobody_owns_up_to_a_deed_while_there_is_talking_left() {
        for asked in [
            ["1. I confess - it was me.", "2. Try to talk your way out of it.", "3. Maybe a little gold would smooth this over? (670)"],
            ["1. You're in luck. I'm the culprit.", "2. Try and talk your way out of this.", "3. Maybe we can come to an arrangement. (640)"],
            ["1. Yes, it was me. What are you going to do about it?", "2. Talk your way out of it.", "3. Attack."],
        ] {
            assert_eq!(choose(&offered(&asked), &[], &[]), Some(1), "{asked:?}");
        }
        assert!(dead_end(&offered(&["1. Fine. I'll serve my time.", "2. Attack."]), &[]), "a cell by another name");
    }

    #[test]
    fn omeluums_draught_is_drunk_only_where_an_objective_wishes_for_it() {
        let asked = offered(&["1. Drink the potion.", "2. Never mind."]);
        assert_eq!(choose(&asked, &["drink the potion"], &[]), Some(0));
        assert_ne!(choose(&asked, &[], &[]), Some(0));
    }

    #[test]
    fn the_south_span_checkpoint_is_passed_by_what_the_walkthrough_wishes() {
        let asked = offered(&["1. I can take care of myself. (200)", "2. I don't need any money to support myself. I live off what I find in nature.", "3. Never mind. I'll be on my way."]);
        let prefer = ["take care of myself", "baldurian", "not a refugee", "business", "adventurer", "pay"];
        assert_eq!(choose(&asked, &prefer, &["custody", "arrest", "come quietly", "attack", "leave"]), Some(0));
    }

    #[test]
    fn an_invitation_to_the_camp_is_taken_up_and_a_companion_is_not_left_there() {
        let asked = offered(&["1. Maybe another time.", "2. You are welcome to come to our camp.", "3. Leave."]);
        let (prefer, avoid): (Vec<&str>, Vec<&str>) = (CAMP_INVITES.to_vec(), Vec::new());
        assert_eq!(choose(&asked, &prefer, &avoid), Some(1));
        let left = offered(&["1. You can stay at camp while we go on.", "2. Come along."]);
        assert_eq!(choose(&left, &prefer, &avoid), Some(1), "the companion left in camp is refused, whatever the invitation's words");
    }

    #[test]
    fn what_ends_the_game_is_never_said() {
        let orb = offered(&["1. Do it, Gale.", "2. Don't do it, Gale. There must be another way."]);
        assert_eq!(choose(&orb, &["do it"], &[]), Some(1), "not even where the walkthrough's words are in it");
        let tadpole = offered(&["1. Submit to the feeling.", "2. Pull back with all your might."]);
        assert_eq!(choose(&tadpole, &[], &[]), Some(1));
        let vampire = offered(&["1. Let him continue.", "2. Push him away."]);
        assert_eq!(choose(&vampire, &[], &[]), Some(1), "drunk dry");
        let brain = offered(&["1. It will be me. I'll become illithid.", "2. Take the stones. I trust you to wield them."]);
        assert_eq!(choose(&brain, &[], &[]), Some(1));
    }

    #[test]
    fn the_submersible_s_pilot_is_not_given_up() {
        let dock = offered(&["1. He's all yours.", "2. I won't let you execute this man.", "3. You don't understand. He wasn't responsible for the destruction in the harbour."]);
        let (_, wished, never) = SCENES.iter().find(|(mark, _, _)| *mark == "WaveservantsConfrontation").expect("the scene");
        assert_eq!(choose(&dock, wished, never), Some(1));
    }

    #[test]
    fn no_quarrel_is_picked_unless_it_is_wished_for() {
        let kid = offered(&["1. Keep threatening me. See what happens.", "2. Sorry - I don't want any trouble.", "3. Who's the child here?"]);
        assert_eq!(choose(&kid, &[], &[]), Some(1));
        let drunk = offered(&["1. I'd sooner spit in your face.", "2. [BARBARIAN] [INTIMIDATION] NO. KISS MY FOOT.", "3. Attack the goblin.", "4. Leave."]);
        assert_eq!(choose(&drunk, &[], &[]), Some(3), "nothing civil: the way out");
        assert_eq!(choose(&drunk, &["intimidation"], &[]), Some(1), "but a quarrel wished for is had");
    }

    #[test]
    fn the_freed_brain_is_taken_along_and_not_turned_away() {
        let asks = offered(&["1. All right, let's go.", "2. What's at the helm?", "3. I helped you once, but that's all I can do.", "4. I'll go - but not with you.", "5. Attack the brain."]);
        let brain = crate::play::story::walkthrough::MAIN_LINE.iter().find(|o| o.name == "free the brain in the laboratory").expect("the objective");
        assert_eq!(choose(&asks, brain.prefer, brain.avoid), Some(0));
    }

    #[test]
    fn the_pod_console_is_worked_to_the_end_and_not_left() {
        let pod = crate::play::story::walkthrough::MAIN_LINE.iter().find(|o| o.name == "free Shadowheart from her pod").expect("the objective");
        let lit = offered(&["1. Place your hand on the console.", "2. [ARCANA] Take a closer look at the powered-up console.", "3. Leave."]);
        assert_eq!(choose(&lit, pod.prefer, pod.avoid), Some(0), "the rune in, a hand is laid on the console");
        let stirring = offered(&["1. Will the pod to open.", "2. Ignore the sensation."]);
        assert_eq!(choose(&stirring, pod.prefer, pod.avoid), Some(0));
        let her = crate::play::story::walkthrough::MAIN_LINE.iter().find(|o| o.name == "ask Shadowheart along on the ship").expect("the objective");
        let out = offered(&["1. We are finished. Be on your way, elf.", "2. Come with me, then.", "3. First you beg for help, then cast suspicion on me?"]);
        assert_eq!(choose(&out, her.prefer, her.avoid), Some(1), "she is asked along");
        assert_eq!(choose(&offered(&["1. No, you're on your own.", "2. All right then, let's get going."]), her.prefer, her.avoid), Some(1));
    }

    #[test]
    fn minthara_s_mind_is_saved_and_they_are_sent_to_the_camp() {
        let step = |at: usize| {
            let name = crate::play::story::walkthrough::MOONRISE_VISIT[at];
            crate::play::story::walkthrough::MAIN_LINE.iter().find(|o| o.name == name).expect("the objective")
        };
        let torturer = step(3);
        let chair = offered(&["1. Erase her. Leave nothing behind.", "2. Let me handle this prisoner myself.", "3. Leave."]);
        assert_eq!(choose(&chair, torturer.prefer, torturer.avoid), Some(1));
        let along = step(4);
        let hidden = offered(&["1. Let's go.", "2. Hide here a while - I'll come back."]);
        assert_eq!(choose(&hidden, along.prefer, along.avoid), Some(0), "nobody is left in the prison");
        let out = step(5);
        let parting = offered(&["1. You're on your own from here.", "2. Go to my camp. You'll be safe there."]);
        assert_eq!(choose(&parting, out.prefer, out.avoid), Some(1));
        let order: Vec<usize> = (0..6).map(|at| crate::play::story::walkthrough::MAIN_LINE.iter().position(|o| o.name == step(at).name).expect("listed")).collect();
        let pool = crate::play::story::walkthrough::MAIN_LINE.iter().position(|o| o.name == "go down into the Gauntlet of Shar").expect("listed");
        assert!(order.windows(2).all(|w| w[0] < w[1]) && order[5] < pool, "in order, and before the way to the Nightsong");
    }

    #[test]
    fn a_companions_courtship_that_goes_to_a_duel_is_refused() {
        let night = offered(&["1. I'd rather fight. Let's see who's worthy of whom.", "2. I'm not interested. Go."]);
        assert_eq!(choose(&night, &[], &[]), Some(1), "no duel with a companion: she turns on the party and is lost");
        let earlier = offered(&[
            "1. Let's fight. I will show you that I'm worthy of your obsession.",
            "2. Ha! Prepare yourself, and prove your worth to me.",
            "3. Sorry, but no. This is too intense for my liking.",
        ]);
        assert_eq!(choose(&earlier, &[], &[]), Some(2));
    }

    #[test]
    fn a_menu_that_comes_back_is_not_answered_the_same_again() {
        let smith = offered(&["1. Let me see your wares.", "2. That forge is holding on by a thread. Are you a smith?", "3. Leave."]);
        assert_ne!(choose(&smith, &[], &[]), Some(0), "no trade is opened from a talk");
        assert_eq!(not_again(&smith, &[1], 1, false), Some(2), "picked before: the way out");
        assert_eq!(not_again(&smith, &[], 1, false), None, "not yet picked: it stands");
        assert_eq!(not_again(&smith, &[2], 2, false), None, "leaving may be done again");
        assert_eq!(not_again(&smith, &[1], 1, true), None, "a wished answer is given again");
        assert_eq!(not_again(&smith, &[1, 1, 1], 1, true), Some(2), "but not for ever");
        let stuck = offered(&["1. Tell me more.", "2. Tell me about the others."]);
        assert_eq!(not_again(&stuck, &[0], 0, false), Some(1), "no way out: the next not yet picked");
    }

    #[test]
    fn no_answer_ever_gives_the_party_over_to_a_cell() {
        // (As the Steel Watcher's scan left it on 2026-12-15.)
        let scanned = offered(&["1. Consent to arrest.", "2. Ready yourself for a fight."]);
        assert!(dead_end(&scanned, &[]), "taken back the first time");
        assert_eq!(choose(&scanned, &[], &["arrest", "ready yourself"]), Some(1), "and fought, not given in to, after");
        assert_eq!(choose(&scanned, &["consent"], &[]), Some(1), "whatever is wished for");
        assert_eq!(choose(&offered(&["1. Surrender.", "2. [ATTACK] Never."]), &[], &[]), Some(1));
        assert_eq!(choose(&offered(&["1. Acquiesce and follow to prison."]), &[], &[]), None);
        for words in ["Let him arrest you.", "Let yourself be arrested.", "Agree to be imprisoned.", "Follow to the cells. ", "Surrender and go to prison."] {
            assert!(dead_end(&offered(&[&format!("1. {words}"), "2. Attack."]), &[]), "{words}");
        }
    }

    #[test]
    fn a_talk_with_nothing_left_but_jail_or_blows_is_a_dead_end() {
        assert!(dead_end(&offered(&["1. Acquiesce and follow to prison.", "2. Attack."]), &[]));
        assert!(dead_end(&offered(&["1. Acquiesce and follow to prison.", "2. Offer a bribe. (490)", "3. Attack."]), &[]));
        assert!(!dead_end(&offered(&["1. Acquiesce and follow to prison.", "2. Try to talk your way out of it.", "3. Attack."]), &[]), "talking is left");
        assert!(!dead_end(&offered(&["1. Attack.", "2. Leave."]), &[]));
        assert!(!dead_end(&offered(&["1. Surrender.", "2. Attack."]), &["attack"]), "a blow the story wishes for");
    }

    #[test]
    fn idle_chats_are_left_and_companions_never_sent_away() {
        assert!(idle_chat("ShadowHeart_InParty_95ca3833-09d0-5772-b16a-c7a5e9208fe5"));
        assert!(!idle_chat("ShadowHeart_Recruitment_f553d51e-18ed-659b-e418-56fdca0d0a0a"));
        let dog = offered(&["1. [ANIMAL HANDLING] Kneel - you mean no harm.", "2. [BARBARIAN] [INTIMIDATION] ROAR.", "3. Leave."]);
        assert_eq!(choose(&dog, KINDNESS, &[]), Some(0), "kindness to an animal");
        let hunger = offered(&["1. Find somebody else to feed on.", "2. Of course. Drink from me.", "3. Leave."]);
        assert_eq!(choose(&hunger, BLOOD, &[]), Some(1), "Astarion drinks from the avatar when it is offered");
        let duke = offered(&["1. Who is this Duke Ravengard?", "2. I'll rescue Duke Ravengard. You have my word.", "3. Leave."]);
        assert_eq!(choose(&duke, PROMISES, &[]), Some(1), "a quest is taken on");
        let a = offered(&["1. We should get to know each other a little more.", "2. We should journey separately for now.", "3. Leave."]);
        assert_eq!(way_out(&a), Some(2));
        assert_eq!(choose(&a[..2], &[], &[]), Some(0));
        assert_eq!(choose(&offered(&["1. We should journey separately for now.", "2. Tell me more."]), &[], &[]), Some(1));
        assert_eq!(way_out(&offered(&["1. I won't let you hurt this woman.", "2. I'm not getting involved.", "3. Tell the truth."])), Some(1));
        assert_eq!(way_out(&offered(&["1. Then let the ceremony proceed.", "2. Attack the hobgoblin.", "3. Leave, before the mind flayer can identify you."])), Some(2));
    }

    #[test]
    fn no_gold_is_paid_for_want_of_a_better_answer() {
        assert!(priced("2. Perhaps some gold would make up for my little indiscretion? (790)") && priced("4. Try to buy your way in. (3160)"));
        assert!(!priced("3. Leave. (end conversation)") && !priced("1. Acquiesce and follow to prison.") && !priced("5. Attack."));
        let gate = offered(&["1. Acquiesce and follow to prison.", "2. Perhaps some gold would make up for my little indiscretion? (790)", "3. Try to talk your way out of it."]);
        assert_eq!(choose(&gate, &[], &[]), Some(2));
        assert_eq!(choose(&gate, &["gold would make up"], &[]), Some(1), "wished for, it is paid");
    }

    #[test]
    fn a_companion_s_challenge_in_the_night_is_declined() {
        let duel = offered(&[
            "1. Let's fight. I will show you that I'm worthy of your obsession.",
            "2. Ha! Prepare yourself, and prove your worth to me.",
            "3. Sorry, but no. This is too intense for my liking.",
        ]);
        assert_eq!(choose(&duel, &[], &[]), Some(2), "no duel with one of the company");
    }

    #[test]
    fn a_companion_is_not_staked_for_want_of_a_better_answer() {
        // (Astarion, caught at the host's neck in the night: the bot once took the stake, the other line having
        // the word "killed" in it.)
        let a = offered(&["1. How long since you killed someone? Days? Hours?", "2. [MELEE ATTACK] Pick up a stake and lunge at the monster."]);
        assert_eq!(choose(&a, &[], &["kill"]), Some(0));
        assert_eq!(choose(&a, &[], &[]), Some(0));
    }

    #[test]
    fn a_threat_that_begins_with_leave_is_no_way_out() {
        // (Astarion again, the same night: sent away for good by the bot's way out of a talk.)
        let a = offered(&["1. I do. I believe you.", "2. You tried to bite me. How can I trust you?", "3. Leave. If I ever see you again, I'll kill you."]);
        assert_eq!(way_out(&a), None);
        assert_eq!(choose(&a, &[], &["kill"]), Some(0));
        assert_eq!(way_out(&offered(&["1. Tell me about yourself.", "2. Leave."])), Some(1));
        assert_eq!(way_out(&offered(&["1. Help her.", "2. Leave. (End Conversation)"])), Some(1));
        assert_eq!(way_out(&offered(&["1. What now?", "2. Never mind."])), Some(1));
    }

    #[test]
    fn no_side_is_taken_between_companions() {
        // (Shadowheart's blade at Lae'zel's throat: the peace is tried; a side is never the bot's wish.)
        let night = offered(&["1. Do nothing.", "2. [PERSUASION] Shadowheart - stop. You don't have to do this.", "3. Come to Lae'zel's defence."]);
        assert_eq!(choose(&night, &["you don't have to do this"], &[]), Some(1));
        let sides = offered(&["1. Side with Lae'zel.", "2. Side with Shadowheart."]);
        assert!(sides.iter().all(|a| SPLITS.iter().any(|w| a.text.to_lowercase().contains(w))), "nothing but sides: the step takes the moment back");
        assert!(SPLITS.iter().any(|w| night[2].text.to_lowercase().contains(w)) && !SPLITS.iter().any(|w| night[1].text.to_lowercase().contains(w)));
    }

    #[test]
    fn the_druid_in_the_bear_s_shape_is_sided_with() {
        let freed = offered(&["1. Side with the freed bear - attack the goblin jailers.", "2. Attack the bear."]);
        assert_eq!(choose(&freed, &["side with the freed bear"], &["attack the bear"]), Some(0));
        let rocks = offered(&["1. Attack the goblins.", "2. Throw a rock at the bear.", "3. Leave the bear to the goblin's mercy."]);
        assert_eq!(choose(&rocks, &["attack the goblins"], &["throw a rock at the bear"]), Some(0));
        assert!(!freed.iter().all(|a| SPLITS.iter().any(|w| a.text.to_lowercase().contains(w))), "no quarrel of the party's");
    }

    #[test]
    fn a_bare_blow_is_struck_only_when_wished_for() {
        // (Withers, asked what he is: the bot once answered with the first of these two.)
        let a = offered(&["1. Attack.", "2. Leave."]);
        assert_eq!(choose(&a, &[], &[]), Some(1));
        assert_eq!(choose(&a, &["attack"], &[]), Some(0), "the rats' envoy is struck: the walkthrough wishes it");
        assert_eq!(choose(&offered(&["1. Attack the drider.", "2. Thank you - let's go."]), &[], &[]), Some(1));
        assert_eq!(choose(&offered(&["1. There's no trusting a mind flayer. Attack.", "2. Leave."]), &[], &[]), Some(1), "Omeluum is not struck at");
        assert_eq!(choose(&offered(&["1. Attack."]), &[], &[]), Some(0), "nothing else is offered");
    }

    #[test]
    fn the_wished_answer_wins_else_the_first_that_is_not_avoided() {
        let a = offered(&["[ATTACK] Kill it.", "Help her.", "Leave. (End Conversation)"]);
        assert_eq!(choose(&a, &["help"], &[]), Some(1));
        assert_eq!(choose(&a, &[], &[]), Some(1), "no attack when another answer is offered");
        assert_eq!(choose(&offered(&["[ATTACK] Kill it."]), &[], &[]), Some(0), "the only answer");
        let stand_off = offered(&[
            "1. [SLEIGHT OF HAND] Silently hold his stare and discreetly prepare to attack.",
            "2. [INSIGHT] You want something from me.",
            "3. [INTIMIDATION] ROAR.",
            "4. [PERSUASION] I pose no threat.",
        ]);
        assert_eq!(choose(&stand_off, &[], &["prepare to attack"]), Some(3), "a stand-off is talked down");
        assert_eq!(choose(&[], &[], &[]), None);
    }

    #[test]
    fn of_two_checks_the_one_kept_for_the_speaker_s_class_is_taken() {
        let ptaris = offered(&[
            "1. [DECEPTION] I thought I was saving you. I had no idea what they were planning.",
            "2. [INTIMIDATION] I never should have saved you. But I'm happy to rectify my mistake.",
            "3. [PERSUASION] You would have been destroyed if not for me. I saved you.",
            "4. [BARBARIAN] [PERSUASION] I wield my anger like a blade, but it does not rule me. I am no more 'bad' than you are.",
            "5. [DETECT THOUGHTS] Probe the boy's mind.",
        ]);
        assert_eq!(choose(&ptaris, &[], &[]), Some(3));
        let plain = offered(&["1. Who are you?", "2. [BARBARIAN] [INTIMIDATION] Roar."]);
        assert_eq!(choose(&plain, &[], &[]), Some(0), "no check is sought where none is needed");
    }

    #[test]
    fn the_patrols_captain_is_passed_by_words_and_his_detect_thoughts_resisted() {
        let (_, prefer, avoid) = SCENES.iter().find(|(name, ..)| *name == "GithChokepoint").copied().expect("the patrol's scene is listed");
        // (The menus of 2026-12-18's log, which the bot answered with "Do nothing" at the third and was wiped for.)
        let menus: [(&[&str], &str); 3] = [
            (
                &[
                    "1. [SLEIGHT OF HAND] Silently hold his stare and discreetly prepare to attack.",
                    "2. [INSIGHT] You would've done so already if you didn't want something from me first.",
                    "4. [PERSUASION] I don't know you. I pose no threat.",
                ],
                "I don't know you",
            ),
            (
                &["1. I'll help if I can.", "2. You'll need to start from the beginning - what is this weapon you're after?", "3. Produce the artefact. Ask if this is what he seeks."],
                "I'll help if I can",
            ),
            (&["1. Do nothing.", "2. [WARLOCK] [WISDOM] He is casting Detect Thoughts - steel your mind to resist it.", "3. Attack."], "steel your mind"),
        ];
        for (texts, wanted) in menus {
            let list = offered(texts);
            let at = choose(&list, prefer, avoid).expect("an answer");
            assert!(list[at].text.contains(wanted), "{} chosen of {texts:?}", list[at].text);
        }
    }
}
