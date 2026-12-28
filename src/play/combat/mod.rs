//! Combat: on each party member's turn, what a player's turn holds and no more: one action, one bonus action, the
//! metres the game allows; then the turn is ended.
//!
//! The engine runs the fight turn by turn and says whose turn starts and ends (`TurnStarted`, `TurnEnded`); party
//! members next to each other in the initiative share a turn, and the game waits for every one of them. For each
//! party member whose turn runs the bot decides, one order at a time, waiting for each to land:
//!
//! - a fighter's action surge, when an enemy is within its reach (a second action this turn);
//! - a bonus action that prepares the turn or cannot wait (a healing word, a potion, a rage, a spiritual weapon);
//! - the action: what the story needs under fire (an objective pursued in combat comes before any fight), a downed
//!   ally helped up, a spell that takes enemies out of the fight, else a strike at an enemy ([`tactics`] chooses
//!   whom): from afar by those who fight so, else with the weapon, walking up first as far as the turn's movement
//!   goes (and dashing when that is not far enough); who has the extra attack strikes twice;
//! - a bonus action left over (a berserker's frenzied strike).
//!
//! The turns are ended as a player ends them: once every party member who shares them has nothing more to do, each is
//! ended in turn (the one the game has selected first): the member selected, and once the game has it selected (a
//! moment later: a key pressed at once would end, or take back the end of, the turn of whoever was selected before)
//! the HUD's End Turn pressed (see `ending`).
//!
//! The story's calls the bot acts through cost a character nothing in the engine's books, so the bot keeps a
//! player's books itself ([`budget`]): the turn's action and bonus action here, the spell slots and what else a rest
//! brings back in a ledger. The metres walked the engine does count, and is asked.

pub(crate) mod acting;
mod arts;
pub(crate) mod blasts;
pub mod budget;
mod classes;
mod closing;
pub(crate) mod defeat;
mod ending;
pub(crate) mod kit;
mod mind;
mod moves;
pub(crate) mod odds;
pub(crate) mod plans;
pub mod tactics;

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde_json::json;

use super::story::walkthrough::Objective;
use super::{story, Player, Step};
use crate::bridge::osi::{guid, same};
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::{log_info, log_warning};
use acting::{act, mind_the_blows, to_shoot_at};
use budget::{Cooldown, Cost};
use closing::{first_down, pressed, rescue, spend_scroll, stand_by, story_cast, take_bonus, turn_the_pack, under_fire, under_way, walk_nearer, walking, withdraw, Closing};
use ending::{confirm, end_turns, had_its_turn, selected, stalled, unstall};
pub(crate) use moves::slayer::{shaped, take_off};
pub(crate) use moves::things;
use tactics::{Foe, MELEE_REACH, SPELL_RANGE};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.combat");

/// The longest an order is given to land before the next (it goes on sooner once the game says it is done), in the
/// game's time (see [`paced`]).
const ACTION_TIME: Duration = Duration::from_secs(18);
/// How long after the game says a blow, or anything else, is done its effect is given to land (a bolt in flight, a body falling),
/// in the game's time.
const LANDING: (Duration, Duration) = (Duration::from_millis(200), Duration::from_millis(500));
/// How long a refusal is given to be taken back by the beginning of what was ordered, in the game's time.
const REFUSAL: Duration = Duration::from_millis(600);
/// How long something the game tells nothing of is given (a potion drunk, a device used), in the game's time.
const QUIET_TIME: Duration = Duration::from_millis(2500);
/// The least a wait measured in the game's time lasts for the bot (the HUD and the events take a moment to follow).
const LEAST_WAIT: Duration = Duration::from_millis(60);

/// A span of the game's time as the bot waits it out: the faster the game runs, the shorter.
fn paced(player: &Player, game_time: Duration) -> Duration {
    game_time.div_f64(player.speed.max(1.0)).max(LEAST_WAIT)
}
/// How long a walker nearer an enemy stands still before its walk is over, in the game's time.
const STOOD: Duration = Duration::from_millis(600);
/// The longest a walk nearer an enemy takes, in the game's time.
const WALK_TIME: Duration = Duration::from_secs(12);
/// How near a downed ally the helper stands to help (a touch).
const HELP_REACH: f64 = 2.0;
/// How near an enemy a striker walks to strike with a weapon (blows from 1.9 m were refused).
const BESIDE: f64 = 1.2;
/// How far out of a spell's range an enemy is left to the engine's own walk up to it.
const JUST_OUT: f64 = 2.0;
/// How far short of a spell's range a caster walks to cast it.
const WELL_WITHIN: f64 = 2.0;
/// How near an enemy in range but out of sight a caster walks at most, looking for a line of sight.
const OUT_OF_SIGHT_NEAR: f64 = 4.0;
/// The least a walk nearer is worth ordering, in metres.
const LEAST_WALK: f64 = 0.4;
/// From how far a blow refused counts as one from too far (the game also refuses blows from right beside an enemy,
/// for reasons of its own: those are simply struck again).
const TOO_FAR: f64 = 1.6;
/// How much nearer than where a blow was refused the striker stands at least to strike again.
const NEARER: f64 = 0.3;
/// The nearest an enemy a striker walks (two do not stand in one spot).
const CLOSEST: f64 = 0.9;
/// How many walks nearer a member orders in one turn at most.
const MAX_WALKS: u32 = 4;
/// How far a member must have got for its walk to count as one (less: nothing leads nearer).
const WALKED: f64 = 0.3;
/// How often party members out of the fight are looked for (and brought to it, a hop at a time), in the game's time.
const GATHER_EVERY: Duration = Duration::from_secs(3);
/// How long one told to strike its way into the fight is given before it is told again.
const STRIKE_IN: Duration = Duration::from_secs(10);
/// How many orders the game may refuse a member in one turn before the turn is ended (it is not its turn, or
/// nothing it tries can be done).
const MAX_REFUSED: u32 = 5;
/// A fighter's action surge.
const SURGE: &str = "Shout_ActionSurge";
/// The haste of the longbow Gontr Mael, once a long rest, and its status: five turns of a second action each, the action it takes given
/// back at once (its blessing hung on Tav's back unused through two lost tries of the last battle, 2026-12-22).
const BOWS_HASTE: (&str, &str) = ("Shout_MAG_Victory_Longbow_Haste", "MAG_CELESTIAL_HASTE");
/// The blow with the weapon in hand.
const SWING: &str = "Target_MainHandAttack";
/// How many ways the bot knows to order a blow (tried one after another as the game refuses them).
const WAYS: u32 = 3;
/// How much higher or lower than the striker an enemy in reach is when it hovers (no path leads to its feet).
const HOVERS: f64 = 1.0;
/// The groups of statuses under which a character cannot act (asked about when the game refuses an order).
const INCAPACITATED: [&str; 4] = ["SG_Incapacitated", "SG_Paralyzed", "SG_Stunned", "SG_Prone"];
/// Why the turn of one held helpless is ended (freed by another who shares it, it plays it all the same).
const HELPLESS: &str = " (held helpless)";
/// How long the HUD must show a member's turn that the events did not tell of before the bot plays it.
const HUD_STEADY: Duration = Duration::from_millis(1500);

/// Something ordered and not known to be done yet.
#[derive(Debug, Clone, PartialEq)]
struct Doing {
    /// when it was ordered
    since: Instant,
    /// the newest event then
    seq: i64,
    /// since when the game says it is done
    done: Option<Instant>,
    /// the longest it is given
    wait: Duration,
    /// the spell ordered and what was written down for it (taken back when the game refuses it)
    charged: Option<(String, Cost)>,
    /// what was ordered, as the game's events will name it
    deed: Deed,
    /// whether the turn's action was spent on it (given back when the game refuses it: it did not happen)
    action: bool,
    /// whom it was aimed at
    at: Option<String>,
}

/// What a party member was ordered, as the game's events name it when it is cast or refused.
#[derive(Debug, Clone, PartialEq)]
enum Deed {
    /// a spell, by its name
    Spell(String),
    /// a blow with whatever is in hand (the game names the attack by the weapon's kind)
    Blow,
    /// something the events tell nothing of (a potion drunk, a device used)
    Quiet,
}

impl Deed {
    /// Whether a spell the events name is the one ordered.
    fn is(&self, spell: &str) -> bool {
        match self {
            Deed::Spell(ordered) => ordered == spell,
            Deed::Blow => spell.contains("Attack"),
            Deed::Quiet => false,
        }
    }
}

/// A party member's running turn: what it may still do in it.
#[derive(Debug, Clone, Default)]
pub struct Turn {
    /// actions left (one; a fighter's surge adds one)
    actions: u32,
    /// bonus actions left
    bonus: u32,
    /// blows the attack under way still gives (the extra attack's second)
    blows: u32,
    /// whether the fighter's surge was thought about
    surge_seen: bool,
    /// whether the member dashed
    dashed: bool,
    /// how many blows were refused this turn: each is ordered another way than the one before (see [`WAYS`])
    refused_blows: u32,
    /// whether a spell was refused from where the member stands: the next is cast with the engine's own walk up
    walk_up: bool,
    /// whether the member walked on with the dash's metres
    ran_on: bool,
    /// what is under way
    doing: Option<Doing>,
    /// the walk nearer an enemy under way
    closing: Option<Closing>,
    /// how many walks nearer were ordered
    walks: u32,
    /// enemies no walk leads nearer to this turn
    out_of_reach: Vec<String>,
    /// whether a way over a gap was looked for this turn and none found
    no_leap: bool,
    /// where the member stood when it was last sent back to the party this turn
    sent_from: Option<crate::bridge::osi::Pos>,
    /// how many times the member went over to an enemy by a flight or a step through the mists this turn (see [`arts`])
    flights: u32,
    /// the flight under way: from where, the metres the turn had left, and how many of them it takes
    flight: Option<(crate::bridge::osi::Pos, f64, f64)>,
    /// how many of the turn's metres its flights took that the game did not count
    flown: f64,
    /// enemies within the weapon's reach that the member stepped right up to this turn, or tried to (struck from
    /// where it stands when the step led no nearer: they are in reach all the same)
    stepped: Vec<String>,
    /// whether the member walks up however far, there being nobody it may strike from afar
    closing_in: bool,
    /// whether the turn, about to be passed with its action unspent, is gone through once more, as in a fight that stands still
    again: bool,
    /// whether the walk ordered now is to free a captive (see `acting::free`): an enemy's free blow does not stop it
    freeing: bool,
    /// spells used this turn that may be used once a turn
    used: Vec<String>,
    /// whether the member is silenced now (it casts nothing that takes words)
    silenced: bool,
    /// whether the way out of that silence was sought in vain, or gone as far as it goes, this turn
    mute: bool,
    /// how many orders the game refused
    refused: u32,
    /// since when an enemy plays the turn (see [`acting::another_s`])
    held: Option<Instant>,
    /// since when a spell is held back for the others' walks (see `acting`)
    waits: Option<Instant>,
    /// whether a spot with an enemy in sight, and one out of their sight, was looked for this turn (see `closing::sight`)
    sought: bool,
    /// where the enemies stood that were to be seen from there, till that is looked at
    hoped: Vec<crate::bridge::osi::Pos>,
    /// the same of cover
    covered: bool,
    /// since when the game is heard to refuse what is under way (believed a moment later: see `settled`)
    refusal: Option<Instant>,
    /// which of the spells the choices may make the member knows, once asked
    knows: Option<Vec<&'static str>>,
    /// the walkthrough's objective, once asked (None: not asked yet)
    objective: Option<Option<&'static Objective>>,
    /// how many blows the member's extra attack adds to an attack, once asked
    extra: Option<u32>,
    /// nothing more to be done in this turn, and why (for the log): it is ended with the others' who share it
    ready: Option<&'static str>,
    /// since when the turn's end is under way
    ending: Option<Instant>,
    /// when the member was last asked to be selected
    asked: Option<Instant>,
    /// since when the game has the member selected
    selected: Option<Instant>,
    /// when End Turn was last pressed
    pressed: Option<Instant>,
    /// the summon's turn is ended by the story's call already, while the party's members still act (see [`ending`])
    called: Option<Instant>,
    /// whether the story's call to end it was not heard: it is ended on the HUD, and called off no more
    unheard: bool,
    /// how many actions and bonus actions the game's HUD shows of the turn (see [`budget`])
    shown: Option<(u32, u32)>,
}

impl Turn {
    /// A turn just started: one action, one bonus action.
    fn fresh() -> Turn {
        Turn { actions: 1, bonus: 1, ..Turn::default() }
    }
}

/// How many rounds without a strike of the party make a fight a stalemate.
const STALEMATE: i64 = 3;

/// What the bot knows of the fights.
#[derive(Debug, Clone, Default)]
pub struct Combat {
    /// the party members' running turns
    turn: BTreeMap<String, Turn>,
    /// the rescue in the Iron Throne
    rescue: arts::Rescue,
    /// the lit switches of the Foundry
    fuses: arts::Fuses,
    /// turns the bot ended (so that one is not ended twice while the engine catches up)
    pub ended: BTreeMap<String, Instant>,
    /// how many turns had started in all when the bot ended each member's turn (until another starts, the member
    /// has had its turn: the HUD's word is not taken for a new one)
    ended_at: BTreeMap<String, i64>,
    /// when a turn was last ended (until the engine's word of the shared turn's end is looked for)
    last_end: Option<Instant>,
    /// whether the fight waits on the others' turns (none of the party walks: the game may run at full speed)
    pub(crate) enemies_move: bool,
    /// party members told to strike their way into the fight from afar, and when
    called_in: BTreeMap<String, Instant>,
    /// party members sent to join the fight, and when
    pub joining: BTreeMap<String, Instant>,
    /// where each member sent to join the fight stood when last sent
    joined_from: BTreeMap<String, [f64; 3]>,
    /// members who heed no walk to the fight (a guest the story leads itself), left be till it ends
    heedless: BTreeSet<String>,
    /// the count of fight events last seen, and since when it has not changed
    quiet: Option<(i64, Instant)>,
    /// how often the quiet fight was looked into since a turn last started or ended
    looks: u32,
    /// party members who cast hold person in this fight (by GUID)
    pub held: BTreeSet<String>,
    /// party members who turned the undead in this fight (by GUID: once a fight, the undead that resist it go on
    /// resisting)
    pub turned: BTreeSet<String>,
    /// party members who summoned their spiritual weapon in this fight (by GUID)
    pub summoned: BTreeSet<String>,
    /// the enemies struck at in this fight (if the party falls, they are too strong for it)
    pub foes: BTreeSet<String>,
    /// the round of the fight in which the party last struck at an enemy (see [`Combat::stalemate`])
    struck: i64,
    /// the ground each of the party gets to in a turn or two, by who it is (see `closing::party`)
    grounds: BTreeMap<String, closing::Ground>,
    /// those of the party who found no way back to it, and in which round last: the others go to them
    parted: BTreeMap<String, i64>,
    /// who was found around the fight, when, and around where (looked for afresh after a moment: each look costs the game's story
    /// a pass or two, and every member's every decision asks)
    around: Option<(Instant, crate::bridge::osi::Pos, Vec<String>)>,
    /// downed party members someone went to help up, and when (by GUID: one helper is enough)
    helped: BTreeMap<String, Instant>,
    /// what was used in this fight that may be used once a fight (who, by GUID, and the spell; for a wizard's sleep,
    /// who it was cast at)
    used: BTreeSet<(String, String)>,
    /// whom (or what) the walkthrough wants kept alive in this fight, as the last turn found it: no blast falls on them,
    /// and nobody walks off far from them
    guarded: Vec<&'static str>,
    /// where those enemies stand who are to be knocked out, not killed: no blast is thrown where it would catch one
    spared: Vec<crate::bridge::osi::Pos>,
    /// the round of this fight in which each member (by GUID) last took a ladder, up or down (see `closing`: a member keeps to its floor a few rounds after)
    climbed: BTreeMap<String, i64>,
    /// how this fight went so far (see `odds::tale`)
    pub(crate) tale: Option<odds::tale::Tale>,
    /// the enemy struck at last in this fight
    last_target: Option<String>,
    /// the marks and inspirations laid in this fight
    laid: classes::Laid,
    /// who (by GUID) has cast in this fight what it keeps its mind on
    concentrating: BTreeSet<String>,
    /// whether each character met in this fight is the party's to play, and when that was asked
    ours: BTreeMap<String, (bool, Instant)>,
    /// when the party members out of the fight were last looked for
    gathered: Option<Instant>,
    /// what each spell costs, from the game's data
    pub costs: budget::Costs,
    /// what the party spent since its rests
    pub ledger: budget::Ledger,
    /// the rests seen (short, long) when the ledger was last brought up to date (None: not looked at yet)
    rests: Option<(i64, i64)>,
    /// how many of the party made whole at once were seen, likewise (see [`budget`])
    whole: Option<usize>,
    /// the member whose turn is being ended now (one at a time: each end needs the member selected for a moment)
    ending: Option<String>,
    /// whether the long rest under way is a partial one (the camp's supplies fell short)
    pub partial_rest: bool,
    /// the member the HUD shows a turn for that the events did not tell of, and since when
    hud_turn: Option<(String, Instant)>,
    /// the enemies seen to raise the fallen in this fight
    raisers: BTreeSet<String>,
    /// the enemies of this fight asked about, and whether each may call others into it (see `odds::callers`)
    callers: BTreeMap<String, bool>,
    /// what the sums of this fight are made with
    sums: odds::sums::Sums,
    /// what stands between the party and its enemies in this fight (see `closing::sight`)
    walls: closing::Walls,
    /// the enemies seen to take one of the party out of this fight (paralysed, held, put to sleep), first seen first
    disablers: Vec<String>,
    /// from how far a member's blow at an enemy was refused in this fight (member and enemy, by name): it strikes
    /// from nearer the next time
    too_far: BTreeMap<(String, String), f64>,
    /// when the party's non-lethal blows were last toggled
    pub blows_toggled: Option<Instant>,
    /// whether the party's blows are to spare now (somebody is to be knocked out), as last looked
    pub sparing: bool,
    /// when the party was last looked at for guardians still about it with no fight on
    pub(super) called_off: Option<Instant>,
    /// those yet to draw their melee weapons in a fight someone is to be knocked out of, and how many steps the first
    /// has taken at it
    to_draw: Option<(Vec<String>, u32)>,
}

impl Combat {
    /// Whether a member's turn is being ended (selected, then its End Turn pressed).
    pub(crate) fn ending_turn(&self) -> bool {
        self.ending.is_some()
    }

    /// Whether a party member walks nearer an enemy now (the others stand: a spell or a blow moves nobody, and the
    /// game may run at full speed for it).
    pub fn walking(&self) -> bool {
        self.turn.values().any(|t| t.closing.is_some())
    }

    /// A fight is over: what counts once a fight starts afresh.
    pub fn fight_over(&mut self) {
        self.struck = 0;
        self.turn.clear();
        self.ending = None;
        self.summoned.clear();
        self.guarded.clear();
        self.grounds.clear();
        self.parted.clear();
        self.held.clear();
        self.turned.clear();
        self.used.clear();
        self.laid.forget();
        self.last_target = None;
        self.climbed.clear();
        self.concentrating.clear();
        self.ended_at.clear();
        self.last_end = None;
        self.ours.clear();
        self.too_far.clear();
        self.around = None;
        self.raisers.clear();
        self.callers.clear();
        self.sums = odds::sums::Sums::default();
        self.walls = closing::Walls::default();
        self.disablers.clear();
        self.joined_from.clear();
        self.heedless.clear();
        self.gathered = None;
        self.to_draw = None;
        self.sparing = false;
        self.helped.clear();
        self.fuses = arts::Fuses::default();
    }

    /// Whether the party has struck at nobody for [`STALEMATE`] rounds running, at `round`: enemies it cannot get to
    /// as it stands (up on rocks, out of sight). Whoever strikes with a weapon then makes for them however long the way,
    /// turn after turn, rather than pass its turns while they shoot down the casters: one such fight ran to its
    /// eighteenth round, the party reviving one another under four goblins with a handful of hit points.
    pub(crate) fn stalemate(&self, round: i64) -> bool {
        round >= self.struck + STALEMATE
    }

    /// The round in which somebody of the party last struck at an enemy (0: none yet).
    pub(crate) fn last_struck(&self) -> i64 {
        self.struck
    }

    /// Notes that the party strikes at an enemy in `round`.
    pub(crate) fn strikes(&mut self, round: i64) {
        self.struck = round;
    }

    /// Brings the ledger up to date with the rests the events told of (`short` and `long` count them since the story
    /// was loaded: a count that fell is a new story's, and no rest; the counts first seen are those of rests taken
    /// before the bot looked, and no rest either).
    pub fn rested(&mut self, short: i64, long: i64) {
        if let Some((seen_short, seen_long)) = self.rests {
            if long > seen_long {
                log_info!(LOG, "the party rested{}: what it spent is back", if self.partial_rest { " in part" } else { "" });
                self.ledger.long_rest(self.partial_rest);
                self.partial_rest = false;
            } else if short > seen_short {
                log_info!(LOG, "the party took a short rest: what that brings back is back");
                self.ledger.short_rest();
            }
        }
        self.rests = Some((short, long));
    }
}

/// Whether `who` may cast `spell` now, and what it pays: it knows the spell, the turn has the action or bonus action
/// it takes, it was not used already where it may be used once, and what a rest brings back is left to pay for it
/// (`keep` slots of its level held back; a higher slot when its own are gone).
fn can_cast(player: &Player, who: &str, t: &Turn, spell: &'static str, keep: f64) -> Result<Option<Cost>, BridgeError> {
    if !t.knows.as_ref().is_some_and(|k| k.contains(&spell)) {
        return Ok(None);
    }
    let cost = player.combat.costs.of(spell);
    // (No words in a sphere of silence: the game refuses the spell, and the turn was spent on orders it did not take.)
    if t.silenced && cost.verbal {
        return Ok(None);
    }
    let turn_has = (!cost.action || t.actions > 0) && (!cost.bonus || t.bonus > 0);
    let used = match cost.cooldown {
        Cooldown::Turn => t.used.iter().any(|u| u == spell),
        Cooldown::Combat => player.combat.used.contains(&(guid(who).to_string(), spell.to_string())),
        _ => false,
    };
    // (One thing at a time is kept in mind: a second ends the first, a hold cast over the party's blessing among them.
    // A mark moved on from the fallen is the same one.)
    let second = cost.concentration && !spell.contains("Reapply") && player.combat.concentrating.contains(guid(who));
    if !turn_has || used || second || moves::given_up(player, who, spell) {
        return Ok(None);
    }
    Ok(budget::payable(player, who, spell, &cost, keep)?.filter(|paid| tactics::worth(spell, paid.slot)))
}

/// Orders `who` to cast `spell` on `target`, and writes down what it costs: the turn's action or bonus action, what
/// a rest brings back.
fn cast(player: &mut Player, who: &str, t: &mut Turn, spell: &str, cost: &Cost, target: &str) -> Result<(), BridgeError> {
    let paid = book(player, who, t, spell, cost)?;
    // (A spell with a choice in it, or cast from a higher slot, goes by another name: the game's events name it so too.)
    let order = player.combat.costs.ordered(spell, cost.slot);
    if spell == tactics::BLESS && !same(story::walkthrough::LAEZEL, who) && !same(story::walkthrough::LAEZEL, target) && player.bridge.in_party(story::walkthrough::LAEZEL)? {
        // (A bless takes more than one: the party's fighter with whoever it was meant for.)
        player.bridge.call("UseSpell", &[json!(who), json!(order), json!(target), json!(story::walkthrough::LAEZEL), json!(0)])?;
    } else if t.walk_up {
        player.bridge.use_spell(who, &order, target)?;
    } else {
        // (From where the caster stands: the bot has walked it into range and sight itself.)
        player.bridge.use_spell_here(who, &order, target)?;
    }
    t.doing = Some(Doing {
        since: Instant::now(),
        seq: player.state.cursor,
        done: None,
        wait: ACTION_TIME,
        charged: Some((spell.to_string(), paid)),
        deed: Deed::Spell(order),
        action: cost.action,
        at: Some(target.to_string()),
    });
    Ok(())
}

/// Writes down what `spell`, ordered of `who` at `cost`, takes of its turn and of what its rests gave it: what was paid (what it is given back if the game refuses it).
fn book(player: &mut Player, who: &str, t: &mut Turn, spell: &str, cost: &Cost) -> Result<Cost, BridgeError> {
    if cost.action {
        t.actions = t.actions.saturating_sub(1);
    }
    if cost.bonus {
        t.bonus = t.bonus.saturating_sub(1);
    }
    match cost.cooldown {
        Cooldown::Turn => t.used.push(spell.to_string()),
        Cooldown::Combat => {
            player.combat.used.insert((guid(who).to_string(), spell.to_string()));
        }
        _ => {}
    }
    let paid = arts::freed(player, who, cost)?;
    player.combat.ledger.charge(who, &paid, spell);
    if cost.concentration {
        player.combat.concentrating.insert(guid(who).to_string());
    }
    Ok(paid)
}

/// Acts for one party member whose turn runs; the step, or None when this member needs nothing now.
fn act_for(player: &mut Player, who: &str) -> Result<Option<Step>, BridgeError> {
    // (Only while no turn has started since: with the enemies quick about theirs, every member stood a second or three into its next turn.)
    if had_its_turn(player, who) && player.combat.ended.get(who).is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
        return Ok(None);
    }
    let mut t = match player.combat.turn.remove(who) {
        Some(t) => t,
        None => classes::begun(player, who)?,
    };
    let step = play(player, who, &mut t);
    player.combat.turn.insert(who.to_string(), t);
    step
}

/// Whether what `who` was ordered is done with (landed, refused or timed out); a refusal is taken off the books.
fn settled(player: &mut Player, who: &str, t: &mut Turn) -> Result<bool, BridgeError> {
    let Some(doing) = t.doing.as_mut() else { return Ok(true) };
    let outcome = player.state.outcome(who, doing.seq, |spell| doing.deed.is(spell));
    if doing.done.is_none() && (outcome == Some(false) || doing.deed == Deed::Quiet && player.state.use_ended(who, doing.seq)) {
        doing.done = Some(Instant::now());
    }
    let refused = outcome == Some(true);
    // (A refusal is believed a moment after it is heard: where the game only ended a blow it was still aiming, the one
    // ordered begins within that moment, and the refusal is none (see `GameState::outcome`).)
    if refused && t.refusal.get_or_insert_with(Instant::now).elapsed() < paced(player, REFUSAL) {
        return Ok(false);
    }
    t.refusal = None;
    let (landing, patience) = (paced(player, if doing.deed == Deed::Blow { LANDING.0 } else { LANDING.1 }), paced(player, doing.wait));
    let landed = refused || doing.done.is_some_and(|d| d.elapsed() >= landing);
    if !landed && doing.since.elapsed() < patience {
        return Ok(false);
    }
    let Some(doing) = t.doing.take() else { return Ok(true) };
    if !refused {
        spend_scroll(player, who, &doing);
        closing::landed(player, who, &doing)?;
    }
    if refused {
        // What the game refused did not happen: nothing is spent on it (the turn's action is the turn's again, the
        // slot the caster's), and whoever it was aimed at is left for this turn (out of reach, out of sight, or
        // not to be struck). A member refused over and over cannot act at all (held, asleep): its turn is ended.
        t.refused += 1;
        t.blows = 0;
        closing::given_back(t, &doing);
        let refused_at = doing.at.clone();
        let blow = doing.deed == Deed::Blow || doing.deed == Deed::Spell(tactics::RECKLESS.to_string());
        if let Some(target) = refused_at.as_ref().filter(|_| blow && t.refused_blows + 1 >= WAYS) {
            // A blow refused every way is one from too far: from nearer the next time. (One refused one way and
            // not another was refused for the way, not for the distance.)
            if let Some(d) = player.bridge.distance(who, target).ok().flatten().filter(|d| *d >= TOO_FAR) {
                let known = player.combat.too_far.entry((who.to_string(), target.clone())).or_insert(f64::MAX);
                *known = known.min(d);
            }
        }
        if doing.deed == Deed::Blow && t.refused_blows + 1 < WAYS {
            // (A blow refused: ordered another way next, at the same enemy.)
            t.refused_blows += 1;
        } else if doing.deed == Deed::Spell(tactics::RECKLESS.to_string()) {
            // (A reckless blow refused: the plain one next, at the same enemy.)
        } else if moves::refused(player, who, &doing) {
            // (One of the skills read from the data: the plain ones next, at the same enemy.)
        } else if doing.deed != Deed::Blow && !t.walk_up {
            // (A spell refused from where the caster stands: once more, with the engine's own walk up.)
            t.walk_up = true;
        } else if let Some(target) = doing.at.filter(|target| !same(target, who)) {
            t.walk_up = false;
            t.out_of_reach.push(target);
        }
        match doing.charged {
            Some((spell, cost)) => {
                log_info!(LOG, "the game refused {who}'s {spell}");
                player.combat.ledger.refund(who, &cost, &spell);
                if cost.concentration {
                    player.combat.concentrating.remove(guid(who));
                }
                player.combat.used.remove(&(guid(who).to_string(), spell.clone()));
                if spell == SURGE {
                    t.actions = t.actions.saturating_sub(1);
                }
            }
            None => log_info!(LOG, "the game refused {who}'s attack ({})", acting::why_refused(player, who, refused_at.as_deref())),
        }
    }
    Ok(true)
}

/// Does the next thing in `who`'s turn: the step, or None while something is under way or nothing is left to do
/// (then the turn is [ready](Turn::ready) to be ended with the others').
fn play(player: &mut Player, who: &str, t: &mut Turn) -> Result<Option<Step>, BridgeError> {
    if t.ready == Some(HELPLESS) && !acting::held(player, who)? {
        t.ready = None;
    }
    if t.ready.is_some() || !settled(player, who, t)? || blasts::in_the_air(player, who) {
        return Ok(None);
    }
    if t.refused >= MAX_REFUSED {
        t.ready = Some(" (the game refuses its orders)");
        return Ok(None);
    }
    if walking(player, who, t)? {
        // (The others whose turn runs go on with theirs meanwhile.)
        return Ok(None);
    }
    if player.bridge.hitpoints(who)? == Some(0) || acting::another_s(player, who, t)? {
        // Down: it can do nothing with its turn (until one of the others gets it up), and its turn is ended with
        // theirs, for the game waits for its End Turn like anybody's. (Or an enemy plays it.)
        return Ok(None);
    }
    moves::slayer::learn(player, who, t)?;
    // (Silenced: one steps out of the sphere first, as far as its walk goes; whoever stays fights with what takes no words.)
    t.silenced = player.bridge.silenced(who)?;
    if t.silenced {
        let movement = player.bridge.resource(who, "Movement", 0)?.unwrap_or(0.0);
        if closing::out_of_silence(player, who, t, movement)? {
            return Ok(Some(Step::Acted("stepped out of a silence".into())));
        }
    }
    let foes = tactics::foes(player, who)?;
    let objective = match t.objective {
        Some(o) => o,
        None => {
            story::match_the_fight(player, &named(&foes))?;
            // (The one pursued, while it is not done: finding it out afresh asks about every objective before it, seconds each time.)
            let o = story::fought_for(player)?;
            t.objective = Some(o);
            player.story.fought_for = o.map(|o| o.name);
            o
        }
    };
    let guard: &[&'static str] = objective.map_or(&[], |o| o.guard);
    player.combat.guarded.clear();
    for &kept in guard.iter().filter(|g| **g != story::HOST) {
        // (One of the party fights beside the others and is healed as they are: nobody stays by it for its sake.)
        if !player.bridge.in_party(kept)? {
            player.combat.guarded.push(kept);
        }
    }
    // (A known fight's plan holds whatever brought the fight on.)
    let all = foes.clone();
    let kept = plans::kept_for_the_air(player, &all, t)?;
    let foes = plans::without_bursting(plans::without_ansur(player, plans::without_spared(foes))?, !tactics::caster(who));
    player.combat.spared = acting::spots_of_the_spared(player, objective, &foes)?;
    let foes = arts::one_at_a_time(player, foes.into_iter().filter(|f| !acting::won_over(objective, &f.name)).collect());
    let mut focus = first_down(player, objective, &foes)?;
    // (Against Grym each keeps its post, dry ground in the lava, and works the forge.)
    let posted = plans::hammered(objective, &foes);
    if let Some(step) = if posted && t.blows == 0 { plans::at_the_post(player, who, t, &foes)? } else { None } {
        return Ok(Some(step));
    }
    let foes = if posted { plans::drawn(player, who, foes)? } else { foes };
    let movement = if posted || story::gear::forge::flooded(player, who)? { 0.0 } else { arts::metres(player, who, t)? };
    let reach = if tactics::caster(who) { SPELL_RANGE } else { movement + MELEE_REACH };
    // (The one the party struck at last is struck at again where this one gets to it: seven goblins each struck once all stand.)
    if let Some(struck) = player.combat.last_target.clone().filter(|struck| foes.iter().any(|f| f.name == *struck && f.seen && f.distance <= reach && !f.asleep)) {
        focus.push(struck);
    }
    let focus: Vec<&str> = focus.iter().map(String::as_str).collect();
    let focus = focus.as_slice();
    if t.blows == 0 {
        if let Some(step) = arts::peril(player, who, t, movement)? {
            return Ok(Some(step));
        }
        if t.ready.is_some() {
            return Ok(None);
        }
    }
    let captives: Vec<&'static str> = guard.iter().copied().chain(plans::captives(&foes)).collect();
    if captives.iter().any(|c| same(c, who)) && acting::held(player, who)? {
        t.ready = Some(HELPLESS);
        return Ok(None);
    }
    if t.blows == 0 {
        if let Some(step) = acting::free(player, who, t, &captives, movement)? {
            return Ok(Some(step));
        }
        if t.ready.is_some() {
            return Ok(None);
        }
    }
    if let Some(done) = moves::slayer::turn(player, who, t, &foes, focus, movement, objective)? {
        return Ok(done);
    }
    if t.blows == 0 && plans::valve(player, who, t, &foes, movement, false)? {
        return Ok(Some(Step::Acted("turned the forge's valve".into())));
    }
    // (Not where the story's objective is pursued in this fight: the Emperor, near the crown, went over a gap instead of casting at it, 2026-12-17.)
    let free = t.blows == 0 && !posted && !closing::helm::errand(player, who, &foes, objective)?;
    if free && (!mind::inside(&foes) && closing::regroup(player, who, t, &foes, movement)? || arts::over(player, who, t, &foes, focus, movement)?) {
        return Ok(Some(Step::Acted("went back to the party or over to an enemy no walk gets to".into())));
    }
    // (Cut off from the fight, no enemy within reach and a gap between: over it first, before the bonus action the jump takes is spent.)
    if free && !t.no_leap && !foes.iter().any(|e| e.seen && e.distance <= reach) && closing::rejoin(player, who, t, &foes, movement)? {
        return Ok(Some(Step::Acted("made for the fight over a gap".into())));
    }
    // (Looked at once the enemy is in reach, not once at the turn's start: Lae'zel, out of reach then, never surged in a lost fight, 2026-12-21.)
    if !t.surge_seen && foes.iter().any(|e| e.seen && e.distance <= reach) {
        t.surge_seen = true;
        // A fighter's action surge (a second action this turn).
        if let Some(cost) = if kept { None } else { can_cast(player, who, t, SURGE, 0.0)? } {
            log_info!(LOG, "{who} surges: a second action this turn");
            t.actions += 1;
            cast(player, who, t, SURGE, &cost, who)?;
            return Ok(Some(Step::Acted("surged".into())));
        }
    }
    if t.blows == 0 && t.actions > 0 && kit::hard(&foes) {
        if let Some(cost) = can_cast(player, who, t, BOWS_HASTE.0, 0.0)? {
            if !classes::hasted(player, who)? {
                log_info!(LOG, "{who} takes its bow's haste: a second action, this turn and the next four");
                cast(player, who, t, BOWS_HASTE.0, &cost, who)?;
                t.actions += 1;
                return Ok(Some(Step::Acted("took its bow's haste".into())));
            }
        }
    }
    if let Some(step) = closing::keep(player, who, t, objective, movement)?.map_or_else(|| arts::ward(player, who, t, &foes), |step| Ok(Some(step)))? {
        return Ok(Some(step));
    }
    if t.bonus > 0 && t.blows == 0 && !moves::quickens(player, who, t, &foes)? {
        // (A spiritual weapon's blows kill: it is not set on those to be knocked out.)
        if let Some(bonus) = tactics::bonus_before(player, who, t, &to_shoot_at(&foes, objective), reach, guard)? {
            return take_bonus(player, who, t, bonus).map(Some);
        }
    }
    if let Some(step) = mind::strike(player, who, t, &to_shoot_at(&foes, objective))? {
        return Ok(Some(step));
    }
    if let Some(step) = closing::into_sight(player, who, t, &foes, movement)? {
        return Ok(Some(step));
    }
    if t.actions > 0 || t.blows > 0 {
        if let Some(step) = act(player, who, t, &foes, movement, objective, focus)? {
            return Ok(Some(step));
        }
    }
    if let Some(step) = mind::off_the_orb(player, who, t, &foes, movement, false)? {
        return Ok(Some(step));
    }
    if let Some(step) = acting::run_on(player, who, t, &foes, movement, objective)? {
        return Ok(Some(step));
    }
    if t.dashed && !t.ran_on {
        // The dash's metres: walked towards the enemy the weapon is for (struck next turn).
        t.ran_on = true;
        if let Some(enemy) = tactics::target(&foes, focus, &t.out_of_reach, reach) {
            if walk_nearer(player, who, t, &enemy.name, enemy.at, enemy.distance, BESIDE, movement)? {
                return Ok(Some(Step::Acted(format!("ran on towards {}", enemy.name))));
            }
        }
    }
    if moves::quicken(player, who, t, &foes)? {
        return Ok(None);
    }
    if t.bonus > 0 {
        let here = player.bridge.position(who)?.unwrap_or_default();
        // (No extra blow of its own where someone is to be knocked out: only a plain attack spares.)
        let bonus = if objective.is_some_and(|o| !o.knock_out.is_empty()) { None } else { tactics::bonus_after(player, who, t, &to_shoot_at(&foes, objective), focus, here)? };
        if let Some(bonus) = bonus {
            return take_bonus(player, who, t, bonus).map(Some);
        }
    }
    // (Everybody there left be on purpose: the turn is one to heal and to ward in.)
    if foes.is_empty() && !all.is_empty() {
        if let Some(step) = kit::bide(player, who, t, &all)? {
            return Ok(Some(step));
        }
    }
    // (An action nothing was found to strike with is spent on a scroll or a grenade of the pack, not passed.)
    if let Some(step) = acting::spare_action(player, who, t, &foes)? {
        return Ok(Some(step));
    }
    if acting::once_more(player, who, t, &foes)? {
        return Ok(None);
    }
    if let Some(step) = closing::into_cover(player, who, t, &foes, movement)? {
        return Ok(Some(step));
    }
    t.ready = Some(if foes.is_empty() { " (no enemy in sight)" } else { "" });
    Ok(None)
}

/// The names of `foes`.
fn named(foes: &[Foe]) -> Vec<String> {
    foes.iter().map(|f| f.name.clone()).collect()
}

/// The names of those who fight against `who` and the party.
pub(super) fn against(player: &mut Player, who: &str) -> Result<Vec<String>, BridgeError> {
    tactics::foes(player, who).map(|foes| named(&foes))
}

/// Whether a character in a fight is the party's to play: a party member, or a summon of the party's (a cleric's
/// spiritual weapon: its turn is the party's to take, and the fight waits on it). Asked of the game every [`GATHER_EVERY`].
fn ours(player: &mut Player, who: &str) -> Result<bool, BridgeError> {
    if let Some(known) = player.combat.ours.get(who).filter(|(_, asked)| asked.elapsed() < GATHER_EVERY).map(|(is, _)| *is) {
        return Ok(known);
    }
    // (Whoever is in the party: its summons, and a guest the game does not call a player (Jaheira at Moonrise). Not who has left it: played on, a called ally's turns were the game's too, 2026-12-26.)
    let is = player.bridge.is("IsPlayer", who)? || player.bridge.in_party(who)?;
    player.combat.ours.insert(who.to_string(), (is, Instant::now()));
    Ok(is)
}

/// The party's summons in the fight (by GUID).
fn party_summons(player: &mut Player) -> Result<Vec<String>, BridgeError> {
    let Some(host) = story::host(player)? else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    for c in player.bridge.characters_around(&host, 40.0)? {
        if player.bridge.is("IsSummon", &c)? && player.bridge.in_party(&c)? && player.bridge.is("IsInCombat", &c)? {
            out.push(guid(&c).to_string());
        }
    }
    Ok(out)
}

/// Plays the party's running turns; None when no party member's turn runs (the enemies play theirs).
pub fn step(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    player.combat.enemies_move = false;
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    if player.combat.gathered.is_none_or(|t| t.elapsed() >= paced(player, GATHER_EVERY)) {
        player.combat.gathered = Some(Instant::now());
        // (Where a fight is fought has been come to as well.)
        if let (Some(host), Some(land)) = (story::host(player)?, player.state.level.clone()) {
            story::explore::areas::note(player, &host, &land)?;
        }
        if closing::join_fight(player)? {
            return Ok(Some(Step::Acted("brought the party to the fight".into())));
        }
    }
    let mut party_turn = false;
    for who in player.state.turns.clone() {
        party_turn |= ours(player, &who)?;
    }
    // A turn the events did not tell of (a game loaded mid-fight): the HUD's End Turn is enabled for the member
    // selected exactly while that member has a turn to end, and the game selects the member whose turn starts. Only
    // where the events tell of no turn of the party's, and never for a member who has had its turn.
    if !party_turn && screen.named("EndTurnButton").is_some_and(|b| b.enabled == Some(true)) {
        if let Some(current) = player.bridge.host_character()? {
            let current = guid(&current).to_string();
            let just_ended = player.combat.ended.get(&current).is_some_and(|t| t.elapsed() < Duration::from_secs(5));
            // (Seen so for a while, and seen again now: the HUD of a moment ago may be that of the member selected
            // before, whose turn was just ended.)
            let steady = player.combat.hud_turn.as_ref().is_some_and(|(who, since)| *who == current && since.elapsed() >= HUD_STEADY);
            if just_ended || had_its_turn(player, &current) {
                player.combat.hud_turn = None;
            } else if !steady {
                if !player.combat.hud_turn.as_ref().is_some_and(|(who, _)| *who == current) {
                    player.combat.hud_turn = Some((current, Instant::now()));
                }
            } else if selected(player, &current)? && Screen::new(player.bridge.ui()?).named("EndTurnButton").is_some_and(|b| b.enabled == Some(true)) {
                log_info!(LOG, "the HUD shows {current}'s turn");
                player.combat.hud_turn = None;
                player.state.turns.insert(current);
                party_turn = true;
            } else {
                player.combat.hud_turn = None;
            }
        }
    } else {
        player.combat.hud_turn = None;
    }
    if let Some(step) = if party_turn { crate::play::pack::in_battle(player)? } else { None } {
        return Ok(Some(step));
    }
    if !party_turn && confirm(player)? {
        return Ok(Some(Step::Acted("looked at the turns ended".into())));
    }
    if !party_turn && stalled(player) {
        unstall(player)?;
    }
    let turns: Vec<String> = player.state.turns.iter().cloned().collect();
    player.combat.turn.retain(|c, _| turns.contains(c));
    if player.combat.ending.as_ref().is_some_and(|who| !turns.contains(who)) {
        player.combat.ending = None;
    }
    // (Before anyone acts: where somebody is to be knocked out, the party's blows set to spare, and each member's
    // melee weapons out, one member a step.)
    let objective = story::fought_for(player)?;
    if mind_the_blows(player, objective)? {
        return Ok(Some(Step::Acted("changed how the party strikes".into())));
    }
    // Every member whose turn runs is seen to in the same step (those that share a turn act side by side, as a
    // player's party does when its members are told what to do one after another without waiting).
    let (mut any, mut did) = (false, None);
    for who in &turns {
        if !ours(player, who)? {
            continue;
        }
        any = true;
        if let Some(step) = act_for(player, who)? {
            if did.as_ref().is_none_or(|d| matches!(d, Step::Waited(_))) {
                did = Some(step);
            }
        }
    }
    if did.is_none() {
        did = end_turns(player, &turns)?;
    }
    player.combat.enemies_move = !any && did.is_none();
    Ok(Some(did.unwrap_or_else(|| Step::Waited(if any { format!("the party's actions are under way{}", ending::holding(player, &turns)) } else { "an enemy's turn".into() }))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_holds_one_action_and_one_bonus_action() {
        let t = Turn::fresh();
        assert_eq!((t.actions, t.bonus, t.blows), (1, 1, 0));
        assert!(t.doing.is_none() && t.closing.is_none() && !t.dashed && t.knows.is_none());
    }

    #[test]
    fn the_ledger_follows_the_rests_the_events_tell_of() {
        let mut combat = Combat::default();
        let cleric = "3ed74f06-3c60-42dc-83f6-f034cb47c679";
        let bolt = Cost { action: true, slot: Some(1), ..Cost::default() };
        let turning = Cost { action: true, other: vec!["ChannelDivinity".into()], ..Cost::default() };
        combat.ledger.charge(cleric, &bolt, "Projectile_GuidingBolt");
        combat.ledger.charge(cleric, &turning, "Shout_TurnUndead");
        combat.rested(7, 2);
        assert_eq!(combat.ledger.spent(cleric, "ChannelDivinity"), 1, "the rests before the bot looked: nothing back");
        combat.rested(0, 0);
        assert_eq!(combat.ledger.spent(cleric, "ChannelDivinity"), 1, "no rest: nothing back");
        combat.rested(4, 0);
        assert_eq!((combat.ledger.spent(cleric, "ChannelDivinity"), combat.ledger.spent(cleric, "SpellSlot1")), (0, 1), "a short rest");
        combat.rested(0, 0);
        assert_eq!(combat.ledger.spent(cleric, "SpellSlot1"), 1, "a game loaded: its counts start again, and no rest");
        combat.rested(0, 1);
        assert_eq!(combat.ledger.spent(cleric, "SpellSlot1"), 0, "a long rest");
    }

    #[test]
    fn a_fight_s_end_clears_what_counts_once_a_fight() {
        let mut combat = Combat::default();
        combat.summoned.insert("3ed74f06-3c60-42dc-83f6-f034cb47c679".into());
        combat.used.insert(("58a69333-40bf-8358-1d17-fff240d7fb12".into(), "Target_PommelStrike".into()));
        combat.turn.insert("58a69333-40bf-8358-1d17-fff240d7fb12".into(), Turn::fresh());
        combat.ledger.charge("58a69333-40bf-8358-1d17-fff240d7fb12", &Cost { cooldown: Cooldown::ShortRest, ..Cost::default() }, "Shout_ActionSurge");
        combat.fight_over();
        assert!(combat.summoned.is_empty() && combat.used.is_empty() && combat.turn.is_empty());
        assert_eq!(combat.ledger.spent("58a69333-40bf-8358-1d17-fff240d7fb12", "short:Shout_ActionSurge"), 1, "what a rest brings back stays spent");
    }
}
