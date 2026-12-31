//! Every other skill of a class, a race, a feat, a weapon or a worn thing, used by what the game's own data say it does.
//!
//! The rest of the fight's code names the skills it knows best (a rage, a bless, a fireball) and when each is for. A party can come by a thousand
//! more: a halberd's cleave, a battle master's menace, a cleric's inflicted wounds. Named one by one most never were, and of what the Dark Urge's party knew at
//! its fourth level two in three went unused (2026-12-23; the user: "make sure every single class race etc all the skills fully coded"). So each is read from
//! the data once ([`read`]), what it lays is weighed ([`worth`]), and in a turn the best of those the member knows takes the place of the plain blow, shot or
//! cantrip where it does more than that by more than it costs. What is known only to the code by name is left to it ([`named`]).
//!
//! The areas are chosen among the [blasts], which know whom a burst must not catch; everything else here.

mod read;
pub(super) mod rogue;
pub(super) mod slayer;
pub(crate) mod things;
pub(super) mod veiled;
mod worth;

use std::path::Path;
use std::sync::OnceLock;
use std::time::Instant;

use serde_json::{json, Value};

use super::budget::{self, Cooldown, Cost};
use super::closing::step_off;
use super::odds::sums::{self, Odds, Roll};
use super::tactics::{self, Bonus, Foe, MELEE_REACH, SPELL_RANGE};
use super::{arts, blasts, can_cast, cast, classes, kit, mind, Deed, Doing, Turn, ACTION_TIME};
use crate::bridge::osi::{guid, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::map::stats::{self, Stats};
use crate::play::{story, Player, Step};
use read::{Ask, Kind, Move};
use worth::LANDS;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.moves");

/// The files of the game's data that describe statuses.
const STATUS_FILES: [&str; 11] = [
    "Status_BOOST.txt",
    "Status_DEACTIVATED.txt",
    "Status_DOWNED.txt",
    "Status_EFFECT.txt",
    "Status_FEAR.txt",
    "Status_HEAL.txt",
    "Status_INCAPACITATED.txt",
    "Status_INVISIBLE.txt",
    "Status_KNOCKED_DOWN.txt",
    "Status_POLYMORPHED.txt",
    "Status_SNEAKING.txt",
];
/// The skills the data tell enough of, once read.
static BOOK: OnceLock<Vec<Move>> = OnceLock::new();
/// How much more than the plain blow, shot or cantrip a skill does at least to take its place, in hit points.
const MORE: f64 = 1.0;
/// What one level of a spell slot is worth, one of a class's own few things (a superiority die, a point of ki), and one use between short and between long rests:
/// next to nothing, only enough for the cheaper of two that do the same (what a rest gives back is spent: see `blasts::PRICE`).
const PRICES: (f64, f64, f64, f64) = (0.25, 0.0, 0.0, 0.25);
/// What it is worth to use what costs neither a slot nor anything of the class's own, and what a rest gives back: the skills of the things worn and held above all, which went unused fight
/// after fight, never quite worth the blow or the cantrip they took the place of (2026-12-26: "try to make full use of all equipment skills", the user).
const FREE: f64 = 4.0;
/// What an enemy's fall is worth beside the hit points it had left.
const FALLS: f64 = 3.0;
/// Up to which round of a fight a turn's action goes on readying oneself or calling somebody up.
const EARLY: i64 = 3;
/// What a shield or a help is worth at least for one to keep one's mind on it: the mind is free for one thing.
const MINDED: f64 = 8.0;
/// The share of its life one of the party has at most to be healed with an action, and how many of them make a healing for all.
const NEEDY: (f64, usize) = (0.3, 2);
/// How far off an enemy is at least to be run at, in metres, and how far above or below at most.
const RUN_AT: (f64, f64) = (4.0, 1.5);
/// How many times the game may refuse a skill in a fight before it is left for the rest of it.
const REFUSALS: usize = 2;
/// What makes a spell slot of a sorcerer's points, the highest first.
const SLOTS_MADE: [&str; 3] = ["Shout_CreateSpellSlot_3", "Shout_CreateSpellSlot_2", "Shout_CreateSpellSlot_1"];
/// The sorcerer's art of casting with the bonus action: its passive, what it takes, and how many of those.
const QUICKENED: (&str, &str, usize) = ("Metamagic_Quickened", "SorceryPoint", 3);
/// The share of its life below which a sorcerer's bonus action goes on what heals it, and not on a second spell.
const NEAR_DEATH: f64 = 0.25;
/// How far before its caller whoever is called up stands, in metres.
const CALLED: f64 = 2.5;

/// Reads what the skills of the game in `game_dir` do, the first time it is asked: `spells` are their data.
pub(super) fn learn(game_dir: Option<&Path>, spells: &Stats) {
    BOOK.get_or_init(|| {
        let statuses = game_dir.map(|dir| stats::read(dir, &STATUS_FILES)).unwrap_or_default();
        let book: Vec<Move> = spells.names().filter_map(|name| read::read(spells, &statuses, name).ok()).collect();
        log_info!(LOG, "{} skills can be told what they do from the game's data", book.len());
        book
    });
}

/// The skills the bot can use by what the data say, for a turn to ask which of them its member knows.
pub(super) fn names() -> impl Iterator<Item = &'static str> + Clone {
    book().filter(|m| !named(&m.spell)).map(|m| m.spell.as_str()).chain(SLOTS_MADE).chain(slayer::SPELLS)
}

/// The skills the data tell enough of.
fn book() -> impl Iterator<Item = &'static Move> + Clone {
    BOOK.get().into_iter().flatten()
}

/// Whether the code knows the skill by name, and when it is for: it is left to that.
fn named(spell: &str) -> bool {
    [&tactics::SPELLS[..], &classes::SPELLS, &blasts::NAMES, &arts::SPELLS, &arts::WINGS, &mind::SPELLS].iter().any(|list| list.contains(&spell))
}

/// Whether `spell` is one used by what the data say of it.
fn ours(spell: &str) -> bool {
    !named(spell) && book().any(|m| m.spell == spell)
}

/// Whether `spell` is cast (no blow of the weapon's: the extra attack does not follow it, and one in a rage cannot).
pub(super) fn is_cast(spell: &str) -> bool {
    book().any(|m| m.spell == spell && m.cast)
}

/// What a refusal of `spell` by `who` is written down as.
fn refusal(who: &str, spell: &str, time: usize) -> (String, String) {
    (guid(who).to_string(), format!("refused {time}:{spell}"))
}

/// What one of the skills the code knows by name is noted down as refused under: for the round alone (a fireball out of sight now is not so for good).
fn this_round(player: &Player, spell: &str) -> String {
    format!("{spell} in round {}", player.state.round)
}

/// Takes note that the game refused `who` a skill; whether it is one used by the data (the plain ones are ordered next: nobody is left alone for it, nor
/// walked up to). Refused twice in a fight, such a one is left till the next; one the code knows by name till the next round (see [`given_up`]).
pub(super) fn refused(player: &mut Player, who: &str, doing: &Doing) -> bool {
    let Some((spell, _)) = doing.charged.as_ref() else { return false };
    let ours = ours(spell);
    let under = if ours { spell.clone() } else { this_round(player, spell) };
    let time = (0..REFUSALS).find(|time| !player.combat.used.contains(&refusal(who, &under, *time))).unwrap_or(0);
    player.combat.used.insert(refusal(who, &under, time));
    ours
}

/// Whether the game refused `who` the skill `spell` so often this round that it is not ordered again in it. (The sorcerer's stage fright was refused three times
/// in one turn, and a power that costs the action ordered again each time, 2026-12-23.)
pub(super) fn given_up(player: &Player, who: &str, spell: &str) -> bool {
    player.combat.used.contains(&refusal(who, &this_round(player, spell), REFUSALS - 1))
}

/// The skills `who` knows that `wanted` picks and that it can pay for now, with what each costs.
fn payable(player: &Player, who: &str, t: &Turn, wanted: impl Fn(&Move) -> bool) -> Result<Vec<(&'static Move, Cost)>, BridgeError> {
    let Some(knows) = &t.knows else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    let mut raging = None;
    for found in book().filter(|m| wanted(m) && knows.contains(&m.spell.as_str()) && !named(&m.spell)) {
        if player.combat.used.contains(&refusal(who, &found.spell, REFUSALS - 1)) {
            continue;
        }
        let Some(cost) = can_cast(player, who, t, &found.spell, 0.0)? else { continue };
        if found.cast && *raging.get_or_insert(tactics::raging(player, who)?) || !meets(player, who, &found.needs, None)? {
            continue;
        }
        out.push((found, cost));
    }
    Ok(out)
}

/// Whether `who` (with `hp` hit points, where that is known) is one a skill's `asks` allow. What the bot cannot tell of an enemy, it takes to be missing.
fn meets(player: &Player, who: &str, asks: &[Ask], hp: Option<i64>) -> Result<bool, BridgeError> {
    for ask in asks {
        let met = match ask {
            Ask::With(status) => bears(player, who, status)?,
            Ask::Without(status) => !bears(player, who, status)?,
            Ask::Sort(sort, wanted) => of_sort(who, sort) == *wanted,
            Ask::OneOf(sorts) => sorts.iter().any(|sort| of_sort(who, sort)),
            Ask::AtMost(most) => hp.is_none_or(|hp| hp <= *most),
        };
        if !met {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether `who` is of the `sort`, a tag of the game's, as far as the bot can tell.
fn of_sort(who: &str, sort: &str) -> bool {
    match sort {
        "UNDEAD" => tactics::undead(who),
        "HUMANOID" => tactics::humanoid(who),
        _ => false,
    }
}

/// Whether `who` has the status on, or one of the group where a group is named (`SG_Prone`).
fn bears(player: &Player, who: &str, status: &str) -> Result<bool, BridgeError> {
    if !status.starts_with("SG_") {
        return player.bridge.has_status(who, status);
    }
    let answer = player.bridge.query("HasActiveStatusWithGroup", &[json!(who), json!(status), Value::Null])?;
    Ok(answer.and_then(|a| a.get(2).and_then(Value::as_i64)) == Some(1))
}

/// What a skill costs, in hit points' worth.
fn price(cost: &Cost) -> f64 {
    let (slot, own, short, long) = PRICES;
    if cost.slot.is_none() && cost.other.is_empty() && matches!(cost.cooldown, Cooldown::ShortRest | Cooldown::LongRest) {
        return -FREE;
    }
    let rests = match cost.cooldown {
        Cooldown::ShortRest => short,
        Cooldown::LongRest => long,
        _ => 0.0,
    };
    slot * cost.slot.unwrap_or(0) as f64 + own * cost.other.len() as f64 + rests
}

/// What a turn of `who`'s is worth beside what a help given in its place lays on the party, about: more with every level.
fn blow_of(player: &Player, who: &str) -> Result<f64, BridgeError> {
    Ok(5.0 + player.bridge.level(who)?.unwrap_or(1) as f64)
}

/// What `skill` does to an enemy with `hp` hit points on the whole, with these `odds`: what it takes off it (never more than it has), and what it
/// lays on it where that is not on it yet (`fresh`) and it still stands.
fn does(skill: &Move, odds: Odds, hp: i64, fresh: bool) -> f64 {
    let whole = skill.weapon * odds.blow + skill.hurt * odds.takes;
    let has = hp.max(1) as f64;
    // (What is laid is worth no more than the enemy is; one that falls to it does nothing more at all.)
    let ends = falls(whole, has);
    let laid = ends * FALLS + (1.0 - ends) * if fresh { skill.laid.min(has) } else { 0.0 };
    odds.lands * (whole.min(has) + laid) + (1.0 - odds.lands) * (whole * skill.spared).min(has) + skill.own
}

/// How often what hurts `whole` on the average ends one who `has` so many hit points: half the time where that is just what it has, never where it is half, always where it is half as much again.
fn falls(whole: f64, has: f64) -> f64 {
    (whole / has - 0.5).clamp(0.0, 1.0)
}

/// What is to be expected of `skill` of `who`'s against `enemy`, `badly` aimed (one of them in the face of who aims it) or not.
fn odds(player: &Player, who: &str, skill: &Move, enemy: &str, badly: bool) -> Odds {
    let arms = player.combat.sums.arms(who);
    let kind = if skill.sort.contains("WeaponDamageType") { arms.hand.kind.as_str() } else { skill.sort.as_str() };
    let mut odds = player.combat.sums.odds(who, enemy, (skill.roll, kind, skill.cast), badly);
    if skill.grows {
        // (A cantrip's dice: one, two from the fifth level, three from the tenth.)
        odds.takes *= f64::from(1 + u8::from(arms.level >= 5) + u8::from(arms.level >= 10));
    }
    odds
}

/// Whether what `skill` lays never takes hold of `enemy`, by the game's data.
fn shrugged(player: &Player, skill: &Move, enemy: &str) -> bool {
    skill.status.as_ref().is_some_and(|status| player.combat.sums.sheet(enemy).shrugs_off(status, &skill.groups))
}

/// Whether `spell` does nothing at all to `enemy`: what it lays never takes hold of it, and it hurts it not. (Astarion opened the fight with the Foundry's Titan with a scroll of a phantasm that
/// frightens to death, read at a machine that no fright takes hold of, 2026-12-31.)
pub(super) fn lost_on(player: &Player, spell: &str, enemy: &str) -> bool {
    let Some(skill) = book().find(|m| m.spell == spell) else { return false };
    let hurts = skill.weapon + skill.hurt * player.combat.sums.sheet(enemy).takes(&skill.sort, true);
    hurts <= 0.0 && (shrugged(player, skill, enemy) || skill.hurt > 0.0)
}

/// What a plain blow (or a `shot`) of `who`'s does to `enemy` on the whole.
pub(super) fn plainly(player: &Player, who: &str, enemy: &Foe, shot: bool) -> f64 {
    let odds = player.combat.sums.odds(who, &enemy.name, (if shot { Roll::Shot } else { Roll::Hand }, "", false), false);
    let has = enemy.hp.max(1) as f64;
    odds.lands * (odds.blow.min(has) + falls(odds.blow, has) * FALLS)
}

/// What `enemy`, caught in the area `spell` of `who`'s, takes of its hurt on the whole, and how often what it lays besides stays on it; None where the data tell nothing of it.
pub(super) fn share(player: &Player, who: &str, spell: &str, enemy: &Foe) -> Option<(f64, f64)> {
    let skill = book().find(|m| m.spell == spell)?;
    let odds = odds(player, who, skill, &enemy.name, false);
    Some(((odds.lands + (1.0 - odds.lands) * skill.spared) * odds.takes, odds.lands))
}

/// The best of `skills` of `who`'s against `enemy`: what it does less its price, itself and its cost.
fn best(player: &Player, who: &str, skills: Vec<(&'static Move, Cost)>, enemy: &Foe, badly: bool) -> Result<Option<(f64, &'static Move, Cost)>, BridgeError> {
    let mut found: Option<(f64, &'static Move, Cost)> = None;
    for (skill, cost) in skills {
        if !meets(player, &enemy.name, &skill.asks, Some(enemy.hp))? {
            continue;
        }
        // (A sneak attack, by its dice at this level, and only where the game allows one: elsewhere it is refused, and after two refusals it was left for the rest of the fight.)
        let mut sharper = None;
        if rogue::SNEAKS.contains(&skill.spell.as_str()) {
            if !rogue::unawares(player, who, enemy)? {
                continue;
            }
            sharper = Some(Move { hurt: rogue::dice(player.bridge.level(who)?.unwrap_or(1)), ..skill.clone() });
        }
        let fresh = match &skill.status {
            Some(status) => !shrugged(player, skill, &enemy.name) && !player.bridge.has_status(&enemy.name, status)?,
            None => true,
        };
        let worth = does(sharper.as_ref().unwrap_or(skill), odds(player, who, skill, &enemy.name, badly), enemy.hp, fresh) - price(&cost);
        if found.as_ref().is_none_or(|(w, ..)| worth > *w) {
            found = Some((worth, skill, cost));
        }
    }
    Ok(found)
}

/// The blow to strike `enemy`, in reach of the weapon, with in place of a plain one: a weapon's own (a cleave, a topple), a class's (a manoeuvre, a smite) or a
/// spell by touch, where it does more. (`kind` is a blow's or a shot's; a slot is spent on those worth one: `spend`.)
fn instead(player: &Player, who: &str, t: &Turn, enemy: &Foe, shot: bool, bonus: bool, spend: bool) -> Result<Option<(&'static str, Cost)>, BridgeError> {
    let mut skills = payable(player, who, t, |m| if shot { m.kind == Kind::Shot } else { m.kind == Kind::Blow || matches!(m.kind, Kind::Bolt(range) if range <= MELEE_REACH) })?;
    skills.retain(|(_, cost)| cost.bonus == bonus && cost.action != bonus && (spend || cost.slot.is_none()));
    let Some((worth, skill, cost)) = best(player, who, skills, enemy, false)? else { return Ok(None) };
    // (With the bonus action nothing is given up; a spell in place of the blow gives up the extra attack's too.)
    // (Nor where the plain blow was refused this turn: a weapon of the spirit has none but its own, and lost a second and a half each turn on three plain ones, 2026-12-26.)
    let blows = if bonus || t.refused_blows > 0 { 0.0 } else { 1.0 + if skill.cast { f64::from(t.extra.unwrap_or(0)) } else { 0.0 } };
    Ok((worth >= blows * plainly(player, who, enemy, shot) + MORE).then_some((skill.spell.as_str(), cost)))
}

/// The blow in place of a plain one at `enemy`, in reach (see [`instead`]).
pub(super) fn blow(player: &Player, who: &str, t: &Turn, enemy: &Foe, spend: bool) -> Result<Option<(&'static str, Cost)>, BridgeError> {
    instead(player, who, t, enemy, false, false, spend)
}

/// The shot in place of a plain one at `enemy`, in range (see [`instead`]).
pub(super) fn shot(player: &Player, who: &str, t: &Turn, enemy: &Foe) -> Result<Option<(&'static str, Cost)>, BridgeError> {
    instead(player, who, t, enemy, true, false, true)
}

/// The strike made with the bonus action at `enemy`, in reach (a pommel's, a boot's).
pub(super) fn follow_up(player: &Player, who: &str, t: &Turn, enemy: &Foe) -> Result<Option<Bonus>, BridgeError> {
    Ok(instead(player, who, t, enemy, false, true, true)?.map(|(spell, cost)| Bonus::Spell(spell, enemy.name.clone(), cost)))
}

/// What a spell the data tell nothing of does, about: one from a slot, and a cantrip.
const UNTOLD: (f64, f64) = (13.5, 5.5);
/// The cantrip Shadowheart has by blood, cast with an intelligence she has little of.
const BY_BLOOD: &str = "Projectile_FireBolt";

/// A spell chosen by the sums: what it does on the whole, less its price; which, at whom, at what cost.
pub(super) type Chosen = (f64, &'static str, String, Cost);

/// The one of the spells the code knows by name for striking from afar (those from a slot while it has one, and the cantrips) that does the most from where `who` stands, and to whom of
/// `afar`: by how often it lands on each, what each takes of its hurt and what each has left. (The first in a list it could pay for was cast, at the weakest: a scorching ray at a devil whom
/// fire hurts by half, a ray of frost at one in plate whose nimbleness is its weak side.)
pub(super) fn chosen(player: &Player, who: &str, t: &Turn, afar: &[Foe], foes: &[Foe], focus: &[&str]) -> Result<Option<Chosen>, BridgeError> {
    let badly = sums::in_the_face(foes);
    let cleric = same(who, story::walkthrough::SHADOWHEART);
    let mut found: Option<Chosen> = None;
    for (spell, keep) in tactics::SLOT_SPELLS.into_iter().chain(tactics::CANTRIPS.map(|spell| (spell, 0.0))).filter(|(spell, _)| !cleric || *spell != BY_BLOOD) {
        let Some(cost) = can_cast(player, who, t, spell, keep)? else { continue };
        let range = cost.range.unwrap_or(SPELL_RANGE).min(SPELL_RANGE);
        let skill = book().find(|m| m.spell == spell);
        for enemy in afar.iter().filter(|e| e.seen && !e.asleep && e.distance <= range && arts::harms(spell, &e.name, foes)) {
            let does = match skill {
                Some(skill) => does(skill, odds(player, who, skill, &enemy.name, badly), enemy.hp, !shrugged(player, skill, &enemy.name)),
                None => LANDS * if cost.slot.is_some() { UNTOLD.0 } else { UNTOLD.1 }.min(enemy.hp as f64),
            };
            let worth = does - price(&cost) + if focus.contains(&enemy.name.as_str()) { MORE * 2.0 } else { 0.0 };
            if does > 0.0 && found.as_ref().is_none_or(|(w, ..)| worth > *w) {
                found = Some((worth, spell, enemy.name.clone(), cost.clone()));
            }
        }
    }
    Ok(found)
}

/// The spell to aim at one of `foes` in place of `plain`, the one the caster would cast (and what that does): which, at whom, at what cost.
fn aimed(player: &Player, who: &str, t: &Turn, foes: &[Foe], focus: &[&str], plain: (Option<&str>, Option<f64>)) -> Result<Option<(&'static str, String, Cost)>, BridgeError> {
    let badly = sums::in_the_face(foes);
    let mut skills = payable(player, who, t, |m| matches!(m.kind, Kind::Bolt(_)))?;
    skills.retain(|(_, cost)| cost.action && !cost.bonus);
    let mut found: Option<(f64, &'static Move, String, Cost)> = None;
    for enemy in foes.iter().filter(|e| e.seen && !e.asleep) {
        let near: Vec<(&'static Move, Cost)> =
            skills.iter().filter(|(m, _)| matches!(m.kind, Kind::Bolt(range) if enemy.distance <= range.max(MELEE_REACH)) && arts::harms(&m.spell, &enemy.name, foes)).cloned().collect();
        let Some((worth, skill, cost)) = best(player, who, near, enemy, badly)? else { continue };
        // (Struck where the others strike, by preference.)
        let worth = worth + if focus.contains(&enemy.name.as_str()) { MORE * 2.0 } else { 0.0 };
        if found.as_ref().is_none_or(|(w, ..)| worth > *w) {
            found = Some((worth, skill, enemy.name.clone(), cost));
        }
    }
    // (One with nobody in range yet does a cantrip's harm once it has walked nearer.)
    let plainly = plain.1.or(plain.0.map(|_| LANDS * UNTOLD.1)).unwrap_or(0.0);
    Ok(found.filter(|(worth, ..)| *worth >= plainly + MORE).map(|(_, skill, target, cost)| (skill.spell.as_str(), target, cost)))
}

/// Has `who`, a caster, cast a spell the code does not name at one of `foes` where that does more than `plain` (see [`aimed`]).
pub(super) fn bolt(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], focus: &[&str], plain: (Option<&str>, Option<f64>)) -> Result<Option<Step>, BridgeError> {
    let Some((spell, target, cost)) = aimed(player, who, t, foes, focus, plain)? else { return Ok(None) };
    log_info!(LOG, "{who} casts {spell} at {target}");
    player.combat.foes.insert(target.clone());
    player.combat.last_target = Some(target.clone());
    player.combat.strikes(player.state.round);
    cast(player, who, t, spell, &cost, &target)?;
    Ok(Some(Step::Acted(format!("cast {spell} at {target}"))))
}

/// Whether `spell` is an area by what the data say, and hurts whoever stands in it.
pub(super) fn heedless(spell: &str) -> bool {
    book().any(|m| m.spell == spell && !m.choosy && matches!(m.kind, Kind::Ball(_) | Kind::Around(_) | Kind::Cone(..) | Kind::Line(..)))
}

/// The areas `who` knows and can pay for, for the [blasts] to be chosen among.
pub(super) fn areas(player: &Player, who: &str, t: &Turn) -> Result<Vec<(blasts::Blast, Cost)>, BridgeError> {
    let skills = payable(player, who, t, |m| matches!(m.kind, Kind::Ball(_) | Kind::Around(_) | Kind::Cone(..) | Kind::Line(..)))?;
    Ok(skills.into_iter().filter(|(_, cost)| cost.action && !cost.bonus).filter_map(|(m, cost)| Some((blast_of(player, who, m)?, cost))).collect())
}

/// The skill `m` of `who`'s as one of the [blasts], where it falls on an area.
fn blast_of(player: &Player, who: &str, m: &'static Move) -> Option<blasts::Blast> {
    let hand = player.combat.sums.arms(who).hand;
    let shape = match m.kind {
        Kind::Ball(radius) => blasts::Shape::Ball(radius),
        Kind::Around(radius) => blasts::Shape::Around(radius),
        Kind::Cone(long, degrees) => blasts::Shape::Cone(long, degrees),
        Kind::Line(long, wide) => blasts::Shape::Line(long, wide),
        _ => return None,
    };
    Some(blasts::Blast::of(&m.spell, shape, m.hurt + m.weapon * (hand.dice + hand.more), m.laid, (m.choosy, m.sculpted), m.apart))
}

/// How far the ground `spell` lays (grease, a web, a cloud) reaches about the one it is aimed at, in metres, where it lays any.
pub(super) fn lying(spell: &str) -> Option<f64> {
    book().find(|m| m.spell == spell && m.apart).and_then(|m| if let Kind::Ball(radius) = m.kind { Some(radius) } else { None })
}

/// What the area `spell` does by the game's data, out of `who`'s hands (a scroll's, a grenade's), where it is one.
pub(super) fn area(player: &Player, who: &str, spell: &str) -> Option<blasts::Blast> {
    blast_of(player, who, book().find(|m| m.spell == spell)?)
}

/// What is written down where `who` used `spell` on `target` in this fight: a shield or a help is laid once.
fn laid_once(who: &str, spell: &str, target: &str) -> (String, String) {
    (guid(who).to_string(), format!("laid:{spell}:{}", guid(target)))
}

/// The help or shield `who` lays now on itself or one of the party, for the bonus action or (with `action`) for the turn's: which, on whom, at what cost.
fn help(player: &mut Player, who: &str, t: &Turn, foes: &[Foe], action: bool, movement: f64) -> Result<Option<(&'static Move, String, Cost)>, BridgeError> {
    let near = foes.iter().filter(|e| e.seen && !e.asleep).map(|e| e.distance).fold(f64::MAX, f64::min);
    if near > SPELL_RANGE {
        return Ok(None);
    }
    let given_up = if action { blow_of(player, who)? } else { 0.0 };
    let mut skills = payable(player, who, t, |m| matches!(m.kind, Kind::Ready | Kind::Lend(_)))?;
    let minded = arts::doubles(player, who, t, foes)?;
    skills.retain(|(m, cost)| {
        let own_time = if action { cost.action } else { !cost.action };
        // (Metres given for it are given by one who needs none more this turn.)
        let metres = m.metres <= 0.0 || near <= MELEE_REACH && movement >= m.metres;
        own_time && metres && m.laid >= price(cost) + given_up + MORE && (!cost.concentration || m.laid >= MINDED && !minded)
    });
    skills.sort_by(|(a, x), (b, y)| (b.laid - price(y)).total_cmp(&(a.laid - price(x))));
    let mut party = story::party(player)?;
    // (Those who stand in front first.)
    party.sort_by_key(|m| tactics::caster(m));
    for (skill, cost) in skills {
        let range = if let Kind::Lend(range) = skill.kind { range.max(MELEE_REACH) } else { 0.0 };
        for ally in party.iter().filter(|m| range > 0.0 || same(m, who)) {
            let far = !same(ally, who) && player.bridge.distance(who, ally)?.is_none_or(|d| d > range);
            if far || player.combat.used.contains(&laid_once(who, &skill.spell, ally)) || player.bridge.hitpoints(ally)?.is_none_or(|hp| hp <= 0) {
                continue;
            }
            let on = match &skill.status {
                Some(status) => player.bridge.has_status(ally, status)?,
                None => false,
            };
            if !on && meets(player, ally, &skill.asks, None)? {
                return Ok(Some((skill, ally.clone(), cost)));
            }
        }
    }
    Ok(None)
}

/// The healing `who` gives now, for the bonus action or (with `action`) for the turn's: to one of the party near falling, or to all where more are.
fn healing(player: &mut Player, who: &str, t: &Turn, action: bool) -> Result<Option<(&'static Move, String, Cost)>, BridgeError> {
    let mut skills = payable(player, who, t, |m| matches!(m.kind, Kind::Mend(_) | Kind::MendAll(_)))?;
    skills.retain(|(_, cost)| cost.action == action);
    if skills.is_empty() {
        return Ok(None);
    }
    let party = story::party(player)?;
    let names: Vec<&str> = party.iter().map(String::as_str).collect();
    let needy: Vec<(f64, &str, f64)> = names
        .iter()
        .zip(tactics::healths(player, who, &names)?)
        .filter_map(|(name, state)| state.map(|(share, d, _)| (share, *name, if same(name, who) { 0.0 } else { d })))
        .filter(|(share, ..)| *share <= NEEDY.0)
        .collect();
    skills.sort_by(|(a, _), (b, _)| b.hurt.total_cmp(&a.hurt));
    for (skill, cost) in skills {
        match skill.kind {
            Kind::MendAll(radius) if needy.iter().filter(|(_, _, d)| *d <= radius).count() >= NEEDY.1 => return Ok(Some((skill, who.to_string(), cost))),
            Kind::Mend(range) => {
                let worst = needy.iter().filter(|(_, name, d)| same(name, who) || range > 0.0 && *d <= range.max(MELEE_REACH)).min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, name, _)) = worst {
                    return Ok(Some((skill, name.to_string(), cost)));
                }
            }
            _ => {}
        }
    }
    Ok(None)
}

/// The curse or vow laid on one of `foes` for the bonus action, before the blows: the strongest in range.
fn curse(player: &Player, who: &str, t: &Turn, foes: &[Foe]) -> Result<Option<(&'static Move, String, Cost)>, BridgeError> {
    let badly = sums::in_the_face(foes);
    let mut skills = payable(player, who, t, |m| matches!(m.kind, Kind::Bolt(range) if range > MELEE_REACH))?;
    // (Its mind is kept free for what it has to call up yet: a mark out of a ring took the cleric's before the first of nine mephits was struck, and neither her guardians nor her double were
    // seen in that fight, 2026-12-29.)
    let minded = skills.iter().any(|(_, cost)| cost.concentration) && (tactics::guardians_first(player, who, t, foes, false)?.is_some() || arts::doubles(player, who, t, foes)?);
    skills.retain(|(_, cost)| !cost.action && !(cost.concentration && minded));
    let mut found: Option<(f64, &'static Move, String, Cost)> = None;
    for enemy in foes.iter().filter(|e| e.seen && !e.asleep) {
        let near = skills.iter().filter(|(m, _)| matches!(m.kind, Kind::Bolt(range) if enemy.distance <= range)).cloned().collect();
        if let Some((worth, skill, cost)) = best(player, who, near, enemy, badly)?.filter(|(worth, ..)| *worth >= MORE && found.as_ref().is_none_or(|(w, ..)| worth > w)) {
            found = Some((worth, skill, enemy.name.clone(), cost));
        }
    }
    Ok(found.map(|(_, skill, target, cost)| (skill, target, cost)))
}

/// The slot a sorcerer makes of its points where none is left: the highest it can pay for.
fn slot_of_points(player: &Player, who: &str, t: &Turn) -> Result<Option<(&'static str, Cost)>, BridgeError> {
    if !t.knows.as_ref().is_some_and(|knows| SLOTS_MADE.iter().any(|spell| knows.contains(spell))) || budget::slots(player, who)?.0 >= 1.0 {
        return Ok(None);
    }
    for spell in SLOTS_MADE {
        if let Some(cost) = can_cast(player, who, t, spell, 0.0)? {
            return Ok(Some((spell, cost)));
        }
    }
    Ok(None)
}

/// What quickening a spell costs: the bonus action, and three of a sorcerer's points.
fn quickening() -> Cost {
    Cost { bonus: true, other: vec![QUICKENED.1.to_string(); QUICKENED.2], ..Cost::default() }
}

/// Whether the bonus action of `who` is kept for a second spell this turn, as a sorcerer quickens one: it has the art, the points and a slot, an enemy in its spells'
/// reach, and is not near death (a potion comes first then). (The potions, the coatings and the off hand's blow took it before: seven points of seven were left after
/// the fight for Moonrise's gate, 2026-12-23.)
pub(super) fn quickens(player: &Player, who: &str, t: &Turn, foes: &[Foe]) -> Result<bool, BridgeError> {
    let worth_it = t.bonus > 0 && !t.silenced && !t.dashed && tactics::caster(who) && foes.iter().any(|e| e.seen && !e.asleep && e.distance <= SPELL_RANGE);
    if !worth_it || budget::slots(player, who)?.0 < 1.0 || !player.bridge.has_passive(who, QUICKENED.0)? || tactics::health(player, who)?.is_some_and(|share| share < NEAR_DEATH) {
        return Ok(false);
    }
    Ok(budget::payable(player, who, QUICKENED.0, &quickening(), 0.0)?.is_some())
}

/// Whether `who` casts once more this turn with its bonus action (see [`quickens`]), its action being spent. The points are written down and the action is there again,
/// for a spell. (The Dark Urge knew how from its third level and never had, 2026-12-23.)
/// (One hard pressed gets clear of the enemies beside it with that bonus action instead: see [`step_off`].)
pub(super) fn quicken(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<bool, BridgeError> {
    if step_off(player, who, t, foes)? {
        return Ok(true);
    }
    if t.actions > 0 || t.blows > 0 || !quickens(player, who, t, foes)? {
        return Ok(false);
    }
    let price = quickening();
    log_info!(LOG, "{who} quickens its next spell: a second one this turn");
    player.combat.ledger.charge(who, &price, QUICKENED.0);
    (t.bonus, t.actions) = (t.bonus - 1, t.actions + 1);
    Ok(true)
}

/// What `who` does with its bonus action, or with nothing but a die or some metres, before it strikes: heals, or curses, shields and readies where the fight is worth it.
pub(super) fn bonus(player: &mut Player, who: &str, t: &Turn, foes: &[Foe]) -> Result<Option<Bonus>, BridgeError> {
    if let Some((spell, cost)) = slot_of_points(player, who, t)? {
        return Ok(Some(Bonus::Spell(spell, who.to_string(), cost)));
    }
    if kit::worthy(foes) {
        if let Some((skill, target, cost)) = curse(player, who, t, foes)? {
            return Ok(Some(Bonus::Spell(&skill.spell, target, cost)));
        }
    }
    let found = match healing(player, who, t, false)? {
        Some(found) => Some(found),
        // (A spiritual weapon to be called yet comes first: it is worth more than any of these.)
        None if kit::worthy(foes) && (player.combat.summoned.contains(guid(who)) || can_cast(player, who, t, "Target_SpiritualWeapon", 0.0)?.is_none()) => help(player, who, t, foes, false, 0.0)?,
        None => None,
    };
    Ok(found.map(|(skill, ally, cost)| {
        player.combat.used.insert(laid_once(who, &skill.spell, &ally));
        Bonus::Spell(&skill.spell, ally, cost)
    }))
}

/// What `who` does with its action before it strikes, where it is worth more than the strike: heals one near falling; at a hard fight, in its first rounds, calls
/// somebody up, or shields and readies itself or another; or runs at an enemy its walk does not get to.
pub(super) fn open(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], focus: &[&str], movement: f64) -> Result<Option<Step>, BridgeError> {
    if let Some((skill, ally, cost)) = healing(player, who, t, true)? {
        log_info!(LOG, "{who} heals {ally} with {}", skill.spell);
        cast(player, who, t, &skill.spell, &cost, &ally)?;
        return Ok(Some(Step::Acted(format!("healed {ally}"))));
    }
    if kit::worthy(foes) && player.state.round <= EARLY {
        let hard = kit::hard(foes);
        if hard {
            if let Some(step) = call(player, who, t, foes)? {
                return Ok(Some(step));
            }
        }
        // (What takes the turn's action is worth more than the blow it is taken from at a hard fight only.)
        for action in [false, true].into_iter().take(if hard { 2 } else { 1 }) {
            let Some((skill, ally, cost)) = help(player, who, t, foes, action, movement)? else { continue };
            // (Of those that take no action only what takes no bonus action either: that one was thought of before.)
            if !action && cost.bonus {
                continue;
            }
            log_info!(LOG, "{who} uses {} on {ally}", skill.spell);
            player.combat.used.insert(laid_once(who, &skill.spell, &ally));
            // (The game takes no metres for what the story's call has a character do: they are counted here.)
            t.flown += skill.metres;
            cast(player, who, t, &skill.spell, &cost, &ally)?;
            return Ok(Some(Step::Acted(format!("used {}", skill.spell))));
        }
    }
    rush(player, who, t, foes, focus, movement)
}

/// Has `who` call somebody up to fight, once a fight: at a spot before it, towards the nearest enemy.
fn call(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    let called = (guid(who).to_string(), "called".to_string());
    if player.combat.used.contains(&called) {
        return Ok(None);
    }
    let callable = |m: &Move| m.kind == Kind::Call && !crate::play::story::upkeep::day::helper(&m.spell);
    let Some((skill, cost)) = payable(player, who, t, callable)?.into_iter().filter(|(_, cost)| cost.action).max_by_key(|(_, cost)| cost.slot) else { return Ok(None) };
    let near = foes.iter().filter(|e| e.seen).min_by(|a, b| a.distance.total_cmp(&b.distance));
    let (Some(from), Some(enemy)) = (player.bridge.position(who)?, near) else { return Ok(None) };
    let at = before(from, enemy.at);
    player.combat.used.insert(called);
    log_info!(LOG, "{who} calls somebody up with {}", skill.spell);
    let paid = super::book(player, who, t, &skill.spell, &cost)?;
    let order = player.combat.costs.ordered(&skill.spell, cost.slot);
    player.bridge.call("UseSpellAtPosition", &[json!(who), json!(order), json!(at[0]), json!(at[1]), json!(at[2]), json!(1)])?;
    let charged = Some((skill.spell.clone(), paid));
    t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: ACTION_TIME, charged, deed: Deed::Spell(order), action: cost.action, at: None });
    Ok(Some(Step::Acted(format!("called somebody up with {}", skill.spell))))
}

/// The spot a step before `from` on the way to `to`.
fn before(from: Pos, to: Pos) -> Pos {
    let (east, north) = (to[0] - from[0], to[2] - from[2]);
    let long = east.hypot(north).max(0.1);
    let step = CALLED.min(long / 2.0);
    [from[0] + east / long * step, from[1], from[2] + north / long * step]
}

/// Has `who` run at an enemy its walk does not get to this turn and strike it at the run's end.
fn rush(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], focus: &[&str], movement: f64) -> Result<Option<Step>, BridgeError> {
    if tactics::caster(who) || foes.iter().any(|e| e.distance <= movement + MELEE_REACH) {
        return Ok(None);
    }
    let Some(here) = player.bridge.position(who)? else { return Ok(None) };
    for (skill, cost) in payable(player, who, t, |m| matches!(m.kind, Kind::Rush(_)))? {
        let Kind::Rush(range) = skill.kind else { continue };
        // (One whose way is taken out of the turn's walk goes no farther than that.)
        let range = if skill.metres > 0.0 { range.min(movement) } else { range };
        let within: Vec<Foe> = foes.iter().filter(|e| e.seen && !e.asleep && (RUN_AT.0..=range).contains(&e.distance) && (e.at[1] - here[1]).abs() <= RUN_AT.1).cloned().collect();
        let Some(enemy) = tactics::target(&within, focus, &t.out_of_reach, range).filter(|enemy| does(skill, odds(player, who, skill, &enemy.name, false), i64::MAX, true) > price(&cost)) else {
            continue;
        };
        if !super::arts::footing(player, who, here, enemy.at)? {
            log_info!(LOG, "{who} does not run at {} with {}: there is no ground on the way", enemy.name, skill.spell);
            continue;
        }
        log_info!(LOG, "{who} runs at {} with {}", enemy.name, skill.spell);
        player.combat.foes.insert(enemy.name.clone());
        player.combat.last_target = Some(enemy.name.clone());
        player.combat.strikes(player.state.round);
        t.flown += skill.metres.min(enemy.distance);
        cast(player, who, t, &skill.spell, &cost, &enemy.name)?;
        return Ok(Some(Step::Acted(format!("ran at {}", enemy.name))));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A blow with so much hurt beside the weapon's, laying something worth so much.
    fn skill(hurt: f64, weapon: f64, laid: f64) -> Move {
        Move {
            spell: "Target_Try".into(),
            kind: Kind::Blow,
            hurt,
            weapon,
            laid,
            own: 0.0,
            status: None,
            groups: String::new(),
            roll: Roll::Hand,
            sort: "Fire".into(),
            spared: 0.0,
            grows: false,
            asks: Vec::new(),
            needs: Vec::new(),
            choosy: false,
            apart: false,
            sculpted: false,
            cast: false,
            metres: 0.0,
        }
    }

    #[test]
    fn a_skill_does_no_more_than_its_enemy_has_left_and_lays_nothing_on_the_fallen() {
        let even = Odds { lands: LANDS, blow: 10.0, takes: 1.0 };
        assert_eq!(does(&skill(4.0, 1.0, 5.0), even, 100, true), LANDS * 19.0);
        assert_eq!(does(&skill(4.0, 1.0, 5.0), even, 100, false), LANDS * 14.0, "what is on it already is not laid again");
        assert_eq!(does(&skill(4.0, 1.0, 5.0), even, 6, true), LANDS * (6.0 + FALLS));
        assert_eq!(does(&skill(4.0, 1.0, 0.0), Odds { takes: 0.0, ..even }, 100, true), LANDS * 10.0, "one whom the fire in it does nothing to");
        assert_eq!(does(&Move { spared: 0.5, ..skill(20.0, 0.0, 0.0) }, Odds { lands: 0.5, ..even }, 100, true), 15.0, "half of it to one who saves");
    }

    #[test]
    fn a_slot_a_die_and_a_rest_have_their_price() {
        let free = Cost::action();
        assert_eq!(price(&free), 0.0);
        let dear = Cost { slot: Some(2), other: vec!["KiPoint".into()], cooldown: Cooldown::LongRest, ..Cost::action() };
        assert!(price(&dear) > 2.0 * PRICES.0);
    }

    #[test]
    fn whoever_is_called_stands_a_step_before_the_caller() {
        assert_eq!(before([0.0, 1.0, 0.0], [10.0, 5.0, 0.0]), [CALLED, 1.0, 0.0]);
        assert_eq!(before([0.0, 0.0, 0.0], [0.0, 0.0, 2.0]), [0.0, 0.0, 1.0], "no farther than half the way to one close by");
    }

    /// The skills of the game on this computer, each with what it is read as; printed for a look with `--nocapture`. Skipped where the game is not installed.
    #[test]
    fn the_game_s_own_skills_are_read() {
        let dir = crate::host::launch::default_game_dir();
        if !dir.exists() {
            return;
        }
        let spells = super::super::budget::spells(&dir);
        let statuses = stats::read(&dir, &STATUS_FILES);
        let found = |name: &str| read::read(&spells, &statuses, name);
        let mut told = 0;
        for name in spells.names() {
            let cost = |field: &str| spells.field(name, field).unwrap_or_default();
            println!("COST | {name} | {} | {} | {} | {}", cost("UseCosts"), cost("Cooldown"), if named(name) { "named" } else { "" }, cost("SpellFlags"));
            match found(name) {
                Ok(m) => {
                    told += 1;
                    println!(
                        "{:?} | {name} | hurt {:.1} weapon {} laid {:.1} own {:.1} {:?} roll {:?} {} asks {:?} needs {:?} metres {}",
                        m.kind, m.hurt, m.weapon, m.laid, m.own, m.status, m.roll, m.sort, m.asks, m.needs, m.metres
                    );
                }
                Err(why) => println!("LEFT | {name} | {why}"),
            }
        }
        assert!(told > 500, "{told} skills told");
        let kind = |name: &str| found(name).map(|m| m.kind);
        assert_eq!(kind("Target_InflictWounds"), Ok(Kind::Bolt(1.5)));
        assert_eq!(kind("Target_Topple"), Ok(Kind::Blow));
        assert_eq!(kind("Target_MAG_WeaponAction_MoonlightButterfly"), Ok(Kind::Blow), "a blow that leaves a swarm behind, no call");
        assert_eq!(kind("Shout_Blur"), Ok(Kind::Ready));
        assert!(matches!(kind("Target_ShieldOfFaith"), Ok(Kind::Lend(_))));
        assert!(matches!(kind("Zone_Thunderwave"), Ok(Kind::Line(..) | Kind::Cone(..))));
        assert!(matches!(kind("Zone_BreathWeapon_Acid"), Ok(Kind::Line(..) | Kind::Cone(..))), "a breath is no gift to oneself");
        assert!(matches!(kind("Target_Web"), Ok(Kind::Ball(_))));
        assert!(found("Projectile_MagicMissile").is_ok_and(|m| m.hurt == 10.5), "three darts");
        assert!(found("Target_PommelStrike").is_ok_and(|m| m.asks.is_empty()), "what only the game's own fighters are bound by is not asked");
        assert!(kind("Target_Counterspell").is_err() && kind("Target_GaseousForm").is_err() && kind("Shout_Hide_BonusAction").is_err());
    }
}
