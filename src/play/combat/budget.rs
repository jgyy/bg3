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
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::bridge::osi::{guid, same};
use crate::bridge::taken::Spent;
use crate::bridge::{Bridge, BridgeError};
use crate::logging::Logger;
use crate::map::stats::{self, Stats};
use crate::play::story::walkthrough::{ASTARION, GALE, HALSIN, JAHEIRA, KARLACH, LAEZEL, MINSC, MINTHARA, SHADOWHEART, WYLL};
use crate::play::Player;
use crate::{log_debug, log_info};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.budget");

/// The files of the game's data that describe spells.
const SPELL_FILES: [&str; 9] =
    ["Spell_Target.txt", "Spell_Shout.txt", "Spell_Projectile.txt", "Spell_Zone.txt", "Spell_Rush.txt", "Spell_Throw.txt", "Spell_Teleportation.txt", "Spell_Wall.txt", "Spell_ProjectileStrike.txt"];
/// Costs the turn itself counts, or the engine does (the metres walked, the reactions it takes by itself), and what
/// comes back every turn.
const NOT_KEPT: [&str; 8] = ["ActionPoint", "BonusActionPoint", "Movement", "ReactionActionPoint", "SneakAttack_Charge", "SwarmCharge", "CurvingShot_Charge", "EyeStalkActionPoint"];
/// The resources a short rest brings back (the others come back with a long rest).
const SHORT_REST: [&str; 8] = ["ChannelDivinity", "SuperiorityDie", "KiPoint", "ChannelOath", "WildShape", "ArcaneShot", "TidesOfChaos", "WeaponActionPoint"];
/// The resources of the classes' own a fight spends, slots apart: all that a rest brings back and that the bot's orders pay for, for the game's HUD to show each as it goes (the user,
/// 2026-12-27: "update replenishable resources count in game ui after using skills and etc in battle").
const OWN: [&str; 17] = [
    "Rage",
    "SuperiorityDie",
    "ChannelDivinity",
    "ChannelOath",
    "KiPoint",
    "SorceryPoint",
    "BardicInspiration",
    "LayOnHandsCharge",
    "WildShape",
    "WarPriestActionPoint",
    "ArcaneRecoveryPoint",
    "NaturalRecoveryPoint",
    "LuckPoint",
    "TidesOfChaos",
    "WeaponActionPoint",
    "ArcaneShot",
    "FungalInfestationCharge",
];
/// The slots of the spells a character learnt by a lesson or from its level: most casters'.
const SLOTS: &str = "SpellSlot";
/// A warlock's own slots: few, all of its highest level, and back with a short rest.
const PACT_SLOTS: &str = "WarlockSpellSlot";
/// The highest level a warlock's slots come in.
const TOP_PACT_SLOT: i64 = 5;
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
    /// whether that slot is a warlock's own
    pub pact: bool,
    /// what else it takes (a rage, a channel divinity), by the game's names, each as often as it is taken
    pub other: Vec<String>,
    /// how often it may be used
    pub cooldown: Cooldown,
    /// how far it reaches, in metres, when the data says so in metres
    pub range: Option<f64>,
    /// whether it lasts only while its caster keeps its mind on it (another such ends it)
    pub concentration: bool,
    /// whether it is cast with words (none is, by one silenced)
    pub verbal: bool,
    /// whether the game itself takes what it costs beside the turn's time, as the blow lands (a manoeuvre's die, a smite's slot): it is not
    /// written down here then
    pub on_hit: bool,
    /// the list of choices it is one of, where they are one use between them (a sword's song and its shriek)
    pub one_of: Option<String>,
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
        // (What is paid on a hit (a smite, a manoeuvre, a stunning strike) is written apart, and is paid all the same.)
        // (That part the game does take for a blow the story ordered: three manoeuvres brought a fighter's five dice to two by the game's own count, and
        // with three more off the ledger the last two were never thrown, 2026-12-23.)
        let on_hit = stats.field(spell, "HitCosts").unwrap_or("");
        cost.on_hit = on_hit.split(';').any(|part| part.trim().split(':').next().is_some_and(|name| !name.is_empty() && !NOT_KEPT.contains(&name)));
        // (One spell of the game's asks for a slot both ways, an ensnaring strike from the fourth level: what it is cast at is what it costs, and the bot's to write down.)
        let up_front = stats.field(spell, "UseCosts").unwrap_or("");
        if up_front.contains(SLOTS) && on_hit.contains(SLOTS) {
            cost.on_hit = false;
        }
        for part in on_hit.split(';').chain(up_front.split(';')) {
            let mut words = part.trim().split(':').map(str::trim);
            match words.next() {
                Some("ActionPoint") => cost.action = true,
                Some("BonusActionPoint") => cost.bonus = true,
                // (`SpellSlotsGroup:1:1:2`: one slot of level 2.)
                Some("SpellSlotsGroup") | Some("SpellSlot") => cost.slot = words.next_back().and_then(|level| level.parse().ok()),
                // (`SorceryPoint:3`: three of them, each written down.)
                Some(name) if !name.is_empty() && !NOT_KEPT.contains(&name) => {
                    let many = words.next().and_then(|many| many.parse::<usize>().ok()).unwrap_or(1).max(1);
                    cost.other.extend(std::iter::repeat_n(name.to_string(), many));
                }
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
        let flagged = |flag: &str| stats.field(spell, "SpellFlags").is_some_and(|flags| flags.split(';').any(|f| f.trim() == flag));
        // (The song and the shriek of one sword were both sung in Lae'zel's first turn, the second ending the first: two actions for one, and no player has both between two rests, 2026-12-29.)
        let list = stats.field(spell, "SpellContainerID").filter(|list| !list.is_empty() && *list != spell);
        if let Some(list) = list.filter(|list| stats.field(list, "SpellFlags").is_some_and(|flags| flags.split(';').any(|f| f.trim() == LINKED))) {
            if matches!(cost.cooldown, Cooldown::ShortRest | Cooldown::LongRest) {
                cost.one_of = Some(list.to_string());
            }
        }
        cost.concentration = flagged("IsConcentration");
        cost.verbal = flagged("HasVerbalComponent");
        cost
    }

    /// What it is written down under in the ledger: its slot, what else it takes, and its own name when it may be
    /// used once a rest.
    fn keys(&self, spell: &str) -> Vec<String> {
        let of = if self.pact { PACT_SLOTS } else { SLOTS };
        let paid = self.slot.map(|level| format!("{of}{level}")).into_iter().chain(self.other.iter().cloned());
        let mut keys: Vec<String> = paid.filter(|_| !self.on_hit).collect();
        keys.extend(self.once(spell));
        keys
    }

    /// What its one use between two rests is written down under, where it has no more: its own name, or that of the list it is one of.
    fn once(&self, spell: &str) -> Option<String> {
        let name = self.one_of.as_deref().unwrap_or(spell);
        match self.cooldown {
            Cooldown::ShortRest => Some(format!("{ONCE_SHORT}{name}")),
            Cooldown::LongRest => Some(format!("{ONCE_LONG}{name}")),
            _ => None,
        }
    }
}

/// The mark of a list whose choices are one use between them.
const LINKED: &str = "IsLinkedSpellContainer";
/// Of a spell that opens a choice, the one taken: thunder is resisted least, and leaves no surface behind.
const PREFERRED: &str = "_Thunder";

/// The data of the spells of the game in `game_dir`.
pub(super) fn spells(game_dir: &Path) -> Stats {
    stats::read(game_dir, &SPELL_FILES)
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
            let read = game_dir.map(spells).unwrap_or_default();
            log_info!(LOG, "{} spells and actions in the game's data", read.len());
            super::moves::learn(game_dir, &read);
            super::odds::sums::learn(game_dir);
            self.stats = Some(read);
        }
    }

    /// The name the game is ordered `spell` by, cast from a slot of level `slot`: a spell that opens a choice of spells
    /// is no spell itself (ordered so, it only spent), and one cast from a higher slot has an entry of its own, the base
    /// name giving only the base effect.
    pub fn ordered(&self, spell: &str, slot: Option<i64>) -> String {
        let Some(stats) = &self.stats else { return spell.to_string() };
        let mut name = spell.to_string();
        if let Some(choices) = stats.field(spell, "ContainerSpells") {
            let mut choices = choices.split(';').map(str::trim).filter(|c| !c.is_empty());
            // (One of the choices itself is ordered by its own name.)
            if let Some(first) = choices.clone().next().filter(|_| !choices.clone().any(|c| c == spell)) {
                name = choices.find(|c| c.ends_with(PREFERRED)).unwrap_or(first).to_string();
            }
        }
        if let Some(slot) = slot {
            let higher = format!("{name}_{slot}");
            if stats.field(&higher, "RootSpellID") == Some(name.as_str()) {
                name = higher;
            }
        }
        name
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
    /// what the screen was told last that the party is low on, and when
    #[serde(skip)]
    told: Option<(String, Instant)>,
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

    /// Whether something of what `cost` takes is written down as spent by `who`.
    pub fn owes(&self, who: &str, cost: &Cost) -> bool {
        cost.keys("").iter().any(|key| self.spent(who, key) > 0)
    }

    /// A short rest: what it brings back is no longer spent.
    pub fn short_rest(&mut self) {
        for spent in self.spent.values_mut() {
            spent.retain(|key, _| !key.starts_with(ONCE_SHORT) && !key.starts_with(PACT_SLOTS) && !SHORT_REST.contains(&key.as_str()));
        }
    }

    /// What a potion gave back to `who` alone: a long rest's worth (`whole`: nothing of its own is spent any more), else a
    /// short rest's and the spell slots of the first two levels.
    pub fn restored(&mut self, who: &str, whole: bool) {
        if whole {
            self.spent.remove(guid(who));
        } else if let Some(spent) = self.spent.get_mut(guid(who)) {
            let low = [format!("{SLOTS}1"), format!("{SLOTS}2")];
            spent.retain(|key, _| !key.starts_with(ONCE_SHORT) && !key.starts_with(PACT_SLOTS) && !SHORT_REST.contains(&key.as_str()) && !low.contains(key));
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

impl super::Combat {
    /// Brings the ledger up to date with those made whole at once, all of them since the story was loaded in `whole` (as with
    /// the rests: a list grown shorter is a new story's, and those in it at the first look were counted before). The pool of Raphael's boudoir
    /// gave Shadowheart all her spells back, and the ledger still had her at two slots of sixteen, 2026-12-23.
    pub(in crate::play) fn made_whole(&mut self, whole: &[String]) {
        for who in self.whole.and_then(|seen| whole.get(seen..)).unwrap_or_default() {
            log_info!(LOG, "{who} is made whole, as by a long rest: what it spent is back");
            self.ledger.restored(who, true);
        }
        self.whole = Some(whole.len());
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
            let has = player.bridge.resource(who, SLOTS, slot)?.unwrap_or(0.0);
            if has <= 0.0 && slot > level {
                break;
            }
            if has - f64::from(ledger.spent(who, &format!("{SLOTS}{slot}"))) >= 1.0 + if slot == level { keep } else { 0.0 } {
                from = Some((slot, false));
                break;
            }
        }
        // (A warlock has none of those: its own, all of one level.)
        if from.is_none() {
            for slot in level..=TOP_PACT_SLOT {
                let has = player.bridge.resource(who, PACT_SLOTS, slot)?.unwrap_or(0.0);
                if has - f64::from(ledger.spent(who, &format!("{PACT_SLOTS}{slot}"))) >= 1.0 {
                    from = Some((slot, true));
                    break;
                }
            }
        }
        let Some((slot, pact)) = from else { return Ok(None) };
        (cost.slot, cost.pact) = (Some(slot), pact);
    }
    for name in &cost.other {
        let has = player.bridge.resource(who, name, 0)?.unwrap_or(0.0);
        if has - f64::from(ledger.spent(who, name)) < cost.other.iter().filter(|other| *other == name).count() as f64 {
            return Ok(None);
        }
    }
    let free = cost.once(spell).is_none_or(|once| ledger.spent(who, &once) == 0);
    Ok(free.then_some(cost))
}

/// Has `who` pay for `spell`, cast outside of a fight, out of what its rests gave it: whether it could, and it is written down then.
/// (The veil the party sneaks under is a spell of the second level, and was cast for nothing until 2026-12-25: "just make sure no cheating is there", the user.)
pub(crate) fn pays(player: &mut Player, who: &str, spell: &str) -> Result<bool, BridgeError> {
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    let Some(paid) = payable(player, who, spell, &player.combat.costs.of(spell), 0.0)? else { return Ok(false) };
    player.combat.ledger.charge(who, &paid, spell);
    Ok(true)
}

/// `cost`, which `who` can pay, out of the highest slot it has left up to the level `most` (as it is where that is no higher).
pub(crate) fn dearest(player: &Player, who: &str, cost: &Cost, most: i64) -> Result<Cost, BridgeError> {
    let Some(level) = cost.slot.filter(|_| !cost.pact) else { return Ok(cost.clone()) };
    for slot in (level + 1..=most).rev() {
        let has = player.bridge.resource(who, SLOTS, slot)?.unwrap_or(0.0);
        if has - f64::from(player.combat.ledger.spent(who, &format!("{SLOTS}{slot}"))) >= 1.0 {
            return Ok(Cost { slot: Some(slot), ..cost.clone() });
        }
    }
    Ok(cost.clone())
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

/// One kind of what a character's rests give it: what it is written down under, how many are left and how many it has.
type Left = (String, f64, f64);

/// The kinds of what the rests give, each with its level (0 for what has none).
fn kinds() -> Vec<(&'static str, i64)> {
    let levels = (1..=TOP_SLOT).map(|level| (SLOTS, level)).chain((1..=TOP_PACT_SLOT).map(|level| (PACT_SLOTS, level)));
    levels.chain(OWN.map(|name| (name, 0))).collect()
}

/// The turn's bonus action, by the game's name: taken off the count its HUD shows as a slot is, and there again as the turn ends.
const BONUS: &str = "BonusActionPoint";

/// All that may be taken off the game's counts.
fn all_kinds() -> Vec<(&'static str, i64)> {
    kinds().into_iter().chain(std::iter::once((BONUS, 0))).collect()
}

/// How many of the game's `has` action points are taken off as the turn has `left` where its HUD showed `shown`: what was spent since, no more than there are.
/// (One given meanwhile, a surge's or a haste's, the game counts itself.)
fn spent_points(shown: u32, left: u32, has: f64) -> u32 {
    shown.saturating_sub(left).min(has.max(0.0) as u32)
}

/// Has the game's HUD show the action and the bonus action of `member`'s turn as spent once what they went on is done. ("MUST update replenishable resources in existing game UI during
/// battle not just your internal bot variables", the user, 2026-12-26: the HUD showed both as unspent through every turn, for the game takes neither for what the story orders.)
fn show_turn(player: &mut Player, member: &str) -> Result<(), BridgeError> {
    let turn = player.combat.turn.iter().find(|(who, _)| same(who, member)).map(|(who, t)| (who.clone(), t.actions, t.bonus, t.blows, t.shown));
    let Some((who, actions, bonus, blows, shown)) = turn else {
        player.bridge.take_off(member, BONUS, 0, 0)?;
        return Ok(());
    };
    // (The extra attack's blows are the action's: it is spent with the last.)
    let Some(shown) = shown.filter(|_| blows == 0) else { return Ok(()) };
    if actions < shown.0 {
        let off = spent_points(shown.0, actions, player.bridge.resource(member, "ActionPoint", 0)?.unwrap_or(0.0));
        if off > 0 {
            player.bridge.call("AddActionPoints", &[json!(member), json!(-i64::from(off))])?;
        }
    }
    let most = shown.1.max(bonus);
    player.bridge.take_off(member, BONUS, 0, most - bonus)?;
    if let Some(t) = player.combat.turn.get_mut(&who) {
        t.shown = Some((actions, most));
    }
    Ok(())
}

/// Brings the ledger up to date with the rests the events tell of, and the game's own counts, which its HUD shows, up to date with the ledger.
pub(in crate::play) fn keep_books(player: &mut Player) {
    player.combat.rested(player.state.short_rests, player.state.long_rests);
    player.combat.made_whole(&player.state.whole);
    // (Nothing answers under a film or a loading screen, and a game just loaded has its ledger laid open a moment later.)
    if player.no_hud_since.is_none() && player.state.stories == player.stories_seen {
        if let Err(e) = show_spent(player) {
            log_debug!(LOG, "what is spent could not be shown: {e}");
        }
    }
}

/// Has the game's count of each thing the rests give lack what the ledger says is spent of it (see [`crate::bridge::Bridge::settle`]). Nobody's whose order is under way: what it costs is
/// there till it is cast, and gone as it is, while the HUD still shows its caster. (It was only once the spell had landed, as the turn passed to the next, 2026-12-28.)
fn show_spent(player: &mut Player) -> Result<(), BridgeError> {
    let story = player.state.stories;
    let kinds = kinds();
    if !player.bridge.taken_in(story) {
        let mut everybody: Vec<String> = crate::play::story::party(player)?.iter().map(|m| guid(m).to_string()).collect();
        everybody.extend(player.combat.ledger.spent.keys().filter(|who| !everybody.contains(who)).cloned().collect::<Vec<_>>());
        player.bridge.give_all_back(Some(story), &everybody, &all_kinds())?;
        return Ok(());
    }
    let mut members = crate::play::story::party(player)?;
    members.retain(|member| !player.combat.turn.iter().any(|(who, t)| same(who, member) && t.doing.as_ref().is_some_and(|doing| doing.done.is_none())));
    let spent = |(who, (name, level)): (&String, &(&'static str, i64))| {
        let under = if *level > 0 { format!("{name}{level}") } else { (*name).to_string() };
        Spent { who: who.clone(), name, level: *level, spent: player.combat.ledger.spent(who, &under) }
    };
    let all: Vec<Spent> = members.iter().flat_map(|who| kinds.iter().map(move |kind| (who, kind))).map(spent).collect();
    if let Some(changed) = player.bridge.settle(&all, true)? {
        for change in changed {
            log_debug!(LOG, "the game's own count of {change}");
        }
    } else {
        for one in &all {
            player.bridge.take_off(&one.who, one.name, one.level, one.spent)?;
        }
    }
    for member in &members {
        show_turn(player, member)?;
    }
    Ok(())
}

/// Asks the game for a quicksave, none of whose counts lacks what is spent (see [`Bridge::lift_for_a_save`]).
pub(in crate::play) fn save_unmarked(bridge: &Bridge) -> Result<(), BridgeError> {
    bridge.lift_for_a_save()?;
    bridge.input(&json!([{ "key": "f5" }]))?;
    Ok(())
}

/// Gives all that is taken off the game's counts back to everybody who may be of the party, as the bot is stopped: whoever plays on by hand finds nobody short for good.
pub fn give_back(bridge: &Bridge) {
    let known = [SHADOWHEART, LAEZEL, GALE, ASTARION, WYLL, KARLACH, HALSIN, MINTHARA, JAHEIRA, MINSC];
    let everybody: Vec<String> = known.iter().map(|who| guid(who).to_string()).chain(bridge.host_character().ok().flatten()).collect();
    if let Err(e) = bridge.give_all_back(None, &everybody, &all_kinds()) {
        log_debug!(LOG, "nothing given back: {e}");
    }
}

/// What each of the party (by name) has left of what its rests give it.
fn left_of(player: &mut Player) -> Result<Vec<(String, Vec<Left>)>, BridgeError> {
    let kinds = kinds();
    let mut all = Vec::new();
    for member in crate::play::story::party(player)? {
        let asks: Vec<Value> = kinds.iter().map(|(name, level)| json!({ "query": "GetActionResourceValuePersonal", "args": [member, name, level, null] })).collect();
        let answers = player.bridge.batch(&asks)?;
        let left: Vec<Left> = kinds
            .iter()
            .zip(&answers)
            .filter_map(|((name, level), answer)| {
                let has = answer.pointer("/args/3").and_then(Value::as_f64).map(|has| has + player.bridge.taken_off(&member, name, *level)).filter(|has| *has > 0.0)?;
                let under = if *level > 0 { format!("{name}{level}") } else { (*name).to_string() };
                let left = (has - f64::from(player.combat.ledger.spent(&member, &under))).max(0.0);
                Some((under, left, has))
            })
            .collect();
        if !left.is_empty() {
            all.push((called(&member), left));
        }
    }
    Ok(all)
}

/// What a member of the party is called.
pub(crate) fn called(member: &str) -> String {
    let known = NAMES.iter().find(|(id, _)| same(id, member)).map(|(_, name)| *name);
    known.or_else(|| member.strip_prefix("S_Player_").and_then(|name| name.split('_').next())).unwrap_or("the host").to_string()
}

/// The companions by name. (All of them: the story names one by the number alone now and then, and Gale, taken for somebody unknown, was given a fourth power before Shadowheart her second,
/// 2026-12-27.)
const NAMES: [(&str, &str); 10] = [
    (SHADOWHEART, "Shadowheart"),
    (LAEZEL, "Laezel"),
    (GALE, "Gale"),
    (ASTARION, "Astarion"),
    (WYLL, "Wyll"),
    (KARLACH, "Karlach"),
    (HALSIN, "Halsin"),
    (MINTHARA, "Minthara"),
    (JAHEIRA, "Jaheira"),
    (MINSC, "Minsc"),
];

/// Whether `member` is one of the ten companions, who stay with the party.
pub(crate) fn companion(member: &str) -> bool {
    NAMES.iter().any(|(id, _)| same(id, member))
}

/// What each of the party has left of what its rests give it, for the log at a fight's end: "Laezel SuperiorityDie 1/4; Wyll WarlockSpellSlot3 0/2".
pub(crate) fn left_over(player: &mut Player) -> Result<String, BridgeError> {
    let told = left_of(player)?.into_iter().map(|(who, left)| {
        let left: Vec<String> = left.iter().map(|(under, left, has)| format!("{under} {left:.0}/{has:.0}")).collect();
        format!("{who} {}", left.join(", "))
    });
    Ok(told.collect::<Vec<_>>().join("; "))
}

/// The share of a kind of what the rests give at or under which it counts as low.
const LOW: f64 = 0.34;
/// How often the screen is told what is low: when it is something else, and when it is the same as before.
const TOLD_EVERY: (Duration, Duration) = (Duration::from_secs(6), Duration::from_secs(25));

/// What of `left` is low, in words: "Low: Shadowheart 2 of 16 spell slots; Karlach 0 of 5 rages". None when nothing is.
fn low(left: &[(String, Vec<Left>)]) -> Option<String> {
    let words = |under: &str| match under {
        "Rage" => "rages",
        "SuperiorityDie" => "superiority dice",
        "ChannelDivinity" => "channel divinity",
        "ChannelOath" => "channel oath",
        "KiPoint" => "ki points",
        "SorceryPoint" => "sorcery points",
        "BardicInspiration" => "inspirations",
        _ => "spell slots",
    };
    let told: Vec<String> = left
        .iter()
        .filter_map(|(who, kinds)| {
            // (The slots of all levels as one.)
            let mut sums: Vec<(&str, f64, f64)> = Vec::new();
            for (under, left, has) in kinds {
                let word = words(under);
                match sums.iter_mut().find(|(of, _, _)| *of == word) {
                    Some(sum) => (sum.1, sum.2) = (sum.1 + left, sum.2 + has),
                    None => sums.push((word, *left, *has)),
                }
            }
            let few: Vec<String> = sums.iter().filter(|(_, left, has)| *left <= LOW * has).map(|(word, left, has)| format!("{left:.0} of {has:.0} {word}")).collect();
            (!few.is_empty()).then(|| format!("{who} {}", few.join(", ")))
        })
        .collect();
    (!told.is_empty()).then(|| format!("Low: {}", told.join("; ")))
}

/// Tells on the game's own screen what the party is low on: its HUD shows every slot as full, for the game takes none for what the story orders, and only the ledger here knows. ("if low spell
/// slots left and etc at least show it visually", the user, 2026-12-26.)
pub(crate) fn tell_low(player: &mut Player) -> Result<(), BridgeError> {
    if player.combat.ledger.told.as_ref().is_some_and(|(_, at)| at.elapsed() < TOLD_EVERY.0) {
        return Ok(());
    }
    let now = low(&left_of(player)?).unwrap_or_default();
    let same = player.combat.ledger.told.as_ref().filter(|(said, _)| *said == now);
    if same.is_some_and(|(_, at)| at.elapsed() < TOLD_EVERY.1) {
        return Ok(());
    }
    if !now.is_empty() {
        log_info!(LOG, "{now}");
    }
    player.combat.ledger.told = Some((now, Instant::now()));
    Ok(())
}

/// What of a class's own the first of the party to be found so has spent that a short rest gives back: a fighter's surge (its dice went with it), the last of a cleric's
/// channelled divinity or of a monk's points, a warlock's slots. (A short rest costs the camp nothing, and what it gives back is spent in the next fight.)
/// (None where no night may be slept: the last breather is for wounds there. It went on Lae'zel's surge with everybody whole, and the Dark Urge walked on at five
/// hit points of eighty-eight after the next fight, 2026-12-23.)
pub(crate) fn spent_for_short(player: &mut Player) -> Result<Option<String>, BridgeError> {
    if player.story.current().is_some_and(|o| o.stays || o.sleepless) {
        return Ok(None);
    }
    for member in crate::play::story::party(player)? {
        if player.combat.ledger.spent(&member, &format!("{ONCE_SHORT}{}", super::SURGE)) > 0 {
            return Ok(Some(format!("{member} has spent its action surge")));
        }
        for (what, level) in ["ChannelDivinity", "ChannelOath", "KiPoint"].map(|what| (what, 0)).into_iter().chain((1..=TOP_PACT_SLOT).map(|level| (PACT_SLOTS, level))) {
            let has = player.bridge.resource(&member, what, level)?.unwrap_or(0.0);
            let under = if level > 0 { format!("{what}{level}") } else { what.to_string() };
            if has > 0.0 && f64::from(player.combat.ledger.spent(&member, &under)) >= has {
                return Ok(Some(format!("{member} has none of its {what} left")));
            }
        }
    }
    Ok(None)
}

/// The share of their spell slots under which a fight has drained the casters.
const DRAINED: f64 = 0.5;

/// After a fight that drained the casters, the party may take a long rest once more for the hard fight it is bound for: it
/// rests once for each objective, and the one rested for before Moonrise's hall went on up to its roof, with one slot left
/// to either caster, 2026-12-15.
pub(crate) fn rest_once_drained(player: &mut Player) -> Result<(), BridgeError> {
    let Some(name) = player.story.current().filter(|o| o.rested).map(|o| o.name) else { return Ok(()) };
    let (mut left, mut full) = (0.0, 0.0);
    for member in crate::play::story::party(player)? {
        if crate::play::story::upkeep::casts(&member) {
            let (has, rested) = slots(player, &member)?;
            (left, full) = (left + has, full + rested);
        }
    }
    if left < DRAINED * full && player.story.upkeep.rest_again(name) {
        log_info!(LOG, "{name}: the fight left the casters {left:.0} of {full:.0} spell slots: another long rest, where the camp allows it");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spent_action_is_taken_off_the_game_s_count_once() {
        assert_eq!(spent_points(1, 0, 1.0), 1, "spent: the HUD's circle goes out");
        assert_eq!(spent_points(1, 0, 0.0), 0, "the game took it itself");
        assert_eq!(spent_points(0, 1, 1.0), 0, "a surge's: the game gave it");
        assert_eq!(spent_points(2, 1, 2.0), 1, "one of a hasted turn's two");
    }

    #[test]
    fn the_screen_is_told_what_is_low_and_nothing_else() {
        let kind = |under: &str, left: f64, has: f64| (under.to_string(), left, has);
        let party = [
            ("Shadowheart".to_string(), vec![kind("SpellSlot1", 1.0, 4.0), kind("SpellSlot2", 0.0, 3.0), kind("ChannelDivinity", 2.0, 2.0)]),
            ("Karlach".to_string(), vec![kind("Rage", 0.0, 5.0)]),
            ("Laezel".to_string(), vec![kind("SuperiorityDie", 3.0, 5.0)]),
        ];
        assert_eq!(low(&party).as_deref(), Some("Low: Shadowheart 1 of 7 spell slots; Karlach 0 of 5 rages"));
        assert_eq!(low(&party[2..]), None, "enough left");
    }

    #[test]
    fn who_is_made_whole_has_all_it_spent_back() {
        let mut combat = super::super::Combat::default();
        let spend =
            |combat: &mut super::super::Combat| combat.ledger.spent = [("a".to_string(), [("SpellSlot3".to_string(), 3)].into()), ("b".to_string(), [("SpellSlot3".to_string(), 1)].into())].into();
        spend(&mut combat);
        combat.made_whole(&["a".into()]);
        assert_eq!(combat.ledger.spent("a", "SpellSlot3"), 3, "counted before the bot looked");
        combat.made_whole(&["a".into(), "a".into()]);
        assert_eq!((combat.ledger.spent("a", "SpellSlot3"), combat.ledger.spent("b", "SpellSlot3")), (0, 1));
        spend(&mut combat);
        combat.made_whole(&[]);
        assert_eq!(combat.ledger.spent("a", "SpellSlot3"), 3, "another story was loaded");
    }

    #[test]
    fn what_the_game_takes_as_a_blow_lands_is_not_written_down_a_second_time() {
        let mut stats = Stats::default();
        stats.parse(
            r#"
new entry "Target_TripAttack"
data "UseCosts" "ActionPoint:1"
data "HitCosts" "SuperiorityDie:1"

new entry "Target_Smite_Thunderous"
data "UseCosts" "ActionPoint:1"
data "HitCosts" "BonusActionPoint:1;SpellSlotsGroup:1:1:1"

new entry "Zone_SweepingAttack"
data "UseCosts" "ActionPoint:1;SuperiorityDie:1"
"#,
        );
        let (trip, smite, sweep) = (Cost::read(&stats, "Target_TripAttack"), Cost::read(&stats, "Target_Smite_Thunderous"), Cost::read(&stats, "Zone_SweepingAttack"));
        assert!(trip.on_hit && trip.other == ["SuperiorityDie"] && trip.keys("Target_TripAttack").is_empty(), "asked for, and taken by the game");
        assert!(smite.on_hit && smite.bonus && smite.slot == Some(1) && smite.keys("Target_Smite_Thunderous").is_empty());
        assert!(!sweep.on_hit && sweep.keys("Zone_SweepingAttack") == ["SuperiorityDie"], "paid as it is ordered: the game takes nothing for that");
    }

    #[test]
    fn a_choice_of_spells_and_a_higher_slot_have_names_of_their_own() {
        let mut stats = Stats::default();
        stats.parse(
            r#"
new entry "Projectile_ChromaticOrb"
data "ContainerSpells" "Projectile_ChromaticOrb_Acid;Projectile_ChromaticOrb_Thunder"

new entry "Projectile_ChromaticOrb_Acid"

new entry "Projectile_ChromaticOrb_Thunder"
using "Projectile_ChromaticOrb_Acid"

new entry "Projectile_ChromaticOrb_Thunder_2"
using "Projectile_ChromaticOrb_Thunder"
data "RootSpellID" "Projectile_ChromaticOrb_Thunder"

new entry "Projectile_MagicMissile"
"#,
        );
        let costs = Costs { stats: Some(stats) };
        assert_eq!(costs.ordered("Projectile_ChromaticOrb", Some(1)), "Projectile_ChromaticOrb_Thunder");
        assert_eq!(costs.ordered("Projectile_ChromaticOrb", Some(2)), "Projectile_ChromaticOrb_Thunder_2");
        assert_eq!(costs.ordered("Projectile_MagicMissile", Some(2)), "Projectile_MagicMissile", "no entry of its own: its name");
        assert_eq!(costs.ordered("Target_MainHandAttack", None), "Target_MainHandAttack");
    }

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
        let mut stats = stats();
        stats.parse("new entry \"Projectile_EnsnaringStrike_4\"\ndata \"UseCosts\" \"ActionPoint:1;SpellSlotsGroup:1:1:4\"\ndata \"HitCosts\" \"BonusActionPoint:1;SpellSlotsGroup:1:1:1\"\n");
        let strike = Cost::read(&stats, "Projectile_EnsnaringStrike_4");
        assert_eq!((strike.slot, strike.keys("Projectile_EnsnaringStrike_4")), (Some(4), vec!["SpellSlot4".to_string()]), "asked for both ways: the bot's to write down");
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
    fn the_choices_of_one_thing_are_one_use_between_them() {
        let mut stats = stats();
        stats.parse(
            "new entry \"Shout_Sword\"\ndata \"ContainerSpells\" \"Shout_Sing;Shout_Shriek\"\ndata \"SpellFlags\" \"HasVerbalComponent;IsLinkedSpellContainer\"\n\nnew entry \"Shout_Sing\"\ndata \"SpellContainerID\" \"Shout_Sword\"\ndata \"Cooldown\" \"OncePerShortRestPerItem\"\ndata \"UseCosts\" \"ActionPoint:1\"\n\nnew entry \"Shout_Shriek\"\nusing \"Shout_Sing\"\n",
        );
        let (sing, shriek) = (Cost::read(&stats, "Shout_Sing"), Cost::read(&stats, "Shout_Shriek"));
        assert_eq!(sing.once("Shout_Sing"), shriek.once("Shout_Shriek"));
        let mut ledger = Ledger::default();
        ledger.charge("a", &sing, "Shout_Sing");
        assert_eq!(shriek.once("Shout_Shriek").map(|once| ledger.spent("a", &once)), Some(1), "the other is spent with the one");
        ledger.short_rest();
        assert_eq!(sing.once("Shout_Sing").map(|once| ledger.spent("a", &once)), Some(0));
        assert_eq!(Cost::read(&stats, "Shout_ActionSurge").once("Shout_ActionSurge").as_deref(), Some("short:Shout_ActionSurge"));
        assert_eq!(Cost::read(&stats, "Shout_Dash").once("Shout_Dash"), None);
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

    #[test]
    fn a_warlock_s_own_slots_are_counted_apart_and_come_back_with_a_short_rest() {
        let (warlock, wizard) = ("c774d764-4a17-48dc-b470-32ace9ce447d", "ad9af97d-75da-406a-ae13-7071c563f604");
        let mut ledger = Ledger::default();
        ledger.charge(warlock, &Cost { slot: Some(2), pact: true, ..Cost::default() }, "Target_Hex");
        ledger.charge(wizard, &Cost { slot: Some(2), ..Cost::default() }, "Projectile_ScorchingRay");
        assert_eq!((ledger.spent(warlock, "WarlockSpellSlot2"), ledger.spent(warlock, "SpellSlot2")), (1, 0));
        ledger.short_rest();
        assert_eq!((ledger.spent(warlock, "WarlockSpellSlot2"), ledger.spent(wizard, "SpellSlot2")), (0, 1));
    }

    #[test]
    fn what_must_be_kept_in_mind_is_read_from_the_spell_s_flags() {
        let mut stats = Stats::default();
        stats.parse("new entry \"Target_Bless\"\ndata \"UseCosts\" \"ActionPoint:1\"\ndata \"SpellFlags\" \"HasVerbalComponent;IsConcentration\"\n");
        assert!(Cost::read(&stats, "Target_Bless").concentration);
        assert!(!Cost::read(&stats, "Target_MainHandAttack").concentration);
    }

    #[test]
    fn a_spell_cast_with_words_is_told_from_one_cast_without() {
        let mut stats = Stats::default();
        stats.parse("new entry \"Target_SacredFlame\"\ndata \"SpellFlags\" \"HasVerbalComponent;HasSomaticComponent;IsSpell;IsHarmful\"\n");
        stats.parse("new entry \"Projectile_MainHandAttack\"\ndata \"SpellFlags\" \"IsAttack;IsHarmful\"\n");
        stats.parse("new entry \"Shout_Dash\"\ndata \"SpellFlags\" \"IgnoreSilence;Stealth\"\n");
        assert!(Cost::read(&stats, "Target_SacredFlame").verbal, "no sacred flame in a silence");
        assert!(!Cost::read(&stats, "Projectile_MainHandAttack").verbal, "a shot takes no words");
        assert!(!Cost::read(&stats, "Shout_Dash").verbal);
    }
}
