#![deny(warnings)]
#![deny(missing_docs)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::missing_docs_in_private_items)]
//! The in-game half of `bg3bot`: a library preloaded (`LD_PRELOAD`) into the native Linux build of Baldur's Gate 3.
//!
//! It makes no decisions. It lets the bot (the Rust program in `../src`) see the game and act in it, through a small
//! HTTP server on `127.0.0.1` (port 15541 unless `BG3BOT_PORT` says otherwise):
//!
//! - `osiris`: the game's story engine. The game links `libOsiris.so` dynamically, so the bridge defines a few of
//!   its exported functions itself (the dynamic linker binds the game to the first definition, which is ours) and
//!   passes each call on: it learns the engine's built-in calls and queries from `COsiris::GetFunctionMappings`, sees
//!   every event the engine sends the story (`COsiris::Event`), and calls the built-ins the way the story does.
//! - `sdl`: the window and input. The game reads input through `libSDL2.so`; the bridge adds the bot's key presses
//!   and mouse clicks to the events the game polls, and keeps the game believing it has the focus.
//! - `ui`: the game's menus and windows, drawn with Noesis (linked into the game, its symbols readable through
//!   `elf`): the bridge reads every view's visual tree and clicks, picks, slides and types the way the UI's own
//!   controls do.
//! - `climbs`: a ladder used for the bot is climbed once, not over and over.
//! - `server`: the HTTP server; `jobs` hands each request to the thread that may run it (the story's thread for
//!   Osiris, the main thread for input, the UI's thread for the UI) and waits for its answer.
//! - `speed`: the game's clock, which can run faster than real time; `waits` keeps the game's waits until a time
//!   right when it does.
//!
//! Nothing runs until the game process itself calls into one of these functions, so the library is inert in the
//! helper processes the game starts (which inherit `LD_PRELOAD`).

pub(crate) mod climbs;
pub(crate) mod elf;
pub(crate) mod jobs;
pub(crate) mod log;
pub(crate) mod osiris;
pub(crate) mod sdl;
pub(crate) mod server;
pub(crate) mod speed;
pub(crate) mod ui;
pub(crate) mod waits;

use std::sync::Once;

/// Starts the bridge's server, once, from whichever hook the game process calls first. Only in the game itself: the
/// helpers it starts (its crash reporter uses SDL and Noesis too) inherit the library but leave it idle.
pub(crate) fn start() {
    /// Makes sure the server starts only once.
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        if !is_game() {
            return;
        }
        log::open();
        crate::log!("bg3bridge {} in pid {} ({})", env!("CARGO_PKG_VERSION"), std::process::id(), exe_name());
        speed::init_from_env();
        server::spawn();
        // Reading the executable's symbol table takes a moment: not on a game thread.
        let install = || {
            speed::real_time_here();
            ui::install();
        };
        if let Err(e) = std::thread::Builder::new().name("bg3bridge-ui".into()).spawn(install) {
            crate::log!("ui: no thread: {e}");
        }
    });
}

/// Whether this process is the game (its executable is named `bg3`).
fn is_game() -> bool {
    std::fs::read_link("/proc/self/exe").is_ok_and(|p| p.file_name().is_some_and(|n| n == "bg3"))
}

/// The path of the running program, for the log.
fn exe_name() -> String {
    std::fs::read_link("/proc/self/exe").map(|p| p.display().to_string()).unwrap_or_default()
}

/// Runs `f`, turning a panic into `fallback` (a panic must never unwind into the game's C++ frames).
pub(crate) fn guard<T>(what: &str, fallback: T, f: impl FnOnce() -> T) -> T {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(v) => v,
        Err(e) => {
            let msg = e.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| e.downcast_ref::<String>().cloned()).unwrap_or_default();
            crate::log!("panic in {what}: {msg}");
            fallback
        }
    }
}
