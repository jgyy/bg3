//! A fight's walking: a party member's walk nearer an enemy (as far as its turn's movement goes, along a line it can
//! walk), a cleric's walks to where its turning of the undead counts, and who is struck down first.

mod beside;
mod channel;
mod goal;
pub(super) mod party;
mod refuge;
mod sight;
mod spoils;

use std::time::{Duration, Instant};

use serde_json::json;

use super::{budget, can_cast, cast, plans, tactics, Deed, Doing, Turn, ACTION_TIME, BESIDE, HELP_REACH, LEAST_WALK, LOG, MAX_WALKS, QUIET_TIME, STOOD, WALKED, WALK_TIME};
use super::{paced, tactics::Bonus, tactics::Foe};
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::travel::harm::{heard, spheres};
use crate::play::story::upkeep::REVIVIFY_SCROLL;
use crate::play::story::walkthrough::Objective;
use crate::play::{story, Player, Step};
pub(super) use beside::ally_in_need;
pub(super) use channel::{hide, keep, unseen};
pub(super) use goal::{casts_there, go_through, make_for};
pub(super) use party::{join_fight, regroup, spread, strays, Ground, DISENGAGE, SLIPS_OFF};
pub(super) use refuge::{given_back, step_off};
pub(super) use sight::{into_cover, into_sight, landed, shut_off, Walls};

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

/// Watches a walk of `who`'s ordered otherwise (towards `what`) as one nearer an enemy is watched: the turn waits
/// while it moves.
pub(super) fn under_way(player: &Player, who: &str, t: &mut Turn, what: &str) -> Result<(), BridgeError> {
    if let Some(from) = player.bridge.position(who)? {
        t.closing = Some(Closing { since: Instant::now(), from, last: from, moved: Instant::now(), towards: what.to_string() });
    }
    Ok(())
}

/// The metres of its turn's movement a jump takes (the game's `Projectile_Jump`: a bonus action and three metres).
pub(super) const LEAP_TAKES: f64 = 3.0;
/// How far from the nearest of the party in the fight one is that is cut off from it, where it sees no enemy.
const CUT_OFF: f64 = 10.0;

/// Brings `who`, cut off from the fight by a gap, nearer it: towards the nearest enemy, or where it knows of none the nearest of
/// the party in the fight. Whether a walk to the gap's edge or the jump was ordered. (Two of the party stood through six rounds
/// against Orpheus's royal guard on the rock behind, their turns ended one after another, while the host was cut down.)
pub(super) fn rejoin(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64) -> Result<bool, BridgeError> {
    if stage(player, who, t, foes, movement, false)? {
        return Ok(true);
    }
    let mut to = foes.iter().filter(|e| !e.asleep).min_by(|a, b| a.distance.total_cmp(&b.distance)).map(|e| (e.name.clone(), e.at));
    if to.is_none() {
        let mut nearest = f64::MAX;
        for ally in story::party(player)? {
            if same(&ally, who) || !player.bridge.is("IsInCombat", &ally)? {
                continue;
            }
            let (Some(d), Some(at)) = (player.bridge.distance(who, &ally)?, player.bridge.position(&ally)?) else { continue };
            if d < nearest {
                (nearest, to) = (d, Some((ally, at)));
            }
        }
        if nearest < CUT_OFF {
            to = None;
        }
    }
    let went = match to {
        Some((towards, to)) => leap_nearer(player, who, t, &towards, to, movement)?,
        None => false,
    };
    t.no_leap = !went;
    Ok(went)
}

/// How many enemies make a crowd worth falling back for, when the objective names a spot to fight it from (see [`stage`]).
const STAGE_CROWD: usize = 5;
/// Up to which round of a fight the party falls back to the objective's staging spot.
const STAGE_ROUNDS: i64 = 3;
/// How near its staging spot a member is taken to be there, in metres.
const STAGED: f64 = 4.0;

/// Walks `who` back to the objective's staging spot (`Objective::stage`) in the opening rounds of a fight against a crowd, by the map's way, where this turn's
/// metres get it there (a hurt one also dashes, for twice as far): the hall's two dozen then come at the party a few at a time. Not for one with an enemy in its
/// weapon's reach (it strikes instead). Whether a step was ordered. (Forty metres off, it was dashed for in three rounds on end: no blast was cast at the twenty
/// who stood together, they struck at the party's backs, and once nobody ran any more seventeen fell in two rounds, 2026-12-25.)
pub(super) fn stage(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64, hurt: bool) -> Result<bool, BridgeError> {
    let Some(spot) = t.objective.flatten().and_then(|o| o.stage) else { return Ok(false) };
    // (One hurt falls back in any round, enemy in reach or none: it disengaged first, see `party::ebb`.)
    if foes.len() < STAGE_CROWD || (player.state.round > STAGE_ROUNDS && !hurt) || t.walks >= MAX_WALKS || (!hurt && foes.iter().any(|e| e.seen && e.distance <= tactics::MELEE_REACH)) {
        return Ok(false);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(false) };
    let walk = movement - 0.2;
    let most = if hurt { 2.0 * walk } else { walk };
    if flat_distance(from, spot) <= STAGED || flat_distance(from, spot) > most {
        return Ok(false);
    }
    let way = story::chart::walks_to(player, who, from, &[spot])?.and_then(|ways| ways.first().copied().flatten());
    let Some(way) = way else {
        log_info!(LOG, "{who} cannot fall back to the staging spot {:.0} m off: no way of the map leads there", flat_distance(from, spot));
        return Ok(false);
    };
    if way > most {
        return Ok(false);
    }
    if way > walk && !t.dashed && t.actions > 0 {
        if let Some((dash, cost)) = super::arts::dash(player, who, t)? {
            t.dashed = true;
            log_info!(LOG, "{who} dashes, falling back to the staging spot ({way:.0} m to it)");
            cast(player, who, t, dash, &cost, who)?;
            return Ok(true);
        }
    }
    let Some(at) = story::chart::approach(player, who, spot, walk.max(LEAST_WALK))? else { return Ok(false) };
    if steps_out(player, who, t, from, at)? {
        log_info!(LOG, "{who} falls back to the staging spot ({way:.0} m to it, {walk:.0} m of it now): {} enemies in the fight", foes.len());
        return Ok(true);
    }
    Ok(false)
}

/// How much higher than one who would leap after it a foe may stand before it is taken to stand on a roof, in metres.
const ROOF_ABOVE: f64 = 2.5;

/// Brings `who` nearer `towards` at `to` where the way there leads over a gap: the jump, for one at its edge with a bonus action
/// and the metres for it, else the walk to the edge. Whether one was ordered.
pub(super) fn leap_nearer(player: &mut Player, who: &str, t: &mut Turn, towards: &str, to: Pos, movement: f64) -> Result<bool, BridgeError> {
    let Some(from) = player.bridge.position(who)? else { return Ok(false) };
    // (Nor up after one that stands on a roof: the whole party leapt from ledge to roof after the tollhouse's last bandit, out of sight of
    // it all the while, and at the game's speed it looked as if they were set down there, 2026-12-17.)
    if to[1] - from[1] > ROOF_ABOVE {
        log_info!(LOG, "{who} does not leap up after {towards}: it stands {:.0} m higher, on a roof", to[1] - from[1]);
        return Ok(false);
    }
    leap_over(player, who, t, towards, to, movement)
}

/// [`leap_nearer`] whatever the height `to` lies at: a place the story wants got to is no enemy on a roof.
fn leap_over(player: &mut Player, who: &str, t: &mut Turn, towards: &str, to: Pos, movement: f64) -> Result<bool, BridgeError> {
    let Some(from) = player.bridge.position(who)? else { return Ok(false) };
    // (A walk to the edge that brought one no step nearer is not ordered again: four of them each spent the turns of the wizard, the cleric
    // and the Emperor in the brain's mind, on its platforms' very edges, 2026-12-22.)
    let stuck = t.walks > 0 && t.out_of_reach.iter().any(|far| far == towards);
    let Some(stretch) = story::chart::over_a_gap(player, who, to, movement - 0.2, stuck)? else { return Ok(false) };
    let (story::chart::Stretch::Walk(at) | story::chart::Stretch::Jump(at)) = stretch;
    if let Some(why) = refused(player, who, t, towards, from, at)? {
        log_info!(LOG, "{who} does not cross the gap towards {towards}: {why}");
        return Ok(false);
    }
    if stretch == story::chart::Stretch::Walk(at) {
        if t.walks >= MAX_WALKS || flat_distance(from, at) < LEAST_WALK || !story::travel::walk_to(player, who, at, "bg3bot_close_in")? {
            return Ok(false);
        }
        log_info!(LOG, "{who} walks to the edge of a gap, towards {towards} ({:.0} m away)", flat_distance(from, to));
        t.walks += 1;
        t.closing = Some(Closing { since: Instant::now(), from, last: from, moved: Instant::now(), towards: towards.to_string() });
        return Ok(true);
    }
    if t.bonus == 0 || movement < LEAP_TAKES {
        return Ok(false);
    }
    let Some(landing) = story::chart::leap_to(player, who, at)? else { return Ok(false) };
    log_info!(LOG, "{who} jumps the gap towards {towards} ({:.0} m across, {:.0} m down)", flat_distance(from, landing), from[1] - landing[1]);
    leapt(player, who, t, from)?;
    Ok(true)
}

/// Notes that `who` was ordered to jump from `from`: the bonus action and the metres it takes, and what is waited for.
fn leapt(player: &Player, who: &str, t: &mut Turn, from: Pos) -> Result<(), BridgeError> {
    t.bonus -= 1;
    // (The game takes neither for a jump the story orders: the metres are counted like a flight's.)
    t.flight = Some((from, player.bridge.resource(who, "Movement", 0)?.unwrap_or(0.0), LEAP_TAKES));
    t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: ACTION_TIME, charged: None, deed: Deed::Spell(JUMP.to_string()), action: false, at: None });
    Ok(())
}

/// The jump every character has.
const JUMP: &str = "Projectile_Jump";

/// How far above or below it an enemy stands that no straight walk gets to.
const LEDGE: f64 = 2.5;

/// Whether `o` is pursued now in a fight against `foes` at its `round`, before any fighting.
pub(super) fn under_fire(o: &Objective, foes: &[Foe], round: i64) -> bool {
    let spared = !o.spare.is_empty() && foes.iter().all(|f| o.spare.iter().any(|s| f.name.contains(s)));
    (round >= o.after_round || spared) && o.in_combat.is_some_and(|enemy| enemy.is_empty() || foes.iter().any(|f| f.name.contains(enemy)))
}

/// How long one ordered to walk is given to take its first step, by the clock.
const STARTS: Duration = Duration::from_millis(500);

/// Goes on with `who`'s walk nearer an enemy; whether it is still walking.
pub(super) fn walking(player: &mut Player, who: &str, t: &mut Turn) -> Result<bool, BridgeError> {
    let Some(c) = t.closing.as_mut() else { return Ok(false) };
    let at = player.bridge.position(who)?.unwrap_or(c.last);
    // (Up or down counts: a ladder's climb goes nowhere flat.)
    if flat_distance(at, c.last) > 0.2 || (at[1] - c.last[1]).abs() > 0.2 {
        (c.last, c.moved) = (at, Instant::now());
        return Ok(true);
    }
    // (One just ordered off takes a moment to start, however fast the game runs.)
    let starts = if c.moved == c.since { STARTS } else { Duration::ZERO };
    // (The game tells of an arrival: nothing is waited for then. "Speed up decision making in battle", the user, 2026-12-26.)
    let arrived = flat_distance(c.from, at) >= WALKED && player.state.arrived.get(guid(who)).is_some_and(|told| *told > c.since);
    if !arrived && c.moved.elapsed() < paced(player, STOOD).max(starts) && c.since.elapsed() < paced(player, WALK_TIME) {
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

/// How many rounds of a fight a member that took a ladder keeps to its floor while enemies stand on it: its target switching from an enemy on one floor to
/// one on the other sent Karlach up and down the same ladders six times in three minutes, 2026-12-20 (the user: "character still going up and down the
/// ladder in battle").
const LADDER_PAUSE: i64 = 4;
/// How far above or below a member an enemy stands on the member's own floor, in metres.
const FLOOR: f64 = 3.0;
/// How far off on its own floor an enemy is one the member can go and fight there instead, in metres.
const FLOOR_REACH: f64 = 40.0;

/// Whether a member that took a ladder `climbed` rounds ago (None: never in this fight) is to keep to its floor in round `round`: it took one in the last
/// [`LADDER_PAUSE`] rounds and an enemy (`on_the_floor`) stands on the floor it is on, to fight there.
fn pause_on_floor(climbed: Option<i64>, round: i64, on_the_floor: bool) -> bool {
    on_the_floor && climbed.is_some_and(|at| round - at < LADDER_PAUSE)
}

/// Whether `who`, standing at `from`, keeps to its floor now rather than take a ladder (see [`pause_on_floor`]).
fn keeps_to_floor(player: &mut Player, who: &str, from: Pos) -> Result<bool, BridgeError> {
    let climbed = player.combat.climbed.get(who).copied();
    if climbed.is_none() {
        return Ok(false);
    }
    let on_the_floor = tactics::foes(player, who)?.iter().any(|f| !f.asleep && (f.at[1] - from[1]).abs() < FLOOR && flat_distance(f.at, from) <= FLOOR_REACH);
    Ok(pause_on_floor(climbed, player.state.round, on_the_floor))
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
    // (One the map's way leads a long way round to, farther than this turn's walk and a dash take the walker, is not
    // walked at: shot at instead, by who can. A fighter walked about under a tower its whole turn so.)
    if !tactics::caster(who) && !t.closing_in && story::chart::walk_length(player, who, from, to)?.is_some_and(|way| way - want > 2.0 * movement + tactics::MELEE_REACH) {
        t.out_of_reach.push(towards.to_string());
        return Ok(false);
    }
    // By the level's map where there is one (the way round a wall or up a slope), else straight at the enemy: only
    // to a spot the engine places on the ground near the walker (one it does not is open air over some floor far
    // below, where the engine would put the walker at once).
    // (Up or down a ladder where the way takes one next: an enemy on another floor is not left standing there.)
    let ladder = story::chart::climb_towards(player, who, to, walk)?;
    if ladder.is_some() && !t.closing_in && keeps_to_floor(player, who, from)? {
        log_info!(LOG, "{who} does not take the ladder towards {towards}: it took one a moment ago, and enemies stand on its own floor");
        t.out_of_reach.push(towards.to_string());
        return Ok(false);
    }
    let by_map = match &ladder {
        Some((_, far)) => Some(*far),
        None => story::chart::approach(player, who, to, walk)?,
    };
    // (Over a gap, where the way there takes one next.)
    if by_map.is_none() && !t.no_leap {
        if leap_nearer(player, who, t, towards, to, movement)? {
            return Ok(true);
        }
        t.no_leap = true;
    }
    let straight = match by_map {
        Some(_) => None,
        // (An enemy well above or below is no straight walk: up a ledge nobody walks, and below it nothing is
        // gained.)
        None if (to[1] - from[1]).abs() > LEDGE => None,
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
    if let Some(why) = refused(player, who, t, towards, from, at)? {
        log_info!(LOG, "{who} does not walk towards {towards}: {why}");
        t.out_of_reach.push(towards.to_string());
        return Ok(false);
    }
    log_info!(LOG, "{who} walks {walk:.0} m towards {towards} ({d:.0} m away)");
    let ordered = match &ladder {
        Some((ladder, far)) => {
            let ordered = story::chart::climb(player, who, ladder, *far, "the fight")?;
            if ordered {
                player.combat.climbed.insert(who.to_string(), player.state.round);
            }
            ordered
        }
        None => story::travel::walk_to(player, who, at, "bg3bot_close_in")?,
    };
    if !ordered {
        // (A closed door between the two: not walked through, but opened, the member walked up to it first where it stands off: the party stood thirty-five rounds against
        // ranged cultists behind the Abbey's door, 2026-12-21.)
        if story::chart::open_in_the_way(player, who, from, at)? {
            t.walks += 1;
            t.closing = Some(Closing { since: Instant::now(), from, last: from, moved: Instant::now(), towards: towards.to_string() });
            return Ok(true);
        }
        t.out_of_reach.push(towards.to_string());
        return Ok(false);
    }
    t.walks += 1;
    t.closing = Some(Closing { since: Instant::now(), from, last: from, moved: Instant::now(), towards: towards.to_string() });
    Ok(true)
}

/// Why `who` does not walk from `from` to `at` towards `towards`, if it does not. Walking out of an able enemy's reach
/// draws its free blow, as no player walks: whoever stands in reach is struck instead (a barbarian at death's door
/// walked past three so and was cut down). Nor does one near death walk up to an enemy at all: it strikes from where
/// it stands. Nor does one walk alone among enemies (where the fight stands still, or only those to be spared are
/// left, nobody waits for company), nor farther than [`LEASH`] from whom the walkthrough wants kept alive.
fn refused(player: &mut Player, who: &str, t: &Turn, towards: &str, from: Pos, at: Pos) -> Result<Option<&'static str>, BridgeError> {
    if t.freeing {
        return Ok(None);
    }
    let foes = tactics::foes(player, who)?;
    // (Nothing is held back from in the brain's mind: all fallen rise when it dies, and all is lost when it lives. Lae'zel stood two of its rounds out near
    // death, and the brain won, 2026-12-23.)
    if super::mind::inside(&foes) {
        return Ok(None);
    }
    let spent = foes.iter().any(|e| e.name == towards) && player.bridge.hitpoints(who)?.zip(player.bridge.max_hitpoints(who)?).is_some_and(|(hp, max)| (hp as f64) < max as f64 * NEAR_DEATH);
    if spent {
        return Ok(Some("near death"));
    }
    if foes.iter().any(|e| e.name == towards) && party::frail(player, who)? {
        return Ok(Some("it is to be kept alive: it stays behind the others"));
    }
    // (One who casts with words does not walk to where none is heard.)
    if tactics::caster(who) && !t.silenced && !heard(&spheres(player)?, at) {
        return Ok(Some("it would be silenced there"));
    }
    // (The fight's leader is worth it to one who is hale: Tav stood ten metres off the stunned Farslayer for a turn, with nobody near to
    // have its back, 2026-12-16.)
    let led = plans::first(&foes).iter().any(|leader| leader == towards) || t.objective.flatten().is_some_and(|o| o.focus.iter().any(|f| towards.contains(f)));
    let bold = led && tactics::health(player, who)?.is_some_and(|share| share >= HALE);
    if !t.closing_in && !bold && foes.iter().any(|e| e.name == towards) && exposed(&foes, &standing(player, who)?, at) {
        return Ok(Some("alone into them"));
    }
    // (Nor far from whom it guards: the party chased the archers fifteen metres off Halsin's portal while the shades at
    // it broke it.)
    let kept_at = party::watched(player, &foes, bold)?;
    if !kept_at.is_empty() && kept_at.iter().all(|k| flat_distance(*k, at) > LEASH && flat_distance(*k, at) > flat_distance(*k, from)) {
        return Ok(Some("it would leave whom it guards"));
    }
    // (Nor away from the party, after an enemy: a fight is the party's, not each one's. The user, 2026-12-20: "i dont want battle to be separated".)
    if foes.iter().any(|e| e.name == towards) && party::leaves(player, who, from, at, foes.len(), t.closing_in)? {
        return Ok(Some("it would leave the party"));
    }
    // (One free blow is a fair price for the fight's leader, struck at by one who is hale: the whole party shot at Cazador from
    // across his hall, turn after turn, for the bats between, 2026-12-16.)
    if bold {
        return Ok(None);
    }
    // (And one is less than a turn of blows is worth to whoever fights with a weapon and is hale: in Lorroakan's tower the host stood turn
    // after turn between the elementals, none quite within its reach and each within theirs, 2026-12-16.)
    let pays = usize::from(t.actions > 0 && !tactics::caster(who) && tactics::health(player, who)?.is_some_and(|share| share >= HALE));
    Ok((free_blows(&foes, from, at) > pays).then_some("an enemy on the way would strike"))
}

/// Whether a dash towards `towards` at `to` would buy a walk the walker does not make: up to `want` metres of it, the
/// spot is one [`refused`] (a fighter dashed, then would not walk alone into the enemies, its turn spent on nothing).
pub(super) fn dash_wasted(player: &mut Player, who: &str, t: &Turn, towards: &str, to: Pos, want: f64) -> Result<bool, BridgeError> {
    let Some(from) = player.bridge.position(who)? else { return Ok(true) };
    let d = flat_distance(from, to);
    let k = ((d - want) / d.max(0.1)).clamp(0.0, 1.0);
    let at = [from[0] + (to[0] - from[0]) * k, from[1] + (to[1] - from[1]) * k, from[2] + (to[2] - from[2]) * k];
    Ok(refused(player, who, t, towards, from, at)?.is_some())
}

/// How many rounds with no blow struck by anybody of the party before it walks off: what is left cannot be got at (one
/// goblin with one hit point, up a floor nobody saw into, held a whole party in turns without an end).
const WITHDRAW_AFTER: i64 = 8;
/// In how many directions a way off from an enemy is looked for.
const WAYS_OFF: u32 = 8;

/// Walks `who` away from the nearest of `foes`, as far as its turn goes, once nothing has been struck for
/// [`WITHDRAW_AFTER`] rounds: a fight with enemies nobody can get at is left, as a player leaves one. Whether a walk was
/// ordered.
pub(super) fn withdraw(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64) -> Result<bool, BridgeError> {
    let walk = movement - 0.2;
    let Some(foe) = foes.iter().min_by(|a, b| a.distance.total_cmp(&b.distance)).map(|f| f.at) else { return Ok(false) };
    if super::mind::inside(foes) || player.state.round < player.combat.last_struck() + WITHDRAW_AFTER || walk < LEAST_WALK || t.walks >= MAX_WALKS {
        return Ok(false);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(false) };
    let mut best: Option<(f64, Pos)> = None;
    for way in 0..WAYS_OFF {
        let angle = f64::from(way) * std::f64::consts::TAU / f64::from(WAYS_OFF);
        let toward = [from[0] + walk * angle.cos(), from[1], from[2] + walk * angle.sin()];
        let Some(spot) = player.bridge.valid_position(toward, 2.0, who)?.filter(|p| (p[1] - from[1]).abs() < 4.0) else { continue };
        let off = flat_distance(spot, foe);
        if off > flat_distance(from, foe) && best.is_none_or(|(d, _)| off > d) && story::travel::walkable(player, who, from, spot)? {
            best = Some((off, spot));
        }
    }
    let Some((off, at)) = best else { return Ok(false) };
    if !story::travel::walk_to(player, who, at, "bg3bot_close_in")? {
        return Ok(false);
    }
    log_info!(LOG, "{who} walks off from a fight nothing can be struck in ({off:.0} m from the nearest enemy then)");
    t.walks += 1;
    t.closing = Some(Closing { since: Instant::now(), from, last: from, moved: Instant::now(), towards: String::new() });
    Ok(true)
}

/// The statuses of a Steel Watcher that has begun to burst, and how far its burst reaches, in metres (the game's `STEELWATCHER_*_SELFDESTRUCT_BEGIN`
/// and `Projectile_SteelWatcher_*_SelfDestructExplosion`: a biped's four dice of twelve and twenty-six of fire over five metres, a titan's twelve and
/// seventy-eight over ten, at the end of its next turn, and the biped is not to be struck meanwhile).
const BURSTING: [(&str, f64); 2] = [("STEELWATCHER_BIPED_SELFDESTRUCT_BEGIN", 5.0), ("STEELWATCHER_QUADRUPED_SELFDESTRUCT_BEGIN", 10.0)];
/// How much farther than the burst reaches one stands to be clear of it, in metres.
const CLEAR_OF_IT: f64 = 1.5;
/// How far off a spot out of a burst is looked for, in metres.
const OUT_OF_BURST: f64 = 16.0;

/// Whether `at` lies within one of the `bursts` (where each stands, and how far it reaches, margin included).
fn caught(bursts: &[(Pos, f64)], at: Pos) -> bool {
    bursts.iter().any(|(centre, reach)| flat_distance(*centre, at) < *reach)
}

/// Walks `who` out of the reach of a Steel Watcher that has begun to burst (it explodes at the end of its next turn, the party's blows hardly
/// matter to it meanwhile), by the shortest walk of the map to ground clear of every such burst, a dash first where the walk is longer than
/// its metres and an action is left. (The last Watcher of a fight was struck by hand to its end, and its burst took forty-two hit points off Lae'zel and
/// twenty-two off Wyll, 2026-12-21.) Whether a step was ordered.
pub(super) fn out_of_the_burst(player: &mut Player, who: &str, t: &mut Turn, movement: f64) -> Result<bool, BridgeError> {
    if t.walks >= MAX_WALKS || !player.combat.foes.iter().any(|name| plans::bursts(name)) {
        return Ok(false);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(false) };
    let mut bursts = Vec::new();
    for foe in tactics::foes(player, who)?.iter().filter(|f| plans::bursts(&f.name)) {
        for (status, reach) in BURSTING {
            if player.bridge.has_status(&foe.name, status)? {
                bursts.push((foe.at, reach + CLEAR_OF_IT));
            }
        }
    }
    if !caught(&bursts, from) {
        return Ok(false);
    }
    let walk = movement - 0.2;
    let out: Vec<Pos> = story::chart::footholds(player, from, OUT_OF_BURST, story::chart::FOOTHOLDS).into_iter().filter(|p| !caught(&bursts, *p)).collect();
    let ways = story::chart::walks_to(player, who, from, &out)?.unwrap_or_default();
    let mut spots: Vec<(f64, Pos)> = out.iter().zip(&ways).filter_map(|(p, way)| way.map(|way| (way, *p))).collect();
    spots.sort_by(|a, b| a.0.total_cmp(&b.0));
    let Some((way, spot)) = spots.first().copied() else {
        log_info!(LOG, "{who} stands in the burst of a Steel Watcher and finds no ground clear of it within {OUT_OF_BURST:.0} m");
        return Ok(false);
    };
    if way > walk && !t.dashed && t.actions > 0 {
        if let Some((dash, cost)) = super::arts::dash(player, who, t)? {
            t.dashed = true;
            log_info!(LOG, "{who} dashes, out of a Steel Watcher's burst ({way:.0} m to clear ground)");
            cast(player, who, t, dash, &cost, who)?;
            return Ok(true);
        }
    }
    let Some(at) = story::chart::approach(player, who, spot, walk.max(LEAST_WALK))? else {
        log_info!(LOG, "{who} stands in the burst of a Steel Watcher: no step of {walk:.0} m towards the clear ground {way:.0} m off");
        return Ok(false);
    };
    if steps_out(player, who, t, from, at)? {
        log_info!(LOG, "{who} walks out of a Steel Watcher's burst ({way:.0} m to clear ground, {walk:.0} m of it now)");
        return Ok(true);
    }
    log_info!(LOG, "{who} stands in the burst of a Steel Watcher: the step of {walk:.0} m towards the clear ground {way:.0} m off was not ordered");
    Ok(false)
}

/// How far off a spot out of the silence is looked for, in metres.
const OUT_OF_IT: f64 = 16.0;
/// How many metres of walk more a spot out of the silence is worth that no free blow is taken on the way to.
const A_BLOW_COSTS: f64 = 4.0;
/// How many spots out of the silence are tried, the best first, before the turn goes on without words.
const WAYS_OUT: usize = 6;

/// Brings `who`, silenced, out of the spheres of silence it stands in: its spells take words, and none is spoken in there (a duergar's
/// silence over the Underdark's beach held three of the party a whole fight). By the shortest walk of the level's map to ground outside
/// them all, past as few enemies' free blows as may be; where its walk falls short, by a jump (a bonus action) or as near the edge as it
/// gets, to be out next turn. (Twelve spots seven metres from the middle of one sphere were looked at, by a straight line: in the
/// Foundry's laboratory, of two spheres over one another and full of machines, none was ever found, and the casters walked deeper in,
/// 2026-12-17.) Whether a step was ordered.
pub(super) fn out_of_silence(player: &mut Player, who: &str, t: &mut Turn, movement: f64) -> Result<bool, BridgeError> {
    let walk = movement - 0.2;
    let spheres = spheres(player)?;
    let Some(from) = player.bridge.position(who)?.filter(|_| !t.mute && t.walks < MAX_WALKS) else { return Ok(false) };
    if spheres.is_empty() || heard(&spheres, from) {
        // (A silence of the story's, the Silent Library's: it goes wherever one goes.)
        return Ok(false);
    }
    let foes = tactics::foes(player, who)?;
    // (Who fights with a weapon is heard well enough where it strikes: it steps out only where no enemy is within its walk, and then towards
    // them. Tav, no caster, stood in such a sphere without a word to say, 2026-12-17.)
    let caster = tactics::caster(who);
    let nearest = |p: Pos| foes.iter().map(|f| flat_distance(f.at, p)).fold(f64::INFINITY, f64::min);
    if !caster && nearest(from) <= movement + tactics::MELEE_REACH {
        return Ok(false);
    }
    let out: Vec<Pos> = story::chart::footholds(player, from, OUT_OF_IT, story::chart::FOOTHOLDS).into_iter().filter(|p| heard(&spheres, *p)).collect();
    let ways = story::chart::walks_to(player, who, from, &out)?.unwrap_or_default();
    let mut spots: Vec<(f64, f64, Pos)> =
        out.iter().zip(&ways).filter_map(|(p, way)| way.map(|way| (way + A_BLOW_COSTS * free_blows(&foes, from, *p) as f64 + if caster { 0.0 } else { nearest(*p) }, way, *p))).collect();
    spots.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, way, spot) in spots.iter().filter(|(_, way, _)| *way <= walk).take(WAYS_OUT) {
        let Some(at) = story::chart::approach(player, who, *spot, walk)?.filter(|at| heard(&spheres, *at)) else { continue };
        if steps_out(player, who, t, from, at)? {
            log_info!(LOG, "{who} is silenced: it walks out of the silence ({way:.0} m) before it casts");
            return Ok(true);
        }
    }
    if t.bonus > 0 && movement >= LEAP_TAKES {
        let reach = story::chart::leap(player, who)?;
        let clear = |p: &Pos| foes.iter().all(|f| flat_distance(f.at, *p) > ITS_REACH) && (p[1] - from[1]).abs() < LEDGE;
        let mut landings: Vec<Pos> = out.iter().copied().filter(|p| flat_distance(*p, from) <= reach && clear(p)).collect();
        landings.sort_by(|a, b| flat_distance(*a, from).total_cmp(&flat_distance(*b, from)));
        if let Some(landing) = landings.first() {
            if let Some(landing) = story::chart::leap_to(player, who, *landing)?.filter(|at| heard(&spheres, *at)) {
                log_info!(LOG, "{who} is silenced: it jumps out of the silence ({:.0} m) before it casts", flat_distance(from, landing));
                t.mute = true;
                leapt(player, who, t, from)?;
                return Ok(true);
            }
        }
    }
    // (Once a turn: what is left of it is fought without words, from where it stands then.)
    t.mute = true;
    if let Some((_, way, spot)) = spots.first().copied().filter(|_| walk >= LEAST_WALK) {
        if let Some(at) = story::chart::approach(player, who, spot, walk)? {
            if steps_out(player, who, t, from, at)? {
                log_info!(LOG, "{who} is silenced, and {way:.0} m from where it is heard: {walk:.0} m of it now");
                return Ok(true);
            }
        }
    }
    log_info!(LOG, "{who} is silenced, and no walk or jump leads out of it ({} spots outside, {walk:.0} m to walk): it fights without words this turn", out.len());
    Ok(false)
}

/// Orders the walk of `who` from `from` to `at`, out of a silence; whether it was ordered.
pub(super) fn steps_out(player: &mut Player, who: &str, t: &mut Turn, from: Pos, at: Pos) -> Result<bool, BridgeError> {
    if flat_distance(from, at) < LEAST_WALK || !story::travel::walk_to(player, who, at, "bg3bot_close_in")? {
        return Ok(false);
    }
    t.walks += 1;
    t.closing = Some(Closing { since: Instant::now(), from, last: from, moved: Instant::now(), towards: String::new() });
    Ok(true)
}

/// How near an enemy stands to strike whoever walks away from it.
const ITS_REACH: f64 = 2.0;
/// Below this share of its hit points a character walks up to no enemy.
const NEAR_DEATH: f64 = 0.15;
/// How much of its life one has left at least to walk alone among enemies to their leader.
const HALE: f64 = 0.5;
/// How near a spot walked to enemies count against it, and how near a companion counts for it.
const AMONG: f64 = 4.0;
/// How near a companion is to have the walker's back.
const BACKED: f64 = 10.0;

/// Where the others of the party stand that are on their feet.
fn standing(player: &mut Player, who: &str) -> Result<Vec<Pos>, BridgeError> {
    let mut out = Vec::new();
    for ally in story::party(player)? {
        if !same(&ally, who) && player.bridge.hitpoints(&ally)?.is_some_and(|hp| hp > 0) {
            out.extend(player.bridge.position(&ally)?);
        }
    }
    Ok(out)
}

/// Whether a spot walked to leaves the walker alone among enemies: two or more able ones by it, and no companion near
/// enough to have its back.
fn exposed(foes: &[Foe], companions: &[Pos], at: Pos) -> bool {
    let among = foes.iter().filter(|e| !e.asleep && e.hp > 0 && flat_distance(e.at, at) <= AMONG).count();
    among >= 2 && !companions.iter().any(|c| flat_distance(*c, at) <= BACKED)
}

/// Whether `who` would stand alone among `foes` at the spot `at`.
pub(super) fn alone(player: &mut Player, who: &str, foes: &[Foe], at: Pos) -> Result<bool, BridgeError> {
    Ok(exposed(foes, &standing(player, who)?, at))
}

/// Whether one of `foes` able to strike stands in reach of the one they are listed for (its distance is theirs).
pub(super) fn pressed(foes: &[Foe]) -> bool {
    foes.iter().any(beside)
}

/// Whether an enemy is able to strike and stands in reach.
fn beside(e: &Foe) -> bool {
    !e.asleep && e.hp > 0 && e.distance <= ITS_REACH
}

/// The hit points of an enemy whose free blow is nothing to mind: one of a swarm (Cazador's bats, one hit point each, kept the whole
/// party from walking up to him).
const TRIFLING: i64 = 1;

/// How many of `foes` able to strike (their distance is the walker's) a walk from `from` to `at` comes within the reach of, and leaves
/// again.
fn free_blows(foes: &[Foe], from: Pos, at: Pos) -> usize {
    let steps = (flat_distance(from, at) * 2.0).ceil().max(1.0) as usize;
    let on_way = |i: usize| {
        let k = i as f64 / steps as f64;
        [from[0] + (at[0] - from[0]) * k, from[1] + (at[1] - from[1]) * k, from[2] + (at[2] - from[2]) * k]
    };
    foes.iter()
        .filter(|e| !e.asleep && e.hp > TRIFLING && flat_distance(e.at, at) > ITS_REACH)
        .filter(|e| beside(e) || (0..=steps).map(on_way).any(|p| flat_distance(e.at, p) <= ITS_REACH && (e.at[1] - p[1]).abs() < 3.0))
        .count()
}

/// The healer's word from afar, a bonus action.
const HEALING_WORD: &str = "Target_HealingWord";
/// How far off a scroll of revivify is read over the fallen (it reaches nine metres).
const REVIVE_REACH: f64 = 8.0;
/// The spell a scroll of revivify casts.
const REVIVIFY: &str = "Teleportation_Revivify_Scroll";
/// A touch heal.
const CURE: &str = "Target_CureWounds";
/// Below this share of its hit points an ally is healed by touch, where no healing word is to be had.
const GRAVE: f64 = 0.25;
/// How long a body someone went to raise is left to them.
const RAISE_TIME: Duration = Duration::from_secs(20);

/// Keeps the party alive with the action: one of it killed in the fight is raised at once with a scroll of revivify
/// by whoever carries one and gets to the body, and one at death's door is healed by touch. The step, if one was
/// taken.
pub(super) fn rescue(player: &mut Player, who: &str, t: &mut Turn, movement: f64) -> Result<Option<Step>, BridgeError> {
    // (One down past a healing word's reach: walked into it, for the word (a bonus action) to follow.)
    if t.bonus > 0 && t.knows.as_ref().is_some_and(|k| k.contains(&HEALING_WORD)) {
        for ally in story::party(player)? {
            if same(&ally, who) || player.bridge.is("IsDead", &ally)? || player.bridge.hitpoints(&ally)? != Some(0) {
                continue;
            }
            let (Some(at), Some(d)) = (player.bridge.position(&ally)?, player.bridge.distance(who, &ally)?) else { continue };
            if d > tactics::HEAL_RANGE && d - tactics::HEAL_RANGE + 1.0 <= movement && walk_nearer(player, who, t, &ally, at, d, tactics::HEAL_RANGE - 1.0, movement)? {
                return Ok(Some(Step::Acted(format!("walked within a healing word of {ally}"))));
            }
        }
    }
    if t.actions == 0 {
        return Ok(None);
    }
    let carries = player.bridge.item_in_inventory(REVIVIFY_SCROLL, who)?.is_some();
    // (The dead first: the living of the party are all [`story::party`] names. And those fighting beside the party are kept alive as its
    // own are, raised when they fall and healed at death's door: the user's wish, 2026-12-17, that as many allies as can be live
    // through every battle.)
    let mut allies = crate::play::party::fallen(player)?;
    let own = allies.len();
    // (Those beside it are raised while the party holds a scroll more than the one kept for its own, and each is read over once: a
    // scroll raises none of the soldiers the last battle's allies call in, and two were read over one of them in vain, 2026-12-17.)
    if carries && scrolls_held(player)? > KEPT_SCROLLS {
        allies.extend(beside::fallen_beside(player, who)?.into_iter().filter(|dead| !player.combat.helped.contains_key(guid(dead))));
    }
    let beside = own..allies.len();
    allies.extend(story::party(player)?);
    allies.extend(ally_in_need(player, who, GRAVE)?);
    for (i, ally) in allies.into_iter().enumerate() {
        if same(&ally, who) || (!beside.contains(&i) && player.combat.helped.get(guid(&ally)).is_some_and(|at| at.elapsed() < RAISE_TIME)) {
            continue;
        }
        if player.bridge.is("IsDead", &ally)? {
            let (true, Some(at), Some(d)) = (carries && !t.silenced, player.bridge.position(&ally)?, player.bridge.distance(who, &ally)?) else { continue };
            if d <= REVIVE_REACH {
                player.combat.helped.insert(guid(&ally).to_string(), Instant::now());
                log_info!(LOG, "{who} reads a scroll of revivify over {ally}");
                t.actions -= 1;
                player.bridge.use_spell(who, REVIVIFY, &ally)?;
                t.doing = Some(Doing {
                    since: Instant::now(),
                    seq: player.state.cursor,
                    done: None,
                    wait: ACTION_TIME,
                    charged: None,
                    deed: Deed::Spell(REVIVIFY.to_string()),
                    action: true,
                    at: Some(ally.clone()),
                });
                return Ok(Some(Step::Acted(format!("raised {ally}"))));
            }
            if d - REVIVE_REACH <= movement && walk_nearer(player, who, t, &ally, at, d, REVIVE_REACH - 1.0, movement)? {
                return Ok(Some(Step::Acted(format!("walked over to raise {ally}"))));
            }
        } else {
            let share = match (player.bridge.hitpoints(&ally)?, player.bridge.max_hitpoints(&ally)?) {
                (Some(hp), Some(max)) if max > 0 => hp as f64 / max as f64,
                _ => continue,
            };
            if share <= GRAVE {
                if let (Some(cost), Some(d)) = (can_cast(player, who, t, tactics::HEAL, 0.0)?, player.bridge.distance(who, &ally)?) {
                    if d <= tactics::HEAL_RANGE {
                        log_info!(LOG, "{who} heals {ally} from afar");
                        cast(player, who, t, tactics::HEAL, &cost, &ally)?;
                        return Ok(Some(Step::Acted(format!("healed {ally}"))));
                    }
                }
            }
            let Some(cost) = can_cast(player, who, t, CURE, 0.0)? else { continue };
            if share <= GRAVE && player.bridge.distance(who, &ally)?.is_some_and(|d| d <= HELP_REACH) {
                log_info!(LOG, "{who} heals {ally} by touch");
                cast(player, who, t, CURE, &cost, &ally)?;
                return Ok(Some(Step::Acted(format!("healed {ally}"))));
            }
        }
    }
    Ok(None)
}

/// How many scrolls of revivify the party keeps for its own, not read over the allies beside it.
const KEPT_SCROLLS: i64 = 1;

/// How many scrolls of revivify the party's living carry in all.
fn scrolls_held(player: &mut Player) -> Result<i64, BridgeError> {
    let asks: Vec<serde_json::Value> = story::party(player)?.iter().map(|m| json!({ "query": "TemplateIsInInventory", "args": [REVIVIFY_SCROLL, m, null] })).collect();
    let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)? };
    Ok(answers.iter().map(|a| a.pointer("/args/2").and_then(serde_json::Value::as_i64).unwrap_or(0).max(0)).sum())
}

/// A raising done with: the scroll is spent once the dead stands again (the story's call does not take it).
pub(super) fn spend_scroll(player: &mut Player, who: &str, doing: &Doing) {
    let Some(dead) = doing.at.as_ref().filter(|_| doing.deed.is(REVIVIFY)) else { return };
    if !player.bridge.is("IsDead", dead).unwrap_or(true) {
        let _ = player.bridge.call("TemplateRemoveFrom", &[json!(REVIVIFY_SCROLL), json!(who), json!(1)]);
    }
}

/// Words in the names of the spells that bring the fallen back into a fight.
const RAISES: [&str; 5] = ["RiseUndead", "AnimateDead", "Revivify", "Resurrect", "RaiseDead"];

/// The enemies to strike down first: whoever was seen in this fight to raise the fallen (while one of those stands,
/// every enemy felled stands up again: the death shepherds of the Mountain Pass raised their ghouls, and their
/// ghast, round after round, and a party that struck at those first felled the same ghoul four times), then
/// whoever was seen to take one of the party out of the fight (a ghast's claws paralyse whom they strike, and every
/// blow at one paralysed strikes true and twice as hard: a fighter stood so through a whole fight while the party
/// struck at others), then those the walkthrough names.
pub(super) fn first_down(player: &mut Player, objective: Option<&'static Objective>, foes: &[Foe]) -> Result<Vec<String>, BridgeError> {
    for foe in foes {
        let raises = player.state.casts.get(guid(&foe.name)).is_some_and(|casts| casts.iter().any(|c| !c.refused && RAISES.iter().any(|r| c.spell.contains(r))));
        if raises && player.combat.raisers.insert(foe.name.clone()) {
            log_info!(LOG, "{} raises the fallen: struck down first", foe.name);
        }
        let disables = player.state.disabled.iter().any(|(whom, by)| by == guid(&foe.name) && crate::play::party::teammate(player, whom));
        // (And who silences the party's casters: the sphere ends with whoever keeps it in mind.)
        let state = &player.state;
        let silencing = |of: &std::collections::BTreeMap<i64, String>| of.values().any(|sphere| state.spheres.get(sphere).is_some_and(|by| by == guid(&foe.name)));
        let silences = state.silences.iter().any(|(whom, of)| silencing(of) && tactics::caster(whom) && crate::play::party::teammate(player, whom));
        if (disables || silences) && !player.combat.disablers.contains(&foe.name) {
            log_info!(LOG, "{} {}: struck down first", foe.name, if silences { "silences the party's casters" } else { "takes the party's own out of the fight" });
            player.combat.disablers.push(foe.name.clone());
        }
    }
    // (Those at whatever the walkthrough wants kept alive, nearest it first: the shades that went for Halsin's portal
    // broke it, and Halsin with it, while the party shot at the archers behind them.)
    let mut pressing: Vec<(f64, String)> = Vec::new();
    for kept in player.combat.guarded.clone() {
        let Some(at) = player.bridge.position(kept)? else { continue };
        pressing.extend(foes.iter().map(|e| (flat_distance(e.at, at), e.name.clone())).filter(|(d, _)| *d <= PRESSING));
    }
    pressing.sort_by(|a, b| a.0.total_cmp(&b.0));
    let named = objective.map(|o| wanted(o.focus, foes)).unwrap_or_default();
    let beset = refuge::besetting(player, foes)?;
    let callers = super::odds::callers(player, foes)?;
    Ok(player
        .combat
        .raisers
        .iter()
        .cloned()
        .chain(player.combat.disablers.iter().cloned())
        .chain(callers)
        .chain(pressing.into_iter().map(|(_, n)| n))
        .chain(beset)
        .chain(named)
        .chain(super::plans::first(foes))
        .collect())
}

/// The names of those among `foes` an objective's `focus` wants down first, in its order: a part of a name stands for all who bear it, those
/// in sight and the weakest first. (Held against whole names, parts of names were nobody's: Lorroakan, the Grotto's sentries and the
/// bodyguards of Gortash were struck as they came.)
fn wanted(focus: &[&str], foes: &[Foe]) -> Vec<String> {
    let mut out = Vec::new();
    for part in focus {
        let mut named: Vec<&Foe> = foes.iter().filter(|f| f.name.contains(part)).collect();
        named.sort_by_key(|f| (!f.seen, f.hp));
        out.extend(named.into_iter().map(|f| f.name.clone()));
    }
    out
}

/// How far from whom it guards a member walks at the most in a fight, in metres (farther only towards it).
const LEASH: f64 = 9.0;
/// How near an enemy stands to whoever the walkthrough wants kept alive to be struck first, in metres.
const PRESSING: f64 = 5.0;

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

/// The spells an objective's fight needs that lay hold of somebody for many turns, each with the status it leaves on them.
const LASTS: [(&str, &str); 1] = [("Target_DominatePerson", "DOMINATE_PERSON")];

/// Casts the spell the objective's fight needs cast (see [`Objective::casts`]), by whoever of the party has it, walked
/// up to within its range first; the step taken, if one was.
pub(super) fn story_cast(player: &mut Player, who: &str, t: &mut Turn, objective: Option<&'static Objective>, movement: f64) -> Result<Option<Step>, BridgeError> {
    for &(spell, on) in objective.map_or(&[][..], |o| o.casts) {
        if !player.bridge.has_spell(who, spell)? {
            continue;
        }
        // (Who is won over stays so for ten turns: the spell again would be wasted on them.)
        let holds = match LASTS.iter().find(|(lasting, _)| *lasting == spell) {
            Some((_, status)) => player.bridge.has_status(on, status)? || player.bridge.is("IsDead", on)? || !player.bridge.is("IsInCombat", on)?,
            None => false,
        };
        if holds {
            continue;
        }
        let cost = player.combat.costs.of(spell);
        let turn_has = (!cost.action || t.actions > 0) && (!cost.bonus || t.bonus > 0);
        let Some(paid) = budget::payable(player, who, spell, &cost, 0.0)?.filter(|_| turn_has) else { continue };
        let (Some(at), Some(d)) = (player.bridge.position(on)?, player.bridge.distance(who, on)?) else { continue };
        let range = paid.range.unwrap_or(tactics::SPELL_RANGE);
        // (A mind is laid hold of only where it is seen: round a corner, half the way there is walked first.)
        let hidden = LASTS.iter().any(|(lasting, _)| *lasting == spell) && !player.bridge.sees(who, on)?;
        if d > range || hidden {
            if walk_nearer(player, who, t, on, at, d, if hidden { (d / 2.0).min(range - 1.0) } else { range - 1.0 }, movement)? {
                return Ok(Some(Step::Acted(format!("walked towards {on}, to cast {spell}"))));
            }
            continue;
        }
        log_info!(LOG, "{who} casts {spell} on {on}");
        cast(player, who, t, spell, &paid, on)?;
        return Ok(Some(Step::Acted(format!("cast {spell}"))));
    }
    Ok(None)
}

/// Takes a bonus action.
pub(super) fn take_bonus(player: &mut Player, who: &str, t: &mut Turn, bonus: Bonus) -> Result<Step, BridgeError> {
    match bonus {
        Bonus::Spell(spell, target, cost) => {
            log_info!(LOG, "{who} uses {spell} on {target}");
            cast(player, who, t, spell, &cost, &target)?;
        }
        Bonus::Drink(item) => {
            log_info!(LOG, "{who} drinks a healing potion");
            t.bonus = t.bonus.saturating_sub(1);
            player.bridge.use_item(who, &item, "bg3bot_drink")?;
            t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: QUIET_TIME, charged: None, deed: Deed::Quiet, action: false, at: None });
        }
        Bonus::Use(item, what, hasted) => {
            log_info!(LOG, "{who} uses {what}");
            t.bonus = t.bonus.saturating_sub(1);
            player.bridge.use_item(who, &item, "bg3bot_kit")?;
            if hasted {
                t.actions += 1;
            }
            t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: QUIET_TIME, charged: None, deed: Deed::Quiet, action: false, at: None });
        }
        Bonus::Hand(item, giver) => {
            // (No bonus action of anybody's: it is drunk with the taker's own, at the next look.)
            log_info!(LOG, "{who}, in danger with no healing potion of its own as good, is handed one out of {giver}'s pack");
            t.used.push(tactics::LENT.to_string());
            player.bridge.call("ToInventory", &[json!(item), json!(who), json!(1), json!(0), json!(0)])?;
            return Ok(Step::Acted("was handed a healing potion".into()));
        }
    }
    Ok(Step::Acted("took a bonus action".into()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_spot_is_caught_by_a_burst_within_its_reach_and_its_margin() {
        let bursts = [([0.0, 0.0, 0.0], 6.5), ([20.0, 0.0, 0.0], 11.5)];
        assert!(caught(&bursts, [6.0, 0.0, 0.0]), "within the biped's five metres and a step");
        assert!(!caught(&bursts, [6.6, 0.0, 0.0]), "clear of it");
        assert!(caught(&bursts, [9.0, 3.0, 0.0]) == caught(&bursts, [9.0, 0.0, 3.0]), "height is no distance");
        assert!(caught(&bursts, [10.0, 0.0, 0.0]), "within the titan's ten and a step, which reaches the other way");
        assert!(!caught(&[], [0.0; 3]), "nothing bursts");
    }

    use super::*;

    #[test]
    fn the_helm_is_fought_for_all_it_holds_until_the_ship_is_about_to_crash() {
        let helm = crate::play::story::walkthrough::MAIN_LINE.iter().find(|o| o.name == "use the Nautiloid's transponder").expect("in the line");
        let foe = |name: &str| Foe { name: name.into(), distance: 3.0, hp: 105, seen: true, at: [0.0; 3], asleep: false, controller: false, level: 1, whole: 1 };
        let zhalk = [foe("S_TUT_Helm_Devil_005_ed103005-fd71-457d-ae6c-39654bbd8f2e"), foe("S_TUT_Helm_BackUpCambion_001_dfd44248")];
        assert!(!under_fire(helm, &zhalk, 5), "his experience first");
        assert!(!under_fire(helm, &zhalk[1..], 8), "the cambions' too");
        assert!(under_fire(helm, &zhalk, 12), "before the ship crashes");
        assert!(helm.focus.iter().any(|f| zhalk[0].name.contains(f)));
    }

    #[test]
    fn a_member_that_took_a_ladder_keeps_to_its_floor_a_few_rounds_while_enemies_stand_on_it() {
        // (Never took one in this fight, or a long while ago: free to go.)
        assert!(!pause_on_floor(None, 5, true));
        assert!(!pause_on_floor(Some(1), 1 + LADDER_PAUSE, true));
        // (Took one this round or the last few, with an enemy on the floor it came to: stays on it.)
        assert!(pause_on_floor(Some(3), 3, true));
        assert!(pause_on_floor(Some(3), 3 + LADDER_PAUSE - 1, true));
        // (Nobody on its floor to fight: cut off, so it may go back.)
        assert!(!pause_on_floor(Some(3), 3, false));
    }

    #[test]
    fn a_part_of_a_name_is_everybody_s_who_bears_it() {
        let foe = |name: &str, hp: i64, seen: bool| Foe { name: name.into(), distance: 5.0, hp, seen, at: [0.0; 3], asleep: false, controller: false, level: 1, whole: 1 };
        let foes = [foe("S_LOW_Cultist_2", 40, true), foe("S_LOW_Guard_1", 5, true), foe("S_LOW_Cultist_1", 12, true), foe("S_LOW_Cultist_3", 1, false)];
        assert_eq!(wanted(&["S_LOW_Cultist", "S_LOW_Guard"], &foes), ["S_LOW_Cultist_1", "S_LOW_Cultist_2", "S_LOW_Cultist_3", "S_LOW_Guard_1"]);
        assert!(wanted(&["S_LOW_Orin"], &foes).is_empty());
    }

    #[test]
    fn nobody_walks_out_of_an_enemy_s_reach() {
        let foe = |distance: f64, asleep: bool| Foe { name: "ogre".into(), distance, hp: 20, seen: true, at: [distance, 0.0, 0.0], asleep, controller: false, level: 1, whole: 1 };
        let here = [0.0, 0.0, 0.0];
        assert_eq!(free_blows(&[foe(1.5, false)], here, [-8.0, 0.0, 0.0]), 1, "away from one in reach");
        assert_eq!(free_blows(&[foe(1.5, false)], here, [1.5, 0.0, 1.5]), 0, "still beside it");
        assert_eq!(free_blows(&[foe(1.5, true)], here, [-8.0, 0.0, 0.0]), 0, "it sleeps");
        assert_eq!(free_blows(&[foe(6.0, false)], here, [-8.0, 0.0, 0.0]), 0, "never in its reach");
        assert_eq!(free_blows(&[foe(6.0, false)], here, [12.0, 0.0, 0.0]), 1, "past one on the way");
        let pack = [foe(15.0, false), foe(17.0, false)];
        assert!(exposed(&pack, &[here], [14.0, 0.0, 0.0]), "alone into them");
        assert!(!exposed(&pack, &[[8.0, 0.0, 0.0]], [14.0, 0.0, 0.0]), "a companion has its back");
        assert!(!exposed(&pack[..1], &[here], [14.0, 0.0, 0.0]), "one alone is fair game");
    }
}
