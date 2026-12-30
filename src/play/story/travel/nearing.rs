//! The walk up to something the party is about to do something with: whether it gets any nearer, and how many times it has been gone up to already with nothing come of it.

use std::time::{Duration, Instant};

use super::LOG;
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::chart;
use crate::play::Player;

/// How many times one thing is gone up to, from farther off than [`FAR_OFF`] each time, before an errand to it is in vain, and within how long.
const IN_VAIN: (usize, Duration) = (3, Duration::from_secs(600));
/// How far off the party has been for its coming back to count as another walk there, in metres.
const FAR_OFF: f64 = 15.0;

/// How much longer than it was at first the way to a thing may have become for the errand to be worth going on with: so many times as long, and so many metres more. (A switch of the cellar under the
/// Open Hand was 54 m off; the wall before it slid shut, the way round was 389 m, a tunnel's fade in it, and forty seconds of it were walked for nothing, 2026-12-27.)
const LONGER: (f64, f64) = (2.0, 100.0);

/// What the walks up to things remember.
#[derive(Debug, Clone, Default)]
pub(crate) struct Walks {
    /// the one under way
    now: Option<Nearing>,
    /// those that ended where they were to: who came to what (`who>what`), when each time, and whether the walker has been far off since
    came: Vec<(String, Vec<Instant>, bool)>,
    /// how long the way to each was when it was first gone up to, how long it is now, and since when
    ways: Vec<(String, f64, f64, Instant)>,
    /// the engine's own walk of whoever was sent to use something
    using: Option<OwnWay>,
}

/// How long the engine's own walk to what one is to use is let go on at the most, and how long the walker may stand still in it.
const OWN_WAY: (Duration, Duration) = (Duration::from_secs(40), Duration::from_secs(1));

/// The engine's own walk of one sent to use something: it knows ways the map does not.
#[derive(Debug, Clone, Copy, PartialEq)]
struct OwnWay {
    /// when the use was ordered
    ordered: Instant,
    /// where the walker was last seen to have moved to
    at: Pos,
    /// when that was
    moved: Instant,
    /// whether it is over: whatever moves the walker from then on is another order
    over: bool,
}

impl OwnWay {
    /// The next look, the walker at `at` for the use ordered at `ordered`, `now`.
    fn next(before: Option<Self>, ordered: Instant, at: Pos, now: Instant) -> Self {
        let mut way = before.filter(|w| w.ordered == ordered).unwrap_or(Self { ordered, at, moved: now, over: false });
        if flat_distance(way.at, at) + (way.at[1] - at[1]).abs() >= STIRRED {
            (way.at, way.moved) = (at, now);
        }
        way.over |= now.duration_since(way.moved) >= OWN_WAY.1 || now.duration_since(ordered) >= OWN_WAY.0;
        way
    }
}

/// Whether `who`, sent at `ordered` to use something, is still walking there by the engine's own way. (The Soft-Step trial's hidden wall has its button on the far side: the engine led Astarion round to
/// it by the gaps the moving walls had left, and he was called back to the near side after four seconds, time after time, for three minutes and a half, 2026-12-29.)
pub fn on_its_own_way(player: &mut Player, who: &str, ordered: Instant) -> Result<bool, BridgeError> {
    let Some(at) = player.bridge.position(who)? else { return Ok(false) };
    let way = OwnWay::next(player.travel.nearing.using, ordered, at, Instant::now());
    player.travel.nearing.using = Some(way);
    Ok(!way.over)
}

impl Walks {
    /// Notes that `who` has come to `target`.
    pub(super) fn there(&mut self, who: &str, target: &str) {
        self.now = None;
        let key = format!("{who}>{target}");
        self.ways.retain(|(of, ..)| *of != key);
        self.came.retain(|(_, times, _)| times.last().is_some_and(|at| at.elapsed() < IN_VAIN.1));
        match self.came.iter_mut().find(|(of, ..)| *of == key) {
            Some((_, times, away)) => {
                if std::mem::take(away) {
                    times.push(Instant::now());
                }
            }
            None => self.came.push((key, vec![Instant::now()], false)),
        }
    }

    /// Forgets the walk under way: another is begun, or none.
    pub(crate) fn drop_it(&mut self) {
        self.now = None;
    }

    /// Notes that the walk `key` is `d` metres from its end.
    fn off(&mut self, key: &str, d: f64) {
        if let Some((.., away)) = self.came.iter_mut().find(|(of, ..)| of == key).filter(|_| d >= FAR_OFF) {
            *away = true;
        }
    }

    /// Notes that the way of the walk `key` is `left` metres now.
    fn way(&mut self, key: &str, left: f64) {
        self.ways.retain(|(.., since)| since.elapsed() < IN_VAIN.1);
        match self.ways.iter_mut().find(|(of, ..)| of == key) {
            Some((_, _, now, _)) => *now = left,
            None => self.ways.push((key.to_string(), left, left, Instant::now())),
        }
    }

    /// How long the way of the walk `key` was and is, where it has become no errand's.
    fn far_round(&self, key: &str) -> Option<(f64, f64)> {
        self.ways.iter().find(|(of, first, now, _)| of == key && *now > LONGER.0 * first + LONGER.1).map(|(_, first, now, _)| (*first, *now))
    }

    /// Notes that no walk to it could be ordered (a locked door in its way): it is soon taken for none.
    pub(super) fn not_ordered(&mut self) {
        if let Some(now) = self.now.as_mut() {
            now.looks += 2;
            now.refused += 1;
        }
    }

    /// Whether `key` was come to again and again of late.
    fn again_and_again(&self, key: &str) -> bool {
        self.came.iter().any(|(of, times, _)| of == key && times.iter().filter(|at| at.elapsed() < IN_VAIN.1).count() >= IN_VAIN.0)
    }
}

/// Whether an errand of `who` to `target` is in vain: no way leads there, or it was come to time after time already, and left as it was each time. (A trapped chest on Rivington's beach was gone back
/// to from thirty metres off, six times in two minutes: "help to remove the walking back and forth", the user, 2026-12-27. Whatever else sends the party to and fro so is cut short here.)
pub fn in_vain(player: &Player, who: &str, target: &str) -> bool {
    let key = format!("{who}>{target}");
    if let Some((first, now)) = player.travel.nearing.far_round(&key) {
        log_info!(LOG, "the way to {target} is {now:.0} m now, not the {first:.0} m it was gone up to for: let be");
        return true;
    }
    let again = player.travel.nearing.again_and_again(&key);
    if again {
        log_info!(LOG, "{target} was gone up to {} times of late, and nothing came of it: let be", IN_VAIN.0);
    }
    again || walk_up_stalled(player, who, target)
}

/// How many looks in a row the one walking up to something may be no nearer it before no way is taken to lead there.
const NO_WAY_LOOKS: u32 = 6;
/// How long it stands besides, where a walk could be ordered: a door opened on the way takes the better part of a second to swing. (Six looks were 0.4 s of a quick step: the key of the
/// ship's Sharran chest was let be at the open door of the room it lay in, 2026-12-28.)
const NO_WAY_FOR: Duration = Duration::from_millis(1500);
/// How many walks in a row that could not even be ordered tell that no way leads there without waiting any longer.
const NO_WAY_REFUSED: u32 = 3;

/// How far a walker has gone since the last look for it to be on its way, in metres.
const STIRRED: f64 = 0.25;
/// How far one walks round about without coming nearer before that counts as getting no nearer, in metres.
const ROUND_ABOUT: f64 = 60.0;
/// How near a spot it stood at before the walker comes for it to be going to and fro, in metres.
const BACK_AT: f64 = 0.6;

/// The walk up to something.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Nearing {
    /// who walks up to what (`who>what`)
    key: String,
    /// the nearest it got, in metres
    best: f64,
    /// how many looks in a row it has been no nearer
    looks: u32,
    /// where it stood at the last look
    at: Pos,
    /// how far it has walked since it was at its nearest, in metres
    round: f64,
    /// the spots it was seen at since then, the last one last
    stood: Vec<Pos>,
    /// when it last got on: nearer, or further on a way round
    on: Instant,
    /// how many walks in a row could not even be ordered since then
    refused: u32,
}

impl Nearing {
    /// The next look, the walker at `at` and `d` metres from what it goes up to. (One on its way round something gets no nearer for a while: the look is not
    /// held against it. Six metres from an orb and twenty-two by the way, whose first steps led off from it, the host left it after a second, 2026-12-23.)
    /// (But one back where it has stood is on no way round: before the cave-in over Nere the map's way ended at one spot and the engine's at another two metres off, and the
    /// host went from the one to the other twenty seconds long, a bomb in hand: "now walking back and forrth fix it", the user, 2026-12-23.)
    fn next(&self, d: f64, at: Pos) -> Self {
        let apart = |a: Pos| flat_distance(a, at) + (a[1] - at[1]).abs();
        let gone = apart(self.at);
        // (Not the last two: whoever walks slowly is still by those.)
        let back = self.stood.iter().rev().skip(2).any(|spot| apart(*spot) <= BACK_AT);
        let (looks, round) = match () {
            () if d < self.best - 0.3 => (0, 0.0),
            () if gone >= STIRRED && !back && self.round + gone <= ROUND_ABOUT => (self.looks, self.round + gone),
            () => (self.looks + 1, self.round),
        };
        let mut stood = if d < self.best - 0.3 { Vec::new() } else { self.stood.clone() };
        if gone >= STIRRED {
            stood.push(at);
        }
        // (Ordered or not is told after the look: see `not_ordered`.)
        let (on, refused) = if looks > self.looks { (self.on, self.refused) } else { (Instant::now(), 0) };
        Self { key: self.key.clone(), best: d.min(self.best), looks, at, round, stood, on, refused }
    }

    /// Whether it has got no nearer for so long that no way is taken to lead there.
    fn stalled(&self) -> bool {
        self.looks >= NO_WAY_LOOKS && (self.refused >= NO_WAY_REFUSED || self.on.elapsed() >= NO_WAY_FOR)
    }
}

/// Takes a look at the walk of `who` up to `target`, `d` metres off: how many looks in a row it has been no nearer.
pub(super) fn looked(player: &mut Player, who: &str, target: &str, d: f64) -> Result<u32, BridgeError> {
    let (key, at) = (format!("{who}>{target}"), player.bridge.position(who)?.unwrap_or_default());
    // (One on a ladder or in the air gets no nearer for a while, and is on its way all the same. Karlach, on the ladder down to the High Hall's restoration pod, was
    // called off it after two seconds, and the party went into the hall's fight with three of its sixteen slots, and fell, 2026-12-26. Nor does one before a door whose lock is being
    // picked: 173 m were walked to a ring's chest and back, twice, Astarion a step from the last door's lock, 2026-12-27.)
    if super::ladder::on_one(player, who, at)? || chart::jumping(player) || player.story.loot.locks.at_work() {
        return Ok(player.travel.nearing.now.as_ref().filter(|n| n.key == key).map_or(0, |n| n.looks));
    }
    player.travel.nearing.off(&key, d);
    if let Some(left) = player.travel.chart.left(target, at) {
        player.travel.nearing.way(&key, left);
    }
    let next = match player.travel.nearing.now.take().filter(|n| n.key == key) {
        Some(before) => before.next(d, at),
        None => Nearing { key, best: d, looks: 0, at, round: 0.0, stood: vec![at], on: Instant::now(), refused: 0 },
    };
    let looks = next.looks;
    player.travel.nearing.now = Some(next);
    Ok(looks)
}

/// Whether the walk up of `who` to `target` has got no nearer for [`NO_WAY_LOOKS`] looks in a row and [`NO_WAY_FOR`]: no way leads there.
pub fn walk_up_stalled(player: &Player, who: &str, target: &str) -> bool {
    let key = format!("{who}>{target}");
    player.travel.nearing.now.as_ref().is_some_and(|n| n.key == key && n.stalled())
}

/// How much farther off than it should be a thing may be for one whom no way brings any nearer to it, in metres: the last steps are the engine's own.
const LAST_STEPS: f64 = 1.5;

/// How many metres more than usual `who` may be from `target` to begin with it, now that its walk there has come to its end. (The map's way ended a hand's breadth out of reach of Ansur's bones, and the
/// host went to and fro beside them for 35 seconds, 130 m on one spot: "a lot of back and forth walking fix it", the user, 2026-12-30.)
pub(super) fn last_steps(player: &Player, who: &str, target: &str) -> f64 {
    if walk_up_stalled(player, who, target) {
        LAST_STEPS
    } else {
        0.0
    }
}

/// How far from its landing one steps aside, in metres: at least, to leave it to the next, and at the most; and how much higher or lower than it stands.
const OFF_IT: (f64, f64, f64) = (1.2, 3.0, 1.0);

/// The ground about a `landing` to step aside to for one who stands at `from`: the farthest of it with a clear line there.
pub(super) fn off_the_landing(player: &Player, landing: Pos, from: Pos) -> Option<Pos> {
    let level = |p: &Pos| (p[1] - from[1]).abs() <= OFF_IT.2 && flat_distance(*p, landing) >= OFF_IT.0 && !super::harm::lava::on(player, *p);
    let mut near: Vec<Pos> = chart::ground_about(player, landing, OFF_IT.1, 0.5).into_iter().filter(level).collect();
    near.sort_by(|a, b| flat_distance(*b, landing).total_cmp(&flat_distance(*a, landing)));
    near.into_iter().find(|p| chart::clear(player, from, *p) == Some(true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engines_own_way_to_a_use_is_let_go_on_while_the_walker_moves() {
        let begun = Instant::now();
        let after = |ms: u64| begun + Duration::from_millis(ms);
        let mut way = OwnWay::next(None, begun, [0.0; 3], begun);
        for k in 1..60 {
            way = OwnWay::next(Some(way), begun, [f64::from(k), 0.0, 0.0], after(200 * k as u64));
            assert!(!way.over, "twelve seconds round about, on the move all the time");
        }
        let still = OwnWay::next(Some(way), begun, way.at, after(13_000));
        assert!(still.over, "a second on one spot");
        assert!(OwnWay::next(Some(still), begun, [70.0, 0.0, 0.0], after(13_200)).over, "another order moves it now");
        assert!(!OwnWay::next(Some(still), after(14_000), still.at, after(14_000)).over, "sent anew");
        assert!(OwnWay::next(Some(way), begun, [90.0, 0.0, 0.0], after(41_000)).over, "forty seconds at the most");
    }

    #[test]
    fn a_way_round_something_is_not_held_against_the_walker() {
        let start = Nearing { key: "host>orb".into(), best: 6.0, looks: 0, at: [0.0; 3], round: 0.0, stood: vec![[0.0; 3]], on: Instant::now(), refused: 0 };
        let round = (1..=20).fold(start.clone(), |n, i| n.next(7.0, [f64::from(i), 0.0, 0.0]));
        assert_eq!(round.looks, 0, "twenty metres round about");
        assert_eq!((0..6).fold(round, |n, _| n.next(7.0, [20.0, 0.0, 0.0])).looks, 6, "stood still, no nearer");
        let to_and_fro = (1..=10).fold(start.clone(), |n, i| n.next(7.0, [f64::from(i % 2), 0.0, 0.0]));
        assert!(to_and_fro.looks >= NO_WAY_LOOKS, "to and fro is soon told from a way round: {}", to_and_fro.looks);
        assert_eq!(start.next(5.0, [1.0, 0.0, 0.0]).best, 5.0);
        let door = (0..10).fold(start, |n, _| n.next(6.0, [0.0; 3]));
        assert!(!door.stalled(), "a door on the way is still swinging open");
        assert!(Nearing { refused: NO_WAY_REFUSED, ..door.clone() }.stalled(), "no walk could be ordered at all");
        assert!(Instant::now().checked_sub(NO_WAY_FOR).is_none_or(|on| Nearing { on, ..door }.stalled()), "stood long enough");
    }

    #[test]
    fn what_was_come_to_three_times_is_in_vain() {
        let mut walks = Walks::default();
        for _ in 0..2 {
            walks.there("host", "chest");
            walks.there("host", "chest");
            walks.off("host>chest", 30.0);
        }
        assert!(!walks.again_and_again("host>chest"), "twice, however long it stood by it");
        walks.there("host", "chest");
        assert!(walks.again_and_again("host>chest") && !walks.again_and_again("host>door"));
    }

    #[test]
    fn a_way_that_has_become_far_longer_is_no_errand_s() {
        let mut walks = Walks::default();
        walks.way("host>button", 54.0);
        walks.way("host>button", 180.0);
        assert_eq!(walks.far_round("host>button"), None, "round a corner");
        walks.way("host>button", 389.0);
        assert_eq!(walks.far_round("host>button"), Some((54.0, 389.0)));
        walks.there("host", "button");
        assert_eq!(walks.far_round("host>button"), None, "come to all the same");
    }
}
