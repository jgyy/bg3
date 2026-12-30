//! How those of the party are dressed and armed now, and what a thing to wear or to fight with would bring to each: what is bought by ([`super::market`]) and walked for ([`super::prizes`]).

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{json, Value};

use super::kinds::{Armour, Weapon};
use super::worth::Gift;
use super::{
    armours_known, first_fit, foresee_slots, gifts_known, modifier, numbers, stat_names, text, theirs, undressed, weapons_known, worth_to, BODY, GIFT_ARMOUR, HANDS, LOG, MAIN_HAND, RANGED_HAND,
    SHIELD_HAND, WORN,
};
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::tactics::caster;
use crate::play::Player;

/// The slot of body armour, as the game numbers it.
pub(super) const BODY_SLOT: i64 = 1;
/// How much a point of armour class counts beside a point of a blow.
const CLASS: f64 = 2.0;

/// One of the party, as they are dressed and armed.
#[derive(Debug, Clone)]
struct Dressed {
    /// who they are
    member: String,
    /// their modifiers of strength and dexterity
    able: (i64, i64),
    /// whether the hand that holds no weapon is free
    free: bool,
    /// what protects them when they wear no armour, beside their dexterity
    unarmoured: i64,
    /// how heavy the armour they wear is: they are taken to have no proficiency with a heavier
    heft: u8,
    /// what each place brings as it is now, by the game's number for it
    now: HashMap<i64, f64>,
}

/// The party's things as they are worn, and what the game's data tell of any other.
#[derive(Debug, Clone)]
pub(super) struct Wardrobe {
    /// the game's weapons
    weapons: HashMap<String, Weapon>,
    /// what things bring beside their class and their blow
    gifts: Arc<HashMap<String, Gift>>,
    /// the game's body armours
    armours: HashMap<String, Armour>,
    /// those whose things are seen to
    members: Vec<String>,
    /// how each is dressed
    dressed: Vec<Dressed>,
}

impl Wardrobe {
    /// Looks at what each of the party wears and holds.
    pub(super) fn read(player: &mut Player) -> Result<Wardrobe, BridgeError> {
        let (weapons, gifts, armours) = (weapons_known(player), gifts_known(player), armours_known(player));
        let members = super::bare::dressed(player)?;
        foresee_slots(player, &members)?;
        let mut wardrobe = Wardrobe { weapons, gifts, armours, members: members.clone(), dressed: Vec::new() };
        for member in &members {
            let dressed = wardrobe.look(player, member)?;
            wardrobe.dressed.push(dressed);
        }
        Ok(wardrobe)
    }

    /// How `member` is dressed now.
    fn look(&self, player: &Player, member: &str) -> Result<Dressed, BridgeError> {
        let brings = |stat: &str| worth_to(&self.gifts, stat, member, &self.members);
        let worn = |name: &str| -> Result<Option<String>, BridgeError> {
            let Some(item) = text(player, "GetEquippedItem", &[json!(member), json!(name), Value::Null], 2)? else { return Ok(None) };
            Ok(Some(stat_names(player, std::slice::from_ref(&item))?.pop().flatten().unwrap_or_default()))
        };
        let mut now: HashMap<i64, f64> = HashMap::new();
        for (slot, names) in WORN {
            let mut least = f64::MAX;
            for name in names {
                least = least.min(worn(name)?.map_or(0.0, |stat| brings(&stat)));
            }
            now.insert(slot, least);
        }
        let (struck_with, shield, body) = (worn(HANDS.0)?, worn(HANDS.2)?, worn(BODY)?);
        let able = (modifier(player, member, "Strength")?, modifier(player, member, "Dexterity")?);
        let unarmoured = undressed(player, member)?;
        let heft = body.as_ref().and_then(|stat| self.armours.get(stat)).map_or(0, |a| a.heft);
        let mut dressed = Dressed { member: member.to_string(), able, free: shield.is_none(), unarmoured, heft, now: HashMap::new() };
        for (slot, held, free) in [(MAIN_HAND, struck_with.clone(), dressed.free), (RANGED_HAND, worn(HANDS.1)?, true)] {
            now.insert(slot, held.and_then(|stat| self.weapons.get(&stat).and_then(|w| w.of(&stat, &self.gifts, &self.members).serves_to(member, able, free))).unwrap_or(0.0));
        }
        // (A shield for the arm of one who casts from the back with a weapon for one hand, as it is worn: see `wear`.)
        if caster(member) && struck_with.is_none_or(|stat| self.weapons.get(&stat).is_some_and(|w| !w.two_handed)) {
            now.insert(SHIELD_HAND, shield.map_or(0.0, |stat| brings(&stat)));
        }
        now.insert(BODY_SLOT, body.and_then(|stat| self.clad(&dressed, &stat)).unwrap_or((10 + able.1 + unarmoured) as f64));
        dressed.now = now;
        Ok(dressed)
    }

    /// What the body armour of this entry is worth to `who`, in points of its class.
    fn clad(&self, who: &Dressed, stat: &str) -> Option<f64> {
        self.armours.get(stat).map(|a| a.worn(who.able.1, who.unarmoured) as f64 + GIFT_ARMOUR * worth_to(&self.gifts, stat, &who.member, &self.members))
    }

    /// How many there are, by whose number [`Wardrobe::gain`] asks.
    pub(super) fn members(&self) -> &[String] {
        &self.members
    }

    /// How much more the thing of the entry `stat` brings the `nth` of the party in the place `slot` than what is worn or held there now (less than nothing: it is worse): None where it is not
    /// for them.
    pub(super) fn gain(&self, nth: usize, stat: &str, slot: i64) -> Option<f64> {
        let who = self.dressed.get(nth).filter(|who| theirs(stat, &who.member, &self.members))?;
        let before = who.now.get(&slot)?;
        let after = match slot {
            MAIN_HAND | RANGED_HAND => {
                let weapon = self.weapons.get(stat).filter(|w| w.ranged == (slot == RANGED_HAND))?;
                weapon.of(stat, &self.gifts, &self.members).serves_to(&who.member, who.able, who.free || slot == RANGED_HAND)?
            }
            BODY_SLOT => self.clad(who, stat)?,
            _ => worth_to(&self.gifts, stat, &who.member, &self.members),
        };
        Some((after - before) * if slot == BODY_SLOT { CLASS } else { 1.0 })
    }

    /// The most the thing of this entry would bring any of them there, an armour heavier than what they wear being no use to them, and whether that place is bare now: None where it is for
    /// nobody of the party.
    pub(super) fn best_gain(&self, stat: &str, slot: i64) -> Option<(f64, bool)> {
        let fits = |who: &Dressed| slot != BODY_SLOT || self.armours.get(stat).is_none_or(|a| a.heft <= who.heft);
        let of = |nth: usize| Some((self.gain(nth, stat, slot)?, self.dressed[nth].now.get(&slot).is_some_and(|now| *now <= 0.0)));
        (0..self.dressed.len()).filter(|nth| fits(&self.dressed[*nth])).filter_map(of).max_by(|a, b| a.0.total_cmp(&b.0))
    }
}

/// What `who` strikes with, where they hold anything.
pub(crate) fn in_hand(player: &Player, who: &str) -> Result<Option<String>, BridgeError> {
    text(player, "GetEquippedItem", &[json!(who), json!(HANDS.0), Value::Null], 2)
}

/// How much each of `items` would better one of the party over what is worn or held in its place now: 0 where it betters nobody (or is nothing to wear).
pub(crate) fn betters(player: &mut Player, items: &[String]) -> Result<Vec<f64>, BridgeError> {
    let (stats, slots) = (stat_names(player, items)?, numbers(player, "GetEquipmentSlotForItem", items)?);
    let wardrobe = Wardrobe::read(player)?;
    let of = |(stat, slot): (&Option<String>, &Option<i64>)| wardrobe.best_gain(stat.as_ref()?, (*slot)?).map(|(gain, _)| gain.max(0.0));
    Ok(stats.iter().zip(&slots).map(|pair| of(pair).unwrap_or(0.0)).collect())
}

/// How much better a blade has to be to take the place of the one the other hand holds.
const BETTER_SECOND: f64 = 1.5;
/// How many times a second blade is put in the off hands of the party while the bot runs, before it is taken that the game puts it elsewhere.
const SECONDS: u32 = 4;

/// Puts a second light blade in the free hand of `who`, who fights with one already, out of the `spare` weapons (each with who carries it) that lie with them, with the `host` or in the
/// camp's `chest`, or a better one than that hand holds; whether one was. What it brings its bearer it brings in either hand, and it strikes once more a turn. (Astarion's other hand was empty
/// through three campaigns.)
pub(super) fn second_blade(player: &mut Player, who: &str, able: (i64, i64), spare: &mut Vec<(String, Weapon, String)>, (host, chest): (&str, &str)) -> Result<bool, BridgeError> {
    if caster(who) || player.story.gear.seconds >= SECONDS {
        return Ok(false);
    }
    let second = text(player, "GetEquippedItem", &[json!(who), json!(HANDS.2), Value::Null], 2)?;
    let Some(first) = text(player, "GetEquippedItem", &[json!(who), json!(HANDS.0), Value::Null], 2)? else { return Ok(false) };
    let known = weapons_known(player);
    let light = stat_names(player, std::slice::from_ref(&first))?.pop().flatten().and_then(|stat| known.get(&stat).map(|w| w.light)).unwrap_or(false);
    if !light {
        return Ok(false);
    }
    // (What the other hand holds: a shield stays, a blade makes room for a better one.)
    let held = match &second {
        Some(blade) => {
            let stat = stat_names(player, std::slice::from_ref(blade))?.pop().flatten();
            let gifts = gifts_known(player);
            let party = super::bare::dressed(player)?;
            match stat.and_then(|stat| known.get(&stat).filter(|w| w.light).and_then(|w| w.of(&stat, &gifts, &party).serves_to(who, able, false))) {
                Some(worth) => worth + BETTER_SECOND,
                None => return Ok(false),
            }
        }
        None => f64::MIN,
    };
    let theirs = |owner: &str| [host, who, chest].iter().any(|at| same(owner, at));
    let mut fit: Vec<(f64, usize)> = spare
        .iter()
        .enumerate()
        .filter(|(_, (item, weapon, owner))| weapon.light && !weapon.ranged && !weapon.two_handed && theirs(owner) && !same(item, &first))
        .filter_map(|(i, (_, weapon, _))| Some((weapon.serves_to(who, able, false)?, i)))
        .filter(|(worth, _)| *worth > held)
        .collect();
    fit.sort_by(|a, b| b.0.total_cmp(&a.0));
    let Some((_, i)) = first_fit(player, who, fit, |i| spare[i].0.as_str())? else { return Ok(false) };
    let (item, _, owner) = spare.remove(i);
    player.story.gear.seconds += 1;
    log_info!(LOG, "{who} takes {item} in the other hand, beside {first}");
    if !same(who, &owner) {
        player.bridge.call("ToInventory", &[json!(item), json!(who), json!(1), json!(0), json!(0)])?;
    }
    if let Some(worse) = second {
        player.bridge.call("Unequip", &[json!(who), json!(worse)])?;
    }
    player.bridge.call("Equip", &[json!(who), json!(item), json!(0), json!(0), json!(1)])?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::story::walkthrough::{ASTARION, KARLACH};

    /// One who is dressed so: the armour's weight, and what the cloak's place brings.
    fn one(member: &str, heft: u8, cloak: f64) -> Dressed {
        Dressed { member: member.to_string(), able: (0, 3), free: true, unarmoured: 0, heft, now: HashMap::from([(2, cloak), (BODY_SLOT, 15.0)]) }
    }

    #[test]
    fn a_thing_is_worth_the_walk_for_whom_it_serves_most() {
        let armour = |class, heft| Armour { class, dexterity: heft < 3, cap: (heft == 2).then_some(2), plain: false, heft };
        let gift = |points| Gift { striker: points, caster: points };
        let wardrobe = Wardrobe {
            weapons: HashMap::new(),
            gifts: Arc::new(HashMap::from([("Cloak_A".to_string(), gift(1.0)), ("Cloak_B".to_string(), gift(3.0))])),
            armours: HashMap::from([("Light".to_string(), armour(12, 1)), ("Plate".to_string(), armour(18, 3))]),
            members: vec![ASTARION.to_string(), KARLACH.to_string()],
            dressed: vec![one(ASTARION, 1, 2.0), one(KARLACH, 2, 0.0)],
        };
        assert_eq!(wardrobe.best_gain("Cloak_A", 2), Some((1.0, true)), "nothing on the other's shoulders yet");
        assert_eq!(wardrobe.best_gain("Cloak_B", 2), Some((3.0, true)));
        assert_eq!(wardrobe.best_gain("Light", BODY_SLOT), Some((0.0, false)), "no better than what they wear");
        assert_eq!(wardrobe.best_gain("Plate", BODY_SLOT), None, "too heavy for both");
        assert_eq!(wardrobe.best_gain("Boots", 9), None, "a place not looked at");
    }
}
