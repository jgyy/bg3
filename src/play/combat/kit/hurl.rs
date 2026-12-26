//! Weapons made to be thrown, thrown by one no enemy is in reach of ("you can equip new weapon and throw items to damage enemies", the user, 2026-12-26): the game's own throw
//! (`Throw_Throw`) hits with the weapon's dice and its thrower's strength, which for the strong is more than the crossbow in their pack does. The weapon lies where it fell afterwards.
//! A healing potion too, by one with nothing to strike at, over whoever of the party is badly off and in sight: it breaks where it lands and heals all about there, as if drunk.

use std::time::Instant;

use serde_json::json;

use super::super::budget::{Cooldown, Cost};
use super::super::odds::sums::{Arm, Arms, Sheet};
use super::super::tactics::{self, Foe};
use super::super::{book, can_cast, classes, Deed, Doing, Turn, ACTION_TIME, LOG};
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{Player, Step};

/// The throw of a thing carried, as the game names it.
const THROW: &str = "Throw_Throw";
/// How far a weapon is thrown at the most, in metres (a light thing flies eighteen from a strong arm).
const REACH: f64 = 15.0;
/// The weapons made to be thrown, the best first: the root template of each and what its die does on average, its enchantment with it (`Weapon.txt`: `Weapon Properties`, `Thrown`).
/// (Only the common ones: one with a name of its own is worth more in the hand.)
const THROWN: [(&str, f64); 16] = [
    ("6cf827d6-5bae-480a-a1b4-d7fdb0e68801", 5.5),
    ("d8461adb-44f5-49b3-87ff-ea652f6d4081", 5.5),
    ("74d9758a-84e9-4244-9ae8-14acee76acb3", 5.5),
    ("b908f109-b379-4a49-8f41-5b7f154d9b76", 4.5),
    ("7a05135d-b285-4186-8a32-a870f1684b60", 4.5),
    ("158e6f29-89e9-4279-8f8f-85078f047225", 4.5),
    ("2fab5801-76b1-4669-95d9-7df76bed12dd", 4.5),
    ("647f2f89-f10f-4def-ba9e-9078e49b6157", 4.5),
    ("0a7adc8d-b561-4f81-a8f2-ec07b5d54955", 3.5),
    ("46b64a36-8446-45bd-98e8-ee81e3136baa", 3.5),
    ("9f0f1c0e-012d-44e1-9b29-86c64d2bf675", 3.5),
    ("d3807461-7c32-44ae-9aba-49ef4d3bf35e", 3.5),
    ("d0419aaf-9e20-4029-b8e9-9e1a62661b13", 3.5),
    ("1eab180b-5bf9-48ea-aece-7ba20d1deb78", 3.5),
    ("494f21ac-5a1b-4e91-bd30-551b79532516", 2.5),
    ("569b0f3d-abcd-4b01-aaf0-979091288163", 2.5),
];

/// Whether a throw with a weapon whose die does `die` takes more off `foe`, with `hp` hit points, than the shot of who fights with these `arms`.
fn beats_a_shot(die: f64, arms: &Arms, foe: &Sheet, hp: i64) -> bool {
    let (strength, trained) = arms.arm;
    let thrown = Arm { bonus: strength + trained, dice: die, more: strength as f64, kind: "Slashing".into(), magical: false };
    arms.shot.as_ref().is_none_or(|shot| thrown.does(foe, hp, false) > shot.does(foe, hp, false))
}

/// Has `who`, with no enemy in its weapon's reach, throw a weapon made for it at one of `afar` in sight, the `focus` first; the step, or None when it carries none, or its shot is better.
/// (Not one whose attack is two blows: the shot has them both.)
pub(in crate::play::combat) fn hurl(player: &mut Player, who: &str, t: &mut Turn, afar: &[Foe], focus: &[&str]) -> Result<Option<Step>, BridgeError> {
    if t.actions == 0 || t.used.iter().any(|used| used == THROW) || !player.bridge.has_spell(who, THROW)? {
        return Ok(None);
    }
    let in_range: Vec<Foe> = afar.iter().filter(|e| e.seen && !e.asleep && e.distance <= REACH).cloned().collect();
    let Some((enemy, hp)) = tactics::target(&in_range, focus, &[], REACH).map(|e| (e.name.clone(), e.hp)) else { return Ok(None) };
    let carried = player.bridge.items_in_inventories(&THROWN.iter().map(|(template, _)| (*template, who)).collect::<Vec<_>>())?;
    let mut thrown = None;
    for ((_, die), item) in THROWN.iter().zip(carried) {
        let Some(item) = item else { continue };
        if !player.bridge.is("IsEquipped", &item)? {
            thrown = Some((item, *die));
            break;
        }
    }
    let Some((item, die)) = thrown else { return Ok(None) };
    let shoot = can_cast(player, who, t, tactics::SHOT, 0.0)?.is_some();
    if shoot && (classes::extra_blows(player, who, t)? > 0 || !beats_a_shot(die, &player.combat.sums.arms(who), &player.combat.sums.sheet(&enemy), hp)) {
        return Ok(None);
    }
    log_info!(LOG, "{who} throws a weapon ({die:.1} and its strength) at {enemy}, out of its reach");
    let cost = Cost { action: true, range: Some(REACH), cooldown: Cooldown::Turn, ..Cost::default() };
    book(player, who, t, THROW, &cost)?;
    player.combat.foes.insert(enemy.clone());
    player.combat.last_target = Some(enemy.clone());
    player.combat.strikes(player.state.round);
    // (The game's order of a throw: where it lands, then what is thrown, as its scripts give it; from where the thrower stands.)
    player.bridge.call("UseSpell", &[json!(who), json!(THROW), json!(enemy), json!(item), json!(1)])?;
    t.doing = Some(Doing {
        since: Instant::now(),
        seq: player.state.cursor,
        done: None,
        wait: ACTION_TIME,
        charged: Some((THROW.to_string(), cost)),
        deed: Deed::Spell(THROW.to_string()),
        action: true,
        at: Some(enemy.clone()),
    });
    Ok(Some(Step::Acted(format!("{} threw a weapon at {enemy}", guid(who)))))
}

/// How far a flask is thrown at the most, in metres, and how far about where it breaks what is in it reaches (two metres and a step).
const FLASK: (f64, f64) = (15.0, 2.5);
/// The share of its life the thrower itself has at the least: one worse off keeps its potions.
const SPARES: f64 = 0.4;

/// Whom of `fares` (each one's name, the share of its life it has, how far off and where it stands) a healing potion is thrown at: the one worst off at `most` of its life or less, no enemy (`foes`)
/// close enough to be healed with it.
fn thirsty<'a>(fares: &[(&'a str, f64, f64, Pos)], foes: &[Pos], most: f64) -> Vec<&'a str> {
    let clear = |at: Pos| foes.iter().all(|f| flat_distance(*f, at) > FLASK.1 || (f[1] - at[1]).abs() > FLASK.1);
    let mut in_need: Vec<_> = fares.iter().filter(|(_, share, d, at)| *share <= most && *d <= FLASK.0 && clear(*at)).collect();
    in_need.sort_by(|a, b| a.1.total_cmp(&b.1));
    in_need.into_iter().map(|(name, ..)| *name).collect()
}

/// Has `who`, its action unspent and nothing found to strike at, throw a healing potion of its own at whoever else of the party is worst off, at `most` of its life or less, and in sight; the
/// step, when one is thrown. (Eleven turns of the fight at the lone duergar's house were passed with nothing done, the enemies a floor below, Astarion at a tenth of his life and a dozen potions
/// in the packs, 2026-12-27: "battle seems losing help improve strategy", the user.)
pub(in crate::play::combat) fn flask(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], most: f64) -> Result<Option<Step>, BridgeError> {
    if t.actions == 0 || t.used.iter().any(|used| used == THROW) || tactics::health(player, who)?.is_none_or(|share| share < SPARES) || !player.bridge.has_spell(who, THROW)? {
        return Ok(None);
    }
    let party = crate::play::story::party(player)?;
    let names: Vec<&str> = party.iter().map(String::as_str).filter(|name| !same(name, who)).collect();
    let (states, spots) = (tactics::healths(player, who, &names)?, player.bridge.positions(&names)?);
    let fares: Vec<(&str, f64, f64, Pos)> = names.iter().zip(states).zip(spots).filter_map(|((name, state), at)| Some((*name, state?.0, state?.1, at?))).collect();
    let mut over = None;
    for ally in thirsty(&fares, &foes.iter().filter(|f| f.hp > 0).map(|f| f.at).collect::<Vec<_>>(), most) {
        if player.bridge.sees(who, ally)? {
            over = Some(ally.to_string());
            break;
        }
    }
    let Some(ally) = over else { return Ok(None) };
    // (The weakest first: the strong ones are drunk by whoever is near death.)
    let held = player.bridge.items_in_inventories(&tactics::POTIONS.iter().rev().map(|potion| (*potion, who)).collect::<Vec<_>>())?;
    let Some(potion) = held.into_iter().flatten().next() else { return Ok(None) };
    log_info!(LOG, "{who} has nothing to strike at: it throws a healing potion at {ally}");
    let cost = Cost { action: true, range: Some(FLASK.0), cooldown: Cooldown::Turn, ..Cost::default() };
    book(player, who, t, THROW, &cost)?;
    player.bridge.call("UseSpell", &[json!(who), json!(THROW), json!(ally), json!(potion), json!(1)])?;
    t.doing = Some(Doing {
        since: Instant::now(),
        seq: player.state.cursor,
        done: None,
        wait: ACTION_TIME,
        charged: Some((THROW.to_string(), cost)),
        deed: Deed::Spell(THROW.to_string()),
        action: true,
        at: Some(ally.clone()),
    });
    Ok(Some(Step::Acted(format!("threw a healing potion at {ally}"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strong_throw_and_the_nimble_shoot() {
        let arms = |strength: i64, dexterity: i64| Arms {
            arm: (strength, 2),
            shot: Some(Arm { bonus: dexterity + 2, dice: 4.5, more: dexterity as f64, kind: "Piercing".into(), magical: false }),
            ..Arms::default()
        };
        let foe = Sheet::default();
        assert!(beats_a_shot(3.5, &arms(3, 1), &foe, 50), "Lae'zel's handaxe against her crossbow");
        assert!(!beats_a_shot(3.5, &arms(0, 3), &foe, 50));
        assert!(beats_a_shot(2.5, &Arms { shot: None, ..arms(0, 3) }, &foe, 50), "nothing to shoot with");
    }

    #[test]
    fn a_potion_is_thrown_at_the_worst_off_with_no_enemy_by() {
        let fares = [("Astarion", 0.1, 6.0, [0.0, 0.0, 0.0]), ("Karlach", 0.5, 4.0, [10.0, 0.0, 0.0]), ("Gale", 0.0, 30.0, [30.0, 0.0, 0.0]), ("Wyll", 0.9, 2.0, [5.0, 0.0, 0.0])];
        assert_eq!(thirsty(&fares, &[], 0.6), ["Astarion", "Karlach"], "one too far off and one hale left out");
        assert_eq!(thirsty(&fares, &[[1.5, 0.0, 0.0]], 0.6), ["Karlach"], "an enemy beside the other would be healed with it");
        assert_eq!(thirsty(&fares, &[[1.5, -4.0, 0.0]], 0.6), ["Astarion", "Karlach"], "one on the floor below would not");
    }

    #[test]
    fn the_best_weapon_is_thrown_first() {
        assert!(THROWN.windows(2).all(|pair| pair[0].1 >= pair[1].1));
    }
}
