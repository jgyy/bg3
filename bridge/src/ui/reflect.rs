//! Noesis's own reflection: an element's class and whether it derives from another.
//!
//! The game is built without C++ run-time type information (a vtable's type_info slot is null), so classes are read
//! the way Noesis reads them: every Noesis object answers `GetClassType()` (the third virtual function, index 2 of
//! every vtable) with its `TypeClass`; `Type::GetName()` names it and `TypeClass::GetBase()` climbs to its base. The
//! classes the bridge checks against come from each class's `StaticGetClassType`.

use std::collections::HashMap;
use std::ffi::{c_char, CStr};
use std::sync::Mutex;

/// `GetClassType`'s index in every Noesis vtable.
const GET_CLASS_TYPE: usize = 2;

/// The two reflection functions.
#[derive(Clone, Copy)]
pub struct Reflect {
    /// `Noesis::Type::GetName() const`
    pub name: unsafe extern "C" fn(usize) -> *const c_char,
    /// `Noesis::TypeClass::GetBase() const`
    pub base: unsafe extern "C" fn(usize) -> usize,
}

/// Answers already worked out: (class, target class) to whether it derives.
static DERIVES: Mutex<Option<HashMap<(usize, usize), bool>>> = Mutex::new(None);

/// The `TypeClass` of the Noesis object at `obj`.
///
/// # Safety
/// `obj` must point at a live Noesis object (a `BaseObject`).
pub unsafe fn class_of(obj: usize) -> usize {
    let vtable = *(obj as *const usize);
    let f: unsafe extern "C" fn(usize) -> usize = std::mem::transmute::<usize, unsafe extern "C" fn(usize) -> usize>(*((vtable + 8 * GET_CLASS_TYPE) as *const usize));
    f(obj)
}

/// A class's name (`TextBlock`, or the game's own names for its classes).
///
/// # Safety
/// `class` must be a valid `TypeClass` (or 0).
pub unsafe fn name(r: Reflect, class: usize) -> String {
    if class == 0 {
        return String::new();
    }
    let p = (r.name)(class);
    if p.is_null() {
        String::new()
    } else {
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

/// Whether `class` is `target` or derives from it.
///
/// # Safety
/// Both must be valid `TypeClass`es (or 0).
pub unsafe fn derives(r: Reflect, class: usize, target: usize) -> bool {
    if class == 0 || target == 0 {
        return false;
    }
    if let Ok(cache) = DERIVES.lock() {
        if let Some(&known) = cache.as_ref().and_then(|c| c.get(&(class, target))) {
            return known;
        }
    }
    let mut c = class;
    let mut answer = false;
    for _ in 0..64 {
        if c == target {
            answer = true;
            break;
        }
        c = (r.base)(c);
        if c == 0 {
            break;
        }
    }
    if let Ok(mut cache) = DERIVES.lock() {
        cache.get_or_insert_with(HashMap::new).insert((class, target), answer);
    }
    answer
}
