//! The screens around the game: the main menu, the difficulty, character creation, pop-ups, the pause menu.
//!
//! Each screen is told by its widget (a top-level `ls.UIWidget` of the UI tree: `MainMenu`, `DMSettings`,
//! `CharacterCreation` ...). The decisions are pure: [`decide`] reads a [`Screen`] and answers the one [`Act`] to do,
//! which the player carries out. A new playthrough is Explorer difficulty (the story before the fights) with the
//! default custom character (a High Elf Barbarian named Tav) unless another was asked for ([`creation`]); a game with
//! saves goes on from the latest one.

use crate::bridge::ui::{Node, Screen};
use crate::campaigns::Difficulty;

pub(crate) mod creation;
pub(crate) mod larder;
pub(crate) mod shown;
pub(crate) mod tadpoles;

/// One thing to do on a screen.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// press a button
    Click {
        /// the button's id
        id: i64,
        /// why, for the log
        why: &'static str,
    },
    /// pick an item of a list
    Select {
        /// the list's id
        id: i64,
        /// the item
        index: i64,
        /// why, for the log
        why: &'static str,
    },
    /// type into a text box, in place of what it holds
    Type {
        /// the box's id
        id: i64,
        /// what it is to hold
        text: String,
        /// why, for the log
        why: &'static str,
    },
    /// press a key
    Key {
        /// the key's name
        key: &'static str,
        /// why, for the log
        why: &'static str,
    },
    /// nothing to do on this screen yet (it is loading or animating)
    Wait {
        /// why, for the log
        why: &'static str,
    },
}

/// What the screens' decisions depend on besides the screen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Context {
    /// which save a load picks: 0 the newest, 1 the one before ... (the party fell on the newer ones)
    pub saves_back: i64,
    /// the save a load picks whatever stands before it: its kind (a quicksave or not) and number
    pub exact: Option<(bool, u64)>,
    /// the quicksave and autosave numbers below which saves are of a timeline gone back from, and never loaded
    pub floor: (u64, u64),
    /// the quicksaves never loaded, first to last ((0, 0): none): those made behind a fade that never lifted bring it back
    pub skip: (u64, u64),
    /// the saves of a timeline gone back from, never loaded either: a quicksave or not, and its number
    pub aside: Vec<(bool, u64)>,
    /// whether the bot just asked for something the game asks to confirm (a journey, a rest)
    pub confirm: bool,
    /// whether a new playthrough is wanted (to the main menu, then New Game)
    pub new_game: bool,
    /// how hard that one is to be
    pub difficulty: Difficulty,
    /// whether a save is to be loaded (by the pause menu's Load)
    pub reload: bool,
    /// why the last act on a screen was done, when it was done a moment ago
    pub just_did: Option<&'static str>,
    /// whether the camp holds less than a night's supplies: the partial rest then takes none of them, and they grow into a
    /// whole night's
    pub larder_short: bool,
    /// whether the night about to be slept mends nothing the party lacks (it is slept for the story's sake): the partial rest takes
    /// none of the camp's supplies, and the night passes all the same
    pub sparing: bool,
    /// whether somebody in the fight is to be taken alive: no reaction that harms by itself is let loose
    pub taken_alive: bool,
    /// whether a hireling was asked of Withers (the achievement "Outsourcing"): his hireling screen is answered, not closed
    pub hiring: Hiring,
}

/// Why the camp's supplies are chosen (the act after it starts the rest).
pub(crate) const CHOOSE_SUPPLIES: &str = "choosing the camp supplies";
/// Why a long rest is started without the supplies for it (it brings back half of what a whole one does).
pub const PARTIAL_REST: &str = "starting a partial rest (the camp's supplies fall short)";

/// Why a long rest is started with none of the camp's supplies though there are enough: nothing needs mending, and the camp's scenes
/// come with a partial rest as with a whole one (bg3.wiki/wiki/Campsite). (The user, 2026-12-18: "try not to waste camp supplies if not
/// required": seven nights, 280 supplies, were slept in twenty minutes.)
pub const SPARING_REST: &str = "starting a partial rest (nothing needs mending: the camp's supplies are kept)";

/// Why the tutorials' box is unticked (the pop-up is accepted after it).
const NO_TUTORIALS: &str = "turning the tutorial pop-ups off";

/// The tick that would turn the tutorials on, where a new game asks (it comes ticked): unticked before the question is
/// accepted. Tried once at a time: a click that did not take must not keep the question open for ever.
fn tutorials_off(screen: &Screen, context: &Context) -> Option<Act> {
    if context.just_did == Some(NO_TUTORIALS) {
        return None;
    }
    ["Dialog_box", "CharacterCreation", "MessageBox", "GenericMessageBox"]
        .iter()
        .filter_map(|w| screen.widget(w))
        .flat_map(|w| w.walk())
        .find(|n| n.kind.ends_with("CheckBox") && n.checked() && n.texts().contains(&"Turn on pop-ups"))
        .map(|n| Act::Click { id: n.id, why: NO_TUTORIALS })
}

/// Buttons of pop-ups the bot is willing to press, best first.
const POPUP_ANSWERS: [&str; 10] = ["Don't Reset", "Continue", "OK", "Ok", "Accept", "Confirm", "Yes", "Close", "Got it", "Skip"];

impl Act {
    /// Why it is done.
    pub fn why(&self) -> &'static str {
        match self {
            Act::Click { why, .. } | Act::Select { why, .. } | Act::Type { why, .. } | Act::Key { why, .. } | Act::Wait { why } => why,
        }
    }
}

/// The click on `node`, if it is a button the bot can press.
fn click(node: Option<&Node>, why: &'static str) -> Option<Act> {
    node.filter(|n| n.is_button()).map(|n| Act::Click { id: n.id, why })
}

/// The reactions taken when offered, as the game names them (one of several kinds is named "name: kind" or "name
/// (kind)"): blows, what wards blows off and what adds to them, a counterspell (an enemy's spell is not cast at all).
/// Declined are the rest, among them those that bend luck, spend luck, may strike a friend or carry the character off
/// elsewhere.
const REACTIONS: [&str; 66] = [
    "Reckless Attack",
    "Opportunity Attack",
    "Counterspell",
    "Shield",
    "Uncanny Dodge",
    "Deflect Missiles",
    "Parry",
    "Githyanki Parry",
    "Warding Flare",
    "Cutting Words",
    "Protection",
    "Projected Ward",
    "Divine Smite",
    "Sneak Attack",
    "Divine Strike",
    "Guided Strike",
    "War God's Blessing",
    "Touch of Death",
    "Destructive Wrath",
    "Wrath of the Storm",
    "Hellish Rebuke",
    "Infernal Legacy",
    "Sentinel",
    "Polearm Master",
    "War Caster",
    "Mage Slayer",
    "Indomitable",
    "Shield Master",
    "Riposte",
    "Supreme Githyanki Parry",
    "Improved Warding Flare",
    "Defensive Duellist",
    "Dampen Elements",
    "Absorb Elements",
    "Divine Smite on Critical",
    "Divine Strike on Critical",
    "Sneak Attack Critical Hit",
    "Armour of Hexes",
    "Accursed Spectre",
    "Entropic Ward",
    "Illusory Self",
    "Instinctive Charm",
    "Storm's Fury",
    "Giant Killer",
    "Fungal Infestation",
    "Splinter Shadow",
    "Unstable Backlash",
    "Curving Shot",
    "Psionic Backlash",
    "Psionic Dominance",
    "Luck of the Far Realms",
    // (The tadpole's charm: whoever strikes at the one who has it is charmed, and does not strike.)
    "Charm",
    "Second Chance",
    "Ring of Evasion",
    "Unflinching Protection",
    "Infernal Resistance",
    "Missile Snaring",
    "Executioner",
    "Paralysing Critical",
    "Kushigo Counter",
    "Shield Blow",
    "Bulwark Rebuke",
    "Withering Cut",
    "Defensive Attack",
    "Tenacity",
    "Soul Catching",
];

/// Those of them whose hurt is no blow of a weapon: nobody is knocked out by them, only killed. (Astarion's backlash of the mind took the last five hit points of the hag, who was to be laid out
/// cold for the child in her: both died, and a save was loaded, 2026-12-30.)
const KILLING: [&str; 8] = ["Psionic Backlash", "Hellish Rebuke", "Infernal Legacy", "Wrath of the Storm", "Storm's Fury", "Unstable Backlash", "Bulwark Rebuke", "Touch of Death"];

/// Whether the reaction offered under `text` kills where a blow of a weapon would only fell.
fn kills(text: &str) -> bool {
    KILLING.iter().any(|name| text.starts_with(name))
}

/// Whether the reaction offered under `text` is one taken.
fn worth_taking(text: &str) -> bool {
    REACTIONS.iter().any(|name| text.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with(':') || rest.starts_with(" (")))
}

/// The kind (a quicksave or not) and number of a save as the Load list names it ("Quicksave 242 - Wilderness").
pub(crate) fn save_number(text: &str) -> Option<(bool, u64)> {
    let (quick, rest) = text.strip_prefix("Quicksave ").map(|rest| (true, rest)).or_else(|| text.strip_prefix("Autosave ").map(|rest| (false, rest)))?;
    rest.split_whitespace().next()?.parse().ok().map(|number| (quick, number))
}

/// Why a reaction offered is picked.
const TAKING_A_REACTION: &str = "taking a reaction worth taking";

/// Why the Load screen's button is clicked.
pub(crate) const LOADING: &str = "loading the save";

/// Where in the Load list (newest first) the save `context.saves_back` before the newest stands, counting only those at or past its
/// `floor` and none laid aside: after the playthrough was gone back to an earlier save, the later ones left in the list are another
/// timeline's (a trap once skipped two saves back, into the act just gone back from).
fn pick_save(list: &Node, context: &Context) -> i64 {
    let (back, floor, skip) = (context.saves_back.max(0), context.floor, context.skip);
    let spoilt = |quick: bool, number: u64| (quick && skip != (0, 0) && (skip.0..=skip.1).contains(&number)) || context.aside.contains(&(quick, number));
    let ours: Vec<i64> = list
        .texts()
        .into_iter()
        .filter_map(save_number)
        .zip(0..)
        .filter(|((quick, number), _)| *number >= if *quick { floor.0 } else { floor.1 } && !spoilt(*quick, *number))
        .map(|(_, index)| index)
        .collect();
    let any = back.min(list.count.unwrap_or(1) - 1).max(0);
    if floor == (0, 0) && skip == (0, 0) && context.aside.is_empty() {
        return any;
    }
    usize::try_from(back).ok().and_then(|back| ours.get(back)).or_else(|| ours.last()).copied().unwrap_or(0)
}

/// The one thing to do on the screens around the game, or None when the screen is the game itself (or unknown).
pub fn decide(screen: &Screen, context: &Context) -> Option<Act> {
    if let Some(act) = tutorials_off(screen, context).or_else(|| popup(screen)) {
        return Some(act);
    }
    if let Some(w) = screen.widget("Dialog_box").filter(|_| game_over(screen)) {
        let load = w.walk().into_iter().find(|n| n.is_button() && n.texts().contains(&"Load Game"));
        return click(load, "the party fell: loading a save").or(Some(Act::Wait { why: "the game is over" }));
    }
    if let Some(act) = question(screen, context) {
        return Some(act);
    }
    if screen.has_widget("LoadGame") {
        // The newest save is the one picked when the list opens.
        if let Some(list) = screen.named("PlaythroughSavegames") {
            let wanted = match context.exact {
                // (The save asked for by its number, or none: never another in its stead.)
                Some(exact) => match list.texts().into_iter().filter_map(save_number).zip(0..).find(|(save, _)| *save == exact) {
                    Some((_, index)) => index,
                    None => return Some(Act::Wait { why: "the save asked for by its number is not in the list" }),
                },
                None => pick_save(list, context),
            };
            if list.selected != Some(wanted) {
                return Some(Act::Select { id: list.id, index: wanted, why: "picking an older save (the party fell on the newer ones)" });
            }
        }
        return click(screen.button("LoadSaveBtn"), LOADING).or(Some(Act::Wait { why: "the saves are listed" }));
    }
    if let Some(w) = screen.widget("MakeCamp") {
        // The long rest's supplies: chosen by the game (Auto-Select), then the rest started (a partial one when the
        // supplies fall short).
        let short = w.texts().iter().any(|t| t.split_once('/').is_some_and(|(a, b)| a.trim().parse::<u32>().ok() < b.trim().parse::<u32>().ok()));
        if short && context.just_did != Some(CHOOSE_SUPPLIES) {
            // (A larder short of a night is not burnt on half of one: the partial rest is started with nothing picked. Where that
            // did not take (the window still stands), the game picks what there is.)
            if (context.larder_short || context.sparing) && !matches!(context.just_did, Some(PARTIAL_REST | SPARING_REST)) {
                if let Some(act) = click(screen.button("StartRestBtn"), if context.sparing { SPARING_REST } else { PARTIAL_REST }) {
                    return Some(act);
                }
            }
            if let Some(act) = click(screen.button("AutoSelectBtn"), CHOOSE_SUPPLIES) {
                return Some(act);
            }
        }
        return click(screen.button("StartRestBtn"), if short { PARTIAL_REST } else { "starting the long rest" }).or(Some(Act::Wait { why: "the camp is set up" }));
    }
    if screen.has_widget("ReactionDecisionPopup") {
        // A reaction the game asks about (the fight waits on it): the ones worth taking are taken, any other is
        // declined, and the fight goes on.
        // (A reaction picked is confirmed where the popup asks for that: picked alone it was picked again every second, and the fight
        // in the Upper City waited on it for a minute, 2026-12-17.)
        if context.just_did == Some(TAKING_A_REACTION) {
            if let Some(act) = click(screen.button("AcceptReactButton"), "confirming the reaction taken") {
                return Some(act);
            }
        }
        let worth = screen.walk().into_iter().find(|n| n.name == "ReactButton" && n.is_button() && n.texts().iter().any(|t| worth_taking(t) && !(context.taken_alive && kills(t))));
        if let Some(act) = click(worth, TAKING_A_REACTION) {
            return Some(act);
        }
        return click(screen.button("DoNotReactButton"), "declining a reaction").or(Some(Act::Wait { why: "a reaction is asked" }));
    }
    if screen.has_widget("Eula") {
        // (The licence agreement the game shows the first time it runs on a machine: nothing can be played before it
        // is accepted. The user had the bot accept it for them: 2026-12-13.)
        return click(screen.button("AcceptBtn"), "accepting the licence agreement of a first start").or(Some(Act::Wait { why: "the licence agreement is shown" }));
    }
    if screen.has_widget("SensitiveSettings") {
        // (Asked after the licence agreement, on a first start: whether explicit scenes are shown. The game's own
        // answer is left as it stands.)
        return click(screen.button("NextButton"), "going on from the explicit content question of a first start").or(Some(Act::Wait { why: "the explicit content question is shown" }));
    }
    if screen.has_widget("GammaCalibration") {
        // (The last question of a first start: how bright the picture is. The slider is left where the game put it.)
        return click(screen.button("AcceptButton"), "accepting the gamma of a first start as it is").or(Some(Act::Wait { why: "the gamma question is shown" }));
    }
    if screen.has_widget("SplashScreen") {
        return Some(Act::Key { key: "space", why: "passing the splash screen (press any key)" });
    }
    if screen.has_widget("GameOptions") {
        return click(screen.button("CloseButtonBottom").or_else(|| screen.button_with_text("Back")), "leaving the options");
    }
    if screen.has_widget("GameMenu") {
        if context.new_game {
            return click(screen.button("MainMenuButton"), "leaving for the main menu (a new playthrough)");
        }
        if context.reload {
            return click(screen.button("LoadGameButton"), "loading a save from the pause menu");
        }
        return click(screen.button("ResumeButton"), "closing the pause menu");
    }
    if screen.has_widget("MainMenu") {
        if context.new_game {
            return click(screen.button("NewGameButton"), "starting a new playthrough").or(Some(Act::Wait { why: "the main menu is not ready" }));
        }
        // (An older save or another campaign's, as after a side branch's credits: "Continue" would go on with the one played last.)
        if context.reload && (context.exact.is_some() || context.saves_back > 0) {
            if let Some(act) = click(screen.button("LoadGameButton"), "loading a save from the main menu") {
                return Some(act);
            }
        }
        return main_menu(screen);
    }
    if screen.has_widget("DMSettings") {
        return difficulty(screen, context.difficulty);
    }
    if screen.has_widget("CharacterCreation") {
        return character_creation(screen);
    }
    if screen.has_widget("Henchmen") {
        return henchmen(screen, context.hiring);
    }
    None
}

/// Why a hireling is chosen on Withers' screen.
const HIRING: &str = "choosing a hireling (the achievement \"Outsourcing\")";

/// Why the bard is chosen there.
const HIRING_THE_BARD: &str = "choosing Withers' bard (the achievement \"Busker\")";
/// Where the bard stands in the list, whose classes go by the alphabet: after the barbarian, who came as the first of it (2026-12-21).
const BARD_AT: i64 = 1;

/// Who is to be hired on Withers' hireling screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Hiring {
    /// nobody: the bot asked for none
    #[default]
    Nobody,
    /// the first class there is to have
    Anybody,
    /// the bard
    TheBard,
}

/// Withers' hireling screen (`Mods/MainUI/GUI/Pages/Henchmen.xaml`): where the bot asked for a hireling, the first class there is to have
/// is chosen in its list (`presetOrigins`; a class hired already is greyed out) and the hiring finished (`FinishButton`, once the choice
/// makes the character whole); where it did not, the screen is closed.
fn henchmen(screen: &Screen, hiring: Hiring) -> Option<Act> {
    if hiring == Hiring::Nobody {
        return Some(Act::Key { key: "escape", why: "closing Withers' hireling screen (no hireling is wanted)" });
    }
    if hiring == Hiring::TheBard {
        if let Some(list) = screen.named("presetOrigins").filter(|l| l.selected != Some(BARD_AT)) {
            return Some(Act::Select { id: list.id, index: BARD_AT, why: HIRING_THE_BARD });
        }
    }
    if let Some(list) = screen.named("presetOrigins").filter(|l| l.selected.is_none_or(|s| s < 0)) {
        let items: Vec<&Node> = list.walk().into_iter().filter(|n| n.kind.ends_with("ListBoxItem")).collect();
        let index = items.iter().position(|n| n.enabled != Some(false)).unwrap_or(0) as i64;
        if list.count.is_none_or(|c| c > index) {
            return Some(Act::Select { id: list.id, index, why: HIRING });
        }
    }
    click(screen.button("FinishButton"), "hiring the hireling chosen").or(Some(Act::Wait { why: "the hireling screen is not ready" }))
}

/// Whether the screen shows the game over (the whole party fell).
pub fn game_over(screen: &Screen) -> bool {
    screen.widget("Dialog_box").is_some_and(|w| w.texts().contains(&"Game Over"))
}

/// A yes-or-no question of the game (`Dialog_box`): yes when the bot asked for what it confirms (a journey, a rest),
/// else no; a notice there is closed.
fn question(screen: &Screen, context: &Context) -> Option<Act> {
    let w = screen.widget("Dialog_box")?;
    let button = |text: &str| w.walk().into_iter().find(|n| n.is_button() && n.texts().contains(&text)).map(|n| n.id);
    if let (Some(yes), Some(no)) = (button("Yes"), button("No")) {
        return Some(if context.confirm || context.new_game {
            Act::Click { id: yes, why: "confirming what the bot asked for" }
        } else {
            Act::Click { id: no, why: "declining a question the bot did not ask for" }
        });
    }
    // A notice with one way to close it (a party member not ready to travel ...).
    POPUP_ANSWERS.iter().find_map(|a| button(a)).map(|id| Act::Click { id, why: "closing a notice" })
}

/// A pop-up with a button the bot knows to press (a tutorial reset question, a notice, a quest's reward).
fn popup(screen: &Screen) -> Option<Act> {
    // (A book or a letter opened (read off a shelf, picked up): closed again, as a player does once it is read.)
    if let Some(w) = screen.widget("Book") {
        if let Some(b) = w.walk().into_iter().find(|n| n.is_button() && n.name == "BookCloseBtn") {
            return Some(Act::Click { id: b.id, why: "closing the book" });
        }
    }
    // (The reward a quest or an act gives (a blessing, gold, gear): accepted, as a player does, at once.)
    if let Some(w) = screen.widget("RewardPanel") {
        if let Some(b) = w.walk().into_iter().find(|n| n.is_button() && n.name == "CloseButton") {
            return Some(Act::Click { id: b.id, why: "accepting a reward" });
        }
    }
    for widget in ["MessageBox", "GenericMessageBox", "CharacterCreation", "GameOptions", "MainMenu"] {
        let Some(w) = screen.widget(widget) else { continue };
        for answer in POPUP_ANSWERS {
            if let Some(b) = w.walk().into_iter().find(|n| n.is_button() && n.texts().contains(&answer) && n.name == "Btn") {
                return Some(Act::Click { id: b.id, why: "answering a pop-up" });
            }
        }
    }
    if let Some(w) = screen.widget("MessageBox").or_else(|| screen.widget("GenericMessageBox")) {
        for answer in POPUP_ANSWERS {
            if let Some(b) = w.walk().into_iter().find(|n| n.is_button() && n.texts().contains(&answer)) {
                return Some(Act::Click { id: b.id, why: "answering a message" });
            }
        }
    }
    None
}

/// The main menu: go on from the latest save, else start a new game.
fn main_menu(screen: &Screen) -> Option<Act> {
    click(screen.button("ContinueButton").or_else(|| screen.button_with_text("Continue")), "continuing the latest save")
        .or_else(|| click(screen.button("NewGameButton"), "starting a new game"))
        .or(Some(Act::Wait { why: "the main menu is not ready" }))
}

/// The difficulty: the one `wanted`, then start. (The list has them in the order of [`Difficulty::ALL`], one of the player's own
/// making last.)
fn difficulty(screen: &Screen, wanted: Difficulty) -> Option<Act> {
    let list = screen.named("PresetList")?;
    let index = Difficulty::ALL.iter().position(|d| *d == wanted).map_or(0, |i| i as i64);
    if list.selected != Some(index) {
        return Some(Act::Select { id: list.id, index, why: "choosing the difficulty" });
    }
    click(screen.button("ConfirmBtn"), "starting the game")
}

/// Character creation: the default character, its default name, the default guardian, then off.
fn character_creation(screen: &Screen) -> Option<Act> {
    click(screen.button("ventureForth"), "venturing forth")
        .or_else(|| click(screen.button("namingToCompanion"), "keeping the name"))
        // (An origin whose looks are its own goes from the first page straight on to the guardian.)
        .or_else(|| click(screen.button("GameplayToCompanionButton"), "keeping the origin's own looks"))
        .or_else(|| click(screen.button("GameplayProceedButton"), "keeping the default character"))
        .or(Some(Act::Wait { why: "character creation is loading" }))
}

/// Whether a fade that takes no input lies over the screen (black, the loading spinner turning): the HUD's widgets are
/// listed under it all the same, and keys and clicks through the window go nowhere. Over a ladder's passage one never
/// lifted, and the saves made under it brought it back with every load.
pub(crate) fn faded(screen: &Screen) -> bool {
    screen.walk().into_iter().any(|n| n.name == "ScreenFade" && n.named("BlockingInput").is_some())
}

/// The way to the pause menu, to load a save: the HUD's own menu button where it shows (a click on it goes through a
/// fade that takes no keys), else the key.
pub(crate) fn pause_menu(screen: &Screen) -> Act {
    match screen.button("GameMenuBtn") {
        Some(b) => Act::Click { id: b.id, why: "opening the pause menu (to load a save)" },
        None => Act::Key { key: "escape", why: "opening the pause menu (to load a save)" },
    }
}

/// The logger of the menus.
static LOG: crate::logging::Logger = crate::logging::Logger::new("bg3bot.menus");
/// How many presses for the pause menu go unanswered before the game is taken to take no keys.
const PAUSE_PRESSES: u32 = 30;
/// How long the pause menu is asked for at the least before the game is started again.
const PAUSE_PATIENCE: std::time::Duration = std::time::Duration::from_secs(40);

/// The presses of the key that opens the pause menu, to load a save: a game that takes no keys never shows its menu
/// (pressed 1,420 times over a quarter of an hour, before the game hung and was started again, where keys reach it).
#[derive(Debug, Default)]
pub(crate) struct Presses {
    /// how many presses, and since when
    count: Option<(u32, std::time::Instant)>,
}

impl Presses {
    /// Counts one press more; whether the game is taken to take no keys (then the count starts afresh).
    pub(crate) fn unanswered(&mut self) -> bool {
        let (presses, since) = self.count.get_or_insert((0, std::time::Instant::now()));
        *presses += 1;
        if *presses < PAUSE_PRESSES || since.elapsed() <= PAUSE_PATIENCE {
            return false;
        }
        crate::log_warning!(LOG, "the pause menu did not open for {presses} presses: the game takes no keys, it is started again");
        self.count = None;
        true
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::base::lenient;
    use crate::bridge::ui::View;
    use serde_json::{json, Value};

    /// A screen holding one widget with these children.
    pub(crate) fn screen(widget: &str, children: Value) -> Screen {
        let view: View = lenient::model(&json!({"view": 1, "tree": {"id": 1, "type": "ls.UICanvas", "children": [
            {"id": 2, "type": "ls.UIWidget", "name": widget, "children": children}]}}));
        Screen::new(vec![view])
    }

    /// A button.
    fn button(id: i64, name: &str, text: &str, enabled: bool) -> Value {
        json!({"id": id, "type": "ls.LSButton", "name": name, "enabled": enabled, "children": [{"id": id + 1000, "type": "TextBlock", "text": text}]})
    }

    #[test]
    fn a_first_start_s_licence_agreement_is_accepted() {
        let eula = screen("Eula", json!([button(3, "ToSButton", "Terms of Service", true), button(4, "PrivacyButton", "Privacy Policy", true), button(5, "AcceptBtn", "Accept", true)]));
        assert_eq!(decide(&eula, &Context::default()), Some(Act::Click { id: 5, why: "accepting the licence agreement of a first start" }));
        assert!(matches!(decide(&screen("Eula", json!([])), &Context::default()), Some(Act::Wait { .. })), "not before its button is there");
        let explicit = screen("SensitiveSettings", json!([{"id": 6, "type": "ls.LSComboBox", "name": "comboBox", "selected": 1, "count": 2}, button(7, "NextButton", "Continue", true)]));
        assert_eq!(decide(&explicit, &Context::default()), Some(Act::Click { id: 7, why: "going on from the explicit content question of a first start" }), "the game's own answer is left");
        let gamma = screen("GammaCalibration", json!([button(8, "AcceptButton", "Accept", true), button(9, "ResetButtonFirstTimeSetup", "Reset Gamma", true)]));
        assert_eq!(decide(&gamma, &Context::default()), Some(Act::Click { id: 8, why: "accepting the gamma of a first start as it is" }));
    }

    #[test]
    fn a_fade_that_takes_no_input_is_told_and_the_menu_is_clicked_open() {
        let black = screen(
            "ScreenFade",
            json!([{"id": 5, "type": "Grid", "name": "Root", "children": [{"id": 6, "type": "Control", "name": "Spinner"}, {"id": 7, "type": "ls.LSInputBinding", "name": "BlockingInput"}]}]),
        );
        assert!(faded(&black));
        assert!(!faded(&screen("ScreenFade", json!([]))), "the empty fade is always there");
        let hud = screen("HudIndicator", json!([button(9, "GameMenuBtn", "", true)]));
        assert_eq!(pause_menu(&hud), Act::Click { id: 9, why: "opening the pause menu (to load a save)" });
        assert!(matches!(pause_menu(&black), Act::Key { key: "escape", .. }));
    }

    #[test]
    fn the_tutorials_are_unticked_before_the_question_is_accepted() {
        let ask = screen(
            "Dialog_box",
            json!([{"id": 30, "type": "ls.LSCheckBox", "checked_raw": [true, true], "children": [{"id": 31, "type": "TextBlock", "text": "Turn on pop-ups"}]}, button(32, "Btn", "Accept", true)]),
        );
        assert_eq!(decide(&ask, &Context::default()), Some(Act::Click { id: 30, why: NO_TUTORIALS }));
        let after = Context { just_did: Some(NO_TUTORIALS), ..Context::default() };
        assert_eq!(decide(&ask, &after), Some(Act::Click { id: 32, why: "closing a notice" }));
    }

    #[test]
    fn reactions_are_told_by_their_names() {
        assert!(["Shield", "Divine Strike: Radiant", "Opportunity Attack", "Infernal Legacy: Hellish Rebuke"].iter().all(|r| worth_taking(r)));
        assert!(["Sneak Attack (Critical Hit)", "Divine Strike on Critical: Radiant", "Improved Warding Flare", "Riposte"].iter().all(|r| worth_taking(r)));
        assert!(!["Shield of Faith", "Bend Luck", "Lucky", "Misty Escape", "Protection from Evil and Good"].iter().any(|r| worth_taking(r)));
        // (The tadpoles' powers that ask: three of the names stood broken over two lines, and were declined for it.)
        assert!(["Luck of the Far Realms", "Psionic Backlash", "Charm", "Projected Ward", "Dampen Elements"].iter().all(|r| worth_taking(r)));
        assert!(REACTIONS.iter().all(|name| !name.contains('\n') && !name.contains("  ")), "a name is one line");
    }

    #[test]
    fn the_main_menu_continues_or_starts_anew() {
        let fresh = screen("MainMenu", json!([button(10, "NewGameButton", "New Game", true), button(11, "LoadGameButton", "Load Game", false)]));
        assert_eq!(decide(&fresh, &Context::default()), Some(Act::Click { id: 10, why: "starting a new game" }));
        let saved = screen("MainMenu", json!([button(9, "ContinueButton", "Continue", true), button(10, "NewGameButton", "New Game", true)]));
        assert_eq!(decide(&saved, &Context::default()), Some(Act::Click { id: 9, why: "continuing the latest save" }));
        // (A side branch's credits rolled: the run is loaded by its save's number, not gone on with from the last save, the branch's.)
        let after = screen("MainMenu", json!([button(9, "ContinueButton", "Continue", true), button(11, "LoadGameButton", "Load Game", true)]));
        let back = Context { reload: true, exact: Some((true, 1291)), ..Context::default() };
        assert_eq!(decide(&after, &back), Some(Act::Click { id: 11, why: "loading a save from the main menu" }));
        assert_eq!(decide(&after, &Context { reload: true, ..Context::default() }), Some(Act::Click { id: 9, why: "continuing the latest save" }));
    }

    #[test]
    fn a_book_read_is_closed() {
        let book = screen("Book", json!([button(30, "BookCloseBtn", "", true)]));
        assert_eq!(decide(&book, &Context::default()), Some(Act::Click { id: 30, why: "closing the book" }));
    }

    #[test]
    fn a_reward_is_accepted() {
        let reward = screen("RewardPanel", json!([button(20, "CloseButton", "Accept", true), button(21, "InventoryButton", "Show Inventory", true)]));
        assert_eq!(decide(&reward, &Context::default()), Some(Act::Click { id: 20, why: "accepting a reward" }));
    }

    #[test]
    fn explorer_is_chosen_then_the_game_starts() {
        let balanced = screen("DMSettings", json!([{"id": 5, "type": "ListBox", "name": "PresetList", "selected": 1, "count": 5}, button(6, "ConfirmBtn", "Start Game", true)]));
        assert_eq!(decide(&balanced, &Context::default()), Some(Act::Select { id: 5, index: 0, why: "choosing the difficulty" }));
        let tactician = Context { difficulty: Difficulty::Tactician, ..Context::default() };
        assert_eq!(decide(&balanced, &tactician), Some(Act::Select { id: 5, index: 2, why: "choosing the difficulty" }));
        let explorer = screen("DMSettings", json!([{"id": 5, "type": "ListBox", "name": "PresetList", "selected": 0, "count": 5}, button(6, "ConfirmBtn", "Start Game", true)]));
        assert_eq!(decide(&explorer, &Context::default()), Some(Act::Click { id: 6, why: "starting the game" }));
    }

    #[test]
    fn character_creation_goes_through_its_pages() {
        let first = screen("CharacterCreation", json!([button(20, "GameplayProceedButton", "", true)]));
        assert_eq!(decide(&first, &Context::default()), Some(Act::Click { id: 20, why: "keeping the default character" }));
        let naming = screen("CharacterCreation", json!([button(21, "namingToCompanion", "", true), button(22, "Btn", "Don't Reset", true)]));
        assert_eq!(decide(&naming, &Context::default()), Some(Act::Click { id: 22, why: "answering a pop-up" }), "the pop-up first");
        let last = screen("CharacterCreation", json!([button(23, "ventureForth", "", true)]));
        assert_eq!(decide(&last, &Context::default()), Some(Act::Click { id: 23, why: "venturing forth" }));
    }

    #[test]
    fn a_fallen_party_loads_the_newest_save() {
        let over = screen("Dialog_box", json!([{"id": 40, "type": "TextBlock", "name": "Title", "text": "Game Over"}, button(41, "Btn", "Main Menu", true), button(42, "Btn", "Load Game", true)]));
        assert_eq!(decide(&over, &Context::default()), Some(Act::Click { id: 42, why: "the party fell: loading a save" }));
        let saves = screen(
            "LoadGame",
            json!([{"id": 45, "type": "ls.LSListBox", "name": "PlaythroughSavegames", "selected": 0, "count": 8}, button(43, "CloseBtn", "Cancel", true), button(44, "LoadSaveBtn", "Load Game", true)]),
        );
        assert_eq!(decide(&saves, &Context::default()), Some(Act::Click { id: 44, why: "loading the save" }));
        assert_eq!(decide(&saves, &Context { saves_back: 2, ..Context::default() }), Some(Act::Select { id: 45, index: 2, why: "picking an older save (the party fell on the newer ones)" }));
        assert_eq!(decide(&saves, &Context { saves_back: 20, ..Context::default() }), Some(Act::Select { id: 45, index: 7, why: "picking an older save (the party fell on the newer ones)" }));
    }

    #[test]
    fn a_question_is_answered_yes_only_when_the_bot_asked() {
        let q = screen("Dialog_box", json!([{"id": 50, "type": "TextBlock", "text": "Do you want to end the day?"}, button(51, "Btn", "Yes", true), button(52, "Btn", "No", true)]));
        assert_eq!(decide(&q, &Context { confirm: true, ..Context::default() }), Some(Act::Click { id: 51, why: "confirming what the bot asked for" }));
        assert_eq!(decide(&q, &Context::default()), Some(Act::Click { id: 52, why: "declining a question the bot did not ask for" }));
    }

    #[test]
    fn the_long_rest_takes_supplies_then_starts() {
        let camp = |picked: &str| {
            screen("MakeCamp", json!([{"id": 70, "type": "TextBlock", "text": picked}, button(71, "AutoSelectBtn", "Auto-Select", true), button(72, "StartRestBtn", "Long Rest", true)]))
        };
        assert_eq!(decide(&camp("0/40"), &Context::default()), Some(Act::Click { id: 71, why: CHOOSE_SUPPLIES }));
        assert_eq!(decide(&camp("40/40"), &Context::default()), Some(Act::Click { id: 72, why: "starting the long rest" }));
        let after = Context { just_did: Some(CHOOSE_SUPPLIES), ..Context::default() };
        assert_eq!(decide(&camp("0/40"), &after), Some(Act::Click { id: 72, why: PARTIAL_REST }), "no supplies: a partial rest");
        let short = Context { larder_short: true, ..Context::default() };
        assert_eq!(decide(&camp("0/40"), &short), Some(Act::Click { id: 72, why: PARTIAL_REST }), "a short larder is kept: nothing is picked");
        assert_eq!(decide(&camp("40/40"), &short), Some(Act::Click { id: 72, why: "starting the long rest" }));
        let sparing = Context { sparing: true, ..Context::default() };
        assert_eq!(decide(&camp("0/40"), &sparing), Some(Act::Click { id: 72, why: SPARING_REST }), "nothing to mend: the supplies are kept");
        let refused = Context { larder_short: true, just_did: Some(PARTIAL_REST), ..Context::default() };
        assert_eq!(decide(&camp("0/40"), &refused), Some(Act::Click { id: 71, why: CHOOSE_SUPPLIES }), "the window still stands: the game picks what there is");
    }

    #[test]
    fn a_reaction_asked_for_is_declined_unless_it_is_worth_taking() {
        let popup = screen("ReactionDecisionPopup", json!([{"id": 60, "type": "ToggleButton", "name": "ReactButton"}, button(61, "DoNotReactButton", "Do Not React", true)]));
        assert_eq!(decide(&popup, &Context::default()), Some(Act::Click { id: 61, why: "declining a reaction" }));
        let luck = json!({"id": 60, "type": "ToggleButton", "name": "ReactButton", "enabled": true, "children": [{"id": 62, "type": "TextBlock", "name": "Name", "text": "Bend Luck"}]});
        let popup = screen("ReactionDecisionPopup", json!([luck, button(61, "DoNotReactButton", "Do Not React", true)]));
        assert_eq!(decide(&popup, &Context::default()), Some(Act::Click { id: 61, why: "declining a reaction" }));
        let reckless = json!({"id": 60, "type": "ToggleButton", "name": "ReactButton", "enabled": true, "children": [{"id": 62, "type": "TextBlock", "name": "Name", "text": "Reckless Attack"}]});
        let popup = screen("ReactionDecisionPopup", json!([reckless, button(61, "DoNotReactButton", "Do Not React", true)]));
        assert_eq!(decide(&popup, &Context::default()), Some(Act::Click { id: 60, why: "taking a reaction worth taking" }));
        let backlash = json!({"id": 60, "type": "ToggleButton", "name": "ReactButton", "enabled": true, "children": [{"id": 62, "type": "TextBlock", "name": "Name", "text": "Psionic Backlash"}]});
        let popup = screen("ReactionDecisionPopup", json!([backlash, button(61, "DoNotReactButton", "Do Not React", true)]));
        assert_eq!(decide(&popup, &Context::default()), Some(Act::Click { id: 60, why: "taking a reaction worth taking" }));
        let alive = Context { taken_alive: true, ..Context::default() };
        assert_eq!(decide(&popup, &alive), Some(Act::Click { id: 61, why: "declining a reaction" }), "the hag is to lie out cold, not dead");
        let confirmed = screen("ReactionDecisionPopup", json!([reckless, button(63, "AcceptReactButton", "Confirm", true), button(61, "DoNotReactButton", "Do Not React", true)]));
        let picked = Context { just_did: Some(TAKING_A_REACTION), ..Context::default() };
        assert_eq!(decide(&confirmed, &picked), Some(Act::Click { id: 63, why: "confirming the reaction taken" }));
    }

    #[test]
    fn a_hireling_asked_for_is_chosen_and_hired_and_the_screen_is_closed_otherwise() {
        let item = |id: i64, enabled: bool| json!({"id": id, "type": "ListBoxItem", "enabled": enabled});
        let list = |selected: i64| json!({"id": 70, "type": "ListBox", "name": "presetOrigins", "selected": selected, "count": 2, "children": [item(71, false), item(72, true)]});
        let hiring = Context { hiring: Hiring::Anybody, ..Context::default() };
        let fresh = screen("Henchmen", json!([list(-1), button(80, "FinishButton", "Finish", false)]));
        assert_eq!(decide(&fresh, &hiring), Some(Act::Select { id: 70, index: 1, why: HIRING }), "the first class not hired already");
        let chosen = screen("Henchmen", json!([list(1), button(80, "FinishButton", "Finish", true)]));
        assert_eq!(decide(&chosen, &hiring), Some(Act::Click { id: 80, why: "hiring the hireling chosen" }));
        let bard = Context { hiring: Hiring::TheBard, ..Context::default() };
        assert_eq!(decide(&fresh, &bard), Some(Act::Select { id: 70, index: BARD_AT, why: HIRING_THE_BARD }));
        assert_eq!(decide(&chosen, &bard), Some(Act::Click { id: 80, why: "hiring the hireling chosen" }));
        assert!(matches!(decide(&chosen, &Context::default()), Some(Act::Key { key: "escape", .. })), "a hireling nobody asked for is not hired");
    }

    #[test]
    fn the_splash_screen_is_passed_with_a_key() {
        assert_eq!(decide(&screen("SplashScreen", json!([])), &Context::default()), Some(Act::Key { key: "space", why: "passing the splash screen (press any key)" }));
    }

    #[test]
    fn a_new_playthrough_goes_by_the_main_menu() {
        let fresh = Context { new_game: true, ..Context::default() };
        let paused = screen("GameMenu", json!([button(30, "ResumeButton", "Resume", true), button(31, "MainMenuButton", "Main Menu", true)]));
        assert_eq!(decide(&paused, &fresh), Some(Act::Click { id: 31, why: "leaving for the main menu (a new playthrough)" }));
        let menu = screen("MainMenu", json!([button(9, "ContinueButton", "Continue", true), button(10, "NewGameButton", "New Game", true)]));
        assert_eq!(decide(&menu, &fresh), Some(Act::Click { id: 10, why: "starting a new playthrough" }));
    }

    #[test]
    fn menus_in_the_way_are_closed_and_the_game_itself_is_left_alone() {
        assert_eq!(decide(&screen("GameMenu", json!([button(30, "ResumeButton", "Resume", true)])), &Context::default()), Some(Act::Click { id: 30, why: "closing the pause menu" }));
        assert_eq!(decide(&screen("HotBar", json!([])), &Context::default()), None);
    }

    #[test]
    fn saves_of_a_timeline_gone_back_from_are_never_picked() {
        let name = |text: &str| json!({"id": 1, "type": "TextBlock", "text": text});
        let saves = screen(
            "LoadGame",
            json!([{"id": 45, "type": "ls.LSListBox", "name": "PlaythroughSavegames", "selected": 0, "count": 4, "children": [name("Quicksave 243 - Wilderness"), name("Quicksave 242 - Wilderness"), name("Quicksave 241 - Wyrm's Crossing"), name("Autosave 80 - Wyrm's Crossing")]}, button(44, "LoadSaveBtn", "Load Game", true)]),
        );
        let spoilt = Context { saves_back: 1, skip: (242, 242), ..Context::default() };
        assert_eq!(decide(&saves, &spoilt), Some(Act::Select { id: 45, index: 2, why: "picking an older save (the party fell on the newer ones)" }), "past the spoilt one");
        let aside = Context { saves_back: 0, aside: vec![(true, 243), (true, 241)], ..Context::default() };
        assert_eq!(decide(&saves, &aside), Some(Act::Select { id: 45, index: 1, why: "picking an older save (the party fell on the newer ones)" }), "not one laid aside");
        assert_eq!(decide(&saves, &Context { saves_back: 1, ..aside }), Some(Act::Select { id: 45, index: 3, why: "picking an older save (the party fell on the newer ones)" }));
        let older = Context { saves_back: 3, floor: (242, 81), ..Context::default() };
        assert_eq!(decide(&saves, &older), Some(Act::Select { id: 45, index: 1, why: "picking an older save (the party fell on the newer ones)" }), "no further back than the floor");
        assert_eq!(
            decide(&saves, &Context { saves_back: 3, ..Context::default() }),
            Some(Act::Select { id: 45, index: 3, why: "picking an older save (the party fell on the newer ones)" }),
            "no floor: any save"
        );
    }
}
