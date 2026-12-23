//! The blooms of the Sussur tree, which no pack is to hold: each has an antimagic field about it, three metres wide, that goes where its bearer goes (`BlockSpellCast()`), and a party
//! that casts is a party disarmed. (The Dark Urge carried one from the tree on, a feed for the Arcane Tower's generator, through two fights and up to a third: "there is antimagic
//! field debuff fix it", the user, 2026-12-23.)

use serde_json::{json, Value};

use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::story::walkthrough::{BLOOMS, FOR_THE_TOWER, TAKEN_BY};
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.pack");

/// Whether a thing named `item` is such a bloom.
pub(crate) fn is_one(item: &str) -> bool {
    item.contains("SussurFlower") || item.contains("SussurTree_Flower")
}

/// Lays down a bloom that one of `members` carries, unless it is on its way to the generator now, and has the steps that would pick it again given up. The step, or None where nobody
/// carries any.
pub(super) fn lay_down(player: &mut Player, members: &[String]) -> Result<Option<Step>, BridgeError> {
    if !player.story.lead.urge && !player.story.given_up().contains_key(FOR_THE_TOWER) {
        return Ok(None);
    }
    let asks: Vec<Value> = BLOOMS.iter().map(|bloom| json!({ "query": "GetInventoryOwner", "args": [bloom, null] })).collect();
    let owners = player.bridge.batch(&asks)?;
    let borne = |answer: &Value| answer.pointer("/args/1").and_then(Value::as_str).and_then(|owner| members.iter().find(|m| crate::bridge::osi::same(m, owner)));
    let Some((bloom, who)) = BLOOMS.iter().zip(&owners).find_map(|(bloom, answer)| Some((*bloom, borne(answer)?.clone()))) else { return Ok(None) };
    log_info!(LOG, "{who} lays down {bloom}: nobody can cast in the field about it");
    player.bridge.call("Drop", &[json!(bloom)])?;
    for name in TAKEN_BY {
        player.story.give_up(name);
    }
    Ok(Some(Step::Acted("laid down a Sussur bloom".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bloom_is_told_by_its_name() {
        assert!(BLOOMS.iter().all(|bloom| is_one(bloom)));
        assert!(!is_one("QUEST_FOR_SussurBark_1") && !is_one("CONS_Potion_Healing_A_013"), "the bark has no field");
    }
}
