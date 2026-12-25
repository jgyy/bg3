//! What a member does with a turn in which the enemy there is is left be on purpose (Ansur, till he takes wing: see
//! `super::super::plans::without_ansur`): the party makes itself whole for what comes. A heal on whoever is badly hurt, the ward against the
//! lightning of his nova (18d10 over forty metres, a breath of 12d6 besides), the scrolls it reads on itself, a cure for whoever is
//! scratched, a healing potion. (Those turns were passed with nothing done, and the party went from whole to fallen through two of his
//! flights, 2026-12-23: "go online search for better strategy, spam items if needed", the user.)

use super::super::tactics::{self, Bonus, Foe};
use super::super::{can_cast, cast, closing, plans, Turn, LOG};
use super::{mend, short, spend, ward, MEND};
use crate::bridge::osi::{guid, same};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{Player, Step};

/// The ward against lightning (half of it is taken, as long as its caster keeps its mind on it), and the status it leaves.
pub(in crate::play::combat) const LIGHTNING_WARD: (&str, &str) = ("Target_ProtectionFromEnergy_Lightning", "PROTECTION_FROM_ENERGY_LIGHTNING");
/// The share of its life from which on one of the party is cured in such a turn.
const SCRATCHED: f64 = 0.9;
/// The share of its life from which on one drinks a healing potion in such a turn.
const THIRSTY: f64 = 0.75;
/// How far off the one healed or warded stands at the most, in metres (the engine walks the caster up).
const NEAR: f64 = 9.0;

/// What `who` does with a turn in which `foes` are there and none of them is to be struck; the step, when it finds anything.
pub(in crate::play::combat) fn bide(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    let party = crate::play::story::party(player)?;
    if t.blows > 0 || !party.iter().any(|m| same(m, who)) {
        return Ok(None);
    }
    let names: Vec<&str> = party.iter().map(String::as_str).collect();
    let states = tactics::healths(player, who, &names)?;
    let fares: Vec<(&str, f64, f64)> = names.iter().zip(states).filter_map(|(m, s)| s.map(|(share, d, _)| (*m, share, if same(m, who) { 0.0 } else { d }))).collect();
    if t.actions > 0 && !tactics::raging(player, who)? {
        let badly = fares.iter().filter(|(_, share, d)| *share <= MEND && *d <= NEAR).min_by(|a, b| a.1.total_cmp(&b.1));
        if let (Some((ally, share, _)), Some(cost)) = (badly, can_cast(player, who, t, tactics::HEAL, 0.0)?) {
            log_info!(LOG, "{who} bides its time: {} on {ally}, at {:.0}% of its hit points", tactics::HEAL, 100.0 * share);
            t.walk_up = true;
            cast(player, who, t, tactics::HEAL, &cost, ally)?;
            t.walk_up = false;
            return Ok(Some(Step::Acted(format!("healed {ally}"))));
        }
        if !player.combat.concentrating.contains(guid(who)) {
            if let Some(cost) = can_cast(player, who, t, LIGHTNING_WARD.0, 0.0)? {
                if let Some(ally) = unwarded(player, &fares)? {
                    log_info!(LOG, "{who} bides its time: {ally} is warded against lightning");
                    t.walk_up = true;
                    cast(player, who, t, LIGHTNING_WARD.0, &cost, &ally)?;
                    t.walk_up = false;
                    return Ok(Some(Step::Acted(format!("warded {ally} against lightning"))));
                }
            }
        }
        if let Some(step) = mend(player, who, t, SCRATCHED)? {
            return Ok(Some(step));
        }
        // (Grym is no foe to hold a ward against: each stands at its post for one blow of the hammer.)
        if !t.silenced && !plans::stands(foes) {
            if let Some((scroll, spell, cost, hasted)) = ward(player, who, foes)? {
                log_info!(LOG, "{who} bides its time: a scroll of {spell} is read on itself");
                cast(player, who, t, spell, &cost, who)?;
                spend(player, who, scroll)?;
                if hasted {
                    t.actions += 1;
                }
                return Ok(Some(Step::Acted(format!("read a scroll of {spell} on itself"))));
            }
        }
    }
    if t.bonus > 0 && fares.iter().any(|(m, share, _)| same(m, who) && *share <= THIRSTY) {
        let asked: Vec<(&str, &str)> = tactics::POTIONS.iter().map(|p| (*p, who)).collect();
        let held = player.bridge.items_in_inventories(&asked)?;
        if let Some((potion, item)) = tactics::POTIONS.iter().zip(held).find_map(|(p, item)| item.map(|i| (*p, i))) {
            log_info!(LOG, "{who} bides its time with a drink ({})", short(potion));
            return closing::take_bonus(player, who, t, Bonus::Drink(item)).map(Some);
        }
    }
    Ok(None)
}

/// Whom of the party (`fares`: each one's name, the share of its life it has and how far off it stands) the ward against lightning goes to: one
/// near who is up and has none, the worst off first.
fn unwarded(player: &Player, fares: &[(&str, f64, f64)]) -> Result<Option<String>, BridgeError> {
    let mut near: Vec<&(&str, f64, f64)> = fares.iter().filter(|(_, share, d)| *share > 0.0 && *d <= NEAR).collect();
    near.sort_by(|a, b| a.1.total_cmp(&b.1));
    for (ally, ..) in near {
        if !player.bridge.has_status(ally, LIGHTNING_WARD.1)? {
            return Ok(Some((*ally).to_string()));
        }
    }
    Ok(None)
}
