//! Keeps the machine awake and its screen unlocked while the bot plays, however it was started (the service or a
//! terminal).
//!
//! Each lock is a small helper process that holds an inhibition for as long as it runs:
//!
//! - `systemd-inhibit` (logind), one helper a lock, so that a lock the desktop refuses does not cost the others:
//!   `sleep` (no suspend, not even an asked-for one: the Sleep button, a closed lid), `idle` (the session never counts
//!   as idle) and `handle-lid-switch` (where logind itself handles the lid, a closed lid is left alone);
//! - the desktop's own, where it has one: `kde-inhibit` (KDE's power management, which would suspend an idle laptop,
//!   and its screen saver, which would dim the screen, turn it off and lock it), `gnome-session-inhibit`.
//!
//! No lock outlives the bot, whichever way the bot ends. The helper runs `cat` on a pipe from the bot, which ends when
//! the pipe closes; and since not every helper hands its input on (`kde-inhibit` gives `cat` a pipe of its own), the
//! kernel also sends each helper SIGTERM when the bot dies (`PR_SET_PDEATHSIG`).

use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::logging::Logger;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.awake");

/// The reason given for holding the lock.
const WHY: &str = "Playing Baldur's Gate 3";

/// How long a helper is given to be refused its lock (it exits at once then) before the locks held are counted.
const SETTLE: Duration = Duration::from_millis(400);

/// A helper that can hold a lock.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Helper {
    /// what it keeps from happening, for the log
    what: &'static str,
    /// the program
    program: &'static str,
    /// its arguments before the command it runs
    args: Vec<String>,
}

/// A logind lock on `what`, named `label` in the log.
fn logind(label: &'static str, what: &str) -> Helper {
    Helper { what: label, program: "systemd-inhibit", args: vec![format!("--what={what}"), "--who=bg3bot".into(), format!("--why={WHY}"), "--mode=block".into()] }
}

/// The helpers that can hold a lock.
fn helpers() -> Vec<Helper> {
    vec![
        logind("sleep", "sleep"),
        logind("idling", "idle"),
        logind("the lid", "handle-lid-switch"),
        Helper { what: "KDE's sleep and screen lock", program: "kde-inhibit", args: vec!["--power".into(), "--screenSaver".into()] },
        Helper { what: "GNOME's sleep and screen lock", program: "gnome-session-inhibit", args: vec!["--inhibit".into(), "idle:suspend".into(), "--reason".into(), WHY.into()] },
    ]
}

/// Whether a program is found on the `PATH`.
pub(crate) fn on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
}

/// Starts a helper holding its lock while this process lives.
fn spawn(helper: &Helper) -> std::io::Result<Child> {
    let bot = std::process::id() as libc::pid_t;
    let mut cmd = Command::new(helper.program);
    cmd.args(&helper.args).arg("cat").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
    // SAFETY: prctl and getppid are async-signal-safe, and the closure allocates nothing.
    unsafe {
        cmd.pre_exec(move || {
            // The kernel ends the helper when the thread that started it (the bot's main thread) is gone.
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            // The bot may have died before the line above: nothing would end the helper then.
            if libc::getppid() != bot {
                return Err(std::io::Error::from_raw_os_error(libc::ESRCH));
            }
            Ok(())
        });
    }
    cmd.spawn()
}

/// The locks held; dropped (or the bot gone), they are released.
pub struct KeepAwake {
    /// the helper processes holding the locks, each with what it keeps from happening
    children: Vec<(&'static str, Child)>,
}

impl KeepAwake {
    /// Take every lock this machine offers, from the thread that lives as long as the bot (the main thread: the
    /// kernel ends the helpers when it is gone). None at all is only a warning: the bot plays anyway.
    pub fn start() -> KeepAwake {
        let mut awake = KeepAwake { children: Vec::new() };
        for helper in helpers() {
            if !on_path(helper.program) {
                continue;
            }
            match spawn(&helper) {
                Ok(child) => awake.children.push((helper.what, child)),
                Err(e) => log_warning!(LOG, "could not start {}: {e}", helper.program),
            }
        }
        // A helper that is refused its lock exits at once.
        std::thread::sleep(SETTLE);
        if crate::base::stopped() {
            // Told to stop already (a service stopped as it started ends the helpers too): nothing to report.
            return awake;
        }
        let (held, refused): (Vec<_>, Vec<_>) = awake.children.iter_mut().map(|(what, child)| (*what, matches!(child.try_wait(), Ok(None)))).partition(|(_, alive)| *alive);
        let names = |list: &[(&'static str, bool)]| list.iter().map(|(what, _)| *what).collect::<Vec<_>>().join(", ");
        if !refused.is_empty() {
            log_warning!(LOG, "no lock against {}: the desktop refused it", names(&refused));
        }
        if held.is_empty() {
            log_warning!(LOG, "nothing here can keep the machine awake (no systemd-inhibit): it may sleep or lock its screen while the bot plays");
        } else {
            log_info!(LOG, "keeping the machine awake and its screen unlocked while the bot plays (locks against {})", names(&held));
        }
        awake
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        for (_, child) in &mut self.children {
            // closing its stdin ends `cat`; kill in case it is stuck
            drop(child.stdin.take());
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
impl KeepAwake {
    /// How many locks are held now (a helper that exited, say the desktop's after a logout, holds none).
    fn held(&mut self) -> usize {
        self.children.iter_mut().map(|(_, c)| matches!(c.try_wait(), Ok(None))).filter(|alive| *alive).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A helper that needs nothing from the desktop: `env` runs the `cat` it is given.
    fn stand_in() -> Helper {
        Helper { what: "a test", program: "env", args: Vec::new() }
    }

    /// Whether process `pid` still runs (a zombie has ended).
    fn runs(pid: u32) -> bool {
        std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| s.rsplit_once(')').is_some_and(|(_, rest)| !rest.trim_start().starts_with('Z')))
    }

    #[test]
    fn each_logind_lock_has_its_own_helper() {
        let all = helpers();
        let whats: Vec<&String> = all.iter().filter(|h| h.program == "systemd-inhibit").map(|h| &h.args[0]).collect();
        assert_eq!(whats, ["--what=sleep", "--what=idle", "--what=handle-lid-switch"]);
        assert!(all.iter().filter(|h| h.program == "systemd-inhibit").all(|h| h.args.contains(&"--mode=block".to_string())));
    }

    #[test]
    fn dropping_the_locks_ends_their_helpers() {
        let child = spawn(&stand_in()).unwrap();
        let pid = child.id();
        let mut awake = KeepAwake { children: vec![("a test", child)] };
        assert_eq!(awake.held(), 1);
        drop(awake);
        assert!(!runs(pid));
    }

    #[test]
    fn a_helper_ends_when_the_thread_that_started_it_is_gone() {
        // The helper's input stays open (in `child`), as `kde-inhibit` keeps its own: only the kernel's signal ends it.
        let mut child = std::thread::spawn(|| spawn(&stand_in())).join().unwrap().unwrap();
        let ended = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            matches!(child.try_wait(), Ok(Some(_)))
        });
        let _ = child.kill();
        let _ = child.wait();
        assert!(ended, "the helper outlived the thread that started it");
    }
}
