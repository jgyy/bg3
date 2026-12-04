//! Game speed: the bridge defines `clock_gettime` and `gettimeofday`, so the game's clocks can run faster than real
//! time.
//!
//! At speed 1 (the default) every call goes straight to the C library. At speed `s`, each clock chosen to run fast
//! reads `v0 + (r - r0) * s`, where `(r0, v0)` is the real and the game's time on that clock when the speed (or the
//! choice of clocks) last changed: the game's clocks never jump or run backwards, they only run faster, and a clock no
//! longer chosen keeps the time it gained. The game paces itself by the wall clock (`CLOCK_REALTIME`, as measured:
//! the steady clocks alone change nothing), so all of them run fast by default (`gettimeofday` too); `configure`'s
//! `clocks` chooses others. `BG3BOT_SPEED` sets the starting speed; the bot changes it through `configure`.

use std::sync::atomic::{AtomicU64, Ordering};

/// The clocks that may run fast (by id): `CLOCK_REALTIME`, `CLOCK_MONOTONIC`, `CLOCK_MONOTONIC_RAW`,
/// `CLOCK_REALTIME_COARSE`, `CLOCK_MONOTONIC_COARSE`, `CLOCK_BOOTTIME` (not the CPU-time clocks).
const CLOCKS: [libc::clockid_t; 6] = [0, 1, 4, 5, 6, 7];
/// The clocks that run fast by default (bit = clock id): all that may.
const ALL: u64 = 1 << 0 | 1 << 1 | 1 << 4 | 1 << 5 | 1 << 6 | 1 << 7;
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

/// The address of the C library's function `name`, cached in `cache` (None while not found).
fn next(name: &std::ffi::CStr, cache: &AtomicU64) -> Option<usize> {
    let mut p = cache.load(Ordering::Relaxed);
    if p == 0 {
        // SAFETY: dlsym only looks the name up.
        p = unsafe { libc::dlsym(libc::RTLD_NEXT, name.as_ptr()) } as u64;
        cache.store(p, Ordering::Relaxed);
    }
    (p != 0).then_some(p as usize)
}

/// The C library's `clock_gettime`.
fn real() -> Option<ClockFn> {
    /// The function, once found.
    static REAL: AtomicU64 = AtomicU64::new(0);
    // SAFETY: a non-null result is the C library's clock_gettime.
    next(c"clock_gettime", &REAL).map(|p| unsafe { std::mem::transmute::<usize, ClockFn>(p) })
}

/// The C library's `gettimeofday`.
fn real_time_of_day() -> Option<TimeOfDayFn> {
    /// The function, once found.
    static REAL: AtomicU64 = AtomicU64::new(0);
    // SAFETY: a non-null result is the C library's gettimeofday.
    next(c"gettimeofday", &REAL).map(|p| unsafe { std::mem::transmute::<usize, TimeOfDayFn>(p) })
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

/// Sets the speed (1.0 is real time; clamped to 0.25 to 8).
pub fn set(speed: f64) {
    let milli = (speed.clamp(0.25, 8.0) * 1000.0).round() as u64;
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
#[no_mangle]
pub unsafe extern "C" fn clock_gettime(clock: libc::clockid_t, tp: *mut libc::timespec) -> libc::c_int {
    let bit = 1u64 << (clock as u32 & 63);
    if USED.load(Ordering::Relaxed) & bit == 0 {
        USED.fetch_or(bit, Ordering::Relaxed);
    }
    let Some(f) = real() else { return -1 };
    let r = f(clock, tp);
    let Some(i) = index(clock) else { return r };
    if r == 0 && REAL_BASE[i].load(Ordering::Relaxed) != 0 {
        if let Some(ts) = tp.as_mut() {
            let g = game_ns(i, ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64);
            ts.tv_sec = (g / 1_000_000_000) as libc::time_t;
            ts.tv_nsec = (g % 1_000_000_000) as libc::c_long;
        }
    }
    r
}

/// Hook: `gettimeofday`, the wall clock's time as [`clock_gettime`] gives it (faster when the wall clock is chosen).
///
/// # Safety
/// Called with out-pointers that are valid or null, like the C library's.
#[no_mangle]
pub unsafe extern "C" fn gettimeofday(tv: *mut libc::timeval, tz: *mut libc::c_void) -> libc::c_int {
    if tv.is_null() || REAL_BASE[0].load(Ordering::Relaxed) == 0 {
        return match real_time_of_day() {
            Some(f) => f(tv, tz),
            None => -1,
        };
    }
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    let r = clock_gettime(0, &mut ts);
    if let Some(out) = tv.as_mut() {
        out.tv_sec = ts.tv_sec;
        out.tv_usec = (ts.tv_nsec / 1000) as libc::suseconds_t;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clocks_run_faster_without_jumping() {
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
        set_clocks(&[0, 1, 4, 5, 6, 7]);
        assert_eq!(get(), 1.0);
    }
}
