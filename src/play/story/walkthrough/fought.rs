//! The objective a fight is fought for: found when the bot starts in the middle of one, or when the fight met is another objective's.

use std::time::Instant;

use super::progress::{done, holds, level, objective_now, NEXT_HOLDS};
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
    let mut early = None;
    for o in MAIN_LINE.iter().filter(|o| o.level == level && names_one(o, foes)) {
        if done(player, &host, &level, o)? {
            continue;
        }
        // (One whose time has not come only where no other names them: a bot started in Auntie Ethel's fight took it for her end, and left the mushrooms that wake her every round, 2026-12-28.)
        match o.needs {
            Some(needs) if !holds(player, &host, &level, needs)? => early = early.or(Some(o)),
            _ => return Ok(Some(o)),
        }
    }
    Ok(early)
}

/// Whether one of `foes` is an enemy the objective names: whom it attacks, who leads the fights met while pursuing it, or against whom it is pursued under fire.
fn names_one(o: &Objective, foes: &[String]) -> bool {
    let attacked = match o.goal {
        Goal::Attack(foe) => Some(foe),
        _ => None,
    };
    let under_fire = o.in_combat.filter(|enemy| !enemy.is_empty());
    o.focus.iter().copied().chain(attacked).chain(under_fire).any(|named| foes.iter().any(|foe| foe.contains(named)))
}

/// How near `host` one stands who is to be spared, for the fight there to be fought with that in mind.
const SPARED_NEAR: f64 = 60.0;

/// Whether one whom `o` has knocked out or won over stands near `host`. (The hag, on her own at the harbour, was to be taken alive: Lorroakan and his elementals were fought in the upper city without
/// one scroll, throw or arrow, and every blow non-lethal, 2026-12-30.)
fn spares_near(player: &Player, host: &str, o: &Objective) -> Result<bool, BridgeError> {
    for who in o.knock_out.iter().chain(o.won_over) {
        if player.bridge.distance(host, who)?.is_some_and(|d| d <= SPARED_NEAR) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Takes up the objective whose own enemy is among `foes`, those of the fight under way, where the one pursued has none there (looked up
/// now and then).
pub fn match_the_fight(player: &mut Player, foes: &[String]) -> Result<(), BridgeError> {
    if player.story.matched.is_some_and(|at| at.elapsed() < NEXT_HOLDS) {
        return Ok(());
    }
    player.story.matched = Some(Instant::now());
    let Some(o) = player.story.current() else { return Ok(()) };
    let host = host(player)?;
    if names_one(o, foes) || host.as_deref().map(|host| spares_near(player, host, o)).transpose()?.unwrap_or(false) {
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
    // (The hag is spared for the child in her alone: that one out, she is fought to her death, her mushrooms first.)
    let freed = o.knock_out.contains(&super::undone::hag::ETHEL) && holds(player, &host, &level, &super::undone::hag::CHILD_OUT)?;
    let asked = !(freed || o.knock_out.is_empty() && o.won_over.is_empty()) && player.state.in_combat();
    let spares = asked && spares_near(player, &host, o)?;
    // (With whoever it spares nowhere near, and none of its own enemies in it, the fight is nobody's but the party's own.)
    if asked && !spares && !names_one(o, &crate::play::combat::against(player, &host)?) {
        return Ok(None);
    }
    let over = o.level == level && done(player, &host, &level, o)?;
    // (What is broken under fire is followed by the next of its kind, where that one spares the same: three mushrooms wake the hag, and with one gone the other two were let be.)
    if over && player.state.in_combat() && (freed || o.in_combat.is_some()) {
        let foes = crate::play::combat::against(player, &host)?;
        if let Some(next) = fought_now(player, &foes)?.filter(|next| next.in_combat.is_some() && (freed || o.knock_out.iter().all(|kept| next.knock_out.contains(kept)))) {
            log_info!(LOG, "{}: done; on under fire with {}", o.name, next.name);
            player.story.current = Some((next.name, Instant::now()));
            return Ok(Some(next));
        }
    }
    if o.level == level && (spares || !over) {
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
