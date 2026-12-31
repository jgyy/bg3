//! Setting foot in every area the game gives a level of its own, and in none below its level (the user's rule,
//! 2026-12-14; the areas are in [`table`], their bounds in the game's files: [`crate::map::areas`]).
//!
//! Where the party stands is looked at as it plays, and each area it stands in for the first time is kept with the
//! party's level then (`memory.json`: `areas`). What it had been in before that was kept is told by the ground the
//! explorer had seen there.

pub(crate) mod aside;
pub(crate) mod gate;
pub(crate) mod journal;
mod keys;
pub(crate) mod table;

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use crate::bridge::osi::{flat_distance, guid, Pos};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::map::tiles::tiles;
use crate::map::Area;
use crate::play::story::walkthrough::{progress, Goal, MAIN_LINE};
use crate::play::story::{chart, travel, waypoint};
use crate::play::{Player, Step};
use crate::{log_info, log_warning};
use table::{Listed, AREAS};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.areas");

/// How often the party's place is looked at for the areas it stands in.
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// How often the count of the areas is told in the log.
const TELL_EVERY: Duration = Duration::from_secs(30 * 60);
/// The side of a tile of seen ground and the height of a storey of it, in metres (see [`crate::map::tiles`]).
const TILE: (f64, f64) = (20.0, 6.0);
/// How far short of a spot the map's way may end for the spot to be walked to.
const SHORT: f64 = 10.0;
/// How long a walk into an area may get no nearer before its spot is left for another.
const PATIENCE: Duration = Duration::from_secs(90);
/// How long an area no walk led into is let be before it is tried again (ways open: a level gained, a door, a lever).
const ASIDE: Duration = Duration::from_secs(40 * 60);
/// How long one is whose only lock somebody could have seen picked: they walk on.
const ASIDE_SEEN: Duration = Duration::from_secs(5 * 60);
/// How many of an area's spots are asked of the map's way, the nearest first, before the area is let be.
const SPOTS: usize = 4;
/// How near a spot tried in vain another is taken for the same.
const SAME_SPOT: f64 = 12.0;
/// How long after a journey by the map for an area another is not begun for it.
const BROUGHT: Duration = Duration::from_secs(10 * 60);

/// What is kept of the areas.
#[derive(Debug, Clone, Default)]
pub(crate) struct Visits {
    /// the areas (by their triggers' names) the party has stood in, each with the party's level when it first did (0: told
    /// by the ground it had seen before visits were kept) and when that was (seconds of the calendar)
    pub(crate) stood: BTreeMap<String, (i64, u64)>,
    /// the save kept from before each step that closes lands for good (by the step's name: see [`gate`])
    pub(crate) before: BTreeMap<String, gate::Save>,
    /// how many times that save was loaded for areas left behind the step
    pub(crate) reloads: BTreeMap<String, u32>,
    /// the areas (by their names in the game's table) no gate asks for any more, and the quests (`quest:` and the
    /// journal's name)
    pub(crate) let_go: BTreeSet<String>,
    /// the party's level at the last look (0 before the first)
    pub(crate) strength: i64,
    /// up to which level the areas of each land were open to the party when it was last explored (see [`open_to`])
    pub(crate) opened: BTreeMap<String, i64>,
    /// when a gate last told what it holds for
    told_gate: Option<Instant>,
    /// what the party was last sent back for: the lands an area is owed in, and the objectives that bring whoever is missed
    pub(crate) reopen: (BTreeSet<&'static str>, BTreeSet<&'static str>),
    /// how many times each objective given up was taken up again while a gate held
    pub(crate) again: BTreeMap<&'static str, u32>,
    /// whether the areas a gate holds for are being tried for the last time (see [`gate::let_pass`])
    last_try: bool,
    /// whether the step into the pool was found barred when its gate was last asked (Minthara not saved: see [`gate::pool_barred`])
    pub(crate) pool_barred: bool,
    /// the side matters asked about of late, each with when and whether it waits for its area's level (see [`waits`])
    waiting: BTreeMap<&'static str, (Instant, bool)>,
    /// who of the gates' followers is of the camp (see [`gate`]; asked anew after a load: the older game may be without them)
    had: BTreeSet<&'static str>,
    /// when the others were last looked for, and which were not had then (their places in the gates' list)
    followers: Option<(Instant, Vec<usize>)>,
    /// what is known of the journal's quests (asked anew after a load)
    book: journal::Book,
    /// the quest a save was loaded for, until it is open again
    sought: Option<&'static str>,
    /// when the party's place was last looked at
    looked: Option<Instant>,
    /// where the host stood then
    spot: Option<Pos>,
    /// when the count was last told
    told: Option<Instant>,
    /// the area walked into now: its name, the spot of its ground walked to, the least of the way left so far and when
    /// that was
    going: Option<(String, Pos, f64, Instant)>,
    /// the spots tried in vain
    tried: Vec<Pos>,
    /// the areas no walk led into of late, when they were let be, and for how long
    aside: BTreeMap<String, (Instant, Duration)>,
    /// the areas no way into which was told of, and when
    told_shut: BTreeMap<String, Instant>,
    /// the keys fetched for the areas' locked doors
    keys: keys::Keys,
    /// the ground of the land under way: the land, and a spot of each of its tiles
    ground: Option<(String, Vec<Pos>)>,
    /// the area the party last journeyed by the map for, and when
    brought: Option<(String, Instant)>,
}

impl Visits {
    /// Whether the party is on its way into an area.
    pub(crate) fn under_way(&self) -> bool {
        self.going.is_some()
    }

    /// A game saved at `saved` (seconds of the calendar, 0 where not known) was loaded: the areas first stood in since are
    /// not stood in in that game.
    pub(crate) fn rewind(&mut self, saved: u64) {
        if saved > 0 {
            self.stood.retain(|_, (_, at)| *at <= saved);
        }
    }

    /// Forgets what was tried of late (a game loaded: the party stands where the save has it, the journeys made since unmade. A
    /// fall right after the journey to the Underdark's beach once left the cove there for no way in, for forty minutes).
    pub(crate) fn loaded(&mut self) {
        (self.going, self.brought, self.followers) = (None, None, None);
        self.had.clear();
        self.book = journal::Book::default();
        self.tried.clear();
        self.aside.clear();
        self.keys = keys::Keys::default();
    }

    /// Whether the area `name` is let be for now: no walk led into it of late.
    fn let_be(&self, name: &str) -> bool {
        self.aside.get(name).is_some_and(|(at, how_long)| at.elapsed() < *how_long)
    }

    /// Leaves the spot walked to now, when one is (it held the party where it stood); whether one was.
    pub(crate) fn skip_current(&mut self) -> bool {
        match self.going.take() {
            Some((_, spot, ..)) => {
                self.tried.push(spot);
                true
            }
            None => false,
        }
    }
}

/// Areas walked into only once an objective of the walkthrough is done, or given up (by the start of their names): the
/// Underdark's after the Selûnite outpost's moonstone, whose statues' beams drive off whoever arrives by its waypoint; what lies
/// under Wyrm's Rock once Gortash is crowned and the fortress lets the party walk it; the cellars his people keep once the pact
/// with him is made (a slip there before it is a fight with them), and the Foundry after the Iron Throne, which a switch in it takes
/// away unvisited.
const AFTER: [(&str, &str); 9] = [
    ("UND_", "break the moonstone of the Selûnite outpost"),
    ("WYR_WyrmsRock", "see Gortash crowned"),
    ("WYR_AnsurDungeon", "see Gortash crowned"),
    ("CTY_BaldursMouth", "go back to Wyrm's Rock for Gortash"),
    ("BGH_BaldursMouth", "go back to Wyrm's Rock for Gortash"),
    ("CTY_FireWorks", "go back to Wyrm's Rock for Gortash"),
    ("CTY_SteelWatch", "go back to Wyrm's Rock for Gortash"),
    ("CTY_SteelWatch", "take the submersible to the Iron Throne"),
    // (The game's level is the eleventh, but its two dozen, the Justiciar and Viconia took the whole party down there at that level,
    // 2026-12-21: the cloister is walked into at the twelfth.)
    ("CTY_SharranGrotto", "grow to level 12 for Bhaal's temple"),
];

/// The starts of the names of the areas not to be walked into yet: those whose objective of [`AFTER`] is neither done nor
/// given up.
fn not_yet(player: &mut Player, host: &str, land: &str) -> Result<Vec<&'static str>, BridgeError> {
    let mut waiting = Vec::new();
    for (start, name) in AFTER {
        let Some(o) = MAIN_LINE.iter().find(|o| o.name == name && o.level == land) else { continue };
        if !player.story.given_up().contains_key(name) && !progress::done(player, host, land, o)? {
            waiting.push(start);
        }
    }
    Ok(waiting)
}

/// Whether an area is a campsite: stood in by going to camp from the right place, not by a walk.
pub(super) fn camp(area: &Area) -> bool {
    area.name.starts_with("CAMP") || area.name.starts_with("CMP_") || area.name.ends_with("_Camp")
}

/// The areas of `land` to walk into now: those not stood in yet that a party of `strength` is of the level of, the
/// campsites and those let be of late aside.
fn open<'a>(all: &'a [Area], visits: &Visits, land: &str, strength: i64, waiting: &[&str]) -> Vec<&'a Area> {
    all.iter()
        .filter(|a| a.land == land && !camp(a) && a.level <= open_to(all, land, strength) && !visits.stood.contains_key(&a.name) && !visits.let_be(&a.name))
        .filter(|a| !waiting.iter().any(|start| a.name.starts_with(start)))
        .collect()
}

/// Sets out by the map to the waypoint nearest one of `spots` (each with its area's place in `wanted`), once in a while for each
/// area: the step, or None when no journey is begun. With `walk` (the walk from here) only where the journey saves much of it.
fn by_the_map(player: &mut Player, who: &str, name: &str, wanted: &[&Area], spots: &[(usize, Pos)], walk: Option<f64>) -> Result<Option<Step>, BridgeError> {
    let places: Vec<Pos> = spots.iter().map(|(_, spot)| *spot).collect();
    let by_map = waypoint::nearest_to_each(player, who, &places)?;
    let mut journeys: Vec<(f64, usize, String)> = spots.iter().zip(by_map).filter_map(|((i, _), found)| found.map(|(place, then)| (then, *i, place))).collect();
    journeys.retain(|(then, ..)| walk.is_none_or(|now| waypoint::worth_it(player, now, *then)));
    journeys.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (then, i, place) in journeys {
        let area = wanted[i].name.clone();
        if player.story.explore.visits.brought.as_ref().is_some_and(|(of, at)| *of == area && at.elapsed() < BROUGHT) {
            continue;
        }
        if travel::together(player, who) && waypoint::travel(player, &place) {
            log_info!(LOG, "{name}: by the map to {place}, {then:.0} m from the ground of {}", called(wanted[i]));
            player.story.explore.visits.brought = Some((area, Instant::now()));
            player.story.waypoints.forget_walks();
            return Ok(Some(Step::Acted(format!("{name}: fast travel on to {place}"))));
        }
    }
    Ok(None)
}

/// How far a party of the last level walks to set foot in an area no errand leads into, in metres. (Fourteen cellars of the Lower City were gone down into and left again the moment the party
/// stood in them, 1,540 m over the same streets in eleven minutes: "still a lot of back and forth walking fix it", the user, 2026-12-30.)
const AT_THE_DOOR: f64 = 25.0;

/// What [`chart::doors_into`] says of a door the party gets through: open, or with a lock it picks.
const PASSED: [&str; 2] = ["open", "locked, to be picked"];

/// The `spots` of the areas `wanted`, and with them where the doors into each stand on this side (each with its area's place in `wanted`).
fn with_mouths(player: &mut Player, wanted: &[&Area], spots: &[(usize, Pos)]) -> Result<Vec<(usize, Pos)>, BridgeError> {
    let mut mouths = spots.to_vec();
    for (i, area) in wanted.iter().enumerate() {
        mouths.extend(chart::doors_into(player, &|at| area.holds(at))?.into_iter().filter(|(_, state)| PASSED.contains(state)).map(|(door, _)| (i, door.low)));
    }
    Ok(mouths)
}

/// For the areas of `wanted` to none of whose ground a walk leads (`nearest` has the walks found): where the doors into them that a
/// walk from `from` does lead to come out, as spots of the area's ground, each with its walk and its area's place in `wanted`. (What
/// lies beyond is cut off there by what the party has to see to on the spot. Six cellars of the Lower City have gas pits, trip wires
/// or plates across the room at the foot of their ladder: the ways keep off every trap known of, so no spot of theirs was ever come
/// to, and not one was gone down into to make the traps safe, 2026-12-16.)
fn ways_in(player: &mut Player, who: &str, from: Pos, wanted: &[&Area], nearest: &[(f64, usize, Pos)]) -> Result<Vec<(f64, usize, Pos)>, BridgeError> {
    let mut ends: Vec<(usize, Pos)> = Vec::new();
    for (i, area) in wanted.iter().enumerate().filter(|(i, _)| !nearest.iter().any(|(_, reached, _)| reached == i)) {
        let doors = chart::doors_into(player, &|at| area.holds(at))?;
        ends.extend(doors.into_iter().filter(|(_, state)| PASSED.contains(state)).map(|(door, _)| (i, door.high)));
    }
    ends.retain(|(_, end)| !player.story.explore.visits.tried.iter().any(|t| flat_distance(*t, *end) < SAME_SPOT && (t[1] - end[1]).abs() < TILE.1));
    let places: Vec<Pos> = ends.iter().map(|(_, end)| *end).collect();
    let walks = if places.is_empty() { None } else { chart::walks_to(player, who, from, &places)? };
    Ok(ends.into_iter().zip(walks.unwrap_or_default()).filter_map(|((i, end), walk)| walk.map(|walk| (walk, i, end))).collect())
}

/// Sends `who` (the host) into the nearest area of its land it has not set foot in, where the party is of the area's level:
/// by the map's way to a spot of the area's ground, from a waypoint where no walk leads there from here. The step, or None
/// when no such area is left that a way leads into (each is let be for a while, and told in the log).
pub(crate) fn order(player: &mut Player, who: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    let (Some(from), Some(land)) = (player.bridge.position(who)?, player.state.level.clone()) else { return Ok(None) };
    let all = player.travel.chart.maps.areas();
    let strength = player.bridge.level(who)?.unwrap_or(1);
    if let Some(step) = keys::under_way(player, who, name)? {
        return Ok(Some(step));
    }
    let waiting = not_yet(player, who, &land)?;
    // (A pass over one area's ground alone walks into no other: from the Gauntlet's depths the party was off by the map to the Last Light Inn, for the ground before Moonrise's towers, and
    // came straight back, 2026-12-29.)
    let due = |visits: &Visits| -> Vec<&Area> { open(&all, visits, &land, strength, &waiting).into_iter().filter(|a| super::focus::takes(name, &a.listed)).collect() };
    if due(&player.story.explore.visits).is_empty() {
        player.story.explore.visits.going = None;
        return Ok(None);
    }
    // The walk under way: on with it while it gets nearer.
    if let Some((area, spot, best, since)) = player.story.explore.visits.going.clone() {
        let towards = format!("area {area}");
        if player.story.explore.visits.stood.contains_key(&area) {
            player.story.explore.visits.going = None;
        } else {
            let left = player.travel.chart.left(&towards, from);
            if let Some(left) = left.filter(|left| *left < best - 2.0) {
                player.story.explore.visits.going = Some((area.clone(), spot, left, Instant::now()));
            } else if since.elapsed() > PATIENCE {
                log_info!(LOG, "{name}: no nearer {area} by the spot at [{:.0}, {:.0}, {:.0}]: another", spot[0], spot[1], spot[2]);
                player.story.explore.visits.skip_current();
                return Ok(Some(Step::Acted(format!("{name}: looking for another way into {area}"))));
            }
            player.travel.heading(&towards, name);
            let hopped = chart::hop(player, who, from, spot, &towards, name)?;
            if hopped == Some(false) && !player.travel.chart.finding_afresh() || player.travel.chart.short().is_some_and(|short| short > SHORT) {
                log_info!(LOG, "{name}: the map's way into {area} by [{:.0}, {:.0}, {:.0}] ends short: another", spot[0], spot[1], spot[2]);
                player.story.explore.visits.skip_current();
            }
            return Ok(Some(Step::Acted(format!("{name}: walking into {area}"))));
        }
    }
    // The ground of each area still to walk into, and the walk to each spot of it.
    if player.story.explore.visits.ground.as_ref().is_none_or(|(of, _)| *of != land) {
        let Some(map) = player.travel.chart.maps.of(&land) else { return Ok(None) };
        player.story.explore.visits.ground = Some((land.clone(), tiles(&map.grid).iter().map(|t| t.spot).collect()));
        player.story.explore.visits.tried.clear();
    }
    let wanted = due(&player.story.explore.visits);
    // (Each area's tiles of ground, and of them those not tried in vain, nor any no walk could ever come to: the Underdark's lake raft,
    // stood on only on the boat's ride, had a waypoint by it travelled to again and again, 2026-12-18.)
    let (spots, tiles_of) = {
        let visits = &player.story.explore.visits;
        let walls = player.story.explore.walls(&land);
        let fresh = |spot: &Pos| !visits.tried.iter().any(|t| flat_distance(*t, *spot) < SAME_SPOT && (t[1] - spot[1]).abs() < TILE.1) && !walls.is_some_and(|w| w.has_spot(*spot));
        let ground = visits.ground.as_ref().map(|(_, spots)| spots.as_slice()).unwrap_or_default();
        let of_each: Vec<Vec<Pos>> = wanted.iter().map(|area| ground.iter().filter(|spot| area.holds(**spot)).copied().collect()).collect();
        let spots: Vec<(usize, Pos)> = of_each.iter().enumerate().flat_map(|(i, found)| found.iter().filter(|spot| fresh(spot)).map(move |spot| (i, *spot))).collect();
        (spots, of_each.iter().map(Vec::len).collect::<Vec<usize>>())
    };
    let places: Vec<Pos> = spots.iter().map(|(_, spot)| *spot).collect();
    let Some(walks) = chart::walks_to(player, who, from, &places)? else { return Ok(Some(Step::Waited(format!("{name}: standing off the map")))) };
    let mut nearest: Vec<(f64, usize, Pos)> = spots.iter().zip(&walks).filter_map(|((i, spot), walk)| walk.map(|walk| (walk, *i, *spot))).collect();
    nearest.extend(ways_in(player, who, from, &wanted, &nearest)?);
    nearest.sort_by(|a, b| a.0.total_cmp(&b.0));
    // (A party with nothing left to grow for looks into what it stands before, and walks nowhere for it.)
    if player.story.lead.grown_up() && nearest.first().is_none_or(|(walk, ..)| *walk > AT_THE_DOOR) {
        log_info!(LOG, "{name}: {} areas are left, none within {AT_THE_DOOR:.0} m: the party is grown up, and walks to no cellar for the sake of having been in it", wanted.len());
        return Ok(None);
    }
    // (A long walk is begun from a waypoint that saves much of it: the cove a hundred and seventy metres from the beach's was set
    // out for on foot from the crypt by the sea, over four kilometres of ways.)
    if let Some(walk) = nearest.first().map(|(walk, ..)| *walk).filter(|walk| *walk > waypoint::LONG_WALK) {
        // (By its door too: Ketheric's way out to Grymforge lies elsewhere on the map than the door into it, and it was walked to over 660 m from the towers' gate, with the door 240 m from the
        // Last Light Inn's waypoint, 2026-12-29 and 2026-12-31.)
        let mouths = with_mouths(player, &wanted, &spots)?;
        if let Some(step) = by_the_map(player, who, name, &wanted, &mouths, Some(walk))? {
            return Ok(Some(step));
        }
    }
    for (walk, i, spot) in nearest.into_iter().take(SPOTS) {
        let area = wanted[i].name.clone();
        if let Some(short) = chart::short_of(player, who, from, spot)?.filter(|short| *short > SHORT) {
            log_info!(
                LOG,
                "{name}: the way to the ground of {} at [{:.0}, {:.0}, {:.0}] ends {short:.0} m short, a walk of {walk:.0} m though it was: another spot",
                called(wanted[i]),
                spot[0],
                spot[1],
                spot[2]
            );
            player.story.explore.visits.tried.push(spot);
            continue;
        }
        log_info!(LOG, "{name}: on into {} (an area of level {}; {walk:.0} m walk to its ground at [{:.0}, {:.0}, {:.0}])", called(wanted[i]), wanted[i].level, spot[0], spot[1], spot[2]);
        player.story.explore.visits.going = Some((area.clone(), spot, f64::MAX, Instant::now()));
        return Ok(Some(Step::Acted(format!("{name}: on into {area}"))));
    }
    // No walk from here: by the map to the waypoint nearest one of them, once in a while for each. (A cave's ground lies elsewhere on the map
    // than its mouth, which no waypoint is near: the Owlbear Nest, its mouth east of the Blighted Village, was no way into for hours. The waypoint
    // nearest the door that leads into it counts, too: bg3.wiki gives the mouth at X: 86 Y: 448.)
    let mouths = with_mouths(player, &wanted, &spots)?;
    if let Some(step) = by_the_map(player, who, name, &wanted, &mouths, None)? {
        return Ok(Some(step));
    }
    // (From a ledge nothing leads off, no way leads anywhere: off it first. A jump that fell short left the host on a roof of the
    // Lower City, and ten cellars were let be for forty minutes for it, 2026-12-16.)
    if let Some(step) = waypoint::escape(player, who, name)? {
        return Ok(Some(step));
    }
    // A locked hatch whose key lies about: the key first.
    if let Some(step) = keys::fetch(player, who, name, from, &wanted)? {
        return Ok(Some(step));
    }
    // Nothing leads into what is left: let be for a while, and told (each is a way to be found: a key, a lever, a boat).
    let walks = chart::walks_from(player, who, from)?;
    let walk = |at: Pos| walks.as_ref().and_then(|w| w.to(&[at]).into_iter().flatten().next()).map_or("no walk".to_string(), |walk| format!("{walk:.0} m walk"));
    let mut doors: Vec<String> = Vec::new();
    for area in &wanted {
        let spot = |at: Pos| format!("[{:.0}, {:.0}, {:.0}], {}", at[0], at[1], at[2], walk(at));
        let into = chart::doors_into(player, &|at| area.holds(at))?;
        let grounds: Vec<String> = spots.iter().filter(|(i, _)| wanted[*i].name == area.name).map(|(_, at)| spot(*at)).collect();
        let about: String = into.iter().take(1).map(|(door, _)| chart::kept_about(player, door.high)).collect();
        let into: Vec<String> = into.iter().map(|(door, state)| format!("{} ({state}; {}) to {}", door.item, spot(door.low), spot(door.high))).collect();
        doors.push(format!("{}; its ground: {}; about the way in: {about}", into.join("; "), grounds.join("; ")));
    }
    for ((area, of_it), doors) in wanted.iter().zip(&tiles_of).zip(&doors) {
        if player.story.explore.visits.told_shut.get(&area.name).is_some_and(|t| t.elapsed() < ASIDE) {
            continue;
        }
        player.story.explore.visits.told_shut.insert(area.name.clone(), Instant::now());
        log_warning!(
            LOG,
            "{name}: no way into {} (an area of level {}): {of_it} tiles of its ground on the map, none a walk or a waypoint leads to from [{:.0}, {:.0}, {:.0}]; its doors: {}",
            called(area),
            area.level,
            from[0],
            from[1],
            from[2],
            if doors.is_empty() { "none known" } else { doors }
        );
    }
    let seen = |area: &Area| chart::locked_into(player, &|at| area.holds(at)).iter().any(|(.., seen)| *seen);
    let let_be: Vec<(String, Duration)> = wanted.iter().map(|a| (a.name.clone(), if seen(a) { ASIDE_SEEN } else { ASIDE })).collect();
    player.story.explore.visits.aside.extend(let_be.into_iter().map(|(name, how_long)| (name, (Instant::now(), how_long))));
    player.story.explore.visits.going = None;
    Ok(None)
}

/// The entry of the game's table an area belongs to.
fn listed(area: &Area) -> Option<&'static Listed> {
    AREAS.iter().find(|l| l.name == area.listed)
}

/// What an area is called in the log: its name, and the places the map shows in it.
fn called(area: &Area) -> String {
    match listed(area).map(|l| l.places).filter(|p| !p.is_empty()) {
        Some(places) => format!("{} ({})", area.name, places.join(", ")),
        None => area.name.clone(),
    }
}

/// The middle of a tile of seen ground.
fn middle(key: [i32; 3]) -> Pos {
    [(f64::from(key[0]) + 0.5) * TILE.0, (f64::from(key[2]) + 0.5) * TILE.1, (f64::from(key[1]) + 0.5) * TILE.0]
}

/// The areas of `all` that hold ground the party had seen (`seen`: its tiles, by land) and are not among `stood`.
fn seen_before<'a>(all: &'a [Area], seen: &BTreeMap<String, BTreeSet<[i32; 3]>>, stood: &BTreeMap<String, (i64, u64)>) -> Vec<&'a Area> {
    all.iter().filter(|a| !stood.contains_key(&a.name) && seen.get(&a.land).is_some_and(|tiles| tiles.iter().any(|key| a.holds(middle(*key))))).collect()
}

/// The entries of the game's table lying in `lands` that the party has set foot in no area of (those the game's files
/// bound no area for are none it can stand in, and are left out).
pub(crate) fn missing(all: &[Area], stood: &BTreeMap<String, (i64, u64)>, lands: &[&str]) -> Vec<&'static Listed> {
    AREAS
        .iter()
        .filter(|l| lands.contains(&l.land))
        .filter(|l| {
            let mut bounded = all.iter().filter(|a| a.listed == l.name).peekable();
            bounded.peek().is_some() && !bounded.any(|a| stood.contains_key(&a.name))
        })
        .collect()
}

/// Up to which level the areas of `land` are open to a party of level `strength`: its own level, or the land's lowest. The story's
/// gate (`STAGES`) lets a party into a land only once all that lies before it is used up; held to the rule there, a party of level 9
/// saw 79 of the Lower City's 1796 places, all else in it being of level 10 and more, and had nothing left to come to level 10 by.
fn open_to(all: &[Area], land: &str, strength: i64) -> i64 {
    all.iter().filter(|a| a.land == land && a.level > 0).map(|a| a.level).min().unwrap_or(0).max(strength)
}

/// Whether `at` in `land` lies in an area above the party's level (as of the last look): no ground to explore, hunt, loot or
/// trade on yet (the user's rule: no area is entered below its level; the story's own steps have their gates, `STAGES`), but for
/// those a land begins with (see [`open_to`]).
pub(crate) fn beyond(player: &Player, land: &str, at: Pos) -> bool {
    let strength = player.story.explore.visits.strength;
    // (An area asks its own level, with no exception: Moonrise's prison's is 8 for every step in it, Minthara's rescue included. The user, 2026-12-20: "there is no need
    // to even make any exceptions for moonrise prison level 7 at all".)
    // (But for the Dark Urge's party, which goes in at 7: see `Lead::prison_level`.)
    strength > 0
        && player.travel.chart.maps.areas_read().is_some_and(|all| all.iter().any(|a| a.land == land && a.level_at(at) > open_to(&all, land, strength) && !let_in(player, a) && a.holds(at)))
        && !open_early(land, at, strength)
}

/// Spots at the edge of an area above the party's level that are open to it before the rest: the land, the middle, how far about it in metres, and the level asked. The gnoll pack at the edge of
/// the Risen Road (an area of level 4) are four with some 14 hit points each, and pay a party of level 3 what it lacks for the fourth level. And the clearing Lae'zel's cage hangs in (an area of
/// level 2) is come to at level 1 for her: the talk that sends her captors off waited there for the second level while the step after it, breaking the cage, did not, and they fell in a fight over
/// it, 2026-12-28.
const EARLY: [(&str, Pos, f64, i64); 2] = [("WLD_Main_A", [-3.0, 37.0, 547.0], 35.0, 3), ("WLD_Main_A", [227.0, 27.0, 361.0], 30.0, 1)];

/// Whether `at` in `land` lies in one of the spots open early to a party of level `strength` (see [`EARLY`]).
fn open_early(land: &str, at: Pos, strength: i64) -> bool {
    EARLY.iter().any(|(of, middle, wide, asks)| *of == land && strength >= *asks && flat_distance(*middle, at) <= *wide)
}

/// Whether `area` is Moonrise's prison and the party has the level it asks of it.
fn let_in(player: &Player, area: &Area) -> bool {
    area.listed == PRISON && player.story.explore.visits.strength >= player.story.lead.prison_level()
}

/// Moonrise's prison, in the game's table of areas.
const PRISON: &str = "MOO_MoonriseDungeon";

/// Whether `at` in `land` lies in an area above the party's level that it has not set foot in either: what is sought in one it
/// has been in is not waited with. (Minthara, in a prison of level 8 the party had stood in at 7, waited for level 8, the pool
/// for Minthara, and the party walked the cursed lands over meanwhile, 2026-12-15.)
fn beyond_and_new(player: &Player, land: &str, at: Pos) -> bool {
    let visits = &player.story.explore.visits;
    beyond(player, land, at)
        && player.travel.chart.maps.areas_read().is_some_and(|all| {
            let open = open_to(&all, land, visits.strength);
            all.iter().any(|a| a.land == land && a.level_at(at) > open && (!visits.stood.contains_key(&a.name) || crate::map::asks_more(a)) && a.holds(at))
        })
}

/// What the names of the areas beneath the wild country begin with: the Underdark, the kuo-toa's cove and Grymforge.
const BENEATH: &str = "UND_";

/// Whether `at` in `land` lies beneath the wild country (see [`BENEATH`]).
pub(crate) fn beneath(player: &Player, land: &str, at: Pos) -> bool {
    player.travel.chart.maps.areas_read().is_some_and(|all| all.iter().any(|a| a.land == land && a.listed.starts_with(BENEATH) && a.holds(at)))
}

/// How long a side matter found to wait for its area's level, or not to, is taken to stay so.
const WAITS_HOLDS: Duration = Duration::from_secs(20);

/// Whether the side matter `name`, which goes to `targets` or is done by standing near them, waits for the party to be of
/// the level of the area any of them lies in (in `land`): asked of the game now and then.
pub(crate) fn waits(player: &mut Player, land: &str, name: &'static str, targets: &[&str]) -> Result<bool, BridgeError> {
    if let Some((_, waits)) = player.story.explore.visits.waiting.get(name).filter(|(asked, _)| asked.elapsed() < WAITS_HOLDS) {
        return Ok(*waits);
    }
    let mut waits = false;
    for target in targets {
        if player.bridge.position(target)?.is_some_and(|at| beyond_and_new(player, land, at)) {
            waits = true;
            break;
        }
    }
    player.story.explore.visits.waiting.insert(name, (Instant::now(), waits));
    Ok(waits)
}

/// The areas of `land` not stood in that are open at level `now` and were not at level `last`.
fn newly_open<'a>(all: &'a [Area], stood: &BTreeMap<String, (i64, u64)>, land: &str, last: i64, now: i64) -> Vec<&'a Area> {
    all.iter().filter(|a| a.land == land && !camp(a) && a.level > last && a.level <= now && !stood.contains_key(&a.name)).collect()
}

/// Takes up the exploring and the hunting of `land` again where a level gained opened areas of it to the party: both are done
/// with once, at the level it came with, and what lay above that level was left unseen for good.
fn reopened(player: &mut Player, host: &str, all: &[Area], land: &str, level: i64) -> Result<(), BridgeError> {
    let now = open_to(all, land, level);
    let last = player.story.explore.visits.opened.insert(land.to_string(), now).unwrap_or(0);
    let new = newly_open(all, &player.story.explore.visits.stood, land, last, now).len();
    if now <= last || new == 0 {
        return Ok(());
    }
    let mut again = Vec::new();
    // (Not the marks of the journeys, which are done once for all and are no exploring but in name: that of the first act's lands was let go of at the eighth level, 2026-12-31.)
    for o in MAIN_LINE.iter().filter(|o| o.level == land && !o.once && matches!(o.goal, Goal::Explore | Goal::Hunt)) {
        // (But for a hunt whose own ground holds nobody alive.)
        if player.story.given_up.contains_key(o.name) && !(o.goal == Goal::Hunt && crate::play::story::hunt::empty(player, host, o.name)?) {
            player.story.given_up.remove(o.name);
            again.push(o.name);
        }
    }
    if !again.is_empty() {
        log_info!(LOG, "{new} areas of {land} are open to a party of level {level} now: taken up again: {}", again.join(", "));
        player.story.explore.tiles = None;
    }
    Ok(())
}

/// How far from where it was last looked at the host must stand to have been brought there, not to have walked, in metres.
const BROUGHT_FROM: f64 = 60.0;

/// Whether the host, now at `at`, was brought there since it was last looked at, `spot`.
fn brought(spot: Option<Pos>, at: Option<Pos>) -> bool {
    spot.zip(at).is_some_and(|(spot, at)| flat_distance(spot, at) > BROUGHT_FROM)
}

/// Looks at where the party stands (`host`, in `land`), now and then, and keeps the areas it stands in for the first time.
pub(crate) fn note(player: &mut Player, host: &str, land: &str) -> Result<(), BridgeError> {
    // (At once where a door or a hatch has just set it down elsewhere: the Elfsong's cellar was come down to four times over, and left
    // before the next look, as a place never come to.)
    // (And at once wherever a gate brought it that tells of no such move: the House of Hope's, 2026-12-22.)
    let moved = player.state.moved_at.get(guid(host)).copied();
    let at = player.bridge.position(host)?;
    let brought = brought(player.story.explore.visits.spot, at);
    if let Some(at) = at {
        super::heed(player, land, at)?;
    }
    if !brought && player.story.explore.visits.looked.is_some_and(|t| t.elapsed() < LOOK_EVERY && moved.is_none_or(|m| m < t)) {
        return Ok(());
    }
    player.story.explore.visits.looked = Some(Instant::now());
    player.story.explore.visits.spot = at;
    super::limits::look_for_ruins(player, land)?;
    let all = player.travel.chart.maps.areas();
    if all.is_empty() {
        return Ok(());
    }
    if player.story.explore.visits.stood.is_empty() {
        // (The first look ever: what the party had seen of each land tells where it has been.)
        let before: Vec<String> = seen_before(&all, &player.story.explore.seen, &player.story.explore.visits.stood).iter().map(|a| a.name.clone()).collect();
        // (Of a land that has no areas, the prologue's ship, there is nothing to tell each time it is looked at.)
        if !before.is_empty() {
            log_info!(LOG, "the ground seen so far lies in {} areas: taken as set foot in ({})", before.len(), before.join(", "));
        }
        player.story.explore.visits.stood.extend(before.into_iter().map(|name| (name, (0, 0))));
    }
    let Some(at) = at else { return Ok(()) };
    let level = player.bridge.level(host)?.unwrap_or(0);
    let strength = player.story.lead.reach(land, level);
    player.story.explore.visits.strength = strength;
    reopened(player, host, &all, land, strength)?;
    let mut new = Vec::new();
    for area in all.iter().filter(|a| a.land == land && a.holds(at)) {
        if !player.story.explore.visits.stood.contains_key(&area.name) {
            log_info!(LOG, "the party sets foot in {}: an area of level {}, the party of level {level}", called(area), area.level);
            player.story.explore.visits.stood.insert(area.name.clone(), (level, gate::now()));
            new.push(area);
        }
    }
    if !new.is_empty() {
        retake_within(player, land, &new)?;
    }
    if player.story.explore.visits.told.is_none_or(|t| t.elapsed() > TELL_EVERY) {
        player.story.explore.visits.told = Some(Instant::now());
        let lands: Vec<&str> = AREAS.iter().map(|l| l.land).collect();
        let left = missing(&all, &player.story.explore.visits.stood, &lands);
        let names: Vec<String> = left.iter().map(|l| format!("{} (level {}, {})", l.name, l.level, l.land)).collect();
        log_info!(LOG, "areas: {} of the game's {} set foot in; not yet: {}", AREAS.len() - left.len(), AREAS.len(), if names.is_empty() { "none".to_string() } else { names.join(", ") });
    }
    Ok(())
}

/// Takes up again what was given up on `land` whose target stands in one of `areas`, set foot in for the first time just now: it was given
/// up while no way led there, and nothing else brings it back (the myconids' sentinel, Blurg, the outpost's moonstone and the Underdark's
/// waypoints, left one after another for want of the way down under the goblins' temple, 2026-12-18). What is marked as come to nothing too: with its ground never stood in it came to nothing for want of a way.
/// (Eleven of the Underdark's steps, each journeyed for to a waypoint near it with the way down barred, were left out of it for good, 2026-12-30.)
fn retake_within(player: &mut Player, land: &str, areas: &[&Area]) -> Result<(), BridgeError> {
    let left: Vec<(&'static str, &'static str)> =
        MAIN_LINE.iter().filter(|o| o.level == land && player.story.given_up.contains_key(o.name)).filter_map(|o| Some((o.name, crate::play::story::target(&o.goal)?))).collect();
    let mut again = Vec::new();
    for (name, what) in left {
        if player.bridge.position(what)?.is_some_and(|at| areas.iter().any(|a| a.holds(at))) {
            player.story.given_up.remove(name);
            player.story.fruitless.remove(name);
            again.push(name);
        }
    }
    if !again.is_empty() {
        log_info!(LOG, "what stands in ground set foot in for the first time is taken up again: {}", again.join(", "));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::zones::Zone;

    /// An area for a test: a square of `half` metres about (`x`, `z`), twenty metres high from the ground up.
    fn area(land: &str, name: &str, listed: &str, level: i64, (x, z, half): (f64, f64, f64)) -> Area {
        let ground = vec![[x - half, z - half], [x + half, z - half], [x + half, z + half], [x - half, z + half]];
        Area { land: land.into(), name: name.into(), listed: listed.into(), level, zone: Zone { ground, low: 0.0, high: 20.0, berth: 0.0 } }
    }

    #[test]
    fn a_gate_brings_and_a_walk_does_not() {
        assert!(brought(Some([6.0, 30.0, -70.0]), Some([-7010.0, 5.0, 300.0])));
        assert!(!brought(Some([6.0, 30.0, -70.0]), Some([14.0, 30.0, -62.0])) && !brought(None, Some([0.0; 3])));
    }

    #[test]
    fn what_an_area_waits_for_is_in_the_line() {
        for (start, name) in AFTER {
            let o = MAIN_LINE.iter().find(|o| o.name == name).unwrap_or_else(|| panic!("{name}: in the line"));
            let lands: Vec<&str> = AREAS.iter().filter(|l| l.name.starts_with(start)).map(|l| l.land).collect();
            assert!(lands.iter().all(|land| *land == o.level), "{start}: of the land of {name}");
        }
    }

    #[test]
    fn the_table_is_the_game_s_ninety_nine_areas() {
        let mut names: Vec<&str> = AREAS.iter().map(|l| l.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 99, "each once");
        let mut uuids: Vec<&str> = AREAS.iter().map(|l| l.uuid).collect();
        uuids.sort_unstable();
        uuids.dedup();
        assert_eq!(uuids.len(), 99);
        for l in &AREAS {
            assert!((1..=12).contains(&l.level) && l.uuid.len() == 36, "{}", l.name);
            assert!(l.parent.is_empty() || AREAS.iter().any(|p| p.name == l.parent), "{}: a part of an area listed", l.name);
        }
        // (The user's table: the crash site of level 1, the Underdark of 4, Grymforge of 5, the Lower City of 10, the brain of 12.)
        let level = |name: &str| AREAS.iter().find(|l| l.name == name).map(|l| l.level);
        assert_eq!((level("CRA_CrashSite"), level("UND_Underdark"), level("UND_KethericCity"), level("CTY_LowerCity"), level("END_BrainBattle")), (Some(1), Some(4), Some(5), Some(10), Some(12)));
    }

    #[test]
    fn the_table_is_what_the_game_s_files_hold() {
        // (Only where the game is installed: its own table, and the triggers that bound the areas.)
        let dir = crate::host::launch::default_game_dir();
        let found = crate::map::areas(&dir);
        if found.is_empty() {
            return;
        }
        for area in &found {
            let entry = listed(area).unwrap_or_else(|| panic!("{}: its entry {} is in the table", area.name, area.listed));
            assert_eq!(entry.level, area.level, "{}", area.name);
        }
        let unbounded: Vec<&str> = AREAS.iter().filter(|l| !found.iter().any(|a| a.listed == l.name)).map(|l| l.name).collect();
        println!("{} areas bounded in the game's files; entries with none: {unbounded:?}", found.len());
        for l in AREAS.iter().filter(|l| !unbounded.contains(&l.name)) {
            assert!(found.iter().any(|a| a.listed == l.name && a.land == l.land), "{}: bounded in {}", l.name, l.land);
        }
    }

    #[test]
    fn an_area_is_missing_until_the_party_stood_in_one_of_its_parts() {
        let all = [
            area("BGO_Main_A", "WYR_WyrmsCrossing", "WYR_WyrmsCrossing", 9, (0.0, 0.0, 100.0)),
            area("BGO_Main_A", "WYR_Farm", "WYR_WyrmsCrossing", 9, (500.0, 0.0, 50.0)),
            area("CTY_Main_A", "CTY_Sewers", "CTY_Sewers", 11, (0.0, 800.0, 100.0)),
        ];
        let mut stood = BTreeMap::new();
        let names = |stood: &BTreeMap<String, (i64, u64)>, lands: &[&str]| missing(&all, stood, lands).iter().map(|l| l.name).collect::<Vec<_>>();
        assert_eq!(names(&stood, &["BGO_Main_A", "CTY_Main_A"]), ["WYR_WyrmsCrossing", "CTY_Sewers"], "what the files bound, and no more");
        stood.insert("WYR_Farm".to_string(), (9, 0));
        assert_eq!(names(&stood, &["BGO_Main_A", "CTY_Main_A"]), ["CTY_Sewers"], "the farm is of Wyrm's Crossing");
        assert_eq!(names(&stood, &["BGO_Main_A"]), Vec::<&str>::new());
    }

    #[test]
    fn the_ground_seen_tells_where_the_party_has_been() {
        let all = [area("WLD_Main_A", "FOR_Forest", "FOR_Forest", 3, (10.0, 10.0, 30.0)), area("WLD_Main_A", "UND_Underdark", "UND_Underdark", 4, (500.0, 500.0, 30.0))];
        // (A tile's key: twenty metres east and north, six up.)
        let seen: BTreeMap<String, BTreeSet<[i32; 3]>> = [("WLD_Main_A".to_string(), [[0, 0, 1], [99554, 99622, 0]].into())].into();
        let before: Vec<&str> = seen_before(&all, &seen, &BTreeMap::new()).iter().map(|a| a.name.as_str()).collect();
        assert_eq!(before, ["FOR_Forest"]);
        assert_eq!(middle([0, 0, 1]), [10.0, 9.0, 10.0]);
    }

    #[test]
    fn a_save_loaded_takes_back_the_areas_stood_in_since() {
        let mut visits = Visits::default();
        visits.stood.insert("FOR_Forest".to_string(), (3, 100));
        visits.stood.insert("UND_Underdark".to_string(), (7, 300));
        visits.rewind(0);
        assert_eq!(visits.stood.len(), 2, "a save of no known time takes nothing back");
        visits.rewind(200);
        assert_eq!(visits.stood.keys().collect::<Vec<_>>(), ["FOR_Forest"]);
    }

    #[test]
    fn the_gnolls_at_the_road_s_edge_are_open_a_level_early() {
        assert!(open_early("WLD_Main_A", [-2.0, 37.0, 549.0], 3) && !open_early("WLD_Main_A", [-2.0, 37.0, 549.0], 2));
        assert!(!open_early("WLD_Main_A", [34.0, 45.0, 597.0], 3), "the flind's own band waits for level 4");
        assert!(open_early("WLD_Main_A", [227.25, 26.8, 360.75], 1), "Lae'zel's captors are talked to before her cage is broken");
    }

    #[test]
    fn a_land_s_first_areas_are_open_to_whoever_the_story_let_in() {
        let all =
            [area("CTY", "CTY_LowerCity", "CTY_LowerCity", 10, (0.0, 0.0, 10.0)), area("CTY", "CTY_Sewers", "CTY_Sewers", 11, (100.0, 0.0, 10.0)), area("BGO", "BGO_X", "BGO_X", 8, (0.0, 0.0, 10.0))];
        assert_eq!((open_to(&all, "CTY", 9), open_to(&all, "CTY", 11), open_to(&all, "BGO", 9), open_to(&all, "END", 9)), (10, 11, 9, 9));
        let names = |found: Vec<&Area>| found.iter().map(|a| a.name.clone()).collect::<Vec<String>>();
        assert_eq!(names(open(&all, &Visits::default(), "CTY", 9, &[])), ["CTY_LowerCity"], "the land's first level, no higher");
        let mut stood = BTreeMap::new();
        assert_eq!(names(newly_open(&all, &stood, "CTY", 0, 10)), ["CTY_LowerCity"]);
        assert_eq!(names(newly_open(&all, &stood, "CTY", 10, 11)), ["CTY_Sewers"], "what a level gained opens");
        stood.insert("CTY_Sewers".to_string(), (9, 1));
        assert!(newly_open(&all, &stood, "CTY", 10, 11).is_empty(), "nothing new in what was stood in");
    }

    #[test]
    fn the_campsites_are_no_walk() {
        let is = |name: &str| camp(&area("WLD_Main_A", name, name, 1, (0.0, 0.0, 10.0)));
        assert!(is("CAMP") && is("CAMP_Underdark") && is("SHA_Camp") && is("CMP_CTY_Elfsong") && is("CMP_Slums"));
        assert!(!is("GOB_GoblinCamp") && !is("FOR_Forest"));
    }
}
