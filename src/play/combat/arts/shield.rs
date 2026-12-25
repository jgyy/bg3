//! Stripping a shield that takes the harm out of so many blows, whatever they are.
//!
//! Orin, the Slayer in Bhaal's temple, and the Death's Heads of Bhaal bear one: each charge of it turns the next harm done to its
//! bearer into a single point and is gone with it (`DEATHSHEAD_UNSTOPPABLE_n` in the game's data), and while her reapers chant, Orin has
//! seven anew every round. A great blow goes to waste on a charge; magic missiles never miss and each dart takes one, so a caster throws
//! those first, from a slot that has as many darts as there are charges, and the blows that follow tell (bg3.wiki, Unstoppable).
//!
//! And the shield the party gives: a cleric's sanctuary over whom a fight is fought for ([`ward`]).

use serde_json::{json, Value};

use super::throne::{WARD, WARD_REACH};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::budget::{dearest, Cooldown, Cost};
use crate::play::combat::tactics::{healths, Foe, SPELL_RANGE};
use crate::play::combat::{can_cast, cast, kit, Turn, LOG};
use crate::play::{Player, Step};

/// Parts of the names of those who bear such a shield.
const SHIELDED: [&str; 2] = ["S_GLO_Orin", "DeathsHead"];
/// The shield's status, a number of charges after it, and the most charges there are.
const CHARGED: (&str, i64) = ("DEATHSHEAD_UNSTOPPABLE_", 12);
/// The spell of many sure darts.
const DARTS: &str = "Projectile_MagicMissile";
/// Its scroll.
pub(in crate::play::combat) const DARTS_SCROLL: &str = "LOOT_SCROLL_MagicMissile_945cd4f0-991b-4663-b72e-790d49fee27e";
/// How many charges a shield has at least for a spell to be spent on it (the fighters' blows take the last one or two).
const WORTH: i64 = 3;
/// How many darts the spell throws from a slot of the first level, less one: each level more throws one more.
const BARE: i64 = 2;
/// The highest slot spent on it.
const HIGHEST: i64 = 5;

/// How many charges the shield of the enemy called `name` has left.
fn charges(player: &Player, name: &str) -> Result<i64, BridgeError> {
    let asks: Vec<Value> = (1..=CHARGED.1).map(|n| json!({ "query": "HasActiveStatus", "args": [name, format!("{}{n}", CHARGED.0), null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    Ok((1..=CHARGED.1).zip(&answers).filter(|(_, a)| a.pointer("/args/2").and_then(Value::as_i64) == Some(1)).map(|(n, _)| n).max().unwrap_or(0))
}

/// The slot whose darts are as many as `charges`, as far as one is spent on it.
fn slot_for(charges: i64) -> i64 {
    (charges - BARE).clamp(1, HIGHEST)
}

/// Has the caster `who` throw magic missiles, its own or a scroll's, at an enemy of `foes` in reach whose shield has charges enough;
/// whether it did.
pub(in crate::play::combat) fn strip(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<bool, BridgeError> {
    let Some(foe) = foes.iter().find(|e| e.seen && !e.asleep && e.distance <= SPELL_RANGE && SHIELDED.iter().any(|s| e.name.contains(s))) else { return Ok(false) };
    let left = charges(player, &foe.name)?;
    if left < WORTH {
        return Ok(false);
    }
    if let Some(cost) = can_cast(player, who, t, DARTS, 0.0)? {
        let cost = dearest(player, who, &cost, slot_for(left))?;
        log_info!(LOG, "{who} throws magic missiles at {}, whose shield has {left} charges", foe.name);
        cast(player, who, t, DARTS, &cost, &foe.name)?;
        return Ok(true);
    }
    if t.actions == 0 || t.silenced || player.bridge.items_in_inventories(&[(DARTS_SCROLL, who)])?.into_iter().flatten().next().is_none() {
        return Ok(false);
    }
    log_info!(LOG, "{who} reads a scroll of magic missiles at {}, whose shield has {left} charges", foe.name);
    let cost = Cost { action: true, range: Some(SPELL_RANGE), concentration: false, cooldown: Cooldown::None, ..Cost::default() };
    cast(player, who, t, DARTS, &cost, &foe.name)?;
    kit::spend(player, who, DARTS_SCROLL)?;
    Ok(true)
}

/// How many enemies in sight make it worth a slot to ward whom the fight is fought for.
const MANY: usize = 2;

/// Which of those the fight is fought for is warded first: the weakest who stands within reach with no ward on it (each: the share of its life and how far off it is, None for the dead;
/// and whether it is warded).
fn weakest(kept: &[(Option<(f64, f64)>, bool)]) -> Option<usize> {
    let near = kept.iter().enumerate().filter_map(|(i, (state, warded))| state.filter(|(share, d)| !warded && *share > 0.0 && *d <= WARD_REACH).map(|(share, _)| (i, share)));
    near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
}

/// Has `who` lay a sanctuary over one the fight is fought for, who is none of the party, where enough of the `foes` are about: nobody strikes it while it strikes nobody. (Rugan, of nineteen
/// hit points, was dead in the first round or the second four times over, with the cleric's blessing on the fighters, 2026-12-25.)
pub(in crate::play::combat) fn ward(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    let kept = player.combat.guarded.clone();
    if kept.is_empty() || t.bonus == 0 || foes.iter().filter(|e| e.seen && !e.asleep).count() < MANY || t.used.iter().any(|u| u == WARD.0) {
        return Ok(None);
    }
    let Some(cost) = can_cast(player, who, t, WARD.0, 0.0)? else { return Ok(None) };
    let mut states = Vec::new();
    for (one, state) in kept.iter().zip(healths(player, who, &kept)?) {
        states.push((state.map(|(share, d, _)| (share, d)), player.bridge.has_status(one, WARD.1)?));
    }
    let Some(one) = weakest(&states).map(|i| kept[i]) else { return Ok(None) };
    log_info!(LOG, "{who} lays a sanctuary over {one}, for whom the fight is fought");
    t.used.push(WARD.0.to_string());
    cast(player, who, t, WARD.0, &cost, one)?;
    Ok(Some(Step::Acted("warded whom the fight is fought for".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slot_has_as_many_darts_as_the_shield_has_charges() {
        assert_eq!((slot_for(3), slot_for(7), slot_for(12)), (1, 5, 5));
    }

    #[test]
    fn the_weakest_within_reach_is_warded_and_no_one_twice() {
        assert_eq!(weakest(&[(Some((0.9, 5.0)), false), (Some((0.4, 12.0)), false), (Some((0.1, 40.0)), false), (None, false)]), Some(1));
        assert_eq!(weakest(&[(Some((0.4, 5.0)), true), (Some((0.0, 5.0)), false)]), None, "warded already, and down");
    }
}
