//! Traps: every one the party has spotted (mines, tripwires, spikes, gas vents, trapped chests) is disarmed as a player
//! disarms it: whoever holds the party's trap disarm toolkit walks up and rolls Sleight of Hand against it (the game's
//! own dice), and the trap is safe when the roll succeeds. Until then the walks keep off it. A trap the party has not
//! spotted is left alone: nothing is known of what is not seen.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::lock::difficulty;
use super::travel;
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::story::chart;
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.traps");

/// What the disarm toolkit is made from (the game spells it so).
const KIT: &str = "TOOL_GEN_Disam_Toolkit_A_22c74b5e-bef2-41b1-b9ed-f4acc766d4ee";
/// The name the roll's answer comes by (`RollResult`).
const ROLL: &str = "bg3bot_disarm";
/// How near the host a spotted trap is disarmed as the party goes by on the story's business, and while it is out
/// exploring or hunting, in metres.
pub(super) const REACHES: (f64, f64) = (8.0, 12.0);
/// How far apart in height a trap is still on the host's floor.
const SAME_FLOOR: f64 = 4.0;
/// How near the host walks up to a trap, and how near it may be to reach it: never onto it.
const STAND_OFF: (f64, f64) = (3.5, 5.0);
/// How wide of a trap the walks keep, in metres (beside the walks' own berth).
const BERTH: f64 = 1.0;
/// How near the straight way between two a trap lies to lie across it, in metres (a gas vent fills a corridor's width).
const ACROSS: f64 = 3.0;
/// How near the host a trap is made safe while the party waits to be together, in metres.
pub(crate) const WAITED_AT: f64 = 20.0;
/// How often the traps are looked at (spotted, armed).
const LOOK_EVERY: Duration = Duration::from_secs(3);
/// How many objects are asked about in one request.
const CHUNK: usize = 2400;
/// How long a step asks the level's objects about before it goes on with the rest on a later step.
const SWEEP_SLICE: Duration = Duration::from_millis(300);
/// How many rolls a trap is given before it is left (and kept off).
const TRIES: u32 = 4;
/// How long a roll asked for is waited on.
const ANSWER: Duration = Duration::from_secs(20);
/// How long the walk up to one may take before it is left.
const WALK_TIME: Duration = Duration::from_secs(30);

/// What the disarming of traps remembers.
#[derive(Debug, Clone, Default)]
pub(crate) struct Traps {
    /// the level's traps, and which level they are of
    all: Option<(String, Vec<String>)>,
    /// the sweep of the level's objects under way: its level, the next object to ask about, and the traps found so far
    sweep: Option<(String, usize, Vec<String>)>,
    /// those spotted and armed still, with where each lies
    armed: Vec<(String, Pos)>,
    /// when they were last looked at
    looked: Option<Instant>,
    /// the rolls lost against each
    tries: BTreeMap<String, u32>,
    /// those given up on: kept off, not walked to
    left: BTreeSet<String>,
    /// the one walked up to now, and since when
    going: Option<(String, Instant)>,
    /// the roll in the air: the trap, the newest event when it was asked for, and when
    asked: Option<(String, i64, Instant)>,
}

impl Traps {
    /// The spots the walks keep off: each armed trap and a step about it (not a trapped chest, which is walked up to and
    /// opened once it is safe).
    pub(crate) fn spots(&self) -> impl Iterator<Item = Pos> + '_ {
        self.armed.iter().filter(|(name, _)| !name.contains("Chest")).flat_map(|(_, at)| about(*at))
    }

    /// The armed traps seen, each with where it stands.
    pub(crate) fn armed_list(&self) -> &[(String, Pos)] {
        &self.armed
    }

    /// Whether a spotted, armed trap lies on the straight way between `a` and `b`, on their floor: those who follow the
    /// host walk through no trap they have seen, and come no nearer than its far side by themselves.
    pub(crate) fn between(&self, a: Pos, b: Pos) -> bool {
        let (along, length) = ([b[0] - a[0], b[2] - a[2]], flat_distance(a, b));
        if length < 0.5 {
            return false;
        }
        self.armed.iter().filter(|(name, _)| !name.contains("Chest")).any(|(_, at)| {
            let t = (((at[0] - a[0]) * along[0] + (at[2] - a[2]) * along[1]) / (length * length)).clamp(0.0, 1.0);
            let nearest = [a[0] + t * along[0], at[1], a[2] + t * along[1]];
            flat_distance(*at, nearest) <= ACROSS && (at[1] - a[1]).abs().min((at[1] - b[1]).abs()) <= SAME_FLOOR
        })
    }
}

/// A trap's spot and those a step to each side of it.
fn about(at: Pos) -> [Pos; 5] {
    [[0.0, 0.0], [BERTH, 0.0], [-BERTH, 0.0], [0.0, BERTH], [0.0, -BERTH]].map(|[east, north]| [at[0] + east, at[1], at[2] + north])
}

/// Looks at the level's traps: which are spotted, armed and there.
fn look(player: &mut Player) -> Result<(), BridgeError> {
    let sweeping = player.story.loot.traps.sweep.is_some();
    if !sweeping && player.story.loot.traps.looked.is_some_and(|t| t.elapsed() < LOOK_EVERY) {
        return Ok(());
    }
    player.story.loot.traps.looked = Some(Instant::now());
    let Some(level) = player.state.level.clone() else { return Ok(()) };
    if player.story.loot.traps.all.as_ref().is_none_or(|(of, _)| *of != level) {
        let Some(map) = player.travel.chart.maps.of(&level) else { return Ok(()) };
        let ids: Vec<String> = map.objects.iter().map(|o| o.id()).collect();
        // (The level's objects are asked about a slice at a step, the sweep kept from step to step: the whole level in
        // one step held the party still for tens of seconds.)
        let (mut next, mut found) = match player.story.loot.traps.sweep.take() {
            Some((of, next, found)) if of == level => (next, found),
            _ => (0, Vec::new()),
        };
        let started = Instant::now();
        while next < ids.len() {
            let chunk = &ids[next..(next + CHUNK).min(ids.len())];
            let asks: Vec<Value> = chunk.iter().map(|id| json!({ "query": "IsTrap", "args": [id, null] })).collect();
            let answers = player.bridge.batch(&asks)?;
            found.extend(chunk.iter().zip(&answers).filter(|(_, a)| a.pointer("/args/1").and_then(Value::as_i64) == Some(1)).map(|(id, _)| id.clone()));
            next += chunk.len();
            if started.elapsed() >= SWEEP_SLICE {
                break;
            }
        }
        if next < ids.len() {
            player.story.loot.traps.sweep = Some((level, next, found));
            return Ok(());
        }
        log_info!(LOG, "{level}: {} traps", found.len());
        player.story.loot.traps.all = Some((level, found));
    }
    let Some((_, all)) = player.story.loot.traps.all.clone() else { return Ok(()) };
    let asks: Vec<Value> = all
        .iter()
        .flat_map(|id| {
            [
                json!({ "query": "IsTrapArmed", "args": [id, null] }),
                json!({ "query": "IsTrapDiscovered", "args": [id, null] }),
                json!({ "query": "IsOnStage", "args": [id, null] }),
                json!({ "query": "GetPosition", "args": [id, null, null, null] }),
            ]
        })
        .collect();
    let answers = player.bridge.batch(&asks)?;
    let armed = spotted(&all, &answers);
    // (A trap spotted just now may lie across the way being walked: it is found again, keeping off it.)
    if armed.iter().any(|(name, _)| !player.story.loot.traps.armed.iter().any(|(known, _)| known == name)) {
        player.travel.chart.forget_way();
    }
    player.story.loot.traps.armed = armed;
    Ok(())
}

/// Of `all`, those the answers (armed, spotted, on stage, where) show to be armed, spotted and there.
fn spotted(all: &[String], answers: &[Value]) -> Vec<(String, Pos)> {
    let yes = |k: usize| answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64) == Some(1);
    all.iter()
        .enumerate()
        .filter(|(i, _)| yes(4 * i) && yes(4 * i + 1) && yes(4 * i + 2))
        .filter_map(|(i, name)| {
            let at: Vec<f64> = (1..4).filter_map(|k| answers.get(4 * i + 3)?.pointer(&format!("/args/{k}")).and_then(Value::as_f64)).collect();
            (at.len() == 3).then(|| (name.clone(), [at[0], at[1], at[2]]))
        })
        .collect()
}

/// Traps of somebody's the party is the guest of (by the start of their names): kept off like any other, and never disarmed. The
/// githyanki hatchery's, whose guards watch the ground they lie on: the host went from one to the next and into the guards'
/// sight, twelve metres from the keeper it had come to talk to, and they drew on the party (2026-12-15). Gortash's in Wyrm's Rock:
/// they fire in a fight with him alone, which the party does not seek, and a minute and more went by in his hall, at his
/// coronation, over the first three of them.
const LET_BE: [&str; 5] = ["S_Hatchery_", "S_Gaspit_GithPheomone", "S_CRE_Hatchery", "S_WYR_PUZ_Gortash", "PUZ_Trap_Gortash"];

/// Whether the trap is one of [`LET_BE`].
fn let_be(trap: &str) -> bool {
    LET_BE.iter().any(|start| trap.starts_with(start))
}

/// Takes in the answer to the roll in the air: Some while it is waited for.
fn answered(player: &mut Player, who: &str) -> Result<Option<Step>, BridgeError> {
    let Some((trap, since, at)) = player.story.loot.traps.asked.clone() else { return Ok(None) };
    let answer = player.state.rolls.get(ROLL).filter(|(seq, target, _)| *seq > since && same(target, &trap)).map(|(_, _, success)| *success);
    match answer {
        None if at.elapsed() < ANSWER => return Ok(Some(Step::Waited("disarming a trap".into()))),
        Some(true) => {
            log_info!(LOG, "{who} disarmed {trap}");
            player.bridge.call("SetTrapArmed", &[json!(trap), json!(0)])?;
            player.story.loot.traps.armed.retain(|(name, _)| *name != trap);
            player.story.loot.traps.going = None;
            player.travel.chart.forget_way();
        }
        _ => {
            let lost = player.story.loot.traps.tries.entry(trap.clone()).or_default();
            *lost += 1;
            log_info!(LOG, "{who} failed to disarm {trap} (try {lost} of {TRIES})");
            if *lost >= TRIES {
                player.story.loot.traps.left.insert(trap.clone());
                player.story.loot.traps.going = None;
            }
        }
    }
    player.story.loot.traps.asked = None;
    Ok(None)
}

/// Disarms the spotted traps within `reach` metres of the host, the nearest first: the step, or None when there is none.
pub(crate) fn disarm(player: &mut Player, host: &str, reach: f64) -> Result<Option<Step>, BridgeError> {
    look(player)?;
    if let Some(step) = answered(player, host)? {
        return Ok(Some(step));
    }
    let Some(here) = player.bridge.position(host)? else { return Ok(None) };
    // (One left because no walk got to it is taken up again from where the host stands in reach of it: come to from its
    // other side, the morgue's gas vent stood armed between the host and the three who would not cross it.)
    let in_hand: Vec<String> = player
        .story
        .loot
        .traps
        .armed
        .iter()
        .filter(|(name, at)| {
            !let_be(name) && flat_distance(*at, here) <= STAND_OFF.1 && (at[1] - here[1]).abs() <= SAME_FLOOR && player.story.loot.traps.tries.get(name).is_none_or(|lost| *lost < TRIES)
        })
        .map(|(name, _)| name.clone())
        .collect();
    for name in in_hand {
        player.story.loot.traps.left.remove(&name);
    }
    // (Not on ground its guards warned the party off: to disarm a trap there is a crime of its own, and ended in an arrest.)
    if let Some(level) = player.state.level.clone() {
        let off: Vec<String> = player.story.loot.traps.armed.iter().filter(|(_, at)| super::super::explore::off_limits(player, &level, *at)).map(|(name, _)| name.clone()).collect();
        player.story.loot.traps.left.extend(off);
    }
    let traps = &player.story.loot.traps;
    let open = |(name, at): &&(String, Pos)| !let_be(name) && !traps.left.contains(name) && flat_distance(*at, here) <= reach && (reach == f64::MAX || (at[1] - here[1]).abs() <= SAME_FLOOR);
    // (The one walked to stays the one: the nearest changes as the walk goes.)
    let kept = traps.going.as_ref().and_then(|(going, _)| traps.armed.iter().find(|t| t.0 == *going && !traps.left.contains(going)));
    let nearest = kept.or_else(|| traps.armed.iter().filter(open).min_by(|a, b| flat_distance(a.1, here).total_cmp(&flat_distance(b.1, here))));
    let Some((trap, at)) = nearest.cloned() else { return Ok(None) };
    if player.bridge.query("GetItemByTemplateInInventory", &[json!(KIT), json!(host), Value::Null])?.is_none() {
        return Ok(None);
    }
    let leave = |player: &mut Player, why: &str| {
        log_info!(LOG, "{trap} is left armed: {why}");
        player.story.loot.traps.left.insert(trap.clone());
        player.story.loot.traps.going = None;
    };
    let d = flat_distance(at, here);
    if d <= STAND_OFF.1 && (at[1] - here[1]).abs() <= SAME_FLOOR && !travel::behind_a_door(player, host, &trap)? {
        let class = difficulty(player.state.level.as_deref());
        log_info!(LOG, "{host} sets about disarming {trap} ({d:.1} m off)");
        player.story.loot.traps.asked = Some((trap.clone(), player.state.cursor, Instant::now()));
        // (In the dice's window on the screen, as a player sees it done.)
        player.bridge.call("RequestActiveRoll", &[json!(host), json!(trap), json!("SkillCheck"), json!("SleightOfHand"), json!(class), json!(0), json!(ROLL)])?;
        return Ok(Some(Step::Acted("disarming a trap".into())));
    }
    match &player.story.loot.traps.going {
        Some((going, since)) if *going == trap => {
            if since.elapsed() > WALK_TIME || travel::walk_up_stalled(player, host, &trap) {
                leave(player, "no walk gets to it");
                return Ok(None);
            }
        }
        _ => {
            // (No long way round for one, and none where the map's way ends well short of it.)
            if chart::way_there(player, host, here, at)?.is_some_and(|(short, long)| short > STAND_OFF.1 || (reach < f64::MAX && long > 2.0 * d + 10.0)) {
                // (In passing it is only passed by: the sweep after exploring may come to it another way.)
                if reach == f64::MAX {
                    leave(player, "no walk gets to it");
                }
                return Ok(None);
            }
            log_info!(LOG, "walking up to {trap} ({d:.0} m off) to disarm it");
            player.story.loot.traps.going = Some((trap.clone(), Instant::now()));
        }
    }
    travel::walk_up(player, host, &trap, STAND_OFF.0, STAND_OFF.1, "disarm")?;
    Ok(Some(Step::Acted("walking up to a trap".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An answer of the game's with `value` as its second argument.
    fn is(value: i64) -> Value {
        json!({ "ok": true, "args": ["x", value] })
    }

    #[test]
    fn only_a_trap_spotted_armed_and_there_is_gone_after() {
        let at = json!({ "ok": true, "args": ["x", 1.0, 2.0, 3.0] });
        let all: Vec<String> = ["mine", "unspotted", "disarmed", "gone"].map(String::from).to_vec();
        let answers: Vec<Value> = [(1, 1, 1), (1, 0, 1), (0, 1, 1), (1, 1, 0)].iter().flat_map(|&(armed, seen, there)| [is(armed), is(seen), is(there), at.clone()]).collect();
        assert_eq!(spotted(&all, &answers), vec![("mine".to_string(), [1.0, 2.0, 3.0])]);
        assert!(spotted(&all, &[]).is_empty(), "no answers, no traps");
    }

    #[test]
    fn a_trap_across_the_way_between_two_is_told() {
        let traps = Traps { armed: vec![("S_GasPit".into(), [37.7, 24.0, -986.3]), ("S_TrappedChest".into(), [0.0, 24.0, 0.0])], ..Traps::default() };
        assert!(traps.between([32.8, 24.3, -985.2], [41.75, 24.25, -984.25]), "the vent lies between the host and the one behind it");
        assert!(!traps.between([32.8, 24.3, -985.2], [28.0, 24.3, -985.0]), "both on one side of it");
        assert!(!traps.between([32.8, 34.3, -985.2], [41.75, 34.25, -984.25]), "a floor above it");
        assert!(!traps.between([-3.0, 24.0, 0.0], [3.0, 24.0, 0.0]), "a trapped chest holds nobody back");
    }

    #[test]
    fn the_walks_keep_off_an_armed_trap_but_not_a_trapped_chest() {
        let traps = Traps { armed: vec![("S_Mine".into(), [0.0, 0.0, 0.0]), ("S_TrappedChest".into(), [10.0, 0.0, 0.0])], ..Traps::default() };
        let spots: Vec<Pos> = traps.spots().collect();
        assert_eq!(spots.len(), 5);
        assert!(spots.contains(&[1.0, 0.0, 0.0]) && spots.contains(&[0.0, 0.0, -1.0]));
        assert!(!spots.iter().any(|s| s[0] > 5.0));
    }
}
