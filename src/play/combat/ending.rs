//! Ending a turn, as a player ends one, and finding out whose turn runs when the events do not tell.
//!
//! A turn is ended by selecting its member and pressing the HUD's End Turn. The game takes a moment to select a
//! member, and a key pressed at once would end (or take back the end of) the turn of whoever was selected before;
//! the button is shut for a moment while an action plays out, and a press then is lost. So the member is selected,
//! the game is seen to have it selected, the button is pressed once it is open, and the HUD is seen to show the turn
//! ended. One turn is ended at a time.

use std::time::{Duration, Instant};

use serde_json::json;

use super::{paced, party_summons, Turn, LOG, STALL};
use crate::bridge::osi::{guid, same};
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{story, Player, Step};

/// How long the game is given to select a member before its turn is ended by the story's call instead (a summon
/// may not be one the player selects).
const SELECT_TIME: Duration = Duration::from_secs(3);
/// How often a member not selected yet is asked for again.
const SELECT_AGAIN: Duration = Duration::from_millis(1200);
/// How long after the game has a member selected the HUD shows that member's End Turn, in the game's time.
const SELECT_SETTLE: Duration = Duration::from_millis(800);
/// How long after a press of End Turn that changed nothing it is pressed again.
const PRESS_AGAIN: Duration = Duration::from_millis(1500);
/// How long the HUD may offer a selected member no End Turn before the member is taken to have no turn to end.
const END_PATIENCE: Duration = Duration::from_secs(6);
/// Whether the game has `who` selected (under the player's control).
pub(super) fn selected(player: &Player, who: &str) -> Result<bool, BridgeError> {
    Ok(player.bridge.host_character()?.is_some_and(|c| same(&c, who)))
}

/// What the HUD offers the member selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EndTurn {
    /// End Turn can be pressed (its button's id): the member's turn runs
    Open(i64),
    /// the member has ended its turn (it could take that back while the others it shares the turn with go on)
    Ended,
    /// neither: no turn of the member's runs, or the HUD is busy (an action playing out)
    Shut,
}

/// What the HUD offers the member selected now.
fn end_turn_offer(player: &Player) -> Result<EndTurn, BridgeError> {
    let screen = Screen::new(player.bridge.ui()?);
    if let Some(button) = screen.named("EndTurnButton").filter(|b| b.enabled == Some(true)) {
        return Ok(EndTurn::Open(button.id));
    }
    Ok(if screen.named("CancelEndTurnButton").is_some() { EndTurn::Ended } else { EndTurn::Shut })
}

/// Presses the HUD's End Turn for the member selected, if it has a turn to end; whether it was pressed.
fn press_end_turn(player: &Player) -> Result<bool, BridgeError> {
    let EndTurn::Open(id) = end_turn_offer(player)? else { return Ok(false) };
    player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
    Ok(true)
}

/// Goes on ending `who`'s turn as a player ends one: the member selected, then, once the game has it selected, the
/// HUD's End Turn pressed, and pressed again until the HUD shows the turn ended (the button is shut for a moment
/// while an action plays out: a press then would be lost, and the fight would wait on a turn nobody ends). The step,
/// and whether the turn is over.
pub(super) fn finish(player: &mut Player, who: &str, t: &mut Turn, why: &'static str) -> Result<(Option<Step>, bool), BridgeError> {
    // One turn is ended at a time: each end needs its member selected for a moment.
    if player.combat.ending.as_deref().is_some_and(|other| other != who) {
        return Ok((None, false));
    }
    let (since, why) = *t.ending.get_or_insert((Instant::now(), why));
    let summon = !player.bridge.is("IsPlayer", who)?;
    if summon {
        // A summon is selected as a member is, but the game goes on naming its owner as the one under control: so
        // it is selected once the party's members whose turn runs have ended theirs (a press that found the owner
        // selected would end the owner's turn), and End Turn pressed a moment later.
        for other in player.state.turns.clone() {
            if other != who && player.bridge.is("IsPlayer", &other)? {
                // (Nothing to do for the summon meanwhile: the others go on with their turns.)
                t.ending = None;
                return Ok((None, false));
            }
        }
        player.combat.ending = Some(who.to_string());
        if t.asked.is_none() {
            t.asked = Some(Instant::now());
            t.selected = Some(Instant::now());
            player.bridge.control(who)?;
        }
    } else if !selected(player, who)? {
        player.combat.ending = Some(who.to_string());
        if since.elapsed() < SELECT_TIME {
            t.selected = None;
            if t.asked.is_none_or(|at| at.elapsed() > SELECT_AGAIN) {
                t.asked = Some(Instant::now());
                player.bridge.control(who)?;
            }
            return Ok((Some(Step::Waited("the turn's end: selecting the member".into())), false));
        }
        // (Ended by the story's call instead: the fight would wait on a turn nobody can end.)
        player.bridge.call("EndTurn", &[json!(who)])?;
        return Ok((Some(ended(player, who, why, " (the game does not select it)")), true));
    }
    player.combat.ending = Some(who.to_string());
    if t.selected.get_or_insert_with(Instant::now).elapsed() < paced(player, SELECT_SETTLE * if summon { 3 } else { 1 }) {
        return Ok((Some(Step::Waited("the turn's end: the member is selected".into())), false));
    }
    match end_turn_offer(player)? {
        EndTurn::Open(id) if t.pressed.is_none_or(|at| at.elapsed() > PRESS_AGAIN) => {
            t.pressed = Some(Instant::now());
            player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
            Ok((Some(Step::Acted("pressed End Turn".into())), false))
        }
        EndTurn::Open(_) => Ok((Some(Step::Waited("the turn's end: End Turn is pressed".into())), false)),
        EndTurn::Ended => Ok((Some(ended(player, who, why, "")), true)),
        // (Shut after a press: the turn went on to the next. Shut without one: busy, or no turn of its runs.)
        EndTurn::Shut if t.pressed.is_some() => Ok((Some(ended(player, who, why, "")), true)),
        EndTurn::Shut if since.elapsed() < END_PATIENCE => Ok((Some(Step::Waited("the turn's end: the HUD is busy".into())), false)),
        EndTurn::Shut => Ok((Some(ended(player, who, why, " (the HUD had no turn of its to end)")), true)),
    }
}

/// Notes `who`'s turn as ended.
fn ended(player: &mut Player, who: &str, why: &str, how: &str) -> Step {
    player.combat.ended.insert(who.to_string(), Instant::now());
    player.combat.ended_at.insert(who.to_string(), player.state.turn_starts);
    player.combat.ending = None;
    // The engine says when the next turn starts; until then this one is taken as over.
    player.state.turns.remove(who);
    log_info!(LOG, "ended {who}'s turn{why}{how}");
    Step::Acted("ended a turn".into())
}

/// A fight that goes nowhere: whose turn runs is asked of the HUD, as a player looks. Each party member in the fight
/// is selected in turn; one the HUD offers End Turn for has a turn running that the events did not tell of (a game
/// loaded mid-turn) or that did not end when the bot ended it. A member who has had its turn has it ended again; one
/// who has not plays it. Nobody acts whose turn it is not (the story's calls would let it). The party's summons, which
/// the player may not select, have their turns ended by the story's call (nothing happens when it is not their turn).
pub(super) fn unstall(player: &mut Player) -> Result<(), BridgeError> {
    log_info!(LOG, "no turn started or ended for {} s: looking at whose turn the HUD shows", paced(player, STALL).as_secs());
    for m in story::party(player)? {
        if !player.bridge.is("IsInCombat", &m)? {
            continue;
        }
        let m = guid(&m).to_string();
        player.bridge.control(&m)?;
        let asked = Instant::now();
        while !selected(player, &m)? && asked.elapsed() < SELECT_TIME {
            std::thread::sleep(Duration::from_millis(100));
        }
        std::thread::sleep(paced(player, SELECT_SETTLE));
        if !selected(player, &m)? {
            continue;
        }
        if had_its_turn(player, &m) {
            if press_end_turn(player)? {
                log_info!(LOG, "{m}'s turn had not ended: ended again");
            }
        } else if Screen::new(player.bridge.ui()?).named("EndTurnButton").is_some_and(|b| b.enabled == Some(true)) {
            log_info!(LOG, "the HUD shows {m}'s turn");
            player.state.turns.insert(m);
        }
    }
    for s in party_summons(player)? {
        player.bridge.call("EndTurn", &[json!(s)])?;
    }
    Ok(())
}

/// Whether `who` has had its turn: the bot ended it, and no turn started since.
pub(super) fn had_its_turn(player: &Player, who: &str) -> bool {
    player.combat.ended_at.get(who) == Some(&player.state.turn_starts)
}
