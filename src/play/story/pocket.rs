//! A pocket picked, as a player picks one: whoever of the party has the surest hand goes behind its owner's back, hides, looks into the pocket (the game's own
//! window for it, opened by its own menu), and has the one thing wished for out of it, by the game's own dice.
//!
//! No call opens that window: the scripts' `StartPickpocket` only answers what the engine asks of them when a player picks "Pickpocket" from the menu a right click brings up (called alone it did
//! nothing, 2026-12-27). So the owner is right-clicked: the camera is on the thief, two steps behind them, and the mouse is moved out from the middle of the screen until the game says that it is on
//! the owner ([`feel_for`]).
//!
//! Only what a step of the walkthrough names is taken ([`Goal::Pocket`](super::walkthrough::Goal::Pocket)): the ring the djinni of Rivington's circus rigs the
//! wheel of fortune with, and what Hope went off with of the party's. A roll lost is lost: it is tried once more where the owner has noticed nothing, and then the step is given up.

use std::time::{Duration, Instant};

use serde_json::json;

use super::walkthrough::Objective;
use super::{party, travel, HIDE, SNEAKING};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::ui::{Node, Screen};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::dialog::checks::{guidance, GUIDANCE};
use crate::play::{Player, Step};
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.pocket");
/// The window a pocket is looked into in, its list of what is in it, a cell of the list, the button that takes what is picked, and the one that closes it.
const WINDOW: (&str, &str, &str, &str, &str) = ("Pickpocket", "inventoryListBox", "CellRoot", "StealBtn", "CloseBtn");
/// Whose pockets are picked, and what the game calls them on the screen.
const OWNERS: [(&str, &str); 2] = [("S_WYR_Circus_FortuneWheelWorker_21aa8a76-40ac-4d3a-881f-d6871487df6f", "Akabi"), ("S_LOW_RealHope_1947e869-a95d-43c6-81f7-b4c4f90d95ce", "Hope")];
/// Where the game says who the mouse is on, the kind of the entries of the menu a right click brings up, and what the one that looks into a pocket says.
const POINTED: (&str, &str) = ("TargetInfo", "CharacterName");
/// See [`POINTED`].
const ENTRY: (&str, &str) = ("ContextMenuItem", "pickpocket");
/// How far apart the spots are the mouse feels for somebody at, and how many rings of them, in the UI's dots.
const FEELS: (f64, i64) = (42.0, 7);
/// How long the game takes to say who the mouse is on, how long the camera takes to come to the thief, and how long the menu to come up.
const SHOWS: (Duration, Duration, Duration) = (Duration::from_millis(70), Duration::from_millis(900), Duration::from_millis(350));
/// What a pocket is picked by.
const SKILL: &str = "SleightOfHand";
/// How near its owner the party goes, and at most, in metres.
const NEAR: (f64, f64) = (5.0, 8.0);
/// How far behind the owner's back the thief stands, how near that spot is near enough, both in metres, and how long the way there is given.
const BEHIND: (f64, f64, Duration) = (1.4, 0.7, Duration::from_secs(8));
/// How long the window is given to come up, how long what is in it, how long one pick of the mouse, and how long the dice after the button.
/// (The window is up a second after a click that took: one that did not cost five by Akabi's wheel, 2026-12-31.)
const GIVEN: (Duration, Duration, Duration, Duration) = (Duration::from_secs(3), Duration::from_secs(5), Duration::from_millis(1200), Duration::from_secs(12));
/// How long after it was asked for the guidance is not asked for again.
const GUIDED: Duration = Duration::from_secs(40);
/// How many times a pocket is looked into for a thing before it is let be, where its step does not say.
const TRIES: u32 = 3;

/// The pocket being picked.
#[derive(Debug, Clone, Default)]
pub(crate) struct Pocket {
    /// the thing wished for, and who takes it
    after: Option<(&'static str, String)>,
    /// when the thief set out for its owner's back
    sent: Option<Instant>,
    /// when it was last looked into
    asked: Option<Instant>,
    /// since when the window is up
    up: Option<Instant>,
    /// when the thing was last clicked on
    clicked: Option<Instant>,
    /// when the button that takes it was pressed
    pressed: Option<Instant>,
    /// how many times it was looked into
    tries: u32,
    /// when the thief was last given the cleric's guidance
    guided: Option<Instant>,
}

/// Has `thing` out of the pocket of `owner`, for the objective `o`: the next step of it. `who` leads the party there.
pub(crate) fn pick(player: &mut Player, who: &str, o: &Objective, owner: &'static str, thing: &'static str) -> Result<Step, BridgeError> {
    let since = |t: Option<Instant>, given: Duration| t.is_some_and(|t| t.elapsed() < given);
    if since(player.story.pocket.pressed, GIVEN.3) || since(player.story.pocket.asked, GIVEN.0) {
        return Ok(Step::Waited(format!("{}: the pocket is looked into", o.name)));
    }
    if player.story.pocket.after.as_ref().is_some_and(|(after, _)| *after != thing) {
        player.story.pocket = Pocket::default();
    }
    // (What was on the screen where the window did not come: looked into three times, Akabi's never did, 2026-12-29, though it had the day before.)
    if player.story.pocket.asked.take_if(|_| player.story.pocket.tries > 0).is_some() && player.story.pocket.up.is_none() {
        let screen = Screen::new(player.bridge.ui()?);
        log_info!(LOG, "{}: no window of the pocket came: on the screen {}; its menu: {}", o.name, screen.widgets().join(", "), menu_of(&screen).join(" / "));
    }
    let most = if o.retries > 0 { o.retries } else { TRIES };
    if player.story.pocket.tries >= most || !player.bridge.is("CanBePickpocketed", owner)? {
        log_info!(LOG, "{}: {thing} stays where it is ({} looks into the pocket): given up", o.name, player.story.pocket.tries);
        let thief = player.story.pocket.after.take().map(|(_, thief)| thief);
        player.story.pocket = Pocket::default();
        player.story.give_up(o.name);
        if let Some(thief) = thief {
            stand_up(player, &thief)?;
        }
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    }
    if !travel::walk_up(player, who, owner, NEAR.0, NEAR.1, o.name)? {
        return Ok(Step::Acted(format!("{}: walking up to {owner}", o.name)));
    }
    let thief = match &player.story.pocket.after {
        Some((_, thief)) => thief.clone(),
        None => {
            let thief = surest(player, who)?;
            log_info!(LOG, "{}: {thief} has the surest hand of the party: behind the back of {owner}", o.name);
            player.story.pocket.after = Some((thing, thief.clone()));
            thief
        }
    };
    let sent = *player.story.pocket.sent.get_or_insert_with(Instant::now);
    if sent.elapsed() < BEHIND.2 {
        if let (Some(here), Some(back)) = (player.bridge.position(&thief)?, behind(player, &thief, owner)?) {
            if flat_distance(here, back) > BEHIND.1 {
                travel::walking(player, &thief)?;
                travel::walk_to(player, &thief, back, "bg3bot_pocket")?;
                return Ok(Step::Acted(format!("{}: {thief} goes behind the back of {owner}", o.name)));
            }
        }
    }
    if !player.bridge.has_status(&thief, SNEAKING)? && player.story.pocket.asked.is_none() {
        player.story.pocket.asked = Some(Instant::now() - GIVEN.0 + GIVEN.2);
        player.bridge.use_spell(&thief, HIDE, &thief)?;
        return Ok(Step::Acted(format!("{}: {thief} hides", o.name)));
    }
    // (The cleric's guidance on the thief: the game rolls for the pocket at once, with no window to add a bonus in.)
    let members = party(player)?;
    if let Some(guide) = guidance(player, &thief, &members)?.filter(|_| player.story.pocket.guided.is_none_or(|t| t.elapsed() > GUIDED)) {
        log_info!(LOG, "{}: {guide} guides {thief}", o.name);
        player.story.pocket.guided = Some(Instant::now());
        player.bridge.use_spell(&guide, GUIDANCE.spell, &thief)?;
        return Ok(Step::Acted(format!("{}: {guide} guides {thief}", o.name)));
    }
    if player.story.pocket.guided.is_some_and(|t| t.elapsed() < GIVEN.2) {
        return Ok(Step::Waited(format!("{}: the guidance is cast", o.name)));
    }
    let tries = player.story.pocket.tries + 1;
    log_info!(LOG, "{}: {thief} looks into the pocket of {owner}, {:.1} m off (look {tries})", o.name, player.bridge.distance(&thief, owner)?.unwrap_or(f64::NAN));
    player.story.pocket = Pocket { after: Some((thing, thief.clone())), asked: Some(Instant::now()), tries, guided: player.story.pocket.guided, ..Pocket::default() };
    // (A player has whoever they send into a pocket under control; the host is taken back once it is done: see [`Pocket::busy`].)
    player.bridge.control(&thief)?;
    std::thread::sleep(SHOWS.1);
    let named = OWNERS.iter().find(|(of, _)| *of == owner).map_or("", |(_, named)| *named);
    let Some(at) = feel_for(player, named)? else {
        log_warning!(LOG, "{}: {named} is nowhere under the mouse", o.name);
        crate::play::hunger::note(player, "pocket");
        player.story.pocket.asked = None;
        return Ok(Step::Acted(format!("{}: felt for {named} in vain", o.name)));
    };
    player.bridge.input(&json!([{ "right_click": at }]))?;
    std::thread::sleep(SHOWS.2);
    let screen = Screen::new(player.bridge.ui()?);
    let entry = screen.walk().into_iter().find(|n| n.kind.ends_with(ENTRY.0) && n.texts().iter().any(|t| t.to_lowercase().contains(ENTRY.1))).and_then(Node::centre);
    let Some([x, y]) = entry else {
        log_warning!(LOG, "{}: the menu of {named} has no pocket to look into: {}", o.name, menu_of(&screen).join(" / "));
        crate::play::hunger::note(player, "pocket");
        player.bridge.input(&json!([{ "key": "escape" }]))?;
        player.story.pocket.asked = None;
        return Ok(Step::Acted(format!("{}: no pocket in the menu", o.name)));
    };
    let scale = crate::play::trade::screen_scale(player, &screen)?;
    log_info!(LOG, "{}: the menu's entry at [{x:.0}, {y:.0}] is clicked, of {}", o.name, menu_of(&screen).join(" / "));
    player.bridge.input(&json!([{ "click": [(x * scale).round() as i64, (y * scale).round() as i64] }]))?;
    player.story.pocket.asked = Some(Instant::now());
    Ok(Step::Acted(format!("{}: looking into the pocket", o.name)))
}

/// What the entries of the menu a right click brought up say.
fn menu_of(screen: &Screen) -> Vec<String> {
    screen.walk().into_iter().filter(|n| n.kind.ends_with(ENTRY.0)).map(|n| n.texts().join(" ")).collect()
}

/// Moves the mouse out from the middle of the screen, ring by ring, until the game says that it is on `named`: where that is, in the window's dots.
fn feel_for(player: &Player, named: &str) -> Result<Option<[i64; 2]>, BridgeError> {
    let screen = Screen::new(player.bridge.ui()?);
    let scale = crate::play::trade::screen_scale(player, &screen)?;
    let Some([_, _, wide, high]) = screen.named("CanvasRoot").and_then(|canvas| canvas.rect) else { return Ok(None) };
    for [x, y] in rings() {
        let at = [((wide / 2.0 + x) * scale).round() as i64, ((high / 2.0 + y) * scale).round() as i64];
        player.bridge.input(&json!([{ "move": at }]))?;
        std::thread::sleep(SHOWS.0);
        let screen = Screen::new(player.bridge.ui()?);
        if screen.widget(POINTED.0).is_some_and(|shown| shown.all_named(POINTED.1).iter().any(|n| n.texts().contains(&named))) {
            log_info!(LOG, "{named} is under the mouse, {:.0} dots from the middle of the screen", x.hypot(y));
            return Ok(Some(at));
        }
    }
    Ok(None)
}

/// The spots the mouse feels for somebody at, from the middle of the screen out: every other one of each row and column first, which is close enough for whoever stands two steps off, and then
/// those between them. (All of them in one round took up to 25 seconds, 2026-12-28.)
fn rings() -> Vec<[f64; 2]> {
    let span = -FEELS.1..=FEELS.1;
    let mut spots: Vec<[f64; 2]> = span.clone().flat_map(|a| span.clone().map(move |b| [a as f64 * FEELS.0, b as f64 * FEELS.0])).collect();
    let between = |s: &[f64; 2]| s.iter().any(|at| (at / FEELS.0).round() as i64 % 2 != 0);
    spots.sort_by(|a, b| between(a).cmp(&between(b)).then(a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1]))));
    spots
}

impl Pocket {
    /// Whether the thief is at it now: nobody else is taken under control, or the window would close.
    pub(crate) fn busy(&self) -> bool {
        self.up.is_some() || self.pressed.is_some_and(|t| t.elapsed() < GIVEN.3) || self.asked.is_some_and(|t| t.elapsed() < GIVEN.0) && self.tries > 0
    }

    /// Whom the camera keeps to: the `host`, or the thief at work.
    pub(crate) fn led<'a>(&'a self, host: Option<&'a str>) -> Option<&'a str> {
        self.after.as_ref().filter(|_| self.busy()).map(|(_, thief)| thief.as_str()).or(host)
    }
}

/// Works the window a pocket is looked into in: the thing wished for is picked in it with the mouse and taken, and the window is closed where it is not there.
/// The step, or None when no such window is up or the dice are.
pub(crate) fn window(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    let Some(shown) = screen.widget(WINDOW.0) else {
        player.story.pocket.up = None;
        return Ok(None);
    };
    if screen.has_widget("ActiveRoll") {
        return Ok(None);
    }
    let up = *player.story.pocket.up.get_or_insert_with(Instant::now);
    let after = player.story.pocket.after.clone();
    let wished = after.as_ref().map(|(thing, _)| *thing);
    if let Some((thing, thief)) = after.filter(|_| player.story.pocket.pressed.is_some()) {
        let owner = player.bridge.query("GetInventoryOwner", &[json!(thing), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(|v| v.as_str().map(str::to_string)));
        if owner.is_some_and(|owner| same(&owner, &thief)) {
            log_info!(LOG, "{thief} has {thing}: out of the pocket, and nobody the wiser");
            stand_up(player, &thief)?;
            player.story.pocket = Pocket::default();
            shut(player, shown)?;
            return Ok(Some(Step::Acted("took what was wished for out of a pocket".into())));
        }
    }
    if player.story.pocket.pressed.is_some_and(|t| t.elapsed() < GIVEN.3) {
        return Ok(Some(Step::Waited("the pocket's dice are to come".into())));
    }
    let held = player.bridge.cells_held()?;
    let cells = cells(shown, |id| held.get(&id).map(|h| h.item.clone()).unwrap_or_default());
    let found = wished.and_then(|thing| cells.iter().find(|cell| same(&cell.item, thing)));
    if let (Some(cell), Some(button)) = (found.filter(|cell| cell.picked), shown.named(WINDOW.3).filter(|b| b.enabled != Some(false))) {
        log_info!(LOG, "taking {} out of the pocket ({})", cell.item, shown.texts().join(" / "));
        player.story.pocket.pressed = Some(Instant::now());
        player.bridge.ui_act(&json!({ "click": { "id": button.id } }))?;
        return Ok(Some(Step::Acted("took what is wished for out of a pocket".into())));
    }
    if let Some([x, y]) = found.and_then(|cell| cell.at).filter(|_| up.elapsed() < GIVEN.1 * 2) {
        if player.story.pocket.clicked.is_some_and(|t| t.elapsed() < GIVEN.2) {
            return Ok(Some(Step::Waited("the thing in the pocket is being picked".into())));
        }
        player.story.pocket.clicked = Some(Instant::now());
        let scale = crate::play::trade::screen_scale(player, screen)?;
        let dot = |x: f64, y: f64| [(x * scale).round() as i64, (y * scale).round() as i64];
        log_info!(LOG, "what is wished for lies in the pocket at [{x:.0}, {y:.0}]: picked");
        player.bridge.input(&json!([{ "move": dot(x - 8.0, y - 8.0) }, { "wait": 2 }, { "move": dot(x, y) }, { "wait": 2 }, { "click": dot(x, y) }]))?;
        return Ok(Some(Step::Acted("picked the thing in the pocket".into())));
    }
    if up.elapsed() < GIVEN.1 {
        return Ok(Some(Step::Waited("the pocket's things come up".into())));
    }
    if wished.is_some() {
        let listed: Vec<&str> = cells.iter().map(|c| c.item.as_str()).collect();
        log_warning!(LOG, "nothing is taken out of the pocket ({} things in it: {}): closing it", listed.len(), listed.join(", "));
        crate::play::hunger::note(player, "pocket");
    }
    player.story.pocket.up = Some(Instant::now());
    shut(player, shown)?;
    Ok(Some(Step::Acted("closed the pocket's window".into())))
}

/// Closes the pocket's window `shown`.
fn shut(player: &Player, shown: &Node) -> Result<(), BridgeError> {
    if let Some(close) = shown.named(WINDOW.4) {
        player.bridge.ui_act(&json!({ "click": { "id": close.id } }))?;
    }
    Ok(())
}

/// A thing in the pocket's window.
#[derive(Debug, Clone, PartialEq)]
struct Cell {
    /// where it is on the screen
    at: Option<[f64; 2]>,
    /// whether it is the one picked
    picked: bool,
    /// the thing itself
    item: String,
}

/// The cells of the pocket's `window` that hold something, each with the thing `held` tells of it.
fn cells(window: &Node, held: impl Fn(i64) -> String) -> Vec<Cell> {
    let list = window.named(WINDOW.1).unwrap_or(window);
    let found = list.all_named(WINDOW.2).into_iter().enumerate();
    found.map(|(nth, cell)| Cell { at: cell.centre(), picked: list.selected == Some(nth as i64), item: held(cell.id) }).filter(|cell| !cell.item.is_empty()).collect()
}

/// The spot behind the back of `owner`, for `thief` to stand at; None where nobody can.
fn behind(player: &Player, thief: &str, owner: &str) -> Result<Option<Pos>, BridgeError> {
    let (Some(at), Some(yaw)) = (player.bridge.position(owner)?, player.bridge.yaw(owner)?) else { return Ok(None) };
    player.bridge.valid_position(back(at, yaw), 1.0, thief)
}

/// The spot at the back of one who stands `at` a place, turned by `yaw`.
fn back(at: Pos, yaw: f64) -> Pos {
    let (sin, cos) = yaw.to_radians().sin_cos();
    [at[0] + BEHIND.0 * sin, at[1], at[2] + BEHIND.0 * cos]
}

/// Who of the party has the surest hand; `who`, where nobody has a surer one.
fn surest(player: &mut Player, who: &str) -> Result<String, BridgeError> {
    let mut best = (who.to_string(), i64::MIN);
    for member in party(player)? {
        if player.bridge.hitpoints(&member)?.is_none_or(|hp| hp <= 0) {
            continue;
        }
        let skill = player.bridge.query("CalculatePassiveSkill", &[json!(member), json!(SKILL), serde_json::Value::Null])?;
        let skill = skill.and_then(|a| a.get(2).and_then(serde_json::Value::as_i64)).unwrap_or(0);
        if skill > best.1 {
            best = (member, skill);
        }
    }
    Ok(best.0)
}

/// Has `thief` stand up again.
fn stand_up(player: &Player, thief: &str) -> Result<(), BridgeError> {
    if player.bridge.has_status(thief, SNEAKING)? {
        player.bridge.call("RemoveStatus", &[json!(thief), json!(SNEAKING), json!(thief)])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thief_stands_at_the_back_of_whoever_is_robbed() {
        // (One turned by 0 degrees looks along -z, as `chart::watch` has it.)
        let [x, _, z] = back([10.0, 0.0, 10.0], 0.0);
        assert!((x - 10.0).abs() < 1e-9 && z > 11.0, "behind one who looks south");
        let [x, _, z] = back([10.0, 0.0, 10.0], 90.0);
        assert!(x > 11.0 && (z - 10.0).abs() < 1e-9, "behind one who looks west");
    }

    #[test]
    fn the_mouse_feels_from_the_middle_out() {
        let spots = rings();
        assert_eq!((spots[0], spots.len()), ([0.0, 0.0], 225));
        let out = |spots: &[[f64; 2]]| spots.windows(2).all(|two| two[0][0].hypot(two[0][1]) <= two[1][0].hypot(two[1][1]) + 1e-9);
        assert!(out(&spots[..49]) && out(&spots[49..]), "the wide rings first, then the spots between them");
    }

    #[test]
    fn every_pocket_of_the_line_has_an_owner_with_a_name() {
        let pockets = crate::play::story::walkthrough::MAIN_LINE.iter().filter_map(|o| if let crate::play::story::walkthrough::Goal::Pocket(owner, _) = o.goal { Some(owner) } else { None });
        assert!(pockets.into_iter().all(|owner| OWNERS.iter().any(|(of, _)| *of == owner)));
    }

    #[test]
    fn the_camera_keeps_to_the_thief_while_the_pocket_is_open() {
        let mut pocket = Pocket { after: Some(("ring", "thief".into())), ..Pocket::default() };
        assert_eq!(pocket.led(Some("host")), Some("host"));
        pocket.up = Some(Instant::now());
        assert_eq!(pocket.led(Some("host")), Some("thief"));
    }
}
