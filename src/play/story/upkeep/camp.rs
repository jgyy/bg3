//! The camp done by hand, as a player does it: what the party has no use for is carried to the camp's chest and laid in it, and
//! the day is ended at a bed, walked up to and lain down on. (The user, 2026-12-18: "in camp there is a treasure chest that we can
//! dump all our loots there, can at least physically walk to the bed and treasure chest in camp to sleep".)
//!
//! The game's own rules (its story's `GLO_Camp`): a bed of the camp the party is in, used, does what the button that ends the day
//! does (`UseStarted` of a `DB_CampBed`'s bedroll or bed is `PROC_Camp_SwitchNightMode`, as `EndTheDayRequested` is).

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::beds::BEDS;
use super::LOG;
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::travel;
use crate::play::{Player, Step};

/// How far from the host a bed of the camp it stands in lies at most, in metres (the land's other camps are far off).
const IN_CAMP: f64 = 80.0;
/// How near the chest and the bed the host walks, and from how far it uses them at most where no walk leads nearer.
const BY: (f64, f64) = (2.0, 4.0);
/// How long the walk to the chest or to the bed may take before it is done without.
const WALK: Duration = Duration::from_secs(10);
/// How long after lying down on a bed the day is ended as its button ends it instead, where no night's sleep came of the bed.
const BED_AGAIN: Duration = Duration::from_secs(30);
/// How long the chest's window is given to come up once the chest was opened, before the things are laid in it without the window.
const OPENS: Duration = Duration::from_secs(4);
/// How long the chest's window stays on show with the things laid in it before it is closed.
const ON_SHOW: Duration = Duration::from_millis(900);
/// How long after the chest was opened a container's window up in camp is taken for the chest's (and never emptied).
const THE_CHESTS: Duration = Duration::from_secs(30);
/// How long the chest is left once the spare things were laid in it.
const STOWED_FOR: Duration = Duration::from_secs(240);

/// What the camp's round remembers.
#[derive(Debug, Clone, Default)]
pub(super) struct Camp {
    /// since when the host walks to the chest
    to_chest: Option<Instant>,
    /// when the chest was opened by the host standing by it (its window comes up)
    opened: Option<Instant>,
    /// when the spare things were laid in the open chest
    laid: Option<Instant>,
    /// when the spare things were last laid in it
    stowed: Option<Instant>,
    /// the bed walked to, and since when
    to_bed: Option<(String, Instant)>,
    /// when the host last lay down on a bed
    lain: Option<Instant>,
}

/// The share of its hit points under which a member makes a night's rest worth the camp's supplies, and the share of their spell slots
/// under which the casters do (together, and one of them alone).
const MENDS: (f64, f64, f64) = (0.8, 0.6, 0.3);

/// Whether a night slept now mends something the party lacks: somebody's hit points, the casters' spell slots, or what the objective
/// pursued has spent and called a rest for. Where it does not, the night is slept as a partial rest, with none of the camp's supplies.
pub(super) fn needs_mending(player: &mut Player) -> Result<bool, BridgeError> {
    if player.story.upkeep.resting_for.is_some() {
        return Ok(true);
    }
    let (mut left, mut full) = (0.0, 0.0);
    for member in crate::play::story::party(player)? {
        if let (Some(hp), Some(max)) = (player.bridge.hitpoints(&member)?, player.bridge.max_hitpoints(&member)?) {
            if max > 0 && (hp as f64) < MENDS.0 * max as f64 {
                return Ok(true);
            }
        }
        if super::CASTERS.iter().any(|c| crate::bridge::osi::same(c, &member)) {
            let (has, rested) = crate::play::combat::budget::slots(player, &member)?;
            if rested > 0.0 && has < MENDS.2 * rested {
                return Ok(true);
            }
            (left, full) = (left + has, full + rested);
        }
    }
    let mends = full > 0.0 && left < MENDS.1 * full;
    if !mends {
        log_info!(LOG, "the night mends nothing the party lacks ({left:.0} of {full:.0} spell slots left, nobody hurt): a partial rest, the camp's supplies kept");
    }
    Ok(mends)
}

impl Camp {
    /// Whether the host is on its way to the chest or to a bed, or has the chest open.
    pub(super) fn under_way(&self) -> bool {
        self.to_chest.is_some() || self.to_bed.is_some() || self.opened.is_some_and(|at| at.elapsed() < OPENS + ON_SHOW)
    }
}

/// In camp, has the host carry what the party has no use for to the camp's chest, open it as a player does (its window comes up,
/// see [`window`]) and lay the things in: the step, or None when there is nothing to lay in it, the chest is not known yet (nothing
/// was ever sent to it), or it was seen to a moment ago. (The user, 2026-12-18: "for the camp treasure chest at least open the menu
/// ui".)
pub(super) fn stow(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.story.upkeep.camp.stowed.is_some_and(|at| at.elapsed() < STOWED_FOR) {
        return Ok(None);
    }
    let Some(chest) = player.pack.chest.clone() else { return Ok(None) };
    if let Some(opened) = player.story.upkeep.camp.opened.filter(|at| at.elapsed() < THE_CHESTS) {
        // (Its window is seen to as the game's windows are, see [`window`]; where none came up, the things are laid in all the same.)
        if opened.elapsed() < OPENS || player.story.upkeep.camp.laid.is_some() {
            return Ok(Some(Step::Waited("the camp's chest is open".into())));
        }
        let laid = crate::play::pack::stow(player, &chest)?;
        log_info!(LOG, "{host} lays {laid} things the party has no use for in the camp's chest, standing by it (its window did not come up)");
        (player.story.upkeep.camp.to_chest, player.story.upkeep.camp.stowed) = (None, Some(Instant::now()));
        return Ok(Some(Step::Acted("laid the spare things in the camp's chest".into())));
    }
    if !crate::play::pack::has_spare(player)? {
        player.story.upkeep.camp.stowed = Some(Instant::now());
        return Ok(None);
    }
    let since = *player.story.upkeep.camp.to_chest.get_or_insert_with(Instant::now);
    if since.elapsed() < WALK && !travel::walk_up(player, host, &chest, BY.0, BY.1, "the camp's chest")? {
        return Ok(Some(Step::Acted("walking up to the camp's chest".into())));
    }
    log_info!(LOG, "{host} opens the camp's chest to lay in it what the party has no use for");
    player.bridge.use_item(host, &chest, "bg3bot_chest")?;
    (player.story.upkeep.camp.opened, player.story.upkeep.camp.laid) = (Some(Instant::now()), None);
    Ok(Some(Step::Acted("opened the camp's chest".into())))
}

/// What is to be done with a container's window that is up.
pub(crate) enum Window {
    /// it is not the camp's chest's: emptied as any container's is
    Other,
    /// the camp's chest's, on show still
    Held(Step),
    /// the camp's chest's, with the things laid in it and seen: to be closed
    Close,
}

/// A container's window is up and was on show for a moment: where the host opened the camp's chest a moment ago, it is the chest's,
/// and nothing is taken out of it: the things the party has no use for are laid in it, the window is left on show with them, and
/// is closed.
pub(crate) fn window(player: &mut Player) -> Result<Window, BridgeError> {
    if player.story.upkeep.camp.opened.is_none_or(|at| at.elapsed() >= THE_CHESTS) {
        return Ok(Window::Other);
    }
    let Some(laid) = player.story.upkeep.camp.laid else {
        let (Some(chest), Some(host)) = (player.pack.chest.clone(), player.story.host().map(str::to_string)) else { return Ok(Window::Close) };
        // (Laid in already, where the window was slow to come up.)
        let count = if player.story.upkeep.camp.stowed.is_some_and(|at| at.elapsed() < THE_CHESTS) { 0 } else { crate::play::pack::stow(player, &chest)? };
        log_info!(LOG, "{host} lays {count} things the party has no use for in the camp's chest, its window open");
        player.story.upkeep.camp.laid = Some(Instant::now());
        return Ok(Window::Held(Step::Acted("laid the spare things in the open chest".into())));
    };
    if laid.elapsed() < ON_SHOW {
        return Ok(Window::Held(Step::Waited("the camp's chest is on show".into())));
    }
    (player.story.upkeep.camp.to_chest, player.story.upkeep.camp.stowed) = (None, Some(Instant::now()));
    Ok(Window::Close)
}

/// The bed of the camp the party is in that lies nearest `from`, of those on the stage (a bedroll by day, a bed by night).
fn bed(player: &mut Player, from: Pos) -> Result<Option<String>, BridgeError> {
    let asks: Vec<Value> = BEDS.iter().flat_map(|b| [json!({ "query": "GetPosition", "args": [b, null, null, null] }), json!({ "query": "IsOnStage", "args": [b, null] })]).collect();
    let answers = player.bridge.batch(&asks)?;
    let at = |k: usize| -> Option<Pos> {
        let a = answers.get(k)?.get("args")?.as_array()?;
        Some([a.get(1)?.as_f64()?, a.get(2)?.as_f64()?, a.get(3)?.as_f64()?])
    };
    let staged = |k: usize| answers.get(k).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64) == Some(1);
    Ok(nearest(BEDS.iter().enumerate().filter(|(i, _)| staged(2 * i + 1)).filter_map(|(i, b)| at(2 * i).map(|p| (*b, p))), from).map(str::to_string))
}

/// The nearest to `from` of the `beds` (each with where it lies) within [`IN_CAMP`].
fn nearest<'a>(beds: impl Iterator<Item = (&'a str, Pos)>, from: Pos) -> Option<&'a str> {
    beds.map(|(b, p)| (flat_distance(p, from), b)).filter(|(d, _)| *d <= IN_CAMP).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, b)| b)
}

/// Has the host walk up to a bed of the camp to end the day at: the step while it walks, None once it stands by one, or where the
/// camp has none to walk to (the day is then ended as its button ends it).
pub(super) fn to_bed(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.story.upkeep.camp.lain.is_some_and(|at| at.elapsed() < BED_AGAIN) {
        return Ok(None);
    }
    let Some(from) = player.bridge.position(host)? else { return Ok(None) };
    let going = match player.story.upkeep.camp.to_bed.clone() {
        Some(going) => going,
        None => {
            let Some(found) = bed(player, from)? else { return Ok(None) };
            log_info!(LOG, "the camp's night: {host} goes to bed at {found}");
            let going = (found, Instant::now());
            player.story.upkeep.camp.to_bed = Some(going.clone());
            going
        }
    };
    if going.1.elapsed() < WALK && !travel::walk_up(player, host, &going.0, BY.0, BY.1, "the camp's bed")? {
        return Ok(Some(Step::Acted("walking up to the bed".into())));
    }
    Ok(None)
}

/// Ends the day: by lying down on the bed the host walked up to, where it stands by it, else as the camp's button does.
pub(super) fn lie_down(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    let bed = player.story.upkeep.camp.to_bed.take().map(|(bed, _)| bed);
    if let Some(bed) = bed {
        if player.bridge.distance(host, &bed)?.is_some_and(|d| d <= BY.1) {
            log_info!(LOG, "the camp's night: {host} lies down on {bed}");
            player.bridge.use_item(host, &bed, "bg3bot_bed")?;
            player.story.upkeep.camp.lain = Some(Instant::now());
            return Ok(());
        }
    }
    player.bridge.raise("EndTheDayRequested", &[json!(host)])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bed_gone_to_is_the_nearest_of_the_camp_the_party_is_in() {
        let beds = [("far", [-644.0, 0.0, -188.0]), ("near", [-830.0, 0.0, -70.0]), ("nearer", [-828.0, 0.0, -74.0])];
        assert_eq!(nearest(beds.iter().copied(), [-827.0, 0.0, -75.0]), Some("nearer"));
        assert_eq!(nearest(beds.iter().copied(), [0.0, 0.0, 0.0]), None);
    }

    #[test]
    fn every_bed_of_the_table_is_listed_once_with_its_guid() {
        for (i, bed) in BEDS.iter().enumerate() {
            assert!(bed.rsplit_once('_').is_some_and(|(_, guid)| guid.len() == 36), "{bed}");
            assert!(!BEDS[..i].contains(bed), "{bed} twice");
        }
    }
}
