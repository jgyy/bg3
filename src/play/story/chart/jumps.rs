//! The jumps: how far a walker can jump, and the ordering of one (a long way down by one nobody is hurt by is jumped
//! alone, onto a spot with room; a jump that did not happen is tried onto another spot).

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

pub(super) use super::climbing::Jumping;
use super::climbing::{airborne, Ordered};
use super::ladders::{CROSSINGS, DROPS};
use super::{closed_door, Chart, LOG, NO_JUMP_AGE, SAME_MISS};
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::map::falls;
use crate::map::grid::{place_of, Grid, CELL};
use crate::map::route::{joined, Leg, Route, MAX_JUMP};
use crate::map::LevelMap;
use crate::play::combat::budget::{payable, Cost};
use crate::play::story::walkthrough::Goal;
use crate::play::story::{party, travel};
use crate::play::Player;
use crate::{log_debug, log_info};

/// The status of one whom no fall hurts (given in the Shadowfell, whose floating rocks are jumped down).
const FEATHER_FALL: &str = "FEATHER_FALL";
/// The status of the astral plane's gravity: three times the jump, and no fall hurts.
const ASTRAL_GRAVITY: &str = "CRE_ASTRALPRISON_GRAVITY";
/// How far anybody jumps in it, in metres: three times as far as elsewhere, 13.5 m for the weakest (Status_BOOST.txt), and farther down than on the level (`HasHighGroundRangeExtension` of
/// Projectile_Jump). The one way on from the rock the party comes out on is a jump 21 m across and 9 m down, for a wizard as for a barbarian.
const ASTRAL_JUMP: f64 = 23.0;

/// Whether no fall hurts `who` now: it has Feather Fall, or floats in the astral plane's gravity.
pub(crate) fn floats(player: &Player, who: &str) -> Result<bool, BridgeError> {
    Ok(player.bridge.has_status(who, FEATHER_FALL)? || player.bridge.has_status(who, ASTRAL_GRAVITY)?)
}
/// A jump this far down is a long way: made one at a time, nobody linked to another.
pub(super) const LONG_FALL: f64 = 3.5;
/// The least a jump is asked to go across, in metres: the game refuses one of half a metre (up or down a ledge's lip), and each refusal kept jumps from the spot for hours.
pub(super) const SHORT_JUMP: f64 = 1.5;
/// How far from both ends of its jump a jumper is taken to have been moved elsewhere (a journey by the map, a scene).
const MOVED_ELSEWHERE: f64 = 12.0;
/// How long one long jump is given before the next is made (the game's time): they follow close on one another, apart no longer than they must be.
const FALL_PACE: Duration = Duration::from_secs(3);
/// How long a jump ordered is given to happen before another order (the game's time).
const JUMP_SETTLE: Duration = Duration::from_secs(2);
/// How long the spots no jump took to from a spot are kept from.
pub(super) const MISSED_AGE: Duration = Duration::from_secs(30);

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
/// How long one told to jump is on its way to where it was told to.
const IN_FLIGHT: Duration = Duration::from_secs(8);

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

/// The spells that triple a jump (they leave [`LONG_JUMP`]): the githyanki's own first (once a rest, no slot spent).
const JUMP_SPELLS: [&str; 2] = ["Target_Jump_Githyanki", "Target_Jump"];
/// The status those spells leave, and how many times as far its bearer jumps.
const LONG_JUMP: (&str, f64) = ("LONG_JUMP", 3.0);
/// How near the one a jump spell is for its caster stands (it is cast by touch: from farther, the engine would walk the caster there, across the very gap).
const TOUCH_NEAR: f64 = 6.0;
/// How far above or below at most.
const LEVEL_WITH: f64 = 1.5;
/// How long a jump spell is given to take before it is cast again.
const SPELL_TAKES: Duration = Duration::from_secs(8);
/// How often a jump spell that did not take is cast on one before it is given up.
const SPELL_TRIES: u8 = 3;
/// How long the tries on one count: at a gap come to later it is helped anew.
const TRIES_AGE: Duration = Duration::from_secs(60);
/// How far from the host one who cannot make its jump alone may be for the host to wait for it at the edge, in metres.
const COMES_FROM: f64 = 30.0;
/// How long the host waits at a gap's edge for those who are to be helped over it, and for whoever helps them.
const COMES_IN: Duration = Duration::from_secs(10);
/// How long a way is kept to what the weakest of the party can jump, once it was taken for it.
const TOGETHER_FOR: Duration = Duration::from_secs(180);
/// How much farther from the target the way the whole party can take may end than the host's own, in metres.
const AS_NEAR: f64 = 1.0;

/// A jump spell cast.
#[derive(Debug, Clone)]
pub(crate) struct Boost {
    /// on whom
    on: String,
    /// by whom
    by: String,
    /// the spell
    spell: &'static str,
    /// what it took of its caster (None once given back: it did not take)
    paid: Option<Cost>,
    /// when
    at: Instant,
    /// how many were cast on the same one of late
    tries: u8,
    /// the newest event then
    seq: i64,
}

/// Who of the party can pay for a jump spell now (whatever a rest brings back once is cast once, as a player casts it): the caster, the spell and what it takes; the one nearest to `weak` first.
fn caster(player: &mut Player, weak: &str) -> Result<Option<(String, &'static str, Cost)>, BridgeError> {
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    let mut best: Option<(f64, String, &'static str, Cost)> = None;
    for member in party(player)? {
        if player.bridge.hitpoints(&member)? == Some(0) {
            continue;
        }
        let far = if same(&member, weak) { 0.0 } else { player.bridge.distance(&member, weak)?.unwrap_or(f64::MAX) };
        if best.as_ref().is_some_and(|b| b.0 <= far) {
            continue;
        }
        for spell in JUMP_SPELLS {
            if !player.bridge.has_spell(&member, spell)? {
                continue;
            }
            if let Some(paid) = payable(player, &member, spell, &player.combat.costs.of(spell), 0.0)? {
                best = Some((far, member, spell, paid));
                break;
            }
        }
    }
    Ok(best.map(|(_, member, spell, paid)| (member, spell, paid)))
}

/// Whether the game refused the jump spell `cast`: it says so at once, and nothing is to be waited for. (Each of a dozen casts on Wyll, whom Jaheira could not reach on
/// a narrow roof, was given its eight seconds, and the count of them began anew with each one on herself: "now characters not moving", 2026-12-26.)
fn turned_down(player: &Player, cast: &Boost) -> bool {
    player.state.outcome(&cast.by, cast.seq, |spell| spell == cast.spell) == Some(true)
}

/// Whether a jump spell was cast on `who` a moment ago, and has yet to take.
pub(super) fn awaits_a_boost(player: &Player, who: &str) -> bool {
    player.travel.boosted.iter().any(|b| same(&b.on, who) && b.at.elapsed() < SPELL_TAKES && !turned_down(player, b))
}

/// Casts on `weak` a spell that triples its jump, by a member standing near it: whether one is cast or still awaited.
fn boost(player: &mut Player, weak: &str) -> Result<bool, BridgeError> {
    let mut tries = 0;
    player.travel.boosted.retain(|b| b.at.elapsed() < TRIES_AGE);
    if let Some(last) = player.travel.boosted.iter().find(|b| same(&b.on, weak)).cloned() {
        let refused = turned_down(player, &last);
        if last.at.elapsed() < SPELL_TAKES && !refused {
            // (Measured anew at the next look: the spell may have taken by then.)
            player.travel.chart.leaps.remove(guid(weak));
            return Ok(last.tries <= SPELL_TRIES);
        }
        // (One that did not take cost nothing.)
        if let Some(paid) = last.paid.as_ref().filter(|_| refused || !player.state.has_cast(&last.by, last.seq, last.spell)) {
            if !player.bridge.has_status(weak, LONG_JUMP.0)? {
                player.combat.ledger.refund(&last.by, paid, last.spell);
                if let Some(last) = player.travel.boosted.iter_mut().find(|b| same(&b.on, weak)) {
                    last.paid = None;
                }
            }
        }
        tries = last.tries;
    }
    if tries >= SPELL_TRIES {
        return Ok(false);
    }
    let Some((member, spell, paid)) = caster(player, weak)? else { return Ok(false) };
    // (Nor by one on another ledge: Lae'zel, over the edge already, was to touch Shadowheart three metres above, and the party stood eight seconds, 2026-12-23.)
    let level_with = |a: Option<Pos>, b: Option<Pos>| a.zip(b).is_some_and(|(a, b)| (a[1] - b[1]).abs() <= LEVEL_WITH);
    let near = player.bridge.distance(&member, weak)?.is_some_and(|d| d <= TOUCH_NEAR) && level_with(player.bridge.position(&member)?, player.bridge.position(weak)?);
    if !same(&member, weak) && !near {
        return Ok(false);
    }
    log_info!(LOG, "{member} casts {spell} on {weak}, who cannot make the jump alone");
    let seq = player.state.cursor;
    player.bridge.use_spell(&member, spell, weak)?;
    player.combat.ledger.charge(&member, &paid, spell);
    player.travel.boosted.retain(|b| !same(&b.on, weak));
    player.travel.boosted.push(Boost { on: weak.to_string(), by: member, spell, paid: Some(paid), at: Instant::now(), tries: tries + 1, seq });
    player.travel.chart.leaps.remove(guid(weak));
    Ok(true)
}

/// Whether the host is to hold before it leaps from `from` to `landing`, a gap one of the others cannot make alone and no walk leads round: those linked to the host jump after
/// it at once, the caster of a jump spell among them, and then nobody is left to help the one who cannot (Gale, who jumps three metres and a half, stood behind a gap of five
/// on the cliff below Wyrm's Crossing until the gate let it through). So the host waits at the edge for those still on their way to it (it leapt three seconds after the
/// ladder, the others at its head yet, and Gale walked 125 m round), and the one who cannot is helped; where nobody can help it, the party takes the way to `to` that all of
/// them can, if there is one.
pub(super) fn helps_over(player: &mut Player, map: &Arc<LevelMap>, who: &str, (from, landing): (Pos, Pos), (target, to): (&str, Pos)) -> Result<bool, BridgeError> {
    let leads = player.story.host.as_deref().is_some_and(|host| same(host, who));
    let alone = player.travel.solo || player.story.current().is_none_or(|o| !o.unseen.is_empty());
    if !leads || alone || player.state.in_combat() || from[1] - landing[1] > 1.0 || joined(&map.grid, from, landing) {
        return Ok(false);
    }
    let Some(weak) = left_short(player, who, from, landing, COMES_FROM)? else {
        player.travel.chart.waiting = None;
        return Ok(false);
    };
    if boost(player, &weak)? {
        return Ok(true);
    }
    let vain = player.travel.boosted.iter().any(|b| same(&b.on, &weak) && b.tries >= SPELL_TRIES);
    if let Some((helper, _, _)) = caster(player, &weak)?.filter(|_| !vain) {
        let key = format!("gap {:.0} {:.0}", landing[0], landing[2]);
        let since = match &player.travel.chart.waiting {
            Some((at, since)) if *at == key && since.elapsed() < COMES_IN * 3 => *since,
            _ => {
                log_info!(LOG, "waiting at the edge of a gap of {:.1} m for {weak}, whom {helper} is to help over it", flat_distance(from, landing));
                let now = Instant::now();
                player.travel.chart.waiting = Some((key, now));
                now
            }
        };
        if since.elapsed() >= COMES_IN {
            return Ok(false);
        }
        for member in [&weak, &helper] {
            if !same(member, who) && player.bridge.distance(member, who)?.is_some_and(|d| d > TOUCH_NEAR / 2.0) {
                super::lead(player, member, from)?;
            }
        }
        return Ok(true);
    }
    let reach = leap(player, &weak)?;
    // (A way planned already within that one's reach that still has this jump in it has it as one that one makes, from its own edge: measured from where the host stood, the gap
    // was a metre wider, and the way was found again twice a second for minutes at the edge of the broken bridge on the road to the tollhouse, 2026-12-17.)
    if player.travel.chart.together.as_ref().is_some_and(|(of, most, at)| of == target && at.elapsed() < TOGETHER_FOR && *most <= reach + 0.01) {
        return Ok(false);
    }
    let off = super::kept_off(player, &map.grid);
    let round = super::way_to(player, who, map, from, to, &off, &[], reach)?;
    let short = player.travel.chart.way.as_ref().map_or(0.0, |way| way.short);
    if round.is_none_or(|way| way.short > short + AS_NEAR) {
        return Ok(false);
    }
    log_info!(LOG, "{weak} jumps {reach:.1} m, and nobody can help it over the gap of {:.1} m: the party goes a way that all of it can", flat_distance(from, landing));
    player.travel.chart.together = Some((target.to_string(), reach, Instant::now()));
    player.travel.chart.way = None;
    Ok(true)
}

/// How far `who` may plan its jumps: as far as it makes them ([`leap`]), but the host of a party that explores or hunts only as far as the weakest of those who follow it,
/// while nobody can cast that one the spell for a longer one: what lies beyond such a gap waits for the next rest, which brings the spell back.
pub(in crate::play::story) fn in_company(player: &mut Player, who: &str) -> Result<f64, BridgeError> {
    let reach = leap(player, who)?;
    let roams = player.story.current().is_some_and(|o| matches!(o.goal, Goal::Explore | Goal::Hunt) && !o.alone && o.unseen.is_empty());
    if !roams || player.state.in_combat() {
        return Ok(reach);
    }
    let Some(weakest) = drop_leap(player, who)?.map(|most| most + FOLLOWER_SPARE).filter(|most| *most < reach) else { return Ok(reach) };
    let helped = match player.travel.chart.helper {
        Some((at, helped)) if at.elapsed() < FOLLOWERS_AGE => helped,
        _ => {
            let helped = caster(player, who)?.is_some();
            player.travel.chart.helper = Some((Instant::now(), helped));
            helped
        }
    };
    Ok(if helped { reach } else { weakest })
}

/// How far the host jumps on its way to `target`: what it may plan ([`in_company`]), or what the weakest of the party can where the way was taken for that one's sake.
pub(super) fn planned(player: &mut Player, who: &str, target: &str) -> Result<f64, BridgeError> {
    let reach = in_company(player, who)?;
    let kept = player.travel.chart.together.as_ref().filter(|(of, _, at)| of == target && at.elapsed() < TOGETHER_FOR).map(|(_, most, _)| *most);
    Ok(kept.map_or(reach, |most| reach.min(most)))
}

/// How wide the gap between `from` and `landing` is to the map that plans the jumps: from the one's cell to the other's. (Measured where the host stood, with a step of slack,
/// Gale's three metres and a half were held to be enough for a gap of four in the sewers; no way planned for him had that jump in it, nobody helped him over, and he walked
/// round by the streets above, a kilometre, while the others stood and waited four minutes: 2026-12-16.)
fn gap_planned(from: Pos, landing: Pos) -> f64 {
    let ((east, north), (to_east, to_north)) = (place_of(from[0], from[2]), place_of(landing[0], landing[2]));
    f64::from(to_east - east).hypot(f64::from(to_north - north)) * CELL
}

/// The member within `within` metres of `who` (other than it and the host, which crosses first), on its side of the gap, that cannot jump from `from` to `landing` without a
/// jump spell, if any: it is helped over before `who`, the caster perhaps, leaves its side.
fn left_short(player: &mut Player, who: &str, from: Pos, landing: Pos, within: f64) -> Result<Option<String>, BridgeError> {
    let gap = gap_planned(from, landing);
    let host = player.story.host.clone().unwrap_or_default();
    for member in party(player)? {
        if same(&member, who) || same(&member, &host) || !player.bridge.distance(&member, who)?.is_some_and(|d| d <= within) {
            continue;
        }
        if player.bridge.hitpoints(&member)? == Some(0) || player.bridge.position(&member)?.is_none_or(|p| super::apart(p, landing) < super::apart(p, from)) {
            continue;
        }
        let reach = leap(player, &member)?;
        if super::climbing::reach_over(player, &member, from, landing)? < gap && reach * LONG_JUMP.1 >= gap {
            return Ok(Some(member));
        }
    }
    Ok(None)
}

/// Whether the game has refused the jump ordered of the host, `who` (known at once: the jump's whole time was waited out for
/// each of a dozen refused from one spot, half a minute on a roof in Rivington).
pub(crate) fn refused(player: &Player, who: &str) -> bool {
    player.travel.chart.jumping.is_some_and(|jump| player.state.outcome(who, jump.seq, airborne) == Some(true) || unheard(player, who, &jump))
}

/// How soon the game takes up a jump it makes: 419 of 423 were within a twentieth of a second.
pub(super) const TAKEN_UP: Duration = Duration::from_millis(600);

/// Whether the game has passed a jump over without a word (the same one ordered again after a refusal, above all: it was waited out for three seconds each time).
fn unheard(player: &Player, who: &str, jump: &Jumping) -> bool {
    player.state.unanswered(who, jump.seq, jump.since, TAKEN_UP)
}

/// How long the game walks a jumper to where it can jump from, at the most (of forty jumps the longest was 1.1 s).
const WALKS_UP: Duration = Duration::from_millis(1400);

/// How far the walker comes to stand from where a jump was ordered for it to have been under way still, in metres.
const STILL_WALKING: f64 = 0.3;

/// Whether a jump of the host's is under way (it stands still while it gathers itself for one).
pub(crate) fn jumping(player: &Player) -> bool {
    player.travel.chart.jumping.is_some_and(|j| j.under_way(jump_time(player)))
}

/// How near the end of a jump from `from` to `landing` a jumper counts as having made it: [`LANDED`], and for a short
/// jump half its length (who still stands where it was to be made from has not made it).
pub(super) fn made(from: Pos, landing: Pos) -> f64 {
    LANDED.min(super::apart(from, landing) / 2.0)
}

/// Whether `who` (at `at`) is still in the middle of the jump ordered. One refused, or not landed in time (too far for
/// the jumper, or something the map does not know is in the way), is kept off: its landing and where it was made from.
pub(super) fn in_flight(player: &mut Player, who: &str, at: Pos, name: &str) -> bool {
    let Some(jump) = player.travel.chart.jumping.as_mut() else { return false };
    if super::apart(at, jump.moved.0) > STILL_WALKING {
        jump.moved = (at, Instant::now());
    }
    let jump = *jump;
    let still_walking = super::apart(at, jump.from) > STILL_WALKING;
    let unheard = !still_walking && unheard(player, who, &jump);
    let word = player.state.outcome(who, jump.seq, airborne);
    let told = word == Some(true);
    let about = word.is_none() && jump.sent_about(at);
    let refused = told || unheard || about;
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
        match (told, unheard) {
            (true, _) => ", refused",
            (_, true) => ", passed over",
            _ if about => ", sent round on foot",
            _ => "",
        }
    );
    // (By the landing, and the jump yet to come: the game walks a jumper to where it can jump from first, for up to a second, and what is ordered meanwhile ends
    // both. Karlach, on her way down the grove's passage, was told the next jump so, was refused it five times over and gave the passage up, 2026-12-24.)
    if word.is_none() && !unheard && jump.since.elapsed() < WALKS_UP && super::apart(at, jump.landing) <= made(jump.from, jump.landing) {
        return true;
    }
    // (Height counted: a jump up a ledge lands barely a step off, on another floor.)
    if !refused && super::apart(at, jump.landing) <= made(jump.from, jump.landing) {
        player.travel.chart.jumping = None;
        player.travel.chart.refusals.clear();
        player.travel.landed = Some(Instant::now());
        player.story.waypoints.jumped(jump.from, jump.landing);
        player.travel.chart.jump_made(jump.from, jump.landing);
        // (Where no walk joins the two sides the others have yet to come over: the host holds at the landing for them.)
        let together = !player.travel.solo && player.story.current().is_some_and(|o| o.unseen.is_empty());
        let parted = player.travel.chart.maps.peek(&player.travel.chart.fixtures.level).is_some_and(|map| !joined(&map.grid, jump.landing, jump.from));
        if parted {
            player.travel.chart.fixtures.back_up(jump.from, jump.landing);
        }
        player.travel.across = (together && parted).then(|| travel::Across { from: jump.from, landing: jump.landing, since: Instant::now(), cleared: false });
        return false;
    }
    if !refused && jump.under_way(jump_time(player)) {
        return true;
    }
    // (Moved elsewhere meanwhile, by the map or a scene, or cut short by the first order of an objective just taken up (the hop to the dock warehouse's hatch): nothing against the spot.)
    let anew = !refused && player.story.current_since().is_some_and(|taken_up| taken_up > jump.since);
    if anew || super::apart(at, jump.landing).min(super::apart(at, jump.from)) > MOVED_ELSEWHERE {
        (player.travel.chart.jumping, player.travel.chart.way) = (None, None);
        return false;
    }
    // (Of a walker at rest not one of 35 was made, ordered again to the same spot; told no, it is ordered to another beside it: made 1 m on.)
    if refused && !about && (still_walking || told) && player.travel.chart.once_more(jump.from, jump.landing, still_walking) {
        log_info!(LOG, "{name}: the game refused the jump to {:?}: ordered again from where {who} stands", jump.landing);
        (player.travel.chart.jumping, player.travel.chart.way) = (None, None);
        return false;
    }
    log_info!(LOG, "{name}: the jump to {:?} did not land: going another way", jump.landing);
    (player.travel.chart.jumping, player.travel.chart.way) = (None, None);
    for spot in [jump.landing, jump.from] {
        let key = format!("jump {:.1} {:.1} {:.1}", spot[0], spot[1], spot[2]);
        *player.travel.chart.missed.entry(key.clone()).or_default() += 1;
        player.travel.chart.shut.insert(key, (spot, Instant::now()));
    }
    // (And no jump about them: the next spot along the wall that was taken for a gap fares no better.)
    player.travel.chart.missed_jump(&[jump.landing, jump.from], told || about);
    if told || about {
        // (Refused time after time, it counts for two: kept over a restart, too. Forgotten at each, the railing by the Basilisk Gate's manhole was jumped at three times over, 2026-12-28.)
        player.travel.chart.missed_jump(&[jump.landing, jump.from], false);
        player.travel.chart.give_up_jump(&super::climbing::along_the_wall(jump.from, jump.landing));
    }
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

/// A way that does not reach its target, cut short of its first drop down: where the way ends well short of the target it only gets nearer to it, and a drop made for that is one
/// nothing leads back up from (the party once jumped 3.6 m down into a walled yard at Waukeen's Rest and stood there, no walk leading on, until a waypoint took it away). Likewise
/// a way that ends far short is cut before a passage to another part of the level: the parts lie side by side on the level's ground, so "nearer" there means nothing (a way 1,364 m
/// long, to end 199 m from the crypt, led down a village well into another cave).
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

/// How many jumps a companion is told from about one place, none of them made, before no jump is made there.
const LED_TRIES: u32 = 3;
/// How many it is told that the game says no to at once, each to another spot, before the same.
const REFUSED_TRIES: u32 = 6;
/// How many where another jump close by came to nothing of late ([`Chart::vain_about`]): a wall the map takes for a gap is one along its whole length.
const REFUSED_AGAIN: u32 = 2;
/// How long after a jump ordered of one led (not the host) the next is ordered from about there, whatever the game's speed.
const LED_SETTLE: Duration = Duration::from_millis(2500);
/// Whether `who` is the host (whose jumps that come to nothing [`in_flight`] keeps off).
fn host_leads_now(player: &Player, who: &str) -> bool {
    player.story.host.as_deref().is_some_and(|h| same(h, who))
}

/// What anyone jumps, in metres, before its strength adds to it (the game's `Projectile_Jump`: a range of 4.5 m and a metre for each point of the jumper's strength modifier above
/// nothing: a modifier below takes nothing off. Taken off, the broken road north of the Blighted Village, 4.5 m, was too wide for Wyll and Gale, of strength 8, and the party stood
/// at its edge; the game had Wyll jump it when told, 2026-12-17).
const JUMP_BASE: f64 = 4.5;
/// How long what a walker was found to jump is taken to hold.
const LEAP_AGE: Duration = Duration::from_secs(5);
/// How much farther than its reach a jump may be measured (the jumper takes off a step from where it was measured).
pub(super) const LEAP_SLACK: f64 = 0.6;

/// The same for one led, which takes off where it stands: as much as it stops short of the lip by.
const LED_SLACK: f64 = 0.15;

/// How far `who` can jump now, as the game lets a player's character jump: [`JUMP_BASE`] and its strength's modifier, half of that under a heavy pack and nothing under a heavier
/// one (see [`crate::play::pack`]), and no farther than the map plans a jump. No jump is planned, nor ordered, that the walker could not make itself: the story's order to jump is
/// carried out whatever the jumper could do, and a jump it could not make sets it down where it was told to land, at once, as nothing a player does.
pub(crate) fn leap(player: &mut Player, who: &str) -> Result<f64, BridgeError> {
    let key = crate::bridge::osi::guid(who).to_string();
    if let Some((at, leap)) = player.travel.chart.leaps.get(&key) {
        if at.elapsed() < LEAP_AGE {
            return Ok(*leap);
        }
    }
    let reach = strides(player, who)?;
    let leap = if player.bridge.has_status(who, ASTRAL_GRAVITY)? { ASTRAL_JUMP } else { reach.clamp(0.0, MAX_JUMP) };
    player.travel.chart.leaps.insert(key, (Instant::now(), leap));
    Ok(leap)
}

/// How far `who` jumps by its strength and its pack, however wide a jump the map plans.
fn strides(player: &Player, who: &str) -> Result<f64, BridgeError> {
    let strength = player.bridge.query("GetAbility", &[json!(who), json!("Strength"), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)).unwrap_or(10);
    let times = if player.bridge.has_status(who, LONG_JUMP.0)? { LONG_JUMP.1 } else { 1.0 };
    Ok((JUMP_BASE + (strength - 10).div_euclid(2).max(0) as f64) * crate::play::pack::jump_share(player, who)? * times)
}

/// How much farther than a follower's reach it is kept from a jump over a drop (followers take off where they stand, not at the edge the leader jumped from).
pub(super) const FOLLOWER_SPARE: f64 = 1.0;
/// How long what the followers can jump is taken to hold.
const FOLLOWERS_AGE: Duration = Duration::from_secs(5);

/// The longest jump over a drop that `who`'s way may take while others follow it: the reach of the weakest of the party linked to it, with a metre to spare. None for one who walks
/// alone (a companion led: each of its jumps is ordered from its edge).
pub(super) fn drop_leap(player: &mut Player, who: &str) -> Result<Option<f64>, BridgeError> {
    if player.story.host.as_deref().is_none_or(|host| !same(host, who)) {
        return Ok(None);
    }
    if let Some((at, most, _)) = player.travel.chart.followers {
        if at.elapsed() < FOLLOWERS_AGE {
            return Ok(most);
        }
    }
    let (mut most, mut count): (Option<f64>, u8) = (None, 0);
    for member in party(player)? {
        if same(&member, who) || player.bridge.hitpoints(&member)? == Some(0) {
            continue;
        }
        let linked = player.bridge.query("InSamePartyGroup", &[json!(member), json!(who), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)) == Some(1);
        // (Those unlinked for a long jump down follow all the same: a gap the weakest cannot jump parts the party for good.)
        if linked || travel::to_follow(player, &member) {
            let reach = (leap(player, &member)? - FOLLOWER_SPARE).max(0.0);
            most = Some(most.map_or(reach, |m| m.min(reach)));
            count = count.saturating_add(1);
        }
    }
    player.travel.chart.followers = Some((Instant::now(), most, count));
    Ok(most)
}

/// How many of the party come after `who` over each of its jumps (see [`drop_leap`]; none after one who is led): each of them is led
/// to the jump's lip and jumps in its turn, which is what a jump costs a party ([`crate::map::route::Avoid::company`]).
pub(super) fn company(player: &mut Player, who: &str) -> Result<u8, BridgeError> {
    Ok(if drop_leap(player, who)?.is_some() { player.travel.chart.followers.map_or(0, |(.., count)| count) } else { 0 })
}

/// The next stretch of a way over a gap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Stretch {
    /// the walk to the edge, or as far towards it as the walker goes
    Walk(Pos),
    /// the jump from where the walker stands, and where it lands
    Jump(Pos),
}

/// The next stretch of `legs` from `from` where the first thing on the way that is no walk is a jump: the jump itself for one
/// who stands at its edge, else the walk there, `reach` metres of it at most.
fn next_stretch(legs: &[Leg], from: Pos, reach: f64) -> Option<Stretch> {
    if let Some(landing) = lip_of_a_jump(legs, from) {
        return Some(Stretch::Jump(landing));
    }
    let walks = legs.iter().take_while(|leg| matches!(leg, Leg::Walk(_))).count();
    if !matches!(legs.get(walks), Some(Leg::Jump(_))) {
        return None;
    }
    let (mut walked, mut last, mut spot) = (0.0, from, None);
    for p in legs[..walks].iter().map(super::end) {
        walked += flat_distance(last, p);
        if walked > reach {
            break;
        }
        (last, spot) = (p, Some(p));
    }
    spot.map(Stretch::Walk)
}

/// How much nearer its end a way over a gap has to lead to be taken in a fight, in metres.
const WORTH_A_LEAP: f64 = 4.0;

/// The next stretch of the map's way over a gap from `who` to `to` (a drop no fall of which hurts among the gaps), `reach` metres of walking at most (none for one no walk to the
/// edge has moved: it jumps from where it stands). None where the way takes no jump next, or leads hardly nearer.
pub(crate) fn over_a_gap(player: &mut Player, who: &str, to: Pos, reach: f64, stuck: bool) -> Result<Option<Stretch>, BridgeError> {
    let Some(map) = super::ready(player, who)? else { return Ok(None) };
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    let (off, jumps) = (super::kept_off(player, &map.grid), leap(player, who)?);
    let Some(way) = super::way_to(player, who, &map, from, to, &off, &[], jumps)? else { return Ok(None) };
    if way.short + WORTH_A_LEAP > super::apart(from, to) {
        return Ok(None);
    }
    let walks = if stuck { way.legs.iter().take_while(|leg| matches!(leg, Leg::Walk(_))).count() } else { 0 };
    Ok(next_stretch(&way.legs[walks..], from, reach))
}

/// Has `who` jump to `landing` from where it stands (see [`jump`]); where it lands, when the jump was ordered.
pub(crate) fn leap_to(player: &mut Player, who: &str, landing: Pos) -> Result<Option<Pos>, BridgeError> {
    let Some(map) = super::ready(player, who)? else { return Ok(None) };
    jump(player, &map.grid, who, landing)
}

/// The spot of `way` (a way that ends by one standing at `from`) to jump to from there: the last of it far enough for a jump, no
/// farther than `reach`, not above the jumper and no more than `deep` below (two leapt 15 m after the forge's platform and lay down, 2026-12-22).
fn off_to(way: &[Pos], from: Pos, reach: f64, deep: f64) -> Option<Pos> {
    way.iter().rev().copied().find(|p| (SHORT_JUMP..=reach).contains(&flat_distance(*p, from)) && (-0.5..=deep).contains(&(from[1] - p[1])))
}

/// Has `who`, called and not moving from where it stands, jump to the way that leads there from `to`, the host's place; whether a
/// jump is ordered, or under way. (Lae'zel came down from a jump after the host's onto a table, a metre up: no walk leads off
/// one, she was called to it every second and a half, and the host went back for her five times over, 2026-12-15.)
pub(crate) fn off_a_perch(player: &mut Player, who: &str, to: Pos) -> Result<bool, BridgeError> {
    let Some(map) = super::ready(player, who)? else { return Ok(false) };
    let Some(from) = player.bridge.position(who)? else { return Ok(false) };
    let (reach, deep) = (leap(player, who)?, if floats(player, who)? { f64::MAX } else { LONG_FALL });
    let off = super::kept_off(player, &map.grid);
    // (Only where its own way leads nowhere: one who has a way to walk is led by it.)
    if super::way_to(player, who, &map, from, to, &off, &[], reach)?.is_some_and(|way| way.short <= super::LED_SHORT) {
        return Ok(false);
    }
    let Some(way) = super::way_to(player, who, &map, to, from, &off, &[], reach)? else { return Ok(false) };
    let spots: Vec<Pos> = way.legs.iter().map(super::end).collect();
    let Some(landing) = off_to(&spots, from, reach, deep) else { return Ok(false) };
    // (Nor where it could walk to that spot: that is no perch, but ground whose way on is shut for now. Before the gap in the grove's passage Shadowheart and
    // Lae'zel hopped backwards over the flat, two metres at a time, away from the host, 2026-12-24.)
    if joined(&map.grid, from, landing) {
        return Ok(false);
    }
    let jumps = jump(player, &map.grid, who, landing)?.is_some();
    if jumps {
        log_info!(LOG, "{who} stands where no walk leads from, [{:.1}, {:.1}, {:.1}]: it jumps off to {landing:?}", from[0], from[1], from[2]);
    }
    Ok(jumps)
}

/// How near where its last jump was ordered from a walker still stands there, in metres: another landing is tried from there. (Told to
/// jump, a walker steps up to the brink first: the forge's ledge was refused twice over with one and the same landing, 2026-12-22.)
const SAME_STAND: f64 = 1.5;

/// Whether a long jump was made a moment ago (the next waits: two in the air may knock one off).
pub(in crate::play::story) fn in_the_air(player: &Player) -> bool {
    player.travel.falling.is_some_and(|t| t.elapsed() < FALL_PACE.div_f64(player.speed.max(1.0)))
}

/// Makes `who` jump to `landing` (the jump every character has: a player's click on the far side of a gap), where it can jump that far now ([`leap`]); where it lands, when a jump
/// was ordered (or one is under way). A long way down (one nobody is hurt by) is jumped alone, the party unlinked first (the linked follow the leader's jump), to a spot with room;
/// a jump the walker did not make (the game refuses one onto a spot something stands on) is tried onto another spot.
pub(super) fn jump(player: &mut Player, grid: &Grid, who: &str, landing: Pos) -> Result<Option<Pos>, BridgeError> {
    // (One of the few known by hand to be wider than the router's own go is as long as the jumper's strength makes it.)
    let wide = super::ladders::far_leap(&player.travel.chart.fixtures.level, landing);
    let own = if wide { strides(player, who)? } else { 0.0 };
    // (Nor for less than where they are allows: in the Astral Prism, whose gravity makes three of one, the party stood by its first gap for a minute, 2026-12-29.)
    let (reach, from) = (leap(player, who)?.max(own), player.bridge.position(who)?);
    // (Nor a jump through a closed door: it is no gap to jump.)
    if let Some(door) = from.map(|from| closed_door(player, from, landing)).transpose()?.flatten() {
        log_info!(LOG, "no jump for {who}: the closed door {door} stands in the way");
        return Ok(None);
    }
    let Some(from) = from else { return Ok(None) };
    let key = guid(who).to_string();
    let mut missed = Vec::new();
    let tries = player.travel.chart.ordered.get(&key).map_or(0, |last| last.vain(from));
    // (The game says no within a twentieth of a second: another spot is told at once, and that one to nobody for a while. Waited out, each refusal cost three
    // seconds, and the next to jump was told the same spot: "jumping is very wonky", the user, 2026-12-24.)
    let refused = player.travel.chart.ordered.get(&key).filter(|_| tries > 0).and_then(|last| Some((last.spots.last().copied()?, player.state.outcome(who, last.seq, airborne)?)));
    let refused = refused.filter(|(_, no)| *no).map(|(spot, _)| player.travel.chart.no_landing(spot)).is_some();
    // (The host's jumps that come to nothing are kept off by `in_flight`; one led was told the same jump down from the Elfsong's
    // lower roof thirty times over, refused each time, and the party stood waiting for it, 2026-12-16.)
    let most = if !refused {
        LED_TRIES
    } else if player.travel.chart.vain_about(from) {
        REFUSED_AGAIN
    } else {
        REFUSED_TRIES
    };
    if tries >= most && !host_leads_now(player, who) {
        let said = player.travel.chart.ordered.get(&key).and_then(|last| player.state.outcome(who, last.seq, airborne));
        let said = said.map_or("the game said nothing of the last", |refused| if refused { "the game refused the last" } else { "the last was made, and did not land" });
        log_info!(LOG, "{who} was told to jump to {landing:?} and about it {tries} times and did not ({said}): no jump is made there again this run");
        player.travel.chart.ordered.remove(&key);
        player.travel.chart.give_up_jump(&[landing, from]);
        player.travel.chart.way = None;
        travel::comes_no_more(player, who);
        return Ok(None);
    }
    // (One led is told a jump again only once the last has had its time: told three times in a second as she walked up to the lip,
    // Shadowheart was held to jump in vain, and the others walked 200 m round while the party waited a minute and more, 2026-12-18.)
    if let Some(last) = player.travel.chart.ordered.get(&key).filter(|o| !refused && !host_leads_now(player, who) && o.vain(from) > 0 && o.at.elapsed() < LED_SETTLE) {
        return Ok(last.spots.last().copied());
    }
    if let Some(last) = player.travel.chart.ordered.get(&key).filter(|o| !o.landed(from) && flat_distance(o.from, from) < SAME_STAND && (o.from[1] - from[1]).abs() < SAME_STAND) {
        // (One the game has said no to is settled.)
        if last.at.elapsed() < JUMP_SETTLE.div_f64(player.speed.max(1.0)) && player.state.outcome(who, last.seq, airborne) != Some(true) {
            return Ok(last.spots.last().copied());
        }
        if last.at.elapsed() < MISSED_AGE {
            missed = last.spots.clone();
        }
    }
    // (A jump down reaches farther: asked only of one whom the fall does not hurt, or where the way down is known by hand.)
    let level = player.travel.chart.fixtures.level.clone();
    let dropped = DROPS.iter().any(|d| d.0 == level && flat_distance(d.2, landing) < LANDED);
    let down = from[1] - landing[1] > 1.0 && (dropped || floats(player, who)?);
    let reach = if down { falls::reach_down(reach, from[1] - landing[1]) } else { reach };
    // (Over deep water and wide gaps too: one at a time, the others unlinked, which jump from wherever they stand.)
    let charted = dropped || CROSSINGS.iter().any(|c| c.0 == level && [c.1, c.2].iter().any(|end| flat_distance(*end, landing) < LANDED) && flat_distance(from, landing) > SHORT_JUMP * 2.0);
    // (And over a chasm no list has: the game itself is asked what lies under the jump.)
    let chasm = !charted && super::climbing::over_a_chasm(player, who, from, landing)?;
    let over_water = charted || chasm;
    if over_water && in_the_air(player) {
        return Ok(None);
    }
    let host_leads = player.story.host.as_deref().is_some_and(|h| same(h, who));
    // (The host's jumps are measured from the cell it takes off from, a step back or so; one led takes off where it stands, and the
    // game refuses it a jump farther than it jumps: next to no slack for it.)
    let slack = if host_leads { LEAP_SLACK } else { LED_SLACK };
    // (And at any other gap, the jump down one is not hurt by aside: that reaches farther.)
    let helped = !host_leads && (over_water && !dropped || !down);
    if helped {
        if let Some(weak) = left_short(player, who, from, landing, TOUCH_NEAR)? {
            if boost(player, &weak)? {
                return Ok(None);
            }
        }
    }
    let long = (down && from[1] - landing[1] > LONG_FALL) || over_water;
    let mut spot = landing;
    missed.extend(player.travel.chart.no_landings(landing));
    // (The others come after the host, who stands about the landing: the game refuses a jump onto somebody.)
    let mut taken = missed.clone();
    if long || !missed.is_empty() || !host_leads {
        for member in party(player)? {
            if !same(&member, who) {
                taken.extend(player.bridge.position(&member)?);
            }
        }
        if refused {
            taken.extend(travel::others_about(player, who, reach + LANDED)?);
            if !host_leads {
                travel::clear_the_landing(player, who, landing)?;
            }
        }
        // (Nor where another is in flight to: told to the one spot a second apart, Karlach landed on Shadowheart, and six such landings
        // took 136 hit points off the party on its way down to the necromancer's fight, 2026-12-20.)
        taken.extend(player.travel.chart.ordered.iter().filter(|(other, o)| **other != key && o.at.elapsed() < IN_FLIGHT).filter_map(|(_, o)| o.spots.last().copied()));
        // (A long way down lands hard on whoever stands by: a wider berth.)
        let room = if long && !over_water { falls::CROWDED } else { TAKEN };
        // (Over deep water as near the take-off as it can be: the farther, the likelier it falls short.)
        spot = if over_water {
            falls::free_near(grid, landing, &taken, from, (SHORT_JUMP, reach), TAKEN)
        } else {
            let clear = |p: &Pos| taken.iter().all(|t| (t[1] - p[1]).abs() > 2.0 || flat_distance(*t, *p) > room);
            // (Nor too near for a jump: pushed on to one the game makes, it was the host's own spot, and Karlach was told to jump there three times, 2026-12-23.)
            let fits = |s: &Pos| (SHORT_JUMP..=reach + slack).contains(&flat_distance(from, *s)) && clear(s);
            Some(falls::landing(grid, landing, &taken)).filter(fits).unwrap_or_else(|| falls::free_near(grid, landing, &taken, from, (SHORT_JUMP, reach), room))
        };
        if !missed.is_empty() {
            log_info!(LOG, "{who} did not jump to {landing:?}: to {spot:?} instead");
        }
    }
    if flat_distance(from, spot) < SHORT_JUMP {
        spot = super::climbing::farther(grid, from, spot);
    }
    // (Over a chasm, only onto ground the game has: a cell of the map's at the brink that the game has none under is the chasm. The spots
    // about the landing are asked too: with the host on the one spot asked, Astarion was led 1 km round the cove's rift, 2026-12-18.)
    let asker = if chasm && player.bridge.left_behind(who)? { crate::play::story::NULL_GUID } else { who };
    if chasm && player.bridge.valid_position(spot, ON_GROUND, asker)?.is_none() {
        // (None that is taken: with three over already the eight nearest were all under their feet, and the last was called for ten seconds and gone back for, twice, 2026-12-27.)
        let free = |p: &Pos| taken.iter().all(|t| flat_distance(*t, *p) > TAKEN);
        let about: Vec<Pos> = falls::around(grid, landing, from, reach + LEAP_SLACK).into_iter().filter(free).take(GROUND_ASKED).collect();
        let Some(on) = super::climbing::first_on_ground(player, asker, &about, ON_GROUND)?.filter(|on| flat_distance(from, *on) <= reach + LEAP_SLACK) else {
            log_info!(LOG, "no jump for {who} to {spot:?}: over a chasm, and the game has no ground there or about it to land on");
            // (Mostly as those over already stand on it: Gale was told so for eight seconds before they walked on, 2026-12-27.)
            if !host_leads {
                travel::clear_the_landing(player, who, landing)?;
            }
            return Ok(None);
        };
        spot = on;
    }
    let wings = flat_distance(from, spot) > reach + slack && super::climbing::flies(player, who, from, spot)?;
    if flat_distance(from, spot) > reach + slack && !wings {
        if helped && reach * LONG_JUMP.1 + LEAP_SLACK >= flat_distance(from, spot) && boost(player, who)? {
            return Ok(None);
        }
        // (Left to wait only where the gap is wider than it jumps from the host's own take-off: Astarion was left by a 4.4 m gap, 2026-12-18.)
        let too_wide = player.travel.across.as_ref().is_none_or(|gap| flat_distance(gap.from, gap.landing) > reach + LEAP_SLACK);
        if over_water && !host_leads && too_wide {
            log_info!(LOG, "{who} cannot make the jump over the water the host made: it waits where it stands for a while");
            travel::leave_behind(player, who);
        }
        if !host_leads {
            travel::clear_the_landing(player, who, landing)?;
        }
        log_info!(LOG, "{who} cannot jump to {spot:?} now (it jumps {reach:.1} m): no jump is ordered");
        // (Planned again and again, and never made: the ways go without it for a while, as without one that did not land.)
        if host_leads && !player.travel.chart.once_more(from, spot, false) {
            player.travel.chart.missed_jump(&[from, spot], false);
            player.travel.chart.way = None;
        }
        return Ok(None);
    }
    let others = falls::around(grid, landing, from, reach + slack).into_iter().filter(|p| missed.iter().all(|m| flat_distance(*m, *p) > TAKEN)).collect();
    let mut safe = travel::harm::lava::landing(player, who, spot, others)?;
    // (All about it hurts but the landing itself, which another's jump had missed: that one again. And one told so again and again is given up as one whose jumps come to nothing: Gale and
    // Astarion were told the one spot beside a pool of acid each second for ninety of them, and never jumped, 2026-12-29.)
    if safe.is_none() && flat_distance(from, landing) <= reach + slack && flat_distance(spot, landing) > 0.1 && !taken.iter().skip(missed.len()).any(|t| flat_distance(*t, landing) <= TAKEN) {
        safe = travel::harm::lava::landing(player, who, landing, Vec::new())?;
    }
    let Some(spot) = safe else {
        if !host_leads {
            let seq = player.state.cursor;
            player.travel.chart.ordered.insert(key, Ordered { from, spots: missed, at: Instant::now(), tries: tries + 1, seq });
        }
        return Ok(None);
    };
    if long {
        // (One led is unlinked by itself: those over already stay chained to the host.)
        match player.story.host.clone() {
            // (The jump before it told of no more: by it all of them stand landed, and were linked for this one.)
            Some(host) if host_leads => {
                player.travel.chart.jumping = None;
                travel::scatter(player, &host)?;
            }
            _ => drop(player.bridge.call("DetachFromPartyGroup", &[json!(who)])?),
        }
        player.travel.falling = Some(Instant::now());
    }
    // (Of one led what it was told before is dropped: its walks to the lip, ordered over and over, stood in its queue before the jump.)
    let ordered = super::climbing::cross_to(player, who, spot, refused || wings)?;
    // (Noted for the ones led, whose jumps came to nothing again and again, the game saying nothing.)
    if !host_leads {
        log_debug!(LOG, "{who}: a jump ordered from {from:?} to {spot:?} ({:.1} m; it jumps {reach:.1} m; try {}; {} jumps in the list)", flat_distance(from, spot), tries + 1, missed.len());
    }
    if ordered {
        missed.push(spot);
        let seq = player.state.cursor;
        player.travel.chart.ordered.insert(key, Ordered { from, spots: missed, at: Instant::now(), tries: tries + 1, seq });
    }
    Ok(ordered.then_some(spot))
}

/// How near a spot the game has ground for one to land on it, in metres.
const ON_GROUND: f64 = 0.3;
/// How many spots about a landing over a chasm the game is asked for ground at.
const GROUND_ASKED: usize = 120;

/// Spots of jumps, by the level each lies on.
pub(crate) type Spots = std::collections::BTreeMap<String, Vec<Pos>>;

impl Chart {
    /// Notes that a jump between `spots` (where it was made from, where it was to land) did not land: no jump starts or lands about them for a while (for long where one did not
    /// land there before). A jump is one miss, however near its two ends are to one another.
    pub(crate) fn missed_jump(&mut self, spots: &[Pos], refused: bool) {
        let mut hit: Vec<usize> = Vec::new();
        for spot in spots {
            let at = match self.missed_jumps.iter().position(|(at, _, _, on)| *on == self.fixtures.level && flat_distance(*at, *spot) <= SAME_MISS) {
                Some(i) => i,
                None => {
                    self.missed_jumps.push((*spot, Instant::now(), 0, self.fixtures.level.clone()));
                    self.missed_jumps.len() - 1
                }
            };
            if !hit.contains(&at) {
                hit.push(at);
            }
        }
        for i in hit {
            self.missed_jumps[i].1 = Instant::now();
            // (A jump the game refused at once counts as the last of them: the second time. Refused once, it may have been one of the
            // others in the way, on the landing or in the air: the one way out of the Foundry was shut so for half a day, 2026-12-17.)
            self.missed_jumps[i].2 = if refused && self.missed_jumps[i].2 > 0 { NO_JUMP_AGE.len() } else { self.missed_jumps[i].2 + 1 };
        }
    }

    /// The jump the host made last, when it was ordered under two minutes ago: where it was made from and where it was to land (a fall that
    /// comes of the party's crossing is laid to it when no crossing is noted).
    pub(crate) fn last_jump(&self) -> Option<[Pos; 2]> {
        self.jumping.filter(|j| j.since.elapsed() < Duration::from_secs(120)).map(|j| [j.from, j.landing])
    }

    /// Notes that a jump between `spots` cost one of the party its life: none is made about them again, as about one the game refuses.
    pub(crate) fn deadly_jump(&mut self, spots: &[Pos]) {
        self.missed_jump(spots, false);
        self.missed_jump(spots, true);
        self.way = None;
    }

    /// The spots about which jumps did not land more than once, and those about which the game refused one (kept across runs: a wall mistaken for a gap stays one).
    pub(crate) fn failing_jumps(&self) -> (Spots, Spots) {
        let spots = |pred: &dyn Fn(usize) -> bool| {
            let mut of = Spots::new();
            for (spot, _, _, on) in self.missed_jumps.iter().filter(|(_, _, times, _)| pred(*times)) {
                of.entry(on.clone()).or_default().push(*spot);
            }
            of
        };
        (spots(&|times| times == 2), spots(&|times| times >= NO_JUMP_AGE.len()))
    }

    /// Takes up the spots kept of jumps that failed (as if they had just failed again), and of those refused.
    pub(crate) fn restore_jumps(&mut self, failed: &Spots, refused: &Spots) {
        // (Afresh, each once: taken up beside those known already, they were twice as many after every side branch, half a million, 2026-12-22.)
        let mut known = std::collections::HashSet::new();
        let of = |spots: &Spots, times: usize| spots.iter().flat_map(|(on, spots)| spots.iter().map(move |spot| (*spot, times, on.clone()))).collect::<Vec<_>>();
        let all = [of(failed, 2), of(refused, NO_JUMP_AGE.len())].concat();
        self.missed_jumps = all.into_iter().filter(|(spot, _, on)| known.insert((spot.map(f64::to_bits), on.clone()))).map(|(spot, times, on)| (spot, Instant::now(), times, on)).collect();
    }
}

/// The landing of the jump right after the walk at the head of `legs`, when every step of that walk lies within a take-off of `from`: one standing there makes the jump, it does not walk.
pub(super) fn lip_of_a_jump(legs: &[Leg], from: Pos) -> Option<Pos> {
    let walks = legs.iter().take_while(|leg| matches!(leg, Leg::Walk(_))).count();
    let Some(Leg::Jump(landing)) = legs.get(walks) else { return None };
    legs[..walks].iter().all(|leg| flat_distance(super::end(leg), from) <= super::TAKE_OFF).then_some(*landing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_on_a_table_jumps_to_the_way_that_ends_by_it() {
        let way = [[6.0, 38.0, 0.0], [3.0, 38.0, 0.0], [2.0, 38.0, 0.0], [1.0, 38.0, 0.0]];
        assert_eq!(off_to(&way, [0.0, 39.0, 0.0], 4.5, LONG_FALL), Some([2.0, 38.0, 0.0]), "the nearest that is a jump");
        assert_eq!(off_to(&way[..1], [0.0, 39.0, 0.0], 4.5, LONG_FALL), None, "too far");
        assert_eq!([36.0, 54.0].map(|y| off_to(&way, [0.0, y, 0.0], 4.5, LONG_FALL)), [None, None], "neither up nor a long way down");
    }

    #[test]
    fn a_gap_is_as_wide_as_the_map_plans_it() {
        let landing = [-17.75, 22.17, 806.25];
        assert_eq!(gap_planned([-21.75, 22.14, 806.25], landing), 4.0);
        assert_eq!(gap_planned([-21.55, 22.14, 806.4], landing), 4.0, "wherever in its cell the jumper stands");
    }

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
    fn one_cut_off_from_a_fight_walks_to_the_edge_and_jumps() {
        let (from, edge, below) = ([-104.0, -15.8, -1154.0], [-108.0, -15.8, -1154.0], [-120.0, -24.0, -1163.5]);
        let legs = [Leg::Walk([-106.0, -15.8, -1154.0]), Leg::Walk(edge), Leg::Jump(below), Leg::Walk([-130.0, -24.0, -1163.5])];
        assert_eq!(next_stretch(&legs, from, 9.0), Some(Stretch::Walk(edge)), "to the edge within the turn's metres");
        assert_eq!(next_stretch(&legs, from, 3.0), Some(Stretch::Walk([-106.0, -15.8, -1154.0])), "as far as they go");
        assert_eq!(next_stretch(&legs, from, 1.0), None, "no metres left for a step");
        assert_eq!(next_stretch(&legs[1..], edge, 0.0), Some(Stretch::Jump(below)), "at the edge: the jump");
        assert_eq!(next_stretch(&legs[3..], below, 9.0), None, "a plain walk is no way over a gap");
        assert_eq!(next_stretch(&[Leg::Walk(edge), Leg::Use("ladder".into(), below)], from, 9.0), None, "nor is a ladder");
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
        let spot = super::super::climbing::farther(&grid, [0.25, 1.2, 0.25], [0.75, 2.0, 0.25]);
        assert_eq!(spot, [1.75, 2.0, 0.25]);
        let short = Grid::of(vec![(0, 0, 2.0), (1, 0, 2.0)]);
        assert_eq!(super::super::climbing::farther(&short, [0.25, 1.2, 0.25], [0.75, 2.0, 0.25]), [0.75, 2.0, 0.25], "nowhere farther to go");
    }

    #[test]
    fn a_short_jump_is_not_made_where_it_was_to_be_made_from() {
        let (from, landing) = ([0.0, 43.0, 0.0], [1.6, 42.7, 0.0]);
        assert!(super::super::apart(from, landing) > made(from, landing));
        assert!((made([0.0, 0.0, 0.0], [6.0, 0.0, 0.0]) - LANDED).abs() < 1e-9);
    }
}
