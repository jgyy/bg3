//! Dialogs: lines play by themselves; when answers are offered, the bot picks one.
//!
//! The answers are buttons in the `Dialogue` widget. While the walkthrough wants something from a conversation (its
//! objective prefers some answers), the bot prefers, in order: the wished answer, then the first answer offered (the
//! game lists the plain way forward first), and it never picks an answer marked as ending the conversation early while
//! another is offered. A conversation the walkthrough wants nothing from is left when a way out is offered.

use std::time::{Duration, Instant};

use serde_json::json;

use super::{Player, Step};
use crate::bridge::osi::flat_distance;
use crate::bridge::ui::{Node, Screen};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::{log_debug, log_info};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.dialog");

/// One answer offered.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// the button to press
    pub id: i64,
    /// what it says
    pub text: String,
}

/// The answers the `Dialogue` widget offers now, in order (each an `AnswerRoot` holding a button).
pub fn answers(screen: &Screen) -> Vec<Answer> {
    let Some(w) = screen.widget("Dialogue") else { return Vec::new() };
    w.all_named("AnswerRoot")
        .into_iter()
        .flat_map(|root| root.walk())
        .filter(|n| n.is_button())
        .filter_map(|n: &Node| {
            let text = n.texts().join(" ");
            (!text.trim().is_empty()).then(|| Answer { id: n.id, text: text.trim().to_string() })
        })
        .collect()
}

/// Answers that would send a companion away, or start a fight: never picked while another answer is offered.
const NEVER: &[&str] = &[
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
    "begin the ritual",
    "she's all yours",
    "offer memories",
    "give up memories",
    "relinquish memories",
    "my heart and soul",
    "have my body",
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
    "to prison",
    "return to your cell",
    "give in",
    "acquiesce",
    "surrender",
    "get out of my camp",
];
/// What the answers that set the party's own against each other say.
const SPLITS: &[&str] = &["side with shadowheart", "side with lae'zel", "side with gale", "side with astarion", "side with wyll", "side with karlach", "'s defence"];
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

/// What is always worth doing where it is offered: kindness to an animal (a dog won so comes to camp), a strange
/// voice heard out.
const KINDNESS: &[&str] = &["pet him", "pet her", "pet the", "reach out to pet", "you mean no harm", "[animal handling]", "[speak with animals]"];
/// Astarion's hunger at night: the answers that let him drink from the avatar (the achievement "Just a Nibble"; the bite is a
/// hurt that passes with a rest, no lasting debuff).
const BLOOD: &[&str] = &["drink from me", "feed on me", "bite me", "let him bite", "let him drink", "you may bite", "you can bite"];
/// An invitation to the party's camp, offered to somebody who is no companion (a rescued prisoner, a stray, an ally): the more of them
/// the camp holds, the better. (Never "stay in camp", which would leave a companion behind: see `NEVER`.)
const CAMP_INVITES: &[&str] = &[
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
const SCENES: [(&str, &[&str], &[&str]); 11] = [
    ("PLA_ConflictedFlind", &["feast on the other gnolls", "devour the other gnolls", "counter her rage"], &[]),
    ("GithChokepoint", &["play along"], &["the truth"]),
    ("FOR_SchoolOgres", &["brand", "chosen disciples", "roar"], &[]),
    // (Her audience alone: the githyanki companion's own night with Vlaakith is named for her too, and kneeling there
    // loses her at the story's end.)
    ("CRE_ChainOfCommand_Vlaakith", &["kneel"], &["shadowheart", "do it yourself", "[detect thoughts]"]),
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
];

/// The marching army's arrest on the west road (`TWN_MarchingArmy_Arrest`): backing off sets the party down clear of it; any other
/// answer jails it.
const ARREST_TALK: &str = "MarchingArmy";
/// The ways of backing off from it.
const BACK_OFF: &[&str] = &["back off", "back away", "we'll go", "turn back", "we're leaving", "head back"];
/// What goes on into it.
const PRESS_ON: &[&str] = &["press on", "continue forward"];
/// News owed to somebody of the camp (a quest of theirs ends on it).
const NEWS: &[&str] = &["your parents are dead", "parents are dead", "passed on", "with the gods", "they're gone", "with kelemvor"];
/// A promise of help, which takes a quest on (a "Leave." there turns it down for good).
const PROMISES: &[&str] = &["you have my word", "i'll rescue", "i will rescue"];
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
pub fn idle_chat(dialog: &str) -> bool {
    dialog.contains("_InParty") || dialog.contains("_CampNight") || dialog.contains("_Camp_Chat")
}

/// The answer that leaves a conversation, if one is offered: one that does nothing else (never one that sends
/// somebody away or threatens: "Leave. If I ever see you again, I'll kill you." is no way out, and cost the party
/// a companion once).
pub fn way_out(offered: &[Answer]) -> Option<usize> {
    let lower: Vec<String> = offered.iter().map(|a| a.text.to_lowercase()).collect();
    let harmless = |t: &String| !NEVER.iter().any(|n| t.contains(n)) && !THREATS.iter().any(|w| t.contains(w));
    // (A plain "Leave." is the whole answer; the other ways out are phrases of longer ones.)
    let said = |t: &String| t.split_once(". ").map_or(t.as_str(), |(_, said)| said).trim().to_string();
    WAYS_OUT.iter().find_map(|w| lower.iter().position(|t| harmless(t) && if *w == "leave." { said(t) == "leave." || said(t) == "leave. (end conversation)" } else { t.contains(w) }))
}

/// Whether an answer costs gold: it ends in the price, in brackets ("... (790)").
fn priced(text: &str) -> bool {
    text.trim_end().strip_suffix(')').and_then(|t| t.rsplit_once('(')).is_some_and(|(_, price)| !price.is_empty() && price.chars().all(|c| c.is_ascii_digit()))
}

/// How long the answers given to a set of answers offered are remembered.
const SAME_MENU: Duration = Duration::from_secs(60);
/// How many times a wished-for answer is given to the same answers offered before it too is left.
const WISHED_AGAIN: usize = 3;
/// How long the answers are given to leave the screen after one is picked before the click is taken to have gone unheard.
const TAKES: Duration = Duration::from_secs(3);
/// How long the answers may be out of the bot's sight and still be the same showing of them.
const AWAY: Duration = Duration::from_secs(5);
/// How many times an unheard click is given again before another answer is tried.
const CLICKS_AGAIN: u32 = 2;

/// The answers offered last, which of them were picked each time they came up, and whether they have left the screen
/// since.
#[derive(Debug, Clone)]
pub struct Menu {
    /// what the answers said
    texts: Vec<String>,
    /// those picked, one for each time they came up
    picked: Vec<usize>,
    /// when an answer was last clicked
    at: Instant,
    /// when the answers were last seen on show
    seen: Instant,
    /// whether they have left the screen since that click
    gone: bool,
    /// how many times the last click went unheard
    unheard: u32,
}

impl Menu {
    /// Notes that the answers are off the screen: shown again, they have come back.
    fn left(&mut self) {
        self.gone = true;
    }
}

/// What is to be done about the answers on show, given those remembered.
#[derive(Debug, PartialEq)]
enum Showing {
    /// an answer was just picked and the answers are still leaving the screen (the list is drawn anew meanwhile, its
    /// buttons with it: taken for the same answers come back, every other one of them was clicked in turn)
    Leaving,
    /// the click went unheard: given again
    Unheard(usize),
    /// to be answered, with the picks made the times they came up before
    Fresh(Vec<usize>),
}

/// What is to be done about the answers `texts` on show at `now`, `menu` being those answered last.
fn showing(menu: Option<&Menu>, texts: &[String], now: Instant) -> Showing {
    let Some(m) = menu.filter(|m| m.texts == texts && now.duration_since(m.at) < SAME_MENU) else { return Showing::Fresh(Vec::new()) };
    if m.gone || now.duration_since(m.seen) >= AWAY {
        return Showing::Fresh(m.picked.clone());
    }
    if now.duration_since(m.at) < TAKES {
        return Showing::Leaving;
    }
    match m.picked.last() {
        Some(&i) if m.unheard < CLICKS_AGAIN => Showing::Unheard(i),
        _ => Showing::Fresh(m.picked.clone()),
    }
}

/// Answers that give the party over to whoever holds it up.
const SURRENDERS: &[&str] = &["to prison", "return to your cell", "give in", "acquiesce", "surrender"];

/// Whether a talk has gone wrong beyond mending: every answer left gives the party over to guards, buys them off or
/// strikes at them, and no objective wishes for any of them.
fn dead_end(offered: &[Answer], prefer: &[&str]) -> bool {
    let lower: Vec<String> = offered.iter().map(|a| a.text.to_lowercase()).collect();
    let surrender = |t: &String| SURRENDERS.iter().any(|w| t.contains(w));
    lower.iter().any(surrender) && lower.iter().all(|t| surrender(t) || blow(t) || priced(t) || t.contains("attack]")) && !prefer.iter().any(|p| lower.iter().any(|t| t.contains(&p.to_lowercase())))
}

/// Whether an answer is a blow and nothing else, "Attack." or "Attack the drider.".
fn blow(text: &str) -> bool {
    text.split_once(". ").map_or(text, |(_, said)| said).starts_with("attack")
}

/// The answer to give where the same answers have come up again and again: a conversation that comes back to where it
/// was after an answer would be given that answer for ever. A way out where one is offered, else the first not yet
/// picked; None where the pick may stand (not yet repeated, or wished for and not repeated too often).
fn not_again(offered: &[Answer], picked: &[usize], pick: usize, wished: bool) -> Option<usize> {
    let times = picked.iter().filter(|i| **i == pick).count();
    if times == 0 || (wished && times < WISHED_AGAIN) || way_out(offered) == Some(pick) {
        return None;
    }
    way_out(offered).or_else(|| (0..offered.len()).find(|i| !picked.contains(i) && !NEVER.iter().any(|n| offered[*i].text.to_lowercase().contains(n))))
}

/// The answers that part a companion from the party: never picked, save where an objective prefers one of them.
pub const PARTING: &[&str] = &["journey separately", "part ways", "go alone", "leave the party", "rather than on the road", "remain in the camp", "travel together again"];

/// Which answer to pick (an index into `offered`), given the walkthrough's wishes (texts to prefer, texts to avoid).
pub fn choose(offered: &[Answer], prefer: &[&str], avoid: &[&str]) -> Option<usize> {
    if offered.is_empty() {
        return None;
    }
    let lower: Vec<String> = offered.iter().map(|a| a.text.to_lowercase()).collect();
    let never = |t: &String| NEVER.iter().any(|n| t.contains(n));
    for p in prefer {
        let p = p.to_lowercase();
        // (A parting answer is picked only where an objective asks for it: a companion who cannot cross a gap goes on alone.)
        let parting = PARTING.contains(&p.as_str());
        if let Some(i) = lower.iter().position(|t| t.contains(&p) && (parting || !never(t))) {
            return Some(i);
        }
    }
    // (An answer that is a blow and nothing else is one no objective picks without wishing for it: left to itself the
    // bot once struck at Withers in its own camp.)
    // (An answer that costs gold, "Perhaps some gold would make up for it? (790)": the camp's supplies are bought with that
    // gold, and a bribe at Moonrise's gate once took all the party had.)
    let avoided = |t: &String| never(t) || blow(t) || priced(t) || avoid.iter().any(|a| t.contains(&a.to_lowercase())) || t.ends_with("(end conversation)");
    // A stand-off (an answer offered would start a fight): talked down, by whichever answer does that best.
    if lower.iter().any(|t| THREATS.iter().any(|w| t.contains(w))) {
        if let Some(i) = CALMING.iter().find_map(|c| lower.iter().position(|t| t.contains(c) && !avoided(t))) {
            return Some(i);
        }
    }
    // (A civil answer; else the way out; only with neither one that picks a quarrel.)
    let provoking = |t: &String| PROVOKING.iter().any(|w| t.contains(w));
    lower.iter().position(|t| !avoided(t) && !provoking(t)).or_else(|| way_out(offered)).or_else(|| lower.iter().position(|t| !avoided(t))).or_else(|| lower.iter().position(|t| !never(t))).or(Some(0))
}

/// A skill check's dice (the `ActiveRoll` widget): the die is clicked to roll it, then the result's Continue pressed.
/// None when no roll is shown.
pub fn roll(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    let Some(w) = screen.widget("ActiveRoll") else { return Ok(None) };
    if let Some(menu) = player.story.menu.as_mut() {
        menu.left();
    }
    if let Some(b) = w.walk().into_iter().find(|n| n.is_button() && n.texts().contains(&"Continue")) {
        let id = b.id;
        log_info!(LOG, "the roll is done: continuing");
        player.story.rolls = 0;
        player.story.rolling = None;
        player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
        return Ok(Some(Step::Acted("continued after a roll".into())));
    }
    let die = w.named("d20").or_else(|| w.named("DiceImg")).and_then(|d| d.centre());
    let Some([x, y]) = die else { return Ok(Some(Step::Waited("the dice are not shown yet".into()))) };
    if player.story.last_skip.is_some_and(|t| t.elapsed() < Duration::from_millis(1800)) {
        return Ok(Some(Step::Waited("the dice are rolling".into())));
    }
    player.story.last_skip = Some(Instant::now());
    let check = w.texts().into_iter().take(3).collect::<Vec<_>>().join(" / ");
    if let Some(step) = bonus(player, w, &check)? {
        return Ok(Some(step));
    }
    // Dice that do not roll for the clicking are another's to roll: the game shows a check to whoever of the party
    // is selected, and only the one who speaks rolls it. The host is selected again (it is the one the bot talks
    // with), as a player clicks its portrait.
    player.story.rolls = if player.story.rolling.as_deref() == Some(check.as_str()) { player.story.rolls + 1 } else { 1 };
    player.story.rolling = Some(check.clone());
    if player.story.rolls > ROLL_TRIES {
        if let Some(host) = player.story.host().map(str::to_string) {
            if !player.bridge.controlled(&host)? {
                log_info!(LOG, "the dice do not roll: taking the host back under control for its check");
                player.bridge.control(&host)?;
                player.story.rolls = 0;
                return Ok(Some(Step::Acted("selected the host for its check".into())));
            }
        }
    }
    // (Nor do they roll for a click that lands elsewhere: with the game drawn smaller than the screen it fills, a
    // lower step of the graphics ladder, the game reads the mouse in the screen's measure, not its own. The
    // click is tried in each measure the ladder has, and the one that rolled is kept.)
    if player.story.rolls > SCALE_AFTER {
        player.story.click_scale = (player.story.click_scale + 1) % CLICK_SCALES.len();
        player.story.rolls = 1;
    }
    let scale = CLICK_SCALES[player.story.click_scale % CLICK_SCALES.len()];
    log_info!(LOG, "rolling the dice: {check}");
    let offered: Vec<String> = w.walk().into_iter().filter(|n| n.is_button()).map(|n| format!("{}{:?}", n.name, n.texts())).collect();
    log_debug!(LOG, "the roll's screen: {:?}; its buttons: {offered:?}", w.texts());
    let (x, y) = ((x * scale).round() as i64, (y * scale).round() as i64);
    // (The pointer rests on the die before the click: clicked at once, as it came, the die did not roll, five and six
    // times over, with the party standing before the dice.)
    // (And clicked once more a moment after: a click on dice that roll ends their show at once, as a player's does. The user,
    // 2026-12-14: "roll dice, disarm trap pick locks dont pause in between".)
    player.bridge.input(&json!([{ "move": [x - 8, y - 8] }, { "wait": HOVER }, { "move": [x, y] }, { "wait": HOVER }, { "click": [x, y] }, { "wait": SHOW_SKIP }, { "click": [x, y] }]))?;
    Ok(Some(Step::Acted("rolled the dice".into())))
}

/// A bonus offered on a roll that costs the party nothing: the cleric's guidance.
const FREE_BONUS: &str = "Guidance";
/// The most steps that go into adding a bonus to one roll (the list opened, the bonus clicked, the list closed).
const BONUS_STEPS: u8 = 4;

/// Adds [`FREE_BONUS`] to the roll where the screen offers it, as a player does before rolling: the "Add Bonus" list is
/// opened, the bonus clicked by the mouse (its list's own selection adds nothing) and the list closed. The step, or
/// None once there is nothing more to add.
fn bonus(player: &mut Player, w: &Node, check: &str) -> Result<Option<Step>, BridgeError> {
    let steps = match &player.story.boost {
        Some((of, steps)) if of == check => *steps,
        _ => 0,
    };
    let has = |node: &Node| node.walk().iter().any(|n| n.text.as_deref() == Some(FREE_BONUS));
    let added = w.named("selectedboostmodlist").is_some_and(has);
    let close = w.walk().into_iter().find(|n| n.name == "CloseBoostListButton");
    let (step, click) = if let Some(close) = close {
        let offered = w.all_named("boostmodlist").into_iter().find(|l| has(l)).and_then(|l| l.centre());
        match offered.filter(|_| !added && steps < BONUS_STEPS - 1) {
            Some(at) => ("added a bonus to the roll", Err(at)),
            None => ("closed the bonus list", Ok(close.id)),
        }
    } else if !added && steps == 0 {
        match w.walk().into_iter().find(|n| n.name == "AddBonusButton" && n.is_button() && n.enabled != Some(false)) {
            Some(add) => ("opened the roll's bonuses", Ok(add.id)),
            None => return Ok(None),
        }
    } else {
        return Ok(None);
    };
    player.story.boost = Some((check.to_string(), steps.saturating_add(1).min(BONUS_STEPS)));
    match click {
        Ok(id) => {
            player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
        }
        Err([x, y]) => {
            let scale = CLICK_SCALES[player.story.click_scale % CLICK_SCALES.len()];
            let (x, y) = ((x * scale).round() as i64, (y * scale).round() as i64);
            log_info!(LOG, "{check}: {FREE_BONUS} is added to the roll");
            player.bridge.input(&json!([{ "move": [x - 8, y - 8] }, { "wait": HOVER }, { "move": [x, y] }, { "wait": HOVER }, { "click": [x, y] }]))?;
        }
    }
    Ok(Some(Step::Acted(step.into())))
}

/// How soon after a conversation was left, left again, it counts as turning the party back.
const TURNED_WITHIN: Duration = Duration::from_secs(180);
/// How many times in a row a conversation is left before the spot is kept clear of.
const TURNS: u32 = 2;

/// Notes that a conversation was left: the same one left again and again (a guard who lets nobody by, stopping the
/// party each time it comes) turns every walk back from that spot for a while.
fn turned_away(player: &mut Player) -> Result<(), BridgeError> {
    // (The newest conversation that is no banter: those the events tell of may linger.)
    let Some(talk) = player.state.dialogs.values().rev().find(|d| !idle_chat(d)).cloned() else { return Ok(()) };
    log_debug!(LOG, "left {talk}");
    let times = match &player.story.left {
        Some((last, times, at)) if *last == talk && at.elapsed() < TURNED_WITHIN => times + 1,
        _ => 1,
    };
    player.story.left = Some((talk.clone(), times, Instant::now()));
    if times < TURNS {
        return Ok(());
    }
    // (Every spot it is stopped from is kept clear of: the guard's watch is wider than one of them.)
    let Some(host) = player.story.host().map(str::to_string) else { return Ok(()) };
    if let Some(at) = player.bridge.position(&host)?.filter(|at| !player.story.turned.iter().any(|(t, _)| flat_distance(*t, *at) < 2.0)) {
        log_info!(LOG, "{talk} turns the party back again and again: that spot is kept clear of for a while");
        player.story.turned.push((at, Instant::now()));
    }
    // (Stopped yet again: the party is hemmed in, and goes off by a waypoint.)
    if times >= 2 * TURNS && super::story::waypoint::start(player, &format!("{talk} turns the party back")) {
        player.story.left = None;
    }
    Ok(())
}

/// What the game's own measure of the screen is multiplied by to give the screen's, on each step of the graphics
/// ladder (`host::settings`: 2560 wide drawn 2560, 1920, 1680 or 1280 wide).
const CLICK_SCALES: [f64; 4] = [1.0, 2560.0 / 1920.0, 2560.0 / 1680.0, 2.0];
/// How many frames the pointer rests on the die before it is clicked.
const HOVER: u32 = 12;
/// How many frames after the click that rolls the dice the click that ends their show comes.
const SHOW_SKIP: u32 = 18;
/// How often the dice are clicked in vain before the click is tried in another measure of the screen.
const SCALE_AFTER: u32 = 4;
/// How often the dice are clicked before the bot looks at who is selected.
const ROLL_TRIES: u32 = 2;
/// How long a conversation may show one line and no answers before it is taken to be stuck (one stood on an empty line
/// for minutes, deaf to every key: a save was the way out).
const STUCK_LINE: Duration = Duration::from_secs(45);
/// How long a line may be out of sight and still be the same showing of it: the same words seen again after longer are
/// another talk's (the squirrel's one line, talk after talk, passed for a frozen conversation and had a save loaded
/// every other minute).
const SAME_SHOWING: Duration = Duration::from_secs(3);

/// A line a conversation shows without answers.
#[derive(Debug, Clone)]
pub struct Line {
    /// its words
    words: String,
    /// since when it has been shown
    since: Instant,
    /// when it was last seen
    seen: Instant,
}

/// How long `words` have been on show, `known` being the line seen last and `now` the time: what is to be remembered,
/// and for how long.
fn shown(known: Option<Line>, words: String, now: Instant) -> (Line, Duration) {
    let since = known.filter(|k| k.words == words && now.duration_since(k.seen) <= SAME_SHOWING).map_or(now, |k| k.since);
    (Line { words, since, seen: now }, now.duration_since(since))
}

/// How often a playing line is skipped (Space).
const SKIP_EVERY: Duration = Duration::from_millis(600);

/// Answers the dialog on screen, or skips the line playing (Space).
pub fn step(player: &mut Player, screen: &Screen) -> Result<Step, BridgeError> {
    let offered = answers(screen);
    if offered.is_empty() {
        if let Some(menu) = player.story.menu.as_mut() {
            menu.left();
        }
        let line = screen.widget("Dialogue").and_then(|w| w.named("TextBodyContainer")).and_then(|n| n.first_text()).unwrap_or_default().to_string();
        let (kept, lasted) = shown(player.story.line.take(), line, Instant::now());
        if lasted >= STUCK_LINE && !player.reload {
            log_info!(LOG, "the conversation has shown the same line for {} s and takes no key: loading the last save", lasted.as_secs());
            // (What stood on the screen is told: an answer the bot does not know the look of reads as none.)
            if let Some(w) = screen.widget("Dialogue") {
                let buttons: Vec<String> = w.walk().into_iter().filter(|n| n.is_button()).map(|n| format!("{}{:?}", n.name, n.texts())).collect();
                log_info!(LOG, "the frozen conversation showed {:?}; its buttons: {buttons:?}", w.texts());
            }
            player.story.talkers.never_again();
            player.story.give_up_the_talk();
            player.reload = true;
            return Ok(Step::Acted("a stuck conversation is taken back".into()));
        }
        player.story.line = Some(kept);
        let skippable = screen.widget("Dialogue").is_some_and(|w| w.named("SkipDialoguePrompt").is_some());
        if skippable && player.story.last_skip.is_none_or(|t| t.elapsed() >= SKIP_EVERY) {
            player.story.last_skip = Some(Instant::now());
            player.bridge.input(&json!([{ "key": "space" }]))?;
            return Ok(Step::Acted("skipped a dialog line".into()));
        }
        return Ok(Step::Waited("a dialog line is playing".into()));
    }
    player.story.line = None;
    if offered.iter().all(|a| SPLITS.iter().any(|w| a.text.to_lowercase().contains(w))) {
        // Every answer left sets the party's own against each other (a roll failed): none is given. The last save
        // is loaded and the moment played again, as a player takes it back.
        if !player.reload {
            log_info!(LOG, "every answer offered turns the party on itself ({:?}): none is given, a save is loaded", offered.iter().map(|a| a.text.as_str()).collect::<Vec<_>>());
            player.reload = true;
        }
        return Ok(Step::Acted("a quarrel among the party is taken back".into()));
    }
    let chatting = player.state.dialogs.values().any(|d| idle_chat(d));
    super::story::recall(player)?;
    let (mut prefer, mut avoid) = player.story.dialog_wishes(&player.state);
    for (_, wished, never) in SCENES.iter().filter(|(mark, _, _)| player.state.dialogs.values().any(|d| d.contains(mark))) {
        prefer.splice(0..0, wished.iter().copied());
        avoid.extend_from_slice(never);
    }
    if player.state.dialogs.values().any(|d| d.contains(ARREST_TALK)) {
        prefer.splice(0..0, BACK_OFF.iter().copied());
        avoid.extend_from_slice(PRESS_ON);
    }
    prefer.extend(KINDNESS);
    prefer.extend(BLOOD);
    prefer.extend(PROMISES);
    prefer.extend(CAMP_INVITES);
    prefer.extend(NEWS);
    let texts: Vec<String> = offered.iter().map(|a| a.text.clone()).collect();
    let now = Instant::now();
    let picked = match showing(player.story.menu.as_ref(), &texts, now) {
        Showing::Leaving => {
            if let Some(menu) = player.story.menu.as_mut() {
                menu.seen = now;
            }
            return Ok(Step::Waited("the answer is being taken".into()));
        }
        Showing::Unheard(i) => {
            if let (Some(menu), Some(answer)) = (player.story.menu.as_mut(), offered.get(i)) {
                menu.at = now;
                menu.seen = now;
                menu.unheard += 1;
                log_info!(LOG, "the answer {:?} was not taken: clicked again", answer.text);
                player.bridge.ui_act(&json!({ "click": { "id": answer.id } }))?;
                return Ok(Step::Acted(format!("answered {:?} again", answer.text)));
            }
            Vec::new()
        }
        Showing::Fresh(picked) => picked,
    };
    if let Some(step) = talk_gone_wrong(player, &offered, &prefer)? {
        return Ok(step);
    }
    // A conversation the walkthrough wants nothing from (an idle chat, a stranger's door on the way) is left when it
    // can be: the first answer may open a door on a fight the party is not ready for.
    // An answer the walkthrough wishes for comes first, even in an idle chat (a companion left in camp asked along).
    let wished = choose(&offered, &prefer, &avoid).filter(|&i| prefer.iter().any(|p| offered[i].text.to_lowercase().contains(&p.to_lowercase())));
    // (Held up by guards a second time, the bribe is paid.)
    let bribe = dead_end(&offered, &prefer).then(|| offered.iter().position(|a| priced(&a.text))).flatten();
    let pick = wished.or(bribe).or_else(|| if chatting || !player.story.in_talks() { way_out(&offered) } else { None });
    let Some(mut i) = pick.or_else(|| choose(&offered, &prefer, &avoid)) else { return Ok(Step::Waited("no answer to pick".into())) };
    let mut picked = picked;
    if let Some(other) = not_again(&offered, &picked, i, wished == Some(i)) {
        i = other;
    }
    picked.push(i);
    player.story.menu = Some(Menu { texts, picked, at: now, seen: now, gone: false, unheard: 0 });
    let pick = &offered[i];
    log_info!(LOG, "answering: {:?} (of {:?})", pick.text, offered.iter().map(|a| a.text.as_str()).collect::<Vec<_>>());
    if way_out(&offered) == Some(i) {
        turned_away(player)?;
    }
    player.bridge.ui_act(&json!({ "click": { "id": pick.id } }))?;
    log_debug!(LOG, "clicked answer {}", pick.id);
    Ok(Step::Acted(format!("answered {:?}", pick.text)))
}

/// A talk gone wrong beyond mending (see [`dead_end`]) is taken back the first time, as a player loads the save before
/// it: the one met is not asked to talk again and the spot is kept clear of. The step, or None when the talk goes on.
fn talk_gone_wrong(player: &mut Player, offered: &[Answer], prefer: &[&str]) -> Result<Option<Step>, BridgeError> {
    if !dead_end(offered, prefer) || player.reload {
        return Ok(None);
    }
    let talk = player.state.dialogs.values().rev().find(|d| !idle_chat(d)).cloned().unwrap_or_default();
    if !player.story.dead_ends.insert(talk.clone()) {
        return Ok(None);
    }
    log_info!(LOG, "{talk}: nothing left but {:?}: taken back, the last save is loaded", offered.iter().map(|a| a.text.as_str()).collect::<Vec<_>>());
    player.story.talkers.never_again();
    if let Some(host) = player.story.host().map(str::to_string) {
        if let Some(at) = player.bridge.position(&host)? {
            player.story.turned.push((at, Instant::now()));
        }
    }
    player.reload = true;
    Ok(Some(Step::Acted("a talk gone wrong is taken back".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_words_in_another_talk_are_not_one_frozen_line() {
        let start = Instant::now();
        let at = |secs: u64| start + Duration::from_secs(secs);
        let (line, lasted) = shown(None, "Chitter".into(), at(0));
        assert_eq!(lasted, Duration::ZERO);
        let (line, lasted) = shown(Some(line), "Chitter".into(), at(2));
        assert_eq!(lasted, Duration::from_secs(2), "still on show");
        let (line, lasted) = shown(Some(line), "Chitter".into(), at(12));
        assert_eq!(lasted, Duration::ZERO, "gone for ten seconds: another talk");
        assert_eq!(shown(Some(line), "Squeak".into(), at(13)).1, Duration::ZERO);
    }

    /// Answers with these texts.
    fn offered(texts: &[&str]) -> Vec<Answer> {
        texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: t.to_string() }).collect()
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
        let out = step(4);
        let parting = offered(&["1. You're on your own from here.", "2. Go to my camp. You'll be safe there."]);
        assert_eq!(choose(&parting, out.prefer, out.avoid), Some(1));
        let order: Vec<usize> = (0..5).map(|at| crate::play::story::walkthrough::MAIN_LINE.iter().position(|o| o.name == step(at).name).expect("listed")).collect();
        let pool = crate::play::story::walkthrough::MAIN_LINE.iter().position(|o| o.name == "go down into the Gauntlet of Shar").expect("listed");
        assert!(order.windows(2).all(|w| w[0] < w[1]) && order[4] < pool, "in order, and before the way to the Nightsong");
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
    fn answers_still_on_their_way_off_the_screen_are_not_answered_again() {
        let texts: Vec<String> = vec!["1. A".into(), "2. B".into()];
        let start = Instant::now();
        let at = |secs: u64| start + Duration::from_secs(secs);
        let mut menu = Menu { texts: texts.clone(), picked: vec![1], at: at(0), seen: at(0), gone: false, unheard: 0 };
        assert_eq!(showing(Some(&menu), &texts, at(1)), Showing::Leaving, "the click is being taken");
        assert_eq!(showing(Some(&menu), &["3. C".to_string()], at(1)), Showing::Fresh(Vec::new()), "other answers");
        menu.seen = at(3);
        assert_eq!(showing(Some(&menu), &texts, at(4)), Showing::Unheard(1), "still there: the same is clicked again");
        menu.unheard = CLICKS_AGAIN;
        assert_eq!(showing(Some(&menu), &texts, at(4)), Showing::Fresh(vec![1]), "but not for ever");
        menu.left();
        assert_eq!(showing(Some(&menu), &texts, at(1)), Showing::Fresh(vec![1]), "gone and back: they have come round again");
        assert_eq!(showing(Some(&menu), &texts, at(100)), Showing::Fresh(Vec::new()), "long ago");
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
}
