//! What a status is worth in a fight, told from what the game's data have it do: a turn lost, a blow that goes wide, two points of armour.
//!
//! All of it is measured in hit points, as the blasts are: what the party does not take, or the enemy does.

use super::read::{average, calls};
use crate::map::stats::Stats;

/// How often a blow lands, or a saving throw fails, about.
pub(super) const LANDS: f64 = 0.6;
/// The least a status is worth for a turn's action to go on it.
pub(super) const LEAST: f64 = 3.0;
/// How many turns of a status count at the most: fights are short.
const TURNS: f64 = 3.0;
/// The groups of the statuses that keep an enemy from fighting, with what each is worth a turn.
const GROUPS: [(&str, f64); 15] = [
    ("SG_Charmed", 3.0),
    ("SG_Incapacitated", 9.0),
    ("SG_Paralyzed", 12.0),
    ("SG_Stunned", 11.0),
    ("SG_Petrified", 11.0),
    ("SG_Sleeping", 8.0),
    ("SG_Dominated", 11.0),
    ("SG_Mad", 7.0),
    ("SG_Confused", 6.0),
    ("SG_Fleeing", 7.0),
    ("SG_Prone", 5.0),
    ("SG_Restrained", 4.0),
    ("SG_Frightened", 4.0),
    ("SG_Blinded", 5.0),
    ("SG_Poisoned", 4.0),
];
/// Statuses whose doing the data do not tell in so many words, or tell too well of: harm and good a turn.
const KNOWN: [(&str, f64, f64); 33] = [
    ("BANISHED", 10.0, 0.0),
    ("DISARM", 2.0, 0.0),
    ("POLYMORPH_SHEEP", 9.0, 0.0),
    ("CHARMED", 3.0, 0.0),
    ("CONFUSION", 6.0, 0.0),
    ("HARM", 14.0, 0.0),
    ("HEXBLADES_CURSE", 4.0, 0.0),
    ("VOW_OF_ENMITY", 4.0, 0.0),
    ("WITCH_BOLT", 2.0, 0.0),
    ("ENSNARING_STRIKE", 8.0, 0.0),
    ("WET", 0.0, 0.0),
    ("HEROISM", 0.0, 4.0),
    ("CRUSADERS_MANTLE", 0.0, 6.0),
    ("BLINK", 0.0, 5.0),
    ("HOLY_REBUKE", 0.0, 2.5),
    ("SHILLELAGH", 0.0, 2.5),
    ("MIRROR_IMAGE_3", 0.0, 6.0),
    ("MIRROR_IMAGE_2", 0.0, 0.0),
    ("MIRROR_IMAGE_1", 0.0, 0.0),
    ("GASEOUS_FORM", 0.0, 0.0),
    ("ACTION_SURGE", 0.0, 0.0),
    ("DISPEL_EVIL_AND_GOOD", 0.0, 1.0),
    // (Those only something worn or held lays, whose doing a passive of theirs tells: shields that burn who strikes, a mark, auras, a swing with all one's weight. The user, 2026-12-26: "try
    // to make full use of all equipment skills".)
    ("HUNTERS_MARK", 4.0, 0.0),
    ("FIRE_SHIELD_CHILL", 0.0, 4.0),
    ("FIRE_SHIELD_WARM", 0.0, 4.0),
    ("FULL_SWING", 0.0, 4.0),
    ("MAG_FLAMING_FIST_BLAZING_RETALIATION", 0.0, 3.0),
    ("MAG_DEVOTEES_MACE_HEALING_AURA", 0.0, 6.0),
    ("MAG_CHARGED_LIGHTNING_AURA", 0.0, 6.0),
    ("MAG_CHARGED_LIGHTNING_LIGHTNING_BLAST", 0.0, 3.0),
    ("MAG_CHARGED_LIGHTNING_ENSNARING_SHOCK", 5.0, 0.0),
    ("MAG_HARPERS_SINGING_SWORD_SINGING_AURA", 0.0, 4.0),
    ("MAG_HARPERS_SINGING_SWORD_SHRIEKING_AURA", 0.0, 4.0),
];
/// The most one skill's status is worth: a turn or three of one enemy, or of one of the party.
const MOST: (f64, f64) = (30.0, 20.0);
/// The kinds of statuses that hide who bears them, or make another creature of it: no help in the blows to come.
const NO_HELP: [&str; 3] = ["SNEAKING", "INVISIBLE", "POLYMORPHED"];
/// What a turn of a plain blow does, about, in hit points.
const BLOW: f64 = 9.0;

/// What a status is worth: as harm to an enemy that bears it, and as good to one of the party that does.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Worth {
    /// the harm
    pub(super) harm: f64,
    /// the good
    pub(super) good: f64,
}

impl Worth {
    /// Both together.
    pub(super) fn with(self, other: Worth) -> Worth {
        Worth { harm: (self.harm + other.harm).min(MOST.0), good: (self.good + other.good).min(MOST.1) }
    }

    /// So many times it.
    pub(super) fn times(self, many: f64) -> Worth {
        Worth { harm: self.harm * many, good: self.good * many }
    }
}

/// What the status `name` is worth, borne for so many `turns` (fewer than none: till it is taken off).
pub(super) fn of(statuses: &Stats, name: &str, turns: f64) -> Worth {
    let field = |key: &str| statuses.field(name, key).unwrap_or("");
    let lasts = if turns < 0.0 { TURNS } else { turns.clamp(1.0, TURNS) };
    if let Some((_, harm, good)) = KNOWN.iter().find(|(known, ..)| *known == name) {
        return Worth { harm: *harm, good: *good }.times(lasts);
    }
    let mut each = Worth { harm: GROUPS.iter().filter(|(group, _)| field("StatusGroups").split(';').any(|g| g.trim() == *group)).map(|(_, worth)| *worth).fold(0.0, f64::max), good: 0.0 };
    let mut once = Worth::default();
    // (What holds only against some kinds, fiends or the undead, is not counted on.)
    for call in calls(field("Boosts")).into_iter().filter(|c| !c.hint && !c.when.as_ref().is_some_and(|when| when.contains("Tagged(") && !when.contains("not Tagged("))) {
        let arg = |at: usize| call.with.get(at).map_or("", String::as_str);
        let amount = |at: usize| {
            let text = arg(at);
            text.strip_prefix('-').map_or_else(|| average(text), |rest| -average(rest))
        };
        let (harm, good) = match (call.what.as_str(), arg(0)) {
            ("AC", _) => (-1.5 * amount(0), 1.5 * amount(0)),
            ("Disadvantage", "AttackTarget") => (0.0, 5.0),
            ("Advantage", "AttackTarget") => (4.0, -4.0),
            ("Advantage", "AttackRoll") | ("SourceAdvantageOnAttack", _) => (0.0, 4.0),
            ("Disadvantage", "AttackRoll") => (4.0, -4.0),
            ("Disadvantage", "SavingThrow") => (1.0, -1.0),
            ("RollBonus", "Attack") => (-amount(1), amount(1)),
            ("RollBonus", "SavingThrow") => (-0.5 * amount(1), 0.5 * amount(1)),
            ("WeaponDamage" | "CharacterWeaponDamage" | "CharacterUnarmedDamage" | "DamageBonus", _) => (0.0, amount(0)),
            ("WeaponAttackRollBonus", _) => (0.0, amount(0)),
            ("WeaponEnchantment", _) => (0.0, 2.0 * amount(0)),
            ("HalveWeaponDamage", _) => (BLOW / 2.0, -BLOW / 2.0),
            // (What the party's blades do is done twice over.)
            ("Resistance", "Slashing" | "Piercing" | "Bludgeoning" | "All") if arg(1).contains("Vulnerable") => (BLOW, -BLOW),
            ("Resistance", _) if arg(1).contains("Vulnerable") => (2.0, -2.0),
            ("ReduceCriticalAttackThreshold", _) => (0.0, 2.0 * amount(0)),
            ("ProjectileDeflect", _) => (0.0, 3.0),
            ("Resistance", _) if arg(1).contains("Resistant") || arg(1).contains("Immune") => (0.0, 1.0),
            ("WeaponDamageResistance", _) => (0.0, 1.5),
            ("ActionResource", "ActionPoint") => (0.0, BLOW * amount(1).signum()),
            ("ActionResourceBlock", "ActionPoint") => (BLOW, -BLOW),
            ("ActionResourceBlock", "Movement") => (3.0, -3.0),
            ("ActionResourceMultiplier", "Movement") => (1.5, -1.5),
            ("Reroll", "Damage") => (0.0, 2.0),
            ("TemporaryHP" | "IncreaseMaxHP", _) => {
                once.good += amount(0).max(4.0);
                (0.0, 0.0)
            }
            _ => (0.0, 0.0),
        };
        (each.harm, each.good) = (each.harm + harm.max(0.0), each.good + good);
    }
    for call in calls(field("TickFunctors")).iter().filter(|c| c.what == "DealDamage" && !c.hint) {
        each.harm += average(call.with.first().map_or("", String::as_str));
    }
    // (One that only lays another: that one's.)
    for call in calls(field("OnApplyFunctors")).iter().filter(|c| c.what == "ApplyStatus" && !c.hint) {
        let next = call.with.first().map_or("", String::as_str);
        if KNOWN.iter().any(|(known, ..)| *known == next) || GROUPS.iter().any(|(group, _)| statuses.field(next, "StatusGroups").is_some_and(|groups| groups.contains(group))) {
            let turns = call.with.get(2).and_then(|t| t.parse::<f64>().ok()).unwrap_or(1.0);
            once = once.with(if next == name { Worth::default() } else { of(statuses, next, turns) });
        }
    }
    if NO_HELP.contains(&field("StatusType")) {
        each.good = each.good.min(0.0);
    }
    Worth { harm: each.harm, good: each.good }.times(lasts).with(once)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A few statuses as the data have them.
    fn statuses() -> Stats {
        let mut stats = Stats::default();
        stats.parse(
            r#"
new entry "SHIELD_OF_FAITH"
data "Boosts" "AC(2)"
new entry "BANE"
data "Boosts" "RollBonus(Attack,-1d4);RollBonus(SavingThrow,-1d4)"
new entry "HOLD"
data "StatusGroups" "SG_Paralyzed;SG_Condition"
new entry "BLEEDING"
data "TickFunctors" "DealDamage(2, Slashing);AI_ONLY:DealDamage(1,Slashing)"
new entry "BRAND"
data "Boosts" "Resistance(Slashing, Vulnerable)"
new entry "PETPAL"
data "Boosts" "Tag(PETPAL)"
"#,
        );
        stats
    }

    #[test]
    fn a_status_is_weighed_by_what_it_does() {
        let of = |name: &str, turns: f64| of(&statuses(), name, turns);
        assert_eq!(of("SHIELD_OF_FAITH", -1.0).good, 9.0);
        assert!(of("BANE", 10.0).harm > LEAST && of("BANE", 10.0).good < 0.0);
        assert_eq!(of("HOLD", 1.0).harm, 12.0);
        assert_eq!(of("BLEEDING", 2.0).harm, 4.0);
        assert_eq!(of("BRAND", 3.0).harm, 27.0, "the blades' blows done twice over for three turns");
        assert_eq!(of("PETPAL", -1.0), Worth::default(), "talking with animals wins no fight");
        assert_eq!(of("UNKNOWN", 3.0), Worth::default());
    }
}
