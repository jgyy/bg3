//! The best equipment of each land, gone for by a step of its own once what the party came by was had on the way (see [`crate::play::story::gear::prizes`]).

use super::super::{plain, Done, Goal, Objective};

/// A step that fetches what is left of a land's best equipment.
const fn fetches(name: &'static str, land: &'static str) -> Objective {
    Objective { optional: true, ..plain(name, land, Goal::Prizes, Done::GivenUp(name)) }
}

/// The wild country's, before the road out of it.
pub(crate) const WILDS: &[Objective] = &[fetches("fetch the best equipment left in the wild country", "WLD_Main_A")];

/// The monastery's and the crèche's.
pub(crate) const MONASTERY: &[Objective] = &[fetches("fetch the best equipment left about the monastery", "CRE_Main_A")];

/// The shadow-cursed lands', before Moonrise is stormed.
pub(crate) const SHADOWS: &[Objective] = &[fetches("fetch the best equipment left in the shadow-cursed lands", "SCL_Main_A")];

/// Rivington's and Wyrm's Crossing's, before the bridge.
pub(crate) const RIVINGTON: &[Objective] = &[fetches("fetch the best equipment left about Rivington", "BGO_Main_A")];

/// The Lower City's, before the House of Hope and what comes after it.
pub(crate) const CITY: &[Objective] = &[fetches("fetch the best equipment left in the Lower City", "CTY_Main_A")];
