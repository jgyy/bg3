//! The average frame rate at normal speed, which the graphics ladder is judged by: while the game is played, it is
//! slowed to 1x for some seconds now and then and the frames of those seconds counted (a sped-up game draws fewer
//! frames: that is its speed's doing, not the graphics'); the graphics are judged by the average of the last few
//! such measurements.
//!
//! And whether the world about the party is still being read from the disk ([`Reads`]): that takes real time, however fast the game's clock runs.

use std::time::{Duration, Instant};

/// How long after the bot starts the first measurement is taken. (A minute after each start, and every five minutes, the game was
/// slowed for eleven seconds: the party walked at a crawl, and once waited out a whole enemy's turn so.)
pub const FIRST: Duration = Duration::from_secs(10 * 60);
/// How long after a measurement the next is taken.
pub const EVERY: Duration = Duration::from_secs(20 * 60);
/// How long after a measurement broken off (the play stopped) it is tried again.
const AGAIN: Duration = Duration::from_secs(30);
/// How long the game is given at 1x before its frames are counted.
const SETTLE: Duration = Duration::from_secs(1);
/// How long the frames are counted.
const MEASURE: Duration = Duration::from_secs(3);
/// How many of the latest measurements the average the graphics are judged by is taken over.
const SAMPLES: usize = 3;

/// A measurement under way.
#[derive(Debug, Clone, Copy)]
struct Probe {
    /// since when the game runs at 1x for it
    since: Instant,
    /// the frame count and time the counting started at (None: the game still settling)
    from: Option<(i64, Instant)>,
}

/// Measures the frame rate at 1x speed now and then.
#[derive(Debug)]
pub struct Meter {
    /// when the next measurement is due
    due: Instant,
    /// the measurement under way
    probe: Option<Probe>,
    /// the latest frame rates measured, [`SAMPLES`] at most
    samples: Vec<f64>,
}

impl Meter {
    /// A meter whose first measurement is due [`FIRST`] after `now`.
    pub fn new(now: Instant) -> Self {
        Meter { due: now + FIRST, probe: None, samples: Vec::new() }
    }

    /// Whether the game is to run at 1x now, for a measurement.
    pub fn probing(&self) -> bool {
        self.probe.is_some()
    }

    /// Goes on measuring at time `now`: `frame` is the count of frames drawn, `playing` whether the game is being
    /// played (a scene or a loading screen is no measure of it). The frame rate of the measurement just taken, and,
    /// once a few are in, the average of the latest of them, which the graphics are judged by.
    pub fn follow(&mut self, frame: i64, playing: bool, now: Instant) -> Option<(f64, Option<f64>)> {
        let Some(probe) = self.probe else {
            if playing && now >= self.due {
                self.probe = Some(Probe { since: now, from: None });
            }
            return None;
        };
        if !playing {
            self.probe = None;
            self.due = now + AGAIN;
            return None;
        }
        match probe.from {
            None if now.duration_since(probe.since) >= SETTLE => self.probe = Some(Probe { from: Some((frame, now)), ..probe }),
            Some((first, at)) if now.duration_since(at) >= MEASURE => {
                self.probe = None;
                self.due = now + EVERY;
                // (A frame count that fell is a game started again: nothing was measured.)
                if frame <= first {
                    return None;
                }
                let fps = (frame - first) as f64 / now.duration_since(at).as_secs_f64();
                self.samples.push(fps);
                if self.samples.len() > SAMPLES {
                    self.samples.remove(0);
                }
                let average = (self.samples.len() == SAMPLES).then(|| self.samples.iter().sum::<f64>() / SAMPLES as f64);
                return Some((fps, average));
            }
            _ => {}
        }
        None
    }

    /// Forgets the measurements taken (the graphics changed: they are no measure of what comes).
    pub fn forget(&mut self, now: Instant) {
        *self = Meter::new(now);
    }
}

/// How long what the game reads is counted at a time.
const LOOK: Duration = Duration::from_millis(200);
/// How many bytes a second it reads while a part of the world comes in (a load's last half second and a passage's: 100 to 590 million; standing about: under two).
const HEAVY: f64 = 10.0e6;
/// How long it is to read less than that before the world about the party is taken to be there: it comes in by bursts, with breaks between them.
const QUIET: Duration = Duration::from_millis(600);

/// The watch on what the game still reads of the world about the party. ("The game speed will cause map and etc not to fully load before character starts moving", the user, 2026-12-26;
/// and again the same evening, "sometimes it didnt load map fully and characters started moving around": the first break of a fifth of a second was taken for the end of it.)
#[derive(Debug, Default)]
pub struct Reads {
    /// how many bytes it had read at the last look, and when that was
    last: Option<(u64, Instant)>,
    /// when it last was seen to read a lot
    heavy: Option<Instant>,
}

impl Reads {
    /// Takes in that the game has read `bytes` so far.
    pub fn note(&mut self, bytes: u64, now: Instant) {
        let Some((before, at)) = self.last else {
            self.last = Some((bytes, now));
            return;
        };
        let span = now.duration_since(at);
        if span < LOOK {
            return;
        }
        self.last = Some((bytes, now));
        if bytes.saturating_sub(before) as f64 / span.as_secs_f64() >= HEAVY {
            self.heavy = Some(now);
        }
    }

    /// Whether a part of the world is being read in `now`, or was until a moment ago.
    pub fn busy(&self, now: Instant) -> bool {
        self.heavy.is_some_and(|heavy| now.duration_since(heavy) < QUIET)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_world_still_read_in_is_told_from_one_that_stands() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut reads = Reads::default();
        reads.note(1_000_000_000, at(0));
        reads.note(1_000_300_000, at(250));
        assert!(!reads.busy(at(250)), "a trickle");
        reads.note(1_050_300_000, at(500));
        assert!(reads.busy(at(500)), "a passage's burst");
        reads.note(1_050_300_000, at(750));
        assert!(reads.busy(at(750)), "a break between two bursts");
        reads.note(1_060_300_000, at(1000));
        reads.note(1_060_400_000, at(1400));
        assert!(reads.busy(at(1400)), "quiet for a moment only");
        assert!(!reads.busy(at(1700)), "all there");
    }

    /// A whole measurement starting at `at` in which `fps` frames a second are drawn.
    fn measure(meter: &mut Meter, at: Instant, fps: u32) -> Option<(f64, Option<f64>)> {
        meter.follow(1000, true, at);
        assert!(meter.probing(), "slowed to 1x");
        meter.follow(1000, true, at + SETTLE);
        let taken = meter.follow(1000 + i64::from(fps) * MEASURE.as_secs() as i64, true, at + SETTLE + MEASURE);
        assert!(!meter.probing(), "back to its speed");
        taken
    }

    #[test]
    fn frames_are_counted_at_one_x_and_judged_by_their_average() {
        let start = Instant::now();
        let mut meter = Meter::new(start);
        assert_eq!(meter.follow(0, true, start), None);
        assert!(!meter.probing(), "not due yet");
        let next = SETTLE + MEASURE + EVERY;
        assert_eq!(measure(&mut meter, start + FIRST, 70), Some((70.0, None)));
        assert_eq!(measure(&mut meter, start + FIRST + next, 50), Some((50.0, None)));
        assert_eq!(measure(&mut meter, start + FIRST + next * 2, 60), Some((60.0, Some(60.0))), "the three averaged");
        assert_eq!(measure(&mut meter, start + FIRST + next * 3, 100), Some((100.0, Some(70.0))), "the latest three");
    }

    #[test]
    fn a_scene_breaks_a_measurement_off() {
        let start = Instant::now();
        let mut meter = Meter::new(start);
        meter.follow(0, true, start + FIRST);
        assert_eq!(meter.follow(10, false, start + FIRST + SETTLE), None);
        assert!(!meter.probing());
        meter.follow(20, true, start + FIRST + SETTLE + AGAIN);
        assert!(meter.probing(), "tried again soon after");
    }
}
