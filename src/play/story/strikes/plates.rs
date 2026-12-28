//! A lock whose code is trodden on numbered plates in the floor: the Counting House's great door (Act3b_LOW_CountingHouse.txt, "Greatdoor pincode"). Its lock is past any
//! thieves' tools (`Act3_Impossible`), and the way through it was left for that, the sixth vault's parasite with it, 2026-12-28.

use std::time::{Duration, Instant};

use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::walkthrough::{Code, Objective};
use crate::play::story::{chart, travel, LOG};
use crate::play::{Player, Step};

/// How near the spot off the plates the host stands before it sets out over them, and how near a spot of the way it has come to it, in metres.
const COME: (f64, f64) = (1.0, 0.45);
/// How far from that spot the host is off on something else: the code is begun anew.
const ABOUT: f64 = 30.0;
/// How long a stretch of the way is given before the walk is ordered again, in the game's time, and how long the door is given to open after the last plate.
const GIVEN: (Duration, Duration) = (Duration::from_secs(4), Duration::from_secs(5));
/// How many rounds follow the first at most: with the plate too many each begins with, one of them comes out right whatever was put in before the first.
const ROUNDS: usize = 4;

/// The spot the walk numbered `at` goes to (from none), and whether it is the last of its round; None once all the rounds are walked.
fn spot(code: &Code, at: usize) -> Option<(Pos, bool)> {
    if let Some(spot) = code.first.get(at) {
        return Some((*spot, at + 1 == code.first.len()));
    }
    let on = at - code.first.len();
    let nth = on % code.again.len().max(1);
    code.again.get(nth).filter(|_| on / code.again.len() < ROUNDS).map(|spot| (*spot, nth + 1 == code.again.len()))
}

/// The next step of `who` in treading `code`: up to the plates with the party, then on alone over those of the code, one after the other and no other touched.
pub(in crate::play::story) fn tread(player: &mut Player, who: &str, o: &Objective, code: &Code) -> Result<Step, BridgeError> {
    let Some(here) = player.bridge.position(who)? else { return Ok(Step::Waited(format!("{}: the host is nowhere", o.name))) };
    let far = flat_distance(here, code.before);
    // (Counted from one: none is ordered yet.)
    let (ordered, since) = match player.story.sequence {
        Some((name, at, since)) if name == o.name && at > 0 && far <= ABOUT => (at, since),
        _ if far > COME.0 => {
            player.story.sequence = None;
            travel::walking(player, who)?;
            if chart::hop(player, who, here, code.before, code.sign, o.name)? != Some(true) && far < travel::HOP {
                travel::walk_to(player, who, code.before, "bg3bot_tread")?;
            }
            return Ok(Step::Acted(format!("{}: on the way to the plates", o.name)));
        }
        _ => {
            travel::part(player, who)?;
            player.travel.forget_ways();
            log_info!(LOG, "{}: {who} treads the code, the others standing off the plates", o.name);
            (0, Instant::now())
        }
    };
    let speed = player.speed.max(1.0);
    if ordered > 0 {
        if let Some((to, last)) = spot(code, ordered - 1) {
            let come = flat_distance(here, to) <= COME.1;
            if come && last && since.elapsed() < GIVEN.1 {
                return Ok(Step::Waited(format!("{}: the last plate is trodden", o.name)));
            }
            if !come {
                if since.elapsed() >= GIVEN.0.div_f64(speed) {
                    player.bridge.move_to(who, to, "Run", "bg3bot_tread")?;
                    player.story.sequence = Some((o.name, ordered, Instant::now()));
                }
                return Ok(Step::Acted(format!("{}: over the plates", o.name)));
            }
            if last {
                log_info!(LOG, "{}: the code was trodden and nothing opened: once more, with a plate too many first", o.name);
            }
        }
    }
    let Some((to, _)) = spot(code, ordered) else {
        log_info!(LOG, "{}: the code opens nothing: given up", o.name);
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    };
    player.bridge.move_to(who, to, "Run", "bg3bot_tread")?;
    player.story.sequence = Some((o.name, ordered + 1, Instant::now()));
    Ok(Step::Acted(format!("{}: over the plates", o.name)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::story::walkthrough::tadpoles::GREAT_DOOR_CODE;

    /// Where the great door's nine plates lie, by their numbers.
    const PLATES: [[f64; 2]; 9] =
        [[-943.64, 785.28], [-943.63, 781.49], [-943.68, 777.7], [-947.25, 785.29], [-947.25, 781.49], [-947.25, 777.66], [-951.2, 785.32], [-951.29, 781.49], [-951.25, 777.66]];

    /// The numbers trodden on the way over `spots`, a plate taken to reach well over its edges.
    fn trodden(spots: &[Pos]) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        let mut on = None;
        for leg in spots.windows(2) {
            for k in 0..=100 {
                let at = |i: usize| leg[0][i] + (leg[1][i] - leg[0][i]) * f64::from(k) / 100.0;
                let now = PLATES.iter().position(|p| (p[0] - at(0)).abs() < 1.4 && (p[1] - at(2)).abs() < 1.4);
                if now != on {
                    out.extend(now.map(|n| n + 1));
                }
                on = now;
            }
        }
        out
    }

    #[test]
    fn the_code_of_the_great_door_is_trodden_and_no_other_plate() {
        let code = &GREAT_DOOR_CODE;
        let first: Vec<Pos> = std::iter::once(code.before).chain(code.first.iter().copied()).collect();
        assert_eq!(trodden(&first), [1, 3, 5, 6]);
        // (From the last plate on: it is stood on already, and trodden again.)
        let again: Vec<Pos> = code.first.last().into_iter().chain(code.again).copied().collect();
        assert_eq!(trodden(&again), [6, 6, 1, 3, 5, 6], "the first is the one it stands on");
    }

    #[test]
    fn the_rounds_come_to_an_end() {
        let code = &GREAT_DOOR_CODE;
        assert_eq!(spot(code, 0), Some((code.first[0], false)));
        assert_eq!(spot(code, code.first.len() - 1), Some((code.first[code.first.len() - 1], true)));
        assert_eq!(spot(code, code.first.len()), Some((code.again[0], false)));
        assert_eq!(spot(code, code.first.len() + ROUNDS * code.again.len()), None);
    }
}
