//! Alchemy, through the game's own Alchemy panel as a player brews: now and then, out of fights and talks, where the host's
//! pouch holds enough ingredients for a few extracts ([`WORTH_OPENING`]), the panel is opened (its key), every ingredient the party carries is turned into extracts ("Extract All Ingredients"), and every
//! recipe the party knows is brewed for as long as the extracts last, the healing potions first, then the potions,
//! elixirs, grenades and coatings in the panel's order (each recipe picked in its list, then "Craft Item" pressed until
//! it can make no more). The panel fills a recipe's other extract itself ("Any Suspension"), and what is brewed goes to
//! the selected character's pack (the healing potions are handed round from there, `super::pack`).
//!
//! The recipes come with the books the party reads and the ingredients it picks up (`GLO_Alchemy.txt`); a party that
//! carried forty-three ingredients and brewed nothing went into its fights with one healing potion.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{Player, Step};
use crate::bridge::ui::{Node, Screen};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.alchemy");

/// How often the panel is opened to brew, at the most.
const EVERY: Duration = Duration::from_secs(15 * 60);
/// How often the pouch is looked into for something to brew from.
const LOOK_EVERY: Duration = Duration::from_secs(3 * 60);
/// How many of one ingredient the game makes an extract of.
const EXTRACTS: i64 = 3;
/// How many extracts there are to be made for the panel to be opened: brewing stands the party for eight seconds, whether one potion comes of it or six.
const WORTH_OPENING: i64 = 3;
/// What the name of the pouch the ingredients go into holds, and what the stat names of the extracts in it start with.
const POUCH: (&str, &str) = ("AlchemyPouch", "ALCH_Extract");
/// The key that opens and closes the Alchemy panel (the game's `UIToggleAlchemy`).
const KEY: &str = "h";
/// The panel, inside the party's character panel.
const PANEL: &str = "AlchemyPanel";
/// The widget the panel lives in.
const WIDGET: &str = "CharacterPanel";
/// How long the panel is given to open, or to answer a click.
const PATIENCE: Duration = Duration::from_secs(5);
/// How long between two clicks in the panel (its crafting plays a moment).
const PACE: Duration = Duration::from_millis(900);
/// How long after a click that makes nothing: a list opened, a filter ticked, a recipe picked. (Every one of them was waited out as a brewing is, and one elixir stood the party 7.5 seconds,
/// 2026-12-28.)
const QUICK: Duration = Duration::from_millis(250);
/// The most items of one recipe brewed in one opening (a recipe the panel keeps offering is not pressed for ever).
const MOST_OF_ONE: u32 = 12;
/// The recipe lists brewed from, in order.
const GROUPS: [&str; 4] = ["PotionsList", "ElixirsList", "GrenadesList", "CoatingsList"];
/// What a recipe's name starts with to be brewed before all others.
const FIRST: &str = "Potion of Healing";
/// Other windows the panel is never opened over.
const BUSY: [&str; 7] = ["Dialogue", "Dialog_box", "Trade", crate::play::story::upkeep::camp::CHEST_PANEL, "LevelUp", "Book", "Reward"];

/// How far the alchemy has come.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Stage {
    /// nothing under way
    #[default]
    Idle,
    /// the panel's key was pressed then
    Opening(Instant),
    /// the panel is up: extracts and recipes are seen to
    Brewing,
    /// the panel's key was pressed to close it then
    Closing(Instant),
}

/// What the alchemy remembers.
#[derive(Debug, Clone, Default)]
pub struct Alchemy {
    /// how far it has come
    stage: Stage,
    /// when the panel was last opened
    opened: Option<Instant>,
    /// when the pouch was last looked into
    looked: Option<Instant>,
    /// when something was last clicked in it
    clicked: Option<Instant>,
    /// whether that click makes something: the panel plays a moment
    makes_now: bool,
    /// the recipe being brewed (its name) and how many were pressed for
    recipe: Option<(String, u32)>,
    /// the recipes done with in this opening
    done: Vec<String>,
    /// whether the ingredients were extracted in this opening
    extracted: bool,
    /// how many extracts the pouch was counted to make as the panel was opened
    makes: i64,
    /// how many it was counted to make when the panel then made none (two plants of one name are not always one ingredient to it: a poppy and two stalks of
    /// mergrass opened it time after time, 2026-12-28)
    vain: i64,
    /// whether the list was filtered to what can be brewed in this opening
    filtered: bool,
    /// the groups opened in this opening
    expanded: Vec<&'static str>,
    /// how many items were brewed in this opening
    brewed: u32,
}

/// How many extracts can be made of the things in a pouch (each by its stat name, with how many), of [`EXTRACTS`] of one ingredient each.
fn extracts(things: &[(String, i64)]) -> i64 {
    let mut held: BTreeMap<&str, i64> = BTreeMap::new();
    for (stat, count) in things.iter().filter(|(stat, _)| !stat.is_empty() && !stat.starts_with(POUCH.1)) {
        *held.entry(stat).or_default() += count;
    }
    held.values().map(|count| count / EXTRACTS).sum()
}

/// How many extracts what the host's pouch holds would make. (The panel opened at every start of the bot and every
/// quarter of an hour brewed nothing ninety-seven times of a hundred and fourteen.)
fn to_brew(player: &Player, host: &str) -> Result<i64, BridgeError> {
    let mut things = Vec::new();
    for pouch in player.bridge.inventory(host)?.iter().filter(|item| item.contains(POUCH.0)) {
        let held = player.bridge.inventory(pouch)?;
        let asks: Vec<Value> = held.iter().flat_map(|i| [json!({ "query": "GetStatString", "args": [i, null] }), json!({ "query": "GetStackAmount", "args": [i, null, null] })]).collect();
        let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)? };
        for pair in answers.chunks(2) {
            let stat = pair[0].pointer("/args/1").and_then(Value::as_str).unwrap_or_default().to_string();
            let count = ["/args/1", "/args/2"].iter().filter_map(|at| pair.get(1)?.pointer(at)?.as_i64()).max().unwrap_or(1);
            things.push((stat, count));
        }
    }
    Ok(extracts(&things))
}

/// The step of the alchemy, if one is under way or due; None otherwise.
pub fn step(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    let panel = screen.widget(WIDGET).and_then(|w| w.named(PANEL)).cloned();
    match player.alchemy.stage {
        Stage::Idle => {
            let due = player.alchemy.opened.is_none_or(|t| t.elapsed() >= EVERY) && player.alchemy.looked.is_none_or(|t| t.elapsed() >= LOOK_EVERY);
            let free = !player.state.in_combat() && !player.state.in_dialog() && !BUSY.iter().any(|w| screen.has_widget(w)) && screen.has_widget("HotBar");
            // (Nor while the map opens, the screen fades in or the game saves: a key pressed then is lost, or another's. The
            // panel's key, pressed a step after the map's, opened nothing: the panel was waited on for five seconds, and left
            // for a quarter of an hour.)
            let deaf = player.story.waypoints.busy() || super::menus::faded(screen) || player.saved_at.is_some_and(|t| t.elapsed() < super::story::waypoint::AFTER_SAVE);
            if !due || !free || deaf || panel.is_some() {
                return Ok(None);
            }
            // (Asked of the game too: a bot started again in a fight knows of it only once a turn comes.)
            let host = player.story.host.clone().unwrap_or_default();
            if host.is_empty() || player.bridge.is("IsInCombat", &host)? {
                return Ok(None);
            }
            player.alchemy.looked = Some(Instant::now());
            let (makes, vain) = (to_brew(player, &host)?, player.alchemy.vain);
            if makes - vain < WORTH_OPENING {
                return Ok(None);
            }
            log_info!(LOG, "opening the Alchemy panel to brew");
            player.alchemy = Alchemy { stage: Stage::Opening(Instant::now()), opened: Some(Instant::now()), makes, vain, ..Alchemy::default() };
            player.bridge.input(&json!([{ "key": KEY }]))?;
            Ok(Some(Step::Acted("opened the Alchemy panel".into())))
        }
        Stage::Opening(since) => match panel {
            Some(_) => {
                player.alchemy.stage = Stage::Brewing;
                Ok(Some(Step::Waited("the Alchemy panel is up".into())))
            }
            None if since.elapsed() < PATIENCE => Ok(Some(Step::Waited("the Alchemy panel opens".into()))),
            None => {
                log_info!(LOG, "the Alchemy panel did not open: left for later");
                player.alchemy.stage = Stage::Idle;
                Ok(None)
            }
        },
        Stage::Brewing => {
            let Some(panel) = panel else {
                player.alchemy.stage = Stage::Idle;
                return Ok(None);
            };
            if player.state.in_combat() {
                return close(player, "a fight broke out");
            }
            if player.alchemy.clicked.is_some_and(|t| t.elapsed() < if player.alchemy.makes_now { PACE } else { QUICK }) {
                return Ok(Some(Step::Waited("the Alchemy panel works".into())));
            }
            brew(player, &panel)
        }
        Stage::Closing(since) => {
            if panel.is_none() {
                player.alchemy.stage = Stage::Idle;
                return Ok(None);
            }
            if since.elapsed() >= PATIENCE {
                player.alchemy.stage = Stage::Closing(Instant::now());
                player.bridge.input(&json!([{ "key": KEY }]))?;
            }
            Ok(Some(Step::Waited("the Alchemy panel closes".into())))
        }
    }
}

/// The next thing done in the open panel: the ingredients extracted, a group of recipes opened, a recipe picked, an item
/// brewed; with nothing left, the panel closed.
fn brew(player: &mut Player, panel: &Node) -> Result<Option<Step>, BridgeError> {
    let click = |player: &mut Player, id: i64| -> Result<(), BridgeError> {
        player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
        player.alchemy.clicked = Some(Instant::now());
        player.alchemy.makes_now = false;
        Ok(())
    };
    // (What a click brings up may take longer to come than the pause after it: nothing is taken for missing before a brewing's time is over.)
    let may_come = player.alchemy.clicked.is_some_and(|t| t.elapsed() < PACE);
    if !player.alchemy.extracted {
        player.alchemy.extracted = true;
        if let Some(extract) = panel.named("ExtractAllIngredients").filter(|b| b.enabled != Some(false)) {
            let count = extract.texts().iter().find_map(|t| counted(t)).unwrap_or(0);
            if count > 0 {
                log_info!(LOG, "extracting all {count} ingredients");
                player.alchemy.vain = 0;
                click(player, extract.id)?;
                player.alchemy.makes_now = true;
                return Ok(Some(Step::Acted("extracted the ingredients".into())));
            }
        }
        player.alchemy.vain = player.alchemy.makes;
    }
    // (Only what can be brewed now is listed: the panel's own filter, ticked as a player ticks it.)
    if !player.alchemy.filtered {
        player.alchemy.filtered = true;
        if let Some(filter) = panel.named("AvailableRecipesButton").filter(|b| b.checked_raw.len() == 2 && !b.checked()) {
            click(player, filter.id)?;
            return Ok(Some(Step::Acted("listed only what can be brewed".into())));
        }
    }
    // (Each group's list of recipes is opened once: its toggle closes it again.)
    for group in GROUPS {
        if player.alchemy.expanded.contains(&group) {
            continue;
        }
        player.alchemy.expanded.push(group);
        let Some(node) = panel.named(group) else { continue };
        if node.named("RecipesList").is_none() {
            if let Some(toggle) = node.named("ExpandToggle") {
                click(player, toggle.id)?;
                return Ok(Some(Step::Acted(format!("opened the recipes of {group}"))));
            }
        }
    }
    // The recipe under way: brewed again while the panel says it can make more.
    if let Some((name, pressed)) = player.alchemy.recipe.clone() {
        let more = panel.named("CraftAllItemsButton").map(|b| b.texts().iter().find_map(|t| counted(t)).unwrap_or(0)).unwrap_or(0);
        let craft = panel.named("ExtractCraftingButton").filter(|b| b.enabled != Some(false));
        match craft {
            Some(button) if more > 0 && pressed < MOST_OF_ONE => {
                click(player, button.id)?;
                player.alchemy.makes_now = true;
                player.alchemy.recipe = Some((name.clone(), pressed + 1));
                player.alchemy.brewed += 1;
                return Ok(Some(Step::Acted(format!("brewed {name}"))));
            }
            _ if pressed == 0 && may_come => return Ok(Some(Step::Waited("the Alchemy panel works".into()))),
            _ => {
                if pressed > 0 {
                    log_info!(LOG, "brewed {pressed} of {name}");
                }
                player.alchemy.done.push(name);
                player.alchemy.recipe = None;
            }
        }
    }
    // The next recipe: the healing potions first, then the others in the panel's order.
    let mut entries: Vec<(String, i64)> = Vec::new();
    for group in GROUPS {
        let Some(list) = panel.named(group).and_then(|g| g.named("RecipesList")) else { continue };
        for entry in list.all_named("RecipeEntryRoot") {
            let name = entry.named("Name").and_then(|n| n.text.clone()).unwrap_or_default();
            if let Some(button) = entry.walk().into_iter().find(|n| n.is_button()) {
                if !name.is_empty() && !player.alchemy.done.contains(&name) {
                    entries.push((name, button.id));
                }
            }
        }
    }
    entries.sort_by_key(|(name, _)| !name.starts_with(FIRST));
    if let Some((name, id)) = entries.into_iter().next() {
        click(player, id)?;
        player.alchemy.recipe = Some((name.clone(), 0));
        return Ok(Some(Step::Acted(format!("picked the recipe {name}"))));
    }
    if may_come {
        return Ok(Some(Step::Waited("the Alchemy panel works".into())));
    }
    let brewed = player.alchemy.brewed;
    close(player, &format!("{brewed} items brewed"))
}

/// Closes the panel.
fn close(player: &mut Player, why: &str) -> Result<Option<Step>, BridgeError> {
    log_info!(LOG, "closing the Alchemy panel ({why})");
    player.alchemy.stage = Stage::Closing(Instant::now());
    player.bridge.input(&json!([{ "key": KEY }]))?;
    Ok(Some(Step::Acted("closed the Alchemy panel".into())))
}

/// The number in brackets at the end of a button's text: "Craft All Items (3)", "Extract All Ingredients (43)".
fn counted(text: &str) -> Option<i64> {
    let open = text.rfind('(')?;
    text[open + 1..].trim_end_matches(')').trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_extract_is_made_of_three_of_an_ingredient() {
        let things = |list: &[(&str, i64)]| list.iter().map(|(stat, count)| (stat.to_string(), *count)).collect::<Vec<_>>();
        assert_eq!(extracts(&things(&[("CONS_Herbs_Balsam", 2), ("ALCH_Ingredient_Part_WorgFang", 1)])), 0, "what was left over of the last brewing");
        assert_eq!(extracts(&things(&[("CONS_Herbs_Balsam", 2), ("CONS_Herbs_Balsam", 1), ("CONS_Herbs_Mergrass", 7)])), 3, "in two stacks");
        assert_eq!(extracts(&things(&[("ALCH_Extract_SwarmingToadstool", 4), ("", 9)])), 0, "extracts are brewed from as they are made");
    }

    #[test]
    fn a_button_tells_how_many_in_brackets() {
        assert_eq!(counted("Extract All Ingredients (43)"), Some(43));
        assert_eq!(counted("Craft All Items (1)"), Some(1));
        assert_eq!(counted("Craft Item"), None);
    }
}
