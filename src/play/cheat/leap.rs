//! The leaps of a campaign played with the cheat: from the ship the game begins on straight to the last land, and there to the last decision about the brain. The final decision's talks,
//! the ending and the credits are the game's own, and answered as in any other campaign.
//!
//! The first leap is the call the story itself takes a party from land to land with, without the ships and passages between; the second an event the story's scripts listen for, which has
//! them go on as after the brain's crown is won (`Act3c_END_GameFinale.txt`).

use std::time::{Duration, Instant};

use serde_json::json;

use super::LOG;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{Player, Step};

/// The last land, where the brain is.
const LAST: &str = "END_Main";
/// The party after the end: nothing is leapt over there.
const AFTER: &str = "EPI_Main_A";
/// What the names of the lands where characters are made begin with.
const DOLLS: &str = "SYS_";
/// The event that has the story go on as after the crown atop the brain is won.
const FINALE: &str = "Gamefinale_Setup";
/// How long a leap is given to show before it is ordered once more.
const PATIENCE: Duration = Duration::from_secs(60);

/// A leap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Goal {
    /// to the last land
    Land,
    /// to the last decision
    Decision,
}

/// A leap ordered.
#[derive(Debug, Clone, Copy)]
pub(super) struct Leap {
    /// where to
    goal: Goal,
    /// when it was ordered
    at: Instant,
}

/// Where a party in `land` is to leap to, if anywhere.
fn from(land: &str) -> Option<Goal> {
    match land {
        AFTER => None,
        LAST => Some(Goal::Decision),
        _ if land.starts_with(DOLLS) => None,
        _ => Some(Goal::Land),
    }
}

/// Takes the party over what lies between it and the end, where the campaign is played with the cheat: the step, or None where the game goes on by itself (a talk) or nothing is left to leap over.
pub(in crate::play) fn step(player: &mut Player) -> Result<Option<Step>, BridgeError> {
    if !player.cheat.on || player.state.in_dialog() {
        return Ok(None);
    }
    let Some(goal) = player.state.level.as_deref().and_then(from) else { return Ok(None) };
    if player.cheat.leap.is_some_and(|leap| leap.goal == goal && leap.at.elapsed() < PATIENCE) {
        return Ok(Some(Step::Waited("a leap over the story is under way".into())));
    }
    player.cheat.leap = Some(Leap { goal, at: Instant::now() });
    match goal {
        Goal::Land => {
            log_info!(LOG, "leaping over the story to {LAST}");
            player.bridge.call("TeleportPartiesToLevelWithMovie", &[json!(LAST), json!(""), json!("")])?;
        }
        Goal::Decision => {
            log_info!(LOG, "leaping over the way to the brain: its last decision is asked for");
            player.bridge.raise("TextEvent", &[json!(FINALE)])?;
        }
    }
    Ok(Some(Step::Acted("leapt over the story".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_land_before_the_last_is_leapt_from_and_the_end_is_seen_out() {
        for land in ["TUT_Avernus_C", "WLD_Main_A", "CTY_Main_A"] {
            assert_eq!(from(land), Some(Goal::Land), "{land}");
        }
        assert_eq!(from(LAST), Some(Goal::Decision));
        assert_eq!([from(AFTER), from("SYS_CC_I")], [None, None]);
    }
}
