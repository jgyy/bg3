//! A fight's choices: whom to strike, with what, and which spells are worth what they cost.
//!
//! The enemies around are looked at once a decision (one batch of questions): who is alive, how far, how hurt, in
//! sight or not. The party's blows go to one enemy at a time (the weakest within what the striker reaches this turn,
//! which falls sooner), unless the walkthrough names who must fall first (a fight's leader: the others are his to
//! command, or the fight ends with him). Spells are chosen for what they do to the fight: a healing word for an ally
//! in danger, a rage before the first blow, a spiritual weapon when the fight is worth a slot, sleep against a crowd,
//! hold person on the strongest humanoid, a guiding bolt while the slots last, else a cantrip.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::budget::Cost;
use super::classes;
use super::{can_cast, Turn, LOG};
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{story, Player};

/// How far around a character enemies are looked for (an enemy may have run off; the party walks after it).
const SIGHT: f64 = 80.0;
/// How far a spell strikes from at most (a cantrip's or a guiding bolt's 18 m).
pub const SPELL_RANGE: f64 = 18.0;
/// How near an enemy must be to be struck with a weapon (the engine steps the striker the last of it).
pub const MELEE_REACH: f64 = 3.5;
/// How much higher or lower than the striker an enemy may stand to be struck with a weapon.
pub(super) const MELEE_HEIGHT: f64 = 3.0;
/// Below this share of their hit points, an ally is healed.
const LOW: f64 = 0.4;
/// Below this share of its hit points, an ally fighting beside the party (not of it) is healed: as soon as one of the party, and with
/// the last slot too (the user's wish, 2026-12-17, that as many allies as can be live through every battle: they had been healed at a
/// quarter of their life, and only while a slot was to spare).
const ALLY_LOW: f64 = 0.4;
/// Below this share of its own hit points, a healer heals itself.
const OWN_LOW: f64 = 0.5;
/// Below this share of their hit points, someone the walkthrough wants kept alive is healed.
const GUARDED_LOW: f64 = 0.6;
/// How far a healing word reaches.
pub(super) const HEAL_RANGE: f64 = 18.0;
/// How near the undead a cleric's turning reaches.
pub const TURN_RANGE: f64 = 9.0;
/// The status of an undead turned (it flees, and does nothing, until it is struck or the turning wears off).
const TURNED: &str = "TURNED";
/// How many undead make a pack a cleric walks up to, to turn it.
pub const TURN_PACK: usize = 3;
/// Below this share of their hit points, a party member with no healing coming drinks a potion.
const DRINK: f64 = 0.4;
/// And when badly outnumbered.
const DRINK_OUTNUMBERED: f64 = 0.6;
/// How many enemies are badly outnumbering.
const OUTNUMBERED: usize = 6;
/// How many hit points an enemy alone must have for a spiritual weapon to be worth its slot.
const WEAPON_WORTH: i64 = 25;
/// The most hit points an enemy may have to fall to a wizard's sleep (the spell's own limit).
const SLEEP_MOST: i64 = 24;
/// The least hit points an enemy has to be worth putting to sleep.
const SLEEP_LEAST: i64 = 8;
/// How many enemies in reach make a crowd worth thinning with sleep.
const SLEEP_CROWD: usize = 3;
/// The most hit points an enemy has that one blow of the party's is sure to fell.
const ONE_BLOW: i64 = 8;
/// A cleric's blindness.
const BLINDNESS: &str = "Target_Blindness";
/// A wizard's sleep.
const SLEEP: &str = "Target_Sleep";
/// A cleric's command to halt (the one commanded loses its next turn).
const HALT: &str = "Target_Command_Halt";
/// How many hit points an enemy has at least to be worth blinding (a giant skeleton of 49 strikes twice a round).
const BLIND_WORTH: i64 = 40;
/// The haste spell: a second action each turn, double the metres and two points of armour for whoever it is laid on, for as long as its caster keeps
/// their mind on it (a striker hasted turns two attacks into three, and four with a surge).
const HASTE: &str = "Target_Haste";
/// A cleric's mass healing word: a bonus action that heals everybody of the party within reach at once.
const MASS_WORD: &str = "Shout_HealingWord_Mass";
/// How many of the party are in need for the mass healing word to be cast, rather than a healing word for one.
const MASS_NEEDY: usize = 2;
/// A warlock's or wizard's hold monster: whoever fails its save is held, loses its turns, and takes every blow beside it as a critical one.
const HOLD_MONSTER: &str = "Target_HoldMonster";
/// How much life one enemy has at least to be worth a hold monster.
const HOLD_MONSTER_WORTH: i64 = 80;
/// A cleric's bless: its two best strikers hit more often for the whole fight.
pub const BLESS: &str = "Target_Bless";
/// A cleric's spirit guardians (radiant), and the status of a cleric they surround.
pub const GUARDIANS: &str = "Shout_SpiritGuardians_Radiant";
/// The statuses of a cleric its spirit guardians surround, by the slot they were called from (the third level's, then the higher
/// ones': called from a higher one, the cleric stood back from the enemies as if it had none).
pub(super) const GUARDED: [&str; 4] = ["SPIRIT_GUARDIANS_RADIANT_AURA", "SPIRIT_GUARDIANS_RADIANT_AURA_4", "SPIRIT_GUARDIANS_RADIANT_AURA_5", "SPIRIT_GUARDIANS_RADIANT_AURA_6"];
/// The highest slot the guardians are called from (above it, the slot is kept for [`HEAL`]).
const GUARDIANS_SLOT: i64 = 5;
/// A cleric's great healing: seventy hit points at a word, from afar.
pub(super) const HEAL: &str = "Target_Heal";
/// The highest slot each of these is worth: what it does is the same, or little more, from any other, and the slots above are for
/// what wins or saves a fight. (Shadowheart went into the Counting House's fight with three slots left, all of the highest levels,
/// blinded one guard out of the sixth's and called her weapon out of a fifth's, and had none to heal with, 2026-12-16.)
const WORTH: [(&str, i64); 7] = [(BLINDNESS, 3), (HALT, 2), (SLEEP, 3), (BLESS, 2), ("Target_HoldPerson", 4), ("Target_SpiritualWeapon", 4), ("Projectile_GuidingBolt", 4)];
/// How far from the cleric its spirit guardians reach, in metres.
pub const GUARDIANS_REACH: f64 = 3.0;
/// How many enemies a fight has for the spirit guardians to be worth their slot.
const GUARDIANS_CROWD: usize = 2;
/// How many enemies make a melee in which the guardians are called before the fight's leader is seen to.
const GUARDIANS_MELEE: usize = 5;
/// How many enemies make a fight long enough for a bless to be worth its slot and the action.
const BLESS_CROWD: usize = 4;
/// How far a downed ally may be to be helped up this turn or the next.
const HELP_FAR: f64 = 18.0;
/// How long a downed party member someone went to help is left to that helper (the help takes a moment to land).
const HELP_TIME: Duration = Duration::from_secs(10);

/// How much clear of a blast the party and the bystanders stand.
pub(super) const CLEAR_OF_BLAST: f64 = 1.0;
/// The companions who fight from afar (Gale the wizard, Shadowheart the cleric, Wyll the warlock); the Dark Urge, a sorcerer, does too.
const CASTERS: [&str; 3] = ["ad9af97d-75da-406a-ae13-7071c563f604", "3ed74f06-3c60-42dc-83f6-f034cb47c679", "c774d764-4a17-48dc-b470-32ace9ce447d"];
/// Ranged cantrips, best first: cast by casters, and by anyone whose enemy is out of reach.
const CANTRIPS: [&str; 8] =
    ["Projectile_EldritchBlast", "Projectile_FireBolt", "Target_SacredFlame", "Target_TollTheDead", "Projectile_RayOfFrost", "Target_ViciousMockery", "Target_ThornWhip", "Projectile_AcidSplash"];
/// A cleric's own cantrip: cast with its wisdom, where the fire bolt its blood gave it goes by an intelligence it
/// has little of.
const CLERIC_CANTRIP: &str = "Target_SacredFlame";
/// A barbarian's reckless attack: a blow that lands far more often (and leaves the barbarian open until its next
/// turn: with twice the life the story's easiest difficulty gives the party, a trade worth making every time).
pub const RECKLESS: &str = "Target_RecklessAttack";
/// Spells that strike from afar with a spell slot, best first, and how many slots of their level are kept back (a
/// cleric keeps one for a healing word).
const SLOT_SPELLS: [(&str, f64); 4] = [("Projectile_ScorchingRay", 0.0), ("Projectile_ChromaticOrb", 0.0), ("Projectile_MagicMissile", 0.0), ("Projectile_GuidingBolt", 1.0)];
/// A barbarian's rages: each path knows its own in place of the plain one.
const RAGES: [&str; 9] = [
    "Shout_Rage_Frenzy",
    "Shout_Rage_Totem_Bear",
    "Shout_Rage_Totem_Wolf",
    "Shout_Rage_Totem_Eagle",
    "Shout_Rage_Totem_Elk",
    "Shout_Rage_Totem_Tiger",
    "Shout_Rage_Giant",
    "Shout_Rage_WildMagic",
    "Shout_Rage",
];
/// The group of the statuses of a barbarian in a rage.
const RAGING: &str = "SG_Rage";
/// The healing potions, best first (their templates).
pub(crate) const POTIONS: [&str; 4] = [
    "CONS_Potion_Healing_A_Supreme_7d78f227-e8d4-486d-8121-25cf0bee751d",
    "CONS_Potion_Healing_A_Superior_df4f3495-abaf-4732-b82f-55bcccd561db",
    "CONS_Potion_Healing_A_Greater_e3b95c96-dc26-40fe-bfc0-baa05e1abd20",
    "CONS_Potion_Healing_A_d47006e9-8a51-453d-b200-9e0d42e9bbab",
];
/// Names of the undead (turned by a cleric; no poison takes on them). The shadow-cursed lands' wraiths and shadows
/// among them: a poisoned blade and a ray of sickness went to waste on the wraiths at Halsin's portal.
const UNDEAD: [&str; 16] =
    ["Ghoul", "Ghast", "Skeleton", "SkeletalDragon", "Zombie", "Undead", "Wight", "Wraith", "_Shadow_", "Shadows_", "Ghost", "Spectre", "Banshee", "Mummy", "Vampire", "Revenant"];
/// Names of humanoids (held by a cleric's hold person).
const HUMANOIDS: [&str; 9] = ["Gith", "Bandit", "Cultist", "Drow", "Duergar", "Zhent", "Human", "Goblin", "Orc"];
/// The shot with the bow or crossbow carried (a character has it while it carries one).
pub const SHOT: &str = "Projectile_MainHandAttack";
/// Every spell and action the choices below may make: which of them a party member knows is asked once a turn.
pub(super) const SPELLS: [&str; 44] = [
    HEAL,
    super::kit::LIGHTNING_WARD.0,
    SHOT,
    RECKLESS,
    BLESS,
    GUARDIANS,
    "Target_HealingWord",
    "Shout_Rage_Frenzy",
    "Shout_Rage",
    "Target_SpiritualWeapon",
    "Shout_SecondWind",
    "Shout_ActionSurge",
    "Target_FrenziedStrike",
    "Shout_TurnUndead",
    SLEEP,
    "Target_HoldPerson",
    "Projectile_ScorchingRay",
    "Projectile_ChromaticOrb",
    "Projectile_MagicMissile",
    "Projectile_GuidingBolt",
    "Projectile_FireBolt",
    "Target_SacredFlame",
    "Projectile_RayOfFrost",
    "Projectile_EldritchBlast",
    "Target_TollTheDead",
    "Target_ViciousMockery",
    "Target_ThornWhip",
    "Projectile_AcidSplash",
    "Shout_Rage_Totem_Bear",
    "Shout_Rage_Totem_Wolf",
    "Shout_Rage_Totem_Eagle",
    "Shout_Rage_Totem_Elk",
    "Shout_Rage_Totem_Tiger",
    "Shout_Rage_Giant",
    "Shout_Rage_WildMagic",
    "Shout_Dash",
    "Target_Help",
    "Target_MainHandAttack",
    "Target_Blindness",
    "Target_Command_Halt",
    "Target_CureWounds",
    MASS_WORD,
    HOLD_MONSTER,
    HASTE,
];

/// An enemy in a fight, as one party member sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct Foe {
    /// who it is
    pub name: String,
    /// how far it is
    pub distance: f64,
    /// its hit points
    pub hp: i64,
    /// whether the one looking sees it
    pub seen: bool,
    /// where it is
    pub at: Pos,
    /// whether it is out of the fight for now and a blow would bring it back (asleep, or an undead turned)
    pub asleep: bool,
    /// whether it holds one of the party for its own while it concentrates (a duergar Mind Master's mastery): its fall, or a blow that breaks its concentration, ends that at once
    pub controller: bool,
}

/// What a healing word gives, in hit points, at the levels the party plays most of the story at.
const WORD: f64 = 8.0;
/// The least share of one's hit points a healing word has to give to be worth its slot and its breath.
const WORD_LEAST: f64 = 0.1;

/// Whether a healing word does anything for one with this `share` of its `max` hit points: it gets up whoever is down, and
/// tells for one of few hit points. (Seven hit points were given to a wizard of two hundred, turn after turn, at a slot each.)
fn word_tells(share: f64, max: f64) -> bool {
    share <= 0.0 || WORD >= WORD_LEAST * max
}

/// Parts of the names of what is called up to fight and has no life a healing word mends.
const LIFELESS: [&str; 3] = [GUARDIAN_OF_FAITH, "SpiritualWeapon", "Spiritual_Weapon"];
/// The name of the construct a cleric calls to guard a spot.
const GUARDIAN_OF_FAITH: &str = "GuardianOfFaith";
/// How long who was found around a fight is taken to be who is around it.
const AROUND_AGE: Duration = Duration::from_millis(2500);
/// How near the one it was looked up for another stands to whom the same are around, in metres.
const AROUND_SAME: f64 = 30.0;

/// The living enemies of `who` within sight: those in a fight only, when any of them is in one.
pub fn foes(player: &mut Player, who: &str) -> Result<Vec<Foe>, BridgeError> {
    // (Around whom, too: with the host up in the Elfsong's kitchen and the other three in the cellar under it, those three were told
    // of the host's surroundings, saw no enemy, and ended turn after turn among thirty-six biting rats.)
    let here = player.bridge.position(who)?.unwrap_or_default();
    let found = match &player.combat.around {
        Some((at, centre, found)) if at.elapsed() < AROUND_AGE && flat_distance(*centre, here) < AROUND_SAME => found.clone(),
        _ => {
            let found = player.bridge.characters_around(who, SIGHT)?;
            player.combat.around = Some((Instant::now(), here, found.clone()));
            found
        }
    };
    // (Nobody of the party's own company is ever a foe, whatever the game says of it for a moment; a follower asked along is one if
    // the game says so (`IsEnemy`, asked below). Nor is a Guardian of Faith one to go for: it smites whoever comes near.)
    // (Nor is whom the objective guards: with the hag's doubles beaten and herself on a roof, Mayrina in her cage was the one enemy the game still named
    // in the lair, and the party turned on her: a blast and a command, and the save before the fight was loaded, 2026-12-19.)
    let guarded: &[&str] = player.story.current().map_or(&[], |o| o.guard);
    let around: Vec<String> = found
        .into_iter()
        .filter(|c| {
            !same(c, who)
                && !c.contains(GUARDIAN_OF_FAITH)
                && !super::plans::bystander(c, &player.state.strikers)
                && !guarded.iter().any(|g| same(g, c))
                && !player.state.dead.contains(guid(c))
                && !crate::play::party::company(player, c)
        })
        .collect();
    let mut out = Vec::new();
    let mut fighting: Vec<String> = Vec::new();
    let mut asks = Vec::new();
    for c in &around {
        asks.push(json!({ "query": "IsEnemy", "args": [who, c, null] }));
        asks.push(json!({ "query": "IsDead", "args": [c, null] }));
        asks.push(json!({ "query": "GetDistanceTo", "args": [who, c, null] }));
        asks.push(json!({ "query": "CanSee", "args": [who, c, null] }));
        asks.push(json!({ "query": "GetHitpoints", "args": [c, null] }));
        asks.push(json!({ "query": "GetPosition", "args": [c, null, null, null] }));
        asks.push(json!({ "query": "HasActiveStatus", "args": [c, "SLEEP", null] }));
        asks.push(json!({ "query": "HasActiveStatus", "args": [c, TURNED, null] }));
        asks.push(json!({ "query": "IsInCombat", "args": [c, null] }));
        asks.push(json!({ "query": "HasActiveStatus", "args": [c, "KNOCKED_OUT", null] }));
        asks.push(json!({ "query": "HasSpell", "args": [c, CONTROLLER_SPELL, null] }));
    }
    let answers = player.bridge.batch(&asks)?;
    let arg = |k: usize, at: usize| answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.get("args")).and_then(|a| a.get(at));
    for (i, c) in around.iter().enumerate() {
        let int = |k: usize, at: usize| arg(11 * i + k, at).and_then(Value::as_i64);
        let num = |k: usize, at: usize| arg(11 * i + k, at).and_then(Value::as_f64);
        // (One knocked out is out of the fight: struck again, it would die.)
        if int(0, 2) != Some(1) || int(1, 1) == Some(1) || int(9, 2) == Some(1) {
            continue;
        }
        let (Some(x), Some(y), Some(z)) = (num(5, 1), num(5, 2), num(5, 3)) else { continue };
        if int(8, 1) == Some(1) {
            fighting.push(c.clone());
        }
        out.push(Foe {
            name: c.clone(),
            distance: num(2, 2).unwrap_or(f64::MAX),
            hp: int(4, 1).unwrap_or(i64::MAX),
            seen: int(3, 2) == Some(1),
            at: [x, y, z],
            asleep: int(6, 2) == Some(1) || int(7, 2) == Some(1),
            controller: int(10, 2) == Some(1) || c.contains(CONTROLLER_NAME),
        });
    }
    // (While enemies are in the fight, those who are not, a hall away or a floor below, are left alone: a turn spent running at them is a turn the fight's own enemies have free.)
    if !fighting.is_empty() {
        out.retain(|f| fighting.contains(&f.name));
    }
    Ok(out)
}

/// Which of the spells and actions the choices here may make `who` knows.
pub fn known(player: &Player, who: &str) -> Result<Vec<&'static str>, BridgeError> {
    let all = SPELLS
        .iter()
        .chain(&classes::SPELLS)
        .chain(&super::blasts::NAMES)
        .chain(&super::arts::SPELLS)
        .chain(&super::arts::WINGS)
        .chain(&super::mind::SPELLS)
        .chain(super::arts::calls(player.state.level.as_deref()))
        .copied()
        .chain(super::moves::names());
    let asks: Vec<Value> = all.clone().map(|spell| json!({ "query": "HasSpell", "args": [who, spell, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    Ok(all.zip(&answers).filter(|(_, a)| a.get("args").and_then(|a| a.get(2)).and_then(Value::as_i64) == Some(1)).map(|(spell, _)| spell).collect())
}

/// Whether `who` fights from afar.
pub fn caster(who: &str) -> bool {
    CASTERS.contains(&guid(who)) || crate::play::story::walkthrough::urge::sorcerer(who)
}

/// Parts of the names of those who throw off whatever was laid on them as their turn begins (Ptaris and his images: "Psionic
/// Skin"): no sleep, blindness, hold or halt keeps them from anything.
const SHEDS: &[&str] = &["S_LOW_GithKid", "GithyankiProdigy_MentalImage"];

/// Whether `name` is one a spell that lasts is wasted on (see [`SHEDS`]).
fn sheds(name: &str) -> bool {
    SHEDS.iter().any(|s| name.contains(s))
}

/// Whether `name` is a humanoid's (one a hold person takes hold of).
pub fn humanoid(name: &str) -> bool {
    HUMANOIDS.iter().any(|h| name.contains(h))
}

/// Whether an enemy's name says it is undead.
pub fn undead(name: &str) -> bool {
    UNDEAD.iter().any(|u| name.contains(u))
}

/// The spell by which a duergar Mind Master takes one of the party for its own for two turns (`Target_MindMastery_Duergar`: a Wisdom save, `IsConcentration`).
const CONTROLLER_SPELL: &str = "Target_MindMastery_Duergar";
/// Part of the name of a Mind Master's template, should the game not tell its spells.
const CONTROLLER_NAME: &str = "MindMaster";

/// Whether `foe` stands where a weapon in the hand of someone at `here` strikes it.
pub fn in_reach(here: Pos, foe: &Foe) -> bool {
    foe.distance <= MELEE_REACH && (foe.at[1] - here[1]).abs() <= MELEE_HEIGHT
}

/// Whom to strike: the first of those the walkthrough wants down first (`focus`; walked towards when out of sight),
/// else the weakest in sight within `reach` (what the striker gets to this turn), else the nearest in sight, else the
/// nearest (walked towards). Those in `skip` (found out of reach this turn) are passed over, and so are the sleeping
/// while another is awake.
pub fn target<'a>(foes: &'a [Foe], focus: &[&str], skip: &[String], reach: f64) -> Option<&'a Foe> {
    let open: Vec<&Foe> = foes.iter().filter(|e| !skip.contains(&e.name)).collect();
    if let Some(wanted) = focus.iter().find_map(|f| open.iter().find(|e| same(&e.name, f))) {
        return Some(wanted);
    }
    // (A controller is struck before the rest where a blow of this turn reaches it: its mastery over one of the party ends with its fall or its concentration, and the
    // mastered one is waited out until then, a duergar Mind Master's, 2026-12-20.)
    if let Some(master) = open.iter().filter(|e| e.controller && !e.asleep && e.seen && e.distance <= reach).min_by(|a, b| a.hp.cmp(&b.hp).then(a.distance.total_cmp(&b.distance))) {
        return Some(master);
    }
    let awake = open.iter().any(|e| !e.asleep);
    // (One a single blow fells is struck all the same: it does not come back.)
    let pool: Vec<&Foe> = open.into_iter().filter(|e| !awake || !e.asleep || e.hp <= ONE_BLOW).collect();
    let nearest = |seen: bool| pool.iter().filter(|e| e.seen || !seen).min_by(|a, b| a.distance.total_cmp(&b.distance)).copied();
    let weakest = pool.iter().filter(|e| e.seen && e.distance <= reach).min_by(|a, b| a.hp.cmp(&b.hp).then(a.distance.total_cmp(&b.distance))).copied();
    weakest.or_else(|| nearest(true)).or_else(|| nearest(false))
}

/// The share of their hit points a character has (None when unknown or dead).
pub(crate) fn health(player: &Player, who: &str) -> Result<Option<f64>, BridgeError> {
    match (player.bridge.hitpoints(who)?, player.bridge.max_hitpoints(who)?) {
        (Some(hp), Some(max)) if max > 0 && !player.bridge.is("IsDead", who)? => Ok(Some(hp as f64 / max as f64)),
        _ => Ok(None),
    }
}

/// How one fares: the share of its hit points it has, how far off it is, and how many it has when whole.
pub(super) type State = (f64, f64, f64);

/// The share of their hit points each of `names` has, how far each is from `who`, and how many it has when whole (None for
/// the dead and the unknown), asked of the game in one go.
pub(super) fn healths(player: &Player, who: &str, names: &[&str]) -> Result<Vec<Option<State>>, BridgeError> {
    let mut asks = Vec::new();
    for n in names {
        asks.push(json!({ "query": "GetHitpoints", "args": [n, null] }));
        asks.push(json!({ "query": "GetMaxHitpoints", "args": [n, null] }));
        asks.push(json!({ "query": "IsDead", "args": [n, null] }));
        asks.push(json!({ "query": "GetDistanceTo", "args": [who, n, null] }));
    }
    let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)? };
    let arg = |k: usize, at: usize| answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.get("args")).and_then(|a| a.get(at));
    Ok((0..names.len())
        .map(|i| {
            let (hp, max) = (arg(4 * i, 1).and_then(Value::as_i64)?, arg(4 * i + 1, 1).and_then(Value::as_i64)?);
            let dead = arg(4 * i + 2, 1).and_then(Value::as_i64) == Some(1);
            let d = arg(4 * i + 3, 2).and_then(Value::as_f64).unwrap_or(f64::MAX);
            (max > 0 && !dead).then(|| (hp as f64 / max as f64, d, max as f64))
        })
        .collect())
}

/// Writes down how a fight stands as `who`'s turn begins: the enemies (all, in sight, within eighteen metres, within five) and the party's hit points
/// (each member's share, the lowest, how many are down). What a lost fight is read from afterwards: was the party outnumbered where it stood, who
/// went down first, and what the turns were spent on.
pub(super) fn situation(player: &mut Player, who: &str, foes: &[Foe]) -> Result<(), BridgeError> {
    // (Once a round for each member, however many times its turn is gone through.)
    if !player.combat.used.insert((guid(who).to_string(), format!("situation:{}", player.state.round))) {
        return Ok(());
    }
    let members = story::party(player)?;
    let names: Vec<&str> = members.iter().map(String::as_str).collect();
    let shares: Vec<f64> = healths(player, who, &names)?.into_iter().flatten().map(|(share, ..)| share).collect();
    let down = shares.iter().filter(|s| **s <= 0.0).count();
    let lowest = shares.iter().copied().fold(1.0, f64::min);
    let within = |m: f64| foes.iter().filter(|e| e.distance <= m).count();
    let stands = super::closing::spread(player, foes.len())?;
    log_info!(
        LOG,
        "{who}'s turn, round {}: {} enemies ({} in sight, {} within 18 m, {} within 5 m); the party {} of {} up, the lowest at {:.0}%, {}",
        player.state.round,
        foes.len(),
        foes.iter().filter(|e| e.seen).count(),
        within(18.0),
        within(5.0),
        shares.len() - down,
        shares.len(),
        100.0 * lowest,
        stands
    );
    Ok(())
}

/// An ally fighting beside the party (not of it: the Harpers storming Moonrise) at `low` of its life or less, the one nearest death
/// first, within a healing word's reach.
pub(super) fn ally_in_need(player: &Player, who: &str, low: f64) -> Result<Option<String>, BridgeError> {
    let Some((_, _, around)) = &player.combat.around else { return Ok(None) };
    let others: Vec<&String> = around.iter().filter(|c| !same(c, who) && !LIFELESS.iter().any(|l| c.contains(l)) && !crate::play::party::teammate(player, c)).collect();
    if others.is_empty() {
        return Ok(None);
    }
    let asks: Vec<Value> = others.iter().flat_map(|c| [json!({ "query": "IsAlly", "args": [who, c, null] }), json!({ "query": "IsInCombat", "args": [c, null] })]).collect();
    let answers = player.bridge.batch(&asks)?;
    let yes = |k: usize, at: &str| answers.get(k).and_then(|a| a.pointer(at)).and_then(Value::as_i64) == Some(1);
    let friends: Vec<&str> = others.iter().enumerate().filter(|(i, _)| yes(2 * i, "/args/2") && yes(2 * i + 1, "/args/1")).map(|(_, c)| c.as_str()).collect();
    let shares = healths(player, who, &friends)?;
    let need = friends.iter().zip(shares).filter_map(|(c, state)| state.filter(|&(share, d, max)| share <= low && d <= HEAL_RANGE && word_tells(share, max)).map(|(share, ..)| (share, c)));
    Ok(need.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, c)| c.to_string()))
}

/// The names the soldiers called into the last battle bear (Act3c_END_AllyAbilities.txt): a scroll raises none of them (one was read over
/// a Flaming Fist atop the brain in vain, 2026-12-17), and the company's allies bear none of these.
/// (Nor the dead that lay about the Nautiloid's helm before its fight: two scrolls each time it was fought, 2026-12-23. Nor the intellect devourers the Emperor sends into the intermezzo's camp, left behind there with the camp as the party takes the portal: two scrolls
/// were read over two of them, 2026-12-20.)
const CALLED_IN: [&str; 8] =
    ["Helm_Dead_", "Helm_MindFlayer_Dead", "S_END_", "S_LOW_Guildhall_Zhent_Mercenary", "S_LOW_Guildhall_Bodyguard", "S_MOO_AssaultHarper", "S_HAV_HavenOutcasts_", "Intellect_Devourer_"];

/// The allies who fought beside the party (not of it, and none of the summoned, who go when they fall) and lie dead in this fight,
/// nearest `who` first: a scroll of revivify is read over them as over the party's own.
pub(super) fn fallen_beside(player: &Player, who: &str) -> Result<Vec<String>, BridgeError> {
    let Some((_, _, around)) = &player.combat.around else { return Ok(Vec::new()) };
    let others: Vec<&String> =
        around.iter().filter(|c| !same(c, who) && !LIFELESS.iter().any(|l| c.contains(l)) && !CALLED_IN.iter().any(|p| c.starts_with(p)) && !crate::play::party::teammate(player, c)).collect();
    if others.is_empty() {
        return Ok(Vec::new());
    }
    let asks: Vec<Value> = others
        .iter()
        .flat_map(|c| {
            [
                json!({ "query": "IsDead", "args": [c, null] }),
                json!({ "query": "IsAlly", "args": [who, c, null] }),
                json!({ "query": "IsSummon", "args": [c, null] }),
                json!({ "query": "GetDistanceTo", "args": [who, c, null] }),
            ]
        })
        .collect();
    let answers = player.bridge.batch(&asks)?;
    let number = |k: usize, at: &str| answers.get(k).and_then(|a| a.pointer(at)).and_then(Value::as_i64);
    let mut dead: Vec<(f64, String)> = others
        .iter()
        .enumerate()
        .filter(|(i, _)| number(4 * i, "/args/1") == Some(1) && number(4 * i + 1, "/args/2") == Some(1) && number(4 * i + 2, "/args/1") == Some(0))
        .map(|(i, c)| (answers.get(4 * i + 3).and_then(|a| a.pointer("/args/2")).and_then(Value::as_f64).unwrap_or(f64::MAX), c.to_string()))
        .collect();
    dead.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(dead.into_iter().map(|(_, c)| c).collect())
}

/// Whether `who` fights in rages (a barbarian: it reads no scroll in one).
pub(crate) fn rager(player: &Player, who: &str) -> Result<bool, BridgeError> {
    for rage in RAGES {
        if player.bridge.has_spell(who, rage)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether `who` is in a rage.
pub(super) fn raging(player: &Player, who: &str) -> Result<bool, BridgeError> {
    Ok(player.bridge.query("HasActiveStatusWithGroup", &[json!(who), json!(RAGING), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)) == Some(1))
}

/// A bonus action.
#[derive(Debug, Clone, PartialEq)]
pub enum Bonus {
    /// a spell on a target, and what it costs
    Spell(&'static str, String, Cost),
    /// a healing potion to drink (the item)
    Drink(String),
    /// an item of the kit used (see `super::kit`): the item, what it is (for the log), and whether it gives a second
    /// action this turn (a potion of speed)
    Use(String, &'static str, bool),
    /// a healing potion handed over out of another member's pack (the item, and whose it is), to be drunk next
    Hand(String, String),
}

/// The mark of a turn in which its member was handed a healing potion (one is asked for once a turn).
pub(super) const LENT: &str = "kit:lent";
/// The share of its life the holder of a single healing potion has at the least to hand that one over.
const LENDS: f64 = 0.5;

/// The healing potion one of the party hands `who`, who is near death and has none, and who hands it: out of the pack that holds the
/// most, a holder's last only while that holder is hale itself (as a player sends one across; it costs nobody's action). Wyll drank
/// seven in the fight with the necromancer's skeletons while Shadowheart, who had had one, stood four rounds at five hit points,
/// 2026-12-20.
fn lend(player: &mut Player, who: &str) -> Result<Option<(String, String)>, BridgeError> {
    let others: Vec<String> = story::party(player)?.into_iter().filter(|m| !same(m, who)).collect();
    let asked: Vec<(&str, &str)> = others.iter().flat_map(|m| POTIONS.iter().map(move |p| (*p, m.as_str()))).collect();
    let found = player.bridge.items_in_inventories(&asked)?;
    let mut best: Option<(i64, String, &String)> = None;
    for (stacks, giver) in found.chunks(POTIONS.len()).zip(&others) {
        for stack in stacks.iter().flatten() {
            let amount = player.bridge.query("GetStackAmount", &[json!(stack), Value::Null, Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(1);
            if amount < 2 && health(player, giver)?.is_some_and(|share| share <= LENDS) {
                continue;
            }
            if best.as_ref().is_none_or(|(most, ..)| amount > *most) {
                best = Some((amount, stack.clone(), giver));
            }
        }
    }
    Ok(best.map(|(_, item, giver)| (item, giver.clone())))
}

/// The bonus action `who` should take before its action, if any: a healing word for an ally in danger (the party's,
/// or whoever the walkthrough wants kept alive: `guard`), a healing potion when in danger itself, a rage when a blow
/// can follow it (an enemy within `reach`), a spiritual weapon when the fight is worth its slot, a second wind.
pub fn bonus_before(player: &mut Player, who: &str, t: &Turn, foes: &[Foe], reach: f64, guard: &[&str]) -> Result<Option<Bonus>, BridgeError> {
    let own = health(player, who)?;
    // (Two of the party or more in need, one mass healing word for them all, where it is known: Shadowheart cast none of her three
    // healing spells through a lost fight in which three of the four were down, 2026-12-21.)
    if let Some(cost) = can_cast(player, who, t, MASS_WORD, 0.0)? {
        let members = story::party(player)?;
        let names: Vec<&str> = members.iter().map(String::as_str).collect();
        let needy = healths(player, who, &names)?.into_iter().flatten().filter(|(share, d, _)| *share <= LOW && *d <= HEAL_RANGE).count();
        if needy >= MASS_NEEDY {
            return Ok(Some(Bonus::Spell(MASS_WORD, who.to_string(), cost)));
        }
    }
    if let Some(cost) = can_cast(player, who, t, "Target_HealingWord", 0.0)? {
        let mut worst: Option<(f64, String)> = None;
        // (The healer itself sooner than the others: with it down, nobody is healed.)
        // (A thing kept whole, as Halsin's portal, is no one a healing word heals.)
        let mut kept = Vec::new();
        for g in guard {
            if !player.bridge.is("IsItem", g)? {
                kept.push((g.to_string(), GUARDED_LOW));
            }
        }
        let allies: Vec<(String, f64)> = story::party(player)?.into_iter().map(|a| if same(&a, who) { (a, OWN_LOW) } else { (a, LOW) }).chain(kept).collect();
        let names: Vec<&str> = allies.iter().map(|(a, _)| a.as_str()).collect();
        let shares = healths(player, who, &names)?;
        for ((ally, low), state) in allies.into_iter().zip(shares) {
            let Some((share, d, max)) = state else { continue };
            let near = (same(&ally, who) || d <= HEAL_RANGE) && word_tells(share, max);
            // (Measured against its own threshold: the nearer to it, the less urgent.)
            if share <= low && near && worst.as_ref().is_none_or(|(w, _)| share / low < *w) {
                worst = Some((share / low, ally));
            }
        }
        if let Some((_, ally)) = worst {
            return Ok(Some(Bonus::Spell("Target_HealingWord", ally, cost)));
        }
        // (Nobody of the party needing it: an ally beside it, down or nearly.)
        if let Some(ally) = ally_in_need(player, who, ALLY_LOW)? {
            return Ok(Some(Bonus::Spell("Target_HealingWord", ally, cost)));
        }
    }
    // (A second wind before a potion: it costs no potion, and comes back with a short rest. Lae'zel drank potions through a lost fight with
    // it unused, 2026-12-21.)
    if t.bonus > 0 && own.is_some_and(|share| share < 0.5) {
        if let Some(cost) = can_cast(player, who, t, "Shout_SecondWind", 0.0)? {
            return Ok(Some(Bonus::Spell("Shout_SecondWind", who.to_string(), cost)));
        }
    }
    // (Outnumbered badly, a potion is drunk sooner: a few blows in one round take more than the last of it.)
    let drink = if foes.len() >= OUTNUMBERED || super::kit::all_out(player) { DRINK_OUTNUMBERED } else { DRINK };
    // (The party's own only: a conjured weapon was handed eight of its potions, one a round, while Karlach fell beside it, 2026-12-22.)
    let ours = crate::play::story::party(player)?.iter().any(|member| same(member, who));
    if ours && t.bonus > 0 && own.is_some_and(|share| share <= drink) {
        let asked: Vec<(&str, &str)> = POTIONS.iter().map(|p| (*p, who)).collect();
        if let Some(item) = player.bridge.items_in_inventories(&asked)?.into_iter().flatten().next() {
            return Ok(Some(Bonus::Drink(item)));
        }
        // (None of its own: one out of another's pack, drunk once it is there.)
        if !t.used.iter().any(|u| u == LENT) {
            if let Some((item, giver)) = lend(player, who)? {
                return Ok(Some(Bonus::Hand(item, giver)));
            }
        }
    }
    if foes.iter().any(|e| e.distance <= reach) && !raging(player, who)? {
        for rage in RAGES {
            if let Some(cost) = can_cast(player, who, t, rage, 0.0)? {
                return Ok(Some(Bonus::Spell(rage, who.to_string(), cost)));
            }
        }
    }
    if t.bonus > 0 {
        if let Some(bonus) = super::kit::bonus(player, who, foes, true)? {
            return Ok(Some(bonus));
        }
        if let Some(bonus) = classes::open(player, who, t, foes)? {
            return Ok(Some(bonus));
        }
    }
    if !player.combat.summoned.contains(guid(who)) {
        if let Some(cost) = can_cast(player, who, t, "Target_SpiritualWeapon", 0.0)? {
            // A spiritual weapon fights beside the cleric for the rest of the fight: summoned once, by an enemy in
            // sight, when the fight is more than one weak enemy.
            let near = foes.iter().filter(|e| e.seen && e.distance <= cost.range.unwrap_or(SPELL_RANGE)).min_by(|a, b| a.distance.total_cmp(&b.distance));
            if let Some(enemy) = near.filter(|e| foes.len() >= 2 || e.hp >= WEAPON_WORTH) {
                player.combat.summoned.insert(guid(who).to_string());
                return Ok(Some(Bonus::Spell("Target_SpiritualWeapon", enemy.name.clone(), cost)));
            }
        }
    }
    if own.is_some_and(|share| share < 0.5) {
        if let Some(cost) = can_cast(player, who, t, "Shout_SecondWind", 0.0)? {
            return Ok(Some(Bonus::Spell("Shout_SecondWind", who.to_string(), cost)));
        }
    }
    if t.bonus > 0 {
        // (Nothing better for the bonus action: a coating on the weapon.)
        return super::kit::bonus(player, who, foes, false);
    }
    Ok(None)
}

/// The bonus action `who` (standing at `here`) should take once its action is spent, if any: a berserker's frenzied
/// strike at an enemy in reach.
pub fn bonus_after(player: &Player, who: &str, t: &Turn, foes: &[Foe], focus: &[&str], here: Pos) -> Result<Option<Bonus>, BridgeError> {
    let Some(cost) = can_cast(player, who, t, "Target_FrenziedStrike", 0.0)? else { return classes::follow_up(player, who, t, foes, focus, here) };
    let near: Vec<Foe> = foes.iter().filter(|e| in_reach(here, e)).cloned().collect();
    let Some(enemy) = target(&near, focus, &[], MELEE_REACH) else { return Ok(None) };
    Ok(raging(player, who)?.then(|| Bonus::Spell("Target_FrenziedStrike", enemy.name.clone(), cost)))
}

/// Whether `spell` is worth a slot of this level (see [`WORTH`]).
pub(super) fn worth(spell: &str, slot: Option<i64>) -> bool {
    WORTH.iter().find(|(s, _)| *s == spell).is_none_or(|(_, most)| slot.is_none_or(|level| level <= *most))
}

/// Whether spirit guardians surround `who`.
pub(crate) fn guarded(player: &Player, who: &str) -> Result<bool, BridgeError> {
    for status in GUARDED {
        if player.bridge.has_status(who, status)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Where everybody stands whom a blast must not catch (see [`bystanders`]), the party's own among them.
pub(super) fn friends(player: &Player, who: &str, foes: &[Foe]) -> Result<Vec<Pos>, BridgeError> {
    bystanders(player, who, foes, true)
}

/// Where everybody stands whom a blast must not catch: whoever stands by that is none of the `foes`, and whatever the walkthrough
/// wants kept whole; and, with `own`, the party's own and `who` itself (an evoker's blasts leave those whole); the dead left out.
pub(super) fn bystanders(player: &Player, who: &str, foes: &[Foe], own: bool) -> Result<Vec<Pos>, BridgeError> {
    // (Everybody else around: the party's, and whoever stands by that is no enemy.)
    let around = player.combat.around.as_ref().map(|(_, _, found)| found.clone()).unwrap_or_default();
    let party: Vec<String> = player.story.party.as_ref().map(|(_, p)| p.clone()).unwrap_or_default();
    let ours = |c: &str| same(c, who) || party.iter().any(|p| same(p, c)) || crate::play::party::teammate(player, c);
    let others: Vec<&String> = around.iter().filter(|c| !foes.iter().any(|f| same(&f.name, c)) && (own || !ours(c))).collect();
    let party: Vec<String> = if own { party.iter().cloned().chain(std::iter::once(who.to_string())).collect() } else { Vec::new() };
    // (And whatever the walkthrough wants kept whole: a fire flask thrown at the shades beside Halsin's portal burnt a
    // third of the portal away.)
    let guarded = player.combat.guarded.clone();
    let names: Vec<&str> = party.iter().map(String::as_str).chain(others.iter().map(|c| c.as_str())).chain(guarded).collect();
    let asks: Vec<Value> = names.iter().flat_map(|n| [json!({ "query": "GetPosition", "args": [n, null, null, null] }), json!({ "query": "IsDead", "args": [n, null] })]).collect();
    let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)? };
    Ok((0..names.len())
        .filter(|i| answers.get(2 * i + 1).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64) != Some(1))
        .filter_map(|i| {
            let at = answers.get(2 * i)?;
            Some([at.pointer("/args/1")?.as_f64()?, at.pointer("/args/2")?.as_f64()?, at.pointer("/args/3")?.as_f64()?])
        })
        .collect())
}

/// Whom a blast of `radius` metres is aimed at from within `range`: the enemy in sight whose blast catches the most
/// enemies (two or more, or one with `alone` life or more) and none of the party's own nor of those standing by who are
/// not enemies; None when there is none.
pub(super) fn blast_at(player: &Player, who: &str, foes: &[Foe], radius: f64, range: f64, alone: Option<i64>) -> Result<Option<String>, BridgeError> {
    let flat = |a: Pos, b: Pos| crate::bridge::osi::flat_distance(a, b);
    let near = |a: Pos, b: Pos| flat(a, b) <= radius && (a[1] - b[1]).abs() <= MELEE_HEIGHT;
    let mut caught: Vec<(usize, i64, &Foe)> = foes
        .iter()
        .filter(|e| e.seen && e.distance <= range)
        .map(|e| {
            let hit: Vec<&Foe> = foes.iter().filter(|o| near(o.at, e.at)).collect();
            (hit.len(), hit.iter().map(|o| o.hp).sum(), e)
        })
        .filter(|(n, hp, _)| *n >= 2 || alone.is_some_and(|worth| *hp >= worth))
        .collect();
    if caught.is_empty() {
        return Ok(None);
    }
    caught.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let friends = friends(player, who, foes)?;
    Ok(caught.into_iter().find(|(_, _, e)| friends.iter().all(|f| flat(*f, e.at) > radius + CLEAR_OF_BLAST)).map(|(_, _, e)| e.name.clone()))
}

/// A spell that takes enemies out of the fight, when one is worth it: a cleric's turn undead when the undead press
/// close (once a fight), a wizard's sleep against a crowd, a cleric's hold person on the strongest humanoid in reach
/// (once a fight; the undead are not held, whatever their name says: a cultist's ghoul is no person).
pub fn control(player: &mut Player, who: &str, t: &Turn, foes: &[Foe], focus: &[&str], sparing: bool) -> Result<Option<(&'static str, String, Cost)>, BridgeError> {
    if !player.combat.turned.contains(guid(who)) && foes.iter().filter(|e| e.distance <= TURN_RANGE && undead(&e.name)).count() >= 2 {
        if let Some(cost) = can_cast(player, who, t, "Shout_TurnUndead", 0.0)? {
            player.combat.turned.insert(guid(who).to_string());
            return Ok(Some(("Shout_TurnUndead", who.to_string(), cost)));
        }
    }
    // In a melee of many the cleric's spirit guardians come before everything (see below): a halt stops one enemy for a
    // turn, they wear down all who close in, every turn. (Moonrise's hall was lost twice with a halt cast each turn on
    // its two leaders and the guardians called in the fourth round, or never.)
    let guarded = (guid(who).to_string(), GUARDIANS.to_string());
    // (Never where somebody is to be left alive: they burn whoever comes near, down or not, and the Stone Lord died of them twice, knocked out, 2026-12-22.)
    let burns = player.combat.sparing;
    if !sparing && !burns && foes.len() >= GUARDIANS_MELEE && !player.combat.used.contains(&guarded) {
        if let Some(cost) = can_cast(player, who, t, GUARDIANS, 0.0)? {
            // (Against many from the highest slot it is worth: a die more for each level, on each enemy, every turn.)
            let cost = if foes.len() >= GUARDIANS_MELEE { super::budget::dearest(player, who, &cost, GUARDIANS_SLOT)? } else { cost };
            player.combat.used.insert(guarded.clone());
            return Ok(Some((GUARDIANS, who.to_string(), cost)));
        }
    }
    // The one the walkthrough names as the fight's leader is kept from striking before anything else is cast (the
    // fight turns on what he does: Marcus fells Isobel in three rounds): commanded to halt turn after turn while
    // the slots last, each turn his will fails him a turn he loses.
    if let Some(leader) = foes.iter().find(|e| e.seen && !sheds(&e.name) && e.distance <= SPELL_RANGE && focus.iter().any(|f| same(&e.name, f))) {
        if !undead(&leader.name) && !player.bridge.has_status(&leader.name, "COMMAND_HALT")? {
            if let Some(cost) = can_cast(player, who, t, HALT, 0.0)? {
                return Ok(Some((HALT, leader.name.clone(), cost)));
            }
        }
    }
    // The spell that burns, freezes or shocks the most of them at once and nobody else: nothing else does as much.
    if let Some(blast) = super::blasts::best(player, who, t, foes)? {
        return Ok(Some(blast));
    }
    // A cleric of the fifth level calls its spirit guardians against more than one enemy (once a fight): they wear
    // down every enemy within three metres of it, turn after turn, and the cleric then keeps among the enemies
    // (see `super`). They take its whole mind: no blessing beside them.
    if !sparing && !burns && foes.len() >= GUARDIANS_CROWD && !player.combat.used.contains(&guarded) {
        if let Some(cost) = can_cast(player, who, t, GUARDIANS, 0.0)? {
            // (Against many from the highest slot it is worth: a die more for each level, on each enemy, every turn.)
            let cost = if foes.len() >= GUARDIANS_MELEE { super::budget::dearest(player, who, &cost, GUARDIANS_SLOT)? } else { cost };
            player.combat.used.insert(guarded.clone());
            return Ok(Some((GUARDIANS, who.to_string(), cost)));
        }
    }
    // Against a crowd, the party's best striker (the one with the most life, in reach of the caster) is hasted, once a fight by each caster who knows it:
    // a whole action more each turn does more than anything else a caster has for a crowd of weak foes (the cloister's two dozen).
    let hasted = (guid(who).to_string(), HASTE.to_string());
    if !sparing && foes.len() >= BLESS_CROWD && !player.combat.used.contains(&hasted) {
        if let Some(cost) = can_cast(player, who, t, HASTE, 1.0)? {
            let members = story::party(player)?;
            let names: Vec<&str> = members.iter().map(String::as_str).collect();
            let states = healths(player, who, &names)?;
            let best = members
                .iter()
                .zip(states)
                .filter(|(m, _)| !caster(m) && !same(m, who))
                .filter_map(|(m, state)| state.map(|s| (m, s)))
                .filter(|(_, (share, d, _))| *share > 0.0 && *d <= SPELL_RANGE)
                .max_by(|a, b| (a.1).2.total_cmp(&(b.1).2));
            if let Some((target, _)) = best {
                player.combat.used.insert(hasted);
                return Ok(Some((HASTE, target.clone(), cost)));
            }
        }
    }
    // Against a crowd, the party's strikers are blessed first (once a fight: its two targets are whoever leads
    // the party and, by the caster's own hand, the fighter beside them, see `super::cast`).
    let blessed = (guid(who).to_string(), BLESS.to_string());
    if foes.len() >= BLESS_CROWD && !player.combat.used.contains(&blessed) && !player.combat.used.contains(&guarded) {
        if let (Some(cost), Some(host)) = (can_cast(player, who, t, BLESS, 1.0)?, player.story.host().map(str::to_string)) {
            if !same(&host, who) && !player.bridge.is("IsDead", &host)? {
                player.combat.used.insert(blessed);
                return Ok(Some((BLESS, host, cost)));
            }
        }
    }
    let near: Vec<&Foe> = foes.iter().filter(|e| e.seen && !sheds(&e.name) && e.distance <= SPELL_RANGE).collect();
    if near.len() >= SLEEP_CROWD {
        // A wizard's sleep takes an enemy of little life out of the fight for two rounds: worth a slot against a
        // crowd, on the one with the most life that can sleep (the undead cannot; one nearly dead is struck down).
        // Each is tried once a fight: one that stays awake, or is shaken awake, would take slot after slot.
        let slept = |enemy: &str| (guid(enemy).to_string(), SLEEP.to_string());
        let can = |e: &&&Foe| !undead(&e.name) && (SLEEP_LEAST..=SLEEP_MOST).contains(&e.hp) && !e.asleep && !player.combat.used.contains(&slept(&e.name));
        let best = near.iter().filter(can).max_by_key(|e| e.hp).map(|e| e.name.clone());
        if let Some(enemy) = best {
            if let Some(cost) = can_cast(player, who, t, SLEEP, 0.0)? {
                player.combat.used.insert(slept(&enemy));
                return Ok(Some((SLEEP, enemy, cost)));
            }
        }
    }
    // A fight's heavy hitter (the one with the most life, where it has much) is kept from striking: blinded once
    // (it strikes half as true for as long as it fails to shake that off), then commanded to halt turn after turn
    // while the slots last (a turn lost each time its will fails it: no blow of the party's does as much).
    if let Some(enemy) = near.iter().filter(|e| e.hp >= BLIND_WORTH).max_by_key(|e| e.hp) {
        let blinded = (guid(who).to_string(), BLINDNESS.to_string());
        if !player.combat.used.contains(&blinded) {
            if let Some(cost) = can_cast(player, who, t, BLINDNESS, 0.0)? {
                player.combat.used.insert(blinded);
                return Ok(Some((BLINDNESS, enemy.name.clone(), cost)));
            }
        }
        if !undead(&enemy.name) && !player.bridge.has_status(&enemy.name, "COMMAND_HALT")? {
            if let Some(cost) = can_cast(player, who, t, HALT, 0.0)? {
                return Ok(Some((HALT, enemy.name.clone(), cost)));
            }
        }
    }
    if !player.combat.held.contains(guid(who)) {
        if let Some(cost) = can_cast(player, who, t, "Target_HoldPerson", 0.0)? {
            let own = player.bridge.level(who)?.unwrap_or(1);
            let mut strongest: Option<(i64, &Foe)> = None;
            for e in near.iter().filter(|e| HUMANOIDS.iter().any(|h| e.name.contains(h)) && !undead(&e.name)) {
                let level = player.bridge.level(&e.name)?.unwrap_or(0);
                // (Worth a slot on one at least the caster's match.)
                if level >= own && strongest.as_ref().is_none_or(|(l, _)| level > *l) {
                    strongest = Some((level, e));
                }
            }
            if let Some((_, enemy)) = strongest {
                player.combat.held.insert(guid(who).to_string());
                return Ok(Some(("Target_HoldPerson", enemy.name.clone(), cost)));
            }
        }
    }
    // A hold monster on the heavy hitter of a fight (not the undead, which no hold takes): once a fight by each who knows it, and not
    // while a spell of the mind is kept up (`can_cast` sees to that).
    let held = (guid(who).to_string(), HOLD_MONSTER.to_string());
    if !sparing && !player.combat.used.contains(&held) {
        if let Some(enemy) = near.iter().filter(|e| e.hp >= HOLD_MONSTER_WORTH && !undead(&e.name) && !e.asleep).max_by_key(|e| e.hp) {
            if let Some(cost) = can_cast(player, who, t, HOLD_MONSTER, 0.0)? {
                player.combat.used.insert(held);
                return Ok(Some((HOLD_MONSTER, enemy.name.clone(), cost)));
            }
        }
    }
    Ok(None)
}

/// The spell `who` strikes with from afar, if it has one it can pay for: a damaging spell while its slots last (a
/// fight is won by its first rounds), else a cantrip; with `cantrip`, a cantrip only. Who fights with a weapon
/// shoots with the bow or crossbow it carries sooner than it casts (its arm is better than its mind, and a
/// barbarian in a rage casts nothing at all).
pub fn ranged(player: &Player, who: &str, t: &Turn, cantrip: bool) -> Result<Option<(&'static str, Cost)>, BridgeError> {
    if !cantrip {
        for (spell, keep) in SLOT_SPELLS {
            if let Some(cost) = can_cast(player, who, t, spell, keep)? {
                return Ok(Some((spell, cost)));
            }
        }
    }
    if !caster(who) {
        if let Some(cost) = can_cast(player, who, t, SHOT, 0.0)? {
            return Ok(Some((SHOT, cost)));
        }
        if raging(player, who)? {
            return Ok(None);
        }
    }
    let cleric = same(who, story::walkthrough::SHADOWHEART);
    for spell in cleric.then_some(CLERIC_CANTRIP).into_iter().chain(CANTRIPS) {
        if let Some(cost) = can_cast(player, who, t, spell, 0.0)? {
            return Ok(Some((spell, cost)));
        }
    }
    Ok(None)
}

/// How near a downed ally an enemy stands to strike it down again the moment it is up.
const STANDS_OVER: f64 = 3.0;

/// A party member other than `who` who is down (0 hit points, not dead) near enough to be helped up soon, and whom
/// nobody is helping up already; with how far it is. (Not one helped up before in this fight who lies at an enemy's
/// feet again: stood up with one hit point there, it is struck down before it acts. The party's actions went on that
/// turn after turn, each helper falling in its turn, for two and a half minutes of the drow's fight, 2026-12-18.)
pub fn downed_ally(player: &mut Player, who: &str, foes: &[Foe]) -> Result<Option<(String, f64)>, BridgeError> {
    for ally in story::party(player)? {
        if same(&ally, who) || player.bridge.is("IsDead", &ally)? || player.combat.helped.get(guid(&ally)).is_some_and(|t| t.elapsed() < HELP_TIME) {
            continue;
        }
        if player.bridge.hitpoints(&ally)? == Some(0) {
            let Some(d) = player.bridge.distance(who, &ally)?.filter(|d| *d < HELP_FAR) else { continue };
            if player.combat.helped.contains_key(guid(&ally)) {
                let at = player.bridge.position(&ally)?.unwrap_or_default();
                if foes.iter().any(|f| !f.asleep && crate::bridge::osi::flat_distance(f.at, at) <= STANDS_OVER) {
                    continue;
                }
            }
            return Ok(Some((ally, d)));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy with these hit points at this distance, in sight or not.
    fn foe(name: &str, hp: i64, distance: f64, seen: bool) -> Foe {
        Foe { name: name.into(), distance, hp, seen, at: [distance, 0.0, 0.0], asleep: false, controller: false }
    }

    #[test]
    fn the_weakest_in_reach_is_struck_unless_the_walkthrough_names_another() {
        let marcus = "S_HAV_FlamingSpy_acb1dd9e-952b-4281-8e30-ec6f671493a6";
        let foes = vec![foe("S_Ghoul_1", 30, 4.0, true), foe("S_Ghoul_2", 12, 15.0, true), foe(marcus, 70, 12.0, true), foe("S_Ghoul_3", 5, 40.0, true), foe("S_Ghoul_4", 2, 6.0, false)];
        assert_eq!(target(&foes, &[], &[], 18.0).map(|e| e.name.as_str()), Some("S_Ghoul_2"), "a caster's reach: the weakest in sight within it");
        assert_eq!(target(&foes, &[], &[], 9.0).map(|e| e.name.as_str()), Some("S_Ghoul_1"), "a walker's reach: the one it gets to");
        assert_eq!(target(&foes, &[marcus], &[], 9.0).map(|e| e.name.as_str()), Some(marcus), "the leader first, wherever he stands");
        assert_eq!(target(&foes, &[marcus], &[marcus.to_string(), "S_Ghoul_1".to_string()], 9.0).map(|e| e.name.as_str()), Some("S_Ghoul_2"), "out of reach: the nearest other in sight");
        let hidden = vec![foe("S_Ghoul_4", 2, 6.0, false), foe(marcus, 70, 3.0, false)];
        assert_eq!(target(&hidden, &[marcus], &[], 9.0).map(|e| e.name.as_str()), Some(marcus), "none in sight: the nearest, walked towards");
        let behind = vec![foe("S_Ghoul_1", 30, 4.0, true), foe(marcus, 70, 12.0, false)];
        assert_eq!(target(&behind, &[marcus], &[], 9.0).map(|e| e.name.as_str()), Some(marcus), "the leader out of sight: walked towards");
        assert_eq!(target(&[], &[marcus], &[], 9.0), None);
    }

    #[test]
    fn the_sleeping_are_left_to_it_while_another_stands() {
        let mut foes = vec![foe("S_Goblin_1", 9, 3.0, true), foe("S_Goblin_2", 20, 5.0, true)];
        foes[0].asleep = true;
        assert_eq!(target(&foes, &[], &[], 9.0).map(|e| e.name.as_str()), Some("S_Goblin_2"));
        foes[1].asleep = true;
        assert_eq!(target(&foes, &[], &[], 9.0).map(|e| e.name.as_str()), Some("S_Goblin_1"), "all asleep: the weakest all the same");
        // A turned ghoul with next to no life left is struck down while it flees; one with more is left to flee.
        let mut undead = vec![foe("S_Ghoul_1", 5, 3.0, true), foe("S_Skeleton", 40, 5.0, true), foe("S_Ghoul_2", 20, 4.0, true)];
        undead[0].asleep = true;
        undead[2].asleep = true;
        assert_eq!(target(&undead, &[], &[], 9.0).map(|e| e.name.as_str()), Some("S_Ghoul_1"));
        undead[0].hp = 15;
        assert_eq!(target(&undead, &[], &[], 9.0).map(|e| e.name.as_str()), Some("S_Skeleton"));
    }

    #[test]
    fn a_weapon_reaches_who_stands_near_on_the_same_floor() {
        let mut flying = foe("S_HAV_FlyingGhoul_001", 30, 2.0, true);
        assert!(in_reach([0.0, 0.0, 0.0], &flying));
        flying.at[1] = 6.0;
        assert!(!in_reach([0.0, 0.0, 0.0], &flying), "overhead");
        assert!(!in_reach([0.0, 0.0, 0.0], &foe("S_Far", 30, 5.0, true)));
        assert!(caster("S_Player_Gale_ad9af97d-75da-406a-ae13-7071c563f604") && !caster("S_Player_Laezel_58a69333-40bf-8358-1d17-fff240d7fb12"));
        assert!(undead("S_HAV_FlyingGhoul_001") && !undead("S_HAV_FlamingSpy"));
        assert!(undead("S_HAV_Wave0_Wraith_001") && undead("S_HAV_Wave0_Shadow_008") && undead("S_TWN_BasementShadows_001"));
        assert!(!undead("S_DEN_ShadowDruid_001"), "a shadow druid is a living one");
    }
}
