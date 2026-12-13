//! The little of the Objective-C runtime the bridge needs: classes and selectors by name, messages sent with the
//! argument types the receiver's method has, a method's implementation replaced, an instance variable read.
//!
//! A message is sent by calling `objc_msgSend` as a function of the method's own signature (receiver, selector, then
//! its arguments): each sender below spells one such signature out.

use std::ffi::{c_char, c_void, CStr};

/// An Objective-C object, or a class (nil: null).
pub type Id = *mut c_void;
/// A selector.
pub type Sel = *const c_void;
/// A method's implementation.
pub type Imp = *const c_void;

/// `NSPoint`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Point {
    /// x, in points from the left
    pub x: f64,
    /// y, in points from the bottom
    pub y: f64,
}

/// `NSRect`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    /// its lower left corner
    pub origin: Point,
    /// its width
    pub width: f64,
    /// its height
    pub height: f64,
}

#[link(name = "objc")]
extern "C" {
    /// The class named `name` (nil when there is none).
    fn objc_getClass(name: *const c_char) -> Id;
    /// The selector named `name`.
    fn sel_registerName(name: *const c_char) -> Sel;
    /// Sends a message: called as a function of the method's signature.
    fn objc_msgSend();
    /// Sends a message whose answer is a structure handed back in memory (x86-64 alone has one for it).
    #[cfg(target_arch = "x86_64")]
    fn objc_msgSend_stret();
    /// The method of `class` (or of a class it derives from) for `selector`.
    fn class_getInstanceMethod(class: Id, selector: Sel) -> *mut c_void;
    /// Replaces a method's implementation; answers the one it had.
    fn method_setImplementation(method: *mut c_void, implementation: Imp) -> Imp;
    /// The instance variable `name` of `class`.
    fn class_getInstanceVariable(class: Id, name: *const c_char) -> *mut c_void;
    /// Where an instance variable lies in its object.
    fn ivar_getOffset(ivar: *mut c_void) -> isize;
    /// The class of `object`.
    fn object_getClass(object: Id) -> Id;
}

// (The classes the bridge sends messages to live in AppKit, which the game has loaded; linking it here as well makes
// the tests' own process have them.)
#[link(name = "AppKit", kind = "framework")]
extern "C" {}

/// The class named `name` (nil when the process has none).
pub fn class(name: &CStr) -> Id {
    // SAFETY: a valid C string; the runtime only looks the name up.
    unsafe { objc_getClass(name.as_ptr()) }
}

/// The selector named `name`.
pub fn sel(name: &CStr) -> Sel {
    // SAFETY: a valid C string; the runtime registers or finds the name.
    unsafe { sel_registerName(name.as_ptr()) }
}

/// `objc_msgSend` as a function of type `F`.
///
/// # Safety
/// `F` must be the function pointer type of the method the message reaches.
unsafe fn sender<F: Copy>() -> F {
    let send = objc_msgSend as *const c_void;
    debug_assert_eq!(std::mem::size_of::<F>(), std::mem::size_of::<*const c_void>());
    std::mem::transmute_copy::<*const c_void, F>(&send)
}

/// Sends `selector` to `object`: no arguments, an object or a number for an answer.
///
/// # Safety
/// `object` must be nil or respond to `selector` with a method of that signature.
pub unsafe fn send(object: Id, selector: &CStr) -> usize {
    sender::<unsafe extern "C" fn(Id, Sel) -> usize>()(object, sel(selector))
}

/// Sends `selector` to `object` with one object or number.
///
/// # Safety
/// As for [`send`].
pub unsafe fn send1(object: Id, selector: &CStr, a: usize) -> usize {
    sender::<unsafe extern "C" fn(Id, Sel, usize) -> usize>()(object, sel(selector), a)
}

/// Sends `selector` to `object` with two objects or numbers.
///
/// # Safety
/// As for [`send`].
pub unsafe fn send2(object: Id, selector: &CStr, a: usize, b: usize) -> usize {
    sender::<unsafe extern "C" fn(Id, Sel, usize, usize) -> usize>()(object, sel(selector), a, b)
}

/// Sends `selector` to `object`, answered with yes or no.
///
/// # Safety
/// As for [`send`].
pub unsafe fn flag(object: Id, selector: &CStr) -> bool {
    sender::<unsafe extern "C" fn(Id, Sel) -> bool>()(object, sel(selector))
}

/// Sends `selector` to `object`, answered with a floating-point number.
///
/// # Safety
/// As for [`send`].
pub unsafe fn double(object: Id, selector: &CStr) -> f64 {
    sender::<unsafe extern "C" fn(Id, Sel) -> f64>()(object, sel(selector))
}

/// Sends `selector` to `object`, answered with a rectangle (a view's or a window's `frame`).
///
/// # Safety
/// As for [`send`]; a nil `object` answers an empty rectangle.
pub unsafe fn rect(object: Id, selector: &CStr) -> Rect {
    if object.is_null() {
        return Rect::default();
    }
    #[cfg(target_arch = "x86_64")]
    {
        // (Four doubles do not fit the registers there: the caller names the place they are written to.)
        let send = objc_msgSend_stret as *const c_void;
        let f = std::mem::transmute::<*const c_void, unsafe extern "C" fn(*mut Rect, Id, Sel)>(send);
        let mut out = Rect::default();
        f(&mut out, object, sel(selector));
        out
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        sender::<unsafe extern "C" fn(Id, Sel) -> Rect>()(object, sel(selector))
    }
}

/// An `NSString` holding `text` (autoreleased).
///
/// # Safety
/// Must run where an autorelease pool is in place (the game's main loop has one a frame).
pub unsafe fn string(text: &CStr) -> Id {
    send1(class(c"NSString"), c"stringWithUTF8String:", text.as_ptr() as usize) as Id
}

/// Replaces the implementation of `class`'s method `selector` (its own, or the one it inherits) with `replacement`;
/// answers the implementation it had (null when the class has no such method).
///
/// # Safety
/// `replacement` must be a function of the method's own signature.
pub unsafe fn replace(class: Id, selector: &CStr, replacement: Imp) -> Imp {
    if class.is_null() {
        return std::ptr::null();
    }
    let method = class_getInstanceMethod(class, sel(selector));
    if method.is_null() {
        return std::ptr::null();
    }
    method_setImplementation(method, replacement)
}

/// Where the instance variable `name` lies in an object of `object`'s class (None when the class has none).
///
/// # Safety
/// `object` must be a live object.
pub unsafe fn ivar_offset(object: Id, name: &CStr) -> Option<usize> {
    let ivar = class_getInstanceVariable(object_getClass(object), name.as_ptr());
    (!ivar.is_null()).then(|| ivar_getOffset(ivar) as usize)
}

/// Whether `object` is of the class named `name` or of one deriving from it.
///
/// # Safety
/// `object` must be nil or a live object.
pub unsafe fn is_a(object: Id, name: &CStr) -> bool {
    let wanted = class(name);
    !object.is_null() && !wanted.is_null() && sender::<unsafe extern "C" fn(Id, Sel, Id) -> bool>()(object, sel(c"isKindOfClass:"), wanted)
}

/// A mouse event for the window numbered `window`.
///
/// # Safety
/// Must run where an autorelease pool is in place.
pub unsafe fn mouse_event(kind: usize, at: Point, modifiers: usize, time: f64, window: isize, clicks: isize, pressure: f32) -> Id {
    /// `+[NSEvent mouseEventWithType:location:modifierFlags:timestamp:windowNumber:context:eventNumber:clickCount:pressure:]`
    type Make = unsafe extern "C" fn(Id, Sel, usize, Point, usize, f64, isize, Id, isize, isize, f32) -> Id;
    let selector = sel(c"mouseEventWithType:location:modifierFlags:timestamp:windowNumber:context:eventNumber:clickCount:pressure:");
    sender::<Make>()(class(c"NSEvent"), selector, kind, at, modifiers, time, window, std::ptr::null_mut(), 0, clicks, pressure)
}

/// A key event (a key going down or up, or the modifier keys changing) for the window numbered `window`.
///
/// # Safety
/// Must run where an autorelease pool is in place; `characters` and `plain` must be `NSString`s.
pub unsafe fn key_event(kind: usize, modifiers: usize, time: f64, window: isize, characters: Id, plain: Id, code: u16) -> Id {
    /// `+[NSEvent keyEventWithType:location:modifierFlags:timestamp:windowNumber:context:characters:charactersIgnoringModifiers:isARepeat:keyCode:]`
    type Make = unsafe extern "C" fn(Id, Sel, usize, Point, usize, f64, isize, Id, Id, Id, bool, u16) -> Id;
    let selector = sel(c"keyEventWithType:location:modifierFlags:timestamp:windowNumber:context:characters:charactersIgnoringModifiers:isARepeat:keyCode:");
    sender::<Make>()(class(c"NSEvent"), selector, kind, Point::default(), modifiers, time, window, std::ptr::null_mut(), characters, plain, false, code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_reach_the_classes_of_the_system() {
        // SAFETY: Foundation's own classes, each sent a message it answers.
        unsafe {
            assert!(class(c"NoSuchClassHere").is_null());
            let info = send(class(c"NSProcessInfo"), c"processInfo") as Id;
            assert!(!info.is_null());
            assert!(double(info, c"systemUptime") > 0.0);
            assert!(is_a(info, c"NSObject") && !is_a(info, c"NSString"));
            let text = string(c"abc");
            assert_eq!(send(text, c"length"), 3);
            assert!(replace(class(c"NSProcessInfo"), c"noSuchMethodHere", std::ptr::null()).is_null());
        }
    }

    #[test]
    fn events_are_made_as_the_system_makes_them() {
        // SAFETY: NSEvent's own constructors with arguments of their types.
        unsafe {
            let click = mouse_event(1, Point { x: 3.0, y: 4.0 }, 0, 1.0, 0, 2, 1.0);
            assert_eq!(send(click, c"type"), 1);
            assert_eq!(send(click, c"clickCount"), 2);
            let key = key_event(10, 1 << 18, 1.0, 0, string(c"\x13"), string(c"s"), 1);
            assert_eq!(send(key, c"type"), 10);
            assert_eq!(send(key, c"keyCode") as u16, 1);
            assert_eq!(send(key, c"modifierFlags") & (1 << 18), 1 << 18);
        }
    }
}
