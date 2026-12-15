//! Taking the levels the party has earned, as a player takes them: the button on a member's portrait opens its
//! level-up screen, whatever the screen asks to be chosen is chosen there, and the screen's Accept takes the level.
//!
//! A choice still open shows in the screen's tabs as a count short of what is asked ("Spells 0/2"): that tab is
//! opened and the best of its icons clicked, by the level and school of magic their data tells. A level is never taken by the story's `RequestAutoLevel`, which takes it with nothing
//! chosen (a wizard came to level 4 so with the six spells it began with, and nobody had its feat). A screen asking
//! for something the bot cannot choose is written down in the state folder and closed, its level left for later.

use std::time::{Duration, Instant};

use serde_json::json;

use crate::bridge::ui::{Node, Screen};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::{Player, Step};
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.levels");

/// The button on a party member's portrait that opens its level-up screen (shown while a level is due).
const BUTTON: &str = "LevelUpButton";
/// What the level-up screen's widget has in its name.
const WIDGET: &str = "LevelUp";
/// What the button that takes a level says in its screen.
const ACCEPT: [&str; 3] = ["Accept", "Level Up", "Confirm"];
/// An icon of something to be chosen in the level-up screen.
const ICON: &str = "SelectAvailableSpell";
/// The screen's lists of choices, by name: each entry says how many are chosen of how many ("0/2").
const CHOICES: [&str; 3] = ["subTabsSpellsList", "subTabsPassivesList", "subTabsEquipmentList"];
/// The screen's list of its main tabs (levelling up, preparing spells).
const TABS: &str = "gameplayTabs";
/// How long between two things done in the screen (it takes a moment to follow).
const PACE: Duration = Duration::from_millis(700);
/// How long the screen's opening show ("Level Up!", then what the level brings) runs at the longest: nothing is done in
/// the screen before it ends, since anything done meanwhile stops it from ending, and the screen takes no click from
/// the mouse while it runs.
const INTRO: Duration = Duration::from_secs(22);
/// What the show is made of, in the screen's tree (there while it runs).
const SHOW: &str = "LevelUpIntroPanel";
/// How long into the show what the controls allow is done in the screen: the show takes nothing before it is up.
const SKIP_AFTER: Duration = Duration::from_secs(3);
/// How long the feat tab is left to build its list after a click, before it is clicked again: it builds it in under a second when
/// the click was taken, and the show takes none at first (a click lost to it cost each member five seconds, 2026-12-15).
const TAB_BUILDS: Duration = Duration::from_millis(1200);
/// How long the screen's texts must stand still, the show gone, before the first thing is done in it.
const STILL: Duration = Duration::from_millis(1400);
/// The least a screen is waited on, whatever it shows.
const AT_LEAST: Duration = Duration::from_secs(5);
/// How long a level-up screen may stay up without its level taken before it is closed.
const SCREEN_TIME: Duration = Duration::from_secs(90);
/// How long a level whose screen asked for more than the bot could give is left before its screen is tried again.
const LATER: Duration = Duration::from_secs(300);
/// How long after a click on a portrait's button the screen is given before it is clicked again.
const OPENING: Duration = Duration::from_millis(1500);
/// How long after a click on an icon the next is clicked.
const CHOSEN: Duration = Duration::from_millis(350);
/// The schools of magic worth most, best first (a spell's name is not to be read off the screen: its level and school
/// are).
const SCHOOLS: [&str; 8] = ["Evocation", "Abjuration", "Transmutation", "Illusion", "Conjuration", "Enchantment", "Necromancy", "Divination"];
/// What is ticked first in a choice made by ticking: a battle master's attacks (none asks a reaction of the player
/// at each blow).
const PICKS: [&str; 4] = ["Trip Attack", "Menacing Attack", "Disarming Attack", "Pushing Attack"];
/// The data class of a spell on offer.
const SPELL: &str = "VMCharacterCreationSpell";
/// What a level that offers a feat takes, best first: two points of the ability the class lives by (the list's first
/// entry, which asks for the points on the same screen, [`ability`]), else a feat that asks for nothing further.
const MARTIAL_FEATS: [&str; 4] = [ABILITY_IMPROVEMENT, "Savage Attacker", "Tough", "Alert"];
/// What a level that offers a feat takes for a spell caster, best first.
const CASTER_FEATS: [&str; 4] = [ABILITY_IMPROVEMENT, "War Caster", "Alert", "Tough"];
/// The feat list's entry that gives two ability points.
const ABILITY_IMPROVEMENT: &str = "Ability Improvement";
/// The panel that asks for the ability points, and the text of how many are spent of how many.
const ABILITY_PANEL: &str = "abilitySelection";
/// The classes that fight with weapons.
const MARTIAL: [&str; 6] = ["Barbarian", "Fighter", "Monk", "Paladin", "Ranger", "Rogue"];
/// The feat tab, shown while a feat is due.
const FEAT_TAB: &str = "featTab";
/// The list of feats in it.
const FEATS: &str = "featsList";

/// What the level-ups remember.
#[derive(Debug, Clone, Default)]
pub struct Levels {
    /// since when the screen has been up
    screen: Option<Instant>,
    /// when something was last done with the button or the screen
    acted: Option<Instant>,
    /// when a screen was last given up on
    failed: Option<Instant>,
    /// the texts of the screen as last written down
    noted: Vec<String>,
    /// since when the show has been gone and the texts have not changed (None while either holds)
    still_since: Option<Instant>,
    /// whether the screen was acted on before its show could have run its course
    early: bool,
    /// whether the show was clicked through in this screen (a player's click on its panel, a few seconds in)
    show_clicked: bool,
    /// whether such a screen ever came to nothing (it is then never acted on before the show has run its course)
    no_early: bool,
    /// when the feat tab was last clicked (a click again before its list is built starts it over)
    tab_clicked: Option<Instant>,
}

impl Levels {
    /// Whether a level-up screen is up (nobody walks then: the game may run at its fastest).
    pub fn up(&self) -> bool {
        self.screen.is_some()
    }

    /// Forgets what was under way (a game loaded: its screens are gone with it).
    pub fn loaded(&mut self) {
        *self = Levels { no_early: self.no_early, ..Levels::default() };
    }
}

/// Writes down what the screen shows (the whole of the game's UI, as the bridge reads it) in the state folder, each
/// time its texts change (whether they did): a screen the bot cannot work yet is one to learn from.
fn note(player: &mut Player, window: &Node) -> bool {
    let shown: Vec<String> = window.texts().iter().map(|t| t.to_string()).collect();
    if shown.is_empty() || player.story.levels.noted == shown {
        return false;
    }
    log_info!(LOG, "the level-up screen shows {:?}", shown.iter().take(40).collect::<Vec<_>>());
    player.story.levels.noted = shown;
    let Some(dir) = player.state_dir.as_ref().map(|d| d.join("screens")) else { return true };
    let Ok(tree) = player.bridge.post("/ui/tree", &json!({ "all": true })) else { return true };
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let file = dir.join(format!("levelup-{at}.json"));
    if std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&file, tree.to_string()).is_ok() {
        log_info!(LOG, "the level-up screen as it stands is written to {}", file.display());
    }
    true
}

/// Takes the levels due: the step, or None when no level is due and no level-up screen is up.
pub fn step(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    // (A question of the game's lies over everything: it is answered first, and nothing under it takes a click.)
    if screen.has_widget("Dialog_box") {
        return Ok(None);
    }
    let window = screen.widgets().into_iter().find(|w| w.contains(WIDGET)).and_then(|w| screen.widget(w));
    let Some(window) = window else {
        player.story.levels.screen = None;
        player.story.levels.still_since = None;
        player.story.levels.early = false;
        player.story.levels.show_clicked = false;
        return open(player, screen);
    };
    // (A fight that broke out with the screen up (or that the bot heard of only now) comes first: it is closed.)
    if fighting(player)? {
        log_info!(LOG, "a fight is on: the level-up screen is closed for after it");
        player.story.levels.screen = None;
        player.bridge.input(&json!([{ "key": "escape" }]))?;
        return Ok(Some(Step::Acted("closed the level-up screen for a fight".into())));
    }
    let since = *player.story.levels.screen.get_or_insert_with(Instant::now);
    if player.story.levels.acted.is_some_and(|t| t.elapsed() < PACE) {
        return Ok(Some(Step::Waited("the level-up screen is up".into())));
    }
    player.story.levels.acted = Some(Instant::now());
    let changed = note(player, window);
    // (The show runs while its panel is in the screen's tree; once it is gone and the texts stand still a moment, the
    // screen takes what is done in it. Its skipping is tried once, a few seconds in.)
    let showing = window.walk().iter().any(|n| n.name == SHOW);
    if showing || changed {
        player.story.levels.still_since = None;
    } else {
        player.story.levels.still_since.get_or_insert_with(Instant::now);
    }
    // (While the show runs the screen takes no click of the mouse, and one made freezes it: what is done meanwhile goes
    // through the controls' own methods, which take no notice of the show lying over them: the feat and the ability
    // points, and the level itself when the screen allows it.)
    if showing && since.elapsed() >= SKIP_AFTER {
        if let Some(step) = ability(player, window)? {
            return Ok(Some(step));
        }
        if let Some(step) = feat(player, window)? {
            return Ok(Some(step));
        }
        if let Some(accept) = accept(window) {
            log_info!(LOG, "the level is taken in its screen, {:.1} s in, while its show runs ({:?})", since.elapsed().as_secs_f64(), accept.first_text());
            player.bridge.ui_act(&json!({ "click": { "id": accept.id } }))?;
            player.story.levels.screen = None;
            return Ok(Some(Step::Acted("accepted a level in its screen".into())));
        }
    }
    // (The show is a player's to click through: its panel is clicked once, a few seconds in, instead of waited out.)
    let panel = window.walk().iter().find(|n| n.name == SHOW).map(|n| n.id);
    if let Some(id) = panel.filter(|_| showing && since.elapsed() >= SKIP_AFTER && !player.story.levels.show_clicked) {
        player.story.levels.show_clicked = true;
        log_info!(LOG, "the level-up show is clicked through, {:.1} s in", since.elapsed().as_secs_f64());
        player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
        return Ok(Some(Step::Acted("clicked through the level-up show".into())));
    }
    let over = !player.story.levels.no_early && since.elapsed() >= AT_LEAST && player.story.levels.still_since.is_some_and(|t| t.elapsed() >= STILL);
    if since.elapsed() < INTRO && !over {
        return Ok(Some(Step::Waited("the level-up screen opens its show".into())));
    }
    if !player.story.levels.early && since.elapsed() < INTRO {
        log_info!(LOG, "the level-up screen's show is over after {:.1} s (game at {}x)", since.elapsed().as_secs_f64(), player.speed);
        player.story.levels.early = true;
    }
    if since.elapsed() <= SCREEN_TIME {
        if let Some(step) = choose(player, window)? {
            return Ok(Some(step));
        }
        if let Some(step) = ability(player, window)? {
            return Ok(Some(step));
        }
        if let Some(step) = feat(player, window)? {
            return Ok(Some(step));
        }
    }
    if let Some(accept) = accept(window) {
        log_info!(LOG, "the level is taken in its screen ({:?})", accept.first_text());
        player.bridge.ui_act(&json!({ "click": { "id": accept.id } }))?;
        player.story.levels.screen = None;
        return Ok(Some(Step::Acted("accepted a level in its screen".into())));
    }
    if since.elapsed() <= SCREEN_TIME {
        return Ok(Some(Step::Waited("the level-up screen is up".into())));
    }
    log_info!(LOG, "the level-up screen asks for more than the bot can choose: closed, its level is left for later");
    if player.story.levels.early {
        log_warning!(LOG, "a screen acted on before its show had run its course came to nothing: its show is waited out from now on");
        player.story.levels.no_early = true;
    }
    player.story.levels.failed = Some(Instant::now());
    player.bridge.input(&json!([{ "key": "escape" }]))?;
    Ok(Some(Step::Acted("closed the level-up screen".into())))
}

/// The button that takes the level, once the screen allows it (it is greyed out while a choice is open).
fn accept(window: &Node) -> Option<&Node> {
    window.walk().into_iter().find(|n| n.is_button() && n.enabled != Some(false) && n.texts().iter().any(|t| ACCEPT.iter().any(|a| t.eq_ignore_ascii_case(a))))
}

/// Opens the level-up screen of a member whose portrait shows a level due, out of fights and talks.
fn open(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    let Some(button) = screen.named(BUTTON).filter(|b| b.enabled != Some(false)) else { return Ok(None) };
    let u = &player.story.levels;
    if u.failed.is_some_and(|t| t.elapsed() < LATER) || player.state.in_combat() || player.state.in_dialog() {
        return Ok(None);
    }
    if u.acted.is_some_and(|t| t.elapsed() < OPENING) {
        // (Nothing else is ordered while the screen opens: a rest asked for then went unheard.)
        return Ok(Some(Step::Waited("a level-up screen opens".into())));
    }
    if fighting(player)? {
        return Ok(None);
    }
    player.story.levels.acted = Some(Instant::now());
    log_info!(LOG, "a level is due: opening the level-up screen from the portrait");
    player.bridge.ui_act(&json!({ "click": { "id": button.id } }))?;
    Ok(Some(Step::Acted("opened a level-up screen".into())))
}

/// Whether one of the party is in a fight, as the game tells (the events may not have told of it yet).
fn fighting(player: &Player) -> Result<bool, BridgeError> {
    match player.story.host() {
        Some(host) => Ok(!player.fighters(host)?.is_empty()),
        None => Ok(false),
    }
}

/// How many are chosen of how many a tab asks for, from what it says ("0/2").
fn count(text: &str) -> Option<(u32, u32)> {
    let (have, want) = text.split_once('/')?;
    Some((have.trim().parse().ok()?, want.trim().parse().ok()?))
}

/// The first choice still open: the list its tab is in, the tab's place in it, and how many are still to be chosen.
fn open_choice(window: &Node) -> Option<(&Node, usize, u32)> {
    let short = |text: Option<&str>| text.and_then(count).filter(|(have, want)| have < want).map(|(have, want)| want - have);
    for name in CHOICES {
        let Some(list) = window.named(name) else { continue };
        if let Some((i, missing)) = list.all_named("selection").iter().enumerate().find_map(|(i, s)| short(s.text.as_deref()).map(|m| (i, m))) {
            return Some((list, i, missing));
        }
    }
    let tabs = window.named(TABS)?;
    tabs.all_named("mainTab").iter().enumerate().find_map(|(i, tab)| short(tab.named("selection").and_then(|s| s.text.as_deref())).map(|m| (tabs, i, m)))
}

/// Makes the next of the screen's open choices: its tab opened, then the best of its icons clicked, by the level and
/// school their data tells (the screen's tooltips come up only for a window that has the focus). The step, or None
/// when the screen shows no choice the bot knows how to make.
fn choose(player: &mut Player, window: &Node) -> Result<Option<Step>, BridgeError> {
    let Some((list, tab, missing)) = open_choice(window) else { return Ok(None) };
    if list.selected != Some(tab as i64) {
        player.bridge.ui_act(&json!({ "select": { "id": list.id, "index": tab } }))?;
        return Ok(Some(Step::Acted("opened a choice of the level".into())));
    }
    let all = Screen::new(player.bridge.ui_all()?);
    let Some(drawn) = all.widgets().into_iter().find(|w| w.contains(WIDGET)).and_then(|w| all.widget(w)) else { return Ok(None) };
    let mut offered: Vec<(i64, usize, i64)> = Vec::new();
    for icon in drawn.all_named(ICON).into_iter().filter(|n| n.is_button()) {
        if let Some((level, school)) = spell_of(player, icon)? {
            offered.push((-level, school, icon.id));
        }
    }
    offered.sort_unstable();
    let chosen: Vec<(i64, usize, i64)> = offered.into_iter().take(missing as usize).collect();
    if chosen.is_empty() {
        return tick(player, &all, drawn, missing);
    }
    for (level, school, id) in &chosen {
        log_info!(LOG, "choosing a level {} {} spell in the level-up screen", -level, SCHOOLS.get(*school).unwrap_or(&"other"));
        player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
        std::thread::sleep(CHOSEN);
    }
    Ok(Some(Step::Acted("chose what the level asks".into())))
}

/// Ticks `missing` of the boxes of a choice made so (a battle master's manoeuvres), the wished ones ([`PICKS`])
/// first, by the mouse as a player clicks them; None when the screen has no box left to tick.
fn tick(player: &mut Player, screen: &Screen, window: &Node, missing: u32) -> Result<Option<Step>, BridgeError> {
    let mut open = ticks(window);
    open.retain(|(_, _, ticked)| !ticked);
    if open.is_empty() {
        return Ok(None);
    }
    open.sort_by_key(|(name, ..)| PICKS.iter().position(|p| p == name).unwrap_or(PICKS.len()));
    let scale = scale(player, screen)?;
    for (name, at, _) in open.into_iter().take(missing as usize) {
        let (x, y) = pixel(at, scale);
        log_info!(LOG, "choosing {name} in the level-up screen");
        player.bridge.input(&json!([{ "move": [x - 4, y - 4] }, { "wait": 2 }, { "move": [x, y] }, { "wait": 2 }, { "click": [x, y] }]))?;
        std::thread::sleep(CHOSEN);
    }
    Ok(Some(Step::Acted("ticked what the level asks".into())))
}

/// The boxes of a choice made by ticking: each row's name, the middle of its box, and whether it is ticked (its mark
/// drawn).
fn ticks(root: &Node) -> Vec<(String, [f64; 2], bool)> {
    root.all_named("checkBox")
        .into_iter()
        .filter_map(|b| {
            let row = parent(root, b.id)?;
            let name = row.named("text").and_then(|t| t.text.clone())?;
            let ticked = row.named("check").and_then(|c| c.rect).is_some_and(|r| r[2] > 0.0 && r[3] > 0.0);
            Some((name, b.centre()?, ticked))
        })
        .collect()
}

/// The level and the school's rank (in [`SCHOOLS`]) of the spell `icon` offers, from its data (on a part of the icon
/// drawn by its template).
fn spell_of(player: &Player, icon: &Node) -> Result<Option<(i64, usize)>, BridgeError> {
    for part in icon.walk().into_iter().filter(|n| n.kind == "Control") {
        let data = player.bridge.ui_data(part.id)?;
        if data.class.ends_with(SPELL) {
            let level = data.value("Level").and_then(serde_json::Value::as_i64).unwrap_or(0);
            let school = data.value("SpellSchool").and_then(serde_json::Value::as_str).and_then(|s| SCHOOLS.iter().position(|k| *k == s)).unwrap_or(SCHOOLS.len());
            return Ok(Some((level, school)));
        }
    }
    Ok(None)
}

/// How the window's mouse coordinates go for the screen's: those are the UI canvas's, which may be drawn smaller.
fn scale(player: &Player, screen: &Screen) -> Result<f64, BridgeError> {
    Ok(match (player.bridge.sdl_window()?, screen.walk().first().and_then(|n| n.rect)) {
        (Some([width, _]), Some([_, _, canvas, _])) if canvas > 0.0 => width / canvas,
        _ => 1.0,
    })
}

/// A point of the screen as the mouse's.
fn pixel([x, y]: [f64; 2], scale: f64) -> (i64, i64) {
    ((x * scale).round() as i64, (y * scale).round() as i64)
}

/// The element whose child `id` is.
fn parent(root: &Node, id: i64) -> Option<&Node> {
    root.walk().into_iter().find(|n| n.children.iter().any(|c| c.id == id))
}

/// The abilities a class puts its points in, best first (the first whose button still takes a point).
fn favourites(class: &str) -> [&'static str; 3] {
    let has = |names: &[&str]| names.iter().any(|n| class.contains(n));
    if has(&["Wizard"]) {
        ["Intelligence", "Constitution", "Dexterity"]
    } else if has(&["Cleric", "Druid"]) {
        ["Wisdom", "Constitution", "Dexterity"]
    } else if has(&["Sorcerer", "Warlock", "Bard"]) {
        ["Charisma", "Constitution", "Dexterity"]
    } else if has(&["Monk", "Ranger", "Rogue"]) {
        ["Dexterity", "Constitution", "Wisdom"]
    } else {
        ["Strength", "Constitution", "Dexterity"]
    }
}

/// Spends the ability points an "Ability Improvement" asks for ("0/2" in its panel): a click on the plus of the
/// ability the class lives by, the next best where that one takes no more. The step, or None when none is asked.
fn ability(player: &mut Player, window: &Node) -> Result<Option<Step>, BridgeError> {
    let Some(panel) = window.named(ABILITY_PANEL) else { return Ok(None) };
    let Some((spent, of)) = panel.named("AbilitySelectionValue").and_then(|v| v.text.as_deref()).and_then(count).filter(|(spent, of)| spent < of) else { return Ok(None) };
    let class = window.named("classInfo").and_then(|n| n.text.as_deref()).unwrap_or_default();
    for ability in favourites(class) {
        let row = panel.walk().into_iter().find(|n| n.kind == "Grid" && n.named("ShortText").and_then(|t| t.text.as_deref()) == Some(ability) && n.named("rightBtn").is_some());
        let Some(plus) = row.and_then(|r| r.named("rightBtn")).filter(|b| b.enabled == Some(true)) else { continue };
        log_info!(LOG, "a point of {ability} in the level-up screen ({spent} of {of} spent)");
        player.bridge.ui_act(&json!({ "click": { "id": plus.id } }))?;
        return Ok(Some(Step::Acted("spent an ability point".into())));
    }
    Ok(None)
}

/// The items of a list, in order (those its panel holds: a tab's own sub-tabs are not among them).
fn items(list: &Node) -> Vec<&Node> {
    list.walk().into_iter().find(|n| n.kind == "VirtualizingStackPanel").map(|panel| panel.children.iter().collect()).unwrap_or_default()
}

/// Where in `list` the item that holds `id` stands.
fn place(list: &Node, id: i64) -> Option<usize> {
    items(list).iter().position(|item| item.walk().iter().any(|n| n.id == id))
}

/// Takes a feat where the screen waits for one (its Accept stays greyed out until then): the feat tab is opened with
/// the mouse (from a few seconds into the show on: where the show takes no click, it is tried again every few seconds
/// until it ends) and the wanted feat chosen in the feats' list through the control's own method. The tab list's own
/// method opens the tab as far as its own state goes but builds none of its content: the feat tab picked through it
/// that way left a screen stuck for nine minutes, show and all.
fn feat(player: &mut Player, window: &Node) -> Result<Option<Step>, BridgeError> {
    let Some(tab) = window.named(FEAT_TAB) else { return Ok(None) };
    if accept(window).is_some() || open_choice(window).is_some() {
        return Ok(None);
    }
    let Some(list) = window.named(FEATS) else {
        let Some([x, y]) = tab.centre() else { return Ok(None) };
        if player.story.levels.tab_clicked.is_some_and(|t| t.elapsed() < TAB_BUILDS) {
            return Ok(Some(Step::Waited("the feat tab builds its list".into())));
        }
        player.story.levels.tab_clicked = Some(Instant::now());
        // (Whole numbers: the bridge takes no others for a place on the screen.)
        let (x, y) = (x.round() as i32, y.round() as i32);
        log_info!(LOG, "opening the feat tab of the level-up screen with a click at [{x}, {y}]");
        player.bridge.input(&json!([{ "move": [x - 8, y - 8] }, { "wait": 4 }, { "click": [x, y] }]))?;
        return Ok(Some(Step::Acted("opened the feat tab".into())));
    };
    let class = window.named("classInfo").and_then(|n| n.text.as_deref()).unwrap_or_default();
    let wanted = if MARTIAL.iter().any(|c| class.contains(c)) { MARTIAL_FEATS } else { CASTER_FEATS };
    let Some(row) = wanted.iter().find_map(|w| list.walk().into_iter().find(|n| n.text.as_deref() == Some(*w))) else {
        return Ok(None);
    };
    let Some(index) = place(list, row.id) else { return Ok(None) };
    // (Chosen already: what it asks for next is [`ability`]'s, or the screen's own.)
    if list.selected == Some(index as i64) {
        return Ok(None);
    }
    log_info!(LOG, "taking the feat {:?} in the level-up screen (the list has {:?} selected)", row.text.as_deref().unwrap_or_default(), list.selected);
    player.bridge.ui_act(&json!({ "select": { "id": list.id, "index": index } }))?;
    Ok(Some(Step::Acted("took a feat".into())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::lenient;
    use crate::bridge::ui::View;
    use serde_json::{json, Value};

    /// A level-up screen whose spells tab says `spells` and whose preparing tab says `prepared`.
    fn boxes(ticked: f64) -> Screen {
        let row = |id: i64, name: &str, mark: f64| {
            json!({"id": id, "type": "Grid", "rect": [0.0, 0.0, 298.0, 39.0], "children": [
                {"id": id + 1, "type": "Grid", "name": "checkBox", "rect": [29.0, f64::from(id as i32), 33.0, 39.0], "children": [{"id": id + 2, "type": "Image", "name": "check", "rect": [40.0, 0.0, mark, mark]}]},
                {"id": id + 3, "type": "TextBlock", "name": "text", "text": name}]})
        };
        Screen::new(vec![crate::base::lenient::model(&json!({"tree": {"id": 1, "type": "Grid", "children": [row(10, "Rally", 0.0), row(20, "Trip Attack", 0.0), row(30, "Parry", ticked)]}}))])
    }

    #[test]
    fn the_boxes_left_to_tick_are_found_with_their_middles() {
        let screen = boxes(20.0);
        let found = ticks(screen.walk()[0]);
        assert_eq!(found, vec![("Rally".to_string(), [45.5, 29.5], false), ("Trip Attack".to_string(), [45.5, 39.5], false), ("Parry".to_string(), [45.5, 49.5], true)]);
    }

    fn screen(spells: &str, prepared: &str) -> Screen {
        let text = |t: &str, name: &str| json!({"id": 9, "type": "TextBlock", "name": name, "text": t});
        let tree: Value = json!({"id": 1, "type": "ls.UIWidget", "name": "CharacterLevelUp", "children": [
            {"id": 2, "type": "ListBox", "name": "gameplayTabs", "selected": 0, "children": [
                {"id": 3, "type": "ListBoxItem", "children": [{"id": 4, "type": "StackPanel", "name": "mainTab", "children": [text("Wizard", "selection")]},
                    {"id": 5, "type": "ListBox", "name": "subTabsSpellsList", "selected": -1, "children": [text("Spells", "label"), text(spells, "selection")]}]},
                {"id": 6, "type": "ListBoxItem", "children": [{"id": 7, "type": "StackPanel", "name": "mainTab", "children": [text(prepared, "selection")]}]}
            ]}
        ]});
        let view: View = lenient::model(&json!({"view": 1, "tree": tree}));
        Screen::new(vec![view])
    }

    #[test]
    fn an_item_s_place_in_its_list_counts_the_lists_own_items_only() {
        let tree: Value = json!({"id": 1, "type": "ls.UIWidget", "name": "CharacterLevelUp", "children": [
            {"id": 2, "type": "ListBox", "name": "gameplayTabs", "children": [{"id": 3, "type": "VirtualizingStackPanel", "children": [
                {"id": 4, "type": "ListBoxItem", "children": [{"id": 5, "type": "ListBox", "children": [{"id": 6, "type": "VirtualizingStackPanel", "children": [
                    {"id": 7, "type": "ListBoxItem"}, {"id": 8, "type": "ListBoxItem"}]}]}]},
                {"id": 9, "type": "ListBoxItem", "name": "featTab", "children": [{"id": 10, "type": "TextBlock", "text": "Feat"}]}]}]}]});
        let view: View = lenient::model(&json!({"view": 1, "tree": tree}));
        let screen = Screen::new(vec![view]);
        let window = screen.widget("CharacterLevelUp").unwrap();
        let tabs = window.named("gameplayTabs").unwrap();
        assert_eq!(items(tabs).len(), 2, "the sub-tabs are not the list's");
        assert_eq!(place(tabs, 9), Some(1));
        assert_eq!(place(tabs, 10), Some(1), "an item holds what is in it");
        assert_eq!(place(tabs, 7), Some(0), "a sub-tab lies in the first");
        assert_eq!(place(tabs, 99), None);
    }

    #[test]
    fn each_class_puts_its_ability_points_where_it_lives() {
        assert_eq!(favourites("Level 6 Fighter")[0], "Strength");
        assert_eq!(favourites("Wizard (Evocation)")[0], "Intelligence");
        assert_eq!(favourites("Cleric")[0], "Wisdom");
        assert_eq!(favourites("Rogue")[0], "Dexterity");
        assert_eq!(favourites("Warlock")[0], "Charisma");
        assert_eq!(favourites("")[0], "Strength", "unknown: the martial's");
    }

    #[test]
    fn a_greyed_out_accept_takes_no_level() {
        let window = |enabled: bool| {
            let tree: Value = json!({"id": 1, "type": "ls.UIWidget", "name": "CharacterLevelUp", "children": [
                {"id": 2, "type": "ls.LSButton", "name": "finishLevelUpButton", "enabled": enabled, "children": [{"id": 3, "type": "TextBlock", "text": "Accept"}]}]});
            let view: View = lenient::model(&json!({"view": 1, "tree": tree}));
            Screen::new(vec![view])
        };
        assert_eq!(accept(window(false).widget("CharacterLevelUp").unwrap()), None);
        assert_eq!(accept(window(true).widget("CharacterLevelUp").unwrap()).map(|n| n.id), Some(2));
    }

    #[test]
    fn the_open_choice_is_found_in_the_tabs() {
        let choice = |s: &Screen| open_choice(s.widget("CharacterLevelUp").unwrap()).map(|(list, tab, missing)| (list.name.clone(), tab, missing));
        assert_eq!(choice(&screen("0/2", "6/6")), Some(("subTabsSpellsList".to_string(), 0, 2)));
        assert_eq!(choice(&screen("2/2", "6/7")), Some(("gameplayTabs".to_string(), 1, 1)));
        assert_eq!(choice(&screen("2/2", "8/8")), None);
        assert_eq!((count("1/3"), count("Wizard")), (Some((1, 3)), None));
    }
}
