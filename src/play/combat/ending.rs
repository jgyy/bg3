//! Ending turns, and finding out whose turn runs when the events do not tell.
//!
//! A turn is ended as a player ends it: by the HUD's End Turn, pressed for the one the game has selected, which is whoever's turn runs. Members who
//! share a turn are ended one after the other once all of them have done what they had to: the game selects the next as one ends, or the bot does.
//! (By the story's own call the game takes a second and a tenth for each of them, by the button seven hundredths: "the end turn per character delay
//! quite long", the user, 2026-12-26.) The story's call is left for who is down and for a turn the button does not end within [`BY_HAND`]. Where the
//! engine does not tell of the shared turn's end a moment later, the members are looked at on the HUD, as a player looks (see [`confirm`] and [`unstall`]).

use std::time::{Duration, Instant};

use serde_json::json;

use super::{ours, paced, party_summons, Turn, LOG};
use crate::bridge::osi::{guid, same};
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::play::{story, Player, Step};
use crate::{log_info, log_warning};

/// How long the game is given to select a member before its turn is ended by the story's call instead (a summon
/// may not be one the player selects).
const SELECT_TIME: Duration = Duration::from_secs(3);
/// How often a member not selected yet is asked for again.
const SELECT_AGAIN: Duration = Duration::from_millis(1200);
/// How long after the game has a member selected the HUD shows that member's End Turn, in the game's time.
const SELECT_SETTLE: Duration = Duration::from_millis(200);
/// How long, on the clock, the HUD is given at the least to show the one selected.
const HUD_FOLLOWS: Duration = Duration::from_millis(120);
/// How long after a press of End Turn that changed nothing it is pressed again. (Three presses in ten were lost, and a second and a half went by after each: "speed up decision
/// making in battle", the user, 2026-12-26.)
const PRESS_AGAIN: Duration = Duration::from_millis(350);
/// How long a member's turn is tried to be ended on the HUD before the story's call ends it.
const BY_HAND: Duration = Duration::from_millis(1500);
/// How long, on the clock, the HUD is given to show a summon's End Turn once the summon is selected. (The game goes on naming its
/// owner, and the HUD shows the owner's turn, ended already, until the summon's is drawn: taken for the summon's, the floating
/// weapon's turn was never ended, and the fight with the necromancer stood for four minutes, 2026-12-15.)
const SUMMON_SHOWN: Duration = Duration::from_millis(1500);
/// How long, on the clock, the HUD is given to show the member looked at (its summon may have been the one selected before).
const LOOK_SETTLE: Duration = Duration::from_millis(200);
/// How many looks at a fight that goes nowhere are in vain before the last save is loaded.
const LOOKS: u32 = 12;
/// Of how many of the game's own characters a turn has run out with nothing done for the game's mind for them all to be taken for dead.
const MINDLESS: usize = 3;
/// How long, on the clock, the HUD is looked at for a turn still running once a summon's was ended by the story's call and all others' are over.
const CALLED: Duration = Duration::from_millis(600);
/// How many looks the summons' turns are ended by the story's call alone, before they are selected and ended on the HUD.
const CALLS: u32 = 2;

/// How long a fight may go without a turn starting or ending, in the game's time, before the bot looks at whose turn
/// the HUD shows (a game loaded in the middle of a party member's turn tells nothing of that turn; an enemy's turn
/// can take a while).
const STALL: Duration = Duration::from_secs(60);

/// Whether the game has `who` selected (under the player's control).
pub(super) fn selected(player: &Player, who: &str) -> Result<bool, BridgeError> {
    Ok(player.bridge.host_character()?.is_some_and(|c| same(&c, who)))
}

/// Whether the fight has gone without a turn starting or ending for [`STALL`] (then the quiet starts over; looked into in vain, it is
/// looked into again sooner).
pub(super) fn stalled(player: &mut Player) -> bool {
    let count = player.state.fight_events;
    match player.combat.quiet {
        Some((c, since)) if c == count => {
            let patience = if player.combat.looks > 0 { STALL / 2 } else { STALL };
            if since.elapsed() > paced(player, patience) {
                player.combat.quiet = Some((count, Instant::now()));
                player.combat.looks += 1;
                return true;
            }
            false
        }
        _ => {
            player.combat.quiet = Some((count, Instant::now()));
            player.combat.looks = 0;
            false
        }
    }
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

/// Ends the turns of the party members whose turns run, once every one of them has nothing more to do (or is down): the members' first, then the
/// party's summons'. The step, or None while somebody still acts.
pub(super) fn end_turns(player: &mut Player, turns: &[String]) -> Result<Option<Step>, BridgeError> {
    call_off(player, turns)?;
    let (mut members, mut summons, mut down) = (Vec::new(), Vec::new(), Vec::new());
    for who in turns {
        if !ours(player, who)? {
            continue;
        }
        let fallen = player.bridge.hitpoints(who)? == Some(0);
        if !fallen && !player.combat.turn.get(who).is_some_and(|t| t.ready.is_some()) {
            return Ok(None);
        }
        if !player.bridge.is("IsPlayer", who)? {
            summons.push(who.clone());
        } else if fallen {
            down.push(who.clone());
        } else {
            members.push(who.clone());
        }
    }
    let mut did = None;
    for who in &down {
        player.combat.turn.remove(who);
        player.bridge.call("EndTurn", &[json!(who)])?;
        did = Some(ended(player, who, " (it is down)", ""));
    }
    // (Whose end was pressed already first: once that is seen to have taken, the one the game has selected next is ended in the same step.)
    let now = player.bridge.host_character()?;
    members.sort_by_key(|who| (player.combat.turn.get(who).is_none_or(|t| t.pressed.is_none()), !now.as_ref().is_some_and(|c| same(c, who))));
    let under_way = player.combat.ending.clone().filter(|who| summons.contains(who));
    for who in members.into_iter().chain(under_way.or_else(|| summons.first().cloned())) {
        let mut t = player.combat.turn.remove(&who).unwrap_or_else(Turn::fresh);
        let why = t.ready.unwrap_or(" (it is down)");
        let (step, over) = finish(player, &who, &mut t, why)?;
        did = step.or(did);
        if !over {
            player.combat.turn.insert(who, t);
            break;
        }
    }
    Ok(did)
}

/// Ends the turns of those of the party's summons that have nothing more to do by the story's call, while the members they share the turn with still act: it takes
/// the game a second, which nobody waits for then. (Ended last, by selecting it, the summon had its owner selected in its place, whose turn, ended already, ran anew:
/// the fight stood for five and a half seconds each round, every round Us fought in, until the ends were looked at again. "No delay between actions", the user, 2026-12-26.)
fn call_off(player: &mut Player, turns: &[String]) -> Result<(), BridgeError> {
    for who in turns {
        if !player.combat.turn.get(who).is_some_and(|t| t.ready.is_some() && t.called.is_none() && !t.unheard) || !ours(player, who)? || player.bridge.is("IsPlayer", who)? {
            continue;
        }
        player.bridge.call("EndTurn", &[json!(who)])?;
        log_info!(LOG, "ended {who}'s turn (a summon's, by the story's call)");
        player.combat.ended.insert(who.clone(), Instant::now());
        player.combat.ended_at.insert(who.clone(), player.state.turn_starts);
        if let Some(t) = player.combat.turn.get_mut(who) {
            t.called = Some(Instant::now());
        }
    }
    Ok(())
}

/// Sees `who`'s turn, a summon's ended by the story's call, out once all others' are over: where the HUD offers End Turn all the same it is pressed, whoever it is for.
/// The step, and whether the turn is over.
fn called_off(player: &mut Player, who: &str, t: &mut Turn, settled: bool) -> Result<(Option<Step>, bool), BridgeError> {
    player.combat.ending = Some(who.to_string());
    let since = t.selected.get_or_insert_with(Instant::now).elapsed();
    match end_turn_offer(player)? {
        EndTurn::Open(id) if settled && since < BY_HAND => {
            if t.pressed.is_none_or(|at| at.elapsed() > PRESS_AGAIN) {
                player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
                t.pressed = Some(Instant::now());
                return Ok((Some(Step::Acted("pressed End Turn".into())), false));
            }
            Ok((Some(Step::Waited("the turn's end: End Turn is pressed".into())), false))
        }
        EndTurn::Ended | EndTurn::Shut if t.pressed.is_none() && since < CALLED => Ok((Some(Step::Waited("the turn's end: the summon's is over".into())), false)),
        EndTurn::Open(_) if since < BY_HAND => Ok((Some(Step::Waited("the turn's end: the summon's is over".into())), false)),
        // (The engine has told of no end: a summon in a fight by itself, its owner out of it, is not heard by the call. Selected, and End Turn pressed, as a player would. "Us" held a fight in
        // the djinni's jungle so for three minutes, its owner off on an errand meanwhile, 2026-12-27.)
        _ if t.asked.is_none() && player.state.running.iter().any(|running| same(running, who)) => {
            log_info!(LOG, "{who}'s turn runs on though it was called off: ended on the HUD");
            // (Called off again at once, it was never got to on the HUD: a deva's turn was called off for two minutes and more, 2026-12-28.)
            (t.called, t.selected, t.pressed, t.unheard) = (None, None, None, true);
            Ok((Some(Step::Waited("the turn's end: the summon's is to be ended on the HUD".into())), false))
        }
        _ => Ok((Some(over(player, who)), true)),
    }
}

/// Who holds the shared turn open and with what, for the log: the first of `turns` that is the party's and not done.
/// (Seconds went by with every member's blow struck and nobody's turn ended, and nothing said of whose deed was waited for.)
pub(super) fn holding(player: &Player, turns: &[String]) -> String {
    for who in turns.iter().filter(|who| player.combat.ours.get(*who).is_some_and(|(is, _)| *is)) {
        let what = match player.combat.turn.get(who) {
            Some(t) if t.ready.is_some() => continue,
            Some(t) => match (&t.doing, &t.closing) {
                (Some(doing), _) => format!("{:?}", doing.deed),
                (None, Some(_)) => "a walk".to_string(),
                (None, None) => "its next deed".to_string(),
            },
            None => "its turn, not taken up yet".to_string(),
        };
        return format!(" ({who}: {what})");
    }
    String::new()
}

/// Goes on ending `who`'s turn as a player ends one: the member selected, if the game has not selected it by itself, and the HUD's End Turn pressed,
/// and pressed again until the press is seen to take (the button is shut for a moment while an action plays out: a press then would be lost, and the
/// fight would wait on a turn nobody ends). The step, and whether the turn is over.
fn finish(player: &mut Player, who: &str, t: &mut Turn, why: &'static str) -> Result<(Option<Step>, bool), BridgeError> {
    let since = *t.ending.get_or_insert_with(Instant::now);
    let summon = !player.bridge.is("IsPlayer", who)?;
    // (The HUD follows a moment after the game has gone on from one just ended.)
    let settled = player.combat.last_end.is_none_or(|at| at.elapsed() >= PRESS_AGAIN);
    if summon {
        // A summon is selected as a member is, but the game goes on naming its owner as the one under control: so it is ended once the party's members
        // whose turns run have ended theirs. End Turn, where the HUD offers it then, is the summon's whoever is named.
        for other in player.state.turns.clone() {
            if other != who && player.bridge.is("IsPlayer", &other)? {
                // (Nothing to do for the summon meanwhile: the others go on with their turns.)
                t.ending = None;
                return Ok((None, false));
            }
        }
        if t.called.is_some() {
            return called_off(player, who, t, settled);
        }
        player.combat.ending = Some(who.to_string());
        if t.asked.is_none() && !(settled && matches!(end_turn_offer(player)?, EndTurn::Open(_))) {
            t.asked = Some(Instant::now());
            t.selected = Some(Instant::now());
            player.bridge.control(who)?;
        }
    } else {
        let selected = selected(player, who)?;
        if !selected && t.pressed.is_some() {
            // (The game went on to another of those who share the turn: the press ended this one's.)
            return Ok((Some(over(player, who)), true));
        }
        if since.elapsed() >= BY_HAND {
            // (Ended by the story's call instead: the fight would wait on a turn nobody ends.)
            player.bridge.call("EndTurn", &[json!(who)])?;
            return Ok((Some(ended(player, who, why, " (by the story's call: End Turn did not take)")), true));
        }
        player.combat.ending = Some(who.to_string());
        if !selected {
            t.selected = None;
            if t.asked.is_none_or(|at| at.elapsed() > SELECT_AGAIN) {
                t.asked = Some(Instant::now());
                player.bridge.control(who)?;
            }
            return Ok((Some(Step::Waited("the turn's end: selecting the member".into())), false));
        }
    }
    // (One the game had selected all along is on the HUD already.)
    let shown = t.asked.is_none() && settled && t.selected.is_none();
    if t.selected.get_or_insert_with(Instant::now).elapsed() < paced(player, SELECT_SETTLE).max(HUD_FOLLOWS) && !shown {
        return Ok((Some(Step::Waited("the turn's end: the member is selected".into())), false));
    }
    match end_turn_offer(player)? {
        EndTurn::Open(id) if t.pressed.is_none_or(|at| at.elapsed() > PRESS_AGAIN) => {
            player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
            if t.pressed.replace(Instant::now()).is_none() {
                log_info!(LOG, "ended {who}'s turn{why}");
                note(player, who);
            }
            Ok((Some(Step::Acted("pressed End Turn".into())), false))
        }
        EndTurn::Open(_) => Ok((Some(Step::Waited("the turn's end: End Turn is pressed".into())), false)),
        // (Shut after a press: the turn went on to the next. Shut without one: busy, or no turn of its runs.)
        EndTurn::Ended | EndTurn::Shut if t.pressed.is_some() => Ok((Some(over(player, who)), true)),
        EndTurn::Ended | EndTurn::Shut if summon => {
            if t.selected.is_some_and(|at| at.elapsed() < SUMMON_SHOWN) {
                return Ok((Some(Step::Waited("the turn's end: the HUD still shows the summon's owner".into())), false));
            }
            player.bridge.call("EndTurn", &[json!(who)])?;
            Ok((Some(ended(player, who, why, " (by the story's call: the HUD does not show it)")), true))
        }
        EndTurn::Ended => Ok((Some(ended(player, who, why, "")), true)),
        EndTurn::Shut => Ok((Some(Step::Waited("the turn's end: the HUD is busy".into())), false)),
    }
}

/// Notes `who`'s turn as ended, for the looks that follow.
fn note(player: &mut Player, who: &str) {
    player.combat.ended.insert(who.to_string(), Instant::now());
    player.combat.last_end = Some(Instant::now());
    player.combat.ended_at.insert(who.to_string(), player.state.turn_starts);
}

/// Takes `who`'s turn, ended, as over: the engine says when the next turn starts.
fn over(player: &mut Player, who: &str) -> Step {
    player.combat.ending = None;
    player.state.turns.remove(who);
    Step::Acted("ended a turn".into())
}

/// Notes `who`'s turn as ended and takes it as over.
fn ended(player: &mut Player, who: &str, why: &str, how: &str) -> Step {
    log_info!(LOG, "ended {who}'s turn{why}{how}");
    note(player, who);
    over(player, who)
}

/// A fight that goes nowhere: whose turn runs is asked of the HUD, as a player looks. Each party member in the fight
/// is selected in turn; one the HUD offers End Turn for has a turn running that the events did not tell of (a game
/// loaded mid-turn) or that did not end when the bot ended it. A member who has had its turn has it ended again; one
/// who has not plays it. Nobody acts whose turn it is not (the story's calls would let it). The party's summons, which
/// the player may not select, have their turns ended by the story's call (nothing happens when it is not their turn).
pub(super) fn unstall(player: &mut Player) -> Result<(), BridgeError> {
    let looks = player.combat.looks;
    if player.state.held_still(STALL) {
        // (Nobody's turn runs in a fight the story holds still, and no press of the bot's goes on with it.)
        log_info!(LOG, "the story holds the fight still, and nothing it waits for comes: loading the last save");
        (player.combat.looks, player.state.paused, player.reload) = (0, None, true);
        return Ok(());
    }
    // (The game's own mind for its characters dead: turn after turn of theirs ran out with nothing done, and the one of the brain's helper, which never runs out, stood for good, 2026-12-26.)
    let idle = player.state.stuck.len();
    if looks > 1 && idle >= MINDLESS {
        log_warning!(LOG, "{idle} of the game's own let their turns run out with nothing done, and the fight stands: loading the last save");
        (player.combat.looks, player.reload) = (0, true);
        return Ok(());
    }
    if looks > LOOKS {
        log_info!(LOG, "the fight goes nowhere, looked into {LOOKS} times: loading the last save");
        player.combat.looks = 0;
        player.reload = true;
        return Ok(());
    }
    if looks > 1 && !player.combat.ended_at.is_empty() {
        // (Pressed again and nothing came of it: every turn of the party's that is over is ended by the story's call, the summons'
        // first, whose owners' ends wait on theirs.)
        log_info!(LOG, "the fight still stands: ending the party's turns by the story's call (look {looks} of {LOOKS})");
        let summons = party_summons(player)?;
        let members: Vec<String> = story::party(player)?.iter().map(|m| guid(m).to_string()).filter(|m| had_its_turn(player, m)).collect();
        for who in summons.iter().chain(&members) {
            player.bridge.call("EndTurn", &[json!(who)])?;
        }
        if looks.is_multiple_of(2) {
            return Ok(());
        }
    }
    log_info!(LOG, "no turn started or ended for a while: looking at whose turn the HUD shows");
    for m in story::party(player)? {
        if !player.bridge.is("IsInCombat", &m)? {
            continue;
        }
        look(player, guid(&m))?;
    }
    for s in party_summons(player)? {
        player.bridge.call("EndTurn", &[json!(s)])?;
        // (The story's call did not end it, look after look: its turn is ended as a player ends it. The HUD offers End Turn only to one whose turn runs; the owner's, shown
        // while the summon is not, is ended already.)
        if looks > CALLS || player.state.running.iter().any(|running| same(running, &s)) {
            player.bridge.control(&s)?;
            std::thread::sleep(SUMMON_SHOWN);
            if press_end_turn(player)? {
                log_info!(LOG, "{s}'s turn had not ended: ended on the HUD");
            }
        }
    }
    Ok(())
}

/// How long a press of End Turn is given to be seen to take before anybody else is selected.
const TAKES: Duration = Duration::from_millis(900);

/// Whether the press of End Turn just made for `member` is seen to take: the game goes on to another, or the HUD offers that
/// member no End Turn any more. (Nobody else is selected before: the next member was selected a hundredth of a second after
/// the press, the game heard of that first, and the press was lost: look after look, a fight stood for 49 s, 2026-12-15.)
fn took(player: &mut Player, member: &str) -> Result<bool, BridgeError> {
    let pressed = Instant::now();
    let mut again = false;
    while pressed.elapsed() < TAKES {
        std::thread::sleep(Duration::from_millis(40));
        if !selected(player, member)? || !matches!(end_turn_offer(player)?, EndTurn::Open(_)) {
            return Ok(true);
        }
        if !again && pressed.elapsed() > TAKES / 2 {
            again = press_end_turn(player)?;
        }
    }
    Ok(false)
}

/// Selects `member` and looks at what the HUD offers it: a turn the bot ended that had not ended is ended again, and
/// one the events did not tell of is the bot's to play.
fn look(player: &mut Player, member: &str) -> Result<(), BridgeError> {
    player.bridge.control(member)?;
    let asked = Instant::now();
    while !selected(player, member)? && asked.elapsed() < SELECT_TIME {
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(paced(player, SELECT_SETTLE).max(LOOK_SETTLE));
    if !selected(player, member)? {
        return Ok(());
    }
    if had_its_turn(player, member) {
        if press_end_turn(player)? {
            log_info!(LOG, "{member}'s turn had not ended: ended again{}", if took(player, member)? { "" } else { ", and the press did not take" });
        }
    } else if Screen::new(player.bridge.ui()?).named("EndTurnButton").is_some_and(|b| b.enabled == Some(true)) {
        log_info!(LOG, "the HUD shows {member}'s turn");
        player.state.turns.insert(member.to_string());
    }
    Ok(())
}

/// How long after the last end the engine is given to say the shared turn has ended, in the game's time.
const CONFIRM: Duration = Duration::from_secs(4);

/// The engine says nothing of one member's turn ending, only of the shared turn's once all have ended theirs: where
/// it has not a moment after the last end, a press was lost (the button shut that instant), and the members whose
/// ends the engine has not told of are looked at again, each once. Whether any was.
pub(super) fn confirm(player: &mut Player) -> Result<bool, BridgeError> {
    if player.combat.last_end.is_none_or(|t| t.elapsed() < paced(player, CONFIRM)) {
        return Ok(false);
    }
    player.combat.last_end = None;
    let awaiting: Vec<String> = player.combat.ended_at.keys().filter(|m| had_its_turn(player, m) && !player.state.ended_turns.contains(guid(m))).cloned().collect();
    let mut looked = false;
    for member in awaiting {
        if player.bridge.is("IsPlayer", &member)? {
            look(player, &member)?;
            looked = true;
        } else {
            player.bridge.call("EndTurn", &[json!(member)])?;
        }
    }
    Ok(looked)
}

/// Whether `who` has had its turn: the bot ended it, and no turn started since.
pub(super) fn had_its_turn(player: &Player, who: &str) -> bool {
    player.combat.ended_at.get(who) == Some(&player.state.turn_starts)
}
