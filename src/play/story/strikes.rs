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
    /// a spot on the way in to rubble that a burst at it does not reach: the rubble, and the spot the party backs off to before an explosive
    /// laid by it is set off
    way_in: Option<(String, Pos)>,
    /// when the party was last sent off out of a laid explosive's reach
    backing: Option<Instant>,
    /// since when somebody not of the party has stood in the reach of the explosive laid by the rubble
    crowded: Option<Instant>,
}

impl Shot {
    /// Whether `spell` did nothing to `obj` cast after cast, and is not cast at it again.
    pub(super) fn useless(&self, spell: &str, obj: &str) -> bool {
        self.idle.iter().any(|(s, o, times)| s == spell && o == obj && *times >= IN_VAIN)
    }
}
/// How many casts from afar a thing is given that leave it whole before they are left off, and how many it is given at most (fifteen
/// fire bolts at the painting of Justice did nothing, 2026-12-17: the trial is won by hanging the painting, bg3.wiki, The Wyrmway).
const SHOTS: (u32, u32) = (3, 8);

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
pub(super) fn breach(player: &mut Player, o: &Objective, who: &str, obj: &str, least: f64) -> Result<Step, BridgeError> {
    // (What the weapons in hand do not break, an explosive the party carries does, before any slot is spent on it.)
    if least > BLOW {
        if let Some(step) = blast(player, o, who, obj)? {
            return Ok(step);
        }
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
        let hurt = now.is_none() || matches!((life, now), (Some(was), Some(now)) if now < was);
        let idle = &mut player.story.shot.idle;
        let i = idle.iter().position(|(s, o, _)| *s == cast && *o == at).unwrap_or_else(|| {
            idle.push((cast.clone(), at.clone(), 0));
            idle.len() - 1
        });
        idle[i].2 = if hurt { 0 } else { idle[i].2 + 1 };
        if !hurt {
            log_info!(LOG, "{}: {cast} at {at} left it as it was ({now:?} hit points; {} such casts in a row)", o.name, idle[i].2);
        }
    }
    if player.story.shot.useless(spell, obj) {
        log_info!(LOG, "{}: {spell} does nothing to {obj}: it is cast at it no more", o.name);
        return Ok(None);
    }
    if times >= SHOTS.0 {
        let (life, whole) = (player.bridge.hitpoints(obj)?, player.bridge.max_hitpoints(obj)?);
        if times >= SHOTS.1 || life.is_none() || life == whole {
            log_info!(LOG, "{}: {times} casts at {obj} and it is whole still ({life:?} of {whole:?}): no more are cast", o.name);
            return Ok(None);
        }
    }
    log_info!(LOG, "{}: {caster} casts {spell} at {obj} (cast {})", o.name, times + 1);
    // (From where the caster stands: with a walk up allowed the engine plans one to what no walk leads to, a stone nine metres overhead,
    // and casts nothing. The walk up only where the cast from here is not taken.)
    let life = player.bridge.hitpoints(obj)?;
    if !player.bridge.use_spell_here(caster, spell, obj)? {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spell_that_leaves_a_thing_whole_twice_is_left_off_for_it_alone() {
        let mut shot = Shot::default();
        shot.idle.push(("Projectile_FireBolt".to_string(), "S_Barrel".to_string(), 1));
        assert!(!shot.useless("Projectile_FireBolt", "S_Barrel"), "once is not enough");
        shot.idle[0].2 = IN_VAIN;
        assert!(shot.useless("Projectile_FireBolt", "S_Barrel"));
        assert!(!shot.useless("Projectile_EldritchBlast", "S_Barrel"), "another spell is tried");
        assert!(!shot.useless("Projectile_FireBolt", "S_Door"), "and the same spell at another thing");
    }
}
