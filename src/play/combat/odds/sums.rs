//! The sums behind a turn's choices: how often a blow, a shot or a spell of one of the party lands on an enemy, and what it takes off where it does, by the game's own rules and data (a die of
//! twenty and the bonus against the armour class, a saving throw against the caster's difficulty, resistances, critical hits). ("Do all forms of math calculations min max everything in the
//! fight", the user, 2026-12-26: every blow was taken to land three times in five and to do five and the level, against an imp in rags and a cambion in plate whom no plain steel hurts
//! by more than half alike.)

use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

use serde_json::{json, Value};

use super::super::tactics::Foe;
use super::super::LOG;
use crate::bridge::osi::guid;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::map::stats::{self, Stats};
use crate::play::story::gear::HANDS;
use crate::play::Player;

/// The abilities, as the game asks for them; a saving throw is thrown with the one at its place here.
pub(in crate::play::combat) const ABILITIES: [&str; 6] = ["Strength", "Dexterity", "Constitution", "Intelligence", "Wisdom", "Charisma"];
/// How often an attack or a saving throw goes the way it hardly can: a twenty, or a one.
const HARDLY: f64 = 0.05;
/// What the armour class of one the game's data tell nothing of is taken to be.
const GUARD: i64 = 14;
/// What the armour class of a thing is.
const THING: i64 = 10;
/// The kinds of hurt.
const KINDS: [&str; 13] = ["Slashing", "Piercing", "Bludgeoning", "Fire", "Cold", "Lightning", "Thunder", "Acid", "Poison", "Force", "Radiant", "Necrotic", "Psychic"];
/// How often a skill the bot cannot read the throw of lands, about.
const USUALLY: f64 = 0.6;
/// The statuses, and the groups of them, that lay one open to every blow.
const OPEN: [&str; 7] = ["SG_Blinded", "SG_Restrained", "SG_Stunned", "SG_Paralyzed", "SG_Unconscious", "GUIDING_BOLT", "FAERIE_FIRE"];
/// The group of those that lay one on the ground.
const PRONE: &str = "SG_Prone";
/// How near an enemy stands to whom one who shoots or casts aims badly, in metres.
const IN_THE_FACE: f64 = 2.0;

/// The entries of the game's characters, armours, weapons, passives and things.
static DATA: OnceLock<Stats> = OnceLock::new();

/// Reads them from the game in `game_dir`, the first time it is asked.
pub(in crate::play::combat) fn learn(game_dir: Option<&Path>) {
    DATA.get_or_init(|| game_dir.map(|dir| stats::read(dir, &["Character.txt", "Armor.txt", "Weapon.txt", "Passive.txt", "Object.txt"])).unwrap_or_default());
}

/// How often one with this `bonus` hits an armour class of `guard`.
pub(in crate::play::combat) fn hits(bonus: i64, guard: i64) -> f64 {
    ((21 + bonus - guard) as f64 * HARDLY).clamp(HARDLY, 1.0 - HARDLY)
}

/// How often one with the bonus `save` fails a saving throw of the `difficulty`.
pub(in crate::play::combat) fn fails(difficulty: i64, save: i64) -> f64 {
    ((difficulty - save - 1) as f64 * HARDLY).clamp(HARDLY, 1.0 - HARDLY)
}

/// An ability's modifier.
fn modifier(score: i64) -> i64 {
    (score - 10).div_euclid(2)
}

/// The proficiency bonus of a character of this `level`.
pub(in crate::play::combat) fn proficiency(level: i64) -> i64 {
    2 + (level.max(1) - 1) / 4
}

/// What is known of an enemy.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::play::combat) struct Sheet {
    /// its armour class
    pub(in crate::play::combat) guard: i64,
    /// the bonus of each of its saving throws ([`ABILITIES`])
    pub(in crate::play::combat) saves: [i64; 6],
    /// its entry in the game's data
    entry: String,
    /// whether it throws its saving throws against spells twice and keeps the better
    wary: bool,
    /// whether whoever strikes at it throws twice and keeps the better, as it stands now (blinded, held, lit up)
    open: bool,
    /// whether it lies on the ground now: easier struck from near, harder shot
    prone: bool,
}

impl Default for Sheet {
    fn default() -> Self {
        Sheet { guard: GUARD, saves: [1; 6], entry: String::new(), wary: false, open: false, prone: false }
    }
}

impl Sheet {
    /// The share it takes of a hurt of this `kind` (`Slashing`), dealt by something `magical` or not.
    pub(in crate::play::combat) fn takes(&self, kind: &str, magical: bool) -> f64 {
        let Some(told) = DATA.get().and_then(|data| data.field(&self.entry, &format!("{kind}Resistance"))) else { return 1.0 };
        share(told, magical)
    }

    /// Whether the `status`, one of these `groups` of the game's (`SG_Frightened;SG_Condition`), never takes hold of it.
    pub(in crate::play::combat) fn shrugs_off(&self, status: &str, groups: &str) -> bool {
        DATA.get().and_then(|data| data.field(&self.entry, "PersonalStatusImmunities")).is_some_and(|told| immune(told, status, groups))
    }
}

/// Whether one the data tell to be immune to what is `told` (`SLEEP;SG_Frightened`) is so to the `status` of these `groups`.
fn immune(told: &str, status: &str, groups: &str) -> bool {
    told.split(';').map(str::trim).filter(|t| !t.is_empty()).any(|t| t == status || groups.split(';').any(|group| group.trim() == t))
}

/// How a skill is told to land on the one it is aimed at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::play::combat) enum Roll {
    /// it lands always (a magic missile)
    Sure,
    /// as a blow of the weapon in hand does
    Hand,
    /// as a shot of the bow does
    Shot,
    /// as a spell thrown from afar does
    Spell,
    /// as a spell by touch does
    Touch,
    /// where the one aimed at fails the saving throw of this ability ([`ABILITIES`])
    Save(usize),
    /// in some way the bot does not read
    Unread,
}

/// What is to be expected of a skill of one of the party against one enemy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::play::combat) struct Odds {
    /// how often it lands
    pub(in crate::play::combat) lands: f64,
    /// what a plain blow (or shot) does to this enemy where it lands
    pub(in crate::play::combat) blow: f64,
    /// the share the enemy takes of what the skill hurts beside the weapon
    pub(in crate::play::combat) takes: f64,
}

/// How often something that lands `once` of so many throws does with two of them, the better (`eased`) or the worse (`badly`) kept; both together are neither.
fn thrown(once: f64, eased: bool, badly: bool) -> f64 {
    match (eased, badly) {
        (true, false) => 1.0 - (1.0 - once) * (1.0 - once),
        (false, true) => once * once,
        _ => once,
    }
}

/// The share taken of a hurt the data tell `told` of (`ResistantToNonMagical`), dealt by something `magical` or not.
fn share(told: &str, magical: bool) -> f64 {
    let holds = |what: &str| told.split(';').any(|t| t.trim() == what || !magical && t.trim() == format!("{what}ToNonMagical") || magical && t.trim() == format!("{what}ToMagical"));
    if holds("Immune") {
        0.0
    } else if holds("Resistant") {
        0.5
    } else if holds("Vulnerable") {
        2.0
    } else {
        1.0
    }
}

/// What one of the party strikes or shoots with.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::play::combat) struct Arm {
    /// what is added to the die to hit
    pub(in crate::play::combat) bonus: i64,
    /// what its dice come to on the average, and the kind of hurt
    pub(in crate::play::combat) dice: f64,
    /// what is added to them
    pub(in crate::play::combat) more: f64,
    /// the kind of hurt it does
    pub(in crate::play::combat) kind: String,
    /// whether it is magical
    pub(in crate::play::combat) magical: bool,
}

impl Arm {
    /// How often it lands on `foe`, from `afar` or not, `badly` aimed (an enemy in the face of who shoots) or not.
    pub(in crate::play::combat) fn lands(&self, foe: &Sheet, afar: bool, badly: bool) -> f64 {
        thrown(hits(self.bonus, foe.guard), foe.open || foe.prone && !afar, badly || foe.prone && afar)
    }

    /// What it takes off `foe` where it lands.
    pub(in crate::play::combat) fn blow(&self, foe: &Sheet) -> f64 {
        (self.dice + self.more).max(1.0) * foe.takes(&self.kind, self.magical)
    }

    /// What a shot with it (or a throw of it) takes off `foe` on the whole, no more than the `hp` hit points it has: a twenty throws the dice twice.
    pub(in crate::play::combat) fn does(&self, foe: &Sheet, hp: i64, badly: bool) -> f64 {
        let has = hp.max(0) as f64;
        self.lands(foe, true, badly) * self.blow(foe).min(has) + HARDLY * (self.dice * foe.takes(&self.kind, self.magical)).min((has - self.blow(foe)).max(0.0))
    }
}

/// What one of the party fights with.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::play::combat) struct Arms {
    /// the weapon in hand (or its fists, its claws)
    pub(in crate::play::combat) hand: Arm,
    /// the bow or crossbow it carries
    pub(in crate::play::combat) shot: Option<Arm>,
    /// what is added to the die of its spells (their difficulty is eight more)
    pub(in crate::play::combat) spell: i64,
    /// its strength's modifier, and its proficiency
    pub(in crate::play::combat) arm: (i64, i64),
    /// its level
    pub(in crate::play::combat) level: i64,
}

impl Default for Arms {
    fn default() -> Self {
        Arms { hand: Arm { bonus: 5, dice: 4.5, more: 3.0, kind: "Slashing".into(), magical: false }, shot: None, spell: 5, arm: (3, 2), level: 1 }
    }
}

/// What the sums of a fight are made with, kept for as long as it lasts.
#[derive(Debug, Clone, Default)]
pub(in crate::play::combat) struct Sums {
    /// what is known of each enemy
    sheets: HashMap<String, Sheet>,
    /// what each of the party fights with, and the round and the things in hand it was looked up for
    arms: HashMap<String, (i64, Arms)>,
}

impl Sums {
    /// What is known of the enemy `name`.
    pub(in crate::play::combat) fn sheet(&self, name: &str) -> Sheet {
        self.sheets.get(guid(name)).cloned().unwrap_or_default()
    }

    /// What `who` of the party fights with.
    pub(in crate::play::combat) fn arms(&self, who: &str) -> Arms {
        self.arms.get(guid(who)).map(|(_, arms)| arms.clone()).unwrap_or_default()
    }

    /// What is to be expected of a skill of `who`'s that lands by `roll`, does hurt of this `kind` and is cast (`magic`) or struck, against the enemy `name`; `badly` aimed with an enemy
    /// in its face.
    pub(in crate::play::combat) fn odds(&self, who: &str, name: &str, (roll, kind, magic): (Roll, &str, bool), badly: bool) -> Odds {
        let (arms, foe) = (self.arms(who), self.sheet(name));
        let arm = arms.shot.as_ref().filter(|_| roll == Roll::Shot).unwrap_or(&arms.hand);
        let spell = Arm { bonus: arms.spell, ..arm.clone() };
        let lands = match roll {
            Roll::Sure => 1.0,
            Roll::Hand => arm.lands(&foe, false, false),
            Roll::Shot => arm.lands(&foe, true, badly),
            Roll::Spell => spell.lands(&foe, true, badly),
            Roll::Touch => spell.lands(&foe, false, false),
            Roll::Save(ability) => thrown(fails(8 + arms.spell, foe.saves[ability]), false, foe.wary && magic),
            Roll::Unread => USUALLY,
        };
        Odds { lands, blow: arm.blow(&foe), takes: foe.takes(kind, magic || arm.magical) }
    }
}

/// Whether one of `foes` stands in the face of who shoots at them: the shot is badly aimed.
pub(in crate::play::combat) fn in_the_face(foes: &[Foe]) -> bool {
    foes.iter().any(|f| f.seen && !f.asleep && f.distance <= IN_THE_FACE)
}

/// The numbers in the brackets of `call` in the data's `boosts` together: `AC(2)`.
fn boosted(boosts: &str, call: &str) -> i64 {
    boosts.split(';').filter_map(|b| b.trim().strip_prefix(call)?.strip_prefix('(')?.split(')').next()?.trim().parse::<i64>().ok()).sum()
}

/// The armour class of one with the entry `own` and this modifier of `dexterity`, wearing the things of the entries `worn`.
fn guard(data: &Stats, own: &str, dexterity: i64, worn: &[String]) -> i64 {
    let number = |entry: &str, field: &str| data.field(entry, field).and_then(|n| n.trim().parse::<i64>().ok());
    let mut class = None;
    let mut more = boosted(data.field(own, "DefaultBoosts").unwrap_or(""), "AC");
    for thing in worn {
        more += boosted(data.field(thing, "Boosts").unwrap_or(""), "AC") + boosted(data.field(thing, "DefaultBoosts").unwrap_or(""), "AC");
        let Some(armour) = number(thing, "ArmorClass") else { continue };
        match data.field(thing, "Slot") {
            Some("Breast") => {
                let from_dexterity = if data.field(thing, "Armor Class Ability") == Some("Dexterity") { number(thing, "Ability Modifier Cap").map_or(dexterity, |cap| dexterity.min(cap)) } else { 0 };
                class = Some(armour + from_dexterity);
            }
            _ => more += armour,
        }
    }
    class.unwrap_or_else(|| number(own, "Armor").unwrap_or(10) + dexterity) + more
}

/// The weapon of the entry `name` in the hands of one with these modifiers (`strength`, `dexterity`) and `proficiency` with it, held in `both` hands where it can be.
fn arm(data: &Stats, name: &str, (strength, dexterity): (i64, i64), proficiency: i64, both: bool) -> Option<Arm> {
    let field = |key: &str| data.field(name, key).unwrap_or("");
    let average = |dice: &str| {
        let (dice, more) = dice.split_once('+').map_or((dice, 0.0), |(d, k)| (d, k.trim().parse().unwrap_or(0.0)));
        let (n, sides) = dice.trim().split_once('d')?;
        Some(n.trim().parse::<f64>().ok()? * (sides.trim().parse::<f64>().ok()? + 1.0) / 2.0 + more)
    };
    let shoots = field("Slot") == HANDS.1;
    let ability = if shoots {
        dexterity
    } else if field("Weapon Properties").contains("Finesse") {
        strength.max(dexterity)
    } else {
        strength
    };
    let boosts = field("DefaultBoosts");
    let own = average(field("VersatileDamage")).filter(|_| both).or_else(|| average(field("Damage")))?;
    let extra: f64 = boosts.split(';').filter_map(|b| b.trim().strip_prefix("WeaponDamage(")?.split([',', ')']).next()).filter_map(average).sum();
    let enchanted = boosted(boosts, "WeaponEnchantment");
    Some(Arm {
        bonus: ability + proficiency + enchanted,
        dice: own + extra,
        more: (ability + enchanted) as f64,
        kind: field("Damage Type").to_string(),
        magical: enchanted > 0 || field("Weapon Properties").contains("Magical") || boosts.contains("WeaponProperty(Magical)"),
    })
}

/// The string at the end of each answer to `asks`, in their order.
fn told(player: &Player, asks: &[Value]) -> Result<Vec<Option<Value>>, BridgeError> {
    let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(asks)? };
    Ok(answers.iter().map(|a| Some(a).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.get("args")?.as_array()?.last().cloned())).collect())
}

/// Looks up what is known of the thing `obj`, to be broken: what it takes of each kind of hurt. (Its armour class is ten, as a thing's is that the data tell nothing else of.)
pub(in crate::play::combat) fn thing(player: &mut Player, obj: &str) -> Result<(), BridgeError> {
    if player.combat.sums.sheets.contains_key(guid(obj)) {
        return Ok(());
    }
    let entry = told(player, &[json!({ "query": "GetStatString", "args": [obj, null] })])?.first().and_then(|e| e.as_ref()?.as_str().map(str::to_string)).unwrap_or_default();
    let sheet = Sheet { guard: THING, saves: [0; 6], entry, ..Sheet::default() };
    let takes: Vec<String> = KINDS.iter().map(|kind| (kind, sheet.takes(kind, true))).filter(|(_, share)| (share - 1.0).abs() > 0.01).map(|(kind, share)| format!("{kind} x{share}")).collect();
    log_info!(LOG, "{obj} ({}): a thing to break; it takes {}", sheet.entry, if takes.is_empty() { "every hurt whole".to_string() } else { takes.join(", ") });
    player.combat.sums.sheets.insert(guid(obj).to_string(), sheet);
    Ok(())
}

/// Looks up what the sums of `who`'s turn against `foes` are made with: each enemy once a fight, `who`'s own arms once a round.
pub(in crate::play::combat) fn ready(player: &mut Player, who: &str, foes: &[Foe]) -> Result<(), BridgeError> {
    let Some(data) = DATA.get().filter(|data| data.has("Goblin_Melee")) else { return Ok(()) };
    let text = |v: &Option<Value>| v.as_ref().and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
    for foe in foes.iter().filter(|f| !player.combat.sums.sheets.contains_key(guid(&f.name))).collect::<Vec<_>>() {
        let name = foe.name.as_str();
        let mut asks = vec![json!({ "query": "GetStatString", "args": [name, null] })];
        asks.extend(ABILITIES.iter().map(|a| json!({ "query": "GetAbility", "args": [name, a, null] })));
        asks.extend(["Breast", HANDS.2, "Helmet"].iter().map(|slot| json!({ "query": "GetEquippedItem", "args": [name, slot, null] })));
        let answers = told(player, &asks)?;
        let entry = answers.first().and_then(text).unwrap_or_default();
        let score = |at: usize| answers.get(1 + at).and_then(Option::as_ref).and_then(Value::as_i64).unwrap_or(10);
        let things: Vec<Value> = answers.iter().skip(7).filter_map(text).map(|item| json!({ "query": "GetStatString", "args": [item, null] })).collect();
        let worn: Vec<String> = told(player, &things)?.iter().filter_map(text).collect();
        let boosts = data.field(&entry, "DefaultBoosts").unwrap_or("");
        let gifts = data.field(&entry, "Passives").unwrap_or("");
        let shielded: i64 = gifts.split(';').filter_map(|gift| data.field(gift.trim(), "Boosts")).map(|boosts| boosted(boosts, "AC")).sum();
        let trained = data.field(&entry, "ProficiencyBonus").and_then(|p| p.parse().ok()).filter(|p| *p > 0).unwrap_or(proficiency(foe.level));
        let mut saves = [0; 6];
        for (at, ability) in ABILITIES.iter().enumerate() {
            saves[at] = modifier(score(at)) + if boosts.contains(&format!("ProficiencyBonus(SavingThrow, {ability})")) { trained } else { 0 };
        }
        let guard = if entry.is_empty() { GUARD } else { guard(data, &entry, modifier(score(1)), &worn) + shielded };
        let sheet = Sheet { guard, saves, wary: gifts.contains("MagicResistance"), entry, open: false, prone: false };
        log_info!(
            LOG,
            "{name} ({}): armour class {}, saves {:?}, takes {} of plain steel's hurt{}",
            sheet.entry,
            sheet.guard,
            sheet.saves,
            sheet.takes("Slashing", false),
            if sheet.wary { ", wary of spells" } else { "" }
        );
        player.combat.sums.sheets.insert(guid(name).to_string(), sheet);
    }
    if player.combat.sums.arms.get(guid(who)).is_some_and(|(round, _)| *round == player.state.round) {
        return Ok(());
    }
    // (How each enemy stands is looked at anew with every turn.)
    let states: Vec<Value> = foes
        .iter()
        .flat_map(|f| {
            let ask = move |status: &str| json!({ "query": if status.starts_with("SG_") { "HasActiveStatusWithGroup" } else { "HasActiveStatus" }, "args": [f.name, status, null] });
            std::iter::once(PRONE).chain(OPEN).map(ask)
        })
        .collect();
    let on: Vec<bool> = told(player, &states)?.iter().map(|a| a.as_ref().and_then(Value::as_i64) == Some(1)).collect();
    for (foe, on) in foes.iter().zip(on.chunks(1 + OPEN.len())) {
        if let Some(sheet) = player.combat.sums.sheets.get_mut(guid(&foe.name)) {
            (sheet.prone, sheet.open) = (on[0], on[1..].contains(&true));
        }
    }
    let mut asks = vec![json!({ "query": "GetLevel", "args": [who, null] })];
    asks.extend(ABILITIES.iter().map(|a| json!({ "query": "GetAbility", "args": [who, a, null] })));
    asks.extend([HANDS.0, HANDS.1, HANDS.2].iter().map(|slot| json!({ "query": "GetEquippedItem", "args": [who, slot, null] })));
    let answers = told(player, &asks)?;
    let number = |at: usize| answers.get(at).and_then(Option::as_ref).and_then(Value::as_i64);
    let level = number(0).unwrap_or(1);
    let of = |at: usize| modifier(number(1 + at).unwrap_or(10));
    let (strength, dexterity, trained) = (of(0), of(1), proficiency(level));
    let free = answers.get(9).and_then(text).is_none();
    let mut held = [None, None];
    for (at, shoots) in [(7, false), (8, true)] {
        let Some(item) = answers.get(at).and_then(text) else { continue };
        let known = told(player, &[json!({ "query": "GetStatString", "args": [item, null] }), json!({ "query": "IsProficientWith", "args": [who, item, null] })])?;
        let fits = known.get(1).and_then(Option::as_ref).and_then(Value::as_i64) == Some(1);
        held[usize::from(shoots)] = known.first().and_then(text).and_then(|entry| arm(data, &entry, (strength, dexterity), if fits { trained } else { 0 }, free));
    }
    let [hand, shot] = held;
    // (With nothing in hand: fists, or a beast's claws, which are about as good as a short blade.)
    let bare = Arm { bonus: strength.max(dexterity) + trained, dice: 3.5, more: strength.max(dexterity) as f64, kind: "Slashing".into(), magical: false };
    let arms = Arms { hand: hand.unwrap_or(bare), shot, spell: of(3).max(of(4)).max(of(5)) + trained, arm: (strength, trained), level };
    if player.combat.sums.arms.get(guid(who)).is_none_or(|(_, before)| *before != arms) {
        let tell = |arm: &Arm| format!("{:+} to hit for {:.1} {}", arm.bonus, arm.dice + arm.more, arm.kind);
        log_info!(LOG, "{who} strikes at {}, shoots at {}, casts at {:+}", tell(&arms.hand), arms.shot.as_ref().map_or("nothing".to_string(), tell), arms.spell);
    }
    player.combat.sums.arms.insert(guid(who).to_string(), (player.state.round, arms));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_die_of_twenty_tells_how_often_a_blow_lands() {
        assert!((hits(5, 16) - 0.5).abs() < 1e-9, "eleven or more");
        assert!((hits(5, 30) - 0.05).abs() < 1e-9 && (hits(15, 10) - 0.95).abs() < 1e-9, "a twenty always hits, a one never");
        assert!((fails(13, 4) - 0.4).abs() < 1e-9, "eight or less");
        assert_eq!((proficiency(1), proficiency(4), proficiency(5), proficiency(12)), (2, 2, 3, 4));
    }

    #[test]
    fn a_status_is_shrugged_off_by_its_name_or_by_one_of_its_groups() {
        let machine = "SLEEPING;SG_Frightened;SG_Charmed";
        assert!(immune(machine, "SLEEPING", "") && immune(machine, "PHANTASMAL_KILLER", "SG_Condition;SG_Frightened"));
        assert!(!immune(machine, "HOLD_MONSTER", "SG_Paralyzed") && !immune("", "HOLD_MONSTER", ""));
    }

    #[test]
    fn plain_steel_does_half_where_only_magic_cuts() {
        assert_eq!((share("ResistantToNonMagical", false), share("ResistantToNonMagical", true)), (0.5, 1.0));
        assert_eq!((share("Immune", true), share("Vulnerable", false), share("", false)), (0.0, 2.0, 1.0));
    }

    #[test]
    fn a_blow_does_no_more_than_its_enemy_has_left() {
        let blade = Arm { bonus: 5, dice: 7.0, more: 3.0, kind: "Slashing".into(), magical: true };
        let foe = Sheet { guard: 16, ..Sheet::default() };
        assert!((blade.does(&foe, 100, false) - (0.5 * 10.0 + 0.05 * 7.0)).abs() < 1e-9);
        assert!((blade.does(&foe, 4, false) - 0.5 * 4.0).abs() < 1e-9);
        assert!((blade.lands(&foe, true, true) - 0.25).abs() < 1e-9, "badly aimed");
        let down = Sheet { prone: true, ..foe.clone() };
        assert!((blade.lands(&down, false, false) - 0.75).abs() < 1e-9 && (blade.lands(&down, true, false) - 0.25).abs() < 1e-9, "one on the ground");
    }

    #[test]
    fn an_armour_class_is_made_of_what_is_worn() {
        let mut data = Stats::default();
        data.parse(
            "new entry \"Imp\"\ndata \"Armor\" \"10\"\nnew entry \"Plate\"\ndata \"Slot\" \"Breast\"\ndata \"ArmorClass\" \"15\"\ndata \"Armor Class Ability\" \"Dexterity\"\ndata \"Ability Modifier Cap\" \"2\"\nnew entry \"Shield\"\ndata \"Slot\" \"Melee Offhand Weapon\"\ndata \"ArmorClass\" \"2\"\n",
        );
        assert_eq!(guard(&data, "Imp", 3, &[]), 13);
        assert_eq!(guard(&data, "Imp", 4, &["Plate".into(), "Shield".into()]), 19);
    }
}
