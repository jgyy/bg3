//! What a party member was ordered in its turn, and whether it is done with: the game's events tell of a blow or a spell by its name, and of some things not at all.

use std::time::{Duration, Instant};

use super::budget::Cost;
use super::closing::{self, spend_scroll};
use super::{acting, arts, moves, paced, tactics, Turn, BOWS_HASTE, LOG, SURGE, TOO_FAR, WAYS};
use crate::bridge::osi::{guid, same};
use crate::bridge::BridgeError;
use crate::play::state::GameState;
use crate::play::Player;
use crate::{log_info, log_warning};

/// How long after the game says a blow, or anything else, is done its effect is given to land (a bolt in flight, a body falling),
/// in the game's time.
const LANDING: (Duration, Duration) = (Duration::from_millis(200), Duration::from_millis(500));
/// How long a refusal is given to be taken back by the beginning of what was ordered, in the game's time.
const REFUSAL: Duration = Duration::from_millis(600);
/// How long after something was cast by another name than the one ordered it is taken for what was ordered, in the game's time.
const OTHERWISE: Duration = Duration::from_millis(1500);

impl GameState {
    /// Whether the game told of `who` casting `spell` since the event `seq`, and did not refuse it: what it cost is spent then, whatever came of it.
    pub(crate) fn has_cast(&self, who: &str, seq: i64, spell: &str) -> bool {
        self.casts.get(guid(who)).is_some_and(|casts| casts.iter().any(|c| c.seq > seq && !c.refused && c.spell == spell))
    }
}

/// Something ordered and not known to be done yet.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Doing {
    /// when it was ordered
    pub(super) since: Instant,
    /// the newest event then
    pub(super) seq: i64,
    /// since when the game says it is done
    pub(super) done: Option<Instant>,
    /// the longest it is given
    pub(super) wait: Duration,
    /// the spell ordered and what was written down for it (taken back when the game refuses it)
    pub(super) charged: Option<(String, Cost)>,
    /// what was ordered, as the game's events will name it
    pub(super) deed: Deed,
    /// whether the turn's action was spent on it (given back when the game refuses it: it did not happen)
    pub(super) action: bool,
    /// whom it was aimed at
    pub(super) at: Option<String>,
}

/// What a party member was ordered, as the game's events name it when it is cast or refused.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Deed {
    /// a spell, by its name
    Spell(String),
    /// a blow with whatever is in hand (the game names the attack by the weapon's kind)
    Blow,
    /// something the events tell nothing of (a potion drunk, a device used)
    Quiet,
}

impl Deed {
    /// Whether a spell the events name is the one ordered.
    pub(super) fn is(&self, spell: &str) -> bool {
        match self {
            Deed::Spell(ordered) => ordered == spell,
            Deed::Blow => spell.contains("Attack"),
            Deed::Quiet => false,
        }
    }

    /// Whether a spell the events name is what became of this order. A blow is told of by the striker's own weapon, and a creature's is its claws or its teeth: everything it does at another is its blow.
    /// (Us strikes with `Target_Claws_IntellectDevourer`, which holds no "Attack": the party stood nine seconds after each of its blows, round after round: "watch out for all action delay in battle and
    /// fix it", the user, 2026-12-28.)
    fn told_by(&self, spell: &str) -> bool {
        self.is(spell) || *self == Deed::Blow && !spell.starts_with("Shout_") && !spell.contains("Jump")
    }
}

/// When `who` last cast anything after the event `seq`, not refused.
fn cast_after(player: &Player, who: &str, seq: i64) -> Option<Instant> {
    player.state.casts.get(guid(who))?.iter().rev().find(|c| c.seq > seq && !c.refused).map(|c| c.at)
}

/// How long an order the game tells nothing of is waited for, at the game's own speed.
const UNBEGUN: Duration = Duration::from_secs(8);
/// The same for a flight, which begins only once the one before it has been landed from. (Astarion's second flight to the Farslayer was given up as it began: called back to the party, he flew there
/// all the same and walked the whole way back, 2026-12-31.)
const FLIGHT_UNBEGUN: Duration = Duration::from_secs(14);

/// Whether what `who` was ordered is done with (landed, refused or timed out); a refusal is taken off the books.
pub(super) fn settled(player: &mut Player, who: &str, t: &mut Turn) -> Result<bool, BridgeError> {
    let Some(doing) = t.doing.as_mut() else { return Ok(true) };
    let outcome = player.state.outcome(who, doing.seq, |spell| doing.deed.told_by(spell));
    if doing.done.is_none() && (outcome == Some(false) || doing.deed == Deed::Quiet && player.state.use_ended(who, doing.seq)) {
        doing.done = Some(Instant::now());
    }
    // (Told of by another name than it was ordered by: something was cast, and nothing followed.)
    if doing.done.is_none() && outcome.is_none() && doing.deed != Deed::Quiet {
        doing.done = cast_after(player, who, doing.seq).filter(|at| at.elapsed() >= paced(player, OTHERWISE));
    }
    let refused = outcome == Some(true);
    // (A refusal is believed a moment after it is heard: where the game only ended a blow it was still aiming, the one
    // ordered begins within that moment, and the refusal is none (see `GameState::outcome`).)
    if refused && t.refusal.get_or_insert_with(Instant::now).elapsed() < paced(player, REFUSAL) {
        return Ok(false);
    }
    t.refusal = None;
    let (landing, patience) = (paced(player, if doing.deed == Deed::Blow { LANDING.0 } else { LANDING.1 }), paced(player, doing.wait));
    let landed = refused || doing.done.is_some_and(|d| d.elapsed() >= landing);
    // (What never even began is not waited for as long as what is under way: a blow ordered as a potion was still being drunk was lost, and nine seconds with it, 2026-12-30.)
    let begun = doing.deed == Deed::Quiet || player.state.begun.get(guid(who)).is_some_and(|(at, ..)| *at > doing.seq);
    let unbegun = if matches!(&doing.deed, Deed::Spell(spell) if arts::flies(spell)) { FLIGHT_UNBEGUN } else { UNBEGUN };
    if !landed && doing.since.elapsed() < if begun { patience } else { patience.min(paced(player, unbegun)) } {
        return Ok(false);
    }
    let Some(doing) = t.doing.take() else { return Ok(true) };
    if !landed && doing.deed != Deed::Quiet {
        log_warning!(LOG, "{who}'s {:?} was waited for {:.1} s: the game told nothing of its end", doing.deed, doing.since.elapsed().as_secs_f64());
    }
    // (Nothing of it even began: not a slot is spent on it. The host, set down beside Nine-Fingers by a scene as her fight began, took no order in its first turn, and the spirit guardians it
    // never cast were held to be about it for the whole fight, 2026-12-30.)
    let unheard = !landed && doing.deed != Deed::Quiet && player.state.begun.get(guid(who)).is_none_or(|(at, ..)| *at <= doing.seq);
    let refused = refused || unheard;
    if !refused {
        spend_scroll(player, who, &doing);
        arts::answered(player, who, &doing)?;
        closing::landed(player, who, &doing)?;
    }
    if refused {
        // What the game refused did not happen: nothing is spent on it (the turn's action is the turn's again, the
        // slot the caster's), and whoever it was aimed at is left for this turn (out of reach, out of sight, or
        // not to be struck). A member refused over and over cannot act at all (held, asleep): its turn is ended.
        t.refused += 1;
        t.blows = 0;
        closing::given_back(player, t, &doing);
        let refused_at = doing.at.clone();
        let blow = doing.deed == Deed::Blow || doing.deed == Deed::Spell(tactics::RECKLESS.to_string());
        if let Some(target) = refused_at.as_ref().filter(|_| blow && t.refused_blows + 1 >= WAYS) {
            // A blow refused every way is one from too far: from nearer the next time. (One refused one way and
            // not another was refused for the way, not for the distance.)
            if let Some(d) = player.bridge.distance(who, target).ok().flatten().filter(|d| *d >= TOO_FAR) {
                let known = player.combat.too_far.entry((who.to_string(), target.clone())).or_insert(f64::MAX);
                *known = known.min(d);
            }
        }
        if doing.deed == Deed::Blow && t.refused_blows + 1 < WAYS {
            // (A blow refused: ordered another way next, at the same enemy.)
            t.refused_blows += 1;
        } else if doing.deed == Deed::Spell(tactics::RECKLESS.to_string()) {
            // (A reckless blow refused: the plain one next, at the same enemy.)
        } else if moves::refused(player, who, &doing) {
            // (One of the skills read from the data: the plain ones next, at the same enemy.)
        } else if doing.deed != Deed::Blow && !t.walk_up {
            // (A spell refused from where the caster stands: once more, with the engine's own walk up.)
            t.walk_up = true;
        } else if let Some(target) = doing.at.filter(|target| !same(target, who)) {
            t.walk_up = false;
            t.out_of_reach.push(target);
        }
        match doing.charged {
            Some((spell, cost)) => {
                log_info!(LOG, "the game refused {who}'s {spell}");
                arts::unlit(player, &spell);
                player.combat.ledger.refund(who, &cost, &spell);
                if cost.concentration {
                    player.combat.concentrating.remove(guid(who));
                }
                player.combat.used.remove(&(guid(who).to_string(), spell.clone()));
                // (Nor is the second action there that it was to give.)
                if spell == SURGE || spell == BOWS_HASTE.0 || spell.ends_with("_Haste") {
                    t.actions = t.actions.saturating_sub(1);
                }
            }
            None => log_info!(LOG, "the game refused {who}'s attack ({})", acting::why_refused(player, who, refused_at.as_deref())),
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_creature_s_blow_is_told_of_by_its_claws() {
        assert!(Deed::Blow.told_by("Target_MainHandAttack") && Deed::Blow.told_by("Projectile_MainHandAttack"));
        assert!(Deed::Blow.told_by("Target_Claws_IntellectDevourer") && Deed::Blow.told_by("Target_Bite_Wolf"));
        assert!(!Deed::Blow.told_by("Shout_Dash") && !Deed::Blow.told_by("Projectile_Jump"));
        assert!(!Deed::Blow.is("Target_Revivify"), "a blow raises nobody");
        assert!(!Deed::Spell("Target_Haste".into()).told_by("Target_Claws_IntellectDevourer") && !Deed::Quiet.told_by("Target_MainHandAttack"));
    }
}
