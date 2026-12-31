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
//! What else is worn is seen to as well ([`wear`]): the helmets, cloaks, boots, gloves, amulets and rings the party has spare go
//! on whoever each does the most for, by what the game's data say it does ([`worth`]), and shields on the arms of those who cast
//! from the back.
//!
//! In its camp the party has all that its chest holds to choose from too ([`in_camp`]), and whoever is of it there is dressed so.
//!
//! Weapons are seen to likewise ([`arms`]): whoever stands with no weapon in hand, or with a worse one than the
//! host carries spare, is handed the best it is proficient with (to strike with, and to shoot with), as a player
//! drags it from pack to hand. How hard a weapon strikes is in the game's data too (`Weapon.txt`: its dice, what
//! it does in both hands, its enchantment).
//!
//! How well an armour protects is in the game's own data (`Stats/Generated/Data/Armor.txt` of each mod: an armour's
//! class, whether the wearer's dexterity adds to it and up to how much), read once from the game's packages
//! ([`crate::map::stats`]).

pub(crate) mod bare;
mod chest;
pub(crate) mod forge;
mod kinds;
mod lay;
pub(in crate::play) mod market;
pub(crate) mod prizes;
mod wardrobe;
mod worth;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{travel, walkthrough};
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::map::stats;
use crate::play::trade::wishes;
use crate::play::{Player, Step};
pub(crate) use chest::by_the_chest;
pub(super) use chest::in_camp;
use chest::{hoard, take_out};
use kinds::{load, weapons, Armour, Weapon};
pub(crate) use lay::{drag_aside, kind_held, kinds_anew, lay_out, Laid};
pub(crate) use wardrobe::{betters, in_hand};
use worth::Gift;

/// The game's panel of the whole party's equipment and packs, and the key that opens and closes it.
const PANEL: (&str, &str) = ("PartyPanel", "tab");
/// How long the panel is given to close, the party standing, once its key was pressed.
const PANEL_SETTLE: Duration = Duration::from_millis(900);
/// How long the panel is given to close before its key is pressed again.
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
pub(crate) const HANDS: (&str, &str, &str) = ("Melee Main Weapon", "Ranged Main Weapon", "Melee Offhand Weapon");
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

/// What the gear remembers.
#[derive(Debug, Clone, Default)]
pub struct Gear {
    /// the game's body armours, once read
    armours: Option<HashMap<String, Armour>>,
    /// the game's weapons, once read
    weapons: Option<HashMap<String, Weapon>>,
    /// what each thing worn or held brings beside its class and its blow, once read
    gifts: Option<std::sync::Arc<HashMap<String, Gift>>>,
    /// what the camp's chest holds to wear and to fight with (each thing and its name in the data), and when it was looked through
    hoard: Option<(Instant, Vec<(String, String)>)>,
    /// who was of the party when it was last dressed from the camp's chest, and how often it was since it came to camp
    dressed: (Vec<String>, u32),
    /// since when the party is in its camp
    camped: Option<Instant>,
    /// who was of the party and how many things lay in the camp's chest when it was last looked through: nothing new in it, it is not walked to
    seen_through: Option<(Vec<String>, usize)>,
    /// since when the host walks up to the camp's chest in this stay
    to_chest: Option<Instant>,
    /// what was sent to the camp's chest to learn which chest it is
    sent: Option<String>,
    /// when the party's weapons were last seen to
    armed: Option<Instant>,
    /// when what else the party wears (helmets, rings, shields ...) was last seen to
    worn: Option<Instant>,
    /// whether the host got new things to look through
    pub check: bool,
    /// when gems were last set in an altar's sockets
    socketed: Option<Instant>,
    /// what is being laid where the story wants it
    laid: Option<lay::Laying>,
    /// the party's things by kind (a part of their templates' names), each with the thing found of it and when it was looked for
    pub(super) kinds: HashMap<String, (Instant, Option<String>)>,
    /// how many times a second blade was put in somebody's other hand since the bot started (see [`wardrobe::second_blade`])
    seconds: u32,
    /// what is known of the best pieces of equipment to be had
    prizes: prizes::Prizes,
    /// what is known of the Adamantine Forge
    pub(crate) forge: forge::Forge,
    /// when the gear was last checked
    checked: Option<Instant>,
    /// when what the host holds was last looked at
    lit: Option<Instant>,
    /// whether the host is on its way to a torch lying about
    fetching: bool,
    /// the weapon the host held before it took a torch in hand
    stowed: Option<String>,
    /// whether the host holds a torch nobody needs, for want of any other weapon in its pack
    torch_only: bool,
    /// whether what the host holds was seen to be a whole weapon
    whole: bool,
    /// whether the game's panel of the party's equipment is up
    pub(crate) panel_up: bool,
    /// how many times the panel was closed with its key while it stayed up
    closes: u32,
    /// when the panel's key was last pressed to close it
    closing: Option<Instant>,
    /// whose body armour was taken off for what is done bare-chested, and which (see [`bare`])
    pub(crate) bared: Option<(String, String)>,
}

impl Gear {
    /// A game was loaded: what the party holds is what it held when the game was saved, and is seen to afresh.
    pub fn loaded(&mut self) {
        self.anew();
        self.dressed = (Vec::new(), 0);
        self.bared = None;
    }

    /// What the party wears and holds is all looked at again.
    pub(in crate::play) fn anew(&mut self) {
        self.armed = None;
        self.worn = None;
        self.checked = None;
        self.hoard = None;
    }
}

/// An integer a query answers at `at`.
fn int(player: &Player, query: &str, args: &[Value], at: usize) -> Result<Option<i64>, BridgeError> {
    Ok(player.bridge.query(query, args)?.and_then(|a| a.get(at).and_then(Value::as_i64)))
}

/// A string a query answers at `at`.
pub(crate) fn text(player: &Player, query: &str, args: &[Value], at: usize) -> Result<Option<String>, BridgeError> {
    Ok(player.bridge.query(query, args)?.and_then(|a| a.get(at).and_then(Value::as_str).map(str::to_string)).filter(|s| !s.is_empty()))
}

/// An ability's modifier.
fn modifier(player: &Player, who: &str, ability: &str) -> Result<i64, BridgeError> {
    Ok((int(player, "GetAbility", &[json!(who), json!(ability), Value::Null], 2)?.unwrap_or(10) - 10).div_euclid(2))
}

/// Whether `item` is a torch, one a hand can hold. (Nere's broken moonlantern bears the tag too: it was "lit" every three seconds, the
/// true torch further down the pack, and the lead died of the shadow curse four times over, 2026-12-23.)
fn torch(player: &Player, item: &str) -> Result<bool, BridgeError> {
    Ok(int(player, "IsTagged", &[json!(item), json!(TORCH), Value::Null], 2)? == Some(1) && int(player, "IsEquipable", &[json!(item), Value::Null], 1)? == Some(1))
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
    // (Nothing in its pack to take in hand for the torch: asked of a hundred things at every step, the Dark Urge's fights went with it, a second and more a step,
    // 2026-12-23. The choice of weapons, which has the camp's chest and everybody's packs to choose from, finds it one.)
    player.story.gear.torch_only &= lit && !need;
    if need == lit && player.story.gear.whole || player.story.gear.torch_only {
        return Ok(None);
    }
    // (Nor is one put away that the objective strikes with: the Torch of Revocation went into the pack and out of it again before the cursed portrait, 2026-12-28.)
    if !need && player.story.current().zip(held.as_deref()).is_some_and(|(o, held)| super::strikes::struck_by(&o.goal, held)) {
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
                // (What it strikes with, not the bow it may have drawn: a crossbow was "taken back" for the torch and the torch stayed, 2026-12-25.)
                player.story.gear.stowed = text(player, "GetEquippedItem", &[json!(host), json!(HANDS.0), Value::Null], 2)?;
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
    for (item, slot) in carried.iter().zip(numbers(player, "GetEquipmentSlotForItem", &carried)?) {
        // (A broken thing is no weapon, whatever it would fetch.)
        if slot != Some(MAIN_HAND) || torch(player, item)? || item.contains("Broken") {
            continue;
        }
        let worth = int(player, "ItemGetGoldValue", &[json!(item), Value::Null], 1)?.unwrap_or(0);
        if best.is_none_or(|(w, _)| worth > w) && int(player, "IsProficientWith", &[json!(host), json!(item), Value::Null], 2)? == Some(1) {
            best = Some((worth, item));
        }
    }
    let Some((_, weapon)) = best else {
        log_info!(LOG, "the host holds a torch it has no need of, and has no weapon in its pack: one is chosen for it");
        player.story.gear.torch_only = true;
        player.story.gear.check = true;
        return Ok(None);
    };
    log_info!(LOG, "the host puts the torch away for {weapon}");
    player.bridge.call("Equip", &[json!(host), json!(weapon), json!(0), json!(0), json!(1)])?;
    Ok(Some(Step::Acted("took the weapon back in hand".into())))
}

/// The stat names of `items`, asked of the game in one go (None for what has none).
fn stat_names(player: &Player, items: &[String]) -> Result<Vec<Option<String>>, BridgeError> {
    let mut out = Vec::with_capacity(items.len());
    let asks: Vec<Value> = items.iter().map(|item| json!({ "query": "GetStatString", "args": [item, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    out.extend((0..items.len()).map(|i| answers.get(i).and_then(|a| a.pointer("/args/1")).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)));
    Ok(out)
}

/// What `query` (one that takes an item and answers one number) says of each of `items`, asked of the game in a
/// few requests (a pack after a land's looting holds a hundred things and more: asked about one by one, the host
/// stood still for ten seconds after every looting).
fn numbers(player: &Player, query: &str, items: &[String]) -> Result<Vec<Option<i64>>, BridgeError> {
    let mut out = Vec::with_capacity(items.len());
    let asks: Vec<Value> = items.iter().map(|item| json!({ "query": query, "args": [item, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    out.extend((0..items.len()).map(|i| answers.get(i).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64)));
    Ok(out)
}

/// Whether one of the windows that lie over everything is up, under which nothing takes a click or a key.
pub(crate) fn covered(screen: &crate::bridge::ui::Screen) -> bool {
    MODALS.iter().any(|w| screen.has_widget(w))
}

/// Notes whether the game's panel of the party's equipment is up, and closes it with its key where it is. The bot never opens
/// it for what is worn: that is changed without it. (It was opened for show at every change, thirty times in a morning, and
/// stood the party two seconds each time; the user asked for it to stay shut, 2026-12-15.) The step, or None when there is
/// nothing to do about it.
pub fn panel(player: &mut Player, screen: &crate::bridge::ui::Screen) -> Result<Option<Step>, BridgeError> {
    // (But for what is sent to the camp's chest out of the packs: those are opened for it, and closed here once the things have gone.)
    if let Some(step) = crate::play::pack::ditch(player, screen.has_widget(PANEL.0))? {
        return Ok(Some(step));
    }
    // (And for what is read out of them.)
    if let Some(step) = super::loot::books::out_of_the_packs(player, screen.has_widget(PANEL.0), screen.has_widget("Book"))? {
        return Ok(Some(step));
    }
    // (A window opened over it takes no key: it is closed first, by the menus' own handling of it.)
    if covered(screen) {
        return Ok(None);
    }
    let gear = &mut player.story.gear;
    gear.panel_up = screen.has_widget(PANEL.0);
    if !gear.panel_up {
        gear.closes = 0;
        return Ok(None);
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
    // (The key was pressed a moment ago: the panel is given that moment to close. One still up after it is gone on under, as the game lets the party
    // walk with it up, and its key pressed again at [`PANEL_WAIT`]: the party stood eighteen seconds, six presses of three, at one that did not close,
    // 2026-12-21.)
    if gear.closing.is_some_and(|t| t.elapsed() < PANEL_SETTLE) {
        return Ok(Some(Step::Waited("the party's panel is closing".into())));
    }
    Ok(None)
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
    let known = weapons_known(player);
    let gifts = gifts_known(player);
    // The whole weapons the party carries that nobody holds: the host's are anybody's to take, a companion's own
    // are its own (a hireling comes with an axe in its pack and a hatchet in hand).
    let members = bare::dressed(player)?;
    let mut spare: Vec<(String, Weapon, String)> = Vec::new();
    let chest = player.pack.chest.clone().unwrap_or_default();
    for (item, stat) in hoard(player, host)? {
        // (The camp's chest is the party's, and what lies in it anybody's of it.)
        let Some(weapon) = known.get(&stat).copied() else { continue };
        spare.push((item, weapon.of(&stat, &gifts, &members), chest.clone()));
    }
    for owner in &members {
        let carried = player.bridge.inventory(owner)?;
        let (stats_of, worn, slots) = (stat_names(player, &carried)?, numbers(player, "IsEquipped", &carried)?, numbers(player, "GetEquipmentSlotForItem", &carried)?);
        for (i, item) in carried.iter().enumerate() {
            let Some(weapon) = stats_of[i].as_ref().and_then(|stat| known.get(stat).copied()) else { continue };
            // (Nor is what the story needs as it is: the Spear of Night is carried, not fought with.)
            // (But for what is found to be fought with: the Blood of Lathander lay in the pack as a thing the story asks for.)
            let weapon = stats_of[i].as_ref().map_or(weapon, |stat| weapon.of(stat, &gifts, &members));
            if !wearable_by_name(item) || worn[i] == Some(1) || walkthrough::needed(item) && weapon.meant.is_none() {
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
    for member in members.clone() {
        let able = (modifier(player, &member, "Strength")?, modifier(player, &member, "Dexterity")?);
        for ranged in [false, true] {
            // (The host's striking hand is the torch's while it walks the dark: see `light`. A torch nobody needs any more gives way to a weapon.)
            if !ranged && same(&member, host) && (lit && !player.story.gear.torch_only || player.story.gear.stowed.is_some()) {
                continue;
            }
            let slot = if ranged { HANDS.1 } else { HANDS.0 };
            let held = text(player, "GetEquippedItem", &[json!(member), json!(slot), Value::Null], 2)?;
            // (A shield on the arm leaves one hand for the weapon struck with; a bow is drawn with both all the same.)
            let free = ranged || text(player, "GetEquippedItem", &[json!(member), json!(HANDS.2), Value::Null], 2)?.is_none();
            // (One the story needs as it is, held already, is put back for any other.)
            let now = match &held {
                Some(item) => {
                    let stat = stat_names(player, std::slice::from_ref(item))?.pop().flatten();
                    let weapon = stat.and_then(|stat| known.get(&stat).map(|w| w.of(&stat, &gifts, &members)));
                    weapon.filter(|w| w.meant.is_some() || !walkthrough::needed(item)).and_then(|w| w.serves_to(&member, able, free)).unwrap_or(0.0)
                }
                None => 0.0,
            };
            let mut better: Vec<(f64, usize)> = Vec::new();
            for (i, (_, weapon, owner)) in spare.iter().enumerate() {
                let Some(blow) = weapon.serves_to(&member, able, free).filter(|_| weapon.ranged == ranged && (same(owner, host) || same(owner, &member) || *owner == chest)) else { continue };
                if blow >= now + BETTER {
                    better.push((blow, i));
                }
            }
            better.sort_by(|a, b| b.0.total_cmp(&a.0));
            let Some((blow, i)) = first_fit(player, &member, better, |i| spare[i].0.as_str())? else { continue };
            let (item, _, owner) = spare.remove(i);
            log_info!(LOG, "{member} takes {item} in hand to {} with ({blow:.1} a blow, from {now:.1})", if ranged { "shoot" } else { "strike" });
            if !same(&member, &owner) {
                player.bridge.call("ToInventory", &[json!(item), json!(member), json!(1), json!(0), json!(0)])?;
            }
            player.bridge.call("Equip", &[json!(member), json!(item), json!(0), json!(0), json!(1)])?;
            take_out(player, &item);
            if let Some(old) = held.filter(|_| !same(&member, host)) {
                // (What it held goes back to the host's pack, for whoever it may serve.)
                player.bridge.call("ToInventory", &[json!(old), json!(host), json!(1), json!(0), json!(0)])?;
            }
            changed += 1;
        }
        if wardrobe::second_blade(player, &member, able, &mut spare, (host, &chest))? {
            changed += 1;
        }
    }
    Ok((changed > 0).then(|| Step::Acted("took better weapons in hand".into())))
}

/// The places a party member wears something beside its armour and its weapons: the game's number for each (what
/// `GetEquipmentSlotForItem` answers) and the names it is asked by (a ring goes on either hand).
const WORN: [(i64, &[&str]); 6] = [(0, &["Helmet"]), (2, &["Cloak"]), (9, &["Boots"]), (10, &["Gloves"]), (11, &["Amulet"]), (RING, &["Ring", "Ring2"])];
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

/// How much more a thing has to bring than what is worn in its place to be changed for.
const GAIN: f64 = 0.45;
/// What the host's own gain counts over a companion's (the party's fights are won by her).
const HOST_FIRST: f64 = 1.15;
/// How many things are put on in one pass at most.
const CHANGES: usize = 40;

/// Somewhere a member of the party wears something.
struct Place {
    /// whose it is
    member: String,
    /// the game's number for it
    slot: i64,
    /// its name
    name: &'static str,
    /// what is worn there
    worn: Option<String>,
    /// what that brings
    brings: f64,
}

/// The game's number for the places rings are worn (either hand: [`WORN`]).
const RING: i64 = 7;

impl Place {
    /// Whether this is one of the two hands a ring is worn on (the game chooses which of them a ring put on goes to).
    fn names_a_ring(&self) -> bool {
        self.slot == RING
    }
}

/// Puts on each of the party what does the most for it of what the party has spare: helmets, cloaks, boots, gloves, amulets and
/// rings, on whoever gains the most by each and is proficient with it, the host before another; and shields on the arms of those
/// who cast from the back with a weapon for one hand. What is taken off goes to the host's pack, for whoever it may serve. The
/// step, or None when nobody is better off in anything.
pub fn wear(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    // (Once when the bot starts, then after each looting.)
    let due = player.story.gear.check || player.story.gear.worn.is_none();
    if !due || player.story.gear.worn.is_some_and(|t| t.elapsed() < CHECK_EVERY) {
        return Ok(None);
    }
    player.story.gear.worn = Some(Instant::now());
    let (gifts, members) = (gifts_known(player), bare::dressed(player)?);
    let brings = |stat: Option<&String>, member: &str| stat.map_or(0.0, |stat| worth_to(&gifts, stat, member, &members));
    let chest = player.pack.chest.clone().unwrap_or_default();
    let mut spare: Vec<(i64, String, String, String)> = Vec::new();
    let hoarded = hoard(player, host)?;
    let of_chest: Vec<String> = hoarded.iter().map(|(item, _)| item.clone()).collect();
    for ((item, stat), slot) in hoarded.into_iter().zip(numbers(player, "GetEquipmentSlotForItem", &of_chest)?) {
        if let Some(slot) = slot.filter(|s| *s == SHIELD_HAND || WORN.iter().any(|(n, _)| n == s)) {
            spare.push((slot, item, stat, chest.clone()));
        }
    }
    let carried = player.bridge.inventory(host)?;
    let (slots, in_use, stats_of) = (numbers(player, "GetEquipmentSlotForItem", &carried)?, numbers(player, "IsEquipped", &carried)?, stat_names(player, &carried)?);
    let wearable = numbers(player, "IsEquipable", &carried)?;
    for (i, item) in carried.iter().enumerate() {
        let Some(slot) = slots[i].filter(|s| *s == SHIELD_HAND || WORN.iter().any(|(n, _)| n == s)) else { continue };
        if in_use[i] != Some(1) && wearable[i] == Some(1) && wearable_by_name(item) && !walkthrough::needed(item) {
            spare.push((slot, item.clone(), stats_of[i].clone().unwrap_or_default(), host.to_string()));
        }
    }
    if spare.is_empty() {
        return Ok(None);
    }
    let weapons = weapons_known(player);
    foresee_slots(player, &members)?;
    let mut places: Vec<Place> = Vec::new();
    for member in &members {
        let caster = crate::play::combat::tactics::caster(member);
        let mut here: Vec<(i64, &'static str)> = WORN.iter().flat_map(|(slot, names)| names.iter().map(move |name| (*slot, *name))).collect();
        // (The shield arm of one who casts from the back with a weapon for one hand: a striker keeps both hands on its weapon, what
        // it does with them ends a fight sooner than a shield lengthens it.)
        if caster {
            let held = text(player, "GetEquippedItem", &[json!(member), json!(HANDS.0), Value::Null], 2)?;
            let two_handed = match &held {
                Some(item) => stat_names(player, std::slice::from_ref(item))?.pop().flatten().and_then(|stat| weapons.get(&stat).map(|w| w.two_handed)).unwrap_or(true),
                None => false,
            };
            if !two_handed {
                here.push((SHIELD_HAND, HANDS.2));
            }
        }
        for (slot, name) in here {
            let worn = text(player, "GetEquippedItem", &[json!(member), json!(name), Value::Null], 2)?;
            places.push(Place { member: member.clone(), slot, name, worn, brings: 0.0 });
        }
    }
    let worn: Vec<String> = places.iter().filter_map(|p| p.worn.clone()).collect();
    let mut worn_stats = stat_names(player, &worn)?.into_iter();
    for place in places.iter_mut() {
        if place.worn.is_some() {
            let stat = worn_stats.next().flatten();
            // (An empty place is worth a little less than the plainest thing: whatever is spare goes there.)
            place.brings = GAIN + brings(stat.as_ref(), &place.member);
        }
    }
    let mut put_on = 0;
    while put_on < CHANGES {
        let mut better: Vec<(f64, (usize, usize))> = Vec::new();
        for (p, place) in places.iter().enumerate() {
            // (What is wished for by name for one of the party goes to nobody else of it.)
            for (i, (_, _, stat, _)) in spare.iter().enumerate().filter(|(_, (slot, _, stat, _))| *slot == place.slot && theirs(stat, &place.member, &members)) {
                let gain = GAIN + brings(Some(stat), &place.member) - place.brings;
                if gain >= GAIN {
                    better.push((gain * if same(&place.member, host) { HOST_FIRST } else { 1.0 }, (p, i)));
                }
            }
        }
        better.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut pick = None;
        for (_, (p, i)) in better {
            if int(player, "IsProficientWith", &[json!(places[p].member), json!(spare[i].1), Value::Null], 2)? == Some(1) {
                pick = Some((p, i));
                break;
            }
        }
        let Some((p, i)) = pick else { break };
        let (slot, item, stat, owner) = spare.remove(i);
        let place = &mut places[p];
        let now = GAIN + brings(Some(&stat), &place.member);
        log_info!(
            LOG,
            "{} puts on {item} ({}: worth {:.1}, {})",
            place.member,
            place.name,
            now - GAIN,
            place.worn.as_ref().map_or("where it wore nothing".into(), |old| format!("for {old}, worth {:.1}", place.brings - GAIN))
        );
        if !same(&place.member, &owner) {
            player.bridge.call("ToInventory", &[json!(item), json!(place.member), json!(1), json!(0), json!(0)])?;
        }
        // (The game puts a ring on whichever hand it likes, not on the one chosen: with both full it took the better ring off the
        // other hand, put back by the next look, and the two rings went on and off by turns every few seconds, 2026-12-19. The one
        // chosen is emptied first: a ring goes on the hand that has none.)
        if let (true, Some(old)) = (place.names_a_ring(), place.worn.as_ref()) {
            player.bridge.call("Unequip", &[json!(place.member), json!(old)])?;
        }
        player.bridge.call("Equip", &[json!(place.member), json!(item), json!(0), json!(0), json!(1)])?;
        let old = place.worn.replace(item.clone());
        place.brings = now;
        let member = place.member.clone();
        take_out(player, &item);
        if let Some(old) = old {
            if !same(&member, host) {
                player.bridge.call("ToInventory", &[json!(old), json!(host), json!(1), json!(0), json!(0)])?;
            }
            // (What came off may do for another, where it may be worn at all.)
            if wearable_by_name(&old) && !walkthrough::needed(&old) {
                let stat = stat_names(player, std::slice::from_ref(&old))?.pop().flatten().unwrap_or_default();
                spare.push((slot, old, stat, host.to_string()));
            }
        }
        put_on += 1;
    }
    Ok((put_on > 0).then(|| Step::Acted("put on what serves the party better".into())))
}

/// Whether the thing of this entry in the game's stats may go to `member`: not what is wished for by name for another of the `party`.
fn theirs(stat: &str, member: &str, party: &[String]) -> bool {
    wishes::meant(stat, party).is_none_or(|(who, _)| same(who, member))
}

/// What the thing of this entry brings to `member` where it is worn: what its boosts tell, or what it is wished for by name for, where
/// that is more.
fn worth_to(gifts: &HashMap<String, Gift>, stat: &str, member: &str, party: &[String]) -> f64 {
    let plain = gifts.get(stat).map_or(0.0, |gift| gift.to(crate::play::combat::tactics::caster(member)));
    match wishes::meant(stat, party) {
        Some((who, points)) if same(who, member) => plain.max(points),
        _ => plain,
    }
}

/// What a point of what an armour brings beside its class is worth, in points of its class.
const GIFT_ARMOUR: f64 = 0.35;
/// How much better an armour has to be to be changed for, in points of its class.
const ARMOUR_GAIN: f64 = 0.5;

/// The first of `better` (the best first: what it is worth, and which it is) that `who` is proficient with, `named` by its place.
fn first_fit<'a>(player: &Player, who: &str, better: Vec<(f64, usize)>, named: impl Fn(usize) -> &'a str) -> Result<Option<(f64, usize)>, BridgeError> {
    for (worth, i) in better {
        if int(player, "IsProficientWith", &[json!(who), json!(named(i)), Value::Null], 2)? == Some(1) {
            return Ok(Some((worth, i)));
        }
    }
    Ok(None)
}

/// The spell that wards whoever wears no armour, a slot of the first level a day, and how many slots its caster has at least, rested, to give one for it (a fifth level's; below it is two spells of a
/// fight's five).
pub(super) const MAGE_ARMOUR: (&str, f64) = ("Target_MageArmor", 9.0);

/// What protects `who` more where it wears no armour: a barbarian's constitution, a dragon's blood, or the wizard's ward it casts each day ([`MAGE_ARMOUR`]).
fn undressed(player: &Player, who: &str) -> Result<i64, BridgeError> {
    if player.bridge.has_passive(who, "UnarmouredDefence_Barbarian")? {
        return Ok(modifier(player, who, "Constitution")?.max(0));
    }
    if player.bridge.has_passive(who, "DraconicResilience")? || wards_itself(player, who)? {
        return Ok(3);
    }
    Ok(0)
}

/// Whether `who` knows the ward for those without armour, has the slots for it, and carries no shield: the game counts one for armour, and ends the ward at its bearer's next turn. (Gale cast it
/// four times over with the Safeguard Shield on his arm, gone within six seconds each time, 2026-12-28; the shield's two points and its saves are the better.)
pub(super) fn wards_itself(player: &Player, who: &str) -> Result<bool, BridgeError> {
    let arm = text(player, "GetEquippedItem", &[json!(who), json!(HANDS.2), Value::Null], 2)?;
    let held = arm.map(|item| text(player, "GetStatString", &[json!(item), Value::Null], 1)).transpose()?.flatten();
    Ok(held.is_none_or(|stat| !stat.contains("Shield")) && player.bridge.has_spell(who, MAGE_ARMOUR.0)? && crate::play::combat::budget::slots(player, who)?.1 >= MAGE_ARMOUR.1)
}

/// Whether `who` wears no armour on its body: nothing, or clothes.
pub(super) fn unarmoured(player: &mut Player, who: &str) -> Result<bool, BridgeError> {
    let Some(item) = text(player, "GetEquippedItem", &[json!(who), json!(BODY), Value::Null], 2)? else { return Ok(true) };
    let stat = text(player, "GetStatString", &[json!(item), Value::Null], 1)?;
    Ok(stat.and_then(|stat| armours_known(player).get(&stat).map(|a| a.plain)).unwrap_or(false))
}

/// The game's body armours, read from its data the first time.
fn armours_known(player: &mut Player) -> HashMap<String, Armour> {
    if player.story.gear.armours.is_none() {
        let read = player.travel.chart.maps.game_dir.as_deref().map(load).unwrap_or_default();
        player.story.gear.armours = Some(read);
    }
    player.story.gear.armours.clone().unwrap_or_default()
}

/// The game's weapons, read from its data the first time.
fn weapons_known(player: &mut Player) -> HashMap<String, Weapon> {
    if player.story.gear.weapons.is_none() {
        let read = player.travel.chart.maps.game_dir.as_deref().map(|dir| weapons(&stats::read(dir, &["Weapon.txt"]))).unwrap_or_default();
        log_info!(LOG, "{} weapons in the game's data", read.len());
        player.story.gear.weapons = Some(read);
    }
    player.story.gear.weapons.clone().unwrap_or_default()
}

/// What the game's things bring beside their class and their blow, read from its data the first time.
fn gifts_known(player: &mut Player) -> std::sync::Arc<HashMap<String, Gift>> {
    if let Some(gifts) = &player.story.gear.gifts {
        return gifts.clone();
    }
    let read = player.travel.chart.maps.game_dir.as_deref().map(|dir| worth::gifts(&stats::read(dir, &["Armor.txt", "Weapon.txt", "Passive.txt"]))).unwrap_or_default();
    log_info!(LOG, "{} things to wear and to fight with weighed by what they bring", read.len());
    let read = std::sync::Arc::new(read);
    player.story.gear.gifts = Some(read.clone());
    read
}

/// Puts the best armour the host carries on whoever it protects most; the step, or None when there is nothing to do.
pub fn step(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    // (Once when the bot starts, then after each looting.)
    let due = player.story.gear.check || player.story.gear.checked.is_none();
    // (Nothing is put on while the host goes bare-chested for the story.)
    // (Nor before the counts are told what is spent of them: a wizard's ward hangs on his slots, and Gale, just begun with and short of them, was put in padded armour, 2026-12-28.)
    if !due || !player.bridge.reckoned() || player.story.gear.bared.is_some() || player.story.gear.checked.is_some_and(|t| t.elapsed() < CHECK_EVERY) {
        return Ok(None);
    }
    player.story.gear.check = false;
    player.story.gear.checked = Some(Instant::now());
    let known = armours_known(player);
    let gifts = gifts_known(player);
    let gift = |stat: &str, caster: bool| GIFT_ARMOUR * gifts.get(stat).map_or(0.0, |gift| gift.to(caster));
    // The body armours the host carries and nobody wears, and those in the camp's chest.
    let mut spare: Vec<(String, Armour, String, bool)> = Vec::new();
    for (item, stat) in hoard(player, host)? {
        if let Some(armour) = known.get(&stat).copied() {
            spare.push((item, armour, stat, true));
        }
    }
    // (And those in the others' packs: what is bought for one is handed to them, and Gale's padded armour, never found there, was sold and bought back for 220 gold, 2026-12-28.)
    let mut carried = player.bridge.inventory(host)?;
    let the_hosts = carried.len();
    for member in super::party(player)?.iter().filter(|member| !same(member, host)) {
        carried.extend(player.bridge.inventory(member)?);
    }
    let (stats_of, worn) = (stat_names(player, &carried)?, numbers(player, "IsEquipped", &carried)?);
    for (i, item) in carried.into_iter().enumerate() {
        if worn[i] == Some(1) || !wearable_by_name(&item) {
            continue;
        }
        if let Some((stat, armour)) = stats_of[i].as_ref().and_then(|stat| known.get(stat).map(|armour| (stat.clone(), *armour))) {
            let stays = i >= the_hosts || walkthrough::needed(&item);
            spare.push((item, armour, stat, stays));
        }
    }
    if spare.is_empty() {
        return Ok(None);
    }
    // What each party member wears now.
    let mut wearers: Vec<(String, i64, i64, f64, Option<String>)> = Vec::new();
    for member in super::party(player)? {
        let dexterity = modifier(player, &member, "Dexterity")?;
        let unarmoured = undressed(player, &member)?;
        let caster = crate::play::combat::tactics::caster(&member);
        let on = text(player, "GetEquippedItem", &[json!(member), json!(BODY), Value::Null], 2)?;
        let worn = match &on {
            Some(item) => text(player, "GetStatString", &[json!(item), Value::Null], 1)?.and_then(|stat| known.get(&stat).map(|a| a.worn(dexterity, unarmoured) as f64 + gift(&stat, caster))),
            None => None,
        };
        wearers.push((member, dexterity, unarmoured, worn.unwrap_or((10 + dexterity + unarmoured) as f64), on));
    }
    // (The best first, whoever wears it: what the first is better off without is left to the next.)
    spare.sort_by(|(_, a, of_a, _), (_, b, of_b, _)| (b.class as f64 + gift(of_b, false)).total_cmp(&(a.class as f64 + gift(of_a, false))));
    let mut dressed = 0;
    for (item, armour, stat, stays) in spare {
        let mut better: Vec<(f64, usize)> = Vec::new();
        for (i, (member, dexterity, unarmoured, now, _)) in wearers.iter().enumerate() {
            let gain = armour.worn(*dexterity, *unarmoured) as f64 + gift(&stat, crate::play::combat::tactics::caster(member)) - now;
            if gain >= ARMOUR_GAIN {
                better.push((gain * if same(member, host) { HOST_FIRST } else { 1.0 }, i));
            }
        }
        better.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut best = None;
        for (_, i) in better {
            if int(player, "IsProficientWith", &[json!(wearers[i].0), json!(item), Value::Null], 2)? == Some(1) {
                best = Some(i);
                break;
            }
        }
        match best {
            Some(i) => {
                let (member, dexterity, unarmoured, now, on) = wearers[i].clone();
                let then = armour.worn(dexterity, unarmoured) as f64 + gift(&stat, crate::play::combat::tactics::caster(&member));
                log_info!(LOG, "{member} puts on {item} (armour worth {now:.1} to {then:.1})");
                if !same(&member, host) || stays {
                    player.bridge.call("ToInventory", &[json!(item), json!(member), json!(1), json!(0), json!(0)])?;
                }
                player.bridge.call("Equip", &[json!(member), json!(item), json!(0), json!(0), json!(1)])?;
                take_out(player, &item);
                if let Some(old) = on.filter(|_| !same(&member, host)) {
                    // (What came off goes to the host's pack, for the next look.)
                    player.bridge.call("ToInventory", &[json!(old), json!(host), json!(1), json!(0), json!(0)])?;
                    player.story.gear.check = true;
                }
                (wearers[i].3, wearers[i].4) = (then, Some(item));
                dressed += 1;
            }
            None if !stays => {
                // Nobody is better off in it: to the camp's chest, off the host's back.
                player.bridge.call("SendToCampChest", &[json!(item), json!(host)])?;
            }
            None => {}
        }
    }
    Ok((dressed > 0).then(|| Step::Acted("put on better armour".into())))
}

/// How close to an altar the one who fills its sockets stands.
const SOCKET_NEAR: f64 = 2.5;
/// How close will do where no way leads nearer.
const SOCKET_FAR: f64 = 4.0;
/// How close will do at the Arcane Tower's generator, a broad machine whose place is told by its middle. (The party stood at its foot with the bloom, 4.09 m off that, and walked up
/// to it on and on, 2026-12-25.)
const GENERATOR_FAR: f64 = 5.5;
/// How long a socket filled is given to tell the story of it.
const SOCKET_PACE: Duration = Duration::from_secs(6);

/// Puts `count` of the `gems` the party carries into an altar's sockets: `who` walks right up to the altar with the
/// gems in its own pack (handed over by whoever carries them, as a player drags them from pack to pack) and sets
/// them in. (The game's window for it takes the gems by a drag; what the drag ends in is what is done here: the
/// story is told the gems were set in the altar, as the game tells it, and the gems are gone from the pack.) The
/// step, or None when the party has too few gems.
pub fn socket(player: &mut Player, who: &str, name: &'static str, altar: &str, gems: &[&str], count: usize) -> Result<Option<Step>, BridgeError> {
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
    let generator = altar.contains("ArcaneTower_Generator") || altar.contains("BrainReadingDevice");
    if !travel::walk_up(player, who, altar, SOCKET_NEAR, if generator { GENERATOR_FAR } else { SOCKET_FAR }, name)? {
        return Ok(Some(Step::Acted(format!("{name}: walking up to the altar"))));
    }
    held.truncate(count);
    // (The library's holder becomes another thing with the rune in it, which only the game's own window makes of it.)
    if altar.contains("WolfRuneSocket") {
        forge::fill(player, who, name, altar, held[0].0)?;
        player.story.gear.socketed = Some(Instant::now());
        return Ok(Some(Step::Acted(format!("{name}: at the holder"))));
    }
    for (gem, owner) in &held {
        if !same(owner, who) {
            log_info!(LOG, "{name}: {owner} hands {gem} to {who}");
            player.bridge.call("ToInventory", &[json!(gem), json!(who), json!(1), json!(0), json!(0)])?;
        }
    }
    let null = "NULL_00000000-0000-0000-0000-000000000000";
    let gem = |i: usize| held.get(i).map_or(null, |(g, _)| *g);
    log_info!(LOG, "{name}: {who} sets {} in {altar}", held.iter().map(|(g, _)| *g).collect::<Vec<_>>().join(", "));
    // (The tower's generator, and the colony's reader of minds, is told itself as what it becomes (`SetCanInteract` on it), and its script does not take the bloom out of the world.)
    player.bridge.raise("Combined", &[json!(altar), json!(gem(0)), json!(gem(1)), json!(gem(2)), json!(null), json!(who), json!(if generator { altar } else { gem(0) })])?;
    // (The story takes the first gem out of the world itself; the others went into the altar with it. Not the skeleton's script: the forsaken skull stayed in the
    // pack, and the sewers' headless ghost followed whoever carried it, 2026-12-21. Nor
    // the easel's: the likeness stands on it.)
    let kept = if altar.contains("ForsakenSkeleton") || altar.contains("InteractableEasel") { 0 } else { usize::from(!generator) };
    for (gem, _) in held.iter().skip(kept) {
        player.bridge.call("RequestDelete", &[json!(gem)])?;
    }
    player.story.gear.socketed = Some(Instant::now());
    Ok(Some(Step::Acted(format!("{name}: set the gems in"))))
}
