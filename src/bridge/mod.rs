//! The bot's side of the bridge: HTTP to the library preloaded into the game (`bridge/`, on `127.0.0.1:15541`).
//!
//! Every answer is read into a model leniently ([`crate::base::lenient`]): a field the bridge leaves out or sends in
//! another shape reads as its default. The bridge itself is documented in `bridge/README.md`.

pub(crate) mod camera;
mod habit;
mod known;
mod listings;
pub mod osi;
mod renamed;
pub(crate) mod taken;
pub mod ui;
mod walks;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::base::lenient;

/// The bridge's port unless told otherwise.
pub const DEFAULT_PORT: u16 = 15541;

/// What went wrong talking to the bridge.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BridgeError {
    /// Nothing answered (the game is not running, is loading, or hangs).
    #[error("the game does not answer: {0}")]
    Unavailable(String),
    /// The bridge answered with an error.
    #[error("the bridge refused ({status}): {error}")]
    Refused {
        /// the HTTP status
        status: u16,
        /// the bridge's message
        error: String,
    },
    /// A listing the game is still making (see `iterate` in `osi`): the step is told again on a later one.
    #[error("the game is still listing {0}")]
    Pending(String),
}

impl BridgeError {
    /// Whether the game's thread did not get to the request (503): no story loaded, or a loading screen.
    pub fn busy(&self) -> bool {
        matches!(self, BridgeError::Refused { status: 503, .. })
    }
}

/// The bridge's answer to `GET /`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Ping {
    /// it answered
    #[serde(deserialize_with = "lenient::flag")]
    pub ok: bool,
    /// the game's process id
    #[serde(deserialize_with = "lenient::int")]
    pub pid: i64,
    /// frames drawn so far
    #[serde(deserialize_with = "lenient::int")]
    pub frame: i64,
    /// stories loaded or started since the game started
    #[serde(deserialize_with = "lenient::int")]
    pub stories: i64,
    /// the loaded story's built-ins (0 before a game is loaded)
    #[serde(deserialize_with = "lenient::int")]
    pub functions: i64,
    /// milliseconds since the story's thread last passed the bridge's tick (none before a game is loaded)
    #[serde(deserialize_with = "lenient::int_opt")]
    pub tick_ms: Option<i64>,
    /// the game's speed
    #[serde(deserialize_with = "lenient::float")]
    pub speed: f64,
}

/// The bridge's answer to `GET /sdl`: the window and the input.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SdlStatus {
    /// frames drawn so far
    #[serde(deserialize_with = "lenient::int")]
    pub frame: i64,
    /// whether the game's window really has the focus (the game itself is always told it has)
    #[serde(deserialize_with = "lenient::flag")]
    pub focused: bool,
    /// inputs the bot sent that the game has not polled yet
    #[serde(deserialize_with = "lenient::int")]
    pub waiting: i64,
}

/// One event the engine sent the story.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Event {
    /// its sequence number
    #[serde(deserialize_with = "lenient::int")]
    pub seq: i64,
    /// its name (`TurnStarted`, or `bg3bot:...` for the bridge's own notes)
    #[serde(deserialize_with = "lenient::string")]
    pub name: String,
    /// its arguments (strings, numbers)
    #[serde(deserialize_with = "lenient::any_list")]
    pub args: Vec<Value>,
    /// when it came, in milliseconds since the epoch
    #[serde(deserialize_with = "lenient::int")]
    pub ms: i64,
}

impl Event {
    /// Argument `i` as a string ("" when it is not one).
    pub fn s(&self, i: usize) -> &str {
        self.args.get(i).and_then(Value::as_str).unwrap_or("")
    }
    /// Argument `i` as an integer (0 when it is not one).
    pub fn i(&self, i: usize) -> i64 {
        self.args.get(i).and_then(Value::as_i64).unwrap_or(0)
    }
    /// Argument `i` as a number (0 when it is not one).
    pub fn f(&self, i: usize) -> f64 {
        self.args.get(i).and_then(Value::as_f64).unwrap_or(0.0)
    }
}

/// A page of events.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct EventPage {
    /// the events, oldest first
    #[serde(deserialize_with = "lenient::list")]
    pub events: Vec<Event>,
    /// the newest sequence number
    #[serde(deserialize_with = "lenient::int")]
    pub last: i64,
}

/// How long an answer asked for ahead holds.
const AHEAD: Duration = Duration::from_millis(1200);
/// The most requests of a batch sent at once.
const BATCH_MOST: usize = 600;
/// How many requests of one large batch are made side by side.
const ABREAST: usize = 4;
/// The calls that are orders: what they bring about takes the game a while (a walk, a blow, a use), so what was
/// asked ahead a moment before stands. Any other call may change what a query answers at once.
const ORDERS: [&str; 7] = ["CharacterMoveToPosition", "CharacterMoveTo", "UseSpell", "UseSpellAtPosition", "Use", "Attack", "MakePlayerActive"];
/// Those of them that leave a walk under way be.
const NO_DEED_OF_ITS_OWN: [&str; 2] = ["CharacterMoveToPosition", "MakePlayerActive"];
/// The queries whose answers are never kept: who is under control changes with a click of the game's own.
const VOLATILE: [&str; 1] = ["GetHostCharacter"];

/// Answers asked for ahead: each query (its name and arguments, as text), when it was answered, and the answer.
type Ahead = std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, (std::time::Instant, Option<Vec<Value>>)>>>;

/// The connection to the bridge.
#[derive(Debug, Clone)]
pub struct Bridge {
    /// where it listens
    addr: SocketAddr,
    /// how long a request may take
    timeout: Duration,
    /// answers asked for ahead, many in one request (see [`Bridge::ask_ahead`])
    ahead: Ahead,
    /// what the steps before asked one after another (see [`habit`])
    habit: std::sync::Arc<std::sync::Mutex<habit::Habit>>,
    /// what was asked of the game since last told (see [`Bridge::take_tally`])
    tally: Tally,
    /// how long each kind of request took since last told (see [`Bridge::take_spent`])
    spent: Spent,
    /// the batches that took long (see [`Bridge::take_slow`])
    slow: Slow,
    /// what the packs held when last listed (see [`Bridge::inventory`])
    packs: Packs,
    /// listings the game is still making, by their query (see `iterate` in `osi`)
    listings: Listings,
    /// when the game's story last answered a request (see [`Bridge::story_silence`])
    story_answered: std::sync::Arc<std::sync::Mutex<std::time::Instant>>,
    /// when the bot last did something to the game (see [`Bridge::take_deeds`])
    deeds: Deeds,
    /// the listings made ahead, many at once
    ready: listings::Ready,
    /// the party's members: whoever asks for one's pack asks for the others' next (see [`Bridge::inventory`])
    household: listings::Household,
    /// the walks ordered of each character
    walks: walks::Walks,
    /// what the bot has taken off the game's counts (see [`taken`])
    taken: taken::Taken,
    /// what the things of the level are (see [`known`])
    lasting: known::Lasting,
    /// the things that go by other ids in the game than in its files (see [`renamed`])
    renamed: renamed::Renamed,
}

/// Batches that took long: what they asked and how long they took.
type Slow = std::sync::Arc<std::sync::Mutex<Vec<(String, Duration)>>>;

/// How long a batch takes at least to be told of: a few milliseconds more than one that has not to wait for the game's next frame.
const SLOW_BATCH: Duration = Duration::from_millis(5);

/// Each holder's pack as last listed, and when.
type Packs = std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, (std::time::Instant, Vec<String>)>>>;

/// How long a pack's listing holds while the bot does nothing that may change it.
const PACK_AGE: Duration = Duration::from_secs(5);

/// How often each thing was asked of the game: a query or call by its name, a batch, a screen read.
type Tally = std::sync::Arc<std::sync::Mutex<std::collections::BTreeMap<String, u32>>>;

/// How long the requests of each kind took since last told: how many, and the time they took in all (see [`Bridge::take_spent`]).
type Spent = std::sync::Arc<std::sync::Mutex<std::collections::BTreeMap<String, (u32, Duration)>>>;

/// When the bot first and last did something to the game (an order, a call that changes it, a key, a click) since last
/// told (see [`Bridge::take_deeds`]).
type Deeds = std::sync::Arc<std::sync::Mutex<Option<(std::time::Instant, std::time::Instant)>>>;

/// Listings the game is still making, each by the query that asked for it (see `iterate` in `osi`).
type Listings = std::sync::Arc<std::sync::Mutex<std::collections::BTreeMap<String, Listing>>>;

/// A listing the game is making: a call whose entries come as events tagged for it, read back on the steps after.
#[derive(Debug)]
struct Listing {
    /// the sequence number the entries come after
    cursor: i64,
    /// the tag the entries carry
    tag: String,
    /// the event that ends the listing
    done: String,
    /// the entries found so far
    found: Vec<String>,
    /// when the listing was asked for
    asked: std::time::Instant,
}

impl Bridge {
    /// The bridge on `127.0.0.1:port`.
    pub fn new(port: u16) -> Self {
        Bridge {
            addr: SocketAddr::from(([127, 0, 0, 1], port)),
            timeout: Duration::from_secs(15),
            ahead: Ahead::default(),
            habit: std::sync::Arc::default(),
            tally: Tally::default(),
            spent: Spent::default(),
            slow: Slow::default(),
            packs: Packs::default(),
            listings: Listings::default(),
            story_answered: std::sync::Arc::new(std::sync::Mutex::new(std::time::Instant::now())),
            deeds: Deeds::default(),
            ready: listings::Ready::default(),
            household: listings::Household::default(),
            walks: walks::Walks::default(),
            taken: taken::Taken::default(),
            lasting: known::Lasting::default(),
            renamed: renamed::Renamed::default(),
        }
    }

    /// Notes that the bot has just done something to the game.
    fn did(&self) {
        if let Ok(mut deeds) = self.deeds.lock() {
            let now = std::time::Instant::now();
            *deeds = Some((deeds.map_or(now, |(first, _)| first), now));
        }
    }

    /// When the bot last did something to the game in this step, if it did (see [`Bridge::take_deeds`], which this leaves be).
    pub fn last_deed(&self) -> Option<std::time::Instant> {
        self.deeds.lock().ok().and_then(|deeds| deeds.map(|(_, last)| last))
    }

    /// When the bot first and last did something to the game since this was last asked (None: it did nothing): the
    /// orders and calls the game took, the events raised, the keys and the clicks (questions change nothing, and are
    /// not counted). What the idle watch tells acting from standing by.
    pub fn take_deeds(&self) -> Option<(std::time::Instant, std::time::Instant)> {
        self.deeds.lock().ok().and_then(|mut deeds| deeds.take())
    }

    /// How long the game's story has not answered a request: a game that draws frames still, with its story's thread
    /// dead, leaves the bot asking and nothing done. (A load or a start is a few minutes at the most.)
    pub fn story_silence(&self) -> Duration {
        self.story_answered.lock().map(|at| at.elapsed()).unwrap_or_default()
    }

    /// Starts the count of [`Bridge::story_silence`] afresh (the game was started again, or its story just answered).
    pub fn story_heard(&self) {
        if let Ok(mut at) = self.story_answered.lock() {
            *at = std::time::Instant::now();
        }
    }

    /// Notes that `what` was asked of the game.
    fn count(&self, what: &str) {
        if let Ok(mut tally) = self.tally.lock() {
            *tally.entry(what.to_string()).or_insert(0) += 1;
        }
    }

    /// What was asked of the game since last told, most often first: for the log of a step that took long.
    pub fn take_tally(&self) -> Vec<(String, u32)> {
        let mut out: Vec<(String, u32)> = self.tally.lock().map(|mut t| std::mem::take(&mut *t).into_iter().collect()).unwrap_or_default();
        out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out
    }

    /// How long the requests took since last told, by kind (the path without its query), the longest total first: for the
    /// log of a step that took long.
    pub fn take_spent(&self) -> Vec<(String, u32, Duration)> {
        let mut out: Vec<(String, u32, Duration)> = self.spent.lock().map(|mut s| std::mem::take(&mut *s).into_iter().map(|(k, (n, d))| (k, n, d)).collect()).unwrap_or_default();
        out.sort_by_key(|e| std::cmp::Reverse(e.2));
        out
    }

    /// Notes how long one batch took, where it took long (see [`Bridge::take_slow`]).
    fn took(&self, what: String, time: Duration) {
        if time >= SLOW_BATCH {
            if let Ok(mut slow) = self.slow.lock() {
                slow.push((what, time));
            }
        }
    }

    /// The batches that took long since last told, as they came (the kind of their first question, how many they were, and the
    /// time): for the log of a step that took long.
    pub fn take_slow(&self) -> Vec<(String, Duration)> {
        self.slow.lock().map(|mut slow| std::mem::take(&mut *slow)).unwrap_or_default()
    }

    /// One request; the answer's status and body.
    fn exchange(&self, method: &str, path: &str, body: Option<&[u8]>) -> Result<(u16, Vec<u8>), BridgeError> {
        let began = std::time::Instant::now();
        let answer = self.exchange_timed(method, path, body);
        if let Ok(mut spent) = self.spent.lock() {
            let entry = spent.entry(format!("{method} {}", path.split('?').next().unwrap_or(path))).or_insert((0, Duration::ZERO));
            entry.0 += 1;
            entry.1 += began.elapsed();
        }
        answer
    }

    /// One request, as it is made (see [`Bridge::exchange`], which times it).
    fn exchange_timed(&self, method: &str, path: &str, body: Option<&[u8]>) -> Result<(u16, Vec<u8>), BridgeError> {
        let unavailable = |e: std::io::Error| BridgeError::Unavailable(e.to_string());
        let mut stream = TcpStream::connect_timeout(&self.addr, Duration::from_secs(2)).map_err(unavailable)?;
        stream.set_read_timeout(Some(self.timeout)).map_err(unavailable)?;
        stream.set_write_timeout(Some(self.timeout)).map_err(unavailable)?;
        let body = body.unwrap_or(b"");
        let head = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
        stream.write_all(head.as_bytes()).map_err(unavailable)?;
        stream.write_all(body).map_err(unavailable)?;
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).map_err(unavailable)?;
        parse_response(&raw)
    }

    /// A request answered with JSON; an error status becomes [`BridgeError::Refused`].
    fn json(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, BridgeError> {
        let bytes = body.map(|b| b.to_string().into_bytes()).map(|said| self.as_live(&said).unwrap_or(said));
        let (status, mut raw) = self.exchange(method, path, bytes.as_deref())?;
        self.as_filed(&mut raw);
        let v: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
        if status != 200 {
            let error = v.get("error").and_then(Value::as_str).unwrap_or("no message").to_string();
            return Err(BridgeError::Refused { status, error });
        }
        if path.starts_with("/osi") {
            self.story_heard();
        }
        Ok(v)
    }

    /// `GET path`.
    pub fn get(&self, path: &str) -> Result<Value, BridgeError> {
        self.json("GET", path, None)
    }

    /// `POST path` with a JSON body.
    pub fn post(&self, path: &str, body: &Value) -> Result<Value, BridgeError> {
        self.json("POST", path, Some(body))
    }

    /// Whether the bridge answers, and how the game is.
    pub fn ping(&self) -> Result<Ping, BridgeError> {
        Ok(lenient::model(&self.get("/")?))
    }

    /// The markers of the game's map (the minimap's), with what its data tells of each.
    pub fn map_markers(&self) -> Result<Vec<ui::Marker>, BridgeError> {
        self.count("ui data");
        let select = ["Type", "WorldPos", "GameObject.WantsToTalk", "GameObject.EntityUUID"];
        let v = self.post("/ui/data", &json!({ "class": "LSWorldMapMarker", "select": select }))?;
        Ok(v.as_array().map(|found| found.iter().map(|e| lenient::model::<ui::Selected<ui::Marker>>(e).values).collect()).unwrap_or_default())
    }

    /// What every cell of the packs on show holds, by the cell's element: all in one request. (Asked cell by cell, each took a
    /// frame of the game: two seconds of a trade went by at the first look over a pack.)
    pub fn cells_held(&self) -> Result<std::collections::HashMap<i64, ui::Held>, BridgeError> {
        self.count("ui data");
        let select = ["EntityUUID", "Rarity", "Equipped", "Count", "TradePrice"];
        let v = self.post("/ui/data", &json!({ "class": "LSEntityObject", "select": select }))?;
        Ok(v.as_array().map(|found| found.iter().map(lenient::model::<ui::Selected<ui::Held>>).map(|e| (e.id, e.values)).collect()).unwrap_or_default())
    }

    /// What every cell of the window a night's supplies are picked in holds, by the cell's element.
    pub fn supplies_held(&self) -> Result<std::collections::HashMap<i64, ui::Supply>, BridgeError> {
        self.count("ui data");
        let v = self.post("/ui/data", &json!({ "class": "LSEntityObject", "select": ["Object.EntityUUID", "Object.Count"] }))?;
        Ok(v.as_array().map(|found| found.iter().map(lenient::model::<ui::Selected<ui::Supply>>).map(|e| (e.id, e.values)).collect()).unwrap_or_default())
    }

    /// The window and the input.
    pub fn sdl(&self) -> Result<SdlStatus, BridgeError> {
        Ok(lenient::model(&self.get("/sdl")?))
    }

    /// The window's size, the measure mouse coordinates are given in (None when the bridge does not tell).
    pub fn sdl_window(&self) -> Result<Option<[f64; 2]>, BridgeError> {
        let v = self.get("/sdl")?;
        Ok(v.get("window").and_then(Value::as_array).and_then(|w| Some([w.first()?.as_f64()?, w.get(1)?.as_f64()?])))
    }

    /// What a query asked ahead is kept under.
    fn ahead_key(name: &str, args: &[Value]) -> String {
        format!("{name}{}", Value::from(args.to_vec()))
    }

    /// A new step begins: no query answered before is taken as so any more (what the packs hold is kept a moment
    /// longer: a listing is asked for through the story's events, and nothing the game does on its own fills one). Nor
    /// is what was done to the game between two steps (a save before a restart) any of this step's doing.
    pub fn new_step(&self) {
        self.forget_answers();
        self.take_deeds();
    }

    /// Forgets the answers asked for ahead (something was done that may change them).
    fn forget_ahead(&self) {
        self.forget_answers();
        self.forget_packs();
    }

    /// Forgets the answers kept, and ends the stretch of questions they are of.
    fn forget_answers(&self) {
        if let Ok(mut ahead) = self.ahead.lock() {
            ahead.clear();
        }
        if let Ok(mut habit) = self.habit.lock() {
            habit.end();
        }
    }

    /// Forgets what the packs were last seen to hold (something was done that may change them).
    pub(crate) fn forget_packs(&self) {
        if let Ok(mut packs) = self.packs.lock() {
            packs.clear();
        }
    }

    /// A holder's pack as listed a moment ago, if still good.
    pub(crate) fn listed(&self, holder: &str) -> Option<Vec<String>> {
        let packs = self.packs.lock().ok()?;
        packs.get(holder).filter(|(at, _)| at.elapsed() < PACK_AGE).map(|(_, items)| items.clone())
    }

    /// Keeps a holder's pack as just listed.
    pub(crate) fn keep_listing(&self, holder: &str, items: &[String]) {
        if let Ok(mut packs) = self.packs.lock() {
            packs.insert(holder.to_string(), (std::time::Instant::now(), items.to_vec()));
        }
    }

    /// Asks many queries in one request (one pass of the story's thread, where each asked alone costs one), and
    /// keeps their answers for a moment: [`Bridge::query`] gives them out to whoever asks the same within it. For a
    /// stretch of code that is about to ask many small things one by one.
    pub fn ask_ahead(&self, asks: &[(&str, Vec<Value>)]) -> Result<(), BridgeError> {
        if asks.is_empty() {
            return Ok(());
        }
        let requests: Vec<Value> = asks.iter().map(|(name, args)| json!({ "query": name, "args": args })).collect();
        let answers = self.batch_anew(&requests)?;
        let now = std::time::Instant::now();
        if let Ok(mut ahead) = self.ahead.lock() {
            ahead.retain(|_, (at, _)| at.elapsed() < AHEAD);
            // (One the game could not answer is asked again by itself, when its time comes.)
            for ((name, args), answer) in asks.iter().zip(&answers).filter(|(_, answer)| answer.get("error").is_none()) {
                let ok = answer.get("ok").and_then(Value::as_bool).unwrap_or(false);
                let values = ok.then(|| answer.get("args").and_then(Value::as_array).cloned().unwrap_or_default());
                ahead.insert(Self::ahead_key(name, args), (now, values));
            }
        }
        Ok(())
    }

    /// Runs the built-in call `name`; whether the engine accepted it.
    pub fn call(&self, name: &str, args: &[Value]) -> Result<bool, BridgeError> {
        if ORDERS.contains(&name) {
            self.forget_packs();
            if let Some(who) = args.first().and_then(Value::as_str).filter(|_| !NO_DEED_OF_ITS_OWN.contains(&name)) {
                self.walks.other_order(who);
            }
        } else {
            self.forget_ahead();
        }
        let taken = self.call_unchanging(name, args)?;
        if taken {
            self.did();
        }
        Ok(taken)
    }

    /// Runs a built-in call that changes nothing in the game (an iteration's listing): what was asked ahead and what
    /// the packs were seen to hold stand.
    pub(crate) fn call_unchanging(&self, name: &str, args: &[Value]) -> Result<bool, BridgeError> {
        self.count(name);
        let v = self.post("/osi", &json!({ "call": name, "args": args }))?;
        Ok(v.get("ok").and_then(Value::as_bool).unwrap_or(false))
    }

    /// Runs the built-in query `name` (a null for each out-parameter); every parameter's value after it, or None when
    /// the query failed (the engine's "no").
    pub fn query(&self, name: &str, args: &[Value]) -> Result<Option<Vec<Value>>, BridgeError> {
        let key = Self::ahead_key(name, args);
        if let Ok(mut habit) = self.habit.lock() {
            habit.note(&key, name, args);
        }
        if let Some(answer) = self.lasting(name, &key).map(Some).or_else(|| self.kept(&key)) {
            return Ok(answer);
        }
        // (What followed it the last time is asked along with it: see `habit`.)
        let along = self.follows(&key);
        if !along.is_empty() {
            let asks: Vec<(&str, Vec<Value>)> = std::iter::once((name, args.to_vec())).chain(along.iter().map(|ask| (ask.name.as_str(), ask.args.clone()))).collect();
            self.ask_ahead(&asks)?;
            if let Some(answer) = self.kept(&key) {
                return Ok(answer);
            }
        }
        self.count(name);
        let v = self.post("/osi", &json!({ "query": name, "args": args }))?;
        let answer = v.get("ok").and_then(Value::as_bool).unwrap_or(false).then(|| v.get("args").and_then(Value::as_array).cloned().unwrap_or_default());
        if let Some(values) = &answer {
            self.keep_lasting(name, &key, values);
        }
        // (Kept for whoever asks the same again within this step: the same thing is asked many times over.)
        if !VOLATILE.contains(&name) {
            if let Ok(mut ahead) = self.ahead.lock() {
                ahead.insert(key, (std::time::Instant::now(), answer.clone()));
            }
        }
        Ok(answer)
    }

    /// The answer kept under `key`, while it holds.
    fn kept(&self, key: &str) -> Option<Option<Vec<Value>>> {
        let ahead = self.ahead.lock().ok()?;
        ahead.get(key).filter(|(at, _)| at.elapsed() < AHEAD).map(|(_, answer)| answer.clone())
    }

    /// What was asked after the question kept under `key` the last time, and is not answered yet.
    fn follows(&self, key: &str) -> Vec<habit::Ask> {
        let (Ok(habit), Ok(ahead)) = (self.habit.lock(), self.ahead.lock()) else { return Vec::new() };
        habit.after(key, &|other| other == key || ahead.get(other).is_some_and(|(at, _)| at.elapsed() < AHEAD))
    }

    /// Sends the story the event `name` as the engine would (`DialogStartRequested(npc, player)`: the player asks the
    /// character to talk); whether the story took it.
    pub fn raise(&self, name: &str, args: &[Value]) -> Result<bool, BridgeError> {
        self.forget_ahead();
        self.count(name);
        let v = self.post("/osi", &json!({ "event": name, "args": args }))?;
        self.did();
        Ok(v.get("ok").and_then(Value::as_bool).unwrap_or(false))
    }

    /// Asks the game all of `requests` in one pass of the story's thread, whatever it has said before (see [`Bridge::batch`]).
    pub(crate) fn batch_anew(&self, requests: &[Value]) -> Result<Vec<Value>, BridgeError> {
        // (Told apart in the log by what each begins with: which of them a step spends its time on.)
        if requests.is_empty() {
            return Ok(Vec::new());
        }
        let first = requests.first().and_then(|r| r.get("query").or_else(|| r.get("call"))).and_then(Value::as_str).unwrap_or_default();
        self.count(&format!("batch of {first}"));
        let ask = |chunk: &[Value]| -> Result<Vec<Value>, BridgeError> {
            let began = std::time::Instant::now();
            let said = self.post("/osi/batch", &Value::from(chunk.to_vec()))?;
            self.took(format!("{first} of {}", chunk.len()), began.elapsed());
            Ok(match said {
                Value::Array(said) => said,
                _ => Vec::new(),
            })
        };
        if requests.len() <= BATCH_MOST {
            return ask(requests);
        }
        // (The game answers a request within one frame: thousands of questions at once, a level's every object asked about, would
        // hold that frame for long. So they are asked a few hundred at a time, several requests side by side: asked one after
        // another, each came a moment after the game had gone on, and waited a whole frame for it to come by again. A level's
        // things stood the party for half a second so. Orders keep their order: one after another.)
        let chunks: Vec<&[Value]> = requests.chunks(BATCH_MOST).collect();
        let abreast = if requests.iter().all(|r| r.get("query").is_some()) { ABREAST.min(chunks.len()) } else { 1 };
        let next = std::sync::atomic::AtomicUsize::new(0);
        let mut said: Vec<(usize, Result<Vec<Value>, BridgeError>)> = std::thread::scope(|scope| {
            let take = || {
                let mut mine = Vec::new();
                while let Some((i, chunk)) = Some(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).and_then(|i| chunks.get(i).map(|chunk| (i, *chunk))) {
                    mine.push((i, ask(chunk)));
                }
                mine
            };
            let workers: Vec<_> = (0..abreast).map(|_| scope.spawn(take)).collect();
            workers.into_iter().flat_map(|worker| worker.join().unwrap_or_default()).collect()
        });
        said.sort_by_key(|(i, _)| *i);
        let mut answers = Vec::with_capacity(requests.len());
        for (i, some) in said {
            let some = some?;
            // (A short answer would put every later one against the wrong question: the rest is left out.)
            let short = some.len() != chunks[i].len();
            answers.extend(some);
            if short {
                break;
            }
        }
        Ok(answers)
    }

    /// The events after `since`.
    pub fn events(&self, since: i64) -> Result<EventPage, BridgeError> {
        self.count("events");
        let page: EventPage = lenient::model(&self.get(&format!("/events?since={since}&max=5000"))?);
        self.heed_levels(&page.events);
        Ok(page)
    }

    /// Sends inputs (see the bridge's `sdl::Input`); the frame the last one is due on.
    pub fn input(&self, inputs: &Value) -> Result<i64, BridgeError> {
        // (A key or a click may change anything at once: a selection, a window, a turn.)
        self.forget_ahead();
        let v = self.post("/input", inputs)?;
        self.did();
        Ok(v.get("due").and_then(Value::as_i64).unwrap_or(0))
    }

    /// Whether keys or clicks sent are still waiting for the frames they are due on.
    pub fn inputs_waiting(&self) -> Result<bool, BridgeError> {
        self.count("inputs waiting");
        Ok(self.get("/sdl")?.get("waiting").and_then(Value::as_i64).is_some_and(|waiting| waiting > 0))
    }

    /// Every live view's UI tree.
    pub fn ui(&self) -> Result<Vec<ui::View>, BridgeError> {
        self.count("ui");
        let v = self.post("/ui/tree", &json!({}))?;
        Ok(v.as_array().map(|views| views.iter().map(lenient::model).collect()).unwrap_or_default())
    }

    /// The whole UI, the parts its templates draw included (a spell icon's data is on one of those).
    pub fn ui_all(&self) -> Result<Vec<ui::View>, BridgeError> {
        self.count("ui");
        let v = self.post("/ui/tree", &json!({ "all": true }))?;
        Ok(v.as_array().map(|views| views.iter().map(lenient::model).collect()).unwrap_or_default())
    }

    /// What the data of the element `id` says.
    pub fn ui_data(&self, id: i64) -> Result<ui::Data, BridgeError> {
        self.count("ui data");
        Ok(lenient::model(&self.post("/ui/data", &json!({ "id": id, "path": [] }))?))
    }

    /// What the data the properties `path` lead to from the data of the element `id` says.
    pub fn ui_data_at(&self, id: i64, path: &[&str]) -> Result<ui::Data, BridgeError> {
        self.count("ui data");
        Ok(lenient::model(&self.post("/ui/data", &json!({ "id": id, "path": path }))?))
    }

    /// Acts on the UI (`{"click": {"id": ...}}`, `{"select": {"id": ..., "index": ...}}` ...); the element acted on.
    pub fn ui_act(&self, action: &Value) -> Result<ui::Node, BridgeError> {
        self.forget_ahead();
        let acted = self.post("/ui/act", action)?;
        self.did();
        Ok(lenient::model(&acted))
    }

    /// Sets the bridge's options (`keep_focus`, `exclusive`, `speed`).
    pub fn configure(&self, options: &Value) -> Result<(), BridgeError> {
        self.post("/configure", options).map(|_| ())
    }
}

/// Splits a raw HTTP response into its status and body (the bridge always sends a Content-Length and closes).
pub fn parse_response(raw: &[u8]) -> Result<(u16, Vec<u8>), BridgeError> {
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n").ok_or_else(|| BridgeError::Unavailable("incomplete answer".into()))?;
    let head = String::from_utf8_lossy(&raw[..end]);
    let status = head.split_whitespace().nth(1).and_then(|s| s.parse().ok()).ok_or_else(|| BridgeError::Unavailable(format!("bad status line: {head}")))?;
    Ok((status, raw[end + 4..].to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responses_split_into_status_and_body() {
        let (s, b) = parse_response(b"HTTP/1.1 409 Conflict\r\nContent-Length: 2\r\n\r\n{}").unwrap();
        assert_eq!((s, b.as_slice()), (409, b"{}".as_slice()));
        assert!(parse_response(b"HTTP/1.1 200").is_err());
    }

    /// A one-answer server on a free port: its status line and the port.
    fn serve(status: &'static str) -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                // (The whole request is read first: an answer over unread bytes is a reset connection.)
                let mut asked = Vec::new();
                let mut chunk = [0u8; 1024];
                while !asked.windows(4).any(|w| w == b"\r\n\r\n") {
                    match stream.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => asked.extend_from_slice(&chunk[..n]),
                    }
                }
                let text = String::from_utf8_lossy(&asked).to_string();
                let length: usize = text.lines().find_map(|l| l.strip_prefix("Content-Length: ")).and_then(|n| n.trim().parse().ok()).unwrap_or(0);
                let head = text.find("\r\n\r\n").map_or(asked.len(), |at| at + 4);
                let mut left = length.saturating_sub(asked.len() - head);
                while left > 0 {
                    match stream.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => left = left.saturating_sub(n),
                    }
                }
                let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}");
            }
        });
        port
    }

    #[test]
    fn the_story_is_silent_until_it_answers() {
        let wait = Duration::from_millis(40);
        let heard = Bridge::new(serve("200 OK"));
        std::thread::sleep(wait);
        assert!(heard.story_silence() >= wait, "nothing was asked yet");
        heard.post("/osi/batch", &json!([])).unwrap();
        assert!(heard.story_silence() < wait, "an answer from the story ends the silence");
        let busy = Bridge::new(serve("503 Service Unavailable"));
        std::thread::sleep(wait);
        assert!(busy.post("/osi/batch", &json!([])).is_err());
        assert!(busy.story_silence() >= wait, "a refusal is no answer");
        let ui = Bridge::new(serve("200 OK"));
        std::thread::sleep(wait);
        ui.post("/ui/tree", &json!({})).unwrap();
        assert!(ui.story_silence() >= wait, "the UI's answers say nothing of the story");
    }

    #[test]
    fn what_the_bot_does_to_the_game_is_noted_and_what_it_asks_is_not() {
        let asking = Bridge::new(serve("200 OK"));
        asking.post("/osi/batch", &json!([])).unwrap();
        assert_eq!(asking.take_deeds(), None, "a question is no deed");
        let pressing = Bridge::new(serve("200 OK"));
        let before = std::time::Instant::now();
        pressing.input(&json!([{ "key": "space" }])).unwrap();
        let (first, last) = pressing.take_deeds().expect("a key pressed is a deed");
        assert!(before <= first && first <= last && last <= std::time::Instant::now());
        assert_eq!(pressing.take_deeds(), None, "told once");
        // (The one-answer server says `{}`: no `ok`, as the game answers a call it does not take.)
        let refused = Bridge::new(serve("200 OK"));
        assert!(!refused.call("Use", &[]).unwrap());
        assert_eq!(refused.take_deeds(), None, "a call the game did not take did nothing");
    }

    #[test]
    fn a_closed_port_is_unavailable() {
        let bridge = Bridge::new(1);
        assert!(matches!(bridge.ping(), Err(BridgeError::Unavailable(_))));
    }

    #[test]
    fn events_read_leniently() {
        let page: EventPage = lenient::model(&json!({"events": [{"seq": 3, "name": "TurnStarted", "args": ["S_Player_x", 1]}, 7], "last": 9}));
        assert_eq!(page.last, 9);
        assert_eq!(page.events.len(), 1);
        assert_eq!((page.events[0].s(0), page.events[0].i(1)), ("S_Player_x", 1));
    }
}
