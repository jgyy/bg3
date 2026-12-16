//! The Iron Throne's rescue (Act3i_IRN_IronThrone.txt): a prison under the sea that comes down eight rounds after the first of the party
//! steps off its dock, with thirteen of the Gondians' kin and a duke in cells at the ends of three long tunnels. Each of the four takes a
//! wing (the swiftest the farthest), works its cells' levers, and is back aboard the submersible before the last round: whoever is not
//! when it comes down dies there. The freed run to the dock by themselves; the duke follows whoever let him out.
//!
//! (Fought as any other fight the party would stand by the ladder striking at the guards until the sea came in.)

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::super::{can_cast, cast, closing, Closing, Deed, Doing, Turn, LEAST_WALK, MAX_WALKS, QUIET_TIME};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{story, Player, Step};

use super::super::LOG;

/// The level the Throne is.
pub(in crate::play::combat) const LEVEL: &str = "IRN_Main_A";
/// How many rounds it stands, by the rules' word for how hard scripted fights are (the story's own table).
const ROUNDS: [(&str, i64); 3] = [("EASY", 8), ("MEDIUM", 6), ("HARD", 5)];
/// The rule that word is of.
const RULE: &str = "SCRIPTED_COMBAT_MECHANICS_cac2d8bd-c197-4a84-9df1-f86f54ad4521";
/// Set as the last round but one begins.
const LAST_ROUNDS: &str = "IRN_IronThrone_State_EnteredFinalTurns_4cb05568-302e-47f0-937a-128eef73c38b";
/// The wheel of the submersible: used, it leaves, and the Throne comes down.
const WHEEL: &str = "S_IRN_SubmersibleWheel_a98df4a1-6ea9-4e56-9630-46931647f971";
/// The duke, who walks with the party once he is let out.
const DUKE: &str = "S_GLO_Ravengard_f6620372-ebd0-4511-a39d-8c2d4ad03f03";
/// One who runs from the hub to the dock at the first alarm.
const FIRST_OUT: &str = "S_GLO_IronThrone_EscapingHostage_614ceeec-24a5-4491-98b3-a83ab235f158";
/// Set on each of the freed who has got to the submersible.
const REACHED: &str = "IRN_IronThrone_State_IndividualPrisonerReachedSubmersible_7b066fa3-0aa3-44f0-86a3-40b38df48774";
/// What holds one to a torture bed until a hand helps them up.
const TIED: &str = "IRN_IRONTHRONE_TIEDTOTORTUREBED";
/// How high above the sea's floor the submersible's deck lies (the dock below it is at 45).
const ABOARD: f64 = 55.0;
/// How near a lever is worked from, in metres.
const AT_HAND: f64 = 2.5;
/// How many rounds are kept in hand on the way back.
const SPARE: i64 = 1;
/// The metres one covers in a round, dashing.
const A_ROUND: f64 = 16.0;
/// How long after a lever was worked its door is given to open (a second pull would shut it again).
const OPENS: Duration = Duration::from_secs(12);

/// How a cell is opened.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    /// by this lever, which opens this door
    Lever(&'static str, &'static str),
    /// by a hand to this one, tied to a bed
    Hand(&'static str),
}

/// A cell of the Throne.
#[derive(Debug, Clone, Copy)]
struct Cell {
    /// which of the four wings it is in, the one to send the swiftest to first
    wing: usize,
    /// who is in it, for the log
    of: &'static str,
    /// how it is opened
    way: Way,
    /// who they are
    inmates: &'static [&'static str],
}

/// The cells, wing by wing: west (48 m from the ladder), east (the duke's), south, and the hub by the ladder.
const CELLS: [Cell; 8] = [
    Cell {
        wing: 0,
        of: "the first three of the west wing",
        way: Way::Lever("S_IRN_PrisonerGroup1_Lever_e2cbb1ea-7f8e-467a-9736-ce5f5b696299", "S_IRN_PrisonerGroup1_Door_7b424243-b943-45d5-a985-af95d97ea702"),
        inmates: &[
            "S_GLO_IronThrone_Group1_Prisoner1_18991627-0e38-44d0-a8ac-31e1105d5392",
            "S_GLO_IronThrone_Group1_Prisoner2_ced0a558-b5ed-4493-a499-1890ec48fbfb",
            "S_GLO_IronThrone_Group1_Prisoner3_c8b6ebf5-e505-4dbd-bd85-dbf82684cbfb",
        ],
    },
    Cell {
        wing: 0,
        of: "the other three of the west wing",
        way: Way::Lever("S_IRN_PrisonerGroup2_Lever_bec95432-e2c4-4b26-85d2-c0bc0bacfde5", "S_IRN_PrisonerGroup2_Door_d0d51fc2-5d0c-49ad-be9e-6530c8dc8080"),
        inmates: &[
            "S_GLO_IronThrone_Group2_Prisoner1_aede3e82-f02b-4d6c-a92f-e9418b1b0e37",
            "S_GLO_IronThrone_Group2_Prisoner2_ec0de12d-4a2f-4683-bb11-91473ec3577c",
            "S_GLO_IronThrone_Group2_Prisoner3_d4f52268-f641-406e-b725-0ebf31193693",
        ],
    },
    Cell {
        wing: 1,
        of: "Duke Ravengard",
        way: Way::Lever("S_IRN_PrisonerGroup10_Lever_22374072-7f93-412c-aecb-c621c37a9a1d", "S_IRN_PrisonerGroup10_Door_78bac0e7-31fc-4366-940f-dc3b4675f289"),
        inmates: &[DUKE],
    },
    Cell {
        wing: 1,
        of: "the two of the east wing",
        way: Way::Lever("S_IRN_PrisonerGroup3_Lever_6ba0cbe2-09e7-4e24-9036-c97ae91f2722", "S_IRN_PrisonerGroup3_Door_7821bfb8-a284-4831-b7e6-608862c7f284"),
        inmates: &["S_GLO_IronThrone_Group3_Prisoner1_bbf324dd-8840-4d7d-a097-1937016ae4b8", "S_GLO_IronThrone_Group3_Prisoner2_926d2515-b22a-4b51-8737-42a6c1ebd4f4"],
    },
    Cell {
        wing: 2,
        of: "the one in the south laboratory",
        way: Way::Lever("S_IRN_PrisonerGroup5_Lever_f9b5a10b-8b21-4b56-9f20-3c14df80c1d2", "S_IRN_PrisonerGroup5_Door_2c2544a4-4e04-4d17-a355-06364b21b1f0"),
        inmates: &["S_GLO_IronThrone_Group5_Prisoner1_08ed18ea-c679-4845-93ab-a88fe73a2e55"],
    },
    Cell {
        wing: 2,
        of: "the one tied to a bed in the south",
        way: Way::Hand("S_GLO_IronThrone_Group4_Prisoner1_a1831c84-e443-4ba9-95b2-49758d576bf5"),
        inmates: &["S_GLO_IronThrone_Group4_Prisoner1_a1831c84-e443-4ba9-95b2-49758d576bf5"],
    },
    Cell {
        wing: 3,
        of: "the one in the torture room",
        way: Way::Lever("S_IRN_TortureRoom_Lever_43ca0f6b-e3ea-4c8b-ac68-479a7f6490c4", "S_IRN_TortureRoom_Door_0dfdc805-25d4-45b5-b3bc-491b228c37b9"),
        inmates: &["S_GLO_IronThrone_Group6_Prisoner1_5377cb38-731d-4582-9396-98529856cdbf"],
    },
    Cell {
        wing: 3,
        of: "the one in the cell by the hub",
        way: Way::Lever("S_IRN_PrisonerGroup7_Lever_4192a7e4-7f33-4ffd-9f86-b5aac73c2a6b", "S_IRN_PrisonerGroup7_Door_46e6577c-5b5b-4e42-b13f-5f56037d2f51"),
        inmates: &["S_GLO_IronThrone_Group7_Prisoner1_06d864d4-924a-4595-8155-d96df5b5f97e"],
    },
];

impl Cell {
    /// What is walked up to: the lever, or the one tied down.
    fn at(&self) -> &'static str {
        match self.way {
            Way::Lever(lever, _) => lever,
            Way::Hand(who) => who,
        }
    }
}

/// What the rescue remembers.
#[derive(Debug, Clone, Default)]
pub(in crate::play::combat) struct Rescue {
    /// who takes which wing
    wings: BTreeMap<String, usize>,
    /// the levers worked, and when
    pulled: BTreeMap<&'static str, Instant>,
    /// how many rounds the Throne stands, once asked
    rounds: Option<i64>,
}

/// How many rounds `metres` of way take, dashing.
fn rounds_for(metres: f64) -> i64 {
    (metres / A_ROUND).ceil() as i64
}

/// Whether a cell `there` metres off, from which it is `back` metres to the submersible, can be opened by one with `left` rounds to go
/// (this one counted) who is then back aboard in time.
fn in_time(there: f64, back: f64, left: i64) -> bool {
    rounds_for(there + back) + SPARE <= left
}

/// Whether `cell` is open (or beyond opening: its captive dead).
fn open(player: &Player, cell: &Cell) -> Result<bool, BridgeError> {
    Ok(match cell.way {
        Way::Lever(_, door) => player.bridge.is("IsOpened", door)? || player.bridge.is("IsDestroyed", door)?,
        Way::Hand(who) => !player.bridge.has_status(who, TIED)? || player.bridge.is("IsDead", who)?,
    })
}

/// The wing `who` takes: the party is told off to them once, the swiftest to the farthest.
fn wing(player: &mut Player, who: &str) -> Result<Option<usize>, BridgeError> {
    if player.combat.rescue.wings.is_empty() {
        let mut swift: Vec<(f64, String)> = Vec::new();
        for member in story::party(player)? {
            swift.push((player.bridge.resource(&member, "Movement", 0)?.unwrap_or(0.0), member));
        }
        swift.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (wing, (metres, member)) in swift.into_iter().enumerate() {
            log_info!(LOG, "{member} ({metres:.0} m a turn) takes the Throne's {} wing", ["west", "east", "south", "middle"].get(wing).unwrap_or(&"no"));
            player.combat.rescue.wings.insert(member, wing);
        }
    }
    Ok(player.combat.rescue.wings.iter().find(|(member, _)| same(member, who)).map(|(_, wing)| *wing))
}

/// How many rounds are left to the Throne, this one counted.
fn left(player: &mut Player) -> Result<i64, BridgeError> {
    if player.combat.rescue.rounds.is_none() {
        let mut stands = ROUNDS[2].1;
        for (word, rounds) in ROUNDS {
            let set = player.bridge.query("CheckRulesetModifierString", &[json!(RULE), json!(word), Value::Null])?;
            if set.and_then(|a| a.get(2).and_then(Value::as_i64)) == Some(1) {
                stands = rounds;
            }
        }
        log_info!(LOG, "the Iron Throne stands for {stands} rounds");
        player.combat.rescue.rounds = Some(stands);
    }
    let stands = player.combat.rescue.rounds.unwrap_or(ROUNDS[2].1);
    Ok(stands - player.state.round.max(1) + 1)
}

/// The cell `who`, of the wing `mine`, at `here`, goes to next: the nearest shut one of its own, else one of a wing whose walker has fallen; none
/// where it would not be back in time.
fn next(player: &mut Player, who: &str, mine: usize, here: Pos, wheel: Pos, left: i64) -> Result<Option<(Cell, Pos, f64)>, BridgeError> {
    let mut fallen = Vec::new();
    for (member, wing) in player.combat.rescue.wings.clone() {
        if player.bridge.hitpoints(&member)?.unwrap_or(0) == 0 {
            fallen.push(wing);
        }
    }
    let mut best: Option<(bool, f64, Cell, Pos)> = None;
    for cell in CELLS {
        if (cell.wing != mine && !fallen.contains(&cell.wing)) || player.combat.rescue.pulled.get(cell.at()).is_some_and(|t| t.elapsed() < OPENS) || open(player, &cell)? {
            continue;
        }
        let Some(at) = player.bridge.position(cell.at())? else { continue };
        let Some(there) = story::chart::walk_length(player, who, here, at)? else { continue };
        let back = story::chart::walk_length(player, who, at, wheel)?.unwrap_or_else(|| flat_distance(at, wheel) * 1.3);
        if !in_time(there, back, left) {
            log_info!(LOG, "{who}: {} cannot be let out and be back in time ({there:.0} m there, {back:.0} m back, {left} rounds)", cell.of);
            continue;
        }
        let other = cell.wing != mine;
        if best.as_ref().is_none_or(|(o, d, ..)| (other, there) < (*o, *d)) {
            best = Some((other, there, cell, at));
        }
    }
    Ok(best.map(|(_, there, cell, at)| (cell, at, there)))
}

/// Takes `who` on towards `to` (`what`), `far` metres by the map's way: the dash first, where `hurry` has it, then the turn's walk along that way, up and
/// down its ladders. The step taken; None where the turn has no walk left.
#[allow(clippy::too_many_arguments)]
fn go(player: &mut Player, who: &str, t: &mut Turn, what: &str, to: Pos, far: f64, movement: f64, hurry: bool) -> Result<Option<Step>, BridgeError> {
    if hurry && !t.dashed && far > movement {
        if let Some(cost) = can_cast(player, who, t, "Shout_Dash", 0.0)? {
            (t.dashed, t.ran_on) = (true, true);
            log_info!(LOG, "{who} dashes, for {what}");
            cast(player, who, t, "Shout_Dash", &cost, who)?;
            return Ok(Some(Step::Acted("dashed".into())));
        }
    }
    let walk = movement - 0.2;
    if walk < LEAST_WALK || t.walks >= MAX_WALKS {
        return Ok(None);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    let ordered = match story::chart::climb_towards(player, who, to, walk)? {
        Some((ladder, up)) => story::chart::climb(player, who, &ladder, up, what)?,
        None => match story::chart::approach(player, who, to, walk)? {
            Some(at) if flat_distance(from, at) >= LEAST_WALK => story::travel::walk_to(player, who, at, "bg3bot_close_in")?,
            _ => false,
        },
    };
    if !ordered {
        // (A gap on the way, or nothing: jumped, whatever stands about.)
        t.freeing = true;
        let leapt = closing::leap_nearer(player, who, t, what, to, movement);
        t.freeing = false;
        return Ok(leapt?.then(|| Step::Acted(format!("over a gap, for {what}"))));
    }
    log_info!(LOG, "{who} makes for {what} ({far:.0} m to go)");
    t.walks += 1;
    t.closing = Some(Closing { since: Instant::now(), from, last: from, moved: Instant::now(), towards: what.to_string() });
    Ok(Some(Step::Acted(format!("made for {what}"))))
}

/// Whether everybody is aboard, and everybody let out is off the dock or dead: the wheel may be turned.
fn all_aboard(player: &mut Player) -> Result<bool, BridgeError> {
    for member in story::party(player)? {
        if player.bridge.position(&member)?.is_none_or(|at| at[1] < ABOARD) {
            return Ok(false);
        }
    }
    let mut free = vec![FIRST_OUT];
    for cell in CELLS {
        if open(player, &cell)? {
            free.extend(cell.inmates);
        }
    }
    for one in free.into_iter().filter(|one| *one != DUKE) {
        if !player.bridge.flag(REACHED, one)? && !player.bridge.is("IsDead", one)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Plays `who`'s part in the Throne's rescue this turn. None where the rescue has nothing for it now (another level, its walk done): it fights from where
/// it stands.
pub(in crate::play::combat) fn rescue(player: &mut Player, who: &str, t: &mut Turn, movement: f64) -> Result<Option<Step>, BridgeError> {
    if player.state.level.as_deref() != Some(LEVEL) {
        return Ok(None);
    }
    let duke = same(who, DUKE);
    let mine = wing(player, who)?;
    if mine.is_none() && !duke {
        return Ok(None);
    }
    let (Some(here), Some(wheel)) = (player.bridge.position(who)?, player.bridge.position(WHEEL)?) else { return Ok(None) };
    let left = left(player)?;
    let late = player.bridge.flag(LAST_ROUNDS, story::NULL_GUID)?;
    let cell = match mine {
        Some(mine) if !late => next(player, who, mine, here, wheel, left)?,
        _ => None,
    };
    if let Some((cell, at, there)) = cell {
        if player.bridge.distance(who, cell.at())?.is_some_and(|d| d <= AT_HAND) {
            log_info!(LOG, "{who} lets {} out ({left} rounds left)", cell.of);
            player.combat.rescue.pulled.insert(cell.at(), Instant::now());
            match cell.way {
                Way::Lever(lever, _) => {
                    player.bridge.use_item(who, lever, "bg3bot_use")?;
                    t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: QUIET_TIME, charged: None, deed: Deed::Quiet, action: false, at: None });
                }
                Way::Hand(captive) => {
                    let cost = player.combat.costs.of("Target_Help");
                    cast(player, who, t, "Target_Help", &cost, captive)?;
                }
            }
            return Ok(Some(Step::Acted(format!("let {} out", cell.of))));
        }
        if let Some(step) = go(player, who, t, cell.of, at, there, movement, true)? {
            return Ok(Some(step));
        }
    } else if here[1] >= ABOARD {
        t.ready = Some(" (aboard)");
        if same(&story::host(player)?.unwrap_or_default(), who) && t.actions > 0 && all_aboard(player)? && !t.used.iter().any(|u| u == WHEEL) {
            log_info!(LOG, "everybody is aboard: {who} turns the wheel");
            t.used.push(WHEEL.to_string());
            t.ready = None;
            player.bridge.use_item(who, WHEEL, "bg3bot_use")?;
            t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: QUIET_TIME, charged: None, deed: Deed::Quiet, action: false, at: None });
            return Ok(Some(Step::Acted("turned the submersible's wheel".into())));
        }
        return Ok(None);
    } else {
        // (Nothing left to open: home. Those with rounds in hand strike at what stands in reach on the way.)
        let far = story::chart::walk_length(player, who, here, wheel)?.unwrap_or_else(|| flat_distance(here, wheel) * 1.3);
        let hurry = late || duke || rounds_for(far * 2.0) + SPARE >= left;
        if let Some(step) = go(player, who, t, "the submersible", wheel, far, movement, hurry)? {
            return Ok(Some(step));
        }
    }
    // (The turn's walk is done: no other is made after it, at an enemy or over a gap.)
    (t.walks, t.no_leap) = (MAX_WALKS, true);
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_is_gone_to_only_where_there_is_time_to_be_back_aboard() {
        assert!(in_time(48.0, 70.0, 10), "eight rounds' way and one to spare");
        assert!(in_time(20.0, 65.0, 7));
        assert!(!in_time(48.0, 70.0, 7), "the sea would come in on the way back");
        assert!(in_time(5.0, 20.0, 3), "by the hub, near the end");
        assert!(!in_time(5.0, 20.0, 2));
    }

    #[test]
    fn every_wing_has_its_cells() {
        for wing in 0..4 {
            assert_eq!(CELLS.iter().filter(|c| c.wing == wing).count(), 2);
        }
        assert!(CELLS.iter().all(|c| c.at().len() > 36));
    }
}
