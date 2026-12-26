//! The one who lays hold of the crown atop the brain, kept from its enemies till the hold is made good.
//!
//! The domination is cast from six metres and takes effect as its caster's next turn begins. Till then the caster can do nothing, the cast has ended its sanctuary, and the game marks
//! it as whom its enemies strike first (`END_KARSUSCOMPULSION_CHANNEL`: `AI_PREFERRED_TARGET`). So it goes there unseen, and is made unseen again by whoever stands by it once it has
//! cast: what cannot be seen is not aimed at. (The Emperor held the crown with the whole party down about him, and fell before his turn came, 2026-12-24.)

use serde_json::json;

use super::{casts_there, walk_nearer};
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::budget::{Cooldown, Cost};
use crate::play::combat::tactics::{self, Bonus};
use crate::play::combat::{arts, cast, ending, kit, shaped, Turn, BESIDE, LOG};
use crate::play::story::walkthrough::{urge, Objective};
use crate::play::{story, Player, Step};

/// The status of one who holds the crown.
const HOLDS: &str = "END_KARSUSCOMPULSION_CHANNEL";
/// The scroll that makes unseen whom it is read over, what it casts, and the status: neither blow nor hurt ends it, and a spell of one's own need not.
const VEIL: (&str, &str, &str) = ("LOOT_SCROLL_Invisibility_Greater_795e4282-27c3-4177-b532-9e6559a26531", "Target_Invisibility_Greater", "GREATER_INVISIBILITY");
/// The potion that does it for its drinker, till they cast or are hurt.
const POTION: &str = "CONS_Potion_Invisible_A_809d5026-4896-4b3a-986e-95da58da77e2";
/// The bond that has half of what hurts one hurt its caster, and the status it leaves.
const BOND: (&str, &str) = ("Target_WardingBond", "WARDING_BOND");
/// The sanctuary, what it leaves, and what its end leaves for a turn, in which it cannot be cast anew.
const SANCTUARY: (&str, &str, &str) = ("Target_Sanctuary", "SANCTUARY", "SANCTUARY_BLOCK");
/// The share of its life one has at least to take half of another's hurt.
const BEARS: f64 = 0.5;
/// How near one stands to read the scroll over another, the walk up of the engine's own in it, in metres.
const TOUCH: f64 = 3.0;
/// How far off the crown at most one gets to it and casts within a turn, in metres.
const ONE_TURN: f64 = 24.0;
/// How far off one is flown to rather than walked to, in metres.
const FLOWN: f64 = 6.0;

/// Whether `who` is unseen.
pub(in crate::play::combat) fn unseen(player: &Player, who: &str) -> Result<bool, BridgeError> {
    for status in story::INVISIBLE.iter().chain(std::iter::once(&VEIL.2)) {
        if player.bridge.has_status(who, status)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the turn of `kept` runs now, with its action unspent or under way: it may lay hold of the crown yet.
fn about_to(player: &Player, kept: &str) -> bool {
    player.state.turns.iter().any(|on| same(on, kept)) && player.combat.turn.iter().any(|(on, t)| same(on, kept) && t.ready.is_none() && (t.actions > 0 || t.doing.is_some()))
}

/// Whether the fight's `objective` has somebody hold the crown.
fn crowned(objective: Option<&'static Objective>) -> Option<&'static Objective> {
    // (Nor one whose spell wins somebody over: that is Rolan's, in his master's tower.)
    objective.filter(|o| !o.casts.is_empty() && !o.wards.is_empty() && o.won_over.is_empty())
}

/// Whether the hold `who` has of the crown for the fight's `objective` is made good: its next turn has come with the hold still on it, or what the hold is for is there already. Nothing is
/// cast then. (The game makes it good as `who` is given over to the player: who shares the turn with another is selected for it.)
pub(super) fn made_good(player: &mut Player, who: &str, objective: Option<&'static Objective>) -> Result<bool, BridgeError> {
    let Some(o) = crowned(objective) else { return Ok(false) };
    if !casts_there(player, who, o, None)? {
        return Ok(false);
    }
    if player.bridge.has_status(who, HOLDS)? {
        if !ending::selected(player, who)? {
            player.bridge.control(who)?;
        }
        return Ok(true);
    }
    let Some(level) = player.state.level.clone() else { return Ok(false) };
    story::walkthrough::progress::done(player, who, &level, o)
}

/// How many of the thing made from `template` the party carries, and one of them for `who`: its own, else another's, handed over (a player hands things over in a fight at no cost).
fn at_hand(player: &mut Player, who: &str, template: &'static str) -> Result<(usize, Option<String>), BridgeError> {
    let members = story::party(player)?;
    let held = player.bridge.items_in_inventories(&members.iter().map(|m| (template, m.as_str())).collect::<Vec<_>>())?;
    let packs = held.iter().flatten().count();
    let own = members.iter().zip(&held).find(|(m, _)| same(m, who)).and_then(|(_, item)| item.clone());
    if own.is_some() {
        return Ok((packs, own));
    }
    let Some(item) = held.into_iter().flatten().next() else { return Ok((0, None)) };
    player.bridge.call("ToInventory", &[json!(item), json!(who), json!(1), json!(0), json!(0)])?;
    Ok((packs, Some(item)))
}

/// Makes `who`, on its way to the crown and done with its walk for this turn, unseen till the next: the potion with its bonus action, else the scroll with its action, where the party has
/// another for when the crown is held. The step, if one was taken.
pub(in crate::play::combat) fn hide(player: &mut Player, who: &str, t: &mut Turn) -> Result<Option<Step>, BridgeError> {
    if unseen(player, who)? || player.bridge.has_status(who, HOLDS)? {
        return Ok(None);
    }
    if t.bonus > 0 && !t.used.iter().any(|u| u == POTION) {
        if let (_, Some(potion)) = at_hand(player, who, POTION)? {
            t.used.push(POTION.to_string());
            return super::take_bonus(player, who, t, Bonus::Use(potion, "a potion of invisibility: nobody aims at it on its way", false)).map(Some);
        }
    }
    if t.actions > 0 && !t.silenced && !t.used.iter().any(|u| u == VEIL.1) {
        if let (2.., Some(_)) = at_hand(player, who, VEIL.0)? {
            return read(player, who, t, who).map(Some);
        }
    }
    Ok(None)
}

/// Has `who` read the scroll over `whom`.
fn read(player: &mut Player, who: &str, t: &mut Turn, whom: &str) -> Result<Step, BridgeError> {
    log_info!(LOG, "{who} reads a scroll of {} over {whom}: what is not seen is not aimed at", VEIL.1);
    t.used.push(VEIL.1.to_string());
    let cost = Cost { action: true, concentration: true, cooldown: Cooldown::None, ..Cost::default() };
    t.walk_up = true;
    cast(player, who, t, VEIL.1, &cost, whom)?;
    t.walk_up = false;
    kit::spend(player, who, VEIL.0)?;
    Ok(Step::Acted(format!("made {whom} unseen")))
}

/// Has `who` see to the one the fight's `objective` wants at the crown before anything else it does this turn: a sanctuary over them on their way, and once they hold it the scroll read over
/// them, or the bond that shares their hurt. The step, if one was taken.
pub(in crate::play::combat) fn keep(player: &mut Player, who: &str, t: &mut Turn, objective: Option<&'static Objective>, movement: f64) -> Result<Option<Step>, BridgeError> {
    if let Some(step) = super::spoils::take(player, who, t, movement)? {
        return Ok(Some(step));
    }
    let Some(o) = crowned(objective).filter(|_| t.blows == 0 && !t.silenced) else { return Ok(None) };
    // (The party's own only: a deva, handed the scroll as the first whose turn it was, read it over itself, 2026-12-24.)
    if casts_there(player, who, o, None)? || shaped() && urge::is(who) || !story::party(player)?.iter().any(|member| same(member, who)) {
        return Ok(None);
    }
    for &kept in o.guard.iter().filter(|kept| **kept != story::HOST && !same(kept, who)) {
        let Some(d) = player.bridge.distance(who, kept)?.filter(|_| player.bridge.hitpoints(kept).ok().flatten().is_some_and(|hp| hp > 0)) else { continue };
        if !player.bridge.has_status(kept, HOLDS)? {
            // (Whose turn runs beside this one's and who has the crown in a turn's reach goes first, and the cast is waited for: the scroll read before it is ended by it.)
            if t.actions > 0 && about_to(player, kept) && o.casts.iter().any(|(_, on)| player.bridge.distance(kept, on).ok().flatten().is_some_and(|far| far <= ONE_TURN)) {
                return Ok(Some(Step::Waited(format!("{kept} lays hold of the crown first"))));
            }
            let free =
                t.bonus > 0 && player.bridge.has_spell(who, SANCTUARY.0)? && !unseen(player, kept)? && !player.bridge.has_status(kept, SANCTUARY.1)? && !player.bridge.has_status(kept, SANCTUARY.2)?;
            if let Some(cost) = if free { super::can_cast(player, who, t, SANCTUARY.0, 0.0)?.filter(|cost| d <= cost.range.unwrap_or(tactics::SPELL_RANGE)) } else { None } {
                log_info!(LOG, "{who} lays a sanctuary over {kept}, for {}", o.name);
                cast(player, who, t, SANCTUARY.0, &cost, kept)?;
                return Ok(Some(Step::Acted(format!("cast {} on {kept}", SANCTUARY.0))));
            }
            continue;
        }
        if t.actions == 0 || unseen(player, kept)? {
            continue;
        }
        let scroll = !t.used.iter().any(|u| u == VEIL.1) && !tactics::raging(player, who)? && at_hand(player, who, VEIL.0)?.1.is_some();
        let bond = !scroll && player.bridge.has_spell(who, BOND.0)? && !player.bridge.has_status(kept, BOND.1)? && tactics::health(player, who)?.is_some_and(|share| share >= BEARS);
        if !scroll && !bond {
            continue;
        }
        if d > TOUCH {
            let Some(at) = player.bridge.position(kept)? else { continue };
            if d > FLOWN && arts::over_to(player, who, t, kept, at, movement)? || walk_nearer(player, who, t, kept, at, d, BESIDE, movement)? {
                return Ok(Some(Step::Acted(format!("went over to {kept}, who holds the crown"))));
            }
            continue;
        }
        if scroll {
            return read(player, who, t, kept).map(Some);
        }
        if let Some(cost) = super::can_cast(player, who, t, BOND.0, 0.0)? {
            log_info!(LOG, "{who} shares the hurt of {kept}, who holds the crown");
            t.walk_up = true;
            cast(player, who, t, BOND.0, &cost, kept)?;
            t.walk_up = false;
            return Ok(Some(Step::Acted(format!("cast {} on {kept}", BOND.0))));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_fight_for_the_crown_has_somebody_hold_it() {
        let line = story::walkthrough::MAIN_LINE;
        let named: Vec<&str> = line.iter().filter(|o| crowned(Some(o)).is_some() && o.level == "END_Main").map(|o| o.name).collect();
        assert_eq!(named, ["dominate the crown atop the brain"]);
        assert!(crowned(None).is_none());
    }
}
