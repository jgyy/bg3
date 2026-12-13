//! What the bot asks of the keyboard and the mouse (`POST /input`), whichever way the game reads them: through SDL
//! on Linux ([`crate::linux::sdl`]), through its own Cocoa view on macOS ([`crate::mac::window`]). Each platform's
//! window module turns these into the events its game polls, a few frames apart so the game sees a hover before a
//! press.

use serde::Deserialize;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inputs_read_from_json() {
        let v: Vec<Input> = serde_json::from_str(r#"[{"key":"escape"},{"click":[1,2]},{"wait":3},"release_mouse",{"mouse_down":[4,5]}]"#).unwrap();
        assert_eq!(v, [Input::Key("escape".into()), Input::Click([1, 2]), Input::Wait(3), Input::ReleaseMouse, Input::MouseDown([4, 5])]);
    }
}
