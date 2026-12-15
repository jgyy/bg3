//! The party as one group: its members chained to the host's group, parted from it where one must go alone, and
//! gathered again where one lags behind.

use std::time::{Duration, Instant};

use super::{hop, regroup, Recall, FALLING_FOR, STRAY};
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::walkthrough::Objective;
use crate::play::story::{chart, loot, party, waypoint, GATHERING, GATHER_HOLD, GATHER_PATIENCE, NO_WAY_PATIENCE};
use crate::play::{Player, Step};

use super::LOG;

/// Whether `member` is linked to `host`'s group (linked members follow the host by themselves).
pub(super) fn linked(player: &Player, member: &str, host: &str) -> Result<bool, BridgeError> {
    Ok(player.bridge.query("InSamePartyGroup", &[serde_json::json!(member), serde_json::json!(host), serde_json::Value::Null])?.and_then(|a| a.get(2).and_then(serde_json::Value::as_i64)) == Some(1))
}

/// How often the companions near the host are looked at to be chained to its group.
const CHAIN_EVERY: Duration = Duration::from_secs(2);
/// How soon the story looks again where it waits on something and nothing was ordered: a wait is over within a
/// moment of what it waits for, not at the next of the looks an order under way is given.
const LOOK_AGAIN: Duration = Duration::from_millis(800);

/// Notes that the story waits for the party and no order is under way: it looks again after [`LOOK_AGAIN`], not after
/// the time an order is given to be carried out (`orders::reorder`). The host used to stand three seconds more after every
/// such wait: at a door after the last of the party had come up to it, on the road after the one it waited for had
/// caught up, some sixty times in six hours' play (the user's rule, 2026-12-14: no standing of more than a second for
/// no reason). The waits that give the game its time (what was used to answer, a talk to begin, everybody to settle
/// on a platform) keep the looks they had.
pub(in crate::play::story) fn look_again(player: &mut Player) {
    player.story.last_order = Instant::now().checked_sub(crate::play::story::orders::reorder(player).saturating_sub(LOOK_AGAIN));
}
/// How long the host goes back for a companion on foot before the party is gathered by the map's journey instead.
const FETCH_BY_MAP: Duration = Duration::from_secs(40);

/// Keeps the party chained together (the user: all four, always; they follow the host by themselves then): every companion
/// within `STRAY` of the host that is not in its group is attached to it, now and then, out of fights, and not while a long
/// jump down is made (those are linked one by one as they land).
pub fn keep_chained(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    if player.travel.chain_looked.is_some_and(|t| t.elapsed() < CHAIN_EVERY) || player.travel.falling.is_some_and(|t| t.elapsed() < FALLING_FOR) {
        return Ok(());
    }
    player.travel.chain_looked = Some(Instant::now());
    for member in party(player)? {
        if same(&member, host) || player.bridge.is("IsInCombat", &member)? || linked(player, &member, host)? {
            continue;
        }
        if player.bridge.distance(&member, host)?.is_some_and(|d| d <= STRAY) && !chart::across_a_drop(player, &member, host)? {
            player.bridge.call("AttachToPartyGroup", &[serde_json::json!(member), serde_json::json!(host)])?;
            log_info!(LOG, "{member} is chained to the party again");
        }
    }
    Ok(())
}

/// Parts the host from the others, as a player parts a portrait from the others': the companions linked to the host's group
/// are unlinked from it, and stay where they stand while the host goes on alone, but they stay chained to one another (the
/// first leads, the rest follow it): two groups at most, never everybody alone. (The user asked so: all four apart is for a
/// puzzle or an event that needs it, and none of the walkthrough's does.)
pub fn part(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    let mut parted: Vec<String> = Vec::new();
    for member in party(player)? {
        if same(&member, host) {
            continue;
        }
        // (In the Soft-Step trial Shadowheart is split off from the party: the others go on as one group, and she is neither
        // called back nor waited for, whether or not she is still linked.)
        let stalker = if player.story.current().is_some_and(|o| o.name.contains("Soft-Step")) { Some(crate::play::story::stalker(player, host)?) } else { None };
        if stalker.as_ref().is_some_and(|w| !same(w, &member) && !same(&member, host)) {
            let now = Instant::now();
            let fresh = player.travel.recalls.get(&member).is_none_or(|r| r.left.is_none());
            player.travel.recalls.insert(member.clone(), Recall { called: now, since: now, walked: ([0.0; 3], now, 0.0), left: Some(now), fetched: None });
            if fresh {
                log_info!(LOG, "{member} is split off from the party for the Soft-Step trial: the others go on");
            }
            if linked(player, &member, host)? {
                player.bridge.call("DetachFromPartyGroup", &[serde_json::json!(member)])?;
            }
            continue;
        }
        if linked(player, &member, host)? {
            log_info!(LOG, "{member} is parted from the group: the host goes on alone");
            player.bridge.call("DetachFromPartyGroup", &[serde_json::json!(member)])?;
            parted.push(member);
        }
    }
    if let Some((first, rest)) = parted.split_first() {
        for member in rest {
            log_info!(LOG, "{member} stays chained to {first}: the others are two groups, not four");
            player.bridge.call("AttachToPartyGroup", &[serde_json::json!(member), serde_json::json!(first)])?;
        }
    }
    Ok(())
}

/// Keeps the party together: where one lags or has been left behind the host waits for it, calls it or goes back for
/// it ([`regroup`]); None when everybody is with it.
pub(in crate::play::story) fn gather(player: &mut Player, host: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    // (In camp everybody stands where they like: nobody is called. Nor does a host that must not be seen stand and
    // wait for one who was: it goes on.)
    if o.alone || !o.unseen.is_empty() || player.state.in_camp(host) || player.story.gather_held.is_some_and(|t| t.elapsed() < GATHER_HOLD) {
        return Ok(None);
    }
    // (Nor on a ladder, nor at the end of one just climbed: those who follow take it after the host once it walks on.)
    if super::ladder::in_the_way(player, host)? {
        return Ok(None);
    }
    // (A trap the party has spotted holds back those who follow: they walk through none they have seen. The host, across it
    // by its own order, waited four minutes for three who stood beyond the morgue's gas vent, five metres from it: a trap
    // near by is made safe first, as a player does who sees the others stop at it.)
    if !player.state.in_combat() && !player.state.in_dialog() {
        if let Some(step) = loot::traps::disarm(player, host, loot::traps::WAITED_AT)? {
            return Ok(Some(step));
        }
    }
    if !regroup(player, host)? {
        player.story.gather_since = None;
        return Ok(None);
    }
    // (The host stands and waits: looked at again in a moment, to walk on as soon as the party is together.)
    look_again(player);
    if let Some(stray) = player.travel.fetch.clone() {
        // (The party stays together: the host walks back to whoever did not come. Where no walk leads back to it (it
        // stayed below when a platform left), the party travels by the map to a waypoint of the region: a journey
        // takes everybody of the host's group along, from wherever each stands, and sets them down together. A way
        // to camp and back does not: each comes back to where it stood.)
        // (Gone back for a good while and the companion still stands where it did: the journey by the map sets the whole party down
        // together, each from wherever it stands. One on a ledge the host's jumps did not land on was gone back for five minutes, jump
        // after jump, with the lever the party came for in sight.)
        let long = player.travel.recalls.get(&stray).and_then(|r| r.fetched).is_some_and(|t| t.elapsed() > FETCH_BY_MAP);
        if long && waypoint::start(player, GATHERING) {
            log_info!(LOG, "{stray} is not come at by going back for it: by the map to a waypoint, where the party is set down together");
            return Ok(Some(Step::Acted("fast travel to gather the party".into())));
        }
        if hop(player, host, &stray, "going back for a companion")? {
            return Ok(Some(Step::Acted("going back for a companion".into())));
        }
        if waypoint::start(player, GATHERING) {
            log_info!(LOG, "no walk leads back to {stray}: by the map to a waypoint, where the party is set down together");
            return Ok(Some(Step::Acted("fast travel to gather the party".into())));
        }
        // (Nor does the wait go on for ever where there is neither: the host goes on for a while without it, as below.)
        let since = *player.story.gather_since.get_or_insert_with(Instant::now);
        if since.elapsed() > NO_WAY_PATIENCE {
            log_info!(LOG, "no walk leads back to {stray}, and no travel is to be had: the party goes on for a while without waiting");
            player.story.gather_since = None;
            player.story.gather_held = Some(Instant::now());
            return Ok(None);
        }
        return Ok(Some(Step::Waited(format!("no walk leads back to {stray}, and no travel is to be had yet"))));
    }
    // (A host that has waited this long for companions who do not come nearer, nor can be gone back for, goes on: a wait
    // that does not end is a party that stands still for ever.)
    let since = *player.story.gather_since.get_or_insert_with(Instant::now);
    if since.elapsed() > GATHER_PATIENCE {
        log_info!(LOG, "the party has waited {} s to be together: it goes on for a while without waiting", since.elapsed().as_secs());
        player.story.gather_since = None;
        player.story.gather_held = Some(Instant::now());
        return Ok(None);
    }
    if player.story.last_gathering.is_none_or(|t| t.elapsed() >= Duration::from_secs(20)) {
        player.story.last_gathering = Some(Instant::now());
        log_info!(LOG, "the party waits to be together (in camp: {}, in a fight: {}, in a dialog: {})", player.state.in_camp(host), player.state.in_combat(), player.state.in_dialog());
    }
    Ok(Some(Step::Acted("the party waits to be together".into())))
}
