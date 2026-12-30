//! The doors: which closed one stands in a walk's way, and the opening of it (or the striking, where it is jammed).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::LOG;
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::map::grid::{place_of, Grid, CELL};
use crate::map::{barrier, LevelMap};
use crate::play::story::loot::lock::{self, Picked};
use crate::play::story::Goal;
use crate::play::Player;

/// How many blows a jammed door is given before the way goes round it.
const DOOR_BLOWS: u32 = 6;
/// How long a door found open is taken to stay open.
const DOOR_AGE: Duration = Duration::from_secs(20);
/// What a door that no hand opens has in its name.
const SECRET_DOOR: &str = "SecretDoor";
/// A door of the Blighted Village that is one to the eye alone: no hand opened it in twelve tries, six seconds at each of four comings by (2026-12-28).
const PAINTED_DOOR: &str = "BLD_Village_House_Door_A_Wood_Scenery_B_001_b84d7899";
/// The name every one of the Soft-Step trial's two moving walls carries: they slide by a button or a lever, the game does
/// not read their open state, and a way runs through the gap they leave, so they are not counted shut.
const MOVING_WALL: &str = "S_SHA_LightTrial_SecretDoor_00";
/// What the names of membranes grown across a way hold, and of the story's walls built to be broken (Last Light's cellar
/// is walled off from the meenlocks' lair): no hand opens them, a blow does.
const MEMBRANE: [&str; 2] = ["Membrane", "BreakableWall"];
/// What the names of the story's crumbling walls hold.
pub(super) const CRUMBLING: [&str; 2] = ["CrackedWall", "Wall_Breakable"];
/// How many shots a wall built to be broken is given (one of twenty-two hit points took four a shot).
const WALL_SHOTS: u32 = 10;
/// How many times a door is tried before it counts as one that stays shut.
const DOOR_TRIES: u32 = 3;
/// How often the level's doors are asked how they stand, for the ways to go round those that stay shut.
const SURVEY: Duration = Duration::from_secs(20);
/// How often they are asked while the way walked ends short of its target. (Mirie's leave unlocks the door of the House of Grief's Mapping Room: asked about a moment
/// before, it stood shut to the ways for twenty seconds more, the party paced before it, travelled out by the map and walked back, a minute in all, 2026-12-28.)
const SHORT_SURVEY: Duration = Duration::from_secs(4);
/// How long what was found of a locked door's being opened unseen is taken to hold.
const WATCHED_FOR: Duration = Duration::from_secs(900);
/// How much of one step the judging of locked doors may take: all of them at once stood the party for eleven seconds.
const JUDGING: Duration = Duration::from_millis(1200);
/// How soon the survey goes on where it had to leave doors unjudged.
const SOON: Duration = Duration::from_secs(3);
/// How near a locked door somebody stands for whoever picked it to be seen, as the ways are planned, in metres.
const ONLOOKERS: f64 = 15.0;
/// How many questions [`survey`] asks about each door.
const SURVEY_ASKS: usize = 5;
/// How much longer than another door a locked one that stays shut is walked round.
const LOCKED_LONGER: Duration = Duration::from_secs(25 * 60);
/// How long a door tried is given to open before it is tried again, in the game's time (it swings open over a second
/// or two).
const DOOR_SWINGS: Duration = Duration::from_secs(3);
/// The least of that in the bot's own time.
const LEAST_SWINGS: Duration = Duration::from_millis(1200);
/// The gates no hand opens: their keeper opens them to a party that stands near, else only the winch above does (the
/// Emerald Grove's portcullis, before and after the goblins broke it).
const KEPT_GATES: [&str; 2] = ["S_DEN_Gate_567055bf-ffeb-4236-8a61-e53877397fde", "S_DEN_RepairedGate_de5708cf-758e-47d2-aef7-b7d7162ba69e"];
/// The mark of the hag lair's gnarled door in its name: an illusion one walks right through, whatever was said to it (its scripts,
/// Act1_HAG_HagLair_TalkingDoor.txt, open the way to whoever steps up to it).
const TALKING_DOOR: &str = "HagLair_TalkingDoor";
/// The level of a party that is ready for the hag behind it: to one below it the door is a door that stays shut.
const READY_FOR_THE_HAG: i64 = 5;
/// How long the keeper of such a gate is waited for.
const KEEPER: Duration = Duration::from_secs(12);
/// How near the line of a walk a closed door stands to bar it.
const DOOR_BARS: f64 = 1.6;
/// How far past a door a walk must lead to go through it (a walk up to a door ends before it).
const PAST_DOOR: f64 = 0.8;

/// The gates a lever beside them works, whose names say neither door nor gate (each: its level, itself, its levers, one
/// on each side). The Dank Crypt's metal gate was walked into again and again: the map did not know it stood there. Nor did it
/// of the wall that slides before the tunnels under the Open Hand Temple: a button outside (it opens with both buttons pressed,
/// and once it was opened so, one of them let go and pressed again), a lever inside. Sent across it, the host was led by the engine
/// up the tunnels' ladder instead, out of the cellar and into it again.
const LEVERED: [(&str, &str, [&str; 2]); 3] = [
    (
        "WLD_Main_A",
        "S_CHA_FL1_MetalGateReplacement_1c9609ee-fc96-4826-bac1-856a609564ac",
        ["S_CHA_FL1_MetalLever_41140570-efdb-44d0-8943-8ea29584dd42", "S_CHA_FL1_MetalLever_2_7c41cd46-c233-438c-ad5b-03d79cac9a44"],
    ),
    (
        "BGO_Main_A",
        "S_WYR_OpenHand_CellarSlidingWall_ede4a888-0e7e-4bfc-97e2-3da1e38f08d4",
        ["S_WYR_OpenHand_CellarButton_001_1fd64a84-c26c-4253-9655-945926ee2790", "S_WYR_OpenHand_SecretTunnelsLever_f5efd4db-0271-477a-b477-6f9afce9085b"],
    ),
    // (The closet at the head of the ladder out of Mystic Carrion's lair, its lever within: up that ladder and led back down it by the game, twice over, 2026-12-27.)
    (
        "CTY_Main_A",
        "S_AncientLairExitSlidingWall_A_445c246c-0d4a-4113-a853-88c118272ca5",
        ["S_Lever_AncientLairExitSlidingWall_A_972994d6-61e0-4fb0-8afb-ec7c9255c1d9", "S_Lever_AncientLairExitSlidingWall_A_972994d6-61e0-4fb0-8afb-ec7c9255c1d9"],
    ),
];
/// How near a gate with its only lever on the far side the party has to be for the ways to go round it, in metres: from farther off it may come out by that side.
const ABOUT_GATE: f64 = 200.0;
/// What a levered gate has in its name that slides open by its lever, never locked.
const SLIDING: &str = "SlidingWall";

/// What a door that leads to the party's camp has in its name: used, it brings the whole party there at once, from wherever they
/// stand. No walk goes through one: the Elfsong's lay on a way of seven kilometres, and the party was brought to its camp and back
/// three times in a minute (2026-12-16).
const TO_CAMP: [&str; 2] = ["DoorToCamp", "Door_ToCamp"];

/// Whether `door` leads to the party's camp, and to nowhere a walk goes.
pub(super) fn to_camp(door: &str) -> bool {
    TO_CAMP.iter().any(|word| door.contains(word))
}

/// How far from its target a way ends at most that does arrive, in metres.
const FALLS_SHORT: f64 = 3.0;

/// How the level's doors were last found to stand.
#[derive(Debug, Clone, Default)]
pub(super) struct Survey {
    /// when they are next to be asked about
    due: Option<Instant>,
    /// those kept off for standing shut, by what was found
    barred: BTreeSet<String>,
    /// whether each locked one asked about may be opened unseen, and when that was found
    openable: BTreeMap<String, (Instant, bool)>,
    /// the door the story has the party break down, as of the last step
    attacked: Option<&'static str>,
    /// whether the party is one that walks through the hag's gnarled door
    ready: bool,
    /// those seen slid aside since the level was first looked at
    aside: BTreeSet<String>,
    /// the step of the story pursued as they were last asked about
    step: &'static str,
}

impl Survey {
    /// Whether `door` is one of those kept off.
    pub(super) fn bars(&self, door: &str) -> bool {
        self.barred.contains(door)
    }

    /// The doors are asked about anew at the next step: one was just opened.
    pub(super) fn anew(&mut self) {
        self.due = None;
    }
}

/// Opens the ways through a door the story had broken down, at the first step of what comes after it: the gap it stood in is asked of the game anew, and the door
/// of fire behind it, kept off till now, is no bar on the way to the one it burns for. (Benryn lay three metres behind the door just broken, under his beam, and
/// the party went a hundred and eighteen metres round to him: he burned sixteen seconds after the door fell, four times over: "i think someone ally died fix
/// it", the user, 2026-12-23.)
fn broken_through(player: &mut Player) {
    let goal = player.story.current().map(|o| o.goal);
    let attacked = match goal {
        Some(Goal::Attack(door)) if is_called_one(door) => Some(door),
        _ => None,
    };
    let before = std::mem::replace(&mut player.travel.chart.survey.attacked, attacked);
    if before.is_none() || before == attacked {
        return;
    }
    let target = goal.as_ref().and_then(crate::play::story::target).unwrap_or_default().to_string();
    player.travel.chart.shut.retain(|id, _| !burns_for(id, &target));
    if let Some(door) = before {
        player.travel.chart.shut.remove(door);
    }
    super::passages::gaps_anew(player);
    player.travel.chart.way = None;
}

/// Whether `door` is one with fire behind it that burns for `target`: it is named for them.
fn burns_for(door: &str, target: &str) -> bool {
    door.split_once(BACKDRAFT).is_some_and(|(owner, _)| !owner.is_empty() && target.starts_with(owner))
}

/// Asks the game how the level's doors stand, now and then, and keeps the ways off those that stay shut before a step
/// is taken towards them: a secret door or wall that is closed, and a locked door that cannot be opened unseen. Ways
/// planned through them cost the party walks of a hundred metres and more to a shut door and back again.
pub(super) fn survey(player: &mut Player) -> Result<(), BridgeError> {
    broken_through(player);
    // (A step done may be what opened one: the panel behind the statues of Lathander slid into the floor as the second was turned, was asked about eighteen seconds later, and the party had set
    // out for the monastery by the map meanwhile, a hundred metres the wrong way, 2026-12-29.)
    let step = player.story.current().map_or("", |o| o.name);
    if std::mem::replace(&mut player.travel.chart.survey.step, step) != step {
        player.travel.chart.survey.due = None;
    }
    let falls_short = player.travel.chart.way.as_ref().is_some_and(|way| way.short > FALLS_SHORT);
    if player.travel.chart.survey.due.is_some_and(|due| Instant::now() + if falls_short { SURVEY - SHORT_SURVEY } else { Duration::ZERO } < due) {
        return Ok(());
    }
    player.travel.chart.survey.due = Some(Instant::now() + SURVEY);
    let mut doors: Vec<String> = player.travel.chart.fixtures.doors.iter().map(|(door, _)| door.clone()).chain(player.travel.chart.fixtures.secrets.iter().cloned()).collect();
    doors.sort();
    doors.dedup();
    let asks: Vec<Value> = doors
        .iter()
        .flat_map(|d| {
            let ask = |query: &str| json!({ "query": query, "args": [d, null] });
            [json!({ "query": "GetPosition", "args": [d, null, null, null] }), ask("IsOpened"), ask("IsLocked"), ask("IsDestroyed"), ask("IsOnStage")]
        })
        .collect();
    let answers = player.bridge.batch(&asks)?;
    let said = |k: usize, at: usize| answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer(&format!("/args/{at}"))).and_then(Value::as_f64);
    let mut barred = BTreeSet::new();
    if doors.iter().any(|door| door.contains(TALKING_DOOR)) {
        player.travel.chart.survey.ready = crate::play::story::walkthrough::progress::party_at_least(player, READY_FOR_THE_HAG)?;
    }
    keys_come(player)?;
    let (began, mut unjudged) = (Instant::now(), false);
    // (Who stands about each locked door that is to be judged is asked at once, not door by door.)
    let judged_anew = |door: &String| player.travel.chart.survey.openable.get(door).is_none_or(|(at, _)| at.elapsed() >= WATCHED_FOR);
    let locked: Vec<String> = doors
        .iter()
        .enumerate()
        .filter(|(i, door)| said(SURVEY_ASKS * i + 2, 1) == Some(1.0) && said(SURVEY_ASKS * i + 1, 1) != Some(1.0) && judged_anew(door))
        .map(|(_, door)| door.clone())
        .collect();
    player.bridge.characters_around_ahead(&locked, lock::WITNESS)?;
    player.bridge.characters_around_ahead(&locked, ONLOOKERS)?;
    for (i, door) in doors.iter().enumerate() {
        let first = SURVEY_ASKS * i;
        let (Some(x), Some(y), Some(z)) = (said(first, 1), said(first, 2), said(first, 3)) else { continue };
        let at = [x, y, z];
        let flag = |k: usize| said(first + k, 1) == Some(1.0);
        let slid = slid_from(player, door, at) || stands_aside(player, door)?;
        let closed = !flag(1) && !flag(3) && said(first + 4, 1) != Some(0.0) && !slid;
        // (The game tells of none that it opened.)
        if slid && player.travel.chart.survey.aside.insert(door.clone()) {
            log_info!(LOG, "{door} has slid aside: the ways through it are looked for");
            player.state.opened.push(door.clone());
        }
        // (The hag's gnarled door with them: locked, it was held for one to be picked, and the party walked 530 m to its foot to be told that only its own talk
        // opens it, 2026-12-23.)
        if seen_through(player, door) {
            continue;
        }
        let secret = door.contains(SECRET_DOOR) || door.contains(TALKING_DOOR) || door.starts_with(PAINTED_DOOR) || player.travel.chart.fixtures.secrets.contains(door);
        let held = crate::play::story::explore::door_held(player, door) || closed && no_lever_here(player, door, at)?;
        let mut locked_to_us = || -> Result<bool, BridgeError> {
            let judged = openable(player, door, began.elapsed() < JUDGING)?;
            unjudged |= judged.is_none();
            // (Not judged yet: taken to stand shut until it is.)
            Ok(!judged.unwrap_or(false))
        };
        if to_camp(door) || held || closed && !door.starts_with(MOVING_WALL) && (secret || (flag(2) && locked_to_us()?)) {
            player.travel.chart.shut.insert(door.clone(), (at, Instant::now()));
            barred.insert(door.clone());
        }
    }
    if unjudged {
        player.travel.chart.survey.due = Some(Instant::now() + SOON);
    }
    let before = std::mem::replace(&mut player.travel.chart.survey.barred, barred);
    if before != player.travel.chart.survey.barred {
        for door in before.difference(&player.travel.chart.survey.barred) {
            player.travel.chart.shut.remove(door);
        }
        let newly: Vec<&String> = player.travel.chart.survey.barred.difference(&before).take(3).collect();
        log_info!(LOG, "{} doors of the level stand shut to the party: the ways go round them (newly: {newly:?})", player.travel.chart.survey.barred.len());
        // (A way is found again only for a door newly shut: one found open takes nothing from the way walked, and the way
        // dropped for each, as they were judged one after another, was found afresh every few seconds.)
        // (But one that ends short of its target: the door found open may be what it ended at. The host stood before the open door of Tolna's
        // office for a quarter of a minute by a way found while it was shut, and gave the vault behind it up, 2026-12-17.)
        // (And the gap a door stood in is a way only once the game is asked of it again: before Nettie's library, its door opened a moment after the gaps were asked about, the
        // party paced for half a minute and gave her oath up, 2026-12-23.)
        if before.difference(&player.travel.chart.survey.barred).next().is_some() {
            super::passages::gaps_anew(player);
        }
        let falls_short = player.travel.chart.way.as_ref().is_some_and(|way| way.short > FALLS_SHORT);
        if falls_short || player.travel.chart.survey.barred.difference(&before).next().is_some() {
            player.travel.chart.way = None;
            player.story.waypoints.forget_walks();
        }
    }
    Ok(())
}

/// Cells open to a ledge behind them and locked before: no way leads through one. (The grove's prison, where the goblin Sazza sits: the party jumped down into it on its way from the camp to the
/// traders, and stood before its lock for forty seconds, 2026-12-26.)
const CELLS: [&str; 1] = ["S_DEN_GoblinCageDoor_208e7554-1199-4737-b107-b3c1ccddd588"];

/// Whether the locked `door` may be opened by the party: by a lever, or picked or broken with nobody to see it. It is
/// judged anew only where `judge` allows (else what was found before holds on, and None where nothing was).
fn openable(player: &mut Player, door: &str, judge: bool) -> Result<Option<bool>, BridgeError> {
    if CELLS.iter().any(|cell| same(cell, door)) {
        return Ok(Some(false));
    }
    if LEVERED.iter().any(|g| same(g.1, door)) {
        return Ok(Some(true));
    }
    let known = player.travel.chart.survey.openable.get(door).map(|(at, open)| (at.elapsed() < WATCHED_FOR, *open));
    match known {
        Some((fresh, open)) if fresh || !judge => return Ok(Some(open)),
        None if !judge => return Ok(None),
        _ => {}
    }
    let Some(host) = player.story.host().map(str::to_string) else { return Ok(Some(true)) };
    // (The key's holder is asked about only as the door is judged: asked of every shut door at each survey, one request
    // each, a load stood the party half a minute.)
    let open = key_held(player, door)?
        || UNDER_FOG.iter().any(|d| same(d, door))
        || ((lock::pickable(player, &host, door)? || lock::breakable(player, door)?) && lock::forbidden_hidden(player, door, door)?.is_none() && !lock::watched_over(player, door, ONLOOKERS)?);
    player.travel.chart.survey.openable.insert(door.to_string(), (Instant::now(), open));
    Ok(Some(open))
}

/// The doors the story names that stand on `level` and that the level's files do not list (the monastery's main gate
/// among them), and the levered gates there.
pub(super) fn unlisted(player: &Player, map: &LevelMap, level: &str) -> Result<Vec<String>, BridgeError> {
    let listed: HashSet<&str> = map.objects.iter().map(|o| o.guid.as_str()).collect();
    let named: Vec<&String> = map.story_doors.iter().filter(|d| !listed.contains(guid(d))).collect();
    let asks: Vec<Value> = named.iter().flat_map(|d| [json!({ "query": "IsItem", "args": [d, null] }), json!({ "query": "GetRegion", "args": [d, null] })]).collect();
    let answers = player.bridge.batch(&asks)?;
    let arg = |k: usize| answers.get(k).and_then(|a| a.pointer("/args/1"));
    let mut out: Vec<String> =
        named.iter().enumerate().filter(|(i, _)| arg(2 * i).and_then(Value::as_i64) == Some(1) && arg(2 * i + 1).and_then(Value::as_str) == Some(level)).map(|(_, d)| (*d).clone()).collect();
    out.extend(LEVERED.iter().filter(|g| g.0 == level).map(|g| g.1.to_string()));
    Ok(out)
}

/// Has the doors found locked to the party judged anew whose key one of it has come to hold since, all asked about at once. (Helsik
/// hands over the key of the room above her shop, and the door was taken to stay shut for a quarter of an hour more: the party went
/// over the roofs of half the street to the room's balcony, 2026-12-17.)
fn keys_come(player: &mut Player) -> Result<(), BridgeError> {
    let chart = &player.travel.chart;
    let Some(map) = chart.maps.peek(&chart.fixtures.level) else { return Ok(()) };
    let shut: BTreeSet<&str> = chart.survey.openable.iter().filter(|(_, (_, open))| !open).map(|(door, _)| guid(door)).collect();
    let words: BTreeMap<&str, &str> = map.objects.iter().filter(|o| shut.contains(o.guid.as_str())).filter_map(|o| Some((o.key.as_deref()?, o.guid.as_str()))).collect();
    let keys: Vec<(String, String)> =
        map.objects.iter().filter(|o| !shut.contains(o.guid.as_str())).filter_map(|o| o.key.as_deref().filter(|word| words.contains_key(word)).map(|word| (o.id(), word.to_string()))).collect();
    if keys.is_empty() {
        return Ok(());
    }
    let asks: Vec<Value> = keys.iter().map(|(key, _)| json!({ "query": "GetFirstInventoryOwnerCharacter", "args": [key, null] })).collect();
    let party = crate::play::story::party(player)?;
    let answers = player.bridge.batch(&asks)?;
    let held: BTreeSet<String> = keys
        .into_iter()
        .zip(&answers)
        .filter(|(_, answer)| answer.pointer("/args/1").and_then(Value::as_str).is_some_and(|holder| party.iter().any(|member| same(member, holder))))
        .map(|((_, word), _)| word)
        .collect();
    let opened: Vec<String> = {
        let chart = &player.travel.chart;
        let Some(map) = chart.maps.peek(&chart.fixtures.level) else { return Ok(()) };
        let theirs: BTreeSet<&str> = map.objects.iter().filter(|o| o.key.as_ref().is_some_and(|word| held.contains(word))).map(|o| o.guid.as_str()).collect();
        chart.survey.openable.iter().filter(|(door, (_, open))| !open && theirs.contains(guid(door))).map(|(door, _)| door.clone()).collect()
    };
    for door in opened {
        log_info!(LOG, "the party has come by the key of {door}: the ways lead through it again");
        player.travel.chart.survey.openable.remove(&door);
    }
    Ok(())
}

/// Whether one of the party holds the key of `door`: an item that carries the same word as the lock.
fn key_held(player: &mut Player, door: &str) -> Result<bool, BridgeError> {
    let Some(map) = player.travel.chart.maps.peek(&player.travel.chart.fixtures.level) else { return Ok(false) };
    let Some(word) = map.objects.iter().find(|o| same(&o.guid, door)).and_then(|o| o.key.clone()) else { return Ok(false) };
    let keys = map.objects.iter().filter(|o| o.is_key() && o.key.as_ref() == Some(&word) && !same(&o.guid, door));
    let asks: Vec<Value> = keys.map(|o| json!({ "query": "GetFirstInventoryOwnerCharacter", "args": [o.id(), null] })).collect();
    if asks.is_empty() {
        return Ok(false);
    }
    let party = crate::play::story::party(player)?;
    let answers = player.bridge.batch(&asks)?;
    Ok(answers.iter().filter_map(|a| a.pointer("/args/1").and_then(Value::as_str)).any(|holder| party.iter().any(|member| same(member, holder))))
}

/// Whether the shut `door` has a lever on one side alone, and the party stands before the other.
fn no_lever_here(player: &Player, door: &str, at: Pos) -> Result<bool, BridgeError> {
    if !LEVERED.iter().any(|g| same(g.1, door) && g.2[0] == g.2[1]) {
        return Ok(false);
    }
    let Some(host) = player.story.host() else { return Ok(false) };
    let near = player.bridge.position(host)?.is_some_and(|here| flat_distance(here, at) < ABOUT_GATE);
    Ok(near && lever_of(player, host, door)?.is_none())
}

/// The lever of the levered gate `door` on the side of it `who` stands on; None for any other door.
fn lever_of(player: &Player, who: &str, door: &str) -> Result<Option<&'static str>, BridgeError> {
    let Some((_, _, levers)) = LEVERED.iter().find(|g| same(g.1, door)) else { return Ok(None) };
    let Some(leaf) = player.travel.chart.fixtures.leaves.get(door).copied() else { return Ok(None) };
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    for lever in levers {
        // (A button yet hidden, behind a shield on the wall, is none to press.)
        if player.bridge.is("IsOnStage", lever)? && player.bridge.position(lever)?.is_some_and(|at| super::ladders::same_side(leaf, from, at)) {
            return Ok(Some(lever));
        }
    }
    Ok(None)
}

/// The locked doors somebody always looks at that a way goes through all the same: their lock is picked under a fog of the party's own
/// ([`super::passages::out_of_sight`]). Priestess Gut's chapel, before which her trader's guard stands for good, is the way to the moon disks for a
/// party her tribe lets pass (taken to stand shut, the party left the temple again by the map, 2026-12-22).
const UNDER_FOG: [&str; 1] = ["S_GOB_GoblinPriest_ChapelDoor_965b910b-f20f-4ea7-8756-4b2ff6b9a702"];

/// What the name of a door with fire behind it holds (it bursts out at whoever opens it).
const BACKDRAFT: &str = "_DoorSurge_";

/// Opens the closed `door` (at `at`) in reach of `who`; false once it is taken to stay shut (the way then goes round
/// it, or ends before it, for a while).
pub(super) fn try_door(player: &mut Player, who: &str, door: &str, at: Pos, name: &str) -> Result<bool, BridgeError> {
    // (The walk that brought the host here is over: it stands before the door while the door opens, and a walker that
    // stands is a walk stalled, its way found again and the door tried again, three times and it was a door that stays
    // shut.)
    player.travel.walk = None;
    if to_camp(door) {
        log_info!(LOG, "{name}: {door} leads to the camp, not on: going another way");
        player.travel.chart.shut.insert(door.to_string(), (at, Instant::now()));
        return Ok(false);
    }
    // (Nor a door with fire behind it, that bursts out at whoever opens it: Benryn's in the burning inn threw Wyll back in flames on the
    // way to the counsellor, 2026-12-17; it is opened only on the way to him.)
    let for_it = player.story.current().and_then(|o| crate::play::story::target(&o.goal)).is_some_and(|t| burns_for(door, t));
    if door.contains(BACKDRAFT) && !for_it {
        log_info!(LOG, "{name}: {door} has fire behind it: going another way");
        player.travel.chart.shut.insert(door.to_string(), (at, Instant::now()));
        return Ok(false);
    }
    // (Nor the hag's gnarled door, for a party that does not walk through it yet: the explorer picked its lock and went through its greeting with the first
    // answers, and the door's menu was nothing but "Leave." after, the party stood at it doing nothing, 2026-12-19.)
    let wanted = player.story.current().and_then(|o| crate::play::story::target(&o.goal)).is_some_and(|t| same(t, door));
    if door.contains(TALKING_DOOR) && !wanted {
        log_info!(LOG, "{name}: {door} is the hag's, and the party is not ready for her: going another way");
        player.travel.chart.shut.insert(door.to_string(), (at, Instant::now()));
        return Ok(false);
    }
    // (Used by hand, as it was three times over, a kept gate does nothing: the party then took the long way round.)
    if KEPT_GATES.iter().any(|gate| same(gate, door)) {
        return Ok(wait_for_keeper(player, door, at, name));
    }
    let (mut tries, when) = player.travel.chart.tries.get(door).copied().map_or((0, None), |(n, at)| (n, Some(at)));
    // (Tried a moment ago: it may be swinging open yet. Or only just come to, after a walk up to it: used once more as it swung, the cellar's door was shut
    // again, and opened by a third, 2026-12-23.)
    let swings = DOOR_SWINGS.div_f64(player.speed.max(1.0)).max(LEAST_SWINGS);
    let tried = when.is_some_and(|at| at.elapsed() < swings) || player.state.last_use.as_ref().is_some_and(|(used, at)| same(used, door) && at.elapsed() < swings);
    if tried && !crate::play::story::strikes::blows::landed(player, door)? {
        return Ok(true);
    }
    // (Boards across the way, crumbling walls and barriers of light are broken down, and no hand opens them.)
    let here = player.bridge.position(who)?.unwrap_or(at);
    if let Some((what, spots)) = super::ladders::broken_by(door, here) {
        if crate::play::story::strikes::blows::break_down(player, who, &what, &spots, name)? {
            player.travel.chart.tries.insert(door.to_string(), (tries, Instant::now()));
            return Ok(true);
        }
        player.travel.chart.shut.insert(door.to_string(), (at, Instant::now()));
        return Ok(false);
    }
    // (A membrane is no door to a hand either, and gives way to a blow. A wall built to be broken takes no blow the game
    // is ordered (an attack on it is let drop, the cellar's wall measured so): it is shot at, a few hit points a shot, by everybody: the host's bow alone took 17 s, 2026-12-29.)
    let wall = door.contains(MEMBRANE[1]);
    if MEMBRANE.iter().any(|m| door.contains(m)) && tries < if wall { WALL_SHOTS } else { DOOR_TRIES } {
        player.travel.chart.tries.insert(door.to_string(), (tries + 1, Instant::now()));
        log_info!(LOG, "{name}: {who} strikes {door} down");
        if wall {
            for by in crate::play::story::party(player)? {
                player.bridge.use_spell(&by, crate::play::combat::tactics::SHOT, door)?;
            }
        } else {
            player.bridge.attack(who, door)?;
        }
        return Ok(true);
    }
    // (A levered gate is opened by its lever, pulled only while the gate is locked: another pull would shut it again. One that
    // slides is never locked: it stands open or shut.)
    if tries < DOOR_TRIES && (door.contains(SLIDING) || player.bridge.is("IsLocked", door)?) {
        if let Some(lever) = lever_of(player, who, door)? {
            player.travel.chart.tries.insert(door.to_string(), (tries + 1, Instant::now()));
            log_info!(LOG, "{name}: {who} pulls {lever} to open {door}");
            player.bridge.use_item(who, lever, "bg3bot_door")?;
            return Ok(true);
        }
    }
    // (With its key in the party's hands, a locked door is simply opened, as a player's character does.)
    if player.bridge.is("IsLocked", door)? && key_held(player, door)? {
        crate::play::story::loot::keys::turn(player, who, door, name)?;
        player.travel.chart.tries.insert(door.to_string(), (tries, Instant::now()));
        return Ok(true);
    }
    // (A locked door that blows break is broken down by the whole party, where nobody could see it done.)
    if !door.contains(SECRET_DOOR) && player.bridge.is("IsLocked", door)? && lock::batter(player, who, door, name)? {
        player.travel.chart.tries.insert(door.to_string(), (tries, Instant::now()));
        return Ok(true);
    }
    // (Any other is picked: a try is waited for like a door's swing.)
    let mut picked = false;
    if !door.contains(SECRET_DOOR) && player.bridge.is("IsLocked", door)? {
        match lock::pick(player, who, door)? {
            Picked::Underway => {
                player.travel.chart.tries.insert(door.to_string(), (tries, Instant::now()));
                return Ok(true);
            }
            Picked::Open => {
                log_info!(LOG, "{name}: the lock of {door} is open");
                picked = true;
            }
            Picked::No(why) => {
                if super::passages::out_of_sight(player, who, door, why, name)? {
                    player.travel.chart.tries.insert(door.to_string(), (tries, Instant::now()));
                    return Ok(true);
                }
                log_info!(LOG, "{name}: the lock of {door} is not picked: {why}");
            }
        }
    }
    tries += 1;
    player.travel.chart.tries.insert(door.to_string(), (tries, Instant::now()));
    // (One a fire or a blow has jammed gives way to blows, not to a hand: struck instead, once a hand's try has failed
    // (the party went round the burning inn and back between tries, half a minute each).)
    let jammed = tries > 1 && tries <= DOOR_TRIES + DOOR_BLOWS && !player.bridge.is("IsLocked", door)? && damaged(player, door)?;
    if jammed && crate::play::story::strikes::blows::round(player, who, door, name)? {
        return Ok(true);
    }
    // (A secret door is no door to a hand: a device somewhere opens it, or nothing does.)
    if jammed || tries > DOOR_TRIES || door.contains(SECRET_DOOR) || (!picked && player.bridge.is("IsLocked", door)?) {
        // Locked, or the story's to open.
        log_info!(LOG, "{name}: the door {door} stays shut: going another way");
        player.travel.chart.tries.remove(door);
        // (A locked one nobody picked stays so: walked round and tried again every five minutes, it was a trip across the
        // map each time. A time yet to come reads as no time passed, so the door's keeping starts from then.)
        let from = if player.bridge.is("IsLocked", door)? {
            // (Seen to be shut to the party at the door itself, where whoever picks it may be seen though the lock is
            // not: the survey takes that for what it found, and no way is planned through it for as long.)
            player.travel.chart.survey.openable.insert(door.to_string(), (Instant::now() + LOCKED_LONGER, false));
            player.travel.chart.survey.barred.insert(door.to_string());
            Instant::now() + LOCKED_LONGER
        } else {
            Instant::now()
        };
        player.travel.chart.shut.insert(door.to_string(), (at, from));
        // (What the walks from the waypoints led through it is searched again.)
        player.story.waypoints.forget_walks();
        player.travel.chart.way = None;
        return Ok(false);
    }
    log_info!(LOG, "{name}: {who} opens the door {door}");
    player.bridge.use_item(who, door, "bg3bot_door")?;
    Ok(true)
}

/// Opens the closed door that bars `who`'s walk from `from` to `to`, where it stands within reach; whether one is
/// being opened.
pub(super) fn open_for(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<bool, BridgeError> {
    let Some(door) = closed_door(player, from, to)? else { return Ok(false) };
    let Some(at) = player.travel.chart.fixtures.doors.iter().find(|(d, _)| *d == door).map(|(_, at)| *at) else { return Ok(false) };
    if flat_distance(from, at) > super::DOOR_REACH || player.travel.chart.shut.contains_key(&door) || no_hand_for(player, who, &door)? {
        return Ok(false);
    }
    try_door(player, who, &door, at, "led")
}

/// Whether the locked `door` waits, in a fight, for another of the party than `who`: one who holds neither its key nor thieves' tools is handed none then (the game does not carry it out
/// before the fight is over), and is no reason to take the door for one that stays shut. (A summon tried the Abbey's door first: Karlach was called to it, the tools given her never came,
/// and the party stood behind it for twelve rounds, twenty-one sets of them in the Dark Urge's pack, 2026-12-24.)
fn no_hand_for(player: &mut Player, who: &str, door: &str) -> Result<bool, BridgeError> {
    Ok(player.state.in_combat() && player.bridge.is("IsLocked", door)? && !lock::equipped(player, who)? && !key_held(player, door)?)
}

/// How far from a closed door in a fight's way a member is still walked up to it, in metres.
const FIGHT_DOOR: f64 = 30.0;
/// How near a closed door in a fight's way a member is walked before it opens it, in metres.
const AT_THE_DOOR: f64 = 1.8;

/// In a fight, the closed door that bars `who`'s walk from `from` to `to`: opened where it stands within reach, else `who` is walked up to it first (no walk is
/// ordered through a closed door, and none had opened the Abbey's: the party stood thirty-five rounds against ranged cultists on its far side, 2026-12-21).
/// Whether an order was given.
pub(crate) fn open_in_the_way(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<bool, BridgeError> {
    if open_for(player, who, from, to)? {
        return Ok(true);
    }
    let Some(door) = closed_door(player, from, to)? else { return Ok(false) };
    let Some(at) = player.travel.chart.fixtures.doors.iter().find(|(d, _)| *d == door).map(|(_, at)| *at) else { return Ok(false) };
    let d = flat_distance(from, at);
    if d <= super::DOOR_REACH || d > FIGHT_DOOR || player.travel.chart.shut.contains_key(&door) {
        return Ok(false);
    }
    let k = (d - AT_THE_DOOR) / d;
    let near = [from[0] + (at[0] - from[0]) * k, from[1], from[2] + (at[2] - from[2]) * k];
    let Some(spot) = player.bridge.valid_position(near, 2.0, who)?.filter(|p| (p[1] - from[1]).abs() < 4.0) else { return Ok(false) };
    if !crate::play::story::travel::walkable(player, who, from, spot)? {
        return Ok(false);
    }
    log_info!(LOG, "{who} walks up to the closed door {door} ({d:.0} m off), in the way of the fight");
    crate::play::story::travel::walk_to(player, who, spot, "bg3bot_close_in")
}

/// Waits for the keeper of the gate `door` to open it; false once nobody has in [`KEEPER`] (the way then goes round).
fn wait_for_keeper(player: &mut Player, door: &str, at: Pos, name: &str) -> bool {
    let waited = player.travel.chart.tries.get(door).map(|(_, since)| since.elapsed());
    // (A wait begun on an earlier visit, long past, is none of this one's.)
    if waited.is_none_or(|w| w > KEEPER * 3) {
        log_info!(LOG, "{name}: waiting at {door} for its keeper to open it");
        player.travel.chart.tries.insert(door.to_string(), (1, Instant::now()));
        return true;
    }
    if waited.is_some_and(|w| w < KEEPER) {
        return true;
    }
    log_info!(LOG, "{name}: nobody opens {door}: going another way");
    player.travel.chart.tries.remove(door);
    player.travel.chart.shut.insert(door.to_string(), (at, Instant::now()));
    player.travel.chart.way = None;
    false
}

/// A door's hit points, and how many it was made with (none for what no blow touches).
fn hit_points(player: &Player, door: &str) -> Result<(i64, i64), BridgeError> {
    let hit = |query: &str| -> Result<i64, BridgeError> { Ok(player.bridge.query(query, &[json!(door), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(0)) };
    Ok((hit("GetHitpoints")?, hit("GetMaxHitpoints")?))
}

/// Whether `door` is damaged: it has hit points, and fewer than it was made with.
fn damaged(player: &Player, door: &str) -> Result<bool, BridgeError> {
    let (now, most) = hit_points(player, door)?;
    Ok(now > 0 && now < most)
}

/// How near a recorded stretch nobody is walked through a walker has to be for its walks not to be taken as across it, in metres.
const AT_WALL: f64 = 2.0;

/// How far `at` is from a stretch (a line between two spots), on the ground.
fn flat_from(at: Pos, stretch: &[Pos; 2]) -> f64 {
    let (a, b) = (stretch[0], stretch[1]);
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let length2 = dx * dx + dz * dz;
    let t = if length2 < 1e-9 { 0.0 } else { (((at[0] - a[0]) * dx + (at[2] - a[2]) * dz) / length2).clamp(0.0, 1.0) };
    ((a[0] + t * dx - at[0]).powi(2) + (a[2] + t * dz - at[2]).powi(2)).sqrt()
}

/// What bars a walk straight from `from` to `to`: a stretch the engine walks nobody through, or a closed door. No walk
/// is ever ordered across either: with no way through, the engine puts the walker on the far side at once, which no
/// player can.
pub(crate) fn barred(player: &Player, from: Pos, to: Pos) -> Result<Option<String>, BridgeError> {
    if walled(player, from, to) {
        return Ok(Some("a stretch no walk gets through".to_string()));
    }
    closed_door(player, from, to)
}

/// Whether a walk straight from `from` to `to` would cross a stretch the engine walks nobody through. (A walker
/// standing at a stretch (the engine put it there) walks off it: only a walk across it from afar is barred.)
pub(super) fn walled(player: &Player, from: Pos, to: Pos) -> bool {
    player.travel.walls.iter().any(|stretch| flat_from(from, stretch) > AT_WALL && barrier::meets(from, to, *stretch))
}

/// The spot on the floor under `p` (a door's leaf at its anchor's height), or `p` where the map has none near.
pub(super) fn floor_under(grid: &Grid, p: Pos) -> Pos {
    let (east, north) = place_of(p[0], p[2]);
    let below = grid.floors(east, north).iter().map(|&h| f64::from(h)).filter(|h| *h <= p[1] + 0.5 && *h >= p[1] - barrier::DOOR_ABOVE);
    below.max_by(f64::total_cmp).map_or(p, |h| [p[0], h, p[2]])
}

/// The farthest spot of `walk` (cells of a way, in order) that the walker at `from` (on the cell `here`) has a straight
/// line of ground to, across no stretch that is barred, else the first. (A line cut short across a barred stretch was
/// ordered and refused again and again at one ledge, though the way's own cells led down round it.)
pub(super) fn farthest_clear(player: &Player, grid: &Grid, (from, here): (Pos, crate::map::grid::Node), walk: &[Pos]) -> Option<Pos> {
    walk.iter().rev().find(|p| !walled(player, from, **p) && grid.nearest(**p, 1.0).is_some_and(|n| grid.clear(here, n))).or(walk.first()).copied()
}

/// How near a door's leaf a spot is in its doorway, in metres: whoever stands there shuts it to those behind.
const IN_DOORWAY: f64 = 1.0;
/// How much farther than its stride one who is led goes to be out of a doorway, in metres.
const THROUGH_IT: f64 = 3.0;

/// Whether `p` lies in the doorway of a door the map knows.
fn in_a_doorway(player: &Player, p: Pos) -> bool {
    let fixtures = &player.travel.chart.fixtures;
    fixtures.doors.iter().any(|(door, at)| in_height(*at, fixtures.floors.get(door).copied(), p, p) && fixtures.leaves.get(door).map_or(flat_distance(*at, p), |leaf| flat_from(p, leaf)) < IN_DOORWAY)
}

/// Where one who is led, at `from` (on the cell `here`), is sent along `ahead`, the cells of its way in order: the farthest within `stride` it has a clear
/// line to, but never a doorway: right through it, or up to it. (Lae'zel, sent four metres on, stood in the doorway of Last Light's cellar; Karlach, called
/// past her, was led by the engine the only other way it knew, up the stairs, and the whole party with her, to and fro for a minute and a half: "it kept
/// looping through doors", 2026-12-23.)
pub(super) fn led_spot(player: &Player, grid: &Grid, (from, here): (Pos, crate::map::grid::Node), ahead: &[Pos], stride: f64) -> Option<Pos> {
    let within = |reach: f64| ahead.iter().copied().take_while(|p| flat_distance(*p, from) <= reach).collect::<Vec<Pos>>();
    let near = within(stride);
    let spot = farthest_clear(player, grid, (from, here), &near)?;
    if !in_a_doorway(player, spot) {
        return Some(spot);
    }
    let clear = |p: Pos| !walled(player, from, p) && grid.nearest(p, 1.0).is_some_and(|n| grid.clear(here, n));
    let past = near.iter().position(|p| *p == spot).unwrap_or(0);
    let beyond = within(stride + THROUGH_IT).into_iter().skip(past).find(|p| !in_a_doorway(player, *p)).filter(|p| clear(*p));
    let before = || near[..past].iter().rev().copied().find(|p| !in_a_doorway(player, *p) && clear(*p)).filter(|p| flat_distance(*p, from) > IN_DOORWAY);
    beyond.or_else(before).or(Some(spot))
}

/// Whether `door` is the hag's gnarled one, an illusion the party walks through: no door on its way. (Told that it could just walk right in, the party knocked four times over and gave the
/// door up, its foot and its leaf kept clear of; no walk led to the hag then, nor out, and it stood in her lair's first room for two minutes and a half, 2026-12-25.)
fn seen_through(player: &Player, door: &str) -> bool {
    door.contains(TALKING_DOOR) && player.travel.chart.survey.ready
}

/// The closed door a walk straight from `from` to `to` would lead through, if any: through its leaf, or close by its
/// middle. Asked of the game afresh each time: a door may have been shut, or locked, since it was last looked at.
pub(crate) fn closed_door(player: &Player, from: Pos, to: Pos) -> Result<Option<String>, BridgeError> {
    let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
    let length = (dx * dx + dz * dz).sqrt();
    if length < 0.3 {
        return Ok(None);
    }
    for (door, at) in &player.travel.chart.fixtures.doors {
        if !in_height(*at, player.travel.chart.fixtures.floors.get(door).copied(), from, to) || door.starts_with(MOVING_WALL) || seen_through(player, door) {
            continue;
        }
        // (A walk that ends at the door, to open it, does not go through it.)
        let through = player.travel.chart.fixtures.leaves.get(door).and_then(|leaf| barrier::crossing(from, to, *leaf)).is_some_and(|t| t * length < length - PAST_DOOR);
        // (Where the door stands along the walk, and how far to its side.)
        let along = ((at[0] - from[0]) * dx + (at[2] - from[2]) * dz) / length;
        let aside = ((at[0] - from[0]) * dz - (at[2] - from[2]) * dx).abs() / length;
        // (Past one that was tried and stays shut the way is planned round its leaf, and to walk by it is no walk through it: refused as
        // one, the same walk was ordered 130 times over two minutes beside the Undercity's blood door, 2026-12-16.)
        let planned = player.travel.chart.shut.contains_key(door) && player.travel.chart.fixtures.leaves.contains_key(door);
        let close = !planned && (-0.3..=length - PAST_DOOR).contains(&along) && aside <= DOOR_BARS;
        if (through || close) && player.bridge.is("IsOnStage", door)? && !player.bridge.is("IsOpened", door)? && !player.bridge.is("IsDestroyed", door)? && !slid(player, door)? {
            return Ok(Some(door.clone()));
        }
    }
    Ok(None)
}

/// The doors the level's files list that stand within `wide` metres of the line from `from` to `to` (at its height), each told
/// with whether it is open and locked now: what a move at once across the line may have been put through.
pub(crate) fn doors_along(player: &Player, from: Pos, to: Pos, wide: f64) -> Result<Vec<String>, BridgeError> {
    let mut out = Vec::new();
    for (door, at) in &player.travel.chart.fixtures.doors {
        if in_height(*at, player.travel.chart.fixtures.floors.get(door).copied(), from, to) && flat_from(*at, &[from, to]) <= wide {
            let (opened, locked) = (player.bridge.is("IsOpened", door)?, player.bridge.is("IsLocked", door)?);
            out.push(format!("{door} (opened: {opened}, locked: {locked})"));
        }
    }
    Ok(out)
}

/// The doors the story slides aside for good (`ItemMoveTo` in its scripts), each with the spot it slides to: of the tombstone shop's cellar, a
/// library, two puzzles of the creche and a pen of wolves.
const SLIDES: [(&str, &str); 5] = [
    ("S_LOW_MurderTribunal_Bookcase_Sliding_Door_3fc668e3-1797-4d9d-ac6f-0b047056a3ca", "S_LOW_MurderTribunal_Bookcase_Target_Point_e9cda5bc-3da8-4da3-9206-b785559eaa6b"),
    ("S_SHA_SilentLibrary_SecretDoor_d2781367-8585-4428-96a2-63b2dd1820fc", "S_SHA_SilentLibrary_SecretDoorDestination_6953d539-573c-4151-97b8-bf777e1cb55a"),
    ("S_CRE_WeaponsPuzzle_HiddenDoor_5e2d9891-0dfb-4d00-9691-6ed69a50c58a", "S_CRE_WeaponsPuzzle_HiddenDoor_MoveToPoint_ee34da09-14bb-426d-9417-2012f818ec1d"),
    ("S_CRE_StatuePuzzle_HiddenDoor_8c79df99-d883-4e16-b23b-e25342496562", "S_CRE_StatuePuzzle_HiddenDoor_MoveToTrigger_079613bf-9d57-4caf-8fac-6a69dd1fa9ad"),
    ("S_GOB_WolfPens_CageDoor_002_19b032a0-e027-4524-96f9-1c0cd48d726e", "S_GOB_WolfPens_DoorEndPosition_c4452482-6976-453e-9f97-08d2ffe9b686"),
];
/// How near the spot it slides to such a door stands once it has, in metres.
const SLID_TO: f64 = 0.5;

/// Takes out of `doors` what is made as a lever, a button or a note and only called a door. (The lever beside the Undercity's blood door goes by
/// the name of a second door: pulled three times over to open it, it shut the one that stood open and opened it again.)
fn leave_levers(player: &Player, doors: &mut Vec<String>) -> Result<(), BridgeError> {
    let asks: Vec<Value> = doors.iter().map(|d| json!({ "query": "GetTemplate", "args": [d, null] })).collect();
    if asks.is_empty() {
        return Ok(());
    }
    let answers = player.bridge.batch(&asks)?;
    let mut made = answers.iter().map(|a| a.pointer("/args/1").and_then(Value::as_str));
    doors.retain(|door| {
        let lever = made.next().flatten().filter(|made| is_made_no_door(made));
        if let Some(made) = lever {
            log_info!(LOG, "{door} is no door but a {made}");
        }
        lever.is_none()
    });
    Ok(())
}

/// Whether what is made from the template `made` is no door, whatever it is called: a lever, a button or a plate before one, or a thing to be carried (a note pinned on a door).
fn is_made_no_door(made: &str) -> bool {
    let made = made.to_ascii_lowercase();
    ["lever", "button", "pressure_plate"].iter().any(|word| made.contains(word)) || ["book_", "loot_", "cons_", "obj_", "key_"].iter().any(|kind| made.starts_with(kind))
}

/// Takes out of `doors` those that stand slid aside already as the level is first looked at: no doors any more. (Told by where it
/// was first seen, a door slid before that shows as one that is shut and does not open: the bot, started anew, stood for minutes
/// beside the open way to the Murder Tribunal, the bookcase before it taken for a shut door, 2026-12-16.)
pub(super) fn leave_slid(player: &Player, doors: &mut Vec<String>) -> Result<(), BridgeError> {
    leave_levers(player, doors)?;
    for (door, aside) in SLIDES {
        if !doors.iter().any(|d| same(d, door)) {
            continue;
        }
        let (Some(now), Some(aside)) = (player.bridge.position(door)?, player.bridge.position(aside)?) else { continue };
        if flat_distance(now, aside) <= SLID_TO && (now[1] - aside[1]).abs() <= SLID_TO {
            log_info!(LOG, "{door} stands slid aside: no door any more");
            doors.retain(|d| !same(d, door));
        }
    }
    Ok(())
}

/// Whether `door` is one the story slides aside, and stands there: open for good, though the game never tells it opened. (The monastery's hidden compartment lay open, its three weapons
/// laid, and the party gave the puzzle up and went on without the crest in it, 2026-12-25.)
pub(crate) fn stands_aside(player: &Player, door: &str) -> Result<bool, BridgeError> {
    let Some((_, aside)) = SLIDES.iter().find(|(d, _)| same(d, door)) else { return Ok(false) };
    let (Some(now), Some(aside)) = (player.bridge.position(door)?, player.bridge.position(aside)?) else { return Ok(false) };
    Ok(flat_distance(now, aside) <= SLID_TO && (now[1] - aside[1]).abs() <= SLID_TO)
}

/// Whether `door` has moved from where it stood, or stands where the story slides it (into the floor, into a wall): it is never told as opened. (The bookcase before the Murder Tribunal goes
/// aside by little more than a metre: it was opened by hand for 45 seconds, the way through it free, 2026-12-30.)
fn slid(player: &Player, door: &str) -> Result<bool, BridgeError> {
    Ok(player.bridge.position(door)?.is_some_and(|now| slid_from(player, door, now)) || stands_aside(player, door)?)
}

/// Whether `door`, standing at `now`, has moved from where it stood when the level's doors were first looked at.
pub(super) fn slid_from(player: &Player, door: &str, now: Pos) -> bool {
    player.travel.chart.fixtures.doors.iter().any(|(d, at)| d == door && barrier::moved(*at, now))
}

/// Whether a door anchored at `at`, on a floor at the height `floor` (where the map has one by it), stands at the height of a walk
/// from `from` to `to`.
pub(super) fn in_height(at: Pos, floor: Option<f64>, from: Pos, to: Pos) -> bool {
    let (low, high) = (from[1].min(to[1]) - barrier::DOOR_BELOW, from[1].max(to[1]));
    floor.map_or_else(|| (low..=high + barrier::DOOR_ABOVE).contains(&at[1]), |floor| (low..=high + barrier::FLOOR_ABOVE).contains(&floor))
}

/// How far around a door the floor it stands on is looked for, in metres (the ground under a closed leaf is often cut out).
const FLOOR_BY: f64 = 1.5;
/// How far apart in height a door's anchor and the floor it stands on are.
const ON_FLOOR: f64 = 0.7;

/// The height of the floor the door anchored at `at` stands on: the one at its anchor, else (a door that slides up is anchored well
/// above its floor) the next below. (Without it the shutters of an upper storey stood in the way of every walk on the one below: of
/// a festival's house 90 places were left unseen in six seconds, each for the same door four metres over the party's heads.)
pub(super) fn floor_of(grid: &Grid, at: Pos) -> Option<f64> {
    let span = (FLOOR_BY / CELL) as i32;
    let (east, north) = place_of(at[0], at[2]);
    let around = (-span..=span).flat_map(|de| (-span..=span).map(move |dn| (east + de, north + dn)));
    let rises = around.flat_map(|(e, n)| grid.floors(e, n)).map(|h| at[1] - f64::from(*h)).filter(|rise| (-ON_FLOOR..=barrier::DOOR_ABOVE).contains(rise));
    rises.min_by(|a, b| a.abs().total_cmp(&b.abs())).map(|rise| at[1] - rise)
}

/// Whether a door was told to open a moment ago (it swings open over a second or two: a walker that stands before it
/// meanwhile has not stalled).
pub(crate) fn opening(player: &Player) -> bool {
    let swings = DOOR_SWINGS.div_f64(player.speed.max(1.0)).max(LEAST_SWINGS);
    player.travel.chart.tries.values().any(|(_, at)| at.elapsed() < swings)
}

/// How near the door it lies behind a fire that bursts out is, in metres.
const BURSTS_BY: f64 = 3.0;

/// Whether `door` is a fire behind a door ([`BACKDRAFT`]) that bars no way: the way is to whom it burns for, or the door it lay behind is open or gone, and it has
/// burst. (No hand opens it: the host used Benryn's twice over, four seconds of the sixteen he had, 2026-12-23.)
fn spent(player: &mut Player, door: &str) -> Result<bool, BridgeError> {
    if !door.contains(BACKDRAFT) {
        return Ok(false);
    }
    if player.story.current().and_then(|o| crate::play::story::target(&o.goal)).is_some_and(|t| burns_for(door, t)) {
        return Ok(true);
    }
    let doors = &player.travel.chart.fixtures.doors;
    let Some(at) = doors.iter().find(|(d, _)| d == door).map(|(_, at)| *at) else { return Ok(false) };
    let before = doors.iter().filter(|(d, _)| !d.contains(BACKDRAFT)).map(|(d, spot)| (d, flat_distance(*spot, at))).filter(|(_, off)| *off <= BURSTS_BY);
    match before.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(d, _)| d.clone()) {
        Some(front) => Ok(!closed(player, &front)?),
        None => Ok(false),
    }
}

/// Whether a door is closed (one seen open a moment ago is not asked about again).
pub(super) fn closed(player: &mut Player, door: &str) -> Result<bool, BridgeError> {
    if player.travel.chart.open.get(door).is_some_and(|t| t.elapsed() < DOOR_AGE) {
        return Ok(false);
    }
    if spent(player, door)? || seen_through(player, door) {
        return Ok(false);
    }
    // (One the story has taken away is no door in the way: a gate that stands in for another later on. Nor is one
    // broken down.)
    if player.bridge.is("IsOpened", door)? || player.bridge.is("IsDestroyed", door)? || !player.bridge.is("IsOnStage", door)? || slid(player, door)? {
        player.travel.chart.open.insert(door.to_string(), Instant::now());
        player.travel.chart.tries.remove(door);
        return Ok(false);
    }
    Ok(true)
}

/// Has every way go round `door` while it is `shut`, and through it again once it is not: one that only a lever opens, which no way
/// planned through it gets past. (The torture room's in the Iron Throne: Wyll stood before it for four of the eight rounds, ordered to
/// the lever beside it through the door itself.)
pub(crate) fn round(player: &mut Player, door: &str, shut: bool) {
    let chart = &mut player.travel.chart;
    if !shut {
        chart.shut.remove(door);
    } else if let Some(at) = chart.fixtures.doors.iter().find(|(d, _)| d == door).map(|(_, at)| *at) {
        chart.shut.insert(door.to_string(), (at, Instant::now()));
    }
}

/// The leaves of the doors that stay shut, each at the height of the floor under it: no way crosses them. (Kept off all
/// round as spots are, one locked house's door cut the path past its porch, and with it half the land.)
pub(super) fn shut_bars(player: &Player, grid: &Grid) -> Vec<barrier::Line> {
    let chart = &player.travel.chart;
    let leaves = chart.shut.keys().filter_map(|id| Some((id, chart.fixtures.leaves.get(id)?)));
    leaves
        .map(|(id, [a, b])| {
            let under = || floor_under(grid, [(a[0] + b[0]) / 2.0, a[1], (a[2] + b[2]) / 2.0])[1];
            let floor = chart.fixtures.floors.get(id).copied().unwrap_or_else(under);
            [[a[0], floor, a[2]], [b[0], floor, b[2]]]
        })
        .collect()
}

/// What works a door, or is only named for one, wherever the name has the word. (The note pinned on the Foundry's control centre's was taken for a shut door in the way out: read
/// again and again, and the party stood before it, 2026-12-28.)
const WORKS_ONE: [&str; 6] = ["button", "lever", "mechanism", "book_", "key", "noteon"];

/// What stands by a door and is named for it, the word coming after the door's.
const STANDS_BY_ONE: [&str; 8] = ["blackboard", "sign", "guard", "note", "plaque", "painting", "helper", "trigger"];

/// What a name has in it that is a door's or a gate's. (The Lower City's three warehouses have theirs called `S_DOR_WarehouseA` and so on: the
/// way led on through the locked front of the dock warehouse, the engine set the host down behind it, and those chained to it went the long
/// way round by the sewers, a kilometre off, while it waited at the hatch inside, 2026-12-22: "party is split".)
const CALLED: [&str; 3] = ["door", "gate", "_dor_"];

/// Whether what is called `name` is a door or a gate, by that name. (Not the blackboard by the door of Danthelon's Dancing Axe: the
/// host went to open it three times over, six seconds, and looked for another way to where no door stood in its way. Nor all that
/// is named for Baldur's Gate.)
pub(super) fn is_called_one(name: &str) -> bool {
    let name = name.to_ascii_lowercase().replace("baldursgate", "").replace("baldurs_gate", "");
    let Some(at) = CALLED.iter().filter_map(|word| name.rfind(word)).max() else { return false };
    !WORKS_ONE.iter().any(|word| name.contains(word)) && !STANDS_BY_ONE.iter().any(|word| name[at..].contains(word))
}

#[cfg(test)]
mod tests {
    use super::super::ladders::same_side;
    use super::*;

    #[test]
    fn a_door_to_the_camp_is_on_no_way() {
        assert!(to_camp("S_LOW_Elfsong_DoorToCamp_d6c943ae-ac6a-4f3b-9805-1f11a6d32b18"));
        assert!(to_camp("S_GOB_Door_ToCamp_7cfeb44e-e17e-44ea-b42e-b2a4a4fca58c"));
        assert!(!to_camp("S_LOW_Elfsong_DoorToCellar_0"));
    }

    #[test]
    fn a_walker_at_a_stretch_is_not_barred_by_it() {
        let stretch = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
        assert!(flat_from([5.0, 0.0, 1.0], &stretch) < AT_WALL, "a walker beside the stretch");
        assert!((flat_from([5.0, 0.0, 6.0], &stretch) - 6.0).abs() < 1e-9, "and one far from it");
        assert!((flat_from([13.0, 0.0, 4.0], &stretch) - 5.0).abs() < 1e-9, "past its end the end counts");
    }

    #[test]
    fn a_door_of_the_storey_above_stands_in_no_walk_below_it() {
        // (Highberry's house: shutters anchored at 42, on a floor of their own; the party at 38.)
        let storey = |h: f32| (-8..8).flat_map(move |e| (-8..8).map(move |n| (e, n, h)));
        let (from, to) = ([-2.0, 38.0, 0.0], [2.0, 38.0, 0.0]);
        let house = Grid::of(storey(38.0).chain(storey(42.0)).collect());
        let shutters = [0.0, 41.995, 0.0];
        let floor = floor_of(&house, shutters);
        assert_eq!(floor, Some(42.0));
        assert!(!in_height(shutters, floor, from, to));
        assert!(in_height(shutters, floor, [-2.0, 42.0, 0.0], [2.0, 42.0, 0.0]), "but in one on its own storey");
        // (A door that slides up, anchored 5.8 m over the only floor there is.)
        let temple = Grid::of(storey(38.0).collect());
        let round = [0.0, 43.8, 0.0];
        assert!(in_height(round, floor_of(&temple, round), from, to));
        assert!(in_height(round, None, from, to), "nor is one let through with no floor known by it");
    }

    #[test]
    fn what_stands_by_a_door_is_none() {
        for door in ["S_DOOR_WyrmRock_GroundPassage_D", "DOOR_Double_Medium_Village_Gate_A_000", "S_DEN_Gate", "S_HAG_HagLair_VictimSign_Door", "S_LOW_BaldursGate_CryptDoor", "S_DOR_WarehouseA"] {
            assert!(is_called_one(door), "{door}");
        }
        for other in [
            "S_WYR_DanthelonDancingAxeDoorBlackboard",
            "S_LOW_AtelierDoorNote",
            "S_LOW_NoteOnDoorToControl",
            "S_LOW_FoundryGate_WarningPlaque01",
            "S_LOW_BaldursGateEmptyStallSign",
            "S_MOO_DoorButton",
            "BOOK_Door",
            "S_Wall",
            "S_LOW_Dorian",
        ] {
            assert!(!is_called_one(other), "{other}");
        }
    }

    #[test]
    fn a_lever_called_a_door_is_told_by_what_it_is_made_from() {
        assert!(is_made_no_door("BOOK_GEN_Paper_Letter_C_4d69834f-af2a-4197-9454-789049667b23"), "a note pinned on one");
        assert!(is_made_no_door("PUZ_GEN_Lever_Wall_Stone_A_02a42dd9-84b8-49f5-ae01-66a6716715fe") && is_made_no_door("PUZ_GEN_Pressure_Plate_Marble_Large_B_7e0d2ce4-238a-4a7c-8139-6d0d2528840b"));
        assert!(!is_made_no_door("DOOR_Double_Small_Dungeon_Abbey_A_5d6f9c0e-84b8-49f5-ae01-66a6716715fe"));
    }

    #[test]
    fn the_lever_on_the_walker_s_side_of_a_gate_is_the_one() {
        // (The crypt's gate, the walker north of it, one lever on each side.)
        let (leaf, walker) = (barrier::leaf([-173.4, 20.3, -303.1], 0.0), [-169.0, 18.0, -291.0]);
        assert!(same_side(leaf, walker, [-171.55, 22.2, -301.9]));
        assert!(!same_side(leaf, walker, [-171.6, 22.3, -303.6]));
    }
}
