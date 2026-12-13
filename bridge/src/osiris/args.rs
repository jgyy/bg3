//! Osiris argument lists (`COsiArgumentDesc`): read the ones the engine sends with an event, build the ones the bot
//! sends with a call or query, and read back what a query filled in.
//!
//! The layout, from `libOsiris.so`'s own code (`COsiArgumentDesc::COsiArgumentDesc`, `~COsiArgumentDesc`,
//! `SetAnyString`): 24 bytes, the next argument at 0, the value at 8 (a 32-bit integer or float in its low half, a
//! 64-bit integer, or a string pointer), the type at 16 (`u16`), and at 18 a flag that is 0 when the argument owns
//! its string (allocated with Osiris's allocator, freed by the destructor). Types 1 to 5 are integer, 64-bit integer,
//! real, string and GUID string; higher types are aliases of those (`CHARACTER`, `ITEM` ...); 0x7f is a handle.

use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::OnceLock;

use serde_json::Value;

/// `INTEGER`.
pub const INTEGER: u16 = 1;
/// `INTEGER64`.
pub const INTEGER64: u16 = 2;
/// `REAL`.
pub const REAL: u16 = 3;
/// `STRING`.
pub const STRING: u16 = 4;
/// `GUIDSTRING`.
pub const GUIDSTRING: u16 = 5;
/// An opaque handle.
pub const HANDLE: u16 = 0x7f;

/// One argument, laid out as Osiris lays out `COsiArgumentDesc`.
#[repr(C)]
#[derive(Debug)]
pub struct ArgDesc {
    /// the next argument, or null
    pub next: *mut ArgDesc,
    /// the value: integer or float in the low 32 bits, a 64-bit integer, or a string pointer
    pub value: u64,
    /// the Osiris type (1 to 5, an alias, or 0x7f)
    pub type_id: u16,
    /// 0 when the argument owns its string (Osiris frees it), else 1
    pub not_owned: u8,
    /// padding to 24 bytes
    pub pad: [u8; 5],
}

impl ArgDesc {
    /// An argument of type `type_id` with no value yet (an out-parameter of a query).
    pub fn empty(type_id: u16) -> Self {
        ArgDesc { next: std::ptr::null_mut(), value: 0, type_id, not_owned: 1, pad: [0; 5] }
    }
}

/// The helpers `libOsiris.so` exports for its argument type, looked up once.
struct Helpers {
    /// `COsiArgumentDesc::IsStringType() const`
    is_string: Option<unsafe extern "C" fn(*const ArgDesc) -> bool>,
    /// `COsiArgumentDesc::GetDataSize(bool) const`
    data_size: Option<unsafe extern "C" fn(*const ArgDesc, bool) -> u64>,
    /// `COsiArgumentDesc::~COsiArgumentDesc()`
    destroy: Option<unsafe extern "C" fn(*mut ArgDesc)>,
}

/// Looks a symbol up in the process (where the Osiris library is loaded); null when it is not there.
pub(crate) fn symbol(name: &CStr) -> *mut c_void {
    // SAFETY: dlsym with RTLD_DEFAULT and a valid C string only looks the name up.
    unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) }
}

/// The helpers, found on first use.
fn helpers() -> &'static Helpers {
    /// The helpers, once found.
    static H: OnceLock<Helpers> = OnceLock::new();
    H.get_or_init(|| {
        let is_string = symbol(c"_ZNK16COsiArgumentDesc12IsStringTypeEv");
        let data_size = symbol(c"_ZNK16COsiArgumentDesc11GetDataSizeEb");
        let destroy = symbol(c"_ZN16COsiArgumentDescD1Ev");
        // SAFETY: each pointer is either null (None) or the exported function of that exact signature.
        unsafe {
            Helpers {
                is_string: (!is_string.is_null()).then(|| std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*const ArgDesc) -> bool>(is_string)),
                data_size: (!data_size.is_null()).then(|| std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*const ArgDesc, bool) -> u64>(data_size)),
                destroy: (!destroy.is_null()).then(|| std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut ArgDesc)>(destroy)),
            }
        }
    })
}

/// How a type's values are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// a 32-bit integer
    Int,
    /// a 64-bit integer
    Int64,
    /// a 32-bit float
    Real,
    /// a string pointer
    Str,
    /// a 32-bit handle
    Handle,
}

/// How `arg`'s value is stored (aliases are resolved through Osiris's own helpers).
fn kind_of(arg: &ArgDesc) -> Kind {
    match arg.type_id {
        INTEGER => Kind::Int,
        INTEGER64 => Kind::Int64,
        REAL => Kind::Real,
        STRING | GUIDSTRING => Kind::Str,
        HANDLE | 0 => Kind::Handle,
        _ => {
            let h = helpers();
            // SAFETY: the helpers only read the argument's type.
            if h.is_string.is_some_and(|f| unsafe { f(arg) }) {
                Kind::Str
            } else if h.data_size.is_some_and(|f| unsafe { f(arg, false) } == 8) {
                Kind::Int64
            } else {
                Kind::Int
            }
        }
    }
}

/// The value of one argument, as JSON.
///
/// # Safety
/// `arg` must be a valid argument whose string (for string types) is null or a valid C string.
pub unsafe fn read_one(arg: &ArgDesc) -> Value {
    match kind_of(arg) {
        Kind::Int => Value::from(arg.value as u32 as i32),
        Kind::Int64 => Value::from(arg.value as i64),
        Kind::Real => serde_json::Number::from_f64(f32::from_bits(arg.value as u32) as f64).map(Value::Number).unwrap_or(Value::Null),
        Kind::Handle => Value::from(arg.value as u32),
        Kind::Str => {
            let p = arg.value as *const c_char;
            if p.is_null() {
                Value::Null
            } else {
                Value::from(CStr::from_ptr(p).to_string_lossy().into_owned())
            }
        }
    }
}

/// Every value of an argument list, as JSON (at most 64: a safety net against a corrupt list).
///
/// # Safety
/// `head` must be null or the first of a valid list of arguments.
pub unsafe fn read_list(mut head: *const ArgDesc) -> Vec<Value> {
    let mut out = Vec::new();
    while let Some(arg) = head.as_ref() {
        out.push(read_one(arg));
        head = arg.next;
        if out.len() >= 64 {
            break;
        }
    }
    out
}

/// An argument list built for a call or query: the arguments and the strings they point at live as long as it.
pub struct ArgList {
    /// the arguments, linked in order (the vector is never resized after linking, so the links stay valid)
    args: Vec<ArgDesc>,
    /// the strings the bot passed in
    strings: Vec<CString>,
}

/// What is wrong with a value the bot passed in.
#[derive(Debug, PartialEq, Eq)]
pub struct BadArg(pub String);

impl ArgList {
    /// Builds the list for a function whose parameters have `types`, from the bot's `values` (null for an
    /// out-parameter; a string, number or bool otherwise).
    pub fn build(types: &[u16], values: &[Value]) -> Result<Self, BadArg> {
        if types.len() != values.len() {
            return Err(BadArg(format!("{} arguments for {} parameters", values.len(), types.len())));
        }
        let mut list = ArgList { args: Vec::with_capacity(types.len()), strings: Vec::new() };
        for (i, (&t, v)) in types.iter().zip(values).enumerate() {
            let mut arg = ArgDesc::empty(t);
            let kind = kind_of(&arg);
            match (kind, v) {
                (_, Value::Null) => {}
                (Kind::Str, Value::String(s)) => {
                    let c = CString::new(s.as_str()).map_err(|_| BadArg(format!("argument {i} has a NUL byte")))?;
                    arg.value = c.as_ptr() as u64;
                    list.strings.push(c);
                }
                (Kind::Int | Kind::Handle, Value::Number(n)) => arg.value = n.as_i64().ok_or_else(|| BadArg(format!("argument {i} is not an integer")))? as i32 as u32 as u64,
                (Kind::Int, Value::Bool(b)) => arg.value = u64::from(*b),
                (Kind::Int64, Value::Number(n)) => arg.value = n.as_i64().ok_or_else(|| BadArg(format!("argument {i} is not an integer")))? as u64,
                (Kind::Real, Value::Number(n)) => arg.value = u64::from((n.as_f64().unwrap_or(0.0) as f32).to_bits()),
                (k, v) => return Err(BadArg(format!("argument {i}: {v} does not fit a {k:?} parameter"))),
            }
            list.args.push(arg);
        }
        let base = list.args.as_mut_ptr();
        for i in 1..list.args.len() {
            // SAFETY: both indices are in bounds, and the vector is not resized from here on.
            unsafe { (*base.add(i - 1)).next = base.add(i) };
        }
        Ok(list)
    }

    /// The first argument (null for a function without parameters), to hand to Osiris.
    pub fn head(&mut self) -> *mut ArgDesc {
        if self.args.is_empty() {
            std::ptr::null_mut()
        } else {
            self.args.as_mut_ptr()
        }
    }

    /// Every value now in the list (a query fills its out-parameters in).
    pub fn values(&self) -> Vec<Value> {
        // SAFETY: the list's strings are ours (alive) or set by Osiris (valid C strings).
        self.args.iter().map(|a| unsafe { read_one(a) }).collect()
    }
}

impl Drop for ArgList {
    fn drop(&mut self) {
        // Strings a query wrote in belong to the argument (flag 0): Osiris's destructor frees them. It also frees the
        // rest of the list through `next`, so each argument is unlinked first; the boxes themselves are ours.
        let destroy = helpers().destroy;
        for arg in &mut self.args {
            arg.next = std::ptr::null_mut();
            if arg.not_owned == 0 && arg.value != 0 && kind_of(arg) == Kind::Str {
                if let Some(f) = destroy {
                    // SAFETY: the argument is unlinked and owns its Osiris-allocated string.
                    unsafe { f(arg) };
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_layout_is_osiris_s() {
        assert_eq!(std::mem::size_of::<ArgDesc>(), 24);
        assert_eq!(std::mem::offset_of!(ArgDesc, value), 8);
        assert_eq!(std::mem::offset_of!(ArgDesc, type_id), 16);
        assert_eq!(std::mem::offset_of!(ArgDesc, not_owned), 18);
    }

    #[test]
    fn values_round_trip_through_a_list() {
        let mut list = ArgList::build(&[STRING, INTEGER, REAL, INTEGER64, GUIDSTRING], &[json!("abc"), json!(-5), json!(1.5), json!(1i64 << 40), Value::Null]).unwrap();
        assert!(!list.head().is_null());
        assert_eq!(list.values(), vec![json!("abc"), json!(-5), json!(1.5), json!(1i64 << 40), Value::Null]);
        // SAFETY: the list is valid and alive.
        let linked = unsafe { read_list(list.head()) };
        assert_eq!(linked.len(), 5);
    }

    #[test]
    fn a_wrong_count_or_kind_is_refused() {
        assert!(ArgList::build(&[STRING], &[]).is_err());
        assert!(ArgList::build(&[INTEGER], &[json!("x")]).is_err());
        assert!(ArgList::build(&[REAL], &[json!(true)]).is_err());
    }
}
