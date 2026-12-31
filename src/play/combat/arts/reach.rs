//! Getting over to an enemy whom no walk gets to this turn: across a chasm, up on a ledge, over the heads of others.
//!
//! The tadpole's flight takes no action, only half as many of the turn's metres as it is long (eighteen at most, up and down
//! included), and a rage does not forbid it; a githyanki's misty step takes the bonus action. The story's call that casts them
//! takes none of the turn's metres by itself: what a flight takes is counted here.

use super::{apart, cast_at};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::budget::Cost;
use crate::play::combat::tactics::{self, Foe, MELEE_REACH};
use crate::play::combat::{can_cast, cast, closing, mind, Turn, LOG};
use crate::play::{story, Player};
use serde_json::{json, Value};

/// The tadpole's power of flight.
pub(super) const FLIGHT: &str = "Projectile_TAD_Levitate";

/// A way over: the spell, how far it goes, and what it takes of the turn's metres.
struct Way {
    /// the spell
    spell: &'static str,
    /// how far it goes, in metres
    range: f64,
    /// what a metre of it takes of the turn's metres
    takes: f64,
    /// what it takes of the turn's metres however far it goes
    flat: f64,
}

/// The way over by `spell`, eighteen metres at most, that takes this much of the turn's metres for each of its own and this much at once.
const fn way(spell: &'static str, takes: f64, flat: f64) -> Way {
    Way { spell, range: 18.0, takes, flat }
}

impl Way {
    /// How much of the turn's metres `far` metres of it take.
    fn price(&self, far: f64) -> f64 {
        self.flat + self.takes * far
    }

    /// Whether it takes any of the turn's metres.
    fn walks(&self) -> bool {
        self.takes > 0.0 || self.flat > 0.0
    }

    /// How far it gets one in all with `movement` metres left of the turn's.
    fn far(&self, movement: f64) -> f64 {
        if self.flat > 0.0 {
            return self.range * (movement / self.flat).floor();
        }
        if self.takes > 0.0 {
            movement / self.takes
        } else {
            self.range
        }
    }
}

/// The ways over, the one that costs least first: the tadpole's flight, wings (the Nightsong's own, a shout's from a cuirass), a mind flayer's
/// levitation (the Emperor's once a turn, a player's own as often as its metres last), and the steps through the mists. (The Nightsong and the
/// Emperor stood at the foot of the brain's ridges turn after turn, "on a roof" all that was above them, their wings unknown, 2026-12-22.)
const WAYS: [Way; 11] = [
    way(FLIGHT, 0.5, 0.0),
    way("Projectile_Fly", 0.5, 0.0),
    way("Projectile_Fly_Spell", 0.5, 0.0),
    way("Projectile_Levitate_Mindflayer_Player", 0.0, 4.0),
    way("Projectile_Levitate_Mindflayer", 0.0, 4.0),
    way("Target_MistyStep_Githyanki", 0.0, 0.0),
    way("Target_UNI_MistyStep_NightWalkers", 0.0, 0.0),
    way("Target_UNI_MistyStep_DrowCommander_Amulet", 0.0, 0.0),
    way("Target_WYR_Circus_TeleportBoots_MistyStep", 0.0, 0.0),
    way("Target_MAG_Legendary_HellCrawler", 0.0, 0.0),
    way("Target_MistyStep", 0.0, 0.0),
];
/// Whether `spell` is one of the flights: no step through the mists, which is made at once.
pub(in crate::play::combat) fn flies(spell: &str) -> bool {
    WAYS.iter().any(|way| way.walks() && way.spell == spell)
}

/// The ways' spells, for what a turn asks the game about (see [`tactics::known`]).
pub(in crate::play::combat) const WINGS: [&str; 8] = [
    "Projectile_Fly",
    "Projectile_Fly_Spell",
    "Projectile_Levitate_Mindflayer_Player",
    "Projectile_Levitate_Mindflayer",
    "Target_UNI_MistyStep_NightWalkers",
    "Target_UNI_MistyStep_DrowCommander_Amulet",
    "Target_WYR_Circus_TeleportBoots_MistyStep",
    "Target_MAG_Legendary_HellCrawler",
];
/// The tadpole's rush, taken last and by those who strike with a weapon alone: nine metres at the action's cost (the game's data:
/// `Rush_ForceTunnel`, once a short rest, which thrusts back whom it meets by four metres), where no step of the mists is left.
pub(super) const TUNNEL: &str = "Rush_ForceTunnel";
/// How the rush goes over.
const RUSH: Way = Way { spell: TUNNEL, range: 9.0, takes: 0.0, flat: 0.0 };
/// How many times one goes over in a turn at most.
const MOST: u32 = 3;
/// How much of its life one has left at least to go over into the enemies.
const HALE: f64 = 0.35;
/// How far from an enemy one lands to strike it, in metres, and the nearest and farthest that will do.
const BESIDE: (f64, f64, f64) = (1.6, 0.7, 2.6);
/// How far above or below the enemy one may land to strike it.
const LEVEL: f64 = 1.5;
/// On how many sides of the enemy a spot to land on is looked for.
const SIDES: u32 = 8;
/// How far off an enemy is at most that the next turn's walk gets to.
const NEXT_WALK: f64 = 9.0;
/// How much nearer the enemy a landing short of it has to bring one to be worth it, in metres.
const NEARER: f64 = 5.0;
/// How far below the lower of the two one may land short of the enemy, in metres (a chasm's floor is no way over it).
const DOWN: f64 = 5.0;
/// How many footholds on the way are asked about at most.
const STONES: usize = 6;

/// How far one has gone from where a flight or a jump began for it to have been made, in metres: it takes the metres it takes, however short it was.
const SHUFFLED: f64 = 1.2;

/// How far apart the ground under a run is asked about, in metres; how far off its line, above or below, that ground may lie; and how many such spots in a row with none end the run.
const UNDERFOOT: (f64, f64, usize) = (0.5, 1.5, 2);

/// Whether there is ground under a run of `who` from `from` up to an enemy at `to`, all along the straight line it takes. (Lae'zel ran at an imp on its wings with her Springing Attack, over the
/// edge of the platform in Hope's prison, and lay dead at the chasm's bottom, 2026-12-30.)
pub(in crate::play::combat) fn footing(player: &Player, who: &str, from: Pos, to: Pos) -> Result<bool, BridgeError> {
    let long = flat_distance(from, to);
    let at = |i: usize| {
        let along = (i as f64 * UNDERFOOT.0 / long.max(0.1)).min(1.0);
        [from[0] + (to[0] - from[0]) * along, from[1] + (to[1] - from[1]) * along, from[2] + (to[2] - from[2]) * along]
    };
    let spots: Vec<Pos> = (1..=(long / UNDERFOOT.0).floor() as usize).map(at).collect();
    let asks: Vec<Value> = spots.iter().map(|p| json!({ "query": "FindValidPosition", "args": [p[0], p[1], p[2], UNDERFOOT.0, who, 0, null, null, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    let ground: Vec<bool> = answers.iter().zip(&spots).map(|(answer, spot)| found(answer).is_some_and(|at| (at[1] - spot[1]).abs() <= UNDERFOOT.1)).collect();
    Ok(ground.len() == spots.len() && crate::map::falls::bare_stretch(&ground) < UNDERFOOT.2)
}

/// The spot the game names in its answer to where one can stand; None where there is none.
fn found(answer: &Value) -> Option<Pos> {
    let args = answer.get("args").filter(|_| answer.get("ok").and_then(Value::as_bool) == Some(true))?;
    let at = |i: usize| args.get(i).and_then(Value::as_f64);
    Some([at(6)?, at(7)?, at(8)?])
}

/// What is left to `who` of its turn's metres: what the game says, less what its flights took and the game did not count.
pub(in crate::play::combat) fn metres(player: &Player, who: &str, t: &mut Turn) -> Result<f64, BridgeError> {
    let left = player.bridge.resource(who, "Movement", 0)?.unwrap_or(0.0);
    if let Some((from, had, takes)) = t.flight.take() {
        // (One the game refused takes nothing, though the walker may have shuffled a step for it.)
        if player.bridge.position(who)?.is_some_and(|at| apart(from, at) > SHUFFLED) {
            t.flown += (takes - (had - left).max(0.0)).max(0.0);
            log_info!(LOG, "{who} flew over ({takes:.1} of its metres; the game says {left:.1} are left, of {had:.1})");
        }
    }
    Ok((left - t.flown).max(0.0))
}

/// Brings `who`, who fights with a weapon, over to the fight's leader (the first of `focus`), else to the nearest enemy where
/// none is within a walk, when no walk gets it there this turn; whether an order was given. A leader too far off
/// for the metres the turn has is dashed for first, and flown to by way of a foothold between.
pub(in crate::play::combat) fn over(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], focus: &[&str], movement: f64) -> Result<bool, BridgeError> {
    // (Off a platform an orb hangs over before anything else: struck first, the brain halves one's step, and nobody got away any more, 2026-12-26.)
    if mind::off_the_orb(player, who, t, foes, movement, true)?.is_some() {
        return Ok(true);
    }
    // (A caster too in the brain's mind, where it has the brain in no spell's reach: Wyll read a scroll of stoneskin there out of its sight, 2026-12-23.)
    if t.flights >= MOST || (t.actions == 0 && !t.dashed) || tactics::caster(who) && !mind::out_of_shot(foes) || closing::pressed(foes) || closing::party::frail(player, who, foes)? {
        return Ok(false);
    }
    let mut ways = Vec::new();
    for way in WAYS.iter().chain(std::iter::once(&RUSH)) {
        // (Not the way the game refused last: Astarion's force tunnel was refused three times in one turn and the turn was lost,
        // 2026-12-21.)
        // (Nor the rush in the brain's mind: it takes the action, and Tav, sixteen metres from the brain, spent two of the five rounds on it
        // to stand nine metres off, 2026-12-22.)
        if super::powers::refused_last(player, who, way.spell) || way.spell == TUNNEL && mind::inside(foes) {
            continue;
        }
        if let Some(cost) = can_cast(player, who, t, way.spell, 0.0)? {
            ways.push((way, cost));
        }
    }
    let Some(from) = player.bridge.position(who)?.filter(|_| !ways.is_empty()) else { return Ok(false) };
    let near = |e: &Foe| e.distance <= movement + MELEE_REACH && (e.at[1] - from[1]).abs() <= tactics::MELEE_HEIGHT;
    let leader = focus.iter().find_map(|f| foes.iter().find(|e| same(&e.name, f)));
    let target = match leader {
        Some(leader) => leader,
        None if foes.iter().any(|e| e.seen && !e.asleep && near(e)) => return Ok(false),
        None => match foes.iter().filter(|e| !e.asleep).min_by(|a, b| a.distance.total_cmp(&b.distance)) {
            Some(nearest) => nearest,
            None => return Ok(false),
        },
    };
    // (On foot where the map's way gets it there this turn.)
    if tactics::in_reach(from, target) || near(target) && story::chart::walk_length(player, who, from, target.at)?.is_some_and(|way| way <= movement + MELEE_REACH) {
        return Ok(false);
    }
    if !mind::inside(foes) && tactics::health(player, who)?.is_some_and(|share| share < HALE) {
        return Ok(false);
    }
    let d = apart(from, target.at);
    for (way, cost) in ways {
        // (All the way to the fight's leader with a dash's metres added, where it is not without: the dash first. Not for one the next
        // turn's walk gets to: Tav dashed at one four metres off, its blows of the turn gone for it, 2026-12-17.)
        // (Nor in the brain's mind, whose five rounds every action is for: four of them went on dashes for flights there were metres enough for, 2026-12-26.)
        if leader.is_some() && !mind::inside(foes) && way.walks() && !t.dashed && t.actions > 0 && d > NEXT_WALK {
            let wants = whole_way(player, from, target.at, way.range).map(|metres| way.price(metres));
            // (And only where the flight it buys is one that is made then: Karlach and Lae'zel dashed so for eight rounds under the Undercity's snipers, no
            // spot to land on found or let, struck at nobody, and the fight was lost, 2026-12-25.)
            let flies = wants.is_some_and(|wants| wants > movement && wants <= 2.0 * movement) && spot(player, who, foes, way, (from, target), 2.0 * movement, true)?.is_some();
            if flies {
                if let Some((dash, cost)) = super::dash(player, who, t)? {
                    // (Where the metres it buys make the way one to walk, they are walked: `play` runs on with them.)
                    t.dashed = true;
                    log_info!(LOG, "{who} dashes, to fly over to {} ({d:.0} m away)", target.name);
                    cast(player, who, t, dash, &cost, who)?;
                    return Ok(true);
                }
            }
        }
        let Some(at) = spot(player, who, foes, way, (from, target), movement, leader.is_some())? else { continue };
        // (The rush alone keeps to the ground.)
        if way.spell == TUNNEL && !footing(player, who, from, at)? {
            continue;
        }
        log_info!(LOG, "{who} goes over to {} with {} ({d:.0} m away, landing {:.0} m from it)", target.name, way.spell, apart(at, target.at));
        go(player, who, t, way, &cost, (from, at))?;
        t.crossed = true;
        return Ok(true);
    }
    Ok(false)
}

/// Where `who` lands who goes over by `way` from the first of `stretch` to the enemy that is its second, with `movement` metres to do it with: beside it, or short of it where that is
/// worth it (more so where it is the fight's leader, `leads`); None where there is no such spot, or it is too far from the party.
fn spot(player: &mut Player, who: &str, foes: &[Foe], way: &Way, stretch: (Pos, &Foe), movement: f64, leads: bool) -> Result<Option<Pos>, BridgeError> {
    let (from, target) = stretch;
    // (What the turn has left for the flights after this one tells which foothold is the best of those on the way.)
    let left = way.far(movement);
    let Some((at, beside)) = landing(player, who, from, target.at, (way.range.min(left), left))? else { return Ok(None) };
    // (Nor over where it leaves the party: the user, 2026-12-21, "i dont want party members separated during battle".)
    // (But up to one that shoots down from a ledge while nobody has any of them in sight, the party goes nowhere else to strike a blow: held back by the leash the two who could fly stood
    // under four snipers until two of the party were dead, 2026-12-25.)
    if !mind::inside(foes) && !(leads && shot_from_above(from, target, foes)) && closing::strays(player, who, foes.len(), from, at)? {
        return Ok(None);
    }
    // (Short of it only where there is a way on from there: a misty step onto a pillar in a chasm kept Lae'zel out of a fight.)
    let flies_on = way.walks() && apart(at, target.at) <= way.range + BESIDE.0;
    if !beside && !flies_on {
        let (on, afoot) = (story::chart::walk_length(player, who, at, target.at)?, story::chart::walk_length(player, who, from, target.at)?);
        if !worth_landing(on, afoot) {
            return Ok(None);
        }
    }
    // (Short of it, and not for the fight's leader, only where the others are near enough to have its back.)
    if !beside && !leads && closing::alone(player, who, foes, at)? {
        return Ok(None);
    }
    Ok(Some(at))
}

/// How far above one an enemy stands that shoots down from a ledge, in metres.
const LEDGE: f64 = 5.0;

/// Whether `target` stands on a ledge high above `from`, and none of the `foes` that could be struck is in sight.
fn shot_from_above(from: Pos, target: &Foe, foes: &[Foe]) -> bool {
    target.at[1] - from[1] >= LEDGE && !foes.iter().any(|e| e.seen && !e.asleep && e.hp > 0)
}

/// Whether a landing short of the enemy is worth it: a way leads on from it (`on` metres), and it is a good deal shorter than the one there
/// is from where one stands (`afoot`). (Judged by the straight line alone, Lae'zel flew eight metres east towards a sniper on the Undercity's
/// roofs whom the walk leads to by a door in the west: the party gathered to her, walked west again, and so on for ten rounds, 2026-12-22.)
fn worth_landing(on: Option<f64>, afoot: Option<f64>) -> bool {
    match (on, afoot) {
        (Some(on), Some(afoot)) => on + NEARER <= afoot,
        (on, _) => on.is_some(),
    }
}

/// Orders `who` over by `way` at `cost`, from the first of `stretch` to the second, and keeps count of the metres it takes.
fn go(player: &mut Player, who: &str, t: &mut Turn, way: &Way, cost: &Cost, (from, at): (Pos, Pos)) -> Result<(), BridgeError> {
    t.flights += 1;
    if way.walks() {
        t.flight = Some((from, player.bridge.resource(who, "Movement", 0)?.unwrap_or(0.0), way.price(apart(from, at))));
    }
    cast_at(player, who, t, way.spell, cost, at)
}

/// How many metres `who` gets over this turn beside those it walks, its action kept (a step through the mists, while it has one).
pub(in crate::play::combat) fn stride(player: &Player, who: &str, t: &Turn) -> Result<f64, BridgeError> {
    for way in WAYS.iter().filter(|way| !way.walks()) {
        if t.flights < MOST && can_cast(player, who, t, way.spell, 0.0)?.is_some() {
            return Ok(way.range);
        }
    }
    Ok(0.0)
}

/// Brings `who` over to `kept`, held helpless at `to`, or a good way nearer, whatever stands between: to one no walk of this turn
/// gets to. Whether an order was given.
pub(in crate::play::combat) fn over_to(player: &mut Player, who: &str, t: &mut Turn, kept: &str, to: Pos, movement: f64) -> Result<bool, BridgeError> {
    let Some(from) = player.bridge.position(who)?.filter(|_| t.flights < MOST) else { return Ok(false) };
    // (The mists first: they take none of the metres the rest of the way is walked with.)
    for way in WAYS.iter().rev() {
        let Some(cost) = can_cast(player, who, t, way.spell, 0.0)? else { continue };
        let left = way.far(movement);
        let Some((at, _)) = landing(player, who, from, to, (way.range.min(left), left))? else { continue };
        log_info!(LOG, "{who} goes over with {}, to {kept} ({:.0} m away, landing {:.0} m from it)", way.spell, apart(from, to), apart(at, to));
        go(player, who, t, way, &cost, (from, at))?;
        return Ok(true);
    }
    Ok(false)
}

/// The footholds on the way from `from` to `to`, `far` metres off at most, the best first: one from which a flight of that length
/// gets to the end within `left` metres in all, then whichever is nearest the end.
fn stones(player: &Player, from: Pos, to: Pos, far: f64, left: f64) -> Vec<Pos> {
    let d = apart(from, to);
    let low = from[1].min(to[1]) - DOWN;
    let mut stones: Vec<Pos> = story::chart::footholds(player, from, far, story::chart::FOOTHOLDS).into_iter().filter(|s| s[1] >= low && apart(*s, to) <= d - NEARER).collect();
    let key = |s: &Pos| {
        let rest = apart(*s, to);
        (rest > far + BESIDE.0 || apart(from, *s) + rest > left, rest)
    };
    stones.sort_by(|a, b| {
        let (a, b) = (key(a), key(b));
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
    });
    stones
}

/// How many metres of flight, `far` at most in one, get from `from` to `to`: straight, or by one foothold on the way (None: more).
fn whole_way(player: &Player, from: Pos, to: Pos, far: f64) -> Option<f64> {
    let d = apart(from, to);
    if d <= far + BESIDE.0 {
        return Some(d - BESIDE.0);
    }
    stones(player, from, to, far, f64::MAX).first().filter(|s| apart(**s, to) <= far + BESIDE.0).map(|s| apart(from, *s) + apart(*s, to) - BESIDE.0)
}

/// Where one who goes over from `from` towards `to` lands, `far` metres off at most with `left` to fly in all, and whether that is
/// beside it: beside it on the side it comes from where that is near enough, else the best foothold on the way.
fn landing(player: &Player, who: &str, from: Pos, to: Pos, (far, left): (f64, f64)) -> Result<Option<(Pos, bool)>, BridgeError> {
    let pit = mind::Pit::about(player, from)?;
    if apart(from, to) <= far + BESIDE.0 {
        let back = (from[2] - to[2]).atan2(from[0] - to[0]);
        for spot in sides(to, back) {
            let Some(at) = player.bridge.valid_position(spot, 1.0, who)? else { continue };
            let off = flat_distance(at, to);
            if (at[1] - to[1]).abs() <= LEVEL && (BESIDE.1..=BESIDE.2).contains(&off) && apart(from, at) <= far && !pit.takes(from, at) {
                return Ok(Some((at, true)));
            }
        }
    }
    let d = apart(from, to);
    // (Those over the pit left out before the best are taken: Karlach, all of the first six there, walked, 2026-12-26.)
    for stone in stones(player, from, to, far, left).into_iter().filter(|stone| !pit.takes(from, *stone)).take(STONES) {
        let Some(at) = player.bridge.valid_position(stone, 1.0, who)? else { continue };
        if apart(from, at) <= far && apart(at, to) <= d - NEARER && (at[1] - stone[1]).abs() <= LEVEL && !pit.takes(from, at) {
            return Ok(Some((at, false)));
        }
    }
    Ok(None)
}

/// The spots to land on about `to`, the one in the direction `back` first, then to either side of it in turn.
fn sides(to: Pos, back: f64) -> Vec<Pos> {
    (0..SIDES)
        .map(|i| {
            let turn = f64::from(i.div_ceil(2)) * std::f64::consts::TAU / f64::from(SIDES) * if i % 2 == 0 { 1.0 } else { -1.0 };
            [to[0] + BESIDE.0 * (back + turn).cos(), to[1], to[2] + BESIDE.0 * (back + turn).sin()]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_s_answer_about_a_spot_is_read() {
        let answer = json!({ "ok": true, "args": [1.0, 2.0, 3.0, 0.5, "a", 0, 1.5, 2.5, 3.5] });
        assert_eq!(found(&answer), Some([1.5, 2.5, 3.5]));
        assert_eq!(found(&json!({ "ok": false, "args": null })), None, "a chasm");
    }

    #[test]
    fn a_landing_short_of_the_enemy_shortens_the_walk() {
        assert!(worth_landing(Some(30.0), Some(48.0)));
        assert!(!worth_landing(Some(72.0), Some(60.0)), "nearer in a straight line only: the walk leads the other way");
        assert!(!worth_landing(Some(57.0), Some(60.0)), "hardly shorter");
        assert!(worth_landing(Some(30.0), None), "over what cuts one off");
        assert!(!worth_landing(None, Some(60.0)), "a dead end");
    }

    #[test]
    fn who_shoots_down_out_of_sight_is_flown_up_to() {
        let foe = |at: Pos, seen: bool| Foe { name: "a".into(), distance: 26.0, hp: 47, seen, at, asleep: false, controller: false, level: 11, whole: 47, guard: 0 };
        let (from, sniper) = ([-116.8, -5.4, 994.2], foe([-97.6, 7.8, 994.6], false));
        assert!(shot_from_above(from, &sniper, std::slice::from_ref(&sniper)));
        assert!(!shot_from_above(from, &sniper, &[sniper.clone(), foe([-110.0, -5.0, 990.0], true)]), "one in sight is struck first");
        assert!(!shot_from_above([-116.8, 6.0, 994.2], &sniper, std::slice::from_ref(&sniper)), "nor from the same height");
    }

    #[test]
    fn one_lands_on_the_side_it_comes_from_first() {
        let to = [10.0, 5.0, 0.0];
        // (Coming from the origin, the near side is towards smaller x.)
        let spots = sides(to, std::f64::consts::PI);
        assert_eq!(spots.len(), SIDES as usize);
        assert!((spots[0][0] - (10.0 - BESIDE.0)).abs() < 1e-9 && spots[0][2].abs() < 1e-9, "{:?}", spots[0]);
        assert!(spots.iter().all(|s| (flat_distance(*s, to) - BESIDE.0).abs() < 1e-9), "all as far from it");
        let far = spots.last().copied().unwrap();
        assert!(far[0] > 10.0, "the far side comes last: {far:?}");
    }
}
