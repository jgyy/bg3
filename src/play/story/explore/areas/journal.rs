//! The quests of the game's journal the party completes (the user's rule, 2026-12-17: "i want all quests to be completed").
//!
//! Each act's walkthrough lists its quests ([`Quest`], joined in [`QUESTS`]) with the steps of the line that bring each about and the step
//! that takes the chance away. Before that step is taken the journal is asked: a quest still open sends the party back for its steps, as
//! an area not set foot in does ([`super::gate`]). A quest that closes while the party plays without any of the endings it is to have was
//! lost: the save from before is loaded for it ([`lost`]).

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::gate::{Owed, Save, CLOSES};
use super::LOG;
use crate::bridge::BridgeError;
use crate::play::story::walkthrough::{ledger, progress, Objective, BACK_OVER_THE_BRIDGE, MAIN_LINE, QUESTS};
use crate::play::Player;
use crate::{log_info, log_warning};

/// A quest of the journal, and what of the line completes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Quest {
    /// its name in the game's files, which the story's questions know it by
    pub(crate) id: &'static str,
    /// its title in the journal
    pub(crate) title: &'static str,
    /// the objective of the line that takes the chance away
    pub(crate) before: &'static str,
    /// the objectives that bring it about, in order (the last of them done: it ended as it is to)
    pub(crate) by: &'static [&'static str],
}

/// How often the journal is asked.
const LOOK_EVERY: Duration = Duration::from_secs(15);
/// How many saves are loaded for one quest lost again and again before it is let be.
const RELOADS: u32 = 4;
/// How long a gate holds for quests whose every step was tried, all of them tried over and over meanwhile, before it lets them go. (Three hours was
/// three hours of the party walking from the pool to the Last Light and back, 2026-12-20: "the game is wasting time roaming back and forth"; each round
/// takes three minutes and brings what the first two did not.)
const HOLDS: Duration = Duration::from_secs(30 * 60);
/// What a quest's name is kept under among what the gates let go and what saves were loaded for.
const KEPT_AS: &str = "quest:";

/// What is known of the journal.
#[derive(Debug, Clone, Default)]
pub(crate) struct Book {
    /// when it was last asked
    looked: Option<Instant>,
    /// the quests closed, each with whether it ended as it is to
    closed: BTreeMap<&'static str, bool>,
    /// the quests seen open in this game (one that closes later closed under the party's hands)
    open: BTreeSet<&'static str>,
    /// the quests told to be open though all that brings them about is done
    spent: BTreeSet<&'static str>,
    /// since when a gate holds with nothing left to try, and for which quests
    held: Option<(Instant, Vec<String>)>,
    /// the acts whose quests were told of before their last step ([`ledger::tell`])
    told: BTreeSet<&'static str>,
}

/// All the quests the line completes.
fn quests() -> impl Iterator<Item = &'static Quest> {
    QUESTS.into_iter().flatten()
}

/// The steps of all the quests, by name.
#[cfg(test)]
pub(crate) fn all_steps() -> impl Iterator<Item = &'static str> {
    quests().flat_map(|quest| quest.by.iter().copied())
}

/// The name a quest is kept under in the memory's lists.
fn kept_as(quest: &Quest) -> String {
    format!("{KEPT_AS}{}", quest.id)
}

/// The name a companion's own quest bears where that companion is the hero (Wyll's, `ORI_COM_Wyll`, is `ORI_Avatar_Wyll` for Wyll
/// the hero: asked by its companion's name it never closed); any other quest's own.
fn hero_id(id: &str) -> String {
    id.strip_prefix("ORI_COM_").map_or_else(|| id.to_string(), |rest| format!("ORI_Avatar_{rest}"))
}

/// Whether the objective `name` is one a quest ends with as it is to: the last that brings it about, or one that takes somebody's thanks for it.
fn ends(quest: &Quest, name: &str) -> bool {
    quest.by.last() == Some(&name) || quest.by.contains(&name) && name.contains("thanks")
}

/// Whether a yes-or-no question was answered with a yes.
fn yes(answer: &Value) -> bool {
    answer.get("ok").and_then(Value::as_bool).unwrap_or(false) && answer.get("args").and_then(Value::as_array).and_then(|a| a.last()).and_then(Value::as_i64) == Some(1)
}

/// Asks the journal, now and then, how each quest stands.
fn look(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    if player.story.explore.visits.book.looked.is_some_and(|t| t.elapsed() < LOOK_EVERY) {
        return Ok(());
    }
    let asked: Vec<&'static Quest> = quests().filter(|quest| !player.story.explore.visits.book.closed.contains_key(quest.id)).collect();
    // (Each by its name, and by the one it bears where its companion is the hero.)
    let asks: Vec<Value> = asked.iter().flat_map(|quest| [quest.id.to_string(), hero_id(quest.id)].map(|id| json!({ "query": "QuestIsClosed", "args": [id, null] }))).collect();
    let answers = player.bridge.batch(&asks)?;
    let closed: Vec<&'static Quest> = answers.chunks(2).zip(&asked).filter(|(answer, _)| answer.iter().any(yes)).map(|(_, quest)| *quest).collect();
    for quest in closed {
        // (Told by the objective that brings it about last: the journal's own steps go unanswered, `QuestUpdateIsUnlocked` failing whatever
        // it is asked, and every quest that closed was taken for one lost: Ansur, beaten twice, was undone twice, 2026-12-17.)
        // (Or by any that takes somebody's thanks: Barcus's closed Wulbren's rescue before Wulbren's own were heard, it was taken for one lost, and the save
        // from before it was loaded, 2026-12-23.)
        let mut won = false;
        for o in MAIN_LINE.iter().filter(|o| ends(quest, o.name)) {
            won = won || progress::done(player, host, o.level, o)?;
        }
        player.story.explore.visits.book.closed.insert(quest.id, won);
        if player.story.explore.visits.book.open.contains(quest.id) {
            log_info!(LOG, "the quest {} is closed: {}", quest.title, if won { "completed" } else { "not as it was to end" });
        }
    }
    let book = &mut player.story.explore.visits.book;
    if book.looked.is_none() {
        let left: Vec<&str> = quests().filter(|quest| !book.closed.contains_key(quest.id)).map(|quest| quest.title).collect();
        log_info!(LOG, "the journal: {} of {} quests completed, {} still open: {}", book.closed.values().filter(|won| **won).count(), quests().count(), left.len(), left.join(", "));
        // (And beside it what Steam has of the game's achievements.)
        player.steam.refresh();
        // (And what the campaign has earned of them by itself.)
        if let Some(host) = player.story.host().map(str::to_string) {
            player.steam.catch_up(&player.bridge, &host)?;
        }
    }
    player.story.explore.visits.book.looked = Some(Instant::now());
    Ok(())
}

/// The objectives that bring `quest` about and could be taken up: neither done nor waiting for something, each with whether it was given
/// up.
fn steps(player: &mut Player, host: &str, level: &str, quest: &Quest) -> Result<Vec<(&'static Objective, bool)>, BridgeError> {
    let mut out = Vec::new();
    for o in quest.by.iter().filter_map(|name| MAIN_LINE.iter().find(|o| o.name == *name)) {
        if progress::open(player, host, level, o)? {
            out.push((o, player.story.given_up.contains_key(o.name)));
        }
    }
    Ok(out)
}

/// Whether every step that brings `quest` about is done.
fn all_done(player: &mut Player, host: &str, quest: &Quest) -> Result<bool, BridgeError> {
    for o in quest.by.iter().filter_map(|name| MAIN_LINE.iter().find(|o| o.name == *name)) {
        if !progress::done(player, host, o.level, o)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The steps of the quests the journal has not closed, nor the gates let go.
pub(crate) fn steps_left(player: &Player) -> Vec<&'static str> {
    let visits = &player.story.explore.visits;
    quests().filter(|quest| !visits.book.closed.contains_key(quest.id) && !visits.let_go.contains(&kept_as(quest))).flat_map(|quest| quest.by.iter().copied()).collect()
}

/// The quests still open that `before` is not to be taken without, the party in the land `here`.
pub(super) fn owed(player: &mut Player, here: &str, before: &str) -> Result<Vec<Owed>, BridgeError> {
    let Some(host) = player.story.host().map(str::to_string) else { return Ok(Vec::new()) };
    look(player, &host)?;
    let mut out = Vec::new();
    // (None holds up a Dark Urge, whose campaign is for the achievements only it can have: `urge::goes_by`.)
    if player.story.lead.urge {
        return Ok(out);
    }
    let mut told = std::mem::take(&mut player.story.explore.visits.book.told);
    let heard = ledger::tell(player, &host, before, &mut told);
    player.story.explore.visits.book.told = told;
    heard?;
    for quest in quests().filter(|quest| quest.before == before) {
        let visits = &player.story.explore.visits;
        if visits.book.closed.contains_key(quest.id) || visits.let_go.contains(&kept_as(quest)) {
            continue;
        }
        let steps = steps(player, &host, here, quest)?;
        // (Nor for one whose every step is done and which the journal keeps open all the same: nothing is left that would close it. Valeria, freed by a party that had not heard of the murder yet,
        // said nothing of it and was gone, and the boat was held while the party set out on a walk of 700 m for an old sword, 2026-12-26.)
        if steps.is_empty() && all_done(player, &host, quest)? {
            if player.story.explore.visits.book.spent.insert(quest.id) {
                log_warning!(LOG, "the quest {} is still open though all that brings it about is done: nothing is held for it", quest.title);
            }
            continue;
        }
        // (The land of the first step that can be taken up: what comes after it, in another land, has its turn at the next look.)
        let first = steps.iter().find(|(_, given_up)| !given_up).or(steps.first()).map(|(o, _)| *o);
        out.push(Owed {
            what: format!("the quest {}", quest.title),
            land: first.map_or("", |o| o.level),
            deadline: CLOSES.iter().position(|(name, _)| *name == before).unwrap_or(CLOSES.len()),
            tried_out: steps.iter().all(|(_, given_up)| *given_up),
            brought_by: quest.by,
        });
    }
    Ok(out)
}

/// Whether a quest still open has a step in `land` that can be taken up.
pub(crate) fn owed_in(player: &mut Player, host: &str, level: &str, land: &str) -> Result<bool, BridgeError> {
    look(player, host)?;
    for quest in quests() {
        let visits = &player.story.explore.visits;
        if visits.book.closed.contains_key(quest.id) || visits.let_go.contains(&kept_as(quest)) {
            continue;
        }
        if steps(player, host, level, quest)?.iter().any(|(o, given_up)| o.level == land && !given_up) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The quests still open that the step `before` would close, as they are kept once let go of.
pub(super) fn left(player: &Player, before: &str) -> Vec<String> {
    let visits = &player.story.explore.visits;
    if player.story.lead.urge {
        return Vec::new();
    }
    quests().filter(|quest| quest.before == before && !visits.book.closed.contains_key(quest.id)).map(kept_as).filter(|name| !visits.let_go.contains(name)).collect()
}

/// The quests still open that the step `before` would close and that have a step to be taken up now ([`left`], less those whose every step waits for something that
/// is not so yet: the prison's rescue for a party short of the prison's level, which sat the party at the pool for three hours, its given-up steps taken up
/// again each time round and the whole cursed land walked over and over, 2026-12-20: "the game is wasting time roaming back and forth").
pub(super) fn takeable(player: &mut Player, before: &str) -> Result<Vec<String>, BridgeError> {
    let names = left(player, before);
    let Some(host) = player.story.host().map(str::to_string) else { return Ok(names) };
    let level = player.state.level.clone().unwrap_or_default();
    // (What lies in another act's lands is not held for once the journey there was made: nothing the party does where it stands brings it, and it stood at the Nightsong's door for a quest of the
    // Underdark, 2026-12-25.)
    let sent = super::gate::sent_back(player, before);
    let mut out = Vec::new();
    for quest in quests().filter(|quest| quest.before == before && names.contains(&kept_as(quest))) {
        let steps = steps(player, &host, &level, quest)?;
        if !steps.is_empty() && (!sent || steps.iter().any(|(o, _)| progress::act_of(o.level) == progress::act_of(&level))) {
            out.push(kept_as(quest));
        }
    }
    Ok(out)
}

/// Whether a gate still holds for the quests `left`, everything having been tried: for a long while yet after it first did, what brings them
/// about taken up again at once. (Let go of after two tries, the boat left with the dragon's quest open two minutes after the party had
/// turned away from its door, 2026-12-17.)
pub(super) fn held_out(player: &mut Player, left: &[String]) -> bool {
    if left.is_empty() {
        return false;
    }
    let book = &mut player.story.explore.visits.book;
    let since = match book.held.take() {
        Some((since, same)) if same == left => since,
        _ => Instant::now(),
    };
    book.held = Some((since, left.to_vec()));
    if since.elapsed() >= HOLDS {
        return false;
    }
    log_info!(LOG, "{} held for, {} s by now: their steps are taken up again", left.join(", "), since.elapsed().as_secs());
    for quest in quests().filter(|quest| left.contains(&kept_as(quest))) {
        for name in quest.by {
            player.story.given_up.remove(name);
        }
    }
    player.story.given_up.remove(BACK_OVER_THE_BRIDGE);
    true
}

/// A quest lost: what it is called, how many saves were loaded for it before, and the save kept from before the step that closes it.
pub(crate) struct Lost {
    /// its title
    pub(crate) title: &'static str,
    /// how many saves were loaded for it before this
    pub(crate) times: u32,
    /// the save from before the step that takes the chance away, where one is kept
    pub(crate) before: Option<Save>,
}

/// A quest that closed while the party played, without any of the endings it is to have, or is closed so still in the save loaded to have it
/// back. Each is told once; one lost [`RELOADS`] times is let be.
pub(crate) fn lost(player: &mut Player) -> Result<Option<Lost>, BridgeError> {
    if player.state.level.is_none() || player.state.in_dialog() {
        return Ok(None);
    }
    let Some(host) = player.story.host().map(str::to_string) else { return Ok(None) };
    look(player, &host)?;
    let visits = &mut player.story.explore.visits;
    for quest in quests() {
        match visits.book.closed.get(quest.id) {
            None => {
                visits.book.open.insert(quest.id);
                if visits.sought == Some(quest.id) {
                    visits.sought = None;
                }
            }
            Some(won) => {
                let sought = visits.sought == Some(quest.id);
                if !visits.book.open.remove(quest.id) && !sought || *won {
                    continue;
                }
                // (One the gate before its last chance went on without is no loss to load a save for: the pool's gate let go of the Blood of Lathander, every
                // step of it tried and tried again, the party stepped into the pool, the story closed the quest there, and the save from before the pool was
                // loaded for it, the party walking into the pool again and losing it again, 2026-12-20: "why is the save reverted again? fix it".)
                if visits.let_go.contains(&kept_as(quest)) {
                    if sought {
                        visits.sought = None;
                    }
                    log_warning!(LOG, "the quest {} closed unfinished: the gate before it had gone on without it, and no save is loaded for it", quest.title);
                    continue;
                }
                let times = visits.reloads.entry(kept_as(quest)).or_insert(0);
                if *times >= RELOADS {
                    log_warning!(LOG, "the quest {} was lost again, {RELOADS} saves loaded for it: let be", quest.title);
                    visits.sought = None;
                    continue;
                }
                *times += 1;
                let times = *times - 1;
                visits.sought = Some(quest.id);
                return Ok(Some(Lost { title: quest.title, times, before: visits.before.get(quest.before).copied() }));
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_companions_quest_is_known_by_the_heros_name_too() {
        assert_eq!(hero_id("ORI_COM_Wyll"), "ORI_Avatar_Wyll");
        assert_eq!(hero_id("CTY_Main"), "CTY_Main");
    }

    #[test]
    fn every_quest_is_brought_about_by_steps_of_the_line_before_its_chance_is_gone() {
        let at = |name: &str| MAIN_LINE.iter().position(|o| o.name == name);
        let mut ids = BTreeSet::new();
        for quest in quests() {
            assert!(ids.insert(quest.id), "{}: listed once", quest.id);
            assert!(!quest.by.is_empty(), "{}", quest.title);
            let end = at(quest.before).unwrap_or_else(|| panic!("{}: {} is of the line", quest.title, quest.before));
            for name in quest.by {
                assert!(at(name).unwrap_or_else(|| panic!("{}: {name} is of the line", quest.title)) < end, "{}: {name} comes before {}", quest.title, quest.before);
            }
        }
    }

    #[test]
    fn a_rescue_is_over_as_it_is_to_with_the_first_thanks_heard() {
        let of = |id: &str| quests().find(|quest| quest.id == id).unwrap();
        let gnomes = of("MOO_GnomeRescue");
        assert!(ends(gnomes, "take Barcus's thanks at the Last Light Inn") && ends(gnomes, "take Wulbren's thanks at the Last Light Inn"));
        assert!(!ends(gnomes, "open the gnomes' cell"), "the cell open, they are not out yet");
        let rolan = of("HAV_FindRolan");
        assert!(ends(rolan, "send Rolan back to the Last Light Inn") && !ends(rolan, "save Rolan from the shadows on the battlefield"), "the last step alone");
        assert!(!ends(rolan, "hear Rolan's thanks with his brother and sister back"), "another quest's");
    }

    #[test]
    fn an_answer_is_a_yes_only_where_it_says_so() {
        assert!(yes(&json!({ "ok": true, "args": ["WYR_Clown", 1] })));
        assert!(!yes(&json!({ "ok": true, "args": ["WYR_Clown", 0] })));
        assert!(!yes(&json!({ "ok": false })));
    }
}
