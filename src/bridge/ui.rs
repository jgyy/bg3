//! The game's UI as the bridge reads it (Noesis visual trees), and ways to find things in it.
//!
//! Each live view is a tree of [`Node`]s: an element's class (`ls.LSButton`, `TextBlock` ...), its name, its text,
//! its rectangle on screen and its state (enabled, checked, selected item, slider value). The bridge leaves out
//! elements with nothing to show or act on, keeping only those with a name, a text, something to act on, or such
//! children. Elements are addressed by `id` (their address, valid while they are shown).

use serde::Deserialize;

use crate::base::lenient;

/// One view (a window of the UI) and its tree.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct View {
    /// the view's address
    #[serde(deserialize_with = "lenient::int")]
    pub view: i64,
    /// its root element
    #[serde(deserialize_with = "lenient::nested")]
    pub tree: Node,
}

/// One UI element.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Node {
    /// its address, to act on it
    #[serde(deserialize_with = "lenient::int")]
    pub id: i64,
    /// its class (`ls.LSButton`, `TextBlock`, `ls.UIWidget` ...)
    #[serde(rename = "type", deserialize_with = "lenient::string")]
    pub kind: String,
    /// its name in the layout ("" for none)
    #[serde(deserialize_with = "lenient::string")]
    pub name: String,
    /// its text (text blocks and text boxes)
    #[serde(deserialize_with = "lenient::string_opt")]
    pub text: Option<String>,
    /// its rectangle on screen: x, y, width, height
    #[serde(deserialize_with = "lenient::rect")]
    pub rect: Option<[f64; 4]>,
    /// whether it can be used (buttons, lists, sliders)
    #[serde(deserialize_with = "lenient::flag_opt")]
    pub enabled: Option<bool>,
    /// a toggle's `Nullable<bool>`: [has a value, the value]
    #[serde(deserialize_with = "lenient::flags")]
    pub checked_raw: Vec<bool>,
    /// a list's selected item (-1 for none)
    #[serde(deserialize_with = "lenient::int_opt")]
    pub selected: Option<i64>,
    /// a list's number of items
    #[serde(deserialize_with = "lenient::int_opt")]
    pub count: Option<i64>,
    /// a slider's value
    #[serde(deserialize_with = "lenient::float_opt")]
    pub value: Option<f64>,
    /// the elements inside it
    #[serde(deserialize_with = "lenient::list")]
    pub children: Vec<Node>,
}

impl Node {
    /// This element and every element inside it, depth first.
    pub fn walk(&self) -> Vec<&Node> {
        let mut out = Vec::new();
        let mut stack = vec![self];
        while let Some(n) = stack.pop() {
            out.push(n);
            stack.extend(n.children.iter().rev());
        }
        out
    }

    /// The first element (depth first) named `name`.
    pub fn named(&self, name: &str) -> Option<&Node> {
        self.walk().into_iter().find(|n| n.name == name)
    }

    /// Every element named `name`.
    pub fn all_named(&self, name: &str) -> Vec<&Node> {
        self.walk().into_iter().filter(|n| n.name == name).collect()
    }

    /// Every text shown inside this element, in order (empty ones and placeholders left out).
    pub fn texts(&self) -> Vec<&str> {
        self.walk().into_iter().filter_map(|n| n.text.as_deref()).filter(|t| !t.is_empty() && *t != PLACEHOLDER).collect()
    }

    /// The first text inside this element.
    pub fn first_text(&self) -> Option<&str> {
        self.texts().into_iter().next()
    }

    /// Whether this is a button the bot can press (a button that is enabled).
    pub fn is_button(&self) -> bool {
        self.kind.ends_with("Button") && self.enabled.unwrap_or(false)
    }

    /// Whether a toggle is checked.
    pub fn checked(&self) -> bool {
        self.checked_raw.len() == 2 && self.checked_raw[0] && self.checked_raw[1]
    }

    /// The centre of its rectangle.
    pub fn centre(&self) -> Option<[f64; 2]> {
        self.rect.map(|[x, y, w, h]| [x + w / 2.0, y + h / 2.0])
    }
}

/// A marker of the game's map, as the map's data tells of it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Marker {
    /// its kind (`CharacterNeutral`, `Trader`, `QuestMarker`, `Waypoint` ...)
    #[serde(rename = "Type", deserialize_with = "lenient::string")]
    pub kind: String,
    /// where it is in the world: x and z
    #[serde(rename = "WorldPos", deserialize_with = "lenient::pair")]
    pub at: Option<[f64; 2]>,
    /// whether its character has something to say (the "!" over it)
    #[serde(rename = "GameObject.WantsToTalk", deserialize_with = "lenient::flag")]
    pub wants_to_talk: bool,
    /// its character's GUID ("" for what is no character)
    #[serde(rename = "GameObject.EntityUUID", deserialize_with = "lenient::string")]
    pub uuid: String,
}

/// What an element's data says: its class and its properties.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Data {
    /// the data's class (`ls.VMCharacterCreationSpell` ...)
    #[serde(deserialize_with = "lenient::string")]
    pub class: String,
    /// its properties
    #[serde(deserialize_with = "lenient::list")]
    pub properties: Vec<Property>,
}

impl Data {
    /// The plain value of property `name`, where it has one.
    pub fn value(&self, name: &str) -> Option<&serde_json::Value> {
        self.properties.iter().find(|p| p.name == name).map(|p| &p.value)
    }
}

/// One property of a data.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Property {
    /// its name
    #[serde(deserialize_with = "lenient::string")]
    pub name: String,
    /// its value where it is a plain one (a number, yes or no, text)
    pub value: serde_json::Value,
}

/// What a cell of a pack's panel holds, as the item's data tells of it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Held {
    /// the item's GUID ("" for an empty cell)
    #[serde(rename = "EntityUUID", deserialize_with = "lenient::string")]
    pub item: String,
    /// its rarity (`Common`, `Uncommon` ...)
    #[serde(rename = "Rarity", deserialize_with = "lenient::string")]
    pub rarity: String,
    /// whether one of the party wears it (`NotEquipped` where none does)
    #[serde(rename = "Equipped", deserialize_with = "lenient::string")]
    pub equipped: String,
    /// how many the stack holds
    #[serde(rename = "Count", deserialize_with = "lenient::int")]
    pub count: i64,
    /// what the trader it is shown to pays for it, or asks
    #[serde(rename = "TradePrice", deserialize_with = "lenient::int")]
    pub price: i64,
}

/// What a cell of the window a night's supplies are picked in holds.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Supply {
    /// the item's GUID ("" for an empty cell, and for a cell of another window)
    #[serde(rename = "Object.EntityUUID", deserialize_with = "lenient::string")]
    pub item: String,
    /// how many the stack holds
    #[serde(rename = "Object.Count", deserialize_with = "lenient::int")]
    pub count: i64,
}

/// One element of a bulk data read: the values selected, by their paths.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, bound(deserialize = "V: Default + serde::de::DeserializeOwned"))]
pub(crate) struct Selected<V> {
    /// the element
    #[serde(deserialize_with = "lenient::int")]
    pub(crate) id: i64,
    /// the values
    #[serde(deserialize_with = "lenient::nested")]
    pub(crate) values: V,
}

/// A text the game shows before filling a binding in.
pub const PLACEHOLDER: &str = "[ForceUpdate]";

/// The whole UI: every view's tree.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Screen {
    /// the views
    pub views: Vec<View>,
}

impl Screen {
    /// The screen from the bridge's views.
    pub fn new(views: Vec<View>) -> Self {
        Screen { views }
    }

    /// Every element of every view.
    pub fn walk(&self) -> Vec<&Node> {
        self.views.iter().flat_map(|v| v.tree.walk()).collect()
    }

    /// The names of the widgets shown (`MainMenu`, `Dialogue`, `HotBar` ...): the game's top-level UI parts.
    pub fn widgets(&self) -> Vec<&str> {
        self.walk().into_iter().filter(|n| n.kind == "ls.UIWidget").map(|n| n.name.as_str()).collect()
    }

    /// Whether the widget `name` is shown.
    pub fn has_widget(&self, name: &str) -> bool {
        self.widgets().contains(&name)
    }

    /// The widget `name`.
    pub fn widget(&self, name: &str) -> Option<&Node> {
        self.walk().into_iter().find(|n| n.kind == "ls.UIWidget" && n.name == name)
    }

    /// The first element named `name`.
    pub fn named(&self, name: &str) -> Option<&Node> {
        self.walk().into_iter().find(|n| n.name == name)
    }

    /// The first enabled button named `name`.
    pub fn button(&self, name: &str) -> Option<&Node> {
        self.walk().into_iter().find(|n| n.name == name && n.is_button())
    }

    /// The first enabled button showing exactly `text`.
    pub fn button_with_text(&self, text: &str) -> Option<&Node> {
        self.walk().into_iter().find(|n| n.is_button() && n.texts().contains(&text))
    }

    /// The options-style row labelled `label` (a `Container` holding a `label` text and a control): its control (a
    /// combo box, toggle or slider).
    pub fn row_control(&self, label: &str) -> Option<&Node> {
        self.walk().into_iter().filter(|n| n.name == "Container").find_map(|row| {
            let has_label = row.walk().into_iter().any(|n| n.name == "label" && n.text.as_deref().map(str::trim) == Some(label));
            if !has_label {
                return None;
            }
            row.walk().into_iter().find(|n| matches!(n.kind.as_str(), "ls.LSComboBox" | "ls.LSToggleButton" | "Slider" | "ls.LSSlider"))
        })
    }
}

#[cfg(test)]
impl Screen {
    /// Whether `text` is shown anywhere.
    fn shows(&self, text: &str) -> bool {
        self.walk().into_iter().any(|n| n.text.as_deref() == Some(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A small screen: the main menu with two buttons.
    fn menu() -> Screen {
        let view: View = lenient::model(&json!({"view": 1, "tree": {"id": 1, "type": "ls.UICanvas", "children": [
            {"id": 2, "type": "ls.UIWidget", "name": "MainMenu", "children": [
                {"id": 3, "type": "ls.LSButton", "name": "NewGameButton", "enabled": true, "rect": [10, 20, 100, 40],
                 "children": [{"id": 4, "type": "TextBlock", "text": "New Game"}]},
                {"id": 5, "type": "ls.LSButton", "name": "LoadGameButton", "enabled": false,
                 "children": [{"id": 6, "type": "TextBlock", "text": "Load Game"}]},
                {"id": 7, "type": "TextBlock", "text": "[ForceUpdate]"}
            ]},
            {"id": 8, "type": "Border", "children": [{"id": 9, "type": "Grid", "name": "Container", "children": [
                {"id": 10, "type": "TextBlock", "name": "label", "text": "VSync "},
                {"id": 11, "type": "ls.LSComboBox", "selected": 0, "count": 3}]}]}
        ]}}));
        Screen::new(vec![view])
    }

    #[test]
    fn widgets_and_buttons_are_found() {
        let s = menu();
        assert_eq!(s.widgets(), ["MainMenu"]);
        assert_eq!(s.button("NewGameButton").map(|n| n.id), Some(3));
        assert!(s.button("LoadGameButton").is_none(), "disabled");
        assert_eq!(s.button_with_text("New Game").map(|n| n.id), Some(3));
        assert_eq!(s.button("NewGameButton").and_then(Node::centre), Some([60.0, 40.0]));
        assert!(s.shows("Load Game"));
        assert!(!s.walk().iter().any(|n| n.texts().contains(&PLACEHOLDER)));
    }

    #[test]
    fn option_rows_give_their_control() {
        let s = menu();
        assert_eq!(s.row_control("VSync").map(|n| (n.id, n.count)), Some((11, Some(3))));
        assert!(s.row_control("Nope").is_none());
    }
}
