//! The company left in camp is trained there: whoever of it has fallen behind the host is taken into the party for a few minutes,
//! takes the levels due (a companion's are taken from the portrait, which only the party's have) and is dressed and armed from the
//! camp's chest, then stays in camp again and the next one's turn comes. At the end those who walked with the host before are had back.
//!
//! The party never leaves its camp with one in training: whoever is of use in a fight comes along with the host, and all that
//! the others need to be fit for is the day one of them is wanted (a companion's own quest, the last battle).

use std::time::{Duration, Instant};

use serde_json::json;

use super::super::walkthrough::{ASTARION, GALE, HALSIN, JAHEIRA, KARLACH, LAEZEL, MINSC, MINTHARA, SHADOWHEART, WITHERS, WYLL};
use super::super::{gear, interlude, Goal, Objective, Player, Step};
use super::{CAMP_WIDE, LEAVES, LOG};
use crate::bridge::osi::{flat_distance, same};
use crate::bridge::BridgeError;
use crate::play::party::FULL_PARTY;
use crate::{log_info, log_warning};

/// Who is trained in camp, in this order.
const TRAINED: [&str; 10] = [SHADOWHEART, LAEZEL, GALE, KARLACH, ASTARION, WYLL, JAHEIRA, MINTHARA, HALSIN, MINSC];
/// How many levels behind the host one has to be to be trained: each turn takes a minute or two.
const BEHIND: i64 = 3;
/// The highest level there is: with the host there, whoever is not is trained.
const HIGHEST: i64 = 12;
/// How often it is looked whether anybody has fallen behind, in camp and out of it.
const LOOK_EVERY: (Duration, Duration) = (Duration::from_secs(4), Duration::from_secs(90));
/// How long one in training may go without a level taken before they are left as they are (a level's screen takes ten seconds, one
/// that asks for more than the bot can choose a minute and a half).
const NO_LEVEL: Duration = Duration::from_secs(130);

/// One in training.
#[derive(Debug, Clone)]
struct Turn {
    /// who
    who: String,
    /// their level when last looked at, and since when they have had it in the party (None: they have not joined it yet)
    level: (i64, Option<Instant>),
}

/// What the training remembers.
#[derive(Debug, Clone, Default)]
pub(super) struct Drill {
    /// who is in training
    turn: Option<Turn>,
    /// those who walked with the host before the first turn (the host not among them)
    before: Vec<String>,
    /// those whose turn came to nothing, or who were trained as far as could be, at what level of the host's
    had: Vec<(String, i64)>,
    /// those who were asked in camp as often as may be and did not come (Halsin, whose talk offers no way to join, was asked eight times in a row, the host
    /// standing in the conversation, 2026-12-20: "wyll looking conversation ... its the halsen part"), at what level of the host's
    declined: Vec<(String, i64)>,
    /// when it was last looked whether anybody has fallen behind
    looked: Option<Instant>,
}

/// How many levels the host gains before one who declined is asked again.
const DECLINED_FOR: i64 = 3;

/// What is to be done for the training now.
pub(super) enum Now {
    /// this step
    Step(Step),
    /// these are to be of the party, the first of them for their training
    With(Vec<String>),
    /// nothing
    Nothing,
}

impl Drill {
    /// `who` was asked in camp as often as may be and did not come: not asked again until the host has gained [`DECLINED_FOR`] levels.
    pub(super) fn declined(&mut self, who: &str, level: i64) {
        self.declined.retain(|(w, _)| !same(w, who));
        self.declined.push((who.to_string(), level));
    }

    /// Whether `who` declined to come along not long ago, the host being of `level`.
    fn declined_lately(&self, who: &str, level: i64) -> bool {
        self.declined.iter().any(|(w, at)| same(w, who) && level < at + DECLINED_FOR)
    }

    /// `who` does not come, or does not make room: their turn is over, and where it is one of those who walked with the host, the
    /// whole training.
    pub(super) fn refused(&mut self, who: &str, level: i64) {
        match self.turn.take() {
            Some(turn) if same(&turn.who, who) => self.had.push((turn.who, level)),
            Some(turn) => {
                self.had.extend(TRAINED.iter().map(|t| (t.to_string(), level)));
                self.had.push((turn.who, level));
            }
            // (One who walked with the host before and does not come back is not waited for: the camp asks whoever else there is.)
            None => self.before.clear(),
        }
    }
}

/// Whether one of level `level` is far enough behind the host's, `host`, to be trained.
fn behind(level: i64, host: i64) -> bool {
    level < host && (host - level >= BEHIND || host >= HIGHEST)
}

/// Those to be of the party while `who` is trained, `before` having been in it: `who`, and of the others as many as there is room for.
fn company(who: &str, before: &[String]) -> Vec<String> {
    let mut others: Vec<String> = before.iter().filter(|b| !same(b, who)).cloned().collect();
    while others.len() + 2 > FULL_PARTY {
        let out = LEAVES.iter().find_map(|l| others.iter().position(|o| same(o, l))).unwrap_or(0);
        others.remove(out);
    }
    std::iter::once(who.to_string()).chain(others).collect()
}

/// The training's next thing, for an objective that asks for nobody of its own.
pub(super) fn now(player: &mut Player, host: &str, o: &Objective, camped: bool) -> Result<Now, BridgeError> {
    if o.level == interlude::INTERLUDE || !camped && (!matches!(o.goal, Goal::Explore) || player.careful) {
        return Ok(Now::Nothing);
    }
    let Some(level) = player.bridge.level(host)? else { return Ok(Now::Nothing) };
    if let Some(turn) = player.story.roster_of.drill.turn.clone() {
        let with = company(&turn.who, &player.story.roster_of.drill.before);
        if !player.bridge.in_party(&turn.who)? {
            return Ok(Now::With(with));
        }
        if !camped {
            // (Brought out of camp in the middle of it, by a scene: there, whoever is in training is no help.)
            player.story.roster_of.drill.turn = None;
            return Ok(Now::Nothing);
        }
        return train(player, host, turn, level);
    }
    if !camped && !player.story.roster_of.drill.before.is_empty() {
        player.story.roster_of.drill.before.clear();
    }
    // (Nobody new for the Dark Urge: its four are never changed, and what the six in camp could do is asked for by nothing it is after. Lae'zel had made room for
    // Jaheira on the first night in the city, five more to come, 2026-12-24.)
    // (Nor in a campaign played for its quests: whoever is called for one takes the levels due as they join, and is dressed out of the chest then. Karlach and Wyll were had in, one after the
    // other, at level 4, for two minutes of it, to stay in camp again, and there are nine of them: "just tweak any inefficiency via code and faster level up", the user, 2026-12-30.)
    if (player.story.lead.urge || player.story.lead.quests) && player.story.roster_of.drill.before.is_empty() {
        return Ok(Now::Nothing);
    }
    let every = if camped { LOOK_EVERY.0 } else { LOOK_EVERY.1 };
    if player.story.roster_of.drill.before.is_empty() && player.story.roster_of.drill.looked.is_some_and(|t| t.elapsed() < every) {
        return Ok(Now::Nothing);
    }
    player.story.roster_of.drill.looked = Some(Instant::now());
    if let Some((who, has)) = next(player, host, level, camped)? {
        if camped {
            // (Those who walk with the host are dressed first, from all there is.)
            if let Some(step) = gear::in_camp(player, host)? {
                return Ok(Now::Step(step));
            }
        }
        if player.story.roster_of.drill.before.is_empty() {
            let members = super::super::party(player)?;
            // (Nor is Gale had back by a Dark Urge, who walks with Karlach in his place: he was asked along again hungry, and denied a third time, 2026-12-23.)
            let urge = player.story.lead.urge;
            player.story.roster_of.drill.before = members.into_iter().filter(|m| !same(m, host) && !(urge && same(m, GALE))).collect();
        }
        log_info!(LOG, "{who} is of level {has} in camp, the host of {level}: to be trained and fitted out");
        let with = company(&who, &player.story.roster_of.drill.before);
        player.story.roster_of.asks.clear();
        player.story.roster_of.drill.turn = Some(Turn { who, level: (has, None) });
        return Ok(Now::With(with));
    }
    // (Nobody left to train: those who walked with the host are had back, but for one who makes room for whom the round's next steps are played with.)
    let mut before = player.story.roster_of.drill.before.clone();
    if camped && !before.is_empty() {
        let called = super::called(player, host, o)?;
        for who in called.iter().filter(|who| !before.iter().any(|b| same(b, who))).collect::<Vec<_>>() {
            // (Nobody called makes room for another who is.)
            let makes_room = |b: &String| !called.iter().any(|c| same(b, c));
            let out = before.iter().position(|b| makes_room(b) && !LEAVES.iter().any(|l| same(b, l))).or_else(|| before.iter().position(makes_room));
            if let Some(out) = out {
                before[out] = who.to_string();
            }
        }
        player.story.roster_of.drill.before.clone_from(&before);
    }
    for who in &before {
        if !player.bridge.in_party(who)? {
            return Ok(Now::With(before));
        }
    }
    if !before.is_empty() {
        log_info!(LOG, "the company is trained, and those who walk with the host are back");
        player.story.roster_of.drill.before.clear();
    }
    Ok(Now::Nothing)
}

/// Waits for `turn`'s levels to be taken (the level-up screens come before all else), then fits them out.
fn train(player: &mut Player, host: &str, turn: Turn, host_level: i64) -> Result<Now, BridgeError> {
    let who = turn.who.clone();
    let level = player.bridge.level(&who)?.unwrap_or(turn.level.0);
    let since = match turn.level {
        (before, Some(since)) if before == level => since,
        _ => Instant::now(),
    };
    player.story.roster_of.drill.turn = Some(Turn { who: who.clone(), level: (level, Some(since)) });
    if level < host_level && since.elapsed() < NO_LEVEL {
        return Ok(Now::Step(Step::Waited(format!("{who} takes the levels due ({level} of {host_level})"))));
    }
    if let Some(step) = gear::in_camp(player, host)? {
        return Ok(Now::Step(step));
    }
    if level < host_level {
        log_warning!(LOG, "{who} has taken no level for {} s and stays at {level}", NO_LEVEL.as_secs());
    } else {
        log_info!(LOG, "{who} is trained to level {level} and fitted out");
    }
    player.story.roster_of.drill.had.push((who, host_level));
    player.story.roster_of.drill.turn = None;
    Ok(Now::Step(Step::Acted("trained a companion".into())))
}

/// The next to be trained, and their level: one of the company who waits in camp alive, far enough behind the host's `level`, whose
/// turn has not been had at it.
fn next(player: &Player, host: &str, level: i64, camped: bool) -> Result<Option<(String, i64)>, BridgeError> {
    // (The camp lies where Withers stands in it; with the party there, where the host stands.)
    let Some(camp) = player.bridge.position(if camped { host } else { WITHERS })? else { return Ok(None) };
    let who: Vec<&str> = TRAINED
        .iter()
        .copied()
        .filter(|t| !same(t, host) && !player.story.roster_of.drill.had.iter().any(|(w, at)| same(w, t) && *at >= level) && !same(t, HALSIN) && !player.story.roster_of.drill.declined_lately(t, level))
        .collect();
    let asks: Vec<serde_json::Value> = who
        .iter()
        .flat_map(|w| {
            [
                json!({ "query": "GetLevel", "args": [w, null] }),
                json!({ "query": "IsDead", "args": [w, null] }),
                json!({ "query": "IsPartyMember", "args": [w, 0, null] }),
                json!({ "query": "GetPosition", "args": [w, null, null, null] }),
            ]
        })
        .collect();
    let answers = player.bridge.batch(&asks)?;
    let said = |k: usize, at: usize| answers.get(k).and_then(|a| a.pointer(&format!("/args/{at}"))).and_then(serde_json::Value::as_f64);
    for (i, w) in who.iter().enumerate() {
        let k = 4 * i;
        let (Some(has), Some(x), Some(y), Some(z)) = (said(k, 1), said(k + 3, 1), said(k + 3, 2), said(k + 3, 3)) else { continue };
        let here = flat_distance([x, y, z], camp) <= CAMP_WIDE;
        if here && said(k + 1, 1) != Some(1.0) && said(k + 2, 2) != Some(1.0) && behind(has as i64, level) {
            return Ok(Some((w.to_string(), has as i64)));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_who_declined_is_not_asked_again_for_a_few_levels() {
        let mut drill = Drill::default();
        assert!(!drill.declined_lately(HALSIN, 7));
        drill.declined(HALSIN, 7);
        assert!(drill.declined_lately(HALSIN, 7) && drill.declined_lately(HALSIN, 9));
        assert!(!drill.declined_lately(HALSIN, 7 + DECLINED_FOR));
        assert!(!drill.declined_lately(KARLACH, 7));
    }

    #[test]
    fn whoever_is_far_behind_is_trained_and_at_the_top_whoever_is_behind_at_all() {
        assert!(behind(1, 4) && behind(1, 12) && behind(11, 12));
        assert!(!behind(5, 7) && !behind(12, 12) && !behind(7, 5));
    }

    #[test]
    fn one_of_those_who_walk_with_the_host_makes_room() {
        let usual: Vec<String> = [SHADOWHEART, LAEZEL, GALE].map(str::to_string).to_vec();
        assert_eq!(company(KARLACH, &usual), [KARLACH, SHADOWHEART, LAEZEL]);
        assert_eq!(company(KARLACH, &usual[..2]), [KARLACH, SHADOWHEART, LAEZEL]);
        assert_eq!(company(KARLACH, &usual[..1]), [KARLACH, SHADOWHEART]);
    }

    #[test]
    fn one_who_does_not_come_is_left_and_one_who_makes_no_room_ends_it() {
        let turn = || Some(Turn { who: WYLL.into(), level: (1, None) });
        let mut drill = Drill { turn: turn(), before: vec![GALE.into()], ..Drill::default() };
        drill.refused(WYLL, 12);
        assert!(drill.turn.is_none() && drill.had.len() == 1 && !drill.before.is_empty(), "the others are yet to be had back");
        drill.turn = turn();
        drill.refused(GALE, 12);
        assert!(TRAINED.iter().all(|t| drill.had.iter().any(|(w, _)| same(w, t))));
        drill.refused(GALE, 12);
        assert!(drill.before.is_empty());
    }
}
