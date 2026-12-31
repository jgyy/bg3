//! The dead with something to tell. The bodies whose talk is worth having ([`bodies`]) are looked for about the host as the party goes;
//! one that lies at hand or by the way, dead, with its talk still to be had (the story's tag for it on, not spoken to, what it tells
//! not known yet) is walked up to, and whoever of the party can casts speak with dead on it, by the cheapest way it has
//! ([`WAYS`]); the talk is answered with that body's own questions (the story's errand). Nobody is walked back to for it: a body
//! off the way is left, as a player who does not know it is there leaves it.
//!
//! The ways to the spell, by the game's data: a warlock's Whispers of the Grave (an invocation from the ninth level, at will), the
//! cleric's or the bard's spell (a ritual out of a fight: `RitualCosts` asks only the action, no slot), the Dank Crypt's Amulet of
//! Lost Voices (worn, once a long rest) and the Necromancy of Thay (read, once a long rest). The spell is no fight's (`!Combat`),
//! reaches 9 m (`TargetRadius`), and takes a body that was asked a question no more (`CORPSE_SPOKEN`): each body has one talk.

mod bodies;

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::bridge::osi::{guid, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::combat::budget::{self, Cost};
use crate::play::story::walkthrough::Objective;
use crate::play::{story, Player, Step};

pub(crate) use bodies::Body;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.dead");

/// The cleric's (and the bard's) spell, which the walkthrough's own talks with the dead name: out of a fight a ritual, which costs no slot.
pub(crate) const RITUAL: &str = "Target_SpeakWithDead";
/// The ways to the spell, the cheapest first: a warlock's invocation (at will), the cleric's ritual (no slot out of a fight), the Dank
/// Crypt's amulet and the Thayan book (once a long rest each, kept for the bodies the free ways cannot reach).
pub(crate) const WAYS: [&str; 4] = ["Target_SpeakWithDead_WhispersOfTheGrave", RITUAL, "Target_SpeakWithDead_Amulet_CHA", "Target_GLO_DangerousBook_SpeakWithDead"];
/// The tag the story gives a body once a question was asked of it (and takes back from one left without a question): the spell
/// takes it no more.
pub(crate) const SPOKEN: &str = "CORPSE_SPOKEN_249ba319-6652-47ec-9f31-ef5be55429c3";
/// The tag of a body with a talk of its own and questions left (cleared at the fifth).
const HAS_TALK: &str = "HASSWDDIALOG_21be1053-c642-4081-b64b-56678ae11594";
/// The game's empty object, whose flags are the story's own.
const NULL: &str = "NULL_00000000-0000-0000-0000-000000000000";

/// How often the bodies about are looked at.
const LOOK_EVERY: Duration = Duration::from_secs(4);
/// How near the host a body is asked whatever the way, in metres.
const AT_HAND: f64 = 15.0;
/// How near the way being walked a body lies to be asked in passing, and how far ahead at most, in metres.
const IN_PASSING: (f64, f64) = (6.0, 60.0);
/// How much longer than the straight line the walk to a body at hand may be: so many times it, and so many metres more.
const ROUND: (f64, f64) = (1.3, 5.0);
/// How near the host walks up to a body, and how far off it may stop where no way leads nearer (the spell reaches 9 m).
const NEAR: (f64, f64) = (4.0, 8.0);
/// How long a walk up to a body may take before it is left.
const WALK_TIME: Duration = Duration::from_secs(30);
/// How long the spell is given to begin the talk.
const ANSWER: Duration = Duration::from_secs(6);
/// How long after the last of the talk was seen it is over.
const OVER: Duration = Duration::from_secs(2);
/// How long a way of somebody's that brought no talk is not tried again.
const REFUSED_AGAIN: Duration = Duration::from_secs(10 * 60);
/// How long after nobody could cast the spell the bodies are not looked at.
const MEANS_AGAIN: Duration = Duration::from_secs(60);
/// How long a body at hand that only a long way round leads to is not looked at again.
const ROUND_AGAIN: Duration = Duration::from_secs(60);
/// How many casts on one body that bring no talk are all it is given.
const TRIES: u32 = 2;
/// What the walks up to the bodies are for, in the log.
const PURPOSE: &str = "a body has something to tell";

/// The spell cast on a body, for its talk.
#[derive(Debug, Clone)]
struct Asked {
    /// the body
    body: &'static Body,
    /// when
    at: Instant,
    /// who cast it
    caster: String,
    /// which way
    way: &'static str,
    /// what it was charged
    cost: Cost,
    /// the newest event when it was cast
    seq: i64,
}

/// What the bot remembers of the dead it asked (forgotten with a game loaded: the bodies talked to since are not, there).
#[derive(Debug, Clone, Default)]
pub(crate) struct Dead {
    /// when the bodies about were last looked at
    looked: Option<Instant>,
    /// the body walked up to, and since when
    going: Option<(&'static Body, Instant)>,
    /// the spell cast for a talk, until the talk is over
    asked: Option<Asked>,
    /// the bodies talked to, or left, in this game
    done: BTreeSet<&'static str>,
    /// how many casts on each body brought no talk
    failed: BTreeMap<&'static str, u32>,
    /// the ways that brought no talk, by who cast them, and when
    refused: BTreeMap<(String, &'static str), Instant>,
    /// since when nobody of the party could cast the spell
    no_means: Option<Instant>,
    /// the bodies at hand that only a long way round leads to, and since when
    round: BTreeMap<&'static str, Instant>,
}

impl Dead {
    /// Whether one of them is being walked up to.
    pub(crate) fn walks_up(&self) -> bool {
        self.going.is_some()
    }
}

/// Asks the dead about the host that have something to tell, as the party goes: the step, or None when none is at hand.
pub(crate) fn step(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.state.in_combat() || player.state.in_dialog() {
        return Ok(None);
    }
    if let Some(step) = heard(player)? {
        return Ok(Some(step));
    }
    if player.story.talkers.dead.going.is_some() {
        return approach(player, host);
    }
    look(player, host)
}

/// Waits on the talk the spell was cast for: the step while it is to begin or still on, None once it is over (the body done
/// with: the story tags it spoken) or came to nothing (no talk, or one that asked it nothing: the way left a while, the body
/// tried again later, or left).
fn heard(player: &mut Player) -> Result<Option<Step>, BridgeError> {
    let Some(asked) = player.story.talkers.dead.asked.clone() else { return Ok(None) };
    let who = asked.body.who;
    let talked = match player.story.dialog_seen.filter(|seen| *seen > asked.at) {
        Some(seen) if seen.elapsed() < OVER => return Ok(Some(Step::Waited(format!("{who} answers")))),
        // (A talk seen is the body's only if it was asked something: a companion's remark may come between.)
        Some(_) => player.bridge.tagged(who, SPOKEN)?,
        None if asked.at.elapsed() < ANSWER => return Ok(Some(Step::Waited(format!("speak with dead is cast on {who}")))),
        None => false,
    };
    player.story.talkers.dead.asked = None;
    if player.story.errand == Some(asked.body.ask) {
        player.story.errand = None;
    }
    if talked {
        log_info!(LOG, "{who} was asked {}", asked.body.tells);
        player.story.talkers.dead.done.insert(who);
        return Ok(None);
    }
    log_info!(LOG, "{who}: {} cast {} and it was asked nothing: that way is left a while", asked.caster, asked.way);
    // (A spell the game cast is spent, whatever came of it.)
    if !player.state.has_cast(&asked.caster, asked.seq, asked.way) {
        player.combat.ledger.refund(&asked.caster, &asked.cost, asked.way);
    }
    player.story.talkers.dead.refused.insert((asked.caster.clone(), asked.way), Instant::now());
    missed(player, asked.body, "asked nothing");
    Ok(None)
}

/// Leaves `body` for this game, for `why`.
fn leave(player: &mut Player, body: &'static Body, why: &str) {
    log_info!(LOG, "{}: {why}: left", body.who);
    let dead = &mut player.story.talkers.dead;
    dead.going = None;
    dead.done.insert(body.who);
}

/// Counts a try at `body` that came to nothing, for `why`: it is tried again later, [`TRIES`] times in all.
fn missed(player: &mut Player, body: &'static Body, why: &str) {
    let dead = &mut player.story.talkers.dead;
    dead.going = None;
    let failed = dead.failed.entry(body.who).or_insert(0);
    *failed += 1;
    if *failed >= TRIES {
        leave(player, body, why);
    }
}

/// Walks up to the body set off to and casts the spell on it once there: the step, or None when it is left.
fn approach(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    let Some((body, since)) = player.story.talkers.dead.going else { return Ok(None) };
    if since.elapsed() > WALK_TIME {
        missed(player, body, "not got to");
        return Ok(None);
    }
    if !story::travel::walk_up(player, host, body.who, NEAR.0, NEAR.1, PURPOSE)? {
        if story::travel::walk_up_stalled(player, host, body.who) {
            leave(player, body, "no way leads nearer");
            return Ok(None);
        }
        return Ok(Some(Step::Acted(format!("walking up to {}, whose body has something to tell", body.who))));
    }
    // (Another errand's answers are not taken over: the cast waits for its talk. Somebody's "!", heard, is no errand of weight.)
    if player.story.errand.is_some_and(|e| e != crate::play::talkers::WISHES && e != body.ask) {
        return Ok(None);
    }
    let Some((caster, way, cost)) = cast(player, body.who)? else {
        log_info!(LOG, "{}: nobody of the party can cast speak with dead now", body.who);
        let dead = &mut player.story.talkers.dead;
        (dead.going, dead.no_means) = (None, Some(Instant::now()));
        return Ok(None);
    };
    log_info!(LOG, "{}: {caster} casts {way} on it: it tells {}", body.who, body.tells);
    let seq = player.state.cursor;
    // (The talk is answered with the body's own questions: the cast is ordered now, the talk shows at a later step.)
    player.story.errand = Some(body.ask);
    let dead = &mut player.story.talkers.dead;
    dead.going = None;
    dead.asked = Some(Asked { body, at: Instant::now(), caster: caster.clone(), way, cost, seq });
    Ok(Some(Step::Acted(format!("{caster} casts speak with dead on {}", body.who))))
}

/// Looks for a body worth asking at hand or by the way, and sets off to the nearest: the step, or None when there is none.
fn look(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    let dead = &player.story.talkers.dead;
    // (Nor while another talk's answers are on: somebody's "!" heard a moment ago.)
    if dead.looked.is_some_and(|t| t.elapsed() < LOOK_EVERY) || dead.no_means.is_some_and(|t| t.elapsed() < MEANS_AGAIN) || player.story.errand.is_some() {
        return Ok(None);
    }
    player.story.talkers.dead.looked = Some(Instant::now());
    let Some(level) = player.state.level.clone() else { return Ok(None) };
    let dead = &player.story.talkers.dead;
    let bodies: Vec<&'static Body> = bodies::of_level(&level).filter(|b| !dead.done.contains(b.who) && dead.round.get(b.who).is_none_or(|t| t.elapsed() >= ROUND_AGAIN)).collect();
    if bodies.is_empty() {
        return Ok(None);
    }
    let asks: Vec<Value> = bodies.iter().flat_map(|b| asks(host, b)).collect();
    let found = worth(&bodies, &player.bridge.batch(&asks)?);
    let Some(here) = player.bridge.position(host)? else { return Ok(None) };
    for (d, at, body) in found {
        let passing = d <= IN_PASSING.1 && story::chart::passes_by(player, here, at, IN_PASSING.0);
        if (d > AT_HAND && !passing) || story::explore::off_limits(player, &level, at) || story::travel::ladder::left_behind(player, at) {
            continue;
        }
        // (Not across a ditch or up a cliff, nor a long way round: the walk is a step aside, or none.)
        if let Some((short, long)) = story::chart::way_there(player, host, here, at)? {
            if short > NEAR.1 {
                leave(player, body, "no way leads there");
                continue;
            }
            if long > ROUND.0 * d + ROUND.1 && !passing {
                player.story.talkers.dead.round.insert(body.who, Instant::now());
                continue;
            }
        }
        if means(player, body.who)?.is_none() {
            if player.state.killers.contains_key(guid(body.who)) && means(player, "")?.is_some() {
                leave(player, body, "only its killer could ask it, and to its killer it does not talk");
                continue;
            }
            log_info!(LOG, "{} lies {d:.0} m off with something to tell, and nobody of the party can cast speak with dead now", body.who);
            player.story.talkers.dead.no_means = Some(Instant::now());
            return Ok(None);
        }
        log_info!(LOG, "{} lies {d:.0} m off and has something to tell ({}): going over", body.who, body.tells);
        player.story.talkers.dead.going = Some((body, Instant::now()));
        return approach(player, host);
    }
    Ok(None)
}

/// How many questions [`asks`] puts about the fixed part of a body.
const BODY_ASKS: usize = 5;

/// The questions that tell whether `body` is worth asking, and where it lies from the host.
fn asks(host: &str, body: &Body) -> Vec<Value> {
    let who = body.who;
    let mut asks = vec![
        json!({ "query": "GetDistanceTo", "args": [host, who, null] }),
        json!({ "query": "IsDead", "args": [who, null] }),
        json!({ "query": "IsTagged", "args": [who, HAS_TALK, null] }),
        json!({ "query": "IsTagged", "args": [who, SPOKEN, null] }),
        json!({ "query": "GetPosition", "args": [who, null, null, null] }),
    ];
    asks.extend(body.told.iter().chain(body.needs).chain(body.moot).map(|flag| json!({ "query": "GetFlag", "args": [flag, NULL, null] })));
    asks
}

/// Reads the answers to [`asks`] for each of `bodies` in turn: those worth asking (dead, with their talk on and not spoken to,
/// something of what they tell not known yet, all they need for it known), with how far off and where each lies, the nearest first.
fn worth(bodies: &[&'static Body], answers: &[Value]) -> Vec<(f64, Pos, &'static Body)> {
    let arg = |k: usize, at: usize| answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.get("args")?.get(at));
    let yes = |k: usize, at: usize| arg(k, at).and_then(Value::as_i64) == Some(1);
    let place = |k: usize| -> Option<Pos> { Some([arg(k, 1)?.as_f64()?, arg(k, 2)?.as_f64()?, arg(k, 3)?.as_f64()?]) };
    let mut out = Vec::new();
    let mut k = 0;
    for body in bodies {
        let flags = k + BODY_ASKS;
        let next = flags + body.told.len() + body.needs.len() + body.moot.len();
        let at = place(k + 4);
        let untold = (0..body.told.len()).any(|j| !yes(flags + j, 2));
        let moot = (0..body.moot.len()).any(|j| yes(flags + body.told.len() + body.needs.len() + j, 2));
        let ready = !moot && (0..body.needs.len()).all(|j| yes(flags + body.told.len() + j, 2));
        if let (Some(d), Some(at)) = (arg(k, 2).and_then(Value::as_f64), at) {
            if yes(k + 1, 1) && yes(k + 2, 2) && !yes(k + 3, 2) && untold && ready {
                out.push((d, at, *body));
            }
        }
        k = next;
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// The ways each of `members` knows by `answers` to the questions of [`means`] (each member's [`WAYS`] in turn): the cheapest
/// way first, and within a way the party's order.
fn known(members: &[String], answers: &[Value]) -> Vec<(String, &'static str)> {
    let yes = |k: usize| answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer("/args/2")).and_then(Value::as_i64) == Some(1);
    WAYS.iter().enumerate().flat_map(|(w, way)| members.iter().enumerate().filter(move |(i, _)| yes(i * WAYS.len() + w)).map(move |(_, m)| (m.clone(), *way))).collect()
}

/// Who of the party can cast speak with dead now, by which way and at what cost: the cheapest way first, never one that brought no
/// talk a short while ago, nor by the one who killed `body` ("" for any): "The corpse seems willing to speak - but not to its killer." None out of the party's means, or in a fight (the spell is
/// no fight's). (Both of a killer's ways to the spell were cast in vain on the cultist in the Counting House's vault, eleven seconds of standing, 2026-12-31.)
fn means(player: &mut Player, body: &str) -> Result<Option<(String, &'static str, Cost)>, BridgeError> {
    if player.state.in_combat() {
        return Ok(None);
    }
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    let members = story::party(player)?;
    let asks: Vec<Value> = members.iter().flat_map(|m| WAYS.iter().map(move |w| json!({ "query": "HasSpell", "args": [m, w, null] }))).collect();
    let killer = player.state.killers.get(guid(body)).cloned();
    for (member, way) in known(&members, &player.bridge.batch(&asks)?) {
        if killer.as_deref() == Some(guid(&member)) {
            continue;
        }
        if player.story.talkers.dead.refused.get(&(member.clone(), way)).is_some_and(|t| t.elapsed() < REFUSED_AGAIN) {
            continue;
        }
        // (The ritual's cost out of a fight is the action alone: no slot is spent, nor written down.)
        let cost = if way == RITUAL { Cost::action() } else { player.combat.costs.of(way) };
        if let Some(paid) = budget::payable(player, &member, way, &cost, 0.0)? {
            return Ok(Some((member, way, paid)));
        }
    }
    Ok(None)
}

/// Has whoever of the party can (see [`means`]) cast speak with dead on `body`, writing down what it costs: who cast it, which way
/// and at what cost, or None when nobody can now.
pub(crate) fn cast(player: &mut Player, body: &str) -> Result<Option<(String, &'static str, Cost)>, BridgeError> {
    let Some((caster, way, cost)) = means(player, body)? else { return Ok(None) };
    player.combat.ledger.charge(&caster, &cost, way);
    player.bridge.use_spell(&caster, way, body)?;
    Ok(Some((caster, way, cost)))
}

/// How long a body asked by the spell is given to begin to answer before the spell is cast again.
const ASKED_AGAIN: Duration = Duration::from_secs(8);
/// How many times a body is asked by the spell for one objective before it is given up (it answers five questions ever).
const TIMES_ASKED: u32 = 3;

/// The body the objective asks was asked by the spell and the talk did not bring the objective about: the spell is cast again, a few
/// times, while no question was asked (one asked, the story tags the body spoken and the spell takes it no more: given up then).
/// (Art Cullagh's body, left after one question of its five, was then talked to every four seconds for a minute: nothing answered.)
pub(crate) fn ask_the_dead(player: &mut Player, o: &Objective) -> Result<Step, BridgeError> {
    if player.story.asked_to_talk.is_some_and(|t| t.elapsed() < ASKED_AGAIN) {
        return Ok(Step::Waited(format!("{}: the body is asked", o.name)));
    }
    let times = if player.story.talks.0 == o.name { player.story.talks.1 + 1 } else { 1 };
    player.story.talks = (o.name, times);
    let spoken = o.guard.iter().map(|body| player.bridge.tagged(body, SPOKEN)).collect::<Result<Vec<bool>, _>>()?.contains(&true);
    if times >= TIMES_ASKED || spoken {
        log_info!(LOG, "{}: the body was asked {times} times (spoken to: {spoken}) and nothing came of it: given up", o.name);
        player.story.give_up_for_nothing(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    }
    player.story.warded.retain(|(name, spell, _)| *name != o.name || *spell != RITUAL);
    Ok(Step::Acted(format!("{}: the body is asked again", o.name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's answer to a question, with its arguments filled in.
    fn ok(args: Value) -> Value {
        json!({ "ok": true, "args": args })
    }

    /// The answers to [`asks`] about `body`: `d` metres off, `dead`, with its talk on or not, spoken to or not, and its flags.
    fn answers(body: &Body, d: f64, state: [bool; 3], told: &[bool], needs: &[bool]) -> Vec<Value> {
        let [dead, talk, spoken] = state.map(i64::from);
        let mut out =
            vec![ok(json!(["host", body.who, d])), ok(json!([body.who, dead])), ok(json!([body.who, HAS_TALK, talk])), ok(json!([body.who, SPOKEN, spoken])), ok(json!([body.who, 1.0, 2.0, 3.0]))];
        out.extend(told.iter().chain(needs).map(|f| ok(json!(["flag", NULL, i64::from(*f)]))));
        out
    }

    #[test]
    fn a_body_is_worth_asking_while_dead_unspoken_and_with_something_untold() {
        let of = |who: &str| bodies::BODIES.iter().find(|b| b.who.starts_with(who)).unwrap_or(&bodies::BODIES[0]);
        let (zealot, collector) = (of("S_CRE_CultistsUndead"), of("S_PLA_TollCollector_001"));
        let pilgrim = of("S_GLO_ChokepointScout");
        assert_eq!(asks("host", zealot).len(), BODY_ASKS + 2);
        // (The zealot told one thing of two: still worth it; the pilgrim far but nearer than nothing; read in turn.)
        let mut said = answers(zealot, 30.0, [true, true, false], &[true, false], &[]);
        said.extend(answers(pilgrim, 12.0, [true, true, false], &[false], &[]));
        let found = worth(&[zealot, pilgrim], &said);
        assert_eq!(found.iter().map(|(d, _, b)| (*d, b.who)).collect::<Vec<_>>(), [(12.0, pilgrim.who), (30.0, zealot.who)]);
        assert_eq!(found[0].1, [1.0, 2.0, 3.0]);
        // (Told all, spoken to, alive, its questions spent: none is worth it.)
        for (state, told) in [([true, true, false], [true, true]), ([true, true, true], [false, false]), ([false, true, false], [false, false]), ([true, false, false], [false, false])] {
            assert!(worth(&[zealot], &answers(zealot, 5.0, state, &told, &[])).is_empty(), "{state:?} {told:?}");
        }
        // (The collector's key is asked of only once the party looks for it.)
        assert!(worth(&[collector], &answers(collector, 5.0, [true, true, false], &[false], &[false])).is_empty());
        assert_eq!(worth(&[collector], &answers(collector, 5.0, [true, true, false], &[false], &[true])).len(), 1);
        // (A body not in this level answers nothing.)
        assert!(worth(&[zealot], &vec![json!({ "ok": false, "args": null }); BODY_ASKS + 2]).is_empty());
    }

    #[test]
    fn the_cheapest_way_of_the_party_is_taken_first() {
        let members = ["wyll".to_string(), "shadowheart".to_string()];
        // (Wyll wears the amulet; Shadowheart knows the cleric's spell, a ritual: hers is cast, the amulet kept for later.)
        let has = |member: &str, way: &str| (member == "wyll" && way.contains("Amulet")) || (member == "shadowheart" && way == RITUAL);
        let said: Vec<Value> = members.iter().flat_map(|m| WAYS.iter().map(move |w| ok(json!([m, w, i64::from(has(m, w))])))).collect();
        assert_eq!(known(&members, &said), [("shadowheart".to_string(), RITUAL), ("wyll".to_string(), WAYS[2])]);
        // (At the ninth level Wyll whispers to the dead himself, at will.)
        let said: Vec<Value> = members.iter().flat_map(|m| WAYS.iter().map(move |w| ok(json!([m, w, i64::from(has(m, w) || (m == "wyll" && *w == WAYS[0]))])))).collect();
        assert_eq!(known(&members, &said).first(), Some(&("wyll".to_string(), WAYS[0])));
    }
}
