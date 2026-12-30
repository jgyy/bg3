//! The Osiris built-ins the bot uses, typed.
//!
//! Each is one request to the bridge (`POST /osi`). Characters and objects are named by their GUID string, with or
//! without the name in front (`S_Player_Gale_ad9af97d-...` or `ad9af97d-...`). Positions are `[x, y, z]` with `y`
//! up: `x` and `z` are the map's coordinates.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{Bridge, BridgeError, Event, Listing};
use crate::log_warning;
use crate::logging::Logger;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.bridge");

/// How long a listing may be under way before what it has found is taken as it is.
const LISTING_WAIT: Duration = Duration::from_secs(8);
/// How long a step waits for a listing to end before it goes on with the listing read again on a later step.
const IN_STEP: Duration = Duration::from_secs(2);
/// How often a listing is read while a step waits for it. The bridge answers a read of the events from its own
/// ring buffer, without the story's thread, so a short pause costs the game nothing (a step of several dozen
/// listings stood for seconds at 20 ms a read).
const POLL: Duration = Duration::from_millis(2);

/// A position in the world: x, height, z.
pub type Pos = [f64; 3];

/// The flat distance between two positions (ignoring height).
pub fn flat_distance(a: Pos, b: Pos) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The GUID part of an object's name (`S_Player_Gale_ad9...` is `ad9...`): the last 36 characters.
pub fn guid(name: &str) -> &str {
    if name.len() >= 36 {
        &name[name.len() - 36..]
    } else {
        name
    }
}

/// Whether two object names are the same object.
pub fn same(a: &str, b: &str) -> bool {
    !a.is_empty() && guid(a) == guid(b)
}

/// Value `i` of a query's answer as a float.
fn f(args: &[Value], i: usize) -> f64 {
    args.get(i).and_then(Value::as_f64).unwrap_or(0.0)
}

/// How far beyond the radius asked about an answer of the game's lies that is of another place, in metres.
const ELSEWHERE: f64 = 3.0;
/// Nobody, as the story's scripts name them.
const NOBODY: &str = "NULL_00000000-0000-0000-0000-000000000000";
/// The tag the player's own characters (the avatars) carry.
const AVATAR_TAG: &str = "AVATAR_306b9b05-1057-4770-aa17-01af21acd650";

/// What the bot sees of a character from afar.
#[derive(Debug, Clone, PartialEq)]
pub struct Sighting {
    /// the character
    pub name: String,
    /// whether the one looking sees it as an enemy
    pub enemy: bool,
    /// whether it is dead
    pub dead: bool,
    /// its level
    pub level: i64,
    /// its hit points
    pub hp: i64,
    /// where it is
    pub at: Option<Pos>,
}

/// Value `i` of a query's answer as an integer.
fn n(args: &[Value], i: usize) -> i64 {
    args.get(i).and_then(Value::as_i64).unwrap_or(0)
}

/// Value `i` of a query's answer as a string.
fn s(args: &[Value], i: usize) -> String {
    args.get(i).and_then(Value::as_str).unwrap_or("").to_string()
}

/// The statuses that silence a character.
const SILENCES: [&str; 2] = ["SILENCED", "SHA_SILENTLIBRARY_LIBRARIANSILENCE_STATUS"];

impl Bridge {
    /// The character the player controls (the host's), as a GUID.
    pub fn host_character(&self) -> Result<Option<String>, BridgeError> {
        Ok(self.query("GetHostCharacter", &[Value::Null])?.map(|a| s(&a, 0)).filter(|g| !g.is_empty()))
    }

    /// Whether the player controls `character` now (it is the one selected, whom the others in its group follow). Not the same as
    /// [`Bridge::host_character`], which names the player's own character whoever is selected.
    pub fn controlled(&self, character: &str) -> Result<bool, BridgeError> {
        self.is("IsControlled", character)
    }

    /// Whether a character is the player's own (the avatar made in character creation, not a companion).
    pub fn is_avatar(&self, character: &str) -> Result<bool, BridgeError> {
        Ok(self.query("IsTagged", &[json!(character), json!(AVATAR_TAG), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)) == Some(1))
    }

    /// The player's avatar: the character under control if it is the avatar, else the avatar found around it (the
    /// game's host is whoever is under control, and a fight hands control to each party member in turn).
    pub fn avatar(&self) -> Result<Option<String>, BridgeError> {
        // (Among the characters the game counts as the player's own first: as a new game starts, the character
        // under control is for a moment the one shown while the avatar was made, in a level of its own.)
        for c in self.players()? {
            if self.is_avatar(&c)? {
                return Ok(Some(guid(&c).to_string()));
            }
        }
        let Some(host) = self.host_character()? else { return Ok(None) };
        if self.is_avatar(&host)? {
            return Ok(Some(host));
        }
        let around = self.characters_around(&host, 2000.0)?;
        for chunk in around.chunks(100) {
            let asks: Vec<Value> = chunk.iter().map(|c| json!({ "query": "IsTagged", "args": [c, AVATAR_TAG, null] })).collect();
            let answers = self.batch(&asks)?;
            for (c, a) in chunk.iter().zip(&answers) {
                if a.get("args").and_then(Value::as_array).and_then(|x| x.get(2)).and_then(Value::as_i64) == Some(1) {
                    return Ok(Some(guid(c).to_string()));
                }
            }
        }
        Ok(Some(host))
    }

    /// Where an object is.
    pub fn position(&self, obj: &str) -> Result<Option<Pos>, BridgeError> {
        Ok(self.query("GetPosition", &[json!(obj), Value::Null, Value::Null, Value::Null])?.map(|a| [f(&a, 1), f(&a, 2), f(&a, 3)]))
    }

    /// Which way an object is turned, in degrees about the vertical axis (as the game's `GetRotation` gives it).
    pub fn yaw(&self, obj: &str) -> Result<Option<f64>, BridgeError> {
        Ok(self.query("GetRotation", &[json!(obj), Value::Null, Value::Null, Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_f64)))
    }

    /// Where each of `objects` is, asked in one request (a question one at a time costs a tick of the game each).
    pub fn positions(&self, objects: &[&str]) -> Result<Vec<Option<Pos>>, BridgeError> {
        let asks: Vec<Value> = objects.iter().map(|o| json!({ "query": "GetPosition", "args": [o, null, null, null] })).collect();
        if asks.is_empty() {
            return Ok(Vec::new());
        }
        let found = self.batch(&asks)?;
        Ok((0..objects.len())
            .map(|i| found.get(i).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.get("args").and_then(Value::as_array)).map(|a| [f(a, 1), f(a, 2), f(a, 3)]))
            .collect())
    }

    /// An object's hit points.
    pub fn hitpoints(&self, obj: &str) -> Result<Option<i64>, BridgeError> {
        Ok(self.query("GetHitpoints", &[json!(obj), Value::Null])?.map(|a| n(&a, 1)))
    }

    /// An object's maximum hit points.
    pub fn max_hitpoints(&self, obj: &str) -> Result<Option<i64>, BridgeError> {
        Ok(self.query("GetMaxHitpoints", &[json!(obj), Value::Null])?.map(|a| n(&a, 1)))
    }

    /// The level (region) an object is in (`TUT_Avernus_C`, `WLD_Main_A` ...).
    pub fn region(&self, obj: &str) -> Result<Option<String>, BridgeError> {
        Ok(self.query("GetRegion", &[json!(obj), Value::Null])?.map(|a| s(&a, 1)).filter(|r| !r.is_empty()))
    }

    /// A yes/no query of one object (`IsDead`, `IsInCombat` ...).
    pub fn is(&self, query: &str, obj: &str) -> Result<bool, BridgeError> {
        Ok(self.query(query, &[json!(obj), Value::Null])?.is_some_and(|a| n(&a, 1) != 0))
    }

    /// Whether `obj` is on stage, in the world (the story takes a character off it when it leaves for good: the grove's tieflings once the raid
    /// is over, Dammon and the chef among them. What is off stage keeps its place and its wares and answers every other question as before, and
    /// asked to trade it opens a window against nobody, which takes the game down when it is closed, 2026-12-18).
    pub fn on_stage(&self, obj: &str) -> Result<bool, BridgeError> {
        self.is("IsOnStage", obj)
    }

    /// Whether `who` has `what` in sight from where it stands.
    pub fn sees(&self, who: &str, what: &str) -> Result<bool, BridgeError> {
        Ok(self.query("HasLineOfSight", &[json!(who), json!(what), Value::Null])?.is_some_and(|a| n(&a, 2) != 0))
    }

    /// Sends a character walking (or running: `speed` is `Walk`, `Run` or `Sprint`) to a position; the engine fires
    /// `EntityEvent(character, event)` on arrival. A walk under way that leads elsewhere is ended first (see `walks`).
    pub fn move_to(&self, character: &str, to: Pos, speed: &str, event: &str) -> Result<bool, BridgeError> {
        if let Some(from) = self.position(character)? {
            if self.walks.order(character, from, to) {
                self.call_unchanging("PurgeOsirisQueue", &[json!(character), json!(1)])?;
            }
        }
        self.call("CharacterMoveToPosition", &[json!(character), json!(to[0]), json!(to[1]), json!(to[2]), json!(speed), json!(event), json!(0)])
    }

    /// Ends the walk `character` is on, if any: what it is to do next it does from where it stands, at once (an order after
    /// a walk waits in the character's queue until the walk is done, or goes unheard).
    pub fn stand_still(&self, character: &str) -> Result<(), BridgeError> {
        if let Some(at) = self.position(character)? {
            if self.walks.end(character, at) {
                self.call_unchanging("PurgeOsirisQueue", &[json!(character), json!(1)])?;
            }
        }
        Ok(())
    }

    /// Where `who` was sent walking last, unless it was given another order since.
    pub fn sent_to(&self, who: &str) -> Option<Pos> {
        self.walks.sent_to(who)
    }

    /// Drops whatever `who` was ordered and has not done yet, whenever that was.
    pub fn forget_orders(&self, who: &str) -> Result<(), BridgeError> {
        self.walks.other_order(who);
        self.call_unchanging("PurgeOsirisQueue", &[json!(who), json!(1)])?;
        self.call_unchanging("FlushOsirisQueue", &[json!(who)])?;
        Ok(())
    }

    /// Has `who` jump to `to` from where it stands; `afresh`, what it was told before and has not done is dropped first. (An order the game
    /// could not carry out stays at the head of the character's queue, and nothing after it is heard: Karlach, walked off as she was
    /// about to jump, was told to jump sixty times over in five minutes and never did, 2026-12-22.)
    pub fn jump_to(&self, who: &str, to: Pos, afresh: bool) -> Result<bool, BridgeError> {
        self.over_with(who, "Projectile_Jump", to, afresh)
    }

    /// Has `who` go over to `to` through the air with `spell`, a jump or a flight (see [`Self::jump_to`]).
    pub fn over_with(&self, who: &str, spell: &str, to: Pos, afresh: bool) -> Result<bool, BridgeError> {
        if afresh {
            self.call_unchanging("PurgeOsirisQueue", &[json!(who), json!(1)])?;
        }
        self.call("UseSpellAtPosition", &[json!(who), json!(spell), json!(to[0]), json!(to[1]), json!(to[2]), json!(0)])
    }

    /// Whether a story flag is set (`obj` is the flag's owner; NULL GUID for global flags).
    pub fn flag(&self, flag: &str, obj: &str) -> Result<bool, BridgeError> {
        Ok(self.query("GetFlag", &[json!(flag), json!(obj), Value::Null])?.is_some_and(|a| n(&a, 2) != 0))
    }

    /// What an iterating call of the story's names (each through an `EntityEvent` tagged for this call, read back
    /// here): `call` is given `args`, then the tag and the event that ends the iteration. A listing takes several
    /// passes of the story, so nothing waits for it: it is started, read back on each later step until it ends, and
    /// meanwhile the step is told it is [`BridgeError::Pending`] (a step that waited here stood for many seconds, the
    /// host standing with it).
    fn iterate(&self, call: &str, args: &[Value], what: &str) -> Result<Vec<String>, BridgeError> {
        let key = super::listings::key(call, args);
        if let Some(found) = self.made_ahead(&key) {
            return Ok(found);
        }
        let mut listing = match self.take_listing(&key) {
            Some(listing) => listing,
            None => {
                let cursor = self.events(i64::MAX)?.last;
                let tag = format!("bg3bot_{what}_{cursor}");
                let done = format!("{tag}_done");
                let asked: Vec<Value> = args.iter().cloned().chain([json!(tag), json!(done)]).collect();
                // (Listing changes nothing in the game.)
                if !self.call_unchanging(call, &asked)? {
                    return Ok(Vec::new());
                }
                Listing { cursor, tag, done, found: Vec::new(), asked: Instant::now() }
            }
        };
        // (A listing ends within a few passes of the story, a fraction of a second: it is waited for here, up to
        // `IN_STEP`, so that the step goes on as a whole. One still open after that is read again on the next step.)
        let waited = Instant::now();
        loop {
            let page = self.events(listing.cursor)?;
            listing.cursor = page.last.max(listing.cursor);
            if Self::read_listing(&page.events, &listing.tag, &listing.done, &mut listing.found) {
                return Ok(listing.found);
            }
            if listing.asked.elapsed() >= LISTING_WAIT {
                log_warning!(LOG, "{call} for {what} did not end in {} s: what it found is taken as it is", LISTING_WAIT.as_secs());
                return Ok(listing.found);
            }
            if waited.elapsed() >= IN_STEP {
                break;
            }
            std::thread::sleep(POLL);
        }
        self.put_listing(key, listing);
        Err(BridgeError::Pending(what.to_string()))
    }

    /// Reads the entries of a listing out of `events`: each entry tagged `tag` is added to `found`; the answer is
    /// whether `done` has come.
    fn read_listing(events: &[Event], tag: &str, done: &str, found: &mut Vec<String>) -> bool {
        let mut finished = false;
        for e in events {
            if e.name == "EntityEvent" && e.s(1) == tag {
                found.push(e.s(0).to_string());
            }
            if e.s(1) == done || e.s(0) == done {
                finished = true;
            }
        }
        finished
    }

    /// The listing under way for `key`, taken out of the bridge (see [`Bridge::iterate`]).
    fn take_listing(&self, key: &str) -> Option<Listing> {
        self.listings.lock().ok()?.remove(key)
    }

    /// Keeps a listing under way for the steps after; listings asked for longer ago than [`LISTING_WAIT`] are dropped.
    fn put_listing(&self, key: String, listing: Listing) {
        if let Ok(mut listings) = self.listings.lock() {
            listings.retain(|_, l| l.asked.elapsed() < LISTING_WAIT);
            listings.insert(key, listing);
        }
    }

    /// The characters within `radius` of `obj`.
    pub fn characters_around(&self, obj: &str, radius: f64) -> Result<Vec<String>, BridgeError> {
        self.iterate("IterateCharactersAround", &[json!(obj), json!(radius)], "around")
    }

    /// The items in `obj`'s inventory (as listed a moment ago, where the bot has done nothing since: a listing
    /// takes a few passes of the story, and a look at the party's gear asks for the same packs many times over).
    pub fn inventory(&self, obj: &str) -> Result<Vec<String>, BridgeError> {
        if let Some(items) = self.listed(obj) {
            return Ok(items);
        }
        let mates = self.housemates(obj);
        if mates.len() > 1 {
            self.inventories_ahead(&mates)?;
            if let Some(items) = self.listed(obj) {
                return Ok(items);
            }
        }
        let items = self.iterate("IterateInventory", &[json!(obj)], "inventory")?;
        self.keep_listing(obj, &items);
        Ok(items)
    }

    /// The characters the game counts as the player's own: the party's members, and what they have summoned.
    pub fn players(&self) -> Result<Vec<String>, BridgeError> {
        self.iterate("IteratePlayerCharacters", &[], "players")
    }

    /// Looks at many characters at once (in batches): how `looker` sees them.
    pub fn survey(&self, looker: &str, names: &[String]) -> Result<Vec<Sighting>, BridgeError> {
        let mut out = Vec::new();
        let mut asks = Vec::new();
        for n in names {
            asks.push(json!({ "query": "IsEnemy", "args": [looker, n, null] }));
            asks.push(json!({ "query": "IsDead", "args": [n, null] }));
            asks.push(json!({ "query": "GetLevel", "args": [n, null] }));
            asks.push(json!({ "query": "GetPosition", "args": [n, null, null, null] }));
            asks.push(json!({ "query": "GetHitpoints", "args": [n, null] }));
        }
        let answers = self.batch(&asks)?;
        let args = |k: usize| answers.get(k).filter(|v| v.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|v| v.get("args")).and_then(Value::as_array);
        for (i, n) in names.iter().enumerate() {
            let int = |k: usize, at: usize| args(5 * i + k).and_then(|a| a.get(at)).and_then(Value::as_i64);
            out.push(Sighting {
                name: n.clone(),
                enemy: int(0, 2) == Some(1),
                dead: int(1, 1) == Some(1),
                level: int(2, 1).unwrap_or(0),
                hp: int(4, 1).unwrap_or(0),
                at: args(5 * i + 3).map(|a| [f(a, 1), f(a, 2), f(a, 3)]),
            });
        }
        Ok(out)
    }

    /// Whether `a` sees `b` as an enemy.
    pub fn is_enemy(&self, a: &str, b: &str) -> Result<bool, BridgeError> {
        Ok(self.query("IsEnemy", &[json!(a), json!(b), Value::Null])?.is_some_and(|r| n(&r, 2) != 0))
    }

    /// The distance between two objects.
    pub fn distance(&self, a: &str, b: &str) -> Result<Option<f64>, BridgeError> {
        Ok(self.query("GetDistanceTo", &[json!(a), json!(b), Value::Null])?.map(|r| f(&r, 2)))
    }

    /// Makes `attacker` attack `target` (walking into reach first).
    pub fn attack(&self, attacker: &str, target: &str) -> Result<bool, BridgeError> {
        self.call("Attack", &[json!(attacker), json!(target), json!(0)])
    }

    /// Makes `character` use an item (a door, a lever, a device); `EntityEvent(character, event)` when done. The
    /// two numbers are the story's own for a use (`Use(_Npc, _Door, 1, 0, ...)` in its scripts): with the first 0, as
    /// measured on the Nautiloid's doors, the use is reported done and the door stays shut.
    pub fn use_item(&self, character: &str, item: &str, event: &str) -> Result<bool, BridgeError> {
        self.call("Use", &[json!(character), json!(item), json!(1), json!(0), json!(event)])
    }

    /// Makes `character` use an item it ends up on (a ladder to climb, as the story's scripts use one: `1, 1`);
    /// `EntityEvent(character, event)` when done.
    pub fn climb(&self, character: &str, item: &str, event: &str) -> Result<bool, BridgeError> {
        self.call("Use", &[json!(character), json!(item), json!(1), json!(1), json!(event)])
    }

    /// An item made from `template` in `character`'s own inventory, if any.
    pub fn item_in_inventory(&self, template: &str, character: &str) -> Result<Option<String>, BridgeError> {
        Ok(self.query("GetItemByTemplateInInventory", &[json!(template), json!(character), Value::Null])?.map(|a| s(&a, 2)).filter(|i| !i.is_empty()))
    }

    /// For each of `asked` (an item's template and a character): the item made from the template in the character's
    /// own inventory, if any; all asked in one request.
    pub fn items_in_inventories(&self, asked: &[(&str, &str)]) -> Result<Vec<Option<String>>, BridgeError> {
        let asks: Vec<Value> = asked.iter().map(|(template, who)| json!({ "query": "GetItemByTemplateInInventory", "args": [template, who, null] })).collect();
        let answers = if asks.is_empty() { Vec::new() } else { self.batch(&asks)? };
        Ok((0..asked.len())
            .map(|i| {
                answers.get(i).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer("/args/2")).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)
            })
            .collect())
    }

    /// Whether a character knows a spell (`Projectile_FireBolt` ...).
    pub fn has_spell(&self, character: &str, spell: &str) -> Result<bool, BridgeError> {
        Ok(self.query("HasSpell", &[json!(character), json!(spell), Value::Null])?.is_some_and(|a| n(&a, 2) != 0))
    }

    /// Makes a character cast a spell (or use an action such as `Target_MainHandAttack`) at a target, walking up to
    /// where it reaches first if it must.
    pub fn use_spell(&self, caster: &str, spell: &str, target: &str) -> Result<bool, BridgeError> {
        self.call("UseSpell", &[json!(caster), json!(spell), json!(target), json!(target), json!(0)])
    }

    /// Makes a character cast a spell (or strike) at a target from where it stands. (With a walk up allowed the
    /// engine plans one even for a caster already in reach, and refuses the cast when it finds no way to walk:
    /// among allies crowding one enemy, on a stair. Measured on 2026-12-05: a shot refused so over and over from
    /// 1.6 m was cast at once this way.)
    pub fn use_spell_here(&self, caster: &str, spell: &str, target: &str) -> Result<bool, BridgeError> {
        self.call("UseSpell", &[json!(caster), json!(spell), json!(target), json!(target), json!(1)])
    }

    /// Asks `npc` to talk to `player` the way a click on them does (the story picks the dialog).
    pub fn talk(&self, npc: &str, player: &str) -> Result<bool, BridgeError> {
        self.raise("DialogStartRequested", &[json!(npc), json!(player)])
    }

    /// Whether `character` is in the party.
    pub fn in_party(&self, character: &str) -> Result<bool, BridgeError> {
        Ok(self.query("IsPartyMember", &[json!(character), json!(0), Value::Null])?.is_some_and(|a| n(&a, 2) != 0))
    }

    /// The nearest position within `radius` of `at` where `character` can stand (None when there is none). One the game answers for with a spot of its own (see [`Bridge::left_behind`]) is asked for as
    /// nobody.
    pub fn valid_position(&self, at: Pos, radius: f64, character: &str) -> Result<Option<Pos>, BridgeError> {
        match self.position_for(at, radius, character)? {
            Some(found) if flat_distance(found, at) > radius + ELSEWHERE => self.position_for(at, radius, NOBODY),
            found => Ok(found),
        }
    }

    /// Whether the game answers for `character` as if it still stood where it does not: asked where it can stand about its own feet, it names the spot it was taken from by the map. (Lae'zel, taken by
    /// the map off a walk to a torch, was told of that spot 75 m away wherever she asked: no landing for a jump of two metres and a half, and the party stood there for minutes, 2026-12-27.)
    pub fn left_behind(&self, character: &str) -> Result<bool, BridgeError> {
        let Some(at) = self.position(character)? else { return Ok(false) };
        Ok(self.position_for(at, 1.0, character)?.is_some_and(|found| flat_distance(found, at) > 1.0 + ELSEWHERE))
    }

    /// What the game answers when asked where within `radius` of `at` `character` can stand.
    fn position_for(&self, at: Pos, radius: f64, character: &str) -> Result<Option<Pos>, BridgeError> {
        let args = [json!(at[0]), json!(at[1]), json!(at[2]), json!(radius), json!(character), json!(0), Value::Null, Value::Null, Value::Null];
        Ok(self.query("FindValidPosition", &args)?.map(|a| [f(&a, 6), f(&a, 7), f(&a, 8)]))
    }

    /// A character's level.
    pub fn level(&self, character: &str) -> Result<Option<i64>, BridgeError> {
        Ok(self.query("GetLevel", &[json!(character), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)))
    }

    /// How much of an action resource a character has (`SpellSlot` of a level, `Rage`, `ActionPoint` ...), with what the bot has taken off that count for the HUD to show (see `taken`).
    pub fn resource(&self, character: &str, name: &str, level: i64) -> Result<Option<f64>, BridgeError> {
        Ok(self
            .query("GetActionResourceValuePersonal", &[json!(character), json!(name), json!(level), Value::Null])?
            .and_then(|a| a.get(3).and_then(Value::as_f64))
            .map(|has| has + self.taken_off(character, name, level)))
    }

    /// Whether a character has a status (`RAGE` ...) on.
    pub fn has_status(&self, character: &str, status: &str) -> Result<bool, BridgeError> {
        Ok(self.query("HasActiveStatus", &[json!(character), json!(status), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)) == Some(1))
    }

    /// Whether a character has a passive (`SculptSpells` ...).
    pub fn has_passive(&self, character: &str, passive: &str) -> Result<bool, BridgeError> {
        Ok(self.query("HasPassive", &[json!(character), json!(passive), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)) == Some(1))
    }

    /// Whether a character (or a thing) bears a tag.
    pub fn tagged(&self, who: &str, tag: &str) -> Result<bool, BridgeError> {
        Ok(self.query("IsTagged", &[json!(who), json!(tag), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_i64)) == Some(1))
    }

    /// Whether `character` is silenced: no spell's words and no scroll's can be spoken (by the spell, by its aura, or by the
    /// Silent Library's librarian, whose silence holds while the party stands in the library).
    pub fn silenced(&self, character: &str) -> Result<bool, BridgeError> {
        let asks: Vec<Value> = SILENCES.iter().map(|status| json!({ "query": "HasActiveStatus", "args": [character, status, null] })).collect();
        Ok(self.batch(&asks)?.iter().any(|a| a.get("ok").and_then(Value::as_bool) == Some(true) && a.pointer("/args/2").and_then(Value::as_i64) == Some(1)))
    }

    /// The conversation `character` is in (its instance), or None when it is in none.
    pub fn speaks_in(&self, character: &str) -> Result<Option<i64>, BridgeError> {
        let answer = self.query("SpeakerGetDialog", &[json!(character), json!(0), Value::Null, Value::Null])?;
        Ok(answer.and_then(|a| a.get(3).and_then(Value::as_i64)))
    }

    /// Takes a party member under control (as clicking their portrait does).
    pub fn control(&self, character: &str) -> Result<bool, BridgeError> {
        self.call("MakePlayerActive", &[json!(character)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listing_is_read_back_until_its_end() {
        let page: crate::bridge::EventPage = crate::base::lenient::model(&json!({"events": [
            {"seq": 4, "name": "EntityEvent", "args": ["S_Player_Gale_ad9af97d-75da-406a-ae13-7071c563f604", "tag"]},
            {"seq": 5, "name": "EntityEvent", "args": ["NULL", "tag_done"]}
        ], "last": 5}));
        let mut found = Vec::new();
        assert!(!Bridge::read_listing(&page.events[..1], "tag", "tag_done", &mut found));
        assert!(Bridge::read_listing(&page.events[1..], "tag", "tag_done", &mut found));
        assert_eq!(found, vec!["S_Player_Gale_ad9af97d-75da-406a-ae13-7071c563f604".to_string()]);
    }

    #[test]
    fn guids_and_distances() {
        let a = "S_Player_Gale_ad9af97d-75da-406a-ae13-7071c563f604";
        assert_eq!(guid(a), "ad9af97d-75da-406a-ae13-7071c563f604");
        assert!(same(a, "ad9af97d-75da-406a-ae13-7071c563f604"));
        assert!(!same("", ""));
        assert_eq!(flat_distance([0.0, 5.0, 0.0], [3.0, -2.0, 4.0]), 5.0);
    }
}
