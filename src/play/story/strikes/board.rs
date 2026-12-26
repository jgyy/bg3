//! A board whose pieces are moved: a piece is used, as a player clicks on it, and what that has its user cast is cast at the square it goes to
//! (the lanceboard of the Wyrmway's trial of Strategy, Act3_WYR_Wyrmway.txt, "Moving a piece").

use std::time::{Duration, Instant};

use super::super::{travel, LOG};
use crate::bridge::osi::flat_distance;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::walkthrough::{Game, Move, Objective};
use crate::play::story::NULL_GUID;
use crate::play::{Player, Step};

/// How near a square's middle a piece stands on it, in metres (the squares are nearly two metres wide).
const ON_SQUARE: f64 = 0.7;
/// How near a piece its mover walks up to it, and from how near it is used, in metres.
const HAND: (f64, f64) = (2.0, 3.5);
/// How long after a piece was used the move is made, and how long the board is given to answer a move (the piece goes over, the other side's
/// after it: the story's timers, which run by the clock and not at the game's speed).
const PACE: (Duration, Duration) = (Duration::from_millis(900), Duration::from_millis(5500));
/// How many moves are made at most, before the board is left alone.
const MOVES_MOST: usize = 8;

/// The move to make now: the first whose piece stands on the square it starts from (`on`: whether it does).
fn due(moves: &[Move], mut on: impl FnMut(&Move) -> Result<bool, BridgeError>) -> Result<Option<Move>, BridgeError> {
    for one in moves {
        if on(one)? {
            return Ok(Some(*one));
        }
    }
    Ok(None)
}

/// The next step of `who` in solving the board of `o`, set up as one of `games`.
pub(in crate::play::story) fn play(player: &mut Player, who: &str, o: &Objective, games: &[Game]) -> Result<Step, BridgeError> {
    // (Even: a piece is to be used; odd: it was, and the move is to be made.)
    let (at, since) = match player.story.sequence {
        Some((name, at, since)) if name == o.name => (at, since),
        _ => (0, Instant::now() - PACE.1),
    };
    if since.elapsed() < if at % 2 == 1 { PACE.0 } else { PACE.1 } {
        return Ok(Step::Waited(format!("{}: the board is settling", o.name)));
    }
    let mut set = None;
    for game in games {
        if set.is_none() && (game.told_by.is_empty() || player.bridge.flag(game.told_by, NULL_GUID)?) {
            set = Some(game);
        }
    }
    let bridge = &player.bridge;
    let next = due(set.map_or(&[], |game| game.moves), |one| {
        let (piece, square) = (bridge.position(one.piece)?, bridge.position(one.from)?);
        Ok(piece.zip(square).is_some_and(|(a, b)| flat_distance(a, b) < ON_SQUARE) && bridge.is("IsOnStage", one.piece)?)
    })?;
    let Some(one) = next.filter(|_| at < 2 * MOVES_MOST) else {
        log_info!(LOG, "{}: no move to make on the board after {}: given up", o.name, at / 2);
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    };
    if at % 2 == 0 {
        if !travel::walk_up(player, who, one.piece, HAND.0, HAND.1, o.name)? {
            return Ok(Step::Acted(format!("{}: walking up to a piece", o.name)));
        }
        log_info!(LOG, "{}: {who} takes hold of {} (move {})", o.name, one.piece, at / 2 + 1);
        player.bridge.use_item(who, one.piece, "bg3bot_use")?;
    } else {
        log_info!(LOG, "{}: {who} moves {} to {}", o.name, one.piece, one.to);
        player.bridge.use_spell_here(who, one.spell, one.to)?;
    }
    player.story.sequence = Some((o.name, at + 1, Instant::now()));
    player.story.used_at = Some(Instant::now());
    Ok(Step::Acted(format!("{}: at the board", o.name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_move_due_is_the_one_whose_piece_stands_where_it_starts() {
        let one = |piece, from| Move { piece, spell: "", from, to: "" };
        let moves = [one("rook", "8f"), one("queen", "7d")];
        let on = |stands: [&'static str; 2]| move |m: &Move| Ok(stands[usize::from(m.piece == "queen")] == m.from);
        assert_eq!(due(&moves, on(["8f", "7d"])).unwrap(), Some(moves[0]), "both stand: the first move first");
        assert_eq!(due(&moves, on(["8g", "7d"])).unwrap(), Some(moves[1]), "the rook has gone");
        assert_eq!(due(&moves, on(["8g", "7g"])).unwrap(), None, "all made");
    }
}
