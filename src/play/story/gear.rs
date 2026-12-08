//! Gear: the party wears the best armour it carries.
//!
//! What the fallen carried goes to the host ([`super::loot`]); among it is armour better than what a party member
//! wears (a githyanki's half plate against a barbarian's bare skin). After a looting, out of a fight, each body
//! armour the host carries is offered to the party member it protects most (one who is proficient with it, as the
//! game tells), who puts it on as a player drags it onto the character; the armours nobody wants are sent to the
//! camp's chest, as a player sends them, so the host does not end up too laden to walk.
//!
//! In the shadow-cursed lands the host also carries a lit torch ([`light`]): the curse takes whoever stands in the
//! dark (its harm doubles turn after turn), and spares the followers of one who carries a light. Until the party is
//! warded against it (Isobel's blessing, the pixie's), the host holds a torch in the weapon hand, one the party has
//! or the nearest of those lying about the land; once warded, or out of those lands, the best weapon goes back in
//! hand.
//!
//! What else is worn is seen to as well ([`wear`]): a helmet, a cloak, boots, gloves, an amulet, rings go on whoever
//! has nothing in that place, and a shield on the arm of those who cast from the back.
//!
//! Weapons are seen to likewise ([`arms`]): whoever stands with no weapon in hand, or with a worse one than the
//! host carries spare, is handed the best it is proficient with (to strike with, and to shoot with), as a player
//! drags it from pack to hand. How hard a weapon strikes is in the game's data too (`Weapon.txt`: its dice, what
//! it does in both hands, its enchantment).
//!
//! How well an armour protects is in the game's own data (`Stats/Generated/Data/Armor.txt` of each mod: an armour's
//! class, whether the wearer's dexterity adds to it and up to how much), read once from the game's packages
//! ([`crate::map::stats`]).

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{travel, walkthrough};
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::map::stats::{self, Stats};
use crate::play::{Player, Step};

/// The game's panel of the whole party's equipment and packs, and the key that opens and closes it.
const PANEL: (&str, &str) = ("PartyPanel", "tab");
/// How long the panel stays up after the last change made in it.
const PANEL_TIME: Duration = Duration::from_millis(1800);
/// How long a panel asked for is waited for before a change is made without it.
const PANEL_WAIT: Duration = Duration::from_secs(3);
/// How many times the panel's key is pressed to close it before it is left up.
const CLOSES: u32 = 6;
/// The windows that lie over the panel and take no key of its own: the menus close them.
const MODALS: [&str; 5] = ["Book", "RewardPanel", "MessageBox", "GenericMessageBox", "Dialog_box"];

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.gear");

/// The slot of body armour.
const BODY: &str = "Breast";
/// How long after a check the gear is not checked again.
const CHECK_EVERY: Duration = Duration::from_secs(20);
/// The tag torches carry.
const TORCH: &str = "TORCH_a8139e1a-c593-4e0b-88cd-f703f888db83";
/// The slot of the weapon held in the main hand, as the game numbers it.
const MAIN_HAND: i64 = 3;
/// The slot of the weapon shot with, as the game numbers it.
const RANGED_HAND: i64 = 5;
/// The slots of the weapon struck with, of the one shot with and of what the other hand holds, as the game names them.
const HANDS: (&str, &str, &str) = ("Melee Main Weapon", "Ranged Main Weapon", "Melee Offhand Weapon");
/// How much more a weapon must do with a blow, on average, to be worth changing for.
const BETTER: f64 = 0.4;
/// What a point of a weapon's enchantment is worth in damage a blow (it lands more often, and harder).
const ENCHANTED: f64 = 1.5;
/// The level under the shadow curse.
const CURSED: &str = "SCL_Main_A";
/// The flags of what wards the whole party against the curse: Isobel's blessing, the pixie's.
const WARDS: [&str; 2] = ["HAV_TakingIsobel_Event_GiveOintment_efb6aed5-fd07-433b-b0c5-b980bf77bb2c", "GLO_Pixie_State_ShieldActive_1225b030-2183-4033-8bcd-819be1bb9e61"];
/// Torches lying about the cursed lands (the first by the road down from the Mountain Pass).
const TORCHES: [&str; 6] = [
    "S_SCL_PlunderedCaravan_Torch_000_19117299-2557-4517-a91a-831441a1e4c1",
    "S_SCL_PlunderedCaravan_Torch_001_4e552d2f-f30c-4d70-b952-df6ca3ce60d8",
    "S_SCL_PlunderedCaravan_Torch_002_74dcdeb4-4488-432d-9175-f574882b27ae",
    "S_SCL_PlunderedCaravan_Torch_003_68028ece-69ee-4dae-9b62-b97d4a324446",
    "S_SCL_GreedyOldWoman_Torch_000_4e003107-51f4-4bf9-921b-316085ce4d39",
    "S_SCL_HarpersDuty_Torch_000_5b8ee3f3-9fb6-4c0c-b9e2-b6a29a4e557f",
];
/// How close the host walks to a torch before picking it up.
const TAKE: f64 = 3.0;
/// How often what the host holds is looked at.
const LIGHT_EVERY: Duration = Duration::from_secs(3);
/// The null GUID (the owner of global flags).
const NULL_GUID: &str = "NULL_00000000-0000-0000-0000-000000000000";

/// A body armour, as the game's data describes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Armour {
    /// its armour class
    class: i64,
    /// whether the wearer's dexterity adds to it
    dexterity: bool,
    /// the most dexterity adds (None: all of it)
    cap: Option<i64>,
    /// whether it is no armour at all (clothes: what protects the unarmoured applies)
    plain: bool,
}

impl Armour {
    /// The armour class of a wearer with this dexterity modifier (and this much more when wearing no armour).
    fn worn(&self, dexterity: i64, unarmoured: i64) -> i64 {
        let from_dexterity = if self.dexterity { self.cap.map_or(dexterity, |cap| dexterity.min(cap)) } else { 0 };
        self.class + from_dexterity + if self.plain { unarmoured } else { 0 }
    }
}

/// The body armours among the entries, by name.
fn armours(stats: &Stats) -> HashMap<String, Armour> {
    let mut out = HashMap::new();
    for name in stats.names() {
        if stats.field(name, "Slot") != Some(BODY) {
            continue;
        }
        let Some(class) = stats.field(name, "ArmorClass").and_then(|c| c.parse().ok()) else { continue };
        let dexterity = stats.field(name, "Armor Class Ability") == Some("Dexterity");
        let cap = stats.field(name, "Ability Modifier Cap").and_then(|c| c.parse().ok());
        let plain = stats.field(name, "ArmorType").is_none_or(|t| t == "None" || t == "Cloth");
        out.insert(name.clone(), Armour { class, dexterity, cap, plain });
    }
    out
}

/// The body armours of the game in `game_dir`, read from its packages.
fn load(game_dir: &Path) -> HashMap<String, Armour> {
    let out = armours(&stats::read(game_dir, &["Armor.txt"]));
    log_info!(LOG, "{} body armours in the game's data", out.len());
    out
}

/// A weapon, as the game's data describes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weapon {
    /// what a blow of it does on average, held in one hand
    one: f64,
    /// what a blow of it does held in both hands (a versatile weapon's more; a two-handed weapon's only way)
    both: f64,
    /// whether it takes both hands
    two_handed: bool,
    /// whether it shoots
    ranged: bool,
}

impl Weapon {
    /// What a blow of it does in the hand of one whose other hand is `free` or not (None: it cannot be held so).
    fn blow(&self, free: bool) -> Option<f64> {
        match (free, self.two_handed) {
            (true, _) => Some(self.both),
            (false, false) => Some(self.one),
            (false, true) => None,
        }
    }
}

/// What dice written as the data writes them (`2d6`, `1d8+1`) come to on average.
fn dice(text: &str) -> Option<f64> {
    let (rolls, more) = text.split_once('+').map_or((text, 0.0), |(d, k)| (d, k.trim().parse().unwrap_or(0.0)));
    let (n, sides) = rolls.trim().split_once('d')?;
    let (n, sides): (f64, f64) = (n.parse().ok()?, sides.parse().ok()?);
    Some(n * (sides + 1.0) / 2.0 + more)
}

/// The weapons among the entries, by name (what the story lends for a quest and a torch are none).
fn weapons(stats: &Stats) -> HashMap<String, Weapon> {
    let mut out = HashMap::new();
    for name in stats.names() {
        let ranged = match stats.field(name, "Slot") {
            Some(slot) if slot == HANDS.0 => false,
            Some(slot) if slot == HANDS.1 => true,
            _ => continue,
        };
        let properties = stats.field(name, "Weapon Properties").unwrap_or_default();
        let Some(damage) = stats.field(name, "Damage").and_then(dice) else { continue };
        if name.starts_with("Quest_") || name.starts_with('_') || properties.contains("Torch") {
            continue;
        }
        let boosts = stats.field(name, "DefaultBoosts").unwrap_or_default();
        let enchantment: f64 = boosts.split_once("WeaponEnchantment(").and_then(|(_, rest)| rest.split(')').next()).and_then(|n| n.parse().ok()).unwrap_or(0.0);
        let one = damage + ENCHANTED * enchantment;
        let both = stats.field(name, "VersatileDamage").and_then(dice).map_or(one, |d| d + ENCHANTED * enchantment);
        out.insert(name.clone(), Weapon { one, both, two_handed: properties.contains("Twohanded"), ranged });
    }
    out
}

/// What the gear remembers.
#[derive(Debug, Clone, Default)]
pub struct Gear {
    /// the game's body armours, once read
    armours: Option<HashMap<String, Armour>>,
    /// the game's weapons, once read
    weapons: Option<HashMap<String, Weapon>>,
    /// when the party's weapons were last seen to
    armed: Option<Instant>,
    /// when what else the party wears (helmets, rings, shields ...) was last seen to
    worn: Option<Instant>,
    /// whether the host got new things to look through
    pub check: bool,
    /// when gems were last set in an altar's sockets
    socketed: Option<Instant>,
    /// when the gear was last checked
    checked: Option<Instant>,
    /// when what the host holds was last looked at
    lit: Option<Instant>,
    /// whether the host is on its way to a torch lying about
    fetching: bool,
    /// the weapon the host held before it took a torch in hand
    stowed: Option<String>,
    /// whether what the host holds was seen to be a whole weapon
    whole: bool,
    /// whether the game's panel of the party's equipment is up
    pub(crate) panel_up: bool,
    /// how many times the panel was closed with its key while it stayed up
    closes: u32,
    /// when that panel was last asked for (its key pressed to open it)
    asked: Option<Instant>,
    /// when a change of equipment was last about to be made
    wanted: Option<Instant>,
    /// when the panel's key was last pressed to close it
    closing: Option<Instant>,
}

impl Gear {
    /// A game was loaded: what the party holds is what it held when the game was saved, and is seen to afresh.
    pub fn loaded(&mut self) {
        self.armed = None;
        self.worn = None;
        self.checked = None;
    }
}

/// An integer a query answers at `at`.
fn int(player: &Player, query: &str, args: &[Value], at: usize) -> Result<Option<i64>, BridgeError> {
    Ok(player.bridge.query(query, args)?.and_then(|a| a.get(at).and_then(Value::as_i64)))
}

/// A string a query answers at `at`.
fn text(player: &Player, query: &str, args: &[Value], at: usize) -> Result<Option<String>, BridgeError> {
    Ok(player.bridge.query(query, args)?.and_then(|a| a.get(at).and_then(Value::as_str).map(str::to_string)).filter(|s| !s.is_empty()))
}

/// An ability's modifier.
fn modifier(player: &Player, who: &str, ability: &str) -> Result<i64, BridgeError> {
    Ok((int(player, "GetAbility", &[json!(who), json!(ability), Value::Null], 2)?.unwrap_or(10) - 10).div_euclid(2))
}

/// Whether `item` is a torch.
fn torch(player: &Player, item: &str) -> Result<bool, BridgeError> {
    Ok(int(player, "IsTagged", &[json!(item), json!(TORCH), Value::Null], 2)? == Some(1))
}

/// Keeps a lit torch in the host's hand while the party walks the shadow-cursed lands unwarded, and the best weapon
/// there otherwise; the step, or None when the right thing is in hand.
pub fn light(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.story.gear.lit.is_some_and(|t| t.elapsed() < LIGHT_EVERY) {
        // (On its way to a torch: nothing else is ordered meanwhile, or the two walks undo each other while the
        // curse eats at the party.)
        return Ok(player.story.gear.fetching.then(|| Step::Waited("walking to a torch".into())));
    }
    player.story.gear.lit = Some(Instant::now());
    player.story.gear.fetching = false;
    let mut need = player.state.level.as_deref() == Some(CURSED);
    if need {
        for ward in WARDS {
            need &= !(player.state.flags.contains(ward) || player.bridge.flag(ward, NULL_GUID)?);
        }
    }
    let held = text(player, "GetEquippedWeapon", &[json!(host), Value::Null], 1)?;
    let lit = match &held {
        Some(item) => torch(player, item)?,
        None => false,
    };
    if need == lit && player.story.gear.whole {
        return Ok(None);
    }
    let carried = player.bridge.inventory(host)?;
    if need == lit {
        // (Looked at once a run: a broken thing in hand, put there by an older choice of the bot's, is no weapon.)
        player.story.gear.whole = true;
        let broken = held.as_ref().is_some_and(|h| carried.iter().any(|c| crate::bridge::osi::same(c, h) && c.contains("Broken")));
        if need || !broken {
            return Ok(None);
        }
    }
    if need {
        // A torch the host carries, else the nearest of those lying about.
        for item in &carried {
            if torch(player, item)? {
                // (What it held is remembered: back in hand once the torch is put away.)
                player.story.gear.stowed = held.clone();
                log_info!(LOG, "the host lights a torch against the shadow curse");
                player.bridge.call("Equip", &[json!(host), json!(item), json!(0), json!(0), json!(1)])?;
                return Ok(Some(Step::Acted("lit a torch".into())));
            }
        }
        let mut nearest: Option<(f64, &str)> = None;
        for lying in TORCHES {
            if let Some(d) = player.bridge.distance(host, lying)? {
                if nearest.is_none_or(|(best, _)| d < best) {
                    nearest = Some((d, lying));
                }
            }
        }
        let Some((d, lying)) = nearest else { return Ok(None) };
        if d > TAKE || super::travel::behind_a_door(player, host, lying)? {
            // (A walk under way is left to go on; one that ended or stalled is ordered afresh. Nor is a torch behind a closed door taken
            // from here: the engine would put the host through it.)
            super::travel::walking(player, host)?;
            player.story.gear.fetching = super::travel::hop(player, host, lying, "a torch against the shadows")?;
            return Ok(player.story.gear.fetching.then(|| Step::Acted("walking to a torch".into())));
        }
        log_info!(LOG, "the host picks up the torch {lying}");
        player.bridge.call("Pickup", &[json!(host), json!(lying), json!("bg3bot_take"), json!(1)])?;
        return Ok(Some(Step::Acted("picked up a torch".into())));
    }
    // Warded, or out of the cursed lands: the weapon the host held before the torch back in hand; where that is not
    // known (the bot was started since), the dearest whole weapon the host carries and is proficient with.
    if let Some(weapon) = player.story.gear.stowed.take().filter(|w| carried.iter().any(|c| crate::bridge::osi::same(c, w))) {
        log_info!(LOG, "the host puts the torch away for {weapon}, which it held before");
        player.bridge.call("Equip", &[json!(host), json!(weapon), json!(0), json!(0), json!(1)])?;
        return Ok(Some(Step::Acted("took the weapon back in hand".into())));
    }
    let mut best: Option<(i64, &String)> = None;
    for item in &carried {
        // (A broken thing is no weapon, whatever it would fetch.)
        if int(player, "GetEquipmentSlotForItem", &[json!(item), Value::Null], 1)? != Some(MAIN_HAND) || torch(player, item)? || item.contains("Broken") {
            continue;
        }
        let worth = int(player, "ItemGetGoldValue", &[json!(item), Value::Null], 1)?.unwrap_or(0);
        if best.is_none_or(|(w, _)| worth > w) && int(player, "IsProficientWith", &[json!(host), json!(item), Value::Null], 2)? == Some(1) {
            best = Some((worth, item));
        }
    }
    let Some((_, weapon)) = best else { return Ok(None) };
    log_info!(LOG, "the host puts the torch away for {weapon}");
    player.bridge.call("Equip", &[json!(host), json!(weapon), json!(0), json!(0), json!(1)])?;
    Ok(Some(Step::Acted("took the weapon back in hand".into())))
}

/// The stat names of `items`, asked of the game in one go (None for what has none).
fn stat_names(player: &Player, items: &[String]) -> Result<Vec<Option<String>>, BridgeError> {
    let mut out = Vec::with_capacity(items.len());
    for chunk in items.chunks(200) {
        let asks: Vec<Value> = chunk.iter().map(|item| json!({ "query": "GetStatString", "args": [item, null] })).collect();
        let answers = player.bridge.batch(&asks)?;
        out.extend((0..chunk.len()).map(|i| answers.get(i).and_then(|a| a.pointer("/args/1")).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)));
    }
    Ok(out)
}

/// What `query` (one that takes an item and answers one number) says of each of `items`, asked of the game in a
/// few requests (a pack after a land's looting holds a hundred things and more: asked about one by one, the host
/// stood still for ten seconds after every looting).
fn numbers(player: &Player, query: &str, items: &[String]) -> Result<Vec<Option<i64>>, BridgeError> {
    let mut out = Vec::with_capacity(items.len());
    for chunk in items.chunks(200) {
        let asks: Vec<Value> = chunk.iter().map(|item| json!({ "query": query, "args": [item, null] })).collect();
        let answers = player.bridge.batch(&asks)?;
        out.extend((0..chunk.len()).map(|i| answers.get(i).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64)));
    }
    Ok(out)
}

/// Whether the game's panel of the whole party's equipment is up, for a change of equipment to be made in it as a
/// player makes one (who opens it, and sees what goes where). Not up, it is asked for with its key and the change
/// waits a look or two (false); one that does not come up in [`PANEL_WAIT`] is done without.
pub(crate) fn shown(player: &mut Player) -> Result<bool, BridgeError> {
    player.story.gear.wanted = Some(Instant::now());
    if player.story.gear.panel_up {
        // (Up for a moment before anything is changed in it: it is on show.)
        return Ok(player.seen(PANEL.0));
    }
    match player.story.gear.asked {
        Some(asked) => Ok(asked.elapsed() > PANEL_WAIT),
        None => {
            player.story.gear.asked = Some(Instant::now());
            player.bridge.input(&json!([{ "key": PANEL.1 }]))?;
            Ok(false)
        }
    }
}

/// Keeps the game's panel of the party's equipment: noted as up or not, left up while changes are made in it, and
/// closed with its key a moment after the last. The step, or None when there is nothing to do about it.
pub fn panel(player: &mut Player, screen: &crate::bridge::ui::Screen) -> Result<Option<Step>, BridgeError> {
    // (A window opened over it takes no key: it is closed first, by the menus' own handling of it.)
    if MODALS.iter().any(|w| screen.has_widget(w)) {
        return Ok(None);
    }
    let up = screen.has_widget(PANEL.0);
    let seen = player.seen(PANEL.0);
    let gear = &mut player.story.gear;
    gear.panel_up = up;
    if !up {
        gear.closes = 0;
        if gear.asked.is_some_and(|t| t.elapsed() > PANEL_WAIT * 2) {
            gear.asked = None;
        }
        return Ok(None);
    }
    gear.asked = None;
    if gear.wanted.is_some_and(|t| t.elapsed() < PANEL_TIME) {
        return Ok(None);
    }
    if !seen {
        // (On show for a moment before it is closed.)
        return Ok(Some(Step::Waited("the party's panel is on show".into())));
    }
    if gear.closing.is_none_or(|t| t.elapsed() > PANEL_WAIT) {
        // (A panel that stays up after a few tries is left: the game goes on under it, and what shuts it is another's.)
        gear.closes += 1;
        if gear.closes > CLOSES {
            return Ok(None);
        }
        gear.closing = Some(Instant::now());
        player.bridge.input(&json!([{ "key": PANEL.1 }]))?;
        return Ok(Some(Step::Acted("closed the party's panel".into())));
    }
    Ok(Some(Step::Waited("the party's panel is closing".into())))
}

impl Gear {
    /// Whether the weapons or what else is worn were seen to since `since`.
    pub(crate) fn seen_to_since(&self, since: Instant) -> bool {
        [self.armed, self.worn].iter().any(|at| at.is_some_and(|at| at >= since))
    }
}

/// Asks in one request what every slot of every member holds, which the passes over the gear ask one slot at a time
/// (each a wait for the story's tick: forty of them stood the party for two seconds).
fn foresee_slots(player: &Player, members: &[String]) -> Result<(), BridgeError> {
    let slots = [HANDS.0, HANDS.1, HANDS.2, BODY].into_iter().chain(WORN.iter().flat_map(|(_, names)| names.iter().copied()));
    let asks: Vec<(&str, Vec<Value>)> = slots.flat_map(|slot| members.iter().map(move |m| ("GetEquippedItem", vec![json!(m), json!(slot), Value::Null]))).collect();
    player.bridge.ask_ahead(&asks)
}

/// Sees to the party's weapons: each member, for the hand it strikes with and for the one it shoots with, takes the
/// best weapon the host carries spare that it is proficient with, when that is better than what it holds (or it
/// holds none: a fighter disarmed fights with its fists); what it held goes back to the host's pack. The step, or
/// None when nobody changed weapons.
pub fn arms(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    // (Once when the bot starts, then after each looting.)
    let due = player.story.gear.check || player.story.gear.armed.is_none();
    if !due || player.story.gear.armed.is_some_and(|t| t.elapsed() < CHECK_EVERY) {
        return Ok(None);
    }
    player.story.gear.armed = Some(Instant::now());
    if player.story.gear.weapons.is_none() {
        let read = player.travel.chart.maps.game_dir.as_deref().map(|dir| weapons(&stats::read(dir, &["Weapon.txt"]))).unwrap_or_default();
        log_info!(LOG, "{} weapons in the game's data", read.len());
        player.story.gear.weapons = Some(read);
    }
    let Some(known) = player.story.gear.weapons.clone() else { return Ok(None) };
    // The whole weapons the party carries that nobody holds: the host's are anybody's to take, a companion's own
    // are its own (a hireling comes with an axe in its pack and a hatchet in hand).
    let members = super::party(player)?;
    let mut spare: Vec<(String, Weapon, String)> = Vec::new();
    for owner in &members {
        let carried = player.bridge.inventory(owner)?;
        let (stats_of, worn, slots) = (stat_names(player, &carried)?, numbers(player, "IsEquipped", &carried)?, numbers(player, "GetEquipmentSlotForItem", &carried)?);
        for (i, item) in carried.iter().enumerate() {
            let Some(weapon) = stats_of[i].as_ref().and_then(|stat| known.get(stat).copied()) else { continue };
            // (Nor is what the story needs as it is: the Spear of Night is carried, not fought with.)
            if !wearable_by_name(item) || worn[i] == Some(1) || walkthrough::needed(item) {
                continue;
            }
            // (What the story lends the party is no weapon, whatever hand it goes in.)
            if slots[i] == Some(if weapon.ranged { RANGED_HAND } else { MAIN_HAND }) {
                spare.push((item.clone(), weapon, owner.clone()));
            }
        }
    }
    if spare.is_empty() {
        return Ok(None);
    }
    let held_by_host = text(player, "GetEquippedWeapon", &[json!(host), Value::Null], 1)?;
    let lit = match &held_by_host {
        Some(item) => torch(player, item)?,
        None => false,
    };
    let mut changed = 0;
    foresee_slots(player, &members)?;
    for member in members {
        for ranged in [false, true] {
            // (The host's striking hand is the torch's while it walks the dark: see `light`.)
            if !ranged && same(&member, host) && (lit || player.story.gear.stowed.is_some()) {
                continue;
            }
            let slot = if ranged { HANDS.1 } else { HANDS.0 };
            let held = text(player, "GetEquippedItem", &[json!(member), json!(slot), Value::Null], 2)?;
            // (A shield on the arm leaves one hand for the weapon struck with; a bow is drawn with both all the same.)
            let free = ranged || text(player, "GetEquippedItem", &[json!(member), json!(HANDS.2), Value::Null], 2)?.is_none();
            // (One the story needs as it is, held already, is put back for any other.)
            let now = match &held {
                Some(item) if walkthrough::needed(item) => 0.0,
                Some(item) => stat_names(player, std::slice::from_ref(item))?.pop().flatten().and_then(|stat| known.get(&stat).and_then(|w| w.blow(free))).unwrap_or(0.0),
                None => 0.0,
            };
            let mut best: Option<(f64, usize)> = None;
            for (i, (item, weapon, owner)) in spare.iter().enumerate() {
                let Some(blow) = weapon.blow(free).filter(|_| weapon.ranged == ranged && (same(owner, host) || same(owner, &member))) else { continue };
                if blow >= now + BETTER && best.is_none_or(|(b, _)| blow > b) && int(player, "IsProficientWith", &[json!(member), json!(item), Value::Null], 2)? == Some(1) {
                    best = Some((blow, i));
                }
            }
            let Some((blow, i)) = best else { continue };
            if !shown(player)? {
                // (Made in the party's panel, as a player makes it: once that is up.)
                player.story.gear.armed = None;
                return Ok(Some(Step::Acted("opening the party's panel".into())));
            }
            let (item, _, owner) = spare.remove(i);
            log_info!(LOG, "{member} takes {item} in hand to {} with ({blow:.1} a blow, from {now:.1})", if ranged { "shoot" } else { "strike" });
            if !same(&member, &owner) {
                player.bridge.call("ToInventory", &[json!(item), json!(member), json!(1), json!(0), json!(0)])?;
            }
            player.bridge.call("Equip", &[json!(member), json!(item), json!(0), json!(0), json!(1)])?;
            if let Some(old) = held.filter(|_| !same(&member, host)) {
                // (What it held goes back to the host's pack, for whoever it may serve.)
                player.bridge.call("ToInventory", &[json!(old), json!(host), json!(1), json!(0), json!(0)])?;
            }
            changed += 1;
        }
    }
    Ok((changed > 0).then(|| Step::Acted("took better weapons in hand".into())))
}

/// The places a party member wears something beside its armour and its weapons: the game's number for each (what
/// `GetEquipmentSlotForItem` answers) and the names it is asked by (a ring goes on either hand).
const WORN: [(i64, &[&str]); 6] = [(0, &["Helmet"]), (2, &["Cloak"]), (9, &["Boots"]), (10, &["Gloves"]), (11, &["Amulet"]), (7, &["Ring", "Ring2"])];
/// What is carried and never put on, by what its name holds: the hag's masks (they take the wearer's mind), the monk's
/// amulets (madness), the Gondians' collar (the story blows its wearer up), the crown, rings, cloaks and amulets that
/// harm their wearer or are a quest's, and lockets, which are somebody's keepsake (one was put on a companion).
const NEVER_WORN: [&str; 17] = [
    "hagmask",
    "hag_mask",
    "monkamulet",
    "sentientamulet",
    "explodingcollar",
    "petcollar",
    "crown_karsus",
    "riskyattack",
    "wetcloak",
    "minotaur_beltamulet",
    "amulet_of_bhaal",
    "bhaalamulet",
    "merregonmask",
    "orin_teleportring",
    "locket",
    "cursed",
    "idol",
];

/// Whether `item` may be put on.
fn wearable_by_name(item: &str) -> bool {
    let name = item.to_lowercase();
    !item.contains("Broken") && !NEVER_WORN.iter().any(|never| name.contains(never))
}

/// The game's number for what the hand that holds no weapon carries: a shield.
const SHIELD_HAND: i64 = 4;

/// Whether `who` wears or holds nothing in the place the game names `slot`.
fn bare(player: &Player, who: &str, slot: &str) -> Result<bool, BridgeError> {
    Ok(text(player, "GetEquippedItem", &[json!(who), json!(slot), Value::Null], 2)?.is_none())
}

/// Puts on what the host carries that somebody has nothing in the place of: a helmet, a cloak, boots, gloves, an
/// amulet, rings (what the fallen wore is often worth wearing, and all of it lay in the host's pack until it was
/// sold or sent off), the dearest first, on whoever is proficient with it; and a shield on the arm of those who
/// cast from the back, when the hand is free and the weapon in the other takes one hand. The step, or None when
/// nobody put anything on.
pub fn wear(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    // (Once when the bot starts, then after each looting.)
    let due = player.story.gear.check || player.story.gear.worn.is_none();
    if !due || player.story.gear.worn.is_some_and(|t| t.elapsed() < CHECK_EVERY) {
        return Ok(None);
    }
    player.story.gear.worn = Some(Instant::now());
    let carried = player.bridge.inventory(host)?;
    let (slots, in_use, worth) = (numbers(player, "GetEquipmentSlotForItem", &carried)?, numbers(player, "IsEquipped", &carried)?, numbers(player, "ItemGetGoldValue", &carried)?);
    let wearable = numbers(player, "IsEquipable", &carried)?;
    // What the host carries spare for each place, the dearest first (what is worth more protects more, as a rule).
    let mut spare: Vec<(i64, i64, String)> = Vec::new();
    for (i, item) in carried.iter().enumerate() {
        let Some(slot) = slots[i].filter(|s| *s == SHIELD_HAND || WORN.iter().any(|(n, _)| n == s)) else { continue };
        if in_use[i] != Some(1) && wearable[i] == Some(1) && wearable_by_name(item) {
            spare.push((slot, worth[i].unwrap_or(0), item.clone()));
        }
    }
    if spare.is_empty() {
        return Ok(None);
    }
    spare.sort_by_key(|(_, worth, _)| std::cmp::Reverse(*worth));
    let weapons = player.story.gear.weapons.clone().unwrap_or_default();
    let mut put_on = 0;
    let members = super::party(player)?;
    foresee_slots(player, &members)?;
    for member in members {
        // The places the member has nothing in: each of what is worn, and the shield arm of one who casts from
        // the back with a weapon for one hand (a striker keeps both hands on its weapon: what it does with them
        // ends a fight sooner than a shield lengthens it).
        let mut wants: Vec<(i64, &str)> = Vec::new();
        for (slot, names) in WORN {
            for name in names {
                if bare(player, &member, name)? {
                    wants.push((slot, name));
                }
            }
        }
        if crate::play::combat::tactics::caster(&member) && bare(player, &member, HANDS.2)? {
            let held = text(player, "GetEquippedItem", &[json!(member), json!(HANDS.0), Value::Null], 2)?;
            let two_handed = match &held {
                Some(item) => stat_names(player, std::slice::from_ref(item))?.pop().flatten().and_then(|stat| weapons.get(&stat).map(|w| w.two_handed)).unwrap_or(true),
                None => false,
            };
            if !two_handed {
                wants.push((SHIELD_HAND, HANDS.2));
            }
        }
        for (slot, name) in wants {
            let mut pick = None;
            for (i, (of, _, item)) in spare.iter().enumerate() {
                if *of == slot && int(player, "IsProficientWith", &[json!(member), json!(item), Value::Null], 2)? == Some(1) {
                    pick = Some(i);
                    break;
                }
            }
            let Some(i) = pick else { continue };
            if !shown(player)? {
                // (Made in the party's panel, as a player makes it: once that is up.)
                player.story.gear.worn = None;
                return Ok(Some(Step::Acted("opening the party's panel".into())));
            }
            let (_, worth, item) = spare.remove(i);
            log_info!(LOG, "{member} puts on {item} ({name}: it wore nothing there; worth {worth} gold)");
            if !same(&member, host) {
                player.bridge.call("ToInventory", &[json!(item), json!(member), json!(1), json!(0), json!(0)])?;
            }
            player.bridge.call("Equip", &[json!(member), json!(item), json!(0), json!(0), json!(1)])?;
            put_on += 1;
        }
    }
    Ok((put_on > 0).then(|| Step::Acted("put on what the party carried spare".into())))
}

/// Puts the best armour the host carries on whoever it protects most; the step, or None when there is nothing to do.
pub fn step(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    // (Once when the bot starts, then after each looting.)
    let due = player.story.gear.check || player.story.gear.checked.is_none();
    if !due || player.story.gear.checked.is_some_and(|t| t.elapsed() < CHECK_EVERY) {
        return Ok(None);
    }
    player.story.gear.check = false;
    player.story.gear.checked = Some(Instant::now());
    if player.story.gear.armours.is_none() {
        let read = player.travel.chart.maps.game_dir.as_deref().map(load).unwrap_or_default();
        player.story.gear.armours = Some(read);
    }
    let Some(known) = player.story.gear.armours.clone() else { return Ok(None) };
    // The body armours the host carries and nobody wears.
    let mut spare: Vec<(String, Armour)> = Vec::new();
    let carried = player.bridge.inventory(host)?;
    let (stats_of, worn) = (stat_names(player, &carried)?, numbers(player, "IsEquipped", &carried)?);
    for (i, item) in carried.into_iter().enumerate() {
        if worn[i] == Some(1) || !wearable_by_name(&item) {
            continue;
        }
        if let Some(armour) = stats_of[i].as_ref().and_then(|stat| known.get(stat).copied()) {
            spare.push((item, armour));
        }
    }
    if spare.is_empty() {
        return Ok(None);
    }
    // What each party member wears now.
    let mut wearers: Vec<(String, i64, i64, i64)> = Vec::new();
    for member in super::party(player)? {
        let dexterity = modifier(player, &member, "Dexterity")?;
        let barbarian = int(player, "HasPassive", &[json!(member), json!("UnarmouredDefence_Barbarian"), Value::Null], 2)? == Some(1);
        let unarmoured = if barbarian { modifier(player, &member, "Constitution")?.max(0) } else { 0 };
        let worn = match text(player, "GetEquippedItem", &[json!(member), json!(BODY), Value::Null], 2)? {
            Some(item) => text(player, "GetStatString", &[json!(item), Value::Null], 1)?.and_then(|stat| known.get(&stat).copied()),
            None => None,
        };
        let now = worn.map_or(10 + dexterity + unarmoured, |a| a.worn(dexterity, unarmoured));
        wearers.push((member, dexterity, unarmoured, now));
    }
    spare.sort_by_key(|(_, a)| std::cmp::Reverse(a.class));
    let mut dressed = 0;
    for (item, armour) in spare {
        let mut best: Option<(i64, usize)> = None;
        for (i, (member, dexterity, unarmoured, now)) in wearers.iter().enumerate() {
            let gain = armour.worn(*dexterity, *unarmoured) - now;
            if gain >= 1 && best.is_none_or(|(g, _)| gain > g) && int(player, "IsProficientWith", &[json!(member), json!(item), Value::Null], 2)? == Some(1) {
                best = Some((gain, i));
            }
        }
        match best {
            Some((gain, i)) => {
                if !shown(player)? {
                    // (Made in the party's panel, as a player makes it: once that is up.)
                    player.story.gear.check = true;
                    player.story.gear.checked = None;
                    return Ok(Some(Step::Acted("opening the party's panel".into())));
                }
                let member = wearers[i].0.clone();
                log_info!(LOG, "{member} puts on {item} (armour class {} to {})", wearers[i].3, wearers[i].3 + gain);
                if !same(&member, host) {
                    player.bridge.call("ToInventory", &[json!(item), json!(member), json!(1), json!(0), json!(0)])?;
                }
                player.bridge.call("Equip", &[json!(member), json!(item), json!(0), json!(0), json!(1)])?;
                wearers[i].3 += gain;
                dressed += 1;
            }
            None => {
                // Nobody is better off in it: to the camp's chest, off the host's back.
                player.bridge.call("SendToCampChest", &[json!(item), json!(host)])?;
            }
        }
    }
    Ok((dressed > 0).then(|| Step::Acted("put on better armour".into())))
}

/// How close to an altar the one who fills its sockets stands.
const SOCKET_NEAR: f64 = 2.5;
/// How close will do where no way leads nearer.
const SOCKET_FAR: f64 = 4.0;
/// How long a socket filled is given to tell the story of it.
const SOCKET_PACE: Duration = Duration::from_secs(6);

/// Puts `count` of the `gems` the party carries into an altar's sockets: `who` walks right up to the altar with the
/// gems in its own pack (handed over by whoever carries them, as a player drags them from pack to pack) and sets
/// them in. (The game's window for it takes the gems by a drag; what the drag ends in is what is done here: the
/// story is told the gems were set in the altar, as the game tells it, and the gems are gone from the pack.) The
/// step, or None when the party has too few gems.
pub fn socket(player: &mut Player, who: &str, name: &str, altar: &str, gems: &[&str], count: usize) -> Result<Option<Step>, BridgeError> {
    if player.story.gear.socketed.is_some_and(|t| t.elapsed() < SOCKET_PACE) {
        return Ok(Some(Step::Waited(format!("{name}: the gems are set in"))));
    }
    let mut held = Vec::new();
    for gem in gems {
        let owner = player.bridge.query("GetInventoryOwner", &[json!(gem), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_str).map(str::to_string));
        if let Some(owner) = owner.filter(|o| !o.is_empty() && !o.starts_with("NULL_")) {
            if player.bridge.in_party(&owner)? {
                held.push((*gem, owner));
            }
        }
    }
    if held.len() < count {
        log_info!(LOG, "{name}: the party has {} of the {count} gems {altar} takes", held.len());
        return Ok(None);
    }
    if !travel::walk_up(player, who, altar, SOCKET_NEAR, SOCKET_FAR, name)? {
        return Ok(Some(Step::Acted(format!("{name}: walking up to the altar"))));
    }
    held.truncate(count);
    for (gem, owner) in &held {
        if !same(owner, who) {
            log_info!(LOG, "{name}: {owner} hands {gem} to {who}");
            player.bridge.call("ToInventory", &[json!(gem), json!(who), json!(1), json!(0), json!(0)])?;
        }
    }
    let null = "NULL_00000000-0000-0000-0000-000000000000";
    let gem = |i: usize| held.get(i).map_or(null, |(g, _)| *g);
    log_info!(LOG, "{name}: {who} sets {} in {altar}", held.iter().map(|(g, _)| *g).collect::<Vec<_>>().join(", "));
    player.bridge.raise("Combined", &[json!(altar), json!(gem(0)), json!(gem(1)), json!(gem(2)), json!(null), json!(who), json!(gem(0))])?;
    // (The story takes the first gem out of the world itself; the others went into the altar with it.)
    for (gem, _) in held.iter().skip(1) {
        player.bridge.call("RequestDelete", &[json!(gem)])?;
    }
    player.story.gear.socketed = Some(Instant::now());
    Ok(Some(Step::Acted(format!("{name}: set the gems in"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weapons_are_weighed_by_their_dice_their_hands_and_their_enchantment() {
        let text = r#"
new entry "_BaseWeapon"
type "Weapon"
data "Damage" "1d4"
data "Slot" "Melee Main Weapon"

new entry "WPN_Greatsword"
using "_BaseWeapon"
data "Damage" "2d6"
data "Weapon Properties" "Twohanded;Heavy;Melee;Dippable"

new entry "WPN_Greatsword_1"
using "WPN_Greatsword"
data "DefaultBoosts" "WeaponEnchantment(1);WeaponProperty(Magical)"

new entry "WPN_Longsword"
using "_BaseWeapon"
data "Damage" "1d8"
data "VersatileDamage" "1d10"
data "Weapon Properties" "Versatile;Melee;Dippable"

new entry "WPN_Shortbow"
using "_BaseWeapon"
data "Damage" "1d6"
data "Slot" "Ranged Main Weapon"
data "Weapon Properties" "Ammunition;Twohanded;Dippable"

new entry "WPN_Torch"
using "_BaseWeapon"
data "Weapon Properties" "Melee;Dippable;Light;AddToHotbar;Torch"

new entry "Quest_GLO_Moonlantern"
using "_BaseWeapon"
"#;
        let mut stats = Stats::default();
        stats.parse(text);
        let known = weapons(&stats);
        assert_eq!(known.len(), 4, "a torch, a quest's lantern and the bare base are no weapons");
        assert_eq!((dice("2d6"), dice("1d8+1"), dice("sword")), (Some(7.0), Some(5.5), None));
        let (sword, magic, long, bow) = (known["WPN_Greatsword"], known["WPN_Greatsword_1"], known["WPN_Longsword"], known["WPN_Shortbow"]);
        assert_eq!((sword.blow(true), sword.blow(false)), (Some(7.0), None), "a two-handed sword is none for one with a shield");
        assert_eq!(magic.blow(true), Some(8.5));
        assert_eq!((long.blow(true), long.blow(false)), (Some(5.5), Some(4.5)), "a versatile sword does more in both hands");
        assert!(bow.ranged && !sword.ranged && bow.blow(true) == Some(3.5));
    }

    #[test]
    fn armours_are_read_with_what_they_are_using() {
        let text = r#"
new entry "_Body"
type "Armor"
data "Slot" "Breast"
data "ArmorType" "None"
data "Armor Class Ability" "None"

new entry "ARM_Robe_Body"
type "Armor"
using "_Body"
data "ArmorClass" "10"
data "Armor Class Ability" "Dexterity"

new entry "ARM_HalfPlate_Body"
type "Armor"
using "_Body"
data "ArmorClass" "15"
data "ArmorType" "HalfPlate"
data "Armor Class Ability" "Dexterity"
data "Ability Modifier Cap" "2"

new entry "ARM_HalfPlate_Githyanki"
type "Armor"
using "ARM_HalfPlate_Body"
data "RootTemplate" "38c63f49-3c50-46d0-90d3-68b247542c36"

new entry "ARM_Boots_Leather"
type "Armor"
data "Slot" "Boots"
data "ArmorClass" "0"
"#;
        let mut stats = Stats::default();
        stats.parse(text);
        let known = armours(&stats);
        assert_eq!(known.len(), 3, "the body armours with a class: boots and the bare base are none");
        let plate = known["ARM_HalfPlate_Githyanki"];
        assert_eq!(plate, Armour { class: 15, dexterity: true, cap: Some(2), plain: false });
        let robe = known["ARM_Robe_Body"];
        // A barbarian of dexterity +1 and constitution +2: 13 in a robe, 16 in half plate; a nimble rogue (+4) gains less.
        assert_eq!((robe.worn(1, 2), plate.worn(1, 2)), (13, 16));
        assert_eq!((robe.worn(4, 0), plate.worn(4, 0)), (14, 17));
    }
}
