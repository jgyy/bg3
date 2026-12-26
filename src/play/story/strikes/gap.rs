//! Gaps nobody walks round: over them by a stepping stone and a step through the mists, to the waypoint beyond.

use std::time::{Duration, Instant};

use serde_json::json;

use super::{send, GATHERS};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::budget;
use crate::play::story::walkthrough::{Gap, Objective};
use crate::play::story::{chart, party, travel, waypoint, LOG};
use crate::play::{Player, Step};

/// The spells that take one through the mists to a spot in sight.
const THROUGH_MISTS: [&str; 2] = ["Target_MistyStep_Githyanki", "Target_MistyStep"];
/// How near the spot a gap is crossed from the host, and the one who crosses, stand first, in metres.
const BRINK: (f64, f64) = (3.0, 4.0);
/// How near the spot beyond the gap one has crossed it, in metres.
const CROSSED: f64 = 4.0;
/// How long a step through the mists is given, and how many are made.
const MISTS: (Duration, i64) = (Duration::from_secs(6), 4);

/// How far above or below the far side one is not on it, in metres.
const ROOFS_APART: f64 = 2.5;
/// How near the edge it is jumped from one who goes over to a stepping stone stands, and how near the stone they are on it, in metres.
const STONE: (f64, f64) = (0.8, 2.0);
/// How long a jump onto a stepping stone is given, and how long the whole of it, before the gap is given up.
const HOPS: (Duration, Duration) = (Duration::from_secs(4), Duration::from_secs(45));

/// Has `member` jump from the edge of a gap onto the stone in it and stand where the step from there is tried for the time numbered `times`
/// (`stone`: the edge, where they land, and the spots on it; only onto ground that hurts nobody: Grymforge's gap is a stream of lava): the
/// step, or None once they stand there.
fn onto_the_stone(player: &mut Player, o: &Objective, member: &str, stone: (Pos, Pos, &[Pos]), times: usize) -> Result<Option<Step>, BridgeError> {
    let (edge, landing, stands) = stone;
    let stand = stands[times % stands.len()];
    let Some(at) = player.bridge.position(member)? else { return Ok(Some(Step::Waited(format!("{}: {member} is nowhere", o.name)))) };
    if flat_distance(at, stand) <= STONE.0 {
        player.story.gathers_since = None;
        return Ok(None);
    }
    if player.story.gathers_since.get_or_insert_with(Instant::now).elapsed() > HOPS.1 {
        log_info!(LOG, "{}: {member} does not get onto the stone in the gap: given up", o.name);
        player.story.gathers_since = None;
        travel::came_back(player);
        player.story.give_up(o.name);
        return Ok(Some(Step::Acted(format!("gave up on {}", o.name))));
    }
    if player.story.used_at.is_some_and(|t| t.elapsed() < HOPS.0.div_f64(player.speed.max(1.0))) {
        return Ok(Some(Step::Waited(format!("{}: {member} goes over to the stone in the gap", o.name))));
    }
    player.story.used_at = Some(Instant::now());
    if stands.iter().chain([&landing]).any(|spot| flat_distance(at, *spot) <= STONE.1) {
        player.bridge.move_to(member, stand, "Walk", "bg3bot_gap")?;
        return Ok(Some(Step::Acted(format!("{}: {member} takes its stand on the stone in the gap", o.name))));
    }
    let reach = chart::leap(player, member)?;
    if flat_distance(at, edge) > STONE.0 && flat_distance(at, landing) + 0.3 > reach {
        player.bridge.move_to(member, edge, "Run", "bg3bot_gap")?;
        return Ok(Some(Step::Acted(format!("{}: {member} walks to the edge of the gap", o.name))));
    }
    let Some(spot) = travel::harm::lava::landing(player, member, landing, Vec::new())? else {
        return Ok(Some(Step::Waited(format!("{}: the stone in the gap is not to be landed on", o.name))));
    };
    log_info!(LOG, "{}: {member} jumps onto the stone in the gap, {:.1} m (it jumps {reach:.1} m)", o.name, flat_distance(at, spot));
    // (Unlinked from the others and not called back: linked, Lae'zel followed the leader back over the lava before she had the far side in sight.)
    travel::sent_over(player, member)?;
    player.bridge.jump_to(member, spot, true)?;
    Ok(Some(Step::Acted(format!("{}: a jump onto the stone in the gap", o.name))))
}

/// Has whoever of the party can step through the mists do so over a gap nobody walks round, to the waypoint beyond it: found by one, it
/// is there for all to travel to by the map. (The Ancient Forge of Grymforge, else come to by two platforms and their four levers.)
pub(crate) fn vanish(player: &mut Player, who: &str, o: &Objective, gap: &Gap) -> Result<Step, BridgeError> {
    let members = party(player)?;
    // (Where the step itself is made from: off the stone in the gap, if it has one.)
    let footing = gap.stone.map_or(gap.from, |(_, landing, _)| landing);
    for member in &members {
        if player.bridge.distance(member, gap.shrine)?.is_some_and(|d| d < CROSSED) {
            log_info!(LOG, "{}: {member} is across and by the shrine: {} is found", o.name, gap.waypoint);
            let at = player.bridge.position(member)?.unwrap_or(gap.spots[0]);
            player.story.waypoints.places.insert(gap.waypoint.to_string(), at);
            if same(member, who) {
                // (The host itself: the others are not linked to it over what hurts them, but set down by it, all of them, by the map.)
                travel::sent_over(player, member)?;
                waypoint::travel(player, gap.waypoint);
            } else {
                travel::came_back(player);
            }
            return Ok(Step::Acted(format!("{}: across", o.name)));
        }
        let at = player.bridge.position(member)?;
        if at.is_some_and(|at| gap.spots.iter().any(|spot| flat_distance(at, *spot) < flat_distance(at, footing) && (at[1] - spot[1]).abs() < ROOFS_APART)) {
            if let Some(shrine) = player.bridge.position(gap.shrine)? {
                send(player, std::slice::from_ref(member), shrine, CROSSED - 1.0)?;
            }
            return Ok(Step::Acted(format!("{}: {member} walks on to the shrine", o.name)));
        }
    }
    if player.story.used_at.is_some_and(|t| t.elapsed() < MISTS.0) && player.story.uses.0 == o.name {
        return Ok(Step::Waited(format!("{}: a step through the mists is under way", o.name)));
    }
    // (A step the game never took up, the far side out of sight or out of reach, is not spent: tried again from another spot, no night slept for it.)
    if let Some((by, spell, paid, order, seq)) = player.story.mists.take() {
        let told = player.state.casts.get(crate::bridge::osi::guid(&by)).is_some_and(|casts| casts.iter().any(|c| c.seq > seq && c.spell == order && !c.refused));
        log_info!(LOG, "{}: {by} is not across: the step was {}", o.name, if told { "made, and led elsewhere" } else { "never made" });
        if !told {
            player.combat.ledger.refund(&by, &paid, spell);
        }
    }
    let Some(here) = player.bridge.position(who)? else { return Ok(Step::Waited("the host is nowhere".into())) };
    // (The one who goes over may be the host, on the stone already: Lae'zel, the host, was walked back off it after each of its jumps till the gap was given up, 2026-12-27.)
    let on_the_stone = gap.stone.is_some_and(|(_, landing, stands)| stands.iter().chain([&landing]).any(|spot| flat_distance(here, *spot) <= STONE.1));
    if flat_distance(here, gap.from) > BRINK.0 && !on_the_stone {
        travel::walking(player, who)?;
        if chart::hop(player, who, here, gap.from, gap.shrine, o.name)? != Some(true) && flat_distance(here, gap.from) < travel::HOP {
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
    if able.is_none() && i64::from(times) < MISTS.1 {
        // (Lae'zel's one step a day was spent in the fight before, and the gap given up for it, 2026-12-22.)
        let mut knows = false;
        for member in &members {
            for spell in THROUGH_MISTS {
                knows = knows || player.bridge.has_spell(member, spell)?;
            }
        }
        let called = player.story.upkeep.resting_called(o.name);
        if knows && player.story.upkeep.rest_for(o.name) {
            if !called {
                log_info!(LOG, "{}: the step through the mists is spent for today: a long rest, then on with it", o.name);
            }
            return Ok(Step::Waited(format!("{}: a night's rest first", o.name)));
        }
    }
    let Some((member, spell, paid)) = able.filter(|_| i64::from(times) < MISTS.1) else {
        log_info!(LOG, "{}: nobody of the party steps through the mists there ({times} tries): given up", o.name);
        travel::came_back(player);
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    };
    if let Some(stone) = gap.stone {
        if let Some(step) = onto_the_stone(player, o, &member, stone, usize::try_from(times).unwrap_or(0))? {
            return Ok(step);
        }
    } else if send(player, std::slice::from_ref(&member), gap.from, BRINK.1)? > 0 && !player.story.gathers_since.get_or_insert_with(Instant::now).elapsed().gt(&GATHERS) {
        return Ok(Step::Waited(format!("{}: {member} comes up to the gap", o.name)));
    }
    player.story.gathers_since = None;
    let order = player.combat.costs.ordered(spell, paid.slot);
    let spot = gap.spots[usize::try_from(times).unwrap_or(0) % gap.spots.len()];
    let (at, sees) = (player.bridge.position(&member)?.unwrap_or(spot), player.bridge.sees(&member, gap.shrine)?);
    log_info!(LOG, "{}: {member} casts {order} over the gap from {at:.1?} to {spot:.1?} (try {}; the shrine beyond in sight: {sees})", o.name, times + 1);
    player.combat.ledger.charge(&member, &paid, spell);
    player.story.mists = Some((member.clone(), spell, paid, order.clone(), player.state.cursor));
    // (Cast from where they stand, the last argument: let walk to where the game would rather have it cast from, Lae'zel went back through the lava.)
    player.bridge.call("UseSpellAtPosition", &[json!(member), json!(order), json!(spot[0]), json!(spot[1]), json!(spot[2]), json!(1)])?;
    player.story.uses = (o.name, times + 1);
    player.story.used_at = Some(Instant::now());
    Ok(Step::Acted(format!("{}: through the mists", o.name)))
}
