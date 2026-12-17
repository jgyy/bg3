//! Where a thing or somebody is struck from: what is hit from one spot only, and who is not in sight from here.

use std::time::{Duration, Instant};

use super::walkthrough::{Objective, Struck};
use super::{party, travel, LOG};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::budget;
use crate::play::{Player, Step};

/// Whether `obj` is somebody alive whom `who` does not see from where it stands: a wall or a shut door is between them, and the way
/// leads on. (Eighteen fire bolts were cast at Dolor through the door whose opening starts his scene, 2026-12-16.)
pub(super) fn out_of_sight(player: &Player, who: &str, obj: &str) -> Result<bool, BridgeError> {
    Ok(player.bridge.is("IsCharacter", obj)? && !player.bridge.is("IsDead", obj)? && !player.bridge.sees(who, obj)?)
}

/// What is struck from one spot only, with the spot: the Selûnite outpost's moonstone hangs on its statue's staff over the
/// gate and is hit from before the gate, on the bridge's side (tried 2026-12-14: from inside the fort fire bolts, magic
/// missiles and crossbow bolts were all loosed at it and none landed, the statue standing between; one bolt from here broke it).
const STANDS: [(&str, Pos); 1] = [("S_UND_Gem_42fed6e4-c2b9-415f-be94-0e4a0d873c7f", [154.0, 58.8, -219.3])];
/// How far from such a thing the walk to its spot begins (farther off, the thing itself is journeyed to).
pub(super) const STAND_NEAR: f64 = 40.0;
/// How near its spot the striker stands to strike from it.
pub(super) const ON_THE_SPOT: f64 = 1.5;
/// The shot with the bow or crossbow in hand.
pub(super) const WEAPON_SHOT: &str = "Projectile_MainHandAttack";

/// The spot `obj` is struck from, where it is struck from one only.
pub(super) fn stand(obj: &str) -> Option<Pos> {
    STANDS.iter().find(|(thing, _)| same(thing, obj)).map(|(_, spot)| *spot)
}

/// The game's statuses of rubble that takes no harm of a blow under a threshold, each with its threshold: the cave-in
/// over Nere at Grymforge has the middle one and 44 points of life, and a blow of 21 does nothing to it.
const DEBRIS: [(&str, f64); 3] = [("DEBRIS_THRESHOLD_LESSER", 10.0), ("DEBRIS_THRESHOLD", 22.0), ("DEBRIS_THRESHOLD_GREATER", 50.0)];
/// The spell such rubble is broken with: thunder, one of the few harms the game's data lets through to it (the cave-in
/// is immune to slashing, fire and the rest: the host's greatsword did nothing to it), and at one target, so that nobody
/// beside it is harmed (the burst of a smokepowder bomb reaches the gnomes who dig at it, the gnome Barcus among them).
const BREAKER: &str = "Projectile_ChromaticOrb_Thunder";
/// How many dice of eight it rolls from a slot of the first level (one more for each level above).
const BREAKER_DICE: f64 = 3.0;
/// How far under the rubble's threshold the spell's mean harm may lie for a slot to be spent on it (from a slot of the
/// second level one cast in four breaks through the cave-in's 22; from the third, one in two; from the fourth, four in five).
const BREAKER_SHORT: f64 = 4.5;
/// How long a spell cast at rubble is given to fly and land before the next is cast.
const BREACH_EVERY: Duration = Duration::from_secs(6);

/// Up to which threshold rubble is struck with the weapons in hand, where nobody knows the spell.
const BLOW: f64 = 10.0;
/// How many such blows are struck in all.
const BLOWS: u32 = 12;

/// The harm under which a blow does nothing to `obj`, where it is such rubble (see [`DEBRIS`]).
pub(super) fn threshold(player: &Player, obj: &str) -> Result<Option<f64>, BridgeError> {
    for (status, least) in DEBRIS {
        if player.bridge.has_status(obj, status)? {
            return Ok(Some(least));
        }
    }
    Ok(None)
}

/// Breaks the rubble `obj`, which a blow under `least` does nothing to: whoever of the party knows [`BREAKER`] casts it
/// at it from the highest slot it has left that may break through (written down as in a fight: the story's calls
/// charge nothing), one cast after another until it falls. With the slots gone the party rests and takes it up again.
pub(super) fn breach(player: &mut Player, o: &Objective, obj: &str, least: f64) -> Result<Step, BridgeError> {
    if player.story.uses.0 == o.name && player.story.used_at.is_some_and(|t| t.elapsed() < BREACH_EVERY.div_f64(player.speed.max(1.0))) {
        return Ok(Step::Waited(format!("{}: a spell is on its way", o.name)));
    }
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    let base = player.combat.costs.of(BREAKER);
    let mut known = false;
    for member in party(player)? {
        if !player.bridge.has_spell(&member, BREAKER)? || player.bridge.hitpoints(&member)? == Some(0) {
            continue;
        }
        known = true;
        for slot in (1..=6_i64).rev() {
            let mean = 4.5 * (BREAKER_DICE + (slot - 1) as f64);
            if mean < least - BREAKER_SHORT {
                break;
            }
            // (`payable` goes on to a higher slot where this level's are gone: those were asked about already.)
            let asked = budget::Cost { slot: Some(slot), ..base.clone() };
            let Some(paid) = budget::payable(player, &member, BREAKER, &asked, 0.0)?.filter(|paid| paid.slot == Some(slot)) else { continue };
            let order = player.combat.costs.ordered(BREAKER, paid.slot);
            let times = if player.story.uses.0 == o.name { player.story.uses.1 + 1 } else { 1 };
            log_info!(LOG, "{}: {member} casts {order} at {obj} (a blow under {least:.0} does nothing to it; cast {times})", o.name);
            player.combat.ledger.charge(&member, &paid, BREAKER);
            player.bridge.use_spell(&member, &order, obj)?;
            player.story.uses = (o.name, times);
            player.story.used_at = Some(Instant::now());
            return Ok(Step::Acted(format!("{}: cast {order}", o.name)));
        }
    }
    if known {
        // (The slots that break through are spent: a night's rest brings them back, and the rubble is no better for it.)
        if player.story.upkeep.rest_again(o.name) {
            log_info!(LOG, "{}: no slot left that breaks through {obj}: a long rest, then on with it", o.name);
        }
        return Ok(Step::Waited(format!("{}: no slot left for it", o.name)));
    }
    // (What a blow of ten harms falls to a sword: the chain Valeria hangs by has ten points of life in all. Each of the party in turn, the
    // game choosing the weapon in hand.)
    let blows = if player.story.uses.0 == o.name { player.story.uses.1 } else { 0 };
    let members = party(player)?;
    if least <= BLOW && blows < BLOWS && !members.is_empty() {
        let member = &members[usize::try_from(blows).unwrap_or(0) % members.len()];
        log_info!(LOG, "{}: {member} strikes at {obj} (a blow under {least:.0} does nothing to it; blow {})", o.name, blows + 1);
        player.bridge.attack(member, obj)?;
        player.story.uses = (o.name, blows + 1);
        player.story.used_at = Some(Instant::now());
        return Ok(Step::Acted(format!("{}: struck at it", o.name)));
    }
    log_info!(LOG, "{}: nobody in the party knows {BREAKER}, and nothing else it has breaks {obj}: given up", o.name);
    player.story.give_up(o.name);
    Ok(Step::Acted(format!("gave up on {}", o.name)))
}

/// The spells of lightning, the cheapest first; the orb last (it leaves lightning on the ground it bursts over) but for the touch (it
/// takes whoever casts it up to the thing).
const LIGHTNING: [&str; 5] = ["Projectile_WitchBolt", "Zone_LightningBolt", "Projectile_ChainLightning", "Projectile_ChromaticOrb_Lightning", "Target_ShockingGrasp"];
/// How long a cast is given to land before the next.
const SHOCK_EVERY: Duration = Duration::from_secs(3);
/// How many casts at each thing are tried in all.
const SHOCKS: u32 = 8;
/// How near the spot before the wall each of the party stands before the first cast, and how near the one behind it they are through.
const BEFORE: (f64, f64) = (5.0, 6.0);
/// From how far off the wall the host walks up to it by the map.
const NEAR_THE_WALL: f64 = 9.0;
/// How long the party is given to gather before it.
const GATHERS: Duration = Duration::from_secs(12);
/// How often the party is sent to either spot.
const SEND_EVERY: Duration = Duration::from_secs(2);

/// Sends each of `members` who stands farther than `near` from `spot` there, now and then. How many are still on their way.
fn send(player: &mut Player, members: &[String], spot: Pos, near: f64) -> Result<usize, BridgeError> {
    let mut off = Vec::new();
    for member in members {
        if player.bridge.position(member)?.is_some_and(|at| flat_distance(at, spot) > near) {
            off.push(member.clone());
        }
    }
    if player.story.used_at.is_none_or(|t| t.elapsed() >= SEND_EVERY) {
        for member in &off {
            player.bridge.move_to(member, spot, "Run", "bg3bot_wall")?;
        }
        player.story.used_at = Some(Instant::now());
    }
    Ok(off.len())
}

/// Strikes what opens a wall with lightning, one thing after the other, the party standing by the wall, and sends everybody through it the
/// moment it is open: it shuts again by itself. Whoever of the party knows a spell of lightning and can pay for it casts it, another
/// spell at each round of the things (which of them they answer to is not told). (The wall to the Wyrmway stood open fourteen seconds,
/// the party turning away from it meanwhile, as no way over the map led through: 2026-12-17.)
pub(super) fn shock(player: &mut Player, who: &str, o: &Objective, struck: &Struck) -> Result<Step, BridgeError> {
    let members = party(player)?;
    if player.bridge.is("IsOpened", struck.wall)? {
        let left = send(player, &members, struck.beyond, BEFORE.1)?;
        return Ok(Step::Acted(format!("{}: through the wall, {left} on their way", o.name)));
    }
    if player.bridge.position(who)?.is_some_and(|at| flat_distance(at, struck.before) > NEAR_THE_WALL) && travel::hop(player, who, struck.things[0], o.name)? {
        player.story.gathers_since = None;
        return Ok(Step::Acted(format!("{}: walking up to the wall", o.name)));
    }
    let (named, times) = (player.story.uses.0 == o.name, player.story.uses.1);
    let times = if named { times } else { 0 };
    let left = if times == 0 { send(player, &members, struck.before, BEFORE.0)? } else { 0 };
    let waited = left > 0 && player.story.gathers_since.get_or_insert_with(Instant::now).elapsed() > GATHERS;
    if left > 0 && !waited {
        return Ok(Step::Waited(format!("{}: {left} of the party on their way to the wall", o.name)));
    }
    if named && player.story.used_at.is_some_and(|t| t.elapsed() < SHOCK_EVERY.div_f64(player.speed.max(1.0))) {
        return Ok(Step::Waited(format!("{}: a spell is on its way", o.name)));
    }
    let (turn, count) = (usize::try_from(times).unwrap_or(0), struck.things.len().max(1));
    let Some(thing) = struck.things.get(turn % count).filter(|_| turn < count * SHOCKS as usize) else {
        log_info!(LOG, "{}: {times} casts of lightning brought nothing: given up", o.name);
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    };
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    let mut casts = Vec::new();
    for spell in LIGHTNING {
        let base = player.combat.costs.of(spell);
        for member in &members {
            if !player.bridge.has_spell(member, spell)? || player.bridge.hitpoints(member)? == Some(0) {
                continue;
            }
            if let Some(paid) = budget::payable(player, member, spell, &base, 0.0)? {
                casts.push((member.clone(), spell, paid));
                break;
            }
        }
    }
    if casts.is_empty() {
        if player.story.upkeep.rest_again(o.name) {
            log_info!(LOG, "{}: nobody has lightning left to cast: a long rest, then on with it", o.name);
        } else {
            log_info!(LOG, "{}: nobody in the party casts lightning: given up", o.name);
            player.story.give_up(o.name);
        }
        return Ok(Step::Waited(format!("{}: no lightning at hand", o.name)));
    }
    let (member, spell, paid) = casts.swap_remove(turn / count % casts.len());
    let order = player.combat.costs.ordered(spell, paid.slot);
    log_info!(LOG, "{}: {member} casts {order} at {thing} (cast {})", o.name, times + 1);
    player.combat.ledger.charge(&member, &paid, spell);
    player.bridge.use_spell(&member, &order, thing)?;
    player.story.uses = (o.name, times + 1);
    player.story.used_at = Some(Instant::now());
    Ok(Step::Acted(format!("{}: cast {order}", o.name)))
}
