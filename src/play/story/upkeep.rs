//! Keeping the party fit: the levels it earned, and rest when it is hurt or out of spells.
//!
//! Levels are taken as a player takes them, in the game's own screen for it ([`levels`]: the button on the portrait,
//! then the screen's Accept); a screen that asks for more than its Accept is left for later and written down, never
//! got round with the story's `RequestAutoLevel` (which takes a level with nothing chosen: no spells, no feat). Out of fights and dialogs, a party member below half their hit points
//! calls for a rest: a short rest while the game allows one (two between long rests), else a long rest; casters out of
//! spell slots call for a long rest too. Rests are asked for as the HUD's Rest menu does (its items), and the game's
//! question ("Do you want to end the day?") is confirmed by the menus, since the bot asked (see
//! [`crate::play::Player::asked`]). A long rest takes the party to camp and plays the night's scenes (dialogs, answered
//! as any other); a rest asked for in camp goes by the camp's supplies screen and its night (whoever wishes to speak
//! is talked to, then the day is ended); the party wakes in camp and leaves it by the same menu's camp item.

use std::time::{Duration, Instant};

use serde_json::json;

use super::walkthrough::{Goal, GALE, SHADOWHEART};
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.upkeep");

/// How often the party is offered the levels it earned.
const LEVEL_EVERY: Duration = Duration::from_secs(20);
/// The button on a party member's portrait that opens its level-up screen (shown while a level is due).
const LEVEL_BUTTON: &str = "LevelUpButton";
/// What the button that takes a level says in its screen.
const LEVEL_ACCEPT: [&str; 3] = ["Accept", "Level Up", "Confirm"];
/// How often the level-up screen is clicked in.
const LEVEL_CLICK_EVERY: Duration = Duration::from_secs(2);
/// How long a level-up screen may stay up without its level taken before it is closed.
const LEVEL_SCREEN_TIME: Duration = Duration::from_secs(25);
/// How long a level whose screen asked for more than the bot could give is left before its screen is tried again.
const LEVEL_LATER: Duration = Duration::from_secs(600);
/// Below this share of their hit points, a party member calls for a rest (at half, the party walked on at just
/// over half and into its next fight so).
const HURT: f64 = 0.65;
/// How long after leaving camp the party stands in the world again.
const SETTLED: Duration = Duration::from_secs(5);
/// The share of their hit points every party member has when the party is fresh enough for a hard fight.
const FRESH: f64 = 0.9;
/// The share of their hit points below which a party member is worn enough to spend a spare night's supplies on.
const SPARED: f64 = 0.8;
/// The share of their spell slots the casters have when the party is fresh enough for a hard fight.
const FRESH_SLOTS: f64 = 0.75;
/// The share of the casters' spell slots below which the party takes a long rest.
const SLOTS_LOW: f64 = 0.2;
/// How long after asking for a rest it is not asked again (the rest takes a while to start).
const REST_EVERY: Duration = Duration::from_secs(90);
/// How long after the camp's supplies fell short no long rest is asked for.
const STARVED: Duration = Duration::from_secs(20 * 60);
/// How many times a companion waiting in camp is asked along before the party goes on without it.
const ASKS_ALONG: usize = 3;
/// How often a companion waiting in camp is asked along.
const ASK_ALONG_EVERY: Duration = Duration::from_secs(10);
/// The status of a character that is down (and can be helped up).
const DOWNED: &str = "DOWNED";
/// How long after a long rest is asked for the party is in camp at the latest, if the asking took.
const REST_START: Duration = Duration::from_secs(25);
/// How long a long rest asked for may take before the bot stops waiting for it (camp, the night's scenes, the rest).
const REST_TIMEOUT: Duration = Duration::from_secs(300);
/// How long after asking to leave camp it is not asked again (the party is moved out over a few seconds).
const LEAVE_EVERY: Duration = Duration::from_secs(20);
/// The companions whose spells the fights lean on.
const CASTERS: [&str; 2] = [GALE, SHADOWHEART];
/// The flag the camp sets for its night (talks around the fire, then sleep).
const NIGHT: &str = "GLO_CAMP_State_NightMode_fb53edc2-9a89-4ad2-af83-20b5fe425cdd";
/// Withers, who comes to camp with words for the party.
const WITHERS: &str = "S_GLO_JergalAvatar_0133f2ad-e121-4590-b5f0-a79413919805";
/// Answers that ask Withers to raise the fallen.
const RAISE: &[&str] = &["resurrect", "raise", "revive", "bring back", "fallen"];

/// How far around the host the camp's people are.
const CAMP: f64 = 40.0;
/// How long the bot leaves the camp's night between two of its doings (a talk takes a moment to start).
const NIGHT_PACE: Duration = Duration::from_secs(6);

/// How far from somebody in camp the host may speak to them at most, where no walk leads nearer.
const TALK_AT_MOST: f64 = 4.5;
/// How often the host's walk up to somebody in camp is looked at.
const WALK_PACE: Duration = Duration::from_millis(1200);
/// How many looks the host's walk up to somebody in camp is given before they are left be.
const WALKS_UP: u32 = 25;
/// How long a helper is given to reach a downed party member and help them up before being asked again.
const HELP_EVERY: Duration = Duration::from_secs(6);
/// How near a downed party member the helper walks before helping (Help is a touch).
const HELP_REACH: f64 = 2.0;

/// What the upkeep remembers.
#[derive(Debug, Clone, Default)]
pub struct Upkeep {
    /// when the camp's supplies last fell short of a whole night's rest (another long rest mends no more until
    /// there is more to eat)
    pub short_of_supplies: Option<Instant>,
    /// when the party was last offered its levels
    last_level_up: Option<Instant>,
    /// the level each party member was last seen at
    levels: std::collections::HashMap<String, i64>,
    /// since when a level has been due (the button for it shown on a portrait)
    level_due: Option<Instant>,
    /// since when the level-up screen has been up
    level_screen: Option<Instant>,
    /// whether what the level-up screen shows was logged
    level_shown: bool,
    /// the texts of the level-up screen as last written down
    level_texts: Vec<String>,
    /// when the level-up button or screen was last clicked
    level_clicked: Option<Instant>,
    /// when a level-up screen was last given up on
    level_failed: Option<Instant>,
    /// the host's level when the enemies the party fell to were last given another try
    retried: Option<i64>,
    /// when a rest was last asked for
    last_rest: Option<Instant>,
    /// when a companion waiting in camp was last asked along
    asked_along: Option<Instant>,
    /// the companions asked along, once for each asking
    asks: Vec<&'static str>,
    /// when leaving camp was last asked for
    last_leave: Option<Instant>,
    /// whether the rest last asked for was a long one
    long: bool,
    /// how many long rests had ended when the last was asked for
    rests_ended: i64,
    /// those talked to this night
    talked: Vec<String>,
    /// the one the host is walking up to in the camp's night
    going_to: Option<String>,
    /// when the day's end was last asked for in the camp's night (None: to be asked for now)
    day_ended: Option<Instant>,
    /// how many looks the host has been walking up to the one it means to talk to
    walked_up: u32,
    /// when the bot last did something in the camp's night
    last_night: Option<Instant>,
    /// when the game was last asked whether it is night in camp
    night_asked: Option<Instant>,
    /// when the bot last did something to raise a fallen companion
    last_raise: Option<Instant>,
    /// when a downed party member was last helped up
    last_help: Option<Instant>,
    /// whether someone was helped up since the last save (the save waits until all are up)
    helped: bool,
    /// the objective the party last rested for before pursuing it (a hard fight is gone into rested, once)
    rested_for: Option<&'static str>,
    /// the objective a rest is called for now (it counts as rested for once the rest is asked of the game)
    resting_for: Option<&'static str>,
    /// when the party last left camp (the game is saved once it stands in the world again)
    left_camp: Option<Instant>,
    /// when the party was last looked at for the day's spells
    day_spells: Option<Instant>,
    /// the day's spell just cast, until it is seen to have taken hold
    day_cast: Option<DayCast>,
    /// the day's spells that did not take hold (who, which): not cast again in this run
    day_refused: std::collections::BTreeSet<(String, &'static str)>,
    /// the scroll of revivify being read
    reviving: Option<Reviving>,
    /// how many readings raised nobody
    revive_tries: u32,
    /// why a rest was last called for, and when that was told (told once, not at every look)
    rest_said: Option<(String, Instant)>,
}

impl Upkeep {
    /// Forgets what was under way (a game loaded: a rest asked for, a night's talks, a raising are gone with it).
    pub fn loaded(&mut self) {
        *self = Upkeep { last_level_up: self.last_level_up, day_refused: std::mem::take(&mut self.day_refused), ..Upkeep::default() };
    }
}

/// A kind of rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rest {
    /// a short rest (half the hit points back, some abilities)
    Short,
    /// a long rest (everything back; it ends the day, in camp)
    Long,
}

/// Helps a downed party member up, as a player does out of a fight (a living member walks over and uses Help); once
/// nobody is down, the game is saved if a fight's save waited for it. The step, or None when nobody is down.
fn help_up(player: &mut Player) -> Result<Option<Step>, BridgeError> {
    let mut down = None;
    let mut helper = None;
    for member in super::party(player)? {
        // (The dead are not helped up: they are raised, by a scroll or by Withers.)
        if player.bridge.is("IsDead", &member)? {
            continue;
        }
        match player.bridge.hitpoints(&member)? {
            // (Down, not merely at no hit points: the story's own damage can leave a character standing with
            // none, whom no helping hand does anything for: a rest does.)
            Some(0) if down.is_none() && player.bridge.has_status(&member, DOWNED)? => down = Some(member),
            Some(hp) if hp > 0 && helper.is_none() => helper = Some(member),
            _ => {}
        }
    }
    let Some(down) = down else {
        if std::mem::take(&mut player.story.upkeep.helped) {
            log_info!(LOG, "everybody is up: saving the game (quicksave)");
            player.save()?;
        }
        return Ok(None);
    };
    let Some(helper) = helper else { return Ok(None) };
    if player.story.upkeep.last_help.is_some_and(|t| t.elapsed() < HELP_EVERY) {
        return Ok(Some(Step::Waited(format!("{helper} helps {down} up"))));
    }
    player.story.upkeep.last_help = Some(Instant::now());
    player.story.upkeep.helped = true;
    if player.bridge.distance(&helper, &down)?.is_some_and(|d| d > HELP_REACH) {
        log_info!(LOG, "{helper} goes over to {down}, who is down");
        super::travel::join(player, &helper, &down)?;
        return Ok(Some(Step::Acted("went over to a downed ally".into())));
    }
    log_info!(LOG, "{helper} helps {down} up");
    player.bridge.call("UseSpell", &[json!(helper), json!("Target_Help"), json!(down), json!(down), json!(0)])?;
    Ok(Some(Step::Acted("helped a downed ally up".into())))
}

/// A scroll of revivify (its template): what a party carries against a member's death.
pub(crate) const REVIVIFY_SCROLL: &str = "LOOT_SCROLL_Revivify_c1c3e4fb-d68c-4e10-afdc-d4550238d50e";
/// The spell the scroll holds.
const REVIVIFY: &str = "Teleportation_Revivify_Scroll";
/// How near the dead the reader of the scroll walks, and from how far it reads at most where no walk leads nearer.
const REVIVE_REACH: (f64, f64) = (3.0, 8.0);
/// How long a reading of the scroll is given to raise the dead before it is read again.
const REVIVE_TIME: Duration = Duration::from_secs(8);
/// How many readings that raise nobody the bot makes before it leaves the dead to other means.
const REVIVE_TRIES: u32 = 3;

/// A scroll being read over a dead party member.
#[derive(Debug, Clone)]
struct Reviving {
    /// who reads it
    reader: String,
    /// over whom
    dead: String,
    /// since when
    since: Instant,
}

/// The party's dead (the host among them) and its living, each by name.
fn dead_and_living(player: &Player, host: &str) -> Result<(Vec<String>, Vec<String>), BridgeError> {
    let (mut dead, mut living) = (Vec::new(), Vec::new());
    for member in std::iter::once(host.to_string()).chain(player.story.companions()) {
        if !crate::bridge::osi::same(&member, host) && !player.bridge.in_party(&member)? {
            continue;
        }
        if player.bridge.is("IsDead", &member)? {
            dead.push(member);
        } else if player.bridge.hitpoints(&member)?.is_some_and(|hp| hp > 0) {
            living.push(member);
        }
    }
    Ok((dead, living))
}

/// How many scrolls of revivify the party's living members carry between them (one each is all that is asked: a
/// second in the same pack is found once the first is read).
pub(crate) fn revivify_scrolls(player: &Player, host: &str) -> Result<usize, BridgeError> {
    let (_, living) = dead_and_living(player, host)?;
    let mut scrolls = 0;
    for member in &living {
        if player.bridge.item_in_inventory(REVIVIFY_SCROLL, member)?.is_some() {
            scrolls += 1;
        }
    }
    Ok(scrolls)
}

/// Raises a dead party member with a scroll of revivify, as a player does: a living member who carries one walks up
/// to the dead and reads it (the scroll is spent once the dead stands again: the story's call that casts its spell
/// does not take it). The step, or None when nobody is dead, no scroll is left, or the readings raised nobody.
fn revive(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if let Some(r) = player.story.upkeep.reviving.clone() {
        if !player.bridge.is("IsDead", &r.dead)? {
            log_info!(LOG, "{} stands again: {}'s scroll of revivify is spent", r.dead, r.reader);
            player.bridge.call("TemplateRemoveFrom", &[json!(REVIVIFY_SCROLL), json!(r.reader), json!(1)])?;
            player.story.upkeep.reviving = None;
            player.story.upkeep.revive_tries = 0;
            return Ok(Some(Step::Acted("raised a fallen party member".into())));
        }
        if r.since.elapsed() < REVIVE_TIME {
            return Ok(Some(Step::Waited("a scroll of revivify is being read".into())));
        }
        player.story.upkeep.reviving = None;
    }
    if player.story.upkeep.revive_tries >= REVIVE_TRIES {
        return Ok(None);
    }
    let (dead, living) = dead_and_living(player, host)?;
    let Some(fallen) = dead.first() else {
        player.story.upkeep.revive_tries = 0;
        return Ok(None);
    };
    let mut reader = None;
    for member in &living {
        if player.bridge.item_in_inventory(REVIVIFY_SCROLL, member)?.is_some() {
            reader = Some(member.clone());
            break;
        }
    }
    let Some(reader) = reader else { return Ok(None) };
    if !super::travel::walk_up(player, &reader, fallen, REVIVE_REACH.0, REVIVE_REACH.1, "raising the fallen")? {
        return Ok(Some(Step::Acted(format!("{reader} walks up to {fallen}, who is dead"))));
    }
    log_info!(LOG, "{reader} reads a scroll of revivify over {fallen}");
    player.story.upkeep.revive_tries += 1;
    player.bridge.use_spell(&reader, REVIVIFY, fallen)?;
    player.story.upkeep.reviving = Some(Reviving { reader, dead: fallen.clone(), since: Instant::now() });
    Ok(Some(Step::Acted("read a scroll of revivify".into())))
}

/// Writes down what the level-up screen shows (the whole of the game's UI, as the bridge reads it) in the bot's
/// state folder, each time its texts change: a screen the bot cannot work yet is one to learn from.
fn note_level_screen(player: &mut Player, texts: &[&str]) {
    let shown: Vec<String> = texts.iter().map(|t| t.to_string()).collect();
    if player.story.upkeep.level_texts == shown {
        return;
    }
    player.story.upkeep.level_texts = shown;
    let Some(dir) = player.state_dir.as_ref().map(|d| d.join("screens")) else { return };
    let Ok(tree) = player.bridge.post("/ui/tree", &json!({})) else { return };
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let file = dir.join(format!("levelup-{at}.json"));
    if std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&file, tree.to_string()).is_ok() {
        log_info!(LOG, "the level-up screen as it stands is written to {}", file.display());
    }
}

/// Takes the levels the party has earned, as a player takes them: the button on a member's portrait opens its
/// level-up screen (the game shows the button while a level is due), and the screen is gone through to its Accept.
/// A screen that asks for more than that (spells to pick, a feat) is closed after a while and its level left to be
/// taken later: never by the story's call, which takes a level with nothing chosen (a wizard came to level 4 so
/// with the six spells it began with, and nobody had its feat). The step, or None when no level is due and no such
/// screen is up.
pub fn levels(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    let window = screen.widgets().into_iter().find(|w| w.contains("LevelUp")).and_then(|w| screen.widget(w));
    if let Some(window) = window {
        let since = *player.story.upkeep.level_screen.get_or_insert_with(Instant::now);
        if !player.story.upkeep.level_shown {
            player.story.upkeep.level_shown = true;
            let buttons: Vec<String> =
                window.walk().into_iter().filter(|n| n.is_button() && !n.name.is_empty()).map(|n| format!("{}{}", n.name, if n.enabled == Some(false) { " (off)" } else { "" })).collect();
            log_info!(
                LOG,
                "the level-up screen {} is up: its texts {:?}, its buttons {:?}",
                window.name,
                window.texts().into_iter().take(60).collect::<Vec<_>>(),
                buttons.into_iter().take(60).collect::<Vec<_>>()
            );
        }
        if player.story.upkeep.level_clicked.is_some_and(|t| t.elapsed() < LEVEL_CLICK_EVERY) {
            return Ok(Some(Step::Waited("the level-up screen is up".into())));
        }
        player.story.upkeep.level_clicked = Some(Instant::now());
        note_level_screen(player, &window.texts());
        let accept = window.walk().into_iter().find(|n| n.is_button() && n.enabled != Some(false) && n.texts().iter().any(|t| LEVEL_ACCEPT.iter().any(|a| t.eq_ignore_ascii_case(a))));
        if let Some(accept) = accept {
            log_info!(LOG, "the level is taken in its screen ({:?})", accept.first_text());
            player.bridge.ui_act(&json!({ "click": { "id": accept.id } }))?;
            return Ok(Some(Step::Acted("accepted a level in its screen".into())));
        }
        if since.elapsed() > LEVEL_SCREEN_TIME {
            log_info!(LOG, "the level-up screen asks for more than its Accept: closed, its level is left for later");
            player.story.upkeep.level_failed = Some(Instant::now());
            player.bridge.input(&json!([{ "key": "escape" }]))?;
            return Ok(Some(Step::Acted("closed the level-up screen".into())));
        }
        return Ok(Some(Step::Waited("the level-up screen is up".into())));
    }
    player.story.upkeep.level_screen = None;
    player.story.upkeep.level_shown = false;
    let Some(button) = screen.named(LEVEL_BUTTON).filter(|b| b.enabled != Some(false)) else {
        player.story.upkeep.level_due = None;
        return Ok(None);
    };
    player.story.upkeep.level_due.get_or_insert_with(Instant::now);
    let failed = player.story.upkeep.level_failed.is_some_and(|t| t.elapsed() < LEVEL_LATER);
    if failed || player.state.in_combat() || player.state.in_dialog() || player.story.upkeep.level_clicked.is_some_and(|t| t.elapsed() < LEVEL_CLICK_EVERY * 2) {
        return Ok(None);
    }
    player.story.upkeep.level_clicked = Some(Instant::now());
    log_info!(LOG, "a level is due: opening the level-up screen from the portrait");
    player.bridge.ui_act(&json!({ "click": { "id": button.id } }))?;
    Ok(Some(Step::Acted("opened a level-up screen".into())))
}

/// Notes the levels the party has taken.
fn level_up(player: &mut Player) -> Result<(), BridgeError> {
    if player.story.upkeep.last_level_up.is_some_and(|t| t.elapsed() < LEVEL_EVERY) {
        return Ok(());
    }
    player.story.upkeep.last_level_up = Some(Instant::now());
    for member in super::party(player)? {
        let Some(after) = player.bridge.level(&member)? else { continue };
        let before = player.story.upkeep.levels.insert(member.clone(), after);
        if before.is_some_and(|b| b != after) {
            log_info!(LOG, "{member} levelled up: {after}");
            if !player.story.hunt.too_strong.is_empty() {
                // Stronger now: the enemies the party fell to are worth another try.
                log_info!(LOG, "the party is stronger: the enemies it fell to may be fought again");
                player.story.hunt.too_strong.clear();
            }
        }
    }
    Ok(())
}

/// The rest the party needs now, if any.
fn rest_needed(player: &mut Player, host: &str) -> Result<Option<Rest>, BridgeError> {
    let mut hurt = None;
    let (mut left, mut full) = (0.0, 0.0);
    for member in super::party(player)? {
        if let (Some(hp), Some(max)) = (player.bridge.hitpoints(&member)?, player.bridge.max_hitpoints(&member)?) {
            // (The dead need raising, not rest: a rest does not bring them back.)
            if max > 0 && hp > 0 && (hp as f64) < HURT * max as f64 && hurt.is_none() {
                hurt = Some(format!("{member} is at {hp}/{max} hit points"));
            }
        }
        if CASTERS.iter().any(|c| crate::bridge::osi::same(c, &member)) {
            // (What the casters have left by the bot's own books: the engine charges the story's calls nothing.)
            let (has, rested) = crate::play::combat::budget::slots(player, &member)?;
            left += has;
            full += rested;
        }
    }
    // (The camp's supplies fell short a while ago: a night there mends half, and the next no more. No long rest
    // is asked for until there may be more to eat.)
    let starved = player.story.upkeep.short_of_supplies.is_some_and(|t| t.elapsed() < STARVED);
    if let Some(why) = hurt {
        let short = player.state.short_rest.contains(crate::bridge::osi::guid(host));
        if short || !starved {
            let said = format!("{why}: {} rest", if short { "short" } else { "long" });
            if player.story.upkeep.rest_said.as_ref().is_none_or(|(what, at)| *what != said || at.elapsed() > REST_EVERY) {
                log_info!(LOG, "{said}");
                player.story.upkeep.rest_said = Some((said, Instant::now()));
            }
            return Ok(Some(if short { Rest::Short } else { Rest::Long }));
        }
    }
    if starved {
        return Ok(None);
    }
    // A night to spare is spent on going into a hunt's fights fresh. (And those the party fell to worn are worth
    // another try once it is whole: once a level.)
    if player.story.current().is_some_and(|o| o.goal == Goal::Hunt) {
        let mut worn = full > 0.0 && left < FRESH_SLOTS * full;
        for member in super::party(player)? {
            if let (Some(hp), Some(max)) = (player.bridge.hitpoints(&member)?, player.bridge.max_hitpoints(&member)?) {
                worn |= max > 0 && hp > 0 && (hp as f64) < SPARED * max as f64;
            }
        }
        if worn && crate::play::trade::supplies(player)? >= crate::play::trade::STOCK {
            log_info!(LOG, "the camp has a night's supplies to spare and the party is worn ({left:.0} of {full:.0} spell slots left): long rest before the hunt");
            let level = player.bridge.level(host)?;
            if player.story.upkeep.retried != level && !player.story.hunt.too_strong.is_empty() {
                log_info!(LOG, "rested whole, the party may fight again the enemies it fell to");
                player.story.upkeep.retried = level;
                player.story.hunt.too_strong.clear();
            }
            return Ok(Some(Rest::Long));
        }
    }
    // A fight the walkthrough knows to be a hard one is gone into rested: a long rest first (once for the
    // objective: what a rest does not mend, another will not either), when the party is not near its best.
    if let Some(name) = player.story.current().filter(|o| o.rested && player.story.upkeep.rested_for != Some(o.name)).map(|o| o.name) {
        let mut worn = full > 0.0 && left < FRESH_SLOTS * full;
        for member in super::party(player)? {
            if let (Some(hp), Some(max)) = (player.bridge.hitpoints(&member)?, player.bridge.max_hitpoints(&member)?) {
                worn |= max > 0 && (hp as f64) < FRESH * max as f64;
            }
        }
        if worn {
            // (Told once; counted as taken once it was asked for, see `step`: a rest called for while the game
            // was saving used to be forgotten, and the party went into the hard fight as it was.)
            let said = format!("{name}: a hard fight ahead and the party is worn ({left:.0} of {full:.0} spell slots left): long rest first");
            if player.story.upkeep.rest_said.as_ref().is_none_or(|(what, at)| *what != said || at.elapsed() > REST_EVERY) {
                log_info!(LOG, "{said}");
                player.story.upkeep.rest_said = Some((said, Instant::now()));
            }
            player.story.upkeep.resting_for = Some(name);
            return Ok(Some(Rest::Long));
        }
        player.story.upkeep.rested_for = Some(name);
    }
    if full > 0.0 && left <= SLOTS_LOW * full {
        log_info!(LOG, "the casters are nearly out of spell slots ({left:.0} of {full:.0} left): long rest");
        return Ok(Some(Rest::Long));
    }
    Ok(None)
}

/// How long the day's end, asked for, is given to begin before somebody is talked to first.
const END_TIME: Duration = Duration::from_secs(14);

/// The camp's night: the day is ended as the HUD's End Day does (`EndTheDayRequested`). The story lets nobody sleep
/// while it wants somebody spoken to first (its `DB_Camp_RequiredTalks`: the game then says so and the night goes
/// on); only then is whoever is in camp talked to, the nearest first, and the day's end asked for again after each
/// talk. (Everybody used to be talked to before every night's sleep: a minute and more of each long rest.) The
/// step, or None when it is not night in camp.
fn night(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if !player.state.flags.contains(NIGHT) && player.state.in_camp(host) && player.story.upkeep.night_asked.is_none_or(|t| t.elapsed() >= NIGHT_PACE) {
        // (A game loaded in the camp's night tells nothing of the night's beginning: the game is asked. The
        // camp is not left by night, whatever the party came for: the way out is to end the day.)
        player.story.upkeep.night_asked = Some(Instant::now());
        if player.bridge.flag(NIGHT, super::NULL_GUID)? {
            log_info!(LOG, "it is night in camp (the game was loaded in it)");
            player.state.flags.insert(NIGHT.to_string());
        }
    }
    if !player.state.flags.contains(NIGHT) || !player.state.in_camp(host) {
        // (The camp's night lasts while the party is away; it is seen to when the party is back in camp.)
        player.story.upkeep.talked.clear();
        player.story.upkeep.day_ended = None;
        return Ok(None);
    }
    if player.story.upkeep.last_night.is_some_and(|t| t.elapsed() < NIGHT_PACE) || player.story.dialog_seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
        return Ok(Some(Step::Waited("the camp's night".into())));
    }
    player.story.upkeep.last_night = Some(Instant::now());
    // The day's end, asked for when the night begins and again after each talk; an asking that brings no sleep in
    // a while means somebody is to be spoken to first.
    let end_the_day = |player: &mut Player| -> Result<Option<Step>, BridgeError> {
        log_info!(LOG, "the camp's night: ending the day");
        player.story.upkeep.day_ended = Some(Instant::now());
        // (The game asks whether the day is to end: the bot is the one asking for it.)
        player.asked = Some(Instant::now());
        player.bridge.raise("EndTheDayRequested", &[json!(host)])?;
        Ok(Some(Step::Acted("ended the day".into())))
    };
    match player.story.upkeep.day_ended {
        None => return end_the_day(player),
        Some(asked) if asked.elapsed() < END_TIME => return Ok(Some(Step::Waited("the day is ending".into()))),
        Some(_) => {}
    }
    // Whoever may wish to speak (a visitor: Withers, Raphael ...; a companion) is someone of the story, near the
    // fire.
    let party = super::party(player)?;
    let mut campers: Vec<String> = player.bridge.characters_around(host, CAMP)?.into_iter().filter(|c| c.starts_with("S_") && !party.iter().any(|m| crate::bridge::osi::same(m, c))).collect();
    campers.push(WITHERS.to_string());
    campers.extend(party.into_iter().filter(|m| !crate::bridge::osi::same(m, host)));
    campers.retain(|c| !player.story.upkeep.talked.contains(c));
    // Whoever is left to talk to, the nearest first; the one the host is walking up to already before any other
    // (the game lists those around in no fixed order, and a host that turned for each new first of the list
    // crossed the camp to and fro).
    let asks: Vec<serde_json::Value> = campers.iter().flat_map(|c| [json!({ "query": "GetDistanceTo", "args": [host, c, null] }), json!({ "query": "IsDead", "args": [c, null] })]).collect();
    let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)? };
    let mut near: Vec<(f64, String)> = Vec::new();
    for (i, who) in campers.into_iter().enumerate() {
        let d = answers.get(2 * i).filter(|a| a.get("ok").and_then(serde_json::Value::as_bool) == Some(true)).and_then(|a| a.pointer("/args/2")).and_then(serde_json::Value::as_f64);
        let dead = answers.get(2 * i + 1).and_then(|a| a.pointer("/args/1")).and_then(serde_json::Value::as_i64) == Some(1);
        if let Some(d) = d.filter(|d| *d < CAMP && !dead) {
            near.push((d, who));
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let going = player.story.upkeep.going_to.take().filter(|g| near.iter().any(|(_, who)| who == g));
    if let Some(who) = going.or_else(|| near.first().map(|(_, who)| who.clone())) {
        player.story.upkeep.going_to = Some(who.clone());
        // The host walks up to whoever it speaks to, as a player's does (nobody is spoken to from across the camp).
        if !super::travel::walk_up(player, host, &who, super::TALK_NEAR, TALK_AT_MOST, "the camp's night")? {
            player.story.upkeep.walked_up += 1;
            if player.story.upkeep.walked_up > WALKS_UP {
                log_info!(LOG, "the camp's night: no way up to {who}: left be");
                player.story.upkeep.talked.push(who.clone());
                player.story.upkeep.walked_up = 0;
            }
            // (Looked at again soon: the walk goes on.)
            player.story.upkeep.last_night = Some(Instant::now() - NIGHT_PACE + WALK_PACE);
            return Ok(Some(Step::Acted(format!("walking up to {who} in camp"))));
        }
        player.story.upkeep.walked_up = 0;
        player.story.upkeep.going_to = None;
        log_info!(LOG, "the camp's night: the day does not end: talking to {who} first");
        player.story.upkeep.talked.push(who.clone());
        // (The day's end is asked for again once this talk is over.)
        player.story.upkeep.day_ended = None;
        player.bridge.talk(&who, host)?;
        return Ok(Some(Step::Acted(format!("talked to {who} in camp"))));
    }
    // (Everybody spoken to, and no sleep: asked for once more, from the start.)
    player.story.upkeep.talked.clear();
    end_the_day(player)
}

/// A companion who fell for good (dead, not down) is raised by Withers in camp (for gold): the party goes to camp
/// and he is asked; the step, or None when no companion is dead.
fn raise_the_fallen(player: &mut Player, screen: &Screen, host: &str, in_camp: bool) -> Result<Option<Step>, BridgeError> {
    let mut fallen = Vec::new();
    for c in player.story.companions() {
        if player.bridge.in_party(&c)? && player.bridge.is("IsDead", &c)? {
            fallen.push(c);
        }
    }
    let gold = player.bridge.query("PartyGetGold", &[json!(host), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(serde_json::Value::as_i64)).unwrap_or(0);
    if fallen.is_empty() || gold < 200 * fallen.len() as i64 {
        // (Without the gold, Withers can raise nobody: the player loads an older save instead.)
        if player.story.errand == Some(RAISE) {
            player.story.errand = None;
        }
        return Ok(None);
    }
    if player.story.upkeep.last_raise.is_some_and(|t| t.elapsed() < NIGHT_PACE * 2) {
        return Ok(Some(Step::Waited("raising the fallen".into())));
    }
    player.story.upkeep.last_raise = Some(Instant::now());
    if !in_camp {
        log_info!(LOG, "{fallen:?} fell for good: to camp, where Withers raises the dead");
        player.asked = Some(Instant::now());
        click(player, screen, "GoToCampItem")?;
        return Ok(Some(Step::Acted("went to camp to raise the fallen".into())));
    }
    if player.bridge.distance(host, WITHERS)?.is_some_and(|d| d < CAMP) {
        if !super::travel::walk_up(player, host, WITHERS, super::TALK_NEAR, TALK_AT_MOST, "raising the fallen")? {
            player.story.upkeep.last_raise = Some(Instant::now() - NIGHT_PACE * 2 + WALK_PACE);
            return Ok(Some(Step::Acted("walking up to Withers".into())));
        }
        log_info!(LOG, "asking Withers to raise {fallen:?}");
        player.story.errand = Some(RAISE);
        player.asked = Some(Instant::now());
        player.bridge.talk(WITHERS, host)?;
        return Ok(Some(Step::Acted("asked Withers to raise the fallen".into())));
    }
    Ok(None)
}

/// What the minimap calls the camp.
const CAMPSITE: &str = "Campsite";
/// The spells that last the day, and the status each leaves: cast once the party is rested by whoever knows them (an
/// aid for all who stand near its caster). (No mage armour: it is for those who wear no armour, and the party's
/// wizard wears what it found.)
const DAY_SPELLS: [(&str, &str); 1] = [("Shout_Aid", "AID")];
/// How often the party is looked at for the day's spells.
const DAY_SPELLS_EVERY: Duration = Duration::from_secs(30);
/// How long a day's spell is given to take hold before its caster is looked at.
const DAY_SPELL_TIME: Duration = Duration::from_secs(4);

/// A day's spell just cast, until it is seen to have taken hold.
#[derive(Debug, Clone)]
struct DayCast {
    /// who cast it
    caster: String,
    /// the spell
    spell: &'static str,
    /// the status it leaves on its caster
    status: &'static str,
    /// what was written down for it
    paid: crate::play::combat::budget::Cost,
}

/// Casts the next of the day's spells that a party member knows, lacks, and has a slot for (written down as in a
/// fight); the step, or None when there is none to cast now. A spell that did not take hold (its caster was walking,
/// or the game refused it) costs nothing after all, and is left for this run.
fn day_spells(player: &mut Player) -> Result<Option<Step>, BridgeError> {
    if player.story.upkeep.day_spells.is_some_and(|t| t.elapsed() < DAY_SPELLS_EVERY) {
        return Ok(None);
    }
    player.story.upkeep.day_spells = Some(Instant::now());
    if let Some(cast) = player.story.upkeep.day_cast.take() {
        if !player.bridge.has_status(&cast.caster, cast.status)? {
            log_info!(LOG, "{}'s {} did not take hold: its cost is given back, and it is left be", cast.caster, cast.spell);
            player.combat.ledger.refund(&cast.caster, &cast.paid, cast.spell);
            player.story.upkeep.day_refused.insert((cast.caster, cast.spell));
        }
    }
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    for (spell, status) in DAY_SPELLS {
        let cost = player.combat.costs.of(spell);
        for member in super::party(player)? {
            if player.story.upkeep.day_refused.contains(&(member.clone(), spell)) || !player.bridge.has_spell(&member, spell)? || player.bridge.has_status(&member, status)? {
                continue;
            }
            let Some(paid) = crate::play::combat::budget::payable(player, &member, spell, &cost, 0.0)? else { continue };
            log_info!(LOG, "{member} casts {spell} for the day");
            player.combat.ledger.charge(&member, &paid, spell);
            player.bridge.use_spell(&member, spell, &member)?;
            player.story.upkeep.day_cast = Some(DayCast { caster: member, spell, status, paid });
            // (Looked at again soon: whether it took hold, and the next of the day's spells.)
            player.story.upkeep.day_spells = Some(Instant::now() - DAY_SPELLS_EVERY + DAY_SPELL_TIME);
            return Ok(Some(Step::Acted(format!("cast {spell} for the day"))));
        }
    }
    Ok(None)
}

/// Clicks a menu item of the HUD by name; whether it was there.
fn click(player: &mut Player, screen: &Screen, name: &str) -> Result<bool, BridgeError> {
    let Some(id) = screen.named(name).map(|n| n.id) else { return Ok(false) };
    player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
    Ok(true)
}

/// Keeps the party fit (levels, rests, the way out of camp); the step, or None when nothing is needed now.
pub fn step(player: &mut Player, screen: &Screen, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.state.resting {
        return Ok(Some(Step::Waited("the party rests".into())));
    }
    if !player.state.in_dialog() {
        if let Some(step) = night(player, host)? {
            return Ok(Some(step));
        }
    }
    let u = &player.story.upkeep;
    if u.long && u.last_rest.is_some_and(|t| t.elapsed() < REST_TIMEOUT) && player.state.rests_ended == u.rests_ended {
        // A long rest asked for takes the party to camp, then the night's scenes, then the rest itself: no other
        // order (and no leaving camp) until it ends, or it would be called off.
        let begun = player.state.in_camp(host) || player.state.in_dialog() || u.last_rest.is_some_and(|t| t.elapsed() < REST_START);
        if begun {
            return Ok(Some(Step::Waited("the long rest is under way".into())));
        }
        // (Asked for, and the party stands where it stood: the asking did not take, as right after a load.)
        log_info!(LOG, "the long rest asked for did not begin: asking again");
        player.story.upkeep.last_rest = None;
        player.story.upkeep.rested_for = None;
    }
    if player.state.in_combat() || player.state.in_dialog() {
        return Ok(None);
    }
    // (Where the host goes alone, nobody walks after it, to help it up or to raise it either: who walks there dies.)
    if !player.story.current().is_some_and(|o| o.alone) {
        if let Some(step) = help_up(player)? {
            return Ok(Some(step));
        }
        if let Some(step) = revive(player, host)? {
            return Ok(Some(step));
        }
    }
    level_up(player)?;
    if !player.state.in_camp(host) && screen.widget("Minimap").is_some_and(|w| w.texts().contains(&CAMPSITE)) {
        // (A save made in camp was loaded: no event told of the way there, but the map names the place.)
        log_info!(LOG, "the map says {CAMPSITE}: the party is in camp");
        for member in super::party(player)? {
            player.state.camp.insert(crate::bridge::osi::guid(&member).to_string());
        }
    }
    let in_camp = player.state.in_camp(host);
    if let Some(step) = raise_the_fallen(player, screen, host, in_camp)? {
        return Ok(Some(step));
    }
    let rest = if player.story.upkeep.last_rest.is_some_and(|t| t.elapsed() < REST_EVERY) { None } else { rest_needed(player, host)? };
    if rest.is_some() && player.saved_at.is_some_and(|t| t.elapsed() < super::waypoint::AFTER_SAVE) {
        // (The game is being saved: a rest asked for in the middle of it is one thing too many at once.)
        return Ok(Some(Step::Waited("the game is being saved".into())));
    }
    if let Some(rest) = rest {
        // In camp, a long rest whatever the need (the camp is where the day ends).
        let rest = if in_camp { Rest::Long } else { rest };
        if rest == Rest::Long && !in_camp && screen.named("GoToCampItem").is_some_and(|n| n.enabled == Some(false)) {
            // (Where the game lets nobody leave for camp, a trial of the Gauntlet under way, no long rest begins:
            // none is asked for, and the party goes on as it is.)
            if player.story.upkeep.last_rest.is_none() {
                log_info!(LOG, "no way to camp from here: no long rest for now");
            }
            player.story.upkeep.last_rest = Some(Instant::now());
            player.story.upkeep.long = false;
            return Ok(None);
        }
        player.story.upkeep.last_rest = Some(Instant::now());
        player.story.upkeep.long = rest == Rest::Long;
        player.story.upkeep.rests_ended = player.state.rests_ended;
        player.asked = Some(Instant::now());
        let item = match rest {
            Rest::Short => "ShortRestItem",
            Rest::Long => "LongRestItem",
        };
        if click(player, screen, item)? {
            if rest == Rest::Long {
                if let Some(name) = player.story.upkeep.resting_for.take() {
                    player.story.upkeep.rested_for = Some(name);
                }
            }
            log_info!(LOG, "asking for a {} rest", if rest == Rest::Short { "short" } else { "long" });
            return Ok(Some(Step::Acted(format!("asked for a {} rest", if rest == Rest::Short { "short" } else { "long" }))));
        }
        // (The HUD's item was not there to click: asked again at the next look.)
        player.story.upkeep.last_rest = None;
        return Ok(None);
    }
    if !in_camp && player.story.upkeep.left_camp.is_some_and(|t| t.elapsed() > SETTLED) {
        // Back from camp, rested: kept (a fall in the fight ahead is taken up again from here, rested).
        player.story.upkeep.left_camp = None;
        log_info!(LOG, "back from camp: saving the game (quicksave)");
        player.save()?;
    }
    if !in_camp {
        if let Some(step) = day_spells(player)? {
            return Ok(Some(step));
        }
    }
    if in_camp {
        // A companion waiting in camp (one Withers raised stands there, out of the party) is asked along again
        // before the camp is left: walked up to and talked to, the answers that bring it along looked for.
        for c in super::COMPANIONS {
            if player.bridge.in_party(c)? || !player.bridge.distance(host, c)?.is_some_and(|d| d < CAMP) || player.bridge.is("IsDead", c)? {
                continue;
            }
            // (One that will not come, asked a few times, is left in camp: Gale stays there for want of a magic
            // artefact to feed on, whatever he is told. The party goes on without it.)
            if player.story.upkeep.asks.iter().filter(|a| **a == c).count() >= ASKS_ALONG {
                continue;
            }
            if player.story.upkeep.asked_along.is_some_and(|t| t.elapsed() < ASK_ALONG_EVERY) {
                return Ok(Some(Step::Waited(format!("{c} is asked along"))));
            }
            if !super::travel::walk_up(player, host, c, super::TALK_NEAR, TALK_AT_MOST, "asking a companion along")? {
                return Ok(Some(Step::Acted(format!("walking up to {c} in camp"))));
            }
            log_info!(LOG, "{c} waits in camp: asking it along again");
            player.story.upkeep.asked_along = Some(Instant::now());
            player.story.upkeep.asks.push(c);
            player.story.errand = Some(super::walkthrough::RECRUIT);
            player.bridge.talk(c, host)?;
            return Ok(Some(Step::Acted(format!("asked {c} along"))));
        }
        if player.story.errand == Some(super::walkthrough::RECRUIT) {
            player.story.errand = None;
        }
        if player.story.upkeep.last_leave.is_some_and(|t| t.elapsed() < LEAVE_EVERY) {
            return Ok(Some(Step::Waited("leaving camp".into())));
        }
        player.story.upkeep.last_leave = Some(Instant::now());
        if click(player, screen, "GoToCampItem")? {
            log_info!(LOG, "the party rested: leaving camp");
            player.story.upkeep.left_camp = Some(Instant::now());
            return Ok(Some(Step::Acted("left camp".into())));
        }
    }
    Ok(None)
}
