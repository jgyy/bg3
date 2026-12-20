//! What the pack and the spell book give a turn beyond its blows:
//! - at a hard fight, a burst out of the pack before any blow or spell of one's own: a scroll (a fireball, an ice storm ...) or a
//!   grenade thrown where it catches three enemies or more and none of the party nor of those standing by. The slots are kept for
//!   later, and the scrolls no longer lie unread: Wyll went through the fight with the necromancer's nineteen skeletons holding two
//!   scrolls of fireball, an ice storm, a cone of cold, six flasks of fire and acid, and read one of magic missile, "battle seems
//!   losing, help improve on strategy, use more items, skills, potions, throwables scrolls etc.", the user, 2026-12-20;
//! - with an action nothing was found to strike with, a healing spell laid on whoever of the party is worst off, its caster too:
//!   Shadowheart stood four rounds of that fight at five hit points, her action unspent each time.

use super::super::tactics::{self, Foe};
use super::super::{can_cast, cast, Turn, LOG};
use super::{grenade, hard, scrolls, short, spend};
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{Player, Step};

/// How many enemies a burst out of the pack catches at least to come before a turn's blows.
const VOLLEY: usize = 3;
/// The share of its life one of the party has at the most to be healed with an action nothing else was found for.
const MEND: f64 = 0.6;
/// How far off the one healed stands at the most, in metres (the spell is laid on by touch: the engine walks its caster up).
const MEND_REACH: f64 = 6.0;
/// The healing spell cast with such an action.
const CURE: &str = "Target_CureWounds";

/// Opens `who`'s turn at a hard fight against `foes` with a burst out of its pack, sooner than a blow or a spell of its own: a scroll
/// (read by one in no rage and not silenced) or a grenade (a rage stops no throw) whose burst catches [`VOLLEY`] enemies or more and
/// none of the party. The step, when one was read or thrown.
pub(in crate::play::combat) fn open(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    if t.actions == 0 || !hard(foes) || foes.iter().filter(|e| e.seen && !e.asleep).count() < VOLLEY {
        return Ok(None);
    }
    if !t.silenced && !tactics::raging(player, who)? {
        if let Some((scroll, spell, cost, enemy)) = scrolls::burst(player, who, foes, VOLLEY)? {
            log_info!(LOG, "{who} opens with a scroll of {spell} at {enemy} and those about it");
            player.combat.foes.insert(enemy.clone());
            player.combat.strikes(player.state.round);
            cast(player, who, t, spell, &cost, &enemy)?;
            spend(player, who, scroll)?;
            return Ok(Some(Step::Acted(format!("read a scroll at {enemy}"))));
        }
    }
    if let Some((thrown, spell, cost, enemy)) = grenade(player, who, foes, VOLLEY)? {
        log_info!(LOG, "{who} opens with {} thrown at {enemy} and those about it", short(thrown));
        player.combat.foes.insert(enemy.clone());
        player.combat.strikes(player.state.round);
        cast(player, who, t, spell, &cost, &enemy)?;
        spend(player, who, thrown)?;
        return Ok(Some(Step::Acted(format!("threw a grenade at {enemy}"))));
    }
    Ok(None)
}

/// Whom of `fares` (each one's name, the share of its life it has and how far off it stands) a healing spell with nothing else to
/// do goes to: the one worst off at [`MEND`] of its life or less within [`MEND_REACH`], and that share.
fn worst_off<'a>(fares: &[(&'a str, f64, f64)]) -> Option<(&'a str, f64)> {
    fares.iter().filter(|(_, share, d)| *share <= MEND && *d <= MEND_REACH).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(name, share, _)| (*name, *share))
}

/// Has `who`, its action unspent and nothing found to strike with, lay a healing spell on whoever of the party is worst off (itself
/// too); the step, when it knows one, can pay for it, and somebody near is at [`MEND`] of its life or less.
pub(in crate::play::combat) fn mend(player: &mut Player, who: &str, t: &mut Turn) -> Result<Option<Step>, BridgeError> {
    let Some(cost) = can_cast(player, who, t, CURE, 0.0)? else { return Ok(None) };
    let party = crate::play::story::party(player)?;
    let names: Vec<&str> = party.iter().map(String::as_str).collect();
    let states = tactics::healths(player, who, &names)?;
    let fares: Vec<(&str, f64, f64)> = names.iter().zip(states).filter_map(|(name, state)| state.map(|(share, d, _)| (*name, share, if same(name, who) { 0.0 } else { d }))).collect();
    let Some((ally, share)) = worst_off(&fares) else { return Ok(None) };
    log_info!(LOG, "{who} has nothing to strike at: {CURE} on {ally}, at {:.0}% of its hit points", 100.0 * share);
    t.walk_up = true;
    cast(player, who, t, CURE, &cost, ally)?;
    t.walk_up = false;
    Ok(Some(Step::Acted(format!("cast {CURE} on {ally}"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spare_healing_spell_goes_to_whoever_near_is_worst_off() {
        let fares = [("Wyll", 0.45, 4.0), ("Shadowheart", 0.04, 0.0), ("Karlach", 0.9, 2.0), ("Astarion", 0.02, 30.0)];
        assert_eq!(worst_off(&fares), Some(("Shadowheart", 0.04)), "the nearest death within reach: Astarion is too far off");
        assert_eq!(worst_off(&fares[2..3]), None, "nobody hurt enough");
        assert_eq!(worst_off(&[]), None);
    }
}
