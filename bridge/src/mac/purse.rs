//! What a character's rests give it (spell slots, rages, dice ...), counted and spent as the game counts and spends it.
//!
//! No built-in of the story's spends any of it: `AddActionPoints` does so for the turn's action alone. The engine's function under that one takes any resource, of any level, and its HUD shows
//! what it took as spent (a square left empty). The bridge calls it as `AddActionPoints` does, on the story's thread.
//!
//! The functions are the executable's own, called the way its own code calls them (the compiler gave some of them conventions of their own) and the counts are read where that code reads them. So
//! all of it holds for one build of the game only: the code it was read from is compared first ([`KNOWN`]), and in any other build the bridge refuses.

use std::ffi::{c_char, CString};
use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::{json, Value};

use super::macho;

/// The names of what is used, in the executable's symbol table.
mod names {
    /// `esv::OsirisGameFunctions::AddActionPoints`: how the spender is called
    pub const ADD_ACTION_POINTS: &str = "_ZN3esv19OsirisGameFunctions15AddActionPointsEPN3osi18ExecutionParameterE";
    /// `esv::StoryUtils::OsirisParamGUIDToCharacter`
    pub const TO_CHARACTER: &str = "_ZN3esv10StoryUtils26OsirisParamGUIDToCharacterEPKN3osi18ExecutionParameterEb";
    /// `eoc::action_resource::LEGACY_GetActionResourceMaxAmount`: how the counts lie in a character's component
    pub const MOST: &str = "_ZN3eoc15action_resource33LEGACY_GetActionResourceMaxAmountERKN3ecs9EntityRefERKN2ls4GuidEi";
    /// `ecs::EntityWorld::GetComponent<eoc::ActionResourcesComponent const>`
    pub const COUNTS: &str = "_ZN3ecs11EntityWorld12GetComponentIKN3eoc24ActionResourcesComponentELb1EEEPT_N2ls2IDINS_18EntityHandleTraitsEEENSt3__117integral_constantIbLb0EEE";
    /// `ecs::EntityWorld::GetComponent<eoc::BoostsContainerComponent const>`
    pub const BOOSTS: &str = "_ZN3ecs11EntityWorld12GetComponentIKN3eoc24BoostsContainerComponentELb1EEEPT_N2ls2IDINS_18EntityHandleTraitsEEENSt3__117integral_constantIbLb0EEE";
    /// `ls::Guid::ParseFromString`
    pub const PARSE_GUID: &str = "_ZN2ls4Guid15ParseFromStringERKNS_11_StringViewIcEE";
    /// `esv::EocServer::m_ptr`
    pub const SERVER: &str = "_ZN3esv9EocServer5m_ptrE";
    /// the place of `esv::ActionResourceSystem` among the world's systems
    pub const SYSTEM_INDEX: &str = "_ZN2ls6TypeIdIN3esv20ActionResourceSystemEN3ecs14SystemsContextEE11m_TypeIndexE";
    /// `esv::ActionResourceSystem`'s vtable, by which that system is known
    pub const SYSTEM_VTABLE: &str = "_ZTVN3esv20ActionResourceSystemE";
    /// all of them
    pub const ALL: [&str; 9] = [ADD_ACTION_POINTS, TO_CHARACTER, MOST, COUNTS, BOOSTS, PARSE_GUID, SERVER, SYSTEM_INDEX, SYSTEM_VTABLE];
}

/// Where in `AddActionPoints` the spender is called.
const CALLS_SPENDER: usize = 0x1c4;
/// The code all this was read from: how long each function is, and what it hashes to ([`hash`]). `AddActionPoints`, the spender, `OsirisParamGUIDToCharacter`, `LEGACY_GetActionResourceMaxAmount`.
const KNOWN: [(usize, u64); 4] = [(0x208, 0xcefbd65026aa8bc7), (0x3dc, 0xae3648c2bbf27d35), (0x12c, 0xb6f3092e08c4c937), (0x140, 0xd168167de8e960fc)];

/// Where the engine keeps what is asked for, in bytes from the start of the thing it belongs to.
mod at {
    /// the server's world of entities
    pub const WORLD: usize = 0x288;
    /// the world's systems, and how long the entry of each is
    pub const SYSTEMS: (usize, usize) = (0x30, 0xf8);
    /// what of the world a view of it points to
    pub const VIEW: (usize, usize, usize) = (0x2d0, 0x258, 0x3c8);
    /// a character's entity
    pub const ENTITY: usize = 0x10;
    /// the flags of a character, and the one of them it bears when it is no more
    pub const GONE: (usize, u8) = (0x19, 8);
    /// the kinds of resource a character has, how many, and what it has of each
    pub const KINDS: (usize, usize, usize) = (0x20, 0x2c, 0x30);
    /// how long the entry of a kind's counts is, and where in it their number stands
    pub const OF_KIND: (usize, usize) = (0x10, 0xc);
    /// how long one count is, and where in it its level, its value and its most stand
    pub const COUNT: (usize, usize, usize, usize) = (0xb0, 0x10, 0x18, 0x20);
}

/// The most kinds of resource, and the most levels of one, a character is taken to have: past these the layout is not the one known.
const SANE: (i32, i32) = (400, 40);

/// The engine's own 16 bytes of a GUID.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Guid(u64, u64);

/// A view of the entities' world, as the engine's functions take it.
#[repr(C)]
struct View {
    /// the world
    world: usize,
    /// the world again
    again: usize,
    /// what it stores
    stored: usize,
    /// its queries
    queries: usize,
    /// its changes
    changes: usize,
}

/// `esv::ActionResourceSystem::LEGACY_IncreaseResourceValue(view, entity, boosts, resource, by, level, _, _, told)`, as `AddActionPoints` calls it.
type Spender = unsafe extern "C" fn(usize, *const View, *const u64, usize, *const Guid, f64, i32, bool, bool, *mut bool) -> bool;
/// `ecs::EntityWorld::GetComponent<..>(entity)`.
type Component = unsafe extern "C" fn(usize, u64) -> usize;

/// The engine's functions and globals, once found and known for those all this was read from.
struct Engine {
    /// spends (or gives back) some of a character's resource
    spender: Spender,
    /// the character of a GUID
    to_character: unsafe extern "C" fn(*const c_char, bool) -> usize,
    /// a character's counts
    counts: Component,
    /// what boosts lie on a character
    boosts: Component,
    /// a GUID's 16 bytes from its 36 letters
    parse: unsafe extern "C" fn(*const u8, i32) -> Guid,
    /// where the pointer to the server lies
    server: usize,
    /// where the place of the resources' system among the world's lies
    system_index: usize,
    /// what the first word of that system is
    system_is: usize,
}

/// One resource of one character asked about, and what is to change of it.
#[derive(Debug, Clone, Deserialize)]
pub struct Ask {
    /// whose: the character's GUID (its name before it may stay)
    who: String,
    /// the resource's GUID
    resource: String,
    /// of what level (a spell slot's; 0 for what has none)
    #[serde(default)]
    level: i32,
    /// how many to add to it (below nothing: spent), never past none or the most there are
    #[serde(default)]
    by: f64,
}

/// What `bytes` hash to (FNV-1a).
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3))
}

/// Where the branch-and-link instruction `word`, at `addr`, goes.
fn target(word: u32, addr: usize) -> Option<usize> {
    let words = ((word & 0x03ff_ffff) << 6) as i32 >> 6;
    (word >> 26 == 0b10_0101).then(|| addr.wrapping_add_signed(words as isize * 4))
}

/// Whether `text` ends in a GUID as the engine reads one.
fn is_guid(text: &str) -> bool {
    let from = text.len().saturating_sub(36);
    let Some(guid) = text.get(from..).filter(|guid| guid.len() == 36) else { return false };
    guid.bytes().enumerate().all(|(i, b)| if [8, 13, 18, 23].contains(&i) { b == b'-' } else { b.is_ascii_hexdigit() })
}

/// The word at `addr`.
///
/// # Safety
/// `addr` must be mapped, and aligned for a `T`.
unsafe fn read<T: Copy>(addr: usize) -> T {
    std::ptr::read(addr as *const T)
}

/// Finds the engine's functions, and compares them with those all this was read from.
fn find() -> Result<Engine, String> {
    let found = macho::lookup(&names::ALL).map_err(|e| format!("cannot read the executable's symbols: {e}"))?;
    let at = |name: &str| found.get(name).map(|s| s.addr).ok_or_else(|| format!("no symbol {name}"));
    let adds = at(names::ADD_ACTION_POINTS)?;
    // SAFETY: the instruction lies inside the function, whose length is compared below (a shorter one is followed by others: the text is mapped).
    let call: u32 = unsafe { read(adds + CALLS_SPENDER) };
    let spender = target(call, adds + CALLS_SPENDER).ok_or("AddActionPoints is not the one known")?;
    for (addr, (long, is)) in [adds, spender, at(names::TO_CHARACTER)?, at(names::MOST)?].into_iter().zip(KNOWN) {
        // SAFETY: the executable's own code, mapped for the life of the process; the spender's address is compared by its code only where `AddActionPoints` was the known one already.
        if hash(unsafe { std::slice::from_raw_parts(addr as *const u8, long) }) != is {
            return Err("this build of the game is not the one its resources are known of".into());
        }
    }
    // SAFETY: the functions are those the signatures were read from, as just compared.
    unsafe {
        Ok(Engine {
            spender: std::mem::transmute::<usize, Spender>(spender),
            to_character: std::mem::transmute::<usize, unsafe extern "C" fn(*const c_char, bool) -> usize>(at(names::TO_CHARACTER)?),
            counts: std::mem::transmute::<usize, Component>(at(names::COUNTS)?),
            boosts: std::mem::transmute::<usize, Component>(at(names::BOOSTS)?),
            parse: std::mem::transmute::<usize, unsafe extern "C" fn(*const u8, i32) -> Guid>(at(names::PARSE_GUID)?),
            server: at(names::SERVER)?,
            system_index: at(names::SYSTEM_INDEX)?,
            // (A vtable's functions begin after two words of its own.)
            system_is: at(names::SYSTEM_VTABLE)? + 16,
        })
    }
}

/// The engine's functions, looked for once.
fn engine() -> Result<&'static Engine, String> {
    /// What was found.
    static ENGINE: OnceLock<Result<Engine, String>> = OnceLock::new();
    let found = ENGINE.get_or_init(|| {
        let found = find();
        crate::log!("purse: {}", found.as_ref().err().map_or("the engine's own count of resources is at hand", String::as_str));
        found
    });
    found.as_ref().map_err(Clone::clone)
}

/// The value and the most of the count of `resource`, of `level`, in a character's `counts`.
///
/// # Safety
/// `counts` must be a character's `eoc::ActionResourcesComponent`.
unsafe fn count(counts: usize, resource: Guid, level: i32) -> Option<(f64, f64)> {
    let (kinds, number, of): (usize, i32, usize) = (read(counts + at::KINDS.0), read(counts + at::KINDS.1), read(counts + at::KINDS.2));
    if kinds == 0 || of == 0 || !(0..=SANE.0).contains(&number) {
        return None;
    }
    let kind = (0..number as usize).find(|i| read::<Guid>(kinds + i * std::mem::size_of::<Guid>()) == resource)?;
    let entry = of + kind * at::OF_KIND.0;
    let (levels, number): (usize, i32) = (read(entry), read(entry + at::OF_KIND.1));
    if levels == 0 || !(0..=SANE.1).contains(&number) {
        return None;
    }
    let one = (0..number as usize).map(|i| levels + i * at::COUNT.0).find(|one| read::<i32>(one + at::COUNT.1) == level)?;
    Some((read(one + at::COUNT.2), read(one + at::COUNT.3)))
}

/// Does what is asked, on the story's thread: what the character has of it then, and the most it may have.
fn one(engine: &Engine, ask: &Ask) -> Result<Value, String> {
    if !is_guid(&ask.who) || !is_guid(&ask.resource) {
        return Err(format!("no GUID: {} or {}", ask.who, ask.resource));
    }
    let who = CString::new(ask.who.as_str()).map_err(|e| e.to_string())?;
    // SAFETY: the engine's own functions, compared with those the calls were read from, on the thread its own calls of them run on; every pointer followed is one it follows itself.
    unsafe {
        let server: usize = read(engine.server);
        let world: usize = if server == 0 { 0 } else { read(server + at::WORLD) };
        if world == 0 {
            return Err("no world is loaded".into());
        }
        let character = (engine.to_character)(who.as_ptr(), true);
        if character == 0 || read::<u8>(character + at::GONE.0) & at::GONE.1 != 0 {
            return Err(format!("no character {}", ask.who));
        }
        let entity: u64 = read(character + at::ENTITY);
        let resource = (engine.parse)(ask.resource.as_ptr(), 36);
        let look = || match (engine.counts)(world, entity) {
            0 => None,
            counts => count(counts, resource, ask.level),
        };
        let Some((value, most)) = look() else { return Ok(json!({ "value": Value::Null, "most": Value::Null })) };
        let by = (value + ask.by).clamp(0.0, most.max(value)) - value;
        if by != 0.0 {
            let system: usize = read(read::<usize>(world + at::SYSTEMS.0) + read::<i32>(engine.system_index) as usize * at::SYSTEMS.1);
            if system == 0 || read::<usize>(system) != engine.system_is {
                return Err("the resources' system is not where it was".into());
            }
            let view = View { world, again: world, stored: read(world + at::VIEW.0), queries: world + at::VIEW.1, changes: world + at::VIEW.2 };
            (engine.spender)(system, &view, &entity, (engine.boosts)(world, entity), &resource, by, ask.level, false, false, std::ptr::null_mut());
        }
        let (value, most) = look().unwrap_or((value, most));
        Ok(json!({ "value": value, "most": most }))
    }
}

/// Whether the engine's functions are at hand, looked for on the caller's thread (it takes a moment: not on one of the game's).
pub fn ready() -> Result<(), String> {
    engine().map(|_| ())
}

/// Does each of `asks`, in order, on the story's thread: what is had of each then, or what was wrong.
pub fn run(asks: &[Ask]) -> Vec<Value> {
    asks.iter().map(|ask| engine().and_then(|engine| one(engine, ask)).unwrap_or_else(|e| json!({ "error": e }))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_is_followed_both_ways() {
        // (`bl` from 0x105530424 to 0x1050443ec, as in the game.)
        let back = 0x9400_0000 | (((0x1050443ec_i64 - 0x105530424_i64) / 4) as u32 & 0x03ff_ffff);
        assert_eq!(target(back, 0x105530424), Some(0x1050443ec));
        assert_eq!(target(0x9400_0002, 0x1000), Some(0x1008));
        assert_eq!(target(0xd503_201f, 0x1000), None, "no call");
    }

    #[test]
    fn a_guid_is_told_from_other_words() {
        assert!(is_guid("d136c5d9-0ff0-43da-acce-a74a07f8d6bf"));
        assert!(is_guid("S_Player_Laezel_58a69333-40bf-8358-1d17-fff240d7fb12"), "the name before it stays");
        assert!(!is_guid("SpellSlot") && !is_guid("d136c5d9_0ff0-43da-acce-a74a07f8d6bf") && !is_guid(""));
    }

    #[test]
    fn a_count_is_read_where_the_engine_keeps_it() {
        let (slot, dice) = (Guid(1, 2), Guid(3, 4));
        let mut levels = vec![0u8; at::COUNT.0 * 2];
        for (i, (level, value, most)) in [(1i32, 3.0f64, 4.0f64), (2, 0.0, 3.0)].into_iter().enumerate() {
            let from = i * at::COUNT.0;
            levels[from + at::COUNT.1..][..4].copy_from_slice(&level.to_ne_bytes());
            levels[from + at::COUNT.2..][..8].copy_from_slice(&value.to_ne_bytes());
            levels[from + at::COUNT.3..][..8].copy_from_slice(&most.to_ne_bytes());
        }
        let kinds = [dice, slot];
        let of = [(0usize, 0i32, 0i32), (levels.as_ptr() as usize, 2, 2)];
        let mut component = [0u64; 8];
        component[at::KINDS.0 / 8] = kinds.as_ptr() as u64;
        component[at::KINDS.1 / 8] = 2 << 32 | 2;
        component[at::KINDS.2 / 8] = of.as_ptr() as u64;
        // SAFETY: a component as the engine lays it out, built above.
        let look = |what, level| unsafe { count(component.as_ptr() as usize, what, level) };
        assert_eq!((look(slot, 1), look(slot, 2)), (Some((3.0, 4.0)), Some((0.0, 3.0))));
        assert_eq!((look(slot, 3), look(dice, 0), look(Guid(9, 9), 0)), (None, None, None));
    }

    #[test]
    fn another_executable_is_refused() {
        assert!(find().is_err(), "the test's own binary is no game");
        assert_eq!(hash(b"a"), 0xaf63_dc4c_8601_ec8c, "FNV-1a, as the known code was hashed");
    }
}
