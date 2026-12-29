//! What a class does with its turn beyond a plain blow or spell: the mark a ranger or warlock lays and moves, a bard's
//! inspiration, a rogue's sneak attack, a paladin's smite, a monk's stun and flurry, a battle master's trip, a
//! vampire's bite, the off hand's strike. Each is used only by whoever the game says knows it, so a party of any classes uses its own.

use std::collections::BTreeMap;
use std::time::Duration;

use serde_json::{json, Value};

use super::budget::Cost;
use super::tactics::{self, Bonus, Foe};
use super::{can_cast, kit, moves, Turn, BOWS_HASTE, LOG};
use crate::bridge::osi::{guid, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{story, Player};

/// The passives that add blows to an attack, with how many, the most first (a fighter's eleventh level takes the plain
/// extra attack away for its second).
const EXTRA_ATTACKS: [(&str, u32); 5] = [("ExtraAttack_2", 2), ("ExtraAttack", 1), ("WildStrike_2", 2), ("WildStrike", 1), ("ThirstingBlade_Blade", 1)];

/// How many blows `who`'s extra attack adds to an attack (asked once a turn).
pub(super) fn extra_blows(player: &Player, who: &str, t: &mut Turn) -> Result<u32, BridgeError> {
    if let Some(extra) = t.extra {
        return Ok(extra);
    }
    let mut extra = 0;
    for (passive, blows) in EXTRA_ATTACKS {
        if player.bridge.has_passive(who, passive)? {
            extra = blows;
            break;
        }
    }
    t.extra = Some(extra);
    Ok(extra)
}

/// The turn `who` has just begun: with what it has beyond one action and one bonus action (a thief's quick hands give a
/// second bonus action, haste a second action).
pub(super) fn begun(player: &Player, who: &str) -> Result<Turn, BridgeError> {
    let mut t = Turn::fresh();
    if player.bridge.has_passive(who, "FastHands")? {
        t.bonus += 1;
    }
    if hasted(player, who)? {
        t.actions += 1;
    }
    let asks: Vec<Value> = BARS.iter().map(|(status, ..)| json!({ "query": "HasActiveStatus", "args": [who, status, null] })).collect();
    let borne: Vec<bool> = player.bridge.batch(&asks)?.iter().map(|a| a.pointer("/args/2").and_then(Value::as_i64) == Some(1)).collect();
    for ((status, action, bonus), _) in BARS.iter().zip(borne).filter(|(_, borne)| *borne) {
        log_info!(
            LOG,
            "{who} bears {status}: it takes the turn's {}",
            if !bonus {
                "action"
            } else if *action {
                "action and bonus action"
            } else {
                "bonus action"
            }
        );
        t.actions = if *action { 0 } else { t.actions };
        t.bonus = if *bonus { 0 } else { t.bonus };
    }
    if player.bridge.has_status(who, SLOW)? {
        (t.actions, t.bonus) = (t.actions.min(1), t.bonus.min(1));
        (t.slowed, t.extra) = (Some((t.actions, t.bonus)), Some(0));
    }
    // (A turn half played before the bot was started again, or before the save it loads: only what the game says is left of it.)
    if !player.combat.met_a_turn || player.loaded_at.is_some_and(|at| at.elapsed() < JUST_LOADED) {
        let left = player.bridge.resource(who, "ActionPoint", 0)?.unwrap_or(1.0).max(0.0) as u32;
        t.actions = t.actions.min(left);
    }
    t.shown = Some((t.actions, t.bonus));
    Ok(t)
}

/// What a turn has of its action and its bonus action under the game's own statuses: which status, and which of the two it takes. (A dance no one resists, a cloud one retches in: the story's
/// orders go through all the same, and the party struck out of them as if nothing were, 2026-12-29.)
const BARS: [(&str, bool, bool); 15] = [
    ("IRRESISTIBLE_DANCE", true, false),
    ("STINKING_CLOUD", true, false),
    ("CHEST_TRAUMA", true, false),
    ("GNOLL_CURSE", false, true),
    ("SURPRISED", true, true),
    ("COMMAND_HALT", true, true),
    ("COMMAND_APPROACH", true, true),
    ("COMMAND_FLEE", true, true),
    ("HYPNOTIC_GAZE", true, true),
    ("LURING_SONG", true, true),
    ("INCAPACITATED_DND", true, true),
    ("BLIGHT_CONSTRICT", true, true),
    ("LOW_OSKARSBELOVED_UNNERVED", true, false),
    ("LOW_RAPHAEL_OVERCHARGE", false, true),
    ("LOW_RAPHAEL_OVERCHARGE_EASY", true, false),
];
/// The slowing spell's status: an action or a bonus action a turn, not both, and one blow to the action.
const SLOW: &str = "SLOW";
/// How long after a load a turn taken up may be one that was half played when the game was saved.
const JUST_LOADED: Duration = Duration::from_secs(30);

/// Takes from one slowed its bonus action once its action is spent, and its action once the bonus action is.
pub(super) fn either(t: &mut Turn) {
    let Some((actions, bonus)) = t.slowed else { return };
    if t.actions < actions {
        t.bonus = 0;
    } else if t.bonus < bonus {
        t.actions = 0;
    }
}

/// Whether `who` has a second action each turn from a haste of any kind.
pub(super) fn hasted(player: &Player, who: &str) -> Result<bool, BridgeError> {
    for haste in ["HASTE", kit::SPEEDY, BOWS_HASTE.1] {
        if player.bridge.has_status(who, haste)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The marks laid on one enemy for the rest of a fight, each with its moving on once that one has fallen, and the
/// status its layer bears while it lasts.
const MARKS: [(&str, &str, &str); 4] = [
    // (A worn thing's own first, once a long rest and for no slot: Grymskull's helm gave Lae'zel a mark that no fight of hers saw, 2026-12-25.)
    ("Target_MAG_HuntersMark_Grymskull", "Target_HuntersMark_Reapply", "HUNTERS_MARK_OWNER"),
    ("Target_Hex_Dexterity", "Target_Hex_Reapply_Dexterity", "HEX_OWNER"),
    ("Target_Hex_Wisdom", "Target_Hex_Reapply_Wisdom", "HEX_OWNER"),
    ("Target_HuntersMark", "Target_HuntersMark_Reapply", "HUNTERS_MARK_OWNER"),
];
/// The wings a worn thing gives with a shout, and their status.
const WINGS: (&str, &str) = ("Shout_MAG_Shout_Fly", "FLY");
/// How far off the nearest enemy is for them to be taken, in metres.
const WINGS_FROM: f64 = 9.0;
/// A bard's inspirations (a college's own first).
const INSPIRATIONS: [&str; 2] = ["Target_BardicInspiration_Combat", "Target_BardicInspiration"];
/// A rogue's sneak attack.
const SNEAK: &str = "Target_SneakAttack";
/// A paladin's smite.
const SMITE: &str = "Target_Smite_Divine";
/// A monk's stunning strikes, with and without a weapon.
const STUNS: [&str; 2] = ["Target_StunningStrike_Unarmed", "Target_StunningStrike"];
/// A battle master's trip.
const TRIP: &str = "Target_TripAttack";
/// A mind flayer's tentacles (the Emperor's): two dice of ten, and whom they catch is stunned for a turn on a throw lost.
const TENTACLES: &str = "Target_Tentacles_MindFlayer";
/// The blow more of a heavy weapon's master, after a critical one or a kill: known only for the turn it is earned in, so it is asked about as the turn's
/// action is spent and not as the turn begins.
const CLEAVE: &str = "Target_GreatWeaponMaster_BonusAttack";
/// The strikes made with the bonus action after the action's, best first (a way of the open hand's own flurry before the
/// plain one, a flurry before the single free blow, then the other hand's).
const FOLLOW_UPS: [&str; 4] = ["Target_OpenHandTechnique_Knock", "Target_FlurryOfBlows", "Target_UnarmedStrike_Monk", "Target_OffhandAttack"];
/// Every one of the above, to be asked about with the other spells.
pub(super) const SPELLS: [&str; 25] = [
    BITE,
    story::upkeep::RAISES_DEAD,
    "Target_MAG_HuntersMark_Grymskull",
    // (Not asked about for as long as it was used in the code: nobody ever disengaged.)
    super::closing::DISENGAGE.0,
    super::closing::SLIPS_OFF,
    WINGS.0,
    super::BOWS_HASTE.0,
    TENTACLES,
    "Target_Hex_Dexterity",
    "Target_Hex_Reapply_Dexterity",
    "Target_Hex_Wisdom",
    "Target_Hex_Reapply_Wisdom",
    "Target_HuntersMark",
    "Target_HuntersMark_Reapply",
    "Target_BardicInspiration_Combat",
    "Target_BardicInspiration",
    SNEAK,
    SMITE,
    "Target_StunningStrike_Unarmed",
    "Target_StunningStrike",
    TRIP,
    "Target_OpenHandTechnique_Knock",
    "Target_FlurryOfBlows",
    "Target_UnarmedStrike_Monk",
    "Target_OffhandAttack",
];
/// Astarion's bite, a bonus action once between short rests: two dice of four off whomever he drinks from, as many hit points for him, and of a humanoid's blood a truer hand (one more on every
/// roll of his) till the next long rest, and a weaker one for whom he bit. (Read by the data alone it was the worst of all skills, for the poison in a dead one's blood and in Gale's: he
/// never once bit an enemy in five runs, 2026-12-28: "make sure every single origin characters battle strategy are fully coded", the user.)
const BITE: &str = "Target_VampireBite_Astarion";
/// The kinds that have no blood in them (the game refuses the bite): the undead, plants, elementals, constructs and oozes.
const BLOODLESS: [&str; 5] = [
    "UNDEAD_33c625aa-6982-4c27-904f-e47029a9b140",
    "PLANT_125b3d94-3997-4fc4-8211-1768b67dbe4a",
    "ELEMENTAL_196351e2-ff25-4e2b-8560-222ac6b94a54",
    "CONSTRUCT_22e5209c-eaeb-40dc-b6ef-a371794110c2",
    "OOZE_92f9e66f-630d-4249-b936-c3dc1ae2b337",
];
/// The most the bite takes: whoever has no more left would be dead as he drinks, which poisons him (and is no way to knock anybody out).
const BITTEN: i64 = 8;
/// How near an enemy one of the party stands for a rogue to strike it unawares, in metres.
const FLANKS: f64 = 2.0;
/// How many hit points an enemy has at least to be worth a slot or a point of ki on a blow: more than the plain one is sure to take.
const WORTH: i64 = 10;

/// What was laid on whom in the fight under way.
#[derive(Debug, Clone, Default)]
pub(crate) struct Laid {
    /// whom each one who marks (by GUID) marked last
    marked: BTreeMap<String, String>,
    /// who was inspired already (by GUID)
    inspired: Vec<String>,
    /// the ground greased, webbed or clouded over: its middle and how far it reaches, in metres
    pub(super) grounds: Vec<(Pos, f64)>,
}

impl Laid {
    /// Forgets it all: a fight is over.
    pub(crate) fn forget(&mut self) {
        *self = Laid::default();
    }

    /// Whether `at` lies on ground laid in this fight already: what is laid there again does nothing. (Two bottles of grease one after the other at one sergeant's feet were both of Lae'zel's
    /// actions of a turn, 2026-12-29.)
    pub(super) fn covers(&self, at: Pos) -> bool {
        self.grounds.iter().any(|(middle, radius)| crate::bridge::osi::flat_distance(*middle, at) <= *radius)
    }
}

/// The class's bonus action at the turn's start, if it has one to take: a mark laid on the strongest enemy (or moved
/// on from one fallen), an inspiration for whoever strikes hardest.
pub(super) fn open(player: &mut Player, who: &str, t: &Turn, foes: &[Foe]) -> Result<Option<Bonus>, BridgeError> {
    // (Wings where the enemies are a flight off, for ten turns.)
    if foes.iter().any(|e| !e.asleep) && !foes.iter().any(|e| !e.asleep && e.distance <= WINGS_FROM) {
        if let Some(cost) = can_cast(player, who, t, WINGS.0, 0.0)? {
            if !player.bridge.has_status(who, WINGS.1)? {
                return Ok(Some(Bonus::Spell(WINGS.0, who.to_string(), cost)));
            }
        }
    }
    let strongest = foes.iter().filter(|e| e.seen).max_by_key(|e| e.hp);
    if let Some(enemy) = strongest {
        let last = player.combat.laid.marked.get(guid(who)).cloned();
        let fallen = last.as_ref().is_some_and(|of| !foes.iter().any(|e| same(&e.name, of)));
        for (mark, moved, owner) in MARKS {
            let spell = if fallen {
                moved
            } else if last.is_none() && !player.bridge.has_status(who, owner)? {
                mark
            } else {
                continue;
            };
            if let Some(cost) = can_cast(player, who, t, spell, 0.0)? {
                player.combat.laid.marked.insert(guid(who).to_string(), enemy.name.clone());
                return Ok(Some(Bonus::Spell(spell, enemy.name.clone(), cost)));
            }
        }
    }
    for spell in INSPIRATIONS {
        let Some(cost) = can_cast(player, who, t, spell, 0.0)? else { continue };
        // (Those who strike with a weapon first: a die added to a blow tells every time one is rolled.)
        let mut party: Vec<String> = story::party(player)?.into_iter().filter(|m| !same(m, who) && !player.combat.laid.inspired.iter().any(|i| i == guid(m))).collect();
        party.sort_by_key(|m| tactics::caster(m));
        if let Some(ally) = party.into_iter().next() {
            player.combat.laid.inspired.push(guid(&ally).to_string());
            return Ok(Some(Bonus::Spell(spell, ally, cost)));
        }
    }
    moves::bonus(player, who, t, foes)
}

/// The blow of the class's own to strike `enemy` with in place of a plain one, if any.
pub(super) fn blow(player: &mut Player, who: &str, t: &Turn, enemy: &Foe) -> Result<Option<(&'static str, Cost)>, BridgeError> {
    if let Some(cost) = can_cast(player, who, t, SNEAK, 0.0)? {
        if !t.used.iter().any(|u| u == SNEAK) && flanked(player, who, enemy)? {
            return Ok(Some((SNEAK, cost)));
        }
    }
    if let Some(cost) = can_cast(player, who, t, TENTACLES, 0.0)? {
        return Ok(Some((TENTACLES, cost)));
    }
    if enemy.hp < WORTH {
        // (Its weapon's own, or whatever else it knows that takes no slot.)
        return moves::blow(player, who, t, enemy, false);
    }
    if let Some(cost) = can_cast(player, who, t, SMITE, 0.0)? {
        return Ok(Some((SMITE, cost)));
    }
    for stun in STUNS {
        if let Some(cost) = can_cast(player, who, t, stun, 0.0)? {
            if !player.bridge.has_status(&enemy.name, "STUNNED")? {
                return Ok(Some((stun, cost)));
            }
        }
    }
    if let Some(cost) = can_cast(player, who, t, TRIP, 0.0)? {
        if !player.bridge.has_status(&enemy.name, "PRONE")? {
            return Ok(Some((TRIP, cost)));
        }
    }
    moves::blow(player, who, t, enemy, true)
}

/// Whether one of the party other than `who` stands beside `enemy`.
fn flanked(player: &mut Player, who: &str, enemy: &Foe) -> Result<bool, BridgeError> {
    let others: Vec<String> = story::party(player)?.into_iter().filter(|m| !same(m, who)).collect();
    let asks: Vec<Value> = others.iter().map(|m| json!({ "query": "GetDistanceTo", "args": [m, enemy.name, null] })).collect();
    let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)? };
    Ok(answers.iter().any(|a| a.pointer("/args/2").and_then(Value::as_f64).is_some_and(|d| d <= FLANKS)))
}

/// Whether there is blood in `enemy` for a vampire to drink.
fn has_blood(player: &Player, enemy: &str) -> Result<bool, BridgeError> {
    let asks: Vec<Value> = BLOODLESS.iter().map(|tag| json!({ "query": "IsTagged", "args": [enemy, tag, null] })).collect();
    Ok(!player.bridge.batch(&asks)?.iter().any(|a| a.pointer("/args/2").and_then(Value::as_i64) == Some(1)))
}

/// The class's bonus strike once the action is spent, at an enemy in reach of `who` (standing at `here`).
pub(super) fn follow_up(player: &Player, who: &str, t: &Turn, foes: &[Foe], focus: &[&str], here: Pos) -> Result<Option<Bonus>, BridgeError> {
    let near: Vec<Foe> = foes.iter().filter(|e| tactics::in_reach(here, e)).cloned().collect();
    let Some(enemy) = tactics::target(&near, focus, &[], tactics::MELEE_REACH) else { return Ok(None) };
    if !tactics::caster(who) && t.bonus > 0 && player.bridge.has_spell(who, CLEAVE)? {
        return Ok(Some(Bonus::Spell(CLEAVE, enemy.name.clone(), Cost { action: false, bonus: true, ..Cost::default() })));
    }
    if let Some(cost) = can_cast(player, who, t, BITE, 0.0)? {
        if enemy.hp > BITTEN && has_blood(player, &enemy.name)? {
            return Ok(Some(Bonus::Spell(BITE, enemy.name.clone(), cost)));
        }
    }
    for spell in FOLLOW_UPS {
        if let Some(cost) = can_cast(player, who, t, spell, 0.0)? {
            return Ok(Some(Bonus::Spell(spell, enemy.name.clone(), cost)));
        }
    }
    moves::follow_up(player, who, t, enemy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_move_is_among_the_spells_asked_about() {
        let moves = MARKS.iter().flat_map(|(mark, moved, _)| [*mark, *moved]).chain(INSPIRATIONS).chain(STUNS).chain(FOLLOW_UPS).chain([SNEAK, SMITE, TRIP, TENTACLES, BITE]);
        for spell in moves {
            assert!(SPELLS.contains(&spell), "{spell} is never learnt of: it would never be used");
        }
    }
}
