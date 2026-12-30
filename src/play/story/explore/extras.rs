//! What a level's ground seen, the party still comes to: the quest markers of the map, its waypoints, and the levers
//! and switches nobody owns.

use super::*;

/// Walks to the quest markers of the map one after another (each a quest's next place: a person to speak to, a thing to find or to
/// use), nearest first, once each: what is to be done there is done by the talking, the looting and the picking up that go on
/// wherever the party is. The step, or None when no marker is left that a walk leads to.
pub(super) fn quests(player: &mut Player, who: &str, level: &str, from: Pos, name: &str, walk_cap: Option<f64>) -> Result<Option<Step>, BridgeError> {
    let square = |at: [f64; 2]| ((at[0] / 30.0).floor() as i32, (at[1] / 30.0).floor() as i32);
    if let Some((cell, spot, since)) = player.story.explore.marking {
        let there = flat_distance(from, spot) <= MARK_NEAR && (from[1] - spot[1]).abs() <= SEEN_HEIGHT;
        if there || since.elapsed() > MARK_TIME {
            let why = if there { "come to" } else { "not got to in time" };
            log_info!(LOG, "{name}: the quest marker at about [{:.0}, {:.0}] is {why}", spot[0], spot[2]);
            player.story.explore.marked.insert((level.to_string(), cell.0, cell.1));
            player.story.explore.marking = None;
            if there {
                player.story.explore.cut_off.0 = 0;
            }
            return Ok(Some(Step::Acted(format!("{name}: at a quest marker"))));
        }
    }
    if player.story.explore.marking.is_none() {
        if walk_cap.is_some() {
            if player.story.explore.looked_markers.is_some_and(|t| t.elapsed() < QUEST_LOOK) {
                return Ok(None);
            }
            player.story.explore.looked_markers = Some(Instant::now());
        }
        let markers = player.bridge.map_markers()?;
        // (Not into what the party is no match for yet, nor into ground it keeps out of: as the tiles are left.)
        let mut dangers = travel::dangers(player, from)?;
        dangers.extend(crate::play::story::hunt::beyond(player, who, from)?);
        let mut closed = closed_off(player, level);
        closed.extend(super::rooms::shut(name, level));
        let mut open: Vec<([f64; 2], (i32, i32))> = markers
            .iter()
            .filter(|m| m.kind == "QuestMarker")
            .filter_map(|m| m.at)
            .map(|at| (at, square(at)))
            .filter(|(_, cell)| !player.story.explore.marked.contains(&(level.to_string(), cell.0, cell.1)))
            .filter(|(at, _)| !dangers.iter().any(|d| flat_distance(*d, [at[0], 0.0, at[1]]) < CLEAR) && !within_flat(&closed, [at[0], 0.0, at[1]]))
            .collect();
        open.sort_by(|a, b| flat_distance([a.0[0], 0.0, a.0[1]], [from[0], 0.0, from[2]]).total_cmp(&flat_distance([b.0[0], 0.0, b.0[1]], [from[0], 0.0, from[2]])));
        // (The nearest few, by the walk where only a short one counts: the others wait for the ground to be seen.)
        let count = open.len();
        let mut chosen = None;
        for (at, cell) in open.into_iter().take(QUEST_CANDIDATES) {
            // (The ground nearest the marker, on the floor nearest the party's: a marker tells north and east only.)
            let ground = player
                .travel
                .chart
                .maps
                .of(level)
                .and_then(|map| guide::ground(&map.grid, at[0], at[1]))
                .and_then(|(x, z, floors)| floors.iter().map(|h| f64::from(*h)).min_by(|a, b| (a - from[1]).abs().total_cmp(&(b - from[1]).abs())).map(|h| [x, h, z]));
            let Some(spot) = ground else {
                player.story.explore.marked.insert((level.to_string(), cell.0, cell.1));
                continue;
            };
            if let Some(most) = walk_cap {
                if crate::play::story::chart::walk_length(player, who, from, spot)?.is_none_or(|walk| walk > most) {
                    continue;
                }
            }
            chosen = Some((at, cell, spot));
            break;
        }
        let Some((at, cell, spot)) = chosen else { return Ok(None) };
        log_info!(LOG, "{name}: on to the quest marker at about [{:.0}, {:.0}] ({count} on the map)", at[0], at[1]);
        player.story.explore.marking = Some((cell, spot, Instant::now()));
    }
    let Some((cell, spot, _)) = player.story.explore.marking else { return Ok(None) };
    let towards = format!("quest marker {cell:?}");
    player.travel.heading(&towards, name);
    let hopped = crate::play::story::chart::hop(player, who, from, spot, &towards, name)?;
    if hopped != Some(true) && !(hopped == Some(false) && player.travel.chart.finding_afresh()) {
        log_info!(LOG, "{name}: no walk leads to the quest marker at about [{:.0}, {:.0}]: left", spot[0], spot[2]);
        player.story.explore.marked.insert((level.to_string(), cell.0, cell.1));
        player.story.explore.marking = None;
        player.story.explore.extra_failed(name);
    }
    Ok(Some(Step::Acted(format!("{name}: walking to a quest marker"))))
}

/// Walks to the waypoints of the level the party has not stood by yet, one after another (a waypoint is unlocked as a party
/// member comes by it, and what a level holds to be seen includes them); the step, or None when none is left.
fn shrines(player: &mut Player, who: &str, level: &str, from: Pos, name: &str) -> Result<Option<Step>, BridgeError> {
    match player.story.explore.shrine_fails.1 {
        Some(t) if t.elapsed() < SHRINES_OFF => return Ok(None),
        Some(_) => {
            player.story.explore.shrine_fails = (0, None);
            player.story.explore.shrines_failed.clear();
        }
        None => {}
    }
    if player.story.explore.shrines.as_ref().is_none_or(|(of, _)| of != level) {
        let Some(map) = player.travel.chart.maps.of(level) else { return Ok(None) };
        let ids: Vec<String> = map.objects.iter().filter(|o| o.name.to_lowercase().contains("waypoint")).map(|o| o.id()).collect();
        let at = player.bridge.positions(&ids.iter().map(String::as_str).collect::<Vec<_>>())?;
        let found: Vec<_> = ids.into_iter().zip(at).filter_map(|(id, at)| at.map(|at| (id, at))).collect();
        log_info!(LOG, "{name}: {} waypoints on {level}", found.len());
        player.story.explore.shrines = Some((level.to_string(), found));
    }
    let Some((_, mut all)) = player.story.explore.shrines.clone() else { return Ok(None) };
    // (Nor one whose ground would turn on the party yet: the Emperor's cave's rats before the way to the Morphic Pool is open.)
    for (shrine, shut) in crate::play::story::walkthrough::BARRED {
        if all.iter().any(|(id, _)| crate::bridge::osi::same(id, shrine)) && crate::play::story::walkthrough::progress::holds(player, who, level, &shut)? {
            all.retain(|(id, _)| !crate::bridge::osi::same(id, shrine));
        }
    }
    // (A waypoint the map lists is one the party has found: nobody walks to it to find it again.)
    let found: Vec<String> =
        all.iter().filter(|(id, _)| crate::play::story::shrines::name_of(id).is_some_and(|shrine| player.story.waypoints.places.contains_key(shrine))).map(|(id, _)| id.clone()).collect();
    let stood = player.story.explore.stood_by.entry(level.to_string()).or_default();
    stood.extend(found);
    for (id, at) in &all {
        if flat_distance(*at, from) <= BY_THE_SHRINE && (at[1] - from[1]).abs() <= SEEN_HEIGHT {
            stood.insert(id.clone());
        }
    }
    if let Some((id, since)) = player.story.explore.shrine.clone() {
        if since.elapsed() > SHRINE_TIME {
            log_info!(LOG, "{name}: no getting to {id} in {} s: left", SHRINE_TIME.as_secs());
            player.story.explore.shrines_failed.insert(id);
            player.story.explore.shrine = None;
        }
    }
    let stood = player.story.explore.stood_by.get(level).cloned().unwrap_or_default();
    let failed = player.story.explore.shrines_failed.clone();
    // (The one walked to stays the one, to its end or its time.)
    let current = player.story.explore.shrine.as_ref().map(|(id, _)| id.clone());
    let next = all
        .iter()
        .find(|(id, _)| current.as_ref() == Some(id) && !stood.contains(id) && !failed.contains(id))
        .or_else(|| all.iter().filter(|(id, _)| !stood.contains(id) && !failed.contains(id)).min_by(|a, b| flat_distance(a.1, from).total_cmp(&flat_distance(b.1, from))));
    let Some((id, at)) = next.cloned() else { return Ok(None) };
    if player.story.explore.shrine.as_ref().is_none_or(|(of, _)| *of != id) {
        log_info!(LOG, "{name}: on to the waypoint {id} ({:.0} m off)", flat_distance(at, from));
        player.story.explore.shrine = Some((id.clone(), Instant::now()));
    }
    let towards = format!("waypoint {id}");
    player.travel.heading(&towards, name);
    let hopped = crate::play::story::chart::hop(player, who, from, at, &towards, name)?;
    if hopped != Some(true) && !(hopped == Some(false) && player.travel.chart.finding_afresh()) {
        log_info!(LOG, "{name}: no walk leads to the waypoint {id}: left for now");
        player.story.explore.shrines_failed.insert(id);
        player.story.explore.shrine = None;
        player.story.explore.extra_failed(name);
        player.story.explore.shrine_fails.0 += 1;
        if player.story.explore.shrine_fails.0 >= SHRINES_FAIL {
            log_info!(LOG, "{name}: no walk leads to {SHRINES_FAIL} waypoints in a row: the party is cut off, the rest are let be for a while");
            player.story.explore.shrine_fails = (0, Some(Instant::now()));
        }
    }
    Ok(Some(Step::Acted(format!("{name}: walking to a waypoint"))))
}

/// What a level's ground seen, the party still comes to: its waypoints, and the levers, switches and buttons nobody owns.
pub(super) fn extras(player: &mut Player, who: &str, level: &str, from: Pos, name: &str) -> Result<Option<Step>, BridgeError> {
    // (A pass of some areas alone walks to nothing of the rest of its land.)
    if super::focus::only(name) {
        return Ok(None);
    }
    match player.story.explore.cut_off.1 {
        // (Not on the ship, where everything is touched and nothing is left for later: there is no later.)
        Some(t) if t.elapsed() < EXTRAS_OFF && !crate::play::story::loot::touch::everything_on(level) => return Ok(None),
        Some(_) => player.story.explore.cut_off.1 = None,
        None => {}
    }
    // (Nor is a marker or a buried chest gone back for across a land all but seen.)
    if player.story.explore.leftovers {
        return shrines(player, who, level, from, name);
    }
    if let Some(step) = quests(player, who, level, from, name, None)? {
        return Ok(Some(step));
    }
    if let Some(step) = shrines(player, who, level, from, name)? {
        return Ok(Some(step));
    }
    // (What is buried is worth the walk back: a land has a few mounds, each with a chest under it.)
    if !super::focus::xp_first(player, name, level) {
        if let Some(step) = super::treasure::hunt(player, who, level, from, name, None)? {
            return Ok(Some(step));
        }
    }
    // (Going back across the land for each one passed by, each thing, each lever, was the detours the player saw: done
    // only on the ship, which nothing leads back to. Elsewhere what is at hand is done in passing, and the guide's places
    // bring the party to what is worth a walk.)
    if !crate::play::story::loot::touch::everything_on(level) {
        return Ok(None);
    }
    // (Each room's by the room's own pass, the helm's people by nobody: a man in a pod was gone back to over 279 m, and the mind flayer beyond the helm's door
    // after him, 2026-12-26. What lies about is on the tour itself.)
    let mut closed = closed_off(player, level);
    closed.extend(super::rooms::shut(name, level));
    if let Some(step) = crate::play::talkers::remaining(player, who, &closed)? {
        return Ok(Some(step));
    }
    tinker(player, who, level, from, name, None)
}

/// Brings the party to `place` by the map, for the spot `key`, where it is together; whether the journey was begun. What is walked from there
/// is searched afresh the next time: ways close (a lock left alone, a jump that failed).
pub(super) fn bring(player: &mut Player, who: &str, place: &str, key: [i32; 3]) -> bool {
    if !(crate::play::story::travel::together(player, who) && crate::play::story::waypoint::travel(player, place)) {
        return false;
    }
    player.story.explore.brought.insert(place.to_string(), (key, Instant::now()));
    player.story.explore.bound = Some(key);
    player.story.waypoints.forget_walks();
    true
}
