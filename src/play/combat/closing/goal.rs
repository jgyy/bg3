//! A fight's walk to what the story wants under fire: what the objective uses, gets to or breaks.

use super::super::arts;
use super::super::kit;
use super::super::{classes, things};
use super::*;
use crate::log_warning;
use crate::play::story::walkthrough::{Done, Goal};

/// How near what the objective uses in a fight `who` has to be for the order to use it, in metres.
const USE_FROM: f64 = 3.0;
/// How near a thing the objective breaks in a fight `who` has to be to strike it, in metres.
const STRIKE_FROM: f64 = 2.0;
/// The longest a blow at a thing is waited for, in the game's time: the game may tell nothing of it.
const AT_A_THING: Duration = Duration::from_secs(5);

/// Whether `who` is the one to cast `o`'s spell (on `item`, where one is given): it knows the spell.
pub(in crate::play::combat) fn casts_there(player: &Player, who: &str, o: &Objective, item: Option<&str>) -> Result<bool, BridgeError> {
    for &(spell, on) in o.casts {
        if item.is_none_or(|item| on == item) && player.bridge.has_spell(who, spell)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The spells an objective's fight needs that lay hold of somebody for many turns, each with the status it leaves on them.
const LASTS: [(&str, &str); 1] = [("Target_DominatePerson", "DOMINATE_PERSON")];

/// Casts the spell the objective's fight needs cast (see [`Objective::casts`]), by whoever of the party has it, walked
/// up to within its range first; the step taken, if one was.
pub(in crate::play::combat) fn story_cast(player: &mut Player, who: &str, t: &mut Turn, objective: Option<&'static Objective>, movement: f64) -> Result<Option<Step>, BridgeError> {
    // (Cast again as the hold of the crown was made good, a fifth of a second after the way into the mind stood open, it had the story pause the fight a second time, and nothing goes on
    // with it: a won battle stood still for three minutes, 2026-12-26.)
    if channel::made_good(player, who, objective)? {
        return Ok(Some(Step::Waited("the hold is made good: what comes of it plays".into())));
    }
    for &(spell, on) in objective.map_or(&[][..], |o| o.casts) {
        if !player.bridge.has_spell(who, spell)? {
            continue;
        }
        // (Who is won over stays so for ten turns: the spell again would be wasted on them.)
        let holds = match LASTS.iter().find(|(lasting, _)| *lasting == spell) {
            Some((_, status)) => player.bridge.has_status(on, status)? || player.bridge.is("IsDead", on)? || !player.bridge.is("IsInCombat", on)?,
            None => false,
        };
        if holds {
            continue;
        }
        let cost = player.combat.costs.of(spell);
        let turn_has = (!cost.action || t.actions > 0) && (!cost.bonus || t.bonus > 0);
        let Some(paid) = budget::payable(player, who, spell, &cost, 0.0)?.filter(|_| turn_has) else { continue };
        let (Some(at), Some(d)) = (player.bridge.position(on)?, player.bridge.distance(who, on)?) else { continue };
        let range = paid.range.unwrap_or(tactics::SPELL_RANGE);
        // (A mind is laid hold of only where it is seen: round a corner, half the way there is walked first.)
        let hidden = LASTS.iter().any(|(lasting, _)| *lasting == spell) && !player.bridge.sees(who, on)?;
        if d > range || hidden {
            if walk_nearer(player, who, t, on, at, d, if hidden { (d / 2.0).min(range - 1.0) } else { range - 1.0 }, movement)? {
                return Ok(Some(Step::Acted(format!("walked towards {on}, to cast {spell}"))));
            }
            continue;
        }
        log_info!(LOG, "{who} casts {spell} on {on}");
        cast(player, who, t, spell, &paid, on)?;
        return Ok(Some(Step::Acted(format!("cast {spell}"))));
    }
    Ok(None)
}

/// How near the place it is cast at the story's spell is cast from, in metres (the crown's compulsion reaches six).
const CAST_NEAR: f64 = 5.0;
/// How much nearer the place made for one of the party may be than the one it escorts, in metres.
const ESCORT: f64 = 8.0;
/// How far off what is made for is flown to rather than walked to, in metres.
const WORTH_A_FLIGHT: f64 = 12.0;
/// How far below the middle of a place to get to (a room's box) its floor may lie, in metres.
const FLOOR_BELOW: f64 = 3.5;
/// How near it a cantrip is cast at it from, in metres (a fire bolt reaches eighteen).
const CANTRIP_FROM: f64 = 15.0;

/// Whether the blows left of the attack begun this turn are for the thing `o` has broken: its first was, and the thing stands.
pub(in crate::play::combat) fn goes_on(t: &Turn, o: &Objective) -> bool {
    matches!(o.goal, Goal::Attack(thing) if t.blows > 0 && t.out_of_reach.iter().any(|far| far == thing))
}

/// Makes for what the objective uses in the fight (or the place it gets to, or the thing it breaks), as far as the turn's movement goes
/// along the map's way, blows or no blows (the way out is what matters), dashing first where it is farther off than that: ordered the
/// long walk at once, the party moved a few metres a turn to the astral portal and fell short of it. A thing to break is struck once
/// beside it. None once it is within reach (the order uses it then), or where the turn has no walk left.
pub(in crate::play::combat) fn make_for(player: &mut Player, who: &str, t: &mut Turn, o: &Objective, movement: f64) -> Result<Option<Step>, BridgeError> {
    let (item, reach, strike) = match o.goal {
        Goal::Use(item) | Goal::UseOnce(item) => (item, USE_FROM, false),
        // (A place got to under fire, the fight not fought: one of the party in the High Hall's safe room ends the nautiloid's
        // bombardment, and its mind flayers come every round, more than any party kills (bg3.wiki, High Hall), 2026-12-17.)
        Goal::Reach(place, near) => (place, near, false),
        // (A thing broken under fire: the crumbling statue that topples into a way up the High Hall's south stair.)
        Goal::Attack(thing) if !player.bridge.is("IsCharacter", thing)? => (thing, STRIKE_FROM, true),
        _ => return Ok(None),
    };
    // (Refused every way this turn, or struck with all its blows: left to the fight.)
    let again = strike && goes_on(t, o);
    if strike && !again && t.out_of_reach.iter().any(|far| far == item) {
        return Ok(None);
    }
    // (With the bow first, where its arrows harm it, for all the blows of the turn go into it so: the hag's mushrooms stand on ledges no walk gets to and are whole again each round, and of nine
    // fire bolts at them not one did anything, 2026-12-28.)
    let mut shot = None;
    if strike && (again || t.actions > 0) && matches!(things::way(player, who, item, (false, true), |_, _| true)?, Some((things::Way::Shot, does)) if does > 0.0) {
        // (The second blow of an attack costs no action of its own: lent for the asking.)
        t.actions += u32::from(again);
        let paid = can_cast(player, who, t, tactics::SHOT, 0.0);
        t.actions -= u32::from(again);
        shot = paid?;
    }
    if again && shot.is_none() {
        return Ok(None);
    }
    // (A thing to break is struck from afar with a cantrip where the member has one: the High Hall's statue is big, and a blow at its
    // middle from beside it was refused six times in a second, 2026-12-17.)
    // (What mends itself each round is struck with the most each of them has: it falls within the one round or not at all.)
    let mut grand = None;
    if strike && !again && t.actions > 0 && things::mends(player, item)? {
        grand = things::grandest(player, who, item)?;
        shot = shot.filter(|_| grand.as_ref().is_none_or(|g| g.paid.slot.is_none()));
    }
    let mut cantrip = None;
    if strike && shot.is_none() {
        for spell in story::RANGED_CANTRIPS {
            if player.bridge.has_spell(who, spell)? {
                cantrip = Some(spell);
                break;
            }
        }
    }
    let afar = cantrip.is_some() || shot.is_some() || grand.is_some();
    let reach = if afar { CANTRIP_FROM } else { reach };
    // (Who casts the story's spell there goes within the spell's reach: the Emperor stopped at fifteen metres from the crown, which he
    // dominates from six, and his action went on a dash at a mind flayer, 2026-12-17.)
    let caster = casts_there(player, who, o, Some(item))?;
    let reach = if caster { CAST_NEAR } else { reach };
    let (Some(d), Some(from), Some(to)) = (player.bridge.distance(who, item)?, player.bridge.position(who)?, player.bridge.position(item)?) else { return Ok(None) };
    // (Who goes with one the objective wants kept alive keeps by it, no farther ahead than [`ESCORT`]: the party dashed for the crown
    // atop the brain and left the Emperor, who cannot dash, twenty metres behind among the thralls, 2026-12-17.)
    for kept in o.guard.iter().filter(|k| **k != story::HOST && !same(k, who)) {
        if player.bridge.distance(kept, item)?.is_some_and(|behind| d < behind - ESCORT) {
            return Ok(None);
        }
    }
    // (Out of sight from here, it is walked nearer to, as long as there is a way nearer.)
    let hidden = afar && d <= reach && !player.bridge.sees(who, item)?;
    let nearer = if hidden && t.walks < MAX_WALKS { story::chart::approach_within(player, who, to, movement - 0.2, CANTRIP_FROM)?.filter(|at| flat_distance(*at, from) > 1.0) } else { None };
    if d <= reach && nearer.is_none() {
        if !strike || t.actions == 0 && !again {
            return Ok(None);
        }
        if let Some(mut cost) = shot {
            log_info!(LOG, "{who} shoots at {item}, for {} ({d:.0} m off)", o.name);
            let left = if again { t.blows - 1 } else { classes::extra_blows(player, who, t)? };
            cost.action = !again;
            t.out_of_reach.push(item.to_string());
            cast(player, who, t, tactics::SHOT, &cost, item)?;
            t.blows = left;
            return Ok(Some(Step::Acted(format!("shot at {item}"))));
        }
        if let Some(spell) = grand.as_ref().map(|g| g.spell).or(cantrip) {
            log_info!(LOG, "{who} casts {spell} at {item}, for {}", o.name);
            let cost = grand.map_or_else(|| player.combat.costs.of(spell), |g| g.paid);
            cast(player, who, t, spell, &cost, item)?;
            return Ok(Some(Step::Acted(format!("cast {spell} at {item}"))));
        }
        log_info!(LOG, "{who} strikes {item}, for {}", o.name);
        if !player.bridge.use_spell(who, "Target_MainHandAttack", item)? {
            log_warning!(LOG, "the engine refused the attack");
        }
        // (The turn's action, as a blow at anybody is: it was struck for nothing, and the enemy after it, 2026-12-29.)
        t.actions = t.actions.saturating_sub(1);
        // (One blow a turn: the game tells nothing of a blow at a thing, and the Nightsong was ordered a hundred at the High Hall's
        // statue in eighty seconds, none of which took off a hit point, 2026-12-17.)
        t.out_of_reach.push(item.to_string());
        t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: AT_A_THING, charged: None, deed: Deed::Blow, action: true, at: Some(item.to_string()) });
        return Ok(Some(Step::Acted(format!("struck {item}"))));
    }
    // (Through the air first, by one who has the wings for it: atop the brain the crown lies fifty metres off over ridges and gaps, two rounds
    // of a mind flayer's levitation and four on foot, 2026-12-22.)
    // (And onto a dais, however near: the crown stands on one three metres high, and the Emperor stood two turns at its foot, eight metres off and out of his spell's six, till the party
    // about him was dead, 2026-12-24.)
    if !strike && (d > WORTH_A_FLIGHT || to[1] - from[1] > LEDGE) && arts::over_to(player, who, t, item, to, movement)? {
        return Ok(Some(Step::Acted(format!("made for {item} through the air"))));
    }
    let walk = if nearer.is_some() { movement - 0.2 } else { (d - 1.0).min(movement - 0.2) };
    // (Its walk spent and the place still out of the spell's reach, the caster dashes on: the turn's action is not the fight's.)
    if caster && walk < LEAST_WALK && !t.dashed && d > reach + 1.0 && t.walks < MAX_WALKS {
        if let Some((dash, cost)) = arts::dash(player, who, t)? {
            (t.dashed, t.ran_on) = (true, true);
            log_info!(LOG, "{who} dashes on, for {}", o.name);
            // (Its action is spent on it, as a player's is: it was not until 2026-12-25, and the runner struck or cast after its dash.)
            cast(player, who, t, dash, &cost, who)?;
            return Ok(Some(Step::Acted("dashed".into())));
        }
    }
    if walk < LEAST_WALK || t.walks >= MAX_WALKS {
        return Ok(None);
    }
    // (Where the way goes: up a ladder, over a climb or through a gate next (the High Hall's toppled statue), else along the ground;
    // a place is got to on the floor under it where its middle is above that (a room's box stands in the air), and nowhere is
    // dashed for where no way leads: the party dashed for the safe room turn after turn and walked no step, 2026-12-17.)
    let climb = story::chart::climb_towards(player, who, to, walk)?;
    let at = match climb {
        Some(_) => None,
        None => match if afar { story::chart::approach_within(player, who, to, walk, CANTRIP_FROM)? } else { story::chart::approach(player, who, to, walk)? } {
            Some(at) => Some(at),
            None if caster => story::chart::approach_anyhow(player, who, to, walk)?,
            None if !strike && !matches!(o.goal, Goal::Use(_) | Goal::UseOnce(_)) => story::chart::approach(player, who, [to[0], to[1] - FLOOR_BELOW, to[2]], walk)?,
            None => None,
        },
    };
    // (A walk to where the member stands already is none: the way's walk ends at a gap's edge.)
    let at = at.filter(|at| crate::bridge::osi::flat_distance(*at, from) > 1.0 || (at[1] - from[1]).abs() > 1.0);
    if climb.is_none() && at.is_none() {
        // (Over the gap, where the way there takes one next: the Emperor stood at a ridge's edge atop the brain turn after turn, his
        // dash spent on no step, 2026-12-17.)
        if !t.no_leap && leap_over(player, who, t, item, to, movement)? {
            return Ok(Some(Step::Acted(format!("made for {item} over a gap"))));
        }
        // (Or through the air to what is to be broken, where the ground does not go on.)
        if strike && d > reach && arts::over_to(player, who, t, item, to, movement)? {
            return Ok(Some(Step::Acted(format!("made for {item} through the air"))));
        }
        return Ok(None);
    }
    let dash = if !t.dashed && d > movement + reach { arts::dash(player, who, t)? } else { None };
    if let Some((dash, cost)) = dash {
        // (The metres are walked here: no run at an enemy with them.)
        (t.dashed, t.ran_on) = (true, true);
        log_info!(LOG, "{who} dashes, for {}", o.name);
        cast(player, who, t, dash, &cost, who)?;
        return Ok(Some(Step::Acted("dashed".into())));
    }
    let ordered = match (&climb, at) {
        (Some((ladder, far)), _) => {
            log_info!(LOG, "{who} makes for {item} by {}: ({d:.0} m off)", if ladder.is_empty() { "a climb" } else { ladder.as_str() });
            story::chart::climb(player, who, ladder, *far, o.name)?
        }
        (None, Some(at)) => {
            log_info!(LOG, "{who} makes for {item}: {walk:.0} m ({d:.0} m off)");
            story::travel::walk_to(player, who, at, "bg3bot_close_in")?
        }
        (None, None) => false,
    };
    if !ordered {
        return Ok(None);
    }
    t.walks += 1;
    t.closing = Some(Closing { since: Instant::now(), from, last: from, moved: Instant::now(), towards: item.to_string() });
    Ok(Some(Step::Acted(format!("made for {item}"))))
}

/// How often one is sent through a way each goes by for itself in a turn at most.
const TRIES: usize = 3;
/// The followers of the last battle that are of the party for good, and go wherever it goes: Orpheus and the Emperor (GUIDs).
const GOES_ALONG: [&str; 2] = ["47c90728-af68-4cbc-baaa-6497eebd8d7e", "73d49dc5-8b8b-45dc-a98c-927bb4e3169b"];
/// The share of its life at which one drinks before it goes through.
const DRINKS_BEFORE: f64 = 0.5;

/// Whether `done` asks for every member to be somewhere: each gets there for itself.
fn each_there(done: &Done) -> bool {
    match done {
        Done::AllNear(..) | Done::Looked(..) => true,
        Done::Either(a, b) => each_there(a) || each_there(b),
        _ => false,
    }
}

/// Whether `who` is to stay out of the way `o` has each of the party take for itself: an ally called to the battle. The story takes those out of the party as the first goes in, and one sent
/// through itself is an enemy in there. (The Devilish Ox took three rounds of Lae'zel's five in the brain's mind, 2026-12-26.)
pub(in crate::play::combat) fn stays_out(player: &Player, who: &str, o: &Objective) -> Result<bool, BridgeError> {
    if !matches!(o.goal, Goal::Use(_)) || !each_there(&o.done) || GOES_ALONG.contains(&guid(who)) {
        return Ok(false);
    }
    // (Taken out of the party they are no followers any more, though their turns are the bot's still.)
    Ok(player.bridge.is("IsPartyFollower", who)? || !player.bridge.in_party(who)?)
}

/// Sends `who` through the way the objective has each of the party take for itself (the portal into the brain's mind), as soon as its turn's
/// metres get it there: the engine walks it up to it. The step, or None where the objective has no such way or `who` cannot get to it. (Used
/// through the story's order, a second one's use within four seconds of the first's was taken for the same use over again and not made, its
/// action gone for it: Lae'zel stood in the brain's mind with Tav, and Gale, the Emperor and Shadowheart two metres before the portal, while the
/// mind's five rounds ran out, 2026-12-22.)
pub(in crate::play::combat) fn go_through(player: &mut Player, who: &str, t: &mut Turn, o: &Objective, movement: f64) -> Result<Option<Step>, BridgeError> {
    let Goal::Use(item) = o.goal else { return Ok(None) };
    let tried = t.used.iter().filter(|used| *used == item).count();
    if !each_there(&o.done) && !super::helm::at_the_transponder(o) || tried >= TRIES || player.bridge.distance(who, item)?.is_none_or(|d| d > movement + USE_FROM) {
        return Ok(None);
    }
    // (Hurt, it drinks first: Karlach went in with seven hundredths of her life, 2026-12-26.)
    if t.bonus > 0 && tactics::health(player, who)?.is_some_and(|share| share <= DRINKS_BEFORE) {
        if let Some(drink) = kit::draught(player, who, t)? {
            return take_bonus(player, who, t, drink).map(Some);
        }
    }
    log_info!(LOG, "{who} goes through {item}, for {}", o.name);
    t.used.push(item.to_string());
    // (It may ask whether one is ready: the bot is.)
    player.asked = Some(Instant::now());
    player.bridge.use_item(who, item, "bg3bot_use")?;
    under_way(player, who, t, o.name)?;
    Ok(Some(Step::Acted(format!("went through {item}"))))
}
