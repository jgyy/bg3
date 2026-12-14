//! Trading: when the camp has too little to eat for a whole night's rest, the host buys more from a trader; and when the
//! party's packs hold too few healing potions (a fight's last hit points, its fallen helped up), it buys those too.
//!
//! A long rest takes forty camp supplies; with fewer the night mends half (half the hit points, half the spell
//! slots, and what only a whole night lifts stays). A party that fights its way through a land finds too little to
//! eat on the fallen: what it finds is gold, and traders sell supply packs for it. So when the packs hold less than
//! a night's worth and the purse allows, the host goes to the trader of the land it is in (by the map's waypoint
//! when that is far, then on foot right up to the trader, as for any talk), opens the trade and buys as a player
//! does: a double-click on the pack among the trader's wares, Balance Offer for the gold it costs, Barter.
//!
//! A party short of gold sells first what it has no use for (junk, spare arms and armour, trinkets: see
//! [`super::pack::for_sale`]): each is double-clicked into its offer, the trader's gold balanced against it, and the
//! barter made. Each cell of the party's side tells which item it holds.
//!
//! The wares' window names nothing: its cells are pictures. The cell is known by its place (the wares are laid out
//! in the order the trader's pack lists them, what it wears left out), and what it is taken to be is checked twice:
//! by the price the offer comes to before the barter (not less than the pack's worth, not thrice it), and by the gold
//! and the supplies after it. Whatever does not add up closes the window and leaves the trader for a while.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::story::{self, loot, travel, waypoint};
use crate::bridge::osi::{flat_distance, guid, Pos};
use crate::bridge::ui::{Node, Screen};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::{Player, Step};
use crate::{log_debug, log_info};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.trade");

/// The traders who sell what a camp eats: the level each stands on, who it is, and the waypoint nearest it.
const TRADERS: [(&str, &str, &str); 1] = [("SCL_Main_A", "S_HAV_HavenOutcasts_HarperQuartermaster_f769815c-d437-4a45-9ae4-aebd53ec8f7c", "Last Light Inn")];
/// How many camp supplies a whole night's rest takes.
pub const NIGHT: i64 = 40;
/// How many camp supplies the party keeps when it can (five nights): below this food is gone after from far off, and a trader
/// is looked for.
pub const STOCK: i64 = 200;
/// Below this (two nights) a trip is made to a trader out of the way, where the party is free to go; with more, only a
/// trader passed by is bought from (a trip from the Underdark to the goblin camp for food, three nights in the larder, is
/// roaming).
pub(crate) const SHORT: i64 = 2 * NIGHT;
/// How many camp supplies the party fills its larder up to (ten nights), buying and picking up on the way: a camp that runs
/// short mends half a night, costs the fights that follow, and the camp's scenes that wait on a rest.
pub const LARDER: i64 = 400;
/// How many camp supplies the party has to have before it spends a night it does not need (to go into a hunt fresh).
pub const SPARE: i64 = 280;
/// How many camp supplies the party buys up to when it trades.
const FILL: i64 = LARDER;
/// How far about the host the traders of a level are looked for, in metres.
const SCAN_RADIUS: f64 = 3000.0;
/// How long the traders found on a level are taken to be all there are.
const SCAN_EVERY: Duration = Duration::from_secs(10 * 60);
/// How many traders' wares are asked after in one step.
const ASKED_A_STEP: usize = 1;
/// How long a trader found to have camp supplies is taken to have them still.
const STOCKED_FOR: Duration = Duration::from_secs(3 * 60);
/// How long a trade that did not come about keeps the party from trying any trader.
const BREATHER: Duration = Duration::from_secs(60);
/// How many camp supplies a ware is worth at least to be bought for them (a meal, a loaf, a supply pack; not an apple). The
/// party buys food where no pack is sold: a camp with nothing to eat rests by halves.
const WORTH: i64 = 5;
/// The least gold the party goes to a trader with, and keeps back from buying (a companion is raised for 200).
const PURSE: i64 = 300;
/// How close the host stands to a trader to trade.
const REACH: f64 = 3.0;
/// How near a trader the host is passing by it.
const PASSING: f64 = 15.0;
/// How far off a trader is gone to by the map's waypoint first.
const FAR: f64 = 150.0;
/// How long a trader is left alone after a trade that did not come about.
const AGAIN: Duration = Duration::from_secs(20 * 60);
/// How long the count of the party's supplies is taken to hold.
const COUNT_EVERY: Duration = Duration::from_secs(180);
/// How long each step of a trade may take.
const PATIENCE: Duration = Duration::from_secs(12);
/// How long the way to a trader may take.
const WALK_PATIENCE: Duration = Duration::from_secs(240);
/// How wide the screen is, in its own measure (the game reads the mouse in it, whatever width it draws itself at).
const SCREEN_WIDTH: f64 = 2560.0;
/// Below this much gold the party sells what it has no use for at any trader it comes to, whatever that is worth.
const SELL_BELOW: i64 = 400;
/// What the things the party has no use for must be worth together, in gold, for it to go to a trader for them (passing by
/// one, it sells them whatever they are worth): a pack full of spare arms, armour and read books is dead weight, and a
/// purse of a thousand gold is no reason to carry it about. (A merchant pays a fraction of what the game's data says a thing
/// is worth: four things "worth 248 gold" were walked 500 m for, and brought 32.)
const SELL_WORTH: i64 = 600;
/// How many things a trader's pack holds at least for it to be a merchant, one to sell to (a guard or a goblin the game lets one
/// trade with has hardly any, and no gold to pay with).
const MERCHANT_STOCK: usize = 10;
/// The least gold a merchant has in its purse for the party to sell to it (a trader with none takes what it is given and
/// pays nothing: the game asks "Donate these items?").
const LEAST_PURSE: i64 = 40;
/// How long a thing put in the offer is given to show in what the offer is worth before the next is put in.
const OFFER_LAG: Duration = Duration::from_millis(350);
/// How many things it takes to make a sale worth the walk.
const LEAST_SALE: usize = 4;
/// The most things offered in one sale.
const MOST_SALE: usize = 24;
/// How long what the host holds to be sold is taken to be as it was looked at.
const STOCK_AGE: Duration = Duration::from_secs(45);
/// How long after a sale the next is not begun (what it brought is spent first).
const SALE_AGAIN: Duration = Duration::from_secs(6 * 60);
/// The most a ware may cost for what it is worth (a trader who dislikes the party asks about twice the worth; one in the
/// Emerald Grove asked 40 gold for a healing potion worth 10, and at a ceiling of three times the party went there by the
/// map from the Risen Road, bought nothing, and walked half a kilometre back).
const DEAREST: i64 = 5;
/// How many healing potions the party keeps for each of its members (a barbarian at death's door, its last potion drunk,
/// was kept standing by healing words of ten hit points a round, the party's gold unspent).
const POTIONS_EACH: i64 = 2;
/// The least gold the party goes for potions with (the camp's food comes first: it buys them with what is over).
const POTION_PURSE: i64 = 500;
/// The most one potion may be worth to be bought (the plain and the greater; the dearer ones are for the luck of the loot).
const POTION_DEAREST: i64 = 150;

/// What a trade is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
enum Want {
    /// camp supplies
    #[default]
    Supplies,
    /// healing potions
    Potions,
}

/// How far a trade has come.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Stage {
    /// none under way
    #[default]
    Idle,
    /// the host is on its way to the trader, since then
    Going(Instant),
    /// the trade was asked for then: its window is to come
    Opening(Instant),
    /// the window is up: a ware is to be picked
    Picking,
    /// a ware worth this much was double-clicked then: it is to show in the offer
    Offered(i64, Instant),
    /// the offer of a ware worth this much was balanced then: its price is to be read
    Balanced(i64, Instant),
    /// the barter was asked for then, the party having had this much gold and this many of what it wanted
    Bartered(i64, i64, Instant),
    /// the window is up and things are being put in the party's offer, so many so far
    Offering(usize),
    /// the offer was balanced for a sale then: it is to be bartered
    SaleBalanced(Instant),
    /// the sale was bartered then, the party having had this much gold
    Sold(i64, Instant),
    /// the window is to be closed (asked for then, if it was)
    Closing(Option<Instant>),
}

/// The traders found on a level.
#[derive(Debug, Clone)]
struct Known {
    /// the level
    level: String,
    /// each trader and where it stands
    traders: Vec<(String, Pos)>,
    /// when they were looked for
    at: Instant,
}

/// What the trading remembers.
#[derive(Debug, Clone, Default)]
pub struct Trade {
    /// how far the trade under way has come
    stage: Stage,
    /// the trader of the trade under way
    with: Option<String>,
    /// the waypoint the trader is gone to by the map from, where the way is long
    place: Option<String>,
    /// the traders found on a level (its name), where each stands, and when they were looked for
    known: Option<Known>,
    /// whether the screen of the trade under way was written down
    dumped: bool,
    /// when the log last said that no trader sells camp supplies
    nothing_said: Option<Instant>,
    /// whether each trader asked of its wares sells camp supplies, and when it was asked
    verdicts: BTreeMap<String, (Instant, bool)>,
    /// the same for healing potions
    potion_verdicts: BTreeMap<String, (Instant, bool)>,
    /// the traders found to be no merchant to sell to (or not to pay), and when (their packs are not what the camp's food is bought from)
    sale_verdicts: BTreeMap<String, (Instant, bool)>,
    /// what the trade under way is for
    want: Want,
    /// the camp supplies in the party's packs, and when they were counted
    counted: Option<(Instant, i64)>,
    /// when a trader was last left without a trade
    left: Option<Instant>,
    /// the things of the host's to be sold in the trade under way (item GUIDs), none while buying
    selling: BTreeSet<String>,
    /// the cells of the party's side already looked at in the sale under way
    looked: BTreeSet<i64>,
    /// when something was last sold
    sold_at: Option<Instant>,
    /// what the host holds that a trader may have, what it is worth, and when that was looked at (it is looked at once in
    /// [`STOCK_AGE`]: the packs are listed thing by thing)
    to_sell: Option<(Instant, Vec<String>, i64)>,
    /// when a thing was last put in the offer
    offered_at: Option<Instant>,
    /// since when the window has been asked to close and stays up
    closing_since: Option<Instant>,
    /// when the window was last closed by the escape key
    escaped: Option<Instant>,
}

impl Trade {
    /// Forgets what was under way (a game loaded).
    pub fn loaded(&mut self) {
        *self = Trade::default();
    }

    /// Forgets the count of the party's supplies (what the packs hold changed): they are counted afresh.
    pub fn recount(&mut self) {
        self.counted = None;
        self.to_sell = None;
    }
}

/// The trader picked to go to: who, the waypoint to go to it from by the map where the way is long, and where it stands.
struct Picked {
    /// the trader
    trader: String,
    /// the waypoint, if the way is by the map
    place: Option<String>,
    /// where the trader stands
    at: Pos,
}

/// One of a trader's wares.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ware {
    /// how many camp supplies one is
    supply: i64,
    /// what one is worth, in gold
    worth: i64,
    /// whether it is a healing potion
    potion: bool,
}

/// The place among the wares of the one to buy for the camp (the most supplies for its worth), and its worth.
fn choose(wares: &[Ware]) -> Option<(usize, i64)> {
    wares.iter().enumerate().filter(|(_, w)| w.supply >= WORTH && w.worth > 0).max_by(|a, b| (a.1.supply * b.1.worth).cmp(&(b.1.supply * a.1.worth)).then(b.0.cmp(&a.0))).map(|(i, w)| (i, w.worth))
}

/// The place among the wares of the healing potion to buy (the best one not too dear), and its worth.
fn choose_potion(wares: &[Ware]) -> Option<(usize, i64)> {
    wares.iter().enumerate().filter(|(_, w)| w.potion && w.worth > 0 && w.worth <= POTION_DEAREST).max_by(|a, b| a.1.worth.cmp(&b.1.worth).then(b.0.cmp(&a.0))).map(|(i, w)| (i, w.worth))
}

/// The place of the ware to buy for `want`, and its worth.
fn choose_for(want: Want, wares: &[Ware]) -> Option<(usize, i64)> {
    match want {
        Want::Supplies => choose(wares),
        Want::Potions => choose_potion(wares),
    }
}

/// The healing potions in the party's packs: how many of each kind each member carries, by the game's own count (a pack
/// may hold several stacks of a kind, and counted by the first of them a potion bought never seemed to come).
fn potions(player: &mut Player) -> Result<i64, BridgeError> {
    let members = story::party(player)?;
    let asks: Vec<Value> = members.iter().flat_map(|m| crate::play::combat::tactics::POTIONS.iter().map(move |p| json!({ "query": "TemplateIsInInventory", "args": [p, m, null] }))).collect();
    if asks.is_empty() {
        return Ok(0);
    }
    Ok(player.bridge.batch(&asks)?.iter().map(|a| a.pointer("/args/2").and_then(Value::as_i64).unwrap_or(0).max(0)).sum())
}

/// Whether a price is one a ware of this worth may cost.
fn fair(price: i64, worth: i64) -> bool {
    price >= worth && price <= DEAREST * worth
}

/// A sum of gold the trade's window shows under the name of a widget (the thousands set off by a comma: "1,065").
fn shown_gold(window: &Node, name: &str) -> Option<i64> {
    window.named(name)?.texts().iter().find_map(|t| t.replace(',', "").trim().parse::<i64>().ok())
}

/// The gold an offer comes to: the first number among its texts.
fn price(offer: &Node) -> Option<i64> {
    offer.texts().iter().find_map(|t| t.trim().parse::<i64>().ok())
}

/// What a trader has for sale, in the order its pack lists it: all it does not wear.
fn wares(player: &Player, trader: &str) -> Result<Vec<Ware>, BridgeError> {
    let items = player.bridge.inventory(trader)?;
    let mut out = Vec::new();
    for chunk in items.chunks(40) {
        let mut asks = Vec::new();
        for i in chunk {
            asks.push(json!({ "query": "IsEquipped", "args": [i, null] }));
            asks.push(json!({ "query": "ItemGetSupplyValue", "args": [i, null] }));
            asks.push(json!({ "query": "ItemGetGoldValue", "args": [i, null] }));
            asks.push(json!({ "query": "GetStackAmount", "args": [i, null, null] }));
            asks.push(json!({ "query": "GetTemplate", "args": [i, null] }));
        }
        let answers = player.bridge.batch(&asks)?;
        for i in 0..chunk.len() {
            let int = |k: usize| answers.get(5 * i + k).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64).unwrap_or(0);
            let template = answers.get(5 * i + 4).and_then(|a| a.pointer("/args/1")).and_then(Value::as_str).unwrap_or_default();
            let potion = crate::play::combat::tactics::POTIONS.iter().any(|p| template.ends_with(guid(p)));
            if int(0) != 1 {
                // (A stack's worth is the whole stack's; its supplies are one's.)
                out.push(Ware { supply: int(1), worth: int(2) / int(3).max(1), potion });
            }
        }
    }
    Ok(out)
}

impl Trade {
    /// Whether the camp's supplies, as last counted, are short of a night's rest.
    pub(crate) fn larder_short(&self) -> bool {
        self.counted.is_some_and(|(_, supplies)| supplies < NIGHT)
    }
}

/// The camp supplies in the party's packs (and in the bags inside them, and in the camp's chest once the bot has
/// sent something there), counted now and then.
pub fn supplies(player: &mut Player) -> Result<i64, BridgeError> {
    let rested = player.story.upkeep.short_of_supplies;
    if let Some((at, n)) = player.trade.counted {
        if at.elapsed() < COUNT_EVERY && rested.is_none_or(|t| t < at) {
            return Ok(n);
        }
    }
    let (mut total, mut holders) = (0, story::party(player)?);
    // (What was sent to the camp's chest feeds a night's rest as well as what is carried.)
    holders.extend(player.pack.chest.clone());
    for _ in 0..3 {
        let mut bags = Vec::new();
        for holder in &holders {
            let items = player.bridge.inventory(holder)?;
            for chunk in items.chunks(60) {
                let mut asks = Vec::new();
                for i in chunk {
                    asks.push(json!({ "query": "ItemGetSupplyValue", "args": [i, null] }));
                    asks.push(json!({ "query": "GetStackAmount", "args": [i, null, null] }));
                    asks.push(json!({ "query": "IsContainer", "args": [i, null] }));
                }
                let answers = player.bridge.batch(&asks)?;
                for (i, item) in chunk.iter().enumerate() {
                    let int = |k: usize| answers.get(3 * i + k).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64).unwrap_or(0);
                    total += int(0) * int(1).max(1);
                    if int(2) == 1 {
                        bags.push(item.clone());
                    }
                }
            }
        }
        holders = bags;
    }
    if player.trade.counted.is_none_or(|(_, before)| before != total) {
        log_info!(LOG, "the party has {total} camp supplies: {} nights (a night's rest takes {NIGHT}; the larder is filled to {LARDER})", total / NIGHT);
    }
    player.trade.counted = Some((Instant::now(), total));
    Ok(total)
}

/// Leaves the trade under way, and the trader for a while (another is tried after a moment).
fn leave(player: &mut Player, why: &str) {
    log_info!(LOG, "no trade: {why}");
    if let Some(trader) = player.trade.with.take() {
        let want = player.trade.want;
        // (A trader that did not buy what the party brought is no trader for its food either way: each its own.)
        if player.trade.selling.is_empty() {
            verdicts_mut(&mut player.trade, want).insert(trader, (Instant::now(), false));
        } else {
            player.trade.sale_verdicts.insert(trader, (Instant::now(), false));
        }
    }
    player.trade.place = None;
    player.trade.left = Some(Instant::now());
    player.trade.stage = if matches!(player.trade.stage, Stage::Idle | Stage::Going(_) | Stage::Opening(_)) { Stage::Idle } else { Stage::Closing(None) };
}

/// Whether `trader` sells what the party wants now (asked of its wares, and taken to hold for a while).
fn sells(player: &mut Player, trader: &str) -> Result<bool, BridgeError> {
    let want = player.trade.want;
    if let Some((at, yes)) = verdicts(&player.trade, want).get(trader) {
        if at.elapsed() < if *yes { STOCKED_FOR } else { AGAIN } {
            return Ok(*yes);
        }
    }
    let int = |name: &str| -> Result<Option<i64>, BridgeError> { Ok(player.bridge.query(name, &[json!(trader), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64))) };
    let yes = int("IsDead")? != Some(1) && int("CanTrade")? == Some(1) && choose_for(want, &wares(player, trader)?).is_some();
    verdicts_mut(&mut player.trade, want).insert(trader.to_string(), (Instant::now(), yes));
    Ok(yes)
}

/// What the traders were found to sell of what is wanted.
fn verdicts(trade: &Trade, want: Want) -> &BTreeMap<String, (Instant, bool)> {
    match want {
        Want::Supplies => &trade.verdicts,
        Want::Potions => &trade.potion_verdicts,
    }
}

/// The same, to be written.
fn verdicts_mut(trade: &mut Trade, want: Want) -> &mut BTreeMap<String, (Instant, bool)> {
    match want {
        Want::Supplies => &mut trade.verdicts,
        Want::Potions => &mut trade.potion_verdicts,
    }
}

/// The traders of the level about the host (alive, and no enemy), and where each stands; looked for now and then.
fn found(player: &mut Player, host: &str, level: &str) -> Result<Vec<(String, Pos)>, BridgeError> {
    if let Some(known) = &player.trade.known {
        if known.level == level && known.at.elapsed() < SCAN_EVERY {
            return Ok(known.traders.clone());
        }
    }
    let mut out = Vec::new();
    for chunk in player.bridge.characters_around(host, SCAN_RADIUS)?.chunks(40) {
        let mut asks = Vec::new();
        for c in chunk {
            asks.push(json!({ "query": "CanTrade", "args": [c, null] }));
            asks.push(json!({ "query": "IsDead", "args": [c, null] }));
            asks.push(json!({ "query": "IsEnemy", "args": [host, c, null] }));
        }
        let answers = player.bridge.batch(&asks)?;
        let int = |i: usize, k: usize, at: &str| answers.get(3 * i + k).and_then(|a| a.pointer(at)).and_then(Value::as_i64);
        let trading: Vec<&String> =
            chunk.iter().enumerate().filter(|&(i, _)| int(i, 0, "/args/1") == Some(1) && int(i, 1, "/args/1") != Some(1) && int(i, 2, "/args/2") != Some(1)).map(|(_, c)| c).collect();
        let at = player.bridge.positions(&trading.iter().map(|c| c.as_str()).collect::<Vec<_>>())?;
        out.extend(trading.into_iter().zip(at).filter_map(|(c, at)| at.map(|at| (c.clone(), at))));
    }
    log_info!(LOG, "{level}: {} traders about", out.len());
    player.trade.known = Some(Known { level: level.to_string(), traders: out.clone(), at: Instant::now() });
    Ok(out)
}

/// The trader to go to in `level`: the one named for the land, else the nearest found about the host that sells camp
/// supplies and stands outside ground the party keeps out of (a fortress's); with the waypoint to go to it from by the
/// map where it is far.
fn pick(player: &mut Player, host: &str, level: &str) -> Result<Option<Picked>, BridgeError> {
    if let Some(&(_, trader, place)) = TRADERS.iter().find(|t| t.0 == level && player.trade.want == Want::Supplies) {
        if sells(player, trader)? {
            if let Some(at) = player.bridge.position(trader)? {
                return Ok(Some(Picked { trader: trader.to_string(), place: Some(place.to_string()), at }));
            }
        }
    }
    let Some(here) = player.bridge.position(host)? else { return Ok(None) };
    let mut near = found(player, host, level)?;
    near.sort_by(|a, b| flat_distance(a.1, here).total_cmp(&flat_distance(b.1, here)));
    let mut asked = 0;
    for (trader, at) in near {
        if story::explore::off_limits(player, level, at) || verdicts(&player.trade, player.trade.want).get(&trader).is_some_and(|(t, yes)| !*yes && t.elapsed() < AGAIN) {
            continue;
        }
        asked += 1;
        if sells(player, &trader)? {
            return Ok(Some(Picked { trader, place: None, at }));
        }
        // (A few at a time: a sweep of every trader of a level held the party still for sixteen seconds.)
        if asked >= ASKED_A_STEP {
            return Ok(None);
        }
    }
    if player.trade.nothing_said.is_none_or(|t| t.elapsed() >= Duration::from_secs(300)) {
        player.trade.nothing_said = Some(Instant::now());
        log_info!(LOG, "no trader of {level} sells {} now ({asked} asked of their wares)", if player.trade.want == Want::Supplies { "camp supplies" } else { "healing potions" });
    }
    Ok(None)
}

/// Goes to sell what the party has no use for when it is short of gold and a trader is at hand, or, free to go, at a
/// trader about; the step, or None when there is nothing to do.
fn sale(player: &mut Player, host: &str, region: &str, purse: i64, free: bool) -> Result<Option<(String, Option<String>)>, BridgeError> {
    if player.trade.sold_at.is_some_and(|t| t.elapsed() < SALE_AGAIN) {
        return Ok(None);
    }
    let Some(here) = player.bridge.position(host)? else { return Ok(None) };
    let mut near = found(player, host, region)?;
    near.sort_by(|a, b| flat_distance(a.1, here).total_cmp(&flat_distance(b.1, here)));
    // (A character the game lets one trade with is no merchant for that: a druid guard, a patrolling goblin and an apprentice
    // were walked to across the land, a thousand metres of way each, to sit on a pack with nothing in it to buy a sale with:
    // "Donate these items?". Only those with a stock worth the name are gone to, a few asked at a time.)
    let mut asked = 0;
    let mut chosen = None;
    for (trader, at) in near {
        if story::explore::off_limits(player, region, at) || player.trade.sale_verdicts.get(&trader).is_some_and(|(t, yes)| !*yes && t.elapsed() < AGAIN) {
            continue;
        }
        let stock = player.bridge.inventory(&trader)?.len();
        if stock < MERCHANT_STOCK {
            log_debug!(LOG, "{trader} holds {stock} things: no merchant to sell to");
            player.trade.sale_verdicts.insert(trader, (Instant::now(), false));
            asked += 1;
            if asked >= 3 {
                return Ok(None);
            }
            continue;
        }
        chosen = Some((trader, at));
        break;
    }
    let Some((trader, at)) = chosen else { return Ok(None) };
    let passing = flat_distance(here, at) <= PASSING;
    if !(passing || free) {
        return Ok(None);
    }
    // (What the packs hold is listed thing by thing: once in a while, not at every step the trader is by.)
    if player.trade.to_sell.as_ref().is_none_or(|(at, ..)| at.elapsed() >= STOCK_AGE) {
        let (items, worth) = super::pack::for_sale(player, host)?;
        log_debug!(LOG, "{} things of the host's are for sale, worth {worth} gold ({trader} is {:.0} m off)", items.len(), flat_distance(here, at));
        player.trade.to_sell = Some((Instant::now(), items, worth));
    }
    let Some((_, junk, worth)) = player.trade.to_sell.clone() else { return Ok(None) };
    if junk.len() < LEAST_SALE {
        return Ok(None);
    }
    // (Short of gold anything is sold; with gold, what is worth the walk to a trader, or what a trader passed by takes.)
    if !(passing || purse < SELL_BELOW || worth >= SELL_WORTH) {
        return Ok(None);
    }
    let place = match waypoint::reach(player, host, &trader, true)? {
        waypoint::Reach::Nowhere => {
            player.trade.sale_verdicts.insert(trader, (Instant::now(), false));
            return Ok(None);
        }
        waypoint::Reach::Travel(place) => Some(place),
        waypoint::Reach::Walk => None,
    };
    log_info!(LOG, "the party has {purse} gold and {} things worth {worth} gold that it has no use for: to {trader} to sell them", junk.len());
    player.trade.selling = junk.iter().map(|item| guid(item).to_string()).collect();
    player.trade.looked.clear();
    Ok(Some((trader, place)))
}

/// Goes for camp supplies when the party is short of them and a trader of this land sells them; the step, or None
/// when there is nothing to buy, nothing to buy it with, or no need.
pub fn errand(player: &mut Player, host: &str, free: bool) -> Result<Option<Step>, BridgeError> {
    if player.trade.left.is_some_and(|t| t.elapsed() < BREATHER) {
        return Ok(None);
    }
    let Some(region) = player.bridge.region(host)? else { return Ok(None) };
    let (trader, place) = match (player.trade.stage, player.trade.with.clone()) {
        (Stage::Going(_), Some(trader)) => (trader, player.trade.place.clone()),
        (Stage::Idle, _) => {
            // (Cheap things first: the purse, and the count of what the packs hold, taken now and then.)
            let purse = loot::gold(player, host)?;
            player.trade.selling.clear();
            if let Some((trader, place)) = sale(player, host, &region, purse, free)? {
                player.trade.with = Some(trader.clone());
                player.trade.place = place;
                player.trade.stage = Stage::Going(Instant::now());
                return Ok(Some(Step::Acted(format!("going to {trader} to sell"))));
            }
            if purse < PURSE {
                return Ok(None);
            }
            let have = supplies(player)?;
            // (Before the sweep of the traders' wares, which is long: the party goes shopping short of two nights' worth only.)
            if have >= STOCK {
                return potion_errand(player, host, &region, purse, free);
            }
            player.trade.want = Want::Supplies;
            let Some(Picked { trader, place, at }) = pick(player, host, &region)? else { return Ok(None) };
            // (Only when the party is free to go (it is at a hunt, or exploring), or the trader stands by its way: an
            // errand across the land in the middle of what the story asks next is one the story does not wait for (a
            // party fresh into the cursed lands once left for the inn's trader, unwarded, past the convoy it was there
            // to meet). Short of two nights' worth the trader is gone to; passing by, the stock is filled up.)
            // (And nothing is bought out of the way while two nights and more are held.)
            let passing = player.bridge.position(host)?.is_some_and(|here| flat_distance(here, at) <= PASSING);
            if have >= if passing { FILL } else { SHORT } || !(free || passing) {
                return Ok(None);
            }
            let place = match place {
                Some(place) => Some(place),
                None => match waypoint::reach(player, host, &trader, true)? {
                    waypoint::Reach::Nowhere => {
                        log_info!(LOG, "no walk leads to {trader}, from here or from any waypoint found");
                        verdicts_mut(&mut player.trade, Want::Supplies).insert(trader, (Instant::now(), false));
                        return Ok(None);
                    }
                    waypoint::Reach::Travel(place) => Some(place),
                    waypoint::Reach::Walk => None,
                },
            };
            log_info!(LOG, "the camp has {have} supplies (a night's rest takes {NIGHT}) and the party {purse} gold: to {trader} for more");
            player.trade.with = Some(trader.clone());
            player.trade.place = place.clone();
            player.trade.stage = Stage::Going(Instant::now());
            (trader, place)
        }
        _ => return Ok(None),
    };
    let Stage::Going(since) = player.trade.stage else { return Ok(None) };
    let Some(d) = player.bridge.distance(host, &trader)? else {
        leave(player, "the trader is not there");
        return Ok(None);
    };
    // (A trip under way is given up when the objective leaves the party no longer free to go, and the trader is no longer
    // by the way.)
    if !free && d > PASSING {
        player.trade.stage = Stage::Idle;
        return Ok(None);
    }
    if d <= REACH {
        log_info!(LOG, "asking {trader} to trade ({d:.1} m off)");
        player.bridge.call("ActivateTrade", &[json!(host), json!(trader), json!(1), json!(1), json!("NULL_00000000-0000-0000-0000-000000000000"), json!("")])?;
        player.trade.stage = Stage::Opening(Instant::now());
        player.trade.dumped = false;
        return Ok(Some(Step::Acted("asked a trader to trade".into())));
    }
    if since.elapsed() > WALK_PATIENCE {
        leave(player, "the way to the trader takes too long");
        return Ok(None);
    }
    if d > FAR {
        if let Some(place) = &place {
            if waypoint::travel(player, place) {
                return Ok(Some(Step::Acted("to a trader's waypoint by the map".into())));
            }
        }
    }
    if !travel::hop(player, host, &trader, "the trader")? {
        leave(player, "no way leads to the trader");
        return Ok(None);
    }
    Ok(Some(Step::Acted("walking to a trader".into())))
}

/// With the camp's food in hand: goes for healing potions when the packs hold fewer than [`POTIONS_EACH`] a member and the
/// purse allows, at a trader passed by, or about when the party is free to go; the step, or None.
fn potion_errand(player: &mut Player, host: &str, region: &str, purse: i64, free: bool) -> Result<Option<Step>, BridgeError> {
    if purse < POTION_PURSE {
        return Ok(None);
    }
    let want = POTIONS_EACH * story::party(player)?.len() as i64;
    let have = potions(player)?;
    if have >= want {
        return Ok(None);
    }
    player.trade.want = Want::Potions;
    let Some(Picked { trader, place, at }) = pick(player, host, region)? else { return Ok(None) };
    let passing = player.bridge.position(host)?.is_some_and(|here| flat_distance(here, at) <= PASSING);
    if !(free || passing) {
        return Ok(None);
    }
    let place = match place {
        Some(place) => Some(place),
        None => match waypoint::reach(player, host, &trader, true)? {
            waypoint::Reach::Nowhere => {
                verdicts_mut(&mut player.trade, Want::Potions).insert(trader, (Instant::now(), false));
                return Ok(None);
            }
            waypoint::Reach::Travel(place) => Some(place),
            waypoint::Reach::Walk => None,
        },
    };
    // (No journey by the map for potions while the party has some left: a land away and back, in the middle of whatever
    // it was at. A trader come by on the way sells them as well.)
    if place.is_some() && have > 0 && !passing {
        return Ok(None);
    }
    log_info!(LOG, "the party carries {have} healing potions (it keeps {want}) and has {purse} gold: to {trader} for more");
    player.trade.with = Some(trader.clone());
    player.trade.place = place;
    player.trade.stage = Stage::Going(Instant::now());
    Ok(Some(Step::Acted(format!("going to {trader} for healing potions"))))
}

/// Writes the whole of the game's UI as the bridge reads it into the state folder (`screens/trade-<time>.json`).
fn note_screen(player: &Player) {
    let Some(dir) = player.state_dir.as_ref().map(|d| d.join("screens")) else { return };
    let Ok(tree) = player.bridge.post("/ui/tree", &json!({ "all": true })) else { return };
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let file = dir.join(format!("trade-{at}.json"));
    if std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&file, tree.to_string()).is_ok() {
        log_info!(LOG, "the trade's screen is written to {}", file.display());
    }
}

/// Clicks a button of the trade's window; whether it was there to click.
fn click(player: &Player, button: Option<&Node>) -> Result<bool, BridgeError> {
    let Some(b) = button.filter(|b| b.enabled != Some(false)) else { return Ok(false) };
    player.bridge.ui_act(&json!({ "click": { "id": b.id } }))?;
    Ok(true)
}

/// Goes on with the trade whose window is up (or closes a window no trade of the bot's opened); the step, or None
/// when there is no window and none is awaited.
pub fn step(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    let stage = player.trade.stage;
    let Some(window) = screen.widget("Trade") else {
        player.trade.closing_since = None;
        return Ok(match stage {
            Stage::Opening(since) if since.elapsed() < PATIENCE => Some(Step::Waited("the trade is opening".into())),
            Stage::Opening(_) => {
                leave(player, "the trade's window did not open");
                None
            }
            Stage::Idle | Stage::Going(_) => None,
            _ => {
                player.trade.stage = Stage::Idle;
                None
            }
        });
    };
    let button = |name: &str| window.walk().into_iter().find(|n| n.name == name && n.is_button());
    // (The wares are on show before anything is picked among them.)
    if !player.seen("Trade") {
        return Ok(Some(Step::Waited("the trade's window is on show".into())));
    }
    // (A stack put into the offer asks how many, over the whole trade, whichever way the trade is going: one, as it stands. Left
    // unanswered it keeps the window from closing, and the bot once stood for three minutes at "closing the trade".)
    if let Some(split) = screen.widget("SplitItem") {
        click(player, split.walk().into_iter().find(|n| n.name == "ConfirmSplitButton"))?;
        return Ok(Some(Step::Acted("one of the stack".into())));
    }
    let Some(trader) = player.trade.with.clone().filter(|_| !matches!(stage, Stage::Idle | Stage::Going(_))) else {
        // (A window nobody of the bot's asked for, or one the bot forgot with a restart: closed, by the key where the button does not.)
        let since = *player.trade.closing_since.get_or_insert_with(Instant::now);
        if since.elapsed() > Duration::from_secs(10) && player.trade.escaped.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            log_info!(LOG, "the trade's window stays up: closing it with the escape key");
            player.trade.escaped = Some(Instant::now());
            player.bridge.input(&json!([{ "key": "escape" }]))?;
        } else {
            click(player, button("TradeCloseBtn"))?;
        }
        return Ok(Some(Step::Acted("closing a trade the bot did not ask for".into())));
    };
    let host = story::host(player)?.unwrap_or_default();
    match stage {
        Stage::Idle | Stage::Going(_) => Ok(None),
        Stage::Opening(_) => {
            player.trade.stage = if player.trade.selling.is_empty() { Stage::Picking } else { Stage::Offering(0) };
            Ok(Some(Step::Waited("the trade is open".into())))
        }
        Stage::Offering(offered) => offer(player, screen, window, offered),
        Stage::SaleBalanced(since) => {
            // (The screen with the sale balanced is written down once for each trade: what the trader's purse comes to is read from it.)
            if since.elapsed() > Duration::from_millis(600) && !player.trade.dumped {
                player.trade.dumped = true;
                note_screen(player);
            }
            if since.elapsed() > Duration::from_secs(1) && button("BarterBtn").is_some_and(|b| b.enabled != Some(false)) {
                if let Some(stray) = super::pack::stray_in_offer(player, window, &player.trade.selling)? {
                    leave(player, &format!("{stray} lies in the offer and was not put up for sale"));
                    return Ok(Some(Step::Acted("an offer taken back".into())));
                }
                // (A trader with gold to pay with, offered a little more than that, asks "Donate these items?": the little
                // over is junk the party sent away for, and is given. One with nothing to pay with is never sold to: no
                // offer is made to it.)
                if shown_gold(window, "TraderGold").is_some_and(|p| p >= LEAST_PURSE) {
                    player.asked = Some(Instant::now());
                }
                click(player, button("BarterBtn"))?;
                player.trade.stage = Stage::Sold(loot::gold(player, &host)?, Instant::now());
                return Ok(Some(Step::Acted("bartered".into())));
            }
            if since.elapsed() > PATIENCE {
                leave(player, "the sale was not balanced");
            }
            Ok(Some(Step::Waited("the offer is balanced".into())))
        }
        Stage::Sold(before, since) => {
            let purse = loot::gold(player, &host)?;
            if purse > before {
                log_info!(LOG, "sold for {} gold: the party has {purse}", purse - before);
                player.trade.sold_at = Some(Instant::now());
                player.trade.selling.clear();
                player.trade.counted = None;
                player.trade.stage = Stage::Closing(None);
                return Ok(Some(Step::Acted("sold".into())));
            }
            if since.elapsed() > PATIENCE {
                leave(player, "the sale did not go through");
            }
            Ok(Some(Step::Waited("the sale goes through".into())))
        }
        Stage::Picking => {
            // (The whole screen of the trade is written down once for each trade: the player's own side of it, where what
            // is to be sold is put, is learnt from it.)
            if !player.trade.dumped {
                player.trade.dumped = true;
                note_screen(player);
            }
            let wares = wares(player, &trader)?;
            let cells: Vec<&Node> = window.named("TraderInventory").map(|list| list.walk().into_iter().filter(|n| n.name == "CellRoot").collect()).unwrap_or_default();
            let want = player.trade.want;
            let at = choose_for(want, &wares).filter(|_| cells.len() == wares.len()).and_then(|(i, worth)| cells.get(i).and_then(|c| c.centre()).map(|at| (at, worth)));
            let Some(([x, y], worth)) = at else {
                leave(player, &format!("the wares on show ({}) are not the trader's pack ({}), or hold none of what is wanted ({want:?})", cells.len(), wares.len()));
                return Ok(Some(Step::Waited("no ware to buy".into())));
            };
            // (The game reads the mouse in the screen's measure, whatever width it draws itself at.)
            let scale = screen.named("CanvasRoot").and_then(|c| c.rect).map_or(1.0, |r| SCREEN_WIDTH / r[2].max(1.0));
            let (x, y) = ((x * scale).round() as i64, (y * scale).round() as i64);
            log_info!(LOG, "picking {} among {trader}'s wares (worth {worth} gold)", if want == Want::Supplies { "the camp supplies" } else { "a healing potion" });
            player.bridge.input(&json!([{ "double_click": [x, y] }]))?;
            player.trade.stage = Stage::Offered(worth, Instant::now());
            Ok(Some(Step::Acted("picked a ware".into())))
        }
        Stage::Offered(worth, since) => {
            if window.named("TraderBarterOffer").and_then(|o| o.count).unwrap_or(0) >= 1 && click(player, button("BalanceBtn"))? {
                player.trade.stage = Stage::Balanced(worth, Instant::now());
                return Ok(Some(Step::Acted("balancing the offer with gold".into())));
            }
            if since.elapsed() > PATIENCE {
                leave(player, "the ware did not go into the offer");
            }
            Ok(Some(Step::Waited("the ware goes into the offer".into())))
        }
        Stage::Balanced(worth, since) => {
            let purse = loot::gold(player, &host)?;
            match window.named("PlayerBarterOffer").and_then(price) {
                Some(asked) if fair(asked, worth) && asked <= purse && click(player, button("BarterBtn"))? => {
                    log_info!(LOG, "buying {:?} worth {worth} gold for {asked} (the party has {purse})", player.trade.want);
                    let had = if player.trade.want == Want::Supplies { supplies(player)? } else { potions(player)? };
                    player.trade.stage = Stage::Bartered(purse, had, Instant::now());
                    Ok(Some(Step::Acted("bartered".into())))
                }
                Some(asked) if !fair(asked, worth) || asked > purse => {
                    leave(player, &format!("the offer comes to {asked} gold for what should be worth {worth} (the party has {purse})"));
                    Ok(Some(Step::Waited("the price is not right".into())))
                }
                _ => {
                    if since.elapsed() > PATIENCE {
                        leave(player, "the offer was not balanced");
                    }
                    Ok(Some(Step::Waited("the offer is balanced".into())))
                }
            }
        }
        Stage::Bartered(before, had, since) => {
            let purse = loot::gold(player, &host)?;
            if purse < before && player.trade.want == Want::Potions {
                let have = potions(player)?;
                log_info!(LOG, "bought for {} gold: the party carries {have} healing potions and {purse} gold", before - purse);
                if have <= had {
                    leave(player, &format!("the gold went and no healing potion came ({had} before, {have} after)"));
                    return Ok(Some(Step::Acted("a purchase brought nothing".into())));
                }
                let want = POTIONS_EACH * story::party(player)?.len() as i64;
                let more = have < want && purse >= POTION_PURSE && choose_potion(&wares(player, &trader)?).is_some();
                player.trade.stage = if more { Stage::Picking } else { Stage::Closing(None) };
                return Ok(Some(Step::Acted("bought a healing potion".into())));
            }
            if purse < before {
                player.trade.counted = None;
                let have = supplies(player)?;
                log_info!(LOG, "bought for {} gold: the camp has {have} supplies, the party {purse} gold", before - purse);
                // (Gold gone and no food come: what was picked was no food, and no more of it is bought. A grove's
                // servant was paid three times over for nothing so.)
                if have <= had {
                    leave(player, &format!("the gold went and no camp supplies came ({had} before, {have} after)"));
                    return Ok(Some(Step::Acted("a purchase brought nothing".into())));
                }
                if have >= NIGHT {
                    // (A whole night's rest is to be had again.)
                    player.story.upkeep.short_of_supplies = None;
                }
                let more = have < FILL && purse >= PURSE && choose(&wares(player, &trader)?).is_some();
                player.trade.stage = if more { Stage::Picking } else { Stage::Closing(None) };
                return Ok(Some(Step::Acted("bought camp supplies".into())));
            }
            if since.elapsed() > PATIENCE {
                leave(player, "the barter did not go through");
            }
            Ok(Some(Step::Waited("the barter goes through".into())))
        }
        Stage::Closing(asked) => {
            let since = *player.trade.closing_since.get_or_insert_with(Instant::now);
            if asked.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
                // (A window that stays up for long, whatever is clicked on it, is closed by the key as a player closes it.)
                if since.elapsed() > Duration::from_secs(10) {
                    log_info!(LOG, "the trade's window stays up: closing it with the escape key");
                    player.bridge.input(&json!([{ "key": "escape" }]))?;
                } else {
                    click(player, button("TradeCloseBtn"))?;
                }
                player.trade.stage = Stage::Closing(Some(Instant::now()));
            }
            Ok(Some(Step::Acted("closing the trade".into())))
        }
    }
}

/// Double-clicks the next thing to be sold into the party's offer; with all in it (or enough), balances the offer.
fn offer(player: &mut Player, screen: &Screen, window: &Node, offered: usize) -> Result<Option<Step>, BridgeError> {
    let Some(list) = window.named("PlayerInventory") else {
        leave(player, "no pack of the party's is shown");
        return Ok(Some(Step::Waited("nothing to sell from".into())));
    };
    // (What the trader can pay is on its window: the sale is no more than that. What goes over is given away, not paid.)
    let purse = shown_gold(window, "TraderGold");
    let on_offer = shown_gold(window, "PlayerOfferGold").unwrap_or(0);
    if offered == 0 && on_offer == 0 {
        if let Some(purse) = purse.filter(|p| *p < LEAST_PURSE) {
            leave(player, &format!("the trader has {purse} gold to pay with"));
            return Ok(Some(Step::Waited("no gold to sell for".into())));
        }
    }
    if player.trade.offered_at.is_some_and(|t| t.elapsed() < OFFER_LAG) {
        return Ok(Some(Step::Waited("the offer is counted".into())));
    }
    let full = purse.is_some_and(|p| on_offer >= p);
    let bounds = list.rect.unwrap_or([0.0, 0.0, f64::MAX, f64::MAX]);
    let shown = |c: &&Node| c.centre().is_some_and(|[x, y]| x >= bounds[0] && x <= bounds[0] + bounds[2] && y >= bounds[1] && y <= bounds[1] + bounds[3]);
    if offered < MOST_SALE && !full {
        for cell in list.walk().into_iter().filter(|n| n.name == "CellRoot").filter(shown) {
            if !player.trade.looked.insert(cell.id) {
                continue;
            }
            let data = player.bridge.ui_data(cell.id)?;
            let text = |name: &str| data.value(name).and_then(Value::as_str).unwrap_or_default().to_string();
            // (Only the common: a magic thing is worth more to the party than its price.)
            if !player.trade.selling.contains(guid(&text("EntityUUID"))) || text("Rarity") != "Common" || text("Equipped") != "NotEquipped" {
                continue;
            }
            let Some([x, y]) = cell.centre() else { continue };
            let scale = screen.named("CanvasRoot").and_then(|c| c.rect).map_or(1.0, |r| SCREEN_WIDTH / r[2].max(1.0));
            player.bridge.input(&json!([{ "double_click": [(x * scale).round() as i64, (y * scale).round() as i64] }]))?;
            player.trade.stage = Stage::Offering(offered + 1);
            player.trade.offered_at = Some(Instant::now());
            return Ok(Some(Step::Acted("put a thing up for sale".into())));
        }
    }
    let button = |name: &str| window.walk().into_iter().find(|n| n.name == name && n.is_button());
    if offered > 0 && click(player, button("BalanceBtn"))? {
        log_info!(LOG, "{offered} things offered for sale, worth {on_offer} gold to a trader with {} gold: balancing the offer with the trader's gold", purse.unwrap_or(-1));
        player.trade.stage = Stage::SaleBalanced(Instant::now());
        return Ok(Some(Step::Acted("balancing the offer".into())));
    }
    leave(player, "nothing of the party's could be offered");
    Ok(Some(Step::Waited("nothing to sell".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ware_bought_is_the_one_with_the_most_supplies_for_its_worth() {
        let gold = Ware { supply: 0, worth: 1, potion: false };
        let potion = Ware { supply: 0, worth: 10, potion: true };
        let pack = Ware { supply: 40, worth: 40, potion: false };
        let feast = Ware { supply: 30, worth: 90, potion: false };
        let apple = Ware { supply: 2, worth: 1, potion: false };
        assert_eq!(choose(&[gold, potion, pack]), Some((2, 40)));
        assert_eq!(choose(&[feast, apple, potion, pack, pack]), Some((3, 40)), "the first of two alike");
        assert_eq!(choose(&[gold, potion, apple]), None, "nothing worth the walk");
        let scones = Ware { supply: 10, worth: 10, potion: false };
        let grilled = Ware { supply: 8, worth: 8, potion: false };
        assert_eq!(choose(&[gold, apple, grilled, scones]), Some((2, 8)), "food, where no pack is sold: the first of two as good a buy");
        assert_eq!(choose(&[grilled, Ware { supply: 10, worth: 8, potion: false }]), Some((1, 8)), "the one with more for the gold");
        assert_eq!(choose(&[scones, pack]), Some((0, 10)), "a meal as good a buy as a pack is as good");
        assert_eq!(choose(&[]), None);
    }

    #[test]
    fn the_potion_bought_is_the_best_not_too_dear() {
        let plain = Ware { supply: 0, worth: 50, potion: true };
        let greater = Ware { supply: 0, worth: 100, potion: true };
        let superior = Ware { supply: 0, worth: 400, potion: true };
        let pack = Ware { supply: 40, worth: 40, potion: false };
        assert_eq!(choose_potion(&[pack, plain, greater, superior]), Some((2, 100)));
        assert_eq!(choose_potion(&[pack, superior]), None, "none at a price for the luck of the loot");
        assert_eq!(choose_for(Want::Supplies, &[plain, pack]), Some((1, 40)));
    }

    #[test]
    fn a_price_is_checked_against_the_worth() {
        assert!(fair(83, 40), "what the quartermaster asks for a pack");
        assert!(!fair(33, 40), "the bomb next to it");
        assert!(fair(40, 40) && fair(200, 40) && !fair(201, 40));
    }

    #[test]
    fn an_offer_comes_to_its_first_number() {
        let text = |t: &str| Node { text: Some(t.to_string()), ..Node::default() };
        let offer = Node { children: vec![Node { children: vec![text("Gold"), text(" 83 ")], ..Node::default() }, text("7")], ..Node::default() };
        assert_eq!(price(&offer), Some(83));
        assert_eq!(price(&Node::default()), None);
    }

    #[test]
    fn a_purse_on_the_window_is_read_with_its_thousands_set_off() {
        let text = |t: &str| Node { text: Some(t.to_string()), ..Node::default() };
        let named = |name: &str, t: &str| Node { name: name.to_string(), children: vec![text(t)], ..Node::default() };
        let window = Node { children: vec![named("TraderGold", "1,065"), named("PlayerOfferGold", "95"), named("Empty", "gold")], ..Node::default() };
        assert_eq!(shown_gold(&window, "TraderGold"), Some(1065));
        assert_eq!(shown_gold(&window, "PlayerOfferGold"), Some(95));
        assert_eq!(shown_gold(&window, "Empty"), None);
        assert_eq!(shown_gold(&window, "Nowhere"), None);
    }
}
