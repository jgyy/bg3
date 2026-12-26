//! "Fists of Fury": an enemy felled with a bare hand. The game gives a bare blow only to one who holds no weapon: one of the strong, an enemy beside it
//! that has no more life than such a blow takes, lays its weapon down (which costs nothing of its turn), strikes, and takes it up again.

use serde_json::{json, Value};

use super::super::super::budget::Cost;
use super::super::super::tactics::{self, Foe};
use super::super::super::{cast, Turn, LOG};
use crate::bridge::osi::{guid, same};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::steam::earned::FISTS_OF_FURY;
use crate::play::story::gear::{bare, text, HANDS};
use crate::play::story::walkthrough::{KARLACH, LAEZEL};
use crate::play::story::NULL_GUID;
use crate::play::{Player, Step};

/// Who strikes so: the strong.
const STRONG: [&str; 2] = [KARLACH, LAEZEL];
/// The bare blow, as the game names it.
const BLOW: &str = "Target_UnarmedAttack";
/// How a fight's spells used keep the blow tried: once a fight by each.
const TRIED: &str = "Target_UnarmedAttack, tried";
/// How near the one struck stands, in metres.
const BESIDE: f64 = 1.9;

/// What a bare blow of one of this strength takes: one, and what the strength adds.
fn takes(strength: i64) -> i64 {
    1 + (strength - 10).div_euclid(2).max(0)
}

/// The enemy of `foes` a blow that takes `most` fells for certain where it hits, beside the striker.
fn frail(foes: &[Foe], most: i64) -> Option<&Foe> {
    foes.iter().filter(|e| e.seen && !e.asleep && e.hp > 0 && e.hp <= most && e.distance <= BESIDE).min_by_key(|e| e.hp)
}

/// Has `who`, one of the strong, fell a nearly dead enemy beside it with a bare hand, once a fight, while the campaign lacks [`FISTS_OF_FURY`]: its weapon laid
/// down first, the blow at the next look. The step, when one of the two is done.
pub(in crate::play::combat) fn fists(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    if t.actions == 0 || !STRONG.iter().any(|s| same(s, who)) {
        return Ok(None);
    }
    // (The least it takes: what most of the turns are over with, before anything is asked of the game.)
    if frail(foes, takes(24)).is_none() || player.steam.had(FISTS_OF_FURY) || player.combat.used.contains(&(guid(who).to_string(), TRIED.to_string())) {
        return Ok(None);
    }
    let strength = player.bridge.query("GetAbility", &[json!(who), json!("Strength"), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)).unwrap_or(10);
    let Some(enemy) = frail(foes, takes(strength)).map(|e| e.name.clone()) else { return Ok(None) };
    let held = text(player, "GetEquippedItem", &[json!(who), json!(HANDS.0), Value::Null], 2)?.filter(|item| !item.is_empty() && !same(item, NULL_GUID));
    if let Some(weapon) = held {
        if player.story.gear.bared.is_some() {
            return Ok(None);
        }
        log_info!(LOG, "{who} lays {weapon} down, to fell {enemy} with a bare hand (the achievement \"{FISTS_OF_FURY}\")");
        bare::lay_down(player, who, weapon)?;
        return Ok(Some(Step::Acted("laid its weapon down".into())));
    }
    log_info!(LOG, "{who} strikes {enemy} with a bare hand");
    player.combat.used.insert((guid(who).to_string(), TRIED.to_string()));
    player.combat.foes.insert(enemy.clone());
    player.combat.strikes(player.state.round);
    let cost = Cost { action: true, range: Some(tactics::MELEE_REACH), ..Cost::default() };
    cast(player, who, t, BLOW, &cost, &enemy)?;
    Ok(Some(Step::Acted(format!("struck {enemy} with a bare hand"))))
}

/// Has `who` take up again the weapon it laid down for [`fists`], the blow struck or its enemy gone; whether it did.
pub(in crate::play::combat) fn armed_again(player: &mut Player, who: &str) -> Result<bool, BridgeError> {
    if !player.story.gear.bared.as_ref().is_some_and(|(whose, _)| same(whose, who)) {
        return Ok(false);
    }
    bare::dress(player)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy of these name, life and distance, seen and awake.
    fn foe(name: &str, hp: i64, distance: f64) -> Foe {
        Foe { name: name.into(), distance, hp, seen: true, at: [0.0; 3], asleep: false, controller: false, level: 1, whole: 12, guard: 0 }
    }

    #[test]
    fn a_bare_hand_fells_only_who_has_no_more_life_than_it_takes() {
        assert_eq!((takes(8), takes(10), takes(19)), (1, 1, 5));
        let foes = [foe("S_Goblin_A", 5, 1.5), foe("S_Goblin_B", 3, 6.0), foe("S_Goblin_C", 4, 1.0), foe("S_Ogre", 59, 1.0)];
        assert_eq!(frail(&foes, 5).map(|e| e.name.as_str()), Some("S_Goblin_C"), "the frailest beside");
        assert!(frail(&foes, 2).is_none());
        assert!(frail(&foes[1..2], 5).is_none(), "not within the hand's reach");
    }
}
