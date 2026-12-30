//! The keys of the locks: used where the party holds one, and fetched where one lies near a lock no thief is sure of.
//!
//! A locked thing and the item that opens it carry the same word in the level's data (`map::objects`), so what opens a lock need not be looked up in a guide, and
//! where it is the game tells: in somebody's pack, in a chest, on a body, or lying about. Of the Lower City's keys some seventy are carried by the living, who are
//! let be; the rest are there to be taken. (Six sets of tools broke on a door of 30, 2026-12-25; the user: "go online search for ALL KEYS to all locks".)
//! The harder the lock, the farther its key is walked for; and a key that lies by the way is taken along where it opens something shut still ([`gather`]), in every land. (The user,
//! 2026-12-26: "help me edit the code as much as possible to get the keys in act 1 2 3".)

mod fog;
mod gather;

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde_json::json;

pub(super) use fog::{clear_of_folk, faces};

use super::{jars, lock};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::story::{self, chart, travel};
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.keys");

/// How far the host walks for the key of a lock no tool picks, in metres of the way there.
const BEYOND_TOOLS: f64 = 400.0;
/// How far it walks for a key by how hard the lock is, in what the roll has to come to: the hardest first.
const WALKS: [(i64, f64); 4] = [(20, 200.0), (15, 120.0), (10, 60.0), (0, 30.0)];
/// What the die has to show for a practised hand to open a lock, and how far its key is walked for then, in metres: the surest first.
const SURE: [(i64, f64); 2] = [(2, 8.0), (6, 30.0)];
/// How long the walk to a key and the taking of it are given at least, and how many metres of the way add a second to it.
const PATIENCE: (Duration, f64) = (Duration::from_secs(45), 4.0);
/// How soon a lock's keys are asked about again.
const AGAIN: Duration = Duration::from_secs(20);
/// How long a lock waits for a key nobody goes on fetching: the loot is let be at times, in a hurry or by a guard, and the errand with it.
const HALTED: Duration = Duration::from_secs(4);
/// How near the host stands to what a key is taken out of: as near as it gets, and as far as it may be.
const REACH: (f64, f64) = (1.5, 3.5);
/// How much higher than who stands before it a door's own place may lie, in metres: a gate is placed by its lintel.
const TALL: f64 = 7.0;
/// What the errand is called in the log.
const NAME: &str = "a lock's key";

/// A key gone for.
#[derive(Debug, Clone)]
struct Errand {
    /// the key
    key: String,
    /// the lock it opens
    lock: String,
    /// since when
    since: Instant,
    /// how long it is gone for at most
    limit: Duration,
    /// whether it is only taken along by the way: let be where somebody sees it done
    in_passing: bool,
}

impl Errand {
    /// Sets out for `key`, which opens `lock` and lies `way` metres off.
    fn new(key: String, lock: String, way: f64) -> Self {
        Self { key, lock, since: Instant::now(), limit: PATIENCE.0 + Duration::from_secs_f64(way / PATIENCE.1), in_passing: false }
    }
}

/// How far the host walks for the key of a lock whose roll has to come to `dc` (`beyond`: no tool picks it), where the surest hand of the party adds `hand` to the die (none: nobody holds
/// tools). (Astarion, who adds 17, stood at the hatch of Highberry's cellar, which asks for 10, while the host went 38 m into the house after its key, under a cloud of fog, and came back
/// without it: half a minute for a lock picked in five seconds, 2026-12-30.)
fn worth_walking(dc: i64, beyond: bool, hand: Option<i64>) -> f64 {
    if beyond {
        return BEYOND_TOOLS;
    }
    if let Some(hand) = hand {
        if let Some((_, walk)) = SURE.iter().find(|(least, _)| hand + least >= dc) {
            return *walk;
        }
    }
    WALKS.iter().find(|(least, _)| dc >= *least).map_or(0.0, |(_, walk)| *walk)
}

/// What the fetching of keys remembers.
#[derive(Debug, Clone, Default)]
pub struct Keys {
    /// the key gone for now
    errand: Option<Errand>,
    /// when the errand was gone on with last
    stepped: Option<Instant>,
    /// the keys left where they are: no way to them, or not to be taken
    left: BTreeSet<String>,
    /// the lock whose keys were asked about last, and when
    asked: Option<(String, Instant)>,
    /// the keys of the level and what they open
    ring: gather::Ring,
}

/// Where `key` is to be had: what it lies in, if anything, and the spot. None where it is not there, or somebody alive carries it (it is theirs), or it lies in a chest no tool opens.
fn lies(player: &mut Player, host: &str, key: &str) -> Result<Option<(Option<String>, Pos)>, BridgeError> {
    let holder = jars::holder(player, key)?;
    let place = holder.clone().unwrap_or_else(|| key.to_string());
    if holder.is_some() {
        let alive = player.bridge.is("IsCharacter", &place)? && !player.bridge.is("IsDead", &place)?;
        if alive || player.bridge.is("IsLocked", &place)? && !lock::pickable(player, host, &place)? {
            return Ok(None);
        }
    }
    if !player.bridge.is("IsOnStage", &place)? || player.bridge.is("IsInvisible", &place)? {
        return Ok(None);
    }
    Ok(player.bridge.position(&place)?.map(|at| (holder, at)))
}

/// How far `who` stands from the lock of `what`: over the ground alone where the thing's own place is up above it. (The gate to the Chamber of Loss has its
/// place six metres up: Minsc, at its foot, "did not come to the lock", and the host with the poorest hand picked at it, 2026-12-25.)
pub(super) fn from_lock(player: &Player, who: &str, what: &str) -> Result<Option<f64>, BridgeError> {
    let asked = player.bridge.distance(who, what)?;
    let (Some(from), Some(at)) = (player.bridge.position(who)?, player.bridge.position(what)?) else { return Ok(asked) };
    Ok(asked.map(|d| d.min(past_lintel(from, at).unwrap_or(d))))
}

/// How far `from` is from a thing placed at `at` over the ground, where that lies above it by no more than a gate's height.
fn past_lintel(from: Pos, at: Pos) -> Option<f64> {
    (0.0..=TALL).contains(&(at[1] - from[1])).then(|| flat_distance(from, at))
}

/// From how near a lock its key is turned, and from how far at the most where no walk leads nearer (a gate's place is its hinge's or its lintel's), in metres.
const TURNS: (f64, f64) = (4.0, 6.0);

/// Has `who` open the locked `what` with its key, which the party holds: once at it, as a player's character walks up to what is clicked. Whether the key is turned (else `who` is on the way).
pub(crate) fn turn(player: &mut Player, who: &str, what: &str, name: &str) -> Result<bool, BridgeError> {
    if from_lock(player, who, what)?.is_none_or(|d| d > TURNS.0) && !crate::play::story::travel::walk_up(player, who, what, TURNS.0, TURNS.1, name)? {
        return Ok(false);
    }
    log_info!(LOG, "{name}: {who} unlocks {what} with its key");
    player.bridge.call("Unlock", &[json!(what), json!(who)])?;
    Ok(true)
}

/// From how hard on a lock asks for a practised hand, and what such a hand comes to without a roll.
const PRACTISED: (i64, i64) = (30, 22);

/// Whether the locked `what` is to be let be for now: nobody of the party opens it but by a twenty on the die, or somebody would see it done (why, where so). It is looked at again
/// once somebody with a surer hand is along. (Eighteen sets of tools broke on the Counting House's vaults in Lae'zel's hand, which comes to 14 where they ask for 30, and Astarion, who comes
/// to 27, sat in the camp, 2026-12-28.)
pub(crate) fn let_be(player: &mut Player, what: &str) -> Result<Option<&'static str>, BridgeError> {
    if out_of_hand(player, what)? {
        return Ok(Some("nobody here has the hand for it"));
    }
    lock::forbidden_hidden(player, what, what)
}

/// Whether `what` is locked so hard that it takes a practised hand, and nobody of the party has one and the tools for it, nor its key.
pub(crate) fn out_of_hand(player: &mut Player, what: &str) -> Result<bool, BridgeError> {
    let class = lock::class(player, what);
    if class.dc < PRACTISED.0 || !player.bridge.is("IsLocked", what)? {
        return Ok(false);
    }
    for key in chart::keys_to(player, what) {
        if let Some(holder) = jars::holder(player, &key)? {
            if player.bridge.in_party(&holder)? {
                return Ok(false);
            }
        }
    }
    let hand = hand(player)?;
    Ok(class.beyond() || hand.is_none_or(|adds| adds + 10 < PRACTISED.1))
}

/// What the surest hand of the party adds to the die at a lock; None where nobody holds tools for one.
fn hand(player: &mut Player) -> Result<Option<i64>, BridgeError> {
    let (mut tools, mut surest) = (false, 0);
    for member in story::party(player)? {
        tools = tools || lock::equipped(player, &member)?;
        let skill = player.bridge.query("CalculatePassiveSkill", &[json!(member), json!("SleightOfHand"), json!(null)])?;
        surest = surest.max(skill.and_then(|a| a.get(2).and_then(serde_json::Value::as_i64)).unwrap_or(0));
    }
    Ok(tools.then_some(surest - 10))
}

/// Has the lock of `what`, which `who` stands before, opened with its key where one of the party holds it, or its key gone for where it lies near and the lock
/// is a hard one, or walked up to. Whether the lock is to wait for any of it.
pub(super) fn first(player: &mut Player, who: &str, what: &str) -> Result<bool, BridgeError> {
    if by_key(player, who, what)? {
        return Ok(true);
    }
    // (And it is picked by a hand at the lock: a door on a way was picked from as far as the way's last step ended.)
    Ok(from_lock(player, who, what)?.is_some_and(|d| d > TURNS.0) && !crate::play::story::travel::walk_up(player, who, what, TURNS.0, TURNS.1, "a lock")?)
}

/// Has the lock of `what` opened with its key, or the key gone for (see [`first`]).
fn by_key(player: &mut Player, who: &str, what: &str) -> Result<bool, BridgeError> {
    // (The four stood a hundred seconds before a door of the House of Hope for a key that nobody was sent for, 2026-12-26.)
    let keys = &mut player.story.loot.keys;
    let halted = |at: Instant| at.elapsed() > HALTED;
    if let Some(errand) = keys.errand.take_if(|e| e.lock == what && halted(e.since) && keys.stepped.is_none_or(halted)) {
        log_info!(LOG, "{}, the key of {what}, is not gone for now: the lock is seen to without it", errand.key);
        keys.left.insert(errand.key);
        return Ok(false);
    }
    if player.story.loot.keys.asked.as_ref().is_some_and(|(lock, at)| lock == what && at.elapsed() < AGAIN) {
        // (Not the errand for another's key: the chest that key lies in is locked itself, and is opened on the way to it.)
        return Ok(player.story.loot.keys.errand.as_ref().is_some_and(|errand| errand.lock == what));
    }
    player.story.loot.keys.asked = Some((what.to_string(), Instant::now()));
    let keys = chart::keys_to(player, what);
    let mut near = Vec::new();
    for key in keys {
        let holder = jars::holder(player, &key)?;
        if let Some(holder) = &holder {
            if player.bridge.in_party(holder)? {
                if !turn(player, who, what, "a lock's key")? {
                    player.story.loot.keys.asked = None;
                }
                return Ok(true);
            }
        }
        if player.state.in_combat() || player.story.loot.keys.left.contains(&key) {
            continue;
        }
        if let Some((_, at)) = lies(player, who, &key)? {
            near.push((key, at));
        }
    }
    let (Some(host), false) = (player.story.host().map(str::to_string), near.is_empty()) else { return Ok(false) };
    let Some(from) = player.bridge.position(&host)? else { return Ok(false) };
    let spots: Vec<Pos> = near.iter().map(|(_, at)| *at).collect();
    let class = lock::class(player, what);
    let hand = hand(player)?;
    let most = worth_walking(class.dc, class.beyond(), hand);
    let ways = story::chart::walks_to(player, &host, from, &spots)?.unwrap_or_default();
    let best = near.into_iter().zip(ways).filter_map(|((key, _), way)| way.filter(|way| *way <= most).map(|way| (way, key))).min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((way, key)) = best else { return Ok(false) };
    log_info!(LOG, "the key of {what} lies {way:.0} m off: {key} is fetched before the lock is picked");
    player.story.loot.keys.errand = Some(Errand::new(key, what.to_string(), way));
    Ok(true)
}

/// Goes on with the key gone for: walked up to and picked up, or taken out of the chest or off the body it lies in, unseen where that is somebody's. The step;
/// None where no key is gone for.
pub(super) fn step(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.state.in_combat() {
        return Ok(None);
    }
    // (One seen by the way is set out for in the same breath: left to the next look, the walk under way took the party up a ladder first, and it stood half a minute there to come down again
    // for the key and go back up, 2026-12-27.)
    if player.story.loot.keys.errand.is_none() {
        gather::by_the_way(player, host)?;
    }
    let Some(Errand { key, lock, since, limit, in_passing }) = player.story.loot.keys.errand.clone() else { return Ok(None) };
    player.story.loot.keys.stepped = Some(Instant::now());
    let holder = jars::holder(player, &key)?;
    if let Some(holder) = &holder {
        if player.bridge.in_party(holder)? {
            log_info!(LOG, "the party has {key}, the key of {lock}");
            (player.story.loot.keys.errand, player.story.loot.keys.asked) = (None, None);
            chart::locks_anew(player);
            // (A chest that waited for it is gone back to, and its walk is timed from now; one left locked is looked at again.)
            let loot = &mut player.story.loot;
            loot.emptied.retain(|cache| *cache != lock);
            if let Some((_, at)) = loot.foraging.as_mut().filter(|(cache, _)| *cache == lock) {
                *at = Instant::now();
            } else {
                gather::open_next(player, host, &lock)?;
            }
            return Ok(Some(Step::Acted("took a lock's key".into())));
        }
    }
    let place = holder.clone().unwrap_or_else(|| key.clone());
    // (Before it, waiting for somebody to look away, nobody gets any nearer: a jeweller's key was left in the moment the fog hid the hand that reached for it, 2026-12-26.)
    let by_it = player.bridge.distance(host, &place)?.is_some_and(|d| d <= REACH.1);
    let refused = player.story.loot.locks.was_seen(&place) && !player.story.loot.locks.may_pick(&place);
    if since.elapsed() >= limit || refused || !by_it && travel::in_vain(player, host, &place) {
        log_info!(LOG, "{key}, the key of {lock}, is left where it is: it was not come by");
        player.story.loot.keys.left.insert(key);
        player.story.loot.keys.errand = None;
        return Ok(None);
    }
    if !travel::walk_up(player, host, &place, REACH.0, REACH.1, NAME)? {
        return Ok(Some(Step::Acted("walking to a lock's key".into())));
    }
    if lock::owned(player, &place)? {
        // (No spell and no waiting for one that is only taken along: three shops' keys cost a fog each in ten minutes, and the third its keeper's life, 2026-12-26.)
        if in_passing && lock::looked_at(player, &place, host)? {
            log_info!(LOG, "{key} is somebody's, and somebody looks: let be");
            player.story.loot.keys.left.insert(key);
            player.story.loot.keys.errand = None;
            return Ok(None);
        }
        if let Some(step) = lock::unseen(player, host, &place, NAME)? {
            return Ok(Some(step));
        }
    }
    if holder.is_none() {
        return Ok(Some(jars::pick_up(player, host, &key, NAME)?.unwrap_or_else(|| Step::Acted("picking up a lock's key".into()))));
    }
    if player.bridge.is("IsLocked", &place)? {
        match lock::pick(player, host, &place)? {
            lock::Picked::Open => {}
            lock::Picked::Underway => return Ok(Some(Step::Acted("opening what a lock's key lies in".into()))),
            lock::Picked::No(why) => {
                log_info!(LOG, "{key}, the key of {lock}, stays in {place}, locked itself ({why})");
                player.story.loot.keys.left.insert(key);
                player.story.loot.keys.errand = None;
                return Ok(None);
            }
        }
    }
    log_info!(LOG, "{host} takes {key} out of {place}");
    player.bridge.call("ToInventory", &[json!(key), json!(host), json!(1), json!(1), json!(0)])?;
    Ok(Some(Step::Acted("took a lock's key out of what held it".into())))
}

/// The spells that hold a door locked until whoever cast them is dead or its lock is picked (`Boosts "Lock()"`, `RemoveEvents
/// "OnLockpickingSucceeded"` in the game's data).
const SEALS: [&str; 3] = ["ARCANE_LOCK", "LOW_BHAALCULTIST_BLOCKEDDOOR", "LOW_CAZADORSPALACE_SINISTERDOOR_ARCANE_LOCK"];

/// No one, as the game's story names it: whoever cast the spell.
const NOBODY: &str = "NULL_00000000-0000-0000-0000-000000000000";

/// Ends the spells that hold `what` locked, its lock picked: the game does so for a lock picked by a click on it, not for one the story
/// unlocks. (The door on the way to Bhaal's temple, sealed by the Farslayer, was picked three times over and stayed locked, and the party
/// was held to be trapped before it, 2026-12-22.)
pub(super) fn unseal(player: &mut Player, what: &str) -> Result<(), BridgeError> {
    for seal in SEALS {
        if player.bridge.has_status(what, seal)? {
            log_info!(LOG, "the spell {seal} on {what} ends with its lock picked");
            player.bridge.call("RemoveStatus", &[json!(what), json!(seal), json!(NOBODY)])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_harder_the_lock_the_farther_its_key_is_walked_for() {
        let walk = |dc| worth_walking(dc, false, None);
        assert!(walk(5) < walk(12) && walk(12) < walk(16) && walk(16) < walk(25) && walk(25) < worth_walking(99, true, Some(17)));
        let practised = |dc| worth_walking(dc, false, Some(17));
        assert!(practised(10) < 10.0 && practised(19) < 10.0 && practised(20) > practised(10) && practised(30) == walk(30), "a sure hand picks it where it stands");
        assert!(Errand::new("key".into(), "lock".into(), 200.0).limit > Errand::new("key".into(), "lock".into(), 10.0).limit);
    }

    #[test]
    fn a_gate_placed_by_its_lintel_is_stood_at_from_its_foot() {
        let gate = [-422.3, 35.2, -1651.0];
        assert!(past_lintel([-421.2, 29.6, -1652.7], gate).is_some_and(|d| d < 2.5));
        assert_eq!(past_lintel([-421.2, 20.0, -1652.7], gate), None, "a floor further down is not at its foot");
        assert_eq!(past_lintel([-421.2, 39.0, -1652.7], gate), None, "nor is the roof over it");
    }
}
