//! Waiting until a time, when the game's clocks run fast.
//!
//! The C library's waits with a deadline (`pthread_cond_timedwait`, `sem_timedwait`, their `clock` variants, the timed
//! locks, `clock_nanosleep` and `timerfd_settime` with an absolute time) take a time on a clock, and the kernel counts
//! it on the real clock. The game reads its deadlines off the bridge's fast clock ([`crate::speed`]), which runs ahead
//! of the real one, further every second: handed on as given, "wait 50 ms at most" would wait for as long as the game
//! has been running fast. The bridge defines these functions, hands each the real time at which the game's clock will
//! show the deadline ([`crate::speed::real_deadline`]), and calls the C library's.
//!
//! Waits *for* a span of time (`nanosleep`, `usleep`, a poll's timeout) are left alone: they take as long as they say.
//!
//! macOS has one such wait the game makes, `pthread_cond_timedwait` (on the wall clock), and the bridge stands in
//! front of the game's own import of it ([`crate::mac`]); the others are Linux's.

use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicUsize, Ordering};

use libc::{clockid_t, timespec};

use crate::speed::real_deadline;

/// The clocks a deadline may be counted on when its wait does not say (a condition variable's is the wall clock unless
/// it was made for the steady one).
#[cfg(target_os = "linux")]
const UNSAID: [clockid_t; 2] = [libc::CLOCK_REALTIME, libc::CLOCK_MONOTONIC];
/// The clock a condition variable's deadline is counted on: the wall clock (macOS has no other for one).
#[cfg(target_os = "macos")]
const UNSAID: [clockid_t; 1] = [libc::CLOCK_REALTIME];
/// The clocks a timer's deadline may be counted on.
#[cfg(target_os = "linux")]
const TIMERS: [clockid_t; 3] = [libc::CLOCK_REALTIME, libc::CLOCK_MONOTONIC, libc::CLOCK_BOOTTIME];
/// The wall clock, which waits without a clock of their own count on.
#[cfg(any(target_os = "linux", test))]
const WALL: [clockid_t; 1] = [libc::CLOCK_REALTIME];
/// `TFD_TIMER_ABSTIME`: the timer's first expiry is a time, not a span.
#[cfg(target_os = "linux")]
const TIMER_ABSOLUTE: c_int = 1;

/// The C library's function `name`, found once and kept in `cache` (0 when it has none).
fn next(name: &str, cache: &AtomicUsize) -> usize {
    let mut p = cache.load(Ordering::Relaxed);
    if p == 0 {
        p = crate::behind(name);
        cache.store(p, Ordering::Relaxed);
    }
    p
}

/// The real time to wait until instead of `deadline` (read off one of `clocks`); None to hand `deadline` on as given
/// (null, not a time, or not counted on a fast clock).
///
/// # Safety
/// `deadline` must be null or point at a `timespec`.
pub(crate) unsafe fn real_time(clocks: &[clockid_t], deadline: *const timespec) -> Option<timespec> {
    let ts = deadline.as_ref()?;
    if ts.tv_sec < 0 || !(0..1_000_000_000).contains(&ts.tv_nsec) {
        return None;
    }
    let ns = ts.tv_sec.checked_mul(1_000_000_000)?.checked_add(ts.tv_nsec)?;
    let real = real_deadline(clocks, ns)?;
    Some(timespec { tv_sec: real / 1_000_000_000, tv_nsec: real % 1_000_000_000 })
}

/// Defines the hook for a C library wait whose last argument is its deadline: the same wait, until the real time at
/// which the game's clock shows that deadline.
macro_rules! until {
    ($(#[$doc:meta])* $name:ident($($arg:ident: $ty:ty),*) on $clocks:expr) => {
        $(#[$doc])*
        ///
        /// # Safety
        /// Called by the game with the C library function's own arguments.
        #[cfg_attr(target_os = "linux", no_mangle)]
        pub unsafe extern "C" fn $name($($arg: $ty,)* deadline: *const timespec) -> c_int {
            /// The C library's function.
            static REAL: AtomicUsize = AtomicUsize::new(0);
            let real = next(stringify!($name), &REAL);
            if real == 0 {
                return libc::ENOSYS;
            }
            let f: unsafe extern "C" fn($($ty,)* *const timespec) -> c_int = std::mem::transmute(real);
            match real_time(&$clocks, deadline) {
                Some(ts) => f($($arg,)* &ts),
                None => f($($arg,)* deadline),
            }
        }
    };
}

until! {
    /// Hook: `pthread_cond_timedwait` (the condition variable's clock is the wall clock or the steady one).
    pthread_cond_timedwait(cond: *mut c_void, mutex: *mut c_void) on UNSAID
}
#[cfg(target_os = "linux")]
until! {
    /// Hook: `pthread_cond_clockwait`.
    pthread_cond_clockwait(cond: *mut c_void, mutex: *mut c_void, clock: clockid_t) on [clock]
}
#[cfg(target_os = "linux")]
until! {
    /// Hook: `sem_timedwait` (on the wall clock).
    sem_timedwait(sem: *mut c_void) on WALL
}
#[cfg(target_os = "linux")]
until! {
    /// Hook: `sem_clockwait`.
    sem_clockwait(sem: *mut c_void, clock: clockid_t) on [clock]
}
#[cfg(target_os = "linux")]
until! {
    /// Hook: `pthread_mutex_timedlock` (on the wall clock).
    pthread_mutex_timedlock(mutex: *mut c_void) on WALL
}
#[cfg(target_os = "linux")]
until! {
    /// Hook: `pthread_mutex_clocklock`.
    pthread_mutex_clocklock(mutex: *mut c_void, clock: clockid_t) on [clock]
}
#[cfg(target_os = "linux")]
until! {
    /// Hook: `pthread_rwlock_timedrdlock` (on the wall clock).
    pthread_rwlock_timedrdlock(lock: *mut c_void) on WALL
}
#[cfg(target_os = "linux")]
until! {
    /// Hook: `pthread_rwlock_timedwrlock` (on the wall clock).
    pthread_rwlock_timedwrlock(lock: *mut c_void) on WALL
}
#[cfg(target_os = "linux")]
until! {
    /// Hook: `pthread_rwlock_clockrdlock`.
    pthread_rwlock_clockrdlock(lock: *mut c_void, clock: clockid_t) on [clock]
}
#[cfg(target_os = "linux")]
until! {
    /// Hook: `pthread_rwlock_clockwrlock`.
    pthread_rwlock_clockwrlock(lock: *mut c_void, clock: clockid_t) on [clock]
}

/// Hook: `clock_nanosleep`: a sleep until a time (`TIMER_ABSTIME`) ends when the game's clock shows it.
///
/// # Safety
/// Called by the game with the C library function's own arguments.
#[cfg(target_os = "linux")]
#[no_mangle]
pub unsafe extern "C" fn clock_nanosleep(clock: clockid_t, flags: c_int, request: *const timespec, remain: *mut timespec) -> c_int {
    /// The C library's function.
    static REAL: AtomicUsize = AtomicUsize::new(0);
    let real = next("clock_nanosleep", &REAL);
    if real == 0 {
        return libc::ENOSYS;
    }
    let f: unsafe extern "C" fn(clockid_t, c_int, *const timespec, *mut timespec) -> c_int = std::mem::transmute(real);
    if flags & libc::TIMER_ABSTIME != 0 {
        if let Some(ts) = real_time(&[clock], request) {
            return f(clock, flags, &ts, remain);
        }
    }
    f(clock, flags, request, remain)
}

/// Hook: `timerfd_settime`: a timer set to a time (`TFD_TIMER_ABSTIME`) first expires when the game's clock shows it.
///
/// # Safety
/// Called by the game with the C library function's own arguments.
#[cfg(target_os = "linux")]
#[no_mangle]
pub unsafe extern "C" fn timerfd_settime(fd: c_int, flags: c_int, new: *const libc::itimerspec, old: *mut libc::itimerspec) -> c_int {
    /// The C library's function.
    static REAL: AtomicUsize = AtomicUsize::new(0);
    let real = next("timerfd_settime", &REAL);
    if real == 0 {
        *libc::__errno_location() = libc::ENOSYS;
        return -1;
    }
    let f: unsafe extern "C" fn(c_int, c_int, *const libc::itimerspec, *mut libc::itimerspec) -> c_int = std::mem::transmute(real);
    if let Some(spec) = new.as_ref().filter(|_| flags & TIMER_ABSOLUTE != 0) {
        // (A first expiry of zero disarms the timer: it stays zero.)
        let armed = spec.it_value.tv_sec != 0 || spec.it_value.tv_nsec != 0;
        if let Some(value) = real_time(&TIMERS, &spec.it_value).filter(|_| armed) {
            return f(fd, flags, &libc::itimerspec { it_interval: spec.it_interval, it_value: value }, old);
        }
    }
    f(fd, flags, new, old)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speed;

    /// The time `clock` shows the game, `ms` milliseconds on.
    fn game_time_in(clock: clockid_t, ms: i64) -> timespec {
        let mut ts = timespec { tv_sec: 0, tv_nsec: 0 };
        assert_eq!(unsafe { speed::clock_gettime(clock, &mut ts) }, 0);
        let ns = ts.tv_sec * 1_000_000_000 + ts.tv_nsec + ms * 1_000_000;
        timespec { tv_sec: ns / 1_000_000_000, tv_nsec: ns % 1_000_000_000 }
    }

    #[test]
    fn a_wait_on_a_condition_ends_when_the_game_s_clock_shows_its_time() {
        let _one_at_a_time = speed::TEST_SPEED.lock().unwrap_or_else(|e| e.into_inner());
        speed::set(4.0);
        // The game's clock gets a lead (three times a real 150 ms): handed on as given, the wait below would take that
        // lead longer.
        std::thread::sleep(std::time::Duration::from_millis(150));
        // SAFETY: the C library's own objects, initialised and used as it documents.
        unsafe {
            let mut mutex: libc::pthread_mutex_t = libc::PTHREAD_MUTEX_INITIALIZER;
            let mut cond: libc::pthread_cond_t = libc::PTHREAD_COND_INITIALIZER;
            let (mutex, cond) = (&mut mutex as *mut _ as *mut c_void, &mut cond as *mut _ as *mut c_void);
            assert_eq!(libc::pthread_mutex_lock(mutex as *mut libc::pthread_mutex_t), 0);
            let started = speed::real_ms();
            assert_eq!(pthread_cond_timedwait(cond, mutex, &game_time_in(libc::CLOCK_REALTIME, 400)), libc::ETIMEDOUT);
            let took = speed::real_ms() - started;
            assert!((80..300).contains(&took), "400 ms of game time at 4x took {took} ms");
            assert_eq!(libc::pthread_mutex_unlock(mutex as *mut libc::pthread_mutex_t), 0);
        }
        speed::set(1.0);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn waits_until_a_fast_clock_s_time_end_when_the_game_s_clock_shows_it() {
        let _one_at_a_time = speed::TEST_SPEED.lock().unwrap_or_else(|e| e.into_inner());
        speed::set(4.0);
        std::thread::sleep(std::time::Duration::from_millis(150));
        // SAFETY: the C library's own objects, initialised and used as it documents.
        unsafe {
            let mut mutex: libc::pthread_mutex_t = libc::PTHREAD_MUTEX_INITIALIZER;
            let mut cond: libc::pthread_cond_t = libc::PTHREAD_COND_INITIALIZER;
            let (mutex, cond) = (&mut mutex as *mut _ as *mut c_void, &mut cond as *mut _ as *mut c_void);
            assert_eq!(libc::pthread_mutex_lock(mutex as *mut libc::pthread_mutex_t), 0);
            let started = speed::real_ms();
            assert_eq!(pthread_cond_clockwait(cond, mutex, libc::CLOCK_MONOTONIC, &game_time_in(libc::CLOCK_MONOTONIC, 400)), libc::ETIMEDOUT);
            let took = speed::real_ms() - started;
            assert!((80..300).contains(&took), "on the steady clock: {took} ms");
            assert_eq!(libc::pthread_mutex_unlock(mutex as *mut libc::pthread_mutex_t), 0);

            let mut sem: libc::sem_t = std::mem::zeroed();
            assert_eq!(libc::sem_init(&mut sem, 0, 0), 0);
            let started = speed::real_ms();
            assert_eq!(sem_timedwait(&mut sem as *mut _ as *mut c_void, &game_time_in(libc::CLOCK_REALTIME, 400)), -1);
            let took = speed::real_ms() - started;
            assert!((80..300).contains(&took), "a semaphore: {took} ms");
            // One that is posted is taken at once, deadline or not.
            assert_eq!(libc::sem_post(&mut sem), 0);
            assert_eq!(sem_timedwait(&mut sem as *mut _ as *mut c_void, &game_time_in(libc::CLOCK_REALTIME, 400)), 0);
            libc::sem_destroy(&mut sem);

            let started = speed::real_ms();
            assert_eq!(clock_nanosleep(libc::CLOCK_MONOTONIC, libc::TIMER_ABSTIME, &game_time_in(libc::CLOCK_MONOTONIC, 400), std::ptr::null_mut()), 0);
            let took = speed::real_ms() - started;
            assert!((80..300).contains(&took), "a sleep until a time: {took} ms");
            // A sleep for a span takes the span.
            let started = speed::real_ms();
            assert_eq!(clock_nanosleep(libc::CLOCK_MONOTONIC, 0, &timespec { tv_sec: 0, tv_nsec: 60_000_000 }, std::ptr::null_mut()), 0);
            assert!(speed::real_ms() - started >= 55);
        }
        speed::set(1.0);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_timer_set_to_a_fast_clock_s_time_expires_when_the_game_s_clock_shows_it() {
        let _one_at_a_time = speed::TEST_SPEED.lock().unwrap_or_else(|e| e.into_inner());
        speed::set(4.0);
        std::thread::sleep(std::time::Duration::from_millis(150));
        // SAFETY: a timer of this test's own, read with a buffer of the size the kernel writes.
        unsafe {
            let fd = libc::timerfd_create(libc::CLOCK_MONOTONIC, 0);
            assert!(fd >= 0);
            let spec = libc::itimerspec { it_interval: timespec { tv_sec: 0, tv_nsec: 0 }, it_value: game_time_in(libc::CLOCK_MONOTONIC, 400) };
            let started = speed::real_ms();
            assert_eq!(timerfd_settime(fd, TIMER_ABSOLUTE, &spec, std::ptr::null_mut()), 0);
            let mut expiries = 0u64;
            assert_eq!(libc::read(fd, &mut expiries as *mut u64 as *mut c_void, 8), 8);
            let took = speed::real_ms() - started;
            assert!((80..300).contains(&took), "a timer 400 ms of game time on at 4x expired after {took} ms");
            libc::close(fd);
        }
        speed::set(1.0);
    }

    #[test]
    fn what_is_no_time_is_handed_on_as_given() {
        // SAFETY: null and a valid timespec.
        unsafe {
            assert!(real_time(&WALL, std::ptr::null()).is_none());
            assert!(real_time(&WALL, &timespec { tv_sec: 5, tv_nsec: 2_000_000_000 }).is_none(), "the C library answers EINVAL itself");
        }
    }
}
