//! The party's defeat: noted (who was too strong, where it fell, how far back to go), and a save loaded as soon as
//! it is sure, by the quicksave's key.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::menus::Act;
use crate::play::story::explore::areas::gate;
use crate::play::{story, Player, Step, MAX_FALLS, QUICKLOAD_AGAIN, QUICKLOAD_TIME, SAME_SAVE_FALLS};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.play");

/// How long one the objective wants kept alive may lie dead in a fight before it is lost (time enough for a scroll to be read over them).
const KEPT_DEAD: Duration = Duration::from_secs(45);
/// How long after a fall was counted the game over it leads to is not counted again.
pub(crate) const FALL_COUNTED: Duration = Duration::from_secs(60);

/// Those the objective wants kept alive, in the fight under way.
#[derive(Debug, Default)]
pub(crate) struct Guarded {
    /// who of them was dead already as it began
    dead_before: Vec<&'static str>,
    /// since when one of the others lies dead in it
    dead_since: Option<Instant>,
}

impl Player {
    /// Counts a fall of the party and learns from it.
    pub(crate) fn note_fall(&mut self) {
        self.falls += 1;
        self.last_fall = Some(Instant::now());
        self.story.hunt.fell();
        // (Where it fell is kept clear of until it is stronger: noted as the fight began, since the story is not
        // to be asked once it is over.)
        if let Some((at, level)) = self.fight_began.take() {
            let region = self.state.level.clone().unwrap_or_default();
            self.story.hunt.fell_at(at, level, &region);
        }
        // Whoever the party fought is too strong for it: kept clear of from now on.
        for foe in std::mem::take(&mut self.combat.foes) {
            self.story.hunt.too_strong.insert(foe);
        }
        log_info!(LOG, "the party fell ({} times since the story last moved on)", self.falls);
        if std::mem::take(&mut self.loaded_into_fight) {
            // The save just loaded opened in the middle of this fight, and the fight was lost from it: no place
            // to go on from. The one before it next.
            self.bad_saves += 1;
            log_info!(LOG, "the save loaded held a fight already lost: an older one next ({} skipped)", self.bad_saves);
        } else if self.falls > SAME_SAVE_FALLS {
            // Fallen again and again from the newest save: an older one, each time one further back.
            self.bad_saves = (self.falls - SAME_SAVE_FALLS).min(MAX_FALLS);
            log_info!(LOG, "fallen {} times from the newest save: an older one next ({} skipped)", self.falls, self.bad_saves);
        }
    }

    /// A fight with everybody of the party down is lost: the save is loaded at once, not after the death scenes and the
    /// Game Over screen (some twenty seconds of them). The step, or None while anybody stands.
    pub(crate) fn give_up_a_lost_fight(&mut self) -> Result<Option<Step>, BridgeError> {
        if !self.state.in_combat() || self.last_fall.is_some_and(|t| t.elapsed() <= FALL_COUNTED) {
            return Ok(None);
        }
        if self.kept_dead()? {
            log_info!(LOG, "the one the fight is fought for lies dead and nobody raised them: the fight is lost");
            // (Nothing is learned of the enemies' strength or of the ground, the party on its feet: the prison's door to the docks was kept clear of for it, and Minthara led out by the towers' hall,
            // 2026-12-25.)
            self.fight_began = None;
            self.combat.foes.clear();
        } else if self.wiped()? {
            log_info!(LOG, "everybody of the party is down: the fight is lost");
        } else {
            return Ok(None);
        }
        self.note_fall();
        self.reload = true;
        self.quickload()
    }

    /// Whether one the objective wants kept alive has lain dead in the fight for [`KEPT_DEAD`]: the fight cannot be won without them (the
    /// Emperor alone dominates the crown atop the brain). Gale fought on alone over his body for minutes, 2026-12-17.
    fn kept_dead(&mut self) -> Result<bool, BridgeError> {
        if !self.kept_fell()? {
            self.guarded.dead_since = None;
            return Ok(false);
        }
        Ok(self.guarded.dead_since.get_or_insert_with(Instant::now).elapsed() > KEPT_DEAD)
    }

    /// Those the objective wants kept alive as a fight finds them.
    pub(crate) fn guarded_now(&self) -> Result<Guarded, BridgeError> {
        let mut dead_before = Vec::new();
        for &kept in self.story.current().map(|o| o.guard).unwrap_or_default().iter().filter(|k| **k != story::HOST) {
            if self.bridge.is("IsDead", kept)? {
                dead_before.push(kept);
            }
        }
        Ok(Guarded { dead_before, dead_since: None })
    }

    /// Whether one the objective wants kept alive has died in the fight under way, or the one just over. (Minthara fell in the warehouse's fight, which was won and saved without her, 2026-12-25.
    /// Gortash, guarded at the Morphic Pool for a run with his pact, was dead since the day before: the ambush there, won in two rounds, was loaded away for him, 2026-12-26.)
    pub(crate) fn kept_fell(&self) -> Result<bool, BridgeError> {
        for kept in self.story.current().map(|o| o.guard).unwrap_or_default().iter().filter(|k| **k != story::HOST && !self.guarded.dead_before.contains(k)) {
            if self.bridge.is("IsDead", kept)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether everybody of the party is down or dead.
    fn wiped(&mut self) -> Result<bool, BridgeError> {
        let members = story::party(self)?;
        if members.is_empty() {
            return Ok(false);
        }
        // (Those in the fight: one of the party away from it, at the shaft's foot with all its hit points while the other three fell in
        // the Shadowfell, kept the fight from ever being lost, and the bot waited for enemy turns that nobody was left to take.)
        let asks: Vec<Value> = members.iter().flat_map(|m| [json!({ "query": "GetHitpoints", "args": [m, null] }), json!({ "query": "IsInCombat", "args": [m, null] })]).collect();
        let answers = self.bridge.batch(&asks)?;
        let (hit_points, fighting): (Vec<Value>, Vec<bool>) = answers
            .chunks(2)
            .filter(|pair| pair.len() == 2)
            .map(|pair| (pair[0].clone(), pair[1].get("ok").and_then(Value::as_bool) == Some(true) && pair[1].pointer("/args/1").and_then(Value::as_i64) == Some(1)))
            .unzip();
        Ok(lost(&hit_points, &fighting))
    }

    /// Loads the last quicksave by its key, where the newest save is the one wanted: the game then loads at once,
    /// where its Load screen first reads every save there is (some eight seconds with thirty of them). The step, or
    /// None when the key is no way now (an older save is wanted, or one by its number, or the key was pressed and nothing came of it: the
    /// menus load the save).
    pub(crate) fn quickload(&mut self) -> Result<Option<Step>, BridgeError> {
        if self.bad_saves > 0 || self.exact_save.is_some() {
            return Ok(None);
        }
        match self.quickload {
            Some(pressed) if pressed.elapsed() < QUICKLOAD_TIME => Ok(Some(Step::Waited("the last quicksave is asked for".into()))),
            Some(pressed) if pressed.elapsed() < QUICKLOAD_AGAIN => Ok(None),
            _ => {
                // (The key loads the newest there is, another timeline's too: that one is passed over in the menus.)
                let newest = gate::newest_save().map(|(quick, number, _)| (quick, number));
                if newest.is_some_and(|save| self.laid_aside(save)) {
                    return Ok(None);
                }
                // (A save made since the loss holds it: Us was struck down as the ship crashed, the game saved the crash, and the key brought the party back to the beach without it, 2026-12-28.)
                if let Some((quick, number)) = self.kept.before.take().filter(|before| newest != Some(*before)) {
                    self.load_numbered(quick, number);
                    return Ok(None);
                }
                self.quickload = Some(Instant::now());
                self.pick_newest(newest);
                // (The game asks whether to load: the bot is the one asking.)
                self.asked = Some(Instant::now());
                self.perform(Act::Key { key: "f8", why: "loading the last quicksave" }).map(Some)
            }
        }
    }
}

/// Whether a fight is lost: everybody of the party in it is down (`fighting`: who of those asked about is in a fight), or, where
/// none of them is shown to be, everybody of the party.
fn lost(hit_points: &[Value], fighting: &[bool]) -> bool {
    let in_it: Vec<Value> = hit_points.iter().zip(fighting).filter(|(_, fights)| **fights).map(|(hp, _)| hp.clone()).collect();
    if in_it.is_empty() {
        all_down(hit_points)
    } else {
        all_down(&in_it)
    }
}

/// Whether every answer to a party's `GetHitpoints` says none is left.
fn all_down(answers: &[Value]) -> bool {
    !answers.is_empty() && answers.iter().all(|a| a.get("ok").and_then(Value::as_bool) == Some(true) && a.pointer("/args/1").and_then(Value::as_i64) == Some(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fight_is_lost_when_all_in_it_are_down_whoever_stands_elsewhere() {
        let hp = |n: i64| json!({ "ok": true, "args": ["m", n] });
        assert!(lost(&[hp(0), hp(0), hp(0), hp(141)], &[true, true, true, false]), "the fourth stands at the shaft's foot, out of the fight");
        assert!(!lost(&[hp(0), hp(5), hp(0), hp(141)], &[true, true, true, false]), "one in the fight still stands");
        assert!(!lost(&[hp(0), hp(3)], &[false, false]), "nobody shown in a fight: one still stands");
        assert!(lost(&[hp(0), hp(0)], &[false, false]), "nobody shown in a fight, and everybody is down");
    }

    #[test]
    fn the_fight_is_lost_only_with_everybody_down() {
        let hp = |n: i64| json!({ "ok": true, "args": ["m", n] });
        assert!(all_down(&[hp(0), hp(0)]));
        assert!(!all_down(&[hp(0), hp(3)]), "one still stands");
        assert!(!all_down(&[hp(0), json!({ "ok": false })]), "an answer that did not come is no fall");
        assert!(!all_down(&[]));
    }
}
