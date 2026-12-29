//! Keeps the game and the bot going: starts the game (or attaches to the one running), plays step by step, and deals
//! with what goes wrong around it.
//!
//! - **Battery**: below 30% the game is saved (F5, quicksave) and stopped; play resumes at 90% (see [`super::power`]).
//! - **Crash**: the game's crash reporter is closed and the game started again; it goes on from the latest save. What the
//!   game crashes at twice within the hour is put off ([`super::launch::crashes`]).
//! - **Hang**: a game that draws no frame for [`HANG`] is stopped and started again.
//! - **Sound**: muted while the game is not on screen, full volume when it is (see [`super::audio`]).
//! - **Frame rate**: measured at 1x speed now and then while playing (see [`super::framerate`]); under 30 frames a
//!   second on average the next start uses the next step down of the graphics ladder, over 60 the next step up (see
//!   [`super::settings`]).
//! - **Idleness**: every stretch of more than a second in which the party stood and the bot did nothing, outside the
//!   game's own time, is told in the log with what the steps said meanwhile (see [`super::idle`]).
//!
//! Only one game ever runs: the bot starts one only when no `bg3` process exists, and a stop waits until none is left.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::audio::Muter;
use super::framerate::{Meter, Reads};
use super::launch::crashes::{self, Crashes, TOO_MANY};
use super::launch::steam;
use super::launch::{self, Launcher};
use super::power::{self, Gate};
use super::settings;
use crate::base::{home, sleep, stopped, Interrupted};
use crate::bridge::{Bridge, BridgeError};
use crate::campaigns::Difficulty;
use crate::logging::Logger;
use crate::play::memory::Memory;
use crate::play::menus::creation::Character;
use crate::play::story::walkthrough::branches;
use crate::play::{Player, Step};
use crate::{log_debug, log_error, log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.supervisor");

/// A game drawing no frame for this long is restarted.
pub const HANG: Duration = Duration::from_secs(180);
/// A game whose story answers nothing for this long, frames drawn or not, is restarted (a load takes a minute or two).
pub const STORY_HANG: Duration = Duration::from_secs(6 * 60);
/// How long a start may take before the bridge answers.
pub const START_TIMEOUT: Duration = Duration::from_secs(240);
/// The least speed the game runs at while a level-up screen is up (faster where a faster one is asked for).
const LEVEL_UP_SPEED: f64 = 8.0;
/// How long a game that runs already, but whose bridge does not answer, is waited for before it is restarted.
const GONE_TIMEOUT: Duration = Duration::from_secs(30);
/// The least average frame rate accepted.
pub const MIN_FPS: f64 = 30.0;
/// The average frame rate above which the graphics are raised a step.
pub const HIGH_FPS: f64 = 60.0;
/// How long the bot pauses between two steps while there is something for it to do. ("Help to speed up decision making in battle, try no delay", and then "further reduce
/// delay between ALL actions", the user, 2026-12-26.)
const STEP_PACE: Duration = Duration::from_millis(5);
/// How long a save asked for is given to be written before the game is stopped.
const SAVE_TIME: Duration = Duration::from_secs(8);
/// How long a step may take before the log tells what it asked of the game.
const SLOW_STEP: Duration = Duration::from_millis(400);
/// How long the game's story waits for the bot's next question once it has answered one, and for how long at most at a time, in microseconds. (At a millisecond and a half the bot's next came too late
/// more often than not, and waited for the frame to go by: nine and a half milliseconds a question, hundreds of them in a step that chooses where to go. At these six, and as many frames a second,
/// 2026-12-28.)
const LINGER: (u32, u32) = (4_000, 14_000);
/// How long a step must take to be told of in the log at all times: the party stands meanwhile.
const STANDING_STEP: Duration = Duration::from_millis(1200);
/// How often Steam is looked at while the game runs.
const STEAM_EVERY: Duration = Duration::from_secs(20);
/// How long before the game was found gone the system's report of its crash may have been written.
const REPORT_AHEAD: Duration = Duration::from_secs(60);
/// How often the log sums up how the steps went (how many, how long, how much each asked).
const CADENCE_EVERY: Duration = Duration::from_secs(60);
/// The most of the game's time a frame may cover, in seconds: with more, the game's client falls behind the walk of
/// the character under control, and puts it back where it was a moment before once it arrives (a small teleport,
/// measured: none at 53 milliseconds a frame, some at 77 and more). The game runs no faster than its frames allow.
pub const FRAME_TIME: f64 = 0.055;
/// The most frames drawn in a real second: enough for twice the normal speed (see [`FRAME_TIME`]), and no more, so that the graphics chip has
/// time for the system's other windows. (It was busy 98% of its time and the user's terminal flickered beside the game; measured at 1920x1200: 99% at 60 frames,
/// 80% at 40, 70% at 30, 2026-12-23. The screen flickered again at 46 of 2336x1460: 82% on the average and 94% at the most there, 77% and 91% at 37, 2026-12-26.)
const MOST_FRAMES: u32 = 38;
/// The most frames drawn in a real second while the game runs no faster than normal, as in every talk and scene.
const CALM_FRAMES: u32 = 30;
/// The span over which the frame rate the speed follows is measured.
const SPEED_WINDOW: Duration = Duration::from_secs(3);
/// The speed while the frame rate is not measured yet.
const UNMEASURED: f64 = 2.0;
/// The steps the speed is set in.
const SPEED_STEP: f64 = 0.25;
/// The clocks of the game that run fast (the system's ids: all that tell the time of day or the time passed).
#[cfg(target_os = "linux")]
const FAST_CLOCKS: [u32; 6] = [0, 1, 4, 5, 6, 7];
/// The clocks of the game that run fast (the system's ids: all that tell the time of day or the time passed).
#[cfg(target_os = "macos")]
const FAST_CLOCKS: [u32; 6] = [0, 4, 5, 6, 8, 9];
/// How long after a cutscene's end the game goes back to its speed.
const AFTER_CUTSCENE: Duration = Duration::from_millis(250);

/// How the supervisor runs.
#[derive(Debug, Clone)]
pub struct Options {
    /// how to start the game
    pub launcher: Launcher,
    /// never start or stop the game (attach to one started by hand)
    pub no_launch: bool,
    /// stop after this many steps (tests, a short run)
    pub max_steps: Option<u64>,
    /// pause between steps
    pub pace: Duration,
    /// start a new playthrough instead of going on from the latest save
    pub new_game: bool,
}

/// The supervisor.
pub struct Supervisor {
    /// how it runs
    opts: Options,
    /// the player
    pub player: Player,
    /// the battery gate
    gate: Gate,
    /// the sound
    muter: Muter,
    /// the last frame count seen and when it last changed
    frames: Option<(i64, Instant)>,
    /// the frame rate at 1x, measured now and then for the graphics ladder
    meter: Meter,
    /// the speed the running game was last told (None: not told yet)
    speed_now: Option<f64>,
    /// since when no cutscene plays (the game goes back to its speed a moment after one ends)
    calm_since: Option<Instant>,
    /// the frame count and time at the start of the window the speed follows
    speed_window: Option<(i64, Instant)>,
    /// the frame rate of late
    fps_now: Option<f64>,
    /// what the game still reads of the world about the party
    reads: Reads,
    /// whether the graphics ladder's step changed since the game started: the game is saved and started again at
    /// the next quiet moment (it reads its settings as it starts)
    regrade: bool,
    /// the process whose bridge last answered (none once the bot itself stopped the game)
    answered: Option<i64>,
    /// when the game was found gone with nothing left of it, until it is told whether it crashed or was closed
    vanished: Option<SystemTime>,
    /// how the steps of the minute went
    cadence: Cadence,
    /// the watch for the party standing with nothing done
    idle: super::idle::Watch,
    /// the watch on Steam beside the game
    steam: SteamWatch,
    /// what the party was at when the game crashed
    crashes: Crashes,
}

/// The watch on Steam while the game runs: a Steam that quit is started again, and the game after it (it reaches Steam,
/// and its achievements, only as it starts).
#[derive(Debug, Default)]
struct SteamWatch {
    /// when Steam was last looked at
    checked: Option<Instant>,
    /// whether the running game reached Steam as it started (None: no game seen yet)
    with_game: Option<bool>,
    /// when the bot last started Steam itself (its log is read from then on)
    started: Option<std::time::SystemTime>,
    /// whether the game is to be started again at the next quiet moment, for Steam
    restart: bool,
}

/// How the steps of a stretch of play went: the log's minute-by-minute answer to "is the bot keeping up with the game?".
#[derive(Debug, Default)]
struct Cadence {
    /// when the stretch began (None before the first step)
    since: Option<Instant>,
    /// the length of each step, in milliseconds
    steps: Vec<u64>,
    /// the questions asked of the game in all
    questions: u64,
    /// the requests the story's thread answered (calls, queries, batches), and the time they took in all
    story_requests: (u64, Duration),
}

impl Cadence {
    /// Notes a step that took `took` and asked `questions`; the sum-up when the stretch is over (the next begins).
    fn note(&mut self, took: Duration, questions: u32, story: (u32, Duration)) -> Option<String> {
        let since = *self.since.get_or_insert_with(Instant::now);
        self.steps.push(took.as_millis() as u64);
        self.questions += u64::from(questions);
        self.story_requests = (self.story_requests.0 + u64::from(story.0), self.story_requests.1 + story.1);
        if since.elapsed() < CADENCE_EVERY {
            return None;
        }
        let wall = since.elapsed().as_millis().max(1) as u64;
        let mut sorted = std::mem::take(&mut self.steps);
        sorted.sort_unstable();
        let (n, busy) = (sorted.len().max(1) as u64, sorted.iter().sum::<u64>());
        let nth = |per_cent: usize| sorted.get((sorted.len() * per_cent / 100).min(sorted.len().saturating_sub(1))).copied().unwrap_or(0);
        let line = format!(
            "{} steps in {} s: mean {} ms, median {} ms, 95th {} ms, longest {} ms; {} questions ({:.1} a step), {} requests to the story ({:.1} ms each); {}% of the time in steps, the rest in the pause",
            sorted.len(),
            wall / 1000,
            busy / n,
            nth(50),
            nth(95),
            sorted.last().copied().unwrap_or(0),
            self.questions,
            self.questions as f64 / n as f64,
            self.story_requests.0,
            self.story_requests.1.as_secs_f64() * 1000.0 / self.story_requests.0.max(1) as f64,
            busy * 100 / wall
        );
        *self = Cadence::default();
        Some(line)
    }
}

/// The file holding the graphics ladder's step.
fn ladder_file(state_dir: &std::path::Path) -> PathBuf {
    state_dir.join("graphics_step")
}

/// The file whose presence asks for a new playthrough (`bg3bot run --detach --new-game` leaves it for the service's
/// bot): kept until that playthrough has started, however often the bot is started again before.
fn new_game_file(state_dir: &std::path::Path) -> PathBuf {
    state_dir.join("new_game")
}

/// What was asked for the next playthrough.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Wish {
    /// its main character
    #[serde(flatten)]
    pub(crate) character: Character,
    /// how hard it is to be
    #[serde(default)]
    pub(crate) difficulty: Difficulty,
    /// whether it is to be played with the cheat (see `play::cheat`)
    #[serde(default)]
    pub(crate) cheat: bool,
    /// whether it is to be played for its quests (see `story::walkthrough::questing`)
    #[serde(default)]
    pub(crate) quests: bool,
    /// whether every part of every land is to be walked over in it
    #[serde(default)]
    pub(crate) everywhere: bool,
}

/// Asks the bot that runs next in `state_dir` for a new playthrough.
pub(crate) fn ask_new_game(state_dir: &std::path::Path, wish: &Wish) -> std::io::Result<()> {
    std::fs::create_dir_all(state_dir)?;
    forget_finished(state_dir);
    // (Kept until another new game is asked for: it is read on the creation screens alone.)
    std::fs::write(character_file(state_dir), serde_json::to_string(wish).map_err(std::io::Error::other)?)?;
    std::fs::write(new_game_file(state_dir), "a new playthrough was asked for: the bot removes this file once it has started\n")
}

/// The file that keeps the character asked for the next playthrough in `state_dir`.
fn character_file(state_dir: &std::path::Path) -> PathBuf {
    state_dir.join("character.json")
}

/// The playthrough asked for in `state_dir` (the default where none was).
fn wished(state_dir: &std::path::Path) -> Wish {
    std::fs::read_to_string(character_file(state_dir)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Takes back a wish for a new playthrough in `state_dir`.
pub fn forget_new_game(state_dir: &std::path::Path) {
    let _ = std::fs::remove_file(new_game_file(state_dir));
}

/// The file that tells the playthrough of `state_dir` is over: left once the credits have rolled, so that a bot started again (the service
/// starts one at every login) does not play the last save over.
fn finished_file(state_dir: &std::path::Path) -> PathBuf {
    state_dir.join("finished")
}

/// Writes down that the playthrough of `state_dir` is over.
fn note_finished(state_dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::write(finished_file(state_dir), "the credits rolled: the bot plays on only when a new game, a campaign or a save is asked for\n")
}

/// Takes back that the playthrough of `state_dir` is over: another is to be played, or a save of it.
pub(crate) fn forget_finished(state_dir: &std::path::Path) {
    let _ = std::fs::remove_file(finished_file(state_dir));
}

/// Whether the playthrough of `state_dir` is over.
pub(crate) fn finished(state_dir: &std::path::Path) -> bool {
    finished_file(state_dir).exists()
}

/// Whether a new playthrough was asked for in `state_dir` and has not started yet.
pub fn new_game_asked(state_dir: &std::path::Path) -> bool {
    new_game_file(state_dir).exists()
}

/// The file by which `bg3bot load` asks the bot to load a save: how many before the newest.
fn load_file(state_dir: &std::path::Path) -> PathBuf {
    state_dir.join("load")
}

/// Which save a load asked for from the command line picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    /// the one so many before the newest
    Back(i64),
    /// the one of this kind (a quicksave or not) and number
    Numbered(bool, u64),
}

/// Asks the bot of `state_dir` to load a save (the running one at once, else the next).
pub(crate) fn ask_load(state_dir: &std::path::Path, asked: Asked) -> std::io::Result<()> {
    std::fs::create_dir_all(state_dir)?;
    forget_finished(state_dir);
    let line = match asked {
        Asked::Back(back) => format!("{back}\n"),
        Asked::Numbered(quick, number) => format!("{} {number}\n", if quick { "quicksave" } else { "autosave" }),
    };
    std::fs::write(load_file(state_dir), line)
}

/// What a load request's line asks for.
fn asked(line: &str) -> Option<Asked> {
    match line.split_whitespace().collect::<Vec<_>>()[..] {
        [back] => back.parse().ok().map(Asked::Back),
        [kind @ ("quicksave" | "autosave"), number] => number.parse().ok().map(|number| Asked::Numbered(kind == "quicksave", number)),
        _ => None,
    }
}

/// The load asked for in `state_dir`, taken (once).
fn take_load(state_dir: &std::path::Path) -> Option<Asked> {
    let line = std::fs::read_to_string(load_file(state_dir)).ok()?;
    let _ = std::fs::remove_file(load_file(state_dir));
    asked(&line)
}

/// The file by which `bg3bot branch` asks the bot to go through a side branch, by its name.
fn branch_file(state_dir: &std::path::Path) -> PathBuf {
    state_dir.join("branch")
}

/// Asks the bot of `state_dir` to go through the side branch `name` for its achievement (the running one at once, else the next).
pub(crate) fn ask_branch(state_dir: &std::path::Path, name: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(state_dir)?;
    std::fs::write(branch_file(state_dir), format!("{name}\n"))
}

/// Whether a side branch is asked for in `state_dir`, or under way: it is played though the run's credits have rolled.
pub(crate) fn branch_waits(state_dir: &std::path::Path) -> bool {
    branch_file(state_dir).exists() || Memory::load(&Memory::path(state_dir)).branch.is_some()
}

/// The side branch asked for in `state_dir`, taken (once).
fn take_branch(state_dir: &std::path::Path) -> Option<String> {
    let name = std::fs::read_to_string(branch_file(state_dir)).ok()?;
    let _ = std::fs::remove_file(branch_file(state_dir));
    Some(name.trim().to_string()).filter(|name| !name.is_empty())
}

/// The graphics ladder's step kept in the state folder (0 when none).
pub fn ladder_step(state_dir: &std::path::Path) -> i64 {
    std::fs::read_to_string(ladder_file(state_dir)).ok().and_then(|s| s.trim().parse::<i64>().ok()).unwrap_or(0).clamp(-settings::BOOSTS, settings::STEPS)
}

/// The file holding the best step of the graphics ladder the GPU was seen to carry (the one below a step on which
/// the frame rate fell under the least accepted): the ladder is not climbed past it again.
fn ceiling_file(state_dir: &std::path::Path) -> PathBuf {
    state_dir.join("graphics_ceiling_1x")
}

/// The best step of the graphics ladder the frame rate allows, as far as it is known.
fn ladder_ceiling(state_dir: &std::path::Path) -> i64 {
    std::fs::read_to_string(ceiling_file(state_dir)).ok().and_then(|s| s.trim().parse::<i64>().ok()).unwrap_or(-settings::BOOSTS).clamp(-settings::BOOSTS, settings::STEPS)
}

/// The speed to play at: `wanted`, as far as `fps` frames a second keep each frame's game time within `frame_time`
/// ([`FRAME_TIME`] unless another was asked for), in steps of [`SPEED_STEP`], never under normal speed. (Unknown frame
/// rate, not measured yet: twice normal speed, as far as `wanted`.)
fn speed_for(wanted: f64, fps: Option<f64>, frame_time: f64) -> f64 {
    let Some(fps) = fps else { return wanted.min(UNMEASURED) };
    let most = (fps * frame_time / SPEED_STEP).floor() * SPEED_STEP;
    wanted.min(most).max(1.0_f64.min(wanted))
}

/// The most frames to draw in a real second at `speed`: fewer where nothing is sped up, all of them while the frame rate is measured (`probing`).
fn most_frames(speed: f64, probing: bool) -> u32 {
    if speed > 1.0 || probing {
        MOST_FRAMES
    } else {
        CALM_FRAMES
    }
}

/// The speed to go to from `now` (None: not set yet) when `allowed` is what the frame rate allows: down at once, up
/// only by two steps or more (the frame rate swings with the speed itself, and the speed would swing with it).
fn steadied(now: Option<f64>, allowed: f64) -> f64 {
    match now {
        Some(now) if allowed > now && allowed - now < 2.0 * SPEED_STEP => now,
        _ => allowed,
    }
}

/// The step of the graphics ladder to go to from `step` after `fps` frames a second on average, if another: a step
/// down under the least accepted, a step up over [`HIGH_FPS`] (never past `ceiling`, the best step known to hold).
pub fn regraded(step: i64, fps: f64, ceiling: i64) -> Option<i64> {
    let to = if fps < MIN_FPS {
        step + 1
    } else if fps > HIGH_FPS {
        (step - 1).max(ceiling)
    } else {
        step
    };
    Some(to.clamp(-settings::BOOSTS, settings::STEPS)).filter(|to| *to != step)
}

impl Supervisor {
    /// A supervisor with these options.
    pub fn new(opts: Options) -> Self {
        let bridge = Bridge::new(opts.launcher.port);
        let mut player = Player::new(bridge, Some(opts.launcher.state_dir.clone()));
        player.new_game = opts.new_game;
        let wish = wished(&opts.launcher.state_dir);
        (player.character, player.cheat.wished, player.questing.wished, player.questing.everywhere.1) = (wish.character, wish.cheat, wish.quests, wish.everywhere);
        player.speed = opts.launcher.speed;
        // The game's own files give the maps the walking goes by.
        player.travel.chart.maps.game_dir = Some(opts.launcher.game_dir.clone());
        Supervisor {
            player,
            opts,
            gate: Gate::default(),
            muter: Muter::new(),
            frames: None,
            meter: Meter::new(Instant::now()),
            speed_now: None,
            calm_since: None,
            speed_window: None,
            fps_now: None,
            reads: Reads::default(),
            regrade: false,
            answered: None,
            vanished: None,
            cadence: Cadence::default(),
            idle: Default::default(),
            steam: SteamWatch::default(),
            crashes: Crashes::default(),
        }
    }

    /// Leaves one campaign for each main character at each difficulty in the game's list, and has the bot go on with the one asked for,
    /// else with the one played last (see `crate::campaigns`).
    pub fn settle_campaigns(self) -> Self {
        let dir = &self.opts.launcher.state_dir;
        let now = crate::campaigns::settle(dir, self.opts.new_game, wished(dir).difficulty);
        // (What is remembered may be another campaign's now, laid by until a moment ago: the player begins with that.)
        let mut settled = Supervisor::new(self.opts);
        settled.player.play_campaign(now);
        settled
    }

    /// Keeps the game at its speed (all its clocks: the wall clock paces it): the speed asked for while it is played,
    /// as far as the frame rate allows ([`speed_for`]; in full while the others take their turns in a fight, or the screen is black), normal
    /// speed while a cutscene or a conversation plays (told a moment after one ends: a conversation's shots come and
    /// go), while the story is at something that needs it (a walk past watchers) and while the frame rate at 1x is
    /// measured.
    fn set_speed(&mut self) {
        let calm = match self.player.cutscene {
            true => {
                self.calm_since = None;
                false
            }
            false => self.calm_since.get_or_insert_with(Instant::now).elapsed() >= AFTER_CUTSCENE,
        };
        // (While the others take their turns in a fight none of the party walks, and the game's client has none of
        // them to snap back: the speed asked for, whatever the frame rate.)
        // (Nor while the party's own blows and spells play out, where nobody of it walks.)
        let theirs = self.player.black || self.player.state.in_combat() && (self.player.combat.enemies_move || !self.player.combat.walking());
        let played = if theirs { self.opts.launcher.speed } else { steadied(self.speed_now, speed_for(self.opts.launcher.speed, self.fps_now, self.opts.launcher.frame_time)) };
        let slow = self.player.cutscene || self.player.careful || self.meter.probing();
        // (A level-up screen is the interface's alone, its show included: nobody walks, so the frame rate limits nothing.)
        let speed = if slow || !calm && self.speed_now == Some(1.0) {
            1.0
        } else if self.player.story.levels.up() {
            LEVEL_UP_SPEED.max(self.opts.launcher.speed)
        } else {
            played
        };
        if self.speed_now == Some(speed) {
            return;
        }
        match self
            .player
            .bridge
            .configure(&serde_json::json!({ "clocks": FAST_CLOCKS, "speed": speed, "frames": most_frames(speed, self.meter.probing()), "linger_us": LINGER.0, "linger_most_us": LINGER.1 }))
        {
            Ok(()) => {
                match self.speed_now {
                    None => log_info!(LOG, "the game runs at up to {}x as its frame rate allows (cutscenes and conversations at 1x)", self.opts.launcher.speed),
                    Some(_) => log_debug!(LOG, "the game runs at {speed}x"),
                }
                self.speed_now = Some(speed);
                if (self.player.speed - speed).abs() > f64::EPSILON {
                    self.player.speed_changed = Some(Instant::now());
                }
                self.player.speed = speed;
            }
            Err(e) => log_warning!(LOG, "could not set the game's speed: {e}"),
        }
    }

    /// Takes in a crash of the game: what the party was at is told, and put off where the game crashed at it before within the hour.
    fn crashed(&mut self) {
        let Some(at) = self.player.story.at_work() else { return };
        let times = self.crashes.note(at, Instant::now());
        log_warning!(LOG, "the party was at \"{at}\" when the game crashed (crash {times} at it within the hour)");
        if times >= TOO_MANY && self.player.story.put_off_crashing(at) {
            log_warning!(LOG, "\"{at}\" is put off: the game is not crashed at it a third time");
        }
    }

    /// Stops the game for a reason of the bot's own.
    fn stop_game(&mut self, limit: Duration) {
        launch::stop_game(limit);
        self.answered = None;
    }

    /// Tells how a game that vanished ended, now that the next one runs: a crash where the system wrote a report of one, else closed by
    /// somebody (it was force-quit from Activity Monitor, and started again without a word, 2026-12-22: "game closed fix it").
    fn tell_the_end(&mut self) {
        let Some(at) = self.vanished.take() else { return };
        if crashes::reported(&home().join(crashes::REPORTS), at - REPORT_AHEAD) {
            log_warning!(LOG, "the game had crashed (the system has a report of it): it was started again");
            self.crashed();
        } else {
            log_warning!(LOG, "the game had been closed from outside the bot (quit or force-quit; no crash report): it was started again. `bg3bot stop` keeps it closed");
        }
    }

    /// Starts the game unless one runs, then waits for the bridge.
    fn ensure_game(&mut self) -> Result<bool, Interrupted> {
        if let Ok(ping) = self.player.bridge.ping() {
            self.answered = Some(ping.pid);
            // (A game found running when the bot starts is taken to have reached Steam if Steam is logged on now.)
            self.steam.with_game.get_or_insert_with(|| steam::logged_on(None));
            self.set_speed();
            return Ok(true);
        }
        self.speed_now = None;
        // (The process whose bridge answered last is gone: the game died, whatever of it is left behind. A GPU
        // reset kills it so, with its launcher still standing.)
        let gone = |pid: Option<i64>| pid.is_some_and(|pid| !launch::alive(pid as i32));
        let answered = self.answered.take();
        let nothing_left = launch::game_pids().is_empty();
        if gone(answered) && !nothing_left {
            log_warning!(LOG, "the game's process is gone (it crashed): stopping what is left of it and starting it again");
            self.crashed();
            launch::stop_game(Duration::from_secs(20));
        }
        if launch::close_crash_reporter() {
            log_warning!(LOG, "the game crashed: closing its crash reporter and starting it again");
            self.crashed();
            launch::stop_game(Duration::from_secs(20));
        } else if gone(answered) && nothing_left {
            self.vanished = Some(SystemTime::now());
        }
        if self.opts.no_launch {
            sleep(Duration::from_secs(5))?;
            return Ok(false);
        }
        // (A game that runs already has its bridge answering within moments: one that does not is a game that
        // died and left a process behind, and is not waited for as a starting one is.)
        let limit = if launch::game_pids().is_empty() { START_TIMEOUT } else { GONE_TIMEOUT };
        if launch::game_pids().is_empty() {
            let step = ladder_step(&self.opts.launcher.state_dir);
            match settings::apply(&settings::path(), step) {
                Ok(true) => log_info!(LOG, "graphics settings set (ladder step {step})"),
                Ok(false) => {}
                Err(e) => log_warning!(LOG, "could not write the graphics settings: {e}"),
            }
            if let Err(e) = self.opts.launcher.start() {
                log_error!(LOG, "{e}");
                sleep(Duration::from_secs(30))?;
                return Ok(false);
            }
            self.steam = SteamWatch { with_game: Some(steam::logged_on(None)), ..SteamWatch::default() };
            self.frames = None;
            self.meter.forget(Instant::now());
        }
        let started = Instant::now();
        while started.elapsed() < limit {
            sleep(Duration::from_secs(2))?;
            if let Ok(ping) = self.player.bridge.ping() {
                log_info!(LOG, "the bridge answers");
                self.answered = Some(ping.pid);
                self.tell_the_end();
                self.player.bridge.story_heard();
                return Ok(true);
            }
            if launch::game_pids().is_empty() {
                log_warning!(LOG, "the game exited while starting");
                return Ok(false);
            }
            if gone(answered) {
                // (It hung for a moment, then died: not waited for any longer.)
                log_warning!(LOG, "the game's process is gone (it crashed): stopping what is left of it and starting it again");
                launch::stop_game(Duration::from_secs(20));
                return Ok(false);
            }
        }
        log_warning!(LOG, "the game did not answer within {}s: restarting it", limit.as_secs());
        launch::stop_game(Duration::from_secs(20));
        Ok(false)
    }

    /// Starts the game again at a quiet moment (out of fights, talks and scenes, with the game saved a moment before)
    /// for what asked for it: a new step of the graphics ladder (the game reads its settings as it starts), or Steam
    /// back (the game reaches it only as it starts). Whether the game was stopped.
    fn restart_quietly(&mut self) -> Result<bool, Interrupted> {
        let state = &self.player.state;
        if state.level.is_none() || state.in_combat() || state.in_dialog() || self.player.cutscene {
            return Ok(false);
        }
        let before = self.player.saved_at;
        if self.player.save().is_err() || self.player.saved_at == before {
            // (No save now: in the middle of something that is not to be kept halfway.)
            return Ok(false);
        }
        match self.steam.restart {
            true => log_info!(LOG, "the game is saved: starting it again, now that Steam is logged on, for its achievements"),
            false => log_info!(LOG, "the game is saved: starting it again with graphics step {}", ladder_step(&self.opts.launcher.state_dir)),
        }
        sleep(SAVE_TIME)?;
        self.player.save_written();
        self.stop_game(Duration::from_secs(20));
        self.regrade = false;
        self.steam.restart = false;
        self.frames = None;
        self.meter.forget(Instant::now());
        Ok(true)
    }

    /// Begins the next side branch, the run's credits having rolled: an achievement it missed is had from an older save. Whether one is begun.
    fn another_branch(&mut self) -> bool {
        while let Some(name) = branches::next(&mut self.player) {
            if branches::begin(&mut self.player, name, true) {
                return true;
            }
        }
        false
    }

    /// Looks at Steam now and then while the game runs: a Steam that quit is started again (in the background); once
    /// it is logged on, a game that did not reach it as it started is started again at the next quiet moment.
    fn watch_steam(&mut self) {
        if self.opts.no_launch || self.steam.checked.is_some_and(|at| at.elapsed() < STEAM_EVERY) {
            return;
        }
        self.steam.checked = Some(Instant::now());
        if !steam::running() {
            if self.steam.with_game != Some(false) || self.steam.started.is_none() {
                log_warning!(LOG, "Steam does not run beside the game: starting it again (the game is started again once Steam is logged on, as no achievement reaches Steam meanwhile)");
            }
            self.steam.with_game = Some(false);
            match steam::start() {
                Ok(at) => self.steam.started = Some(at),
                Err(e) => log_warning!(LOG, "could not start Steam: {e}"),
            }
            return;
        }
        if self.steam.with_game == Some(false) && !self.steam.restart && steam::logged_on(self.steam.started) {
            log_info!(LOG, "Steam is logged on: the game is started again at the next quiet moment, so that its achievements reach Steam");
            self.steam.restart = true;
        }
    }

    /// Saves (quicksave) and stops the game to let the battery charge.
    fn pause_for_battery(&mut self) -> Result<(), Interrupted> {
        if !launch::game_pids().is_empty() {
            log_info!(LOG, "battery below {}%: saving and stopping the game until it is back at {}%", power::LOW, power::HIGH);
            if self.player.state.level.is_some() && !self.player.state.in_combat() {
                let _ = self.player.bridge.input(&json!([{ "key": "f5" }]));
                sleep(Duration::from_secs(8))?;
            }
            self.stop_game(Duration::from_secs(30));
        }
        sleep(Duration::from_secs(60))
    }

    /// Judges the graphics by `fps`, the average frame rate at 1x: a step down the ladder under [`MIN_FPS`], a step
    /// up over [`HIGH_FPS`], taken at the next quiet moment.
    fn judge(&mut self, fps: f64) {
        let dir = &self.opts.launcher.state_dir;
        let step = ladder_step(dir);
        log_info!(LOG, "average {fps:.1} frames a second at 1x speed (graphics step {step})");
        if fps < MIN_FPS {
            // (This step is more than the GPU carries: the ladder is not climbed back onto it.)
            let _ = std::fs::write(ceiling_file(dir), (step + 1).min(settings::STEPS).to_string());
        }
        if let Some(to) = regraded(step, fps, ladder_ceiling(dir)).filter(|_| !self.opts.no_launch) {
            log_warning!(LOG, "graphics step {step} to {to} ({}), at the next quiet moment", if to > step { "lower" } else { "higher" });
            let _ = std::fs::write(ladder_file(dir), to.to_string());
            self.regrade = true;
        }
    }

    /// Checks that frames are drawn and how fast; restarts a hung game.
    fn watch_frames(&mut self) -> Result<(), BridgeError> {
        let sdl = self.player.bridge.sdl()?;
        self.muter.follow(sdl.focused);
        match self.frames {
            Some((n, at)) if n == sdl.frame => {
                if at.elapsed() > HANG && !self.opts.no_launch {
                    log_warning!(LOG, "no frame drawn for {}s: restarting the game", HANG.as_secs());
                    self.stop_game(Duration::from_secs(20));
                    self.frames = None;
                }
            }
            _ => self.frames = Some((sdl.frame, Instant::now())),
        }
        // (Nor in a fight: every turn of it would be waited for the longer.)
        let playing = self.player.playing() && !self.player.state.in_combat();
        let was_probing = self.meter.probing();
        if let Some((fps, judged)) = self.meter.follow(sdl.frame, playing, Instant::now()) {
            log_debug!(LOG, "{fps:.1} frames a second at 1x");
            // (Not while a change waits for a restart: the game still draws with the graphics before it.)
            if let Some(average) = judged.filter(|_| !self.regrade) {
                self.judge(average);
            }
        }
        if was_probing != self.meter.probing() {
            self.set_speed();
        }
        if self.meter.probing() {
            // (The speed follows the frame rate of the game as it is played, not of the measurement's 1x.)
            self.speed_window = None;
            return Ok(());
        }
        match self.speed_window {
            // (Nor of the talks', drawn at fewer frames: the first steps after each would go the slower for it.)
            _ if self.player.cutscene && self.fps_now.is_some() => self.speed_window = None,
            Some((n0, t0)) if t0.elapsed() >= SPEED_WINDOW => {
                let fps = (sdl.frame - n0) as f64 / t0.elapsed().as_secs_f64();
                // (A frame count that fell is a game started again: measured afresh.)
                self.fps_now = Some(fps).filter(|f| *f > 0.0);
                self.speed_window = Some((sdl.frame, Instant::now()));
            }
            Some(_) => {}
            None => self.speed_window = Some((sdl.frame, Instant::now())),
        }
        Ok(())
    }

    /// Runs until stopped (Ctrl+C), the step limit, or the end of the playthrough.
    pub fn run(&mut self) -> Result<Step, Interrupted> {
        let mut steps = 0u64;
        loop {
            if stopped() {
                return Err(Interrupted);
            }
            if !self.opts.no_launch && !self.gate.may_play(power::battery()) {
                self.pause_for_battery()?;
                continue;
            }
            if !self.ensure_game()? {
                continue;
            }
            if let Err(e) = self.watch_frames() {
                log_debug!(LOG, "{e}");
            }
            // (Frames drawn, and the story's thread dead: nothing the bot asks is ever answered, and no frame count shows it.)
            if !self.opts.no_launch && self.player.bridge.story_silence() > STORY_HANG {
                log_warning!(LOG, "the game's story has answered nothing for {} s: restarting the game", STORY_HANG.as_secs());
                self.stop_game(Duration::from_secs(20));
                self.frames = None;
                self.player.bridge.story_heard();
                continue;
            }
            self.watch_steam();
            if (self.regrade || self.steam.restart) && self.restart_quietly()? {
                continue;
            }
            self.player.campaign.told(self.player.branches.under.is_some());
            match take_load(&self.opts.launcher.state_dir) {
                Some(Asked::Back(back)) => self.player.load_back(back),
                Some(Asked::Numbered(quick, number)) => {
                    // (Asked for by hand it may be another campaign's, where the one played has none of that number.)
                    if !crate::play::chores::put_back(&self.player.chores, quick, number) {
                        crate::campaigns::look_among(crate::campaigns::Whose::Anybodys);
                    }
                    self.player.load_numbered(quick, number);
                }
                None => {}
            }
            if let Some(name) = take_branch(&self.opts.launcher.state_dir) {
                branches::want(&mut self.player, &name);
            }
            if let Err(e) = branches::leave(&mut self.player, finished(&self.opts.launcher.state_dir)) {
                log_debug!(LOG, "the run is not saved for the side branch yet: {e}");
            }
            if branches::over(&mut self.player) && branches::end(&mut self.player) && !self.another_branch() {
                return Ok(Step::Finished);
            }
            let (began, _, _) = (Instant::now(), self.player.bridge.take_tally(), self.player.bridge.take_spent());
            let step = self.player.step();
            if std::mem::take(&mut self.player.restart_game) && !self.opts.no_launch {
                self.stop_game(Duration::from_secs(20));
                self.player.put_the_single_save_back();
                self.frames = None;
            }
            let took = began.elapsed();
            let tally = self.player.bridge.take_tally();
            let questions = tally.iter().map(|(_, n)| n).sum::<u32>();
            let spent = self.player.bridge.take_spent();
            // (The story's thread answers the calls and queries, one request or a batch of them at a time.)
            let story = spent.iter().filter(|(what, ..)| what.starts_with("POST /osi")).fold((0, Duration::ZERO), |(n, time), (_, more, took)| (n + more, time + *took));
            let slow = self.player.bridge.take_slow();
            if took >= SLOW_STEP {
                let asked: Vec<String> = tally.iter().take(24).map(|(what, n)| format!("{what} x{n}")).collect();
                let spent: Vec<String> = spent.iter().map(|(what, n, time)| format!("{what} x{n} {} ms", time.as_millis())).collect();
                let slow: Vec<String> = slow.iter().map(|(what, time)| format!("{what} {} ms", time.as_millis())).collect();
                let told = format!("a step of {} ms: {} questions ({}); in the requests: {}; the slow batches: {}", took.as_millis(), questions, asked.join(", "), spent.join(", "), slow.join(", "));
                if took >= STANDING_STEP {
                    log_info!(LOG, "{told}");
                } else {
                    log_debug!(LOG, "{told}");
                }
            }
            if let Some(sum_up) = self.cadence.note(took, questions, story) {
                log_info!(LOG, "cadence: {sum_up}");
            }
            self.idle.follow(&self.player, began, &step);
            if let Some(bytes) = self.answered.and_then(|pid| super::os::process::bytes_read(pid as i32)) {
                self.reads.note(bytes, Instant::now());
            }
            self.player.arrival.loading = self.reads.busy(Instant::now());
            self.set_speed();
            if self.opts.new_game && !self.player.new_game {
                // The new playthrough has started: a bot started again goes on with it instead of starting another.
                self.opts.new_game = false;
                forget_new_game(&self.opts.launcher.state_dir);
            }
            match step {
                Ok(Step::Finished) => {
                    // (A side branch's credits are not the run's: it is gone on with from where it was left.)
                    if self.player.branches.under.is_some() {
                        branches::rolled(&mut self.player);
                        sleep(self.opts.pace)?;
                        continue;
                    }
                    log_info!(LOG, "the credits rolled: the playthrough is complete");
                    if let Err(e) = note_finished(&self.opts.launcher.state_dir) {
                        log_info!(LOG, "that could not be written down: a bot started again plays on from the last save ({e})");
                    }
                    if self.another_branch() {
                        continue;
                    }
                    return Ok(Step::Finished);
                }
                Ok(step) => log_debug!(LOG, "{step:?}"),
                Err(e) if e.busy() => log_debug!(LOG, "{e}"),
                Err(e) => log_debug!(LOG, "{e}"),
            }
            steps += 1;
            if self.opts.max_steps.is_some_and(|m| steps >= m) {
                return Ok(Step::Waited("step limit reached".into()));
            }
            let theirs = self.player.state.in_combat() && self.player.combat.enemies_move;
            sleep(if theirs || self.player.black { self.opts.pace } else { STEP_PACE })?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finished_playthrough_is_left_alone_until_something_is_asked_for() {
        let dir = tempfile::tempdir().expect("a folder");
        assert!(!finished(dir.path()));
        note_finished(dir.path()).expect("written down");
        assert!(finished(dir.path()));
        ask_load(dir.path(), Asked::Back(0)).expect("asked");
        assert!(!finished(dir.path()), "a save of it is asked for");
        note_finished(dir.path()).expect("written down");
        ask_new_game(dir.path(), &Wish::default()).expect("asked");
        assert!(!finished(dir.path()), "a new game is asked for");
        assert!(!branch_waits(dir.path()), "no side branch");
        ask_branch(dir.path(), "shovel").expect("asked");
        assert!(branch_waits(dir.path()));
        assert_eq!((take_branch(dir.path()).as_deref(), take_branch(dir.path())), (Some("shovel"), None), "taken once");
    }

    #[test]
    fn the_speed_follows_the_frame_rate() {
        assert_eq!(speed_for(4.0, Some(56.0), FRAME_TIME), 3.0, "three times at 56 frames a second");
        assert_eq!(speed_for(4.0, Some(90.0), FRAME_TIME), 4.0, "never past the speed asked for");
        assert_eq!(speed_for(4.0, Some(34.0), FRAME_TIME), 1.75);
        assert_eq!(speed_for(4.0, Some(5.0), FRAME_TIME), 1.0, "never under normal speed");
        assert_eq!(speed_for(2.0, Some(f64::from(MOST_FRAMES) - 1.0), FRAME_TIME), 2.0, "the most frames carry twice normal speed");
        assert_eq!((most_frames(2.0, false), most_frames(1.0, false), most_frames(1.0, true)), (MOST_FRAMES, CALM_FRAMES, MOST_FRAMES));
        assert_eq!(speed_for(4.0, None, FRAME_TIME), 2.0, "twice normal speed until the frame rate is known");
        assert_eq!(speed_for(0.5, Some(60.0), FRAME_TIME), 0.5, "slower than normal where asked for");
        assert_eq!(speed_for(10.0, Some(40.0), 0.25), 10.0, "ten times at forty frames a second, where a quarter of a second a frame is let pass");
        assert_eq!((steadied(Some(3.5), 3.75), steadied(Some(3.5), 4.0)), (3.5, 4.0), "up only with room to spare");
        assert_eq!((steadied(Some(3.5), 3.25), steadied(Some(1.0), 3.0), steadied(None, 2.0)), (3.25, 3.0, 2.0), "down at once");
    }

    #[test]
    fn the_cadence_sums_up_a_minute_of_steps() {
        let mut cadence = Cadence::default();
        assert_eq!(cadence.note(Duration::from_millis(100), 4, (2, Duration::from_millis(30))), None, "a minute has not gone by");
        // (The minute is over: the stretch began a minute and a second ago.)
        cadence.since = Some(Instant::now() - CADENCE_EVERY - Duration::from_secs(1));
        let line = cadence.note(Duration::from_millis(300), 6, (2, Duration::from_millis(10))).expect("the minute is over");
        assert!(line.starts_with("2 steps in 61 s: mean 200 ms, median 300 ms"), "{line}");
        assert!(line.contains("10 questions (5.0 a step), 4 requests to the story (10.0 ms each)"), "{line}");
        assert!(cadence.steps.is_empty() && cadence.since.is_none(), "the next stretch begins afresh");
    }

    #[test]
    fn the_graphics_follow_the_frame_rate_both_ways() {
        assert_eq!(regraded(3, 80.0, -settings::BOOSTS), Some(2), "over sixty: a step up");
        assert_eq!(regraded(0, 61.0, -settings::BOOSTS), Some(-1), "past the baseline too");
        assert_eq!(regraded(2, 25.0, -settings::BOOSTS), Some(3), "under thirty: a step down");
        assert_eq!(regraded(2, 45.0, -settings::BOOSTS), None, "between the two: as it is");
        assert_eq!(regraded(1, 90.0, 1), None, "never back onto a step the frame rate fell under thirty on");
        assert_eq!((regraded(-settings::BOOSTS, 200.0, -settings::BOOSTS), regraded(settings::STEPS, 5.0, 0)), (None, None), "the ladder ends");
    }
}
