//! Dialogs: lines play by themselves; when answers are offered, the bot picks one.
//!
//! The answers are buttons in the `Dialogue` widget. While the walkthrough wants something from a conversation (its
//! objective prefers some answers), the bot prefers, in order: the wished answer, then the first answer offered (the
//! game lists the plain way forward first), and it never picks an answer marked as ending the conversation early while
//! another is offered. A conversation the walkthrough wants nothing from is left when a way out is offered.

use std::time::{Duration, Instant};

use serde_json::json;

use super::{Player, Step};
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
    "journey separately",
    "part ways",
    "without you",
    "go alone",
    "leave the party",
    "wait for me in camp",
    "remain in the camp",
    "stay in camp",
    "rather than on the road",
    "travel together again later",
    "change my class",
    "hireling",
    "[attack]",
    "you should leave",
    "get lost",
];
/// Words of answers that start a fight: where one is offered, the conversation is a stand-off.
const THREATS: &[&str] = &["attack", "kill", "draw your weapon", "strike first"];
/// Answers that talk a stand-off down, best first.
const CALMING: &[&str] = &["[persuasion]", "no threat", "[deception]", "[insight]"];

/// The ways out of a conversation that needs nothing from the bot, best first.
const WAYS_OUT: &[&str] = &[
    "leave.",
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

/// The answer that leaves a conversation, if one is offered.
pub fn way_out(offered: &[Answer]) -> Option<usize> {
    let lower: Vec<String> = offered.iter().map(|a| a.text.to_lowercase()).collect();
    WAYS_OUT.iter().find_map(|w| lower.iter().position(|t| t.contains(w)))
}

/// Which answer to pick (an index into `offered`), given the walkthrough's wishes (texts to prefer, texts to avoid).
pub fn choose(offered: &[Answer], prefer: &[&str], avoid: &[&str]) -> Option<usize> {
    if offered.is_empty() {
        return None;
    }
    let lower: Vec<String> = offered.iter().map(|a| a.text.to_lowercase()).collect();
    let never = |t: &String| NEVER.iter().any(|n| t.contains(n));
    for p in prefer {
        let p = p.to_lowercase();
        if let Some(i) = lower.iter().position(|t| t.contains(&p) && !never(t)) {
            return Some(i);
        }
    }
    let avoided = |t: &String| never(t) || avoid.iter().any(|a| t.contains(&a.to_lowercase())) || t.ends_with("(end conversation)");
    // A stand-off (an answer offered would start a fight): talked down, by whichever answer does that best.
    if lower.iter().any(|t| THREATS.iter().any(|w| t.contains(w))) {
        if let Some(i) = CALMING.iter().find_map(|c| lower.iter().position(|t| t.contains(c) && !avoided(t))) {
            return Some(i);
        }
    }
    lower.iter().position(|t| !avoided(t)).or_else(|| lower.iter().position(|t| !never(t))).or(Some(0))
}

/// A skill check's dice (the `ActiveRoll` widget): the die is clicked to roll it, then the result's Continue pressed.
/// None when no roll is shown.
pub fn roll(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    let Some(w) = screen.widget("ActiveRoll") else { return Ok(None) };
    if let Some(b) = w.walk().into_iter().find(|n| n.is_button() && n.texts().contains(&"Continue")) {
        let id = b.id;
        log_info!(LOG, "the roll is done: continuing");
        player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
        return Ok(Some(Step::Acted("continued after a roll".into())));
    }
    let die = w.named("d20").or_else(|| w.named("DiceImg")).and_then(|d| d.centre());
    let Some([x, y]) = die else { return Ok(Some(Step::Waited("the dice are not shown yet".into()))) };
    if player.story.last_skip.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
        return Ok(Some(Step::Waited("the dice are rolling".into())));
    }
    player.story.last_skip = Some(Instant::now());
    let check = w.texts().into_iter().take(3).collect::<Vec<_>>().join(" / ");
    // Dice that do not roll for the clicking are another's to roll: the game shows a check to whoever of the party
    // is selected, and only the one who speaks rolls it. The host is selected again (it is the one the bot talks
    // with), as a player clicks its portrait.
    player.story.rolls = if player.story.rolling.as_deref() == Some(check.as_str()) { player.story.rolls + 1 } else { 1 };
    player.story.rolling = Some(check.clone());
    if player.story.rolls > ROLL_TRIES {
        if let Some(host) = player.story.host().map(str::to_string) {
            if player.bridge.host_character()?.is_some_and(|c| !crate::bridge::osi::same(&c, &host)) {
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
    if player.story.rolls > ROLL_TRIES {
        player.story.click_scale = (player.story.click_scale + 1) % CLICK_SCALES.len();
        player.story.rolls = 1;
    }
    let scale = CLICK_SCALES[player.story.click_scale];
    log_info!(LOG, "rolling the dice: {check}");
    let offered: Vec<String> = w.walk().into_iter().filter(|n| n.is_button()).map(|n| format!("{}{:?}", n.name, n.texts())).collect();
    log_debug!(LOG, "the roll's screen: {:?}; its buttons: {offered:?}", w.texts());
    let (x, y) = ((x * scale).round() as i64, (y * scale).round() as i64);
    player.bridge.input(&json!([{ "move": [x - 8, y - 8] }, { "wait": 4 }, { "click": [x, y] }]))?;
    Ok(Some(Step::Acted("rolled the dice".into())))
}

/// What the game's own measure of the screen is multiplied by to give the screen's, on each step of the graphics
/// ladder (`host::settings`: 2560 wide drawn 2560, 1920, 1680 or 1280 wide).
const CLICK_SCALES: [f64; 4] = [1.0, 2560.0 / 1920.0, 2560.0 / 1680.0, 2.0];
/// How often the dice are clicked before the bot looks at who is selected.
const ROLL_TRIES: u32 = 2;
/// How often a playing line is skipped (Space).
const SKIP_EVERY: Duration = Duration::from_millis(1200);

/// Answers the dialog on screen, or skips the line playing (Space).
pub fn step(player: &mut Player, screen: &Screen) -> Result<Step, BridgeError> {
    let offered = answers(screen);
    if offered.is_empty() {
        let skippable = screen.widget("Dialogue").is_some_and(|w| w.named("SkipDialoguePrompt").is_some());
        if skippable && player.story.last_skip.is_none_or(|t| t.elapsed() >= SKIP_EVERY) {
            player.story.last_skip = Some(Instant::now());
            player.bridge.input(&json!([{ "key": "space" }]))?;
            return Ok(Step::Acted("skipped a dialog line".into()));
        }
        return Ok(Step::Waited("a dialog line is playing".into()));
    }
    let chatting = player.state.dialogs.values().any(|d| idle_chat(d));
    let (prefer, avoid) = player.story.dialog_wishes(&player.state);
    // A conversation the walkthrough wants nothing from (an idle chat, a stranger's door on the way) is left when it
    // can be: the first answer may open a door on a fight the party is not ready for.
    // An answer the walkthrough wishes for comes first, even in an idle chat (a companion left in camp asked along).
    let wished = choose(&offered, &prefer, &avoid).filter(|&i| prefer.iter().any(|p| offered[i].text.to_lowercase().contains(&p.to_lowercase())));
    let pick = wished.or_else(|| if chatting || !player.story.in_talks() { way_out(&offered) } else { None });
    let Some(i) = pick.or_else(|| choose(&offered, &prefer, &avoid)) else { return Ok(Step::Waited("no answer to pick".into())) };
    let pick = &offered[i];
    if player.story.last_answer.as_ref().is_some_and(|(id, t)| *id == pick.id && t.elapsed() < Duration::from_secs(2)) {
        return Ok(Step::Waited("the answer is being taken".into()));
    }
    log_info!(LOG, "answering: {:?} (of {:?})", pick.text, offered.iter().map(|a| a.text.as_str()).collect::<Vec<_>>());
    player.story.last_answer = Some((pick.id, Instant::now()));
    player.bridge.ui_act(&json!({ "click": { "id": pick.id } }))?;
    log_debug!(LOG, "clicked answer {}", pick.id);
    Ok(Step::Acted(format!("answered {:?}", pick.text)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers with these texts.
    fn offered(texts: &[&str]) -> Vec<Answer> {
        texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: t.to_string() }).collect()
    }

    #[test]
    fn idle_chats_are_left_and_companions_never_sent_away() {
        assert!(idle_chat("ShadowHeart_InParty_95ca3833-09d0-5772-b16a-c7a5e9208fe5"));
        assert!(!idle_chat("ShadowHeart_Recruitment_f553d51e-18ed-659b-e418-56fdca0d0a0a"));
        let a = offered(&["1. We should get to know each other a little more.", "2. We should journey separately for now.", "3. Leave."]);
        assert_eq!(way_out(&a), Some(2));
        assert_eq!(choose(&a[..2], &[], &[]), Some(0));
        assert_eq!(choose(&offered(&["1. We should journey separately for now.", "2. Tell me more."]), &[], &[]), Some(1));
        assert_eq!(way_out(&offered(&["1. I won't let you hurt this woman.", "2. I'm not getting involved.", "3. Tell the truth."])), Some(1));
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
