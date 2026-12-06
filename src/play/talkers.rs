//! Whoever has something to say: the game puts a "!" over them, and over their marker on the map. Quests are given
//! and handed in so, companions open their stories so. The map's data tells which characters want to talk (their
//! markers' `WantsToTalk`), where each is and who it is: the host walks up to the nearest within reach and asks it to
//! talk, as a player clicks it. The conversation is answered engaging ([`WISHES`]), and each is spoken to once in a
//! while at most.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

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
/// How long a walk up to somebody may take before they are left for later.
const WALK_TIME: Duration = Duration::from_secs(45);
/// How long after speaking to somebody (or failing to) they are left be.
const AGAIN: Duration = Duration::from_secs(20 * 60);
/// How long after asking somebody to talk the conversation is given to begin and end before the wishes are dropped.
const TALK_TIME: Duration = Duration::from_secs(20);
/// How long a conversation asked for is given to begin before anything else is done.
const OPENING: Duration = Duration::from_secs(5);
/// How near the host the people are looked for that are spoken to with everyone, in metres.
const EVERYONE_NEAR: f64 = 30.0;
/// What the walks up to them are for, in the log.
const PURPOSE: &str = "somebody has something to say";

/// What the bot remembers of who wants to talk.
#[derive(Debug, Clone, Default)]
pub struct Talkers {
    /// when the map was last looked at
    looked: Option<Instant>,
    /// who is walked up to, and since when
    going: Option<(String, Instant)>,
    /// who was spoken to (or could not be got to), and when
    spoken: BTreeMap<String, Instant>,
    /// when the last was asked to talk, while its wishes are on
    asked: Option<Instant>,
    /// the people looked at once for a talk with everyone (spoken to or not worth it: none is looked at twice)
    chatted: std::collections::BTreeSet<String>,
}

impl Talkers {
    /// Forgets what was under way (a game loaded: whoever was spoken to since the save wants to talk again).
    pub fn loaded(&mut self) {
        *self = Talkers::default();
    }
}

/// What the names of the hag and her kind hold: nobody speaks to them (see `fair`).
const HAGS: &str = "S_HAG_Hag";
/// How far from somebody the map's way may end for them to be got to (a perch, a ledge: the talk reaches a few metres).
const REACHED: f64 = 6.0;

/// Whether a walk gets up to `who` (the map's way ends near them, or the level has no map): a talk is not walked towards
/// across a ditch or a cliff, which held the party a while for each of the spiders about a goblin camp.
fn reachable(player: &mut Player, host: &str, here: Pos, who: &str) -> Result<bool, BridgeError> {
    let Some(at) = player.bridge.position(who)? else { return Ok(false) };
    Ok(story::chart::short_of(player, host, here, at)?.is_none_or(|short| short <= REACHED))
}

/// Whether the one who wants to talk may be spoken to: alive, not hostile, not spoken to of late.
fn fair(player: &Player, host: &str, who: &str) -> Result<bool, BridgeError> {
    // (Not the hag: her price for a favour is an eye, and the Hag-eyed debuff that stays for good.)
    if who.contains(HAGS) {
        return Ok(false);
    }
    if same(who, host) || player.story.talkers.spoken.get(guid(who)).is_some_and(|t| t.elapsed() < AGAIN) {
        return Ok(false);
    }
    Ok(!player.bridge.is("IsDead", who)? && !player.bridge.is_enemy(host, who)?)
}

/// Goes on to whoever has something to say: the step, or None when nobody near does (or the walk to them is no way). With
/// `everyone` (the party is exploring), the other named people about are spoken to too, once: nothing is left
/// unspoken to that a player would click.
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
    if player.story.talkers.asked.is_some_and(|t| t.elapsed() < OPENING) && player.story.dialog_seen.is_none_or(|d| d.elapsed() > OPENING) {
        return Ok(Some(Step::Waited("a conversation asked for is to begin".into())));
    }
    if let Some((who, since)) = player.story.talkers.going.clone() {
        if since.elapsed() > WALK_TIME {
            log_info!(LOG, "{who} is not got to: left for later");
            player.story.talkers.spoken.insert(guid(&who).to_string(), Instant::now());
            player.story.talkers.going = None;
            return Ok(None);
        }
        if !story::travel::walk_up(player, host, &who, story::TALK_NEAR, story::TALK_RANGE, PURPOSE)? {
            if story::travel::walk_up_stalled(player, host, &who) {
                // (No way leads there: the host stood for the whole of WALK_TIME for a small spider across a ditch, and the
                // standstill gave the exploration up.)
                log_info!(LOG, "{who} is not to be got to (no way leads nearer): left for later");
                player.story.talkers.spoken.insert(guid(&who).to_string(), Instant::now());
                player.story.talkers.going = None;
                return Ok(None);
            }
            return Ok(Some(Step::Acted(format!("walking up to {who}, who has something to say"))));
        }
        log_info!(LOG, "talking to {who}, who has something to say");
        player.story.talkers.going = None;
        player.story.talkers.spoken.insert(guid(&who).to_string(), Instant::now());
        player.story.talkers.asked = Some(Instant::now());
        if player.story.errand.is_none() {
            player.story.errand = Some(WISHES);
        }
        player.bridge.talk(&who, host)?;
        return Ok(Some(Step::Acted(format!("asked {who} to talk"))));
    }
    if player.story.talkers.looked.is_some_and(|t| t.elapsed() < LOOK_EVERY) {
        return Ok(None);
    }
    player.story.talkers.looked = Some(Instant::now());
    let Some(here) = player.bridge.position(host)? else { return Ok(None) };
    let mut near: Vec<(f64, String)> = player
        .bridge
        .map_markers()?
        .into_iter()
        .filter(|m| m.wants_to_talk && !m.uuid.is_empty())
        .filter_map(|m| m.at.map(|[x, z]| (flat_distance(here, [x, here[1], z]), m.uuid)))
        .filter(|(d, _)| *d <= NEAR)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (d, who) in near {
        if fair(player, host, &who)? {
            if !reachable(player, host, here, &who)? {
                player.story.talkers.spoken.insert(guid(&who).to_string(), Instant::now());
                continue;
            }
            log_info!(LOG, "{who} has something to say ({d:.0} m off): going over");
            player.story.talkers.going = Some((who.clone(), Instant::now()));
            return Ok(Some(Step::Acted(format!("going over to {who}"))));
        }
    }
    if !everyone {
        return Ok(None);
    }
    // (The rest of the named people about, nearest first: friendly, living, not of the party, each spoken to once.)
    let party = story::party(player)?;
    let mut others: Vec<(f64, String)> = Vec::new();
    for who in player.bridge.characters_around(host, EVERYONE_NEAR)? {
        if !who.starts_with("S_") || player.story.talkers.chatted.contains(guid(&who)) || party.iter().any(|m| same(m, &who)) || crate::play::party::teammate(player, &who) {
            continue;
        }
        if let Some(at) = player.bridge.position(&who)? {
            others.push((flat_distance(at, here), who));
        }
    }
    others.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (d, who) in others {
        player.story.talkers.chatted.insert(guid(&who).to_string());
        if fair(player, host, &who)? && reachable(player, host, here, &who)? {
            log_info!(LOG, "{who} ({d:.0} m off) is spoken to: nothing is left unspoken to");
            player.story.talkers.going = Some((who.clone(), Instant::now()));
            return Ok(Some(Step::Acted(format!("going over to {who}"))));
        }
    }
    Ok(None)
}
