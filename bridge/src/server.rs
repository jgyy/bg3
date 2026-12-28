//! The bridge's HTTP server: `127.0.0.1`, port `$BG3BOT_PORT` (15541 by default), one request per connection, JSON
//! in and out.
//!
//! | Request | Answer |
//! |---|---|
//! | `GET /` | `{ok, bridge, version, pid, frame, stories, functions, tick_ms, speed, clocks}` |
//! | `GET /functions` | the loaded story's built-ins: `[{name, id, types}]` |
//! | `GET /events?since=N&max=M` | `{events: [{seq, name, args, ms}], last}` |
//! | `POST /osi` `{call\|query\|event: NAME, args: [...]}` | `{ok, args}` (a query's out-parameters filled in; an event is sent to the story as the engine sends it) |
//! | `POST /osi/batch` `[{call\|query: ...}, ...]` | `[{ok, args} \| {error}]`, all run in one pass of the story's thread |
//! | `POST /resources` `[{who, resource, level?, by?}, ...]` | `[{value, most} \| {error}]`: what a character has of a spell slot and the like, `by` more or fewer (see [`crate::purse`]); 404 in a build of the game it is not known of |
//! | `POST /input` `[INPUT, ...]` | `{due}`: the frame the last input is due on (see [`crate::input::Input`]) |
//! | `GET /sdl` | the window, the frame, the bot's mouse, whether the window really has the focus |
//! | `GET /ui` | whether the UI hooks are in place, how many views are alive |
//! | `POST /ui/tree` `{hidden?, all?, max_depth?}` | every live view's visual tree (see [`crate::ui::dump`]) |
//! | `POST /ui/find` `{text, exact?}` | shown elements with that text, each with the button around it |
//! | `POST /ui/data` `{id, path?}` or `{class, select}` | an element's data (its `DataContext`): class and properties, plain values read; or the selected values of every element of a class |
//! | `POST /ui/act` `{click: {id}} \| {click_text: {text}} \| {select: {id, index}} \| ...` | the element acted on |
//! | `POST /configure` `{keep_focus?, exclusive?, speed?, frames?, clocks?, linger_us?, linger_most_us?}` | `{ok, linger_us, linger_most_us}` |
//!
//! Errors answer `{error}` with status 400 (a bad request), 404 or 503 (the game thread did not run the job).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Value};

use crate::jobs::{STORY, UI};
use crate::{osiris, speed, ui, window};

/// The port when `BG3BOT_PORT` does not say.
pub const DEFAULT_PORT: u16 = 15541;
/// How long a request waits for the story's thread.
const STORY_WAIT: Duration = Duration::from_secs(8);
/// How long since the story's last tick before it is taken to run none (a menu, a loading screen).
const STORY_STALE: Duration = Duration::from_secs(3);
/// How long a request waits for a story that runs none: asked at each step of the menus and loading screens, each
/// waited the whole of [`STORY_WAIT`] before, and a load after a game over took half a minute of it.
const STALE_WAIT: Duration = Duration::from_millis(500);
/// How long a request waits for the UI's thread.
const UI_WAIT: Duration = Duration::from_secs(5);
/// The largest body accepted.
const MAX_BODY: usize = 4 << 20;

/// Starts the server on its own thread.
pub fn spawn() {
    let port = std::env::var("BG3BOT_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(DEFAULT_PORT);
    // (The server's threads read real time: how long a request waits for a game thread is the bridge's own business.)
    let started = std::thread::Builder::new().name("bg3bridge-http".into()).spawn(move || match TcpListener::bind(("127.0.0.1", port)) {
        Ok(listener) => {
            speed::real_time_here();
            crate::log!("server: listening on 127.0.0.1:{port}");
            for stream in listener.incoming().flatten() {
                let request = move || {
                    speed::real_time_here();
                    crate::guard("request", (), || serve(stream))
                };
                let _ = std::thread::Builder::new().name("bg3bridge-req".into()).spawn(request);
            }
        }
        Err(e) => crate::log!("server: cannot listen on {port}: {e}"),
    });
    if let Err(e) = started {
        crate::log!("server: no thread: {e}");
    }
}

/// A parsed request.
struct Request {
    /// `GET` or `POST`
    method: String,
    /// the path without the query
    path: String,
    /// the query string's pairs
    query: Vec<(String, String)>,
    /// the body
    body: Vec<u8>,
}

impl Request {
    /// A query parameter.
    fn param(&self, key: &str) -> Option<&str> {
        self.query.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

/// Reads one request from `stream`.
fn read_request(stream: &TcpStream) -> Option<Request> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();
    let mut length = 0usize;
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).ok()? == 0 || h == "\r\n" || h == "\n" {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                length = v.trim().parse().ok()?;
            }
        }
    }
    if length > MAX_BODY {
        return None;
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    let (path, qs) = target.split_once('?').unwrap_or((target.as_str(), ""));
    let query = qs.split('&').filter(|p| !p.is_empty()).map(|p| p.split_once('=').map(|(k, v)| (k.to_string(), v.to_string())).unwrap_or((p.to_string(), String::new()))).collect();
    Some(Request { method, path: path.to_string(), query, body })
}

/// Answers one connection.
fn serve(mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let Some(req) = read_request(&stream) else { return };
    let (status, body) = match route(&req) {
        Ok(v) => (200, v),
        Err((status, msg)) => (status, json!({ "error": msg })),
    };
    let text = body.to_string();
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        _ => "Service Unavailable",
    };
    let _ = write!(stream, "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
}

/// A failed request: the status and a message.
type Failure = (u16, String);

/// Reads the body as JSON of type `T`.
fn body<T: for<'de> Deserialize<'de>>(req: &Request) -> Result<T, Failure> {
    serde_json::from_slice(&req.body).map_err(|e| (400, format!("bad body: {e}")))
}

/// Answers a request.
fn route(req: &Request) -> Result<Value, Failure> {
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") => Ok(json!({
            "ok": true,
            "bridge": "bg3bridge",
            "version": env!("CARGO_PKG_VERSION"),
            "pid": std::process::id(),
            "frame": window::frame(),
            "stories": osiris::stories(),
            "functions": osiris::functions().len(),
            "tick_ms": osiris::since_tick().map(|d| d.as_millis() as u64),
            "speed": speed::get(),
            "fast_clocks": speed::fast_clocks(),
            "clocks": speed::clocks_used(),
        })),
        ("GET", "/functions") => Ok(serde_json::to_value(osiris::functions()).unwrap_or(Value::Null)),
        ("GET", "/events") => {
            let since = req.param("since").and_then(|s| s.parse().ok()).unwrap_or(0);
            let max = req.param("max").and_then(|s| s.parse().ok()).unwrap_or(2000);
            let (events, last) = osiris::events::since(since, max);
            Ok(json!({ "events": events, "last": last }))
        }
        ("POST", "/osi") => {
            let one: OsiRequest = body(req)?;
            STORY.ask(story_wait(osiris::since_tick()), move || one.run()).ok_or((503, "the story's thread did not run the request (no story loaded?)".to_string()))?.map_err(|e| (400, e))
        }
        ("POST", "/osi/batch") => {
            let many: Vec<OsiRequest> = body(req)?;
            let answers = STORY.ask(story_wait(osiris::since_tick()), move || many.into_iter().map(|r| r.run().unwrap_or_else(|e| json!({ "error": e }))).collect::<Vec<Value>>());
            answers.map(Value::from).ok_or((503, "the story's thread did not run the request (no story loaded?)".to_string()))
        }
        ("POST", "/resources") => {
            let asks: Vec<crate::purse::Ask> = body(req)?;
            crate::purse::ready().map_err(|e| (404, e))?;
            let answers = STORY.ask(story_wait(osiris::since_tick()), move || crate::guard("resources", Vec::new(), || crate::purse::run(&asks)));
            answers.map(Value::from).ok_or((503, "the story's thread did not run the request (no story loaded?)".to_string()))
        }
        ("POST", "/input") => {
            let inputs: Vec<crate::input::Input> = body(req)?;
            let due = window::send(&inputs).map_err(|e| (400, e))?;
            Ok(json!({ "due": due, "frame": window::frame() }))
        }
        ("GET", "/sdl") => Ok(window::status()),
        ("GET", "/ui") => Ok(ui::status()),
        ("POST", "/ui/tree") => {
            let opts: ui::DumpOptions = if req.body.is_empty() { ui::DumpOptions { hidden: false, all: false, max_depth: None } } else { body(req)? };
            on_ui(move || ui::dump(&opts))
        }
        ("POST", "/ui/find") => {
            let q: FindRequest = body(req)?;
            on_ui(move || ui::find(&q.text, q.exact))
        }
        ("POST", "/ui/data") => {
            let q: DataRequest = body(req)?;
            on_ui(move || match &q.class {
                Some(class) => ui::data::read_each(class, &q.select),
                None => ui::data::read(q.id, &q.path),
            })
        }
        ("POST", "/ui/act") => {
            let action: ui::Action = body(req)?;
            on_ui(move || ui::act(&action))
        }
        ("POST", "/configure") => {
            let c: Configure = body(req)?;
            window::configure(c.keep_focus, c.exclusive);
            if let Some(ids) = c.clocks {
                speed::set_clocks(&ids);
            }
            if let Some(s) = c.speed {
                speed::set(s);
            }
            if let Some(fps) = c.frames {
                speed::pace(fps);
            }
            let (linger_us, linger_most_us) = osiris::set_linger(c.linger_us, c.linger_most_us);
            Ok(json!({ "ok": true, "linger_us": linger_us, "linger_most_us": linger_most_us }))
        }
        _ => Err((404, format!("no {} {}", req.method, req.path))),
    }
}

/// Runs `f` on the UI's thread.
fn on_ui(f: impl FnOnce() -> Result<Value, String> + Send + 'static) -> Result<Value, Failure> {
    UI.ask(UI_WAIT, f).ok_or((503, "the UI's thread did not run the request".to_string()))?.map_err(|e| (400, e))
}

/// `POST /ui/find`'s body.
#[derive(Deserialize)]
struct FindRequest {
    /// the text looked for
    text: String,
    /// only elements showing exactly that text (else: containing it)
    #[serde(default)]
    exact: bool,
}

/// `POST /ui/data`'s body: one element's data, or the same values of every element of a class.
#[derive(Deserialize)]
struct DataRequest {
    /// the element whose data is read
    #[serde(default)]
    id: u64,
    /// the properties leading from its data to what is read
    #[serde(default)]
    path: Vec<String>,
    /// the class whose every shown element is read instead
    class: Option<String>,
    /// the dotted property paths read of each
    #[serde(default)]
    select: Vec<String>,
}

/// `POST /configure`'s body.
#[derive(Deserialize)]
struct Configure {
    /// never tell the game it lost the focus
    keep_focus: Option<bool>,
    /// drop the real mouse and keyboard
    exclusive: Option<bool>,
    /// the game's speed
    speed: Option<f64>,
    /// the most frames drawn in a real second (0: as many as it can)
    frames: Option<u32>,
    /// the clocks that run fast (by id)
    clocks: Option<Vec<u32>>,
    /// how long the story's thread stays for the bot's next request after answering one, in microseconds
    linger_us: Option<u64>,
    /// how long it stays for the bot's requests at most after one event, in microseconds
    linger_most_us: Option<u64>,
}

/// One Osiris call, query or event from the bot.
#[derive(Deserialize)]
struct OsiRequest {
    /// a call's name
    call: Option<String>,
    /// a query's name
    query: Option<String>,
    /// an event's name (sent to the story as the engine would)
    #[serde(default)]
    event: Option<String>,
    /// the arguments (null for a query's out-parameters)
    #[serde(default)]
    args: Vec<Value>,
}

impl OsiRequest {
    /// Runs it (on the story's thread).
    fn run(self) -> Result<Value, String> {
        match (self.call, self.query, self.event) {
            (Some(name), None, None) => {
                crate::climbs::ordered(&name, &self.args);
                osiris::call(&name, &self.args).map(|ok| json!({ "ok": ok }))
            }
            (None, Some(name), None) => osiris::query(&name, &self.args).map(|(ok, args)| json!({ "ok": ok, "args": args })),
            (None, None, Some(name)) => osiris::raise(&name, &self.args).map(|ok| json!({ "ok": ok })),
            _ => Err("give one of call, query or event".into()),
        }
    }
}

/// How long a request waits for a story that last ticked `since` ago (None: never yet).
fn story_wait(since: Option<Duration>) -> Duration {
    match since {
        Some(since) if since <= STORY_STALE => STORY_WAIT,
        _ => STALE_WAIT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_story_that_runs_none_is_not_waited_long_for() {
        assert_eq!(story_wait(Some(Duration::from_millis(20))), STORY_WAIT, "running");
        assert_eq!(story_wait(Some(Duration::from_secs(5))), STALE_WAIT, "loading");
        assert_eq!(story_wait(None), STALE_WAIT, "at the main menu");
    }

    /// A request with this method, path and query.
    fn req(method: &str, target: &str, body: &str) -> Request {
        let (path, qs) = target.split_once('?').unwrap_or((target, ""));
        let query = qs.split('&').filter(|p| !p.is_empty()).filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect();
        Request { method: method.into(), path: path.into(), query, body: body.as_bytes().to_vec() }
    }

    #[test]
    fn the_ping_answers_without_a_game() {
        let v = route(&req("GET", "/", "")).unwrap();
        assert_eq!(v["bridge"], "bg3bridge");
    }

    #[test]
    fn unknown_paths_and_bad_bodies_are_refused() {
        assert_eq!(route(&req("GET", "/nope", "")).unwrap_err().0, 404);
        assert_eq!(route(&req("POST", "/input", "{")).unwrap_err().0, 400);
        assert!(OsiRequest { call: None, query: None, event: None, args: vec![] }.run().is_err());
        assert!(OsiRequest { call: Some("Nope".into()), query: None, event: None, args: vec![] }.run().is_err());
    }

    #[test]
    fn events_read_from_the_query() {
        osiris::events::push("Ping".into(), vec![]);
        let v = route(&req("GET", "/events?since=0&max=5", "")).unwrap();
        assert!(v["last"].as_u64().unwrap() >= 1);
    }
}
