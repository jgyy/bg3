//! The party: who is in it, and what one of it must be given.
//!
//! The walkthrough recruits its companions by name; whoever else joins (a Harper for the assault on the towers) is
//! learnt from the game, which names the characters it counts as the player's own.
//!
//! The company never fights itself: nobody of it is ever struck by the bot ([`teammate`]), and where the game has
//! turned one of it against the others (a quarrel in camp that a failed roll brought to blows: [`turned`]) the
//! last save is loaded and the moment played again, as a player takes back what must not stand.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::story::walkthrough::urge::Lead;
use super::story::{self, company, host, walkthrough};
use super::{Player, Step};
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::campaigns::Pick;
use crate::logging::Logger;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.party");

/// The six the walkthrough recruits: the party's company from the day each is met. None of them is ever struck by
/// the bot, whatever the game makes of them for a moment. (Whoever joins later is of the company once it has been
/// in the party: one met as an enemy first is fought until then.)
pub const TEAM: [&str; 6] = [walkthrough::SHADOWHEART, walkthrough::LAEZEL, walkthrough::GALE, walkthrough::ASTARION, walkthrough::WYLL, walkthrough::KARLACH];

/// Companions to be recruited later, never struck either: Halsin (met in a bear's shape) and Jaheira.
const TO_JOIN: [&str; 2] = [walkthrough::HALSIN, walkthrough::JAHEIRA];
/// The camp's pets to be, never struck either (a cub may turn on the party in the fight for its mother: that is no
/// quarrel of the company's).
const PETS: [&str; 3] = [walkthrough::SCRATCH, walkthrough::OWLBEAR_CUB, walkthrough::BOO];

/// Whether `who` is one of the camp's pets (the courier's dog, the owlbear cub, Minsc's hamster).
pub fn pet(who: &str) -> bool {
    PETS.iter().any(|p| same(p, who))
}

/// Whether `who` is one of the party's company (the host, a companion in the party or in its camp, one who has
/// been in the party, or one to be recruited later).
pub fn teammate(player: &Player, who: &str) -> bool {
    company(player, who) || player.story.roster.iter().any(|r| same(r, who))
}

/// Whether `who` is of the company proper: the host, the companions of the walkthrough, the camp's pets. Nobody of it is ever a foe,
/// whatever the game says for a moment. (Whoever else the game counts among the party, a follower asked along for a quest, is a
/// [`teammate`] but may turn on it: Glut, asked along to see the duergar dead, refused his war on Spaw's circle and set on the party,
/// and the party, taking him for one of its own, ended turn after turn "with no enemy in sight" while he killed it, 2026-12-19.)
///
/// (Jaheira and Minsc come for the Dark Urge once it has taken its father's gift, and are fought then: see `walkthrough::urge`.)
pub fn company(player: &Player, who: &str) -> bool {
    if parted(player, who) {
        return false;
    }
    TEAM.iter().chain(TO_JOIN.iter()).chain(PETS.iter()).any(|t| same(t, who)) || player.story.host().is_some_and(|h| same(h, who))
}

/// Whether `who` is one of the two who come to kill the Dark Urge that has taken its father's gift, whatever is said to them.
fn parted(player: &Player, who: &str) -> bool {
    player.story.lead.accepted && [walkthrough::JAHEIRA, walkthrough::MINSC].iter().any(|t| same(t, who))
}

/// One of the company the host now sees as an enemy, if any (a quarrel in camp that came to blows: nothing the
/// party fights out, see [`super::Player`]'s step). Asked of the game in one go.
pub fn turned(player: &Player, host: &str) -> Result<Option<&'static str>, BridgeError> {
    // (Only one who stands in the host's own level, alive: the game calls whoever it has not placed yet an enemy.)
    // (Minthara and Minsc, met as enemies, from the day they are of the company.)
    let company: Vec<&'static str> = TEAM.iter().chain(TO_JOIN.iter()).copied().chain(company::joined_late(&player.kept)).filter(|t| !parted(player, t)).collect();
    let asks: Vec<Value> = company
        .iter()
        .flat_map(|t| [json!({ "query": "IsEnemy", "args": [host, t, null] }), json!({ "query": "GetDistanceTo", "args": [host, t, null] }), json!({ "query": "IsDead", "args": [t, null] })])
        .collect();
    let answers = player.bridge.batch(&asks)?;
    let int = |k: usize, at: usize| answers.get(k).and_then(|a| a.pointer(&format!("/args/{at}"))).and_then(Value::as_i64);
    let near = |k: usize| answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer("/args/2")).and_then(Value::as_f64).is_some_and(|d| d < SAME_PLACE);
    Ok(company.iter().enumerate().find(|(i, _)| int(3 * i, 2) == Some(1) && near(3 * i + 1) && int(3 * i + 2, 1) == Some(0)).map(|(_, t)| *t))
}

/// The statuses by which an enemy takes one of the party for its own for a while (the game then calls the victim an enemy of the host): a duergar Mind Master's
/// mastery (two turns; `Target_MindMastery_Duergar`, `IsConcentration`), a dominated person, a dominated beast, the possession of Oskar's beloved ghost. The victim
/// is back as the fight's turns pass, or the moment the one who holds it falls. (Haarlep's charm holds one for three turns, a blow ends it: the save was loaded
/// in the first round of that fight for Gale, 2026-12-26.)
pub const CONTROLLING: [&str; 8] = ["MIND_MASTERY", "DOMINATE_PERSON", "DOMINATE_BEAST", "DOMINATE_MONSTER", "LOW_GHOST_POSSESSED", "INCUBUS_CHARM", "PLANAR_BINDING", "UND_NERE_COERCION"];
/// How long a company's member under a [`CONTROLLING`] status is waited for before it counts as a quarrel (three rounds of a fight are three minutes at the longest).
const CONTROL_HOLDS: Duration = Duration::from_secs(200);
/// How long one of the company the game calls an enemy is waited for in a fight, with no status of control known on it, before it counts as a quarrel.
const FIGHT_FLICKER: Duration = Duration::from_secs(30);
/// How long after it began the wait is told of (so that it is said once, not at every look).
const AMONG_OURSELVES_EVERY_TELL: Duration = Duration::from_secs(4);

/// The status of control `mate` is under, if any.
pub(crate) fn controlling_status(player: &Player, mate: &str) -> Result<Option<&'static str>, BridgeError> {
    let asks: Vec<Value> = CONTROLLING.iter().map(|s| json!({ "query": "HasActiveStatus", "args": [mate, s, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    Ok(CONTROLLING.iter().zip(&answers).find(|(_, a)| a.pointer("/args/2").and_then(Value::as_i64) == Some(1)).map(|(s, _)| *s))
}

/// Statuses that last for good (nothing removes them, a rest does not): Auntie Ethel's eye, Volo's operation, the prisoners' curse of
/// Cazador's palace. No character is ever left with one: the save before it is loaded. (The curses of the Necromancy of Thay and of the
/// Tharchiate Codex are not of them: Remove Curse lifts those, `combat::kit::days`.)
pub const LASTING: [&str; 9] = [
    "LOW_STORMSHORETABERNACLE_GODCURSED",
    "GLO_PIXIECURSE",
    "HAG_HAGEYED",
    "CAMP_VOLO_LOBOTOMY",
    "LOW_CAZADORSPALACE_PRISONERSCURSE",
    "CRE_BRAINDAMAGE_INT",
    "CRE_BRAINDAMAGE_WIS",
    "CRE_BRAINDAMAGE_CON",
    "UND_MONKAMULET_HAUNTED",
];

/// The first of the party's members (and the host) that has one of the [`LASTING`] statuses, with the status, if any. Asked of
/// the game in one go.
pub fn lasting_debuff(player: &mut Player, host: &str) -> Result<Option<(String, &'static str)>, BridgeError> {
    let mut who: Vec<String> = super::story::party(player)?;
    if !who.iter().any(|w| crate::bridge::osi::same(w, host)) {
        who.push(host.to_string());
    }
    let asks: Vec<Value> = who.iter().flat_map(|w| LASTING.iter().map(move |s| json!({ "query": "HasActiveStatus", "args": [w, s, null] }))).collect();
    if asks.is_empty() {
        return Ok(None);
    }
    let answers = player.bridge.batch(&asks)?;
    let has = |k: usize| answers.get(k).and_then(|a| a.pointer("/args/2")).and_then(Value::as_i64) == Some(1);
    Ok(who.iter().enumerate().find_map(|(i, w)| LASTING.iter().enumerate().find(|(j, _)| has(LASTING.len() * i + j)).map(|(_, s)| (w.clone(), *s))))
}

/// How many times one objective may trap the party (a save loaded each time) before it is given up.
const TRAPS_MOST: u32 = 3;

/// The prison pocket of Moonrise Towers: its level, its box (east and west, north and south, in metres: the belongings' chest stands
/// at [568, 33, -654]) and the objective before which the party is kept out of it.
const JAIL: (&str, [f64; 4], &str) = ("SCL_Main_A", [480.0, 720.0, -740.0, -540.0], "storm Moonrise Towers up to the door of its roof");

/// What the story sets on each character it puts into a cell, in every act and whichever way it came there: for a crime owned up
/// to, for an arrest consented to, by a scene (`PROC_CrimeTeleportCharacterToPrison`: the grove's cells, the goblins' worg pens,
/// Last Light's cellar, Moonrise, Wyrm's Rock and the Lower City's barracks).
const IMPRISONED: &str = "IsInPrison_c9b75b21-6eba-065e-7680-fc9a0c5838e4";
/// How often the party is looked at for it.
const JAIL_EVERY: Duration = Duration::from_secs(2);

/// How near the host one of the company stands to be in the same place as it (the camp, a hall, a field).
const SAME_PLACE: f64 = 150.0;

/// The companions the walkthrough recruits.
pub const COMPANIONS: [&str; 3] = [walkthrough::SHADOWHEART, walkthrough::LAEZEL, walkthrough::GALE];
/// Who takes the place of one of those where the host is that very one (an origin played), the first first.
const STAND_INS: [&str; 3] = [walkthrough::KARLACH, walkthrough::ASTARION, walkthrough::WYLL];

/// The three who walk with `host`: the walkthrough's companions, with another in the host's own place where the host
/// is one of them.
///
/// (The Dark Urge walks with Karlach in Gale's place: her courtship is what it is after, and she thinks better only of a host she walks with. After the first
/// act's goblins she stood at 17 with a host she had walked with for half of it, and asks nobody below 20, 2026-12-22.)
pub(crate) fn walking_with(host: &str, lead: Lead) -> Vec<&'static str> {
    let apart = |c: &&str| lead.urge && same(c, walkthrough::GALE);
    COMPANIONS.iter().chain(STAND_INS.iter()).copied().filter(|c| !same(c, host) && !apart(c)).take(COMPANIONS.len()).collect()
}

/// The companions a camp asks along to fill the party: the three who walk with the host, then the others the walkthrough
/// recruits (Gale is never asked: he is left in camp).
pub(crate) fn camp_candidates(host: &str, lead: Lead) -> Vec<&'static str> {
    let mut out = walking_with(host, lead);
    for c in [walkthrough::WYLL, walkthrough::ASTARION, walkthrough::KARLACH, walkthrough::HALSIN, walkthrough::JAHEIRA] {
        if !out.iter().any(|o| same(o, c)) {
            out.push(c);
        }
    }
    out.retain(|c| !same(c, host) && !same(c, walkthrough::GALE));
    out
}

/// The party's full size: a party short of it goes to camp to ask a companion along.
pub(crate) const FULL_PARTY: usize = 4;
/// How long a long rest asked for in camp may take to begin before it is given up.
pub(crate) const REST_CAMP_WAIT: Duration = Duration::from_secs(60);
/// How long the party's list is taken to hold.
const PARTY_AGE: Duration = Duration::from_millis(1500);
/// How far about the host its summons are looked for, in metres.
const SUMMONS_ABOUT: f64 = 40.0;
/// How often the game is asked who else has joined the party.
const ROSTER_AGE: Duration = Duration::from_secs(20);

/// Looks for party members the walkthrough does not know by name (the game names its player characters: those of
/// them in the party who are no summons and none of the known are kept, for as long as the bot runs).
fn muster(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    if player.story.roster_asked.is_some_and(|t| t.elapsed() < ROSTER_AGE) {
        return Ok(());
    }
    player.story.roster_asked = Some(Instant::now());
    player.story.lead = walkthrough::urge::look(player)?;
    let known = player.story.companions();
    let players = player.bridge.players()?;
    if !players.is_empty() && !players.iter().any(|c| same(c, host)) {
        // The character taken for the host is none of the player's own (the one shown while the avatar was made,
        // taken for it as the new game began): the avatar among them is the host.
        for c in &players {
            if player.bridge.is_avatar(c)? {
                log_info!(LOG, "{host} is none of the player's characters: the host is {c}");
                player.story.host = Some(crate::bridge::osi::guid(c).to_string());
                player.story.party = None;
                player.story.roster_asked = None;
                return Ok(());
            }
        }
    }
    let new: Vec<String> = players.into_iter().filter(|c| !same(c, host) && !known.iter().any(|k| same(k, c))).collect();
    for c in new {
        if player.bridge.in_party(&c)? && !player.bridge.is("IsSummon", &c)? {
            log_info!(LOG, "{c} is in the party");
            player.story.roster.push(c);
        }
    }
    Ok(())
}

/// Leaves the turn-based mode the game forces on the party (as the shadow curse first touches it, or the dead girl's in Szarr
/// Palace), as a player leaves it: in it every walk ends after a few metres. The party's summons leave it too: one of them left in
/// it holds all the others there, with no step of movement ever given back (Shadowheart's deva held the party in the palace's
/// cursed room until it was sent out of the mode itself). Nothing in a fight, a conversation, or while one goes on alone.
/// (Asked before the party is gathered: the curse's first touch held all four with the host 15 m ahead of the others, and it was
/// sent back for them for a minute, in vain, 2026-12-23.)
pub(crate) fn leave_turns(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    if player.state.in_combat() || player.state.in_dialog() || player.travel.solo {
        return Ok(());
    }
    let mut held = Vec::new();
    for member in party(player)? {
        if player.bridge.is("IsInForceTurnBasedMode", &member)? {
            held.push(member);
        }
    }
    if held.is_empty() {
        return Ok(());
    }
    for c in player.bridge.characters_around(host, SUMMONS_ABOUT)? {
        if !held.iter().any(|h| same(h, &c)) && player.bridge.is("IsInForceTurnBasedMode", &c)? && player.bridge.in_party(&c)? {
            held.push(c);
        }
    }
    for who in held {
        log_info!(LOG, "{who} leaves the forced turn-based mode");
        player.bridge.call("ForceTurnBasedMode", &[json!(who), json!(0)])?;
    }
    Ok(())
}

/// Asks in one request what every step asks about the party one thing at a time (who is in it, who is dead, where each
/// stands): each question of its own waits for the story's next tick, and a step spent half a second on them.
pub(crate) fn foresee(player: &Player) -> Result<(), BridgeError> {
    let Some(host) = player.story.host.clone() else { return Ok(()) };
    let mut asks: Vec<(&str, Vec<Value>)> = Vec::new();
    for c in player.story.companions() {
        asks.push(("IsPartyMember", vec![json!(c), json!(0), Value::Null]));
        asks.push(("IsDead", vec![json!(c), Value::Null]));
        asks.push(("GetPosition", vec![json!(c), Value::Null, Value::Null, Value::Null]));
    }
    for query in ["IsDead", "IsInCombat", "IsControlled", "GetRegion", "GetLevel"] {
        asks.push((query, vec![json!(host), Value::Null]));
    }
    asks.push(("GetPosition", vec![json!(host), Value::Null, Value::Null, Value::Null]));
    asks.push(("GetItemByTemplateInInventory", vec![json!(super::story::loot::lock::KIT), json!(host), Value::Null]));
    player.bridge.ask_ahead(&asks)
}

/// The party: the host and the living companions in it.
pub fn party(player: &mut Player) -> Result<Vec<String>, BridgeError> {
    if let Some((asked, list)) = &player.story.party {
        if asked.elapsed() < PARTY_AGE {
            return Ok(list.clone());
        }
    }
    let mut out: Vec<String> = host(player)?.into_iter().collect();
    if let Some(host) = out.first().cloned() {
        muster(player, &host)?;
    }
    for c in player.story.companions() {
        if player.bridge.in_party(&c)? && !player.bridge.is("IsDead", &c)? {
            out.push(c);
        }
    }
    player.bridge.set_household(&out);
    player.story.party = Some((Instant::now(), out.clone()));
    Ok(out)
}

/// The party's dead: those in it whom a fight killed, the host too (none who rises again of their own, the Nightsong). [`party`] lists
/// only the living, and the scroll of revivify read in a fight went over none of them: the Emperor lay dead through the Upper City's
/// fight, a scroll in every pack, 2026-12-17.
pub(crate) fn fallen(player: &mut Player) -> Result<Vec<String>, BridgeError> {
    let mut out = Vec::new();
    for c in host(player)?.into_iter().chain(player.story.companions()) {
        if !super::story::company::rises_again(&c) && player.bridge.in_party(&c)? && player.bridge.is("IsDead", &c)? && !out.contains(&c) {
            out.push(c);
        }
    }
    Ok(out)
}

/// How far from the host a member of the party may be, in metres, before the party counts as split (no save is made while it is).
const SPLIT_FAR: f64 = 200.0;

impl Player {
    /// A conversation the events tell of that the screen does not show may be a companion's: somebody spoke to it in
    /// passing, and the game shows a conversation only to the one in it (meanwhile that companion cannot move, and
    /// the party can leave for nowhere). The player clicks that companion's portrait: so does the bot, and answers.
    /// The step, or None when no other party member is in a conversation.
    pub(super) fn shown_elsewhere(&mut self) -> Result<Option<Step>, BridgeError> {
        let unshown = self.dialog_unshown.get_or_insert_with(Instant::now).elapsed();
        if unshown < super::DIALOG_ELSEWHERE || self.dialog_sought.is_some_and(|t| t.elapsed() < super::DIALOG_SEEK_EVERY) {
            return Ok(None);
        }
        self.dialog_sought = Some(Instant::now());
        let selected = self.bridge.host_character()?.unwrap_or_default();
        // (Not away from one who speaks, its lines hidden by a scene: Wyll's talk of Karlach lost the lead to Shadowheart, who was in none of it, and stood empty for
        // a minute: "now game is stuck fix it", the user, 2026-12-23.)
        if self.bridge.speaks_in(&selected)?.is_some_and(|instance| self.state.dialogs.contains_key(&instance)) {
            return Ok(None);
        }
        for member in party(self)? {
            if same(&member, &selected) {
                continue;
            }
            let Some(instance) = self.bridge.speaks_in(&member)? else { continue };
            if !self.state.dialogs.contains_key(&instance) {
                continue;
            }
            log_info!(LOG, "{member} is in a conversation the screen does not show: selecting it to answer");
            self.bridge.control(&member)?;
            self.dialog_unshown = None;
            return Ok(Some(Step::Acted("selected the party member somebody speaks to".into())));
        }
        Ok(None)
    }

    /// The party's company never fights itself: when the game has turned one of it against the others (a quarrel a
    /// failed roll brought to blows), nothing of that is fought out; the last save is loaded, and an older one when
    /// the same thing comes of the newest again, as a player takes back what must not stand.
    pub(super) fn never_among_ourselves(&mut self) -> Result<Option<Step>, BridgeError> {
        if self.reload || self.among_ourselves.is_some_and(|t| t.elapsed() < super::AMONG_OURSELVES_EVERY) {
            return Ok(None);
        }
        self.among_ourselves = Some(Instant::now());
        let Some(host) = self.story.host().map(str::to_string) else { return Ok(None) };
        let turned = match turned(self, &host) {
            Ok(turned) => turned,
            Err(e) if e.busy() || matches!(e, BridgeError::Unavailable(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        let Some(mate) = turned else {
            self.turned_since = None;
            return Ok(None);
        };
        // (An enemy's mastery over one of the company is no quarrel: a duergar Mind Master's `Target_MindMastery_Duergar` (a spell of concentration, a Wisdom save against it)
        // puts `MIND_MASTERY` on the victim for two turns, whose `FactionOverride(Source)` has the game call the victim the caster's, an enemy of the host, until it makes
        // its one attack, is struck, or the master's concentration breaks. The save before the fight was loaded for it three times running, the same fight over each time,
        // 2026-12-20: "game got loaded to previous save check the root cause". It is waited out, while the fight goes on and nobody of the company is struck back
        // ([`crate::play::combat`] never has the company for a foe); only one that lasts is a quarrel.)
        let since = match self.turned_since {
            Some((who, at)) if who == mate => at,
            _ => {
                let now = Instant::now();
                self.turned_since = Some((mate, now));
                now
            }
        };
        // (The host itself held by one, all of the company are enemies to it: Lae'zel, charmed by Haarlep, had Shadowheart called turned for thirty seconds, and the save was loaded in the first
        // round, 2026-12-28.)
        let controlled = match controlling_status(self, mate).and_then(|status| if status.is_some() { Ok(status) } else { controlling_status(self, &host) }) {
            Ok(status) => status,
            Err(e) if e.busy() || matches!(e, BridgeError::Unavailable(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        let in_a_fight = self.state.in_combat();
        let wait = match (controlled, in_a_fight) {
            (Some(_), _) => Some(CONTROL_HOLDS),
            (None, true) => Some(FIGHT_FLICKER),
            (None, false) => None,
        };
        if let Some(wait) = wait.filter(|wait| since.elapsed() < *wait) {
            if since.elapsed() < AMONG_OURSELVES_EVERY_TELL {
                log_info!(LOG, "{mate} is called an enemy for a moment ({}): waited out, for {} s at the most", controlled.unwrap_or("in the fight"), wait.as_secs());
            }
            return Ok(None);
        }
        self.turned_since = None;
        self.falls += 1;
        if self.falls > super::SAME_SAVE_FALLS {
            self.bad_saves = (self.falls - super::SAME_SAVE_FALLS).min(super::MAX_FALLS);
        }
        log_warning!(
            LOG,
            "{mate} has been turned against the party{}: none of its own is fought: loading a save ({} skipped)",
            controlled.map_or(String::new(), |s| format!(" ({s} for over {} s)", CONTROL_HOLDS.as_secs())),
            self.bad_saves
        );
        self.reload = true;
        Ok(Some(Step::Acted("a quarrel among the party is taken back".into())))
    }

    /// No character is ever left with a debuff that lasts for good ([`LASTING`]): the moment one is on somebody, the
    /// last save (made before it: none is made while one is on anybody) is loaded, and an older one if it comes again.
    pub(super) fn never_a_lasting_debuff(&mut self) -> Result<Option<Step>, BridgeError> {
        if self.reload || self.lasting_checked.is_some_and(|t| t.elapsed() < super::LASTING_EVERY) {
            return Ok(None);
        }
        self.lasting_checked = Some(Instant::now());
        let Some(host) = self.story.host().map(str::to_string) else { return Ok(None) };
        let found = match lasting_debuff(self, &host) {
            Ok(found) => found,
            Err(e) if e.busy() || matches!(e, BridgeError::Unavailable(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        let Some((who, status)) = found else { return Ok(None) };
        self.lasting_loads += 1;
        self.bad_saves = (self.lasting_loads - 1).min(super::MAX_FALLS);
        log_warning!(LOG, "{who} has {status}, a debuff that lasts for good: loading a save ({} skipped)", self.bad_saves);
        // (What brought it on is not done again: the roll lost stands. Lae'zel read the tome of Thay a second time, lost the saves again, and a third save, older still, was loaded, 2026-12-27.)
        if let Some(o) = self.story.current().filter(|o| o.optional) {
            log_info!(LOG, "{}: it cost {who} that: left for good", o.name);
            self.story.give_up(o.name);
        }
        self.reload = true;
        Ok(Some(Step::Acted("a debuff that lasts for good is taken back".into())))
    }

    /// What has gone wrong that keeps a save from being made (it is to be taken back, not kept), if anything: what the objective
    /// was after, one who may join the camp just dead or out of the company, or one of the party's own turned against it.
    pub(super) fn gone_wrong(&self, host: &str) -> Result<Option<String>, BridgeError> {
        let own = self.story.current().filter(|o| !story::walkthrough::fought_out(self, o)).map_or(&[][..], |o| o.undo);
        for flag in own.iter().chain(self.story.current().map_or(&[][..], |o| self.story.lead.lost_by(o))) {
            if self.state.flags.contains(*flag) || self.bridge.flag(flag, story::NULL_GUID)? {
                return Ok(Some(format!("the flag {flag} of the objective is set")));
            }
        }
        if self.grounded() {
            return Ok(Some("Ansur fell on the ground, and is to fall out of the air".into()));
        }
        // (Who has left is told only in the land they were last looked at in: see `Kept::land`.)
        let lost = company::look(self, host)?.and_then(|look| company::lost(&self.kept, &look, self.parting()));
        if let Some((name, how)) = lost.filter(|(_, how)| *how != company::Loss::Left || self.kept.land == self.state.level) {
            return Ok(Some(format!("{name} of the company is lost ({how:?})")));
        }
        if let Some(mate) = turned(self, host)? {
            return Ok(Some(format!("{mate} is turned against the party")));
        }
        // (A party scattered (the pool took three of the four, the fourth stayed at the shaft's foot, the others in camp) is no place to
        // come back to: the save made then was the one loaded into again and again, the host alone and the rest elsewhere.)
        for member in self.story.companions() {
            if !crate::bridge::osi::same(&member, host)
                && self.bridge.in_party(&member)?
                && (self.bridge.distance(&member, host)?.is_some_and(|d| d > SPLIT_FAR) || self.state.in_camp(&member) != self.state.in_camp(host))
            {
                return Ok(Some(format!("{member} is far from the host: the party is split")));
            }
        }
        Ok((self.state.hurts() > 0).then(|| format!("the party is hurt by its own ({})", self.state.hurts())))
    }

    /// Whether a living party member is down (no hit points, not dead).
    pub(super) fn downed(&self) -> Result<bool, BridgeError> {
        let mut members: Vec<String> = self.story.host().map(str::to_string).into_iter().collect();
        members.extend(self.story.companions());
        for m in members {
            if self.bridge.in_party(&m)? && self.bridge.hitpoints(&m)? == Some(0) && !self.bridge.is("IsDead", &m)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Who the objective under way asks to journey on without the party, if it asks anyone.
    pub(super) fn parting(&self) -> Option<&'static str> {
        match self.story.current().map(|o| o.done) {
            Some(walkthrough::Done::Apart(who)) => Some(who),
            _ => None,
        }
    }

    /// Loads the save `back` before the newest, as asked from the command line.
    pub(crate) fn load_back(&mut self, back: i64) {
        log_info!(LOG, "asked to load a save ({back} before the newest)");
        self.bad_saves = back;
        self.reload = true;
    }

    /// Loads the save of this number (a quicksave's when `quick`, else an autosave's), wherever it stands in the list: the way
    /// back to before a land closed behind the party (the first act's, as the Shadowfell is entered) is one save, a
    /// hundred down the list.
    pub(crate) fn load_numbered(&mut self, quick: bool, number: u64) {
        log_info!(LOG, "asked to load {} {number}", if quick { "quicksave" } else { "autosave" });
        // (A save the game has rotated out and no copy was kept of is not looked for in the load menu: the list never shows it,
        // and the menu was stood in for it until somebody asked for another, 2026-12-18.)
        if !super::chores::put_back(&self.chores, quick, number) {
            log_warning!(LOG, "{} {number} is neither in the game's folder nor among the copies kept: nothing is loaded", if quick { "quicksave" } else { "autosave" });
            return;
        }
        walkthrough::progress::rewind_to(self, super::story::explore::areas::gate::made(quick, number));
        self.exact_save = Some((quick, number));
        // (It may be another campaign's, whose saves the list keeps closed.)
        if self.campaign.pick.as_ref().and_then(Pick::save) != self.exact_save {
            self.campaign.pick = Some(Pick::to((quick, number)));
        }
        self.reload = true;
    }

    /// The party is never left in a prison, in any act: the moment one of it is put into a cell the save from before is loaded, one
    /// further back each time that one held the cell too (on 2026-12-15 it consented to an arrest at the South Span checkpoint, and
    /// looked for a way back to the guard from its cell under Wyrm's Rock for a quarter of an hour). Nor in the prison pocket of
    /// Moonrise Towers before the assault (a scene of the towers' guards sets it down there, its belongings taken, and the only way
    /// out is a portal that kills), wherever it came in by.
    pub(super) fn never_jailed(&mut self) -> Result<Option<Step>, BridgeError> {
        if self.reload || self.jail.0.is_some_and(|t| t.elapsed() < JAIL_EVERY) {
            return Ok(None);
        }
        self.jail.0 = Some(Instant::now());
        let (Some(host), Some(level)) = (self.story.host().map(str::to_string), self.state.level.clone()) else { return Ok(None) };
        let members = super::story::party(self)?;
        let asks: Vec<Value> = members.iter().map(|m| json!({ "query": "GetFlag", "args": [IMPRISONED, m, null] })).collect();
        let answers = self.bridge.batch(&asks)?;
        if let Some(who) = members.iter().zip(&answers).find(|(_, a)| a.pointer("/args/2").and_then(Value::as_i64) == Some(1)).map(|(m, _)| m) {
            self.jail.1 += 1;
            self.bad_saves = (self.jail.1 - 1).min(super::MAX_FALLS);
            log_warning!(LOG, "{who} is in a prison, where the party is never to be: loading the save from before ({} skipped)", self.bad_saves);
            self.reload = true;
            return Ok(Some(Step::Acted("an imprisonment is taken back".into())));
        }
        // (The visit for Minthara goes into the prison on purpose: no trap while one of its steps is under way, nor while one of the jailbreak's is: the party was taken
        // back by a save five times as it came down to the cells for the captives, and taken back again each time, 2026-12-20: "game should not been reverting saves
        // over and over again".)
        let mut visiting = self.story.current().is_some_and(|o| walkthrough::MOONRISE_VISIT.contains(&o.name) || walkthrough::is_of_the_jailbreak(o.name));
        // (Nor while the captives are owed and the party is of the prison's level: the stairs were taken for them, and the objective in hand for the
        // moment after the level loaded was another's, "ring the pixie's bell", so the party was taken back by a save five times in a row, 2026-12-20.)
        if !visiting && walkthrough::captives_owed(self)? {
            visiting = super::story::explore::areas::gate::grown_for_the_pool(self)?;
        }
        visiting = visiting || walkthrough::hall_taken(self)?;
        if visiting || level != JAIL.0 || !super::story::explore::not_yet(self, &level, JAIL.2) {
            return Ok(None);
        }
        let Some(at) = self.bridge.position(&host).ok().flatten() else { return Ok(None) };
        if at[0] < JAIL.1[0] || at[0] > JAIL.1[1] || at[2] < JAIL.1[2] || at[2] > JAIL.1[3] {
            return Ok(None);
        }
        Ok(Some(self.take_back_a_trap("the prison pocket of Moonrise Towers")))
    }

    /// The party is trapped (cut off from its target by ground nothing leads out of, no waypoint to go by, the ways tried
    /// forgotten again and again): an older save is loaded, two further back each time it comes again.
    pub(crate) fn take_back_a_trap(&mut self, name: &'static str) -> Step {
        // (The same objective trapping the party again and again is no use to go on with: it is given up after the third time,
        // and the save loaded gets the party out of it for good.)
        self.story.out_of_the_trap(TRAP_SEEN);
        let times = self.trap_counts.entry(name).or_default();
        *times += 1;
        if *times >= TRAPS_MOST {
            log_warning!(LOG, "{name}: trapped {times} times: given up");
            self.story.give_up(name);
        }
        self.trapped_loads += 1;
        // (A save older than it takes to see that no way leads on was made before the party walked in: that one first. Two were skipped for a ledge of Moonrise's hall, and the hall's thirteen
        // and the prison's sixteen were to be fought again, 2026-12-25.)
        let before = self.trapped_loads == 1 && self.saved_at.is_some_and(|t| t.elapsed() >= TRAP_SEEN);
        self.bad_saves = if before { 0 } else { (2 * self.trapped_loads).min(super::MAX_FALLS) };
        log_warning!(LOG, "{name}: trapped where no way leads out: loading a save ({} skipped)", self.bad_saves);
        self.reload = true;
        Step::Acted("a trap is taken back".into())
    }
}

/// How long after the party walked into a place that nothing leads out of it is held to be trapped, at the most.
const TRAP_SEEN: std::time::Duration = std::time::Duration::from_secs(140);

/// Whether everybody in the party has half their life or more.
pub(crate) fn hale(player: &mut Player) -> Result<bool, BridgeError> {
    fares(player, 0.5)
}

/// Whether everybody of the party has at least the `least` share of their hit points, and one of them at the least.
pub(crate) fn fares(player: &mut Player, least: f64) -> Result<bool, BridgeError> {
    for member in crate::play::story::party(player)? {
        if let (Some(hp), Some(max)) = (player.bridge.hitpoints(&member)?, player.bridge.max_hitpoints(&member)?) {
            if hp < 1 || (hp as f64) < least * max as f64 {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_origin_s_host_is_not_counted_twice_and_another_walks_in_its_place() {
        let any = Lead::default();
        let own = "ad589514-3a4f-52c5-5d6f-a2f002b6a086";
        assert_eq!(walking_with(own, any), COMPANIONS.to_vec(), "a character of the player's own");
        assert_eq!(walking_with(own, Lead { urge: true, ..any }), vec![walkthrough::SHADOWHEART, walkthrough::LAEZEL, walkthrough::KARLACH], "the Dark Urge courts her");
        assert_eq!(walking_with(walkthrough::GALE, any), vec![walkthrough::SHADOWHEART, walkthrough::LAEZEL, walkthrough::KARLACH]);
        assert_eq!(walking_with(walkthrough::KARLACH, any), COMPANIONS.to_vec(), "a stand-in as host takes nobody's place");
    }
}
