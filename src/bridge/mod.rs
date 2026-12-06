//! The bot's side of the bridge: HTTP to the library preloaded into the game (`bridge/`, on `127.0.0.1:15541`).
//!
//! Every answer is read into a model leniently ([`crate::base::lenient`]): a field the bridge leaves out or sends in
//! another shape reads as its default. The bridge itself is documented in `bridge/README.md`.

pub(crate) mod camera;
pub mod osi;
pub mod ui;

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
/// The calls that are orders: what they bring about takes the game a while (a walk, a blow, a use), so what was
/// asked ahead a moment before stands. Any other call may change what a query answers at once.
const ORDERS: [&str; 7] = ["CharacterMoveToPosition", "CharacterMoveTo", "UseSpell", "UseSpellAtPosition", "Use", "Attack", "MakePlayerActive"];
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
    /// what was asked of the game since last told (see [`Bridge::take_tally`])
    tally: Tally,
    /// what each stretch of the bot asked, to be asked ahead the next time (see [`Bridge::rehearse`])
    scripts: Scripts,
    /// what the packs held when last listed (see [`Bridge::inventory`])
    packs: Packs,
}

/// Each holder's pack as last listed, and when.
type Packs = std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, (std::time::Instant, Vec<String>)>>>;

/// How long a pack's listing holds while the bot does nothing that may change it.
const PACK_AGE: Duration = Duration::from_secs(5);

/// A query asked: its name and arguments.
type Asked = (String, Vec<Value>);

/// The queries each stretch of the bot asked the last time it ran, and what the stretch running now is asking.
#[derive(Debug, Default)]
struct Script {
    /// the stretch running now, if any, and its queries so far
    now: Option<(String, Vec<Asked>)>,
    /// the queries each stretch asked the last time it ran
    last: std::collections::HashMap<String, Vec<Asked>>,
}

/// The scripts shared by the bridge's clones.
type Scripts = std::sync::Arc<std::sync::Mutex<Script>>;

/// The most queries a stretch's script keeps (and so asks ahead).
const SCRIPT_MOST: usize = 400;

/// How often each thing was asked of the game: a query or call by its name, a batch, a screen read.
type Tally = std::sync::Arc<std::sync::Mutex<std::collections::BTreeMap<String, u32>>>;

impl Bridge {
    /// The bridge on `127.0.0.1:port`.
    pub fn new(port: u16) -> Self {
        Bridge {
            addr: SocketAddr::from(([127, 0, 0, 1], port)),
            timeout: Duration::from_secs(15),
            ahead: Ahead::default(),
            tally: Tally::default(),
            scripts: Scripts::default(),
            packs: Packs::default(),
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

    /// One request; the answer's status and body.
    fn exchange(&self, method: &str, path: &str, body: Option<&[u8]>) -> Result<(u16, Vec<u8>), BridgeError> {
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
        let bytes = body.map(|b| b.to_string().into_bytes());
        let (status, raw) = self.exchange(method, path, bytes.as_deref())?;
        let v: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
        if status != 200 {
            let error = v.get("error").and_then(Value::as_str).unwrap_or("no message").to_string();
            return Err(BridgeError::Refused { status, error });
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
        Ok(v.as_array().map(|found| found.iter().map(|e| lenient::model::<ui::Selected>(e).values).collect()).unwrap_or_default())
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
    /// longer: a listing is asked for through the story's events, and nothing the game does on its own fills one).
    pub fn new_step(&self) {
        if let Ok(mut ahead) = self.ahead.lock() {
            ahead.clear();
        }
    }

    /// Forgets the answers asked for ahead (something was done that may change them).
    fn forget_ahead(&self) {
        if let Ok(mut ahead) = self.ahead.lock() {
            ahead.clear();
        }
        self.forget_packs();
    }

    /// Forgets what the packs were last seen to hold (something was done that may change them).
    fn forget_packs(&self) {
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
        let answers = self.batch(&requests)?;
        let now = std::time::Instant::now();
        if let Ok(mut ahead) = self.ahead.lock() {
            ahead.retain(|_, (at, _)| at.elapsed() < AHEAD);
            for ((name, args), answer) in asks.iter().zip(&answers) {
                let ok = answer.get("ok").and_then(Value::as_bool).unwrap_or(false);
                let values = ok.then(|| answer.get("args").and_then(Value::as_array).cloned().unwrap_or_default());
                ahead.insert(Self::ahead_key(name, args), (now, values));
            }
        }
        Ok(())
    }

    /// Begins the stretch of the bot called `stretch` (the one running before is done with): what it asked the last
    /// time it ran is asked ahead in one request, and what it asks now is noted for the next. Each query asked alone
    /// waits for a pass of the story's thread (a tenth of a second of the game's time), many together for one.
    pub fn rehearse(&self, stretch: &str) -> Result<(), BridgeError> {
        let script = match self.scripts.lock() {
            Ok(mut s) => {
                if let Some((name, asked)) = s.now.take() {
                    s.last.insert(name, asked);
                }
                s.now = Some((stretch.to_string(), Vec::new()));
                s.last.get(stretch).cloned().unwrap_or_default()
            }
            Err(_) => return Ok(()),
        };
        // (What a request ahead for several stretches at once brought is not asked again.)
        let asks: Vec<(&str, Vec<Value>)> = script.iter().filter(|(name, args)| !self.fresh(name, args)).map(|(name, args)| (name.as_str(), args.clone())).collect();
        self.ask_ahead(&asks)
    }

    /// [`Bridge::rehearse`]'s asking ahead for several stretches at once, in one request (the stretches then run one
    /// after another in a step, each asking what it asked the last time: every one of them a wait for the story's
    /// thread otherwise).
    pub fn rehearse_ahead(&self, stretches: &[String]) -> Result<(), BridgeError> {
        let script: Vec<(String, Vec<Value>)> = match self.scripts.lock() {
            Ok(s) => stretches.iter().filter_map(|st| s.last.get(st)).flatten().cloned().collect(),
            Err(_) => return Ok(()),
        };
        let mut seen = std::collections::HashSet::new();
        let asks: Vec<(&str, Vec<Value>)> =
            script.iter().filter(|(name, args)| seen.insert(Self::ahead_key(name, args)) && !self.fresh(name, args)).map(|(name, args)| (name.as_str(), args.clone())).collect();
        self.ask_ahead(&asks)
    }

    /// Whether `name` with `args` was asked ahead a moment ago (its answer is kept).
    fn fresh(&self, name: &str, args: &[Value]) -> bool {
        self.ahead.lock().is_ok_and(|ahead| ahead.get(&Self::ahead_key(name, args)).is_some_and(|(at, _)| at.elapsed() < AHEAD))
    }

    /// Notes a query of the stretch running now.
    fn note(&self, name: &str, args: &[Value]) {
        if let Ok(mut s) = self.scripts.lock() {
            if let Some((_, asked)) = &mut s.now {
                if asked.len() < SCRIPT_MOST && !asked.iter().any(|(n, a)| n == name && a.as_slice() == args) {
                    asked.push((name.to_string(), args.to_vec()));
                }
            }
        }
    }

    /// Runs the built-in call `name`; whether the engine accepted it.
    pub fn call(&self, name: &str, args: &[Value]) -> Result<bool, BridgeError> {
        if ORDERS.contains(&name) {
            self.forget_packs();
        } else {
            self.forget_ahead();
        }
        self.call_unchanging(name, args)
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
        self.note(name, args);
        if let Ok(ahead) = self.ahead.lock() {
            if let Some((at, answer)) = ahead.get(&Self::ahead_key(name, args)) {
                if at.elapsed() < AHEAD {
                    return Ok(answer.clone());
                }
            }
        }
        self.count(name);
        let v = self.post("/osi", &json!({ "query": name, "args": args }))?;
        let answer = v.get("ok").and_then(Value::as_bool).unwrap_or(false).then(|| v.get("args").and_then(Value::as_array).cloned().unwrap_or_default());
        // (Kept for whoever asks the same again within this step: the same thing is asked many times over.)
        if !VOLATILE.contains(&name) {
            if let Ok(mut ahead) = self.ahead.lock() {
                ahead.insert(Self::ahead_key(name, args), (std::time::Instant::now(), answer.clone()));
            }
        }
        Ok(answer)
    }

    /// Sends the story the event `name` as the engine would (`DialogStartRequested(npc, player)`: the player asks the
    /// character to talk); whether the story took it.
    pub fn raise(&self, name: &str, args: &[Value]) -> Result<bool, BridgeError> {
        self.forget_ahead();
        self.count(name);
        let v = self.post("/osi", &json!({ "event": name, "args": args }))?;
        Ok(v.get("ok").and_then(Value::as_bool).unwrap_or(false))
    }

    /// Runs several calls and queries in one pass of the story's thread; each one's answer (`{ok, args}` or
    /// `{error}`).
    pub fn batch(&self, requests: &[Value]) -> Result<Vec<Value>, BridgeError> {
        self.count("batch");
        let v = self.post("/osi/batch", &Value::from(requests.to_vec()))?;
        Ok(v.as_array().cloned().unwrap_or_default())
    }

    /// The events after `since`.
    pub fn events(&self, since: i64) -> Result<EventPage, BridgeError> {
        self.count("events");
        Ok(lenient::model(&self.get(&format!("/events?since={since}&max=5000"))?))
    }

    /// Sends inputs (see the bridge's `sdl::Input`); the frame the last one is due on.
    pub fn input(&self, inputs: &Value) -> Result<i64, BridgeError> {
        // (A key or a click may change anything at once: a selection, a window, a turn.)
        self.forget_ahead();
        let v = self.post("/input", inputs)?;
        Ok(v.get("due").and_then(Value::as_i64).unwrap_or(0))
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
        Ok(lenient::model(&self.post("/ui/act", action)?))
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
