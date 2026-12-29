//! The explosives laid by rubble: carried up, laid, backed off from by the whole party and set off from afar.

use std::time::{Duration, Instant};

use super::shoot;
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::walkthrough::Objective;
use crate::play::story::{party, travel, ATTACK_RANGE, LOG};
use crate::play::{Player, Step};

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
/// The kind the satchels are of, as every bag of blackpowder is: picked up with one in the pack already, they are one stack with it, and their own names are gone. (The party had three of them, and
/// gave the rubble up for want of an explosive, 2026-12-29.)
const POWDER: &str = "UNI_Bag_Blackpowder_08c75e58-6e70-469a-a22e-44c184995e6c";
/// How many bags are laid by rubble before they are set off.
const BAGS: usize = 2;
/// How far a burst of one reaches, in metres (`Projectile_Barrel_Explosion`'s radius, which the vial's and the smokepowder's inherit).
const BLAST: f64 = 6.0;
/// How near the rubble the host lays one, in metres, and how near at most where no walk leads nearer (the burst reaches the rubble from
/// either). (Seven: the ground of Nere's hall ends 6.4 m from the cave-in, where the story's own trigger for explosives lies, (-634.2, 17.6, 309.35);
/// the host stood there 15 s and gave the rubble up, 2026-12-19.)
pub(super) const LAY: (f64, f64) = (2.5, 7.0);
/// How far from a laid one everybody of the party stands before it is set off, in metres (out of its burst's reach, with room).
const CLEAR_OF: f64 = 9.0;
/// How far from the rubble a spot on the way in to it is noted for the party to back off to, in metres (the cantrips it is set off with
/// reach eighteen).
const WAY_IN: (f64, f64) = (11.0, 15.0);
/// How far the host backs off from a laid one where no spot on the way in was noted, in metres.
const BACK_OFF: f64 = 12.0;
/// How often the walk off out of a laid one's reach is ordered again.
pub(super) const BACK_EVERY: Duration = Duration::from_secs(2);
/// What the names of those who walk a round hold, and how long one by the rubble is waited for to go on: it stands about nowhere.
const PATROL: (&str, Duration) = ("ScryingEye", Duration::from_secs(90));
/// How long after it was last seen there the wait for the next to go by begins anew.
const ANOTHER_ROUND: Duration = Duration::from_secs(20);

/// Whether all of `bystanders` only go by on their round, and are waited for. (The scrying eye of Grymforge came by the cave-in over Nere twice as a bomb was to be thrown at it: a night was slept for
/// nothing and the cave-in given up, the eye nineteen metres off by then, 2026-12-27.)
pub(super) fn goes_by(player: &mut Player, bystanders: &[String]) -> bool {
    if !bystanders.iter().all(|other| other.contains(PATROL.0)) {
        return false;
    }
    let now = Instant::now();
    let since = player.story.shot.patrol.filter(|(_, last)| last.elapsed() < ANOTHER_ROUND).map_or(now, |(since, _)| since);
    player.story.shot.patrol = Some((since, now));
    let waits = since.elapsed() < PATROL.1;
    if waits {
        // (Nor is the party taken to stand about for nothing meanwhile.)
        player.story.used_at = Some(now);
    }
    waits
}

/// How long somebody not of the party is given to step out of a laid one's reach (the gnome who digs at the cave-in cries "Get back - one
/// spark and it'll blow!" as one is laid there, UND_GnomeWorkerDaffy_AD_BarrelPlaced) before the rubble is left for now: nobody beside it
/// is to be harmed (the gnomes and the duergar who watch them; the gnomes all dead, the duergar turn on the party).
const STEP_AWAY: Duration = Duration::from_secs(10);
/// The cantrips a laid one is set off with from afar, the surest first: the bag of powder has four points of life and takes fire twice
/// over, force and cold by half (`OBJ_Bag_BlackPowder`).
const KINDLING: [&str; 3] = ["Projectile_FireBolt", "Projectile_EldritchBlast", "Projectile_RayOfFrost"];

/// Notes where `who` passes on its way in to `obj`, where that is out of reach of a burst at it: the spot the party backs off to before an
/// explosive laid by it is set off.
pub(in crate::play::story) fn way_in(player: &mut Player, who: &str, obj: &str) -> Result<(), BridgeError> {
    if player.bridge.distance(who, obj)?.is_some_and(|d| (WAY_IN.0..=WAY_IN.1).contains(&d)) {
        if let Some(at) = player.bridge.position(who)? {
            player.story.shot.way_in = Some((obj.to_string(), at));
        }
    }
    Ok(())
}

/// The party member who holds `item`, if one does.
pub(super) fn holder(player: &Player, item: &str) -> Result<Option<String>, BridgeError> {
    let holder = player.bridge.query("GetInventoryOwner", &[serde_json::json!(item), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(serde_json::Value::as_str).map(str::to_string));
    match holder.filter(|h| !h.is_empty() && !h.starts_with("NULL_")) {
        Some(h) if player.bridge.in_party(&h)? => Ok(Some(h)),
        _ => Ok(None),
    }
}

/// Those that lie by rubble at `rubble`, nobody's: of the [`EXPLOSIVES`], and of the bags of [`POWDER`] laid there.
fn laid_by(player: &Player, rubble: Pos) -> Result<Vec<(String, Pos)>, BridgeError> {
    let mut lying = Vec::new();
    for item in EXPLOSIVES.into_iter().map(str::to_string).chain(player.story.shot.bags.iter().cloned()) {
        // (Laid where the host stood: up to [`LAY`] from the rubble. One laid 6 m off was taken for none, the rubble given up and the satchel picked up
        // again, 2026-12-19.)
        let Some(at) = player.bridge.position(&item)?.filter(|at| apart(*at, rubble) <= LAY.1 + 1.0) else { continue };
        let owner = player.bridge.query("GetInventoryOwner", &[serde_json::json!(item), serde_json::Value::Null])?;
        if owner.is_none_or(|a| a.get(1).and_then(serde_json::Value::as_str).is_none_or(|h| h.is_empty() || h.starts_with("NULL_"))) {
            lying.push((item, at));
        }
    }
    Ok(lying)
}

/// An explosive in one of the party's packs, the first of the [`EXPLOSIVES`] before a bag of [`POWDER`]: which, who holds it, and how many of it are one stack.
fn carried(player: &mut Player) -> Result<Option<(String, String, i64)>, BridgeError> {
    for item in EXPLOSIVES {
        if let Some(by) = holder(player, item)? {
            return Ok(Some((item.to_string(), by, 1)));
        }
    }
    for member in party(player)? {
        if let Some(item) = player.bridge.item_in_inventory(POWDER, &member)? {
            let stack = super::amount(player, &item)?;
            return Ok(Some((item, member, stack)));
        }
    }
    Ok(None)
}

/// Whether `who` is still to come nearer to `obj` before it is struck: farther off is near enough with an explosive laid by it, which the party has backed off from.
/// (The spot backed off to lies up to nineteen metres from the cave-in over Nere, whose middle is seven behind the powder: the host was walked back up to it each time
/// it got there and off again, forty seconds long: the user, 2026-12-22, "they are stuck fix it".)
pub(in crate::play::story) fn too_far(player: &Player, who: &str, obj: &str) -> Result<bool, BridgeError> {
    let d = player.bridge.distance(who, obj)?.unwrap_or(f64::MAX);
    if d <= within(false) || d > within(true) {
        return Ok(d > within(false));
    }
    match player.bridge.position(obj)? {
        Some(rubble) => Ok(laid_by(player, rubble)?.is_empty()),
        None => Ok(true),
    }
}

/// How near it is near enough, in metres, told whether one is `laid`.
fn within(laid: bool) -> f64 {
    if laid {
        ATTACK_RANGE + LAY.1 + BACK_OFF
    } else {
        ATTACK_RANGE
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
pub(super) fn blast(player: &mut Player, o: &Objective, who: &str, obj: &str) -> Result<Option<Step>, BridgeError> {
    let Some(rubble) = player.bridge.position(obj)? else { return Ok(None) };
    let mut laid = laid_by(player, rubble)?;
    let carried = if laid.len() >= BAGS { None } else { carried(player)? };
    let speed = player.speed.max(1.0);
    // (All that are carried are laid before any is set off: one satchel alone left the rubble standing, the wiki's "roughly two" being the count, 2026-12-19.)
    if let Some((item, at)) = laid.pop().filter(|_| carried.is_none()) {
        let item = item.as_str();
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
            // (Each who stands in its reach is sent off itself, the host first: those who only came after the host stopped short of it, and Lae'zel was caught by the burst.)
            near.sort_by_key(|member| !same(member, who));
            for member in &near {
                travel::walk_to(player, member, spot, "BackedOff")?;
            }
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
    let Some((item, holder, stack)) = carried else { return Ok(None) };
    // (One at a time: a stack is dropped whole. The rest of the host's goes to another meanwhile, who hands it back one by one.)
    if let Some(other) = party(player)?.into_iter().find(|m| !same(m, who)).filter(|_| stack > 1 && same(&holder, who)) {
        log_info!(LOG, "{}: {who} hands {} of {item} to {other}", o.name, stack - 1);
        player.bridge.call("ToInventory", &[serde_json::json!(item), serde_json::json!(other), serde_json::json!(stack - 1), serde_json::json!(0), serde_json::json!(0)])?;
        return Ok(Some(Step::Acted(format!("{}: handed the other explosives over", o.name))));
    }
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
    crate::play::story::loot::loose::leave_lying(player, &item);
    if !EXPLOSIVES.contains(&item.as_str()) {
        player.story.shot.bags.push(item);
    }
    player.story.shot.backing = None;
    player.story.shot.crowded = None;
    Ok(Some(Step::Acted(format!("{}: laid the explosive", o.name))))
}

/// How far its burst reaches, in metres, with room.
pub(super) const BOMB_BURST: f64 = 5.0;
/// How far before the rubble's middle, towards whoever throws it, a bomb may burst, in metres: on the rubble's near face (the cave-in's lies six metres before
/// its middle, where the gnomes dig at it and the ground ends).
pub(super) const BOMB_SHORT: f64 = 6.5;

/// How much higher or lower than the rubble's middle one may stand and be as near its burst as if level with it, in metres.
pub(super) const A_FLOOR: f64 = 3.0;

/// How far `p` is from where a bomb thrown from `from` at the rubble at `rubble` may burst: anywhere on the last [`BOMB_SHORT`] metres of its flight.
pub(super) fn off_the_burst(p: Pos, rubble: Pos, from: Pos) -> f64 {
    let (dx, dz) = (from[0] - rubble[0], from[2] - rubble[2]);
    let len = (dx * dx + dz * dz).sqrt().max(0.1);
    let along = (((p[0] - rubble[0]) * dx + (p[2] - rubble[2]) * dz) / len).clamp(0.0, BOMB_SHORT.min(len));
    let flat = flat_distance(p, [rubble[0] + dx / len * along, rubble[1], rubble[2] + dz / len * along]);
    // (Height counts beyond a floor's worth of it: a citizen on the street ten metres above the sewers' bars was in no burst down there, 2026-12-23.)
    flat.hypot(((p[1] - rubble[1]).abs() - A_FLOOR).max(0.0))
}

/// The flag of the cave-in over Nere cleared, and that of the first act's lands shut for good.
const BOMBS_UNTIL: [&str; 2] = [crate::play::story::walkthrough::CAVE_IN_CLEARED, "Act2_PointOfNoReturnReached_a3155f30-b8f3-4db5-ac21-d3036f4426e3"];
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_does_not_reach_the_street_above() {
        let (bars, from) = ([258.8, -7.5, 36.3], [258.0, -7.5, 22.0]);
        assert!(off_the_burst([258.3, 3.1, 41.2], bars, from) > BOMB_BURST, "ten metres above");
        assert!(off_the_burst([258.3, -5.5, 39.0], bars, from) < BOMB_BURST, "beside them, a little higher");
    }

    #[test]
    fn whoever_backed_off_is_not_walked_back_up() {
        assert!(within(true) >= LAY.1 + 1.0 + BACK_OFF, "the farthest spot backed off to is near enough");
        assert!((within(false) - ATTACK_RANGE).abs() < 1e-9, "with none laid the rubble is walked up to");
        const { assert!(BACK_OFF > CLEAR_OF && CLEAR_OF > BLAST, "out of the burst's reach, with room") };
    }
}
