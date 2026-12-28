//! What the bridge does the macOS way.
//!
//! The library is inserted into the game with `DYLD_INSERT_LIBRARIES` (the game is not signed for the hardened
//! runtime, so dyld honours it). Nothing binds to an inserted library's functions by itself, so the bridge puts
//! itself in place as it is loaded ([`INIT`], before the game's `main`):
//!
//! - the game's imports of Osiris's functions, of the clocks and of the cursor's are pointed at the bridge's hooks
//!   ([`macho::rebind`]: the executable's own table of imported pointers);
//! - AppKit's event polling is replaced ([`window`]), which is where the frames are counted and the bot's keys and
//!   clicks handed to the game's view;
//! - the game is kept from bringing itself to the front while the player has another window there ([`front`]);
//! - Noesis is found by name in the executable's symbol table ([`macho::lookup`]), as on Linux, and so is what counts a character's spell slots and the like ([`purse`]).

pub mod clocks;
pub mod cursor;
pub mod front;
pub mod keys;
pub mod macho;
pub mod objc;
pub mod purse;
pub mod window;

use crate::{osiris, speed, waits};

/// Puts the hooks in place, in the game alone.
extern "C" fn init() {
    crate::guard("init", (), || {
        if !crate::is_game() {
            return;
        }
        crate::start();
        /// A hook's address.
        macro_rules! at {
            ($hook:expr) => {
                $hook as *const () as usize
            };
        }
        let hooks: [(&str, usize); 16] = [
            (osiris::names::REGISTER_DIV_FUNCTIONS, at!(osiris::hook_register_div_functions)),
            (osiris::names::GET_FUNCTION_MAPPINGS, at!(osiris::hook_get_function_mappings)),
            (osiris::names::LOAD, at!(osiris::hook_load)),
            (osiris::names::INIT_GAME, at!(osiris::hook_init_game)),
            (osiris::names::EVENT, at!(osiris::hook_event)),
            ("clock_gettime", at!(speed::clock_gettime)),
            ("gettimeofday", at!(speed::gettimeofday)),
            ("mach_absolute_time", at!(clocks::hook_mach_absolute_time)),
            (clocks::STEADY_NOW, at!(clocks::hook_steady_now)),
            (clocks::SYSTEM_NOW, at!(clocks::hook_system_now)),
            ("dispatch_walltime", at!(clocks::hook_dispatch_walltime)),
            ("pthread_cond_timedwait", at!(waits::pthread_cond_timedwait)),
            ("CGWarpMouseCursorPosition", at!(cursor::hook_warp)),
            ("CGDisplayMoveCursorToPoint", at!(cursor::hook_move_cursor)),
            ("CGEventPost", at!(cursor::hook_post)),
            ("CGEventGetLocation", at!(cursor::hook_location)),
        ];
        // SAFETY: each hook has the signature of the function it stands in front of.
        let rewritten = unsafe { macho::rebind(&hooks) };
        crate::log!("mac: {rewritten} of the game's imported pointers now lead through the bridge ({} functions)", hooks.len());
        window::install();
    });
}

/// Run by dyld when the library is loaded: an inserted library is initialised before the program it is inserted
/// into.
#[used]
#[link_section = "__DATA,__mod_init_func"]
static INIT: extern "C" fn() = init;
