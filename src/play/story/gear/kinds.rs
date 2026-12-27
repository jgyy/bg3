//! What the game's data say of armour and of weapons: how much an armour protects, and how hard a weapon strikes.

use std::collections::HashMap;
use std::path::Path;

use super::worth::Gift;
use super::{BODY, ENCHANTED, HANDS, LOG};
use crate::bridge::osi::same;
use crate::log_info;
use crate::map::stats::{self, Stats};
use crate::play::combat::tactics::caster;
use crate::play::trade::wishes;

/// A body armour, as the game's data describes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Armour {
    /// its armour class
    pub(super) class: i64,
    /// whether the wearer's dexterity adds to it
    pub(super) dexterity: bool,
    /// the most dexterity adds (None: all of it)
    pub(super) cap: Option<i64>,
    /// whether it is no armour at all (clothes: what protects the unarmoured applies)
    pub(super) plain: bool,
    /// how heavy it is: 0 for clothes, 1 for light armour, 2 for medium, 3 for heavy
    pub(super) heft: u8,
}

impl Armour {
    /// The armour class of a wearer with this dexterity modifier (and this much more when wearing no armour).
    pub(super) fn worn(&self, dexterity: i64, unarmoured: i64) -> i64 {
        let from_dexterity = if self.dexterity { self.cap.map_or(dexterity, |cap| dexterity.min(cap)) } else { 0 };
        self.class + from_dexterity + if self.plain { unarmoured } else { 0 }
    }
}

/// The body armours among the entries, by name.
pub(super) fn armours(stats: &Stats) -> HashMap<String, Armour> {
    let mut out = HashMap::new();
    for name in stats.names() {
        if stats.field(name, "Slot") != Some(BODY) {
            continue;
        }
        let Some(class) = stats.field(name, "ArmorClass").and_then(|c| c.parse().ok()) else { continue };
        let dexterity = stats.field(name, "Armor Class Ability") == Some("Dexterity");
        let cap = stats.field(name, "Ability Modifier Cap").and_then(|c| c.parse().ok());
        let plain = stats.field(name, "ArmorType").is_none_or(|t| t == "None" || t == "Cloth");
        let heft =
            ["LightArmor", "MediumArmor", "HeavyArmor"].iter().zip(1..).find(|(group, _)| stats.field(name, "Proficiency Group").is_some_and(|g| g.contains(**group))).map_or(0, |(_, heft)| heft);
        out.insert(name.clone(), Armour { class, dexterity, cap, plain, heft });
    }
    out
}

/// The body armours of the game in `game_dir`, read from its packages.
pub(super) fn load(game_dir: &Path) -> HashMap<String, Armour> {
    let out = armours(&stats::read(game_dir, &["Armor.txt"]));
    log_info!(LOG, "{} body armours in the game's data", out.len());
    out
}

/// A weapon, as the game's data describes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Weapon {
    /// what a blow of it does on average, held in one hand
    pub(super) one: f64,
    /// what a blow of it does held in both hands (a versatile weapon's more; a two-handed weapon's only way)
    pub(super) both: f64,
    /// whether it takes both hands
    pub(super) two_handed: bool,
    /// whether it shoots
    pub(super) ranged: bool,
    /// whether the nimble strike with it as well as the strong
    pub(super) finesse: bool,
    /// whether it is light: a second such blade goes in the other hand
    pub(super) light: bool,
    /// what it brings beside its blow
    pub(super) gift: Gift,
    /// whom of the party it is wished for by name, and what that adds to its worth in their hand
    pub(super) meant: Option<(&'static str, f64)>,
}

/// How much what a weapon brings beside its blow counts for one who strikes with it, for each point of a blow.
const GIFT_STRUCK: f64 = 0.4;
/// How much a weapon's blow counts for one who casts, and hardly ever strikes with it.
const BLOW_CAST: f64 = 0.2;
/// The modifier a weapon's own worth is told for, and how much more (or less) often a blow lands with each point above it (or below): one throw in twenty more of the twelve or so that land.
const USUAL: (i64, f64) = (3, 0.08);

impl Weapon {
    /// What a blow of it does in the hand of one whose other hand is `free` or not (None: it cannot be held so).
    pub(super) fn blow(&self, free: bool) -> Option<f64> {
        match (free, self.two_handed) {
            (true, _) => Some(self.both),
            (false, false) => Some(self.one),
            (false, true) => None,
        }
    }

    /// This weapon as the thing of the entry `stat` in the game's stats: with what that brings beside its blow, and whom of `party` it
    /// is wished for by name ([`wishes::meant`]).
    pub(super) fn of(self, stat: &str, gifts: &HashMap<String, Gift>, party: &[String]) -> Weapon {
        Weapon { gift: gifts.get(stat).copied().unwrap_or_default(), meant: wishes::meant(stat, party), ..self }
    }

    /// What it is worth in the hand of `member`, whose modifiers of `strength` and dexterity are these, the other hand `free` or not: None where it cannot be held so, or is wished for for
    /// another.
    pub(super) fn serves_to(&self, member: &str, able: (i64, i64), free: bool) -> Option<f64> {
        let plain = self.serves(free, caster(member), able)?;
        match self.meant {
            Some((who, points)) if same(who, member) => Some(plain + points),
            Some(_) => None,
            None => Some(plain),
        }
    }

    /// What it is worth in the hand of one whose other hand is `free` or not: by its blow mostly to one who strikes, by what else
    /// it brings to a `caster`. (A blow is as good as the arm behind it, strong or nimble: Astarion, nimble and weak, took a longsword for its die over the dagger he hits with half as often
    /// again, and harder, 2026-12-26.)
    pub(super) fn serves(&self, free: bool, caster: bool, (strength, dexterity): (i64, i64)) -> Option<f64> {
        let arm = if self.ranged {
            dexterity
        } else if self.finesse {
            strength.max(dexterity)
        } else {
            strength
        };
        let blow = (self.blow(free)? + arm as f64).max(1.0) * (1.0 + USUAL.1 * (arm - USUAL.0) as f64).max(0.1);
        Some(if caster { BLOW_CAST * blow + self.gift.caster } else { blow + GIFT_STRUCK * self.gift.striker })
    }
}

/// What dice written as the data writes them (`2d6`, `1d8+1`) come to on average.
pub(super) fn dice(text: &str) -> Option<f64> {
    let (rolls, more) = text.split_once('+').map_or((text, 0.0), |(d, k)| (d, k.trim().parse().unwrap_or(0.0)));
    let (n, sides) = rolls.trim().split_once('d')?;
    let (n, sides): (f64, f64) = (n.parse().ok()?, sides.parse().ok()?);
    Some(n * (sides + 1.0) / 2.0 + more)
}

/// The weapons among the entries, by name (what the story lends for a quest and a torch are none).
pub(super) fn weapons(stats: &Stats) -> HashMap<String, Weapon> {
    let mut out = HashMap::new();
    for name in stats.names() {
        let ranged = match stats.field(name, "Slot") {
            Some(slot) if slot == HANDS.0 => false,
            Some(slot) if slot == HANDS.1 => true,
            _ => continue,
        };
        let properties = stats.field(name, "Weapon Properties").unwrap_or_default();
        let Some(damage) = stats.field(name, "Damage").and_then(dice) else { continue };
        if name.starts_with("Quest_") || name.starts_with('_') || properties.contains("Torch") {
            continue;
        }
        let boosts = stats.field(name, "DefaultBoosts").unwrap_or_default();
        let enchantment: f64 = boosts.split_once("WeaponEnchantment(").and_then(|(_, rest)| rest.split(')').next()).and_then(|n| n.parse().ok()).unwrap_or(0.0);
        // (Dice of another kind that go with every blow: `WeaponDamage(1d4, Radiant)` on a glaive of moonlight.)
        let more: f64 = boosts.split(';').filter_map(|b| b.trim().strip_prefix("WeaponDamage(")).filter_map(|b| b.split([',', ')']).next()).filter_map(dice).sum();
        let own = more + ENCHANTED * enchantment;
        let one = damage + own;
        let both = stats.field(name, "VersatileDamage").and_then(dice).map_or(one, |d| d + own);
        out.insert(
            name.clone(),
            Weapon {
                one,
                both,
                two_handed: properties.contains("Twohanded"),
                ranged,
                finesse: properties.contains("Finesse"),
                light: properties.contains("Light"),
                gift: Gift::default(),
                meant: None,
            },
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weapons_are_weighed_by_their_dice_their_hands_and_their_enchantment() {
        let text = r#"
new entry "_BaseWeapon"
type "Weapon"
data "Damage" "1d4"
data "Slot" "Melee Main Weapon"

new entry "WPN_Greatsword"
using "_BaseWeapon"
data "Damage" "2d6"
data "Weapon Properties" "Twohanded;Heavy;Melee;Dippable"

new entry "WPN_Greatsword_1"
using "WPN_Greatsword"
data "DefaultBoosts" "WeaponEnchantment(1);WeaponProperty(Magical)"

new entry "MAG_Moonlight_Glaive"
using "WPN_Greatsword"
data "Damage" "1d10"
data "DefaultBoosts" "WeaponEnchantment(2);WeaponProperty(Magical);WeaponDamage(1d4, Radiant)"

new entry "WPN_Longsword"
using "_BaseWeapon"
data "Damage" "1d8"
data "VersatileDamage" "1d10"
data "Weapon Properties" "Versatile;Melee;Dippable"

new entry "WPN_Shortbow"
using "_BaseWeapon"
data "Damage" "1d6"
data "Slot" "Ranged Main Weapon"
data "Weapon Properties" "Ammunition;Twohanded;Dippable"

new entry "WPN_Torch"
using "_BaseWeapon"
data "Weapon Properties" "Melee;Dippable;Light;AddToHotbar;Torch"

new entry "Quest_GLO_Moonlantern"
using "_BaseWeapon"
"#;
        let mut stats = Stats::default();
        stats.parse(text);
        let known = weapons(&stats);
        assert_eq!(known.len(), 5, "a torch, a quest's lantern and the bare base are no weapons");
        assert_eq!((dice("2d6"), dice("1d8+1"), dice("sword")), (Some(7.0), Some(5.5), None));
        let (sword, magic, long, bow) = (known["WPN_Greatsword"], known["WPN_Greatsword_1"], known["WPN_Longsword"], known["WPN_Shortbow"]);
        assert_eq!((sword.blow(true), sword.blow(false)), (Some(7.0), None), "a two-handed sword is none for one with a shield");
        assert_eq!(magic.blow(true), Some(8.5));
        assert_eq!((long.blow(true), long.blow(false)), (Some(5.5), Some(4.5)), "a versatile sword does more in both hands");
        assert_eq!(known["MAG_Moonlight_Glaive"].blow(true), Some(5.5 + 2.5 + 3.0), "its own dice go with every blow");
        assert!(bow.ranged && !sword.ranged && bow.blow(true) == Some(3.5));
        let dagger = Weapon { finesse: true, both: 2.5, one: 2.5, ..long };
        assert!(dagger.serves(true, false, (-1, 3)) > long.serves(true, false, (-1, 3)), "the nimble strike with what is made for them");
        assert!(dagger.serves(true, false, (3, 1)) < long.serves(true, false, (3, 1)), "and the strong with what weighs");
    }

    #[test]
    fn armours_are_read_with_what_they_are_using() {
        let text = r#"
new entry "_Body"
type "Armor"
data "Slot" "Breast"
data "ArmorType" "None"
data "Armor Class Ability" "None"

new entry "ARM_Robe_Body"
type "Armor"
using "_Body"
data "ArmorClass" "10"
data "Armor Class Ability" "Dexterity"

new entry "ARM_HalfPlate_Body"
type "Armor"
using "_Body"
data "ArmorClass" "15"
data "ArmorType" "HalfPlate"
data "Armor Class Ability" "Dexterity"
data "Ability Modifier Cap" "2"
data "Proficiency Group" "MediumArmor"

new entry "ARM_HalfPlate_Githyanki"
type "Armor"
using "ARM_HalfPlate_Body"
data "RootTemplate" "38c63f49-3c50-46d0-90d3-68b247542c36"

new entry "ARM_Boots_Leather"
type "Armor"
data "Slot" "Boots"
data "ArmorClass" "0"
"#;
        let mut stats = Stats::default();
        stats.parse(text);
        let known = armours(&stats);
        assert_eq!(known.len(), 3, "the body armours with a class: boots and the bare base are none");
        let plate = known["ARM_HalfPlate_Githyanki"];
        assert_eq!(plate, Armour { class: 15, dexterity: true, cap: Some(2), plain: false, heft: 2 });
        let robe = known["ARM_Robe_Body"];
        // A barbarian of dexterity +1 and constitution +2: 13 in a robe, 16 in half plate; a nimble rogue (+4) gains less.
        assert_eq!((robe.worn(1, 2), plate.worn(1, 2)), (13, 16));
        assert_eq!((robe.worn(4, 0), plate.worn(4, 0)), (14, 17));
    }
}
