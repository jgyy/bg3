//! The walks ordered of each character, and when the one under way is ended for the next.
//!
//! The game's walk order does not take the place of the walk under way: it is put behind it, in a queue of the character's
//! own. A walker sent elsewhere first went all the way to every spot it had been sent to before: the host ran round two
//! bodies for a minute, and a companion called to the host once a second went to wherever the host had been, spot by spot.
//! The queue is emptied first, then, unless the walk under way leads by the new spot anyway (emptied, the walker starts
//! afresh, a third of a second slower).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::osi::{flat_distance, guid, Pos};

/// How near the end of a walk a walker has made it, in metres.
const ARRIVED: f64 = 1.0;
/// How much longer than the straight line the way over the spot under way may be: in metres, or as a share of the line.
const DETOUR: (f64, f64) = (1.0, 0.15);
/// How long after its order a walk may still be under way.
const LASTS: Duration = Duration::from_secs(30);
/// How long a walker may stand where it was ordered from, and how near that spot it counts as standing there, before its
/// queue is taken to be stuck.
const STANDS: (Duration, f64) = (Duration::from_secs(1), 0.3);

/// A walk ordered.
#[derive(Debug, Clone, Copy)]
struct Walk {
    /// where the walker stood (as first ordered from about there)
    from: Pos,
    /// since when it has been ordered about from there
    stood: Instant,
    /// where it was sent
    to: Pos,
    /// when
    at: Instant,
}

/// The last walk ordered of each character, by GUID, until another order is given it.
#[derive(Debug, Clone, Default)]
pub(super) struct Walks(Arc<Mutex<HashMap<String, Walk>>>);

impl Walks {
    /// Notes that `who`, at `from`, is ordered to walk to `to`; whether its queue is to be emptied before that.
    pub(super) fn order(&self, who: &str, from: Pos, to: Pos) -> bool {
        let Ok(mut walks) = self.0.lock() else { return false };
        let last = walks.get(guid(who)).copied();
        let emptied = last.is_some_and(|last| in_the_way(&last, last.at.elapsed(), last.stood.elapsed(), from, to));
        // (Ordered again and again from one spot, it has stood there since the first of them: counted from the last one alone, a host
        // ordered on ten times a second stood in a doorway for two minutes behind an order that never ended.)
        let now = Instant::now();
        let (from, stood) = last.filter(|last| !emptied && flat_distance(from, last.from) <= STANDS.1).map_or((from, now), |last| (last.from, last.stood));
        walks.insert(guid(who).to_string(), Walk { from, stood, to, at: now });
        emptied
    }

    /// Whether a walk ordered of `who`, now at `from`, is still under way; it is taken to be ended then.
    pub(super) fn end(&self, who: &str, from: Pos) -> bool {
        let last = self.0.lock().ok().and_then(|mut walks| walks.remove(guid(who)));
        last.is_some_and(|last| last.at.elapsed() <= LASTS && flat_distance(from, last.to) > ARRIVED / 2.0)
    }

    /// Where `who` was sent last, unless another order was given it since.
    pub(super) fn sent_to(&self, who: &str) -> Option<Pos> {
        self.0.lock().ok()?.get(guid(who)).map(|walk| walk.to)
    }

    /// Notes that `who` was given an order other than a walk.
    pub(super) fn other_order(&self, who: &str) {
        if let Ok(mut walks) = self.0.lock() {
            walks.remove(guid(who));
        }
    }
}

/// Whether the walk `last`, ordered `since` ago, is still under way for a walker now at `from` and takes it out of its way
/// to `to`, or has not got it anywhere in the time `stood` it has been ordered on from its spot.
fn in_the_way(last: &Walk, since: Duration, stood: Duration, from: Pos, to: Pos) -> bool {
    let left = flat_distance(from, last.to);
    if left <= ARRIVED || since > LASTS {
        return false;
    }
    let straight = flat_distance(from, to);
    let stands = stood >= STANDS.0 && flat_distance(from, last.from) <= STANDS.1;
    stands || left + flat_distance(last.to, to) - straight > DETOUR.0.max(DETOUR.1 * straight)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A spot on level ground.
    fn p(x: f64, z: f64) -> Pos {
        [x, 0.0, z]
    }

    #[test]
    fn a_walk_elsewhere_ends_the_one_under_way() {
        let walks = Walks::default();
        assert!(!walks.order("Tav_1", p(0.0, 0.0), p(10.0, 0.0)), "the first walk: nothing is under way");
        assert!(!walks.order("Tav_1", p(6.0, 0.0), p(20.0, 1.0)), "farther along the same way: it runs on");
        assert!(walks.order("Tav_1", p(8.0, 0.0), p(8.0, 9.0)), "off to the side: not to the old spot first");
        assert!(walks.order("Tav_1", p(8.0, 2.0), p(0.0, 2.0)), "back");
        assert!(!walks.order("Tav_1", p(0.5, 2.0), p(0.0, 9.0)), "arrived: nothing is left of the walk before");
    }

    #[test]
    fn a_walker_is_stopped_once_and_only_on_its_way() {
        let walks = Walks::default();
        assert!(!walks.end("Tav_1", p(0.0, 0.0)), "never sent anywhere");
        walks.order("Tav_1", p(0.0, 0.0), p(10.0, 0.0));
        assert!(walks.end("Tav_1", p(7.0, 0.0)), "three metres to go");
        assert!(!walks.end("Tav_1", p(7.0, 0.0)), "stopped already");
        walks.order("Tav_1", p(7.0, 0.0), p(10.0, 0.0));
        assert!(!walks.end("Tav_1", p(9.8, 0.0)), "there");
    }

    #[test]
    fn another_order_or_time_ends_what_is_known_of_a_walk() {
        let walks = Walks::default();
        walks.order("Tav_1", p(0.0, 0.0), p(10.0, 0.0));
        walks.other_order("Tav_1");
        assert!(!walks.order("Tav_1", p(1.0, 0.0), p(-10.0, 0.0)), "a jump ordered since: it is not to be ended");
        let last = Walk { from: p(0.0, 0.0), stood: Instant::now(), to: p(10.0, 0.0), at: Instant::now() };
        assert!(!in_the_way(&last, LASTS * 2, LASTS * 2, p(1.0, 0.0), p(-10.0, 0.0)), "long over");
        assert!(in_the_way(&last, STANDS.0, STANDS.0, p(0.1, 0.0), p(10.0, 0.0)), "the same walk again, of one who did not go: afresh");
    }

    #[test]
    fn one_ordered_on_at_every_step_has_stood_since_the_first() {
        let walks = Walks::default();
        walks.order("Tav_1", p(0.0, 0.0), p(10.0, 0.0));
        let first = walks.0.lock().unwrap()["Tav_1"].stood;
        assert!(!walks.order("Tav_1", p(0.1, 0.0), p(10.0, 0.0)), "only just ordered");
        assert_eq!(walks.0.lock().unwrap()["Tav_1"].stood, first, "standing still");
        walks.order("Tav_1", p(0.2, 0.0), p(10.0, 0.0));
        walks.order("Tav_1", p(0.4, 0.0), p(10.0, 0.0));
        assert!(walks.0.lock().unwrap()["Tav_1"].stood > first, "creeping on is going");
        let last = Walk { from: p(0.0, 0.0), stood: first, to: p(10.0, 0.0), at: Instant::now() };
        assert!(in_the_way(&last, Duration::from_millis(100), STANDS.0, p(0.1, 0.0), p(10.0, 0.0)), "a second there: the queue is stuck, however lately ordered");
    }
}
