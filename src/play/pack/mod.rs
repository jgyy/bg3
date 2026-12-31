//! The packs: what the party carries is kept light enough to run, to jump and to strike true under.
//!
//! All that a fight's fallen and a land's chests hold goes to the host ([`super::story::loot`]: their windows' Take
//! All), and a host that keeps all of it is soon laden: the game's `ENCUMBERED_LIGHT` (a walk for a run, half a
//! jump), then `ENCUMBERED_HEAVY` (a stroll, no jump at all, three times the metres for every step of a fight, and
//! every blow and every check of the body rolled twice for the worse). A party's leader played a whole land so: it
//! lost fights it should have won, failed the checks it was the one to make, and took minutes over every walk.
//!
//! A player sends what it has no use for to the camp's chest (a pack's "Send to Camp"), and so does the bot, with no
//! panel opened for it: whoever is laden sends off the
//! weapons and the armour nobody wears, the junk, and the tools and trinkets that weigh most; laden still, the
//! heaviest of what is left goes, one thing a look (food too: the camp's chest feeds a night's rest as well as a
//! pack does). Gold, potions, scrolls, torches and what the story marks as its own are never sent. Weights are the
//! game's own data (`Weight` in `Object.txt`, `Weapon.txt`, `Armor.txt`).
//!
//! The scrolls of revivify go round too, one each: all lay in the host's pack the day the host fell, and nobody
//! living had one. And the healing potions go round: all of them come to the host, and a party member drinks only what is in its
//! own pack, so whoever has none is handed one while the host has more than one.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::combat::tactics::POTIONS;
use super::story;
use super::story::upkeep::REVIVIFY_SCROLL;
use super::{Player, Step};
use crate::bridge::osi::{guid, same};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::map::stats::{self, Stats};
use crate::{log_debug, log_info, log_warning};

pub(crate) mod blooms;
mod loads;
mod market;

use loads::{carried, held_weight, laden, lend, soft_limit, unladen, BAGS_DEEP};
pub(crate) use loads::{in_battle, jump_share, take_back};
pub(crate) use market::{from_the_chest, to_market};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.pack");

/// How often the party is looked at for who is laden.
const LOOK_EVERY: Duration = Duration::from_secs(8);
/// How many scrolls are handed round at one look in the last land.
const HANDED: usize = 6;
/// How many sets of thieves' tools the last doors are left, once the rest are sold there.
const TOOLS_KEPT: i64 = 4;
/// What is not sold even in the last land, a part of its name each: the gold itself, what opens the last doors, what the story still asks for.
const KEPT_TO_THE_END: [&str; 8] = ["LOOT_Gold", "ThievesTools", "Torch", "Orphic", "Netherstone", "PuzzleBox", "Underwear", "ARM_Camp"];
/// How long the host is let stand at most to drink an elixir (about one second and a half, as a rule).
const DRINKS: Duration = Duration::from_millis(2500);
/// The files of the game's data that tell what a thing weighs.
const FILES: [&str; 3] = ["Object.txt", "Weapon.txt", "Armor.txt"];
/// What a thing nobody wears nor uses up weighs at least, in kilograms, to be sent off as soon as its holder is laden.
const HEAVY: f64 = 1.0;
/// What a thing the data tells no weight of is taken to weigh.
const UNKNOWN: f64 = 0.5;
/// What is never sent to the camp has in its name: the purse, a light against the dark, scrolls, keys, what alchemy
/// is brewed from (its herbs, mushrooms and extracts are taken from the party's own packs only), the tools for locks and traps, and
/// the shovel what is buried is dug up with.
const NEVER: [&str; 10] = ["LOOT_Gold", "Torch", "SCROLL", "Key", "ALCH_", "CONS_Herbs", "CONS_Mushrooms", "ThievesTools", "Disam_Toolkit", "Shovel"];
/// What is never sold has in its name: tools, light, scrolls and potions, food, books, keys, runes, quest and unique
/// things, alchemy's extracts and grenades.
const NEVER_SELL: [&str; 21] = [
    "Shovel",
    "LOOT_Gold",
    "Torch",
    "SCROLL",
    "Scroll",
    "Key",
    "ThievesTools",
    "Disarm",
    "Disam_Toolkit",
    "Potion",
    "CONS_",
    "BOOK_",
    "Quest",
    "UNI_",
    "MAG_",
    "Revivify",
    "Arrow",
    "Bomb",
    "Rune",
    "ALCH_",
    "GRN_",
];
/// Nor what a story, a companion or a forge is still to ask for, though its name passes for loot: Karlach's iron and
/// soul coins, the forge's metals and moulds, the hammer against the elder brain, the netherstones and the like.
const WANTED_LATER: [&str; 11] = ["Infernal", "SoulCoin", "StargazerCoin", "Adamantine", "Mithral", "Forge_Mold", "Orphic", "PetCollar", "MerregonMask", "Netherstone", "Crown_Karsus"];
/// What is dead weight by its name, whatever it weighs: decoration of the camps and cellars, a candle, a rotten meal, a jug
/// or an empty bottle, the tongs, a broken lute, bones and skulls, the ship's lab notes (as for any vendor's junk: a
/// guide's "sell books, rope, cutlery and vases").
const TRASH: [&str; 15] = [
    "DEC_",
    "LTS_",
    "_Rotten",
    "Drink_DemiJohn",
    "Drink_Bottle",
    "Drink_Canteen",
    "Drink_Water",
    "TOOL_GEN_Tong",
    "TOOL_GEN_Music",
    "S_TUT_Lab_Book",
    "Skeleton_Skull",
    "DryBone",
    "Cutlery",
    "Kitchen",
    "Candle",
];
/// What one is enough of in a pack, however many its chests held: a light. (Every chest emptied gave its torch, none was ever sent off or
/// sold, and the host went about with twenty-one, 2026-12-17.)
const ONE_OF: &str = "Torch";
/// What the names of bags found with loot in them say, empty ones being of no use (the pouches and sacks of the party's own are none).
const FOUND_BAGS: [&str; 2] = ["Backpack", "CONT_Bag"];
/// What an empty bag is worth at most, in gold: one that holds something is worth what that is.
const EMPTY: i64 = 1;
/// How often the party's loads are weighed (their things are asked about one by one).
const WEIGH_EVERY: Duration = Duration::from_secs(30);
/// How long a member over its soft limit with nothing to send is left be.
const CROWDED_LEFT: Duration = Duration::from_secs(90);
/// How many looks in a row a member may stay laden with nothing left to send before it is left so for a while.
const TRIES: u32 = 4;
/// How many kilograms, or else how many things, are to go to the camp at least for the packs to be opened for one who is not laden.
const WORTH_OPENING: (f64, usize) = (5.0, 15);
/// How long a member that stays laden whatever is sent is left so.
const LEFT_LADEN: Duration = Duration::from_secs(600);
/// How often the party is looked at for the laden before it loots, in seconds' length.
const RELIEVE_EVERY: Duration = Duration::from_secs(3);

/// What the bot knows of the packs.
#[derive(Debug, Clone, Default)]
pub struct Pack {
    /// when the party was last looked at
    looked: Option<Instant>,
    /// what things weigh, once read from the game's data
    weights: Option<Stats>,
    /// the camp's chest, once the game named it or something sent there was seen in it (kept across runs)
    pub(crate) chest: Option<String>,
    /// the thing last sent to the camp (where it went tells which chest is the camp's)
    sent: Option<String>,
    /// how many looks in a row somebody stayed laden with nothing left to send
    stuck: u32,
    /// since when the laden are left laden (nothing more could be sent)
    left: Option<Instant>,
    /// when the party's host was last told to drink an elixir
    drinks: Option<Instant>,
    /// when the loads of the party were last weighed
    weighed: Option<Instant>,
    /// who was found over their soft limit at that weighing and has not been seen to yet
    crowd: Vec<String>,
    /// when the laden were last looked for ahead of the looting (see [`relieve`])
    relieved: Option<Instant>,
    /// when they were last looked for in a fight (see [`in_battle`])
    fought: Option<Instant>,
    /// what the party was last found to have had everything out of the packs for (an objective's name), and when (see [`readied`])
    readied: Option<(&'static str, Instant)>,
    /// what is on its way to the camp's chest, the party's panel opened for it (see [`ditch`])
    ditch: Option<Ditch>,
    /// what was taken out of the camp's chest to be sold, by GUID (see [`market::to_market`])
    pub(crate) market: std::collections::BTreeSet<String>,
}

/// Things on their way to the camp's chest out of the party's packs, which are opened for it first.
#[derive(Debug, Clone)]
struct Ditch {
    /// who sends what
    plans: Vec<(String, Vec<Thing>)>,
    /// when the panel's key was pressed
    opened: Instant,
    /// when the things were sent
    sent: Option<Instant>,
}

/// The key that opens the game's panel of the party's packs, how long the panel is on show before the things go and after they have
/// gone, and how long it is given to come up before they go without it.
pub(crate) const PACKS: (&str, Duration, Duration) = ("tab", Duration::from_millis(450), Duration::from_millis(1500));

/// One thing in a pack.
#[derive(Debug, Clone, PartialEq, Default)]
struct Thing {
    /// the item
    item: String,
    /// how many of it lie in the stack
    amount: i64,
    /// what one of it weighs, in kilograms
    weight: f64,
    /// whether its holder wears it or holds it in hand
    worn: bool,
    /// whether it is something to wear or to hold (a weapon, an armour, a ring)
    wearable: bool,
    /// whether the story marks it as its own (a key, a quest's token)
    story: bool,
    /// whether the game marks it as junk
    junk: bool,
    /// whether it is used up by using it (a potion)
    used_up: bool,
    /// how many camp supplies one of it is
    supply: i64,
    /// whether it holds things itself (a pouch, a sack)
    bag: bool,
    /// whether the bot opened it and read it (a book, a note, a letter): what it says is in the journal, the page is weight
    read: bool,
    /// whether the pack has enough of it without this one (see [`ONE_OF`]), or it is a bag with nothing in it
    extra: bool,
    /// its rarity in the game's data ("Common" when the data names none): the magic things are Uncommon and over
    rarity: String,
}

impl Thing {
    /// What the whole stack weighs.
    fn load(&self) -> f64 {
        self.weight * self.amount.max(1) as f64
    }

    /// Whether the game calls it magical: of a rarity over Common. Such a thing may be worn by somebody, and is not sold
    /// as a spare plain one is.
    fn magic(&self) -> bool {
        !matches!(self.rarity.as_str(), "" | "Common")
    }

    /// Whether it is what no party needs, by its name (see [`TRASH`]): decoration, a rotten meal, an empty bottle, the
    /// Mind Flayer ship's lab notes. Never the story's own.
    fn trash(&self) -> bool {
        !self.story && (self.extra || TRASH.iter().any(|w| self.item.contains(w)))
    }

    /// Whether it is never sent to the camp: worn, the story's, one the walkthrough takes or looks for (the Spear of
    /// Night, a weapon nobody wore, was sent off and the pool waited on it), or one of [`NEVER`].
    fn kept(&self) -> bool {
        self.worn || self.story || story::walkthrough::needed(&self.item) || (!self.extra && NEVER.iter().any(|w| self.item.contains(w)))
    }

    /// Whether it is sent off as soon as its holder is laden: arms and armour nobody wears, junk, trash, what was read, and
    /// whatever else weighs much and is neither eaten nor drunk.
    fn spare(&self) -> bool {
        !self.kept() && !self.bag && (self.wearable || self.junk || self.read || self.trash() || (self.weight >= HEAVY && !self.used_up && self.supply == 0))
    }

    /// Whether a trader may have it: what is spare and plain (junk, trash, arms and armour nobody wears, trinkets, a book
    /// read), never what the story, the camp or the party's work needs (see [`NEVER_SELL`]), nor a magic thing: it may suit
    /// somebody, and the trade window would not take it up either.
    fn sellable(&self) -> bool {
        if self.kept() || self.bag || self.story || self.magic() || self.supply > 0 || WANTED_LATER.iter().any(|w| self.item.contains(w)) {
            return false;
        }
        // (A book read says nothing more: the guides' "sell the books". A note or a letter may be the quest's: it goes to the camp.)
        if self.trash() || (self.read && self.item.starts_with("BOOK_")) {
            return true;
        }
        !self.used_up && !NEVER_SELL.iter().any(|w| self.item.contains(w)) && (self.junk || self.wearable || self.item.contains("LOOT_"))
    }

    /// Whether it goes to market out of the camp's chest: what a trader may have, and the least of the magic things to wear, which nobody of the camp wears.
    fn for_market(&self) -> bool {
        let named = |of: &[&str]| of.iter().any(|w| *w != "MAG_" && self.item.contains(w));
        self.sellable() || (self.wearable && self.rarity == "Uncommon" && !self.kept() && !self.bag && !named(&NEVER_SELL) && !named(&WANTED_LATER))
    }

    /// Whether it goes for gold in the last land, where nothing comes after: all that is plain, not worn and of no use in a fight, by its `kind` (its template). The food goes too, no night
    /// being slept there any more, and the thieves' tools but for those the last doors ask for ([`for_sale`] sees to them). The user: "spam gold buy everything", 2026-12-24.
    fn goes_at_last(&self, kind: &str) -> bool {
        let fought_with = crate::play::combat::kit::of_use(kind) || POTIONS.iter().any(|p| kind.ends_with(guid(p))) || kind.contains("Healing");
        !(self.worn || self.bag || self.story || self.magic() || kind.is_empty() || fought_with || KEPT_TO_THE_END.iter().any(|w| kind.contains(w) || self.item.contains(w)))
    }

    /// Whether it may be sent off when its holder is laden still with nothing spare left (potions stay: they are
    /// what a pack is for).
    fn ballast(&self) -> bool {
        !self.kept() && (!self.used_up || self.supply > 0)
    }
}

/// What things weigh, as the game's data tells (read once).
pub(crate) fn weights(player: &mut Player) -> Stats {
    if player.pack.weights.is_none() {
        let read = player.travel.chart.maps.game_dir.as_deref().map(|dir| stats::read(dir, &FILES)).unwrap_or_default();
        log_info!(LOG, "{} things in the game's data, for their weights", read.len());
        player.pack.weights = Some(read);
    }
    player.pack.weights.clone().unwrap_or_default()
}

/// The things in `holder`'s pack, each with what the game tells of it, asked in a few requests.
fn things(player: &Player, weights: &Stats, holder: &str) -> Result<Vec<Thing>, BridgeError> {
    let items = player.bridge.inventory(holder)?;
    let mut out = Vec::with_capacity(items.len());
    let mut asks = Vec::new();
    for i in &items {
        asks.push(json!({ "query": "IsEquipped", "args": [i, null] }));
        asks.push(json!({ "query": "IsEquipable", "args": [i, null] }));
        asks.push(json!({ "query": "IsStoryItem", "args": [i, null] }));
        asks.push(json!({ "query": "IsJunk", "args": [i, null] }));
        asks.push(json!({ "query": "IsConsumable", "args": [i, null] }));
        asks.push(json!({ "query": "ItemGetSupplyValue", "args": [i, null] }));
        asks.push(json!({ "query": "IsContainer", "args": [i, null] }));
        asks.push(json!({ "query": "GetStackAmount", "args": [i, null, null] }));
        asks.push(json!({ "query": "GetStatString", "args": [i, null] }));
        asks.push(json!({ "query": "ItemGetGoldValue", "args": [i, null] }));
    }
    let per = asks.len() / items.len().max(1);
    let answers = player.bridge.batch(&asks)?;
    // (The weapons the monastery's stands wait for are the story's own while they do: neither sold nor sent to the camp.)
    let mut for_stands = if items.is_empty() { Vec::new() } else { crate::play::trade::arms_wanted(player)? };
    // (And the smokepowder bombs, while the cave-in over Nere stands: nothing else the party has breaks it.)
    if !items.is_empty() && crate::play::story::bombs_owed(player)? {
        for_stands.push(crate::play::story::BOMB_KIND);
    }
    let bags = items.iter().enumerate().filter(|(i, _)| answers.get(per * i + 6).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64) == Some(1));
    player.bridge.inventories_ahead(&bags.map(|(_, item)| item.clone()).collect::<Vec<_>>())?;
    for (i, item) in items.iter().enumerate() {
        let arg = |k: usize| answers.get(per * i + k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer("/args/1"));
        let yes = |k: usize| arg(k).and_then(Value::as_i64) == Some(1);
        let mut weight = arg(8).and_then(Value::as_str).and_then(|stat| weights.field(stat, "Weight")).and_then(|w| w.parse().ok()).unwrap_or(UNKNOWN);
        // (A bag weighs what it holds with it.)
        if yes(6) {
            weight += held_weight(player, weights, item, BAGS_DEEP - 1)?;
        }
        let empty = yes(6) && FOUND_BAGS.iter().any(|w| item.contains(w)) && arg(9).and_then(Value::as_i64).is_some_and(|gold| gold <= EMPTY);
        out.push(Thing {
            item: item.clone(),
            amount: arg(7).and_then(Value::as_i64).unwrap_or(1),
            weight,
            worn: yes(0),
            wearable: yes(1),
            story: yes(2) || for_stands.iter().any(|kind| item.contains(kind)),
            junk: yes(3),
            used_up: yes(4),
            supply: arg(5).and_then(Value::as_i64).unwrap_or(0),
            bag: yes(6) && !empty,
            extra: empty,
            read: player.story.loot.books.read.contains(guid(item)),
            rarity: arg(8).and_then(Value::as_str).and_then(|stat| weights.field(stat, "Rarity")).unwrap_or("Common").to_string(),
        });
    }
    spare_copies(&mut out);
    Ok(out)
}

/// Marks all but one of the torches of a pack as more than it needs: the one in hand is kept, else the first.
fn spare_copies(things: &mut [Thing]) {
    let torch = |t: &Thing| t.item.contains(ONE_OF) && !t.story;
    let kept = things.iter().position(|t| torch(t) && t.worn).or_else(|| things.iter().position(torch));
    for (i, thing) in things.iter_mut().enumerate() {
        thing.extra |= torch(thing) && !thing.worn && Some(i) != kept;
    }
}

/// The things in `holder`'s pack a trader may have (see [`Thing::sellable`]), and what they are worth together in gold.
pub(crate) fn for_sale(player: &mut Player, holder: &str) -> Result<(Vec<String>, i64), BridgeError> {
    let weights = weights(player);
    let last = crate::play::combat::kit::all_out(player);
    let mut carried = things(player, &weights, holder)?;
    if last {
        // (What the things are is asked of the game: a thing's own name may be another than its kind's.)
        let asks: Vec<Value> = carried.iter().map(|t| json!({ "query": "GetTemplate", "args": [t.item, null] })).collect();
        let kinds: Vec<String> = player.bridge.batch(&asks)?.iter().map(|a| a.pointer("/args/1").and_then(Value::as_str).unwrap_or_default().to_string()).collect();
        // (Thieves' tools: a few go to another of the party for the last doors, the rest for gold. Eighteen sets were worth more than the purse held.)
        let other = story::party(player)?.into_iter().find(|m| !same(m, holder));
        let mut kinds = kinds.into_iter();
        let mut spare_tools = Vec::new();
        carried.retain(|t| {
            let Some(kind) = kinds.next() else { return false };
            if other.is_some() && kind.contains("ThievesTools") && t.amount > TOOLS_KEPT {
                spare_tools.push(t.item.clone());
                return true;
            }
            t.goes_at_last(&kind)
        });
        for (tools, other) in spare_tools.iter().zip(other.iter()) {
            player.bridge.call("ToInventory", &[json!(tools), json!(other), json!(TOOLS_KEPT), json!(0), json!(0)])?;
        }
    } else {
        carried.retain(|t| t.sellable() || (!t.worn && player.pack.market.contains(guid(&t.item))));
    }
    let sellable = carried;
    let mut worth = 0;
    let asks: Vec<Value> = sellable.iter().map(|t| json!({ "query": "ItemGetGoldValue", "args": [t.item, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    worth += sellable.iter().zip(&answers).map(|(t, a)| a.pointer("/args/1").and_then(Value::as_i64).unwrap_or(0) * t.amount.max(1)).sum::<i64>();
    Ok((sellable.into_iter().map(|t| t.item).collect(), worth))
}

/// Whether anybody of the party carries a thing it has no use for (see [`Thing::spare`]).
pub(crate) fn has_spare(player: &mut Player) -> Result<bool, BridgeError> {
    let weights = weights(player);
    for member in story::party(player)? {
        if things(player, &weights, &member)?.iter().any(Thing::spare) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Lays every thing the party has no use for in `chest`, the camp's, out of each one's pack, as a player standing by it moves them
/// over: how many.
pub(crate) fn stow(player: &mut Player, chest: &str) -> Result<usize, BridgeError> {
    let weights = weights(player);
    let (mut laid, party) = (0, story::party(player)?);
    // (One artefact stays in the packs for a Gale who walks along: he may hunger days from here, and with nothing to give him he is sent to camp.)
    let mut for_gale = party.iter().any(|member| crate::bridge::osi::same(member, story::walkthrough::GALE));
    for member in party {
        for thing in things(player, &weights, &member)?.into_iter().filter(Thing::spare) {
            if for_gale && crate::play::hunger::a_meal(&thing.item) {
                for_gale = false;
                continue;
            }
            player.bridge.call("ToInventory", &[json!(thing.item), json!(chest), json!(thing.amount.max(1)), json!(0), json!(0)])?;
            laid += 1;
        }
    }
    Ok(laid)
}

/// A line for each thing the party carries, its holder's name first, for `bg3bot inventory`: what it is, how many, what it
/// weighs and is worth, and what the bot makes of it (kept, spare to send to the camp, sold to a trader). Each holder's
/// total comes last.
pub fn audit(player: &mut Player) -> Result<Vec<String>, BridgeError> {
    let weights = weights(player);
    let mut out = Vec::new();
    for member in story::party(player)? {
        let carried = things(player, &weights, &member)?;
        let asks: Vec<Value> = carried.iter().map(|t| json!({ "query": "ItemGetGoldValue", "args": [t.item, null] })).collect();
        let worth: Vec<i64> = player.bridge.batch(&asks)?.iter().map(|a| a.pointer("/args/1").and_then(Value::as_i64).unwrap_or(0)).collect();
        let mut rows: Vec<(f64, String)> = Vec::new();
        for (thing, gold) in carried.iter().zip(&worth) {
            let mut flags = Vec::new();
            for (on, mark) in [
                (thing.worn, "worn"),
                (thing.wearable, "wearable"),
                (thing.story, "story"),
                (thing.junk, "junk"),
                (thing.used_up, "used up"),
                (thing.bag, "bag"),
                (thing.magic(), "MAGIC"),
                (thing.read, "read"),
                (thing.trash(), "TRASH"),
                (thing.kept(), "KEPT"),
                (thing.spare(), "SPARE"),
                (thing.sellable(), "SELL"),
            ] {
                if on {
                    flags.push(mark);
                }
            }
            let name = thing.item.rsplit_once('_').filter(|(_, tail)| tail.len() >= 32).map_or(thing.item.as_str(), |(head, _)| head);
            rows.push((thing.load(), format!("{name} x{} ({:.1} kg each, {} gold each, {}; {})", thing.amount, thing.weight, gold, thing.rarity, flags.join(" "))));
        }
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        let total: f64 = carried.iter().map(Thing::load).sum();
        let sellable: i64 = carried.iter().zip(&worth).filter(|(t, _)| t.sellable()).map(|(t, g)| g * t.amount.max(1)).sum();
        out.push(format!("== {member}: {} things, {total:.1} kg; what a trader may have is worth about {sellable} gold", carried.len()));
        out.extend(rows.into_iter().map(|(load, row)| format!("{load:7.1} kg  {row}")));
    }
    Ok(out)
}

/// Who of `members` carries more than [`soft_limit`] (not yet laden, as the game counts it): weighed afresh once in
/// [`WEIGH_EVERY`]; the same ones in between, until they are seen to.
fn crowded(player: &mut Player, weights: &Stats, members: &[String]) -> Result<Vec<String>, BridgeError> {
    if player.pack.weighed.is_some_and(|t| t.elapsed() < WEIGH_EVERY) {
        return Ok(player.pack.crowd.clone());
    }
    player.pack.weighed = Some(Instant::now());
    let mut out = Vec::new();
    for member in members {
        let (load, limit) = (carried(player, weights, member)?, soft_limit(player, member)?);
        if load > limit {
            log_debug!(LOG, "{member} carries {load:.0} kg, over the {limit:.0} kg it is to keep under");
            out.push(member.clone());
        }
    }
    player.pack.crowd.clone_from(&out);
    Ok(out)
}

/// Hands one of `templates` (healing potions, revivify scrolls, a fighter's kit: `what` in the log) to each of `takers`
/// who carries none of them, out of another party member's pack: one who takes none of them gives what it has, a taker
/// only what it has more than one of (the alchemy puts what it brews in whoever's pack the game has selected: a run's
/// three potions of speed lay in its cleric's); whether one changed hands.
fn share(player: &Player, members: &[String], takers: &[String], templates: &[&str], what: &str) -> Result<bool, BridgeError> {
    let n = templates.len();
    let asked: Vec<(&str, &str)> = members.iter().flat_map(|m| templates.iter().map(move |t| (*t, m.as_str()))).collect();
    let found = player.bridge.items_in_inventories(&asked)?;
    let has = |i: usize| found[i * n..(i + 1) * n].iter().any(Option::is_some);
    for (i, member) in members.iter().enumerate() {
        if !takers.iter().any(|t| same(t, member)) || has(i) {
            continue;
        }
        for (g, giver) in members.iter().enumerate().filter(|(g, _)| *g != i) {
            let taker = takers.iter().any(|t| same(t, giver));
            for stack in found[g * n..(g + 1) * n].iter().rev().flatten() {
                let amount = player.bridge.query("GetStackAmount", &[json!(stack), Value::Null, Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(1);
                if taker && amount < 2 {
                    continue;
                }
                log_info!(LOG, "{giver} hands {member} {what} (it had none; {giver} keeps {})", amount - 1);
                player.bridge.call("ToInventory", &[json!(stack), json!(member), json!(1), json!(0), json!(0)])?;
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Evens `templates` (healing potions, grenades: `what` in the log) out among `takers`: one at a look goes from whoever holds the most (a member
/// who is no taker gives all it has, a taker what it has two or more above the one who has least) to the taker with the least; whether one changed
/// hands. (The loot lands in the host's pack: Wyll went into the fight with the necromancer's skeletons holding eight healing potions and six
/// flasks, the others one potion each, drank seven, and Shadowheart stood four rounds at five hit points, 2026-12-20.)
fn even(player: &Player, members: &[String], takers: &[String], templates: &[&str], what: &str) -> Result<bool, BridgeError> {
    let asked: Vec<(&str, &str)> = members.iter().flat_map(|m| templates.iter().map(move |t| (*t, m.as_str()))).collect();
    let found = player.bridge.items_in_inventories(&asked)?;
    // (How many each holds, and the stack of them it has most in.)
    let mut held: Vec<(i64, Option<&String>)> = Vec::new();
    for stacks in found.chunks(templates.len().max(1)) {
        let (mut total, mut best) = (0, None);
        for stack in stacks.iter().flatten() {
            let amount = player.bridge.query("GetStackAmount", &[json!(stack), Value::Null, Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(1);
            total += amount;
            if best.is_none_or(|(most, _)| amount > most) {
                best = Some((amount, stack));
            }
        }
        held.push((total, best.map(|(_, stack)| stack)));
    }
    let Some((giver, taker)) = from_to(&held.iter().map(|(n, _)| *n).collect::<Vec<_>>(), &members.iter().map(|m| takers.iter().any(|t| same(t, m))).collect::<Vec<_>>()) else { return Ok(false) };
    let Some(stack) = held[giver].1 else { return Ok(false) };
    log_info!(LOG, "{} hands {} {what} (it holds {}, {} holds {})", members[giver], members[taker], held[giver].0, members[taker], held[taker].0);
    player.bridge.call("ToInventory", &[json!(stack), json!(members[taker]), json!(1), json!(0), json!(0)])?;
    Ok(true)
}

/// Who hands one of a kind of thing to whom, each member holding `held` of it and being one of those it is evened out among or not
/// (`takes`): from the one with the most (who takes none gives all it has, who takes what it has two or more above the least) to the
/// taker with the least; None when it is even.
fn from_to(held: &[i64], takes: &[bool]) -> Option<(usize, usize)> {
    let taker = (0..held.len()).filter(|i| takes.get(*i) == Some(&true)).min_by_key(|i| held[*i])?;
    let gives = |i: &usize| *i != taker && if takes.get(*i) == Some(&true) { held[*i] >= held[taker] + 2 } else { held[*i] > 0 };
    let giver = (0..held.len()).filter(gives).max_by_key(|i| held[*i])?;
    Some((giver, taker))
}

/// Hands the host's scrolls for a fight (see `crate::play::combat::kit`) to the members who would read them: where the host fights in rages, all of
/// them (it reads none in one); where the host has spells of its own, those it has more than one of, the ones read at enemies too (it keeps one of
/// each: Wyll held two Haste, two Stoneskin and two Mirror Image and fought a hard fight reading none, and two Fireball, two Cloudkill and two
/// Banishment through the next, 2026-12-20). One at a look, to whoever of the others holds fewest (none who fights in rages: it reads nothing in
/// one; a caster too: its slots run out); whether one changed hands.
fn hand_scrolls(player: &Player, host: &str, members: &[String]) -> Result<bool, BridgeError> {
    let mut readers: Vec<&String> = Vec::new();
    for member in members.iter().filter(|m| !same(m, host)) {
        if !crate::play::combat::tactics::rager(player, member)? {
            readers.push(member);
        }
    }
    let rages = crate::play::combat::tactics::rager(player, host)?;
    if readers.is_empty() || !(rages || crate::play::combat::tactics::caster(host)) {
        return Ok(false);
    }
    let templates = crate::play::combat::kit::templates();
    let held = |who: &str| -> Result<Vec<Option<String>>, BridgeError> { player.bridge.items_in_inventories(&templates.iter().map(|t| (*t, who)).collect::<Vec<_>>()) };
    let mut spare: Option<String> = None;
    for stack in held(host)?.into_iter().flatten() {
        let amount = player.bridge.query("GetStackAmount", &[json!(stack), Value::Null, Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(1);
        if rages || amount >= 2 {
            spare = Some(stack);
            break;
        }
    }
    let Some(scroll) = spare else { return Ok(false) };
    let mut fewest: Option<(usize, &String)> = None;
    for reader in readers {
        let count = held(reader)?.into_iter().flatten().count();
        if fewest.is_none_or(|(c, _)| count < c) {
            fewest = Some((count, reader));
        }
    }
    let Some((_, reader)) = fewest else { return Ok(false) };
    log_info!(LOG, "{host} hands {reader} a scroll to read in fights ({scroll})");
    player.bridge.call("ToInventory", &[json!(scroll), json!(reader), json!(1), json!(0), json!(0)])?;
    Ok(true)
}

/// In the last land hands round what the fights use, a few things at a look, in the midst of a fight too: every scroll evenly among those who read them (thirty-five lay in the Dark Urge's
/// pack, which reads one a turn, and Shadowheart and the Emperor stood beside it with cantrips: "spam ALL ITEMS SKILLS ETC, its final battle no saving", the user, 2026-12-24), the soul
/// coins to Karlach, a flask of haste spores to each. Whether anything changed hands.
pub(super) fn hand_round(player: &Player, members: &[String]) -> Result<bool, BridgeError> {
    if !crate::play::combat::kit::all_out(player) {
        return Ok(false);
    }
    let mut readers: Vec<String> = Vec::new();
    for member in members {
        // (Nor to a host who rages: [`hand_scrolls`] takes them all off it again, and Gale and Karlach passed one scroll to and fro every few seconds, 2026-12-26.)
        if !crate::play::combat::tactics::rager(player, member)? {
            readers.push(member.clone());
        }
    }
    let scrolls = crate::play::combat::kit::templates();
    let mut handed = false;
    for _ in 0..HANDED {
        if !even(player, members, &readers, &scrolls, "a scroll to read in fights")? {
            break;
        }
        handed = true;
    }
    let karlach: Vec<String> = members.iter().filter(|m| same(m, story::walkthrough::KARLACH)).cloned().collect();
    Ok(share(player, members, &karlach, &[crate::play::combat::kit::SOUL_COIN], "a soul coin")? || handed)
}

/// Sends `thing` from `holder`'s pack to the camp's chest, as a player's "Send to Camp" does.
fn send(player: &mut Player, holder: &str, thing: &Thing) -> Result<(), BridgeError> {
    player.bridge.call("SendToCampChest", &[json!(thing.item), json!(holder)])?;
    player.pack.sent = Some(thing.item.clone());
    Ok(())
}

/// Notes which chest is the camp's: the one `sent`, sent there, lies in. (By its kind: the game names it by nothing but its number,
/// and looked for by its name it was never found.)
pub(crate) fn learn_chest(player: &mut Player, sent: &str) -> Result<(), BridgeError> {
    let named = |player: &Player, query: &str, of: &str| -> Result<Option<String>, BridgeError> {
        Ok(player.bridge.query(query, &[json!(of), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_str).map(str::to_string)))
    };
    let Some(holder) = named(player, "GetDirectInventoryOwner", sent)?.filter(|h| !h.is_empty()) else { return Ok(()) };
    if named(player, "GetTemplate", &holder)?.is_some_and(|kind| kind.contains("CampChest")) {
        player.state.camp_chest = Some(holder);
    }
    heed_chest(player);
    Ok(())
}

/// Takes over the camp's chest the game named, where it is not the one known. (Forgotten at every start of the bot until something was sent there
/// again, the 1,300 supplies in it were none: with 32 in the packs a trader was gone to and a pack of them bought, 2026-12-22.)
pub(crate) fn heed_chest(player: &mut Player) {
    let Some(named) = player.state.camp_chest.take() else { return };
    let same = player.pack.chest.as_deref().is_some_and(|known| crate::bridge::osi::same(known, &named));
    if !same {
        log_info!(LOG, "the camp's chest is {named}");
        player.pack.chest = Some(named);
    }
}

/// Glut, the brooding sovereign of the myconids, who goes along for a while and is fought at the end of it.
const TURNS_ON_US: &str = "S_UND_Myconid_BroodingSovereign";

/// Keeps the packs light and the potions shared out; the step, or None when there is nothing to do. Out of fights
/// and talks only (the caller sees to that), and once the party's gear is seen to (what is worth wearing is worn
/// before the rest is sent off).
pub fn tidy(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    // (A drink is had before the next order: a walk ordered within the second cut it short, and the elixir was ordered four times over.)
    if let Some(told) = player.pack.drinks {
        if told.elapsed() < DRINKS && player.state.drunk.is_none_or(|drunk| drunk < told) {
            return Ok(Some(Step::Waited("drinking an elixir".into())));
        }
        player.pack.drinks = None;
    }
    if player.pack.looked.is_some_and(|t| t.elapsed() < LOOK_EVERY) || player.story.gear.check {
        return Ok(None);
    }
    player.pack.looked = Some(Instant::now());
    heed_chest(player);
    if let Some(sent) = player.pack.sent.take() {
        // (Where the thing last sent went is the camp's chest: what it holds feeds the camp as a pack does.)
        learn_chest(player, &sent)?;
    }
    let mut members = story::party(player)?;
    if let Some(step) = blooms::lay_down(player, &members)? {
        return Ok(Some(step));
    }
    // (Nothing is handed to one who goes along only to turn on the party: Glut was given its scroll of revivify, its potions and its grenades, one by one, 2026-12-23.)
    members.retain(|m| !m.starts_with(TURNS_ON_US));
    // (Those who fight with weapons are handed a potion of speed, a weapon coating and a grenade each: see `combat::kit`.)
    let strikers: Vec<String> = members.iter().filter(|m| !crate::play::combat::tactics::caster(m)).cloned().collect();
    // (The smokepowder bombs stay where they are while the cave-in over Nere stands: `story::strikes` hands those round itself.)
    let owed = crate::play::story::bombs_owed(player)?;
    let grenades: Vec<&str> = crate::play::combat::kit::grenades().into_iter().filter(|g| !(owed && g.starts_with(crate::play::story::BOMB_KIND))).collect();
    if share(player, &members, &members, &[REVIVIFY_SCROLL], "a scroll of revivify")?
        || even(player, &members, &members, &POTIONS, "a healing potion")?
        || hand_round(player, &members)?
        || hand_scrolls(player, host, &members)?
        || share(player, &members, &strikers, &[crate::play::combat::kit::SPEED], "a potion of speed")?
        || share(player, &members, &strikers, &crate::play::combat::kit::coatings(), "a weapon coating")?
        || even(player, &members, &strikers, &grenades, "a grenade")?
        || even(player, &members, &strikers, &crate::play::combat::kit::arrows(), "a special arrow")?
    {
        // (The next who has none at the next look, soon.)
        player.pack.looked = Some(Instant::now() - LOOK_EVERY + Duration::from_secs(1));
        return Ok(Some(Step::Acted("handed a potion or a scroll round".into())));
    }
    if let Some(done) = crate::play::combat::kit::elixirs(player, &members)? {
        log_info!(LOG, "{done}");
        player.pack.looked = Some(Instant::now() - LOOK_EVERY + Duration::from_secs(3));
        player.pack.drinks = done.split_once(" drinks ").is_some_and(|(who, _)| crate::bridge::osi::same(who, host)).then(Instant::now);
        return Ok(Some(Step::Acted("saw to an elixir".into())));
    }
    // (A cure, a spell that lasts the day, a potion that gives a rest's worth back, a helper before a hard fight.)
    let hard = player.story.current().is_some_and(|o| o.rested);
    if let Some(done) = crate::play::combat::kit::days(player, &members, hard)? {
        log_info!(LOG, "{done}");
        player.pack.looked = Some(Instant::now() - LOOK_EVERY + Duration::from_secs(3));
        return Ok(Some(Step::Acted("used a potion or a scroll of the packs".into())));
    }
    player.pack.readied = player.story.current().map(|o| (o.name, Instant::now()));
    shed(player, &members)
}

/// Whether the packs have nothing more to give the party for the objective `what`: looked at for it since the last rest (`rested`).
pub(crate) fn readied(player: &Player, what: &str, rested: Option<Instant>) -> bool {
    player.pack.readied.is_some_and(|(name, looked)| name == what && rested.is_none_or(|rested| rested < looked))
}

/// Has the packs looked at at once.
pub(crate) fn look_now(player: &mut Player) {
    player.pack.looked = None;
}

/// Lightens the laden at once, ahead of the looting and of the checks that wait on it: the loot of a battle (three ring mails of 17 kg each off the skeletons
/// of one fight, with two greatclubs and four swords) was carried to the last body before the packs were seen to, and the host fought on at a stroll, no jump
/// to its name and three times the metres a step, 2026-12-20: "help to better deal with encumbered part". Nothing is done where nobody is laden.
pub fn relieve(player: &mut Player) -> Result<Option<Step>, BridgeError> {
    if player.pack.relieved.is_some_and(|t| t.elapsed() < RELIEVE_EVERY) || player.state.in_combat() {
        return Ok(None);
    }
    player.pack.relieved = Some(Instant::now());
    let members = story::party(player)?;
    if laden(player, &members)?.is_empty() {
        return Ok(None);
    }
    shed(player, &members)
}

/// Whether the packs are opened to send things of these weights to the camp for one who is heavy, but not laden: where it lightens them, or
/// where the odds and ends have come to a heap. (Over the soft limit with arms to sell, Wyll had the packs opened and closed every five seconds
/// for one letter or one empty bottle of no weight, 2026-12-22.)
fn worth_opening(loads: &[f64]) -> bool {
    loads.iter().sum::<f64>() >= WORTH_OPENING.0 || loads.len() >= WORTH_OPENING.1
}

/// Sends the spare things of the laden (and of those over their soft limit) to the camp's chest: the step, or None where nobody has anything to send.
fn shed(player: &mut Player, members: &[String]) -> Result<Option<Step>, BridgeError> {
    let weights = weights(player);
    let laden_now = laden(player, members)?;
    // (Before the game's weight status: spare things go once a pack passes half what it may carry.)
    let crowd: Vec<String> = crowded(player, &weights, members)?.into_iter().filter(|m| !laden_now.contains(m)).collect();
    if laden_now.is_empty() && crowd.is_empty() {
        player.pack.stuck = 0;
        player.pack.left = None;
        return Ok(None);
    }
    if crowd.is_empty() && player.pack.left.is_some_and(|t| t.elapsed() < LEFT_LADEN) {
        return Ok(None);
    }
    // (First the strong take over what must stay with the party.)
    if let Some(step) = lend(player, members, false)? {
        return Ok(Some(step));
    }
    // What each of them sends: all that is spare where it is laden; before that what a trader would not give much for, and
    // not the plain arms and armour that wait to be sold.
    let mut plans: Vec<(String, f64, Vec<Thing>)> = Vec::new();
    for member in laden_now.iter().chain(&crowd) {
        let laden = laden_now.contains(member);
        let carried = things(player, &weights, member)?;
        let total: f64 = carried.iter().map(Thing::load).sum();
        let mut spare: Vec<Thing> = carried.iter().filter(|t| t.spare() && (laden || !((t.sellable() || player.pack.market.contains(guid(&t.item))) && !t.trash() && !t.read))).cloned().collect();
        let shed: f64 = spare.iter().map(Thing::load).sum();
        let over = if laden { total - shed - unladen(player, member)? } else { 0.0 };
        if laden && (spare.is_empty() || over > 0.0) {
            // Laden still once the spare is gone (as the game counts it: it is what says so): the heaviest of what is left, as many as bring the
            // load under the game's first weight status, in one go, the heaviest at least.
            let mut rest: Vec<&Thing> = carried.iter().filter(|t| t.ballast() && !spare.contains(t)).collect();
            rest.sort_by(|a, b| b.load().total_cmp(&a.load()));
            let mut freed = 0.0;
            for thing in rest {
                if freed >= over && freed > 0.0 {
                    break;
                }
                freed += thing.load();
                spare.push(thing.clone());
            }
        }
        if !laden && !worth_opening(&spare.iter().map(Thing::load).collect::<Vec<_>>()) {
            continue;
        }
        if spare.is_empty() {
            if laden {
                log_warning!(LOG, "{member} is laden ({total:.0} kg in {} things) and carries nothing that can be sent to the camp", carried.len());
            }
            continue;
        }
        plans.push((member.clone(), total, spare));
    }
    if plans.is_empty() {
        // (Over the soft limit with nothing to spare: not weighed again for a while.)
        if !crowd.is_empty() {
            player.pack.crowd.clear();
            player.pack.weighed = Some(Instant::now() + CROWDED_LEFT);
        }
        if !laden_now.is_empty() {
            player.pack.stuck += 1;
            if player.pack.stuck >= TRIES {
                log_warning!(LOG, "{laden_now:?} stay laden whatever is sent off: left so for a while");
                player.pack.left = Some(Instant::now());
                player.pack.stuck = 0;
            }
        }
        return Ok(None);
    }
    for (member, total, spare) in &plans {
        let shed: f64 = spare.iter().map(Thing::load).sum();
        let how = if laden_now.contains(member) { "laden" } else { "heavy" };
        log_info!(LOG, "{member} is {how} ({total:.0} kg): {} things ({shed:.0} kg) go to the camp's chest, the party's packs opened for it", spare.len());
    }
    // (The packs are opened first, as a player opens them to send a thing to camp: [`ditch`] sends the things once they are on show.)
    player.bridge.input(&json!([{ "key": PACKS.0 }]))?;
    player.pack.ditch = Some(Ditch { plans: plans.into_iter().map(|(member, _, spare)| (member, spare)).collect(), opened: Instant::now(), sent: None });
    Ok(Some(Step::Acted("opened the party's packs for what goes to the camp's chest".into())))
}

/// Sends what [`shed`] chose to the camp's chest once the party's panel is up (`up`) and was on show for a moment, or did not come up in
/// time, and leaves the panel on show a moment more with the packs lighter; whoever closes the game's panels closes it then. The step, or
/// None when nothing is on its way. (The things went with no window at all, out of packs nobody had opened: the user, 2026-12-20, "when
/// ditching items at least open item menu".)
pub(crate) fn ditch(player: &mut Player, up: bool) -> Result<Option<Step>, BridgeError> {
    let Some(ditch) = player.pack.ditch.clone() else { return Ok(None) };
    if let Some(sent) = ditch.sent {
        if up && sent.elapsed() < PACKS.1 {
            return Ok(Some(Step::Waited("the party's packs are on show, lighter".into())));
        }
        player.pack.ditch = None;
        return Ok(None);
    }
    if ditch.opened.elapsed() < if up { PACKS.1 } else { PACKS.2 } {
        return Ok(Some(Step::Waited("the party's packs open for what goes to the camp's chest".into())));
    }
    let mut sent = 0;
    for (member, spare) in &ditch.plans {
        for thing in spare {
            send(player, member, thing)?;
            sent += 1;
        }
    }
    player.pack.stuck = 0;
    player.pack.crowd.clear();
    player.pack.weighed = None;
    // (What the packs hold changed: the counts made of them are made afresh, and the laden are looked at again soon.)
    player.trade.recount();
    player.pack.looked = Some(Instant::now() - LOOK_EVERY + Duration::from_secs(2));
    player.pack.ditch = if up { Some(Ditch { sent: Some(Instant::now()), ..ditch }) } else { None };
    Ok(Some(Step::Acted(format!("sent {sent} things to the camp's chest"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_packs_are_not_opened_for_a_letter() {
        assert!(!worth_opening(&[]) && !worth_opening(&[0.0]) && !worth_opening(&[0.1; 6]));
        assert!(worth_opening(&[7.5]) && worth_opening(&[0.0; 15]));
    }

    #[test]
    fn potions_and_flasks_are_evened_out_among_those_who_use_them() {
        // (Wyll's eight potions against the others' one each: he hands one to the first of them.)
        assert_eq!(from_to(&[8, 1, 1, 1], &[true; 4]), Some((0, 1)));
        assert_eq!(from_to(&[3, 2, 2, 2], &[true; 4]), None, "one more than the others is even enough: nothing goes back and forth");
        assert!(matches!(from_to(&[2, 0, 2, 2], &[true; 4]), Some((0 | 2 | 3, 1))), "whoever of those with two");
        // (A caster's flasks all go to those who throw them, the one with fewest first.)
        assert_eq!(from_to(&[6, 0, 1, 1], &[false, false, true, true]), Some((0, 2)));
        assert_eq!(from_to(&[1, 0, 4, 3], &[false, false, true, true]), Some((0, 3)));
        assert_eq!(from_to(&[0, 0, 4, 3], &[false, false, true, true]), None);
        assert_eq!(from_to(&[5, 5], &[false, false]), None, "nobody to take them");
    }

    /// A thing by its name and unit weight.
    fn thing(item: &str, weight: f64) -> Thing {
        Thing { item: item.into(), amount: 1, weight, ..Thing::default() }
    }

    #[test]
    fn spare_arms_and_junk_go_and_what_a_party_lives_on_stays() {
        let scimitar = Thing { wearable: true, ..thing("WPN_GOB_Scimitar_A_26696d56-a747-e242-b2f8-9c0c1ee0b7a3", 1.35) };
        let in_hand = Thing { wearable: true, worn: true, ..thing("S_PLA_TollhouseMagicalWeapon_5e3bb83a-1d07-4a0e-8a65-64f2b3a5ee1e", 2.7) };
        let lyre = Thing { wearable: true, story: true, ..thing("S_SCL_SpidersLyre_0054e844-cc8a-4b4e-89f0-b7a0a0b0c0d0", 1.0) };
        let hammer = Thing { amount: 2, ..thing("TOOL_GEN_Hammer_Repair_A_c36a839f-0bae-8d25-0000-000000000000", 2.0) };
        let potion = Thing { used_up: true, amount: 5, ..thing("CONS_Potion_Healing_A_44c00af7-f6a7-351b-f3f7-4918049e18da", 0.1) };
        let gold = Thing { amount: 283, ..thing("LOOT_Gold_A_23067c3b-da92-cb2e-12a4-70f8f3ca0000", 0.001) };
        let torch = Thing { wearable: true, ..thing("WPN_HUM_Torch_A_704fa6b3-e0c0-b6bd-d45d-7fbd00000000", 0.9) };
        let scroll = Thing { amount: 7, ..thing("LOOT_SCROLL_Revivify_e7ae690e-6d7e-18f4-93d7-000000000000", 0.02) };
        let bone = Thing { junk: true, ..thing("LOOT_GEN_DryBone_A_25585669-f2f6-cac1-cebc-700000000000", 0.1) };
        let cheese = Thing { supply: 6, amount: 4, ..thing("CONS_FOOD_Cheese_A_00000000-0000-0000-0000-000000000001", 1.5) };
        let sack = Thing { bag: true, ..thing("CONT_GEN_CampSupplySack_73d2a047-37c2-514c-1000-000000000000", 0.1) };
        let kit = Thing { amount: 7, ..thing("TOOL_GEN_ThievesTools_A_Open_A_b5624718-91ce-0000-0000-000000000000", 0.2) };
        assert!(scimitar.spare() && hammer.spare() && bone.spare(), "arms nobody wears, heavy tools and junk go first");
        // (The tools for locks and traps too: sent off, they were bought again at the next trader.)
        for kept in [&in_hand, &lyre, &gold, &torch, &scroll, &kit] {
            assert!(kept.kept() && !kept.spare() && !kept.ballast(), "{} is never sent", kept.item);
        }
        for later in [&cheese, &sack] {
            assert!(!later.spare() && later.ballast(), "{} goes only when nothing spare is left", later.item);
        }
        assert!(!potion.spare() && !potion.ballast(), "potions stay in the pack");
        let goblet = thing("LOOT_GEN_Goblet_A_00000000-0000-0000-0000-000000000002", 0.5);
        assert!(scimitar.sellable() && bone.sellable() && goblet.sellable(), "spare arms, junk and trinkets are sold");
        for held in [&in_hand, &lyre, &gold, &torch, &scroll, &potion, &cheese, &sack, &kit, &hammer] {
            assert!(!held.sellable(), "{} is not sold", held.item);
        }
        assert_eq!((hammer.load(), cheese.load()), (4.0, 6.0));
    }

    #[test]
    fn one_torch_is_enough_for_a_pack() {
        let torch = |n: u8| Thing { wearable: true, ..thing(&format!("WPN_HUM_Torch_A_704fa6b3-e0c0-b6bd-d45d-7fbd0000000{n}"), 0.9) };
        let mut pack = vec![torch(1), Thing { worn: true, ..torch(2) }, torch(3)];
        spare_copies(&mut pack);
        assert_eq!(pack.iter().map(|t| t.extra).collect::<Vec<_>>(), [true, false, true], "the one in hand is kept");
        assert!(pack[0].spare() && pack[0].sellable() && pack[1].kept());
        let mut unlit = vec![torch(1), torch(2)];
        spare_copies(&mut unlit);
        assert!(unlit[0].kept() && !unlit[0].spare() && unlit[1].spare(), "one is kept though none is in hand");
        let empty = Thing { extra: true, ..thing("LOOT_GEN_Backpack_A_Posed_A_704fa6b3-e0c0-b6bd-d45d-7fbd00000000", 0.5) };
        assert!(empty.spare() && empty.sellable());
    }

    #[test]
    fn what_was_read_and_what_is_decoration_is_dead_weight_and_what_is_magic_is_not_sold() {
        let unread = thing("BOOK_GEN_History_WondersofPhandalin_6e1c17ff-3399-4193-bf2f-a7c1ec524dd5", 0.5);
        let read = Thing { read: true, ..unread.clone() };
        let letter = Thing { read: true, ..thing("S_FOR_Courier_Letter1_6e1c17ff-3399-4193-bf2f-a7c1ec524dd5", 0.1) };
        let towels = thing("DEC_GEN_Towels_Stacked_A_converted_6e1c17ff-3399-4193-bf2f-a7c1ec524dd5", 0.2);
        let rotten = Thing { used_up: true, ..thing("CONS_FOOD_Vegetable_Tomato_A_Rotten_6e1c17ff-3399-4193-bf2f-a7c1ec524dd5", 0.1) };
        let note = Thing { story: true, ..thing("DEC_Story_Note_6e1c17ff-3399-4193-bf2f-a7c1ec524dd5", 0.1) };
        let warhammer = Thing { wearable: true, rarity: "Uncommon".into(), ..thing("GOB_GoblinKing_Warhammer_6e1c17ff-3399-4193-bf2f-a7c1ec524dd5", 2.7) };
        let spare_sword = Thing { wearable: true, rarity: "Common".into(), ..thing("WPN_HUM_Greatsword_A_0_6e1c17ff-3399-4193-bf2f-a7c1ec524dd5", 2.7) };
        assert!(!unread.spare() && !unread.sellable(), "a book unread is read first");
        assert!(read.spare() && read.sellable(), "a book read goes to a trader");
        assert!(letter.spare() && !letter.sellable(), "a letter read may be the quest's: to the camp, not to a trader");
        assert!(towels.spare() && towels.sellable(), "decoration is dead weight whatever it weighs");
        assert!(rotten.spare() && rotten.sellable(), "a rotten meal is none to eat or keep");
        assert!(!note.spare() && !note.sellable(), "the story's own is never trash");
        assert!(warhammer.magic() && warhammer.spare() && !warhammer.sellable(), "a magic thing nobody wears is sent off but never sold");
        assert!(!spare_sword.magic() && spare_sword.sellable(), "a plain one is sold");
    }
}
