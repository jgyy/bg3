#![deny(warnings)]
#![deny(missing_docs)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::missing_docs_in_private_items)]
//! The in-game half of `bg3bot`: a library loaded into the native build of Baldur's Gate 3, on Linux (preloaded
//! with `LD_PRELOAD`) and on macOS (inserted with `DYLD_INSERT_LIBRARIES`).
//!
//! It makes no decisions. It lets the bot (the Rust program in `../src`) see the game and act in it, through a small
//! HTTP server on `127.0.0.1` (port 15541 unless `BG3BOT_PORT` says otherwise):
//!
//! - `osiris`: the game's story engine. The game links the Osiris library dynamically, so the bridge stands in
//!   front of a few of its exported functions and passes each call on: it learns the engine's built-in calls and
//!   queries from `COsiris::GetFunctionMappings`, sees every event the engine sends the story (`COsiris::Event`),
//!   and calls the built-ins the way the story does.
//! - `window`: the window and input. On Linux the game reads input through `libSDL2.so` (`linux::sdl`), on macOS
//!   through its own Cocoa view (`mac::window`); either way the bridge adds the bot's key presses and mouse clicks
//!   (`input`) to the events the game polls, and keeps the game believing it has the focus.
//! - `ui`: the game's menus and windows, drawn with Noesis (linked into the game, its symbols readable through
//!   `symbols`: the executable's own symbol table, ELF or Mach-O): the bridge reads every view's visual tree and
//!   clicks, picks, slides and types the way the UI's own controls do.
//! - `purse`: what a character's rests give it, read and spent by the engine's own count, so that its HUD shows it spent.
//! - `climbs`: a ladder used for the bot is climbed once, not over and over.
//! - `server`: the HTTP server; `jobs` hands each request to the thread that may run it (the story's thread for
//!   Osiris, the main thread for input, the UI's thread for the UI) and waits for its answer.
//! - `speed`: the game's clock, which can run faster than real time; `waits` keeps the game's waits until a time
//!   right when it does.
//!
//! How the bridge comes to stand in front of those functions is each platform's own. On Linux a preloaded library's
//! functions are the ones the game binds to, and nothing runs until the game process itself calls into one of them,
//! so the library is inert in the helper processes the game starts (which inherit `LD_PRELOAD`). On macOS the bridge
//! rewrites the game's imported pointers as it is loaded (`mac`), in the game's own process alone.

pub(crate) mod climbs;
pub(crate) mod input;
pub(crate) mod jobs;
#[cfg(target_os = "linux")]
pub(crate) mod linux;
pub(crate) mod log;
#[cfg(target_os = "macos")]
pub(crate) mod mac;
pub(crate) mod osiris;
pub(crate) mod server;
pub(crate) mod speed;
pub(crate) mod ui;
pub(crate) mod waits;

#[cfg(target_os = "linux")]
pub(crate) use linux::{elf as symbols, purse, sdl as window};
#[cfg(target_os = "macos")]
pub(crate) use mac::{macho as symbols, purse, window};

use std::sync::Once;

/// Starts the bridge's server, once: on Linux from whichever hook the game process calls first, on macOS as the
/// library is loaded. Only in the game itself: the helpers it starts (its crash reporter uses SDL and Noesis too)
/// inherit the library but leave it idle.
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

/// The name of the game's executable.
#[cfg(target_os = "linux")]
const GAME: &str = "bg3";
/// The name of the game's executable (inside `Baldur's Gate 3.app`).
#[cfg(target_os = "macos")]
const GAME: &str = "Baldur's Gate 3";

/// Whether this process is the game: its executable is the game's, and it was not started to report a crash (the
/// macOS build shows its crash reporter by starting itself again with `-crash`).
pub(crate) fn is_game() -> bool {
    let reports_a_crash = cfg!(target_os = "macos") && std::env::args_os().any(|a| a.eq_ignore_ascii_case("-crash"));
    std::env::current_exe().is_ok_and(|p| p.file_name().is_some_and(|n| n == GAME)) && !reports_a_crash
}

/// The path of the running program, for the log.
fn exe_name() -> String {
    std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default()
}

/// The function the bridge stands in front of under `name` (0 when there is none). A preloaded library on Linux
/// defines the name itself, so the next definition after its own is asked for; on macOS the bridge defines no such
/// name, and the first definition is the real one.
pub(crate) fn behind(name: &str) -> usize {
    #[cfg(target_os = "linux")]
    let from = libc::RTLD_NEXT;
    #[cfg(not(target_os = "linux"))]
    let from = libc::RTLD_DEFAULT;
    let Ok(name) = std::ffi::CString::new(name) else { return 0 };
    // SAFETY: dlsym with a valid C string only looks the name up.
    unsafe { libc::dlsym(from, name.as_ptr()) as usize }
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
