//! What a member does for itself in a hard fight with what its pack holds:
//! - a scroll read on itself, once a fight, by one who fights with weapons and has no enemy in its weapon's reach this
//!   turn (the round the party closes in is the round to ready oneself in): haste (its second action is taken the same
//!   turn), greater invisibility, mirror image, stoneskin, a fire shield, blur, blink, an enlargement, a protection from
//!   evil and good against the undead, a magic weapon. One its reader keeps its mind on only by one with its mind free;
//! - a potion of invulnerability drunk with the bonus action by whoever is near death with an enemy near;
//! - an antidote or a remedial potion drunk with the bonus action by one poisoned, a remedial potion by one blinded
//!   or diseased (each halves what its blows are worth).

use serde_json::{json, Value};

use super::super::budget::{Cooldown, Cost};
use super::super::tactics::{self, Bonus, Foe};
use super::{hard, KIT_NEAR};
use crate::bridge::osi::guid;
use crate::bridge::BridgeError;
use crate::play::Player;

/// A scroll read on oneself: its template, the spell, the status it leaves, whether its reader keeps its mind on it,
/// whether it is read only against the undead and their like, and whether it gives a second action at once.
struct Ward {
    /// the scroll's template
    template: &'static str,
    /// the spell it casts
    spell: &'static str,
    /// the status it leaves on its reader
    status: &'static str,
    /// whether it lasts while its reader keeps its mind on it
    concentration: bool,
    /// whether it is read only where the undead are among the enemies
    undead: bool,
    /// whether it gives its reader a second action the turn it is read (haste)
    hasted: bool,
}

/// A scroll of `spell` leaving `status`, kept in mind or not (`concentration`).
const fn ward(template: &'static str, spell: &'static str, status: &'static str, concentration: bool) -> Ward {
    Ward { template, spell, status, concentration, undead: false, hasted: false }
}

/// The scrolls read on oneself, best first.
const WARDS: [Ward; 10] = [
    Ward { hasted: true, ..ward("LOOT_SCROLL_Haste_96d4aba5-bd76-4bae-a726-37a6c96776ab", "Target_Haste", "HASTE", true) },
    ward("LOOT_SCROLL_Invisibility_Greater_795e4282-27c3-4177-b532-9e6559a26531", "Target_Invisibility_Greater", "GREATER_INVISIBILITY", true),
    ward("LOOT_SCROLL_MirrorImage_019d8804-56ee-44eb-959a-db5377cda8ae", "Shout_MirrorImage", "MIRROR_IMAGE_1", false),
    ward("LOOT_SCROLL_Stoneskin_7f39977f-bcab-4dda-933f-bd70cb333ecc", "Target_Stoneskin", "STONESKIN", true),
    ward("LOOT_SCROLL_FireShield_Warm_6b87f7b4-441c-41cf-92c3-29e258747454", "Shout_FireShield_Warm", "FIRE_SHIELD_WARM", false),
    ward("LOOT_SCROLL_Blur_a8b34fd5-d643-49ad-98d3-d5841492b338", "Shout_Blur", "BLUR", true),
    ward("LOOT_SCROLL_Blink_d3800e05-635f-47b3-80b1-1a7c4161cf89", "Shout_Blink", "BLINK", false),
    ward("LOOT_SCROLL_Enlarge_7c4c3ae1-26ac-4765-a5d5-586976e0e458", "Target_Enlarge", "ENLARGE", true),
    Ward { undead: true, ..ward("LOOT_SCROLL_ProtectionFromEvilAndGood_03771ebc-83ca-45d2-8bd5-d382b6d6d824", "Target_ProtectionFromEvilAndGood", "PROTECTION_FROM_EVIL_AND_GOOD", true) },
    ward("LOOT_SCROLL_MagicWeapon_ccf1bd99-e807-44e6-9a0a-7645ad533a8f", "Target_MagicWeapon", "MAGIC_WEAPON", true),
];

/// Those bought for hard fights, and how many of each: the potion that lets nothing hurt its drinker, then the first scrolls of the list.
pub(super) fn shopping() -> Vec<(&'static str, i64)> {
    std::iter::once((INVULNERABILITY.0, 1)).chain(WARDS[..5].iter().map(|w| (w.template, 2))).collect()
}

/// The templates of the scrolls read on oneself (handed round to those who read them: see `crate::play::pack`).
pub(crate) fn templates() -> Vec<&'static str> {
    WARDS.iter().map(|w| w.template).collect()
}

/// The scroll `who` reads on itself now, its spell, its cost, and whether it gives a second action at once: at a hard
/// fight, once a fight, one it carries whose status it lacks (and whose keeping in mind it is free for).
pub(in crate::play::combat) fn read(player: &mut Player, who: &str, foes: &[Foe]) -> Result<Option<(&'static str, &'static str, Cost, bool)>, BridgeError> {
    let read = (guid(who).to_string(), "kit:ward".to_string());
    // (In the last lands one after the other, as long as the pack holds any: see [`super::spends`].)
    if !super::spends(player, foes) && (!hard(foes) || player.combat.used.contains(&read)) {
        return Ok(None);
    }
    let carried = player.bridge.items_in_inventories(&WARDS.iter().map(|w| (w.template, who)).collect::<Vec<_>>())?;
    if !carried.iter().any(Option::is_some) {
        return Ok(None);
    }
    let minded = player.combat.concentrating.contains(guid(who));
    let undead = foes.iter().any(|e| tactics::undead(&e.name));
    for (ward, item) in WARDS.iter().zip(carried) {
        if item.is_none() || (ward.concentration && minded) || (ward.undead && !undead) || player.bridge.has_status(who, ward.status)? {
            continue;
        }
        // (Haste's own status and a potion of speed's are one stack: the second is no gain.)
        if ward.hasted && player.bridge.has_status(who, super::SPEEDY)? {
            continue;
        }
        player.combat.used.insert(read);
        let cost = Cost { action: true, concentration: ward.concentration, cooldown: Cooldown::None, ..Cost::default() };
        return Ok(Some((ward.template, ward.spell, cost, ward.hasted)));
    }
    Ok(None)
}

/// The potion of invulnerability, and the status it gives.
const INVULNERABILITY: (&str, &str) = ("CONS_Potion_Invulnerability_7eb0b7b6-97fa-4ff5-a7bb-570ca11a3c64", "POTION_OF_INVULNERABILITY");
/// How much of its life a member has left at most to drink a potion of invulnerability.
const DIRE: f64 = 0.4;
/// The same in the last land, where none is kept for later.
const HURT: f64 = 0.75;
/// The antidote: it lifts poison.
pub(super) const ANTITOXIN: &str = "CONS_Potion_Antitoxin_f0c7d8bb-85e9-4937-96bb-49ba69d28631";
/// The remedial potion: it lifts poison, disease, blindness, paralysis and silence.
pub(super) const REMEDY: &str = "ALCH_Solution_Potion_Remedy_ae9a9360-7cbe-4f72-8bea-1dd5747c180d";
/// The group of the statuses of one poisoned.
pub(super) const POISONED: &str = "SG_Poisoned";
/// The groups of the statuses only a remedial potion lifts.
pub(super) const AILING: [&str; 2] = ["SG_Blinded", "SG_Disease"];

/// Which of the status `groups` `who` has a status of now, in their order.
pub(super) fn afflicted(player: &Player, who: &str, groups: &[&str]) -> Result<Vec<bool>, BridgeError> {
    let asks: Vec<Value> = groups.iter().map(|g| json!({ "query": "HasActiveStatusWithGroup", "args": [who, g, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    Ok((0..groups.len()).map(|i| answers.get(i).and_then(|a| a.pointer("/args/2")).and_then(Value::as_i64) == Some(1)).collect())
}

/// The potion `who` drinks with its bonus action before anything else, if any: a potion of invulnerability when near
/// death at a hard fight with an enemy near, an antidote or a remedial potion when poisoned, blinded or diseased.
pub(super) fn drink(player: &mut Player, who: &str, foes: &[Foe]) -> Result<Option<Bonus>, BridgeError> {
    let near = foes.iter().any(|e| e.seen && !e.asleep && e.distance <= KIT_NEAR);
    let asked = [(INVULNERABILITY.0, who), (ANTITOXIN, who), (REMEDY, who)];
    let held = player.bridge.items_in_inventories(&asked)?;
    let (free, dire) = if super::spends(player, foes) { (true, HURT) } else { (false, DIRE) };
    if let Some(potion) = held.first().cloned().flatten().filter(|_| near && (free || hard(foes))) {
        if tactics::health(player, who)?.is_some_and(|share| share <= dire) && !player.bridge.has_status(who, INVULNERABILITY.1)? {
            return Ok(Some(Bonus::Use(potion, "a potion of invulnerability", false)));
        }
    }
    let (antitoxin, remedy) = (held.get(1).cloned().flatten(), held.get(2).cloned().flatten());
    if antitoxin.is_none() && remedy.is_none() {
        return Ok(None);
    }
    let ails = afflicted(player, who, &[POISONED, AILING[0], AILING[1]])?;
    if ails.first() == Some(&true) {
        if let Some(potion) = antitoxin {
            return Ok(Some(Bonus::Use(potion, "an antidote", false)));
        }
    }
    Ok(remedy.filter(|_| ails.contains(&true)).map(|potion| Bonus::Use(potion, "a remedial potion", false)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_ward_is_a_scroll_with_a_status_of_its_own() {
        for w in &WARDS {
            assert!(w.template.starts_with("LOOT_SCROLL_") && super::super::short(w.template).len() + 37 == w.template.len(), "{}", w.template);
            assert!(w.spell.contains('_') && !w.status.is_empty(), "{}", w.spell);
        }
        let statuses: std::collections::BTreeSet<&str> = WARDS.iter().map(|w| w.status).collect();
        assert_eq!(statuses.len(), WARDS.len());
        assert!(WARDS.iter().filter(|w| w.hasted).all(|w| w.spell == "Target_Haste" && w.concentration), "haste alone gives a second action");
        assert_eq!(super::super::short(REMEDY), "ALCH_Solution_Potion_Remedy");
        assert_eq!(super::super::short(INVULNERABILITY.0), "CONS_Potion_Invulnerability");
    }
}
