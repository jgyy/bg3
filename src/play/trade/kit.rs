//! Shopping for the fights: healing potions, and the kit a hard fight takes from the packs (potions of speed, scrolls, elixirs,
//! coatings, grenades). Only what the fight code uses is bought ([`crate::play::combat::kit::shopping`]), the most telling of it first,
//! and gold is kept back for the camp's food and for raising the fallen.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{passing_by, pick, sale, story, tour, verdicts, verdicts_mut, waypoint, Picked, Stage, Want, Ware, LOG};
use crate::bridge::osi::guid;
use crate::bridge::ui::Node;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::kit::shopping;
use crate::play::story::loot::{self, lock, traps};
use crate::play::{Player, Step};

/// How many healing potions the party keeps for each of its members (a barbarian at death's door, its last potion drunk,
/// was kept standing by healing words of ten hit points a round, the party's gold unspent; and one fight with nineteen
/// skeletons took seven of the nine the party had, 2026-12-20).
const POTIONS_EACH: i64 = 5;
/// The same with a full purse: a hard fight of the last act empties a belt of two in a round or two.
const POTIONS_EACH_RICH: i64 = 8;
/// The gold that is a full purse.
const RICH: i64 = 2_000;
/// The least gold the party goes for potions with (the camp's food comes first: it buys them with what is over).
const POTION_PURSE: i64 = 500;
/// The most one potion may be worth to be bought (the plain and the greater; the dearer ones are for the luck of the loot).
const POTION_DEAREST: i64 = 150;

/// The gold kept back from buying a fight's kit once gold is plenty (the third act's: see [`reserve`] for the lands before).
pub(super) const KEPT_BACK: i64 = 1_200;

/// The gold kept back from buying a fight's kit at a party's `level`: little in the first act, where the party was wiped by a githyanki
/// patrol with 556 gold in its purse and not one scroll or grenade bought (the old reserve of 1,200 held them all back, 2026-12-18);
/// more as the shops' wares and the road's needs grow dearer.
pub(super) fn reserve(level: i64) -> i64 {
    match level {
        ..=6 => 150,
        7..=9 => 600,
        _ => KEPT_BACK,
    }
}
/// The most one piece of a fight's kit may be worth to be bought.
const KIT_DEAREST: i64 = 900;
/// How many things for a fight the packs hold for no dear one to be bought beside them, by a party that means to be rich (`Lead::everywhere`), and what part of its purse one may cost then.
/// (Four scrolls of four hundred gold apiece and as much again in lesser ones went in with the eighty the party carried, every fight of the day won with nobody down: 2,200 gold of 3,400,
/// 2026-12-29; "be as rich as possible", the user.)
const PLENTY: i64 = 40;
/// See [`PLENTY`].
const DEAR_PART: i64 = 40;
/// How long what the party holds of a fight's kit is taken to be as counted.
const HELD_AGE: Duration = Duration::from_secs(120);
/// How long after one journey for a fight's needs the party makes another (a trader passed by is bought from at any time).
const TRIP_EVERY: Duration = Duration::from_secs(40 * 60);
/// The tools that open what is locked and make safe what is trapped, and how many of each the party keeps: without them every lock on
/// the way is gone round and every trap walked past armed (the lock goes to the surest hand of the party, the set with it). A set breaks on a roll lost.
const TOOLS: [(&str, i64); 2] = [(lock::KIT, 8), (traps::KIT, 5)];
/// The least gold the party goes for them with (a set is worth a few gold: they are bought from the first trader that has them).
const TOOL_PURSE: i64 = 40;
/// The most one of them may be worth to be bought.
const TOOL_DEAREST: i64 = 120;

/// The weapons the monastery's stands ask for, by a part of their templates' names, and the flag each stand sets once its weapon lies in it.
const ARMS: [(&str, &str); 2] =
    [("Warhammer", "CRE_WeaponsPuzzle_HasWarhammer_e813343c-bd7e-41c9-b0d8-db5b9ea57dbf"), ("Battleaxe", "CRE_WeaponsPuzzle_HasBattleaxe_3049751e-9841-4b34-b8ee-8950d80bf8a9")];
/// Set once the party has gone down to the Shadowfell: the first act's lands are shut for good, and no weapon is bought for them.
const NO_RETURN: &str = "Act2_PointOfNoReturnReached_a3155f30-b8f3-4db5-ac21-d3036f4426e3";
/// The least gold the party goes for them with, and the most one may be worth (a Warhammer +1 or a Battleaxe +1 is worth a hundred or so).
const ARMS_PURSE: i64 = 250;
/// The most one of them may be worth to be bought.
const ARMS_DEAREST: i64 = 400;

/// What the party holds of a fight's kit.
#[derive(Debug, Clone, Default)]
pub(super) struct Held {
    /// how many of each, in the order of the shopping list
    each: Vec<i64>,
    /// the most one of them may be worth to be bought ([`KIT_DEAREST`] where nothing else is told)
    dearest: Option<i64>,
    /// when they were counted
    at: Option<Instant>,
    /// when a journey for a fight's needs was last begun
    trip: Option<Instant>,
    /// how many of each of the tools ([`TOOLS`]) the party holds, and when they were counted
    tools: Option<(Instant, [i64; 2])>,
    /// which of the puzzle's weapons ([`ARMS`]) the party lacks, and when that was looked at
    arms: Option<(Instant, [bool; 2])>,
}

impl Held {
    /// How many of the `i`th of the list are lacking.
    fn lacking(&self, i: usize) -> bool {
        shopping().get(i).is_some_and(|(_, keep)| self.each.get(i).copied().unwrap_or(0) < *keep)
    }

    /// The place among the wares of the one to buy for a fight (the first of the list the party lacks), and its worth.
    pub(super) fn choose(&self, wares: &[Ware]) -> Option<(usize, i64)> {
        let fit = wares
            .iter()
            .enumerate()
            .filter(|(_, w)| w.worth > 0 && w.worth <= if raises(w) { KIT_DEAREST } else { self.dearest.unwrap_or(KIT_DEAREST) })
            .filter_map(|(i, w)| w.kit.filter(|k| self.lacking(*k)).map(|k| (k, w.worth, i)));
        fit.min().map(|(_, worth, i)| (i, worth))
    }
}

/// The most one thing for a fight may be worth, with `have` of them in the packs and such a purse, for a party that `saves` its gold or not.
fn dearest(saves: bool, have: i64, purse: i64) -> i64 {
    if saves && have >= PLENTY {
        purse / DEAR_PART
    } else {
        KIT_DEAREST
    }
}

/// Notes what one thing for a fight may cost now: see [`dearest`].
pub(super) fn set_dearest(player: &mut Player, have: i64, purse: i64) {
    player.trade.held.dearest = Some(dearest(player.story.lead.everywhere, have, purse));
}

/// The place of `template` among the tools ([`TOOLS`]).
pub(super) fn tool(template: &str) -> Option<usize> {
    TOOLS.iter().position(|(t, _)| template.ends_with(guid(t)))
}

/// The place of `template` among the puzzle's weapons ([`ARMS`]): a part of its name tells it.
pub(super) fn arm(template: &str) -> Option<usize> {
    ARMS.iter().position(|(kind, _)| template.contains(kind))
}

/// Which of the puzzle's weapons the party still lacks: none is lacking once a stand has its weapon (its flag is set) or the packs hold one of the kind; none at all when the
/// first act's lands are shut for good. Looked at afresh when it was long ago (or where `anew`).
fn arms_lacking(player: &mut Player, anew: bool) -> Result<[bool; 2], BridgeError> {
    if let Some((at, lacking)) = player.trade.held.arms {
        if !anew && at.elapsed() < HELD_AGE {
            return Ok(lacking);
        }
    }
    // (Looked at afresh, the packs are too: the battleaxe just bought was not seen in them, kept as they were for a while, and the purchase was taken to have
    // brought nothing, the trader left with the warhammer unbought, 2026-12-20.)
    if anew {
        crate::play::story::gear::kinds_anew(player);
    }
    let set = |player: &mut Player, flag: &str| -> Result<bool, BridgeError> {
        Ok(player.bridge.query("GetFlag", &[json!(flag), json!("NULL_00000000-0000-0000-0000-000000000000"), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)) == Some(1))
    };
    let mut lacking = [false; 2];
    if !set(player, NO_RETURN)? {
        for (k, (kind, flag)) in ARMS.iter().enumerate() {
            lacking[k] = !set(player, flag)? && crate::play::story::gear::kind_held(player, kind)?.is_none();
        }
    }
    player.trade.held.arms = Some((Instant::now(), lacking));
    Ok(lacking)
}

/// The kinds of weapon the monastery's stands still wait for (a part of a template's name each; none once the first act's lands are shut for good): such a weapon stays
/// in the packs, neither sold nor sent to the camp's chest. (A battleaxe and a warhammer bought for them went to the camp's chest as spare weight within minutes, and
/// were bought again at the next trader, three times over, 2026-12-20.)
pub(crate) fn arms_wanted(player: &Player) -> Result<Vec<&'static str>, BridgeError> {
    let set = |flag: &str| -> Result<bool, BridgeError> {
        Ok(player.bridge.query("GetFlag", &[json!(flag), json!("NULL_00000000-0000-0000-0000-000000000000"), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)) == Some(1))
    };
    if set(NO_RETURN)? {
        return Ok(Vec::new());
    }
    let mut wanted = Vec::new();
    for (kind, flag) in ARMS {
        if !set(flag)? {
            wanted.push(kind);
        }
    }
    Ok(wanted)
}

/// How many of the puzzle's weapons the party has (of the two): a purchase raises it, as it does the count of anything bought.
pub(super) fn arms_count(player: &mut Player) -> Result<i64, BridgeError> {
    Ok(ARMS.len() as i64 - arms_lacking(player, true)?.iter().filter(|lacking| **lacking).count() as i64)
}

/// The place among the wares of the puzzle's weapon to buy (one the party lacks, the cheapest, not too dear), and its worth.
pub(super) fn choose_arm(held: &Held, wares: &[Ware]) -> Option<(usize, i64)> {
    let lacking = held.arms.map(|(_, lacking)| lacking)?;
    let fit = wares.iter().enumerate().filter(|(_, w)| w.worth > 0 && w.worth <= ARMS_DEAREST).filter_map(|(i, w)| w.arm.filter(|k| lacking[*k]).map(|k| (w.worth, k, i)));
    fit.min().map(|(worth, _, i)| (i, worth))
}

/// Goes for a warhammer and a battleaxe when the party lacks them for the monastery's puzzle and the purse allows: at a trader passed by, or one a walk or a journey away when
/// the party is free to go; the step, or None.
pub(super) fn arms(player: &mut Player, host: &str, region: &str, purse: i64, free: bool) -> Result<Option<Step>, BridgeError> {
    // (Not on a side branch, which does not come to the monastery for them.)
    if purse < ARMS_PURSE || player.branches.under.is_some() {
        return Ok(None);
    }
    let lacking = arms_lacking(player, false)?;
    if !lacking.iter().any(|l| *l) {
        return Ok(None);
    }
    let step = go(player, host, region, free, Want::Arms, true)?;
    if step.is_some() {
        log_info!(LOG, "the party lacks a warhammer ({}) and a battleaxe ({}) for the monastery's stands, and has {purse} gold", lacking[0], lacking[1]);
    }
    Ok(step)
}

/// How many of each of the tools the party holds, counted afresh when they were counted long ago (or where `anew`).
fn tools_held(player: &mut Player, anew: bool) -> Result<[i64; 2], BridgeError> {
    if let Some((at, each)) = player.trade.held.tools {
        if !anew && at.elapsed() < HELD_AGE {
            return Ok(each);
        }
    }
    let members = story::party(player)?;
    let asks: Vec<Value> = TOOLS.iter().flat_map(|(t, _)| members.iter().map(move |m| json!({ "query": "TemplateIsInInventory", "args": [t, m, null] }))).collect();
    let answers = player.bridge.batch(&asks)?;
    let many: Vec<i64> = answers.iter().map(|a| a.pointer("/args/2").and_then(Value::as_i64).unwrap_or(0).max(0)).collect();
    let mut each = [0; 2];
    for (k, chunk) in many.chunks(members.len().max(1)).enumerate().take(2) {
        each[k] = chunk.iter().sum();
    }
    player.trade.held.tools = Some((Instant::now(), each));
    Ok(each)
}

/// How many of the tools the party holds in all, counted afresh.
pub(super) fn tools_count(player: &mut Player) -> Result<i64, BridgeError> {
    Ok(tools_held(player, true)?.iter().sum())
}

/// Whether the party holds fewer of the `k`th of the tools than it keeps.
fn tool_lacking(each: [i64; 2], k: usize) -> bool {
    TOOLS.get(k).zip(each.get(k)).is_some_and(|((_, keep), have)| have < keep)
}

/// The place among the wares of the tool to buy (the first of [`TOOLS`] the party lacks, not too dear), and its worth.
pub(super) fn choose_tool(held: &Held, wares: &[Ware]) -> Option<(usize, i64)> {
    let each = held.tools.map(|(_, each)| each)?;
    let fit = wares.iter().enumerate().filter(|(_, w)| w.worth > 0 && w.worth <= TOOL_DEAREST).filter_map(|(i, w)| w.tool.filter(|k| tool_lacking(each, *k)).map(|k| (k, w.worth, i)));
    fit.min().map(|(_, worth, i)| (i, worth))
}

/// The place among the wares of the cheapest thing the fights use, however many of it the party holds, and its worth: in the last land, where gold is good for nothing else.
pub(super) fn choose_any(wares: &[Ware]) -> Option<(usize, i64)> {
    wares.iter().enumerate().filter(|(_, w)| w.worth > 0 && w.kit.is_some()).min_by_key(|(i, w)| (w.worth, *i)).map(|(i, w)| (i, w.worth))
}

/// Goes for thieves' tools and a trap disarm toolkit when the party lacks them, as soon as the purse allows: at a trader passed by, or
/// one a walk or a journey away when the party is free to go; the step, or None. (In a campaign played for its quests out of the way only once one of the two has
/// run out, the round's own traders selling them too: with twelve tools and four kits in the packs the party walked 745 m for a fifth, 2026-12-27.)
pub(super) fn tools(player: &mut Player, host: &str, region: &str, purse: i64, free: bool) -> Result<Option<Step>, BridgeError> {
    if purse < TOOL_PURSE {
        return Ok(None);
    }
    let each = tools_held(player, false)?;
    if !(0..TOOLS.len()).any(|k| tool_lacking(each, k)) {
        return Ok(None);
    }
    let step = go(player, host, region, free, Want::Tools, !player.story.lead.quests || each.contains(&0))?;
    if step.is_some() {
        log_info!(LOG, "the party carries {} thieves' tools and {} trap disarm toolkits, and has {purse} gold", each[0], each[1]);
    }
    Ok(step)
}

/// The place of `template` in the shopping list.
pub(super) fn place(template: &str) -> Option<usize> {
    shopping().iter().position(|(t, _)| template.ends_with(guid(t)))
}

/// Whether a ware is the scroll that raises the dead.
pub(super) fn raises(ware: &Ware) -> bool {
    ware.kit.is_some() && ware.kit == place(crate::play::story::upkeep::REVIVIFY_SCROLL)
}

/// Whether `price` may be paid for a fight's kit, or for something to wear, out of `purse` with so much gold to `keep`.
pub(super) fn affordable(price: i64, purse: i64, keep: i64) -> bool {
    price + keep <= purse
}

/// How many things of a fight's kit the party holds in all, counted afresh when they were counted long ago (or where `anew`).
pub(super) fn count(player: &mut Player, anew: bool) -> Result<i64, BridgeError> {
    if anew || player.trade.held.at.is_none_or(|at| at.elapsed() >= HELD_AGE) {
        let members = story::party(player)?;
        let list = shopping();
        let asks: Vec<Value> = list.iter().flat_map(|(t, _)| members.iter().map(move |m| json!({ "query": "TemplateIsInInventory", "args": [t, m, null] }))).collect();
        let answers = player.bridge.batch(&asks)?;
        let many: Vec<i64> = answers.iter().map(|a| a.pointer("/args/2").and_then(Value::as_i64).unwrap_or(0).max(0)).collect();
        player.trade.held.each = many.chunks(members.len().max(1)).map(|c| c.iter().sum()).collect();
        player.trade.held.at = Some(Instant::now());
    }
    Ok(player.trade.held.each.iter().sum())
}

/// Whether more of what the trade under way is for is to be bought, with so much of it in hand and such a purse.
pub(super) fn more(player: &mut Player, have: i64, purse: i64) -> Result<bool, BridgeError> {
    Ok(match player.trade.want {
        Want::Potions => have < potions_wanted(story::party(player)?.len(), purse) && purse >= POTION_PURSE,
        Want::Tools => purse >= TOOL_PURSE,
        Want::Kit => {
            set_dearest(player, have, purse);
            purse > reserve(player.bridge.level(&player.story.host.clone().unwrap_or_default())?.unwrap_or(1))
        }
        _ => purse > reserve(player.bridge.level(&player.story.host.clone().unwrap_or_default())?.unwrap_or(1)),
    })
}

/// Moves the slider of the window that asks how many of a stack are meant (`split`; it stands at half of them) to as many as are wanted, once for each stack picked. Whether it was moved.
/// (Five supreme potions went into four trades of a second each, two, one, one and one, and so did the superior ones, 2026-12-30.)
pub(super) fn ask_for_more(player: &mut Player, split: &Node) -> Result<bool, BridgeError> {
    let Stage::Offered(worth, picked) = player.trade.stage else { return Ok(false) };
    let Some((slider, shown)) = split.named("Slider").and_then(|n| n.value.map(|value| (n.id, value))) else { return Ok(false) };
    if player.trade.split_at == Some(picked) {
        return Ok(false);
    }
    let host = player.story.host.clone().unwrap_or_default();
    let purse = loot::gold(player, &host)?;
    let wanted = match player.trade.want {
        Want::Potions => potions_wanted(story::party(player)?.len(), purse) - potions(player)?,
        Want::Supplies => player.trade.stack,
        _ => return Ok(false),
    };
    let many = of_the_stack(player.trade.stack, wanted, purse - tour::keeps(player).unwrap_or(0), worth as f64 * player.trade.rate.unwrap_or(DEAREST_RATE));
    if many <= shown.round() as i64 {
        return Ok(false);
    }
    player.trade.split_at = Some(picked);
    log_info!(LOG, "{many} of the {} are asked for", player.trade.stack);
    player.bridge.ui_act(&json!({ "set_value": { "id": slider, "value": many } }))?;
    Ok(true)
}

/// How many of a `stack` are bought: what is `wanted`, and what `gold` pays for at `each`.
fn of_the_stack(stack: i64, wanted: i64, gold: i64, each: f64) -> i64 {
    stack.min(wanted).min((gold as f64 / each.max(1.0)) as i64).max(1)
}

/// What a trader asks for a thing at the most, by its worth, while no price of theirs is known.
const DEAREST_RATE: f64 = 2.5;

/// What `trader`, its window open and the errand there done, is asked for next with such a `purse`: healing potions, then a fight's kit, where the party wants them and the trader is not known
/// to hold none. Whether there is anything; it is what the trade is for then. (Each want had its own visit: the same window was opened three times running, 2026-12-29.)
pub(super) fn next(player: &mut Player, trader: &str, purse: i64) -> Result<bool, BridgeError> {
    let sought = |player: &Player, want: Want| verdicts(&player.trade, want).get(trader).is_none_or(|(_, holds)| *holds);
    if tour::touring(player) || purse < POTION_PURSE {
        return Ok(false);
    }
    if sought(player, Want::Potions) && potions(player)? < potions_wanted(story::party(player)?.len(), purse) {
        player.trade.want = Want::Potions;
        return Ok(true);
    }
    if !sought(player, Want::Kit) || purse <= reserve(player.bridge.level(&player.story.host.clone().unwrap_or_default())?.unwrap_or(1)) {
        return Ok(false);
    }
    let have = count(player, false)?;
    set_dearest(player, have, purse);
    player.trade.want = Want::Kit;
    Ok(true)
}

/// The place among the wares of the healing potion to buy (the best one not too dear), and its worth.
pub(super) fn choose_potion(wares: &[Ware]) -> Option<(usize, i64)> {
    wares.iter().enumerate().filter(|(_, w)| w.potion && w.worth > 0 && w.worth <= POTION_DEAREST).max_by(|a, b| a.1.worth.cmp(&b.1.worth).then(b.0.cmp(&a.0))).map(|(i, w)| (i, w.worth))
}

/// The healing potions in the party's packs: how many of each kind each member carries, by the game's own count (a pack
/// may hold several stacks of a kind, and counted by the first of them a potion bought never seemed to come).
pub(super) fn potions(player: &mut Player) -> Result<i64, BridgeError> {
    let members = story::party(player)?;
    let asks: Vec<Value> = members.iter().flat_map(|m| crate::play::combat::tactics::POTIONS.iter().map(move |p| json!({ "query": "TemplateIsInInventory", "args": [p, m, null] }))).collect();
    if asks.is_empty() {
        return Ok(0);
    }
    Ok(player.bridge.batch(&asks)?.iter().map(|a| a.pointer("/args/2").and_then(Value::as_i64).unwrap_or(0).max(0)).sum())
}

/// How many healing potions a party of so many with such a purse means to carry.
pub(super) fn potions_wanted(members: usize, purse: i64) -> i64 {
    members as i64 * if purse >= RICH { POTIONS_EACH_RICH } else { POTIONS_EACH }
}

/// With the camp's food in hand: goes for healing potions when the packs hold too few of them, then for a fight's kit, where the purse
/// allows: at a trader passed by, or about when the party is free to go; the step, or None.
pub(super) fn errand(player: &mut Player, host: &str, region: &str, purse: i64, free: bool) -> Result<Option<Step>, BridgeError> {
    if purse < POTION_PURSE {
        return Ok(None);
    }
    let (have, wanted) = (potions(player)?, potions_wanted(story::party(player)?.len(), purse));
    if have < wanted {
        if let Some(step) = go(player, host, region, free, Want::Potions, 2 * have < wanted)? {
            log_info!(LOG, "the party carries {have} healing potions (it keeps {wanted}) and has {purse} gold");
            return Ok(Some(step));
        }
    }
    if purse <= reserve(player.bridge.level(host)?.unwrap_or(1)) {
        return Ok(None);
    }
    let have = count(player, false)?;
    set_dearest(player, have, purse);
    let step = go(player, host, region, free, Want::Kit, purse >= RICH && !player.story.lead.quests)?;
    if step.is_some() {
        log_info!(LOG, "the party carries {have} things for a hard fight and has {purse} gold");
    }
    Ok(step)
}

/// Sets out to a trader who sells what is wanted: one passed by, one a walk away when the party is free to go, and where it is `pressing`
/// one a journey by the map away, once in a while; the step, or None.
fn go(player: &mut Player, host: &str, region: &str, free: bool, want: Want, pressing: bool) -> Result<Option<Step>, BridgeError> {
    player.trade.want = want;
    let Some(Picked { trader, place, at }) = pick(player, host, region)? else { return Ok(None) };
    let passing = player.bridge.position(host)?.is_some_and(|here| passing_by(here, at));
    if !(free || passing) {
        return Ok(None);
    }
    let rested = player.trade.held.trip.is_none_or(|t| t.elapsed() >= TRIP_EVERY);
    if !passing && !(pressing && rested) {
        return Ok(None);
    }
    let place = match place {
        Some(place) => Some(place),
        None => match waypoint::reach(player, host, &trader, true)? {
            waypoint::Reach::Nowhere => {
                verdicts_mut(&mut player.trade, want).insert(trader, (Instant::now(), false));
                return Ok(None);
            }
            waypoint::Reach::Travel(place) => Some(place),
            waypoint::Reach::Walk => None,
        },
    };
    // (As with a sale: Tolna, eleven metres off through the air and 53 by the stairs, was set off for and let go of at every try of the door over her shop, 2026-12-30.)
    if passing && !free && place.is_none() {
        let here = player.bridge.position(host)?.unwrap_or(at);
        if story::chart::walk_length(player, host, here, at)?.is_none_or(|walk| walk > sale::PASSING_WALK) {
            verdicts_mut(&mut player.trade, want).insert(trader, (Instant::now(), false));
            return Ok(None);
        }
    }
    if !passing {
        player.trade.held.trip = Some(Instant::now());
    }
    log_info!(LOG, "to {trader} for {}", want.name());
    sale::along(player, host, &trader)?;
    player.trade.with = Some(trader.clone());
    player.trade.place = place;
    player.trade.stage = Stage::Going(Instant::now());
    Ok(Some(Step::Acted(format!("going to {trader} for {}", want.name()))))
}

#[cfg(test)]
mod tests {
    use super::super::choose_for;
    use super::*;

    #[test]
    fn the_potion_bought_is_the_best_not_too_dear() {
        let plain = Ware { supply: 0, worth: 50, potion: true, kit: None, stack: 1, tool: None, arm: None };
        let greater = Ware { supply: 0, worth: 100, potion: true, kit: None, stack: 1, tool: None, arm: None };
        let superior = Ware { supply: 0, worth: 400, potion: true, kit: None, stack: 1, tool: None, arm: None };
        let pack = Ware { supply: 40, worth: 40, potion: false, kit: None, stack: 1, tool: None, arm: None };
        assert_eq!(choose_potion(&[pack, plain, greater, superior]), Some((2, 100)));
        assert_eq!(choose_potion(&[pack, superior]), None, "none at a price for the luck of the loot");
        assert_eq!(choose_for(Want::Supplies, &[plain, pack], &Held::default()), Some((1, 40)));
        assert_eq!((potions_wanted(4, 900), potions_wanted(4, 7_979)), (20, 32));
    }

    #[test]
    fn the_first_of_the_list_the_party_lacks_is_bought() {
        let ware = |k: usize, worth: i64| Ware { supply: 0, worth, potion: false, kit: Some(k), stack: 1, tool: None, arm: None };
        let mut held = Held { each: vec![0; shopping().len()], ..Held::default() };
        assert_eq!(held.choose(&[ware(5, 40), ware(0, 300), ware(0, 200)]), Some((2, 200)), "the cheaper of two alike");
        held.each[0] = 99;
        assert_eq!(held.choose(&[ware(5, 40), ware(0, 300)]), Some((0, 40)), "enough of the first");
        assert_eq!(held.choose(&[ware(5, KIT_DEAREST + 1)]), None, "too dear");
    }

    #[test]
    fn a_party_that_saves_its_gold_buys_no_dear_scroll_beside_plenty() {
        assert_eq!(dearest(true, 80, 3_400), 85, "a scroll of four hundred stays with the trader");
        assert_eq!(dearest(true, 12, 3_400), KIT_DEAREST, "short of things for a fight, it buys them");
        assert_eq!(dearest(false, 80, 3_400), KIT_DEAREST);
    }

    #[test]
    fn the_tools_lacking_are_bought_and_no_more() {
        let ware = |k: usize, worth: i64| Ware { supply: 0, worth, potion: false, kit: None, stack: 1, tool: Some(k), arm: None };
        let wares = [ware(1, 12), ware(0, 9), ware(0, TOOL_DEAREST + 1)];
        assert_eq!(choose_tool(&Held::default(), &wares), None, "uncounted: nothing is known lacking");
        let held = |each: [i64; 2]| Held { tools: Some((Instant::now(), each)), ..Held::default() };
        assert_eq!(choose_tool(&held([0, 0]), &wares), Some((1, 9)), "the thieves' tools first");
        assert_eq!(choose_tool(&held([TOOLS[0].1, 0]), &wares), Some((0, 12)), "then the trap kit");
        assert_eq!(choose_tool(&held([TOOLS[0].1, TOOLS[1].1]), &wares), None, "enough of both");
        assert_eq!(tool(&format!("OBJ_Kit_ThievesTools_000_{}", guid(lock::KIT))), Some(0));
        assert!(affordable(500, 1_700, KEPT_BACK) && !affordable(501, 1_700, KEPT_BACK) && affordable(501, 501, 0));
        assert!(reserve(4) < reserve(8) && reserve(8) < reserve(12) && reserve(12) == KEPT_BACK);
    }

    #[test]
    fn the_shopping_list_names_each_thing_once() {
        let list = shopping();
        for (i, (template, keep)) in list.iter().enumerate() {
            assert!(*keep > 0 && guid(template).len() == 36, "{template}");
            assert_eq!(place(template), Some(i), "{template}");
        }
    }

    #[test]
    fn a_warhammer_and_a_battleaxe_are_told_by_their_templates_and_the_cheapest_lacking_is_bought() {
        assert_eq!(arm("WPN_HUM_Warhammer_A_1_0a1b2c"), Some(0));
        assert_eq!(arm("MAG_Spellbreaker_Battleaxe_c77553e2"), Some(1));
        assert_eq!(arm("WPN_HUM_Greataxe_A_0_ff"), None, "a greataxe is none");
        assert_eq!(arm("MAG_Radiant_Radiating_Hammer_b76baf78"), None, "a light hammer is none");
        let ware = |worth: i64, arm: Option<usize>| Ware { supply: 0, worth, potion: false, kit: None, stack: 1, tool: None, arm };
        let held = Held { arms: Some((Instant::now(), [false, true])), ..Held::default() };
        let wares = [ware(90, Some(0)), ware(300, Some(1)), ware(80, Some(1)), ware(ARMS_DEAREST + 1, Some(1))];
        assert_eq!(choose_arm(&held, &wares), Some((2, 80)), "only the battleaxe is lacking: the cheaper of two");
        let none = Held { arms: Some((Instant::now(), [false, false])), ..Held::default() };
        assert_eq!(choose_arm(&none, &wares), None);
    }

    #[test]
    fn a_stack_is_bought_whole_where_it_is_wanted_and_paid_for() {
        assert_eq!(of_the_stack(5, 12, 3_566, 45.0), 5, "all five supreme potions at once");
        assert_eq!(of_the_stack(5, 3, 3_566, 45.0), 3, "no more than are wanted");
        assert_eq!((of_the_stack(5, 12, 100, 45.0), of_the_stack(5, 12, 10, 45.0)), (2, 1), "nor than are paid for");
    }
}
