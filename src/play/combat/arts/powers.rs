//! The powers the tadpoles give, beside the flight ([`super::reach`]), those that strike a crowd (`blasts`: the mind blast, the
//! black hole) and those taken as reactions (the menus'): each takes the action, so each is used where it does more than the blows
//! it costs. (What each does is in the game's data; bg3.wiki/wiki/Illithid_powers.)
//! - before any blow ([`first`]): half of one's own life given to one of the party down or nearly, by one with life to spare; a
//!   strong enemy laid open to every kind of harm (perilous stakes), its guard and its will broken (imperil); a crowd frightened out
//!   of its aim (stage fright) or thrown off (repulsor); the concentrated blast, where the mind it empties held nothing but a
//!   guidance and the cantrip the action would go to does less;
//!   and, where the party stands gathered in a fight of many, the sphere in which no action costs ([`SANCTUARY`]); a warlock of the fifth level
//!   takes the overload up at once, its beams each carrying the die (2026-12-21, "make sure every party member have the codes to utilise illithid powers during battle");
//!   (the Displacer Beast is left alone on purpose: it is a polymorph that blocks every spell, `TAD_DISPLACER_BEAST` of the game's data);
//! - where nothing is within reach this turn ([`idle`]): the mind's overload (a die of psychic harm more with every blow for ten
//!   turns), the thralls' shield on whoever is hurt most, a guidance taken up for that blast to feed on.
//!
//! (The concentrated blast was the first power the second host had to cast, and was cast in none of his fights: nothing here knew
//! its name, 2026-12-18. It asks for a spell kept in mind and ends it: three dice of six that miss nobody, against the one die in
//! ten of an eldritch blast that hits two times in three. A warlock of the fourth level keeps nothing in mind worth more than that
//! but a hex, and a guidance costs no slot: the blast is fed guidances alone.)

use serde_json::{json, Value};

use crate::bridge::osi::{flat_distance, guid, same};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::budget::Cost;
use crate::play::combat::tactics::{self, Foe};
use crate::play::combat::{blasts, budget, can_cast, cast, closing, Turn, BESIDE, LOG};
use crate::play::state::Cast;
use crate::play::{story, Player, Step};

/// A mind flayer's meal, by the game's data: that of one of the party who has become one (five dice of ten and fifty more), and that of the
/// Emperor and his kind (ten dice of ten). Either gives six dice of six of life back and is had once a turn, off one who cannot help it.
pub(super) const MEALS: [&str; 2] = ["Target_ExtractBrain_Player_Mindflayer", "Target_ExtractBrain_Mindflayer"];
/// What has one lie open to it, by the game's groups of statuses: to one of the party the first four, to the others the first alone.
const HELPLESS: [&str; 4] = ["SG_Stunned", "SG_Unconscious", "SG_Prone", "SG_Sleeping"];
/// About what the meal takes, in hit points: of one with fewer the rest is wasted.
const MEAL: i64 = 65;
/// Half of one's own life given to another.
pub(super) const TRANSFUSE: &str = "Target_TAD_TransfuseHealth";
/// An enemy laid open to every kind of harm for three turns.
pub(super) const STAKES: &str = "Target_TAD_PerilousStakes";
/// An enemy's guard and saving throws brought down for five turns.
pub(super) const IMPERIL: &str = "Target_TAD_Imperil";
/// Enemies within six metres of a spot strike wide for three turns.
pub(super) const FRIGHT: &str = "Target_StageFright";
/// Everybody within six metres thrown back.
pub(super) const REPULSOR: &str = "Shout_Repulsor";
/// A die of psychic harm more with every blow for ten turns.
pub(super) const OVERLOAD: &str = "Shout_TAD_PsionicOverload";
/// A shield of ten hit points that stuns those about it when it breaks.
pub(super) const SHIELD: &str = "Target_TAD_ShieldOfThralls";
/// A sphere of three metres on the ground for three turns, in which whoever of the party stands acts at no cost of action or bonus action
/// (the status `TAD_MIND_SANCTUARY` of the game's data: `ActionResourceConsumeMultiplier(ActionPoint,0,0)`), once a rest.
pub(super) const SANCTUARY: &str = "Target_TAD_MindSanctuary";
/// Three dice of four of life for an ally within eighteen metres, who is not downed for three turns (the game's `SURVIVAL_INSTINCT`): what
/// Omeluum gives for the tadpole's story, once a short rest.
pub(super) const INSTINCT: &str = "Target_SurvivalInstinct";
/// The status it leaves.
const INSTINCT_STATUS: &str = "SURVIVAL_INSTINCT";
/// An enemy's wits taken, and life with them.
pub(super) const ABSORB: &str = "Target_TAD_AbsorbIntellect";
/// Three dice of psychic harm that miss nobody, at one within nine metres, from one who keeps a spell in mind: which ends with it.
pub(super) const BLAST: &str = "Target_TAD_ConcentratedBlast";
/// The guidance (a cantrip kept in mind: no slot goes with it when the blast ends it), and the status it leaves on whom it is given.
pub(super) const GUIDANCE: (&str, &str) = ("Target_Guidance", "GUIDANCE");
/// The status the overload leaves, and the thralls' shield.
const STATUS: (&str, &str) = ("TAD_PSIONIC_OVERLOAD", "TAD_SHIELD_OF_THRALLS");
/// The marks a mind is kept for by whoever knows one (a bonus action's, and worth the whole fight): no guidance is taken up in their
/// place.
const MARKS: [&str; 3] = ["Target_Hex_Dexterity", "Target_Hex_Wisdom", "Target_HuntersMark"];
/// The warlock's cantrip: as many beams as its caster's level gives, each with the caster's charm added.
const ELDRITCH: &str = "Projectile_EldritchBlast";

/// How far most of the powers reach, in metres.
const REACH: f64 = 9.0;
/// How far about a spot, or about oneself, the powers against a crowd tell.
const CROWD: f64 = 6.0;
/// How many make a crowd.
const MANY: usize = 3;
/// How far the instinct reaches (less a step), and the share of its life below which an ally is given it.
const INSTINCT_AT: (f64, f64) = (17.0, 0.5);
/// The same share where the giver has an enemy to strike. (Beside the Farslayer, wounded and blinded, Astarion gave his action to Jaheira at 46 % of her life, 2026-12-31.)
const INSTINCT_IN_REACH: f64 = 0.25;
/// The radius of the sanctuary about its caster, in metres.
const SANCTUARY_RADIUS: f64 = 3.0;
/// How many of the party (the caster among them) stand in the sanctuary at the least, and how many enemies make a fight it is cast for.
const SANCTUARY_WORTH: (usize, usize) = (2, 3);
/// How many enemies make a fight long enough for a warlock to spend an action on the overload (its beams carry the die: two or three a turn).
const LONG_FIGHT: usize = 3;
/// How far off a crowd is frightened.
const FAR: f64 = 18.0;
/// How much of its life another has left at most to be given half of one's own.
const DYING: f64 = 0.1;
/// How much life one has left at least to give half of it: the share, and the hit points.
const GIVER: (f64, f64) = (0.55, 80.0);
/// How many hit points an enemy has at least to be worth a turn spent on laying it open.
const STRONG: i64 = 110;
/// What the blast does: the mean of its three dice of six, and the most hit points it fells nine times in ten.
const BLAST_HARM: (f64, i64) = (10.5, 7);
/// How often a cantrip hits: as a rule, and with an enemy at its caster's side (the worse of two rolls).
const HITS: (f64, f64) = (0.65, 0.42);
/// What a cantrip does when it hits: each beam of an eldritch blast, its caster's charm added, and each die of another.
const CANTRIP: (f64, f64) = (9.5, 5.5);
/// How near an enemy stands to spoil a caster's aim, in metres.
const AT_ITS_SIDE: f64 = 2.0;

/// What the cantrip of a caster of `level` is expected to do with the action: as many beams or dice as the level gives (two from the
/// fifth, three from the tenth), each hitting as often as a cantrip does (`pressed`: with an enemy at the caster's side).
fn cantrip_harm(level: i64, eldritch: bool, pressed: bool) -> f64 {
    let times = match level {
        ..=4 => 1.0,
        5..=9 => 2.0,
        _ => 3.0,
    };
    times * if eldritch { CANTRIP.0 } else { CANTRIP.1 } * if pressed { HITS.1 } else { HITS.0 }
}

/// Whether the blast is worth the action to one whose mind holds nothing dearer, at an enemy of `hp` hit points: it is all but
/// sure to fell it, the caster is silenced (the blast takes no words, the cantrip does), or it does more than the cantrip (`plain`:
/// what that is expected to do; who is no caster strikes with a weapon, which does more).
fn worth(hp: i64, silenced: bool, plain: Option<f64>) -> bool {
    hp <= BLAST_HARM.1 || silenced || plain.is_some_and(|plain| BLAST_HARM.0 > plain)
}

/// Whom of `foes` the blast is aimed at: the strongest of those it is all but sure to fell, else the weakest, of those in sight and
/// awake within its reach.
fn blasted(foes: &[Foe]) -> Option<&Foe> {
    let near = || foes.iter().filter(|e| e.seen && !e.asleep && e.distance <= REACH);
    near().filter(|e| e.hp <= BLAST_HARM.1).max_by_key(|e| e.hp).or_else(|| near().min_by_key(|e| e.hp))
}

/// The event at which the caster of these `casts` (its last few, oldest first) gave a guidance it may keep in mind yet: none where
/// it has since cast something else kept in mind (`minded` tells of a spell whether it is), or the blast (which ended it, or was
/// refused: the mind was on nothing).
fn guided_at(casts: &[Cast], minded: impl Fn(&str) -> bool) -> Option<i64> {
    let at = casts.iter().rposition(|c| !c.refused && c.spell == GUIDANCE.0)?;
    casts[at + 1..].iter().all(|c| c.spell != BLAST && (c.refused || !minded(&c.spell))).then(|| casts[at].seq)
}

/// Whether `who` keeps its mind on a guidance, and so on nothing dearer, as far as can be told: the one it took up in this fight
/// for the blast's sake (see [`idle`]: on itself, and there while its status is), or one given before the fight that somebody of
/// the party still has (it was the last of the party to give one, and has cast nothing else to keep in mind since).
fn guiding(player: &mut Player, who: &str) -> Result<bool, BridgeError> {
    let own = (guid(who).to_string(), GUIDANCE.0.to_string());
    if player.combat.used.contains(&own) {
        if player.bridge.has_status(who, GUIDANCE.1)? {
            return Ok(true);
        }
        // (Broken by a blow, worn off, or ended by another spell: the mind is on that, or on nothing.)
        player.combat.used.remove(&own);
        return Ok(false);
    }
    // (What it cast in this fight to keep in mind is dearer than the blast: a hold, a blessing.)
    if player.combat.concentrating.contains(guid(who)) {
        return Ok(false);
    }
    let members = story::party(player)?;
    let costs = &player.combat.costs;
    let given = |member: &str| player.state.casts.get(guid(member)).and_then(|casts| guided_at(casts, |spell| costs.of(spell).concentration));
    let Some(mine) = given(who) else { return Ok(false) };
    if members.iter().filter(|m| !same(m, who)).any(|m| given(m).is_some_and(|theirs| theirs > mine)) {
        return Ok(false);
    }
    for member in &members {
        if player.bridge.has_status(member, GUIDANCE.1)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the game refused `who` the last `spell` it is known to have been ordered (among its last few casts): not ordered again
/// while that is remembered, whatever the reason was (a turn went by on each try).
pub(in crate::play::combat) fn refused_last(player: &Player, who: &str, spell: &str) -> bool {
    player.state.casts.get(guid(who)).and_then(|casts| casts.iter().rev().find(|c| c.spell == spell)).is_some_and(|c| c.refused)
}

/// Whether `who` blasts an enemy of `hp` hit points now: the game did not refuse its last blast, its mind is on a guidance, the
/// blast is [`worth`] the action, and no spell of its own strikes a crowd this turn (which does more than either).
fn blasts_now(player: &mut Player, who: &str, t: &Turn, foes: &[Foe], hp: i64) -> Result<bool, BridgeError> {
    if refused_last(player, who, BLAST) || !guiding(player, who)? {
        return Ok(false);
    }
    let plain = if tactics::caster(who) {
        let eldritch = t.knows.as_ref().is_some_and(|known| known.contains(&ELDRITCH));
        let pressed = foes.iter().any(|e| !e.asleep && e.distance <= AT_ITS_SIDE);
        Some(cantrip_harm(player.bridge.level(who)?.unwrap_or(1), eldritch, pressed))
    } else {
        None
    };
    Ok(worth(hp, t.silenced, plain) && blasts::best(player, who, t, foes)?.is_none())
}

/// Whom of the party the instinct is given: the one worst hurt of those alive within its reach, with less than half their life left (each one's
/// share of it and how far off they stand, or None where that is not known); less than [`INSTINCT_IN_REACH`] of it where the giver has an enemy to strike (`strikes`).
fn eased(states: &[Option<(f64, f64)>], strikes: bool) -> Option<usize> {
    let least = if strikes { INSTINCT_IN_REACH } else { INSTINCT_AT.1 };
    states
        .iter()
        .enumerate()
        .filter_map(|(at, s)| s.filter(|(share, apart)| *share > 0.0 && *share < least && *apart <= INSTINCT_AT.0).map(|(share, _)| (at, share)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(at, _)| at)
}

/// Whether `apart` (how far each friend of the caster stands from it, in metres) puts enough of the party, the caster counted, within the sanctuary.
fn gathered(apart: &[f64]) -> bool {
    1 + apart.iter().filter(|d| **d <= SANCTUARY_RADIUS).count() >= SANCTUARY_WORTH.0
}

/// Whom of the `helpless` a mind flayer feeds on: the one the meal takes the most of, the nearest of those alike.
fn meal<'a>(helpless: &[&'a Foe]) -> Option<&'a Foe> {
    helpless.iter().copied().max_by(|a, b| a.hp.min(MEAL).cmp(&b.hp.min(MEAL)).then(b.distance.total_cmp(&a.distance)))
}

/// Has `who`, a mind flayer, feed on one of `foes` who lies stunned (or prone, to one of the party who has become one), walking up to it
/// first within the turn's `movement`; the step, or None where nobody lies so within reach. (A Tav who had become one struck its way through
/// the High Hall with a barbarian's axe, some thirty hit points a turn, beside those the cleric and the monk had laid out, and the Emperor
/// likewise: nothing here knew of it, 2026-12-22.)
pub(in crate::play::combat) fn feast(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64) -> Result<Option<Step>, BridgeError> {
    for (spell, groups) in [(MEALS[0], &HELPLESS[..]), (MEALS[1], &HELPLESS[..1])] {
        let Some(cost) = can_cast(player, who, t, spell, 0.0)? else { continue };
        if refused_last(player, who, spell) {
            continue;
        }
        let near: Vec<&Foe> = foes.iter().filter(|e| e.seen && e.distance <= movement + tactics::MELEE_REACH && !t.out_of_reach.contains(&e.name)).collect();
        let asks: Vec<Value> = near.iter().flat_map(|e| groups.iter().map(|g| json!({ "query": "HasActiveStatusWithGroup", "args": [e.name, g, null] }))).collect();
        let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)? };
        let lies = |at: usize| answers.iter().skip(at * groups.len()).take(groups.len()).any(|a| a.pointer("/args/2").and_then(Value::as_i64) == Some(1));
        let helpless: Vec<&Foe> = near.iter().enumerate().filter(|(at, _)| lies(*at)).map(|(_, e)| *e).collect();
        let Some(prey) = meal(&helpless) else { continue };
        if prey.distance > 2.0 * BESIDE && !t.stepped.contains(&prey.name) {
            t.stepped.push(prey.name.clone());
            if closing::walk_nearer(player, who, t, &prey.name, prey.at, prey.distance, BESIDE, movement)? {
                return Ok(Some(Step::Acted(format!("walked up to {}, who lies helpless", prey.name))));
            }
        }
        if prey.distance > tactics::MELEE_REACH {
            continue;
        }
        log_info!(LOG, "{who} feeds on {}, who lies helpless ({} hit points)", prey.name, prey.hp);
        cast(player, who, t, spell, &cost, &prey.name)?;
        return Ok(Some(Step::Acted(format!("fed on {}", prey.name))));
    }
    Ok(None)
}

/// The stage fright `who` spreads in the middle of the thickest crowd, if it can and there is one: it frightens enemies alone, and whoever of the party stands
/// among them is none the worse.
fn fright(player: &Player, who: &str, t: &Turn, foes: &[Foe]) -> Result<Option<(&'static str, String, Cost)>, BridgeError> {
    if refused_last(player, who, FRIGHT) {
        return Ok(None);
    }
    let Some(cost) = can_cast(player, who, t, FRIGHT, 0.0)? else { return Ok(None) };
    let crowd = foes.iter().filter(|e| e.seen && e.distance <= FAR).map(|e| (foes.iter().filter(|o| flat_distance(o.at, e.at) <= CROWD).count(), e)).max_by_key(|(n, _)| *n);
    Ok(crowd.filter(|(n, _)| *n >= MANY).map(|(_, middle)| (FRIGHT, middle.name.clone(), cost)))
}

/// The power `who` uses before any blow, whom on and what it costs, if one is worth the action now.
pub(in crate::play::combat) fn first(player: &mut Player, who: &str, t: &Turn, foes: &[Foe]) -> Result<Option<(&'static str, String, Cost)>, BridgeError> {
    if let Some(cost) = can_cast(player, who, t, TRANSFUSE, 0.0)? {
        let members = story::party(player)?;
        let names: Vec<&str> = members.iter().map(String::as_str).collect();
        let states = tactics::healths(player, who, &names)?;
        let own = members.iter().zip(&states).find(|(m, _)| same(m, who)).and_then(|(_, s)| *s);
        if own.is_some_and(|(share, _, max)| share >= GIVER.0 && share * max >= GIVER.1) {
            let dying = members.iter().zip(&states).filter(|(m, _)| !same(m, who)).find(|(_, s)| s.is_some_and(|(share, d, _)| share <= DYING && d <= REACH));
            if let Some((ally, _)) = dying {
                return Ok(Some((TRANSFUSE, ally.clone(), cost)));
            }
        }
    }
    // (Before it comes to the half of one's life given up: the ally is eased and cannot fall for three turns.)
    if let Some(cost) = can_cast(player, who, t, INSTINCT, 0.0)? {
        if !refused_last(player, who, INSTINCT) {
            let members = story::party(player)?;
            let names: Vec<&str> = members.iter().map(String::as_str).collect();
            let states = tactics::healths(player, who, &names)?;
            let hurt: Vec<Option<(f64, f64)>> = states.iter().map(|s| s.map(|(share, apart, _)| (share, apart))).collect();
            let strikes = foes.iter().any(|e| e.seen && !e.asleep && e.distance <= tactics::MELEE_REACH);
            if let Some(ally) = eased(&hurt, strikes).map(|at| members[at].clone()) {
                if !player.bridge.has_status(&ally, INSTINCT_STATUS)? {
                    return Ok(Some((INSTINCT, ally, cost)));
                }
            }
        }
    }
    if let Some(strong) = foes.iter().filter(|e| e.seen && !e.asleep && e.distance <= REACH && e.hp >= STRONG).max_by_key(|e| e.hp) {
        for power in [STAKES, IMPERIL] {
            if let Some(cost) = can_cast(player, who, t, power, 0.0)? {
                return Ok(Some((power, strong.name.clone(), cost)));
            }
        }
    }
    // (By a caster with nothing left to throw at them: two blows with their dice, or a blast, do more. The sorcerer opened the fight for Moonrise's gate with it,
    // nine enemies in sight and every slot unspent, 2026-12-23.)
    if tactics::caster(who) && budget::slots(player, who)?.0 < 1.0 {
        if let Some(found) = fright(player, who, t, foes)? {
            return Ok(Some(found));
        }
    }
    if foes.iter().filter(|e| !e.asleep && e.distance <= CROWD).count() > MANY {
        if let Some(cost) = can_cast(player, who, t, REPULSOR, 0.0)? {
            // (It throws back friends as well: only by one who stands alone among them.)
            let here = player.bridge.position(who)?.unwrap_or_default();
            if tactics::friends(player, who, foes)?.iter().filter(|f| flat_distance(**f, here) <= CROWD).count() <= 1 {
                return Ok(Some((REPULSOR, who.to_string(), cost)));
            }
        }
    }
    // (The party gathered, and a fight of many: the sphere about the caster, in which the action of each costs nothing.)
    if foes.iter().filter(|e| e.seen && !e.asleep).count() >= SANCTUARY_WORTH.1 && !refused_last(player, who, SANCTUARY) {
        if let Some(cost) = can_cast(player, who, t, SANCTUARY, 0.0)? {
            let here = player.bridge.position(who)?.unwrap_or_default();
            if gathered(&tactics::friends(player, who, foes)?.iter().map(|f| flat_distance(*f, here)).collect::<Vec<f64>>()) {
                return Ok(Some((SANCTUARY, who.to_string(), cost)));
            }
        }
    }
    if let Some(cost) = can_cast(player, who, t, BLAST, 0.0)? {
        if let Some((enemy, hp)) = blasted(foes).map(|e| (e.name.clone(), e.hp)) {
            if blasts_now(player, who, t, foes, hp)? {
                return Ok(Some((BLAST, enemy, cost)));
            }
        }
    }
    Ok(None)
}

/// The power `who` uses where nothing is within its reach this turn, whom on and what it costs, if it has one.
pub(in crate::play::combat) fn idle(player: &mut Player, who: &str, t: &Turn, foes: &[Foe]) -> Result<Option<(&'static str, String, Cost)>, BridgeError> {
    if let Some(cost) = can_cast(player, who, t, ABSORB, 0.0)? {
        if let Some(enemy) = foes.iter().filter(|e| e.seen && !e.asleep && e.distance <= REACH).max_by_key(|e| e.hp) {
            return Ok(Some((ABSORB, enemy.name.clone(), cost)));
        }
    }
    if let Some(found) = fright(player, who, t, foes)? {
        return Ok(Some(found));
    }
    // (Every blow of one who strikes three times a turn, or a warlock's beams, which carry its die each: not a caster's one spell. Only here, where the action has nothing better to go to: it
    // brings a warlock five points a turn for the twenty of the beams it costs. Wyll spent his first turn on it with four of the Foundry's Banites before him, 2026-12-31.)
    let beams = t.knows.as_ref().is_some_and(|known| known.contains(&ELDRITCH)) && player.bridge.level(who)?.unwrap_or(1) >= 5;
    // (Nor against what no thought hurts: the Steel Watch's machines.)
    let feel = |e: &&Foe| !e.asleep && player.combat.sums.sheet(&e.name).takes("Psychic", true) > 0.0;
    if (beams || !tactics::caster(who)) && foes.iter().filter(feel).count() >= LONG_FIGHT {
        if let Some(cost) = can_cast(player, who, t, OVERLOAD, 0.0)? {
            if !player.bridge.has_status(who, STATUS.0)? && !refused_last(player, who, OVERLOAD) {
                return Ok(Some((OVERLOAD, who.to_string(), cost)));
            }
        }
    }
    if let Some(cost) = can_cast(player, who, t, SHIELD, 0.0)? {
        let members = story::party(player)?;
        let names: Vec<&str> = members.iter().map(String::as_str).collect();
        let states = tactics::healths(player, who, &names)?;
        let mut near: Vec<(f64, &String)> =
            members.iter().zip(states).filter_map(|(m, s)| s.filter(|(share, d, _)| *share > 0.0 && (*d <= REACH || same(m, who))).map(|(share, ..)| (share, m))).collect();
        // (Whom the fight is fought for first, then the worst hurt: the Emperor's shield went on Shadowheart while he made for the crown
        // alone, 2026-12-17.)
        let kept = player.story.current().map_or(&[][..], |o| o.guard);
        near.sort_by(|a, b| kept.iter().any(|k| same(k, b.1)).cmp(&kept.iter().any(|k| same(k, a.1))).then(a.0.total_cmp(&b.0)));
        for (_, ally) in near {
            if !player.bridge.has_status(ally, STATUS.1)? {
                return Ok(Some((SHIELD, ally.clone(), cost)));
            }
        }
    }
    // A caster with the blast and nothing in mind takes up a guidance on itself: the action goes unspent otherwise, and the blast
    // has what it feeds on once an enemy is within its reach. (Not one who strikes with a weapon: its action is the dash that
    // brings it there. Nor one with a mark to lay: its mind is for that.)
    let feeds = t.knows.as_ref().is_some_and(|known| known.contains(&BLAST) && !MARKS.iter().any(|mark| known.contains(mark)));
    if feeds && tactics::caster(who) && foes.iter().any(|e| !e.asleep) {
        if let Some(cost) = can_cast(player, who, t, GUIDANCE.0, 0.0)? {
            if !refused_last(player, who, GUIDANCE.0) && !guiding(player, who)? {
                // (Written down under its own name: a cast the game refuses is taken off again with the rest, see `settled`. And not
                // as something kept in mind: whatever else the caster would keep there is worth more, and is free to end it.)
                player.combat.used.insert((guid(who).to_string(), GUIDANCE.0.to_string()));
                return Ok(Some((GUIDANCE.0, who.to_string(), Cost { concentration: false, ..cost })));
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy of this name and these hit points, this far off.
    fn foe(name: &str, hp: i64, distance: f64) -> Foe {
        Foe { name: name.into(), distance, hp, seen: true, at: [distance, 0.0, 0.0], asleep: false, controller: false, level: 1, whole: 1, guard: 0 }
    }

    /// A cast of `spell` at the event `seq`.
    fn cast(seq: i64, spell: &str, refused: bool) -> Cast {
        Cast { seq, spell: spell.into(), refused, at: std::time::Instant::now() }
    }

    #[test]
    fn the_blast_is_worth_the_action_where_the_cantrip_does_less() {
        // (A warlock of the fourth level: one beam, 9.5 two times in three, against 10.5 that miss nobody.)
        assert!(worth(40, false, Some(cantrip_harm(4, true, false))));
        // (From the fifth level two beams do more, unless an enemy stands at the caster's side.)
        assert!(!worth(40, false, Some(cantrip_harm(5, true, false))) && worth(40, false, Some(cantrip_harm(5, true, true))));
        assert!(!worth(40, false, Some(cantrip_harm(10, true, true))), "three beams do more even so");
        // (A cleric's sacred flame never does as much.)
        assert!(worth(40, false, Some(cantrip_harm(9, false, false))));
        assert!(worth(7, false, Some(cantrip_harm(12, true, false))), "what it is all but sure to fell");
        assert!(worth(40, true, Some(cantrip_harm(12, true, false))), "silenced: the cantrip takes words");
        assert!(!worth(40, false, None) && worth(5, false, None), "who strikes with a weapon blasts only what falls to it");
    }

    #[test]
    fn a_mind_flayer_feeds_where_the_meal_takes_the_most() {
        let foes = [foe("goblin", 9, 1.0), foe("guard", 70, 8.0), foe("patrol", 90, 4.0)];
        let all: Vec<&Foe> = foes.iter().collect();
        assert_eq!(meal(&all).map(|e| e.name.as_str()), Some("patrol"), "either gives a whole meal: the nearer");
        assert_eq!(meal(&all[..2]).map(|e| e.name.as_str()), Some("guard"), "a goblin is a waste of it");
        assert_eq!(meal(&[]), None);
    }

    #[test]
    fn the_instinct_goes_to_the_worst_hurt_within_its_reach() {
        assert_eq!(eased(&[Some((0.9, 0.0)), Some((0.4, 5.0)), Some((0.2, 8.0)), None], false), Some(2), "the worst hurt");
        assert_eq!(eased(&[Some((0.9, 0.0)), Some((0.6, 3.0))], false), None, "nobody is hurt enough");
        assert_eq!(eased(&[Some((0.2, 30.0)), Some((0.45, 16.0))], false), Some(1), "the one out of reach is passed by");
        assert_eq!(eased(&[Some((0.0, 2.0))], false), None, "one already down is for the others' healing");
        assert_eq!(eased(&[Some((0.9, 0.0)), Some((0.46, 5.0))], true), None, "an enemy in reach is struck instead");
        assert_eq!(eased(&[Some((0.9, 0.0)), Some((0.2, 5.0))], true), Some(1), "but for one at death's door");
    }

    #[test]
    fn the_sanctuary_is_cast_where_the_party_is_gathered_about_the_caster() {
        assert!(gathered(&[2.0]), "the caster and one beside it");
        assert!(gathered(&[10.0, 2.5, 3.0]));
        assert!(!gathered(&[]), "the caster alone");
        assert!(!gathered(&[3.5, 8.0]), "the others out of the sphere");
    }

    #[test]
    fn the_blast_goes_to_what_it_fells_else_to_the_weakest_in_reach() {
        let mut foes = vec![foe("ogre", 59, 6.0), foe("goblin", 7, 8.0), foe("worg", 3, 4.0), foe("archer", 2, 12.0)];
        assert_eq!(blasted(&foes).map(|e| e.name.as_str()), Some("goblin"), "the strongest of those it fells: nothing of it is wasted");
        foes.retain(|e| e.hp > 7 || e.distance > REACH);
        assert_eq!(blasted(&foes).map(|e| e.name.as_str()), Some("ogre"), "the archer is out of its reach");
        foes[0].asleep = true;
        assert_eq!(blasted(&foes), None, "nobody asleep is woken with it");
        let mut unseen = foe("shaman", 20, 5.0);
        unseen.seen = false;
        assert_eq!(blasted(&[unseen]), None);
    }

    #[test]
    fn a_guidance_is_kept_in_mind_until_something_else_is() {
        let minded = |spell: &str| spell == "Target_HoldPerson" || spell == GUIDANCE.0;
        let casts = vec![cast(10, ELDRITCH, false), cast(20, GUIDANCE.0, false), cast(30, ELDRITCH, false)];
        assert_eq!(guided_at(&casts, minded), Some(20), "a cantrip since ends nothing");
        let mut held = casts.clone();
        held.push(cast(40, "Target_HoldPerson", false));
        assert_eq!(guided_at(&held, minded), None, "the hold took its place");
        held[3].refused = true;
        assert_eq!(guided_at(&held, minded), Some(20), "a hold the game refused took nothing");
        let mut spent = casts.clone();
        spent.push(cast(40, BLAST, false));
        assert_eq!(guided_at(&spent, minded), None, "the blast ended it");
        spent[3].refused = true;
        assert_eq!(guided_at(&spent, minded), None, "a blast refused: the mind was on nothing");
        spent.push(cast(50, GUIDANCE.0, false));
        assert_eq!(guided_at(&spent, minded), Some(50), "given anew");
        assert_eq!(guided_at(&[cast(5, GUIDANCE.0, true)], minded), None, "one refused was never given");
        assert_eq!(guided_at(&[], minded), None);
    }

    #[test]
    fn the_blast_s_numbers_are_those_of_three_dice_of_six() {
        // (216 throws of three dice: 20 of them come to six or less.)
        let mut short = 0;
        for a in 1..=6 {
            for b in 1..=6 {
                for c in 1..=6 {
                    short += i64::from(a + b + c < BLAST_HARM.1);
                }
            }
        }
        assert_eq!(short, 20);
        assert!((BLAST_HARM.0 - 3.0 * 3.5).abs() < f64::EPSILON && short * 10 < 216, "felled nine times in ten");
    }
}
