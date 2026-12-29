//! What the pack and the spell book give a turn beyond its blows:
//! - at a hard fight, a burst out of the pack before any blow or spell of one's own that does less: a scroll (a fireball, an ice storm ...) or a
//!   grenade thrown where it catches two enemies or more and none of the party nor of those standing by. The slots are kept for
//!   later, and the scrolls no longer lie unread: Wyll went through the fight with the necromancer's nineteen skeletons holding two
//!   scrolls of fireball, an ice storm, a cone of cold, six flasks of fire and acid, and read one of magic missile, "battle seems
//!   losing, help improve on strategy, use more items, skills, potions, throwables scrolls etc.", the user, 2026-12-20;
//! - with an action nothing was found to strike with, a healing spell laid on whoever of the party is worst off, its caster too:
//!   Shadowheart stood four rounds of that fight at five hit points, her action unspent each time;
//! - once a fight, by the party's strong, a small enemy beside them picked up and thrown at another (the achievement "Kill Two Birds With One
//!   Gnome": `GLO_Achievements_Gustav.txt`, a `Throw_ImprovisedWeapon` whose thrown enemy strikes another), until Steam has it.

use std::time::Instant;

use serde_json::json;

use super::super::blasts::{self, Packed};
use super::super::budget::{Cooldown, Cost};
use super::super::tactics::{self, Foe};
use super::super::{book, can_cast, cast, Deed, Doing, Turn, ACTION_TIME, HELP_REACH, LOG};
use super::{flasks, hard, scrolls, short, spend, spends, HASTE_FLASK, SPEEDY};
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{Player, Step};

/// How many of the party a flask of haste spores is thrown over at the least, its thrower with them, at a hard fight and in the last land, and how far about where it lands it reaches (its
/// two metres, less a step).
const HASTED: (usize, usize, f64) = (3, 2, 1.8);
/// How much more a burst out of the pack does than one's own spell or blows at least to come before them, in hit points: a rest gives those back, and not the scroll.
const DEARER: f64 = 4.0;
/// What share of them it does at least where the packs are emptied.
const EMPTIED: f64 = 0.6;
/// The share of its life one of the party has at the most to be healed with an action nothing else was found for.
pub(in crate::play::combat) const MEND: f64 = 0.6;
/// How far off the one healed stands at the most, in metres (the spell is laid on by touch: the engine walks its caster up).
const MEND_REACH: f64 = 6.0;
/// The healing spell cast with such an action.
const CURE: &str = "Target_CureWounds";
/// The throw of a creature picked up, as the game names it.
const IMPROVISED: &str = "Throw_ImprovisedWeapon";
/// How a fight's spells used keep the throw tried (a throw the game refuses is given back, the spell's own mark with it: it is not tried again in
/// that fight).
const TRIED: &str = "Throw_ImprovisedWeapon, tried";
/// Who of the party picks enemies up to throw them: the strong.
const THROWERS: [&str; 2] = [crate::play::story::walkthrough::LAEZEL, crate::play::story::walkthrough::KARLACH];
/// What the names of enemies small and light enough to be picked up hold (the game refuses the throw of one too heavy: the action is given back).
const LIGHT: [&str; 10] = ["Rat", "Imp", "Goblin", "Kobold", "Gnome", "Mephit", "Quasit", "Spiderling", "Gremlin", "Mite"];
/// How near the one thrown stands to the thrower, and how far off the one it is thrown at stands at most, in metres.
const HURL: (f64, f64) = (2.0, 9.0);
/// The achievement.
pub(crate) const TWO_BIRDS: &str = "Kill Two Birds With One Gnome";

/// Opens `who`'s turn at a hard fight against `foes` with what its hands or its pack have beside bursts (see [`burst`]): its fists, a small enemy thrown at another, a flask of haste. The step,
/// when there was one.
pub(in crate::play::combat) fn open(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    if let Some(step) = super::fists(player, who, t, foes)? {
        return Ok(Some(step));
    }
    if let Some(step) = two_birds(player, who, t, foes)? {
        return Ok(Some(step));
    }
    if let Some(step) = spores(player, who, t, foes)? {
        return Ok(Some(step));
    }
    Ok(None)
}

/// Has `who` open its turn at a hard fight against `foes` with a burst out of its pack, a scroll (read by one in no rage and not silenced) or a grenade (a rage stops no throw), where it does more
/// than the best its own spells or blows would: the step, when one was read or thrown. (Asked only once a caster's own spells were all thought of, and a fighter's before its blows whatever it did,
/// the scroll of fireball lay in the cleric's pack until the fourth round, while Lae'zel threw grease twice at one spot with four duergar about her, 2026-12-29.)
pub(in crate::play::combat) fn burst(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    let free = spends(player, foes);
    if t.actions == 0 || !(free || hard(foes)) || !foes.iter().any(|e| e.seen && !e.asleep) {
        return Ok(None);
    }
    let read = !t.silenced && !tactics::raging(player, who)?;
    let mut held = if read { scrolls::bursts(player, who, foes)? } else { Vec::new() };
    let scrolls = held.len();
    held.extend(flasks(player, who, foes)?);
    if held.is_empty() {
        return Ok(None);
    }
    let Some((worth, which, enemy)) = blasts::packed(player, who, foes, &held)? else { return Ok(None) };
    let own = blasts::own(player, who, t, foes)?;
    if !tells(worth, own, free) {
        return Ok(None);
    }
    let Packed { template, spell, cost, .. } = held.swap_remove(which);
    let how = if which < scrolls { "a scroll of" } else { "a throw of" };
    log_info!(LOG, "{who} opens with {how} {} at {enemy} and those about it: worth {worth:.0}, its own {own:.0}", if which < scrolls { spell } else { short(template) });
    player.combat.foes.insert(enemy.clone());
    player.combat.strikes(player.state.round);
    cast(player, who, t, spell, &cost, &enemy)?;
    spend(player, who, template)?;
    Ok(Some(Step::Acted(format!("{} at {enemy}", if which < scrolls { "read a scroll" } else { "threw a grenade" }))))
}

/// Whether a burst out of the pack `worth` so much comes before what one does without it (`own`): by so much more that it is not better kept, or, where the packs are emptied (`free`), nearly as much.
fn tells(worth: f64, own: f64, free: bool) -> bool {
    worth >= if free { own * EMPTIED } else { own + DEARER }
}

/// Which of the party (`mates`, each with where it stands) a flask of haste spores is thrown at: the one with the most of them within its burst, at `least` so many, none of `foes` there.
fn huddle<'a>(mates: &[(&'a str, Pos)], foes: &[Pos], least: usize) -> Option<(&'a str, usize)> {
    let about = |at: Pos| mates.iter().filter(|(_, m)| flat_distance(*m, at) <= HASTED.2 && (m[1] - at[1]).abs() <= HASTED.2).count();
    let clear = |at: Pos| foes.iter().all(|f| flat_distance(*f, at) > HASTED.2 + 1.5);
    mates.iter().filter(|(_, at)| clear(*at)).map(|(name, at)| (*name, about(*at))).filter(|(_, many)| *many >= least).max_by_key(|(_, many)| *many)
}

/// Has `who` throw a flask of haste spores over itself and whoever of the party stands close about: an action, and one more for each of them. The step, when one was thrown.
fn spores(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    let free = spends(player, foes);
    if t.actions == 0 || !(free || hard(foes)) || !foes.iter().any(|e| e.seen && !e.asleep) || player.bridge.items_in_inventories(&[(HASTE_FLASK.0, who)])?.iter().flatten().next().is_none() {
        return Ok(None);
    }
    let party = crate::play::story::party(player)?;
    let mut mates: Vec<(&str, Pos)> = Vec::new();
    for (name, at) in party.iter().zip(player.bridge.positions(&party.iter().map(String::as_str).collect::<Vec<_>>())?) {
        let Some(at) = at else { continue };
        if tactics::health(player, name)?.is_some_and(|share| share > 0.0) && !player.bridge.has_status(name, "HASTE")? && !player.bridge.has_status(name, SPEEDY)? {
            mates.push((name, at));
        }
    }
    let Some(whose) = mates.iter().find(|(name, _)| same(name, who)).map(|(_, at)| *at) else { return Ok(None) };
    let Some((over, many)) = huddle(&mates, &foes.iter().map(|f| f.at).collect::<Vec<_>>(), if free { HASTED.1 } else { HASTED.0 }) else { return Ok(None) };
    let within = mates.iter().any(|(name, at)| *name == over && flat_distance(*at, whose) <= HASTED.2);
    // (Thrown over others only where it brings more than the action it costs.)
    if !within && many < HASTED.1 {
        return Ok(None);
    }
    let over = over.to_string();
    log_info!(LOG, "{who} throws {} over {many} of the party, at {over}", short(HASTE_FLASK.0));
    let cost = Cost { action: true, range: Some(18.0), cooldown: Cooldown::None, ..Cost::default() };
    cast(player, who, t, HASTE_FLASK.1, &cost, &over)?;
    spend(player, who, HASTE_FLASK.0)?;
    if within {
        // (The second action is there the turn it is thrown.)
        t.actions += 1;
    }
    Ok(Some(Step::Acted("threw a flask of haste spores over the party".into())))
}

/// The small enemy beside `who` (one of [`THROWERS`]) it throws at another, and that other, if any: the weakest light one within reach of its hands,
/// at the strongest other within its throw.
fn birds(foes: &[Foe]) -> Option<(&Foe, &Foe)> {
    let up = |e: &&Foe| e.seen && !e.asleep && e.hp > 0;
    let thrown = foes.iter().filter(up).filter(|e| e.distance <= HURL.0 && LIGHT.iter().any(|kind| e.name.contains(kind))).min_by_key(|e| e.hp)?;
    let hit = foes.iter().filter(up).filter(|e| e.name != thrown.name && e.distance <= HURL.1).max_by_key(|e| e.hp)?;
    Some((thrown, hit))
}

/// Has `who`, one of the strong, pick up a small enemy beside it and throw it at another, once a fight, while Steam lacks the achievement
/// [`TWO_BIRDS`]; the step, when it throws.
fn two_birds(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    if t.actions == 0 || !THROWERS.iter().any(|s| same(s, who)) || player.combat.used.contains(&(guid(who).to_string(), TRIED.to_string())) {
        return Ok(None);
    }
    let Some((thrown, hit)) = birds(foes) else { return Ok(None) };
    if player.steam.had(TWO_BIRDS) {
        return Ok(None);
    }
    let (thrown, hit) = (thrown.name.clone(), hit.name.clone());
    log_info!(LOG, "{who} picks {thrown} up and throws it at {hit} (the achievement \"{TWO_BIRDS}\")");
    let cost = Cost { action: true, range: Some(HURL.1), cooldown: Cooldown::Combat, ..Cost::default() };
    book(player, who, t, IMPROVISED, &cost)?;
    player.combat.used.insert((guid(who).to_string(), TRIED.to_string()));
    player.combat.foes.insert(hit.clone());
    player.combat.strikes(player.state.round);
    // (The game's order of a throw: where it lands, then what is thrown, as its scripts give it; from where the thrower stands.)
    player.bridge.call("UseSpell", &[json!(who), json!(IMPROVISED), json!(hit), json!(thrown), json!(1)])?;
    t.doing = Some(Doing {
        since: Instant::now(),
        seq: player.state.cursor,
        done: None,
        wait: ACTION_TIME,
        charged: Some((IMPROVISED.to_string(), cost)),
        deed: Deed::Spell(IMPROVISED.to_string()),
        action: true,
        at: Some(hit.clone()),
    });
    Ok(Some(Step::Acted(format!("threw {thrown} at {hit}"))))
}

/// Whom of `fares` (each one's name, the share of its life it has and how far off it stands) a healing spell with nothing else to
/// do goes to: the one worst off at `most` of its life or less within `reach`, and that share.
fn worst_off<'a>(fares: &[(&'a str, f64, f64)], most: f64, reach: f64) -> Option<(&'a str, f64)> {
    fares.iter().filter(|(_, share, d)| *share <= most && *d <= reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(name, share, _)| (*name, *share))
}

/// Has `who`, its action unspent and nothing found to strike with, lay a healing spell on whoever of the party is worst off (itself
/// too); the step, when it knows one, can pay for it, and somebody near is at `most` of its life or less.
pub(in crate::play::combat) fn mend(player: &mut Player, who: &str, t: &mut Turn, most: f64) -> Result<Option<Step>, BridgeError> {
    let Some(cost) = can_cast(player, who, t, CURE, 0.0)? else { return Ok(None) };
    // (No farther than what the turn's walks left it: with none of its metres left, Shadowheart ordered a touch at somebody three steps off, was refused twice and passed the turn,
    // the Dark Urge at two fifths of its life, 2026-12-24.)
    let reach = MEND_REACH.min(super::super::arts::metres(player, who, t)? + HELP_REACH);
    let party = crate::play::story::party(player)?;
    let names: Vec<&str> = party.iter().map(String::as_str).collect();
    let states = tactics::healths(player, who, &names)?;
    let fares: Vec<(&str, f64, f64)> = names.iter().zip(states).filter_map(|(name, state)| state.map(|(share, d, _)| (*name, share, if same(name, who) { 0.0 } else { d }))).collect();
    let Some((ally, share)) = worst_off(&fares, most, reach) else { return Ok(None) };
    log_info!(LOG, "{who} has nothing to strike at: {CURE} on {ally}, at {:.0}% of its hit points", 100.0 * share);
    t.walk_up = true;
    cast(player, who, t, CURE, &cost, ally)?;
    t.walk_up = false;
    Ok(Some(Step::Acted(format!("cast {CURE} on {ally}"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy of these name, life and distance, seen and awake.
    fn foe(name: &str, hp: i64, distance: f64) -> Foe {
        Foe { name: name.into(), distance, hp, seen: true, at: [0.0; 3], asleep: false, controller: false, level: 1, whole: 1, guard: 0 }
    }

    #[test]
    fn a_burst_out_of_the_pack_comes_before_what_does_less() {
        assert!(tells(63.0, 18.75, false), "a fireball on three, before a fighter's blows");
        assert!(!tells(21.0, 18.75, false), "no grease on three for them");
        assert!(tells(21.0, 10.0, false), "but for a shot");
        assert!(!tells(63.0, 61.5, false), "a rest gives the slot of the same spell back");
        assert!(tells(63.0, 90.0, true) && !tells(20.0, 45.0, true), "where nothing is kept back, near enough is enough");
    }

    #[test]
    fn haste_spores_go_where_most_of_the_party_stand_close() {
        let mates = [("Wyll", [0.0, 0.0, 0.0]), ("Karlach", [1.5, 0.0, 0.0]), ("Astarion", [3.0, 0.0, 0.0]), ("Gale", [20.0, 0.0, 0.0])];
        assert_eq!(huddle(&mates, &[], 2), Some(("Karlach", 3)), "the one in the middle");
        assert_eq!(huddle(&mates, &[], 4), None);
        assert_eq!(huddle(&mates, &[[2.0, 0.0, 1.0]], 2), None, "an enemy among them would be hasted too");
    }

    #[test]
    fn a_small_enemy_beside_is_thrown_at_the_strongest_other() {
        let foes = [foe("S_Goblin_A", 7, 1.5), foe("S_Goblin_B", 3, 1.2), foe("S_Ogre", 59, 6.0), foe("S_Rat_Far", 2, 8.0)];
        let (thrown, hit) = birds(&foes).expect("a throw");
        assert_eq!((thrown.name.as_str(), hit.name.as_str()), ("S_Goblin_B", "S_Ogre"));
        assert!(birds(&foes[2..]).is_none(), "nothing small within the hands' reach");
        assert!(birds(&foes[1..2]).is_none(), "nobody else to throw it at");
    }

    #[test]
    fn a_spare_healing_spell_goes_to_whoever_near_is_worst_off() {
        let fares = [("Wyll", 0.45, 4.0), ("Shadowheart", 0.04, 0.0), ("Karlach", 0.9, 2.0), ("Astarion", 0.02, 30.0)];
        assert_eq!(worst_off(&fares, MEND, MEND_REACH), Some(("Shadowheart", 0.04)), "the nearest death within reach: Astarion is too far off");
        assert_eq!(worst_off(&fares[..1], MEND, 2.0), None, "no metres left to walk up to him with");
        assert_eq!(worst_off(&fares[2..3], MEND, MEND_REACH), None, "nobody hurt enough");
        assert_eq!(worst_off(&[], MEND, MEND_REACH), None);
    }
}
