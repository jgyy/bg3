//! The camp nights the story holds back until the party sleeps: a scene that plays on a long rest only, once what it asks for holds
//! (the game's `DB_CampNight` and `DB_CampNight_Requirement`), and that nothing else brings about. The rests of the party come as its
//! spell slots and hit points call for them, which may be hours of play away; for a night with a scene the story wants played before
//! what comes next (Mizora's pact before the Iron Throne, whose duke she is to take) the party sleeps as soon as it is owed.

use std::time::Duration;

use super::LOG;
use crate::bridge::BridgeError;
use crate::play::story::walkthrough::progress::{done, flag_set};
use crate::play::story::walkthrough::Objective;
use crate::play::{Player, Step};
use crate::{log_info, log_warning};

/// How long after a fight or a talk no night is asked for: whoever the fight was fought for speaks up in that time.
const CALM: Duration = Duration::from_secs(8);
/// How long after a night was called off the party is awake again, if it wakes at all.
const WAKES_WITHIN: Duration = Duration::from_secs(4);
/// The status the game puts on whoever sleeps the night.
const ASLEEP: &str = "LONG_REST";

/// A night's scene the story owes the party.
pub(super) struct Night {
    /// what the night is called, for the log
    pub name: &'static str,
    /// the story flags that must all be set for the night to be played (its requirements in the game's story scripts)
    pub needs: &'static [&'static str],
    /// the flag the scene sets once it has played
    pub played: &'static str,
}

/// How many times a night is slept for before it is left (the scene may need more than the story's flags tell).
pub(super) const TRIES: u32 = 3;

/// The nights owed, in the order the game plays them (the highest of its priorities first).
pub(super) const OWED: [Night; 1] = [
    // Act3_OriginMoments_Wyll.txt:34-39: priority 5240 (6240 for the avatar), at the farm, the slums and the Elfsong camps, once Mizora has
    // left Wyrm's Crossing for the camp with the duke (the journal's "MizoraWentToCamp"); the dialog is `CAMP_MizorasPact_CFM`.
    Night {
        name: "Mizora's pact",
        needs: &["WYR_MeetingMizora_Event_MizoraLeftWYR_03f1d319-d5f4-8aa1-0f0d-d58e5b32bf2e"],
        played: "CAMP_MizorasPact_Event_PactScene_022d6a0a-15fe-09b2-2897-268d9a34a381",
    },
];

/// The first night owed now: the scene not played yet, and all that it asks for in place.
pub(super) fn owed(player: &mut Player, host: &str) -> Result<Option<&'static Night>, BridgeError> {
    for night in &OWED {
        if flag_set(player, host, night.played)? {
            continue;
        }
        let mut ready = true;
        for flag in night.needs {
            ready &= flag_set(player, host, flag)?;
        }
        if ready {
            return Ok(Some(night));
        }
    }
    Ok(None)
}

/// Whether the party sleeps now for a night the story owes (at most [`TRIES`] times each, never at the burning inn), with the camp's supplies
/// for it: the night counted as asked for.
pub(super) fn sleep_for(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let Some(night) = owed(player, host)? else { return Ok(false) };
    if player.story.holding_inn.0 || player.story.upkeep.nights.get(night.name).copied().unwrap_or(0) >= TRIES || crate::play::trade::supplies(player)? < crate::play::trade::NIGHT {
        return Ok(false);
    }
    log_info!(LOG, "{}: the story owes a camp night: long rest", night.name);
    *player.story.upkeep.nights.entry(night.name).or_insert(0) += 1;
    Ok(true)
}

/// Whether a fight or a talk is only just over: a night asked for now may be cut short by whoever speaks up next.
pub(super) fn too_soon(player: &Player) -> bool {
    [player.state.fought, player.story.dialog_seen].into_iter().flatten().any(|at| at.elapsed() < CALM)
}

/// Whether the hard fight `o` is gone into rested for lies ahead still. (The gnolls' chief was dead, and the party went to bed for her before the line had moved on, 2026-12-25.)
pub(super) fn ahead(player: &mut Player, host: &str, o: &Objective) -> Result<bool, BridgeError> {
    let Some(level) = player.state.level.clone() else { return Ok(true) };
    Ok(!done(player, host, &level, o)?)
}

/// A night called off as the party was on its way to bed may leave it asleep on its feet out in the land: none of them can take a step or go to camp, and nothing wakes them. The last save is
/// loaded then, as a player would. (Rugan spoke up from the gnolls' cave as the screen went dark: the party stood there three minutes, "it says all characters sleeping", the user, 2026-12-25.)
pub(super) fn cut_short(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    let Some(cut) = player.state.rest_cut else { return Ok(None) };
    if cut.elapsed() < WAKES_WITHIN || player.state.in_dialog() || player.state.in_combat() || player.reload {
        return Ok(None);
    }
    player.state.rest_cut = None;
    if player.state.in_camp(host) || !player.bridge.has_status(host, ASLEEP)? {
        return Ok(None);
    }
    log_warning!(LOG, "the night was called off halfway and the party sleeps where it stands, unable to move: loading the last save");
    (player.bad_saves, player.reload) = (0, true);
    Ok(Some(Step::Acted("the night cut short is taken back".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_night_names_its_flags() {
        for night in &OWED {
            assert!(!night.needs.is_empty(), "{}: asks for something", night.name);
            for flag in night.needs.iter().chain(std::iter::once(&night.played)) {
                assert!(flag.len() > 36 && flag.as_bytes()[flag.len() - 37] == b'_', "{}: {flag} ends in a GUID", night.name);
            }
        }
    }
}
