//! Locks: a locked door or container that stands between the party and where it means to go, or holds what it lives
//! on, is picked as a player picks it: whoever of the party has the surest hand rolls Sleight of Hand against the
//! lock (the game's own dice, in their window on the screen as a player sees them: an active check, asked of the story as
//! its own scripts ask for one), and the lock is open when
//! the roll succeeds (a failed one is tried again, a few times). Only where nobody could see it done (lockpicking seen
//! is a crime: the game's `Lockpicking` crime is noticed by whoever can see from within 20 m, or hear from within 6,
//! and what a crime sets off is a town against the party), or where the lock is nobody's, which is no crime before any
//! eyes. Those about who have their backs to the lock see nothing of one who hides, as a player knows: behind them it is picked
//! crouched. A container that belongs to somebody is not picked at all.
//!
//! A door that gives way to blows is not picked at all where nobody sees it: the whole party breaks it down ([`batter`]). Blows seen are
//! a crime against anybody's door, nobody's too, where a lock picked is none against nobody's: before eyes it is picked.
//!
//! (The game's own picking is a click on the lock that the story's calls cannot make: `Use` on a locked thing only
//! tells the story it was used locked, `GLO_UsedLockedItem`. The roll and the unlocking are what it comes to.)

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::keys;
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::map::classes::{of_lock, Class};
use crate::play::combat::kit::spend;
use crate::play::dialog::checks;
use crate::play::story::{travel, RANGED_CANTRIPS};
use crate::play::{story, Player, Step};
use crate::{log_debug, log_info};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.lock");

/// What the party's thieves' tools are made from (the kit the game's own lockpicking asks for).
pub(crate) const KIT: &str = "OBJ_Kit_ThievesTools_e32a200c-5b63-414d-ae57-00e7b38f125b";
/// The name the roll's answer comes by (`RollResult`).
pub(crate) const ROLL: &str = "bg3bot_pick";
/// The skill rolled.
const SKILL: &str = "SleightOfHand";
/// How long a locked container somebody could see picked is left before it is asked about again.
pub(crate) const DEFER: Duration = Duration::from_secs(180);
/// How far from a lock somebody who is alive and not of the party may be a witness, in metres (the crime is seen from 20, and a little more is kept: they walk).
pub(crate) const WITNESS: f64 = 26.0;
/// How near somebody hears a lock picked whether or not they see it, in metres.
const HEARD: f64 = 6.0;
/// How many questions are asked about each character who may be a witness.
const WITNESS_ASKS: usize = 7;
/// How far to the side of the way they face somebody is taken to see one who hides, as the cosine of the angle: all before them, and a little behind the line of their shoulders (the game's own cone is the narrower).
const ASIDE: f64 = -0.2;
/// How soon one who is told to hide is seen hidden.
const HIDES_WITHIN: Duration = Duration::from_secs(2);
/// How long after that hiding is not tried again for the same lock.
const HIDES_AGAIN: Duration = Duration::from_secs(60);
/// The tag of the animals: they tell nobody.
const BEAST: &str = "BEAST_890b5a2a-e773-48df-b191-c887d87bec16";
/// How many times a lock is tried before it is left (a roll may fail), and how many by whoever is alone at it, with nobody to call and no way back to it.
const TRIES: (u32, u32) = (6, 14);
/// How hard a lock is that the party's spells are cast for.
const HARD: i64 = 20;
/// How long between two tries, in the game's time (the roll's window is gone by then).
const BETWEEN: Duration = Duration::from_secs(1);
/// The least of that in the bot's own time.
const LEAST_BETWEEN: Duration = Duration::from_millis(250);
/// How long a roll is waited on before it counts as lost.
const ANSWER: Duration = Duration::from_secs(20);
/// How long a set of tools handed over is waited for to turn up in the new pack.
const HANDING: Duration = Duration::from_secs(4);

/// How far from a lock one of the party may stand to be called to it, and how near it is picked from, in metres.
const HAND: (f64, f64) = (20.0, 3.5);
/// How much surer than the host's another's hand must be for them to be called to a lock.
const SURER: i64 = 3;
/// How long one called to a lock is waited for, in the game's time, before the host picks it itself.
const CALLED: Duration = Duration::from_secs(20);
/// How long between two looks at somebody waited for is the longest that counts to their time (a second and a half goes by between two of them where the walk is begun anew each time).
const BETWEEN_LOOKS: Duration = Duration::from_secs(3);
/// How long whoever was found to pick a lock is kept to for it.
const HAND_KEPT: Duration = Duration::from_secs(60);

/// How the picking of a lock stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Picked {
    /// the lock is open (it was never shut, or it has been opened)
    Open,
    /// a try is under way: to be asked again
    Underway,
    /// it is not picked, and why
    No(&'static str),
}

/// One lock's tries.
#[derive(Debug, Clone, Copy)]
struct Tries {
    /// how many rolls were asked for
    n: u32,
    /// when the last was asked for
    at: Instant,
    /// the newest event when the roll in the air was asked for (None: none is)
    asked: Option<i64>,
}

/// What the picking of locks remembers.
#[derive(Debug, Clone, Default)]
pub struct Locks {
    /// the tries, by the lock's name
    tries: HashMap<String, Tries>,
    /// the passages whose lock was not to be picked (see [`Locks::may_pick`])
    refused: HashMap<String, Refusal>,
    /// the lock the host was last told to hide for, and when
    hid: Option<(String, Instant)>,
    /// the boards the party stands before while somebody looks that way, and since when
    watched: Option<(String, Instant)>,
    /// who picks the lock under way: the lock, who, and since when
    hand: Option<(String, String, Instant)>,
    /// when that one, called and not there yet, was last waited for
    awaited: Option<Instant>,
    /// who was last seen to look on, and for how long they have stood there
    onlooker: Option<Onlooker>,
    /// the fog the party called up last
    fogged: Option<Fog>,
    /// the doors being broken down: how many volleys each has taken, and its hit points before the first
    battered: HashMap<String, (u32, i64)>,
    /// when a set of tools was last handed from one pack to another (the game moves it a moment later)
    handed: Option<Instant>,
}

/// A fog of the party's own.
#[derive(Debug, Clone)]
struct Fog {
    /// what it was called up over
    over: String,
    /// where that stands
    at: Pos,
    /// when it was called up
    since: Instant,
}

/// A passage whose lock was not to be picked.
#[derive(Debug, Clone, Copy)]
struct Refusal {
    /// when that was found
    at: Instant,
    /// whether it was only that somebody could see it done
    seen: bool,
    /// how many times the party stood before it and was seen so
    stood: u32,
}

/// How long a passage whose lock was not to be picked is left out of the ways.
const PASSAGE_LEFT: Duration = Duration::from_secs(45 * 60);
/// How long one is that somebody could have seen picked: they walk on.
const SEEN_LEFT: Duration = Duration::from_secs(4 * 60);
/// How many times the party is seen before such a lock until it is left for as long as any other.
const SEEN_TIMES: u32 = 4;
/// What [`forbidden`] says where somebody could see a lock picked.
pub(crate) const SEEN: &str = "somebody could see it done";

impl Locks {
    /// Whether `at` lies in a fog of the party's own, the game running at `speed`: the game counts any fog for dangerous ground (it
    /// blinds), and the party stepped out of its own, off the ship it was spread on: one of the four drowned, 2026-12-16.
    pub(crate) fn fog_about(&self, at: Pos, speed: f64) -> bool {
        self.fogged.as_ref().is_some_and(|fog| fog.since.elapsed() < FOG_CLOUD.1.div_f64(speed.max(1.0)) && flat_distance(fog.at, at) < FOG_CLOUD.0)
    }

    /// Whether `what` lies in a fog of the party's own that has spread and holds still, the game running at `speed`.
    pub(crate) fn hidden(&self, what: &str, speed: f64) -> bool {
        let paced = |time: Duration| time.div_f64(speed.max(1.0));
        self.fogged.as_ref().is_some_and(|fog| fog.over == what && (paced(FOG_HOLDS.0)..paced(FOG_HOLDS.1)).contains(&fog.since.elapsed()))
    }

    /// Whether the fog last called up may still be on its way, the game running at `speed`.
    fn gathers(&self, speed: f64) -> bool {
        self.fogged.as_ref().is_some_and(|fog| fog.since.elapsed() < FOG_COMES.div_f64(speed.max(1.0)))
    }

    /// Who was last found to pick the lock of `what`, if anybody was.
    pub(crate) fn picker(&self, what: &str) -> Option<String> {
        self.hand.as_ref().filter(|(lock, _, since)| lock == what && since.elapsed() < HAND_KEPT).map(|(_, by, _)| by.clone())
    }

    /// Whoever was called to a lock is given the whole of their time to come to it from now on. (Counted from the first call, it ran out
    /// while Astarion stood at the lock of Tolna's office waiting for an onlooker to go: a step off after he had cast a darkness over it,
    /// he was done without, and the host was seen, 2026-12-17.)
    fn called_anew(&mut self) {
        if let Some((.., since)) = &mut self.hand {
            *since = Instant::now();
        }
    }

    /// Forgets every lock tried or left: each is to be looked at again.
    pub(crate) fn look_again(&mut self) {
        self.tries.clear();
        self.refused.clear();
        self.battered.clear();
    }

    /// Notes that the lock of the passage `door` was not to be picked, the party standing before it (rolls lost, somebody's,
    /// or only somebody looking: `seen`).
    pub(crate) fn refuse(&mut self, door: &str, seen: bool) {
        let stood = self.refused.get(door).filter(|r| r.seen && seen).map_or(0, |r| r.stood);
        self.refused.insert(door.to_string(), Refusal { at: Instant::now(), seen, stood: stood + 1 });
    }

    /// Notes that somebody can still see the lock of the passage `door`, as looked at from afar.
    pub(crate) fn still_seen(&mut self, door: &str) {
        if let Some(refusal) = self.refused.get_mut(door) {
            refusal.at = Instant::now();
        }
    }

    /// Whether the lock of the passage `door` may be tried: not refused of late.
    pub(crate) fn may_pick(&self, door: &str) -> bool {
        self.refused.get(door).is_none_or(|r| r.at.elapsed() >= if r.seen && r.stood < SEEN_TIMES { SEEN_LEFT } else { PASSAGE_LEFT })
    }

    /// Whether the lock of the passage `door` was left only because somebody could see it picked.
    pub(crate) fn was_seen(&self, door: &str) -> bool {
        self.refused.get(door).is_some_and(|r| r.seen)
    }

    /// How the picking of `what` stands, `gap` being how long between two of `most` tries: Some(true) while a try is waited for or the gap is not out, Some(false) once the tries are used up, None when a try may be made now.
    fn standing(&self, what: &str, gap: Duration, most: u32) -> Option<bool> {
        match self.tries.get(what) {
            Some(t) if t.asked.is_some() || t.at.elapsed() < gap => Some(true),
            Some(t) if t.n >= most => Some(false),
            _ => None,
        }
    }

    /// Whether a lock is being picked: somebody is on the way to it, a roll is in the air, or one failed a moment ago and the tries are not used up.
    pub(in crate::play::story) fn at_work(&self) -> bool {
        self.rolling() || self.awaited.is_some_and(|at| at.elapsed() < BETWEEN_LOOKS) || self.tries.values().any(|t| t.n < TRIES.0 && t.at.elapsed() < HANDING)
    }

    /// Whether a roll for a lock is in the air.
    pub(super) fn rolling(&self) -> bool {
        self.tries.values().any(|t| t.asked.is_some() && t.at.elapsed() < ANSWER)
    }

    /// Notes a roll asked for at `what`, the newest event being `cursor`; how many there have been.
    fn asked_for(&mut self, what: &str, cursor: i64) -> u32 {
        let entry = self.tries.entry(what.to_string()).or_insert(Tries { n: 0, at: Instant::now(), asked: None });
        *entry = Tries { n: entry.n + 1, at: Instant::now(), asked: Some(cursor) };
        entry.n
    }
}

/// How hard the lock of `what` is, as the level says.
pub(super) fn class(player: &Player, what: &str) -> Class {
    let level = player.state.level.as_deref();
    of_lock(level.and_then(|level| player.travel.chart.maps.peek(level)).as_deref(), level, what)
}

/// Whether `who` can pick the lock of `what` at all: it holds thieves' tools, and the lock is one they open.
pub(crate) fn pickable(player: &Player, who: &str, what: &str) -> Result<bool, BridgeError> {
    Ok(!class(player, what).beyond() && equipped(player, who)?)
}

/// Whether `who` holds thieves' tools (a lock is picked by whoever holds them: the host does, or none is picked).
pub(crate) fn equipped(player: &Player, who: &str) -> Result<bool, BridgeError> {
    Ok(player.bridge.query("GetItemByTemplateInInventory", &[json!(KIT), json!(who), Value::Null])?.is_some())
}

/// Whether `to` holds a thing made from `template` (a set of thieves' tools, a trap kit), handed one by whoever of the party carries
/// it where it holds none, as a player drags it from one pack to another. (The set bought by the host went to the surest hand at the
/// first lock, and the host, at the next one alone, had none.)
pub(crate) fn fetch(player: &mut Player, template: &str, to: &str) -> Result<bool, BridgeError> {
    if player.bridge.query("GetItemByTemplateInInventory", &[json!(template), json!(to), Value::Null])?.is_some() {
        return Ok(true);
    }
    for member in story::party(player)? {
        if same(&member, to) {
            continue;
        }
        let found = player.bridge.query("GetItemByTemplateInInventory", &[json!(template), json!(member), Value::Null])?;
        let Some(item) = found.and_then(|a| a.get(2).and_then(Value::as_str).map(str::to_string)) else { continue };
        if player.bridge.call("ToInventory", &[json!(item), json!(to), json!(1), json!(0), json!(0)])? {
            log_info!(LOG, "{member} hands {item} to {to}");
            player.story.loot.locks.handed = Some(Instant::now());
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether `what` belongs to somebody. The lock of what belongs to nobody is picked before anybody's eyes: the game makes a
/// crime only of what is done to another's (the catacombs' doors and the hatch of Crimson Draughts are nobody's, and were gone
/// round for hours for the people in the street, 2026-12-15).
pub(crate) fn owned(player: &mut Player, what: &str) -> Result<bool, BridgeError> {
    let owner = player.bridge.query("GetOwner", &[json!(what), Value::Null])?;
    Ok(belongs(owner.as_ref().and_then(|a| a.get(1)).and_then(Value::as_str)))
}

/// Whether the owner the game names is somebody.
fn belongs(owner: Option<&str>) -> bool {
    owner.is_some_and(|o| !o.is_empty() && !o.starts_with("NULL_"))
}

/// Who could tell of a lock picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Eyes {
    /// nobody, or it is nobody's lock
    None,
    /// only such as have their backs to it: they see nothing of one who hides
    Behind,
    /// somebody who sees it, or stands near enough to hear
    Open,
    /// it is a chest of somebody's: what is taken from it is stolen, seen or not
    Owned,
    /// the walkthrough holds it shut for now ([`HELD`])
    Held,
}

/// Locks left shut, by what their names hold, until an objective is come to: the level, and the objective. (The Steel Watch's Foundry is gone
/// into only once the pact with Gortash is made: with its guards' backs turned its fence was picked on the way to a chest by the
/// water, and a Steel Watcher fought for it, 2026-12-16. The objective is the first that goes in: held until a later one, its front door was
/// kept shut to the party sent through it, which stood before it, 2026-12-16.)
const HELD: [(&str, &str, &str); 1] = [("Foundry", "CTY_Main_A", "pick the gate in the Foundry's fence")];

/// Why `what` is not to be picked just now, if it is not: it is a chest of somebody's (what is taken from it is stolen),
/// or somebody who is neither of the party nor its enemy could see `seen` (the picker, or the lock before anybody stands
/// at it) or is near enough to hear. A door is picked whoever's it is: unseen, nobody knows of it, and nobody's is no crime.
pub(crate) fn forbidden(player: &mut Player, what: &str, seen: &str) -> Result<Option<&'static str>, BridgeError> {
    Ok(why(eyes(player, what, seen)?, Eyes::None))
}

/// The same for one who hides ([`pick`] has the host hide): those with their backs to it do not count.
pub(crate) fn forbidden_hidden(player: &mut Player, what: &str, seen: &str) -> Result<Option<&'static str>, BridgeError> {
    Ok(why(eyes(player, what, seen)?, Eyes::Behind))
}

/// Why a lock under such `eyes` is not to be picked, `most` being what is borne with.
fn why(eyes: Eyes, most: Eyes) -> Option<&'static str> {
    match eyes {
        Eyes::Owned => Some("it is somebody's"),
        Eyes::Held => Some("it is not to be gone through yet"),
        _ if eyes > most => Some(SEEN),
        _ => None,
    }
}

/// Whether the walkthrough holds `what` shut for now ([`HELD`]).
fn held_shut(player: &Player, what: &str) -> bool {
    player.state.level.as_deref().is_some_and(|level| HELD.iter().any(|(named, of, until)| *of == level && what.contains(named) && story::explore::not_yet(player, level, until)))
}

/// Who could tell of the lock of `what` being picked, seeing `seen` (see [`forbidden`]).
fn eyes(player: &mut Player, what: &str, seen: &str) -> Result<Eyes, BridgeError> {
    if held_shut(player, what) {
        return Ok(Eyes::Held);
    }
    let owned = owned(player, what)?;
    if owned && !super::jars::sought(what) && player.bridge.is("IsContainer", what)? {
        return Ok(Eyes::Owned);
    }
    if !owned && player.bridge.is("IsItem", what)? && player.bridge.is("IsLocked", what)? {
        return Ok(Eyes::None);
    }
    onlookers(player, what, seen)
}

/// Whether somebody about `what` could see `who` at it, or hear them.
pub(super) fn looked_at(player: &mut Player, what: &str, who: &str) -> Result<bool, BridgeError> {
    Ok(onlookers(player, what, who)? != Eyes::None)
}

/// Who about `what` could see `seen`, or hear what is done there, whoever it belongs to.
fn onlookers(player: &mut Player, what: &str, seen: &str) -> Result<Eyes, BridgeError> {
    // (The party's own summons tell nobody: its deva "saw" the warehouse's lock, and the four stood shut in behind it, 2026-12-22.)
    let party = player.bridge.players()?;
    let host = player.story.host().map_or_else(|| seen.to_string(), str::to_string);
    let around: Vec<String> = player.bridge.characters_around(what, WITNESS)?.into_iter().filter(|c| !same(c, what) && !party.iter().any(|m| same(m, c))).collect();
    let asks: Vec<Value> = around
        .iter()
        .flat_map(|c| {
            [
                json!({ "query": "IsDead", "args": [c, null] }),
                json!({ "query": "IsTagged", "args": [c, BEAST, null] }),
                json!({ "query": "GetDistanceTo", "args": [c, what, null] }),
                json!({ "query": "HasLineOfSight", "args": [c, seen, null] }),
                json!({ "query": "IsEnemy", "args": [c, host, null] }),
                json!({ "query": "GetPosition", "args": [c, null, null, null] }),
                json!({ "query": "GetRotation", "args": [c, null, null, null] }),
            ]
        })
        .collect();
    if around.is_empty() {
        return Ok(Eyes::None);
    }
    let at = player.bridge.position(what)?;
    let answers = player.bridge.batch(&asks)?;
    let Some((i, eyes)) = witnessed(&answers, at) else { return Ok(Eyes::None) };
    let place = answers.get(i * WITNESS_ASKS + 5).and_then(|a| a.get("args")).and_then(Value::as_array).and_then(|a| Some([a.get(1)?.as_f64()?, a.get(2)?.as_f64()?, a.get(3)?.as_f64()?]));
    let before = player.story.loot.locks.onlooker.take();
    player.story.loot.locks.onlooker = place.map(|place| Onlooker::noted(before, &around[i], place, Instant::now()));
    let how = if eyes == Eyes::Behind { "stands with its back to it" } else { "could see it picked" };
    log_debug!(LOG, "{what}: {} {how}", around[i]);
    Ok(eyes)
}

/// Somebody who looks on at a lock.
#[derive(Debug, Clone)]
struct Onlooker {
    /// who it is
    who: String,
    /// where they stood when first seen there
    at: Pos,
    /// since when they have stood there
    since: Instant,
    /// when they were last looked at
    looked: Instant,
}

impl Onlooker {
    /// Notes that `who` looks on from `at` at `now`: they have stood there for as long as they are the one seen, look after look, at the same spot.
    fn noted(before: Option<Onlooker>, who: &str, at: Pos, now: Instant) -> Onlooker {
        let stood = before.filter(|b| b.who == who && flat_distance(b.at, at) < 0.6 && now.saturating_duration_since(b.looked) <= BETWEEN_LOOKS);
        stood.map_or_else(|| Onlooker { who: who.to_string(), at, since: now, looked: now }, |b| Onlooker { looked: now, ..b })
    }
}

/// How long somebody who looks on stands in one spot to be taken for one who stays there: they are no passer-by to be waited for. (The jeweller at the
/// counter of the shop, ten seconds before the music shop's hatch, 2026-12-22.)
const STAYS: Duration = Duration::from_secs(3);

/// How long the party stands before boards for whoever looks that way to pass by, and how near them the others strike along.
const PASSERS_BY: (Duration, f64) = (Duration::from_secs(10), 15.0);
/// The spells that hide a doorstep from a street: a cloud five metres about, that nobody sees into or through
/// (bg3.wiki/wiki/Fog_Cloud, bg3.wiki/wiki/Darkness).
const FOGS: [&str; 2] = ["Target_FogCloud", "Target_Darkness"];
/// What the game's names for the clouds of [`FOGS`] hold.
const FOG_NAMES: [&str; 2] = ["Fog", "Darkness"];
/// How near the boards one stands to be in such a cloud for certain.
const FOG_WITHIN: f64 = 4.5;
/// How long after somebody is seen to look on the fog is called up (one who walks by is past by then).
const FOG_AFTER: Duration = Duration::from_secs(2);
/// How long the fog is given to spread and how long it is counted on, in the game's time (it holds for ten turns).
const FOG_HOLDS: (Duration, Duration) = (Duration::from_secs(3), Duration::from_secs(50));

/// How long after a fog was cast it is waited for where it is not seen yet, in the game's time.
const FOG_COMES: Duration = Duration::from_secs(14);

/// How far about its middle a fog lies, at the widest, and how long it does, in the game's time.
const FOG_CLOUD: (f64, Duration) = (7.0, Duration::from_secs(66));

/// Has whoever of the party knows it call up a fog over `who`, at `what`, where they have a slot for it (written down as in a fight: the
/// story's calls charge nothing). Whether it is on its way. (Over whoever works in it: cast at the place of Rainforest's door itself,
/// which lies within the wall, it left the doorstep in full view, 2026-12-17.)
fn call_up_fog(player: &mut Player, who: &str, what: &str, name: &str) -> Result<bool, BridgeError> {
    use crate::play::combat::budget;
    let (Some(door), doer) = (player.bridge.position(what)?, player.bridge.position(who)?) else { return Ok(false) };
    let Some(at) = keys::clear_of_folk(player, what, doer.filter(|at| flat_distance(*at, door) <= FOG_WITHIN).unwrap_or(door))? else { return Ok(false) };
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    let party = story::party(player)?;
    for (spell, member) in FOGS.iter().flat_map(|spell| party.iter().map(move |member| (*spell, member))) {
        if !player.bridge.has_spell(member, spell)? || player.bridge.hitpoints(member)? == Some(0) {
            continue;
        }
        let cost = player.combat.costs.of(spell);
        let Some(paid) = budget::payable(player, member, spell, &cost, 0.0)? else { continue };
        let order = player.combat.costs.ordered(spell, paid.slot);
        if player.bridge.call("UseSpellAtPosition", &[json!(member), json!(order), json!(at[0]), json!(at[1]), json!(at[2]), json!(1)])? {
            log_info!(LOG, "{name}: somebody stands looking on: {member} casts {order} over it, to work unseen");
            player.combat.ledger.charge(member, &paid, spell);
            player.story.loot.locks.fogged = Some(Fog { over: what.to_string(), at, since: Instant::now() });
            return Ok(true);
        }
    }
    Ok(false)
}

/// Breaks `what` (boards nailed over a door) open, the host walked up to it: at a moment nobody looks, all of the party at once, so
/// that it is done before the next passer-by. Where somebody looks on for long it is left for some minutes, and for longer the more
/// often the party came and was seen ([`Locks::refuse`]). (The host alone took three of their twenty-five hit points at a blow, and one
/// glance sent the party off, a hundred metres to the next boards and back, 2026-12-16.)
pub(crate) fn break_open(player: &mut Player, host: &str, what: &str, name: &str) -> Result<Step, BridgeError> {
    if !travel::walk_up(player, host, what, 1.5, 3.5, name)? {
        return Ok(Step::Acted(format!("{name}: walking up")));
    }
    if let Some(step) = unseen(player, host, what, name)? {
        return Ok(step);
    }
    let hidden = player.story.loot.locks.fogged.as_ref().is_some_and(|fog| fog.over == what);
    log_info!(LOG, "{name}: {}: the party strikes {what}", if hidden { "the fog hides it" } else { "nobody looks" });
    volley(player, what, if hidden { FOG_WITHIN } else { PASSERS_BY.1 })?;
    Ok(Step::Acted(name.to_string()))
}

/// Waits for a moment nobody sees what `host` does at `what`, before it: None when it has come, or the step while it is waited for.
/// Somebody who goes on looking has a fog called up before them; where nobody can, it is left for some minutes ([`Locks::refuse`]).
pub(crate) fn unseen(player: &mut Player, host: &str, what: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    // (In a fog of the party's own nobody sees what is done: one of two lost citizens stands for good before Peartree's door and
    // looks at it, and the party stood there ten seconds a time, over and over, for her to walk on, 2026-12-16.)
    let paced = |time: Duration| time.div_f64(player.speed.max(1.0));
    let fog = player.story.loot.locks.fogged.as_ref().filter(|fog| fog.over == what).map(|fog| fog.since.elapsed());
    if fog.is_some_and(|age| age < paced(FOG_HOLDS.0)) {
        return Ok(Some(Step::Waited(format!("{name}: the fog spreads"))));
    }
    if fog.is_some_and(|age| age < paced(FOG_HOLDS.1)) {
        return Ok(None);
    }
    player.story.loot.locks.fogged = None;
    if onlookers(player, what, host)? != Eyes::None {
        let since = match &player.story.loot.locks.watched {
            Some((at, since)) if at == what && since.elapsed() < PASSERS_BY.0 * 3 => *since,
            _ => Instant::now(),
        };
        player.story.loot.locks.watched = Some((what.to_string(), since));
        let stays = player.story.loot.locks.onlooker.as_ref().is_some_and(|o| o.since.elapsed() >= STAYS);
        if (stays || since.elapsed() >= FOG_AFTER) && call_up_fog(player, host, what, name)? {
            return Ok(Some(Step::Acted(format!("{name}: calling up a fog"))));
        }
        if since.elapsed() < PASSERS_BY.0 && !stays {
            travel::look_again(player);
            return Ok(Some(Step::Waited(format!("{name}: somebody looks this way: in a moment"))));
        }
        log_info!(LOG, "{name}: somebody could see it done: later");
        player.story.loot.locks.refuse(what, true);
        return Ok(Some(Step::Acted(format!("{name}: left for later"))));
    }
    Ok(None)
}

/// How many volleys of the party's a locked door is given to break under, and how many may leave it whole before its lock is picked instead.
const VOLLEYS: (u32, u32) = (10, 2);

/// Whether a door that has taken `volleys`, with `now` of the `first` hit points it had before them, is worth another.
fn gives_way(volleys: u32, now: i64, first: i64) -> bool {
    now > 0 && volleys < VOLLEYS.0 && (volleys < VOLLEYS.1 || now < first)
}

/// Has the whole party strike the locked `door` down, `who` standing before it: true while that goes on, false where it is no door
/// to break (the game says which are), does not give way, or somebody looks on: its lock is then to be picked. (The user's wish,
/// 2026-12-16: the cloister's door, twenty-four hit points and nobody's, cost six rolls of four seconds each and a night's rest.)
pub(crate) fn batter(player: &mut Player, who: &str, door: &str, name: &str) -> Result<bool, BridgeError> {
    if !breakable(player, door)? {
        return Ok(false);
    }
    let now = player.bridge.hitpoints(door)?.unwrap_or_default();
    let (volleys, first) = player.story.loot.locks.battered.get(door).copied().unwrap_or((0, now));
    // (Nobody minds for one that is nobody's: the allies called into the fight stood by the High Hall's gate, and six rolls were lost at it, 2026-12-26.)
    if !gives_way(volleys, now, first) || held_shut(player, door) || owned(player, door)? && onlookers(player, door, who)? != Eyes::None {
        return Ok(false);
    }
    player.story.loot.locks.battered.insert(door.to_string(), (volleys + 1, first));
    // (Who breaks a door stands before it: no stall.)
    player.story.stood = None;
    log_info!(LOG, "{name}: the party breaks down the locked {door} ({now} hit points left, volley {})", volleys + 1);
    volley(player, door, PASSERS_BY.1)?;
    Ok(true)
}

/// Whether blows break `door`: the game has it so, and it is not rubble that takes no harm from a common blow (Lavernica's shrugs off less than ten: six rolls lost, 2026-12-25).
pub(crate) fn breakable(player: &Player, door: &str) -> Result<bool, BridgeError> {
    let gives = player.bridge.is("IsDestructible", door)? && player.bridge.hitpoints(door)?.is_some_and(|hp| hp > 0);
    Ok(gives && story::strikes::threshold(player, door)?.is_none_or(|least| least <= story::strikes::BLOW))
}

/// Has each of the party within `near` metres of `what` strike it once, from where they stand where they know a cantrip for it.
fn volley(player: &mut Player, what: &str, near: f64) -> Result<(), BridgeError> {
    for member in story::party(player)? {
        if player.bridge.distance(&member, what)?.is_none_or(|d| d > near) {
            continue;
        }
        let mut cast = false;
        for spell in RANGED_CANTRIPS {
            if !cast && player.bridge.has_spell(&member, spell)? {
                cast = player.bridge.use_spell_here(&member, spell, what)?;
            }
        }
        if !cast {
            player.bridge.attack(&member, what)?;
        }
    }
    Ok(())
}

/// Whether somebody who would mind stands within `near` metres of `what`, seeing it or not: whoever picks it stands
/// before it, in sight of those about. (For planning a way, before anybody is there to be seen.)
pub(crate) fn watched_over(player: &mut Player, what: &str, near: f64) -> Result<bool, BridgeError> {
    if !owned(player, what)? {
        return Ok(false);
    }
    let party = crate::play::story::party(player)?;
    let host = player.story.host().map(str::to_string).unwrap_or_default();
    let around: Vec<String> = player.bridge.characters_around(what, near)?.into_iter().filter(|c| !party.iter().any(|m| same(m, c))).collect();
    if around.is_empty() {
        return Ok(false);
    }
    let asks: Vec<Value> = around
        .iter()
        .flat_map(|c| [json!({ "query": "IsDead", "args": [c, null] }), json!({ "query": "IsTagged", "args": [c, BEAST, null] }), json!({ "query": "IsEnemy", "args": [c, host, null] })])
        .collect();
    let answers = player.bridge.batch(&asks)?;
    let said = |k: usize, at: usize| answers.get(k).and_then(|a| a.pointer(&format!("/args/{at}"))).and_then(Value::as_i64);
    Ok((0..around.len()).any(|i| said(3 * i, 1) == Some(0) && said(3 * i + 1, 2) != Some(1) && said(3 * i + 2, 2) != Some(1)))
}

/// Reads the answers [`eyes`] asks about each character: of those alive, no animal and no enemy, the first who sees the lock (at
/// `lock`) or is near enough to hear it, or else the first who has it in sight behind its back.
fn witnessed(answers: &[Value], lock: Option<Pos>) -> Option<(usize, Eyes)> {
    let all = answers.chunks(WITNESS_ASKS).enumerate().filter_map(|(i, a)| {
        let said = |k: usize, at: usize| a.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer(&format!("/args/{at}"))).and_then(Value::as_f64);
        let alive = said(0, 1) == Some(0.0);
        let animal = said(1, 2) == Some(1.0);
        let heard = said(2, 2).is_some_and(|d| d <= HEARD);
        let seen = said(3, 2) == Some(1.0);
        let enemy = said(4, 2) == Some(1.0);
        if !alive || animal || enemy || !(heard || seen) {
            return None;
        }
        let behind = match (said(5, 1), said(5, 3), said(6, 2), lock) {
            (Some(x), Some(z), Some(turned), Some(lock)) => !faces([x, 0.0, z], turned, lock),
            _ => false,
        };
        Some((i, if behind && !heard { Eyes::Behind } else { Eyes::Open }))
    });
    all.max_by_key(|(i, eyes)| (*eyes, std::cmp::Reverse(*i)))
}

/// Whether somebody at `from`, turned by `turned` degrees (as the game's `GetRotation` gives it: one turned by none looks down the
/// map), has `to` before it.
fn faces(from: Pos, turned: f64, to: Pos) -> bool {
    let (east, north) = (to[0] - from[0], to[2] - from[2]);
    let far = east.hypot(north);
    let turned = turned.to_radians();
    far < 1.0 || -(east * turned.sin() + north * turned.cos()) / far >= ASIDE
}

/// Has `who` hide for the lock `what`, which some have behind their backs: None once it is hidden, Some(true) while it is on its
/// way, Some(false) where it does not come to it.
fn hide(player: &mut Player, who: &str, what: &str) -> Result<Option<bool>, BridgeError> {
    if player.bridge.has_status(who, story::SNEAKING)? {
        return Ok(None);
    }
    if let Some((_, at)) = player.story.loot.locks.hid.as_ref().filter(|(lock, at)| lock == what && at.elapsed() < HIDES_AGAIN) {
        return Ok(Some(at.elapsed() < HIDES_WITHIN));
    }
    log_info!(LOG, "{who} hides to pick the lock of {what} behind the backs of those about");
    player.story.loot.locks.hid = Some((what.to_string(), Instant::now()));
    player.bridge.use_spell(who, story::HIDE, who)?;
    Ok(Some(true))
}

/// Has `who` stand up again, if it hid for a lock.
fn stand_up(player: &mut Player, who: &str) -> Result<(), BridgeError> {
    if player.story.loot.locks.hid.take().is_some() && player.bridge.has_status(who, story::SNEAKING)? {
        player.bridge.call("RemoveStatus", &[json!(who), json!(story::SNEAKING), json!(who)])?;
    }
    Ok(())
}

/// Whose hand is the surest of `hands` (each with what they come to without a roll), where it is much surer than `who`'s: else `who`.
fn surest(hands: &[(String, i64)], who: &str) -> String {
    let own = hands.iter().find(|(m, _)| same(m, who)).map_or(0, |(_, skill)| *skill);
    hands.iter().max_by_key(|(_, skill)| *skill).filter(|(_, skill)| *skill >= own + SURER).map_or_else(|| who.to_string(), |(m, _)| m.clone())
}

/// Who picks the lock of `what`, `who` (the host) having come to it: whoever of the party about it has the surest hand, given a set of thieves' tools where they hold none. (It was the host
/// alone, with 1 to a roll where Astarion has 17: six tries at a lock, five seconds each, and the Foundry's front door lost to it all the same, 2026-12-17.)
fn hand(player: &mut Player, who: &str, what: &str) -> Result<String, BridgeError> {
    if let Some(by) = player.story.loot.locks.picker(what) {
        return Ok(by);
    }
    if player.state.in_combat() {
        return Ok(who.to_string()); // (A set handed over in a fight never comes.)
    }
    let mut hands: Vec<(String, i64)> = Vec::new();
    for member in story::party(player)? {
        let about = same(&member, who) || keys::from_lock(player, &member, what)?.is_some_and(|d| d <= HAND.0) && player.bridge.hitpoints(&member)?.is_some_and(|hp| hp > 0);
        if about {
            let skill = player.bridge.query("CalculatePassiveSkill", &[json!(member), json!(SKILL), Value::Null])?;
            hands.push((member, skill.and_then(|a| a.get(2).and_then(Value::as_i64)).unwrap_or(0)));
        }
    }
    let mut by = surest(&hands, who);
    if !fetch(player, KIT, &by)? {
        by = who.to_string();
    }
    if !same(&by, who) {
        log_info!(LOG, "{by} has the surest hand of the party: called to the lock of {what}");
    }
    player.story.loot.locks.hand = Some((what.to_string(), by.clone(), Instant::now()));
    Ok(by)
}

/// Picks the lock of `what` (a door or a container), asked again and again until it is open or left: `who` (the host), or whoever with it has a much surer hand ([`hand`]), rolls Sleight of
/// Hand against it, and the lock is open on a success, tried again a moment later on a failure.
pub(crate) fn pick(player: &mut Player, who: &str, what: &str) -> Result<Picked, BridgeError> {
    let locked = player.bridge.is("IsLocked", what)?;
    // (Its key opens it, and one that lies near is fetched for a hard one: see `keys`.)
    if locked && !player.story.loot.locks.rolling() && keys::first(player, who, what)? {
        return Ok(Picked::Underway);
    }
    let who = &if locked { hand(player, who, what)? } else { who.to_string() };
    let picked = roll(player, who, what)?;
    // (Who picks a lock stands still for it, and that is no stall, nor one of its walk up to what lies behind: the Tabernacle's hatch and the High Hall's outer pod were left so.)
    player.story.stood = None;
    player.travel.nearing.drop_it();
    if !matches!(picked, Picked::Underway) {
        // (Seen at it, the same one tries again in a moment.)
        if picked != Picked::No(SEEN) {
            player.story.loot.locks.hand = None;
        }
        stand_up(player, who)?;
    }
    Ok(picked)
}

/// Notes that whoever was called to a lock or a trap (`hand`: what to, who, since when) is waited for at `now`, and calls them anew where nobody waited a moment ago (`awaited`: the last look):
/// what came in between, a talk or a roll, was no time to come in. (Called just before a talk of forty seconds, Astarion was done without, and Wyll failed four times, 2026-12-22.)
pub(super) fn waited_for(hand: &mut Option<(String, String, Instant)>, awaited: &mut Option<Instant>, now: Instant) {
    if awaited.replace(now).is_none_or(|last| now.saturating_duration_since(last) > BETWEEN_LOOKS) {
        if let Some((.., since)) = hand {
            *since = now;
        }
    }
}

/// Has `who`, called to the lock of `what`, come up to it: how the picking stands meanwhile, None once they stand at it (or it is the
/// host, who does). One who does not come in time is done without.
fn comes_to(player: &mut Player, who: &str, what: &str) -> Result<Option<Picked>, BridgeError> {
    let host = player.story.host().map(str::to_string);
    let Some(host) = host.filter(|host| !same(host, who)) else { return Ok(None) };
    if keys::from_lock(player, who, what)?.is_some_and(|d| d <= HAND.1) {
        // (Called a step off again, to cast a fog or out of somebody's way, they are given their time anew.)
        player.story.loot.locks.called_anew();
        return Ok(None);
    }
    let locks = &mut player.story.loot.locks;
    waited_for(&mut locks.hand, &mut locks.awaited, Instant::now());
    let since = player.story.loot.locks.hand.as_ref().map_or_else(Instant::now, |(.., since)| *since);
    if since.elapsed() >= CALLED.div_f64(player.speed.max(1.0)).max(LEAST_BETWEEN) {
        log_info!(LOG, "{who} does not come to the lock of {what}: the host picks it");
        player.story.loot.locks.hand = Some((what.to_string(), host, Instant::now()));
        return Ok(Some(Picked::Underway));
    }
    travel::join(player, who, what)?;
    Ok(Some(Picked::Underway))
}

/// Whether `who` stands in a cloud nobody sees into.
fn clouded(player: &Player, who: &str) -> Result<bool, BridgeError> {
    let cloud = player.bridge.query("GetSurfaceCloudAt", &[json!(who), Value::Null])?;
    Ok(cloud.as_ref().and_then(|a| a.get(1)).and_then(Value::as_str).is_some_and(hides))
}

/// Whether the cloud the game names so is one nobody sees into.
fn hides(cloud: &str) -> bool {
    FOG_NAMES.iter().any(|name| cloud.contains(name))
}

/// The next of the rolls for the lock of `what` (see [`pick`]).
fn roll(player: &mut Player, who: &str, what: &str) -> Result<Picked, BridgeError> {
    if !player.bridge.is("IsLocked", what)? {
        player.story.loot.locks.tries.remove(what);
        return Ok(Picked::Open);
    }
    // The answer to the roll asked for, if it came.
    if let Some(since) = player.story.loot.locks.tries.get(what).and_then(|t| t.asked) {
        let answer = player.state.rolls.get(ROLL).filter(|(seq, target, _)| *seq > since && same(target, what)).map(|(_, _, success)| *success);
        let waited = player.story.loot.locks.tries.get(what).is_some_and(|t| t.at.elapsed() < ANSWER);
        match answer {
            Some(true) => {
                log_info!(LOG, "{who} picked the lock of {what}");
                player.bridge.call("Unlock", &[json!(what), json!(who)])?;
                keys::unseal(player, what)?;
                player.story.loot.locks.tries.remove(what);
                return Ok(Picked::Open);
            }
            // (The game's own picking breaks the tools on a failure, and one asked for by the story leaves them whole.)
            Some(false) => {
                if player.story.loot.locks.tries.get(what).is_some_and(|t| t.n == 1) {
                    player.story.loot.locks.hand = None; // (A sure one done without, a climb away, is called once more: six sets broke on the toll house's chest at +2, 2026-12-29.)
                }
                spend(player, who, KIT)?;
                log_info!(LOG, "{who} failed to pick the lock of {what}: a set of thieves' tools broke on it");
            }
            None if waited => return Ok(Picked::Underway),
            None => {}
        }
        if let Some(t) = player.story.loot.locks.tries.get_mut(what) {
            t.asked = None;
            t.at = Instant::now();
        }
    }
    let gap = BETWEEN.div_f64(player.speed.max(1.0)).max(LEAST_BETWEEN);
    let most = if player.travel.solo { TRIES.1 } else { TRIES.0 };
    match player.story.loot.locks.standing(what, gap, most) {
        Some(true) => return Ok(Picked::Underway),
        Some(false) => return Ok(Picked::No("the rolls did not open it")),
        None => {}
    }
    let class = class(player, what);
    if class.beyond() {
        return Ok(Picked::No("no tool picks it"));
    }
    if !equipped(player, who)? {
        // (A set handed over a moment ago is not in the pack yet: the Abbey's door was given up as one that stays shut, the party standing out a fight behind it, 2026-12-21.)
        if player.story.loot.locks.handed.is_some_and(|at| at.elapsed() < HANDING) {
            return Ok(Picked::Underway);
        }
        // (The set in hand broke, and the others' packs held more: the way to Shadowheart's parents was given up after two tries of six, 2026-12-26.)
        if fetch(player, KIT, who)? {
            return Ok(Picked::Underway);
        }
        return Ok(Picked::No("nobody holds thieves' tools"));
    }
    if let Some(coming) = comes_to(player, who, what)? {
        return Ok(coming);
    }
    let mut eyes = eyes(player, what, who)?;
    if matches!(eyes, Eyes::Behind | Eyes::Open) && player.story.loot.locks.hidden(what, player.speed) {
        if clouded(player, who)? {
            eyes = Eyes::None;
        } else if player.story.loot.locks.gathers(player.speed) {
            // (Cast, and not yet there: Rainforest's door was left two seconds after the darkness over it was cast, 2026-12-17.)
            return Ok(Picked::Underway);
        }
    }
    if let Some(why) = why(eyes, Eyes::Behind) {
        return Ok(Picked::No(why));
    }
    if eyes == Eyes::Behind {
        match hide(player, who, what)? {
            Some(true) => return Ok(Picked::Underway),
            Some(false) => return Ok(Picked::No(SEEN)),
            None => {}
        }
    }
    // (The party's spells for it first, on a hard one that nobody is near: Cat's Grace gives two dice for one, and was known and never cast.)
    if class.dc >= HARD && eyes == Eyes::None {
        let checks = [(checks::Check::Skill(checks::Skill::SleightOfHand), Some(class.dc))];
        let ahead = checks::Ahead { occasion: &format!("the lock of {what}"), roller: who, checks: &checks, other: None, matters: true };
        if checks::prepare(player, &ahead)?.is_some() {
            return Ok(Picked::Underway);
        }
    }
    let n = player.story.loot.locks.asked_for(what, player.state.cursor);
    log_info!(LOG, "{who} tries the lock of {what} with the thieves' tools (difficulty {}, try {n} of {most}; nobody to see it)", class.dc);
    player.bridge.call("RequestActiveRoll", &[json!(who), json!(what), json!("SkillCheck"), json!(SKILL), json!(class.id()), json!(0), json!(ROLL)])?;
    Ok(Picked::Underway)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shopkeeper_at_the_counter_is_no_passer_by() {
        let t = Instant::now();
        let at = |s: f64| t + Duration::from_secs_f64(s);
        let first = Onlooker::noted(None, "jeweller", [0.0; 3], at(0.0));
        let still = Onlooker::noted(Some(first.clone()), "jeweller", [0.2, 0.0, 0.0], at(1.2));
        assert_eq!(still.since, at(0.0));
        assert_eq!(Onlooker::noted(Some(still.clone()), "jeweller", [3.0, 0.0, 0.0], at(2.0)).since, at(2.0), "one who walks on");
        assert_eq!(Onlooker::noted(Some(still.clone()), "citizen", [0.2, 0.0, 0.0], at(2.0)).since, at(2.0), "another");
        assert_eq!(Onlooker::noted(Some(still), "jeweller", [0.2, 0.0, 0.0], at(60.0)).since, at(60.0), "seen there an hour ago, and now");
    }

    #[test]
    fn a_talk_in_between_is_no_time_to_come_to_a_lock_in() {
        let t = Instant::now();
        let at = |s: f64| t + Duration::from_secs_f64(s);
        let (mut hand, mut awaited) = (Some(("hatch".to_string(), "Astarion".to_string(), t)), None);
        let mut look = |s: f64| {
            waited_for(&mut hand, &mut awaited, at(s));
            hand.as_ref().map(|(.., since)| *since)
        };
        look(0.2);
        assert_eq!(look(1.0), Some(at(0.2)), "waited for all the while");
        assert_eq!(look(41.0), Some(at(41.0)), "called anew after the talk");
    }

    #[test]
    fn whoever_has_a_much_surer_hand_picks_the_lock() {
        let hands = |of: &[(&str, i64)]| of.iter().map(|(who, skill)| (who.to_string(), *skill)).collect::<Vec<_>>();
        assert_eq!(surest(&hands(&[("Tav", 11), ("Astarion", 27), ("Minsc", 21)]), "Tav"), "Astarion");
        assert_eq!(surest(&hands(&[("Tav", 11), ("Jaheira", 12)]), "Tav"), "Tav", "a hand not much surer is not called over");
        assert_eq!(surest(&hands(&[("Astarion", 27)]), "Tav"), "Astarion");
        assert_eq!(surest(&[], "Tav"), "Tav");
    }

    #[test]
    fn a_lock_is_hidden_by_a_fog_that_has_spread_over_it_and_holds() {
        let fogged = |ago: u64| Locks { fogged: Some(Fog { over: "door".into(), at: [0.0; 3], since: Instant::now().checked_sub(Duration::from_secs(ago)).unwrap() }), ..Locks::default() };
        assert!(fogged(10).hidden("door", 1.0));
        assert!(!fogged(1).hidden("door", 1.0), "it spreads still");
        assert!(!fogged(55).hidden("door", 1.0), "it lifts");
        assert!(!fogged(10).hidden("hatch", 1.0), "another lock");
        assert!(!Locks::default().hidden("door", 1.0));
        assert!(hides("SurfaceFogCloud") && hides("SurfaceDarknessCloud") && !hides("SurfaceNone") && !hides("SurfacePoisonCloud"));
    }

    #[test]
    fn a_lock_is_tried_a_few_times_with_a_wait_for_each_roll() {
        let mut locks = Locks::default();
        let gap = Duration::from_secs(60);
        assert_eq!(locks.standing("chest", gap, TRIES.0), None, "never tried: a try may be made");
        assert_eq!(locks.asked_for("chest", 10), 1);
        assert_eq!(locks.standing("chest", Duration::ZERO, TRIES.0), Some(true), "a roll in the air is waited for");
        locks.tries.get_mut("chest").unwrap().asked = None;
        assert_eq!(locks.standing("chest", gap, TRIES.0), Some(true), "and the gap after it");
        assert_eq!(locks.standing("chest", Duration::ZERO, TRIES.0), None, "then tried again");
        for _ in 1..TRIES.0 {
            locks.asked_for("chest", 20);
        }
        locks.tries.get_mut("chest").unwrap().asked = None;
        assert_eq!(locks.standing("chest", Duration::ZERO, TRIES.0), Some(false), "the tries used up: left");
        assert_eq!(locks.standing("door", Duration::ZERO, TRIES.0), None, "another lock has its own");
    }

    #[test]
    fn a_door_that_gives_way_is_struck_until_it_breaks_and_one_that_does_not_is_picked() {
        assert!(gives_way(0, 24, 24) && gives_way(1, 24, 24), "a volley may miss");
        assert!(!gives_way(2, 24, 24), "two left it whole");
        assert!(gives_way(2, 17, 24) && gives_way(9, 1, 24), "it gives way");
        assert!(!gives_way(10, 1, 24), "not for ever");
        assert!(!gives_way(1, 0, 24), "broken");
    }

    #[test]
    fn a_lock_somebody_could_see_picked_is_tried_again_sooner_than_one_that_does_not_give() {
        let mut locks = Locks::default();
        let ago = |by: Duration| Instant::now().checked_sub(by).unwrap();
        assert!(locks.may_pick("hatch") && !locks.was_seen("hatch"), "never tried");
        locks.refuse("hatch", true);
        assert!(!locks.may_pick("hatch") && locks.was_seen("hatch"));
        locks.refused.get_mut("hatch").unwrap().at = ago(SEEN_LEFT);
        assert!(locks.may_pick("hatch"), "they may have walked on");
        locks.still_seen("hatch");
        assert!(!locks.may_pick("hatch"), "they have not");
        for _ in 1..SEEN_TIMES {
            locks.refuse("hatch", true);
        }
        locks.refused.get_mut("hatch").unwrap().at = ago(SEEN_LEFT);
        assert!(!locks.may_pick("hatch"), "seen there time after time: left for long");
        locks.refuse("hatch", false);
        assert!(!locks.was_seen("hatch") && locks.refused["hatch"].stood == 1, "a lock that does not give");
    }

    #[test]
    fn only_a_living_person_who_sees_or_hears_is_a_witness() {
        let ok = |v: Value| json!({ "ok": true, "args": v });
        let one = |dead: i64, beast: i64, far: f64, sees: i64| {
            vec![
                ok(json!(["c", dead])),
                ok(json!(["c", "t", beast])),
                ok(json!(["c", "w", far])),
                ok(json!(["c", "p", sees])),
                ok(json!(["c", "h", 0])),
                ok(json!(["c", 0.0, 0.0, far])),
                ok(json!(["c", 0.0, 0.0, 0.0])),
            ]
        };
        let lock = Some([0.0, 0.0, 0.0]);
        let witnessed = |answers: &[Value]| super::witnessed(answers, lock).map(|(i, eyes)| (i, eyes == Eyes::Open));
        assert_eq!(witnessed(&one(0, 0, 20.0, 1)), Some((0, true)), "seen from afar");
        assert_eq!(witnessed(&one(0, 0, 4.0, 0)), Some((0, true)), "heard close by");
        assert_eq!(witnessed(&one(0, 0, 20.0, 0)), None, "behind a wall: no witness");
        assert!(witnessed(&one(1, 0, 4.0, 1)).is_none() && witnessed(&one(0, 1, 4.0, 1)).is_none(), "neither the dead nor an animal tells");
        assert_eq!(witnessed(&[one(1, 0, 4.0, 1), one(0, 0, 10.0, 1)].concat()), Some((1, true)), "one is enough");
        let mut foe = one(0, 0, 4.0, 1);
        foe[4] = ok(json!(["c", "h", 1]));
        assert_eq!(witnessed(&foe), None, "an enemy is no witness to a crime");
        assert_eq!(witnessed(&[]), None);
        let mut turned = one(0, 0, 17.0, 1);
        turned[6] = ok(json!(["c", 0.0, 180.0, 0.0]));
        assert_eq!(witnessed(&turned), Some((0, false)), "its back is to the lock");
        assert_eq!(witnessed(&[turned.clone(), one(0, 0, 20.0, 1)].concat()), Some((1, true)), "another looks on");
        turned[2] = ok(json!(["c", "w", 5.0]));
        assert_eq!(witnessed(&turned), Some((0, true)), "near enough to hear it");
    }

    #[test]
    fn one_faces_what_lies_before_it() {
        // (The Tabernacle's vicar, as the game had him: the hatch lies behind him; and Gale, who looked at the host.)
        assert!(!faces([109.2, 45.1, -14.6], -179.1, [102.9, 44.4, -30.3]));
        assert!(faces([109.2, 45.1, -14.6], -179.1, [109.0, 44.4, -2.0]));
        assert!(faces([109.2, 45.1, -14.6], -179.1, [125.0, 44.4, -14.0]), "at its side it counts as seen");
    }

    #[test]
    fn no_lock_is_held_shut_to_the_objective_that_goes_through_it() {
        let line = story::walkthrough::MAIN_LINE;
        for (named, level, until) in HELD {
            let opens = line.iter().position(|o| o.name == until && o.level == level).unwrap_or_else(|| panic!("{until}: no objective of {level}"));
            let first = line.iter().position(|o| o.level == level && o.name.contains(named)).unwrap_or(opens);
            assert!(opens <= first, "{named} is held shut until {until}, after {} needs it", line[first].name);
        }
    }

    #[test]
    fn only_what_has_an_owner_belongs_to_somebody() {
        assert!(belongs(Some("299a1c00-ff53-415e-ad8e-9bcbbae55597")));
        assert!(!belongs(Some("NULL_00000000-0000-0000-0000-000000000000")) && !belongs(Some("")) && !belongs(None));
    }
}
