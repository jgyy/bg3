//! Stopping cleanly: Ctrl+C, systemd's SIGTERM and a closed terminal's SIGHUP set a flag that every wait checks, so the
//! bot finishes the request it is in and returns instead of dying mid-write.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Instant;

/// Set once the process has been told to stop.
static STOPPED: AtomicBool = AtomicBool::new(false);
/// When the monotonic clock started (the first time it was read).
static START: OnceLock<Instant> = OnceLock::new();

/// We were told to stop (Ctrl+C, SIGTERM or SIGHUP).
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("interrupted")]
pub struct Interrupted;

/// The signal handler: sets the stop flag and nothing else (all a handler may safely do).
extern "C" fn on_signal(_: libc::c_int) {
    STOPPED.store(true, Ordering::SeqCst);
}

/// Route SIGINT, SIGTERM and SIGHUP (the terminal the bot ran in was closed) to the stop flag (once per process).
pub fn install_handlers() {
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        // SAFETY: the handler only stores to an atomic, which a signal handler may do.
        unsafe { libc::signal(signal, on_signal as *const () as libc::sighandler_t) };
    }
}

/// Has the process been told to stop?
pub fn stopped() -> bool {
    STOPPED.load(Ordering::SeqCst)
}

/// Ask everything to stop (tests, and the supervisor when it gives up).
pub fn request_stop() {
    STOPPED.store(true, Ordering::SeqCst);
}

/// Clear the stop flag (tests only).
pub fn reset_stop() {
    STOPPED.store(false, Ordering::SeqCst);
}

/// Seconds on a clock that never goes backwards.
pub fn monotonic() -> f64 {
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// Sleep, waking early (with `Err`) when the process is told to stop.
pub fn sleep(d: std::time::Duration) -> Result<(), Interrupted> {
    let end = monotonic() + d.as_secs_f64();
    loop {
        if stopped() {
            return Err(Interrupted);
        }
        let left = end - monotonic();
        if left <= 0.0 {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_secs_f64(left.min(0.25)));
    }
}
