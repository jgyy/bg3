//! A cleric's plea to her god, answered once in a whole story: everybody of the party within eighteen metres is whole again, the
//! dead on their feet among them, and all that a long rest gives back is back (`Shout_DivineIntervention_Healing`; the story takes
//! the spell away once it is cast, and marks the cleric). Kept for a hard fight that is being lost.

use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::kit;
use crate::play::combat::tactics::{self, Foe};
use crate::play::combat::{can_cast, cast, Doing, Turn, LOG};
use crate::play::{story, Player, Step};

/// The plea for healing.
pub(super) const PLEA: &str = "Shout_DivineIntervention_Healing";
/// The mark of one whose god has answered already.
const ANSWERED: &str = "DIVINE_INTERVENTION_USED_37ad267f-7295-4c1e-9ca4-769c8c06441d";
/// How far it reaches, in metres.
const REACH: f64 = 18.0;
/// How much of its life the party has left at most, taken together, the dead with none, for a fight to be going badly.
const BADLY: f64 = 0.35;
/// How many of the party down or dead make a fight go badly whatever the others have left.
const FALLEN: usize = 2;
/// How many hit points the enemies have left at least for the fight to be far from won.
const LEFT: i64 = 40;

/// Hope, freed from Raphael's prison.
const HOPE: &str = "S_LOW_RealHope_1947e869-a95d-43c6-81f7-b4c4f90d95ce";

/// Whether `spell` is the death of `who` that casts it: Hope's god answers her and takes her for it. (She called for the enemies to be struck down against three debtors and an imp, and went
/// from 141 hit points to none 1.7 s later, twice over, the save loaded for it each time, 2026-12-31.)
pub(in crate::play::combat) fn costs_her_life(who: &str, spell: &str) -> bool {
    spell.starts_with("Shout_DivineIntervention") && same(who, HOPE)
}

/// Whether a fight goes badly, by the share of its life each of the party has (the dead and the fallen none) and the life the
/// enemies have left.
fn badly(shares: &[f64], enemies: i64) -> bool {
    let fallen = shares.iter().filter(|s| **s <= 0.0).count();
    let whole = shares.iter().sum::<f64>() / shares.len().max(1) as f64;
    shares.len() > 1 && enemies >= LEFT && (fallen >= FALLEN || whole <= BADLY)
}

/// Has `who` ask its god for help where the fight goes badly; the step, or None where it does not, or the god has answered before.
pub(in crate::play::combat) fn plea(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    let Some(cost) = can_cast(player, who, t, PLEA, 0.0)? else { return Ok(None) };
    let members = story::party(player)?;
    let names: Vec<&str> = members.iter().map(String::as_str).collect();
    let near: Vec<f64> = tactics::healths(player, who, &names)?.into_iter().filter_map(|s| s.map_or(Some(0.0), |(share, d, _)| (d <= REACH).then_some(share))).collect();
    if !badly(&near, foes.iter().map(|e| e.hp).fold(0, i64::saturating_add)) || player.bridge.tagged(who, ANSWERED)? {
        return Ok(None);
    }
    log_info!(LOG, "{who} asks its god for help: the fight goes badly ({} of the party about, with {:.0}% of their life)", near.len(), 100.0 * near.iter().sum::<f64>() / near.len().max(1) as f64);
    cast(player, who, t, PLEA, &cost, who)?;
    Ok(Some(Step::Acted("asked a god for help".into())))
}

/// Writes down as whole again whom the plea of `who`, just made (`doing`), reached, where its god has answered it. (The whole party's slots were back as soon as it was asked, wherever they
/// stood and whether or not the game cast it, 2026-12-29.)
pub(in crate::play::combat) fn answered(player: &mut Player, who: &str, doing: &Doing) -> Result<(), BridgeError> {
    if !doing.deed.is(PLEA) || !player.bridge.tagged(who, ANSWERED)? {
        return Ok(());
    }
    for member in story::party(player)? {
        if same(&member, who) || player.bridge.distance(who, &member)?.is_some_and(|d| d <= REACH) {
            player.combat.ledger.restored(&member, true);
        }
    }
    Ok(())
}

/// A cleric of the trickster's double, called up among the enemies: whoever of the party strikes at one within three metres of it strikes far truer, for ten
/// turns or as long as the cleric keeps its mind on it.
pub(super) const DUPLICITY: &str = "Target_InvokeDuplicity";
/// How far short of the enemy the double stands (nobody may stand where it is called), and how far off that enemy is at most, in metres.
const DOUBLE: (f64, f64) = (1.6, 9.0);
/// How many enemies make a fight it is called up for.
const DOUBLED: usize = 2;

/// Whether `foes` are enough for it: two of them awake, or one who makes a hard fight alone.
fn many(foes: &[Foe]) -> bool {
    foes.iter().filter(|e| !e.asleep).count() >= DOUBLED || kit::hard(foes)
}

/// Whether `who` has its double to call up yet, for nothing but what the next short rest gives back, in a fight worth it: its mind is kept free for it. (A shield of faith laid on one of the
/// party in the turn before took it, and the slot, and the double was never called: the swamp's seven, 2026-12-28.)
pub(in crate::play::combat) fn doubles(player: &Player, who: &str, t: &Turn, foes: &[Foe]) -> Result<bool, BridgeError> {
    Ok(many(foes) && !super::powers::refused_last(player, who, DUPLICITY) && can_cast(player, who, t, DUPLICITY, 0.0)?.is_some())
}

/// Whether the double of `who` comes before the spells that take enemies out of the fight: it costs no slot and is back after every short rest. (Not where the spirit guardians are to have
/// its mind, a crowd's or a hard fight's: they do far more.)
pub(in crate::play::combat) fn double_first(player: &Player, who: &str, t: &Turn, foes: &[Foe]) -> Result<bool, BridgeError> {
    // (Of three or four easy ones the double has the mind: the guardians took it and a slot of the third level each time, and the channelled divinity a short rest gives back stood at two of
    // two after all of eight fights, 2026-12-29: "make sure they are fully utilised", the user.)
    if tactics::guardians_first(player, who, t, foes, false)?.is_some() {
        return Ok(foes.len() < tactics::GUARDIANS_MELEE && !kit::hard(foes));
    }
    Ok(!(kit::hard(foes) && can_cast(player, who, t, tactics::GUARDIANS, 0.0)?.is_some()))
}

/// Has `who` call up its double beside the nearest enemy, where its mind is on nothing dearer; the step, or None. (Two uses of a cleric's channelled divinity came back
/// with every short rest, and went on nothing but the undead: they were full after every fight with the living, 2026-12-23.)
pub(in crate::play::combat) fn double(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    if !many(foes) || super::powers::refused_last(player, who, DUPLICITY) {
        return Ok(None);
    }
    let Some(cost) = can_cast(player, who, t, DUPLICITY, 0.0)? else { return Ok(None) };
    let near = foes.iter().filter(|e| e.seen && !e.asleep && e.distance <= DOUBLE.1).min_by(|a, b| a.distance.total_cmp(&b.distance));
    let (Some(from), Some(enemy)) = (player.bridge.position(who)?, near) else { return Ok(None) };
    let share = DOUBLE.0 / enemy.distance.max(DOUBLE.0);
    let at = [enemy.at[0] + (from[0] - enemy.at[0]) * share, enemy.at[1], enemy.at[2] + (from[2] - enemy.at[2]) * share];
    log_info!(LOG, "{who} calls up its double beside {}", enemy.name);
    super::cast_at(player, who, t, DUPLICITY, &cost, at)?;
    Ok(Some(Step::Acted("called up its double".into())))
}

/// The trickster's cleric draws the shadows about itself: unseen for two turns, or until it strikes or casts, its mind on nothing.
pub(super) const CLOAK: &str = "Shout_CloakOfShadows";
/// How worn down a cleric is at the most to hide in it with no guardians about.
const HIDES_AT: f64 = 0.5;

/// Has `who`, its spirit guardians about it, vanish among the enemies they burn; or, worn down, from beside them. The step, or None. (Nobody strikes at it then, and nothing breaks its mind off the
/// guardians. They keep the double from being called up in every fight of more than a few, and the channelled divinity stood at two of two after each of ten: "every class got their own unique
/// replenishable resources make sure they are fully utilised", the user, 2026-12-29.)
pub(in crate::play::combat) fn cloak(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    let about = foes.iter().any(|e| !e.asleep && e.distance <= tactics::GUARDIANS_REACH + 1.0);
    if !about || !many(foes) || super::powers::refused_last(player, who, CLOAK) {
        return Ok(None);
    }
    let Some(cost) = can_cast(player, who, t, CLOAK, 0.0)? else { return Ok(None) };
    let worn = tactics::health(player, who)?.is_some_and(|share| share <= HIDES_AT);
    if !(worn || tactics::guarded(player, who)?) || crate::play::combat::closing::unseen(player, who)? {
        return Ok(None);
    }
    log_info!(LOG, "{who} draws the shadows about itself, {} enemies about", foes.len());
    cast(player, who, t, CLOAK, &cost, who)?;
    // (Nothing more this turn: whatever it cast would show it.)
    t.bonus = 0;
    Ok(Some(Step::Acted("vanished in a cloak of shadows".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hope_never_calls_upon_her_god() {
        assert!(costs_her_life("1947e869-a95d-43c6-81f7-b4c4f90d95ce", "Shout_DivineIntervention_Attack") && costs_her_life(HOPE, PLEA));
        assert!(!costs_her_life(HOPE, "Shout_SpiritGuardians_Radiant"), "nor is she kept from anything else");
        assert!(!costs_her_life("3ed74f06-3c60-42dc-83f6-f034cb47c679", PLEA), "Shadowheart lives through it");
    }

    #[test]
    fn a_god_is_asked_only_where_the_fight_goes_badly() {
        assert!(badly(&[0.0, 0.0, 0.9, 0.8], 200), "two have fallen");
        assert!(badly(&[0.3, 0.4, 0.2, 0.5], 200), "all are worn down");
        assert!(!badly(&[0.0, 0.8, 0.9, 0.8], 200), "one down is got up by hand");
        assert!(!badly(&[0.0, 0.0, 0.9, 0.8], 20), "the last enemy is nearly dead: the fight is as good as won");
    }
}
