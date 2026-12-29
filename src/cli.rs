//! The command line: `bg3bot [run]` plays; the other commands look at or poke the running game.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand};
use serde_json::Value;

use crate::base::{default_state_dir, install_handlers};
use crate::bridge::ui::{Node, Screen};
use crate::bridge::{Bridge, DEFAULT_PORT};
use crate::campaigns::{self, Difficulty};
use crate::host::launch::{self, Launcher};
use crate::host::service::{self, ServiceAction};
use crate::host::supervisor::{self, Supervisor};
use crate::host::{awake, lock, settings};
use crate::logging::{self, Handler, Level, RotatingFile, Sink, DEFAULT_FORMAT};
use crate::play::combat::odds::tale;
use crate::play::menus::creation::Character;
use crate::play::Step;

/// A bot that plays Baldur's Gate 3 from a new game to the end credits.
#[derive(Parser, Debug)]
#[command(name = "bg3bot", version, about)]
pub struct Cli {
    /// what to do (play, when left out)
    #[command(subcommand)]
    pub command: Option<Command>,
    /// the bridge's port
    #[arg(long, default_value_t = DEFAULT_PORT, global = true)]
    pub port: u16,
    /// where logs and state go (default: ~/.local/state/bg3bot, on macOS ~/Library/Application Support/bg3bot)
    #[arg(long, global = true)]
    pub log_dir: Option<PathBuf>,
    /// log every step
    #[arg(short, long, global = true)]
    pub verbose: bool,
}

/// The commands.
#[derive(Subcommand, Debug)]
pub enum Command {
    /// Play: start the game (or attach to it) and play until the credits
    Run(PlayArgs),
    /// Start the game (with the bridge; on Linux on the integrated GPU) and return
    Launch(RunArgs),
    /// Stop playing: the bot (its service, or one in a terminal) and the game
    Stop,
    /// Have the bot load a save: the newest, the one so many before it (autosaves counted), or one by its number
    Load {
        /// how many saves before the newest
        #[arg(default_value_t = 0)]
        back: u32,
        /// the quicksave of this number, wherever it stands in the list
        #[arg(long, conflicts_with = "autosave")]
        quicksave: Option<u64>,
        /// the autosave of this number, wherever it stands in the list
        #[arg(long)]
        autosave: Option<u64>,
    },
    /// Have the bot go through a side branch for an achievement the run missed (an older save is loaded for it, and the run
    /// taken up again afterwards), or list them
    Branch {
        /// the branch's name (none: they are listed)
        name: Option<String>,
        /// the number of the quicksave to begin it at, one made on an earlier try at it (default: the branch's own)
        #[arg(long)]
        from: Option<u64>,
    },
    /// The campaigns of the game's Load list, by difficulty and main character (one is kept for each main character at each
    /// difficulty: eight at each at most)
    Campaigns,
    /// The fights fought: the last of them in a line each, and what all of them come to (on Explorer: what Balanced would have made of them)
    Fights {
        /// how many of the last are listed
        #[arg(default_value_t = 20)]
        last: usize,
    },
    /// What the running game shows: the bridge, the level, the party, the quests
    Status,
    /// What each party member carries, with weights, values and what the bot would do with each thing
    Inventory {
        /// the game's folder (default: $BG3_GAME_DIR, else Steam's library): the weights come from its data
        #[arg(long)]
        game_dir: Option<PathBuf>,
    },
    /// Print the game's UI tree
    Ui {
        /// the raw JSON
        #[arg(long)]
        json: bool,
    },
    /// Run an Osiris built-in: `osi call NAME ARGS...` or `osi query NAME ARGS...` (`_` for an out-parameter)
    Osi {
        /// `call` or `query`
        kind: String,
        /// the built-in's name
        name: String,
        /// its arguments (JSON values, or plain strings; negative numbers allowed)
        #[arg(allow_hyphen_values = true, trailing_var_arg = true)]
        args: Vec<String>,
    },
    /// Print the story's events after a sequence number
    Events {
        /// the sequence number to start after
        #[arg(long, default_value_t = 0)]
        since: i64,
    },
    /// Write the graphics settings (a step of the ladder: 0 is the baseline, above it lower, below it higher)
    Settings {
        /// the ladder's step
        #[arg(long, default_value_t = 0, allow_negative_numbers = true)]
        step: i64,
    },
    /// Control the bot playing in the background (the systemd user service, or launchd agent, `run --detach` starts)
    #[command(subcommand)]
    Service(ServiceAction),
}

/// Playing: how the game is started and played, and whether in the background.
#[derive(clap::Args, Debug, Clone, Default)]
pub struct PlayArgs {
    /// how the game is started and played
    #[command(flatten)]
    pub run: RunArgs,
    /// play in the background, as a service of the login session that outlives this terminal (see `bg3bot service`)
    #[arg(long)]
    pub detach: bool,
}

/// The game's speed when none is given (cutscenes and conversations play at normal speed whatever it is). ("Walking and battle 2x speed", the user, 2026-12-26: faster, the places the
/// party came to were still being read in as it walked, and more steps than pictures, tried for the walk's sake, had the light build up to white and the walkers flicker.)
const SPEED: f64 = 2.0;

/// How the game is started and played.
#[derive(clap::Args, Debug, Clone)]
pub struct RunArgs {
    /// never start or stop the game (attach to one started by hand)
    #[arg(long)]
    pub no_launch: bool,
    /// the game's folder (default: $BG3_GAME_DIR, else Steam's library)
    #[arg(long)]
    pub game_dir: Option<PathBuf>,
    /// the bridge library to preload (default: beside this program)
    #[arg(long)]
    pub bridge: Option<PathBuf>,
    /// run on the discrete GPU instead of the integrated one (Linux)
    #[arg(long)]
    pub dgpu: bool,
    /// do not show the frame-rate counter over the game (MangoHud's on Linux, where installed; Metal's on macOS)
    #[arg(long)]
    pub no_fps_counter: bool,
    /// how many times faster than normal the game runs outside cutscenes (its clocks run faster; 1 is normal)
    #[arg(long, default_value_t = SPEED)]
    pub speed: f64,
    /// the most of the game's time (seconds) a frame may cover while the party walks: past some 0.055 the game sets a walker
    /// back a little as it arrives; a larger value lets the speed asked for hold while walking too
    #[arg(long, default_value_t = supervisor::FRAME_TIME)]
    pub frame_time: f64,
    /// stop after this many steps
    #[arg(long)]
    pub steps: Option<u64>,
    /// start a new playthrough (the main menu's New Game) instead of going on from the latest save; where there is a campaign of
    /// that main character at that difficulty already, that one is gone on with
    #[arg(long)]
    pub new_game: bool,
    /// how hard the new playthrough is to be
    #[arg(long, requires = "new_game", value_enum, ignore_case = true, default_value_t)]
    pub difficulty: Difficulty,
    /// start it over where there is a campaign of that main character at that difficulty already: that one's saves are put aside, in
    /// the bot's state folder
    #[arg(long, requires = "new_game")]
    pub start_over: bool,
    /// play it with a cheat that leaps over the story, from the first scene to the last decision (through the bridge: the game's mod
    /// list is left alone, so its achievements stay on): for the achievements of Tactician and Honour
    #[arg(long, requires = "new_game")]
    pub cheat: bool,
    /// play it for its quests: every quest and every fight, the nearest first, and no land walked over for the sake of having seen it
    #[arg(long, requires = "new_game")]
    pub quests: bool,
    /// walk over every part of every land as well, once its quests are done
    #[arg(long, requires = "new_game")]
    pub everywhere: bool,
    /// play an origin character: astarion, gale, karlach, laezel, shadowheart, wyll or durge (the Dark Urge)
    #[arg(long, requires = "new_game")]
    pub origin: Option<String>,
    /// the new character's race (with --new-game; the game's own default is a High Elf Barbarian named Tav)
    #[arg(long, requires = "new_game")]
    pub race: Option<String>,
    /// its subrace (a dragonborn's colour alone)
    #[arg(long, requires = "race")]
    pub subrace: Option<String>,
    /// its class
    #[arg(long, requires = "new_game")]
    pub class: Option<String>,
    /// its subclass, for the classes that choose one at the first level
    #[arg(long, requires = "class")]
    pub subclass: Option<String>,
    /// its background
    #[arg(long, requires = "new_game")]
    pub background: Option<String>,
    /// its name
    #[arg(long, requires = "new_game")]
    pub name: Option<String>,
}

impl Default for RunArgs {
    fn default() -> Self {
        RunArgs {
            no_launch: false,
            game_dir: None,
            bridge: None,
            dgpu: false,
            no_fps_counter: false,
            speed: SPEED,
            frame_time: supervisor::FRAME_TIME,
            steps: None,
            new_game: false,
            difficulty: Difficulty::default(),
            start_over: false,
            cheat: false,
            quests: false,
            everywhere: false,
            origin: None,
            race: None,
            subrace: None,
            class: None,
            subclass: None,
            background: None,
            name: None,
        }
    }
}

impl RunArgs {
    /// The character asked for the new playthrough, its names checked.
    fn character(&self) -> Result<Character, String> {
        let wanted = Character {
            origin: self.origin.clone(),
            race: self.race.clone(),
            subrace: self.subrace.clone(),
            class: self.class.clone(),
            subclass: self.subclass.clone(),
            background: self.background.clone(),
            name: self.name.clone(),
        };
        wanted.checked()
    }

    /// The launcher these arguments describe.
    fn launcher(&self, port: u16, state_dir: PathBuf) -> Launcher {
        Launcher {
            game_dir: self.game_dir.clone().unwrap_or_else(launch::default_game_dir),
            bridge: self.bridge.clone().unwrap_or_else(launch::default_bridge),
            state_dir,
            port,
            igpu: !self.dgpu,
            speed: self.speed,
            frame_time: self.frame_time,
            fps_counter: !self.no_fps_counter,
        }
    }
}

/// A path as the service's bot must be given it: absolute (the service does not start in this folder).
fn absolute(path: &Path) -> String {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()).to_string_lossy().into_owned()
}

/// The words after `bg3bot` that have the service's bot play as this command line asks: the state folder and the
/// game's folder spelled out (the service has neither this folder nor this shell's variables), and `--detach` and
/// `--new-game` (asked for once, not every time the bot is started again) left out.
fn service_words(port: u16, state_dir: &Path, verbose: bool, run: &RunArgs) -> Vec<String> {
    let mut words = Vec::new();
    if port != DEFAULT_PORT {
        words.extend(["--port".to_string(), port.to_string()]);
    }
    words.extend(["--log-dir".to_string(), absolute(state_dir)]);
    if verbose {
        words.push("--verbose".into());
    }
    words.push("run".into());
    if run.no_launch {
        words.push("--no-launch".into());
    }
    let game_dir = run.game_dir.clone().or_else(|| std::env::var_os("BG3_GAME_DIR").filter(|d| !d.is_empty()).map(PathBuf::from));
    if let Some(dir) = game_dir {
        words.extend(["--game-dir".to_string(), absolute(&dir)]);
    }
    if let Some(bridge) = &run.bridge {
        words.extend(["--bridge".to_string(), absolute(bridge)]);
    }
    if run.dgpu {
        words.push("--dgpu".into());
    }
    if run.no_fps_counter {
        words.push("--no-fps-counter".into());
    }
    if (run.speed - SPEED).abs() > f64::EPSILON {
        words.extend(["--speed".to_string(), run.speed.to_string()]);
    }
    if (run.frame_time - supervisor::FRAME_TIME).abs() > f64::EPSILON {
        words.extend(["--frame-time".to_string(), run.frame_time.to_string()]);
    }
    if let Some(steps) = run.steps {
        words.extend(["--steps".to_string(), steps.to_string()]);
    }
    words
}

/// Whether what the bot writes to its standard error goes to systemd's journal (which stamps every line itself):
/// `JOURNAL_STREAM` names that stream, and is inherited by whatever a service starts, so the stream is compared.
fn stderr_is_journal() -> bool {
    use std::os::unix::fs::MetadataExt;
    let Some((device, inode)) = std::env::var("JOURNAL_STREAM").ok().and_then(|v| v.split_once(':').and_then(|(d, i)| Some((d.parse::<u64>().ok()?, i.parse::<u64>().ok()?)))) else { return false };
    std::fs::metadata("/proc/self/fd/2").is_ok_and(|m| m.dev() == device && m.ino() == inode)
}

/// Sends the log to the terminal (or the journal) and to `bot.log` in the state folder.
fn setup_logging(dir: &std::path::Path, verbose: bool) {
    let level = if verbose { Level::Debug } else { Level::Info };
    let format = if stderr_is_journal() { "%(levelname)s %(message)s" } else { "%(datetime)s %(levelname)s %(message)s" };
    let mut handlers = vec![Handler { sink: Sink::Stderr, level: Level::Info, format: format.into() }];
    match RotatingFile::new(dir.join("bot.log"), 20 << 20, 3) {
        Ok(f) => handlers.push(Handler { sink: Sink::File(f), level, format: DEFAULT_FORMAT.into() }),
        Err(e) => eprintln!("cannot write {}: {e}", dir.join("bot.log").display()),
    }
    logging::configure(level, handlers);
}

/// Prints a UI tree, indented.
fn print_tree(n: &Node, depth: usize) {
    let mut line = format!("{}{}", "  ".repeat(depth), n.kind);
    if !n.name.is_empty() {
        line.push_str(&format!(" name={:?}", n.name));
    }
    if let Some(t) = &n.text {
        line.push_str(&format!(" text={t:?}"));
    }
    if let Some(r) = n.rect {
        line.push_str(&format!(" at=({:.0},{:.0} {:.0}x{:.0})", r[0], r[1], r[2], r[3]));
    }
    if n.is_button() {
        line.push_str(&format!(" [button {}]", n.id));
    }
    if let Some(s) = n.selected {
        line.push_str(&format!(" selected={s}/{}", n.count.unwrap_or(0)));
    }
    println!("{line}");
    for c in &n.children {
        print_tree(c, depth + 1);
    }
}

/// An argument from the command line as a JSON value (`_` is null, JSON stays JSON, the rest is a string).
fn arg_value(a: &str) -> Value {
    if a == "_" {
        return Value::Null;
    }
    serde_json::from_str(a).unwrap_or_else(|_| Value::String(a.to_string()))
}

/// Runs the command line; the process's exit code.
pub fn main(args: Vec<String>) -> i32 {
    let cli = match Cli::try_parse_from(std::iter::once("bg3bot".to_string()).chain(args)) {
        Ok(c) => c,
        Err(e) => {
            let _ = e.print();
            return if e.use_stderr() { 2 } else { 0 };
        }
    };
    let state_dir = cli.log_dir.clone().unwrap_or_else(default_state_dir);
    let bridge = Bridge::new(cli.port);
    match cli.command.unwrap_or(Command::Run(PlayArgs::default())) {
        Command::Run(play) if play.detach => detach(cli.port, &state_dir, cli.verbose, &play.run),
        Command::Run(PlayArgs { run, .. }) => {
            setup_logging(&state_dir, cli.verbose);
            let _lock = match crate::host::lock::BotLock::take(&state_dir) {
                Ok(Some(lock)) => lock,
                Ok(None) => {
                    eprintln!("another bot is already running (it holds {}): one at a time", state_dir.join("bot.lock").display());
                    return 1;
                }
                Err(e) => {
                    eprintln!("could not take the bot's lock in {}: {e}", state_dir.display());
                    return 1;
                }
            };
            if let Err(e) = begin(&run, &state_dir) {
                eprintln!("could not ask for a new playthrough: {e}");
                return 1;
            }
            if supervisor::finished(&state_dir) && !supervisor::branch_waits(&state_dir) {
                println!("The playthrough is complete: nothing is left to play. (`run --new-game` begins another, `load` goes back to a save.)");
                return 0;
            }
            install_handlers();
            let _awake = awake::KeepAwake::start();
            let new_game = supervisor::new_game_asked(&state_dir);
            let opts = supervisor::Options { launcher: run.launcher(cli.port, state_dir), no_launch: run.no_launch, max_steps: run.steps, pace: Duration::from_millis(30), new_game };
            match Supervisor::new(opts).settle_campaigns().run() {
                Ok(Step::Finished) => {
                    println!("The playthrough is complete: the credits rolled.");
                    0
                }
                Ok(_) => 0,
                Err(_) => 130,
            }
        }
        Command::Launch(run) => {
            setup_logging(&state_dir, cli.verbose);
            let launcher = run.launcher(cli.port, state_dir.clone());
            if let Err(e) = settings::apply(&settings::path(), supervisor::ladder_step(&state_dir)) {
                eprintln!("could not write the graphics settings: {e}");
            }
            match launcher.start() {
                Ok(pid) => {
                    println!("started the game (pid {pid})");
                    0
                }
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
        Command::Stop => stop(&state_dir),
        Command::Load { back, quicksave, autosave } => {
            let asked = match (quicksave, autosave) {
                (Some(number), _) => supervisor::Asked::Numbered(true, number),
                (_, Some(number)) => supervisor::Asked::Numbered(false, number),
                _ => supervisor::Asked::Back(i64::from(back)),
            };
            load(&state_dir, asked)
        }
        Command::Branch { name, from } => branch(&state_dir, name.as_deref(), from),
        Command::Campaigns => {
            println!("{}", campaigns::overview(&campaigns::all(&campaigns::saves_dir())));
            0
        }
        Command::Fights { last } => {
            println!("{}", tale::overview(&tale::all(&state_dir), last));
            0
        }
        Command::Status => status(&bridge),
        Command::Inventory { game_dir } => inventory(&bridge, game_dir),
        Command::Ui { json } => match bridge.ui() {
            Ok(views) => {
                if json {
                    println!("{}", serde_json::to_string_pretty(&bridge.post("/ui/tree", &serde_json::json!({})).unwrap_or(Value::Null)).unwrap_or_default());
                } else {
                    let screen = Screen::new(views);
                    println!("widgets: {}", screen.widgets().join(", "));
                    for v in &screen.views {
                        print_tree(&v.tree, 0);
                    }
                }
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        Command::Osi { kind, name, args } => {
            let values: Vec<Value> = args.iter().map(|a| arg_value(a)).collect();
            let answer = if kind == "call" {
                bridge.call(&name, &values).map(|ok| serde_json::json!({ "ok": ok }))
            } else {
                bridge.query(&name, &values).map(|r| serde_json::json!({ "ok": r.is_some(), "args": r }))
            };
            match answer {
                Ok(v) => {
                    println!("{v}");
                    0
                }
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
        Command::Events { since } => match bridge.events(since) {
            Ok(page) => {
                for e in page.events {
                    println!("{} {} {}", e.seq, e.name, Value::from(e.args));
                }
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        Command::Settings { step } => match settings::apply(&settings::path(), step) {
            Ok(changed) => {
                println!("{}", if changed { "graphics settings written" } else { "graphics settings already set" });
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        Command::Service(action) => {
            let stops = matches!(action, ServiceAction::Stop);
            let code = service::main(action, &state_dir);
            if stops {
                crate::play::combat::budget::give_back(&bridge);
            }
            code
        }
    }
}

/// Asks the bot of `state_dir` for the new playthrough `run` wishes for, if it does: one begins where there is no campaign of that main
/// character at that difficulty, or the one there is to be started over; else that one is gone on with.
fn begin(run: &RunArgs, state_dir: &Path) -> Result<(), String> {
    if !run.new_game {
        return Ok(());
    }
    let wish = supervisor::Wish { character: run.character()?, difficulty: run.difficulty, cheat: run.cheat, quests: run.quests, everywhere: run.everywhere };
    let lead = wish.character.origin.as_deref().unwrap_or(campaigns::CUSTOM);
    match campaigns::start(campaigns::all(&campaigns::saves_dir()), run.difficulty, lead, run.start_over) {
        campaigns::Start::GoOn(campaign) => {
            println!("There is a campaign of {} already ({} saves): the bot goes on with that one.", campaign.title(), campaign.saves.len());
            println!("One is kept for each main character at each difficulty; --start-over puts it aside and begins anew.");
            supervisor::forget_new_game(state_dir);
            supervisor::forget_finished(state_dir);
            return campaigns::ask(state_dir, &campaign.id).map_err(|e| e.to_string());
        }
        campaigns::Start::Over(campaign) => {
            let into = campaigns::put_aside(&campaign, state_dir).map_err(|e| format!("the campaign there is could not be put aside: {e}"))?;
            println!("The campaign of {} ({} saves) is put aside, in {}.", campaign.title(), campaign.saves.len(), into.display());
        }
        campaigns::Start::New => {}
    }
    if run.difficulty == Difficulty::Honour {
        println!("Honour mode keeps a single save: the bot puts copies of it by, and starts the game again with one of them where it would load an older save elsewhere.");
    }
    supervisor::ask_new_game(state_dir, &wish).map_err(|e| e.to_string())
}

/// `bg3bot run --detach`: hands the playing over to the service.
fn detach(port: u16, state_dir: &Path, verbose: bool, run: &RunArgs) -> i32 {
    if let Err(e) = begin(run, state_dir) {
        eprintln!("could not ask for a new playthrough in {}: {e}", state_dir.display());
        return 1;
    }
    match service::detach(&service_words(port, state_dir, verbose, run), state_dir) {
        Ok(()) => 0,
        Err(e) => {
            if run.new_game {
                // Nothing was started: the wish for a new playthrough must not wait for some later bot.
                supervisor::forget_new_game(state_dir);
            }
            eprintln!("{e}");
            1
        }
    }
}

/// Asks the bot of `state_dir` to load a save; the exit code.
fn load(state_dir: &std::path::Path, asked: supervisor::Asked) -> i32 {
    match supervisor::ask_load(state_dir, asked) {
        Ok(()) => {
            match asked {
                supervisor::Asked::Back(back) => println!("the bot is asked to load the save {back} before the newest"),
                supervisor::Asked::Numbered(quick, number) => println!("the bot is asked to load {} {number}", if quick { "quicksave" } else { "autosave" }),
            }
            0
        }
        Err(e) => {
            eprintln!("could not ask for a load in {}: {e}", state_dir.display());
            1
        }
    }
}

/// `bg3bot branch`: asks the bot of `state_dir` for the side branch `name`, begun at the quicksave `from` where one is named, or lists
/// them; the exit code.
fn branch(state_dir: &std::path::Path, name: Option<&str>, from: Option<u64>) -> i32 {
    let all = crate::play::story::walkthrough::branches::BRANCHES;
    let Some(name) = name else {
        all.iter().for_each(|b| println!("{} ({})", b.name, b.achievement));
        return 0;
    };
    if !all.iter().any(|b| b.name == name) {
        eprintln!("no side branch is called \"{name}\"");
        return 1;
    }
    match supervisor::ask_branch(state_dir, &from.map_or_else(|| name.to_string(), |n| format!("{name} {n}"))) {
        Ok(()) => {
            println!("the bot is asked to go through the side branch \"{name}\"");
            0
        }
        Err(e) => {
            eprintln!("could not ask for it in {}: {e}", state_dir.display());
            1
        }
    }
}

/// `bg3bot stop`: the bot first (it would start the game again), then the game.
fn stop(state_dir: &Path) -> i32 {
    match service::stop_if_active() {
        Ok(true) => println!("the bot's service is stopped"),
        Ok(false) => {}
        Err(e) => eprintln!("{e}"),
    }
    match lock::holder(state_dir) {
        Some(pid) if pid > 0 => {
            // SAFETY: kill only sends a signal.
            unsafe { libc::kill(pid, libc::SIGTERM) };
            let asked = Instant::now();
            while lock::holder(state_dir).is_some() && asked.elapsed() < Duration::from_secs(20) {
                std::thread::sleep(Duration::from_millis(200));
            }
            if lock::holder(state_dir).is_some() {
                eprintln!("the bot (pid {pid}) is still running: it would start the game again");
                return 1;
            }
            println!("the bot (pid {pid}) is stopped");
        }
        Some(_) => eprintln!("a bot is still running (it does not say which): it will start the game again"),
        None => {}
    }
    if launch::stop_game(Duration::from_secs(20)) {
        launch::give_back();
        println!("the game is stopped");
        0
    } else {
        eprintln!("the game is still running");
        1
    }
}

/// `bg3bot inventory`.
fn inventory(bridge: &Bridge, game_dir: Option<PathBuf>) -> i32 {
    let mut player = crate::play::Player::new(bridge.clone(), None);
    player.travel.chart.maps.game_dir = Some(game_dir.unwrap_or_else(launch::default_game_dir));
    if let Err(e) = player.read_events() {
        eprintln!("events: {e}");
    }
    match crate::play::pack::audit(&mut player) {
        Ok(lines) => {
            lines.iter().for_each(|l| println!("{l}"));
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

/// `bg3bot status`.
fn status(bridge: &Bridge) -> i32 {
    let ping = match bridge.ping() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    println!("game pid {}, frame {}, stories loaded {}, built-ins {}", ping.pid, ping.frame, ping.stories, ping.functions);
    let mut player = crate::play::Player::new(bridge.clone(), None);
    if let Err(e) = player.read_events() {
        eprintln!("events: {e}");
    }
    let s = &player.state;
    println!("level: {}", s.level.as_deref().unwrap_or("(none)"));
    if let Ok(Some(host)) = bridge.host_character() {
        let pos = bridge.position(&host).ok().flatten();
        let hp = bridge.hitpoints(&host).ok().flatten();
        println!("host: {host} at {pos:?}, {hp:?} hp");
    }
    println!("party: {:?}", s.party);
    println!("in dialog: {}, in combat: {}, turns: {:?}", s.in_dialog(), s.in_combat(), s.turns);
    for (q, steps) in &s.quests {
        println!("quest {q}: {}", steps.join(" > "));
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_read_as_json_or_strings() {
        assert_eq!(arg_value("_"), Value::Null);
        assert_eq!(arg_value("3.5"), serde_json::json!(3.5));
        assert_eq!(arg_value("S_Player_x"), serde_json::json!("S_Player_x"));
    }

    #[test]
    fn the_command_line_parses() {
        let c = Cli::try_parse_from(["bg3bot", "run", "--no-launch", "--steps", "3"]).unwrap();
        assert!(matches!(c.command, Some(Command::Run(PlayArgs { run: RunArgs { no_launch: true, steps: Some(3), .. }, detach: false }))));
        let c = Cli::try_parse_from(["bg3bot", "run", "--detach", "--new-game"]).unwrap();
        assert!(matches!(c.command, Some(Command::Run(PlayArgs { run: RunArgs { new_game: true, .. }, detach: true }))));
        let c = Cli::try_parse_from(["bg3bot", "run", "--new-game", "--origin", "wyll", "--difficulty", "honor", "--start-over"]).unwrap();
        assert!(matches!(c.command, Some(Command::Run(PlayArgs { run: RunArgs { difficulty: Difficulty::Honour, start_over: true, .. }, .. }))));
        assert!(Cli::try_parse_from(["bg3bot", "run", "--difficulty", "balanced"]).is_err(), "only a new playthrough's difficulty is chosen");
        assert!(Cli::try_parse_from(["bg3bot", "launch", "--detach"]).is_err(), "only playing is done in the background");
        let c = Cli::try_parse_from(["bg3bot", "service", "restart"]).unwrap();
        assert!(matches!(c.command, Some(Command::Service(ServiceAction::Restart))));
        let c = Cli::try_parse_from(["bg3bot", "load", "1"]).unwrap();
        assert!(matches!(c.command, Some(Command::Load { back: 1, quicksave: None, autosave: None })));
        let c = Cli::try_parse_from(["bg3bot", "branch", "shovel"]).unwrap();
        assert!(matches!(c.command, Some(Command::Branch { name: Some(name), from: None }) if name == "shovel"));
        let c = Cli::try_parse_from(["bg3bot", "osi", "query", "GetPosition", "S_x", "_", "_", "_"]).unwrap();
        assert!(matches!(c.command, Some(Command::Osi { .. })));
    }

    #[test]
    fn the_service_s_bot_gets_the_options_but_not_the_one_time_wishes() {
        let state = Path::new("/var/tmp/bg3bot-state");
        let plain = service_words(DEFAULT_PORT, state, false, &RunArgs { game_dir: Some("/games/bg3".into()), ..RunArgs::default() });
        assert_eq!(plain, ["--log-dir", "/var/tmp/bg3bot-state", "run", "--game-dir", "/games/bg3"]);
        let run = RunArgs {
            no_launch: true,
            game_dir: Some("/games/bg3".into()),
            bridge: Some("libbridge.so".into()),
            dgpu: true,
            no_fps_counter: true,
            speed: 3.5,
            frame_time: supervisor::FRAME_TIME,
            steps: Some(9),
            new_game: true,
            ..RunArgs::default()
        };
        let words = service_words(DEFAULT_PORT + 1, state, true, &run);
        let here = std::env::current_dir().unwrap().join("libbridge.so");
        let expected = [
            "--port",
            &(DEFAULT_PORT + 1).to_string(),
            "--log-dir",
            "/var/tmp/bg3bot-state",
            "--verbose",
            "run",
            "--no-launch",
            "--game-dir",
            "/games/bg3",
            "--bridge",
            here.to_str().unwrap(),
            "--dgpu",
            "--no-fps-counter",
            "--speed",
            "3.5",
            "--steps",
            "9",
        ]
        .map(String::from);
        assert_eq!(words, expected);
        // What the service is given reads back as the same options, without the one-time ones.
        let c = Cli::try_parse_from(std::iter::once("bg3bot".to_string()).chain(words)).unwrap();
        assert!(c.verbose && c.port == DEFAULT_PORT + 1);
        assert!(matches!(c.command, Some(Command::Run(PlayArgs { run: RunArgs { no_launch: true, dgpu: true, steps: Some(9), new_game: false, .. }, detach: false }))));
    }
}
