//! What the party and its enemies see of one another past the edge of a roof, a ledge or a floor, as far as the level's map tells it: it knows every floor, and a line of sight
//! that goes through one is cut. (Of walls it knows nothing: whether an enemy is in sight is asked of the game once the walk is made.)
//!
//! Two things a good player does are done with it: one with nobody in sight steps back to where those above can be seen, before its action, and one badly hurt whose action is spent steps
//! to where fewer of them see it. (On the High Hall's stair goblins on a roof six metres up shot at the party round after round; it stood close under them with nobody in sight,
//! walked up to the wall below them, and passed its actions, 2026-12-24.)

use serde_json::{json, Value};

use super::{beside, free_blows, party, standing, steps_out, A_BLOW_COSTS, LEDGE, WAYS_OUT};
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::tactics::{self, Foe};
use crate::play::combat::{arts, can_cast, cast, mind, Deed, Doing, Turn, LEAST_WALK, LOG, MAX_WALKS};
use crate::play::{story, Player, Step};

/// How far spells and shots are aimed at the most, in metres.
const AIMED: f64 = 17.0;
/// How near a place found walled off in this fight an enemy is taken to stand behind the same wall, in metres.
const WALLED: f64 = 3.0;
/// How many metres of walk more one enemy more in sight is worth, and how many enemies are counted so at the most.
const SIGHT: (f64, usize) = (3.0, 2);
/// The farthest one goes for it, in metres, and how near the nearest of the party a spot costs nothing: each metre more counts as one of walk. (Karlach went eleven metres for one goblin,
/// and the party stood in two groups, 2026-12-24.)
const KEEPS: (f64, f64) = (8.0, 5.0);
/// How many spots are tried, the best first.
const SPOTS: usize = 6;
/// The fewest metres left of a turn worth a step for the sight.
const LEAST: f64 = 1.5;
/// The share of its life under which one goes into cover once its action is spent (on Explorer: see `crate::rules`).
const BADLY: f64 = 0.35;
/// How many enemies in sight send it there at the least, and what share of them may see it still.
const SEEN_BY: (usize, f64) = (2, 0.5);

/// For how many rounds after its own a shot that got nowhere holds against another between the same two places, where the map knows of nothing between them.
const DOUBTED: i64 = 1;

/// How near an enemy is struck at past whatever stands about, in metres: a wall between two so near is a doorpost.
const AT_HAND: f64 = 2.5;
/// How near the places a shot went wrong between another is taken to go wrong the same way, in metres.
const SAME_LINE: f64 = 1.0;
/// Parts of the names of enemies as big as a house, or none of whose places is where they are struck: the walls about them tell nothing.
const HUGE: [&str; 4] = ["HitProxy", "HitboxProxy", "Dragon", "Netherbrain"];

/// What stands between the party and its enemies in this fight, as far as it is known.
#[derive(Debug, Clone, Default)]
pub(in crate::play::combat) struct Walls {
    /// where enemies stood behind a wall the map does not know
    behind: Vec<Pos>,
    /// the shots that came to nothing: from where, at where, and the last round that holds against another
    lost: Vec<(Pos, Pos, i64)>,
    /// the round each member last looked in for a spot with a clear shot: in that round it shoots past what the map alone says is in the way
    sought: std::collections::BTreeMap<String, i64>,
    /// the round the party last cast daylight in (see `arts::light`)
    pub(in crate::play::combat) lit: Option<i64>,
    /// where the magical darkness hung when it was last looked at (see [`gloom`])
    dark: Vec<Pos>,
}

impl Walls {
    /// Whether a shot between about these two places came to nothing in this fight, and none is loosed there in this `round` for it.
    fn lost_between(&self, from: Pos, at: Pos, round: i64) -> bool {
        self.lost.iter().any(|(a, b, until)| round <= *until && flat_distance(*a, from) <= SAME_LINE && flat_distance(*b, at) <= SAME_LINE)
    }
}

/// Whether something stands between `who`, who is at `from`, and the enemy `foe` at `at`, for a shot or a spell: a wall or a floor of the level's map, or whatever stopped the last one. (The
/// game says of whoever's head can be made out that it is in sight.)
pub(in crate::play::combat) fn shut_off(player: &Player, who: &str, from: Pos, foe: &str, at: Pos) -> bool {
    if flat_distance(from, at) <= AT_HAND || HUGE.iter().any(|huge| foe.contains(huge)) {
        return false;
    }
    if player.combat.walls.lost_between(from, at, player.state.round) {
        return true;
    }
    let looked = player.combat.walls.sought.get(guid(who)).is_some_and(|round| *round == player.state.round);
    !looked && player.state.level.as_deref().and_then(|level| player.travel.chart.maps.peek(level)).is_some_and(|map| !map.grid.open_line(from, at))
}

/// Looks whether what `who` has just loosed (`doing`) got to whom it was aimed at: where nobody of that name was struck or missed since, something stopped it on the way, and nothing is
/// loosed between the same two places again in this fight.
pub(in crate::play::combat) fn landed(player: &mut Player, who: &str, doing: &Doing) -> Result<(), BridgeError> {
    let Some(target) = doing.at.as_deref().filter(|target| !same(target, who)) else { return Ok(()) };
    let shot = match &doing.deed {
        Deed::Spell(spell) => spell.starts_with("Projectile_"),
        Deed::Blow => true,
        Deed::Quiet => false,
    };
    if !shot || doing.done.is_none() {
        return Ok(());
    }
    let (Some(from), Some(at)) = (player.bridge.position(who)?, player.bridge.position(target)?) else { return Ok(()) };
    if flat_distance(from, at) <= AT_HAND || !player.bridge.is_enemy(who, target)? {
        return Ok(());
    }
    let shut = player.state.level.as_deref().and_then(|level| player.travel.chart.maps.peek(level)).is_some_and(|map| !map.grid.open_line(from, at));
    let far = flat_distance(from, at);
    if player.state.came_to(target, doing.seq) {
        if shut {
            log_info!(LOG, "{who}'s shot got to {target}, {far:.0} m off, past what the map has for a wall between");
        }
        return Ok(());
    }
    let what = if shut { "a wall of the map" } else { "nothing the map knows" };
    // (Where the map has the line open it may have been the throw alone that went wrong: two flasks thrown at the last imp of Hope's prison struck nobody, the line was shut for the whole fight,
    // and the party of four stood through nine rounds eight metres from it, "nothing to do", 2026-12-30.)
    let until = if shut { i64::MAX } else { player.state.round + DOUBTED };
    log_info!(LOG, "{who}'s shot at {target}, {far:.0} m off, got nowhere near: something stands between ({what}): none is loosed from there at it again{}", if shut { "" } else { " for a round" });
    player.combat.walls.lost.push((from, at, until));
    Ok(())
}

/// The enemies able to strike.
fn awake(foes: &[Foe]) -> impl Iterator<Item = &Foe> {
    foes.iter().filter(|e| !e.asleep && e.hp > 0)
}

/// Walks `who` to the best of `spots` (each with what it costs, the least first) its metres get it to; the way there, where a step was ordered.
fn step_to(player: &mut Player, who: &str, t: &mut Turn, foes: usize, from: Pos, walk: f64, mut spots: Vec<(f64, f64, Pos)>) -> Result<Option<f64>, BridgeError> {
    spots.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, way, spot) in spots.into_iter().take(SPOTS) {
        let Some(at) = story::chart::approach(player, who, spot, walk)?.filter(|at| flat_distance(*at, spot) < 1.0) else { continue };
        if !party::strays(player, who, foes, from, at)? && steps_out(player, who, t, from, at)? {
            return Ok(Some(way));
        }
    }
    Ok(None)
}

/// The spots `who` can walk to with `walk` metres, each with how long its way is.
fn in_walk(player: &mut Player, who: &str, from: Pos, walk: f64) -> Result<Vec<(f64, Pos)>, BridgeError> {
    let spots = story::chart::footholds(player, from, walk, story::chart::FOOTHOLDS);
    let ways = story::chart::walks_to(player, who, from, &spots)?.unwrap_or_default();
    Ok(spots.into_iter().zip(ways).filter_map(|(spot, way)| way.filter(|way| *way <= walk && *way >= LEAST / 2.0).map(|way| (way, spot))).collect())
}

/// Brings `who`, its action unspent and none of `foes` in its sight, to where it sees one of those that stand higher or lower than it, for a spell or a shot; once a turn. One who fights
/// with a weapon goes to those on its own floor instead, where there are any. The step, when a walk was ordered.
pub(in crate::play::combat) fn into_sight(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64) -> Result<Option<Step>, BridgeError> {
    let walk = movement - 0.2;
    // (Stepped to where one was to be seen, and none is: a wall the map does not know stands before those, and nobody steps out for them again in this fight.)
    let unseen = std::mem::take(&mut t.hoped);
    if !unseen.is_empty() && !awake(foes).any(|e| e.seen) {
        log_info!(LOG, "{who} sees none of them from there either: {} spots taken for walled off", unseen.len());
        player.combat.walls.behind.extend(unseen);
    }
    if t.sought || t.actions == 0 || t.blows > 0 || t.walks >= MAX_WALKS || walk < LEAST || awake(foes).next().is_none() || awake(foes).any(|e| e.seen) || mind::inside(foes) {
        return Ok(None);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    if !tactics::caster(who) && awake(foes).any(|e| e.distance <= AIMED && (e.at[1] - from[1]).abs() < LEDGE) {
        return Ok(None);
    }
    t.sought = true;
    player.combat.walls.sought.insert(guid(who).to_string(), player.state.round);
    let Some(map) = player.state.level.as_deref().and_then(|level| player.travel.chart.maps.peek(level)) else { return Ok(None) };
    let above: Vec<Pos> = awake(foes).map(|e| e.at).filter(|at| !map.grid.open_line(from, *at) && !player.combat.walls.behind.iter().any(|w| flat_distance(*w, *at) <= WALLED)).collect();
    let company = standing(player, who)?;
    let apart = |at: Pos| company.iter().map(|c| flat_distance(*c, at)).fold(f64::INFINITY, f64::min);
    let mut spots = Vec::new();
    for (way, spot) in in_walk(player, who, from, walk.min(KEEPS.0))? {
        let shown = above.iter().filter(|at| flat_distance(**at, spot) <= AIMED && map.grid.open_line(spot, **at)).count();
        if shown > 0 {
            let alone = if company.is_empty() { 0.0 } else { (apart(spot) - KEEPS.1).max(0.0) };
            spots.push((way + alone + A_BLOW_COSTS * free_blows(foes, from, spot) as f64 - SIGHT.0 * shown.min(SIGHT.1) as f64, way, spot));
        }
    }
    let found = spots.len();
    let Some(way) = step_to(player, who, t, foes.len(), from, walk, spots)? else { return Ok(None) };
    log_info!(LOG, "{who} has none of {} enemies in sight: it steps {way:.0} m to where the edge above them hides them no more ({found} such spots)", foes.len());
    t.hoped = above;
    Ok(Some(Step::Acted("stepped to where an enemy is in sight".into())))
}

/// Brings `who`, badly hurt and with its action spent, out of the sight of most of `foes` that see it, under a roof or behind an edge, once a turn: not past an enemy that would strike at
/// it as it goes, nor nearer to any. The step, when a walk was ordered.
pub(in crate::play::combat) fn into_cover(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64) -> Result<Option<Step>, BridgeError> {
    let walk = movement - 0.2;
    let seen = awake(foes).filter(|e| e.seen).count();
    if t.covered || t.actions > 0 || t.blows > 0 || t.walks >= MAX_WALKS || walk < LEAST || seen < SEEN_BY.0 || mind::inside(foes) {
        return Ok(None);
    }
    t.covered = true;
    if tactics::health(player, who)?.is_none_or(|share| share >= player.campaign.difficulty.share(BADLY)) {
        return Ok(None);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    let Some(map) = player.state.level.as_deref().and_then(|level| player.travel.chart.maps.peek(level)) else { return Ok(None) };
    let nearest = |at: Pos| awake(foes).map(|e| flat_distance(e.at, at)).fold(f64::INFINITY, f64::min);
    let mut spots = Vec::new();
    for (way, spot) in in_walk(player, who, from, walk)? {
        let still = awake(foes).filter(|e| map.grid.open_line(spot, e.at)).count();
        if still as f64 <= SEEN_BY.1 * seen as f64 && free_blows(foes, from, spot) == 0 && nearest(spot) + 1.0 >= nearest(from).min(AIMED / 2.0) {
            spots.push((way + SIGHT.0 * still as f64, way, spot));
        }
    }
    Ok(step_to(player, who, t, foes.len(), from, walk, spots)?.map(|way| {
        log_info!(LOG, "{who}, badly hurt, steps {way:.0} m into cover ({seen} enemies had it in sight)");
        Step::Acted("stepped into cover".into())
    }))
}

/// The status of one blinded by the magical darkness about it (whoever has the devil's sight never bears it), and what is noted of a turn in which one got out of it.
const BLIND: (&str, &str) = ("BLINDED_DARKNESS", "out of the dark");
/// How far a magical darkness reaches from its middle, and how far off ground out of it is looked for, in metres.
const CLOUD: (f64, f64) = (5.0, 14.0);
/// How near to one who stands in the light a spot is taken to lie in it too, in metres.
const BESIDE_ONE: f64 = 2.0;
/// How many enemies, the nearest first, are asked about, and how many things about a spot nobody stands on.
const WITNESSES: (usize, usize) = (18, 2);
/// What a metre from the nearest of the party in the light counts for beside a metre of the walk out of the dark.
const TOWARDS: f64 = 0.5;
/// From how many free blows on the way out one goes through the air instead, and from how many it stays where it is.
const BLOWS: (usize, usize) = (2, 3);

/// Where a magical darkness hangs in the fight, as far as those who stand in it tell: the game says what lies about a body, not about a spot.
#[derive(Debug, Clone, Default)]
pub(in crate::play::combat) struct Gloom {
    /// where those stand who are in one
    pub(in crate::play::combat) dark: Vec<Pos>,
    /// where those stand who are in none
    clear: Vec<Pos>,
    /// how many of the party it blinds
    pub(in crate::play::combat) own: usize,
}

impl Gloom {
    /// Whether `at` is taken to lie in the light: a cloud's width from everybody who stands in the dark, or right by one who does not.
    pub(in crate::play::combat) fn lit(&self, at: Pos) -> bool {
        let nearest = |of: &[Pos]| of.iter().map(|p| arts::apart(*p, at)).fold(f64::INFINITY, f64::min);
        let dark = nearest(&self.dark);
        dark > CLOUD.0 || dark > BESIDE_ONE && nearest(&self.clear) <= BESIDE_ONE
    }
}

/// For each of `about`, whether a magical darkness hangs about it.
fn in_darkness(player: &mut Player, about: &[String]) -> Result<Vec<bool>, BridgeError> {
    if about.is_empty() {
        return Ok(Vec::new());
    }
    let asks: Vec<Value> = about.iter().map(|one| json!({ "query": "GetSurfaceCloudAt", "args": [one, null] })).collect();
    let clouds = player.bridge.batch(&asks)?;
    Ok((0..about.len()).map(|i| clouds.get(i).and_then(|a| a.pointer("/args/1")).and_then(Value::as_str).is_some_and(|cloud| cloud.contains("Darkness"))).collect())
}

/// Where a magical darkness hangs now, told by the party, `who` and the nearest of `foes`.
pub(in crate::play::combat) fn gloom(player: &mut Player, who: &str, foes: &[Foe]) -> Result<Gloom, BridgeError> {
    let mut bodies: Vec<(String, Pos)> = Vec::new();
    for member in story::party(player)? {
        if let Some(at) = player.bridge.position(&member)? {
            bodies.push((member, at));
        }
    }
    let own = bodies.len();
    if !bodies.iter().any(|(name, _)| same(name, who)) {
        bodies.extend(player.bridge.position(who)?.map(|at| (who.to_string(), at)));
    }
    let mut near: Vec<&Foe> = foes.iter().collect();
    near.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    bodies.extend(near.into_iter().take(WITNESSES.0).map(|f| (f.name.clone(), f.at)));
    let names: Vec<String> = bodies.iter().map(|(name, _)| name.clone()).collect();
    let told = in_darkness(player, &names)?;
    let mut gloom = Gloom::default();
    for (i, ((name, at), dark)) in bodies.iter().zip(told).enumerate() {
        if i < own && dark && player.bridge.has_status(name, BLIND.0)? {
            gloom.own += 1;
        }
        (if dark { &mut gloom.dark } else { &mut gloom.clear }).push(*at);
    }
    player.combat.walls.dark = gloom.dark.clone();
    Ok(gloom)
}

/// Whether `at` lies in the darkness `who`, whose turn `t` is, got out of this turn: it does not go back in.
pub(super) fn dark_again(player: &Player, t: &Turn, at: Pos) -> bool {
    t.used.iter().any(|u| u == BLIND.1) && player.combat.walls.dark.iter().any(|dark| arts::apart(*dark, at) <= CLOUD.0 - BESIDE_ONE)
}

/// Brings `who`, blinded by a magical darkness, out of it before it does anything else: in there it aims at nobody, strikes amiss, and everybody strikes it the better. A rogue slips off
/// first where enemies stand beside it; then by the shortest walk to ground in the light, towards those of the party who stand in it and past as few free blows as may be; through the air
/// where the way would cost several. (The cloister's fidelians laid their darkness over Astarion and Gale, and there the two stood for three rounds: no sneak attack, blows of three points,
/// 344 hit points taken off them, both down in the fifth. "battle looks difficult, help improve on battle strategy code", the user, 2026-12-31.) Whether something was ordered.
pub(in crate::play::combat) fn out_of_the_dark(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64) -> Result<bool, BridgeError> {
    let walk = movement - 0.2;
    if t.walks >= MAX_WALKS || t.used.iter().any(|u| u == BLIND.0) || mind::inside(foes) || !player.bridge.has_status(who, BLIND.0)? {
        return Ok(false);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(false) };
    let about = foes.iter().filter(|e| beside(e)).count();
    let loosed = player.bridge.has_status(who, party::DISENGAGE.1)?;
    if about > 0 && !loosed {
        if let Some(cost) = can_cast(player, who, t, party::SLIPS_OFF, 0.0)? {
            log_info!(LOG, "{who} is blinded by the darkness, {about} enemies beside it: it slips off, to get out into the light");
            cast(player, who, t, party::SLIPS_OFF, &cost, who)?;
            return Ok(true);
        }
    }
    let gloom = gloom(player, who, foes)?;
    let company: Vec<Pos> = standing(player, who)?.into_iter().filter(|at| gloom.lit(*at)).collect();
    let strikers: &[Foe] = if loosed { &[] } else { foes };
    let out: Vec<Pos> = story::chart::footholds(player, from, CLOUD.1, story::chart::FOOTHOLDS).into_iter().filter(|p| gloom.lit(*p)).collect();
    let ways = story::chart::walks_to(player, who, from, &out)?.unwrap_or_default();
    let cost = |way: f64, blows: usize, at: Pos| {
        let friend = company.iter().map(|c| flat_distance(*c, at)).fold(f64::INFINITY, f64::min);
        way + A_BLOW_COSTS * blows as f64 + if friend.is_finite() { TOWARDS * friend } else { 0.0 }
    };
    let mut spots: Vec<(f64, f64, usize, Pos)> = Vec::new();
    for (at, way) in out.iter().zip(&ways) {
        if let Some(way) = way {
            let blows = free_blows(strikers, from, *at);
            spots.push((cost(*way, blows, *at), *way, blows, *at));
        }
    }
    spots.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, way, blows, spot) in spots.iter().copied().filter(|(_, way, ..)| *way >= LEAST_WALK && *way <= walk).take(WAYS_OUT) {
        let things = story::chart::things_by(player, spot, BESIDE_ONE, WITNESSES.1);
        if in_darkness(player, &things)?.contains(&true) {
            continue;
        }
        if blows >= BLOWS.0 && arts::over_to(player, who, t, "the light", spot, movement)? {
            t.used.push(BLIND.1.to_string());
            return Ok(true);
        }
        if blows >= BLOWS.1 {
            continue;
        }
        let Some(at) = story::chart::approach(player, who, spot, walk)?.filter(|at| gloom.lit(*at)) else { continue };
        if steps_out(player, who, t, from, at)? {
            log_info!(LOG, "{who} is blinded by the darkness: it walks {way:.0} m out into the light ({blows} free blows on the way)");
            t.used.push(BLIND.1.to_string());
            return Ok(true);
        }
    }
    // (Once a turn: through the air where no walk gets there, else what is left of the turn is fought blind.)
    t.used.push(BLIND.0.to_string());
    if let Some((.., spot)) = spots.first().copied() {
        if arts::over_to(player, who, t, "the light", spot, movement)? {
            return Ok(true);
        }
    }
    log_info!(LOG, "{who} is blinded by the darkness and gets out of it by no walk or flight this turn ({} spots in the light, {walk:.0} m to walk)", out.len());
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_begins_a_cloud_s_width_from_whoever_stands_in_the_dark_or_beside_one_who_does_not() {
        let gloom = Gloom { dark: vec![[0.0; 3]], clear: vec![[4.0, 0.0, 0.0]], own: 1 };
        assert!(gloom.lit([6.0, 0.0, 0.0]) && gloom.lit([4.5, 0.0, 1.0]));
        assert!(!gloom.lit([1.0, 0.0, 0.0]) && !gloom.lit([-3.0, 0.0, 0.0]));
        assert!(Gloom::default().lit([0.0; 3]), "no darkness anywhere");
    }
}
