//! What a fight is made to give beside its victory: the achievements earned by how an enemy falls, tried in passing while the campaign lacks them and
//! never at the fight's cost ("although i have gotten all steam achievements, make sure all achievements are properly coded there thanks", the user,
//! 2026-12-24).

mod fists;
mod shove;
mod tipple;

use super::super::tactics::{Bonus, Foe};
use super::super::Turn;
use crate::bridge::osi::Pos;
use crate::bridge::BridgeError;
use crate::play::Player;

pub(in crate::play::combat) use fists::{armed_again, fists};

/// The bonus action `who` (standing at `here`), with nothing better to do with it, spends on one of them, if any.
pub(in crate::play::combat) fn spare_bonus(player: &mut Player, who: &str, t: &Turn, foes: &[Foe], here: Pos) -> Result<Option<Bonus>, BridgeError> {
    if let Some(shoved) = shove::over_the_edge(player, who, t, foes, here) {
        return Ok(Some(shoved));
    }
    tipple::tipple(player, who, foes)
}
