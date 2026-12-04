//! Combat: on each party member's turn, a bonus action if one is worth it (a healing word for an ally in danger, a
//! healing potion when in danger itself, a barbarian's rage, a fighter's second wind), then what the story needs under fire, else help a downed ally up, else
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
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.combat");

/// How far around a character enemies are looked for (an enemy may have run off; the attack walks after it).
const SIGHT: f64 = 80.0;
/// The longest an action is given before the turn is ended (it ends sooner once the game says the action is done).
const ACTION_TIME: Duration = Duration::from_secs(9);
/// How long after the game says an action is done its effect is given to land (a bolt in flight, a body falling).
const LANDING: Duration = Duration::from_millis(900);
/// The longest a bonus action is given before the turn's action (it goes on sooner once the action is done).
const BONUS_TIME: Duration = Duration::from_millis(3000);
/// Below this share of their hit points, an ally is healed (or a fighter catches their second wind).
const LOW: f64 = 0.35;
/// How far a healing word reaches.
const HEAL_RANGE: f64 = 18.0;
/// How near the undead a cleric's turning reaches.
const TURN_RANGE: f64 = 9.0;
/// How far the enemies the party focuses on may be (the weakest among them is struck first).
const FOCUS: f64 = 20.0;
/// How far a spell strikes from (a cantrip's or a guiding bolt's 18 m).
const SPELL_RANGE: f64 = 18.0;
/// How far a member walks in a fight's turn before striking (a turn's movement is 9 m).
const COMBAT_WALK: f64 = 8.0;
/// How long a fight may go without a turn starting or ending before the bot acts for every party member in it (a
/// game loaded in the middle of a party member's turn tells nothing of that turn, and the HUD may not show it either;
/// an enemy's turn can take a while).
const STALL: Duration = Duration::from_secs(45);
/// Ranged cantrips, best first: cast by casters, and by anyone whose enemy is out of reach.
const CANTRIPS: [&str; 4] = ["Projectile_FireBolt", "Target_SacredFlame", "Projectile_RayOfFrost", "Projectile_EldritchBlast"];
/// The companions who fight from afar (Gale the wizard, Shadowheart the cleric).
const CASTERS: [&str; 2] = ["ad9af97d-75da-406a-ae13-7071c563f604", "3ed74f06-3c60-42dc-83f6-f034cb47c679"];

/// What the bot did in each running turn.
#[derive(Debug, Clone, Default)]
pub struct Combat {
    /// party members the bot acted for in their running turn: when, the newest event then, and since when the game
    /// says the action is done
    pub acted: BTreeMap<String, (Instant, i64, Option<Instant>)>,
    /// turns the bot ended (so that one is not ended twice while the engine catches up)
    pub ended: BTreeMap<String, Instant>,
    /// party members sent to join the fight, and when
    pub joining: BTreeMap<String, Instant>,
    /// the count of fight events last seen, and since when it has not changed
    quiet: Option<(i64, Instant)>,
    /// party members who cast hold person in this fight (by GUID)
    pub held: std::collections::BTreeSet<String>,
    /// party members who turned the undead in this fight (by GUID: once a fight, the undead that resist it go on
    /// resisting)
    pub turned: std::collections::BTreeSet<String>,
    /// party members who summoned their spiritual weapon in this fight (by GUID)
    pub summoned: std::collections::BTreeSet<String>,
    /// the enemies struck at in this fight (if the party falls, they are too strong for it)
    pub foes: std::collections::BTreeSet<String>,
    /// party members walking nearer an enemy in their turn: since when, where last seen, when last seen moving, and the
    /// strike to take once there
    closing: BTreeMap<String, (Instant, Pos, Instant, Strike)>,
    /// party members whose bonus action was seen to in their running turn, and when it was taken with the newest event
    /// then (None: none taken)
    bonus: BTreeMap<String, Option<(Instant, i64)>>,
    /// downed party members someone went to help up, and when (by GUID: one helper is enough)
    helped: BTreeMap<String, Instant>,
    /// how many strikes each party member took in its running turn (an action left over is another strike)
    strikes: BTreeMap<String, u32>,
    /// fighters who surged in this fight (by GUID: an action surge comes back with a short rest)
    pub surged: std::collections::BTreeSet<String>,
}

/// The share of their hit points a character has (None when unknown or dead).
fn health(player: &Player, who: &str) -> Result<Option<(i64, f64)>, BridgeError> {
    match (player.bridge.hitpoints(who)?, player.bridge.max_hitpoints(who)?) {
        (Some(hp), Some(max)) if max > 0 && !player.bridge.is("IsDead", who)? => Ok(Some((hp, hp as f64 / max as f64))),
        _ => Ok(None),
    }
}

/// A bonus action.
#[derive(Debug, Clone, PartialEq)]
enum Bonus {
    /// a spell on a target
    Spell(&'static str, String),
    /// a healing potion to drink (the item)
    Drink(String),
}

/// The healing potions, best first (their templates).
const POTIONS: [&str; 3] = [
    "CONS_Potion_Healing_A_Supreme_7d78f227-e8d4-486d-8121-25cf0bee751d",
    "CONS_Potion_Healing_A_Greater_e3b95c96-dc26-40fe-bfc0-baa05e1abd20",
    "CONS_Potion_Healing_A_d47006e9-8a51-453d-b200-9e0d42e9bbab",
];

/// Below this share of their hit points, a party member with no healing coming drinks a potion.
const DRINK: f64 = 0.3;

/// The bonus action `who` should take now, if any: a healing word for an ally in danger, a healing potion when in
/// danger itself, a barbarian's rage, a fighter's second wind.
fn bonus_action(player: &mut Player, who: &str) -> Result<Option<Bonus>, BridgeError> {
    let spell = bonus_spell(player, who)?;
    let healing = spell.as_ref().is_some_and(|(s, _)| *s == "Target_HealingWord");
    if !healing && health(player, who)?.is_some_and(|(_, share)| share <= DRINK) {
        for potion in POTIONS {
            if let Some(item) = player.bridge.item_in_inventory(potion, who)? {
                return Ok(Some(Bonus::Drink(item)));
            }
        }
    }
    Ok(spell.map(|(spell, target)| Bonus::Spell(spell, target)))
}

/// The bonus spell `who` should cast now (a spell and its target), if any.
fn bonus_spell(player: &mut Player, who: &str) -> Result<Option<(&'static str, String)>, BridgeError> {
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
    if player.bridge.resource(who, "Rage", 0)?.unwrap_or(0.0) >= 1.0 && !player.bridge.has_status(who, "RAGE")? && !player.bridge.has_status(who, "RAGE_FRENZY")? {
        // A barbarian's rage (a berserker's is a frenzy).
        for rage in ["Shout_Rage_Frenzy", "Shout_Rage"] {
            if player.bridge.has_spell(who, rage)? {
                return Ok(Some((rage, who.to_string())));
            }
        }
    }
    if !player.combat.summoned.contains(guid(who)) && player.bridge.has_spell(who, "Target_SpiritualWeapon")? && player.bridge.resource(who, "SpellSlot", 2)?.unwrap_or(0.0) >= 1.0 {
        // A spiritual weapon fights beside the cleric for the rest of the fight: summoned once, by the nearest enemy.
        if let Some((enemy, _)) = nearest_enemy(player, who)? {
            player.combat.summoned.insert(guid(who).to_string());
            return Ok(Some(("Target_SpiritualWeapon", enemy)));
        }
    }
    if player.bridge.has_spell(who, "Shout_SecondWind")? && health(player, who)?.is_some_and(|(_, share)| share < 0.5) {
        return Ok(Some(("Shout_SecondWind", who.to_string())));
    }
    if !player.combat.surged.contains(guid(who)) && player.bridge.has_spell(who, "Shout_ActionSurge")? {
        // A fighter's action surge (a second action this turn), once the enemy is in reach of its blows.
        if let Some((enemy, _)) = nearest_enemy(player, who)? {
            if player.bridge.distance(who, &enemy)?.is_some_and(|d| d <= COMBAT_WALK + 1.5) {
                player.combat.surged.insert(guid(who).to_string());
                return Ok(Some(("Shout_ActionSurge", who.to_string())));
            }
        }
    }
    Ok(None)
}

/// The nearest living enemy of `who` within sight, and how far it is above or below `who`.
fn nearest_enemy(player: &Player, who: &str) -> Result<Option<(String, f64)>, BridgeError> {
    // The weakest enemy in reach (the party's blows go to one enemy at a time, which falls sooner), else the nearest.
    let mut nearest: Option<(f64, String)> = None;
    let mut unseen: Option<(f64, String)> = None;
    let mut weakest: Option<(i64, f64, String)> = None;
    for c in player.bridge.characters_around(who, SIGHT)? {
        if same(&c, who) || player.state.dead.contains(guid(&c)) {
            continue;
        }
        if !player.bridge.is_enemy(who, &c)? || player.bridge.is("IsDead", &c)? {
            continue;
        }
        let d = player.bridge.distance(who, &c)?.unwrap_or(f64::MAX);
        if unseen.as_ref().is_none_or(|(bd, _)| d < *bd) {
            unseen = Some((d, c.clone()));
        }
        // One out of sight (behind a wall, outside a window) cannot be struck: left for those in sight.
        if player.bridge.query("CanSee", &[json!(who), json!(c), serde_json::Value::Null])?.and_then(|a| a.get(2).and_then(serde_json::Value::as_i64)) != Some(1) {
            continue;
        }
        if nearest.as_ref().is_none_or(|(bd, _)| d < *bd) {
            nearest = Some((d, c.clone()));
        }
        if d <= FOCUS {
            let hp = player.bridge.hitpoints(&c)?.unwrap_or(i64::MAX);
            if weakest.as_ref().is_none_or(|(bh, bd, _)| hp < *bh || (hp == *bh && d < *bd)) {
                weakest = Some((hp, d, c));
            }
        }
    }
    // (With none in sight, the nearest out of sight: walked towards.)
    let Some(enemy) = weakest.map(|(_, _, c)| c).or(nearest.map(|(_, c)| c)).or(unseen.map(|(_, c)| c)) else { return Ok(None) };
    // One put to sleep is left to it while another stands (a blow wakes it): the nearest that is awake instead.
    let enemy = if player.bridge.has_status(&enemy, "SLEEP")? {
        let mut awake: Option<(f64, String)> = None;
        for (c, d) in enemies_near(player, who, SIGHT)? {
            if awake.as_ref().is_none_or(|(best, _)| d < *best) && !player.bridge.has_status(&c, "SLEEP")? {
                awake = Some((d, c));
            }
        }
        awake.map_or(enemy, |(_, c)| c)
    } else {
        enemy
    };
    let height = match (player.bridge.position(who)?, player.bridge.position(&enemy)?) {
        (Some(a), Some(b)) => (b[1] - a[1]).abs(),
        _ => 0.0,
    };
    Ok(Some((enemy, height)))
}

/// The living enemies within `radius` of `who`, with their distances.
fn enemies_near(player: &Player, who: &str, radius: f64) -> Result<Vec<(String, f64)>, BridgeError> {
    let mut out = Vec::new();
    for c in player.bridge.characters_around(who, radius)? {
        if same(&c, who) || player.state.dead.contains(guid(&c)) || !player.bridge.is_enemy(who, &c)? || player.bridge.is("IsDead", &c)? {
            continue;
        }
        let d = player.bridge.distance(who, &c)?.unwrap_or(f64::MAX);
        out.push((c, d));
    }
    Ok(out)
}

/// The most hit points an enemy may have to fall to a wizard's sleep (the spell's own limit).
const SLEEP_MOST: i64 = 24;
/// The least hit points an enemy has to be worth putting to sleep.
const SLEEP_LEAST: i64 = 8;
/// How many enemies in reach make a crowd worth thinning with sleep.
const SLEEP_CROWD: usize = 3;
/// How many strikes a party member takes in one turn at most (its action, an action surge, an extra attack).
const MAX_STRIKES: u32 = 3;

/// Names of the undead (turned by a cleric).
const UNDEAD: [&str; 6] = ["Ghoul", "Ghast", "Skeleton", "Zombie", "Undead", "Wight"];
/// Names of humanoids (held by a cleric's hold person).
const HUMANOIDS: [&str; 8] = ["Gith", "Bandit", "Cultist", "Drow", "Duergar", "Zhent", "Human", "Goblin"];

/// Whether an enemy's name says it is undead.
fn undead(name: &str) -> bool {
    UNDEAD.iter().any(|u| name.contains(u))
}

/// A spell that takes enemies out of the fight, when one is worth it: a cleric's turn undead when the undead press
/// close (once a fight), a cleric's hold person on the strongest humanoid in reach (once a fight; the undead are not
/// held, whatever their name says: a cultist's ghoul is no person).
fn control_spell(player: &mut Player, who: &str) -> Result<Option<(&'static str, String)>, BridgeError> {
    if !player.combat.turned.contains(guid(who)) && player.bridge.has_spell(who, "Shout_TurnUndead")? && player.bridge.resource(who, "ChannelDivinity", 0)?.unwrap_or(0.0) >= 1.0 {
        let near = enemies_near(player, who, TURN_RANGE)?.into_iter().filter(|(c, _)| undead(c)).count();
        if near >= 2 {
            player.combat.turned.insert(guid(who).to_string());
            return Ok(Some(("Shout_TurnUndead", who.to_string())));
        }
    }
    if player.bridge.has_spell(who, "Target_Sleep")? && player.bridge.resource(who, "SpellSlot", 1)?.unwrap_or(0.0) >= 1.0 {
        // A wizard's sleep takes an enemy of little life out of the fight for two rounds: worth a slot against a
        // crowd, on the one with the most life that can sleep (the undead cannot; one nearly dead is struck down).
        let near = enemies_near(player, who, SPELL_RANGE)?;
        if near.len() >= SLEEP_CROWD {
            let mut best: Option<(i64, String)> = None;
            for (c, _) in near {
                let hp = player.bridge.hitpoints(&c)?.unwrap_or(0);
                if undead(&c) || !(SLEEP_LEAST..=SLEEP_MOST).contains(&hp) || player.bridge.has_status(&c, "SLEEP")? {
                    continue;
                }
                if best.as_ref().is_none_or(|(h, _)| hp > *h) {
                    best = Some((hp, c));
                }
            }
            if let Some((_, target)) = best {
                return Ok(Some(("Target_Sleep", target)));
            }
        }
    }
    if !player.combat.held.contains(guid(who)) && player.bridge.has_spell(who, "Target_HoldPerson")? && player.bridge.resource(who, "SpellSlot", 2)?.unwrap_or(0.0) >= 1.0 {
        let mut strongest: Option<(i64, String)> = None;
        for (c, _) in enemies_near(player, who, SPELL_RANGE)? {
            if !HUMANOIDS.iter().any(|h| c.contains(h)) || undead(&c) {
                continue;
            }
            let level = player.bridge.level(&c)?.unwrap_or(0);
            if strongest.as_ref().is_none_or(|(l, _)| level > *l) {
                strongest = Some((level, c));
            }
        }
        if let Some((_, target)) = strongest {
            player.combat.held.insert(guid(who).to_string());
            return Ok(Some(("Target_HoldPerson", target)));
        }
    }
    Ok(None)
}

/// How long a downed party member someone went to help is left to that helper (the help takes a moment to land).
const HELP_TIME: Duration = Duration::from_secs(10);

/// A party member other than `who` who is down (0 hit points, not dead) within reach, and whom nobody is helping
/// up already.
fn downed_ally(player: &mut Player, who: &str) -> Result<Option<String>, BridgeError> {
    for ally in story::party(player)? {
        if same(&ally, who) || player.bridge.is("IsDead", &ally)? || player.combat.helped.get(guid(&ally)).is_some_and(|t| t.elapsed() < HELP_TIME) {
            continue;
        }
        if player.bridge.hitpoints(&ally)? == Some(0) && player.bridge.distance(who, &ally)?.is_some_and(|d| d < 18.0) {
            return Ok(Some(ally));
        }
    }
    Ok(None)
}

/// Spells that strike from afar with a spell slot, best first: the spell, the slot's level, and how many slots of that
/// level are kept back (a cleric keeps one for a healing word).
const SLOT_SPELLS: [(&str, i64, f64); 3] = [("Projectile_ScorchingRay", 2, 0.0), ("Projectile_MagicMissile", 1, 0.0), ("Projectile_GuidingBolt", 1, 1.0)];

/// The ranged spell `who` should use against an enemy `height` metres above or below it, if any: a damaging spell while
/// its slots last (a fight is won by its first rounds), else a cantrip.
fn cantrip_for(player: &Player, who: &str, height: f64) -> Result<Option<&'static str>, BridgeError> {
    for (spell, level, kept) in SLOT_SPELLS {
        if player.bridge.has_spell(who, spell)? && player.bridge.resource(who, "SpellSlot", level)?.unwrap_or(0.0) >= kept + 1.0 {
            return Ok(Some(spell));
        }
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
    if player.combat.closing.contains_key(who) {
        return close_in(player, who);
    }
    if let Some(&(t, seq, done)) = player.combat.acted.get(who) {
        let cast = player.state.casts.get(guid(who)).is_some_and(|&c| c > seq);
        let done = match (done, cast) {
            (Some(d), _) => Some(d),
            (None, true) => {
                player.combat.acted.insert(who.to_string(), (t, seq, Some(Instant::now())));
                Some(Instant::now())
            }
            (None, false) => None,
        };
        let landed = done.is_some_and(|d| d.elapsed() >= LANDING);
        if !landed && t.elapsed() < ACTION_TIME {
            return Ok(None);
        }
        // An action left over (a fighter's surge, a second attack): another strike before the turn ends.
        let strikes = player.combat.strikes.get(who).copied().unwrap_or(0);
        if landed
            && strikes < MAX_STRIKES
            && (player.bridge.resource(who, "ActionPoint", 0)?.unwrap_or(0.0) >= 1.0 || player.bridge.has_status(who, "EXTRA_ATTACK")?)
            && nearest_enemy(player, who)?.is_some()
        {
            player.combat.strikes.insert(who.to_string(), strikes + 1);
            player.combat.acted.remove(who);
            return Ok(None);
        }
        player.bridge.end_turn(who)?;
        player.combat.acted.remove(who);
        player.combat.strikes.remove(who);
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
                Some(Bonus::Spell(spell, target)) => {
                    log_info!(LOG, "{who} uses {spell} on {target}");
                    player.bridge.use_spell(who, spell, &target)?;
                    Some((Instant::now(), player.state.cursor))
                }
                Some(Bonus::Drink(item)) => {
                    log_info!(LOG, "{who} drinks a healing potion");
                    player.bridge.use_item(who, &item, "bg3bot_drink")?;
                    Some((Instant::now(), player.state.cursor))
                }
                None => None,
            };
            player.combat.bonus.insert(who.to_string(), taken);
            if taken.is_some() {
                return Ok(Some(Step::Acted("took a bonus action".into())));
            }
        }
        Some(Some((t, seq))) => {
            let done = player.state.casts.get(guid(who)).is_some_and(|&c| c > *seq);
            if t.elapsed() < LANDING || (!done && t.elapsed() < BONUS_TIME) {
                return Ok(None);
            }
        }
        Some(None) => {}
    }
    player.combat.acted.insert(who.to_string(), (Instant::now(), player.state.cursor, None));
    if let Some((o, _)) = story::objective_now(player)? {
        if o.in_combat {
            return Ok(Some(story::order(player, who, o)?));
        }
    }
    if let Some(ally) = downed_ally(player, who)? {
        player.combat.helped.insert(guid(&ally).to_string(), Instant::now());
        log_info!(LOG, "{who} helps {ally} up");
        player.bridge.call("UseSpell", &[json!(who), json!("Target_Help"), json!(ally), json!(ally), json!(0)])?;
        return Ok(Some(Step::Acted(format!("helped {ally} up"))));
    }
    if let Some((spell, target)) = control_spell(player, who)? {
        log_info!(LOG, "{who} casts {spell} on {target}");
        player.bridge.use_spell(who, spell, &target)?;
        return Ok(Some(Step::Acted(format!("cast {spell}"))));
    }
    match nearest_enemy(player, who)? {
        Some((enemy, height)) => {
            player.combat.foes.insert(enemy.clone());
            let strike = match cantrip_for(player, who, height)? {
                Some(spell) => Strike::Cast(spell, enemy.clone()),
                None => Strike::Melee(enemy.clone()),
            };
            let d = player.bridge.distance(who, &enemy)?.unwrap_or(f64::MAX);
            if d <= strike.range() {
                strike.perform(player, who)?;
                return Ok(Some(Step::Acted(format!("struck at {enemy}"))));
            }
            // Out of reach this turn (a fight's walk is short, and the engine refuses a strike from too far): a
            // walk nearer first, the strike once there if it is then in reach.
            let (Some(from), Some(to)) = (player.bridge.position(who)?, player.bridge.position(&enemy)?) else { return Ok(Some(Step::Waited("nowhere to go".into()))) };
            let walk = (d - strike.range() + 2.5).clamp(2.0, COMBAT_WALK);
            let k = walk / d;
            let near = [from[0] + (to[0] - from[0]) * k, from[1], from[2] + (to[2] - from[2]) * k];
            // (Only to a spot the engine places on the ground near the walker: one it does not is open air over some
            // floor far below, where the engine would put the walker at once.)
            // By the level's map where there is one (the way round a wall or up a slope), else straight at the enemy.
            let by_map = story::chart::approach(player, who, to, walk)?;
            let straight = if by_map.is_some() { None } else { player.bridge.valid_position(near, 2.0, who)?.filter(|p| (p[1] - from[1]).abs() < 4.0) };
            let Some(at) = by_map.or(straight) else {
                log_info!(LOG, "{who} finds no ground to walk on towards {enemy}: ending the turn");
                player.combat.acted.remove(who);
                player.combat.bonus.remove(who);
                player.bridge.end_turn(who)?;
                player.combat.ended.insert(who.to_string(), Instant::now());
                player.state.turns.remove(who);
                return Ok(Some(Step::Acted("ended a turn (no ground towards the enemy)".into())));
            };
            log_info!(LOG, "{who} walks {walk:.0} m towards {enemy} ({d:.0} m away)");
            player.bridge.move_to(who, at, "Run", "bg3bot_close_in")?;
            player.combat.closing.insert(who.to_string(), (Instant::now(), from, Instant::now(), strike));
            Ok(Some(Step::Acted(format!("walked towards {enemy}"))))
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

/// A strike at an enemy.
#[derive(Debug, Clone, PartialEq)]
pub enum Strike {
    /// a spell from afar (a cantrip, a guiding bolt)
    Cast(&'static str, String),
    /// a weapon's blow (the engine walks the striker the last metres)
    Melee(String),
}

impl Strike {
    /// How far the striker may be from the enemy for the strike to be taken this turn.
    fn range(&self) -> f64 {
        match self {
            Strike::Cast(..) => SPELL_RANGE,
            Strike::Melee(_) => COMBAT_WALK + 1.5,
        }
    }

    /// Takes the strike.
    fn perform(&self, player: &mut Player, who: &str) -> Result<(), BridgeError> {
        match self {
            Strike::Cast(spell, enemy) => {
                log_info!(LOG, "{who} casts {spell} at {enemy}");
                player.bridge.use_spell(who, spell, enemy)?;
            }
            Strike::Melee(enemy) => {
                log_info!(LOG, "{who} attacks {enemy}");
                if !player.bridge.attack(who, enemy)? {
                    log_warning!(LOG, "the engine refused the attack");
                }
            }
        }
        Ok(())
    }
}

/// Goes on with a member walking nearer an enemy: once it stops (or after a while), the strike if the enemy is now in
/// reach; the step, or None when the walk goes on.
fn close_in(player: &mut Player, who: &str) -> Result<Option<Step>, BridgeError> {
    let Some((since, last, moved, strike)) = player.combat.closing.get(who).cloned() else { return Ok(None) };
    let at = player.bridge.position(who)?.unwrap_or(last);
    if flat_distance(at, last) > 0.2 {
        player.combat.closing.insert(who.to_string(), (since, at, Instant::now(), strike));
        return Ok(Some(Step::Waited("walking nearer".into())));
    }
    if moved.elapsed() < Duration::from_millis(700) && since.elapsed() < Duration::from_secs(8) {
        return Ok(Some(Step::Waited("walking nearer".into())));
    }
    player.combat.closing.remove(who);
    let enemy = match &strike {
        Strike::Cast(_, e) | Strike::Melee(e) => e.clone(),
    };
    if player.bridge.distance(who, &enemy)?.is_some_and(|d| d <= strike.range()) && !player.bridge.is("IsDead", &enemy)? {
        strike.perform(player, who)?;
        player.combat.acted.insert(who.to_string(), (Instant::now(), player.state.cursor, None));
        return Ok(Some(Step::Acted(format!("struck at {enemy}"))));
    }
    Ok(Some(Step::Acted("walked nearer".into())))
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
        if let Some((enemy, _)) = nearest_enemy(player, &m)? {
            if player.bridge.distance(&m, &enemy)?.is_some_and(|d| d <= SPELL_RANGE) {
                if let Some(spell) = CANTRIPS.iter().copied().find(|s| player.bridge.has_spell(&m, s).unwrap_or(false)) {
                    log_info!(LOG, "{m} joins the fight: {spell} at {enemy}");
                    player.bridge.use_spell(&m, spell, &enemy)?;
                    sent = true;
                    continue;
                }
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
/// spiritual weapon: its turn is the party's to take, and the fight waits on it).
fn ours(player: &Player, who: &str) -> Result<bool, BridgeError> {
    Ok(player.bridge.is("IsPlayer", who)? || (player.bridge.is("IsSummon", who)? && player.bridge.in_party(who)?))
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
pub fn step(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    if join_fight(player)? {
        return Ok(Some(Step::Acted("brought the party to the fight".into())));
    }
    // The HUD's End Turn button is enabled exactly while the character under control has its turn (the game hands
    // control to the party member whose turn it is): a turn the events did not tell of (a game loaded mid-fight).
    if screen.named("EndTurnButton").is_some_and(|b| b.enabled == Some(true)) {
        if let Some(current) = player.bridge.host_character()? {
            let current = guid(&current).to_string();
            let just_ended = player.combat.ended.get(&current).is_some_and(|t| t.elapsed() < Duration::from_secs(5));
            if !player.state.turns.contains(&current) && !just_ended {
                log_info!(LOG, "the HUD shows {current}'s turn");
                player.state.turns.insert(current.clone());
            }
            if player.combat.ended.get(&current).is_some_and(|t| t.elapsed() > Duration::from_secs(3) && t.elapsed() < Duration::from_secs(15)) {
                // Ended, and the turn still runs: a summon of the party's shares it (the fight waits on it).
                for s in party_summons(player)? {
                    if !player.state.turns.contains(&s) && !player.combat.ended.get(&s).is_some_and(|t| t.elapsed() < Duration::from_secs(10)) {
                        log_info!(LOG, "the turn waits on the party's summon {s}");
                        player.state.turns.insert(s);
                    }
                }
            }
        }
    }
    let mut party_turn = false;
    for who in player.state.turns.clone() {
        party_turn |= ours(player, &who)?;
    }
    if !party_turn && stalled(player) {
        // Whose turn runs is unknown: every party member in the fight acts (the engine refuses those whose turn it
        // is not) and ends its turn.
        log_info!(LOG, "no turn started or ended for {} s: acting for the party", STALL.as_secs());
        for m in story::party(player)? {
            if player.bridge.is("IsInCombat", &m)? {
                player.state.turns.insert(guid(&m).to_string());
            }
        }
        // The party's summons too (a turn of theirs holds the fight up just the same).
        for c in party_summons(player)? {
            player.state.turns.insert(c);
        }
    }
    let turns: Vec<String> = player.state.turns.iter().cloned().collect();
    player.combat.acted.retain(|c, _| turns.contains(c));
    player.combat.strikes.retain(|c, _| turns.contains(c));
    player.combat.bonus.retain(|c, _| turns.contains(c));
    player.combat.closing.retain(|c, _| turns.contains(c));
    let mut any = false;
    for who in turns {
        if !ours(player, &who)? {
            continue;
        }
        any = true;
        if let Some(step) = act_for(player, &who)? {
            return Ok(Some(step));
        }
    }
    Ok(Some(Step::Waited(if any { "the party's actions are under way" } else { "an enemy's turn" }.into())))
}
