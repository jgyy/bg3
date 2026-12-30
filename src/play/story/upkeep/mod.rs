//! Keeping the party fit: the levels it earned, and rest when it is hurt or out of spells.
//!
//! Levels are taken in the game's own screen for them (see [`super::levels`]). Out of fights and dialogs, a party
//! member below half their hit points
//! calls for a rest: a short rest while the game allows one (two between long rests), else a long rest; casters out of
//! spell slots call for a long rest too. Rests are asked for as the HUD's Rest menu does (its items), and the game's
//! question ("Do you want to end the day?") is confirmed by the menus, since the bot asked (see
//! [`crate::play::Player::asked`]). A long rest takes the party to camp and plays the night's scenes (dialogs, answered
//! as any other); a rest asked for in camp goes by the camp's supplies screen and its night (whoever wishes to speak
//! is talked to, then the day is ended); the party wakes in camp and leaves it by the same menu's camp item.

mod beds;
pub(crate) mod busk;
pub(crate) mod camp;
pub(crate) mod day;
pub(crate) mod hire;
mod news;
mod nights;
mod raising;
mod stations;

use std::time::{Duration, Instant};

use serde_json::json;

use day::{day_spells, DayCast};
use raising::{help_up, revive, Reviving};
pub(crate) use raising::{unraisable, RAISES_DEAD, REVIVIFY_SCROLL};

use super::walkthrough::{Goal, Objective, GALE, SHADOWHEART, WITHERS};
use crate::bridge::osi::same;
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::party::{FULL_PARTY, REST_CAMP_WAIT};
use crate::play::{Player, Step};
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.upkeep");

/// How many times an objective may call for a long rest itself in a run (see [`Upkeep::rest_for`]).
const RESTS_FOR: u32 = 3;
/// How often the party's levels are looked at.
const LEVEL_EVERY: Duration = Duration::from_secs(20);
/// Below this share of their hit points, a party member calls for a rest (at half, the party walked on at just over half).
const HURT: f64 = 0.65;
/// How long after leaving camp the party stands in the world again.
const SETTLED: Duration = Duration::from_secs(5);
/// How long after the click that leaves camp the minimap's "Campsite" is not believed: it stays on the screen while the world loads, and the party,
/// held to be in camp again, clicked the same button six seconds later, which from the world goes to camp: out, in, out, in, out, five times over in a
/// half minute, 2026-12-20 ("stop going in and out of campsite").
const MAP_AFTER_LEAVING: Duration = Duration::from_secs(20);
/// The share of their hit points every party member has when the party is fresh enough for a hard fight.
const FRESH: f64 = 0.9;
/// The share of their spell slots the casters have when the party is fresh enough for a hard fight. (Three quarters of them, it slept
/// a night before the owlbear with four of seven left, and seven nights in twenty minutes: the user, 2026-12-18, "try not to waste
/// camp supplies if not required".)
const FRESH_SLOTS: f64 = 0.3;
/// The share of the casters' spell slots below which the party takes a long rest.
const SLOTS_LOW: f64 = 0.2;
/// The share of its own spell slots below which one caster alone calls for the party's long rest, where the camp has food for more than
/// this many nights. (Shadowheart had three of her sixteen left, Gale ten: together more than enough, and the party went on into the
/// Counting House's guards with nobody to heal it, 2026-12-16.)
const ONE_DRAINED: (f64, i64) = (0.26, 3);
/// How long after asking for a rest it is not asked again (the rest takes a while to start).
const REST_EVERY: Duration = Duration::from_secs(90);
/// The same after a short rest, whose gains show at once. (Short rested, the party walked 450 m into the goblins' temple with one spell slot of fourteen, the night asked for in there, 2026-12-26.)
const AFTER_A_BREATHER: Duration = Duration::from_secs(8);
/// How long after no way to camp was found one is looked for again.
const NO_CAMP_FOR: Duration = Duration::from_secs(10);
/// How long after an objective whose end is lost once the party leaves (a burning inn) no long rest is taken.
const STAYED_FOR: Duration = Duration::from_secs(300);
/// Whether an objective whose end is lost once the party leaves still holds the party from its night: pursued within
/// [`STAYED_FOR`] and still owed (the one pursued now, given up, or not done yet). (Done with, it holds nobody: the pain
/// priest's strokes, stood through, kept the party from its night for five minutes, and it went on to the goblins' priestess
/// and the drow with none of its seven spell slots left, and fell to the drow, 2026-12-18.)
pub(super) fn lingering(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let Some((_, o)) = player.story.upkeep.stayed.filter(|(at, _)| at.elapsed() < STAYED_FOR) else { return Ok(false) };
    if player.story.current().is_some_and(|c| c.name == o.name) || player.story.given_up.contains_key(o.name) {
        return Ok(true);
    }
    let Some(level) = player.state.level.clone() else { return Ok(true) };
    Ok(!super::walkthrough::progress::done(player, host, &level, o)?)
}

/// How long after the camp's supplies fell short no long rest is asked for.
const STARVED: Duration = Duration::from_secs(20 * 60);
/// How many times a companion waiting in camp is asked along before the party goes on without it.
const ASKS_ALONG: usize = 3;
/// How often a companion waiting in camp is asked along.
const ASK_ALONG_EVERY: Duration = Duration::from_secs(10);
/// How long after a long rest is asked for the party is in camp at the latest, if the asking took.
const REST_START: Duration = Duration::from_secs(25);
/// How long after a rest is asked for the game has put its question at the latest, if the click took (it comes within a second).
const REST_QUESTION: Duration = Duration::from_millis(2500);
/// How many askings in a row the game may not hear before the next is given the whole of [`REST_START`].
const UNHEARD: u32 = 4;
/// How long a long rest asked for may take before the bot stops waiting for it (camp, the night's scenes, the rest).
const REST_TIMEOUT: Duration = Duration::from_secs(300);
/// How long after asking to leave camp it is not asked again (the party is moved out over a few seconds: three, seen 2026-12-18; a scene
/// that took the click left the party standing in camp twenty seconds at a time, twice over, when this was twenty).
const LEAVE_EVERY: Duration = Duration::from_secs(6);
/// Whether `who` is one of those whose spells the fights lean on (the Dark Urge among them, where it leads).
pub(crate) fn casts(who: &str) -> bool {
    [GALE, SHADOWHEART].iter().any(|c| crate::bridge::osi::same(c, who)) || super::walkthrough::urge::sorcerer(who)
}
/// The flag the camp sets for its night (talks around the fire, then sleep).
const NIGHT: &str = "GLO_CAMP_State_NightMode_fb53edc2-9a89-4ad2-af83-20b5fe425cdd";
/// Answers that ask Withers to raise the fallen.
const RAISE: &[&str] = &["here's the gold", "resurrect", "raise", "revive", "bring back", "fallen"];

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

/// How many times the way to camp is asked for, for a companion fallen for good, before it is taken to lead nowhere from where the
/// party stands (the Gauntlet of Shar lets nobody leave for camp) and the last save is loaded instead.
const CAMP_ASKS: u32 = 3;

/// What the upkeep remembers.
#[derive(Debug, Clone, Default)]
pub struct Upkeep {
    /// when an objective whose end is lost once the party leaves was last pursued, and which (no night is slept for a while after it,
    /// while it is still owed)
    stayed: Option<(Instant, &'static Objective)>,
    /// since when the burning inn has held the party (see `act1::inn_holds`)
    pub(crate) inn_since: Option<Instant>,
    /// when the camp's company was last counted (see [`super::company`])
    pub(super) company_at: Option<Instant>,
    /// how many times the way to camp was asked for since a companion fell for good (told by the party in camp, or nobody lying dead)
    camp_asks: u32,
    /// when the camp's supplies last fell short of a whole night's rest (another long rest mends no more until there is more to eat)
    pub short_of_supplies: Option<Instant>,
    /// when the party was last offered its levels
    last_level_up: Option<Instant>,
    /// the level each party member was last seen at
    levels: std::collections::HashMap<String, i64>,
    /// the host's level when the enemies the party fell to were last given another try
    retried: Option<i64>,
    /// when a rest was last asked for
    last_rest: Option<Instant>,
    /// how many rests asked for in a row the game has not heard
    unheard: u32,
    /// when a companion waiting in camp was last asked along
    asked_along: Option<Instant>,
    /// the companions asked along, once for each asking
    asks: Vec<&'static str>,
    /// when the minimap's texts were last written in the log
    map_looked: Option<Instant>,
    /// when leaving camp was last asked for
    last_leave: Option<Instant>,
    /// whether the rest last asked for was a long one
    long: bool,
    /// whether it was a short one the game was asked for (a night the story wants does not wait for that)
    breather: bool,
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
    /// when each member was last helped up
    helped_at: std::collections::BTreeMap<String, Instant>,
    /// who was last gone to, how many times, and since when they are left to other means
    fallen: (String, u32, Option<Instant>),
    /// the objective the party last rested for before pursuing it (a hard fight is gone into rested, once)
    rested_for: Option<&'static str>,
    /// the objective a rest is called for now (it counts as rested for once the rest is asked of the game)
    resting_for: Option<&'static str>,
    /// the objective that called for a rest itself, what it needs spent (lightning for a wall), and how many times
    rests_for: Option<(&'static str, u32)>,
    /// how many nights were slept for the scenes the story owes (see [`nights`]), by name
    nights: std::collections::HashMap<&'static str, u32>,
    /// who of the party drinks, or is healed, out of a fight now
    patched: raising::Mending,
    /// since when the first of the party waits for the rest by the drop into the Chamber of Command
    by_the_lip: Option<Instant>,
    /// the objective whose hard fight healing spells were cast before, and how many
    patch_casts: Option<(&'static str, u32)>,
    /// when the party last left camp (the game is saved once it stands in the world again)
    left_camp: Option<Instant>,
    /// when the party was last looked at for the day's spells
    day_spells: Option<Instant>,
    /// when somebody last drew breath before a rest
    breathed: Option<Instant>,
    /// the day's spell just cast, until it is seen to have taken hold
    day_cast: Option<DayCast>,
    /// the day's spells that did not take hold (who, which): not cast again in this run
    day_refused: std::collections::BTreeSet<(String, &'static str)>,
    /// the scroll of revivify being read
    reviving: Option<Reviving>,
    /// how many readings raised nobody
    revive_tries: u32,
    /// the body being walked up to, how near it one has got, and since when nobody got nearer
    body: Option<(String, f64, Instant)>,
    /// who of the party was seen at no hit points, and since when
    at_none: raising::AtNone,
    /// the camp's round done by hand: the chest, the bed
    camp: camp::Camp,
    /// whether the night about to be slept mends nothing the party lacks: slept as a partial rest, the camp's supplies kept (see
    /// [`camp::needs_mending`])
    pub(crate) sparing: bool,
    /// whether the night asked for was called for by an objective that has spent what only a whole one brings back
    whole: bool,
    /// when the party, out in the world, was last found in need of a night
    night_due: Option<Instant>,
    /// why a rest was last called for, and when that was told (told once, not at every look)
    rest_said: Option<(String, Instant)>,
    /// the restoration stations used and walked to
    stations: stations::Stations,
    /// the hireling hired of Withers and let go (the achievement "Outsourcing")
    hire: hire::Hire,
    /// the bard's playing in the streets (the achievement "Busker")
    pub(crate) busk: busk::Busk,
}

impl Upkeep {
    /// Forgets what was under way (a game loaded: a rest asked for, a night's talks, a raising are gone with it).
    pub fn loaded(&mut self) {
        *self = Upkeep { last_level_up: self.last_level_up, day_refused: std::mem::take(&mut self.day_refused), busk: self.busk.loaded(), ..Upkeep::default() };
    }
    /// Lets the party rest once more for the objective `name` (what it rested for is spent again); whether it had rested.
    pub(crate) fn rest_again(&mut self, name: &str) -> bool {
        self.rested_for.take_if(|was| *was == name).is_some()
    }

    /// Whether a long rest is already called for for the objective `name`.
    pub(crate) fn resting_called(&self, name: &'static str) -> bool {
        self.resting_for == Some(name)
    }

    /// Calls for a long rest for the objective `name`, which has spent what it needs (lightning for a wall): whether one is called for
    /// (at most [`RESTS_FOR`] times an objective a run). (Without, the Wyrmway's torches were given up for the lightning Gale had spent
    /// on them, the party having rested for them before the game was loaded, 2026-12-17.)
    pub(crate) fn rest_for(&mut self, name: &'static str) -> bool {
        if self.resting_for == Some(name) {
            return true;
        }
        let times = self.rests_for.filter(|(was, _)| *was == name).map_or(0, |(_, times)| times);
        if times >= RESTS_FOR {
            return false;
        }
        self.rests_for = Some((name, times + 1));
        self.resting_for = Some(name);
        true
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
fn rest_needed(player: &mut Player, host: &str, screen: &Screen) -> Result<Option<Rest>, BridgeError> {
    if player.bridge.unsettled() || player.story.current().is_some_and(|o| super::strikes::under_fire(player, o)) {
        return Ok(None);
    }
    // (A party short of four is not slept full: the roster goes to camp for a companion without a night's rest, `roster::step`.)
    // (What was learnt on Explorer, as this campaign's difficulty has it: see `crate::rules`.)
    let rules = player.campaign.difficulty;
    let mut hurt = None;
    let (mut left, mut full) = (0.0, 0.0);
    let mut drained = None;
    for member in super::party(player)? {
        if let (Some(hp), Some(max)) = (player.bridge.hitpoints(&member)?, player.bridge.max_hitpoints(&member)?) {
            // (The dead need raising, not rest. One left standing at no hit points, as a fall off a platform can
            // leave it, is neither dead nor down, and a rest is what mends it.)
            // (Nor one who lost them all this moment: Lae'zel, falling into a chasm, was not dead yet by the game's word, and the night
            // slept for her made the save the party woke in one with her dead, 2026-12-18.)
            if max > 0 && (hp as f64) < rules.share(HURT) * max as f64 && hurt.is_none() && (hp > 0 || (player.story.upkeep.at_none.stands(&member) && !player.bridge.is("IsDead", &member)?)) {
                hurt = Some(format!("{member} is at {hp}/{max} hit points"));
            }
            if hp > 0 {
                player.story.upkeep.at_none.up(&member);
            }
        }
        if casts(&member) {
            // (What the casters have left by the bot's own books: the engine charges the story's calls nothing.)
            let (has, rested) = crate::play::combat::budget::slots(player, &member)?;
            left += has;
            full += rested;
            if rested > 0.0 && has < ONE_DRAINED.0 * rested {
                drained = Some(format!("{member} has {has:.0} of its {rested:.0} spell slots left"));
            }
        }
    }
    // (The camp's supplies fell short a while ago: a night there mends half, and the next no more. No long rest
    // is asked for until there may be more to eat.)
    let starved = player.story.upkeep.short_of_supplies.is_some_and(|t| t.elapsed() < STARVED) && crate::play::trade::supplies(player)? < crate::play::trade::NIGHT;
    // (As the HUD's rest menu offers it: the events tell of a change only, nothing of how it stands in a game just started or
    // loaded.)
    // (None is taken before a night slept anyway: after Viconia the party rested short, left the camp and went back to sleep, 2026-12-30.)
    let empty = full > 0.0 && left <= SLOTS_LOW * full && crate::play::trade::supplies(player)? >= crate::play::trade::SPARE;
    let short_left = !empty && screen.named("ShortRestItem").and_then(|n| n.enabled).unwrap_or_else(|| player.state.short_rest.contains(crate::bridge::osi::guid(host)));
    if let Some(why) = if hurt.is_none() && short_left { crate::play::combat::budget::spent_for_short(player)? } else { hurt } {
        let short = short_left;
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
    // (A night the story owes a scene is slept for as soon as the camp has the supplies.)
    if nights::sleep_for(player, host)? {
        return Ok(Some(Rest::Long));
    }
    // A night to spare is spent on going into a hunt's fights fresh: with the casters' spell slots spent (hit points a short rest or
    // [`HURT`] see to: a member under four fifths of them took the party to camp after nearly every fight, three long rests in half
    // an hour, "going back to camp doing nothing", the user, 2026-12-18). (And those the party fell to worn are worth another try
    // once it is whole: once a level.)
    if player.story.current().is_some_and(|o| o.goal == Goal::Hunt) {
        let level = player.bridge.level(host)?;
        let worn = full > 0.0 && left < rules.share(FRESH_SLOTS) * full && !level.is_some_and(|level| player.story.hunt.no_match(level, &player.state.dead));
        if worn && crate::play::trade::supplies(player)? >= crate::play::trade::SPARE {
            log_info!(LOG, "the camp has a night's supplies to spare and the party is worn ({left:.0} of {full:.0} spell slots left): long rest before the hunt");
            if player.story.upkeep.retried != level && !player.story.hunt.too_strong.is_empty() {
                log_info!(LOG, "rested whole, the party may fight again the enemies it fell to");
                player.story.upkeep.retried = level;
                player.story.hunt.too_strong.clear();
            }
            return Ok(Some(Rest::Long));
        }
    }
    // (A rest the objective pursued called for itself, what it needs spent: taken however the party stands otherwise.)
    if let Some(name) = player.story.upkeep.resting_for.filter(|name| player.story.current().is_some_and(|o| o.name == *name)) {
        let said = format!("{name}: what it needs is spent: long rest");
        if player.story.upkeep.rest_said.as_ref().is_none_or(|(what, at)| *what != said || at.elapsed() > REST_EVERY) {
            log_info!(LOG, "{said}");
            player.story.upkeep.rest_said = Some((said, Instant::now()));
        }
        return Ok(Some(Rest::Long));
    }
    // A fight the walkthrough knows to be a hard one is gone into rested: a long rest first (once for the
    // objective: what a rest does not mend, another will not either), when the party is not near its best.
    let rested = player.story.current().filter(|o| o.rested && player.story.upkeep.rested_for != Some(o.name));
    if let Some(name) = rested.filter(|o| nights::ahead(player, host, o).unwrap_or(true)).map(|o| o.name) {
        let mut worn = full > 0.0 && left < rules.share(FRESH_SLOTS) * full;
        // (Hit points are a short rest's to mend, which costs the camp nothing; a night is slept for them only where none is left and
        // somebody is hurt, see above.)
        let mut tired = false;
        for member in super::party(player)? {
            if let (Some(hp), Some(max)) = (player.bridge.hitpoints(&member)?, player.bridge.max_hitpoints(&member)?) {
                tired |= max > 0 && hp > 0 && (hp as f64) < rules.share(FRESH) * max as f64;
            }
        }
        worn &= crate::play::trade::supplies(player)? >= crate::play::trade::NIGHT;
        // (No short rest where a night is to be slept all the same.)
        if tired && !worn && short_left && nights::breather_due(player) {
            log_info!(LOG, "{name}: a hard fight ahead and somebody is not at its best: short rest first");
            return Ok(Some(Rest::Short));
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
    // (Only out of a larder with nights to spare: the fights the walkthrough knows to be hard are rested for above, and the others are
    // won with what the party has.)
    if empty {
        // (Told once: it was, at every step, while the last bodies of the fight were looted.)
        let said = format!("the casters are nearly out of spell slots ({left:.0} of {full:.0} left): long rest");
        if player.story.upkeep.rest_said.as_ref().is_none_or(|(what, at)| *what != said || at.elapsed() > REST_EVERY) {
            log_info!(LOG, "{said}");
            crate::play::combat::budget::tell_low(player)?;
            player.story.upkeep.rest_said = Some((said, Instant::now()));
        }
        return Ok(Some(Rest::Long));
    }
    if let Some(why) = drained {
        if crate::play::trade::supplies(player)? >= ONE_DRAINED.1 * crate::play::trade::NIGHT {
            // (Told once in a while, as the other rests are: asked for at every step it filled the log, 65 lines in an hour, 2026-12-18.)
            let said = format!("{why}: long rest");
            if player.story.upkeep.rest_said.as_ref().is_none_or(|(what, at)| *what != said || at.elapsed() > REST_EVERY) {
                log_info!(LOG, "{said}");
                player.story.upkeep.rest_said = Some((said, Instant::now()));
            }
            return Ok(Some(Rest::Long));
        }
    }
    Ok(None)
}

/// The camp's night: the day is ended as the HUD's End Day does (`EndTheDayRequested`). The story lets nobody sleep
/// while it wants somebody spoken to first (its `DB_Camp_RequiredTalks`: the game then says so and the night goes
/// on); only then is whoever is in camp talked to, the nearest first, and the day's end asked for again after each
/// talk. (Everybody used to be talked to before every night's sleep: a minute and more of each long rest.) The
/// step, or None when it is not night in camp.
fn night(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    // (Who of the camp's company stands in it: counted now and then, where the party is in camp.)
    if player.state.in_camp(host) {
        super::company::report(player, host)?;
    }
    if !player.state.flags.contains(NIGHT) && player.state.in_camp(host) && player.story.upkeep.night_asked.is_none_or(|t| t.elapsed() >= NIGHT_PACE) {
        // (A game loaded in the camp's night tells nothing of the night's beginning: the game is asked. The
        // camp is not left by night, whatever the party came for: the way out is to end the day.)
        player.story.upkeep.night_asked = Some(Instant::now());
        if player.bridge.flag(NIGHT, super::NULL_GUID)? {
            log_info!(LOG, "it is night in camp (the game was loaded in it)");
            player.state.flags.insert(NIGHT);
        }
    }
    if !player.state.flags.contains(NIGHT) || !player.state.in_camp(host) {
        // (The camp's night lasts while the party is away; it is seen to when the party is back in camp.)
        player.story.upkeep.talked.clear();
        player.story.upkeep.day_ended = None;
        return Ok(None);
    }
    // (A walk to the chest, to the bed or to one of the camp's traders is gone on with at every look: paced as the night's talks are,
    // the host stood six seconds between two steps of it; Volo, 25 m off, was walked to in 36 s, 2026-12-18.)
    let errand = player.story.upkeep.camp.under_way() || player.trade.under_way();
    let paced = !errand && player.story.upkeep.last_night.is_some_and(|t| t.elapsed() < NIGHT_PACE);
    if paced || player.story.dialog_seen.is_some_and(|t| t.elapsed() < super::orders::TALK_OVER) {
        return Ok(Some(Step::Waited("the camp's night".into())));
    }
    player.story.upkeep.last_night = Some(Instant::now());
    // (News owed to somebody in camp is told before the day ends: sleep comes without a word otherwise, and the quest waits.)
    if let Some(step) = news::tell(player, host)? {
        return Ok(Some(step));
    }
    // The day's end, asked for when the night begins and again after each talk; an asking that brings no sleep in
    // a while means somebody is to be spoken to first.
    // (What the party has no use for is laid in the camp's chest first, the host standing by it, and the books in it not read in this save taken
    // out to read, the achievement "Bookworm".)
    if let Some(step) = camp::stow(player, host)?.map_or_else(|| camp::dress(player, host), |s| Ok(Some(s)))? {
        return Ok(Some(step));
    }
    // (And a ball thrown for Scratch to fetch, the achievement "Fetch Quest".)
    if let Some(step) = camp::fetch(player, host)? {
        return Ok(Some(step));
    }
    // (And a hireling hired of Withers, and let go again, the achievement "Outsourcing".)
    if let Some(step) = hire::step(player, host)? {
        return Ok(Some(step));
    }
    // (And what the camp's own traders sell is looked over: Volo's ring, the gnome's kits.)
    if let Some(step) = crate::play::trade::tour::in_camp(player, host)? {
        return Ok(Some(step));
    }
    let end_the_day = |player: &mut Player| -> Result<Option<Step>, BridgeError> {
        if crate::play::talkers::settling(player) {
            return Ok(Some(Step::Waited("looking who wants a word in camp".into())));
        }
        // (At a bed, walked up to: a player lies down to sleep.)
        if let Some(step) = camp::to_bed(player, host)? {
            return Ok(Some(step));
        }
        log_info!(LOG, "the camp's night: ending the day");
        player.story.upkeep.sparing = !camp::needs_mending(player)?;
        player.story.upkeep.day_ended = Some(Instant::now());
        // (The game asks whether the day is to end: the bot is the one asking for it.)
        player.asked = Some(Instant::now());
        camp::lie_down(player, host)?;
        Ok(Some(Step::Acted("ended the day".into())))
    };
    let Some(asked) = player.story.upkeep.day_ended else { return end_the_day(player) };
    if let Some(step) = nights::not_begun(player, asked)? {
        return Ok(Some(step));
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
        player.story.upkeep.camp_asks = 0;
        return Ok(None);
    }
    if in_camp {
        player.story.upkeep.camp_asks = 0;
    }
    if player.story.upkeep.last_raise.is_some_and(|t| t.elapsed() < NIGHT_PACE * 2) {
        return Ok(Some(Step::Waited("raising the fallen".into())));
    }
    player.story.upkeep.last_raise = Some(Instant::now());
    if !in_camp {
        // (No way to camp from where the party stands: asked for again and again, and the party left lying where it fell, with
        // the dead unraised. The last save is loaded, as a player takes back what cannot be mended.)
        if player.story.upkeep.camp_asks >= CAMP_ASKS {
            log_warning!(LOG, "{fallen:?} fell for good and the way to camp was asked for {CAMP_ASKS} times in vain: loading the last save");
            player.story.upkeep.camp_asks = 0;
            player.falls += 1;
            player.last_fall = Some(Instant::now());
            player.reload = true;
            return Ok(Some(Step::Acted("loading a save: no way to camp to raise the fallen".into())));
        }
        player.story.upkeep.camp_asks += 1;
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
/// Clicks a menu item of the HUD by name; whether it was there.
pub(super) fn click(player: &mut Player, screen: &Screen, name: &str) -> Result<bool, BridgeError> {
    let Some(id) = screen.named(name).map(|n| n.id) else { return Ok(false) };
    if name == "GoToCampItem" && !camp::linked_for_camp(player)? {
        return Ok(false);
    }
    player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
    Ok(true)
}

/// How long after the last save an objective done is kept by another (a hunt with no prey and an exploring with nothing left are done
/// in a moment: the level's turned over twice a second at the Mountain Pass, a quicksave with each, 2026-12-18: "now its just spamming save").
pub(crate) const OBJECTIVE_SAVES: Duration = Duration::from_secs(60);

/// How long the party goes on at most before it saves (the graphics driver of the integrated GPU resets now and then,
/// and takes the game with it).
pub(crate) const SAVE_EVERY: Duration = Duration::from_secs(5 * 60);

/// How long after the party was found in need of a night it is taken on a visit to camp made for a companion.
const NIGHT_DUE: Duration = Duration::from_secs(45);

/// How long after one refused an owed save is tried again.
const OWED_EVERY: Duration = Duration::from_secs(2);

/// How far from anything too strong for the party, or from where it fell, a save along the way is made: one made by
/// such a place leads straight back into it.
const SAVE_CLEAR: f64 = 60.0;

/// Whether the host stands clear of what the party is no match for.
fn out_of_harm(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let Some(from) = player.bridge.position(host)? else { return Ok(false) };
    Ok(super::travel::dangers(player, from)?.iter().all(|at| crate::bridge::osi::flat_distance(*at, from) > SAVE_CLEAR))
}

/// Notes that the party is in camp when the minimap names the place, though no event told of the way there (a save made
/// in camp was loaded).
pub(super) fn camp_by_the_map(player: &mut Player, screen: &Screen, host: &str) -> Result<(), BridgeError> {
    if !player.state.in_camp(host) && player.story.upkeep.map_looked.is_none_or(|t| t.elapsed() >= Duration::from_secs(30)) {
        player.story.upkeep.map_looked = Some(Instant::now());
        crate::log_debug!(LOG, "the party is not known to be in camp: the minimap shows {:?}", screen.widget("Minimap").map(|w| w.texts()));
    }
    if !player.state.in_camp(host) && player.story.upkeep.last_leave.is_none_or(|t| t.elapsed() >= MAP_AFTER_LEAVING) && screen.widget("Minimap").is_some_and(|w| w.texts().contains(&CAMPSITE)) {
        log_info!(LOG, "the map says {CAMPSITE}: the party is in camp");
        for member in super::party(player)? {
            player.state.camp.insert(crate::bridge::osi::guid(&member).to_string());
        }
    }
    Ok(())
}

/// Whether a rest asked for at `asked` was not heard: the game put no question (it would be answered: `act`, the last answer given in a
/// menu), nor has anybody talked since (`talk`). A click made as the HUD comes back after a talk is lost, and the party stood in camp
/// for twenty-five seconds before it asked again.
fn unheard(asked: Instant, act: Option<Instant>, talk: Option<Instant>) -> bool {
    asked.elapsed() > REST_QUESTION && [act, talk].into_iter().flatten().all(|at| at < asked)
}

/// Whether a long rest asked for has yet to end (nobody is asked to come or to stay meanwhile).
pub(super) fn night_under_way(player: &Player) -> bool {
    let u = &player.story.upkeep;
    u.long && u.last_rest.is_some_and(|t| t.elapsed() < REST_TIMEOUT) && player.state.rests_ended == u.rests_ended
}

/// Keeps the party fit (levels, rests, the way out of camp); the step, or None when nothing is needed now.
pub fn step(player: &mut Player, screen: &Screen, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.state.resting {
        return Ok(Some(Step::Waited("the party rests".into())));
    }
    // (Nothing beside a pocket being picked: the host sat down to a book, and the window closed on the thief, 2026-12-28.)
    if player.story.pocket.busy() {
        return Ok(None);
    }
    if let Some(step) = nights::cut_short(player, host)? {
        return Ok(Some(step));
    }
    // (Whoever wants a word in camp comes before all else there: the day used to be ended on them as the party arrived.)
    if player.state.in_camp(host) && !player.state.in_dialog() && !player.state.in_combat() {
        if let Some(step) = crate::play::talkers::camp(player, host)? {
            player.story.upkeep.day_ended = None;
            return Ok(Some(step));
        }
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
        let unheard = u.last_rest.is_some_and(|asked| unheard(asked, player.last_act.as_ref().map(|(_, at)| *at), player.story.dialog_seen));
        let begun = player.state.in_camp(host) || player.state.in_dialog() || u.last_rest.is_some_and(|t| t.elapsed() < REST_START);
        // (In camp, a long rest not begun within a minute is given up, not waited on for five minutes.)
        let stuck_in_camp = !player.state.resting && u.last_rest.is_some_and(|t| t.elapsed() > REST_CAMP_WAIT) && player.state.in_camp(host);
        if !unheard {
            player.story.upkeep.unheard = 0;
        }
        if begun && !stuck_in_camp && (!unheard || player.story.upkeep.unheard >= UNHEARD) {
            return Ok(Some(Step::Waited("the long rest is under way".into())));
        }
        player.story.upkeep.unheard += u32::from(unheard);
        if stuck_in_camp {
            log_info!(LOG, "the long rest did not begin in camp within a minute: given up for now");
            player.story.upkeep.long = false;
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
    if !player.travel.solo || super::sides::downed_near(player, host)? {
        if let Some(step) = help_up(player)? {
            return Ok(Some(step));
        }
        if let Some(step) = revive(player, host)? {
            return Ok(Some(step));
        }
    }
    level_up(player)?;
    camp_by_the_map(player, screen, host)?;
    let in_camp = player.state.in_camp(host);
    if let Some(step) = raise_the_fallen(player, screen, host, in_camp)? {
        return Ok(Some(step));
    }
    // (A hard fight ahead is rested for though a breather was taken a moment ago: the party went up to Moonrise's roof on a short rest.)
    let ahead = !player.story.upkeep.long && player.story.current().is_some_and(|o| o.rested && player.story.upkeep.rested_for != Some(o.name));
    let nights = player.story.current().is_some_and(|o| o.goal == Goal::Nights && !player.state.in_combat());
    // (A night the story wants does not wait for the breather before it: the party stood a minute before the wizard's portal so, 2026-12-16.)
    let soon = player.story.upkeep.last_rest.is_some_and(|t| t.elapsed() < if player.story.upkeep.breather { AFTER_A_BREATHER } else { REST_EVERY }) && !(nights && player.story.upkeep.breather);
    // (The next of the nights an objective rests is asked for as soon as the last has ended and the party stands in the world
    // again: held to a rest every minute and a half like any other, the party stood that long after each of six nights. Not in camp:
    // once it has woken there, the game takes the asking for a leave of the camp.)
    let u = &player.story.upkeep;
    let next_night = nights && !in_camp && player.state.rests_ended != u.rests_ended && u.left_camp.is_none_or(|t| t.elapsed() > SETTLED);
    // (Nor before what the last one gave back is told: both short rests of the day went within 0.2 s, 2026-12-29.)
    let asked = u.last_rest.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
    let needed = if asked || soon && !ahead && !next_night { None } else { rest_needed(player, host, screen)? };
    let only_for_the_story = needed.is_none() && nights && (!soon || ahead || next_night);
    let rest = needed.or(only_for_the_story.then_some(Rest::Long));
    // (A visit to camp for a companion is no night: the party slept through each one, supplies and Florrick and all.)
    // (But the one it needed as it set out: with 4 of 16 spell slots left it fetched Karlach, left the camp, and was back in it for the night four seconds later, 2026-12-28.)
    let due = player.story.upkeep.night_due.is_some_and(|t| t.elapsed() < NIGHT_DUE);
    let rest = if in_camp && player.story.roster_of.filling() && !due || rest == Some(Rest::Long) && camp::holds_the_night(player, host)? { None } else { rest };
    // (Cazador lies beaten in his coffin: after a night he would be whole again. Nor where what the objective is after is lost once the party
    // leaves: the night in camp let the burning inn burn down with the counsellor in it, twice, 2026-12-17.)
    // (And for a while after: given up, the walk after the counsellor gave way to the tollhouse, whose rest killed her all the same.)
    // (The burning inn's objectives hold the party only once it has entered the inn: before, it rests as it needs, at a single hit point too.)
    let inn_entered = player.story.inn_entered;
    if let Some(o) = player.story.current().filter(|o| o.stays && (inn_entered || !super::walkthrough::act1::inn_objective(o))) {
        player.story.upkeep.stayed = Some((Instant::now(), o));
    }
    // (A short rest burns nothing down: the party at the inn, at one hit point, takes it for the night it may not have, if it has one left; if not,
    // it is healed by potion and spell, `patch_up`.)
    let rest = if rest == Some(Rest::Long) && player.story.holding_inn.0 { screen.named("ShortRestItem").and_then(|n| n.enabled).filter(|on| *on).map(|_| Rest::Short) } else { rest };
    let stayed = rest == Some(Rest::Long) && lingering(player, host)?;

    let wished = rest.is_some();
    let rest = rest.filter(|rest| *rest != Rest::Long || !(stayed || player.story.current().is_some_and(|o| o.sleepless)) && (in_camp || !nights::too_soon(player)));
    if rest == Some(Rest::Long) && !in_camp {
        player.story.upkeep.night_due = Some(Instant::now());
    }
    if rest.is_some() && player.saved_at.is_some_and(|t| t.elapsed() < super::waypoint::AFTER_SAVE) {
        // (The game is being saved: a rest asked for in the middle of it is one thing too many at once.)
        return Ok(Some(Step::Waited("the game is being saved".into())));
    }
    // (A body's window comes up over the game's question whether the day is to end, and nobody answers it: the rest asked for as one was
    // being opened on the dock began a minute later, the party standing there, 2026-12-16.)
    if rest == Some(Rest::Long) && !in_camp && player.story.loot.opening() {
        return Ok(Some(Step::Waited("a body is being looted first".into())));
    }
    // (A restoration station about restores all a long rest does, and costs no night: the party climbed the brain stem to the last
    // battle worn, ten metres from one, 2026-12-17.)
    // (And before what is to be gone at rested, however little is missing: up the stem to the brain it went at three quarters of its life, past the pod ten metres off, three times, 2026-12-24.)
    // (Nor is a night to be had aboard the ship, and one at hand is used all the same: Shadowheart went into the helm with neither of her two slots, past one ten metres from its door, 2026-12-28.)
    let far = rest.is_some() || player.story.current().is_some_and(|o| o.rested && o.level == "END_Main");
    if (far || wished || player.story.current().is_some_and(|o| o.in_combat == Some("TUT_Helm"))) && !in_camp {
        if let Some(step) = stations::restore(player, host, far)? {
            return Ok(Some(step));
        }
    }
    // (The game lets nobody leave for camp with one of the party in another place: whoever stayed behind comes first. The night was asked for 58 times with Lae'zel in the colony, 2026-12-25.)
    if rest == Some(Rest::Long) && !in_camp && !super::travel::together(player, host) {
        if let Some(step) = player.story.current().map_or(Ok(None), |o| super::travel::gather(player, host, o))? {
            return Ok(Some(step));
        }
    }
    // (A long rest the camp cannot fully feed mends half a night: a trader's supply packs are bought first, where one
    // sells them and the purse allows; with none to buy the night is rested as it is.)
    if rest == Some(Rest::Long) && !in_camp && crate::play::trade::supplies(player)? < crate::play::trade::NIGHT {
        if let Some(step) = crate::play::trade::errand(player, host, true)? {
            return Ok(Some(step));
        }
        // (A night for what the story brings in it is slept hungry then: it takes nothing of the larder, and the scene comes all the same.
        // Left for later instead, it was taken up and left forty times in two minutes, the party standing there, 2026-12-17.)
    }
    if let Some(step) = if rest.is_some() && !in_camp { day::before_a_rest(player, rest == Some(Rest::Long))? } else { None } {
        return Ok(Some(step));
    }
    if let Some(rest) = rest {
        // In camp, a long rest whatever the need (the camp is where the day ends); but a short rest on offer is a short rest: a night
        // spends forty supplies where a breather spends none.
        let short_on_offer = screen.named("ShortRestItem").and_then(|n| n.enabled) == Some(true);
        let rest = if in_camp && !(rest == Rest::Short && short_on_offer) { Rest::Long } else { rest };
        if rest == Rest::Long && !in_camp && camp::cursed(player)? {
            return raising::patch_up(player, false);
        }
        // (Lit for the host, who stands clear of it, with others of the party in a place the game lets nobody leave: the night asked for does not begin.)
        let shut = screen.named("GoToCampItem").is_some_and(|n| n.enabled == Some(false));
        let kept = rest == Rest::Long && !in_camp && !shut && super::waypoint::kept_behind(player, host)?.is_some();
        if let Some(step) = if kept { super::waypoint::call_out(player, host)? } else { None } {
            return Ok(Some(step));
        }
        if rest == Rest::Long && !in_camp && (shut || kept) {
            // (Before a hard fight the party goes out to where there is a camp, and comes back rested.)
            if let Some(step) = super::waypoint::out_to_rest(player, host)? {
                return Ok(Some(step));
            }
            // (Greyed out for a conversation just over, it is lit again in a moment: taken for no way to camp, no rest was asked for in a minute and a half, and the
            // party left the camp it came to meanwhile for the goblins at the gate, its cleric without a spell slot, 2026-12-23.)
            if player.story.dialog_seen.is_some_and(|t| t.elapsed() < SETTLED) {
                return Ok(None);
            }
            // (Where the game lets nobody leave for camp, a trial under way, none is asked for: the party goes on as it is.)
            log_info!(LOG, "no way to camp from here: no long rest for now");
            // (Asked for again in a moment, not in a minute and a half: out of the Shadowfell the party stood before Moonrise's gate with one of it at eight hit points, and did not
            // rest for having found no camp down there, 2026-12-24.)
            player.story.upkeep.last_rest = Instant::now().checked_sub(REST_EVERY.saturating_sub(NO_CAMP_FOR));
            player.story.upkeep.long = false;
            player.story.upkeep.breather = false;
            return raising::patch_up(player, false);
        }
        player.story.upkeep.last_rest = Some(Instant::now());
        player.story.upkeep.long = rest == Rest::Long;
        player.story.upkeep.breather = rest == Rest::Short;
        player.story.upkeep.rests_ended = player.state.rests_ended;
        player.asked = Some(Instant::now());
        let item = match rest {
            Rest::Short => "ShortRestItem",
            Rest::Long => "LongRestItem",
        };
        // (A click the game refuses, the HUD gone for a conversation just begun, asks for nothing: not taken as asked, or
        // the party waits five minutes in camp for a night that never comes.)
        let clicked = click(player, screen, item).inspect_err(|_| player.story.upkeep.last_rest = None)?;
        if clicked {
            // (The rest stops whoever walks: no stall of the walk's way.)
            player.travel.walk = None;
            // (Asked before the call for it is let go: Lae'zel's step through the mists, which only a whole night brings back, was slept for in part,
            // and the party stood by the lava for a second night, 2026-12-22.)
            player.story.upkeep.whole = rest == Rest::Long && player.story.upkeep.resting_for.is_some();
            player.story.upkeep.sparing = rest == Rest::Long && !camp::needs_mending(player)?;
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
    if !in_camp {
        if let Some(step) = raising::patch_up(player, screen.named("ShortRestItem").and_then(|n| n.enabled) == Some(true))? {
            return Ok(Some(step));
        }
    }
    if !in_camp && player.story.upkeep.left_camp.is_some_and(|t| t.elapsed() > SETTLED) {
        // Back from camp, rested: kept (a fall in the fight ahead is taken up again from here, rested).
        player.story.upkeep.left_camp = None;
        log_info!(LOG, "back from camp: saving the game (quicksave)");
        player.save()?;
    }
    // (Now and then on the way, out of fights and talks: a crash of the game, or a fall, then costs little. Not in the
    // middle of what is not to be taken up halfway.)
    let careful = player.travel.solo || player.story.current().is_some_and(|o| o.stays || !o.unseen.is_empty());
    // (One owed, for a fight won in the midst of fire, is made as soon as nobody stands in harm, whoever is hurt: the High Hall's courtyard was won against thirty-two in thirteen rounds, the
    // save of it was put off for the party's wounds, and the next fight took it all back, 2026-12-24.)
    if crate::play::chores::unwritten(&mut player.chores) {
        player.save_owed = Some(Instant::now());
    }
    if !in_camp && !careful && player.save_owed.is_some_and(|t| t.elapsed() >= OWED_EVERY) && crate::play::party::fares(player, 0.0)? {
        player.save()?;
    }
    if !in_camp && !careful && player.saved_at.get_or_insert_with(Instant::now).elapsed() >= SAVE_EVERY && crate::play::party::hale(player)? && out_of_harm(player, host)? {
        log_info!(LOG, "a good way on since the last save: saving the game (quicksave)");
        player.save()?;
        player.saved_at = Some(Instant::now());
    }
    // (Between the nights an objective rests none is cast: gone by the next morning, they only kept the party between two camps.)
    if !in_camp && !nights {
        if let Some(step) = day_spells(player)? {
            return Ok(Some(step));
        }
    }
    if in_camp {
        // A companion waiting in camp (one Withers raised stands there, out of the party) is asked along again
        // before the camp is left: walked up to and talked to, the answers that bring it along looked for.
        // (Nor while the roster swaps one for another: Wyll was asked into the place Jaheira had just been given.)
        let full = super::party(player)?.len() >= FULL_PARTY || super::roster::sees_to_it(player, host);
        for c in crate::play::party::camp_candidates(host, player.story.lead) {
            // (Gale was parted at the Mountain Pass road's gap: he is not asked along again.)
            if player.bridge.in_party(c)? || !player.bridge.distance(host, c)?.is_some_and(|d| d < CAMP) || player.bridge.is("IsDead", c)? || same(c, GALE) || full {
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
        // (Whoever in camp has something to say is heard before the camp is left, and the camp's other people and animals
        // are spoken to once.)
        if let Some(step) = crate::play::talkers::step(player, host, true)?.map_or_else(|| super::talk::in_camp(player, host), |s| Ok(Some(s)))? {
            return Ok(Some(step));
        }
        if crate::play::talkers::settling(player) {
            return Ok(Some(Step::Waited("looking who wants a word in camp".into())));
        }
        // (A conversation since the asking took the click: asked again at once, not twenty seconds later.)
        if player.story.upkeep.last_leave.is_some_and(|t| t.elapsed() < LEAVE_EVERY && player.story.dialog_seen.is_none_or(|d| d < t)) {
            return Ok(Some(Step::Waited("leaving camp".into())));
        }
        player.story.upkeep.last_leave = Some(Instant::now());
        if click(player, screen, "GoToCampItem")? {
            log_info!(LOG, "the party rested: leaving camp");
            // (Each visit to camp asks its companions afresh: counted for good, a companion asked three times over a whole run was never asked again.)
            player.story.upkeep.asks.clear();
            player.story.upkeep.left_camp = Some(Instant::now());
            player.story.talkers.left_camp();
            return Ok(Some(Step::Acted("left camp".into())));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rest_that_brought_up_no_question_was_not_heard() {
        let Some(asked) = Instant::now().checked_sub(Duration::from_secs(3)) else { return };
        let (before, after) = (asked.checked_sub(Duration::from_secs(1)), asked.checked_add(Duration::from_secs(1)));
        assert!(unheard(asked, before, before), "nothing since the click");
        assert!(unheard(asked, None, None));
        assert!(!unheard(asked, after, before), "the question came and was answered");
        assert!(!unheard(asked, before, after), "somebody speaks: the night has begun");
        assert!(!unheard(Instant::now(), None, None), "a moment ago: it may yet come");
    }
}
