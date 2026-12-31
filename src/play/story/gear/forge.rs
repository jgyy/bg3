//! The Adamantine Forge of Grymforge, worked by hand as a player works it: a mould and a mithral ore set into it by the game's Insert
//! window, its platform let down by the hammer's lever, the lava let in, its guardian Grym beaten without the hammer ("A Grym Fate"), and
//! the hammer brought down on what was cast ("Forged in Blood and Fire").
//!
//! (`Act1_UND_AdamantineForge.txt`. The forge stands on a platform the level's map has no ground of: it is walked onto as the engine walks.)

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::lay::kind_held;
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::ui::{Node, Screen};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::story::loot::jars;
use crate::play::story::strikes::gap::{over_the_lava, OVER_LAVA};
use crate::play::story::walkthrough::{Done, Gap, Goal, Objective, Smithy};
use crate::play::story::{orders, party, travel};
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
pub(crate) const HAMMER: &str = "S_UND_AdamantineForge_Lever_21e51504-13c0-49c2-93aa-dbc113503297";
/// The lever that sends the platform up again.
const RAISER: &str = "S_UND_AdamantineForge_UpLever_557dc463-8f18-40fc-80df-1b35cffbcb33";
/// The valve that lets the lava in, on the floor below, and wakes Grym at its first turn.
pub(crate) const VALVE: &str = "S_UND_AdamantineForge_LavaValve_1e41fc87-86c8-415c-8090-2b79230f4ce6";
/// Grym, the forge's guardian.
pub(crate) const GRYM: &str = "S_UND_KethericCity_AdamantineGolem_2a5997fc-5f2a-4a13-b309-bed16da3b255";
/// The story's flag that Grym was called.
const CALLED: &str = "UND_AdamantineForge_State_GolemSpawned_15052ed5-27d1-497c-bb70-bf19512f4943";
/// The story's flag that something was cast.
const CAST: &str = "UND_AdamantineForge_State_HaveCrafted_2c8b9abc-a25e-fa36-c97d-1b26c5ecb8f0";
/// What marks the name of whatever the forge casts.
pub(crate) const CASTING: &str = "_Adamantine_A_";
/// What burns on the platform for as long as the lava runs there.
const LAVA: &str = "S_UND_AdamantineForge_LavaVFXHelper_5836d1be-829e-420e-b571-a7e4ab451bd2";
/// Whoever stands on the platform.
const ON_PLATFORM: &str = "S_UND_AdamantineForge_OnPlatform_15a707a4-30b1-4c09-950d-203b8a0276cf";
/// The height under which the hammer's lever is with the platform down, in metres (up it hangs at -6.5).
const DOWN: f64 = -12.0;
/// The last of the ground the level's map has on the way to the forge, at the head of the stair onto its platform.
pub(crate) const SHORE: Pos = [-565.0, -5.6, 239.0];
/// The middle of the platform, up or down.
const HUB: Pos = [-556.0, -6.9, 230.0];
/// How near the forge the engine's own walking takes over from the map's, and how near a part of it is worked from, in metres.
const NEAR: (f64, f64) = (17.0, 3.2);
/// The waypoint a way leads to the forge from.
const WAYPOINT: &str = "Underdark - Ancient Forge";
/// How far from it the party is that finds no way on, in metres, to go by the map: Grymforge's own waypoint lies across the lava from the forge,
/// and set down there the party stood five minutes (2026-12-22).
const CUT_OFF: f64 = 60.0;
/// How long a part of the forge is given to do what it was worked for before it is worked again (the platform takes a dozen seconds).
const TAKES: Duration = Duration::from_secs(16);
/// How long the platform's fall or a scene is waited for the others to be on it.
const ABOARD: Duration = Duration::from_secs(20);
/// Where the hammer comes down, on the anvil: an island of three metres in the lava.
pub(crate) const ANVIL: Pos = [-556.0, -19.8, 230.0];
/// Where those stand who fight Grym with the hammer, dry ground all of it while the lava runs: the one who draws him on the anvil itself, the others
/// on the dais of the lever, eight metres south of it. (Mapped with the lava let in, 2026-12-22. He comes within three metres of whoever hit
/// him last: drawn to the dais's edge he stopped five metres from the anvil, beyond the hammer's blow, and from the dais he was out of
/// bowshot by the valve, where he struck down the one who had turned it. Drawn to this end of the anvil he stops at its other, in the lava.)
const POSTS: [Pos; 4] = [[-556.0, -19.8, 229.2], [-556.0, -20.0, 222.0], [-558.0, -20.0, 220.2], [-554.0, -20.0, 220.2]];
/// How near its post one stands on it, in metres, and how long the posts are waited for to be taken.
const POSTED: (f64, Duration) = (0.8, Duration::from_secs(25));
/// The height under which one stands on the forge's own ground, and how far from its shore that reaches, in metres.
const GROUND: (f64, f64) = (0.0, 60.0);
/// How often the others are called up to the host there, and how near it they stand, in metres.
const CALLS: Duration = Duration::from_secs(3);
/// See [`CALLS`].
const BESIDE: f64 = 7.0;
/// How many times one part of the forge is worked before it is given up.
const WORKED_MOST: u32 = 6;
/// How long a smith's furnace is given to catch, or to come to heat, in the game's time.
const CATCHES: Duration = Duration::from_secs(4);
/// How long a window or a thing in it is waited for.
const SHOWN: Duration = Duration::from_millis(4000);
/// A window of the game's that sets one thing into another.
pub(super) struct Window {
    /// the widget's name
    name: &'static str,
    /// the name of its free place
    place: &'static str,
    /// of the button that sets the thing in
    button: &'static str,
    /// and of the one that shuts it
    close: &'static str,
}

/// The window that sets a thing into a socket (`Insert.xaml`).
const INSERT: Window = Window { name: "Insert", place: "Slot", button: "ButtonInsert", close: "CloseBtn" };
/// The one that makes one thing of two, a smith's furnace among them (`Combine.xaml`; the furnace's template opens it, `ActionType` 23, with one place beside its own).
const COMBINE: Window = Window { name: "Combine", place: "SlotR1", button: "CombineButton", close: "CloseButton" };
/// How long the game takes to set the one into the other, once the window's button is pressed.
const SETS: Duration = Duration::from_millis(4500);

/// What is known of the forge.
#[derive(Debug, Clone, Default)]
pub(crate) struct Forge {
    /// the part worked last, and when
    worked: Option<(&'static str, Instant)>,
    /// how many times each part was worked
    times: std::collections::HashMap<&'static str, u32>,
    /// How many times each has been told to jump from the platform's rim to the cave.
    leaps: std::collections::HashMap<String, u32>,
    /// since when the others are waited for on the platform
    aboard: Option<Instant>,
    /// when the others were last called up to the host (see [`sees_to`])
    called: Option<Instant>,
    /// since when the posts for Grym's fight are being taken
    posting: Option<Instant>,
    /// since when the party goes over to the cave of the monk's amulet, and when each of it was last told a part of the way
    crossing: (Option<Instant>, std::collections::HashMap<String, Instant>),
    /// since when the party goes over the lava of the monk's cave, and when each of it was last told a part of the way, and how many jumps
    pub(crate) hops: (Option<Instant>, std::collections::HashMap<String, (Instant, usize)>),
    /// the round of Grym's fight in which the hammer waits for the one on the anvil to rage, and since when
    pub(crate) held: Option<(i64, Instant)>,
}

/// The step that takes the party to the cave west of the forge, where the chest with the monk's amulet stands.
pub(crate) const TO_THE_CAVE: &str = "jump off the forge's platform to the cave of the monk's amulet";
/// The platform's western rim while it is up, and the tip of the cave's ledge across the lava from it. (The level's map has no ground on the platform, so no way of its own leads over;
/// bg3.wiki, Help the Cursed Monk: "from the forge platform in its upper position, the party can jump to reach the side cave". The first rim, two metres farther out, hangs over the ledge
/// that runs round the pit: sent there, all four were set down on that, fourteen metres below, 2026-12-29.)
const LEAP: (Pos, Pos) = ([-569.25, -6.8, 226.75], [-574.0, -7.3, 224.75]);
/// Where on the ledge each lands, one after the other as the game lets it not: seen from the rim, 2026-12-29. (At its very tip, a metre nearer, and at the next spot to that, nobody was let.)
const LANDINGS: [Pos; 3] = [LEAP.1, [-574.25, -7.3, 224.0], [-574.75, -7.2, 224.75]];
/// Where in the cave those go on to who have landed, and how near the landing one is in the others' way, in metres.
const ON_INWARDS: (Pos, f64) = ([-580.25, -5.4, 221.25], 5.0);
/// How far everybody gets over there, in metres: Gale and Shadowheart, held to jump 4.5 m, made it as well.
const OVER: f64 = 6.2;
/// How near the last of its ground the map is no longer asked for the way to the platform, in metres: it has none of the stair's foot, and the host stood before the "wall" it took that for, a
/// minute and a half long, five metres short of the platform (2026-12-29).
const ON_THE_STAIR: f64 = 9.0;
/// How near the last of that ground each goes on foot before it is sent onto the platform, in metres, and how long that is tried. (From farther up the engine set them down on it at once,
/// nineteen to twenty-three metres off, 2026-12-30.)
const DOWN_THE_STAIR: (f64, Duration) = (3.5, Duration::from_secs(10));
/// Where on the platform one steps from the shore's stair, with nothing but it above the pit.
const ABOARD_AT: Pos = [-559.6, -7.4, 231.5];
/// The height between the last of the shore and the platform's own ground.
const PLANKS: f64 = -6.4;
/// How many times the party is fetched out from beneath the platform before the cave is left.
const FALLEN_MOST: u32 = 2;
/// The way down to the platform while it is down: from the foot of the shore's stair through the mists onto it, some eight metres out (what lies closer is hidden by the shore's edge, and the
/// spell goes eighteen).
const DOWN_TO_IT: Gap =
    Gap { shrine: RAISER, waypoint: WAYPOINT, from: [-567.5, -5.7, 238.5], stone: None, spots: &[[-560.5, -20.4, 233.3], [-562.0, -20.4, 234.3], [-559.5, -20.4, 234.5], [-563.0, -20.4, 233.0]] };
/// How far from the platform's middle one below stands on it or by it, in metres.
const BELOW: f64 = 25.0;
/// How near the rim one jumps from it, in metres, how long one part of the way is given before it is told again, and how long the whole of it.
const LEAPING: (f64, Duration, Duration) = (0.3, Duration::from_secs(4), Duration::from_secs(120));

/// How far from its middle one is on the platform for certain while it is down, in metres, and how far from where the hammer's lever stands. (The valve stands beside it, thirteen metres off.)
const ON_IT: (f64, f64) = (10.0, 6.0);

/// Calls those who stand beside the platform, down as it is, onto it; whether one is still to come. (Wyll, by the valve since Grym's fight, stayed below as it went up, and the party went the
/// whole way round by the map for him, 2026-12-30.)
fn gathering(player: &mut Player, o: &Objective) -> Result<bool, BridgeError> {
    let since = *player.story.gear.forge.aboard.get_or_insert_with(Instant::now);
    let lever = POSTS[1];
    let mut off = Vec::new();
    for member in party(player)? {
        let beside = |at: &Pos| at[1] < DOWN && flat_distance(*at, HUB) < BELOW && flat_distance(*at, HUB) > ON_IT.0 && flat_distance(*at, lever) > ON_IT.1;
        if player.bridge.position(&member)?.is_some_and(|at| beside(&at)) {
            off.push(member);
        }
    }
    if off.is_empty() || since.elapsed() > ABOARD {
        player.story.gear.forge.aboard = None;
        return Ok(false);
    }
    if player.story.gear.forge.called.is_none_or(|t| t.elapsed() >= CALLS) && !player.bridge.has_status(LAVA, "BURNING_LAVA")? {
        player.story.gear.forge.called = Some(Instant::now());
        for (member, spot) in off.into_iter().zip(POSTS.into_iter().skip(1)) {
            log_info!(LOG, "{}: {member} comes onto the platform before it goes up", o.name);
            player.bridge.move_to(&member, spot, "Run", "bg3bot_forge")?;
        }
    }
    Ok(true)
}

/// Whether whoever stands at `at` is on the cave's side of the jump.
fn in_the_cave(at: Pos) -> bool {
    at[0] <= LEAP.1[0] + 1.0 && at[1] < GROUND.0 && at[1] > DOWN && flat_distance(at, LEAP.1) < flat_distance(at, LEAP.0)
}

/// Takes the party over the raised platform to its rim, and has each jump to the cave's ledge from there; the platform is raised first where it is down. Given up after [`LEAPING`]'s time.
fn over_to_the_cave(player: &mut Player, who: &str, o: &Objective) -> Result<Step, BridgeError> {
    let given_up = |player: &mut Player, why: &str| {
        log_info!(LOG, "{}: {why}: given up", o.name);
        player.story.gear.forge.crossing = Default::default();
        player.story.give_up(o.name);
        Step::Acted(format!("gave up on {}", o.name))
    };
    // (Given its whole time to come to rest: with the hammer's lever at its height already and the stair not joined to it yet, no way led onto it, and the engine set all four down on the ledge
    // beneath, fourteen metres under the rim they were to jump from, 2026-12-29.)
    if player.story.gear.forge.worked.is_some_and(|(what, at)| what == RAISER && at.elapsed() < TAKES) {
        return Ok(Step::Waited(format!("{}: the platform comes up", o.name)));
    }
    // (Down since Grym was called: a lever of its own brings it up again, once he is beaten or was never called.)
    if player.bridge.position(HAMMER)?.is_none_or(|at| at[1] < RESTS.0 - 0.2) {
        // (Its lever goes down with it, fifteen metres under the last of the shore: one of the party goes down to it through the mists, which hurts nobody, and comes up on it. The four stood at the
        // shore a minute, no walk leading down, 2026-12-29.)
        for member in party(player)? {
            if player.bridge.position(&member)?.is_some_and(|at| at[1] < DOWN && flat_distance(at, HUB) < BELOW) {
                if gathering(player, o)? {
                    return Ok(Step::Waited(format!("{}: the others come onto the platform before it goes up", o.name)));
                }
                return pull(player, &member, o, RAISER);
            }
        }
        if player.bridge.position(who)?.is_some_and(|here| flat_distance(here, SHORE) > CUT_OFF) {
            come(player, who, o, RAISER)?;
            return Ok(Step::Acted(format!("{}: on the way to the forge", o.name)));
        }
        return crate::play::story::strikes::gap::vanish(player, who, o, &DOWN_TO_IT);
    }
    travel::came_back(player);
    let Some(here) = player.bridge.position(who)? else { return Ok(Step::Waited("the host is nowhere".into())) };
    // (Beneath it with the platform up, no way leads out but the map.)
    for member in party(player)? {
        if player.bridge.position(&member)?.is_none_or(|at| at[1] > DOWN || flat_distance(at, HUB) > BELOW) {
            continue;
        }
        player.story.gear.forge.crossing = Default::default();
        if player.story.gear.forge.times.get("fallen").is_some_and(|times| *times >= FALLEN_MOST) {
            return Ok(given_up(player, "one of the party is beneath the platform again"));
        }
        player.story.waypoints.owed.press(o.name);
        let off = crate::play::story::waypoint::travel(player, WAYPOINT);
        if off {
            *player.story.gear.forge.times.entry("fallen").or_default() += 1;
            log_info!(LOG, "{}: {member} is beneath the platform: out by the map", o.name);
        }
        return Ok(Step::Acted(format!("{}: out from beneath the platform by the map", o.name)));
    }
    // (By the map to the last of its ground, as to any part of the forge.)
    if !in_the_cave(here) && flat_distance(here, HUB) > NEAR.0 && (flat_distance(here, SHORE) > ON_THE_STAIR || here[1] > GROUND.0) {
        come(player, who, o, HAMMER)?;
        return Ok(Step::Acted(format!("{}: on the way to the platform", o.name)));
    }
    let since = player.story.gear.forge.crossing.0.get_or_insert_with(Instant::now).elapsed();
    if since > LEAPING.2 {
        return Ok(given_up(player, "not all of the party got over"));
    }
    let mut told = None;
    let paced = LEAPING.1.div_f64(player.speed.max(1.0));
    for member in party(player)? {
        let Some(at) = player.bridge.position(&member)? else { continue };
        // (Whoever has landed goes on at once: the game refuses a jump onto somebody, and with the host on the landing Wyll was told to jump twenty times and left behind, 2026-12-31.)
        if in_the_cave(at) {
            if flat_distance(at, LEAP.1) < ON_INWARDS.1 && player.story.gear.forge.crossing.1.get(&member).is_none_or(|t| t.elapsed() >= paced) {
                player.bridge.move_to(&member, ON_INWARDS.0, "Run", "bg3bot_forge")?;
                player.story.gear.forge.crossing.1.insert(member.clone(), Instant::now());
                told = Some(member);
            }
            continue;
        }
        // (One still on the way down to the stair follows the host as everywhere else.)
        if at[1] > GROUND.0 || flat_distance(at, HUB) > travel::MAX_ORDER || player.story.gear.forge.crossing.1.get(&member).is_some_and(|t| t.elapsed() < paced) {
            continue;
        }
        if at[1] > PLANKS && flat_distance(at, SHORE) > DOWN_THE_STAIR.0 && since < DOWN_THE_STAIR.1 {
            player.bridge.move_to(&member, SHORE, "Run", "bg3bot_forge")?;
        } else if at[1] > PLANKS {
            log_info!(LOG, "{}: {member} goes onto the platform from {at:.1?}", o.name);
            player.bridge.move_to(&member, ABOARD_AT, "Run", "bg3bot_forge")?;
        } else {
            // (Whoever has the ledge within its leap goes; the others come up to the rim, one in another's place as it is left.)
            let tries = player.story.gear.forge.leaps.get(&member).copied().unwrap_or(0);
            let spot = LANDINGS[tries as usize % LANDINGS.len()];
            // (Refused from where it stands on every landing, it goes back up to the rim.)
            let astray = tries > 0 && (tries as usize).is_multiple_of(LANDINGS.len() + 1) && flat_distance(at, LEAP.0) > 0.5;
            if astray {
                *player.story.gear.forge.leaps.entry(member.clone()).or_default() += 1;
                player.bridge.move_to(&member, LEAP.0, "Run", "bg3bot_forge")?;
            } else if flat_distance(at, spot) <= OVER.max(crate::play::story::chart::leap(player, &member)?) {
                *player.story.gear.forge.leaps.entry(member.clone()).or_default() += 1;
                log_info!(LOG, "{}: {member} jumps from the platform's rim to {spot:.2?}, {:.1} m", o.name, flat_distance(at, spot));
                player.bridge.jump_to(&member, spot, true)?;
            } else if flat_distance(at, LEAP.0) > LEAPING.0 {
                log_info!(LOG, "{}: {member} walks over the platform to its rim from {at:.1?}", o.name);
                player.bridge.move_to(&member, LEAP.0, "Run", "bg3bot_forge")?;
            } else {
                log_info!(LOG, "{}: {member} at the rim is {:.1} m from the ledge", o.name, flat_distance(at, spot));
                continue;
            }
        }
        player.story.gear.forge.crossing.1.insert(member.clone(), Instant::now());
        told = Some(member);
    }
    Ok(match told {
        Some(member) => Step::Acted(format!("{}: {member} goes over", o.name)),
        None => Step::Waited(format!("{}: the party goes over", o.name)),
    })
}

/// Works the forge for the objective, one thing at a time, from what the story says of it.
pub(crate) fn work(player: &mut Player, who: &str, o: &Objective) -> Result<Step, BridgeError> {
    if o.name == TO_THE_CAVE {
        return over_to_the_cave(player, who, o);
    }
    if o.name == OVER_LAVA {
        return over_the_lava(player, o);
    }
    if let Some((what, at)) = player.story.gear.forge.worked {
        let moved = what != HAMMER || at.elapsed() < Duration::from_secs(3) || !level_is_down(player)?;
        if at.elapsed() < TAKES && moved && what != SOCKETS[0].of && what != SOCKETS[1].of {
            return Ok(Step::Waited(format!("{}: {what} does its work", o.name)));
        }
    }
    // (Its flags of what is in it are cleared with the casting.)
    if player.bridge.flag(CAST, NOBODY)? {
        if hammered(o) && player.bridge.is("IsDead", GRYM)? {
            return fetch(player, who, o);
        }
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
        return if hammered(o) { post(player, who, o) } else { pull(player, who, o, VALVE) };
    }
    if !player.bridge.is("IsDead", GRYM)? {
        // (The fight is the fighters'; between its end and the next turn nothing is worked.)
        return Ok(Step::Waited(format!("{}: Grym stands", o.name)));
    }
    pull(player, who, o, HAMMER)
}

/// Has whoever of the party stands nearest pick up what was cast, off the anvil: the journal pays for that, not for the casting. Nobody walks to
/// it while the lava runs. Where nobody is near, the party goes to the platform for it first (it goes up with it).
fn fetch(player: &mut Player, host: &str, o: &Objective) -> Result<Step, BridgeError> {
    // (Kept across runs: the mace lay on the platform with nobody the wiser once the bot was started anew, 2026-12-30.)
    let cast: Vec<String> = player.state.made.get(CASTING).cloned().into_iter().collect();
    for thing in cast {
        if !player.bridge.is("IsOnStage", &thing)? || jars::holder(player, &thing)?.is_some() {
            continue;
        }
        let Some(at) = player.bridge.position(&thing)? else { continue };
        let mut nearest: Option<(f64, String)> = None;
        for member in party(player)? {
            let Some(d) = player.bridge.position(&member)?.filter(|here| (here[1] - at[1]).abs() < 4.0).map(|here| flat_distance(here, at)) else { continue };
            if d < travel::MAX_ORDER && nearest.as_ref().is_none_or(|(least, _)| d < *least) {
                nearest = Some((d, member));
            }
        }
        let Some((away, who)) = nearest else {
            come(player, host, o, HAMMER)?;
            return Ok(Step::Acted(format!("{}: on the way to what was cast", o.name)));
        };
        if away > NEAR.1 && player.bridge.has_status(LAVA, "BURNING_LAVA")? {
            return Ok(Step::Waited(format!("{}: the lava still runs about the anvil", o.name)));
        }
        log_info!(LOG, "{}: {who} picks {thing} up off the anvil, {away:.1} m away", o.name);
        player.bridge.call("Pickup", &[json!(who), json!(thing), json!("bg3bot_take"), json!(1)])?;
        player.story.gear.forge.worked = Some((CASTING, Instant::now()));
        return Ok(Step::Acted(format!("{}: picked up off the anvil", o.name)));
    }
    Ok(orders::waiting_for_it(player, o, "nothing that was cast lies about"))
}

/// Whether Grym may be felled with the forge's own hammer in `o`'s fight: not where the achievement of beating him without it is after.
pub(crate) fn hammered(o: &Objective) -> bool {
    o.goal == Goal::Forge && !matches!(o.done, Done::Had(_))
}

/// Who stands where in Grym's fight.
#[derive(Debug, PartialEq)]
struct Posts {
    /// on the anvil, for him to come to
    drawer: String,
    /// by the valve
    warden: String,
    /// by the hammer's lever
    others: Vec<String>,
}

impl Posts {
    /// Who takes which post of the party with these hit points: the hardiest draws Grym on, whoever leads the party, and the next that does not lead it turns the valve, by which he
    /// comes out. None for a party of fewer than three. (Lae'zel drew him on with 50 hit points, Karlach by the lever with her 110: the hammer, which half of Karlach's would have
    /// borne in her rage, was never let down on the two, and he beat Lae'zel down four times over, 2026-12-25.)
    fn of(mut standing: Vec<(i64, String)>, host: &str) -> Option<Self> {
        standing.sort();
        let (_, drawer) = standing.pop()?;
        let warden = standing.iter().rposition(|(_, member)| !same(member, host))?;
        let (_, warden) = standing.remove(warden);
        // (The host by the lever first, where it has no other post.)
        standing.sort_by_key(|(_, member)| !same(member, host));
        let others: Vec<String> = standing.into_iter().map(|(_, member)| member).collect();
        (!others.is_empty()).then_some(Self { drawer, warden, others })
    }
}

/// Has the party take its posts for Grym's fight, and then the valve turned by the one sent to it. (He goes for whoever hit him last, and
/// harm comes to him only while he glows with the lava he has walked through: met at the valve by all four at the fifth level, he took two to
/// eight a blow and killed them in ten rounds. The hammer does 12d8 and 15, twice over while he glows, to whatever is within three metres of
/// the anvil: two of its blows are his 210 hit points, 2026-12-22.)
fn post(player: &mut Player, host: &str, o: &Objective) -> Result<Step, BridgeError> {
    let mut standing = Vec::new();
    for member in party(player)? {
        standing.push((player.bridge.hitpoints(&member)?.unwrap_or(0), member));
    }
    let Some(Posts { drawer, warden, others }) = Posts::of(standing, host) else { return pull(player, host, o, VALVE) };
    let since = *player.story.gear.forge.posting.get_or_insert_with(|| {
        log_info!(LOG, "{}: the party takes its posts for Grym: {warden} by the valve, the others by the hammer's lever", o.name);
        Instant::now()
    });
    // (Each keeps the post: linked, the one on the anvil ran back to the host while the valve was turned.)
    for member in others.iter().chain([&drawer, &warden]) {
        if !same(member, host) && !travel::over(player, member) {
            travel::sent_over(player, member)?;
        }
    }
    let order = player.story.gear.forge.called.is_none_or(|t| t.elapsed() >= CALLS);
    let mut away = 0;
    for (member, spot) in [drawer].into_iter().chain(others).zip(POSTS) {
        if player.bridge.position(&member)?.is_some_and(|at| flat_distance(at, spot) > POSTED.0 && at[1] < DOWN) {
            away += 1;
            if order {
                player.bridge.move_to(&member, spot, "Run", "bg3bot_forge")?;
            }
        }
    }
    if order {
        player.story.gear.forge.called = Some(Instant::now());
    }
    let by_it = come(player, &warden, o, VALVE)?;
    if (away > 0 || !by_it) && since.elapsed() < POSTED.1 {
        return Ok(Step::Waited(format!("{}: taking the posts for Grym", o.name)));
    }
    player.story.gear.forge.posting = None;
    pull(player, &warden, o, VALVE)
}

/// Whether `who` stands on the forge's floor with the lava let in: it walks nowhere then, whoever is left to fight. (Grym dead on the anvil, Karlach ran sixteen metres after a
/// mephit, through the lava, and was down before she got there, 2026-12-25.)
pub(crate) fn flooded(player: &Player, who: &str) -> Result<bool, BridgeError> {
    let there = player.bridge.position(who)?.is_some_and(|at| at[1] < DOWN && flat_distance(at, ANVIL) < GROUND.1);
    Ok(there && player.bridge.has_status(LAVA, "BURNING_LAVA")?)
}

/// The heights its lever hangs at while the platform rests, up and down, in metres.
const RESTS: (f64, f64) = (-6.9, -19.9);

/// Whether the platform is down, and at rest there. (Told to walk while it still sank, three of the party ended eight metres under it, where
/// nobody saw the fight above them, 2026-12-22.)
fn level_is_down(player: &Player) -> Result<bool, BridgeError> {
    Ok(player.bridge.position(HAMMER)?.is_some_and(|at| at[1] < RESTS.1))
}

/// Whether the platform is on its way up or down: nobody on it is told to walk.
fn moving(player: &Player) -> Result<bool, BridgeError> {
    Ok(player.bridge.position(HAMMER)?.is_some_and(|at| (RESTS.1..RESTS.0).contains(&at[1])))
}

/// Whether the host works the forge for `o` from its own ground, and the others are seen to there: called up to the host as the engine walks, now
/// and then. (The level's map has no ground of the stair and the platform: whoever stood on them was held to be cut off, and the party taken away
/// by the map to be together, four metres apart, 2026-12-22.)
pub(crate) fn sees_to(player: &mut Player, host: &str, o: &Objective) -> Result<bool, BridgeError> {
    if o.goal != Goal::Forge {
        return Ok(false);
    }
    // (Each is told its own way over to the cave: called back to the host, one was off the rim again.)
    if o.name == OVER_LAVA || o.name == TO_THE_CAVE && player.story.gear.forge.crossing.0.is_some() {
        return Ok(true);
    }
    let Some(here) = player.bridge.position(host)?.filter(|at| at[1] < GROUND.0 && flat_distance(*at, SHORE) < GROUND.1) else { return Ok(false) };
    // (Down on the platform each has a post of its own.)
    if hammered(o) && here[1] < DOWN || moving(player)? {
        return Ok(true);
    }
    let mut off = Vec::new();
    for member in party(player)? {
        let Some(at) = player.bridge.position(&member)?.filter(|_| !same(&member, host)) else { continue };
        // (One yet to come down the ledges is waited for as everywhere else.)
        // (Nor is one called from farther than the engine walks, or from another height than the platform's: it would be set down here at once.)
        if at[1] > GROUND.0 || flat_distance(at, here) > travel::MAX_ORDER {
            return Ok(false);
        }
        if flat_distance(at, here) > BESIDE && (at[1] < DOWN) == (here[1] < DOWN) {
            off.push((member, at));
        }
    }
    if !off.is_empty() && player.story.gear.forge.called.is_none_or(|t| t.elapsed() >= CALLS) {
        player.story.gear.forge.called = Some(Instant::now());
        for (member, at) in off {
            let spot = valid_by(player, &member, here, at)?;
            player.bridge.move_to(&member, spot, "Run", "bg3bot_forge")?;
        }
    }
    Ok(true)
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
        if crate::play::story::chart::hop(player, who, here, SHORE, part, o.name)? != Some(true) {
            if flat_distance(here, SHORE) < travel::HOP {
                travel::walk_to(player, who, SHORE, "bg3bot_forge")?;
            } else if flat_distance(here, SHORE) > CUT_OFF {
                // (No way on from here: by the map, to its own waypoint.)
                // (With leave to go back to where it left a moment ago for something else.)
                player.story.waypoints.owed.press(o.name);
                let off = crate::play::story::waypoint::travel(player, WAYPOINT);
                log_info!(LOG, "{}: cut off from the forge, {:.0} m from its shore: {}", o.name, flat_distance(here, SHORE), if off { "by the map" } else { "no journey now" });
            }
        }
        return Ok(false);
    }
    if here[1] > DOWN && at[1] < DOWN {
        // (Sent there all the same the host was set down below at once, unhurt, and the others leapt after, 2026-12-22.)
        log_info!(LOG, "{}: the platform is down and {who} is not on it: no walk leads to {part}, given up", o.name);
        player.story.give_up(o.name);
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
    let turn = *times as usize;
    let set = fit(player, who, o.name, socket.of, &thing, &INSERT, turn, &|player| player.bridge.flag(socket.flag, NOBODY))?;
    player.story.gear.kinds.remove(socket.kind);
    Ok(Step::Acted(format!("{}: {}", o.name, if set { "set in" } else { "not set in yet" })))
}

/// Forges a weapon at a smith's furnace, as a player does (`Act1_FOR_IncompleteMasterwork.txt`): the furnace used, which lights it; its bellows, which bring it to heat; the bark set into it by
/// the game's Combine window, and a plain weapon after that. One of them each time it is called.
pub(crate) fn smith(player: &mut Player, who: &str, o: &Objective, smithy: &'static Smithy) -> Result<Step, BridgeError> {
    // (With the bark in it the game has another furnace in its place: the host stood sixteen seconds before one that was no more, 2026-12-28.)
    let stands = player.bridge.position(smithy.furnace.0)?.is_some();
    let Some(furnace) = (if stands { Some(smithy.furnace.0.to_string()) } else { player.state.made.get(smithy.barked).cloned() }) else {
        log_info!(LOG, "{}: the furnace with the bark in it is not known: given up", o.name);
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    };
    let furnace = furnace.as_str();
    let bellows = smithy.bellows.0;
    let lit = player.bridge.flag(smithy.furnace.1, furnace)?;
    let hot = player.bridge.flag(smithy.bellows.1, furnace)?;
    let (part, thing) = if lit && !hot { (bellows, bellows) } else { (smithy.furnace.0, furnace) };
    if !travel::walk_up(player, who, thing, 2.0, NEAR.1 + 1.0, o.name)? {
        return Ok(Step::Acted(format!("{}: walking up to {thing}", o.name)));
    }
    if player.story.gear.forge.worked.is_some_and(|(what, at)| what == part && at.elapsed() < CATCHES.div_f64(player.speed.max(1.0))) {
        return Ok(Step::Waited(format!("{}: {part} does its work", o.name)));
    }
    let times = player.story.gear.forge.times.entry(part).or_default();
    *times += 1;
    let turn = *times as usize;
    if *times > 2 * WORKED_MOST {
        log_info!(LOG, "{}: nothing comes of {part} (lit: {lit}, hot: {hot}): given up", o.name);
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    }
    if !hot {
        log_info!(LOG, "{}: {who} works {thing} (time {turn})", o.name);
        player.bridge.use_item(who, thing, "bg3bot_forge")?;
        player.story.gear.forge.worked = Some((part, Instant::now()));
        return Ok(Step::Acted(format!("{}: {thing} worked", o.name)));
    }
    let barked = player.bridge.query("GetTemplate", &[json!(furnace), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_str).map(|t| t.contains(smithy.barked))).unwrap_or(false);
    let thing = if barked { plain_weapon(player, smithy.weapons)? } else { Some(smithy.bark.to_string()) };
    let Some(thing) = thing else {
        log_info!(LOG, "{}: nobody has a plain weapon for it (one of {}): left till one is found", o.name, smithy.weapons.join(", "));
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    };
    log_info!(LOG, "{}: {who} sets {thing} into {furnace} (time {turn})", o.name);
    let gone = |player: &Player| Ok(player.bridge.position(furnace)?.is_none() || !carried(player, &thing)?);
    let set = fit(player, who, o.name, furnace, &thing, &COMBINE, turn, &gone)?;
    Ok(Step::Acted(format!("{}: {}", o.name, if set { "set in" } else { "not set in yet" })))
}

/// Sets `thing` into the empty holder `of` by whichever of the game's windows opens as it is used; whether it went in. Given up after [`WORKED_MOST`] tries.
pub(super) fn fill(player: &mut Player, who: &str, name: &'static str, of: &str, thing: &str) -> Result<bool, BridgeError> {
    let times = player.story.gear.forge.times.entry("holder").or_default();
    *times += 1;
    let turn = *times as usize;
    if *times > WORKED_MOST {
        log_info!(LOG, "{name}: {thing} does not go into {of}: given up");
        player.story.give_up(name);
        return Ok(false);
    }
    log_info!(LOG, "{name}: {who} opens {of} for {thing} (time {turn})");
    player.bridge.use_item(who, of, "bg3bot_forge")?;
    let window = shown(player, |screen| [&INSERT, &COMBINE].into_iter().find(|window| screen.has_widget(window.name)))?;
    let Some(window) = window else {
        crate::play::trade::note_screen(player, "holder");
        log_info!(LOG, "{name}: no window opened at {of}");
        return Ok(false);
    };
    fit(player, who, name, of, thing, window, turn, &|player| Ok(!carried(player, thing)?))
}

/// Whether one of the party has `thing` in its packs.
fn carried(player: &Player, thing: &str) -> Result<bool, BridgeError> {
    for member in player.bridge.players()? {
        if player.bridge.inventory(&member)?.iter().any(|item| same(item, thing)) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// A weapon in the party's packs, in nobody's hand, that is one of `kinds` by its name in the game's stats: the furnace takes the plain ones alone.
fn plain_weapon(player: &mut Player, kinds: &[&str]) -> Result<Option<String>, BridgeError> {
    for member in party(player)? {
        let items = player.bridge.inventory(&member)?;
        let (stats, worn) = (super::stat_names(player, &items)?, super::numbers(player, "IsEquipped", &items)?);
        let plain = |i: &usize| worn[*i] != Some(1) && stats[*i].as_deref().is_some_and(|stat| kinds.contains(&stat));
        if let Some(i) = (0..items.len()).find(plain) {
            return Ok(Some(items[i].clone()));
        }
    }
    Ok(None)
}

/// Sets `thing` into `of` by the game's own `window`: opened by using `of`, the thing dragged from the party's packs onto its free place, its button pressed. Whether it went in, as `done`
/// tells. `turn` counts the tries: a thing too far down a full pack to be on show is handed to another of the party with each.
#[allow(clippy::too_many_arguments)]
fn fit(player: &mut Player, who: &str, name: &str, of: &str, thing: &str, window: &Window, turn: usize, done: &dyn Fn(&Player) -> Result<bool, BridgeError>) -> Result<bool, BridgeError> {
    if !Screen::new(player.bridge.ui()?).has_widget(window.name) {
        player.bridge.use_item(who, of, "bg3bot_forge")?;
    }
    if shown(player, |screen| screen.has_widget(window.name).then_some(()))?.is_none() {
        log_info!(LOG, "{name}: no window opened at {of}");
        return Ok(false);
    }
    let held = |player: &Player, screen: &Screen| -> Result<Option<[f64; 2]>, BridgeError> {
        let cells = player.bridge.cells_held()?;
        let guid = thing.rsplit('_').next().unwrap_or(thing).to_string();
        let all: Vec<[f64; 2]> = screen.walk().into_iter().filter(|n| cells.get(&n.id).is_some_and(|h| h.item.contains(&guid))).filter_map(Node::centre).collect();
        Ok(best_shown(&all, &|at| list_over(screen, at)))
    };
    let since = Instant::now();
    let (mut from, mut last, mut pressed) = (None, None, false);
    while from.is_none() && since.elapsed() < SHOWN {
        std::thread::sleep(Duration::from_millis(250));
        let screen = Screen::new(player.bridge.ui()?);
        let at = held(player, &screen)?;
        // (The game lays the pack open beside the Combine window by itself, a moment after it: the key pressed then shut one panel for another, and the wolf's rune was dragged from where it had
        // been a moment before, 2026-12-29. Taken for lying there once it is found in one place twice.)
        // (And one scrolled out of its list only once the pack itself has had time to open: the party's own list beside it shows the same thing, below its edge.)
        let out = |at: [f64; 2]| list_over(&screen, at).is_some_and(|list| !in_list(list, at));
        from = at.filter(|&spot| at == last && (since.elapsed() > PACK_OPENS * 2 || !out(spot)));
        last = at;
        if !pressed && since.elapsed() > PACK_OPENS && ![super::PANEL.0, "CharacterPanel"].into_iter().any(|panel| screen.has_widget(panel)) {
            pressed = true;
            player.bridge.input(&json!([{ "key": super::PANEL.1 }]))?;
        }
    }
    crate::play::trade::note_screen(player, "insert");
    let mut screen = Screen::new(player.bridge.ui()?);
    let scale = crate::play::trade::screen_scale(player, &screen)?;
    // (The rest of a full pack lies below its list's edge, and a drag from there takes hold of whatever is on the screen in its stead: the character's sheet came up three times, and the wolf's
    // rune stayed in the pack, 2026-12-29.)
    // (One panel gives way to another as the window comes up: the place found was of the party's own lists, gone from the screen by now, and nothing told that the thing was out of view there,
    // 2026-12-29. Looked for once more on the screen as it is.)
    let since = Instant::now();
    from = held(player, &screen)?;
    while from.is_none() && since.elapsed() < PACK_OPENS {
        std::thread::sleep(Duration::from_millis(150));
        screen = Screen::new(player.bridge.ui()?);
        from = held(player, &screen)?;
    }
    for _ in 0..SCROLLS {
        let Some(at) = from else { break };
        let Some([left, top, wide, high]) = list_over(&screen, at) else { break };
        if in_list([left, top, wide, high], at) {
            break;
        }
        let over = [left + wide / 2.0, top + high / 2.0].map(|v| (v * scale).round() as i64);
        player.bridge.input(&json!([{ "move": over }, { "wait": 2 }, { "wheel": if at[1] > top { -SCROLL } else { SCROLL } }]))?;
        std::thread::sleep(Duration::from_millis(350));
        screen = Screen::new(player.bridge.ui()?);
        from = held(player, &screen)?;
    }
    // (The window comes up in the middle, over a part of the pack: the ore lay under it, each drag took the window along instead, and after six of them the forge was given up, 2026-12-25.)
    if let Some((at, off)) = from.and_then(|from| Some((from, off_it(covers(&screen, window)?, from)?))) {
        log_info!(LOG, "{name}: {thing} lies under the window: it is drawn aside");
        drag(player, at, off, scale)?;
        // (The hand's whole way takes the game some thirty frames, and the window was looked at after a quarter of a second: "does not budge", 2026-12-29.)
        let since = Instant::now();
        let mut over = true;
        while over && since.elapsed() < BUDGES {
            std::thread::sleep(Duration::from_millis(150));
            screen = Screen::new(player.bridge.ui()?);
            over = covers(&screen, window).and_then(|over| off_it(over, at)).is_some();
        }
        // (The window stays where it is now and then: Gale's column lay under it for six drags, and Grym was never called. Another's is clear of it, 2026-12-29.)
        if over {
            log_info!(LOG, "{name}: the window does not budge");
            from = None;
        }
    }
    let to = screen.widget(window.name).and_then(|w| w.named(window.place)).and_then(|place| place.named("Presenter").or(Some(place))).and_then(Node::centre);
    log_info!(LOG, "{name}: {thing} is on show at {from:?}, the window's free place at {to:?}");
    // (Only the first rows of a pack are on show, and the host carried eighty-five things: a companion, with a handful, holds it for the next try.)
    if from.is_none() {
        let others: Vec<String> = party(player)?.into_iter().filter(|member| !same(member, who)).collect();
        if let Some(holder) = others.get(turn % others.len().max(1)) {
            log_info!(LOG, "{name}: {thing} lies too far down a full pack, or under the window: {holder} is handed it");
            player.bridge.call("ToInventory", &[json!(thing), json!(holder), json!(1), json!(0), json!(0)])?;
        }
    }
    if let (Some(from), Some(to)) = (from, to) {
        drag(player, from, to, scale)?;
        if let Some(button) = shown(player, |screen| screen.widget(window.name).and_then(|w| w.named(window.button)).filter(|b| b.enabled == Some(true)).map(|b| b.id))? {
            player.bridge.ui_act(&json!({ "click": { "id": button } }))?;
            let since = Instant::now();
            while since.elapsed() < SETS && !done(player)? {
                std::thread::sleep(Duration::from_millis(150));
            }
        }
        crate::play::trade::note_screen(player, "insert");
    }
    let set = done(player)?;
    log_info!(LOG, "{name}: {thing} {} {of}", if set { "is in" } else { "did not go into" });
    if let Some(close) = Screen::new(player.bridge.ui()?).widget(window.name).and_then(|w| w.named(window.close)).map(|b| b.id) {
        player.bridge.ui_act(&json!({ "click": { "id": close } }))?;
    }
    Ok(set)
}

/// How long the game is given to lay a pack open beside the window before it is opened by its key.
const PACK_OPENS: Duration = Duration::from_millis(900);
/// How long the window is given to follow the hand that draws it aside.
const BUDGES: Duration = Duration::from_millis(2000);
/// How many times a pack is scrolled for what lies beyond its list's edge, and by how many turns of the wheel each time.
const SCROLLS: usize = 12;
/// See [`SCROLLS`].
const SCROLL: i32 = 2;

/// The part of the screen that shows the list the cell at `at` is one of, whether the cell is in view there or scrolled out of it.
fn list_over(screen: &Screen, at: [f64; 2]) -> Option<[f64; 4]> {
    let here = |node: &Node| node.centre().is_some_and(|c| (c[0] - at[0]).abs() < 1.0 && (c[1] - at[1]).abs() < 1.0);
    let lists = screen.walk().into_iter().filter(|n| n.kind == "ScrollContentPresenter" && n.walk().into_iter().any(here));
    lists.filter_map(|n| n.rect).min_by(|a, b| (a[2] * a[3]).total_cmp(&(b[2] * b[3])))
}

/// Whether the spot `at` lies in view in the list shown at `[left, top, wide, high]`.
fn in_list([_, top, _, high]: [f64; 4], at: [f64; 2]) -> bool {
    at[1] > top && at[1] < top + high
}

/// Of the places `all` one thing is shown at, the first in view in its list (`list` tells where that is shown), else one of no list, else the first.
fn best_shown(all: &[[f64; 2]], list: &dyn Fn([f64; 2]) -> Option<[f64; 4]>) -> Option<[f64; 2]> {
    let seen = |at: &&[f64; 2]| list(**at).is_some_and(|list| in_list(list, **at));
    all.iter().find(seen).or_else(|| all.iter().find(|at| list(**at).is_none())).or(all.first()).copied()
}

/// Drags what lies at `from` on the screen to `to`, the screen's own places `scale` times those of its tree.
fn drag(player: &Player, from: [f64; 2], to: [f64; 2], scale: f64) -> Result<(), BridgeError> {
    let dot = |[x, y]: [f64; 2]| [(x * scale).round() as i64, (y * scale).round() as i64];
    let half = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
    player.bridge.input(&json!([
        { "move": dot(from) }, { "wait": 4 }, { "mouse_down": dot(from) }, { "wait": 4 }, { "move": dot([from[0] + 8.0, from[1] + 8.0]) }, { "wait": 4 },
        { "move": dot(half) }, { "wait": 4 }, { "move": dot(to) }, { "wait": 6 }, { "mouse_up": dot(to) }, { "wait": 6 }
    ]))?;
    Ok(())
}

/// How far the window's frame reaches beyond its outermost parts, in the tree's own points.
const FRAME: f64 = 30.0;

/// The ground the forge's window covers: left, top, right and bottom.
fn covers(screen: &Screen, window: &Window) -> Option<[f64; 4]> {
    let widget = screen.widget(window.name)?;
    // (Its parts tell less than its frame, which reaches a hundred and eighty points beyond them to the left: the rune's cell lay under it, and the window was dragged along for it, three times,
    // 2026-12-29.)
    if let Some([left, top, wide, high]) = widget.named("DragableWidget").and_then(|w| w.rect) {
        return Some([left, top, left + wide, top + high]);
    }
    let parts: Vec<[f64; 4]> = ["Title", window.place, window.close, window.button].iter().filter_map(|name| widget.named(name)?.rect).collect();
    let least = |of: &dyn Fn(&[f64; 4]) -> f64| parts.iter().map(of).reduce(f64::min);
    let most = |of: &dyn Fn(&[f64; 4]) -> f64| parts.iter().map(of).reduce(f64::max);
    Some([least(&|r| r[0])? - FRAME, least(&|r| r[1])? - FRAME, most(&|r| r[0] + r[2])? + FRAME, most(&|r| r[1] + r[3])? + FRAME])
}

/// Where the window over `[left, top, right, bottom]` is to be drawn to by the point `at` of it, for what lies under that point to be clear of it: up, or to the left where there is no room.
/// None where it lies clear.
fn off_it([left, top, right, bottom]: [f64; 4], at: [f64; 2]) -> Option<[f64; 2]> {
    if at[0] < left || at[0] > right || at[1] < top || at[1] > bottom {
        return None;
    }
    let up = bottom - at[1] + FRAME;
    Some(if top - up > 0.0 { [at[0], at[1] - up] } else { [at[0] - (right - at[0]) - FRAME, at[1]] })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_is_taken_where_it_is_in_view() {
        let list = |at: [f64; 2]| (at[0] < 600.0).then_some([199.0, 262.0, 317.0, 650.0]);
        assert_eq!(best_shown(&[[277.5, 965.5], [1048.5, 523.5]], &list), Some([1048.5, 523.5]), "not below its list's edge");
        assert_eq!(best_shown(&[[277.5, 965.5]], &list), Some([277.5, 965.5]), "where it is shown nowhere else");
        assert_eq!(best_shown(&[[1048.5, 523.5], [277.5, 500.0]], &list), Some([277.5, 500.0]));
        assert_eq!(best_shown(&[], &list), None);
    }

    #[test]
    fn the_hardiest_draws_grym_on_whoever_leads() {
        let party = |of: &[(i64, &str)]| of.iter().map(|(hp, who)| (*hp, who.to_string())).collect::<Vec<_>>();
        let posts = Posts::of(party(&[(110, "Karlach"), (38, "Shadowheart"), (52, "Laezel"), (43, "Wyll")]), "Karlach").unwrap();
        assert_eq!((posts.drawer.as_str(), posts.warden.as_str()), ("Karlach", "Laezel"));
        assert_eq!(posts.others, ["Shadowheart", "Wyll"]);
        // (A host who is not keeps to the lever.)
        let posts = Posts::of(party(&[(110, "Karlach"), (38, "Shadowheart"), (52, "Laezel"), (60, "Wyll")]), "Wyll").unwrap();
        assert_eq!((posts.drawer.as_str(), posts.warden.as_str(), posts.others[0].as_str()), ("Karlach", "Laezel", "Wyll"));
        assert_eq!(Posts::of(party(&[(110, "Karlach"), (38, "Shadowheart")]), "Karlach"), None);
    }

    #[test]
    fn the_cave_begins_across_the_jump_and_the_marks_tell_it_from_the_rim() {
        // (The chest of the monk's amulet, by which the walkthrough tells that all are over.)
        let chest = [-627.6, -3.3, 221.6];
        let off = |at: Pos| ((at[0] - chest[0]).powi(2) + (at[1] - chest[1]).powi(2) + (at[2] - chest[2]).powi(2)).sqrt();
        assert!(off(LEAP.1) < 54.0 && off(LEAP.0) > 55.5);
        assert!(in_the_cave(LEAP.1) && in_the_cave([-600.0, -7.5, 221.0]) && in_the_cave(chest));
        assert!(!in_the_cave(LEAP.0) && !in_the_cave(HUB) && !in_the_cave(SHORE));
        // (A jump all four made on 2026-12-29, and from the rim, not from its shore.)
        assert!(flat_distance(LEAP.0, LEAP.1) < 5.4 && LANDINGS.iter().all(|at| flat_distance(LEAP.0, *at) < OVER) && flat_distance(LEAP.0, SHORE) < 17.0);
    }

    #[test]
    fn the_window_is_drawn_off_what_lies_under_it() {
        // (The window of 2026-12-25 with the ore under its button, and the pack's cells beside it.)
        let window = [1009.0, 420.0, 1403.0, 772.0];
        let off = off_it(window, [1278.5, 709.5]).unwrap();
        assert_eq!(off, [1278.5, 617.0]);
        let moved = off[1] - 709.5;
        assert!(window[3] + moved < 709.5);
        assert_eq!(off_it(window, [1450.0, 709.5]), None);
        // (High on the screen it goes to the left.)
        let off = off_it([1009.0, 20.0, 1403.0, 372.0], [1278.5, 309.5]).unwrap();
        assert!(1403.0 + off[0] - 1278.5 < 1278.5 && off[1] == 309.5);
    }
}
