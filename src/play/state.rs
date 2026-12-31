//! What the bot knows about the game, kept up to date from the story's events (see [`crate::bridge::Event`]).
//!
//! The engine tells the story everything that happens: a level loaded (`LevelGameplayStarted`), a character joined the party, a dialog started or ended, a combat started, a character's turn
//! started or ended, a quest step was unlocked, the credits ended. The bot reads every event once, in order, and keeps the parts it plays by.

use std::collections::{BTreeMap, BTreeSet};

use crate::bridge::osi::{flat_distance, guid};
use crate::bridge::Event;
use crate::log_info;
use crate::logging::Logger;
use crate::play::story::gear::forge::CASTING;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.state");

/// How many of a character's last spells and attacks are kept.
const CASTS_KEPT: usize = 8;
/// How many of the things that fell out of others are remembered.
const FALLEN_KEPT: usize = 60;
/// How long after a turn's start the end of the turn before it may still be told, in milliseconds (they come in one moment, in either order).
const SAME_MOMENT: i64 = 100;
/// The status of one who stands in a sphere of silence (the spell's: no word is spoken in it, and no spell with words cast).
const SILENCED: &str = "SILENCED";
/// The status of what stands in the middle of a sphere of silence, laid on it by whoever keeps the sphere in mind.
const SILENCES_ABOUT: &str = "SILENCED_AURA";
/// The blessings that give all a long rest does, a night's or not: the devices of the nautiloid's kind and the pool of Raphael's boudoir, and the last battle's.
const MADE_WHOLE: [&str; 2] = ["TUT_RESTORATION", "END_RESTORATION"];
/// What the game lays on the dragon Ansur as his flight is broken, by his death or a stun: the achievement "Crash Landing" is given for it.
pub(crate) const OUT_OF_THE_AIR: &str = "DRAGON_SKELETAL_FLIGHTSTATE_INTERRUPTED";
/// The status of one who took in the Astral-touched tadpole (`TAD_PARTIAL_CEREMORPH`): the powers screen holds six tadpoles more for them.
pub(crate) const HALF_ILLITHID: &str = "TAD_PARTIAL_CEREMORPH";
/// What the statuses that take a character out of a fight have in their names (it cannot act, or not as it would).
const DISABLING: [&str; 12] = ["PARALY", "STUN", "HOLD_", "SLEEP", "HYPNO", "DOMINAT", "PETRIF", "BANISH", "INCAPACIT", "FRIGHTEN", "CONFUS", "COMMAND_"];

/// How far one is taken at once by a passage or a journey, flat and in height, in metres: farther than any jump or ladder goes.
const FAR_OFF: (f64, f64) = (60.0, 20.0);
/// How soon after one such move the next is a going to and fro.
const TO_AND_FRO: std::time::Duration = std::time::Duration::from_secs(10);

/// One of the party taken far off at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carried {
    /// how many times in a row, each soon after the last
    pub times: u32,
    /// when last
    pub last: std::time::Instant,
    /// whether what it was ordered before that is still to be dropped
    pub owed: bool,
}

/// A spell or an attack a character was seen to cast, or to be refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cast {
    /// the event's sequence number
    pub seq: i64,
    /// the spell (`Projectile_FireBolt`, `Target_MainHandAttack` ...)
    pub spell: String,
    /// whether the game refused it
    pub refused: bool,
    /// when it was heard of
    pub at: std::time::Instant,
}

/// Set when the brain is claimed for somebody's own (or for Bhaal) and not ended: the credits roll then and there.
const BRAIN_CLAIMED: &str = "END_BrainBattle_Event_EvilFinalDecision_71617aed-6f56-ad38-5657-189de2628cc8";

/// What the bot knows about the game.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GameState {
    /// the newest event read
    pub cursor: i64,
    /// stories loaded since the game started (a load clears what the old story said)
    pub stories: i64,
    /// the level being played (`TUT_Avernus_C` ...), once its gameplay started
    pub level: Option<String>,
    /// characters in the party (GUIDs), as the events told
    pub party: BTreeSet<String>,
    /// dialogs running now: dialog resource and instance
    pub dialogs: BTreeMap<i64, String>,
    /// combats running now (by combat GUID)
    pub combats: BTreeSet<String>,
    /// the fight the story holds still, and since when
    pub paused: Option<(String, std::time::Instant)>,
    /// the characters whose turn is running in combat (GUIDs; party members next in the initiative share a turn)
    pub turns: BTreeSet<String>,
    /// how many combat and turn events came (a fight's progress: a fight with none for long has stalled)
    pub fight_events: i64,
    /// each quest's unlocked steps, in the order they came
    pub quests: BTreeMap<String, Vec<String>>,
    /// the story's flags seen set, and those found not set
    pub flags: super::flags::Flags,
    /// characters seen dying (GUIDs)
    pub dead: BTreeSet<String>,
    /// who killed whom: the killer's GUID by the dead one's (a body does not talk to its killer)
    pub killers: BTreeMap<String, String>,
    /// the credits rolled: the playthrough is complete
    pub credits: bool,
    /// who or what a tadpole specimen last came into the hold of (one of the party, or a body the story put it on), until the Illithid Powers screen is thought of
    pub tadpole_found: Option<String>,
    /// the things themselves of the kinds the line takes that are made only on the way (by the kind's GUID)
    pub made: BTreeMap<String, String>,
    /// who was made whole at once, as by a long rest, each time anew (see [`MADE_WHOLE`])
    pub whole: Vec<String>,
    /// whether the dragon Ansur was knocked out of the air (see [`OUT_OF_THE_AIR`])
    pub crashed: bool,
    /// what fell out of things broken and bodies, the latest last (the ore of a vein lies where it fell)
    pub fallen: Vec<String>,
    /// what the party's passed checks have shown, and who noticed each, until it is seen to (see `story::loot::finds`)
    pub finds: Vec<(String, String)>,
    /// the coins listeners have tossed a performer of the party's (see `story::upkeep::busk`)
    pub coins: u32,
    /// how the game judged the performance under way, once it has
    pub judged: Option<bool>,
    /// who came to listen to it
    pub listeners: BTreeSet<String>,
    /// the camp's chest, as the game last named it (at every load, and where the party's camp is another), until the packs' keeper takes it over
    pub camp_chest: Option<String>,
    /// the talks running in which one of the party passed a check (their resources)
    pub passed: BTreeSet<String>,
    /// when the party's newest roll in a talk was lost (None once one was won after it)
    pub lost_roll: Option<std::time::Instant>,
    /// a movie (cutscene) started and has not finished
    pub movie: bool,
    /// characters in camp (GUIDs): sent there by a rest, back with the camp's way out
    pub camp: BTreeSet<String>,
    /// characters able to take a short rest now (GUIDs; the game allows two between long rests)
    pub short_rest: BTreeSet<String>,
    /// a long rest started and has not finished
    pub resting: bool,
    /// how many long rests ended (finished, called off, or failed to start)
    pub rests_ended: i64,
    /// when a long rest was called off, till it is known whether the party woke from it (see `upkeep::nights::cut_short`)
    pub rest_cut: Option<std::time::Instant>,
    /// when the last fight ended
    pub fought: Option<std::time::Instant>,
    /// each character's last few spells and attacks, cast or refused (GUIDs), oldest first
    pub casts: BTreeMap<String, Vec<Cast>>,
    /// the event at which the game last took up an order to cast of each character's (GUIDs): told at once, long before the cast
    pub taken_up: BTreeMap<String, i64>,
    /// the last spell or blow each character was seen to begin, the event that told of it and when it was heard of (by GUID)
    pub begun: BTreeMap<String, (i64, String, std::time::Instant)>,
    /// when the events were last read
    pub heard_at: Option<std::time::Instant>,
    /// the event at which each caster was last counterspelled (GUIDs)
    pub countered: BTreeMap<String, i64>,
    /// the round of the running fight, as the engine last started one
    pub round: i64,
    /// how many turns started, whoever's
    pub turn_starts: i64,
    /// the characters whose last turn the engine said ended
    pub ended_turns: BTreeSet<String>,
    /// whose turn (GUIDs) the engine has started and not told the end of
    pub running: BTreeSet<String>,
    /// whose turn the engine started before it told of the end of the one before, and when (its milliseconds)
    pub overlapping: BTreeMap<String, i64>,
    /// how many short rests the party's members took, each counted
    pub short_rests: i64,
    /// how many long rests finished
    pub long_rests: i64,
    /// who stands in a sphere of silence: for each one (its GUID) the spheres it stands in, by the number the game gives each silencing
    /// (two spheres may lie over one another: the end of the one is not the end of the other)
    pub silences: BTreeMap<String, BTreeMap<i64, String>>,
    /// when somebody was last silenced
    pub hushed: Option<std::time::Instant>,
    /// the spheres of silence that stand, and who keeps each in mind (GUIDs)
    pub spheres: BTreeMap<String, String>,
    /// who was taken out of the running fight by whom (GUIDs: the one paralysed, held, put to sleep ..., and the one who did it), each pair once
    pub disabled: Vec<(String, String)>,
    /// the newest answer to each roll the bot asked the story for (by the name it asked under): the event it came at, what it was rolled against, and whether it succeeded
    pub rolls: BTreeMap<String, (i64, String, bool)>,
    /// when the game last told that a use of something tried once (the explorer's) was over
    pub used_at: Option<std::time::Instant>,
    /// the event that told of the last use of anything each of the party was done with (a potion drunk, a device worked), and of each waypoint's shrine found
    pub uses: BTreeMap<String, i64>,
    /// whether one of the party is at a door it was sent to open, and when the last of those came open
    pub door: (bool, Option<std::time::Instant>),
    /// what came open since the ways were last told of it (`chart::passages::came_open`)
    pub opened: Vec<String>,
    /// when the game last told that an elixir was drunk
    pub drunk: Option<std::time::Instant>,
    /// when the game last told that each had come to the end of a walk ordered in a fight, or of one it was called back by
    pub arrived: BTreeMap<String, std::time::Instant>,
    /// the round of the fight each of the Foundry's motivators was dropped in
    pub dropped: BTreeMap<String, i64>,
    /// when the game last told that a use an objective ordered was over
    pub use_over: Option<std::time::Instant>,
    /// when the party was struck out of a fight by what is not of the party (a statue's beam, a trap), and by what, newest last
    pub hurt: Vec<(std::time::Instant, String)>,
    /// who took part in a conversation (GUIDs), and when each last came into one
    pub spoke: std::collections::BTreeMap<String, std::time::Instant>,
    /// when the game last moved each of the party elsewhere at once (a passage that leads elsewhere, the map's journey; GUIDs)
    pub moved_at: BTreeMap<String, std::time::Instant>,
    /// those of the party a passage or a journey took far off of late (GUIDs)
    pub carried: BTreeMap<String, Carried>,
    /// what one of the party used last (its full name), and when
    pub last_use: Option<(String, std::time::Instant)>,
    /// the ladder each of the party last took, how many times in a row, and when last (GUIDs)
    pub climbs: BTreeMap<String, (String, u32, std::time::Instant)>,
    /// until when blows are not counted: the party has just left what struck it
    pub unhurt_until: Option<std::time::Instant>,
    /// who struck one of the party in the running fight (their full names, until the fight ends): whoever strikes is a foe, whatever the bot was told of it (see `combat::plans::bystander`)
    pub strikers: std::collections::BTreeSet<String>,
    /// the number of the cast each made last (GUIDs)
    pub loosed: BTreeMap<String, serde_json::Value>,
    /// the last event that told of somebody struck or missed (GUIDs): whether what was loosed at them got to them
    pub reached: BTreeMap<String, i64>,
    /// whose turns ran out in the running fight with nothing done (their full names), and how many in a row: the game's own mind for them is stuck
    pub stuck: BTreeMap<String, u32>,
}

/// How long a blow out of a fight counts.
const HURT_KEPT: std::time::Duration = std::time::Duration::from_secs(10);

/// How soon after a climb the next up or down the same ladder is one in a row with it.
const CLIMBS_ON: std::time::Duration = std::time::Duration::from_secs(5);
/// How many climbs of one ladder in a row are the engine going on with it by itself: up and down once may be somebody's errand.
const CLIMBS_LOOP: u32 = 3;

/// Whether an event told at `ms` (milliseconds of the calendar; 0 where none is told) is of late.
pub(super) fn fresh(ms: i64) -> bool {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    ms <= 0 || now.saturating_sub(u128::try_from(ms).unwrap_or_default()) < HURT_KEPT.as_millis()
}

impl GameState {
    /// How many blows out of a fight the party has taken of late (see [`Self::hurt`]).
    pub fn hurts(&self) -> usize {
        self.hurt.iter().filter(|(t, _)| t.elapsed() < HURT_KEPT).count()
    }

    /// When the last of them was struck.
    pub fn last_hurt(&self) -> Option<std::time::Instant> {
        self.hurt.iter().map(|(t, _)| *t).max()
    }

    /// What struck those blows, each once.
    pub fn hurt_by(&self) -> std::collections::BTreeSet<String> {
        self.hurt.iter().filter(|(t, _)| t.elapsed() < HURT_KEPT).map(|(_, by)| by.clone()).collect()
    }

    /// Forgets the blows taken, and counts none for a while: the party leaves what struck it, and the blows struck
    /// before it was gone come told after (they once sent it fleeing from the cliffs it had fled to).
    pub fn forget_hurts(&mut self) {
        self.hurt.clear();
        self.unhurt_until = Some(std::time::Instant::now() + HURT_KEPT);
    }

    /// Whether `who` goes up and down one ladder over and over: the engine goes on with it of itself.
    pub fn loops_on_a_ladder(&self, who: &str) -> bool {
        self.climbs.get(guid(who)).is_some_and(|(_, times, last)| *times >= CLIMBS_LOOP && last.elapsed() < CLIMBS_ON)
    }

    /// Notes that `who` began to use `item`, where that is a ladder.
    fn climbed(&mut self, who: &str, item: &str) {
        if item.contains("Ladder") || item.contains("LADDER") {
            let before = self.climbs.get(guid(who)).filter(|(ladder, _, last)| ladder == item && last.elapsed() < CLIMBS_ON).map_or(0, |(_, times, _)| *times);
            self.climbs.insert(guid(who).to_string(), (item.to_string(), before + 1, std::time::Instant::now()));
        }
    }

    /// Notes one of the party taken elsewhere at once, where that is farther than a jump or a ladder goes.
    fn taken_far(&mut self, e: &Event) {
        let spot = |i: usize| [e.f(i), e.f(i + 1), e.f(i + 2)];
        let (from, to) = (spot(2), spot(5));
        if flat_distance(from, to) <= FAR_OFF.0 && (from[1] - to[1]).abs() <= FAR_OFF.1 {
            return;
        }
        let times = self.carried.get(guid(e.s(0))).filter(|c| c.last.elapsed() < TO_AND_FRO).map_or(0, |c| c.times);
        self.carried.insert(guid(e.s(0)).to_string(), Carried { times: times + 1, last: std::time::Instant::now(), owed: true });
    }

    /// Whether the story has held a fight of the party's still for `this_long`, and no talk or picture is on it waits for.
    pub(crate) fn held_still(&self, this_long: std::time::Duration) -> bool {
        self.paused.as_ref().is_some_and(|(fight, since)| self.combats.contains(fight) && since.elapsed() >= this_long) && !self.in_dialog()
    }

    /// Whether `name` is one of the party's.
    pub(crate) fn ours(&self, name: &str) -> bool {
        name.contains("Player") || self.party.contains(guid(name))
    }

    /// Whether credits rolled now are the story's end.
    pub(crate) fn ends_here(&self) -> bool {
        self.flags.contains(BRAIN_CLAIMED) || self.level.as_deref().is_none_or(|l| l.starts_with("EPI"))
    }

    /// Takes in one event.
    pub fn apply(&mut self, e: &Event) {
        self.cursor = self.cursor.max(e.seq);
        match e.name.as_str() {
            "bg3bot:StoryLoaded" => {
                let stories = self.stories + 1;
                let credits = self.credits;
                // (The story tells but once what it makes: Gortash's gloves were forgotten at every load, "it is not there", and the party set out for the
                // brain without the stone in them, 2026-12-23. A thing the save loaded does not have is told by its not being about.)
                let made = std::mem::take(&mut self.made);
                *self = GameState { cursor: self.cursor, stories, credits, made, ..GameState::default() };
            }
            "LevelGameplayStarted" => {
                self.level = Some(e.s(0).to_string());
                // (A level of another playthrough: the credits rolled for the one before.)
                self.credits = self.credits && e.s(0).starts_with("EPI");
            }
            "LevelUnloading" => {
                if self.level.as_deref() == Some(e.s(0)) {
                    self.level = None;
                }
            }
            "CharacterJoinedParty" => drop(self.party.insert(guid(e.s(0)).to_string())),
            "CharacterLeftParty" => {
                self.party.remove(guid(e.s(0)));
            }
            "DialogStarted" => drop(self.dialogs.insert(e.i(1), e.s(0).to_string())),
            "DialogActorJoined" if fresh(e.ms) => drop(self.spoke.insert(guid(e.s(2)).to_string(), std::time::Instant::now())),
            "DialogEnded" => {
                self.dialogs.remove(&e.i(1));
                self.passed.remove(e.s(0));
            }
            "CombatStarted" => {
                self.fight_events += 1;
                self.combats.insert(guid(e.s(0)).to_string());
            }
            "CombatPaused" => self.paused = Some((guid(e.s(0)).to_string(), std::time::Instant::now())),
            "CombatResumed" => self.paused = None,
            "CombatEnded" => {
                self.fight_events += 1;
                self.fought = Some(std::time::Instant::now());
                self.combats.remove(guid(e.s(0)));
                if self.combats.is_empty() {
                    self.turns.clear();
                    self.running.clear();
                    self.overlapping.clear();
                    self.disabled.clear();
                    self.strikers.clear();
                    self.dropped.clear();
                    self.reached.clear();
                    self.stuck.clear();
                    self.round = 0;
                }
            }
            "StatusApplied" => {
                // (Who lays such a status on whom: a fight's strikers are told apart from those who take the party's own out of it, turn after turn.)
                let (whom, status, by) = (guid(e.s(0)), e.s(1), guid(e.s(2)));
                if status == SILENCED {
                    self.hushed = Some(std::time::Instant::now());
                }
                if status == SILENCED && !by.starts_with("00000000") {
                    self.silences.entry(whom.to_string()).or_default().insert(e.i(3), by.to_string());
                }
                if status == SILENCES_ABOUT {
                    self.spheres.insert(whom.to_string(), by.to_string());
                }
                if MADE_WHOLE.contains(&status) {
                    self.whole.push(whom.to_string());
                }
                if status == OUT_OF_THE_AIR {
                    self.crashed = true;
                }
                // (Half a mind flayer: the Emperor's gift brings six points of its own to spend, see `menus::tadpoles`.)
                if status == HALF_ILLITHID {
                    self.tadpole_found = Some(whom.to_string());
                }
                let pair = (whom.to_string(), by.to_string());
                if !self.combats.is_empty() && whom != by && !by.starts_with("00000000") && DISABLING.iter().any(|d| status.contains(d)) && !self.disabled.contains(&pair) {
                    self.disabled.push(pair);
                }
            }
            "StatusRemoved" if e.s(1) == SILENCED => {
                let whom = guid(e.s(0));
                if let Some(of) = self.silences.get_mut(whom) {
                    of.remove(&e.i(3));
                    if of.is_empty() {
                        self.silences.remove(whom);
                    }
                }
            }
            // (The sphere gone silences nobody any more, whether the game tells of each one or not.)
            "StatusRemoved" if e.s(1) == SILENCES_ABOUT => {
                let sphere = guid(e.s(0));
                self.spheres.remove(sphere);
                self.silences.values_mut().for_each(|of| of.retain(|_, by| by != sphere));
                self.silences.retain(|_, of| !of.is_empty());
            }
            "CombatRoundStarted" => self.round = e.i(1),
            "CombatTurnTimedOut" => *self.stuck.entry(e.s(0).to_string()).or_default() += 1,
            "UsingSpell" if !self.stuck.is_empty() => {
                self.stuck.remove(e.s(0));
            }
            "TurnStarted" => {
                self.fight_events += 1;
                self.turn_starts += 1;
                self.turns.insert(guid(e.s(0)).to_string());
                self.ended_turns.remove(guid(e.s(0)));
                if !self.running.insert(guid(e.s(0)).to_string()) {
                    self.overlapping.insert(guid(e.s(0)).to_string(), e.ms);
                }
            }
            "TurnEnded" => {
                self.fight_events += 1;
                // (One whose turn comes with another's than the round before has the new one started a moment before the end of the old one is told: the cleric's floating
                // weapon was taken to have had its turn, nobody ended it, and the fight stood for a minute and a half until a save was loaded, 2026-12-23.)
                let of_the_last = self.overlapping.remove(guid(e.s(0))).is_some_and(|started| e.ms - started <= SAME_MOMENT);
                if !of_the_last {
                    self.turns.remove(guid(e.s(0)));
                    self.running.remove(guid(e.s(0)));
                    self.ended_turns.insert(guid(e.s(0)).to_string());
                }
            }
            "QuestUpdateUnlocked" | "SubQuestUpdateUnlocked" => {
                let steps = self.quests.entry(e.s(1).to_string()).or_default();
                if !steps.iter().any(|s| s == e.s(2)) {
                    steps.push(e.s(2).to_string());
                }
            }
            "QuestAccepted" => {
                self.quests.entry(e.s(1).to_string()).or_default();
            }
            "FlagSet" => self.flags.insert(e.s(0)),
            "FlagCleared" => self.flags.remove(e.s(0)),
            // (A blow at a hit proxy is told of by the proxy's name here alone: the damage goes by its owner's.)
            "MissedBy" | "HitProxy" => {
                self.reached.insert(guid(e.s(0)).to_string(), e.seq);
            }
            "AttackedBy" => {
                let (struck, by) = (e.s(0), e.s(1));
                self.reached.insert(guid(struck).to_string(), e.seq);
                // (Told in the log, whatever did it: what harmed the party out of a fight was nowhere to be read afterwards.)
                if e.i(4) > 0 && !self.in_combat() && self.ours(struck) && fresh(e.ms) {
                    log_info!(LOG, "{struck} is hurt out of a fight: {} points of {}, by {by} with {} ({})", e.i(4), e.s(3), e.s(2), e.s(5));
                }
                // (Whoever hurts the party in a fight is a foe, be it of the lot the bot was told to leave be: Cazador's spawn in the ritual room, held in its runes, struck the party's own down while the four of them ended turn after turn for want of an enemy in sight, 2026-12-21.)
                if e.i(4) > 0 && self.in_combat() && self.ours(struck) && !self.ours(by) && !by.is_empty() && !by.starts_with("NULL_") {
                    self.strikers.insert(by.to_string());
                }
                // (A blow that hurts, struck anew: not the ticks of a bleeding that goes along wherever the party goes, which sent it fleeing from three harmless places one after another. Nor one of long ago: a bot started again reads the game's events from before it, and fled from the village for blows struck in another land.)
                let blow = e.i(4) > 0 && e.s(5) == "Attack" && fresh(e.ms) && self.unhurt_until.is_none_or(|t| std::time::Instant::now() >= t);
                if blow && !self.in_combat() && self.ours(struck) && !self.ours(by) && !by.is_empty() && !by.starts_with("NULL_") {
                    self.hurt.retain(|(t, _)| t.elapsed() < HURT_KEPT);
                    self.hurt.push((std::time::Instant::now(), by.to_string()));
                }
            }
            "Died" => {
                self.dead.insert(guid(e.s(0)).to_string());
            }
            "KilledBy" => drop(self.killers.insert(guid(e.s(0)).to_string(), guid(e.s(1)).to_string())),
            "Resurrected" => {
                self.dead.remove(guid(e.s(0)));
            }
            "UseStarted" if self.ours(e.s(0)) => {
                self.climbed(e.s(0), e.s(1));
                self.last_use = Some((e.s(1).to_string(), std::time::Instant::now()));
            }
            "Teleported" if self.ours(e.s(0)) => {
                self.moved_at.insert(guid(e.s(0)).to_string(), std::time::Instant::now());
                self.taken_far(e);
            }
            "TeleportedToCamp" => {
                self.camp.insert(guid(e.s(0)).to_string());
            }
            "TeleportedFromCamp" => {
                self.camp.remove(guid(e.s(0)));
            }
            "ShortRestCapable" => {
                if e.i(1) == 1 {
                    self.short_rest.insert(guid(e.s(0)).to_string());
                } else {
                    self.short_rest.remove(guid(e.s(0)));
                }
            }
            "CastedSpell" if e.s(1) == "Projectile_GEB_Perform_TossCoin" => self.coins += 1,
            "OnCrimeInvestigatorSwitchedState" if e.s(3) == "Confronting" => {
                self.listeners.insert(e.s(1).to_string());
            }
            "RollResult" if e.s(0) == "CRIME_MusicalPerformance_PerformanceCheck" => self.judged = Some(e.i(3) == 1),
            "CastSpell" => {
                self.loosed.insert(guid(e.s(0)).to_string(), e.args.get(4).cloned().unwrap_or_default());
            }
            "CastedSpell" | "CastSpellFailed" => {
                let made = e.args.get(4).is_some_and(|id| self.loosed.get(guid(e.s(0))) == Some(id));
                let kept = self.casts.entry(guid(e.s(0)).to_string()).or_default();
                kept.push(Cast { seq: e.seq, spell: e.s(1).to_string(), refused: e.name == "CastSpellFailed" && !made, at: std::time::Instant::now() });
                if kept.len() > CASTS_KEPT {
                    kept.remove(0);
                }
            }
            "OnStoryOverride" => {
                self.taken_up.insert(guid(e.s(0)).to_string(), e.seq);
            }
            "UsingSpell" => {
                self.begun.insert(guid(e.s(0)).to_string(), (e.seq, e.s(1).to_string(), std::time::Instant::now()));
            }
            // (A counterspell that takes: what was being cast is cast and spent all the same, though the game then says it failed.)
            "UsingSpellOnTarget" if e.s(2).contains("Counterspell_Success") => {
                self.countered.insert(guid(e.s(1)).to_string(), e.seq);
            }
            "ShortRested" => self.short_rests += 1,
            "LongRestStarted" => self.resting = true,
            "LongRestFinished" | "LongRestCancelled" | "LongRestStartFailed" => {
                self.resting = false;
                self.rests_ended += 1;
                self.rest_cut = (e.name == "LongRestCancelled").then(std::time::Instant::now);
                if e.name == "LongRestFinished" {
                    self.long_rests += 1;
                }
            }
            "EntityEvent" if e.s(1) == "bg3bot_elixir" => self.drunk = Some(std::time::Instant::now()),
            "EntityEvent" if matches!(e.s(1), "bg3bot_close_in" | "bg3bot_follow") => {
                self.arrived.insert(guid(e.s(0)).to_string(), std::time::Instant::now());
            }
            "EntityEvent" if e.s(1) == "LOW_SteelWatchFoundry_SwitchDropped" => {
                self.dropped.insert(e.s(0).to_string(), self.round);
            }
            "EntityEvent" if e.s(1) == "bg3bot_use" => self.use_over = Some(std::time::Instant::now()),
            "EntityEvent" if e.s(1) == "bg3bot_door" => self.door.0 = true,
            "UseFinished" if self.ours(e.s(0)) => drop(self.uses.insert(guid(e.s(0)).to_string(), e.seq)),
            "DualEntityEvent" if e.s(2) == "WaypointDiscovered" => drop(self.uses.insert(guid(e.s(1)).to_string(), e.seq)),
            "Opened" => {
                self.opened.push(e.s(0).to_string());
                if self.door.0 {
                    self.door = (false, Some(std::time::Instant::now()));
                }
            }
            "EntityEvent" if e.s(1) == "bg3bot_tinker" => self.used_at = Some(std::time::Instant::now()),
            "RollResult" if e.s(0).starts_with("bg3bot_") => {
                self.rolls.insert(e.s(0).to_string(), (e.seq, e.s(2).to_string(), e.i(3) == 1));
            }
            // (What is hidden is rolled for by the game itself as one of the party comes near it: passed, the thing is there to be used.)
            "RollResult" if e.s(0).ends_with("HiddenItemCheck") && e.i(3) == 1 && self.ours(e.s(1)) => self.found(e.s(1), e.s(2)),
            "DualEntityEvent" if e.s(2) == "PUZZLE_DiscoveredHiddenItem" && self.ours(e.s(0)) => self.found(e.s(0), e.s(1)),
            "UserCampChestChanged" if e.s(1).contains("CampChest") => self.camp_chest = Some(e.s(1).to_string()),
            "DialogRollResult" if self.ours(e.s(0)) => {
                self.lost_roll = (e.i(1) != 1 && fresh(e.ms)).then(std::time::Instant::now);
                if e.i(1) == 1 {
                    self.passed.insert(e.s(2).to_string());
                }
            }
            "DroppedBy" => self.fell(e.s(0)),
            "TemplateRemovedFrom" if e.s(0).contains("CriticalExecution") => self.fell(e.s(1)), // (taken out of a vanishing double's pack, not dropped)
            // (What the Adamantine Forge has cast lies on its anvil, as the level read again tells too.)
            "EnteredLevel" if e.s(0).contains("FurnaceWithBark") => drop(self.made.insert("FurnaceWithBark".into(), e.s(0).to_string())),
            "EnteredLevel" if e.s(0).contains("Stone_A_Socket_Wolf") => drop(self.made.insert("WolfRuneSocket".into(), e.s(0).to_string())),
            "ItemEnteredTrigger" | "TagSet" if e.s(0).contains(CASTING) => drop(self.made.insert(CASTING.into(), e.s(0).to_string())),
            // (A tadpole specimen come into a pack: it is one to spend from then on, see `menus::tadpoles`.)
            "TemplateAddedTo" if e.s(0).contains("TadpolePowerJar") => self.tadpole_found = Some(e.s(2).to_string()),
            // (Gortash's gloves are made as he falls, and may end up in a pouch by him: which thing they are is told only now.)
            "TemplateAddedTo" if crate::play::story::loot::jars::made_on_the_body(e.s(0)) => {
                self.made.insert(guid(e.s(0)).to_string(), e.s(1).to_string());
            }
            // (A deed of somebody's background: a point of inspiration for the whole party, four at most, spent on failed rolls by `dialog`.)
            "BackgroundGoalRewarded" if fresh(e.ms) => log_info!(LOG, "{} earned the party a point of inspiration", e.s(0)),
            // (The second act's lost end, Gale let off at Moonrise, and the last battle's roll them too, over the party's graves: only
            // those after the party six months on are the story's end, and those of a brain claimed for one's own, which no party follows:
            // the game goes to its main menu from there (Act3c_END_GodsAndMonsters.txt, `GameEnd`), and the save before was played over again.)
            "CreditsEnded" => self.credits = self.credits || self.ends_here(),
            "MovieStarted" => self.movie = true,
            "MovieFinished" | "MoviePlaylistFinished" => self.movie = false,
            _ => {}
        }
    }

    /// Notes that `what` lies about for the party to take.
    fn fell(&mut self, what: &str) {
        self.fallen.push(what.to_string());
        let over = self.fallen.len().saturating_sub(FALLEN_KEPT);
        self.fallen.drain(..over);
    }

    /// Notes that `who` of the party found `what`, once.
    fn found(&mut self, who: &str, what: &str) {
        if !what.is_empty() && !what.starts_with("NULL_") && !self.finds.iter().any(|(_, w)| guid(w) == guid(what)) {
            self.finds.push((who.to_string(), what.to_string()));
        }
    }

    /// Whether one of the party has passed a check in a talk that runs now.
    pub fn passed_in_talk(&self) -> bool {
        self.dialogs.values().any(|d| self.passed.contains(d))
    }

    /// Takes in events, oldest first (those already read are skipped).
    pub fn apply_all(&mut self, events: &[Event]) {
        let after = self.cursor;
        for e in events.iter().filter(|e| e.seq > after) {
            self.apply(e);
        }
        self.heard_at = Some(std::time::Instant::now());
    }

    /// Whether the game has left an order to cast unanswered: given to `who` at `since`, after event `seq`, and neither taken up
    /// nor refused in what was read `within` that or later.
    pub fn unanswered(&self, who: &str, seq: i64, since: std::time::Instant, within: std::time::Duration) -> bool {
        let after = |seq_of: Option<&i64>| seq_of.is_some_and(|&at| at > seq);
        self.heard_at.is_some_and(|at| at >= since + within) && !after(self.taken_up.get(guid(who))) && !after(self.casts.get(guid(who)).and_then(|casts| casts.last()).map(|c| &c.seq))
    }

    /// What became of a spell or an attack `who` was ordered after event `seq` (`ordered` tells whether a spell's name is the one ordered): Some(false) once it was cast, Some(true) when the
    /// game refused it, None while neither is heard. (A character also casts and is refused things nobody ordered: an attack of opportunity that found no one in reach. Only the one ordered counts.)
    /// (A refusal the ordered one's beginning follows was not the order's: the game ends whatever blow the character was still aiming before it takes up the one ordered, and says so with the
    /// same words. Taken for a refusal, the order was given again, which ended the blow just begun, 2026-12-18. Nor is one of the cast just made, by its number: loosed all the same, 2026-12-26.)
    pub fn outcome(&self, who: &str, seq: i64, ordered: impl Fn(&str) -> bool) -> Option<bool> {
        let begun = self.begun.get(guid(who)).filter(|(_, spell, _)| ordered(spell)).map_or(0, |(at, ..)| *at);
        let since = self.casts.get(guid(who))?.iter().filter(|c| c.seq > seq && ordered(&c.spell) && !(c.refused && c.seq < begun));
        // (One counterspelled was no refusal.)
        let countered = self.countered.get(guid(who)).is_some_and(|&at| at > seq);
        since.map(|c| c.refused && !countered).min()
    }

    /// Whether `who` was done with a use of anything after the event `seq`.
    pub fn use_ended(&self, who: &str, seq: i64) -> bool {
        self.uses.get(guid(who)).is_some_and(|at| *at > seq)
    }

    /// Whether anything loosed or struck at `target` got to it after the event `seq`, hit or missed.
    pub fn came_to(&self, target: &str, seq: i64) -> bool {
        self.reached.get(guid(target)).is_some_and(|at| *at > seq)
    }

    /// Whether a combat is running.
    pub fn in_combat(&self) -> bool {
        !self.combats.is_empty()
    }

    /// Whether a dialog is running.
    pub fn in_dialog(&self) -> bool {
        !self.dialogs.is_empty()
    }

    /// Whether `character` is in camp.
    pub fn in_camp(&self, character: &str) -> bool {
        self.camp.contains(guid(character))
    }
}

#[cfg(test)]
impl GameState {
    /// Whether a quest step was unlocked.
    fn has_step(&self, quest: &str, step: &str) -> bool {
        self.quests.get(quest).is_some_and(|s| s.iter().any(|x| x == step))
    }

    /// Whether a flag (by name, the GUID part ignored) was seen set.
    fn has_flag(&self, name: &str) -> bool {
        self.flags.named(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    /// An event.
    fn ev(seq: i64, name: &str, args: &[Value]) -> Event {
        Event { seq, name: name.into(), args: args.to_vec(), ms: 0 }
    }

    #[test]
    fn a_door_and_a_draught_are_over_as_the_game_tells() {
        let mut s = GameState::default();
        s.apply(&ev(1, "Opened", &[json!("DOOR_1")]));
        assert_eq!(s.door, (false, None), "a door nobody of the party was sent to");
        s.apply(&ev(2, "EntityEvent", &[json!("Tav"), json!("bg3bot_door")]));
        s.apply(&ev(3, "Opened", &[json!("DOOR_1")]));
        assert!(!s.door.0 && s.door.1.is_some(), "open: the way goes on");
        let drinks = |seq| ev(seq, "UseFinished", &[json!("S_Player_Karlach_2c76687d-93a2-477b-8b18-8a14b549304c"), json!("CONS_Potion"), json!(1)]);
        s.apply(&drinks(5));
        let karlach = "2c76687d-93a2-477b-8b18-8a14b549304c";
        assert!(s.use_ended(karlach, 4) && !s.use_ended(karlach, 5), "a use ordered after it is not over by it");
    }

    #[test]
    fn blows_out_of_a_fight_from_what_is_not_of_the_party_count() {
        let mut s = GameState::default();
        let blow = |seq, struck: &str, by: &str, damage: i64, cause: &str| ev(seq, "AttackedBy", &[json!(struck), json!(by), json!(by), json!("Radiant"), json!(damage), json!(cause)]);
        let hit = |seq, struck: &str, by: &str| blow(seq, struck, by, 5, "Attack");
        s.apply(&hit(1, "S_Player_Gale_x", "S_UND_RightTurretHelper_y"));
        s.apply(&hit(2, "S_Player_Gale_x", "S_Player_Laezel_z"));
        s.apply(&hit(3, "S_UND_Myconid_a", "S_UND_RightTurretHelper_y"));
        s.apply(&hit(4, "S_Player_Gale_x", "NULL_00000000-0000-0000-0000-000000000000"));
        s.apply(&blow(4, "S_Player_Gale_x", "S_HAG_SpikeTrap_z", 2, "StatusTick"));
        s.apply(&blow(4, "S_Player_Gale_x", "S_HAG_SpikeTrap_z", 0, "Attack"));
        assert_eq!(s.hurts(), 1, "only the turret's blow on a party member");
        s.apply(&ev(5, "CombatStarted", &[json!("combat")]));
        s.apply(&hit(6, "S_Player_Gale_x", "S_UND_Bulette_b"));
        assert_eq!(s.hurts(), 1, "a fight's blows are the fight's");
        s.forget_hurts();
        assert_eq!(s.hurts(), 0);
        s.combats.clear();
        s.apply(&hit(7, "S_Player_Gale_x", "S_UND_RightTurretHelper_y"));
        assert_eq!(s.hurts(), 0, "none counted just after leaving");
        s.unhurt_until = None;
        let mut old = hit(7, "S_Player_Gale_x", "S_UND_RightTurretHelper_y");
        old.ms = 1;
        s.apply(&old);
        assert_eq!(s.hurts(), 0, "a blow of long ago, read at a start");
    }

    #[test]
    fn a_ladder_gone_up_and_down_for_ever_is_seen() {
        let mut s = GameState::default();
        let takes = |seq, who: &str, ladder: &str| ev(seq, "UseStarted", &[json!(who), json!(ladder)]);
        s.apply_all(&[takes(1, "S_Player_ShadowHeart_x", "TOOL_Ladder_Cliff_1"), takes(2, "S_Player_ShadowHeart_x", "TOOL_Ladder_Cliff_1")]);
        assert!(!s.loops_on_a_ladder("S_Player_ShadowHeart_x"), "up and down once");
        s.apply(&takes(3, "S_Player_ShadowHeart_x", "TOOL_Ladder_Cliff_2"));
        s.apply(&takes(4, "S_Player_ShadowHeart_x", "DOOR_Wood_3"));
        assert!(!s.loops_on_a_ladder("S_Player_ShadowHeart_x"), "another ladder, and a door");
        s.apply_all(&[takes(5, "S_Player_ShadowHeart_x", "TOOL_Ladder_Cliff_2"), takes(6, "S_Player_ShadowHeart_x", "TOOL_Ladder_Cliff_2")]);
        assert!(s.loops_on_a_ladder("S_Player_ShadowHeart_x") && !s.loops_on_a_ladder("S_Player_Gale_y"));
    }

    #[test]
    fn events_build_the_state() {
        let mut s = GameState::default();
        s.apply_all(&[
            ev(1, "bg3bot:StoryLoaded", &[json!("load"), json!(true)]),
            ev(2, "LevelGameplayStarted", &[json!("TUT_Avernus_C"), json!(0)]),
            ev(3, "CharacterJoinedParty", &[json!("S_Player_Laezel_58a69333-40bf-8358-1d17-fff240d7fb12")]),
            ev(4, "DialogStarted", &[json!("TUT_Start_X"), json!(5)]),
            ev(5, "QuestUpdateUnlocked", &[json!("Elves_x"), json!("TUT_NautiloidEscape"), json!("Start")]),
            ev(6, "CombatStarted", &[json!("Combat_1")]),
            ev(7, "TurnStarted", &[json!("S_Player_Laezel_58a69333-40bf-8358-1d17-fff240d7fb12")]),
            ev(8, "FlagSet", &[json!("TUT_Start_State_AvatarWokeUp_001_67326df5-8ad8-43f2-a92a-138f2e21c1c2"), json!("NULL"), json!(0)]),
        ]);
        assert_eq!(s.level.as_deref(), Some("TUT_Avernus_C"));
        assert!(s.party.contains("58a69333-40bf-8358-1d17-fff240d7fb12"));
        assert!(s.in_dialog() && s.in_combat());
        assert!(s.has_step("TUT_NautiloidEscape", "Start"));
        assert!(s.has_flag("TUT_Start_State_AvatarWokeUp_001"));
        assert!(s.turns.contains("58a69333-40bf-8358-1d17-fff240d7fb12"));
        s.apply_all(&[ev(9, "DialogEnded", &[json!("TUT_Start_X"), json!(5)]), ev(10, "CombatEnded", &[json!("Combat_1")])]);
        assert!(!s.in_dialog() && !s.in_combat() && s.turns.is_empty());
        s.apply_all(&[ev(11, "CombatStarted", &[json!("Combat_2")]), ev(12, "CombatPaused", &[json!("Combat_2")])]);
        assert!(s.held_still(std::time::Duration::ZERO), "held still by the story");
        s.apply_all(&[ev(13, "CombatEnded", &[json!("Combat_2")])]);
        s.apply_all(&[ev(3, "CharacterLeftParty", &[json!("S_Player_Laezel_58a69333-40bf-8358-1d17-fff240d7fb12")])]);
        assert_eq!(s.party.len(), 1, "an old event is not read twice");
    }

    #[test]
    fn rests_and_the_camp_are_followed() {
        let host = "Elves_Female_High_Player_6575b236-e351-4acc-8867-be9d97342808";
        let mut s = GameState::default();
        s.apply_all(&[ev(1, "ShortRestCapable", &[json!(host), json!(1)]), ev(2, "LongRestStarted", &[]), ev(3, "TeleportedToCamp", &[json!(host)])]);
        assert!(s.resting && s.in_camp("6575b236-e351-4acc-8867-be9d97342808") && s.short_rest.contains("6575b236-e351-4acc-8867-be9d97342808"));
        s.apply_all(&[ev(4, "LongRestFinished", &[]), ev(5, "TeleportedFromCamp", &[json!(host)]), ev(6, "ShortRestCapable", &[json!(host), json!(0)])]);
        assert!(!s.resting && !s.in_camp(host) && s.short_rest.is_empty());
        s.apply_all(&[ev(7, "ShortRested", &[json!(host)]), ev(8, "LongRestStarted", &[]), ev(9, "LongRestCancelled", &[])]);
        assert_eq!((s.short_rests, s.long_rests, s.rests_ended), (1, 1, 2), "a rest called off is no rest");
        assert!(s.rest_cut.is_some(), "and the party may lie asleep still");
        s.apply_all(&[ev(10, "LongRestFinished", &[])]);
        assert!(s.rest_cut.is_none());
    }

    #[test]
    fn casts_refused_and_turns_started_are_counted() {
        let gale = "S_Player_Gale_ad9af97d-75da-406a-ae13-7071c563f604";
        let mut s = GameState::default();
        s.apply_all(&[ev(1, "TurnStarted", &[json!(gale)]), ev(2, "CastedSpell", &[json!(gale), json!("Projectile_FireBolt")]), ev(3, "TurnStarted", &[json!("S_Goblin_1")])]);
        let bolt = |spell: &str| spell == "Projectile_FireBolt";
        assert_eq!((s.turn_starts, s.outcome(gale, 1, bolt), s.outcome(gale, 2, bolt)), (2, Some(false), None));
        s.apply(&ev(4, "CastSpellFailed", &[json!(gale), json!("Target_MainHandAttack")]));
        assert_eq!(s.outcome(gale, 2, bolt), None, "an attack of opportunity refused is not the bolt ordered");
        s.apply(&ev(5, "CastSpellFailed", &[json!(gale), json!("Projectile_FireBolt")]));
        assert_eq!(s.outcome(gale, 2, bolt), Some(true));
        s.apply(&ev(6, "CastedSpell", &[json!(gale), json!("Projectile_FireBolt")]));
        assert_eq!(s.outcome(gale, 2, bolt), Some(false), "cast after all: that counts");
        let foe = "S_Mage_1";
        s.apply_all(&[ev(40, "UsingSpellOnTarget", &[json!(foe), json!(gale), json!("Target_Counterspell_Success")]), ev(41, "CastSpellFailed", &[json!(gale), json!("Projectile_Fireball")])]);
        assert_eq!(s.outcome(gale, 39, |spell| spell == "Projectile_Fireball"), Some(false), "counterspelled: spent, not refused");
        let numbered = |seq, name: &str, id: &str| ev(seq, name, &[json!(gale), json!("Projectile_Disintegrate"), json!("projectile"), json!(""), json!(id)]);
        s.apply_all(&[numbered(42, "CastSpell", "203880"), numbered(43, "CastSpellFailed", "203880"), numbered(44, "CastSpellFailed", "0")]);
        assert_eq!(s.outcome(gale, 41, |spell| spell.contains("Disintegrate")), Some(false), "made and loosed at a hit proxy, whatever the game says after");
        assert_eq!(s.outcome(gale, 43, |spell| spell.contains("Disintegrate")), Some(true), "none was made for this one");
        for seq in 7..30 {
            s.apply(&ev(seq, "CastedSpell", &[json!(gale), json!("Projectile_FireBolt")]));
        }
        assert_eq!(s.casts[guid(gale)].len(), CASTS_KEPT);
    }

    #[test]
    fn the_end_of_the_turn_before_does_not_end_the_one_just_started() {
        let weapon = "Spiritual_Weapon_Greataxe_f3c3b225-95c7-52fa-4a3f-80ff0ce4373e";
        let at = |seq, ms, name: &str| Event { ms, ..ev(seq, name, &[json!(weapon)]) };
        let mut s = GameState::default();
        s.apply_all(&[at(1, 1_000, "TurnStarted"), at(2, 9_535, "TurnStarted"), at(3, 9_535, "TurnEnded")]);
        assert!(s.turns.contains(guid(weapon)) && !s.ended_turns.contains(guid(weapon)), "that end was the first round's");
        s.apply_all(&[at(4, 9_900, "TurnEnded")]);
        assert!(s.turns.is_empty() && s.ended_turns.contains(guid(weapon)), "this one is its own");
        s.apply_all(&[at(5, 20_000, "TurnStarted"), at(6, 20_000, "TurnEnded")]);
        assert!(s.turns.is_empty(), "started and ended in one moment, with none before it left open: it had none");
        s.apply_all(&[at(7, 30_000, "TurnStarted"), at(8, 40_000, "TurnStarted"), at(9, 45_000, "TurnEnded")]);
        assert!(s.turns.is_empty(), "an end that comes later is the running one's, whatever was never told before");
    }

    #[test]
    fn an_order_to_cast_the_game_says_nothing_of_is_unanswered() {
        let (mut s, since) = (GameState::default(), std::time::Instant::now());
        let (gale, none) = ("S_Player_Gale_1", std::time::Duration::ZERO);
        assert!(!s.unanswered(gale, 3, since, none), "nothing was read since");
        s.apply_all(&[ev(3, "OnStoryOverride", &[json!(gale)]), ev(4, "OnStoryOverride", &[json!("S_Player_Laezel_1")])]);
        assert!(s.unanswered(gale, 3, since, none), "taken up before the order, and another's after it");
        assert!(!s.unanswered(gale, 3, since, std::time::Duration::from_secs(60)), "too soon to tell");
        s.apply_all(&[ev(5, "OnStoryOverride", &[json!(gale)])]);
        assert!(!s.unanswered(gale, 3, since, none));
        s.apply_all(&[ev(7, "CastSpellFailed", &[json!(gale), json!("Projectile_Jump")])]);
        assert!(!s.unanswered(gale, 6, since, none), "refused is an answer");
    }

    #[test]
    fn which_thing_was_made_outlasts_a_load() {
        let gloves = "MAG_Gortash_Gloves_f7d87a7a-e5aa-4bc9-ba51-4e2df3e0bae0";
        let mut s = GameState::default();
        s.apply_all(&[ev(1, "TemplateAddedTo", &[json!(gloves), json!("63ae103a-b370-45ae-8c9c-46f8f8f8d4f0")]), ev(2, "bg3bot:StoryLoaded", &[])]);
        assert_eq!(s.made.get(guid(gloves)).map(String::as_str), Some("63ae103a-b370-45ae-8c9c-46f8f8f8d4f0"));
    }

    #[test]
    fn the_answer_to_a_roll_the_bot_asked_for_is_kept_by_the_name_it_asked_under() {
        let mut s = GameState::default();
        s.apply(&ev(4, "RollResult", &[json!("bg3bot_pick"), json!("Tav"), json!("S_Chest_1"), json!(1), json!(0), json!(0)]));
        assert_eq!(s.rolls["bg3bot_pick"], (4, "S_Chest_1".to_string(), true));
        s.apply(&ev(9, "RollResult", &[json!("bg3bot_pick"), json!("Tav"), json!("S_Chest_1"), json!(0), json!(0), json!(0)]));
        assert_eq!(s.rolls["bg3bot_pick"], (9, "S_Chest_1".to_string(), false), "the newest answer");
        s.apply(&ev(10, "RollResult", &[json!("LOW_SomeRoll"), json!("Tav"), json!("S_Door"), json!(1), json!(0), json!(0)]));
        assert_eq!(s.rolls.len(), 1, "the story's own rolls are none of the bot's");
    }

    #[test]
    fn one_turned_half_illithid_has_tadpoles_to_spend() {
        let (karlach, none) = ("S_Player_Karlach_2c76687d-93a2-477b-8b18-8a14b549304c", "00000000-0000-0000-0000-000000000000");
        let mut s = GameState::default();
        s.apply(&ev(1, "StatusApplied", &[json!(karlach), json!("BLESS"), json!(none), json!(1)]));
        assert_eq!(s.tadpole_found, None, "another status is none of it");
        assert!(s.whole.is_empty());
        s.apply(&ev(1, "StatusApplied", &[json!(karlach), json!("TUT_RESTORATION"), json!(none), json!(9)]));
        assert!(s.whole.len() == 1 && s.whole[0].contains("2c76687d"), "bathed in Raphael's pool");
        assert!(!s.crashed);
        s.apply(&ev(3, "StatusApplied", &[json!("S_WYR_SkeletalDragon_67770922-5e0a-40c5-b3f0-67e8eb50493a"), json!(OUT_OF_THE_AIR), json!(none), json!(3)]));
        assert!(s.crashed, "Ansur was struck out of the air");
        s.apply(&ev(2, "StatusApplied", &[json!(karlach), json!("TAD_PARTIAL_CEREMORPH"), json!(none), json!(2)]));
        assert!(s.tadpole_found.is_some_and(|who| who.contains("2c76687d")), "the powers screen is to be gone through for them");
    }

    #[test]
    fn turns_that_run_out_are_counted_until_the_one_acts() {
        let (mut s, dragon) = (GameState::default(), "S_WYR_SkeletalDragon_67770922-5e0a-40c5-b3f0-67e8eb50493a");
        s.apply_all(&[ev(1, "CombatTurnTimedOut", &[json!(dragon)]), ev(2, "CombatTurnTimedOut", &[json!(dragon)])]);
        assert_eq!(s.stuck.get(dragon), Some(&2), "two turns with nothing done");
        s.apply_all(&[ev(3, "UsingSpell", &[json!(dragon), json!("Target_Slam_Dragon_Skeletal")])]);
        assert!(s.stuck.is_empty(), "he fights after all");
    }

    #[test]
    fn who_stands_in_a_silence_is_known_with_the_sphere_it_stands_in() {
        let (gale, sphere) = ("S_Player_Gale_ad9af97d-75da-406a-ae13-7071c563f604", "5c2eac14-d66f-b9ee-5b65-0a85b2a5b8a2");
        let mut s = GameState::default();
        s.apply(&ev(1, "StatusApplied", &[json!(gale), json!("SILENCED"), json!(sphere), json!(58601)]));
        assert_eq!(s.silences["ad9af97d-75da-406a-ae13-7071c563f604"][&58601], sphere);
        s.apply(&ev(2, "StatusRemoved", &[json!(gale), json!("BLESS"), json!("00000000-0000-0000-0000-000000000000"), json!(0)]));
        assert_eq!(s.silences.len(), 1, "another status gone is not the silence gone");
        s.apply(&ev(3, "StatusRemoved", &[json!(gale), json!("SILENCED"), json!("00000000-0000-0000-0000-000000000000"), json!(58601)]));
        assert!(s.silences.is_empty(), "out of the sphere");
    }

    #[test]
    fn of_two_silences_over_one_another_the_end_of_one_leaves_the_other() {
        let (gale, none) = ("ad9af97d-75da-406a-ae13-7071c563f604", "00000000-0000-0000-0000-000000000000");
        let (one, other) = ("Helper_Spell_Silence_5c2eac14-d66f-b9ee-5b65-0a85b2a5b8a2", "Helper_Spell_Silence_9c2eac14-d66f-b9ee-5b65-0a85b2a5b8a3");
        let (priest, officer) = ("S_LOW_BaneiteOfficer19_0b5a37de-60f3-403c-b5e8-b74afd50fa3d", "S_LOW_BaneiteOfficer08_015d02bd-0c8e-41c8-a6da-df92d71084d2");
        let mut s = GameState::default();
        for (n, sphere, by) in [(1, one, priest), (2, other, officer)] {
            s.apply(&ev(n, "StatusApplied", &[json!(sphere), json!("SILENCED_AURA"), json!(by), json!(n)]));
            s.apply(&ev(n, "StatusApplied", &[json!(gale), json!("SILENCED"), json!(sphere), json!(n)]));
        }
        assert_eq!(s.spheres[guid(one)], guid(priest), "who keeps it in mind");
        s.apply(&ev(3, "StatusRemoved", &[json!(gale), json!("SILENCED"), json!(none), json!(1)]));
        assert_eq!(s.silences[gale].values().collect::<Vec<_>>(), [guid(other)], "still in the other");
        s.apply(&ev(4, "StatusRemoved", &[json!(other), json!("SILENCED_AURA"), json!(none), json!(2)]));
        assert!(s.silences.is_empty(), "the sphere is gone, and the silence with it");
        assert_eq!(s.spheres.len(), 1);
    }

    #[test]
    fn who_takes_whom_out_of_a_fight_is_kept_for_the_fight() {
        let (laezel, ghast) = ("S_Player_Laezel_58a69333-40bf-8358-1d17-fff240d7fb12", "9487bdb9-54b1-4e13-88cd-55340c8369d4");
        let mut s = GameState::default();
        s.apply(&ev(1, "StatusApplied", &[json!(laezel), json!("PARALYZED"), json!(ghast), json!(1)]));
        assert!(s.disabled.is_empty(), "out of a fight: a trap's doing, nobody to strike for it");
        s.apply(&ev(2, "CombatStarted", &[json!("Combat_1")]));
        s.apply(&ev(3, "StatusApplied", &[json!(laezel), json!("PARALYZED"), json!(ghast), json!(1)]));
        s.apply(&ev(4, "StatusApplied", &[json!(laezel), json!("PARALYZED"), json!(ghast), json!(2)]));
        s.apply(&ev(5, "StatusApplied", &[json!(laezel), json!("BLESS"), json!("3ed74f06-3c60-42dc-83f6-f034cb47c679"), json!(3)]));
        s.apply(&ev(6, "StatusApplied", &[json!(laezel), json!("DOWNED"), json!("00000000-0000-0000-0000-000000000000"), json!(0)]));
        assert_eq!(s.disabled, [("58a69333-40bf-8358-1d17-fff240d7fb12".to_string(), ghast.to_string())]);
        s.apply(&ev(7, "CombatEnded", &[json!("Combat_1")]));
        assert!(s.disabled.is_empty());
    }

    #[test]
    fn what_a_passed_check_shows_is_kept_until_it_is_seen_to() {
        let (gale, plank) = ("S_Player_Gale_ad9af97d-75da-406a-ae13-7071c563f604", "S_LOW_DocksMiniboosters_LoosePlank_48c2156e-a6f1-4ad2-b4eb-5c1b87e2e237");
        let mut s = GameState::default();
        let rolled = |seq, who: &str, won: i64| ev(seq, "RollResult", &[json!("GLO_CONST_HiddenItemCheck"), json!(who), json!(plank), json!(won), json!(0), json!(0)]);
        s.apply_all(&[rolled(1, gale, 0), rolled(2, "S_LOW_Fisher_f306cae3-65b2-4312-b52c-2bc53aa79fde", 1)]);
        assert!(s.finds.is_empty(), "a failed check, and another's");
        s.apply_all(&[rolled(3, gale, 1), ev(4, "DualEntityEvent", &[json!(gale), json!(plank), json!("PUZZLE_DiscoveredHiddenItem")])]);
        assert_eq!(s.finds, [(gale.to_string(), plank.to_string())], "told twice, kept once");
    }

    #[test]
    fn a_performance_is_listened_to_judged_and_paid_for() {
        let (bard, one) = ("S_GLO_Hirelings_Bard_4d3c9cb3-ca34-46ba-9c81-44081270bfde", "S_LOW_Elfsong_Patron_004_6c8278f3-21ca-439b-0000-000000000000");
        let mut s = GameState::default();
        s.apply_all(&[
            ev(1, "OnCrimeInvestigatorSwitchedState", &[json!(77), json!(one), json!("Idle"), json!("Confronting")]),
            ev(2, "RollResult", &[json!("CRIME_MusicalPerformance_PerformanceCheck"), json!(bard), json!(bard), json!(1), json!(0), json!(0)]),
            ev(3, "OnCrimeInvestigatorSwitchedState", &[json!(77), json!(one), json!("Confronting"), json!("Idle")]),
            ev(4, "CastedSpell", &[json!(one), json!("Projectile_GEB_Perform_TossCoin"), json!("Projectile"), json!("None"), json!(9)]),
        ]);
        assert_eq!((s.listeners.len(), s.judged, s.coins), (1, Some(true), 1));
    }

    #[test]
    fn a_passage_taken_to_and_fro_is_told_from_a_jump() {
        let karlach = "S_Player_Karlach_2c76687d-93a2-477b-8b18-8a14b549304c";
        let moved = |seq, from: [f64; 3], to: [f64; 3]| {
            let at = |p: [f64; 3]| p.map(|c| json!(c));
            let nobody = json!("NULL_00000000-0000-0000-0000-000000000000");
            ev(seq, "Teleported", &[&[json!(karlach), nobody][..], &at(from), &at(to), &[json!("Invalid")]].concat())
        };
        let (cellar, inn) = ([4.2, -1.3, -737.3], [-55.7, 21.5, 144.0]);
        let mut s = GameState::default();
        s.apply(&moved(1, cellar, [12.0, 4.0, -737.0]));
        assert!(s.carried.is_empty(), "a jump");
        s.apply(&moved(2, cellar, inn));
        assert_eq!(s.carried.values().map(|c| (c.times, c.owed)).collect::<Vec<_>>(), [(1, true)]);
        s.apply(&moved(3, inn, cellar));
        assert_eq!(s.carried.values().map(|c| (c.times, c.owed)).collect::<Vec<_>>(), [(2, true)], "and back at once");
    }

    #[test]
    fn the_game_names_the_camps_chest_at_every_load() {
        let mut s = GameState::default();
        s.apply_all(&[ev(1, "UserCampChestChanged", &[json!(65537), json!("NULL_00000000-0000-0000-0000-000000000000")])]);
        assert_eq!(s.camp_chest, None);
        let chest = "CONT_PlayerCampChest_A_427587bd-8efc-11cc-a2e8-875cd2b2c52e";
        s.apply_all(&[ev(2, "UserCampChestChanged", &[json!(65537), json!(chest)])]);
        assert_eq!(s.camp_chest.as_deref(), Some(chest));
    }

    #[test]
    fn a_check_passed_in_a_talk_counts_while_that_talk_runs() {
        let (wyll, talk) = ("S_Player_Wyll_c774d764-4a17-48dc-b470-32ace9ce447d", "GLO_SteelWatcher_e1768e5c-37f4-2803-840b-28fd0677cf9e");
        let mut s = GameState::default();
        let rolled = |seq, won: i64| ev(seq, "DialogRollResult", &[json!(wyll), json!(won), json!(talk), json!(0), json!(0)]);
        s.apply_all(&[ev(1, "DialogStarted", &[json!(talk), json!(16890)]), rolled(2, 0)]);
        assert!(!s.passed_in_talk() && s.lost_roll.is_some());
        s.apply(&rolled(3, 1));
        assert!(s.lost_roll.is_none());
        assert!(s.passed_in_talk());
        s.apply(&ev(4, "DialogEnded", &[json!(talk), json!(16890)]));
        assert!(!s.passed_in_talk() && s.passed.is_empty(), "the next talk begins afresh");
    }

    #[test]
    fn only_the_credits_after_the_party_end_the_story() {
        let rolled_in = |level: &str| {
            let mut s = GameState::default();
            s.apply(&ev(1, "LevelGameplayStarted", &[json!(level)]));
            s.apply(&ev(2, "CreditsEnded", &[]));
            s.credits
        };
        assert!(rolled_in("EPI_Main_A"));
        assert!(!rolled_in("SCL_Main_A") && !rolled_in("END_Main"), "the party's end, not the story's: a save is loaded");
    }

    #[test]
    fn the_credits_of_a_brain_claimed_end_the_story_where_they_roll() {
        let mut s = GameState::default();
        s.apply(&ev(1, "LevelGameplayStarted", &[json!("END_Main")]));
        s.apply(&ev(2, "FlagSet", &[json!(BRAIN_CLAIMED), json!("NULL"), json!(0)]));
        s.apply(&ev(3, "CreditsEnded", &[]));
        assert!(s.credits, "no party six months after follows them");
        s.apply(&ev(4, "bg3bot:StoryLoaded", &[json!("load"), json!(true)]));
        s.apply(&ev(5, "LevelGameplayStarted", &[json!("END_Main")]));
        s.apply(&ev(6, "CreditsEnded", &[]));
        assert!(!s.credits, "a save from before it, and the battle lost");
    }

    #[test]
    fn a_new_story_forgets_the_old_one_but_not_the_credits() {
        let mut s = GameState { credits: true, ..Default::default() };
        s.apply(&ev(1, "LevelGameplayStarted", &[json!("EPI_Main_A")]));
        s.apply(&ev(2, "bg3bot:StoryLoaded", &[json!("load"), json!(true)]));
        assert_eq!((s.level.clone(), s.stories, s.credits), (None, 1, true));
        s.apply(&ev(3, "LevelGameplayStarted", &[json!("TUT_Avernus_C")]));
        assert!(!s.credits, "a level of the next playthrough: the credits were the last one's");
    }
}
