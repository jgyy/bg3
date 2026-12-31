//! Traps: every one the party has spotted (mines, tripwires, spikes, gas vents, trapped chests) is disarmed as a player
//! disarms it: the host walks up to it, whoever of the party about it has the surest hand (Sleight of Hand: the rogue) is
//! handed the trap disarm toolkit and comes up too, and rolls against it (the game's own dice), and the trap is safe when the
//! roll succeeds. Until then the walks keep off it. One the party has not spotted is
//! not disarmed (nobody sees it), and is kept off all the same, as by a player who has read up on the place: the walks go round what
//! sets it off, and a trapped chest stays shut. What sets each kind off, and how far it reaches, is the game's own data (the tripwires'
//! and plates' bounds, a glyph's burst) and the wiki's (bg3.wiki/wiki/Trap).

mod slip;

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::travel;
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::map::classes::{of_trap, Class};
use crate::map::route::Kept;
use crate::play::combat::kit::spend;
use crate::play::dialog::checks::{best_roller, modifier, Check, Skill};
use crate::play::story::chart;
use crate::play::story::walkthrough::urge::Lead;
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.traps");

/// What the disarm toolkit is made from (the game spells it so).
pub(crate) const KIT: &str = "TOOL_GEN_Disam_Toolkit_A_22c74b5e-bef2-41b1-b9ed-f4acc766d4ee";
/// The name the roll's answer comes by (`RollResult`).
const ROLL: &str = "bg3bot_disarm";
/// How near the host a spotted trap is disarmed as the party goes by on the story's business, and while it is out exploring or hunting, in metres: what lies beside its very way. A trap pays
/// nothing, and the ways go round every one that is known. (Those a check had shown were gone up to from 25 m off, as all that is found is made use of: six gas vents of the chapel's trap room,
/// one after another, took 45 seconds on the way to a fight, 2026-12-30. "just tweak any inefficiency via code and faster level up", the user, that day.)
const REACHES: (f64, f64) = (5.0, 6.0);
/// How far apart in height a trap is still on the host's floor.
const SAME_FLOOR: f64 = 4.0;
/// How far above or below the host a trap is that it goes to in passing: on its floor, not at the bottom of a ditch beside it. (The host jumped three metres down
/// into the sewers' drained basin after a gas vent it had no business with, the others could not follow, and the party stood apart, calling one
/// another, before the Bhaalists' fight, 2026-12-22.)
const IN_PASSING: f64 = 1.5;
/// How near the host walks up to a trap, and how near it may be to reach it: never onto it.
const STAND_OFF: (f64, f64) = (3.0, 4.0);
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
const WAITED_AT: f64 = 20.0;
/// How near one lies to be disarmed by a party grown to the last level: in its very way.
const IN_THE_WAY: f64 = 3.0;
/// How often the traps are looked at (spotted, armed).
const LOOK_EVERY: Duration = Duration::from_secs(3);
/// How many objects are asked about in one request.
const CHUNK: usize = 2400;
/// How long a step asks the level's objects about before it goes on with the rest on a later step.
const SWEEP_SLICE: Duration = Duration::from_millis(300);
/// How many rolls a trap is given before it is left (and kept off): one, as the game gives.
const TRIES: u32 = 1;
/// How long a roll asked for is waited on: its answer came within four to nine seconds, thirty times over. (A blessing cast in the midst of one called the dice off, and the host stood by a
/// mine for the twenty seconds this was, 2026-12-31.)
const ANSWER: Duration = Duration::from_secs(12);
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

/// The walk to beside a trap that throws whoever stands before it.
#[derive(Debug, Clone)]
struct Beside {
    /// the trap
    trap: String,
    /// where the host is to stand (none, where no walk leads to such a spot from where it is)
    spot: Option<Pos>,
    /// since when it is walked to
    since: Instant,
    /// when the host was last ordered there
    ordered: Option<Instant>,
}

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
    /// the trap whoever failed to disarm it sets off now, and since when
    slipped: Option<(String, Instant)>,
    /// the roll in the air: the trap, the newest event when it was asked for, and when
    asked: Option<(String, i64, Instant)>,
    /// who disarms the trap the host came to, and since when they were called to it
    hand: Option<(String, String, Instant)>,
    /// when that one, called and not there yet, was last waited for
    awaited: Option<Instant>,
    /// the walk to beside a trap that throws whoever stands before it
    beside: Option<Beside>,
    /// the trap the party comes together for before it is walked to, and since when
    gathering: Option<(String, Instant)>,
    /// when the others were last sent out of such a trap's blast
    sheltered: Option<Instant>,
}

/// How near the host a spotted trap is disarmed by the party of `lead` as it goes by, or while it is out exploring or hunting (`afield`).
pub(super) fn reach(afield: bool, lead: Lead) -> f64 {
    match (lead.grown_up(), afield) {
        (true, _) => IN_THE_WAY,
        (_, true) => REACHES.1,
        _ => REACHES.0,
    }
}

/// The same where the others may be held back by one: see [`WAITED_AT`].
pub(crate) fn waited_at(lead: Lead) -> f64 {
    if lead.grown_up() {
        IN_THE_WAY
    } else {
        WAITED_AT
    }
}

impl Traps {
    /// Whether a roll against a trap is in the air.
    pub(super) fn rolling(&self) -> bool {
        self.asked.is_some()
    }

    /// The spots the walks keep off: what sets off each armed trap, spotted or not (not a trapped chest, which is walked up to and
    /// opened once it is safe).
    pub(crate) fn spots(&self) -> impl Iterator<Item = Kept> + '_ {
        self.armed.iter().chain(&self.hidden).flat_map(|trap| self.set_off_by(trap))
    }

    /// What sets off the trap `name` that stands at `at`.
    fn set_off_by(&self, (name, at): &(String, Pos)) -> Vec<Kept> {
        let (template, yaw) = self.shapes.get(name).map_or(("", 0.0), |(template, yaw)| (template.as_str(), *yaw));
        sets_off(name, template, *at, yaw)
    }

    /// The spots of the spotted traps that are gone up to and disarmed where one bars the way (see [`Traps::barring`]).
    pub(crate) fn to_be_disarmed(&self) -> impl Iterator<Item = Kept> + '_ {
        self.armed.iter().filter(|(name, _)| self.can_be_undone(name)).flat_map(|trap| self.set_off_by(trap))
    }

    /// Whether the party goes up to `trap` to disarm it: none it lets be, lost its rolls against, or found no walk to a moment ago.
    fn can_be_undone(&self, trap: &str) -> bool {
        !let_be(trap) && !self.left.contains(trap) && !self.waits(trap)
    }

    /// The spotted, armed trap that bars a way ending at `end`, by what sets it off lying within `near` metres of there on that floor: one the party can
    /// go up to and disarm (none it let be, or lost its rolls against).
    pub(crate) fn barring(&self, end: Pos, near: f64) -> Option<&str> {
        let bars = |trap: &&(String, Pos)| self.can_be_undone(&trap.0) && self.set_off_by(trap).iter().any(|(spot, _)| flat_distance(*spot, end) <= near && (spot[1] - end[1]).abs() <= SAME_FLOOR);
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

    /// Whether the host, at `here`, is all but at the trap it walks up to: that is made safe before anything else is turned to. (Four metres from a mine of the Zhentarim's the party went for a
    /// chest 36 m off, came back for the mine with the chest's door just opened, and went to the chest again, 2026-12-30.)
    pub(super) fn nearly_at(&self, here: Pos) -> bool {
        let near = |going: &str| self.armed.iter().any(|(name, at)| name == going && flat_distance(*at, here) <= REACHES.0 && (at[1] - here[1]).abs() <= SAME_FLOOR);
        self.going.as_ref().is_some_and(|(going, since)| since.elapsed() < WALK_TIME && !self.left.contains(going) && near(going))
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

    /// Whether the trap `id` was tried to be undone and is let be now.
    pub(super) fn is_let_be(&self, id: &str) -> bool {
        self.left.iter().any(|left| same(left, id))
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
        found.retain(|id| !FIRED.iter().any(|start| id.starts_with(start)));
        log_info!(LOG, "{level}: {} traps", found.len());
        player.story.loot.traps.shapes = shapes(player, &found)?;
        player.story.loot.traps.all = Some((level, found));
    }
    let Some((_, all)) = player.story.loot.traps.all.clone() else { return Ok(()) };
    let args = |query: &str, id: &str| if query == "GetPosition" { json!([id, null, null, null]) } else { json!([id, null]) };
    let queries = ["IsTrapArmed", "IsTrapDiscovered", "IsOnStage", "GetPosition", "IsDestroyed"];
    let asks: Vec<Value> = all.iter().flat_map(|id| queries.map(|query| json!({ "query": query, "args": args(query, id) }))).collect();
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
/// The Soft-Step trial's, in a maze of sliding walls: gone up to before the trial was begun, one led the party in between two of them, and it was shut in (2026-12-29).
/// And the false buttons and trapped books of the Silent Library, which bite whoever uses them and nobody else: five were made safe one by one, forty seconds of it, with nothing in them (2026-12-29).
const LET_BE: [&str; 10] = [
    "S_Hatchery_",
    "S_Gaspit_GithPheomone",
    "S_CRE_Hatchery",
    "S_CRE_PUZ_Trap_TeleportGlyph_Hatchery",
    "S_WYR_PUZ_Gortash",
    "PUZ_Trap_Gortash",
    "S_LOW_BasiliskGate_FlorrickExecution",
    "S_SHA_LightTrial",
    "S_SHA_SilentLibrary_FalseButton",
    "S_SHA_SilentLibrary_TrappedBooks",
];

/// What a tripwire sets off and nothing else does (by the start of their names): no trap to the bot, as the wire is one. The rockets in Arfur Gregorio's cellar:
/// fourteen were disarmed one after the other with its three wires cut already, five seconds and now and then a kit for each (2026-12-27). And the turrets and gas pits of the
/// Thorm mausoleum, which its six plates set off (`DB_SHA_Mausoleum_Turrets`): a minute went over them one by one, the doors opening by three buttons anyway (2026-12-29).
/// Then the fire pits of the Gauntlet's first hall, dead for good once its rings are stilled (`DB_SHA_Crypt_BlockFireTrap`): the best part of another minute.
const FIRED: [&str; 4] = ["S_WYR_MerchantBasementTrap_Explosive", "S_SHA_MausoleumTurret", "S_SHA_Mausoleum_GasPit", "S_SHA_Crypt_FireGasPit"];

/// Traps that lie by the dozen in open ground and do next to nothing (by the start of their names): gone round, disarmed only where one bars the way, and
/// nobody is held back by them. The spikes in the hag's wetlands, two points of damage at a tread: twelve were gone up to one after the other, five to
/// nineteen metres apart, with twenty rolls, two short rests and two and a half minutes, and some stood armed again a moment after (2026-12-23). The goblins'
/// mines before their checkpoint: six in a row took fifty seconds and a kit, for nothing (2026-12-28).
const GONE_ROUND: [&str; 2] = ["S_HAG_SpikeTrap", "S_GOB_Checkpoint_Mine"];

/// Traps that throw whoever stands before them metres off, by the brink of a chasm (by the start of their names): gone up to from beside, out of their blast, and disarmed before anybody walks
/// on past them. The Dawnbreakers of the corridor to the Blood of Lathander: one blew Wyll off the ledge he was to shoot from, and to his death, 2026-12-25: "wyll died fix it" (the user).
const HURLING: [&str; 1] = ["S_CRE_PulseTrap_Turret"];
/// The blast of one of [`HURLING`]: how far behind the trap its cone begins, in metres, and half the cone's angle with a berth, in degrees ("Zone_CRE_PulseTrap_Blast": a cone of 100 degrees,
/// begun three metres back, and whoever fails a save of 18 is thrown eight metres).
const BLAST: (f64, f64) = (3.0, 58.0);
/// How near one of [`HURLING`] the host is for it to be seen to, and how long the walk to beside it may be, in metres.
const SEEN_TO_FROM: (f64, f64) = (14.0, 20.0);
/// How near one of [`HURLING`] nobody stands to disarm it, and how often the host is ordered on to beside it, in the game's time.
const BESIDE_IT: (f64, Duration) = (2.0, Duration::from_millis(1500));

/// Whether the trap is one of [`HURLING`].
pub(in crate::play::story) fn hurls(trap: &str) -> bool {
    HURLING.iter().any(|start| trap.starts_with(start))
}

/// How many kits one of [`HURLING`] is given: there is no way round it, and left armed it throws somebody into the chasm.
const HURLED_TRIES: u32 = 3;

/// How many rolls `trap` is given before it is left.
fn tries_of(trap: &str) -> u32 {
    if hurls(trap) {
        HURLED_TRIES
    } else {
        TRIES
    }
}

/// Whether one who stands at `p` is before the trap at `at`, turned `yaw` degrees, and thrown by its blast.
fn blasted(p: Pos, at: Pos, yaw: f64) -> bool {
    let (sin, cos) = yaw.to_radians().sin_cos();
    let (east, north) = (p[0] - at[0], p[2] - at[2]);
    // (Turned by nothing it looks to the south.)
    let (ahead, aside) = (-east * sin - north * cos + BLAST.0, (east * cos - north * sin).abs());
    ahead > 0.0 && aside.atan2(ahead).to_degrees() <= BLAST.1
}

/// Sees to the nearest of [`HURLING`], whatever the party is about, however near the brink and on whose ever ground: the host walks to beside it and disarms it from there. The step, or None while
/// none is near. (Left to [`disarm`], none was touched: they stand on what was the githyanki's guarded ground, and by a chasm.)
pub(crate) fn hurling(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.story.loot.traps.asked.as_ref().is_some_and(|(trap, ..)| hurls(trap)) {
        let rolled_at = player.story.loot.traps.asked.as_ref().map(|(trap, ..)| trap.clone()).unwrap_or_default();
        if let Some(step) = answered(player, host)? {
            shelter(player, host, &rolled_at)?;
            return Ok(Some(step));
        }
    }
    let traps = &player.story.loot.traps;
    let armed: Vec<(String, Pos)> = traps.armed.iter().filter(|(name, _)| hurls(name) && !traps.waits(name) && traps.tries.get(name).is_none_or(|lost| *lost < tries_of(name))).cloned().collect();
    if armed.is_empty() {
        return Ok(None);
    }
    let Some(here) = player.bridge.position(host)? else { return Ok(None) };
    let near = armed.into_iter().filter(|(_, at)| flat_distance(*at, here) <= SEEN_TO_FROM.0 && (at[1] - here[1]).abs() <= SAME_FLOOR);
    let Some((trap, at)) = near.min_by(|a, b| flat_distance(a.1, here).total_cmp(&flat_distance(b.1, here))) else { return Ok(None) };
    let yaw = player.story.loot.traps.shapes.get(&trap).map_or(0.0, |(_, yaw)| *yaw);
    let beside = |p: Pos| (BESIDE_IT.0..=STAND_OFF.1).contains(&flat_distance(p, at)) && (p[1] - at[1]).abs() <= IN_PASSING && !blasted(p, at, yaw);
    // (With all of the party on this side first: the host went to the second Dawnbreaker with the others behind a gap yet, the surest hand among them, threw at +1, and Gale and Astarion were
    // thrown into the chasm, one after the other, a load of the game and the whole corridor each time, 2026-12-29.)
    if !beside(here) && !blasted(here, at, yaw) && !travel::strays(player, host, GATHERED.0, true)?.is_empty() {
        let since = match player.story.loot.traps.gathering.as_ref().filter(|(of, _)| *of == trap) {
            Some((_, since)) => since.elapsed(),
            None => {
                log_info!(LOG, "{trap} throws whoever walks by into the chasm: the party comes together before it is seen to");
                player.story.loot.traps.gathering = Some((trap.clone(), Instant::now()));
                Duration::ZERO
            }
        };
        if since < GATHERED.1 {
            travel::regroup(player, host)?;
            return Ok(Some(Step::Waited("the party comes together before a trap".into())));
        }
    }
    if beside(here) {
        let class = class(player, &trap);
        if class.beyond() {
            log_info!(LOG, "{trap} is left armed: no kit disarms it");
            player.story.loot.traps.tries.insert(trap, HURLED_TRIES);
            return Ok(None);
        }
        if !super::lock::fetch(player, KIT, host)? {
            log_info!(LOG, "{trap} is let be for a while: nobody holds a kit to disarm it with");
            player.story.loot.traps.unreached(&trap);
            return Ok(None);
        }
        let mut by = hand(player, host, &trap)?;
        player.bridge.stand_still(host)?;
        // (Not while the others stand in its blast: the roll takes a few seconds, and the trap fires in them.)
        let waited = player.story.loot.traps.beside.as_ref().filter(|b| b.trap == trap).map_or(Duration::ZERO, |b| b.since.elapsed());
        if shelter(player, host, &trap)? && waited < SHELTERED_IN {
            return Ok(Some(Step::Acted("the others step out of a trap's blast".into())));
        }
        // (The surest hand does it, from beside it as well: the second Dawnbreaker was the host's to disarm, at +1, with Astarion four metres off, and it threw Gale into the chasm, 2026-12-29.)
        if !same(&by, host) && !player.bridge.position(&by)?.is_some_and(beside) {
            if let Some(step) = steps_beside(player, &by, host, &trap, &beside)? {
                return Ok(Some(step));
            }
            by = host.to_string();
            super::lock::fetch(player, KIT, host)?;
        }
        log_info!(LOG, "{by} sets about disarming {trap} from beside it ({:.1} m)", flat_distance(at, here));
        player.story.loot.traps.hand = Some((trap.clone(), by.clone(), Instant::now()));
        player.story.loot.traps.asked = Some((trap.clone(), player.state.cursor, Instant::now()));
        player.bridge.call("RequestActiveRoll", &[json!(by), json!(trap), json!("SkillCheck"), json!("SleightOfHand"), json!(class.id()), json!(0), json!(ROLL)])?;
        return Ok(Some(Step::Acted("disarming a trap from beside it".into())));
    }
    let known = player.story.loot.traps.beside.clone().filter(|b| b.trap == trap && b.since.elapsed() < if b.spot.is_some() { WALK_TIME } else { LOOK_EVERY });
    let going = match known {
        Some(going) => going,
        None => {
            // (One that was walked to for so long is not got at.)
            if player.story.loot.traps.beside.take().is_some_and(|b| b.trap == trap && b.spot.is_some()) {
                log_info!(LOG, "no walk gets the host beside {trap}: let be for a while");
                player.story.loot.traps.unreached(&trap);
                return Ok(None);
            }
            let spots: Vec<Pos> = chart::ground_about(player, at, STAND_OFF.1 + 1.0, 0.5).into_iter().filter(|spot| beside(*spot)).collect();
            let shut = travel::behind_a_door(player, host, &trap)?;
            let ways = if shut { Vec::new() } else { chart::walks_to(player, host, here, &spots)?.unwrap_or_default() };
            let best = spots.iter().zip(ways).filter_map(|(spot, way)| way.map(|way| (way, *spot))).min_by(|a, b| a.0.total_cmp(&b.0));
            match best {
                Some((way, spot)) if way <= SEEN_TO_FROM.1 => {
                    log_info!(LOG, "{trap} throws whoever walks by into the chasm: the host walks {way:.0} m to beside it, at [{:.1}, {:.1}, {:.1}], to disarm it", spot[0], spot[1], spot[2]);
                }
                _ => log_info!(LOG, "{trap} is not seen to from here: {} spots beside it, the nearest {:?} m off, behind a door: {shut}", spots.len(), best.map(|(way, _)| way.round())),
            }
            Beside { trap: trap.clone(), spot: best.filter(|(way, _)| *way <= SEEN_TO_FROM.1).map(|(_, spot)| spot), since: Instant::now(), ordered: None }
        }
    };
    let spot = going.spot;
    let due = going.ordered.is_none_or(|t| t.elapsed() >= BESIDE_IT.1.div_f64(player.speed.max(1.0)));
    player.story.loot.traps.beside = Some(Beside { ordered: if due { Some(Instant::now()) } else { going.ordered }, ..going });
    let Some(spot) = spot else { return Ok(None) };
    // (Whoever is thrown over the brink all the same costs no long way back: the game is saved before the trap is come near to, with the party together and out of its blast.)
    if due && player.saved_at.is_none_or(|t| t.elapsed() >= SAVED_BEFORE) && flat_distance(here, at) > SAVED_FROM && travel::strays(player, host, SAVED_FROM, true)?.is_empty() {
        log_info!(LOG, "saving the game (quicksave) before {trap}");
        player.save()?;
    }
    if due {
        travel::walk_to(player, host, spot, "bg3bot_walk")?;
    }
    shelter(player, host, &trap)?;
    Ok(Some(Step::Acted("walking to beside a trap".into())))
}

/// Has `by`, called to a trap that throws whoever stands before it, walk to a spot `beside` it, clear of the `host` there: the step meanwhile, or None where they do not come in [`SHELTERED_IN`],
/// or no walk leads there.
fn steps_beside(player: &mut Player, by: &str, host: &str, trap: &str, beside: &dyn Fn(Pos) -> bool) -> Result<Option<Step>, BridgeError> {
    let since = player.story.loot.traps.hand.as_ref().map_or(Duration::ZERO, |(.., since)| since.elapsed());
    let (Some(at), Some(stands), Some(taken)) = (player.bridge.position(trap)?, player.bridge.position(by)?, player.bridge.position(host)?) else { return Ok(None) };
    if since >= SHELTERED_IN {
        log_info!(LOG, "{by} does not come to beside {trap}: the host disarms it");
        return Ok(None);
    }
    if player.story.loot.traps.sheltered.is_some_and(|t| t.elapsed() < BESIDE_IT.1.div_f64(player.speed.max(1.0))) {
        return Ok(Some(Step::Waited(format!("{by} comes to beside a trap"))));
    }
    let spots: Vec<Pos> = chart::ground_about(player, at, STAND_OFF.1 + 1.0, 0.5).into_iter().filter(|spot| beside(*spot) && flat_distance(*spot, taken) >= APART).collect();
    let ways = chart::walks_to(player, by, stands, &spots)?.unwrap_or_default();
    let nearest = spots.iter().zip(ways).filter_map(|(spot, way)| way.filter(|way| *way <= SEEN_TO_FROM.1).map(|way| (way, *spot))).min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((way, spot)) = nearest else { return Ok(None) };
    log_info!(LOG, "{by} walks {way:.0} m to beside {trap}, at [{:.1}, {:.1}, {:.1}], to disarm it", spot[0], spot[1], spot[2]);
    player.story.loot.traps.sheltered = Some(Instant::now());
    travel::walk_to(player, by, spot, "bg3bot_disarm")?;
    Ok(Some(Step::Acted(format!("{by} walks to beside a trap to disarm it"))))
}

/// How near the host the others are to be before such a trap is gone to, in metres, and how long that is waited for.
const GATHERED: (f64, Duration) = (7.0, Duration::from_secs(25));
/// How long the host, beside a trap that throws whoever stands before it, waits at the most for the others to be out of its blast.
const SHELTERED_IN: Duration = Duration::from_secs(15);
/// How far about such a trap those who come along are looked after, and how far from it the spots are they are sent to, in metres.
const SHELTERED: (f64, f64) = (20.0, 9.0);
/// How old the last save is for another to be made before such a trap, and how far from it that is made, in metres.
const SAVED_BEFORE: Duration = Duration::from_secs(60);
/// (See [`SAVED_BEFORE`].)
const SAVED_FROM: f64 = 9.0;

/// Sends whoever of the party but the `host` stands in the blast of `trap` to the nearest spot out of it, each to one of their own. Whether anybody stands in it still. (Karlach was beside the
/// first Dawnbreaker, the dice in the air, as it threw Lae'zel, who had followed her into the room, into the chasm, 2026-12-25.)
fn shelter(player: &mut Player, host: &str, trap: &str) -> Result<bool, BridgeError> {
    let Some(at) = player.bridge.position(trap)? else { return Ok(false) };
    let yaw = player.story.loot.traps.shapes.get(trap).map_or(0.0, |(_, yaw)| *yaw);
    let (mut exposed, mut taken) = (Vec::new(), Vec::new());
    for member in crate::play::story::party(player)? {
        let Some(stands) = player.bridge.position(&member)? else { continue };
        if !same(&member, host) && flat_distance(stands, at) <= SHELTERED.0 && (stands[1] - at[1]).abs() <= SAME_FLOOR && blasted(stands, at, yaw) && !chart::mid_jump(player, &member) {
            exposed.push((member, stands));
        } else {
            taken.push(stands);
        }
    }
    if exposed.is_empty() || player.story.loot.traps.sheltered.is_some_and(|t| t.elapsed() < BESIDE_IT.1.div_f64(player.speed.max(1.0))) {
        return Ok(!exposed.is_empty());
    }
    player.story.loot.traps.sheltered = Some(Instant::now());
    let spots: Vec<Pos> = chart::ground_about(player, at, SHELTERED.1, 0.5).into_iter().filter(|p| flat_distance(*p, at) >= BESIDE_IT.0 && !blasted(*p, at, yaw)).collect();
    for (member, stands) in &exposed {
        let free: Vec<Pos> = spots.iter().filter(|p| taken.iter().all(|t: &Pos| flat_distance(*t, **p) >= APART)).copied().collect();
        let ways = chart::walks_to(player, member, *stands, &free)?.unwrap_or_default();
        let nearest = free.iter().zip(ways).filter_map(|(spot, way)| way.filter(|way| *way <= SEEN_TO_FROM.1).map(|way| (way, *spot))).min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((way, spot)) = nearest else { continue };
        log_info!(LOG, "{member} steps out of the blast of {trap}: {way:.0} m, to [{:.1}, {:.1}, {:.1}]", spot[0], spot[1], spot[2]);
        taken.push(spot);
        travel::walk_to(player, member, spot, "bg3bot_stand")?;
    }
    Ok(true)
}

/// How far apart those stand who are sent out of a blast, in metres.
const APART: f64 = 1.0;

/// Whether the trap is one of [`GONE_ROUND`].
fn gone_round(trap: &str) -> bool {
    GONE_ROUND.iter().any(|start| trap.starts_with(start))
}

/// Whether the trap is one of [`LET_BE`].
pub(super) fn let_be(trap: &str) -> bool {
    LET_BE.iter().any(|start| trap.starts_with(start))
}

/// How hard `trap` is to disarm, as the level or its template says.
fn class(player: &Player, trap: &str) -> Class {
    let level = player.state.level.as_deref();
    let template = player.story.loot.traps.shapes.get(trap).map_or("", |(template, _)| template.as_str());
    of_trap(level.and_then(|level| player.travel.chart.maps.peek(level)).as_deref(), trap, template)
}

/// Takes in the answer to the roll in the air: Some while it is waited for.
fn answered(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if let Some(step) = slip::goes_off(player)? {
        return Ok(Some(step));
    }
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
            let lost = *lost;
            // (The kit breaks on a failure, as it does in the game's own disarming.)
            if answer.is_some() {
                spend(player, &who, KIT)?;
            }
            log_info!(LOG, "{who} failed to disarm {trap}, and the kit broke on it: it goes off");
            if answer.is_some() {
                slip::sets_off(player, &who, &trap)?;
            }
            if lost >= tries_of(&trap) {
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
                && player.story.loot.traps.tries.get(name).is_none_or(|lost| *lost < tries_of(name))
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
        let near = flat_distance(*at, here) <= reach && (reach == f64::MAX || (at[1] - here[1]).abs() <= IN_PASSING);
        !let_be(name) && !gone_round(name) && !traps.left.contains(name) && !traps.waits(name) && near && !travel::ladder::left_behind(player, *at)
    };
    // (The one walked to stays the one: the nearest changes as the walk goes. But not from beside a container the party has gone to meanwhile, see [`Traps::nearly_at`].)
    let elsewhere = |at: Pos| player.story.loot.foraging.is_some() && flat_distance(at, here) > reach;
    let kept = traps.going.as_ref().and_then(|(going, _)| traps.armed.iter().find(|t| t.0 == *going && !traps.left.contains(going) && !elsewhere(t.1)));
    let barring = traps.armed.iter().find(|(name, _)| traps.in_the_way(name) && !traps.left.contains(name) && !traps.waits(name));
    let nearest = kept.or(barring).or_else(|| traps.armed.iter().filter(open).min_by(|a, b| flat_distance(a.1, here).total_cmp(&flat_distance(b.1, here))));
    let Some((trap, at)) = nearest.cloned() else { return Ok(None) };
    let class = class(player, &trap);
    if class.beyond() {
        log_info!(LOG, "{trap} is left armed: no kit disarms it");
        player.story.loot.traps.left.insert(trap);
        (player.story.loot.traps.going, player.story.loot.traps.hand) = (None, None);
        return Ok(None);
    }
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
        let adds = modifier(player, &by, SLEIGHT)?.unwrap_or(0);
        if hopeless(class.dc, adds) {
            leave(player, &format!("a throw of {} is asked of the surest hand about, {by}'s", class.dc - adds));
            return Ok(None);
        }
        log_info!(LOG, "{by} sets about disarming {trap} (difficulty {}, {d:.1} m from the host)", class.dc);
        player.story.loot.traps.asked = Some((trap.clone(), player.state.cursor, Instant::now()));
        // (In the dice's window on the screen, as a player sees it done.)
        player.bridge.call("RequestActiveRoll", &[json!(by), json!(trap), json!("SkillCheck"), json!("SleightOfHand"), json!(class.id()), json!(0), json!(ROLL)])?;
        return Ok(Some(Step::Acted("disarming a trap".into())));
    }
    match &player.story.loot.traps.going {
        Some((going, since)) if *going == trap => {
            let far = if player.story.loot.traps.in_the_way(&trap) { FAR_WALK } else { WALK_TIME };
            if since.elapsed() > far || travel::in_vain(player, host, &trap) {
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

/// What a trap is disarmed with.
const SLEIGHT: Check = Check::Skill(Skill::SleightOfHand);
/// The highest throw of the die a disarming is tried for: one throw in four does it.
const LAST_HOPE: i64 = 16;

/// Whether a trap of the difficulty `dc` is left as it is by one who adds `adds`: the throw is as good as lost, and the kit with it. (Shadowheart, at +1, tried two gas pits of the hag's lair
/// at 30, ten seconds and a kit for each, 2026-12-29.)
fn hopeless(dc: i64, adds: i64) -> bool {
    dc - adds > LAST_HOPE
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
    let (mut by, adds) = best_roller(player, &about, SLEIGHT, host, SURER)?;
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
    fn a_throw_as_good_as_lost_is_not_made() {
        assert!(hopeless(30, 1), "Shadowheart at the hag's gas pits");
        assert!(!hopeless(30, 14) && !hopeless(10, 1), "Astarion there, and anybody at a mine");
    }

    #[test]
    fn one_beside_a_dawnbreaker_or_behind_it_is_not_blasted() {
        // (The second in the corridor to the Blood of Lathander, and where Wyll and Lae'zel stood when it threw them.)
        let at = [1112.7, -2.3, -784.8];
        assert!(blasted([1112.2, -2.3, -779.5], at, 180.0) && blasted([1114.8, -2.1, -776.8], at, 180.0), "before it");
        assert!(!blasted([1116.25, -1.9, -786.75], at, 180.0), "on the rocks beside it");
        assert!(!blasted([1112.7, -2.3, -788.0], at, 180.0), "behind it");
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
    fn a_trap_all_but_reached_is_done_before_another_errand() {
        let mut traps = Traps { armed: vec![("S_Mine".into(), [0.0; 3])], going: Some(("S_Mine".into(), Instant::now())), ..Traps::default() };
        assert!(traps.nearly_at([4.0, 0.0, 0.0]) && !traps.nearly_at([9.0, 0.0, 0.0]) && !traps.nearly_at([4.0, 9.0, 0.0]));
        traps.left.insert("S_Mine".into());
        assert!(!traps.nearly_at([4.0, 0.0, 0.0]), "its rolls are lost");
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
