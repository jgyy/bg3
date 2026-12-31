//! The camp done by hand, as a player does it: what the party has no use for is carried to the camp's chest and laid in it, and
//! the day is ended at a bed, walked up to and lain down on. (The user, 2026-12-18: "in camp there is a treasure chest that we can
//! dump all our loots there, can at least physically walk to the bed and treasure chest in camp to sleep".)
//!
//! The game's own rules (its story's `GLO_Camp`): a bed of the camp the party is in, used, does what the button that ends the day
//! does (`UseStarted` of a `DB_CampBed`'s bedroll or bed is `PROC_Camp_SwitchNightMode`, as `EndTheDayRequested` is).

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::beds::BEDS;
use super::LOG;
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::travel;
use crate::play::{Player, Step};

/// How far from the host a bed of the camp it stands in lies at most, in metres (the land's other camps are far off).
const IN_CAMP: f64 = 80.0;
/// How near the chest and the bed the host walks, and from how far it uses them at most where no walk leads nearer.
const BY: (f64, f64) = (2.0, 4.0);
/// How long the walk to the chest or to the bed may take before it is done without.
const WALK: Duration = Duration::from_secs(10);
/// How long after lying down on a bed the day is ended as its button ends it instead, where no night's sleep came of the bed.
const BED_AGAIN: Duration = Duration::from_secs(30);
/// How long the chest's window is given to come up once the chest was opened, before the things are laid in it without the window.
const OPENS: Duration = Duration::from_secs(3);
/// How long the chest's window stays on show with the things laid in it before it is closed.
const ON_SHOW: Duration = Duration::from_millis(900);
/// How long after the chest was opened a container's window up in camp is taken for the chest's (and never emptied).
const THE_CHESTS: Duration = Duration::from_secs(30);
/// How long the chest is left once the spare things were laid in it.
const STOWED_FOR: Duration = Duration::from_secs(240);
/// How many unread books are taken out of the chest a night, and how long until it is looked through for more.
const BOOKS: (usize, Duration) = (24, Duration::from_secs(600));

/// How long after a night asked for with the way to camp greyed out none is asked for so again.
const ASKED_UNLIT: Duration = Duration::from_secs(300);

/// Whether no night is to be had where the party stands: the HUD's way to camp is greyed out, and its long rest too, or was asked for so a while ago (what came of it, the party knows). (In the
/// Wyrm's Rock fortress, whose guards had turned on the party, the way to camp alone was: held to be no place for a night, it sent the party up to Gortash without a spell slot, 2026-12-31.)
pub(super) fn shut(player: &Player, screen: &Screen) -> bool {
    let asked = player.story.upkeep.asked_unlit.is_some_and(|t| t.elapsed() < ASKED_UNLIT);
    unlit(screen) && (asked || screen.named("LongRestItem").is_none_or(|n| n.enabled != Some(true)))
}

/// Whether the HUD's way to camp is greyed out.
fn unlit(screen: &Screen) -> bool {
    screen.named("GoToCampItem").is_some_and(|n| n.enabled == Some(false))
}

/// Notes a rest asked for, a `night` or a short one, for [`shut`].
pub(super) fn asked_for_a_night(player: &mut Player, screen: &Screen, night: bool) {
    if night && unlit(screen) {
        log_info!(LOG, "the way to camp is greyed out, and the long rest is not: asked for all the same");
        player.story.upkeep.asked_unlit = Some(Instant::now());
    }
}

/// How far from a host in camp one of the party stands that the camp did not gather, and how far from the host it is still apart once the
/// camp is left, in metres.
const ABSENT: f64 = 150.0;
/// How long one the camp did not gather is remembered as such.
const ABSENT_FOR: Duration = Duration::from_secs(1800);

/// How long one of the party is seen far from a host in camp before anything is done about it, and how long none is seen so for the next
/// to be an occasion of its own. (The camp gathers the party through its loading screen, the host first: the others, read a moment after
/// the host's arrival, stood 1,870 m off by Halsin's portal still, and the host, with what the last occasion had counted, travelled out of
/// the camp alone at once and walked 294 m back to them, 2026-12-20: "dont separate party members".)
const SETTLES: (Duration, Duration) = (Duration::from_secs(10), Duration::from_secs(30));
/// How long going to camp waits for the whole party to be linked to the host before it is gone to all the same.
const LINKED_BY: Duration = Duration::from_secs(15);
/// How long going to camp waits for one of the party who stands where the game allows no travel.
const KEPT_BEHIND: Duration = Duration::from_secs(60);
/// How many times leaving the camp is asked for one not in it before the camp is taken not to let the host out.
const LEAVES: u32 = 2;
/// How near another of the party out of camp one out of camp stands to be with it, in metres.
const WITH: f64 = 30.0;
/// How long those out of camp are given to come together before the host travels out to them by the map all the same, and how often each
/// is told on meanwhile.
const OUTSIDE: (Duration, Duration) = (Duration::from_secs(90), Duration::from_millis(900));
/// How long after the button that leaves the camp the party may still be told to be in it.
const LEAVING: Duration = Duration::from_secs(2);

impl super::Upkeep {
    /// Whether the button that leaves the camp was clicked a moment ago: whoever is in camp still is on the way out of it.
    pub(in crate::play::story) fn on_its_way_out(&self) -> bool {
        self.left_camp.is_some_and(|at| at.elapsed() < LEAVING)
    }
}

/// How many journeys out of camp to whoever was left out of it are asked for within how long, each refused by the map, before a save is loaded instead.
const JOURNEYS: (usize, Duration) = (2, Duration::from_secs(120));
/// Under what name the loads for one left out of camp are counted, and how many are made.
const LEFT_OUT: (&str, u32) = ("one left out of camp", 3);

/// The curses that run on after the fight, each stage of them a harder one that holds whoever has it for a while: the camp gathers nobody it holds.
const RUN_ON: [&str; 3] = ["LOW_FATHERCARRION_GREATERCURSE_1", "LOW_FATHERCARRION_GREATERCURSE_2", "LOW_FATHERCARRION_GREATERCURSE_3"];
/// How long the camp waits for such a curse to have run its course, at the most.
const RUNS_ON: Duration = Duration::from_secs(90);

/// Whether one of the party is under a curse that runs on still: no camp is gone to before it is over. (Mystic Carrion's took hold of Gale in the half second in which the night was asked for:
/// the three others stood in camp, the night begun for him alone outside, and nothing led out again, twice, 2026-12-29.)
pub(super) fn cursed(player: &mut Player) -> Result<bool, BridgeError> {
    let members = crate::play::story::party(player)?;
    let asks: Vec<serde_json::Value> = members.iter().flat_map(|who| RUN_ON.iter().map(move |curse| json!({ "query": "HasActiveStatus", "args": [who, curse, null] }))).collect();
    let on = player.bridge.batch(&asks)?.iter().position(|a| a.pointer("/args/2").and_then(serde_json::Value::as_i64) == Some(1));
    let camp = &mut player.story.upkeep.camp;
    let Some(who) = on.and_then(|at| members.get(at / RUN_ON.len())) else {
        camp.cursed = None;
        return Ok(false);
    };
    if camp.cursed.is_none() {
        log_info!(LOG, "to camp: not before the curse on {who} has run its course");
    }
    Ok(camp.cursed.get_or_insert_with(Instant::now).elapsed() < RUNS_ON)
}

/// Leaves the camp at once where one of the party is not in it with the others: from where the game allows no travel nobody is brought to camp
/// (the colony under Moonrise), and without them the game rests no night and travels nowhere by the map ("cannot fast travel right now"). Out
/// in the world again the one left is walked over to the host ([`travel::gather`]). Where the camp does not let the host out (a journey by the
/// map that the game refused left it in camp and not of it: the button set it down at the camp's entrance each time, and only the others
/// left), those outside are brought together first, each by the map's way of its own, and the host travels out to them by the map. (Three
/// stood in camp, Astarion by the colony's portal: a night was asked for every two seconds for minutes, 2026-12-20, "party are separated fix
/// it", "stuck at cannot fast travel right now".)
pub(in crate::play::story) fn fetch_the_absent(player: &mut Player, screen: &crate::bridge::ui::Screen, host: &str) -> Result<Option<Step>, BridgeError> {
    if !player.state.in_camp(host) || player.state.in_dialog() || player.state.in_combat() || player.state.resting {
        return Ok(None);
    }
    let mut out: Vec<(String, Pos)> = Vec::new();
    for member in crate::play::story::party(player)? {
        let alive = player.bridge.hitpoints(&member)?.is_some_and(|hp| hp > 0);
        if !crate::bridge::osi::same(&member, host) && alive && player.bridge.distance(&member, host)?.is_some_and(|d| d > ABSENT) {
            if let Some(at) = player.bridge.position(&member)? {
                out.push((member, at));
            }
        }
    }
    let Some(absent) = out.first().map(|(who, _)| who.clone()) else {
        (player.story.upkeep.camp.seen, player.story.upkeep.camp.leaves) = (None, (0, None, None));
        return Ok(None);
    };
    let now = Instant::now();
    let upkeep = &mut player.story.upkeep;
    // (Only once it has lasted: whoever the camp is still bringing over is not absent, and what an earlier occasion counted is not this one's.)
    let first = upkeep.camp.seen.filter(|(_, last)| last.elapsed() < SETTLES.1).map(|(first, _)| first);
    if first.is_none() {
        upkeep.camp.leaves = (0, None, None);
    }
    upkeep.camp.seen = Some((first.unwrap_or(now), now));
    if first.is_none_or(|first| first.elapsed() < SETTLES.0) {
        return Ok(None);
    }
    if upkeep.camp.absent.is_none() {
        crate::log_warning!(LOG, "{absent} is not in camp with the others: no night without them, the camp is left to bring them over");
    }
    upkeep.camp.absent = Some((absent.clone(), now));
    (upkeep.long, upkeep.last_rest) = (false, None);
    if upkeep.camp.leaves.0 < LEAVES {
        if upkeep.last_leave.is_some_and(|t| t.elapsed() < super::LEAVE_EVERY) {
            return Ok(Some(Step::Waited(format!("leaving camp for {absent}"))));
        }
        upkeep.last_leave = Some(now);
        upkeep.camp.leaves.0 += 1;
        if !super::click(player, screen, "GoToCampItem")? {
            return Ok(None);
        }
        player.story.upkeep.left_camp = Some(now);
        player.story.talkers.left_camp();
        return Ok(Some(Step::Acted(format!("left camp for {absent}"))));
    }
    // (The one most of the others stand with is come over to: who stands alone has the way of its own to them, the door behind them leading one way.)
    let with = |a: Pos| out.iter().filter(|(_, b)| flat_distance(a, *b) <= WITH).count();
    let Some((anchor, at)) = out.iter().max_by_key(|(_, at)| with(*at)).cloned() else { return Ok(None) };
    let apart: Vec<String> = out.iter().filter(|(_, b)| flat_distance(at, *b) > WITH).map(|(who, _)| who.clone()).collect();
    let since = *upkeep.camp.leaves.1.get_or_insert(now);
    if since == now {
        crate::log_warning!(LOG, "the camp does not let {host} out: {} out of it come together first, then the host travels out to them by the map", out.len());
    }
    if !apart.is_empty() && since.elapsed() < OUTSIDE.0 {
        if upkeep.camp.leaves.2.is_none_or(|t| t.elapsed() >= OUTSIDE.1) {
            upkeep.camp.leaves.2 = Some(now);
            for who in &apart {
                travel::join(player, who, &anchor)?;
            }
        }
        return Ok(Some(Step::Acted(format!("{} of the party out of camp come over to {anchor}", apart.len()))));
    }
    // (To the waypoint the walk from which to them is the shortest: the journey takes along whoever of them is linked to the host.)
    let Some((place, _, _)) = crate::play::story::waypoint::shortest_from(player, host, &[at])? else { return Ok(None) };
    // (The map refuses the journey too, the night half begun: every second it was opened for another, "cannot fast travel" each time, till a save was loaded by hand, 2026-12-29.)
    let tried = &mut player.story.upkeep.camp.journeys;
    tried.retain(|at| at.elapsed() < JOURNEYS.1);
    if tried.len() >= JOURNEYS.0 {
        let loads = player.story.explore.visits.reloads.entry(LEFT_OUT.0.to_string()).or_insert(0);
        if *loads >= LEFT_OUT.1 {
            return Ok(Some(Step::Waited(format!("no journey out of camp to {absent} for a while: the map allows none"))));
        }
        *loads += 1;
        let back = i64::from(*loads) - 1;
        crate::log_warning!(LOG, "neither the camp nor the map lets the party out to {absent}: loading a save from before it ({back} before the newest)");
        player.story.upkeep.camp.journeys.clear();
        player.load_back(back);
        return Ok(Some(Step::Acted("loading a save: one of the party was left out of camp".into())));
    }
    if crate::play::story::waypoint::out_of_camp(player, &place) {
        player.story.upkeep.camp.journeys.push(now);
        return Ok(Some(Step::Acted(format!("fast travel out of camp to {place}, to gather the party"))));
    }
    Ok(Some(Step::Waited(format!("a journey out of camp to {place} is under way or was refused"))))
}

/// Whether the camp may be gone to now: everybody alive of the party is linked to the host, as portraits dragged together are. The camp is a
/// journey by the map as any other, and takes along who is linked to the one who goes and nobody else (_Waypoints.txt,
/// `PROC_WaypointTeleport_TeleportLinkedPlayers`). Whoever is not is linked first, which the engine does from near only: the others are called
/// over meanwhile, and after [`LINKED_BY`] the camp is gone to all the same. (The host had jumped a gap for a body to search, the three others
/// unlinked for the jump, and was sent to camp for Halsin's word a second later: it arrived alone, 2026-12-20: "dont separate party members".)
pub(super) fn linked_for_camp(player: &mut Player) -> Result<bool, BridgeError> {
    let Some(host) = crate::play::story::host(player)? else { return Ok(true) };
    if player.state.in_camp(&host) {
        return Ok(true);
    }
    if cursed(player)? {
        return Ok(false);
    }
    let mut loose = Vec::new();
    for member in crate::play::story::party(player)? {
        if crate::bridge::osi::same(&member, &host) || player.bridge.hitpoints(&member)?.is_none_or(|hp| hp <= 0) || travel::linked(player, &member, &host)? {
            continue;
        }
        player.bridge.call("AttachToPartyGroup", &[json!(member), json!(host)])?;
        loose.push(member);
    }
    // (Nor while one of them stands where the game allows no travel: the camp would be gone to without it, and says nothing of it. It is told over to the host.)
    if loose.is_empty() {
        if let Some(who) = crate::play::story::waypoint::kept_behind(player, &host)? {
            let since = *player.story.upkeep.camp.loose.get_or_insert_with(Instant::now);
            if since.elapsed() < Duration::from_millis(300) {
                log_info!(LOG, "to camp: not before {who} is out of where the game allows no travel");
            }
            if since.elapsed() < KEPT_BEHIND {
                if crate::play::story::waypoint::call_out(player, &host)?.is_none() && who != host {
                    travel::join(player, &who, &host)?;
                }
                return Ok(false);
            }
        }
    }
    let camp = &mut player.story.upkeep.camp;
    let Some(first) = loose.first() else {
        camp.loose = None;
        return Ok(true);
    };
    let since = *camp.loose.get_or_insert_with(Instant::now);
    if since.elapsed() < LINKED_BY {
        if since.elapsed() < Duration::from_millis(300) {
            log_info!(LOG, "to camp: not before {first} and {} more are linked to the host (the camp takes along only who is)", loose.len() - 1);
        }
        return Ok(false);
    }
    crate::log_warning!(LOG, "to camp: {first} and {} more are not linked to the host after {} s: gone to all the same", loose.len() - 1, LINKED_BY.as_secs());
    camp.loose = None;
    Ok(true)
}

/// Whether `member` is one the camp did not gather of late: no camp is gone to for it.
pub(in crate::play::story) fn left_out(player: &Player, member: &str) -> bool {
    player.story.upkeep.camp.absent.as_ref().is_some_and(|(who, at)| who == member && at.elapsed() < ABSENT_FOR)
}

/// Whether no night is to be asked for now: the one the camp did not gather is still far from the host (the game would begin none, and the
/// three it does gather would stand in camp again).
pub(super) fn holds_the_night(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let Some((who, _)) = player.story.upkeep.camp.absent.clone().filter(|(_, at)| at.elapsed() < ABSENT_FOR) else { return Ok(false) };
    if player.bridge.distance(&who, host)?.is_none_or(|d| d <= ABSENT) || !player.bridge.in_party(&who)? {
        player.story.upkeep.camp.absent = None;
        return Ok(false);
    }
    Ok(true)
}

/// What the camp's round remembers.
#[derive(Debug, Clone, Default)]
pub(super) struct Camp {
    /// who of the party the camp did not gather, and when that was last seen
    absent: Option<(String, Instant)>,
    /// since when one of the party is seen far from a host in camp, and when it last was
    seen: Option<(Instant, Instant)>,
    /// when the journeys out of camp to one left out of it were asked for
    journeys: Vec<Instant>,
    /// since when going to camp waits for a curse on one of the party to run its course
    cursed: Option<Instant>,
    /// since when going to camp waits for one of the party not linked to the host
    loose: Option<Instant>,
    /// how often leaving the camp was asked for one not in it, since when those out of it are brought together, and when they were last told on
    leaves: (u32, Option<Instant>, Option<Instant>),
    /// since when the host walks to the chest
    to_chest: Option<Instant>,
    /// when the chest was opened by the host standing by it (its window comes up)
    opened: Option<Instant>,
    /// when the spare things were laid in the open chest
    laid: Option<Instant>,
    /// when the spare things were last laid in it
    stowed: Option<Instant>,
    /// the bed walked to, and since when
    to_bed: Option<(String, Instant)>,
    /// when the host last lay down on a bed
    lain: Option<Instant>,
    /// the game of fetch with Scratch's ball (the achievement "Fetch Quest")
    fetch: Fetch,
    /// when unread books were last taken out of the chest
    books: Option<Instant>,
    /// when the chest's panel was last asked to close, and whether by the escape key
    closing: Option<(Instant, bool)>,
}

/// The books in `chest` the party has not read, a night's batch of them: they are read on the way (`loot::books`) and laid back in at the next
/// night's stowing. (The achievement "Bookworm": the game counts the distinct books read in its save, and a save loaded forgets those read after it
/// was made; the books laid in the chest were never read again: 180 different ones lay there unread, the bot's count at one, Steam's at 78 of the
/// 100, 2026-12-21.) None where the achievement is had, or the chest was looked through a moment ago.
fn unread(player: &mut Player, chest: &str) -> Result<Vec<String>, BridgeError> {
    if player.story.upkeep.camp.books.is_some_and(|at| at.elapsed() < BOOKS.1) || player.steam.had("Bookworm") {
        return Ok(Vec::new());
    }
    let read = &player.story.loot.books.read;
    let unread = |item: &String| crate::play::story::loot::books::readable(item) && !read.contains(crate::bridge::osi::guid(item));
    Ok(player.bridge.inventory(chest)?.into_iter().filter(unread).take(BOOKS.0).collect())
}

/// Does what the chest was opened for: the things the party has no use for are laid in it, and its unread books taken out, shared among the party's
/// packs. What was done, for the log.
fn fill(player: &mut Player, chest: &str) -> Result<String, BridgeError> {
    let laid = crate::play::pack::stow(player, chest)?;
    let (unread, party) = (unread(player, chest)?, crate::play::story::party(player)?);
    if !party.is_empty() {
        for (n, item) in unread.iter().enumerate() {
            player.bridge.call("ToInventory", &[json!(item), json!(party[n % party.len()]), json!(1), json!(0), json!(0)])?;
        }
    }
    player.story.upkeep.camp.books = Some(Instant::now());
    let sold = match player.story.host().map(str::to_string) {
        Some(host) => crate::play::pack::to_market(player, &host, chest)?,
        None => 0,
    };
    Ok(format!("lays {laid} things the party has no use for in the camp's chest and takes {} unread books and {sold} things to sell out of it", unread.len()))
}

/// A game of fetch with Scratch's ball: how many throws were made, by whom and since when, whether the ball has left the packs since, and
/// whether the dog brought it back.
#[derive(Debug, Clone, Default)]
struct Fetch {
    /// the throws made
    throws: u32,
    /// who threw the last, and when
    thrown: Option<(String, Instant)>,
    /// whether the ball was seen out of every pack since the last throw
    out: bool,
    /// whether the dog brought the ball back to a pack
    done: bool,
}

/// The share of its hit points under which a member makes a night's rest worth the camp's supplies, and the share of their spell slots
/// under which the casters do (together, and one of them alone).
const MENDS: (f64, f64, f64) = (0.8, 0.6, 0.3);

/// How many camp supplies are so many that a night is slept whole for any spell slot spent: eight nights of them.
const PLENTY: i64 = 320;

/// Whether a night slept now mends something the party lacks: somebody's hit points, the casters' spell slots, or what the objective
/// pursued has spent and called a rest for. Where it does not, the night is slept as a partial rest, with none of the camp's supplies.
pub(super) fn needs_mending(player: &mut Player) -> Result<bool, BridgeError> {
    if player.story.upkeep.whole || player.story.upkeep.resting_for.is_some() {
        return Ok(true);
    }
    let (mut left, mut full) = (0.0, 0.0);
    for member in crate::play::story::party(player)? {
        if let (Some(hp), Some(max)) = (player.bridge.hitpoints(&member)?, player.bridge.max_hitpoints(&member)?) {
            if max > 0 && (hp as f64) < MENDS.0 * max as f64 {
                return Ok(true);
            }
        }
        if super::casts(&member) {
            let (has, rested) = crate::play::combat::budget::slots(player, &member)?;
            if rested > 0.0 && has < MENDS.2 * rested {
                return Ok(true);
            }
            (left, full) = (left + has, full + rested);
        }
    }
    // (With the larder full whatever is spent is worth a whole night: the party lay down before the githyanki's ambush with 603 supplies and 19 of its 31 slots, and got up with the same 19,
    // 2026-12-29.)
    let enough = if left < full && crate::play::trade::supplies(player)? >= PLENTY { 1.0 } else { super::nights::fresh(player, MENDS.1)? };
    let mends = full > 0.0 && left < enough * full;
    if !mends {
        log_info!(LOG, "the night mends nothing the party lacks ({left:.0} of {full:.0} spell slots left, nobody hurt): a partial rest, the camp's supplies kept");
    }
    Ok(mends)
}

impl Camp {
    /// Whether the host is on its way to the chest or to a bed, or has the chest open.
    pub(super) fn under_way(&self) -> bool {
        self.to_chest.is_some() || self.to_bed.is_some() || self.fetch.thrown.is_some() || self.opened.is_some_and(|at| at.elapsed() < OPENS + ON_SHOW)
    }
}

/// In camp, has the host carry what the party has no use for to the camp's chest, open it as a player does (its window comes up,
/// see [`window`]) and lay the things in: the step, or None when there is nothing to lay in it, the chest is not known yet (nothing
/// was ever sent to it), or it was seen to a moment ago. (The user, 2026-12-18: "for the camp treasure chest at least open the menu
/// ui".)
pub(super) fn stow(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.story.upkeep.camp.stowed.is_some_and(|at| at.elapsed() < STOWED_FOR) {
        return Ok(None);
    }
    let Some(chest) = player.pack.chest.clone() else { return Ok(None) };
    if let Some(opened) = player.story.upkeep.camp.opened.filter(|at| at.elapsed() < THE_CHESTS) {
        // (Its window is seen to as the game's windows are, see [`window`]; where none came up, the things are laid in all the same. It is told to open
        // once only: told a second time a second later it was shut again, a quarter of a second after the game had it open, 2026-12-22.)
        if opened.elapsed() < OPENS || player.story.upkeep.camp.laid.is_some() {
            return Ok(Some(Step::Waited("the camp's chest is open".into())));
        }
        let (did, screen) = (fill(player, &chest)?, crate::bridge::ui::Screen::new(player.bridge.ui()?));
        log_info!(LOG, "{host} {did}, standing by it (its window did not come up: {} are up)", screen.widgets().join(", "));
        (player.story.upkeep.camp.to_chest, player.story.upkeep.camp.stowed) = (None, Some(Instant::now()));
        return Ok(Some(Step::Acted("laid the spare things in the camp's chest".into())));
    }
    if !crate::play::pack::has_spare(player)? && unread(player, &chest)?.is_empty() {
        player.story.upkeep.camp.stowed = Some(Instant::now());
        return Ok(None);
    }
    // (Another camp's, no walk leads to it: ten seconds were stood at every night in the goblins' temple, the chest 221 m off in the camp of before, 2026-12-26.)
    if player.bridge.distance(host, &chest)?.is_none_or(|d| d > IN_CAMP) {
        (player.story.upkeep.camp.to_chest, player.story.upkeep.camp.stowed) = (None, Some(Instant::now()));
        return Ok(None);
    }
    let since = *player.story.upkeep.camp.to_chest.get_or_insert_with(Instant::now);
    if since.elapsed() < WALK && !travel::walk_up(player, host, &chest, BY.0, BY.1, "the camp's chest")? {
        return Ok(Some(Step::Acted("walking up to the camp's chest".into())));
    }
    // (Not this camp's: each camp has a chest of its own, and the one known stood 1,188 m off in the camp of the road to the city, where it was
    // "opened" from afar all the same, 2026-12-20. The things go by the packs' own way to it then, see `pack::tidy`.)
    if player.bridge.distance(host, &chest)?.is_none_or(|d| d > BY.1 + 2.0) {
        (player.story.upkeep.camp.to_chest, player.story.upkeep.camp.stowed) = (None, Some(Instant::now()));
        return Ok(None);
    }
    log_info!(LOG, "{host} opens the camp's chest to lay in it what the party has no use for");
    // (Standing, and as the looting opens a chest: opened on the run or as a thing merely used, no window came up at all, night after night,
    // 2026-12-20; what does come up is closed again by `loot::window`, the user's "in camp the treasure when not in use close the ui".)
    player.bridge.stand_still(host)?;
    player.travel.walk = None;
    player.bridge.climb(host, &chest, "bg3bot_chest")?;
    let camp = &mut player.story.upkeep.camp;
    (camp.opened, camp.laid, camp.closing) = (Some(Instant::now()), None, None);
    Ok(Some(Step::Acted("opened the camp's chest".into())))
}

/// At the camp's chest already, in the evening, dresses and arms the party out of it: the step, or None where the host is not by it or all have the best there is for them. (Seen to once the
/// party was up again, it was a second walk to the chest every morning, 20 to 40 m, and four to eight seconds of it, 2026-12-30.)
pub(super) fn dress(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if !super::super::gear::by_the_chest(player, host)? {
        return Ok(None);
    }
    let step = super::super::gear::in_camp(player, host)?;
    if step.is_some() {
        // (Gone on with at the next look, not at the pace of the night's talks.)
        player.story.upkeep.last_night = None;
    }
    Ok(step)
}

/// The template of Scratch's ball (the story's own is `S_FOR_Courier_Ball`).
const BALL: &str = "LOOT_Toy_Ball_Small_530fd43f-4587-47ec-868d-e9120d6610f8";
/// How many throws are made at most for the game of fetch.
const THROWS: u32 = 2;
/// How long the dog is given to bring a ball thrown back before it is thrown again.
const FETCHING: Duration = Duration::from_secs(20);
/// How far from the host the dog is looked for, in metres: in the camp it stands in.
const DOG_NEAR: f64 = 60.0;
/// How long after a throw the ball is looked for in the packs again (it is in flight for a moment).
const IN_FLIGHT: Duration = Duration::from_secs(3);

/// In camp, plays fetch with Scratch, as a player does: whoever carries his ball throws it at the camp's chest, and the dog (the story's
/// `PROC_FOR_CourierDog_StartFetching` is begun by the throw) brings it back (the achievement "Fetch Quest": "play fetch with Scratch"; the user,
/// 2026-12-21: "help focus on getting next steam achievements"). The throw is the game's own `Throw_Throw`, ordered as its scripts order it
/// (the thrower, the spell, where it lands, what is thrown). The step, or None when the game is done or given up, the ball is nowhere, or the dog
/// is not in this camp.
pub(super) fn fetch(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    // (Not once Steam has the achievement: the bot, started again, threw the ball four times for two minutes of the camp's night when it was had
    // already, 2026-12-21.)
    // (Nor once the story itself told that the dog brought it back: it runs to the ball and back in four seconds at the game's highest speed, the ball in the pack again before it was
    // looked for there, and the four throws were made again: "now its just throwing balls fix it", the user, 2026-12-24.)
    if player.steam.done_here("Fetch Quest") && player.story.upkeep.camp.fetch.thrown.take().is_some() {
        player.story.upkeep.camp.fetch.done = true;
        log_info!(LOG, "Scratch brought the ball back: the game of fetch is played (the achievement \"Fetch Quest\")");
    }
    if player.story.upkeep.camp.fetch.done || player.story.upkeep.camp.fetch.throws >= THROWS && player.story.upkeep.camp.fetch.thrown.is_none() || player.steam.had("Fetch Quest") {
        return Ok(None);
    }
    let party = crate::play::story::party(player)?;
    let asked: Vec<(&str, &str)> = party.iter().map(|m| (BALL, m.as_str())).collect();
    let carried = player.bridge.items_in_inventories(&asked)?;
    let held = party.iter().zip(carried).find_map(|(who, item)| item.map(|item| (who.clone(), item)));
    if let Some((by, at)) = player.story.upkeep.camp.fetch.thrown.clone() {
        let throw = &mut player.story.upkeep.camp.fetch;
        if at.elapsed() < IN_FLIGHT {
            return Ok(Some(Step::Waited("the ball is in the air".into())));
        }
        if held.is_none() {
            throw.out = true;
        }
        if held.is_some() && throw.out {
            throw.done = true;
            throw.thrown = None;
            log_info!(LOG, "Scratch brought the ball back to {by}: the game of fetch is played (the achievement \"Fetch Quest\")");
            return Ok(None);
        }
        if at.elapsed() < FETCHING {
            return Ok(Some(Step::Waited("Scratch is fetching the ball".into())));
        }
        log_info!(
            LOG,
            "Scratch did not bring the ball back in {} s: {}",
            FETCHING.as_secs(),
            if held.is_some() && throw.throws < THROWS {
                "thrown again"
            } else if held.is_some() {
                "enough of it"
            } else {
                "it lies out of the packs: no more throws"
            }
        );
        throw.thrown = None;
        throw.out = false;
        if held.is_none() || throw.throws >= THROWS {
            throw.throws = THROWS;
            return Ok(None);
        }
    }
    let Some((thrower, ball)) = held else { return Ok(None) };
    let Some(chest) = player.pack.chest.clone() else { return Ok(None) };
    if player.bridge.is("IsDead", crate::play::story::walkthrough::SCRATCH)? || player.bridge.distance(host, crate::play::story::walkthrough::SCRATCH)?.is_none_or(|d| d > DOG_NEAR) {
        return Ok(None);
    }
    if player.bridge.distance(host, &chest)?.is_none_or(|d| d > IN_CAMP) {
        return Ok(None);
    }
    log_info!(LOG, "{thrower} throws Scratch's ball at the camp's chest ({chest}) for the dog to fetch");
    player.bridge.call("UseSpell", &[json!(thrower), json!("Throw_Throw"), json!(chest), json!(ball), json!(0)])?;
    let throw = &mut player.story.upkeep.camp.fetch;
    throw.throws += 1;
    throw.thrown = Some((thrower, Instant::now()));
    throw.out = false;
    Ok(Some(Step::Acted("threw Scratch's ball".into())))
}

/// What is to be done with a container's window that is up.
pub(crate) enum Window {
    /// it is not the camp's chest's: emptied as any container's is
    Other,
    /// the camp's chest's, on show still
    Held(Step),
    /// the camp's chest's, with the things laid in it and seen: to be closed
    Close,
}

/// A container's window is up and was on show for a moment: where the host opened the camp's chest a moment ago, it is the chest's,
/// and nothing is taken out of it: the things the party has no use for are laid in it, the window is left on show with them, and
/// is closed.
pub(crate) fn window(player: &mut Player) -> Result<Window, BridgeError> {
    if player.story.upkeep.camp.opened.is_none_or(|at| at.elapsed() >= THE_CHESTS) {
        // (A container's window up in camp that the looting did not open is the chest's all the same, come up late or left up: it is
        // closed, and never emptied into the host's pack.)
        let in_camp = player.story.host().is_some_and(|host| player.state.in_camp(host));
        return Ok(if in_camp && player.story.loot.opened.is_none() { Window::Close } else { Window::Other });
    }
    let Some(laid) = player.story.upkeep.camp.laid else {
        let (Some(chest), Some(host)) = (player.pack.chest.clone(), player.story.host().map(str::to_string)) else { return Ok(Window::Close) };
        // (Laid in already, where the window was slow to come up.)
        if player.story.upkeep.camp.stowed.is_none_or(|at| at.elapsed() >= THE_CHESTS) {
            let (after, did) = (player.story.upkeep.camp.opened.map_or(0.0, |at| at.elapsed().as_secs_f64()), fill(player, &chest)?);
            log_info!(LOG, "{host} {did}, its window open {after:.1} s after it was told to");
        }
        player.story.upkeep.camp.laid = Some(Instant::now());
        return Ok(Window::Held(Step::Acted("laid the spare things in the open chest".into())));
    };
    if laid.elapsed() < ON_SHOW {
        return Ok(Window::Held(Step::Waited("the camp's chest is on show".into())));
    }
    (player.story.upkeep.camp.to_chest, player.story.upkeep.camp.stowed) = (None, Some(Instant::now()));
    Ok(Window::Close)
}

/// The panel the camp's chest opens in, the camp's companions and its chests (`Pages/CompanionsPanel.xaml`, its `TravellerChestPage`), not a
/// container's own window: up a twentieth of a second after the order (measured 2026-12-22). (The bot looked for `ContainerInventory`, which is a state
/// of the game's UI and no window's name: the panel stayed up until the party left camp, 2026-12-18: "in camp when character open the treasure chest
/// the window dont close at all until out of camp".)
pub(crate) const CHEST_PANEL: &str = "CompanionsPanel";
/// The HUD's button that opens and closes that panel (`Pages/PlayerPortraits.xaml`), the chest with it. (The panel's own close button has no name.)
const CHEST_TOGGLE: &str = "ToggleCampCompanionButton";
/// How long a close of the chest's panel is given before it is asked again (by the escape key, from the second time).
const CHEST_CLOSES: Duration = Duration::from_millis(1500);

/// Works the camp chest's panel, where it is up: what the chest was opened for is done while it is on show (see [`window`]), then it is closed, by the
/// HUD's button for it, else the escape key. (Wherever the party is taken to be: the camp the minimap alone told of was none to the events, and the panel
/// was not seen to, 2026-12-22: "in camp once open menu for the storage chest once done close the window".)
pub(crate) fn chest_panel(player: &mut Player, screen: &crate::bridge::ui::Screen) -> Result<Option<Step>, BridgeError> {
    if !screen.has_widget(CHEST_PANEL) {
        player.story.upkeep.camp.closing = None;
        return Ok(None);
    }
    if let Window::Held(step) = window(player)? {
        return Ok(Some(step));
    }
    let closing = player.story.upkeep.camp.closing;
    if closing.is_some_and(|(at, _)| at.elapsed() < CHEST_CLOSES) {
        return Ok(Some(Step::Waited("the camp chest's panel closes".into())));
    }
    let by_key = match screen.button(CHEST_TOGGLE).map(|n| n.id).filter(|_| closing.is_none()) {
        Some(id) => {
            player.bridge.ui_act(&json!({ "click": { "id": id } }))?;
            false
        }
        None => {
            player.bridge.input(&json!([{ "key": "escape" }]))?;
            true
        }
    };
    log_info!(LOG, "closing the camp chest's panel{}", if by_key { " with the escape key" } else { "" });
    player.story.upkeep.camp.closing = Some((Instant::now(), by_key));
    Ok(Some(Step::Acted("closed the camp chest's panel".into())))
}

/// The bed of the camp the party is in that lies nearest `from`, of those on the stage (a bedroll by day, a bed by night).
fn bed(player: &mut Player, from: Pos) -> Result<Option<String>, BridgeError> {
    let asks: Vec<Value> = BEDS.iter().flat_map(|b| [json!({ "query": "GetPosition", "args": [b, null, null, null] }), json!({ "query": "IsOnStage", "args": [b, null] })]).collect();
    let answers = player.bridge.batch(&asks)?;
    let at = |k: usize| -> Option<Pos> {
        let a = answers.get(k)?.get("args")?.as_array()?;
        Some([a.get(1)?.as_f64()?, a.get(2)?.as_f64()?, a.get(3)?.as_f64()?])
    };
    let staged = |k: usize| answers.get(k).and_then(|a| a.pointer("/args/1")).and_then(Value::as_i64) == Some(1);
    Ok(nearest(BEDS.iter().enumerate().filter(|(i, _)| staged(2 * i + 1)).filter_map(|(i, b)| at(2 * i).map(|p| (*b, p))), from).map(str::to_string))
}

/// The nearest to `from` of the `beds` (each with where it lies) within [`IN_CAMP`].
fn nearest<'a>(beds: impl Iterator<Item = (&'a str, Pos)>, from: Pos) -> Option<&'a str> {
    beds.map(|(b, p)| (flat_distance(p, from), b)).filter(|(d, _)| *d <= IN_CAMP).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, b)| b)
}

/// Has the host walk up to a bed of the camp to end the day at: the step while it walks, None once it stands by one, or where the
/// camp has none to walk to (the day is then ended as its button ends it).
pub(super) fn to_bed(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if player.story.upkeep.camp.lain.is_some_and(|at| at.elapsed() < BED_AGAIN) {
        return Ok(None);
    }
    let Some(from) = player.bridge.position(host)? else { return Ok(None) };
    let going = match player.story.upkeep.camp.to_bed.clone() {
        Some(going) => going,
        None => {
            let Some(found) = bed(player, from)? else { return Ok(None) };
            log_info!(LOG, "the camp's night: {host} goes to bed at {found}");
            let going = (found, Instant::now());
            player.story.upkeep.camp.to_bed = Some(going.clone());
            going
        }
    };
    if going.1.elapsed() < WALK && !travel::walk_up(player, host, &going.0, BY.0, BY.1, "the camp's bed")? {
        return Ok(Some(Step::Acted("walking up to the bed".into())));
    }
    Ok(None)
}

/// Ends the day: by lying down on the bed the host walked up to, where it stands by it, else as the camp's button does.
pub(super) fn lie_down(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    let bed = player.story.upkeep.camp.to_bed.take().map(|(bed, _)| bed);
    if let Some(bed) = bed {
        if player.bridge.distance(host, &bed)?.is_some_and(|d| d <= BY.1) {
            log_info!(LOG, "the camp's night: {host} lies down on {bed}");
            player.bridge.use_item(host, &bed, "bg3bot_bed")?;
            player.story.upkeep.camp.lain = Some(Instant::now());
            return Ok(());
        }
    }
    player.bridge.raise("EndTheDayRequested", &[json!(host)])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bed_gone_to_is_the_nearest_of_the_camp_the_party_is_in() {
        let beds = [("far", [-644.0, 0.0, -188.0]), ("near", [-830.0, 0.0, -70.0]), ("nearer", [-828.0, 0.0, -74.0])];
        assert_eq!(nearest(beds.iter().copied(), [-827.0, 0.0, -75.0]), Some("nearer"));
        assert_eq!(nearest(beds.iter().copied(), [0.0, 0.0, 0.0]), None);
    }

    #[test]
    fn every_bed_of_the_table_is_listed_once_with_its_guid() {
        for (i, bed) in BEDS.iter().enumerate() {
            assert!(bed.rsplit_once('_').is_some_and(|(_, guid)| guid.len() == 36), "{bed}");
            assert!(!BEDS[..i].contains(bed), "{bed} twice");
        }
    }
}
