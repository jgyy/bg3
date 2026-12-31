//! What the party can do in a fight beside its blows and its usual spells:
//! - getting over to an enemy no walk gets to this turn: the flight of the tadpole's power, a githyanki's misty step
//!   ([`mod@reach`]);
//! - silence over an enemy who speaks a chant that kills at its end ([`mod@hush`]);
//! - magic missiles at a shield that takes the harm out of so many blows ([`mod@shield`]);
//! - a cleric's plea to her god where the fight is being lost, and the double she calls up among the enemies ([`mod@plea`]);
//! - the Iron Throne's captives let out, and everybody back aboard before it comes down ([`mod@throne`]);
//! - the Foundry's motivators taken apart before they burn the Gondians ([`mod@fuses`]);
//! - the allies of the whole story, called into the last battle ([`mod@allies`]);
//! - which of them does an enemy no harm ([`mod@elements`]);
//! - the other powers of the tadpoles ([`powers`]; those that strike a crowd are among the blasts, `super::blasts`).
//!
//! (The Farslayer's ambush before Bhaal's temple was lost at the twelfth level, 2026-12-16: the party stood at the edge of
//! a chasm for seven rounds, with a flight of eighteen metres, a misty step and a silence among its spells, none of them
//! ever cast, until his word of power fell.)

mod allies;
mod elements;
mod fuses;
mod hush;
pub(super) mod plea;
mod powers;
mod reach;
mod shield;
mod throne;

use std::time::Instant;

use serde_json::json;

use super::budget::Cost;
use super::{book, Deed, Doing, Turn, ACTION_TIME};
use crate::bridge::osi::{guid, Pos};
use crate::bridge::BridgeError;
use crate::play::{Player, Step};

pub(super) use allies::{call, calls};
pub(super) use elements::{harmed, harms};
pub(super) use fuses::{one_at_a_time, Fuses};
pub(super) use hush::{hush, light, unlit};
pub(super) use plea::{answered, cloak, double, double_first, doubles, plea};
pub(super) use powers::{feast, first, idle};
pub(super) use reach::{flies, footing, metres, over, over_to, stride, WINGS};
pub(super) use shield::{strip, ward, DARTS_SCROLL};
pub(super) use throne::{Rescue, LEVEL as THRONE};

/// Every one of these spells and powers, to be asked about with the others once a turn.
pub(super) const SPELLS: [&str; 28] = [
    plea::CLOAK,
    powers::MEALS[0],
    powers::MEALS[1],
    reach::FLIGHT,
    "Target_MistyStep_Githyanki",
    "Target_MistyStep",
    hush::SILENCE,
    hush::DAYLIGHT,
    plea::PLEA,
    plea::DUPLICITY,
    powers::BLAST,
    powers::GUIDANCE.0,
    powers::TRANSFUSE,
    powers::STAKES,
    powers::IMPERIL,
    powers::FRIGHT,
    powers::REPULSOR,
    powers::OVERLOAD,
    powers::SANCTUARY,
    powers::INSTINCT,
    reach::TUNNEL,
    powers::SHIELD,
    powers::ABSORB,
    throne::DASHES[0],
    throne::DASHES[1],
    throne::DASHES[3],
    throne::WARD.0,
    throne::FIREPROOF.0,
];

/// The dash `who` can take now and what it costs: its own, or the one the game gives those it plays for the party (the Emperor has only
/// that one: he walked nine metres a turn behind the others, who dashed for the crown atop the brain, 2026-12-17).
pub(super) fn dash(player: &mut Player, who: &str, t: &mut Turn) -> Result<Option<(&'static str, Cost)>, BridgeError> {
    for spell in throne::DASHES {
        if let Some(cost) = super::can_cast(player, who, t, spell, 0.0)? {
            return Ok(Some((spell, cost)));
        }
    }
    Ok(None)
}

/// The power that lets the next spell or power be used for none of its slots, dice or points, once a long rest: a passive of its owner's, and what it
/// is written down under once used.
const FREECAST: &str = "TAD_Freecast";
/// The lowest slot it is spent on.
const FREED_FROM: i64 = 3;
/// What else it pays for (`TAD_Freecast` in the game's data: the costs its variant of a spell replaces).
const FREED: [&str; 7] = ["Rage", "BardicInspiration", "ChannelDivinity", "ChannelOath", "KiPoint", "SorceryPoint", "WildShape"];

/// Whether what costs `cost` is worth that power, and paid for by it. (Not what may be used once a rest: that wait stays, by the game's data. The bot took it to be over
/// until 2026-12-25, and used such a thing twice between two rests: "just make sure no cheating is there", the user.)
fn worth_freeing(cost: &Cost) -> bool {
    !cost.on_hit && (cost.slot.is_some_and(|slot| slot >= FREED_FROM) || cost.slot.is_none() && cost.other.iter().any(|name| FREED.contains(&name.as_str())))
}

/// What `who` pays for what it casts now at `cost`: neither slot nor point for the one a long rest its power pays for, which is then written down.
pub(super) fn freed(player: &mut Player, who: &str, cost: &Cost) -> Result<Cost, BridgeError> {
    if !worth_freeing(cost) || player.combat.ledger.spent(who, FREECAST) > 0 || !player.bridge.has_passive(who, FREECAST)? {
        return Ok(cost.clone());
    }
    player.combat.ledger.spent.entry(guid(who).to_string()).or_default().insert(FREECAST.to_string(), 1);
    // (A passive that is toggled on for the next cast: the power was written down and never used before.)
    crate::log_info!(super::LOG, "{who} turns Freecast on for what it casts next");
    player.bridge.call("TogglePassive", &[json!(who), json!(FREECAST)])?;
    Ok(Cost { slot: None, other: Vec::new(), ..cost.clone() })
}

/// Orders `who` to cast `spell` at the spot `at`, and writes down what it costs (see `super::cast`).
pub(super) fn cast_at(player: &mut Player, who: &str, t: &mut Turn, spell: &str, cost: &Cost, at: Pos) -> Result<(), BridgeError> {
    let paid = book(player, who, t, spell, cost)?;
    let order = player.combat.costs.ordered(spell, cost.slot);
    player.bridge.call("UseSpellAtPosition", &[json!(who), json!(order), json!(at[0]), json!(at[1]), json!(at[2]), json!(0)])?;
    t.doing = Some(Doing {
        since: Instant::now(),
        seq: player.state.cursor,
        done: None,
        wait: ACTION_TIME,
        charged: Some((spell.to_string(), paid)),
        deed: Deed::Spell(order),
        action: cost.action,
        at: None,
    });
    Ok(())
}

/// How far `a` is from `b`, height and all, in metres.
pub(super) fn apart(a: Pos, b: Pos) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// What some place's own peril has `who` do before it strikes at anybody: the captives of the Iron Throne let out, the Foundry's lit
/// switches taken apart. None where there is none.
pub(super) fn peril(player: &mut Player, who: &str, t: &mut Turn, movement: f64) -> Result<Option<Step>, BridgeError> {
    match throne::rescue(player, who, t, movement)? {
        None if t.ready.is_none() => fuses::snuff(player, who, t, movement),
        step => Ok(step),
    }
}

#[cfg(test)]
mod tests {
    use super::super::budget::Cooldown;
    use super::*;

    #[test]
    fn freecast_pays_for_slots_and_points_and_not_for_a_rest_s_wait() {
        assert!(worth_freeing(&Cost { slot: Some(5), ..Cost::action() }));
        assert!(!worth_freeing(&Cost { slot: Some(1), ..Cost::action() }), "a slot of the first level is not what it is kept for");
        assert!(worth_freeing(&Cost { other: vec!["Rage".into()], ..Cost::default() }));
        assert!(!worth_freeing(&Cost { cooldown: Cooldown::ShortRest, ..Cost::action() }), "once a rest is once a rest");
        assert!(!worth_freeing(&Cost { other: vec!["SuperiorityDie".into()], on_hit: true, ..Cost::action() }), "the game takes that itself, as the blow lands");
    }
}
