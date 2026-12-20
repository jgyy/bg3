//! The windows the bot opens or comes upon: how long each is on show before it is acted in, answered or closed.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How long a window the bot opens or comes upon is on show before it acts in it, answers it or closes it: long enough to be seen,
/// and well under the second the party may stand for no reason (the user's rule, 2026-12-14: a second and a half stood it 4.5 minutes of six hours).
pub(crate) const SHOW_FOR: Duration = Duration::from_millis(600);
/// The same of a container's window: one after another is opened after every fight.
const SHOW_LOOT_FOR: Duration = Duration::from_millis(200);
/// The windows that are on show first (by their widgets' names).
pub(crate) const SHOWN: [&str; 8] = ["Book", "RewardPanel", "MessageBox", "GenericMessageBox", "Dialog_box", "ContainerWidget", "PartyPanel", "Trade"];
/// Those of them that are pop-ups: answered or closed by the menus once they have been on show.
pub(crate) const POPUPS: [&str; 5] = ["Book", "RewardPanel", "MessageBox", "GenericMessageBox", "Dialog_box"];

/// Whether the window `name` has been up long enough to be seen, by when each window was first seen up ([`SHOW_FOR`]); a
/// window that is not up is none to wait for.
pub(crate) fn up_long_enough(windows: &HashMap<&'static str, Instant>, name: &str) -> bool {
    windows.get(name).is_none_or(|since| since.elapsed() >= if name == "ContainerWidget" { SHOW_LOOT_FOR } else { SHOW_FOR })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_on_show_for_a_moment_before_it_is_acted_in() {
        let mut windows = HashMap::new();
        assert!(up_long_enough(&windows, "Book"), "a window that is not up is none to wait for");
        windows.insert("Book", Instant::now());
        assert!(!up_long_enough(&windows, "Book"), "just opened: on show");
        windows.insert("Book", Instant::now().checked_sub(SHOW_FOR + Duration::from_millis(10)).unwrap());
        assert!(up_long_enough(&windows, "Book"), "up long enough to be seen");
        assert!(POPUPS.iter().all(|w| SHOWN.contains(w)) && SHOW_FOR < Duration::from_secs(1), "every pop-up is tracked, and a show is a moment");
    }
}
