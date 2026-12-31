//! What the story keeps of the talks it asks for: the answers the walkthrough wishes for, and how far a talk has come.

use std::time::{Duration, Instant};

use super::chart::{watchers, Watcher};
use super::walkthrough::Objective;
use super::{Done, Goal, Story, ALWAYS_AVOID, ALWAYS_PREFER, LOG};
use crate::bridge::osi::{same, Pos};
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::state::GameState;
use crate::play::{Player, Step};

/// How long the party stands by somebody before it walks round into their sight, and how long it stands there before it does so again.
const UNSEEN: Duration = Duration::from_secs(3);
/// How far before somebody the party goes to stand to be seen, in metres.
const IN_VIEW: f64 = 3.0;
/// The cosine of the widest angle to where somebody looks at which the party stands before them.
const BEFORE_THEM: f64 = 0.8;

/// Where to stand to be seen by `watcher`, who looks away from `at`; None where one stands before them already.
fn before(watcher: &Watcher, at: Pos) -> Option<Pos> {
    let ahead = [-watcher.yaw.to_radians().sin(), -watcher.yaw.to_radians().cos()];
    let (dx, dz) = (at[0] - watcher.at[0], at[2] - watcher.at[2]);
    let off = dx.hypot(dz).max(0.01);
    let faced = (dx * ahead[0] + dz * ahead[1]) / off;
    (faced < BEFORE_THEM).then(|| [watcher.at[0] + ahead[0] * IN_VIEW, watcher.at[1], watcher.at[2] + ahead[1] * IN_VIEW])
}

/// The party has come to stand by `obj`, whom `o` is about, and the story has not begun its scene: many of its scenes begin as the one they are about
/// sees the party (`_GLO_SpotPlayers.txt`), and one come up to from behind sees nobody (Orin at her altar, 2026-12-22: the party stood behind
/// her back for a minute). So the party walks round to stand before them.
pub(super) fn by_them(player: &mut Player, who: &str, o: &Objective, obj: &str) -> Result<Step, BridgeError> {
    if let Some(step) = super::orders::stalled(player, o) {
        return Ok(step);
    }
    let stood = player.story.stand.seen.is_some_and(|(since, _)| since.elapsed() >= UNSEEN);
    let turned = matches!(player.story.sequence, Some((name, _, at)) if name == o.name && at.elapsed() < UNSEEN);
    if stood && !turned && player.bridge.is("IsCharacter", obj)? {
        player.story.sequence = Some((o.name, 0, Instant::now()));
        let at = player.bridge.position(who)?;
        let spot = watchers(player, &[obj])?.first().zip(at).and_then(|(watcher, at)| before(watcher, at));
        let spot = spot.map(|spot| player.bridge.valid_position(spot, 1.5, who)).transpose()?.flatten();
        if let Some(spot) = spot {
            log_info!(LOG, "{}: {who} walks round to where {obj} looks", o.name);
            super::travel::walk_to(player, who, spot, "bg3bot_seen")?;
            return Ok(Step::Acted(format!("{}: before their eyes", o.name)));
        }
    }
    Ok(Step::Waited(format!("{}: by them", o.name)))
}

/// Who is to speak to somebody that is an animal, or what is done first.
pub(super) enum Tongue {
    /// it is no animal
    NoAnimal,
    /// this one of the party speaks to it
    Of(String),
    /// this is done first
    Step(Step),
}

/// Readies one of the party to speak to `npc`, whom `who` has come up to for `o`, where it is an animal: `who`, if it has the tongue of animals or can come by it, else whoever of the others does,
/// walked right up too. (The walkthrough's talks were the host's alone, and the blue jay of the monastery's trail, which answers nobody else, was left out of three campaigns with a barbarian of
/// the wild heart in the party, 2026-12-27.)
pub(super) fn to_an_animal(player: &mut Player, o: &Objective, who: &str, npc: &str) -> Result<Tongue, BridgeError> {
    use crate::play::talkers::{animal, ready_for_animal, Ready};
    if !animal(player, npc)? {
        return Ok(Tongue::NoAnimal);
    }
    let mut members = super::party(player)?;
    members.sort_by_key(|member| !same(member, who));
    let speaker = match ready_for_animal(player, &members)? {
        Ready::First(step) => return Ok(Tongue::Step(step)),
        Ready::Speaker(speaker) => speaker,
    };
    if !same(&speaker, who) && !super::travel::walk_up(player, &speaker, npc, super::TALK_NEAR, super::TALK_RANGE, o.name)? {
        if !super::travel::walk_up_stalled(player, &speaker, npc) {
            return Ok(Tongue::Step(Step::Acted(format!("walking {speaker}, who speaks with animals, up to {npc}"))));
        }
        log_info!(LOG, "{}: {speaker} gets no nearer {npc}: {who} speaks to it", o.name);
        return Ok(Tongue::Of(who.to_string()));
    }
    Ok(Tongue::Of(speaker))
}

/// How often the party goes to camp for one objective's talk with somebody waiting there.
const CAMP_TALKS: usize = 2;
/// How far off somebody out of the party stands to be taken as waiting in camp (each level's camp lies off its map, hundreds of metres
/// from any ground of it), in metres.
const IN_CAMP_FAR: f64 = 300.0;
/// Set on everybody who is in the party's camp (the duke, Dame Aylin, as well as the companions).
const IN_CAMP: &str = "CAMP_GLO_State_InCamp_161b7223-039d-4ebe-986f-1dcd9a66733f";
/// How near in camp the one the party came to hear stands to be walked up to, in metres.
const CAMP_NEAR: f64 = 60.0;
/// How long the way to camp may take once it is ordered: nothing else is looked for on the objective meanwhile. (The talk with Dame Aylin was given up, "no walk
/// comes near", three seconds after the party set out for camp to have it, 2026-12-24.)
const WAY_TO_CAMP: std::time::Duration = std::time::Duration::from_secs(8);
/// How near a talk is begun from, in metres.
const TALK_FROM: f64 = 4.5;

/// How often the party went to camp for `o`, or talked to whom it is about there.
fn heard(player: &Player, o: &Objective) -> usize {
    player.story.camp_talks.iter().filter(|n| **n == o.name).count()
}

/// Where `bound`, the objective's target, waits in camp and the party is not there: to camp, where they are talked to ([`in_camp`]), at most
/// [`CAMP_TALKS`] times. The step, if the way there was taken.
pub(super) fn to_camp(player: &mut Player, screen: &Screen, host: &str, o: &Objective, bound: &str) -> Result<Option<Step>, BridgeError> {
    let under_way = player.story.camp_talks.last() == Some(&o.name) && player.story.camp_visit.is_some_and(|t| t.elapsed() < WAY_TO_CAMP);
    if under_way && !player.state.in_camp(host) && !player.bridge.distance(host, bound)?.is_some_and(|d| d <= IN_CAMP_FAR) {
        return Ok(Some(Step::Waited(format!("{}: on the way to camp", o.name))));
    }
    if heard(player, o) >= CAMP_TALKS || player.state.in_camp(host) || player.bridge.distance(host, bound)?.is_some_and(|d| d <= IN_CAMP_FAR) {
        return Ok(None);
    }
    // (One not asked along yet is met where they stand, however far that is.)
    let companion = crate::play::party::camp_candidates(host, player.story.lead).iter().any(|c| same(c, bound)) && super::company::of_the_team(player, bound)?;
    if !(companion || player.bridge.flag(IN_CAMP, bound)?) || player.bridge.in_party(bound)? || !super::upkeep::click(player, screen, "GoToCampItem")? {
        return Ok(None);
    }
    log_info!(LOG, "{}: {bound} waits in camp: to camp, to hear them", o.name);
    player.story.camp_talks.push(o.name);
    player.story.camp_visit = Some(Instant::now());
    player.travel.walk = None;
    Ok(Some(Step::Acted(format!("{}: to camp", o.name))))
}

/// [`to_camp`] for a talk, before any way to them is looked for from here. (There is none to a camp, and a side matter no way leads to is
/// left at once: the duke was never heard out, and the way to the wyrm under the city, which hangs on his word, never taken up, 2026-12-22.)
pub(super) fn waits_in_camp(player: &mut Player, screen: &Screen, host: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    let Goal::Talk(target) = o.goal else { return Ok(None) };
    if player.state.in_combat() || player.state.in_dialog() {
        return Ok(None);
    }
    to_camp(player, screen, host, o, target)
}

/// In camp, the one the objective is to talk to is walked up to and talked to where they are there, whether or not they show they have
/// something to say (Halsin back from his portal showed nothing, and the party left camp unheard), and whatever the party came to camp
/// for: at most [`CAMP_TALKS`] talks for the objective. The step, if one was taken.
pub(super) fn in_camp(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    let Some(o) = player.story.current() else { return Ok(None) };
    let Goal::Talk(target) = o.goal else { return Ok(None) };
    if heard(player, o) > CAMP_TALKS * 2 || player.state.in_dialog() || !player.bridge.distance(host, target)?.is_some_and(|d| d < CAMP_NEAR) {
        return Ok(None);
    }
    if !super::travel::walk_up(player, host, target, super::TALK_NEAR, TALK_FROM, o.name)? {
        return Ok(Some(Step::Acted(format!("{}: walking up to {target} in camp", o.name))));
    }
    log_info!(LOG, "{}: talking to {target} in camp", o.name);
    player.story.camp_talks.push(o.name);
    player.story.own_words();
    player.bridge.talk(target, host)?;
    Ok(Some(Step::Acted(format!("{}: talked to {target} in camp", o.name))))
}

/// How many talks an optional objective is given to come about (one that has nothing to say yet answers none: each
/// try stands the party a while).
const TALK_TRIES: u32 = 2;
/// How many an optional one is where the last try opened a conversation: a companion has several pending to have before the hub is shown (Karlach's
/// engine, then the gift asked in it, 2026-12-21), and each try has one.
const OPEN_TALK_TRIES: u32 = 6;
/// How many a main one is (Cora Highberry thanked the party for five minutes on end, what was wanted of her long done, 2026-12-16).
const MAIN_TALK_TRIES: u32 = 12;
/// How many any one is where the last try was a remark and no answer was offered to it: that is all they have to say now. (Wyll told Karlach "I will find you" twelve times over, a minute and
/// a half: "now stuck talking to wyll", the user, 2026-12-24.)
const REMARK_TRIES: u32 = 2;

/// How many talks others of the party spoke over are not counted, one after another.
const SPOKEN_OVER: u32 = 3;

/// How soon after the objective's thing was used a talk is the one that use began.
const OF_ITS_USE: Duration = Duration::from_secs(60);
/// How often the same answers are left with nothing said before the step they came up for is given up: once where a thing was used for it, twice where somebody was asked, whose mood may pass.
const LEFT_UNSAID: (usize, usize) = (1, 2);

impl Story {
    /// Gives up the side matter whose thing, or somebody, had nothing to say for it: its answers were left by the way out for the `times`-th time, no other given since it began (`said`: when
    /// the last answer before this one was). (Mystra's altar offered its words, an offering and "Leave." four times in twelve seconds, Gale not there: "dialogue is repeating fix it", the user,
    /// 2026-12-31.)
    pub(crate) fn left_unsaid(&mut self, times: usize, said: Option<Instant>) {
        let Some(o) = self.current().filter(|o| o.optional && !o.rethrown && o.retries == 0) else { return };
        let (begun, most) = match o.goal {
            Goal::Use(_) if self.uses.0 == o.name => (self.used_at, LEFT_UNSAID.0),
            Goal::Talk(_) => (self.asked_to_talk, LEFT_UNSAID.1),
            _ => return,
        };
        if times >= most && begun.is_some_and(|at| at.elapsed() < OF_ITS_USE && said.is_none_or(|said| said < at)) {
            log_info!(LOG, "{}: nothing in its talk but the way out: given up", o.name);
            self.give_up(o.name);
        }
    }

    /// How many talks the objective pursued is given to come about, an `optional` one or not, by what the last one was.
    pub fn talk_tries(&self, optional: bool) -> u32 {
        let answered = self.asked_to_talk.zip(self.menu.as_ref()).is_some_and(|(asked, menu)| menu.seen >= asked);
        match (self.talk_began(), optional) {
            (true, _) if !answered => REMARK_TRIES,
            (_, false) => MAIN_TALK_TRIES,
            (true, true) => OPEN_TALK_TRIES,
            (false, true) => TALK_TRIES,
        }
    }

    /// The answers the walkthrough wants picked (texts to prefer) and avoided, for the dialog running now.
    pub fn dialog_wishes(&self, state: &GameState) -> (Vec<&'static str>, Vec<&'static str>) {
        let mut avoid = ALWAYS_AVOID.to_vec();
        // (Somebody of the party had spoken up on the way, and the objective's own talk began before that was over and done with: the drider was answered as Shadowheart had been, "Thank you - let's
        // go.", the convoy joined and the save loaded, 2026-12-30. What is said to them is said in their own talk.)
        let spoken_up = self.errand == Some(crate::play::talkers::WISHES) && !state.dialogs.values().any(|d| crate::play::dialog::idle_chat(d));
        if let Some(wished) = self.errand.filter(|_| !spoken_up) {
            // An errand (a companion to raise) has its own answers to look for.
            return (wished.to_vec(), avoid);
        }
        let mut prefer = match self.current() {
            Some(o) => {
                avoid.extend_from_slice(o.avoid);
                o.prefer.to_vec()
            }
            None => Vec::new(),
        };
        if spoken_up {
            prefer.extend_from_slice(crate::play::talkers::WISHES);
        }
        prefer.extend_from_slice(ALWAYS_PREFER);
        (prefer, avoid)
    }

    /// A talk of the objective's own is asked for: what is said to whoever had a word to say of their own accord holds no more. (Astarion spoke up as he came along, and for half a minute after it
    /// the talks begun with him for the Emperor's gift were answered as that one was: "Leave.", six times, 2026-12-29.)
    pub(super) fn own_words(&mut self) {
        if self.errand == Some(crate::play::talkers::WISHES) {
            self.errand = None;
        }
    }

    /// Whether the conversations met now are the objective's own (a companion to recruit, someone to talk to, an
    /// errand's): those are seen through; any other is left when a way out is offered.
    pub fn in_talks(&self) -> bool {
        self.errand.is_some() || self.current().is_some_and(|o| matches!(o.goal, Goal::Talk(_) | Goal::Take(_)) || matches!(o.done, Done::InParty(_)))
    }

    /// Whether the conversation left just now, not for the first time running, is one the party asked for itself for the talk it is about: nobody turns it back
    /// there, they have no more to say, and that talk is asked for no more. (Jaheira and Art Cullagh, whose one answer left was "Leave.", were asked six times
    /// each, with a journey by the map in between for being "turned back": "characters seems stuck", 2026-12-23.)
    ///
    /// Nor is it turned back by a talk its own use of the objective's thing began. (The sword in its stone, both rolls lost, had "Leave." left to say; the fourth time it was said the
    /// party went off by the map, out of the Underdark and into sixteen goblins, 2026-12-27.)
    pub fn heard_out(&mut self) -> bool {
        let of_use = self.current().is_some_and(|o| o.name == self.uses.0 && matches!(o.goal, Goal::Use(_) | Goal::UseOnce(_)));
        if of_use && self.used_at.zip(self.dialog_seen).is_some_and(|(used, seen)| seen >= used && seen.duration_since(used) < OF_ITS_USE) {
            return true;
        }
        let own = self.talk_began() && self.current().is_some_and(|o| o.name == self.talks.0 && matches!(o.goal, Goal::Talk(_)));
        if own {
            self.talks.1 = self.talks.1.max(OPEN_TALK_TRIES);
        }
        own
    }

    /// Whether what the step `name` uses was used within the last `span`.
    pub(crate) fn just_used(&self, name: &str, span: Duration) -> bool {
        self.uses.0 == name && self.used_at.is_some_and(|t| t.elapsed() < span)
    }

    /// Whether the conversation shown since the talk for the step `name` was asked for was another's: whom it is with came into one last at `spoke` (None: into none). Such a talk is no try, a
    /// few times over. (The owlbear's cub was asked twice, and twice the companions had a word with each other instead: its step was given up for nothing, 2026-12-28.)
    pub(super) fn spoken_over(&mut self, name: &'static str, spoke: Option<Instant>) -> bool {
        let others = self.talks.0 == name && self.talk_began() && self.asked_to_talk.is_some_and(|asked| spoke.is_none_or(|at| at < asked));
        let times = if self.talkers.spoken_over.0 == name { self.talkers.spoken_over.1 } else { 0 };
        if !others || times >= SPOKEN_OVER {
            return false;
        }
        self.talkers.spoken_over = (name, times + 1);
        self.talks.1 = self.talks.1.saturating_sub(1);
        true
    }

    /// Whether a dialog ended so little ago that the objective `name` asks for none yet: its own is given a while to be written down, one of an objective done with holds up only the next word,
    /// not the walk to whoever is next. (Two seconds stood after each of seventy-six talks of a day, 2026-12-30.)
    pub(super) fn just_talked(&self, name: &str) -> bool {
        self.dialog_seen.is_some_and(|ended| {
            let own = self.current.is_none_or(|(now, since)| now != name || since <= ended);
            ended.elapsed() < if own { super::orders::TALK_OVER } else { WORD_AFTER }
        })
    }

    /// Whether a conversation has been shown since the last talk was asked for: one that never began lost no roll (the save loaded for it brought the
    /// same moment back three times over, the Emperor's gift asked of three companions on the astral shore, 2026-12-21).
    pub fn talk_began(&self) -> bool {
        self.asked_to_talk.zip(self.dialog_seen).is_some_and(|(asked, seen)| seen >= asked)
    }
}

/// How long after a talk the next one is asked for, with somebody else.
const WORD_AFTER: Duration = Duration::from_millis(300);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::story::walkthrough::MAIN_LINE;

    #[test]
    fn a_talk_holds_up_its_own_objective_only() {
        let now = Instant::now();
        let ago = |ms: u64| now.checked_sub(Duration::from_millis(ms)).expect("the clock runs for longer");
        let mut story = Story { dialog_seen: Some(ago(900)), current: Some(("talk with Halsin", ago(20_000))), ..Story::default() };
        assert!(story.just_talked("talk with Halsin"), "what came of it may not be written down yet");
        story.current = Some(("talk with Scratch", ago(500)));
        assert!(!story.just_talked("talk with Scratch"), "the talk before was another's");
        story.dialog_seen = Some(now);
        assert!(story.just_talked("talk with Scratch"), "a talk begun of itself since");
    }

    #[test]
    fn who_spoke_up_on_the_way_is_answered_in_their_own_talk_only() {
        let drider = MAIN_LINE.iter().find(|o| o.name == "talk the drider out of his lantern").expect("in the line");
        let story = Story { errand: Some(crate::play::talkers::WISHES), current: Some((drider.name, Instant::now())), ..Story::default() };
        let mut state = GameState::default();
        state.dialogs.insert(1, "ShadowHeart_InParty_95ca3833-09d0-5772-b16a-c7a5e9208fe5".into());
        assert_eq!(story.dialog_wishes(&state).0, crate::play::talkers::WISHES.to_vec());
        state.dialogs.insert(1, "SCL_Drider_PlayersAmbush_95ca3833-09d0-5772-b16a-c7a5e9208fe5".into());
        let (prefer, avoid) = story.dialog_wishes(&state);
        assert!(prefer.starts_with(drider.prefer) && avoid.contains(&"let's go"), "the drider's own talk");
    }

    #[test]
    fn one_with_a_bare_remark_to_make_is_not_asked_for_ever() {
        let mut story = Story::default();
        assert_eq!((story.talk_tries(true), story.talk_tries(false)), (TALK_TRIES, MAIN_TALK_TRIES), "no conversation began");
        story.asked_to_talk = Some(Instant::now());
        story.dialog_seen = Some(Instant::now());
        assert_eq!((story.talk_tries(true), story.talk_tries(false)), (REMARK_TRIES, REMARK_TRIES), "Wyll's threat to Karlach at the grove");
    }

    #[test]
    fn who_stands_behind_somebody_walks_round_before_them() {
        // (Turned by 0 degrees one looks towards lesser norths.)
        let watcher = Watcher { at: [10.0, 0.0, 20.0], yaw: 0.0 };
        assert_eq!(before(&watcher, [10.0, 0.0, 18.0]), None);
        let spot = before(&watcher, [10.0, 0.0, 22.0]).unwrap();
        assert!((spot[0] - 10.0).abs() < 1e-9 && (spot[2] - 17.0).abs() < 1e-9, "{spot:?}");
        assert!(before(&watcher, [12.0, 0.0, 20.0]).is_some());
    }
}
