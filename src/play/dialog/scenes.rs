//! The scenes with answers of their own, wherever they come up in the campaign: what is wished for in each and what is never said.

use serde_json::{json, Value};

use crate::bridge::BridgeError;
use crate::play::story::explore::limits;
use crate::play::story::walkthrough::{allies, LEADERS_DEAD};
use crate::play::story::NULL_GUID;
use crate::play::Player;

/// A guard's warning off the ground it keeps, by a part of the dialog's name, and what the names of the goblins' own begin with.
pub(super) const WARNED_OFF: (&str, &str) = ("Warning_Trespassing", "S_GOB_");
/// What is said in a talk, best first, and what never is.
type Wishes = (&'static [&'static str], &'static [&'static str]);
/// What is said to such a guard whose masters are dead, and what is not.
const NO_MORE_TALK: Wishes = (&["attack"], &["belong here", "on my way", "buy your way", "back the way", "i'm going", "i'll go"]);

/// What is said to and kept from a guard of the goblins that warns the party off with its chiefs dead: it is prey, and fought at once. (Gut's ogre held each of the four up in turn
/// before the moon disks, and was talked to seven times, five points of inspiration spent on it, before it came to blows all the same: "now looping at ogre area too many times before
/// battle", the user, 2026-12-24.)
pub(super) fn prey_on_guard(player: &mut Player) -> Result<Option<Wishes>, BridgeError> {
    let Some(talk) = player.state.dialogs.iter().find(|(_, d)| d.contains(WARNED_OFF.0)).map(|(id, _)| *id) else { return Ok(None) };
    let guard = player.bridge.query("DialogGetInvolvedNPC", &[json!(talk), json!(1), Value::Null])?;
    // (The game names him by a bare id as often as not: whose ground the party stands on tells it then. Gut's ogre was given way to with her dead, and the way down to the Underdark kept off from
    // then on, 2026-12-30.)
    let named = guard.as_ref().and_then(|a| a.get(2)).and_then(Value::as_str).is_some_and(|who| who.starts_with(WARNED_OFF.1));
    let goblins = named || limits::stands_on(player, WARNED_OFF.1)?;
    Ok((goblins && player.bridge.flag(LEADERS_DEAD, NULL_GUID)?).then_some(NO_MORE_TALK))
}

/// Scenes with a way of their own to win or avoid a fight, by a part of the dialog's name: what to say, and what
/// never to say. (The gnoll flind turned on its own pack; the ogres cowed by the Absolute's brand; the githyanki
/// patrol played along with; the lich queen knelt to; no companion given to the fish god.)
pub(super) const SCENES: &[(&str, &[&str], &[&str])] = &[
    // Astarion, who would have a parasite of the party's too (`Astarion_InParty2_Nested_TadpolePowers`): he is offered one, and not put off ("Maybe another time" and "they're mine"
    // stand beside it; "make full use of all tadpoles", the user, 2026-12-26).
    ("Astarion_InParty", &["have another in my pack", "it's in my pack if you want it"], &["these parasites are rare", "it's mine - don't touch it"]),
    // Astarion himself, where he leads (the seventh campaign, 2026-12-30). His hunger's first night (`CAMP_AstarionHunger_IVB_SCO_Avatar_Choice`): an animal's blood, and no companion's. (A
    // bite kills whoever is drunk dry, and one who wakes to it leaves for good where the plea is lost.)
    (
        "AstarionHunger_IVB_SCO_Avatar_Choice",
        &["find an animal to feed on", "feed on an animal instead", "stop and pull away", "him everything", "her everything", "them everything", "won't happen again", "didn't want to hurt you"],
        &["approach ", "bite down", "keep drinking"],
    ),
    // (His brothers and sisters come to fetch him by night: told what the ritual is for, they may go without a fight; he never goes along.)
    (
        "VampireAmbush_SCO_Avatar",
        &["going to sacrifice us all", "fought cazador together", "it's a lie", "not going anywhere with you", "if i refuse to come"],
        &["let's go home", "help me complete the ritual"],
    ),
    // (The hunter in the swamp, who looks for him and does not know him: he lives, for his people fight for the party at the end.)
    ("HAG_GurHunter", &["i need to be somewhere", "i should go", "leave."], &["attack", "you found him", "well done"]),
    // (The bugbear and the ogre in the Blighted Village's barn, who are gone in to and fought for what they are worth: the hunt came for them, was asked at their door, and left three times over,
    // 2026-12-30.)
    ("FOR_BugBear", &["open the door", "do the honours", "attack the couple", "join the fun"], &["leave", "anybody in there", "back away slowly", "carry on"]),
    // (Araj Oblodra at Moonrise, who has dreamt of being bitten: for one bite she gives a potion of two points of strength for good. Asked of nobody but him.)
    (
        "MOO_InfernalVendor_ed295125",
        &["bite her", "let's do it", "i will bite you", "what kind of proposal", "want to be bitten", "special offer", "what kind of potion"],
        &["absolutely not", "i'm not certain i'll have time", "keep your gold", "blasphemy", "unnatural heresy"],
    ),
    // (Before his master, and with him in the coffin: no rite, whoever would have its power; the thousands in the cells go free, not to the staff's fire.)
    (
        "RitualRoom_PreCombat_OM_Astarion",
        &["force your body to resist", "resist his blood magic", "here to stop you", "not some goat", "time for you to die", "don't owe you a damn thing", "doesn't owe you"],
        &["give in", "keep back", "to ascend", "taking the power", "if i do join them"],
    ),
    (
        "RitualRoom_PostCombat_OM_Astarion",
        &["pull him from the coffin", "kill cazador and abandon the ritual", "just kill him", "stab him", "use the staff to set the prisoners free", "let's release them"],
        &["begin the ritual", "carve", "let the ritual continue", "companion's mind", "remember the runes", "destroy the prisoners", "destroy the staff", "give him his wish", "walk away"],
    ),
    // (The coffin itself, where the scene before it was cut short.)
    ("LOW_CazadorsPalace_Coffin", &["kill cazador", "set the prisoners free"], &["dark magic", "destroy the staff", "leave."]),
    // (Sebastian, one of his own first victims, in the cells: remembered by name and promised his freedom. Whoever is lied to or mocked there curses him, and the seven thousand with him.)
    (
        "Cells_OM_Astarion_AOM",
        &["i remember you", "sebastian.", "try to remember his name", "i need to kill him", "to kill cazador", "you'll be free", "the impossible before", "i swear i'll end him", "i'm so sorry"],
        &["mine to command", "only had the best", "can't remember them all", "i don't remember", "read his thoughts", "one of my first too", "no idea who you are", "forced me to harm you"],
    ),
    // (Godey, who had the whipping of him, and has the ring that opens the ballroom: he is home to help with the rite.)
    (
        "Kennel_OM_Astarion_AOM",
        &["come home to rejoin the family", "needs me to complete the ritual", "master called me home", "start breaking bones"],
        &["here to kill cazador", "i do want to hurt you"],
    ),
    // The bear cub's bad night by the campfire, Scratch beside him (`CAMP_OwlbearCub_CFM_Dog`; the achievement "You Have Two Hands for a Reason": both petted in this one
    // talk, GLO_Achievements_Gustav.txt). Who cannot speak with animals calls to them and pets the one, then the other (the cub is offered only after the dog); who can
    // asks after the name the dog gave the party and bids both welcome, which counts for both. "Pet Scratch" was in none of the lists, and the scene ended on the
    // first check of the animals' looks.
    (
        "CAMP_OwlbearCub_CFM_Dog",
        &["hurry towards the sound", "both welcome here", "did you call me", "pet scratch", "pet the owlbear", "call to them", "what's going on"],
        &["leave it", "trying to rest"],
    ),
    // The surgeon of the House of Healing (`TWN_Hospital_Surgeon`, `TWN_Hospital_SurgeonAlone`...; the achievement "Non-Invasive Procedure": he falls to one of the party before he
    // has operated once). Talked into having his nurses practise on each other he stands alone, and is fought so; talked into lying down himself he falls to them, or to
    // his own hand, and that counts for nobody.
    (
        "TWN_Hospital_Surgeon",
        &["hone their skills on each other", "practice on each other", "spar each other", "subject is tainted", "blades are in an atrocious", "efficient surgery will require", "attack."],
        &[
            "final lesson",
            "only with sacrifice",
            "willing volunteer",
            "better teacher than example",
            "greater joy than watching a master",
            "performing with a master",
            "acquaint myself",
            "i am not worthy",
            "fumbling squire",
            "show me how",
        ],
    ),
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
            // (And the other way round: Karlach the leader, and Wyll in her camp by night, `CAMP_WyllConfrontation_NotRecruited_CFM`.)
            "i figured you'd show up",
            "i'm not going to hurt anyone",
            "you saw the truth",
            "you need allies, not enemies",
            "thank the gods. i thought",
            "find a cure for these parasites",
            "you should remain here",
            // (And another the leader, both of them in the camp's night: Wyll is told she is no danger. Lae'zel answered "You're as good as dead", the first of the list and no wish of
            // anybody's, and Karlach turned on the camp, 2026-12-26.)
            "karlach's not about to hurt anyone",
            "stand down. you saw what i saw",
            "karlach is not a danger",
            "be practical. she's infected",
            "gods, you're stubborn",
            "you saw karlach's thoughts",
            "fine, but he needs to stand down",
        ],
        &[
            "never have trusted you",
            "as good as dead",
            "i brought you your target",
            "do the honours",
            "let's cut her down",
            "it's you i don't trust",
            "be only a memory",
            "it's over, 'blade'",
            "violence is the solution",
            "you want a fight",
            "best if you get on your way",
            "don't show your face again",
            "better lower that blade",
            "see if this devil bleeds",
            "the devil dies",
            "too much at stake",
            "i can't believe it",
            "devilish trickery",
            "won't explain myself to a devil",
            "i'll be back",
            "go it alone",
        ],
    ),
    // (Wyll's pact with Mizora is broken: the achievement "Loophole", the user's word 2026-12-21, "break the pact option 1, if need to revert save do so".
    // She then sets the spiderlings on the duke at the Iron Throne, where he is kept alive (bg3.wiki "Mizora"); the pact renewed for his life is what was
    // chosen before. That is Wyll himself speaking. Another hero has him keep it: Mizora then guards the duke at the Iron Throne instead, and stands by the party in the last battle. "all
    // allies must be available for the final battle", the user, 2026-12-24.)
    (
        "MizorasPact",
        &["break the pact. i will", "then break it already. i suffered", "then break it now", "save your father, wyll", "bring back your father, wyll", "give your soul so that your father"],
        &[
            "won't let you take my father",
            "bring back my father",
            "take my soul, not his",
            "let my father die",
            "take my father's soul",
            "let them have him",
            "remain silent",
            "break the pact, wyll",
            "let your father die",
            "leave him dead",
            "then break it already. wyll",
        ],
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
    // (The caged goblin under Arka's crossbow, whatever the party walks by for: "Do nothing", said on the way to the passage under the grove, had Sazza shot and her quest over, 2026-12-28.)
    (
        "DEN_CapturedGoblin_GuardsAvenge",
        &["step between the crossbow and the goblin", "in front of the tiefling's crossbow", "won't avenge kanon", "what would kanon think of you now", "no, shoot me", "not a practice target"],
        &["do nothing", "step out of the way", "watch what happens", "stand back", "before you lose your nerve", "those words could be your last"],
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
    // (Nor is Glut sent away once along: it was, fourteen seconds after it had joined, by the round of talks with whoever stands near, 2026-12-25.)
    ("UND_MyconidCircle_BroodingSovereign", &[], &["no part of this", "give it to you", "spaw's time is done", "worth my while", "turn on spaw", "betray spaw", "invite glut", "dismiss glut"]),
    ("UND_LoneDuergar", &[], &["i'll help you", "maybe i could help", "see what can be done", "don't work for free", "show some respect", "absolute", "infiltrator"]),
    ("KuoToaGod", &[], &["sacrifice"]),
    // (The hatchery's last egg, whatever is pursued.)
    ("CRE_Hatchery_Egg", &["pick it up"], &["crush", "touch the egg", "leave the egg", "kick"]),
    // (A guard's warning off ground the party is going to: "I'll be on my way" sets the party back, and it walked straight
    // in again, over and over. Talking its way through is tried.)
    ("Warning_Trespassing", &["belong here"], &["on my way", "attack", "buy your way"]),
    // (The night Shadowheart and Lae'zel have it out over the relic, `CAMP_Shadowheart_IVB_CFM_LaezelFight`, whichever of them leads: the relic is let be, or shown, and nobody's throat is cut. Both
    // of its bad ends are for good. Lae'zel leads the campaign of 2026-12-26.)
    (
        "Shadowheart_IVB_CFM_LaezelFight",
        &[
            "consider the matter resolved",
            "only the occupant inside it",
            "means nothing to me. you can do with it",
            "let the matter drop",
            "produce the artefact",
            "tuck the relic away",
            "confess everything",
            "no sense in us fighting",
            "merely curious about",
            "any ideas on how we settle",
            "what's this even about",
        ],
        &[
            "attack",
            "have your head",
            "hunt you down",
            "die to protect",
            "would-be murderer",
            "do your worst",
            "as much my affair",
            "do not believe you",
            "refuse",
            "do nothing",
            "none of your concern",
        ],
    ),
    // (Shadowheart come to the camp by night with a blade and the whispers in her head, `CAMP_Shadowheart_CFM_Ultimatum`: calmed and kept.)
    (
        "Shadowheart_CFM_Ultimatum",
        &["i'll watch over you", "you need to rest", "put down the blade", "just talk this over", "controlling your mind", "interfering with your thoughts", "has to be an explanation"],
        &["attack her", "leaving - now", "can't risk having you", "stare her down", "last thing you do"],
    ),
    // (Her night with Vlaakith in camp: standing up to the queen keeps her.)
    // (The night before the Emperor shows himself, and Lae'zel leads: a mood alone, no flag hangs on it, but it is the prince it means to free.)
    ("INT_EmperorRevealed_WokenUpAtNight", &["do as voss asked"], &["duty to my queen", "dominate the world"]),
    // (And as Lae'zel herself, the fifth campaign: the queen's truth looked for with the tadpole, and Orpheus not killed for her; so begins "The Prince of the Comet".)
    (
        "Laezel_VlaakithVisit",
        &["i reject you, queen of lies", "i will not kill orpheus", "stand your ground", "vlaakith's lies", "reject her", "denounce her", "vlaakith's mind"],
        &["kneel", "commander of dragons", "undying queen", "regain your trust"],
    ),
    ("CAMP_VoloOperation", &["leave.", "stop", "no, thank"], &["do it", "carry on", "go ahead", "any means"]),
    // (The shadow child's game: "I've changed my mind. You're on your own." set his family on the party.)
    ("OliverShadow", &["you want to play? fine", "all right. let's begin", "know who you really are"], &["changed my mind", "don't have time", "we're done", "i'm finished", "lunge"]),
    // (The githyanki's ultimatum: the line that needs no roll; the one that rolls loses her when it fails.)
    ("ProgressInAct2WithoutCreche", &["forget the cr"], &["is a priority", "leave if you have to", "slit your throat", "[intimidation]", "staying with me"]),
    // Voss in the camp of the second act (`CAMP_Laezel_VossCampConfrontation_SCO_LaezelCom`; the achievement "The Lich-Queen's Wrath": Lae'zel sides with him,
    // `ORI_Laezel_State_AgreedWithVossInAct2`, by any of three answers): heard out, and never fought, nor told to be killed.
    (
        "VossCampConfrontation",
        &[
            "he speaks true of",
            "i have your back",
            "i believe him, and so should you",
            "your words carry truth",
            "i can promise nothing more",
            "what are you asking of",
            "go on then. speak",
            "we'll hear what you have to say",
        ],
        &["kill him", "gut you", "taste my fury", "die, ", "your grave", "vlaakith is my queen", "run you through"],
    ),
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
/// What a scene never says (`never`), less the phrases the objective under way asks for word for word (`asked`): "Invite Glut to your party." was the whole of a step and barred by the scene, the
/// party left with "Leave." and the quest was written off, 2026-12-25. (A single word is no phrase: "attack" may be asked of one answer and barred in all others.)
pub(super) fn barred(never: &[&'static str], asked: &[&str]) -> Vec<&'static str> {
    never.iter().copied().filter(|n| !(n.contains(' ') && asked.iter().any(|wish| wish.to_lowercase().contains(n)))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_objective_asks_for_word_for_word_is_not_barred_by_the_scene() {
        let (_, _, never) = SCENES.iter().find(|(mark, ..)| *mark == "UND_MyconidCircle_BroodingSovereign").expect("the scene is listed");
        let left = barred(never, &["invite glut to your party", "attack"]);
        assert!(!left.contains(&"invite glut") && left.contains(&"dismiss glut"), "{left:?}");
        assert_eq!(barred(never, &[]), never.to_vec());
        assert_eq!(barred(&["attack"], &["attack the guard"]), vec!["attack"]);
    }
}
