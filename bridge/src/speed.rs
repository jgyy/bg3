//! Game speed: the bridge stands in front of `clock_gettime` and `gettimeofday` (and, on macOS, of the other clocks
//! the game reads there: `crate::mac::clocks`), so the game's clocks can run faster than real time.
//!
//! At speed 1 (the default) every call goes straight to the C library. At speed `s`, each clock chosen to run fast
//! reads `v0 + (r - r0) * s`, where `(r0, v0)` is the real and the game's time on that clock when the speed (or the
//! choice of clocks) last changed: the game's clocks never jump or run backwards, they only run faster, and a clock no
//! longer chosen keeps the time it gained. The game paces itself by the wall clock (`CLOCK_REALTIME`, as measured:
//! the steady clocks alone change nothing), so all of them run fast by default (`gettimeofday` too); `configure`'s
//! `clocks` chooses others. `BG3BOT_SPEED` sets the starting speed; the bot changes it through `configure`.
//!
//! A fast clock runs ahead of the real one, further every second, and the kernel knows only the real one. So a wait
//! *until* a time read off a fast clock (`pthread_cond_timedwait`, `sem_timedwait` ...) must be told the real time at
//! which the game's clock will show it ([`real_deadline`], used by [`crate::waits`]): handed on as given, it would
//! last as long as the game has been running fast, and the next one twice that (a loading screen at 0% for minutes).
//! The bridge's own threads read real time ([`real_time_here`]): their waits are the bridge's, not the game's; and
//! what the bridge times or stamps itself uses [`real_ms`] and [`real_unix_ms`].

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};

thread_local! {
    /// Set on the bridge's own threads: they read real time.
    static OWN_THREAD: Cell<bool> = const { Cell::new(false) };
}

/// Makes this thread (one of the bridge's own) read real time whatever the game's speed.
pub fn real_time_here() {
    let _ = OWN_THREAD.try_with(|own| own.set(true));
}

/// Whether this thread is one of the bridge's own.
fn own_thread() -> bool {
    OWN_THREAD.try_with(Cell::get).unwrap_or(false)
}

/// Real time on the steady clock, in milliseconds (for what the bridge times itself).
pub fn real_ms() -> u64 {
    real_ns(libc::CLOCK_MONOTONIC) / 1_000_000
}

/// Real time on the steady clock, in microseconds (0 where the C library's clock is not to be had).
pub fn real_us() -> u64 {
    real_ns(libc::CLOCK_MONOTONIC) / 1_000
}

/// Real time since the Unix epoch, in milliseconds (for what the bridge stamps itself).
pub fn real_unix_ms() -> u64 {
    real_ns(libc::CLOCK_REALTIME) / 1_000_000
}

/// The least real time from the start of one frame to the next, in microseconds (0: none).
static PACE: AtomicU64 = AtomicU64::new(0);
/// When the last frame was let start, on the real clock.
static STARTED: AtomicU64 = AtomicU64::new(0);

/// Has the game draw no more than `fps` frames a real second (0: as many as it can). Its own limit goes by its clock, which the bot runs fast; without
/// one it kept the graphics chip at 98% of its time, and what else was on the screen waited for its frames.
pub fn pace(fps: u32) {
    PACE.store(if fps == 0 { 0 } else { 1_000_000 / u64::from(fps) }, Ordering::Relaxed);
}

/// How long a frame that would start at `now` waits, the last one started at `last`, with `least` between the two (all in microseconds).
fn early_by(now: u64, last: u64, least: u64) -> u64 {
    (last + least).saturating_sub(now).min(least)
}

/// Holds a new frame back until it is due (see [`pace`]).
pub fn wait_for_its_turn() {
    let least = PACE.load(Ordering::Relaxed);
    if least == 0 {
        return;
    }
    let now = real_us();
    let early = early_by(now, STARTED.load(Ordering::Relaxed), least);
    if early > 0 {
        std::thread::sleep(std::time::Duration::from_micros(early));
    }
    STARTED.store(now + early, Ordering::Relaxed);
}

/// The clocks that may run fast (by id): `CLOCK_REALTIME`, `CLOCK_MONOTONIC`, `CLOCK_MONOTONIC_RAW`,
/// `CLOCK_REALTIME_COARSE`, `CLOCK_MONOTONIC_COARSE`, `CLOCK_BOOTTIME` (not the CPU-time clocks).
#[cfg(target_os = "linux")]
pub(crate) const CLOCKS: [libc::clockid_t; 6] = [0, 1, 4, 5, 6, 7];
/// The clocks that may run fast (by id): `CLOCK_REALTIME`, `CLOCK_MONOTONIC_RAW`, `CLOCK_MONOTONIC_RAW_APPROX`,
/// `CLOCK_MONOTONIC`, `CLOCK_UPTIME_RAW` (Mach's clock) and `CLOCK_UPTIME_RAW_APPROX` (not the CPU-time clocks).
#[cfg(target_os = "macos")]
pub(crate) const CLOCKS: [libc::clockid_t; 6] = [0, 4, 5, 6, 8, 9];
/// The clocks that run fast by default (bit = clock id): all that may.
const ALL: u64 = 1 << CLOCKS[0] | 1 << CLOCKS[1] | 1 << CLOCKS[2] | 1 << CLOCKS[3] | 1 << CLOCKS[4] | 1 << CLOCKS[5];
/// The speed in thousandths (1000: real time).
static SPEED_MILLI: AtomicU64 = AtomicU64::new(1000);
/// Which clocks run fast (bit = clock id).
static FAST: AtomicU64 = AtomicU64::new(ALL);
/// Each clock's real time, in nanoseconds, when the speed last changed (0: never changed).
static REAL_BASE: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
/// Each clock's game time, in nanoseconds, when the speed last changed.
static GAME_BASE: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
/// A seqlock's generation: odd while the speed and bases change.
static GEN: AtomicU64 = AtomicU64::new(0);
/// Which clock ids (bit = id) the game has read, to see which clocks matter (set once per id: no contention).
static USED: AtomicU64 = AtomicU64::new(0);

/// The type of `clock_gettime`.
type ClockFn = unsafe extern "C" fn(libc::clockid_t, *mut libc::timespec) -> libc::c_int;
/// The type of `gettimeofday`.
type TimeOfDayFn = unsafe extern "C" fn(*mut libc::timeval, *mut libc::c_void) -> libc::c_int;

/// The C library's function `name`, found once and kept in `cache` (None while not found).
#[cfg(target_os = "linux")]
fn next(name: &str, cache: &AtomicU64) -> Option<usize> {
    let mut p = cache.load(Ordering::Relaxed);
    if p == 0 {
        p = crate::behind(name) as u64;
        cache.store(p, Ordering::Relaxed);
    }
    (p != 0).then_some(p as usize)
}

/// The C library's `clock_gettime` (the bridge's own name for it is the hook, there).
#[cfg(target_os = "linux")]
fn real() -> Option<ClockFn> {
    /// The function, once found.
    static REAL: AtomicU64 = AtomicU64::new(0);
    // SAFETY: a non-null result is the C library's clock_gettime.
    next("clock_gettime", &REAL).map(|p| unsafe { std::mem::transmute::<usize, ClockFn>(p) })
}

/// The C library's `gettimeofday`.
#[cfg(target_os = "linux")]
fn real_time_of_day() -> Option<TimeOfDayFn> {
    /// The function, once found.
    static REAL: AtomicU64 = AtomicU64::new(0);
    // SAFETY: a non-null result is the C library's gettimeofday.
    next("gettimeofday", &REAL).map(|p| unsafe { std::mem::transmute::<usize, TimeOfDayFn>(p) })
}

/// The C library's `clock_gettime`: what the bridge itself links to (only the game's own imports lead to the hook).
#[cfg(target_os = "macos")]
fn real() -> Option<ClockFn> {
    Some(libc::clock_gettime)
}

/// The C library's `gettimeofday`.
#[cfg(target_os = "macos")]
fn real_time_of_day() -> Option<TimeOfDayFn> {
    Some(libc::gettimeofday)
}

/// Real time on `clock`, in nanoseconds.
fn real_ns(clock: libc::clockid_t) -> u64 {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    if let Some(f) = real() {
        // SAFETY: a valid clock id and out-pointer.
        unsafe { f(clock, &mut ts) };
    }
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}

/// The index of a clock that may run fast.
fn index(clock: libc::clockid_t) -> Option<usize> {
    CLOCKS.iter().position(|&c| c == clock)
}

/// The game's time on clock number `i` (of [`CLOCKS`]) for real time `r` (reads the speed and bases consistently).
fn game_ns(i: usize, r: u64) -> u64 {
    loop {
        let g1 = GEN.load(Ordering::Acquire);
        if g1 % 2 == 1 {
            std::hint::spin_loop();
            continue;
        }
        let fast = FAST.load(Ordering::Acquire) & (1 << CLOCKS[i]) != 0;
        let rate = if fast { SPEED_MILLI.load(Ordering::Acquire) } else { 1000 };
        let (rb, gb) = (REAL_BASE[i].load(Ordering::Acquire), GAME_BASE[i].load(Ordering::Acquire));
        if GEN.load(Ordering::Acquire) == g1 {
            if rb == 0 {
                return r;
            }
            return gb + ((r.saturating_sub(rb) as u128 * rate as u128) / 1000) as u64;
        }
    }
}

/// What `clock` shows the game when its real time is `real` nanoseconds: its own faster time once the speed was
/// ever changed, real time on a clock that never runs fast and on the bridge's own threads.
pub fn shown(clock: libc::clockid_t, real: u64) -> u64 {
    match index(clock) {
        Some(i) if REAL_BASE[i].load(Ordering::Relaxed) != 0 && !own_thread() => game_ns(i, real),
        _ => real,
    }
}

/// How fast clock number `i` runs now, in thousandths.
fn rate(i: usize) -> u64 {
    if FAST.load(Ordering::Acquire) & (1 << CLOCKS[i]) != 0 {
        SPEED_MILLI.load(Ordering::Acquire).max(1)
    } else {
        1000
    }
}

/// A wait longer than this (ten years, in nanoseconds) is a wait for ever: its deadline is left as given.
const FOR_EVER: i64 = 315_360_000_000_000_000;

/// The real time (nanoseconds, on the clock it was counted on) at which a wait until `deadline` must end. The caller
/// read `deadline` off one of `clocks` (when it cannot say which, the one whose time now is nearest), most likely
/// through the bridge's fast clock: the time left on the game's clock is counted down at the game's speed. None when
/// the deadline is to be handed on as given: on a bridge thread, on a clock that never ran fast, or counted on the
/// real clock after all (a time the real clock has yet to reach although the game's has long passed it).
pub fn real_deadline(clocks: &[libc::clockid_t], deadline: i64) -> Option<i64> {
    if own_thread() {
        return None;
    }
    let mut nearest: Option<(usize, i64, i64)> = None;
    for &clock in clocks {
        let Some(i) = index(clock) else { continue };
        let real = real_ns(clock);
        let game = game_ns(i, real) as i64;
        if nearest.is_none_or(|(_, _, best)| (deadline - game).abs() < (deadline - best).abs()) {
            nearest = Some((i, real as i64, game));
        }
    }
    let (i, real_now, game_now) = nearest?;
    if REAL_BASE[i].load(Ordering::Acquire) == 0 {
        return None;
    }
    let left = deadline - game_now;
    if left >= 0 {
        return (left < FOR_EVER).then(|| real_now + (left as i128 * 1000 / rate(i) as i128) as i64);
    }
    let real_left = deadline - real_now;
    if real_left > 0 && real_left < -left {
        return None;
    }
    // Past already on the game's clock: the wait ends at once.
    Some(real_now)
}

/// Changes the speed and the clocks that run fast together: every clock is rebased first, so none jumps.
fn change(speed_milli: u64, fast: u64) {
    let bases: Vec<(u64, u64)> = (0..CLOCKS.len())
        .map(|i| {
            let r = real_ns(CLOCKS[i]);
            (r, game_ns(i, r))
        })
        .collect();
    GEN.fetch_add(1, Ordering::AcqRel);
    for (i, (r, g)) in bases.into_iter().enumerate() {
        REAL_BASE[i].store(r, Ordering::Release);
        GAME_BASE[i].store(g, Ordering::Release);
    }
    SPEED_MILLI.store(speed_milli, Ordering::Release);
    FAST.store(fast, Ordering::Release);
    GEN.fetch_add(1, Ordering::AcqRel);
}

/// Sets the speed (1.0 is real time; clamped to 0.25 to 16: ten times was asked for, 2026-12-14).
pub fn set(speed: f64) {
    let milli = (speed.clamp(0.25, 16.0) * 1000.0).round() as u64;
    change(milli, FAST.load(Ordering::Relaxed));
    crate::log!("speed: {:.2}x", milli as f64 / 1000.0);
}

/// Chooses the clocks that run fast (by id; those that may not are ignored).
pub fn set_clocks(ids: &[u32]) {
    let fast = ids.iter().filter(|&&id| CLOCKS.contains(&(id as libc::clockid_t))).fold(0u64, |m, &id| m | 1 << id);
    change(SPEED_MILLI.load(Ordering::Relaxed), fast);
    crate::log!("fast clocks: {:?}", fast_clocks());
}

/// The speed now.
pub fn get() -> f64 {
    SPEED_MILLI.load(Ordering::Relaxed) as f64 / 1000.0
}

/// The clocks that run fast now (by id).
pub fn fast_clocks() -> Vec<u32> {
    let fast = FAST.load(Ordering::Relaxed);
    (0..64).filter(|i| fast & (1 << i) != 0).collect()
}

/// Sets the starting speed from `BG3BOT_SPEED`, if given.
pub fn init_from_env() {
    if let Some(s) = std::env::var("BG3BOT_SPEED").ok().and_then(|s| s.parse::<f64>().ok()) {
        set(s);
    }
}

/// The clock ids the game has read.
pub fn clocks_used() -> Vec<u32> {
    let used = USED.load(Ordering::Relaxed);
    (0..64).filter(|i| used & (1 << i) != 0).collect()
}

/// Hook: `clock_gettime`, faster on the chosen clocks when the speed is not 1.
///
/// # Safety
/// Called with a clock id and a valid out-pointer, like the C library's.
#[cfg_attr(target_os = "linux", no_mangle)]
pub unsafe extern "C" fn clock_gettime(clock: libc::clockid_t, tp: *mut libc::timespec) -> libc::c_int {
    // (The clock's number is signed on Linux and not on macOS.)
    #[allow(clippy::unnecessary_cast)]
    let bit = 1u64 << (clock as u32 & 63);
    if USED.load(Ordering::Relaxed) & bit == 0 {
        USED.fetch_or(bit, Ordering::Relaxed);
    }
    let Some(f) = real() else { return -1 };
    let r = f(clock, tp);
    if r == 0 && index(clock).is_some() {
        if let Some(ts) = tp.as_mut() {
            let real = ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64;
            let g = shown(clock, real);
            if g != real {
                ts.tv_sec = (g / 1_000_000_000) as libc::time_t;
                ts.tv_nsec = (g % 1_000_000_000) as libc::c_long;
            }
        }
    }
    r
}

/// Hook: `gettimeofday`, the wall clock's time as [`clock_gettime`] gives it (faster when the wall clock is chosen).
///
/// # Safety
/// Called with out-pointers that are valid or null, like the C library's.
#[cfg_attr(target_os = "linux", no_mangle)]
pub unsafe extern "C" fn gettimeofday(tv: *mut libc::timeval, tz: *mut libc::c_void) -> libc::c_int {
    if tv.is_null() || REAL_BASE[0].load(Ordering::Relaxed) == 0 {
        return match real_time_of_day() {
            Some(f) => f(tv, tz),
            None => -1,
        };
    }
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    let r = clock_gettime(libc::CLOCK_REALTIME, &mut ts);
    if let Some(out) = tv.as_mut() {
        out.tv_sec = ts.tv_sec;
        out.tv_usec = (ts.tv_nsec / 1000) as libc::suseconds_t;
    }
    r
}

/// Held by each test that changes the speed (the speed is the process's: such tests run one at a time).
#[cfg(test)]
pub(crate) static TEST_SPEED: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    /// The time `clock` shows through the hook.
    fn hooked(clock: libc::clockid_t) -> i64 {
        let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        assert_eq!(unsafe { clock_gettime(clock, &mut ts) }, 0);
        ts.tv_sec * 1_000_000_000 + ts.tv_nsec
    }

    #[test]
    fn a_deadline_on_a_fast_clock_is_met_at_the_game_s_speed() {
        let _one_at_a_time = TEST_SPEED.lock().unwrap_or_else(|e| e.into_inner());
        set(4.0);
        // Let the game's clock run ahead of the real one (three times a real 100 ms: 300 ms ahead).
        std::thread::sleep(std::time::Duration::from_millis(100));
        for clock in [libc::CLOCK_REALTIME, libc::CLOCK_MONOTONIC] {
            let (real_now, game_now) = (real_ns(clock) as i64, hooked(clock));
            assert!(game_now - real_now > 250_000_000, "the fast clock is ahead");
            // 400 ms of game time are 100 ms of real time, whichever of the two clocks the caller meant.
            let real = real_deadline(&[libc::CLOCK_REALTIME, libc::CLOCK_MONOTONIC], game_now + 400_000_000).unwrap();
            assert!((90_000_000..120_000_000).contains(&(real - real_now)), "{} ms", (real - real_now) / 1_000_000);
            // A deadline just missed ends the wait at once.
            let real = real_deadline(&[clock], game_now - 1_000_000).unwrap();
            assert!((real - real_now).abs() < 20_000_000);
            // A time counted on the real clock (which the game's has long passed) is left alone.
            assert_eq!(real_deadline(&[clock], real_now + 50_000_000), None);
        }
        // A wait for ever stays one.
        assert_eq!(real_deadline(&[libc::CLOCK_REALTIME], i64::MAX - 5), None);
        set(1.0);
        // Slowed down, the game's clock keeps its lead: its deadlines are still its own.
        let (real_now, game_now) = (real_ns(libc::CLOCK_MONOTONIC) as i64, hooked(libc::CLOCK_MONOTONIC));
        let real = real_deadline(&[libc::CLOCK_MONOTONIC], game_now + 100_000_000).unwrap();
        assert!((90_000_000..120_000_000).contains(&(real - real_now)));
    }

    #[test]
    fn the_bridge_s_own_threads_read_real_time() {
        let _one_at_a_time = TEST_SPEED.lock().unwrap_or_else(|e| e.into_inner());
        set(4.0);
        std::thread::sleep(std::time::Duration::from_millis(50));
        let ahead = std::thread::spawn(|| {
            real_time_here();
            let lead = hooked(libc::CLOCK_MONOTONIC) - real_ns(libc::CLOCK_MONOTONIC) as i64;
            (lead, real_deadline(&[libc::CLOCK_MONOTONIC], hooked(libc::CLOCK_MONOTONIC) + 1_000_000))
        })
        .join()
        .unwrap();
        assert!(ahead.0.abs() < 20_000_000, "{} ms ahead on a bridge thread", ahead.0 / 1_000_000);
        assert_eq!(ahead.1, None, "a bridge thread's deadlines are real already");
        assert!(hooked(libc::CLOCK_MONOTONIC) - real_ns(libc::CLOCK_MONOTONIC) as i64 > 100_000_000, "the game's threads read the fast clock");
        set(1.0);
    }

    #[test]
    fn the_clocks_run_faster_without_jumping() {
        let _one_at_a_time = TEST_SPEED.lock().unwrap_or_else(|e| e.into_inner());
        let raw = index(4).unwrap();
        let wall = index(0).unwrap();
        let before = game_ns(raw, real_ns(4));
        set(4.0);
        let r0 = real_ns(4);
        let g0 = game_ns(raw, r0);
        assert!(g0 >= before, "never backwards");
        assert_eq!(game_ns(raw, r0 + 1_000_000) - g0, 4_000_000);
        let w0 = real_ns(0);
        assert_eq!(game_ns(wall, w0 + 1_000_000) - game_ns(wall, w0), 4_000_000, "the wall clock paces the game");
        set_clocks(&[4, 2]);
        assert_eq!(fast_clocks(), vec![4], "a CPU-time clock never runs fast");
        let w1 = real_ns(0);
        assert_eq!(game_ns(wall, w1 + 1_000_000) - game_ns(wall, w1), 1_000_000, "a clock left out runs at real speed");
        set(1.0);
        let r2 = real_ns(4);
        let g2 = game_ns(raw, r2);
        assert!(g2 >= g0, "slowing down keeps the time gained");
        assert_eq!(game_ns(raw, r2 + 1_000_000) - g2, 1_000_000);
        #[allow(clippy::unnecessary_cast)]
        set_clocks(&CLOCKS.map(|c| c as u32));
        assert_eq!(fast_clocks().len(), CLOCKS.len(), "all of them again");
        assert_eq!(get(), 1.0);
    }

    #[test]
    fn a_frame_too_early_waits_for_its_turn() {
        assert_eq!(early_by(100_000, 90_000, 16_666), 6_666);
        assert_eq!(early_by(120_000, 90_000, 16_666), 0, "late already");
        assert_eq!(early_by(100, 1_000_000, 16_666), 16_666, "never longer than one frame's time");
    }
}
