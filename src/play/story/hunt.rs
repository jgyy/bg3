//! Hunting for experience: the party seeks out the enemies it can beat, nearest first, until it reaches a level.
//!
//! Act 2 is meant for a party of level 5; the walkthrough's main line alone leaves it far below. So, before leaving a
//! region, the party hunts: the characters around the host (`IterateCharactersAround`, a wide circle) that the host
//! sees as enemies, alive, at most one level above the host, and in a group (those within a few metres of each other)
//! whose levels add up to no more than three quarters of the party's. Enemies in the Underdark are left alone (no walk
//! leads there from the surface). The party walks to the nearest and attacks it; the fight is the combat's. A group the
//! party fell to is remembered as too strong (across loads) and not sought again, and so is prey the party cannot get
//! nearer to for a few minutes (down a well, behind a locked door). With no such prey left, the hunt is over.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use super::travel;
use crate::bridge::osi::{flat_distance, guid, Pos, Sighting};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.hunt");

/// How far around the host enemies are looked for (a region of Act 1 is about this wide).
const SURVEY_RADIUS: f64 = 1500.0;
/// How long the party may fail to get nearer its prey before the prey is taken as out of reach.
const NO_NEARER: Duration = Duration::from_secs(180);
/// How often the enemies around are looked at again.
const SURVEY_EVERY: Duration = Duration::from_secs(120);
/// How close enemies are to count as one group.
const GROUP: f64 = 12.0;
/// How near the prey the host attacks it (from farther, it walks on).
const STRIKE: f64 = 14.0;
/// The share of the party's levels a group's levels may add up to.
const ODDS: f64 = 0.75;
/// Names of enemies out of reach of a walk (the Underdark).
const OUT_OF_REACH: [&str; 1] = ["S_UND_"];

/// The hunt's knowledge.
#[derive(Debug, Clone, Default)]
pub struct Hunt {
    /// the enemies around, as last looked at
    sightings: Vec<Sighting>,
    /// when they were looked at
    surveyed: Option<Instant>,
    /// enemies the party fell to, and those with them (kept across loads)
    pub too_strong: BTreeSet<String>,
    /// the enemy hunted now
    prey: Option<String>,
    /// the nearest the party got to its prey, and when
    nearest: Option<(f64, Instant)>,
}

impl Hunt {
    /// Notes that the party fell: the prey hunted, and those with it, are too strong.
    pub fn fell(&mut self) {
        let Some(prey) = self.prey.take() else { return };
        let at = self.sightings.iter().find(|s| s.name == prey).and_then(|s| s.at);
        for s in &self.sightings {
            if s.name == prey || at.zip(s.at).is_some_and(|(a, b)| flat_distance(a, b) < GROUP) {
                log_info!(LOG, "{} is too strong for the party", s.name);
                self.too_strong.insert(s.name.clone());
            }
        }
        self.surveyed = None;
    }

    /// The prey to hunt: the nearest enemy the party can take on, with its group.
    fn choose(&self, from: Pos, host_level: i64, party_levels: i64, dead: &BTreeSet<String>) -> Option<Sighting> {
        let alive: Vec<&Sighting> =
            self.sightings.iter().filter(|s| s.enemy && !s.dead && s.at.is_some() && !dead.contains(guid(&s.name)) && !OUT_OF_REACH.iter().any(|p| s.name.starts_with(p))).collect();
        let mut best: Option<(f64, &Sighting)> = None;
        for s in &alive {
            let Some(at) = s.at else { continue };
            if self.too_strong.contains(&s.name) || s.level > host_level + 1 {
                continue;
            }
            let group: i64 = alive.iter().filter(|o| o.at.is_some_and(|p| flat_distance(p, at) < GROUP)).map(|o| o.level.max(1)).sum();
            if group as f64 > party_levels as f64 * ODDS {
                continue;
            }
            let d = flat_distance(from, at);
            if best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, s));
            }
        }
        best.map(|(_, s)| s.clone())
    }
}

/// Hunts: walks to the prey and attacks it; None when there is no prey the party can take on.
pub fn order(player: &mut Player, who: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    let Some(from) = player.bridge.position(who)? else { return Ok(Some(Step::Waited("the host is nowhere".into()))) };
    if player.story.hunt.surveyed.is_none_or(|t| t.elapsed() > SURVEY_EVERY) {
        let around = player.bridge.characters_around(who, SURVEY_RADIUS)?;
        player.story.hunt.sightings = player.bridge.survey(who, &around)?;
        player.story.hunt.surveyed = Some(Instant::now());
    }
    let host_level = player.bridge.level(who)?.unwrap_or(1);
    let mut party_levels = 0;
    for m in super::party(player)? {
        party_levels += player.bridge.level(&m)?.unwrap_or(1);
    }
    let Some(prey) = player.story.hunt.choose(from, host_level, party_levels, &player.state.dead) else {
        player.story.hunt.prey = None;
        return Ok(None);
    };
    if player.story.hunt.prey.as_deref() != Some(prey.name.as_str()) {
        log_info!(LOG, "{name}: hunting {} (level {})", prey.name, prey.level);
        player.story.hunt.prey = Some(prey.name.clone());
        player.story.hunt.nearest = None;
    }
    let d = player.bridge.distance(who, &prey.name)?.unwrap_or(f64::MAX);
    match player.story.hunt.nearest {
        Some((best, since)) if d > best - 5.0 => {
            if since.elapsed() > NO_NEARER && !player.state.in_combat() {
                log_info!(LOG, "{name}: {} is out of reach ({d:.0} m): leaving it", prey.name);
                player.story.hunt.too_strong.insert(prey.name.clone());
                player.story.hunt.prey = None;
                return Ok(Some(Step::Acted("left prey out of reach".into())));
            }
        }
        _ => player.story.hunt.nearest = Some((d, Instant::now())),
    }
    if d > STRIKE {
        travel::hop(player, who, &prey.name, name)?;
    } else {
        log_info!(LOG, "{name}: attacking {}", prey.name);
        player.bridge.attack(who, &prey.name)?;
    }
    Ok(Some(Step::Acted(format!("hunting {}", prey.name))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy of some level at some spot.
    fn enemy(name: &str, level: i64, x: f64) -> Sighting {
        Sighting { name: name.into(), enemy: true, dead: false, level, at: Some([x, 0.0, 0.0]) }
    }

    #[test]
    fn the_nearest_group_the_party_can_take_on_is_hunted() {
        let mut h = Hunt {
            sightings: vec![
                enemy("S_Gnoll_1", 4, 50.0),
                enemy("S_Gnoll_2", 4, 52.0),
                enemy("S_Bugbear", 3, 120.0),
                enemy("S_Devourer_1", 1, 300.0),
                enemy("S_Devourer_2", 1, 302.0),
                enemy("S_UND_Boar", 1, 10.0),
            ],
            ..Default::default()
        };
        let dead = BTreeSet::new();
        // Level 2 hosts, a party of four level 2s: the gnolls are too high, the Underdark out of reach.
        assert_eq!(h.choose([0.0; 3], 2, 8, &dead).map(|s| s.name), Some("S_Bugbear".into()));
        h.prey = Some("S_Bugbear".into());
        h.fell();
        assert_eq!(h.choose([0.0; 3], 2, 8, &dead).map(|s| s.name), Some("S_Devourer_1".into()));
        assert_eq!(h.choose([0.0; 3], 2, 2, &dead), None, "a lone level 2 takes on nothing");
    }
}
