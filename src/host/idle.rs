//! The idle watch: every stretch of more than a second in which the party stood and the bot did nothing, outside what
//! excuses standing, is told in the log with what the steps said meanwhile.
//!
//! The user's rule (2026-12-14): the bot is never inactive for more than a second without a good reason, and where it
//! is, the code is mended. Six hours' log held more than an hour of such seconds that nobody had seen: three seconds
//! after every walk no way was found for, a second and a half before every window was touched, steps that asked the
//! game things for seconds on end. So each of them is told, with its cause:
//!
//! - **standing** is told by where the party stands: after a step the host and its companions are asked about, in
//!   one request (at every step while they stand, a few times a second while they walk), so a party that walked
//!   through a long step did not stand through it. Where there is no party to see (a menu), what the bot does is all
//!   there is to go by;
//! - **doing nothing** by what the bot did to the game ([`crate::bridge::Bridge::take_deeds`]): an order, a click, a
//!   key. A step that says it acted and told the game nothing (a walk no way was found for) did nothing;
//! - **excused** is the time that is the game's own ([`excused`]): an enemy's turn, a scene, a loading screen, a line
//!   spoken, the dice, a platform's ride, a rest, a save; and the time the game does not answer at all.
//!
//! A stretch is told once it is over, with its length; one that goes on is told of every [`AGAIN`]; and the log hears
//! one line in [`AGAIN`] at the most, which carries all that was not told yet (a stall made of short stretches, each
//! ended by a click that changed nothing, is one line every ten seconds and not one a second). Every second of a
//! stretch longer than [`LEAST`] is told once: the lines add up to the time lost.
//!
//! What the watch above cannot see is told too ([`Round`]): a bot that does the same thing to the game over and over on
//! one spot is not idle, and gets nowhere. Eight minutes went so, on two baskets side by side that the host turned
//! between, an order a step, and no line told of it.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::bridge::osi::Pos;
use crate::bridge::BridgeError;
use crate::log_warning;
use crate::logging::Logger;
use crate::play::{self, Player};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.idle");

/// How long the party may stand with nothing done before the stretch is one to tell of.
const LEAST: Duration = Duration::from_secs(1);
/// How often the log is told at the most, and how often of a stretch that goes on.
const AGAIN: Duration = Duration::from_secs(10);
/// How far one of the party moves between two looks to have moved, in metres (height counted: a ladder, a lift).
const MOVED: f64 = 0.3;
/// How often a party that walks is looked at (one that stands is looked at after every step: its stretch ends to a
/// step's length; each look is one request, some four thousandths of a second of the story's time).
const LOOK_EVERY: Duration = Duration::from_millis(200);
/// The most kinds of step a line names.
const NAMED: usize = 6;
/// The most letters of a step's words a line quotes.
const QUOTED: usize = 110;
/// How long the watch may hear of no step before what it knew is of no use (the game was stopped for the battery, or
/// started again: the steps come a few hundredths of a second apart while the bot plays).
const UNWATCHED: Duration = Duration::from_secs(3);

/// How long the bot may do the same thing on one spot before the log is told that it gets nowhere, and how often it is
/// told again while it goes on.
const ROUND_FOR: Duration = Duration::from_secs(20);
/// How often it has done it by then, at the least (a thing done twice with a long wait between is no going round).
const ROUND_TIMES: u32 = 20;
/// How far the host gets from where it began to have got somewhere, in metres.
const ROUND_SPOT: f64 = 4.0;

/// How the waits whose time is the game's own begin: a fight's turns (the enemies', and the party's own blows and
/// walks playing out, which the fight waits on by the game's events), a scene or a loading screen, a conversation's
/// line or shot, the dice (a check's, a trap's), a journey's loading screen, a platform's ride, a rest, a save (the game
/// hears nothing while it writes), a load, the tadpoles' own show and a level's (anything done in it meanwhile stops it
/// from ending).
const BEGINS: [&str; 20] = [
    "an enemy's turn",
    "the party's actions are under way",
    "the turn's end:",
    "loading or a cutscene",
    "a dialog line is playing",
    "a dialog's shot",
    "the dice are rolling",
    "the dice are not shown yet",
    "the answer is being taken",
    "disarming a trap",
    "travelling",
    "a platform is on its way",
    "the party rests",
    "the long rest is under way",
    "the day is ending",
    "the game is being saved",
    "the game is saving",
    "the last quicksave is asked for",
    "a tadpole s",
    "the level-up screen opens its show",
];
/// How the waits of an objective that are the game's own end (each begins with the objective's name): a platform
/// on its way, the moment everybody is given to stand on it before it leaves (one still stepping on falls off), and
/// a shadow that watches what is to be taken, waited out in hiding until it has passed.
const ENDS: [&str; 3] = [": the platform is on its way", ": everybody settles aboard", ": a shadow watches it"];

/// Whether a wait for `reason` is time of the game's own, in which the party may stand: nothing the bot does would
/// make it shorter.
fn excused(reason: &str) -> bool {
    BEGINS.iter().any(|begins| reason.starts_with(begins)) || ENDS.iter().any(|ends| reason.ends_with(ends))
}

/// Where the party was found after a step.
#[derive(Debug, Clone, Copy)]
enum Party<'a> {
    /// it was not looked at (it walked a moment ago, or the game did not answer)
    Unseen,
    /// there is none to see (no game loaded): what the bot does is all there is to go by
    Nobody,
    /// it stands at these spots, the host first
    At(&'a [Pos]),
}

/// A step, as the watch is told of it.
#[derive(Debug, Clone, Copy)]
struct Report<'a> {
    /// when it began
    began: Instant,
    /// when it ended
    ended: Instant,
    /// where the party was found as it ended
    party: Party<'a>,
    /// when the bot first and last did something to the game in it (None: it did nothing)
    deeds: Option<(Instant, Instant)>,
    /// whether its time is the game's own
    excused: bool,
    /// what it did or waited for, in the step's own words
    what: &'a str,
}

/// What the steps of a stretch said: one kind of step, how often it came, and the longest it took.
#[derive(Debug, Clone, PartialEq)]
struct Said {
    /// the step's words
    what: String,
    /// how many steps said so
    times: u32,
    /// the longest of them
    longest: Duration,
}

/// Adds a step that said `what` and took `took` to what was `said`.
fn say(said: &mut Vec<Said>, what: &str, times: u32, took: Duration) {
    match said.iter_mut().find(|s| s.what == what) {
        Some(s) => (s.times, s.longest) = (s.times + times, s.longest.max(took)),
        None => said.push(Said { what: what.to_string(), times, longest: took }),
    }
}

/// A stretch of inaction: the party stands, and nothing is done.
#[derive(Debug, Clone)]
struct Stretch {
    /// since when
    since: Instant,
    /// until when it is known to have lasted (the party was last seen standing then)
    until: Instant,
    /// up to when the log was told of it
    told: Instant,
    /// what its steps said that the log was not told yet
    said: Vec<Said>,
}

impl Stretch {
    /// A stretch that begins at `at`.
    fn beginning(at: Instant) -> Stretch {
        Stretch { since: at, until: at, told: at, said: Vec::new() }
    }
}

/// The inaction the log was not told of yet.
#[derive(Debug, Clone, Default)]
struct Untold {
    /// how long it lasted in all
    time: Duration,
    /// how many stretches it is of
    stretches: u32,
    /// the longest of them, from its beginning
    longest: Duration,
    /// what their steps said
    said: Vec<Said>,
}

impl Untold {
    /// Adds `time` of a stretch that has lasted `whole` so far, with what its steps `said`.
    fn add(&mut self, time: Duration, whole: Duration, said: Vec<Said>) {
        self.time += time;
        self.stretches += 1;
        self.longest = self.longest.max(whole);
        for s in said {
            say(&mut self.said, &s.what, s.times, s.longest);
        }
    }
}

/// The same thing done to the game again and again, on one spot.
#[derive(Debug, Clone)]
struct Round {
    /// the step's words
    what: String,
    /// since when
    since: Instant,
    /// where the host stood then
    at: Pos,
    /// how many steps did it
    times: u32,
    /// when the log was last told (when it began, before the first telling)
    told: Instant,
}

impl Round {
    /// Notes at `now` a step that did `what` to the game, the host last seen at `host`; the line for the log where the
    /// same has been done on one spot for [`ROUND_FOR`] since the log was last told. Another thing done, or a host
    /// that got away, begins the count anew.
    fn note(round: &mut Option<Round>, what: &str, host: Option<Pos>, now: Instant) -> Option<String> {
        let Some(at) = host else {
            *round = None;
            return None;
        };
        match round.as_mut().filter(|r| r.what == what && apart(r.at, at) <= ROUND_SPOT) {
            Some(r) => {
                r.times += 1;
                if now.saturating_duration_since(r.told) < ROUND_FOR || r.times < ROUND_TIMES {
                    return None;
                }
                r.told = now;
                let what: String = r.what.chars().take(QUOTED).collect();
                Some(format!(
                    "going nowhere {:.0} s: {what} x{}, the host within {ROUND_SPOT} m of [{:.0}, {:.0}, {:.0}]",
                    now.saturating_duration_since(r.since).as_secs_f64(),
                    r.times,
                    r.at[0],
                    r.at[1],
                    r.at[2]
                ))
            }
            None => {
                *round = Some(Round { what: what.to_string(), since: now, at, times: 1, told: now });
                None
            }
        }
    }
}

/// The idle watch.
#[derive(Debug, Default)]
pub(crate) struct Watch {
    /// where the party stood when last seen
    stood: Option<Vec<Pos>>,
    /// when it was last seen to have moved, if it had at the last look (a party that walks is looked at less often)
    walking: Option<Instant>,
    /// the stretch of inaction under way (None: the time is the game's own)
    stretch: Option<Stretch>,
    /// what the log was not told of yet, of stretches that are over
    untold: Untold,
    /// when the log was last told
    told: Option<Instant>,
    /// when the last step noted ended
    noted: Option<Instant>,
    /// the thing the bot does again and again on one spot, if it does
    round: Option<Round>,
}

impl Watch {
    /// Tells the watch of the step that began at `began` and came to `step`, and the log of the inaction that is due
    /// to be told: what the bot did to the game in the step, where the party stands after it, and whether the step's
    /// time is the game's own (a wait the game alone ends; a game that does not answer: loading, paused, gone).
    pub(crate) fn follow(&mut self, player: &Player, began: Instant, step: &Result<play::Step, BridgeError>) {
        let deeds = player.bridge.take_deeds();
        let (what, excused) = match step {
            Ok(play::Step::Waited(reason)) => (reason.clone(), excused(reason)),
            Ok(play::Step::Acted(what)) if deeds.is_some() => (format!("did: {what}"), false),
            // (It says it acted, and told the game nothing: a walk no way was found for, an order that came to none.)
            Ok(play::Step::Acted(what)) => (format!("did nothing: {what}"), false),
            Ok(play::Step::Finished) => (String::new(), true),
            // (A step given up for a listing the game is still making, or for a request refused, is the bot's own time.)
            Err(e) => (e.to_string(), e.busy() || matches!(e, BridgeError::Unavailable(_))),
        };
        let seen = if excused || self.walking.is_some_and(|at| at.elapsed() < LOOK_EVERY) { None } else { stands(player).ok() };
        let party = match &seen {
            None => Party::Unseen,
            Some(None) => Party::Nobody,
            Some(Some(spots)) => Party::At(spots),
        };
        if let Some(line) = self.note(&Report { began, ended: Instant::now(), party, deeds, excused, what: &what }) {
            log_warning!(LOG, "{line}");
        }
        // (Only what was done to the game counts: the waits between are neither here nor there.)
        if deeds.is_some() && matches!(step, Ok(play::Step::Acted(_))) {
            let host = self.stood.as_ref().and_then(|spots| spots.first().copied());
            if let Some(line) = Round::note(&mut self.round, &what, host, Instant::now()) {
                log_warning!(LOG, "{line}");
            }
        }
    }

    /// Notes a step; the line for the log, when one is due.
    fn note(&mut self, step: &Report) -> Option<String> {
        if self.noted.replace(step.ended).is_some_and(|noted| step.began.saturating_duration_since(noted) > UNWATCHED) {
            // (Nobody played meanwhile: the stretch that ran ended with the last step, and the party is seen afresh.)
            self.close(None);
            self.stood = None;
        }
        if step.excused {
            // (What ran until the game's own time began is told; nothing runs while it lasts.)
            self.close(None);
            return self.tell(step.ended);
        }
        let stretch = self.stretch.get_or_insert_with(|| Stretch::beginning(step.began));
        match step.deeds {
            Some((first, last)) => {
                // (Up to the first thing done the step was of the stretch that ran; what it takes after the last is of
                // the next, which begins with it.)
                say(&mut stretch.said, step.what, 1, first.saturating_duration_since(step.began));
                self.close(Some(first));
                let mut after = Stretch::beginning(last);
                say(&mut after.said, step.what, 1, step.ended.saturating_duration_since(last));
                self.stretch = Some(after);
            }
            None => say(&mut stretch.said, step.what, 1, step.ended.saturating_duration_since(step.began)),
        }
        match step.party {
            Party::At(spots) => self.sight(step.ended, spots),
            // (Nobody to see: the bot's own doings are all there is to go by.)
            Party::Nobody => {
                if let Some(stretch) = self.stretch.as_mut() {
                    stretch.until = stretch.until.max(step.ended);
                }
            }
            // (Not looked at: the next look tells whether it stood through this step too.)
            Party::Unseen => {}
        }
        self.tell(step.ended)
    }

    /// The party was seen at `at`, standing at `spots`: one of it that moved, or another party than before (or the
    /// first seen), ends the stretch that ran, at the last look that found it standing, and the next begins.
    fn sight(&mut self, at: Instant, spots: &[Pos]) {
        let moved = self.stood.as_ref().is_none_or(|stood| stood.len() != spots.len() || stood.iter().zip(spots).any(|(a, b)| apart(*a, *b) > MOVED));
        self.stood = Some(spots.to_vec());
        self.walking = moved.then_some(at);
        match self.stretch.as_mut() {
            Some(stretch) if !moved => stretch.until = stretch.until.max(at),
            _ => {
                self.close(None);
                self.stretch = Some(Stretch::beginning(at));
            }
        }
    }

    /// Ends the stretch that runs: at `at` where the bot did something then, else when the party was last seen
    /// standing. What the log was not told of it yet is kept to be told, where it lasted longer than [`LEAST`].
    fn close(&mut self, at: Option<Instant>) {
        let Some(stretch) = self.stretch.take() else { return };
        let end = at.map_or(stretch.until, |at| at.max(stretch.until));
        let whole = end.saturating_duration_since(stretch.since);
        if whole > LEAST {
            self.untold.add(end.saturating_duration_since(stretch.told), whole, stretch.said);
        }
    }

    /// The line for the log at `now`, where one is due: what was not told yet of the stretches that are over, and of
    /// one that has gone on for [`AGAIN`] since it was last told of; nothing within [`AGAIN`] of the last line.
    fn tell(&mut self, now: Instant) -> Option<String> {
        if self.told.is_some_and(|told| now.saturating_duration_since(told) < AGAIN) {
            return None;
        }
        let mut going = None;
        if let Some(stretch) = self.stretch.as_mut() {
            let untold = stretch.until.saturating_duration_since(stretch.told);
            if untold >= AGAIN {
                let whole = stretch.until.saturating_duration_since(stretch.since);
                self.untold.add(untold, whole, std::mem::take(&mut stretch.said));
                stretch.told = stretch.until;
                going = Some(whole);
            }
        }
        if self.untold.stretches == 0 {
            return None;
        }
        let untold = std::mem::take(&mut self.untold);
        self.told = Some(now);
        Some(line(&untold, going))
    }
}

/// Where the party stands now, the host first, then the companions in it, asked in one request; None where there is
/// no party to see (no host known yet, no level loaded, a host between two levels).
fn stands(player: &Player) -> Result<Option<Vec<Pos>>, BridgeError> {
    let (Some(host), Some(_)) = (player.story.host(), player.state.level.as_ref()) else { return Ok(None) };
    let companions = player.story.companions();
    let mut asks: Vec<(&str, Vec<Value>)> = vec![("GetPosition", vec![json!(host), Value::Null, Value::Null, Value::Null])];
    for c in &companions {
        asks.push(("IsPartyMember", vec![json!(c), json!(0), Value::Null]));
        asks.push(("GetPosition", vec![json!(c), Value::Null, Value::Null, Value::Null]));
    }
    // (Asked ahead, and read off what was answered: the questions below cost no request of their own.)
    player.bridge.ask_ahead(&asks)?;
    let mut spots: Vec<Pos> = player.bridge.position(host)?.into_iter().collect();
    for c in &companions {
        if player.bridge.in_party(c)? {
            spots.extend(player.bridge.position(c)?);
        }
    }
    Ok((!spots.is_empty()).then_some(spots))
}

/// How far apart two spots are, height counted.
fn apart(a: Pos, b: Pos) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The log's line for the inaction not told yet (`going`: how long the stretch that still runs has lasted by now,
/// where part of it is told).
fn line(untold: &Untold, going: Option<Duration>) -> String {
    let secs = |d: Duration| format!("{:.1} s", d.as_secs_f64());
    let which = match (untold.stretches, going) {
        (1, Some(whole)) if whole > untold.time => format!(" (going on: {} by now)", secs(whole)),
        (1, Some(_)) => " (going on)".to_string(),
        (1, None) if untold.longest > untold.time => format!(" (the last of {})", secs(untold.longest)),
        (1, None) => String::new(),
        (n, going) => format!(" ({n} stretches, the longest {}{})", secs(untold.longest), if going.is_some() { ", one going on" } else { "" }),
    };
    let mut said: Vec<String> = untold
        .said
        .iter()
        .take(NAMED)
        .map(|s| {
            let what: String = s.what.chars().take(QUOTED).collect();
            let times = if s.times > 1 { format!(" x{}", s.times) } else { String::new() };
            let long = if s.longest >= LEAST { format!(" (a step of {})", secs(s.longest)) } else { String::new() };
            format!("{what}{times}{long}")
        })
        .collect();
    if untold.said.len() > NAMED {
        said.push(format!("and {} more kinds of step", untold.said.len() - NAMED));
    }
    format!("idle {}{which}: {}", secs(untold.time), said.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_thing_done_on_one_spot_for_long_is_told_as_going_nowhere() {
        let (mut round, began) = (None, Instant::now());
        let at = |ms: u64| began + Duration::from_millis(ms);
        let mut lines = Vec::new();
        for i in 0..400_u32 {
            lines.extend(Round::note(&mut round, "did: opening a container", Some([34.0, 8.0, -210.0 + f64::from(i % 2)]), at(u64::from(i) * 150)));
        }
        assert_eq!(lines.len(), 2, "a minute of it is told every twenty seconds: {lines:?}");
        assert!(lines[0].starts_with("going nowhere 20 s: did: opening a container x1"), "{lines:?}");
        // (A host that gets away has got somewhere, and so has a bot that does another thing.)
        let mut round = None;
        for i in 0..400_u32 {
            assert_eq!(Round::note(&mut round, "did: walking", Some([f64::from(i), 0.0, 0.0]), at(u64::from(i) * 150)), None);
        }
        let mut round = None;
        for i in 0..400_u64 {
            assert_eq!(Round::note(&mut round, if i % 30 == 0 { "did: a" } else { "did: b" }, Some([0.0; 3]), at(i * 150)), None);
        }
    }

    /// A watch fed steps one after another: each step's result is the line it gave, if any.
    struct Feed {
        /// the watch
        watch: Watch,
        /// the time the step fed next begins
        now: Instant,
    }

    impl Feed {
        /// A feed that begins now, with a party seen at the spot 0 a moment before: the watch knows where it stands.
        fn new() -> Feed {
            let mut feed = Feed { watch: Watch::default(), now: Instant::now() };
            assert_eq!(feed.step(100, Some(0.0), false, "x: walking", false), None);
            feed
        }

        /// A step of `ms` after which the party is found at `x` (None: no party to see), that did something as it
        /// began where `acts`, and said `what` (`excused`: the game's own time).
        fn step(&mut self, ms: u64, x: Option<f64>, acts: bool, what: &str, excused: bool) -> Option<String> {
            let began = self.now;
            self.now += Duration::from_millis(ms);
            let spots = x.map(|x| [[x, 0.0, 0.0], [x + 2.0, 0.0, 0.0]]);
            let party = spots.as_ref().map_or(Party::Nobody, |s| Party::At(&s[..]));
            self.watch.note(&Report { began, ended: self.now, party, deeds: acts.then_some((began, began)), excused, what })
        }

        /// A step of `ms` after which the party is not looked at, waiting for `what`.
        fn unseen(&mut self, ms: u64, what: &str) -> Option<String> {
            let began = self.now;
            self.now += Duration::from_millis(ms);
            self.watch.note(&Report { began, ended: self.now, party: Party::Unseen, deeds: None, excused: false, what })
        }

        /// `n` steps of 100 ms with the party standing at `x`, waiting for `what`; the lines they gave.
        fn wait(&mut self, n: usize, x: f64, what: &str) -> Vec<String> {
            (0..n).filter_map(|_| self.step(100, Some(x), false, what, false)).collect()
        }
    }

    #[test]
    fn a_second_of_standing_with_nothing_done_is_told_once_it_is_over() {
        let mut feed = Feed::new();
        assert!(feed.wait(30, 0.0, "the map opens").is_empty(), "nothing is told while the stretch runs short of ten seconds");
        let line = feed.step(100, Some(0.0), true, "did: travelled to a waypoint", false).expect("the click ends the stretch: told");
        assert_eq!(line, "idle 3.0 s: the map opens x30; did: travelled to a waypoint");
        // (The stretch after the click is short: none to tell of.)
        assert!(feed.wait(8, 0.0, "travelling").is_empty());
        assert!(feed.step(100, Some(9.0), false, "x: walking", false).is_none(), "under a second of standing is nothing");
    }

    #[test]
    fn walking_is_no_inaction_and_the_game_s_own_time_excuses_standing() {
        let mut feed = Feed::new();
        for i in 1..100 {
            assert!(feed.step(100, Some(f64::from(i)), false, "explore: walking", false).is_none(), "a party that moves is not idle, whatever the step says");
        }
        for _ in 0..200 {
            assert!(feed.step(100, Some(99.0), false, "an enemy's turn", true).is_none(), "the enemies' turns are theirs");
        }
        assert!(feed.wait(12, 99.0, "the party's turn").is_empty(), "the stretch begins as the game's own time ends");
        let line = feed.step(100, Some(99.0), true, "did: struck", false).expect("more than a second before the blow");
        assert_eq!(line, "idle 1.2 s: the party's turn x12; did: struck");
    }

    #[test]
    fn a_stretch_before_the_game_s_own_time_is_told_as_that_time_begins() {
        let mut feed = Feed::new();
        assert!(feed.wait(21, 0.0, "a window is on show").is_empty());
        let line = feed.step(100, Some(0.0), false, "loading or a cutscene (root)", true).expect("told as the scene begins");
        assert_eq!(line, "idle 2.1 s: a window is on show x21", "up to the last look that found the party standing");
    }

    #[test]
    fn a_long_stall_is_one_line_every_ten_seconds_and_every_second_is_told_once() {
        let mut feed = Feed::new();
        let lines = feed.wait(350, 0.0, "x under way");
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert_eq!(lines[0], "idle 10.0 s (going on): x under way x100");
        assert_eq!(lines[1], "idle 10.0 s (going on: 20.0 s by now): x under way x100");
        assert_eq!(lines[2], "idle 10.0 s (going on: 30.0 s by now): x under way x100");
        // (It ends after 35 s: the five not told yet are told once ten seconds have gone by since the last line.)
        assert!(feed.step(100, Some(50.0), false, "x: walking", false).is_none(), "within ten seconds of the last line");
        let mut after = Vec::new();
        for i in 0..80 {
            after.extend(feed.step(100, Some(51.0 + f64::from(i)), false, "x: walking", false));
        }
        assert_eq!(after, vec!["idle 5.0 s (the last of 35.0 s): x under way x50; x: walking".to_string()]);
    }

    #[test]
    fn short_stretches_one_after_another_are_told_together() {
        let mut feed = Feed::new();
        let mut lines = Vec::new();
        for _ in 0..8 {
            // (A click that changes nothing every three seconds: each stretch ends with it, and the next begins.)
            lines.extend(feed.wait(29, 0.0, "x under way"));
            lines.extend(feed.step(100, Some(0.0), true, "did: x", false));
        }
        assert_eq!(lines.len(), 3, "the first at once, then one line in ten seconds: {lines:?}");
        assert_eq!(lines[0], "idle 2.9 s: x under way x29; did: x");
        assert_eq!(lines[1], "idle 9.0 s (3 stretches, the longest 3.0 s): did: x x6; x under way x87");
    }

    #[test]
    fn a_step_that_did_nothing_for_long_is_named_with_how_long_it_took() {
        let mut feed = Feed::new();
        // (Four seconds of questions, the party standing where it stood after them.)
        assert!(feed.step(4000, Some(0.0), false, "did nothing: explore", false).is_none(), "it runs still");
        let line = feed.step(100, Some(0.0), true, "did: walked on", false).expect("told as the order ends it");
        assert_eq!(line, "idle 4.0 s: did nothing: explore (a step of 4.0 s); did: walked on");
        // (The same step with the party elsewhere after it: it walked meanwhile, and did not stand.)
        let mut feed = Feed::new();
        assert!(feed.step(4000, Some(30.0), false, "did nothing: explore", false).is_none());
        assert!(feed.step(100, Some(40.0), true, "did: walked on", false).is_none(), "a party that walked through a long step did not stand through it");
    }

    #[test]
    fn a_party_not_looked_at_is_taken_to_have_stood_only_once_the_next_look_finds_it_there() {
        let mut feed = Feed::new();
        assert!(feed.wait(3, 0.0, "x under way").is_empty());
        for _ in 0..20 {
            assert!(feed.unseen(100, "x under way").is_none());
        }
        // (Found gone at the next look: the stretch ended when it was last seen standing, three tenths of a second in.)
        assert!(feed.step(100, Some(8.0), false, "x: walking", false).is_none());
        assert!(feed.step(100, Some(9.0), true, "did: x", false).is_none(), "two seconds nobody looked are no standing");
        // (Found where it stood: it stood through the steps nobody looked.)
        let mut feed = Feed::new();
        assert!(feed.wait(3, 0.0, "x under way").is_empty());
        for _ in 0..20 {
            assert!(feed.unseen(100, "x under way").is_none());
        }
        assert!(feed.wait(1, 0.0, "x under way").is_empty());
        let line = feed.step(100, Some(0.0), true, "did: x", false).expect("it stood all the while");
        assert_eq!(line, "idle 2.4 s: x under way x24; did: x");
    }

    #[test]
    fn a_watch_that_heard_of_no_step_for_a_while_begins_afresh() {
        let mut feed = Feed::new();
        assert!(feed.wait(5, 0.0, "x under way").is_empty());
        // (The game was stopped for a minute and started again: the party stands where it stood.)
        feed.now += Duration::from_secs(60);
        assert!(feed.wait(9, 0.0, "x under way").is_empty(), "the minute nobody played is no inaction of the bot's");
        let line = feed.step(100, Some(0.0), true, "did: x", false);
        assert_eq!(line, None, "nor is the half second before it and the second after one stretch");
    }

    #[test]
    fn with_no_party_to_see_what_the_bot_does_is_all_there_is_to_go_by() {
        let mut feed = Feed { watch: Watch::default(), now: Instant::now() };
        for _ in 0..15 {
            assert!(feed.step(100, None, false, "waiting for the pause menu", false).is_none());
        }
        let line = feed.step(100, None, true, "did: clicked Options", false).expect("a menu waited on for a second and a half");
        assert_eq!(line, "idle 1.5 s: waiting for the pause menu x15; did: clicked Options");
    }

    #[test]
    fn the_game_s_own_time_is_known_by_what_the_step_waits_for() {
        for reason in [
            "an enemy's turn",
            "a dialog line is playing",
            "loading or a cutscene (root, ScreenFade)",
            "the dice are rolling",
            "travelling",
            "a platform is on its way",
            "ride the disc up: the platform is on its way",
            "ride the disc up: everybody settles aboard",
            "take the key of the trial: a shadow watches it",
            "the turn's end: End Turn is pressed",
            "a tadpole swims to its power",
            "a tadpole sinks into its power",
        ] {
            assert!(excused(reason), "{reason}");
        }
        for reason in ["wake the disc with a gem under way", "a container's window is on show", "the map opens", "explore the lands: walking", "leaving camp", "a conversation is running"] {
            assert!(!excused(reason), "{reason}");
        }
    }

    /// Every `.rs` file under `dir`, read.
    fn sources(dir: &std::path::Path, out: &mut String) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push_str(&std::fs::read_to_string(&path).unwrap());
            }
        }
    }

    #[test]
    fn every_excuse_is_a_wait_the_player_still_names() {
        // (A wait renamed in the player would be an excuse that excuses nothing: told here, not found out in the log.)
        let mut code = String::new();
        sources(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/play"), &mut code);
        for words in BEGINS.iter().chain(&ENDS) {
            assert!(code.contains(words.trim_start_matches(':').trim()), "no step of the player waits for {words:?} any more");
        }
    }
}
