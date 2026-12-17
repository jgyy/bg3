//! The powers the tadpoles give, beside the flight ([`super::reach`]), those that strike a crowd (`blasts`: the mind blast, the
//! black hole) and those taken as reactions (the menus'): each takes the action, so each is used where it does more than the blows
//! it costs. (What each does is in the game's data; bg3.wiki/wiki/Illithid_powers.)
//! - before any blow ([`first`]): half of one's own life given to one of the party down or nearly, by one with life to spare; a
//!   strong enemy laid open to every kind of harm (perilous stakes), its guard and its will broken (imperil); a crowd frightened out
//!   of its aim (stage fright) or thrown off (repulsor);
//! - where nothing is within reach this turn ([`idle`]): the mind's overload (a die of psychic harm more with every blow for ten
//!   turns), the thralls' shield on whoever is hurt most.

use crate::bridge::osi::{flat_distance, same};
use crate::bridge::BridgeError;
use crate::play::combat::budget::Cost;
use crate::play::combat::tactics::{self, Foe};
use crate::play::combat::{can_cast, Turn};
use crate::play::{story, Player};

/// Half of one's own life given to another.
pub(super) const TRANSFUSE: &str = "Target_TAD_TransfuseHealth";
/// An enemy laid open to every kind of harm for three turns.
pub(super) const STAKES: &str = "Target_TAD_PerilousStakes";
/// An enemy's guard and saving throws brought down for five turns.
pub(super) const IMPERIL: &str = "Target_TAD_Imperil";
/// Enemies within six metres of a spot strike wide for three turns.
pub(super) const FRIGHT: &str = "Target_StageFright";
/// Everybody within six metres thrown back.
pub(super) const REPULSOR: &str = "Shout_Repulsor";
/// A die of psychic harm more with every blow for ten turns.
pub(super) const OVERLOAD: &str = "Shout_TAD_PsionicOverload";
/// A shield of ten hit points that stuns those about it when it breaks.
pub(super) const SHIELD: &str = "Target_TAD_ShieldOfThralls";
/// An enemy's wits taken, and life with them.
pub(super) const ABSORB: &str = "Target_TAD_AbsorbIntellect";
/// The status the overload leaves, and the thralls' shield.
const STATUS: (&str, &str) = ("TAD_PSIONIC_OVERLOAD", "TAD_SHIELD_OF_THRALLS");

/// How far most of the powers reach, in metres.
const REACH: f64 = 9.0;
/// How far about a spot, or about oneself, the powers against a crowd tell.
const CROWD: f64 = 6.0;
/// How many make a crowd.
const MANY: usize = 3;
/// How far off a crowd is frightened.
const FAR: f64 = 18.0;
/// How much of its life another has left at most to be given half of one's own.
const DYING: f64 = 0.1;
/// How much life one has left at least to give half of it: the share, and the hit points.
const GIVER: (f64, f64) = (0.55, 80.0);
/// How many hit points an enemy has at least to be worth a turn spent on laying it open.
const STRONG: i64 = 110;

/// The power `who` uses before any blow, whom on and what it costs, if one is worth the action now.
pub(in crate::play::combat) fn first(player: &mut Player, who: &str, t: &Turn, foes: &[Foe]) -> Result<Option<(&'static str, String, Cost)>, BridgeError> {
    if let Some(cost) = can_cast(player, who, t, TRANSFUSE, 0.0)? {
        let members = story::party(player)?;
        let names: Vec<&str> = members.iter().map(String::as_str).collect();
        let states = tactics::healths(player, who, &names)?;
        let own = members.iter().zip(&states).find(|(m, _)| same(m, who)).and_then(|(_, s)| *s);
        if own.is_some_and(|(share, _, max)| share >= GIVER.0 && share * max >= GIVER.1) {
            let dying = members.iter().zip(&states).filter(|(m, _)| !same(m, who)).find(|(_, s)| s.is_some_and(|(share, d, _)| share <= DYING && d <= REACH));
            if let Some((ally, _)) = dying {
                return Ok(Some((TRANSFUSE, ally.clone(), cost)));
            }
        }
    }
    if let Some(strong) = foes.iter().filter(|e| e.seen && !e.asleep && e.distance <= REACH && e.hp >= STRONG).max_by_key(|e| e.hp) {
        for power in [STAKES, IMPERIL] {
            if let Some(cost) = can_cast(player, who, t, power, 0.0)? {
                return Ok(Some((power, strong.name.clone(), cost)));
            }
        }
    }
    if let Some(cost) = can_cast(player, who, t, FRIGHT, 0.0)? {
        // (It frightens enemies alone: whoever of the party stands among them is none the worse.)
        let crowd = foes.iter().filter(|e| e.seen && e.distance <= FAR).map(|e| (foes.iter().filter(|o| flat_distance(o.at, e.at) <= CROWD).count(), e)).max_by_key(|(n, _)| *n);
        if let Some((_, middle)) = crowd.filter(|(n, _)| *n >= MANY) {
            return Ok(Some((FRIGHT, middle.name.clone(), cost)));
        }
    }
    if foes.iter().filter(|e| !e.asleep && e.distance <= CROWD).count() > MANY {
        if let Some(cost) = can_cast(player, who, t, REPULSOR, 0.0)? {
            // (It throws back friends as well: only by one who stands alone among them.)
            let here = player.bridge.position(who)?.unwrap_or_default();
            if tactics::friends(player, who, foes)?.iter().filter(|f| flat_distance(**f, here) <= CROWD).count() <= 1 {
                return Ok(Some((REPULSOR, who.to_string(), cost)));
            }
        }
    }
    Ok(None)
}

/// The power `who` uses where nothing is within its reach this turn, whom on and what it costs, if it has one.
pub(in crate::play::combat) fn idle(player: &mut Player, who: &str, t: &Turn, foes: &[Foe]) -> Result<Option<(&'static str, String, Cost)>, BridgeError> {
    if let Some(cost) = can_cast(player, who, t, ABSORB, 0.0)? {
        if let Some(enemy) = foes.iter().filter(|e| e.seen && !e.asleep && e.distance <= REACH).max_by_key(|e| e.hp) {
            return Ok(Some((ABSORB, enemy.name.clone(), cost)));
        }
    }
    // (Every blow of one who strikes three times a turn: not a caster's one spell.)
    if !tactics::caster(who) && foes.len() >= 2 {
        if let Some(cost) = can_cast(player, who, t, OVERLOAD, 0.0)? {
            if !player.bridge.has_status(who, STATUS.0)? {
                return Ok(Some((OVERLOAD, who.to_string(), cost)));
            }
        }
    }
    if let Some(cost) = can_cast(player, who, t, SHIELD, 0.0)? {
        let members = story::party(player)?;
        let names: Vec<&str> = members.iter().map(String::as_str).collect();
        let states = tactics::healths(player, who, &names)?;
        let mut near: Vec<(f64, &String)> =
            members.iter().zip(states).filter_map(|(m, s)| s.filter(|(share, d, _)| *share > 0.0 && (*d <= REACH || same(m, who))).map(|(share, ..)| (share, m))).collect();
        // (Whom the fight is fought for first, then the worst hurt: the Emperor's shield went on Shadowheart while he made for the crown
        // alone, 2026-12-17.)
        let kept = player.story.current().map_or(&[][..], |o| o.guard);
        near.sort_by(|a, b| kept.iter().any(|k| same(k, b.1)).cmp(&kept.iter().any(|k| same(k, a.1))).then(a.0.total_cmp(&b.0)));
        for (_, ally) in near {
            if !player.bridge.has_status(ally, STATUS.1)? {
                return Ok(Some((SHIELD, ally.clone(), cost)));
            }
        }
    }
    Ok(None)
}
