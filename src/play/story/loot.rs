//! Looting: after a fight won, the host walks up to each fallen enemy and takes what it carried.
//!
//! What the fallen carry is what the party lives on: the gold Withers asks to raise a dead companion, healing
//! potions, the odd better weapon. A player walks to a body, opens it and takes all; the bot walks the host to the
//! body the same way and takes all with the story's own call for it (`MoveAllLootableItemsTo`, as the story empties a
//! body into a pack). Bodies far off, or that no walk leads to, are left.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::travel;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.loot");

/// How far from the host a body may lie to be looted.
const NEAR: f64 = 45.0;
/// How close the host stands to a body to take what it carried.
const REACH: f64 = 3.0;
/// How long the host may walk towards one body before it is left.
const PATIENCE: Duration = Duration::from_secs(25);
/// How long after a fight its bodies are still worth the walk.
const FRESH: Duration = Duration::from_secs(180);

/// What the looting remembers.
#[derive(Debug, Clone, Default)]
pub struct Loot {
    /// the bodies still to loot, and when each fell to the list
    bodies: Vec<(String, Instant)>,
    /// the body walked to now, and since when
    going: Option<(String, Instant)>,
}

impl Loot {
    /// Notes the fallen of a fight won.
    pub fn fallen(&mut self, bodies: impl IntoIterator<Item = String>) {
        let now = Instant::now();
        for body in bodies {
            if !self.bodies.iter().any(|(b, _)| *b == body) {
                self.bodies.push((body, now));
            }
        }
    }

    /// Forgets the bodies (a game loaded: they are no longer there).
    pub fn loaded(&mut self) {
        self.bodies.clear();
        self.going = None;
    }
}

/// The party's gold.
fn gold(player: &Player, host: &str) -> Result<i64, BridgeError> {
    Ok(player.bridge.query("PartyGetGold", &[json!(host), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(0))
}

/// Loots the nearest body left by the last fight; the step, or None when there is none worth the walk.
pub fn step(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    player.story.loot.bodies.retain(|(_, since)| since.elapsed() < FRESH);
    if player.story.loot.bodies.is_empty() {
        player.story.loot.going = None;
        return Ok(None);
    }
    // The nearest body that is one (dead, with something on it).
    let mut nearest: Option<(f64, String)> = None;
    for (body, _) in player.story.loot.bodies.clone() {
        let empty = player.bridge.is("IsInventoryEmpty", &body)?;
        let d = player.bridge.distance(host, &body)?.unwrap_or(f64::MAX);
        if empty || d > NEAR || !player.bridge.is("IsDead", &body)? {
            player.story.loot.bodies.retain(|(b, _)| *b != body);
            continue;
        }
        if nearest.as_ref().is_none_or(|(best, _)| d < *best) {
            nearest = Some((d, body));
        }
    }
    let Some((d, body)) = nearest else {
        player.story.loot.going = None;
        return Ok(None);
    };
    if d <= REACH {
        let before = gold(player, host)?;
        player.bridge.call("MoveAllLootableItemsTo", &[json!(body), json!(host), json!(1), json!(1), json!(1), json!(0)])?;
        let after = gold(player, host)?;
        log_info!(LOG, "looted {body} ({} gold; the party has {after})", after - before);
        player.story.gear.check = true;
        player.story.loot.bodies.retain(|(b, _)| *b != body);
        player.story.loot.going = None;
        return Ok(Some(Step::Acted("looted a body".into())));
    }
    let since = match &player.story.loot.going {
        Some((b, since)) if *b == body => *since,
        _ => {
            player.story.loot.going = Some((body.clone(), Instant::now()));
            Instant::now()
        }
    };
    if since.elapsed() > PATIENCE || !travel::hop(player, host, &body, "loot")? {
        log_info!(LOG, "leaving the body of {body} ({d:.0} m off): no quick way to it");
        player.story.loot.bodies.retain(|(b, _)| *b != body);
        player.story.loot.going = None;
        return Ok(None);
    }
    Ok(Some(Step::Acted("walking to a body".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fallen_are_listed_once_and_forgotten_on_a_load() {
        let mut loot = Loot::default();
        loot.fallen(["S_Gnoll_1".to_string(), "S_Gnoll_2".to_string()]);
        loot.fallen(["S_Gnoll_2".to_string()]);
        assert_eq!(loot.bodies.len(), 2);
        loot.loaded();
        assert!(loot.bodies.is_empty() && loot.going.is_none());
    }
}
