//! What the party and its enemies see of one another past the edge of a roof, a ledge or a floor, as far as the level's map tells it: it knows every floor, and a line of sight
//! that goes through one is cut. (Of walls it knows nothing: whether an enemy is in sight is asked of the game once the walk is made.)
//!
//! Two things a good player does are done with it: one with nobody in sight steps back to where those above can be seen, before its action, and one badly hurt whose action is spent steps
//! to where fewer of them see it. (On the High Hall's stair goblins on a roof six metres up shot at the party round after round; it stood close under them with nobody in sight,
//! walked up to the wall below them, and passed its actions, 2026-12-24.)

use super::{free_blows, party, standing, steps_out, A_BLOW_COSTS, LEDGE};
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::tactics::{self, Foe};
use crate::play::combat::{mind, Deed, Doing, Turn, LOG, MAX_WALKS};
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
