//! The story engine, Osiris (`libOsiris.so`, `libOsiris.dylib` on macOS).
//!
//! The game calls the Osiris library through the dynamic linker, so the bridge can stand in front of its exported
//! functions: on Linux by defining them here under their own names (a preloaded library's definition is the one the
//! game binds to), on macOS by pointing the game's imports of them at these hooks ([`crate::mac`]). Each hook does
//! its part and calls the real function ([`crate::behind`]).
//!
//! - `COsiris::RegisterDIVFunctions` hands Osiris the engine's callbacks; the bridge keeps the two it needs: `Call`
//!   and `Query`, through which the story runs the engine's built-in calls and queries (`TeleportToPosition`,
//!   `GetPosition` ...).
//! - `COsiris::GetFunctionMappings` answers the engine which built-ins the loaded story declares, with their handles
//!   and parameter types; the bridge keeps a copy (its [`Function`] catalog).
//! - `COsiris::Event` is every event the engine sends the story (`TurnStarted`, `DialogStarted`, `Died` ...): the
//!   bridge logs it for the bot and, on the story's own thread, runs the bot's waiting jobs ([`crate::jobs::STORY`]).
//! - `COsiris::Load` and `COsiris::InitGame` mark a story being loaded or started.
//!
//! To keep the story's thread passing through the bridge even when nothing happens, the bridge runs a repeating
//! story timer (`TimerLaunch`, answered by the `TimerFinished` event).

pub mod args;
pub mod events;

use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::RwLock;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use args::{ArgDesc, ArgList};

/// One built-in the loaded story declares (a call, a query or an event).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Function {
    /// its name
    pub name: String,
    /// its handle: what `Call`, `Query` and `Event` take
    pub id: u32,
    /// its parameters' Osiris types
    pub types: Vec<u16>,
}

/// What `COsiris::GetFunctionMappings` hands out per function (24 bytes, from its code).
#[repr(C)]
pub struct MappingInfo {
    /// the name
    pub name: *const c_char,
    /// the handle
    pub id: u32,
    /// how many parameters
    pub params: u32,
    /// each parameter's type, one byte each
    pub types: *const u8,
}

/// The loaded story's built-ins, by name and arity and by handle.
#[derive(Default)]
struct Catalog {
    /// name and parameter count to function
    by_key: HashMap<(String, usize), Function>,
    /// handle to function
    by_id: HashMap<u32, Function>,
}

/// The catalog of the story loaded now (empty before the first story loads).
static CATALOG: RwLock<Option<Catalog>> = RwLock::new(None);

/// The engine's `Call` callback (0 until registered).
static DIV_CALL: AtomicUsize = AtomicUsize::new(0);
/// The engine's `Query` callback (0 until registered).
static DIV_QUERY: AtomicUsize = AtomicUsize::new(0);

/// The type of the engine's `Call` and `Query` callbacks.
type DivFn = unsafe extern "C" fn(u32, *mut ArgDesc) -> bool;

/// The `COsiris` object (the `this` the engine passes to `COsiris::Event`), 0 until the first event.
static OSIRIS: AtomicUsize = AtomicUsize::new(0);

/// Set when a story was (re)loaded: the tick timer must be started again.
static REARM: AtomicBool = AtomicBool::new(true);
/// Milliseconds (since the bridge started) of the last tick, to restart a timer that stopped.
static LAST_TICK_MS: AtomicU64 = AtomicU64::new(0);
/// How many stories were loaded or started since the game started.
static STORIES: AtomicU64 = AtomicU64::new(0);

/// The name of the bridge's timer.
pub const TICK_TIMER: &str = "bg3bot_tick";
/// How often the tick timer fires, in milliseconds of game time (a request waits for the next tick: at 50 ms it waited
/// some 60 ms, which a step of dozens of requests felt as seconds; the story's own tick is finer than this).
const TICK_MS: i32 = 10;

/// How long after a request of the bot's is answered the story's thread stays for the next, in microseconds (the bot asks
/// it as soon as it has the answer, a fraction of a millisecond later). Set by `POST /configure` (`linger_us`).
static LINGER_US: AtomicU64 = AtomicU64::new(1_500);
/// How long the story's thread stays for the bot's requests at most after one event, in microseconds: the story's own
/// work waits meanwhile, a part of a frame. Set by `POST /configure` (`linger_most_us`).
static LINGER_MOST_US: AtomicU64 = AtomicU64::new(8_000);

/// Sets how long the story's thread stays for the bot's next request after answering one, and for how long at most
/// (microseconds; None leaves one as it is); what they are now.
pub fn set_linger(linger_us: Option<u64>, most_us: Option<u64>) -> (u64, u64) {
    if let Some(us) = linger_us {
        LINGER_US.store(us.min(50_000), Ordering::Relaxed);
    }
    if let Some(us) = most_us {
        LINGER_MOST_US.store(us.min(100_000), Ordering::Relaxed);
    }
    (LINGER_US.load(Ordering::Relaxed), LINGER_MOST_US.load(Ordering::Relaxed))
}

thread_local! {
    /// Set while this thread runs the bot's jobs (so that events they cause do not run jobs again).
    static IN_JOBS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Milliseconds of real time (the story's thread reads a clock that may run fast), for [`LAST_TICK_MS`]; never 0.
fn now_ms() -> u64 {
    crate::speed::real_ms().max(1)
}

/// The names Osiris exports the hooked functions under. (Each hook's `export_name` on Linux spells its own out
/// again: an attribute takes no constant.)
pub mod names {
    /// `COsiris::RegisterDIVFunctions(TOsirisInitFunction*)`
    pub const REGISTER_DIV_FUNCTIONS: &str = "_ZN7COsiris20RegisterDIVFunctionsEP19TOsirisInitFunction";
    /// `COsiris::GetFunctionMappings(MappingInfo**, unsigned*)`
    pub const GET_FUNCTION_MAPPINGS: &str = "_ZN7COsiris19GetFunctionMappingsEPP11MappingInfoPj";
    /// `COsiris::Load(COsiSmartBuf&)`
    pub const LOAD: &str = "_ZN7COsiris4LoadER12COsiSmartBuf";
    /// `COsiris::InitGame()`
    pub const INIT_GAME: &str = "_ZN7COsiris8InitGameEv";
    /// `COsiris::Event(unsigned, COsiArgumentDesc*)`
    pub const EVENT: &str = "_ZN7COsiris5EventEjP16COsiArgumentDesc";
}

/// The real function behind one of the hooks, found once (0 when missing).
macro_rules! real {
    ($name:expr) => {{
        static REAL: AtomicUsize = AtomicUsize::new(0);
        let mut p = REAL.load(Ordering::Relaxed);
        if p == 0 {
            p = crate::behind($name);
            REAL.store(p, Ordering::Relaxed);
        }
        p
    }};
}

/// Hook: the engine registers its callbacks with Osiris (`COsiris::RegisterDIVFunctions(TOsirisInitFunction*)`).
///
/// # Safety
/// Called by the game with its Osiris object and a valid table of five function pointers.
#[cfg_attr(target_os = "linux", export_name = "_ZN7COsiris20RegisterDIVFunctionsEP19TOsirisInitFunction")]
pub unsafe extern "C" fn hook_register_div_functions(this: *mut c_void, fns: *const usize) -> u64 {
    crate::start();
    if !fns.is_null() {
        DIV_CALL.store(*fns.add(1), Ordering::Release);
        DIV_QUERY.store(*fns.add(2), Ordering::Release);
        crate::log!("osiris: engine callbacks registered (call {:#x}, query {:#x})", *fns.add(1), *fns.add(2));
    }
    let real = real!(names::REGISTER_DIV_FUNCTIONS);
    if real == 0 {
        return 0;
    }
    let f: unsafe extern "C" fn(*mut c_void, *const usize) -> u64 = std::mem::transmute(real);
    f(this, fns)
}

/// Hook: the engine asks which built-ins the story declares (`COsiris::GetFunctionMappings(MappingInfo**, unsigned*)`).
///
/// # Safety
/// Called by the game with valid out-pointers.
#[cfg_attr(target_os = "linux", export_name = "_ZN7COsiris19GetFunctionMappingsEPP11MappingInfoPj")]
pub unsafe extern "C" fn hook_get_function_mappings(this: *mut c_void, out: *mut *mut MappingInfo, count: *mut u32) -> u64 {
    let real = real!(names::GET_FUNCTION_MAPPINGS);
    if real == 0 {
        return 0;
    }
    let f: unsafe extern "C" fn(*mut c_void, *mut *mut MappingInfo, *mut u32) -> u64 = std::mem::transmute(real);
    let r = f(this, out, count);
    if !out.is_null() && !count.is_null() {
        let (list, n) = (*out, *count as usize);
        crate::guard("learn functions", (), || learn(list, n));
    }
    r
}

/// Copies the engine's function mappings into the catalog.
///
/// # Safety
/// `list` must point at `n` valid mappings (or be null).
unsafe fn learn(list: *const MappingInfo, n: usize) {
    if list.is_null() {
        return;
    }
    let mut cat = Catalog::default();
    for i in 0..n {
        let m = &*list.add(i);
        if m.name.is_null() {
            continue;
        }
        let name = CStr::from_ptr(m.name).to_string_lossy().into_owned();
        let types = if m.types.is_null() { Vec::new() } else { std::slice::from_raw_parts(m.types, m.params as usize).iter().map(|&t| u16::from(t)).collect() };
        let f = Function { name: name.clone(), id: m.id, types };
        cat.by_key.insert((name, f.types.len()), f.clone());
        cat.by_id.insert(f.id, f);
    }
    crate::log!("osiris: {} built-ins in the story", cat.by_id.len());
    if let Ok(mut slot) = CATALOG.write() {
        *slot = Some(cat);
    }
}

/// Hook: a story is loaded from a save (`COsiris::Load(COsiSmartBuf&)`).
///
/// # Safety
/// Called by the game with its Osiris object and buffer.
#[cfg_attr(target_os = "linux", export_name = "_ZN7COsiris4LoadER12COsiSmartBuf")]
pub unsafe extern "C" fn hook_load(this: *mut c_void, buf: *mut c_void) -> u64 {
    crate::start();
    let real = real!(names::LOAD);
    if real == 0 {
        return 0;
    }
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> u64 = std::mem::transmute(real);
    let r = f(this, buf);
    story_loaded("load", r & 0xff != 0);
    r
}

/// Hook: a new story starts (`COsiris::InitGame()`).
///
/// # Safety
/// Called by the game with its Osiris object.
#[cfg_attr(target_os = "linux", export_name = "_ZN7COsiris8InitGameEv")]
pub unsafe extern "C" fn hook_init_game(this: *mut c_void) -> u64 {
    crate::start();
    let real = real!(names::INIT_GAME);
    if real == 0 {
        return 0;
    }
    let f: unsafe extern "C" fn(*mut c_void) -> u64 = std::mem::transmute(real);
    let r = f(this);
    story_loaded("init", r & 0xff != 0);
    r
}

/// Notes a story (re)load: the tick must be restarted, and the bot is told through the event log.
fn story_loaded(how: &str, ok: bool) {
    STORIES.fetch_add(1, Ordering::Relaxed);
    REARM.store(true, Ordering::Release);
    crate::log!("osiris: story {how} ({})", if ok { "ok" } else { "failed" });
    events::push_bridge("StoryLoaded", vec![Value::from(how), Value::from(ok)]);
}

/// Hook: the engine sends the story an event (`COsiris::Event(unsigned, COsiArgumentDesc*)`).
///
/// # Safety
/// Called by the game, on the story's thread, with a valid argument list.
#[cfg_attr(target_os = "linux", export_name = "_ZN7COsiris5EventEjP16COsiArgumentDesc")]
pub unsafe extern "C" fn hook_event(this: *mut c_void, id: u32, args: *mut ArgDesc) -> u64 {
    crate::start();
    OSIRIS.store(this as usize, Ordering::Relaxed);
    let real = real!(names::EVENT);
    let is_tick = crate::guard("event", false, || on_event(id, args));
    let r = if real == 0 {
        0
    } else {
        let f: unsafe extern "C" fn(*mut c_void, u32, *mut ArgDesc) -> u64 = std::mem::transmute(real);
        f(this, id, args)
    };
    crate::guard("story jobs", (), || after_event(is_tick));
    r
}

/// Logs the event; answers whether it was the bridge's own tick.
///
/// # Safety
/// `args` must be a valid argument list.
unsafe fn on_event(id: u32, args: *const ArgDesc) -> bool {
    let name = name_of(id);
    let values = args::read_list(args);
    let is_tick = name.as_deref() == Some("TimerFinished") && values.first().and_then(Value::as_str) == Some(TICK_TIMER);
    if is_tick {
        LAST_TICK_MS.store(now_ms(), Ordering::Relaxed);
    } else {
        let name = name.unwrap_or_else(|| format!("#{id:#x}"));
        if let Some(who) = crate::climbs::begun(&name, &values) {
            // (Run after the event, with the other jobs of the story's thread.)
            crate::jobs::STORY.push(Box::new(move || {
                if let Err(e) = call("PurgeOsirisQueue", &[Value::from(who), Value::from(1)]) {
                    crate::log!("osiris: the climb goes on: {e}");
                }
            }));
        }
        events::push(name, values);
    }
    is_tick
}

/// After an event: keeps the tick going and runs the bot's jobs (never inside jobs already running).
fn after_event(is_tick: bool) {
    if IN_JOBS.with(|f| f.get()) {
        return;
    }
    IN_JOBS.with(|f| f.set(true));
    let now = now_ms();
    let stale = now.saturating_sub(LAST_TICK_MS.load(Ordering::Relaxed)) > 3000;
    if is_tick || REARM.swap(false, Ordering::AcqRel) || stale {
        if !is_tick {
            crate::log!("osiris: starting the tick timer");
        }
        LAST_TICK_MS.store(now, Ordering::Relaxed);
        if let Err(e) = call("TimerLaunch", &[Value::from(TICK_TIMER), Value::from(TICK_MS)]) {
            crate::log!("osiris: no tick: {e}");
        }
    }
    crate::jobs::STORY.run_lingering(LINGER_US.load(Ordering::Relaxed), LINGER_MOST_US.load(Ordering::Relaxed));
    IN_JOBS.with(|f| f.set(false));
}

/// The name of the built-in with handle `id`, if the catalog knows it.
pub fn name_of(id: u32) -> Option<String> {
    CATALOG.read().ok()?.as_ref()?.by_id.get(&id).map(|f| f.name.clone())
}

/// Every built-in of the loaded story (empty before one loads).
pub fn functions() -> Vec<Function> {
    let Ok(guard) = CATALOG.read() else { return Vec::new() };
    let mut v: Vec<Function> = guard.as_ref().map(|c| c.by_id.values().cloned().collect()).unwrap_or_default();
    v.sort_by(|a, b| a.name.cmp(&b.name).then(a.types.len().cmp(&b.types.len())));
    v
}

/// The built-in `name` taking `arity` parameters.
fn find(name: &str, arity: usize) -> Result<Function, String> {
    let guard = CATALOG.read().map_err(|_| "catalog poisoned".to_string())?;
    let cat = guard.as_ref().ok_or("no story loaded")?;
    cat.by_key.get(&(name.to_string(), arity)).cloned().ok_or_else(|| format!("no built-in {name}/{arity}"))
}

/// Runs the built-in call `name` with `values` (on the story's thread); answers whether the engine accepted it.
pub fn call(name: &str, values: &[Value]) -> Result<bool, String> {
    run(DIV_CALL.load(Ordering::Acquire), name, values).map(|(ok, _)| ok)
}

/// Runs the built-in query `name` (on the story's thread). `values` holds the in-parameters and a null for each
/// out-parameter; answers whether the query succeeded and every parameter's value after it.
pub fn query(name: &str, values: &[Value]) -> Result<(bool, Vec<Value>), String> {
    run(DIV_QUERY.load(Ordering::Acquire), name, values)
}

/// Runs a built-in through the engine callback `div`.
fn run(div: usize, name: &str, values: &[Value]) -> Result<(bool, Vec<Value>), String> {
    if div == 0 {
        return Err("the engine has not registered with Osiris yet".into());
    }
    let f = find(name, values.len())?;
    let mut list = ArgList::build(&f.types, values).map_err(|e| format!("{name}: {}", e.0))?;
    // SAFETY: `div` is the engine's own Call or Query callback, `list` a valid argument list for this function.
    let ok = unsafe {
        let g: DivFn = std::mem::transmute(div);
        g(f.id, list.head())
    };
    Ok((ok, list.values()))
}

/// The kind of a built-in from its handle's low three bits: 1 a call, 2 a query, 3 an event.
pub fn kind(id: u32) -> &'static str {
    match id & 7 {
        1 => "call",
        2 => "query",
        3 => "event",
        _ => "other",
    }
}

/// Sends the story the event `name` as the engine would (on the story's thread): what the story does when, say, the
/// player asks a character to talk (`DialogStartRequested(character, player)`). Answers what `COsiris::Event` did.
pub fn raise(name: &str, values: &[Value]) -> Result<bool, String> {
    let f = find(name, values.len())?;
    if kind(f.id) != "event" {
        return Err(format!("{name} is not an event"));
    }
    let this = OSIRIS.load(Ordering::Relaxed);
    let real = real!(names::EVENT);
    if this == 0 || real == 0 {
        return Err("the story has not received an event yet".into());
    }
    let mut list = ArgList::build(&f.types, values).map_err(|e| format!("{name}: {}", e.0))?;
    // SAFETY: the engine's own Osiris object and Event function, with an argument list built for this event; this
    // runs on the story's thread between two of the engine's events.
    let r = unsafe {
        let g: unsafe extern "C" fn(*mut c_void, u32, *mut ArgDesc) -> u64 = std::mem::transmute(real);
        g(this as *mut c_void, f.id, list.head())
    };
    Ok(r & 0xff != 0)
}

/// How many stories were loaded or started since the game started.
pub fn stories() -> u64 {
    STORIES.load(Ordering::Relaxed)
}

/// Milliseconds since the story's thread last passed through the bridge's tick (None before the first).
pub fn since_tick() -> Option<Duration> {
    let last = LAST_TICK_MS.load(Ordering::Relaxed);
    (last != 0).then(|| Duration::from_millis(now_ms().saturating_sub(last)))
}
