//! Whoever has something to say: the game puts a "!" over them, and over their marker on the map. Quests are given
//! and handed in so, companions open their stories so. The map's data tells which characters want to talk (their
//! markers' `WantsToTalk`), where each is and who it is; but only of those some twenty metres about, so the story's own tag for
//! it ([`MARKED`]) is asked of the party, the camp's company and whoever else is in camp, however far off they stand. The host
//! walks up to the nearest within reach and asks it to talk, as a player clicks it. The conversation is answered engaging ([`WISHES`]), and each is spoken to once in a
//! while at most.
//!
//! Everybody else the party comes by is spoken to once as well: the story's own people, and anybody the game has a
//! dialog for, animals among them. An animal answers only one who speaks with animals (the game tags that one
//! `PETPAL`, and the animals' dialogs ask the speaker for the tag): so before a talk with one, whoever of the party
//! knows the spell casts it on itself (out of a fight it is a ritual, which costs no slot), else drinks a potion of
//! animal speaking from its own pack, and that one speaks ([`tongue`]).

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::{story, Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.talkers");

/// The answers looked for in a conversation begun because somebody had something to say, the most wished first.
pub const WISHES: &[&str] = &["i'll help", "i can help", "help you", "tell me more", "tell me all", "i'm listening", "what's wrong", "what happened", "accept", "agreed", "of course"];
/// How often the map is looked at for who wants to talk.
const LOOK_EVERY: Duration = Duration::from_secs(4);
/// How near the host somebody wanting to talk is walked up to, in metres.
const NEAR: f64 = 90.0;
/// How near somebody is spoken to whatever the way, and somebody with something to say ("!"), in metres. (The map shows the "!" of those some twenty metres
/// about: whoever wears one is gone to as it is seen. The user, 2026-12-25: "whenever characters have "!" on their head talk to them".)
const AT_HAND: (f64, f64) = (5.0, 25.0);
/// How near the way being walked somebody stands to be spoken to in passing, in metres.
const IN_PASSING: f64 = 4.0;
/// How near the host is before it sets off to somebody by its way who only passes the time of day, in metres. (Gone to from twenty metres, the guards of Wyrm's Rock had walked off by the time the
/// party came, and it walked back to its way, 2026-12-27. The way leads there in any case.)
const PASSED: f64 = 8.0;
/// How much longer than the straight line the walk up to somebody may be to be made in passing: so many times it, and so
/// many metres more.
const ROUND: (f64, f64) = (1.3, 5.0);
/// How long a walk up to somebody may take before they are left for later.
const WALK_TIME: Duration = Duration::from_secs(25);
/// How far from where they stood when set off to somebody may walk before they are not followed any further, in metres.
const WANDERED: f64 = 7.0;
/// How long after speaking to somebody (or failing to) they are left be.
const AGAIN: Duration = Duration::from_secs(20 * 60);
/// How long after being asked to talk in camp somebody who still shows the "!" is heard again (they have another thing to say),
/// and how many times in one stay (a "!" that no talk clears is not to hold the camp for ever).
const CAMP_AGAIN: (Duration, u32) = (Duration::from_secs(6), 4);
/// How long after a talk an animal in camp is left be, though the "!" stands over it still: nothing said to Scratch takes it off him, and he was petted five times running, a walk
/// across the camp each time (2026-12-25).
const BEAST_AGAIN: Duration = Duration::from_secs(900);
/// How often the party itself is looked at for the "!", wherever it is (see [`mates`]).
const MATES_EVERY: Duration = Duration::from_secs(2);
/// The tag the story gives whoever it puts the "!" over, and takes away again once they were heard.
const MARKED: &str = "HAS_EXCLAMATION_DIALOG_e45ea222-a86f-4e00-a1ca-98d8b258b1ce";
/// How many questions [`marked`] asks about each character.
const MARK_ASKS: usize = 4;
/// How long after the party comes to camp the map is given to show who wants a word, before anything else is done there.
const CAMP_SETTLES: Duration = Duration::from_secs(2);
/// How long after asking somebody to talk the conversation is given to begin and end before the wishes are dropped.
const TALK_TIME: Duration = Duration::from_secs(20);
/// How long a conversation asked for is given to begin before anything else is done.
const OPENING: Duration = Duration::from_secs(5);
/// How near the host the people are looked for that are spoken to with everyone, in metres.
const EVERYONE_NEAR: f64 = 30.0;
/// What the walks up to them are for, in the log.
const PURPOSE: &str = "somebody has something to say";
/// The tag of whoever speaks with animals (the spell's status gives it, and the potion's).
const PETPAL: &str = "PETPAL_dc860a81-f3c2-4c1a-ab90-e7583324845c";
/// The tag of the animals.
const BEAST: &str = "BEAST_890b5a2a-e773-48df-b191-c887d87bec16";
/// The spells that let their caster speak with animals until its long rest, as each class, path, invocation or race
/// knows it; out of a fight none costs a slot (a ritual, or no slot at all). (Not the knowledge cleric's, which costs
/// a channelling of divinity.)
const ANIMAL_SPEECH: [&str; 6] = [
    "Shout_SpeakWithAnimals",
    "Shout_SpeakWithAnimals_Ritual",
    "Shout_SpeakWithAnimals_Barbarian",
    "Shout_SpeakWithAnimals_SpiritSeeker",
    "Shout_SpeakWithAnimals_BeastSpeech",
    "Shout_SpeakWithAnimals_ForestGnome",
];
/// The potion of animal speaking.
const ANIMAL_POTION: &str = "CONS_Potion_AnimalSpeaking_A_447ee8a9-9319-4758-9dc7-2d8ba94e45b5";
/// How long a spell cast or a potion drunk for the tongue of animals is given to take before the talk goes on without.
const TONGUE_TAKES: Duration = Duration::from_secs(8);
/// How long after a spell or a potion did not take it is not tried again.
const TONGUE_AGAIN: Duration = Duration::from_secs(10 * 60);

/// What the bot remembers of who wants to talk.
#[derive(Debug, Clone, Default)]
pub struct Talkers {
    /// the objective whose talk others of the party spoke over, and how often in a row
    pub(crate) spoken_over: (&'static str, u32),
    /// when the map was last looked at
    looked: Option<Instant>,
    /// when the party itself was last looked at for the "!"
    mates_looked: Option<Instant>,
    /// how many times running each of the party was gone to for it out of camp, and when last
    mates: BTreeMap<String, (u32, Instant)>,
    /// who is walked up to, and since when
    going: Option<(String, Instant)>,
    /// where the one walked up to stood when the walk to them began
    stood: Option<Pos>,
    /// whether the host has got to the one walked up to
    arrived: bool,
    /// who was spoken to (or could not be got to), and when
    spoken: BTreeMap<String, Instant>,
    /// when the last was asked to talk, while its wishes are on
    asked: Option<Instant>,
    /// the people and animals looked at once for a talk with everyone (spoken to or not worth it: none is looked at
    /// twice)
    chatted: BTreeSet<String>,
    /// those of `chatted` when the game was last saved (a game loaded is back there: who was spoken to before is not
    /// walked up to again after every crash)
    chatted_kept: BTreeSet<String>,
    /// who of the party was last given the tongue of animals (a spell cast, a potion drunk), and when
    tongue_given: Option<(String, Instant)>,
    /// who was asked to talk last
    last: Option<String>,
    /// those whose conversation stuck, never to be asked again (kept through a load)
    stuck: BTreeSet<String>,
    /// those seen off the way, with where they stood: spoken to once the ground is explored (see [`remaining`])
    later: BTreeMap<String, Pos>,
    /// how many times each was gone to for the "!" in this stay in camp
    heard: BTreeMap<String, u32>,
    /// when the bot last asked somebody to talk (kept after the talk is over)
    spoke: Option<Instant>,
    /// since when this stay in camp has lasted (since the last rest, where the party slept in it)
    camped: Option<Instant>,
    /// how many rests had ended when `camped` was set
    rests: i64,
    /// everybody about in this stay in camp, and when they were last looked for
    about: Option<(Instant, Vec<String>)>,
    /// the dead asked with speak with dead, and the one under way (see [`crate::play::dead`])
    pub(crate) dead: crate::play::dead::Dead,
}

impl Talkers {
    /// Forgets what was under way (a game loaded: whoever was spoken to since the save wants to talk again).
    pub fn loaded(&mut self) {
        let (kept, stuck) = (std::mem::take(&mut self.chatted_kept), std::mem::take(&mut self.stuck));
        let chatted: BTreeSet<String> = kept.iter().chain(&stuck).cloned().collect();
        *self = Talkers { chatted, chatted_kept: kept, stuck, ..Talkers::default() };
    }

    /// The conversation asked for last stuck: whoever it was with is not asked again.
    pub(crate) fn never_again(&mut self) {
        if let Some(who) = self.last.take() {
            self.chatted.insert(who.clone());
            self.stuck.insert(who);
        }
    }

    /// Whether somebody, or a body with something to tell, is being walked up to.
    pub(crate) fn walks_up(&self) -> bool {
        self.going.is_some() || self.dead.walks_up()
    }

    /// Whether the bot has asked somebody to talk since `when`: a conversation of its own, not one that stopped it.
    pub(crate) fn spoke_since(&self, when: Instant) -> bool {
        self.spoke.is_some_and(|t| t > when)
    }

    /// The party leaves camp: the next stay hears everybody afresh.
    pub(crate) fn left_camp(&mut self) {
        self.heard.clear();
        self.camped = None;
        self.about = None;
    }

    /// Who was spoken to once already.
    pub(crate) fn chatted(&self) -> &BTreeSet<String> {
        &self.chatted
    }

    /// Takes up who was spoken to in an earlier run.
    pub(crate) fn restore(&mut self, chatted: &BTreeSet<String>) {
        self.chatted = chatted.clone();
        self.chatted_kept = chatted.clone();
    }

    /// Notes who had been spoken to when the game was saved.
    pub fn saved(&mut self) {
        self.chatted_kept = self.chatted.clone();
    }

    /// Sets off towards `who`.
    fn go(&mut self, who: &str) {
        self.going = Some((who.to_string(), Instant::now()));
        self.stood = None;
        self.arrived = false;
    }

    /// Leaves `who`, who was not got to, for later.
    fn give_up_on(&mut self, who: &str) {
        self.spoken.insert(guid(who).to_string(), Instant::now());
        self.going = None;
    }
}

/// What is done before an animal is spoken to.
#[derive(Debug, Clone, PartialEq)]
pub enum Ready {
    /// this one of the party speaks to it
    Speaker(String),
    /// this is done first
    First(Step),
}

/// How a party member comes to speak with animals.
#[derive(Debug, Clone, PartialEq)]
enum Tongue {
    /// it speaks with them already
    Has(String),
    /// it knows this spell for it
    Spell(String, &'static str),
    /// it carries this potion for it
    Potion(String, String),
}

/// How many questions [`tongue`] asks about each party member.
const TONGUE_ASKS: usize = 3 + ANIMAL_SPEECH.len();

/// The questions [`tongue`] asks about `member`.
fn tongue_asks(member: &str) -> Vec<Value> {
    let mut asks = vec![json!({ "query": "IsTagged", "args": [member, PETPAL, null] }), json!({ "query": "IsDead", "args": [member, null] })];
    asks.extend(ANIMAL_SPEECH.iter().map(|spell| json!({ "query": "HasSpell", "args": [member, spell, null] })));
    asks.push(json!({ "query": "GetItemByTemplateInInventory", "args": [ANIMAL_POTION, member, null] }));
    asks
}

/// Reads the answers to [`tongue_asks`] for each of `members` in turn: whoever of them speaks with animals already, else
/// the first who knows a spell for it, else the first who carries a potion of animal speaking; never one who is dead.
fn tongue_of(members: &[String], answers: &[Value]) -> Option<Tongue> {
    let answer = |k: usize, at: usize| answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer(&format!("/args/{at}")));
    let yes = |k: usize, at: usize| answer(k, at).and_then(Value::as_i64) == Some(1);
    let living: Vec<(usize, &String)> = members.iter().enumerate().filter(|(i, _)| !yes(i * TONGUE_ASKS + 1, 1)).collect();
    if let Some((_, m)) = living.iter().find(|(i, _)| yes(i * TONGUE_ASKS, 2)) {
        return Some(Tongue::Has(m.to_string()));
    }
    for (i, m) in &living {
        if let Some(spell) = ANIMAL_SPEECH.iter().enumerate().find(|(s, _)| yes(i * TONGUE_ASKS + 2 + s, 2)).map(|(_, spell)| *spell) {
            return Some(Tongue::Spell(m.to_string(), spell));
        }
    }
    living.iter().find_map(|(i, m)| {
        let potion = answer(i * TONGUE_ASKS + 2 + ANIMAL_SPEECH.len(), 2).and_then(Value::as_str).filter(|p| !p.is_empty())?;
        Some(Tongue::Potion(m.to_string(), potion.to_string()))
    })
}

/// Who of `members` (the host first) speaks with animals, or how one comes to (all asked of the game in one request);
/// None when none of them can.
fn tongue(player: &Player, members: &[String]) -> Result<Option<Tongue>, BridgeError> {
    let asks: Vec<Value> = members.iter().flat_map(|m| tongue_asks(m)).collect();
    if asks.is_empty() {
        return Ok(None);
    }
    Ok(tongue_of(members, &player.bridge.batch(&asks)?))
}

/// Whether `who` is an animal.
pub fn animal(player: &Player, who: &str) -> Result<bool, BridgeError> {
    Ok(player.bridge.query("IsTagged", &[json!(who), json!(BEAST), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)) == Some(1))
}

/// Readies one of `members` (the host first) to speak to an animal, as a player casts speak with animals before the
/// talk: who speaks (one who has the tongue of animals, else the first of `members`: an animal has a few answers of its
/// own for one who has not), or what is done first (the spell cast, the potion drunk, or the wait for either to take).
pub fn ready_for_animal(player: &mut Player, members: &[String]) -> Result<Ready, BridgeError> {
    let first = members.first().cloned().unwrap_or_default();
    if player.state.in_combat() {
        return Ok(Ready::Speaker(first));
    }
    // (Where nobody can, the host was handed the Wildheart barbarian's ritual out of nothing until 2026-12-24: no thing a player does. "no cheating this time", the user.)
    let Some(t) = tongue(player, members)? else { return Ok(Ready::Speaker(first)) };
    let who = match &t {
        Tongue::Has(who) => return Ok(Ready::Speaker(who.clone())),
        Tongue::Spell(who, _) | Tongue::Potion(who, _) => who.clone(),
    };
    match &player.story.talkers.tongue_given {
        Some((given, at)) if same(given, &who) && at.elapsed() < TONGUE_TAKES => return Ok(Ready::First(Step::Waited(format!("{who} is to speak with animals")))),
        // (Given, and it did not take: the talk goes on without it for a while.)
        Some((given, at)) if same(given, &who) && at.elapsed() < TONGUE_AGAIN => return Ok(Ready::Speaker(first)),
        _ => {}
    }
    player.story.talkers.tongue_given = Some((who.clone(), Instant::now()));
    match t {
        Tongue::Spell(_, spell) => {
            log_info!(LOG, "{who} casts {spell}: it is to speak with animals");
            player.bridge.use_spell(&who, spell, &who)?;
            Ok(Ready::First(Step::Acted(format!("{who} casts speak with animals"))))
        }
        Tongue::Potion(_, potion) => {
            log_info!(LOG, "{who} drinks a potion of animal speaking");
            player.bridge.use_item(&who, &potion, "bg3bot_drink")?;
            Ok(Ready::First(Step::Acted(format!("{who} drinks a potion of animal speaking"))))
        }
        Tongue::Has(_) => Ok(Ready::Speaker(who)),
    }
}

/// What the names of the hag and her kind hold: nobody speaks to them (see `fair`).
const HAGS: [&str; 2] = ["S_HAG_Hag_", "S_HAG_HagAmbush_Hag"];
/// What the name of the poltergeists in the Lower City's haunted house holds: they fling furniture at the party and hold no
/// conversation (Act3b_LOW_OskarsBeloved.txt), so nobody speaks to them (see `fair`): the host stood five seconds for each
/// to answer, struck all the while, 2026-12-21.
const POLTERGEISTS: &str = "Poltergeist";
/// How far from somebody the map's way may end for them to be got to (a perch, a ledge: the talk reaches a few metres).
const REACHED: f64 = 6.0;

/// How the walk up to somebody goes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    /// about as far as it looks (or the level has no map)
    Straight,
    /// a long way round, to where they stand: up on a ledge 2 m off, 70 m by the ramp
    Round(Pos),
    /// no walk gets there
    Never,
}

/// How a walk gets up to `who`: a talk is not walked towards across a ditch or a cliff, which held the party a while for
/// each of the spiders about a goblin camp, nor a long way round in passing, which had it pacing up and down the ledges
/// of an ambush.
fn way_up(player: &mut Player, host: &str, here: Pos, who: &str) -> Result<Way, BridgeError> {
    let Some(at) = player.bridge.position(who)? else { return Ok(Way::Never) };
    Ok(story::chart::way_there(player, host, here, at)?.map_or(Way::Straight, |(short, long)| judge(short, long, flat_distance(here, at), at)))
}

/// [`way_up`] of a way that ends `short` of somebody at `at` and is `long`, they being `off` in a straight line.
fn judge(short: f64, long: f64, off: f64, at: Pos) -> Way {
    match () {
        () if short > REACHED => Way::Never,
        () if long > ROUND.0 * off + ROUND.1 => Way::Round(at),
        () => Way::Straight,
    }
}

/// The statuses of one who sleeps: waking one for a chat set a goblin camp's sleepers on the party.
const ASLEEP: [&str; 2] = ["SLEEP", "SLEEPING"];

/// Those who answer a word with a riddle whose every wrong answer is a fight, with the flag that says the party knows the right
/// one: spoken to only once it does. (Bernard, the Arcane Tower's automaton, asks for the play's next line, known from the play
/// `S_UND_ClericPoem_Peace` read on the floor below him; "Out of my way", "I'm a friend" and "I am a foe" all have him draw steel,
/// UND_ArcaneTower_Automaton, 2026-12-18.)
const RIDDLERS: [(&str, &str); 1] = [("S_UND_Automaton_5038c0f2", "UND_ArcaneTower_Knows_PoemPeace_c50a156f-5a2f-4c00-bd4e-b8fdf5cf87a2")];

/// Whether the one who wants to talk may be spoken to: alive, not hostile, not spoken to in the last `again`.
fn fair(player: &Player, host: &str, who: &str, again: Duration) -> Result<bool, BridgeError> {
    // (Not the hag: her price for a favour is an eye, and the Hag-eyed debuff that stays for good.)
    // (Her own shapes alone: the woman she holds and that woman's brothers are named alike, and have quests to give.)
    if HAGS.iter().any(|hag| who.contains(hag)) || who.contains(POLTERGEISTS) {
        return Ok(false);
    }
    for (riddler, known) in RIDDLERS {
        if who.starts_with(riddler) && !player.state.flags.contains(known) && !player.bridge.flag(known, story::NULL_GUID)? {
            return Ok(false);
        }
    }
    if same(who, host) || player.story.talkers.stuck.contains(guid(who)) || player.story.talkers.spoken.get(guid(who)).is_some_and(|t| t.elapsed() < again) {
        return Ok(false);
    }
    // (Nobody where the party keeps out of: the goblins' inner guards, before the story goes among them. But for where the party stands in such ground
    // itself: in the crèche, kept out of by the exploring, Lae'zel stood beside the host with her "!" through its captain and its statues, 2026-12-25.)
    if let (Some(level), Some(at), Some(here)) = (player.state.level.clone(), player.bridge.position(who)?, player.bridge.position(host)?) {
        if story::explore::off_limits(player, &level, at) && !story::explore::off_limits(player, &level, here) {
            return Ok(false);
        }
    }
    // (Let sleepers lie.)
    for status in ASLEEP {
        if player.bridge.has_status(who, status)? {
            return Ok(false);
        }
    }
    Ok(!player.bridge.is("IsDead", who)? && !player.bridge.is_enemy(host, who)?)
}

/// Sets off to `who` and orders the first stretch of the walk in the same step: the host walking on as it was until the
/// party is next seen to had it a long way past whoever it had chosen, and then walk all the way back to them.
fn set_off(player: &mut Player, host: &str, who: &str) -> Result<Option<Step>, BridgeError> {
    player.story.talkers.go(who);
    approach(player, host)
}

/// Walks up to the one set off to and talks to them once there: the step, or None when nobody is set off to or they are
/// left for later.
fn approach(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    let Some((who, since)) = player.story.talkers.going.clone() else { return Ok(None) };
    if since.elapsed() > WALK_TIME {
        log_info!(LOG, "{who} is not got to: left for later");
        player.story.talkers.give_up_on(&who);
        return Ok(None);
    }
    // (Once there the host is not walked up again: an animal's speaker may still have a few steps to take.)
    if !player.story.talkers.arrived {
        // (One that walks about is not followed round: a chicken was chased to and fro for half a minute.)
        if let Some(at) = player.bridge.position(&who)? {
            let stood = *player.story.talkers.stood.get_or_insert(at);
            if flat_distance(stood, at) > WANDERED && !story::party(player)?.iter().any(|m| same(m, &who)) {
                log_info!(LOG, "{who} walks off: not followed");
                player.story.talkers.give_up_on(&who);
                return Ok(None);
            }
        }
        if !story::travel::walk_up(player, host, &who, story::TALK_NEAR, story::TALK_RANGE, PURPOSE)? {
            if story::travel::walk_up_stalled(player, host, &who) {
                // (No way leads there: the host stood for the whole of WALK_TIME for a small spider across a ditch, and the
                // standstill gave the exploration up.)
                log_info!(LOG, "{who} is not to be got to (no way leads nearer): left for later");
                player.story.talkers.give_up_on(&who);
                return Ok(None);
            }
            return Ok(Some(Step::Acted(format!("walking up to {who}, who has something to say"))));
        }
        player.story.talkers.arrived = true;
    }
    speak(player, host, &who).map(Some)
}

/// Goes on to whoever has something to say: the step, or None when nobody near does (or the walk to them is no way). With
/// `everyone` (the party is exploring, hunting or in camp), the other people and animals about are spoken to too, once:
/// nothing is left unspoken to that a player would click.
pub fn step(player: &mut Player, host: &str, everyone: bool) -> Result<Option<Step>, BridgeError> {
    // (The wishes of a conversation begun are dropped once it is over.)
    let over = |t: &Instant| t.elapsed() > TALK_TIME && !player.state.in_dialog() && player.story.dialog_seen.is_none_or(|d| d.elapsed() > LOOK_EVERY);
    if player.story.talkers.asked.as_ref().is_some_and(over) {
        player.story.talkers.asked = None;
        if player.story.errand == Some(WISHES) {
            player.story.errand = None;
        }
    }
    if player.state.in_combat() || player.state.in_dialog() {
        return Ok(None);
    }
    // (Asked, and the conversation not begun yet: nothing else is ordered, or the host walks off from it.)
    // (Begun is a conversation seen since the asking: one seen a moment before it, the last one's, is not it. Taken for it,
    // the camp was left as the next one opened, the click lost, and the party stood twenty seconds for the next.)
    if player.story.talkers.asked.is_some_and(|t| t.elapsed() < OPENING && player.story.dialog_seen.is_none_or(|d| d < t)) {
        return Ok(Some(Step::Waited("a conversation asked for is to begin".into())));
    }
    if player.story.talkers.going.is_some() {
        return approach(player, host);
    }
    // (A body with something worth telling, at hand or on the way, is asked as the living are spoken to.)
    if let Some(step) = crate::play::dead::step(player, host)? {
        return Ok(Some(step));
    }
    if player.story.talkers.looked.is_some_and(|t| t.elapsed() < LOOK_EVERY) {
        return Ok(None);
    }
    player.story.talkers.looked = Some(Instant::now());
    let Some(here) = player.bridge.position(host)? else { return Ok(None) };
    let camp = player.state.in_camp(host);
    for (d, who) in wanting(player, host, here)? {
        // (Only at hand or on the way: walking off to each as it was noticed, and back to the way after, had the party
        // pacing to and fro all over the grove.)
        let off_way = player.bridge.position(&who)?.is_some_and(|at| !camp && d > AT_HAND.1 && !story::chart::passes_by(player, here, at, IN_PASSING));
        if off_way {
            if let Some(at) = player.bridge.position(&who)? {
                player.story.talkers.later.insert(guid(&who).to_string(), at);
            }
            continue;
        }
        if fair(player, host, &who, AGAIN)? {
            match way_up(player, host, here, &who)? {
                Way::Never => {
                    player.story.talkers.spoken.insert(guid(&who).to_string(), Instant::now());
                    continue;
                }
                Way::Round(at) if !camp => {
                    player.story.talkers.later.insert(guid(&who).to_string(), at);
                    continue;
                }
                _ => {}
            }
            log_info!(LOG, "{who} has something to say ({d:.0} m off): going over");
            return set_off(player, host, &who);
        }
    }
    if !everyone {
        return Ok(None);
    }
    // (The rest of the people and animals about, nearest first: friendly, living, not of the party, each spoken to once.)
    let party = story::party(player)?;
    let around: Vec<String> = player
        .bridge
        .characters_around(host, EVERYONE_NEAR)?
        .into_iter()
        .filter(|who| !player.story.talkers.chatted.contains(guid(who)) && !party.iter().any(|m| same(m, who)))
        // (The company is not chatted to, but for its pets in camp: they are animals to speak to like any other. Not
        // elsewhere: the cub is one of them before it is the camp's, beside a mother who would kill for it.)
        .filter(|who| !crate::play::party::teammate(player, who) || (crate::play::party::pet(who) && player.state.in_camp(host)))
        .collect();
    let mut others: Vec<(f64, String)> = Vec::new();
    for (who, at) in worth_a_word(player, &around)? {
        let d = flat_distance(at, here);
        if !camp && d > AT_HAND.0 && !story::chart::passes_by(player, here, at, IN_PASSING) {
            player.story.talkers.later.insert(guid(&who).to_string(), at);
            continue;
        }
        if !camp && d > PASSED {
            continue;
        }
        others.push((d, who));
    }
    others.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (d, who) in others {
        let way = if fair(player, host, &who, AGAIN)? { way_up(player, host, here, &who)? } else { Way::Never };
        if let Way::Round(at) = way {
            if !camp {
                player.story.talkers.later.insert(guid(&who).to_string(), at);
                continue;
            }
        }
        player.story.talkers.chatted.insert(guid(&who).to_string());
        player.story.talkers.later.remove(guid(&who));
        // (One who joined a moment ago is not in the party's list yet, which is made anew every twenty seconds: the brain of the ship was asked its questions again as it came along.)
        if way != Way::Never && !player.bridge.in_party(&who)? {
            log_info!(LOG, "{who} ({d:.0} m off) is spoken to: nothing is left unspoken to");
            return set_off(player, host, &who);
        }
    }
    Ok(None)
}

/// Who within reach shows the "!", with how far off from `here`, the nearest first: those the map shows with it, and those of
/// the party, the camp's company and the people of the camp who wear the story's tag for it. (The map shows only who stands
/// within some twenty metres: Minthara, waiting across the camp, was slept on night after night.)
fn wanting(player: &mut Player, host: &str, here: Pos) -> Result<Vec<(f64, String)>, BridgeError> {
    let mut near: Vec<(f64, String)> = player
        .bridge
        .map_markers()?
        .into_iter()
        .filter(|m| m.wants_to_talk && !m.uuid.is_empty())
        .filter_map(|m| m.at.map(|[x, z]| (flat_distance(here, [x, here[1], z]), m.uuid)))
        .filter(|(d, _)| *d <= NEAR)
        .collect();
    let mut asked = story::party(player)?;
    asked.extend(story::company::COMPANY.iter().map(|(_, who)| who.to_string()));
    if player.state.in_camp(host) {
        let stale = player.story.talkers.about.as_ref().is_none_or(|(t, _)| t.elapsed() >= LOOK_EVERY);
        if stale {
            let about = player.bridge.characters_around(host, NEAR)?;
            player.story.talkers.about = Some((Instant::now(), about));
        }
        asked.extend(player.story.talkers.about.iter().flat_map(|(_, who)| who.iter().cloned()));
    }
    let mut once = BTreeSet::new();
    asked.retain(|who| !same(who, host) && once.insert(guid(who).to_string()) && !near.iter().any(|(_, n)| same(n, who)));
    let asks: Vec<Value> = asked.iter().flat_map(|who| mark_asks(host, who)).collect();
    near.extend(marked(&asked, &player.bridge.batch(&asks)?));
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(near)
}

/// The questions that tell whether `who` waits with the "!", and how far from the host.
fn mark_asks(host: &str, who: &str) -> [Value; MARK_ASKS] {
    [
        json!({ "query": "IsTagged", "args": [who, MARKED, null] }),
        json!({ "query": "GetDistanceTo", "args": [host, who, null] }),
        json!({ "query": "IsOnStage", "args": [who, null] }),
        json!({ "query": "IsDead", "args": [who, null] }),
    ]
}

/// Reads the answers to [`mark_asks`]: who of `asked` waits with the "!" within reach, alive and on the stage, and how far off.
fn marked(asked: &[String], answers: &[Value]) -> Vec<(f64, String)> {
    let arg = |k: usize, at: usize| answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.get("args")?.get(at));
    let int = |k: usize, at: usize| arg(k, at).and_then(Value::as_i64);
    let waits = |k: usize| int(k, 2) == Some(1) && int(k + 2, 1) == Some(1) && int(k + 3, 1) != Some(1);
    let off = |k: usize| arg(k + 1, 2).and_then(Value::as_f64).filter(|d| *d <= NEAR);
    asked.iter().enumerate().map(|(i, who)| (i * MARK_ASKS, who)).filter(|(k, _)| waits(*k)).filter_map(|(k, who)| Some((off(k)?, who.clone()))).collect()
}

/// Whether one of the party heard `times` times running for its "!", the last time `since` ago, is gone to for it once more: the
/// same one may have another thing to say a moment later, but one whose "!" no talk clears is left be for a while.
fn once_more(times: u32, since: Duration) -> bool {
    since >= if times < CAMP_AGAIN.1 { CAMP_AGAIN.0 } else { AGAIN }
}

/// Hears whoever of the party wears the "!" the moment it shows, wherever the party is and whatever it was about to do (the
/// player's wish, 2026-12-16: it was left until it lay on the way, or till camp): the step, or None when nobody does.
pub(crate) fn mates(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.state.in_combat() || player.state.in_dialog() || player.state.in_camp(host) {
        return Ok(None);
    }
    if let Some((who, _)) = player.story.talkers.going.clone() {
        // (One of them under way is carried through, before anything else is picked up.)
        return if story::party(player)?.iter().any(|m| same(m, &who)) { approach(player, host) } else { Ok(None) };
    }
    if player.story.talkers.mates_looked.is_some_and(|t| t.elapsed() < MATES_EVERY) {
        return Ok(None);
    }
    player.story.talkers.mates_looked = Some(Instant::now());
    let members: Vec<String> = story::party(player)?.into_iter().filter(|m| !same(m, host)).collect();
    let asks: Vec<Value> = members.iter().flat_map(|who| mark_asks(host, who)).collect();
    let mut waiting = marked(&members, &player.bridge.batch(&asks)?);
    waiting.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (d, who) in waiting {
        let (times, last) = player.story.talkers.mates.get(guid(&who)).copied().unzip();
        let times = times.unwrap_or_default();
        if last.is_some_and(|last| !once_more(times, last.elapsed())) || !fair(player, host, &who, Duration::ZERO)? {
            continue;
        }
        let times = if last.is_some_and(|last| last.elapsed() >= AGAIN) { 1 } else { times + 1 };
        player.story.talkers.mates.insert(guid(&who).to_string(), (times, Instant::now()));
        log_info!(LOG, "{who}, of the party, has something to say ({d:.0} m off): heard at once");
        return set_off(player, host, &who);
    }
    Ok(None)
}

/// In camp, whoever wants a word is heard before anything else is done there (the day ended, a rest, the way out): the
/// step, or None when nobody does.
pub(crate) fn camp(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    // (One under way is carried through.)
    if player.story.talkers.going.is_some() || player.story.talkers.asked.is_some_and(|t| t.elapsed() < OPENING) {
        return step(player, host, false);
    }
    let Some(here) = player.bridge.position(host)? else { return Ok(None) };
    // (A night slept through in camp: the morning has its own words to say, before the party leaves.)
    if player.story.talkers.rests != player.state.rests_ended {
        player.story.talkers.rests = player.state.rests_ended;
        player.story.talkers.left_camp();
    }
    // (When the party came to camp, for [`settling`].)
    player.story.talkers.camped.get_or_insert_with(Instant::now);
    let mut again = None;
    for (d, who) in wanting(player, host, here)? {
        let times = player.story.talkers.heard.get(guid(&who)).copied().unwrap_or_default();
        if times >= CAMP_AGAIN.1 || !fair(player, host, &who, Duration::ZERO)? {
            continue;
        }
        if !fair(player, host, &who, BEAST_AGAIN)? && animal(player, &who)? {
            continue;
        }
        // (Just heard, and the "!" still over them: waited for, not slept on.)
        if !fair(player, host, &who, CAMP_AGAIN.0)? {
            again.get_or_insert(who);
            continue;
        }
        if way_up(player, host, here, &who)? == Way::Never {
            log_info!(LOG, "{who} wants a word in camp ({d:.0} m off), but no way leads there");
            player.story.talkers.heard.insert(guid(&who).to_string(), CAMP_AGAIN.1);
            continue;
        }
        log_info!(LOG, "{who} wants a word in camp ({d:.0} m off): heard before anything else");
        player.story.talkers.heard.insert(guid(&who).to_string(), times + 1);
        return set_off(player, host, &who);
    }
    if let Some(who) = again {
        return Ok(Some(Step::Waited(format!("{who} has more to say"))));
    }
    // (Just arrived: the "!" shows a moment after, and the day was ended on it. Only the day's end and the way out wait for it (see
    // [`settling`]): the walk to the chest or a trader is begun meanwhile, and one who then wants a word is heard first all the same.)
    Ok(None)
}

/// Whether the party came to camp (or woke in it) too short a while ago for the "!" over whoever wants a word to show yet: the day is
/// not ended, nor the camp left, before it would (the host stood idle three seconds of every visit, before even the chest, 2026-12-18).
pub(crate) fn settling(player: &Player) -> bool {
    player.story.talkers.camped.is_some_and(|at| at.elapsed() < CAMP_SETTLES)
}

/// Once the ground is explored: the nearest of those seen off the way is gone to, but none in the boxes `shut`; None when nobody is left.
pub(crate) fn remaining(player: &mut Player, host: &str, shut: &[[f64; 6]]) -> Result<Option<Step>, BridgeError> {
    if player.story.talkers.going.is_some() {
        return step(player, host, true);
    }
    let Some(here) = player.bridge.position(host)? else { return Ok(None) };
    loop {
        let to_go = |at: &Pos| !story::explore::limits::within(shut, *at);
        let nearest = player.story.talkers.later.iter().filter(|(_, at)| to_go(at)).min_by(|a, b| flat_distance(*a.1, here).total_cmp(&flat_distance(*b.1, here))).map(|(who, _)| who.clone());
        let Some(who) = nearest else { return Ok(None) };
        player.story.talkers.later.remove(&who);
        if !player.story.talkers.chatted.insert(who.clone()) || !fair(player, host, &who, AGAIN)? || way_up(player, host, here, &who)? == Way::Never {
            continue;
        }
        log_info!(LOG, "{who} was passed by off the way: going back to speak to them now the ground is seen");
        if let Some(step) = set_off(player, host, &who)? {
            return Ok(Some(step));
        }
    }
}

/// How many questions [`worth_a_word`] asks about each character.
const WORD_ASKS: usize = 5;

/// Which of `around` are worth a word, with where each stands (all asked of the game in one request): the story's own
/// people (named `S_`: the story gives them their dialogs), and anybody else the game has a dialog for or that is an
/// animal, on the stage and not summoned (a summons, a double the story keeps off the stage, a crowd's extra with
/// nothing to say: none is walked up to for a talk that does not begin).
fn worth_a_word(player: &Player, around: &[String]) -> Result<Vec<(String, Pos)>, BridgeError> {
    let mut out = Vec::new();
    // (In batches: a crowded street holds many.)
    let asks: Vec<Value> = around
        .iter()
        .flat_map(|who| {
            [
                json!({ "query": "GetPosition", "args": [who, null, null, null] }),
                json!({ "query": "IsTagged", "args": [who, BEAST, null] }),
                json!({ "query": "GetDefaultDialog", "args": [who, null] }),
                json!({ "query": "IsSummon", "args": [who, null] }),
                json!({ "query": "IsOnStage", "args": [who, null] }),
            ]
        })
        .collect();
    out.extend(worthy(around, &player.bridge.batch(&asks)?));
    Ok(out)
}

/// Reads the answers to [`worth_a_word`]'s questions (see there).
fn worthy(around: &[String], answers: &[Value]) -> Vec<(String, Pos)> {
    let args = |k: usize| answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.get("args")).and_then(Value::as_array);
    let int = |k: usize, at: usize| args(k).and_then(|a| a.get(at)).and_then(Value::as_i64);
    let mut out = Vec::new();
    for (i, who) in around.iter().enumerate() {
        let k = i * WORD_ASKS;
        let Some(at) = args(k).and_then(|a| Some([a.get(1)?.as_f64()?, a.get(2)?.as_f64()?, a.get(3)?.as_f64()?])) else { continue };
        let beast = int(k + 1, 2) == Some(1);
        // (A dialog is named by its GUID: none, or the empty one, is no dialog.)
        let dialog = args(k + 2).and_then(|a| a.get(1)).and_then(Value::as_str).is_some_and(|d| !d.is_empty() && !guid(d).trim_matches(['0', '-']).is_empty());
        let summoned = int(k + 3, 1) == Some(1);
        let on_stage = int(k + 4, 1) != Some(0);
        // (A turret has a name in the story, and nothing to say: spoken to, it shot the party, 2026-12-28.)
        if who.contains("Turret") {
            continue;
        }
        if who.starts_with("S_") || (on_stage && !summoned && (beast || dialog)) {
            out.push((who.clone(), at));
        }
    }
    out
}

/// Talks to `who`, whom the host has walked up to. An animal is spoken to by one of the party who speaks with animals
/// ([`ready_for_animal`]): given the tongue first, and walked right up too where it is not the host (the game shows a
/// conversation only to the one in it, so that one is selected, as a player clicks its portrait).
fn speak(player: &mut Player, host: &str, who: &str) -> Result<Step, BridgeError> {
    let mut speaker = host.to_string();
    if animal(player, who)? {
        let members = story::party(player)?;
        match ready_for_animal(player, &members)? {
            Ready::First(step) => return Ok(step),
            Ready::Speaker(s) => speaker = s,
        }
        if !same(&speaker, host) && !story::travel::walk_up(player, &speaker, who, story::TALK_NEAR, story::TALK_RANGE, PURPOSE)? {
            if !story::travel::walk_up_stalled(player, &speaker, who) {
                return Ok(Step::Acted(format!("walking {speaker}, who speaks with animals, up to {who}")));
            }
            log_info!(LOG, "{speaker} gets no nearer {who}: the host speaks to it");
            speaker = host.to_string();
        }
    }
    if same(&speaker, host) {
        log_info!(LOG, "talking to {who}, who has something to say");
    } else {
        log_info!(LOG, "{speaker} talks to {who}: it speaks with animals");
        player.bridge.control(&speaker)?;
    }
    player.story.talkers.going = None;
    player.story.talkers.spoken.insert(guid(who).to_string(), Instant::now());
    player.story.talkers.last = Some(guid(who).to_string());
    player.story.talkers.asked = Some(Instant::now());
    player.story.talkers.spoke = Some(Instant::now());
    if player.story.errand.is_none() {
        player.story.errand = Some(WISHES);
    }
    player.bridge.talk(who, &speaker)?;
    Ok(Step::Acted(format!("asked {who} to talk")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An answer of the game's to a question, with the question's arguments filled in.
    fn ok(args: Value) -> Value {
        json!({ "ok": true, "args": args })
    }

    /// The answers to [`tongue_asks`] for one member: tagged, dead, the spells it knows (by their place in
    /// [`ANIMAL_SPEECH`]), the potion it carries.
    fn member(tagged: bool, dead: bool, spells: &[usize], potion: &str) -> Vec<Value> {
        let mut out = vec![ok(json!(["m", PETPAL, i64::from(tagged)])), ok(json!(["m", i64::from(dead)]))];
        out.extend((0..ANIMAL_SPEECH.len()).map(|s| ok(json!(["m", ANIMAL_SPEECH[s], i64::from(spells.contains(&s))]))));
        out.push(ok(json!([ANIMAL_POTION, "m", potion])));
        out
    }

    #[test]
    fn the_tongue_goes_to_who_has_it_then_who_can_cast_it_then_who_can_drink_it() {
        let members = ["host".to_string(), "karlach".to_string(), "gale".to_string()];
        let answers = |m: [Vec<Value>; 3]| m.concat();
        assert_eq!(tongue_asks("host").len(), TONGUE_ASKS);
        // (Nobody can.)
        let none = answers([member(false, false, &[], ""), member(false, false, &[], ""), member(false, false, &[], "")]);
        assert_eq!(tongue_of(&members, &none), None);
        // (One who has it already speaks, though another could cast it.)
        let has = answers([member(false, false, &[0], ""), member(false, false, &[], ""), member(true, false, &[], "")]);
        assert_eq!(tongue_of(&members, &has), Some(Tongue::Has("gale".into())));
        // (A spell before a potion, whoever carries the potion.)
        let spell = answers([member(false, false, &[], "CONS_Potion_x"), member(false, false, &[2], ""), member(false, false, &[], "")]);
        assert_eq!(tongue_of(&members, &spell), Some(Tongue::Spell("karlach".into(), "Shout_SpeakWithAnimals_Barbarian")));
        let potion = answers([member(false, false, &[], ""), member(false, false, &[], "CONS_Potion_x"), member(false, false, &[], "")]);
        assert_eq!(tongue_of(&members, &potion), Some(Tongue::Potion("karlach".into(), "CONS_Potion_x".into())));
        // (Never the dead, nor what the game would not answer.)
        let dead = answers([member(false, false, &[], ""), member(true, true, &[1], "CONS_Potion_x"), member(false, false, &[], "")]);
        assert_eq!(tongue_of(&members, &dead), None);
        assert_eq!(tongue_of(&members, &[json!({ "ok": false })]), None);
    }

    /// The answers to [`worth_a_word`]'s questions for one character.
    fn character(beast: bool, dialog: &str, summoned: bool, on_stage: bool) -> Vec<Value> {
        vec![ok(json!(["c", 1.0, 2.0, 3.0])), ok(json!(["c", BEAST, i64::from(beast)])), ok(json!(["c", dialog])), ok(json!(["c", i64::from(summoned)])), ok(json!(["c", i64::from(on_stage)]))]
    }

    #[test]
    fn animals_and_whoever_has_a_dialog_are_worth_a_word() {
        let dialog = "GLO_Cat_1e5d3f6a-2b4c-4d8e-9f00-0a1b2c3d4e5f";
        let empty = "00000000-0000-0000-0000-000000000000";
        let cases = [
            ("S_DEN_Druid_1", character(false, "", false, true), true),
            ("Cat_A_1", character(true, "", false, true), true),
            ("Refugee_1", character(false, dialog, false, true), true),
            ("Extra_1", character(false, "", false, true), false),
            ("Extra_2", character(false, empty, false, true), false),
            ("Wolf_Summon", character(true, dialog, true, true), false),
            ("Double_1", character(false, dialog, false, false), false),
        ];
        let around: Vec<String> = cases.iter().map(|(n, _, _)| n.to_string()).collect();
        let answers: Vec<Value> = cases.iter().flat_map(|(_, a, _)| a.clone()).collect();
        assert_eq!(answers.len(), around.len() * WORD_ASKS);
        let found = worthy(&around, &answers);
        assert!(found.iter().all(|(_, at)| *at == [1.0, 2.0, 3.0]));
        let expected: Vec<String> = cases.iter().filter(|(_, _, w)| *w).map(|(n, _, _)| n.to_string()).collect();
        assert_eq!(found.into_iter().map(|(n, _)| n).collect::<Vec<_>>(), expected);
        // (One with no place is nobody to walk up to.)
        assert!(worthy(&["S_x".to_string()], &[json!({ "ok": false })]).is_empty());
    }

    #[test]
    fn whoever_waits_across_the_camp_is_heard() {
        let asked: Vec<String> = ["minthara", "quiet", "elsewhere", "off_stage", "dead", "unknown"].map(String::from).to_vec();
        let one = |tag: i64, d: f64, stage: i64, dead: i64| vec![ok(json!(["w", MARKED, tag])), ok(json!(["h", "w", d])), ok(json!(["w", stage])), ok(json!(["w", dead]))];
        let mut answers = [one(1, 42.0, 1, 0), one(0, 3.0, 1, 0), one(1, 746.0, 1, 0), one(1, 5.0, 0, 0), one(1, 5.0, 1, 1)].concat();
        answers.extend((0..MARK_ASKS).map(|_| json!({ "ok": false })));
        assert_eq!(mark_asks("h", "w").len(), MARK_ASKS);
        assert_eq!(marked(&asked, &answers), [(42.0, "minthara".to_string())]);
    }

    #[test]
    fn one_of_the_party_is_heard_again_soon_and_not_for_ever() {
        assert!(!once_more(1, Duration::from_secs(2)) && once_more(1, CAMP_AGAIN.0), "another thing to say");
        assert!(!once_more(CAMP_AGAIN.1, CAMP_AGAIN.0 * 10) && once_more(CAMP_AGAIN.1, AGAIN), "a mark no talk clears");
    }

    #[test]
    fn a_long_way_round_is_told_from_a_walk_and_from_none() {
        let at = [1.0, 2.0, 3.0];
        assert_eq!(judge(1.0, 14.0, 10.0, at), Way::Straight);
        assert_eq!(judge(1.0, 71.0, 2.0, at), Way::Round(at), "2 m off and 71 m by the way");
        assert_eq!(judge(20.0, 5.0, 2.0, at), Way::Never);
    }

    #[test]
    fn who_was_spoken_to_before_the_save_outlasts_a_load() {
        let mut t = Talkers::default();
        t.chatted.insert("before".into());
        t.saved();
        t.chatted.insert("after".into());
        t.go("somebody");
        t.loaded();
        assert_eq!(t.chatted, BTreeSet::from(["before".to_string()]), "those spoken to after the save are spoken to again");
        assert!(t.going.is_none());
        t.loaded();
        assert_eq!(t.chatted, BTreeSet::from(["before".to_string()]), "a second load keeps them too");
    }
}
