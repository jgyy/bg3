//! Whoever of the party is hard pressed: a caster gets clear of the enemies beside it once its spell is cast, whoever heals from afar goes to where the
//! fallen is within its word, and the enemies at one who lies down, or at a caster near it, are struck before the others.
//!
//! (A sorcerer of the storm has a flight of nine metres for its bonus action after each spell from a slot, and no enemy strikes at it as it goes:
//! bg3.wiki/wiki/Storm_Sorcery. The Dark Urge, one, stood between two smiting guards of Moonrise's warehouse and lay down after their first round, twenty-eight
//! metres from the others, who went for a floating eye the round after, 2026-12-23: "dark urge low on hp fix it", the user, the same day.)

use super::party::strays;
use super::{standing, walk_nearer, HEALING_WORD, TRIFLING};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::deeds::Deed;
use crate::play::combat::tactics::{self, Foe, HEAL_RANGE};
use crate::play::combat::{arts, can_cast, mind, Doing, Turn, LOG};
use crate::play::{story, Player};

/// How near an enemy presses a caster, in metres (its reach, and the step it takes to it).
const PRESSES: f64 = 4.0;
/// The share of its life under which a caster with one enemy beside it gets clear of it (of two or more it always does: else its bonus action
/// is a second spell's).
const WORN: f64 = 0.7;
/// The share of its life at or under which a caster beset is gone to by the others.
const BESET: f64 = 0.5;
/// How far from the nearest enemy a spot to get clear to is at least, in metres, and beyond how far it is no better.
const CLEAR: (f64, f64) = (6.0, 12.0);
/// What a metre farther from the nearest of the party counts for beside a metre from the nearest enemy.
const COMPANY: f64 = 0.4;
/// How far above or below one the spot may lie, in metres.
const FLOOR: f64 = 3.0;
/// How many of the best spots the game is asked about.
const SPOTS: usize = 6;
/// How many metres short of a healing word's reach the healer goes.
const WITHIN: f64 = 1.0;
/// The storm sorcerer's flight: the status a spell from a slot leaves it, the flight and how far it goes, in metres.
const STORM: (&str, &str, f64) = ("TEMPESTUOUS_MAGIC", "Projectile_Fly_TempestuousMagic", 9.0);
/// The steps through the mists, for the bonus action too, and how far they go.
const MISTS: ([&str; 5], f64) =
    (["Target_MistyStep_Githyanki", "Target_UNI_MistyStep_NightWalkers", "Target_UNI_MistyStep_DrowCommander_Amulet", "Target_WYR_Circus_TeleportBoots_MistyStep", "Target_MistyStep"], 18.0);

/// How good `at` is to get clear to: how far the nearest of `foes` is from it, less a share of how far the nearest of `company` is. None where an
/// enemy is too near, or no farther off than from `from`.
fn worth(from: Pos, at: Pos, foes: &[Foe], company: &[Pos]) -> Option<f64> {
    let nearest = |spot: Pos| foes.iter().filter(|f| !f.asleep && f.hp > TRIFLING).map(|f| flat_distance(f.at, spot)).fold(f64::INFINITY, f64::min);
    let off = nearest(at);
    if off < CLEAR.0 || off <= nearest(from) || (at[1] - from[1]).abs() > FLOOR {
        return None;
    }
    let friend = company.iter().map(|c| flat_distance(*c, at)).fold(f64::INFINITY, f64::min);
    Some(off.min(CLEAR.1) - if friend.is_finite() { COMPANY * friend } else { 0.0 })
}

/// Brings `who`, a caster whose action is spent, clear of the enemies beside it with its bonus action: by the storm's flight after a spell, else a step
/// through the mists. Not one spirit guardians surround, whose place is among the enemies. Whether it went.
pub(in crate::play::combat) fn step_off(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<bool, BridgeError> {
    let pressing = foes.iter().filter(|e| !e.asleep && e.hp > TRIFLING && e.distance <= PRESSES).count();
    if pressing == 0 || t.actions > 0 || t.blows > 0 || t.bonus == 0 || !tactics::caster(who) || mind::inside(foes) || tactics::guarded(player, who)? {
        return Ok(false);
    }
    if pressing == 1 && tactics::health(player, who)?.is_none_or(|share| share >= player.campaign.difficulty.share(WORN)) {
        return Ok(false);
    }
    let mut ways = Vec::new();
    if player.bridge.has_status(who, STORM.0)? && !t.used.iter().any(|u| u == STORM.1) {
        ways.push((STORM.1, STORM.2, player.combat.costs.of(STORM.1)));
    }
    for spell in MISTS.0.into_iter().filter(|spell| !t.used.iter().any(|u| u == spell)) {
        if let Some(cost) = can_cast(player, who, t, spell, 0.0)? {
            ways.push((spell, MISTS.1, cost));
        }
    }
    let Some(from) = player.bridge.position(who)?.filter(|_| !ways.is_empty()) else { return Ok(false) };
    let company = standing(player, who)?;
    for (spell, range, cost) in ways {
        let mut spots: Vec<(f64, Pos)> = story::chart::footholds(player, from, range - 0.5, story::chart::FOOTHOLDS)
            .into_iter()
            .filter(|spot| flat_distance(*spot, from) <= range - 0.5)
            .filter_map(|spot| worth(from, spot, foes, &company).map(|worth| (worth, spot)))
            .collect();
        spots.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, spot) in spots.into_iter().take(SPOTS) {
            let Some(at) = player.bridge.valid_position(spot, 1.0, who)? else { continue };
            if worth(from, at, foes, &company).is_none() || strays(player, who, foes.len(), from, at)? {
                continue;
            }
            log_info!(LOG, "{who} gets clear of the {pressing} enemies beside it with {spell} ({:.0} m)", flat_distance(from, at));
            t.used.push(spell.to_string());
            arts::cast_at(player, who, t, spell, &cost, at)?;
            return Ok(true);
        }
    }
    Ok(false)
}

/// Gives back what an order the game refused took of the turn's time: its action, and the bonus action of a flight or a step clear of the enemies, which is not
/// tried again that turn and leaves the bonus action to a quickened spell. (The storm's flight was refused in Moonrise's docks and the bonus action lost with it,
/// 2026-12-23.)
pub(in crate::play::combat) fn given_back(player: &mut Player, t: &mut Turn, doing: &Doing) {
    if doing.action {
        t.actions += 1;
    }
    let clear = |spell: &str| spell == STORM.1 || MISTS.0.contains(&spell);
    if doing.charged.as_ref().is_some_and(|(spell, cost)| cost.bonus && clear(spell) && t.used.contains(spell)) {
        t.bonus += 1;
    }
    // (A jump refused is refused again from there: Lae'zel, flown up to the hag's mushroom, ordered the same one off its ledge in four rounds on end while the rest of the party was cut down
    // below, 2026-12-30.)
    if let Some((from, landing)) = t.leapt.take().filter(|_| doing.deed == Deed::Spell(super::JUMP.to_string())) {
        (t.bonus, t.no_leap) = (t.bonus + 1, false);
        player.travel.chart.give_up_jump(&[from, landing]);
    }
}

/// Flies `who` back to the nearest of the party in the fight, where it stands cut off from them, no walk leading there; whether a flight was ordered.
pub(super) fn back_on_the_wing(player: &mut Player, who: &str, t: &mut Turn, movement: f64) -> Result<bool, BridgeError> {
    let Some(from) = player.bridge.position(who)? else { return Ok(false) };
    let mut nearest: Option<(f64, String, Pos)> = None;
    for ally in story::party(player)?.into_iter().filter(|ally| !same(ally, who)) {
        let Some(at) = player.bridge.position(&ally)?.filter(|at| nearest.as_ref().is_none_or(|(d, ..)| flat_distance(from, *at) < *d)) else { continue };
        if player.bridge.is("IsInCombat", &ally)? && story::chart::walk_length(player, who, from, at)?.is_none() {
            nearest = Some((flat_distance(from, at), ally, at));
        }
    }
    match nearest.filter(|(d, ..)| *d >= super::CUT_OFF) {
        Some((_, ally, at)) => arts::over_to(player, who, t, &ally, at, movement),
        None => Ok(false),
    }
}

/// Brings `who`, who knows the healing word and has its bonus action for it, to where one of the party who lies down is within it. (Shadowheart called up
/// her spiritual weapon with the Dark Urge down nineteen metres off, 2026-12-23.) Whether a walk was ordered.
pub(super) fn to_the_fallen(player: &mut Player, who: &str, t: &mut Turn, movement: f64) -> Result<bool, BridgeError> {
    if t.bonus == 0 || can_cast(player, who, t, HEALING_WORD, 0.0)?.is_none() {
        return Ok(false);
    }
    for (ally, at) in fallen(player)? {
        let Some(d) = player.bridge.distance(who, &ally)?.filter(|d| *d > HEAL_RANGE && *d <= HEAL_RANGE + movement) else { continue };
        if !same(&ally, who) && walk_nearer(player, who, t, &ally, at, d, HEAL_RANGE - WITHIN, movement)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Those of the party who lie down, not dead, and where.
pub(super) fn fallen(player: &mut Player) -> Result<Vec<(String, Pos)>, BridgeError> {
    let mut out = Vec::new();
    for member in story::party(player)? {
        if player.bridge.hitpoints(&member)? == Some(0) && !player.bridge.is("IsDead", &member)? {
            if let Some(at) = player.bridge.position(&member)? {
                out.push((member, at));
            }
        }
    }
    Ok(out)
}

/// The names of those of `foes` who stand by one of the party who lies down, or by a caster at [`BESET`] of its life or less, the weakest first.
pub(super) fn besetting(player: &mut Player, foes: &[Foe]) -> Result<Vec<String>, BridgeError> {
    let mut beset: Vec<Pos> = fallen(player)?.into_iter().map(|(_, at)| at).collect();
    for member in story::party(player)? {
        if tactics::caster(&member) && tactics::health(player, &member)?.is_some_and(|share| share > 0.0 && share <= player.campaign.difficulty.share(BESET)) {
            beset.extend(player.bridge.position(&member)?);
        }
    }
    Ok(by_them(&beset, foes))
}

/// Those of `foes` able to strike who stand by one of `beset`, the weakest first.
fn by_them(beset: &[Pos], foes: &[Foe]) -> Vec<String> {
    let mut near: Vec<&Foe> = foes.iter().filter(|f| !f.asleep && f.hp > 0 && beset.iter().any(|at| flat_distance(*at, f.at) <= PRESSES && (at[1] - f.at[1]).abs() <= FLOOR)).collect();
    near.sort_by_key(|f| f.hp);
    near.into_iter().map(|f| f.name.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy with these hit points at `at`.
    fn foe(name: &str, hp: i64, at: Pos) -> Foe {
        Foe { name: name.into(), distance: flat_distance([0.0; 3], at), hp, seen: true, at, asleep: false, controller: false, level: 1, whole: 1, guard: 0 }
    }

    #[test]
    fn one_gets_clear_of_every_enemy_and_towards_its_own() {
        let from = [0.0; 3];
        let foes = [foe("S_Guard_1", 40, [1.5, 0.0, 0.0]), foe("S_Guard_2", 40, [0.0, 0.0, 1.5])];
        let company = [[-20.0, 0.0, 0.0]];
        let towards = worth(from, [-8.0, 0.0, 0.0], &foes, &company).unwrap();
        let away = worth(from, [0.0, 0.0, -8.0], &foes, &company).unwrap();
        assert!(towards > away, "nearer the party");
        assert!(worth(from, [4.0, 0.0, 4.0], &foes, &company).is_none(), "still beside them");
        assert!(worth(from, [-8.0, 6.0, 0.0], &foes, &company).is_none(), "on another floor");
        assert!(worth(from, [-8.0, 0.0, 0.0], &foes, &[]).is_some(), "alone too");
    }

    #[test]
    fn those_at_the_fallen_are_struck_first() {
        let foes = [foe("S_Eye", 10, [18.0, 0.0, 0.0]), foe("S_Guard_1", 40, [2.0, 0.0, 0.0]), foe("S_Guard_2", 30, [0.0, 0.0, 2.0])];
        assert_eq!(by_them(&[[0.0; 3]], &foes), ["S_Guard_2", "S_Guard_1"]);
        assert!(by_them(&[], &foes).is_empty());
    }
}
