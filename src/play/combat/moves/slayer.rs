//! What Bhaal gives his own, and nobody else has: the Slayer's form and a word that kills.
//!
//! Both come with his gift in the temple (Act3_GEN_OrinsAbduction.txt, GLO_Origin_DarkUrge.txt; the form sooner, for one who did the father's bidding before). The data
//! say too little of them for [`super::read`]: the form is a status that turns its wearer into another creature, the word "kills" and names no harm. ("make sure dark urge
//! unique skills and etc are fully coded for battle", the user, 2026-12-24.)
//!
//! - The word (`Target_LOW_DarkUrge_PowerWordKill`): whoever has a hundred hit points or fewer is dead, no roll, no saving throw; for the action, and once in the whole
//!   campaign. It goes to a strong enemy of a hard fight.
//! - The form (`Shout_DarkUrge_Slayer`): for the bonus action, once a long rest. From the tenth level on it has 153 hit points of its own, over those of its wearer, who is back as it was
//!   when they are gone; strength 25; and three blows to an action. It casts no spells and takes no things in hand, talks to nobody, and so is worth taking on by a sorcerer
//!   that is hurt or has cast its slots, or before an enemy no spell fells, and is taken off as soon as the fight is over.
//!
//! In the form the turn is played here from end to end: a leap that throws down whoever stands where it lands (the bonus action), the blow that bleeds and heals, then slams.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::super::closing::LEAP_TAKES;
use super::super::{acting, arts, budget, can_cast, cast, kit, tactics, under_fire, walk_nearer, Foe, Turn, BESIDE, MELEE_REACH, TOO_FAR};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::story::walkthrough::{urge, Objective};
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.slayer");

/// The word that kills.
const WORD: &str = "Target_LOW_DarkUrge_PowerWordKill";
/// How far it reaches, in metres.
const WORD_REACH: f64 = 18.0;
/// The hit points of whom it is spent on, at the least and at the most (it kills nobody with more).
const WORD_FOR: (i64, i64) = (70, 100);
/// What takes the form on.
const FORM: &str = "Shout_DarkUrge_Slayer";
/// What takes it off.
const DISMISS: &str = "Shout_DarkUrge_Dismiss";
/// The powers of the wearer in its own shape, for a turn to ask which of them it knows.
pub(in crate::play::combat) const SPELLS: [&str; 2] = [WORD, FORM];

/// One of the two shapes the form has.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shape {
    /// the status its wearer has on
    status: &'static str,
    /// the leap onto an enemy: those about it fall
    leap: &'static str,
    /// the blow that sets an enemy bleeding, and heals the striker for three turns
    bleed: &'static str,
    /// what the striker has on while it is healed so
    healed: &'static str,
    /// the blow with its whole weight
    slam: &'static str,
    /// how many blows follow the action's own
    more: u32,
}

/// The form below the tenth level, and from it on (Status_POLYMORPHED.txt).
const SHAPES: [Shape; 2] = [
    Shape { status: "SLAYER_PLAYER", leap: "Projectile_TerrifyingLunge_Slayer", bleed: "Target_BloodBath_Slayer", healed: "VEINSPLITTER", slam: "Target_Slam_Slayer", more: 1 },
    Shape { status: "SLAYER_PLAYER_10", leap: "Projectile_TerrifyingLunge_Slayer_10", bleed: "Target_BloodBath_Slayer_10", healed: "VEINSPLITTER_10", slam: "Target_Slam_Slayer_10", more: 2 },
];
/// How far the leap goes in metres, somewhat short of what the strength gives it; what lies nearer than the first of the two is no leap.
const LEAP: (f64, f64) = (3.0, 9.0);
/// How far about its landing everybody is struck, the party's own too.
const LANDS_ON: f64 = 5.0;
/// The hit points a lone enemy has at the least to be leapt upon.
const LEAPT_ON: i64 = 30;

/// How near an enemy stands for the form to be taken on: it does nothing from afar.
const NEAR: f64 = 15.0;
/// The share of its hit points under which the wearer takes it on for the life it has.
const HURT: f64 = 0.55;
/// The share of its slots under which a sorcerer does more with claws.
const SPENT: f64 = 0.35;
/// The hit points of an enemy no spell fells: three slams a turn do.
const GREAT: i64 = 150;
/// The land of the last battle. (The way through it is one of things used, talks and a portal for each: nothing the form can do.)
const LAST_LAND: &str = "END_Main";

/// The shape the Dark Urge has on, and when it was last asked to take it off (None: its own shape).
static WORN: Mutex<Option<(Shape, Option<Instant>)>> = Mutex::new(None);
/// How long taking it off is given before it is asked for again.
const DISMISSED: Duration = Duration::from_secs(4);

/// The shape the Dark Urge has on, as last looked.
fn worn() -> Option<Shape> {
    WORN.lock().unwrap_or_else(PoisonError::into_inner).map(|(shape, _)| shape)
}

/// Whether the Dark Urge is the Slayer now: it casts nothing, and fights with its claws.
pub(crate) fn shaped() -> bool {
    worn().is_some()
}

/// The shape `who` has on, asked of the game now.
fn ask(player: &Player, who: &str) -> Result<Option<Shape>, BridgeError> {
    for shape in SHAPES {
        if player.bridge.has_status(who, shape.status)? {
            return Ok(Some(shape));
        }
    }
    Ok(None)
}

/// Finds out what `who` knows, for its turn: once, and again whenever the Dark Urge has changed its shape.
pub(in crate::play::combat) fn learn(player: &Player, who: &str, t: &mut Turn) -> Result<(), BridgeError> {
    let urge = urge::is(who);
    if urge {
        let shape = ask(player, who)?;
        if shape != worn() {
            log_info!(LOG, "{who} {}", if shape.is_some() { "is the Slayer now" } else { "is itself again" });
            *WORN.lock().unwrap_or_else(PoisonError::into_inner) = shape.map(|shape| (shape, None));
            (t.knows, t.blows) = (None, 0);
        }
    }
    if t.knows.is_none() {
        t.knows = Some(match worn().filter(|_| urge) {
            Some(shape) => vec![shape.leap, shape.bleed, shape.slam, "Shout_Dash"],
            None => tactics::known(player, who)?,
        });
    }
    Ok(())
}

/// Whether the form is worth taking on: an enemy near it, and its wearer hurt (`share` of its hit points left) among several or in a hard fight, or, in a hard one, short of
/// `slots` (the share it has left) or before an enemy no spell fells.
fn worth_it(share: f64, slots: f64, foes: &[Foe]) -> bool {
    let near = foes.iter().any(|e| e.seen && e.distance <= NEAR);
    let hard = kit::hard(foes);
    near && (share < HURT && (hard || foes.len() > 1) || hard && (slots < SPENT || foes.iter().any(|e| e.hp >= GREAT)))
}

/// Whom of `foes` the word is said to: the strongest it kills, in a hard fight. (Not a part of a greater thing, which dies with it alone.)
fn doomed(foes: &[Foe]) -> Option<&Foe> {
    let kills = |e: &&Foe| e.seen && e.distance <= WORD_REACH && (WORD_FOR.0..=WORD_FOR.1).contains(&e.hp) && !e.name.contains("HitProxy");
    foes.iter().filter(kills).max_by_key(|e| e.hp).filter(|_| kit::hard(foes))
}

/// The Dark Urge's turn, as far as it is played here: the word, the form taken on, and all of it in the form. None where the turn is played like anybody's; else the step, or
/// that nothing is to be done now.
pub(in crate::play::combat) fn turn(
    player: &mut Player,
    who: &str,
    t: &mut Turn,
    foes: &[Foe],
    focus: &[&str],
    movement: f64,
    objective: Option<&'static Objective>,
) -> Result<Option<Option<Step>>, BridgeError> {
    if !urge::is(who) {
        return Ok(None);
    }
    let struck = acting::to_shoot_at(foes, objective);
    let last = player.state.level.as_deref() == Some(LAST_LAND);
    let at_crown = last && objective.is_some_and(|o| !o.casts.is_empty());
    if let Some(shape) = worn() {
        // (The way into the brain's mind is open: it is gone through on one's own feet. Taking the form off costs nothing.)
        if last && !at_crown && t.blows == 0 {
            let mut worn = WORN.lock().unwrap_or_else(PoisonError::into_inner);
            let asked = worn.and_then(|(_, asked)| asked);
            if asked.is_some_and(|t| t.elapsed() < DISMISSED) {
                // (It takes a moment, in which nothing is clawed at: a leap onto the dragon was ordered in it, 2026-12-24.)
                return Ok(Some(None));
            }
            // (Asked for once and not done: the turn is fought in the form.)
            if asked.is_none() {
                *worn = Some((shape, Some(Instant::now())));
                drop(worn);
                log_info!(LOG, "{who} takes the Slayer's form off: there is a way to be gone through");
                player.bridge.use_spell_here(who, DISMISS, who)?;
                return Ok(Some(Some(Step::Acted("took the Slayer's form off".into()))));
            }
        }
        return claws(player, who, t, &struck, focus, movement, shape).map(Some);
    }
    // (Nobody is to be spared by one that kills with every blow.)
    if t.blows > 0 || struck.len() < foes.len() || objective.is_some_and(|o| !o.knock_out.is_empty()) {
        return Ok(None);
    }
    if let (Some(enemy), Some(cost)) = (doomed(&struck), can_cast(player, who, t, WORD, 0.0)?) {
        log_info!(LOG, "{who} says the word that kills to {} ({} hit points)", enemy.name, enemy.hp);
        aim(player, &enemy.name);
        cast(player, who, t, WORD, &cost, &enemy.name)?;
        return Ok(Some(Some(Step::Acted(format!("said the word that kills to {}", enemy.name)))));
    }
    // (In the last land only while others hold the crown: nothing is asked of the host's hands there, and the form is as much life again. The user's wish, 2026-12-24.)
    if last && !at_crown || !last && objective.is_some_and(|o| under_fire(o, foes, player.state.round, player.falls)) {
        return Ok(None);
    }
    let Some(cost) = can_cast(player, who, t, FORM, 0.0)? else { return Ok(None) };
    let share = tactics::health(player, who)?.unwrap_or(1.0);
    let (left, full) = budget::slots(player, who)?;
    let slots = if at_crown || full <= 0.0 { f64::from(u8::from(at_crown)) } else { left / full };
    if !worth_it(share, slots, &struck) || at_crown && share >= HURT {
        return Ok(None);
    }
    log_info!(LOG, "{who} takes on the Slayer's form ({:.0} % of its hit points, {left:.0} of {full:.0} slots left)", share * 100.0);
    cast(player, who, t, FORM, &cost, who)?;
    Ok(Some(Some(Step::Acted("took on the Slayer's form".into()))))
}

/// Writes down that the party strikes at `enemy`.
fn aim(player: &mut Player, enemy: &str) {
    player.combat.foes.insert(enemy.to_string());
    player.combat.last_target = Some(enemy.to_string());
    player.combat.strikes(player.state.round);
}

/// The turn of `who` in the form `shape`: the leap, the blows, and the walk to the next enemy between them.
fn claws(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], focus: &[&str], movement: f64, shape: Shape) -> Result<Option<Step>, BridgeError> {
    let whole = t.blows == 0;
    if whole {
        // (Three metres of the turn's walk go with it, as with any jump.)
        if let Some(cost) = can_cast(player, who, t, shape.leap, 0.0)?.filter(|_| movement >= LEAP_TAKES) {
            let onto = tactics::blast_at(player, who, foes, LANDS_ON, LEAP.1, Some(LEAPT_ON))?;
            if let Some(enemy) = foes.iter().find(|e| onto.as_ref() == Some(&e.name) && e.distance >= LEAP.0) {
                log_info!(LOG, "{who} leaps onto {} ({:.0} m off)", enemy.name, enemy.distance);
                aim(player, &enemy.name);
                cast(player, who, t, shape.leap, &cost, &enemy.name)?;
                t.flown += LEAP_TAKES;
                return Ok(Some(Step::Acted(format!("leapt onto {}", enemy.name))));
            }
        }
    }
    let here = player.bridge.position(who)?.unwrap_or_default();
    let ran = t.dashed && !std::mem::replace(&mut t.ran_on, t.dashed);
    let mut tries = foes.len();
    while let Some(enemy) = tactics::target(foes, focus, &t.out_of_reach, f64::MAX).filter(|_| tries > 0 && (t.actions > 0 || !whole || ran)) {
        tries -= 1;
        let there = tactics::in_reach(here, enemy);
        let step_up = there && enemy.distance > TOO_FAR && !t.stepped.contains(&enemy.name);
        if step_up {
            t.stepped.push(enemy.name.clone());
        }
        if (!there || step_up) && walk_nearer(player, who, t, &enemy.name, enemy.at, enemy.distance, BESIDE, movement)? {
            return Ok(Some(Step::Acted(format!("walked towards {}", enemy.name))));
        }
        if there && (t.actions > 0 || !whole) {
            let blow = if whole && !player.bridge.has_status(who, shape.healed)? { shape.bleed } else { shape.slam };
            let mut cost = player.combat.costs.of(blow);
            // (The blows after the first cost no action of their own.)
            cost.action = whole;
            log_info!(LOG, "{who} strikes {} with {blow} ({:.1} m off)", enemy.name, enemy.distance);
            aim(player, &enemy.name);
            let more = if whole { shape.more } else { t.blows - 1 };
            cast(player, who, t, blow, &cost, &enemy.name)?;
            t.blows = more;
            return Ok(Some(Step::Acted(format!("struck at {}", enemy.name))));
        }
        // (Too far for this turn's walk: as far again for the action.)
        if whole && !t.dashed && enemy.distance > movement + MELEE_REACH {
            if let Some((dash, cost)) = arts::dash(player, who, t)? {
                log_info!(LOG, "{who} dashes towards {} ({:.0} m away)", enemy.name, enemy.distance);
                t.dashed = true;
                cast(player, who, t, dash, &cost, who)?;
                return Ok(Some(Step::Acted("dashed".into())));
            }
        }
        t.out_of_reach.push(enemy.name.clone());
    }
    t.ready = Some(" (nothing more in the Slayer's reach)");
    Ok(None)
}

/// Takes the form off once no fight runs: the Slayer opens no door, picks nothing up and is talked to by nobody. (Asked of the game once as the bot starts, too: it may have been
/// started again in the middle of such a fight.)
pub(crate) fn take_off(player: &mut Player) -> Result<Option<Step>, BridgeError> {
    /// Whether the game was asked since the bot was started.
    static ASKED: Mutex<bool> = Mutex::new(false);
    let Some(host) = player.story.host().filter(|host| urge::is(host)).map(str::to_string) else { return Ok(None) };
    let first = !std::mem::replace(&mut *ASKED.lock().unwrap_or_else(PoisonError::into_inner), true);
    if !first && !shaped() {
        return Ok(None);
    }
    let shape = ask(player, &host)?;
    let mut worn = WORN.lock().unwrap_or_else(PoisonError::into_inner);
    let asked = worn.and_then(|(_, asked)| asked);
    *worn = shape.map(|shape| (shape, asked));
    if shape.is_none() || asked.is_some_and(|t| t.elapsed() < DISMISSED) {
        return Ok(None);
    }
    *worn = shape.map(|shape| (shape, Some(Instant::now())));
    drop(worn);
    log_info!(LOG, "{host} takes the Slayer's form off: the fight is over");
    player.bridge.use_spell_here(&host, DISMISS, &host)?;
    Ok(Some(Step::Acted("took the Slayer's form off".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy in sight with so many hit points, so far off.
    fn foe(name: &str, hp: i64, distance: f64) -> Foe {
        Foe { name: name.into(), distance, hp, seen: true, at: [0.0; 3], asleep: false, controller: false, level: 1, whole: 1, guard: 0 }
    }

    #[test]
    fn the_form_is_for_the_hurt_the_spent_and_the_greatest_of_enemies() {
        let (crowd, giant, rat) = ((0..8).map(|i| foe(&format!("G{i}"), 40, 6.0)).collect::<Vec<_>>(), [foe("Boss", 300, 8.0)], [foe("Rat", 5, 3.0)]);
        assert!(worth_it(0.4, 1.0, &crowd) && worth_it(1.0, 0.2, &crowd) && worth_it(1.0, 1.0, &giant));
        assert!(!worth_it(1.0, 1.0, &crowd), "a fresh sorcerer casts at a crowd");
        assert!(!worth_it(0.4, 0.0, &rat), "not for a rat");
        assert!(!worth_it(0.4, 0.2, &[foe("Boss", 300, 40.0)]), "nobody near to claw at");
    }

    #[test]
    fn the_word_is_kept_for_the_strongest_it_kills() {
        let foes = [foe("Weak", 40, 5.0), foe("Strong", 90, 9.0), foe("Boss", 300, 9.0), foe("Far", 95, 30.0), foe("Boss_HitProxy_1", 99, 5.0)];
        assert_eq!(doomed(&foes).map(|e| e.name.as_str()), Some("Strong"));
        assert!(doomed(&foes[..1]).is_none() && doomed(&foes[2..3]).is_none());
    }

    #[test]
    fn the_game_has_every_power_named_here() {
        let dir = crate::host::launch::default_game_dir();
        if !dir.exists() {
            return;
        }
        let spells = budget::spells(&dir);
        for name in SPELLS.into_iter().chain([DISMISS]).chain(SHAPES.iter().flat_map(|s| [s.leap, s.bleed, s.slam])) {
            assert!(spells.has(name), "{name}");
        }
        assert_eq!(spells.field(FORM, "UseCosts"), Some("BonusActionPoint:1"));
        assert_eq!(spells.field(SHAPES[1].slam, "UseCosts"), Some("ActionPoint:1"));
        assert!(spells.field(SHAPES[1].leap, "UseCosts").is_some_and(|cost| cost.contains("BonusActionPoint:1")));
    }
}
