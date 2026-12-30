//! The Iron Throne's rescue (Act3i_IRN_IronThrone.txt): a prison under the sea that comes down eight rounds after the first of the party
//! steps off its dock, with thirteen of the Gondians' kin and a duke in cells at the ends of three long tunnels. Each of the four takes a
//! wing (the swiftest the farthest), works its cells' levers, and is back aboard the submersible before the last round: whoever is not
//! when it comes down dies there. The freed run to the dock by themselves; the duke follows whoever let him out.
//!
//! The way out is made as fast as the turn allows: the tadpole's flight over half as many metres as it is long, a githyanki's step
//! through the mists, a fighter's surge for a second dash. Who has nothing left to open fights for the freed until it is time to go:
//! of eight let out, five were struck down on the way while the party walked home past them (2026-12-16), and eight of the thirteen
//! have to live for the Gondians to stand by the party at the end.
//!
//! Where Wyll has broken his pact, Mizora comes for the duke the moment he is out of his cell's room (Act3i_OriginMoments_Wyll.txt): he is
//! made to kneel, and six spiderlings appear about him that burst for 3d6 of fire each, which no ward keeps off. He has some thirty hit
//! points, and nobody was with him (2026-12-22). So whoever can heal him and shield him from fire takes his wing, lets him out first and
//! sees him home, and he drinks a potion of invisibility before he sets out: the spiderlings strike at nobody but him, and at him only
//! where they see him; his dash does not end it.
//!
//! (Fought as any other fight the party would stand by the ladder striking at the guards until the sea came in.)

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::super::kit::{SPEED, SPEEDY};
use super::super::tactics::{self, HEAL};
use super::super::{can_cast, cast, closing, Closing, Deed, Doing, Turn, LEAST_WALK, MAX_WALKS, QUIET_TIME, SURGE};
use super::reach;
use crate::bridge::osi::{flat_distance, guid, same, Pos};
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
/// The mind flayer of the Society of Brilliance, held there where he was met in the Underdark, and set where he is.
const OMELUUM: &str = "S_GLO_SocietyOfBrilliance_MindFlayer_1f9937ef-9207-4db6-a833-e4083d571f53";
/// See [`OMELUUM`].
const OMELUUM_THERE: &str = "IRN_IronThrone_State_OmeluumPresent_ea0d5354-ea67-4518-b885-df0105230f9f";
/// One who runs from the hub to the dock at the first alarm.
const FIRST_OUT: &str = "S_GLO_IronThrone_EscapingHostage_614ceeec-24a5-4491-98b3-a83ab235f158";
/// Set on each of the freed who has got to the submersible.
const REACHED: &str = "IRN_IronThrone_State_IndividualPrisonerReachedSubmersible_7b066fa3-0aa3-44f0-86a3-40b38df48774";
/// What holds one to a torture bed until a hand helps them up.
const TIED: &str = "IRN_IRONTHRONE_TIEDTOTORTUREBED";
/// How high above the sea's floor the submersible's deck lies (the dock below it is at 45).
const ABOARD: f64 = 55.0;
/// What lies above this height is the dock, or the submersible over it; the halls and the tunnels lie below.
const DOCK: f64 = 43.0;
/// The one ladder between the hall and the dock.
const LADDER: &str = "S_IRN_LobbyLadder_000_40c79f34-a39d-4495-9145-08a16cde2159";
/// How near a lever is worked from, in metres.
const AT_HAND: f64 = 2.5;
/// How many rounds are kept in hand on the way back.
const SPARE: i64 = 1;
/// The share of a dashing round's metres one gets on by along the map's way (the rest goes on corners and on those who stand in it).
const GETS_ON: f64 = 0.9;
/// How much farther one gets in a turn who has the tadpole's flight (half the metres a flight is long, less what corners take).
const FLIES: f64 = 1.6;
/// How far off what one makes for is flown to rather than walked to, in metres of way.
const WORTH_A_FLIGHT: f64 = 9.0;
/// How many rounds before the last that gets one home it goes, so that a net or a closed way does not keep it there.
const IN_HAND: i64 = 1;
/// The metres the slowest walk in a turn.
const SLOWEST: f64 = 9.0;
/// The lever by the hub hangs on the outer side of its cell's wall: gone to by the map, the way to it led into the cell and through the wall
/// (a jump the game refused each turn until the sea came in, 2026-12-16). Who works it stands before the wall.
const HUB_LEVER: (&str, Pos) = ("S_IRN_PrisonerGroup7_Lever_4192a7e4-7f33-4ffd-9f86-b5aac73c2a6b", [-15.3, 39.4, 57.2]);
/// The dashes there are: the one the boots of speed give, for a bonus action (never once used, 2026-12-25), a rogue's for the same (Astarion gave his action for the metres and struck nobody
/// that turn, till 2026-12-28), the party's, and the one the duke knows (he walked his sixty metres home without
/// it, and was cut down at the ladder).
pub(super) const DASHES: [&str; 4] = ["Shout_BootsOfSpeed", "Shout_Dash_CunningAction", "Shout_Dash", "Shout_Dash_NPC"];
/// The ward nobody strikes through as long as who bears it strikes nobody, and its mark.
pub(super) const WARD: (&str, &str) = ("Target_Sanctuary", "SANCTUARY");
/// How far the ward and the healing reach, in metres.
pub(super) const WARD_REACH: f64 = 17.0;
/// The share of his hit points below which the duke is healed on his way.
const DUKE_WORN: f64 = 0.5;
/// The wing the duke's cell is in.
const DUKES_WING: usize = 1;
/// The wing nobody is told off to: the first whose own cells are open, and who is back in time from there, takes it.
const ANYBODYS: usize = 4;
/// How many metres farther than another cell of its wing the duke's may lie to be opened first all the same: his way home is the longest.
const DUKE_FIRST: f64 = 12.0;
/// What halves the fire that bursts about the duke, and its mark (kept in mind by who cast it, at arm's length).
pub(super) const FIREPROOF: (&str, &str) = ("Target_ProtectionFromEnergy_Fire", "PROTECTION_FROM_ENERGY_FIRE");
/// How near the duke that is laid on him, in metres.
const ARMS_LENGTH: f64 = 1.5;
/// How far from the duke who sees him home may walk, in metres: its healing reaches him from there, the bursts about him do not reach it.
const BY_HIM: f64 = 9.0;
/// What hides the duke.
const HIDING: &str = "CONS_Potion_Invisible_A_809d5026-4896-4b3a-986e-95da58da77e2";
/// Set as Mizora has come for the duke: she comes once.
const MIZORA_CAME: &str = "IRN_Wyll_Event_MizoraAppearedToKillRavengard_3775e048-e7ec-48c2-a5cb-83acdd8c72dc";
/// How many rounds Mizora's word keeps the duke on his knees.
const KNEELS: i64 = 1;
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
const CELLS: [Cell; 10] = [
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
    // (Omeluum, where Blurg sent for him in the Underdark: tied to a bed as the other in the south, in the room south-west of the hub. He walks with whoever let him out, as the duke does.
    // "Save Omeluum" was done in no campaign: 2026-12-27.)
    Cell {
        wing: ANYBODYS,
        of: "nobody yet: the room of the mind flayer Omeluum",
        way: Way::Lever("S_IRN_OmeluumRoom_Lever_22db60cd-b212-4763-aaa9-fb833b5f63a9", "S_IRN_OmeluumRoom_Door_6835ebd2-276a-491d-b055-e9555bcefa39"),
        inmates: &[],
    },
    Cell { wing: ANYBODYS, of: "the mind flayer Omeluum", way: Way::Hand(OMELUUM), inmates: &[OMELUUM] },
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
    /// how many metres each walks in a turn
    paces: BTreeMap<String, f64>,
    /// the levers worked, and when
    pulled: BTreeMap<&'static str, Instant>,
    /// how many rounds the Throne stands, once asked
    rounds: Option<i64>,
    /// who has taken the wing nobody was told off to
    extra: Option<String>,
}

/// How many rounds `metres` of way take one who walks `pace` metres in a turn, dashing.
fn rounds_for(metres: f64, pace: f64) -> i64 {
    (metres / (2.0 * pace.max(SLOWEST) * GETS_ON)).ceil() as i64
}

/// Whether a cell `there` metres off, from which it is `back` metres to the submersible, can be opened by one with `left` rounds to go
/// (this one counted), walking `pace` metres in a turn, who is then back aboard in time.
fn in_time(there: f64, back: f64, left: i64, pace: f64) -> bool {
    rounds_for(there + back, pace) + SPARE <= left
}

/// Whether one `far` metres from the submersible, walking `pace` metres in a turn, goes home now, with `left` rounds to go.
fn time_to_go(far: f64, left: i64, pace: f64) -> bool {
    rounds_for(far, pace) + SPARE + IN_HAND >= left
}

/// How many metres `who` walks in a turn, as told when the wings were.
fn pace(player: &Player, who: &str) -> f64 {
    player.combat.rescue.paces.iter().find(|(member, _)| same(member, who)).map_or(SLOWEST, |(_, metres)| *metres)
}

/// Whether `cell` is open (or beyond opening: its captive dead).
fn open(player: &Player, cell: &Cell) -> Result<bool, BridgeError> {
    Ok(match cell.way {
        Way::Lever(_, door) => player.bridge.is("IsOpened", door)? || player.bridge.is("IsDestroyed", door)?,
        Way::Hand(who) => !player.bridge.has_status(who, TIED)? || player.bridge.is("IsDead", who)?,
    })
}

/// Who takes which wing of `swift` (the party, the swiftest first): each the next, but `guard`, who can keep the duke alive, his.
fn told_off(mut swift: Vec<String>, guard: Option<&str>) -> Vec<String> {
    if let Some(at) = guard.and_then(|guard| swift.iter().position(|member| member == guard)) {
        let guard = swift.remove(at);
        swift.insert(DUKES_WING.min(swift.len()), guard);
    }
    swift
}

/// The wing `who` takes: the party is told off to them once, the swiftest to the farthest, and whoever can shield the duke to his.
fn wing(player: &mut Player, who: &str) -> Result<Option<usize>, BridgeError> {
    if player.combat.rescue.wings.is_empty() {
        let mut swift: Vec<(f64, String)> = Vec::new();
        for member in story::party(player)? {
            let flies = if player.bridge.has_spell(&member, reach::FLIGHT)? { FLIES } else { 1.0 };
            swift.push((player.bridge.resource(&member, "Movement", 0)?.unwrap_or(0.0) * flies, member));
        }
        swift.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut guard = None;
        for (_, member) in &swift {
            if guard.is_none() && player.bridge.has_spell(member, FIREPROOF.0)? {
                guard = Some(member.clone());
            }
        }
        let paces: BTreeMap<String, f64> = swift.iter().map(|(metres, member)| (member.clone(), *metres)).collect();
        for (wing, member) in told_off(swift.into_iter().map(|(_, member)| member).collect(), guard.as_deref()).into_iter().enumerate() {
            let metres = paces.get(&member).copied().unwrap_or(SLOWEST);
            log_info!(LOG, "{member} ({metres:.0} m a turn) takes the Throne's {} wing", ["west", "east", "south", "middle"].get(wing).unwrap_or(&"no"));
            player.combat.rescue.paces.insert(member.clone(), metres);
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
fn next(player: &mut Player, who: &str, t: &Turn, mine: usize, (here, wheel): (Pos, Pos), left: i64) -> Result<Option<(Cell, Pos, f64)>, BridgeError> {
    let mut fallen = Vec::new();
    for (member, wing) in player.combat.rescue.wings.clone() {
        if player.bridge.hitpoints(&member)?.unwrap_or(0) == 0 {
            fallen.push(wing);
        }
    }
    // (No way leads through a cell's door: its lever opens it, and no hand.)
    for cell in CELLS {
        if let Way::Lever(_, door) = cell.way {
            let shut = !open(player, &cell)?;
            story::chart::round(player, door, shut);
        }
    }
    let (pace, stride) = (pace(player, who), reach::stride(player, who, t)?);
    let mut best: Option<(bool, f64, Cell, Pos, f64)> = None;
    let extra = player.combat.rescue.extra.as_ref().is_none_or(|by| same(by, who)) && player.bridge.flag(OMELUUM_THERE, story::NULL_GUID)?;
    for cell in CELLS {
        let told = cell.wing == mine || fallen.contains(&cell.wing) || cell.wing == ANYBODYS && extra;
        if !told || player.combat.rescue.pulled.get(cell.at()).is_some_and(|t| t.elapsed() < OPENS) || open(player, &cell)? {
            continue;
        }
        let Some(at) = player.bridge.position(cell.at())? else { continue };
        let at = if cell.at() == HUB_LEVER.0 { HUB_LEVER.1 } else { at };
        let Some(there) = story::chart::walk_length(player, who, here, at)? else { continue };
        let back = story::chart::walk_length(player, who, at, wheel)?.unwrap_or_else(|| flat_distance(at, wheel) * 1.3);
        if !in_time((there - stride).max(0.0), back, left, pace) {
            log_info!(LOG, "{who}: {} cannot be let out and be back in time ({there:.0} m there, {back:.0} m back, {left} rounds)", cell.of);
            continue;
        }
        let (other, counts) = (cell.wing != mine, if cell.inmates.contains(&DUKE) { there - DUKE_FIRST } else { there });
        if best.as_ref().is_none_or(|(o, d, ..)| (other, counts) < (*o, *d)) {
            best = Some((other, counts, cell, at, there));
        }
    }
    if best.as_ref().is_some_and(|(_, _, cell, ..)| cell.wing == ANYBODYS) {
        player.combat.rescue.extra = Some(who.to_string());
    }
    Ok(best.map(|(_, _, cell, at, there)| (cell, at, there)))
}

/// Takes `who` on towards `to` (`what`), `far` metres by the map's way: the dash first, where `hurry` has it, then the turn's walk along that way, up and
/// down its ladders. The step taken; None where the turn has no walk left.
#[allow(clippy::too_many_arguments)]
pub(super) fn go(player: &mut Player, who: &str, t: &mut Turn, what: &str, to: Pos, far: f64, movement: f64, hurry: bool) -> Result<Option<Step>, BridgeError> {
    if hurry && t.dashed && t.actions == 0 && movement < LEAST_WALK + 1.0 && far > WORTH_A_FLIGHT {
        if let Some(cost) = can_cast(player, who, t, SURGE, 0.0)? {
            log_info!(LOG, "{who} surges, for {what}");
            (t.surge_seen, t.dashed, t.actions) = (true, false, t.actions + 1);
            cast(player, who, t, SURGE, &cost, who)?;
            return Ok(Some(Step::Acted("surged".into())));
        }
    }
    // (Flown along the tunnels and the halls, home as far as the ladder; not through the dock's floor, and not again this turn where
    // the game refused it. Nor where the turn's walk gets there: two in the Foundry's laboratory were refused flights to a switch within their walk, and the game ran
    // one of them out of metres looking for a spot to fly from, 2026-12-28.)
    // (And before the dash, which takes the action what is run for asks of whoever gets there: Gale dashed and then stepped through the mists to a motivator at his feet, had nothing left to
    // take it apart with, and it burnt the Gondians, 2026-12-30.)
    let over = if to[1] > DOCK { player.bridge.position(LADDER)? } else { Some(to) };
    let here = player.bridge.position(who)?.filter(|at| at[1] < DOCK);
    if let (Some(over), Some(here), 0) = (over, here, t.refused) {
        if flat_distance(over, here) > WORTH_A_FLIGHT && far + 1.0 > movement && reach::over_to(player, who, t, what, over, movement)? {
            return Ok(Some(Step::Acted(format!("went over, for {what}"))));
        }
    }
    if hurry && !t.dashed && far > movement {
        for dash in DASHES {
            let Some(cost) = can_cast(player, who, t, dash, 0.0)? else { continue };
            (t.dashed, t.ran_on) = (true, true);
            log_info!(LOG, "{who} dashes, for {what}");
            cast(player, who, t, dash, &cost, who)?;
            return Ok(Some(Step::Acted("dashed".into())));
        }
    }
    let walk = movement - 0.2;
    if walk < LEAST_WALK || t.walks >= MAX_WALKS {
        return Ok(None);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(None) };
    let ordered = match story::chart::climb_towards(player, who, to, walk)? {
        // (One after another: whoever waits for the ladder has not walked.)
        Some(_) if story::travel::ladder::taken(player, who)? => return Ok(Some(Step::Waited(format!("{who} waits for the ladder")))),
        Some((ladder, up)) => story::chart::climb(player, who, &ladder, up, what)?,
        // (In a hurry over harmed ground too: a fire on the floor hurts less than what is run for.)
        None => match story::chart::approach(player, who, to, walk)?.map_or_else(|| if hurry { story::chart::approach_anyhow(player, who, to, walk) } else { Ok(None) }, |at| Ok(Some(at)))? {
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
    for one in free.into_iter().filter(|one| ![DUKE, OMELUUM].contains(one)) {
        if !player.bridge.flag(REACHED, one)? && !player.bridge.is("IsDead", one)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// One of the freed on the way: whether it is the duke, the share of its life it has and how far off it is (None: out of reach, or dead), and
/// whether it is safe (warded, or aboard).
type Freed = (bool, Option<(f64, f64)>, bool);

/// Who of the freed needs the ward most: the duke first, then the weakest; none out of reach, dead, or safe.
fn most_in_need(freed: &[Freed]) -> Option<usize> {
    let near = freed.iter().enumerate().filter_map(|(i, (duke, state, warded))| state.filter(|(share, d)| !warded && *share > 0.0 && *d <= WARD_REACH).map(|(share, _)| (i, *duke, share)));
    near.min_by(|a, b| b.1.cmp(&a.1).then(a.2.total_cmp(&b.2))).map(|(i, ..)| i)
}

/// Has `who` keep the freed alive on their way to the submersible: a sanctuary on the duke, then on the weakest of them within reach (a bonus
/// action), and a healing for the duke, who is let out with a quarter of his life, where there is a round to spare for it. (Six of the thirteen
/// and the duke were shot and cut down between their cells and the ladder, 2026-12-16.)
fn keep_alive(player: &mut Player, who: &str, t: &mut Turn, far: f64, left: i64) -> Result<Option<Step>, BridgeError> {
    let ward = can_cast(player, who, t, WARD.0, 0.0)?.filter(|_| !t.used.iter().any(|u| u == WARD.0));
    let heal = can_cast(player, who, t, HEAL, 0.0)?.filter(|_| rounds_for(far, pace(player, who)) + SPARE < left && !t.used.iter().any(|u| u == HEAL));
    if ward.is_none() && heal.is_none() {
        return Ok(None);
    }
    let mut freed = vec![FIRST_OUT];
    for cell in CELLS {
        if open(player, &cell)? {
            freed.extend(cell.inmates);
        }
    }
    freed.sort_by_key(|one| *one != DUKE);
    let states = tactics::healths(player, who, &freed)?;
    if let Some(cost) = ward {
        let mut need = Vec::new();
        for (one, state) in freed.iter().zip(&states) {
            let near = state.filter(|(_, d, _)| *d <= WARD_REACH);
            let safe = near.is_some() && (player.bridge.has_status(one, WARD.1)? || (*one != DUKE && player.bridge.flag(REACHED, one)?));
            need.push((*one == DUKE, near.map(|(share, d, _)| (share, d)), safe));
        }
        if let Some(one) = most_in_need(&need).map(|i| freed[i]) {
            log_info!(LOG, "{who} wards {one} on the way to the submersible");
            t.used.push(WARD.0.to_string());
            cast(player, who, t, WARD.0, &cost, one)?;
            return Ok(Some(Step::Acted("warded one of the freed".into())));
        }
    }
    let worn = states.first().copied().flatten().filter(|(share, d, _)| freed[0] == DUKE && *share < DUKE_WORN && *d <= WARD_REACH);
    if let (Some(cost), Some((share, ..))) = (heal, worn) {
        log_info!(LOG, "{who} heals the duke ({:.0}% of his life left)", 100.0 * share);
        t.used.push(HEAL.to_string());
        cast(player, who, t, HEAL, &cost, DUKE)?;
        return Ok(Some(Step::Acted("healed the duke".into())));
    }
    Ok(None)
}

/// Has `who` drink a potion of speed of its own, where it holds one and nothing hastens it yet: twice the way in a turn and an action more are
/// what the rescue is short of (bg3.wiki, "Iron Throne"). The step taken, if any.
fn quicken(player: &mut Player, who: &str, t: &mut Turn) -> Result<Option<Step>, BridgeError> {
    let drunk = (guid(who).to_string(), "throne:speed".to_string());
    if t.bonus == 0 || player.combat.used.contains(&drunk) || player.bridge.has_status(who, SPEEDY)? || player.bridge.has_status(who, "HASTE")? {
        return Ok(None);
    }
    let Some(potion) = player.bridge.items_in_inventories(&[(SPEED, who)])?.into_iter().flatten().next() else { return Ok(None) };
    player.combat.used.insert(drunk);
    log_info!(LOG, "{who} drinks a potion of speed for the rescue");
    (t.bonus, t.actions) = (t.bonus.saturating_sub(1), t.actions + 1);
    player.bridge.use_item(who, &potion, "bg3bot_kit")?;
    t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: QUIET_TIME, charged: None, deed: Deed::Quiet, action: false, at: None });
    Ok(Some(Step::Acted("drank a potion of speed".into())))
}

/// Has the duke drink a potion of invisibility before he sets out, and again where he is seen on the way: his own bonus action, the potion out
/// of whoever's pack has one. The step taken, if any.
fn hide(player: &mut Player, t: &mut Turn) -> Result<Option<Step>, BridgeError> {
    if t.bonus == 0 || t.used.iter().any(|u| u == HIDING) || hidden(player)? {
        return Ok(None);
    }
    if let Some(potion) = player.bridge.items_in_inventories(&[(HIDING, DUKE)])?.into_iter().flatten().next() {
        log_info!(LOG, "the duke drinks a potion of invisibility: nobody is to see him go home");
        t.used.push(HIDING.to_string());
        t.bonus = t.bonus.saturating_sub(1);
        player.bridge.use_item(DUKE, &potion, "bg3bot_kit")?;
        t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: QUIET_TIME, charged: None, deed: Deed::Quiet, action: false, at: None });
        return Ok(Some(Step::Acted("the duke drank a potion of invisibility".into())));
    }
    if t.used.iter().any(|u| u == tactics::LENT) {
        return Ok(None);
    }
    let party = story::party(player)?;
    let asked: Vec<(&str, &str)> = party.iter().map(|member| (HIDING, member.as_str())).collect();
    let Some(potion) = player.bridge.items_in_inventories(&asked)?.into_iter().flatten().next() else { return Ok(None) };
    log_info!(LOG, "the duke is handed a potion of invisibility");
    t.used.push(tactics::LENT.to_string());
    player.bridge.call("ToInventory", &[json!(potion), json!(DUKE), json!(1), json!(0), json!(0)])?;
    Ok(Some(Step::Acted("the duke was handed a potion of invisibility".into())))
}

/// Whether nobody sees the duke.
fn hidden(player: &Player) -> Result<bool, BridgeError> {
    for mark in story::INVISIBLE {
        if player.bridge.has_status(DUKE, mark)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the duke, `far` metres from the submersible with `left` rounds to go, waits in his cell for a shield he has not got yet (`safe`: he has
/// one): only while he is home in time all the same, a round on his knees counted.
fn duke_waits(safe: bool, far: f64, left: i64, pace: f64) -> bool {
    !safe && rounds_for(far, pace) + KNEELS + SPARE < left
}

/// Has `who`, whose wing is the duke's, see him home once his cell is open: the fire is kept off him first, at arm's length, and then it walks no
/// farther from him than its healing reaches, for as long as there is time (`far`: its own way to the submersible). None where he is safe, or dead,
/// or it is time to go.
fn see_home(player: &mut Player, who: &str, t: &mut Turn, movement: f64, far: f64, left: i64) -> Result<Option<Step>, BridgeError> {
    let Some(cell) = CELLS.iter().find(|cell| cell.inmates.contains(&DUKE)) else { return Ok(None) };
    if rounds_for(far, pace(player, who)) + SPARE >= left {
        return Ok(None);
    }
    if !open(player, cell)? {
        // (The door takes a moment to open: who has just worked its lever does not walk off meanwhile.)
        let opens = player.combat.rescue.pulled.get(cell.at()).is_some_and(|at| at.elapsed() < OPENS);
        return Ok(opens.then(|| Step::Waited("the duke's door opens".into())));
    }
    let Some((_, d, _)) = tactics::healths(player, who, &[DUKE])?.into_iter().flatten().next() else { return Ok(None) };
    let Some(at) = player.bridge.position(DUKE)?.filter(|at| at[1] < DOCK) else { return Ok(None) };
    if !player.bridge.has_status(DUKE, FIREPROOF.1)? {
        if let Some(cost) = can_cast(player, who, t, FIREPROOF.0, 0.0)? {
            if d > ARMS_LENGTH {
                if let Some(step) = go(player, who, t, "the duke, to keep the fire off him", at, d, movement, false)? {
                    return Ok(Some(step));
                }
            } else {
                log_info!(LOG, "{who} keeps the fire off the duke");
                cast(player, who, t, FIREPROOF.0, &cost, DUKE)?;
                return Ok(Some(Step::Acted("kept the fire off the duke".into())));
            }
        }
    }
    if d > BY_HIM {
        if let Some(step) = go(player, who, t, "the duke, to see him home", at, d, movement, d > movement + BY_HIM)? {
            return Ok(Some(step));
        }
    }
    (t.walks, t.no_leap) = (MAX_WALKS, true);
    Ok(None)
}

/// Plays `who`'s part in the Throne's rescue this turn. None where the rescue has nothing for it now (another level, its walk done): it fights from where
/// it stands.
pub(super) fn rescue(player: &mut Player, who: &str, t: &mut Turn, movement: f64) -> Result<Option<Step>, BridgeError> {
    if player.state.level.as_deref() != Some(LEVEL) {
        return Ok(None);
    }
    let duke = same(who, DUKE);
    let led = duke || same(who, OMELUUM);
    let mine = wing(player, who)?;
    if mine.is_none() && !led {
        return Ok(None);
    }
    let (Some(here), Some(wheel)) = (player.bridge.position(who)?, player.bridge.position(WHEEL)?) else { return Ok(None) };
    let left = left(player)?;
    let late = player.bridge.flag(LAST_ROUNDS, story::NULL_GUID)?;
    if !led {
        if let Some(step) = quicken(player, who, t)? {
            return Ok(Some(step));
        }
        let far = story::chart::walk_length(player, who, here, wheel)?.unwrap_or_else(|| flat_distance(here, wheel) * 1.3);
        if let Some(step) = keep_alive(player, who, t, far, left)? {
            return Ok(Some(step));
        }
    }
    let cell = match mine {
        Some(mine) if !late => next(player, who, t, mine, (here, wheel), left)?,
        _ => None,
    };
    if let Some((cell, at, there)) = cell {
        if player.bridge.distance(who, cell.at())?.is_some_and(|d| d <= AT_HAND) {
            // (A hand given is an action, which a dash there has taken: in the next turn, then.)
            if matches!(cell.way, Way::Hand(_)) && t.actions == 0 {
                t.ready = Some(" (by a captive, its action spent)");
                return Ok(None);
            }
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
            // (The game asks whether it is to leave: answered no, the last round ran out with the party sitting in it, 2026-12-22.)
            player.asked = Some(Instant::now());
            t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: QUIET_TIME, charged: None, deed: Deed::Quiet, action: false, at: None });
            return Ok(Some(Step::Acted("turned the submersible's wheel".into())));
        }
        return Ok(None);
    } else {
        // (Nothing left to open: home, once it is time. Until then it fights for the freed, whom nobody else guards.)
        let far = story::chart::walk_length(player, who, here, wheel)?.unwrap_or_else(|| flat_distance(here, wheel) * 1.3);
        if duke {
            if let Some(step) = hide(player, t)? {
                return Ok(Some(step));
            }
            let safe = hidden(player)? || player.bridge.has_status(DUKE, FIREPROOF.1)? || player.bridge.flag(MIZORA_CAME, story::NULL_GUID)?;
            if duke_waits(safe, far, left, pace(player, who)) {
                t.ready = Some(" (kept in his cell till he is shielded)");
                (t.walks, t.no_leap) = (MAX_WALKS, true);
                return Ok(None);
            }
        } else if mine == Some(DUKES_WING) && !late {
            if let Some(step) = see_home(player, who, t, movement, far, left)? {
                return Ok(Some(step));
            }
            if t.walks >= MAX_WALKS {
                return Ok(None);
            }
        }
        let hurry = late || led || time_to_go(far, left, pace(player, who));
        if !hurry {
            return Ok(None);
        }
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
        assert!(in_time(60.0, 60.0, 8, 12.0), "the west wing, by the swiftest: six rounds' way and one to spare");
        assert!(!in_time(60.0, 60.0, 8, 9.0), "no slower one is back from it");
        assert!(in_time(50.0, 50.0, 8, 9.0), "the south wing is near enough");
        assert!(!in_time(48.0, 70.0, 6, 12.0), "the sea would come in on the way back");
        assert!(in_time(5.0, 20.0, 3, 9.0), "by the hub, near the end");
        assert!(!in_time(5.0, 20.0, 2, 9.0));
    }

    #[test]
    fn who_has_nothing_to_open_fights_until_it_is_time_to_go() {
        assert!(!time_to_go(20.0, 6, 9.0), "by the hub with six rounds to go");
        assert!(time_to_go(20.0, 4, 9.0));
        assert!(time_to_go(60.0, 6, 9.0), "far out it goes earlier");
        assert!(!time_to_go(60.0, 7, 19.2), "and one who flies later");
    }

    #[test]
    fn the_duke_is_warded_first_and_then_the_weakest_within_reach() {
        let (duke, other) = (true, false);
        assert_eq!(most_in_need(&[(duke, Some((0.9, 5.0)), false), (other, Some((0.1, 5.0)), false)]), Some(0));
        assert_eq!(most_in_need(&[(duke, Some((0.9, 5.0)), true), (other, Some((0.8, 5.0)), false), (other, Some((0.3, 12.0)), false)]), Some(2));
        assert_eq!(most_in_need(&[(duke, Some((0.2, 40.0)), false), (other, None, false), (other, Some((0.0, 2.0)), false)]), None, "out of reach, dead and down");
    }

    #[test]
    fn who_can_shield_the_duke_takes_his_wing() {
        let party = |names: [&str; 4]| names.map(str::to_string).to_vec();
        assert_eq!(told_off(party(["astarion", "wyll", "shadowheart", "laezel"]), Some("shadowheart")), party(["astarion", "shadowheart", "wyll", "laezel"]));
        assert_eq!(told_off(party(["shadowheart", "astarion", "wyll", "laezel"]), Some("shadowheart")), party(["astarion", "shadowheart", "wyll", "laezel"]));
        assert_eq!(told_off(party(["astarion", "wyll", "karlach", "laezel"]), None), party(["astarion", "wyll", "karlach", "laezel"]), "nobody can: by their pace");
        assert_eq!(told_off(vec!["shadowheart".into()], Some("shadowheart")), ["shadowheart"], "alone it takes what there is");
        assert!(CELLS.iter().any(|c| c.wing == DUKES_WING && c.inmates.contains(&DUKE)));
    }

    #[test]
    fn the_duke_waits_for_a_shield_only_while_there_is_time() {
        assert!(duke_waits(false, 60.0, 7, 9.0), "let out in the second round");
        assert!(!duke_waits(false, 60.0, 6, 9.0), "later he goes as he is");
        assert!(!duke_waits(true, 60.0, 7, 9.0), "nor once he is shielded");
    }

    #[test]
    fn every_wing_has_its_cells() {
        for wing in 0..4 {
            assert_eq!(CELLS.iter().filter(|c| c.wing == wing).count(), 2);
        }
        assert!(CELLS.iter().all(|c| c.at().len() > 36));
    }
}
