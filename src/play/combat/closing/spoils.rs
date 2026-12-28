//! What is taken off a body in the middle of a fight, as the ground it lies on is gone when the fight is over: the Everburn Blade off Commander Zhalk, at the helm of the Nautiloid, the
//! best two-handed sword of the first act's first half. (Opening a body costs a fighter nothing of its turn. The ship crashes from the fight itself: left on him, the sword was lost in
//! every campaign until 2026-12-24.)

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{can_cast, cast, flat_distance, log_info, tactics, walk_nearer, BridgeError, Deed, Doing, Player, Step, Turn, LOG};
use crate::bridge::osi::{same, Pos};
use crate::play::combat::ending::selected;
use crate::play::story::{loot, party};

/// The bodies, each with what is on it: its template and its name. (The mail a body wears stays on it: it is never empty.)
const SPOILS: [(&str, &str, &str); 1] =
    [("S_TUT_Helm_Devil_005_ed103005-fd71-457d-ae6c-39654bbd8f2e", "MAG_Fire_AlwaysDippedInFire_Greatsword_660483f6-8eb3-45be-88a4-327f9d417026", "the Everburn Blade")];
/// Who of the party has no hands to take it with: the intellect devourer Us (its Take All left the sword where it was, 2026-12-24).
const NO_HANDS: &str = super::helm::US;
/// The level they lie in.
const HELM: &str = "TUT_Avernus_C";
/// From how near a body is opened, in metres.
const AT_HAND: f64 = 3.0;
/// How near it is walked to.
const BESIDE_IT: f64 = 1.5;

/// How often a body is opened before it is let be. (Opened a tenth of a second after the blow that felled him, Zhalk's showed no window, and the sword stayed on him, 2026-12-24.)
const TRIES: u32 = 30;
/// What an opening that came to nothing counts for among them, against one asking for the member to be selected.
const AN_OPENING: u32 = 5;

/// How far a command to drop it reaches, in metres.
const COMMANDED: f64 = 17.5;
/// How long a thing picked up takes to be in the pack, in the game's time.
const PICKED_UP: Duration = Duration::from_millis(1000);

/// Has `who` command the one who strikes with one of [`SPOILS`] to drop it, where it knows the word and has a slot for it: he strikes with his fists from then on, and the party with his sword. The
/// slots are kept for it till then. (Shadowheart halted two imps with her two, and Zhalk, sword in hand, had Lae'zel down to a twentieth of her life and Us dead, four times over, 2026-12-28.)
fn disarm(player: &mut Player, who: &str, t: &mut Turn) -> Result<Option<Step>, BridgeError> {
    if t.actions == 0 || !t.knows.as_ref().is_some_and(|knows| knows.contains(&tactics::DROP)) {
        return Ok(None);
    }
    for (holder, spoil, what) in SPOILS {
        if player.bridge.is("IsDead", holder)? {
            continue;
        }
        let Some(item) = player.bridge.item_in_inventory(spoil, holder)? else { continue };
        let Some(cost) = can_cast(player, who, t, tactics::DROP, 0.0)? else { continue };
        if player.bridge.distance(who, holder)?.is_some_and(|d| d <= COMMANDED) && player.bridge.sees(who, holder)? {
            log_info!(LOG, "{who} commands {holder} to drop {what}");
            player.combat.dropped = Some(item);
            cast(player, who, t, tactics::DROP, &cost, holder)?;
            return Ok(Some(Step::Acted(format!("commanded him to drop {what}"))));
        }
        let costs = &player.combat.costs;
        if let Some(knows) = &mut t.knows {
            knows.retain(|spell| *spell == tactics::DROP || costs.of(spell).slot.is_none());
        }
    }
    Ok(None)
}

/// Has `who` pick up a weapon that was dropped at the party's command, where it lies within its walk (`movement` metres): the step, or None where there is none for it.
fn pick_up(player: &mut Player, who: &str, t: &mut Turn, movement: f64) -> Result<Option<Step>, BridgeError> {
    let Some(item) = player.combat.dropped.clone().filter(|_| !same(who, NO_HANDS)) else { return Ok(None) };
    // (Held still, by him or by one of the party, or in nobody's hands.)
    let members = party(player)?;
    let asks: Vec<(&str, &str)> = SPOILS.iter().flat_map(|(holder, spoil, _)| members.iter().map(|m| (*spoil, m.as_str())).chain([(*spoil, *holder)])).collect();
    if player.bridge.items_in_inventories(&asks)?.iter().flatten().any(|held| same(held, &item)) {
        return Ok(None);
    }
    let Some(at) = player.bridge.position(&item)? else { return Ok(None) };
    if !taker(player, who, at, movement)?.is_some_and(|first| same(&first, who)) {
        return Ok(None);
    }
    let d = player.bridge.position(who)?.map_or(f64::INFINITY, |from| flat_distance(from, at));
    if d > AT_HAND {
        return Ok(walk_nearer(player, who, t, &item, at, d, BESIDE_IT, movement)?.then(|| Step::Acted("goes for the weapon dropped".into())));
    }
    if count(player.state.round, AN_OPENING) > TRIES {
        return Ok(None);
    }
    log_info!(LOG, "{who} picks up {item}, which was dropped");
    player.bridge.call("Pickup", &[json!(who), json!(item), json!("bg3bot_take"), json!(1)])?;
    t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: PICKED_UP, charged: None, deed: Deed::Quiet, action: false, at: None });
    Ok(Some(Step::Acted("picked up the weapon dropped".into())))
}

/// Counts `more` tries in the fight now at its `round`; how many there were by now.
fn count(round: i64, more: u32) -> u32 {
    let mut shut = SHUT.lock().unwrap_or_else(PoisonError::into_inner);
    *shut = (round, tried(*shut, round) + more);
    shut.1
}

/// The openings that showed no window: the round of the fight the last was made in, and how many (a fight taken up again from a save starts its rounds over).
static SHUT: Mutex<(i64, u32)> = Mutex::new((0, 0));

/// The openings that count in the fight now at its `round`, of the `shut` ones.
fn tried(shut: (i64, u32), round: i64) -> u32 {
    if round >= shut.0 {
        shut.1
    } else {
        0
    }
}

/// Who of the party takes what lies on a body at `at`: the first of those with hands whose turn runs with something of it left (or is `who`'s) and who gets to it with `movement` metres, the
/// host before the others. (Lae'zel, her guide and Shadowheart shared the turn beside Zhalk's body: each had itself selected to open it, step after step, till the tries were
/// used up, and the sword stayed on him, 2026-12-26.)
fn taker(player: &mut Player, who: &str, at: Pos, movement: f64) -> Result<Option<String>, BridgeError> {
    let host = player.story.host.clone().unwrap_or_default();
    let mut members = party(player)?;
    members.sort_by_key(|member| !same(member, &host));
    for member in members {
        let acts = same(&member, who) || player.state.turns.iter().any(|on| same(on, &member)) && player.combat.turn.iter().find(|(on, _)| same(on, &member)).is_none_or(|(_, t)| t.ready.is_none());
        if !acts || same(&member, NO_HANDS) || player.bridge.hitpoints(&member)?.is_none_or(|hp| hp == 0) {
            continue;
        }
        if player.bridge.position(&member)?.is_some_and(|from| flat_distance(from, at) <= movement + AT_HAND) {
            return Ok(Some(member));
        }
    }
    Ok(None)
}

/// Who of the party's `members` fights best with `item`: the host, or the first of the others, who is a fighter by trade, trained with it and on its feet; the host where nobody is.
fn wielder(player: &Player, members: &[String], host: &str, item: &str) -> Result<(String, bool), BridgeError> {
    let mut first: Vec<&String> = members.iter().collect();
    first.sort_by_key(|member| !same(member, host));
    for member in first {
        let trained = player.bridge.query("IsProficientWith", &[json!(member), json!(item), Value::Null])?.and_then(|a| a.last().and_then(Value::as_i64)) == Some(1);
        // (Not a guide or a guest, who leaves with it.)
        let fights = !tactics::caster(member) && !same(member, NO_HANDS) && !player.bridge.is("IsPartyFollower", member)?;
        if trained && fights && player.bridge.hitpoints(member)?.is_some_and(|hp| hp > 0) {
            return Ok((member.clone(), true));
        }
    }
    Ok((host.to_string(), false))
}

/// Puts a weapon taken off a body in the hands of whoever of the party fights best with it, whoever has it: the step, or None when nobody carries one. (Changing weapons takes a fighter nothing of
/// its turn, and what one hands another in a fight neither. The guide took the blade, struck on with the sword it had, and leaves the party for good as the ship crashes, 2026-12-26. And
/// Shadowheart, who leads the party and is no hand with a greatsword, had it in her pack while Lae'zel struck on with her own, 2026-12-28.)
fn wield(player: &mut Player) -> Result<Option<Step>, BridgeError> {
    let Some(host) = player.story.host.clone() else { return Ok(None) };
    let members = party(player)?;
    for (_, spoil, what) in SPOILS {
        let asks: Vec<(&str, &str)> = members.iter().map(|m| (spoil, m.as_str())).collect();
        let held = player.bridge.items_in_inventories(&asks)?;
        let Some((owner, item)) = members.iter().zip(held).find_map(|(m, item)| item.map(|item| (m, item))) else { continue };
        if player.bridge.query("IsEquipped", &[json!(item), Value::Null])?.and_then(|a| a.last().and_then(Value::as_i64)) == Some(1) {
            continue;
        }
        let (hands, fits) = wielder(player, &members, &host, &item)?;
        let own = same(owner, &hands);
        if own && !fits {
            continue;
        }
        if !own {
            player.bridge.call("ToInventory", &[json!(item), json!(hands), json!(1), json!(0), json!(0)])?;
        }
        if fits {
            player.bridge.call("Equip", &[json!(hands), json!(item), json!(0), json!(0), json!(1)])?;
        }
        log_info!(LOG, "{hands} takes {what} {}", if fits { "in hand" } else { "along" });
        return Ok(Some(Step::Acted(format!("{what} is handed on"))));
    }
    Ok(None)
}

/// Has `who` take what lies on one of [`SPOILS`] on its turn, where it is within its walk (`movement` metres): the step, or None when there is nothing to take.
pub(super) fn take(player: &mut Player, who: &str, t: &mut Turn, movement: f64) -> Result<Option<Step>, BridgeError> {
    if t.blows > 0 || player.state.level.as_deref() != Some(HELM) {
        return Ok(None);
    }
    if let Some(step) = wield(player)? {
        return Ok(Some(step));
    }
    if let Some(step) = disarm(player, who, t)? {
        return Ok(Some(step));
    }
    if let Some(step) = pick_up(player, who, t, movement)? {
        return Ok(Some(step));
    }
    if tried(*SHUT.lock().unwrap_or_else(PoisonError::into_inner), player.state.round) >= TRIES {
        return Ok(None);
    }
    if same(who, NO_HANDS) {
        return Ok(None);
    }
    for (body, spoil, what) in SPOILS {
        let gone = !player.bridge.is("IsDead", body)? || player.bridge.item_in_inventory(spoil, body)?.is_none();
        if gone || !party(player)?.iter().any(|m| same(m, who)) {
            continue;
        }
        let (Some(from), Some(at)) = (player.bridge.position(who)?, player.bridge.position(body)?) else { continue };
        if !taker(player, who, at, movement)?.is_some_and(|first| same(&first, who)) {
            continue;
        }
        let d = flat_distance(from, at);
        if d > AT_HAND {
            if d <= movement + AT_HAND && walk_nearer(player, who, t, body, at, d, BESIDE_IT, movement)? {
                return Ok(Some(Step::Acted(format!("goes to take {what}"))));
            }
            continue;
        }
        // (The window comes up for the member selected alone: Karlach opened the body eight times over with Us selected, and nothing showed, 2026-12-24.)
        if !selected(player, who)? {
            count(player.state.round, 1);
            player.bridge.control(who)?;
            return Ok(Some(Step::Waited(format!("{what}: selecting the one who takes it"))));
        }
        if loot::open_body(player, who, body)? {
            return Ok(Some(Step::Acted(format!("takes {what} off the body"))));
        }
        if player.bridge.item_in_inventory(spoil, body)?.is_none() {
            log_info!(LOG, "{who} has taken {what} off the body");
            continue;
        }
        let tries = count(player.state.round, AN_OPENING);
        log_info!(LOG, "{who}: the body that has {what} on it keeps it ({tries} of {TRIES})");
        return Ok(Some(Step::Acted(format!("asks once more for {what}"))));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_that_shows_no_window_is_let_be_until_the_fight_is_taken_up_again() {
        assert_eq!(tried((0, 0), 6), 0);
        assert!(tried((6, TRIES), 6) >= TRIES && tried((6, TRIES), 9) >= TRIES);
        assert_eq!(tried((6, TRIES), 2), 0, "loaded: the fight is at its beginning, and the body has it again");
    }
}
