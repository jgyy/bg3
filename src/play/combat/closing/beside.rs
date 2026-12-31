//! The allies who fight beside the party and are not of it (the Harpers and the Flaming Fists storming Moonrise): which of them needs a healing word, and which
//! of their dead a scroll raises.

use serde_json::{json, Value};

use super::tactics::{self, healths, undead, word_tells, HEAL_RANGE, LIFELESS};
use crate::bridge::osi::{flat_distance, guid, same};
use crate::bridge::BridgeError;
use crate::play::Player;

/// An ally fighting beside the party (not of it: the Harpers storming Moonrise) at `low` of its life or less, the one nearest death
/// first, within a healing word's reach.
pub(in crate::play::combat) fn ally_in_need(player: &Player, who: &str, low: f64) -> Result<Option<String>, BridgeError> {
    let Some((_, _, around)) = &player.combat.around else { return Ok(None) };
    let others: Vec<&String> = around.iter().filter(|c| !same(c, who) && !LIFELESS.iter().any(|l| c.contains(l)) && !crate::play::party::teammate(player, c)).collect();
    if others.is_empty() {
        return Ok(None);
    }
    let asks: Vec<Value> = others.iter().flat_map(|c| [json!({ "query": "IsAlly", "args": [who, c, null] }), json!({ "query": "IsInCombat", "args": [c, null] })]).collect();
    let answers = player.bridge.batch(&asks)?;
    let yes = |k: usize, at: &str| answers.get(k).and_then(|a| a.pointer(at)).and_then(Value::as_i64) == Some(1);
    // (No healing word tells on the undead, by the spell's own terms: the ghouls Shadowheart had called up drew the last three of hers before Ansur, 2026-12-28.)
    let friends: Vec<&str> = others.iter().enumerate().filter(|(i, c)| yes(2 * i, "/args/2") && yes(2 * i + 1, "/args/1") && !undead(c)).map(|(_, c)| c.as_str()).collect();
    let shares = healths(player, who, &friends)?;
    let need = friends.iter().zip(shares).filter_map(|(c, state)| state.filter(|&(share, d, max)| share <= low && d <= HEAL_RANGE && word_tells(share, max)).map(|(share, ..)| (share, c)));
    Ok(need.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, c)| c.to_string()))
}

/// The names the soldiers called into the last battle bear (Act3c_END_AllyAbilities.txt): a scroll raises none of them (one was read over
/// a Flaming Fist atop the brain in vain, 2026-12-17), and the company's allies bear none of these.
/// (Nor the dead that lay about the Nautiloid's helm before its fight: two scrolls each time it was fought, 2026-12-23. Nor the mind flayers who die in it, as the ship goes down with them: one more, 2026-12-24. Nor the intellect devourers the Emperor sends into the intermezzo's camp, left behind there with the camp as the party takes the portal: two scrolls
/// were read over two of them, 2026-12-20.)
const CALLED_IN: [&str; 11] = [
    "S_MOO_AssaultFlamingFist",
    "Helm_Dead_",
    "S_TUT_Helm_",
    "Helm_MindFlayer_Dead",
    "S_END_",
    "S_LOW_Guildhall_Zhent_Mercenary",
    "S_LOW_Guildhall_Bodyguard",
    "S_MOO_AssaultHarper",
    "S_HAV_HavenOutcasts_",
    // (The goblins Ketheric had judged are no enemies of the party's, but the Harpers' all the same: one was raised three times over, and struck down by Jaheira each time, 2026-12-31.)
    "S_MOO_ExecutionGoblin_",
    "Intellect_Devourer_",
];

/// The allies who fought beside the party (not of it, and none of the summoned, who go when they fall) and lie dead in this fight,
/// nearest `who` first: a scroll of revivify is read over them as over the party's own.
pub(in crate::play::combat) fn fallen_beside(player: &Player, who: &str) -> Result<Vec<String>, BridgeError> {
    match &player.combat.around {
        Some((_, _, around)) => fallen_of(player, who, around),
        None => Ok(Vec::new()),
    }
}

/// How near one of the fallen an enemy that stands strikes it down again before anybody has a turn, in metres: its walk and its reach.
const STRUCK_AGAIN: f64 = 9.0;

/// Those of [`fallen_beside`] `who` may raise in the fight: each once, and none an enemy still stands near. (A Gondian of the Foundry's laboratory was raised at the Banites' feet and dead again six
/// seconds later, the scroll and Shadowheart's action gone: such a one is raised when the fight is won, 2026-12-30.)
pub(in crate::play::combat) fn raised_now(player: &mut Player, who: &str) -> Result<Vec<String>, BridgeError> {
    let mut dead = fallen_beside(player, who)?;
    dead.retain(|one| !player.combat.helped.contains_key(guid(one)));
    if dead.is_empty() {
        return Ok(dead);
    }
    let foes = tactics::foes(player, who)?;
    let mut safe = Vec::new();
    for one in dead {
        if player.bridge.position(&one)?.is_some_and(|at| foes.iter().all(|f| f.asleep || flat_distance(f.at, at) > STRUCK_AGAIN)) {
            safe.push(one);
        }
    }
    Ok(safe)
}

/// Those of `around` who fought beside the party and lie dead, nearest `who` first.
pub(in crate::play) fn fallen_of(player: &Player, who: &str, around: &[String]) -> Result<Vec<String>, BridgeError> {
    let others: Vec<&String> =
        around.iter().filter(|c| !same(c, who) && !LIFELESS.iter().any(|l| c.contains(l)) && !CALLED_IN.iter().any(|p| c.starts_with(p)) && !crate::play::party::teammate(player, c)).collect();
    if others.is_empty() {
        return Ok(Vec::new());
    }
    let asks: Vec<Value> = others
        .iter()
        .flat_map(|c| {
            [
                json!({ "query": "IsDead", "args": [c, null] }),
                json!({ "query": "IsAlly", "args": [who, c, null] }),
                json!({ "query": "IsSummon", "args": [c, null] }),
                json!({ "query": "GetDistanceTo", "args": [who, c, null] }),
            ]
        })
        .collect();
    let answers = player.bridge.batch(&asks)?;
    let number = |k: usize, at: &str| answers.get(k).and_then(|a| a.pointer(at)).and_then(Value::as_i64);
    let mut dead: Vec<(f64, String)> = others
        .iter()
        .enumerate()
        .filter(|(i, _)| number(4 * i, "/args/1") == Some(1) && number(4 * i + 1, "/args/2") == Some(1) && number(4 * i + 2, "/args/1") == Some(0))
        .map(|(i, c)| (answers.get(4 * i + 3).and_then(|a| a.pointer("/args/2")).and_then(Value::as_f64).unwrap_or(f64::MAX), c.to_string()))
        .collect();
    dead.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(dead.into_iter().map(|(_, c)| c).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_healing_word_goes_to_whoever_is_near_death_however_many_hit_points_it_has() {
        assert!(word_tells(0.05, 131.0), "the Dark Urge at a twentieth of its life, Moonrise's hall");
        assert!(word_tells(0.0, 200.0), "down");
        assert!(!word_tells(0.38, 200.0), "eight points of two hundred tell nothing yet");
        assert!(word_tells(0.38, 60.0), "of sixty they do");
    }

    #[test]
    fn no_scroll_is_read_over_the_soldiers_who_storm_moonrise() {
        assert!(CALLED_IN.iter().any(|p| "S_MOO_AssaultFlamingFist_003_68bd5a16-ca4b-4108-9ba5-9d16bda5f108".starts_with(p)));
    }
}
