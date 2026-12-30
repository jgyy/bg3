//! The path of its class a level asks for (a barbarian's third): the game proposes one, and the bot's wish is taken in its place on the screen's own tab.
//!
//! A barbarian goes the way of the Wildheart: its ritual of speaking with animals is a spell of its own, and the beasts of half the quests are only heard by whoever has one. (The game's
//! proposal is the Berserker. Until 2026-12-24 a party without the spell was handed it out of nothing: "no cheating this time", the user.)
//!
//! A rogue goes the way of the Thief: a second bonus action every turn, for the other hand's blow twice over, the bite, hiding or getting away, each of them a chance more for the sneak attack to
//! land. (The game's proposal is the Arcane Trickster, whose few spells hang on a mind Astarion has little of.)

use serde_json::json;

use super::{click_tab, items, title, LOG};
use crate::bridge::ui::Node;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{Player, Step};

/// The paths wished for: the class as the screen's title begins with it, and the path by its name.
const WISHED: [(&str, &str); 2] = [("Barbarian", "Wildheart"), ("Rogue", "Thief")];
/// The tab a path is chosen in, shown while a level asks for one.
const TAB: &str = "subClassTab";
/// The lists of the paths in it, by the screen's two looks.
const LISTS: [&str; 2] = ["SubclassesList", "SelectableSubClassesListBox"];
/// How many times a path is reached for in one level's screen before the game's own proposal is taken.
const TRIES: u32 = 8;

/// The path wished for by whoever the screen `window` is of, where it asks for one and shows another as chosen.
fn wished(window: &Node) -> Option<&'static str> {
    let of = title(window)?;
    let (_, path) = WISHED.iter().find(|(class, _)| of.starts_with(class))?;
    let chosen = window.named(TAB)?.named("selection")?.text.as_deref()?.trim();
    (!chosen.is_empty() && !chosen.eq_ignore_ascii_case(path)).then_some(*path)
}

/// Whether another path is wished for than the screen `window` shows as chosen.
pub(super) fn asked(window: &Node) -> bool {
    wished(window).is_some()
}

/// The list the paths stand in once their tab is open, and the place of `path` in it. (The summary the screen opens with has the same names in a row of pictures, which is no list to
/// choose from.)
fn offered<'a>(window: &'a Node, path: &str) -> Option<(&'a Node, usize)> {
    let list = LISTS.iter().flat_map(|name| window.all_named(name)).find(|n| n.kind == "ListBox")?;
    let tiles = list.walk().into_iter().find(|n| n.kind.ends_with("Panel")).map(|panel| panel.children.iter().collect()).unwrap_or_else(|| items(list));
    tiles.iter().position(|tile| tile.texts().iter().any(|t| t.trim().eq_ignore_ascii_case(path))).map(|at| (list, at))
}

/// Takes the path wished for where the level asks for one: its tab is opened, then its tile chosen. The step, or None when there is none to take.
pub(super) fn choose(player: &mut Player, window: &Node) -> Result<Option<Step>, BridgeError> {
    let Some(path) = wished(window).filter(|_| player.story.levels.paths < TRIES) else { return Ok(None) };
    if let Some((list, at)) = offered(window, path) {
        player.story.levels.paths += 1;
        log_info!(LOG, "the path of the {path} is chosen in the level-up screen");
        player.bridge.ui_act(&json!({ "select": { "id": list.id, "index": at } }))?;
        return Ok(Some(Step::Acted("chose a path of the class".into())));
    }
    let Some(at) = window.named(TAB).and_then(|tab| tab.named("mainTab").unwrap_or(tab).centre()) else { return Ok(None) };
    let step = click_tab(player, at, "the tab of the class's paths")?;
    if matches!(step, Step::Acted(_)) {
        player.story.levels.paths += 1;
    }
    Ok(Some(step))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::lenient;
    use crate::bridge::ui::Screen;

    /// A level-up screen of `class` whose tab of paths tells `chosen`, with the tab's list open where `open`.
    fn screen(class: &str, chosen: &str, open: bool) -> Screen {
        let tile = |id: i64, name: &str| json!({"id": id, "type": "ListBoxItem", "children": [{"id": id + 1, "type": "TextBlock", "name": "label", "text": name}]});
        let (kind, panel) = if open { ("ListBox", "WrapPanel") } else { ("ItemsControl", "StackPanel") };
        Screen::new(vec![lenient::model(&json!({"tree": {"id": 1, "type": "ls.UIWidget", "name": "CharacterLevelUp", "children": [
            {"id": 2, "type": "TextBlock", "name": "ClassText", "text": class},
            {"id": 3, "type": "ListBoxItem", "name": "subClassTab", "children": [{"id": 4, "type": "TextBlock", "name": "selection", "text": chosen}]},
            {"id": 5, "type": kind, "name": "SubclassesList", "children": [{"id": 6, "type": panel, "children": [tile(10, "Berserker"), tile(20, "Wildheart"), tile(30, "Wild Magic")]}]}]}}))])
    }

    #[test]
    fn a_barbarian_goes_the_way_of_the_wildheart() {
        let proposed = screen("Barbarian Lv 3", "Berserker", true);
        let window = proposed.walk()[0];
        assert_eq!(wished(window), Some("Wildheart"));
        assert_eq!(offered(window, "Wildheart").map(|(list, at)| (list.id, at)), Some((5, 1)));
    }

    #[test]
    fn the_path_chosen_or_another_class_asks_for_nothing() {
        assert_eq!(wished(screen("Barbarian Lv 3", "Wildheart", true).walk()[0]), None);
        assert_eq!(wished(screen("Barbarian Lv 4", "", false).walk()[0]), None, "no path is asked for");
        assert_eq!(wished(screen("Fighter Lv 3", "Battle Master", true).walk()[0]), None);
        assert_eq!(wished(screen("Rogue Lv 3", "Arcane Trickster", true).walk()[0]), Some("Thief"));
    }

    #[test]
    fn the_summary_s_row_of_pictures_is_no_list() {
        assert_eq!(offered(screen("Barbarian Lv 3", "Berserker", false).walk()[0], "Wildheart").map(|(list, _)| list.id), None);
    }
}
