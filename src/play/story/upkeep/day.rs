//! The spells that last until the next long rest, cast out of a fight by whoever knows them once the party is rested, as a player
//! casts them in the morning: an ally called from the planes (a deva who fights beside the party all day, for the one slot of the
//! sixth level), an aid for all who stand near its caster, a ward against death on the first to fall (the wizard).
//!
//! (Mage armour only for one who wears no armour and has slots to spare: the gear is chosen with it in mind. No heroes' feast: it takes the
//! slot of the deva. Until 2026-12-16 the aid was cast from the lowest slot and nothing else at all: the party went into the
//! Farslayer's ambush with twelve of its cleric's sixteen slots, came out of it dead, and had used three.)

use std::time::{Duration, Instant};

use serde_json::json;

use super::super::gear;
use super::super::walkthrough::{Objective, GALE};
use super::LOG;
use crate::bridge::osi::{flat_distance, guid, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::budget::{dearest, payable, Cost};
use crate::play::{Player, Step};

/// Whom, or where, a day's spell is cast at.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Aim {
    /// its caster (it takes in all who stand near)
    Oneself,
    /// its caster, where it wears no armour and has the slots for it (`gear::wards_itself`)
    Unarmoured,
    /// one of the party, by touch (its caster itself where that one is not of the party)
    One(&'static str),
    /// a spot beside its caster (what is called appears there)
    Spot,
    /// its caster, for the weapon they hold: what it leaves is on that
    Blade,
}

/// A spell that lasts the day.
struct DaySpell {
    /// the spell
    spell: &'static str,
    /// the statuses it leaves on whom it is cast at, one for each level of slot (none: what it calls is written down instead)
    statuses: &'static [&'static str],
    /// the highest slot it is cast from
    slot: i64,
    /// whom or where it is cast at
    aim: Aim,
}

/// What an element laid on a weapon is called, one for each element.
const ELEMENTS: [&str; 5] = ["ELEMENTAL_WEAPON_ACID", "ELEMENTAL_WEAPON_COLD", "ELEMENTAL_WEAPON_FIRE", "ELEMENTAL_WEAPON_LIGHTNING", "ELEMENTAL_WEAPON_THUNDER"];

/// The day's spells, in the order they are cast in: the ally first, for the aid to take it in.
const DAY_SPELLS: [DaySpell; 10] = [
    // (A githyanki's knowledge of the astral plane, for nothing and till the next long rest: Persuasion, Deception, Intimidation and Performance are Lae'zel's trade for the day, who speaks for
    // the party with a Charisma of 8. "Improve chances", the user, 2026-12-27, of the rolls that bring the companions round to their tadpoles.)
    DaySpell { spell: "Shout_AstralKnowledge_Charisma", statuses: &["ASTRAL_KNOWLEDGE_CHARISMA"], slot: 0, aim: Aim::Oneself },
    DaySpell { spell: "Target_PlanarAlly_Deva", statuses: &[], slot: 6, aim: Aim::Spot },
    // (Called up by things worn or held, once between long rests and for nothing: the cambion of an infernal rapier, a raven.)
    DaySpell { spell: "Target_ORI_Wyll_SummonCambion", statuses: &[], slot: 0, aim: Aim::Spot },
    DaySpell { spell: "Target_MAG_FindFamiliar_Raven", statuses: &[], slot: 0, aim: Aim::Spot },
    // (An intellect devourer, which stays till it falls. Called up in the fight it took the whole of Lae'zel's first turn, three blows of 12, for a beast that strikes for 5, 2026-12-27.)
    DaySpell { spell: "Target_ConjureIntellectDevour", statuses: &[], slot: 0, aim: Aim::Spot },
    // (A fiend's own warlock halves one kind of hurt from the tenth level on, for nothing: the blades', which most of the enemies carry.)
    DaySpell { spell: "Target_Fiendish_Resilience_Slashing", statuses: &["FIENDISH_RESILIENCE_SLASHING"], slot: 0, aim: Aim::Oneself },
    DaySpell { spell: "Target_MageArmor", statuses: &["MAGE_ARMOR"], slot: 1, aim: Aim::Unarmoured },
    DaySpell { spell: "Shout_Aid", statuses: &["AID_5", "AID_4", "AID_3", "AID"], slot: 4, aim: Aim::Oneself },
    // (The Drakethroat Glaive's: a point to hit and a die of an element on every blow, for nothing.)
    DaySpell { spell: "Target_MAG_ElementalWeapon", statuses: &ELEMENTS, slot: 0, aim: Aim::Blade },
    DaySpell { spell: "Target_DeathWard", statuses: &["DEATH_WARD"], slot: 4, aim: Aim::One(GALE) },
];
/// What something worn gives back once between long rests, in the order it is used: the skill, the one of its things it is used up with (an amulet's choice of slots is one choice), and what it
/// gives back, with the level of a slot. (Shadowheart went without a slot into three fights with the amulet that makes one about her neck, 2026-12-26: "try to make full use of all equipment
/// skills", the user.)
const GIVES_BACK: [(&str, &str, &str, i64); 13] = [
    ("Shout_MAG_SpellSlotRestoration_6", "Shout_MAG_SpellSlotRestoration", "SpellSlot", 6),
    ("Shout_MAG_SpellSlotRestoration_5", "Shout_MAG_SpellSlotRestoration", "SpellSlot", 5),
    ("Shout_MAG_SpellSlotRestoration_4", "Shout_MAG_SpellSlotRestoration", "SpellSlot", 4),
    ("Shout_MAG_SpellSlotRestoration_3", "Shout_MAG_SpellSlotRestoration", "SpellSlot", 3),
    ("Shout_MAG_SpellSlotRestoration_2", "Shout_MAG_SpellSlotRestoration", "SpellSlot", 2),
    ("Shout_MAG_SpellSlotRestoration_1", "Shout_MAG_SpellSlotRestoration", "SpellSlot", 1),
    ("Shout_MAG_SpellSlotRestoration_PearlOfPower_3", "Shout_MAG_SpellSlotRestoration_PearlOfPower", "SpellSlot", 3),
    ("Shout_MAG_SpellSlotRestoration_PearlOfPower_2", "Shout_MAG_SpellSlotRestoration_PearlOfPower", "SpellSlot", 2),
    ("Shout_MAG_SpellSlotRestoration_PearlOfPower_1", "Shout_MAG_SpellSlotRestoration_PearlOfPower", "SpellSlot", 1),
    ("Shout_MAG_Monk_Restore_Ki", "Shout_MAG_Monk_Restore_Ki", "KiPoint", 0),
    ("Shout_MAG_Monk_Restore_Ki_Lesser", "Shout_MAG_Monk_Restore_Ki_Lesser", "KiPoint", 0),
    ("Shout_MAG_Restore_BardicInspiration", "Shout_MAG_Restore_BardicInspiration", "BardicInspiration", 0),
    ("Shout_MAG_Restore_ChannelDivinity", "Shout_MAG_Restore_ChannelDivinity", "ChannelOath", 0),
];
/// What a caster has its own spent slots back by, once it is spelt out with the slot's level, and the points that pays for it: as many as the level.
const RECOVERS: [(&str, &str); 2] = [("Shout_ArcaneRecovery", "ArcaneRecoveryPoint"), ("Shout_NaturalRecovery", "NaturalRecoveryPoint")];
/// The highest level of a slot recovered so.
const RECOVERED: u32 = 5;
/// How often the party is looked at for the day's spells.
const EVERY: Duration = Duration::from_secs(30);
/// How long a day's spell is given to take hold before it is looked whether it did.
const TAKES: Duration = Duration::from_secs(4);
/// How far from its caller what is called appears, in metres, and how many spots about the caller are tried.
const CALLED: (f64, u32) = (3.0, 8);
/// Where no helper is called: a camp, a prison's cell and the like are no place for a deva.
const NOT_THERE: [&str; 2] = ["Camp", "CAMP"];

/// A day's spell just cast, until it is seen to have taken hold.
#[derive(Debug, Clone)]
pub(super) struct DayCast {
    /// who cast it
    caster: String,
    /// the spell
    spell: &'static str,
    /// the statuses one of which it leaves, and on whom
    left: (&'static [&'static str], String),
    /// what was written down for it
    paid: Cost,
    /// what was ordered (the spell, or the same from a higher slot), and the newest event then
    order: (String, i64),
}

/// The day's spells as they are cast.
#[derive(Debug, Clone, Default)]
pub(super) struct DayCasts {
    /// the one just cast, until it is seen to have taken hold
    last: Option<DayCast>,
    /// the hard fight the host stands before till all of them are, and since when
    before: Option<(&'static str, Instant)>,
}

/// How long a day's spell is given to take hold before it is looked whether it did, in the game's time, and its bounds (seconds).
const TAKES_GAME: (f64, f64, f64) = (6.0, 1.5, 4.0);
/// How near the leader of a hard fight the host stands till the party is ready for it, in metres.
const READY_FROM: f64 = 45.0;
/// For how long it does so at the most, in the game's time, and its bounds (seconds).
const READY_GAME: (f64, f64, f64) = (70.0, 20.0, 40.0);

/// How long a day's spell is given at the pace the game runs at.
fn takes(player: &Player) -> Duration {
    super::super::at_speed(player, TAKES_GAME)
}

/// Whether the party has not been looked at for the day's spells since it last rested.
fn unlooked(player: &Player) -> bool {
    let upkeep = &player.story.upkeep;
    upkeep.day_spells.is_none_or(|looked| upkeep.last_rest.is_some_and(|rested| rested > looked))
}

/// Has the host stand before the hard fight the step `o` leads into till the day's spells are cast ([`day_spells`]) and the packs seen to for it (`combat::kit::days`): the step, or None once all
/// is done, or has been given long enough. (Ten seconds after the camp's night the party was in Viconia's hall, one spell of nine cast: no deva, no aid, and won with every one of the four near
/// death, 2026-12-31. "Battle looks difficult", the user.)
pub(in crate::play::story) fn readying(player: &mut Player, host: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    if !o.rested || player.travel.solo || player.state.in_combat() || player.state.in_dialog() || player.state.in_camp(host) {
        return Ok(None);
    }
    let Some(leader) = super::super::target(&o.goal) else { return Ok(None) };
    if player.bridge.distance(host, leader)?.is_none_or(|d| d > READY_FROM) || player.bridge.is("IsDead", leader)? {
        return Ok(None);
    }
    let rested = player.story.upkeep.last_rest;
    if player.story.upkeep.day_cast.last.is_none() && !unlooked(player) && crate::play::pack::readied(player, o.name, rested) {
        return Ok(None);
    }
    let since = match player.story.upkeep.day_cast.before {
        Some((name, since)) if name == o.name && rested.is_none_or(|rested| rested < since) => since,
        _ => {
            log_info!(LOG, "{}: a hard fight ahead: the party makes itself ready first", o.name);
            player.story.upkeep.day_cast.before = Some((o.name, Instant::now()));
            crate::play::pack::look_now(player);
            Instant::now()
        }
    };
    if since.elapsed() > super::super::at_speed(player, READY_GAME) {
        return Ok(None);
    }
    // (A walk under way goes on into the fight itself: it is ended here.)
    if player.travel.walk.take().is_some() {
        if let Some(here) = player.bridge.position(host)? {
            super::super::travel::walk_to(player, host, here, "bg3bot_walk")?;
        }
        player.story.last_order = None;
    }
    Ok(Some(Step::Waited(format!("{}: making ready for the fight", o.name))))
}

/// Whether `who` bears one of `statuses`.
fn bears(player: &Player, who: &str, statuses: &[&str]) -> Result<bool, BridgeError> {
    for status in statuses {
        if player.bridge.has_status(who, status)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether `spell` calls up a helper for nothing that stays for the day: it is called before the fights, and takes nobody's blows in one.
pub(crate) fn helper(spell: &str) -> bool {
    DAY_SPELLS.iter().any(|day| day.spell == spell && day.slot == 0 && day.aim == Aim::Spot)
}

/// What a helper called for the day is written down under, until the next long rest.
fn called(spell: &str) -> String {
    format!("day:{spell}")
}

/// A spot beside `who`, standing at `here`, for what it calls to appear at.
fn spot(player: &Player, who: &str, here: Pos) -> Result<Option<Pos>, BridgeError> {
    for way in 0..CALLED.1 {
        let angle = f64::from(way) * std::f64::consts::TAU / f64::from(CALLED.1);
        let toward = [here[0] + CALLED.0 * angle.cos(), here[1], here[2] + CALLED.0 * angle.sin()];
        if let Some(at) = player.bridge.valid_position(toward, 1.0, who)?.filter(|p| (p[1] - here[1]).abs() < 1.5 && flat_distance(*p, here) > 1.0) {
            return Ok(Some(at));
        }
    }
    Ok(None)
}

/// Casts the next of the day's spells that a party member knows, that is lacking, and that there is a slot for (written down as in
/// a fight); the step, or None when there is none to cast now. A spell that did not take hold (its caster was walking, or the game
/// refused it) costs nothing after all, and is left for this run.
pub(super) fn day_spells(player: &mut Player) -> Result<Option<Step>, BridgeError> {
    // (Looked at at once after a rest, which ends what was cast the day before.)
    if player.story.upkeep.day_spells.is_some_and(|t| t.elapsed() < EVERY) && !unlooked(player) {
        return Ok(None);
    }
    player.story.upkeep.day_spells = Some(Instant::now());
    if let Some(cast) = player.story.upkeep.day_cast.last.take() {
        if !cast.left.0.is_empty() && !bears(player, &cast.left.1, cast.left.0)? {
            // (Once more in a while: a fight's end or a scene cuts a casting short, and Gale went into the third act without his ward for the whole run, 2026-12-29.)
            let again = player.story.upkeep.day_refused.insert((format!("{} once", cast.caster), cast.spell));
            // (A spell the game did cast is spent, though a scene ended it a moment later.)
            let spent = player.state.has_cast(&cast.caster, cast.order.1, &cast.order.0);
            log_info!(
                LOG,
                "{}'s {} did not take hold: its cost is {}, and it is {}",
                cast.caster,
                cast.spell,
                if spent { "spent" } else { "given back" },
                if again { "cast once more" } else { "left be" }
            );
            if !spent {
                player.combat.ledger.refund(&cast.caster, &cast.paid, cast.spell);
            }
            if !again {
                player.story.upkeep.day_refused.insert((cast.caster, cast.spell));
            }
        }
    }
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    let members = super::super::party(player)?;
    let in_camp = player.state.level.as_ref().is_some_and(|l| NOT_THERE.iter().any(|w| l.contains(w)));
    for day in &DAY_SPELLS {
        let cost = player.combat.costs.of(day.spell);
        for member in &members {
            let refused = player.story.upkeep.day_refused.contains(&(member.clone(), day.spell));
            if refused || (day.aim == Aim::Spot && in_camp) || player.combat.ledger.spent(member, &called(day.spell)) > 0 || !player.bridge.has_spell(member, day.spell)? {
                continue;
            }
            let target = match day.aim {
                Aim::One(one) => members.iter().find(|m| guid(m) == guid(one)).unwrap_or(member).clone(),
                _ => member.clone(),
            };
            let bearer = match day.aim {
                Aim::Blade => match gear::in_hand(player, member)? {
                    Some(blade) => blade,
                    None => continue,
                },
                _ => target.clone(),
            };
            if bears(player, &bearer, day.statuses)? || day.aim == Aim::Unarmoured && !(gear::wards_itself(player, member)? && gear::unarmoured(player, member)?) {
                continue;
            }
            let Some(paid) = payable(player, member, day.spell, &cost, 0.0)?.filter(|paid| paid.slot.is_none_or(|slot| slot <= day.slot)) else { continue };
            let paid = dearest(player, member, &paid, day.slot)?;
            let order = player.combat.costs.ordered(day.spell, paid.slot);
            if day.aim == Aim::Spot {
                let Some(here) = player.bridge.position(member)? else { continue };
                let Some(at) = spot(player, member, here)? else { continue };
                player.bridge.call("UseSpellAtPosition", &[json!(member), json!(order), json!(at[0]), json!(at[1]), json!(at[2]), json!(0)])?;
                player.combat.ledger.spent.entry(guid(member).to_string()).or_default().insert(called(day.spell), 1);
            } else {
                player.bridge.use_spell(member, &order, &target)?;
            }
            log_info!(LOG, "{member} casts {order} for the day{}", if target == *member { String::new() } else { format!(", on {target}") });
            player.combat.ledger.charge(member, &paid, day.spell);
            player.story.upkeep.day_cast.last = Some(DayCast { caster: member.clone(), spell: day.spell, left: (day.statuses, bearer), paid, order: (order, player.state.cursor) });
            // (Looked at again soon: whether it took hold, and the next of the day's spells.)
            player.story.upkeep.day_spells = Some(Instant::now() - EVERY + takes(player));
            return Ok(Some(Step::Acted(format!("cast {} for the day", day.spell))));
        }
    }
    if let Some(step) = recover(player, &members)? {
        return Ok(Some(step));
    }
    give_back(player, &members)
}

/// Has a wizard or a druid of the land among `members` recover a slot they spent, for the points a long rest gives for it ([`RECOVERS`]), the highest first: the step, or None. The game lets it be
/// done out of a fight alone. (Gale never once used it, and went from fight to fight with a slot or two, 2026-12-27.)
fn recover(player: &mut Player, members: &[String]) -> Result<Option<Step>, BridgeError> {
    for member in members {
        for (kind, points) in RECOVERS {
            if !player.bridge.has_spell(member, kind)? {
                continue;
            }
            let has = player.bridge.resource(member, points, 0)?.unwrap_or(0.0) - f64::from(player.combat.ledger.spent(member, points));
            for level in (1..=RECOVERED).rev().filter(|level| f64::from(*level) <= has) {
                let (spell, slot) = (format!("{kind}_{level}"), Cost { slot: Some(i64::from(level)), ..Cost::default() });
                // (The game tells of the first level's alone as known, and casts the others all the same, as it does a spell from a higher slot: three points went on three slots of the first
                // level, or on none, and Gale into the next fight without his fireball, 2026-12-29.)
                if !player.combat.ledger.owes(member, &slot) {
                    continue;
                }
                player.bridge.use_spell(member, &spell, member)?;
                player.combat.ledger.refund(member, &slot, &spell);
                player.combat.ledger.charge(member, &Cost { other: vec![points.to_string(); level as usize], ..Cost::default() }, &spell);
                log_info!(LOG, "{member} recovers a spell slot of level {level} ({:.0} {points} left)", has - f64::from(level));
                player.story.upkeep.day_spells = Some(Instant::now() - EVERY + takes(player));
                return Ok(Some(Step::Acted("recovered a spell slot".into())));
            }
        }
    }
    Ok(None)
}

/// A fighter's own breath: some hit points back, once between two rests, the short one too.
const BREATH: &str = "Shout_SecondWind";
/// How much of its hit points one lacks at least to draw it before a rest.
const SHORT_OF: f64 = 0.1;

/// What a rest gives back and the party has not used yet, used before that rest (a `long` one or a short) is asked for: a fighter's breath ([`BREATH`]), and before a short one a wizard's slots (see [`recover`]).
/// The step, or None once nothing of it is left. ("every class got their own unique replenishable resources make sure they are fully utilised", the user, 2026-12-29: Lae'zel went to every rest at
/// half her hit points with her breath undrawn, Gale to every night with his points whole.)
pub(super) fn before_a_rest(player: &mut Player, long: bool) -> Result<Option<Step>, BridgeError> {
    let paced = TAKES.div_f64(2.0 * player.speed.max(1.0));
    if player.story.upkeep.breathed.is_some_and(|t| t.elapsed() < paced) {
        return Ok(Some(Step::Waited("somebody draws breath before the rest".into())));
    }
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    let members = super::super::party(player)?;
    let cost = player.combat.costs.of(BREATH);
    for member in &members {
        let (Some(hp), Some(max)) = (player.bridge.hitpoints(member)?, player.bridge.max_hitpoints(member)?) else { continue };
        if hp <= 0 || (hp as f64) > (1.0 - SHORT_OF) * max as f64 || !player.bridge.has_spell(member, BREATH)? {
            continue;
        }
        let Some(paid) = payable(player, member, BREATH, &cost, 0.0)? else { continue };
        player.bridge.use_spell(member, BREATH, member)?;
        player.combat.ledger.charge(member, &paid, BREATH);
        player.story.upkeep.breathed = Some(Instant::now());
        log_info!(LOG, "{member} draws its second wind before the rest ({hp} of {max} hit points)");
        return Ok(Some(Step::Acted("drew its second wind".into())));
    }
    if long {
        return Ok(None);
    }
    recover(player, &members)
}

/// Has one of `members` use what it wears to have a thing back that it spent ([`GIVES_BACK`]), out of a fight, where that takes no turn: the step, or None.
fn give_back(player: &mut Player, members: &[String]) -> Result<Option<Step>, BridgeError> {
    for member in members {
        for (spell, once, thing, level) in GIVES_BACK {
            let back = Cost { slot: (level > 0).then_some(level), other: if level > 0 { Vec::new() } else { vec![thing.to_string()] }, ..Cost::default() };
            if player.combat.ledger.spent(member, &called(once)) > 0 || !player.combat.ledger.owes(member, &back) || !player.bridge.has_spell(member, spell)? {
                continue;
            }
            player.bridge.use_spell(member, spell, member)?;
            player.combat.ledger.refund(member, &back, spell);
            player.combat.ledger.spent.entry(guid(member).to_string()).or_default().insert(called(once), 1);
            log_info!(LOG, "{member} uses {spell}, of what it wears: a {thing}{} is back", if level > 0 { format!(" of level {level}") } else { String::new() });
            player.story.upkeep.day_spells = Some(Instant::now() - EVERY + takes(player));
            return Ok(Some(Step::Acted("had something back of what it wears".into())));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ally_is_called_before_the_aid_takes_everybody_in() {
        let at = |spell: &str| DAY_SPELLS.iter().position(|d| d.spell == spell);
        assert!(at("Target_PlanarAlly_Deva") < at("Shout_Aid"));
        assert!(DAY_SPELLS.iter().all(|d| (d.aim == Aim::Spot) == d.statuses.is_empty()), "what is called leaves no status to look for");
    }

    #[test]
    fn what_comes_for_nothing_is_called_before_the_fights() {
        assert!(helper("Target_ConjureIntellectDevour") && helper("Target_MAG_FindFamiliar_Raven"));
        assert!(!helper("Target_PlanarAlly_Deva") && !helper("Target_ConjureElemental_Elemental_Fire") && !helper("Shout_AstralKnowledge_Charisma"), "a slot's helper is called where it is needed");
    }
}
