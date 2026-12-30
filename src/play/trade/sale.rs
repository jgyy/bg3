//! The sale's side of a trade's window: the party's things put into its offer a handful at a time, each seen to have left the
//! pack before the next are clicked, and whatever landed in the offer unasked taken back out of it.
//!
//! A double-click lands on whatever lies under it when the game comes to it, and the pack's cells move up as a thing
//! leaves them. Clicked a fixed 350 ms apart, a click now and then came before the last thing had left and landed on its
//! neighbour: a book, a key, once the Spear of Night. The offer was then taken back whole and the trader left: every sale
//! of 2026-12-15 ended so ("no trade: ... lies in the offer and was not put up for sale"), half a minute at a trader's
//! window for nothing, and again at the next trader. So the things clicked are watched until no cell of the pack holds them,
//! the cells are given a moment to settle, and a thing found in the offer that was not put there is double-clicked back
//! out of it, where a player takes it back.
//!
//! One at a time, each took a second (two dozen of them, half a minute of every trade). But only the cells after the one a
//! thing leaves move up: clicked from the last to the first, a handful of them are put into the offer in one go, every click
//! on a cell that has not moved. A stack asks how many of it, over the whole window, and is clicked alone.

use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{beside, click, found, leave, passing_by, shown_gold, Stage, AGAIN, LEAST_PURSE, LOG, MOST_SALE, OFFER_LAG};
use crate::bridge::osi::{flat_distance, guid};
use crate::bridge::ui::{Held, Node, Screen};
use crate::bridge::BridgeError;
use crate::play::story::{self, waypoint};
use crate::play::{pack, Player, Step};
use crate::{log_debug, log_info};

/// How long an offer may be worth nothing to the trader before it is left.
const WORTHLESS: Duration = Duration::from_millis(1500);
/// How long a thing clicked is given to leave its cell before the click is taken not to have landed.
const LEAVES_WITHIN: Duration = Duration::from_secs(2);
/// How many things that were not for sale are taken back out of one sale's offer before the sale is left.
const TAKEN_BACK_MOST: u32 = 6;

/// Below this much gold the party sells what it has no use for at any trader it comes to, whatever that is worth.
const SELL_BELOW: i64 = 400;
/// How much more of the game's worth there must be to sell than metres to the trader, for a party short of gold to go there for it. (Two hundred gold on it, the party
/// walked 374 m back to the grove from the village it had just come to, for four things that brought 50 gold, and out again: "character kept going back and forth fix
/// it", the user, 2026-12-23. What is not sold now is sold where the way leads by a trader.)
const WORTH_A_METRE: f64 = 2.0;
/// The same for a party that plays for its quests, whose round comes by the shops again and again. (Out of the goblins' camp it went 99 m back with 218 gold's worth, 2026-12-24.)
const WORTH_A_METRE_ON_THE_ROUND: f64 = 8.0;
/// What the things the party has no use for must be worth together, in gold, for it to go to a trader for them (passing by
/// one, it sells them whatever they are worth): a pack full of spare arms, armour and read books is dead weight, and a
/// purse of a thousand gold is no reason to carry it about. (A merchant pays a fraction of what the game's data says a thing
/// is worth: four things "worth 248 gold" were walked 500 m for, and brought 32.)
const SELL_WORTH: i64 = 600;
/// From this much gold on nobody is gone out of the way to for a sale, however much there is to sell: only a trader about
/// ([`ABOUT`]) is. (5,766 gold on it, the party climbed out of the cellar it was exploring and set off 919 m for the circus.)
const RICH: i64 = 2000;
/// How near a trader on the host's floor is one about, in metres.
const ABOUT: f64 = 50.0;
/// How long the walk to a trader passed by is at the most, in metres.
pub(super) const PASSING_WALK: f64 = 22.0;
/// How many things a trader's pack holds at least for it to be a merchant, one to sell to (a guard or a goblin the game lets one
/// trade with has hardly any, and no gold to pay with).
const MERCHANT_STOCK: usize = 10;
/// How many things it takes to make a sale worth the walk.
const LEAST_SALE: usize = 4;
/// What a sale to a trader passed by brings at least to be worth its ten seconds, in gold (four things were sold for nine, 2026-12-27).
const LEAST_WORTH: i64 = 60;
/// How long after a sale the next is not begun (what it brought is spent first).
const SALE_AGAIN: Duration = Duration::from_secs(6 * 60);
/// How long what the host holds to be sold is taken to be as it was looked at.
const STOCK_AGE: Duration = Duration::from_secs(45);
/// How many things are double-clicked into the offer in one go.
const HANDFUL: usize = 6;
/// How long more each further thing of a handful is given to leave its cell (the clicks come one after another).
const EACH_TAKES: Duration = Duration::from_millis(500);

/// How many lines the wheel is turned at once over the party's pack, for what is for sale beyond its edge to come into view.
const TURN: i32 = 5;
/// How many turns of the wheel a sale is given at the most.
const TURNS_MOST: u32 = 16;

/// What a sale under way remembers of its offer.
#[derive(Debug, Clone, Default)]
pub(super) struct Offer {
    /// the things put up already (by GUID): none is clicked twice
    tried: BTreeSet<String>,
    /// the things clicked last, until they are seen to have left their cells, and when they were
    clicked: Option<(Vec<String>, Instant)>,
    /// when the cells last changed under a click: they are given a moment to settle
    settled: Option<Instant>,
    /// the things seen in the offer that were put up for sale (or are one of a stack that was)
    vetted: BTreeSet<String>,
    /// how many things not for sale were taken back out of the offer
    taken_back: u32,
    /// how many times the wheel was turned over the pack
    turns: u32,
    /// where the ware looked for was at the last look, once the list was turned to it
    came_by: Option<[f64; 2]>,
    /// since when the things in the offer are worth nothing to the trader
    naught: Option<Instant>,
    /// what the things put up for sale are made after (their templates), once asked
    templates: Option<BTreeSet<String>>,
}

impl Offer {
    /// The thing clicked was a stack and one of it went into the offer: its cell holds the rest, and is done with.
    pub(super) fn split(&mut self) {
        self.clicked = None;
        self.settled = Some(Instant::now());
    }
}

/// Which of the pack's cells on show (`cells`, in order, each with what it holds) are double-clicked next, in the order they
/// are: as many single things as a handful, `room` and the trader's gold left (`gold`; None: no bound) allow, the last first; a
/// stack alone, once no single thing is left.
fn handful(cells: &[&Held], room: usize, gold: Option<i64>) -> Vec<usize> {
    let mut left = gold;
    let mut chosen: Vec<usize> = Vec::new();
    for (i, held) in cells.iter().enumerate().filter(|(_, held)| held.count <= 1) {
        if chosen.len() >= HANDFUL.min(room) || left.is_some_and(|left| left <= 0) {
            break;
        }
        left = left.map(|left| left - held.price.max(0));
        chosen.push(i);
    }
    chosen.reverse();
    if chosen.is_empty() && room > 0 {
        chosen.extend(cells.iter().position(|held| held.count > 1));
    }
    chosen
}

/// Goes to sell what the party has no use for when it is short of gold and a trader is at hand, or, free to go, at a
/// trader about; the step, or None when there is nothing to do.
pub(super) fn begin(player: &mut Player, host: &str, region: &str, purse: i64, free: bool) -> Result<Option<(String, Option<String>)>, BridgeError> {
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
        // (Nor one with an empty purse, which the game tells: the city's newspaper boys and the pickpocket at its gate were gone to, and
        // their trade screen opened and shut, at every passing.)
        if player.bridge.query("GetGold", &[json!(trader), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).is_some_and(|gold| gold < LEAST_PURSE) {
            player.trade.sale_verdicts.insert(trader, (Instant::now(), false));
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
    let passing = passing_by(here, at);
    if !(passing || free) {
        return Ok(None);
    }
    // (What the packs hold is listed thing by thing: once in a while, not at every step the trader is by.)
    if player.trade.to_sell.as_ref().is_none_or(|(at, ..)| at.elapsed() >= STOCK_AGE) {
        let (items, worth) = pack::for_sale(player, host)?;
        log_debug!(LOG, "{} things of the host's are for sale, worth {worth} gold ({trader} is {:.0} m off)", items.len(), flat_distance(here, at));
        player.trade.to_sell = Some((Instant::now(), items, worth));
    }
    let Some((_, junk, worth)) = player.trade.to_sell.clone() else { return Ok(None) };
    if junk.len() < LEAST_SALE {
        return Ok(None);
    }
    // (Short of gold anything is sold; with gold, what is worth the walk to a trader, or what a trader passed by takes.)
    let worth_it = worth >= SELL_WORTH && (purse < RICH && !player.story.lead.quests || beside(here, at, ABOUT));
    let short_of_gold = purse < SELL_BELOW && worth as f64 >= if player.story.lead.quests { WORTH_A_METRE_ON_THE_ROUND } else { WORTH_A_METRE } * flat_distance(here, at);
    if !(passing && worth >= LEAST_WORTH || short_of_gold || worth_it) {
        return Ok(None);
    }
    let place = match waypoint::reach(player, host, &trader, true)? {
        waypoint::Reach::Nowhere => {
            player.trade.sale_verdicts.insert(trader, (Instant::now(), false));
            return Ok(None);
        }
        // (No journey by the map to sell with gold in the purse: 38 m from the Underdark's far shore, 1,951 gold on it, the
        // party travelled to the grove with its junk and had a kilometre and more to walk back.)
        waypoint::Reach::Travel(_) if purse >= SELL_BELOW => {
            player.trade.sale_verdicts.insert(trader, (Instant::now(), false));
            return Ok(None);
        }
        waypoint::Reach::Travel(place) => Some(place),
        waypoint::Reach::Walk => None,
    };
    // (One 11 m off through the air was 47 m of tunnels and a ladder away: set off for and let go of four times in an hour, "still a lot of walking back and forth", the user, 2026-12-29.)
    if passing && place.is_none() && !(free && worth_it) && story::chart::walk_length(player, host, here, at)?.is_none_or(|walk| walk > PASSING_WALK) {
        player.trade.sale_verdicts.insert(trader, (Instant::now(), false));
        return Ok(None);
    }
    log_info!(LOG, "the party has {purse} gold and {} things worth {worth} gold that it has no use for: to {trader} to sell them", junk.len());
    player.trade.selling = junk.iter().map(|item| guid(item).to_string()).collect();
    player.trade.offer = Offer::default();
    player.trade.buys = false;
    Ok(Some((trader, place)))
}

/// Has the party, on its way to `trader` to buy, sell it first what it has no use for: the purse is the fuller for what it buys there next. (Bought from, sold to and gone to for more, Moonrise's
/// quartermaster was asked for his wares three times in half a minute, 2026-12-29.)
pub(super) fn along(player: &mut Player, host: &str, trader: &str) -> Result<(), BridgeError> {
    if player.trade.sale_verdicts.get(trader).is_some_and(|(at, sells)| !sells && at.elapsed() < STOCK_AGE) {
        return Ok(());
    }
    let (items, worth) = pack::for_sale(player, host)?;
    if !items.is_empty() && worth >= LEAST_WORTH {
        log_info!(LOG, "{trader} is sold {} things worth {worth} gold first", items.len());
        player.trade.buys = true;
        player.trade.selling = items.iter().map(|item| guid(item).to_string()).collect();
        player.trade.offer = Offer::default();
    }
    player.trade.to_sell = Some((Instant::now(), items, worth));
    Ok(())
}

/// What `item` is made after (its template), "" where the game does not say.
fn template(player: &Player, item: &str) -> Result<String, BridgeError> {
    Ok(player.bridge.query("GetTemplate", &[json!(item), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_str).map(str::to_string)).unwrap_or_default())
}

/// Whether `item`, found in the offer and not itself put up for sale, is one of a stack that was: the stack is split for
/// it, and the one that goes into the offer is a thing of its own, new to the game, known only by what it is made after.
/// (Taken for a thing that landed there by a click gone astray, it had every sale of a stack taken back: the "book", the
/// "key" of the sales that failed.)
fn of_a_stack(player: &mut Player, item: &str) -> Result<bool, BridgeError> {
    if player.trade.offer.templates.is_none() {
        let asks: Vec<Value> = player.trade.selling.iter().map(|chosen| json!({ "query": "GetTemplate", "args": [chosen, null] })).collect();
        let answers = if asks.is_empty() { Vec::new() } else { player.bridge.batch(&asks)? };
        player.trade.offer.templates = Some(answers.iter().filter_map(|a| a.pointer("/args/1").and_then(Value::as_str).map(str::to_string)).filter(|t| !t.is_empty()).collect());
    }
    let made_after = template(player, item)?;
    Ok(!made_after.is_empty() && player.trade.offer.templates.as_ref().is_some_and(|known| known.contains(&made_after)))
}

/// Turns the wheel by `lines` over the point `at` of the UI, as a player scrolls a list.
fn turn(player: &Player, screen: &Screen, [x, y]: [f64; 2], lines: i32) -> Result<(), BridgeError> {
    let scale = scale(player, screen)?;
    player.bridge.input(&json!([{ "move": [(x * scale).round() as i64, (y * scale).round() as i64] }, { "wait": 2 }, { "wheel": lines }])).map(|_| ())
}

/// Where a ware looked for in the trade's window is.
pub(super) enum Found {
    /// on show, there
    At([f64; 2]),
    /// not on show yet: the list was turned on
    Scrolled,
    /// on show, the list still turning: looked at again in a moment
    Passing,
    /// nowhere in the list
    Nowhere,
}

/// Looks for the trader's `item` among the cells of its side of the window, scrolling down the list to it (the game makes no more than
/// 112 cells at once: of 119 wares the last seven have none until the list is turned). `nth`: its place in the trader's pack and how
/// many wares that holds, which tell the cell where the cells do not say what they hold.
pub(super) fn find(player: &mut Player, screen: &Screen, window: &Node, item: &str, nth: (usize, usize)) -> Result<Found, BridgeError> {
    let Some(list) = window.named("TraderInventory") else { return Ok(Found::Nowhere) };
    let cells: Vec<&Node> = list.walk().into_iter().filter(|n| n.name == "CellRoot").collect();
    let held = player.bridge.cells_held()?;
    let told = cells.iter().any(|c| held.get(&c.id).is_some_and(|h| !h.item.is_empty()));
    let cell = match told {
        true => cells.iter().find(|c| held.get(&c.id).is_some_and(|h| guid(&h.item) == guid(item))),
        false => cells.get(nth.0).filter(|_| cells.len() == nth.1),
    };
    let [x, y, w, h] = list.rect.unwrap_or([0.0, 0.0, f64::MAX, f64::MAX]);
    let at = cell.and_then(|c| c.centre());
    if let Some(at) = at.filter(|at| at[1] >= y && at[1] <= y + h) {
        // (The list turns on for a moment after the wheel: pressed on as it was seen in passing, the row under the mouse was another, and an onyx and a silver plate
        // were bought of Volo for the potions and the food meant, 2026-12-28.)
        let stands = player.trade.offer.turns == 0 || player.trade.offer.came_by.is_some_and(|before| before == at);
        player.trade.offer.came_by = Some(at);
        return Ok(if stands { Found::At(at) } else { Found::Passing });
    }
    if player.trade.offer.turns >= TURNS_MOST {
        return Ok(Found::Nowhere);
    }
    player.trade.offer.turns += 1;
    turn(player, screen, [x + w / 2.0, y + h / 2.0], if at.is_some_and(|at| at[1] < y) { TURN } else { -TURN })?;
    Ok(Found::Scrolled)
}

/// How many of the window's dots, which the mouse is read in, make one of the UI's. (The window was taken to be 2560 dots wide whatever the graphics settings
/// said: at 1920 every ware was clicked a third too far to the right and none was bought, from trader to trader, 2026-12-23.)
pub(super) fn scale(player: &Player, screen: &Screen) -> Result<f64, BridgeError> {
    let window = player.bridge.sdl_window()?.map(|[width, _]| width).filter(|width| *width > 0.0);
    let canvas = screen.named("CanvasRoot").and_then(|c| c.rect).map(|r| r[2]);
    Ok(dots(window, canvas))
}

/// The dots of a window `window` wide to one of a UI `canvas` wide (as many as the UI has where either is not told).
fn dots(window: Option<f64>, canvas: Option<f64>) -> f64 {
    window.zip(canvas.filter(|width| *width > 0.0)).map_or(1.0, |(window, canvas)| window / canvas)
}

/// Double-clicks each of the `spots` of the UI, one after another (the game reads the mouse in the screen's measure, whatever
/// width it draws itself at).
fn double_click(player: &Player, screen: &Screen, spots: &[[f64; 2]]) -> Result<(), BridgeError> {
    let scale = scale(player, screen)?;
    let clicks: Vec<Value> = spots.iter().map(|[x, y]| json!({ "double_click": [(x * scale).round() as i64, (y * scale).round() as i64] })).collect();
    player.bridge.input(&Value::from(clicks)).map(|_| ())
}

/// Takes the first thing in the party's offer that was not put up for sale (or is no common thing) back out of it, by a
/// double-click on it there (`held`: what the cells on show hold). The step, or None when the offer holds nothing but what was
/// put up for sale. A sale that has had [`TAKEN_BACK_MOST`] things taken back is left, its offer with it.
pub(super) fn take_back(player: &mut Player, screen: &Screen, window: &Node, held: &HashMap<i64, Held>) -> Result<Option<Step>, BridgeError> {
    let Some(offer) = window.named("PlayerBarterOffer") else { return Ok(None) };
    for cell in offer.walk().into_iter().filter(|n| n.name == "CellRoot") {
        let Some(Held { item, rarity, .. }) = held.get(&cell.id).filter(|held| !held.item.is_empty()) else { continue };
        if player.trade.offer.vetted.contains(guid(item)) {
            continue;
        }
        if (rarity == "Common" || player.pack.market.contains(guid(item))) && (player.trade.selling.contains(guid(item)) || of_a_stack(player, item)?) {
            player.trade.offer.vetted.insert(guid(item).to_string());
            continue;
        }
        player.trade.offer.taken_back += 1;
        let Some(at) = cell.centre().filter(|_| player.trade.offer.taken_back <= TAKEN_BACK_MOST) else {
            leave(player, &format!("{item} lies in the offer and was not put up for sale"));
            return Ok(Some(Step::Acted("an offer taken back".into())));
        };
        log_info!(LOG, "{item} lies in the offer and was not put up for sale: taken back out of it");
        double_click(player, screen, &[at])?;
        player.trade.offer.settled = Some(Instant::now());
        // (Offered no more after it: the offer is balanced again as it stands once the thing is out.)
        player.trade.stage = Stage::Offering(MOST_SALE);
        return Ok(Some(Step::Acted("took a thing back out of the offer".into())));
    }
    Ok(None)
}

/// Double-clicks the next things to be sold into the party's offer; with all in it (or enough), balances the offer.
pub(super) fn offer(player: &mut Player, screen: &Screen, window: &Node, offered: usize) -> Result<Option<Step>, BridgeError> {
    let Some(list) = window.named("PlayerInventory") else {
        leave(player, "no pack of the party's is shown");
        return Ok(Some(Step::Waited("nothing to sell from".into())));
    };
    // (What the trader can pay is on its window: the sale is no more than that. What goes over is given away, not paid.)
    // (A gift is paid for with nothing, and goes to a worth of its own.)
    let purse = if player.trade.gift { Some(super::gift::ENOUGH) } else { shown_gold(window, "TraderGold") };
    let on_offer = shown_gold(window, "PlayerOfferGold").unwrap_or(0);
    if offered == 0 && on_offer == 0 && !player.trade.gift {
        if let Some(purse) = purse.filter(|p| *p < LEAST_PURSE) {
            // (On a round of the shops its wares are looked at all the same.)
            if player.trade.tour.is_some() {
                log_info!(LOG, "the trader has {purse} gold to pay with: nothing is sold there");
                player.trade.selling.clear();
                player.trade.stage = Stage::Picking;
                return Ok(Some(Step::Waited("no gold to sell for: the wares are looked at".into())));
            }
            leave(player, &format!("the trader has {purse} gold to pay with"));
            return Ok(Some(Step::Waited("no gold to sell for".into())));
        }
    }
    let cells: Vec<&Node> = list.walk().into_iter().filter(|n| n.name == "CellRoot").collect();
    let held = player.bridge.cells_held()?;
    let holds = |cell: &Node| held.get(&cell.id).filter(|held| !held.item.is_empty());
    // (The things clicked last are seen out of their cells before anything else is clicked.)
    if let Some((clicked, at)) = player.trade.offer.clicked.clone() {
        let still = clicked.iter().filter(|item| cells.iter().any(|c| holds(c).is_some_and(|held| held.item == **item))).count();
        if still > 0 && at.elapsed() < LEAVES_WITHIN + EACH_TAKES * clicked.len().saturating_sub(1) as u32 {
            return Ok(Some(Step::Waited("the offer is counted".into())));
        }
        player.trade.offer.clicked = None;
        player.trade.offer.settled = Some(Instant::now());
        // (A click that did not land: the thing stays where it is, and is not counted as offered.)
        player.trade.stage = Stage::Offering(offered.saturating_sub(still));
        return Ok(Some(Step::Waited("the offer is counted".into())));
    }
    if player.trade.offer.settled.is_some_and(|t| t.elapsed() < OFFER_LAG) {
        return Ok(Some(Step::Waited("the offer is counted".into())));
    }
    // (Whatever landed in the offer that was not put there is taken back out before anything more goes in.)
    if let Some(step) = take_back(player, screen, window, &held)? {
        return Ok(Some(step));
    }
    // (A trader that gives nothing for what is offered is left at once: twenty-one things worth 592 gold were laid before Derryth Bonecloak one handful after another, the offer worth 0
    // to her all the while, and the sale waited for, 33 s in all, 2026-12-25.)
    if offered > 0 && on_offer == 0 && !player.trade.gift {
        if player.trade.offer.naught.get_or_insert_with(Instant::now).elapsed() >= WORTHLESS {
            leave(player, "the trader gives nothing for what is offered");
            return Ok(Some(Step::Waited("nothing is paid here".into())));
        }
    } else {
        player.trade.offer.naught = None;
    }
    let full = purse.is_some_and(|p| on_offer >= p);
    let bounds = list.rect.unwrap_or([0.0, 0.0, f64::MAX, f64::MAX]);
    let shown = |[x, y]: &[f64; 2]| *x >= bounds[0] && *x <= bounds[0] + bounds[2] && *y >= bounds[1] && *y <= bounds[1] + bounds[3];
    if offered < MOST_SALE && !full {
        // (Only the common: a magic thing is worth more to the party than its price.)
        let (trade, market) = (&player.trade, &player.pack.market);
        let plain = |held: &Held| held.rarity == "Common" || market.contains(guid(&held.item));
        let ours = |held: &&Held| trade.selling.contains(guid(&held.item)) && !trade.offer.tried.contains(guid(&held.item)) && plain(held) && held.equipped == "NotEquipped";
        let (spots, things): (Vec<[f64; 2]>, Vec<&Held>) = cells.iter().filter_map(|c| Some((c.centre().filter(&shown)?, holds(c).filter(ours)?))).unzip();
        let chosen = handful(&things, MOST_SALE - offered, purse.map(|p| p - on_offer));
        if !chosen.is_empty() {
            let items: Vec<String> = chosen.iter().map(|&i| things[i].item.clone()).collect();
            double_click(player, screen, &chosen.iter().map(|&i| spots[i]).collect::<Vec<_>>())?;
            player.trade.stage = Stage::Offering(offered + items.len());
            player.trade.offer.tried.extend(items.iter().map(|item| guid(item).to_string()));
            let step = Step::Acted(format!("put {} things up for sale", items.len()));
            player.trade.offer.clicked = Some((items, Instant::now()));
            return Ok(Some(step));
        }
        // (What was picked up last lies at the pack's end, below the window's edge once the pack holds more than a hundred things: of 31
        // things worth 2,064 gold a trader was walked to for, the three in view were sold, for 21, 2026-12-16.)
        if player.trade.offer.turns < TURNS_MOST {
            let beyond = cells.iter().filter(|c| holds(c).is_some_and(|held| ours(&held))).find_map(|c| c.centre().filter(|at| !shown(at)));
            if let Some([_, y]) = beyond {
                player.trade.offer.turns += 1;
                player.trade.offer.settled = Some(Instant::now());
                turn(player, screen, [bounds[0] + bounds[2] / 2.0, bounds[1] + bounds[3] / 2.0], if y > bounds[1] { -TURN } else { TURN })?;
                return Ok(Some(Step::Acted("scrolling the pack to what is for sale".into())));
            }
        }
    }
    let button = |name: &str| window.walk().into_iter().find(|n| n.name == name && n.is_button());
    if offered > 0 && player.trade.gift {
        log_info!(LOG, "{} things offered as a gift, worth {on_offer} gold", offered.min(MOST_SALE));
        player.trade.stage = Stage::SaleBalanced(Instant::now());
        return Ok(Some(Step::Acted("offering a gift".into())));
    }
    if offered > 0 && click(player, button("BalanceBtn"))? {
        log_info!(LOG, "{} things offered for sale, worth {on_offer} gold to a trader with {} gold: balancing the offer with the trader's gold", offered.min(MOST_SALE), purse.unwrap_or(-1));
        player.trade.stage = Stage::SaleBalanced(Instant::now());
        return Ok(Some(Step::Acted("balancing the offer".into())));
    }
    leave(player, "nothing of the party's could be offered");
    Ok(Some(Step::Waited("nothing to sell".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cell's thing: how many of it, and what it is worth.
    fn thing(count: i64, price: i64) -> Held {
        Held { count, price, ..Held::default() }
    }

    #[test]
    fn a_ware_is_clicked_where_it_is_whatever_the_window_s_width() {
        assert_eq!(dots(Some(1920.0), Some(1920.0)), 1.0);
        assert_eq!(dots(Some(2560.0), Some(1920.0)), 2560.0 / 1920.0);
        assert_eq!((dots(None, Some(1920.0)), dots(Some(1920.0), None), dots(Some(1920.0), Some(0.0))), (1.0, 1.0, 1.0));
    }

    #[test]
    fn a_handful_is_clicked_from_the_last_to_the_first() {
        let all: Vec<Held> = vec![thing(1, 10), thing(3, 90), thing(1, 20), thing(1, 30), thing(1, 5)];
        let cells: Vec<&Held> = all.iter().collect();
        assert_eq!(handful(&cells, 24, None), [4, 3, 2, 0], "the stack is left for later");
        assert_eq!(handful(&cells, 2, None), [2, 0], "no more than there is room for");
        assert_eq!(handful(&cells, 24, Some(25)), [2, 0], "no more than the trader pays for");
        assert_eq!(handful(&cells[1..2], 24, Some(500)), [0], "a stack alone");
        assert!(handful(&cells, 0, None).is_empty());
        let many: Vec<Held> = (0..9).map(|_| thing(1, 1)).collect();
        assert_eq!(handful(&many.iter().collect::<Vec<_>>(), 24, None).len(), HANDFUL);
    }
}
