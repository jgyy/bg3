//! Enemies beside the way of a quest's walk, fought as the party comes past them.
//!
//! The hunts over a land come after its quests, and went back over the same ground for them: 666 metres of the 2,775 of the hunt over the shadow-cursed lands were walked for the second time,
//! 2026-12-27, past groups a quest's walk had led by at thirty metres. Met on the way they pay the same, and sooner ("make sure act 2 get as much exp as possible till level 10 before act 3",
//! "be more efficient" in walking, the user, 2026-12-29).

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use super::{order, strength, survey, travel, LOG};
use crate::bridge::osi::{flat_distance, Pos, Sighting};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::budget;
use crate::play::story::explore::{self, areas::aside};
use crate::play::story::walkthrough::{Goal, Ground, Objective};
use crate::play::story::{chart, party};
use crate::play::{Player, Step};

/// How far off a group may stand to be gone at in passing, in metres, and how far above or below.
const BESIDE: (f64, f64) = (60.0, 10.0);
/// How many more metres, at most, are walked for one or two of them, and how many more for each beyond those, up to what in all: a group of thirteen paid 1,190 points in two minutes, a lone one
/// ninety.
const MORE: (f64, f64, f64) = (60.0, 15.0, 200.0);
/// How many metres fewer it must cost from farther along the way to be left till then.
const LATER: f64 = 10.0;
/// From how far the fight begins, about.
const MEETS: f64 = 20.0;
/// How long the party may take to come to blows with it.
const COMES: Duration = Duration::from_secs(45);
/// How often it is looked for.
const LOOKS: Duration = Duration::from_millis(1500);
/// How many of the nearest are measured by the walk to them in one look.
const MEASURED: usize = 3;
/// What share of its hit points each of the party has at least, and what share of their spell slots all have together, to go out of the way for a fight.
const FIT: (f64, f64) = (0.65, 0.4);
/// What the look round is called (one name with [`super::beyond`]'s, which looks at the same enemies: each other name looks round afresh).
pub(super) const ALL_ABOUT: &str = "what stands about";

/// What the fights by the way remember.
#[derive(Debug, Clone, Default)]
pub(super) struct Beside {
    /// the enemy gone at now, and since when
    going: Option<(String, Instant)>,
    /// when one was last looked for
    looked: Option<Instant>,
    /// those not to be had by the way (no short walk leads to them, or the party did not come to blows with them in time)
    left: BTreeSet<String>,
}

/// Goes at the enemies beside the way of `o`; None when there are none worth it.
pub(crate) fn step(player: &mut Player, who: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    let Some(level) = player.state.level.clone() else { return Ok(None) };
    if !aside::leaves_room(player, o, &level, Goal::Hunt) {
        player.story.hunt.beside.going = None;
        return Ok(None);
    }
    let (name, since) = match player.story.hunt.beside.going.clone() {
        Some(going) => going,
        None => {
            if player.story.hunt.beside.looked.is_some_and(|t| t.elapsed() < LOOKS) {
                return Ok(None);
            }
            player.story.hunt.beside.looked = Some(Instant::now());
            let Some(from) = player.bridge.position(who)? else { return Ok(None) };
            let Some((prey, more, many)) = chosen(player, who, &level, from)? else { return Ok(None) };
            log_info!(LOG, "{}: {} (level {}, {many} of them) stands by the way: gone at now, {more:.0} m more of a walk", o.name, prey.name, prey.level);
            let hunt = &mut player.story.hunt;
            (hunt.prey, hunt.nearest, hunt.no_way, hunt.shots) = (Some(prey.name.clone()), None, 0, 0);
            (prey.name, Instant::now())
        }
    };
    player.story.hunt.beside.going = Some((name.clone(), since));
    // (Beaten, or no fair prey any more: on with the quest at once.)
    let (host_level, party) = (player.bridge.level(who)?.unwrap_or(1), strength(player)?);
    let stands = player.story.hunt.prey.as_deref() == Some(name.as_str()) && player.story.hunt.kept(host_level, party, &player.state.dead).is_some();
    let late = since.elapsed() > COMES;
    let step = if stands && !late { order(player, who, ALL_ABOUT)? } else { None };
    if step.is_none() || player.story.hunt.prey.as_deref() != Some(name.as_str()) {
        let hunt = &mut player.story.hunt;
        hunt.beside.left.insert(name);
        hunt.beside.going = None;
        hunt.prey = None;
        player.story.last_order = None;
    }
    Ok(step)
}

/// How many more metres are walked at the most for a group of `many`.
fn worth(many: usize) -> f64 {
    let (few, each, most) = MORE;
    #[allow(clippy::cast_precision_loss)]
    let more = few + each * many.saturating_sub(2) as f64;
    more.min(most)
}

/// Whether the party is fit to go out of its way for a fight.
fn fit(player: &mut Player) -> Result<bool, BridgeError> {
    let (mut left, mut full) = (0.0, 0.0);
    for member in party(player)? {
        let (hp, most) = (player.bridge.hitpoints(&member)?.unwrap_or(0), player.bridge.max_hitpoints(&member)?.unwrap_or(1));
        #[allow(clippy::cast_precision_loss)]
        if (hp as f64) < FIT.0 * most as f64 {
            return Ok(false);
        }
        let (has, rested) = budget::slots(player, &member)?;
        left += has;
        full += rested;
    }
    Ok(left >= FIT.1 * full)
}

/// The enemy nearest to the way under way whose group the party can beat, with how many more metres it takes to go at it now and how many they are; None when there is none, or the way comes nearer
/// to it farther on.
fn chosen(player: &mut Player, who: &str, level: &str, from: Pos) -> Result<Option<(Sighting, f64, usize)>, BridgeError> {
    let Some(ahead) = chart::ahead(player, from) else { return Ok(None) };
    if !travel::together(player, who) || !aside::open(player, who, level, Goal::Hunt)? {
        return Ok(None);
    }
    survey(player, who, from, ALL_ABOUT, Ground::Anywhere)?;
    let (host_level, party) = (player.bridge.level(who)?.unwrap_or(1), strength(player)?);
    let hunt = &player.story.hunt;
    let mut near: Vec<(Sighting, Pos, f64)> = hunt
        .fair_ones(host_level, party, &player.state.dead, 1.0)
        .into_iter()
        .filter(|s| !hunt.beside.left.contains(&s.name))
        .filter_map(|s| Some((s.at?, s)))
        .filter(|(at, _)| flat_distance(*at, from) <= BESIDE.0 && (at[1] - from[1]).abs() <= BESIDE.1)
        .filter_map(|(at, s)| {
            let (more, later) = aside::costs(&ahead, from, at, MEETS);
            (more <= worth(hunt.group(&s).len()) && later + LATER > more).then_some((s, at, more))
        })
        .collect();
    if near.is_empty() || !fit(player)? {
        return Ok(None);
    }
    near.sort_by(|a, b| a.2.total_cmp(&b.2));
    for (prey, at, more) in near.into_iter().take(MEASURED) {
        let walk = chart::walk_length(player, who, from, at)?;
        // (By the walk itself, and without a jump: a wall between makes a long way of a short one.)
        let more = more + 2.0 * (walk.unwrap_or(f64::INFINITY) - flat_distance(from, at)).max(0.0);
        let many = player.story.hunt.group(&prey).len();
        if more <= worth(many)
            && !explore::off_limits(player, level, at)
            && !travel::ladder::left_behind(player, at)
            && chart::on_foot(player, who, from, at)?
            && !super::petrified(player, &prey.name)?
        {
            return Ok(Some((prey, more, many)));
        }
        if more > 2.0 * worth(many) {
            player.story.hunt.beside.left.insert(prey.name);
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_group_is_worth_a_longer_way_than_a_lone_one() {
        assert!(worth(1) <= 60.0 && worth(1) < worth(6) && worth(6) < worth(13));
        assert!(worth(100) <= 200.0, "and no group a journey");
    }
}
