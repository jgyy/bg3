//! Hunting for experience: the party seeks out the enemies it can beat, nearest first, until it reaches a level.
//!
//! Act 2 is meant for a party of level 5; the walkthrough's main line alone leaves it far below. So, before leaving a
//! region, the party hunts: the characters around the host (`IterateCharactersAround`, a wide circle) that the host
//! sees as enemies, alive, a few levels above the host at most, and in a group (those within a few metres of each
//! other) the party outweighs: a side's weight is its hit points times its levels, both summed (how long it stands
//! times how hard it strikes), so a few strong enemies with little life left to them (the story's easiest difficulty
//! gives enemies less) are fair prey, and worth the most experience. Enemies in dens below ground (the Underdark, the
//! Zhentarim's hideout ...) are left alone: no walk leads there, and stronger ones wait there. The party walks to the
//! nearest and attacks it; the fight is the combat's. A group the party fell to is remembered as too strong (across
//! loads) and not sought again, and so is prey the party cannot get nearer to for a few minutes (down a well, behind a
//! locked door). With no such prey left, the hunt is over.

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
/// How far from its prey the map's way may end: farther, no walk leads to the prey.
const WALK_SHORT: f64 = 25.0;
/// How many enemies are looked up on the map in one step (each a search of the level's ground).
const LOOKUPS: usize = 6;
/// How many times the party's weight a group's may be: the story's easiest difficulty gives the party more than its
/// numbers tell (twice the hit points), but each of its members has one action a turn (a pack of four gnolls two
/// levels above the party, three quarters of its weight, fell without a party member going down; a pack of eight
/// weighing three times the party, and still one and a half times it a level later, killed the host in a few
/// rounds), and a group the party falls to is not sought again.
const ODDS: f64 = 0.9;
/// How many levels above the host an enemy may be (higher, its blows fell a party member each).
const LEVELS_ABOVE: i64 = 3;
/// Cantrips that strike from afar, best first.
const RANGED: [&str; 3] = ["Projectile_FireBolt", "Projectile_RayOfFrost", "Target_SacredFlame"];
/// Names of enemies never hunted: out of reach of a walk or in a den full of stronger ones (the Underdark, the
/// Zhentarim's hideout, the spiders' depths under the blighted village, the hag's lair), or people of the story whose
/// deaths change it (the Emerald Grove's druids and tieflings, the goblin camp, whose every goblin would rise at the
/// first blow, the cast that travels the whole story: githyanki patrols, Raphael ...), or, in the shadow-cursed lands,
/// those of the town under the curse's blight, of Moonrise Towers (the story's to fight, in its time), of the temple
/// under the town and of the colony under the towers.
const OUT_OF_REACH: [&str; 11] = ["S_UND_", "S_PLA_ZhentDungeon_", "S_FOR_Bottomless_", "S_HAG_Hag_", "S_DEN_", "S_GLO_", "S_GOB_", "S_TWN_", "S_MOO_", "S_SHA_", "S_COL_"];

/// The hunt's knowledge.
#[derive(Debug, Clone, Default)]
pub struct Hunt {
    /// the enemies around, as last looked at
    sightings: Vec<Sighting>,
    /// when they were looked at
    surveyed: Option<Instant>,
    /// the level they were looked at in
    surveyed_in: Option<String>,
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
    /// The enemy hunted now, if any.
    pub fn prey(&self) -> Option<&str> {
        self.prey.as_deref()
    }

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

    /// The prey to hunt: the nearest enemy the party can take on, with its group (`power` is the party's weight: its
    /// hit points times its levels, both summed).
    fn choose(&self, from: Pos, host_level: i64, power: f64, dead: &BTreeSet<String>) -> Option<Sighting> {
        let alive: Vec<&Sighting> =
            self.sightings.iter().filter(|s| s.enemy && !s.dead && s.at.is_some() && !dead.contains(guid(&s.name)) && !OUT_OF_REACH.iter().any(|p| s.name.starts_with(p))).collect();
        let mut best: Option<(f64, &Sighting)> = None;
        for s in &alive {
            let Some(at) = s.at else { continue };
            if self.too_strong.contains(&s.name) || self.unreachable.contains(&s.name) {
                continue;
            }
            let group: Vec<&&Sighting> = alive.iter().filter(|o| o.at.is_some_and(|p| flat_distance(p, at) < GROUP)).collect();
            // (A group is fought as one: with a member too high, or one the party fell to, it is left whole.)
            if group.iter().any(|o| o.level > host_level + LEVELS_ABOVE || self.too_strong.contains(&o.name)) {
                continue;
            }
            // A group's weight: how long it stands (its hit points) times how hard it strikes (its levels).
            let weight = group.iter().map(|o| o.hp.max(1) as f64).sum::<f64>() * group.iter().map(|o| o.level.max(1) as f64).sum::<f64>();
            if weight > power * ODDS {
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
    // (Looked at afresh in a new level: what was seen in the last one is not here.)
    let level = player.state.level.clone();
    if player.story.hunt.surveyed.is_none_or(|t| t.elapsed() > SURVEY_EVERY) || player.story.hunt.surveyed_in != level {
        let around = player.bridge.characters_around(who, SURVEY_RADIUS)?;
        player.story.hunt.sightings = player.bridge.survey(who, &around)?;
        player.story.hunt.surveyed = Some(Instant::now());
        player.story.hunt.surveyed_in = level;
        player.story.hunt.prey = None;
    }
    let host_level = player.bridge.level(who)?.unwrap_or(1);
    let (mut party_levels, mut party_hp) = (0, 0);
    for m in super::party(player)? {
        party_levels += player.bridge.level(&m)?.unwrap_or(1);
        party_hp += player.bridge.max_hitpoints(&m)?.unwrap_or(1);
    }
    let power = (party_levels * party_hp) as f64;
    let mut lookups = 0;
    let prey = loop {
        let Some(prey) = player.story.hunt.choose(from, host_level, power, &player.state.dead) else {
            player.story.hunt.prey = None;
            return Ok(None);
        };
        if player.story.hunt.prey.as_deref() == Some(prey.name.as_str()) {
            break prey;
        }
        // New prey: where the level has a map, one no walk leads to (in a cellar behind a door, on an island) is left
        // at once, not walked towards for minutes.
        let short = match prey.at {
            Some(at) => super::chart::short_of(player, who, from, at)?,
            None => None,
        };
        if short.is_some_and(|s| s > WALK_SHORT) {
            log_info!(LOG, "{name}: no walk leads to {} (the map's way ends {:.0} m short): leaving it", prey.name, short.unwrap_or_default());
            player.story.hunt.unreachable.insert(prey.name.clone());
            lookups += 1;
            if lookups >= LOOKUPS {
                return Ok(Some(Step::Acted("looked for prey within reach".into())));
            }
            continue;
        }
        log_info!(LOG, "{name}: hunting {} (level {})", prey.name, prey.level);
        player.story.hunt.prey = Some(prey.name.clone());
        player.story.hunt.nearest = None;
        break prey;
    };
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

    /// An enemy of some level and hit points at some spot.
    fn enemy(name: &str, level: i64, hp: i64, x: f64) -> Sighting {
        Sighting { name: name.into(), enemy: true, dead: false, level, hp, at: Some([x, 0.0, 0.0]) }
    }

    #[test]
    fn the_nearest_group_the_party_outweighs_is_hunted() {
        let mut h = Hunt {
            sightings: vec![
                enemy("S_Gnoll_1", 4, 15, 50.0),
                enemy("S_Gnoll_2", 4, 15, 52.0),
                enemy("S_Bugbear", 3, 20, 120.0),
                enemy("S_Devourer_1", 1, 8, 300.0),
                enemy("S_Devourer_2", 1, 8, 302.0),
                enemy("S_UND_Boar", 1, 5, 10.0),
                enemy("S_DEN_DruidGuard", 1, 5, 11.0),
                enemy("S_Ogre", 6, 10, 20.0),
            ],
            ..Default::default()
        };
        let dead = BTreeSet::new();
        // (The weights below are the party's as the odds count them.) A party weighing 800: the gnolls (30 hit points, 8 levels: 240) are
        // fair prey though two levels above; the Underdark is out of reach, the ogre too high.
        assert_eq!(h.choose([0.0; 3], 2, 800.0 / ODDS, &dead).map(|s| s.name), Some("S_Gnoll_1".into()));
        // A weaker party leaves the gnolls for the bugbear (60).
        assert_eq!(h.choose([0.0; 3], 2, 200.0 / ODDS, &dead).map(|s| s.name), Some("S_Bugbear".into()));
        h.prey = Some("S_Bugbear".into());
        h.fell();
        assert_eq!(h.choose([0.0; 3], 2, 200.0 / ODDS, &dead).map(|s| s.name), Some("S_Devourer_1".into()));
        assert_eq!(h.choose([0.0; 3], 2, 20.0 / ODDS, &dead), None, "a party of that little weight takes on no pair (32)");
        let swarm = Hunt { sightings: (0..10).map(|i| enemy(&format!("S_Gremishka_{i}"), 1, 5, 50.0 + i as f64)).collect(), ..Default::default() };
        assert!(swarm.choose([0.0; 3], 3, 400.0 / ODDS, &dead).is_none(), "ten of them weigh 500: numbers count twice");
        assert!(swarm.choose([0.0; 3], 3, 600.0 / ODDS, &dead).is_some());
    }
}
