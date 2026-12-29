//! Ability checks: every roll the game asks of the party, who of it is best at each, and what a player does to win one.
//!
//! The checks there are (bg3.wiki: "Ability check", "Skills", "Traps", "Perception", "Inspiration", "Persuasion"):
//! - **in a talk**: any of the eighteen skills ([`Skill`]: Athletics; Acrobatics, Sleight of Hand, Stealth; Arcana, History,
//!   Investigation, Nature, Religion; Animal Handling, Insight, Medicine, Perception, Survival; Deception, Intimidation, Performance,
//!   Persuasion), or a raw ability (Strength to pull a hand out, Wisdom to steel a mind), now and then a saving throw: rolled by
//!   whoever speaks, against the difficulty the roll's window shows; a natural 20 always wins and a 1 always loses;
//! - **on a thing**: a lock picked and a trap disarmed are Sleight of Hand with the right kit (a failure breaks the kit, and sets the
//!   trap off); rubble pushed, a lever freed, a boulder moved are Strength or Athletics of whoever uses it;
//! - **in the background**: each member rolls Perception (Investigation or Arcana for a few) for every hidden thing and trap it comes
//!   near, by itself, once: nothing is clicked, no bonus is added and no Inspiration is spent on such a roll;
//! - **contests**: Stealth against the onlookers' passive Perception, a shove's Athletics against the higher of the target's passive
//!   Athletics and Acrobatics;
//! - **no group checks**: every roll is one character's.
//!
//! What wins one, as a player plays it:
//! - **who rolls**: the member with the best sum for the check ([`best_roller`]: the game's own, its passive score less 10, which counts
//!   the ability, proficiency, expertise and items): the lockpicker at locks and traps ([`super::super::story::loot`]), the strongest
//!   at a lever tried in turn ([`try_order`]). The walkthrough's talks stay the host's ([`before_talk`]): its answers are the host's,
//!   the camera stays on the host (the user's rule of 2026-12-15), and the game shows a talk only to the one who began it;
//! - **before the roll** ([`prepare`]): Guidance (+1d4 to ability checks; a cantrip, held in mind), Enhance Ability's form for the
//!   check's ability (advantage: Bull's Strength, Cat's Grace, Bear's Endurance, Fox's Cunning, Owl's Wisdom, Eagle's Splendour; a
//!   2nd-level slot, held in mind until a long rest), Friends on the one talked to (advantage on the caster's own Charisma checks in
//!   the talk; a cantrip, held in mind), Resistance and Bless for saving throws alone (+1d4). A caster holds one of them in mind at a
//!   time: a second ends the first;
//! - **in the roll's window**: each bonus its "Add Bonus" deck offers that costs nothing (Guidance), and on a talk those a rest
//!   brings back (Bardic Inspiration, Dark One's Own Luck, Cosmic Omen, Bend Luck, luck points) ([`wanted`]);
//! - **after a failure**: a point of Inspiration rolls again with the same bonuses (four points at most, the party's; not for a roll
//!   in the background).
//!
//! What does not help: Rage gives advantage on Strength checks but ends at once out of a fight (`not Combat()` in the game's data)
//! and is barred from the roll's window; Bless adds nothing to an ability check.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::bridge::osi::same;
use crate::bridge::ui::Node;
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::combat::budget::{payable, slots};
use crate::play::story::walkthrough::{Goal, Objective};
use crate::play::{Player, Step};
use crate::{log_debug, log_info};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.checks");

/// The six abilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Ability {
    /// Strength
    Strength,
    /// Dexterity
    Dexterity,
    /// Constitution
    Constitution,
    /// Intelligence
    Intelligence,
    /// Wisdom
    Wisdom,
    /// Charisma
    Charisma,
}

impl Ability {
    /// All six, in the game's order.
    pub(crate) const ALL: [Ability; 6] = [Ability::Strength, Ability::Dexterity, Ability::Constitution, Ability::Intelligence, Ability::Wisdom, Ability::Charisma];

    /// The ability's name, as the game's data and the screen both spell it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Ability::Strength => "Strength",
            Ability::Dexterity => "Dexterity",
            Ability::Constitution => "Constitution",
            Ability::Intelligence => "Intelligence",
            Ability::Wisdom => "Wisdom",
            Ability::Charisma => "Charisma",
        }
    }

    /// The ability named `name` (case ignored).
    fn named(name: &str) -> Option<Ability> {
        Ability::ALL.into_iter().find(|a| a.name().eq_ignore_ascii_case(name.trim()))
    }
}

/// The eighteen skills.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Skill {
    /// Athletics
    Athletics,
    /// Acrobatics
    Acrobatics,
    /// Sleight of Hand
    SleightOfHand,
    /// Stealth
    Stealth,
    /// Arcana
    Arcana,
    /// History
    History,
    /// Investigation
    Investigation,
    /// Nature
    Nature,
    /// Religion
    Religion,
    /// Animal Handling
    AnimalHandling,
    /// Insight
    Insight,
    /// Medicine
    Medicine,
    /// Perception
    Perception,
    /// Survival
    Survival,
    /// Deception
    Deception,
    /// Intimidation
    Intimidation,
    /// Performance
    Performance,
    /// Persuasion
    Persuasion,
}

/// Each skill, in the order of [`Skill`]: as the game's data name it, as the screen shows it, and the ability it goes by.
const SKILLS: [(Skill, &str, &str, Ability); 18] = [
    (Skill::Athletics, "Athletics", "Athletics", Ability::Strength),
    (Skill::Acrobatics, "Acrobatics", "Acrobatics", Ability::Dexterity),
    (Skill::SleightOfHand, "SleightOfHand", "Sleight of Hand", Ability::Dexterity),
    (Skill::Stealth, "Stealth", "Stealth", Ability::Dexterity),
    (Skill::Arcana, "Arcana", "Arcana", Ability::Intelligence),
    (Skill::History, "History", "History", Ability::Intelligence),
    (Skill::Investigation, "Investigation", "Investigation", Ability::Intelligence),
    (Skill::Nature, "Nature", "Nature", Ability::Intelligence),
    (Skill::Religion, "Religion", "Religion", Ability::Intelligence),
    (Skill::AnimalHandling, "AnimalHandling", "Animal Handling", Ability::Wisdom),
    (Skill::Insight, "Insight", "Insight", Ability::Wisdom),
    (Skill::Medicine, "Medicine", "Medicine", Ability::Wisdom),
    (Skill::Perception, "Perception", "Perception", Ability::Wisdom),
    (Skill::Survival, "Survival", "Survival", Ability::Wisdom),
    (Skill::Deception, "Deception", "Deception", Ability::Charisma),
    (Skill::Intimidation, "Intimidation", "Intimidation", Ability::Charisma),
    (Skill::Performance, "Performance", "Performance", Ability::Charisma),
    (Skill::Persuasion, "Persuasion", "Persuasion", Ability::Charisma),
];

impl Skill {
    /// The skill's name in the game's data and calls (`SleightOfHand`).
    pub(crate) fn game(self) -> &'static str {
        SKILLS[self as usize].1
    }

    /// The skill's name as the screen shows it (`Sleight of Hand`).
    pub(crate) fn shown(self) -> &'static str {
        SKILLS[self as usize].2
    }

    /// The ability the skill goes by.
    pub(crate) fn ability(self) -> Ability {
        SKILLS[self as usize].3
    }

    /// The skill shown as `name` (case ignored).
    fn named(name: &str) -> Option<Skill> {
        SKILLS.iter().find(|s| s.2.eq_ignore_ascii_case(name.trim())).map(|s| s.0)
    }
}

/// A roll the game asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Check {
    /// a skill check
    Skill(Skill),
    /// a raw ability check
    Ability(Ability),
    /// a saving throw
    Save(Ability),
}

impl Check {
    /// The ability the check goes by.
    pub(crate) fn ability(self) -> Ability {
        match self {
            Check::Skill(s) => s.ability(),
            Check::Ability(a) | Check::Save(a) => a,
        }
    }

    /// The check, as the log tells it.
    pub(crate) fn told(self) -> String {
        match self {
            Check::Skill(s) => s.shown().to_string(),
            Check::Ability(a) => format!("{} check", a.name()),
            Check::Save(a) => format!("{} saving throw", a.name()),
        }
    }

    /// The check a roll's window is for, read from its `texts` (the line said, then the skill or the ability, then "Charisma Check",
    /// the sums...). None while it shows none (for a moment it shows the sum alone).
    pub(crate) fn read(texts: &[&str]) -> Option<Check> {
        if let Some(skill) = texts.iter().find_map(|t| Skill::named(t)) {
            return Some(Check::Skill(skill));
        }
        if let Some(save) = texts.iter().find_map(|t| t.trim().strip_suffix("Saving Throw").and_then(Ability::named)) {
            return Some(Check::Save(save));
        }
        texts.iter().find_map(|t| Ability::named(t)).map(Check::Ability)
    }

    /// The check an answer's tag names (`[PERSUASION] ...`, `[WISDOM] ...`, `[animal handling]`): None for an answer with none, or one
    /// whose tag names a class, a spell or a deed (`[WIZARD]`, `[DETECT THOUGHTS]`, `[ATTACK]`).
    pub(crate) fn tagged(text: &str) -> Option<Check> {
        let open = text.find('[')?;
        let close = open + text[open..].find(']')?;
        let tag = &text[open + 1..close];
        Skill::named(tag).map(Check::Skill).or_else(|| Ability::named(tag).map(Check::Ability))
    }
}

/// The difficulty a roll's window shows before the die is rolled: the first plain number on it (a sum is signed or a range, and
/// the die's face comes after it). None once the die has rolled (the result comes first then), or where it shows none.
pub(crate) fn difficulty(texts: &[&str]) -> Option<i64> {
    if texts.contains(&"Continue") {
        return None;
    }
    texts.iter().map(|t| t.trim()).filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit())).find_map(|t| t.parse::<i64>().ok().filter(|dc| *dc > 0))
}

/// What `who` adds to the d20 for `check`: for a skill the game's own sum (its passive score less 10: the ability, proficiency,
/// expertise, items), for a raw check or a save the ability's modifier (a save's proficiency is not told). None where the game does
/// not answer.
pub(crate) fn modifier(player: &Player, who: &str, check: Check) -> Result<Option<i64>, BridgeError> {
    let (query, what) = match check {
        Check::Skill(s) => ("CalculatePassiveSkill", s.game()),
        Check::Ability(a) | Check::Save(a) => ("GetAbility", a.name()),
    };
    let answer = player.bridge.query(query, &[json!(who), json!(what), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64));
    Ok(answer.map(|n| if matches!(check, Check::Skill(_)) { n - 10 } else { (n - 10).div_euclid(2) }))
}

/// Whose roll it is of `hands` (each with what they add to the die): the best one's, where it beats `who`'s own by `margin` at the
/// least; else `who`'s (a tie keeps the one already there: walking another up costs time).
pub(crate) fn best(hands: &[(String, i64)], who: &str, margin: i64) -> String {
    let own = hands.iter().find(|(m, _)| same(m, who)).map(|(_, v)| *v);
    let top = hands.iter().fold(None::<&(String, i64)>, |top, hand| if top.is_none_or(|t| hand.1 > t.1) { Some(hand) } else { top });
    match (top, own) {
        (Some((m, v)), Some(own)) if *v >= own + margin => m.clone(),
        (Some((m, _)), None) => m.clone(),
        _ => who.to_string(),
    }
}

/// Who of `members` rolls `check`, and what they add to the die: the best at it, where better than `who` by `margin` at the least,
/// else `who`. (The API for whoever picks a roller: a lock, a trap, the Zaith'isk's chair.)
pub(crate) fn best_roller(player: &Player, members: &[String], check: Check, who: &str, margin: i64) -> Result<(String, i64), BridgeError> {
    let hands = ranked(player, members, check)?;
    let by = best(&hands, who, margin);
    let adds = hands.iter().find(|(m, _)| same(m, &by)).map_or(0, |(_, v)| *v);
    Ok((by, adds))
}

/// `members` with what each adds to `check`, the best first (those level keep their order; one the game does not answer for adds 0).
pub(crate) fn ranked(player: &Player, members: &[String], check: Check) -> Result<Vec<(String, i64)>, BridgeError> {
    let mut hands = Vec::new();
    for m in members {
        hands.push((m.clone(), modifier(player, m, check)?.unwrap_or(0)));
    }
    hands.sort_by_key(|(_, v)| std::cmp::Reverse(*v));
    Ok(hands)
}

/// What a buff before a check gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gives {
    /// a die more on the roll
    Die,
    /// advantage: two dice, the better counted
    Advantage,
}

/// A spell a player casts before a check (each held in mind: a caster holds one at a time).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Buff {
    /// the spell
    pub(crate) spell: &'static str,
    /// the status it leaves
    pub(crate) status: &'static str,
    /// what it gives
    pub(crate) gives: Gives,
    /// whether it goes on the one talked to, cast by the roller itself (Friends: the advantage is the caster's), rather than on the roller
    pub(crate) on_other: bool,
    /// whether it takes a spell slot (a cantrip does not)
    pub(crate) slot: bool,
}

/// Guidance: +1d4 to every ability check.
pub(crate) const GUIDANCE: Buff = Buff { spell: "Target_Guidance", status: "GUIDANCE", gives: Gives::Die, on_other: false, slot: false };
/// Friends: advantage on the caster's Charisma checks in a talk with the one it is cast on (`Advantage(SourceDialogue,Charisma)`).
pub(crate) const FRIENDS: Buff = Buff { spell: "Target_Friends", status: "FRIENDS", gives: Gives::Advantage, on_other: true, slot: false };
/// Resistance: +1d4 to saving throws.
pub(crate) const RESISTANCE: Buff = Buff { spell: "Target_Resistance", status: "RESISTANCE", gives: Gives::Die, on_other: false, slot: false };
/// Bless: +1d4 to attack rolls and saving throws.
pub(crate) const BLESS: Buff = Buff { spell: "Target_Bless", status: "BLESS", gives: Gives::Die, on_other: false, slot: true };
/// Enhance Ability's forms, by the ability each gives advantage on (`Advantage(Ability, ...)` in their statuses).
pub(crate) const ENHANCE: [(Ability, Buff); 6] = [
    (Ability::Strength, Buff { spell: "Target_EnhanceAbility_BullsStrength", status: "BULLS_STRENGTH", gives: Gives::Advantage, on_other: false, slot: true }),
    (Ability::Dexterity, Buff { spell: "Target_EnhanceAbility_CatsGrace", status: "CATS_GRACE", gives: Gives::Advantage, on_other: false, slot: true }),
    (Ability::Constitution, Buff { spell: "Target_EnhanceAbility_BearsEndurance", status: "BEARS_ENDURANCE", gives: Gives::Advantage, on_other: false, slot: true }),
    (Ability::Intelligence, Buff { spell: "Target_EnhanceAbility_FoxsCunning", status: "FOXS_CUNNING", gives: Gives::Advantage, on_other: false, slot: true }),
    (Ability::Wisdom, Buff { spell: "Target_EnhanceAbility_OwlsWisdom", status: "OWLS_WISDOM", gives: Gives::Advantage, on_other: false, slot: true }),
    (Ability::Charisma, Buff { spell: "Target_EnhanceAbility_EaglesSplendor", status: "EAGLES_SPLENDOR", gives: Gives::Advantage, on_other: false, slot: true }),
];

/// The buffs for `check`, the best first: for an ability check its Enhance Ability form, Friends where it is a Charisma check in a
/// `talk`, then Guidance; for a saving throw Resistance, then Bless.
pub(crate) fn buffs_for(check: Check, talk: bool) -> Vec<Buff> {
    if let Check::Save(_) = check {
        return vec![RESISTANCE, BLESS];
    }
    let ability = check.ability();
    let mut out: Vec<Buff> = ENHANCE.iter().filter(|(of, _)| *of == ability).map(|(_, buff)| *buff).collect();
    if talk && ability == Ability::Charisma {
        out.push(FRIENDS);
    }
    out.push(GUIDANCE);
    out
}

/// What a bonus of the roll's deck costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spend {
    /// nothing (a cantrip)
    Free,
    /// a use a rest brings back
    Rest,
}

/// The bonuses the roll's deck offers, as it names them, what each costs, and whether its giver holds it in mind (bg3.wiki
/// "Persuasion": Guidance, Bardic Inspiration and Improved Bardic Inspiration, Dark One's Own Luck, Cosmic Omen, Bend Luck, Bolstering
/// Magic; "Friends"; "Resistance"; the Lucky feat's luck points; Bless on a saving throw; Charm Person, an advantage on a check of Charisma as those held in mind are: both were left on
/// eighteen rolls as names not known, 2026-12-29).
const BONUSES: [(&str, Spend, bool); 12] = [
    ("Guidance", Spend::Free, true),
    ("Friends", Spend::Free, true),
    ("Resistance", Spend::Free, true),
    ("Bless", Spend::Rest, true),
    ("Charm Person", Spend::Rest, true),
    ("Bardic Inspiration", Spend::Rest, false),
    ("Improved Bardic Inspiration", Spend::Rest, false),
    ("Dark One's Own Luck", Spend::Rest, false),
    ("Cosmic Omen", Spend::Rest, false),
    ("Bend Luck", Spend::Rest, false),
    ("Bolstering Magic", Spend::Rest, false),
    ("Luck", Spend::Rest, false),
];

/// Whether the deck's bonus `name` is to be added: every bonus the roll offers, on every roll (the user, 2026-12-21: "for dice rolls always add
/// bonus"), but one held in mind where an advantage cast before the check is `kept` by a caster's mind (a second spell held ends the first).
/// None for a bonus not known (told in the log, to be taught).
pub(crate) fn wanted(name: &str, kept: bool) -> Option<bool> {
    let name = name.trim().to_lowercase();
    let (_, _, minded) = BONUSES.iter().find(|(n, ..)| name.starts_with(&n.to_lowercase()))?;
    Some(!(kept && *minded))
}

/// What a bonus of the roll's deck names when it is an item used up on the roll (the deck offers "Scroll of Charm Person" on a Charisma check: advantage; the
/// party's merchants sell them).
const CONSUMED: [&str; 4] = ["scroll of ", "potion of ", "elixir of ", "oil of "];

/// Whether the deck's bonus `name` is an item that is used up.
pub(crate) fn consumed(name: &str) -> bool {
    let name = name.trim().to_lowercase();
    CONSUMED.iter().any(|c| name.starts_with(c))
}

/// How often a roll must be met by the dice and the bonuses it holds before it is called safe (and no item is spent on it).
const SAFE: f64 = 0.75;

/// Whether the roll the window shows (its texts) is no safe one: its difficulty, against a d20 and the middle of the bonus's range ("2~5"), is
/// met less often than three in four. A window that tells no difficulty is hard (the roll may be one that matters). The user, 2026-12-21: "use
/// scrolls skills potions etc anything helps", after Shadowheart's parents were lost to a Religion check of 20 with 2 to 5 to add.
pub(crate) fn hard(texts: &[&str]) -> bool {
    let Some(dc) = difficulty(texts) else { return true };
    let adds = texts
        .iter()
        .find_map(|t| {
            let (lo, hi) = t.trim().split_once('~')?;
            Some((lo.trim().parse::<f64>().ok()? + hi.trim().parse::<f64>().ok()?) / 2.0)
        })
        .unwrap_or(0.0);
    let chance = ((21.0 - (dc as f64 - adds)) / 20.0).clamp(0.05, 0.95);
    chance < SAFE
}

/// The skill the screen names `shown` (any case), as an answer's tag does.
pub(crate) fn skill_named(shown: &str) -> Option<Skill> {
    SKILLS.iter().find(|(_, _, name, _)| name.eq_ignore_ascii_case(shown.trim())).map(|(skill, ..)| *skill)
}

/// How many more the die must be given by another answer's skill than by the one chosen for it to be taken instead.
const EASIER: i64 = 2;

/// The answer, among those that hang on a civil skill check ([`super::answers::civil_check`]), that `who` is best at, where it adds [`EASIER`] more to
/// the die than the answer `pick` does; None where `pick` is not one of them or is as good. (A talk sets one difficulty to its answers of a kind.
/// Answers already `taken` or with a word the objective wants `avoid`ed are not given. The user, 2026-12-21: Wyll's Religion adds 1 and his Persuasion
/// five times that, and the parents died on the Religion.)
pub(crate) fn easiest(player: &Player, who: &str, texts: &[String], pick: usize, taken: &[usize], avoid: &[&str]) -> Result<Option<usize>, BridgeError> {
    let skill_of = |i: usize| texts.get(i).and_then(|t| super::answers::civil_check(t)).and_then(|tag| skill_named(&tag));
    let Some(own) = skill_of(pick) else { return Ok(None) };
    let own_adds = modifier(player, who, Check::Skill(own))?.unwrap_or(0);
    let mut best = (pick, own_adds);
    for (i, text) in texts.iter().enumerate() {
        let lower = text.to_lowercase();
        if i == pick || taken.contains(&i) || avoid.iter().any(|a| lower.contains(&a.to_lowercase())) {
            continue;
        }
        let Some(skill) = skill_of(i) else { continue };
        let adds = modifier(player, who, Check::Skill(skill))?.unwrap_or(0);
        if adds > best.1 {
            best = (i, adds);
        }
    }
    Ok((best.0 != pick && best.1 >= own_adds + EASIER).then_some(best.0))
}

/// The bonuses the roll's window `w` offers in its open deck (each member's list): each one's name, and where it is clicked (None
/// where the screen tells no place). One the game greys out is not offered.
pub(crate) fn offered(w: &Node) -> Vec<(String, Option<[f64; 2]>)> {
    let mut out = Vec::new();
    for list in w.all_named("boostmodlist") {
        let items: Vec<&Node> = list.walk().into_iter().filter(|n| n.kind.contains("ListBoxItem")).collect();
        if items.is_empty() {
            // (Its items not told apart: each name where it is written, the list itself where that is not told.)
            // (What a bonus adds stands beside its name: "+1d4", "Advantage".)
            for n in list.walk().into_iter().filter(|n| n.text.as_deref().is_some_and(|t| !t.trim().is_empty() && !t.starts_with('+') && t.trim() != "Advantage")) {
                out.push((n.text.clone().unwrap_or_default(), n.centre().or_else(|| list.centre())));
            }
            continue;
        }
        for item in items.into_iter().filter(|i| i.enabled != Some(false)) {
            let name = item.walk().into_iter().find(|n| matches!(n.name.as_str(), "SpellNameText" | "label") && n.text.is_some()).and_then(|n| n.text.clone());
            if let Some(name) = name.or_else(|| item.first_text().map(str::to_string)) {
                out.push((name, item.centre()));
            }
        }
    }
    out
}

/// One buff cast before a check.
#[derive(Debug, Clone, PartialEq)]
struct Cast {
    /// what it was cast for
    occasion: String,
    /// who cast it
    caster: String,
    /// the buff
    buff: Buff,
    /// on whom
    on: String,
    /// when
    at: Instant,
}

/// The bonus deck of the roll on show.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Deck {
    /// the check it is of (the window's first words)
    check: String,
    /// whether it was opened
    pub(crate) opened: bool,
    /// the bonuses clicked in it (each once: a second click takes it off again)
    pub(crate) clicked: Vec<String>,
    /// how many steps went into it
    pub(crate) steps: u8,
    /// whether the roll was no safe one when its deck was first looked at (None: not yet): an item is used up on it only then
    pub(crate) hard: Option<bool>,
    /// its difficulty, as the window told it before the die was thrown
    pub(crate) dc: Option<i64>,
    /// the total the window showed as the last bonus was clicked, and when that was
    pub(crate) before: Option<(String, Instant)>,
}

/// How long a bonus clicked in the deck is given to show on the roll's total before the die is thrown without it.
const LANDS: Duration = Duration::from_millis(2500);

/// How long the deck is held open for a click on one of its bonuses to land.
const DECK_OPEN: Duration = Duration::from_millis(1200);

/// The bonus the roll's window adds up to ("+12", "13~16").
pub(crate) fn total<'a>(texts: &[&'a str]) -> Option<&'a str> {
    texts.iter().skip_while(|t| **t != "Total Bonus").nth(1).copied()
}

impl Deck {
    /// Whether the open deck is to stay open yet for the bonus clicked last, which `chosen` does not name so far: the click takes its half a second to come. (The deck was closed a third of a
    /// second after it, from under the click: of nineteen rolls "with Guidance" none had it, and each stood two seconds before the dice for it to show, 2026-12-28.)
    pub(crate) fn unlanded(&self, chosen: &[&str]) -> bool {
        self.clicked.last().is_some_and(|last| !chosen.contains(&last.as_str())) && self.before.as_ref().is_some_and(|(_, at)| at.elapsed() < DECK_OPEN)
    }

    /// Whether the die is to wait yet for the bonus clicked last: the window's total (`now`) is still what it was before the click. (Thrown half a second after
    /// the click, a roll of 30 went without its Guidance, 2026-12-26.)
    pub(crate) fn landing(&self, now: Option<&str>) -> bool {
        self.before.as_ref().is_some_and(|(total, at)| now == Some(total.as_str()) && at.elapsed() < LANDS)
    }
}

/// The difficulty from which on a check is a hard one, which the points of inspiration are kept for.
const HARD: i64 = 20;
/// How many points of inspiration are kept for the hard checks.
const HELD_BACK: u32 = 2;

/// Whether a point of inspiration is worth rolling a check of a conversation again with so many `held`: a hard one (or one that counts: `matters`) always, another only out of more
/// than are kept for those. (Three went on easy rolls, and none was left for the roll of 30 that turned on Lae'zel, 2026-12-26.)
pub(crate) fn worth_again(held: u32, dc: Option<i64>, matters: bool) -> bool {
    held > HELD_BACK || held > 0 && (matters || dc.is_none_or(|dc| dc >= HARD))
}

/// What the checks remember.
#[derive(Debug, Clone, Default)]
pub(crate) struct Checks {
    /// the bonus deck of the roll on show
    deck: Deck,
    /// the checks each objective's rolls showed, with the difficulty last seen of each (kept through a load: a talk lost and taken
    /// back is begun again ready for them)
    learned: BTreeMap<&'static str, Vec<(Check, Option<i64>)>>,
    /// the buffs cast before checks
    cast: Vec<Cast>,
    /// the order the party tries an objective's thing in, fixed as its first try began
    order: Option<(&'static str, Vec<String>)>,
    /// what the dice have decided
    pub(crate) fate: super::fate::Fate,
}

impl Checks {
    /// A save was loaded: no buff cast before it is on anybody, nor counted as cast. (Taken for just cast, Eagle's Splendour and Guidance were left out of every other try at winning Lae'zel over
    /// for the Emperor, 2026-12-26.) The party's newest lost roll was the one at `lost`.
    pub(crate) fn loaded(&mut self, lost: Option<Instant>) {
        self.cast.clear();
        self.fate.loaded(lost);
    }

    /// Whether a buff was cast a moment ago for a check to come: the check is about to be tried.
    pub(crate) fn readying(&self) -> bool {
        self.cast.iter().any(|c| c.at.elapsed() < TOLD)
    }

    /// The deck of the roll for `check`, begun anew for another check.
    pub(crate) fn deck(&mut self, check: &str) -> &mut Deck {
        if self.deck.check != check {
            self.deck = Deck { check: check.to_string(), ..Deck::default() };
        }
        &mut self.deck
    }

    /// The checks `o` is known to hold: those its rolls showed before, and those its wished answers name (`[PERSUASION]`).
    pub(crate) fn expected(&self, o: &Objective) -> Vec<(Check, Option<i64>)> {
        expected(self.learned.get(o.name).map(Vec::as_slice), o.prefer)
    }

    /// Takes down that the objective `name` showed `check` against `dc`: the newest difficulty seen is kept. Whether it is new.
    fn learn(&mut self, name: &'static str, check: Check, dc: Option<i64>) -> bool {
        let seen = self.learned.entry(name).or_default();
        match seen.iter_mut().find(|(c, _)| *c == check) {
            Some(known) => {
                known.1 = dc.or(known.1);
                false
            }
            None => {
                seen.push((check, dc));
                true
            }
        }
    }
}

/// The checks an objective is known to hold: those its rolls showed before (`seen`), then those its wished answers name
/// (`prefer`: `[PERSUASION]`), each once.
fn expected(seen: Option<&[(Check, Option<i64>)]>, prefer: &[&str]) -> Vec<(Check, Option<i64>)> {
    let mut out = seen.map(<[_]>::to_vec).unwrap_or_default();
    for check in prefer.iter().filter_map(|p| Check::tagged(p)) {
        if !out.iter().any(|(c, _)| *c == check) {
            out.push((check, None));
        }
    }
    out
}

/// Notes the check a roll's window shows (its `texts`) for the objective pursued, where the roll is the objective's own (a talk, a
/// thing used or tried; not a lock or a trap of the bot's): the next time the objective is gone for, its checks are known.
pub(crate) fn note(player: &mut Player, texts: &[&str]) {
    let Some(check) = Check::read(texts) else { return };
    let Some(o) = player.story.current() else { return };
    if !matches!(o.goal, Goal::Talk(_) | Goal::Use(_) | Goal::UseOnce(_) | Goal::TryEach(_)) || crate::play::story::loot::rolls_under_way(player) {
        return;
    }
    let dc = difficulty(texts);
    if player.story.boost.learn(o.name, check, dc) {
        log_info!(LOG, "{}: it holds a {} check{}", o.name, check.told(), dc.map(|dc| format!(" (DC {dc})")).unwrap_or_default());
    }
}

/// A check ahead, as whoever asks for the buffs before it tells it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ahead<'a> {
    /// what it is for (an objective's name): what is cast for it is counted apart from what is cast for another
    pub(crate) occasion: &'a str,
    /// who rolls
    pub(crate) roller: &'a str,
    /// the checks, each with the difficulty it showed (None: not seen)
    pub(crate) checks: &'a [(Check, Option<i64>)],
    /// the one talked to (Friends goes on them); None for a check on a thing
    pub(crate) other: Option<&'a str>,
    /// whether it matters enough for a spell slot (a talk that is lost for good, or taken back by a save)
    pub(crate) matters: bool,
}

/// How far from whom a buff goes on a caster may stand to be asked for it, in metres (a touch: the engine walks the caster up).
const REACH: f64 = 12.0;
/// How long a buff cast is given to show before the check goes on without it: in the game's time, and the least and the most of
/// the bot's (a talk begun under a cast cuts it short).
const SHOWS: (f64, f64, f64) = (3.0, 0.4, 1.0);
/// How soon a buff gone again is cast again for the same occasion (something took it off: a fight, another spell held in mind).
const AGAIN: Duration = Duration::from_secs(90);
/// How many times one buff is cast for one occasion at the most.
const CASTS: usize = 2;
/// How many spell slots of a buff's own level its caster keeps for the fights.
const KEEP: f64 = 1.0;
/// The share of all its spell slots a caster has left after a buff, at the least (a fight drains the casters under half: no rest is
/// taken for a buff).
const SPARE: f64 = 0.6;
/// How long a buff just cast is taken for held in mind though it shows on nobody yet.
const TOLD: Duration = Duration::from_secs(5);
/// How long a buff cast is looked at to tell whether its caster still holds it in mind.
const MINDED: Duration = Duration::from_secs(3600);

/// Whether a caster with `left` of its `full` spell slots may spend one on a buff.
pub(crate) fn spare(left: f64, full: f64) -> bool {
    full > 0.0 && left - 1.0 >= SPARE * full
}

/// Readies the party for the checks `ahead`, as a player does before a roll that matters: the next of their buffs ([`buffs_for`])
/// not on yet is cast by a member who knows it, stands within reach, holds no other buff in mind for a check, and has what it costs
/// (a slot only where the check `matters`, which is every talk's (the user, 2026-12-21: "for dice rolls always add bonus"), a slot of its own level is left beyond the one kept,
/// and the caster keeps most of its slots). The step, or None when nothing is (left) to cast; a buff cast a moment ago is waited for.
pub(crate) fn prepare(player: &mut Player, ahead: &Ahead) -> Result<Option<Step>, BridgeError> {
    if player.state.in_combat() || player.state.in_dialog() || ahead.checks.is_empty() {
        return Ok(None);
    }
    let shows = crate::play::story::at_speed(player, SHOWS);
    if let Some(last) = player.story.boost.cast.iter().rev().find(|c| c.occasion == ahead.occasion).cloned() {
        if last.at.elapsed() < shows && !player.bridge.has_status(&last.on, last.buff.status)? {
            return Ok(Some(Step::Waited(format!("{}: {} is being cast", ahead.occasion, last.buff.spell))));
        }
    }
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    let members = crate::play::story::party(player)?;
    let companions = player.story.companions();
    let mut weighed: Vec<Buff> = Vec::new();
    for &(check, _) in ahead.checks {
        // (What the check has of a kind already, a die or advantage, is not given twice: advantage does not stack, and Resistance and
        // Bless would be one caster's two spells held in mind, the second ending the first.)
        let mut given: Vec<Gives> = Vec::new();
        for buff in buffs_for(check, ahead.other.is_some()) {
            let on = match (buff.on_other, ahead.other) {
                (false, _) => ahead.roller,
                // (Never on a companion: Friends ended costs their approval.)
                (true, Some(other)) if !companions.iter().any(|c| same(c, other)) => other,
                (true, _) => continue,
            };
            if given.contains(&buff.gives) {
                continue;
            }
            if player.bridge.has_status(on, buff.status)? {
                given.push(buff.gives);
                continue;
            }
            if weighed.contains(&buff) || buff.slot && !ahead.matters {
                continue;
            }
            weighed.push(buff);
            let casts: Vec<&Cast> = player.story.boost.cast.iter().filter(|c| c.occasion == ahead.occasion && c.buff == buff).collect();
            if casts.len() >= CASTS || casts.last().is_some_and(|c| c.at.elapsed() < AGAIN) {
                continue;
            }
            if let Some(step) = cast(player, ahead, buff, on, &members)? {
                return Ok(Some(step));
            }
        }
    }
    Ok(None)
}

/// Whether `caster` holds in mind a buff it cast before a check, other than `buff`, that is still on.
fn minding(player: &Player, caster: &str, buff: Buff) -> Result<bool, BridgeError> {
    for c in player.story.boost.cast.iter().filter(|c| same(&c.caster, caster) && c.buff != buff && c.at.elapsed() < MINDED) {
        // (One cast a moment ago shows on nobody yet: Guidance cast a second after Eagle's Splendour ended it, 2026-12-26.)
        if c.at.elapsed() < TOLD || player.bridge.has_status(&c.on, c.buff.status)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Casts `buff` on `on` by whoever of `members` can (the roller itself first: it holds its own; only the roller for what goes on the
/// other, the advantage being the caster's). The step, or None where nobody can.
fn cast(player: &mut Player, ahead: &Ahead, buff: Buff, on: &str, members: &[String]) -> Result<Option<Step>, BridgeError> {
    let roller = members.iter().filter(|m| same(m, ahead.roller));
    let others = members.iter().filter(|m| !same(m, ahead.roller) && !buff.on_other);
    for caster in roller.chain(others) {
        if !player.bridge.has_spell(caster, buff.spell)? || player.bridge.hitpoints(caster)?.is_none_or(|hp| hp <= 0) || minding(player, caster, buff)? {
            continue;
        }
        if !same(caster, on) && player.bridge.distance(caster, on)?.is_none_or(|d| d > REACH) {
            continue;
        }
        let cost = player.combat.costs.of(buff.spell);
        let Some(paid) = payable(player, caster, buff.spell, &cost, if buff.slot { KEEP } else { 0.0 })? else { continue };
        if buff.slot {
            let (left, full) = slots(player, caster)?;
            // (From a slot of its own level only: a higher one is the fights'.)
            if paid.slot != cost.slot || !spare(left, full) {
                log_debug!(LOG, "{}: {caster} keeps its slots ({left:.0} of {full:.0}) rather than cast {}", ahead.occasion, buff.spell);
                continue;
            }
        }
        log_info!(LOG, "{}: {caster} casts {} on {on} before the check", ahead.occasion, buff.spell);
        player.combat.ledger.charge(caster, &paid, buff.spell);
        player.bridge.use_spell(caster, buff.spell, on)?;
        player.story.boost.cast.push(Cast { occasion: ahead.occasion.to_string(), caster: caster.clone(), buff, on: on.to_string(), at: Instant::now() });
        return Ok(Some(Step::Acted(format!("cast {} before a check", buff.spell))));
    }
    Ok(None)
}

/// How far from whom it guides a cleric may stand, in metres.
const GUIDES_FROM: f64 = 12.0;
/// The spell whose forms are [`ENHANCE`]'s.
const ENHANCES: &str = "Target_EnhanceAbility";

/// Who of `members` can give `who` a cleric's guidance now (a cantrip: a die more on `who`'s next roll of an ability), if `who` has none on. Nobody who may be holding an advantage of
/// `who`'s in mind, which the guidance would end. (Eagle's Splendour was cast on Lae'zel for the talk with Shadowheart about the tadpoles, and ended two seconds later by the same
/// caster's Guidance: worth half of what it took away, 2026-12-27.)
pub(crate) fn guidance(player: &Player, who: &str, members: &[String]) -> Result<Option<String>, BridgeError> {
    if player.bridge.has_status(who, GUIDANCE.status)? {
        return Ok(None);
    }
    let raised = enhanced(player, who, None)?;
    for member in members {
        let near = player.bridge.has_spell(member, GUIDANCE.spell)? && player.bridge.distance(member, who)?.is_some_and(|d| d <= GUIDES_FROM);
        if near && !(raised && player.bridge.has_spell(member, ENHANCES)?) {
            return Ok(Some(member.clone()));
        }
    }
    Ok(None)
}

/// Whether one of Enhance Ability's forms rests on `who`: the one for `ability`, or any where None is asked for.
fn enhanced(player: &Player, who: &str, ability: Option<Ability>) -> Result<bool, BridgeError> {
    for (_, buff) in ENHANCE.iter().filter(|(of, _)| ability.is_none_or(|asked| asked == *of)) {
        if player.bridge.has_status(who, buff.status)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether an advantage on `check` (the one a roll's window shows) cast before it by one of the party still rests on whom it was
/// cast on: the roll's deck then adds nothing that is held in mind (a second spell held ends the first, and the advantage with it).
pub(crate) fn advantage_kept(player: &Player, check: Option<Check>) -> Result<bool, BridgeError> {
    let Some(check) = check else { return Ok(false) };
    // (As the game has it: a save loaded has the buffs on that were cast before it was made, which the bot has written down no more.)
    if let Some(host) = player.story.host().filter(|_| !matches!(check, Check::Save(_))) {
        if enhanced(player, host, Some(check.ability()))? {
            return Ok(true);
        }
    }
    let gives = buffs_for(check, true);
    for c in player.story.boost.cast.iter().filter(|c| c.buff.gives == Gives::Advantage && gives.contains(&c.buff) && c.at.elapsed() < MINDED) {
        if player.bridge.has_status(&c.on, c.buff.status)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Before `who` (the host) asks `npc` to talk for `o`: the buffs for the checks the talk is known to hold ([`Checks::expected`]), cast
/// on the host. The step, or None when nothing is (left) to cast. The talk stays the host's: the walkthrough's answers are its own,
/// the camera stays on it, and a talk is shown only to the one who began it.
pub(crate) fn before_talk(player: &mut Player, who: &str, npc: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    let checks = player.story.boost.expected(o);
    let ahead = Ahead { occasion: o.name, roller: who, checks: &checks, other: Some(npc), matters: true };
    prepare(player, &ahead)
}

/// The checks of things tried one after the other that are known beforehand, of which each has one throw and no more.
const KNOWN: [(&str, Check); 1] = [("look in the barn's hay for the dowry chest", Check::Skill(Skill::Perception))];

/// The order in which the party tries the thing of the objective `name`, try `tried` under way: fixed as the first try begins, the
/// best at the check its rolls showed before first (the party as it stands, the host first, where none was seen yet), and kept while
/// the tries go on.
pub(crate) fn try_order(player: &mut Player, name: &'static str, tried: usize) -> Result<Vec<String>, BridgeError> {
    let members = crate::play::story::party(player)?;
    let sorted = |list: &[String]| {
        let mut list = list.to_vec();
        list.sort();
        list
    };
    if let Some((of, order)) = &player.story.boost.order {
        if tried > 0 && *of == name && sorted(order) == sorted(&members) {
            return Ok(order.clone());
        }
    }
    let check = player.story.boost.learned.get(name).and_then(|seen| seen.iter().find(|(c, _)| !matches!(c, Check::Save(_)))).map(|(c, _)| *c);
    let check = check.or_else(|| KNOWN.iter().find(|(of, _)| *of == name).map(|(_, check)| *check));
    let order: Vec<String> = match check {
        Some(check) => {
            let hands = ranked(player, &members, check)?;
            if hands.first().is_some_and(|(m, _)| members.first().is_some_and(|first| !same(first, m))) {
                log_info!(LOG, "{name}: tried best {} first: {hands:?}", check.told());
            }
            hands.into_iter().map(|(m, _)| m).collect()
        }
        None => members,
    };
    player.story.boost.order = Some((name, order.clone()));
    Ok(order)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_die_waits_for_the_bonus_to_land_and_the_points_for_the_hard_rolls() {
        let window = ["Karlach: Fool.", "Persuasion", "Charisma Check", "Total Bonus", "+12", "+6", "Persuasion Proficiency", "30"];
        assert_eq!(total(&window), Some("+12"));
        assert_eq!(total(&["Persuasion"]), None);
        let deck = Deck { before: Some(("+12".into(), Instant::now())), ..Deck::default() };
        let clicked = Deck { clicked: vec!["Guidance".into()], ..deck.clone() };
        assert!(clicked.unlanded(&[]) && !clicked.unlanded(&["Guidance"]) && !deck.unlanded(&[]), "the deck stays open for the click under way alone");
        assert!(deck.landing(Some("+12")) && !deck.landing(Some("13~16")) && !Deck::default().landing(Some("+12")));
        assert!(worth_again(1, Some(30), false) && worth_again(1, None, false) && worth_again(1, Some(10), true) && worth_again(3, Some(10), false));
        assert!(!worth_again(2, Some(10), false) && !worth_again(0, Some(30), true));
    }

    #[test]
    fn the_skills_are_all_eighteen_each_with_its_ability() {
        for (i, (skill, ..)) in SKILLS.iter().enumerate() {
            assert_eq!(*skill as usize, i, "{skill:?} is out of place");
        }
        assert_eq!((Skill::SleightOfHand.game(), Skill::SleightOfHand.shown()), ("SleightOfHand", "Sleight of Hand"));
        assert_eq!(Skill::AnimalHandling.ability(), Ability::Wisdom);
        assert_eq!(Skill::Athletics.ability(), Ability::Strength);
        let by = |a: Ability| SKILLS.iter().filter(|s| s.3 == a).count();
        assert_eq!(Ability::ALL.map(by), [1, 3, 0, 5, 5, 4]);
    }

    #[test]
    fn the_check_is_read_off_the_roll_s_window() {
        let talk = ["Wyll: You want my help? Then you will tell me what's back there.", "Persuasion", "Charisma Check", "Total Bonus", "15~18", "+4", "Charisma", "+5", "Favourable Beginnings", "15"];
        assert_eq!(Check::read(&talk), Some(Check::Skill(Skill::Persuasion)));
        assert_eq!(difficulty(&talk), Some(15));
        let lock = ["Sleight of Hand", "Dexterity Check", "Total Bonus", "2~5", "+1", "Dexterity", "+1d4", "Guidance", "Add Bonus", "10", "20"];
        assert_eq!((Check::read(&lock), difficulty(&lock)), (Some(Check::Skill(Skill::SleightOfHand)), Some(10)), "the die's face comes after");
        let raw = ["Wyll: Grab the hand and pull.", "Strength", "Total Bonus", "0~3", "+1d4", "Guidance", "7"];
        assert_eq!(Check::read(&raw), Some(Check::Ability(Ability::Strength)));
        let rolled = ["Wyll: Push.", "Strength", "Total Bonus", "-1", "14", "14", "10", "Continue"];
        assert_eq!(difficulty(&rolled), None, "rolled: the result comes first");
        assert_eq!(Check::read(&["Total Bonus", "+0", "0"]), None, "the window a moment before it tells the check");
        assert_eq!(difficulty(&["Total Bonus", "+14", "0"]), None);
        assert_eq!(Check::read(&["Wisdom Saving Throw", "Total Bonus", "+0", "12"]), Some(Check::Save(Ability::Wisdom)));
    }

    #[test]
    fn an_answer_s_tag_names_its_check_and_nothing_else_does() {
        assert_eq!(Check::tagged("1. [DECEPTION] I heard the thief's already been caught."), Some(Check::Skill(Skill::Deception)));
        assert_eq!(Check::tagged("[animal handling]"), Some(Check::Skill(Skill::AnimalHandling)));
        assert_eq!(Check::tagged("2. [WISDOM] Resist."), Some(Check::Ability(Ability::Wisdom)));
        assert_eq!(Check::tagged("[SLEIGHT OF HAND] Lift it."), Some(Check::Skill(Skill::SleightOfHand)));
        for none in ["[WIZARD] Recall a lesson.", "[DETECT THOUGHTS] Read him.", "[ATTACK]", "Leave.", "a [broken tag"] {
            assert_eq!(Check::tagged(none), None, "{none}");
        }
    }

    #[test]
    fn the_best_hand_rolls_where_it_is_much_better_than_the_one_there() {
        let hands = |of: &[(&str, i64)]| of.iter().map(|(who, v)| (who.to_string(), *v)).collect::<Vec<_>>();
        assert_eq!(best(&hands(&[("Wyll", 1), ("Astarion", 14), ("Karlach", 1)]), "Wyll", 3), "Astarion");
        assert_eq!(best(&hands(&[("Wyll", 9), ("Astarion", 5), ("Karlach", 10)]), "Wyll", 3), "Wyll", "not much better: the one there rolls");
        assert_eq!(best(&hands(&[("Wyll", -1), ("Karlach", 9), ("Shadowheart", 9)]), "Wyll", 0), "Karlach", "of two level the first");
        assert_eq!(best(&hands(&[("Karlach", 9)]), "Wyll", 3), "Karlach", "the one there cannot roll");
        assert_eq!(best(&[], "Wyll", 3), "Wyll");
    }

    #[test]
    fn a_buff_s_slots_are_spared_for_the_fights() {
        assert!(spare(9.0, 9.0) && spare(7.0, 10.0) && !spare(6.0, 10.0) && !spare(0.0, 0.0));
    }

    #[test]
    fn each_check_has_its_own_buffs_the_best_first() {
        let spells = |b: Vec<Buff>| b.into_iter().map(|b| b.spell).collect::<Vec<_>>();
        assert_eq!(spells(buffs_for(Check::Skill(Skill::Persuasion), true)), ["Target_EnhanceAbility_EaglesSplendor", "Target_Friends", "Target_Guidance"]);
        assert_eq!(spells(buffs_for(Check::Skill(Skill::Persuasion), false)), ["Target_EnhanceAbility_EaglesSplendor", "Target_Guidance"], "Friends is for talks");
        assert_eq!(spells(buffs_for(Check::Ability(Ability::Strength), false)), ["Target_EnhanceAbility_BullsStrength", "Target_Guidance"]);
        assert_eq!(spells(buffs_for(Check::Skill(Skill::Investigation), true)), ["Target_EnhanceAbility_FoxsCunning", "Target_Guidance"]);
        assert_eq!(spells(buffs_for(Check::Skill(Skill::SleightOfHand), false)), ["Target_EnhanceAbility_CatsGrace", "Target_Guidance"]);
        assert_eq!(spells(buffs_for(Check::Skill(Skill::Medicine), true)), ["Target_EnhanceAbility_OwlsWisdom", "Target_Guidance"]);
        assert_eq!(spells(buffs_for(Check::Save(Ability::Wisdom), true)), ["Target_Resistance", "Target_Bless"], "nothing for checks");
        assert!(ENHANCE.iter().all(|(_, b)| b.slot && b.gives == Gives::Advantage) && !GUIDANCE.slot && FRIENDS.on_other);
    }

    #[test]
    fn every_bonus_the_deck_offers_goes_on_every_roll() {
        assert_eq!(wanted("Guidance", false), Some(true));
        assert_eq!(wanted("Guidance", true), Some(false), "it would end the advantage held in mind");
        assert_eq!(wanted("Bardic Inspiration", true), Some(true), "what a rest brings back, on a lock's roll as on a talk's");
        assert_eq!(wanted("Bardic Inspiration", false), Some(true));
        assert_eq!(wanted("Dark One's Own Luck", false), Some(true));
        assert_eq!(wanted("Luck Point", false), Some(true));
        assert_eq!(wanted("Something New", false), None);
        assert!(consumed("Scroll of Charm Person") && consumed(" Potion of Speed") && !consumed("Guidance"));
        let religion = ["Religion", "Intelligence Check", "Total Bonus", "2~5", "+1", "Intelligence", "+1d4", "Guidance", "20"];
        assert!(hard(&religion), "20 to meet with 2 to 5 to add is no safe roll");
        let persuasion = ["Persuasion", "Charisma Check", "Total Bonus", "15~18", "+4", "Charisma", "+5", "Favourable Beginnings", "15"];
        assert!(!hard(&persuasion), "15 with 15 to 18 to add cannot fail but by a 1");
        assert_eq!(skill_named("religion"), Some(Skill::Religion));
        assert_eq!(skill_named("Animal Handling"), Some(Skill::AnimalHandling));
        assert_eq!(skill_named("barbarian"), None);
    }

    #[test]
    fn the_deck_lists_each_bonus_where_it_is_clicked() {
        let node = |kind: &str, name: &str, text: Option<&str>, rect: Option<[f64; 4]>, children: Vec<Node>| Node {
            kind: kind.into(),
            name: name.into(),
            text: text.map(str::to_string),
            rect,
            children,
            ..Node::default()
        };
        let item = |name: &str, x: f64| node("LSListBoxItem", "", None, Some([x, 100.0, 50.0, 50.0]), vec![node("TextBlock", "SpellNameText", Some(name), Some([x, 140.0, 50.0, 10.0]), vec![])]);
        let deck =
            node("Grid", "ActiveRoll", None, None, vec![node("LSListBox", "boostmodlist", None, Some([0.0, 100.0, 200.0, 50.0]), vec![item("Guidance", 0.0), item("Bardic Inspiration", 100.0)])]);
        let found = offered(&deck);
        assert_eq!(found.len(), 2);
        assert_eq!(found[1].0, "Bardic Inspiration");
        assert!(found[1].1.is_some_and(|[x, _]| x > 100.0), "the item's own place, not the list's middle: {found:?}");
        let bare = node("Grid", "ActiveRoll", None, None, vec![node("LSListBox", "boostmodlist", None, Some([0.0, 0.0, 80.0, 80.0]), vec![node("TextBlock", "", Some("Guidance"), None, vec![])])]);
        assert_eq!(offered(&bare), vec![("Guidance".to_string(), Some([40.0, 40.0]))], "no place of its own: the list's");
    }

    #[test]
    fn what_an_objective_s_rolls_showed_is_known_the_next_time() {
        let mut checks = Checks::default();
        assert!(checks.learn("talk the hatchery's keeper out of the egg", Check::Skill(Skill::Persuasion), Some(14)));
        assert!(!checks.learn("talk the hatchery's keeper out of the egg", Check::Skill(Skill::Persuasion), None), "seen again");
        assert!(checks.learn("talk the hatchery's keeper out of the egg", Check::Ability(Ability::Wisdom), Some(10)));
        let seen = checks.learned.get("talk the hatchery's keeper out of the egg").map(Vec::as_slice);
        assert_eq!(seen.and_then(|s| s.first()), Some(&(Check::Skill(Skill::Persuasion), Some(14))), "the difficulty is kept");
        let known = expected(seen, &["[persuasion]", "[INSIGHT] Look closer.", "camp"]);
        assert_eq!(
            known.iter().map(|(c, _)| *c).collect::<Vec<_>>(),
            [Check::Skill(Skill::Persuasion), Check::Ability(Ability::Wisdom), Check::Skill(Skill::Insight)],
            "the seen first, the wished after, each once"
        );
        assert_eq!(expected(None, &["pet", "[animal handling]"]), [(Check::Skill(Skill::AnimalHandling), None)]);
        assert_eq!(checks.deck("A").steps, 0);
        checks.deck("A").steps = 2;
        assert_eq!(checks.deck("A").steps, 2, "the same roll's deck");
        assert_eq!(checks.deck("B").steps, 0, "another roll's is begun anew");
    }
}
