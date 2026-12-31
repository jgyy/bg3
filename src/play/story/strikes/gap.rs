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

/// How far below the near side the far one lies for whoever leaps after to be hurt by it, in metres.
const LEAPT_AFTER: f64 = 3.5;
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

/// Has `member`, who is over the gap, pick up what it was crossed for. The others stay on the near side: what lies about it is no ground for them.
fn picked_up(player: &mut Player, member: &str, o: &Objective, gap: &Gap) -> Result<Step, BridgeError> {
    if player.story.used_at.is_some_and(|t| t.elapsed() < HOPS.0.div_f64(player.speed.max(1.0))) && player.story.uses.0 == o.name && player.story.mists.is_none() {
        return Ok(Step::Waited(format!("{}: {member} is picking it up", o.name)));
    }
    log_info!(LOG, "{}: {member} is across, and picks up {}", o.name, gap.shrine);
    player.story.mists = None;
    player.story.used_at = Some(Instant::now());
    travel::sent_over(player, member)?;
    player.bridge.call("Pickup", &[json!(member), json!(gap.shrine), json!("bg3bot_take"), json!(1)])?;
    Ok(Step::Acted(format!("{}: picked up beyond the gap", o.name)))
}

/// The step that takes the party over the lava of the cave west of the Adamantine Forge to the bank the chest with the monk's amulet stands on.
pub(crate) const OVER_LAVA: &str = "jump the lava of the monk's cave to the bank of its chest";
/// Where the first of its jumps is made from.
pub(crate) const LAVA_EDGE: Pos = [-590.25, -4.4, 217.75];
/// Its two jumps: from where, where to (one spot after the other as the game lets one not), and where those wait who are not next. (From the level's map and what the game calls dangerous
/// of it, 2026-12-31: 5 m and 4.5 m, which all jump. The map's own way landed on one spot with lava on both sides of it, which nobody was let jump to, and the elemental of the lava had the
/// party thirty metres apart, 2026-12-30.)
const LAVA_HOPS: [(Pos, [Pos; 3], Pos); 2] = [
    (LAVA_EDGE, [[-595.25, -8.4, 217.75], [-595.25, -8.5, 217.25], [-594.75, -8.4, 217.25]], [-586.75, -3.6, 218.25]),
    ([-607.25, -6.4, 217.25], [[-611.25, -9.0, 219.25], [-611.25, -9.0, 219.75], [-611.75, -9.0, 219.25]], [-602.25, -7.4, 216.75]),
];
/// Where on the last bank they gather, and how near it each is there, in metres.
const LAST_BANK: (Pos, f64) = ([-616.25, -8.6, 222.25], 4.0);
/// How far east of a jump's landing one has yet to make it, how near where those wait who are not next, and how much farther than its reach a jump is measured, in metres.
const HOPPED: (f64, f64, f64) = (1.5, 3.0, 0.6);
/// How long the party is given to get over (a night in the camp on the way included).
const HOPPING: Duration = Duration::from_secs(200);

/// Which of [`LAVA_HOPS`] is the next for one who stands at `at`; None once over the last.
fn next_hop(at: Pos) -> Option<usize> {
    LAVA_HOPS.iter().position(|(_, lands, _)| at[0] > lands[0][0] + HOPPED.0)
}

/// Has the party jump the lava to the chest's bank, one after the other: at each jump the one nearest to it goes up to its edge and over, the others waiting well off the lava.
pub(crate) fn over_the_lava(player: &mut Player, o: &Objective) -> Result<Step, BridgeError> {
    if player.story.gear.forge.hops.0.get_or_insert_with(Instant::now).elapsed() > HOPPING {
        log_info!(LOG, "{}: not all of the party got over: given up", o.name);
        player.story.gear.forge.hops = Default::default();
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    }
    let mut stand = Vec::new();
    for member in party(player)? {
        if let Some(at) = player.bridge.position(&member)? {
            stand.push((member, at));
        }
    }
    let nearest = |hop: usize| {
        let off = |at: Pos| flat_distance(at, LAVA_HOPS[hop].0);
        stand.iter().filter(|(_, at)| next_hop(*at) == Some(hop)).min_by(|a, b| off(a.1).total_cmp(&off(b.1))).map(|(member, _)| member.clone())
    };
    let first = [nearest(0), nearest(1)];
    let paced = HOPS.0.div_f64(player.speed.max(1.0));
    let mut told = None;
    for (member, at) in &stand {
        let (last, jumps) = player.story.gear.forge.hops.1.get(member).copied().map_or((None, 0), |(last, jumps)| (Some(last), jumps));
        if last.is_some_and(|t| t.elapsed() < paced) || chart::mid_jump(player, member) {
            continue;
        }
        let mut jumped = 0;
        let (to, near) = match next_hop(*at) {
            None => LAST_BANK,
            Some(hop) if first[hop].as_ref() != Some(member) => (LAVA_HOPS[hop].2, HOPPED.1),
            Some(hop) => {
                let (edge, lands, _) = LAVA_HOPS[hop];
                let (spot, reach) = (lands[jumps % lands.len()], chart::leap(player, member)?);
                if flat_distance(*at, spot) <= reach + HOPPED.2 {
                    log_info!(LOG, "{}: {member} jumps the lava to {spot:.2?}, {:.1} m (it jumps {reach:.1} m)", o.name, flat_distance(*at, spot));
                    player.bridge.jump_to(member, spot, true)?;
                    jumped = 1;
                }
                (edge, 0.0)
            }
        };
        if jumped == 0 {
            if flat_distance(*at, to) <= near {
                continue;
            }
            player.bridge.move_to(member, to, "Run", "bg3bot_gap")?;
        }
        player.story.gear.forge.hops.1.insert(member.clone(), (Instant::now(), jumps + jumped));
        told = Some(member);
    }
    Ok(match told {
        Some(member) => Step::Acted(format!("{}: {member} goes over", o.name)),
        None => Step::Waited(format!("{}: the party goes over", o.name)),
    })
}

/// How far from the first of a gap's landings what is to be picked up beyond it may lie, in metres: farther off, it was taken or thrown.
const TAKEN: f64 = 8.0;
/// How long whoever a thing was thrown to is let be with it.
const LET_BE: Duration = Duration::from_secs(40);
/// How far a thing is thrown to a spot, in metres, how long a throw is given, how many are made, and how near where it is to be thrown from is near enough, in metres.
const THROWN: (f64, Duration, u32, f64) = (15.0, Duration::from_secs(9), 3, 0.6);

/// Has whoever of the party carries `thing` throw it to the spot `at`, as a player throws it: from `stand`, and not a step nearer. (What lies between is no ground to walk on:
/// Baelen's pack was to be handed over, and the walk to him set off the mushrooms he stood among, 2026-12-27 13:37; and thrown from where it had lain, it struck a mushroom's cap
/// on the way, 13:44.)
pub(crate) fn throw(player: &mut Player, o: &Objective, thing: &str, at: &str, stand: Pos) -> Result<Step, BridgeError> {
    if player.story.used_at.is_some_and(|t| t.elapsed() < THROWN.1.div_f64(player.speed.max(1.0))) && player.story.uses.0 == o.name {
        return Ok(Step::Waited(format!("{}: it is thrown", o.name)));
    }
    let times = if player.story.uses.0 == o.name { player.story.uses.1 } else { 0 };
    let by = super::powder::holder(player, thing)?;
    if by.is_none() && times > 0 && player.story.used_at.is_some_and(|t| t.elapsed() < LET_BE) {
        return Ok(Step::Waited(format!("{}: thrown, and left to whoever it is for", o.name)));
    }
    let far = by.as_deref().map(|member| player.bridge.distance(member, at)).transpose()?.flatten();
    let (Some(by), Some(far)) = (by, far.filter(|far| *far <= THROWN.0 && times < THROWN.2)) else {
        log_info!(LOG, "{}: nobody throws it from here (thrown {times} times): given up", o.name);
        player.story.give_up(o.name);
        travel::came_back(player);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    };
    if player.bridge.position(&by)?.is_some_and(|here| flat_distance(here, stand) > THROWN.3) && !player.story.gathers_since.get_or_insert_with(Instant::now).elapsed().gt(&GATHERS) {
        travel::walking(player, &by)?;
        travel::walk_to(player, &by, stand, "bg3bot_throw")?;
        return Ok(Step::Acted(format!("{}: to where the way of the throw is clear", o.name)));
    }
    player.story.gathers_since = None;
    log_info!(LOG, "{}: {by} throws {thing} over to {at}, {far:.1} m off (try {})", o.name, times + 1);
    player.story.used_at = Some(Instant::now());
    player.story.uses = (o.name, times + 1);
    player.bridge.call("UseSpell", &[json!(by), json!("Throw_Throw"), json!(at), json!(thing), json!(1)])?;
    Ok(Step::Acted(format!("{}: thrown", o.name)))
}

/// Has whoever of the party can step through the mists do so over a gap nobody walks round, to the waypoint beyond it: found by one, it
/// is there for all to travel to by the map. (The Ancient Forge of Grymforge, else come to by two platforms and their four levers.)
pub(crate) fn vanish(player: &mut Player, who: &str, o: &Objective, gap: &Gap) -> Result<Step, BridgeError> {
    let members = party(player)?;
    // (What was to be picked up lies there no more: it was thrown on, and whoever it was for takes it up. The way back for it led through the mushrooms once more, 2026-12-27.)
    if gap.waypoint.is_empty() && player.bridge.position(gap.shrine)?.is_none_or(|lies| flat_distance(lies, gap.spots[0]) > TAKEN) {
        if player.story.used_at.is_some_and(|t| t.elapsed() < LET_BE) {
            return Ok(Step::Waited(format!("{}: it is in other hands by now", o.name)));
        }
        log_info!(LOG, "{}: {} lies there no more: given up", o.name, gap.shrine);
        travel::came_back(player);
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    }
    // (Where the step itself is made from: off the stone in the gap, if it has one.)
    let footing = gap.stone.map_or(gap.from, |(_, landing, _)| landing);
    for member in &members {
        if player.bridge.distance(member, gap.shrine)?.is_some_and(|d| d < CROSSED) {
            if gap.waypoint.is_empty() {
                return picked_up(player, member, o, gap);
            }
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
    // (Unlinked before the step, not once across: the three others set out after Lae'zel in the seconds between, through the mushrooms about Baelen, 2026-12-27 13:44.)
    // (Nor down onto the forge's lowered platform, fifteen metres below: whoever is linked leaps after.)
    if gap.waypoint.is_empty() || gap.spots[0][1] < gap.from[1] - LEAPT_AFTER {
        travel::sent_over(player, &member)?;
    }
    // (Cast from where they stand, the last argument: let walk to where the game would rather have it cast from, Lae'zel went back through the lava.)
    player.bridge.call("UseSpellAtPosition", &[json!(member), json!(order), json!(spot[0]), json!(spot[1]), json!(spot[2]), json!(1)])?;
    player.story.uses = (o.name, times + 1);
    player.story.used_at = Some(Instant::now());
    Ok(Step::Acted(format!("{}: through the mists", o.name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lava_is_jumped_from_bank_to_bank() {
        assert_eq!(next_hop([-576.0, -5.0, 222.0]), Some(0), "on the ledge the platform's jump leads to");
        for (k, (edge, lands, waits)) in LAVA_HOPS.iter().enumerate() {
            assert_eq!((next_hop(*edge), next_hop(*waits)), (Some(k), Some(k)));
            // (Wyll and Astarion, of strength 8, jump 4.5 m.)
            assert!(lands.iter().all(|at| flat_distance(*edge, *at) <= 4.5 + HOPPED.2 && next_hop(*at) != Some(k)));
        }
        assert_eq!(next_hop(LAST_BANK.0), None);
    }
}
