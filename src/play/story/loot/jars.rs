//! The mind flayers' parasites in their jars: every one of them is the host's. A specimen is used up the moment it comes into the pack
//! of anybody of the party, and the power it buys is theirs for good (`GLO_Tadpole_PostEA.txt`): a body's Take All put three of
//! them into Gale's. So the host takes each with their own hands: those lying about ([`pick_up`]), and those in a chest or on a body
//! before the rest of it is taken ([`lift`]). What belongs to somebody is only taken while nobody looks.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::lock;
use crate::bridge::osi::{guid, same};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::story::travel;
use crate::play::story::walkthrough::{Goal, Objective, MAIN_LINE};
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.jars");

/// What the game makes the specimens of: a True Soul's parasite, and the Absolute's gift to her own.
const JARS: [&str; 2] = ["UNI_TadpolePowerJar_1ec327be-3b7f-4502-9586-860e057e09ae", "UNI_TadpolePowerJar_Absolute_d1f2b294-fdf8-43df-8d11-19743077cb68"];
/// How soon after a specimen the next is taken out (it is out of the crate by then).
const NEXT: Duration = Duration::from_millis(300);
/// How near the host stands to what specimens are taken out of.
const REACH: (f64, f64) = (1.5, 3.5);

/// Whether the main line takes specimens out of `what`: a chest of somebody's is let be otherwise.
pub(super) fn sought(what: &str) -> bool {
    MAIN_LINE.iter().any(|o| matches!(o.goal, Goal::Specimens(holder) if same(holder, what)))
}

/// How many specimens `holder` holds.
pub(crate) fn held(player: &Player, holder: &str) -> Result<i64, BridgeError> {
    let mut all = 0;
    for jar in JARS {
        let answer = player.bridge.query("TemplateIsInInventory", &[json!(jar), json!(holder), Value::Null])?;
        all += answer.and_then(|a| a.get(2).and_then(Value::as_i64)).unwrap_or(0);
    }
    Ok(all)
}

/// Has `who` take one specimen out of `holder`, opened before them; whether there was one.
pub(super) fn lift(player: &mut Player, who: &str, holder: &str) -> Result<bool, BridgeError> {
    for jar in JARS {
        let found = player.bridge.query("GetItemByTemplateInInventory", &[json!(jar), json!(holder), Value::Null])?;
        let Some(item) = found.and_then(|a| a.get(2).and_then(Value::as_str).map(str::to_string)).filter(|i| !i.is_empty() && !i.starts_with("NULL_")) else { continue };
        log_info!(LOG, "{who} takes the parasite {item} out of {holder}");
        // (One at a time: each that comes into the pack is one power, however many lay in a heap.)
        player.bridge.call("ToInventory", &[json!(item), json!(who), json!(1), json!(1), json!(1)])?;
        return Ok(true);
    }
    Ok(false)
}

/// Takes the specimens out of `holder` (a crate, a chest), one a step, its lock picked first: the step.
pub(crate) fn out_of(player: &mut Player, who: &str, holder: &str, name: &str) -> Result<Step, BridgeError> {
    if !travel::walk_up(player, who, holder, REACH.0, REACH.1, name)? {
        return Ok(Step::Acted(format!("{name}: walking up")));
    }
    if lock::owned(player, holder)? {
        if let Some(step) = lock::unseen(player, who, holder, name)? {
            return Ok(step);
        }
    }
    if player.bridge.is("IsLocked", holder)? {
        return Ok(match lock::pick(player, who, holder)? {
            lock::Picked::Open => Step::Acted(format!("{name}: its lock is open")),
            lock::Picked::Underway => Step::Waited(format!("{name}: its lock is picked")),
            lock::Picked::No(why) => {
                log_info!(LOG, "{name}: {why}: given up");
                player.story.give_up(MAIN_LINE.iter().find(|o| o.name == name).map_or("", |o| o.name));
                Step::Acted(format!("gave up on {name}"))
            }
        });
    }
    let left = held(player, holder)?;
    if !lift(player, who, holder)? {
        return Ok(Step::Waited(format!("{name}: nothing more in it")));
    }
    // (The next at once, and the host stands here for a reason: with an order's time given to each, the docks' six were given up at
    // the fifth for standing about, 2026-12-16.)
    player.story.stood = None;
    player.story.last_order = Instant::now().checked_sub(super::super::orders::reorder(player).saturating_sub(NEXT));
    Ok(Step::Acted(format!("{name}: {left} to take")))
}

/// Who or what holds `item`: a character's pack, or the chest or body it lies in; none when it lies about. (`GetInventoryOwner` names
/// only a character: of a letter in a chest nobody owns it said nothing, the letter was walked up to as if it lay about, its distance
/// was none, and the host stood by Arfur's chest a quarter of a minute, 2026-12-21. The chest itself is the direct owner.)
pub(crate) fn holder(player: &mut Player, item: &str) -> Result<Option<String>, BridgeError> {
    for query in ["GetInventoryOwner", "GetDirectInventoryOwner"] {
        let named = player.bridge.query(query, &[json!(item), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_str).map(str::to_string));
        if let Some(named) = named.filter(|h| !h.is_empty() && !h.starts_with("NULL_")) {
            return Ok(Some(named));
        }
    }
    Ok(None)
}

/// What is told by the kind it is made from, for the thing itself is made only as its owner falls, and who wears or carries it: Gortash's gloves. (The kind
/// was asked for as if it were the thing: "it is not there", the stone in them was given up three times, and the brain is not to be faced without it,
/// 2026-12-23.)
const ON_THE_BODY: [(&str, &str, &str); 1] = [("MAG_Gortash_Gloves_f7d87a7a-e5aa-4bc9-ba51-4e2df3e0bae0", "S_GLO_Gortash_b878a854-f790-4999-95c4-3f20f00f65ac", "Gloves")];

/// Whether `kind` is one of [`ON_THE_BODY`]: which thing is made of it is noted as it is made.
pub(crate) fn made_on_the_body(kind: &str) -> bool {
    ON_THE_BODY.iter().any(|(of, ..)| same(of, kind))
}

/// The thing itself where `item` names one of the kinds [`ON_THE_BODY`]: out of its owner's pack, off their hands, or the one noted as it was made where the
/// game still has it (Gortash's body was gone by the time the party was back for his gloves, and what he had lay in a pouch, 2026-12-23).
pub(crate) fn made_of(player: &Player, item: &str) -> Result<Option<String>, BridgeError> {
    let Some((kind, owner, slot)) = ON_THE_BODY.iter().find(|(kind, ..)| same(kind, item)) else { return Ok(None) };
    if let Some(thing) = player.bridge.item_in_inventory(kind, owner)?.filter(|i| !i.starts_with("NULL_")) {
        return Ok(Some(thing));
    }
    let worn = player.bridge.query("GetEquippedItem", &[json!(owner), json!(slot), Value::Null])?;
    if let Some(thing) = worn.and_then(|a| a.get(2).and_then(Value::as_str).map(str::to_string)).filter(|i| !i.is_empty() && !i.starts_with("NULL_")) {
        return Ok(Some(thing));
    }
    let Some(noted) = player.state.made.get(guid(kind)) else { return Ok(None) };
    Ok(player.bridge.is("IsOnStage", noted)?.then(|| noted.clone()))
}

/// Has `who` walk up to `item` and pick it up: one of the parasites that belongs to somebody only while nobody looks (the step while
/// that is waited for; None while it is walked to and once it is picked up). Everything else is picked up as it lies.
pub(crate) fn pick_up(player: &mut Player, who: &str, item: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    if !travel::walk_up(player, who, item, super::super::USE_NEAR, super::super::TAKE_RANGE, name)? {
        return Ok(None);
    }
    if item.contains("Tadpole") && lock::owned(player, item)? {
        if let Some(step) = lock::unseen(player, who, item, name)? {
            return Ok(Some(step));
        }
    }
    log_info!(LOG, "{name}: {who} picks up {item}");
    player.bridge.call("Pickup", &[json!(who), json!(item), json!("bg3bot_take"), json!(1)])?;
    Ok(None)
}

/// Has `who` pick up a thing of a `kind` that fell out of something the party broke (a vein's ore), for the objective.
pub(crate) fn fallen(player: &mut Player, who: &str, kind: &str, o: &Objective) -> Result<Step, BridgeError> {
    let fell: Vec<String> = player.state.fallen.iter().rev().filter(|thing| thing.contains(kind)).cloned().collect();
    for thing in fell {
        if player.bridge.is("IsOnStage", &thing)? && holder(player, &thing)?.is_none() {
            player.story.gear.kinds.remove(kind);
            return Ok(pick_up(player, who, &thing, o.name)?.unwrap_or_else(|| Step::Acted(format!("{}: picked up where it fell", o.name))));
        }
    }
    Ok(super::super::orders::waiting_for_it(player, o, "nothing of the kind lies about"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_the_line_takes_them_out_of_is_sought() {
        let holders: Vec<&str> = MAIN_LINE.iter().filter_map(|o| if let Goal::Specimens(holder) = o.goal { Some(holder) } else { None }).collect();
        assert!(!holders.is_empty() && holders.iter().all(|h| sought(h)), "every one the line goes to");
        assert!(!sought("CONT_GEN_Chest_Common_A_056_38e91728-1241-47e2-85e7-e3b19de65cf9"), "a chest of somebody's is let be");
    }
}
