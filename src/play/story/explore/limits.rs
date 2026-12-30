//! Ground the party keeps out of: what the walkthrough holds it off from until an objective is reached, and what its guards
//! warned it off.
//!
//! A level's guarded ground (a barn the Flaming Fist has seized, the barracks of their fortress, a counting house's vaults) lies
//! in boxes the story watches for trespassers ([`crate::map::zones::guarded`]). Whoever is caught there is held up by a guard
//! with a warning first; caught again, or at a trap's workings there (a crime of its own), only blows or a cell are left. So the
//! first warning is heeded: nothing in that box is explored, looted or disarmed after it. In Baldur's Gate, whose guards jail
//! whoever they catch, no such box is gone into for the sake of exploring at all (none of the game's areas lies wholly in
//! one: each can be set foot in without); the walkthrough's own errands go in where the story lets them.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{areas, LOG};
use crate::bridge::osi::Pos;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::loot::lock::HELD;
use crate::play::story::walkthrough::{Objective, TURNED_HUNT};
use crate::play::story::NULL_GUID;
use crate::play::Player;

/// The objective whose coming opens the Nautiloid's helm to the party.
const HELM: &str = "use the Nautiloid's transponder";
/// The objective whose coming opens Cazador's palace to the party.
const CAZADORS: &str = "look into the cellars by Gortash's people";

/// Ground kept out of until an objective is reached, by level: the level, the box (east and west, north and south, in
/// metres), and the objective whose coming lifts it. Moonrise Towers is the Absolute's fortress: its guards turn on
/// trespassers (a fight the party at the level it has then cannot win: the first run fell there again and again), and
/// storming it is an objective of its own.
pub(super) const OFF_LIMITS: [(&str, [f64; 6], &str); 14] = [
    // (The Nautiloid's helm, west of its door at [-22, -389]: the last fight begins as it is walked into, and the ship crashes with it. The explorer
    // went for ground beyond that door with nineteen parts of the ship not seen yet, and nothing leads back to them, 2026-12-23. The torn deck lies beneath it.)
    ("TUT_Avernus_C", [-300.0, -23.0, -460.0, -368.0, 13.5, 1.0e9], HELM),
    ("SCL_Main_A", [-260.0, -40.0, -310.0, -95.0, -1.0e9, 1.0e9], STORM),
    // (The road to the towers' gate, where an army's guards take the party and a scene sets it down in the prison pocket far to the
    // east, its belongings taken and the only way out a portal that kills: the explorer went in at about [-282, -20] on 2026-12-07. Its east
    // edge stops short of the House of Healing, whose way down into the morgue stands at [-260, 12]: five metres farther, it shut that way
    // to every hunt, and the party stormed the towers a level short with the morgue's dead left for lack of a walk, 2026-12-15.)
    ("SCL_Main_A", [-345.0, -265.0, -60.0, 60.0, -1.0e9, 1.0e9], STORM),
    // (The ground before the towers' gate to the south, where a bag of supplies lies by the road (the hunt for food went for it on 2026-12-07):
    // the gate's watchers are the party's jailers, and no food is worth the prison pocket.)
    ("SCL_Main_A", [-140.0, -40.0, -105.0, -40.0, -1.0e9, 1.0e9], STORM),
    // (The prison pocket of the towers: no walk of the explorer's is to lead there before the assault, by the gate or the portal.)
    ("SCL_Main_A", [480.0, 720.0, -740.0, -540.0, -1.0e9, 1.0e9], STORM),
    // (The goblins' sanctum, its defiled temple and its worg pens, until the story deals with its leaders: walked into
    // for the sake of seeing them, a guard of the inner checkpoint was spoken to, the talk went to blows, and the camp
    // rose against a party of level 3. They are explored with what is left of the wild country, once the leaders fall.)
    ("WLD_Main_A", [240.0, 450.0, -90.0, 80.0, -1.0e9, 1.0e9], "strike down the goblins' priestess"),
    // (The githyanki crèche's halls lie a land away from the pass on the map: the pass is not explored from inside them, where its
    // warriors are above the party's level and no walk leads back out to the trail. But where it turned on the party they are prey, and their halls walked through while the party is
    // there: held off till the towers fell, half of them were left standing, 75 points of experience each, 2026-12-29.)
    ("CRE_Main_A", [1000.0, 3000.0, -3000.0, 3000.0, -1.0e9, 1.0e9], TURNED_HUNT),
    // (The Gauntlet of Shar's trial halls and the library beneath them, below the surface of the lands (the box's last two numbers are the
    // heights it holds): the Faith-Leap's path runs over a void, and the party that explored there fell to its death again and again; the
    // trials are the walkthrough's, each begun at its statue, and no ground of theirs is walked for the sake of seeing it.)
    // (Lifted with the trials won: what is left of the halls and the library is walked as the errands there lead past it, and no way back is made for it. The path over the void alone waits on.)
    ("SCL_Main_A", [-870.0, -660.0, -800.0, -690.0, -70.0, 8.0], "wake the Gauntlet's disc with a gem"),
    ("SCL_Main_A", [-815.0, -767.0, -738.0, -716.0, -70.0, -12.0], "fight Ketheric on the roof of Moonrise"),
    // (Cazador Szarr's palace, its attic, the hall under it and his dungeon: gone into with Astarion or not at all. Their master dead
    // without him, his quest is over with nothing settled. The bounds are the game's own areas'.)
    ("CTY_Main_A", [-1333.0, -1225.0, 943.0, 1034.0, 15.0, 80.0], CAZADORS),
    ("CTY_Main_A", [-786.0, -686.0, 1016.0, 1116.0, -10.0, 100.0], CAZADORS),
    ("CTY_Main_A", [-914.0, -814.0, 966.0, 1137.0, -60.0, 105.0], CAZADORS),
    ("CTY_Main_A", [-1996.0, -1836.0, 789.0, 1089.0, -60.0, 50.0], CAZADORS),
    // (Gortash's rooms at the top of Wyrm's Rock: whoever is seen there fights him, his bodyguards and a Steel Watcher. Gone into for the safe behind the picture, by a party of level 10 with
    // its spells half spent and the Iron Throne and the Foundry still to come, 2026-12-27.)
    ("BGO_Main_A", [-50.0, 14.5, 178.0, 236.0, 72.0, 80.0], GORTASHS),
];

/// The objective whose coming opens Moonrise Towers to the party; the towers' hall taken does so too (a bot started afresh in the middle of the storm held them shut again, 2026-12-29).
const STORM: &str = "storm Moonrise Towers up to the door of its roof";

/// The objective whose coming opens Gortash's rooms to the party.
const GORTASHS: &str = "go up to Gortash's office";
/// Who keeps them: with it dead, nobody is left there to fight. (Come upon all the same, the guards fell in three rounds, and the rooms are the party's to search.)
const GORTASHS_WATCHER: &str = "S_WYR_KillDirectorGortash_SteelWatcher_5967b1c5-8e3c-4064-83e3-5219aa204c3d";
/// The doors not to be opened until an objective is reached: a part of the name, the level, and that objective. (Other ways than theirs are found, or none.)
/// (The door to Moonrise's roof: gone through for a secret spot up there, the explorer had begun Ketheric's fight with a score of the towers' places still to see, 2026-12-29.)
const HELD_DOORS: [(&str, &str, &str); 2] = [("S_DOOR_WyrmRockUpperExterior_", "BGO_Main_A", GORTASHS), ("S_MOO_RoofAccessDoor", "SCL_Main_A", STORM)];

/// Whether `door` is not to be opened yet for what lies behind it.
pub(crate) fn door_held(player: &Player, door: &str) -> bool {
    HELD_DOORS.iter().any(|(named, level, until)| door.contains(named) && short_of(player, level, until) && kept(player, until))
}

/// Whether whoever keeps the ground that `until` opens is there still (asked of the game for Gortash's rooms alone).
fn kept(player: &Player, until: &str) -> bool {
    until != GORTASHS || !player.bridge.is("IsDead", GORTASHS_WATCHER).unwrap_or(false)
}

/// Ground that is no more once the story has set a flag: the level, the flag, and the boxes (as in [`OFF_LIMITS`]). The Steel Watch's
/// Foundry, its yard, and the lab below it, blown up. (Its places were walked to from eight hundred metres off, one after another, to
/// find no way in, 2026-12-17.)
const RUINS: (&str, &str, [[f64; 6]; 2]) =
    ("CTY_Main_A", "LOW_SteelWatchFoundry_State_Destroyed_cdfffe24-5082-4e41-b7c2-f1fef6da3a8a", [[-335.0, -234.0, -195.0, -120.0, -1.0e9, 1.0e9], [-2019.0, -1906.0, 152.0, 557.0, -1.0e9, 1.0e9]]);
/// How often it is looked whether Moonrise's hall is taken.
const STORM_LOOK: Duration = Duration::from_secs(20);
/// How long what was found of the ruins is taken to hold.
const RUINS_HOLD: Duration = Duration::from_secs(60);

/// Looks now and then whether the ground of [`RUINS`] in `level` is still there.
pub(super) fn look_for_ruins(player: &mut Player, level: &str) -> Result<(), BridgeError> {
    if level == RUINS.0 && player.story.explore.ruined.is_none_or(|(at, _)| at.elapsed() > RUINS_HOLD) {
        player.story.explore.ruined = Some((Instant::now(), player.bridge.flag(RUINS.1, NULL_GUID)?));
    }
    if level == "SCL_Main_A" && player.story.explore.stormed.is_none_or(|(at, _)| at.elapsed() > STORM_LOOK) {
        player.story.explore.stormed = Some((Instant::now(), crate::play::story::walkthrough::hall_taken(player)?));
    }
    Ok(())
}

/// Notes that `o`, the walkthrough's step number `i`, is under way. An errand the rounds take out of its turn lifts no bar listed before it: the blights by Oliver's house, written down after the
/// storm of Moonrise Towers and done long before it, opened the towers and the Gauntlet's halls to the explorer, 2026-12-29.
pub(crate) fn come_to(player: &mut Player, o: &Objective, i: usize) {
    let reached = player.story.furthest.entry(o.level).or_insert(i);
    *reached = (*reached).max(i);
    if counts(o) {
        let come = player.story.explore.come.entry(o.level).or_insert(i);
        *come = (*come).max(i);
    }
}

/// Whether the step `o` tells how far the party has come: one of the line's own, or one that lifts a bar itself.
/// (The Foundry's locks were left out of these: its gate was held shut to the party sent to pick it, four times over, 2026-12-30.)
fn counts(o: &Objective) -> bool {
    !o.optional || bars().any(|until| until == o.name)
}

/// The steps that lift a bar as they are come to: off ground, off a door, or off a lock.
fn bars() -> impl Iterator<Item = &'static str> {
    OFF_LIMITS.iter().map(|(.., until)| *until).chain(HELD_DOORS.iter().chain(&HELD).map(|(.., until)| *until))
}

/// The levels whose guards jail whoever they catch on guarded ground.
const JAILING: [&str; 2] = ["BGO_Main_A", "CTY_Main_A"];

/// The boxes of `level` the walkthrough holds the party off from now (those whose objective it has not come to).
fn held_off(player: &Player, level: &str) -> Vec<[f64; 6]> {
    let ruins = RUINS.2.into_iter().filter(|_| level == RUINS.0 && player.story.explore.ruined.is_some_and(|(_, gone)| gone));
    OFF_LIMITS
        .iter()
        .filter(|(of, _, until)| {
            // (By the same rule as elsewhere: with a rule of its own the goblins' temple was shut again after each restart of the bot, and the hoard in it left on three journeys, 2026-12-29.)
            *of == level && not_yet(player, level, until) && kept(player, until)
        })
        .map(|(_, boxed, _)| *boxed)
        .chain(ruins)
        .collect()
}

/// The boxes of `level` the party keeps out of now: those the walkthrough holds it off from, and the guarded ones (all of them
/// where the guards jail whoever they catch, elsewhere those it was warned off).
pub(super) fn closed_off(player: &Player, level: &str) -> Vec<[f64; 6]> {
    let mut boxes = held_off(player, level);
    boxes.extend(watched(player, level));
    boxes
}

/// The guarded boxes of `level` the party keeps out of: all of them where the guards jail whoever they catch, elsewhere those it was
/// warned off.
fn watched(player: &Player, level: &str) -> Vec<[f64; 6]> {
    match player.travel.chart.maps.peek(level).filter(|_| JAILING.contains(&level)) {
        Some(map) => map.guarded.iter().map(|(_, boxed)| *boxed).collect(),
        None => player.story.explore.warned.boxes(level).collect(),
    }
}

/// Whether `at` in `level` is guarded ground the party keeps out of. (What the walkthrough itself sends the party to is held to this
/// alone: the goblins' quartermaster stands in the temple the party is held off from until its leaders are struck at, and the round
/// that goes to her comes just before, 2026-12-18.)
pub(crate) fn guarded(player: &Player, level: &str, at: Pos) -> bool {
    within(&watched(player, level), at)
}

/// Whether the party has not come yet to the objective `until` in `level` (its furthest there is short of it).
pub(crate) fn not_yet(player: &Player, level: &str, until: &str) -> bool {
    // (A party come back to the first act's lands from the second is beyond all they held it off for: the goblins' leaders
    // are long dead, and the crèche's warriors, once above its level, are prey now and their halls ground to see. Held to
    // the first pass's bars, it saw 39 parts of the Mountain Pass and none of the crèche.)
    if matches!(level, "WLD_Main_A" | "CRE_Main_A") && player.story.given_up.contains_key(super::super::walkthrough::TRIP) {
        return false;
    }
    if until == STORM && player.story.explore.stormed.is_some_and(|(_, taken)| taken) {
        return false;
    }
    short_of(player, level, until)
}

/// Whether the objectives the party has come to in `level` end short of `until` in the walkthrough's line.
fn short_of(player: &Player, level: &str, until: &str) -> bool {
    let reached = player.story.explore.come.get(level).copied();
    super::super::walkthrough::MAIN_LINE.iter().position(|o| o.name == until).is_some_and(|at| reached.is_none_or(|reached| reached < at))
}

/// Whether `at` lies in one of `boxes` (east, north and height each between the box's two numbers for it).
pub(crate) fn within(boxes: &[[f64; 6]], at: Pos) -> bool {
    boxes.iter().any(|b| at[0] >= b[0] && at[0] <= b[1] && at[2] >= b[2] && at[2] <= b[3] && at[1] >= b[4] && at[1] <= b[5])
}

/// Whether the east and north of `at` lie in one of the boxes that hold every height (a point whose height is not known is
/// left out of the boxes that hold some: a marker's spot may lie above the cellar that is closed off).
pub(super) fn within_flat(boxes: &[[f64; 6]], at: Pos) -> bool {
    boxes.iter().filter(|b| b[4] <= -1.0e8 && b[5] >= 1.0e8).any(|b| at[0] >= b[0] && at[0] <= b[1] && at[2] >= b[2] && at[2] <= b[3])
}

/// Whether `at` in `level` is ground the walkthrough holds the party off from now, guarded or not: no door or ladder into it is
/// used on the way elsewhere.
pub(crate) fn barred(player: &Player, level: &str, at: Pos) -> bool {
    within(&held_off(player, level), at) || areas::beyond(player, level, at)
}

/// Whether `at` in `level` is ground the party keeps out of now.
pub(crate) fn off_limits(player: &Player, level: &str, at: Pos) -> bool {
    within(&closed_off(player, level), at) || areas::beyond(player, level, at)
}

/// The guarded ground the party was warned off: the level, the box's name, and the box.
#[derive(Debug, Clone, Default)]
pub(crate) struct Warned(Vec<(String, String, [f64; 6])>);

impl Warned {
    /// The boxes of `level` the party was warned off.
    pub(crate) fn boxes<'a>(&'a self, level: &'a str) -> impl Iterator<Item = [f64; 6]> + 'a {
        self.0.iter().filter(move |(of, _, _)| of == level).map(|(_, _, boxed)| *boxed)
    }

    /// Forgets the boxes of `level`: nobody is left there to warn the party off.
    pub(crate) fn lift(&mut self, level: &str) {
        self.0.retain(|(of, _, _)| of != level);
    }

    /// Notes the boxes among `all` of `level` that hold `at`; the names of those not noted before.
    fn note(&mut self, level: &str, at: Pos, all: &[(String, [f64; 6])]) -> Vec<String> {
        let new: Vec<_> = all.iter().filter(|(name, boxed)| within(&[*boxed], at) && !self.0.iter().any(|(of, n, _)| of == level && n == name)).cloned().collect();
        self.0.extend(new.iter().map(|(name, boxed)| (level.to_string(), name.clone(), *boxed)));
        new.into_iter().map(|(name, _)| name).collect()
    }
}

/// Whether one of the party stands on guarded ground of its land whose name begins with `whose`.
pub(crate) fn stands_on(player: &mut Player, whose: &str) -> Result<bool, BridgeError> {
    let Some(map) = player.state.level.as_deref().and_then(|level| player.travel.chart.maps.peek(level)) else { return Ok(false) };
    let boxes: Vec<[f64; 6]> = map.guarded.iter().filter(|(name, _)| name.starts_with(whose)).map(|(_, boxed)| *boxed).collect();
    for who in crate::play::story::party(player)? {
        if player.bridge.position(&who)?.is_some_and(|at| within(&boxes, at)) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Heeds a guard's warning: where the talk `talk` running now is one about a crime and the host stands on guarded ground, that
/// ground is kept out of from now on.
pub(crate) fn heed(player: &mut Player, talk: i64) -> Result<(), BridgeError> {
    let (Some(host), Some(level)) = (player.story.host().map(str::to_string), player.state.level.clone()) else { return Ok(()) };
    let Some(map) = player.travel.chart.maps.peek(&level).filter(|map| !map.guarded.is_empty()) else { return Ok(()) };
    let crime = player.bridge.query("DialogIsCrimeDialog", &[json!(talk), Value::Null])?;
    if crime.and_then(|a| a.get(1).and_then(Value::as_i64)) != Some(1) {
        return Ok(());
    }
    // (But for the goblins' with their leaders dead: whoever warns the party off there is fought, see `dialog::scenes::prey_on_guard`.)
    let prey = player.bridge.flag(crate::play::story::walkthrough::LEADERS_DEAD, crate::play::story::NULL_GUID)?;
    let grounds: Vec<(String, [f64; 6])> = map.guarded.iter().filter(|(name, _)| !(prey && name.starts_with("S_GOB_"))).cloned().collect();
    // (Each of the party may be the one caught.)
    for who in crate::play::story::party(player)?.into_iter().chain([host]) {
        let Some(at) = player.bridge.position(&who)? else { continue };
        for name in player.story.explore.warned.note(&level, at, &grounds) {
            log_info!(LOG, "warned off {name}, guarded ground: kept out of from now on");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_helm_is_no_ground_to_explore_and_the_rooms_beside_it_are() {
        let helm: Vec<[f64; 6]> = OFF_LIMITS.iter().filter(|(level, _, _)| *level == "TUT_Avernus_C").map(|(_, boxed, _)| *boxed).collect();
        assert!(within(&helm, [-86.0, 18.0, -390.0]) && within(&helm, [-82.4, 18.1, -389.0]), "its floor and its console");
        assert!(!within(&helm, [-10.0, 19.0, -390.0]) && !within(&helm, [-32.0, 18.0, -353.0]), "the way to its door and the chamber of the pods");
        assert!(super::super::super::walkthrough::MAIN_LINE.iter().any(|o| o.name == HELM), "it opens again");
    }

    #[test]
    fn an_errand_out_of_its_turn_lifts_no_bar() {
        let line = &super::super::super::walkthrough::MAIN_LINE;
        let at = |name: &str| line.iter().find(|o| o.name == name).unwrap();
        assert!(!counts(at("spring the blights' ambush by Oliver's house")), "a side matter of the round");
        assert!(counts(at("wake the Gauntlet's disc with a gem")) && counts(at(STORM)));
        assert!(bars().any(|until| until == "pick the gate in the Foundry's fence"), "a lock held shut is a bar as well");
        for until in bars() {
            assert!(counts(at(until)), "{until}: its own bar is lifted as it comes");
        }
    }

    #[test]
    fn guarded_ground_is_kept_out_of_once_warned_off() {
        let barn = ("barn".to_string(), [56.0, 104.0, -149.0, -101.0, 40.0, 48.0]);
        let roof = ("roof".to_string(), [-33.0, 46.0, 177.0, 239.0, 73.0, 83.0]);
        let all = [barn, roof];
        let mut warned = Warned::default();
        assert!(warned.note("A", [0.0, 44.0, 0.0], &all).is_empty(), "a warning in the open closes nothing");
        assert_eq!(warned.note("A", [76.0, 44.0, -110.0], &all), ["barn"]);
        assert!(warned.note("A", [76.0, 44.0, -110.0], &all).is_empty(), "noted once");
        assert_eq!(warned.boxes("A").count(), 1);
        assert_eq!(warned.boxes("B").count(), 0, "another level's ground is its own");
    }
}
