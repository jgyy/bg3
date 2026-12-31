//! Taking the levels the party has earned, as a player takes them: the button on a member's portrait opens its
//! level-up screen, whatever the screen asks to be chosen is chosen there, and the screen's Accept takes the level.
//!
//! A choice still open shows in the screen's tabs as a count short of what is asked ("Spells 0/2"): that tab is
//! opened and the best of its icons clicked, by the level and school of magic their data tells. A level is never taken by the story's `RequestAutoLevel`, which takes it with nothing
//! chosen (a wizard came to level 4 so with the six spells it began with, and nobody had its feat). A screen asking
//! for something the bot cannot choose is written down in the state folder and closed, its level left for later.

mod offered;
mod paths;

use std::time::{Duration, Instant};

use serde_json::json;

use crate::bridge::ui::{Node, Screen};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::{Player, Step};
use crate::{log_debug, log_info, log_warning};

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
const PACE: Duration = Duration::from_millis(350);
/// How long the screen's opening show ("Level Up!", then its panel slid from the middle of the screen to the left) is given at the
/// longest: two seconds and a half of it, left alone. A click of the mouse in the middle of it strands the panel half way, where it
/// takes no click at all: such a screen is closed and opened anew. (A warlock's two invocations were clicked at for a minute and a half
/// so, and every other level waited out the twenty seconds the stranded show was taken to last, 2026-12-16.)
const SLIDES: Duration = Duration::from_secs(8);
/// How many times a screen whose panel does not come to its place is opened anew before it is worked as it stands.
const STRANDED: u32 = 2;
/// How long after it came up a level that asks for nothing is accepted: that goes through the button's own method, whatever slides.
const SKIP_AFTER: Duration = Duration::from_secs(2);
/// How long the screen of a level accepted is given to make way for the next level's, at most.
const MAKES_WAY: Duration = Duration::from_secs(4);
/// How many times boxes are clicked to no effect before the screen is closed and opened anew, and how many screens in a row are before the level is left for a while ([`LATER`]): the story goes on
/// meanwhile. (Wyll's second level was opened and closed for twelve minutes, 2026-12-30.)
const DEAF: (u32, u32) = (3, 3);
/// The screen's title: the class and the level taken ("Warlock Lv 3").
const TITLE: &str = "ClassText";
/// The panel the choices are made in, and how far from the screen's left edge its own left edge is at most once it has come to its place, in shares of the screen's width: it stands at 0.31 of
/// it while the show is on, and at 0.09 once that is over. (Told by where it says "Health Increased", which is gone with the first tab opened: Karlach's screen was taken for stranded twice
/// over, and Wyll's was clicked at in the middle of its show from then on, for eight minutes: "got levelling up selection bug fix it", the user, 2026-12-30.)
const PANEL: (&str, f64) = ("LeftPanels", 0.2);
/// How long a tab (the feats', the spells') is left to build its list after a click, before it is clicked again: it builds it in under a second when
/// the click was taken, and the show takes none at first (a click lost to it cost each member five seconds, 2026-12-15).
const TAB_BUILDS: Duration = Duration::from_millis(1200);
/// How long a level-up screen may stay up without its level taken before it is closed.
const SCREEN_TIME: Duration = Duration::from_secs(90);
/// How long one may stay up with nothing on it changing (it asks for what the bot cannot choose) before it is.
const AT_A_LOSS: Duration = Duration::from_secs(8);
/// How long a level whose screen asked for more than the bot could give is left before its screen is tried again.
const LATER: Duration = Duration::from_secs(300);
/// How long after a click on a portrait's button the screen is given before it is clicked again.
const OPENING: Duration = Duration::from_millis(1500);
/// How many clicks in a row a level-up screen that does not come up is given before its level is left for a while.
const OPENED: u32 = 6;
/// How long after a click on an icon the next is clicked.
const CHOSEN: Duration = Duration::from_millis(350);
/// The schools of magic worth most, best first (a spell's name is not to be read off the screen: its level and school
/// are).
const SCHOOLS: [&str; 8] = ["Evocation", "Abjuration", "Transmutation", "Illusion", "Conjuration", "Enchantment", "Necromancy", "Divination"];
/// What is ticked first in a choice made by ticking: a battle master's attacks (none asks a reaction of the player
/// at each blow), a warlock's pact and invocations (Wyll the hero: the tome, its cantrips fixed and nothing to summon or bind; the
/// tongue of beasts at will from the first, and of the dead from the ninth level, as the player asked; a liar's and a persuader's
/// tongue for his talks, bg3.wiki, Warlock), a hunter's ways, a sorcerer's metamagic (a second spell a turn, a second target; bg3.wiki, Metamagic. The Dark Urge's
/// second level took the first two of the list, 2026-12-23: Careful, for blasts it had none of, and Distant).
const PICKS: [&str; 26] = [
    // (A Wildheart's: all blows but the mind's halved in a rage, then a hunter's strikes.)
    "Bear Heart",
    "Rage: Bear Heart",
    "Aspect of the Beast: Tiger",
    "Tiger",
    "Metamagic: Quickened Spell",
    "Metamagic: Twinned Spell",
    "Metamagic: Heightened Spell",
    "Metamagic: Distant Spell",
    "Pact of the Tome",
    "Trip Attack",
    "Menacing Attack",
    "Disarming Attack",
    "Pushing Attack",
    "Agonising Blast",
    "Beast Speech",
    "Repelling Blast",
    "Whispers of the Grave",
    "Beguiling Influence",
    "Devil's Sight",
    "Lifedrinker",
    "Fiendish Vigour",
    "Thirsting Blade",
    "Colossus Slayer",
    "Multiattack Defence",
    "Whirlwind Attack",
    "Uncanny Dodge",
];
/// The spells worth most of what a level offers, best first, by their names' letters ([`offered::names`]): those the bot's fights make the most of (`combat::blasts`,
/// `combat::tactics`). A spell told by none of them goes by its school.
const WISHED_SPELLS: [&str; 24] = [
    "chainlightning",
    "disintegrate",
    "coneofcold",
    "holdmonster",
    "icestorm",
    "blight",
    "fireball",
    "lightningbolt",
    "haste",
    "scorchingray",
    "shatter",
    "holdperson",
    "mistystep",
    "mirrorimage",
    "magicmissile",
    "chromaticorb",
    "magearmour",
    "magearmor",
    "shield",
    "thunderwave",
    "burninghands",
    "firebolt",
    "rayoffrost",
    "chilltouch",
];
/// The data class of a spell on offer.
const SPELL: &str = "VMCharacterCreationSpell";
/// What a level that offers a feat takes, by the class and the level it is offered at, for a weapon in two hands, a bow, or spells the mind is to be kept
/// on; where the feat wished is not on offer, two points of the ability the class lives by (the list's first entry, which asks for the points on the same
/// screen, [`ability`]). None of them asks for anything further. (Every feat went to ability points, whoever took it: at the twelfth level Lae'zel dealt
/// thirteen points a blow where the ten of a heavy weapon's master were hers to add, and "the game bot is too weak to even play on balance mode", the
/// user, 2026-12-23.)
const FEAT_PLAN: [(&str, i64, &str); 13] = [
    ("Fighter", 6, GREAT_WEAPONS),
    ("Fighter", 12, "Savage Attacker"),
    ("Barbarian", 8, GREAT_WEAPONS),
    ("Paladin", 8, GREAT_WEAPONS),
    ("Ranger", 8, "Sharpshooter"),
    ("Rogue", 10, "Alert"),
    ("Monk", 12, "Alert"),
    ("Cleric", 4, WAR_CASTER),
    ("Druid", 4, WAR_CASTER),
    ("Wizard", 12, WAR_CASTER),
    ("Sorcerer", 12, WAR_CASTER),
    ("Warlock", 12, WAR_CASTER),
    ("Bard", 12, WAR_CASTER),
];
/// The feat of ten points more a blow with a heavy weapon, and of a blow more after a critical one or a kill.
const GREAT_WEAPONS: &str = "Great Weapon Master";
/// The feat of a mind better kept on a spell under blows.
const WAR_CASTER: &str = "War Caster";
/// What is taken where neither the plan's feat nor the points are on offer, best first.
const OTHER_FEATS: [&str; 3] = ["Tough", "Alert", "Savage Attacker"];
/// The feat list's entry that gives two ability points.
const ABILITY_IMPROVEMENT: &str = "Ability Improvement";
/// The panel that asks for the ability points, and the text of how many are spent of how many.
const ABILITY_PANEL: &str = "abilitySelection";
/// The feat tab, shown while a feat is due.
const FEAT_TAB: &str = "featTab";
/// The tab of the skills a level has taken up (a bard's expertise at the third and the tenth): it tells no count of what is still to be chosen.
const SKILLS_TAB: &str = "abilityTab";
/// The button that opens the list of the skills in that tab.
const SKILLS_LIST: &str = "editSkillsButton";
/// The column of that list a level's expertise is ticked in.
const EXPERTISE: &str = "selectableExpertiseCheckboxes";
/// The skills one is made an expert in, best first, as the game names them: what the party's talks and the bard's playing are rolled by.
const EXPERT: [&str; 8] = ["Performance", "Persuasion", "SleightOfHand", "Deception", "Stealth", "Perception", "Intimidation", "Insight"];
/// The same for a rogue, who plays no lute: what Astarion talks and picks his way through the story by, when he leads.
const ROGUE_S: [&str; 8] = ["Persuasion", "Deception", "SleightOfHand", "Perception", "Stealth", "Intimidation", "Insight", "Performance"];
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
    /// when they last changed
    changed: Option<Instant>,
    /// whether the screen's panel has slid to its place
    settled: bool,
    /// how many screens in a row were closed for a panel that did not
    stranded: u32,
    /// how many screens in a row were closed because they took no click
    deaf: u32,
    /// how many clicks in a row on a portrait's button brought no level-up screen
    opened: u32,
    /// the level just accepted, as the screen's title tells it (the next one's screen comes up in its place)
    taken: Option<String>,
    /// how many times boxes were ticked without the screen's texts changing for it
    ticked: u32,
    /// when a tab was last clicked (a click again before its list is built starts it over)
    tab_clicked: Option<Instant>,
    /// the level whose tab of skills was opened, as the screen's title tells it
    skills_of: Option<String>,
    /// the boxes of its list ticked so far
    experts: Vec<i64>,
    /// how many times a path of the class was reached for in this level's screen
    paths: u32,
}

impl Levels {
    /// Whether a level-up screen was worked, or opened, later than `seen`.
    pub(super) fn worked_after(&self, seen: Instant) -> bool {
        self.acted.is_some_and(|at| at > seen)
    }
}

impl Levels {
    /// Whether a level-up screen is up (nobody walks then: the game may run at its fastest).
    pub fn up(&self) -> bool {
        self.screen.is_some()
    }

    /// Forgets what was under way (a game loaded: its screens are gone with it).
    pub fn loaded(&mut self) {
        *self = Levels::default();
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
        (player.story.levels.screen, player.story.levels.settled, player.story.levels.taken) = (None, false, None);
        return open(player, screen);
    };
    // (A fight that broke out with the screen up (or that the bot heard of only now) comes first: it is closed.)
    if fighting(player)? {
        log_info!(LOG, "a fight is on: the level-up screen is closed for after it");
        player.story.levels.screen = None;
        player.bridge.input(&json!([{ "key": "escape" }]))?;
        return Ok(Some(Step::Acted("closed the level-up screen for a fight".into())));
    }
    player.story.levels.opened = 0;
    let since = *player.story.levels.screen.get_or_insert_with(Instant::now);
    if player.story.levels.acted.is_some_and(|t| t.elapsed() < PACE) {
        return Ok(Some(Step::Waited("the level-up screen is up".into())));
    }
    player.story.levels.acted = Some(Instant::now());
    // (Several levels due come one after the other in the same window, each with a show of its own.)
    if player.story.levels.taken.is_some() {
        if title(window) == player.story.levels.taken && since.elapsed() < MAKES_WAY {
            return Ok(Some(Step::Waited("the next level's screen comes up".into())));
        }
        (player.story.levels.taken, player.story.levels.screen) = (None, Some(Instant::now()));
        return Ok(Some(Step::Waited("the level-up screen opens its show".into())));
    }
    if note(player, window) {
        (player.story.levels.ticked, player.story.levels.changed) = (0, Some(Instant::now()));
    }
    if player.story.levels.ticked >= DEAF.0 {
        log_info!(LOG, "the level-up screen takes no click: closed, to be opened anew");
        // (The next one's show is waited out again, however many before it were stranded.)
        (player.story.levels.screen, player.story.levels.settled, player.story.levels.ticked, player.story.levels.stranded) = (None, false, 0, 0);
        player.story.levels.deaf += 1;
        if player.story.levels.deaf >= DEAF.1 {
            log_warning!(LOG, "{} level-up screens in a row took no click: the level is left for {} s", DEAF.1, LATER.as_secs());
            (player.story.levels.failed, player.story.levels.deaf) = (Some(Instant::now()), 0);
        }
        player.bridge.input(&json!([{ "key": "escape" }]))?;
        return Ok(Some(Step::Acted("closed a deaf level-up screen".into())));
    }
    if !player.story.levels.settled && slid(screen, window) {
        (player.story.levels.settled, player.story.levels.stranded) = (true, 0);
    }
    if !player.story.levels.settled && player.story.levels.stranded < STRANDED {
        // (Nor is a path wished for, or a feat, reached for in the show, though the level could be accepted as the game proposes it.)
        let as_proposed = accept(window).is_some() && !paths::asked(window);
        if since.elapsed() < SKIP_AFTER || (since.elapsed() < SLIDES && !as_proposed) {
            return Ok(Some(Step::Waited("the level-up screen opens its show".into())));
        }
        if !as_proposed {
            log_info!(LOG, "the level-up screen's panel has not come to its place in {:.0} s: closed, to be opened anew", since.elapsed().as_secs_f64());
            (player.story.levels.screen, player.story.levels.stranded) = (None, player.story.levels.stranded + 1);
            player.bridge.input(&json!([{ "key": "escape" }]))?;
            return Ok(Some(Step::Acted("closed a stranded level-up screen".into())));
        }
    }
    if since.elapsed() <= SCREEN_TIME {
        if let Some(step) = paths::choose(player, window)? {
            return Ok(Some(step));
        }
        if let Some(step) = choose(player, window)? {
            return Ok(Some(step));
        }
        if let Some(step) = ability(player, window)? {
            return Ok(Some(step));
        }
        if let Some(step) = feat(player, window)? {
            return Ok(Some(step));
        }
        if let Some(step) = skills(player, window)? {
            return Ok(Some(step));
        }
    }
    if let Some(accept) = accept(window) {
        log_info!(LOG, "the level is taken in its screen, {:.1} s in ({:?})", since.elapsed().as_secs_f64(), accept.first_text());
        player.bridge.ui_act(&json!({ "click": { "id": accept.id } }))?;
        (player.story.levels.screen, player.story.levels.settled, player.story.levels.taken) = (None, false, title(window));
        (player.story.levels.paths, player.story.levels.stranded, player.story.levels.deaf) = (0, 0, 0);
        return Ok(Some(Step::Acted("accepted a level in its screen".into())));
    }
    if since.elapsed() <= SCREEN_TIME && player.story.levels.changed.is_none_or(|t| t.elapsed() < AT_A_LOSS || since.elapsed() < AT_A_LOSS) {
        return Ok(Some(Step::Waited("the level-up screen is up".into())));
    }
    log_info!(LOG, "the level-up screen asks for more than the bot can choose: closed, its level is left for later");
    player.story.levels.failed = Some(Instant::now());
    player.bridge.input(&json!([{ "key": "escape" }]))?;
    Ok(Some(Step::Acted("closed the level-up screen".into())))
}

/// The class and the level the screen is for, as its title tells.
fn title(window: &Node) -> Option<String> {
    window.named(TITLE).and_then(|t| t.text.clone())
}

/// The button that takes the level, once the screen allows it (it is greyed out while a choice is open).
fn accept(window: &Node) -> Option<&Node> {
    window.walk().into_iter().find(|n| n.is_button() && n.enabled != Some(false) && n.texts().iter().any(|t| ACCEPT.iter().any(|a| t.eq_ignore_ascii_case(a))))
}

/// Opens the level-up screen of a member whose portrait shows a level due, out of fights and talks.
fn open(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    let Some(button) = screen.named(BUTTON).filter(|b| b.enabled != Some(false)) else { return Ok(None) };
    // (Nor while a book lies open over the packs, whose own such button is the first found: clicked under it seventy times over, two and a half minutes long, till the book was closed by hand,
    // 2026-12-31.)
    if super::gear::covered(screen) {
        return Ok(None);
    }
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
    player.story.levels.opened += 1;
    if player.story.levels.opened > OPENED {
        log_warning!(LOG, "the level-up screen does not open: the level is left for {} s", LATER.as_secs());
        (player.story.levels.failed, player.story.levels.opened) = (Some(Instant::now()), 0);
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
    // (Each main tab has lists of these names of its own: a ranger's prey, asked for under "Subclass", went unseen behind the empty list
    // of the first tab, and Minsc's third level was stared at for a minute and a half, 2026-12-16.)
    for list in CHOICES.iter().flat_map(|name| window.all_named(name)) {
        if let Some((i, missing)) = list.all_named("selection").iter().enumerate().find_map(|(i, s)| short(s.text.as_deref()).map(|m| (i, m))) {
            return Some((list, i, missing));
        }
    }
    let tabs = window.named(TABS)?;
    tabs.all_named("mainTab").iter().enumerate().find_map(|(i, tab)| short(tab.named("selection").and_then(|s| s.text.as_deref())).map(|m| (tabs, i, m)))
}

/// Whether the screen's panel stands in its place on the left, the opening show over.
fn slid(screen: &Screen, window: &Node) -> bool {
    let Some([_, _, width, _]) = screen.walk().first().and_then(|n| n.rect) else { return false };
    window.named(PANEL.0).and_then(|panel| panel.rect).is_some_and(|[left, ..]| left < PANEL.1 * width)
}

/// Makes the next of the screen's open choices: its tab opened, then the best of its icons clicked, by the level and
/// school their data tells (the screen's tooltips come up only for a window that has the focus). The tab is opened with the mouse,
/// as the feat tab is. The step, or None when the screen shows no choice the bot knows how to make.
fn choose(player: &mut Player, window: &Node) -> Result<Option<Step>, BridgeError> {
    let Some((list, tab, missing)) = open_choice(window) else { return Ok(None) };
    if list.selected != Some(tab as i64) {
        if let Some(at) = items(list).get(tab).and_then(|item| item.centre()) {
            return click_tab(player, at, "a choice of the level").map(Some);
        }
        player.bridge.ui_act(&json!({ "select": { "id": list.id, "index": tab } }))?;
        return Ok(Some(Step::Acted("opened a choice of the level".into())));
    }
    let all = Screen::new(player.bridge.ui_all()?);
    let Some(drawn) = all.widgets().into_iter().find(|w| w.contains(WIDGET)).and_then(|w| all.widget(w)) else { return Ok(None) };
    let mut shown: Vec<(i64, String, i64)> = Vec::new();
    for icon in drawn.all_named(ICON).into_iter().filter(|n| n.is_button()) {
        if let Some((level, school)) = spell_of(player, icon)? {
            shown.push((level, school, icon.id));
        }
    }
    let class = CLASSES.into_iter().find(|class| of_class(drawn, class)).unwrap_or_default();
    let names = offered::names(class, &shown.iter().map(|(level, school, _)| (*level, school.clone())).collect::<Vec<_>>());
    log_debug!(LOG, "the spells on offer to a {class}: {:?}", shown.iter().zip(&names).map(|((level, school, _), name)| format!("{level} {}", name.unwrap_or(school))).collect::<Vec<_>>());
    let wish = |name: Option<&str>| name.and_then(|name| WISHED_SPELLS.iter().position(|w| *w == name)).unwrap_or(WISHED_SPELLS.len());
    let rank = |school: &str| SCHOOLS.iter().position(|k| *k == school).unwrap_or(SCHOOLS.len());
    let mut offered: Vec<Offer> = shown.iter().zip(names).map(|((level, school, id), name)| (-level, wish(name), rank(school), *id)).collect();
    offered.sort_unstable();
    let chosen: Vec<Offer> = offered.into_iter().take(missing as usize).collect();
    if chosen.is_empty() {
        if player.story.levels.tab_clicked.is_some_and(|t| t.elapsed() < TAB_BUILDS) {
            return Ok(Some(Step::Waited("a tab of the level-up screen builds its list".into())));
        }
        return tick(player, &all, drawn, missing);
    }
    for (level, wish, school, id) in &chosen {
        let (school, wish) = (SCHOOLS.get(*school).unwrap_or(&"other"), WISHED_SPELLS.get(*wish).unwrap_or(&"none wished for by name"));
        log_info!(LOG, "choosing a level {} {school} spell in the level-up screen ({wish})", -level);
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
    player.story.levels.ticked += 1;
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

/// A spell on offer, as the choice sorts them: its level below zero, its ranks in [`WISHED_SPELLS`] and in [`SCHOOLS`], and its icon.
type Offer = (i64, usize, usize, i64);

/// The level and the school of the spell `icon` offers, from its data (on a part of the icon drawn by its template), which tell no more of it: its name is found by
/// [`offered::names`].
fn spell_of(player: &Player, icon: &Node) -> Result<Option<(i64, String)>, BridgeError> {
    for part in icon.walk().into_iter().filter(|n| n.kind == "Control") {
        let data = player.bridge.ui_data(part.id)?;
        if data.class.ends_with(SPELL) {
            let level = data.value("Level").and_then(serde_json::Value::as_i64).unwrap_or(0);
            return Ok(Some((level, data.value("SpellSchool").and_then(serde_json::Value::as_str).unwrap_or_default().to_string())));
        }
    }
    Ok(None)
}

/// The classes whose spells are told by name.
const CLASSES: [&str; 3] = ["Sorcerer", "Wizard", "Warlock"];

/// Whether the level taken in the screen `window` is one of `class` ("Level 5 Sorcerer").
fn of_class(window: &Node, class: &str) -> bool {
    window.walk().into_iter().filter_map(|n| n.text.as_deref()).any(|t| t.starts_with("Level ") && t.trim_end().ends_with(class))
}

/// How the window's mouse coordinates go for the screen's: those are the UI canvas's, which may be drawn smaller.
fn scale(player: &Player, screen: &Screen) -> Result<f64, BridgeError> {
    Ok(canvas_scale(player, screen)?.unwrap_or(1.0))
}

/// The window's width over the canvas's, as much as the game tells of them (None when either is not told): what a point of the screen is
/// multiplied by for the mouse.
pub(crate) fn canvas_scale(player: &Player, screen: &Screen) -> Result<Option<f64>, BridgeError> {
    Ok(match (player.bridge.sdl_window()?, screen.walk().first().and_then(|n| n.rect)) {
        (Some([width, _]), Some([_, _, canvas, _])) if canvas > 0.0 => Some(width / canvas),
        _ => None,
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

/// Makes the choice behind the tab of skills, where the level cannot be taken and nothing with a count is left to choose: the tab is opened, then the list
/// of the skills by its button, and there as many as the level asks for are ticked in the column of the expertise (`CharacterLevelUp.xaml` and
/// `CCLib_k.xaml` of the game's files). (Withers' bard stood at the ninth level: the tenth asks for two skills to be an expert in, 2026-12-22. The user:
/// "level it up to 12 then for that bard".)
fn skills(player: &mut Player, window: &Node) -> Result<Option<Step>, BridgeError> {
    if accept(window).is_some() || open_choice(window).is_some() || window.named(FEAT_TAB).is_some_and(|_| window.named(FEATS).is_none()) {
        return Ok(None);
    }
    let of = title(window);
    let drawn = |n: &&Node| n.rect.is_some_and(|r| r[2] > 0.0 && r[3] > 0.0);
    if let Some(column) = window.all_named(EXPERTISE).into_iter().find(drawn) {
        return expert(player, column, if of.as_deref().is_some_and(|of| of.contains("Rogue")) { ROGUE_S } else { EXPERT });
    }
    if player.story.levels.skills_of == of {
        let Some(at) = window.all_named(SKILLS_LIST).into_iter().find(drawn).and_then(Node::centre) else { return Ok(None) };
        return click_tab(player, at, "the list of skills").map(Some);
    }
    let Some(at) = window.named(SKILLS_TAB).and_then(|tab| tab.named("mainTab").unwrap_or(tab).centre()) else { return Ok(None) };
    let step = click_tab(player, at, "the tab of skills")?;
    if matches!(step, Step::Acted(_)) {
        (player.story.levels.skills_of, player.story.levels.experts) = (of, Vec::new());
    }
    Ok(Some(step))
}

/// Ticks one more skill of the expertise's `column`, the `wished` ones ([`EXPERT`]) first; None when none is left to tick (the level is to be taken then).
fn expert(player: &mut Player, column: &Node, wished: [&str; 8]) -> Result<Option<Step>, BridgeError> {
    let mut open: Vec<(usize, String, i64, [f64; 2])> = Vec::new();
    for each in column.all_named("checkBox") {
        let Some(at) = each.centre().filter(|_| !player.story.levels.experts.contains(&each.id)) else { continue };
        let data = player.bridge.ui_data(each.id)?;
        let is = |name: &str| data.value(name).and_then(serde_json::Value::as_bool);
        if is("Selected") == Some(true) || is("Enabled") == Some(false) {
            continue;
        }
        let words: Vec<String> = data.properties.iter().filter_map(|p| p.value.as_str()).map(|v| v.replace(' ', "")).collect();
        let rank = wished.iter().position(|skill| words.iter().any(|w| w.eq_ignore_ascii_case(skill)));
        open.push((rank.unwrap_or(wished.len()), rank.map_or_else(|| format!("a skill ({})", words.join(", ")), |r| wished[r].to_string()), each.id, at));
    }
    open.sort_by_key(|(rank, _, id, _)| (*rank, *id));
    let Some((_, name, id, at)) = open.into_iter().next() else { return Ok(None) };
    let (x, y) = (at[0].round() as i32, at[1].round() as i32);
    log_info!(LOG, "an expert in {name} from now on, chosen in the level-up screen with a click at [{x}, {y}]");
    player.bridge.input(&json!([{ "move": [x - 4, y - 4] }, { "wait": 2 }, { "move": [x, y] }, { "wait": 2 }, { "click": [x, y] }]))?;
    player.story.levels.experts.push(id);
    player.story.levels.changed = Some(Instant::now());
    Ok(Some(Step::Acted("chose what the level asks".into())))
}

/// The items of a list, in order (those its panel holds: a tab's own sub-tabs are not among them).
fn items(list: &Node) -> Vec<&Node> {
    list.walk().into_iter().find(|n| n.kind == "VirtualizingStackPanel").map(|panel| panel.children.iter().collect()).unwrap_or_default()
}

/// Where in `list` the item that holds `id` stands.
fn place(list: &Node, id: i64) -> Option<usize> {
    items(list).iter().position(|item| item.walk().iter().any(|n| n.id == id))
}

/// Opens the tab drawn about `at` (`what` it is, for the log) with the mouse, and waits for its list: clicked again only where the
/// click was lost on the show.
fn click_tab(player: &mut Player, at: [f64; 2], what: &str) -> Result<Step, BridgeError> {
    if player.story.levels.tab_clicked.is_some_and(|t| t.elapsed() < TAB_BUILDS) {
        return Ok(Step::Waited("a tab of the level-up screen builds its list".into()));
    }
    player.story.levels.tab_clicked = Some(Instant::now());
    // (Whole numbers: the bridge takes no others for a place on the screen.)
    let (x, y) = (at[0].round() as i32, at[1].round() as i32);
    log_info!(LOG, "opening {what} in the level-up screen with a click at [{x}, {y}]");
    player.bridge.input(&json!([{ "move": [x - 8, y - 8] }, { "wait": 4 }, { "click": [x, y] }]))?;
    Ok(Step::Acted(format!("opened {what}")))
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
        let Some(at) = tab.centre() else { return Ok(None) };
        return click_tab(player, at, "the feat tab").map(Some);
    };
    let class = window.named("classInfo").and_then(|n| n.text.as_deref()).unwrap_or_default();
    let Some(row) = wished(class).iter().find_map(|w| list.walk().into_iter().find(|n| n.text.as_deref() == Some(*w))) else {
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

/// The feats a level is to take, best first, by what the screen says of the class and the level ("Level 6 Fighter"): the plan's for them, the ability points,
/// then the others.
fn wished(class: &str) -> Vec<&'static str> {
    let level = class.split_whitespace().find_map(|word| word.parse::<i64>().ok());
    let planned = FEAT_PLAN.iter().filter(|(of, at, _)| class.contains(of) && level == Some(*at)).map(|(.., feat)| *feat);
    planned.chain([ABILITY_IMPROVEMENT]).chain(OTHER_FEATS).collect()
}

/// The highest level a character reaches in the game.
pub(crate) const TOP_LEVEL: i64 = 12;

/// Whether every one of the party stands at [`TOP_LEVEL`]: no enemy struck down and no ground walked brings anything then, and a
/// level's plain ground is not roamed for it, nor its stragglers hunted (the places the story and the user's rules want, areas,
/// quests, chests and fights of a guide, still are).
pub(crate) fn capped(player: &mut Player) -> Result<bool, BridgeError> {
    let party = crate::play::party::party(player)?;
    for member in &party {
        if player.bridge.level(member)?.is_none_or(|level| level < TOP_LEVEL) {
            return Ok(false);
        }
    }
    Ok(!party.is_empty())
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

    /// A level-up screen whose panel stands `left` from the screen's left edge.
    fn sliding(left: f64) -> Screen {
        Screen::new(vec![lenient::model(&json!({"tree": {"id": 1, "type": "Grid", "rect": [0.0, 0.0, 2560.0, 1600.0], "children": [
            {"id": 2, "type": "TextBlock", "name": "ClassText", "text": "Warlock Lv 3"},
            {"id": 3, "type": "StackPanel", "name": "LeftPanels", "rect": [left, 45.0, 950.0, 1413.0]}]}}))])
    }

    #[test]
    fn the_panel_is_in_its_place_only_once_it_has_slid_to_the_left() {
        // (As measured: 800 from the left while the show is on, 237 once it is over.)
        let (middle, left) = (sliding(800.0), sliding(237.0));
        assert!(!slid(&middle, middle.walk()[0]));
        assert!(slid(&left, left.walk()[0]));
        assert_eq!(title(left.walk()[0]).as_deref(), Some("Warlock Lv 3"));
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
    fn a_spell_wished_for_goes_by_its_name() {
        let rank = |name: &str| WISHED_SPELLS.iter().position(|w| *w == name);
        assert!(rank("fireball") < rank("lightningbolt") && rank("shatter").is_some());
        assert_eq!(rank("daylight"), None, "what lights a room wins no fight");
        assert!(WISHED_SPELLS.iter().all(|w| w.chars().all(|c| c.is_ascii_lowercase())), "wished for as the lists have them");
    }

    #[test]
    fn a_feat_is_taken_by_the_class_and_the_level() {
        assert_eq!(wished("Level 4 Fighter")[0], ABILITY_IMPROVEMENT, "to hit first");
        assert_eq!(wished("Level 6 Fighter")[..2], [GREAT_WEAPONS, ABILITY_IMPROVEMENT], "then to hurt; the points where it is not on offer");
        assert_eq!(wished("Level 4 Cleric")[0], WAR_CASTER, "whose guardians last as long as its mind is on them");
        assert_eq!(wished("Level 8 Ranger")[0], "Sharpshooter");
        assert_eq!(wished("Level 8 Warlock")[0], ABILITY_IMPROVEMENT);
        assert_eq!(wished("Level 12 Wizard")[0], WAR_CASTER);
        assert_eq!(wished("")[0], ABILITY_IMPROVEMENT, "a class not told");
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

    #[test]
    fn a_choice_open_under_another_tab_is_found_behind_the_first_tab_s_empty_list() {
        // (As a hunter's third level had it: the first tab's list of passives is empty, the subclass's asks for one.)
        let tree: Value = json!({"id": 1, "type": "ls.UIWidget", "name": "CharacterLevelUp", "children": [{"id": 2, "type": "ListBox", "name": "gameplayTabs", "children": [
            {"id": 3, "type": "ListBoxItem", "children": [{"id": 4, "type": "ListBox", "name": "subTabsPassivesList", "selected": -1}]},
            {"id": 5, "type": "ListBoxItem", "children": [{"id": 6, "type": "ListBox", "name": "subTabsPassivesList", "selected": -1, "children": [
                {"id": 7, "type": "TextBlock", "name": "label", "text": "Hunter's Prey"}, {"id": 8, "type": "TextBlock", "name": "selection", "text": "0/1"}]}]}]}]});
        let view: View = lenient::model(&json!({"view": 1, "tree": tree}));
        let screen = Screen::new(vec![view]);
        assert_eq!(open_choice(screen.widget("CharacterLevelUp").unwrap()).map(|(list, tab, missing)| (list.id, tab, missing)), Some((6, 0, 1)));
    }
}
