//! What the story keeps of the talks it asks for: the answers the walkthrough wishes for, and how far a talk has come.

use super::{Done, Goal, Story, ALWAYS_AVOID, ALWAYS_PREFER};
use crate::play::state::GameState;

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
