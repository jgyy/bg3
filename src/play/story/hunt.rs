//! Hunting for experience: the party seeks out the enemies it can beat, nearest first, until it reaches a level.
//!
//! Act 2 is meant for a party of level 5; the walkthrough's main line alone leaves it far below. So, before leaving a
//! region, the party hunts: the characters around the host (`IterateCharactersAround`, a wide circle) that the host
//! sees as enemies, alive, at most one level above the host, and in a group (those within a few metres of each other)
//! whose levels add up to no more than three quarters of the party's. Enemies in dens below ground (the Underdark, the
//! Zhentarim's hideout ...) are left alone: no walk leads there, and stronger ones wait there. The party walks to the nearest and attacks it; the fight is the combat's. A group the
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
const NO_NEARER: Duration = Duration::from_secs(90);
/// How often the enemies around are looked at again.
const SURVEY_EVERY: Duration = Duration::from_secs(120);
/// How close enemies are to count as one group (an encounter's members stand within about this of each other).
const GROUP: f64 = 20.0;
/// How near the prey the host attacks it (from farther, it walks on).
const STRIKE: f64 = 14.0;
/// The share of the party's levels a group's levels may add up to (a group the party falls to is not sought again,
/// so the odds may be bold).
const ODDS: f64 = 1.0;
/// Cantrips that strike from afar, best first.
const RANGED: [&str; 3] = ["Projectile_FireBolt", "Projectile_RayOfFrost", "Target_SacredFlame"];
/// Names of enemies never hunted: out of reach of a walk or in a den full of stronger ones (the Underdark, the
/// Zhentarim's hideout, the spiders' depths under the blighted village, the hag's lair), or people of the story whose
/// deaths change it (the Emerald Grove's druids and tieflings, the goblin camp, whose every goblin would rise at the
/// first blow, the cast that travels the whole story: githyanki patrols, Raphael ...).
const OUT_OF_REACH: [&str; 7] = ["S_UND_", "S_PLA_ZhentDungeon_", "S_FOR_Bottomless_", "S_HAG_Hag_", "S_DEN_", "S_GLO_", "S_GOB_"];

/// The hunt's knowledge.
#[derive(Debug, Clone, Default)]
pub struct Hunt {
    /// the enemies around, as last looked at
    sightings: Vec<Sighting>,
    /// when they were looked at
    surveyed: Option<Instant>,
    /// enemies the party fell to, and those with them (kept across loads and runs)
    pub too_strong: BTreeSet<String>,
    /// enemies the party could not get nearer to (for this run: another way may reach them later)
    unreachable: BTreeSet<String>,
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
            if self.too_strong.contains(&s.name) || self.unreachable.contains(&s.name) || s.level > host_level + 1 {
                continue;
            }
            // A group's weight: its members' levels, those well below the host's counting half (a swarm of weak
            // creatures is no match for a party that outlevels them).
            let group: f64 =
                alive.iter().filter(|o| o.at.is_some_and(|p| flat_distance(p, at) < GROUP)).map(|o| if o.level <= host_level - 2 { 0.5 * o.level.max(1) as f64 } else { o.level.max(1) as f64 }).sum();
            if group > party_levels as f64 * ODDS {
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
                player.story.hunt.unreachable.insert(prey.name.clone());
                player.story.hunt.prey = None;
                return Ok(Some(Step::Acted("left prey out of reach".into())));
            }
        }
        _ => player.story.hunt.nearest = Some((d, Instant::now())),
    }
    if d > STRIKE {
        travel::hop(player, who, &prey.name, name)?;
    } else if travel::reachable(player, who, &prey.name)? {
        log_info!(LOG, "{name}: attacking {}", prey.name);
        player.bridge.attack(who, &prey.name)?;
    } else if let Some(spell) = RANGED.iter().copied().find(|s| player.bridge.has_spell(who, s).unwrap_or(false)) {
        // No walk leads up to it: struck from here (the fight that starts brings it, or the party, nearer).
        log_info!(LOG, "{name}: casting {spell} at {}", prey.name);
        player.bridge.use_spell(who, spell, &prey.name)?;
    } else {
        travel::hop(player, who, &prey.name, name)?;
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
                enemy("S_DEN_DruidGuard", 1, 11.0),
            ],
            ..Default::default()
        };
        let dead = BTreeSet::new();
        // Level 2 hosts, a party of four level 2s: the gnolls are too high, the Underdark out of reach.
        assert_eq!(h.choose([0.0; 3], 2, 8, &dead).map(|s| s.name), Some("S_Bugbear".into()));
        h.prey = Some("S_Bugbear".into());
        h.fell();
        assert_eq!(h.choose([0.0; 3], 2, 8, &dead).map(|s| s.name), Some("S_Devourer_1".into()));
        assert_eq!(h.choose([0.0; 3], 2, 1, &dead), None, "a party of one level's worth takes on no pair");
        let swarm = Hunt { sightings: (0..10).map(|i| enemy(&format!("S_Gremishka_{i}"), 1, 50.0 + i as f64)).collect(), ..Default::default() };
        assert!(swarm.choose([0.0; 3], 3, 12, &dead).is_some(), "ten level 1s weigh 5 for a party of level 3s");
    }
}
