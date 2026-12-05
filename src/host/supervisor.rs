//! Keeps the game and the bot going: starts the game (or attaches to the one running), plays step by step, and deals
//! with what goes wrong around it.
//!
//! - **Battery**: below 40% the game is saved (F5, quicksave) and stopped; play resumes at 90% (see [`super::power`]).
//! - **Crash**: the game's crash reporter is closed and the game started again; it goes on from the latest save.
//! - **Hang**: a game that draws no frame for [`HANG`] is stopped and started again.
//! - **Sound**: muted while the game is not on screen, full volume when it is (see [`super::audio`]).
//! - **Frame rate**: measured while playing; under 30 frames a second on average over [`FPS_WINDOW`], the next start
//!   uses the next step down of the graphics ladder (see [`super::settings`]).
//!
//! Only one game ever runs: the bot starts one only when no `bg3` process exists, and a stop waits until none is left.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::json;

use super::audio::Muter;
use super::launch::{self, Launcher};
use super::power::{self, Gate};
use super::settings;
use crate::base::{sleep, stopped, Interrupted};
use crate::bridge::{Bridge, BridgeError};
use crate::logging::Logger;
use crate::play::{Player, Step};
use crate::{log_debug, log_error, log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.supervisor");

/// A game drawing no frame for this long is restarted.
pub const HANG: Duration = Duration::from_secs(180);
/// How long a start may take before the bridge answers.
pub const START_TIMEOUT: Duration = Duration::from_secs(240);
/// How close together two crashes are for the graphics to be lowered a step.
const CRASHES_CLOSE: Duration = Duration::from_secs(45 * 60);
/// How long a game that runs already, but whose bridge does not answer, is waited for before it is restarted.
const GONE_TIMEOUT: Duration = Duration::from_secs(30);
/// The span over which the frame rate is averaged.
pub const FPS_WINDOW: Duration = Duration::from_secs(120);
/// The least average frame rate accepted.
pub const MIN_FPS: f64 = 30.0;
/// How long after a cutscene's end the game goes back to its speed.
const AFTER_CUTSCENE: Duration = Duration::from_millis(800);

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
    /// the frame count and time at the start of the current frame-rate window
    fps_window: Option<(i64, Instant)>,
    /// the speed the running game was last told (None: not told yet)
    speed_now: Option<f64>,
    /// since when no cutscene plays (the game goes back to its speed a moment after one ends)
    calm_since: Option<Instant>,
    /// when the game last crashed
    crashed: Option<Instant>,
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

/// Asks the bot that runs next in `state_dir` for a new playthrough.
pub fn ask_new_game(state_dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(state_dir)?;
    std::fs::write(new_game_file(state_dir), "a new playthrough was asked for: the bot removes this file once it has started\n")
}

/// Takes back a wish for a new playthrough in `state_dir`.
pub fn forget_new_game(state_dir: &std::path::Path) {
    let _ = std::fs::remove_file(new_game_file(state_dir));
}

/// Whether a new playthrough was asked for in `state_dir` and has not started yet.
pub fn new_game_asked(state_dir: &std::path::Path) -> bool {
    new_game_file(state_dir).exists()
}

/// The graphics ladder's step kept in the state folder (0 when none).
pub fn ladder_step(state_dir: &std::path::Path) -> usize {
    std::fs::read_to_string(ladder_file(state_dir)).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0).min(settings::STEPS)
}

impl Supervisor {
    /// A supervisor with these options.
    pub fn new(opts: Options) -> Self {
        let bridge = Bridge::new(opts.launcher.port);
        let mut player = Player::new(bridge, Some(opts.launcher.state_dir.clone()));
        player.new_game = opts.new_game;
        player.speed = opts.launcher.speed;
        // The game's own files give the maps the walking goes by.
        player.travel.chart.maps.game_dir = Some(opts.launcher.game_dir.clone());
        Supervisor { player, opts, gate: Gate::default(), muter: Muter::new(), frames: None, fps_window: None, speed_now: None, calm_since: None, crashed: None }
    }

    /// Keeps the game at its speed (all its clocks: the wall clock paces it): the speed asked for while it is played,
    /// normal speed while a cutscene or a conversation plays (told a moment after one ends: a conversation's shots
    /// come and go) and while the story is at something that needs it (a walk past watchers).
    fn set_speed(&mut self) {
        let calm = match self.player.cutscene {
            true => {
                self.calm_since = None;
                false
            }
            false => self.calm_since.get_or_insert_with(Instant::now).elapsed() >= AFTER_CUTSCENE,
        };
        let speed = if self.player.cutscene || self.player.careful || !calm && self.speed_now == Some(1.0) { 1.0 } else { self.opts.launcher.speed };
        if self.speed_now == Some(speed) {
            return;
        }
        match self.player.bridge.configure(&serde_json::json!({ "clocks": [0, 1, 4, 5, 6, 7], "speed": speed })) {
            Ok(()) => {
                match self.speed_now {
                    None => log_info!(LOG, "the game runs at {speed}x (cutscenes and conversations at 1x)"),
                    Some(_) => log_debug!(LOG, "the game runs at {speed}x"),
                }
                self.speed_now = Some(speed);
                self.player.speed = speed;
            }
            Err(e) => log_warning!(LOG, "could not set the game's speed: {e}"),
        }
    }

    /// Starts the game unless one runs, then waits for the bridge.
    fn ensure_game(&mut self) -> Result<bool, Interrupted> {
        if self.player.bridge.ping().is_ok() {
            self.set_speed();
            return Ok(true);
        }
        self.speed_now = None;
        if launch::close_crash_reporter() {
            log_warning!(LOG, "the game crashed: closing its crash reporter and starting it again");
            launch::stop_game(Duration::from_secs(20));
            // Crashes close together are the graphics driver giving up under the scene (the kernel's log has the
            // GPU reset): the next start asks less of it, a step down the graphics ladder.
            let dir = &self.opts.launcher.state_dir;
            let step = ladder_step(dir);
            if self.crashed.replace(Instant::now()).is_some_and(|t| t.elapsed() < CRASHES_CLOSE) && step < settings::STEPS {
                log_warning!(LOG, "crashed again within {} minutes: graphics a step down the ladder (step {})", CRASHES_CLOSE.as_secs() / 60, step + 1);
                let _ = std::fs::write(ladder_file(dir), (step + 1).to_string());
            }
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
            self.frames = None;
            self.fps_window = None;
        }
        let started = Instant::now();
        while started.elapsed() < limit {
            sleep(Duration::from_secs(2))?;
            if self.player.bridge.ping().is_ok() {
                log_info!(LOG, "the bridge answers");
                return Ok(true);
            }
            if launch::game_pids().is_empty() {
                log_warning!(LOG, "the game exited while starting");
                return Ok(false);
            }
        }
        log_warning!(LOG, "the game did not answer within {}s: restarting it", limit.as_secs());
        launch::stop_game(Duration::from_secs(20));
        Ok(false)
    }

    /// Saves (quicksave) and stops the game to let the battery charge.
    fn pause_for_battery(&mut self) -> Result<(), Interrupted> {
        if !launch::game_pids().is_empty() {
            log_info!(LOG, "battery below {}%: saving and stopping the game until it is back at {}%", power::LOW, power::HIGH);
            if self.player.state.level.is_some() && !self.player.state.in_combat() {
                let _ = self.player.bridge.input(&json!([{ "key": "f5" }]));
                sleep(Duration::from_secs(8))?;
            }
            launch::stop_game(Duration::from_secs(30));
        }
        sleep(Duration::from_secs(60))
    }

    /// Checks that frames are drawn and how fast; restarts a hung game.
    fn watch_frames(&mut self) -> Result<(), BridgeError> {
        let sdl = self.player.bridge.sdl()?;
        self.muter.follow(sdl.focused);
        match self.frames {
            Some((n, at)) if n == sdl.frame => {
                if at.elapsed() > HANG && !self.opts.no_launch {
                    log_warning!(LOG, "no frame drawn for {}s: restarting the game", HANG.as_secs());
                    launch::stop_game(Duration::from_secs(20));
                    self.frames = None;
                }
            }
            _ => self.frames = Some((sdl.frame, Instant::now())),
        }
        let playing = self.player.state.level.is_some();
        match self.fps_window {
            Some((n0, t0)) if playing && t0.elapsed() >= FPS_WINDOW => {
                let fps = (sdl.frame - n0) as f64 / t0.elapsed().as_secs_f64();
                log_debug!(LOG, "{fps:.1} frames a second");
                if fps < MIN_FPS {
                    let dir = &self.opts.launcher.state_dir;
                    let step = (ladder_step(dir) + 1).min(settings::STEPS);
                    log_warning!(LOG, "{fps:.1} frames a second, under {MIN_FPS}: the next start uses graphics step {step}");
                    let _ = std::fs::write(ladder_file(dir), step.to_string());
                }
                self.fps_window = Some((sdl.frame, Instant::now()));
            }
            Some(_) if playing => {}
            _ => self.fps_window = Some((sdl.frame, Instant::now())),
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
            let step = self.player.step();
            self.set_speed();
            if self.opts.new_game && !self.player.new_game {
                // The new playthrough has started: a bot started again goes on with it instead of starting another.
                self.opts.new_game = false;
                forget_new_game(&self.opts.launcher.state_dir);
            }
            match step {
                Ok(Step::Finished) => {
                    log_info!(LOG, "the credits rolled: the playthrough is complete");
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
            sleep(self.opts.pace)?;
        }
    }
}
