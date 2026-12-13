//! The clocks a Mac has beyond `clock_gettime` and `gettimeofday` ([`crate::speed`]), which the game reads too and
//! which must run as fast as those: Mach's (`mach_absolute_time`), the C++ library's (`steady_clock::now`,
//! `system_clock::now`), and the one wait until a time the game makes through libdispatch (`dispatch_walltime`
//! counted from a time of the game's own). These stand in front of the game's own imports
//! ([`super::macho::rebind`]): the system's libraries go on reading real time.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

/// `steady_clock::now()` as the C++ library exports it.
pub const STEADY_NOW: &str = "_ZNSt3__16chrono12steady_clock3nowEv";
/// `system_clock::now()` as the C++ library exports it.
pub const SYSTEM_NOW: &str = "_ZNSt3__16chrono12system_clock3nowEv";

extern "C" {
    /// Mach's clock: ticks since the machine started, asleep not counted.
    fn mach_absolute_time() -> u64;
    /// How many nanoseconds a tick is, as a fraction.
    fn mach_timebase_info(info: *mut [u32; 2]) -> i32;
    /// A time for libdispatch: `delta` nanoseconds after `when` on the wall clock (now, when null).
    fn dispatch_walltime(when: *const libc::timespec, delta: i64) -> u64;
}

/// A tick of Mach's clock in nanoseconds, as numerator and denominator.
fn timebase() -> (u128, u128) {
    /// The fraction, once asked for.
    static BASE: OnceLock<(u128, u128)> = OnceLock::new();
    *BASE.get_or_init(|| {
        let mut info = [0u32; 2];
        // SAFETY: a valid out-pointer for the two numbers.
        unsafe { mach_timebase_info(&mut info) };
        (u128::from(info[0].max(1)), u128::from(info[1].max(1)))
    })
}

/// Hook: `mach_absolute_time`: the ticks the game's clock shows (Mach's clock is `CLOCK_UPTIME_RAW` in ticks).
///
/// # Safety
/// Takes nothing; called by the game.
pub unsafe extern "C" fn hook_mach_absolute_time() -> u64 {
    let (numer, denom) = timebase();
    let real = (u128::from(mach_absolute_time()) * numer / denom) as u64;
    (u128::from(crate::speed::shown(libc::CLOCK_UPTIME_RAW, real)) * denom / numer) as u64
}

/// The C++ library's function `name`, found once and kept in `cache` (None when it has none).
fn library(name: &str, cache: &AtomicUsize) -> Option<unsafe extern "C" fn() -> i64> {
    let mut p = cache.load(Ordering::Relaxed);
    if p == 0 {
        p = crate::behind(name);
        cache.store(p, Ordering::Relaxed);
    }
    // SAFETY: a non-null result is the named function, which takes nothing and answers a count.
    (p != 0).then(|| unsafe { std::mem::transmute::<usize, unsafe extern "C" fn() -> i64>(p) })
}

/// Hook: `std::chrono::steady_clock::now()`: nanoseconds on the steady clock (`CLOCK_MONOTONIC_RAW` there).
///
/// # Safety
/// Takes nothing; called by the game.
pub unsafe extern "C" fn hook_steady_now() -> i64 {
    /// The library's function.
    static REAL: AtomicUsize = AtomicUsize::new(0);
    let Some(now) = library(STEADY_NOW, &REAL) else { return 0 };
    crate::speed::shown(libc::CLOCK_MONOTONIC_RAW, now().max(0) as u64) as i64
}

/// Hook: `std::chrono::system_clock::now()`: microseconds on the wall clock.
///
/// # Safety
/// Takes nothing; called by the game.
pub unsafe extern "C" fn hook_system_now() -> i64 {
    /// The library's function.
    static REAL: AtomicUsize = AtomicUsize::new(0);
    let Some(now) = library(SYSTEM_NOW, &REAL) else { return 0 };
    (crate::speed::shown(libc::CLOCK_REALTIME, now().max(0) as u64 * 1000) / 1000) as i64
}

/// Hook: `dispatch_walltime`: counted from a time the game read off its fast wall clock, the wait is counted from
/// the real time at which the game's clock shows it.
///
/// # Safety
/// Called by the game with the function's own arguments.
pub unsafe extern "C" fn hook_dispatch_walltime(when: *const libc::timespec, delta: i64) -> u64 {
    match crate::waits::real_time(&[libc::CLOCK_REALTIME], when) {
        Some(real) => dispatch_walltime(&real, delta),
        None => dispatch_walltime(when, delta),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mach_s_clock_runs_with_the_game_s() {
        let _one_at_a_time = crate::speed::TEST_SPEED.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: the hooks take nothing.
        unsafe {
            let (numer, denom) = timebase();
            let ns = |ticks: u64| (u128::from(ticks) * numer / denom) as i64;
            crate::speed::set(4.0);
            let (real, game, steady) = (mach_absolute_time(), hook_mach_absolute_time(), hook_steady_now());
            std::thread::sleep(std::time::Duration::from_millis(100));
            let passed = ns(mach_absolute_time()) - ns(real);
            let shown = ns(hook_mach_absolute_time()) - ns(game);
            assert!((shown - 4 * passed).abs() < 40_000_000, "{shown} ns shown for {passed} ns");
            let shown = hook_steady_now() - steady;
            assert!((shown - 4 * passed).abs() < 40_000_000, "the C++ library's steady clock: {shown} ns for {passed} ns");
            crate::speed::set(1.0);
            // The wall clock's count is a time of day still, in microseconds.
            let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_micros() as i64;
            assert!(hook_system_now() >= wall, "never behind the real clock");
            assert!(hook_dispatch_walltime(std::ptr::null(), 0) != 0);
        }
    }
}
