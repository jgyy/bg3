//! Where a thing or somebody is struck from: what is hit from one spot only, and who is not in sight from here.

use std::time::{Duration, Instant};

use serde_json::json;

use super::walkthrough::{Gap, Objective, Struck};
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

/// How long a side matter whose foe lies dead, and is not done by that, is pursued: the body is searched, and that is all there is to do.
const DEAD_FOE_OPTIONAL: Duration = Duration::from_secs(60);
/// The same for an objective of the main line (a longer stay: a body the story wakes takes a few tries).
const DEAD_FOE_MAIN: Duration = Duration::from_secs(120);

/// Gives the objective up when its foe lies dead and the objective is still not done by it (a flag the story sets for itself, a step it never
/// tells: the body was searched again and again for the length of the patience, and a Done that the death does not bring about never comes).
/// A side matter is given up for nothing, a main one only given up (taken up again on a trip back). Whether it was given up.
pub(super) fn dead_foe_left(player: &mut Player, o: &Objective, obj: &str) -> bool {
    let patience = if o.optional { DEAD_FOE_OPTIONAL } else { DEAD_FOE_MAIN };
    if !player.story.current.is_some_and(|(name, since)| name == o.name && since.elapsed() > patience) {
        return false;
    }
    log_info!(LOG, "{}: {obj} is dead and the objective is not done by it: given up", o.name);
    if o.optional {
        player.story.give_up_for_nothing(o.name);
    } else {
        player.story.give_up(o.name);
    }
    true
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

/// How long a spell cast from afar at a thing is given to fly and land once the game tells it cast, and how long at most before the next is
/// cast (one ordered sooner calls the one under way off: six fire bolts were ordered at the painting of Justice in half a second, and eight
/// at the barrel before the burning inn's counsellor in fifteen seconds left it standing, 2026-12-17).
const SHOT_EVERY: (Duration, Duration) = (Duration::from_millis(1200), Duration::from_secs(6));
/// How many casts of one spell in a row that leave a thing as it was it is given before that spell is cast at it no more.
const IN_VAIN: u32 = 2;
/// How long a blow at a thing is given to land before the next is ordered (one ordered sooner, or a walk, calls it off: the rubble before
/// the burning inn's door was struck at and walked up to by turns for half a minute, 2026-12-17).
pub(super) const BLOW_EVERY: Duration = Duration::from_millis(2500);

/// The casts from afar and blows at things for an objective: the cast under way, the spells that did nothing to what they were cast at,
/// and when the last blow was ordered.
#[derive(Debug, Clone, Default)]
pub(crate) struct Shot {
    /// the cast under way: who cast what at what, the thing's hit points then, and the events' cursor when it was ordered
    flying: Option<(String, String, String, Option<i64>, i64)>,
    /// each spell and thing it was cast at, with how many of its casts in a row left the thing as it was
    idle: Vec<(String, String, u32)>,
    /// when the last blow at a thing was ordered
    pub(super) blow: Option<Instant>,
    /// the thing the blows went to last, and how many it has had in a row
    blows: Option<(String, u32)>,
    /// a spot on the way in to rubble that a burst at it does not reach: the rubble, and the spot the party backs off to before an explosive
    /// laid by it is set off
    way_in: Option<(String, Pos)>,
    /// when the party was last sent off out of a laid explosive's reach
    backing: Option<Instant>,
    /// since when somebody not of the party has stood in the reach of the explosive laid by the rubble
    crowded: Option<Instant>,
    /// the rubble bombs were thrown at, how many, and when the last was
    bombed: Option<(String, u32, Instant)>,
    /// the bomb's throw under way: who throws it, and the events' cursor when it was ordered (the bomb leaves the pack once the game tells it thrown)
    throwing: Option<(String, i64)>,
    /// the bomb laid before rubble to warn off those who stand by it: the rubble, the bomb, and when it was laid
    warned: Option<(String, String, Instant)>,
}

impl Shot {
    /// Whether `spell` did nothing to `obj` cast after cast, and is not cast at it again.
    pub(super) fn useless(&self, spell: &str, obj: &str) -> bool {
        self.idle.iter().any(|(s, o, times)| s == spell && o == obj && *times >= 2 * IN_VAIN)
    }
}
/// How many casts from afar a thing is given that leave it whole before they are left off, and how many it is given at most (fifteen
/// fire bolts at the painting of Justice did nothing, 2026-12-17: the trial is won by hanging the painting, bg3.wiki, The Wyrmway).
const SHOTS: (u32, u32) = (3, 8);

/// Up to which threshold rubble is struck with the weapons in hand, where nobody knows the spell.
const BLOW: f64 = 10.0;
/// How many such blows are struck in all.
const BLOWS: u32 = 12;

/// How many blows in a row a thing no blow breaks is given before it is left.
const BLOWS_IN_VAIN: u32 = 4;

/// Orders `who`'s blow at `obj` for the objective `o`. False once a thing no blow breaks (one without hit points) has had its blows: the objective is given up. (The
/// rusted statue of the sunset, loosened by the first blast at it, was struck at for a minute more, its step done by the statue's facing alone: the user, 2026-12-20,
/// "character standing there doing nothing".)
pub(super) fn strike(player: &mut Player, o: &Objective, who: &str, obj: &str) -> Result<bool, BridgeError> {
    let had = player.story.shot.blows.as_ref().filter(|(at, _)| same(at, obj)).map_or(0, |(_, n)| *n);
    if had >= BLOWS_IN_VAIN && !player.bridge.is("IsCharacter", obj)? {
        let whole = player.bridge.query("GetHitpoints", &[serde_json::json!(obj), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(serde_json::Value::as_i64)).unwrap_or(0);
        if whole <= 0 {
            log_info!(LOG, "{}: {obj} has had {had} blows and no blow breaks it: given up", o.name);
            player.story.shot.blows = None;
            player.story.give_up(o.name);
            return Ok(false);
        }
    }
    log_info!(LOG, "{}: {who} attacks {obj}", o.name);
    player.bridge.attack(who, obj)?;
    player.story.shot.blow = Some(Instant::now());
    player.story.shot.blows = Some((obj.to_string(), had + 1));
    Ok(true)
}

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
pub(super) fn breach(player: &mut Player, o: &Objective, who: &str, obj: &str, least: f64) -> Result<Step, BridgeError> {
    // (What the weapons in hand do not break, an explosive the party carries does, before any slot is spent on it.)
    if least > BLOW {
        if let Some(step) = blast(player, o, who, obj)? {
            return Ok(step);
        }
    }
    // (Then force, which such walls and rubble take whole or twice over: the warlock's blast, which costs nothing, and a smokepowder bomb thrown at it.)
    if let Some(step) = force(player, o, who, obj, least)? {
        return Ok(step);
    }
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
    let blows = if player.story.uses.0 == o.name { player.story.uses.1 } else { 0 };
    // (A door whose threshold the weapons in hand reach is struck with them where the slots are spent: a night is no way at the burning inn, whose
    // counsellor it burns, and the party waited for it ninety seconds and more, 2026-12-18. bg3.wiki: the door is to be broken down, or picked.)
    let weapons = least <= BLOW && blows < BLOWS;
    if known && !weapons {
        // (The slots that break through are spent: a night's rest brings them back, and the rubble is no better for it. Said once; with no night
        // to be had the objective is given up, not waited on for ever.)
        let first = !player.story.upkeep.resting_called(o.name);
        if !player.story.holding_inn.0 && player.story.upkeep.rest_for(o.name) {
            if first {
                log_info!(LOG, "{}: no slot left that breaks through {obj}: a long rest, then on with it", o.name);
            }
            return Ok(Step::Waited(format!("{}: no slot left for it", o.name)));
        }
        log_info!(LOG, "{}: no slot left that breaks through {obj}, and no night is to be had: given up", o.name);
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    }
    // (What a blow of ten harms falls to a sword: the chain Valeria hangs by has ten points of life in all. Each of the party in turn, the
    // game choosing the weapon in hand.)
    let members = party(player)?;
    if weapons && !members.is_empty() {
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

/// The cantrip of force a cracked wall is struck with: a stone wall takes force twice over and slashing, fire and the rest not at all, piercing by half
/// (`OBJ_Destr_Wall_Stone`: 22 points of life, and no blow under 10), so that a rapier, a greataxe and a dagger did nothing to the hidden wall of Moonrise's
/// cellar in twelve blows (the user, 2026-12-20: "find better ways to destroy cracked wall"), where one beam of the blast, 1d10 of force doubled, breaks through.
const FORCE: &str = "Projectile_EldritchBlast";
/// The smokepowder bomb, and the spell of its burst: 3d4+9 of force, and to what has a threshold 6d4+18 (`Projectile_Bomb`): never under 24, more than the
/// cave-in's 22. Thrown, as a grenade is in a fight (lying on the ground it only breaks: its template has no burst of its own).
const BOMB: (&str, &str) = ("GRN_Bomb_A_278271f9-3fbc-4cf7-a5dc-b36527f521b2", "Projectile_Grenade_Bomb");
/// How far its burst reaches, in metres, with room.
const BOMB_BURST: f64 = 5.0;
/// How far before the rubble's middle, towards whoever throws it, a bomb may burst, in metres: on the rubble's near face (the cave-in's lies six metres before
/// its middle, where the gnomes dig at it and the ground ends).
const BOMB_SHORT: f64 = 6.5;
/// Up to which threshold a bomb is thrown at rubble.
const BOMB_BREAKS: f64 = 22.0;
/// From how far off the rubble's middle one is thrown, in metres: out of its burst's reach with room for those who stand about the thrower, and within a
/// throw. Thrown from where the thrower stands, never with a walk up: one ordered 14 m off had the host walk up to the cave-in to throw it, the others with it,
/// and it burst among them and the gnomes (the gnome Barcus dead, two of the party hurt, the duergar set on the party, a save loaded twice over, 2026-12-20:
/// "make it such that allies are not killed").
const BOMB_FROM: (f64, f64) = (13.5, 16.5);
/// How long a bomb thrown is given to fly and burst before the rubble is looked at again.
const BOMB_LANDS: Duration = Duration::from_secs(8);
/// How many are thrown at one thing at most (the cave-in over Nere, 44 points of life, falls to two).
const BOMBS: u32 = 3;
/// How long those who stand by the rubble are given to step away once a bomb is laid before it: the gnomes who dig at the cave-in run for cover from an
/// explosive laid there (`UND_DebrisCleaners.ann`: the story's flag of explosives set, raised by one of them lying in its trigger; "Get back - one spark and
/// it'll blow!"), and come back to their digging when it is taken away.
const BOMB_WARNS: Duration = Duration::from_secs(25);

/// How far `p` is from where a bomb thrown from `from` at the rubble at `rubble` may burst: anywhere on the last [`BOMB_SHORT`] metres of its flight.
fn off_the_burst(p: Pos, rubble: Pos, from: Pos) -> f64 {
    let (dx, dz) = (from[0] - rubble[0], from[2] - rubble[2]);
    let len = (dx * dx + dz * dz).sqrt().max(0.1);
    let along = (((p[0] - rubble[0]) * dx + (p[2] - rubble[2]) * dz) / len).clamp(0.0, BOMB_SHORT.min(len));
    flat_distance(p, [rubble[0] + dx / len * along, rubble[1], rubble[2] + dz / len * along])
}

/// Breaks the rubble `obj` with force, where the party has it: whoever knows [`FORCE`] casts it at a wall the weapons' threshold guards, cast after cast while
/// it harms it; then a smokepowder bomb the party carries is thrown at it, from out of its burst's reach and with nobody in it: where somebody not of the
/// party stands there, one bomb is laid before the rubble first, as a player warns the diggers off, and the other thrown once they are gone (never while they
/// stay). None where neither is to be had, or neither did it.
fn force(player: &mut Player, o: &Objective, who: &str, obj: &str, least: f64) -> Result<Option<Step>, BridgeError> {
    let members = party(player)?;
    if least <= BLOW && !player.story.shot.useless(FORCE, obj) {
        let mut casters = vec![who.to_string()];
        casters.extend(members.iter().filter(|m| !same(m, who)).cloned());
        for caster in casters {
            if player.bridge.has_spell(&caster, FORCE)? && player.bridge.hitpoints(&caster)? != Some(0) {
                if let Some(step) = shoot(player, o, &caster, FORCE, obj)? {
                    return Ok(Some(step));
                }
                break;
            }
        }
    }
    let thrown = player.story.shot.bombed.as_ref().filter(|(at, _, _)| same(at, obj)).map_or(0, |(_, n, _)| *n);
    if least > BOMB_BREAKS {
        return Ok(None);
    }
    let speed = player.speed.max(1.0);
    // (Its whole flight and burst, by the clock: a second was thrown four seconds after the first, which broke the wall, 2026-12-20.)
    if player.story.shot.bombed.as_ref().is_some_and(|(at, _, when)| same(at, obj) && when.elapsed() < BOMB_LANDS) {
        return Ok(Some(Step::Waited(format!("{}: a bomb is on its way", o.name))));
    }
    let amount = |player: &Player, item: &str| -> Result<i64, BridgeError> {
        Ok(player
            .bridge
            .query("GetStackAmount", &[serde_json::json!(item), serde_json::Value::Null, serde_json::Value::Null])?
            // (The game answers with two numbers, the stack's count the second: read by the first alone, three bombs were one, and the party went to the camp for a
            // second it already had, 2026-12-20.)
            .map(|a| a.iter().skip(1).filter_map(serde_json::Value::as_i64).max().unwrap_or(1))
            .unwrap_or(1)
            .max(1))
    };
    let mut carried: Vec<(String, String, i64)> = Vec::new();
    for member in &members {
        if let Some(item) = player.bridge.item_in_inventory(BOMB.0, member)? {
            let n = amount(player, &item)?;
            carried.push((member.clone(), item, n));
        }
    }
    // (The throw the game told of takes the bomb out of the pack, as the hand that throws it does: one it never made, out of a throw's reach, leaves it there.)
    if let Some((by, seq)) = player.story.shot.throwing.take() {
        let told = player.state.casts.get(crate::bridge::osi::guid(&by)).is_some_and(|casts| casts.iter().any(|c| c.seq > seq && c.spell == BOMB.1 && !c.refused));
        if told {
            if let Some((holder, _, _)) = carried.first() {
                player.bridge.call("TemplateRemoveFrom", &[serde_json::json!(BOMB.0), serde_json::json!(holder), serde_json::json!(1)])?;
            }
            return Ok(Some(Step::Acted(format!("{}: a bomb has burst", o.name))));
        }
        log_info!(LOG, "{}: {by} did not throw the bomb at {obj} from where it stood: out of a throw's reach, or out of sight", o.name);
    }
    if thrown >= BOMBS || carried.is_empty() {
        return Ok(None);
    }
    let (Some(rubble), Some(here)) = (player.bridge.position(obj)?, player.bridge.position(who)?) else { return Ok(None) };
    // (Where it is thrown from: on the way the party came in by, a throw off the rubble's middle.)
    let towards = match &player.story.shot.way_in {
        Some((r, spot)) if same(r, obj) => *spot,
        _ => here,
    };
    let (dx, dz) = (towards[0] - rubble[0], towards[2] - rubble[2]);
    let len = (dx * dx + dz * dz).sqrt().max(0.1);
    let off = len.clamp(BOMB_FROM.0 + 0.5, BOMB_FROM.1 - 0.5);
    let from = [rubble[0] + dx / len * off, towards[1], rubble[2] + dz / len * off];
    // (Nobody but the party where it may burst: the gnomes who dig at the cave-in and the duergar who watch them are not to be harmed.)
    let mut bystanders = Vec::new();
    for other in player.bridge.characters_around(obj, BOMB_SHORT + BOMB_BURST + 1.0)? {
        if !player.bridge.in_party(&other)?
            && !player.bridge.is("IsDead", &other)?
            && player.bridge.on_stage(&other)?
            && player.bridge.position(&other)?.is_some_and(|p| off_the_burst(p, rubble, from) < BOMB_BURST)
        {
            bystanders.push(other);
        }
    }
    let back_off = |player: &mut Player, why: &str| -> Result<Step, BridgeError> {
        if player.story.shot.backing.is_some_and(|t| t.elapsed() < BACK_EVERY.div_f64(speed)) {
            return Ok(Step::Waited(format!("{}: {why}", o.name)));
        }
        log_info!(LOG, "{}: the party stands off from {obj} for a bomb thrown at it, at [{:.0}, {:.0}, {:.0}]", o.name, from[0], from[1], from[2]);
        player.story.shot.backing = Some(Instant::now());
        travel::walk_to(player, who, from, "BackedOff")?;
        Ok(Step::Acted(format!("{}: {why}", o.name)))
    };
    if !bystanders.is_empty() {
        let laid = player.story.shot.warned.as_ref().filter(|(at, _, _)| same(at, obj)).map(|(_, item, when)| (item.clone(), *when));
        let Some((item, when)) = laid else {
            // (One to lay and one to throw.)
            if carried.iter().map(|c| c.2).sum::<i64>() < 2 {
                // (A second one in the camp's chest is fetched with a night there: the camp's own step takes it out.)
                let in_chest = match player.pack.chest.clone() {
                    Some(chest) => player.bridge.inventory(&chest)?.iter().any(|item| item.contains(BOMB_KIND)),
                    None => true,
                };
                let first = !player.story.upkeep.resting_called(o.name);
                if in_chest && !player.story.holding_inn.0 && player.story.upkeep.rest_for(o.name) {
                    if first {
                        log_info!(
                            LOG,
                            "{}: {} stand where a bomb thrown at {obj} bursts, and the second bomb, to warn them off with, lies in the camp: a night there, then on with it",
                            o.name,
                            bystanders.join(", ")
                        );
                    }
                    return Ok(Some(Step::Waited(format!("{}: to the camp for a second bomb", o.name))));
                }
                log_info!(LOG, "{}: no bomb is thrown at {obj}: {} stand where it bursts, and the party has no second bomb to warn them off with", o.name, bystanders.join(", "));
                return Ok(None);
            }
            // (The host carries one alone up to the rubble: a stack is dropped whole.)
            return match carried.iter().find(|c| same(&c.0, who)) {
                None => {
                    let (holder, item, _) = &carried[0];
                    log_info!(LOG, "{}: {holder} hands {item} to {who}", o.name);
                    player.bridge.call("ToInventory", &[serde_json::json!(item), serde_json::json!(who), serde_json::json!(1), serde_json::json!(0), serde_json::json!(0)])?;
                    Ok(Some(Step::Acted(format!("{}: handed a bomb over", o.name))))
                }
                Some((_, item, n)) if *n > 1 => {
                    let Some(other) = members.iter().find(|m| !same(m, who)) else { return Ok(None) };
                    log_info!(LOG, "{}: {who} hands {} of {item} to {other}", o.name, n - 1);
                    player.bridge.call("ToInventory", &[serde_json::json!(item), serde_json::json!(other), serde_json::json!(n - 1), serde_json::json!(0), serde_json::json!(0)])?;
                    Ok(Some(Step::Acted(format!("{}: handed the other bombs over", o.name))))
                }
                Some((_, item, _)) => {
                    if !travel::walk_up(player, who, obj, LAY.0, LAY.1, o.name)? {
                        return Ok(Some(Step::Acted(format!("{}: carrying a bomb up", o.name))));
                    }
                    log_info!(LOG, "{}: {who} lays {item} before {obj}, to warn off {} who stand where a bomb thrown at it bursts", o.name, bystanders.join(", "));
                    player.bridge.call("Drop", &[serde_json::json!(item)])?;
                    player.story.shot.warned = Some((obj.to_string(), item.clone(), Instant::now()));
                    player.story.shot.backing = None;
                    Ok(Some(Step::Acted(format!("{}: laid a bomb", o.name))))
                }
            };
        };
        if when.elapsed() < BOMB_WARNS.div_f64(speed) {
            return back_off(player, "those by the rubble step away").map(Some);
        }
        log_info!(LOG, "{}: {} stand by {obj} still, {item} laid before it: no bomb is thrown at it", o.name, bystanders.join(", "));
        return Ok(None);
    }
    // (Everybody of the party out of its burst, and the host a throw off: it walks off from the rubble, the others after it.)
    let mut near = false;
    for member in &members {
        near |= player.bridge.position(member)?.is_some_and(|p| off_the_burst(p, rubble, from) < BOMB_BURST + 0.5);
    }
    let away = flat_distance(here, rubble);
    if near || !(BOMB_FROM.0..=BOMB_FROM.1).contains(&away) {
        return back_off(player, "standing off for the throw").map(Some);
    }
    // (Each of the party in turn, the host first: a stronger arm throws farther.)
    let mut throwers = vec![who.to_string()];
    throwers.extend(members.iter().filter(|m| !same(m, who)).cloned());
    let thrower = throwers[usize::try_from(thrown).unwrap_or(0) % throwers.len()].clone();
    log_info!(
        LOG,
        "{}: {thrower} throws a smokepowder bomb at {obj} from {away:.0} m (a blow under {least:.0} does nothing to it; bomb {}; {:?} hit points)",
        o.name,
        thrown + 1,
        player.bridge.hitpoints(obj)?
    );
    player.bridge.use_spell_here(&thrower, BOMB.1, obj)?;
    player.story.shot.throwing = Some((thrower, player.state.cursor));
    player.story.shot.bombed = Some((obj.to_string(), thrown + 1, Instant::now()));
    player.story.used_at = Some(Instant::now());
    Ok(Some(Step::Acted(format!("{}: threw a bomb", o.name))))
}

/// The flag of the cave-in over Nere cleared, and that of the first act's lands shut for good.
const BOMBS_UNTIL: [&str; 2] = [super::walkthrough::CAVE_IN_CLEARED, "Act2_PointOfNoReturnReached_a3155f30-b8f3-4db5-ac21-d3036f4426e3"];
/// A part of the name of every smokepowder bomb.
pub(crate) const BOMB_KIND: &str = "GRN_Bomb_A";

/// Whether the party's smokepowder bombs are kept for the cave-in over Nere, which nothing else it has breaks (two of them: one laid to warn the gnomes off,
/// one thrown): while it stands and can be gone to, none is thrown in a fight, sold or left in the camp's chest.
pub(crate) fn bombs_owed(player: &Player) -> Result<bool, BridgeError> {
    for flag in BOMBS_UNTIL {
        if player
            .bridge
            .query("GetFlag", &[serde_json::json!(flag), serde_json::json!("NULL_00000000-0000-0000-0000-000000000000"), serde_json::Value::Null])?
            .and_then(|a| a.get(2).and_then(serde_json::Value::as_i64))
            == Some(1)
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The explosives that break rubble no blow of the party's harms, laid by it in this order: Philomeen's vial of runepowder (its burst harms
/// rubble 23 more than anything else, 5d4+41 of force in all, `Projectile_UND_Runepowder_Vial_Explosion`: the cave-in over Nere, 44 points of
/// life, falls to it at once), then the two satchels of smokepowder in Grymforge's hidden stash (bg3.wiki, Find Explosives; a smokepowder
/// burst harms rubble 8d4+36, `Projectile_Barrel_Explosion_Smokepowder`). The cave-in takes force, thunder and bludgeoning whole, piercing by
/// half and nothing else (`OBJ_CaveIn`), and no blow under 22 at all: none of the party's spells but a high orb of thunder breaks it.
const EXPLOSIVES: [&str; 3] = [
    "S_UND_Runepowder_Vial_9e5ca2ed-e305-44b7-a65f-35d39fe5fa2a",
    "S_UND_Satchel_Smokepowder_01_dc4b21ae-2483-476b-8a7c-00ee136ce8f9",
    "S_UND_Satchel_Smokepowder_02_b6222ce2-e4cb-4ede-abfe-83b2c14c9837",
];
/// How far a burst of one reaches, in metres (`Projectile_Barrel_Explosion`'s radius, which the vial's and the smokepowder's inherit).
const BLAST: f64 = 6.0;
/// How near the rubble the host lays one, in metres, and how near at most where no walk leads nearer (the burst reaches the rubble from
/// either). (Seven: the ground of Nere's hall ends 6.4 m from the cave-in, where the story's own trigger for explosives lies, (-634.2, 17.6, 309.35);
/// the host stood there 15 s and gave the rubble up, 2026-12-19.)
const LAY: (f64, f64) = (2.5, 7.0);
/// How far from a laid one everybody of the party stands before it is set off, in metres (out of its burst's reach, with room).
const CLEAR_OF: f64 = 9.0;
/// How far from the rubble a spot on the way in to it is noted for the party to back off to, in metres (the cantrips it is set off with
/// reach eighteen).
const WAY_IN: (f64, f64) = (11.0, 15.0);
/// How far the host backs off from a laid one where no spot on the way in was noted, in metres.
const BACK_OFF: f64 = 12.0;
/// How often the walk off out of a laid one's reach is ordered again.
const BACK_EVERY: Duration = Duration::from_secs(2);
/// How long somebody not of the party is given to step out of a laid one's reach (the gnome who digs at the cave-in cries "Get back - one
/// spark and it'll blow!" as one is laid there, UND_GnomeWorkerDaffy_AD_BarrelPlaced) before the rubble is left for now: nobody beside it
/// is to be harmed (the gnomes and the duergar who watch them; the gnomes all dead, the duergar turn on the party).
const STEP_AWAY: Duration = Duration::from_secs(10);
/// The cantrips a laid one is set off with from afar, the surest first: the bag of powder has four points of life and takes fire twice
/// over, force and cold by half (`OBJ_Bag_BlackPowder`).
const KINDLING: [&str; 3] = ["Projectile_FireBolt", "Projectile_EldritchBlast", "Projectile_RayOfFrost"];

/// Notes where `who` passes on its way in to `obj`, where that is out of reach of a burst at it: the spot the party backs off to before an
/// explosive laid by it is set off.
pub(super) fn way_in(player: &mut Player, who: &str, obj: &str) -> Result<(), BridgeError> {
    if player.bridge.distance(who, obj)?.is_some_and(|d| (WAY_IN.0..=WAY_IN.1).contains(&d)) {
        if let Some(at) = player.bridge.position(who)? {
            player.story.shot.way_in = Some((obj.to_string(), at));
        }
    }
    Ok(())
}

/// The party member who holds `item`, if one does.
fn holder(player: &Player, item: &str) -> Result<Option<String>, BridgeError> {
    let holder = player.bridge.query("GetInventoryOwner", &[serde_json::json!(item), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(serde_json::Value::as_str).map(str::to_string));
    match holder.filter(|h| !h.is_empty() && !h.starts_with("NULL_")) {
        Some(h) if player.bridge.in_party(&h)? => Ok(Some(h)),
        _ => Ok(None),
    }
}

/// The distance between two positions, height counted.
fn apart(a: Pos, b: Pos) -> f64 {
    (flat_distance(a, b).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// Breaks the rubble `obj` with an explosive (see [`EXPLOSIVES`]), as a player does (bg3.wiki, Free True Soul Nere: laid on the rubble, the
/// gnomes let run, set off from afar): the host carries one up to the rubble and drops it at its feet (`Drop`, as a player drops a thing out
/// of the pack), the party backs off out of its burst's reach to the spot it came in by, and it is set off from there with a cantrip. While
/// somebody not of the party stands in its reach it is not set off: given [`STEP_AWAY`], then the rubble is left for now. None where the
/// party has none, laid or carried.
fn blast(player: &mut Player, o: &Objective, who: &str, obj: &str) -> Result<Option<Step>, BridgeError> {
    let Some(rubble) = player.bridge.position(obj)? else { return Ok(None) };
    let mut carried = None;
    let mut laid = None;
    for item in EXPLOSIVES {
        if let Some(h) = holder(player, item)? {
            carried = carried.or(Some((item, h)));
        // (Laid where the host stood: up to [`LAY`] from the rubble. One laid 6 m off was taken for none, the rubble given up and the satchel picked up
        // again, 2026-12-19.)
        } else if let Some(at) = player.bridge.position(item)?.filter(|at| apart(*at, rubble) <= LAY.1 + 1.0) {
            if player
                .bridge
                .query("GetInventoryOwner", &[serde_json::json!(item), serde_json::Value::Null])?
                .is_none_or(|a| a.get(1).and_then(serde_json::Value::as_str).is_none_or(|h| h.is_empty() || h.starts_with("NULL_")))
            {
                laid = laid.or(Some((item, at)));
            }
        }
    }
    let speed = player.speed.max(1.0);
    // (All that are carried are laid before any is set off: one satchel alone left the rubble standing, the wiki's "roughly two" being the count, 2026-12-19.)
    if let Some((item, at)) = laid.filter(|_| carried.is_none()) {
        // (Everybody of the party out of its reach first: the host walks back the way it came, the others after it.)
        let mut near = Vec::new();
        for member in party(player)? {
            if player.bridge.position(&member)?.is_some_and(|p| apart(p, at) < CLEAR_OF) {
                near.push(member);
            }
        }
        if !near.is_empty() {
            if player.story.shot.backing.is_some_and(|t| t.elapsed() < BACK_EVERY.div_f64(speed)) {
                return Ok(Some(Step::Waited(format!("{}: backing off out of the burst's reach", o.name))));
            }
            let spot = match &player.story.shot.way_in {
                Some((r, spot)) if same(r, obj) && apart(*spot, at) >= CLEAR_OF => *spot,
                _ => {
                    // (No spot noted: straight on away from the rubble, from where the host stands.)
                    let from = player.bridge.position(who)?.unwrap_or(at);
                    let (dx, dz) = (from[0] - rubble[0], from[2] - rubble[2]);
                    let len = (dx * dx + dz * dz).sqrt().max(0.1);
                    [at[0] + dx / len * BACK_OFF, from[1], at[2] + dz / len * BACK_OFF]
                }
            };
            log_info!(LOG, "{}: {} laid by {obj}: {} back off out of its reach, to [{:.0}, {:.0}, {:.0}]", o.name, item, near.join(", "), spot[0], spot[1], spot[2]);
            player.story.shot.backing = Some(Instant::now());
            travel::walk_to(player, who, spot, "BackedOff")?;
            return Ok(Some(Step::Acted(format!("{}: backing off", o.name))));
        }
        let mut bystanders = Vec::new();
        for other in player.bridge.characters_around(item, BLAST + 0.5)? {
            if !player.bridge.in_party(&other)? && !player.bridge.is("IsDead", &other)? && player.bridge.on_stage(&other)? {
                bystanders.push(other);
            }
        }
        if !bystanders.is_empty() {
            let since = *player.story.shot.crowded.get_or_insert_with(Instant::now);
            if since.elapsed() < STEP_AWAY.div_f64(speed) {
                return Ok(Some(Step::Waited(format!("{}: waiting for those by the rubble to step away", o.name))));
            }
            player.story.shot.crowded = None;
            log_info!(LOG, "{}: {} stand in the reach of {item} still: the rubble is left for now", o.name, bystanders.join(", "));
            player.story.give_up(o.name);
            return Ok(Some(Step::Acted(format!("gave up on {}", o.name))));
        }
        player.story.shot.crowded = None;
        // (Set off from afar by whoever of the party knows a cantrip that harms it, the host first.)
        let mut casters = vec![who.to_string()];
        casters.extend(party(player)?.into_iter().filter(|m| !same(m, who)));
        let kindling: Vec<&str> = KINDLING.into_iter().filter(|s| !player.story.shot.useless(s, item)).collect();
        for spell in kindling {
            for caster in &casters {
                if player.bridge.has_spell(caster, spell)? && player.bridge.hitpoints(caster)? != Some(0) {
                    if let Some(step) = shoot(player, o, caster, spell, item)? {
                        return Ok(Some(step));
                    }
                }
            }
        }
        log_info!(LOG, "{}: nobody of the party sets {item} off from afar: the rubble is left for now", o.name);
        player.story.give_up(o.name);
        return Ok(Some(Step::Acted(format!("gave up on {}", o.name))));
    }
    let Some((item, holder)) = carried else { return Ok(None) };
    // (The host carries it up: handed over from the pack of the one who has it, as a player drags it across.)
    if !same(&holder, who) {
        log_info!(LOG, "{}: {holder} hands {item} to {who}", o.name);
        player.bridge.call("ToInventory", &[serde_json::json!(item), serde_json::json!(who), serde_json::json!(1), serde_json::json!(0), serde_json::json!(0)])?;
        return Ok(Some(Step::Acted(format!("{}: handed the explosive over", o.name))));
    }
    if !travel::walk_up(player, who, obj, LAY.0, LAY.1, o.name)? {
        return Ok(Some(Step::Acted(format!("{}: carrying the explosive up", o.name))));
    }
    log_info!(LOG, "{}: {who} lays {item} by {obj}", o.name);
    player.bridge.call("Drop", &[serde_json::json!(item)])?;
    player.story.shot.backing = None;
    player.story.shot.crowded = None;
    Ok(Some(Step::Acted(format!("{}: laid the explosive", o.name))))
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
        if player.story.upkeep.rest_for(o.name) {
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

/// The spells that take one through the mists to a spot in sight.
const THROUGH_MISTS: [&str; 2] = ["Target_MistyStep_Githyanki", "Target_MistyStep"];
/// How near the spot a gap is crossed from the host, and the one who crosses, stand first, in metres.
const BRINK: (f64, f64) = (3.0, 4.0);
/// How near the spot beyond the gap one has crossed it, in metres.
const CROSSED: f64 = 4.0;
/// How long a step through the mists is given, and how many are made.
const MISTS: (Duration, i64) = (Duration::from_secs(6), 4);

/// Has whoever of the party can step through the mists do so over a gap nobody walks round, to the waypoint beyond it: found by one, it
/// is there for all to travel to by the map. (The Ancient Forge of Grymforge, else come to by two platforms and their four levers.)
pub(super) fn vanish(player: &mut Player, who: &str, o: &Objective, gap: &Gap) -> Result<Step, BridgeError> {
    let members = party(player)?;
    for member in &members {
        if player.bridge.distance(member, gap.shrine)?.is_some_and(|d| d < CROSSED) {
            log_info!(LOG, "{}: {member} is across and by the shrine: {} is found", o.name, gap.waypoint);
            let at = player.bridge.position(member)?.unwrap_or(gap.spots[0]);
            player.story.waypoints.places.insert(gap.waypoint.to_string(), at);
            return Ok(Step::Acted(format!("{}: across", o.name)));
        }
        let at = player.bridge.position(member)?;
        if at.is_some_and(|at| gap.spots.iter().any(|spot| flat_distance(at, *spot) < flat_distance(at, gap.from))) {
            if let Some(shrine) = player.bridge.position(gap.shrine)? {
                send(player, std::slice::from_ref(member), shrine, CROSSED - 1.0)?;
            }
            return Ok(Step::Acted(format!("{}: {member} walks on to the shrine", o.name)));
        }
    }
    if player.story.used_at.is_some_and(|t| t.elapsed() < MISTS.0) && player.story.uses.0 == o.name {
        return Ok(Step::Waited(format!("{}: a step through the mists is under way", o.name)));
    }
    let Some(here) = player.bridge.position(who)? else { return Ok(Step::Waited("the host is nowhere".into())) };
    if flat_distance(here, gap.from) > BRINK.0 {
        travel::walking(player, who)?;
        if super::chart::hop(player, who, here, gap.from, gap.shrine, o.name)? != Some(true) && flat_distance(here, gap.from) < travel::HOP {
            travel::walk_to(player, who, gap.from, "bg3bot_gap")?;
        }
        return Ok(Step::Acted(format!("{}: on the way to the gap", o.name)));
    }
    let times = if player.story.uses.0 == o.name { player.story.uses.1 } else { 0 };
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    let mut able = None;
    for member in &members {
        for spell in THROUGH_MISTS {
            if able.is_none() && player.bridge.has_spell(member, spell)? && player.bridge.hitpoints(member)? != Some(0) {
                let base = player.combat.costs.of(spell);
                able = budget::payable(player, member, spell, &base, 0.0)?.map(|paid| (member.clone(), spell, paid));
            }
        }
    }
    let Some((member, spell, paid)) = able.filter(|_| i64::from(times) < MISTS.1) else {
        log_info!(LOG, "{}: nobody of the party steps through the mists there ({times} tries): given up", o.name);
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    };
    if send(player, std::slice::from_ref(&member), gap.from, BRINK.1)? > 0 && !player.story.gathers_since.get_or_insert_with(Instant::now).elapsed().gt(&GATHERS) {
        return Ok(Step::Waited(format!("{}: {member} comes up to the gap", o.name)));
    }
    player.story.gathers_since = None;
    let order = player.combat.costs.ordered(spell, paid.slot);
    let spot = gap.spots[usize::try_from(times).unwrap_or(0) % gap.spots.len()];
    log_info!(LOG, "{}: {member} casts {order} over the gap to {spot:.1?} (try {})", o.name, times + 1);
    player.combat.ledger.charge(&member, &paid, spell);
    player.bridge.call("UseSpellAtPosition", &[json!(member), json!(order), json!(spot[0]), json!(spot[1]), json!(spot[2]), json!(0)])?;
    player.story.uses = (o.name, times + 1);
    player.story.used_at = Some(Instant::now());
    Ok(Step::Acted(format!("{}: through the mists", o.name)))
}

/// Has `caster` cast `spell` from afar at `obj` for the objective, one cast at a time: the step, or None where the casts are to be left
/// off, so many cast and the thing whole still (or as many as are ever cast at one thing).
pub(super) fn shoot(player: &mut Player, o: &Objective, caster: &str, spell: &str, obj: &str) -> Result<Option<Step>, BridgeError> {
    let times = if player.story.uses.0 == o.name { player.story.uses.1 } else { 0 };
    // (The cast under way is waited out, until the game tells it cast and it has landed, and what it did is seen to.)
    if let Some((by, cast, at, life, seq)) = player.story.shot.flying.clone() {
        let speed = player.speed.max(1.0);
        let told = player.state.casts.get(crate::bridge::osi::guid(&by)).is_some_and(|casts| casts.iter().any(|c| c.seq > seq && c.spell == cast));
        let waited = player.story.used_at.map_or(Duration::MAX, |t| t.elapsed());
        if waited < SHOT_EVERY.1.div_f64(speed) && !(told && waited >= SHOT_EVERY.0.div_f64(speed)) {
            return Ok(Some(Step::Waited(format!("{}: a spell is on its way", o.name))));
        }
        player.story.shot.flying = None;
        let now = player.bridge.hitpoints(&at)?;
        let alive = player.bridge.is("IsCharacter", &at)?;
        let hurt = now.is_none() || matches!((life, now), (Some(was), Some(now)) if now < was);
        let idle = &mut player.story.shot.idle;
        let i = idle.iter().position(|(s, o, _)| *s == cast && *o == at).unwrap_or_else(|| {
            idle.push((cast.clone(), at.clone(), 0));
            idle.len() - 1
        });
        // (One alive is missed now and then, and not harmed by a miss: half as much is made of a cast that left it whole as with a thing.)
        idle[i].2 = if hurt { 0 } else { idle[i].2 + if alive { 1 } else { 2 } };
        if !hurt {
            log_info!(LOG, "{}: {cast} at {at} left it as it was ({now:?} hit points; {} such casts in a row)", o.name, idle[i].2.div_ceil(2));
        }
    }
    if player.story.shot.useless(spell, obj) {
        log_info!(LOG, "{}: {spell} does nothing to {obj}: it is cast at it no more", o.name);
        return Ok(None);
    }
    if times >= SHOTS.0 {
        let (life, whole) = (player.bridge.hitpoints(obj)?, player.bridge.max_hitpoints(obj)?);
        // (One alive and whole after three casts was missed three times, no more: a guard of Moonrise's warehouse, shot at from below his roof,
        // was left alive so, the cells opened under his eyes, and Wulbren died of him, 2026-12-20.)
        if times >= SHOTS.1 || life.is_none() || (life == whole && !player.bridge.is("IsCharacter", obj)?) {
            log_info!(LOG, "{}: {times} casts at {obj} and it is whole still ({life:?} of {whole:?}): no more are cast", o.name);
            return Ok(None);
        }
    }
    log_info!(LOG, "{}: {caster} casts {spell} at {obj} (cast {})", o.name, times + 1);
    // (From where the caster stands: with a walk up allowed the engine plans one to what no walk leads to, a stone nine metres overhead,
    // and casts nothing. The walk up only where the cast from here is not taken.)
    let life = player.bridge.hitpoints(obj)?;
    if !player.bridge.use_spell_here(caster, spell, obj)? {
        // (Never the engine's own walk up in the prison of Moonrise, whose steps stay there: from the brink of its pit, with no way on to the warden, the engine
        // walked the host into the pit for a line of sight, cast after cast, each fall a save loaded: the user, 2026-12-20, "still dropping to chasm fix it".)
        if o.stays {
            log_info!(LOG, "{}: {spell} is not cast at {obj} from where {caster} stands, and no walk up is left to the engine here: left", o.name);
            return Ok(None);
        }
        player.bridge.use_spell(caster, spell, obj)?;
    }
    player.story.shot.flying = Some((caster.to_string(), spell.to_string(), obj.to_string(), life, player.state.cursor));
    player.story.uses = (o.name, times + 1);
    player.story.used_at = Some(Instant::now());
    Ok(Some(Step::Acted(format!("{}: cast {spell}", o.name))))
}

/// How near the thing a spell is cast at the host walks before it is cast, in metres (the caster's own steps the engine takes).
pub(super) const CAST_FROM: f64 = 4.0;
/// How near that thing a party member stands to be the one who casts it, in metres.
const CAST_REACH: f64 = 15.0;
/// How long a spell cast at a thing for an objective is given to take hold before it is cast again.
const CAST_EVERY: Duration = Duration::from_secs(6);
/// How many times it is cast before the objective is given up.
const CASTS: u32 = 3;

/// Has a party member by `obj` who knows `spell` and can pay for it cast it at `obj` for the objective (the host first), one cast at a
/// time and [`CASTS`] at most; where nobody has a slot left for it the party rests, and where nobody knows it the objective is given up.
pub(super) fn cast_on(player: &mut Player, o: &Objective, spell: &str, obj: &str) -> Result<Step, BridgeError> {
    let times = if player.story.uses.0 == o.name { player.story.uses.1 } else { 0 };
    if times > 0 && player.story.used_at.is_some_and(|t| t.elapsed() < CAST_EVERY.div_f64(player.speed.max(1.0))) {
        return Ok(Step::Waited(format!("{}: {spell} is cast", o.name)));
    }
    if times >= CASTS {
        log_info!(LOG, "{}: {spell} was cast at {obj} {times} times and nothing came of it: given up", o.name);
        player.story.give_up_for_nothing(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    }
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    let cost = player.combat.costs.of(spell);
    let mut known = false;
    for member in party(player)? {
        let near = player.bridge.distance(&member, obj)?.is_some_and(|d| d <= CAST_REACH);
        if !near || !player.bridge.has_spell(&member, spell)? || player.bridge.hitpoints(&member)? == Some(0) {
            continue;
        }
        known = true;
        let Some(paid) = budget::payable(player, &member, spell, &cost, 0.0)? else { continue };
        let order = player.combat.costs.ordered(spell, paid.slot);
        log_info!(LOG, "{}: {member} casts {order} at {obj} (cast {})", o.name, times + 1);
        player.combat.ledger.charge(&member, &paid, spell);
        player.bridge.use_spell(&member, &order, obj)?;
        player.story.uses = (o.name, times + 1);
        player.story.used_at = Some(Instant::now());
        return Ok(Step::Acted(format!("{}: cast {order}", o.name)));
    }
    if known {
        // (Said once, not at every step: the line came twice a second, and the objective waited for a night that was never to be had, the
        // rests it may call for being spent or the inn's hold forbidding one.)
        let first = !player.story.upkeep.resting_called(o.name);
        if !player.story.holding_inn.0 && player.story.upkeep.rest_for(o.name) {
            if first {
                log_info!(LOG, "{}: nobody by {obj} has a slot left for {spell}: a long rest, then on with it", o.name);
            }
            return Ok(Step::Waited(format!("{}: no slot left for {spell}", o.name)));
        }
        log_info!(LOG, "{}: nobody by {obj} has a slot left for {spell}, and no night is to be had: given up", o.name);
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    }
    log_info!(LOG, "{}: nobody of the party by {obj} knows {spell}: given up", o.name);
    player.story.give_up(o.name);
    Ok(Step::Acted(format!("gave up on {}", o.name)))
}

/// How long a use of something the story answers to once is given to finish, before it is ordered again.
const ONCE_FINISHES: Duration = Duration::from_secs(12);
/// How long after it was ordered a use is no longer the one the objective is seeing out (the objective was left, and is pursued again).
const ONCE_STALE: Duration = Duration::from_secs(90);
/// How many times in a row a use of something the story answers to once is ordered before its objective is let go without it finished.
const ONCE_TRIES: u32 = 5;

/// What a use of something the story answers to once has come to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Once {
    /// still under way: the character walks to the thing, or works it
    Under,
    /// the game told that it is over
    Finished,
    /// not finished in time (the character was called off it), or an old one of an earlier pursuit of the objective
    Lost,
}

/// What a use ordered `age` ago has come to, `over` being whether the game told that it ended (a game run `speed` times as fast gives it less time).
fn once_state(age: Duration, over: bool, speed: f64) -> Once {
    if age >= ONCE_STALE {
        Once::Lost
    } else if over {
        Once::Finished
    } else if age >= ONCE_FINISHES.div_f64(speed.max(1.0)) {
        Once::Lost
    } else {
        Once::Under
    }
}

/// A use of something the story answers to once ([`crate::play::story::walkthrough::Goal::UseOnce`]) is seen out: the objective stays the one pursued until the game told
/// that the use was over. It was given up as the use was ordered, and the next objective's order called the character off the thing while it
/// still walked to it: the Murder Tribunal's button was ordered from 5 m off and the cellar door it frees used at once, the press never finished,
/// the door answered to nothing, and the host stood at it ten minutes, 2026-12-21.
pub(super) fn once_over(player: &mut Player, o: &Objective) -> Option<Step> {
    if player.story.once != Some(o.name) {
        return None;
    }
    let ordered = player.story.used_at?;
    let over = player.state.use_over.is_some_and(|t| t >= ordered);
    match once_state(ordered.elapsed(), over, player.speed) {
        Once::Under => Some(Step::Waited(format!("{}: the use is under way", o.name))),
        Once::Finished => {
            log_info!(LOG, "{}: used, and the story answers to it only once: done with", o.name);
            player.story.once = None;
            player.story.give_up(o.name);
            Some(Step::Acted(format!("{} used", o.name)))
        }
        Once::Lost => {
            player.story.once = None;
            if player.story.uses.0 == o.name && player.story.uses.1 >= ONCE_TRIES {
                log_info!(LOG, "{}: used {} times and not seen out: done with", o.name, player.story.uses.1);
                player.story.give_up(o.name);
                return Some(Step::Acted(format!("{} used", o.name)));
            }
            log_info!(LOG, "{}: the use did not finish: used again", o.name);
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_use_is_seen_out_before_the_next_order_is_given() {
        let s = Duration::from_secs;
        assert_eq!(once_state(s(1), false, 1.0), Once::Under, "the host is still on its way to the button");
        assert_eq!(once_state(s(1), true, 1.0), Once::Finished, "the game said it is over");
        assert_eq!(once_state(s(13), false, 1.0), Once::Lost, "called off it: ordered again");
        assert_eq!(once_state(s(13), false, 4.0), Once::Lost);
        assert_eq!(once_state(s(5), false, 4.0), Once::Lost, "a fast game gives it less time");
        assert_eq!(once_state(s(5), false, 1.0), Once::Under);
        assert_eq!(once_state(s(120), true, 1.0), Once::Lost, "a use of an earlier pursuit is not this one's end");
    }

    #[test]
    fn a_spell_that_leaves_a_thing_whole_twice_is_left_off_for_it_alone() {
        let mut shot = Shot::default();
        shot.idle.push(("Projectile_FireBolt".to_string(), "S_Barrel".to_string(), 1));
        assert!(!shot.useless("Projectile_FireBolt", "S_Barrel"), "once is not enough");
        shot.idle[0].2 = IN_VAIN;
        assert!(!shot.useless("Projectile_FireBolt", "S_Barrel"), "nor as often as a miss or two would have it: an attack roll misses");
        shot.idle[0].2 = 2 * IN_VAIN;
        assert!(shot.useless("Projectile_FireBolt", "S_Barrel"));
        assert!(!shot.useless("Projectile_EldritchBlast", "S_Barrel"), "another spell is tried");
        assert!(!shot.useless("Projectile_FireBolt", "S_Door"), "and the same spell at another thing");
    }
}
