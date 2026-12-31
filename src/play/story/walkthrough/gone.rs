//! Steps done with whatever their own test says: a talk whose speaker is dead or the host (nobody is there to talk to), and a side matter done by coming to a place, once the
//! party came to it. And the other way about, a step found not done again: held off a moment, as what tells it done may flicker.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::allies::{hope, ANSUR_DOWN};
use super::progress::{done, holds};
use super::{Done, Goal, Objective, GALE, MAIN_LINE};
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::story::NULL_GUID;
use crate::play::Player;
use crate::{log_debug, log_info};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.story");

/// Whether `o` is a talk with somebody who is dead (the host walked up to the body of Benryn, "ask the freed Benryn whom he looks for", and back
/// again for minutes: the quest's steps could never be reached, and the step's own done-test knew nothing of his death, 2026-12-20): a talk of that
/// kind is done with, whatever its own test says, as no dead man answers. (A conversation with the dead by a spell is the corpse's own
/// business, `play::dead`.)
pub(super) fn nobody_to_talk_to(player: &Player, o: &Objective) -> Result<bool, BridgeError> {
    match o.goal {
        // (Nor does anybody talk with oneself: in Wyll's own playthrough the party's talk with Wyll was asked for twice, 2026-12-23.)
        Goal::Talk(who) => Ok(player.story.host.as_deref().is_some_and(|host| same(host, who)) || player.bridge.is("IsDead", who)?),
        _ => Ok(false),
    }
}

/// How long an objective before the one pursued, done when that one was taken up, must be found not done before the party turns
/// back to it.
const REOPEN_HOLDS: Duration = Duration::from_secs(5);

/// The objective pursued, kept on where `o`, at `i` of the line and before it, was done when it was taken up and is found not done
/// only a moment: what tells it done may flicker. (In the Wyrmway the host's step onto the sanctum's teleporter read as being out of
/// the Wyrmway for a moment: back to its torches the party went, and through the teleporter again, and so on until it was given
/// up, Ansur with it, 2026-12-17.)
pub(super) fn held_back(player: &mut Player, host: &str, level: &str, i: usize, o: &'static Objective) -> Result<Option<&'static Objective>, BridgeError> {
    // (One that waits for what it needs is not turned back to: nothing is held for it.)
    if let Some(need) = o.needs.filter(|_| o.optional) {
        if !holds(player, host, level, need)? {
            return Ok(None);
        }
    }
    let cur = player.story.current().filter(|cur| cur.name != o.name && cur.level == level && !player.story.given_up.contains_key(cur.name));
    let Some(cur) = cur.filter(|cur| MAIN_LINE.iter().position(|m| m.name == cur.name).is_some_and(|j| j > i)) else {
        player.story.reopened = None;
        return Ok(None);
    };
    // (Nor is anything held for what the step just done has brought forth, a moment late: the mound by the ferry was dug up, the party forty metres on its way to the cable car by the time it
    // was let turn to the chest that came out of it, 2026-12-29.)
    let brought_forth = player.story.previous.and_then(super::branches::step_named).is_some_and(|last| o.needs.is_some_and(|need| *need == last.done));
    // (An objective that waits for its journey by the map does nothing while it is kept on: the party stood still for as long as an
    // earlier objective was found not done, 2026-12-19: "characters are not moving". It goes on meanwhile only if it does something.)
    // (Nor does a deed nobody is to see, refused a moment ago for somebody who looks on: the party stood three minutes before Tolna's door after a load,
    // 2026-12-26: "characters not moving fix it".)
    let watched = cur.unwatched && crate::play::story::target(&cur.goal).is_some_and(|what| !player.story.loot.locks.may_pick(what));
    // (Nor what was pursued before a save was loaded: the save is from before it, and what is found not done is not done. Back before the Wyrmway's last trials the party was off by the map to
    // the city within a second, twice, by the step that closes the Wyrmway for good, 2026-12-26.)
    let loaded = player.loaded_at.is_some_and(|at| at.elapsed() < REOPEN_HOLDS * 2);
    // (Nor in the camp what the party did not come there for: come for Wyll, whom the submersible is taken with, it was held to the talk before that step, left the camp again with nobody changed,
    // and came back, eight times in two minutes, 2026-12-30.)
    let come_for = crate::play::story::roster::in_camp_for(player, host).is_some_and(|step| step != cur.name);
    if watched || loaded || brought_forth || come_for || player.story.waypoints.owed.owes(cur.name) {
        player.story.reopened = None;
        return Ok(None);
    }
    // (The hold is timed for the one kept on, not for the earlier objective found not done: two of them found not done by turns
    // restarted it at every step, and it never ran out.)
    let since = match player.story.reopened {
        Some((name, since)) if name == cur.name => since,
        _ => {
            log_debug!(LOG, "{}: found not done again a moment ago: {} goes on meanwhile", o.name, cur.name);
            player.story.reopened = Some((cur.name, Instant::now()));
            Instant::now()
        }
    };
    if done(player, host, level, cur)? {
        player.story.reopened = None;
        return Ok(None);
    }
    // (Not started again once it ran out: only a quiet spell, with no earlier objective found not done, starts the next one.)
    if since.elapsed() >= REOPEN_HOLDS {
        return Ok(None);
    }
    Ok(Some(cur))
}

/// The Lower City's last look round, for a party that comes to it before Ansur: into the areas no errand led into, and over none of the ground between them again.
pub(crate) const AREAS_LEFT: &str = "walk what is left of the Lower City";

/// What is let be while the party is on its way to the end of the story: the city's side matters, but for the steps of the quests still open.
#[derive(Debug, Default)]
pub(super) struct Homeward {
    /// whether the party is on that way
    on: bool,
    /// the steps of the quests still open in the journal
    quests: Vec<&'static str>,
    /// whether the party is in the Upper City on that way: of its steps [`SEWERS`] alone are let be, the others lead to the end
    upper: bool,
    /// whether the campaign is played for its quests: nothing but roaming is let be then
    all: bool,
}

/// The Upper City's steps that lead to nothing but a place looked over: its sewers, whose bars cost the host a fall and the party's wizard every slot on the way to
/// the last battle, 2026-12-23.
const SEWERS: [&str; 2] = ["break the rusted bars of the sewers", "go down into the Upper City's sewers"];

impl Homeward {
    /// Whether `o` is let be: no step the story needs, none that leads out of a place or of where the party is held, none of the House of Hope's (asked for by the user, 2026-12-23), none
    /// of Dame Aylin's quarrel with Lorroakan (she stood in his tower, waiting for the party, as it made for the boat), none of a quest still open, nor the way to one over the bridge (the user, the same day:
    /// "just finish up quests and wyll playthrough").
    pub(super) fn lets_be(&self, o: &Objective) -> bool {
        if self.upper {
            return SEWERS.contains(&o.name);
        }
        // (With Ansur down the party left his hall without Balduran's helmet, and Shadowheart's parents and the shops before the last fight were next to be passed over, 2026-12-26.)
        if self.all {
            return self.on && matches!(o.goal, Goal::Explore | Goal::Hunt | Goal::Busk);
        }
        self.on && o.optional && !o.held && !o.passage && ![hope::LINE, super::allies::TOWER, super::city::TRIP].into_iter().flatten().any(|step| step.name == o.name) && !self.quests.contains(&o.name)
    }
}

/// Whether the party is on its way to the end of the story: the third act's last achievement to be won on the way (Ansur's) is behind it. From then on the city's
/// side matters are let be, but for the quests still open. (The three quarters of an hour after his fall went on a quarter of an hour of shopping, a clown's strewn limbs and the
/// Counting House's vaults, 2026-12-23: "characters still roaming around ... be more efficient or focus on chasing remaining steam achievements".)
pub(super) fn homeward(player: &mut Player, host: &str, level: &str) -> Result<Homeward, BridgeError> {
    if !matches!(level, "CTY_Main_A" | "BGO_Main_A" | "END_Main") || !holds(player, host, level, &ANSUR_DOWN)? {
        return Ok(Homeward::default());
    }
    if level == "END_Main" {
        return Ok(Homeward { upper: true, ..Homeward::default() });
    }
    Ok(Homeward { on: true, upper: false, all: player.story.lead.quests, quests: crate::play::story::explore::areas::journal::steps_left(player) })
}

/// How long the way to Gale at Mystra's shrine, given up, is let be.
const WAITS_ON: Duration = Duration::from_secs(10 * 60);

/// Whether what `o` takes is in the pack of a companion who is not along: theirs as much as the party's, there is nothing to go for till they come along again. (Dribbles' arm and head were
/// Gale's to carry, at Mystra's shrine then: the two steps were taken up and given up in turn, twice a second for half a minute, the party standing in a cellar, 2026-12-31.)
pub(super) fn with_one_away(player: &Player, o: &Objective) -> Result<bool, BridgeError> {
    let Goal::Take(item) = o.goal else { return Ok(false) };
    if item.starts_with('~') {
        return Ok(false);
    }
    let owner = player.bridge.query("GetInventoryOwner", &[serde_json::json!(item), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(serde_json::Value::as_str).map(str::to_string));
    let ours = |owner: &String| {
        let camp = crate::play::story::company::COMPANY.iter().map(|(_, who)| *who);
        camp.chain([GALE, super::SHADOWHEART, super::LAEZEL, super::WYLL, super::KARLACH, super::ASTARION]).any(|who| same(who, owner))
    };
    let Some(owner) = owner.filter(ours) else { return Ok(false) };
    Ok(!player.bridge.in_party(&owner)?)
}

/// How near Mystra's statue Gale waits for the party, in metres, and how long he is given to get there from the camp.
const BY_THE_SHRINE: f64 = 40.0;
/// (See [`BY_THE_SHRINE`].)
const ON_HIS_WAY: Duration = Duration::from_secs(45);

/// The steps that lead somebody who follows the party to a place: not done, and he follows. (Toobin, on his way to the Foundry's switchboard, was left out of the count for some unseen ground beside
/// it, and then led off to a trader five hundred metres away for potions, which no escort goes for, 2026-12-30.)
const ESCORTS: [&str; 1] = ["bring Toobin to the switchboard"];

/// What comes before the line's order: the way of whoever follows the party, what the camp was come to for, then what presses in the Dark Urge's story.
pub(super) fn pressing(player: &mut Player, host: &str, level: &str) -> Result<Option<&'static Objective>, BridgeError> {
    for o in MAIN_LINE.iter().filter(|o| o.level == level && ESCORTS.contains(&o.name)) {
        if !player.story.given_up.contains_key(o.name) && !done(player, host, level, o)? {
            return Ok(Some(o));
        }
    }
    // (What the camp was come to for is seen through, whatever else could be done now: the round over the bridge does not hold the Wyrmway's torches, the pigeons were chosen in the camp in their
    // place, and the party went in and out of it nine times in two minutes with nobody changed: "still a lot of back and forth walking fix it", the user, 2026-12-30.)
    if let Some(for_it) = crate::play::story::roster::in_camp_for(player, host).and_then(super::branches::step_named).filter(|o| o.level == level) {
        if !player.story.given_up.contains_key(for_it.name) && !done(player, host, level, for_it)? {
            return Ok(Some(for_it));
        }
    }
    // (And out of Tolna's office by the map, before anybody of the shop looks in at its open door.)
    if let Some(out) = super::branches::step_named(super::allies::gale::OUT_OF_THE_OFFICE).filter(|o| o.level == level) {
        if out.needs.map_or(Ok(true), |need| holds(player, host, level, need))? && !done(player, host, level, out)? && !player.story.given_up.contains_key(out.name) {
            return Ok(Some(out));
        }
    }
    // (To Gale, who has gone ahead to Mystra's shrine with whatever of the party's he carries: Dribbles' arm was gone after a hundred metres to him, as if it had yet to be found, 2026-12-31.)
    if level == "CTY_Main_A" && ahead_of_us(player)? {
        if let Some(shrine) = super::branches::step_named(super::allies::gale::TO_MYSTRA) {
            // (Given up a while ago for his not being at home, he waits there all the same.)
            let let_be = player.story.given_up.get(shrine.name).is_some_and(|(at, _)| at.elapsed() < WAITS_ON);
            if !let_be && !done(player, host, level, shrine)? {
                player.story.given_up.remove(shrine.name);
                return Ok(Some(shrine));
            }
        }
    }
    super::urge::pressing(player, host, level)
}

/// Whether Gale has gone ahead to Mystra's shrine and waits there, out of the party: nobody asks him along, nor goes to camp for him. (Asked twice over as he walked out of the camp, he answered
/// nobody, the party standing by for twenty seconds, 2026-12-31.)
///
/// Not where he only is said to: back over the bridge with the camp he stood in it, 1,877 m from the shrine, and the party used the statue four times for its own four words, "Leave." the answer to
/// each, 2026-12-31 ("dialogue is repeating fix it", the user). He is asked along from the camp then, as for any other step.
pub(crate) fn ahead_of_us(player: &mut Player) -> Result<bool, BridgeError> {
    use super::allies::gale::{GALE_AHEAD, MYSTRA_STATUE};
    if !player.story.lead.quests || player.state.level.as_deref() != Some("CTY_Main_A") || player.bridge.in_party(GALE)? || !player.bridge.flag(GALE_AHEAD, NULL_GUID)? {
        player.story.shrines.gale_off = None;
        return Ok(false);
    }
    if player.bridge.distance(GALE, MYSTRA_STATUE)?.is_some_and(|d| d < BY_THE_SHRINE) {
        player.story.shrines.gale_off = None;
        return Ok(true);
    }
    Ok(player.story.shrines.gale_off.get_or_insert_with(Instant::now).elapsed() < ON_HIS_WAY)
}

/// Whether a passage done by `done` is a way into some place, not one out of it. (Where the nearest step is taken first, a later one given up does not tell that the party is past it: with
/// Ethel fled to her lair the hatch to the Zhentarim, chosen ten seconds before, was passed over for the goblins' temple, 455 m off, 2026-12-26.)
pub(super) fn leads_in(done: &Done) -> bool {
    match *done {
        Done::Far(..) => false,
        Done::Either(a, b) | Done::Both(a, b) => leads_in(a) && leads_in(b),
        _ => true,
    }
}

/// Whether `done` is told by where the party stands, and it stands so now: an alternative of the test, never one of two that must both hold.
fn stands_by(player: &mut Player, host: &str, done: &Done) -> Result<bool, BridgeError> {
    Ok(match *done {
        Done::Near(obj, r) => player.bridge.distance(host, obj)?.is_some_and(|d| d <= r),
        // (All of the party were there a moment ago, as the test held: the host's place tells it now, a little more widely.)
        Done::AllNear(obj, r) | Done::Looked(obj, r) => player.bridge.distance(host, obj)?.is_some_and(|d| d <= r + 2.0),
        Done::Either(a, b) => stands_by(player, host, a)? || stands_by(player, host, b)?,
        _ => false,
    })
}

/// The party goes on from `o`, found done: where `o` is a side matter done by standing at a place and the host stands there, it stays done wherever the party goes
/// next. (Such a step was done only while the host stood there: the spot the Masons' map marks, 3 m wide, was walked to, left for the exploring as the wall behind it
/// had been given up, found not done 15 m off and walked to again, every four seconds for as long as the bot ran, 2026-12-20: "the game is looping too fix it".)
pub(crate) fn note_come_to(player: &mut Player, host: &str, o: &'static Objective) -> Result<(), BridgeError> {
    // (What was struck down is gone, and with it what it did to the ground about: the turrets of the Selûnite outpost silent, the ways kept off the ground they had
    // swept for ten minutes more, and a dozen of the Underdark's quests were put off as a journey away, 2026-12-23.)
    if matches!(o.goal, Goal::Attack(_)) {
        crate::play::story::travel::harm::safe_again(player);
    }
    // (Out of Tolna's office once for each time the vault below it was gone down to: the tower's portal is eight metres from the book the office is told by, behind its wall, and the party that had
    // come back to it was to leave the office again, and stood there for fifteen seconds, 2026-12-31.)
    let out = super::allies::gale::OUT_OF_THE_OFFICE;
    if o.goal == Goal::Use(super::act3::TO_VAULT) {
        go_again(player, out);
    }
    let again = super::act1::side::forge::INTO_THE_CAVE.contains(&o.name);
    if o.optional && !o.stays && !o.held && !again && !player.story.came_to.contains_key(o.name) && (o.name == out || stands_by(player, host, &o.done)?) {
        if let Some(next) = still_ahead(player, host, o)? {
            log_info!(LOG, "{}: come to, and not done with before what it leads to: {next}", o.name);
            return Ok(());
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        player.story.came_to.insert(o.name, now);
        log_info!(LOG, "{}: come to: done with, wherever the party goes next", o.name);
    }
    Ok(())
}

/// What the way in `o` was gone through for, where that can be done and is neither done nor given up: the way in after it in the line. (The hatch down to the Zhentarim's hideout was done with
/// as the party stood in the cellar; it left for a fight 400 m off, and the hideout with its two quests was never to be come back to, 2026-12-26.)
fn still_ahead(player: &mut Player, host: &str, o: &Objective) -> Result<Option<&'static str>, BridgeError> {
    // (Nor before what is done only down there: the cloister left once for a trader, forty metres short of Viconia, was done with, and Shadowheart's own quest with it, 2026-12-30.)
    for next in
        MAIN_LINE.iter().filter(|m| m.level == o.level && m.name != o.name && !matches!(m.goal, Goal::Shop(_) | Goal::Explore | Goal::Hunt) && m.needs.is_some_and(|needs| asks_for(needs, &o.done)))
    {
        let settled = player.story.given_up.contains_key(next.name) || player.story.came_to.contains_key(next.name);
        if !settled && next.needs.map_or(Ok(true), |needs| holds(player, host, next.level, needs))? && !holds(player, host, next.level, &next.done)? {
            return Ok(Some(next.name));
        }
    }
    let Some(next) = after(o).filter(|next| next.passage && !player.story.given_up.contains_key(next.name)) else { return Ok(None) };
    let open = match next.needs {
        Some(needs) => holds(player, host, next.level, needs)?,
        None => true,
    };
    Ok((open && !holds(player, host, next.level, &next.done)?).then_some(next.name))
}

/// Whether `needs` holds only where `done` does.
fn asks_for(needs: &Done, done: &Done) -> bool {
    needs == done || matches!(needs, Done::Both(a, b) if asks_for(a, done) || asks_for(b, done))
}

/// Whether `o` is a step done only about some place, which the party does not leave for an errand elsewhere. (At Nocturne's side in the cloister the party was off by the map to the city's
/// diabolist for potions, and past Viconia's fight, 2026-12-30.)
pub(crate) fn bound_to_a_place(o: &Objective) -> bool {
    let mut places = Vec::new();
    if let Some(needs) = o.needs {
        stood_near(needs, &mut places);
    }
    !places.is_empty()
}

/// Whether `o` is a round of the shops that leaves the party free to go to any of the land's.
pub(crate) fn shops_about(o: &Objective) -> bool {
    matches!(o.goal, Goal::Shop(_)) && !bound_to_a_place(o)
}

/// Whether the party only comes through the place `o` is the way out of, on its way to a later step of the round over the land `level`: that way is not taken then. (Down the Elfsong's hatch
/// for the sewers' Bhaalists, it was called back up the cellar's stairs, to go down the hatch again, 2026-12-28.)
pub(super) fn comes_through(player: &Player, level: &str, o: &Objective) -> bool {
    let Some((under_way, _)) = player.story.current.filter(|_| o.passage && !o.hurried && !super::act1::nearest::gathers(player, o)) else { return false };
    let round: Vec<&str> = super::act1::nearest::ordered(player, level).into_iter().map(|(_, o)| o.name).collect();
    comes_later(&round, under_way, o.name)
}

/// Whether `this` stands after `that` in the round.
fn comes_later(round: &[&str], this: &str, that: &str) -> bool {
    let at = |name: &str| round.iter().position(|step| *step == name);
    matches!((at(this), at(that)), (Some(this), Some(that)) if this > that)
}

/// The step the line goes on with after `o`, a way into some place: what it is gone through for.
pub(super) fn after(o: &Objective) -> Option<&'static Objective> {
    MAIN_LINE.iter().skip_while(|m| m.name != o.name).nth(1).filter(|next| o.passage && next.level == o.level)
}

/// Whether the party came to the place `o` is done by coming to (see [`note_come_to`]).
pub(super) fn came_to(player: &Player, o: &Objective) -> bool {
    player.story.came_to.contains_key(o.name)
}

/// Takes the mark off `name` (see [`note_come_to`]): its step is taken up again with the rest of what a journey back takes up.
pub(super) fn go_again(player: &mut Player, name: &str) {
    player.story.came_to.remove(name);
}

/// A game saved at `made` (seconds of the calendar) is loaded: what the party came to since, it has not come to in that game.
pub(super) fn rewind(player: &mut Player, made: u64) {
    player.story.came_to.retain(|_, at| *at <= made);
}

impl crate::play::story::Story {
    /// The side matters done by coming to a place, each with when the party came to it (seconds of the calendar), to be kept across runs.
    pub fn came_to_kept(&self) -> BTreeMap<String, u64> {
        self.came_to.iter().map(|(name, at)| (name.to_string(), *at)).collect()
    }

    /// Takes over the places a run before this one came to.
    pub fn restore_came_to(&mut self, kept: &BTreeMap<String, u64>) {
        self.came_to = kept.iter().filter_map(|(name, at)| super::branches::step_named(name).map(|o| (o.name, *at))).collect();
    }
}

/// Adds to `places` what `done` is told by standing near.
pub(super) fn stood_near(done: &Done, places: &mut Vec<&'static str>) {
    match done {
        Done::Near(obj, _) | Done::AllNear(obj, _) | Done::Looked(obj, _) => places.push(obj),
        Done::Either(a, b) | Done::Both(a, b) => {
            stood_near(a, places);
            stood_near(b, places);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::MAIN_LINE;
    use super::*;

    #[test]
    fn an_escort_is_a_step_of_the_line_that_keeps_the_party_together() {
        for name in ESCORTS {
            assert!(MAIN_LINE.iter().any(|o| o.name == name && o.stays && o.sleepless), "{name}");
        }
    }

    #[test]
    fn a_way_in_is_told_from_a_way_out() {
        let step = |name: &str| MAIN_LINE.iter().find(|o| o.name == name).unwrap_or_else(|| panic!("no step {name}"));
        assert!(leads_in(&step("go down the hatch in the barn at Waukeen's Rest").done) && leads_in(&step("slide the Zhentarim's wardrobe aside").done));
        assert!(!leads_in(&step("leave the owlbear's cave").done) && !leads_in(&step("come back up from the hag's lair").done));
    }

    #[test]
    fn the_way_into_the_cloister_is_not_done_with_before_viconia_is() {
        let step = |name: &str| MAIN_LINE.iter().find(|o| o.name == name).unwrap_or_else(|| panic!("no step {name}"));
        let (down, fight, shop) = (step("go down into the Cloister of Sombre Embrace"), step("fight Viconia for Shadowheart"), step("buy from Nocturne in the cloister"));
        assert!(fight.needs.is_some_and(|needs| asks_for(needs, &down.done)));
        assert!(!step("ask leave at the House of Grief").needs.is_some_and(|needs| asks_for(needs, &down.done)));
        assert!(!shops_about(shop) && shops_about(step("buy from the Lower City's shops")));
    }

    #[test]
    fn a_party_that_comes_through_is_not_called_out() {
        let round = ["open the cask", "come back up", "stop the Bhaalists"];
        assert!(comes_later(&round, "stop the Bhaalists", "come back up"), "on its way to a later step");
        assert!(!comes_later(&round, "open the cask", "come back up"), "it is through with the cellar");
        assert!(!comes_later(&round, "come back up", "come back up") && !comes_later(&round, "elsewhere", "come back up"));
    }

    #[test]
    fn of_the_upper_city_the_sewers_alone_are_let_be_on_the_way_home() {
        let upper = Homeward { upper: true, ..Homeward::default() };
        let left: Vec<_> = MAIN_LINE.iter().filter(|o| o.level == "END_Main" && upper.lets_be(o)).map(|o| o.name).collect();
        assert_eq!(left, SEWERS);
        assert!(!MAIN_LINE.iter().any(|o| Homeward::default().lets_be(o)), "nothing is let be before");
    }
}
