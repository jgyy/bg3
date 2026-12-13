//! An element's data (its `DataContext`), read with Noesis's reflection: what the game's own view models say about
//! what a widget shows, beyond its pictures (a map marker's kind, and whether its character wants to talk).
//!
//! A job runs on the UI's thread ([`crate::jobs::UI`]), as every reading of the UI does. The data's class and each
//! base's properties are listed by name and type; a path of property names goes into the objects they hold; plain
//! values (yes or no, numbers, text, a name of an enumeration, a point) are read through the property's own
//! `GetComponent`. [`read_each`] reads the same few values of every element of a class at once (every map marker).

use std::collections::HashMap;
use std::ffi::{c_char, CStr};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::OnceLock;

use serde_json::{json, Map, Value};

use super::{reflect, walk_all};
use crate::symbols;

/// The symbols reading data needs, beyond the UI's own.
const NAMES: [&str; 5] = [
    // FrameworkElement::GetDataContext() const
    "_ZNK6Noesis16FrameworkElement14GetDataContextEv",
    // TypeClass::GetNumProperties() const
    "_ZNK6Noesis9TypeClass16GetNumPropertiesEv",
    // TypeClass::GetProperty(unsigned) const
    "_ZNK6Noesis9TypeClass11GetPropertyEj",
    // SymbolManager::GetString(unsigned)
    "_ZN6Noesis13SymbolManager9GetStringEj",
    // TypeEnum::StaticGetClassType(TypeTag*)
    "_ZN6Noesis8TypeEnum18StaticGetClassTypeEPNS_7TypeTagIS0_EE",
];

/// Where a property keeps its name (a symbol), after its table of functions.
const PROPERTY_NAME: usize = 0x8;
/// Where a property keeps its type.
const PROPERTY_TYPE: usize = 0x10;
/// Where a type keeps its name (a symbol).
const TYPE_NAME: usize = 0x8;
/// A property's `GetComponent`'s place in its table of functions (after the two destructors, `IsReadOnly` and
/// `GetContent`).
const GET_COMPONENT: usize = 4;
/// Where a boxed value is counted as referenced.
const REFERENCES: usize = 0x8;
/// Where a boxed value of four bytes or one lies.
const BOXED: usize = 0xc;
/// Where a boxed value that wants eight-byte places lies (a string).
const BOXED_WIDE: usize = 0x10;
/// Where an enumeration's type keeps its values' array, and how many there are.
const ENUM_VALUES: (usize, usize) = (0x20, 0x28);
/// The size of one of an enumeration's values (its name's symbol, then its number).
const ENUM_VALUE: usize = 16;
/// The bit of a string's capacity word that says its text lies in the string itself.
const INLINE: u32 = 0x0100_0000;
/// The longest text read.
const LONGEST: u32 = 4096;
/// How many classes up a data's properties are listed.
const BASES: usize = 8;

/// The functions, once looked up.
struct Fns {
    /// `FrameworkElement::GetDataContext`
    data_context: unsafe extern "C" fn(usize) -> usize,
    /// `TypeClass::GetNumProperties`
    count: unsafe extern "C" fn(usize) -> u32,
    /// `TypeClass::GetProperty`
    property: unsafe extern "C" fn(usize, u32) -> usize,
    /// `SymbolManager::GetString`
    string: unsafe extern "C" fn(u32) -> *const c_char,
    /// `TypeEnum::StaticGetClassType`
    enum_class: usize,
}

/// The functions (None when a symbol is missing).
static FNS: OnceLock<Option<Fns>> = OnceLock::new();

/// Looks the functions up, once.
fn fns() -> Result<&'static Fns, String> {
    FNS.get_or_init(|| {
        let syms: HashMap<String, symbols::Symbol> = symbols::lookup(&NAMES).ok()?;
        let at = |i: usize| syms.get(NAMES[i]).map(|s| s.addr);
        // SAFETY: each address is the named function, whose signature each field's type spells out.
        unsafe { Some(Fns { data_context: super::fp(at(0)?), count: super::fp(at(1)?), property: super::fp(at(2)?), string: super::fp(at(3)?), enum_class: at(4)? }) }
    })
    .as_ref()
    .ok_or_else(|| "the data of the UI cannot be read in this game".to_string())
}

/// The text of the symbol at `at`.
///
/// # Safety
/// `at` must point at a symbol of a live Noesis object.
unsafe fn symbol(f: &Fns, at: usize) -> String {
    let p = (f.string)(*(at as *const u32));
    if p.is_null() {
        String::new()
    } else {
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

/// The properties of the class `class` and of its bases: each property, its name and its type's name.
///
/// # Safety
/// `class` must be a live `TypeClass`.
unsafe fn properties(f: &Fns, base: unsafe extern "C" fn(usize) -> usize, class: usize) -> Vec<(usize, String, String)> {
    let mut out = Vec::new();
    let mut class = class;
    for _ in 0..BASES {
        if class == 0 {
            break;
        }
        for i in 0..(f.count)(class).min(512) {
            let property = (f.property)(class, i);
            if property == 0 {
                continue;
            }
            let kind = *((property + PROPERTY_TYPE) as *const usize);
            let kind = if kind == 0 { String::new() } else { symbol(f, kind + TYPE_NAME) };
            out.push((property, symbol(f, property + PROPERTY_NAME), kind));
        }
        class = base(class);
    }
    out
}

/// What `property` of the object at `object` holds, as its `GetComponent` boxes it (0 for nothing). The caller must
/// [`release`] it.
///
/// # Safety
/// Both must be live: a property of the object's class and the object.
unsafe fn component(property: usize, object: usize) -> usize {
    let table = *(property as *const usize);
    let mut out = 0usize;
    into(*((table + 8 * GET_COMPONENT) as *const usize), &mut out, property, object);
    out
}

/// Calls the C++ function at `function` with `a` and `b`, whose answer is an object written where the caller says
/// (a `Ptr<BaseComponent>`): `out`. On x86-64 that place is passed as the first argument.
///
/// # Safety
/// `function` must be such a function of two pointer-sized arguments, `out` a place for what it answers.
#[cfg(target_arch = "x86_64")]
unsafe fn into(function: usize, out: *mut usize, a: usize, b: usize) {
    let f = std::mem::transmute::<usize, unsafe extern "C" fn(*mut usize, usize, usize)>(function);
    f(out, a, b);
}

/// Calls the C++ function at `function` with `a` and `b`, whose answer is an object written where the caller says
/// (a `Ptr<BaseComponent>`): `out`. On ARM64 that place is passed in a register of its own (`x8`), which no
/// function type of Rust's names for an object of eight bytes.
///
/// # Safety
/// `function` must be such a function of two pointer-sized arguments, `out` a place for what it answers.
#[cfg(target_arch = "aarch64")]
unsafe fn into(function: usize, out: *mut usize, a: usize, b: usize) {
    std::arch::asm!("blr {f}", f = in(reg) function, in("x8") out, in("x0") a, in("x1") b, clobber_abi("C"));
}

/// Gives back a reference [`component`] took (an object whose last reference this was is left for the game's own
/// allocator to keep: a few bytes at most, and rarely, since what is asked about is held by the view model).
///
/// # Safety
/// `object` must be a live component.
unsafe fn release(object: usize) {
    if object != 0 {
        AtomicI32::from_ptr((object + REFERENCES) as *mut i32).fetch_sub(1, Ordering::AcqRel);
    }
}

/// The text of a boxed string, if it looks like one.
///
/// # Safety
/// `boxed` must be a live boxed string.
unsafe fn text(boxed: usize) -> Option<String> {
    for at in [boxed + BOXED_WIDE, boxed + BOXED] {
        let (size, capacity) = (*(at as *const u32), *((at + 4) as *const u32));
        if size > LONGEST || size > capacity & !(0xff << 24) {
            continue;
        }
        let bytes = if capacity & INLINE != 0 { (at + 8) as *const u8 } else { *((at + 8) as *const *const u8) };
        if bytes.is_null() {
            continue;
        }
        return Some(String::from_utf8_lossy(std::slice::from_raw_parts(bytes, size as usize)).into_owned());
    }
    None
}

/// The name an enumeration's type gives `value`.
///
/// # Safety
/// `kind` must be a live enumeration type.
unsafe fn named(f: &Fns, kind: usize, value: i32) -> Option<String> {
    let (values, count) = (*((kind + ENUM_VALUES.0) as *const usize), *((kind + ENUM_VALUES.1) as *const u32));
    if values == 0 || count > 1024 {
        return None;
    }
    // (An enumeration of one byte or two is boxed in as many: the rest of the four is not its value.)
    let masks = [u32::MAX, 0xffff, 0xff];
    masks.iter().find_map(|mask| {
        (0..count as usize).find_map(|i| {
            let entry = values + i * ENUM_VALUE;
            (*((entry + 8) as *const u64) == u64::from(value as u32 & mask)).then(|| symbol(f, entry))
        })
    })
}

/// A property of the object's class by its name: the property, its type and its type's name.
///
/// # Safety
/// `object` must be a live component.
unsafe fn property_named(ui: &super::Fns, f: &Fns, object: usize, name: &str) -> Option<(usize, usize, String)> {
    let class = reflect::class_of(object);
    properties(f, ui.reflect.base, class).into_iter().find(|(_, n, _)| n == name).map(|(property, _, kind)| (property, *((property + PROPERTY_TYPE) as *const usize), kind))
}

/// The value of a property of a plain type (yes or no, a number, text, an enumeration's name, a point), if it is one.
///
/// # Safety
/// As for [`component`], `kind` its property's type.
unsafe fn plain(ui: &super::Fns, f: &Fns, property: usize, kind: usize, kind_name: &str, object: usize) -> Option<Value> {
    let is_enum = kind != 0 && reflect::derives(ui.reflect, reflect::class_of(kind), super::static_class(f.enum_class));
    if !is_enum && !matches!(kind_name, "Bool" | "bool" | "Int32" | "int32_t" | "int" | "UInt32" | "uint32_t" | "Int16" | "Float" | "float" | "Single" | "String" | "Vector2" | "Point") {
        return None;
    }
    let boxed = component(property, object);
    if boxed == 0 {
        return Some(Value::Null);
    }
    let value = match kind_name {
        "Bool" | "bool" => Value::from(*((boxed + BOXED) as *const u8) != 0),
        "Int32" | "int32_t" | "int" => Value::from(*((boxed + BOXED) as *const i32)),
        "UInt32" | "uint32_t" => Value::from(*((boxed + BOXED) as *const u32)),
        "Int16" => Value::from(*((boxed + BOXED) as *const i16)),
        "Float" | "float" | "Single" => Value::from(*((boxed + BOXED) as *const f32)),
        "String" => text(boxed).map_or(Value::Null, Value::from),
        "Vector2" | "Point" => json!([*((boxed + BOXED) as *const f32), *((boxed + BOXED + 4) as *const f32)]),
        _ => {
            let number = *((boxed + BOXED) as *const i32);
            named(f, kind, number).map_or_else(|| Value::from(number), Value::from)
        }
    };
    release(boxed);
    Some(value)
}

/// The data context of the element at `element`.
///
/// # Safety
/// `element` must be a live visual.
unsafe fn context(ui: &super::Fns, f: &Fns, element: usize) -> Option<usize> {
    if !reflect::derives(ui.reflect, reflect::class_of(element), ui.classes().framework_element) {
        return None;
    }
    Some((f.data_context)(element)).filter(|&object| object != 0)
}

/// What the properties named one after another in `path` (but the last) lead to from `object`, then the last one's
/// plain value (None where something on the way is not there).
///
/// # Safety
/// `object` must be a live component.
unsafe fn follow(ui: &super::Fns, f: &Fns, object: usize, path: &str) -> Option<Value> {
    let mut steps: Vec<&str> = path.split('.').collect();
    let last = steps.pop()?;
    let mut object = object;
    let mut taken = Vec::new();
    for step in steps {
        let next = property_named(ui, f, object, step).map(|(property, _, _)| component(property, object));
        match next.filter(|&n| n != 0) {
            Some(n) => {
                taken.push(n);
                object = n;
            }
            None => {
                object = 0;
                break;
            }
        }
    }
    let value = if object == 0 { None } else { property_named(ui, f, object, last).and_then(|(property, kind, name)| plain(ui, f, property, kind, &name, object)) };
    for held in taken {
        release(held);
    }
    value
}

/// For every element shown whose class's name ends with `class`, the plain values its data holds along each of the
/// dotted paths `select` (null where there is none): `[{id, values: {path: value}}]`.
pub fn read_each(class: &str, select: &[String]) -> Result<Value, String> {
    let ui = super::fns()?;
    let f = fns()?;
    let mut out = Vec::new();
    for (element, _) in walk_all(ui, false) {
        // SAFETY: from the live tree.
        let found = unsafe {
            if !reflect::name(ui.reflect, reflect::class_of(element)).ends_with(class) {
                continue;
            }
            context(ui, f, element)
        };
        let Some(object) = found else { continue };
        // SAFETY: the data context of a shown element.
        let values: Map<String, Value> = select.iter().map(|path| (path.clone(), unsafe { follow(ui, f, object, path) }.unwrap_or(Value::Null))).collect();
        out.push(json!({ "id": element as u64, "values": values }));
    }
    Ok(Value::from(out))
}

/// The data of the element `id` (or of what the properties named in `path` lead to from it): its class, and each of
/// its properties with its type, and its value where it is a plain one.
pub fn read(id: u64, path: &[String]) -> Result<Value, String> {
    let ui = super::fns()?;
    let f = fns()?;
    let element = id as usize;
    if !walk_all(ui, true).iter().any(|&(at, _)| at == element) {
        return Err(format!("element {id} is not shown now"));
    }
    // SAFETY: the element is a live visual.
    let mut object = unsafe { context(ui, f, element) }.ok_or("the element has no data")?;
    let mut taken = Vec::new();
    let result = (|| {
        for step in path {
            // SAFETY: `object` is a live component: the data context, or what its property holds.
            let Some((property, _, _)) = (unsafe { property_named(ui, f, object, step) }) else { return Err(format!("no property {step}")) };
            // SAFETY: a property of the object's class.
            object = unsafe { component(property, object) };
            if object == 0 {
                return Err(format!("{step} holds nothing"));
            }
            taken.push(object);
        }
        // SAFETY: as above.
        let class = unsafe { reflect::class_of(object) };
        // SAFETY: the object's own class.
        let listed: Vec<Value> = unsafe { properties(f, ui.reflect.base, class) }
            .into_iter()
            .map(|(property, name, kind_name)| {
                let mut entry = Map::new();
                // SAFETY: a property of the object's class, the object live.
                if let Some(value) = unsafe { plain(ui, f, property, *((property + PROPERTY_TYPE) as *const usize), &kind_name, object) } {
                    entry.insert("value".into(), value);
                }
                entry.insert("name".into(), Value::from(name));
                entry.insert("type".into(), Value::from(kind_name));
                Value::Object(entry)
            })
            .collect();
        // SAFETY: the object's own class.
        Ok(json!({ "class": unsafe { reflect::name(ui.reflect, class) }, "properties": listed }))
    })();
    for held in taken {
        // SAFETY: each was taken with `component`.
        unsafe { release(held) };
    }
    result
}
