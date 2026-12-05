//! Looting: after a fight won, the host walks up to each fallen enemy and takes what it carried.
//!
//! What the fallen carry is what the party lives on: the gold Withers asks to raise a dead companion, healing
//! potions, the odd better weapon. A player walks to a body, opens it and takes all; the bot walks the host to the
//! body the same way and takes all with the story's own call for it (`MoveAllLootableItemsTo`, as the story empties a
//! body into a pack). Bodies far off, or that no walk leads to, are left.
//!
//! And foraging: the chests, crates, barrels and packs a level is furnished with hold what a party lives on between
//! fights (gold, food for the camp, potions). Those nobody owns, that stand unlocked with something in them, are
//! walked up to and emptied the same way: the ones near the host's way as it goes, and all within a long walk when
//! a hunt is what it is at (a party with nothing to eat rests by halves, and loses the fights after).

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::travel;
use super::walkthrough::{Goal, Objective};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.loot");

/// How far from the host a body may lie to be looted.
const NEAR: f64 = 45.0;
/// How close the host stands to a body to take what it carried.
const REACH: f64 = 3.0;
/// How long the host may walk towards one body before it is left.
const PATIENCE: Duration = Duration::from_secs(25);
/// How long after a fight its bodies are still worth the walk.
const FRESH: Duration = Duration::from_secs(180);

/// What a level's containers have in their names.
const CACHES: [&str; 6] = ["CONT_", "Chest", "Crate", "Barrel", "Backpack", "Sack"];
/// What containers better left alone have in their names: bait (an ambush's chest, a mimic), and the barrels of
/// drink, oil, water and powder (what they hold is the barrel).
const NOT_CACHES: [&str; 7] = ["Ambush", "Mimic", "Trap", "Barrel_Alcohol", "Barrel_Oil", "Barrel_Water", "Barrel_Gunpowder"];
/// How near a container somebody stands to be standing by it, in metres.
const GUARD: f64 = 25.0;
/// How many levels above the host somebody by a container is to be no match for the party.
const GUARD_LEVELS: i64 = 2;
/// How many containers are emptied before the game is saved for it.
const KEEP_EVERY: u32 = 3;
/// How far from the host a container may stand to be emptied in passing.
const IN_PASSING: f64 = 25.0;
/// How far from the host a container may stand to be walked to when the party is at a hunt.
const FAR_AFIELD: f64 = 250.0;
/// How far above or below the host a container may stand (another floor is another walk).
const SAME_FLOORS: f64 = 12.0;
/// How much nearer a container the host comes, in metres, to be getting nearer.
const GAIN: f64 = 2.0;
/// How long the host may walk without getting nearer a container before it is left.
const STALLED: Duration = Duration::from_secs(20);
/// How long the host may walk towards one container before it is left.
const CACHE_PATIENCE: Duration = Duration::from_secs(90);

/// A container and where it stands.
type Cache = (String, [f64; 3]);

/// What the looting remembers.
#[derive(Debug, Clone, Default)]
pub struct Loot {
    /// the level's containers worth a walk (nobody's, unlocked, not empty) and where each stands; the level first
    caches: Option<(String, Vec<Cache>)>,
    /// the containers emptied, or left as out of reach
    emptied: Vec<String>,
    /// the container walked to now, and since when
    foraging: Option<(String, Instant)>,
    /// the nearest the host has come to that container, and when it came that near
    nearest: Option<(f64, Instant)>,
    /// how many containers were emptied since the game was last saved for it
    unsaved: u32,
    /// the bodies still to loot, and when each fell to the list
    bodies: Vec<(String, Instant)>,
    /// the body walked to now, and since when
    going: Option<(String, Instant)>,
}

impl Loot {
    /// Notes the fallen of a fight won.
    pub fn fallen(&mut self, bodies: impl IntoIterator<Item = String>) {
        let now = Instant::now();
        for body in bodies {
            if !self.bodies.iter().any(|(b, _)| *b == body) {
                self.bodies.push((body, now));
            }
        }
    }

    /// Forgets the bodies (a game loaded: they are no longer there).
    pub fn loaded(&mut self) {
        self.bodies.clear();
        self.going = None;
        // (What was emptied since the save is full again.)
        self.caches = None;
        self.emptied.clear();
        self.foraging = None;
    }
}

/// The party's gold.
pub fn gold(player: &Player, host: &str) -> Result<i64, BridgeError> {
    Ok(player.bridge.query("PartyGetGold", &[json!(host), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(0))
}

/// The level's containers worth a walk, asked of the game once a level: nobody's, unlocked, with something in them.
fn caches(player: &mut Player) -> Result<Vec<Cache>, BridgeError> {
    let (level, mut names) = super::chart::objects_named(player, &CACHES);
    names.retain(|n| !NOT_CACHES.iter().any(|w| n.contains(w)));
    if let Some((of, known)) = &player.story.loot.caches {
        if *of == level {
            return Ok(known.clone());
        }
    }
    let mut found = Vec::new();
    for chunk in names.chunks(40) {
        let mut asks = Vec::new();
        for n in chunk {
            asks.push(json!({ "query": "IsInventoryEmpty", "args": [n, null] }));
            asks.push(json!({ "query": "GetOwner", "args": [n, null] }));
            asks.push(json!({ "query": "IsLocked", "args": [n, null] }));
            asks.push(json!({ "query": "GetPosition", "args": [n, null, null, null] }));
        }
        let answers = player.bridge.batch(&asks)?;
        for (i, n) in chunk.iter().enumerate() {
            let arg = |k: usize, at: usize| answers.get(4 * i + k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer(&format!("/args/{at}")));
            let full = arg(0, 1).and_then(Value::as_i64) == Some(0);
            let free = arg(1, 1).and_then(Value::as_str).is_none_or(|o| o.is_empty() || o.starts_with("NULL_"));
            let unlocked = arg(2, 1).and_then(Value::as_i64) != Some(1);
            let at = (1..4).map(|k| arg(3, k).and_then(Value::as_f64)).collect::<Option<Vec<f64>>>();
            if let (true, true, true, Some(at)) = (full, free, unlocked, at) {
                found.push((n.clone(), [at[0], at[1], at[2]]));
            }
        }
    }
    if !level.is_empty() {
        log_info!(LOG, "{level}: {} containers worth a walk (nobody's, unlocked, not empty)", found.len());
        player.story.loot.caches = Some((level, found.clone()));
    }
    Ok(found)
}

/// Whether somebody the party is no match for stands by a container: a living enemy, or anybody two levels above
/// the host (a house's master, who speaks first and fights after), within [`GUARD`] metres of it.
fn guarded(player: &mut Player, host: &str, cache: &str) -> Result<bool, BridgeError> {
    let own = player.bridge.level(host)?.unwrap_or(1);
    let party = super::party(player)?;
    let around: Vec<String> = player.bridge.characters_around(cache, GUARD)?.into_iter().filter(|c| !party.iter().any(|m| crate::bridge::osi::same(m, c))).collect();
    for chunk in around.chunks(40) {
        let mut asks = Vec::new();
        for c in chunk {
            asks.push(json!({ "query": "IsDead", "args": [c, null] }));
            asks.push(json!({ "query": "IsEnemy", "args": [host, c, null] }));
            asks.push(json!({ "query": "GetLevel", "args": [c, null] }));
        }
        let answers = player.bridge.batch(&asks)?;
        for i in 0..chunk.len() {
            let int = |k: usize, at: usize| answers.get(3 * i + k).and_then(|a| a.pointer(&format!("/args/{at}"))).and_then(Value::as_i64);
            if int(0, 1) != Some(1) && (int(1, 2) == Some(1) || int(2, 1).is_some_and(|level| level >= own + GUARD_LEVELS)) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Sees to what the party lives on, where the objective leaves the host free to (not on a walk past watchers, not
/// alone, not by a deadly space): camp supplies bought when they run short ([`crate::play::trade::errand`]), and
/// what stands about for the taking, in passing and from far afield when the party is at a hunt.
pub fn keep(player: &mut Player, host: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    if !o.unseen.is_empty() || o.alone || super::chart::perilous(player, player.bridge.position(host)?.unwrap_or_default()) {
        return Ok(None);
    }
    if let Some(step) = crate::play::trade::errand(player, host)? {
        return Ok(Some(step));
    }
    forage(player, host, if o.goal == Goal::Hunt { FAR_AFIELD } else { IN_PASSING })
}

/// Empties the nearest container worth a walk within `reach` metres of the host; the step, or None when there is
/// none.
fn forage(player: &mut Player, host: &str, reach: f64) -> Result<Option<Step>, BridgeError> {
    let Some(here) = player.bridge.position(host)? else { return Ok(None) };
    let all = caches(player)?;
    let nearest = all
        .iter()
        .filter(|(n, at)| !player.story.loot.emptied.contains(n) && (at[1] - here[1]).abs() <= SAME_FLOORS && crate::bridge::osi::flat_distance(*at, here) <= reach)
        .min_by(|a, b| crate::bridge::osi::flat_distance(a.1, here).total_cmp(&crate::bridge::osi::flat_distance(b.1, here)))
        .cloned();
    let Some((cache, _)) = nearest else {
        return Ok(None);
    };
    let Some(d) = player.bridge.distance(host, &cache)? else {
        // (Not there to walk to: in somebody's pack, or not brought forth yet.)
        player.story.loot.emptied.push(cache);
        return Ok(None);
    };
    if player.story.loot.foraging.as_ref().is_none_or(|(c, _)| *c != cache) && guarded(player, host, &cache)? {
        log_info!(LOG, "leaving {cache} ({d:.0} m off): somebody the party is no match for stands by it");
        player.story.loot.emptied.push(cache);
        return Ok(None);
    }
    if d <= REACH {
        let before = gold(player, host)?;
        player.bridge.call("MoveAllLootableItemsTo", &[json!(cache), json!(host), json!(1), json!(1), json!(1), json!(0)])?;
        let after = gold(player, host)?;
        log_info!(LOG, "emptied {cache} ({} gold; the party has {after})", after - before);
        player.story.gear.check = true;
        player.story.loot.emptied.push(cache);
        player.story.loot.foraging = None;
        // (Kept now and then: a fall on the way to the next would take it all back.)
        player.story.loot.unsaved += 1;
        if player.story.loot.unsaved >= KEEP_EVERY {
            player.story.loot.unsaved = 0;
            log_info!(LOG, "saving the game (quicksave)");
            player.save()?;
        }
        return Ok(Some(Step::Acted("emptied a container".into())));
    }
    let since = match &player.story.loot.foraging {
        Some((c, since)) if *c == cache => *since,
        _ => {
            log_info!(LOG, "walking to {cache} ({d:.0} m off) for what it holds");
            player.story.loot.foraging = Some((cache.clone(), Instant::now()));
            player.story.loot.nearest = None;
            Instant::now()
        }
    };
    // (A walk that brings the host no nearer for a while goes nowhere: the map's way is not the ground's.)
    if player.story.loot.nearest.is_none_or(|(best, _)| d < best - GAIN) {
        player.story.loot.nearest = Some((d, Instant::now()));
    }
    let stalled = player.story.loot.nearest.is_some_and(|(_, at)| at.elapsed() > STALLED);
    if stalled || since.elapsed() > CACHE_PATIENCE || !travel::hop(player, host, &cache, "forage")? {
        log_info!(LOG, "leaving {cache} ({d:.0} m off): no quick way to it");
        player.story.loot.emptied.push(cache);
        player.story.loot.foraging = None;
        return Ok(None);
    }
    Ok(Some(Step::Acted("walking to a container".into())))
}

/// Loots the nearest body left by the last fight; the step, or None when there is none worth the walk.
pub fn step(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    player.story.loot.bodies.retain(|(_, since)| since.elapsed() < FRESH);
    if player.story.loot.bodies.is_empty() {
        player.story.loot.going = None;
        return Ok(None);
    }
    // The nearest body that is one (dead, with something on it).
    let mut nearest: Option<(f64, String)> = None;
    for (body, _) in player.story.loot.bodies.clone() {
        let empty = player.bridge.is("IsInventoryEmpty", &body)?;
        let d = player.bridge.distance(host, &body)?.unwrap_or(f64::MAX);
        if empty || d > NEAR || !player.bridge.is("IsDead", &body)? {
            player.story.loot.bodies.retain(|(b, _)| *b != body);
            continue;
        }
        if nearest.as_ref().is_none_or(|(best, _)| d < *best) {
            nearest = Some((d, body));
        }
    }
    let Some((d, body)) = nearest else {
        player.story.loot.going = None;
        return Ok(None);
    };
    if d <= REACH {
        let before = gold(player, host)?;
        player.bridge.call("MoveAllLootableItemsTo", &[json!(body), json!(host), json!(1), json!(1), json!(1), json!(0)])?;
        let after = gold(player, host)?;
        log_info!(LOG, "looted {body} ({} gold; the party has {after})", after - before);
        player.story.gear.check = true;
        player.story.loot.bodies.retain(|(b, _)| *b != body);
        player.story.loot.going = None;
        return Ok(Some(Step::Acted("looted a body".into())));
    }
    let since = match &player.story.loot.going {
        Some((b, since)) if *b == body => *since,
        _ => {
            player.story.loot.going = Some((body.clone(), Instant::now()));
            Instant::now()
        }
    };
    if since.elapsed() > PATIENCE || !travel::hop(player, host, &body, "loot")? {
        log_info!(LOG, "leaving the body of {body} ({d:.0} m off): no quick way to it");
        player.story.loot.bodies.retain(|(b, _)| *b != body);
        player.story.loot.going = None;
        return Ok(None);
    }
    Ok(Some(Step::Acted("walking to a body".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fallen_are_listed_once_and_forgotten_on_a_load() {
        let mut loot = Loot::default();
        loot.fallen(["S_Gnoll_1".to_string(), "S_Gnoll_2".to_string()]);
        loot.fallen(["S_Gnoll_2".to_string()]);
        assert_eq!(loot.bodies.len(), 2);
        loot.loaded();
        assert!(loot.bodies.is_empty() && loot.going.is_none());
    }
}
