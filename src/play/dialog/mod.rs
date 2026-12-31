//! Dialogs: lines play by themselves; when answers are offered, the bot picks one.
//!
//! The answers are buttons in the `Dialogue` widget. While the walkthrough wants something from a conversation (its
//! objective prefers some answers), the bot prefers, in order: the wished answer, then the first answer offered (the
//! game lists the plain way forward first), and it never picks an answer marked as ending the conversation early while
//! another is offered. A conversation the walkthrough wants nothing from is left when a way out is offered.

mod allies;
mod answers;
pub(crate) mod checks;
pub(crate) mod fate;
mod finale;
mod scenes;
mod urge;
mod urge_only;
mod worth;

use std::time::{Duration, Instant};

use serde_json::json;

use super::{Player, Step};
use crate::bridge::osi::flat_distance;
use crate::bridge::ui::{Node, Screen};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::story::walkthrough::Goal;
use crate::{log_debug, log_info, log_warning};
pub(in crate::play) use answers::idle_chat;
pub use answers::{choose, PARTING, STAYS};
use answers::{dead_end, not_again, opened, priced, way_out, ARREST_TALK, BACK_OFF, BLOOD, CAMP_INVITES, KINDNESS, NEWS, PRESS_ON, PROMISES, SPLITS, SURRENDERS};
use scenes::SCENES;
use worth::{company, leads, pleasing};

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

/// How long the answers given to a set of answers offered are remembered.
const SAME_MENU: Duration = Duration::from_secs(60);
/// How long the answers are given to leave the screen after one is picked before the click is taken to have gone unheard.
const TAKES: Duration = Duration::from_millis(1200);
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
    pub(crate) seen: Instant,
    /// whether they have left the screen since that click
    gone: bool,
    /// how many times the last click went unheard
    unheard: u32,
    /// the other answers offered of late: what they said, those picked of them, and when
    earlier: Vec<(Vec<String>, Vec<usize>, Instant)>,
}

/// How often the same answers come up in a talk an objective begins, the one it wishes for given and the talk left, before the objective is given up.
const WORN_OUT: usize = 4;

/// How many sets of answers offered before the last are remembered.
const EARLIER: usize = 8;

impl Menu {
    /// The answers `texts`, of which those `picked` were picked, the last of them `now`, after `before`.
    fn answered(texts: Vec<String>, picked: Vec<usize>, now: Instant, before: Option<Menu>) -> Menu {
        // (Two sets of answers that lead to one another, "remain in the camp" and "never mind", were answered in turn for a minute and
        // a half, each taken for new as the other came up between, 2026-12-16.)
        let mut earlier = before.map_or_else(Vec::new, |b| b.earlier.into_iter().chain([(b.texts, b.picked, b.at)]).collect::<Vec<_>>());
        earlier.retain(|(said, _, at)| *said != texts && now.duration_since(*at) < SAME_MENU);
        earlier.drain(..earlier.len().saturating_sub(EARLIER));
        Menu { texts, picked, at: now, seen: now, gone: false, unheard: 0, earlier }
    }

    /// What the answers offered of late said, the last and those before them.
    fn offered_before(&self) -> Vec<&str> {
        self.texts.iter().chain(self.earlier.iter().flat_map(|(texts, ..)| texts)).map(String::as_str).collect()
    }

    /// When the answers `texts` were last given one of, if they were of late.
    fn given(&self, texts: &[String]) -> Option<Instant> {
        if self.texts == texts {
            return Some(self.at);
        }
        self.earlier.iter().find(|(said, ..)| said == texts).map(|(_, _, at)| *at)
    }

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
    let Some(m) = menu else { return Showing::Fresh(Vec::new()) };
    if m.texts != texts {
        return Showing::Fresh(m.earlier.iter().find(|(said, _, at)| said == texts && now.duration_since(*at) < SAME_MENU).map(|(_, picked, _)| picked.clone()).unwrap_or_default());
    }
    if now.duration_since(m.at) >= SAME_MENU {
        return Showing::Fresh(Vec::new());
    }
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

/// A skill check's dice (the `ActiveRoll` widget): the die is clicked to roll it, then the result's Continue pressed.
/// None when no roll is shown.
pub fn roll(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    let Some(w) = screen.widget("ActiveRoll") else { return Ok(None) };
    if let Some(menu) = player.story.menu.as_mut() {
        menu.left();
    }
    if let Some(b) = w.walk().into_iter().find(|n| n.is_button() && n.texts().contains(&"Continue")) {
        let id = b.id;
        // (Not while a click on the die is still to come: the dice gone from under it, it lands on the ground, and the host walks there. It
        // was sent onto the mine it was disarming, and off the hatch whose lock it was picking, in one roll of five, 2026-12-16.)
        if player.bridge.inputs_waiting()? {
            return Ok(Some(Step::Waited("the last click on the dice is to land first".into())));
        }
        if let Some(again) = again(player, w)? {
            return Ok(Some(again));
        }
        log_info!(LOG, "the roll is done: continuing");
        player.story.dice = None;
        player.story.rolls = 0;
        player.story.rolling = None;
        player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
        return Ok(Some(Step::Acted("continued after a roll".into())));
    }
    let die = w.named("d20").or_else(|| w.named("DiceImg")).and_then(|d| d.centre());
    let Some([x, y]) = die else { return Ok(Some(Step::Waited("the dice are not shown yet".into()))) };
    if dice_busy(player) || list_awaited(player, w) {
        return Ok(Some(Step::Waited("the dice are rolling".into())));
    }
    let check = w.texts().into_iter().take(3).collect::<Vec<_>>().join(" / ");
    // (What the roll is for is kept: a talk taken back is begun again ready for it, a thing tried again by the best at it.)
    checks::note(player, &w.texts());
    // (The window's measure over the canvas's, as the level-up screens' clicks are given in: told by the game, not guessed from clicks that
    // went unheard. One slow roll, Guidance being cast first, turned the guess round the whole ladder, and the next rolls were clicked wide of
    // the die, 2026-12-21: "dice not rolling".)
    let measured = crate::play::story::levels::canvas_scale(player, screen)?;
    let scale = measured.unwrap_or_else(|| CLICK_SCALES[player.story.click_scale % CLICK_SCALES.len()]);
    if let Some(step) = bonus(player, w, &check, scale)? {
        return Ok(Some(step));
    }
    if player.story.boost.deck(&check).landing(checks::total(&w.texts())) {
        return Ok(Some(Step::Waited("the bonus is to show on the roll first".into())));
    }
    // Dice that do not roll for the clicking are another's to roll: the game shows a check to whoever of the party
    // is selected, and only the one who speaks rolls it. The host is selected again (it is the one the bot talks
    // with), as a player clicks its portrait.
    player.story.rolls = if player.story.rolling.as_deref() == Some(check.as_str()) { player.story.rolls + 1 } else { 1 };
    player.story.rolling = Some(check.clone());
    if player.story.rolls > ROLL_TRIES {
        // (Not away from one of the party who is spoken to: a guard held Jaheira to account, the host was taken back at every second click, her talk sought again a second later, and one roll took
        // 45 s, 2026-12-27.)
        let mut its_own = false;
        for member in crate::play::party::party(player)? {
            if player.bridge.controlled(&member)? {
                its_own = player.bridge.speaks_in(&member)?.is_some_and(|instance| player.state.dialogs.contains_key(&instance));
                break;
            }
        }
        if let Some(host) = player.story.host().map(str::to_string).filter(|_| !its_own) {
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
    if measured.is_none() && player.story.rolls > SCALE_AFTER {
        player.story.click_scale = (player.story.click_scale + 1) % CLICK_SCALES.len();
        player.story.rolls = 1;
    }
    // (A die the pointer does not roll is clicked by its element once in each round of the scales: one roll took fourteen clicks and 25 s at a trap's
    // disarming, 2026-12-19: "now stuck at dice roll".)
    if player.story.rolls == SCALE_AFTER {
        if let Some(die) = w.named("d20").or_else(|| w.named("DiceImg")).filter(|d| d.is_button()) {
            player.bridge.ui_act(&json!({ "click": { "id": die.id } }))?;
            player.story.dice = Some((Instant::now(), DICE_PACE.1));
            return Ok(Some(Step::Acted("clicked the die by its element".into())));
        }
    }
    let scale = if measured.is_some() { scale } else { CLICK_SCALES[player.story.click_scale % CLICK_SCALES.len()] };
    let texts = w.texts();
    let shows = checks::total(&texts).unwrap_or("no bonus");
    match &player.story.boost.deck(&check).before {
        Some((before, at)) => log_info!(LOG, "rolling the dice: {check}: {shows} (it was {before} {:.1} s ago, as the last bonus was added)", at.elapsed().as_secs_f64()),
        None => log_info!(LOG, "rolling the dice: {check}: {shows}"),
    }
    let offered: Vec<String> = w.walk().into_iter().filter(|n| n.is_button()).map(|n| format!("{}{:?}", n.name, n.texts())).collect();
    log_debug!(LOG, "the roll's screen: {:?}; its buttons: {offered:?}", w.texts());
    let (x, y) = ((x * scale).round() as i64, (y * scale).round() as i64);
    // (The pointer rests on the die before the click: clicked at once, as it came, the die did not roll, five and six
    // times over, with the party standing before the dice.)
    // (And clicked once more a moment after: a click on dice that roll ends their show at once, as a player's does. The user,
    // 2026-12-14: "roll dice, disarm trap pick locks dont pause in between".)
    player.bridge.input(&json!([{ "move": [x - 8, y - 8] }, { "wait": HOVER }, { "move": [x, y] }, { "wait": HOVER }, { "click": [x, y] }, { "wait": SHOW_SKIP }, { "click": [x, y] }]))?;
    player.story.dice = Some((Instant::now(), DICE_PACE.1));
    Ok(Some(Step::Acted("rolled the dice".into())))
}

/// How long the dice are left after the roll's window is first seen (the bonuses on offer come up a moment after it), after a click on the
/// die (it rolls, and its show is ended), and after a click that adds a bonus or rolls again. (The dice waited on the conversation's own
/// pace, 1.8 s after the last line skipped and after each of the bonus list's clicks, and a roll with Guidance took a quarter of a
/// minute; Guidance came only for the roll again, after a point of inspiration had gone on the first, 2026-12-18.)
const DICE_PACE: (Duration, Duration, Duration) = (Duration::from_millis(250), Duration::from_millis(1000), Duration::from_millis(250));

/// Whether the dice are to be left a moment yet: the roll's window just come up, or clicked a moment ago.
fn dice_busy(player: &mut Player) -> bool {
    match player.story.dice {
        Some((at, pace)) => at.elapsed() < pace,
        None => {
            player.story.dice = Some((Instant::now(), DICE_PACE.0));
            true
        }
    }
}

/// How long a talk's roll is given for its "Add Bonus" list to come up, from when its window is first seen.
const LIST_BY: Duration = Duration::from_millis(1300);

/// Whether the roll of a talk is to wait for its bonus list yet: it comes up a while after the dice do, later than a lock's. (Thrown a quarter of a second after the window came, the dice of no talk had
/// Guidance or any bonus for a day, 2026-12-26.)
fn list_awaited(player: &Player, w: &Node) -> bool {
    let first = player.story.rolling.is_none() && player.state.in_dialog();
    first && player.story.dice.is_some_and(|(at, _)| at.elapsed() < LIST_BY) && !w.walk().into_iter().any(|n| ["AddBonusButton", "CloseBoostListButton"].contains(&n.name.as_str()))
}

/// The button that rolls failed dice again for a point of inspiration, and the pane that holds it (there after a failure alone, while
/// the party has a point left), where the points are told too.
const AGAIN: (&str, &str) = ("RollAgainButton", "RerollPaneContent");
/// The most points of inspiration the party holds: one earned beyond them is lost.
const FULL: u32 = 4;

/// The number in brackets the last of these `texts` that has one ends with ("Inspiration Points (3)", or "(3)" by itself).
fn points(texts: &[&str]) -> Option<u32> {
    texts.iter().rev().find_map(|t| t.trim_end().strip_suffix(')')?.rsplit('(').next()?.trim().parse().ok())
}

/// Whether a point of inspiration is worth rolling a check again with so many `held`: one of a conversation (`talk`, had but once) as [`checks::worth_again`]
/// tells; a lock's or a trap's only out of a full purse, where the next point earned would be lost.
fn worth_a_point(talk: bool, held: u32, dc: Option<i64>, matters: bool) -> bool {
    held >= FULL || talk && checks::worth_again(held, dc, matters)
}

/// Rolls failed dice again for a point of inspiration where it is worth one (bg3.wiki/wiki/Inspiration: as often as there are points,
/// with the same bonuses): the step, or None where the game offers none, or the check is worth none.
fn again(player: &mut Player, w: &Node) -> Result<Option<Step>, BridgeError> {
    let Some(button) = w.walk().into_iter().find(|n| n.name == AGAIN.0 && n.enabled != Some(false)) else { return Ok(None) };
    // (Told nowhere, one is there at least: the game offers the button to nobody who has none.)
    let held = w.named(AGAIN.1).and_then(|pane| points(&pane.texts())).unwrap_or(1);
    let check = player.story.rolling.clone().unwrap_or_default();
    // (Told by who asked for the roll, not by what the window says: for a moment it shows the bonus and no name of the skill, and the
    // first two points ever spent went on a lock and on a safe, 2026-12-16.)
    let talk = player.state.in_dialog() && !crate::play::story::loot::rolls_under_way(player) && !check.is_empty();
    if finale::keeps_points(player.state.dialogs.values()) {
        log_debug!(LOG, "{check}: failed; the {held} points of inspiration are kept for the docks");
        return Ok(None);
    }
    let (dc, matters) = (player.story.boost.deck(&check).dc, player.story.current().is_some_and(|o| !o.undo.is_empty() || o.rethrown));
    if !worth_a_point(talk, held, dc, matters) {
        log_info!(LOG, "{check}: failed (difficulty {dc:?}); the {held} points of inspiration are kept for a harder check of a conversation");
        return Ok(None);
    }
    if dice_busy(player) {
        return Ok(Some(Step::Waited("the dice are rolling again".into())));
    }
    log_info!(LOG, "{check}: failed: rolled again for a point of inspiration ({held} held)");
    player.story.dice = Some((Instant::now(), DICE_PACE.2));
    player.story.rolls = 0;
    player.bridge.ui_act(&json!({ "click": { "id": button.id } }))?;
    Ok(Some(Step::Acted("rolled again for inspiration".into())))
}

/// The most steps that go into adding bonuses to one roll (the deck opened, a few bonuses clicked, the deck closed).
const BONUS_STEPS: u8 = 8;

/// Adds every bonus the roll's "Add Bonus" deck offers ([`checks::wanted`]: Guidance, Bardic Inspiration, Dark One's Own Luck and the
/// like, on every roll: the user, 2026-12-21, "for dice rolls always add bonus"), as a player does before rolling: the deck opened, each bonus
/// clicked once by the mouse (its list's own selection adds nothing), the deck closed. The step, or None once there is nothing more
/// to add. (Each is clicked once: clicked again half a second later, before the window showed it taken, Guidance was taken off
/// again, and Shadowheart's Deception went without it, 2026-12-18.)
fn bonus(player: &mut Player, w: &Node, check: &str, scale: f64) -> Result<Option<Step>, BridgeError> {
    // (Whether the roll is a hard one is told once, by the bonus it had before any was added: an item is used up only on such a roll.)
    if player.story.boost.deck(check).hard.is_none() {
        let texts = w.texts();
        let deck = player.story.boost.deck(check);
        (deck.hard, deck.dc) = (Some(checks::hard(&texts)), checks::difficulty(&texts));
    }
    let deck = player.story.boost.deck(check).clone();
    if deck.steps >= BONUS_STEPS {
        return Ok(None);
    }
    let close = w.walk().into_iter().find(|n| n.name == "CloseBoostListButton");
    let (step, click) = if let Some(close) = close {
        let kept = checks::advantage_kept(player, checks::Check::read(&w.texts()))?;
        let chosen: Vec<&str> = w.named("selectedboostmodlist").map(Node::texts).unwrap_or_default();
        if deck.unlanded(&chosen) {
            return Ok(Some(Step::Waited("the bonus is to land on the roll first".into())));
        }
        if !deck.clicked.is_empty() {
            log_debug!(LOG, "{check}: of {:?} clicked in the deck it holds {chosen:?}", deck.clicked);
        }
        let mut next = None;
        for (name, at) in checks::offered(w) {
            if deck.clicked.contains(&name) || chosen.contains(&name.as_str()) {
                continue;
            }
            // (A scroll, a potion: used up, so only on a roll that is no safe one, and not where an advantage is held already: it would add nothing.)
            let known = if checks::consumed(&name) { Some(deck.hard == Some(true) && !kept) } else { checks::wanted(&name, kept) };
            match (known, at) {
                (Some(true), Some(at)) => {
                    next = Some((name, at));
                    break;
                }
                (None, _) => log_debug!(LOG, "{check}: the roll offers {name:?}, a bonus the bot does not know: left"),
                _ => {}
            }
        }
        match next {
            Some((name, at)) => {
                log_info!(LOG, "{check}: {name} is added to the roll");
                let deck = player.story.boost.deck(check);
                deck.clicked.push(name);
                deck.before = checks::total(&w.texts()).map(|total| (total.to_string(), Instant::now()));
                ("added a bonus to the roll", Err(at))
            }
            None => ("closed the bonus list", Ok(close.id)),
        }
    } else if !deck.opened {
        match w.walk().into_iter().find(|n| n.name == "AddBonusButton" && n.is_button() && n.enabled != Some(false)) {
            Some(add) => {
                player.story.boost.deck(check).opened = true;
                ("opened the roll's bonuses", Ok(add.id))
            }
            None => return Ok(None),
        }
    } else {
        return Ok(None);
    };
    player.story.boost.deck(check).steps += 1;
    player.story.dice = Some((Instant::now(), DICE_PACE.2));
    match click {
        Ok(id) => {
            player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
        }
        Err([x, y]) => {
            let (x, y) = ((x * scale).round() as i64, (y * scale).round() as i64);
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
    let Some((id, talk)) = player.state.dialogs.iter().rev().find(|(_, d)| !idle_chat(d)).map(|(id, d)| (*id, d.clone())) else { return Ok(()) };
    log_debug!(LOG, "left {talk}");
    // (Nor is one who walks with the party in its way: Minthara, freed, asked at each door of the docks what the matter was, and left twice she had the quay shut before them: the party stood
    // there for a minute, 38 m from the way out, 2026-12-29.)
    if talk.contains("Following") {
        return Ok(());
    }
    // (Once for each conversation: the toll of Grymforge's landing was paid between two such answers of one, and the landing, the only way in, was kept clear of; the party
    // left by the map the way it had come, 2026-12-23.)
    let times = match &player.story.left {
        Some((last, ..)) if last.0 == id && last.1 == talk => return Ok(()),
        Some((last, times, at)) if last.1 == talk && at.elapsed() < TURNED_WITHIN => times + 1,
        _ => 1,
    };
    player.story.left = Some(((id, talk.clone()), times, Instant::now()));
    if times < TURNS || player.story.heard_out() {
        return Ok(());
    }
    // (Every spot it is stopped from is kept clear of: the guard's watch is wider than one of them.)
    let Some(host) = player.story.host().map(str::to_string) else { return Ok(()) };
    // (Nobody turns the party back in its own camp: a companion asked to join who would not, time after time, shut the host in where it
    // stood for a quarter of an hour, 2026-12-16.)
    if player.state.in_camp(&host) {
        return Ok(());
    }
    // (A guard at the door the party is bound through warns it off at every step it comes back, and leads it out each time: off at the second word, and back once he has gone his round, the
    // door not kept clear of. Five times in fifteen seconds at the Foundry's: "try to reduce looping of conversations", the user, 2026-12-31.)
    let warned = talk.contains(scenes::WARNED_OFF.0) && bound_near(player, &host)?;
    if warned && super::story::waypoint::start(player, &format!("{talk} turns the party back")) {
        player.story.left = None;
        return Ok(());
    }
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

/// How near the thing the objective is after is, in metres, for a guard's ground to lie on the way there.
const BOUND_WITHIN: f64 = 80.0;

/// Whether what the party is after stands near `host`: the ground it is warned off is on its way.
fn bound_near(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let Some(what) = player.story.current().and_then(|o| super::story::target(&o.goal)) else { return Ok(false) };
    Ok(player.bridge.distance(host, what)?.is_some_and(|d| d <= BOUND_WITHIN))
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

/// How long a conversation may show no words at all before the bot looks whether the one selected is in it.
const WORDLESS: Duration = Duration::from_secs(3);

/// Selects the party member who is in a conversation, where the one selected is in none: its window shows no words and takes no key from anybody else (a talk
/// of Wyll's with the lead stood empty for a minute, Shadowheart selected: "now game is stuck fix it", the user, 2026-12-23). The step, or None.
fn to_the_speaker(player: &mut Player) -> Result<Option<Step>, BridgeError> {
    let selected = player.bridge.host_character()?.unwrap_or_default();
    if player.bridge.speaks_in(&selected)?.is_some() {
        return Ok(None);
    }
    for member in crate::play::story::party(player)? {
        if !crate::bridge::osi::same(&member, &selected) && player.bridge.speaks_in(&member)?.is_some() {
            log_info!(LOG, "the conversation on the screen shows no words, and {selected} is not in it: selecting {member}, who is");
            player.bridge.control(&member)?;
            player.story.line = None;
            return Ok(Some(Step::Acted("selected the party member somebody speaks to".into())));
        }
    }
    Ok(None)
}

/// How often a playing line is skipped (Space): one a second as the player first asked (2026-12-16), three since every delay is to go
/// ("help further reduce delay between ALL actions", the user, 2026-12-26).
pub(super) const SKIP_EVERY: Duration = Duration::from_millis(330);

/// Answers the dialog on screen, or skips the line playing (Space).
pub fn step(player: &mut Player, screen: &Screen) -> Result<Step, BridgeError> {
    let offered = answers(screen);
    if offered.is_empty() {
        if let Some(menu) = player.story.menu.as_mut() {
            menu.left();
        }
        let line = screen.widget("Dialogue").and_then(|w| w.named("TextBodyContainer")).and_then(|n| n.first_text()).unwrap_or_default().to_string();
        let wordless = line.is_empty();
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
            if wordless && lasted >= WORDLESS {
                if let Some(step) = to_the_speaker(player)? {
                    return Ok(step);
                }
            }
            player.bridge.input(&json!([{ "key": "space" }]))?;
            return Ok(Step::Acted("skipped a dialog line".into()));
        }
        return Ok(Step::Waited("a dialog line is playing".into()));
    }
    player.story.line = None;
    // (An answer whose roll was lost before a load is not given again: no roll is thrown twice, but in the talks that bring a companion round to the tadpoles.)
    let offered = if player.story.current().is_some_and(|o| o.rethrown) { offered } else { player.story.boost.fate.unthrown(offered) };
    if offered.iter().all(|a| SPLITS.iter().any(|w| a.text.to_lowercase().contains(w))) && !fate::decided(player) {
        // Every answer left sets the party's own against each other: none is given. The last save
        // is loaded and the moment played again, as a player takes it back. (Not where a lost roll led there: the dice stand.)
        if !player.reload {
            log_info!(LOG, "every answer offered turns the party on itself ({:?}): none is given, a save is loaded", offered.iter().map(|a| a.text.as_str()).collect::<Vec<_>>());
            player.reload = true;
        }
        return Ok(Step::Acted("a quarrel among the party is taken back".into()));
    }
    // (On the docks one talk follows another up to the party six months after: what costs somebody there is taken back out of the talk itself.)
    if player.state.level.as_deref() == Some(finale::LEVEL) {
        if let Some(step) = player.undo()? {
            return Ok(step);
        }
    }
    let chatting = player.state.dialogs.values().any(|d| idle_chat(d));
    super::story::recall(player)?;
    // (Withers' hirelings: what is asked of him follows what was done.)
    super::story::upkeep::hire::steer(player)?;
    let (mut prefer, mut avoid) = player.story.dialog_wishes(&player.state);
    let asked = prefer.clone();
    for (_, wished, never) in
        SCENES.iter().chain(finale::scenes()).chain(allies::SCENES).chain(&crate::play::story::walkthrough::GROVE_SCENES).filter(|(mark, _, _)| player.state.dialogs.values().any(|d| d.contains(mark)))
    {
        prefer.splice(0..0, wished.iter().copied());
        avoid.extend(scenes::barred(never, &asked));
    }
    if let Some((blows, words)) = scenes::prey_on_guard(player)? {
        prefer.splice(0..0, blows.iter().copied());
        avoid.retain(|a| !blows.contains(a));
        avoid.extend_from_slice(words);
    }
    // (And the Dark Urge's own talks, heard before any other's: they are told only where it leads the campaign.)
    for (_, wished, never) in urge::scenes(player)?.iter().filter(|(mark, _, _)| player.state.dialogs.values().any(|d| d.contains(mark))) {
        prefer.splice(0..0, wished.iter().copied());
        avoid.extend_from_slice(never);
    }
    // (A side branch goes its own way through the talks of the story, its saves loaded back after it.)
    prefer.splice(0..0, super::story::walkthrough::branches::says(player).iter().copied());
    if player.state.dialogs.values().any(|d| d.contains(ARREST_TALK)) {
        prefer.splice(0..0, BACK_OFF.iter().copied());
        avoid.extend_from_slice(PRESS_ON);
    }
    // (What nobody but the Dark Urge is offered is held back from it, but for what these wish for.)
    let offered = if crate::play::story::walkthrough::urge::leads(player)? { urge_only::held_back(offered, &prefer, &avoid) } else { offered };
    // (And with Karlach by, whom it courts, what she likes to hear is said.)
    // (Any other hero says what leads on in a quest or is paid for, and then what the company as a whole likes best: all of them are to stay.)
    let offered = match player.story.lead.urge {
        true if player.bridge.in_party(crate::play::story::walkthrough::KARLACH)? => pleasing::liked_first(offered),
        true => offered,
        false => leads::leading_first(company::liked_first(offered)),
    };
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
    // (A check passed in this talk has opened something: that is heard out before the talk is left. The user, 2026-12-22.)
    let opened = if player.state.passed_in_talk() { opened(&offered, &player.story.menu.as_ref().map_or_else(Vec::new, Menu::offered_before), &avoid) } else { None };
    // (What leads on in a quest or is paid for is said before a talk nothing is wanted of is left.)
    let led = if player.story.lead.urge { None } else { leads::leading(&offered, &picked, &avoid) };
    let pick = wished.or(bribe).or(led).or(opened).or_else(|| if chatting || !player.story.in_talks() { way_out(&offered) } else { None });
    let Some(mut i) = pick.or_else(|| choose(&offered, &prefer, &avoid)) else { return Ok(Step::Waited("no answer to pick".into())) };
    let mut picked = picked;
    // (What an earlier step wished for of the same answers is no talk going in circles: each companion in turn is offered the Emperor's gift in the same words.)
    let another_s = wished == Some(i) && player.story.menu.as_ref().and_then(|m| m.given(&texts)).is_some_and(|at| player.story.current_since().is_some_and(|since| at < since));
    if let Some(other) = not_again(&offered, &picked, i, wished == Some(i), &avoid).filter(|_| !another_s) {
        // (A talk begun, given the answer wished for, and left, over and over: the statue of a trial was bled for and left for half a minute, the trial running
        // already and its hall shut, 2026-12-23. "conversation looping fix it".)
        let begun = player.story.current().filter(|o| matches!(o.goal, Goal::Use(_) | Goal::Talk(_)) && o.prefer.iter().any(|p| texts[i].to_lowercase().contains(&p.to_lowercase())));
        if let Some(o) = begun.filter(|_| wished == Some(i) && way_out(&offered) == Some(other) && picked.len() >= WORN_OUT) {
            log_warning!(LOG, "{}: answered {:?} and left again {} times, and nothing came of it: given up", o.name, texts[i], picked.len());
            player.story.give_up(o.name);
        }
        i = other;
    }
    // An answer that hangs on a civil skill check goes to the skill the speaker is best at (Persuasion over a Religion that adds a fifth of it).
    if wished != Some(i) {
        if let Some(host) = player.story.host().map(str::to_string) {
            if let Some(better) = checks::easiest(player, &host, &texts, i, &picked, &avoid)?.filter(|b| led != Some(i) || leads::as_good(&texts[*b], &texts[i])) {
                log_info!(LOG, "{host} is better at the check of {:?} than at that of {:?}: the one answered", texts[better], texts[i]);
                i = better;
            }
        }
    }
    picked.push(i);
    // (A passer-by's or a guard's word, the game's generic talks, is not what the thing used or the one asked had to say.)
    if way_out(&offered) == Some(i) && wished != Some(i) && !player.state.dialogs.values().any(|d| d.starts_with("NGB_")) {
        let said = player.story.menu.as_ref().map(|menu| menu.at);
        player.story.left_unsaid(picked.iter().filter(|p| **p == i).count(), said);
    }
    player.story.menu = Some(Menu::answered(texts, picked, now, player.story.menu.take()));
    let pick = &offered[i];
    player.story.boost.fate.answered(&pick.text, player.state.lost_roll);
    log_info!(LOG, "answering: {:?} (of {:?})", pick.text, offered.iter().map(|a| a.text.as_str()).collect::<Vec<_>>());
    if let Some(talk) = player.state.dialogs.iter().rev().find(|(_, d)| !idle_chat(d)).map(|(id, _)| *id) {
        super::story::explore::limits::heed(player, talk)?;
    }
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
    // (Where jail is all that is left, it is taken back every time: there is no answer to give.)
    let only_jail = offered.iter().all(|a| SURRENDERS.iter().any(|w| a.text.to_lowercase().contains(w)));
    // (And nothing else is, where a lost roll led there: the dice stand.)
    if (fate::decided(player) || !player.story.dead_ends.insert(talk.clone())) && !only_jail {
        return Ok(None);
    }
    if let Some((deed, left)) = only_jail.then(|| player.story.caught()).flatten() {
        log_info!(LOG, "the party was caught for \"{deed}\"{}", if left { " again: it is left" } else { "" });
    }
    log_info!(LOG, "{talk}: nothing left but {:?}: taken back, the last save is loaded", offered.iter().map(|a| a.text.as_str()).collect::<Vec<_>>());
    player.story.talkers.never_again();
    if let Some(talk) = player.state.dialogs.iter().rev().find(|(_, d)| !idle_chat(d)).map(|(id, _)| *id) {
        super::story::explore::limits::heed(player, talk)?;
    }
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
    fn inspiration_is_spent_on_talk_and_on_locks_only_out_of_a_full_purse() {
        assert_eq!(points(&["Reroll", "Inspiration", "(3)"]), Some(3));
        assert_eq!(points(&["Use Inspiration", "Points: (2)"]), Some(2));
        assert_eq!(points(&["Reroll"]), None);
        assert!(worth_a_point(true, 1, Some(30), false) && !worth_a_point(true, 0, Some(30), false) && !worth_a_point(true, 1, Some(10), false));
        assert!(!worth_a_point(false, 3, Some(30), false) && worth_a_point(false, 4, None, false), "a lock is tried again anyhow");
    }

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

    #[test]
    fn answers_still_on_their_way_off_the_screen_are_not_answered_again() {
        let texts: Vec<String> = vec!["1. A".into(), "2. B".into()];
        let start = Instant::now();
        let at = |secs: u64| start + Duration::from_secs(secs);
        let mut menu = Menu::answered(texts.clone(), vec![1], at(0), None);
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
    fn two_sets_of_answers_that_lead_to_one_another_are_both_remembered() {
        let (hub, sure): (Vec<String>, Vec<String>) = (vec!["1. Stay in camp.".into(), "2. Leave.".into()], vec!["1. Never mind.".into()]);
        let start = Instant::now();
        let at = |secs: u64| start + Duration::from_secs(secs);
        let menu = Menu::answered(hub.clone(), vec![0], at(0), None);
        assert_eq!((menu.given(&hub), menu.given(&sure)), (Some(at(0)), None), "when they were last answered is remembered");
        let menu = Menu::answered(sure.clone(), vec![0], at(1), Some(menu));
        assert_eq!(showing(Some(&menu), &hub, at(2)), Showing::Fresh(vec![0]), "picked once before");
        let menu = Menu::answered(hub, vec![0, 0], at(2), Some(menu));
        assert_eq!((menu.earlier.len(), showing(Some(&menu), &sure, at(3))), (1, Showing::Fresh(vec![0])));
        assert_eq!(showing(Some(&menu), &sure, at(70)), Showing::Fresh(Vec::new()), "long ago");
    }
}
