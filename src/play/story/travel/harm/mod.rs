//! Harm that comes from the place, not from a fight: a statue's beams, a trap's gas. The spot is kept clear of until the
//! party is stronger (a statue struck again is kept clear of again; what blew itself up in striking is no harm any more)
//! and the party leaves: on foot, back the way it came, as a player walks out of a cloud; by the map only where no way
//! back is known, or where it is harmed again about the same place a moment later (it once stood picking a lock in the
//! beams of the Selûnite outpost's statues until all four were dead, and saved the game in them). (It used to leave by the
//! map at the first sting: out of a puff of spores in the Underdark it travelled to the Roadside Cliffs, a land away, and
//! the exploring of the Underdark it was at was taken for done from there.)
//!
//! And the ground and the air that hurt, whatever left them there (fire, brine, a vent's fumes: each hurts anew for every turn one
//! stands in it, bg3.wiki/wiki/Surfaces and /Clouds): the game is asked of the way ahead and of where each of the party stands
//! whether it is dangerous for them. The way goes round what is, and who stands in it is sent off it at once.

pub(crate) mod lava;

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::Walk;
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::map::route::Kept;

use crate::play::story::loot::traps;
use crate::play::story::strikes::gap::OVER_LAVA;
use crate::play::story::walkthrough::act1::side::forge::TAKES_AMULET;
use crate::play::story::waypoint;
use crate::play::{Player, Step};
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.harm");

/// How many blows out of a fight, within the time they are kept, are harm of the place. (At the first the spot is kept off.)
const HITS: usize = 2;
/// How often the ground is asked about, how far ahead along the way, and at how many spots of it at most.
const ASKED: (Duration, f64, usize) = (Duration::from_millis(400), 10.0, 14);
/// How near a spot dangerous ground makes it dangerous, in metres.
const TREAD: f64 = 0.6;
/// How near the ways come to a spot that hurts, in metres.
const HOT: f64 = 1.0;
/// How long ground found to hurt is kept off (looked at again as the party comes by), and how long a spot where it was struck.
const KEPT: (Duration, Duration) = (Duration::from_secs(12), Duration::from_secs(90));
/// How wide about a spot where the party was struck the ways keep, in metres.
const STRUCK_BERTH: i32 = 3;
/// How far off a spot to step to is looked for, and how often one is sent off such ground before it is left to the game, within how long.
const OFF: ([f64; 6], u32, Duration) = ([2.0, 3.5, 5.0, 7.0, 10.0, 14.0], 4, Duration::from_secs(20));
/// The share of its life under which one of the party is taken out of ground that hurts at once, over and over, whether it stands still or not.
const DANGER: f64 = 0.5;
/// How soon one so taken out is taken out again.
const RUSH: Duration = Duration::from_millis(1500);
/// How far from flames, in metres, the spot is that one burning or standing in ground that hurts is sent to, where there is one (they spread).
const OFF_CLEAR: f64 = 2.5;
/// How long a cloud that hurts keeps the ways off before the party goes through it, and for how long it then does (the clouds the party has no way round:
/// the morgue's street lay under a poison cloud of 48 by 20 metres for minutes, the followers sent back out of its edge each time they came to cross it and
/// the host waiting for them, 2026-12-20: "characters not moving now at the morgue").
const CROSS: (Duration, Duration) = (Duration::from_secs(15), Duration::from_secs(45));
/// How long ground that hurts is waited out where it shuts the party in, before the party leaves by the map.
const PASSES: Duration = Duration::from_secs(20);
/// The clouds that are gone through once they have held the party up: poison and fog, never flames, acid or the like.
const CROSSABLE: [&str; 3] = ["SurfacePoisonCloud", "SurfaceFogCloud", "SurfaceDarknessCloud"];

/// What is remembered of ground that hurts.
#[derive(Debug, Clone, Default)]
pub(crate) struct Ground {
    /// spots of it, and until when each is kept off
    spots: Vec<(Pos, Instant)>,
    /// when the ground was last asked about
    asked: Option<Instant>,
    /// where each of the party stood when last asked
    stood: BTreeMap<String, Pos>,
    /// how often each was sent off such ground in a row, and when first
    sent: BTreeMap<String, (u32, Instant)>,
    /// the single blow the ways were last kept off a spot for, by when it was struck
    struck: Option<Instant>,
    /// when the party was last sent out of a silence
    hushed: Option<Instant>,
    /// whether the host goes through such ground now for what it is out for ([`braving`])
    pub(crate) braved: bool,
    /// when each of the party was last rushed out of such ground for the want of life
    rushed: BTreeMap<String, Instant>,
    /// since when ground that hurts has kept the ways off without a break
    hot_since: Option<Instant>,
    /// the cloud that hung about the last one sent off such ground (empty where there was none)
    cloud: String,
    /// until when the party goes through a cloud that hurts, having been held up by it (see [`CROSS`])
    crossing_until: Option<Instant>,
    /// who harmed the party at each of the places kept clear of (`Story::harmed`)
    by: Vec<(Pos, BTreeSet<String>)>,
    /// spots of [`GENTLE`] ground, when each was found so, and whether it grows there ([`GROWTH`])
    gentle: Vec<(Pos, Instant, bool)>,
    /// when the party was last struck by nothing but what is borne on the way ([`BORNE`])
    pelted: Option<Instant>,
}

/// Forgets the places kept clear of for what harmed the party there, where all that did is dead or destroyed: called once a fight is won. (The bulette broke out of the ground
/// under the party, a blow before the fight; it fell, and the one way on to the myconids, over that spot, stayed shut: the party went off by the map, 2026-12-23.)
pub(crate) fn outlived(player: &mut Player) -> Result<(), BridgeError> {
    player.story.lava.fought();
    let mut gone: Vec<Pos> = Vec::new();
    for (at, by) in player.story.ground.by.clone() {
        let mut over = !by.is_empty();
        for what in &by {
            over = over && (player.bridge.is("IsDead", what)? || player.bridge.is("IsDestroyed", what)?);
        }
        if over {
            gone.push(at);
        }
    }
    for at in gone {
        log_info!(LOG, "what harmed the party about [{:.0}, {:.0}, {:.0}] is no more: the ways go there again", at[0], at[1], at[2]);
        player.story.ground.by.retain(|(spot, _)| *spot != at);
        player.story.harmed.retain(|(spot, _)| *spot != at);
        player.travel.chart.forget_way();
    }
    Ok(())
}

/// Forgets every place kept clear of, what harmed the party there having been put an end to by a step of the story.
pub(in crate::play::story) fn safe_again(player: &mut Player) {
    player.story.harmed.clear();
    player.story.ground.by.clear();
    player.story.ground.spots.clear();
    player.travel.chart.forget_way();
}

impl Ground {
    /// Whether the party is under blows that are borne on the way ([`BORNE`]): it walks on out of them, and neither drinks, mends nor waits for anybody in their midst. (The skulls of Lady Jannath's
    /// corridor struck each of the four every second or two: the party stood there for its potions, its wounded and its stragglers for a minute, 25 m from what it came for, and all four of them fell,
    /// 2026-12-29.)
    pub(in crate::play::story) fn pelted(&self) -> bool {
        self.pelted.is_some_and(|at| at.elapsed() < PELTED)
    }

    /// Whether `at` lies right by a spot found to be [`GENTLE`].
    fn known_gentle(&self, at: Pos) -> bool {
        self.gentle.iter().any(|(spot, ..)| flat_distance(*spot, at) <= GENTLE_ABOUT.0 && (spot[1] - at[1]).abs() < 1.0)
    }

    /// Whether `at` lies about a spot where something grows ([`GROWTH`]).
    fn overgrown(&self, at: Pos) -> bool {
        self.gentle.iter().any(|(spot, _, grows)| *grows && flat_distance(*spot, at) <= GROWS.0 && (spot[1] - at[1]).abs() <= GROWS.1)
    }

    /// The spots the ways keep off now: none while such ground is gone through.
    pub(crate) fn spots(&self) -> impl Iterator<Item = Kept> + '_ {
        self.spots.iter().filter(|(_, until)| !self.braved && Instant::now() < *until).map(|(at, _)| (*at, HOT))
    }

    /// Forgets the spots within `reach` metres of `from` till they are looked at again; how many of them the ways kept off.
    pub(in crate::play::story) fn let_go(&mut self, from: Pos, reach: f64) -> usize {
        let kept = self.spots().count();
        self.spots.retain(|(at, _)| flat_distance(*at, from) > reach);
        kept - self.spots().count()
    }

    /// Whether what lies `at` a place is in ground that hurts now. (Between the burning wrecks of two Steel Watchers the party stepped to the dead and was sent off again for half a minute,
    /// 2026-12-27: "characters kept looping fix it".)
    pub(in crate::play::story) fn burns_at(&self, at: Option<Pos>) -> bool {
        self.passing() && at.is_some_and(|at| self.spots().any(|(spot, wide)| flat_distance(spot, at) <= wide + TREAD && (spot[1] - at[1]).abs() < 2.0))
    }

    /// Whether ground that hurts now lies on the straight line from `from` to `to`.
    pub(in crate::play::story) fn between(&self, from: Pos, to: Pos) -> bool {
        let steps = (flat_distance(from, to) / TREAD).ceil().max(1.0);
        let on = |k: f64| [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * k / steps);
        self.spots().any(|(spot, wide)| (0..=steps as u32).any(|k| flat_distance(spot, on(f64::from(k))) <= wide))
    }

    /// Keeps the ways off `at` for `long`. Whether that is news.
    fn keep_off(&mut self, at: Pos, long: Duration) -> bool {
        let now = Instant::now();
        self.spots.retain(|(_, until)| now < *until);
        let known = self.spots.iter().position(|(spot, _)| flat_distance(*spot, at) < TREAD && (spot[1] - at[1]).abs() < 1.0);
        match known {
            Some(k) => self.spots[k].1 = self.spots[k].1.max(now + long),
            None => self.spots.push((at, now + long)),
        }
        known.is_none()
    }

    /// Has the spots kept off now kept off for long, as the party leaves by a passage: from its far side nobody sees them. (Fire on the sewers' floor sent the party back down the hatch it had
    /// come up by, was forgotten down there, and it came up again, three times over in a minute and a half, 2026-12-30: "a lot of back and forth walking fix it", the user.)
    pub(in crate::play::story) fn hold_on(&mut self) {
        let now = Instant::now();
        for (_, until) in self.spots.iter_mut().filter(|(_, until)| now < *until) {
            *until = (*until).max(now + KEPT.1);
        }
    }

    /// Keeps count of how long ground that hurts has kept the ways off: from the first spot kept to the moment none is.
    fn warm(&mut self) {
        let hot = self.spots.iter().any(|(_, until)| Instant::now() < *until);
        match (hot, self.hot_since) {
            (true, None) => self.hot_since = Some(Instant::now()),
            (false, Some(_)) => self.hot_since = None,
            _ => {}
        }
    }

    /// Whether ground that hurts has kept the ways off for a moment, and no longer than such ground lasts: what no walk leads out of now is looked at again once it is gone.
    pub(crate) fn passing(&self) -> bool {
        self.hot_since.is_some_and(|since| since.elapsed() < PASSES) && self.spots.iter().any(|(_, until)| Instant::now() < *until)
    }

    /// Whether the party goes through the cloud that held it up: begun once the ways were kept off it for [`CROSS`]`.0` (a poison cloud or the like, not
    /// flames), and kept up for [`CROSS`]`.1`, so that it is not turned back in the middle.
    fn crossing(&mut self) -> bool {
        if self.crossing_until.is_some_and(|until| Instant::now() < until) {
            return true;
        }
        if self.hot_since.is_some_and(|since| since.elapsed() >= CROSS.0) && CROSSABLE.contains(&self.cloud.as_str()) {
            self.crossing_until = Some(Instant::now() + CROSS.1);
            self.hot_since = None;
            log_info!(LOG, "the ways were kept off a {} for {} s: the party goes through it", self.cloud, CROSS.0.as_secs());
            return true;
        }
        false
    }

    /// Whether `who` may be sent off such ground once more, counted.
    fn sends(&mut self, who: &str) -> bool {
        let (times, since) = self.sent.entry(who.to_string()).or_insert((0, Instant::now()));
        if since.elapsed() > OFF.2 {
            (*times, *since) = (0, Instant::now());
        }
        *times += 1;
        *times <= OFF.1
    }
}

/// How far the spirits about one of the party reach, in metres (the game's 3, and what their keeper walks between two looks).
const SPIRITS: f64 = 4.5;
/// What may lie under one, or hang about it, and hurts nobody.
/// (The dark of a drow's spell among it: it blinds, and the party stepped in and out of the torturers' by Minthara's chair, 2026-12-23.)
const HARMLESS: [&str; 7] = ["SurfaceNone", "SurfaceBlood", "SurfaceWater", "SurfaceMud", "SurfaceAsh", "SurfaceDarknessCloud", ""];
/// The cloud of that dark.
const DARK: &str = "SurfaceDarknessCloud";
/// The grounds that count for the game as dangerous and do no more than make a walker slip or slow: they are walked over as a player walks over them. (Grease in a doorway of the worg pens
/// shut the party in for half a minute, and it left them by the map for the Underdark, 2026-12-25: "still a lot of wasted movements".)
const GENTLE: [&str; 9] = ["SurfaceGrease", "SurfaceOil", "SurfaceAlienOil", "SurfaceAlcohol", "SurfaceVines", "SurfaceOvergrowth", "SurfaceWaterFrozen", "SurfaceBloodFrozen", "SurfaceBlackPowder"];
/// How near a spot whose ground was told to be [`GENTLE`] the rest of that ground is taken to be as well, in metres, and for how long.
const GENTLE_ABOUT: (f64, Duration) = (4.0, Duration::from_secs(300));
/// Those of them that grow over a whole yard, and how far about a spot of them, and how much higher or lower, the rest is taken for the same, in metres. (Under the eagles' nest of the monastery
/// each step onto more of the vines was ground that hurts, the way found anew thirty-eight times in a minute, now 25 m long and now 53, 2026-12-27.)
const GROWTH: [&str; 2] = ["SurfaceVines", "SurfaceOvergrowth"];
/// See [`GROWTH`].
const GROWS: (f64, f64) = (12.0, 4.0);
/// How near a spot ahead a thing the game knows lies whose ground is asked after for it, in metres, and how many of them are asked at most.
const WITNESSES: (f64, usize) = (2.0, 4);
/// How long after a turn of a fight the game may still call the ground about the party dangerous for what is no more there: a cleric's spirits let go.
const LINGERS: Duration = Duration::from_secs(20);

/// Whether the game says each of `places` is dangerous ground for who is to stand there (burning, electrified, in a cloud that hurts).
/// (It says so too of the ground about a cleric with spirit guardians, for her own friends, whom they do no harm: after every fight the
/// party stepped away from its own spell, to and fro, and kept its ways off it, until it ran out, 2026-12-17. There it is asked what
/// lies on the ground.)
fn dangerous(player: &mut Player, places: &[(String, Pos)]) -> Result<Vec<bool>, BridgeError> {
    dangerous_within(player, places, TREAD)
}

/// [`dangerous`], with ground that hurts looked for within `reach` metres of each place.
fn dangerous_within(player: &mut Player, places: &[(String, Pos)], reach: f64) -> Result<Vec<bool>, BridgeError> {
    let asks: Vec<Value> = places.iter().map(|(who, at)| json!({ "query": "IsInDangerousSurfaceFor", "args": [at[0], at[1], at[2], who, reach, 0, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    let mut hurts: Vec<bool> = (0..places.len()).map(|k| answers.get(k).and_then(|a| a.pointer("/args/6")).and_then(Value::as_i64) == Some(1)).collect();
    if !hurts.contains(&true) {
        return Ok(hurts);
    }
    let mut spirits = Vec::new();
    for who in crate::play::story::party(player)? {
        if crate::play::combat::tactics::guarded(player, &who)? {
            spirits.extend(player.bridge.position(&who)?);
        }
    }
    let gentle = gentle_among(player, places, &hurts)?;
    // (And for a while after a fight: the spirits are let go with it, and the Dark Urge, at five hit points, was sent off bare ground five times over, 2026-12-23.)
    let lingers = player.combat.ended.values().any(|t| t.elapsed() < LINGERS);
    for (k, (who, at)) in places.iter().enumerate() {
        if gentle[k] {
            hurts[k] = false;
        } else if hurts[k] {
            // (Only what lies under one who stands there can be asked: a spot ahead is looked at again on coming to it.)
            let there = player.bridge.position(who)?.is_some_and(|stands| flat_distance(stands, *at) < TREAD);
            if among(&spirits, *at) || lingers && there {
                hurts[k] = there && harmful_under(player, who)?;
            } else if there && (reach <= TREAD || cloud_about(player, who)? == DARK) {
                // (Nor does the brink of a cloud hurt whoever stands beside it: the four were sent about between the vents of Reithwin's morgue, called back and sent off again, for bare ground
                // under them, a minute long, 2026-12-29.)
                hurts[k] = harmful_under(player, who)?;
            }
        }
    }
    Ok(hurts)
}

/// Which of `places` that the game calls dangerous (`hurts`) lie on [`GENTLE`] ground: told by what lies under whoever stands there, for a spot ahead by what lies under the things the game
/// knows right by it, and by a spot found so near it a moment before.
fn gentle_among(player: &mut Player, places: &[(String, Pos)], hurts: &[bool]) -> Result<Vec<bool>, BridgeError> {
    player.story.ground.gentle.retain(|(_, since, _)| since.elapsed() < GENTLE_ABOUT.1);
    let mut gentle = vec![false; places.len()];
    for k in (0..places.len()).filter(|k| hurts[*k]) {
        let (who, at) = &places[k];
        if !player.story.ground.known_gentle(*at) {
            let there = player.bridge.position(who)?.is_some_and(|stands| flat_distance(stands, *at) < TREAD);
            // (Ahead, amid what grows: more of it. Under one who stands there it is asked what lies.)
            if !there && player.story.ground.overgrown(*at) {
                gentle[k] = true;
                continue;
            }
            let asked = if there { vec![who.clone()] } else { crate::play::story::chart::things_by(player, *at, WITNESSES.0, WITNESSES.1) };
            let asks: Vec<Value> = asked.iter().flat_map(|thing| ["GetSurfaceGroundAt", "GetSurfaceCloudAt"].map(|query| json!({ "query": query, "args": [thing, null] }))).collect();
            let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)? };
            let lies: Vec<&str> = answers.iter().filter_map(|a| a.pointer("/args/1").and_then(Value::as_str)).collect();
            if !only_gentle(&lies) {
                continue;
            }
            log_info!(LOG, "the ground about [{:.0}, {:.0}, {:.0}] is {}: walked over", at[0], at[1], at[2], lies.iter().find(|name| GENTLE.contains(name)).unwrap_or(&""));
            let grows = lies.iter().any(|name| GROWTH.contains(name));
            player.story.ground.gentle.push((*at, Instant::now(), grows));
            let about = if grows { GROWS.0 } else { GENTLE_ABOUT.0 };
            player.story.ground.spots.retain(|(spot, _)| flat_distance(*spot, *at) > about);
            player.travel.chart.forget_way();
        }
        gentle[k] = true;
    }
    Ok(gentle)
}

/// Whether what `lies` about a spot (grounds and clouds) is gentle: some of it is [`GENTLE`], and none of it hurts.
fn only_gentle(lies: &[&str]) -> bool {
    lies.iter().any(|name| GENTLE.contains(name)) && lies.iter().all(|name| GENTLE.contains(name) || HARMLESS.contains(name))
}

/// Whether `at` lies among the spirits about one of `keepers`.
fn among(keepers: &[Pos], at: Pos) -> bool {
    keepers.iter().any(|keeper| super::distance3(*keeper, at) <= SPIRITS)
}

/// Whether something that may hurt lies on the ground under `who`, or hangs about them.
fn harmful_under(player: &Player, who: &str) -> Result<bool, BridgeError> {
    let asks = ["GetSurfaceGroundAt", "GetSurfaceCloudAt"].map(|query| json!({ "query": query, "args": [who, null] }));
    let answers = player.bridge.batch(&asks)?;
    Ok(answers.iter().any(|a| a.pointer("/args/1").and_then(Value::as_str).is_some_and(|lies| !HARMLESS.contains(&lies))))
}

/// The cloud that hangs about `who` (its name; empty where there is none).
fn cloud_about(player: &Player, who: &str) -> Result<String, BridgeError> {
    let answers = player.bridge.batch(&[json!({ "query": "GetSurfaceCloudAt", "args": [who, null] })])?;
    Ok(answers.first().and_then(|a| a.pointer("/args/1")).and_then(Value::as_str).unwrap_or_default().to_string())
}

/// What the names of the statues in the passage under the grove begin with (they hurl flames at whoever is in their sight, till their runes are used).
const STATUES: &str = "S_DEN_TunnelTurret_";
/// What the names of those begin with whose blows are borne on the way: the statues ([`STATUES`]), and what haunts the corridors of Lady Jannath's estate, which throws its furniture and claps its
/// thunder at whoever goes by, before Oskar is quelled and after. (Some twenty points a member each time: the party turned back from it, came again and turned back, until it gave up the
/// atelier's door, 2026-12-28: "looping at the estate fix it", the user.)
const BORNE: [&str; 4] = [STATUES, "S_LOW_OskarsBeloved_", "S_LOW_Poltergeist_", "S_LOW_HauntFallingObject_"];

/// How long after the last of their blows the party is still taken to be under them: a skull strikes again within two or three seconds.
const PELTED: Duration = Duration::from_secs(5);

/// Whether all of those who struck, `by`, are such as are borne on the way ([`BORNE`]).
fn borne(by: &std::collections::BTreeSet<String>) -> bool {
    !by.is_empty() && by.iter().all(|by| BORNE.iter().any(|name| by.starts_with(name)))
}

/// The share of its life under which the host goes through no ground that hurts, and from which it goes into it again.
const BRAVE: (f64, f64) = (0.45, 0.7);

/// Whether the host goes through ground that hurts for what it is out for (`braves`): while it has life enough. (With every flame a
/// wall, the party stood in the burning inn's smoke two steps from the counsellor's door and planned its way until it lay there,
/// 2026-12-18; a player runs through them.)
fn braving(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    if !(player.story.current().is_some_and(|o| o.braves) || player.story.ground.crossing()) {
        return Ok(false);
    }
    let least = if player.story.ground.braved { BRAVE.0 } else { BRAVE.1 };
    if !crate::play::combat::tactics::health(player, host)?.is_some_and(|life| life >= least) {
        return Ok(false);
    }
    // (And everybody who walks with the host: a companion with little life left is not led into the flames, nor left standing in them. Those parted
    // from the host stay where they are.)
    if player.story.current().is_some_and(|o| o.apart) {
        return Ok(true);
    }
    for who in crate::play::party::party(player)? {
        if crate::play::combat::tactics::health(player, &who)?.is_some_and(|life| life < least) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Keeps the way off ground that hurts, and sends whoever stands in it off: the step, when it is the host that is sent. Where the host
/// goes through such ground on purpose, only the others that stand in it are sent off.
fn tread(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    // (From bank to bank over the monk's lava each is told every step itself: sent off the banks' brinks a second after landing there, they were half a minute over what takes ten, 2026-12-31.)
    if player.story.ground.asked.is_some_and(|t| t.elapsed() < ASKED.0) || player.story.current().is_some_and(|o| matches!(o.name, OVER_LAVA | TAKES_AMULET)) {
        return Ok(None);
    }
    player.story.ground.asked = Some(Instant::now());
    let mut places: Vec<(String, Pos)> = Vec::new();
    for who in crate::play::party::party(player)? {
        if let Some(at) = player.bridge.position(&who)? {
            places.push((who, at));
        }
    }
    let braved = player.story.ground.braved;
    places.retain(|(who, _)| !braved || who != host);
    let standing = places.len();
    if let Some((_, here)) = places.iter().find(|(who, _)| who == host).cloned() {
        places.extend(player.travel.chart.ahead(here, ASKED.1).into_iter().skip(1).take(ASKED.2).map(|at| (host.to_string(), at)));
    }
    let mut hurts = dangerous(player, &places)?;
    // (One who burns has flames about them, whatever the ground under their feet says: the host stood by the burning inn, alight, till it
    // lay down, and was helped up to lie down again, 2026-12-18.)
    for (k, near) in burning_near(player, &places[..standing])?.into_iter().enumerate() {
        hurts[k] |= near;
    }
    // (A host in the midst of it is not walled in by it: it goes on out of it by the way it has, and only then round what is left.)
    if places.iter().zip(&hurts).take(standing).any(|((who, _), hurts)| who == host && *hurts) {
        player.story.ground.spots.clear();
        hurts[standing..].fill(false);
    }
    // (Whoever is low on life is taken out of such ground at once: not when it has stood a moment, nor only a few times over.)
    let mut weak = vec![false; standing];
    for (k, (who, _)) in places.iter().enumerate().take(standing) {
        weak[k] = hurts[k] && crate::play::combat::tactics::health(player, who)?.is_some_and(|life| life < DANGER);
    }
    let before = std::mem::take(&mut player.story.ground.stood);
    let mut news = false;
    let mut step = None;
    for (k, (who, at)) in places.iter().enumerate() {
        if k < standing {
            player.story.ground.stood.insert(who.clone(), *at);
        }
        if !hurts[k] || player.story.loot.locks.fog_about(*at, player.speed) {
            continue;
        }
        // (A host that is too hurt to go through it and stands in it is sent off, and its spot is kept off for long: the way on ended there,
        // and led it back into the flames each time.)
        let own = who == host && k < standing;
        if !own || before.get(who).is_some_and(|was| flat_distance(*was, *at) < TREAD / 2.0) {
            let fresh = player.story.ground.keep_off(*at, if own { KEPT.1 } else { KEPT.0 });
            // (Not while the cloud is gone through: the ways pay it no heed, and each new spot of it had them planned again.)
            news |= fresh && !player.story.ground.braved;
        }
        // (One on the walk walks on out of it. One that stands is sent off.)
        let urgent = k < standing && weak[k] && player.story.ground.rushed.get(who).is_none_or(|t| t.elapsed() >= RUSH);
        if urgent || (k < standing && before.get(who).is_some_and(|was| flat_distance(*was, *at) < TREAD / 2.0) && player.story.ground.sends(who)) {
            if urgent {
                player.story.ground.rushed.insert(who.clone(), Instant::now());
            }
            if let Some(to) = off_it(player, who, *at)? {
                player.story.ground.cloud = cloud_about(player, who)?;
                log_info!(
                    LOG,
                    "{who} stands on ground that hurts ({}), at [{:.0}, {:.0}, {:.0}]: sent off it, to [{:.0}, {:.0}, {:.0}]",
                    if player.story.ground.cloud.is_empty() { "no cloud" } else { &player.story.ground.cloud },
                    at[0],
                    at[1],
                    at[2],
                    to[0],
                    to[1],
                    to[2]
                );
                if super::walk_to(player, who, to, "bg3bot_off")? && who == host {
                    step = Some(Step::Acted("stepping off ground that hurts".into()));
                }
            }
        }
    }
    player.story.ground.warm();
    if news {
        log_info!(LOG, "ground that hurts lies on the party's way: the ways go round it");
        player.travel.chart.forget_way();
    }
    Ok(step)
}

/// How far from one who burns flames still reach them, in metres.
const FIRE_REACH: f64 = 3.0;

/// Which of `places` (a party member each, where they stand) are of one who burns with flames within [`FIRE_REACH`] of them.
fn burning_near(player: &mut Player, places: &[(String, Pos)]) -> Result<Vec<bool>, BridgeError> {
    let asks: Vec<Value> = places.iter().map(|(who, _)| json!({ "query": "HasActiveStatus", "args": [who, "BURNING", null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    let burns: Vec<usize> = (0..places.len()).filter(|k| answers.get(*k).and_then(|a| a.pointer("/args/2")).and_then(Value::as_i64) == Some(1)).collect();
    let mut near = vec![false; places.len()];
    if burns.is_empty() {
        return Ok(near);
    }
    let asks: Vec<Value> =
        burns.iter().map(|k| json!({ "query": "IsInDangerousSurfaceFor", "args": [places[*k].1[0], places[*k].1[1], places[*k].1[2], places[*k].0, FIRE_REACH, 0, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    for (at, k) in burns.into_iter().enumerate() {
        near[k] = answers.get(at).and_then(|a| a.pointer("/args/6")).and_then(Value::as_i64) == Some(1);
    }
    Ok(near)
}

/// Whether anybody of the party burns, stands on ground that hurts, or lies down at no hit points, now: no save is made then (it would be one
/// to be lost in: the party quicksaved in the middle of the burning inn and loaded its own deaths for a quarter of an hour, 2026-12-18).
pub(crate) fn in_harm(player: &mut Player) -> Result<bool, BridgeError> {
    let mut places: Vec<(String, Pos)> = Vec::new();
    for who in crate::play::party::party(player)? {
        if let Some(at) = player.bridge.position(&who)? {
            places.push((who, at));
        }
    }
    if places.is_empty() {
        return Ok(false);
    }
    let asks: Vec<Value> = places.iter().map(|(who, _)| json!({ "query": "HasActiveStatus", "args": [who, "BURNING", null] })).collect();
    let burning = player.bridge.batch(&asks)?.iter().any(|a| a.pointer("/args/2").and_then(Value::as_i64) == Some(1));
    for (who, _) in &places {
        if player.bridge.hitpoints(who)? == Some(0) {
            return Ok(true);
        }
    }
    Ok(burning || dangerous(player, &places)?.contains(&true))
}

/// The nearest spot about `at` that `who` walks to straight and that does not hurt; of those as near, the one nearest the host. (Sent back the way they had come each time, Lae'zel and
/// Astarion stood before the hag's gas pits for as long as the host stood beyond them, 2026-12-29.)
fn off_it(player: &mut Player, who: &str, at: Pos) -> Result<Option<Pos>, BridgeError> {
    let about = OFF.0.iter().flat_map(|far| (0..12).map(move |k| (far, f64::from(k) * std::f64::consts::TAU / 12.0)));
    let mut spots: Vec<(f64, Pos)> = about
        .filter_map(|(far, turn)| crate::play::story::chart::ground(player, [at[0] + far * turn.cos(), at[1], at[2] + far * turn.sin()]).map(|to| (*far, to)))
        .filter(|(_, to)| crate::play::story::chart::clear(player, at, *to) == Some(true))
        .collect();
    let host = match player.story.host().filter(|host| !same(host, who)).map(str::to_string) {
        Some(host) => player.bridge.position(&host)?,
        None => None,
    };
    if let Some(host) = host {
        spots.sort_by(|a, b| a.0.total_cmp(&b.0).then(flat_distance(a.1, host).total_cmp(&flat_distance(b.1, host))));
    }
    let spots: Vec<Pos> = spots.into_iter().map(|(_, to)| to).collect();
    let places: Vec<(String, Pos)> = spots.iter().map(|to| (who.to_string(), *to)).collect();
    // (The nearest with no ground that hurts about it, where there is one: flames spread, and a spot beside them is one to be burnt on again.)
    let clear = dangerous_within(player, &places, OFF_CLEAR)?;
    if let Some(k) = clear.iter().position(|hurts| !hurts) {
        return Ok(Some(spots[k]));
    }
    let hurts = dangerous(player, &places)?;
    Ok(spots.into_iter().zip(hurts).find(|(_, hurts)| !hurts).map(|(to, _)| to))
}

/// How far a sphere of silence reaches from its middle, in metres (the game's `SILENCED_AURA`), and how far beyond its
/// edge one who leaves it walks.
const SILENCE: (f64, f64) = (6.0, 0.5);
/// How far off ground out of a silence is looked for, in metres, and how long one sent there is left to walk.
const OUT_OF_IT: (f64, Duration) = (16.0, Duration::from_secs(3));

/// Where the spheres of silence stand: what the game told of, whoever keeps them in mind.
pub(crate) fn spheres(player: &Player) -> Result<Vec<Pos>, BridgeError> {
    let silencing = player.state.silences.values().flat_map(|of| of.values());
    let known: BTreeSet<&String> = player.state.spheres.keys().chain(silencing).collect();
    let mut out = Vec::new();
    for sphere in known {
        out.extend(player.bridge.position(sphere)?);
    }
    Ok(out)
}

/// Whether words are heard at `at`: it lies in none of the `spheres`, nor just within the edge of one.
pub(crate) fn heard(spheres: &[Pos], at: Pos) -> bool {
    spheres.iter().all(|s| super::distance3(*s, at) > SILENCE.0 + SILENCE.1)
}

/// Walks whoever of the party stands in a sphere of silence once the fight is over out of it, by the shortest way: the silenced cast no
/// spell with words, read no scroll and talk to nobody (the game's `SILENCED` blocks the dialogs too). The step, when it is the host.
fn unhush(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.state.silences.is_empty() || player.story.ground.hushed.is_some_and(|t| t.elapsed() < OUT_OF_IT.1.div_f64(player.speed.max(1.0))) {
        return Ok(None);
    }
    player.story.ground.hushed = Some(Instant::now());
    let spheres = spheres(player)?;
    let mut step = None;
    for who in crate::play::party::party(player)? {
        let Some(from) = player.bridge.position(&who)?.filter(|from| !heard(&spheres, *from)) else { continue };
        if !player.bridge.silenced(&who)? {
            continue;
        }
        let out: Vec<Pos> = crate::play::story::chart::footholds(player, from, OUT_OF_IT.0, crate::play::story::chart::FOOTHOLDS).into_iter().filter(|p| heard(&spheres, *p)).collect();
        let ways = crate::play::story::chart::walks_to(player, &who, from, &out)?.unwrap_or_default();
        let nearest = out.iter().zip(&ways).filter_map(|(p, way)| way.map(|way| (way, *p))).min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((way, to)) = nearest else { continue };
        let Some(to) = crate::play::story::chart::approach(player, &who, to, way + 1.0)? else { continue };
        log_info!(LOG, "{who} is silenced out of a fight: {way:.0} m out of the silence, to [{:.0}, {:.0}, {:.0}]", to[0], to[1], to[2]);
        if super::walk_to(player, &who, to, "bg3bot_off")? && who == host {
            step = Some(Step::Acted("walking out of a silence".into()));
        }
    }
    Ok(step)
}

/// What the journey away is made for.
const AWAY: &str = "away from harm";
/// How far back along its way the party walks out of a place that harms it, at the least, in metres.
const BACK: f64 = 10.0;
/// How near a place it was harmed at, and how soon after, the party harmed again is one that did not get out on foot.
const AGAIN: (f64, Duration) = (20.0, Duration::from_secs(40));

/// The share of their hit points everybody has at the least where the party is hale.
const HALE: f64 = 0.6;

/// Whether nobody of the party is much hurt.
pub(in crate::play::story) fn hale(player: &mut Player) -> Result<bool, BridgeError> {
    for who in crate::play::story::party(player)? {
        if crate::play::combat::tactics::health(player, &who)?.is_none_or(|share| share < HALE) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Leaves a place that harms the party: the step, or None while nothing does.
pub(in crate::play::story) fn flee(player: &mut Player, host: &str, level: &str) -> Result<Option<Step>, BridgeError> {
    // (What is about to harm it is put out of the way from afar first.)
    if let Some(step) = super::bursts::clear(player, host, level)? {
        return Ok(Some(step));
    }
    if player.state.in_combat() || player.state.in_dialog() {
        return Ok(None);
    }
    if let Some(step) = unhush(player, host)? {
        return Ok(Some(step));
    }
    // (The traps are known before they are walked into, on every walk, not only where the party stops to loot.)
    traps::look(player)?;
    // (One that throws whoever stands before it over a brink is made safe before anybody walks by.)
    if let Some(step) = traps::hurling(player, host)? {
        return Ok(Some(step));
    }
    // (Where what it is out for lies in such ground it goes in for it, and out again: the cursed guest room of Szarr Palace.)
    let braves = braving(player, host)?;
    if braves != player.story.ground.braved {
        player.story.ground.braved = braves;
        player.travel.chart.forget_way();
    }
    lava::look(player, host)?;
    if let Some(step) = tread(player, host)? {
        return Ok(Some(step));
    }
    if player.state.hurts() == 0 {
        return Ok(None);
    }
    // (What is borne is not forgotten: the party is under it for as long as it strikes, and stops for nothing there.)
    let by = player.state.hurt_by();
    if borne(&by) {
        player.story.ground.pelted = player.state.last_hurt();
        return Ok(None);
    }
    // (Stood, where what the party is about ends the harm: fled from, the outpost's beams were never put out. Nor is a burning inn
    // fled from by the map: it burns down with whoever is in it.)
    // (Nor is what was borne so held against the place once it is done: the pain priest's three strokes, asked for, had the spot
    // he strikes at kept clear of, and the temple left by the map for a way round it, 2026-12-18.)
    if player.story.current().is_some_and(|o| o.braves) {
        player.state.forget_hurts();
        return Ok(None);
    }
    // (The passage's statues under the grove are switched off at their runes, by the objectives that go for them: the party stood their flames to
    // the rune, not fled them, nor kept clear of the places they struck, which left no way to the rune or to the captive, and fast travelled
    // away from them, 2026-12-18.)
    // (Nor of a trap that throws whoever walks by: it is disarmed, or the save is loaded back. The one spot it struck at, kept clear of from then on, was all the way past it: "no way on from
    // here", 2026-12-29.)
    if !by.is_empty() && by.iter().all(|what| traps::hurls(what)) {
        player.state.forget_hurts();
        return Ok(None);
    }
    let Some(at) = player.bridge.position(host)? else { return Ok(None) };
    // (What struck has spent itself, an exploding mushroom, a trap gone off: the place harms no more, and is neither fled
    // from nor kept clear of. A mushroom that blew up by the rift into the kuo-toa's cove singed the four for a few points
    // each, and the mushroom's cap they cross the rift by, the one way in, was kept clear of as a deadly place.)
    let mut spent = !by.is_empty();
    for what in &by {
        // (Nor does one who died in striking: a Steel Watcher that blew itself up.)
        spent &= player.bridge.is("IsDestroyed", what)? || player.bridge.is("IsDead", what)?;
    }
    if spent {
        log_info!(LOG, "the party was struck out of a fight about [{:.0}, {:.0}, {:.0}] by what is no more ({}): on with it", at[0], at[1], at[2], by.into_iter().collect::<Vec<_>>().join(", "));
        player.state.forget_hurts();
        return Ok(None);
    }
    if player.state.hurts() < HITS {
        // (Struck once: the ways keep off the spot, and the party goes on by another. That one spot: the blow remembered for a while, each
        // look at it put a ring about wherever the host had walked to by then, and the party fenced itself in with them, 2026-12-17.)
        if player.story.ground.struck == player.state.last_hurt() {
            return Ok(None);
        }
        player.story.ground.struck = player.state.last_hurt();
        let disc = (-STRUCK_BERTH..=STRUCK_BERTH).flat_map(|east| (-STRUCK_BERTH..=STRUCK_BERTH).map(move |north| (east, north))).filter(|(e, n)| e * e + n * n <= STRUCK_BERTH * STRUCK_BERTH);
        let mut news = false;
        for (east, north) in disc {
            news |= player.story.ground.keep_off([at[0] + f64::from(east), at[1], at[2] + f64::from(north)], KEPT.1);
        }
        if news {
            log_info!(LOG, "struck once about [{:.0}, {:.0}, {:.0}] by {}: the ways keep off it", at[0], at[1], at[2], by.into_iter().collect::<Vec<_>>().join(", "));
            player.travel.chart.forget_way();
        }
        return Ok(None);
    }
    // (Nor is a trap fled from that singes a hale party while it is seen to: at three points of poison from a vent being disarmed the party left the Underdark's fort by the map, and was back
    // half a minute later, 2026-12-25: "still a lot of wasted movements".)
    if !by.is_empty() && by.iter().all(|what| player.story.loot.traps.bites(what)) && hale(player)? {
        log_info!(LOG, "singed about [{:.0}, {:.0}, {:.0}] by a trap that is seen to ({}): on with it", at[0], at[1], at[2], by.into_iter().collect::<Vec<_>>().join(", "));
        player.state.forget_hurts();
        return Ok(None);
    }
    log_warning!(LOG, "the party is harmed out of a fight about [{:.0}, {:.0}, {:.0}]: the place is kept clear of, and left", at[0], at[1], at[2]);
    // (A thing only to be picked up is not worth the harm: not gone for again. The Arcane Tower's turrets shot the party on its way to the
    // Tongue of Madness and the Timmask spore, and it went back for them after each journey out, 2026-12-19: "character is stuck in arcane
    // tower". Both are bought from Derryth and Omeluum besides.)
    if let Some(o) = player.story.current().filter(|o| o.optional && matches!(o.goal, crate::play::story::walkthrough::Goal::Take(_))) {
        log_info!(LOG, "{}: the way to it harms the party: given up for good", o.name);
        player.story.give_up_for_nothing(o.name);
    }
    let strength = player.bridge.level(host)?.unwrap_or(1);
    player.story.hunt.fell_at(at, strength, level);
    // (No way goes through the place for a while: a way that led past it was walked, and fled from, three times in a quarter of an hour.)
    let again = player.story.harmed.iter().any(|(spot, since)| flat_distance(*spot, at) <= AGAIN.0 && since.elapsed() < AGAIN.1);
    player.story.harmed.retain(|(spot, _)| flat_distance(*spot, at) > 6.0);
    player.story.harmed.push((at, Instant::now()));
    player.story.ground.by.retain(|(spot, _)| flat_distance(*spot, at) > 6.0);
    player.story.ground.by.push((at, by));
    player.story.explore.skip_current(level);
    player.state.forget_hurts();
    // (Back the way it came, to the last spot of its walk well clear of here.)
    let back = player.travel.visited.iter().rev().find(|spot| flat_distance(**spot, at) >= BACK).copied();
    player.travel.walk = None;
    player.travel.forget_ways();
    if let Some(to) = back.filter(|_| !again) {
        if super::walk_to(player, host, to, "bg3bot_walk")? {
            log_info!(LOG, "the party walks back out of it, to [{:.0}, {:.0}, {:.0}]", to[0], to[1], to[2]);
            player.travel.walk = Some(Walk { to, last: at, moved: Instant::now(), looked: Instant::now(), leap: false, ordered: Instant::now() });
            return Ok(Some(Step::Acted("walking back out of a place that harms the party".into())));
        }
    }
    Ok(waypoint::start(player, AWAY).then(|| Step::Acted("fast travel away from harm".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_haunted_corridor_is_gone_through_and_a_trap_among_it_is_not() {
        let by = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<std::collections::BTreeSet<_>>();
        let thunder = "S_LOW_OskarsBeloved_Thunderwave_005_Caster_11c871b7-59bf-4ae7-aa17-4b7a2ad20102";
        assert!(borne(&by(&[thunder, "S_DEN_TunnelTurret_001"])));
        assert!(!borne(&by(&[thunder, "S_LOW_FloorTrap_001"])) && !borne(&by(&[])));
    }

    #[test]
    fn the_party_stops_for_nothing_under_blows_it_bears() {
        let mut ground = Ground::default();
        assert!(!ground.pelted());
        ground.pelted = Some(Instant::now());
        assert!(ground.pelted());
        ground.pelted = Instant::now().checked_sub(PELTED);
        assert!(!ground.pelted(), "out of their reach: mended and waited for again");
    }

    #[test]
    fn a_cloud_that_held_the_party_up_is_gone_through_but_never_flames() {
        let long_ago = Instant::now().checked_sub(CROSS.0 + Duration::from_secs(1));
        let mut ground = Ground { hot_since: long_ago, cloud: "SurfaceFire".into(), ..Ground::default() };
        assert!(!ground.crossing(), "flames are never gone through");
        ground.cloud = String::new();
        assert!(!ground.crossing(), "no cloud, no crossing");
        ground.cloud = "SurfacePoisonCloud".into();
        assert!(ground.crossing(), "held up for long enough by a poison cloud");
        ground.cloud = "SurfaceFire".into();
        assert!(ground.crossing(), "once begun, it is kept up and not turned back in the middle");
        assert!(ground.hot_since.is_none(), "the count begins again");
    }

    #[test]
    fn grease_is_walked_over_and_flames_are_not() {
        assert!(only_gentle(&["SurfaceGrease", "SurfaceNone"]));
        assert!(!only_gentle(&["SurfaceNone", "SurfaceNone"]), "nothing told of it");
        assert!(!only_gentle(&["SurfaceGrease", "SurfaceNone", "SurfaceFire", "SurfaceNone"]), "it burns beside");
        assert!(!only_gentle(&["SurfaceGrease", "SurfacePoisonCloud"]) && !only_gentle(&[]));
        assert!(GENTLE.iter().all(|name| !HARMLESS.contains(name) && !CROSSABLE.contains(name)));
    }

    #[test]
    fn vines_are_taken_to_grow_on_and_grease_is_not() {
        let mut ground = Ground::default();
        ground.gentle.push(([61.0, 34.0, 50.0], Instant::now(), true));
        assert!(ground.known_gentle([63.0, 34.5, 50.0]) && !ground.known_gentle([72.0, 35.0, 52.0]));
        assert!(ground.overgrown([72.0, 35.0, 52.0]), "the same yard");
        assert!(!ground.overgrown([61.0, 40.0, 50.0]) && !ground.overgrown([80.0, 34.0, 50.0]), "a floor above, and far off");
        ground.gentle[0].2 = false;
        assert!(!ground.overgrown([72.0, 35.0, 52.0]));
    }

    #[test]
    fn a_pocket_of_ground_that_hurts_is_waited_out_for_a_while_only() {
        let mut ground = Ground::default();
        assert!(!ground.passing());
        ground.keep_off([1.0, 0.0, 1.0], KEPT.0);
        ground.warm();
        assert!(ground.passing());
        ground.hot_since = Instant::now().checked_sub(PASSES * 2);
        assert!(!ground.passing(), "it lasts: by the map then");
    }

    #[test]
    fn ground_that_hurts_is_not_forgotten_beyond_a_passage() {
        let mut ground = Ground::default();
        assert!(ground.keep_off([5.0, 0.0, 5.0], KEPT.0));
        ground.hold_on();
        assert!(ground.spots[0].1 > Instant::now() + KEPT.0 * 2, "kept in mind on its far side");
    }

    #[test]
    fn ground_that_hurts_is_kept_off_for_a_while() {
        let mut ground = Ground::default();
        assert!(ground.keep_off([1.0, 0.0, 1.0], Duration::from_secs(5)), "news");
        assert!(!ground.keep_off([1.2, 0.0, 1.0], Duration::from_secs(5)), "the same spot");
        assert!(ground.keep_off([1.0, 4.0, 1.0], Duration::ZERO), "a floor above it");
        assert_eq!(ground.spots().collect::<Vec<_>>(), [([1.0, 0.0, 1.0], HOT)], "the other is over");
    }

    #[test]
    fn the_party_s_own_spirits_are_no_ground_that_hurts() {
        let cleric = [[0.0, 10.0, 0.0]];
        assert!(among(&cleric, [3.0, 10.0, 0.0]) && among(&cleric, [0.0, 10.0, 4.4]), "their reach, and a step of hers");
        assert!(!among(&cleric, [5.0, 10.0, 0.0]) && !among(&cleric, [0.0, 4.0, 0.0]), "out of it, and a floor below");
        assert!(!among(&[], [0.0; 3]));
    }

    #[test]
    fn words_are_heard_outside_every_sphere() {
        let spheres = [[0.0, 0.0, 0.0], [8.0, 0.0, 0.0]];
        assert!(!heard(&spheres, [5.9, 0.0, 0.0]), "in both");
        assert!(!heard(&spheres, [-6.2, 0.0, 0.0]), "on the edge of one");
        assert!(!heard(&spheres, [14.0, 0.0, 0.0]), "out of the one, in the other");
        assert!(heard(&spheres, [-6.6, 0.0, 0.0]) && heard(&spheres, [0.0, 7.0, 0.0]) && heard(&[], [0.0; 3]));
    }

    #[test]
    fn nobody_is_sent_off_such_ground_for_ever() {
        let mut ground = Ground::default();
        assert_eq!((0..10).filter(|_| ground.sends("Gale")).count(), OFF.1 as usize);
        assert!(ground.sends("Tav"), "each for itself");
    }
}
