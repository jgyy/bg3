//! A rogue's arts, Astarion's: the sneak attack where it can land, by its dice at his level, and the hiding that makes it land.
//!
//! The game's rule (`Target_SneakAttack`, `Projectile_SneakAttack` and `Interrupt_SneakAttack` of its data): once a turn, with a light blade or a bow, on whoever has another of the party within a
//! metre and a half or is struck with advantage. Struck as a blow of its own it is spent where the blow misses; as the reaction to a blow that has landed it is not, and the other hand's blow may
//! carry it still. ("Make sure all his skills etc all fully coded", the user, 2026-12-30.)

use serde_json::{json, Value};

use super::super::tactics::{self, Bonus, Foe};
use super::super::{can_cast, cast, Turn};
use super::LOG;
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{Player, Step};

/// The sneak attacks as blows of their own: with the blade, and with the bow.
pub(in crate::play::combat) const SNEAKS: [&str; 2] = ["Target_SneakAttack", "Projectile_SneakAttack"];
/// A rogue's hiding, for its bonus action, and the status of who hides.
pub(in crate::play::combat) const HIDE: (&str, &str) = ("Shout_Hide_BonusAction", "SNEAKING");
/// The blow of the other hand.
const OTHER_HAND: &str = "Target_OffhandAttack";
/// The shot of the other hand, with a small crossbow in each.
pub(in crate::play::combat) const OTHER_HANDS_SHOT: &str = "Projectile_OffhandAttack";
/// A Thief's vanishing, once between short rests, for its action, and its status: unseen until it strikes, and that blow struck unawares.
pub(in crate::play::combat) const VANISH: (&str, &str) = ("Shout_SupremeSneak", "SUPREME_SNEAK");
/// How near an enemy another of the party stands for a rogue to strike it unawares, in metres.
const FLANKS: f64 = 1.5;
/// How near an awake enemy leaves nobody the room to hide, in metres.
const IN_THE_WAY: f64 = 3.0;

/// What the dice of a sneak attack come to at this `level`: one of six for every two levels.
pub(super) fn dice(level: i64) -> f64 {
    3.5 * ((level + 1) / 2).max(1) as f64
}

/// The names of those of the party who stand beside one of `foes`, as the numbers of the enemies they stand by.
fn beset(player: &Player, who: &str, foes: &[&Foe]) -> Result<Vec<usize>, BridgeError> {
    let others: Vec<String> = player.story.party.as_ref().map(|(_, party)| party.iter().filter(|m| !same(m, who)).cloned().collect()).unwrap_or_default();
    let pairs: Vec<(usize, &String)> = (0..foes.len()).flat_map(|i| others.iter().map(move |m| (i, m))).collect();
    let asks: Vec<Value> = pairs.iter().map(|(i, m)| json!({ "query": "GetDistanceTo", "args": [m, foes[*i].name, null] })).collect();
    if asks.is_empty() {
        return Ok(Vec::new());
    }
    let near = player.bridge.batch(&asks)?;
    let mut found: Vec<usize> = pairs.iter().zip(near).filter(|(_, a)| a.pointer("/args/2").and_then(Value::as_f64).is_some_and(|d| d <= FLANKS)).map(|((i, _), _)| *i).collect();
    found.dedup();
    Ok(found)
}

/// Whether `who` can strike `enemy` unawares now: another of the party stands beside it, or `who` strikes out of hiding.
pub(in crate::play::combat) fn unawares(player: &Player, who: &str, enemy: &Foe) -> Result<bool, BridgeError> {
    Ok(!beset(player, who, &[enemy])?.is_empty() || player.bridge.has_status(who, HIDE.1)?)
}

/// Whether `who` still has its sneak attack this turn.
fn has_it(player: &mut Player, who: &str, t: &Turn) -> Result<bool, BridgeError> {
    if t.used.iter().any(|u| SNEAKS.contains(&u.as_str())) {
        return Ok(false);
    }
    for sneak in SNEAKS {
        if can_cast(player, who, t, sneak, 0.0)?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the sneak attack is left to the reaction: with a blade in the other hand too and a bonus action for it, two blows may carry it and not the one, and the game sees to it that one does.
/// (The attack ordered by its name spends none of the charge the reaction asks for: with a blow of the other hand after it, a turn had two sneak attacks, which is one more than a player has. Seen
/// at work on Minthara, 2026-12-30: a plain blow of 6 and 9 more, the charge gone from 1 to 0, and back with the next turn.)
pub(in crate::play::combat) fn left_to_the_reaction(player: &mut Player, who: &str, t: &Turn) -> Result<bool, BridgeError> {
    Ok(t.bonus > 0 && can_cast(player, who, t, OTHER_HAND, 0.0)?.is_some())
}

/// Which of `foes` within `reach` a rogue strikes by preference: one that another of the party stands beside, the nearest its end first; None where `who` is no rogue, or has struck so already.
pub(in crate::play::combat) fn prey(player: &mut Player, who: &str, t: &Turn, foes: &[Foe], reach: f64) -> Result<Option<String>, BridgeError> {
    let near: Vec<&Foe> = foes.iter().filter(|e| e.seen && !e.asleep && e.hp > 0 && e.distance <= reach).collect();
    if near.len() < 2 || !has_it(player, who, t)? {
        return Ok(None);
    }
    let beside = beset(player, who, &near)?;
    Ok(beside.into_iter().map(|i| near[i]).min_by_key(|e| e.hp).map(|e| e.name.clone()))
}

/// Which of the foes `near`, in the bow's range, `who` shoots by preference: one that another of the party stands beside, for a shot at it is a sneak attack (see `moves::shot`), the nearest its
/// end first; None where `who` has none to spend.
pub(in crate::play::combat) fn marks(player: &mut Player, who: &str, t: &Turn, near: &[Foe]) -> Result<Option<Foe>, BridgeError> {
    if t.used.iter().any(|u| SNEAKS.contains(&u.as_str())) || can_cast(player, who, t, SNEAKS[1], 0.0)?.is_none() {
        return Ok(None);
    }
    let standing: Vec<&Foe> = near.iter().filter(|e| !e.asleep && e.hp > 0).collect();
    Ok(beset(player, who, &standing)?.into_iter().map(|i| standing[i]).min_by_key(|e| e.hp).cloned())
}

/// Whether `who` has a shot now that is a sneak attack: one of `foes` in sight and in the bow's range, another of the party beside it. Shot then before a scroll is read or a flask thrown. (With
/// Lae'zel beside Orin and twenty-one points of dice on the shot, Astarion read a scroll at her that a rogue's wits seldom make stick, 2026-12-31.)
pub(in crate::play::combat) fn sure_shot(player: &mut Player, who: &str, t: &Turn, foes: &[Foe]) -> Result<bool, BridgeError> {
    let Some(shot) = can_cast(player, who, t, SNEAKS[1], 0.0)? else { return Ok(false) };
    let range = shot.range.unwrap_or(tactics::SPELL_RANGE).min(tactics::SPELL_RANGE);
    let near: Vec<Foe> = foes.iter().filter(|e| e.seen && e.distance <= range).cloned().collect();
    Ok(marks(player, who, t, &near)?.is_some())
}

/// Whether hiding would make a sneak attack of a shot that is none yet: an enemy in sight within `range`, none so near that there is no room to hide, and none beside whom another of the party stands
/// (`beset`: how many).
fn worth_hiding(foes: &[Foe], range: f64, beset: usize) -> bool {
    let awake = || foes.iter().filter(|e| !e.asleep && e.hp > 0);
    beset == 0 && awake().any(|e| e.seen && e.distance <= range) && awake().all(|e| e.distance > IN_THE_WAY)
}

/// The rogue's turn of its own, before anything else is done with its actions: hidden, it shoots one of `foes` unawares; unseen and with nobody of the party beside an enemy, it hides first. The step
/// taken, or None.
pub(in crate::play::combat) fn turn(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], focus: &[&str]) -> Result<Option<Step>, BridgeError> {
    if t.actions == 0 || t.blows > 0 || t.used.iter().any(|u| SNEAKS.contains(&u.as_str())) {
        return Ok(None);
    }
    let Some(shot) = can_cast(player, who, t, SNEAKS[1], 0.0)? else { return Ok(None) };
    let range = shot.range.unwrap_or(tactics::SPELL_RANGE).min(tactics::SPELL_RANGE);
    if player.bridge.has_status(who, HIDE.1)? {
        let near: Vec<Foe> = foes.iter().filter(|e| e.seen && !e.asleep && e.distance <= range).cloned().collect();
        let Some(enemy) = tactics::target(&near, focus, &[], range).cloned() else { return Ok(None) };
        log_info!(LOG, "{who} shoots {} out of hiding ({:.0} m off)", enemy.name, enemy.distance);
        player.combat.foes.insert(enemy.name.clone());
        player.combat.last_target = Some(enemy.name.clone());
        player.combat.strikes(player.state.round);
        t.used.push(SNEAKS[1].to_string());
        cast(player, who, t, SNEAKS[1], &shot, &enemy.name)?;
        return Ok(Some(Step::Acted(format!("shot {} out of hiding", enemy.name))));
    }
    if t.used.iter().any(|u| u == HIDE.0) {
        return Ok(None);
    }
    let Some(cost) = can_cast(player, who, t, HIDE.0, 0.0)? else { return Ok(None) };
    let near: Vec<&Foe> = foes.iter().filter(|e| e.seen && !e.asleep && e.distance <= range).collect();
    if !worth_hiding(foes, range, beset(player, who, &near)?.len()) || seen(player, who, foes)? {
        return Ok(None);
    }
    log_info!(LOG, "{who}, whom no enemy sees, hides to strike unawares");
    t.used.push(HIDE.0.to_string());
    cast(player, who, t, HIDE.0, &cost, who)?;
    Ok(Some(Step::Acted("hid".into())))
}

/// What a bonus action is still good for with no enemy in reach of a blade: the other hand's shot, or a place to hide for the next turn's first blow.
pub(in crate::play::combat) fn from_afar(player: &Player, who: &str, t: &Turn, foes: &[Foe], focus: &[&str]) -> Result<Option<Bonus>, BridgeError> {
    // (Not after a sneak attack ordered by its name: the reaction would add a second to it.)
    let struck = t.used.iter().any(|u| SNEAKS.contains(&u.as_str()));
    if let Some(cost) = can_cast(player, who, t, OTHER_HANDS_SHOT, 0.0)?.filter(|_| !struck) {
        let range = cost.range.unwrap_or(tactics::SPELL_RANGE).min(tactics::SPELL_RANGE);
        let near: Vec<Foe> = foes.iter().filter(|e| e.seen && !e.asleep && e.distance <= range).cloned().collect();
        if let Some(enemy) = tactics::target(&near, focus, &[], range) {
            return Ok(Some(Bonus::Spell(OTHER_HANDS_SHOT, enemy.name.clone(), cost)));
        }
    }
    let hidden = player.bridge.has_status(who, HIDE.1)? || t.used.iter().any(|u| u == HIDE.0);
    let Some(cost) = can_cast(player, who, t, HIDE.0, 0.0)?.filter(|_| !hidden && foes.iter().any(|e| !e.asleep)) else { return Ok(None) };
    if foes.iter().any(|e| !e.asleep && e.distance <= IN_THE_WAY) || seen(player, who, foes)? {
        return Ok(None);
    }
    Ok(Some(Bonus::Spell(HIDE.0, who.to_string(), cost)))
}

/// Has a Thief with nothing to strike at vanish till its next turn, for the action it has no other use for.
pub(in crate::play::combat) fn vanishes(player: &mut Player, who: &str, t: &mut Turn) -> Result<bool, BridgeError> {
    let Some(cost) = can_cast(player, who, t, VANISH.0, 0.0)? else { return Ok(false) };
    if player.bridge.has_status(who, VANISH.1)? {
        return Ok(false);
    }
    log_info!(LOG, "{who} has nothing to strike at: it vanishes, to strike unawares next");
    cast(player, who, t, VANISH.0, &cost, who)?;
    Ok(true)
}

/// Brings whoever of the party hid in a fight out of it once it is over: who hides walks at a slow pace.
pub(in crate::play::combat) fn comes_out(player: &mut Player) -> Result<(), BridgeError> {
    let Some(member) = player.combat.hid.take() else { return Ok(()) };
    if player.bridge.has_status(&member, HIDE.1)? {
        log_info!(LOG, "no fight is on: {member} comes out of hiding");
        player.bridge.call("RemoveStatus", &[json!(member), json!(HIDE.1), json!(member)])?;
    }
    Ok(())
}

/// Whether one of `foes` sees `who`.
fn seen(player: &Player, who: &str, foes: &[Foe]) -> Result<bool, BridgeError> {
    let asks: Vec<Value> = foes.iter().filter(|e| !e.asleep && e.hp > 0).map(|e| json!({ "query": "CanSee", "args": [e.name, who, null] })).collect();
    Ok(!asks.is_empty() && player.bridge.batch(&asks)?.iter().any(|a| a.pointer("/args/2").and_then(Value::as_i64) == Some(1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sneak_attack_grows_by_a_die_every_other_level() {
        assert_eq!([1, 2, 3, 5, 11, 12].map(dice), [3.5, 3.5, 7.0, 10.5, 21.0, 21.0]);
    }

    #[test]
    fn hiding_is_for_a_shot_that_would_be_no_sneak_attack() {
        let foe = |distance: f64, seen: bool| Foe { name: "S_One".into(), distance, seen, hp: 20, at: [0.0; 3], asleep: false, controller: false, level: 1, whole: 20, guard: 12 };
        assert!(worth_hiding(&[foe(12.0, true)], 18.0, 0));
        assert!(!worth_hiding(&[foe(12.0, true)], 18.0, 1), "one of the party stands beside it: it is struck unawares as it is");
        assert!(!worth_hiding(&[foe(25.0, true)], 18.0, 0), "out of the bow's range");
        assert!(!worth_hiding(&[foe(12.0, false)], 18.0, 0), "nobody to shoot at");
        assert!(!worth_hiding(&[foe(12.0, true), foe(2.0, true)], 18.0, 0), "one in the way");
    }
}
