//! Traps: every one the party has spotted (mines, tripwires, spikes, gas vents, trapped chests) is disarmed as a player
//! disarms it: the host walks up to it, whoever of the party about it has the surest hand (Sleight of Hand: the rogue) is
//! handed the trap disarm toolkit and comes up too, and rolls against it (the game's own dice), and the trap is safe when the
//! roll succeeds. Until then the walks keep off it. One the party has not spotted is
//! not disarmed (nobody sees it), and is kept off all the same, as by a player who has read up on the place: the walks go round what
//! sets it off, and a trapped chest stays shut. What sets each kind off, and how far it reaches, is the game's own data (the tripwires'
//! and plates' bounds, a glyph's burst) and the wiki's (bg3.wiki/wiki/Trap).

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::lock::difficulty;
use super::travel;
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::map::route::Kept;
use crate::play::story::chart;
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.traps");

/// What the disarm toolkit is made from (the game spells it so).
pub(crate) const KIT: &str = "TOOL_GEN_Disam_Toolkit_A_22c74b5e-bef2-41b1-b9ed-f4acc766d4ee";
/// The name the roll's answer comes by (`RollResult`).
const ROLL: &str = "bg3bot_disarm";
/// How near the host a spotted trap is disarmed as the party goes by on the story's business, and while it is out
/// exploring or hunting, in metres.
pub(super) const REACHES: (f64, f64) = (8.0, 12.0);
/// How far apart in height a trap is still on the host's floor.
const SAME_FLOOR: f64 = 4.0;
/// How far above or below the host a trap is that it goes to in passing: on its floor, not at the bottom of a ditch beside it. (The host jumped three metres down
/// into the sewers' drained basin after a gas vent it had no business with, the others could not follow, and the party stood apart, calling one
/// another, before the Bhaalists' fight, 2026-12-22.)
const IN_PASSING: f64 = 1.5;
/// How near the host walks up to a trap, and how near it may be to reach it: never onto it.
const STAND_OFF: (f64, f64) = (3.5, 5.0);
/// How near the walks come to what sets a trap off, in metres, by its kind: to a tripwire (from end to end), a plate, a mine (its weight's
/// scale is a metre wide), a glyph (it goes off within 4 m: "GlyphRadius" in the game's scripts), to an explosive set off by who comes near, to
/// what is no more than the mouth of a trap set off elsewhere (a vent, a turret's head), and to anything else.
///
/// (A berth of a metre and a half and more about each of them barred doors a player walks through beside the plate: one vent in the Counting
/// House made three and a half kilometres of a way of four hundred metres, 2026-12-16.)
const WIRE: f64 = 0.75;
/// (See [`WIRE`].)
pub(crate) const PLATE: f64 = 1.0;
/// The berths of a mine, a glyph, an explosive set off by nearness, a trap's mouth and anything else (see [`WIRE`]).
const BERTHS: (f64, f64, f64, f64, f64) = (1.2, 4.5, 3.5, 0.6, 1.0);
/// How far each way from its middle a tripwire runs, by the letter its template ends in, and the large marble plate.
const REACHES_OUT: [(&str, f64); 5] = [("tripwire_a", 1.1), ("tripwire_b", 2.1), ("tripwire_c", 3.1), ("tripwire", 2.1), ("marble_large", 1.8)];
/// What no level's file calls a trap and bites all the same: the four orbs in the cellar of Jaheira's house, about which glyphs lie that
/// burst and are laid anew every six seconds (Act3b_LOW_JaheirasHouse.txt). The host was sent in among them to see the puzzle, and
/// took 46 points of damage in four seconds (2026-12-16).
const BITING: [&str; 4] = ["S_LOW_JaheirasHouse_FireOrb", "S_LOW_JaheirasHouse_ThunderOrb", "S_LOW_JaheirasHouse_IceOrb", "S_LOW_JaheirasHouse_PoisonOrb"];
/// What the names of trapped things hold that are opened, not walked on.
const BOXES: [&str; 10] = ["chest", "cont_", "container", "bookcase", "keycase", "door", "barrel", "coffin", "sarcophagus", "tomb"];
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
/// How long it may where the trap bars the party's way: it may lie hundreds of metres off.
const FAR_WALK: Duration = Duration::from_secs(180);
/// How much surer than the host's another's hand must be for them to be called to a trap (as to a lock).
const SURER: i64 = 3;
/// How far from a trap one of the party may stand to be called to it, in metres.
const CALL_FROM: f64 = 20.0;
/// How long one called to a trap is waited for, in the game's time, before the host disarms it itself; and the least of that in
/// the bot's own time.
const CALLED: (Duration, Duration) = (Duration::from_secs(20), Duration::from_millis(1500));

/// What the disarming of traps remembers.
#[derive(Debug, Clone, Default)]
pub(crate) struct Traps {
    /// the level's traps, and which level they are of
    all: Option<(String, Vec<String>)>,
    /// the sweep of the level's objects under way: its level, the next object to ask about, and the traps found so far
    sweep: Option<(String, usize, Vec<String>)>,
    /// those spotted and armed still, with where each lies
    armed: Vec<(String, Pos)>,
    /// those armed that the party has not spotted, with where each lies
    hidden: Vec<(String, Pos)>,
    /// those no walk got to: how often, and when last
    unreached: BTreeMap<String, (u32, Instant)>,
    /// each trap's template and how it is turned, in degrees
    shapes: BTreeMap<String, (String, f64)>,
    /// when they were last looked at
    looked: Option<Instant>,
    /// the rolls lost against each
    tries: BTreeMap<String, u32>,
    /// those given up on: kept off, not walked to
    left: BTreeSet<String>,
    /// the one that bars the party's way, and the objective it does it to: gone up to from however far while that is pursued
    bars: Option<(String, &'static str)>,
    /// the one walked up to now, and since when
    going: Option<(String, Instant)>,
    /// the roll in the air: the trap, the newest event when it was asked for, and when
    asked: Option<(String, i64, Instant)>,
    /// who disarms the trap the host came to, and since when they were called to it
    hand: Option<(String, String, Instant)>,
    /// when that one, called and not there yet, was last waited for
    awaited: Option<Instant>,
}

impl Traps {
    /// Whether a roll against a trap is in the air.
    pub(super) fn rolling(&self) -> bool {
        self.asked.is_some()
    }

    /// The spots the walks keep off: what sets off each armed trap, spotted or not (not a trapped chest, which is walked up to and
    /// opened once it is safe).
    pub(crate) fn spots(&self) -> impl Iterator<Item = Kept> + '_ {
        self.armed.iter().chain(&self.hidden).flat_map(|(name, at)| {
            let (template, yaw) = self.shapes.get(name).map_or(("", 0.0), |(template, yaw)| (template.as_str(), *yaw));
            sets_off(name, template, *at, yaw)
        })
    }

    /// The spotted, armed trap that bars a way ending at `end`, by what sets it off lying within `near` metres of there on that floor: one the party can
    /// go up to and disarm (none it let be, or lost its rolls against).
    pub(crate) fn barring(&self, end: Pos, near: f64) -> Option<&str> {
        let bars = |(name, at): &&(String, Pos)| {
            let (template, yaw) = self.shapes.get(name).map_or(("", 0.0), |(template, yaw)| (template.as_str(), *yaw));
            !let_be(name)
                && !self.left.contains(name)
                && !self.waits(name)
                && sets_off(name, template, *at, yaw).iter().any(|(spot, _)| flat_distance(*spot, end) <= near && (spot[1] - end[1]).abs() <= SAME_FLOOR)
        };
        self.armed.iter().filter(bars).min_by(|a, b| flat_distance(a.1, end).total_cmp(&flat_distance(b.1, end))).map(|(name, _)| name.as_str())
    }

    /// Notes that `trap` bars the party's way: it is gone up to and disarmed next, from however far. (The Guild's two wires across the corridor to the sewers
    /// ended every way to the Bhaalists there forty-six metres short; a trap was disarmed only where the host came within twelve metres of it by chance, and
    /// the fight was given up on after fourteen seconds, 2026-12-22.)
    pub(crate) fn bar(&mut self, trap: &str, objective: &'static str) {
        if !self.in_the_way(trap) {
            log_info!(LOG, "{trap} bars the way: it is gone up to, to be disarmed");
        }
        self.bars = Some((trap.to_string(), objective));
    }

    /// Whether `trap` lies across the party's way (see [`Traps::bar`]).
    fn in_the_way(&self, trap: &str) -> bool {
        self.bars.as_ref().is_some_and(|(bars, _)| bars == trap)
    }

    /// Whether `trap` is let be for now: no walk got to it a moment ago.
    fn waits(&self, trap: &str) -> bool {
        self.unreached.get(trap).is_some_and(|(_, since)| since.elapsed() < LATER.0)
    }

    /// Takes down that no walk got to `trap`. Whether it has been tried often enough.
    fn unreached(&mut self, trap: &str) -> bool {
        self.going = None;
        let (times, since) = self.unreached.entry(trap.to_string()).or_insert((0, Instant::now()));
        (*times, *since) = (*times + 1, Instant::now());
        *times >= LATER.1
    }

    /// Whether `id` is a trap that goes off as it is opened: armed still, spotted or not.
    pub(crate) fn bites(&self, id: &str) -> bool {
        self.armed.iter().chain(&self.hidden).any(|(name, _)| same(name, id))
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
        self.armed.iter().filter(|(name, _)| !is_box(name) && !gone_round(name)).any(|(_, at)| {
            let t = (((at[0] - a[0]) * along[0] + (at[2] - a[2]) * along[1]) / (length * length)).clamp(0.0, 1.0);
            let nearest = [a[0] + t * along[0], at[1], a[2] + t * along[1]];
            flat_distance(*at, nearest) <= ACROSS && (at[1] - a[1]).abs().min((at[1] - b[1]).abs()) <= SAME_FLOOR
        })
    }
}

/// Whether a trap is something that is opened (by its name), and nothing that is walked on.
fn is_box(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    !["wire", "plate", "glyph", "gaspit", "mine"].iter().any(|w| name.contains(w)) && BOXES.iter().any(|w| name.contains(w))
}

/// What sets off the trap `name` made from `template`, at `at` and turned `yaw` degrees, and how near one comes to it. (Of a wire only the
/// middle was kept off, and it is up to six metres long.)
fn sets_off(name: &str, template: &str, at: Pos, yaw: f64) -> Vec<Kept> {
    if is_box(name) {
        return Vec::new();
    }
    let said = format!("{template} {name}").to_ascii_lowercase();
    let told = |words: &[&str]| words.iter().any(|w| said.contains(w));
    if let Some((_, half)) = REACHES_OUT.iter().find(|(kind, _)| said.contains(kind)) {
        let ((sin, cos), steps) = (yaw.to_radians().sin_cos(), (2.0 * half).ceil() as i32);
        return (-steps..=steps).map(|k| half * f64::from(k) / f64::from(steps)).map(|out| ([at[0] + cos * out, at[1], at[2] - sin * out], WIRE)).collect();
    }
    let (mine, glyph, near, mouth, other) = BERTHS;
    let berth = match () {
        () if bites_by_itself(name) || told(&["glyph"]) => glyph,
        () if told(&["proximity"]) => near,
        () if told(&["gaspit", "turret", "gargoyle"]) => mouth,
        () if told(&["plate"]) => PLATE,
        () if told(&["mine", "explosive"]) => mine,
        () => other,
    };
    vec![(at, berth)]
}

/// Whether it is one of [`BITING`].
fn bites_by_itself(name: &str) -> bool {
    BITING.iter().any(|orb| name.starts_with(orb))
}

/// Looks at the level's traps: which are armed and there, spotted or not.
pub(crate) fn look(player: &mut Player) -> Result<(), BridgeError> {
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
            found.extend(chunk.iter().zip(&answers).filter(|(id, a)| bites_by_itself(id) || a.pointer("/args/1").and_then(Value::as_i64) == Some(1)).map(|(id, _)| id.clone()));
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
        player.story.loot.traps.shapes = shapes(player, &found)?;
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
                json!({ "query": "IsDestroyed", "args": [id, null] }),
            ]
        })
        .collect();
    let answers = player.bridge.batch(&asks)?;
    let (armed, hidden) = sorted(&all, &answers);
    let traps = &mut player.story.loot.traps;
    // (A trap spotted just now, or learnt of, may lie across the way being walked: it is found again, keeping off it.)
    let anew = armed.iter().chain(&hidden).any(|(name, _)| !traps.armed.iter().chain(&traps.hidden).any(|(known, _)| known == name));
    if anew {
        log_info!(LOG, "{} traps armed that the party has spotted, {} that it has not: the walks keep off them all", armed.len(), hidden.len());
    }
    (traps.armed, traps.hidden) = (armed, hidden);
    if anew {
        player.travel.chart.forget_way();
    }
    Ok(())
}

/// What each of `traps` is made from, and how it is turned: what sets it off goes by these.
fn shapes(player: &Player, traps: &[String]) -> Result<BTreeMap<String, (String, f64)>, BridgeError> {
    let asks: Vec<Value> = traps.iter().flat_map(|id| [json!({ "query": "GetTemplate", "args": [id, null] }), json!({ "query": "GetRotation", "args": [id, null, null, null] })]).collect();
    let answers = player.bridge.batch(&asks)?;
    let template = |i: usize| answers.get(2 * i).and_then(|a| a.pointer("/args/1")).and_then(Value::as_str).unwrap_or_default().to_string();
    let yaw = |i: usize| answers.get(2 * i + 1).and_then(|a| a.pointer("/args/2")).and_then(Value::as_f64).unwrap_or_default();
    Ok(traps.iter().enumerate().map(|(i, id)| (id.clone(), (template(i), yaw(i)))).collect())
}

/// Traps, each with where it lies.
type Lying = Vec<(String, Pos)>;

/// How long a trap no walk got to is let be before it is gone after again, and how often that is tried before it is left for good.
const LATER: (Duration, u32) = (Duration::from_secs(20), 4);

/// How many questions are asked of each trap.
const ASKED: usize = 5;

/// Of `all`, those the answers (armed, spotted, on stage, where, destroyed) show to be armed and there: the spotted, and the others. (Of a
/// glyph and of what is no trap to the game it does not say whether it is armed: it is. A wire that went off is destroyed, and armed and
/// there to the game for ever: the host went back to disarm one, 2026-12-16.)
fn sorted(all: &[String], answers: &[Value]) -> (Lying, Lying) {
    let said = |k: usize| answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64);
    let (mut seen, mut unseen) = (Lying::new(), Lying::new());
    for (i, name) in all.iter().enumerate() {
        let armed = said(ASKED * i).map_or_else(|| name.contains("Glyph"), |armed| armed == 1) || bites_by_itself(name);
        let at: Vec<f64> = (1..4).filter_map(|k| answers.get(ASKED * i + 3)?.pointer(&format!("/args/{k}")).and_then(Value::as_f64)).collect();
        if !armed || said(ASKED * i + 2) != Some(1) || said(ASKED * i + 4) == Some(1) || at.len() != 3 {
            continue;
        }
        let spotted = said(ASKED * i + 1) == Some(1) && !bites_by_itself(name);
        if spotted { &mut seen } else { &mut unseen }.push((name.clone(), [at[0], at[1], at[2]]));
    }
    (seen, unseen)
}

/// Traps of somebody's the party is the guest of (by the start of their names): kept off like any other, and never disarmed. The
/// githyanki hatchery's, whose guards watch the ground they lie on: the host went from one to the next and into the guards'
/// sight, twelve metres from the keeper it had come to talk to, and they drew on the party (2026-12-15). Gortash's in Wyrm's Rock:
/// they fire in a fight with him alone, which the party does not seek, and a minute and more went by in his hall, at his
/// coronation, over the first three of them. The scaffold Florrick is to hang from, before the barracks' guards: a trap to the game,
/// and nothing that goes off under the party.
const LET_BE: [&str; 7] =
    ["S_Hatchery_", "S_Gaspit_GithPheomone", "S_CRE_Hatchery", "S_CRE_PUZ_Trap_TeleportGlyph_Hatchery", "S_WYR_PUZ_Gortash", "PUZ_Trap_Gortash", "S_LOW_BasiliskGate_FlorrickExecution"];

/// Traps that lie by the dozen in open ground and do next to nothing (by the start of their names): gone round, disarmed only where one bars the way, and
/// nobody is held back by them. The spikes in the hag's wetlands, two points of damage at a tread: twelve were gone up to one after the other, five to
/// nineteen metres apart, with twenty rolls, two short rests and two and a half minutes, and some stood armed again a moment after (2026-12-23).
const GONE_ROUND: [&str; 1] = ["S_HAG_SpikeTrap"];

/// Whether the trap is one of [`GONE_ROUND`].
fn gone_round(trap: &str) -> bool {
    GONE_ROUND.iter().any(|start| trap.starts_with(start))
}

/// Whether the trap is one of [`LET_BE`].
fn let_be(trap: &str) -> bool {
    LET_BE.iter().any(|start| trap.starts_with(start))
}

/// Takes in the answer to the roll in the air: Some while it is waited for.
fn answered(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    let Some((trap, since, at)) = player.story.loot.traps.asked.clone() else { return Ok(None) };
    let who = player.story.loot.traps.hand.as_ref().filter(|(of, ..)| *of == trap).map_or(host, |(_, by, _)| by.as_str()).to_string();
    let answer = player.state.rolls.get(ROLL).filter(|(seq, target, _)| *seq > since && same(target, &trap)).map(|(_, _, success)| *success);
    match answer {
        None if at.elapsed() < ANSWER => return Ok(Some(Step::Waited("disarming a trap".into()))),
        Some(true) => {
            log_info!(LOG, "{who} disarmed {trap}");
            player.bridge.call("SetTrapArmed", &[json!(trap), json!(0)])?;
            // (The game's own disarming breaks what is trodden on: a wire, a mine, a plate is taken apart without going off
            // ("DestroyOnDisarm" in its scripts), and no call of the story's does that. Called unarmed alone it goes off all the same: three
            // of the party walked through the wires the host had just disarmed, and burnt, 2026-12-16.)
            if !is_box(&trap) {
                player.bridge.call("SetOnStage", &[json!(trap), json!(0)])?;
            }
            player.story.loot.traps.armed.retain(|(name, _)| *name != trap);
            (player.story.loot.traps.going, player.story.loot.traps.hand) = (None, None);
            player.travel.chart.forget_way();
        }
        _ => {
            let lost = player.story.loot.traps.tries.entry(trap.clone()).or_default();
            *lost += 1;
            log_info!(LOG, "{who} failed to disarm {trap} (try {lost} of {TRIES})");
            if *lost >= TRIES {
                player.story.loot.traps.left.insert(trap.clone());
                (player.story.loot.traps.going, player.story.loot.traps.hand) = (None, None);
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
    let pursued = player.story.current().map(|o| o.name);
    player.story.loot.traps.bars.take_if(|(_, objective)| Some(*objective) != pursued);
    // (One left because no walk got to it is taken up again from where the host stands in reach of it: come to from its
    // other side, the morgue's gas vent stood armed between the host and the three who would not cross it.)
    let in_hand: Vec<String> = player
        .story
        .loot
        .traps
        .armed
        .iter()
        .filter(|(name, at)| {
            player.story.loot.traps.left.contains(name)
                && !let_be(name)
                && flat_distance(*at, here) <= STAND_OFF.1
                && (at[1] - here[1]).abs() <= SAME_FLOOR
                && player.story.loot.traps.tries.get(name).is_none_or(|lost| *lost < TRIES)
        })
        .map(|(name, _)| name.clone())
        .collect();
    for name in in_hand {
        // (Only where it can be disarmed from here: one in arm's reach behind a wall or a door was left for want of a walk and
        // taken up again at every step, the party standing before it for minutes, 2026-12-16.)
        if !travel::behind_a_door(player, host, &name)? {
            player.story.loot.traps.left.remove(&name);
        }
    }
    // (Not on ground its guards warned the party off: to disarm a trap there is a crime of its own, and ended in an arrest.)
    if let Some(level) = player.state.level.clone() {
        let off: Vec<String> = player.story.loot.traps.armed.iter().filter(|(_, at)| super::super::explore::off_limits(player, &level, *at)).map(|(name, _)| name.clone()).collect();
        player.story.loot.traps.left.extend(off);
    }
    let traps = &player.story.loot.traps;
    let open = |(name, at): &&(String, Pos)| {
        !let_be(name) && !gone_round(name) && !traps.left.contains(name) && !traps.waits(name) && flat_distance(*at, here) <= reach && (reach == f64::MAX || (at[1] - here[1]).abs() <= IN_PASSING)
    };
    // (The one walked to stays the one: the nearest changes as the walk goes.)
    let kept = traps.going.as_ref().and_then(|(going, _)| traps.armed.iter().find(|t| t.0 == *going && !traps.left.contains(going)));
    let barring = traps.armed.iter().find(|(name, _)| traps.in_the_way(name) && !traps.left.contains(name) && !traps.waits(name));
    let nearest = kept.or(barring).or_else(|| traps.armed.iter().filter(open).min_by(|a, b| flat_distance(a.1, here).total_cmp(&flat_distance(b.1, here))));
    let Some((trap, at)) = nearest.cloned() else { return Ok(None) };
    // (A kit in another's pack is handed over, as a player drags it across: to whoever disarms the trap, once that is known. Before,
    // it stays where it is: handed to the host first, it went back and forth between the host and the rogue at every trap.)
    if !kit_at_hand(player, host, &trap)? {
        return Ok(None);
    }
    let leave = |player: &mut Player, why: &str| {
        log_info!(LOG, "{trap} is left armed: {why}");
        player.story.loot.traps.left.insert(trap.clone());
        (player.story.loot.traps.going, player.story.loot.traps.hand) = (None, None);
    };
    let d = flat_distance(at, here);
    if d <= STAND_OFF.1 && (at[1] - here[1]).abs() <= SAME_FLOOR && !travel::behind_a_door(player, host, &trap)? {
        let by = hand(player, host, &trap)?;
        if let Some(step) = comes_to(player, host, &by, &trap, at)? {
            return Ok(Some(step));
        }
        let by = player.story.loot.traps.hand.as_ref().map_or(host, |(_, by, _)| by.as_str()).to_string();
        let class = difficulty(player.state.level.as_deref());
        log_info!(LOG, "{by} sets about disarming {trap} ({d:.1} m from the host)");
        player.story.loot.traps.asked = Some((trap.clone(), player.state.cursor, Instant::now()));
        // (In the dice's window on the screen, as a player sees it done.)
        player.bridge.call("RequestActiveRoll", &[json!(by), json!(trap), json!("SkillCheck"), json!("SleightOfHand"), json!(class), json!(0), json!(ROLL)])?;
        return Ok(Some(Step::Acted("disarming a trap".into())));
    }
    match &player.story.loot.traps.going {
        Some((going, since)) if *going == trap => {
            let far = if player.story.loot.traps.in_the_way(&trap) { FAR_WALK } else { WALK_TIME };
            if since.elapsed() > far || travel::walk_up_stalled(player, host, &trap) {
                // (Tried again in a while: a wire behind a locked door was left for good after a second, and walked through once the
                // door was open, 2026-12-16.)
                if player.story.loot.traps.unreached(&trap) {
                    leave(player, "no walk gets to it");
                }
                return Ok(None);
            }
        }
        _ => {
            // (No long way round for one, and none where the map's way ends well short of it.)
            let barring = player.story.loot.traps.in_the_way(&trap);
            if chart::way_there(player, host, here, at)?.is_some_and(|(short, long)| short > STAND_OFF.1 || (reach < f64::MAX && !barring && long > 2.0 * d + 10.0)) {
                // (No way to it from here: let be for a while, or it would be asked after at every step.)
                if barring && player.story.loot.traps.unreached(&trap) {
                    leave(player, "no walk gets to it");
                }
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

/// Whether the party holds a trap disarm toolkit: whoever disarms `trap` holds it (handed it), or, while that is not known yet,
/// anybody does (else the `host` is handed one where the party has it).
fn kit_at_hand(player: &mut Player, host: &str, trap: &str) -> Result<bool, BridgeError> {
    if let Some(by) = player.story.loot.traps.hand.as_ref().filter(|(of, ..)| of == trap).map(|(_, by, _)| by.clone()) {
        return super::lock::fetch(player, KIT, &by);
    }
    for member in crate::play::story::party(player)? {
        if player.bridge.query("GetItemByTemplateInInventory", &[json!(KIT), json!(member), Value::Null])?.is_some() {
            return Ok(true);
        }
    }
    super::lock::fetch(player, KIT, host)
}

/// Who disarms `trap`, the `host` having come to it: whoever of the party about it has the surest hand (Sleight of Hand, the game's
/// own sum), handed the kit where they hold none, where it is much surer than the host's; else the host. (Every trap of 2026-12-18
/// was the host's, at +1 to a roll where Astarion has +14: 22 of 55 rolls lost.)
fn hand(player: &mut Player, host: &str, trap: &str) -> Result<String, BridgeError> {
    if let Some((_, by, _)) = player.story.loot.traps.hand.as_ref().filter(|(of, ..)| of == trap) {
        return Ok(by.clone());
    }
    let mut about = Vec::new();
    for member in crate::play::story::party(player)? {
        if same(&member, host) || player.bridge.distance(&member, trap)?.is_some_and(|d| d <= CALL_FROM) && player.bridge.hitpoints(&member)?.is_some_and(|hp| hp > 0) {
            about.push(member);
        }
    }
    let skill = crate::play::dialog::checks::Check::Skill(crate::play::dialog::checks::Skill::SleightOfHand);
    let (mut by, adds) = crate::play::dialog::checks::best_roller(player, &about, skill, host, SURER)?;
    if !super::lock::fetch(player, KIT, &by)? {
        by = host.to_string();
    }
    if !same(&by, host) {
        log_info!(LOG, "{by} has the surest hand of the party ({adds:+}): called to {trap}");
    }
    player.story.loot.traps.hand = Some((trap.to_string(), by.clone(), Instant::now()));
    Ok(by)
}

/// Has `by`, called to `trap` (lying `at`), come up to it: the step meanwhile, None once they stand in reach of it (or it is the
/// `host`, who does). One who does not come in time is done without: the host disarms it.
fn comes_to(player: &mut Player, host: &str, by: &str, trap: &str, at: Pos) -> Result<Option<Step>, BridgeError> {
    if same(by, host) {
        return Ok(None);
    }
    let there = player.bridge.position(by)?;
    if there.is_some_and(|p| flat_distance(p, at) <= STAND_OFF.1 && (p[1] - at[1]).abs() <= SAME_FLOOR) && !travel::behind_a_door(player, by, trap)? {
        return Ok(None);
    }
    let traps = &mut player.story.loot.traps;
    super::lock::waited_for(&mut traps.hand, &mut traps.awaited, Instant::now());
    let since = player.story.loot.traps.hand.as_ref().map_or_else(Instant::now, |(.., since)| *since);
    if there.is_none() || since.elapsed() >= CALLED.0.div_f64(player.speed.max(1.0)).max(CALLED.1) {
        log_info!(LOG, "{by} does not come to {trap}: the host disarms it");
        player.story.loot.traps.hand = Some((trap.to_string(), host.to_string(), Instant::now()));
        super::lock::fetch(player, KIT, host)?;
        return Ok(None);
    }
    travel::walk_up(player, by, trap, STAND_OFF.0, STAND_OFF.1, "disarm")?;
    Ok(Some(Step::Acted(format!("{by} walks up to a trap to disarm it"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An answer of the game's with `value` as its second argument.
    fn is(value: i64) -> Value {
        json!({ "ok": true, "args": ["x", value] })
    }

    #[test]
    fn a_spotted_wire_at_the_end_of_a_way_bars_it() {
        let wire = "S_SewersGuildTraps_Tripwire_03_b32ff9eb-83fe-4f8b-a0f9-f1f39691f097".to_string();
        let mut traps = Traps { armed: vec![(wire.clone(), [-53.2, 23.0, 789.4])], ..Traps::default() };
        assert_eq!(traps.barring([-57.0, 22.1, 787.5], 6.0), Some(wire.as_str()));
        assert_eq!(traps.barring([-80.0, 22.1, 787.5], 6.0), None, "the way ends elsewhere");
        assert_eq!(traps.barring([-57.0, 31.0, 787.5], 6.0), None, "a floor above");
        traps.left.insert(wire);
        assert_eq!(traps.barring([-57.0, 22.1, 787.5], 6.0), None, "its rolls are lost");
    }

    #[test]
    fn only_a_trap_spotted_armed_and_there_is_gone_after() {
        let at = json!({ "ok": true, "args": ["x", 1.0, 2.0, 3.0] });
        let all: Vec<String> = ["mine", "unspotted", "disarmed", "gone", "gone off"].map(String::from).to_vec();
        let answers: Vec<Value> =
            [(1, 1, 1, 0), (1, 0, 1, 0), (0, 1, 1, 0), (1, 1, 0, 0), (1, 1, 1, 1)].iter().flat_map(|&(armed, seen, there, broken)| [is(armed), is(seen), is(there), at.clone(), is(broken)]).collect();
        let there = |name: &str| vec![(name.to_string(), [1.0, 2.0, 3.0])];
        assert_eq!(sorted(&all, &answers), (there("mine"), there("unspotted")), "the one not spotted is kept off, and not gone after");
        assert_eq!(sorted(&all, &[]), (Vec::new(), Vec::new()), "no answers, no traps");
        let refused = json!({ "ok": false });
        let glyph = ["LOW_CountingHouse_Traps_TeleportGlyph01".to_string()];
        assert_eq!(sorted(&glyph, &[refused.clone(), refused, is(1), at, is(0)]).1.len(), 1, "the game does not say of a glyph whether it is armed");
    }

    #[test]
    fn a_trap_across_the_way_between_two_is_told() {
        let traps = Traps { armed: vec![("S_GasPit".into(), [37.7, 24.0, -986.3]), ("S_TrappedChest".into(), [0.0, 24.0, 0.0])], ..Traps::default() };
        assert!(traps.between([32.8, 24.3, -985.2], [41.75, 24.25, -984.25]), "the vent lies between the host and the one behind it");
        assert!(!traps.between([32.8, 24.3, -985.2], [28.0, 24.3, -985.0]), "both on one side of it");
        assert!(!traps.between([32.8, 34.3, -985.2], [41.75, 34.25, -984.25]), "a floor above it");
        assert!(!traps.between([-3.0, 24.0, 0.0], [3.0, 24.0, 0.0]), "a trapped chest holds nobody back");
        let spikes = Traps { armed: vec![("S_HAG_SpikeTrap_007_x".into(), [0.0; 3])], ..Traps::default() };
        assert!(!spikes.between([-3.0, 0.0, 0.0], [3.0, 0.0, 0.0]), "nor do the wetlands' spikes");
        assert_eq!(spikes.spots().count(), 1, "which the walks go round all the same");
        assert!(spikes.barring([1.0, 0.0, 0.0], 3.0).is_some(), "and one that bars the way is disarmed");
    }

    #[test]
    fn the_walks_keep_off_an_armed_trap_but_not_a_trapped_chest() {
        let traps = Traps { armed: vec![("S_Mine".into(), [0.0, 0.0, 0.0]), ("S_TrappedChest".into(), [10.0, 0.0, 0.0])], ..Traps::default() };
        let spots: Vec<Kept> = traps.spots().collect();
        assert!(spots.contains(&([0.0; 3], BERTHS.0)), "a mine is gone round: {spots:?}");
        assert!(!spots.iter().any(|(s, _)| s[0] > 5.0));
        let unseen = Traps { hidden: vec![("PUZ_GEN_Trap_Mine_A_Hag_A_000_x".into(), [0.0; 3]), ("CONT_GEN_Chest_Heavy_A_000_y".into(), [9.0; 3])], ..Traps::default() };
        assert_eq!(unseen.spots().count(), spots.len(), "kept off though nobody has spotted it");
        assert!(unseen.bites("CONT_GEN_Chest_Heavy_A_000_y") && !unseen.bites("CONT_GEN_Chest_Heavy_A_000_z"), "and its chest is not opened");
    }

    #[test]
    fn a_trap_no_walk_got_to_is_gone_after_again() {
        let mut traps = Traps::default();
        assert!(!traps.unreached("wire") && traps.waits("wire") && !traps.waits("mine"), "let be for a while");
        assert!(!traps.unreached("wire") && !traps.unreached("wire") && traps.unreached("wire"), "and left for good after the fourth time");
    }

    #[test]
    fn a_tripwire_is_kept_off_from_end_to_end() {
        let wire = sets_off("S_LOW_HhuneMausoleum_Tripwire_002_x", "PUZ_GEN_CONST_Tripwire_C_f7fa4fd4", [10.0, 0.0, 10.0], 90.0);
        let (first, last) = (wire[0].0, wire[wire.len() - 1].0);
        assert!((first[2] - 13.1).abs() < 0.01 && (last[2] - 6.9).abs() < 0.01 && (first[0] - 10.0).abs() < 0.01, "turned a quarter, it runs along the map: {wire:?}");
        assert_eq!(sets_off("S_LOW_MurderTribunal_Sewer_Barrels_Tripwire_x", "", [0.0; 3], 0.0).len(), 11, "a wire by barrels is no barrel");
        assert!(sets_off("S_LOW_JaheirasHouse_FireOrb_x", "", [0.0; 3], 0.0).contains(&([0.0; 3], 4.5)), "an orb's glyphs burst wide");
        assert_eq!(sets_off("S_LOW_CountingHouse_VaultGasPit_x", "", [0.0; 3], 0.0), [([0.0; 3], 0.6)], "one walks by a vent");
        assert!(sets_off("S_LOW_SorcerousSundries_RamazithKeyCase_x", "", [0.0; 3], 0.0).is_empty());
    }
}
