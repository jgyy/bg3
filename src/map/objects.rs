//! The objects a level is built with (`Items/_merged.lsf`): each item's story name and GUID, and where using it sets
//! its user down, for the doors, hatches and ladders that lead elsewhere (`OnUsePeaceActions`, a teleport action).
//!
//! The file is Larian's LSF: a table of names, then nodes (each with a name and a parent), attributes (each with a
//! name, a type, a length and the node it belongs to) and the attributes' values, one after another. Every object is a
//! `GameObjects` node; its `Name` is what the story calls it (`S_TUT_Start_Door_001`, `TOOL_Ladder_...`) and its
//! `MapKey` its GUID. Where an object is, and whether a door is open, is asked of the running game: the file knows
//! only how the level starts out.

use std::io::Read;

use super::classes::{self, Class};
use super::pak::{u16_at, u32_at, unlz4};

/// The header's size: the magic, the version, the engine's version, ten sizes, the packing and the layout.
const HEADER: usize = 64;
/// The layout in which nodes and attributes carry links to their siblings (16 bytes each instead of 12).
const LINKED: u32 = 1;

/// The doors and gates a story script names (`S_..._Door_<guid>` and the like): the level's own files do not list all
/// of them (the monastery's main gate is none of them), and a walk through one the bot does not know of is no walk.
pub fn story_doors(script: &str) -> impl Iterator<Item = String> + '_ {
    let part = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    script.split(move |c| !part(c)).filter(|word| word.starts_with("S_") && is_door(word)).map(str::to_string)
}

/// Whether `word` is a story name and GUID of a door or gate (its name ends with one, numbers aside).
fn is_door(word: &str) -> bool {
    let Some(at) = word.len().checked_sub(37) else { return false };
    let (Some(name), Some(guid)) = (word.get(..at), word.get(at..)) else { return false };
    let hex = |(i, c): (usize, char)| if [0, 9, 14, 19, 24].contains(&i) { c == if i == 0 { '_' } else { '-' } } else { c.is_ascii_hexdigit() };
    let name = name.trim_end_matches(|c: char| c == '_' || c.is_ascii_digit());
    guid.chars().enumerate().all(hex) && ["Door", "Gate", "DOOR", "GATE"].iter().any(|end| name.ends_with(end))
}

/// The sub-levels each region is built from (folders of their own under `Levels/`, with their own items): most of a
/// region's ladders, many of its doors and levers are in these. Their platforms (`PLT_`), camps, systems and cinematics
/// are left out. (From each region's `LevelTemplates`.)
const PARTS: [(&str, &[&str]); 9] = [
    (
        "WLD_Main_A",
        &[
            "GLO_Cambion_C",
            "LT_PLT_CHA_CageBottom",
            "WLD_Campfire_E",
            "WLD_Chapel_Push",
            "WLD_Crashsite_D",
            "WLD_DaisyIntroIsland_A",
            "WLD_DenSubs_B",
            "WLD_DruidSubs_B",
            "WLD_Forest_G",
            "WLD_GoblinCamp_D",
            "WLD_HagLair_D",
            "WLD_Hag_C_Evil",
            "WLD_Hag_C_Happy",
            "WLD_NautiloidCockpit_A",
            "WLD_OwlbearCave_B",
            "WLD_Plains_D",
            "WLD_RangerCamp_I",
            "WLD_UnderdarkShrine_A",
            "WLD_UnderdarkSubs_C",
            "WLD_UnderdarkSubs_SharVista_A",
            "WLD_UnderdarkTransitions_B",
            "WLD_UnderdarkTransitions_C",
            "WLD_Underdark_C",
            "WLD_VillageSubs_C",
            "WLD_ZhentarimBasement_B",
        ],
    ),
    ("CRE_Main_A", &["CRE_AstralPlane_E_Art", "CRE_GithDungeon_A", "Cre_GithCreche_D"]),
    (
        "SCL_Main_A",
        &[
            "CRE_AstralPlane_E_Art",
            "GLO_Cambion_C",
            "SCL_Campfire_A",
            "SCL_Foundation_A",
            "SCL_KethericEntrance_A",
            "SCL_Mausoleum_E",
            "SCL_MindflayerColony_G",
            "SCL_MoonriseDungeon_E_ART",
            "SCL_Nightsong_A",
            "SCL_RuinsBattlefield_G",
            "SCL_VillageSubs_E",
            "WLD_SharTemple_E",
        ],
    ),
    ("INT_Main_A", &["BGO_WyrmsCrossing_Vista", "CRE_AstralPlane_E_Art", "SCL_Intermezzo_C_ART"]),
    (
        "BGO_Main_A",
        &[
            "BGO_BlacksmithCellar_A",
            "BGO_JungleOfChult_A",
            "BGO_MerchantHouseBasement_A",
            "BGO_SmugglerTunnel_A",
            "BGO_SmugglersCave_Basement_A",
            "BGO_WellDepths_A",
            "BGO_WindmillCellar_A",
            "BGO_WyrmRockDungeon_D_Art",
            "BGO_WyrmsCrossing_C",
            "BGO_WyrmswayArena_Crystal_Art",
            "BGO_Wyrmsway_C",
            "CRE_AstralPlane_E_Art",
        ],
    ),
    (
        "CTY_Main_A",
        &[
            "BGH_ArtistHouse_A",
            "BGH_ArtistHouse_A_Haunted",
            "BGH_BaldursMouthGazette_A",
            "BGH_BaldursMouth_Basement_A",
            "BGH_Barracks_A_Art",
            "BGH_BlushingMermaidCellarB",
            "BGH_BlushingMermaid_A",
            "BGH_BonecloaksApothecary_A",
            "BGH_BonecloaksApothecary_Basement_A",
            "BGH_CountingHouseVaultConnection_A",
            "BGH_CountingHouseVault_C",
            "BGH_Countinghouse_C",
            "BGH_DiabolistHouse_A_ART",
            "BGH_ElfSongTavern_A_Art",
            "BGH_ElfsongTavern_PrivateRoom_Bloodied",
            "BGH_ElfsongTavern_PrivateRoom_Clean",
            "BGH_FigaroCosmeticShop_A",
            "BGH_Highberrys_cellar_A",
            "BGH_House_of_Grief",
            "BGH_PhilgraveMansion_A",
            "BGH_SerialKiller_A_ART",
            "BGH_SorcerersSundries_A_ART",
            "BGH_SteelWatchFoundry_B",
            "BGH_StormshoreTabernacle_A",
            "BGH_WaterQueenHouse_B_ART",
            "BGO_BloodMerchantLab_A_ART",
            "BGO_ElfsongBasement_A",
            "BGO_HagSupportHouse_A",
            "BGO_Heapside_Prison_A_Art",
            "BGO_HouseOfHope_C",
            "BGO_JaheiraBasement_B",
            "BGO_RamazithTower_A_ART",
            "BGO_Sharran_Grotto",
            "BGO_SteelWatchLabControlCenter_B",
            "BGO_UC_CazadorChapel_A",
            "BGO_UC_GuildHall_A",
            "BGO_UC_Ruins_B",
            "BGO_UC_Sewer_D_Backup",
            "CRE_AstralPlane_E_Art",
            "CTY_AncientLair_A",
            "CTY_Catacombs_A",
            "CTY_CazSideRooms_A",
            "CTY_CazadorPalace_A",
            "CTY_DevilandSmithBasement",
            "CTY_DjinniLamp_A",
            "CTY_DockWarehouseBasement_A",
            "CTY_Figaro_Basement_A",
            "CTY_FireWorks_Basement_A",
            "CTY_GardenerStoreRoom_A",
            "CTY_GeneralStore_Basement_A",
            "CTY_Golbraith_Basement_A",
            "CTY_Groundkeeper_Basement_A",
            "CTY_Guildhall_Basement_A",
            "CTY_HagSurvivor_Basement_A",
            "CTY_LodgeBasement_A",
            "CTY_LowerCity_A",
            "CTY_MurderTribunal_A",
            "CTY_MusicStore_Basement_A",
            "CTY_Peartree_Basement_A",
            "CTY_PhilgraveBasement_A",
            "CTY_Rainforest_Basement_A",
            "CTY_SorcerousSundriesBasement_A",
            "CTY_Submersible_A",
            "CTY_Tabernacle_Basement_A",
            "CTY_Thumbo_Basement_A",
            "CTY_WQH_Basement_A",
            "IRN_Submersible_A",
            "LT_CTY_WineFestival",
            "LT_LOW_BaldursMouth_MoveableWalkway",
        ],
    ),
    ("IRN_Main_A", &["IRN_IronThrone_C", "IRN_Submersible_A"]),
    ("EPI_Main_A", &["EPI_Campfire_A"]),
    ("END_Main", &["BGO_MorphicPool_A", "CRE_AstralPlane_E_Art", "END_AstarionCave_A", "END_Beach_A", "END_HighHallSewers_A", "END_HighHall_C", "END_KarlachDock_A", "END_NetherBrainArenas_E"]),
];

/// The sub-levels `level` is built from.
pub fn parts_of(level: &str) -> &'static [&'static str] {
    PARTS.iter().find(|(region, _)| *region == level).map_or(&[], |(_, parts)| parts)
}

/// The kind of an item's use action that sets its user down elsewhere.
const TELEPORT: i32 = 3;

/// An object of a level.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Object {
    /// its story name
    pub name: String,
    /// its GUID
    pub guid: String,
    /// where using it sets its user down (the GUID of the spot, or of the other door), when it leads elsewhere
    pub teleport: Option<String>,
    /// the word a lock and its key share: a locked thing and the item that opens it carry the same one
    pub key: Option<String>,
    /// how hard its lock is to pick, when it says so
    pub lock: Option<Class>,
    /// how hard it is to disarm, when it says so
    pub trap: Option<Class>,
    /// whether the level's makers laid a treasure in it, which the game rolls only once it is opened: until then it is empty, as the game tells it
    pub treasure: bool,
}

/// What the names of the treasures nobody opens a chest for hold: food, bottles, clothes, books and tools. (Twenty sacks of a farm by the Last Light Inn, rotten carrots in every one, were opened one
/// after the other for half a minute, 2026-12-27.)
const JUNK: [&str; 39] = [
    "Empty",
    "Junk",
    "Spoiled",
    "Rotten",
    "Book",
    "Water",
    "Tools",
    "Torches",
    "Bottles",
    "Supplies",
    "SupplyContainer",
    "Food",
    "Vegetable",
    "Fruit",
    "Meat",
    "Cheese",
    "Fish",
    "Alcohol",
    "Kitchen",
    "Clothes",
    "Skeleton",
    "Vase",
    "Meager",
    "Pocket",
    "Scribing",
    "Writing",
    "Candle",
    "Incense",
    "Apple",
    "Bone",
    "BulrapSack",
    "GEN_Barrel",
    "GEN_Crate",
    "GEN_Toy",
    "Foundry_Crate",
    "Village_Container_Generic",
    "Herbs",
    "Mushrooms",
    "Farm",
];
/// What the names of those opened all the same hold, whatever else is in the name.
const NOT_JUNK: [&str; 6] = ["Reward", "Treasure", "Chest", "Stash", "Apprentice", "Silver"];

/// Whether a treasure of this name is worth a chest's opening.
fn worth_opening(table: &str) -> bool {
    !table.is_empty() && (NOT_JUNK.iter().any(|worth| table.contains(worth)) || !JUNK.iter().any(|junk| table.contains(junk)))
}

/// What a lock's word says when no item carries it: the lock is picked, worked by a device, or the story's.
const NO_KEY: [&str; 6] = ["NOKEY", "NO_KEY", "NONE", "IMPOSSIBLE", "STORY_LOCK", "STORYLOCK"];

impl Object {
    /// The name the story's built-ins take: the story name and the GUID.
    pub fn id(&self) -> String {
        format!("{}_{}", self.name, self.guid)
    }

    /// Whether an object that carries a lock's word is the key of it, and not what is locked: a key is called one in every level of the game. (Of the House of Hope's two doors with the same
    /// word one was gone for as the key of the other, and the Devil's Fee's case of gems was grasped at for ten seconds, 2026-12-26.)
    pub fn is_key(&self) -> bool {
        let shuts = ["DOOR_", "Door_", "Hatch", "Gate", "Teleport", "CONT_", "Chest", "Safe"];
        self.name.to_lowercase().contains("key") && self.lock.is_none() && self.teleport.is_none() && (self.name.contains("Key") || !shuts.iter().any(|w| self.name.contains(w)))
    }
}

/// What an LZ4 frame begins with.
const FRAME: [u8; 4] = [0x04, 0x22, 0x4d, 0x18];

/// A section of the file: `size` bytes unpacked, stored as they are or as an LZ4 block of `packed` bytes (in a save's files as an
/// LZ4 frame).
fn section(bytes: &[u8], at: &mut usize, size: usize, packed: usize) -> Result<Vec<u8>, String> {
    let stored = if packed == 0 { size } else { packed };
    let raw = bytes.get(*at..*at + stored).ok_or("the file ends inside a section")?;
    *at += stored;
    if packed == 0 {
        return Ok(raw.to_vec());
    }
    if !raw.starts_with(&FRAME) {
        return unlz4(raw, size);
    }
    let mut whole = Vec::with_capacity(size.min(raw.len() * 255));
    lz4_flex::frame::FrameDecoder::new(raw).read_to_end(&mut whole).map_err(|e| format!("LZ4: {e}"))?;
    Ok(whole)
}

/// The names of the file's table: a list of chains of strings; a name is found by its chain and its place in it.
fn names(table: &[u8]) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let mut at = 4;
    for _ in 0..u32_at(table, 0) {
        let mut chain = Vec::new();
        let count = u16_at(table, at);
        at += 2;
        for _ in 0..count {
            let len = usize::from(u16_at(table, at));
            at += 2;
            chain.push(String::from_utf8_lossy(table.get(at..at + len).unwrap_or_default()).into_owned());
            at += len;
        }
        out.push(chain);
    }
    out
}

/// A string value: its bytes up to the NUL that ends it.
fn text(value: &[u8]) -> String {
    let end = value.iter().position(|&b| b == 0).unwrap_or(value.len());
    String::from_utf8_lossy(&value[..end]).into_owned()
}

/// A node of an LSF file: its kind, the node it lies in, and those of its attributes that were asked for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Raw {
    /// what the node is (`GameObjects`, `Transform`, `Points`)
    pub kind: String,
    /// the node it lies in (its place among the file's nodes; negative for a root)
    pub parent: i32,
    /// its attributes, each a name and the value's bytes
    pub values: Vec<(String, Vec<u8>)>,
}

impl Raw {
    /// The bytes of the attribute `key`, when the node has it.
    pub fn value(&self, key: &str) -> Option<&[u8]> {
        self.values.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_slice())
    }

    /// The attribute `key` as text.
    pub fn text(&self, key: &str) -> Option<String> {
        self.value(key).map(text)
    }

    /// The attribute `key` as a whole number.
    pub fn numbers_i32(&self, key: &str) -> Option<i32> {
        self.value(key).and_then(|v| v.first_chunk::<4>()).map(|c| i32::from_le_bytes(*c))
    }

    /// The attribute `key` as numbers (each four bytes: a height, a position's three, a point's two).
    pub fn numbers(&self, key: &str) -> Vec<f32> {
        self.value(key).map(|v| v.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect()).unwrap_or_default()
    }
}

/// The nodes of an `_merged.lsf` file, in the file's order, each with those of its attributes named in `wanted`.
pub(crate) fn nodes(bytes: &[u8], wanted: &[&str]) -> Result<Vec<Raw>, String> {
    if bytes.get(..4) != Some(b"LSOF") || u32_at(bytes, 4) < 6 {
        return Err("not an LSF file of version 6 or later".into());
    }
    let size = |i: usize| u32_at(bytes, 16 + 4 * i) as usize;
    let layout = u32_at(bytes, 60);
    // (The file keeps its sections in this order, the keys' (sizes 2 and 3, of no use here) last, if there are any.)
    let mut at = HEADER;
    let table = names(&section(bytes, &mut at, size(0), size(1))?);
    let nodes = section(bytes, &mut at, size(4), size(5))?;
    let attributes = section(bytes, &mut at, size(6), size(7))?;
    let values = section(bytes, &mut at, size(8), size(9))?;
    let name = |index: u32| table.get((index >> 16) as usize).and_then(|chain| chain.get((index & 0xffff) as usize)).map_or("", String::as_str);
    // Each attribute: its name, its node and where its value lies. (A node names its parent after its own name in
    // the linked layout, after its first attribute in the other.)
    let (node_size, attribute_size, parent_at) = if layout == LINKED { (16, 16, 4) } else { (12, 12, 8) };
    let mut found: Vec<Raw> = nodes.chunks_exact(node_size).map(|n| Raw { kind: name(u32_at(n, 0)).to_string(), parent: u32_at(n, parent_at) as i32, values: Vec::new() }).collect();
    let note = |found: &mut Vec<Raw>, node: usize, key: &str, value: &[u8]| {
        if let Some(slot) = found.get_mut(node) {
            if wanted.contains(&key) {
                slot.values.push((key.to_string(), value.to_vec()));
            }
        }
    };
    if layout == LINKED {
        // A node names its first attribute; each attribute names the next and where its value starts.
        for (n, node) in nodes.chunks_exact(node_size).enumerate() {
            let mut next = u32_at(node, 12) as i32;
            let mut guard = 0;
            while next >= 0 && guard < 4096 {
                let Some(a) = attributes.get(next as usize * attribute_size..(next as usize + 1) * attribute_size) else { break };
                let (length, start) = ((u32_at(a, 4) >> 6) as usize, u32_at(a, 12) as usize);
                note(&mut found, n, name(u32_at(a, 0)), values.get(start..start + length).unwrap_or_default());
                next = u32_at(a, 8) as i32;
                guard += 1;
            }
        }
    } else {
        // Each attribute names its node; the values follow one another in the attributes' order.
        let mut start = 0;
        for a in attributes.chunks_exact(attribute_size) {
            let length = (u32_at(a, 4) >> 6) as usize;
            let node = u32_at(a, 8) as i32;
            if node >= 0 {
                note(&mut found, node as usize, name(u32_at(a, 0)), values.get(start..start + length).unwrap_or_default());
            }
            start += length;
        }
    }
    Ok(found)
}

/// The ids of the places sub-levels are set in, of a level's `LevelTemplates/_merged.lsf` file.
pub fn places(bytes: &[u8]) -> Result<Vec<String>, String> {
    Ok(nodes(bytes, &["MapKey"])?.iter().filter(|n| n.kind == "GameObjects").filter_map(|n| n.text("MapKey")).filter(|id| id.len() == 36).collect())
}

/// The sizes an object's use may ask for that nobody of the party is.
const TOO_SMALL: [&str; 2] = ["WEIGHT_TINY", "WEIGHT_SMALL"];

/// The objects of an `_merged.lsf` file.
pub fn parse(bytes: &[u8]) -> Result<Vec<Object>, String> {
    let found = nodes(bytes, &["Name", "MapKey", "ActionType", "Target", "Key", "Conditions", "LockDifficultyClassID", "DisarmDifficultyClassID", "Object"])?;
    // (The node a node lies in, when it is of the kind asked for.)
    let up = |n: &Raw, kind: &str| usize::try_from(n.parent).ok().filter(|&p| found.get(p).is_some_and(|p| p.kind == kind));
    // Where each object that leads elsewhere sets its user down: its use actions' `Attributes` of a teleport.
    let mut leads: std::collections::HashMap<usize, String> = std::collections::HashMap::new();
    for n in found.iter().filter(|n| n.kind == "Attributes") {
        // (Nor one made for the small and the tiny, a crawl-hole: the party used by it is set down metres off at once.)
        if n.text("Conditions").is_some_and(|c| TOO_SMALL.iter().any(|size| c.contains(size))) {
            continue;
        }
        let Some(target) = n.text("Target").filter(|t| t.len() == 36) else { continue };
        let Some(action) = up(n, "Action") else { continue };
        if found[action].numbers_i32("ActionType") != Some(TELEPORT) {
            continue;
        }
        if let Some(object) = up(&found[action], "OnUsePeaceActions").and_then(|list| up(&found[list], "GameObjects")) {
            leads.entry(object).or_insert(target);
        }
    }
    let worth = |n: &Raw| n.kind == "InventoryItem" && n.text("Object").is_some_and(|table| worth_opening(&table));
    let laid: std::collections::HashSet<usize> = found.iter().filter(|n| worth(n)).filter_map(|n| up(n, "InventoryList")).filter_map(|list| up(&found[list], "GameObjects")).collect();
    Ok(found
        .iter()
        .enumerate()
        .filter(|(_, n)| n.kind == "GameObjects")
        .filter_map(|(i, n)| {
            let key = n.text("Key").filter(|key| !key.is_empty() && !NO_KEY.iter().any(|none| key.eq_ignore_ascii_case(none)));
            let class = |of: &str| n.value(of).and_then(classes::read);
            let (lock, trap) = (class("LockDifficultyClassID"), class("DisarmDifficultyClassID"));
            Some(Object { name: n.text("Name")?, guid: n.text("MapKey").filter(|g| g.len() == 36)?, teleport: leads.get(&i).cloned(), key, lock, trap, treasure: laid.contains(&i) })
        })
        .collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A node of a test file: what it is, the node it lies in, and its attributes (name, type, value).
    type Node<'a> = (&'a str, i32, Vec<(&'a str, u32, Vec<u8>)>);

    #[test]
    fn a_lock_s_word_is_kept_where_a_key_may_carry_it() {
        let (door, other) = ("691bc533-4696-4df1-aaca-55fe647b8678", "a8e40469-0efa-4077-b125-47058511202e");
        let bytes = lsf(&[
            ("GameObjects", -1, vec![("Name", 23, string("S_Door")), ("MapKey", 22, string(door)), ("Key", 23, string("CHA_MetalDoor"))]),
            ("GameObjects", -1, vec![("Name", 23, string("S_Gate")), ("MapKey", 22, string(other)), ("Key", 23, string("NOKEY"))]),
        ]);
        let keys: Vec<Option<String>> = parse(&bytes).unwrap().into_iter().map(|o| o.key).collect();
        assert_eq!(keys, vec![Some("CHA_MetalDoor".to_string()), None]);
    }

    #[test]
    fn a_chest_with_a_treasure_laid_in_it_is_known_before_it_is_opened() {
        let (guild, mug, crate_) = ("32495d2a-f93b-44e0-bac7-69927d48258d", "a8e40469-0efa-4077-b125-47058511202e", "691bc533-4696-4df1-aaca-55fe647b8678");
        let bytes = lsf(&[
            ("GameObjects", -1, vec![("Name", 23, string("S_TWN_MasonsGuild_TreasureChest_Main")), ("MapKey", 22, string(guild))]),
            ("InventoryList", 0, vec![]),
            ("InventoryItem", 1, vec![("Object", 22, string("SCL_MasonGuild_Chest"))]),
            ("GameObjects", -1, vec![("Name", 23, string("CONT_Crate")), ("MapKey", 22, string(crate_))]),
            ("InventoryList", 3, vec![]),
            ("InventoryItem", 4, vec![("Object", 22, string("Supplies_Spoiled"))]),
            ("GameObjects", -1, vec![("Name", 23, string("OBJ_Mug")), ("MapKey", 22, string(mug))]),
        ]);
        let laid: Vec<bool> = parse(&bytes).unwrap().into_iter().map(|o| o.treasure).collect();
        assert_eq!(laid, vec![true, false, false]);
    }

    #[test]
    fn food_and_rags_are_no_treasure_and_a_reward_is_whatever_it_is_called() {
        for junk in ["SCL_Supplies_Crates", "Supply_Alcohol", "Clothes_Poor_Random_Supply", "SCL_Bad_Farm_Supplies", "Gold_Meager", "GEN_Book_History", ""] {
            assert!(!worth_opening(junk), "{junk}");
        }
        for good in ["Exploration_Major", "Gold_Stash_Wealthy", "FOR_Spiders_ApprenticeSkeleton", "SCL_MasonGuild_Chest", "Supply_Scrolls", "LOW_OmeluumSupplies_Reward"] {
            assert!(worth_opening(good), "{good}");
        }
    }

    #[test]
    fn the_doors_a_story_script_names_are_found() {
        let script = "SetOpened(S_CRE_MonasteryMainDoor_b50ee98d-848b-45f6-a4cb-335d28092aa7);\n\
            Lock(S_PLA_Tavern_RoomDoor3_0c1f1b9e-1234-4abc-9def-0123456789ab,(ITEM)S_PLA_RoomDoorKey_0c1f1b9e-1234-4abc-9def-0123456789ab);\n\
            TeleportTo(S_DEN_Gate_567055bf-ffeb-4236-8a61-e53877397fde, S_CRE_CaptainJustOutsideDoorArea_567055bf-ffeb-4236-8a61-e53877397fde);";
        let found: Vec<String> = story_doors(script).collect();
        assert_eq!(
            found,
            vec!["S_CRE_MonasteryMainDoor_b50ee98d-848b-45f6-a4cb-335d28092aa7", "S_PLA_Tavern_RoomDoor3_0c1f1b9e-1234-4abc-9def-0123456789ab", "S_DEN_Gate_567055bf-ffeb-4236-8a61-e53877397fde"],
            "keys and places are no doors"
        );
    }

    /// A string attribute's value.
    fn string(text: &str) -> Vec<u8> {
        [text.as_bytes(), &[0]].concat()
    }

    /// An LSF file (the layout without sibling links) of these nodes.
    fn lsf(content: &[Node<'_>]) -> Vec<u8> {
        // The names' table: one chain holding every name used.
        let mut words: Vec<&str> = Vec::new();
        for (kind, _, attributes) in content {
            words.push(kind);
            words.extend(attributes.iter().map(|a| a.0));
        }
        words.sort_unstable();
        words.dedup();
        let index = |w: &str| words.iter().position(|x| *x == w).unwrap_or(0) as u32;
        let mut table = 1u32.to_le_bytes().to_vec();
        table.extend((words.len() as u16).to_le_bytes());
        for w in &words {
            table.extend((w.len() as u16).to_le_bytes());
            table.extend(w.as_bytes());
        }
        let (mut nodes, mut attributes, mut values) = (Vec::new(), Vec::new(), Vec::new());
        for (n, (kind, parent, found)) in content.iter().enumerate() {
            nodes.extend(index(kind).to_le_bytes());
            nodes.extend((-1i32).to_le_bytes());
            nodes.extend(parent.to_le_bytes());
            for (key, of, value) in found {
                attributes.extend(index(key).to_le_bytes());
                attributes.extend((of | (value.len() as u32) << 6).to_le_bytes());
                attributes.extend((n as i32).to_le_bytes());
                values.extend(value);
            }
        }
        let mut out = b"LSOF".to_vec();
        out.extend(7u32.to_le_bytes());
        out.extend(0u64.to_le_bytes());
        for section in [&table, &Vec::new(), &nodes, &attributes, &values] {
            out.extend((section.len() as u32).to_le_bytes());
            out.extend(0u32.to_le_bytes());
        }
        out.extend(0u32.to_le_bytes());
        out.extend(2u32.to_le_bytes());
        for section in [&table, &nodes, &attributes, &values] {
            out.extend(section.iter());
        }
        out
    }

    /// An LSF file with one `GameObjects` node for each (name, GUID), under a root.
    pub(crate) fn file(objects: &[(&str, &str)]) -> Vec<u8> {
        let mut nodes: Vec<Node<'_>> = vec![("Templates", -1, Vec::new())];
        nodes.extend(objects.iter().map(|(name, guid)| ("GameObjects", 0, vec![("Flag", 19, vec![1u8]), ("Name", 23, string(name)), ("MapKey", 22, string(guid))])));
        lsf(&nodes)
    }

    #[test]
    fn an_object_that_leads_elsewhere_is_read_with_where_to() {
        let (door, spot) = ("2647dac6-234b-4e6f-8321-f88e95359fc4", "724cb1a0-d1f1-4299-af07-5127a6ec5499");
        let bytes = lsf(&[
            ("GameObjects", -1, vec![("Name", 23, string("S_Door")), ("MapKey", 22, string(door))]),
            ("OnUsePeaceActions", 0, Vec::new()),
            ("Action", 1, vec![("ActionType", 4, 3i32.to_le_bytes().to_vec())]),
            ("Attributes", 2, vec![("Target", 22, string(spot))]),
        ]);
        assert_eq!(parse(&bytes).unwrap(), vec![Object { name: "S_Door".into(), guid: door.into(), teleport: Some(spot.into()), ..Object::default() }]);
        let hole = lsf(&[
            ("GameObjects", -1, vec![("Name", 23, string("S_Vent")), ("MapKey", 22, string(door))]),
            ("OnUsePeaceActions", 0, Vec::new()),
            ("Action", 1, vec![("ActionType", 4, 3i32.to_le_bytes().to_vec())]),
            ("Attributes", 2, vec![("Target", 22, string(spot)), ("Conditions", 23, string("Tagged('WEIGHT_TINY', context.Source)"))]),
        ]);
        assert_eq!(parse(&hole).unwrap()[0].teleport, None, "a crawl-hole is no way for the party");
    }

    #[test]
    fn a_level_s_objects_are_read_with_their_names_and_guids() {
        let door = ("S_TUT_Start_Door_001", "691bc533-4696-4df1-aaca-55fe647b8678");
        let ladder = ("TOOL_Ladder_MF_Membrane_3H_A_002", "a8e40469-0efa-4077-b125-47058511202e");
        let objects = parse(&file(&[door, ladder])).unwrap();
        assert_eq!(objects.len(), 2);
        assert_eq!(objects[0], Object { name: door.0.into(), guid: door.1.into(), ..Object::default() });
        assert_eq!(objects[1].id(), "TOOL_Ladder_MF_Membrane_3H_A_002_a8e40469-0efa-4077-b125-47058511202e");
        assert!(parse(b"LSOFxxxx").is_err());
        assert!(parse(&[]).is_err());
    }
}
