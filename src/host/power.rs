//! The laptop's battery: the bot stops the game when the battery falls below 40% and plays again once it has charged
//! back to 90% (the charger is slower than the game drains it).

use std::path::Path;

/// Below this charge (percent) the game is stopped.
pub const LOW: u8 = 40;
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
pub fn read(root: &Path) -> Option<Battery> {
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
pub fn battery() -> Option<Battery> {
    read(Path::new("/sys/class/power_supply"))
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
    fn pauses_below_40_and_resumes_at_90() {
        let mut g = Gate::default();
        assert!(g.may_play(at(41)));
        assert!(!g.may_play(at(39)));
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
}
