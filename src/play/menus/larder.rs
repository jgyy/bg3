//! What a night's rest is paid with, picked by hand while the achievement "Bottoms Up" is not had: a long rest on nothing but alcohol, forty supplies'
//! worth of it.
//!
//! The game's own pick (Auto-Select) takes the drinks with the rest: of some thirty supplies' worth of wine and spirits it left twelve, 2026-12-25, and forty
//! were never to come together so. So the drinks are left standing while the food feeds a night without them, and the night they make forty is slept on them
//! alone. Each cell of the window tells its item to the bridge; a click on a cell adds what it holds, and the window's own count ("12/40") says what is had.
//! Whatever does not go as it should (a count that does not rise, a window nobody can read) leaves the night to the game's own pick, as before.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::bridge::ui::{Node, Screen};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::steam::earned::BOTTOMS_UP;
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.menus");

/// The window a night's supplies are chosen in, and the list of them in it.
const WINDOW: (&str, &str) = ("MakeCamp", "SuppliesView");
/// The tag of the drinks the story counts for the hangover (GLO_Camp.txt, `QRY_Camp_LongRest_UsedNonAlcohol`).
const ALCOHOL: &str = "ALCOHOL_b8496c62-4ecb-45de-860c-ae3aab0ed7da";
/// How long a click on a cell is given to show in the count.
const COUNTED: Duration = Duration::from_millis(900);
/// How many clicks the count may leave unanswered before the night is left to the game's own pick.
const UNANSWERED: u32 = 2;
/// How long the picking may take altogether.
const AT_MOST: Duration = Duration::from_secs(25);

/// The picking under way.
#[derive(Debug, Default)]
pub(crate) struct Larder {
    /// since when the window is up
    since: Option<Instant>,
    /// the cells clicked
    clicked: Vec<i64>,
    /// the last click: when, and what the count said before it
    last: Option<(Instant, i64)>,
    /// how many clicks changed nothing
    unanswered: u32,
    /// whether this night is left to the game's own pick
    left: bool,
    /// what each item feeds, and whether it is a drink
    fare: HashMap<String, (i64, bool)>,
}

/// One cell of the window: its element, where it is, what all it holds feeds, and whether that is drink.
#[derive(Debug, Clone, PartialEq)]
struct Cell {
    /// the cell's element
    id: i64,
    /// its middle on the screen
    at: [f64; 2],
    /// what the whole of it feeds
    feeds: i64,
    /// whether it is alcohol
    drink: bool,
}

/// What the window says is picked, and what the night takes: "12/40".
fn count(window: &Node) -> Option<(i64, i64)> {
    window.texts().into_iter().find_map(|t| t.split_once('/').and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?))))
}

/// The cells a night taking `need` is paid with: the drinks alone where they are enough, else what is no drink where that is; None where neither is.
fn paid_with(cells: &[Cell], need: i64) -> Option<bool> {
    let of = |drink: bool| cells.iter().filter(|c| c.drink == drink).map(|c| c.feeds).sum::<i64>();
    [true, false].into_iter().find(|drink| of(*drink) >= need)
}

/// The next cell to click where `left` is still to be picked: the least one that is enough by itself, else the greatest.
fn next<'a>(cells: &'a [Cell], drink: bool, clicked: &[i64], left: i64) -> Option<&'a Cell> {
    let open = || cells.iter().filter(|c| c.drink == drink && c.feeds > 0 && !clicked.contains(&c.id));
    open().filter(|c| c.feeds >= left).min_by_key(|c| c.feeds).or_else(|| open().max_by_key(|c| c.feeds))
}

/// The window's cells with what they hold.
fn cells(player: &mut Player, window: &Node) -> Result<Vec<Cell>, BridgeError> {
    let held = player.bridge.supplies_held()?;
    let shown: Vec<(i64, [f64; 2], String, i64)> = window
        .named(WINDOW.1)
        .map(Node::walk)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|n| held.get(&n.id).filter(|h| !h.item.is_empty()).and_then(|h| Some((n.id, n.centre()?, h.item.clone(), h.count.max(1)))))
        .collect();
    let new: Vec<&String> = shown.iter().map(|(_, _, item, _)| item).filter(|item| !player.larder.fare.contains_key(*item)).collect();
    let asks: Vec<Value> = new.iter().flat_map(|i| [json!({ "query": "ItemGetSupplyValue", "args": [i, null] }), json!({ "query": "IsTagged", "args": [i, ALCOHOL, null] })]).collect();
    let answers = player.bridge.batch(&asks)?;
    let int = |k: usize, at: &str| answers.get(k).and_then(|a| a.pointer(at)).and_then(Value::as_i64).unwrap_or(0);
    let told: Vec<(String, (i64, bool))> = new.iter().enumerate().map(|(i, item)| ((*item).clone(), (int(2 * i, "/args/1"), int(2 * i + 1, "/args/2") == 1))).collect();
    let fare = &mut player.larder.fare;
    fare.extend(told);
    Ok(shown.into_iter().map(|(id, at, item, n)| fare.get(&item).copied().map_or(Cell { id, at, feeds: 0, drink: false }, |(one, drink)| Cell { id, at, feeds: one * n, drink })).collect())
}

/// Picks the night's supplies one click at a time; None where the window is not up, the night is paid, or it is left to the game's own pick.
pub(crate) fn step(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    let Some(window) = screen.widget(WINDOW.0) else {
        if player.larder.since.is_some() {
            player.larder = Larder::default();
        }
        return Ok(None);
    };
    if player.larder.left || player.story.upkeep.sparing || player.steam.had(BOTTOMS_UP) {
        return Ok(None);
    }
    let Some((had, need)) = count(window).filter(|(had, need)| had < need) else { return Ok(None) };
    let since = *player.larder.since.get_or_insert_with(Instant::now);
    if let Some((at, before)) = player.larder.last {
        if had == before && at.elapsed() < COUNTED {
            return Ok(Some(Step::Waited("a supply picked is to be counted".into())));
        }
        player.larder.last = None;
        player.larder.unanswered += u32::from(had == before);
    }
    let cells = cells(player, window)?;
    let larder = &player.larder;
    let drink = paid_with(&cells, need);
    let pick = drink.and_then(|drink| next(&cells, drink, &larder.clicked, need - had).cloned());
    let Some(pick) = pick.filter(|_| larder.unanswered < UNANSWERED && since.elapsed() < AT_MOST) else {
        let of = |drink: bool| cells.iter().filter(|c| c.drink == drink).map(|c| c.feeds).sum::<i64>();
        log_info!(LOG, "the night's supplies are left to the game's own pick ({had} of {need} picked by hand; {} in food and {} in drink on show)", of(false), of(true));
        player.larder.left = true;
        return Ok(None);
    };
    if larder.clicked.is_empty() {
        let drinks: i64 = cells.iter().filter(|c| c.drink).map(|c| c.feeds).sum();
        log_info!(LOG, "the night is slept on {} ({drinks} supplies' worth of drink held, for the achievement \"{BOTTOMS_UP}\")", if pick.drink { "drink alone" } else { "food, the drinks kept" });
    }
    let scale = crate::play::trade::screen_scale(player, screen)?;
    let [x, y] = pick.at.map(|v| (v * scale).round() as i64);
    player.bridge.input(&json!([{ "move": [x - 4, y - 4] }, { "wait": 2 }, { "move": [x, y] }, { "wait": 2 }, { "click": [x, y] }]))?;
    player.larder.clicked.push(pick.id);
    player.larder.last = Some((Instant::now(), had));
    Ok(Some(Step::Acted(format!("picked {} supplies for the night", pick.feeds))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cell of these supplies.
    fn cell(id: i64, feeds: i64, drink: bool) -> Cell {
        Cell { id, at: [0.0; 2], feeds, drink }
    }

    #[test]
    fn the_drinks_are_kept_till_they_make_a_night() {
        let food = [cell(1, 28, false), cell(2, 20, false), cell(3, 12, true)];
        assert_eq!(paid_with(&food, 40), Some(false));
        assert_eq!(paid_with(&[cell(1, 28, false), cell(3, 42, true)], 40), Some(true), "forty of drink: the night it is slept on");
        assert_eq!(paid_with(&[cell(1, 28, false), cell(3, 12, true)], 40), None, "neither feeds a night alone: the game picks");
    }

    #[test]
    fn the_least_cell_that_is_enough_is_picked_last() {
        let food = [cell(1, 28, false), cell(2, 20, false), cell(3, 12, false), cell(4, 50, true)];
        assert_eq!(next(&food, false, &[], 40).map(|c| c.id), Some(1));
        assert_eq!(next(&food, false, &[1], 12).map(|c| c.id), Some(3));
        assert_eq!(next(&food, true, &[], 40).map(|c| c.id), Some(4));
        assert_eq!(next(&food, true, &[4], 1), None);
    }
}
