//! The real cursor, which the game moves and asks about through Core Graphics.
//!
//! The game puts the real cursor where it wants it (`CGWarpMouseCursorPosition`, `CGDisplayMoveCursorToPoint`: a
//! captured cursor kept inside the window), posts mouse events of its own (`CGEventPost`) and asks the system where
//! the mouse is (`CGEventGetLocation`). While the bot drives the mouse, or the game is not really the application
//! in front, none of that may reach the desktop the player is working on: the cursor is left where it is, nothing
//! is posted, and the mouse's place is the bot's. These stand in front of the game's own imports
//! ([`super::macho::rebind`]).

use std::ffi::c_void;

use super::objc::Point;
use super::window;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    /// Moves the cursor to a point of the desktop.
    fn CGWarpMouseCursorPosition(to: Point) -> i32;
    /// Moves the cursor to a point of a display.
    fn CGDisplayMoveCursorToPoint(display: u32, to: Point) -> i32;
    /// Posts an event as if a device had made it.
    fn CGEventPost(tap: u32, event: *mut c_void);
    /// Where the mouse was when an event was made.
    fn CGEventGetLocation(event: *mut c_void) -> Point;
    /// A turn of the wheel, as an event (released by the caller).
    pub fn CGEventCreateScrollWheelEvent2(source: *mut c_void, units: u32, wheels: u32, wheel1: i32, wheel2: i32, wheel3: i32) -> *mut c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    /// Gives up a reference to a Core Foundation object.
    pub fn CFRelease(object: *mut c_void);
}

/// Hook: `CGWarpMouseCursorPosition`: the real cursor stays where it is while the mouse is the bot's.
///
/// # Safety
/// Called by the game with the function's own arguments.
pub unsafe extern "C" fn hook_warp(to: Point) -> i32 {
    if window::mouse_is_the_bots() {
        return 0;
    }
    CGWarpMouseCursorPosition(to)
}

/// Hook: `CGDisplayMoveCursorToPoint`: the real cursor stays where it is while the mouse is the bot's.
///
/// # Safety
/// Called by the game with the function's own arguments.
pub unsafe extern "C" fn hook_move_cursor(display: u32, to: Point) -> i32 {
    if window::mouse_is_the_bots() {
        return 0;
    }
    CGDisplayMoveCursorToPoint(display, to)
}

/// Hook: `CGEventPost`: the game posts no events to the desktop while the mouse is the bot's.
///
/// # Safety
/// Called by the game with the function's own arguments.
pub unsafe extern "C" fn hook_post(tap: u32, event: *mut c_void) {
    if !window::mouse_is_the_bots() {
        CGEventPost(tap, event);
    }
}

/// Hook: `CGEventGetLocation`: where the mouse is, which is where the bot put it while it drives the mouse.
///
/// # Safety
/// Called by the game with the function's own arguments.
pub unsafe extern "C" fn hook_location(event: *mut c_void) -> Point {
    match window::bot_mouse_on_desktop() {
        Some(at) => at,
        None => CGEventGetLocation(event),
    }
}
