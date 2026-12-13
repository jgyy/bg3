//! The bot's inputs as the events a Mac's keyboard and mouse would make of them: which key of the keyboard a name
//! is (its virtual key code, and the characters it types), and which events, on which frames, an input comes to.

use crate::input::Input;

/// `NSEventModifierFlagShift`.
pub const SHIFT: usize = 1 << 17;
/// `NSEventModifierFlagControl`.
pub const CONTROL: usize = 1 << 18;
/// `NSEventModifierFlagOption`.
pub const OPTION: usize = 1 << 19;
/// The key code given a key press that is only there to carry typed text (no key of the keyboard has it).
pub const NO_KEY: u16 = 0xffff;

/// One event the game's view is handed.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// the mouse moves to a point, in the game's own measure (from its top left corner)
    Move([i32; 2]),
    /// a mouse button goes down or up where the mouse is
    Button {
        /// 1 the left button, 3 the right one
        which: u8,
        /// pressed, not let go
        down: bool,
        /// the first or the second click of a double-click
        clicks: u8,
    },
    /// the wheel turns (positive: away from the player)
    Wheel(i32),
    /// a key goes down or up
    Key {
        /// its virtual key code
        code: u16,
        /// pressed, not let go
        down: bool,
        /// what it types with the modifiers held
        characters: String,
        /// what it types by itself
        plain: String,
    },
    /// a modifier key goes down or up
    Modifier {
        /// its virtual key code
        code: u16,
        /// its bit among the modifier flags
        flag: usize,
        /// pressed, not let go
        down: bool,
    },
    /// text is typed
    Text(String),
}

/// A modifier key's virtual key code and its bit among the modifier flags, from its name (None for other keys).
pub fn modifier(name: &str) -> Option<(u16, usize)> {
    Some(match name.to_ascii_lowercase().as_str() {
        "shift" | "lshift" => (56, SHIFT),
        "ctrl" | "lctrl" => (59, CONTROL),
        "alt" | "lalt" => (58, OPTION),
        "rshift" => (60, SHIFT),
        "ralt" => (61, OPTION),
        "rctrl" => (62, CONTROL),
        _ => return None,
    })
}

/// The virtual key codes of the letters `a` to `z` on an ANSI keyboard.
const LETTERS: [u16; 26] = [0, 11, 8, 2, 14, 3, 5, 4, 34, 38, 40, 37, 46, 45, 31, 35, 12, 15, 1, 17, 32, 9, 13, 7, 16, 6];
/// The virtual key codes of the digits `0` to `9`.
const DIGITS: [u16; 10] = [29, 18, 19, 20, 21, 23, 22, 26, 28, 25];
/// The virtual key codes of `f1` to `f12`.
const FUNCTION: [u16; 12] = [122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111];
/// The character AppKit gives the up arrow; the other keys without a character of their own follow it.
const UP_ARROW: u32 = 0xf700;

/// A key's virtual key code and the character it types by itself, from its name.
pub fn key_code(name: &str) -> Option<(u16, char)> {
    let name = name.to_ascii_lowercase();
    if let [c] = name.as_bytes() {
        return match c {
            b'a'..=b'z' => Some((LETTERS[usize::from(c - b'a')], char::from(*c))),
            b'0'..=b'9' => Some((DIGITS[usize::from(c - b'0')], char::from(*c))),
            _ => None,
        };
    }
    if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=12).contains(n)) {
        return Some((FUNCTION[n as usize - 1], char::from_u32(UP_ARROW + 3 + n)?));
    }
    let (code, typed) = match name.as_str() {
        "return" | "enter" => (36, 0x0d),
        "escape" | "esc" => (53, 0x1b),
        "backspace" => (51, 0x7f),
        "tab" => (48, 0x09),
        "space" => (49, 0x20),
        "minus" => (27, u32::from(b'-')),
        "equals" => (24, u32::from(b'=')),
        "up" => (126, UP_ARROW),
        "down" => (125, UP_ARROW + 1),
        "left" => (123, UP_ARROW + 2),
        "right" => (124, UP_ARROW + 3),
        "insert" => (114, 0xf727),
        "delete" => (117, 0xf728),
        "home" => (115, 0xf729),
        "end" => (119, 0xf72b),
        "pageup" => (116, 0xf72c),
        "pagedown" => (121, 0xf72d),
        _ => return None,
    };
    Some((code, char::from_u32(typed)?))
}

/// What a key that types `plain` by itself types with the modifiers `held`: a control character with Control, a
/// capital with Shift.
fn typed(plain: char, held: usize) -> char {
    match plain {
        'a'..='z' if held & CONTROL != 0 => char::from(plain as u8 - b'a' + 1),
        'a'..='z' if held & SHIFT != 0 => plain.to_ascii_uppercase(),
        _ => plain,
    }
}

/// The events for `combo` (`"ctrl+s"`: modifiers then the key, released in reverse) going down or up from frame
/// `at`; answers the frame of the last of them.
pub fn keys(combo: &str, down: bool, at: u64, out: &mut Vec<(u64, Event)>) -> Result<u64, String> {
    let parts: Vec<&str> = combo.split('+').collect();
    let held = parts[..parts.len() - 1].iter().filter_map(|p| modifier(p)).fold(0, |all, (_, flag)| all | flag);
    let mut events = Vec::new();
    for part in &parts {
        events.push(match (modifier(part), key_code(part)) {
            (Some((code, flag)), _) => Event::Modifier { code, flag, down },
            (None, Some((code, plain))) => Event::Key { code, down, characters: typed(plain, held).to_string(), plain: plain.to_string() },
            (None, None) => return Err(format!("unknown key {part:?}")),
        });
    }
    if !down {
        events.reverse();
    }
    out.extend(events.into_iter().enumerate().map(|(i, event)| (at + i as u64, event)));
    Ok(at + parts.len() as u64 - 1)
}

/// A click of `which` button at `p`: move, then press two frames later, then release three frames after that.
fn click(p: [i32; 2], which: u8, clicks: u8, at: u64, out: &mut Vec<(u64, Event)>) -> u64 {
    out.push((at, Event::Move(p)));
    out.push((at + 2, Event::Button { which, down: true, clicks }));
    out.push((at + 5, Event::Button { which, down: false, clicks }));
    at + 6
}

/// Adds one input's events from frame `at`; answers the frame after them. (Handing the mouse back is not an event:
/// the window sees to it.)
pub fn schedule(input: &Input, at: u64, out: &mut Vec<(u64, Event)>) -> Result<u64, String> {
    Ok(match input {
        Input::Key(k) => {
            let at = keys(k, true, at, out)?;
            keys(k, false, at + 2, out)? + 1
        }
        Input::KeyDown(k) => keys(k, true, at, out)? + 1,
        Input::KeyUp(k) => keys(k, false, at, out)? + 1,
        Input::Move(p) => {
            out.push((at, Event::Move(*p)));
            at + 1
        }
        Input::Click(p) => click(*p, 1, 1, at, out),
        Input::RightClick(p) => click(*p, 3, 1, at, out),
        Input::DoubleClick(p) => {
            let at = click(*p, 1, 1, at, out);
            click(*p, 1, 2, at, out)
        }
        Input::MouseDown(p) | Input::MouseUp(p) => {
            out.push((at, Event::Move(*p)));
            out.push((at + 1, Event::Button { which: 1, down: matches!(input, Input::MouseDown(_)), clicks: 1 }));
            at + 2
        }
        Input::Wheel(dy) => {
            out.push((at, Event::Wheel(*dy)));
            at + 1
        }
        Input::Text(text) => {
            out.push((at, Event::Text(text.clone())));
            at + 1
        }
        Input::Wait(n) => at + u64::from(*n),
        Input::ReleaseMouse => at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_the_keyboard_s_codes() {
        assert_eq!(key_code("a"), Some((0, 'a')));
        assert_eq!(key_code("M"), Some((46, 'm')));
        assert_eq!(key_code("1"), Some((18, '1')));
        assert_eq!(key_code("0"), Some((29, '0')));
        assert_eq!(key_code("Escape"), Some((53, '\u{1b}')));
        assert_eq!(key_code("f5"), Some((96, '\u{f708}')));
        assert_eq!(key_code("up"), Some((126, '\u{f700}')));
        assert_eq!(key_code("nope"), None);
        assert_eq!(modifier("ctrl"), Some((59, CONTROL)));
        assert_eq!(modifier("a"), None);
    }

    #[test]
    fn a_click_moves_then_presses_then_releases() {
        let mut out = Vec::new();
        let next = schedule(&Input::Click([10, 20]), 100, &mut out).unwrap();
        assert_eq!(out, [(100, Event::Move([10, 20])), (102, Event::Button { which: 1, down: true, clicks: 1 }), (105, Event::Button { which: 1, down: false, clicks: 1 })]);
        assert_eq!(next, 106);
        let mut out = Vec::new();
        assert_eq!(schedule(&Input::DoubleClick([1, 2]), 0, &mut out).unwrap(), 12);
        assert_eq!(out[4], (8, Event::Button { which: 1, down: true, clicks: 2 }));
    }

    #[test]
    fn a_combo_presses_in_order_and_releases_in_reverse() {
        let mut out = Vec::new();
        let at = keys("ctrl+s", true, 5, &mut out).unwrap();
        keys("ctrl+s", false, at + 2, &mut out).unwrap();
        let control = |down| Event::Modifier { code: 59, flag: CONTROL, down };
        let s = |down| Event::Key { code: 1, down, characters: "\u{13}".into(), plain: "s".into() };
        assert_eq!(out, [(5, control(true)), (6, s(true)), (8, s(false)), (9, control(false))]);
        assert!(keys("ctrl+nope", true, 0, &mut Vec::new()).is_err());
    }

    #[test]
    fn a_key_is_pressed_and_let_go_two_frames_later() {
        let mut out = Vec::new();
        assert_eq!(schedule(&Input::Key("f5".into()), 10, &mut out).unwrap(), 13);
        assert_eq!(out.iter().map(|(frame, _)| *frame).collect::<Vec<_>>(), [10, 12]);
        assert_eq!(schedule(&Input::Wait(4), 10, &mut out).unwrap(), 14);
    }
}
