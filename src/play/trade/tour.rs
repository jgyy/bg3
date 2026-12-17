//! A round of a city's shops before a hard stretch of the story: healing potions, gear better than what is worn, what a fight
//! takes from the packs, and food, as long as the purse holds out.
//!
//! The party came to the last act's end with 9,694 gold and not one healing potion: a trader was bought from only where one stood
//! by the way, and nothing to wear was ever bought. An objective of its own ([`Goal::Shop`](super::story::walkthrough::Goal)) sends
//! it round now, the nearest shop first; each is bought from until it holds nothing more that the party wants and can pay.

use std::collections::BTreeSet;
use std::time::Instant;

use serde_json::{json, Value};

use super::{choose, kit, supplies, Stage, Want, Ware, FILL, LOG};
use crate::bridge::osi::{flat_distance, guid, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::gear::market;
use crate::play::story::{self, loot, waypoint};
use crate::play::{Player, Step};

/// The shops of the Lower City that sell what the party fights with, wears and drinks.
pub(super) const SHOPS: [&str; 11] = [
    // (The Stormshore Tabernacle: healing potions and elixirs.)
    "S_LOW_TempleGuardian_32ec6ad3-c085-4fc5-943b-e2e3a05d9f2b",
    // (Dammon's forge.)
    "S_DEN_Weaponsmith_e2ad06ec-8034-479a-9f69-b86faea6dc79",
    "S_LOW_SteepsTrader_Armor_dc7d1866-a206-4029-81a4-ad18ffbcf3ea",
    "S_LOW_SteepsTrader_Weapons_3c4ebba4-d2ba-4f07-98ed-bc523845ce3b",
    "S_LOW_SteepsTrader_Consumables_99f983a5-e869-4712-b9db-b12272e53cc6",
    // (Sorcerous Sundries: scrolls.)
    "S_LOW_SteepsTrader_BooksAndScrolls_70a074ae-db79-4f1a-9b12-62a380adbd18",
    "S_GLO_Derryth_2b537d2a-14c8-43b3-ab71-d537c925a2a7",
    "S_LOW_DevilsFee_Helsik_299a1c00-ff53-415e-ad8e-9bcbbae55597",
    "S_LOW_Traders_JewelVendor_d68c344d-e491-4ca6-b88e-959e68445bb8",
    // (The Facemaker's Boutique.)
    "S_LOW_Figaro_3ff2b7ea-3de2-4bdc-a600-c973f290bc09",
    "S_LOW_FatherCarrion_b003409c-364f-4065-94bf-7436001d890e",
];
/// The least gold a round of the shops is begun, or gone on, with.
const PURSE: i64 = kit::KEPT_BACK + 300;
/// How many trades may go wrong at one shop before the party goes on to the next.
const BROKEN_MOST: u32 = 4;

/// A round of the shops.
#[derive(Debug, Clone, Default)]
pub(super) struct Tour {
    /// the objective it is made for
    name: &'static str,
    /// the shops still to be gone to
    left: Vec<&'static str>,
    /// the shop the party is at, or on its way to
    shop: Option<&'static str>,
    /// whether that shop is done with
    done: bool,
    /// how many trades went wrong there
    broken: u32,
    /// the ware picked last (its GUID)
    picked: Option<String>,
    /// the wares not picked again (by GUID): too dear, or not to be got into the offer
    refused: BTreeSet<String>,
    /// what was bought to wear or to fight with: for whom, and for which place
    dressed: BTreeSet<(String, i64)>,
    /// for whom, and for which place, the ware picked last is
    fits: Option<(String, i64)>,
}

/// Whether the party makes its round of the shops now.
pub(super) fn touring(player: &Player) -> bool {
    player.trade.tour.as_ref().is_some_and(|tour| player.story.current().is_some_and(|o| o.name == tour.name))
}

/// Goes on with the round of the shops made for the objective `name`: the step, or None once it is over.
pub(crate) fn order(player: &mut Player, host: &str, name: &'static str) -> Result<Option<Step>, BridgeError> {
    if player.trade.tour.as_ref().is_none_or(|tour| tour.name != name) {
        player.trade.tour = Some(Tour { name, left: SHOPS.to_vec(), ..Tour::default() });
        player.trade.stage = Stage::Idle;
    }
    if player.trade.stage != Stage::Idle {
        return Ok(Some(Step::Waited(format!("{name}: at the shops"))));
    }
    let purse = loot::gold(player, host)?;
    let (Some(here), Some(level)) = (player.bridge.position(host)?, player.bridge.region(host)?) else { return Ok(Some(Step::Waited(format!("{name}: nowhere yet")))) };
    let Some(mut tour) = player.trade.tour.take() else { return Ok(None) };
    if tour.done || tour.broken >= BROKEN_MOST {
        (tour.shop, tour.done, tour.broken) = (None, false, 0);
    }
    while let Some(purse) = Some(purse).filter(|gold| *gold >= PURSE) {
        let (shop, again) = match tour.shop {
            Some(shop) => (shop, true),
            None => match nearest(player, host, &level, here, &mut tour.left)? {
                Some(shop) => (shop, false),
                None => break,
            },
        };
        let place = match waypoint::reach(player, host, shop, true)? {
            waypoint::Reach::Nowhere => {
                log_info!(LOG, "{name}: no way leads to {shop}");
                tour.shop = None;
                continue;
            }
            waypoint::Reach::Travel(place) => Some(place),
            waypoint::Reach::Walk => None,
        };
        if !again {
            log_info!(LOG, "{name}: to {shop} with {purse} gold ({} shops after it)", tour.left.len());
        }
        tour.shop = Some(shop);
        player.trade.tour = Some(tour);
        player.trade.with = Some(shop.to_string());
        player.trade.place = place;
        player.trade.selling.clear();
        player.trade.left = None;
        player.trade.stage = Stage::Going(Instant::now());
        return Ok(Some(Step::Acted(format!("{name}: to a shop"))));
    }
    // (Kept in a save before it counts as done: a load after it would have the gold back, and the round behind it.)
    log_info!(LOG, "{name}: done, with {purse} gold left: saving the game (quicksave)");
    player.save()?;
    Ok(None)
}

/// Takes the shop nearest to `here` out of `left`: one whose keeper is there, alive, no enemy, trades, and stands on no ground kept off.
fn nearest(player: &mut Player, host: &str, level: &str, here: Pos, left: &mut Vec<&'static str>) -> Result<Option<&'static str>, BridgeError> {
    let at = player.bridge.positions(left)?;
    let mut open: Vec<(&'static str, Pos)> = left.iter().zip(at).filter_map(|(shop, at)| at.map(|at| (*shop, at))).collect();
    open.sort_by(|a, b| flat_distance(a.1, here).total_cmp(&flat_distance(b.1, here)));
    for (shop, at) in open {
        left.retain(|s| *s != shop);
        let asks = [json!({ "query": "CanTrade", "args": [shop, null] }), json!({ "query": "IsDead", "args": [shop, null] }), json!({ "query": "IsEnemy", "args": [host, shop, null] })];
        let answers = player.bridge.batch(&asks)?;
        let told = |i: usize, at: &str| answers.get(i).and_then(|a| a.pointer(at)).and_then(Value::as_i64);
        if told(0, "/args/1") == Some(1) && told(1, "/args/1") != Some(1) && told(2, "/args/2") != Some(1) && !story::explore::off_limits(player, level, at) {
            return Ok(Some(shop));
        }
        log_info!(LOG, "{shop} keeps no shop now");
    }
    Ok(None)
}

/// What to buy next of a shop's wares (`items`, and what each is): its place among them and its worth. What it is for is set with it
/// ([`Want`]). None, and the shop done with, when it holds nothing more the party wants.
pub(super) fn pick(player: &mut Player, host: &str, items: &[String], wares: &[Ware]) -> Result<Option<(usize, i64)>, BridgeError> {
    let Some(tour) = player.trade.tour.clone() else { return Ok(None) };
    let purse = loot::gold(player, host)?;
    // (What was refused once is worth nothing to anybody who chooses.)
    let open: Vec<Ware> = items.iter().zip(wares).map(|(item, w)| if tour.refused.contains(guid(item)) { Ware { worth: 0, ..*w } } else { *w }).collect();
    let mut fits = None;
    let mut choice = None;
    for want in [Want::Tools, Want::Potions, Want::Gear, Want::Kit, Want::Supplies] {
        choice = match want {
            Want::Tools => {
                kit::tools_count(player)?;
                kit::choose_tool(&player.trade.held, &open)
            }
            _ if purse < PURSE => None,
            Want::Potions if kit::potions(player)? < kit::potions_wanted(story::party(player)?.len(), purse) => kit::choose_potion(&open),
            Want::Potions => None,
            Want::Gear => {
                let offered: Vec<(&str, i64)> = items.iter().zip(&open).map(|(item, w)| (item.as_str(), w.worth)).collect();
                market::best(player, host, &offered, purse - kit::KEPT_BACK, &tour.dressed)?.map(|buy| {
                    fits = Some((buy.member, buy.slot));
                    (buy.ware, open[buy.ware].worth)
                })
            }
            Want::Kit => {
                kit::count(player, true)?;
                player.trade.held.choose(&open)
            }
            Want::Supplies if supplies(player)? < FILL => choose(&open),
            Want::Supplies => None,
        };
        if choice.is_some() {
            player.trade.want = want;
            break;
        }
    }
    if let Some(tour) = player.trade.tour.as_mut() {
        tour.done = choice.is_none();
        tour.picked = choice.map(|(i, _)| guid(&items[i]).to_string());
        tour.fits = fits;
    }
    Ok(choice)
}

/// The ware picked last is not bought after all: it is picked no more.
pub(super) fn refuse(player: &mut Player) {
    if let Some(tour) = player.trade.tour.as_mut() {
        tour.refused.extend(tour.picked.take());
    }
}

/// A trade of the round went wrong: what was picked is picked no more; a shop not come to is left.
pub(super) fn broke_off(player: &mut Player) {
    let on_the_way = matches!(player.trade.stage, Stage::Idle | Stage::Going(_));
    refuse(player);
    if let Some(tour) = player.trade.tour.as_mut() {
        tour.broken += 1;
        tour.done |= on_the_way;
    }
}

/// How many of the ware picked last the party holds (one, or none: for what is worn, of which each is one of its kind).
pub(super) fn holds_picked(player: &mut Player) -> Result<i64, BridgeError> {
    let Some(picked) = player.trade.tour.as_ref().and_then(|tour| tour.picked.clone()) else { return Ok(0) };
    for member in story::party(player)? {
        if player.bridge.inventory(&member)?.iter().any(|item| guid(item) == picked) {
            return Ok(1);
        }
    }
    Ok(0)
}

/// Something to wear or to fight with was bought: the place it is for is seen to, and the party's gear is looked at again.
pub(super) fn bought(player: &mut Player) {
    if player.trade.want != Want::Gear {
        return;
    }
    if let Some(tour) = player.trade.tour.as_mut() {
        tour.dressed.extend(tour.fits.take());
    }
    player.story.gear.anew();
    player.story.gear.check = true;
}
