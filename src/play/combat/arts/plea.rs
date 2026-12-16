//! A cleric's plea to her god, answered once in a whole story: everybody of the party within eighteen metres is whole again, the
//! dead on their feet among them, and all that a long rest gives back is back (`Shout_DivineIntervention_Healing`; the story takes
//! the spell away once it is cast, and marks the cleric). Kept for a hard fight that is being lost.

use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::tactics::{self, Foe};
use crate::play::combat::{can_cast, cast, Turn, LOG};
use crate::play::{story, Player, Step};

/// The plea for healing.
pub(super) const PLEA: &str = "Shout_DivineIntervention_Healing";
/// The mark of one whose god has answered already.
const ANSWERED: &str = "DIVINE_INTERVENTION_USED_37ad267f-7295-4c1e-9ca4-769c8c06441d";
/// How far it reaches, in metres.
const REACH: f64 = 18.0;
/// How much of its life the party has left at most, taken together, the dead with none, for a fight to be going badly.
const BADLY: f64 = 0.35;
/// How many of the party down or dead make a fight go badly whatever the others have left.
const FALLEN: usize = 2;
/// How many hit points the enemies have left at least for the fight to be far from won.
const LEFT: i64 = 40;

/// Whether a fight goes badly, by the share of its life each of the party has (the dead and the fallen none) and the life the
/// enemies have left.
fn badly(shares: &[f64], enemies: i64) -> bool {
    let fallen = shares.iter().filter(|s| **s <= 0.0).count();
    let whole = shares.iter().sum::<f64>() / shares.len().max(1) as f64;
    shares.len() > 1 && enemies >= LEFT && (fallen >= FALLEN || whole <= BADLY)
}

/// Has `who` ask its god for help where the fight goes badly; the step, or None where it does not, or the god has answered before.
pub(in crate::play::combat) fn plea(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    let Some(cost) = can_cast(player, who, t, PLEA, 0.0)? else { return Ok(None) };
    let members = story::party(player)?;
    let names: Vec<&str> = members.iter().map(String::as_str).collect();
    let near: Vec<f64> = tactics::healths(player, who, &names)?.into_iter().filter_map(|s| s.map_or(Some(0.0), |(share, d, _)| (d <= REACH).then_some(share))).collect();
    if !badly(&near, foes.iter().map(|e| e.hp).fold(0, i64::saturating_add)) || player.bridge.tagged(who, ANSWERED)? {
        return Ok(None);
    }
    log_info!(LOG, "{who} asks its god for help: the fight goes badly ({} of the party about, with {:.0}% of their life)", near.len(), 100.0 * near.iter().sum::<f64>() / near.len().max(1) as f64);
    cast(player, who, t, PLEA, &cost, who)?;
    for member in &members {
        player.combat.ledger.restored(member, true);
    }
    Ok(Some(Step::Acted("asked a god for help".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_god_is_asked_only_where_the_fight_goes_badly() {
        assert!(badly(&[0.0, 0.0, 0.9, 0.8], 200), "two have fallen");
        assert!(badly(&[0.3, 0.4, 0.2, 0.5], 200), "all are worn down");
        assert!(!badly(&[0.0, 0.8, 0.9, 0.8], 200), "one down is got up by hand");
        assert!(!badly(&[0.0, 0.0, 0.9, 0.8], 20), "the last enemy is nearly dead: the fight is as good as won");
    }
}
