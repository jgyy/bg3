//! A trader's wares: what each is to the party, which of them to buy, and what a price on the trade's window comes to.

use serde_json::{json, Value};

use super::{kit, Want};
use crate::bridge::osi::guid;
use crate::bridge::ui::Node;
use crate::bridge::BridgeError;
use crate::play::Player;

/// How many camp supplies a ware is worth at least to be bought for them (a meal, a loaf, a supply pack; not an apple). The
/// party buys food where no pack is sold: a camp with nothing to eat rests by halves.
const WORTH: i64 = 5;
/// The most a ware may cost for what it is worth (a trader who dislikes the party asks about twice the worth; one in the
/// Emerald Grove asked 40 gold for a healing potion worth 10, and at a ceiling of three times the party went there by the
/// map from the Risen Road, bought nothing, and walked half a kilometre back).
const DEAREST: i64 = 5;

/// One of a trader's wares.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Ware {
    /// how many camp supplies one is
    pub(super) supply: i64,
    /// what one is worth, in gold
    pub(super) worth: i64,
    /// whether it is a healing potion
    pub(super) potion: bool,
    /// which of a fight's kit it is, by its place in that list
    pub(super) kit: Option<usize>,
    /// how many lie in its stack
    pub(super) stack: i64,
    /// which of the tools it is ([`kit::tool`])
    pub(super) tool: Option<usize>,
    /// which of the puzzle's weapons it is ([`kit::arm`]): a warhammer, a battleaxe
    pub(super) arm: Option<usize>,
}

/// The place among the wares of the one to buy for the camp (the most supplies for its worth), and its worth.
pub(super) fn choose(wares: &[Ware]) -> Option<(usize, i64)> {
    wares.iter().enumerate().filter(|(_, w)| w.supply >= WORTH && w.worth > 0).max_by(|a, b| (a.1.supply * b.1.worth).cmp(&(b.1.supply * a.1.worth)).then(b.0.cmp(&a.0))).map(|(i, w)| (i, w.worth))
}

/// The place of the ware to buy for `want`, and its worth.
pub(super) fn choose_for(want: Want, wares: &[Ware], held: &kit::Held) -> Option<(usize, i64)> {
    match want {
        Want::Supplies => choose(wares),
        Want::Potions => kit::choose_potion(wares),
        Want::Kit => held.choose(wares),
        Want::Gear => None,
        Want::Tools => kit::choose_tool(held, wares),
        Want::Arms => kit::choose_arm(held, wares),
    }
}

/// Whether a price is one a ware of this worth may cost, with up to `stack` pieces of it in the offer.
pub(super) fn fair(price: i64, worth: i64, stack: i64) -> bool {
    10 * price >= 9 * worth && price <= DEAREST * worth * stack.max(1)
}

/// A sum of gold the trade's window shows under the name of a widget (the thousands set off by a comma: "1,065").
pub(super) fn shown_gold(window: &Node, name: &str) -> Option<i64> {
    window.named(name)?.texts().iter().find_map(|t| t.replace(',', "").trim().parse::<i64>().ok())
}

/// The gold an offer comes to: the first number among its texts.
pub(super) fn price(offer: &Node) -> Option<i64> {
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
pub(super) fn wares(player: &Player, trader: &str) -> Result<(Vec<String>, Vec<Ware>), BridgeError> {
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
            out.push(Ware {
                supply: int(1),
                worth: a_piece(int(2), count, total),
                potion,
                kit: kit::place(template),
                stack: count.max(total).max(1),
                tool: kit::tool(template),
                arm: kit::arm(template),
            });
        }
    }
    Ok((names, out))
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
    fn the_ware_bought_is_the_one_with_the_most_supplies_for_its_worth() {
        let gold = Ware { supply: 0, worth: 1, potion: false, kit: None, stack: 1, tool: None, arm: None };
        let potion = Ware { supply: 0, worth: 10, potion: true, kit: None, stack: 1, tool: None, arm: None };
        let pack = Ware { supply: 40, worth: 40, potion: false, kit: None, stack: 1, tool: None, arm: None };
        let feast = Ware { supply: 30, worth: 90, potion: false, kit: None, stack: 1, tool: None, arm: None };
        let apple = Ware { supply: 2, worth: 1, potion: false, kit: None, stack: 1, tool: None, arm: None };
        assert_eq!(choose(&[gold, potion, pack]), Some((2, 40)));
        assert_eq!(choose(&[feast, apple, potion, pack, pack]), Some((3, 40)), "the first of two alike");
        assert_eq!(choose(&[gold, potion, apple]), None, "nothing worth the walk");
        let scones = Ware { supply: 10, worth: 10, potion: false, kit: None, stack: 1, tool: None, arm: None };
        let grilled = Ware { supply: 8, worth: 8, potion: false, kit: None, stack: 1, tool: None, arm: None };
        assert_eq!(choose(&[gold, apple, grilled, scones]), Some((2, 8)), "food, where no pack is sold: the first of two as good a buy");
        assert_eq!(choose(&[grilled, Ware { supply: 10, worth: 8, potion: false, kit: None, stack: 1, tool: None, arm: None }]), Some((1, 8)), "the one with more for the gold");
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
