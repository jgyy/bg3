//! Which of the prey there is the hunt goes to: the nearest by the walk to it, and, for a party that hunts to grow, none that is not worth its walk; and the journey by the map to prey no
//! walk leads to from where the party stands.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::super::chart::Walks;
use super::super::walkthrough::Ground;
use super::super::{explore, travel, waypoint};
use super::{to_the_last, together, Hunt, DETOUR_ADD, DETOUR_TIMES, FIRST_BLOW, LOG, RANGED, SHOTS, WALK_SHORT};
use crate::bridge::osi::{flat_distance, same, Pos, Sighting};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{Player, Step};

/// How many levels beneath the host prey is little to a party that hunts to grow: a goblin of the second level is worth a quarter of a hook horror.
const LITTLE: i64 = 2;
/// How far a party that hunts to grow walks for prey that is little to it, and for the rest, in metres. (A hunt for the last hundred points of the fourth level set out over 322 m of
/// the Underdark for three goblins of the second, past a duergar whose quest was open, 2026-12-25. What is farther is met on the quests' own ways.)
const FOR_LITTLE: f64 = 60.0;
/// See [`FOR_LITTLE`].
const FOR_THE_REST: f64 = 300.0;

/// How fast the party walks in the doubled game, in metres a second, and what a fight takes: its beginning and end, and each foe, in seconds.
const PACE: (f64, f64, f64) = (5.9, 20.0, 4.0);
/// The least experience a second a group has to pay for the hunt to go to it while the party is short of no gate's level: a lone creature of the sixth level is worth 600 m, one of
/// the third 240.
const LEAST_PAY: f64 = 0.8;

/// How long the host stands about one spot on its way to its prey before the way is taken to have ended there, and how far about it, in metres.
const STOOD: (Duration, f64) = (Duration::from_secs(5), 1.5);
/// How long after a look at where it stands the next one goes on from it: a fight or a talk between them starts it anew.
const LOOKED_SINCE: Duration = Duration::from_secs(2);

impl Hunt {
    /// Whether the host, now at `here`, has stood about one spot for a while with a walk to its prey ordered at every step: the way ended there, whatever was found of ways on. (Two of the
    /// goblins' sleepers lay eight metres above the last of it, and the hunt stood under each for a quarter of a minute until it was given up as a whole, 2026-12-25.)
    pub(super) fn stands(&mut self, here: Option<Pos>) -> bool {
        let Some(here) = here else { return false };
        let now = Instant::now();
        let since = self.stood.filter(|(at, _, looked)| flat_distance(*at, here) <= STOOD.1 && looked.elapsed() < LOOKED_SINCE);
        let (at, begun) = since.map_or((here, now), |(at, begun, _)| (at, begun));
        self.stood = Some((at, begun, now));
        begun.elapsed() > STOOD.0
    }
}

impl Hunt {
    /// Whether the prey set out after is among those seen last, alive.
    pub(super) fn in_sight(&self) -> bool {
        self.prey.as_deref().is_some_and(|prey| self.sightings.iter().any(|s| s.name == prey && !s.dead))
    }
}

/// How few prey left on a whole land make no hunt over it. (One lava elemental and a lost merregon, each at another end of the Underdark, had two hunts over the first act's land taken up again as
/// the party of the seventh level came back to the grove with a rune, 2026-12-29: "be even more efficient in walking around", the user.)
const STRAGGLERS: usize = 4;

/// Whether the hunt `name` has a ground of its own with no prey left on it that the party would take on, `who` looking from wherever it stands: nothing is there to walk to. (The Blighted Village, cleared, was a stop
/// of the round once more with each level gained, 435 m off: "try to be more efficient in roaming around", the user, 2026-12-26.)
pub(crate) fn empty(player: &mut Player, who: &str, name: &str) -> Result<bool, BridgeError> {
    let ground = super::super::walkthrough::MAIN_LINE.iter().find(|o| o.name == name).map_or(Ground::Anywhere, |o| o.ground);
    let around = matches!(ground, Ground::Around(..));
    if !around && !player.story.lead.quests {
        return Ok(false);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(false) };
    super::survey(player, who, from, name, ground)?;
    let (level, party) = (player.bridge.level(who)?.unwrap_or(1), super::strength(player)?);
    let hunt = &player.story.hunt;
    let left = hunt.fair_ones(level, party, &player.state.dead, hunt.bold()).len();
    Ok(if around { left == 0 } else { left < STRAGGLERS })
}

/// Sets out by the map for the prey `target` where the walk to it is long and one from a waypoint far shorter; whether it does. (Nine hundred metres were set out on through the goblins' camp
/// for hook horrors that stand by the waypoint of the Underdark's beach, 2026-12-27.)
pub(super) fn by_the_map(player: &mut Player, who: &str, target: &str, name: &str) -> Result<bool, BridgeError> {
    if player.story.hunt.travelled_for.contains(target) || !travel::together(player, who) {
        return Ok(false);
    }
    let waypoint::Reach::Travel(place) = waypoint::reach(player, who, target, true)? else { return Ok(false) };
    let gone = waypoint::travel(player, &place);
    if gone {
        log_info!(LOG, "{name}: a long walk to {target}: by the map to {place}");
        player.story.hunt.travelled_for.insert(target.to_string());
    }
    Ok(gone)
}

/// Whether prey of `level`, a walk of `walk` metres off, is worth it to a party that hunts to grow, its host of level `growing` (None: any is).
fn worth_the_walk(growing: Option<i64>, level: i64, walk: f64) -> bool {
    growing.is_none_or(|host| walk <= if level <= host - LITTLE { FOR_LITTLE } else { FOR_THE_REST })
}

/// What a kill of `level` pays each of the party, roughly (a common enemy's: 250 at the tenth level, a quarter more or less with each).
fn pays(level: i64) -> f64 {
    250.0 * 1.25_f64.powi(i32::try_from(level - 10).unwrap_or(0))
}

/// The experience a second a group of these levels pays, `walk` metres off: over the walk to it and the fight.
fn pay(group: &[i64], walk: f64) -> f64 {
    let foes = f64::from(u32::try_from(group.len()).unwrap_or(1));
    group.iter().map(|level| pays(*level)).sum::<f64>() / (walk / PACE.0 + PACE.1 + PACE.2 * foes)
}

/// The one of `prey` whose group pays the most experience for the time its walk (from `from`, where the level's walks are known, else as the crow flies) and its fight take, those a walk
/// leads to before the others (one no walk reaches counts as a detour's length away); none that pays next to nothing unless the hunt is `thorough`, and for a party that hunts to grow
/// (`growing`: its host's level) none that is not worth its walk. (The nearest was gone to before, whatever it was: a lone kuo-toa before a dozen of them; "help farm the exp faster",
/// 2026-12-27.)
pub(super) fn by_walk(prey: Vec<Sighting>, from: Pos, walks: Option<&Walks>, growing: Option<i64>, thorough: bool) -> Option<Sighting> {
    let group = |s: &Sighting| -> Vec<i64> { prey.iter().filter(|o| o.name == s.name || o.at.zip(s.at).is_some_and(|(a, b)| together(a, b))).map(|o| o.level).collect() };
    let groups: Vec<Vec<i64>> = prey.iter().map(group).collect();
    let spots: Vec<(Pos, f64)> = prey.iter().map(|s| (s.at.unwrap_or(from), WALK_SHORT)).collect();
    let lengths = walks.map_or_else(|| vec![None; spots.len()], |w| w.within(&spots));
    let far = |s: &Sighting, walk: Option<f64>| {
        let straight = flat_distance(from, s.at.unwrap_or(from));
        walk.unwrap_or(DETOUR_TIMES * straight + DETOUR_ADD).max(straight)
    };
    let reached = prey.into_iter().zip(lengths).zip(groups).map(|((s, walk), group)| {
        let metres = far(&s, walk);
        (walk.is_none(), metres, pay(&group, metres), s)
    });
    let worth = |(_, walk, pay, s): &(bool, f64, f64, Sighting)| worth_the_walk(growing, s.level, *walk) && (thorough || *pay >= LEAST_PAY || to_the_last(&s.name));
    reached.filter(worth).min_by(|a, b| a.0.cmp(&b.0).then(b.2.total_cmp(&a.2)).then(a.1.total_cmp(&b.1))).map(|(_, _, _, s)| s)
}

/// Strikes at `prey`, which no walk leads up to, from where the party stands with a cantrip one of it knows, the host `who` first (the fight that starts brings the prey, or the party,
/// nearer); None where nobody knows one. Each cast is given its time, and a few that start no fight did not reach it (a floor between, a wall): it is left then, and those with it.
pub(super) fn shoot(player: &mut Player, who: &str, prey: &Sighting, name: &str) -> Result<Option<Step>, BridgeError> {
    // (A barbarian knows none: Karlach stood under the sleeping goblins with a warlock and a priestess beside her, 2026-12-25.)
    let Some((caster, spell)) = marksman(player, who)? else { return Ok(None) };
    let hunt = &mut player.story.hunt;
    if hunt.shots > 0 && hunt.struck.is_some_and(|t| t.elapsed() < FIRST_BLOW) {
        return Ok(Some(Step::Waited(format!("{name}: a shot is on its way"))));
    }
    hunt.struck = Some(Instant::now());
    hunt.shots += 1;
    if hunt.shots > SHOTS {
        log_info!(LOG, "{name}: {} is out of the party's reach here (no walk leads to it, no spell strikes it): leaving it and those with it", prey.name);
        let with = hunt.group(prey);
        // (For good: the hunts after this one, and those of the next level, would come here again for the same.)
        hunt.left_for_good.extend(with);
        hunt.prey = None;
        return Ok(Some(Step::Acted("left prey out of reach".into())));
    }
    log_info!(LOG, "{name}: {caster} casts {spell} at {}", prey.name);
    player.bridge.use_spell(&caster, spell, &prey.name)?;
    Ok(Some(Step::Acted(format!("hunting {}", prey.name))))
}

/// Who of the party strikes from afar, `who` first, and with which cantrip.
fn marksman(player: &Player, who: &str) -> Result<Option<(String, &'static str)>, BridgeError> {
    for caster in std::iter::once(who.to_string()).chain(player.story.companions().into_iter().filter(|c| !same(c, who))) {
        if !same(&caster, who) && !player.bridge.in_party(&caster)? {
            continue;
        }
        for spell in RANGED {
            if player.bridge.has_spell(&caster, spell)? {
                return Ok(Some((caster, spell)));
            }
        }
    }
    Ok(None)
}

/// What came of a journey by the map to prey.
pub(super) enum Journey {
    /// it is under way
    Made,
    /// the map refuses it for the moment
    Later,
    /// no waypoint leads to any of the prey
    None,
}

/// How long a journey the map refuses for the moment is waited for, before the prey is left.
const HELD: Duration = Duration::from_secs(15);

/// Sets the party off by the map for the hunt `name` to the waypoint the most of `prey` lies about, on its own side of the ground first: none of it lies a walk away from `from`, and for none is
/// a second journey made. (With the hunts done for where the party stood, the duergar and the armours of Grymforge, the spiders' depths and the goblins asleep in their camp were left alive, each
/// a short walk from a waypoint, 2026-12-25: "a lot of roaming around not gaing exp fix it".)
pub(super) fn journey(player: &mut Player, who: &str, from: Pos, prey: Vec<Sighting>, name: &str) -> Result<Journey, BridgeError> {
    let prey: Vec<(Sighting, Pos)> = prey.into_iter().filter(|s| !player.story.hunt.travelled_for.contains(&s.name)).filter_map(|s| s.at.map(|at| (s, at))).collect();
    if prey.is_empty() {
        return Ok(Journey::None);
    }
    let spots: Vec<(Pos, f64)> = prey.iter().map(|(_, at)| (*at, WALK_SHORT)).collect();
    let ways = waypoint::nearest_within_each(player, who, &spots)?;
    let ways: Vec<(&Sighting, String, f64)> = prey.iter().zip(ways).filter_map(|((s, _), way)| way.map(|(place, walk)| (s, place, walk))).collect();
    let land = player.state.level.clone().unwrap_or_default();
    let here = explore::areas::beneath(player, &land, from);
    let this_side = |place: &str| player.story.waypoints.places.get(place).is_some_and(|at| explore::areas::beneath(player, &land, *at) == here);
    let ranked: Vec<(&str, bool, f64)> = ways.iter().map(|(_, place, walk)| (place.as_str(), this_side(place), *walk)).collect();
    let Some(first) = waypoint::first_by_the_map(&ranked) else { return Ok(Journey::None) };
    let (nearest, place, walk) = &ways[first];
    let about: Vec<String> = ways.iter().filter(|(_, at, _)| at == place).map(|(s, ..)| s.name.clone()).collect();
    if !waypoint::travel(player, place) {
        let held = *player.story.hunt.held.get_or_insert_with(Instant::now);
        if held.elapsed() < HELD {
            return Ok(Journey::Later);
        }
        player.story.hunt.held = None;
        return Ok(Journey::None);
    }
    log_info!(LOG, "{name}: no walk leads to any prey from here: by the map to {place}, for {} of them ({walk:.0} m from it first: {})", about.len(), nearest.name);
    let hunt = &mut player.story.hunt;
    hunt.held = None;
    hunt.travels += 1;
    hunt.travelled_for.extend(about);
    (hunt.surveyed, hunt.prey) = (None, None);
    Ok(Journey::Made)
}

/// Those of `seen` that are not kept off the stage by the story: an ambush not sprung yet, the golem under the forge.
pub(super) fn on_stage(player: &Player, seen: Vec<Sighting>) -> Result<Vec<Sighting>, BridgeError> {
    let asks: Vec<Value> = seen.iter().filter(|s| s.enemy && !s.dead).map(|s| json!({ "query": "IsOnStage", "args": [s.name, null] })).collect();
    let mut answers = player.bridge.batch(&asks)?.into_iter();
    let off = |answer: Option<Value>| answer.and_then(|a| a.pointer("/args/1").and_then(Value::as_i64)) == Some(0);
    Ok(seen.into_iter().filter(|s| !(s.enemy && !s.dead && off(answers.next()))).collect())
}

/// What the names of those turned to stone hold: the drow the spectator petrified about its ruin in the Underdark stand there as enemies,
/// level 4, and nothing harms them. (The hunt walked 1.4 km to them, cast at them from afar to no effect and walked off to the goblin
/// camp and back, 2026-12-18: "spamming skills on petrified enemies is useless".)
const STONE: [&str; 2] = ["Petrified", "_Statue"];
/// The statuses of those turned to stone, each spectator's victim with one of its own.
const STONE_STATUSES: [&str; 9] = [
    "PETRIFIED",
    "UND_SPECTATOR_PETRIFIED_001",
    "UND_SPECTATOR_PETRIFIED_002",
    "UND_SPECTATOR_PETRIFIED_003",
    "UND_SPECTATOR_PETRIFIED_004",
    "UND_SPECTATOR_PETRIFIED_005",
    "HAG_VICTIM1_PETRIFIED",
    "WYR_CIRCUS_STATUE_PETRIFIED",
    "WYR_POTENTDRINK_PETRIFIED",
];

/// Whether the one named `name` is one turned to stone, by its name.
pub(super) fn stone(name: &str) -> bool {
    STONE.iter().any(|s| name.contains(s))
}

/// Whether `who` stands turned to stone now, by its statuses.
pub(crate) fn petrified(player: &Player, who: &str) -> Result<bool, BridgeError> {
    let asks: Vec<Value> = STONE_STATUSES.iter().map(|s| json!({ "query": "HasActiveStatus", "args": [who, s, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    Ok(answers.iter().any(|a| a.pointer("/args/2").and_then(Value::as_i64) == Some(1)))
}

/// How many levels under the host's all that is hunted is to be for it to be gone at as the party stands.
const NO_MATCH: i64 = 2;
/// The hit points up to which one a single level under the host's is no match either. (A goblin of the third level with 10 of them, the last of the temple's, had a party of the fourth sleep first.)
const FRAIL: i64 = 20;

impl Hunt {
    /// Whether what is left of the prey about is no match for a party of `level`, the `dead` left out: no night is slept before it is gone at. (The casters' slots spent on a handful of goblins, the
    /// party went to camp for a minute before the next handful, twice in the Blighted Village, 2026-12-30.)
    pub(in crate::play::story) fn no_match(&self, level: i64, dead: &BTreeSet<String>) -> bool {
        // (With none looked for yet, or none left, there is nothing to sleep for either: just started, the bot had the party sleep two minutes after its last night, 2026-12-30.)
        self.alive(dead).iter().filter(|s| !self.left_for_good.contains(&s.name) && !self.unreachable.contains(&s.name)).all(|s| s.level + NO_MATCH <= level || s.level < level && s.hp <= FRAIL)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy of this level so far off.
    fn enemy(name: &str, level: i64, x: f64) -> Sighting {
        Sighting { name: name.into(), enemy: true, dead: false, level, hp: 20, at: Some([x, 0.0, 0.0]) }
    }

    #[test]
    fn no_night_is_slept_before_weak_prey_nor_before_it_is_looked_for() {
        let (none, mut hunt) = (BTreeSet::new(), Hunt::default());
        assert!(hunt.no_match(4, &none), "none looked for yet");
        hunt.sightings = vec![enemy("S_FOR_Goblin_A", 2, 5.0), Sighting { hp: 10, ..enemy("S_FOR_Goblin_B", 3, 9.0) }];
        assert!(hunt.no_match(4, &none) && !hunt.no_match(3, &none), "goblins for a party of the fourth level, not of the third");
        hunt.sightings.push(Sighting { hp: 49, ..enemy("S_FOR_Ogre", 3, 9.0) });
        assert!(!hunt.no_match(4, &none), "an ogre beside them");
    }

    #[test]
    fn with_no_walks_known_the_nearest_as_the_crow_flies_is_chosen() {
        let prey = vec![enemy("far", 3, 80.0), enemy("near", 3, 20.0)];
        assert_eq!(by_walk(prey, [0.0; 3], None, None, false).map(|s| s.name), Some("near".to_string()));
    }

    #[test]
    fn a_nest_is_gone_to_before_a_lone_creature_nearer_by() {
        let mut prey = vec![enemy("lone", 6, 40.0)];
        prey.extend((0..8).map(|i| enemy(&format!("nest{i}"), 6, 200.0 + f64::from(i))));
        assert!(by_walk(prey, [0.0; 3], None, None, false).is_some_and(|s| s.name.starts_with("nest")));
        let far = || vec![enemy("lone", 3, 900.0)];
        assert!(by_walk(far(), [0.0; 3], None, None, false).is_none(), "one of little worth is left across the land");
        assert!(by_walk(far(), [0.0; 3], None, None, true).is_some(), "but not by a party short of its level");
    }

    #[test]
    fn the_prey_set_out_after_is_kept_while_it_is_in_sight() {
        let mut hunt = Hunt { sightings: vec![enemy("horror", 4, 600.0), enemy("goblin", 2, 100.0)], ..Hunt::default() };
        assert!(!hunt.in_sight(), "none chosen yet");
        hunt.prey = Some("horror".into());
        assert!(hunt.in_sight(), "however near another is");
        hunt.sightings[0].dead = true;
        assert!(!hunt.in_sight());
    }

    #[test]
    fn a_party_that_hunts_to_grow_crosses_no_land_for_a_goblin() {
        assert!(!worth_the_walk(Some(4), 2, 322.0));
        assert!(worth_the_walk(Some(4), 2, 40.0), "one by the way is taken");
        assert!(worth_the_walk(Some(4), 3, 280.0));
        assert!(!worth_the_walk(Some(4), 5, 1274.0), "the gnolls' chief is a step of his own");
        assert!(worth_the_walk(None, 1, 1274.0), "any other hunt goes on to the last of them");
    }

    #[test]
    fn the_hunts_are_taken_up_again_with_each_level_and_the_stronger_prey_with_them() {
        let mut hunt = Hunt { too_strong: ["S_FOR_Bottomless_Spider_01".to_string()].into(), ..Hunt::default() };
        hunt.fell_at([153.7, 56.7, -211.7], 4, "WLD_Main_A");
        assert!(hunt.grown(4) && !hunt.too_strong.is_empty(), "it fell to them at this level");
        assert!(!hunt.grown(4), "once for each level");
        assert!(hunt.grown(5) && hunt.too_strong.is_empty(), "stronger now");
    }

    #[test]
    fn a_host_at_the_way_s_end_is_told_from_one_that_walks_on() {
        let mut hunt = Hunt::default();
        assert!(!hunt.stands(Some([0.0; 3])) && !hunt.stands(None));
        let long_ago = Instant::now().checked_sub(STOOD.0 * 2).expect("the clock has run that long");
        hunt.stood = Some(([0.0; 3], long_ago, Instant::now()));
        assert!(!hunt.stands(Some([5.0, 0.0, 0.0])), "it walked on");
        hunt.stood = Some(([0.0; 3], long_ago, Instant::now()));
        assert!(hunt.stands(Some([1.0, 0.0, 0.0])), "it stands");
        hunt.stood = Some(([0.0; 3], long_ago, long_ago));
        assert!(!hunt.stands(Some([1.0, 0.0, 0.0])), "a fight lay between");
    }
}
