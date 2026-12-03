//! Combat: on each party member's turn, a bonus action if one is worth it (a healing word for an ally in danger, a
//! barbarian's rage, a fighter's second wind), then what the story needs under fire, else help a downed ally up, else
//! attack the nearest living enemy; then end the turn.
//!
//! The engine runs the fight turn by turn and says whose turn starts and ends (`TurnStarted`, `TurnEnded`); party
//! members next to each other in the initiative share a turn, and the game waits for every one of them. For each
//! party member whose turn runs, the bot first asks the walkthrough: an objective pursued in combat (the Nautiloid's
//! transponder) comes before any fight. Then a party member at 0 hit points (down, not dead) within reach is helped
//! up (`Target_Help`). Otherwise the bot finds the characters around, keeps the living enemies, and attacks the
//! nearest: with a ranged cantrip the member knows when it is a caster or the enemy is out of reach (an archer on a
//! ledge), else with its weapon (`Attack`: the engine walks it into reach and swings). The turn is ended once the
//! action has had time to land, or at once when no enemy is in sight.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::json;

use super::{story, Player, Step};
use crate::bridge::osi::{guid, same};
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.combat");

/// How far around a character enemies are looked for (an enemy may have run off; the attack walks after it).
const SIGHT: f64 = 80.0;
/// How long an action is given before the turn is ended.
const ACTION_TIME: Duration = Duration::from_secs(7);
/// How long a bonus action is given before the turn's action.
const BONUS_TIME: Duration = Duration::from_millis(2500);
/// Below this share of their hit points, an ally is healed (or a fighter catches their second wind).
const LOW: f64 = 0.35;
/// How far a healing word reaches.
const HEAL_RANGE: f64 = 18.0;
/// How long a fight may go without a turn starting or ending before the bot acts for every party member in it (a
/// game loaded in the middle of a party member's turn tells nothing of that turn).
const STALL: Duration = Duration::from_secs(15);
/// Ranged cantrips, best first: cast by casters, and by anyone whose enemy is out of reach.
const CANTRIPS: [&str; 4] = ["Projectile_FireBolt", "Target_SacredFlame", "Projectile_RayOfFrost", "Projectile_EldritchBlast"];
/// The companions who fight from afar (Gale the wizard, Shadowheart the cleric).
const CASTERS: [&str; 2] = ["ad9af97d-75da-406a-ae13-7071c563f604", "3ed74f06-3c60-42dc-83f6-f034cb47c679"];

/// What the bot did in each running turn.
#[derive(Debug, Clone, Default)]
pub struct Combat {
    /// party members the bot acted for in their running turn, and when
    pub acted: BTreeMap<String, Instant>,
    /// turns the bot ended (so that one is not ended twice while the engine catches up)
    pub ended: BTreeMap<String, Instant>,
    /// party members sent to join the fight, and when
    pub joining: BTreeMap<String, Instant>,
    /// the count of fight events last seen, and since when it has not changed
    quiet: Option<(i64, Instant)>,
    /// party members whose bonus action was seen to in their running turn, and when it was taken (None: none taken)
    bonus: BTreeMap<String, Option<Instant>>,
}

/// The share of their hit points a character has (None when unknown or dead).
fn health(player: &Player, who: &str) -> Result<Option<(i64, f64)>, BridgeError> {
    match (player.bridge.hitpoints(who)?, player.bridge.max_hitpoints(who)?) {
        (Some(hp), Some(max)) if max > 0 && !player.bridge.is("IsDead", who)? => Ok(Some((hp, hp as f64 / max as f64))),
        _ => Ok(None),
    }
}

/// The bonus action `who` should take now (a spell and its target), if any: a healing word for an ally in danger, a
/// barbarian's rage, a fighter's second wind.
fn bonus_action(player: &mut Player, who: &str) -> Result<Option<(&'static str, String)>, BridgeError> {
    if player.bridge.has_spell(who, "Target_HealingWord")? && player.bridge.resource(who, "SpellSlot", 1)?.unwrap_or(0.0) >= 1.0 {
        let mut worst: Option<(f64, String)> = None;
        for ally in story::party(player)? {
            let Some((_, share)) = health(player, &ally)? else { continue };
            let near = same(&ally, who) || player.bridge.distance(who, &ally)?.is_some_and(|d| d <= HEAL_RANGE);
            if share <= LOW && near && worst.as_ref().is_none_or(|(w, _)| share < *w) {
                worst = Some((share, ally));
            }
        }
        if let Some((_, ally)) = worst {
            return Ok(Some(("Target_HealingWord", ally)));
        }
    }
    if player.bridge.has_spell(who, "Shout_Rage")? && player.bridge.resource(who, "Rage", 0)?.unwrap_or(0.0) >= 1.0 && !player.bridge.has_status(who, "RAGE")? {
        return Ok(Some(("Shout_Rage", who.to_string())));
    }
    if player.bridge.has_spell(who, "Shout_SecondWind")? && health(player, who)?.is_some_and(|(_, share)| share < 0.5) {
        return Ok(Some(("Shout_SecondWind", who.to_string())));
    }
    Ok(None)
}

/// The nearest living enemy of `who` within sight, and how far it is above or below `who`.
fn nearest_enemy(player: &Player, who: &str) -> Result<Option<(String, f64)>, BridgeError> {
    let mut best: Option<(f64, String)> = None;
    for c in player.bridge.characters_around(who, SIGHT)? {
        if same(&c, who) || player.state.dead.contains(guid(&c)) {
            continue;
        }
        if !player.bridge.is_enemy(who, &c)? || player.bridge.is("IsDead", &c)? {
            continue;
        }
        let d = player.bridge.distance(who, &c)?.unwrap_or(f64::MAX);
        if best.as_ref().is_none_or(|(bd, _)| d < *bd) {
            best = Some((d, c));
        }
    }
    let Some((_, enemy)) = best else { return Ok(None) };
    let height = match (player.bridge.position(who)?, player.bridge.position(&enemy)?) {
        (Some(a), Some(b)) => (b[1] - a[1]).abs(),
        _ => 0.0,
    };
    Ok(Some((enemy, height)))
}

/// A party member other than `who` who is down (0 hit points, not dead) within reach.
fn downed_ally(player: &mut Player, who: &str) -> Result<Option<String>, BridgeError> {
    for ally in story::party(player)? {
        if same(&ally, who) || player.bridge.is("IsDead", &ally)? {
            continue;
        }
        if player.bridge.hitpoints(&ally)? == Some(0) && player.bridge.distance(who, &ally)?.is_some_and(|d| d < 18.0) {
            return Ok(Some(ally));
        }
    }
    Ok(None)
}

/// The ranged spell `who` should use against an enemy `height` metres above or below it, if any: a guiding bolt while
/// a slot is left beside the one kept for healing, else a cantrip.
fn cantrip_for(player: &Player, who: &str, height: f64) -> Result<Option<&'static str>, BridgeError> {
    if player.bridge.has_spell(who, "Projectile_GuidingBolt")? && player.bridge.resource(who, "SpellSlot", 1)?.unwrap_or(0.0) >= 2.0 {
        return Ok(Some("Projectile_GuidingBolt"));
    }
    let caster = CASTERS.contains(&guid(who));
    if !caster && height < 2.5 {
        return Ok(None);
    }
    for spell in CANTRIPS {
        if player.bridge.has_spell(who, spell)? {
            return Ok(Some(spell));
        }
    }
    Ok(None)
}

/// Acts for one party member whose turn runs; the step, or None when this member needs nothing now.
fn act_for(player: &mut Player, who: &str) -> Result<Option<Step>, BridgeError> {
    if player.combat.ended.get(who).is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
        return Ok(None);
    }
    if let Some(t) = player.combat.acted.get(who) {
        if t.elapsed() < ACTION_TIME {
            return Ok(None);
        }
        player.bridge.end_turn(who)?;
        player.combat.acted.remove(who);
        player.combat.bonus.remove(who);
        player.combat.ended.insert(who.to_string(), Instant::now());
        // The engine says when the next turn starts; until then this one is taken as over.
        player.state.turns.remove(who);
        log_info!(LOG, "ended {who}'s turn");
        return Ok(Some(Step::Acted("ended a turn".into())));
    }
    match player.combat.bonus.get(who) {
        None => {
            // The member whose turn runs is taken under control, as the game does for a player (a loaded game may not).
            player.bridge.control(who)?;
            let taken = match bonus_action(player, who)? {
                Some((spell, target)) => {
                    log_info!(LOG, "{who} uses {spell} on {target}");
                    player.bridge.use_spell(who, spell, &target)?;
                    Some(Instant::now())
                }
                None => None,
            };
            player.combat.bonus.insert(who.to_string(), taken);
            if taken.is_some() {
                return Ok(Some(Step::Acted("took a bonus action".into())));
            }
        }
        Some(Some(t)) if t.elapsed() < BONUS_TIME => return Ok(None),
        Some(_) => {}
    }
    player.combat.acted.insert(who.to_string(), Instant::now());
    if let Some((o, _)) = story::objective_now(player)? {
        if o.in_combat {
            return Ok(Some(story::order(player, who, o)?));
        }
    }
    if let Some(ally) = downed_ally(player, who)? {
        log_info!(LOG, "{who} helps {ally} up");
        player.bridge.call("UseSpell", &[json!(who), json!("Target_Help"), json!(ally), json!(ally), json!(0)])?;
        return Ok(Some(Step::Acted(format!("helped {ally} up"))));
    }
    match nearest_enemy(player, who)? {
        Some((enemy, height)) => {
            match cantrip_for(player, who, height)? {
                Some(spell) => {
                    log_info!(LOG, "{who} casts {spell} at {enemy}");
                    player.bridge.use_spell(who, spell, &enemy)?;
                }
                None => {
                    log_info!(LOG, "{who} attacks {enemy}");
                    if !player.bridge.attack(who, &enemy)? {
                        log_warning!(LOG, "the engine refused the attack");
                    }
                }
            }
            Ok(Some(Step::Acted(format!("attacked {enemy}"))))
        }
        None => {
            log_info!(LOG, "no enemy in sight of {who}: ending the turn");
            player.combat.acted.remove(who);
            player.combat.bonus.remove(who);
            player.bridge.end_turn(who)?;
            player.combat.ended.insert(who.to_string(), Instant::now());
            player.state.turns.remove(who);
            Ok(Some(Step::Acted("ended a turn (no enemy in sight)".into())))
        }
    }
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
        if player.bridge.distance(&m, &ally)?.is_some_and(|d| d > 6.0) && player.combat.joining.get(&m).is_none_or(|t| t.elapsed() > Duration::from_secs(10)) {
            log_info!(LOG, "{m} joins the fight by {ally}");
            player.bridge.move_to_object(&m, &ally, "Run", "bg3bot_join")?;
            player.combat.joining.insert(m, Instant::now());
            sent = true;
        }
    }
    Ok(sent)
}

/// Whether the fight has gone without a turn starting or ending for [`STALL`] (then the quiet starts over).
fn stalled(player: &mut Player) -> bool {
    let count = player.state.fight_events;
    match player.combat.quiet {
        Some((c, since)) if c == count => {
            if since.elapsed() > STALL {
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
pub fn step(player: &mut Player, _screen: &Screen) -> Result<Option<Step>, BridgeError> {
    if join_fight(player)? {
        return Ok(Some(Step::Acted("brought the party to the fight".into())));
    }
    if player.state.turns.is_empty() && stalled(player) {
        // Whose turn runs is unknown: every party member in the fight acts (the engine refuses those whose turn it
        // is not) and ends its turn.
        log_info!(LOG, "no turn started or ended for {} s: acting for the party", STALL.as_secs());
        for m in story::party(player)? {
            if player.bridge.is("IsInCombat", &m)? {
                player.state.turns.insert(guid(&m).to_string());
            }
        }
    }
    let turns: Vec<String> = player.state.turns.iter().cloned().collect();
    player.combat.acted.retain(|c, _| turns.contains(c));
    player.combat.bonus.retain(|c, _| turns.contains(c));
    let mut any = false;
    for who in turns {
        if !player.bridge.is("IsPlayer", &who)? {
            continue;
        }
        any = true;
        if let Some(step) = act_for(player, &who)? {
            return Ok(Some(step));
        }
    }
    Ok(Some(Step::Waited(if any { "the party's actions are under way" } else { "an enemy's turn" }.into())))
}
