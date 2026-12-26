//! The chest bared for a while: what the story wants done with no armour on. (The pain priest of the goblins' sanctum strikes a
//! bare back only: `QRY_GOB_PainPriest_IsBareChest` of Act1_GOB_PainPriest.txt asks for nothing in the breast slot.)

use serde_json::{json, Value};

use super::{text, BODY, LOG, NULL_GUID};
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::walkthrough::Objective;
use crate::play::Player;

/// Sees to the host's chest for the objective pursued: bared for one that wants it so, dressed again in what was taken off once
/// another is pursued. Whether something was taken off or put on now.
pub(crate) fn seen_to(player: &mut Player, host: &str, o: &Objective) -> Result<bool, BridgeError> {
    if o.bare {
        return strip(player, host, o.name);
    }
    dress(player)
}

/// Who of the party is dressed and armed out of what it finds: the host and the companions, none of its passing guests, who go off with what they are given. (Glut the myconid was put into the
/// Boots of Speed two minutes before he turned on the party, 2026-12-27.)
pub(super) fn dressed(player: &mut Player) -> Result<Vec<String>, BridgeError> {
    let party = crate::play::story::party(player)?;
    let host = player.story.host();
    Ok(party.into_iter().filter(|member| crate::play::combat::budget::companion(member) || host.is_some_and(|host| same(host, member))).collect())
}

/// Takes off what `who` wears on the chest; whether something came off now.
fn strip(player: &mut Player, who: &str, name: &str) -> Result<bool, BridgeError> {
    let Some(item) = text(player, "GetEquippedItem", &[json!(who), json!(BODY), Value::Null], 2)?.filter(|item| !item.is_empty() && !same(item, NULL_GUID)) else { return Ok(false) };
    log_info!(LOG, "{name}: {who} takes off {item}, to go bare-chested");
    lay_down(player, who, item)?;
    Ok(true)
}

/// Has `who` take off `item`, or lay it down, to be taken up again by [`dress`].
pub(crate) fn lay_down(player: &mut Player, who: &str, item: String) -> Result<(), BridgeError> {
    player.bridge.call("Unequip", &[json!(who), json!(item)])?;
    player.story.gear.bared = Some((who.to_string(), item));
    Ok(())
}

/// Puts back on what was taken off; whether something was put on now.
pub(crate) fn dress(player: &mut Player) -> Result<bool, BridgeError> {
    let Some((who, item)) = player.story.gear.bared.take() else { return Ok(false) };
    log_info!(LOG, "{who} puts {item} back on");
    player.bridge.call("Equip", &[json!(who), json!(item), json!(0), json!(0), json!(1)])?;
    player.story.gear.check = true;
    Ok(true)
}
