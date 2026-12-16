//! Harm that comes from the place, not from a fight: a statue's beams, a trap's gas. The spot is kept clear of until the
//! party is stronger (a statue struck again is kept clear of again; what blew itself up in striking is no harm any more)
//! and the party leaves: on foot, back the way it came, as a player walks out of a cloud; by the map only where no way
//! back is known, or where it is harmed again about the same place a moment later (it once stood picking a lock in the
//! beams of the Selûnite outpost's statues until all four were dead, and saved the game in them). (It used to leave by the
//! map at the first sting: out of a puff of spores in the Underdark it travelled to the Roadside Cliffs, a land away, and
//! the exploring of the Underdark it was at was taken for done from there.)
//!
//! And the ground and the air that hurt, whatever left them there (fire, brine, a vent's fumes: each hurts anew for every turn one
//! stands in it, bg3.wiki/wiki/Surfaces and /Clouds): the game is asked of the way ahead and of where each of the party stands
//! whether it is dangerous for them. The way goes round what is, and who stands in it is sent off it at once.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::Walk;
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::map::route::Kept;

use crate::play::story::loot::traps;
use crate::play::story::waypoint;
use crate::play::{Player, Step};
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.harm");

/// How many blows out of a fight, within the time they are kept, are harm of the place. (At the first the spot is kept off.)
const HITS: usize = 2;
/// How often the ground is asked about, how far ahead along the way, and at how many spots of it at most.
const ASKED: (Duration, f64, usize) = (Duration::from_millis(400), 10.0, 14);
/// How near a spot dangerous ground makes it dangerous, in metres.
const TREAD: f64 = 0.6;
/// How near the ways come to a spot that hurts, in metres.
const HOT: f64 = 1.0;
/// How long ground found to hurt is kept off (looked at again as the party comes by), and how long a spot where it was struck.
const KEPT: (Duration, Duration) = (Duration::from_secs(12), Duration::from_secs(90));
/// How wide about a spot where the party was struck the ways keep, in metres.
const STRUCK_BERTH: i32 = 3;
/// How far off a spot to step to is looked for, and how often one is sent off such ground before it is left to the game, within how long.
const OFF: ([f64; 4], u32, Duration) = ([2.0, 3.5, 5.0, 7.0], 4, Duration::from_secs(20));

/// What is remembered of ground that hurts.
#[derive(Debug, Clone, Default)]
pub(crate) struct Ground {
    /// spots of it, and until when each is kept off
    spots: Vec<(Pos, Instant)>,
    /// when the ground was last asked about
    asked: Option<Instant>,
    /// where each of the party stood when last asked
    stood: BTreeMap<String, Pos>,
    /// how often each was sent off such ground in a row, and when first
    sent: BTreeMap<String, (u32, Instant)>,
}

impl Ground {
    /// The spots the ways keep off now.
    pub(crate) fn spots(&self) -> impl Iterator<Item = Kept> + '_ {
        self.spots.iter().filter(|(_, until)| Instant::now() < *until).map(|(at, _)| (*at, HOT))
    }

    /// Keeps the ways off `at` for `long`. Whether that is news.
    fn keep_off(&mut self, at: Pos, long: Duration) -> bool {
        let now = Instant::now();
        self.spots.retain(|(_, until)| now < *until);
        let known = self.spots.iter().position(|(spot, _)| flat_distance(*spot, at) < TREAD && (spot[1] - at[1]).abs() < 1.0);
        match known {
            Some(k) => self.spots[k].1 = self.spots[k].1.max(now + long),
            None => self.spots.push((at, now + long)),
        }
        known.is_none()
    }

    /// Whether `who` may be sent off such ground once more, counted.
    fn sends(&mut self, who: &str) -> bool {
        let (times, since) = self.sent.entry(who.to_string()).or_insert((0, Instant::now()));
        if since.elapsed() > OFF.2 {
            (*times, *since) = (0, Instant::now());
        }
        *times += 1;
        *times <= OFF.1
    }
}

/// Whether the game says each of `places` is dangerous ground for who is to stand there (burning, electrified, in a cloud that hurts).
fn dangerous(player: &Player, places: &[(String, Pos)]) -> Result<Vec<bool>, BridgeError> {
    let asks: Vec<Value> = places.iter().map(|(who, at)| json!({ "query": "IsInDangerousSurfaceFor", "args": [at[0], at[1], at[2], who, TREAD, 0, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    Ok((0..places.len()).map(|k| answers.get(k).and_then(|a| a.pointer("/args/6")).and_then(Value::as_i64) == Some(1)).collect())
}

/// Keeps the way off ground that hurts, and sends whoever stands in it off: the step, when it is the host that is sent.
fn tread(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.story.ground.asked.is_some_and(|t| t.elapsed() < ASKED.0) {
        return Ok(None);
    }
    player.story.ground.asked = Some(Instant::now());
    let mut places: Vec<(String, Pos)> = Vec::new();
    for who in crate::play::party::party(player)? {
        if let Some(at) = player.bridge.position(&who)? {
            places.push((who, at));
        }
    }
    let standing = places.len();
    if let Some((_, here)) = places.iter().find(|(who, _)| who == host).cloned() {
        places.extend(player.travel.chart.ahead(here, ASKED.1).into_iter().skip(1).take(ASKED.2).map(|at| (host.to_string(), at)));
    }
    let mut hurts = dangerous(player, &places)?;
    // (A host in the midst of it is not walled in by it: it goes on out of it by the way it has, and only then round what is left.)
    if places.iter().zip(&hurts).take(standing).any(|((who, _), hurts)| who == host && *hurts) {
        player.story.ground.spots.clear();
        hurts[standing..].fill(false);
    }
    let before = std::mem::take(&mut player.story.ground.stood);
    let mut news = false;
    let mut step = None;
    for (k, (who, at)) in places.iter().enumerate() {
        if k < standing {
            player.story.ground.stood.insert(who.clone(), *at);
        }
        if !hurts[k] || player.story.loot.locks.fog_about(*at, player.speed) {
            continue;
        }
        if who != host || k >= standing {
            news |= player.story.ground.keep_off(*at, KEPT.0);
        }
        // (One on the walk walks on out of it. One that stands is sent off.)
        if k < standing && before.get(who).is_some_and(|was| flat_distance(*was, *at) < TREAD / 2.0) && player.story.ground.sends(who) {
            if let Some(to) = off_it(player, who, *at)? {
                log_info!(LOG, "{who} stands on ground that hurts, at [{:.0}, {:.0}, {:.0}]: sent off it, to [{:.0}, {:.0}, {:.0}]", at[0], at[1], at[2], to[0], to[1], to[2]);
                if super::walk_to(player, who, to, "bg3bot_off")? && who == host {
                    step = Some(Step::Acted("stepping off ground that hurts".into()));
                }
            }
        }
    }
    if news {
        log_info!(LOG, "ground that hurts lies on the party's way: the ways go round it");
        player.travel.chart.forget_way();
    }
    Ok(step)
}

/// The nearest spot about `at` that `who` walks to straight and that does not hurt.
fn off_it(player: &mut Player, who: &str, at: Pos) -> Result<Option<Pos>, BridgeError> {
    let about = OFF.0.iter().flat_map(|far| (0..12).map(move |k| (far, f64::from(k) * std::f64::consts::TAU / 12.0)));
    let spots: Vec<Pos> = about
        .filter_map(|(far, turn)| crate::play::story::chart::ground(player, [at[0] + far * turn.cos(), at[1], at[2] + far * turn.sin()]))
        .filter(|to| crate::play::story::chart::clear(player, at, *to) == Some(true))
        .collect();
    let places: Vec<(String, Pos)> = spots.iter().map(|to| (who.to_string(), *to)).collect();
    let hurts = dangerous(player, &places)?;
    Ok(spots.into_iter().zip(hurts).find(|(_, hurts)| !hurts).map(|(to, _)| to))
}
/// What the journey away is made for.
const AWAY: &str = "away from harm";
/// How far back along its way the party walks out of a place that harms it, at the least, in metres.
const BACK: f64 = 10.0;
/// How near a place it was harmed at, and how soon after, the party harmed again is one that did not get out on foot.
const AGAIN: (f64, Duration) = (20.0, Duration::from_secs(40));

/// Leaves a place that harms the party: the step, or None while nothing does.
pub(in crate::play::story) fn flee(player: &mut Player, host: &str, level: &str) -> Result<Option<Step>, BridgeError> {
    // (What is about to harm it is put out of the way from afar first.)
    if let Some(step) = super::bursts::clear(player, host, level)? {
        return Ok(Some(step));
    }
    if player.state.in_combat() || player.state.in_dialog() {
        return Ok(None);
    }
    // (The traps are known before they are walked into, on every walk, not only where the party stops to loot.)
    traps::look(player)?;
    // (Where what it is out for lies in such ground it goes in for it, and out again: the cursed guest room of Szarr Palace.)
    let braves = player.story.current().is_some_and(|o| o.braves);
    if !braves {
        if let Some(step) = tread(player, host)? {
            return Ok(Some(step));
        }
    }
    if player.state.hurts() == 0 {
        return Ok(None);
    }
    // (Stood, where what the party is about ends the harm: fled from, the outpost's beams were never put out.)
    if braves {
        return Ok(None);
    }
    let Some(at) = player.bridge.position(host)? else { return Ok(None) };
    // (What struck has spent itself, an exploding mushroom, a trap gone off: the place harms no more, and is neither fled
    // from nor kept clear of. A mushroom that blew up by the rift into the kuo-toa's cove singed the four for a few points
    // each, and the mushroom's cap they cross the rift by, the one way in, was kept clear of as a deadly place.)
    let by = player.state.hurt_by();
    let mut spent = !by.is_empty();
    for what in &by {
        spent &= player.bridge.is("IsDestroyed", what)?;
    }
    if spent {
        log_info!(LOG, "the party was struck out of a fight about [{:.0}, {:.0}, {:.0}] by what is no more ({}): on with it", at[0], at[1], at[2], by.into_iter().collect::<Vec<_>>().join(", "));
        player.state.forget_hurts();
        return Ok(None);
    }
    if player.state.hurts() < HITS {
        // (Struck once: the ways keep off the spot, and the party goes on by another.)
        let disc = (-STRUCK_BERTH..=STRUCK_BERTH).flat_map(|east| (-STRUCK_BERTH..=STRUCK_BERTH).map(move |north| (east, north))).filter(|(e, n)| e * e + n * n <= STRUCK_BERTH * STRUCK_BERTH);
        let mut news = false;
        for (east, north) in disc {
            news |= player.story.ground.keep_off([at[0] + f64::from(east), at[1], at[2] + f64::from(north)], KEPT.1);
        }
        if news {
            log_info!(LOG, "struck once about [{:.0}, {:.0}, {:.0}] by {}: the ways keep off it", at[0], at[1], at[2], by.into_iter().collect::<Vec<_>>().join(", "));
            player.travel.chart.forget_way();
        }
        return Ok(None);
    }
    log_warning!(LOG, "the party is harmed out of a fight about [{:.0}, {:.0}, {:.0}]: the place is kept clear of, and left", at[0], at[1], at[2]);
    let strength = player.bridge.level(host)?.unwrap_or(1);
    player.story.hunt.fell_at(at, strength, level);
    // (No way goes through the place for a while: a way that led past it was walked, and fled from, three times in a quarter of an hour.)
    let again = player.story.harmed.iter().any(|(spot, since)| flat_distance(*spot, at) <= AGAIN.0 && since.elapsed() < AGAIN.1);
    player.story.harmed.retain(|(spot, _)| flat_distance(*spot, at) > 6.0);
    player.story.harmed.push((at, Instant::now()));
    player.story.explore.skip_current(level);
    player.state.forget_hurts();
    // (Back the way it came, to the last spot of its walk well clear of here.)
    let back = player.travel.visited.iter().rev().find(|spot| flat_distance(**spot, at) >= BACK).copied();
    player.travel.walk = None;
    player.travel.forget_ways();
    if let Some(to) = back.filter(|_| !again) {
        if super::walk_to(player, host, to, "bg3bot_walk")? {
            log_info!(LOG, "the party walks back out of it, to [{:.0}, {:.0}, {:.0}]", to[0], to[1], to[2]);
            player.travel.walk = Some(Walk { to, last: at, moved: Instant::now(), looked: Instant::now(), leap: false, ordered: Instant::now() });
            return Ok(Some(Step::Acted("walking back out of a place that harms the party".into())));
        }
    }
    Ok(waypoint::start(player, AWAY).then(|| Step::Acted("fast travel away from harm".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ground_that_hurts_is_kept_off_for_a_while() {
        let mut ground = Ground::default();
        assert!(ground.keep_off([1.0, 0.0, 1.0], Duration::from_secs(5)), "news");
        assert!(!ground.keep_off([1.2, 0.0, 1.0], Duration::from_secs(5)), "the same spot");
        assert!(ground.keep_off([1.0, 4.0, 1.0], Duration::ZERO), "a floor above it");
        assert_eq!(ground.spots().collect::<Vec<_>>(), [([1.0, 0.0, 1.0], HOT)], "the other is over");
    }

    #[test]
    fn nobody_is_sent_off_such_ground_for_ever() {
        let mut ground = Ground::default();
        assert_eq!((0..10).filter(|_| ground.sends("Gale")).count(), OFF.1 as usize);
        assert!(ground.sends("Tav"), "each for itself");
    }
}
