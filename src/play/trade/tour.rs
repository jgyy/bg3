//! A round of a city's shops before a hard stretch of the story: healing potions, gear better than what is worn, what a fight
//! takes from the packs, and food, as long as the purse holds out.
//!
//! The party came to the last act's end with 9,694 gold and not one healing potion: a trader was bought from only where one stood
//! by the way, and nothing to wear was ever bought. An objective of its own ([`Goal::Shop`](super::story::walkthrough::Goal)) sends
//! it round now, the nearest shop first; each is bought from until it holds nothing more that the party wants and can pay.
//!
//! Nor was anything bought in the first two acts, with a purse of some 1,500 gold of which 1,200 were kept back: the cheapest strong
//! things of the game are sold there, by traders the story takes away (the goblins', the tieflings', the towers'). The rounds are
//! made in every act now ([`super::shops`]), what is wanted by name ([`super::wishes`]) is paid for before all else, and the gold kept
//! back grows with the party ([`kept_back`]).

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{choose, kit, shops, supplies, wishes, Stage, Want, Ware, FILL, LOG, NIGHT, SHORT};
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::gear::market;
use crate::play::story::{self, loot, waypoint};
use crate::play::{pack, Player, Step};

/// The least gold a round of the shops is begun, or gone on, with.
const PURSE: i64 = 60;
/// The least gold a party grown to the last level begins a round with.
const WORTH_A_ROUND: i64 = 1_500;
/// How many times its worth a ware is taken to cost before the first is paid for (Wyll's way with words, on the easiest difficulty,
/// brings it to 1.2; the game asks twice the worth of one with no such way).
const RATE: f64 = 1.3;
/// The purse that is full: the camp's larder is filled whole with it, and only up to some nights' food with less.
const RICH: i64 = 3_000;
/// How many nights' food is enough for a party of the last level: the days left to it are few.
const LAST_NIGHTS: i64 = 6;
/// The least gold a shop's keeper has for the party's spare things to be sold there.
const SELLS_TO: i64 = 100;
/// The fewest spare things worth putting up for sale.
const SOLD_LEAST: usize = 3;
/// How much gold a sale before the shopping comes to at least: the window opens twice for it, six seconds each time. (Four things worth 4 gold were sold so, then two worth 2, 2026-12-31.)
const SOLD_WORTH: i64 = 40;
/// The round of the camp's own traders, made in camp before the day ends ([`in_camp`]).
const CAMP_ROUND: &str = "buy from the camp's traders";
/// How long after one round of the camp's traders another is made (a night lies between two of them: their wares are new).
const CAMP_AGAIN: Duration = Duration::from_secs(10 * 60);
/// How long a round of the camp's traders counts as under way after it was last gone on with (the party may be called away from it).
const CAMP_PACE: Duration = Duration::from_secs(20);
/// How much gold a party of the last level has at the least for the camp's traders to be gone to.
const CAMP_PURSE: i64 = 2000;
/// How many times a round is begun over in the last land.
const AGAIN_MOST: u32 = 3;
/// How many trades may go wrong at one shop before the party goes on to the next.
const BROKEN_MOST: u32 = 2;
/// How far off, in metres, a shop lies for the round to go there only for what the party wants most.
const FAR_SHOP: f64 = 350.0;
/// How far off a shop is gone to in a campaign played for its quests: for want of healing, and for want of nothing (one passed by). What is wished for by name is gone to wherever it is sold.
/// (Of the 13 km walked in a morning nearly 3 were from shop to shop, for a flask of fire here and there with eighteen healing potions in the packs, 2026-12-26: "help to be more efficient in
/// walking around", the user.)
const WALKS: (f64, f64) = (80.0, 30.0);
/// How far from the host a trader of the camp's round stands to be in the camp (one of its guests who sells elsewhere too, Barcus at
/// Last Light, is not walked to from it).
const CAMP_WIDE: f64 = 80.0;

/// A round of the shops.
#[derive(Debug, Clone, Default)]
pub(super) struct Tour {
    /// the objective it is made for
    name: &'static str,
    /// the shops still to be gone to
    left: Vec<&'static str>,
    /// whether a shop was gone to on it yet
    begun: bool,
    /// the shop the party is at, or on its way to
    shop: Option<&'static str>,
    /// whether that shop is done with
    done: bool,
    /// how many times the round was begun over (in the last land: see [`round`])
    again: u32,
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
    /// how much gold the purse is to hold still once the ware picked last is paid for
    keep: i64,
    /// when it was last gone on with
    at: Option<Instant>,
}

impl Tour {
    /// Whether this is the round of the camp's own traders, gone on with a moment ago.
    pub(super) fn of_the_camp(&self) -> bool {
        self.name == CAMP_ROUND && self.at.is_some_and(|at| at.elapsed() < CAMP_PACE)
    }
}

/// How much gold a party of this level keeps back from a round of the shops, for what the road may ask of it: little while its
/// purse is small and the cheapest strong things of the game are on sale (the first act's), the old reserve once gold is plenty.
pub(super) fn kept_back(level: i64) -> i64 {
    match level {
        ..=6 => 300,
        7..=9 => 600,
        _ => kit::KEPT_BACK,
    }
}

/// How much gold is kept back from the ware picked on the round under way: None when no round is.
pub(super) fn keeps(player: &Player) -> Option<i64> {
    player.trade.tour.as_ref().filter(|_| touring(player)).map(|tour| tour.keep)
}

/// Whether the party makes its round of the shops now: the round of the objective at hand, or the camp's, gone on with a moment ago.
pub(super) fn touring(player: &Player) -> bool {
    player.trade.tour.as_ref().is_some_and(|tour| tour.of_the_camp() || player.story.current().is_some_and(|o| o.name == tour.name))
}

/// In camp, before the day ends: goes on with a round of the camp's own traders ([`shops::CAMP`]), once a night; the step, or None
/// when it is over, or was made not long ago.
pub(crate) fn in_camp(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.trade.camp_round.is_some_and(|at| at.elapsed() < CAMP_AGAIN) {
        return Ok(None);
    }
    // (Nor by a party of the last level with a thin purse: a hundred metres to Volo and back to bed each night, for three potions at the most: "a lot of back and forth walking fix it", the user,
    // 2026-12-30.)
    if player.story.lead.grown_up() && player.trade.tour.as_ref().is_none_or(|tour| tour.name != CAMP_ROUND) && loot::gold(player, host)? < CAMP_PURSE {
        return Ok(None);
    }
    // (The walk to a trader is the errand's, which the camp's night does not otherwise come to.)
    if matches!(player.trade.stage, Stage::Going(_)) && player.trade.tour.as_ref().is_some_and(|tour| tour.name == CAMP_ROUND) {
        if let Some(tour) = player.trade.tour.as_mut() {
            tour.at = Some(Instant::now());
        }
        if let Some(step) = super::errand(player, host, true)? {
            return Ok(Some(step));
        }
    }
    let step = round(player, host, CAMP_ROUND, shops::CAMP, Some(CAMP_WIDE))?;
    match player.trade.tour.as_mut().filter(|_| step.is_some()) {
        Some(tour) => tour.at = Some(Instant::now()),
        None => (player.trade.tour, player.trade.camp_round) = (None, Some(Instant::now())),
    }
    Ok(step)
}

/// Goes on with the round of `shops` made for the objective `name`: the step, or None once it is over.
pub(crate) fn order(player: &mut Player, host: &str, name: &'static str, shops: &'static [&'static str]) -> Result<Option<Step>, BridgeError> {
    round(player, host, name, shops, None)
}

/// The same, to the shops within `within` metres of the host only, where that is given.
fn round(player: &mut Player, host: &str, name: &'static str, shops: &'static [&'static str], within: Option<f64>) -> Result<Option<Step>, BridgeError> {
    if player.trade.tour.as_ref().is_none_or(|tour| tour.name != name) {
        let land = player.state.level.clone().unwrap_or_default();
        let party = story::party(player)?;
        // (Nor to a keeper bought out a moment ago: the Stormshore Armoury's was sold to and bought from at 22:01, and gone back to from the alchemist's two minutes later for nothing, 2026-12-31:
        // "a lot of walking back forth fix it", the user.)
        let bought_out =
            |shop: &&str| within.is_none() && lately(player.trade.kit_verdicts.iter().find(|(who, _)| same(who, shop)).map(|(_, told)| told)) && wishes::ahead(&land, &[*shop], &party) == 0;
        let left: Vec<&'static str> = shops.iter().filter(|shop| !bought_out(shop)).copied().collect();
        player.trade.tour = Some(Tour { name, left, ..Tour::default() });
        player.trade.stage = Stage::Idle;
    }
    if player.trade.stage != Stage::Idle {
        // (The walk to the trader is the round's own: gone on with here too, not only by the upkeep, which lets the errand be by a deadly drop, on a
        // ladder or alone. The host stood at the Undercity's chasm on its way to the Voiceless Penitent with nothing ordered for minutes, 2026-12-21:
        // "characters not moving".)
        if matches!(player.trade.stage, Stage::Going(_)) {
            if let Some(step) = super::errand(player, host, true)? {
                return Ok(Some(step));
            }
        }
        return Ok(Some(Step::Waited(format!("{name}: at the shops"))));
    }
    let purse = loot::gold(player, host)?;
    let last = crate::play::combat::kit::all_out(player);
    let (Some(here), Some(level)) = (player.bridge.position(host)?, player.bridge.region(host)?) else { return Ok(Some(Step::Waited(format!("{name}: nowhere yet")))) };
    let Some(mut tour) = player.trade.tour.take() else { return Ok(None) };
    if tour.done || tour.broken >= BROKEN_MOST {
        (tour.shop, tour.done, tour.broken) = (None, false, 0);
    }
    // (In the last land a keeper paid for his wares has the gold to buy from the party again: sold to and bought from until there is nothing left to sell. Koll paid 824 gold for the first
    // forty-two things, had it all back for his bombs and arrows, and his healing potions were left on the shelf, 2026-12-24.)
    if last && tour.shop.is_none() && tour.left.is_empty() && tour.again < AGAIN_MOST && pack::for_sale(player, host)?.0.len() >= SOLD_LEAST {
        tour.again += 1;
        tour.left = shops.to_vec();
        log_info!(LOG, "{name}: there is more to sell, and the shops have gold again: round {}", tour.again + 1);
    }
    // (Nor is a round begun for a purse that buys next to nothing: eight minutes went by from shop to shop with 899 gold, over the streets of the round before it, for nine potions, 2026-12-28.)
    let thin = within.is_none() && player.story.lead.grown_up() && purse < WORTH_A_ROUND && !tour.begun;
    while let Some(purse) = Some(purse).filter(|gold| !thin && (*gold >= PURSE || last)) {
        let (shop, again) = match tour.shop {
            Some(shop) => (shop, true),
            None => match nearest(player, host, (&level, purse), here, within, &mut tour.left)? {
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
        (tour.shop, tour.begun) = (Some(shop), true);
        player.trade.tour = Some(tour);
        player.trade.with = Some(shop.to_string());
        player.trade.place = place;
        player.trade.selling.clear();
        // (What the party has no use for is sold where it comes to a shop that has gold for it: the purse is the fuller for what is
        // wished for there. The shop is come back to for its wares once the sale is over.)
        // (A keeper never traded with yet has 0 gold for the game, and a purse of some hundreds once the window is open: nothing was sold to the grove's two, and the party went 170 m back to
        // one of them with the 13 things a minute later, 2026-12-24.)
        if !again && player.bridge.query("GetGold", &[json!(shop), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).is_some_and(sells_to) {
            let (junk, worth) = pack::for_sale(player, host)?;
            if junk.len() >= SOLD_LEAST && worth >= SOLD_WORTH {
                log_info!(LOG, "{name}: {} things worth {worth} gold that the party has no use for are sold there first", junk.len());
                player.trade.selling = junk.iter().map(|item| guid(item).to_string()).collect();
            }
        }
        player.trade.left = None;
        player.trade.stage = Stage::Going(Instant::now());
        return Ok(Some(Step::Acted(format!("{name}: to a shop"))));
    }
    // (Kept in a save before it counts as done: a load after it would have the gold back, and the round behind it. Not the camp's
    // round, which is made anew each night.)
    if name != CAMP_ROUND {
        log_info!(LOG, "{name}: done, with {purse} gold left: saving the game (quicksave)");
        player.save()?;
    }
    Ok(None)
}

/// Whether a keeper was found to hold nothing more the party wants (`told`: when, and whether something was left) so short a while ago that it is so still.
fn lately(told: Option<&(Instant, bool)>) -> bool {
    told.is_some_and(|(at, holds)| !holds && at.elapsed() < super::AGAIN)
}

/// Whether a shop is sold to whose keeper has `gold` as the game tells it: enough of it, or none, which is what it tells of a purse not filled before the first trade.
fn sells_to(gold: i64) -> bool {
    gold == 0 || gold >= SELLS_TO
}

/// Takes the shop nearest to `here` out of `left`: one whose keeper is there (within `within` metres, where that is given, and at its own
/// stall: [`shops::astray`]), alive, no enemy, trades, and stands on no guarded ground the party keeps out of.
fn nearest(player: &mut Player, host: &str, (level, purse): (&str, i64), here: Pos, within: Option<f64>, left: &mut Vec<&'static str>) -> Result<Option<&'static str>, BridgeError> {
    let party = story::party(player)?;
    let far = match player.story.lead.quests && within.is_none() {
        true if kit::potions(player)? < kit::potions_wanted(party.len(), purse) => WALKS.0,
        true => WALKS.1,
        false => FAR_SHOP,
    };
    let at = player.bridge.positions(left)?;
    let mut open: Vec<(&'static str, Pos)> = left.iter().zip(at).filter_map(|(shop, at)| at.map(|at| (*shop, at))).collect();
    open.sort_by(|a, b| flat_distance(a.1, here).total_cmp(&flat_distance(b.1, here)));
    for (shop, at) in open {
        left.retain(|s| *s != shop);
        if within.is_some_and(|wide| flat_distance(at, here) > wide) || shops::astray(shop, level, at) {
            log_info!(LOG, "{shop} sells elsewhere now: not gone to on this round");
            continue;
        }
        // (Nor for what is wished for where the purse does not pay for it.)
        let wished = wishes::ahead(level, &[shop], &party);
        if flat_distance(at, here) > far && (wished == 0 || far < FAR_SHOP && wished as f64 * RATE > purse as f64) {
            log_info!(LOG, "{shop} is {:.0} m off and sells nothing the party wants most: not gone to on this round", flat_distance(at, here));
            continue;
        }
        let asks = [
            json!({ "query": "CanTrade", "args": [shop, null] }),
            json!({ "query": "IsDead", "args": [shop, null] }),
            json!({ "query": "IsEnemy", "args": [host, shop, null] }),
            json!({ "query": "IsOnStage", "args": [shop, null] }),
        ];
        let answers = player.bridge.batch(&asks)?;
        let told = |i: usize, at: &str| answers.get(i).and_then(|a| a.pointer(at)).and_then(Value::as_i64);
        // (A keeper off stage has left the world, the grove's after its raid: asked to trade it opens a window against nobody that crashes the game.)
        if told(0, "/args/1") == Some(1) && told(1, "/args/1") != Some(1) && told(2, "/args/2") != Some(1) && told(3, "/args/1") == Some(1) && !story::explore::guarded(player, level, at) {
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
    let level = player.bridge.level(host)?.unwrap_or(1);
    // (In the last land gold is good for nothing after this: all of it goes, on every potion there is, then on the fights' kit, the cheapest first for the most of it.)
    let last = crate::play::combat::kit::all_out(player);
    let kept = if last { 0 } else { kept_back(level) };
    // (What was refused once is worth nothing to anybody who chooses.)
    let open: Vec<Ware> = items.iter().zip(wares).map(|(item, w)| if tour.refused.contains(guid(item)) { Ware { worth: 0, ..*w } } else { *w }).collect();
    let (mut fits, mut keep, mut choice) = (None, 0, None);
    // (What a thing to wear will cost, by what the last ware did: its worth is what the story tells, its price what the trader asks.)
    let rate = player.trade.rate.unwrap_or(RATE);
    // (Gold is kept for what is wanted most at the shops of the round still to come: the rest is bought with what that leaves.)
    let land = player.state.level.clone().unwrap_or_default();
    let kept = kept + (wishes::ahead(&land, &tour.left, &story::party(player)?) as f64 * rate).ceil() as i64;
    let offered: Vec<(&str, i64)> = items.iter().zip(&open).map(|(item, w)| (item.as_str(), (w.worth as f64 * rate).ceil() as i64)).collect();
    // (What is wanted by name before all else, and the scroll that raises the dead, with the last of the purse; healing next; then what
    // serves the party better than what it wears, the fights' kit when gold is plenty, and food, each with what its reserve leaves.)
    for (want, first) in [(Want::Tools, false), (Want::Gear, true), (Want::Kit, true), (Want::Potions, false), (Want::Gear, false), (Want::Kit, false), (Want::Supplies, false)] {
        let (found, kept_now) = match want {
            Want::Tools => {
                kit::tools_count(player)?;
                (kit::choose_tool(&player.trade.held, &open), 0)
            }
            Want::Potions if last => (kit::choose_potion(&within(&open, purse, rate)), 0),
            Want::Kit if last && !first => (kit::choose_any(&within(&open, purse, rate)), 0),
            Want::Supplies if last => (None, 0),
            Want::Potions if kit::potions(player)? < kit::potions_wanted(story::party(player)?.len(), purse) => (kit::choose_potion(&open).filter(|(_, worth)| *worth <= purse), 0),
            Want::Gear => match market::best(player, host, &offered, (purse, kept), first, &tour.dressed)? {
                Some(buy) => {
                    fits = Some((buy.member, buy.slot));
                    (Some((buy.ware, open[buy.ware].worth)), buy.keep)
                }
                None => (None, 0),
            },
            Want::Kit if first => {
                kit::count(player, true)?;
                (player.trade.held.choose(&open).filter(|(i, worth)| kit::raises(&open[*i]) && *worth <= purse), 0)
            }
            Want::Kit if purse > kit::reserve(level) => {
                let have = kit::count(player, true)?;
                kit::set_dearest(player, have, purse);
                (player.trade.held.choose(&open).filter(|(_, worth)| kit::affordable(*worth, purse, kit::reserve(level))), kit::reserve(level))
            }
            Want::Supplies if purse > kept && supplies(player)? < food_for(player.story.lead.grown_up(), purse) => (choose(&open), kept),
            _ => (None, 0),
        };
        if found.is_some() {
            (choice, keep, player.trade.want) = (found, kept_now, want);
            break;
        }
    }
    if let Some(tour) = player.trade.tour.as_mut() {
        tour.done = choice.is_none();
        tour.picked = choice.map(|(i, _)| guid(&items[i]).to_string());
        (tour.fits, tour.keep) = (fits, keep);
    }
    Ok(choice)
}

/// Up to how much food the camp's larder is filled on a round, by whether the party is `grown` as far as it can and by its `purse`. (Food is sold by the single ration, a second
/// each: a party of the last level, with nine nights in the larder and a day or two to go, stood forty seconds before a barmaid for five more, 2026-12-30.)
fn food_for(grown: bool, purse: i64) -> i64 {
    match grown {
        true => LAST_NIGHTS * NIGHT,
        false if purse >= RICH => FILL,
        false => SHORT,
    }
}

/// `open` with what `purse` does not pay for, at `rate` times its worth, worth nothing to anybody.
fn within(open: &[Ware], purse: i64, rate: f64) -> Vec<Ware> {
    open.iter().map(|w| if w.worth as f64 * rate <= purse as f64 { *w } else { Ware { worth: 0, ..*w } }).collect()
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

/// Something to wear or to fight with was bought: it is handed to the one it was bought for (a bow bought for one was taken up by
/// another, who looked at the host's pack first) out of the pack of its `buyer`, the place it is for is seen to, and the party's gear is looked at again.
pub(super) fn bought(player: &mut Player, buyer: &str) -> Result<(), BridgeError> {
    if player.trade.want != Want::Gear {
        return Ok(());
    }
    let Some((fits, picked)) = player.trade.tour.as_mut().map(|tour| (tour.fits.take(), tour.picked.clone())) else { return Ok(()) };
    if let Some((member, _)) = fits.as_ref() {
        let carried = player.bridge.inventory(buyer)?;
        if let Some(item) = carried.iter().find(|item| picked.as_deref() == Some(guid(item))) {
            super::haggle::keeps(player, item);
            if !same(member, buyer) {
                player.bridge.call("ToInventory", &[json!(item), json!(member), json!(1), json!(0), json!(0)])?;
            }
        }
    }
    if let Some(tour) = player.trade.tour.as_mut() {
        tour.dressed.extend(fits);
    }
    player.story.gear.anew();
    player.story.gear.check = true;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keeper_whose_purse_is_not_told_yet_is_sold_to() {
        assert!(sells_to(0), "never traded with: its purse is filled as the window opens");
        assert!(sells_to(519));
        assert!(!sells_to(27), "bought out");
    }

    #[test]
    fn a_keeper_bought_out_a_moment_ago_is_not_gone_back_to() {
        let now = Instant::now();
        assert!(lately(Some(&(now, false))));
        assert!(!lately(Some(&(now, true))) && !lately(None), "something was left with that one, and this one was never asked");
    }

    #[test]
    fn the_last_days_need_less_food() {
        assert!(food_for(true, 9000) < 381, "nine nights in the larder are enough, however full the purse");
        assert_eq!((food_for(false, 9000), food_for(false, 500)), (FILL, SHORT));
    }
}
