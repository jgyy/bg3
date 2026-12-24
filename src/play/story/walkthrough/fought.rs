//! The objective a fight is fought for: found when the bot starts in the middle of one, or when the fight met is another objective's.

use std::time::Instant;

use super::progress::{done, level, objective_now, NEXT_HOLDS};
use super::{Goal, Objective, MAIN_LINE};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::story::host;
use crate::play::Player;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.story");

/// Finds out which objective the party is at when the bot does not know yet (it was started in the middle of a
/// conversation: the answers the walkthrough wishes for are the objective's, and a bot that answered before it
/// knew its objective gave the first answer offered, once, where a roll was wished for). Nor does it once a save was loaded: what was
/// pursued before is another place's (the wizard's fight in his tower was fought for the vault under the shop, and Rolan killed in it).
pub fn recall(player: &mut Player) -> Result<(), BridgeError> {
    if player.story.current.is_none() || player.story.known_in != player.state.stories {
        player.story.known_in = player.state.stories;
        let host = host(player)?;
        // (Who leads is known before the step is chosen: a bot started in a conversation took the Dark Urge for another, and went to camp for a step its road leaves out, Lae'zel sent away for
        // it, 2026-12-24.)
        player.story.lead = super::urge::look(player)?;
        let foes = match host {
            Some(host) if player.bridge.is("IsInCombat", &host)? => crate::play::combat::against(player, &host)?,
            _ => Vec::new(),
        };
        let found = match fought_now(player, &foes)? {
            Some(o) => Some(o),
            None => objective_now(player)?.map(|(o, _)| o),
        };
        if let Some(o) = found {
            log_info!(LOG, "objective (taken up in the middle of things): {}", o.name);
            player.story.current = Some((o.name, Instant::now()));
        }
    }
    Ok(())
}

/// The objective of the level not done whose enemy is among `foes`, the enemies of the fight under way, by their names: a bot started in
/// the middle of a boss fight fought it by the rules of whatever came first in the list, none of its own.
fn fought_now(player: &mut Player, foes: &[String]) -> Result<Option<&'static Objective>, BridgeError> {
    let Some(host) = host(player)?.filter(|_| !foes.is_empty()) else { return Ok(None) };
    let Some(level) = level(player, &host)? else { return Ok(None) };
    for o in MAIN_LINE.iter().filter(|o| o.level == level && names_one(o, foes)) {
        if !done(player, &host, &level, o)? {
            return Ok(Some(o));
        }
    }
    Ok(None)
}

/// Whether one of `foes` is an enemy the objective names: whom it attacks, or who leads the fights met while pursuing it.
fn names_one(o: &Objective, foes: &[String]) -> bool {
    let attacked = match o.goal {
        Goal::Attack(foe) => Some(foe),
        _ => None,
    };
    o.focus.iter().copied().chain(attacked).any(|named| foes.iter().any(|foe| foe.contains(named)))
}

/// Takes up the objective whose own enemy is among `foes`, those of the fight under way, where the one pursued has none there (looked up
/// now and then).
pub fn match_the_fight(player: &mut Player, foes: &[String]) -> Result<(), BridgeError> {
    if player.story.matched.is_some_and(|at| at.elapsed() < NEXT_HOLDS) {
        return Ok(());
    }
    player.story.matched = Some(Instant::now());
    let spares = |o: &Objective| !(o.knock_out.is_empty() && o.won_over.is_empty());
    if player.story.current().is_none_or(|o| spares(o) || names_one(o, foes)) {
        return Ok(());
    }
    if let Some(o) = fought_now(player, foes)? {
        log_info!(LOG, "this fight is another objective's: {}", o.name);
        player.story.current = Some((o.name, Instant::now()));
    }
    Ok(())
}

/// The objective a fight is fought for: the one pursued, or, once that is done (the fight outlasts it, or is what
/// ends it: the intermezzo's sleep is done as the ambush comes, whose portal the next objective takes), the first not
/// done now. The one pursued stays as it was (the story takes the next up, and saves, once the fight is over).
pub fn fought_for(player: &mut Player) -> Result<Option<&'static Objective>, BridgeError> {
    recall(player)?;
    let Some(o) = player.story.current() else { return Ok(None) };
    let Some(host) = host(player)? else { return Ok(Some(o)) };
    let Some(level) = level(player, &host)? else { return Ok(Some(o)) };
    // (Whoever is to be knocked out is spared till the fight is over: Lorroakan fell before his elementals did, the next objective spared
    // nobody, and the blow after that killed Rolan, 2026-12-16.)
    let spares = !(o.knock_out.is_empty() && o.won_over.is_empty()) && player.state.in_combat();
    if o.level == level && (spares || !done(player, &host, &level, o)?) {
        return Ok(Some(o));
    }
    // (Finding the next out asks about every objective before it, seconds of a slow fight: once is enough.)
    if let Some((_, next, _)) = player.story.fought_next.filter(|(of, _, at)| *of == o.name && at.elapsed() < NEXT_HOLDS) {
        return Ok(next);
    }
    let next = objective_now(player)?.map(|(o, _)| o);
    player.story.fought_next = Some((o.name, next, Instant::now()));
    Ok(next)
}
