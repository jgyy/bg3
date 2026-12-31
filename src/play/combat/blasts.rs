//! The spells that hurt more than one enemy at a throw: which of them does the most against those who stand there, and whom it is
//! aimed at.
//!
//! Each has its shape in the game's data (a ball about the one aimed at, a line or a cone from the caster, a bolt that leaps on from
//! one to others), what it does, and the slot it takes; from a higher slot it does more. What one is worth is what it takes off all
//! it catches (never more than they have left, three quarters of it on the whole: half the enemies save for half), less a little for
//! its slot. The fireball was the only one the party ever threw, and the wizard threw it at nobody who stood within five metres of a
//! friend, although an evoker's spells leave his friends whole (`SculptSpells`): against the eighteen guards of the Counting House
//! he did 353 of the party's 792, most of it in two turns, with a chain lightning and a cone of cold never cast (2026-12-16;
//! bg3.wiki/wiki/Chain_Lightning, /Cone_of_Cold, /Sculpt_Spells).

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::budget::{Cooldown, Cost};
use super::tactics::{self, Foe, MELEE_HEIGHT, SPELL_RANGE};
use super::{can_cast, Turn};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::{story, Player};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.combat");

/// What a spell's hurt covers, in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Shape {
    /// everybody within so far of the one aimed at
    Ball(f64),
    /// everybody within so far of the one who casts
    Around(f64),
    /// everybody on a line from the caster towards the one aimed at: how long, how wide
    Line(f64, f64),
    /// everybody in a cone from the caster towards the one aimed at: how long, how many degrees across
    Cone(f64, f64),
    /// the one aimed at, then so many other enemies within so far of it (it leaps to enemies alone)
    Chain(usize, f64),
}

/// A spell that hurts more than one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Blast {
    /// the spell
    spell: &'static str,
    /// what it covers
    shape: Shape,
    /// the level of the slot it takes at least
    level: i64,
    /// what it does to each on the average, where the saving throw fails
    hurt: f64,
    /// how much more for each level its slot is higher
    more: f64,
    /// whether an evoker's friends are left whole by it
    sculpted: bool,
    /// what else it does to each it lands on, in hit points' worth: a turn lost, a step not taken
    daze: f64,
    /// whether it harms enemies alone, whoever throws it (a power of the tadpole's, no spell)
    choosy: bool,
    /// whether it lies on the ground for turns: none of the party's own is to stand near, not only out of it
    apart: bool,
}

/// A spell of a wizard's or a cleric's: the usual one, which hurts whoever stands in it.
const SPELL: Blast = Blast { spell: "", shape: Shape::Ball(0.0), level: 0, hurt: 0.0, more: 0.0, sculpted: true, daze: 0.0, choosy: false, apart: false };

/// The spells, with the game's data for each (`Spell_Projectile.txt`, `Spell_Target.txt`, `Spell_Zone.txt`).
const BLASTS: [Blast; 12] = [
    // (The Emperor's own, once a short rest and at no slot.)
    Blast { spell: "Projectile_END_Emperor_ChainLightning", shape: Shape::Chain(3, 18.0), hurt: 45.0, ..SPELL },
    Blast { spell: "Projectile_ChainLightning", shape: Shape::Chain(3, 18.0), level: 6, hurt: 45.0, ..SPELL },
    Blast { spell: "Zone_ConeOfCold", shape: Shape::Cone(9.0, 60.0), level: 5, hurt: 36.0, more: 4.5, ..SPELL },
    Blast { spell: "Target_FlameStrike", shape: Shape::Ball(3.0), level: 5, hurt: 35.0, more: 3.5, ..SPELL },
    Blast { spell: "Target_IceStorm", shape: Shape::Ball(6.0), level: 4, hurt: 23.0, more: 4.5, sculpted: false, ..SPELL },
    Blast { spell: "Projectile_Fireball", shape: Shape::Ball(4.0), level: 3, hurt: 28.0, more: 3.5, ..SPELL },
    Blast { spell: "Zone_LightningBolt", shape: Shape::Line(30.0, 2.0), level: 3, hurt: 28.0, more: 3.5, ..SPELL },
    Blast { spell: "Target_Shatter", shape: Shape::Ball(3.0), level: 2, hurt: 13.5, more: 4.5, ..SPELL },
    // (The tadpole's: the mind blast stuns for a turn, the black hole draws them together and slows them, for the next blast.)
    Blast { spell: "Zone_TAD_MindBlast", shape: Shape::Cone(14.0, 60.0), hurt: 20.0, daze: 20.0, choosy: true, ..SPELL },
    // (The Emperor's own, once a short rest: he never threw it, 2026-12-22. Those it stuns are a mind flayer's to feed on: `arts::feast`.)
    Blast { spell: "Zone_END_Emperor_MindBlast", shape: Shape::Cone(12.0, 60.0), hurt: 23.0, daze: 20.0, choosy: true, ..SPELL },
    Blast { spell: "Target_TAD_BlackHole", shape: Shape::Ball(9.0), daze: 15.0, choosy: true, ..SPELL },
    // (The white dragonborn's breath, the Dark Urge's own, once a short rest and at no slot: 2d6, a die more from the sixth level and another from the eleventh.)
    Blast { spell: "Zone_BreathWeapon_Cold", shape: Shape::Cone(5.0, 60.0), hurt: 7.0, sculpted: false, ..SPELL },
];
/// The spells' names, for what a turn asks the game about (see [`tactics::known`]).
pub(super) const NAMES: [&str; 12] = [
    "Projectile_END_Emperor_ChainLightning",
    "Projectile_ChainLightning",
    "Zone_ConeOfCold",
    "Target_FlameStrike",
    "Target_IceStorm",
    "Projectile_Fireball",
    "Zone_LightningBolt",
    "Target_Shatter",
    "Zone_TAD_MindBlast",
    "Zone_END_Emperor_MindBlast",
    "Target_TAD_BlackHole",
    "Zone_BreathWeapon_Cold",
];
/// The passive of a wizard whose blasts leave his friends whole.
const SCULPTED: &str = "SculptSpells";
/// What share of a blast's hurt is done on the whole, and how often what else it does stays on, where the data tell nothing of it: half of those it catches save, for half.
const DONE: (f64, f64) = (0.75, 0.6);
/// How far from what stays on the ground (a web, a cloud) the party's own stand, in metres: the next steps are not to lead into it.
const APART: f64 = 5.0;
/// The level at which blows are worth so much (see [`BLOWS`]).
const BLOWS_AT: f64 = 12.0;
/// What a slot is worth for each of its levels, in hit points: so little that no slot is kept back, only the cheaper taken of two blasts that do the
/// same. (The party rests often: "just spam all replenishable resources", the user, 2026-12-23; the sorcerer had come out of the fight for Moonrise's gate
/// with every slot he had.)
const PRICE: f64 = 0.5;
/// How far one walks in a turn, about, in metres.
const WALK: f64 = 9.0;
/// What the blows of one who fights with a weapon are worth a turn, in hit points: a blast it throws in their place does more.
const BLOWS: f64 = 45.0;
/// What a cantrip or a shot is worth, in hit points, and one more with every level.
const CANTRIP: f64 = 5.0;
/// How much more than the plain blow one of the weapon's own that strikes several does at least.
const BLOW: f64 = 1.0;
/// How many hit points one enemy alone has at least to be worth a blast.
const ALONE: i64 = 15;
/// How many times what a blast does on the average one who is to come out of the fight alive has left for it to be thrown at them all the same: dice that all fall high come to less than twice
/// that. (Ethel's whole life is seventy-eight hit points; kept off any ground near her, the party threw nothing at her doubles about her in two lost fights, 2026-12-30.)
const OUTLIVES: f64 = 2.5;
/// How wide of a line's or a cone's edge one counts as caught still, in metres (a body is no point).
const BODY: f64 = 0.3;

impl Shape {
    /// Whether `at` lies in what is covered when somebody at `from` aims at `aim` (a chain covers nobody but those it leaps to).
    fn covers(self, from: Pos, aim: Pos, at: Pos, slack: f64) -> bool {
        match self {
            Shape::Ball(radius) => flat_distance(aim, at) <= radius + slack && (aim[1] - at[1]).abs() <= MELEE_HEIGHT,
            Shape::Around(radius) => flat_distance(from, at) <= radius + slack && (from[1] - at[1]).abs() <= MELEE_HEIGHT,
            Shape::Chain(..) => false,
            Shape::Line(length, width) => ahead(from, aim, at, slack).is_some_and(|(on, off)| on <= length + slack && off <= width / 2.0 + BODY + slack),
            Shape::Cone(length, degrees) => ahead(from, aim, at, slack).is_some_and(|(on, off)| on.hypot(off) <= length + slack && off <= on * (degrees / 2.0).to_radians().tan() + BODY + slack),
        }
    }

    /// Whether an enemy at `at` may be harmed when it is aimed at `aim` from `from`: within what it covers, or a chain's leap away.
    /// (Rolan, to be knocked out, was killed by the chain lightning thrown at his master's elementals, 2026-12-16.)
    fn touches(self, from: Pos, aim: Pos, at: Pos) -> bool {
        match self {
            Shape::Chain(_, leap) => flat_distance(aim, at) <= leap + tactics::CLEAR_OF_BLAST,
            _ => self.covers(from, aim, at, tactics::CLEAR_OF_BLAST),
        }
    }
}

/// How far along the way from `from` towards `aim` `at` lies, and how far off it; None behind the one who casts, or on another floor than the one who casts and the way there, by `slack` metres
/// more. (Up a stair what is thrown rises with it: a Harper three metres above Shadowheart was no one the Blood of Lathander's beam would touch, and died of it in Moonrise's hall. The Harpers'
/// quartermaster took it for murder, turned on the party, and three saves were loaded, 2026-12-31.)
fn ahead(from: Pos, aim: Pos, at: Pos, slack: f64) -> Option<(f64, f64)> {
    let (east, north) = (aim[0] - from[0], aim[2] - from[2]);
    let long = east.hypot(north);
    let (e, n) = (at[0] - from[0], at[2] - from[2]);
    if long < 0.1 {
        return None;
    }
    let on = (e * east + n * north) / long;
    let there = from[1] + (aim[1] - from[1]) * on / long;
    let level = (at[1] - from[1]).abs().min((at[1] - there).abs()) <= MELEE_HEIGHT + slack;
    (on > 0.0 && level).then(|| (on, (e * north - n * east).abs() / long))
}

/// What an enemy caught takes of a blast's hurt on the whole, and how often what else it does stays on it (see [`super::moves::share`]).
type Share<'a> = dyn Fn(&Foe) -> (f64, f64) + 'a;

impl Blast {
    /// One read from the game's data (see `super::moves`): its shape, what it does to each, what it lays on each, whether it spares the party's own and an evoker's friends, and whether it stays on the ground.
    pub(super) fn of(spell: &'static str, shape: Shape, hurt: f64, daze: f64, (choosy, sculpted): (bool, bool), apart: bool) -> Blast {
        Blast { spell, shape, hurt, daze, choosy, sculpted, apart, ..SPELL }
    }

    /// Those of `foes` it catches thrown at `aim` from `from`.
    fn catches<'a>(&self, from: Pos, aim: &'a Foe, foes: &'a [Foe]) -> Vec<&'a Foe> {
        // (One proof against it is as good as not there.)
        let harmed = |f: &&Foe| super::arts::harms(self.spell, &f.name, foes);
        if let Shape::Chain(others, leap) = self.shape {
            let mut near: Vec<&Foe> = foes.iter().filter(|f| f.name != aim.name && flat_distance(f.at, aim.at) <= leap).filter(harmed).collect();
            // (Whom it leaps to is the game's to choose: those who stand nearest are taken to be.)
            near.sort_by(|a, b| flat_distance(a.at, aim.at).total_cmp(&flat_distance(b.at, aim.at)));
            return std::iter::once(aim).filter(harmed).chain(near.into_iter().take(others)).collect();
        }
        foes.iter().filter(|f| self.shape.covers(from, aim.at, f.at, 0.0)).filter(harmed).collect()
    }

    /// What it does to each on the average, cast from a slot of level `slot`, where nothing lessens it.
    fn each(&self, slot: i64) -> f64 {
        self.hurt + self.more * (slot - self.level).max(0) as f64
    }

    /// What it takes off `caught` cast from a slot of level `slot`, each taking its `share` of the hurt and of what else is done.
    fn takes(&self, caught: &[&Foe], slot: i64, share: &Share) -> f64 {
        let each = self.each(slot);
        caught.iter().map(|f| (share(f), f)).map(|((hurt, lands), f)| (each * hurt).min(f.hp as f64) + self.daze * lands).sum()
    }

    /// How far off it is aimed from at most.
    fn range(&self) -> f64 {
        match self.shape {
            Shape::Cone(length, _) | Shape::Around(length) => length,
            _ => SPELL_RANGE,
        }
    }
}

/// Whom `blast` is worth throwing at from `from`, out of a slot of level `slot`, with what that comes to: each enemy in sight and in
/// range where it catches two or more, or one with life enough.
fn aims<'a>(blast: &Blast, from: Pos, foes: &'a [Foe], slot: i64, share: &Share) -> Vec<(f64, &'a Foe)> {
    foes.iter()
        .filter(|f| f.seen && !f.asleep && f.distance <= blast.range())
        .filter_map(|aim| {
            let caught = blast.catches(from, aim, foes);
            let enough = caught.len() >= 2 || caught.iter().any(|f| f.hp >= ALONE);
            enough.then(|| (blast.takes(&caught, slot, share) - PRICE * slot as f64, aim))
        })
        .collect()
}

/// One way to throw one: what it comes to, whom it is aimed at, which it is and what it costs.
type Throw<'a> = (f64, &'a Foe, Blast, Cost);

/// Something out of a pack that bursts over an area: a scroll, a grenade.
#[derive(Debug, Clone)]
pub(super) struct Packed {
    /// what it is made from
    pub(super) template: &'static str,
    /// the spell it bursts into
    pub(super) spell: &'static str,
    /// what it costs, with how far off it is thrown at most
    pub(super) cost: Cost,
    /// how many enemies it catches at least
    pub(super) crowd: usize,
    /// those of the enemies it does anything to
    pub(super) fit: Vec<Foe>,
}

/// What `foe` takes of `blast`'s hurt from `who`, and how often what else it does stays on it: nothing where the ground it lays lies there already.
fn taken(player: &Player, who: &str, blast: &Blast, foe: &Foe) -> (f64, f64) {
    let (hurt, lands) = super::moves::share(player, who, blast.spell, foe).unwrap_or(DONE);
    (hurt, if blast.apart && player.combat.laid.covers(foe.at) { 0.0 } else { lands })
}

/// What the blows of `who`'s action are worth beside a blast thrown in their place, in hit points.
fn blows(player: &Player, who: &str) -> Result<f64, BridgeError> {
    Ok(BLOWS * (player.bridge.level(who)?.unwrap_or(1) as f64 / BLOWS_AT).min(1.0))
}

/// Whether `who` fights with a weapon and has an enemy within its reach this turn.
fn at_blows(who: &str, foes: &[Foe]) -> bool {
    !tactics::caster(who) && foes.iter().any(|e| e.seen && !e.asleep && e.distance <= WALK + tactics::MELEE_REACH)
}

/// What `who`'s action comes to without its pack: the best blast it can pay for, or its blows, or a cantrip.
pub(super) fn own(player: &Player, who: &str, t: &Turn, foes: &[Foe]) -> Result<f64, BridgeError> {
    let plain = if at_blows(who, foes) { blows(player, who)? } else { CANTRIP + player.bridge.level(who)?.unwrap_or(1) as f64 };
    Ok(best(player, who, t, foes)?.map_or(plain, |(worth, ..)| worth.max(plain)))
}

/// The burst out of `who`'s pack, of those `held`, that does the most now: what it comes to, which of them it is and whom it is aimed at. None where it would catch one of the party's own or
/// somebody who stands by.
pub(super) fn packed(player: &Player, who: &str, foes: &[Foe], held: &[Packed]) -> Result<Option<(f64, usize, String)>, BridgeError> {
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    let mut found: Vec<Throw> = Vec::new();
    for thing in held {
        let Some(blast) = super::moves::area(player, who, thing.spell) else { continue };
        let far = thing.cost.range.unwrap_or(SPELL_RANGE);
        let thrown = aims(&blast, from, &thing.fit, 0, &|f| taken(player, who, &blast, f)).into_iter();
        let thrown = thrown.filter(|(worth, aim)| *worth > 0.0 && aim.distance <= far && blast.catches(from, aim, &thing.fit).len() >= thing.crowd);
        found.extend(thrown.map(|(worth, aim)| (worth, aim, blast, thing.cost.clone())));
    }
    let thrown = clearest(player, who, from, foes, found)?;
    Ok(thrown.and_then(|(worth, aim, blast, _)| Some((worth, held.iter().position(|thing| thing.spell == blast.spell)?, aim.name.clone()))))
}

/// Of the throws `found` from `from`, the one that comes to the most and catches nobody it is not to: neither one of the party's own nor somebody who stands by, but for what an evoker's art
/// leaves whole.
fn clearest<'a>(player: &Player, who: &str, from: Pos, foes: &[Foe], mut found: Vec<Throw<'a>>) -> Result<Option<Throw<'a>>, BridgeError> {
    if found.is_empty() {
        return Ok(None);
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let art = player.bridge.has_passive(who, SCULPTED)?;
    let others = tactics::bystanders(player, who, foes, false)?;
    let everybody = tactics::bystanders(player, who, foes, true)?;
    let clear = |aim: &Foe, blast: &Blast, slot: i64| {
        let falls = |life: i64| life as f64 <= OUTLIVES * blast.each(slot);
        if player.combat.spared.iter().any(|(at, life)| falls(*life) && blast.shape.touches(from, aim.at, *at)) {
            return false;
        }
        if blast.choosy {
            return true;
        }
        let kept = if art && blast.sculpted { &others } else { &everybody };
        !kept.iter().any(|at| blast.shape.covers(from, aim.at, *at, if blast.apart { APART } else { tactics::CLEAR_OF_BLAST }))
    };
    Ok(found.into_iter().find(|(_, aim, blast, cost)| clear(aim, blast, cost.slot.unwrap_or(blast.level))))
}

/// Every blast `who` can pay for now, thrown from `from` at each of `foes` it is worth throwing at.
fn throws<'a>(player: &Player, who: &str, t: &Turn, from: Pos, foes: &'a [Foe]) -> Result<Vec<Throw<'a>>, BridgeError> {
    let mut found: Vec<Throw> = Vec::new();
    for blast in &BLASTS {
        let Some(cost) = can_cast(player, who, t, blast.spell, 0.0)? else { continue };
        let slot = cost.slot.unwrap_or(blast.level);
        found.extend(aims(blast, from, foes, slot, &|f| taken(player, who, blast, f)).into_iter().map(|(worth, aim)| (worth, aim, *blast, cost.clone())));
    }
    // (And whatever else the caster knows that falls on more than one.)
    for (blast, cost) in super::moves::areas(player, who, t)? {
        found.extend(aims(&blast, from, foes, cost.slot.unwrap_or(0), &|f| taken(player, who, &blast, f)).into_iter().map(|(worth, aim)| (worth, aim, blast, cost.clone())));
    }
    // (One that all it catches are proof against is thrown at nobody.)
    found.retain(|(worth, ..)| *worth > 0.0);
    Ok(found)
}

/// A blast thrown at a spot, nobody aimed at by name.
pub(super) struct AtASpot {
    /// the spell
    pub(super) spell: &'static str,
    /// the spot (None: about whoever casts it)
    pub(super) at: Option<Pos>,
    /// what it costs
    pub(super) cost: Cost,
}

/// The blast `who` throws from `from` where the enemies `there` stand or were last seen. (A bolt that leaps wants somebody to be aimed at.)
pub(super) fn at_a_spot(player: &Player, who: &str, t: &Turn, from: Pos, there: &[Foe]) -> Result<Option<AtASpot>, BridgeError> {
    if player.state.level.as_deref() == Some(super::arts::THRONE) {
        return Ok(None);
    }
    let mut found = throws(player, who, t, from, there)?;
    found.retain(|(_, _, blast, _)| !matches!(blast.shape, Shape::Chain(..)) && blast.hurt > 0.0);
    let thrown = clearest(player, who, from, there, found)?;
    Ok(thrown.map(|(_, aim, blast, cost)| AtASpot { spell: blast.spell, at: (!matches!(blast.shape, Shape::Around(_))).then_some(aim.at), cost }))
}

/// The blast `who` does the most with now, if one is worth its slot: what it comes to, the spell, whom it is aimed at, and what it costs. None is
/// thrown where it would catch one of the party's own or somebody who stands by, but for what an evoker's art leaves whole.
pub(super) fn best(player: &Player, who: &str, t: &Turn, foes: &[Foe]) -> Result<Option<(f64, &'static str, String, Cost)>, BridgeError> {
    // (In the Iron Throne a blast shuts the doors of the tunnel it is in, and its captives run about among the guards.)
    if player.state.level.as_deref() == Some(super::arts::THRONE) {
        return Ok(None);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    let mut found = throws(player, who, t, from, foes)?;
    // (One with an enemy within its weapon's reach this turn strikes it, unless the blast does more than its blows.)
    if at_blows(who, foes) {
        // (One of the weapon's own, a cleave, is a blow itself: it has only to do more than the plain one.)
        let whole = blows(player, who)?;
        let plain = foes.iter().filter(|e| e.seen && !e.asleep && e.distance <= WALK).map(|e| super::moves::plainly(player, who, e, false)).fold(0.0, f64::max);
        found.retain(|(worth, _, blast, cost)| *worth > if cost.slot.is_none() && blast.level == 0 && cost.cooldown == Cooldown::ShortRest { plain + BLOW } else { whole });
    }
    let thrown = clearest(player, who, from, foes, found)?;
    Ok(thrown.map(|(worth, aim, blast, cost)| (worth, blast.spell, if matches!(blast.shape, Shape::Around(_)) { who.to_string() } else { aim.name.clone() }, cost)))
}

/// How long after it is ordered a burst that has not been seen to land is waited for, in the game's time.
const IN_THE_AIR: Duration = Duration::from_secs(5);
/// How many spots of the way of one on the walk are looked at.
const ALONG: usize = 8;

/// Whether `spell` hurts whoever stands in it, friend or enemy.
fn heedless(spell: &str) -> bool {
    BLASTS.iter().any(|b| b.spell == spell && !b.choosy) || super::moves::heedless(spell)
}

/// Whether one of the others whose turn runs with `who`'s has let go a burst that has not landed yet: nobody takes a step meanwhile. (Wyll's thunderwave was on its way when Lae'zel was
/// sent at the very mephit it was aimed at: it threw her off the ledge into the lava by the Ancient Forge, 26 m below, dead for good, 2026-12-25.)
pub(super) fn in_the_air(player: &Player, who: &str) -> bool {
    let mut others = player.combat.turn.iter().filter(|(member, _)| !same(member, who)).filter_map(|(_, turn)| turn.doing.as_ref());
    others.any(|doing| doing.since.elapsed() < super::paced(player, IN_THE_AIR) && doing.charged.as_ref().is_some_and(|(spell, _)| heedless(spell)))
}

/// Whether one of the others is on its way through what `spell`, let go by `who` at `target`, would cover: it is let go once they have come to a stand (see [`in_the_air`]).
pub(super) fn walked_through(player: &Player, who: &str, t: &Turn, spell: &str, target: &str, foes: &[Foe]) -> Result<bool, BridgeError> {
    if !heedless(spell) {
        return Ok(false);
    }
    let shape = match BLASTS.iter().find(|b| b.spell == spell) {
        Some(blast) => Some(blast.shape),
        None => super::moves::areas(player, who, t)?.into_iter().find(|(blast, _)| blast.spell == spell).map(|(blast, _)| blast.shape),
    };
    let (Some(shape), Some(from)) = (shape, player.bridge.position(who)?) else { return Ok(false) };
    let aim = foes.iter().find(|f| f.name == target).map_or(from, |f| f.at);
    for (member, turn) in player.combat.turn.iter().filter(|(member, _)| !same(member, who)) {
        let Some(goal) = turn.closing.as_ref().and_then(|walk| foes.iter().find(|f| f.name == walk.towards)) else { continue };
        let Some(at) = player.bridge.position(member)? else { continue };
        if along(at, goal.at).any(|spot| shape.covers(from, aim, spot, tactics::CLEAR_OF_BLAST)) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Spots along the line from `a` to `b`, both ends among them.
fn along(a: Pos, b: Pos) -> impl Iterator<Item = Pos> {
    (0..=ALONG).map(move |k| {
        let share = k as f64 / ALONG as f64;
        [a[0] + (b[0] - a[0]) * share, a[1] + (b[1] - a[1]) * share, a[2] + (b[2] - a[2]) * share]
    })
}

/// How often the party is looked at for spirit guardians out of a fight.
const CALLS_OFF_EVERY: Duration = Duration::from_secs(1);

/// Ends the spirit guardians still about anybody of the party with no fight on, as a player gives up a concentration: they burn whoever is no friend within
/// three metres of the cleric, a bystander, or one just knocked out. (The Stone Lord lay beaten and alive, Shadowheart walked up to him, and he was dead for
/// good; the save made as the fight was won had them burning still, and he died of them again, 2026-12-22.)
///
/// (Nobody is asked about before a host is known: on the splash screen and in the main menu no story answers, and the refusal ended every step of
/// a game just started before the "Press any key" on its screen was read, 2026-12-22.)
pub(crate) fn call_off(player: &mut Player) -> Result<(), BridgeError> {
    if player.story.host().is_none() || player.state.in_combat() || player.combat.called_off.is_some_and(|at| at.elapsed() < CALLS_OFF_EVERY) {
        return Ok(());
    }
    player.combat.called_off = Some(Instant::now());
    let burning: Vec<(String, &str)> = story::party(player)?.into_iter().flat_map(|member| tactics::GUARDED.map(|status| (member.clone(), status))).collect();
    let asks: Vec<Value> = burning.iter().map(|(member, status)| json!({ "query": "HasActiveStatus", "args": [member, status, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    for ((member, status), _) in burning.iter().zip(&answers).filter(|(_, a)| a.pointer("/args/2").and_then(Value::as_i64) == Some(1)) {
        log_info!(LOG, "no fight is on: {member} lets go of the guardians about it ({status})");
        player.bridge.call("RemoveStatus", &[json!(member), json!(status), json!(member)])?;
    }
    super::moves::rogue::comes_out(player)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy with these hit points standing at `at`, seen from the origin.
    fn foe(name: &str, hp: i64, at: Pos) -> Foe {
        Foe { name: name.into(), distance: flat_distance([0.0; 3], at), hp, seen: true, at, asleep: false, controller: false, level: 1, whole: 1, guard: 0 }
    }

    /// The blast of this name.
    fn blast(spell: &str) -> Blast {
        BLASTS.into_iter().find(|b| b.spell == spell).unwrap()
    }

    #[test]
    fn each_shape_covers_what_the_game_s_does() {
        let (from, aim) = ([0.0; 3], [8.0, 0.0, 0.0]);
        let ball = Shape::Ball(4.0);
        assert!(ball.covers(from, aim, [11.0, 0.0, 2.0], 0.0) && !ball.covers(from, aim, [13.0, 0.0, 0.0], 0.0));
        assert!(!ball.covers(from, aim, [8.0, 6.0, 0.0], 0.0), "on the floor above");
        let line = Shape::Line(30.0, 2.0);
        assert!(line.covers(from, aim, [25.0, 0.0, 1.0], 0.0), "beyond the one aimed at");
        assert!(!line.covers(from, aim, [25.0, 0.0, 3.0], 0.0) && !line.covers(from, aim, [-2.0, 0.0, 0.0], 0.0), "beside it, and behind");
        assert!(line.covers([0.0, 21.0, 0.0], [16.0, 26.0, 0.0], [12.0, 24.8, 0.0], 0.0), "a beam up a stair rises with it");
        assert!(!line.covers([0.0, 21.0, 0.0], [16.0, 21.0, 0.0], [12.0, 26.0, 0.0], 1.0), "on the gallery over it");
        assert!(Shape::Chain(3, 18.0).touches(from, aim, [20.0, 0.0, 0.0]) && !Shape::Chain(3, 18.0).touches(from, aim, [40.0, 0.0, 0.0]), "it leaps");
        let cone = Shape::Cone(9.0, 60.0);
        assert!(cone.covers(from, aim, [7.0, 0.0, 3.5], 0.0) && !cone.covers(from, aim, [3.0, 0.0, 4.0], 0.0) && !cone.covers(from, aim, [10.0, 0.0, 0.0], 0.0));
    }

    #[test]
    fn lightning_leaps_to_three_more_and_hurts_steel_twice() {
        let steel = |f: &Foe| if f.name.contains("DockWatchers") { (1.5, 0.6) } else { DONE };
        let foes = vec![
            foe("S_LOW_CountingHouse_DockWatchers_000", 206, [8.0, 0.0, 0.0]),
            foe("S_LOW_CountingHouse_Guard_04", 85, [10.0, 0.0, 0.0]),
            foe("S_LOW_CountingHouse_Guard_05", 85, [12.0, 0.0, 0.0]),
            foe("S_LOW_CountingHouse_Guard_06", 10, [13.0, 0.0, 0.0]),
            foe("S_LOW_CountingHouse_Guard_07", 85, [30.0, 0.0, 0.0]),
        ];
        let chain = blast("Projectile_ChainLightning");
        let caught = chain.catches([0.0; 3], &foes[0], &foes);
        assert_eq!(caught.len(), 4, "it and the three nearest to it");
        assert_eq!(chain.takes(&caught, 6, &steel), 67.5 + 33.75 + 33.75 + 10.0, "no more than is left of one");
    }

    #[test]
    fn no_slot_is_kept_back_but_for_the_all_but_dead() {
        let two = vec![foe("S_Guard_1", 60, [5.0, 0.0, 0.0]), foe("S_Guard_2", 60, [6.0, 0.0, 0.0])];
        assert_eq!(aims(&blast("Zone_ConeOfCold"), [0.0; 3], &two, 5, &|_| DONE).len(), 2, "two in a small fight");
        assert_eq!(aims(&blast("Projectile_Fireball"), [0.0; 3], &two, 3, &|_| DONE).len(), 2);
        let five: Vec<Foe> = (0..5).map(|k| foe(&format!("S_Guard_{k}"), 60, [5.0 + f64::from(k) / 2.0, 0.0, 0.0])).collect();
        let cone = aims(&blast("Zone_ConeOfCold"), [0.0; 3], &five, 5, &|_| DONE);
        assert!(cone.iter().any(|(worth, _)| *worth > aims(&blast("Projectile_Fireball"), [0.0; 3], &five, 3, &|_| DONE)[0].0), "five in the cone: the dearer does more");
        let lone = vec![foe("S_Rat", 12, [5.0, 0.0, 0.0])];
        assert!(aims(&blast("Projectile_Fireball"), [0.0; 3], &lone, 3, &|_| DONE).is_empty(), "a rat is worth none");
        let weak = vec![foe("S_Guard_1", 8, [5.0, 0.0, 0.0]), foe("S_Guard_2", 8, [6.0, 0.0, 0.0])];
        assert!(aims(&blast("Target_Shatter"), [0.0; 3], &weak, 2, &|_| DONE)[0].0 > aims(&blast("Projectile_Fireball"), [0.0; 3], &weak, 3, &|_| DONE)[0].0, "of two that do the same the cheaper");
    }

    #[test]
    fn a_walk_through_a_wave_s_way_is_seen_and_one_beside_it_is_not() {
        let (caster, mephit) = ([0.0; 3], [3.0, 0.0, 0.0]);
        let wave = Shape::Line(5.0, 5.0);
        let crossed = |a: Pos, b: Pos| along(a, b).any(|spot| wave.covers(caster, mephit, spot, tactics::CLEAR_OF_BLAST));
        assert!(crossed([-4.0, 0.0, 6.0], mephit), "up to the one it is aimed at");
        assert!(crossed([3.0, 0.0, 9.0], [3.0, 0.0, -9.0]), "right through it");
        assert!(!crossed([-4.0, 0.0, 6.0], [-4.0, 0.0, -6.0]), "behind the caster's back");
    }

    #[test]
    fn a_burst_that_spares_the_party_is_nothing_to_wait_for() {
        assert!(heedless("Projectile_Fireball") && !heedless("Zone_TAD_MindBlast") && !heedless("Target_Bless"));
    }

    #[test]
    fn every_blast_is_asked_about() {
        assert!(BLASTS.iter().zip(NAMES).all(|(b, name)| b.spell == name));
    }
}
