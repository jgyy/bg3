//! The sale's side of a trade's window: the party's things put into its offer one at a time, each seen to have left the
//! pack before the next is clicked, and whatever landed in the offer unasked taken back out of it.
//!
//! A double-click lands on whatever lies under it when the game comes to it, and the pack's cells move up as a thing
//! leaves them. Clicked a fixed 350 ms apart, a click now and then came before the last thing had left and landed on its
//! neighbour: a book, a key, once the Spear of Night. The offer was then taken back whole and the trader left: every sale
//! of 2026-12-15 ended so ("no trade: ... lies in the offer and was not put up for sale"), half a minute at a trader's
//! window for nothing, and again at the next trader. So the thing clicked is watched until its cell no longer holds it,
//! the cells are given a moment to settle, and a thing found in the offer that was not put there is double-clicked back
//! out of it, where a player takes it back.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{click, leave, shown_gold, Stage, LEAST_PURSE, LOG, MOST_SALE, OFFER_LAG, SCREEN_WIDTH};
use crate::bridge::osi::guid;
use crate::bridge::ui::{Node, Screen};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{Player, Step};

/// How long a thing clicked is given to leave its cell before the click is taken not to have landed.
const LEAVES_WITHIN: Duration = Duration::from_secs(2);
/// How many things that were not for sale are taken back out of one sale's offer before the sale is left.
const TAKEN_BACK_MOST: u32 = 6;

/// A thing of the pack double-clicked into the offer, until it is seen to have left its cell.
#[derive(Debug, Clone)]
struct Clicked {
    /// the cell it lay in
    cell: i64,
    /// the thing (as the cell named it)
    item: String,
    /// when it was clicked
    at: Instant,
}

/// What a sale under way remembers of its offer.
#[derive(Debug, Clone, Default)]
pub(super) struct Offer {
    /// the cells of the party's pack already looked at
    looked: BTreeSet<i64>,
    /// the thing clicked last, until it is seen to have left its cell
    clicked: Option<Clicked>,
    /// when the cells last changed under a click: they are given a moment to settle
    settled: Option<Instant>,
    /// the cells of the offer seen to hold what was put up for sale
    vetted: BTreeSet<i64>,
    /// how many things not for sale were taken back out of the offer
    taken_back: u32,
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

/// The item a cell holds, as its data names it ("" where it holds none).
fn item_in(player: &Player, cell: i64) -> Result<String, BridgeError> {
    Ok(player.bridge.ui_data(cell)?.value("EntityUUID").and_then(Value::as_str).unwrap_or_default().to_string())
}

/// Double-clicks the spot `at` of the UI (the game reads the mouse in the screen's measure, whatever width it draws itself at).
fn double_click(player: &Player, screen: &Screen, [x, y]: [f64; 2]) -> Result<(), BridgeError> {
    let scale = screen.named("CanvasRoot").and_then(|c| c.rect).map_or(1.0, |r| SCREEN_WIDTH / r[2].max(1.0));
    player.bridge.input(&json!([{ "double_click": [(x * scale).round() as i64, (y * scale).round() as i64] }])).map(|_| ())
}

/// Takes the first thing in the party's offer that was not put up for sale (or is no common thing) back out of it, by a
/// double-click on it there; with `all`, every cell of the offer is asked what it holds (before the barter), else only
/// those not asked yet. The step, or None when the offer holds nothing but what was put up for sale. A sale that has had
/// [`TAKEN_BACK_MOST`] things taken back is left, its offer with it.
pub(super) fn take_back(player: &mut Player, screen: &Screen, window: &Node, all: bool) -> Result<Option<Step>, BridgeError> {
    let Some(offer) = window.named("PlayerBarterOffer") else { return Ok(None) };
    for cell in offer.walk().into_iter().filter(|n| n.name == "CellRoot") {
        if !all && player.trade.offer.vetted.contains(&cell.id) {
            continue;
        }
        let data = player.bridge.ui_data(cell.id)?;
        let text = |name: &str| data.value(name).and_then(Value::as_str).unwrap_or_default().to_string();
        let item = text("EntityUUID");
        if item.is_empty() {
            continue;
        }
        if text("Rarity") == "Common" && (player.trade.selling.contains(guid(&item)) || of_a_stack(player, &item)?) {
            player.trade.offer.vetted.insert(cell.id);
            continue;
        }
        player.trade.offer.vetted.remove(&cell.id);
        player.trade.offer.taken_back += 1;
        let Some(at) = cell.centre().filter(|_| player.trade.offer.taken_back <= TAKEN_BACK_MOST) else {
            leave(player, &format!("{item} lies in the offer and was not put up for sale"));
            return Ok(Some(Step::Acted("an offer taken back".into())));
        };
        log_info!(LOG, "{item} lies in the offer and was not put up for sale: taken back out of it");
        double_click(player, screen, at)?;
        player.trade.offer.settled = Some(Instant::now());
        // (Offered no more after it: the offer is balanced again as it stands once the thing is out.)
        player.trade.stage = Stage::Offering(MOST_SALE);
        return Ok(Some(Step::Acted("took a thing back out of the offer".into())));
    }
    Ok(None)
}

/// Double-clicks the next thing to be sold into the party's offer; with all in it (or enough), balances the offer.
pub(super) fn offer(player: &mut Player, screen: &Screen, window: &Node, offered: usize) -> Result<Option<Step>, BridgeError> {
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
    let cells: Vec<&Node> = list.walk().into_iter().filter(|n| n.name == "CellRoot").collect();
    // (The thing clicked last is seen out of its cell before anything else is clicked.)
    if let Some(clicked) = player.trade.offer.clicked.clone() {
        let place = cells.iter().position(|c| c.id == clicked.cell);
        let still = place.is_some() && item_in(player, clicked.cell)? == clicked.item;
        if still && clicked.at.elapsed() < LEAVES_WITHIN {
            return Ok(Some(Step::Waited("the offer is counted".into())));
        }
        player.trade.offer.clicked = None;
        player.trade.offer.settled = Some(Instant::now());
        match place {
            // (The click did not land: the thing stays where it is, and is not counted as offered.)
            Some(_) if still => player.trade.stage = Stage::Offering(offered.saturating_sub(1)),
            // (The cell stays and holds another thing now: it and those after it have moved up, and are looked at again.)
            Some(place) => cells[place..].iter().for_each(|c| {
                player.trade.offer.looked.remove(&c.id);
            }),
            None => {}
        }
        return Ok(Some(Step::Waited("the offer is counted".into())));
    }
    if player.trade.offer.settled.is_some_and(|t| t.elapsed() < OFFER_LAG) {
        return Ok(Some(Step::Waited("the offer is counted".into())));
    }
    // (Whatever landed in the offer that was not put there is taken back out before anything more goes in.)
    if let Some(step) = take_back(player, screen, window, false)? {
        return Ok(Some(step));
    }
    let full = purse.is_some_and(|p| on_offer >= p);
    let bounds = list.rect.unwrap_or([0.0, 0.0, f64::MAX, f64::MAX]);
    let shown = |c: &&&Node| c.centre().is_some_and(|[x, y]| x >= bounds[0] && x <= bounds[0] + bounds[2] && y >= bounds[1] && y <= bounds[1] + bounds[3]);
    if offered < MOST_SALE && !full {
        for cell in cells.iter().filter(shown) {
            if !player.trade.offer.looked.insert(cell.id) {
                continue;
            }
            let data = player.bridge.ui_data(cell.id)?;
            let text = |name: &str| data.value(name).and_then(Value::as_str).unwrap_or_default().to_string();
            let item = text("EntityUUID");
            // (Only the common: a magic thing is worth more to the party than its price.)
            if !player.trade.selling.contains(guid(&item)) || text("Rarity") != "Common" || text("Equipped") != "NotEquipped" {
                continue;
            }
            let Some(at) = cell.centre() else { continue };
            double_click(player, screen, at)?;
            player.trade.stage = Stage::Offering(offered + 1);
            player.trade.offer.clicked = Some(Clicked { cell: cell.id, item, at: Instant::now() });
            return Ok(Some(Step::Acted("put a thing up for sale".into())));
        }
    }
    let button = |name: &str| window.walk().into_iter().find(|n| n.name == name && n.is_button());
    if offered > 0 && click(player, button("BalanceBtn"))? {
        log_info!(LOG, "{} things offered for sale, worth {on_offer} gold to a trader with {} gold: balancing the offer with the trader's gold", offered.min(MOST_SALE), purse.unwrap_or(-1));
        player.trade.stage = Stage::SaleBalanced(Instant::now());
        return Ok(Some(Step::Acted("balancing the offer".into())));
    }
    leave(player, "nothing of the party's could be offered");
    Ok(Some(Step::Waited("nothing to sell".into())))
}
