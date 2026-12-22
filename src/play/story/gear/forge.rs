//! The Adamantine Forge of Grymforge, worked by hand as a player works it: a mould and a mithral ore set into it by the game's Insert
//! window, its platform let down by the hammer's lever, the lava let in, its guardian Grym beaten without the hammer ("A Grym Fate"), and
//! the hammer brought down on what was cast ("Forged in Blood and Fire").
//!
//! (`Act1_UND_AdamantineForge.txt`. The forge stands on a platform the level's map has no ground of: it is walked onto as the engine walks.)

use std::time::{Duration, Instant};

use serde_json::json;

use super::lay::kind_held;
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::ui::{Node, Screen};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::story::walkthrough::Objective;
use crate::play::story::{party, travel};
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.forge");

/// Something the forge takes.
struct Socket {
    /// what of it holds the thing
    of: &'static str,
    /// the thing's kind, a part of its template's name
    kind: &'static str,
    /// the story's flag that it is in
    flag: &'static str,
}

/// Nobody, whom the story's own flags are set on.
const NOBODY: &str = "NULL_00000000-0000-0000-0000-000000000000";
/// The mould's chamber, then the crucible.
const SOCKETS: [Socket; 2] = [
    Socket { of: "S_UND_AdamantineForge_Mold_fec43f04-0e01-433f-95b3-653854d78eff", kind: "AdamantineForge_Mace", flag: "UND_AdamantineForge_State_InsertedKey_1cb67760-bf35-4999-a717-323a47ba6e12" },
    Socket { of: "S_UND_AdamantineForge_Forge_7a42a62c-0352-4f94-bf72-b3809cc83a1d", kind: "Ore_Mithral", flag: "UND_AdamantineForge_State_MithralMolten_778a4084-d401-4faf-8d62-4bae36a47354" },
];
/// The lever of the hammer, on the platform; the forge filled, it lets the platform down first.
const HAMMER: &str = "S_UND_AdamantineForge_Lever_21e51504-13c0-49c2-93aa-dbc113503297";
/// The valve that lets the lava in, on the floor below, and wakes Grym at its first turn.
pub(crate) const VALVE: &str = "S_UND_AdamantineForge_LavaValve_1e41fc87-86c8-415c-8090-2b79230f4ce6";
/// Grym, the forge's guardian.
pub(crate) const GRYM: &str = "S_UND_KethericCity_AdamantineGolem_2a5997fc-5f2a-4a13-b309-bed16da3b255";
/// The story's flag that Grym was called.
const CALLED: &str = "UND_AdamantineForge_State_GolemSpawned_15052ed5-27d1-497c-bb70-bf19512f4943";
/// The story's flag that something was cast.
const CAST: &str = "UND_AdamantineForge_State_HaveCrafted_2c8b9abc-a25e-fa36-c97d-1b26c5ecb8f0";
/// Whoever stands on the platform.
const ON_PLATFORM: &str = "S_UND_AdamantineForge_OnPlatform_15a707a4-30b1-4c09-950d-203b8a0276cf";
/// The height under which the hammer's lever is with the platform down, in metres (up it hangs at -6.5).
const DOWN: f64 = -12.0;
/// The last of the ground the level's map has on the way to the forge, at the head of the stair onto its platform.
const SHORE: Pos = [-565.0, -5.6, 239.0];
/// How near the forge the engine's own walking takes over from the map's, and how near a part of it is worked from, in metres.
const NEAR: (f64, f64) = (17.0, 3.2);
/// How long a part of the forge is given to do what it was worked for before it is worked again (the platform takes a dozen seconds).
const TAKES: Duration = Duration::from_secs(16);
/// How long the platform's fall or a scene is waited for the others to be on it.
const ABOARD: Duration = Duration::from_secs(20);
/// How many times one part of the forge is worked before it is given up.
const WORKED_MOST: u32 = 6;
/// How long a window or a thing in it is waited for.
const SHOWN: Duration = Duration::from_millis(4000);
/// The game's window that sets one thing into another.
const WINDOW: &str = "Insert";
/// How long the game takes to set the one into the other, once the window's button is pressed.
const SETS: Duration = Duration::from_millis(2500);

/// What is known of the forge.
#[derive(Debug, Clone, Default)]
pub(crate) struct Forge {
    /// the part worked last, and when
    worked: Option<(&'static str, Instant)>,
    /// how many times each part was worked
    times: std::collections::HashMap<&'static str, u32>,
    /// since when the others are waited for on the platform
    aboard: Option<Instant>,
}

/// Works the forge for the objective, one thing at a time, from what the story says of it.
pub(crate) fn work(player: &mut Player, who: &str, o: &Objective) -> Result<Step, BridgeError> {
    if let Some((what, at)) = player.story.gear.forge.worked {
        let moved = what != HAMMER || at.elapsed() < Duration::from_secs(3) || !level_is_down(player)?;
        if at.elapsed() < TAKES && moved && what != SOCKETS[0].of && what != SOCKETS[1].of {
            return Ok(Step::Waited(format!("{}: {what} does its work", o.name)));
        }
    }
    // (Its flags of what is in it are cleared with the casting.)
    if player.bridge.flag(CAST, NOBODY)? {
        return Ok(Step::Waited(format!("{}: something is cast: Steam's word of it is on its way", o.name)));
    }
    for socket in &SOCKETS {
        if !player.bridge.flag(socket.flag, NOBODY)? {
            return set(player, who, o, socket);
        }
    }
    if player.story.saved_for != Some(HAMMER) && !player.bridge.flag(CALLED, NOBODY)? {
        player.story.saved_for = Some(HAMMER);
        log_info!(LOG, "{}: the forge is filled: saving the game", o.name);
        player.save()?;
    }
    if !level_is_down(player)? {
        // (Nobody is left above: the platform is the only way down.)
        if let Some(step) = aboard(player, who, o)? {
            return Ok(step);
        }
        return pull(player, who, o, HAMMER);
    }
    if !player.bridge.flag(CALLED, NOBODY)? {
        return pull(player, who, o, VALVE);
    }
    if !player.bridge.is("IsDead", GRYM)? {
        // (The fight is the fighters'; between its end and the next turn nothing is worked.)
        return Ok(Step::Waited(format!("{}: Grym stands", o.name)));
    }
    pull(player, who, o, HAMMER)
}

/// Whether the platform is down.
fn level_is_down(player: &Player) -> Result<bool, BridgeError> {
    Ok(player.bridge.position(HAMMER)?.is_some_and(|at| at[1] < DOWN))
}

/// Calls the others onto the platform before it goes down; None once they are on it, or were waited for long enough.
fn aboard(player: &mut Player, who: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    let mut ashore = Vec::new();
    for member in party(player)? {
        let on = player.bridge.query("IsInTrigger", &[json!(member), json!(ON_PLATFORM), serde_json::Value::Null])?;
        if on.and_then(|a| a.get(2).and_then(serde_json::Value::as_i64)) != Some(1) {
            ashore.push(member);
        }
    }
    let since = *player.story.gear.forge.aboard.get_or_insert_with(Instant::now);
    if ashore.is_empty() || since.elapsed() > ABOARD {
        return Ok(None);
    }
    let Some(crucible) = player.bridge.position(SOCKETS[1].of)? else { return Ok(None) };
    for (i, member) in ashore.iter().enumerate() {
        let to = [crucible[0] - 3.0 + 2.0 * i as f64, crucible[1] + 0.5, crucible[2] + 4.0];
        player.bridge.move_to(member, to, "Run", "bg3bot_forge")?;
    }
    let _ = who;
    Ok(Some(Step::Waited(format!("{}: {} of the party still to come onto the platform", o.name, ashore.len()))))
}

/// Walks `who` up to `part` of the forge: by the map as far as it leads, and on as the engine walks. Whether they stand by it.
fn come(player: &mut Player, who: &str, o: &Objective, part: &str) -> Result<bool, BridgeError> {
    let (Some(at), Some(here)) = (player.bridge.position(part)?, player.bridge.position(who)?) else { return Ok(false) };
    if flat_distance(here, at) <= NEAR.1 && (here[1] - at[1]).abs() < 4.0 {
        return Ok(true);
    }
    // (Below, by the valve, it is all the engine's ground, up to as far as one order goes.)
    let below = here[1] < DOWN && at[1] < DOWN && flat_distance(here, at) < travel::MAX_ORDER;
    if !below && flat_distance(here, at) > NEAR.0 && flat_distance(here, SHORE) > 2.0 {
        // (To the last of the map's ground, not to the forge itself: no way with a drop in it is taken that ends this far short.)
        travel::walking(player, who)?;
        if crate::play::story::chart::hop(player, who, here, SHORE, part, o.name)? != Some(true) && flat_distance(here, SHORE) < travel::HOP {
            travel::walk_to(player, who, SHORE, "bg3bot_forge")?;
        }
        return Ok(false);
    }
    let spot = valid_by(player, who, at, here)?;
    player.bridge.move_to(who, spot, "Run", "bg3bot_forge")?;
    Ok(false)
}

/// Where `who`, coming from `here`, can stand by a part of the forge at `at`: the engine's own ground about it.
fn valid_by(player: &Player, who: &str, at: Pos, here: Pos) -> Result<Pos, BridgeError> {
    let away = flat_distance(here, at).max(0.1);
    let side = [at[0] + (here[0] - at[0]) / away * 2.0, at[1], at[2] + (here[2] - at[2]) / away * 2.0];
    let asked = player
        .bridge
        .query("FindValidPosition", &[json!(side[0]), json!(side[1]), json!(side[2]), json!(2.0), json!(who), json!(1), serde_json::Value::Null, serde_json::Value::Null, serde_json::Value::Null])?;
    let found = asked.and_then(|a| Some([a.get(6)?.as_f64()?, a.get(7)?.as_f64()?, a.get(8)?.as_f64()?]));
    Ok(found.unwrap_or(side))
}

/// Has `who` come up to `part` and work it.
fn pull(player: &mut Player, who: &str, o: &Objective, part: &'static str) -> Result<Step, BridgeError> {
    if !come(player, who, o, part)? {
        return Ok(Step::Acted(format!("{}: on the way to {part}", o.name)));
    }
    let times = player.story.gear.forge.times.entry(part).or_default();
    *times += 1;
    log_info!(LOG, "{}: {who} works {part} (time {times})", o.name);
    if *times > WORKED_MOST {
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    }
    player.bridge.use_item(who, part, "bg3bot_forge")?;
    player.story.gear.forge.worked = Some((part, Instant::now()));
    Ok(Step::Acted(format!("{}: {part} worked", o.name)))
}

/// Sets what `socket` takes into it by the game's Insert window: the window opened by using the socket, the thing dragged from the
/// party's packs onto the window's free place, and the window's button pressed.
fn set(player: &mut Player, who: &str, o: &Objective, socket: &Socket) -> Result<Step, BridgeError> {
    let Some(thing) = kind_held(player, socket.kind)? else {
        log_info!(LOG, "{}: nobody has a {} for the forge: given up", o.name, socket.kind);
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    };
    if !come(player, who, o, socket.of)? {
        return Ok(Step::Acted(format!("{}: on the way to {}", o.name, socket.of)));
    }
    if player.story.saved_for != Some(socket.kind) {
        player.story.saved_for = Some(socket.kind);
        log_info!(LOG, "{}: saving the game by the forge", o.name);
        player.save()?;
        return Ok(Step::Acted(format!("{}: saved by the forge", o.name)));
    }
    let times = player.story.gear.forge.times.entry(socket.of).or_default();
    *times += 1;
    log_info!(LOG, "{}: {who} opens {} for {thing} (time {times})", o.name, socket.of);
    if *times > WORKED_MOST {
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    }
    // (The first use opens the chamber's lid, and the story uses it again itself a second and a half later, which opens the window.)
    if !Screen::new(player.bridge.ui()?).has_widget(WINDOW) {
        player.bridge.use_item(who, socket.of, "bg3bot_forge")?;
    }
    if shown(player, |screen| screen.has_widget(WINDOW).then_some(()))?.is_none() {
        return Ok(Step::Acted(format!("{}: no window opened at {}", o.name, socket.of)));
    }
    if !Screen::new(player.bridge.ui()?).has_widget(super::PANEL.0) {
        player.bridge.input(&json!([{ "key": super::PANEL.1 }]))?;
    }
    let held = |player: &Player, screen: &Screen| -> Result<Option<[f64; 2]>, BridgeError> {
        let cells = player.bridge.cells_held()?;
        let guid = thing.rsplit('_').next().unwrap_or(&thing).to_string();
        Ok(screen.walk().into_iter().find(|n| cells.get(&n.id).is_some_and(|h| h.item.contains(&guid))).and_then(Node::centre))
    };
    let since = Instant::now();
    let mut from = None;
    while from.is_none() && since.elapsed() < SHOWN {
        std::thread::sleep(Duration::from_millis(150));
        from = held(player, &Screen::new(player.bridge.ui()?))?;
    }
    crate::play::trade::note_screen(player, "insert");
    let screen = Screen::new(player.bridge.ui()?);
    let to = screen.widget(WINDOW).and_then(|w| w.named("Slot")).and_then(Node::centre);
    log_info!(LOG, "{}: {thing} is on show at {from:?}, the window's free place at {to:?}", o.name);
    if let (Some(from), Some(to)) = (from, to) {
        let scale = crate::play::trade::screen_scale(&screen);
        let dot = |[x, y]: [f64; 2]| [(x * scale).round() as i64, (y * scale).round() as i64];
        let half = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
        player.bridge.input(&json!([
            { "move": dot(from) }, { "wait": 4 }, { "mouse_down": dot(from) }, { "wait": 4 }, { "move": dot([from[0] + 8.0, from[1] + 8.0]) }, { "wait": 4 },
            { "move": dot(half) }, { "wait": 4 }, { "move": dot(to) }, { "wait": 6 }, { "mouse_up": dot(to) }, { "wait": 6 }
        ]))?;
        if let Some(button) = shown(player, |screen| screen.widget(WINDOW).and_then(|w| w.named("ButtonInsert")).filter(|b| b.enabled == Some(true)).map(|b| b.id))? {
            player.bridge.ui_act(&json!({ "click": { "id": button } }))?;
            let since = Instant::now();
            while since.elapsed() < SETS && !player.bridge.flag(socket.flag, NOBODY)? {
                std::thread::sleep(Duration::from_millis(150));
            }
        }
        crate::play::trade::note_screen(player, "insert");
    }
    let set = player.bridge.flag(socket.flag, NOBODY)?;
    log_info!(LOG, "{}: {thing} {} {}", o.name, if set { "is in" } else { "did not go into" }, socket.of);
    if let Some(close) = Screen::new(player.bridge.ui()?).widget(WINDOW).and_then(|w| w.named("CloseBtn")).map(|b| b.id) {
        player.bridge.ui_act(&json!({ "click": { "id": close } }))?;
    }
    player.story.gear.kinds.remove(socket.kind);
    Ok(Step::Acted(format!("{}: {}", o.name, if set { "set in" } else { "not set in yet" })))
}

/// What `look` finds on the screen, waited for a moment.
fn shown<T>(player: &Player, look: impl Fn(&Screen) -> Option<T>) -> Result<Option<T>, BridgeError> {
    let since = Instant::now();
    loop {
        if let Some(found) = look(&Screen::new(player.bridge.ui()?)) {
            return Ok(Some(found));
        }
        if since.elapsed() > SHOWN {
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(120));
    }
}
