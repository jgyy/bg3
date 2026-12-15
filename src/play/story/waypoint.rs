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
use crate::bridge::ui::{Node, Screen};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.waypoint");

/// How long the map may take to open, or a travel to end, before the try is dropped.
const PATIENCE: Duration = Duration::from_secs(15);
/// How far the host must have gone for a travel to count as made.
const TRAVELLED: f64 = 30.0;
/// How long after the map closed on a waypoint's click the party is at the waypoint, if it is to move at all.
const ARRIVAL: Duration = Duration::from_secs(12);
/// What the map says where it allows no fast travel.
const NOWHERE: &str = "cannot fast travel";
/// How near where the map said so no travel is tried again.
const NOWHERE_NEAR: f64 = 300.0;
/// How far short of a matter of the main line the way may end and still be walked, in metres.
const FAR_SHORT: f64 = 40.0;
/// How far short of a side matter's target a walk may end and still be taken.
const NEAR_ENOUGH: f64 = 25.0;
/// How near its target a walk that does not get there must end for a waypoint to be judged by that end.
const NEAR_WALK_END: f64 = 60.0;
/// How long a walk must be before a waypoint nearer its end is looked for.
pub const LONG_WALK: f64 = 200.0;
/// How many metres of walking a journey to a waypoint must save to be worth it.
const SAVES: f64 = 120.0;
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
/// map up within a quarter of a second nearly every time.) A map that lists no waypoint yet is given the whole of it.
const SETTLE: Duration = Duration::from_secs(2);
/// The least of that in the bot's own time.
const LEAST_SETTLE: Duration = Duration::from_millis(600);
/// How long after a click on a waypoint the map may stay open before the click is given again.
const RECLICK: Duration = Duration::from_secs(3);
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
/// The time the escapes from pockets are counted over.
const ESCAPES_WITHIN: Duration = Duration::from_secs(10 * 60);
/// What the travels out of a pocket are for, in the log.
const POCKET: &str = "a way out of a pocket";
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
    /// the waypoints no walk out from under such a bar leads to (those of other lands, most of them)
    no_walk_out: BTreeSet<String>,
    /// the hard fight the party walks out to rest for, from where no camp is to be gone to: its objective, since when, and whether
    /// the walk is over (no way out, or it took too long)
    out_to_rest: Option<(&'static str, Instant, bool)>,
    /// which round of re-clicks the waypoint last had (counted in [`RECLICK`]s since the first click), or of the
    /// map's key (in [`REPRESS`]es since the first press)
    reclicked: u64,
    /// the waypoint a travel is wanted to, by its name on the map (None: any untried one of the region)
    wanted: Option<String>,
    /// the last travel started and when, so the same one is not started again and again
    last: Option<(String, Instant)>,
    /// where a travel to each waypoint set the party down, as far as seen (kept across runs)
    pub(crate) places: BTreeMap<String, Pos>,
    /// the waypoints a travel was wanted to that the map did not show (not found yet: no travel to them is to be had),
    /// and when
    missing: BTreeMap<String, Instant>,
    /// how many times the party travelled out of a pocket, and since when they are counted
    escapes: Option<(u32, Instant)>,
    /// the walks searched from each waypoint (by level and name), and when
    walks: BTreeMap<String, (Instant, super::chart::Walks)>,
    /// the lands whose waypoints were read off the map in this run (None), or whose map showed none of theirs (when: looked
    /// at again later)
    surveyed: BTreeMap<String, Option<Instant>>,
    /// whether the map is opened only to be read: no travel follows
    reading: bool,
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
    if super::chart::short_of(player, host, from, to)?.is_none() {
        return Ok(start(player, target));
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
    for (name, at) in places.into_iter().take(ASKED) {
        // (A waypoint the party stands by is no way on: the next one is asked, not the same again and again.)
        if already_there(player, &name) {
            continue;
        }
        if super::chart::short_of(player, host, at, to)?.is_some_and(|short| short <= NEAR_ENOUGH) && travel(player, &name) {
            player.story.waypoints.started = Some(Instant::now());
            return Ok(true);
        }
    }
    player.story.waypoints.fruitless = Some((target.to_string(), Instant::now()));
    Ok(false)
}

/// How many of the waypoints nearest a spot are asked whether a walk from them leads to it (each asking searches the
/// map, a second or so when no walk does).
const ASKED: usize = 4;

/// A waypoint found from which a walk ends within `within` metres of `to`, if there is one (of the nearest `ASKED`).
pub fn leading_to(player: &mut Player, host: &str, to: Pos, within: f64) -> Result<Option<String>, BridgeError> {
    let mut places: Vec<(String, Pos)> = elsewhere(player, host)?.into_iter().filter(|(name, _)| !kept_from(player, name)).collect();
    places.sort_by(|a, b| flat_distance(a.1, to).total_cmp(&flat_distance(b.1, to)));
    for (name, at) in places.into_iter().take(ASKED) {
        if super::chart::short_of(player, host, at, to)?.is_some_and(|short| short <= within) {
            return Ok(Some(name));
        }
    }
    Ok(None)
}

/// How a target is come to.
pub enum Reach {
    /// by a walk from where the party stands (or the map cannot tell)
    Walk,
    /// by a walk from this waypoint, travelled to first
    Travel(String),
    /// by no walk, from here or from any waypoint found
    Nowhere,
}

/// How long the walks searched from a waypoint hold (doors opened since change them).
const WALKS_HOLD: Duration = Duration::from_secs(600);

/// The waypoints known and shown that the party does not stand at already (a journey to the one under its feet only
/// stands it a while: judged by a search's weighted cost, it once seemed shorter than the walk from the very same spot).
fn elsewhere(player: &mut Player, host: &str) -> Result<Vec<(String, Pos)>, BridgeError> {
    let here = player.bridge.position(host)?;
    Ok(player.story.waypoints.shown().filter(|(_, at)| here.is_none_or(|here| flat_distance(here, *at) > TRAVELLED)).collect())
}

/// The waypoints found elsewhere that may be travelled to, each with the walks from it (searched once, and held a
/// while: each search takes a second or two).
fn walks_of(player: &mut Player, host: &str) -> Result<Vec<(String, super::chart::Walks)>, BridgeError> {
    let level = player.state.level.clone().unwrap_or_default();
    let places: Vec<(String, Pos)> = elsewhere(player, host)?.into_iter().filter(|(name, _)| !kept_from(player, name)).collect();
    let stale: Vec<(String, Pos)> =
        places.iter().map(|(name, at)| (format!("{level}/{name}"), *at)).filter(|(key, _)| player.story.waypoints.walks.get(key).is_none_or(|(since, _)| since.elapsed() >= WALKS_HOLD)).collect();
    let froms: Vec<Pos> = stale.iter().map(|(_, at)| *at).collect();
    for ((key, _), walks) in stale.into_iter().zip(super::chart::walks_from_each(player, host, &froms)?) {
        if let Some(walks) = walks {
            player.story.waypoints.walks.insert(key, (Instant::now(), walks));
        }
    }
    Ok(places.into_iter().filter_map(|(name, _)| player.story.waypoints.walks.get(&format!("{level}/{name}")).map(|(_, walks)| (name.clone(), walks.clone()))).collect())
}

/// Whether some waypoint the party has found walks to `spot` and `spot` back to it (`back`: the walks from the spot):
/// None when none is known (nothing can then say the spot is shut off). Ground come into one way only, down a drop into
/// the orthon's lair, is shut off though a walk leads into it.
pub(crate) fn round_trip(player: &mut Player, host: &str, spot: Pos, back: &super::chart::Walks) -> Result<Option<bool>, BridgeError> {
    let walks = walks_of(player, host)?;
    if walks.is_empty() {
        return Ok(None);
    }
    // (Ground a land away from every waypoint found is a place of its own, come into by a door that sets one down there (the githyanki
    // crèche, 1,500 m off the pass's waypoints on the map): none of those leads to it, nor was meant to, and the party was taken
    // out of it by the map a second after it had come in, again and again.)
    let near = walks.iter().filter_map(|(name, _)| player.story.waypoints.places.get(name)).any(|at| flat_distance(*at, spot) <= APART);
    if !near {
        return Ok(None);
    }
    let there = |name: &str, from: &super::chart::Walks| from.to(&[spot])[0].is_some() && player.story.waypoints.places.get(name).is_some_and(|at| back.to(&[*at])[0].is_some());
    Ok(Some(walks.iter().any(|(name, from)| there(name, from))))
}

/// Of the waypoints found, the one from which a walk to one of `spots` is the shortest, with the spot's index and the
/// walk, asked of the level's map.
pub fn shortest_from(player: &mut Player, host: &str, spots: &[Pos]) -> Result<Option<(String, usize, f64)>, BridgeError> {
    let mut best: Option<(String, usize, f64)> = None;
    for (name, walks) in walks_of(player, host)? {
        for (i, walk) in walks.to(spots).iter().enumerate() {
            if let Some(walk) = walk.filter(|walk| best.as_ref().is_none_or(|(_, _, b)| walk < b)) {
                best = Some((name.clone(), i, walk));
            }
        }
    }
    Ok(best)
}

/// For each of `spots`, the waypoint found from which the walk to it is the shortest, and that walk (none a journey could not be
/// begun to now: one the party stands by or was brought to a moment ago was chosen, refused and waited for, for a minute and more).
pub(crate) fn nearest_to_each(player: &mut Player, host: &str, spots: &[Pos]) -> Result<Vec<Option<(String, f64)>>, BridgeError> {
    let mut best: Vec<Option<(String, f64)>> = vec![None; spots.len()];
    for (name, walks) in walks_of(player, host)? {
        if not_now(player, &name) {
            continue;
        }
        for (kept, walk) in best.iter_mut().zip(walks.to(spots)) {
            if let Some(walk) = walk.filter(|walk| kept.as_ref().is_none_or(|(_, b)| walk < b)) {
                *kept = Some((name.clone(), walk));
            }
        }
    }
    Ok(best)
}

/// Whether a journey to a waypoint that leaves a walk of `then` metres saves enough over a walk of `now`.
pub fn worth_it(now: f64, then: f64) -> bool {
    then + SAVES < now
}

/// How `target` is come to from where `host` stands, asked of the level's map: a long walk is begun from the waypoint
/// nearest its end, and a side matter no walk comes near is left (walking to where a way ends short of it, then
/// travelling to try the next waypoint, went to and fro for nothing).
pub fn reach(player: &mut Player, host: &str, target: &str, side: bool) -> Result<Reach, BridgeError> {
    let (Some(from), Some(to)) = (player.bridge.position(host)?, player.bridge.position(target)?) else { return Ok(Reach::Walk) };
    // (A side matter whose target stands in another land (a companion left behind in the last one) is not walked to.)
    if side && matches!((player.bridge.region(host)?, player.bridge.region(target)?), (Some(here), Some(there)) if here != there) {
        return Ok(Reach::Nowhere);
    }
    let here = super::chart::walk_length(player, host, from, to)?;
    if here.is_some_and(|walk| walk <= LONG_WALK) {
        return Ok(Reach::Walk);
    }
    // (Weighed as the walks from the waypoints are, a door that leads elsewhere counted as its using: by its length on the
    // ground, such a way from here seemed far longer, and the party went back to a waypoint to walk it all again.)
    let weighed = |player: &mut Player, at: Pos| -> Result<Option<f64>, BridgeError> { Ok(super::chart::walks_to(player, host, from, &[at])?.and_then(|walks| walks.first().copied().flatten())) };
    if let Some((name, _, walk)) = shortest_from(player, host, &[to])? {
        if weighed(player, to)?.is_none_or(|now| worth_it(now, walk)) {
            return Ok(Reach::Travel(name));
        }
    }
    // (Nor does a walk get right to what stands off the ground, a mark on a tree: judged then by where the walk from
    // here ends. A letter in the swamp was walked 360 m to, past a waypoint 90 m from it.)
    if here.is_none() {
        if let Some((end, _)) = super::chart::way_end(player, host, from, to)?.filter(|(end, _)| flat_distance(*end, to) <= NEAR_WALK_END) {
            if let Some((name, _, walk)) = shortest_from(player, host, &[end])? {
                if weighed(player, end)?.is_none_or(|now| worth_it(now, walk)) {
                    return Ok(Reach::Travel(name));
                }
            }
        }
    }
    // (A matter of the main line is walked towards though the way ends short of it, but not where it ends a long way
    // off: one was walked 300, 180 and 120 metres towards, ending 73 short each time.)
    let enough = if side { NEAR_ENOUGH } else { FAR_SHORT };
    if here.is_some() || super::chart::short_of(player, host, from, to)?.is_none_or(|short| short <= enough) {
        return Ok(Reach::Walk);
    }
    Ok(leading_to(player, host, to, NEAR_ENOUGH)?.map_or(Reach::Nowhere, Reach::Travel))
}

impl Waypoints {
    /// Forgets the walks searched from the waypoints: they are searched afresh when next asked for.
    pub(crate) fn forget_walks(&mut self) {
        self.walks.clear();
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
    fn shown(&self) -> impl Iterator<Item = (String, Pos)> + '_ {
        self.places.iter().filter(|(name, _)| !self.missing(name)).map(|(name, at)| (name.clone(), *at))
    }

    /// Forgets a travel under way, and which were tried (a game loaded: the party stands where the save has it).
    pub fn loaded(&mut self) {
        self.stage = Stage::Idle;
        self.tried.clear();
        self.refused = None;
        self.nowhere = None;
        self.no_walk_out.clear();
        self.out_to_rest = None;
        self.last = None;
        // (A save has its doors as they were: searched afresh.)
        self.walks.clear();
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
    let here = player.story.host.as_deref().and_then(|host| player.bridge.position(host).ok().flatten());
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
    let Some(at) = player.story.waypoints.nowhere else { return false };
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
    let Some(barred) = player.story.waypoints.nowhere else { return Ok(None) };
    let Some(from) = player.bridge.position(host)? else { return Ok(None) };
    if flat_distance(from, barred) >= CLEAR_AT {
        player.story.waypoints.nowhere = None;
        return Ok(None);
    }
    let mut places: Vec<(String, Pos)> =
        elsewhere(player, host)?.into_iter().filter(|(place, at)| flat_distance(*at, barred) >= CLEAR_AT + CLEAR_OF_IT && !player.story.waypoints.no_walk_out.contains(place)).collect();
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

/// The walk out of a place the game lets nobody go to camp from (Moonrise Towers stormed), to rest before the hard fight of the
/// objective under way: towards the nearest waypoint a walk leads to, until the camp is to be had on the way (the caller then rests,
/// and the party comes back as it went). None where no walk leads out, or it took too long: the fight is then gone into as it is.
/// (The party went up to Ketheric with two of twenty-four spell slots left, 2026-12-15; who storms the towers may step out of them,
/// rest, and come back: the Harpers wait.)
pub(super) fn out_to_rest(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    // (Not out of what is not to be taken up halfway: a trial the host goes through alone, a burning house.)
    let Some(name) = player.story.current().filter(|o| o.rested && !o.alone && !o.apart && !o.stays).map(|o| o.name) else { return Ok(None) };
    let (since, over) = match player.story.waypoints.out_to_rest {
        Some((of, since, over)) if of == name => (since, over || since.elapsed() > OUT_TO_REST),
        _ => {
            player.story.waypoints.no_walk_out.clear();
            log_info!(LOG, "{name}: no way to camp from here and a hard fight ahead: out to where there is one");
            (Instant::now(), false)
        }
    };
    player.story.waypoints.out_to_rest = Some((name, since, over));
    let Some(from) = player.bridge.position(host)?.filter(|_| !over) else { return Ok(None) };
    let mut places: Vec<(String, Pos)> = elsewhere(player, host)?.into_iter().filter(|(place, _)| !player.story.waypoints.no_walk_out.contains(place)).collect();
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
    if player.story.waypoints.nowhere.is_none() || player.state.in_combat() {
        return Ok(None);
    }
    let Some(target) = super::target(&o.goal) else { return Ok(None) };
    if player.bridge.distance(host, target)?.is_none_or(|d| d <= BEYOND_THE_BAR) {
        return Ok(None);
    }
    walk_clear(player, host, o.name)
}

/// Begins a tour (see [`start_few`]).
fn begin(player: &mut Player, target: &str, most: usize) -> bool {
    if tour_over(player, target) || in_camp(player) {
        return false;
    }
    if barred_here(player) {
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
    w.stage = Stage::Opening(None);
    w.started = Some(Instant::now());
    true
}

/// Travels out of a pocket `host` stands in, if it stands in one (see [`super::chart::cramped`]): what was found out
/// of reach from there is asked about again from elsewhere, instead of being given up (a jump that failed left the
/// host on a ledge, and the whole level was taken to be explored and hunted out). The step, or None when the host is in
/// no pocket, or no travel gets it out.
pub fn escape(player: &mut Player, host: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    // (Not while what is pursued keeps the party to one part of the land: the journey out undid the ride that had brought it
    // there, the cable car of the Mountain Pass, and the ride was made again, four times over.)
    if player.story.current().is_some_and(|o| matches!(o.ground, super::walkthrough::Ground::Around(..) | super::walkthrough::Ground::Below(_))) {
        return Ok(None);
    }
    let Some(from) = player.bridge.position(host)? else { return Ok(None) };
    if player.state.in_combat() || !super::chart::cramped(player, host, from)? {
        return Ok(None);
    }
    let w = &player.story.waypoints;
    if w.stage != Stage::Idle || w.refused.is_some_and(|t| t.elapsed() < RETRY) {
        return Ok(Some(Step::Waited(format!("{name}: in a pocket, a travel out of it in a moment"))));
    }
    let made = w.escapes.filter(|(_, since)| since.elapsed() < ESCAPES_WITHIN).unwrap_or((0, Instant::now()));
    if made.0 >= ESCAPES || !start(player, POCKET) {
        return Ok(None);
    }
    log_info!(LOG, "{name}: no walk leads out of the ground about [{:.0}, {:.0}, {:.0}]: by the map", from[0], from[1], from[2]);
    player.story.waypoints.escapes = Some((made.0 + 1, made.1));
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
}

/// Starts a fast travel to the waypoint named `place` on the map (in whatever region: a journey the walkthrough asks
/// for); whether one is started (not while one is under way, nor right after the game refused one).
pub fn travel(player: &mut Player, place: &str) -> bool {
    if in_camp(player) || barred_here(player) || not_now(player, place) {
        return false;
    }
    let w = &mut player.story.waypoints;
    if w.stage != Stage::Idle || w.refused.is_some_and(|t| t.elapsed() < RETRY) {
        return false;
    }
    w.last = Some((place.to_string(), Instant::now()));
    log_info!(LOG, "fast travel to {place}, by the map");
    w.wanted = Some(place.to_string());
    w.stage = Stage::Opening(None);
    // (A journey to another region is asked about: the bot is the one asking.)
    player.asked = Some(Instant::now());
    true
}

/// Whether the map, asked for `since` ago with the game running at `speed` times its pace, is open to be read and clicked
/// ([`SETTLE`] of the game's time, where it lists its waypoints already: `listed`).
fn settled(since: Duration, speed: f64, listed: bool) -> bool {
    since >= if listed { SETTLE.div_f64(speed.max(1.0)).max(LEAST_SETTLE) } else { SETTLE }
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
                player.story.waypoints.nowhere = match super::host(player)? {
                    Some(host) => player.bridge.position(&host)?,
                    None => None,
                };
                // (The journey asked for was not made: it is asked for again, at once, as soon as the party is clear of the
                // bar. Held against its target, the one waypoint that led on was not tried again for five minutes.)
                let w = &mut player.story.waypoints;
                (w.wanted, w.last, w.fruitless) = (None, None, None);
                w.stage = Stage::Idle;
                player.bridge.input(&json!([{ "key": "escape" }]))?;
                return Ok(Some(Step::Acted("closed the map".into())));
            }
            let region = player.state.level.as_deref().and_then(|l| REGIONS.iter().find(|(lvl, _)| *lvl == l)).map(|(_, name)| *name);
            let wanted = player.story.waypoints.wanted.take();
            let pick = match &wanted {
                Some(place) => named(screen, place),
                None => {
                    let near = heading(player)?;
                    let w = &player.story.waypoints;
                    let shut = KEPT_FROM.iter().filter(|(name, _, _)| kept_from(player, name)).map(|(name, _, _)| name.to_string());
                    let skip: Vec<String> = w.tried.iter().cloned().chain(shut).collect();
                    choose(screen, region, &skip, &w.places, near)
                }
            };
            let Some(pick) = pick else {
                match wanted {
                    Some(place) => {
                        // (No refusal of the game's: other travels go on at once.)
                        log_info!(LOG, "the map shows no waypoint named {place}");
                        // (Its place, learnt in another playthrough's walk, is forgotten: learnt again once the party
                        // stands by its shrine, which finds it.)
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
            chain(player)?;
            log_info!(LOG, "fast travel to {}", pick.1);
            player.story.waypoints.tried.push(pick.1.clone());
            let at = match super::host(player)? {
                Some(h) => player.bridge.position(&h)?,
                None => None,
            };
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
            if since.elapsed() < Duration::from_secs(6) || (screen.has_widget("JournalMap") && since.elapsed() < PATIENCE) {
                return Ok(Some(Step::Waited("travelling".into())));
            }
            let now = match super::host(player)? {
                Some(h) => player.bridge.position(&h)?,
                None => None,
            };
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
            if let Some(at) = now.filter(|_| moved || !open) {
                // (Where the party stands after a travel is where its waypoint is.)
                player.story.waypoints.places.insert(name.clone(), at);
                player.story.waypoints.missing.remove(&name);
            }
            if let (Some(a), Some(b)) = (was, now) {
                if crate::bridge::osi::flat_distance(a, b) < TRAVELLED && !open {
                    // The map closed on the click and the party stands where it stood: at that waypoint already.
                    // (It stays among those tried: the next travel is to another.)
                    log_info!(LOG, "the party stood at {name} already");
                    return Ok(Some(Step::Acted("stood at the waypoint already".into())));
                }
                if crate::bridge::osi::flat_distance(a, b) < TRAVELLED {
                    // The game refused (enemies about, a fight): the party stands where it was; tried again later.
                    log_info!(LOG, "the travel to {name} did not happen: trying again in a minute");
                    player.story.waypoints.tried.retain(|t| *t != name);
                    player.story.waypoints.refused = Some(Instant::now());
                    return Ok(Some(Step::Acted("a travel was refused".into())));
                }
            }
            player.travel.forget_ways();
            Ok(Some(Step::Acted("arrived at a waypoint".into())))
        }
    }
}

/// Chains every party member to the host, as a player drags the portraits together (a chained party travels as one).
fn chain(player: &mut Player) -> Result<(), BridgeError> {
    let Some(host) = super::host(player)? else { return Ok(()) };
    for member in super::party(player)? {
        if same(&member, &host) {
            continue;
        }
        let together = player.bridge.query("InSamePartyGroup", &[json!(member), json!(host), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)) == Some(1);
        if !together {
            log_info!(LOG, "chaining {member} to the party");
            player.bridge.call("AttachToPartyGroup", &[json!(member), json!(host)])?;
        }
    }
    Ok(())
}

/// The name on a waypoint's button, as the waypoint is known by (the map writes one of them with a space at its end).
fn title(button: &Node) -> Option<&str> {
    button.first_text().map(str::trim)
}

/// The button of the waypoint named `place` on the map (its id and name), in whatever region.
fn named(screen: &Screen, place: &str) -> Option<(i64, String)> {
    let map = screen.widget("JournalMap")?;
    map.walk().into_iter().find(|n| n.name == "WaypointEntryButton" && title(n) == Some(place.trim())).map(|n| (n.id, place.to_string()))
}

/// Where a travel is wanted to lead near: its target, else the objective's.
fn heading(player: &mut Player) -> Result<Option<Pos>, BridgeError> {
    if let Some(at) = player.bridge.position(&player.story.waypoints.target).ok().flatten() {
        return Ok(Some(at));
    }
    match player.story.current().and_then(|o| super::target(&o.goal)) {
        Some(target) => player.bridge.position(target),
        None => Ok(None),
    }
}

/// The waypoint button to click on the map (its id and name), of the region's group and not tried yet: the one known
/// to be nearest `near` when it is close by, else the first not known yet, else the nearest known.
fn choose(screen: &Screen, region: Option<&str>, tried: &[String], places: &BTreeMap<String, Pos>, near: Option<Pos>) -> Option<(i64, String)> {
    let candidates = untried(screen, region, tried);
    let Some(near) = near else { return candidates.into_iter().next() };
    // (Height counts double: a floor above is far.)
    let far = |at: &Pos| ((at[0] - near[0]).powi(2) + (at[2] - near[2]).powi(2) + (2.0 * (at[1] - near[1])).powi(2)).sqrt();
    let nearest = candidates.iter().filter_map(|c| places.get(&c.1).map(|at| (far(at), c))).min_by(|a, b| a.0.total_cmp(&b.0));
    match nearest {
        Some((d, c)) if d <= CLOSE => Some(c.clone()),
        _ => candidates.iter().find(|c| !places.contains_key(&c.1)).or(nearest.map(|(_, c)| c)).cloned(),
    }
}

/// The region's waypoints not tried yet, in the map's order.
fn untried(screen: &Screen, region: Option<&str>, tried: &[String]) -> Vec<(i64, String)> {
    let (Some(map), Some(region)) = (screen.widget("JournalMap"), region) else { return Vec::new() };
    // The list of waypoints (the map's own labels name the same places) reads: a region's heading, its waypoints, the next
    // region's heading ... Only the region's own are meant (another region's is a journey the bot did not mean), and a heading
    // is a text on no button: one of the city's waypoints has the city's own name.
    let list = map.named("Waypoints").unwrap_or(map);
    let (mut under, mut buttons, mut found) = (None, std::collections::HashSet::new(), Vec::new());
    for n in list.walk() {
        if n.name == "WaypointEntryButton" {
            buttons.extend(n.walk().into_iter().map(|part| part.id));
            if let Some(name) = title(n).filter(|name| under == Some(region) && !tried.iter().any(|t| t == name)) {
                found.push((n.id, name.to_string()));
            }
        } else if !buttons.contains(&n.id) {
            under = n.text.as_deref().map(str::trim).and_then(|text| REGIONS.iter().map(|(_, heading)| *heading).find(|heading| *heading == text)).or(under);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::lenient;
    use crate::bridge::ui::View;
    use serde_json::{json, Value};

    #[test]
    fn the_map_is_open_the_sooner_the_faster_the_game_runs() {
        let ms = Duration::from_millis;
        assert!(!settled(ms(1900), 1.0, true) && settled(SETTLE, 1.0, true), "the whole of it at the game's own pace");
        assert!(!settled(ms(600), 2.0, true) && settled(ms(1000), 2.0, true), "half of it at twice the pace");
        assert!(!settled(ms(550), 4.0, true) && settled(LEAST_SETTLE, 4.0, true), "never less than the least");
        assert!(!settled(ms(1900), 4.0, false) && settled(SETTLE, 4.0, false), "a map that lists nothing yet is not read early");
        assert!(LEAST_SETTLE < Duration::from_secs(1));
    }

    /// A waypoint entry button.
    fn entry(id: i64, name: &str) -> Value {
        json!({"id": id, "type": "ls.LSButton", "name": "WaypointEntryButton", "children": [{"id": id + 1000, "type": "TextBlock", "text": name}]})
    }

    #[test]
    fn the_region_s_untried_waypoint_is_picked() {
        let map = json!([
            {"id": 90, "type": "TextBlock", "text": "Trielta Crags"},
            {"id": 91, "type": "ItemsControl", "name": "Waypoints", "children": [
            {"id": 1, "type": "TextBlock", "text": "Wilderness"},
            {"id": 2, "type": "ItemsControl", "name": "RegionWaypoints", "children": [entry(10, "Overgrown Ruins"), entry(11, "Roadside Cliffs")]},
            {"id": 3, "type": "TextBlock", "text": "Githyanki Crèche"},
            {"id": 4, "type": "ItemsControl", "name": "RegionWaypoints", "children": [entry(12, "Trielta Crags"), entry(13, "Rosymorn Monastery")]},
            ]},
        ]);
        let view: View = lenient::model(&json!({"view": 1, "tree": {"id": 0, "type": "ls.UICanvas", "children": [{"id": 5, "type": "ls.UIWidget", "name": "JournalMap", "children": map}]}}));
        let screen = Screen::new(vec![view]);
        let none = BTreeMap::new();
        assert_eq!(choose(&screen, Some("Githyanki Crèche"), &[], &none, None), Some((12, "Trielta Crags".to_string())));
        assert_eq!(choose(&screen, Some("Githyanki Crèche"), &["Trielta Crags".to_string()], &none, None), Some((13, "Rosymorn Monastery".to_string())));
        assert_eq!(choose(&screen, Some("Wilderness"), &["Overgrown Ruins".to_string(), "Roadside Cliffs".to_string()], &none, None), None);
        // Known places: the one close to the target is taken; where none known is close, one not known yet.
        let known = BTreeMap::from([("Rosymorn Monastery".to_string(), [100.0, 0.0, 0.0])]);
        assert_eq!(choose(&screen, Some("Githyanki Crèche"), &[], &known, Some([90.0, 0.0, 0.0])).map(|c| c.1), Some("Rosymorn Monastery".to_string()));
        assert_eq!(choose(&screen, Some("Githyanki Crèche"), &[], &known, Some([900.0, 0.0, 0.0])).map(|c| c.1), Some("Trielta Crags".to_string()));
        assert_eq!(named(&screen, "Roadside Cliffs"), Some((11, "Roadside Cliffs".to_string())), "a named one, whatever the region");
        assert_eq!(named(&screen, "Blighted Village"), None);
    }

    #[test]
    fn the_city_s_waypoints_are_found_under_its_heading() {
        let map = json!([{"id": 91, "type": "ItemsControl", "name": "Waypoints", "children": [
            {"id": 1, "type": "TextBlock", "text": "Wyrm's Crossing"},
            {"id": 2, "type": "ItemsControl", "name": "RegionWaypoints", "children": [entry(10, "Rivington"), entry(11, "South Span of Wyrm's Crossing ")]},
            {"id": 3, "type": "TextBlock", "text": "Baldur's Gate"},
            {"id": 4, "type": "ItemsControl", "name": "RegionWaypoints", "children": [entry(12, "Basilisk Gate"), entry(13, "Baldur's Gate")]},
        ]}]);
        let view: View = lenient::model(&json!({"view": 1, "tree": {"id": 0, "type": "ls.UICanvas", "children": [{"id": 5, "type": "ls.UIWidget", "name": "JournalMap", "children": map}]}}));
        let screen = Screen::new(vec![view]);
        let heading = |level: &str| REGIONS.iter().find(|(of, _)| *of == level).map(|(_, name)| *name);
        let names = |level: &str| untried(&screen, heading(level), &[]).into_iter().map(|(_, name)| name).collect::<Vec<_>>();
        assert_eq!(names("CTY_Main_A"), ["Basilisk Gate", "Baldur's Gate"]);
        assert_eq!(names("BGO_Main_A"), ["Rivington", "South Span of Wyrm's Crossing"], "the name without the space at its end");
        assert_eq!(named(&screen, "South Span of Wyrm's Crossing").map(|n| n.0), Some(11));
        assert_eq!(named(&screen, "Baldur's Gate").map(|n| n.0), Some(13), "the waypoint, not the heading");
    }
}
