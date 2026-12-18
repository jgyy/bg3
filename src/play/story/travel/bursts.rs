//! What goes off as somebody comes near: the Underdark's exploding mushrooms (bibberbangs). One near the way ahead is shot
//! from well off before the party walks by it, as a player does: the blast throws whoever stands by it, and by the rift into
//! the kuo-toa's cove it threw the host down the chasm to its death (2026-12-15), save after save.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::combat::tactics::SHOT;
use crate::play::story::chart;
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.bursts");

/// What the names of the things that go off hold, and what those of their remains do.
const GOES_OFF: (&str, &str) = ("Mushroom_Exploding", "Remains");
/// How near its way the party walks by one for it to be shot first, in metres.
const BY_THE_WAY: f64 = 5.5;
/// How much of the way ahead is looked over, in metres.
const AHEAD: f64 = 35.0;
/// How near one nobody of the party stands as it is shot, and how far off it is shot from, in metres.
const SHOT_FROM: (f64, f64) = (6.0, 18.0);
/// How often they are looked at.
const LOOK_EVERY: Duration = Duration::from_millis(500);
/// What sets one off with nothing flying to it. (From the rim of the rift every arrow and bolt of fire struck the cap that
/// stands between, and the first sacred flame set the mushroom off: 2026-12-15.)
const NO_FLIGHT: &str = "Target_SacredFlame";
/// How long a shot is given to land, in the game's time, and the least of that in the bot's own.
const LANDS: (Duration, Duration) = (Duration::from_secs(10), Duration::from_millis(1500));
/// How many shots one is given from about one spot before the party goes on (a wall or a ledge stands between).
const SHOTS: u32 = 4;
/// How many shots one is given in vain in all, from whatever spots, before it is left be for good.
const IN_VAIN: u32 = 3;
/// How near the spots of two shots are one, in metres.
const SAME_SPOT: f64 = 4.0;
/// How long the shots given in vain are held against one (a game loaded, a door opened: it is tried again).
const FORGET: Duration = Duration::from_secs(60);

/// What is kept of the things that go off.
#[derive(Debug, Clone, Default)]
pub struct Bursts {
    /// those of the level, each with where it stands, and the level
    all: Option<(String, Vec<(String, Pos)>)>,
    /// when they were last looked at
    looked: Option<Instant>,
    /// the shots each was given, where the host stood for them, and when the last was loosed
    shots: BTreeMap<String, (u32, Pos, Instant)>,
    /// the one a shot is on its way to, and when it was loosed
    flying: Option<(String, Instant)>,
    /// how many shots each was given in vain in all, from wherever they were loosed
    in_vain: BTreeMap<String, u32>,
}

/// Whether something named `name` goes off as somebody comes near. (Not those about the spectator's ruin: they are the scene's, and no
/// shot sets them off; the party cast at one by turns, sacred flame and bow, as it came by, 2026-12-18: "spamming skills on enemies to
/// no effect".)
fn goes_off(name: &str) -> bool {
    name.contains(GOES_OFF.0) && !name.contains(GOES_OFF.1) && !name.contains(SCENERY)
}

/// What the names of the mushrooms of a scene hold, which no shot sets off.
const SCENERY: &str = "_Spectator_";

/// How near the way through `spots` comes to `at`, over the ground (none: far).
fn passed_at(spots: &[Pos], at: Pos) -> f64 {
    let near = |a: Pos, b: Pos| {
        let (along, length) = ([b[0] - a[0], b[2] - a[2]], flat_distance(a, b));
        let t = if length < 0.1 { 0.0 } else { (((at[0] - a[0]) * along[0] + (at[2] - a[2]) * along[1]) / (length * length)).clamp(0.0, 1.0) };
        flat_distance(at, [a[0] + t * along[0], at[1], a[2] + t * along[1]])
    };
    spots.windows(2).map(|w| near(w[0], w[1])).fold(f64::MAX, f64::min)
}

/// Who shoots the next one, after `given` shots in vain, and with what: those who need no line of flight first (each twice),
/// then everybody in turn with a bow.
fn next_shot(flames: &[String], members: &[String], given: usize) -> Option<(String, &'static str)> {
    if given < 2 * flames.len() {
        return Some((flames[given % flames.len()].clone(), NO_FLIGHT));
    }
    members.iter().cycle().nth(given - 2 * flames.len()).map(|member| (member.clone(), SHOT))
}

/// Where each of `names` stands, as the game says (a level's part is laid elsewhere than its own file tells).
fn placed(player: &Player, names: Vec<String>) -> Result<Vec<(String, Pos)>, BridgeError> {
    let asks: Vec<Value> = names.iter().map(|id| json!({ "query": "GetPosition", "args": [id, null, null, null] })).collect();
    let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)? };
    let spot = |i: usize| {
        let at = (1..4).map(|k| answers.get(i)?.pointer(&format!("/args/{k}")).and_then(Value::as_f64)).collect::<Option<Vec<f64>>>()?;
        Some([at[0], at[1], at[2]])
    };
    Ok(names.into_iter().enumerate().filter_map(|(i, name)| spot(i).map(|at| (name, at))).collect())
}

/// Shoots what goes off near the way ahead of `host`, from where the party stands: the step, or None when there is nothing to
/// shoot (or no shot lands from here).
pub(super) fn clear(player: &mut Player, host: &str, level: &str) -> Result<Option<Step>, BridgeError> {
    if player.state.in_combat() || player.state.in_dialog() || player.state.in_camp(host) {
        player.travel.bursts.flying = None;
        return Ok(None);
    }
    // (Nobody walks on while a shot is on its way: the host was over the rift before the first had landed.)
    if let Some((name, since)) = player.travel.bursts.flying.clone() {
        if since.elapsed() < LANDS.0.div_f64(player.speed.max(1.0)).max(LANDS.1) && !player.bridge.is("IsDestroyed", &name)? {
            return Ok(Some(Step::Waited("a shot is on its way".into())));
        }
        (player.travel.bursts.flying, player.travel.bursts.looked) = (None, None);
    }
    if player.travel.bursts.looked.is_some_and(|t| t.elapsed() < LOOK_EVERY) {
        return Ok(None);
    }
    player.travel.bursts.looked = Some(Instant::now());
    if player.travel.bursts.all.as_ref().is_none_or(|(of, _)| of != level) {
        let (of, names) = chart::objects_named(player, &[GOES_OFF.0]);
        if of != level {
            return Ok(None);
        }
        let found = placed(player, names.into_iter().filter(|name| goes_off(name)).collect())?;
        player.travel.bursts.all = Some((of, found));
    }
    if player.travel.bursts.all.as_ref().is_none_or(|(_, all)| all.is_empty()) {
        return Ok(None);
    }
    let Some(here) = player.bridge.position(host)? else { return Ok(None) };
    let way = player.travel.chart.ahead(here, AHEAD);
    let all = player.travel.bursts.all.as_ref().map(|(_, all)| all.as_slice()).unwrap_or_default();
    let mut by_it: Vec<(String, Pos)> = all.iter().filter(|(_, at)| (at[1] - here[1]).abs() < SHOT_FROM.1 && passed_at(&way, *at) <= BY_THE_WAY).cloned().collect();
    if by_it.is_empty() {
        return Ok(None);
    }
    by_it.sort_by(|a, b| flat_distance(a.1, here).total_cmp(&flat_distance(b.1, here)));
    let members = crate::play::party::party(player)?;
    let mut spots = Vec::new();
    for member in &members {
        spots.extend(player.bridge.position(member)?);
    }
    for (name, at) in by_it {
        // (Nobody near it as it goes off; and one that far off is come nearer to first.)
        if flat_distance(here, at) > SHOT_FROM.1 || spots.iter().any(|spot| flat_distance(*spot, at) < SHOT_FROM.0) {
            continue;
        }
        // (One that took its shots from spot after spot and never went off is left be: the mushrooms about the spectator's ruin
        // keep their place on the stage as remains, and the party shot at them three minutes at a time as it came nearer, 2026-12-18.)
        if player.travel.bursts.in_vain.get(&name).is_some_and(|n| *n >= IN_VAIN) || player.bridge.is("IsDestroyed", &name)? {
            continue;
        }
        let (given, from, last) = player.travel.bursts.shots.get(&name).copied().unwrap_or((0, here, Instant::now()));
        let given = if flat_distance(from, here) > SAME_SPOT || last.elapsed() > FORGET { 0 } else { given };
        if given >= SHOTS {
            continue;
        }
        let mut flames = Vec::new();
        for member in &members {
            if player.bridge.has_spell(member, NO_FLIGHT)? {
                flames.push(member.clone());
            }
        }
        let Some((shooter, with)) = next_shot(&flames, &members, given as usize) else { return Ok(None) };
        log_info!(LOG, "{shooter} sets off {name} with {with}, {:.0} m off, before the party walks by it (shot {} of {SHOTS})", flat_distance(here, at), given + 1);
        if !player.bridge.use_spell_here(&shooter, with, &name)? {
            player.bridge.attack(&shooter, &name)?;
        }
        player.travel.bursts.flying = Some((name.clone(), Instant::now()));
        player.travel.walk = None;
        player.travel.bursts.shots.insert(name.clone(), (given + 1, here, Instant::now()));
        let in_vain = player.travel.bursts.in_vain.entry(name.clone()).or_insert(0);
        *in_vain += 1;
        if *in_vain >= IN_VAIN {
            log_info!(LOG, "{name} has not gone off for {IN_VAIN} shots: not shot at again");
        }
        return Ok(Some(Step::Acted(format!("shooting {name} from afar"))));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mushroom_goes_off_and_its_remains_do_not() {
        assert!(goes_off("PUZ_Underdark_Mushroom_Exploding_B_008_b823fe7e-40a4-402a-a683-4cd1a71209a1"));
        assert!(!goes_off("PUZ_Underdark_Mushroom_Exploding_B_Remains_A_000_6dbefe93-6733-4414-84b6-4f415b3317aa"));
        assert!(!goes_off("S_UND_Mushroom_Exploding_Spectator_A_01_0d607701-6bbc-4887-b7a0-ad6463b29fe9"), "the spectator's scene");
    }

    #[test]
    fn what_needs_no_line_of_flight_is_tried_first() {
        let (cleric, all) = (vec!["B".to_string()], vec!["A".to_string(), "B".to_string()]);
        let by = |flames: &[String], given| next_shot(flames, &all, given).map(|(who, with)| format!("{who} {with}"));
        assert_eq!(by(&cleric, 0), Some(format!("B {NO_FLIGHT}")));
        assert_eq!(by(&cleric, 1), Some(format!("B {NO_FLIGHT}")));
        assert_eq!(by(&cleric, 2), Some(format!("A {SHOT}")));
        assert_eq!(by(&[], 1), Some(format!("B {SHOT}")), "nobody has the flame: bows, in turn");
        assert_eq!(next_shot(&[], &[], 0), None);
    }

    #[test]
    fn the_rift_s_mushroom_is_by_the_way_over_it() {
        // (The way of 2026-12-15 over the rift, and the mushroom that threw the host down it.)
        let way = [[71.25, 17.7, -238.25], [73.75, 15.9, -238.25], [77.75, 17.0, -238.25], [79.75, 14.4, -241.25]];
        assert!(passed_at(&way, [82.27, 14.6, -239.6]) <= BY_THE_WAY);
        assert!(passed_at(&way, [59.2, 17.2, -245.2]) > BY_THE_WAY, "one well behind is left");
        assert_eq!(passed_at(&way[..1], [0.0, 0.0, 0.0]), f64::MAX, "no way, nothing by it");
    }
}
