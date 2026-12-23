//! Character creation to order: the race, subrace, class, subclass, background and name asked for with
//! `run --new-game`, picked tab by tab by the labels on screen; whatever the creation screen then still asks (abilities,
//! spells to prepare) is filled with the game's own recommendation, and the default flow proceeds from there.
//!
//! The element names are the creation screen's own (its XAML, `Mods/MainUI/GUI/Pages/CharacterCreation.xaml`); which
//! race, class and background there are comes from the game's data. Run live on 2026-12-23 (the Dark Urge as a warlock).

use serde::{Deserialize, Serialize};

use super::Act;
use crate::bridge::ui::{Node, Screen};
use crate::log_warning;
use crate::logging::Logger;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.creation");

/// The character asked for; what is None is left as the game proposes it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Character {
    /// origin, as the origin lists name it (a companion's origin fixes everything else)
    pub(crate) origin: Option<String>,
    /// race, as the race list names it
    pub(crate) race: Option<String>,
    /// subrace, as the subrace list names it (a dragonborn's colour alone)
    pub(crate) subrace: Option<String>,
    /// class
    pub(crate) class: Option<String>,
    /// the subclass chosen at the first level (clerics, paladins, sorcerers and warlocks have one then)
    pub(crate) subclass: Option<String>,
    /// background
    pub(crate) background: Option<String>,
    /// name
    pub(crate) name: Option<String>,
}

/// The origins, each with other words for it.
const ORIGINS: [(&str, &[&str]); 8] =
    [("Custom", &["tav"]), ("The Dark Urge", &["dark urge", "durge"]), ("Astarion", &[]), ("Gale", &[]), ("Karlach", &[]), ("Lae'zel", &["laezel"]), ("Shadowheart", &[]), ("Wyll", &[])];
/// The preset origins in the order the creation screen lays them out: their tiles bear no name it reads (`[ForceUpdate]`), and are
/// picked by their place, the origin tab's own word telling whether it was the one (read off the screen of 2026-12-17 by the widths
/// of the names under the tiles).
const PRESET_ORDER: [&str; 7] = ["Astarion", "Lae'zel", "Gale", "Shadowheart", "Wyll", "Karlach", "The Dark Urge"];
/// The origins that leave the race, the class and the rest to the player.
const FREE_ORIGINS: [&str; 2] = ["Custom", "The Dark Urge"];
/// The origins of the list of one's own (the presets' list holds the rest).
const CUSTOM_ORIGINS: [&str; 1] = ["Custom"];

/// The races, each with its subraces (none for those without).
const RACES: [(&str, &[&str]); 11] = [
    ("Elf", &["High Elf", "Wood Elf"]),
    ("Tiefling", &["Asmodeus Tiefling", "Mephistopheles Tiefling", "Zariel Tiefling"]),
    ("Drow", &["Lolth-Sworn Drow", "Seldarine Drow"]),
    ("Human", &[]),
    ("Githyanki", &[]),
    ("Dwarf", &["Gold Dwarf", "Shield Dwarf", "Duergar"]),
    ("Half-Elf", &["High Half-Elf", "Wood Half-Elf", "Drow Half-Elf"]),
    ("Halfling", &["Lightfoot Halfling", "Strongheart Halfling"]),
    ("Gnome", &["Rock Gnome", "Forest Gnome", "Deep Gnome"]),
    ("Dragonborn", &["Black", "Blue", "Brass", "Bronze", "Copper", "Gold", "Green", "Red", "Silver", "White"]),
    ("Half-Orc", &[]),
];

/// The classes, each with the subclasses chosen at the first level (none where it comes later).
const CLASSES: [(&str, &[&str]); 12] = [
    ("Barbarian", &[]),
    ("Bard", &[]),
    ("Cleric", &["Death", "Knowledge", "Life", "Light", "Nature", "Tempest", "Trickery", "War"]),
    ("Druid", &[]),
    ("Fighter", &[]),
    ("Monk", &[]),
    ("Paladin", &["Oath of the Ancients", "Oath of Devotion", "Oath of Vengeance", "Oath of the Crown"]),
    ("Ranger", &[]),
    ("Rogue", &[]),
    ("Sorcerer", &["Draconic Bloodline", "Shadow Magic", "Storm Sorcery", "Wild Magic"]),
    ("Warlock", &["The Archfey", "The Fiend", "The Great Old One", "The Hexblade"]),
    ("Wizard", &[]),
];

/// The backgrounds.
const BACKGROUNDS: [&str; 11] = ["Acolyte", "Charlatan", "Criminal", "Entertainer", "Folk Hero", "Guild Artisan", "Noble", "Outlander", "Sage", "Soldier", "Urchin"];

/// The origin tab, and the lists its choices stand in.
const ORIGIN_TAB: i64 = 0;
/// Those lists.
const ORIGIN_LISTS: [&str; 2] = ["presetOrigins", "customOrigins"];
/// The creation screen's tabs the bot picks on, by their place in its list of tabs, and each one's list.
const RACE_TAB: (i64, &str) = (1, "raceListBox");
/// The subrace tab.
const SUBRACE_TAB: (i64, &str) = (2, "subraceListBox");
/// The class tab.
const CLASS_TAB: (i64, &str) = (3, "classList");
/// The subclass tab.
const SUBCLASS_TAB: (i64, &str) = (4, "SubclassesList");
/// The deity tab (clerics).
const DEITY_TAB: (i64, &str) = (5, "deityListBox");
/// The background tab.
const BACKGROUND_TAB: (i64, &str) = (6, "backgroundListBox");
/// The ability scores' tab.
const ABILITY_TAB: i64 = 7;
/// The tabs by their elements' names, each with its place in the list of tabs. (A tab the character has no use for, a deity's for whoever is no cleric, is
/// not laid out at all: counted by the ones in sight, the background was looked for a place too early.)
const TAB_NAMES: [(&str, i64); 7] = [
    ("originTab", ORIGIN_TAB),
    ("raceTab", RACE_TAB.0),
    ("subRaceTab", SUBRACE_TAB.0),
    ("classTab", CLASS_TAB.0),
    ("subClassTab", SUBCLASS_TAB.0),
    ("backgroundTab", BACKGROUND_TAB.0),
    ("abilityTab", ABILITY_TAB),
];
/// The buttons that take up a spell offered.
const TAKE_SPELL: [&str; 2] = ["SelectAvailableSpell", "SelectSelectableSpell"];

/// The name in `all` that `wanted` means, case and spaces aside.
fn named<'a>(all: impl IntoIterator<Item = &'a str>, wanted: &str) -> Option<&'a str> {
    let plain = |s: &str| s.to_lowercase().replace([' ', '-', '_', '\''], "");
    all.into_iter().find(|n| plain(n) == plain(wanted))
}

impl Character {
    /// Whether nothing is asked for.
    pub(crate) fn is_default(&self) -> bool {
        *self == Character::default()
    }

    /// The character with its names written as the creation screen writes them; what is wrong where one is not known
    /// or does not go with the others.
    pub(crate) fn checked(mut self) -> Result<Character, String> {
        let known = |all: &[&str]| all.join(", ");
        if let Some(origin) = &self.origin {
            let found = ORIGINS.iter().find(|o| named(std::iter::once(o.0).chain(o.1.iter().copied()), origin).is_some());
            let name = found.ok_or_else(|| format!("no origin {origin:?}; there are: {}", known(&ORIGINS.map(|o| o.0))))?.0;
            let fixed = [&self.race, &self.subrace, &self.class, &self.subclass, &self.background, &self.name];
            if !FREE_ORIGINS.contains(&name) && fixed.iter().any(|f| f.is_some()) {
                return Err(format!("{name} comes with its own race, class, background and name: leave those out"));
            }
            self.origin = Some(name.to_string());
        }
        if let Some(race) = &self.race {
            let name = named(RACES.iter().map(|r| r.0), race).ok_or_else(|| format!("no race {race:?}; there are: {}", known(&RACES.map(|r| r.0))))?;
            self.race = Some(name.to_string());
        }
        if let Some(subrace) = &self.subrace {
            let race = self.race.as_deref().ok_or("a subrace needs its race (--race)")?;
            let subraces = RACES.iter().find(|r| r.0 == race).map_or(&[][..], |r| r.1);
            let name = named(subraces.iter().copied(), subrace).ok_or_else(|| format!("{race} has no subrace {subrace:?}; there are: {}", known(subraces)))?;
            self.subrace = Some(name.to_string());
        }
        if let Some(class) = &self.class {
            let name = named(CLASSES.iter().map(|c| c.0), class).ok_or_else(|| format!("no class {class:?}; there are: {}", known(&CLASSES.map(|c| c.0))))?;
            self.class = Some(name.to_string());
        }
        if let Some(subclass) = &self.subclass {
            let class = self.class.as_deref().ok_or("a subclass needs its class (--class)")?;
            let subclasses = CLASSES.iter().find(|c| c.0 == class).map_or(&[][..], |c| c.1);
            if subclasses.is_empty() {
                return Err(format!("{class} chooses its subclass later, at a level-up, not at creation"));
            }
            let name = named(subclasses.iter().copied(), subclass).ok_or_else(|| format!("{class} has no subclass {subclass:?}; there are: {}", known(subclasses)))?;
            self.subclass = Some(name.to_string());
        }
        if let Some(background) = &self.background {
            let name = named(BACKGROUNDS, background).ok_or_else(|| format!("no background {background:?}; there are: {}", known(&BACKGROUNDS)))?;
            self.background = Some(name.to_string());
        }
        if self.name.as_ref().is_some_and(|n| n.trim().is_empty() || n.chars().count() > 20) {
            return Err("a name has 1 to 20 characters".into());
        }
        Ok(self)
    }
}

/// The text of the first element named `name` under `node`.
fn text_of<'a>(node: &'a Node, name: &str) -> Option<&'a str> {
    node.walk().into_iter().find(|n| n.name == name).and_then(|n| n.texts().first().copied())
}

/// The items of a list, in order (the creation screen's grids lay all of theirs out). The tabs are items by their kind; the tiles of the other lists are
/// borders named so. (With the first alone looked for, the class list held nothing, and the bot went to and fro between two tabs, 2026-12-23.)
fn items(list: &Node) -> Vec<&Node> {
    let of = |tell: fn(&Node) -> bool| list.walk().into_iter().filter(|n| tell(n)).collect::<Vec<_>>();
    let tabs = of(|n| n.kind.ends_with("ListBoxItem"));
    if tabs.is_empty() {
        of(|n| n.kind.ends_with("Border") && n.name == "Border")
    } else {
        tabs
    }
}

/// The place of a tab in the list of tabs, by its name, else by where it stands among those laid out.
fn place_of(tab: &Node, nth: usize) -> i64 {
    TAB_NAMES.iter().find(|(name, _)| *name == tab.name).map_or(nth as i64, |(_, at)| *at)
}

/// What the tab at this place says is chosen (nothing where it is not laid out).
fn chosen_in(tabs: &Node, place: i64) -> &str {
    items(tabs).into_iter().enumerate().find(|(nth, tab)| place_of(tab, *nth) == place).and_then(|(_, tab)| text_of(tab, "selection")).unwrap_or_default()
}

/// Whether a tab or a tile that says `shown` means `want`: the same name, or one holding the other ("Life Domain" and "Life", "The Fiend" and "Fiend").
fn means(shown: &str, want: &str) -> bool {
    let (shown, want) = (shown.to_lowercase(), want.to_lowercase());
    named([shown.as_str()], &want).is_some() || !shown.is_empty() && (shown.starts_with(&want) || want.ends_with(&shown))
}

/// The one thing to do on the creation screen for the character asked for; None where the screen's default flow goes
/// on (nothing left to pick, a later page, a pop-up over it).
pub(crate) fn step(screen: &Screen, wanted: &Character) -> Option<Act> {
    let w = screen.widget("CharacterCreation")?;
    // (A question over it first (whether to reset the tutorials: not): it was left open while the origin was looked for, 2026-12-17.)
    let asked = |w: &Node| w.walk().into_iter().any(|n| n.is_button() && n.name == "Btn");
    if asked(w) || screen.widget("Dialog_box").is_some_and(asked) {
        return None;
    }
    if let Some(name) = &wanted.name {
        let on_naming = w.walk().into_iter().any(|n| n.name == "namingToCompanion");
        let field = w.walk().into_iter().find(|n| n.name == "characterName" && n.kind.ends_with("TextBox"));
        if let Some(field) = field.filter(|f| on_naming && !f.texts().contains(&name.as_str())) {
            return Some(Act::Type { id: field.id, text: name.clone(), why: "naming the character" });
        }
    }
    let tabs = w.named("gameplayTabs")?;
    if let Some(act) = wanted.origin.as_deref().and_then(|origin| pick_origin(w, tabs, origin)) {
        return Some(act);
    }
    let wishes = [(RACE_TAB, &wanted.race), (SUBRACE_TAB, &wanted.subrace), (CLASS_TAB, &wanted.class), (SUBCLASS_TAB, &wanted.subclass), (BACKGROUND_TAB, &wanted.background)];
    for ((index, list), want) in wishes {
        let Some(want) = want else { continue };
        if means(chosen_in(tabs, index), want) {
            continue;
        }
        if tabs.selected != Some(index) {
            return Some(Act::Select { id: tabs.id, index, why: "opening a tab of the character's creation" });
        }
        let Some(list) = w.named(list) else { return Some(Act::Wait { why: "the creation tab is opening" }) };
        let labels: Vec<String> = items(list).iter().map(|i| text_of(i, "label").or_else(|| i.texts().first().copied()).unwrap_or_default().to_string()).collect();
        let exact = labels.iter().position(|l| named([l.as_str()], want).is_some());
        match exact.or_else(|| labels.iter().position(|l| means(l, want))) {
            Some(i) if list.selected != Some(i as i64) => return Some(Act::Select { id: list.id, index: i as i64, why: "choosing what was asked for the character" }),
            // (The tab says so a moment later.)
            Some(_) => return Some(Act::Wait { why: "the choice is being taken up" }),
            None if labels.is_empty() => return Some(Act::Wait { why: "the creation tab is opening" }),
            // (What comes after it goes by it, a subclass by its class: none of it is gone on to, or the two tabs are opened in turn for good.)
            None => {
                log_warning!(LOG, "the creation screen offers no {want:?} (it offers {labels:?}): the rest is left as proposed");
                break;
            }
        }
    }
    complete(w, tabs)
}

/// The one thing to do for the origin `want` to be the one chosen; None once it is (or the screen offers none such). The
/// companions' tiles are portraits that may bear no name: those are gone through one after another until the tab says the
/// one wanted is chosen.
fn pick_origin(w: &Node, tabs: &Node, want: &str) -> Option<Act> {
    let chosen = chosen_in(tabs, ORIGIN_TAB);
    if named([chosen], want).is_some() {
        return None;
    }
    if tabs.selected != Some(ORIGIN_TAB) {
        return Some(Act::Select { id: tabs.id, index: ORIGIN_TAB, why: "opening the origins" });
    }
    let lists: Vec<&Node> = ORIGIN_LISTS.iter().filter_map(|name| w.named(name)).collect();
    for list in &lists {
        let at = items(list).iter().position(|i| text_of(i, "label").or_else(|| i.texts().first().copied()).is_some_and(|l| named([l], want).is_some()));
        if let Some(at) = at.map(|at| at as i64).filter(|at| list.selected != Some(*at)) {
            return Some(Act::Select { id: list.id, index: at, why: "choosing the origin asked for" });
        }
    }
    // (By its place among the presets, where the tiles bear no name: the one the order says first, then on from it, until the tab says
    // it is the one. The lists not laid out yet are waited for: gone on with the default hero then, the bot played Tav where Wyll was
    // asked for, 2026-12-17.)
    let Some(presets) = w.named("presetOrigins") else { return Some(Act::Wait { why: "the origins are being laid out" }) };
    let guess = PRESET_ORDER.iter().position(|o| named([*o], want).is_some()).map_or(0, |at| at as i64);
    let count = presets.count.unwrap_or(0).max(items(presets).len() as i64);
    if CUSTOM_ORIGINS.iter().any(|o| named([*o], want).is_some()) {
        if let Some(custom) = w.named("customOrigins").filter(|c| c.selected != Some(0)) {
            return Some(Act::Select { id: custom.id, index: 0, why: "choosing the origin asked for" });
        }
    } else {
        let next = match presets.selected {
            Some(at) if at >= guess => at + 1,
            _ => guess,
        };
        if next < count {
            return Some(Act::Select { id: presets.id, index: next, why: "choosing the origin asked for" });
        }
    }
    // (What the screen shows, for the picking to be taught it: never gone on with another hero than the one asked for.)
    let shown: Vec<String> = lists.iter().flat_map(|l| items(l)).map(|i| format!("{:?}", i.walk().into_iter().flat_map(|n| n.texts()).collect::<Vec<_>>())).collect();
    log_warning!(LOG, "the creation screen shows no origin {want:?} (the tab says {chosen:?}; the lists hold {shown:?}): waiting");
    Some(Act::Wait { why: "the origin asked for is not found on the creation screen" })
}

/// Fills a tab still pending with the game's own recommendation; None when none is.
fn complete(w: &Node, tabs: &Node) -> Option<Act> {
    let pending = items(tabs).into_iter().enumerate().find(|(_, t)| t.walk().into_iter().any(|n| n.name == "cross")).map(|(nth, t)| place_of(t, nth))?;
    if tabs.selected != Some(pending) {
        return Some(Act::Select { id: tabs.id, index: pending, why: "opening a tab with choices pending" });
    }
    if pending == SUBCLASS_TAB.0 || pending == DEITY_TAB.0 {
        let list = w.named(if pending == SUBCLASS_TAB.0 { SUBCLASS_TAB.1 } else { DEITY_TAB.1 })?;
        return Some(Act::Select { id: list.id, index: 0, why: "choosing the first offered" });
    }
    let button = |names: &[&str]| w.walk().into_iter().find(|n| n.is_button() && names.contains(&n.name.as_str())).map(|n| n.id);
    if pending == ABILITY_TAB {
        return button(&["Recommend"]).map(|id| Act::Click { id, why: "taking the recommended ability scores" });
    }
    button(&TAKE_SPELL).map(|id| Act::Click { id, why: "taking up a spell offered" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::lenient;
    use crate::bridge::ui::View;
    use serde_json::{json, Value};

    /// A screen of the creation widget with these children.
    fn screen(children: Value) -> Screen {
        let view: View =
            lenient::model(&json!({"view": 1, "tree": {"id": 1, "type": "ls.UICanvas", "children": [{"id": 2, "type": "ls.UIWidget", "name": "CharacterCreation", "children": children}]}}));
        Screen::new(vec![view])
    }

    /// A tab: what it shows as chosen, and whether it is pending.
    fn tab(id: i64, chosen: &str, pending: bool) -> Value {
        let mut parts = vec![json!({"id": id + 1, "type": "TextBlock", "name": "selection", "text": chosen})];
        if pending {
            parts.push(json!({"id": id + 2, "type": "Image", "name": "cross"}));
        }
        json!({"id": id, "type": "ListBoxItem", "children": parts})
    }

    /// The tabs' list with `selected` open, and the race, class and background chosen.
    fn tabs(selected: i64, race: &str, class: &str, background: &str, pending: Option<usize>) -> Value {
        let chosen = ["Custom", race, "High Elf", class, "", "", background, "", ""];
        let items: Vec<Value> = chosen.iter().enumerate().map(|(i, c)| tab(100 + 10 * i as i64, c, pending == Some(i))).collect();
        json!({"id": 50, "type": "ls.LSListBox", "name": "gameplayTabs", "selected": selected, "children": items})
    }

    /// A list of tiles by their labels.
    fn list(name: &str, labels: &[&str]) -> Value {
        let items: Vec<Value> =
            labels.iter().enumerate().map(|(i, l)| json!({"id": 200 + i, "type": "ListBoxItem", "children": [{"id": 300 + i, "type": "TextBlock", "name": "label", "text": l}]})).collect();
        json!({"id": 60, "type": "ls.LSListBox", "name": name, "children": items})
    }

    #[test]
    fn names_are_checked_and_written_as_the_game_writes_them() {
        let c = Character { race: Some("half elf".into()), subrace: Some("wood half-elf".into()), class: Some("PALADIN".into()), subclass: Some("oath of vengeance".into()), ..Character::default() };
        let c = c.checked().expect("known");
        assert_eq!((c.race.as_deref(), c.subrace.as_deref(), c.subclass.as_deref()), (Some("Half-Elf"), Some("Wood Half-Elf"), Some("Oath of Vengeance")));
        assert!(Character { class: Some("Bard".into()), subclass: Some("Lore".into()), ..Character::default() }.checked().is_err(), "a bard's college comes at level 3");
        assert!(Character { race: Some("Orc".into()), ..Character::default() }.checked().is_err());
        assert!(Character { subrace: Some("Gold".into()), ..Character::default() }.checked().is_err(), "a subrace needs its race");
    }

    #[test]
    fn an_origin_is_checked_and_found_among_portraits_without_names() {
        let wyll = Character { origin: Some("wyll".into()), ..Character::default() }.checked().expect("known");
        assert_eq!(wyll.origin.as_deref(), Some("Wyll"));
        assert!(Character { origin: Some("Gale".into()), class: Some("Bard".into()), ..Character::default() }.checked().is_err(), "a companion's class is its own");
        assert_eq!(Character { origin: Some("durge".into()), class: Some("Bard".into()), ..Character::default() }.checked().expect("free").origin.as_deref(), Some("The Dark Urge"));
        // (Seven tiles with no names it reads, as the screen lays them out: picked by place, the tab telling which it is.)
        let portraits = |selected: i64| {
            let tiles: Vec<Value> = (0..7).map(|i| json!({"id": 200 + i, "type": "Border", "name": "Border", "children": [{"id": 300 + i, "type": "TextBlock", "text": "[ForceUpdate]"}]})).collect();
            json!({"id": 60, "type": "ls.LSListBox", "name": "presetOrigins", "selected": selected, "count": 7, "children": tiles})
        };
        let at = screen(json!([tabs(0, "Elf", "Barbarian", "Sage", None), portraits(-1)]));
        assert_eq!(step(&at, &wyll), Some(Act::Select { id: 60, index: 4, why: "choosing the origin asked for" }), "Wyll's place first");
        let wrong = screen(json!([tabs(0, "Elf", "Barbarian", "Sage", None), portraits(4)]));
        assert_eq!(step(&wrong, &wyll), Some(Act::Select { id: 60, index: 5, why: "choosing the origin asked for" }), "the tab says another: on from it");
        let none_left = screen(json!([tabs(0, "Elf", "Barbarian", "Sage", None), portraits(6)]));
        assert_eq!(step(&none_left, &wyll), Some(Act::Wait { why: "the origin asked for is not found on the creation screen" }), "never another hero");
        let mut chosen = tabs(0, "Elf", "Barbarian", "Sage", None);
        chosen["children"][0]["children"][0]["text"] = json!("Wyll");
        assert_ne!(step(&screen(json!([chosen, portraits(4)])), &wyll).map(|a| a.why()), Some("choosing the origin asked for"), "the tab says Wyll: picked");
    }

    #[test]
    fn the_tabs_are_opened_and_what_was_asked_for_is_picked() {
        let wanted = Character { race: Some("Drow".into()), class: Some("Bard".into()), ..Character::default() };
        let first = screen(json!([tabs(0, "Elf", "Barbarian", "Sage", None)]));
        assert_eq!(step(&first, &wanted), Some(Act::Select { id: 50, index: 1, why: "opening a tab of the character's creation" }));
        let race = screen(json!([tabs(1, "Elf", "Barbarian", "Sage", None), list("raceListBox", &["Elf", "Tiefling", "Drow"])]));
        assert_eq!(step(&race, &wanted), Some(Act::Select { id: 60, index: 2, why: "choosing what was asked for the character" }));
        let class = screen(json!([tabs(3, "Drow", "Barbarian", "Sage", None), list("classList", &["Barbarian", "Bard"])]));
        assert_eq!(step(&class, &wanted), Some(Act::Select { id: 60, index: 1, why: "choosing what was asked for the character" }));
        let done = screen(json!([tabs(3, "Drow", "Bard", "Sage", None)]));
        assert_eq!(step(&done, &wanted), None, "all as asked: the default flow proceeds");
        let waits = screen(json!([tabs(3, "Drow", "Barbarian", "Sage", None), list("classList", &[])]));
        assert_eq!(step(&waits, &wanted).map(|a| a.why()), Some("the creation tab is opening"), "a list not laid out yet offers nothing yet");
        let pending = screen(json!([tabs(7, "Drow", "Bard", "Sage", Some(7)), {"id": 70, "type": "ls.LSButton", "name": "Recommend", "enabled": true}]));
        assert_eq!(step(&pending, &wanted), Some(Act::Click { id: 70, why: "taking the recommended ability scores" }));
    }

    /// A tab of this name that says `chosen`.
    fn named_tab(id: i64, name: &str, chosen: &str) -> Value {
        json!({"id": id, "type": "ListBoxItem", "name": name, "children": [{"id": id + 1, "type": "TextBlock", "name": "selection", "text": chosen}]})
    }

    /// The tabs as the live screen lays them out for a Dark Urge of this class and subclass: no deity's among them.
    fn live_tabs(selected: i64, class: &str, subclass: &str) -> Value {
        let named = [("originTab", "The Dark Urge"), ("raceTab", "Dragonborn"), ("subRaceTab", "White Dragonborn"), ("classTab", class), ("subClassTab", subclass), ("backgroundTab", "Haunted One")];
        let items: Vec<Value> = named.iter().enumerate().map(|(i, (name, chosen))| named_tab(100 + 10 * i as i64, name, chosen)).collect();
        json!({"id": 50, "type": "ListBox", "name": "gameplayTabs", "selected": selected, "count": 9, "children": items})
    }

    /// A list of tiles as the live screen has them, borders with a label each.
    fn tiles(name: &str, selected: i64, labels: &[&str]) -> Value {
        let items: Vec<Value> = labels
            .iter()
            .enumerate()
            .map(|(i, l)| json!({"id": 200 + i, "type": "Border", "name": "Border", "children": [{"id": 300 + i, "type": "TextBlock", "name": "label", "text": l}]}))
            .collect();
        json!({"id": 60, "type": "ListBox", "name": name, "selected": selected, "count": labels.len(), "children": [{"id": 61, "type": "WrapPanel", "children": items}]})
    }

    #[test]
    fn the_urge_is_made_a_warlock_on_the_live_screen() {
        let wanted = Character { origin: Some("durge".into()), class: Some("warlock".into()), subclass: Some("the fiend".into()), ..Character::default() }.checked().expect("known");
        let class = screen(json!([live_tabs(3, "Sorcerer", "Storm Sorcery"), tiles("classList", 9, &["Barbarian", "Rogue", "Sorcerer", "Warlock", "Wizard"])]));
        assert_eq!(step(&class, &wanted), Some(Act::Select { id: 60, index: 3, why: "choosing what was asked for the character" }), "the tiles are borders");
        let subclass = screen(json!([live_tabs(3, "Warlock", "The Archfey"), tiles("classList", 3, &["Warlock"])]));
        assert_eq!(step(&subclass, &wanted), Some(Act::Select { id: 50, index: 4, why: "opening a tab of the character's creation" }));
        let offered = screen(json!([live_tabs(4, "Warlock", "The Archfey"), tiles("SubclassesList", 0, &["Archfey", "Fiend"])]));
        assert_eq!(step(&offered, &wanted), Some(Act::Select { id: 60, index: 1, why: "choosing what was asked for the character" }), "its tile's name is short");
        assert_eq!(step(&screen(json!([live_tabs(4, "Warlock", "The Fiend")])), &wanted), None, "all as asked");
    }

    #[test]
    fn a_choice_that_is_not_offered_has_no_two_tabs_opened_in_turn() {
        let wanted = Character { class: Some("Warlock".into()), subclass: Some("The Fiend".into()), ..Character::default() };
        let none = screen(json!([live_tabs(3, "Sorcerer", "Storm Sorcery"), tiles("classList", 1, &["Rogue", "Sorcerer"])]));
        assert_eq!(step(&none, &wanted), None, "the class left as proposed, its subclass too");
    }

    #[test]
    fn a_tab_is_known_by_its_name_where_one_before_it_is_not_laid_out() {
        let live = screen(json!([live_tabs(6, "Warlock", "The Fiend")]));
        let tabs = live.widget("CharacterCreation").and_then(|w| w.named("gameplayTabs")).expect("laid out");
        assert_eq!((chosen_in(tabs, BACKGROUND_TAB.0), chosen_in(tabs, DEITY_TAB.0)), ("Haunted One", ""));
    }
}
