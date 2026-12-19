//! Platforms the party rides (a cable car, the Gauntlet's disc): the host and the others brought aboard by the lever on the
//! platform, or the platform called from the station it stands at, as a player does it.

use super::*;

/// How near a platform's lever (flat, and in height) a party member stands when aboard.
const ABOARD: f64 = 3.5;
/// How near a platform's lever the host walks by the map before stepping onto the platform's own floor.
const BOARD_FROM: f64 = 9.0;
/// How long a platform sent or called is given to arrive before another order, in the game's time (the Mountain
/// Pass's cable car crosses in some twenty seconds).
const RIDE_TIME: Duration = Duration::from_secs(32);
/// How long everybody is aboard before the platform is sent: one still stepping on at its edge when it leaves falls
/// off (a companion and a wizard fell a shaft so).
const SETTLE_ABOARD: Duration = Duration::from_secs(2);

/// How far apart in height two things may be to stand on one floor, in metres.
const SAME_FLOOR: f64 = 12.0;

/// The call stone of `calls` that a ride is weighed by: the nearest to `who` of those on its own floor, else the nearest. (The stone at the shaft's foot was the
/// nearest by the crow's flight, 64 m below, and the walk to it ended 41 m short for good while the stone at the top was the way, 2026-12-19.)
pub(in crate::play::story) fn call_stone(player: &Player, who: &str, calls: &[&str]) -> Result<Option<String>, BridgeError> {
    let here = player.bridge.position(who)?;
    let mut nearest: Option<((bool, f64), &str)> = None;
    for &call in calls {
        if let (Some(d), Some(at)) = (player.bridge.distance(who, call)?, player.bridge.position(call)?) {
            let key = (here.is_some_and(|h| (h[1] - at[1]).abs() > SAME_FLOOR), d);
            if nearest.is_none_or(|(least, _)| key < least) {
                nearest = Some((key, call));
            }
        }
    }
    Ok(nearest.map(|(_, call)| call.to_string()))
}

/// The platform `what` stands on, as the game tells (None: it stands on none).
fn platform_under(player: &Player, what: &str) -> Result<Option<String>, BridgeError> {
    Ok(player
        .bridge
        .query("GetPlatformUnderObject", &[serde_json::json!(what), serde_json::Value::Null])?
        .and_then(|a| a.get(1).and_then(serde_json::Value::as_str).map(str::to_string))
        .filter(|p| !p.is_empty()))
}

/// Whether a platform sent or called a moment ago is still on its way (the faster the game runs, the sooner it is
/// there).
pub(in crate::play::story) fn riding(player: &Player) -> bool {
    player.story.riding.is_some_and(|t| t.elapsed() < RIDE_TIME.div_f64(player.speed.max(1.0)))
}

/// Rides a platform by the lever on it: where the platform stands at another station (its lever is far off, or far
/// above or below), the nearest of the levers that call it is walked up to and used; else every party member is
/// brought to stand by the platform's lever, and once all are aboard the host uses it. The step, or None when an
/// order was given that the caller reports.
pub(in crate::play::story) fn ride(player: &mut Player, who: &str, o: &Objective, lever: &'static str, calls: &[&'static str]) -> Result<Option<Step>, BridgeError> {
    let (Some(here), Some(at)) = (player.bridge.position(who)?, player.bridge.position(lever)?) else { return Ok(Some(Step::Waited(format!("{}: the platform is nowhere", o.name)))) };
    if riding(player) {
        return Ok(Some(Step::Waited(format!("{}: the platform is on its way", o.name))));
    }
    // Which station the platform stands at, and which one the host is at: each the nearest of the levers that call
    // it (a platform under way is at neither for long).
    let mut stations: Vec<(&'static str, Pos)> = Vec::new();
    for &call in calls {
        if let Some(p) = player.bridge.position(call)? {
            stations.push((call, p));
        }
    }
    // (Those on the floor of `to` first: by the crow's flight the stone at the shaft's foot, 64 m below, was the host's station, and the party walked 130 m to a
    // stone it could never reach, 2026-12-19.)
    let apart = |p: Pos, to: Pos| (p[1] - to[1]).abs() > SAME_FLOOR;
    let nearest = |to: Pos| stations.iter().min_by(|a, b| apart(a.1, to).cmp(&apart(b.1, to)).then(distance3(a.1, to).total_cmp(&distance3(b.1, to)))).copied();
    // (The stone that calls the platform at the station where the lever's platform stands: static ground, where the lever
    // itself may lie on a floor the map does not know and no way leads to.)
    let lever_station = nearest(at).map(|(call, _)| call);
    if let (Some((ours, _)), Some((its, _))) = (nearest(here), nearest(at)) {
        if ours != its {
            // The platform is at its other station: called from this one.
            if walk_up(player, who, ours, USE_NEAR, USE_RANGE, o.name)? {
                log_info!(LOG, "{}: {who} calls the platform with {ours}", o.name);
                player.bridge.use_item(who, ours, "bg3bot_use")?;
                player.story.riding = Some(Instant::now());
            }
            return Ok(None);
        }
    }
    // Everybody aboard: on the platform's own floor, as the game tells (the platform under the lever is the one
    // under each of them); where it tells of no platform under the lever, by the lever.
    let platform = platform_under(player, lever)?;
    let mut aboard = true;
    for member in party(player)? {
        let Some(stands) = player.bridge.position(&member)? else { continue };
        let on = match &platform {
            Some(platform) => platform_under(player, &member)?.as_ref() == Some(platform),
            None => flat_distance(stands, at) <= ABOARD && (stands[1] - at[1]).abs() <= ABOARD,
        };
        if on {
            continue;
        }
        aboard = false;
        let host = crate::bridge::osi::same(&member, who);
        // (A lever no way leads to, far off: the station's call stone is walked to instead, from which the lever is near enough
        // to board. One target a tick: a walk that changes its target every look forgets the way it was on, and is never
        // found to be cut off.)
        let mut goal = lever;
        if host && flat_distance(stands, at) > MAX_ORDER {
            if let Some(call) = lever_station {
                let near_lever = player.bridge.position(call)?.is_some_and(|c| flat_distance(c, at) <= BOARD_FROM * 1.5);
                if near_lever && super::super::chart::short_of(player, who, stands, at)?.is_some_and(|short| short > FELT) {
                    goal = call;
                }
            }
        }
        if host && flat_distance(stands, at) > BOARD_FROM && hop(player, who, goal, o.name)? {
            continue;
        }
        // (The last steps are on the platform's own floor, which no map knows.)
        if flat_distance(stands, at) <= MAX_ORDER && board(player, &member, at)? && host {
            player.travel.say(format!("{}: boarding the platform", o.name));
        }
    }
    if !aboard {
        player.story.boarded = None;
    } else if player.story.boarded.get_or_insert_with(Instant::now).elapsed() < SETTLE_ABOARD {
        return Ok(Some(Step::Waited(format!("{}: everybody settles aboard", o.name))));
    } else {
        player.story.boarded = None;
        log_info!(LOG, "{}: everybody is aboard: {who} uses {lever}", o.name);
        player.bridge.use_item(who, lever, "bg3bot_use")?;
        player.story.riding = Some(Instant::now());
    }
    Ok(None)
}
