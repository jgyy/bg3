//! The man under the beam in the burning inn (Benryn, `Act1_PLA_TavernInvestigation_Surroundings.txt`): five hit points in all, in a room set on fire as its first
//! door gives way. He is got to through the door just broken down, by the last steps the map knows nothing of, and spoken to; where no talk comes of it (who
//! burns, or stands in fire, has none with him) the beam itself is struck to pieces.

use std::time::Duration;

use super::super::{Goal, Objective, LOG};
use super::blows;
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{Player, Step};

/// The man, the beam over him, the door he lies behind, and the spot beside him inside it: measured in the game, 2026-12-23, the only ground between the two.
const UNDER: (&str, &str, &str, Pos) =
    (crate::play::story::walkthrough::BENRYN, "S_PLA_StuckHalfElfRubble_f67f111e-160e-4050-ba9e-a16d034f7434", crate::play::story::walkthrough::INN_DOOR, [-83.6, 43.0, 614.2]);
/// How far off the spot the last steps are walked from, and how near it one stands beside him, in metres. (The fire that bursts out of the broken door throws whoever stands before it back: from
/// seven metres and a little the map's way was taken, 111 m round through the house, and he was dead before its end, 2026-12-28.)
const STEPS: (f64, f64) = (15.0, 0.9);
/// How much higher or lower than he one may stand for that, in metres: the yard under his window is no way in.
const LEVEL: f64 = 2.5;
/// How long a talk asked for is given to begin.
const BEGINS: Duration = Duration::from_millis(2500);
/// What tells that he is free: the flag the talk sets on him as the beam is lifted, and the status he bears for as long as he lies under it.
const FREE: (&str, &str) = ("PLA_StuckHalfElf_Event_Free_48093e85-4d7d-2ded-75f4-a29560e39f5c", "PLA_PINNEDUNDERBEAM");

/// The errand this is for.
const FREES: &str = "free Benryn from the beam in the burning inn";

/// The next step of `who` to free him, once the door before him is down and `who` stands before it; None for any other talk, or from elsewhere. (The map
/// shows the doorway shut and led the party a hundred metres round, then stood it before the open door for ten seconds, four metres from him, while he
/// burned.)
pub(in crate::play::story) fn step(player: &mut Player, o: &Objective, who: &str, npc: &str) -> Result<Option<Step>, BridgeError> {
    let (man, beam, door, spot) = UNDER;
    // (Any other word with him is a talk like others: with his wife's ring to give him the host stood by him for half a minute, waiting for him to get up, and gave it up, 2026-12-29.)
    if o.name != FREES || !same(npc, man) || !player.bridge.is("IsDestroyed", door)? {
        return Ok(None);
    }
    let Some(at) = player.bridge.position(who)? else { return Ok(None) };
    let off = flat_distance(at, spot);
    if off > STEPS.0 || (at[1] - spot[1]).abs() > LEVEL {
        return Ok(None);
    }
    if player.state.in_dialog() {
        return Ok(Some(Step::Waited(format!("{}: the talk is on", o.name))));
    }
    // (Free, he is let get up and go: nothing is struck, shot or asked where he lay. The beam goes a moment after the talk that lifts it, and the party shot at it all the same, twice over:
    // Astarion's arrow and then Shadowheart's fire bolt killed him as he got to his feet, 2026-12-28.)
    if player.bridge.flag(FREE.0, man)? || player.bridge.is("IsDestroyed", beam)? || !player.bridge.has_status(man, FREE.1)? {
        return Ok(Some(Step::Waited(format!("{}: he is free, and gets up", o.name))));
    }
    // (Its walk on the map is over: it ends before the door, and called the host back from beyond it.)
    player.travel.walk = None;
    let asked = player.story.asked_to_talk;
    if off > STEPS.1 && asked.is_none_or(|t| t.elapsed() > BEGINS * 2) {
        log_info!(LOG, "{}: {who} goes in to him, {off:.1} m", o.name);
        player.bridge.move_to(who, spot, "Run", "bg3bot_inside")?;
        player.story.asked_to_talk = None;
        if player.bridge.distance(who, npc)?.is_some_and(|d| d > crate::play::story::TALK_NEAR) {
            return Ok(Some(Step::Acted(format!("{}: going in", o.name))));
        }
    }
    if asked.is_some_and(|t| t.elapsed() < BEGINS) {
        return Ok(Some(Step::Waited(format!("{}: asked to talk", o.name))));
    }
    // (Every other try is the beam's: a talk that did not begin is asked for again, in case the fire on them is out by then.)
    let times = if player.story.talks.0 == o.name { player.story.talks.1 } else { 0 };
    player.story.talks = (o.name, times + 1);
    if times % 2 == 1 && blows::round(player, who, beam, o.name)? {
        return Ok(Some(Step::Acted(format!("{}: the beam struck", o.name))));
    }
    log_info!(LOG, "{}: talking to {npc}", o.name);
    player.story.asked_to_talk = Some(std::time::Instant::now());
    player.bridge.talk(npc, who)?;
    Ok(Some(Step::Acted(o.name.to_string())))
}

/// How near the spot inside one stands there still, and where the map's own ground begins before the door.
const OUT: (f64, Pos) = (1.6, [-82.25, 43.55, 611.75]);

/// The step of `who` back out to the ground the map knows, for whatever comes after him: from the spot inside it shows no way on at all. (The host stood
/// there for half a minute, and the counsellor's door was given up twice over for it, 2026-12-23.)
pub(in crate::play::story) fn back_out(player: &mut Player, who: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    if o.level != "WLD_Main_A" || o.goal == Goal::Talk(UNDER.0) || player.state.in_combat() || player.state.in_dialog() {
        return Ok(None);
    }
    let Some(at) = player.bridge.position(who)?.filter(|at| flat_distance(*at, UNDER.3) <= OUT.0 && (at[1] - UNDER.3[1]).abs() <= OUT.0) else { return Ok(None) };
    log_info!(LOG, "{}: {who} comes out again from the room of the beam, {:.1} m", o.name, flat_distance(at, OUT.1));
    player.travel.walk = None;
    player.bridge.move_to(who, OUT.1, "Run", "bg3bot_outside")?;
    Ok(Some(Step::Acted(format!("{}: out of the room of the beam", o.name))))
}
