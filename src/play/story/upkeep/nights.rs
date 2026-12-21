//! The camp nights the story holds back until the party sleeps: a scene that plays on a long rest only, once what it asks for holds
//! (the game's `DB_CampNight` and `DB_CampNight_Requirement`), and that nothing else brings about. The rests of the party come as its
//! spell slots and hit points call for them, which may be hours of play away; for a night with a scene the story wants played before
//! what comes next (Mizora's pact before the Iron Throne, whose duke she is to take) the party sleeps as soon as it is owed.

use super::LOG;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::walkthrough::progress::flag_set;
use crate::play::Player;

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
