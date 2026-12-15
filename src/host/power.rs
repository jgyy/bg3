//! The laptop's battery: the bot stops the game when the battery falls below 30% and plays again once it has charged
//! back to 90% (the charger is slower than the game drains it). Linux tells of the battery in `/sys`, macOS through
//! `pmset -g batt`.

/// Below this charge (percent) the game is stopped.
pub const LOW: u8 = 30;
/// At this charge (percent) and above, playing resumes.
pub const HIGH: u8 = 90;

/// The battery's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    /// the charge, in percent
    pub percent: u8,
    /// whether it is charging (or full on mains)
    pub charging: bool,
}

/// The first battery under `root` (normally `/sys/class/power_supply`), if the machine has one.
#[cfg(any(target_os = "linux", test))]
pub fn read(root: &std::path::Path) -> Option<Battery> {
    let mut dirs: Vec<_> = std::fs::read_dir(root).ok()?.flatten().map(|e| e.path()).collect();
    dirs.sort();
    for dir in dirs {
        let kind = std::fs::read_to_string(dir.join("type")).unwrap_or_default();
        if kind.trim() != "Battery" {
            continue;
        }
        let percent = std::fs::read_to_string(dir.join("capacity")).ok()?.trim().parse::<u8>().ok()?;
        let status = std::fs::read_to_string(dir.join("status")).unwrap_or_default();
        let charging = matches!(status.trim(), "Charging" | "Full" | "Not charging");
        return Some(Battery { percent, charging });
    }
    None
}

/// The machine's battery.
#[cfg(target_os = "linux")]
pub fn battery() -> Option<Battery> {
    read(std::path::Path::new("/sys/class/power_supply"))
}

/// The battery in what `pmset -g batt` writes, if the machine has one: a line such as
/// ` -InternalBattery-0 (id=1234)    57%; discharging; 3:10 remaining present: true`.
#[cfg(any(target_os = "macos", test))]
pub fn read_pmset(listing: &str) -> Option<Battery> {
    let line = listing.lines().find(|l| l.contains("InternalBattery"))?;
    let mut fields = line.split('\t').nth(1)?.split(';').map(str::trim);
    let percent = fields.next()?.strip_suffix('%')?.parse::<u8>().ok()?;
    // ("charging", "charged", "finishing charge" and "AC attached; not charging" are on mains; "discharging" is not.)
    let charging = fields.next().is_some_and(|state| state != "discharging");
    Some(Battery { percent, charging })
}

/// The machine's battery, asked of `pmset` at most every half minute (a program is started for it, and the bot asks
/// at every step).
#[cfg(target_os = "macos")]
pub fn battery() -> Option<Battery> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    /// How long an answer is kept.
    const KEPT: Duration = Duration::from_secs(30);
    /// The last answer and when it was given.
    static LAST: Mutex<Option<(Instant, Option<Battery>)>> = Mutex::new(None);
    let mut last = LAST.lock().ok()?;
    if let Some((_, battery)) = last.filter(|(at, _)| at.elapsed() < KEPT) {
        return battery;
    }
    let listing = std::process::Command::new("/usr/bin/pmset").args(["-g", "batt"]).output().ok().filter(|o| o.status.success());
    let battery = listing.and_then(|o| read_pmset(&String::from_utf8_lossy(&o.stdout)));
    *last = Some((Instant::now(), battery));
    battery
}

/// Whether to play, with a gap between stopping and starting again so the game is not toggled at the threshold.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Gate {
    /// stopped to charge
    pub charging_pause: bool,
}

impl Gate {
    /// Updates the gate with the battery's state; answers whether the bot may play. Without a battery it always may.
    pub fn may_play(&mut self, battery: Option<Battery>) -> bool {
        let Some(b) = battery else {
            self.charging_pause = false;
            return true;
        };
        if self.charging_pause {
            if b.percent >= HIGH {
                self.charging_pause = false;
            }
        } else if b.percent < LOW {
            self.charging_pause = true;
        }
        !self.charging_pause
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A battery at `percent`.
    fn at(percent: u8) -> Option<Battery> {
        Some(Battery { percent, charging: true })
    }

    #[test]
    fn pauses_below_30_and_resumes_at_90() {
        let mut g = Gate::default();
        assert!(g.may_play(at(31)));
        assert!(g.may_play(at(30)));
        assert!(!g.may_play(at(29)));
        assert!(!g.may_play(at(60)), "still charging");
        assert!(!g.may_play(at(89)));
        assert!(g.may_play(at(90)));
        assert!(g.may_play(at(50)));
        assert!(g.may_play(None), "no battery: always");
    }

    #[test]
    fn reads_a_battery_from_sysfs() {
        let dir = tempfile::tempdir().unwrap();
        let ac = dir.path().join("ACAD");
        let bat = dir.path().join("BAT1");
        std::fs::create_dir_all(&ac).unwrap();
        std::fs::create_dir_all(&bat).unwrap();
        std::fs::write(ac.join("type"), "Mains\n").unwrap();
        std::fs::write(bat.join("type"), "Battery\n").unwrap();
        std::fs::write(bat.join("capacity"), "57\n").unwrap();
        std::fs::write(bat.join("status"), "Discharging\n").unwrap();
        assert_eq!(read(dir.path()), Some(Battery { percent: 57, charging: false }));
        assert_eq!(read(&dir.path().join("none")), None);
    }

    #[test]
    fn reads_a_battery_from_pmset() {
        let on_battery = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=23855203)\t57%; discharging; 3:10 remaining present: true\n";
        assert_eq!(read_pmset(on_battery), Some(Battery { percent: 57, charging: false }));
        let on_mains = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=23855203)\t100%; charged; 0:00 remaining present: true\n";
        assert_eq!(read_pmset(on_mains), Some(Battery { percent: 100, charging: true }));
        let held = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=23855203)\t80%; AC attached; not charging present: true\n";
        assert_eq!(read_pmset(held), Some(Battery { percent: 80, charging: true }));
        assert_eq!(read_pmset("Now drawing from 'AC Power'\n"), None, "a desktop Mac has none");
    }
}
