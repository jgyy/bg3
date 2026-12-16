//! What the bot asks of the keyboard and the mouse (`POST /input`), whichever way the game reads them: through SDL
//! on Linux (`crate::linux::sdl`), through its own Cocoa view on macOS (`crate::mac::window`). Each platform's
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

/// How many frames after the bot's last move or click the mouse is the player's again (about half a second: the bot's next click
/// of a row comes sooner, and what its pointer rests on stays lit that long).
const HANDED_BACK_AFTER: u64 = 30;

/// Whether the mouse the bot took is to be handed back to the player by itself: the game is really `in_front` (behind another
/// window the player's mouse is elsewhere), nothing of the bot's is `waiting`, it holds no `buttons`, and its last move or click
/// was `since` frames ago. (Until 2026-12-16 nobody handed it back: one click of the bot's, and the player's mouse was dead in the
/// game for as long as it ran, the bot stopped or not.)
pub fn hands_back(in_front: bool, waiting: bool, buttons: u32, since: u64) -> bool {
    in_front && !waiting && buttons == 0 && since >= HANDED_BACK_AFTER
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mouse_is_the_player_s_again_soon_after_the_bot_s_last_click() {
        assert!(hands_back(true, false, 0, HANDED_BACK_AFTER));
        assert!(!hands_back(true, false, 0, HANDED_BACK_AFTER - 1), "another click of the row may come");
        assert!(!hands_back(true, true, 0, 1000) && !hands_back(true, false, 1, 1000), "a click or a drag is under way");
        assert!(!hands_back(false, false, 0, 1000), "another window is in front: the player's mouse is there");
    }

    #[test]
    fn inputs_read_from_json() {
        let v: Vec<Input> = serde_json::from_str(r#"[{"key":"escape"},{"click":[1,2]},{"wait":3},"release_mouse",{"mouse_down":[4,5]}]"#).unwrap();
        assert_eq!(v, [Input::Key("escape".into()), Input::Click([1, 2]), Input::Wait(3), Input::ReleaseMouse, Input::MouseDown([4, 5])]);
    }
}
