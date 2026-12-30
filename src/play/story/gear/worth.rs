//! What a thing worn or held is worth to one who fights hand to hand, and to one who casts, by what the game's data say it does.
//!
//! A hat with a brim and the helmet of Sarevok go in the same place, and the bot once filled the places that were empty and no
//! others: with a plain hat on her head Tav sent the helmet to the camp's chest, where Ketheric's armour, the hat of fire acuity
//! and some sixty more magic things lay while the party fought the last act in plain leather (2026-12-16). What a thing brings is
//! written in its boosts (`AC(1);RollBonus(SavingThrow,1)`), in those of the passives it gives, and, roughly, in its rarity.

use std::collections::HashMap;

use crate::map::stats::Stats;

/// What a thing brings to one who fights hand to hand and to one who casts, in points: one is about a point on every attack or
/// half a point of armour.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Gift {
    /// to one who fights hand to hand
    pub(super) striker: f64,
    /// to one who casts
    pub(super) caster: f64,
}

impl Gift {
    /// What it brings to one who casts (`caster`) or strikes.
    pub(super) fn to(&self, caster: bool) -> f64 {
        if caster {
            self.caster
        } else {
            self.striker
        }
    }

    /// The same to both.
    const fn both(points: f64) -> Gift {
        Gift { striker: points, caster: points }
    }

    /// This and `other`, `times` over.
    fn plus(self, other: Gift, times: f64) -> Gift {
        Gift { striker: self.striker + other.striker * times, caster: self.caster + other.caster * times }
    }
}

/// What a rarity is worth by itself: the rarer, the more there is to a thing that is not read here.
const RARITIES: [(&str, f64); 4] = [("Uncommon", 0.5), ("Rare", 1.0), ("VeryRare", 1.8), ("Legendary", 2.6)];
/// How much of a boost that holds only on a condition is counted.
const ON_CONDITION: f64 = 0.4;
/// What a passive that does something by itself (heals its wearer, harms whoever strikes it) is worth beside its boosts.
const DOES: f64 = 0.5;
/// Things worth more, or less, than their boosts tell, by a part of the name: to strikers, to casters.
const KNOWN: [(&str, Gift); 24] = [
    // (Two points more on every spell for each fire thrown, up to ten: no hat does more for a wizard with a fireball.)
    ("ArcaneAcuityOnFireDamage_Hat", Gift { striker: 0.0, caster: 5.0 }),
    ("ArcaneAcuity", Gift { striker: 0.5, caster: 3.0 }),
    // (Boots that fly: an enemy across a chasm is in reach.)
    ("PsionicMovement_Boots", Gift { striker: 2.5, caster: 1.5 }),
    ("RadiatingOrb", Gift { striker: 0.5, caster: 2.0 }),
    ("LegendaryEvasion", Gift::both(1.5)),
    // (Two points of radiance on every hit at whoever stands in the light: the ring by the Gauntlet's necromancer.)
    ("DamageBonusOnIlluminatedTarget", Gift { striker: 2.0, caster: 2.0 }),
    // (A second leap, dash or drink with every fire spell cast, and one more a turn for whoever is under half its life.)
    ("BonusActionOnFireSpell", Gift { striker: 0.0, caster: 3.5 }),
    ("LowHP_BonusAction_Helmet", Gift { striker: 2.5, caster: 1.0 }),
    // (Moves a third farther from a fight's first turn on.)
    ("MomentumOnCombatStart", Gift { striker: 1.5, caster: 0.8 }),
    // (A second blow with the scimitar each turn.)
    ("OfSpeed_Scimitar", Gift { striker: 3.0, caster: 0.0 }),
    // (A slot of every level but the highest given back a day, and the storm it is bound to.)
    ("TheChromatic_Staff", Gift { striker: 0.0, caster: 4.0 }),
    // (A slot of the caster's own choosing given back a day: the amulet of Moonrise's warden.)
    ("SpellSlotRestoration", Gift { striker: 0.0, caster: 3.0 }),
    ("OfSpellPower_Quarterstaff", Gift { striker: 0.0, caster: 2.0 }),
    ("TheAmplifier", Gift { striker: 0.0, caster: 1.0 }),
    ("ArcaneTrickster_Ring", Gift { striker: 0.8, caster: 1.0 }),
    ("Radiant_Radiating_Helmet", Gift::both(1.0)),
    ("HeatOnWeaponDamage", Gift { striker: 0.8, caster: 0.0 }),
    ("ParalyzingCritical", Gift { striker: 2.0, caster: 0.0 }),
    ("Barbarian_Magic_Armor", Gift { striker: 1.0, caster: 0.0 }),
    // (For those of another calling, or for show.)
    ("Shapeshift", Gift::both(-3.0)),
    ("Bard", Gift::both(-0.8)),
    ("PassWithoutTrace", Gift::both(-0.5)),
    ("CircletOfMyrkul", Gift::both(-0.5)),
    ("Surgeon_Syringe", Gift::both(-1.0)),
];

/// What dice (`1d4`) or a number come to on average.
fn amount(text: &str) -> f64 {
    let text = text.trim();
    super::kinds::dice(text).or_else(|| text.parse().ok()).unwrap_or(0.0)
}

/// The parts of `text` between the `at`s that stand in no brackets.
fn parts(text: &str, at: char) -> Vec<&str> {
    let (mut depth, mut from, mut out) = (0i32, 0, Vec::new());
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ if c == at && depth == 0 => {
                out.push(text[from..i].trim());
                from = i + c.len_utf8();
            }
            _ => {}
        }
    }
    out.push(text[from..].trim());
    out.retain(|part| !part.is_empty());
    out
}

/// What the boosts written in `text` bring.
fn boosts(text: &str) -> Gift {
    let mut sum = Gift::default();
    for boost in parts(text, ';') {
        // (`IF(a condition):Boost(...)`.)
        let (boost, share) = match boost.strip_prefix("IF").map(str::trim_start).filter(|rest| rest.starts_with('(')) {
            Some(rest) => match parts(rest, ':')[..] {
                [_, then, ..] => (then, ON_CONDITION),
                _ => continue,
            },
            None => (boost, 1.0),
        };
        let Some((name, rest)) = boost.split_once('(') else { continue };
        let args = parts(rest.trim_end().strip_suffix(')').unwrap_or(rest), ',');
        sum = sum.plus(one(name.trim(), &args), share);
    }
    sum
}

/// What one boost brings.
fn one(name: &str, args: &[&str]) -> Gift {
    let arg = |i: usize| args.get(i).copied().unwrap_or_default();
    let n = |i: usize| amount(arg(i));
    match name {
        "AC" => Gift::both(2.0 * n(0)),
        "SpellSaveDC" => Gift { striker: 0.1, caster: 2.0 * n(0) },
        "RollBonus" => match arg(0) {
            "MeleeSpellAttack" | "RangedSpellAttack" => Gift { striker: 0.0, caster: n(1) },
            "SavingThrow" => Gift::both(if args.len() > 2 { 0.4 } else { 1.5 } * n(1)),
            kind if kind.contains("Attack") => Gift { striker: 2.0 * n(1), caster: 0.5 * n(1) },
            _ => Gift::both(0.2 * n(1)),
        },
        "DamageBonus" | "WeaponDamage" | "CharacterWeaponDamage" | "CharacterUnarmedDamage" => Gift { striker: n(0), caster: 0.4 * n(0) },
        "ReduceCriticalAttackThreshold" => Gift { striker: 1.5 * n(0), caster: 0.5 * n(0) },
        "Ability" => match arg(0) {
            "Strength" => Gift { striker: 1.2 * n(1), caster: 0.0 },
            "Constitution" => Gift::both(0.8 * n(1)),
            "Dexterity" => Gift::both(0.5 * n(1)),
            _ => Gift { striker: 0.1 * n(1), caster: 0.9 * n(1) },
        },
        // (Strength 23, constitution 23, dexterity 18: a point or three on every blow, or a life longer by a third.)
        "AbilityOverrideMinimum" => match arg(0) {
            "Strength" => Gift { striker: (n(1) - 15.0).max(1.0) * 0.6, caster: 0.2 },
            "Constitution" => Gift::both((n(1) - 14.0).max(1.0) * 0.4),
            "Dexterity" => Gift::both((n(1) - 14.0).max(1.0) * 0.4),
            _ => Gift { striker: 0.2, caster: 1.0 },
        },
        "DamageReduction" => Gift::both(if arg(0) == "All" { 1.5 } else { 0.3 } * n(2)),
        "Resistance" => Gift::both(0.6),
        "Advantage" => Gift::both(match arg(0) {
            "AttackRoll" => 3.0,
            "AllSavingThrows" => 3.0,
            "SavingThrow" => 0.8,
            _ => 0.2,
        }),
        "Disadvantage" => Gift::both(match arg(0) {
            "AttackRoll" | "AllSavingThrows" => -3.0,
            "SavingThrow" => -0.5,
            _ => -0.1,
        }),
        "ActionResource" => match arg(0) {
            "Movement" => Gift { striker: 0.35 * n(1), caster: 0.2 * n(1) },
            "SpellSlot" => Gift { striker: 0.2, caster: 2.5 * n(1) },
            "ActionPoint" => Gift::both(8.0 * n(1)),
            "BonusActionPoint" => Gift::both(5.0 * n(1)),
            _ => Gift::both(0.5),
        },
        "UnlockSpell" => match arg(0) {
            spell if ["Fly", "DimensionDoor", "MistyStep", "Haste"].iter().any(|s| spell.contains(s)) => Gift { striker: 1.5, caster: 2.0 },
            spell if spell.contains("DisguiseSelf") => Gift::default(),
            _ => Gift::both(0.5),
        },
        "UnlockInterrupt" => Gift::both(0.5),
        "Initiative" => Gift::both(0.5 * n(0)),
        "IncreaseMaxHP" => Gift::both(0.1 * n(0)),
        "StatusImmunity" => Gift::both(0.2),
        _ => Gift::both(0.1),
    }
}

/// What each thing worn or held of the game's data brings beside its armour class and its blow, by name.
pub(super) fn gifts(stats: &Stats) -> HashMap<String, Gift> {
    let mut out = HashMap::new();
    for name in stats.names().filter(|name| stats.field(name, "Slot").is_some()) {
        let field = |key: &str| stats.field(name, key).unwrap_or_default();
        let rarity = RARITIES.iter().find(|(rarity, _)| *rarity == field("Rarity")).map_or(0.0, |(_, points)| *points);
        let mut gift = Gift::both(rarity).plus(boosts(field("Boosts")), 1.0);
        for passive in field("PassivesOnEquip").split(';').map(str::trim).filter(|p| !p.is_empty()) {
            // (A passive with a condition of its own counts as its boosts with one do.)
            let share = if stats.field(passive, "BoostConditions").is_some_and(|c| !c.is_empty()) { ON_CONDITION } else { 1.0 };
            gift = gift.plus(boosts(stats.field(passive, "Boosts").unwrap_or_default()), share);
            if stats.field(passive, "StatsFunctors").is_some_and(|f| !f.is_empty()) {
                gift = gift.plus(Gift::both(DOES), 1.0);
            }
        }
        // (A weapon's enchantment and its own dice are weighed with its blow: see `super::kinds::weapons`.)
        for own in field("DefaultBoosts").split(';').filter(|b| !["WeaponEnchantment(", "WeaponProperty(", "WeaponDamage("].iter().any(|k| b.trim().starts_with(k))) {
            gift = gift.plus(boosts(own), 1.0);
        }
        if let Some((_, known)) = KNOWN.iter().find(|(part, _)| name.contains(part)) {
            gift = gift.plus(*known, 1.0);
        }
        // (A shield's own class.)
        if stats.field(name, "Slot") == Some(super::HANDS.2) {
            gift = gift.plus(Gift::both(2.0 * amount(field("ArmorClass"))), 1.0);
        }
        out.insert(name.clone(), gift);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boosts_are_read_with_their_conditions() {
        assert_eq!(parts("IF(a;b):AC(1);AC(2)", ';'), vec!["IF(a;b):AC(1)", "AC(2)"]);
        assert_eq!(boosts("AC(1)"), Gift::both(2.0));
        assert_eq!(boosts("IF(HasStatus('SG_Frightened', context.Target)):AC(1)"), Gift::both(2.0 * ON_CONDITION));
        assert_eq!(boosts("RollBonus(SavingThrow, 1, Constitution)"), Gift::both(0.4));
        assert!(boosts("SpellSaveDC(1);RollBonus(MeleeSpellAttack, 1)").caster > 2.0);
        assert!(boosts("WeaponDamage(1d4, Radiant)").striker > 2.0);
    }

    #[test]
    fn a_helmet_of_renown_is_worth_more_than_a_plain_hat() {
        let mut stats = Stats::default();
        stats.parse(
            r#"
new entry "ARM_Hat_Wizard_D"
type "Armor"
data "Slot" "Helmet"

new entry "UNI_ARM_Sarevok_Horned_Helmet"
type "Armor"
data "Slot" "Helmet"
data "Rarity" "VeryRare"
data "Boosts" "RollBonus(SavingThrow, 1, Constitution)"
data "PassivesOnEquip" "Sight"

new entry "Sight"
type "PassiveData"
data "Boosts" "ReduceCriticalAttackThreshold(1);DarkvisionRange(3)"

new entry "MAG_Fire_ArcaneAcuityOnFireDamage_Hat"
type "Armor"
data "Slot" "Helmet"
data "Rarity" "Uncommon"
"#,
        );
        let gifts = gifts(&stats);
        assert_eq!(gifts.len(), 3, "a passive is nothing to wear");
        let (plain, horned, acuity) = (gifts["ARM_Hat_Wizard_D"], gifts["UNI_ARM_Sarevok_Horned_Helmet"], gifts["MAG_Fire_ArcaneAcuityOnFireDamage_Hat"]);
        assert_eq!(plain, Gift::default());
        assert!(horned.striker > acuity.striker && horned.striker > 3.0, "{horned:?}");
        assert!(acuity.caster > horned.caster, "the wizard's is the hat of fire");
    }
}
