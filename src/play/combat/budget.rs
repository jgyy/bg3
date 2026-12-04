//! A fight's bookkeeping: what each spell costs, and what each party member has spent since its rests.
//!
//! The story's calls make a character cast or strike without the engine charging for it (no action point, no spell
//! slot, as measured: a cleric's slots stayed full through a fight of guiding bolts), as the story's own scenes need.
//! A player's game does charge. So the bot keeps the count a player's game would and plays by it. What a spell costs
//! is in the game's own data ([`crate::map::stats`]: `UseCosts`, `Cooldown`): an action or a bonus action (the turn's
//! to give, see [`super::Turn`]), a spell slot of a level, a rage or a channel divinity, and how often it may be used.
//! What comes back with a rest is written down here as it is spent, and what is left of each is what the game says
//! the character has, less what is written down. A short rest clears what a short rest brings back, a long rest
//! everything. The count is kept across runs (a bot started again does not find its casters fresh).

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::bridge::osi::guid;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::map::stats::{self, Stats};
use crate::play::Player;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.budget");

/// The files of the game's data that describe spells.
const SPELL_FILES: [&str; 9] =
    ["Spell_Target.txt", "Spell_Shout.txt", "Spell_Projectile.txt", "Spell_Zone.txt", "Spell_Rush.txt", "Spell_Throw.txt", "Spell_Teleportation.txt", "Spell_Wall.txt", "Spell_ProjectileStrike.txt"];
/// Costs the turn itself counts, or the engine does (the metres walked, the reactions it takes by itself).
const NOT_KEPT: [&str; 4] = ["ActionPoint", "BonusActionPoint", "Movement", "ReactionActionPoint"];
/// The resources a short rest brings back (the others come back with a long rest).
const SHORT_REST: [&str; 6] = ["ChannelDivinity", "SuperiorityDie", "KiPoint", "WarlockSpellSlot", "ChannelOath", "WildShape"];
/// What a spell that may be used once a short rest is written down under, before its name.
const ONCE_SHORT: &str = "short:";
/// What a spell that may be used once a long rest is written down under, before its name.
const ONCE_LONG: &str = "long:";

/// How often a spell may be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cooldown {
    /// as often as it is paid for
    #[default]
    None,
    /// once a turn
    Turn,
    /// once a fight
    Combat,
    /// once between short rests
    ShortRest,
    /// once between long rests
    LongRest,
}

/// What a spell costs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cost {
    /// whether it takes the turn's action
    pub action: bool,
    /// whether it takes the turn's bonus action
    pub bonus: bool,
    /// the level of the spell slot it takes, if any
    pub slot: Option<i64>,
    /// what else it takes (a rage, a channel divinity), by the game's names
    pub other: Vec<String>,
    /// how often it may be used
    pub cooldown: Cooldown,
    /// how far it reaches, in metres, when the data says so in metres
    pub range: Option<f64>,
}

impl Cost {
    /// A plain action (what something the data does not know is taken to cost).
    pub fn action() -> Cost {
        Cost { action: true, ..Cost::default() }
    }

    /// What `spell` costs by the game's data.
    fn read(stats: &Stats, spell: &str) -> Cost {
        if !stats.has(spell) {
            return Cost::action();
        }
        let mut cost = Cost::default();
        for part in stats.field(spell, "UseCosts").unwrap_or("").split(';') {
            let mut words = part.trim().split(':').map(str::trim);
            match words.next() {
                Some("ActionPoint") => cost.action = true,
                Some("BonusActionPoint") => cost.bonus = true,
                // (`SpellSlotsGroup:1:1:2`: one slot of level 2.)
                Some("SpellSlotsGroup") | Some("SpellSlot") => cost.slot = words.next_back().and_then(|level| level.parse().ok()),
                Some(name) if !name.is_empty() && !NOT_KEPT.contains(&name) => cost.other.push(name.to_string()),
                _ => {}
            }
        }
        cost.cooldown = match stats.field(spell, "Cooldown").unwrap_or("") {
            "OncePerTurn" | "OncePerTurnNoRealtime" => Cooldown::Turn,
            "OncePerCombat" => Cooldown::Combat,
            "OncePerShortRest" | "OncePerShortRestPerItem" => Cooldown::ShortRest,
            "OncePerRest" | "OncePerRestPerItem" => Cooldown::LongRest,
            _ => Cooldown::None,
        };
        cost.range = stats.field(spell, "TargetRadius").and_then(|r| r.parse().ok());
        cost
    }

    /// What it is written down under in the ledger: its slot, what else it takes, and its own name when it may be
    /// used once a rest.
    fn keys(&self, spell: &str) -> Vec<String> {
        let mut keys: Vec<String> = self.slot.map(|level| format!("SpellSlot{level}")).into_iter().chain(self.other.iter().cloned()).collect();
        match self.cooldown {
            Cooldown::ShortRest => keys.push(format!("{ONCE_SHORT}{spell}")),
            Cooldown::LongRest => keys.push(format!("{ONCE_LONG}{spell}")),
            _ => {}
        }
        keys
    }
}

/// What the game's spells cost, read from its data when first asked.
#[derive(Debug, Clone, Default)]
pub struct Costs {
    /// the spells' data, once read
    stats: Option<Stats>,
}

impl Costs {
    /// Reads the game's data from `game_dir`, the first time it is asked.
    pub fn load(&mut self, game_dir: Option<&Path>) {
        if self.stats.is_none() {
            let read = game_dir.map(|dir| stats::read(dir, &SPELL_FILES)).unwrap_or_default();
            log_info!(LOG, "{} spells and actions in the game's data", read.len());
            self.stats = Some(read);
        }
    }

    /// What `spell` costs (an action, for something the data do not know or before they are read).
    pub fn of(&self, spell: &str) -> Cost {
        self.stats.as_ref().map_or_else(Cost::action, |stats| Cost::read(stats, spell))
    }
}

/// What the party spent since its rests.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Ledger {
    /// what each party member (by GUID) spent, by what it is written down under
    #[serde(default)]
    pub spent: BTreeMap<String, BTreeMap<String, u32>>,
}

impl Ledger {
    /// How many of what is written down under `key` `who` spent since the rest that brings it back.
    pub fn spent(&self, who: &str, key: &str) -> u32 {
        self.spent.get(guid(who)).and_then(|m| m.get(key)).copied().unwrap_or(0)
    }

    /// Writes down what `spell` cost `who`.
    pub fn charge(&mut self, who: &str, cost: &Cost, spell: &str) {
        for key in cost.keys(spell) {
            *self.spent.entry(guid(who).to_string()).or_default().entry(key).or_insert(0) += 1;
        }
    }

    /// Takes what `spell` cost `who` back off the count (the game refused it: it did not happen).
    pub fn refund(&mut self, who: &str, cost: &Cost, spell: &str) {
        for key in cost.keys(spell) {
            if let Some(n) = self.spent.get_mut(guid(who)).and_then(|m| m.get_mut(&key)) {
                *n = n.saturating_sub(1);
            }
        }
    }

    /// A short rest: what it brings back is no longer spent.
    pub fn short_rest(&mut self) {
        for spent in self.spent.values_mut() {
            spent.retain(|key, _| !key.starts_with(ONCE_SHORT) && !SHORT_REST.contains(&key.as_str()));
        }
    }

    /// A long rest: nothing is spent any more; a partial one (the camp's supplies fell short) brings half back.
    pub fn long_rest(&mut self, partial: bool) {
        if !partial {
            self.spent.clear();
            return;
        }
        self.short_rest();
        for spent in self.spent.values_mut() {
            for n in spent.values_mut() {
                *n = n.div_ceil(2);
            }
        }
    }
}

/// The highest level spell slots come in.
const TOP_SLOT: i64 = 6;

/// What `who` pays for `spell` out of what its rests gave it (the turn's action and bonus action are the turn's to
/// count), or None when it cannot: the cost, with the slot it takes (one of the spell's own level while more than
/// `keep` of those are left, held back for something else; else the lowest higher one left, as a player casts a
/// spell from a higher slot when the lower are gone).
pub fn payable(player: &Player, who: &str, spell: &str, cost: &Cost, keep: f64) -> Result<Option<Cost>, BridgeError> {
    let ledger = &player.combat.ledger;
    let mut cost = cost.clone();
    if let Some(level) = cost.slot {
        let mut from = None;
        for slot in level..=TOP_SLOT {
            let has = player.bridge.resource(who, "SpellSlot", slot)?.unwrap_or(0.0);
            if has <= 0.0 && slot > level {
                break;
            }
            if has - f64::from(ledger.spent(who, &format!("SpellSlot{slot}"))) >= 1.0 + if slot == level { keep } else { 0.0 } {
                from = Some(slot);
                break;
            }
        }
        if from.is_none() {
            return Ok(None);
        }
        cost.slot = from;
    }
    for name in &cost.other {
        let has = player.bridge.resource(who, name, 0)?.unwrap_or(0.0);
        if has - f64::from(ledger.spent(who, name)) < 1.0 {
            return Ok(None);
        }
    }
    let free = match cost.cooldown {
        Cooldown::ShortRest => ledger.spent(who, &format!("{ONCE_SHORT}{spell}")) == 0,
        Cooldown::LongRest => ledger.spent(who, &format!("{ONCE_LONG}{spell}")) == 0,
        _ => true,
    };
    Ok(free.then_some(cost))
}

/// The spell slots `who` has left, all levels together, and how many it has when rested.
pub fn slots(player: &Player, who: &str) -> Result<(f64, f64), BridgeError> {
    let (mut left, mut full) = (0.0, 0.0);
    for level in 1..=TOP_SLOT {
        let has = player.bridge.resource(who, "SpellSlot", level)?.unwrap_or(0.0);
        if has <= 0.0 {
            break;
        }
        full += has;
        left += (has - f64::from(player.combat.ledger.spent(who, &format!("SpellSlot{level}")))).max(0.0);
    }
    Ok((left, full))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's data for a few spells.
    fn stats() -> Stats {
        let mut stats = Stats::default();
        stats.parse(
            r#"
new entry "Target_MainHandAttack"
data "UseCosts" "ActionPoint:1"
data "TargetRadius" "MeleeMainWeaponRange"

new entry "Target_FrenziedStrike"
using "Target_MainHandAttack"
data "Cooldown" "OncePerTurn"
data "UseCosts" "BonusActionPoint:1"

new entry "Target_SpiritualWeapon"
data "TargetRadius" "18"
data "UseCosts" "BonusActionPoint:1;SpellSlotsGroup:1:1:2"

new entry "Shout_Rage_Frenzy"
data "UseCosts" "BonusActionPoint:1;Rage:1"

new entry "Shout_TurnUndead"
data "UseCosts" "ActionPoint:1; ChannelDivinity:1;"

new entry "Shout_ActionSurge"
data "Cooldown" "OncePerShortRest"
data "UseCosts" ""

new entry "Shout_Dash"
data "UseCosts" "ActionPoint:1	"
"#,
        );
        stats
    }

    #[test]
    fn a_spell_s_cost_is_read_from_the_game_s_data() {
        let stats = stats();
        assert_eq!(Cost::read(&stats, "Target_MainHandAttack"), Cost::action());
        assert_eq!(Cost::read(&stats, "Target_FrenziedStrike"), Cost { bonus: true, cooldown: Cooldown::Turn, ..Cost::default() });
        assert_eq!(Cost::read(&stats, "Target_SpiritualWeapon"), Cost { bonus: true, slot: Some(2), range: Some(18.0), ..Cost::default() });
        assert_eq!(Cost::read(&stats, "Shout_Rage_Frenzy"), Cost { bonus: true, other: vec!["Rage".into()], ..Cost::default() });
        assert_eq!(Cost::read(&stats, "Shout_TurnUndead"), Cost { action: true, other: vec!["ChannelDivinity".into()], ..Cost::default() });
        assert_eq!(Cost::read(&stats, "Shout_ActionSurge"), Cost { cooldown: Cooldown::ShortRest, ..Cost::default() }, "free, once a short rest");
        assert_eq!(Cost::read(&stats, "Shout_Dash"), Cost::action());
        assert_eq!(Cost::read(&stats, "Target_Unheard_Of"), Cost::action(), "what the data do not know is an action");
    }

    #[test]
    fn what_is_spent_comes_back_with_the_right_rest() {
        let stats = stats();
        let cleric = "S_Player_ShadowHeart_3ed74f06-3c60-42dc-83f6-f034cb47c679";
        let fighter = "58a69333-40bf-8358-1d17-fff240d7fb12";
        let (weapon, turn, surge) = (Cost::read(&stats, "Target_SpiritualWeapon"), Cost::read(&stats, "Shout_TurnUndead"), Cost::read(&stats, "Shout_ActionSurge"));
        let mut ledger = Ledger::default();
        ledger.charge(cleric, &weapon, "Target_SpiritualWeapon");
        ledger.charge(cleric, &weapon, "Target_SpiritualWeapon");
        ledger.charge(cleric, &turn, "Shout_TurnUndead");
        ledger.charge(fighter, &surge, "Shout_ActionSurge");
        ledger.charge(fighter, &Cost::action(), "Target_MainHandAttack");
        assert_eq!(ledger.spent("3ed74f06-3c60-42dc-83f6-f034cb47c679", "SpellSlot2"), 2, "by GUID, whatever name is in front");
        assert_eq!((ledger.spent(cleric, "SpellSlot1"), ledger.spent(fighter, "short:Shout_ActionSurge")), (0, 1));
        assert_eq!(ledger.spent.get(fighter).map(BTreeMap::len), Some(1), "a plain action is the turn's to count");
        ledger.refund(cleric, &weapon, "Target_SpiritualWeapon");
        assert_eq!(ledger.spent(cleric, "SpellSlot2"), 1);
        ledger.charge(cleric, &weapon, "Target_SpiritualWeapon");
        ledger.charge(cleric, &weapon, "Target_SpiritualWeapon");
        ledger.short_rest();
        assert_eq!((ledger.spent(cleric, "ChannelDivinity"), ledger.spent(cleric, "SpellSlot2")), (0, 3), "a short rest brings no slot back");
        assert_eq!(ledger.spent(fighter, "short:Shout_ActionSurge"), 0);
        ledger.long_rest(true);
        assert_eq!(ledger.spent(cleric, "SpellSlot2"), 2, "a partial rest brings half back");
        ledger.long_rest(false);
        assert_eq!(ledger, Ledger::default());
    }

    #[test]
    fn the_ledger_is_kept_as_json() {
        let mut ledger = Ledger::default();
        ledger.charge("ad9af97d-75da-406a-ae13-7071c563f604", &Cost { action: true, slot: Some(2), ..Cost::default() }, "Projectile_ScorchingRay");
        let text = serde_json::to_string(&ledger).unwrap();
        assert_eq!(text, r#"{"spent":{"ad9af97d-75da-406a-ae13-7071c563f604":{"SpellSlot2":1}}}"#);
        assert_eq!(serde_json::from_str::<Ledger>(&text).unwrap(), ledger);
        assert_eq!(serde_json::from_str::<Ledger>("{}").unwrap(), Ledger::default());
    }
}
