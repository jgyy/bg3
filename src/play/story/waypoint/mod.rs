//! Fast travel, as a player does it: the map (M), its list of the waypoints found, a click on one.
//!
//! When the walk gets no nearer its target for long (the way there runs by a ladder, a jump or a narrow ledge the
//! bot's ground survey cannot see), the party travels to another waypoint of the same region and walks on from there:
//! the map opens (`JournalMap`), the region's group of waypoint buttons (`RegionWaypoints`, under the region's name) is
//! found, and one not yet tried for this target is clicked: the one known to stand nearest the target when it is near,
//! else one not been to yet. The map tells no waypoint's place, so each is learnt from where a travel to it sets the
//! party down (kept across runs). Each is tried once per target. The party is chained together first (as a player drags the portraits together): a chained party travels as one, an unchained
//! member would be left behind. A travel the game refuses (enemies about) leaves the party where it was: that
//! waypoint is tried again a minute later.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::{Player, Step};

mod owed;
mod pick;
mod walks;
mod zones;
pub(super) use owed::before_the_company;
pub(crate) use owed::{come_to, main_story, EXPLORE_YIELDS};
use pick::{named, region_names, title, tour_pick};
pub(crate) use walks::{first_by_the_map, homes, nearest_to_each, nearest_within_each, round_trip, NEAR_ENOUGH};
pub use walks::{leading_to, reach, shortest_from, worth_it, Reach, LONG_WALK};
use walks::{ways_out, ASKED, FAR_SHORT};
use zones::{bar_holds, barred_at, let_go, one_kept_behind};
pub(super) use zones::{call_out, kept_behind};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.waypoint");

/// How long the map may take to open, or a travel to end, before the try is dropped.
const PATIENCE: Duration = Duration::from_secs(15);
/// How long after the click on a waypoint the party is there at the soonest: moved, the world shown, and no more of it read from the disk.
const LANDED: Duration = Duration::from_millis(1500);
/// How far the host must have gone for a travel to count as made.
const TRAVELLED: f64 = 30.0;
/// How long after the map closed on a waypoint's click the party is at the waypoint, if it is to move at all.
const ARRIVAL: Duration = Duration::from_secs(12);
/// What the map says where it allows no fast travel.
const NOWHERE: &str = "cannot fast travel";
/// How near where the map said so no travel is tried again.
const NOWHERE_NEAR: f64 = 300.0;
/// How long after a refused travel the next is tried.
const RETRY: Duration = Duration::from_secs(60);
/// How long the waypoints tried for a target are held against it: stuck again later, they are all tried afresh (the
/// party's gathering is one target for every time the party parts).
const FORGET: Duration = Duration::from_secs(300);
/// How long after a save the game hears keys again.
pub(crate) const AFTER_SAVE: Duration = Duration::from_millis(2500);
/// How long the map is given, once asked for, before its list is clicked (a click while it opens goes unheard), in the
/// game's time: the map opens by the game's clock, and is open the sooner the faster that runs. (Two seconds of the bot's
/// own time whatever the speed stood the party before every journey, a hundred and fifty times in a day's play, with the
/// map up within a quarter of a second nearly every time.) A map that lists no waypoint yet is given the whole of it, one that does half (2026-12-30: 38 journeys a day stood 3 s each).
const SETTLE: Duration = Duration::from_secs(2);
/// The least of that in the bot's own time.
const LEAST_SETTLE: Duration = Duration::from_millis(600);
/// How long after a click on a waypoint the map may stay open before the click is given again.
const RECLICK: Duration = Duration::from_secs(2);
/// How near its target a waypoint known to be there is taken before one not known yet is tried.
const CLOSE: f64 = 150.0;
/// How long the map is given to open before its key is pressed again.
const REPRESS: Duration = Duration::from_secs(4);
/// How long a tour of the region's waypoints that found none left to try is held to be over: asked for again within this
/// time it is not begun (each such try opened the map, and cost half a minute, for nothing).
const TOUR_OVER: Duration = Duration::from_secs(20 * 60);
/// How long a waypoint the map did not show is taken to be one the party has not found.
const MISSING_FOR: Duration = Duration::from_secs(20 * 60);
/// How far from the nearest waypoint found, in metres, ground is no pocket of the land they are in but a place of its own.
const APART: f64 = 500.0;
/// How many times the party travels out of a pocket within [`ESCAPES_WITHIN`] before the pocket is let be.
const ESCAPES: u32 = 3;
/// How long after a journey the party is taken to stand where the waypoint set it down, in no pocket whatever the map says.
const JUST_ARRIVED: Duration = Duration::from_secs(60);
/// The time the escapes from pockets are counted over.
const ESCAPES_WITHIN: Duration = Duration::from_secs(10 * 60);
/// What the travels out of a pocket are for, in the log.
const POCKET: &str = "a way out of a pocket";
/// How long a jump landed counts as the way the party came into the pocket it stands in, and how many are kept.
const CAME_BY: (Duration, usize) = (Duration::from_secs(180), 4);
/// How near the pocket such a jump landed, in metres.
const CAME_NEAR: f64 = 80.0;
/// How long after a look at the map that showed no waypoint of the land (or a map that did not open) the next look is taken.
const SURVEY_AGAIN: Duration = Duration::from_secs(30 * 60);

/// The name the map gives each level's waypoints (their group's heading: Rivington's stand under the crossing's, the Lower
/// City's under the city's; looked for under names of their own, none was found, and a party shut in there was never taken out).
const REGIONS: [(&str, &str); 6] = [
    ("WLD_Main_A", "Wilderness"),
    ("CRE_Main_A", "Githyanki Crèche"),
    ("SCL_Main_A", "Shadow-Cursed Lands"),
    ("INT_Main_A", "Wyrm's Crossing"),
    ("BGO_Main_A", "Wyrm's Crossing"),
    ("CTY_Main_A", "Baldur's Gate"),
];

/// Where a fast travel is.
#[derive(Debug, Clone, Default, PartialEq)]
enum Stage {
    /// none under way
    #[default]
    Idle,
    /// the map asked for (since when)
    Opening(Option<Instant>),
    /// a waypoint clicked: its name, when, and where the host stood
    Travelling(String, Instant, Option<crate::bridge::osi::Pos>),
}

/// What fast travel remembers.
#[derive(Debug, Clone, Default)]
pub struct Waypoints {
    /// the travel under way
    stage: Stage,
    /// the target the waypoints were tried for
    target: String,
    /// a target no waypoint near it leads to, and when that was found
    fruitless: Option<(String, Instant)>,
    /// the walks that ended short of their targets with no way on (see [`walks::DeadEnd`])
    dead: Vec<walks::DeadEnd>,
    /// waypoints tried for it
    tried: Vec<String>,
    /// when a travel was last started for it
    started: Option<Instant>,
    /// when a travel was last refused
    refused: Option<Instant>,
    /// the tour (a target in a level) of the region's waypoints that found none left to try, and when
    over: Option<(String, Instant)>,
    /// where the map said no fast travel is to be had (the Shadowfell)
    nowhere: Option<Pos>,
    /// where it last said so, how many times in a row about there, and when
    bar: Option<(Pos, u32, Instant)>,
    /// when it was last asked who of the party is kept from travelling, where that is why no journey is to be had
    kept: Option<Instant>,
    /// the waypoints no walk out from under such a bar leads to (those of other lands, most of them)
    no_walk_out: BTreeSet<String>,
    /// whether a target is walked to from where the party stood, and when that was found
    on_foot: Option<(String, bool, Instant)>,
    /// the hard fight the party walks out to rest for, from where no camp is to be gone to: its objective, since when, and whether
    /// the walk is over (no way out, or it took too long)
    out_to_rest: Option<(&'static str, Instant, bool)>,
    /// since when those the game keeps from travelling are called out of where they stand, and when they last were
    called_out: Option<(Instant, Option<Instant>)>,
    /// which round of re-clicks the waypoint last had (counted in [`RECLICK`]s since the first click), or of the
    /// map's key (in [`REPRESS`]es since the first press)
    reclicked: u64,
    /// the waypoint a travel is wanted to, by its name on the map (None: any untried one of the region)
    wanted: Option<String>,
    /// the last travel started and when, so the same one is not started again and again
    last: Option<(String, Instant)>,
    /// where a travel to each waypoint set the party down, as far as seen (kept across runs)
    pub(crate) places: BTreeMap<String, Pos>,
    /// the waypoints a travel was wanted to that the map did not show (not found yet), and when
    missing: BTreeMap<String, Instant>,
    /// how many times the party travelled out of a pocket, and since when they are counted
    escapes: Option<(u32, Instant)>,
    /// where the pocket lies that the party is leaving by the map (the waypoint nearest it is the one taken)
    fled: Option<Pos>,
    /// the jumps the host landed of late: where each was made from, where it landed, and when
    came_by: Vec<(Pos, Pos, Instant)>,
    /// the walks searched from each waypoint (by level and name), and when
    walks: BTreeMap<String, walks::Searched>,
    /// when the party last made a journey
    journeyed: Option<Instant>,
    /// the lands whose waypoints were read off the map in this run (None), or whose map showed none of theirs (when: looked
    /// at again later)
    surveyed: BTreeMap<String, Option<Instant>>,
    /// whether the map is opened only to be read: no travel follows
    reading: bool,
    /// who travels alone, the others staying where they are (None: the party does)
    alone: Option<String>,
    /// one of those the journey under way brings to the host, which stands at its end already (see [`left_behind`])
    fetched: Option<String>,
    /// the side matters owed a journey, and the waypoint last left (see [`owed`])
    pub(crate) owed: owed::Owed,
    /// what the journey asked for now is for, as the log tells it
    why: String,
    /// the waypoint a journey back to was last refused for having just been left, and when that was told
    back_told: Option<(String, Instant)>,
}

/// The waypoints no travel is made to before the ground about them is the party's to walk: the waypoint's name, the level, and the
/// objective whose coming lifts it (a travel into the towers' gate on 2026-12-07 set the party down among the watchers that jail it).
const KEPT_FROM: [(&str, &str, &str); 1] = [("Moonrise Towers", "SCL_Main_A", "storm Moonrise Towers up to the door of its roof")];

/// Whether no travel is made to the waypoint named `name` yet.
fn kept_from(player: &Player, name: &str) -> bool {
    KEPT_FROM.iter().any(|(waypoint, level, until)| name.contains(waypoint) && super::explore::not_yet(player, level, until))
}

/// How many waypoints are tried for one target the party is stuck walking to.
const STUCK_TRIES: usize = 2;

/// Travels towards `target`, stuck walking there, to a waypoint the map shows a walk from comes near it (none tried
/// already, at most `STUCK_TRIES` for a target; a level without a map: any); whether a travel is started.
pub fn start_towards(player: &mut Player, host: &str, target: &str) -> Result<bool, BridgeError> {
    // (Under the game's bar none is begun, and none is held to have led nowhere.)
    if barred_here(player) {
        return Ok(false);
    }
    let (Some(from), Some(to)) = (player.bridge.position(host)?, player.bridge.position(target)?) else { return Ok(false) };
    let Some(here) = super::chart::short_of(player, host, from, to)? else { return Ok(start(player, target)) };
    if here > GETS_THERE && super::travel::stranded_now(player) {
        walks::note_dead_end(player, from, to);
    }
    let w = &mut player.story.waypoints;
    if w.target != target || w.started.is_some_and(|t| t.elapsed() > FORGET) {
        w.target = target.to_string();
        w.tried.clear();
    }
    if w.tried.len() >= STUCK_TRIES || w.fruitless.as_ref().is_some_and(|(of, at)| of == target && at.elapsed() < FORGET) {
        return Ok(false);
    }
    let tried = w.tried.clone();
    // (Each waypoint asked searches the map, over a second where no walk leads: the nearest few only, and a target none of
    // them leads to is not asked about again for a while.)
    let mut places: Vec<(String, Pos)> = player.story.waypoints.shown().filter(|(name, _)| !tried.contains(name) && !kept_from(player, name)).collect();
    places.sort_by(|a, b| flat_distance(a.1, to).total_cmp(&flat_distance(b.1, to)));
    walks::shortest_first(player, host, to, &mut places)?;
    for (name, at) in places.into_iter().take(ASKED) {
        // (A waypoint the party stands by is no way on: the next one is asked, not the same again and again.)
        if already_there(player, &name) {
            continue;
        }
        // (Only to one whose way ends nearer than the way from here: the party went to the Blighted Village and on to the Roadside
        // Cliffs by the map, and back, for a statue's switch 13 m off that no way of the map comes nearer, 2026-12-18.)
        if super::chart::short_of(player, host, at, to)?.is_some_and(|short| helps(here, short)) && !walks::leads_back(player, host, at, to)? && travel(player, &name) {
            log_info!(LOG, "{target}: the way from {name} ends nearer it than the way from here ({here:.0} m short)");
            player.story.waypoints.started = Some(Instant::now());
            return Ok(true);
        }
    }
    player.story.waypoints.fruitless = Some((target.to_string(), Instant::now()));
    Ok(false)
}

/// How near its target a way of the map ends that gets there, in metres (as the chart counts it).
const GETS_THERE: f64 = 6.0;
/// How much nearer its target the way from a waypoint must end than the way from where the party stands for a journey to it to help
/// a walk that is stuck, in metres.
const GAIN: f64 = 10.0;

/// Whether a journey to a waypoint whose way ends `there` metres short of a target helps a walk whose way from where the party stands
/// ends `here` metres short: it ends near enough, and gets there where this one does not, or ends well nearer.
fn helps(here: f64, there: f64) -> bool {
    there <= NEAR_ENOUGH && ((there <= GETS_THERE && here > GETS_THERE) || there + GAIN <= here)
}

impl Waypoints {
    /// Whether the party made a journey within `lately`.
    pub(crate) fn journeyed_within(&self, lately: Duration) -> bool {
        self.journeyed.is_some_and(|at| at.elapsed() < lately)
    }

    /// Forgets the walks searched from the waypoints: they are searched afresh when next asked for.
    pub(crate) fn forget_walks(&mut self) {
        self.walks.clear();
        self.dead.clear();
        self.fruitless = None;
    }

    /// Whether a journey by the map, or a look at it, is under way: the keys pressed meanwhile are the map's, and no
    /// other screen is asked for.
    pub(crate) fn busy(&self) -> bool {
        self.stage != Stage::Idle
    }

    /// Whether the map showed no waypoint named `place` when a travel to it was wanted (the party has not found it yet).
    pub fn missing(&self, place: &str) -> bool {
        self.missing.get(place).is_some_and(|at| at.elapsed() < MISSING_FOR)
    }

    /// The waypoints known by their place that the map is taken to show.
    pub(crate) fn shown(&self) -> impl Iterator<Item = (String, Pos)> + '_ {
        self.places.iter().filter(|(name, _)| !self.missing(name)).map(|(name, at)| (name.clone(), *at))
    }

    /// Has the walks from the waypoints searched anew: a way was opened.
    pub(crate) fn search_anew(&mut self) {
        self.walks.clear();
    }

    /// Forgets a travel under way, and which were tried (a game loaded: the party stands where the save has it).
    pub fn loaded(&mut self) {
        self.stage = Stage::Idle;
        self.tried.clear();
        self.refused = None;
        (self.nowhere, self.bar, self.kept) = (None, None, None);
        self.no_walk_out.clear();
        self.out_to_rest = None;
        self.last = None;
        // (A save has its doors as they were: searched afresh.)
        self.forget_walks();
        // (Nor is anything owed from where the party stood: it stands where the save has it.)
        self.owed.loaded();
    }
}

/// Starts a fast travel towards `target` (stuck walking there); whether one is to be tried (an untried waypoint may
/// be left: the map tells).
pub fn start(player: &mut Player, target: &str) -> bool {
    start_few(player, target, MOST_TRIES)
}

/// How many waypoints are tried at most for a target when the map cannot say which one helps.
const MOST_TRIES: usize = 6;

/// [`start`], with at most `most` waypoints tried for the target.
pub fn start_few(player: &mut Player, target: &str, most: usize) -> bool {
    begin(player, target, most)
}

/// The tour for `target` in the level the party is in, as [`Waypoints::over`] names it.
fn tour_of(player: &Player, target: &str) -> String {
    format!("{target} in {}", player.state.level.as_deref().unwrap_or("no level"))
}

/// Whether a tour of the region's waypoints for `target` is over: the map showed none left to try.
pub fn tour_over(player: &Player, target: &str) -> bool {
    player.story.waypoints.over.as_ref().is_some_and(|(of, at)| *of == tour_of(player, target) && at.elapsed() < TOUR_OVER)
}

/// How long before the same travel may be started again.
const REPEAT_AFTER: Duration = Duration::from_secs(90);

/// How near the place a travel sets the party down, the party is there already and no travel to it is worth a thing.
const ALREADY_THERE: f64 = 25.0;

/// Whether the party stands by the place a travel to `place` would set it down: a travel then goes nowhere, and was ordered
/// again and again at the Gauntlet of Shar's waypoint.
fn already_there(player: &mut Player, place: &str) -> bool {
    let Some(set_down) = player.story.waypoints.places.get(place).copied() else { return false };
    // (The host alone, over the lava: the map brings the others. Refused for its sake, the journey took fifty seconds and a detour, 2026-12-27. Nor where another crossed alone, and the host
    // stands before the lava, a stone's throw from the shrine beyond it: the party stood there for fifteen seconds, and never came to the forge, 2026-12-29.)
    if player.story.current().is_some_and(|o| o.name == super::walkthrough::act1::side::forge::ACROSS) {
        return false;
    }
    let here = player.story.host.as_deref().filter(|host| !super::travel::over(player, host)).and_then(|host| player.bridge.position(host).ok().flatten());
    here.is_some_and(|here| flat_distance(here, set_down) < ALREADY_THERE)
}

/// Whether the host is in camp: no journey by the map is begun from there (the host alone went, the party left in camp, which
/// a reload in the Shadowfell's pit came to: three of the four sat in camp while the host wandered the inn).
fn in_camp(player: &Player) -> bool {
    player.story.host.as_deref().is_some_and(|host| player.state.in_camp(host))
}

/// Whether the game barred fast travel about where the host stands (the map said so lately): none is tried while the party
/// stays about here (the githyanki crèche allows none, and a try every few seconds crowded out every other way out).
fn barred_here(player: &mut Player) -> bool {
    let_go(player);
    let Some(at) = player.story.waypoints.nowhere else { return one_kept_behind(player) };
    if player.story.waypoints.kept.is_none() && player.story.waypoints.bar.is_some_and(|(_, times, since)| since.elapsed() >= bar_holds(times)) {
        player.story.waypoints.nowhere = None;
        return false;
    }
    let here = player.story.host.as_deref().and_then(|host| player.bridge.position(host).ok().flatten());
    if here.is_none_or(|here| flat_distance(here, at) < NOWHERE_NEAR) {
        return true;
    }
    player.story.waypoints.nowhere = None;
    false
}

/// How far from where the map barred fast travel the journey is asked for again, on a walk out from under the bar (a
/// place of danger is some scores of metres wide: the towers' gate and bridge).
const CLEAR_AT: f64 = 120.0;
/// How far beyond that a waypoint lies to be walked towards, in metres.
const CLEAR_OF_IT: f64 = 40.0;

/// Where the game bars fast travel about the host (a place of danger: the towers' gate once the Harpers gather before it),
/// the next stretch of a walk out from under the bar, towards the nearest waypoint a walk leads to that lies well away
/// from where the map said so; once the host is [`CLEAR_AT`] from there the journey is asked for again (barred still, the
/// walk goes on from where it stands then). None where no bar holds, or no such walk is to be had.
pub(super) fn walk_clear(player: &mut Player, host: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    let_go(player);
    let Some(barred) = player.story.waypoints.nowhere else { return Ok(None) };
    let Some(from) = player.bridge.position(host)? else { return Ok(None) };
    if flat_distance(from, barred) >= CLEAR_AT {
        player.story.waypoints.nowhere = None;
        return Ok(None);
    }
    let mut places: Vec<(String, Pos)> =
        ways_out(player, host)?.into_iter().filter(|(place, at)| flat_distance(*at, barred) >= CLEAR_AT + CLEAR_OF_IT && !player.story.waypoints.no_walk_out.contains(place)).collect();
    places.sort_by(|a, b| flat_distance(a.1, from).total_cmp(&flat_distance(b.1, from)));
    for (place, at) in places {
        let towards = format!("clear of the bar on travel, towards {place}");
        player.travel.heading(&towards, name);
        if super::chart::hop(player, host, from, at, &towards, name)? == Some(true) && player.travel.chart.short().is_none_or(|short| short <= FAR_SHORT) {
            return Ok(Some(Step::Acted(format!("{name}: walking out from under the bar on fast travel, towards {place}"))));
        }
        // (A waypoint of another land, or one behind a door: not asked about again while this bar holds.)
        player.story.waypoints.no_walk_out.insert(place);
    }
    Ok(None)
}

/// How long the party walks for a camp to be had before a hard fight, before it goes into the fight as it is.
const OUT_TO_REST: Duration = Duration::from_secs(240);

/// The share of its hit points under which one of the party has it walk out to a camp, whatever it was about to do.
const AILING: f64 = 0.35;

/// Whether one of the party on its feet is short of [`AILING`].
fn ailing(player: &mut Player) -> Result<bool, BridgeError> {
    for member in super::party(player)? {
        if let (Some(hp), Some(max)) = (player.bridge.hitpoints(&member)?, player.bridge.max_hitpoints(&member)?) {
            if hp > 0 && max > 0 && (hp as f64) < AILING * max as f64 {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The walk out of a place the game lets nobody go to camp from (Moonrise Towers stormed), to rest before the hard fight of the
/// objective under way: towards the nearest waypoint a walk leads to, until the camp is to be had on the way (the caller then rests,
/// and the party comes back as it went). None where no walk leads out, or it took too long: the fight is then gone into as it is.
/// (The party went up to Ketheric with two of twenty-four spell slots left, 2026-12-15; who storms the towers may step out of them,
/// rest, and come back: the Harpers wait.)
pub(super) fn out_to_rest(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    // (Nor between the acts, where there is no waypoint: the walks to 23 of other lands were looked for from the astral plane, 2026-12-25.)
    if player.state.level.as_deref() == Some(super::interlude::INTERLUDE) {
        return Ok(None);
    }
    // (Not out of what is not to be taken up halfway: a trial the host goes through alone, a burning house.)
    // (And whatever is ahead with somebody near death: with Moonrise stormed no camp is to be had about it, and the party was before its gate with one of it at eight hit points of a hundred
    // and thirty-five: "can at least rest the party at low health first?", the user, 2026-12-24.)
    let ailing = ailing(player)?;
    let Some(name) = player.story.current().filter(|o| (o.rested || ailing) && !player.travel.solo && !o.stays).map(|o| o.name) else { return Ok(None) };
    let (since, over) = match player.story.waypoints.out_to_rest {
        Some((of, since, over)) if of == name => (since, over || since.elapsed() > OUT_TO_REST),
        _ => {
            player.story.waypoints.no_walk_out.clear();
            log_info!(LOG, "{name}: no way to camp from here and a hard fight ahead: out to where there is one");
            (Instant::now(), false)
        }
    };
    player.story.waypoints.out_to_rest = Some((name, since, over));
    // (By the map where it takes the party, to the waypoint with the shortest walk back: Gortash's roof has no way down, and the party went in to him twice with two of its sixteen spell
    // slots left and was beaten, the fortress gate's waypoint a hundred metres off: "looks like difficult battle help improve battle strategy", the user, 2026-12-26.)
    let aim = player.story.current().and_then(|o| crate::play::story::target(&o.goal)).map(str::to_string);
    if !over && aim.is_some_and(|aim| start_few(player, &aim, 1)) {
        return Ok(Some(Step::Acted(format!("{name}: by the map to where a camp is to be had"))));
    }
    let Some(from) = player.bridge.position(host)?.filter(|_| !over) else { return Ok(None) };
    let mut places: Vec<(String, Pos)> = ways_out(player, host)?.into_iter().filter(|(place, _)| !player.story.waypoints.no_walk_out.contains(place)).collect();
    places.sort_by(|a, b| flat_distance(a.1, from).total_cmp(&flat_distance(b.1, from)));
    for (place, at) in places {
        let towards = format!("out to rest, towards {place}");
        player.travel.heading(&towards, name);
        if super::chart::hop(player, host, from, at, &towards, name)? == Some(true) && player.travel.chart.short().is_none_or(|short| short <= FAR_SHORT) {
            return Ok(Some(Step::Acted(format!("{name}: walking out to where a camp is to be had, towards {place}"))));
        }
        player.story.waypoints.no_walk_out.insert(place);
    }
    log_info!(LOG, "{name}: no walk leads out to a camp: on as the party is");
    player.story.waypoints.out_to_rest = Some((name, since, true));
    Ok(None)
}

/// How far off what an objective pursues must be for the party to walk out from under a bar on fast travel for it (nearer,
/// it is walked to: the bar holds over the ground it stands on as well).
const BEYOND_THE_BAR: f64 = 150.0;

/// [`walk_clear`] for an objective that pursues something far off, with fast travel barred where the party stands: the hunt
/// took a mushroom ring down into the hag's lair, which bars it, the next objective lay across the Underdark's lake, and the
/// party stood in the lair for minutes, no walk leading there and no journey to be had. None where no bar holds, the target is
/// near, or no walk leads out.
pub(super) fn out_from_under(player: &mut Player, host: &str, o: &super::walkthrough::Objective) -> Result<Option<Step>, BridgeError> {
    let_go(player);
    if player.story.waypoints.nowhere.is_none() || player.state.in_combat() {
        return Ok(None);
    }
    let Some(target) = super::target(&o.goal) else { return Ok(None) };
    if player.bridge.distance(host, target)?.is_none_or(|d| d <= BEYOND_THE_BAR) || walks::on_foot(player, host, target)? {
        return Ok(None);
    }
    walk_clear(player, host, o.name)
}

/// Begins a tour (see [`start_few`]).
fn begin(player: &mut Player, target: &str, most: usize) -> bool {
    if tour_over(player, target) || in_camp(player) {
        return false;
    }
    // (Nor away from what is lost once the party leaves: fast travelled away from the burning inn's fire, the party let it burn down with
    // the counsellor in it, 2026-12-17.)
    if barred_here(player) || player.story.holding_inn.0 || player.story.current().is_some_and(|o| o.stays) {
        return false;
    }
    let w = &mut player.story.waypoints;
    if w.target != target || w.started.is_some_and(|t| t.elapsed() > FORGET) {
        w.target = target.to_string();
        w.tried.clear();
    }
    if w.stage != Stage::Idle || w.tried.len() >= most || w.refused.is_some_and(|t| t.elapsed() < RETRY) {
        return false;
    }
    log_info!(LOG, "the walk to {target} is stuck: fast travel to another waypoint of the region");
    w.why = target.to_string();
    (w.stage, w.alone) = (Stage::Opening(None), None);
    w.started = Some(Instant::now());
    true
}

impl Waypoints {
    /// Notes a jump of the host's that landed: from `lip` to `landing`.
    pub(crate) fn jumped(&mut self, lip: Pos, landing: Pos) {
        self.came_by.retain(|(_, _, at)| at.elapsed() < CAME_BY.0);
        self.came_by.push((lip, landing, Instant::now()));
        let over = self.came_by.len().saturating_sub(CAME_BY.1);
        self.came_by.drain(..over);
    }
}

/// How near what is pursued a way of the map must end for the ground about the host to be no pocket, in metres.
const COME_TO: f64 = 4.0;

/// Travels out of a pocket `host` stands in, if it stands in one (see [`super::chart::cramped`]): what was found out
/// of reach from there is asked about again from elsewhere, instead of being given up (a jump that failed left the
/// host on a ledge, and the whole level was taken to be explored and hunted out). The step, or None when the host is in
/// no pocket, or no travel gets it out.
pub fn escape(player: &mut Player, host: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    // (Not while what is pursued keeps the party to one part of the land: the journey out undid the ride that had brought it
    // there, the cable car of the Mountain Pass, and the ride was made again, four times over.)
    if player
        .story
        .current()
        .is_some_and(|o| matches!(o.ground, super::walkthrough::Ground::Around(..) | super::walkthrough::Ground::Below(_) | super::walkthrough::Ground::Lair(..) | super::walkthrough::Ground::In(_)))
    {
        return Ok(None);
    }
    let Some(from) = player.bridge.position(host)? else { return Ok(None) };
    if player.state.in_combat() || !super::chart::cramped(player, host, from)? {
        return Ok(None);
    }
    // (Nor from what is pursued, where a walk leads to it: the audience hall's upper floor is a pocket by the map, and the party was taken off it by a waypoint
    // forty metres from Gortash's gloves, to where no way led back to them, 2026-12-23.)
    if let Some(sought) = player.story.current().and_then(|o| super::target(&o.goal)) {
        let sought = super::loot::jars::made_of(player, sought)?.unwrap_or_else(|| sought.to_string());
        let ends = match player.bridge.position(&sought)? {
            Some(at) => super::chart::way_end(player, host, from, at)?.is_some_and(|(end, _)| flat_distance(end, at) <= COME_TO && (end[1] - at[1]).abs() <= COME_TO),
            None => false,
        };
        if ends {
            return Ok(None);
        }
    }
    if super::chart::pocket_of_its_own(player, host, from)? {
        return Ok(Some(Step::Acted(format!("{name}: out of a pocket of the map's own making"))));
    }
    // (Nor where ground that hurts bars the way out for the moment: it burns out.)
    if player.story.ground.passing() {
        return Ok(Some(Step::Waited(format!("{name}: the ground that hurts by the way out is let burn out"))));
    }
    let w = &player.story.waypoints;
    // (Not just set down by a waypoint: the ground about a waypoint is no pocket but the map's mistake, and a journey on from it was one more of the
    // same; the party went between the Mountain Pass's two waypoints three times in fifteen seconds, 2026-12-19: "now its just spamming waypoints".)
    if w.journeyed_within(JUST_ARRIVED) {
        return Ok(None);
    }
    if w.stage != Stage::Idle || w.refused.is_some_and(|t| t.elapsed() < RETRY) {
        return Ok(Some(Step::Waited(format!("{name}: in a pocket, a travel out of it in a moment"))));
    }
    let made = w.escapes.filter(|(_, since)| since.elapsed() < ESCAPES_WITHIN).unwrap_or((0, Instant::now()));
    // (Each pocket is left by the waypoint nearest it: with those tried for the one before held against the next, the party
    // was set down a waypoint farther off every time, the Blighted Village for a store room of the grove.)
    if player.story.waypoints.target == POCKET {
        player.story.waypoints.tried.clear();
    }
    if made.0 >= ESCAPES || !start(player, POCKET) {
        return Ok(None);
    }
    player.story.waypoints.fled = Some(from);
    // (The prey a hunt was after when the party came to stand in a pocket is left for good: to be set out after again from the waypoint
    // is to come to the same pocket.)
    if let Some(prey) = player.story.hunt.leave_prey_for_good() {
        log_info!(LOG, "{name}: {prey} and its group are left for good: the way to them ended in a pocket");
    }
    log_info!(LOG, "{name}: no walk leads out of the ground about [{:.0}, {:.0}, {:.0}]: by the map", from[0], from[1], from[2]);
    player.story.waypoints.escapes = Some((made.0 + 1, made.1));
    // (The jumps that brought the party in are not made again, where it only looked about: the land's ground past them is
    // then no ground a walk leads to, and is not walked to. The druids' tunnel was come into by one drop five times in two
    // days, a walk of 900 m round the grove each time and a journey out; a store room and a cave the same day, 2026-12-18.
    // Not for what the story pursues: its one way may be such a drop.)
    let looking = player.story.current().is_some_and(|o| matches!(o.goal, super::walkthrough::Goal::Explore | super::walkthrough::Goal::Hunt));
    for (lip, landing, _) in
        std::mem::take(&mut player.story.waypoints.came_by).into_iter().filter(|(_, landing, at)| looking && at.elapsed() < CAME_BY.0 && flat_distance(*landing, from) <= CAME_NEAR)
    {
        log_info!(LOG, "{name}: the jump to [{:.0}, {:.0}, {:.0}] led into ground nothing leads out of: it is not made again", landing[0], landing[1], landing[2]);
        // (Timed, not for good: whether the ground past a jump leads anywhere is told by the map's round trip, which misses a ledge up.)
        player.travel.chart.missed_jump(&[lip, landing], false);
    }
    player.travel.forget_ways();
    Ok(Some(Step::Acted(format!("{name}: fast travel out of a pocket"))))
}

/// Looks at the map for the waypoints the party has found, once a run for each land; whether the look is begun. What an
/// earlier run learnt of them may be gone (the bot's memory did not come along to another machine: knowing no waypoint, it
/// took every objective a long way off to be out of reach, from inside the goblins' temple, and left seventeen of them in a
/// minute), and the map shows every one found, as it does to a player.
pub fn survey(player: &mut Player) -> bool {
    let Some(level) = player.state.level.clone() else { return false };
    if !REGIONS.iter().any(|(of, _)| *of == level) || barred_here(player) {
        return false;
    }
    let w = &mut player.story.waypoints;
    if w.stage != Stage::Idle || w.surveyed.get(&level).is_some_and(|again| again.is_none_or(|at| at.elapsed() < SURVEY_AGAIN)) {
        return false;
    }
    log_info!(LOG, "a look at the map for the waypoints the party has found on {level}");
    w.reading = true;
    w.wanted = None;
    w.stage = Stage::Opening(None);
    true
}

/// Reads the waypoints the open map lists: each one of the land the party is in is known by its shrine's place from now on
/// (a travel to it can be weighed and made), and how many of the land's it lists.
fn read_the_map(player: &mut Player, screen: &Screen) -> Result<usize, BridgeError> {
    let Some(level) = player.state.level.clone() else { return Ok(0) };
    let Some(map) = screen.widget("JournalMap") else { return Ok(0) };
    let shown: Vec<String> = map.walk().into_iter().filter(|n| n.name == "WaypointEntryButton").filter_map(|n| title(n).map(str::to_string)).collect();
    super::shrines::ask(player)?;
    let (mut here, mut learnt) = (0, Vec::new());
    for name in &shown {
        let Some(at) = player.story.shrines.place(&level, name) else { continue };
        here += 1;
        player.story.waypoints.missing.remove(name);
        if !player.story.waypoints.places.contains_key(name) {
            player.story.waypoints.places.insert(name.clone(), at);
            learnt.push(name.as_str());
        }
    }
    if !learnt.is_empty() {
        log_info!(LOG, "the map shows {} waypoints, {here} of them on {level}: learnt {}", shown.len(), learnt.join(", "));
        player.story.waypoints.forget_walks();
    }
    player.story.waypoints.surveyed.insert(level, (here == 0).then(Instant::now));
    Ok(here)
}

/// Whether a journey to the waypoint named `place` would be refused for a reason that lasts a while.
fn not_now(player: &mut Player, place: &str) -> bool {
    kept_from(player, place)
        || player.story.waypoints.missing(place)
        || already_there(player, place)
        || player.story.waypoints.last.as_ref().is_some_and(|(name, at)| name == place && at.elapsed() < REPEAT_AFTER)
        || back_too_soon(player, place)
}

/// Whether a journey to `place` would take the party back to the waypoint it left by the map a moment ago ([`owed::BACK_AFTER`]),
/// for what may wait: exploring, hunting, shopping, a side matter not given leave. (The goblins' camp was left for the Overgrown
/// Ruins and travelled back to a minute and a half later, for unseen ground of the exploring, 2026-12-18.) The main story, a journey
/// the walkthrough asks for and a side matter given leave for its journey go back all the same; so does whatever a side branch goes on with (none of
/// its steps is owed a journey, and one refused was given up: ten of Grymforge's in a minute and a half, 2026-12-22).
fn back_too_soon(player: &Player, place: &str) -> bool {
    player.branches.under.is_none()
        && player.story.waypoints.owed.just_left(place)
        && !player
            .story
            .current()
            .is_some_and(|o| main_story(o) || matches!(o.goal, super::walkthrough::Goal::Travel(_) | super::walkthrough::Goal::Busk) || player.story.waypoints.owed.released(o.name))
}

/// Starts a fast travel to the waypoint named `place` on the map (in whatever region: a journey the walkthrough asks for); whether one is started (not while one is under way, nor right after the game refused one).
pub fn travel(player: &mut Player, place: &str) -> bool {
    if back_too_soon(player, place) && player.story.waypoints.back_told.as_ref().is_none_or(|(of, at)| of != place || at.elapsed() >= RETRY) {
        log_info!(LOG, "no journey back to {place} by the map: the party left it a moment ago, and what it is wanted for waits");
        player.story.waypoints.back_told = Some((place.to_string(), Instant::now()));
    }
    if in_camp(player) || barred_here(player) || player.story.holding_inn.0 || not_now(player, place) {
        return false;
    }
    let what = player.story.current().map_or("what the story asks", |o| o.name);
    let w = &mut player.story.waypoints;
    if w.stage != Stage::Idle || w.refused.is_some_and(|t| t.elapsed() < RETRY) {
        return false;
    }
    w.last = Some((place.to_string(), Instant::now()));
    log_info!(LOG, "fast travel to {place}, by the map, for {what}");
    w.why = format!("asked for, for {what}");
    w.wanted = Some(place.to_string());
    (w.stage, w.alone) = (Stage::Opening(None), None);
    // (A journey to another region is asked about: the bot is the one asking.)
    player.asked = Some(Instant::now());
    true
}

/// Whether the bot asked for a journey by the map since `then`, whatever for.
pub(crate) fn asked_since(player: &Player, then: Instant) -> bool {
    let w = &player.story.waypoints;
    w.stage != Stage::Idle || w.last.as_ref().is_some_and(|(_, at)| *at >= then) || w.started.is_some_and(|at| at >= then)
}

/// Starts a fast travel out of camp to the waypoint named `place`, for a host the camp's own way out does not take out of it (see
/// `upkeep::camp::fetch_the_absent`): the one journey begun in camp. Whether it is started.
pub(super) fn out_of_camp(player: &mut Player, place: &str) -> bool {
    let w = &mut player.story.waypoints;
    if w.stage != Stage::Idle || w.refused.is_some_and(|t| t.elapsed() < RETRY) {
        return false;
    }
    log_info!(LOG, "fast travel to {place}, by the map, out of a camp that does not let the host out");
    w.last = Some((place.to_string(), Instant::now()));
    w.why = "out of camp, to those of the party out of it".to_string();
    w.wanted = Some(place.to_string());
    (w.stage, w.alone) = (Stage::Opening(None), None);
    player.asked = Some(Instant::now());
    true
}

/// Has `who`, far from the others, travel to the waypoint named `place` alone, as a player does who clicks its portrait and then the
/// map (the host is taken back under control after); whether that is begun.
pub(super) fn send(player: &mut Player, who: &str, place: &str) -> Result<bool, BridgeError> {
    let w = &mut player.story.waypoints;
    if w.stage != Stage::Idle || w.refused.is_some_and(|t| t.elapsed() < RETRY) || !player.bridge.control(who)? {
        return Ok(false);
    }
    (w.stage, w.alone, w.wanted) = (Stage::Opening(None), Some(who.to_string()), Some(place.to_string()));
    w.why = format!("{who} alone, to join the party");
    player.asked = Some(Instant::now());
    Ok(true)
}

/// The journey by the map that `o` wants, its target `bound` walked to from `place`: owed while anything near is left where `o` is a side
/// matter (see [`owed`]), else begun where the party is together. The step, or None where neither is.
pub(super) fn for_objective(player: &mut Player, host: &str, o: &super::walkthrough::Objective, bound: &str, place: &str) -> Result<Option<Step>, BridgeError> {
    if player.story.waypoints.owed.overdue(o.name) && player.story.waypoints.owed.release(o.name) {
        log_info!(LOG, "{}: owed a journey by the map for half an hour: made now", o.name);
    }
    // (Not while the burning inn holds the party: its objectives are taken up whatever is owed. Nor on a side branch, whose steps are taken in their order: nothing nearer is done meanwhile, and
    // the party stood by a well for a minute and a half, 2026-12-22.)
    if owed::waits(player, o) {
        return Ok(Some(owed::put_off(player, host, o, bound, place)?));
    }
    if super::gear::prizes::before_leaving(player, host, o)? {
        return Ok(Some(Step::Waited(format!("{}: the best equipment close by first", o.name))));
    }
    if super::travel::together(player, host) && travel(player, place) {
        log_info!(LOG, "{}: walked to {bound} from {place}", o.name);
        return Ok(Some(Step::Acted("fast travel".into())));
    }
    Ok(None)
}

/// Where the one who travels stands: the one sent alone, one of those fetched to where the host is already, else the host.
fn stands(player: &mut Player) -> Result<Option<Pos>, BridgeError> {
    let w = &player.story.waypoints;
    let who = w.alone.clone().or_else(|| w.fetched.clone()).map_or_else(|| super::host(player), |who| Ok(Some(who)))?;
    who.map_or(Ok(None), |who| player.bridge.position(&who))
}

/// The one a journey is told by where the host itself went over a gap to the waypoint it leads to: one of those it fetches (see [`super::strikes::gap`]).
fn left_behind(player: &mut Player) -> Result<Option<String>, BridgeError> {
    let Some(host) = super::host(player)?.filter(|host| super::travel::over(player, host)) else { return Ok(None) };
    Ok(super::party(player)?.into_iter().find(|member| !same(member, &host) && !super::travel::over(player, member)))
}

/// Whether the game shows the world again: neither a loading screen, a fade nor the map is up.
fn shown(screen: &Screen) -> bool {
    !screen.has_widget("root") && !screen.has_widget("JournalMap") && !crate::play::menus::faded(screen)
}

/// Whether the map, asked for `since` ago with the game running at `speed` times its pace, is open to be read and clicked
/// ([`SETTLE`]; half of it, of the game's time, where it lists its waypoints already: `listed`).
fn settled(since: Duration, speed: f64, listed: bool) -> bool {
    since >= if listed { (SETTLE / 2).div_f64(speed.max(1.0)).max(LEAST_SETTLE) } else { SETTLE }
}

/// Goes on with a fast travel under way; the step, or None when none is.
pub fn step(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    let stage = player.story.waypoints.stage.clone();
    match stage {
        Stage::Idle => Ok(None),
        Stage::Opening(since) => {
            if !screen.has_widget("JournalMap") {
                if since.is_some_and(|t| t.elapsed() > PATIENCE) {
                    log_info!(LOG, "the map did not open: no fast travel");
                    player.story.waypoints.stage = Stage::Idle;
                    if std::mem::take(&mut player.story.waypoints.reading) {
                        // (A look that did not come off is not begun again at once: the map's key would be pressed for ever.)
                        if let Some(level) = player.state.level.clone() {
                            player.story.waypoints.surveyed.insert(level, Some(Instant::now()));
                        }
                    }
                    return Ok(None);
                }
                if since.is_none() && player.saved_at.is_some_and(|t| t.elapsed() < AFTER_SAVE) {
                    // (The game hears no key while it saves: the map's would be lost.)
                    return Ok(Some(Step::Waited("the game is saving: the map in a moment".into())));
                }
                // (A key pressed while the screen fades, out of camp, is lost: pressed again every few seconds.)
                let tick = since.map(|t| t.elapsed().as_secs() / REPRESS.as_secs());
                if tick.is_none() {
                    player.story.waypoints.stage = Stage::Opening(Some(Instant::now()));
                    if player.story.waypoints.alone.is_none() && !player.story.waypoints.reading {
                        chain(player)?;
                    }
                }
                if tick.is_none_or(|tick| tick != player.story.waypoints.reclicked) {
                    player.story.waypoints.reclicked = tick.unwrap_or(0);
                    player.bridge.input(&json!([{ "key": "m" }]))?;
                }
                return Ok(Some(Step::Acted("opening the map".into())));
            }
            let listed = screen.widget("JournalMap").is_some_and(|m| m.walk().iter().any(|n| n.name == "WaypointEntryButton"));
            if since.is_none_or(|t| !settled(t.elapsed(), player.speed, listed)) {
                return Ok(Some(Step::Waited("the map opens".into())));
            }
            // (Whatever the map was opened for, the waypoints it lists are learnt.)
            let listed = read_the_map(player, screen)?;
            if std::mem::take(&mut player.story.waypoints.reading) && player.story.waypoints.wanted.is_none() {
                log_info!(LOG, "the map lists {listed} waypoints of this land ({} known in all)", player.story.waypoints.places.len());
                player.story.waypoints.stage = Stage::Idle;
                player.bridge.input(&json!([{ "key": "escape" }]))?;
                return Ok(Some(Step::Acted("read the map's waypoints".into())));
            }
            if screen.widget("JournalMap").is_some_and(|m| m.walk().iter().any(|n| n.texts().iter().any(|t| t.contains(NOWHERE)))) {
                // (The game's own bar: none is tried again while the party stays about here.)
                log_info!(LOG, "the map allows no fast travel from here");
                player.story.waypoints.nowhere = stands(player)?;
                // (The journey asked for was not made: it is asked for again, at once, as soon as the party is clear of the
                // bar. Held against its target, the one waypoint that led on was not tried again for five minutes.)
                let w = &mut player.story.waypoints;
                if let Some(here) = w.nowhere {
                    barred_at(w, here);
                }
                (w.wanted, w.last, w.fruitless) = (None, None, None);
                w.stage = Stage::Idle;
                player.bridge.input(&json!([{ "key": "escape" }]))?;
                return Ok(Some(Step::Acted("closed the map".into())));
            }
            let region = player.state.level.as_deref().and_then(|l| REGIONS.iter().find(|(lvl, _)| *lvl == l)).map(|(_, name)| *name);
            let wanted = player.story.waypoints.wanted.take();
            let (pick, how) = match &wanted {
                Some(place) => (named(screen, place), String::new()),
                None => tour_pick(player, screen, region)?.map_or((None, String::new()), |(pick, how)| (Some(pick), how)),
            };
            let Some(pick) = pick else {
                match wanted {
                    Some(place) => {
                        // (No refusal of the game's: other travels go on at once.)
                        log_info!(LOG, "the map shows no waypoint named {place}");
                        // (Its place, learnt in another playthrough's walk, is forgotten: learnt again by its shrine.)
                        player.story.waypoints.places.remove(&place);
                        player.story.waypoints.missing.insert(place, Instant::now());
                    }
                    None => {
                        log_info!(LOG, "no waypoint of the region left to try");
                        let tour = tour_of(player, &player.story.waypoints.target);
                        let w = &mut player.story.waypoints;
                        w.tried.push(String::new());
                        w.over = Some((tour, Instant::now()));
                    }
                }
                player.story.waypoints.stage = Stage::Idle;
                player.bridge.input(&json!([{ "key": "escape" }]))?;
                return Ok(Some(Step::Acted("closed the map".into())));
            };
            player.asked = Some(Instant::now());
            player.story.waypoints.fetched = left_behind(player)?;
            let at = stands(player)?;
            let before = player.story.waypoints.journeyed.map(|t| t.elapsed().as_secs());
            if player.story.waypoints.alone.is_none() {
                player.story.waypoints.journeyed = Some(Instant::now());
                // (What is owed is weighed afresh from where the journey sets the party down, and the waypoint left is not gone back to
                // at once.)
                let ours: BTreeMap<String, Pos> = region_names(screen, region).into_iter().filter_map(|name| player.story.waypoints.places.get(&name).map(|at| (name, *at))).collect();
                let left = at.and_then(|at| owed::nearest_waypoint(&ours, at));
                player.story.waypoints.owed.journeyed(left, &pick.1);
                chain(player)?;
            }
            // (Every journey is told with what it is for and how its waypoint was chosen: the user's ask of 2026-12-18.)
            let from = at.map_or_else(String::new, |at| format!(" from [{:.0}, {:.0}, {:.0}]", at[0], at[1], at[2]));
            let how = if how.is_empty() { String::new() } else { format!(" ({how})") };
            let since = before.map_or_else(|| "; the first journey of this run".to_string(), |s| format!("; the last journey {s} s ago"));
            log_info!(LOG, "fast travel to {}{from}: {}{how}{since}", pick.1, player.story.waypoints.why);
            player.story.waypoints.tried.push(pick.1.clone());
            player.story.waypoints.stage = Stage::Travelling(pick.1, Instant::now(), at);
            // (The walk under way ends here: the journey moves the party at once, which is no fault of the walk.)
            player.travel.walk = None;
            player.story.waypoints.reclicked = 0;
            player.bridge.ui_act(&json!({ "click": { "id": pick.0 } }))?;
            Ok(Some(Step::Acted("travelled to a waypoint".into())))
        }
        Stage::Travelling(name, since, was) => {
            if screen.has_widget("JournalMap") && since.elapsed() >= RECLICK && since.elapsed() < PATIENCE {
                // The map still open: the click went unheard; given again (every few seconds).
                let tick = since.elapsed().as_secs() / RECLICK.as_secs();
                let last = player.story.waypoints.reclicked;
                if last != tick {
                    player.story.waypoints.reclicked = tick;
                    let button = screen.widget("JournalMap").and_then(|m| m.walk().into_iter().find(|n| n.name == "WaypointEntryButton" && title(n) == Some(name.as_str())).map(|n| n.id));
                    if let Some(id) = button {
                        log_info!(LOG, "the map is still open: clicking {name} again");
                        player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
                        return Ok(Some(Step::Acted("clicked a waypoint again".into())));
                    }
                }
            }
            let now = stands(player)?;
            // (There already, seen to be: the game moves the party a tenth of a second after the click, and each journey stood six seconds for it, 2026-12-27.)
            let there = since.elapsed() >= LANDED && !player.arrival.loading && shown(screen) && was.zip(now).is_some_and(|(a, b)| crate::bridge::osi::flat_distance(a, b) >= TRAVELLED);
            if !there && since.elapsed() < Duration::from_secs(6) || (screen.has_widget("JournalMap") && since.elapsed() < PATIENCE) {
                return Ok(Some(Step::Waited("travelling".into())));
            }
            let moved = match (was, now) {
                (Some(a), Some(b)) => crate::bridge::osi::flat_distance(a, b) >= TRAVELLED,
                _ => true,
            };
            let open = screen.has_widget("JournalMap");
            if !moved && since.elapsed() < if open { PATIENCE * 2 } else { ARRIVAL } {
                // The screen fades out and in before the party stands at the waypoint.
                return Ok(Some(Step::Waited("travelling".into())));
            }
            if open {
                player.bridge.input(&json!([{ "key": "escape" }]))?;
            }
            player.story.waypoints.stage = Stage::Idle;
            // (The map closes on the click, too, where somebody of the party speaks up against the journey: Glut, asked whether the party leaves the
            // Underdark, was told that it stays, and the myconids' colony was held for Grymforge's waypoint from then on, 2026-12-22.)
            let elsewhere = !moved
                && now.is_some_and(|at| {
                    player.state.level.as_deref().and_then(|level| player.story.shrines.place(level, &name)).is_some_and(|shrine| crate::bridge::osi::flat_distance(shrine, at) >= TRAVELLED)
                });
            let refused = open || elsewhere;
            if let Some(at) = now.filter(|_| moved || !refused) {
                // (Where the party stands after a travel is where its waypoint is.)
                player.story.waypoints.places.insert(name.clone(), at);
                player.story.waypoints.missing.remove(&name);
            }
            if let (Some(a), Some(b)) = (was, now) {
                if crate::bridge::osi::flat_distance(a, b) < TRAVELLED && !refused {
                    // The map closed on the click and the party stands where it stood: at that waypoint already.
                    // (It stays among those tried: the next travel is to another.)
                    log_info!(LOG, "the party stood at {name} already");
                    return Ok(Some(Step::Acted("stood at the waypoint already".into())));
                }
                if crate::bridge::osi::flat_distance(a, b) < TRAVELLED {
                    // The game refused (enemies about, a fight), or one of the party did: it stands where it was; tried again later.
                    log_info!(LOG, "the travel to {name} did not happen: trying again in a minute");
                    player.story.waypoints.tried.retain(|t| *t != name);
                    player.story.waypoints.refused = Some(Instant::now());
                    return Ok(Some(Step::Acted("a travel was refused".into())));
                }
            }
            player.travel.forget_ways();
            // (What is about it is to come in first; and whoever went over a gap ahead of the others has them with it again.)
            player.arrival.landed();
            super::travel::came_back(player);
            player.story.waypoints.fetched = None;
            Ok(Some(Step::Acted("arrived at a waypoint".into())))
        }
    }
}

/// Chains every party member to the host, as a player drags the portraits together (a chained party travels as one: chained as the map is opened, for a journey clicked in the same
/// moment left the three far off where they stood, 2026-12-30).
fn chain(player: &mut Player) -> Result<(), BridgeError> {
    let Some(host) = super::host(player)? else { return Ok(()) };
    for member in super::party(player)? {
        let together = same(&member, &host) || player.bridge.query("InSamePartyGroup", &[json!(member), json!(host), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)) == Some(1);
        if !together {
            log_info!(LOG, "chaining {member} to the party");
            player.bridge.call("AttachToPartyGroup", &[json!(member), json!(host)])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_map_is_open_the_sooner_the_faster_the_game_runs() {
        let ms = Duration::from_millis;
        assert!(!settled(ms(900), 1.0, true) && settled(SETTLE / 2, 1.0, true), "half of it at the game's own pace");
        assert!(!settled(ms(590), 2.0, true) && settled(ms(600), 2.0, true), "less at twice the pace");
        assert!(!settled(ms(550), 4.0, true) && settled(LEAST_SETTLE, 4.0, true), "never less than the least");
        assert!(!settled(ms(1900), 4.0, false) && settled(SETTLE, 4.0, false), "a map that lists nothing yet is not read early");
        assert!(LEAST_SETTLE < Duration::from_secs(1));
    }

    #[test]
    fn a_stuck_walk_goes_by_the_map_only_where_that_way_ends_nearer() {
        assert!(!helps(13.0, 13.0) && !helps(13.0, 20.0), "a switch 13 m off that no way comes nearer: no journey");
        assert!(helps(13.0, 2.0), "a way that gets there where this one does not");
        assert!(helps(80.0, 20.0) && !helps(80.0, 30.0), "a way that ends well nearer, and near enough");
        assert!(!helps(5.0, 1.0), "this one gets there already");
    }
}
