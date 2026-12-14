//! Keeping the game where the player put it: behind whatever they brought to the front.
//!
//! The bridge tells the game it has the focus whether or not it does ([`super::window`]), so that it plays on behind
//! other windows. Believing so, the game now and then brings itself to the front (`-[NSApplication
//! activateIgnoringOtherApps:]` and its kin): a player who had turned to another window had the game back in front of
//! it within seconds, every time. Once the game is up, a call that would bring it to the front while it is not the
//! application in front is the game's own doing, and is not made: the player's own way there (a click on the game's
//! window or its Dock icon, the application switcher) comes from the system and passes through none of these.

use std::ffi::{c_void, CStr};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use super::objc::{self, Id, Imp, Sel};
use super::window;

/// The original `-[NSApplication activateIgnoringOtherApps:]` (0 until replaced).
static ORIG_ACTIVATE_IGNORING: AtomicUsize = AtomicUsize::new(0);
/// The original `-[NSApplication activate]` (0 until replaced, or where the system has none).
static ORIG_ACTIVATE: AtomicUsize = AtomicUsize::new(0);
/// The original `-[NSRunningApplication activateWithOptions:]` (0 until replaced).
static ORIG_RUNNING_ACTIVATE: AtomicUsize = AtomicUsize::new(0);
/// The original `-[NSWindow orderFrontRegardless]` (0 until replaced).
static ORIG_ORDER_FRONT: AtomicUsize = AtomicUsize::new(0);
/// How many such calls were not made.
static HELD_BACK: AtomicU32 = AtomicU32::new(0);
/// How many such calls of the system's own were let through.
static LET_THROUGH: AtomicU32 = AtomicU32::new(0);
/// The bridge's own library, by the end of its name.
const BRIDGE: &str = "bg3bridge.dylib";

/// How many frames the game is given to come up in front, as any application started does, before it is held back.
const STARTED_AFTER: u64 = 600;
/// How many of the calls held back are told in the log with who made them.
const TOLD_WITH_CALLERS: u32 = 4;
/// Every how many of the later ones one is told.
const TOLD_EVERY: u32 = 50;
/// How many callers are told of.
const CALLERS: usize = 14;

/// Puts the bridge in front of the ways an application brings itself to the front (once, as the game starts).
pub fn install() {
    // SAFETY: each replacement has its method's own signature, and the original is kept before a call can come.
    unsafe {
        let app = objc::class(c"NSApplication");
        ORIG_ACTIVATE_IGNORING.store(objc::replace(app, c"activateIgnoringOtherApps:", hook_activate_ignoring as *const () as Imp) as usize, Ordering::Release);
        ORIG_ACTIVATE.store(objc::replace(app, c"activate", hook_activate as *const () as Imp) as usize, Ordering::Release);
        let running = objc::class(c"NSRunningApplication");
        ORIG_RUNNING_ACTIVATE.store(objc::replace(running, c"activateWithOptions:", hook_running_activate as *const () as Imp) as usize, Ordering::Release);
        ORIG_ORDER_FRONT.store(objc::replace(objc::class(c"NSWindow"), c"orderFrontRegardless", hook_order_front as *const () as Imp) as usize, Ordering::Release);
    }
}

/// Whether a call of `what` that would bring the game to the front is not to be made: the game is up, the bridge keeps
/// its focus for it, it is not the application in front, and the call is the game's own (the system's libraries make
/// such calls too, as the player brings the game forward: those are let through). Told in the log, the first few with
/// who called.
fn held_back(what: &str) -> bool {
    if window::frame() < STARTED_AFTER || !window::keeps_focus() || window::really_in_front() {
        return false;
    }
    let callers = callers();
    let own = callers.iter().find(|c| !c.library.ends_with(BRIDGE)).is_some_and(|c| !c.of_the_system());
    let count = if own { HELD_BACK.fetch_add(1, Ordering::Relaxed) + 1 } else { LET_THROUGH.fetch_add(1, Ordering::Relaxed) + 1 };
    let how = if own { "the game is not brought to the front by itself" } else { "the system brings the game to the front" };
    if count <= TOLD_WITH_CALLERS {
        let who = callers.iter().filter(|c| !c.library.ends_with(BRIDGE)).take(CALLERS).map(Caller::told).collect::<Vec<_>>().join(" < ");
        crate::log!("front: {how} ({what}, the {count}. time); called by: {who}");
    } else if count % TOLD_EVERY == 0 {
        crate::log!("front: {how}: {count} times so far ({what})");
    }
    own
}

/// One who called: the library its code lies in, and the function nearest its address.
struct Caller {
    /// the library's path
    library: String,
    /// the function nearest the address, and how far into it
    function: String,
}

impl Caller {
    /// Whether the library is one of the system's own.
    fn of_the_system(&self) -> bool {
        self.library.starts_with("/System/") || self.library.starts_with("/usr/lib/")
    }

    /// The caller in a few words: the library's name and the function.
    fn told(&self) -> String {
        format!("{}`{}", self.library.rsplit('/').next().unwrap_or_default(), self.function)
    }
}

/// Who called, innermost first.
fn callers() -> Vec<Caller> {
    let mut frames = [std::ptr::null_mut::<c_void>(); 2 * CALLERS];
    // SAFETY: the buffer holds as many addresses as it is said to.
    let found = unsafe { libc::backtrace(frames.as_mut_ptr(), frames.len() as i32) }.max(0) as usize;
    frames.iter().take(found).map(|&address| named(address)).collect()
}

/// The library and function an address of code lies in, as far as the loader can tell.
fn named(address: *mut c_void) -> Caller {
    // SAFETY: `dladdr` only reads the loader's tables, and fills `info` or leaves it zeroed.
    unsafe {
        let mut info: libc::Dl_info = std::mem::zeroed();
        if libc::dladdr(address, &mut info) == 0 {
            return Caller { library: String::new(), function: format!("{address:p}") };
        }
        let text = |s: *const libc::c_char| if s.is_null() { "?".to_string() } else { CStr::from_ptr(s).to_string_lossy().into_owned() };
        Caller { library: text(info.dli_fname), function: format!("{}+{:#x}", text(info.dli_sname), (address as usize).wrapping_sub(info.dli_saddr as usize)) }
    }
}

/// Hook: `-[NSApplication activateIgnoringOtherApps:]`.
unsafe extern "C" fn hook_activate_ignoring(app: Id, cmd: Sel, ignoring: bool) {
    if crate::guard("front", false, || held_back("activateIgnoringOtherApps:")) {
        return;
    }
    let original = ORIG_ACTIVATE_IGNORING.load(Ordering::Acquire);
    if original != 0 {
        std::mem::transmute::<usize, unsafe extern "C" fn(Id, Sel, bool)>(original)(app, cmd, ignoring);
    }
}

/// Hook: `-[NSApplication activate]`.
unsafe extern "C" fn hook_activate(app: Id, cmd: Sel) {
    if crate::guard("front", false, || held_back("activate")) {
        return;
    }
    let original = ORIG_ACTIVATE.load(Ordering::Acquire);
    if original != 0 {
        std::mem::transmute::<usize, unsafe extern "C" fn(Id, Sel)>(original)(app, cmd);
    }
}

/// Hook: `-[NSRunningApplication activateWithOptions:]`, of this application's own entry alone.
unsafe extern "C" fn hook_running_activate(running: Id, cmd: Sel, options: usize) -> bool {
    let own = objc::send(running, c"processIdentifier") as i32 == libc::getpid();
    if own && crate::guard("front", false, || held_back("activateWithOptions:")) {
        return false;
    }
    let original = ORIG_RUNNING_ACTIVATE.load(Ordering::Acquire);
    original != 0 && std::mem::transmute::<usize, unsafe extern "C" fn(Id, Sel, usize) -> bool>(original)(running, cmd, options)
}

/// Hook: `-[NSWindow orderFrontRegardless]`.
unsafe extern "C" fn hook_order_front(shown: Id, cmd: Sel) {
    if crate::guard("front", false, || held_back("orderFrontRegardless")) {
        return;
    }
    let original = ORIG_ORDER_FRONT.load(Ordering::Acquire);
    if original != 0 {
        std::mem::transmute::<usize, unsafe extern "C" fn(Id, Sel)>(original)(shown, cmd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_caller_is_named_by_its_library_and_function() {
        let here = named(libc::getpid as *mut c_void);
        assert!(here.of_the_system() && here.told().contains("getpid"), "{}", here.told());
        assert!(!Caller { library: "/Users/x/Baldur's Gate 3.app/Contents/MacOS/Baldur's Gate 3".into(), function: "f+0x4".into() }.of_the_system());
        assert!(!callers().is_empty());
    }

    #[test]
    fn nothing_is_held_back_while_the_game_comes_up() {
        // (No frame has been counted in a test: the game is still starting, and starts in front like any application.)
        assert!(window::frame() < STARTED_AFTER);
        assert!(!held_back("activate"));
        assert_eq!(HELD_BACK.load(Ordering::Relaxed), 0);
    }
}
