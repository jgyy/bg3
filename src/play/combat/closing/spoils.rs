//! What is taken off a body in the middle of a fight, as the ground it lies on is gone when the fight is over: the Everburn Blade off Commander Zhalk, at the helm of the Nautiloid, the
//! best two-handed sword of the first act's first half. (Opening a body costs a fighter nothing of its turn. The ship crashes from the fight itself: left on him, the sword was lost in
//! every campaign until 2026-12-24.)

use std::sync::{Mutex, PoisonError};

use super::{flat_distance, log_info, walk_nearer, BridgeError, Player, Step, Turn, LOG};
use crate::play::combat::ending::selected;
use crate::play::story::{loot, party};

/// The bodies, each with what is on it: its template and its name. (The mail a body wears stays on it: it is never empty.)
const SPOILS: [(&str, &str, &str); 1] =
    [("S_TUT_Helm_Devil_005_ed103005-fd71-457d-ae6c-39654bbd8f2e", "MAG_Fire_AlwaysDippedInFire_Greatsword_660483f6-8eb3-45be-88a4-327f9d417026", "the Everburn Blade")];
/// Who of the party has no hands to take it with: the intellect devourer Us (its Take All left the sword where it was, 2026-12-24).
const NO_HANDS: &str = "6ca92237-eb1e-4ed8-a1ee-18b3bef21558";
/// The level they lie in.
const HELM: &str = "TUT_Avernus_C";
/// From how near a body is opened, in metres.
const AT_HAND: f64 = 3.0;
/// How near it is walked to.
const BESIDE_IT: f64 = 1.5;

/// How often a body is opened before it is let be. (Opened a tenth of a second after the blow that felled him, Zhalk's showed no window, and the sword stayed on him, 2026-12-24.)
const TRIES: u32 = 30;
/// What an opening that came to nothing counts for among them, against one asking for the member to be selected.
const AN_OPENING: u32 = 5;

/// Counts `more` tries in the fight now at its `round`; how many there were by now.
fn count(round: i64, more: u32) -> u32 {
    let mut shut = SHUT.lock().unwrap_or_else(PoisonError::into_inner);
    *shut = (round, tried(*shut, round) + more);
    shut.1
}

/// The openings that showed no window: the round of the fight the last was made in, and how many (a fight taken up again from a save starts its rounds over).
static SHUT: Mutex<(i64, u32)> = Mutex::new((0, 0));

/// The openings that count in the fight now at its `round`, of the `shut` ones.
fn tried(shut: (i64, u32), round: i64) -> u32 {
    if round >= shut.0 {
        shut.1
    } else {
        0
    }
}

/// Has `who` take what lies on one of [`SPOILS`] on its turn, where it is within its walk (`movement` metres): the step, or None when there is nothing to take.
pub(super) fn take(player: &mut Player, who: &str, t: &mut Turn, movement: f64) -> Result<Option<Step>, BridgeError> {
    if t.blows > 0 || player.state.level.as_deref() != Some(HELM) || tried(*SHUT.lock().unwrap_or_else(PoisonError::into_inner), player.state.round) >= TRIES {
        return Ok(None);
    }
    if crate::bridge::osi::same(who, NO_HANDS) {
        return Ok(None);
    }
    for (body, spoil, what) in SPOILS {
        let gone = !player.bridge.is("IsDead", body)? || player.bridge.item_in_inventory(spoil, body)?.is_none();
        if gone || !party(player)?.iter().any(|m| crate::bridge::osi::same(m, who)) {
            continue;
        }
        let (Some(from), Some(at)) = (player.bridge.position(who)?, player.bridge.position(body)?) else { continue };
        let d = flat_distance(from, at);
        if d > AT_HAND {
            if d <= movement + AT_HAND && walk_nearer(player, who, t, body, at, d, BESIDE_IT, movement)? {
                return Ok(Some(Step::Acted(format!("goes to take {what}"))));
            }
            continue;
        }
        // (The window comes up for the member selected alone: Karlach opened the body eight times over with Us selected, and nothing showed, 2026-12-24.)
        if !selected(player, who)? {
            count(player.state.round, 1);
            player.bridge.control(who)?;
            return Ok(Some(Step::Waited(format!("{what}: selecting the one who takes it"))));
        }
        if loot::open_body(player, who, body)? {
            return Ok(Some(Step::Acted(format!("takes {what} off the body"))));
        }
        if player.bridge.item_in_inventory(spoil, body)?.is_none() {
            log_info!(LOG, "{who} has taken {what} off the body");
            continue;
        }
        let tries = count(player.state.round, AN_OPENING);
        log_info!(LOG, "{who}: the body that has {what} on it keeps it ({tries} of {TRIES})");
        return Ok(Some(Step::Acted(format!("asks once more for {what}"))));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_that_shows_no_window_is_let_be_until_the_fight_is_taken_up_again() {
        assert_eq!(tried((0, 0), 6), 0);
        assert!(tried((6, TRIES), 6) >= TRIES && tried((6, TRIES), 9) >= TRIES);
        assert_eq!(tried((6, TRIES), 2), 0, "loaded: the fight is at its beginning, and the body has it again");
    }
}
