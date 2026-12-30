//! The motivators of the Steel Watch's Foundry (Act3b_LOW_SteelWatchFoundry_LabLevel.txt): dead man's switches, each in the hand of a Banite.
//! One whose bearer falls drops, joins the fight as a thing of its own, and burns every collared Gondian two rounds later. No blow breaks
//! it: it is taken in hand, and comes apart at a very easy roll of Intelligence (without one for whoever took one apart before); a roll
//! lost sets it off at once.
//!
//! So whoever of the party is the likeliest to take it apart, of those who get to it in time, leaves all else for it. (Nobody saw it, a
//! thing and no character: the last Banite down, the party ended turn after turn beside it until the Gondians burnt, four times over, 2026-12-17.)

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::super::{Deed, Doing, Foe, Turn, LOG, MAX_WALKS, QUIET_TIME};
use super::throne;
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{story, Player, Step};

/// The level the Foundry is on.
const LEVEL: &str = "CTY_Main_A";
/// The switches: two in the workroom, three on the floor of the laboratory.
const SWITCHES: [&str; 5] = [
    "S_LOW_DeadMansSwitch02_0dbbc23e-a6c1-4ebb-8f8b-495306813e1b",
    "S_LOW_DeadMansSwitch08_a8baf49a-1249-42fb-aa79-dc2fa8420c3b",
    "S_LOW_DeadMansSwitch07_10398e9f-e1a1-4431-84f6-4c27fe9847a7",
    "S_LOW_DeadMansSwitch09_03d355e5-d742-4949-b857-80ee936f8fcf",
    "S_LOW_DeadMansSwitch10_9c769082-8fc7-4c6b-b3c2-366b07654188",
];
/// The Banites that bear them, in the same order.
const BEARERS: [&str; 5] = [
    "S_LOW_BaneiteOfficer02_de084b09-99c6-426e-9159-f692d180d418",
    "S_LOW_BaneiteOfficer_PostIRN01_36c0bb47-a8cc-4381-882b-a2ded38d0b5c",
    "S_LOW_BaneiteOfficer07_2dc326b9-73f4-40a6-af7f-54955e3b1ebd",
    "S_LOW_BaneiteOfficer09_0c5259f6-3c86-4e84-b61e-42e9f31691ce",
    "S_LOW_BaneiteOfficer10_Leader_a2db5bf9-03a9-408e-971f-fc63741308bb",
];
/// Set on whoever has taken one apart: the next takes no roll of them.
const DEFT: &str = "LOW_SteelWatchFoundry_State_HasDisarmedFirstKillSwitch_9a793bd4-c517-43db-bc26-71f3d318aa23";
/// How many rounds after the one it drops in a switch goes off at the end of.
const BURNS: i64 = 1;
/// What the roll has to come to.
const DIFFICULTY: i64 = 5;
/// How near a switch one stands to take it in hand, in metres.
const AT_HAND: f64 = 2.5;
/// How high over the ground it hovers.
const HOVERS: f64 = 1.2;
/// The metres a turn takes one, the dash with them, and those of a step through the mists.
const A_TURN: f64 = 17.0;
/// How far a step through the mists goes.
const MISTS: f64 = 17.0;
/// The spells that take one so far for a bonus action.
const STEPS: [&str; 2] = ["Target_MistyStep_Githyanki", "Target_MistyStep"];
/// How long one who has a switch in hand is waited for: the roll is made in its window.
const IN_HAND: Duration = Duration::from_secs(12);

/// What is known of the switches of a fight.
#[derive(Debug, Clone, Default)]
pub(in crate::play::combat) struct Fuses {
    /// the round each one lit was first seen in
    lit: BTreeMap<&'static str, i64>,
    /// the round each of the party (by GUID) last had a turn in
    played: BTreeMap<String, i64>,
    /// who found no way to which, and in what round: it is another's to take apart meanwhile
    wayless: Vec<(&'static str, String, i64)>,
    /// who has set out for which, and in what round: it stays theirs for the turn
    set_out: Vec<(&'static str, String, i64)>,
    /// the one somebody has in hand, and since when
    in_hand: Option<(&'static str, Instant)>,
}

/// One of the party as a switch is to be got to.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hand {
    /// how likely the roll is won
    odds: f64,
    /// how many turns the way takes
    takes: i64,
    /// how many turns are left before it goes off
    has: i64,
    /// how far off it is
    far: f64,
}

/// How likely one of this `intelligence` wins the roll (a one is always lost, a twenty always won).
fn odds(intelligence: i64) -> f64 {
    let bonus = (intelligence - 10).div_euclid(2);
    (((21 + bonus - DIFFICULTY) as f64) / 20.0).clamp(0.05, 0.95)
}

/// How far one gets in a turn on foot alone, in metres.
const A_WALK: f64 = 9.0;

/// How many turns it takes to be `metres` of way on, `steps` of them gone by a step through the mists, and to have an action left there: the last turn's way is walked, not dashed.
fn turns_for(metres: f64, steps: f64) -> i64 {
    let way = (metres - AT_HAND - steps).max(0.0);
    1 + ((way - A_WALK).max(0.0) / A_TURN).ceil() as i64
}

/// Which of `hands` takes the switch apart: of those who are there in time the likeliest, the nearest of them where several are; where
/// nobody is in time, the nearest all the same.
fn best(hands: &[Hand]) -> Option<usize> {
    let of = |timely: bool| hands.iter().enumerate().filter(move |(_, h)| h.has > 0 && (!timely || h.takes <= h.has));
    of(true).max_by(|(_, a), (_, b)| a.odds.total_cmp(&b.odds).then(b.far.total_cmp(&a.far))).or_else(|| of(false).min_by(|(_, a), (_, b)| a.far.total_cmp(&b.far))).map(|(i, _)| i)
}

/// Who takes which switch apart, of the `hands` each has (one entry for each of the party, in the same order; None for one who is down): the one the
/// fewest get to in time is seen to first, and nobody has two while another is free. (Two dropped in one round and both were Lae'zel's: Astarion and
/// Wyll fought on, and the second burnt the Gondians, 2026-12-22.) `bound` is who has set out for each already, whose it stays. (Lae'zel had dashed and gone half the way to
/// one when Astarion found no way to the other: she turned round for that, her metres ran out between the two, and the Gondians burnt, 2026-12-28.) But not of one whose last turn before it goes off
/// is over: Gale's was, two metres from it, and three others fought on beside him, 2026-12-30.
fn share(hands: &[Vec<Option<Hand>>], bound: &[Option<usize>]) -> Vec<Option<usize>> {
    let timely = |of: &[Option<Hand>]| of.iter().flatten().filter(|h| h.has > 0 && h.takes <= h.has).count();
    let mut order: Vec<usize> = (0..hands.len()).collect();
    order.sort_by_key(|i| timely(&hands[*i]));
    let mut given: Vec<Option<usize>> = (0..hands.len()).map(|i| bound.get(i).copied().flatten().filter(|who| hands[i].get(*who).is_some_and(|h| h.is_some_and(|h| h.has > 0)))).collect();
    for i in order {
        if given[i].is_some() {
            continue;
        }
        let pick = |busy: &[Option<usize>]| {
            let free: Vec<(usize, Hand)> = hands[i].iter().enumerate().filter(|(who, _)| !busy.contains(&Some(*who))).filter_map(|(who, hand)| Some((who, (*hand)?))).collect();
            best(&free.iter().map(|(_, hand)| *hand).collect::<Vec<_>>()).map(|k| free[k].0)
        };
        given[i] = pick(&given).or_else(|| pick(&[]));
    }
    given
}

/// The switches that are lit now: in the fight, as things of their own.
fn lit(player: &mut Player) -> Result<Vec<&'static str>, BridgeError> {
    let asks: Vec<Value> = SWITCHES.iter().map(|switch| json!({ "query": "IsInCombat", "args": [switch, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    let lit: Vec<&'static str> = SWITCHES.into_iter().zip(&answers).filter(|(_, a)| a.pointer("/args/1").and_then(Value::as_i64) == Some(1)).map(|(switch, _)| switch).collect();
    let round = player.state.round;
    let fuses = &mut player.combat.fuses;
    fuses.lit.retain(|switch, _| lit.contains(switch));
    for switch in &lit {
        if !fuses.lit.contains_key(switch) {
            // (Counted from the round it dropped in, not from the first turn of the party's after it: one dropped by the last to act was held to have a round more than it had, and
            // burnt the Gondians, 2026-12-26.)
            let since = player.state.dropped.get(*switch).copied().filter(|r| (round - BURNS - 1..=round).contains(r)).unwrap_or(round);
            log_info!(LOG, "{switch} is lit (dropped in round {since}, now {round}): it is to be taken apart before round {} ends", since + BURNS);
            fuses.lit.insert(switch, since);
        }
    }
    Ok(lit)
}

/// Whether the fall of `who` lights another switch: one of the [`BEARERS`], its own not among those `dropped` (switches, by name).
fn bears(who: &str, mut dropped: impl Iterator<Item = &'static str>) -> bool {
    BEARERS.iter().position(|bearer| same(bearer, who)).is_some_and(|i| !dropped.any(|switch| switch == SWITCHES[i]))
}

/// `foes` without those whose fall would light another switch while one burns, where there is anybody else to strike: one fuse at a time. (All three bearers of the laboratory were
/// struck down first of all, within two rounds, and the party had not the hands for three, 2026-12-26.)
pub(in crate::play::combat) fn one_at_a_time(player: &Player, foes: Vec<Foe>) -> Vec<Foe> {
    if player.combat.fuses.lit.is_empty() {
        return foes;
    }
    let dropped = || SWITCHES.into_iter().filter(|switch| player.state.dropped.contains_key(*switch) || player.combat.fuses.lit.contains_key(switch));
    let others: Vec<Foe> = foes.iter().filter(|foe| !bears(&foe.name, dropped())).cloned().collect();
    if others.is_empty() {
        foes
    } else {
        others
    }
}

/// How `member` would get to the switch at `at`, dropped in the round `since`, on `who`'s turn.
fn hand(player: &mut Player, who: &str, member: &str, at: Pos, since: i64) -> Result<Option<Hand>, BridgeError> {
    let Some(from) = player.bridge.position(member)?.filter(|_| player.bridge.hitpoints(member).ok().flatten().is_some_and(|hp| hp > 0)) else { return Ok(None) };
    let round = player.state.round;
    // (One whose turn of this round is over has one fewer; one whose turn is yet to come has it still.)
    let running = same(member, who) || player.combat.turn.get(member).is_some_and(|t| t.ready.is_none());
    let had = !running && player.combat.fuses.played.get(guid(member)) == Some(&round);
    let far = story::chart::walk_length(player, member, from, at)?.unwrap_or_else(|| flat_distance(from, at) * 1.5);
    let mut steps = 0.0;
    for step in STEPS {
        if steps == 0.0 && player.bridge.has_spell(member, step)? {
            steps = MISTS;
        }
    }
    let deft = player.bridge.flag(DEFT, member)?;
    let intelligence = player.bridge.query("GetAbility", &[json!(member), json!("Intelligence"), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)).unwrap_or(10);
    Ok(Some(Hand { odds: if deft { 1.0 } else { odds(intelligence) }, takes: turns_for(far, steps), has: since + BURNS + 1 - round - i64::from(had), far }))
}

/// Has `who` take a lit switch apart, or make for it, where it is the one of the party to. None where nothing is lit, or it is another's.
pub(super) fn snuff(player: &mut Player, who: &str, t: &mut Turn, movement: f64) -> Result<Option<Step>, BridgeError> {
    if player.state.level.as_deref() != Some(LEVEL) {
        return Ok(None);
    }
    let round = player.state.round;
    player.combat.fuses.played.insert(guid(who).to_string(), round);
    let lit = lit(player)?;
    if let Some((switch, since)) = player.combat.fuses.in_hand {
        if lit.contains(&switch) && since.elapsed() < IN_HAND {
            return Ok(Some(Step::Waited(format!("{switch} is being taken apart"))));
        }
        player.combat.fuses.in_hand = None;
    }
    let party = story::party(player)?;
    if !party.iter().any(|member| same(member, who)) {
        return Ok(None);
    }
    let mut switches = Vec::new();
    for switch in lit {
        let (Some([x, y, z]), Some(since)) = (player.bridge.position(switch)?, player.combat.fuses.lit.get(switch).copied()) else { continue };
        let at = [x, y - HOVERS, z];
        let mut hands = party.iter().map(|member| hand(player, who, member, at, since)).collect::<Result<Vec<_>, _>>()?;
        for (member, hand) in party.iter().zip(&mut hands) {
            if player.combat.fuses.wayless.iter().any(|(which, one, when)| *which == switch && same(one, member) && *when == round) {
                *hand = None;
            }
        }
        switches.push((switch, at, hands));
    }
    let set_out = |switch: &str| player.combat.fuses.set_out.iter().find(|(which, _, when)| *which == switch && *when == round).and_then(|(_, one, _)| party.iter().position(|m| same(m, one)));
    let bound: Vec<Option<usize>> = switches.iter().map(|(switch, ..)| set_out(switch)).collect();
    let given = share(&switches.iter().map(|(.., hands)| hands.clone()).collect::<Vec<_>>(), &bound);
    for ((switch, at, hands), chosen) in switches.into_iter().zip(given) {
        let Some(mine) = chosen.filter(|i| same(&party[*i], who)).and_then(|i| hands[i]) else { continue };
        if player.bridge.distance(who, switch)?.is_some_and(|d| d <= AT_HAND) {
            // (An action, as the game's own list of what its uses cost has it: one who dashed there takes it apart in its next turn. It was free, 2026-12-29.)
            if t.actions == 0 {
                t.ready = Some(" (at the switch, its action spent)");
                return Ok(None);
            }
            t.actions -= 1;
            log_info!(LOG, "{who} takes {switch} apart ({:.0}% likely)", 100.0 * mine.odds);
            player.combat.fuses.in_hand = Some((switch, Instant::now()));
            player.bridge.use_item(who, switch, "bg3bot_use")?;
            t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: QUIET_TIME, charged: None, deed: Deed::Quiet, action: true, at: None });
            return Ok(Some(Step::Acted(format!("took {switch} in hand"))));
        }
        if let Some(step) = throne::go(player, who, t, switch, at, mine.far, movement, true)? {
            player.combat.fuses.set_out.retain(|(which, _, when)| *which != switch && *when == round);
            player.combat.fuses.set_out.push((switch, who.to_string(), round));
            return Ok(Some(step));
        }
        // (No step was made for it this turn: another's to take, whose turn may be running beside this one. Karlach and Astarion each dashed for one, found no way and ended their
        // turns, and nobody else set out, 2026-12-26.)
        if t.walks == 0 {
            log_info!(LOG, "{who} finds no way to {switch} ({:.0} m off, {movement:.1} m of movement): another is to take it", mine.far);
            player.combat.fuses.set_out.retain(|(which, ..)| *which != switch);
            player.combat.fuses.wayless.push((switch, who.to_string(), round));
            continue;
        }
        // (As near as this turn takes it: it stays there, whatever else it does.)
        (t.walks, t.no_leap) = (MAX_WALKS, true);
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_likeliest_hand_in_time_takes_it() {
        let hand = |intelligence: i64, far: f64, steps: f64, has: i64| Hand { odds: odds(intelligence), takes: turns_for(far, steps), has, far };
        let (tav, gale) = (hand(8, 6.5, 0.0, 2), hand(20, 25.0, 0.0, 1));
        assert_eq!(best(&[tav, gale]), Some(0), "twenty-five metres are two turns, and the wizard has one");
        assert_eq!(best(&[tav, hand(20, 25.0, 0.0, 2)]), Some(1), "he has two");
        assert_eq!(best(&[tav, hand(20, 25.0, MISTS, 1)]), Some(1), "or steps through the mists");
        assert_eq!(best(&[hand(10, 40.0, 0.0, 1), hand(10, 30.0, 0.0, 1)]), Some(1), "nobody is in time: the nearest tries");
        assert_eq!(best(&[hand(20, 3.0, 0.0, 0), tav]), Some(1), "one with no turn left is none to wait for");
        assert_eq!(best(&[]), None);
    }

    #[test]
    fn a_bearer_whose_switch_is_out_of_its_hand_lights_no_other() {
        assert!(bears(BEARERS[4], [SWITCHES[2]].into_iter()), "the leader has its own still");
        assert!(!bears(BEARERS[4], [SWITCHES[4]].into_iter()), "it was struck out of its hand");
        assert!(!bears("S_LOW_LabRoomWatcher02", std::iter::empty()), "a watcher bears none");
        assert!(SWITCHES.iter().zip(BEARERS).all(|(s, _)| s.starts_with("S_LOW_DeadMansSwitch")));
    }

    #[test]
    fn two_lit_at_once_are_two_peoples() {
        let hand = |far: f64, has: i64| Some(Hand { odds: 1.0, takes: turns_for(far, 0.0), has, far });
        let (near, by_one) = (vec![hand(3.0, 1), hand(10.0, 1), None], vec![hand(5.0, 1), hand(40.0, 1), None]);
        assert_eq!(turns_for(12.0, 0.0), 2, "a walk alone leaves an action for the switch, and a dash does not");
        assert_eq!(share(&[near.clone(), by_one.clone()], &[]), [Some(1), Some(0)], "the one only the first gets to is theirs");
        assert_eq!(share(&[near.clone(), by_one.clone()], &[Some(0), None]), [Some(0), Some(1)], "whoever has set out for one keeps it, and the other goes for the second");
        assert_eq!(share(&[vec![hand(2.0, 0), hand(10.0, 1), None]], &[Some(0)]), [Some(1)], "but for one with no turn left");
        assert_eq!(share(std::slice::from_ref(&near), &[]), [Some(0)], "one alone goes to the nearest");
        assert_eq!(share(&[vec![hand(3.0, 1), None], vec![hand(5.0, 1), None]], &[]), [Some(0), Some(0)], "nobody else stands: both are theirs");
    }

    #[test]
    fn the_roll_is_as_likely_as_the_dice_have_it() {
        assert!((odds(20) - 0.95).abs() < 1e-9 && (odds(10) - 0.8).abs() < 1e-9 && (odds(8) - 0.75).abs() < 1e-9);
        assert_eq!(turns_for(2.0, 0.0), 1, "beside it, a turn all the same");
    }

    #[test]
    fn every_switch_is_named_by_its_guid() {
        assert!(SWITCHES.iter().all(|s| s.starts_with("S_LOW_DeadMansSwitch") && guid(s).len() == 36));
    }
}
