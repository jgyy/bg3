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
use crate::log_info;
use crate::logging::Logger;
use crate::play::{Player, Step};

mod gift;
mod kit;
mod sale;
pub(crate) mod tour;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.trade");

/// The traders who sell what a camp eats: the level each stands on, who it is, and the waypoint nearest it.
const TRADERS: [(&str, &str, &str); 1] = [("SCL_Main_A", "S_HAV_HavenOutcasts_HarperQuartermaster_f769815c-d437-4a45-9ae4-aebd53ec8f7c", "Last Light Inn")];
/// The tag the game's merchants carry. (`CanTrade` is true of nearly everybody: of 456 in the Lower City it is true of, 24 are
/// merchants, and the party walked 1,300 m to one of Bhaal's assassins for the grenade on him, 2026-12-16.)
const MERCHANT: &str = "TRADER_91d5ebc6-91ea-44db-8a51-216860d69b5b";
/// How many camp supplies a whole night's rest takes.
pub const NIGHT: i64 = 40;
/// How many camp supplies the party keeps when it can (twenty nights): below this a trader is looked for.
pub const STOCK: i64 = 800;
/// Below this (ten nights) a trip is made to a trader out of the way, where the party is free to go; with more, only a
/// trader passed by is bought from.
pub(crate) const SHORT: i64 = 10 * NIGHT;
/// Below this (four nights) a trip is made to a trader whatever the party is at, where what it is at can wait.
const LOW: i64 = 4 * NIGHT;
/// How many camp supplies the party fills its larder up to (thirty nights; the user's wish, 2026-12-16: far more of them than the ten
/// nights' worth it was), buying and picking up on the way: a camp that runs short mends half a night, costs the fights that follow, and the
/// camp's scenes that wait on a rest.
pub const LARDER: i64 = 1200;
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
/// How far above or below the host a trader it is passing by may stand.
const PASSING_HEIGHT: f64 = 5.0;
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
/// The least gold a merchant has in its purse for the party to sell to it (a trader with none takes what it is given and
/// pays nothing: the game asks "Donate these items?").
const LEAST_PURSE: i64 = 40;
/// How long a thing put in the offer is given to show in what the offer is worth before the next is put in.
const OFFER_LAG: Duration = Duration::from_millis(200);
/// How long what was bought is given to come into the pack once the gold for it is gone.
const COMES_WITHIN: Duration = Duration::from_millis(1500);
/// How long after a trade is asked for what the story stocks the trader with is in its pack.
const STOCKED_WITHIN: Duration = Duration::from_millis(900);
/// The most things offered in one sale.
const MOST_SALE: usize = 48;
/// The most a ware may cost for what it is worth (a trader who dislikes the party asks about twice the worth; one in the
/// Emerald Grove asked 40 gold for a healing potion worth 10, and at a ceiling of three times the party went there by the
/// map from the Risen Road, bought nothing, and walked half a kilometre back).
const DEAREST: i64 = 5;
/// What a trade is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
enum Want {
    /// camp supplies
    #[default]
    Supplies,
    /// healing potions
    Potions,
    /// what a hard fight takes from the packs: potions of speed, scrolls, elixirs, coatings, grenades ([`kit`])
    Kit,
    /// something better to wear or to fight with (bought on a round of the shops only: [`tour`])
    Gear,
    /// thieves' tools and trap disarm toolkits ([`kit::tools`])
    Tools,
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
    /// the same for a fight's kit
    kit_verdicts: BTreeMap<String, (Instant, bool)>,
    /// the same for the tools
    tool_verdicts: BTreeMap<String, (Instant, bool)>,
    /// what the party holds of a fight's kit
    held: kit::Held,
    /// how many lie in the stack of the ware picked
    stack: i64,
    /// the traders found to be no merchant to sell to (or not to pay), and when (their packs are not what the camp's food is bought from)
    sale_verdicts: BTreeMap<String, (Instant, bool)>,
    /// what the trade under way is for
    want: Want,
    /// the camp supplies in the party's packs, and when they were counted
    counted: Option<(Instant, i64)>,
    /// what each thing once counted feeds, and whether it is a bag: neither changes
    fare: std::collections::HashMap<String, (i64, bool)>,
    /// when a trader was last left without a trade
    left: Option<Instant>,
    /// the things of the host's to be sold in the trade under way (item GUIDs), none while buying
    selling: BTreeSet<String>,
    /// what the sale under way remembers of its offer
    offer: sale::Offer,
    /// when something was last sold
    sold_at: Option<Instant>,
    /// what the host holds that a trader may have, what it is worth, and when that was looked at (it is looked at once in
    /// `sale::STOCK_AGE`: the packs are listed thing by thing)
    to_sell: Option<(Instant, Vec<String>, i64)>,
    /// whether the trade under way is a gift ([`gift`])
    gift: bool,
    /// the round of the shops under way
    tour: Option<tour::Tour>,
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
    /// which of a fight's kit it is, by its place in that list
    kit: Option<usize>,
    /// how many lie in its stack
    stack: i64,
    /// which of the tools it is ([`kit::tool`])
    tool: Option<usize>,
}

/// The place among the wares of the one to buy for the camp (the most supplies for its worth), and its worth.
fn choose(wares: &[Ware]) -> Option<(usize, i64)> {
    wares.iter().enumerate().filter(|(_, w)| w.supply >= WORTH && w.worth > 0).max_by(|a, b| (a.1.supply * b.1.worth).cmp(&(b.1.supply * a.1.worth)).then(b.0.cmp(&a.0))).map(|(i, w)| (i, w.worth))
}

/// The place of the ware to buy for `want`, and its worth.
fn choose_for(want: Want, wares: &[Ware], held: &kit::Held) -> Option<(usize, i64)> {
    match want {
        Want::Supplies => choose(wares),
        Want::Potions => kit::choose_potion(wares),
        Want::Kit => held.choose(wares),
        Want::Gear => None,
        Want::Tools => kit::choose_tool(held, wares),
    }
}

/// Whether a price is one a ware of this worth may cost, with up to `stack` pieces of it in the offer.
fn fair(price: i64, worth: i64, stack: i64) -> bool {
    price >= worth && price <= DEAREST * worth * stack.max(1)
}

/// A sum of gold the trade's window shows under the name of a widget (the thousands set off by a comma: "1,065").
fn shown_gold(window: &Node, name: &str) -> Option<i64> {
    window.named(name)?.texts().iter().find_map(|t| t.replace(',', "").trim().parse::<i64>().ok())
}

/// The gold an offer comes to: the first number among its texts.
fn price(offer: &Node) -> Option<i64> {
    offer.texts().iter().find_map(|t| t.trim().parse::<i64>().ok())
}

/// What one of a stack is worth: the story tells the whole stack's worth, and two counts of it (the things of this very
/// kind, and all that lie in the stack). Six greater healing potions at 96 gold were one of 96 by the first count.
fn a_piece(worth: i64, count: i64, total: i64) -> i64 {
    worth / total.max(count).max(1)
}

/// What a trader has for sale, in the order its pack lists it: all it does not wear and may part with. (What is not for
/// sale, a key of its house say, is not on show: with the Stormshore Tabernacle's hatch key counted among its keeper's
/// wares the party turned away from its healing potions seven times on 2026-12-16, and went into a lost fight with none.) The things, and
/// what each is.
fn wares(player: &Player, trader: &str) -> Result<(Vec<String>, Vec<Ware>), BridgeError> {
    let items = player.bridge.inventory(trader)?;
    let (mut names, mut out) = (Vec::new(), Vec::new());
    let mut asks = Vec::new();
    for i in &items {
        asks.push(json!({ "query": "IsEquipped", "args": [i, null] }));
        asks.push(json!({ "query": "ItemGetSupplyValue", "args": [i, null] }));
        asks.push(json!({ "query": "ItemGetGoldValue", "args": [i, null] }));
        asks.push(json!({ "query": "GetStackAmount", "args": [i, null, null] }));
        asks.push(json!({ "query": "GetTemplate", "args": [i, null] }));
        asks.push(json!({ "query": "IsTradable", "args": [i, null] }));
    }
    let answers = player.bridge.batch(&asks)?;
    for (i, item) in items.iter().enumerate() {
        let told = |k: usize, at: &str| answers.get(6 * i + k).and_then(|a| a.pointer(at)).and_then(Value::as_i64);
        let int = |k: usize| told(k, "/args/1").unwrap_or(0);
        let template = answers.get(6 * i + 4).and_then(|a| a.pointer("/args/1")).and_then(Value::as_str).unwrap_or_default();
        let potion = crate::play::combat::tactics::POTIONS.iter().any(|p| template.ends_with(guid(p)));
        if int(0) != 1 && told(5, "/args/1") != Some(0) {
            // (A stack's worth is the whole stack's; its supplies are one's.)
            let (count, total) = (int(3), told(3, "/args/2").unwrap_or(0));
            names.push(item.clone());
            out.push(Ware { supply: int(1), worth: a_piece(int(2), count, total), potion, kit: kit::place(template), stack: count.max(total).max(1), tool: kit::tool(template) });
        }
    }
    Ok((names, out))
}

impl Want {
    /// What it is called in the log.
    fn name(self) -> &'static str {
        match self {
            Want::Supplies => "camp supplies",
            Want::Potions => "healing potions",
            Want::Kit => "things for a hard fight",
            Want::Gear => "better gear",
            Want::Tools => "thieves' tools and trap kits",
        }
    }
}

/// How much the party has now of what the trade under way is for.
fn in_hand(player: &mut Player) -> Result<i64, BridgeError> {
    match player.trade.want {
        Want::Supplies => supplies(player),
        Want::Potions => kit::potions(player),
        Want::Kit => kit::count(player, true),
        Want::Gear => tour::holds_picked(player),
        Want::Tools => kit::tools_count(player),
    }
}

impl Trade {
    /// Whether the camp's supplies, as last counted, are so few that a trader is gone to whatever the party is at.
    pub(crate) fn larder_low(&self) -> bool {
        self.counted.is_some_and(|(_, supplies)| supplies < LOW)
    }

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
        player.bridge.inventories_ahead(&holders)?;
        for holder in &holders {
            let items = player.bridge.inventory(holder)?;
            // (Only how many there are of what feeds is asked again: the camp's chest, asked whole at every count, took two
            // seconds of the party's time each.)
            let new: Vec<&String> = items.iter().filter(|i| !player.trade.fare.contains_key(*i)).collect();
            let asks: Vec<Value> = new.iter().flat_map(|i| [json!({ "query": "ItemGetSupplyValue", "args": [i, null] }), json!({ "query": "IsContainer", "args": [i, null] })]).collect();
            let answers = player.bridge.batch(&asks)?;
            for (i, item) in new.iter().enumerate() {
                let int = |k: usize| answers.get(2 * i + k).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64).unwrap_or(0);
                player.trade.fare.insert((*item).clone(), (int(0), int(1) == 1));
            }
            let of = |item: &String| player.trade.fare.get(item).copied().unwrap_or_default();
            let food: Vec<&String> = items.iter().filter(|i| of(i).0 > 0).collect();
            let asks: Vec<Value> = food.iter().map(|i| json!({ "query": "GetStackAmount", "args": [i, null, null] })).collect();
            let answers = player.bridge.batch(&asks)?;
            let many = |k: usize| answers.get(k).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64).unwrap_or(0).max(1);
            total += food.iter().enumerate().map(|(k, item)| of(item).0 * many(k)).sum::<i64>();
            bags.extend(items.iter().filter(|i| of(i).1).cloned());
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
    player.trade.gift = false;
    let touring = tour::touring(player);
    if touring {
        tour::broke_off(player);
    }
    if let Some(trader) = player.trade.with.take().filter(|_| !touring) {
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

/// Whether `trader` sells what the party wants now (asked of its wares, and taken to hold for a while), and is no enemy.
fn sells(player: &mut Player, host: &str, trader: &str) -> Result<bool, BridgeError> {
    let want = player.trade.want;
    if let Some((at, yes)) = verdicts(&player.trade, want).get(trader) {
        if at.elapsed() < if *yes { STOCKED_FOR } else { AGAIN } {
            return Ok(*yes);
        }
    }
    let int = |name: &str| -> Result<Option<i64>, BridgeError> { Ok(player.bridge.query(name, &[json!(trader), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64))) };
    let foe = player.bridge.query("IsEnemy", &[json!(host), json!(trader), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)) == Some(1);
    let yes = !foe && int("IsDead")? != Some(1) && int("CanTrade")? == Some(1) && choose_for(want, &wares(player, trader)?.1, &player.trade.held).is_some();
    verdicts_mut(&mut player.trade, want).insert(trader.to_string(), (Instant::now(), yes));
    log_info!(LOG, "{trader} asked of its wares: it {} {}", if yes { "sells" } else { "does not sell" }, want.name());
    Ok(yes)
}

/// What the traders were found to sell of what is wanted.
fn verdicts(trade: &Trade, want: Want) -> &BTreeMap<String, (Instant, bool)> {
    match want {
        Want::Supplies => &trade.verdicts,
        Want::Potions => &trade.potion_verdicts,
        Want::Kit | Want::Gear => &trade.kit_verdicts,
        Want::Tools => &trade.tool_verdicts,
    }
}

/// The same, to be written.
fn verdicts_mut(trade: &mut Trade, want: Want) -> &mut BTreeMap<String, (Instant, bool)> {
    match want {
        Want::Supplies => &mut trade.verdicts,
        Want::Potions => &mut trade.potion_verdicts,
        Want::Kit | Want::Gear => &mut trade.kit_verdicts,
        Want::Tools => &mut trade.tool_verdicts,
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
    let around = player.bridge.characters_around(host, SCAN_RADIUS)?;
    let mut asks = Vec::new();
    for c in &around {
        asks.push(json!({ "query": "CanTrade", "args": [c, null] }));
        asks.push(json!({ "query": "IsDead", "args": [c, null] }));
        asks.push(json!({ "query": "IsEnemy", "args": [host, c, null] }));
        asks.push(json!({ "query": "IsTagged", "args": [c, MERCHANT, null] }));
    }
    let answers = player.bridge.batch(&asks)?;
    let int = |i: usize, k: usize, at: &str| answers.get(4 * i + k).and_then(|a| a.pointer(at)).and_then(Value::as_i64);
    let merchant = |i: usize, c: &str| int(i, 3, "/args/2") == Some(1) || tour::SHOPS.contains(&c) || TRADERS.iter().any(|t| t.1 == c);
    let open = |i: usize| int(i, 0, "/args/1") == Some(1) && int(i, 1, "/args/1") != Some(1) && int(i, 2, "/args/2") != Some(1);
    let trading: Vec<&String> = around.iter().enumerate().filter(|&(i, c)| open(i) && merchant(i, c)).map(|(_, c)| c).collect();
    let at = player.bridge.positions(&trading.iter().map(|c| c.as_str()).collect::<Vec<_>>())?;
    out.extend(trading.into_iter().zip(at).filter_map(|(c, at)| at.map(|at| (c.clone(), at))));
    log_info!(LOG, "{level}: {} traders about", out.len());
    player.trade.known = Some(Known { level: level.to_string(), traders: out.clone(), at: Instant::now() });
    Ok(out)
}

/// The trader to go to in `level`: the one named for the land, else the nearest found about the host that sells camp
/// supplies and stands outside ground the party keeps out of (a fortress's); with the waypoint to go to it from by the
/// map where it is far.
fn pick(player: &mut Player, host: &str, level: &str) -> Result<Option<Picked>, BridgeError> {
    if let Some(&(_, trader, place)) = TRADERS.iter().find(|t| t.0 == level && player.trade.want == Want::Supplies) {
        if sells(player, host, trader)? {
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
        let fresh = |trade: &Trade| verdicts(trade, trade.want).get(&trader).is_some_and(|(t, _)| t.elapsed() < AGAIN);
        if story::explore::off_limits(player, level, at) {
            if !fresh(&player.trade) {
                let beyond = story::explore::areas::beyond(player, level, at);
                log_info!(LOG, "{trader} stands in ground the party keeps out of now ({}): not asked", if beyond { "an area above its level" } else { "guarded or held off" });
                let want = player.trade.want;
                verdicts_mut(&mut player.trade, want).insert(trader.clone(), (Instant::now(), false));
            }
            continue;
        }
        if verdicts(&player.trade, player.trade.want).get(&trader).is_some_and(|(t, yes)| !*yes && t.elapsed() < AGAIN) {
            continue;
        }
        asked += 1;
        if sells(player, host, &trader)? {
            return Ok(Some(Picked { trader, place: None, at }));
        }
        // (A few at a time: a sweep of every trader of a level held the party still for sixteen seconds.)
        if asked >= ASKED_A_STEP {
            return Ok(None);
        }
    }
    if player.trade.nothing_said.is_none_or(|t| t.elapsed() >= Duration::from_secs(300)) {
        player.trade.nothing_said = Some(Instant::now());
        log_info!(LOG, "no trader of {level} sells {} now ({asked} asked of their wares)", player.trade.want.name());
    }
    Ok(None)
}

/// Whether `at` is within `reach` metres of `here`, on its floor.
fn beside(here: Pos, at: Pos, reach: f64) -> bool {
    flat_distance(here, at) <= reach && (here[1] - at[1]).abs() <= PASSING_HEIGHT
}

/// Whether whoever stands at `here` is passing by a trader at `at`: near it, and on its floor. (A trader on the roof of Wyrm's
/// Rock, 42 m straight above the street, was taken to stand by the way, and walked to, 290 m, with four nights' food in hand.)
fn passing_by(here: Pos, at: Pos) -> bool {
    beside(here, at, PASSING)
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
        // (On a round of the shops, which is next is the round's to say.)
        (Stage::Idle, _) if tour::touring(player) => return Ok(None),
        (Stage::Idle, _) => {
            // (Cheap things first: the purse, and the count of what the packs hold, taken now and then.)
            let purse = loot::gold(player, host)?;
            player.trade.selling.clear();
            if let Some((trader, place)) = sale::begin(player, host, &region, purse, free)? {
                player.trade.with = Some(trader.clone());
                player.trade.place = place;
                player.trade.stage = Stage::Going(Instant::now());
                return Ok(Some(Step::Acted(format!("going to {trader} to sell"))));
            }
            // (The tools first: they cost a few gold, and every lock and trap on the way asks for them.)
            if let Some(step) = kit::tools(player, host, &region, purse, free)? {
                return Ok(Some(step));
            }
            if purse < PURSE {
                return Ok(None);
            }
            let have = supplies(player)?;
            // (Before the sweep of the traders' wares, which is long: the party goes shopping short of two nights' worth only.)
            if have >= STOCK {
                return kit::errand(player, host, &region, purse, free);
            }
            player.trade.want = Want::Supplies;
            // (With two nights' food in hand, what the next fight takes is seen to as well.)
            let Some(Picked { trader, place, at }) = pick(player, host, &region)? else {
                return if have >= SHORT { kit::errand(player, host, &region, purse, free) } else { Ok(None) };
            };
            // (Only when the party is free to go (it is at a hunt, or exploring), or the trader stands by its way: an
            // errand across the land in the middle of what the story asks next is one the story does not wait for (a
            // party fresh into the cursed lands once left for the inn's trader, unwarded, past the convoy it was there
            // to meet). Short of two nights' worth the trader is gone to; passing by, the stock is filled up.)
            // (And nothing is bought out of the way while two nights and more are held.)
            let passing = player.bridge.position(host)?.is_some_and(|here| passing_by(here, at));
            if have >= if passing { FILL } else { SHORT } || !(free || passing) {
                return if have >= SHORT { kit::errand(player, host, &region, purse, free) } else { Ok(None) };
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
        // (As the game's own button for it does: the story fills a merchant's shelves, once between two nights, when a trade is asked for
        // so, and opens the window then. Opened past it, with `ActivateTrade`, every shop the party ever went to stood all but empty:
        // Dammon with five things, the city's dealer in weapons with one, 2026-12-16.)
        // (What the event answers is not to be gone by: it says no where the story did all of it.)
        player.bridge.raise("RequestTrade", &[json!(host), json!(trader), json!(1), json!("")])?;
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
        player.trade.offer.split();
        return Ok(Some(Step::Acted("one of the stack".into())));
    }
    let host = story::host(player)?.unwrap_or_default();
    if player.trade.with.is_none() && gift::begin(player, &host)? {
        return Ok(Some(Step::Waited("a gift is picked".into())));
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
    match stage {
        Stage::Idle | Stage::Going(_) => Ok(None),
        // (The shelves filled a moment ago are to be there to see.)
        Stage::Opening(since) if since.elapsed() < STOCKED_WITHIN => Ok(Some(Step::Waited("the wares are laid out".into()))),
        Stage::Opening(_) => {
            player.bridge.forget_packs();
            player.trade.offer = sale::Offer::default();
            player.trade.stage = if player.trade.selling.is_empty() { Stage::Picking } else { Stage::Offering(0) };
            Ok(Some(Step::Waited("the trade is open".into())))
        }
        Stage::Offering(offered) => sale::offer(player, screen, window, offered),
        Stage::SaleBalanced(since) => {
            // (The screen with the sale balanced is written down once for each trade: what the trader's purse comes to is read from it.)
            if since.elapsed() > Duration::from_millis(600) && !player.trade.dumped {
                player.trade.dumped = true;
                note_screen(player);
            }
            if since.elapsed() > Duration::from_secs(1) && button("BarterBtn").is_some_and(|b| b.enabled != Some(false)) {
                // (Never bartered on with a thing in the offer that was not put there: it is taken back out first.)
                if let Some(step) = sale::take_back(player, screen, window, &player.bridge.cells_held()?)? {
                    return Ok(Some(step));
                }
                // (A trader with gold to pay with, offered a little more than that, asks "Donate these items?": the little
                // over is junk the party sent away for, and is given. One with nothing to pay with is never sold to: no
                // offer is made to it.)
                if player.trade.gift || shown_gold(window, "TraderGold").is_some_and(|p| p >= LEAST_PURSE) {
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
        Stage::Sold(_, since) if player.trade.gift && since.elapsed() <= PATIENCE => Ok(gift::given(player, window).or_else(|| Some(Step::Waited("the gift is taken".into())))),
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
            let touring = tour::touring(player);
            let (items, wares) = wares(player, &trader)?;
            let choice = if touring { tour::pick(player, &host, &items, &wares)? } else { choose_for(player.trade.want, &wares, &player.trade.held) };
            let want = player.trade.want;
            let Some((i, worth)) = choice else {
                if touring {
                    log_info!(LOG, "{trader} has nothing more that the party wants and can pay");
                    player.trade.stage = Stage::Closing(None);
                } else {
                    leave(player, &format!("the wares hold none of what is wanted ({want:?})"));
                }
                return Ok(Some(Step::Waited("no ware to buy".into())));
            };
            let stack = wares[i].stack;
            let [x, y] = match sale::find(player, screen, window, &items[i], (i, wares.len()))? {
                sale::Found::At(at) => at,
                sale::Found::Scrolled => return Ok(Some(Step::Acted("scrolling the wares to what is wanted".into()))),
                sale::Found::Nowhere => {
                    leave(player, &format!("{} is not among the wares on show", items[i]));
                    return Ok(Some(Step::Waited("no ware to buy".into())));
                }
            };
            // (The game reads the mouse in the screen's measure, whatever width it draws itself at.)
            let scale = sale::scale(screen);
            let (x, y) = ((x * scale).round() as i64, (y * scale).round() as i64);
            log_info!(LOG, "picking {} among {trader}'s wares ({}, worth {worth} gold, {stack} of it)", want.name(), items[i]);
            player.trade.stack = stack;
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
            // (A stack goes into the offer whole where the game does not ask how many: the price is the whole stack's then.)
            let stack = if player.trade.want == Want::Supplies { 1 } else { player.trade.stack.max(1) };
            let right = |asked: i64| fair(asked, worth, stack) && (!matches!(player.trade.want, Want::Kit | Want::Gear) || kit::affordable(asked, purse));
            match window.named("PlayerBarterOffer").and_then(price) {
                Some(asked) if right(asked) && asked <= purse && click(player, button("BarterBtn"))? => {
                    log_info!(LOG, "buying {:?} worth {worth} gold for {asked} (the party has {purse})", player.trade.want);
                    let had = in_hand(player)?;
                    player.trade.stage = Stage::Bartered(purse, had, Instant::now());
                    Ok(Some(Step::Acted("bartered".into())))
                }
                Some(asked) if !right(asked) || asked > purse => {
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
            // (The gold goes a moment before what it bought comes: a pack listed in between, and taken to hold that for the next
            // seconds, read as a purchase that brought nothing, and the trader was left with the larder half empty.)
            if purse < before && since.elapsed() < COMES_WITHIN {
                player.bridge.forget_packs();
                player.trade.counted = None;
                let have = in_hand(player)?;
                if have <= had {
                    return Ok(Some(Step::Waited("what was bought comes".into())));
                }
            }
            if purse < before && player.trade.want != Want::Supplies {
                let have = in_hand(player)?;
                let what = player.trade.want.name();
                log_info!(LOG, "bought for {} gold: the party carries {have} {what} and {purse} gold", before - purse);
                if have <= had {
                    leave(player, &format!("the gold went and no {what} came ({had} before, {have} after)"));
                    return Ok(Some(Step::Acted("a purchase brought nothing".into())));
                }
                tour::bought(player);
                let more = tour::touring(player) || kit::more(player, have, purse)? && choose_for(player.trade.want, &wares(player, &trader)?.1, &player.trade.held).is_some();
                player.trade.stage = if more { Stage::Picking } else { Stage::Closing(None) };
                return Ok(Some(Step::Acted(format!("bought {what}"))));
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
                let more = tour::touring(player) || have < FILL && purse >= PURSE && choose(&wares(player, &trader)?.1).is_some();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stack_is_worth_its_pieces() {
        assert_eq!(a_piece(96, 1, 6), 16, "six greater healing potions, the first count telling of one");
        assert_eq!(a_piece(150, 6, 6), 25);
        assert_eq!(a_piece(40, 1, 0), 40, "no second count told");
    }

    #[test]
    fn a_trader_floors_above_is_not_passed_by() {
        assert!(passing_by([0.0, 1.0, 0.0], [10.0, 2.0, 5.0]));
        assert!(!passing_by([4.8, 0.4, 96.6], [-2.3, 42.9, 84.8]), "on the roof");
        assert!(!passing_by([0.0, 1.0, 0.0], [16.0, 1.0, 0.0]), "too far off");
    }

    #[test]
    fn the_ware_bought_is_the_one_with_the_most_supplies_for_its_worth() {
        let gold = Ware { supply: 0, worth: 1, potion: false, kit: None, stack: 1, tool: None };
        let potion = Ware { supply: 0, worth: 10, potion: true, kit: None, stack: 1, tool: None };
        let pack = Ware { supply: 40, worth: 40, potion: false, kit: None, stack: 1, tool: None };
        let feast = Ware { supply: 30, worth: 90, potion: false, kit: None, stack: 1, tool: None };
        let apple = Ware { supply: 2, worth: 1, potion: false, kit: None, stack: 1, tool: None };
        assert_eq!(choose(&[gold, potion, pack]), Some((2, 40)));
        assert_eq!(choose(&[feast, apple, potion, pack, pack]), Some((3, 40)), "the first of two alike");
        assert_eq!(choose(&[gold, potion, apple]), None, "nothing worth the walk");
        let scones = Ware { supply: 10, worth: 10, potion: false, kit: None, stack: 1, tool: None };
        let grilled = Ware { supply: 8, worth: 8, potion: false, kit: None, stack: 1, tool: None };
        assert_eq!(choose(&[gold, apple, grilled, scones]), Some((2, 8)), "food, where no pack is sold: the first of two as good a buy");
        assert_eq!(choose(&[grilled, Ware { supply: 10, worth: 8, potion: false, kit: None, stack: 1, tool: None }]), Some((1, 8)), "the one with more for the gold");
        assert_eq!(choose(&[scones, pack]), Some((0, 10)), "a meal as good a buy as a pack is as good");
        assert_eq!(choose(&[]), None);
    }

    #[test]
    fn a_price_is_checked_against_the_worth() {
        assert!(fair(83, 40, 1), "what the quartermaster asks for a pack");
        assert!(!fair(33, 40, 1), "the bomb next to it");
        assert!(fair(150, 25, 6), "a stack of six, put in whole");
        assert!(fair(40, 40, 1) && fair(200, 40, 1) && !fair(201, 40, 1));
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
