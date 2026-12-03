//! Game speed: the bridge defines `clock_gettime`, so the game's monotonic clock can run faster than real time.
//!
//! At speed 1 (the default) every call goes straight to the C library. At speed `s`, `CLOCK_MONOTONIC` reads
//! `v0 + (r - r0) * s`, where `(r0, v0)` is the real and the game's time when the speed last changed: the game's
//! clock never jumps or runs backwards, it only runs faster. Other clocks (the wall clock above all) are left alone.
//! `BG3BOT_SPEED` sets the starting speed; the bot changes it through `configure`.

use std::sync::atomic::{AtomicU64, Ordering};

/// `CLOCK_MONOTONIC`.
const MONOTONIC: libc::clockid_t = 1;
/// The speed in thousandths (1000: real time).
static SPEED_MILLI: AtomicU64 = AtomicU64::new(1000);
/// Real monotonic time, in nanoseconds, when the speed last changed.
static REAL_BASE: AtomicU64 = AtomicU64::new(0);
/// The game's monotonic time, in nanoseconds, when the speed last changed.
static GAME_BASE: AtomicU64 = AtomicU64::new(0);
/// A seqlock's generation: odd while the speed and bases change.
static GEN: AtomicU64 = AtomicU64::new(0);
/// Which clock ids (bit = id) the game has read, to see which clocks matter (set once per id: no contention).
static USED: AtomicU64 = AtomicU64::new(0);

/// The type of `clock_gettime`.
type ClockFn = unsafe extern "C" fn(libc::clockid_t, *mut libc::timespec) -> libc::c_int;

/// The C library's `clock_gettime` (0 until found).
fn real() -> Option<ClockFn> {
    /// The function, once found.
    static REAL: AtomicU64 = AtomicU64::new(0);
    let mut p = REAL.load(Ordering::Relaxed);
    if p == 0 {
        // SAFETY: dlsym only looks the name up.
        p = unsafe { libc::dlsym(libc::RTLD_NEXT, c"clock_gettime".as_ptr()) } as u64;
        REAL.store(p, Ordering::Relaxed);
    }
    // SAFETY: a non-null result is the C library's clock_gettime.
    (p != 0).then(|| unsafe { std::mem::transmute::<usize, ClockFn>(p as usize) })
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

/// The game's monotonic time for real time `r` (reads the speed and bases consistently).
fn game_ns(r: u64) -> u64 {
    loop {
        let g1 = GEN.load(Ordering::Acquire);
        if g1 % 2 == 1 {
            std::hint::spin_loop();
            continue;
        }
        let (speed, rb, gb) = (SPEED_MILLI.load(Ordering::Acquire), REAL_BASE.load(Ordering::Acquire), GAME_BASE.load(Ordering::Acquire));
        if GEN.load(Ordering::Acquire) == g1 {
            if rb == 0 {
                return r;
            }
            return gb + ((r.saturating_sub(rb) as u128 * speed as u128) / 1000) as u64;
        }
    }
}

/// Sets the speed (1.0 is real time; clamped to 0.25 to 8).
pub fn set(speed: f64) {
    let milli = (speed.clamp(0.25, 8.0) * 1000.0).round() as u64;
    let r = real_ns(MONOTONIC);
    let g = game_ns(r);
    GEN.fetch_add(1, Ordering::AcqRel);
    REAL_BASE.store(r, Ordering::Release);
    GAME_BASE.store(g, Ordering::Release);
    SPEED_MILLI.store(milli, Ordering::Release);
    GEN.fetch_add(1, Ordering::AcqRel);
    crate::log!("speed: {:.2}x", milli as f64 / 1000.0);
}

/// The speed now.
pub fn get() -> f64 {
    SPEED_MILLI.load(Ordering::Relaxed) as f64 / 1000.0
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

/// Hook: `clock_gettime`, faster on `CLOCK_MONOTONIC` when the speed is above 1.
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
    if r == 0 && clock == MONOTONIC && REAL_BASE.load(Ordering::Relaxed) != 0 {
        if let Some(ts) = tp.as_mut() {
            let g = game_ns(ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64);
            ts.tv_sec = (g / 1_000_000_000) as libc::time_t;
            ts.tv_nsec = (g % 1_000_000_000) as libc::c_long;
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_runs_faster_without_jumping() {
        let before = game_ns(real_ns(MONOTONIC));
        set(4.0);
        let r0 = real_ns(MONOTONIC);
        let g0 = game_ns(r0);
        assert!(g0 >= before, "never backwards");
        let g1 = game_ns(r0 + 1_000_000);
        assert_eq!(g1 - g0, 4_000_000);
        set(1.0);
        let r2 = real_ns(MONOTONIC);
        let g2 = game_ns(r2);
        assert!(g2 >= g0, "slowing down keeps the time gained");
        assert_eq!(game_ns(r2 + 1_000_000) - g2, 1_000_000);
        assert_eq!(get(), 1.0);
    }
}
