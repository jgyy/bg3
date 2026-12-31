//! Blades in place of bows, where somebody is to be spared: a blow of the party's knocks out, an arrow kills.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::bridge::osi::same;
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::play::combat::acting::spared;
use crate::play::combat::tactics::Foe;
use crate::play::combat::{Turn, LOG};
use crate::play::story::walkthrough::Objective;
use crate::play::{story, Player};
use crate::{log_info, log_warning};

/// How many steps drawing one member's melee weapons may take before the member is passed over.
const DRAW_STEPS: u32 = 18;
/// How many steps after a click the weapons are out at the latest: else the hotbar shows a blade while the bow is still in hand, and its other toggle is clicked first.
const DRAWN_WITHIN: u32 = 6;
/// How long a member whose weapons did not come out is not told to draw them again. (Lae'zel's bow stayed in hand for two rounds in the hag's circle, the toggle checked: twenty-five steps, three
/// to four seconds of everybody's, went by in every turn, 2026-12-31.)
const LET_BE: Duration = Duration::from_secs(45);

/// The hotbar's toggle for the melee weapons.
const MELEE_SET: &str = "MeleeToggle";
/// The one for the bow.
const BOW_SET: &str = "RangedToggle";

/// The slot of the weapon shot with.
const BOW: &str = "Ranged Main Weapon";

/// Whether `who` has its bow out: a plain attack is a shot then, and an arrow kills whatever the party's blows are set to.
fn bow_in_hand(player: &Player, who: &str) -> Result<bool, BridgeError> {
    let named = |name: &str, args: &[Value]| -> Result<Option<String>, BridgeError> { Ok(player.bridge.query(name, args)?.and_then(|a| a.last().and_then(Value::as_str).map(str::to_string))) };
    let Some(held) = named("GetEquippedWeapon", &[json!(who), Value::Null])? else { return Ok(false) };
    Ok(named("GetEquippedItem", &[json!(who), json!(BOW), Value::Null])?.is_some_and(|bow| same(&bow, &held)))
}

/// Whether it is `who`'s turn.
fn on_turn(player: &Player, who: &str) -> bool {
    player.state.turns.iter().any(|turn| same(turn, who))
}

/// Draws the melee weapons of those with a bow out (the plain attack uses whichever weapons are out, and an arrow kills), one
/// step at a time, as a player does: the member selected, then the hotbar's toggle clicked; whether a step was taken.
///
/// Looked at again and again while somebody is to be spared: a member was passed over once its four steps had gone by, unselected yet, and nobody looked again.
/// (Astarion, a crossbow newly in hand, shot Minthara dead from two metres off, 2026-12-27.)
///
/// Only of those whose turn it is: nobody else's weapons are changed, and twenty-five steps went by over each of them in every turn of the Stone Lord's fight, 2026-12-28.
pub(in crate::play::combat) fn draw_melee(player: &mut Player) -> Result<bool, BridgeError> {
    if player.combat.to_draw.is_none() {
        let mut drawing = vec![];
        for member in story::party(player)? {
            let let_be = player.combat.undrawn.get(&member).is_some_and(|since| since.elapsed() < LET_BE);
            if !let_be && on_turn(player, &member) && bow_in_hand(player, &member)? {
                drawing.push(member);
            }
        }
        player.combat.to_draw = Some((drawing, 0));
    }
    let Some((who, steps)) = player.combat.to_draw.as_mut().and_then(|(list, steps)| {
        *steps += 1;
        list.first().cloned().map(|who| (who, *steps))
    }) else {
        return Ok(false);
    };
    if steps <= DRAW_STEPS && on_turn(player, &who) && bow_in_hand(player, &who)? {
        if player.bridge.host_character()?.is_none_or(|selected| !same(&selected, &who)) {
            player.bridge.control(&who)?;
            return Ok(true);
        }
        let screen = Screen::new(player.bridge.ui()?);
        let melee = screen.named(MELEE_SET);
        let toggle = if melee.is_some_and(|t| t.checked()) && steps % DRAWN_WITHIN == 0 { screen.named(BOW_SET) } else { melee.filter(|t| !t.checked()) };
        if let Some(toggle) = toggle {
            log_info!(LOG, "{who} draws its melee weapons ({} clicked, step {steps})", toggle.name);
            player.bridge.ui_act(&json!({ "click": { "id": toggle.id } }))?;
        }
        return Ok(true);
    }
    if steps > DRAW_STEPS {
        log_warning!(LOG, "{who}'s bow stays in hand, whatever the hotbar is told: let be for {} s", LET_BE.as_secs());
        player.combat.undrawn.insert(who, Instant::now());
    }
    if let Some((list, steps)) = player.combat.to_draw.as_mut() {
        list.remove(0);
        *steps = 0;
    }
    Ok(true)
}

/// The life below which one to be knocked out is let be while others stand: a turn's blows of one of the party.
const LAST_FROM: i64 = 60;

/// The foes a blow is struck at now: one to be knocked out, unless the walkthrough wants it down first, is worn down and then let be till the others have fallen, but in a fight that has come to a
/// standstill (`stale`). (The Stone Lord lay out cold in the second round, and the cold his own cultist threw at the party beside him killed him for good, 2026-12-31.) The step's own list of whom it
/// wants first is asked, not the turn's: whoever was struck last is on that one.
pub(in crate::play::combat) fn first_struck(foes: &[Foe], objective: Option<&'static Objective>, stale: bool) -> Vec<Foe> {
    let others = !stale && foes.iter().any(|f| !spared(objective, &f.name));
    let wanted = |f: &Foe| objective.is_some_and(|o| o.focus.iter().any(|part| f.name.contains(part)));
    foes.iter().filter(|f| !(others && f.hp < LAST_FROM && spared(objective, &f.name) && !wanted(f))).cloned().collect()
}

/// What is written down among what a member used this turn for each time it was kept from shooting at one to be spared.
const BOW_AWAY: &str = "its bow put away";
/// How many times a turn a member is told to put its bow away before it looks for another to strike.
const BOW_ASKED: usize = 3;

/// Whether `who` is kept from striking at the spared `enemy`, its bow being out: it draws its blade first, and leaves the enemy alone this turn where it will not come out.
pub(in crate::play::combat) fn blade_first(player: &mut Player, who: &str, t: &mut Turn, enemy: &str) -> Result<bool, BridgeError> {
    if !bow_in_hand(player, who)? {
        return Ok(false);
    }
    t.used.push(BOW_AWAY.to_string());
    let let_be = player.combat.undrawn.iter().any(|(member, since)| same(member, who) && since.elapsed() < LET_BE);
    if let_be || t.used.iter().filter(|u| *u == BOW_AWAY).count() > BOW_ASKED {
        log_warning!(LOG, "{who} has its bow out still, and {enemy} is to be spared: left alone this turn");
        t.out_of_reach.push(enemy.to_string());
    } else {
        player.combat.to_draw = Some((vec![who.to_string()], 0));
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::story::walkthrough::MAIN_LINE;

    #[test]
    fn the_stone_lord_is_laid_out_last_and_the_hag_first() {
        let foe = |name: &str, hp: i64| Foe { name: name.into(), distance: 1.0, hp, seen: true, at: [0.0; 3], asleep: false, controller: false, level: 9, whole: 100, guard: 15 };
        let step = |name: &str| MAIN_LINE.iter().find(|o| o.name == name);
        let (minsc, cultist) = ("S_Player_Minsc_0de603c5-42e2-4811-9dad-f652de080eba", "S_LOW_MinscHideout_Cultist_002_dea45c58-9690-4d8b-9918-7a2e6f7fdb6d");
        let of = |foes: &[Foe], name: &str| first_struck(foes, step(name), false).iter().map(|f| f.name.clone()).collect::<Vec<_>>();
        assert_eq!(of(&[foe(minsc, 90), foe(cultist, 30)], "knock out the Stone Lord").len(), 2, "worn down as any other");
        assert_eq!(of(&[foe(minsc, 40), foe(cultist, 30)], "knock out the Stone Lord"), [cultist]);
        assert_eq!(of(&[foe(minsc, 40)], "knock out the Stone Lord"), [minsc]);
        assert_eq!(first_struck(&[foe(minsc, 40), foe(cultist, 30)], step("knock out the Stone Lord"), true).len(), 2, "a standstill is ended");
        let (hag, thrall) = ("S_HAG_Hag_c457d064-83fb-4ec6-b74d-1f30dfafd12d", "S_LOW_BlushingMermaid_MaskedVictim_01_453e3292-b7ff-4a13-873a-82da3bfc2511");
        assert_eq!(of(&[foe(hag, 40), foe(thrall, 30)], "knock out Auntie Ethel").len(), 2);
    }
}
