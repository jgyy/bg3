//! Digging: the mounds of dirt a land has chests and stashes buried under, each walked up to and dug open with a shovel, as a player
//! digs who clicks on one.
//!
//! The game's own rules (its story's `__GLO_Shovel`): a mound is used, and where whoever uses it has a shovel among the party's
//! things it digs there (`Target_Dig`: six seconds), and what lay under the mound comes on the stage beside it. A mound is hidden
//! until somebody of the party who walks by notices it (the roll is the game's, made for each of the party as it comes near): one
//! not noticed is no thing to click on, and is left. So the party needs a shovel first: the nearest one lying about that is nobody's
//! is fetched by the host, who carries it from then on (the pack never sends it to the camp nor sells it). The chest dug up is the
//! looting's from there: emptied, its lock picked or broken, its trap made safe, like any other.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::super::tinker::standing;
use super::super::{areas, closed_off, within, CLEAR, LOG};
use super::mounds::MOUNDS;
use crate::bridge::osi::{flat_distance, guid, Pos};
use crate::bridge::BridgeError;
use crate::play::story::{chart, loot, travel};
use crate::play::{Player, Step};
use crate::{log_debug, log_info};

/// The game's tag of whatever digs.
const SHOVEL: &str = "SHOVEL_e2db698a-0705-43f4-9674-06fff1fd1e67";
/// What a thing to dig with has in its name.
const SHOVEL_NAME: &str = "shovel";
/// How long what the game said of the party's holding a shovel is taken to hold.
const SHOVEL_AGE: Duration = Duration::from_secs(10);
/// How long the walk to a shovel, or to a mound, may take before it is left.
const WALK_TIME: Duration = Duration::from_secs(120);
/// How long, with no shovel near enough to fetch, the level's shovels are left before they are looked over again.
const NO_SHOVEL: Duration = Duration::from_secs(20);
/// How far off a shovel is fetched from, in metres: as the party explores, and once the level's ground is seen. (Never from across
/// a land: the first day the host set out for one 921 m off, then one 1,038 m off, to and fro over the bog's deep water, 2026-12-18.)
const SHOVEL_NEAR: (f64, f64) = (40.0, 120.0);
/// How much longer than the straight line the map's way to a shovel or a mound may be, and how far off a mound is walked back to
/// once the level's ground is seen, in metres.
const ROUND: f64 = 1.6;
/// How far off a mound is walked back to once the level's ground is seen, in metres.
const MOUND_FAR: f64 = 150.0;
/// How far short of a shovel or a mound the map's way may end for it to be walked to at all, in metres.
const SHORT: f64 = 6.0;
/// How near a mound is, as the party explores, to be dug at once, in metres (the rest wait until the ground is seen).
pub(in super::super) const MOUND_NEAR: f64 = 45.0;
/// How long the party stands by a mound it has not noticed for its eyes to find it.
const LOOK: Duration = Duration::from_millis(2500);
/// How long a dig is given at the game's normal clock, and at the least, before the mound is dug at again.
const DIG_TIME: (Duration, Duration) = (Duration::from_secs(14), Duration::from_secs(5));
/// How many times a mound is dug at before it is left.
const DIGS: u32 = 2;
/// How many steps in a row the travel finds no way on toward a mound before it is left.
const NO_WAY: u32 = 4;

/// A mound, what lies under it, and where it is.
type Mound = (String, String, Pos);

/// The mound walked to.
#[derive(Debug, Clone)]
struct Going {
    /// the mound
    mound: String,
    /// since when it is walked to
    since: Instant,
    /// since when the party stands by it
    stood: Option<Instant>,
    /// how many times it was dug at, and when last
    dug: Option<(u32, Instant)>,
}

/// What digging remembers.
#[derive(Debug, Clone, Default)]
pub(crate) struct Digs {
    /// the level's mounds with something under them still, looked for once for each level; the level first
    mounds: Option<(String, Vec<Mound>)>,
    /// the mounds done with: dug open, not noticed by the party, or with no walk to them
    done: BTreeSet<String>,
    /// those a long way round leads to from where the party stood, and when that was found: not gone to for a while as the party explores
    later: BTreeMap<String, Instant>,
    /// the mound walked to now
    going: Option<Going>,
    /// whether the party holds a shovel, and when that was asked
    shovel: Option<(bool, Instant)>,
    /// the shovel walked to, and since when
    fetching: Option<(String, Instant)>,
    /// the shovels no walk led to
    shovels_left: BTreeSet<String>,
    /// since when no shovel is to be had on the level
    none: Option<Instant>,
    /// the mounds the party has noticed (the game shows them), with something under them still, and when that was asked
    noticed: Option<(Instant, BTreeSet<String>)>,
}

impl Digs {
    /// Is done with the mound walked to or dug at now, if there is one: whether there was.
    pub(super) fn leave(&mut self) -> bool {
        self.going.take().is_some_and(|going| self.done.insert(going.mound))
    }

    /// Forgets which mounds were noticed as last asked.
    pub(super) fn look_anew(&mut self) {
        self.noticed = None;
    }

    /// Whether a shovel is being walked to.
    pub(super) fn is_fetching(&self) -> bool {
        self.fetching.as_ref().is_some_and(|(_, since)| since.elapsed() < WALK_TIME)
    }

    /// Whether the mound `what` is done with.
    pub(super) fn is_done(&self, what: &str) -> bool {
        self.done.iter().any(|id| guid(id) == guid(what))
    }
}

/// How long what the game said of the mounds noticed is taken to hold.
const NOTICED_AGE: Duration = Duration::from_secs(20);

/// Which of `mounds` (not done with) the party has noticed: the game shows them, and a player sees them on the ground.
fn noticed(player: &mut Player, mounds: &[Mound]) -> Result<BTreeSet<String>, BridgeError> {
    if let Some((_, known)) = player.story.explore.treasure.digs.noticed.as_ref().filter(|(asked, _)| asked.elapsed() < NOTICED_AGE) {
        return Ok(known.clone());
    }
    let done = &player.story.explore.treasure.digs.done;
    let left: Vec<&Mound> = mounds.iter().filter(|(id, ..)| !done.contains(id)).collect();
    let asks: Vec<Value> = left.iter().map(|(id, ..)| json!({ "query": "IsInvisible", "args": [id, null] })).collect();
    let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)? };
    let seen: BTreeSet<String> = left.iter().enumerate().filter(|(i, _)| answer(&answers, *i).and_then(|a| a.get(1)).and_then(Value::as_i64) == Some(0)).map(|(_, (id, ..))| id.clone()).collect();
    player.story.explore.treasure.digs.noticed = Some((Instant::now(), seen.clone()));
    Ok(seen)
}

/// One of a batch's answers, where the game gave one.
fn answer(answers: &[Value], k: usize) -> Option<&Vec<Value>> {
    answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.get("args")).and_then(Value::as_array)
}

/// Which of the game's mounds lie in a level of these objects' GUIDs: each with what is buried under it.
fn of_level<'a>(guids: impl Iterator<Item = &'a str>) -> Vec<(&'static str, &'static str)> {
    let here: BTreeSet<&str> = guids.collect();
    MOUNDS.iter().filter(|(mound, _)| here.contains(guid(mound)) && !a_grave(mound)).copied().collect()
}

/// What the names of the graves in the Lower City's cemetery hold: the priestess of Kelemvor counts it a crime to dig there. (Three of them were dug at before her eyes, 2026-12-28.)
const GRAVES: [&str; 2] = ["_LOW_GraveMound", "_LOW_Kurwin"];

/// Whether `mound` is a grave somebody watches over.
fn a_grave(mound: &str) -> bool {
    GRAVES.iter().any(|name| mound.contains(name))
}

/// Which of `mounds` have something under them still (what is buried is off the stage until it is dug up), with where each lies.
fn undug(player: &Player, mounds: &[(&str, &str)]) -> Result<Vec<Mound>, BridgeError> {
    let asks: Vec<Value> =
        mounds.iter().flat_map(|(mound, under)| [json!({ "query": "GetPosition", "args": [mound, null, null, null] }), json!({ "query": "IsOnStage", "args": [under, null] })]).collect();
    let answers = player.bridge.batch(&asks)?;
    let mut found = Vec::new();
    for (i, (mound, under)) in mounds.iter().enumerate() {
        let at = answer(&answers, 2 * i).and_then(|a| Some([a.get(1)?.as_f64()?, a.get(2)?.as_f64()?, a.get(3)?.as_f64()?]));
        let buried = answer(&answers, 2 * i + 1).and_then(|a| a.get(1)).and_then(Value::as_i64) == Some(0);
        if let (Some(at), true) = (at, buried) {
            found.push((mound.to_string(), under.to_string(), at));
        }
    }
    Ok(found)
}

/// Whether the party holds a shovel (asked of the game now and then: the story counts those in the packs of all of the party, as
/// it does when a mound is clicked on).
fn holds_shovel(player: &mut Player, who: &str) -> Result<bool, BridgeError> {
    if let Some((held, _)) = player.story.explore.treasure.digs.shovel.filter(|(_, asked)| asked.elapsed() < SHOVEL_AGE) {
        return Ok(held);
    }
    let held = player.bridge.query("TaggedItemsGetCountInMagicPockets", &[json!(SHOVEL), json!(who), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)).unwrap_or(0) > 0;
    player.story.explore.treasure.digs.shovel = Some((held, Instant::now()));
    Ok(held)
}

/// Has the host fetch the nearest shovel of the level that lies about within `within` metres and is nobody's: the step, or None where
/// none is to be had so near (the level is looked over again a little later: the party walks on, and comes by one).
fn fetch_shovel(player: &mut Player, who: &str, level: &str, from: Pos, name: &str, within: f64) -> Result<Option<Step>, BridgeError> {
    if player.story.explore.treasure.digs.none.is_some_and(|since| since.elapsed() < NO_SHOVEL) {
        return Ok(None);
    }
    if let Some((id, since)) = player.story.explore.treasure.digs.fetching.clone() {
        if since.elapsed() > WALK_TIME {
            log_info!(LOG, "{name}: no getting to the shovel {id} in {} s: left", WALK_TIME.as_secs());
            player.story.explore.treasure.digs.shovels_left.insert(id);
            player.story.explore.treasure.digs.fetching = None;
        }
    }
    let Some(map) = player.travel.chart.maps.of(level) else { return Ok(None) };
    let left = player.story.explore.treasure.digs.shovels_left.clone();
    // (Not the story's own, which somebody misses.)
    let ids: Vec<String> = map.objects.iter().filter(|o| o.name.to_lowercase().contains(SHOVEL_NAME) && !o.name.starts_with("S_")).map(|o| o.id()).filter(|id| !left.contains(id)).collect();
    let dangers = keeps_off(player, who, from)?;
    let closed = closed_off(player, level);
    let lying: Vec<(String, Pos)> = standing(player, &ids, false)?.into_iter().filter(|(_, at)| safe(player, level, &dangers, &closed, *at)).collect();
    let busy = player.story.explore.treasure.digs.fetching.as_ref().map(|(id, _)| id.clone());
    let near = lying.iter().filter(|(_, at)| flat_distance(*at, from) <= within && (at[1] - from[1]).abs() <= FLOOR);
    let next = lying.iter().find(|(id, _)| busy.as_ref() == Some(id)).or_else(|| near.min_by(|a, b| flat_distance(a.1, from).total_cmp(&flat_distance(b.1, from))));
    let Some((id, at)) = next.cloned() else {
        player.story.explore.treasure.digs.none = Some(Instant::now());
        return Ok(None);
    };
    if busy.as_ref() != Some(&id) {
        if !short_walk(player, who, from, at)? {
            player.story.explore.treasure.digs.shovels_left.insert(id);
            return Ok(Some(Step::Acted(format!("{name}: left a shovel no short walk leads to"))));
        }
        log_info!(LOG, "{name}: the party has no shovel to dig with: {id} lies {:.0} m off, and is taken along", flat_distance(at, from));
        player.story.explore.treasure.digs.fetching = Some((id.clone(), Instant::now()));
    }
    if !travel::walk_up(player, who, &id, 2.0, 3.0, name)? {
        if player.travel.no_way >= NO_WAY || travel::in_vain(player, who, &id) {
            log_info!(LOG, "{name}: no walk leads nearer the shovel {id}: left");
            player.story.explore.treasure.digs.shovels_left.insert(id);
            player.story.explore.treasure.digs.fetching = None;
        }
        return Ok(Some(Step::Acted(format!("{name}: walking up to a shovel"))));
    }
    log_info!(LOG, "{name}: {who} takes the shovel {id}: the land's mounds are dug with it");
    player.bridge.call("Pickup", &[json!(who), json!(id), json!("bg3bot_take"), json!(1)])?;
    player.story.explore.treasure.digs.shovels_left.insert(id);
    player.story.explore.treasure.digs.fetching = None;
    // (It is held a moment after it is reached for: asked at once, the game knew of none, and the party set out for the next shovel, 98 m off, 2026-12-30.)
    player.story.explore.treasure.digs.shovel = Some((true, Instant::now()));
    Ok(Some(Step::Acted(format!("{name}: took a shovel"))))
}

/// How far above or below the host a shovel or a mound may lie to be gone to as one near, in metres (a cellar under the party's feet is not near).
const FLOOR: f64 = 6.0;

/// Whether the map's way from `from` to `to` is a short one: it ends by the spot, and is little longer than the straight line (no way
/// round a river, no climb to another floor and back).
fn short_walk(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<bool, BridgeError> {
    Ok(chart::way_there(player, who, from, to)?.is_some_and(|(short, length)| short <= SHORT && length <= ROUND * flat_distance(from, to) + SHORT))
}

/// How many times [`WALK_TIME`] the walk to a mound the party has noticed may take (it may lie across the land).
const FAR_WALK: u32 = 5;

/// How long what lay under a mound takes to come up once it is dug open.
const OPENS: Duration = Duration::from_secs(2);
/// How long a mound a long way round leads to is let be as the party explores.
const LATER: Duration = Duration::from_secs(5 * 60);

/// Whether the map's way from `from` ends by `to`, however long it is.
fn reaches(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<bool, BridgeError> {
    Ok(chart::way_there(player, who, from, to)?.is_some_and(|(short, _)| short <= SHORT))
}

/// Where the party keeps clear of, from `from`: what is too strong for it yet.
fn keeps_off(player: &mut Player, who: &str, from: Pos) -> Result<Vec<Pos>, BridgeError> {
    let mut dangers = travel::dangers(player, from)?;
    dangers.extend(crate::play::story::hunt::beyond(player, who, from)?);
    Ok(dangers)
}

/// Whether `at` is ground the party goes to now: clear of what is too strong for it, not closed off, and of no area above its level.
fn safe(player: &Player, level: &str, dangers: &[Pos], closed: &[[f64; 6]], at: Pos) -> bool {
    !dangers.iter().any(|d| flat_distance(*d, at) < CLEAR) && !within(closed, at) && !areas::beyond(player, level, at)
}

/// Digs the level's mounds open, one after another: those within `near` metres as the party explores, all that are left once its
/// ground is seen (None). The step, or None where there is nothing to dig, or nothing to dig with.
pub(in super::super) fn dig(player: &mut Player, who: &str, level: &str, from: Pos, name: &str, near: Option<f64>) -> Result<Option<Step>, BridgeError> {
    if player.story.explore.treasure.digs.mounds.as_ref().is_none_or(|(of, _)| of != level) {
        let Some(map) = player.travel.chart.maps.of(level) else { return Ok(None) };
        let here = of_level(map.objects.iter().map(|o| o.guid.as_str()));
        let found = undug(player, &here)?;
        log_info!(LOG, "{name}: {} mounds of {level} have something buried under them still (of {} the land has)", found.len(), here.len());
        let digs = &mut player.story.explore.treasure.digs;
        (digs.mounds, digs.going, digs.fetching, digs.none) = (Some((level.to_string(), found)), None, None, None);
    }
    let Some((_, all)) = player.story.explore.treasure.digs.mounds.clone() else { return Ok(None) };
    // (A land with nothing left to dig up asks for no shovel; one that has is dug as the party comes by, shovel in hand: the shovel
    // is taken along from wherever the party passes one, mound or no mound near.)
    if all.iter().all(|(id, ..)| player.story.explore.treasure.digs.done.contains(id)) {
        return Ok(None);
    }
    // (A mound the party has noticed is treasure found, and owed: dug as the party explores within [`MOUND_FAR`], and wherever it lies
    // once the land is explored. Six noticed in the first act lay undug all day, the party never near enough to them as it explored,
    // and its exploring of the land never done, 2026-12-18.)
    let noticed = noticed(player, &all)?;
    if !holds_shovel(player, who)? {
        let within = if near.is_some() && noticed.is_empty() { SHOVEL_NEAR.0 } else { SHOVEL_NEAR.1 };
        return fetch_shovel(player, who, level, from, name, within);
    }
    let reach = |id: &String| match near {
        Some(n) if noticed.contains(id) => n.max(MOUND_FAR),
        Some(n) => n,
        None if noticed.contains(id) => f64::MAX,
        None => MOUND_FAR,
    };
    if let Some(going) =
        player.story.explore.treasure.digs.going.clone().filter(|going| going.since.elapsed() > WALK_TIME * if noticed.contains(&going.mound) { FAR_WALK } else { 1 } && going.dug.is_none())
    {
        log_info!(LOG, "{name}: no getting to the mound {} in {} s: left", going.mound, WALK_TIME.as_secs());
        player.story.explore.treasure.digs.done.insert(going.mound);
        player.story.explore.treasure.digs.going = None;
    }
    let done = player.story.explore.treasure.digs.done.clone();
    let dangers = keeps_off(player, who, from)?;
    let closed = closed_off(player, level);
    let busy = player.story.explore.treasure.digs.going.as_ref().map(|going| going.mound.clone());
    // (The one walked to stays the one, to its end or its time.)
    let next = all.iter().find(|(id, ..)| busy.as_ref() == Some(id) && !done.contains(id)).or_else(|| {
        all.iter()
            .filter(|(id, _, at)| {
                let floor = noticed.contains(id) || (at[1] - from[1]).abs() <= FLOOR;
                let later = near.is_some() && player.story.explore.treasure.digs.later.get(id).is_some_and(|since| since.elapsed() < LATER);
                !done.contains(id) && !later && flat_distance(*at, from) <= reach(id) && floor && safe(player, level, &dangers, &closed, *at)
            })
            .min_by(|a, b| flat_distance(a.2, from).total_cmp(&flat_distance(b.2, from)))
    });
    let Some((id, under, at)) = next.cloned() else { return Ok(None) };
    let leave = |player: &mut Player, id: String| {
        player.story.explore.treasure.digs.done.insert(id);
        player.story.explore.treasure.digs.going = None;
    };
    let far = noticed.contains(&id) && flat_distance(at, from) > MOUND_NEAR;
    if busy.as_ref() != Some(&id) {
        if crate::play::story::loot::lock::owned(player, &id)? {
            log_info!(LOG, "{name}: the mound {id} belongs to somebody: let be");
            leave(player, id);
            return Ok(Some(Step::Acted(format!("{name}: left a mound of somebody's"))));
        }
        // (One noticed is gone to by a long way only once the land is seen: the cellar of the apothecary lay "96 m off" the Toll House's, and the way between
        // them is 376 m by two hatches. The party climbed out for it with six crates of the Toll House's left about it, gave the mound up on the road, and
        // went down again for the crates, 2026-12-23.)
        if far && near.is_some() && !short_walk(player, who, from, at)? {
            log_debug!(LOG, "{name}: the mound {id} is a long way round from here: later");
            player.story.explore.treasure.digs.later.insert(id, Instant::now());
            return Ok(None);
        }
        if !(if far { reaches(player, who, from, at)? } else { short_walk(player, who, from, at)? }) {
            log_info!(LOG, "{name}: no short walk leads to the mound {id}: left");
            leave(player, id);
            return Ok(Some(Step::Acted(format!("{name}: left a mound no walk leads to"))));
        }
        log_info!(LOG, "{name}: on to the mound {id} ({:.0} m off), to dig up what lies under it", flat_distance(at, from));
        player.story.explore.treasure.digs.going = Some(Going { mound: id.clone(), since: Instant::now(), stood: None, dug: None });
    }
    // (Dug up: what lay under it stands beside it, and is the looting's from here.)
    if player.bridge.is("IsOnStage", &under)? {
        let locked = player.bridge.is("IsLocked", &under)?;
        let lies = player.bridge.position(&under)?.unwrap_or(at);
        log_info!(LOG, "{name}: dug up at {id}: {under}{}", if locked { ", locked" } else { "" });
        player.story.loot.unearthed(&under, lies, locked);
        loot::about::go_after(player, who, loot::about::Had::Cache, &under, lies)?;
        leave(player, id);
        return Ok(Some(Step::Acted(format!("{name}: dug something up"))));
    }
    let digging = player.story.explore.treasure.digs.going.as_ref().and_then(|going| going.dug);
    // (Open, and nothing stands beside it: what lay there is not shown. It was dug at for the rest of a quarter of a minute, 2026-12-28.)
    if digging.is_some_and(|(_, when)| when.elapsed() > OPENS) && player.bridge.is("IsDestroyed", &id)? {
        log_info!(LOG, "{name}: the mound {id} is dug open, and nothing came up: left");
        leave(player, id);
        return Ok(Some(Step::Acted(format!("{name}: left a mound that gives nothing"))));
    }
    let dig_time = DIG_TIME.0.div_f64(player.speed.max(1.0)).max(DIG_TIME.1);
    if digging.is_some_and(|(_, when)| when.elapsed() < dig_time) {
        // (Digging is no standing about.)
        player.story.stood = None;
        return Ok(Some(Step::Waited(format!("{name}: digging"))));
    }
    if !travel::walk_up(player, who, &id, 1.5, 3.0, name)? {
        if player.travel.no_way >= NO_WAY || travel::in_vain(player, who, &id) {
            log_info!(LOG, "{name}: no walk leads nearer the mound {id}: left");
            leave(player, id);
            player.story.explore.extra_failed(name);
            return Ok(Some(Step::Acted(format!("{name}: left a mound no walk leads to"))));
        }
        return Ok(Some(Step::Acted(format!("{name}: walking up to a mound"))));
    }
    player.story.explore.cut_off.0 = 0;
    // (Not noticed by any of the party: nothing to click on. The game rolls for each as it comes near, and the party stands by it.)
    if player.bridge.is("IsInvisible", &id)? {
        let stood = player.story.explore.treasure.digs.going.as_mut().map(|going| *going.stood.get_or_insert_with(Instant::now));
        if stood.is_some_and(|since| since.elapsed() < LOOK) {
            return Ok(Some(Step::Waited(format!("{name}: looking the ground over"))));
        }
        log_info!(LOG, "{name}: nobody of the party notices what is buried at {id}: left");
        leave(player, id);
        return Ok(Some(Step::Acted(format!("{name}: left a mound nobody notices"))));
    }
    let times = digging.map_or(0, |(times, _)| times);
    if times >= DIGS {
        log_info!(LOG, "{name}: {times} digs at {id} brought nothing up: left");
        leave(player, id);
        return Ok(Some(Step::Acted(format!("{name}: left a mound that gives nothing"))));
    }
    log_info!(LOG, "{name}: {who} digs at the mound {id} (dig {})", times + 1);
    player.story.stood = None;
    player.bridge.use_item(who, &id, "bg3bot_dig")?;
    if let Some(going) = player.story.explore.treasure.digs.going.as_mut() {
        going.dug = Some((times + 1, Instant::now()));
    }
    Ok(Some(Step::Acted(format!("{name}: digging"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mounds_of_a_level_are_those_of_the_table_among_its_objects() {
        let objects = ["433eeb06-e62d-46dc-a104-a7531614dc78", "00000000-0000-0000-0000-000000000000", "931733b9-4802-4dce-8a89-94a1ea08d592"];
        let found = of_level(objects.into_iter());
        assert_eq!(found.len(), 2);
        assert!(found.iter().any(|(mound, under)| mound.starts_with("S_PLA_BuriedMound_03") && under.starts_with("S_PLA_BuriedChest_03")));
        assert!(of_level(std::iter::empty()).is_empty());
        // (The graves of the cemetery are none of the party's.)
        assert!(of_level(["6b4791ae-ad25-4531-9a3c-9b062db9a884", "e804773e-78fb-49bc-ab34-14c2fd976986"].into_iter()).is_empty());
    }

    #[test]
    fn a_mound_that_holds_the_party_is_left_for_good() {
        let mut digs = Digs::default();
        assert!(!digs.leave());
        digs.going = Some(Going { mound: "grave".into(), since: Instant::now(), stood: None, dug: None });
        assert!(digs.leave() && digs.done.contains("grave") && !digs.leave());
    }

    #[test]
    fn every_mound_of_the_table_has_something_under_it_and_is_listed_once() {
        let mounds: BTreeSet<&str> = MOUNDS.iter().map(|(mound, _)| *mound).collect();
        assert_eq!(mounds.len(), MOUNDS.len());
        assert!(MOUNDS.iter().all(|(mound, under)| guid(mound).len() == 36 && guid(under).len() == 36 && mound != under));
    }
}
