//! The camp nights the story holds back until the party sleeps: a scene that plays on a long rest only, once what it asks for holds
//! (the game's `DB_CampNight` and `DB_CampNight_Requirement`), and that nothing else brings about. The rests of the party come as its
//! spell slots and hit points call for them, which may be hours of play away; for a night with a scene the story wants played before
//! what comes next (Mizora's pact before the Iron Throne, whose duke she is to take) the party sleeps as soon as it is owed.

use std::time::{Duration, Instant};

use serde_json::Value;

use super::LOG;
use crate::bridge::BridgeError;
use crate::play::story::explore::areas::gate;
use crate::play::story::walkthrough::act1::nearest;
use crate::play::story::walkthrough::progress::{done, flag_set, objective_now};
use crate::play::story::walkthrough::Objective;
use crate::play::{Player, Step};
use crate::{log_info, log_warning};

/// How long after a fight or a talk no night is asked for: whoever the fight was fought for speaks up in that time.
const CALM: Duration = Duration::from_secs(8);
/// How long after a night was called off the party is awake again, if it wakes at all.
const WAKES_WITHIN: Duration = Duration::from_secs(4);
/// The status the game puts on whoever sleeps the night.
const ASLEEP: &str = "LONG_REST";

/// The share of its own spell slots under which one caster alone has the party sleep before a hard fight, where it is in camp already.
const ONE_LOW: f64 = 0.5;

/// From how many nights' food on a party of the last level sleeps for less, and the share of their spell slots its casters then go into a hard fight with: what is left of the run is its
/// hardest fights. (It lay down in camp between Orin and Viconia with 20 of its 33 slots and food for four nights, and got up with the same 20, 2026-12-31.)
const GROWN: (i64, f64) = (3, 0.7);

/// How long the day's end, asked for, is given to begin before somebody is talked to first, and how long before the game is asked whether it lets the party rest at all.
const BEGINS: (Duration, Duration) = (Duration::from_secs(14), Duration::from_secs(5));
/// What the loads for a talk that never ended are counted under, and how many there are of them at the most.
const ENDLESS_TALK: (&str, u32) = ("a talk that never ended", 5);

/// A night's scene the story owes the party.
pub(super) struct Night {
    /// what the night is called, for the log
    pub name: &'static str,
    /// the story flags that must all be set for the night to be played (its requirements in the game's story scripts)
    pub needs: &'static [&'static str],
    /// the flag the scene sets once it has played
    pub played: &'static str,
}

/// How many times a night is slept for before it is left (the scene may need more than the story's flags tell).
pub(super) const TRIES: u32 = 3;

/// The nights owed, in the order the game plays them (the highest of its priorities first).
pub(super) const OWED: [Night; 1] = [
    // Act3_OriginMoments_Wyll.txt:34-39: priority 5240 (6240 for the avatar), at the farm, the slums and the Elfsong camps, once Mizora has
    // left Wyrm's Crossing for the camp with the duke (the journal's "MizoraWentToCamp"); the dialog is `CAMP_MizorasPact_CFM`.
    Night {
        name: "Mizora's pact",
        needs: &["WYR_MeetingMizora_Event_MizoraLeftWYR_03f1d319-d5f4-8aa1-0f0d-d58e5b32bf2e"],
        played: "CAMP_MizorasPact_Event_PactScene_022d6a0a-15fe-09b2-2897-268d9a34a381",
    },
];

/// The day's end was asked for at `asked`, and no night has begun: waited for a while. Where the game lets nobody rest though nobody talks and nobody fights, a talk broken off never ended for it:
/// it makes no save then either, and only a load clears it. The newest save there is is loaded. (Gale was still at the dice with one guard of the circus as Lae'zel's answer to the
/// other began the fight. "Long Rest is not available because someone is in dialogue", the game said after it, to seven lyings down in six minutes, with everybody in the camp talked to in
/// between, 2026-12-27.)
pub(super) fn not_begun(player: &mut Player, asked: Instant) -> Result<Option<Step>, BridgeError> {
    if asked.elapsed() >= BEGINS.1 && !player.reload && !player.state.in_combat() && !player.state.in_dialog() && refused(player)? {
        let loads = player.story.explore.visits.reloads.entry(ENDLESS_TALK.0.to_string()).or_insert(0);
        *loads += 1;
        if let Some((quick, number, _)) = gate::newest_save().filter(|_| *loads <= ENDLESS_TALK.1) {
            log_warning!(LOG, "the game lets nobody rest, and nobody talks: a talk broken off never ended for it: loading the newest save ({} {number})", if quick { "quicksave" } else { "autosave" });
            player.story.upkeep.day_ended = None;
            player.load_numbered(quick, number);
            return Ok(Some(Step::Acted("a talk that never ended is cured".into())));
        }
    }
    Ok((asked.elapsed() < BEGINS.0).then(|| Step::Waited("the day is ending".into())))
}

/// Whether the game lets the party not rest now, with none of it talking or fighting.
fn refused(player: &mut Player) -> Result<bool, BridgeError> {
    let rests = player.bridge.query("CanAllPartiesLongRest", &[Value::Null])?.and_then(|a| a.first().and_then(Value::as_i64));
    if rests != Some(0) {
        return Ok(false);
    }
    for member in crate::play::story::party(player)? {
        if player.bridge.is("IsSpeakerReserved", &member)? || player.bridge.is("IsInCombat", &member)? || player.bridge.is("IsDead", &member)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The first night owed now: the scene not played yet, and all that it asks for in place.
pub(super) fn owed(player: &mut Player, host: &str) -> Result<Option<&'static Night>, BridgeError> {
    for night in &OWED {
        if flag_set(player, host, night.played)? {
            continue;
        }
        let mut ready = true;
        for flag in night.needs {
            ready &= flag_set(player, host, flag)?;
        }
        if ready {
            return Ok(Some(night));
        }
    }
    Ok(None)
}

/// Whether the party sleeps now for a night the story owes (at most [`TRIES`] times each, never at the burning inn), with the camp's supplies
/// for it: the night counted as asked for.
pub(super) fn sleep_for(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let Some(night) = owed(player, host)? else { return Ok(false) };
    if player.story.holding_inn.0 || player.story.upkeep.nights.get(night.name).copied().unwrap_or(0) >= TRIES || crate::play::trade::supplies(player)? < crate::play::trade::NIGHT {
        return Ok(false);
    }
    log_info!(LOG, "{}: the story owes a camp night: long rest", night.name);
    *player.story.upkeep.nights.entry(night.name).or_insert(0) += 1;
    Ok(true)
}

/// The share of the casters' spell slots under which a night is worth its food: `share`, or more for a party of the last level with food for several nights (see [`GROWN`]).
pub(super) fn fresh(player: &mut Player, share: f64) -> Result<f64, BridgeError> {
    Ok(if player.story.lead.grown_up() && crate::play::trade::supplies(player)? >= GROWN.0 * crate::play::trade::NIGHT { share.max(GROWN.1) } else { share })
}

/// Whether a party with `left` of its casters' `full` spell slots is worn for a fight known to be hard: under the `share` that is worth a night (see [`fresh`]), or, grown up, with one caster
/// alone under [`ONE_LOW`]. (Out of the Iron Throne Shadowheart, who heals, had five of sixteen; with Gale's all but whole that passed for enough, and she went into the Foundry's laboratory
/// with one, 2026-12-31.)
pub(super) fn worn(player: &mut Player, left: f64, full: f64, share: f64) -> Result<bool, BridgeError> {
    Ok(full > 0.0 && (left < fresh(player, share)? * full || player.story.lead.grown_up() && one_low(player)?.is_some()))
}

/// The first caster of the party with less than [`ONE_LOW`] of its own spell slots left, as the log tells of it.
fn one_low(player: &mut Player) -> Result<Option<String>, BridgeError> {
    for member in crate::play::story::party(player)? {
        if !super::casts(&member) {
            continue;
        }
        let (has, full) = crate::play::combat::budget::slots(player, &member)?;
        if has < ONE_LOW * full {
            return Ok(Some(format!("{member} has {has:.0} of its {full:.0} spell slots left")));
        }
    }
    Ok(None)
}

/// How many steps after the one under way are looked over, in camp, for a fight known to be hard.
const SOON: usize = 6;

/// The fight known to be hard that is under way or among the next few steps of the walkthrough's line. (Only the step under way was looked at: the party stood in camp for a talk with Ravengard,
/// two locks before the Foundry's workroom, and left it unslept, 2026-12-31.)
fn hard_ahead(player: &mut Player, host: &str) -> Result<Option<&'static str>, BridgeError> {
    // (None is under way yet where the bot was started in camp.)
    let now = match player.story.current() {
        Some(o) => Some(o),
        None => objective_now(player)?.map(|(o, _)| o),
    };
    let Some(o) = now else { return Ok(None) };
    if o.rested {
        return Ok((!o.sleepless).then_some(o.name));
    }
    let next: Vec<&'static Objective> = nearest::upcoming(player, o).into_iter().take(SOON).collect();
    for step in next.into_iter().filter(|step| step.rested && !step.sleepless) {
        if !player.story.given_up.contains_key(step.name) && !done(player, host, o.level, step)? {
            return Ok(Some(step.name));
        }
    }
    Ok(None)
}

/// What the casters of the party lack of what a hard fight is gone into with ([`worn`]), all of them together or one of them alone, as the log tells of it.
fn lacking(player: &mut Player) -> Result<Option<String>, BridgeError> {
    if let Some(low) = one_low(player)? {
        return Ok(Some(low));
    }
    let (mut left, mut full) = (0.0, 0.0);
    for member in crate::play::story::party(player)? {
        if super::casts(&member) {
            let (has, whole) = crate::play::combat::budget::slots(player, &member)?;
            (left, full) = (left + has, full + whole);
        }
    }
    let share = player.campaign.difficulty.share(super::FRESH_SLOTS);
    Ok(worn(player, left, full, share)?.then(|| format!("the casters have {left:.0} of their {full:.0} spell slots left")))
}

/// Whether the party, in camp for a companion, sleeps there as well: a fight known to be hard comes next, and its casters are low, or one of them alone, however much the others bring. (Gale was
/// fetched for the hag with all of his slots; Shadowheart, who heals, went down to her with five of seventeen and had none left in the fifth round, 2026-12-31. Later that day the party left the
/// camp for Lorroakan's tower with 19 of 33, and was back in it for the night seven seconds after.)
pub(super) fn low_in_camp(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    if !player.state.in_camp(host) || crate::play::trade::supplies(player)? < crate::play::trade::NIGHT {
        return Ok(false);
    }
    let Some(low) = lacking(player)? else { return Ok(false) };
    let Some(name) = hard_ahead(player, host)? else { return Ok(false) };
    log_info!(LOG, "{name}: a hard fight comes next and {low}: the night is slept while the party is in camp");
    Ok(true)
}

/// Whether a fight or a talk is only just over: a night asked for now may be cut short by whoever speaks up next.
pub(super) fn too_soon(player: &Player) -> bool {
    [player.state.fought, player.story.dialog_seen].into_iter().flatten().any(|at| at.elapsed() < CALM)
}

/// Whether the hard fight `o` is gone into rested for lies ahead still. (The gnolls' chief was dead, and the party went to bed for her before the line had moved on, 2026-12-25.)
pub(super) fn ahead(player: &mut Player, host: &str, o: &Objective) -> Result<bool, BridgeError> {
    let Some(level) = player.state.level.clone() else { return Ok(true) };
    Ok(!done(player, host, &level, o)?)
}

/// A night called off as the party was on its way to bed may leave it asleep on its feet out in the land: none of them can take a step or go to camp, and nothing wakes them. The last save is
/// loaded then, as a player would. (Rugan spoke up from the gnolls' cave as the screen went dark: the party stood there three minutes, "it says all characters sleeping", the user, 2026-12-25.)
pub(super) fn cut_short(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    let Some(cut) = player.state.rest_cut else { return Ok(None) };
    if cut.elapsed() < WAKES_WITHIN || player.state.in_dialog() || player.state.in_combat() || player.reload {
        return Ok(None);
    }
    player.state.rest_cut = None;
    if player.state.in_camp(host) || !player.bridge.has_status(host, ASLEEP)? {
        return Ok(None);
    }
    log_warning!(LOG, "the night was called off halfway and the party sleeps where it stands, unable to move: loading the last save");
    (player.bad_saves, player.reload) = (0, true);
    Ok(Some(Step::Acted("the night cut short is taken back".into())))
}

/// Whether a short rest may be asked for before a hard fight: not again a moment after the last asking. (Asked for four hundred times in a row, for four minutes, by
/// Lae'zel alone in the djinni's jungle, where the game gives none to a party that is parted, 2026-12-27.)
pub(super) fn breather_due(player: &Player) -> bool {
    !player.story.upkeep.breather || player.story.upkeep.last_rest.is_none_or(|t| t.elapsed() >= super::AFTER_A_BREATHER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_night_names_its_flags() {
        for night in &OWED {
            assert!(!night.needs.is_empty(), "{}: asks for something", night.name);
            for flag in night.needs.iter().chain(std::iter::once(&night.played)) {
                assert!(flag.len() > 36 && flag.as_bytes()[flag.len() - 37] == b'_', "{}: {flag} ends in a GUID", night.name);
            }
        }
    }
}
