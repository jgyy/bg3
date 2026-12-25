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
mod plea;
mod powers;
mod reach;
mod shield;
mod throne;

use std::time::Instant;

use serde_json::json;

use super::budget::{Cooldown, Cost};
use super::{book, Deed, Doing, Turn, ACTION_TIME};
use crate::bridge::osi::{guid, Pos};
use crate::bridge::BridgeError;
use crate::play::{Player, Step};

pub(super) use allies::{call, calls};
pub(super) use elements::{harmed, harms};
pub(super) use fuses::Fuses;
pub(super) use hush::hush;
pub(super) use plea::{double, plea};
pub(super) use powers::{feast, first, idle};
pub(super) use reach::{metres, over, over_to, stride, WINGS};
pub(super) use shield::{strip, ward, DARTS_SCROLL};
pub(super) use throne::{Rescue, LEVEL as THRONE};

/// Every one of these spells and powers, to be asked about with the others once a turn.
pub(super) const SPELLS: [&str; 25] = [
    powers::MEALS[0],
    powers::MEALS[1],
    reach::FLIGHT,
    "Target_MistyStep_Githyanki",
    "Target_MistyStep",
    hush::SILENCE,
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
    throne::DASHES[2],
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

/// The power that lets the next of the others be used at no cost, once a long rest: a passive of its owner's, and what it
/// is written down under once used.
const FREECAST: &str = "TAD_Freecast";

/// Whether what `who` casts now at `cost` is the one a long rest that costs it nothing (a spell with a rest to wait for, not a
/// slot: what that power is best spent on), which is then written down.
pub(super) fn free_of_cost(player: &mut Player, who: &str, cost: &Cost) -> Result<bool, BridgeError> {
    if !matches!(cost.cooldown, Cooldown::ShortRest | Cooldown::LongRest) || player.combat.ledger.spent(who, FREECAST) > 0 || !player.bridge.has_passive(who, FREECAST)? {
        return Ok(false);
    }
    player.combat.ledger.spent.entry(guid(who).to_string()).or_default().insert(FREECAST.to_string(), 1);
    // (A passive that is toggled on for the next cast: the power was written down and never used before.)
    crate::log_info!(super::LOG, "{who} turns Freecast on for what it casts next");
    player.bridge.call("TogglePassive", &[json!(who), json!(FREECAST)])?;
    Ok(true)
}

/// Orders `who` to cast `spell` at the spot `at`, and writes down what it costs (see `super::cast`).
pub(super) fn cast_at(player: &mut Player, who: &str, t: &mut Turn, spell: &str, cost: &Cost, at: Pos) -> Result<(), BridgeError> {
    book(player, who, t, spell, cost)?;
    let order = player.combat.costs.ordered(spell, cost.slot);
    player.bridge.call("UseSpellAtPosition", &[json!(who), json!(order), json!(at[0]), json!(at[1]), json!(at[2]), json!(0)])?;
    t.doing = Some(Doing {
        since: Instant::now(),
        seq: player.state.cursor,
        done: None,
        wait: ACTION_TIME,
        charged: Some((spell.to_string(), cost.clone())),
        deed: Deed::Spell(order),
        action: cost.action,
        at: None,
    });
    Ok(())
}

/// How far `a` is from `b`, height and all, in metres.
fn apart(a: Pos, b: Pos) -> f64 {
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
