//! Looting: after a fight won, the host walks up to each fallen enemy and takes what it carried.
//!
//! What the fallen carry is what the party lives on: the gold Withers asks to raise a dead companion, healing potions, the odd better weapon. A player walks to a body, opens
//! it and takes all; the bot does the same, in the game's own window for it: the host walks up, opens the body or the container (`Use` for a thing, `OpenCharacterLootUI` for
//! a body: what a click on it does), and the window's Take All is pressed ([`window`]). What brings up no window is nothing a player opens, and is left (but for the chest a
//! prison keeps the party's own belongings in: those are taken all the same). Bodies far off, or that no walk leads to, are left.
//!
//! Loose things lying about unowned are picked up too (see `loose`).
//!
//! And foraging: the chests, crates, barrels and packs a level is furnished with hold what a party lives on between fights (gold, food for the camp, potions). Those nobody
//! owns, that stand unlocked with something in them, are walked up to and emptied the same way: the ones near the host's way as it goes, and all within a long walk when a
//! hunt is what it is at (a party with nothing to eat rests by halves, and loses the fights after).

pub(crate) mod about;
pub(crate) mod books;
pub(crate) mod finds;
mod food;
pub(crate) mod jars;
pub(crate) mod keys;
pub(crate) mod lock;
pub(super) mod loose;
pub(crate) mod touch;
pub(crate) mod traps;

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

pub use about::reward;
use about::{caches, near_enough, nearest_cache};

use super::travel;
use super::walkthrough::{tadpoles, Goal, Objective};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::{Player, Step};
use crate::{log_debug, log_info};

impl Loot {
    /// Whether a container or a body was told to be opened a moment ago: its window is on the way, or on show.
    pub(crate) fn opening(&self) -> bool {
        self.opened.as_ref().is_some_and(|(_, since)| since.elapsed() < OPENING)
    }

    /// Forgets which loose things and containers were done with, for a second look about: what was taken is gone and is passed over,
    /// what no walk got to is tried again. (Not what was opened and emptied: a chest was set out for again over 257 m of the Nautiloid two minutes after it
    /// was, 2026-12-24.)
    pub(crate) fn look_again(&mut self) {
        self.loose.forget_done();
        self.emptied.clone_from(&self.had);
        self.round.clear();
        self.turned_from.clear();
    }

    /// Whether the container `chest` was emptied, or left for good.
    pub(crate) fn is_emptied(&self, chest: &str) -> bool {
        self.emptied.iter().any(|c| c == chest)
    }

    /// Whether a treasure was laid in `what` that nobody has opened yet.
    pub(crate) fn is_sealed(&self, player: &Player, what: &str) -> bool {
        about::sealed(player, what)
    }

    /// Leaves `thing` for a while.
    fn put_off(&mut self, thing: &str) {
        self.deferred.retain(|(what, _)| what != thing);
        self.deferred.push((thing.to_string(), Instant::now()));
    }

    /// Whether `thing` is left for now.
    fn is_put_off(&self, thing: &str) -> bool {
        self.deferred.iter().any(|(what, since)| what == thing && since.elapsed() < lock::DEFER)
    }

    /// Takes `chest`, brought on the stage at `at` a moment ago (dug up: buried, it was no thing to walk to, and was left as out of
    /// reach), for one of the level's containers to empty, `locked` or not.
    pub(crate) fn unearthed(&mut self, chest: &str, at: [f64; 3], locked: bool) {
        self.emptied.retain(|c| c != chest);
        self.had.retain(|c| c != chest);
        self.round.remove(chest);
        self.deferred.retain(|(c, _)| c != chest);
        if let Some((_, caches)) = self.caches.as_mut().filter(|(_, caches)| !caches.iter().any(|(c, _)| c == chest)) {
            caches.push((chest.to_string(), at));
        }
        if locked && !self.locked.iter().any(|c| c == chest) {
            self.locked.push(chest.to_string());
        }
    }
}

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.loot");

/// Whether a roll the bot asked for itself, for a lock or against a trap, is in the air: the dice on the screen are no conversation's.
pub(crate) fn rolls_under_way(player: &Player) -> bool {
    player.story.loot.locks.rolling() || player.story.loot.traps.rolling()
}

/// How far from the host a body may lie to be looted.
const NEAR: f64 = 25.0;
/// How close the host stands to a body to take what it carried.
const REACH: f64 = 3.0;
/// How long the host may walk towards one body before it is left.
const PATIENCE: Duration = Duration::from_secs(25);
/// How long after a fight its bodies are still worth the walk (a rest in camp may come between).
const FRESH: Duration = Duration::from_secs(900);

/// How often the dead lying about the host are looked for (those of fights the bot no longer knows of: fought
/// before a save was loaded, or before the bot was started).
const SEARCH_EVERY: Duration = Duration::from_secs(45);
/// How far from the host the dead of fights the bot no longer knows of are looked for (near: the lands are strewn
/// with old dead, and the party has more to do than turn each one over).
const SEARCH_NEAR: f64 = 18.0;

/// How close the host stands to a container to open it (the game walks it the last steps, as it does for a click).
const OPEN_REACH: f64 = 5.0;
/// How near whoever is sent to empty a container walks up to it, in metres, and from how far at the most it is opened.
const AT_IT: (f64, f64) = (1.5, 3.5);
/// How long the window of a container or a body opened is waited for before it is left as nothing that opens.
const OPEN_TIME: Duration = Duration::from_secs(6);
/// How long a window told to open is taken to be on its way or on show, where something else is to be asked of the game.
const OPENING: Duration = Duration::from_secs(4);
/// How long a container's window is given to come up, the last steps to it included: of two hundred and sixty-six windows that came
/// up all but a few did within a second and a half, and before each chest that does not open the party stood for six.
const CHEST_OPEN_TIME: Duration = Duration::from_millis(2600);
/// How long after it was told to be opened a container is told once more, no window having come up.
const ASKED_AGAIN: Duration = Duration::from_millis(1300);
/// How long a body's window is given to come up before it is asked for once more: asked for from beside it, it opens in a third of
/// a second when it opens at all, and one asking in three goes unheard (the last of a walk under way: two hundred and sixty-six
/// opened against a hundred and forty-three not in two logs of 2026-12-15, each of those a stand of three seconds then).
const BODY_OPEN_TIME: Duration = Duration::from_millis(1200);
/// How often a body's window is asked for before the body is left.
const BODY_OPENINGS: usize = 3;
/// How long after the window's Take All a container counts as emptied (what cannot be taken stays in it, and its window
/// is closed then). A window that closes of itself is gone within half a second of the click (a hundred and thirty-four
/// of a hundred and seventy-nine in six hours' play; none took longer): before each of the forty-five that stayed open
/// the party stood for the rest of what was a second and more.
const TAKEN_TIME: Duration = Duration::from_millis(200);
/// The game's window of a container or a body opened, its button that takes all and the one that closes it.
const WINDOW: (&str, &str, &str) = ("ContainerWidget", "ButtonTakeAll", "CloseBtn");

/// What a level's containers have in their names.
const CACHES: [&str; 7] = ["CONT_", "Chest", "Crate", "Barrel", "Backpack", "Sack", "StrangeLoot"];
/// What containers better left alone have in their names: bait (an ambush's chest, a mimic), and the barrels of
/// drink, oil, water and powder (what they hold is the barrel), and the Selûnite shrine's sealed chest (it blows up under whoever opens it before the
/// prayer sheet is read by it: the walkthrough's own objective opens it once its seal is off).
const NOT_CACHES: [&str; 13] =
    ["Bait", "Ambush", "Mimic", "Trap", "Barrel_Alcohol", "Barrel_Oil", "Barrel_Water", "Barrel_Gunpowder", "OilBarrel", "GoblinBarrel", "Powder", "Throwable", "SeluneStash"];
/// How near a container somebody stands to be standing by it, in metres.
const GUARD: f64 = 25.0;
/// How many levels above the host somebody by a container is to be no match for the party.
const GUARD_LEVELS: i64 = 2;
/// How many containers are emptied before the game is saved for it.
const KEEP_EVERY: u32 = 3;
/// The least time between two saves made for what was looted (a save every half minute while foraging pushed the older
/// saves out of the game's twenty-five, and "a few saves back" came to a minute).
const KEEP_GAP: std::time::Duration = std::time::Duration::from_secs(4 * 60);
/// How near something stands to be had whatever the way, and how near the way being walked it stands to be had in passing: what is farther off waits for its turn (the exploring's tour), not a walk there and back.
pub(super) const AT_HAND: f64 = 6.0;
/// How far from the host a container may stand to be emptied in passing.
const IN_PASSING: f64 = 10.0;
/// How far from the host a container may stand to be walked to when the party is at a hunt.
const FAR_AFIELD: f64 = 30.0;
/// How far from the host a container may stand to be walked to when the party is out exploring (it walks by every
/// part of the level anyway).
const ROUND_ABOUT: f64 = 12.0;
/// How much longer than twice the distance a walk to something to be had may be before it is left.
const DETOUR: f64 = 20.0;
/// How much longer than the distance it may be to be made in passing: so many times it, and so many metres more. What is farther round waits for the exploring's tour.
const IN_STRIDE: (f64, f64) = (1.3, 4.0);
/// How far off a container known to hold food is walked to when the camp is short of supplies and the party is free to
/// go, and how many metres of height off.
const HUNGRY_REACH: (f64, f64) = (200.0, 40.0);
/// How far above or below the host a container may stand (another floor is another walk).
const SAME_FLOORS: f64 = 12.0;
/// How far above or below the host what is taken in passing may be (what stands on another floor is no passing by:
/// a host that climbs for each thing above and below it goes up and down a ladder all day).
const SAME_FLOOR: f64 = 2.5;
/// How much nearer a container the host comes, in metres, to be getting nearer.
const GAIN: f64 = 2.0;
/// How long the host may walk without getting nearer a container before it is left.
const STALLED: Duration = Duration::from_secs(20);
/// How long the host may walk towards one container before it is left.
const CACHE_PATIENCE: Duration = Duration::from_secs(90);

/// The chests the game puts a jailed party's belongings in (the story's `DB_PrisonChest`).
const PRISON_CHESTS: [&str; 5] = [
    "S_GOB_PlayerEquipmentChest_91b6994f-5f5f-4ed4-8ac8-f13b74fee987",
    "S_DEN_Prison_PlayerEquipmentChest_50cf38b5-d706-49bf-ba6f-8a9e9b0bedb3",
    "S_HAV_Prison_PlayerEquipmentChest_3b8f965f-b320-4575-88cc-9bde9ff86fb0",
    "S_LOW_Prison_PrisonChest_b3021c84-2d3b-438c-9b9e-9c6edba04ed3",
    "S_WYR_WyrmRockPrison_PlayerEquipmentChest_cf25f5dd-90fa-4770-ab2a-f47c56b53878",
];
/// How often the game is asked whether a prison's chest holds the party's belongings.
const BELONGINGS_EVERY: Duration = Duration::from_secs(20);
/// How long the host may walk towards the party's belongings before it does something else for a while.
const BELONGINGS_PATIENCE: Duration = Duration::from_secs(240);
/// How long the party's belongings are left where no walk led to them.
const BELONGINGS_LEFT: Duration = Duration::from_secs(600);

/// A container and where it stands.
type Cache = (String, [f64; 3]);

/// What the looting remembers.
#[derive(Debug, Clone, Default)]
pub struct Loot {
    /// the level's containers worth a walk (nobody's, unlocked, not empty) and where each stands; the level first
    caches: Option<(String, Vec<Cache>)>,
    /// which of them hold food for the camp (looked into where the camp is short of supplies)
    food: food::Food,
    /// the containers emptied, or left as out of reach
    emptied: Vec<String>,
    /// those of them opened and emptied
    had: Vec<String>,
    /// things and containers a long way round: left
    round: BTreeSet<String>,
    /// the chests too long a walk to turn aside for, and how far off each stood when that was found: asked again from nearer by (see `about::turned_from`)
    turned_from: std::collections::BTreeMap<String, f64>,
    /// the container walked to now, and since when
    foraging: Option<(String, Instant)>,
    /// the nearest the host has come to that container, and when it came that near
    nearest: Option<(f64, Instant)>,
    /// how many containers were emptied since the game was last saved for it
    unsaved: u32,
    /// the bodies still to loot, and when each fell to the list
    bodies: Vec<(String, Instant)>,
    /// the body walked to now, and since when
    going: Option<(String, Instant)>,
    /// the bodies set out for, each once for every time
    set_out: Vec<String>,
    /// the bodies still to loot when the game was last saved (they lie there in the save)
    kept: Vec<String>,
    /// the bodies looted, or left as out of reach
    done: Vec<String>,
    /// those of them done with when the game was last saved
    done_kept: Vec<String>,
    /// when the dead lying about the host were last looked for
    searched: Option<Instant>,
    /// the container or body opened now, and since when
    pub(crate) opened: Option<(String, Instant)>,
    /// when the open window's Take All was last pressed
    took: Option<Instant>,
    /// whether it was pressed once more since, the window having stayed open
    took_again: bool,
    /// how many times in a row the window was asked to close, and stood there still
    closes: u32,
    /// whether the container opened now was told to be opened once more, no window having come up
    asked_again: bool,
    /// where whoever opens something was last seen come farther, and when (see `about::walks_up`)
    walking_up: Option<(crate::bridge::osi::Pos, Instant)>,
    /// the container opened anew, something being in it still after its Take All, and how many times
    reopened: (String, u32),
    /// the bodies whose window did not come up when opened, each once for every time: opened again before they are left
    unopened: Vec<String>,
    /// when the game was last asked for the party's belongings in a prison's chest
    belongings_asked: Option<Instant>,
    /// the prison's chest walked to now for the party's belongings, and since when
    belongings: Option<(String, Instant)>,
    /// when the party's belongings were left as out of reach
    belongings_left: Option<Instant>,
    /// the loose things lying about picked up, and those yet to
    loose: loose::Loose,
    /// the containers that stood locked when the level's were looked at
    locked: Vec<String>,
    /// the locks being picked
    pub(crate) locks: lock::Locks,
    /// the keys fetched for them
    keys: keys::Keys,
    /// the traps spotted, and their disarming
    pub(crate) traps: traps::Traps,
    /// what is left for a while, and since when: the locked containers somebody could see picked, and whatever an enemy stands by
    deferred: Vec<(String, Instant)>,
    /// the books read
    pub(crate) books: books::Books,
    /// what passed checks have shown
    pub(crate) finds: finds::Finds,
    /// the walk the engine leads somebody on to pick a thing up
    taking: Option<jars::Taking>,
    /// the choices already clicked in the reward window open
    chosen: Vec<i64>,
    /// when a choice was last clicked there
    choosing: Option<Instant>,
}

impl Loot {
    /// Notes the fallen of a fight won, but for what was called up in it: a summon has nothing on it (seven skeletons were gone through one by one, 2026-12-27).
    pub fn fallen(&mut self, bodies: impl IntoIterator<Item = String>) {
        let now = Instant::now();
        // (Whoever stood by what was left for now lies there with them: it is looked at again before the party goes on.)
        self.deferred.clear();
        for body in bodies.into_iter().filter(|body| body.starts_with("S_") || !body.contains("_Summon")) {
            if !self.bodies.iter().any(|(b, _)| *b == body) {
                self.bodies.push((body, now));
            }
        }
    }

    /// Notes that the game was saved: the bodies not looted yet lie there in the save.
    pub fn saved(&mut self) {
        self.kept = self.bodies.iter().map(|(b, _)| b.clone()).collect();
        self.done_kept = self.done.clone();
    }

    /// Notes a body as done with: looted, or left.
    fn done(&mut self, body: &str) {
        self.bodies.retain(|(b, _)| b != body);
        if !self.done.iter().any(|b| b == body) {
            self.done.push(body.to_string());
        }
    }

    /// Notes that the party sets out for `body`: whether it may, or has done so [`SET_OUTS`] times and never got there.
    fn sets_out(&mut self, body: &str) -> bool {
        self.set_out.push(body.to_string());
        self.set_out.iter().filter(|b| *b == body).count() <= SET_OUTS
    }

    /// Whether a walk to a container is under way.
    pub fn foraging(&self) -> bool {
        self.foraging.is_some()
    }

    /// Forgets the bodies that fell after the last save (a game loaded: they are no longer there); those that lay
    /// there when it was made are still to loot.
    pub fn loaded(&mut self) {
        let now = Instant::now();
        self.bodies = self.kept.iter().map(|b| (b.clone(), now)).collect();
        self.done = self.done_kept.clone();
        (self.searched, self.opened, self.took, self.going, self.caches) = (None, None, None, None, None);
        self.keys = keys::Keys::default();
        self.unopened.clear();
        self.set_out.clear();
        // (What was emptied since the save is full again.)
        self.loose = loose::Loose::default();
        self.emptied.clear();
        self.had.clear();
        self.round.clear();
        self.traps = traps::Traps::default();
        self.finds.loaded();
        self.foraging = None;
        self.belongings_asked = None;
        self.belongings = None;
    }
}

/// The party's gold.
pub fn gold(player: &Player, host: &str) -> Result<i64, BridgeError> {
    Ok(player.bridge.query("PartyGetGold", &[json!(host), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(0))
}

/// Whether somebody the party is no match for stands by a container: a living enemy, or anybody two levels above
/// the host (a house's master, who speaks first and fights after), within [`GUARD`] metres of it.
fn guarded(player: &mut Player, host: &str, cache: &str) -> Result<bool, BridgeError> {
    // (Nor ground the party keeps out of for now: a fortress whose guards turn on whoever trespasses.)
    if let (Some(level), Some(at)) = (player.state.level.clone(), player.bridge.position(cache)?) {
        if super::explore::off_limits(player, &level, at) || travel::ladder::left_behind(player, at) {
            return Ok(true);
        }
    }
    let own = player.bridge.level(host)?.unwrap_or(1);
    let party = super::party(player)?;
    let around: Vec<String> = player.bridge.characters_around(cache, GUARD)?.into_iter().filter(|c| !party.iter().any(|m| crate::bridge::osi::same(m, c))).collect();
    let mut asks = Vec::new();
    for c in &around {
        asks.push(json!({ "query": "IsDead", "args": [c, null] }));
        asks.push(json!({ "query": "IsEnemy", "args": [host, c, null] }));
        asks.push(json!({ "query": "GetLevel", "args": [c, null] }));
        asks.push(json!({ "query": "CanMove", "args": [c, null] }));
    }
    let answers = player.bridge.batch(&asks)?;
    for i in 0..around.len() {
        let int = |k: usize, at: usize| answers.get(4 * i + k).and_then(|a| a.pointer(&format!("/args/{at}"))).and_then(Value::as_i64);
        // (An enemy that cannot move guards nothing: the petrified drow about the spectator's ruin, statues the game counts among the
        // living and hostile, kept the chest just dug up there from the party, 2026-12-18.)
        let enemy = int(1, 2) == Some(1) && int(3, 1) != Some(0);
        if int(0, 1) != Some(1) && (enemy || int(2, 1).is_some_and(|level| level >= own + GUARD_LEVELS)) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// How taking all from a container or a body stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Taking {
    /// opened, its window not yet worked: to be asked again
    Underway,
    /// all taken
    Done,
    /// no window came up: nothing a player opens (a powder keg, a body that is scenery)
    Shut,
}

/// Takes all that `what` (a container, or a body when `body`) holds, as a player does: opened by the host standing
/// by it, and emptied with its window's Take All ([`window`] presses it). Where no window comes up in
/// [`CHEST_OPEN_TIME`] ([`BODY_OPEN_TIME`] for a body) it is nothing a player opens, and is left.
fn take_all(player: &mut Player, host: &str, what: &str, body: bool) -> Result<Taking, BridgeError> {
    let since = match &player.story.loot.opened {
        Some((opened, since)) if opened == what => *since,
        _ => {
            player.story.loot.opened = Some((what.to_string(), Instant::now()));
            (player.story.loot.took, player.story.loot.asked_again, player.story.loot.walking_up) = (None, false, None);
            log_debug!(LOG, "opening {what}");
            // (The walk up to it is over here: opened on the run, the window was lost to the rest of the walk one time in three.)
            player.bridge.stand_still(host)?;
            player.travel.walk = None;
            travel::ladder::called_off(player, host);
            if body {
                player.bridge.call("OpenCharacterLootUI", &[json!(host), json!(what), json!(1)])?;
            } else {
                player.bridge.call("Use", &[json!(host), json!(what), json!(1), json!(1), json!("bg3bot_open")])?;
            }
            return Ok(Taking::Underway);
        }
    };
    let taken = player.story.loot.took.is_some_and(|t| t.elapsed() >= TAKEN_TIME);
    let mut how = Taking::Done;
    // (One nobody opened yet is empty until its lid is up, and what was laid in it is rolled then.)
    let walks = !body && !taken && about::walks_up(player, host, since.elapsed())?;
    let rolled = body || since.elapsed() >= CHEST_OPEN_TIME && !walks || !about::sealed(player, what);
    if !taken && !(rolled && player.bridge.is("IsInventoryEmpty", what)?) {
        // (Told once more where the order went unheard, as one in eight does, 2026-12-23. Never one the game is at: a slow lid's window came up as it was told again, and was closed by that, 2026-12-25.)
        let heard = player.state.last_use.as_ref().is_some_and(|(used, at)| *at >= since && crate::bridge::osi::guid(used) == crate::bridge::osi::guid(what));
        // (And one whose lid is up with no window of it: a chest just unlocked with its key was left so, full, 2026-12-27.)
        let ajar = !body && since.elapsed() >= CHEST_OPEN_TIME && player.bridge.is("IsOpened", what)?;
        if !body && !walks && (!heard || ajar) && player.story.loot.took.is_none() && !player.story.loot.asked_again && since.elapsed() >= ASKED_AGAIN {
            player.story.loot.asked_again = true;
            log_debug!(LOG, "{what}: no window yet (open: {}): told to be opened once more", player.bridge.is("IsOpened", what)?);
            player.bridge.call("Use", &[json!(host), json!(what), json!(1), json!(1), json!("bg3bot_open")])?;
            return Ok(Taking::Underway);
        }
        // (Told once more, it is given its time again: the second order shuts a lid that was up, and a jewel box just unlocked was left full within a sixth of a second, 2026-12-29.)
        let longer = ajar || player.story.loot.asked_again;
        if walks || player.story.loot.took.is_some() || since.elapsed() < if body { BODY_OPEN_TIME } else { CHEST_OPEN_TIME * if longer { 2 } else { 1 } } {
            return Ok(Taking::Underway);
        }
        how = Taking::Shut;
    }
    if taken && !body && about::full_still(player, what)? {
        return Ok(Taking::Underway);
    }
    player.story.loot.opened = None;
    player.story.loot.took = None;
    Ok(how)
}

/// Opens the body of `body` for `who`, who stands by it, as a click on it does: what the story keeps dead till then wakes
/// (Ansur's bones), and what is on it is taken. Whether the opening is under way still.
pub(crate) fn open_body(player: &mut Player, who: &str, body: &str) -> Result<bool, BridgeError> {
    Ok(matches!(take_all(player, who, body, true)?, Taking::Underway))
}

/// After how many askings its window's button has not closed it the key is pressed, and after how many the party goes on with it open.
const CLOSES: (u32, u32) = (5, 26);
/// How many askings lie between two presses of the key.
const KEY_EVERY: u32 = 10;

/// Works the game's window of a container or a body opened: its Take All is pressed (the window closes of itself);
/// one that stays open has it pressed once more and is closed. The step, or None when no such window is up.
pub fn window(player: &mut Player, screen: &crate::bridge::ui::Screen) -> Result<Option<Step>, BridgeError> {
    if let Some(step) = super::upkeep::camp::chest_panel(player, screen)? {
        return Ok(Some(step));
    }
    if let Some(step) = super::pocket::window(player, screen)? {
        return Ok(Some(step));
    }
    let Some(shown) = screen.widget(WINDOW.0) else {
        player.story.loot.closes = 0;
        return Ok(None);
    };
    // (Closed neither by its button nor by the key: the party goes on, and its first step closes it.)
    if player.story.loot.closes > CLOSES.1 {
        return Ok(None);
    }
    // (What it holds is on show before it is taken: a player looks at it.)
    if !player.seen(WINDOW.0) {
        return Ok(Some(Step::Waited("a container's window is on show".into())));
    }
    let button = |name: &str| shown.named(name).filter(|b| b.enabled != Some(false));
    // (The camp's chest, opened to have things laid in it, is not emptied.)
    match super::upkeep::camp::window(player)? {
        super::upkeep::camp::Window::Other => {}
        super::upkeep::camp::Window::Held(step) => return Ok(Some(step)),
        super::upkeep::camp::Window::Close => {
            if let Some(close) = button(WINDOW.2) {
                player.bridge.ui_act(&json!({ "click": { "id": close.id } }))?;
            }
            return Ok(Some(Step::Acted("closed the camp's chest".into())));
        }
    }
    if player.story.loot.took.is_none_or(|t| t.elapsed() > OPEN_TIME) {
        // (A parasite goes to whoever's pack the game puts it into, for good: the host takes those out first, see [`jars`].)
        if let Some(step) = jars::before_all(player, button(WINDOW.2).map(|b| b.id))? {
            return Ok(Some(step));
        }
        if let Some(take) = button(WINDOW.1) {
            player.bridge.ui_act(&json!({ "click": { "id": take.id } }))?;
            player.story.loot.took = Some(Instant::now());
            player.story.loot.took_again = false;
            return Ok(Some(Step::Acted("took all from the open container".into())));
        }
    }
    if player.story.loot.took.is_none_or(|t| t.elapsed() > TAKEN_TIME) {
        // (Still open: its Take All once more, then it is closed. The window is on show for a moment only before the first
        // press: one that went unheard while the window opened would leave behind all it holds, and nothing would tell. What
        // cannot be taken stays as it is: of the dead's windows forty-two of ninety-six stayed open so in six hours' play.)
        if player.story.loot.took.is_some() && !std::mem::replace(&mut player.story.loot.took_again, true) {
            if let Some(take) = button(WINDOW.1) {
                player.bridge.ui_act(&json!({ "click": { "id": take.id } }))?;
                return Ok(Some(Step::Acted("took all once more from the container still open".into())));
            }
        }
        if let Some(close) = button(WINDOW.2) {
            player.story.loot.closes += 1;
            // (Its button does nothing now and then: the emptied body of a torturer kept the party standing in Moonrise's prison so, asked to close ten times a
            // second, for good, 2026-12-23: "stuck fix it", the user. The key closes it, as it does a player's.)
            if player.story.loot.closes > CLOSES.0 && player.story.loot.closes <= CLOSES.1 && player.story.loot.closes.is_multiple_of(KEY_EVERY) {
                log_info!(LOG, "the container's window does not close by its button: by the key");
                player.bridge.input(&json!([{ "key": "escape" }]))?;
                return Ok(Some(Step::Acted("closed the container's window by the key".into())));
            }
            player.bridge.ui_act(&json!({ "click": { "id": close.id } }))?;
            return Ok(Some(Step::Acted("closed the container's window".into())));
        }
    }
    Ok(Some(Step::Waited("a container's window is open".into())))
}

/// Takes back what a prison took from the party: jailed, a party is stripped of all it carries, which lies in a chest
/// by the cells from then on. Nothing else is worth doing before that (a party without its weapons and armour loses
/// every fight), so the host walks to the chest and takes all, as a player does. The step, or None when no prison's
/// chest holds anything (or no walk led to it: tried again later).
pub fn belongings(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.story.loot.belongings.is_none() && player.story.loot.belongings_asked.is_some_and(|t| t.elapsed() < BELONGINGS_EVERY) {
        return Ok(None);
    }
    if player.story.loot.belongings_left.is_some_and(|t| t.elapsed() < BELONGINGS_LEFT) {
        return Ok(None);
    }
    player.story.loot.belongings_asked = Some(Instant::now());
    let asks: Vec<Value> = PRISON_CHESTS.iter().flat_map(|c| [json!({ "query": "GetDistanceTo", "args": [host, c, null] }), json!({ "query": "IsInventoryEmpty", "args": [c, null] })]).collect();
    let answers = player.bridge.batch(&asks)?;
    let ok = |k: usize| answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true));
    let full = PRISON_CHESTS.iter().enumerate().find_map(|(i, c)| {
        let d = ok(2 * i).and_then(|a| a.pointer("/args/2")).and_then(Value::as_f64)?;
        (ok(2 * i + 1).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64) == Some(0)).then_some((*c, d))
    });
    let Some((chest, d)) = full else {
        player.story.loot.belongings = None;
        return Ok(None);
    };
    if d <= REACH {
        match take_all(player, host, chest, false)? {
            Taking::Underway => return Ok(Some(Step::Acted("opening the chest with the party's belongings".into()))),
            Taking::Done => {}
            Taking::Shut => {
                // (The one thing not left for want of a window: the party is nothing without its arms.)
                log_info!(LOG, "no window came up for {chest}: the party's belongings are taken without one");
                player.bridge.call("MoveAllLootableItemsTo", &[json!(chest), json!(host), json!(1), json!(1), json!(1), json!(0)])?;
            }
        }
        log_info!(LOG, "took the party's belongings back from {chest}: saving the game (quicksave)");
        player.story.gear.check = true;
        player.story.loot.belongings = None;
        player.save()?;
        return Ok(Some(Step::Acted("took the party's belongings back".into())));
    }
    let since = match &player.story.loot.belongings {
        Some((c, since)) if c == chest => *since,
        _ => {
            log_info!(LOG, "the party's belongings lie in {chest} ({d:.0} m off): walking there before anything else");
            player.story.loot.belongings = Some((chest.to_string(), Instant::now()));
            Instant::now()
        }
    };
    if since.elapsed() > BELONGINGS_PATIENCE || !travel::hop(player, host, chest, "belongings")? {
        log_info!(LOG, "leaving the party's belongings in {chest} ({d:.0} m off) for a while: no way to them");
        player.story.loot.belongings = None;
        player.story.loot.belongings_left = Some(Instant::now());
        return Ok(None);
    }
    Ok(Some(Step::Acted("walking to the party's belongings".into())))
}

/// Whether the host is on a ladder: nothing is picked up or opened from its rungs. (Up the Central Watch Tower the host was told half way to
/// open a barrel at its foot, went back down for it, and the ladder was taken for one that leads nowhere, 2026-12-16.)
fn climbs(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let Some(at) = player.bridge.position(host)? else { return Ok(false) };
    travel::ladder::climbing(player, host, at)
}

/// Sees to what the party lives on, where the objective leaves the host free to (not on a walk past watchers, not alone, nor begun by a deadly space): camp supplies bought when they run short
/// ([`crate::play::trade::errand`]), and what stands about for the taking, in passing and from far afield when the party is at a hunt.
pub fn keep(player: &mut Player, host: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    // (Nor under fire: two chests and a barrel were emptied in the Arcane Tower's hall with its turrets shooting all the while, and a day's rest gone for the wounds, 2026-12-29.)
    let perilous = player.story.loot.foraging.is_none() && super::chart::perilous(player, player.bridge.position(host)?.unwrap_or_default());
    if !o.unseen.is_empty() || player.travel.solo || player.state.hurts() > 0 || perilous {
        return Ok(None);
    }
    if climbs(player, host)? {
        return Ok(None);
    }
    // (Back in the first act's lands for an area alone, the party goes there and back, and picks up nothing by the way.)
    let passing_through = super::walkthrough::progress::revisiting(player, o.level);
    // (At a hunt or exploring, the party goes after what is to be had.)
    // (Not while it walks into an area it is owed: from before the fireworks cellar's door it went back 115 m for a sack of food, 2026-12-17.)
    let visiting = o.goal == Goal::Explore && player.story.explore.visits.under_way();
    let afield = !passing_through && !visiting && matches!(o.goal, Goal::Hunt | Goal::Explore);
    // (A trap spotted close by is made safe before anything else is gone after past it. At the last party nothing is: Karlach went round it for fifty forks and cups, 2026-12-26.)
    if let Some(step) = traps::disarm(player, host, traps::reach(afield, player.story.lead))? {
        return Ok(Some(step));
    }
    // (What is gone after already, a chest just dug up, is emptied before the round of the shops goes on, passing through or not: one was dug up and walked away from, 2026-12-28.)
    let at_it = player.story.loot.foraging.is_some() && !player.trade.under_way();
    if (passing_through || crate::play::trade::between_two(player)) && !at_it || player.state.level.as_deref().is_some_and(|land| land.starts_with("EPI")) {
        return Ok(None);
    }
    // (And with few nights in hand it goes for more whatever it is at, if that can wait.)
    let can_wait = !(o.held || o.stays || o.sleepless || o.guided || o.alone || super::walkthrough::bound_to_a_place(o));
    if !at_it {
        if let Some(step) = crate::play::trade::errand(player, host, afield || super::walkthrough::shops_about(o) || (can_wait && player.trade.larder_low()))? {
            return Ok(Some(step));
        }
    }
    // (A container walked to already is walked on to first.)
    // (While the larder is not full, food is gone after: from far off where the stock is low and the story does not wait on it.)
    let food_reach = food::reach(player, host, afield)?;
    // (A Dark Urge's party with a week's food in hand goes straight on: 63 sacks and bottles in five minutes were most of its walk to the Last Light Inn, 2026-12-23: "character
    // roaming around fix it".)
    if (player.story.lead.urge || player.story.lead.grown_up()) && food_reach <= food::NEAR && !at_it {
        player.story.loot.foraging = None;
        return Ok(None);
    }
    let hungry = food_reach >= food::FAR;
    if player.story.loot.foraging.is_none() {
        if let Some(step) = loose::pick(player, host, if afield { loose::Reach::Afield } else { loose::Reach::Passing }, food_reach, o.goal == Goal::Hunt)? {
            return Ok(Some(step));
        }
    }
    let reach = match o.goal {
        Goal::Hunt => FAR_AFIELD,
        Goal::Explore if afield => ROUND_ABOUT,
        _ if player.story.lead.grown_up() && !at_it => return Ok(None),
        _ => IN_PASSING,
    };
    forage(player, host, reach, hungry)
}

/// Empties the nearest container worth a walk within `reach` metres of the host; the step, or None when there is
/// none.
fn forage(player: &mut Player, host: &str, reach: f64, hungry: bool) -> Result<Option<Step>, BridgeError> {
    // (Not with the host on its way through a hatch or up a ladder it was told to use.)
    if player.story.current().is_some_and(|o| player.story.just_used(o.name, LEAVING.div_f64(player.speed.max(1.0)))) {
        return Ok(None);
    }
    let nearest = nearest_cache(player, host, reach, hungry)?;
    let all = caches(player)?;
    // (The container walked to already is walked to on: the nearest changes with every ladder taken, and a host
    // that turns for it each time goes nowhere.)
    let underway = player.story.loot.foraging.as_ref().map(|(c, _)| c.clone()).filter(|c| !player.story.loot.emptied.contains(c) && all.iter().any(|(n, _)| n == c));
    // (The one being opened is opened on: of two that stand side by side each was the nearer from where the host stood to
    // open the other, and it turned from one to the other for eight minutes, the window of neither up long enough to empty it.)
    let fresh = |(c, since): &(String, Instant)| (since.elapsed() < OPEN_TIME * 2 && !player.story.loot.emptied.contains(c) && all.iter().any(|(n, _)| n == c)).then(|| c.clone());
    let opening = player.story.loot.opened.as_ref().and_then(fresh);
    let Some(cache) = opening.or(underway).or(nearest.map(|(cache, _)| cache)) else {
        return Ok(None);
    };
    let Some(d) = player.bridge.distance(host, &cache)? else {
        // (Not there to walk to: in somebody's pack, or not brought forth yet.)
        player.story.loot.emptied.push(cache);
        return Ok(None);
    };
    if player.story.loot.foraging.as_ref().is_none_or(|(c, _)| *c != cache) && guarded(player, host, &cache)? {
        // (Left for now and not for good: whoever stands there is fought before long, more often than not.)
        log_info!(LOG, "leaving {cache} ({d:.0} m off) for now: somebody stands by it");
        player.story.loot.put_off(&cache);
        return Ok(None);
    }
    let locked = player.story.loot.locked.contains(&cache) && player.bridge.is("IsLocked", &cache)?;
    if locked && player.story.loot.foraging.as_ref().is_none_or(|(c, _)| *c != cache) {
        // (Not walked to for a lock that somebody could see picked, or that is somebody's: asked again in a while.)
        if let Some(why) = keys::let_be(player, &cache)? {
            log_info!(LOG, "leaving {cache} ({d:.0} m off), locked: {why}");
            player.story.loot.put_off(&cache);
            return Ok(None);
        }
    }
    // (Not through a closed door a few metres off: the engine, told to open what lies behind one, puts its user on the far side at once. The
    // walk to it goes by the map, and the door is opened, or its lock picked, on the way.)
    if about::in_reach(player, host, &cache, d)? {
        if locked {
            match lock::pick(player, host, &cache)? {
                lock::Picked::Underway => return Ok(Some(Step::Acted("picking a lock".into()))),
                lock::Picked::No(why) => {
                    log_info!(LOG, "leaving {cache}: its lock stays shut ({why})");
                    player.story.loot.emptied.push(cache);
                    player.story.loot.foraging = None;
                    return Ok(Some(Step::Acted("left a locked container".into())));
                }
                lock::Picked::Open => {}
            }
        }
        match take_all(player, host, &cache, false)? {
            Taking::Underway => return Ok(Some(Step::Acted("opening a container".into()))),
            Taking::Done => {
                log_info!(LOG, "emptied {cache} (the party has {} gold)", gold(player, host)?);
                player.travel.got_something();
                player.story.loot.had.push(cache.clone());
            }
            Taking::Shut => player.story.loot.finds.keeps_shut(&cache),
        }
        player.story.gear.check = true;
        player.story.loot.finds.opened(&cache);
        player.story.loot.emptied.push(cache);
        player.story.loot.foraging = None;
        // (Kept now and then: a fall on the way to the next would take it all back.)
        player.story.loot.unsaved += 1;
        if player.story.loot.unsaved >= KEEP_EVERY && player.saved_at.is_none_or(|t| t.elapsed() >= KEEP_GAP) {
            player.story.loot.unsaved = 0;
            log_info!(LOG, "saving the game (quicksave)");
            player.save()?;
        }
        return Ok(Some(Step::Acted("emptied a container".into())));
    }
    let since = match &player.story.loot.foraging {
        Some((c, since)) if *c == cache => *since,
        _ => {
            let supplies = if hungry { player.story.loot.food.supplies_in(&cache) } else { 0 };
            // (Being opened, and out of reach all at once: the ladder used a moment before has taken the party away from it. The Zhentarim's cellar was climbed back down into for a
            // crate at its foot, 2026-12-28.)
            let taken_away = d > AT_IT.0 * 4.0 && player.story.loot.opened.as_ref().is_some_and(|(c, _)| *c == cache);
            if taken_away || !near_enough(player, host, &cache, supplies, true)? {
                about::turn_from(player, cache, d);
                return Ok(None);
            }
            log_info!(LOG, "walking to {cache} ({d:.0} m off) for what it holds");
            player.story.loot.foraging = Some((cache.clone(), Instant::now()));
            player.story.loot.nearest = None;
            Instant::now()
        }
    };
    // (A hatch or a ladder has set the party down elsewhere since: what lay a few steps off lies a kilometre away, and a crate in a cellar was climbed back down to for it, 2026-12-28.)
    if player.story.loot.nearest.is_some_and(|(best, _)| d > best + ELSEWHERE) {
        log_info!(LOG, "leaving {cache} ({d:.0} m off): the party is elsewhere now");
        player.story.loot.put_off(&cache);
        player.story.loot.foraging = None;
        return Ok(None);
    }
    // (A walk that brings the host no nearer for a while goes nowhere: the map's way is not the ground's.)
    if player.story.loot.nearest.is_none_or(|(best, _)| d < best - GAIN) {
        player.story.loot.nearest = Some((d, Instant::now()));
    }
    let stalled = player.story.loot.nearest.is_some_and(|(_, at)| at.elapsed() > STALLED);
    if stalled || since.elapsed() > CACHE_PATIENCE || !travel::hop(player, host, &cache, "forage")? {
        log_info!(LOG, "leaving {cache} ({d:.0} m off): no quick way to it");
        player.story.loot.emptied.push(cache);
        player.story.loot.foraging = None;
        return Ok(None);
    }
    Ok(Some(Step::Acted("walking to a container".into())))
}

/// Empties `container`, the one thing the objective `name` is after: walked up to, its lock picked, or the container struck open where the rolls do not do it, and all it holds
/// taken out. (Whoever goes alone or unseen picks up nothing by the way, see [`keep`], and what they came for would stay in its chest.)
pub(super) fn empty_out(player: &mut Player, who: &str, container: &'static str, name: &'static str) -> Result<Step, BridgeError> {
    if !travel::walk_up(player, who, container, AT_IT.0, AT_IT.1, name)? {
        return Ok(Step::Acted(format!("{name}: walking up")));
    }
    match lock::pick(player, who, container)? {
        lock::Picked::Underway => return Ok(Step::Waited(format!("{name}: its lock is being picked"))),
        lock::Picked::No(why) => {
            if !lock::batter(player, who, container, name)? {
                log_info!(LOG, "{name}: {container} stays shut ({why})");
                player.story.give_up(name);
            }
            return Ok(Step::Acted(format!("{name}: striking it open")));
        }
        lock::Picked::Open => {}
    }
    if matches!(take_all(player, who, container, false)?, Taking::Underway) {
        return Ok(Step::Acted(format!("{name}: opening it")));
    }
    log_info!(LOG, "{name}: emptied {container}");
    player.story.gear.check = true;
    player.story.loot.emptied.push(container.to_string());
    // (Kept over a restart of the bot, and taken back with an older save: asked of the game, an unopened container is as empty as one emptied.)
    player.story.give_up(name);
    Ok(Step::Acted(format!("{name}: emptied")))
}

/// Looks for the dead lying about the host with something on them still (the fallen of fights the bot no longer
/// knows of), and notes them as bodies to loot. Never one of the party's own company.
fn search(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    let around: Vec<String> =
        player.bridge.characters_around(host, SEARCH_NEAR)?.into_iter().filter(|c| !player.story.loot.done.iter().any(|b| b == c) && !crate::play::party::teammate(player, c)).collect();
    if around.is_empty() {
        return Ok(());
    }
    let height = player.bridge.position(host)?.map_or(0.0, |p| p[1]);
    let asks: Vec<Value> = around
        .iter()
        .flat_map(|c| {
            [
                json!({ "query": "IsDead", "args": [c, null] }),
                json!({ "query": "IsInventoryEmpty", "args": [c, null] }),
                json!({ "query": "IsOnStage", "args": [c, null] }),
                json!({ "query": "GetPosition", "args": [c, null, null, null] }),
            ]
        })
        .collect();
    let answers = player.bridge.batch(&asks)?;
    let int = |k: usize| answers.get(k).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64);
    // (On the host's own floor: see `SAME_FLOOR`.)
    let level = |k: usize| answers.get(k).and_then(|a| a.pointer("/args/2")).and_then(Value::as_f64).is_some_and(|y| (y - height).abs() <= SAME_FLOOR);
    let lying: Vec<String> =
        around.into_iter().enumerate().filter(|(i, _)| int(4 * i) == Some(1) && int(4 * i + 1) == Some(0) && int(4 * i + 2) == Some(1) && level(4 * i + 3)).map(|(_, c)| c).collect();
    // (The dead the party did not fell may be somebody's to mourn: looted only where nobody can see it. The myconids took
    // the emptying of their dead for theft, and the whole colony turned on the party.)
    let mut found = Vec::new();
    player.bridge.characters_around_ahead(&lying, lock::WITNESS)?;
    for body in lying {
        if lock::forbidden(player, &body, &body)?.is_none() {
            found.push(body);
        }
    }
    if !found.is_empty() {
        log_info!(LOG, "{} of the dead lying about have something on them still", found.len());
        player.story.loot.fallen(found);
    }
    Ok(())
}

/// How much farther off a container lies than the walk to it has come, in metres, once a passage has taken the party elsewhere.
const ELSEWHERE: f64 = 100.0;
/// How long after the step's own thing was used nothing is walked to or opened by the way, in the game's time.
const LEAVING: Duration = Duration::from_secs(5);
/// How many times the party sets out for one body before it is left.
const SET_OUTS: usize = 2;
/// How many of the nearest bodies are measured by the walk to them.
const BY_WALK: usize = 4;

/// The body among the nearest of `found` (each with its straight distance) that the shortest walk leads to; the nearest
/// where the map measures no walk.
fn nearest_by_walk(player: &mut Player, host: &str, mut found: Vec<(f64, String)>) -> Result<Option<(f64, String)>, BridgeError> {
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.truncate(BY_WALK);
    if found.len() < 2 {
        return Ok(found.into_iter().next());
    }
    let Some(from) = player.bridge.position(host)? else { return Ok(found.into_iter().next()) };
    let mut best: Option<(f64, (f64, String))> = None;
    for (d, body) in found {
        let walk = match player.bridge.position(&body)? {
            Some(at) => super::chart::walk_length(player, host, from, at)?.unwrap_or(d * 4.0 + 500.0),
            None => d,
        };
        if best.as_ref().is_none_or(|(w, _)| walk < *w) {
            best = Some((walk, (d, body)));
        }
    }
    Ok(best.map(|(_, found)| found))
}

/// Loots the nearest body left by the last fight; the step, or None when there is none worth the walk.
pub fn step(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if climbs(player, host)? {
        return Ok(None);
    }
    if let Some(step) = keys::step(player, host)? {
        return Ok(Some(step));
    }
    player.story.loot.bodies.retain(|(_, since)| since.elapsed() < FRESH);
    if player.story.loot.bodies.is_empty() && player.story.loot.searched.is_none_or(|t| t.elapsed() > SEARCH_EVERY) {
        player.story.loot.searched = Some(Instant::now());
        search(player, host)?;
    }
    if player.story.loot.bodies.is_empty() {
        player.story.loot.going = None;
        return Ok(None);
    }
    // The bodies that are one (dead, with something on it), and how far each is.
    let mut found: Vec<(f64, String)> = Vec::new();
    let near = finds::body_reach(player.story.lead);
    for (body, _) in player.story.loot.bodies.clone() {
        let empty = player.bridge.is("IsInventoryEmpty", &body)?;
        let d = player.bridge.distance(host, &body)?.unwrap_or(f64::MAX);
        if empty {
            if player.story.loot.opened.as_ref().is_some_and(|(o, _)| *o == body) {
                log_info!(LOG, "looted {body} (the party has {} gold)", gold(player, host)?);
                player.story.loot.opened = None;
                player.story.gear.check = true;
                tadpoles::searched(player, &body);
            }
            player.story.loot.done(&body);
            continue;
        }
        // (One the story takes away as it falls is no body: at the doubles of the Self-Same trial's four empty spots windows were waited for, five seconds each, 2026-12-27.)
        if d > near || !player.bridge.is("IsDead", &body)? || !player.bridge.is("IsOnStage", &body)? {
            player.story.loot.bodies.retain(|(b, _)| *b != body);
            continue;
        }
        // (One in the flames is left for later, and not only while the flames are near enough to be seen: a cultist who lay in some on the floor below was walked to, let be, forgotten and walked to again, seven times in two minutes, 2026-12-28. So is one on a floor just left.)
        let at = player.bridge.position(&body)?;
        if player.story.ground.burns_at(at) || at.is_some_and(|at| travel::ladder::left_behind(player, at)) {
            player.story.loot.put_off(&body);
        }
        if !player.story.loot.is_put_off(&body) {
            found.push((d, body));
        }
    }
    // (The one walked to stays the one until it is looted: the nearest changes as the walk goes, and bodies on the platform above and the floor below took turns, up and down the ladder between them.)
    let kept = player.story.loot.going.as_ref().and_then(|(b, _)| found.iter().find(|(_, f)| f == b).cloned());
    let found = if kept.is_none() { jars::unmourned(player, host, found)? } else { found };
    let nearest = match kept {
        Some(kept) => Some(kept),
        None => nearest_by_walk(player, host, found)?,
    };
    let Some((d, body)) = nearest else {
        player.story.loot.going = None;
        return Ok(None);
    };
    if d <= REACH && !travel::behind_a_door(player, host, &body)? {
        match take_all(player, host, &body, true)? {
            Taking::Underway => return Ok(Some(Step::Acted("opening a body".into()))),
            Taking::Done => {
                log_info!(LOG, "looted {body} (the party has {} gold)", gold(player, host)?);
                tadpoles::searched(player, &body);
            }
            // (A window that did not come up may not have been taken (a rest's animation under way): once more. Not one of those the story gives no name, where another of them came to nothing: each of three dead guards kept the party five seconds, 2026-12-29.)
            Taking::Shut if player.story.loot.unopened.iter().filter(|b| **b == body || about::nameless(&body) && about::nameless(b)).count() + 1 < BODY_OPENINGS => {
                player.story.loot.unopened.push(body.clone());
                return Ok(Some(Step::Acted("opening a body once more".into())));
            }
            Taking::Shut => log_info!(LOG, "leaving the body of {body}: nothing is to be taken from it"),
        }
        player.story.gear.check = true;
        player.story.loot.done(&body);
        player.story.loot.going = None;
        return Ok(Some(Step::Acted("looted a body".into())));
    }
    let since = match &player.story.loot.going {
        Some((b, since)) if *b == body => *since,
        _ => {
            if !about::worth_the_way(player, host, &body)? {
                log_info!(LOG, "leaving the body of {body} ({d:.0} m off): only a jump leads to it, and it has little on it");
                player.story.loot.done(&body);
                return Ok(None);
            }
            if !player.story.loot.sets_out(&body) {
                log_info!(LOG, "leaving the body of {body} ({d:.0} m off): set out for {SET_OUTS} times and never come to");
                player.story.loot.done(&body);
                return Ok(None);
            }
            player.story.loot.going = Some((body.clone(), Instant::now()));
            Instant::now()
        }
    };
    if since.elapsed() > PATIENCE || !travel::hop(player, host, &body, "loot")? {
        log_info!(LOG, "leaving the body of {body} ({d:.0} m off): no quick way to it");
        player.story.loot.done(&body);
        player.story.loot.going = None;
        return Ok(None);
    }
    Ok(Some(Step::Acted("walking to a body".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fallen_are_listed_once_and_forgotten_on_a_load() {
        let mut loot = Loot::default();
        loot.fallen(["S_Gnoll_1".to_string(), "S_Gnoll_2".to_string()]);
        loot.fallen(["S_Gnoll_2".to_string()]);
        assert_eq!(loot.bodies.len(), 2);
        loot.loaded();
        assert!(loot.bodies.is_empty() && loot.going.is_none());
    }

    #[test]
    fn a_body_never_come_to_is_not_set_out_for_again_and_again() {
        let mut loot = Loot::default();
        assert!(loot.sets_out("S_Cultist") && loot.sets_out("S_Goblin") && loot.sets_out("S_Cultist"));
        assert!(!loot.sets_out("S_Cultist"), "twice is enough");
        loot.loaded();
        assert!(loot.sets_out("S_Cultist"), "another try at it all");
    }

    #[test]
    fn a_second_look_goes_to_no_chest_emptied_already() {
        let mut loot = Loot { emptied: vec!["S_Chest_Potions".into(), "S_Chest_OutOfReach".into()], had: vec!["S_Chest_Potions".into()], ..Loot::default() };
        loot.look_again();
        assert_eq!(loot.emptied, ["S_Chest_Potions"]);
        loot.loaded();
        assert!(loot.emptied.is_empty() && loot.had.is_empty(), "what was emptied since the save is full again");
    }
}
