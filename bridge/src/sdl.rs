//! The window and input, through `libSDL2.so`.
//!
//! The game polls its input with `SDL_PollEvent` once a frame (until it answers 0) and reads the mouse with
//! `SDL_GetGlobalMouseState`. The bridge defines both: the bot's inputs ([`Input`]) become SDL events handed out
//! first, a few frames apart so the game sees a hover before a press, and while the bot drives the mouse the
//! mouse state is the bot's. The game's main thread passing through `SDL_PollEvent` is also where the bridge runs
//! the jobs that must run on the main thread ([`crate::jobs::MAIN`]).
//!
//! With "keep focus" on (the default), the game is never told it lost the focus, so it plays on while another
//! window is in front.

use std::collections::VecDeque;
use std::ffi::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;

use serde::Deserialize;

/// `SDL_WINDOWEVENT`.
const WINDOWEVENT: u32 = 0x200;
/// `SDL_KEYDOWN`.
const KEYDOWN: u32 = 0x300;
/// `SDL_KEYUP`.
const KEYUP: u32 = 0x301;
/// `SDL_TEXTINPUT`.
const TEXTINPUT: u32 = 0x303;
/// `SDL_MOUSEMOTION`.
const MOUSEMOTION: u32 = 0x400;
/// `SDL_MOUSEBUTTONDOWN`.
const MOUSEBUTTONDOWN: u32 = 0x401;
/// `SDL_MOUSEBUTTONUP`.
const MOUSEBUTTONUP: u32 = 0x402;
/// `SDL_MOUSEWHEEL`.
const MOUSEWHEEL: u32 = 0x403;
/// `SDL_WINDOWEVENT_FOCUS_LOST`.
const WINDOWEVENT_FOCUS_LOST: u8 = 13;
/// `SDL_WINDOWEVENT_LEAVE` (the mouse left the window).
const WINDOWEVENT_LEAVE: u8 = 11;
/// `SDL_WINDOWEVENT_FOCUS_GAINED`.
const WINDOWEVENT_FOCUS_GAINED: u8 = 12;
/// `SDL_WINDOW_INPUT_FOCUS | SDL_WINDOW_MOUSE_FOCUS`.
const FOCUS_FLAGS: u32 = 0x200 | 0x400;

/// An `SDL_Event`: a 56-byte union, written field by field at SDL2's offsets.
#[repr(C, align(8))]
#[derive(Clone, Copy)]
pub struct SdlEvent {
    /// the union's bytes
    pub bytes: [u8; 56],
}

impl SdlEvent {
    /// An event of `kind` with every field zero.
    fn new(kind: u32) -> Self {
        let mut e = SdlEvent { bytes: [0; 56] };
        e.put_u32(0, kind);
        e.put_u32(4, ticks());
        e
    }
    /// Writes a `u32` at `at`.
    fn put_u32(&mut self, at: usize, v: u32) {
        self.bytes[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    /// Writes an `i32` at `at`.
    fn put_i32(&mut self, at: usize, v: i32) {
        self.bytes[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    /// Reads the `u32` at `at`.
    fn u32_at(&self, at: usize) -> u32 {
        u32::from_le_bytes([self.bytes[at], self.bytes[at + 1], self.bytes[at + 2], self.bytes[at + 3]])
    }
    /// The event's type.
    pub fn kind(&self) -> u32 {
        self.u32_at(0)
    }
}

/// The game's window (0 until it is created).
static WINDOW: AtomicUsize = AtomicUsize::new(0);
/// The game window's SDL id.
static WINDOW_ID: AtomicU32 = AtomicU32::new(0);
/// Frames seen (each time the game's polling ran dry).
static FRAME: AtomicU64 = AtomicU64::new(0);
/// Set after the polling ran dry: the next poll starts a new frame.
static NEW_FRAME: AtomicBool = AtomicBool::new(true);
/// Never tell the game it lost the focus.
static KEEP_FOCUS: AtomicBool = AtomicBool::new(true);
/// Whether the game's window really has the keyboard focus (as the desktop said last).
static REAL_FOCUS: AtomicBool = AtomicBool::new(true);
/// Drop the real mouse and keyboard (the bot's inputs only).
static EXCLUSIVE: AtomicBool = AtomicBool::new(false);
/// The bot drives the mouse.
static MOUSE_OVERRIDE: AtomicBool = AtomicBool::new(false);
/// The bot's mouse position in the window.
static MOUSE_X: AtomicI32 = AtomicI32::new(0);
/// The bot's mouse position in the window.
static MOUSE_Y: AtomicI32 = AtomicI32::new(0);
/// The bot's mouse buttons held (SDL's button mask).
static MOUSE_BUTTONS: AtomicU32 = AtomicU32::new(0);
/// Events waiting to be handed to the game, each with the frame it is due on.
static PENDING: Mutex<VecDeque<(u64, SdlEvent)>> = Mutex::new(VecDeque::new());

/// A real SDL function, found once (0 when missing).
macro_rules! sdl_real {
    ($name:literal, $next:expr) => {{
        static REAL: AtomicUsize = AtomicUsize::new(0);
        let mut p = REAL.load(Ordering::Relaxed);
        if p == 0 {
            let handle = if $next { libc::RTLD_NEXT } else { libc::RTLD_DEFAULT };
            // SAFETY: dlsym only looks the name up.
            p = unsafe { libc::dlsym(handle, concat!($name, "\0").as_ptr() as *const c_char) } as usize;
            REAL.store(p, Ordering::Relaxed);
        }
        p
    }};
}

/// `SDL_GetTicks()`, for event timestamps (0 when SDL is not loaded).
fn ticks() -> u32 {
    let p = sdl_real!("SDL_GetTicks", false);
    if p == 0 {
        return 0;
    }
    // SAFETY: SDL_GetTicks takes nothing and returns a Uint32.
    unsafe { std::mem::transmute::<usize, unsafe extern "C" fn() -> u32>(p)() }
}

/// The window's position on the desktop (0, 0 without a window).
fn window_position() -> (i32, i32) {
    let (w, p) = (WINDOW.load(Ordering::Relaxed), sdl_real!("SDL_GetWindowPosition", false));
    if w == 0 || p == 0 {
        return (0, 0);
    }
    let (mut x, mut y) = (0, 0);
    // SAFETY: SDL_GetWindowPosition(SDL_Window*, int*, int*) with the game's live window.
    unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int)>(p)(w as *mut c_void, &mut x, &mut y) };
    (x, y)
}

/// The window's size (0, 0 without a window).
pub fn window_size() -> (i32, i32) {
    let (w, p) = (WINDOW.load(Ordering::Relaxed), sdl_real!("SDL_GetWindowSize", false));
    if w == 0 || p == 0 {
        return (0, 0);
    }
    let (mut x, mut y) = (0, 0);
    // SAFETY: SDL_GetWindowSize(SDL_Window*, int*, int*) with the game's live window.
    unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int)>(p)(w as *mut c_void, &mut x, &mut y) };
    (x, y)
}

/// Frames seen so far.
pub fn frame() -> u64 {
    FRAME.load(Ordering::Relaxed)
}

/// Hook: the game creates its window (`SDL_CreateWindow`).
///
/// # Safety
/// Called by the game with SDL_CreateWindow's arguments.
#[no_mangle]
pub unsafe extern "C" fn SDL_CreateWindow(title: *const c_char, x: c_int, y: c_int, w: c_int, h: c_int, flags: u32) -> *mut c_void {
    crate::start();
    let real = sdl_real!("SDL_CreateWindow", true);
    if real == 0 {
        return std::ptr::null_mut();
    }
    let f: unsafe extern "C" fn(*const c_char, c_int, c_int, c_int, c_int, u32) -> *mut c_void = std::mem::transmute(real);
    let win = f(title, x, y, w, h, flags);
    if !win.is_null() {
        WINDOW.store(win as usize, Ordering::Relaxed);
        let id = sdl_real!("SDL_GetWindowID", false);
        if id != 0 {
            let g: unsafe extern "C" fn(*mut c_void) -> u32 = std::mem::transmute(id);
            WINDOW_ID.store(g(win), Ordering::Relaxed);
        }
        crate::log!("sdl: window {w}x{h} flags {flags:#x} id {}", WINDOW_ID.load(Ordering::Relaxed));
    }
    win
}

/// Hook: the game polls input (`SDL_PollEvent`): the bot's events first, then the real ones.
///
/// # Safety
/// Called by the game with a valid event buffer or null.
#[no_mangle]
pub unsafe extern "C" fn SDL_PollEvent(event: *mut SdlEvent) -> c_int {
    crate::start();
    if NEW_FRAME.swap(false, Ordering::AcqRel) {
        FRAME.fetch_add(1, Ordering::Relaxed);
        crate::jobs::MAIN.run_all();
    }
    if let Some(ev) = take_due(event.is_null()) {
        if let Some(out) = event.as_mut() {
            *out = ev;
        }
        return 1;
    }
    let real = sdl_real!("SDL_PollEvent", true);
    if real == 0 {
        NEW_FRAME.store(true, Ordering::Release);
        return 0;
    }
    let f: unsafe extern "C" fn(*mut SdlEvent) -> c_int = std::mem::transmute(real);
    loop {
        let r = f(event);
        if r == 0 {
            NEW_FRAME.store(true, Ordering::Release);
            return 0;
        }
        match event.as_ref() {
            Some(ev) if drop_real(ev) => continue,
            _ => return r,
        }
    }
}

/// Whether a real event is kept from the game (focus lost while keeping focus; real input in exclusive mode).
fn drop_real(ev: &SdlEvent) -> bool {
    let kind = ev.kind();
    if kind == WINDOWEVENT {
        match ev.bytes[12] {
            WINDOWEVENT_FOCUS_GAINED => REAL_FOCUS.store(true, Ordering::Relaxed),
            WINDOWEVENT_FOCUS_LOST => REAL_FOCUS.store(false, Ordering::Relaxed),
            _ => {}
        }
    }
    if kind == WINDOWEVENT && KEEP_FOCUS.load(Ordering::Relaxed) && matches!(ev.bytes[12], WINDOWEVENT_FOCUS_LOST | WINDOWEVENT_LEAVE) {
        return true;
    }
    EXCLUSIVE.load(Ordering::Relaxed) && (KEYDOWN..=MOUSEWHEEL).contains(&kind)
}

/// The next bot event due now (left queued when only peeking).
fn take_due(peek: bool) -> Option<SdlEvent> {
    let now = frame();
    let mut q = PENDING.lock().ok()?;
    match q.front() {
        Some((due, ev)) if *due <= now => {
            let mut ev = *ev;
            if !peek {
                q.pop_front();
                track(&ev);
                // Stamped when handed out, like a real event; a motion carries the buttons held at that moment.
                ev.put_u32(4, ticks());
                if ev.kind() == MOUSEMOTION {
                    ev.put_u32(16, MOUSE_BUTTONS.load(Ordering::Relaxed));
                }
            }
            Some(ev)
        }
        _ => None,
    }
}

/// Follows the bot's mouse as its events are handed out.
fn track(ev: &SdlEvent) {
    match ev.kind() {
        MOUSEMOTION => {
            MOUSE_X.store(ev.u32_at(20) as i32, Ordering::Relaxed);
            MOUSE_Y.store(ev.u32_at(24) as i32, Ordering::Relaxed);
        }
        MOUSEBUTTONDOWN => {
            MOUSE_BUTTONS.fetch_or(1 << (ev.bytes[16].saturating_sub(1)), Ordering::Relaxed);
        }
        MOUSEBUTTONUP => {
            MOUSE_BUTTONS.fetch_and(!(1 << (ev.bytes[16].saturating_sub(1))), Ordering::Relaxed);
        }
        _ => {}
    }
}

/// Hook: the mouse's position on the desktop and its buttons (`SDL_GetGlobalMouseState`).
///
/// # Safety
/// Called by the game with valid out-pointers or nulls.
#[no_mangle]
pub unsafe extern "C" fn SDL_GetGlobalMouseState(x: *mut c_int, y: *mut c_int) -> u32 {
    if MOUSE_OVERRIDE.load(Ordering::Relaxed) {
        let (wx, wy) = window_position();
        if let Some(x) = x.as_mut() {
            *x = wx + MOUSE_X.load(Ordering::Relaxed);
        }
        if let Some(y) = y.as_mut() {
            *y = wy + MOUSE_Y.load(Ordering::Relaxed);
        }
        return MOUSE_BUTTONS.load(Ordering::Relaxed);
    }
    let real = sdl_real!("SDL_GetGlobalMouseState", true);
    if real == 0 {
        return 0;
    }
    let f: unsafe extern "C" fn(*mut c_int, *mut c_int) -> u32 = std::mem::transmute(real);
    f(x, y)
}

/// Hook: the window with the mouse in it (`SDL_GetMouseFocus`): the game's, while the bot drives the mouse.
///
/// # Safety
/// Called by the game.
#[no_mangle]
pub unsafe extern "C" fn SDL_GetMouseFocus() -> *mut c_void {
    let w = WINDOW.load(Ordering::Relaxed);
    if w != 0 && (MOUSE_OVERRIDE.load(Ordering::Relaxed) || KEEP_FOCUS.load(Ordering::Relaxed)) {
        return w as *mut c_void;
    }
    let real = sdl_real!("SDL_GetMouseFocus", true);
    if real == 0 {
        return std::ptr::null_mut();
    }
    let f: unsafe extern "C" fn() -> *mut c_void = std::mem::transmute(real);
    f()
}

/// Hook: the window's flags (`SDL_GetWindowFlags`): always focused while keeping focus.
///
/// # Safety
/// Called by the game with one of its windows.
#[no_mangle]
pub unsafe extern "C" fn SDL_GetWindowFlags(window: *mut c_void) -> u32 {
    let real = sdl_real!("SDL_GetWindowFlags", true);
    let flags = if real == 0 {
        0
    } else {
        let f: unsafe extern "C" fn(*mut c_void) -> u32 = std::mem::transmute(real);
        f(window)
    };
    if KEEP_FOCUS.load(Ordering::Relaxed) && window as usize == WINDOW.load(Ordering::Relaxed) {
        flags | FOCUS_FLAGS
    } else {
        flags
    }
}

/// One input from the bot.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Input {
    /// press and release a key (`"escape"`, `"a"`, `"f5"`, `"ctrl+s"` ...)
    Key(String),
    /// hold a key down
    KeyDown(String),
    /// let a key go
    KeyUp(String),
    /// move the mouse to a point in the window
    Move([i32; 2]),
    /// move there and click the left button
    Click([i32; 2]),
    /// move there and click the right button
    RightClick([i32; 2]),
    /// move there and double-click the left button
    DoubleClick([i32; 2]),
    /// move there and press the left button (hold it)
    MouseDown([i32; 2]),
    /// move there and let the left button go
    MouseUp([i32; 2]),
    /// turn the wheel (positive: away from the player)
    Wheel(i32),
    /// type text
    Text(String),
    /// wait this many frames before the next input
    Wait(u32),
    /// hand the mouse back to the player
    ReleaseMouse,
}

/// Queues the bot's inputs, starting next frame; answers the frame the last one is due on.
pub fn send(inputs: &[Input]) -> Result<u64, String> {
    let mut at = frame() + 1;
    let mut out = Vec::new();
    for input in inputs {
        at = schedule(input, at, &mut out)?;
    }
    if let Ok(mut q) = PENDING.lock() {
        q.extend(out);
    }
    Ok(at)
}

/// Adds one input's events from frame `at`; answers the frame after them.
fn schedule(input: &Input, at: u64, out: &mut Vec<(u64, SdlEvent)>) -> Result<u64, String> {
    Ok(match input {
        Input::Key(k) => {
            let at = keys(k, true, at, out)?;
            keys(k, false, at + 2, out)? + 1
        }
        Input::KeyDown(k) => keys(k, true, at, out)? + 1,
        Input::KeyUp(k) => keys(k, false, at, out)? + 1,
        Input::Move(p) => {
            out.push((at, motion(*p)));
            at + 1
        }
        Input::Click(p) => click(*p, 1, 1, at, out),
        Input::RightClick(p) => click(*p, 3, 1, at, out),
        Input::DoubleClick(p) => {
            let at = click(*p, 1, 1, at, out);
            click(*p, 1, 2, at, out)
        }
        Input::MouseDown(p) | Input::MouseUp(p) => {
            out.push((at, motion(*p)));
            out.push((at + 1, button(*p, 1, 1, matches!(input, Input::MouseDown(_)))));
            at + 2
        }
        Input::Wheel(dy) => {
            let mut e = SdlEvent::new(MOUSEWHEEL);
            e.put_u32(8, WINDOW_ID.load(Ordering::Relaxed));
            e.put_i32(20, *dy);
            e.bytes[32..36].copy_from_slice(&(*dy as f32).to_le_bytes()[..]);
            e.put_i32(36, MOUSE_X.load(Ordering::Relaxed));
            e.put_i32(40, MOUSE_Y.load(Ordering::Relaxed));
            out.push((at, e));
            at + 1
        }
        Input::Text(t) => {
            let mut at = at;
            for chunk in t.as_bytes().chunks(30) {
                let mut e = SdlEvent::new(TEXTINPUT);
                e.put_u32(8, WINDOW_ID.load(Ordering::Relaxed));
                e.bytes[12..12 + chunk.len()].copy_from_slice(chunk);
                out.push((at, e));
                at += 1;
            }
            at
        }
        Input::Wait(n) => at + u64::from(*n),
        Input::ReleaseMouse => {
            MOUSE_OVERRIDE.store(false, Ordering::Relaxed);
            at
        }
    })
}

/// A mouse motion to `p` (the bot takes the mouse).
fn motion(p: [i32; 2]) -> SdlEvent {
    MOUSE_OVERRIDE.store(true, Ordering::Relaxed);
    let mut e = SdlEvent::new(MOUSEMOTION);
    e.put_u32(8, WINDOW_ID.load(Ordering::Relaxed));
    e.put_i32(20, p[0]);
    e.put_i32(24, p[1]);
    e.put_i32(28, p[0] - MOUSE_X.load(Ordering::Relaxed));
    e.put_i32(32, p[1] - MOUSE_Y.load(Ordering::Relaxed));
    e
}

/// A click of `which` button at `p`: move, then press two frames later, then release three frames after that.
fn click(p: [i32; 2], which: u8, clicks: u8, at: u64, out: &mut Vec<(u64, SdlEvent)>) -> u64 {
    out.push((at, motion(p)));
    out.push((at + 2, button(p, which, clicks, true)));
    out.push((at + 5, button(p, which, clicks, false)));
    at + 6
}

/// A press (`down`) or release of mouse button `which` at `p`.
fn button(p: [i32; 2], which: u8, clicks: u8, down: bool) -> SdlEvent {
    let mut e = SdlEvent::new(if down { MOUSEBUTTONDOWN } else { MOUSEBUTTONUP });
    e.put_u32(8, WINDOW_ID.load(Ordering::Relaxed));
    e.bytes[16] = which;
    e.bytes[17] = u8::from(down);
    e.bytes[18] = clicks;
    e.put_i32(20, p[0]);
    e.put_i32(24, p[1]);
    e
}

/// The key events for `combo` (`"ctrl+s"`: modifiers then the key, released in reverse) going down or up at `at`.
fn keys(combo: &str, down: bool, at: u64, out: &mut Vec<(u64, SdlEvent)>) -> Result<u64, String> {
    let parts: Vec<&str> = combo.split('+').collect();
    let mut codes = Vec::new();
    for p in &parts {
        codes.push(key_code(p).ok_or_else(|| format!("unknown key {p:?}"))?);
    }
    let mods = parts[..parts.len() - 1].iter().fold(0u16, |m, p| m | modifier(p));
    if !down {
        codes.reverse();
    }
    for (i, (scan, sym)) in codes.into_iter().enumerate() {
        let mut e = SdlEvent::new(if down { KEYDOWN } else { KEYUP });
        e.put_u32(8, WINDOW_ID.load(Ordering::Relaxed));
        e.bytes[12] = u8::from(down);
        e.put_u32(16, scan);
        e.put_u32(20, sym);
        e.bytes[24..26].copy_from_slice(&mods.to_le_bytes());
        out.push((at + i as u64, e));
    }
    Ok(at + parts.len() as u64 - 1)
}

/// SDL's modifier bit for a modifier key's name (0 for other keys).
fn modifier(name: &str) -> u16 {
    match name {
        "shift" | "lshift" => 0x0001,
        "ctrl" | "lctrl" => 0x0040,
        "alt" | "lalt" => 0x0100,
        _ => 0,
    }
}

/// A key's SDL scancode and keycode, from its name.
pub fn key_code(name: &str) -> Option<(u32, u32)> {
    /// SDL's flag on keycodes of keys without a character.
    const NOCHAR: u32 = 1 << 30;
    let name = name.to_ascii_lowercase();
    let b = name.as_bytes();
    if b.len() == 1 {
        let c = b[0];
        return match c {
            b'a'..=b'z' => Some((4 + u32::from(c - b'a'), u32::from(c))),
            b'1'..=b'9' => Some((30 + u32::from(c - b'1'), u32::from(c))),
            b'0' => Some((39, u32::from(c))),
            _ => None,
        };
    }
    if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=12).contains(n)) {
        return Some((57 + n, (57 + n) | NOCHAR));
    }
    let scan = match name.as_str() {
        "return" | "enter" => return Some((40, 13)),
        "escape" | "esc" => return Some((41, 27)),
        "backspace" => return Some((42, 8)),
        "tab" => return Some((43, 9)),
        "space" => return Some((44, 32)),
        "minus" => return Some((45, u32::from(b'-'))),
        "equals" => return Some((46, u32::from(b'='))),
        "delete" => return Some((76, 127)),
        "insert" => 73,
        "home" => 74,
        "pageup" => 75,
        "end" => 77,
        "pagedown" => 78,
        "right" => 79,
        "left" => 80,
        "down" => 81,
        "up" => 82,
        "ctrl" | "lctrl" => 224,
        "shift" | "lshift" => 225,
        "alt" | "lalt" => 226,
        "rctrl" => 228,
        "rshift" => 229,
        "ralt" => 230,
        _ => return None,
    };
    Some((scan, scan | NOCHAR))
}

/// Sets the focus and input modes.
pub fn configure(keep_focus: Option<bool>, exclusive: Option<bool>) {
    if let Some(k) = keep_focus {
        KEEP_FOCUS.store(k, Ordering::Relaxed);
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
    fn keys_have_sdl_codes() {
        assert_eq!(key_code("a"), Some((4, 97)));
        assert_eq!(key_code("1"), Some((30, 49)));
        assert_eq!(key_code("0"), Some((39, 48)));
        assert_eq!(key_code("Escape"), Some((41, 27)));
        assert_eq!(key_code("f5"), Some((62, 62 | 1 << 30)));
        assert_eq!(key_code("up"), Some((82, 82 | 1 << 30)));
        assert_eq!(key_code("nope"), None);
    }

    #[test]
    fn a_click_moves_then_presses_then_releases() {
        let mut out = Vec::new();
        let next = schedule(&Input::Click([10, 20]), 100, &mut out).unwrap();
        let kinds: Vec<(u64, u32)> = out.iter().map(|(f, e)| (*f, e.kind())).collect();
        assert_eq!(kinds, [(100, MOUSEMOTION), (102, MOUSEBUTTONDOWN), (105, MOUSEBUTTONUP)]);
        assert_eq!(next, 106);
        assert_eq!(out[1].1.u32_at(20), 10);
        assert_eq!(out[1].1.bytes[16], 1);
    }

    #[test]
    fn a_combo_presses_in_order_and_releases_in_reverse() {
        let mut out = Vec::new();
        let at = keys("ctrl+s", true, 5, &mut out).unwrap();
        keys("ctrl+s", false, at + 2, &mut out).unwrap();
        let seq: Vec<(u32, u32)> = out.iter().map(|(_, e)| (e.kind(), e.u32_at(16))).collect();
        assert_eq!(seq, [(KEYDOWN, 224), (KEYDOWN, 22), (KEYUP, 22), (KEYUP, 224)]);
        assert!(keys("ctrl+nope", true, 0, &mut Vec::new()).is_err());
    }

    #[test]
    fn inputs_read_from_json() {
        let v: Vec<Input> = serde_json::from_str(r#"[{"key":"escape"},{"click":[1,2]},{"wait":3},"release_mouse",{"mouse_down":[4,5]}]"#).unwrap();
        assert_eq!(v, [Input::Key("escape".into()), Input::Click([1, 2]), Input::Wait(3), Input::ReleaseMouse, Input::MouseDown([4, 5])]);
    }
}
