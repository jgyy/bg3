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
//! The turn is ended as a player ends it: the member is selected, and once the game has it selected (a moment
//! later: a key pressed at once would end, or take back the end of, the turn of whoever was selected before) the
//! HUD's End Turn is pressed.
//!
//! The story's calls the bot acts through cost a character nothing in the engine's books, so the bot keeps a
//! player's books itself ([`budget`]): the turn's action and bonus action here, the spell slots and what else a rest
//! brings back in a ledger. The metres walked the engine does count, and is asked.

pub mod budget;
mod ending;
pub mod tactics;

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde_json::json;

use super::story::walkthrough::Objective;
use super::{story, Player, Step};
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::{log_info, log_warning};
use budget::{Cooldown, Cost};
use ending::{finish, had_its_turn, selected, unstall};
use tactics::{Bonus, Foe, MELEE_REACH, SPELL_RANGE};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.combat");

/// The longest an order is given to land before the next (it goes on sooner once the game says it is done), in the
/// game's time (see [`paced`]).
const ACTION_TIME: Duration = Duration::from_secs(18);
/// How long after the game says an order is done its effect is given to land (a bolt in flight, a body falling),
/// in the game's time.
const LANDING: Duration = Duration::from_millis(1200);
/// How long something the game tells nothing of is given (a potion drunk, a device used), in the game's time.
const QUIET_TIME: Duration = Duration::from_millis(4000);
/// The least a wait measured in the game's time lasts for the bot (the HUD and the events take a moment to follow).
const LEAST_WAIT: Duration = Duration::from_millis(120);

/// A span of the game's time as the bot waits it out: the faster the game runs, the shorter.
fn paced(player: &Player, game_time: Duration) -> Duration {
    game_time.div_f64(player.speed.max(1.0)).max(LEAST_WAIT)
}
/// How long a fight may go without a turn starting or ending, in the game's time, before the bot looks at whose turn
/// the HUD shows (a game loaded in the middle of a party member's turn tells nothing of that turn; an enemy's turn
/// can take a while).
const STALL: Duration = Duration::from_secs(60);
/// How long a walker nearer an enemy stands still before its walk is over, in the game's time.
const STOOD: Duration = Duration::from_millis(1200);
/// The longest a walk nearer an enemy takes, in the game's time.
const WALK_TIME: Duration = Duration::from_secs(12);
/// How near a downed ally the helper stands to help (a touch).
const HELP_REACH: f64 = 2.5;
/// How near an enemy a striker walks to strike with a weapon.
const BESIDE: f64 = 1.5;
/// How far short of a spell's range a caster walks to cast it.
const WELL_WITHIN: f64 = 2.0;
/// The least a walk nearer is worth ordering, in metres.
const LEAST_WALK: f64 = 0.8;
/// How many walks nearer a member orders in one turn at most.
const MAX_WALKS: u32 = 4;
/// How far a member must have got for its walk to count as one (less: nothing leads nearer).
const WALKED: f64 = 0.7;
/// How often party members out of the fight are looked for (and brought to it).
const GATHER_EVERY: Duration = Duration::from_secs(3);
/// How many orders the game may refuse a member in one turn before the turn is ended (it is not its turn, or
/// nothing it tries can be done).
const MAX_REFUSED: u32 = 3;
/// A fighter's action surge.
const SURGE: &str = "Shout_ActionSurge";
/// The blow with the weapon in hand.
const SWING: &str = "Target_MainHandAttack";
/// How much higher or lower than the striker an enemy in reach is when it hovers (no path leads to its feet).
const HOVERS: f64 = 1.0;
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

/// A walk nearer an enemy.
#[derive(Debug, Clone, PartialEq)]
struct Closing {
    /// since when
    since: Instant,
    /// where it started
    from: Pos,
    /// where the walker was last seen
    last: Pos,
    /// when it was last seen moving
    moved: Instant,
    /// whom it walks towards
    towards: String,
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
    /// whether a blow was refused this turn: blows are ordered the other way from then on
    other_way: bool,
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
    /// spells used this turn that may be used once a turn
    used: Vec<String>,
    /// how many orders the game refused
    refused: u32,
    /// which of the spells the choices may make the member knows, once asked
    knows: Option<Vec<&'static str>>,
    /// the walkthrough's objective, once asked (None: not asked yet)
    objective: Option<Option<&'static Objective>>,
    /// how many blows the member's extra attack adds to an attack, once asked
    extra: Option<u32>,
    /// the turn's end under way: since when, and why (for the log)
    ending: Option<(Instant, &'static str)>,
    /// when the member was last asked to be selected
    asked: Option<Instant>,
    /// since when the game has the member selected
    selected: Option<Instant>,
    /// when End Turn was last pressed
    pressed: Option<Instant>,
}

impl Turn {
    /// A turn just started: one action, one bonus action.
    fn fresh() -> Turn {
        Turn { actions: 1, bonus: 1, ..Turn::default() }
    }
}

/// What the bot knows of the fights.
#[derive(Debug, Clone, Default)]
pub struct Combat {
    /// the party members' running turns
    turn: BTreeMap<String, Turn>,
    /// turns the bot ended (so that one is not ended twice while the engine catches up)
    pub ended: BTreeMap<String, Instant>,
    /// how many turns had started in all when the bot ended each member's turn (until another starts, the member
    /// has had its turn: the HUD's word is not taken for a new one)
    ended_at: BTreeMap<String, i64>,
    /// party members sent to join the fight, and when
    pub joining: BTreeMap<String, Instant>,
    /// the count of fight events last seen, and since when it has not changed
    quiet: Option<(i64, Instant)>,
    /// party members who cast hold person in this fight (by GUID)
    pub held: BTreeSet<String>,
    /// party members who turned the undead in this fight (by GUID: once a fight, the undead that resist it go on
    /// resisting)
    pub turned: BTreeSet<String>,
    /// party members who summoned their spiritual weapon in this fight (by GUID)
    pub summoned: BTreeSet<String>,
    /// the enemies struck at in this fight (if the party falls, they are too strong for it)
    pub foes: BTreeSet<String>,
    /// downed party members someone went to help up, and when (by GUID: one helper is enough)
    helped: BTreeMap<String, Instant>,
    /// what was used in this fight that may be used once a fight (who, by GUID, and the spell)
    used: BTreeSet<(String, String)>,
    /// whether each character met in this fight is the party's to play (asked once)
    ours: BTreeMap<String, bool>,
    /// when the party members out of the fight were last looked for
    gathered: Option<Instant>,
    /// what each spell costs, from the game's data
    pub costs: budget::Costs,
    /// what the party spent since its rests
    pub ledger: budget::Ledger,
    /// the rests seen (short, long) when the ledger was last brought up to date (None: not looked at yet)
    rests: Option<(i64, i64)>,
    /// the member whose turn is being ended now (one at a time: each end needs the member selected for a moment)
    ending: Option<String>,
    /// whether the long rest under way is a partial one (the camp's supplies fell short)
    pub partial_rest: bool,
    /// the member the HUD shows a turn for that the events did not tell of, and since when
    hud_turn: Option<(String, Instant)>,
}

impl Combat {
    /// A fight is over: what counts once a fight starts afresh.
    pub fn fight_over(&mut self) {
        self.turn.clear();
        self.ending = None;
        self.summoned.clear();
        self.held.clear();
        self.turned.clear();
        self.used.clear();
        self.ended_at.clear();
        self.ours.clear();
        self.gathered = None;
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
    let turn_has = (!cost.action || t.actions > 0) && (!cost.bonus || t.bonus > 0);
    let used = match cost.cooldown {
        Cooldown::Turn => t.used.iter().any(|u| u == spell),
        Cooldown::Combat => player.combat.used.contains(&(guid(who).to_string(), spell.to_string())),
        _ => false,
    };
    if !turn_has || used {
        return Ok(None);
    }
    budget::payable(player, who, spell, &cost, keep)
}

/// Orders `who` to cast `spell` on `target`, and writes down what it costs: the turn's action or bonus action, what
/// a rest brings back.
fn cast(player: &mut Player, who: &str, t: &mut Turn, spell: &str, cost: &Cost, target: &str) -> Result<(), BridgeError> {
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
    player.combat.ledger.charge(who, cost, spell);
    player.bridge.use_spell(who, spell, target)?;
    t.doing = Some(Doing {
        since: Instant::now(),
        seq: player.state.cursor,
        done: None,
        wait: ACTION_TIME,
        charged: Some((spell.to_string(), cost.clone())),
        deed: Deed::Spell(spell.to_string()),
        action: cost.action,
        at: Some(target.to_string()),
    });
    Ok(())
}

/// Acts for one party member whose turn runs; the step, or None when this member needs nothing now.
fn act_for(player: &mut Player, who: &str) -> Result<Option<Step>, BridgeError> {
    if player.combat.ended.get(who).is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
        return Ok(None);
    }
    let mut t = player.combat.turn.remove(who).unwrap_or_else(Turn::fresh);
    let (step, over) = play(player, who, &mut t)?;
    if !over {
        player.combat.turn.insert(who.to_string(), t);
    }
    Ok(step)
}

/// Whether what `who` was ordered is done with (landed, refused or timed out); a refusal is taken off the books.
fn settled(player: &mut Player, who: &str, t: &mut Turn) -> bool {
    let Some(doing) = t.doing.as_mut() else { return true };
    let outcome = player.state.outcome(who, doing.seq, |spell| doing.deed.is(spell));
    if doing.done.is_none() && outcome == Some(false) {
        doing.done = Some(Instant::now());
    }
    let refused = outcome == Some(true);
    let (landing, patience) = (paced(player, LANDING), paced(player, doing.wait));
    let landed = refused || doing.done.is_some_and(|d| d.elapsed() >= landing);
    if !landed && doing.since.elapsed() < patience {
        return false;
    }
    let Some(doing) = t.doing.take() else { return true };
    if refused {
        // What the game refused did not happen: nothing is spent on it (the turn's action is the turn's again, the
        // slot the caster's), and whoever it was aimed at is left for this turn (out of reach, out of sight, or
        // not to be struck). A member refused over and over cannot act at all (held, asleep): its turn is ended.
        t.refused += 1;
        t.blows = 0;
        if doing.action {
            t.actions += 1;
        }
        if doing.deed == Deed::Blow && !t.other_way {
            // (A blow refused: ordered the other way next, at the same enemy.)
            t.other_way = true;
        } else if let Some(target) = doing.at.filter(|target| !same(target, who)) {
            t.out_of_reach.push(target);
        }
        match doing.charged {
            Some((spell, cost)) => {
                log_info!(LOG, "the game refused {who}'s {spell}");
                player.combat.ledger.refund(who, &cost, &spell);
                player.combat.used.remove(&(guid(who).to_string(), spell.clone()));
                if spell == SURGE {
                    t.actions = t.actions.saturating_sub(1);
                }
            }
            None => log_info!(LOG, "the game refused {who}'s attack"),
        }
    }
    true
}

/// Goes on with `who`'s walk nearer an enemy; whether it is still walking.
fn walking(player: &mut Player, who: &str, t: &mut Turn) -> Result<bool, BridgeError> {
    let Some(c) = t.closing.as_mut() else { return Ok(false) };
    let at = player.bridge.position(who)?.unwrap_or(c.last);
    if flat_distance(at, c.last) > 0.2 {
        c.last = at;
        c.moved = Instant::now();
        return Ok(true);
    }
    if c.moved.elapsed() < paced(player, STOOD) && c.since.elapsed() < paced(player, WALK_TIME) {
        return Ok(true);
    }
    if flat_distance(c.from, at) < WALKED {
        // Nothing leads nearer (a wall, a ledge, an enemy in the air): another enemy, or another way to strike.
        t.out_of_reach.push(c.towards.clone());
    }
    t.closing = None;
    Ok(false)
}

/// Walks `who` nearer `towards` at `to`, `d` metres off, until `want` metres from it or as far as the turn's
/// movement (`movement` metres left) goes; whether a walk was ordered.
#[allow(clippy::too_many_arguments)]
fn walk_nearer(player: &mut Player, who: &str, t: &mut Turn, towards: &str, to: Pos, d: f64, want: f64, movement: f64) -> Result<bool, BridgeError> {
    let walk = (d - want).min(movement - 0.2);
    if walk < LEAST_WALK || t.walks >= MAX_WALKS || t.out_of_reach.iter().any(|o| o == towards) {
        return Ok(false);
    }
    let Some(from) = player.bridge.position(who)? else { return Ok(false) };
    // By the level's map where there is one (the way round a wall or up a slope), else straight at the enemy: only
    // to a spot the engine places on the ground near the walker (one it does not is open air over some floor far
    // below, where the engine would put the walker at once).
    let by_map = story::chart::approach(player, who, to, walk)?;
    let straight = match by_map {
        Some(_) => None,
        None => {
            let k = walk / d.max(0.1);
            let near = [from[0] + (to[0] - from[0]) * k, from[1], from[2] + (to[2] - from[2]) * k];
            player.bridge.valid_position(near, 2.0, who)?.filter(|p| (p[1] - from[1]).abs() < 4.0)
        }
    };
    let Some(at) = by_map.or(straight) else {
        t.out_of_reach.push(towards.to_string());
        return Ok(false);
    };
    log_info!(LOG, "{who} walks {walk:.0} m towards {towards} ({d:.0} m away)");
    player.bridge.move_to(who, at, "Run", "bg3bot_close_in")?;
    t.walks += 1;
    t.closing = Some(Closing { since: Instant::now(), from, last: from, moved: Instant::now(), towards: towards.to_string() });
    Ok(true)
}

/// Does the next thing in `who`'s turn; the step (None while something is under way), and whether the turn is over.
fn play(player: &mut Player, who: &str, t: &mut Turn) -> Result<(Option<Step>, bool), BridgeError> {
    if let Some((_, why)) = t.ending {
        return finish(player, who, t, why);
    }
    if !settled(player, who, t) {
        return Ok((None, false));
    }
    if t.refused >= MAX_REFUSED {
        return finish(player, who, t, " (the game refuses its orders)");
    }
    if walking(player, who, t)? {
        // (The others whose turn runs go on with theirs meanwhile.)
        return Ok((None, false));
    }
    if player.bridge.hitpoints(who)? == Some(0) {
        // Down: its turn is the game's (a roll against death, and on to the next): nothing to select, nothing to
        // press, nothing to wait for. (Its turn stays the bot's to play should an ally get it up while the turn it
        // shares with them still runs.)
        return Ok((None, false));
    }
    if t.knows.is_none() {
        t.knows = Some(tactics::known(player, who)?);
    }
    let objective = match t.objective {
        Some(o) => o,
        None => {
            let o = story::objective_now(player)?.map(|(o, _)| o);
            t.objective = Some(o);
            o
        }
    };
    let (focus, guard): (&[&str], &[&str]) = objective.map_or((&[], &[]), |o| (o.focus, o.guard));
    let foes = tactics::foes(player, who)?;
    let movement = player.bridge.resource(who, "Movement", 0)?.unwrap_or(0.0);
    let reach = if tactics::caster(who) { SPELL_RANGE } else { movement + MELEE_REACH };
    if !t.surge_seen {
        t.surge_seen = true;
        if foes.iter().any(|e| e.seen && e.distance <= reach) {
            // A fighter's action surge (a second action this turn), once the enemy is in reach of its blows.
            if let Some(cost) = can_cast(player, who, t, SURGE, 0.0)? {
                log_info!(LOG, "{who} surges: a second action this turn");
                t.actions += 1;
                cast(player, who, t, SURGE, &cost, who)?;
                return Ok((Some(Step::Acted("surged".into())), false));
            }
        }
    }
    if t.bonus > 0 && t.blows == 0 {
        if let Some(bonus) = tactics::bonus_before(player, who, t, &foes, reach, guard)? {
            return Ok((Some(take_bonus(player, who, t, bonus)?), false));
        }
    }
    if t.actions > 0 || t.blows > 0 {
        if let Some(step) = act(player, who, t, &foes, movement, objective)? {
            return Ok((Some(step), false));
        }
    }
    if t.dashed && !t.ran_on {
        // The dash's metres: walked towards the enemy the weapon is for (struck next turn).
        t.ran_on = true;
        if let Some(enemy) = tactics::target(&foes, focus, &t.out_of_reach, reach) {
            if walk_nearer(player, who, t, &enemy.name, enemy.at, enemy.distance, BESIDE, movement)? {
                return Ok((Some(Step::Acted(format!("ran on towards {}", enemy.name))), false));
            }
        }
    }
    if t.bonus > 0 {
        let here = player.bridge.position(who)?.unwrap_or_default();
        if let Some(bonus) = tactics::bonus_after(player, who, t, &foes, focus, here)? {
            return Ok((Some(take_bonus(player, who, t, bonus)?), false));
        }
    }
    finish(player, who, t, if foes.is_empty() { " (no enemy in sight)" } else { "" })
}

/// Takes a bonus action.
fn take_bonus(player: &mut Player, who: &str, t: &mut Turn, bonus: Bonus) -> Result<Step, BridgeError> {
    match bonus {
        Bonus::Spell(spell, target, cost) => {
            log_info!(LOG, "{who} uses {spell} on {target}");
            cast(player, who, t, spell, &cost, &target)?;
        }
        Bonus::Drink(item) => {
            log_info!(LOG, "{who} drinks a healing potion");
            t.bonus = t.bonus.saturating_sub(1);
            player.bridge.use_item(who, &item, "bg3bot_drink")?;
            t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: QUIET_TIME, charged: None, deed: Deed::Quiet, action: false, at: None });
        }
    }
    Ok(Step::Acted("took a bonus action".into()))
}

/// How many blows `who`'s extra attack adds to an attack (asked once a turn).
fn extra_blows(player: &Player, who: &str, t: &mut Turn) -> Result<u32, BridgeError> {
    if let Some(extra) = t.extra {
        return Ok(extra);
    }
    let has = player.bridge.query("HasPassive", &[json!(who), json!("ExtraAttack"), serde_json::Value::Null])?.and_then(|a| a.get(2).and_then(serde_json::Value::as_i64)) == Some(1);
    t.extra = Some(u32::from(has));
    Ok(u32::from(has))
}

/// A cleric who can still turn the undead walks over to whoever the walkthrough wants kept alive (`guard`) when the
/// undead press on them: the turning reaches those around the cleric. Whom it walks over to, if it does.
fn stand_by(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], guard: &[&'static str], movement: f64) -> Result<Option<&'static str>, BridgeError> {
    if guard.is_empty() || player.combat.turned.contains(guid(who)) || can_cast(player, who, t, "Shout_TurnUndead", 0.0)?.is_none() {
        return Ok(None);
    }
    for &kept in guard {
        let (Some(at), Some(d)) = (player.bridge.position(kept)?, player.bridge.distance(who, kept)?) else { continue };
        let pressing = foes.iter().filter(|e| tactics::undead(&e.name) && flat_distance(e.at, at) <= tactics::TURN_RANGE - BESIDE).count();
        if pressing >= 2 && d > BESIDE * 2.0 && walk_nearer(player, who, t, kept, at, d, BESIDE, movement)? {
            return Ok(Some(kept));
        }
    }
    Ok(None)
}

/// Spends `who`'s action (or goes on with the attack it was spent on); None when there is nothing to spend it on.
fn act(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64, objective: Option<&'static Objective>) -> Result<Option<Step>, BridgeError> {
    // (The extra attack's second blow is a blow: nothing else is done with it.)
    let whole = t.blows == 0;
    let focus: &[&str] = objective.map_or(&[], |o| o.focus);
    if whole {
        if let Some(o) = objective.filter(|o| o.in_combat) {
            t.actions -= 1;
            t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: QUIET_TIME, charged: None, deed: Deed::Quiet, action: false, at: None });
            return Ok(Some(story::order(player, who, o)?));
        }
        if let Some((ally, d)) = tactics::downed_ally(player, who)? {
            if d <= HELP_REACH {
                player.combat.helped.insert(guid(&ally).to_string(), Instant::now());
                log_info!(LOG, "{who} helps {ally} up");
                let cost = player.combat.costs.of("Target_Help");
                cast(player, who, t, "Target_Help", &cost, &ally)?;
                return Ok(Some(Step::Acted(format!("helped {ally} up"))));
            }
            if let Some(at) = player.bridge.position(&ally)? {
                if d - BESIDE <= movement && walk_nearer(player, who, t, &ally, at, d, BESIDE, movement)? {
                    return Ok(Some(Step::Acted(format!("walked over to {ally}, who is down"))));
                }
            }
        }
        if let Some(kept) = stand_by(player, who, t, foes, objective.map_or(&[], |o| o.guard), movement)? {
            return Ok(Some(Step::Acted(format!("walked over to stand by {kept}"))));
        }
        if let Some((spell, target, cost)) = tactics::control(player, who, t, foes)? {
            log_info!(LOG, "{who} casts {spell} on {target}");
            cast(player, who, t, spell, &cost, &target)?;
            return Ok(Some(Step::Acted(format!("cast {spell}"))));
        }
    }
    let caster = tactics::caster(who);
    let reach = if caster { SPELL_RANGE } else { movement + MELEE_REACH };
    if whole && caster {
        // From afar: where the enemy is in sight and in range, else from nearer, else at another that is.
        if let Some((spell, cost)) = tactics::ranged(player, who, t, false)? {
            let range = cost.range.unwrap_or(SPELL_RANGE).min(SPELL_RANGE);
            let Some(enemy) = tactics::target(foes, focus, &t.out_of_reach, range) else { return Ok(None) };
            if !(enemy.seen && enemy.distance <= range) && walk_nearer(player, who, t, &enemy.name, enemy.at, enemy.distance, range - WELL_WITHIN, movement)? {
                return Ok(Some(Step::Acted(format!("walked towards {}", enemy.name))));
            }
            let Some(enemy) = Some(enemy).filter(|e| e.seen && e.distance <= range).or_else(|| foes.iter().filter(|e| e.seen && e.distance <= range).min_by_key(|e| e.hp)) else { return Ok(None) };
            player.combat.foes.insert(enemy.name.clone());
            log_info!(LOG, "{who} casts {spell} at {}", enemy.name);
            cast(player, who, t, spell, &cost, &enemy.name)?;
            return Ok(Some(Step::Acted(format!("struck at {}", enemy.name))));
        }
    }
    // With the weapon: struck where it stands in reach, walked up to first where it does not.
    let here = player.bridge.position(who)?.unwrap_or_default();
    if let Some(enemy) = tactics::target(foes, focus, &t.out_of_reach, reach) {
        player.combat.foes.insert(enemy.name.clone());
        if tactics::in_reach(here, enemy) {
            if whole {
                t.actions -= 1;
                t.blows = extra_blows(player, who, t)?;
            } else {
                t.blows -= 1;
            }
            log_info!(LOG, "{who} attacks {}", enemy.name);
            // (The blow with what is in hand, as the hotbar's attack is: the story's own `Attack` wants a path up
            // to the enemy, and is refused against one that hovers within the weapon's reach.)
            // Two ways to order a blow, each refused where the other is not: the story's `Attack` walks the last
            // step up to the enemy but wants a path to its feet (refused against one that hovers in reach); the
            // hotbar's blow is struck from where the striker stands (refused a step too far). So the first for an
            // enemy on the striker's floor, the second for one above it, and the other of the two when the game
            // refuses (see `settled`).
            let hovers = (enemy.at[1] - here[1]).abs() > HOVERS;
            let swing = t.knows.as_ref().is_some_and(|k| k.contains(&SWING)) && (hovers != t.other_way);
            let swung = match swing {
                true => player.bridge.use_spell(who, SWING, &enemy.name)?,
                false => player.bridge.attack(who, &enemy.name)?,
            };
            if !swung {
                log_warning!(LOG, "the engine refused the attack");
            }
            t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: ACTION_TIME, charged: None, deed: Deed::Blow, action: whole, at: Some(enemy.name.clone()) });
            return Ok(Some(Step::Acted(format!("struck at {}", enemy.name))));
        }
        if walk_nearer(player, who, t, &enemy.name, enemy.at, enemy.distance, BESIDE, movement)? {
            return Ok(Some(Step::Acted(format!("walked towards {}", enemy.name))));
        }
        if whole && !t.dashed && !t.out_of_reach.contains(&enemy.name) && movement < LEAST_WALK + 0.2 {
            // Out of movement and not there yet: a dash (the action) takes the member as far again.
            if let Some(cost) = can_cast(player, who, t, "Shout_Dash", 0.0)? {
                log_info!(LOG, "{who} dashes towards {} ({:.0} m away)", enemy.name, enemy.distance);
                t.dashed = true;
                cast(player, who, t, "Shout_Dash", &cost, who)?;
                return Ok(Some(Step::Acted("dashed".into())));
            }
        }
    }
    t.blows = 0;
    if whole && !caster {
        // No enemy the weapon gets to this turn: a cantrip at one in sight, for who knows one.
        if let Some((spell, cost)) = tactics::ranged(player, who, t, true)? {
            let range = cost.range.unwrap_or(SPELL_RANGE).min(SPELL_RANGE);
            let in_range: Vec<Foe> = foes.iter().filter(|e| e.seen && e.distance <= range).cloned().collect();
            if let Some(enemy) = tactics::target(&in_range, focus, &[], range) {
                player.combat.foes.insert(enemy.name.clone());
                log_info!(LOG, "{who} casts {spell} at {} (out of its weapon's reach)", enemy.name);
                cast(player, who, t, spell, &cost, &enemy.name)?;
                return Ok(Some(Step::Acted(format!("struck at {}", enemy.name))));
            }
        }
    }
    Ok(None)
}

/// Brings party members who are out of the fight to an ally who is in it (a fight split from the party stalls: the
/// game waits on turns no one in reach can take); whether any was sent.
fn join_fight(player: &mut Player) -> Result<bool, BridgeError> {
    let members = story::party(player)?;
    let mut fighting = None;
    let mut idle = Vec::new();
    for m in members {
        if player.bridge.is("IsInCombat", &m)? {
            fighting.get_or_insert(m);
        } else {
            idle.push(m);
        }
    }
    let Some(ally) = fighting else { return Ok(false) };
    let mut sent = false;
    for m in idle {
        if player.combat.joining.get(&m).is_some_and(|t| t.elapsed() < Duration::from_secs(10)) {
            continue;
        }
        player.combat.joining.insert(m.clone(), Instant::now());
        // Near enough to strike: a blow brings the member into the fight (walking up to it may not).
        let foes = tactics::foes(player, &m)?;
        if let Some(enemy) = foes.iter().filter(|e| e.seen && e.distance <= SPELL_RANGE).min_by(|a, b| a.distance.total_cmp(&b.distance)) {
            let knows = tactics::known(player, &m)?;
            let outside = Turn { actions: 1, knows: Some(knows), ..Turn::default() };
            if let Some((spell, _)) = tactics::ranged(player, &m, &outside, true)? {
                log_info!(LOG, "{m} joins the fight: {spell} at {}", enemy.name);
                player.bridge.use_spell(&m, spell, &enemy.name)?;
                sent = true;
                continue;
            }
        }
        if player.bridge.distance(&m, &ally)?.is_some_and(|d| d > 6.0) {
            log_info!(LOG, "{m} joins the fight by {ally}");
            story::travel::join(player, &m, &ally)?;
            sent = true;
        }
    }
    Ok(sent)
}

/// Whether a character in a fight is the party's to play: a party member, or a summon of the party's (a cleric's
/// spiritual weapon: its turn is the party's to take, and the fight waits on it). Asked of the game once a fight.
fn ours(player: &mut Player, who: &str) -> Result<bool, BridgeError> {
    if let Some(&known) = player.combat.ours.get(who) {
        return Ok(known);
    }
    let is = player.bridge.is("IsPlayer", who)? || (player.bridge.is("IsSummon", who)? && player.bridge.in_party(who)?);
    player.combat.ours.insert(who.to_string(), is);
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

/// Whether the fight has gone without a turn starting or ending for [`STALL`] (then the quiet starts over).
fn stalled(player: &mut Player) -> bool {
    let count = player.state.fight_events;
    match player.combat.quiet {
        Some((c, since)) if c == count => {
            if since.elapsed() > paced(player, STALL) {
                player.combat.quiet = Some((count, Instant::now()));
                return true;
            }
            false
        }
        _ => {
            player.combat.quiet = Some((count, Instant::now()));
            false
        }
    }
}

/// Plays the party's running turns; None when no party member's turn runs (the enemies play theirs).
pub fn step(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    if player.combat.gathered.is_none_or(|t| t.elapsed() >= GATHER_EVERY) {
        player.combat.gathered = Some(Instant::now());
        if join_fight(player)? {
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
    if !party_turn && stalled(player) {
        unstall(player)?;
    }
    let turns: Vec<String> = player.state.turns.iter().cloned().collect();
    player.combat.turn.retain(|c, _| turns.contains(c));
    if player.combat.ending.as_ref().is_some_and(|who| !turns.contains(who)) {
        player.combat.ending = None;
    }
    // Every member whose turn runs is seen to in the same step (those that share a turn act side by side, as a
    // player's party does when its members are told what to do one after another without waiting).
    let (mut any, mut did) = (false, None);
    for who in turns {
        if !ours(player, &who)? {
            continue;
        }
        any = true;
        if let Some(step) = act_for(player, &who)? {
            if did.as_ref().is_none_or(|d| matches!(d, Step::Waited(_))) {
                did = Some(step);
            }
        }
    }
    Ok(Some(did.unwrap_or_else(|| Step::Waited(if any { "the party's actions are under way" } else { "an enemy's turn" }.into()))))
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
