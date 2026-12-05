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
//! How well an armour protects is in the game's own data (`Stats/Generated/Data/Armor.txt` of each mod: an armour's
//! class, whether the wearer's dexterity adds to it and up to how much), read once from the game's packages
//! ([`crate::map::stats`]).

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::travel;
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::map::stats::{self, Stats};
use crate::play::{Player, Step};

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

/// What the gear remembers.
#[derive(Debug, Clone, Default)]
pub struct Gear {
    /// the game's body armours, once read
    armours: Option<HashMap<String, Armour>>,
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
        if d > TAKE {
            // (A walk under way is left to go on; one that ended or stalled is ordered afresh.)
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
    for item in player.bridge.inventory(host)? {
        if player.bridge.is("IsEquipped", &item)? {
            continue;
        }
        if let Some(armour) = text(player, "GetStatString", &[json!(item), Value::Null], 1)?.and_then(|stat| known.get(&stat).copied()) {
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
