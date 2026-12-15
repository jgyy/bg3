//! The jumps: how far a walker can jump, and the ordering of one (a long way down by one nobody is hurt by is jumped
//! alone, onto a spot with room; a jump that did not happen is tried onto another spot).

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::ladders::{CROSSINGS, DROPS};
use super::{closed_door, Chart, LOG, NO_JUMP_AGE, SAME_MISS};
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::map::falls;
use crate::map::grid::{place_of, Grid, STEP};
use crate::map::route::{joined, Leg, Route, MAX_JUMP};
use crate::play::story::{party, travel};
use crate::play::Player;
use crate::{log_debug, log_info};

/// Where the game refused every jump asked of it, run after run (a rail or a wall the map takes for a gap): the level
/// and a spot, kept clear of jumps from the start. (In the shadow-cursed lands a line of them held a run for 38 tries.)
const REFUSING: [(&str, Pos); 1] = [("SCL_Main_A", [32.5, -0.5, -739.0])];
/// The status of one whom no fall hurts (given in the Shadowfell, whose floating rocks are jumped down).
const FEATHER_FALL: &str = "FEATHER_FALL";
/// The status of the astral plane's gravity: three times the jump, and no fall hurts.
const ASTRAL_GRAVITY: &str = "CRE_ASTRALPRISON_GRAVITY";
/// How many times as far a character jumps in it.
const ASTRAL_TIMES: f64 = 3.0;
/// The most a jump is asked to go there, in metres.
const ASTRAL_JUMP: f64 = 15.0;

/// Whether no fall hurts `who` now: it has Feather Fall, or floats in the astral plane's gravity.
pub(crate) fn floats(player: &Player, who: &str) -> Result<bool, BridgeError> {
    Ok(player.bridge.has_status(who, FEATHER_FALL)? || player.bridge.has_status(who, ASTRAL_GRAVITY)?)
}
/// A jump this far down is a long way: made one at a time, nobody linked to another.
pub(super) const LONG_FALL: f64 = 3.5;
/// The least a jump is asked to go across, in metres: the game refuses one of half a metre (up or down a ledge's lip),
/// and each refusal kept jumps from the spot for hours.
const SHORT_JUMP: f64 = 1.5;
/// How far from both ends of its jump a jumper is taken to have been moved elsewhere (a journey by the map, a scene).
const MOVED_ELSEWHERE: f64 = 12.0;
/// How long one long jump is given before the next is made (the game's time): they follow close on one another, apart
/// no longer than they must be.
const FALL_PACE: Duration = Duration::from_secs(3);
/// How long a jump ordered is given to happen before another order (the game's time).
const JUMP_SETTLE: Duration = Duration::from_secs(2);
/// How long the spots no jump took to from a spot are kept from.
const MISSED_AGE: Duration = Duration::from_secs(30);

/// How near its landing a jumper is to have made the jump.
pub(super) const LANDED: f64 = 2.0;
/// How long a jump is given to land before it is taken not to have happened, in the game's time.
const JUMP_TIME: Duration = Duration::from_secs(6);
/// The least of that in the bot's own time (the faster the game runs, the less of it a jump that is to happen takes).
const LEAST_JUMP_TIME: Duration = Duration::from_millis(2500);

/// How long a jump is given to land, in the bot's time.
fn jump_time(player: &Player) -> Duration {
    JUMP_TIME.div_f64(player.speed.max(1.0)).max(LEAST_JUMP_TIME)
}

/// How near a drop's landing somebody is for the drop to part them from others (see [`across_a_drop`]).
const BY_A_DROP: f64 = 80.0;
/// How near a landing spot another stands to take it (the game refuses a jump onto a companion).
const TAKEN: f64 = 0.9;

/// Whether a way over deep water parts `who` from `host`: one of the level's drops is by them and no walk joins them.
/// Linked across it, a follower jumps after the leader from wherever it stands (one fell into the chasm so).
pub(crate) fn across_a_drop(player: &mut Player, who: &str, host: &str) -> Result<bool, BridgeError> {
    let level = player.travel.chart.fixtures.level.clone();
    let ends: Vec<Pos> = DROPS.iter().chain(&CROSSINGS).filter(|d| d.0 == level).map(|d| d.2).collect();
    if ends.is_empty() {
        return Ok(false);
    }
    let (Some(a), Some(b)) = (player.bridge.position(who)?, player.bridge.position(host)?) else { return Ok(false) };
    if !ends.iter().any(|end| flat_distance(*end, a) < BY_A_DROP || flat_distance(*end, b) < BY_A_DROP) {
        return Ok(false);
    }
    Ok(super::ready(player, who)?.is_some_and(|map| !joined(&map.grid, a, b)))
}

/// Whether a walk alone joins `a` and `b` on the map of the level `who` is in.
pub(crate) fn one_ground(player: &mut Player, who: &str, a: Pos, b: Pos) -> Result<bool, BridgeError> {
    Ok(super::ready(player, who)?.is_some_and(|map| joined(&map.grid, a, b)))
}

/// The spot on the landing's floor nearest `landing` that nobody of `taken` stands on and `from` can reach with a jump
/// of `reach` metres; `landing` itself where there is none.
fn free_near(grid: &Grid, landing: Pos, taken: &[Pos], from: Pos, reach: f64) -> Pos {
    let (east, north) = place_of(landing[0], landing[2]);
    let free = (-3..=3)
        .flat_map(|de| (-3..=3).map(move |dn| (de, dn)))
        .filter_map(|(de, dn)| grid.floor_near(east + de, north + dn, landing[1] as f32, STEP))
        .map(|node| grid.position(node))
        .filter(|p| flat_distance(from, *p) <= reach && taken.iter().all(|t| (t[1] - p[1]).abs() > 2.0 || flat_distance(*t, *p) > TAKEN));
    free.min_by(|a, b| super::apart(*a, landing).total_cmp(&super::apart(*b, landing))).unwrap_or(landing)
}

/// The spells that triple a jump (they leave [`LONG_JUMP`]): the githyanki's own first (once a rest, no slot spent).
const JUMP_SPELLS: [&str; 2] = ["Target_Jump_Githyanki", "Target_Jump"];
/// The status those spells leave, and how many times as far its bearer jumps.
const LONG_JUMP: (&str, f64) = ("LONG_JUMP", 3.0);
/// How near the one a jump spell is for its caster stands (it is cast by touch: from farther, the engine would walk the
/// caster there, across the very gap).
const TOUCH_NEAR: f64 = 6.0;
/// How long a jump spell is given to take before it is cast again.
const SPELL_TAKES: Duration = Duration::from_secs(8);
/// How often a jump spell that did not take is cast on one before it is given up.
const SPELL_TRIES: u8 = 3;

/// Casts on `weak` a spell that triples its jump, by a member standing near it: whether one is cast or still awaited.
fn boost(player: &mut Player, weak: &str) -> Result<bool, BridgeError> {
    let tries = match &player.travel.boosted {
        Some((of, at, tries)) if same(of, weak) && at.elapsed() < SPELL_TAKES => return Ok(*tries <= SPELL_TRIES),
        Some((of, _, tries)) if same(of, weak) => *tries,
        _ => 0,
    };
    if tries >= SPELL_TRIES {
        return Ok(false);
    }
    for member in party(player)? {
        if !same(&member, weak) && !player.bridge.distance(&member, weak)?.is_some_and(|d| d <= TOUCH_NEAR) {
            continue;
        }
        for spell in JUMP_SPELLS {
            if player.bridge.has_spell(&member, spell)? && player.bridge.hitpoints(&member)? != Some(0) {
                log_info!(LOG, "{member} casts {spell} on {weak}, who cannot make the jump alone");
                player.bridge.use_spell(&member, spell, weak)?;
                player.travel.boosted = Some((weak.to_string(), Instant::now(), tries + 1));
                player.travel.chart.leaps.remove(guid(weak));
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The member beside `who` (other than it and the host, which crosses first) that cannot jump `gap` metres without a
/// jump spell, if any: it is helped over before `who`, the caster perhaps, leaves its side.
fn left_short(player: &mut Player, who: &str, gap: f64) -> Result<Option<String>, BridgeError> {
    let host = player.story.host.clone().unwrap_or_default();
    for member in party(player)? {
        if same(&member, who) || same(&member, &host) || !player.bridge.distance(&member, who)?.is_some_and(|d| d <= TOUCH_NEAR) {
            continue;
        }
        let reach = leap(player, &member)?;
        if reach + LEAP_SLACK < gap && reach * LONG_JUMP.1 + LEAP_SLACK >= gap {
            return Ok(Some(member));
        }
    }
    Ok(None)
}

/// A jump of the host's under way.
#[derive(Debug, Clone, Copy)]
pub(super) struct Jumping {
    /// where it lands
    pub(super) landing: Pos,
    /// where it was made from
    pub(super) from: Pos,
    /// when it was ordered
    pub(super) since: Instant,
    /// the newest event then
    pub(super) seq: i64,
}

/// Whether a jump of the host's is under way (it stands still while it gathers itself for one).
pub(crate) fn jumping(player: &Player) -> bool {
    player.travel.chart.jumping.is_some_and(|j| j.since.elapsed() < jump_time(player))
}

/// How near the end of a jump from `from` to `landing` a jumper counts as having made it: [`LANDED`], and for a short
/// jump half its length (who still stands where it was to be made from has not made it).
pub(super) fn made(from: Pos, landing: Pos) -> f64 {
    LANDED.min(super::apart(from, landing) / 2.0)
}

/// Whether `who` (at `at`) is still in the middle of the jump ordered. One refused, or not landed in time (too far for
/// the jumper, or something the map does not know is in the way), is kept off: its landing and where it was made from.
pub(super) fn in_flight(player: &mut Player, who: &str, at: Pos, name: &str) -> bool {
    let Some(jump) = player.travel.chart.jumping else { return false };
    let refused = player.state.outcome(who, jump.seq, |spell| spell == "Projectile_Jump") == Some(true);
    log_debug!(
        LOG,
        "{name}: jump to {:?} from {:?}: now at [{:.2}, {:.2}, {:.2}], {:.1} m from the landing, {:.1} s ago{}",
        jump.landing,
        jump.from,
        at[0],
        at[1],
        at[2],
        super::apart(at, jump.landing),
        jump.since.elapsed().as_secs_f64(),
        if refused { ", refused" } else { "" }
    );
    // (Height counted: a jump up a ledge lands barely a step off, on another floor.)
    if !refused && super::apart(at, jump.landing) <= made(jump.from, jump.landing) {
        (player.travel.chart.jumping, player.travel.chart.refusal) = (None, None);
        player.travel.landed = Some(Instant::now());
        return false;
    }
    if !refused && jump.since.elapsed() < jump_time(player) {
        return true;
    }
    // (Moved elsewhere meanwhile, by the map or a scene: nothing against the spot.)
    if super::apart(at, jump.landing) > MOVED_ELSEWHERE && super::apart(at, jump.from) > MOVED_ELSEWHERE {
        player.travel.chart.jumping = None;
        return false;
    }
    if refused && player.travel.chart.once_more(jump.landing) {
        log_info!(LOG, "{name}: the game refused the jump to {:?}: ordered again from where {who} stands", jump.landing);
        player.travel.chart.jumping = None;
        return false;
    }
    log_info!(LOG, "{name}: the jump to {:?} did not land: going another way", jump.landing);
    player.travel.chart.jumping = None;
    for spot in [jump.landing, jump.from] {
        let key = format!("jump {:.1} {:.1} {:.1}", spot[0], spot[1], spot[2]);
        *player.travel.chart.missed.entry(key.clone()).or_default() += 1;
        player.travel.chart.shut.insert(key, (spot, Instant::now()));
    }
    // (And no jump about them: the next spot along the wall that was taken for a gap fares no better.)
    player.travel.chart.missed_jump(&[jump.landing, jump.from], refused);
    player.travel.chart.way = None;
    false
}

/// How far short of its target a way may end and still have its drops down made (a way that gets there is taken as it is).
const DROP_SHORT: f64 = 10.0;
/// How far a jump must go down to be a drop (one the walker cannot climb back up: no walk is planned that way).
const DROP: f64 = 1.0;
/// How far short of its target a way may end and still go through a passage that sets its user down elsewhere.
const PASSAGE_SHORT: f64 = 40.0;
/// How far a passage sets its user down for it to lead elsewhere (a ladder or a climb comes out where it goes in).
const ELSEWHERE: f64 = 25.0;

/// A way that does not reach its target, cut short of its first drop down: where the way ends well short of the target it only
/// gets nearer to it, and a drop made for that is one nothing leads back up from (the party once jumped 3.6 m down into a
/// walled yard at Waukeen's Rest and stood there, no walk leading on, until a waypoint took it away). Likewise a way that
/// ends far short is cut before a passage to another part of the level: the parts lie side by side on the level's ground,
/// so "nearer" there means nothing (a way 1,364 m long, to end 199 m from the crypt, led down a village well into
/// another cave).
pub(super) fn without_drops(route: Route, from: Pos, to: Pos) -> Route {
    if route.short <= DROP_SHORT {
        return route;
    }
    let end = |leg: &Leg| match leg {
        Leg::Walk(p) | Leg::Use(_, p) | Leg::Jump(p) => *p,
    };
    let mut before = from;
    for (i, leg) in route.legs.iter().enumerate() {
        let drop = matches!(leg, Leg::Jump(p) if before[1] - p[1] > DROP);
        let passage = route.short > PASSAGE_SHORT && matches!(leg, Leg::Use(_, p) if flat_distance(before, *p) > ELSEWHERE);
        if drop || passage {
            let legs: Vec<Leg> = route.legs[..i].to_vec();
            let last = legs.last().map_or(from, end);
            return Route { short: super::apart(last, to), legs };
        }
        before = end(leg);
    }
    route
}

/// The jumps ordered of a walker from where it stands.
#[derive(Debug, Clone)]
pub(super) struct Ordered {
    /// where it stood
    from: Pos,
    /// the spots it was told to jump to, the last one last
    spots: Vec<Pos>,
    /// when the last was ordered
    at: Instant,
}

/// What anyone jumps, in metres, before its strength adds to it (the game's `Projectile_Jump`: a range of 4.5 m and
/// a metre for each point of the jumper's strength modifier).
const JUMP_BASE: f64 = 4.5;
/// How long what a walker was found to jump is taken to hold.
const LEAP_AGE: Duration = Duration::from_secs(5);
/// How much farther than its reach a jump may be measured (the jumper takes off a step from where it was measured).
const LEAP_SLACK: f64 = 0.6;

/// How far `who` can jump now, as the game lets a player's character jump: [`JUMP_BASE`] and its strength's
/// modifier, half of that under a heavy pack and nothing under a heavier one (see [`crate::play::pack`]), and no
/// farther than the map plans a jump. No jump is planned, nor ordered, that the walker could not make itself: the
/// story's order to jump is carried out whatever the jumper could do, and a jump it could not make sets it down
/// where it was told to land, at once, as nothing a player does.
pub(crate) fn leap(player: &mut Player, who: &str) -> Result<f64, BridgeError> {
    let key = crate::bridge::osi::guid(who).to_string();
    if let Some((at, leap)) = player.travel.chart.leaps.get(&key) {
        if at.elapsed() < LEAP_AGE {
            return Ok(*leap);
        }
    }
    let strength = player.bridge.query("GetAbility", &[json!(who), json!("Strength"), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)).unwrap_or(10);
    let times = if player.bridge.has_status(who, LONG_JUMP.0)? { LONG_JUMP.1 } else { 1.0 };
    let reach = (JUMP_BASE + (strength - 10).div_euclid(2) as f64) * crate::play::pack::jump_share(player, who)? * times;
    let leap = if player.bridge.has_status(who, ASTRAL_GRAVITY)? { (reach * ASTRAL_TIMES).clamp(0.0, ASTRAL_JUMP) } else { reach.clamp(0.0, MAX_JUMP) };
    player.travel.chart.leaps.insert(key, (Instant::now(), leap));
    Ok(leap)
}

/// How much farther than a follower's reach it is kept from a jump over a drop (followers take off where they stand,
/// not at the edge the leader jumped from).
pub(super) const FOLLOWER_SPARE: f64 = 1.0;
/// How long what the followers can jump is taken to hold.
const FOLLOWERS_AGE: Duration = Duration::from_secs(5);

/// The longest jump over a drop that `who`'s way may take while others follow it: the reach of the weakest of the
/// party linked to it, with a metre to spare. None for one who walks alone (a companion led: each of its jumps is
/// ordered from its edge).
pub(super) fn drop_leap(player: &mut Player, who: &str) -> Result<Option<f64>, BridgeError> {
    if player.story.host.as_deref().is_none_or(|host| !same(host, who)) {
        return Ok(None);
    }
    if let Some((at, most)) = player.travel.chart.followers {
        if at.elapsed() < FOLLOWERS_AGE {
            return Ok(most);
        }
    }
    let mut most: Option<f64> = None;
    for member in party(player)? {
        if same(&member, who) || player.bridge.hitpoints(&member)? == Some(0) {
            continue;
        }
        let linked = player.bridge.query("InSamePartyGroup", &[json!(member), json!(who), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)) == Some(1);
        if linked {
            let reach = (leap(player, &member)? - FOLLOWER_SPARE).max(0.0);
            most = Some(most.map_or(reach, |m| m.min(reach)));
        }
    }
    player.travel.chart.followers = Some((Instant::now(), most));
    Ok(most)
}

/// Whether a long jump was made a moment ago (the next waits: two in the air may knock one off).
pub(super) fn in_the_air(player: &Player) -> bool {
    player.travel.falling.is_some_and(|t| t.elapsed() < FALL_PACE.div_f64(player.speed.max(1.0)))
}

/// Makes `who` jump to `landing` (the jump every character has: a player's click on the far side of a gap), where
/// it can jump that far now ([`leap`]); where it lands, when a jump was ordered (or one is under way). A long way down
/// (one nobody is hurt by) is jumped alone, the party unlinked first (the linked follow the leader's jump), to a spot
/// with room; a jump the walker did not make (the game refuses one onto a spot something stands on) is tried onto
/// another spot.
pub(super) fn jump(player: &mut Player, grid: &Grid, who: &str, landing: Pos) -> Result<Option<Pos>, BridgeError> {
    let (reach, from) = (leap(player, who)?, player.bridge.position(who)?);
    // (Nor a jump through a closed door: it is no gap to jump.)
    if let Some(door) = from.map(|from| closed_door(player, from, landing)).transpose()?.flatten() {
        log_info!(LOG, "no jump for {who}: the closed door {door} stands in the way");
        return Ok(None);
    }
    let Some(from) = from else { return Ok(None) };
    let key = guid(who).to_string();
    let mut missed = Vec::new();
    if let Some(last) = player.travel.chart.ordered.get(&key).filter(|o| flat_distance(o.from, from) < 0.5 && (o.from[1] - from[1]).abs() < 0.5) {
        if last.at.elapsed() < JUMP_SETTLE.div_f64(player.speed.max(1.0)) {
            return Ok(last.spots.last().copied());
        }
        if last.at.elapsed() < MISSED_AGE {
            missed = last.spots.clone();
        }
    }
    // (A jump down reaches farther: asked only of one whom the fall does not hurt.)
    let down = from[1] - landing[1] > 1.0 && floats(player, who)?;
    let reach = if down { falls::reach_down(reach, from[1] - landing[1]) } else { reach };
    // (Over deep water and wide gaps too: one at a time, the others unlinked, which jump from wherever they stand.)
    let level = player.travel.chart.fixtures.level.clone();
    let over_water = DROPS.iter().any(|d| d.0 == level && flat_distance(d.2, landing) < LANDED)
        || CROSSINGS.iter().any(|c| c.0 == level && [c.1, c.2].iter().any(|end| flat_distance(*end, landing) < LANDED) && flat_distance(from, landing) > SHORT_JUMP * 2.0);
    if over_water && in_the_air(player) {
        return Ok(None);
    }
    let host_leads = player.story.host.as_deref().is_some_and(|h| same(h, who));
    if over_water && !host_leads {
        if let Some(weak) = left_short(player, who, flat_distance(from, landing))? {
            if boost(player, &weak)? {
                return Ok(None);
            }
        }
    }
    let long = (down && from[1] - landing[1] > LONG_FALL) || over_water;
    let mut spot = landing;
    if long || !missed.is_empty() {
        let mut taken = missed.clone();
        for member in party(player)? {
            if !same(&member, who) {
                taken.extend(player.bridge.position(&member)?);
            }
        }
        // (Over deep water as near the take-off as it can be: the farther, the likelier it falls short.)
        spot = if over_water {
            free_near(grid, landing, &taken, from, reach)
        } else {
            Some(falls::landing(grid, landing, &taken)).filter(|s| flat_distance(from, *s) <= reach + LEAP_SLACK).unwrap_or(landing)
        };
        if !missed.is_empty() {
            log_info!(LOG, "{who} did not jump to {landing:?}: to {spot:?} instead");
        }
    }
    if flat_distance(from, spot) < SHORT_JUMP {
        spot = farther(grid, from, spot);
    }
    if flat_distance(from, spot) > reach + LEAP_SLACK {
        if over_water && !host_leads {
            if reach * LONG_JUMP.1 + LEAP_SLACK >= flat_distance(from, spot) && boost(player, who)? {
                return Ok(None);
            }
            // (Nobody can help it over: it waits where it is, neither called nor gone back for.)
            travel::leave_behind(player, who);
        }
        log_info!(LOG, "{who} cannot jump to {spot:?} now (it jumps {reach:.1} m): no jump is ordered");
        return Ok(None);
    }
    if long {
        if let Some(host) = player.story.host.clone() {
            travel::scatter(player, &host)?;
        }
        player.travel.falling = Some(Instant::now());
    }
    let ordered = player.bridge.call("UseSpellAtPosition", &[json!(who), json!("Projectile_Jump"), json!(spot[0]), json!(spot[1]), json!(spot[2]), json!(0)])?;
    if ordered {
        missed.push(spot);
        player.travel.chart.ordered.insert(key, Ordered { from, spots: missed, at: Instant::now() });
    }
    Ok(ordered.then_some(spot))
}

/// The ground [`SHORT_JUMP`] from `from` in the direction of `to`, on the floor `to` is on: a jump so short the game
/// refuses it is made to a spot farther along; `to` where the ground does not go on that far.
fn farther(grid: &Grid, from: Pos, to: Pos) -> Pos {
    let (east, north) = (to[0] - from[0], to[2] - from[2]);
    let len = (east * east + north * north).sqrt();
    if len < 0.05 {
        return to;
    }
    let along = [from[0] + east / len * SHORT_JUMP, to[1], from[2] + north / len * SHORT_JUMP];
    let (e, n) = place_of(along[0], along[2]);
    grid.floor_near(e, n, to[1] as f32, STEP / 2.0).map_or(to, |node| grid.position(node))
}

/// How many times the game refuses a jump before it is held to be none.
const REFUSALS: u32 = 3;
/// How near the landings of two jumps refused are one jump, in metres (it is ordered again onto a spot beside the first).
const SAME_LANDING: f64 = 2.0;
/// How long a refusal is remembered.
const REFUSAL_AGE: Duration = Duration::from_secs(60);

impl Chart {
    /// Notes that the game refused a jump to `landing`; whether it is to be ordered again. (It refuses one of a walker not yet
    /// come to rest, too: the jump over the rift to the kuo-toa's cove, made twice before, was barred for half a day so.)
    pub(super) fn once_more(&mut self, landing: Pos) -> bool {
        let before = self.refusal.filter(|(at, _, when)| flat_distance(*at, landing) <= SAME_LANDING && when.elapsed() < REFUSAL_AGE).map_or(0, |(_, times, _)| times);
        self.refusal = (before + 1 < REFUSALS).then(|| (landing, before + 1, Instant::now()));
        self.refusal.is_some()
    }

    /// Notes that a jump between `spots` (where it was made from, where it was to land) did not land: no jump starts or
    /// lands about them for a while (for long where one did not land there before). A jump is one miss, however near
    /// its two ends are to one another.
    pub(super) fn missed_jump(&mut self, spots: &[Pos], refused: bool) {
        let mut hit: Vec<usize> = Vec::new();
        for spot in spots {
            let at = match self.missed_jumps.iter().position(|(at, _, _)| flat_distance(*at, *spot) <= SAME_MISS) {
                Some(i) => i,
                None => {
                    self.missed_jumps.push((*spot, Instant::now(), 0));
                    self.missed_jumps.len() - 1
                }
            };
            if !hit.contains(&at) {
                hit.push(at);
            }
        }
        for i in hit {
            self.missed_jumps[i].1 = Instant::now();
            // (A jump the game refused at once is a miss for good: it counts as the last of them.)
            self.missed_jumps[i].2 = if refused { NO_JUMP_AGE.len() } else { self.missed_jumps[i].2 + 1 };
        }
    }

    /// The spots about which jumps did not land more than once, and those about which the game refused one (kept across
    /// runs: a wall mistaken for a gap stays one).
    pub(crate) fn failing_jumps(&self) -> (Vec<Pos>, Vec<Pos>) {
        let spots = |pred: &dyn Fn(usize) -> bool| self.missed_jumps.iter().filter(|(_, _, times)| pred(*times)).map(|(spot, _, _)| *spot).collect();
        (spots(&|times| times == 2), spots(&|times| times >= NO_JUMP_AGE.len()))
    }

    /// Takes up the spots kept of jumps that failed (as if they had just failed again), and of those refused.
    pub(crate) fn restore_jumps(&mut self, failed: &[Pos], refused: &[Pos]) {
        for spot in failed {
            self.missed_jumps.push((*spot, Instant::now(), 2));
        }
        for spot in refused {
            self.missed_jumps.push((*spot, Instant::now(), NO_JUMP_AGE.len()));
        }
    }

    /// The spots no jump starts or lands about now.
    pub(super) fn no_jumps(&self) -> Vec<Pos> {
        let known = REFUSING.iter().filter(|(level, _)| *level == self.fixtures.level).map(|(_, at)| *at);
        self.missed_jumps.iter().filter(|(_, when, times)| when.elapsed() < NO_JUMP_AGE[(*times).min(NO_JUMP_AGE.len()) - 1]).map(|(spot, _, _)| *spot).chain(known).collect()
    }
}

/// The landing of the jump right after the walk at the head of `legs`, when every step of that walk lies within a
/// take-off of `from`: one standing there makes the jump, it does not walk.
pub(super) fn lip_of_a_jump(legs: &[Leg], from: Pos) -> Option<Pos> {
    let walks = legs.iter().take_while(|leg| matches!(leg, Leg::Walk(_))).count();
    let Some(Leg::Jump(landing)) = legs.get(walks) else { return None };
    legs[..walks].iter().all(|leg| flat_distance(super::end(leg), from) <= super::TAKE_OFF).then_some(*landing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_led_to_the_lip_of_a_jump_makes_it() {
        let (lip, below) = ([-569.75, -116.6, -1440.25], [-581.75, -133.5, -1433.25]);
        let legs = [Leg::Walk(lip), Leg::Jump(below), Leg::Walk([-585.0, -133.5, -1431.0])];
        assert_eq!(lip_of_a_jump(&legs, [-569.8, -116.6, -1440.2]), Some(below), "standing at the lip");
        assert_eq!(lip_of_a_jump(&legs, [-560.0, -116.6, -1440.2]), None, "the walk to the lip comes first");
        assert_eq!(lip_of_a_jump(&legs[1..], lip), Some(below), "the jump next of all");
        assert_eq!(lip_of_a_jump(&[Leg::Walk(lip)], lip), None, "no jump on the way");
    }

    #[test]
    fn a_way_that_falls_short_is_cut_before_its_first_drop() {
        let from = [0.0, 40.0, 0.0];
        let to = [30.0, 36.0, 0.0];
        let legs = vec![Leg::Walk([5.0, 40.0, 0.0]), Leg::Jump([6.5, 36.4, 0.0]), Leg::Walk([8.0, 36.4, 0.0])];
        let cut = without_drops(Route { legs: legs.clone(), short: 22.0 }, from, to);
        assert_eq!(cut.legs, vec![Leg::Walk([5.0, 40.0, 0.0])], "the walk to the edge stays, the drop goes");
        assert!(cut.short > 22.0, "and the way ends farther from the target for it");
        let reaches = Route { legs: legs.clone(), short: 2.0 };
        assert_eq!(without_drops(reaches.clone(), from, to), reaches, "a way that gets there is taken as it is");
        let up = vec![Leg::Walk([5.0, 36.0, 0.0]), Leg::Jump([6.5, 40.4, 0.0])];
        assert_eq!(without_drops(Route { legs: up.clone(), short: 22.0 }, [0.0, 36.0, 0.0], to).legs, up, "a jump up is no drop");
        let well = vec![Leg::Walk([5.0, 40.0, 0.0]), Leg::Use("well".into(), [400.0, 0.0, 200.0]), Leg::Walk([402.0, 0.0, 200.0])];
        let far = without_drops(Route { legs: well.clone(), short: 199.0 }, from, to);
        assert_eq!(far.legs, vec![Leg::Walk([5.0, 40.0, 0.0])], "no passage elsewhere for a way that ends far short");
        assert_eq!(without_drops(Route { legs: well.clone(), short: 20.0 }, from, to).legs, well, "but one that all but gets there takes it");
    }

    #[test]
    fn a_jump_the_game_would_refuse_as_too_short_goes_farther_where_the_ground_goes_on() {
        let grid = Grid::of((0..12).map(|i| (i, 0, 2.0)).collect());
        let spot = farther(&grid, [0.25, 1.2, 0.25], [0.75, 2.0, 0.25]);
        assert_eq!(spot, [1.75, 2.0, 0.25]);
        let short = Grid::of(vec![(0, 0, 2.0), (1, 0, 2.0)]);
        assert_eq!(farther(&short, [0.25, 1.2, 0.25], [0.75, 2.0, 0.25]), [0.75, 2.0, 0.25], "nowhere farther to go");
    }

    #[test]
    fn a_short_jump_is_not_made_where_it_was_to_be_made_from() {
        let (from, landing) = ([0.0, 43.0, 0.0], [1.6, 42.7, 0.0]);
        assert!(super::super::apart(from, landing) > made(from, landing));
        assert!((made([0.0, 0.0, 0.0], [6.0, 0.0, 0.0]) - LANDED).abs() < 1e-9);
    }
}
