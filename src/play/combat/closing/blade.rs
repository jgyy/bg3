//! Blades in place of bows, where somebody is to be spared: a blow of the party's knocks out, an arrow kills.

use serde_json::{json, Value};

use crate::bridge::osi::same;
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::play::combat::{Turn, LOG};
use crate::play::{story, Player};
use crate::{log_info, log_warning};

/// How many steps drawing one member's melee weapons may take before the member is passed over.
const DRAW_STEPS: u32 = 25;

/// The hotbar's toggle for the melee weapons.
const MELEE_SET: &str = "MeleeToggle";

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
            if on_turn(player, &member) && bow_in_hand(player, &member)? {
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
        if let Some(toggle) = screen.named(MELEE_SET).filter(|t| !t.checked()) {
            log_info!(LOG, "{who} draws its melee weapons");
            player.bridge.ui_act(&json!({ "click": { "id": toggle.id } }))?;
        }
        return Ok(true);
    }
    if let Some((list, steps)) = player.combat.to_draw.as_mut() {
        list.remove(0);
        *steps = 0;
    }
    Ok(true)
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
    if t.used.iter().filter(|u| *u == BOW_AWAY).count() > BOW_ASKED {
        log_warning!(LOG, "{who} has its bow out still, and {enemy} is to be spared: left alone this turn");
        t.out_of_reach.push(enemy.to_string());
    } else {
        player.combat.to_draw = Some((vec![who.to_string()], 0));
    }
    Ok(true)
}
