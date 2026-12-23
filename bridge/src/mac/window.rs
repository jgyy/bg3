//! The window and input, the way the macOS build has them: its own Cocoa view (`LSMTLView`), no SDL.
//!
//! The game's main loop polls AppKit for events once a frame (`-[NSApplication
//! nextEventMatchingMask:untilDate:inMode:dequeue:]`, until it answers nil) and hands each to its view, whose
//! handlers (`mouseMoved:`, `mouseDown:`, `keyDown:` ...) feed the engine's input manager. The bridge replaces that
//! method's implementation: each poll that starts a frame counts it, runs the jobs of the main thread
//! ([`crate::jobs::MAIN`]) and hands the view the bot's events that are due ([`super::keys`]), as the events the
//! keyboard and the mouse would have made, through the view's own handlers (so they arrive whether or not the
//! window is in front).
//!
//! With "keep focus" on (the default), the game is told it has the focus whether or not it does
//! (`-[AppDelegate aWindowFocus:]` asks `-[NSApplication isActive]`, which the bridge answers for it), so it plays
//! on while another window is in front. While the bot drives the mouse, the real mouse's moves are kept from the
//! game, the game's own moves of the real cursor are not made ([`super::cursor`]), and the mouse's place the game
//! asks the system for is the bot's. With the game in front, the mouse is the player's again half a second after the
//! bot's last click ([`crate::input::hands_back`]).

use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::Mutex;

use super::keys::{self, Event};
use super::objc::{self, Id, Imp, Point, Rect, Sel};
use crate::input::{hands_back, Input};

/// The type of `-[NSApplication nextEventMatchingMask:untilDate:inMode:dequeue:]`.
type NextEvent = unsafe extern "C" fn(Id, Sel, usize, Id, Id, bool) -> Id;
/// The type of `-[AppDelegate aWindowFocus:]`.
type WindowFocus = unsafe extern "C" fn(Id, Sel, Id);
/// The type of `-[NSApplication isActive]`.
type IsActive = unsafe extern "C" fn(Id, Sel) -> bool;

/// The original `nextEventMatchingMask:untilDate:inMode:dequeue:` (0 until replaced).
static ORIG_NEXT_EVENT: AtomicUsize = AtomicUsize::new(0);
/// The original `aWindowFocus:` (0 until replaced).
static ORIG_WINDOW_FOCUS: AtomicUsize = AtomicUsize::new(0);
/// The original `isActive` (0 until replaced).
static ORIG_IS_ACTIVE: AtomicUsize = AtomicUsize::new(0);
/// Frames seen (each time the game's polling ran dry).
static FRAME: AtomicU64 = AtomicU64::new(0);
/// Set after the polling ran dry: the next poll starts a new frame.
static NEW_FRAME: AtomicBool = AtomicBool::new(true);
/// Always tell the game it has the focus.
static KEEP_FOCUS: AtomicBool = AtomicBool::new(true);
/// Whether the game really is the application in front (as AppKit said last).
static REAL_FOCUS: AtomicBool = AtomicBool::new(true);
/// What the game was last told about the focus: 0 nothing yet, 1 that it lost it, 2 that it has it.
static TOLD: AtomicU8 = AtomicU8::new(0);
/// Drop the real mouse and keyboard (the bot's inputs only).
static EXCLUSIVE: AtomicBool = AtomicBool::new(false);
/// The bot drives the mouse.
static MOUSE_OVERRIDE: AtomicBool = AtomicBool::new(false);
/// The frame the bot last moved the mouse or pressed or let go a button on.
static MOUSE_USED: AtomicU64 = AtomicU64::new(0);
/// The bot's mouse position, in the game's own measure.
static MOUSE_X: AtomicI32 = AtomicI32::new(0);
/// The bot's mouse position, in the game's own measure.
static MOUSE_Y: AtomicI32 = AtomicI32::new(0);
/// The bot's mouse buttons held (bit 0 the left one, bit 2 the right one).
static MOUSE_BUTTONS: AtomicU32 = AtomicU32::new(0);
/// The modifier keys the bot holds (AppKit's modifier flags).
static MODIFIERS: AtomicUsize = AtomicUsize::new(0);
/// The width of the game's own measure of its window (what mouse coordinates are given in).
static WIDTH: AtomicI32 = AtomicI32::new(0);
/// The height of that measure.
static HEIGHT: AtomicI32 = AtomicI32::new(0);
/// The bot's mouse on the desktop, in points from its top left corner: x, then y, each a float's bits.
static DESKTOP: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
/// Events waiting to be handed to the game, each with the frame it is due on.
static PENDING: Mutex<VecDeque<(u64, Event)>> = Mutex::new(VecDeque::new());

/// How many frames lie between two looks at the window's size and the focus.
const LOOK_EVERY: u64 = 15;
/// AppKit's event types the real mouse and keyboard make (buttons, moves, drags, keys, the wheel).
const REAL_INPUT: [usize; 14] = [1, 2, 3, 4, 5, 6, 7, 10, 11, 12, 22, 25, 26, 27];
/// AppKit's event types of a mouse that moves (moved, and dragged with each button).
const REAL_MOTION: [usize; 4] = [5, 6, 7, 27];

thread_local! {
    /// What `isActive` answers while the game is told about the focus (None: what AppKit says).
    static FORCED: Cell<Option<bool>> = const { Cell::new(None) };
}

/// Frames seen so far.
pub fn frame() -> u64 {
    FRAME.load(Ordering::Relaxed)
}

/// The size of the game's own measure of its window (0, 0 before there is one).
pub fn window_size() -> (i32, i32) {
    (WIDTH.load(Ordering::Relaxed), HEIGHT.load(Ordering::Relaxed))
}

/// Whether the game is told it has the focus whatever window is in front.
pub fn keeps_focus() -> bool {
    KEEP_FOCUS.load(Ordering::Relaxed)
}

/// Whether the game really is the application in front: asked of AppKit itself on the main thread, else as it said at
/// the last look.
pub fn really_in_front() -> bool {
    let original = ORIG_IS_ACTIVE.load(Ordering::Acquire);
    // SAFETY: the original `isActive` takes the application and its selector alone, and AppKit is asked on its own thread.
    unsafe {
        if original != 0 && libc::pthread_main_np() != 0 {
            let app = objc::send(objc::class(c"NSApplication"), c"sharedApplication") as Id;
            return std::mem::transmute::<usize, IsActive>(original)(app, objc::sel(c"isActive"));
        }
    }
    REAL_FOCUS.load(Ordering::Relaxed)
}

/// Whether the bot's mouse stands in for the real one: the bot drives it, or the game is not really in front.
pub fn mouse_is_the_bots() -> bool {
    MOUSE_OVERRIDE.load(Ordering::Relaxed) || !REAL_FOCUS.load(Ordering::Relaxed)
}

/// Where the bot's mouse is on the desktop (None while the player has the mouse).
pub fn bot_mouse_on_desktop() -> Option<Point> {
    MOUSE_OVERRIDE.load(Ordering::Relaxed).then(|| Point { x: f64::from_bits(DESKTOP[0].load(Ordering::Relaxed)), y: f64::from_bits(DESKTOP[1].load(Ordering::Relaxed)) })
}

/// Puts the bridge in front of AppKit's event polling and of its answer to "is this application in front" (once, as
/// the game starts).
pub fn install() {
    // SAFETY: each replacement has its method's own signature, and the original is kept before a call can come.
    unsafe {
        let app = objc::class(c"NSApplication");
        let polled = objc::replace(app, c"nextEventMatchingMask:untilDate:inMode:dequeue:", hook_next_event as *const () as Imp);
        ORIG_NEXT_EVENT.store(polled as usize, Ordering::Release);
        let active = objc::replace(app, c"isActive", hook_is_active as *const () as Imp);
        ORIG_IS_ACTIVE.store(active as usize, Ordering::Release);
        crate::log!("window: event polling {}hooked", if polled.is_null() { "not " } else { "" });
    }
    super::front::install();
}

/// Hook: the game polls AppKit for an event: the bot's due events are handed to the view first.
unsafe extern "C" fn hook_next_event(app: Id, cmd: Sel, mask: usize, until: Id, mode: Id, dequeue: bool) -> Id {
    let original: NextEvent = std::mem::transmute(ORIG_NEXT_EVENT.load(Ordering::Acquire));
    if !dequeue {
        return original(app, cmd, mask, until, mode, dequeue);
    }
    crate::guard("poll", (), || on_poll(app));
    loop {
        let event = original(app, cmd, mask, until, mode, dequeue);
        if event.is_null() {
            NEW_FRAME.store(true, Ordering::Release);
            return event;
        }
        if !drop_real(objc::send(event, c"type")) {
            return event;
        }
    }
}

/// Whether a real event of AppKit's type `kind` is kept from the game (real input in exclusive mode; the real
/// mouse's moves while the bot drives the mouse).
fn drop_real(kind: usize) -> bool {
    (EXCLUSIVE.load(Ordering::Relaxed) && REAL_INPUT.contains(&kind)) || (MOUSE_OVERRIDE.load(Ordering::Relaxed) && REAL_MOTION.contains(&kind))
}

/// What a poll does before AppKit is asked: a new frame's count, jobs and look at the window, then the bot's events.
///
/// # Safety
/// Must run on the main thread, inside the game's loop (which keeps an autorelease pool a frame).
unsafe fn on_poll(app: Id) {
    if NEW_FRAME.swap(false, Ordering::AcqRel) {
        crate::speed::wait_for_its_turn();
        let frame = FRAME.fetch_add(1, Ordering::Relaxed) + 1;
        if frame == 1 {
            first_frame();
        }
        if frame % LOOK_EVERY == 1 {
            if let Some(view) = game_view(app) {
                measure(view);
            }
            tell_focus(app);
        }
        crate::jobs::MAIN.run_all();
    }
    while let Some(event) = take_due() {
        match game_view(app) {
            Some(view) => deliver(view, &event),
            None => crate::log!("window: no view of the game's to hand {event:?}"),
        }
    }
    let waiting = PENDING.lock().map_or(true, |q| !q.is_empty());
    let since = frame().saturating_sub(MOUSE_USED.load(Ordering::Relaxed));
    if MOUSE_OVERRIDE.load(Ordering::Relaxed) && hands_back(REAL_FOCUS.load(Ordering::Relaxed), waiting, MOUSE_BUTTONS.load(Ordering::Relaxed), since) {
        MOUSE_OVERRIDE.store(false, Ordering::Relaxed);
    }
}

/// What is done once, on the main thread, as the game's loop begins: the game's own focus handler is replaced, and
/// the system is told the game is not to be slowed down while it is not in front.
unsafe fn first_frame() {
    let focus = objc::replace(objc::class(c"AppDelegate"), c"aWindowFocus:", hook_window_focus as *const () as Imp);
    ORIG_WINDOW_FOCUS.store(focus as usize, Ordering::Release);
    /// `NSActivityUserInitiated | NSActivityLatencyCritical`: no App Nap, no timer coalescing, no sleep.
    const ACTIVITY: usize = 0x00ff_ffff | 0xff_0000_0000;
    let info = objc::send(objc::class(c"NSProcessInfo"), c"processInfo") as Id;
    let activity = objc::send2(info, c"beginActivityWithOptions:reason:", ACTIVITY, objc::string(c"bg3bot plays the game") as usize) as Id;
    // (Kept for the life of the process: the activity ends when its token goes.)
    objc::send(activity, c"retain");
    crate::log!("window: the game's loop runs (focus handler {}hooked)", if focus.is_null() { "not " } else { "" });
}

/// Hook: AppKit is asked whether this application is in front: yes or no as the bridge says while it tells the game
/// about the focus, else AppKit's own answer.
unsafe extern "C" fn hook_is_active(app: Id, cmd: Sel) -> bool {
    if let Some(forced) = FORCED.with(Cell::get) {
        return forced;
    }
    let original: IsActive = std::mem::transmute(ORIG_IS_ACTIVE.load(Ordering::Acquire));
    original(app, cmd)
}

/// Hook: a window of the game's gained or lost the focus: the game is told what the bridge wants it to believe.
unsafe extern "C" fn hook_window_focus(_delegate: Id, _cmd: Sel, _note: Id) {
    let app = objc::send(objc::class(c"NSApplication"), c"sharedApplication") as Id;
    crate::guard("focus", (), || tell_focus(app));
}

/// Tells the game whether it has the focus, when that differs from what it was told last: that it has, always,
/// while keeping focus; else what AppKit says.
///
/// # Safety
/// Must run on the main thread.
unsafe fn tell_focus(app: Id) {
    let original = ORIG_WINDOW_FOCUS.load(Ordering::Acquire);
    let real = objc::flag(app, c"isActive");
    if REAL_FOCUS.swap(real, Ordering::Relaxed) != real {
        crate::log!("window: the game is {} in front", if real { "now" } else { "no longer" });
    }
    let wanted = real || KEEP_FOCUS.load(Ordering::Relaxed);
    if original == 0 || TOLD.load(Ordering::Relaxed) == u8::from(wanted) + 1 {
        return;
    }
    let delegate = objc::send(app, c"delegate") as Id;
    // (The handler does nothing before the game has started: asked again at the next look.)
    let started = !delegate.is_null() && objc::ivar_offset(delegate, c"appStarted").is_some_and(|at| *((delegate as usize + at) as *const u8) != 0);
    if !started {
        return;
    }
    FORCED.with(|f| f.set(Some(wanted)));
    std::mem::transmute::<usize, WindowFocus>(original)(delegate, objc::sel(c"aWindowFocus:"), std::ptr::null_mut());
    FORCED.with(|f| f.set(None));
    TOLD.store(u8::from(wanted) + 1, Ordering::Relaxed);
}

/// The game's view: the `LSMTLView` of one of the application's windows (at most three views deep).
///
/// # Safety
/// Must run on the main thread.
unsafe fn game_view(app: Id) -> Option<Id> {
    /// The view at or below `view` that is the game's.
    unsafe fn within(view: Id, depth: u32) -> Option<Id> {
        if view.is_null() {
            return None;
        }
        if objc::is_a(view, c"LSMTLView") {
            return Some(view);
        }
        if depth == 0 {
            return None;
        }
        let below = objc::send(view, c"subviews") as Id;
        (0..objc::send(below, c"count")).find_map(|i| within(objc::send1(below, c"objectAtIndex:", i) as Id, depth - 1))
    }
    let windows = objc::send(app, c"windows") as Id;
    (0..objc::send(windows, c"count")).find_map(|i| within(objc::send(objc::send1(windows, c"objectAtIndex:", i) as Id, c"contentView") as Id, 3))
}

/// How the game's view measures the mouse.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Measure {
    /// the view's size in points
    size: (f64, f64),
    /// the size the game takes its window to have (0, 0: the view's own)
    fake: (u32, u32),
}

impl Measure {
    /// The size of the game's own measure.
    fn game_size(&self) -> (i32, i32) {
        match self.fake {
            (0, _) => (self.size.0.round() as i32, self.size.1.round() as i32),
            (w, h) => (w as i32, h as i32),
        }
    }

    /// The point of the window (from its bottom left corner, as AppKit counts) the view takes for `[x, y]` of the
    /// game's measure: what `-[LSMTLView mouseMoved:]` works back from.
    fn in_window(&self, [x, y]: [i32; 2]) -> Point {
        match self.fake {
            (0, _) => Point { x: f64::from(x), y: self.size.1 - f64::from(y) },
            (w, h) => Point { x: f64::from(x) * self.size.0 / f64::from(w), y: self.size.1 - f64::from(y) * self.size.1 / f64::from(h.max(1)) },
        }
    }
}

/// Reads the view's measure, and keeps the game's size for the bot.
///
/// # Safety
/// `view` must be the game's live view; must run on the main thread.
unsafe fn measure(view: Id) -> Measure {
    let frame = objc::rect(view, c"frame");
    let ivar = |name| objc::ivar_offset(view, name).map_or(0, |at| *((view as usize + at) as *const u32));
    let m = Measure { size: (frame.width, frame.height), fake: (ivar(c"fakeWidth"), ivar(c"fakeHeight")) };
    let (w, h) = m.game_size();
    if WIDTH.swap(w, Ordering::Relaxed) != w || HEIGHT.swap(h, Ordering::Relaxed) != h {
        crate::log!("window: {w}x{h} to the game, {:.0}x{:.0} points on screen", frame.width, frame.height);
    }
    m
}

/// The next bot event due now.
fn take_due() -> Option<Event> {
    let now = frame();
    let mut queue = PENDING.lock().ok()?;
    match queue.front() {
        Some((due, _)) if *due <= now => queue.pop_front().map(|(_, event)| event),
        _ => None,
    }
}

/// Hands the game's view one of the bot's events, as the event the keyboard or the mouse would have made.
///
/// # Safety
/// `view` must be the game's live view; must run on the main thread inside an autorelease pool.
unsafe fn deliver(view: Id, event: &Event) {
    let window = objc::send(view, c"window") as Id;
    let number = objc::send(window, c"windowNumber") as isize;
    let time = objc::double(objc::send(objc::class(c"NSProcessInfo"), c"processInfo") as Id, c"systemUptime");
    let held = MODIFIERS.load(Ordering::Relaxed);
    let m = measure(view);
    if matches!(event, Event::Move(_) | Event::Button { .. }) {
        MOUSE_USED.store(frame(), Ordering::Relaxed);
    }
    let mouse = m.in_window([MOUSE_X.load(Ordering::Relaxed), MOUSE_Y.load(Ordering::Relaxed)]);
    match event {
        Event::Move(to) => {
            MOUSE_OVERRIDE.store(true, Ordering::Relaxed);
            MOUSE_X.store(to[0], Ordering::Relaxed);
            MOUSE_Y.store(to[1], Ordering::Relaxed);
            let at = m.in_window(*to);
            on_desktop(window, at);
            // (A move with the left button held is a drag, which the view takes as it takes a move.)
            let dragged = MOUSE_BUTTONS.load(Ordering::Relaxed) & 1 != 0;
            let moved = objc::mouse_event(if dragged { 6 } else { 5 }, at, held, time, number, 0, if dragged { 1.0 } else { 0.0 });
            objc::send1(view, if dragged { c"mouseDragged:" } else { c"mouseMoved:" }, moved as usize);
        }
        Event::Button { which, down, clicks } => {
            let bit = 1u32 << which.saturating_sub(1);
            if *down {
                MOUSE_BUTTONS.fetch_or(bit, Ordering::Relaxed);
            } else {
                MOUSE_BUTTONS.fetch_and(!bit, Ordering::Relaxed);
            }
            let (kind, handler) = match (*which == 3, *down) {
                (false, true) => (1, c"mouseDown:"),
                (false, false) => (2, c"mouseUp:"),
                (true, true) => (3, c"rightMouseDown:"),
                (true, false) => (4, c"rightMouseUp:"),
            };
            let pressed = objc::mouse_event(kind, mouse, held, time, number, isize::from(*clicks), if *down { 1.0 } else { 0.0 });
            objc::send1(view, handler, pressed as usize);
        }
        Event::Wheel(lines) => {
            /// `kCGScrollEventUnitLine`.
            const LINES: u32 = 1;
            let turned = super::cursor::CGEventCreateScrollWheelEvent2(std::ptr::null_mut(), LINES, 1, *lines, 0, 0);
            if !turned.is_null() {
                let scrolled = objc::send1(objc::class(c"NSEvent"), c"eventWithCGEvent:", turned as usize);
                objc::send1(view, c"scrollWheel:", scrolled);
                super::cursor::CFRelease(turned);
            }
        }
        Event::Key { code, down, characters, plain } => {
            let (Ok(characters), Ok(plain)) = (std::ffi::CString::new(characters.as_str()), std::ffi::CString::new(plain.as_str())) else { return };
            let key = objc::key_event(if *down { 10 } else { 11 }, held, time, number, objc::string(&characters), objc::string(&plain), *code);
            objc::send1(view, if *down { c"keyDown:" } else { c"keyUp:" }, key as usize);
        }
        Event::Modifier { code, flag, down } => {
            let held = if *down { held | flag } else { held & !flag };
            MODIFIERS.store(held, Ordering::Relaxed);
            let changed = objc::key_event(12, held, time, number, objc::string(c""), objc::string(c""), *code);
            objc::send1(view, c"flagsChanged:", changed as usize);
        }
        Event::Text(text) => {
            let Ok(text) = std::ffi::CString::new(text.as_str()) else { return };
            let typed = objc::key_event(10, 0, time, number, objc::string(&text), objc::string(&text), keys::NO_KEY);
            objc::send1(view, c"keyDown:", typed as usize);
        }
    }
}

/// Keeps where on the desktop the point `at` of `window` is, in points from the desktop's top left corner (as Core
/// Graphics counts): what the game is answered when it asks the system where the mouse is.
///
/// # Safety
/// `window` must be a live window; must run on the main thread.
unsafe fn on_desktop(window: Id, at: Point) {
    let frame: Rect = objc::rect(window, c"frame");
    let screens = objc::send(objc::class(c"NSScreen"), c"screens") as Id;
    // (AppKit counts up from the bottom of the first screen, Core Graphics down from its top.)
    let first = if objc::send(screens, c"count") == 0 { Rect::default() } else { objc::rect(objc::send1(screens, c"objectAtIndex:", 0) as Id, c"frame") };
    DESKTOP[0].store((frame.origin.x + at.x).to_bits(), Ordering::Relaxed);
    DESKTOP[1].store((first.height - (frame.origin.y + at.y)).to_bits(), Ordering::Relaxed);
}

/// Queues the bot's inputs, starting next frame; answers the frame the last one is due on.
pub fn send(inputs: &[Input]) -> Result<u64, String> {
    let mut at = frame() + 1;
    let mut out = Vec::new();
    for input in inputs {
        if *input == Input::ReleaseMouse {
            MOUSE_OVERRIDE.store(false, Ordering::Relaxed);
        }
        at = keys::schedule(input, at, &mut out)?;
    }
    if let Ok(mut queue) = PENDING.lock() {
        queue.extend(out);
    }
    Ok(at)
}

/// Sets the focus and input modes.
pub fn configure(keep_focus: Option<bool>, exclusive: Option<bool>) {
    if let Some(keep) = keep_focus {
        // (The game is told at the main thread's next look at the focus.)
        KEEP_FOCUS.store(keep, Ordering::Relaxed);
    }
    if let Some(e) = exclusive {
        EXCLUSIVE.store(e, Ordering::Relaxed);
    }
}

/// The bot's mouse (whether it drives it, and where) and how many events wait.
pub fn status() -> serde_json::Value {
    let waiting = PENDING.lock().map(|q| q.len()).unwrap_or(0);
    serde_json::json!({
        "frame": frame(),
        "window": window_size(),
        "mouse": [MOUSE_X.load(Ordering::Relaxed), MOUSE_Y.load(Ordering::Relaxed)],
        "bot_mouse": MOUSE_OVERRIDE.load(Ordering::Relaxed),
        "keep_focus": KEEP_FOCUS.load(Ordering::Relaxed),
        "focused": REAL_FOCUS.load(Ordering::Relaxed),
        "exclusive": EXCLUSIVE.load(Ordering::Relaxed),
        "waiting": waiting,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_of_the_game_s_measure_is_the_window_s_point_the_view_works_back_from() {
        // The view's own arithmetic (`-[LSMTLView mouseMoved:]`): x / width * fakeWidth, (height - y) / height * fakeHeight.
        let m = Measure { size: (1728.0, 1117.0), fake: (3456, 2234) };
        assert_eq!(m.game_size(), (3456, 2234));
        let at = m.in_window([864, 1117]);
        assert_eq!((at.x, at.y), (432.0, 558.5));
        assert_eq!((at.x / m.size.0 * 3456.0, (m.size.1 - at.y) / m.size.1 * 2234.0), (864.0, 1117.0));
        // Without a size of the game's own, the view's points are the measure, counted from the top.
        let plain = Measure { size: (1280.0, 800.0), fake: (0, 0) };
        assert_eq!(plain.game_size(), (1280, 800));
        assert_eq!(plain.in_window([10, 20]), Point { x: 10.0, y: 780.0 });
    }

    #[test]
    fn real_input_is_dropped_only_when_asked() {
        assert!(!drop_real(10) && !drop_real(5), "the player's keys and mouse reach the game");
        EXCLUSIVE.store(true, Ordering::Relaxed);
        assert!(drop_real(10) && drop_real(1) && drop_real(22) && !drop_real(13), "but not in exclusive mode (other events still do)");
        EXCLUSIVE.store(false, Ordering::Relaxed);
    }

    #[test]
    fn inputs_wait_for_their_frame() {
        let due = send(&[Input::Key("escape".into()), Input::Wait(3)]).unwrap();
        assert_eq!(due, frame() + 1 + 3 + 3);
        assert_eq!(status()["waiting"], 2);
        assert_eq!(take_due(), None, "not before the next frame");
        assert!(send(&[Input::Key("nope".into())]).is_err());
        PENDING.lock().unwrap().clear();
    }
}
