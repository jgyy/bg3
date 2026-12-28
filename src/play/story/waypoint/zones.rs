//! The places the game keeps those who stand in them from travelling by the map: a journey, to a waypoint or to camp, takes along only who is linked to the
//! one who makes it and stands in none (_Waypoints.txt, `QRY_WaypointTeleport_PlayerBlocked`), and says nothing of who it leaves.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{Stage, Waypoints, LOG, NOWHERE_NEAR};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{Player, Step};

/// The statuses the game's story puts on one of the party while it is kept from travelling: in a barred place, under arrest, held fast.
const HELD_BY: [&str; 3] = ["TRAVELBLOCK_BLOCKEDZONE", "TRAVELBLOCK_ARRESTED", "TRAVELBLOCK_CANTMOVE"];
/// Set on a companion for as long as the story lets nobody take it to camp, a place of danger among the reasons, which sets none of the statuses. (The host stood on a ledge outside
/// Wyrm's Rock fortress and the three others three metres off, inside its place of danger: the camp was gone to without them, the steps against Gortash were given up for want of
/// Astarion, and Shadowheart, called back from three hundred metres off, walked into his guards by herself, 2026-12-28.)
const NO_CAMP: &str = "GLO_Origin_BlockWaitInCampOption_a2cd0f8e-67c2-4294-8f5d-2d30f1acde38";
/// How far from the host one of the party is with it still, in metres (whoever is farther off was not going along anyway).
const WITH_IT: f64 = 60.0;
/// How long the map's word that no fast travel is to be had holds the first time (three times as long each time it says so
/// again about there), and the longest. (The bar is as often a moment's, somebody down or a foe about, as the land's: held for as
/// long as the party stayed within 300 m, it shut the party in a cellar that only the map led out of, 2026-12-16.)
const BAR_HOLDS: (Duration, Duration) = (Duration::from_secs(5), Duration::from_secs(16 * 60));

/// The one of the party, alive and about the host, that a journey made now would leave behind, or None. (Out of Bhaal's temple the host stood three metres clear of
/// the barred place and the others in it: the camp was gone to without Minsc and Shadowheart, the step that needed Minsc in it given up, the city travelled to without
/// Astarion, who came a kilometre on foot, all within a minute, 2026-12-28.)
pub(in crate::play::story) fn kept_behind(player: &mut Player, host: &str) -> Result<Option<String>, BridgeError> {
    Ok(sorted_out(player, host)?.0.into_iter().next())
}

/// Those of the party, alive and about the host, whom a journey made now would leave behind, and those it would take along.
fn sorted_out(player: &mut Player, host: &str) -> Result<(Vec<String>, Vec<String>), BridgeError> {
    let (mut kept, mut clear) = (Vec::new(), Vec::new());
    for member in crate::play::story::party(player)? {
        if player.bridge.hitpoints(&member)?.is_none_or(|hp| hp <= 0) || player.bridge.distance(&member, host)?.is_none_or(|d| d > WITH_IT) {
            continue;
        }
        let mut asks: Vec<Value> = HELD_BY.iter().map(|status| json!({ "query": "HasActiveStatus", "args": [member, status, null] })).collect();
        asks.push(json!({ "query": "GetFlag", "args": [NO_CAMP, member, null] }));
        if player.bridge.batch(&asks)?.iter().any(held) {
            kept.push(member);
        } else {
            clear.push(member);
        }
    }
    Ok((kept, clear))
}

/// How often whoever is called out of a barred place is given the order, and how long that is gone on with at most.
const CALLED: (Duration, Duration) = (Duration::from_millis(1500), Duration::from_secs(10));
/// How long after being called out in vain nobody is again.
const CALLED_FOR: Duration = Duration::from_secs(120);
/// How far beyond one who stands clear of the barred place another is sent, in metres, the farthest first.
const BEYOND: [f64; 4] = [4.0, 3.0, 2.0, 1.0];

/// Has those the game keeps from travelling come out of where they stand, to beyond one of the party who stands clear of it: they are about the host already, and no call brings them nearer. None
/// with nobody kept, with the host itself so, or once it was tried in vain. (On the ledge outside Wyrm's Rock fortress two stood 1.5 m and 4 m from the host, inside
/// the place of danger that ends between them: a long rest was asked for 21 times in 50 s, 2026-12-28.)
pub(in crate::play::story) fn call_out(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    let (kept, clear) = sorted_out(player, host)?;
    if kept.is_empty() || !clear.iter().any(|who| same(who, host)) {
        return Ok(None);
    }
    let (since, last) = *player.story.waypoints.called_out.filter(|(since, _)| since.elapsed() < CALLED_FOR).get_or_insert((Instant::now(), None));
    if since.elapsed() > CALLED.1 {
        return Ok(None);
    }
    if last.is_some_and(|at: Instant| at.elapsed() < CALLED.0) {
        return Ok(Some(Step::Waited(format!("{} comes out of where the game allows no travel", kept[0]))));
    }
    player.story.waypoints.called_out = Some((since, Some(Instant::now())));
    let mut stands = Vec::new();
    for who in &clear {
        stands.extend(player.bridge.position(who)?);
    }
    for who in &kept {
        let Some(from) = player.bridge.position(who)? else { continue };
        for to in beyond(from, &stands) {
            if crate::play::story::travel::walkable(player, who, from, to)? && crate::play::story::travel::walk_to(player, who, to, "bg3bot_out")? {
                log_info!(LOG, "{who} is called out of where the game allows no travel, to [{:.0}, {:.0}, {:.0}]", to[0], to[1], to[2]);
                stands.retain(|at| flat_distance(*at, to) > 1.0);
                break;
            }
        }
    }
    Ok(Some(Step::Acted(format!("called {} out of where the game allows no travel", kept.join(", ")))))
}

/// The spots beyond those at `stands`, as seen from `from`: the farthest beyond first.
fn beyond(from: Pos, stands: &[Pos]) -> Vec<Pos> {
    let on = |at: &Pos, by: f64| {
        let d = flat_distance(from, *at).max(0.1);
        [at[0] + (at[0] - from[0]) / d * by, at[1], at[2] + (at[2] - from[2]) / d * by]
    };
    BEYOND.iter().flat_map(|by| stands.iter().map(move |at| on(at, *by))).collect()
}

/// Whether the game's answer says that the status or the flag asked about is on.
fn held(answer: &Value) -> bool {
    answer.get("ok").and_then(Value::as_bool) == Some(true) && answer.pointer("/args/2").and_then(Value::as_i64) == Some(1)
}

/// How often it is asked whether whoever was kept from travelling is so still.
const KEPT_ASKED: Duration = Duration::from_secs(1);

/// Lifts the bar on journeys that stood for one of the party kept from them, as soon as nobody is. (Held as the map's own is, five seconds, then fifteen, then forty-five and up to
/// sixteen minutes, it outlived its cause: with Gortash dead the fortress let everybody travel again, and Voss and the clown were given up on his roof for want of a way,
/// the party on its way to the brain, 2026-12-28.)
pub(super) fn let_go(player: &mut Player) {
    if player.story.waypoints.kept.is_none_or(|asked| asked.elapsed() < KEPT_ASKED) {
        return;
    }
    let Some(host) = player.story.host.clone() else { return };
    let still = kept_behind(player, &host).ok().flatten().is_some();
    let w = &mut player.story.waypoints;
    if still {
        w.kept = Some(Instant::now());
    } else {
        (w.nowhere, w.kept) = (None, None);
    }
}

/// Whether a journey made now would leave one of the party behind ([`kept_behind`]): none is to be had from about here till nobody is kept any more ([`let_go`]), and the party walks on out of it.
pub(super) fn one_kept_behind(player: &mut Player) -> bool {
    let idle = player.story.waypoints.stage == Stage::Idle && !player.state.in_combat() && !player.state.in_dialog();
    let Some(host) = player.story.host.clone().filter(|host| idle && !player.state.in_camp(host)) else { return false };
    let Ok(Some(who)) = kept_behind(player, &host) else { return false };
    let Ok(Some(here)) = player.bridge.position(&host) else { return false };
    log_info!(LOG, "no journey by the map from here: it would leave {who} behind, who stands where the game allows none");
    (player.story.waypoints.nowhere, player.story.waypoints.kept) = (Some(here), Some(Instant::now()));
    true
}

/// Notes that no journey is to be had from about `here`: the longer the oftener it was so.
pub(super) fn barred_at(w: &mut Waypoints, here: Pos) {
    let before = w.bar.filter(|(at, ..)| flat_distance(here, *at) < NOWHERE_NEAR).map_or(0, |(_, times, _)| times);
    (w.nowhere, w.bar, w.kept) = (Some(here), Some((here, before + 1, Instant::now())), None);
}

/// How long the bar holds that the map has told of `times` in a row about one place (see [`BAR_HOLDS`]).
pub(super) fn bar_holds(times: u32) -> Duration {
    (BAR_HOLDS.0 * 3u32.saturating_pow(times.saturating_sub(1).min(8))).min(BAR_HOLDS.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_map_s_bar_holds_longer_each_time_it_says_so() {
        let held: Vec<u64> = (1..=7).map(|times| bar_holds(times).as_secs()).collect();
        assert_eq!(held, [5, 15, 45, 135, 405, 960, 960]);
    }

    #[test]
    fn who_is_called_out_goes_past_one_who_stands_clear() {
        let (host, astarion) = ([43.7, 39.6, 210.2], [42.2, 40.1, 210.7]);
        let spots = beyond(astarion, &[host]);
        assert_eq!(spots.len(), BEYOND.len());
        assert!(spots.iter().all(|to| flat_distance(astarion, *to) > flat_distance(astarion, host) + 0.9));
        assert!(flat_distance(host, spots[0]) > flat_distance(host, spots[3]), "the farthest beyond first");
    }

    #[test]
    fn only_a_status_that_is_on_holds_one_behind() {
        assert!(held(&json!({ "ok": true, "args": ["x", "TRAVELBLOCK_BLOCKEDZONE", 1] })));
        assert!(!held(&json!({ "ok": true, "args": ["x", "TRAVELBLOCK_BLOCKEDZONE", 0] })));
        assert!(!held(&json!({ "ok": false, "args": ["x", "TRAVELBLOCK_BLOCKEDZONE", 1] })), "a question the game did not answer");
        assert!(!held(&json!({})));
        assert!(held(&json!({ "ok": true, "args": [NO_CAMP, "x", 1] })) && !held(&json!({ "ok": true, "args": [NO_CAMP, "x", 0] })), "and the flag of a companion");
    }
}
