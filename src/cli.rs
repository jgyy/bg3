//! The command line: `bg3bot [run]` plays; the other commands look at or poke the running game.

use std::path::PathBuf;
use std::time::Duration;

use clap::{Parser, Subcommand};
use serde_json::Value;

use crate::base::{default_state_dir, install_handlers};
use crate::bridge::ui::{Node, Screen};
use crate::bridge::{Bridge, DEFAULT_PORT};
use crate::host::launch::{self, Launcher};
use crate::host::service::{self, ServiceAction};
use crate::host::supervisor::{self, Supervisor};
use crate::host::{awake, settings};
use crate::logging::{self, Handler, Level, RotatingFile, Sink, DEFAULT_FORMAT};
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
    /// where logs and state go (default: ~/.local/state/bg3bot)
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
    Run(RunArgs),
    /// Start the game (on the integrated GPU, with the bridge) and return
    Launch(RunArgs),
    /// Stop the game
    Stop,
    /// What the running game shows: the bridge, the level, the party, the quests
    Status,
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
    /// Write the graphics settings (a step of the ladder: 0 is the baseline)
    Settings {
        /// the ladder's step
        #[arg(long, default_value_t = 0)]
        step: usize,
    },
    /// Install or control the systemd user service
    #[command(subcommand)]
    Service(ServiceAction),
}

/// The game's speed when none is given.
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
    /// run on the discrete GPU instead of the integrated one
    #[arg(long)]
    pub dgpu: bool,
    /// how many times faster than normal the game runs (its clocks run faster; 1 is normal)
    #[arg(long, default_value_t = SPEED)]
    pub speed: f64,
    /// stop after this many steps
    #[arg(long)]
    pub steps: Option<u64>,
    /// start a new playthrough (the main menu's New Game) instead of going on from the latest save
    #[arg(long)]
    pub new_game: bool,
}

impl Default for RunArgs {
    fn default() -> Self {
        RunArgs { no_launch: false, game_dir: None, bridge: None, dgpu: false, speed: SPEED, steps: None, new_game: false }
    }
}

impl RunArgs {
    /// The launcher these arguments describe.
    fn launcher(&self, port: u16, state_dir: PathBuf) -> Launcher {
        Launcher {
            game_dir: self.game_dir.clone().unwrap_or_else(launch::default_game_dir),
            bridge: self.bridge.clone().unwrap_or_else(launch::default_bridge),
            state_dir,
            port,
            igpu: !self.dgpu,
            speed: self.speed,
        }
    }
}

/// Sends the log to the terminal and to `bot.log` in the state folder.
fn setup_logging(dir: &std::path::Path, verbose: bool) {
    let level = if verbose { Level::Debug } else { Level::Info };
    let mut handlers = vec![Handler { sink: Sink::Stderr, level: Level::Info, format: "%(datetime)s %(levelname)s %(message)s".into() }];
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
    match cli.command.unwrap_or(Command::Run(RunArgs::default())) {
        Command::Run(run) => {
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
            install_handlers();
            let _awake = awake::KeepAwake::start();
            let opts = supervisor::Options { launcher: run.launcher(cli.port, state_dir), no_launch: run.no_launch, max_steps: run.steps, pace: Duration::from_millis(250), new_game: run.new_game };
            match Supervisor::new(opts).run() {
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
        Command::Stop => {
            if launch::stop_game(Duration::from_secs(20)) {
                println!("the game is stopped");
                0
            } else {
                eprintln!("the game is still running");
                1
            }
        }
        Command::Status => status(&bridge),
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
        Command::Service(action) => service::main(action, &std::env::current_dir().unwrap_or_default()),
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
        assert!(matches!(c.command, Some(Command::Run(RunArgs { no_launch: true, steps: Some(3), .. }))));
        let c = Cli::try_parse_from(["bg3bot", "osi", "query", "GetPosition", "S_x", "_", "_", "_"]).unwrap();
        assert!(matches!(c.command, Some(Command::Osi { .. })));
    }
}
