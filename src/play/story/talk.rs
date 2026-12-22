//! What the story keeps of the talks it asks for: the answers the walkthrough wishes for, and how far a talk has come.

use std::time::{Duration, Instant};

use super::chart::{watchers, Watcher};
use super::walkthrough::Objective;
use super::{Done, Goal, Story, ALWAYS_AVOID, ALWAYS_PREFER, LOG};
use crate::bridge::osi::Pos;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::state::GameState;
use crate::play::{Player, Step};

/// How long the party stands by somebody before it walks round into their sight, and how long it stands there before it does so again.
const UNSEEN: Duration = Duration::from_secs(3);
/// How far before somebody the party goes to stand to be seen, in metres.
const IN_VIEW: f64 = 3.0;
/// The cosine of the widest angle to where somebody looks at which the party stands before them.
const BEFORE_THEM: f64 = 0.8;

/// Where to stand to be seen by `watcher`, who looks away from `at`; None where one stands before them already.
fn before(watcher: &Watcher, at: Pos) -> Option<Pos> {
    let ahead = [-watcher.yaw.to_radians().sin(), -watcher.yaw.to_radians().cos()];
    let (dx, dz) = (at[0] - watcher.at[0], at[2] - watcher.at[2]);
    let off = dx.hypot(dz).max(0.01);
    let faced = (dx * ahead[0] + dz * ahead[1]) / off;
    (faced < BEFORE_THEM).then(|| [watcher.at[0] + ahead[0] * IN_VIEW, watcher.at[1], watcher.at[2] + ahead[1] * IN_VIEW])
}

/// The party has come to stand by `obj`, whom `o` is about, and the story has not begun its scene: many of its scenes begin as the one they are about
/// sees the party (`_GLO_SpotPlayers.txt`), and one come up to from behind sees nobody (Orin at her altar, 2026-12-22: the party stood behind
/// her back for a minute). So the party walks round to stand before them.
pub(super) fn by_them(player: &mut Player, who: &str, o: &Objective, obj: &str) -> Result<Step, BridgeError> {
    if let Some(step) = super::orders::stalled(player, o) {
        return Ok(step);
    }
    let stood = player.story.stand.seen.is_some_and(|(since, _)| since.elapsed() >= UNSEEN);
    let turned = matches!(player.story.sequence, Some((name, _, at)) if name == o.name && at.elapsed() < UNSEEN);
    if stood && !turned && player.bridge.is("IsCharacter", obj)? {
        player.story.sequence = Some((o.name, 0, Instant::now()));
        let at = player.bridge.position(who)?;
        let spot = watchers(player, &[obj])?.first().zip(at).and_then(|(watcher, at)| before(watcher, at));
        let spot = spot.map(|spot| player.bridge.valid_position(spot, 1.5, who)).transpose()?.flatten();
        if let Some(spot) = spot {
            log_info!(LOG, "{}: {who} walks round to where {obj} looks", o.name);
            super::travel::walk_to(player, who, spot, "bg3bot_seen")?;
            return Ok(Step::Acted(format!("{}: before their eyes", o.name)));
        }
    }
    Ok(Step::Waited(format!("{}: by them", o.name)))
}

impl Story {
    /// The answers the walkthrough wants picked (texts to prefer) and avoided, for the dialog running now.
    pub fn dialog_wishes(&self, _state: &GameState) -> (Vec<&'static str>, Vec<&'static str>) {
        let mut avoid = ALWAYS_AVOID.to_vec();
        if let Some(wished) = self.errand {
            // An errand (a companion to raise) has its own answers to look for.
            return (wished.to_vec(), avoid);
        }
        let mut prefer = match self.current() {
            Some(o) => {
                avoid.extend_from_slice(o.avoid);
                o.prefer.to_vec()
            }
            None => Vec::new(),
        };
        prefer.extend_from_slice(ALWAYS_PREFER);
        (prefer, avoid)
    }

    /// Whether the conversations met now are the objective's own (a companion to recruit, someone to talk to, an
    /// errand's): those are seen through; any other is left when a way out is offered.
    pub fn in_talks(&self) -> bool {
        self.errand.is_some() || self.current().is_some_and(|o| matches!(o.goal, Goal::Talk(_) | Goal::Take(_)) || matches!(o.done, Done::InParty(_)))
    }

    /// Whether a conversation has been shown since the last talk was asked for: one that never began lost no roll (the save loaded for it brought the
    /// same moment back three times over, the Emperor's gift asked of three companions on the astral shore, 2026-12-21).
    pub fn talk_began(&self) -> bool {
        self.asked_to_talk.zip(self.dialog_seen).is_some_and(|(asked, seen)| seen >= asked)
    }

    /// Whether an answer of the objective's own wishes was given since the last talk was asked for: the talk the objective is for was had, and
    /// not another that a companion had pending first (Karlach's engine came before the gift, and was no roll lost).
    pub fn talk_entered(&self) -> bool {
        self.asked_to_talk.zip(self.own_answer).is_some_and(|(asked, own)| own >= asked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_stands_behind_somebody_walks_round_before_them() {
        // (Turned by 0 degrees one looks towards lesser norths.)
        let watcher = Watcher { at: [10.0, 0.0, 20.0], yaw: 0.0 };
        assert_eq!(before(&watcher, [10.0, 0.0, 18.0]), None);
        let spot = before(&watcher, [10.0, 0.0, 22.0]).unwrap();
        assert!((spot[0] - 10.0).abs() < 1e-9 && (spot[2] - 17.0).abs() < 1e-9, "{spot:?}");
        assert!(before(&watcher, [12.0, 0.0, 20.0]).is_some());
    }
}
