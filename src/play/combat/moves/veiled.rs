//! Enemies that strike and are gone from sight before the party's turn comes.
//!
//! Auntie Ethel and her doubles each cast, take their invisible passage and wait out the party's turns so: in twenty-seven rounds and in nine she was not hurt once, her doubles did more to
//! the party than she did, and the fighters ended turn after turn with nothing to strike at, 2026-12-30. ("looks like losing match help improve on strategy", the user.) Whoever casts or
//! strikes is seen while it does, so where each stood then is kept in mind, as a player would, and what falls on an area is thrown there: anything that hurts undoes a double, and brings the
//! unseen back into sight (bg3.wiki, "Auntie Ethel/Combat"). The spot is where it was last seen, never where the game has it now.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::super::blasts;
use super::super::tactics::{self, Foe};
use super::super::{arts, cast, paced, Turn, LOG};
use crate::bridge::osi::{guid, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{story, Player, Step};

/// For how many rounds a spot is one an enemy may stand about still.
const FRESH: i64 = 1;
/// How long one with nothing in sight waits for what another is about to throw at the unseen, in the game's time.
const WAITS: Duration = Duration::from_secs(8);
/// How long what was thrown at them is given to land, in the game's time: nobody throws a second at the same spots meanwhile.
const LANDS: Duration = Duration::from_secs(4);

/// Where the enemies of the running fight were seen last.
#[derive(Debug, Clone, Default)]
pub(in crate::play::combat) struct Glimpses {
    /// where each was as it last cast or struck in the party's sight, and in which round (GUIDs)
    seen: BTreeMap<String, (Pos, i64)>,
    /// the number of the cast each made last, as last looked (GUIDs)
    casts: BTreeMap<String, Value>,
    /// when something was last thrown at the unseen
    thrown: Option<Instant>,
}

impl Glimpses {
    /// The fight is over: nobody's place counts any more.
    pub(in crate::play::combat) fn forget(&mut self) {
        self.seen.clear();
        self.thrown = None;
    }

    /// Those of `foes` out of sight that were seen no more than [`FRESH`] rounds before `round`, each where it was then, `from` being where the one stands who asks.
    fn unseen(&self, foes: &[Foe], from: Pos, round: i64) -> Vec<Foe> {
        let out_of_sight = foes.iter().filter(|f| !f.seen && !f.asleep && f.hp > 0);
        let there = out_of_sight.filter_map(|f| self.seen.get(guid(&f.name)).filter(|(_, when)| round - when <= FRESH).map(|(at, _)| (f, *at)));
        there.map(|(f, at)| Foe { at, distance: arts::apart(from, at), seen: true, ..f.clone() }).collect()
    }
}

/// Keeps in mind where each enemy stands that has just cast or struck, where one of the party sees it.
pub(in crate::play::combat) fn note(player: &mut Player) -> Result<(), BridgeError> {
    let news: Vec<(String, Value)> = player.state.loosed.iter().filter(|(who, cast)| player.combat.glimpses.casts.get(*who) != Some(*cast)).map(|(who, cast)| (who.clone(), cast.clone())).collect();
    if news.is_empty() {
        return Ok(());
    }
    // (The casts of a time before the bot looked tell of nobody's place now.)
    let first = player.combat.glimpses.casts.is_empty();
    player.combat.glimpses.casts.extend(news.iter().cloned());
    if first {
        return Ok(());
    }
    let party = story::party(player)?;
    for (who, _) in news {
        if player.state.ours(&who) || party.iter().any(|member| same(member, &who)) {
            continue;
        }
        let asks: Vec<Value> = party.iter().map(|member| json!({ "query": "CanSee", "args": [member, who, null] })).collect();
        let seen = player.bridge.batch(&asks)?.iter().any(|a| a.get("args").and_then(|a| a.get(2)).and_then(Value::as_i64) == Some(1));
        if let Some(at) = if seen { player.bridge.position(&who)? } else { None } {
            player.combat.glimpses.seen.insert(who, (at, player.state.round));
        }
    }
    Ok(())
}

/// Has `who` throw what it knows that falls on an area at where the enemies out of sight were last seen, the most of them at once: where nobody is in sight, or two of them and more are gone.
/// The step, or None where it has nothing of the kind, or there is no such spot.
pub(in crate::play::combat) fn burst(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    if t.actions == 0 || t.blows > 0 || !tactics::caster(who) || waited_for(player) {
        return Ok(None);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    let unseen = player.combat.glimpses.unseen(foes, from, player.state.round);
    let mut there: Vec<Foe> = foes.iter().filter(|f| f.seen && !f.asleep).cloned().collect();
    if unseen.is_empty() || !there.is_empty() && unseen.len() < 2 {
        return Ok(None);
    }
    let gone = unseen.len();
    there.extend(unseen);
    let Some(blasts::AtASpot { spell, at, cost }) = blasts::at_a_spot(player, who, t, from, &there)? else { return Ok(None) };
    player.combat.glimpses.thrown = Some(Instant::now());
    match at {
        Some(at) => {
            log_info!(LOG, "{who} casts {spell} at {at:.1?}, where they were last seen: {gone} enemies are out of sight");
            arts::cast_at(player, who, t, spell, &cost, at)?;
        }
        None => {
            log_info!(LOG, "{who} casts {spell} about itself, where they were last seen: {gone} enemies are out of sight");
            cast(player, who, t, spell, &cost, who)?;
        }
    }
    Ok(Some(Step::Acted(format!("cast {spell} at the unseen"))))
}

/// Whether what was thrown at the unseen is on its way still.
fn waited_for(player: &Player) -> bool {
    player.combat.glimpses.thrown.is_some_and(|at| at.elapsed() < paced(player, LANDS))
}

/// Whether `who`, with nobody in sight to strike at, waits a moment: something is on its way to where they were last seen, or one of the party whose turn runs beside its own is about to throw it.
pub(in crate::play::combat) fn bides(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<bool, BridgeError> {
    if t.actions == 0 || foes.iter().any(|f| f.seen && !f.asleep) {
        return Ok(false);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(false) };
    if player.combat.glimpses.unseen(foes, from, player.state.round).is_empty() {
        return Ok(false);
    }
    let about_to = |player: &Player| {
        let turns = player.combat.turn.iter().filter(|(on, other)| !same(on, who) && tactics::caster(on) && other.ready.is_none() && other.actions > 0);
        turns.into_iter().any(|(on, _)| player.state.turns.iter().any(|running| same(running, on)))
    };
    let waits = waited_for(player) || !tactics::caster(who) && about_to(player);
    Ok(waits && t.bides.get_or_insert_with(Instant::now).elapsed() < paced(player, WAITS))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A foe called `name`, in sight or not, that stands twenty metres off now.
    fn foe(name: &str, seen: bool) -> Foe {
        Foe { name: name.into(), distance: 20.0, hp: 78, seen, at: [20.0, 0.0, 0.0], asleep: false, controller: false, level: 1, whole: 78, guard: 17 }
    }

    #[test]
    fn who_strikes_and_vanishes_is_looked_for_where_it_was_seen_last() {
        let double = |n: usize| format!("Hag_Green_Act1Hag_Double_cde2f230-f21d-b9fb-6715-b08b3aaee06{n}");
        let mut glimpses = Glimpses::default();
        for (n, round) in [(1, 4), (2, 3), (3, 1)] {
            glimpses.seen.insert(guid(&double(n)).to_string(), ([3.0, 0.0, 4.0], round));
        }
        let foes = [foe(&double(1), false), foe(&double(2), false), foe(&double(3), false), foe(&double(4), false), foe(&double(1), true)];
        let unseen = glimpses.unseen(&foes, [0.0; 3], 4);
        assert_eq!(unseen.len(), 2, "not one seen three rounds ago, nor one never seen, nor one in sight");
        assert!(unseen.iter().all(|f| f.at == [3.0, 0.0, 4.0] && f.distance == 5.0 && f.seen), "where it was seen, not where it is");
        glimpses.forget();
        assert!(glimpses.unseen(&foes, [0.0; 3], 4).is_empty());
    }
}
