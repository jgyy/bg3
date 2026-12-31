//! Walking past watchers: where each one stands and looks, what it sees, and which spots of the ground are lit (a
//! walker who hides is seen in the light, not in the dark).

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{LIT_NEAR, SAME_FLOOR};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::map::grid::Grid;
use crate::play::story::walkthrough::Goal;
use crate::play::Player;
use crate::{log_info, logging::Logger};

/// The logger of the watched grounds.
static LOG: Logger = Logger::new("bg3bot.chart");

/// How far a watcher sees one who hides, in metres.
const SIGHT: f64 = 13.0;
/// How far to either side of where it looks a watcher sees, in degrees.
const SIGHT_SIDE: f64 = 70.0;
/// How near a watcher anyone is seen, whichever way it looks.
const SIGHT_NEAR: f64 = 4.0;
/// How far a watcher walks on before the one who hides has taken its next step.
const WATCHER_STRIDE: f64 = 3.0;
/// What the game calls a spot where nothing hides who stands there.
const CLEAR: &str = "Clear";
/// How far around the two ends of a walk past watchers the ground is asked about its light, in metres.
const LIT_MARGIN: f64 = 12.0;
/// The most metres either way the ground is asked about its light.
const LIT_SPAN: usize = 90;

/// One who watches: where it stands and which way it looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Watcher {
    /// where it stands
    pub at: Pos,
    /// which way it looks, in degrees about the height's axis (0: towards lesser norths; 90: towards lesser easts)
    pub yaw: f64,
}

impl Watcher {
    /// Whether the watcher sees a spot from where it stands, or from where it will stand a stride on: within its
    /// sight and to no more than seventy degrees of where it looks with nothing of the map in between, or right by
    /// it whichever way it looks.
    pub fn sees(&self, grid: &Grid, spot: Pos) -> bool {
        let ahead = [-self.yaw.to_radians().sin(), -self.yaw.to_radians().cos()];
        [0.0, WATCHER_STRIDE].iter().any(|stride| {
            let eye = [self.at[0] + ahead[0] * stride, self.at[1], self.at[2] + ahead[1] * stride];
            let (dx, dz) = (spot[0] - eye[0], spot[2] - eye[2]);
            let d = (dx * dx + dz * dz).sqrt();
            if (spot[1] - eye[1]).abs() > SAME_FLOOR || d > SIGHT {
                return false;
            }
            if d <= SIGHT_NEAR {
                return true;
            }
            let in_view = (dx * ahead[0] + dz * ahead[1]) / d >= SIGHT_SIDE.to_radians().cos();
            in_view && grid.nearest(eye, 2.0).zip(grid.nearest(spot, 2.0)).is_none_or(|(a, b)| grid.clear(a, b))
        })
    }
}

/// The things and marks of the level's files within `reach` metres of `at` on its floor (their GUIDs), the nearest first, `most` of them at the most: what the game is asked about to learn of
/// a spot nobody stands on.
pub(crate) fn things_by(player: &Player, at: Pos, reach: f64, most: usize) -> Vec<String> {
    let Some(map) = player.travel.chart.maps.peek(&player.travel.chart.fixtures.level) else { return Vec::new() };
    let mut about: Vec<(f64, &String)> = map
        .spots
        .iter()
        .map(|(thing, spot)| (flat_distance(*spot, at), spot, thing))
        .filter(|(d, spot, _)| *d <= reach && (spot[1] - at[1]).abs() < SAME_FLOOR)
        .map(|(d, _, thing)| (d, thing))
        .collect();
    about.sort_by(|a, b| a.0.total_cmp(&b.0));
    about.into_iter().take(most).map(|(_, thing)| thing.clone()).collect()
}

/// Whether a step from `from` to `to` is watched: a watcher sees its end or its middle, or stands within `berth` metres of
/// one of them with nothing of the map in between.
pub(super) fn watched(watchers: &[Watcher], grid: &Grid, from: Pos, to: Pos, berth: f64) -> bool {
    let halfway = [(from[0] + to[0]) / 2.0, to[1], (from[2] + to[2]) / 2.0];
    let in_sight = |at: Pos, p: Pos| grid.nearest(at, 2.0).zip(grid.nearest(p, 2.0)).is_none_or(|(a, b)| grid.clear(a, b));
    watchers.iter().any(|w| [to, halfway].iter().any(|p| w.sees(grid, *p) || (flat_distance(w.at, *p) <= berth && in_sight(w.at, *p))))
}

/// Whether one who hides steps out of the dark into the light between `from` and `to`, `lit` being the lit spots about: only there does it matter who looks. (In the dark a shadow of the
/// Soft-Step trial passed a metre from Astarion and saw nothing, who had stood for minutes before a button in the dark until no shadow was within 14 m of it, 2026-12-27; and one in the
/// light already is no better off standing.)
pub(super) fn into_the_light(lit: &[Pos], from: Pos, to: Pos) -> bool {
    let bright = |p: Pos| lit.iter().any(|s| flat_distance(*s, p) <= LIT_NEAR);
    let along = |k: u32| std::array::from_fn(|i| from[i] + (to[i] - from[i]) * f64::from(k) / 8.0);
    !bright(from) && (1..=8).any(|k| bright(along(k)))
}

/// The lit spots of the ground between two positions, a metre apart, at the first one's height (the game tells of
/// each spot how well it hides who stands there: in the clear, nothing does).
pub(super) fn lit(player: &Player, from: Pos, to: Pos) -> Result<Vec<Pos>, BridgeError> {
    let (west, east) = (from[0].min(to[0]) - LIT_MARGIN, from[0].max(to[0]) + LIT_MARGIN);
    let (south, north) = (from[2].min(to[2]) - LIT_MARGIN, from[2].max(to[2]) + LIT_MARGIN);
    let (wide, deep) = (((east - west).ceil() as usize).min(LIT_SPAN), ((north - south).ceil() as usize).min(LIT_SPAN));
    let spots: Vec<Pos> = (0..wide).flat_map(|i| (0..deep).map(move |j| [west + i as f64 + 0.25, from[1], south + j as f64 + 0.25])).collect();
    let mut out = Vec::new();
    let asks: Vec<Value> = spots.iter().map(|p| json!({ "query": "GetObscuredStateAtPosition", "args": [p[0], p[1], p[2], null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    for (spot, answer) in spots.iter().zip(&answers) {
        if answer.pointer("/args/3").and_then(Value::as_str) == Some(CLEAR) {
            out.push(*spot);
        }
    }
    Ok(out)
}

/// How many of a band that watches fell for each one left before it is crept past no more.
const BEATEN: usize = 4;

/// Where each of `names` stands and looks now (those the game does not place are left out, and the dead). Nobody, once a band is beaten but for one or so: with five of the jungle's six
/// dinosaurs struck down and the last at 35 hit points Astarion crept on for two minutes, past where the dead looked (2026-12-31).
pub fn watchers(player: &Player, names: &[&str]) -> Result<Vec<Watcher>, BridgeError> {
    let mut out = Vec::new();
    let asks: Vec<Value> = names.iter().map(|name| json!({ "query": "IsDead", "args": [name, null] })).collect();
    let fell: Vec<bool> = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)?.iter().map(|a| a.pointer("/args/1").and_then(Value::as_i64) == Some(1)).collect() };
    let dead = fell.iter().filter(|fell| **fell).count();
    if beaten(names.len(), dead) {
        return Ok(out);
    }
    for (name, _) in names.iter().zip(&fell).filter(|(_, fell)| !**fell) {
        let turned = player.bridge.query("GetRotation", &[json!(name), serde_json::Value::Null, serde_json::Value::Null, serde_json::Value::Null])?;
        if let (Some(at), Some(yaw)) = (player.bridge.position(name)?, turned.and_then(|a| a.get(2).and_then(serde_json::Value::as_f64))) {
            out.push(Watcher { at, yaw });
        }
    }
    Ok(out)
}

/// Whether of a band of `all` with `dead` fallen no more than one in [`BEATEN`] and one is left.
fn beaten(all: usize, dead: usize) -> bool {
    dead > 0 && (all - dead.min(all)) * BEATEN <= dead
}

/// The ground guards watch who jail or fight whoever steps on it, until the story lets the party through: the level, the box
/// (east and west, north and south, low and high, in metres: the triggers of the story's checkpoint), and the global flag that
/// lifts it; and the guard whose death lifts it too, and whom an objective of the walkthrough's own goes in to fight.
const WATCHED: [(&str, [f64; 6], &str, Option<&str>); 4] = [
    // (The South Span checkpoint.)
    ("BGO_Main_A", [-22.0, 27.0, 27.0, 62.0, 41.0, 66.0], crate::play::story::walkthrough::SOUTH_PASSED, None),
    // (The yard behind the circus's gate.)
    ("BGO_Main_A", [-32.0, -25.0, -81.0, -71.0, 46.0, 51.0], crate::play::story::walkthrough::CIRCUS_ENTERED, None),
    // (Below the stairs of the Counting House, and before its vaults: its guards draw on who has no pass, 2026-12-16.)
    ("CTY_Main_A", [-126.0, -78.0, -196.6, -160.0, -5.0, 10.5], crate::play::story::walkthrough::BANK_STAIRS, Some(BANK_GUARD)),
    ("CTY_Main_A", [-111.7, -84.6, -180.8, -163.0, -5.0, 10.5], crate::play::story::walkthrough::BANK_VAULTS, Some(BANK_GUARD)),
];
/// The guard before the Counting House's vaults.
const BANK_GUARD: &str = crate::play::story::walkthrough::BANK_GUARDS[1];
/// The guarded ground no way leads over before the story lets the party through, by its trigger's name in the level's files, the flag that lifts it and the guard whose death does: the alley
/// before the Undercellar, which the map takes for the short way from Peartree's house (warned off twice, the party walked on through, and the Guild's six drew on it, 2026-12-29), and the
/// Counting House's back rooms, which nothing lifts: come in by them to its head clerk, who is spoken to over her counter, the party had to talk itself out of them three times over that day.
const GUARDED: [(&str, Option<&str>, &str); 4] = [
    ("S_LOW_UndercellarEntrance_TrespassTrigger", Some("LOW_Tusgront_State_AllowedInAlley_5ec37ccb-b681-4ee4-ab1f-a1adce3dfd0e"), "S_LOW_Tusgront_09c051f5-cc01-495d-a290-ab2f5e7479d1"),
    ("S_LOW_CountingHouse_ClerkTrespassTrigger", None, HEAD_CLERK),
    ("S_LOW_CountingHouse_UpperOffice_TrespassTrigger", None, HEAD_CLERK),
    ("S_LOW_CountingHouse_DocksTrespass_Trigger", None, HEAD_CLERK),
];
/// The head clerk of the Counting House.
const HEAD_CLERK: &str = "S_LOW_CountingHouse_HeadClerk_14f97819-1e07-4758-9ca8-d7802c610c43";
/// How near the edge of guarded ground one who stands on it is spoken to from outside, in metres.
const OVER_THE_COUNTER: f64 = 2.5;

/// The guarded grounds of `level` that no way leads over now: those of [`GUARDED`], and those the party was warned off; none that the current objective's own thing stands in.
fn warned_off(player: &mut Player, level: &str) -> Result<Vec<[f64; 6]>, BridgeError> {
    let mut grounds: Vec<[f64; 6]> = player.story.explore.warned.boxes(level).collect();
    for (name, until, guard) in GUARDED {
        let named = player.travel.chart.maps.peek(level).and_then(|map| map.guarded.iter().find(|(of, _)| of == name).map(|(_, ground)| *ground));
        let Some(ground) = named else { continue };
        let lifted = until.map_or(Ok(false), |until| player.bridge.flag(until, crate::play::story::NULL_GUID))?;
        if lifted || player.bridge.is("IsDead", guard)? {
            grounds.retain(|other| *other != ground);
        } else if !grounds.contains(&ground) {
            grounds.push(ground);
        }
    }
    if grounds.is_empty() {
        return Ok(grounds);
    }
    let goal = player.story.current().map(|o| &o.goal);
    let talk = goal.is_some_and(|goal| matches!(goal, Goal::Talk(_)));
    let goal = goal.and_then(crate::play::story::target);
    let goal = goal.map(|thing| player.bridge.position(thing)).transpose()?.flatten();
    let from_outside = |g: &[f64; 6], at: Pos| talk && [at[0] - g[0], g[1] - at[0], at[2] - g[2], g[3] - at[2]].into_iter().any(|side| side <= OVER_THE_COUNTER);
    grounds.retain(|ground| !goal.is_some_and(|at| crate::play::story::explore::within(&[*ground], at) && !from_outside(ground, at)));
    Ok(grounds)
}

/// How often the flags that lift it are asked for.
const WATCHED_EVERY: Duration = Duration::from_secs(2);
/// How far apart the spots that keep the ways off it lie, in metres (each keeps a metre and a half about it clear).
const WATCHED_STEP: f64 = 2.0;

/// Learns which of the grounds in [`WATCHED`] are watched still in `level`.
pub(super) fn learn_watched(player: &mut Player, level: &str) -> Result<(), BridgeError> {
    if player.travel.chart.watched.0.is_some_and(|t| t.elapsed() < WATCHED_EVERY) {
        return Ok(());
    }
    let mut watched = Vec::new();
    for (of, ground, until, guard) in &WATCHED {
        if *of != level || player.bridge.flag(until, crate::play::story::NULL_GUID)? {
            continue;
        }
        let met = |guard: &str| player.story.current().is_some_and(|o| matches!(o.goal, Goal::Attack(foe) if foe == guard));
        if match guard {
            Some(guard) => !met(guard) && !player.bridge.is("IsDead", guard)?,
            None => true,
        } {
            watched.push(*ground);
        }
    }
    watched.extend(warned_off(player, level)?);
    // (Each of the party is let out of one, not the host alone: warned off the upper rooms of the Baldur's Mouth, the host stood out of them and called two of the others, who found no way over
    // the ground they stood on, for half a minute, till the map brought the party together, 2026-12-31.)
    let mut inside: Vec<(String, Pos, Instant)> = Vec::new();
    if !watched.is_empty() {
        for member in crate::play::story::party(player)? {
            let Some(at) = player.bridge.position(&member)?.filter(|at| watched.iter().any(|ground| crate::play::story::explore::within(&[*ground], *at))) else { continue };
            let since = player.travel.chart.watched.2.iter().find(|(who, ..)| *who == member).map_or_else(Instant::now, |(.., since)| *since);
            inside.push((member, at, since));
        }
    }
    if player.travel.chart.watched.1 != watched {
        log_info!(LOG, "{level}: {} grounds are watched by guards who would jail the party: every way keeps off them", watched.len());
        player.travel.chart.way = None;
    }
    if !inside.is_empty() {
        player.travel.chart.way = None;
    }
    player.travel.chart.watched = (Some(Instant::now()), watched, inside);
    Ok(())
}

/// How much farther than to the nearest side of a watched ground it is let be about the party that stands in it, in metres, and how much that grows with each second it stays there (the
/// nearest side may be a wall's).
const LETS_OUT: (f64, f64) = (2.5, 2.0);

/// How far about `at` the watched `ground` that holds it is let be, `stayed` seconds after the party was found there: as far as to its nearest side, for it to get out by.
fn let_out(ground: &[f64; 6], at: Pos, stayed: f64) -> f64 {
    let [west, east, south, north, ..] = *ground;
    (at[0] - west).min(east - at[0]).min(at[2] - south).min(north - at[2]).max(0.0) + LETS_OUT.0 + LETS_OUT.1 * stayed
}

/// The grounds guards watch: when they were last asked for, their boxes, and who of the party stands in them, where and since when.
pub(super) type Watched = (Option<Instant>, Vec<[f64; 6]>, Vec<(String, Pos, Instant)>);

/// The spots that keep a way off the grounds guards watch, on every floor of theirs (but for the party's way out of one it stands in).
pub(super) fn watched_spots<'a>(watched: &'a Watched, grid: &'a Grid) -> impl Iterator<Item = Pos> + 'a {
    let steps = |from: f64, to: f64| (0..((to - from) / WATCHED_STEP).ceil() as i32).map(move |k| from + WATCHED_STEP * (f64::from(k) + 0.5));
    watched.1.iter().flat_map(move |ground| {
        let [west, east, south, north, low, high] = *ground;
        let within = |at: &Pos| crate::play::story::explore::within(&[*ground], *at);
        let free: Vec<(Pos, f64)> = watched.2.iter().filter(|(_, at, _)| within(at)).map(|(_, at, since)| (*at, let_out(ground, *at, since.elapsed().as_secs_f64()))).collect();
        steps(west, east)
            .flat_map(move |x| steps(south, north).map(move |z| (x, z)))
            .filter(move |(x, z)| grid.guards(ground, *x, *z))
            .flat_map(move |(x, z)| {
                let (e, n) = crate::map::grid::place_of(x, z);
                grid.floors(e, n).iter().map(move |&h| [x, f64::from(h), z]).filter(move |p| p[1] >= low && p[1] <= high)
            })
            .filter(move |spot| free.iter().all(|(at, wide)| flat_distance(*spot, *at) > *wide))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_band_beaten_but_for_one_is_crept_past_no_more() {
        assert!(beaten(6, 5) && beaten(6, 6) && beaten(1, 1), "one of six dinosaurs left, or none");
        assert!(!beaten(6, 4) && !beaten(6, 0) && !beaten(0, 0), "two of them left, or the trial's shadows, whom nobody strikes");
    }

    #[test]
    fn only_the_step_out_of_the_dark_is_looked_at() {
        let lit = [[4.0, 0.0, 0.0], [5.0, 0.0, 0.0], [6.0, 0.0, 0.0]];
        assert!(into_the_light(&lit, [0.0, 0.0, 0.0], [6.0, 0.0, 0.0]), "from the dark into the light");
        assert!(!into_the_light(&lit, [0.0, 0.0, 0.0], [2.0, 0.0, 0.0]), "in the dark all along");
        assert!(!into_the_light(&lit, [5.0, 0.0, 0.0], [0.0, 0.0, 0.0]), "out of the light at once");
    }

    #[test]
    fn who_stands_in_watched_ground_is_let_out_by_its_nearest_side() {
        let ground = [0.0, 20.0, 0.0, 40.0, 0.0, 5.0];
        assert!((let_out(&ground, [4.0, 1.0, 20.0], 0.0) - 6.5).abs() < 0.01, "four metres to the west side and a little over");
        assert!((let_out(&ground, [4.0, 1.0, 20.0], 5.0) - 16.5).abs() < 0.01, "farther each second it stays, for a wall there");
    }
}
