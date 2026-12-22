//! Playing in the streets for the achievement "Busker" (`BG3_Quest28`, "Earn 100 gold as a performer").
//!
//! The way is the game's own (`_CRIME_BardReactions.txt` and `GLO_Achievements_Gustav.txt` of its story): one of the party who knows musical
//! instruments performs, whoever stands about comes to listen, six seconds after the first of them the game rolls the performance against a
//! difficulty that grows with their number, and where it is passed each listener within ten metres tosses a coin as the performance ends. A
//! hundred coins tossed are the achievement. Whoever has listened heeds no other performance for five minutes, so the party goes from group to
//! group. Nobody of the company knows an instrument: Withers' bard does ([`super::hire`] hires it for this and lets it go afterwards), and whistles,
//! which takes none. (The user, 2026-12-21: "keep on coding out all the steam achievements as detailed as possible".)

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::LOG;
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::walkthrough::{Goal, Objective};
use crate::play::story::{self, travel};
use crate::play::{Player, Step};

/// The achievement, by its English name.
pub(crate) const BUSKER: &str = "Busker";
/// Withers' bard.
pub(crate) const BARD: &str = "S_GLO_Hirelings_Bard_4d3c9cb3-ca34-46ba-9c81-44081270bfde";
/// The land whose streets are played in: some three hundred listeners stand about the Lower City, in half a hundred groups.
const CITY: &str = "CTY_Main_A";
/// The performance, and what the bard is in while it plays well, or badly.
const SONG: (&str, &str, &str) = ("Shout_Bard_Perform_ThePower_Whistle", "PERFORM_POSITIVE", "PERFORM_NEGATIVE");
/// The tag of those who toss coins.
const HUMANOID: &str = "HUMANOID_7fbed0d4-cabc-4a9d-804e-12ca6088a0a8";
/// How far about the party listeners are looked for, in metres: at first, and where nobody is left there.
const LOOK: [f64; 2] = [60.0, 160.0];
/// The waypoints of the city's streets and squares, whose crowds are gone round by the map.
const CROWDS: [&str; 5] = ["Lower City Central Wall", "Basilisk Gate", "Baldur's Gate", "Heapside Strand", "Grey Harbour Docks"];
/// How many coins an audience is to promise for the party to walk to it rather than go on to the next crowd.
const ENOUGH: f64 = 1.7;
/// How long the party is let be between two journeys to a crowd.
const HOPS: Duration = Duration::from_secs(40);
/// How near one another listeners stand to be one group, in metres, and how far above or below at most.
const GROUP: (f64, f64) = (7.0, 3.0);
/// How near an audience the host goes to have the bard play to it, in metres, and how near where no way leads nearer.
const STAND: (f64, f64) = (4.0, 7.0);
/// How far from the bard those stand who have heard it, in metres.
const HEARING: f64 = 15.0;
/// How long one who has listened heeds no other performance.
const HEARD_FOR: Duration = Duration::from_secs(300);
/// How near a Steel Watcher nobody is played to, in metres: it stops whoever it does not like the look of.
const WATCHER: f64 = 18.0;
/// How long a walk to an audience takes at most, and how long before that the bard is waited for no more.
const WALKS: (Duration, Duration) = (Duration::from_secs(60), Duration::from_secs(8));
/// How long the bard is given to begin, how long to be listened to, and how long it plays at most.
const PLAYS: (Duration, Duration, Duration) = (Duration::from_secs(3), Duration::from_secs(8), Duration::from_secs(20));
/// How long after a performance the coins fly, and how long one is given to end before it is ended again.
const TOSSED: (Duration, Duration) = (Duration::from_millis(2800), Duration::from_millis(1200));
/// How many performances in a row bring no coin before the playing is given up, and how many are given at most in a run.
const LONGEST: (u32, u32) = (10, 90);
/// How many journeys to camp are made at most to have the bard hired, and how many to let it go.
const TRIPS: u32 = 2;
/// After how many performances the game is saved (the story counts the coins in its save).
const SAVED_EVERY: u32 = 8;

/// How a performance stands.
#[derive(Debug, Clone)]
enum Show {
    /// the host walks up to this one of the audience, since when
    Walk(String, Instant),
    /// the bard plays: since when, and how many times it was told to
    Play(Instant, u32),
    /// it has left off, and the coins fly: since when, and how many times it was told to leave off
    Over(Instant, usize),
}

/// The playing under way.
#[derive(Debug, Clone, Default)]
pub(crate) struct Busk {
    /// whether it is done with in this run
    over: bool,
    /// how many journeys to camp were made to let the bard go
    trips: u32,
    /// how many were made to have it hired
    fetched: u32,
    /// the performance under way
    show: Option<Show>,
    /// who has listened, and when
    heard: BTreeMap<String, Instant>,
    /// how many crowds were gone to by the map, and when the last was
    hops: (usize, Option<Instant>),
    /// how many performances were given, and how many of the last brought no coin
    shows: (u32, u32),
    /// the coins tossed by the last count (most fly after it, and are the next one's to tell of)
    before: u32,
}

impl Busk {
    /// What stays of it when a game is loaded: whether it is done with, and how much was played and travelled for it.
    pub(super) fn loaded(&self) -> Busk {
        Busk { over: self.over, trips: self.trips, fetched: self.fetched, hops: self.hops, shows: (self.shows.0, 0), ..Busk::default() }
    }

    /// Gives the playing up in this run.
    pub(super) fn give_up(&mut self) {
        (self.over, self.show) = (true, None);
    }

    /// Whether a performance is under way, the walk to its audience included: nothing else calls the party off it.
    pub(crate) fn under_way(&self) -> bool {
        self.show.is_some()
    }
}

/// Whether the bard is wanted: the playing is what the party is at (no quest waits for it, or for the place the bard has in the party: Minsc lay to be fetched
/// with Jaheira, and the bard was hired instead of her), Steam lacks the achievement, and the playing has not been given up.
pub(super) fn wanted(player: &mut Player) -> bool {
    !player.story.upkeep.busk.over && player.story.current().is_some_and(|o| o.goal == Goal::Busk) && !player.steam.had(BUSKER)
}

/// Whether the bard is of the party.
fn along(player: &mut Player) -> Result<bool, BridgeError> {
    Ok(story::party(player)?.iter().any(|m| same(m, BARD)))
}

/// Whether the objective `o` can wait while the bard plays.
fn can_wait(player: &Player, o: &Objective) -> bool {
    !(o.held || o.stays || o.sleepless || o.guided || o.alone || o.hurried || o.unsaved) && o.unseen.is_empty() && !player.travel.solo && !player.story.holding_inn.0
}

/// Whether the party is out playing in the streets while `o` waits: the bard is of it, and still wanted (nobody is changed for another meanwhile).
pub(crate) fn on(player: &mut Player, o: &Objective) -> Result<bool, BridgeError> {
    Ok(can_wait(player, o) && wanted(player) && along(player)?)
}

/// Whether the party is to go to camp now to let the bard go, who is wanted no more (the companion who made room comes back then). (Not on the first pass
/// of a run, with nothing taken up yet: the bard was let go of so and hired again on the spot, for another hundred gold, 2026-12-22.)
pub(crate) fn sent_off(player: &mut Player, o: &Objective) -> Result<bool, BridgeError> {
    Ok(player.story.current().is_some() && player.story.upkeep.busk.trips < TRIPS && can_wait(player, o) && !wanted(player) && along(player)?)
}

/// Whether the party is to go to camp now to have the bard hired there.
pub(crate) fn sent_for(player: &mut Player, o: &Objective) -> Result<bool, BridgeError> {
    Ok(o.goal == Goal::Busk && wanted(player) && player.story.upkeep.busk.fetched < TRIPS && !along(player)?)
}

/// Counts a journey to camp made to have the bard hired.
pub(crate) fn fetching(player: &mut Player) {
    player.story.upkeep.busk.fetched += 1;
}

/// What the objective of the playing comes to where nothing of it is left to do: given up once the playing is over, or the bard is not to be had.
pub(crate) fn idle(player: &mut Player, o: &Objective) -> Result<Step, BridgeError> {
    let over = player.story.upkeep.busk.over;
    if over || player.story.upkeep.busk.fetched >= TRIPS && !along(player)? {
        log_info!(LOG, "{}: {}: given up", o.name, if over { "the playing is over" } else { "the bard is not to be had" });
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    }
    Ok(Step::Waited(format!("{}: the bard is seen to", o.name)))
}

/// Counts a journey to camp made to let the bard go.
pub(crate) fn travelled(player: &mut Player) {
    player.story.upkeep.busk.trips += 1;
    log_info!(LOG, "the bard is not wanted now (\"{BUSKER}\" {}): to camp, to let it go", if player.steam.had(BUSKER) { "is had" } else { "is not had" });
}

/// How many coins a performance to `count` listeners brings, all in all: each tosses one where it is passed, which is the less likely the more they
/// are (the story's difficulties for one, two, four, six and eight of them) and the more
/// likely where the bard is `trained` (of the last level, an expert at it).
fn worth(count: usize, trained: bool) -> f64 {
    let [few, some, many, crowd] = if trained { [1.0, 0.85, 0.65, 0.2] } else { [0.85, 0.6, 0.35, 0.05] };
    let passed = match count {
        0 | 1 => 1.0,
        2 | 3 => few,
        4 | 5 => some,
        6 | 7 => many,
        _ => crowd,
    };
    count as f64 * passed
}

/// The best of `listeners` to walk up to from `from`: who stands in the middle of the group that brings the most coins for the time it takes, the
/// walk included; and how many coins it promises.
fn best(listeners: &[(String, Pos)], from: Pos, trained: bool) -> Option<(usize, f64)> {
    let group = |at: Pos| listeners.iter().filter(|(_, p)| flat_distance(*p, at) <= GROUP.0 && (p[1] - at[1]).abs() <= GROUP.1).count();
    let coins = |at: Pos| worth(group(at), trained);
    let score = |at: Pos| coins(at) / (15.0 + flat_distance(from, at) / 4.0);
    (0..listeners.len()).max_by(|a, b| score(listeners[*a].1).total_cmp(&score(listeners[*b].1))).map(|n| (n, coins(listeners[n].1)))
}

/// Who could listen within `radius` metres of the host: humanoids on their feet, no enemies, of no party, who have not listened a while ago and
/// stand near no Steel Watcher.
fn listeners(player: &mut Player, host: &str, radius: f64) -> Result<Vec<(String, Pos)>, BridgeError> {
    let party = story::party(player)?;
    let heard = &player.story.upkeep.busk.heard;
    let fresh = |c: &String| !heard.get(c).is_some_and(|at| at.elapsed() < HEARD_FOR) && !party.iter().any(|m| same(m, c));
    let about: Vec<String> = player.bridge.characters_around(host, radius)?.into_iter().filter(fresh).collect();
    let asks: Vec<Value> = about
        .iter()
        .flat_map(|c| {
            [
                json!({ "query": "GetPosition", "args": [c, null, null, null] }),
                json!({ "query": "IsDead", "args": [c, null] }),
                json!({ "query": "IsOnStage", "args": [c, null] }),
                json!({ "query": "IsTagged", "args": [c, HUMANOID, null] }),
                json!({ "query": "IsEnemy", "args": [c, host, null] }),
            ]
        })
        .collect();
    if asks.is_empty() {
        return Ok(Vec::new());
    }
    let answers = player.bridge.batch(&asks)?;
    let int = |n: usize, at: &str| answers.get(n).and_then(|a| a.pointer(at)).and_then(Value::as_i64).unwrap_or(0);
    let place = |n: usize| -> Option<Pos> {
        let a = answers.get(n)?.get("args")?.as_array()?;
        Some([a.get(1)?.as_f64()?, a.get(2)?.as_f64()?, a.get(3)?.as_f64()?])
    };
    let mut out = Vec::new();
    let mut watchers = Vec::new();
    for (i, who) in about.into_iter().enumerate() {
        let n = 5 * i;
        let Some(at) = place(n) else { continue };
        if who.contains("SteelWatch") {
            watchers.push(at);
        } else if int(n + 1, "/args/1") == 0 && int(n + 2, "/args/1") == 1 && int(n + 3, "/args/2") == 1 && int(n + 4, "/args/2") == 0 {
            out.push((who, at));
        }
    }
    out.retain(|(_, at)| !watchers.iter().any(|w| flat_distance(*w, *at) < WATCHER));
    Ok(out)
}

/// Goes from group to group with the bard, and has it play to each, while the achievement is to be had: the step, or None where the bard is not of
/// the party, the party is not in the city's streets, or the playing is over.
pub(crate) fn step(player: &mut Player, host: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    if !on(player, o)? || player.state.in_combat() || player.state.in_dialog() || player.state.in_camp(host) || player.state.level.as_deref() != Some(CITY) {
        // (Called off half way, by a fight or a talk: the audience is chosen anew.)
        player.story.upkeep.busk.show = None;
        return Ok(None);
    }
    let busk = &mut player.story.upkeep.busk;
    if busk.shows.0 >= LONGEST.1 || busk.shows.1 >= LONGEST.0 {
        log_info!(LOG, "the playing in the streets is given up after {} performances ({} in a row without a coin)", busk.shows.0, busk.shows.1);
        busk.give_up();
        return Ok(None);
    }
    match busk.show.clone() {
        None => choose(player, host),
        Some(Show::Walk(to, since)) => walk(player, host, &to, since),
        Some(Show::Play(since, told)) => play(player, since, told),
        Some(Show::Over(since, told)) => over(player, since, told),
    }
    .map(Some)
}

/// Goes to the next of the city's crowds by the map; whether the party is on its way.
fn on_to_a_crowd(player: &mut Player) -> bool {
    let (gone, last) = player.story.upkeep.busk.hops;
    if last.is_some_and(|t| t.elapsed() < HOPS) {
        return false;
    }
    let known: Vec<&str> = CROWDS.into_iter().filter(|name| player.story.waypoints.places.contains_key(*name)).collect();
    let Some(next) = known.get(gone % known.len().max(1)) else { return false };
    if !story::waypoint::travel(player, next) {
        return false;
    }
    player.story.upkeep.busk.hops = (gone + 1, Some(Instant::now()));
    log_info!(LOG, "few are left here who have not heard the bard: on to the crowd by {next}");
    true
}

/// Chooses the next audience.
fn choose(player: &mut Player, host: &str) -> Result<Step, BridgeError> {
    let Some(from) = player.bridge.position(host)? else { return Ok(Step::Waited("the host is nowhere".into())) };
    let trained = player.bridge.level(BARD)?.is_some_and(|level| level >= story::levels::TOP_LEVEL);
    for radius in LOOK {
        let about = listeners(player, host, radius)?;
        let found = best(&about, from, trained);
        // (Few are left about: to the next crowd by the map, before anybody is walked to far off. One 138 m off across the roofs was asked for a way for fifty
        // seconds, the party standing in the Guild's hall under the streets, 2026-12-22.)
        if radius == LOOK[0] && found.is_none_or(|(_, coins)| coins < ENOUGH) && on_to_a_crowd(player) {
            return Ok(Step::Acted("off to the next crowd".into()));
        }
        if let Some((n, _)) = found {
            let (who, at) = about[n].clone();
            log_info!(LOG, "the bard is to play to {who} and whoever stands by, {:.0} m off ({} listeners within {radius:.0} m have not heard it)", flat_distance(from, at), about.len());
            player.story.upkeep.busk.show = Some(Show::Walk(who, Instant::now()));
            return Ok(Step::Acted("chose an audience".into()));
        }
    }
    // (Everybody about has listened: those who did first do again before long.)
    let first = player.story.upkeep.busk.heard.iter().min_by_key(|(_, at)| **at).map(|(who, _)| who.clone());
    let Some(first) = first else {
        player.story.upkeep.busk.give_up();
        log_info!(LOG, "nobody is about to play to: the playing is given up");
        return Ok(Step::Acted("gave the playing up".into()));
    };
    player.story.upkeep.busk.heard.remove(&first);
    Ok(Step::Acted("chose somebody who listened long ago".into()))
}

/// Walks the host up to the audience, the bard at its heels, then has it play.
fn walk(player: &mut Player, host: &str, to: &str, since: Instant) -> Result<Step, BridgeError> {
    if since.elapsed() > WALKS.0 || travel::walk_up_stalled(player, host, to) {
        log_info!(LOG, "no way up to {to}: another audience");
        let busk = &mut player.story.upkeep.busk;
        busk.heard.insert(to.to_string(), Instant::now());
        busk.show = None;
        return Ok(Step::Acted("gave an audience up".into()));
    }
    if !travel::walk_up(player, host, to, STAND.0, STAND.1, "the audience")? {
        return Ok(Step::Acted("walking up to an audience".into()));
    }
    if player.bridge.distance(BARD, to)?.is_none_or(|d| d > STAND.1 + 2.0) && since.elapsed() < WALKS.0 - WALKS.1 {
        return Ok(Step::Waited("the bard comes up to its audience".into()));
    }
    player.travel.walk = None;
    player.state.listeners.clear();
    player.state.judged = None;
    perform(player, 1)
}

/// Tells the bard to play, for the `told`th time.
fn perform(player: &mut Player, told: u32) -> Result<Step, BridgeError> {
    player.bridge.use_spell(BARD, SONG.0, BARD)?;
    player.story.upkeep.busk.show = Some(Show::Play(Instant::now(), told));
    Ok(Step::Acted("the bard begins to play".into()))
}

/// The bard plays: until the game has judged it, or nobody listens.
fn play(player: &mut Player, since: Instant, told: u32) -> Result<Step, BridgeError> {
    if player.bridge.has_status(BARD, SONG.2)? {
        log_info!(LOG, "the bard plays badly: the playing is given up");
        player.story.upkeep.busk.give_up();
        return Ok(Step::Acted("gave the playing up".into()));
    }
    if !player.bridge.has_status(BARD, SONG.1)? {
        return match told {
            _ if since.elapsed() < PLAYS.0 => Ok(Step::Waited("the bard is about to play".into())),
            1 | 2 => perform(player, told + 1),
            _ => leave_off(player, 0),
        };
    }
    let unheard = player.state.listeners.is_empty() && since.elapsed() > PLAYS.1;
    if player.state.judged.is_some() || unheard || since.elapsed() > PLAYS.2 {
        return leave_off(player, 0);
    }
    Ok(Step::Waited("the bard plays".into()))
}

/// Has the bard leave off by a step aside, as a player's move ends a performance; `told` times it was told to already.
fn leave_off(player: &mut Player, told: usize) -> Result<Step, BridgeError> {
    /// The ways aside, in metres east and north.
    const ASIDE: [(f64, f64); 4] = [(1.6, 0.0), (-1.6, 0.0), (0.0, 1.6), (0.0, -1.6)];
    if let Some(at) = player.bridge.position(BARD)? {
        let (east, north) = ASIDE[told % ASIDE.len()];
        if let Some(spot) = player.bridge.valid_position([at[0] + east, at[1], at[2] + north], 1.0, BARD)?.filter(|p| (p[1] - at[1]).abs() < 1.5) {
            travel::walk_to(player, BARD, spot, "bg3bot_busk")?;
        }
    }
    player.story.upkeep.busk.show = Some(Show::Over(Instant::now(), told + 1));
    Ok(Step::Acted("the bard leaves off".into()))
}

/// The coins fly; then the performance is counted, and those who heard it are left alone for a while.
fn over(player: &mut Player, since: Instant, told: usize) -> Result<Step, BridgeError> {
    if since.elapsed() > TOSSED.1 && told < 4 && player.bridge.has_status(BARD, SONG.1)? {
        return leave_off(player, told);
    }
    if since.elapsed() < TOSSED.0 {
        return Ok(Step::Waited("the listeners toss their coins".into()));
    }
    let now = Instant::now();
    let mut heard: Vec<String> = player.state.listeners.iter().cloned().collect();
    let came = heard.len();
    heard.extend(player.bridge.characters_around(BARD, HEARING)?);
    let coins = player.state.coins.saturating_sub(player.story.upkeep.busk.before);
    let judged = player.state.judged;
    let busk = &mut player.story.upkeep.busk;
    // (Counted from the last count, not from the performance's begin: the listeners' coins were still in their hands as each was counted, four performances told of
    // none though six had come, and ten such in a row end the playing, 2026-12-22.)
    busk.before = player.state.coins;
    busk.heard.extend(heard.into_iter().map(|who| (who, now)));
    busk.shows = (busk.shows.0 + 1, if coins == 0 { busk.shows.1 + 1 } else { 0 });
    busk.show = None;
    let shows = busk.shows.0;
    log_info!(
        LOG,
        "the bard's performance {shows}: {} ({came} listened, {coins} coins since the last; {} coins in this run, the achievement \"{BUSKER}\" is a hundred)",
        judged.map_or("not judged", |well| if well { "played well" } else { "it did not please" }),
        player.state.coins
    );
    if shows.is_multiple_of(SAVED_EVERY) {
        log_info!(LOG, "the coins so far are kept: saving the game (quicksave)");
        player.save()?;
    }
    Ok(Step::Acted("the bard has played".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_group_worth_most_for_its_walk_is_played_to() {
        let at = |name: &str, x: f64| (name.to_string(), [x, 0.0, 0.0]);
        let about = [at("alone, near", 5.0), at("of three", 30.0), at("of three", 31.0), at("of three", 32.0), at("alone, far", 90.0)];
        assert_eq!(best(&about, [0.0; 3], false).map(|(n, _)| about[n].0.as_str()), Some("of three"));
        let crowd: Vec<(String, Pos)> = (0..12).map(|n| at("crowd", 20.0 + n as f64 * 0.3)).chain([at("pair", 60.0), at("pair", 61.0)]).collect();
        assert_eq!(best(&crowd, [0.0; 3], false).map(|(n, _)| crowd[n].0.as_str()), Some("pair"), "a crowd is nearly impossible to please");
        assert_eq!(best(&[], [0.0; 3], false), None);
        let floors = [at("below", 10.0), ("above".to_string(), [10.0, 9.0, 0.0]), ("above".to_string(), [11.0, 9.0, 0.0])];
        assert_eq!(best(&floors, [0.0; 3], false).map(|(n, _)| floors[n].0.as_str()), Some("above"), "one on another floor is not of the group");
    }

    #[test]
    fn a_load_keeps_what_was_played_and_whether_it_is_over() {
        let mut busk = Busk { over: true, shows: (9, 2), trips: 1, show: Some(Show::Play(Instant::now(), 1)), ..Busk::default() };
        busk.heard.insert("somebody".into(), Instant::now());
        let after = busk.loaded();
        assert!(after.over && after.show.is_none() && after.heard.is_empty() && !after.under_way());
        assert_eq!((after.shows, after.trips), ((9, 0), 1), "what was played and travelled counts on");
    }
}
