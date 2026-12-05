//! A fight's walking: a party member's walk nearer an enemy (as far as its turn's movement goes, along a line it can
//! walk), a cleric's walks to where its turning of the undead counts, and who is struck down first.

use std::time::Instant;

use super::{can_cast, tactics, Turn, BESIDE, LEAST_WALK, LOG, MAX_WALKS, STOOD, WALKED, WALK_TIME};
use super::{paced, tactics::Foe};
use crate::bridge::osi::{flat_distance, guid, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::walkthrough::Objective;
use crate::play::{story, Player};

/// A walk nearer an enemy.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Closing {
    /// since when
    pub(super) since: Instant,
    /// where it started
    pub(super) from: Pos,
    /// where the walker was last seen
    pub(super) last: Pos,
    /// when it was last seen moving
    pub(super) moved: Instant,
    /// whom it walks towards
    pub(super) towards: String,
}

/// Goes on with `who`'s walk nearer an enemy; whether it is still walking.
pub(super) fn walking(player: &mut Player, who: &str, t: &mut Turn) -> Result<bool, BridgeError> {
    let Some(c) = t.closing.as_mut() else { return Ok(false) };
    let at = player.bridge.position(who)?.unwrap_or(c.last);
    if flat_distance(at, c.last) > 0.2 {
        c.last = at;
        c.moved = Instant::now();
        return Ok(true);
    }
    if c.moved.elapsed() < paced(player, STOOD) && c.since.elapsed() < paced(player, WALK_TIME) {
        return Ok(true);
    }
    if flat_distance(c.from, at) < WALKED && !t.stepped.contains(&c.towards) {
        // Nothing leads nearer (a wall, a ledge, an enemy in the air): another enemy, or another way to strike.
        // (Not one the walker only stepped up to: that one is within its weapon's reach as it stands.)
        t.out_of_reach.push(c.towards.clone());
    }
    t.closing = None;
    Ok(false)
}

/// Walks `who` nearer `towards` at `to`, `d` metres off, until `want` metres from it or as far as the turn's
/// movement (`movement` metres left) goes; whether a walk was ordered.
#[allow(clippy::too_many_arguments)]
pub(super) fn walk_nearer(player: &mut Player, who: &str, t: &mut Turn, towards: &str, to: Pos, d: f64, want: f64, movement: f64) -> Result<bool, BridgeError> {
    let walk = (d - want).min(movement - 0.2);
    if walk < LEAST_WALK || t.walks >= MAX_WALKS || t.out_of_reach.iter().any(|o| o == towards) {
        return Ok(false);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(false) };
    // By the level's map where there is one (the way round a wall or up a slope), else straight at the enemy: only
    // to a spot the engine places on the ground near the walker (one it does not is open air over some floor far
    // below, where the engine would put the walker at once).
    let by_map = story::chart::approach(player, who, to, walk)?;
    let straight = match by_map {
        Some(_) => None,
        None => {
            let k = walk / d.max(0.1);
            let near = [from[0] + (to[0] - from[0]) * k, from[1], from[2] + (to[2] - from[2]) * k];
            // (And only along a line the walker can walk: an order the engine has no path for is one it carries
            // out by putting the walker there at once, through whatever stands between.)
            match player.bridge.valid_position(near, 2.0, who)?.filter(|p| (p[1] - from[1]).abs() < 4.0) {
                Some(p) if story::travel::walkable(player, who, from, p)? => Some(p),
                _ => None,
            }
        }
    };
    let Some(at) = by_map.or(straight) else {
        if !t.stepped.iter().any(|s| s == towards) {
            t.out_of_reach.push(towards.to_string());
        }
        return Ok(false);
    };
    log_info!(LOG, "{who} walks {walk:.0} m towards {towards} ({d:.0} m away)");
    if !story::travel::walk_to(player, who, at, "bg3bot_close_in")? {
        // (A closed door between the two: not walked through.)
        t.out_of_reach.push(towards.to_string());
        return Ok(false);
    }
    t.walks += 1;
    t.closing = Some(Closing { since: Instant::now(), from, last: from, moved: Instant::now(), towards: towards.to_string() });
    Ok(true)
}

/// Words in the names of the spells that bring the fallen back into a fight.
const RAISES: [&str; 5] = ["RiseUndead", "AnimateDead", "Revivify", "Resurrect", "RaiseDead"];

/// The enemies to strike down first: whoever was seen in this fight to raise the fallen (while one of those stands,
/// every enemy felled stands up again: the death shepherds of the Mountain Pass raised their ghouls, and their
/// ghast, round after round, and a party that struck at those first felled the same ghoul four times), then
/// whoever was seen to take one of the party out of the fight (a ghast's claws paralyse whom they strike, and every
/// blow at one paralysed strikes true and twice as hard: a fighter stood so through a whole fight while the party
/// struck at others), then those the walkthrough names.
pub(super) fn first_down(player: &mut Player, objective: Option<&'static Objective>, foes: &[Foe]) -> Vec<String> {
    for foe in foes {
        let raises = player.state.casts.get(guid(&foe.name)).is_some_and(|casts| casts.iter().any(|c| !c.refused && RAISES.iter().any(|r| c.spell.contains(r))));
        if raises && player.combat.raisers.insert(foe.name.clone()) {
            log_info!(LOG, "{} raises the fallen: struck down first", foe.name);
        }
        let disables = player.state.disabled.iter().any(|(whom, by)| by == guid(&foe.name) && crate::play::party::teammate(player, whom));
        if disables && !player.combat.disablers.contains(&foe.name) {
            log_info!(LOG, "{} takes the party's own out of the fight: struck down first", foe.name);
            player.combat.disablers.push(foe.name.clone());
        }
    }
    player.combat.raisers.iter().cloned().chain(player.combat.disablers.iter().cloned()).chain(objective.iter().flat_map(|o| o.focus.iter().map(|f| f.to_string()))).collect()
}

/// A cleric who can still turn the undead walks over to whoever the walkthrough wants kept alive (`guard`) when the
/// undead press on them: the turning reaches those around the cleric. Whom it walks over to, if it does.
pub(super) fn stand_by(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], guard: &[&'static str], movement: f64) -> Result<Option<&'static str>, BridgeError> {
    if guard.is_empty() || player.combat.turned.contains(guid(who)) || can_cast(player, who, t, "Shout_TurnUndead", 0.0)?.is_none() {
        return Ok(None);
    }
    for &kept in guard {
        let (Some(at), Some(d)) = (player.bridge.position(kept)?, player.bridge.distance(who, kept)?) else { continue };
        let pressing = foes.iter().filter(|e| tactics::undead(&e.name) && flat_distance(e.at, at) <= tactics::TURN_RANGE - BESIDE).count();
        if pressing >= 2 && d > BESIDE * 2.0 && walk_nearer(player, who, t, kept, at, d, BESIDE, movement)? {
            return Ok(Some(kept));
        }
    }
    Ok(None)
}

/// A cleric who can still turn the undead walks up to a pack of them (the turning reaches those around the cleric,
/// and takes each one it holds out of the fight for three rounds: no blow does as much): near enough to have two
/// within its reach. Whom it walks towards, if it does.
pub(super) fn turn_the_pack(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64) -> Result<Option<String>, BridgeError> {
    let mut pack: Vec<&Foe> = foes.iter().filter(|e| tactics::undead(&e.name) && !e.asleep).collect();
    if pack.len() < tactics::TURN_PACK || player.combat.turned.contains(guid(who)) || can_cast(player, who, t, "Shout_TurnUndead", 0.0)?.is_none() {
        return Ok(None);
    }
    pack.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    // (The second nearest within reach: then two are.)
    let second = pack[1];
    if second.distance <= tactics::TURN_RANGE - BESIDE {
        return Ok(None);
    }
    Ok(walk_nearer(player, who, t, &second.name, second.at, second.distance, tactics::TURN_RANGE - 2.0 * BESIDE, movement)?.then(|| second.name.clone()))
}
