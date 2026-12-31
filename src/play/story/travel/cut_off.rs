//! A walk cut off from its target: hop after hop found no way on, the map's way ending far short (a platform's lever on a
//! floor no way here leads up to). Where no waypoint leads on, the ways tried (ledges that did not take the walker, spots
//! kept clear of) are forgotten and the ground looked at afresh. And where a gate fell between the host and the others, what opens it
//! may stand on their side: whoever is nearest goes to it.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::json;

use super::{join, look_again, strays, walk_to, LOG, RECALL_LEAST};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::dialog::checks::{best_roller, modifier, Ability, Check};
use crate::play::story::walkthrough::Objective;
use crate::play::{story, Player, Step};

/// How many hops in a row with no way on, far short of the target, make it cut off from here.
const STRANDED: u32 = 3;

/// How long after the ways tried were forgotten for being cut off they are forgotten again.
const FORGET_EVERY: Duration = Duration::from_secs(30);

/// Forgets the ways tried when `name`'s walk is cut off and no waypoint leads on (ledges that did not take the walker, spots
/// kept clear of, may be all that shuts it in); whether they were forgotten now.
fn forget_when_cut_off(player: &mut Player, name: &str) -> bool {
    if !stranded(player, name) || player.travel.forgot.is_some_and(|t| t.elapsed() < FORGET_EVERY) {
        return false;
    }
    player.travel.forget_ways();
    player.travel.forgot = Some(Instant::now());
    // (How long the host has been held about one spot: the same series of forgetting while it moves no farther.)
    let here = player.story.host().and_then(|host| player.bridge.position(host).ok().flatten());
    player.travel.forgets = match (player.travel.forgets, here) {
        ((n, Some(at)), Some(here)) if flat_distance(at, here) < HELD => (n + 1, Some(at)),
        (_, here) => (1, here),
    };
    true
}

/// How many times in a row the ways are forgotten, the host held about one spot, before it is taken to be trapped.
const TRAPPED_AFTER: u32 = 4;
/// How many times in a row they are forgotten before the walls learnt hereabouts are doubted too.
const DOUBTED_AFTER: u32 = 2;
/// How far from the host such walls lie at most, in metres.
const DOUBTED: f64 = 120.0;
/// How far the host may move in that time and still be held about one spot, in metres.
const HELD: f64 = 25.0;

/// Whether the host is trapped: the ways tried forgotten over and over, and it still stands about one spot.
fn trapped(player: &Player) -> bool {
    player.travel.forgets.0 >= TRAPPED_AFTER
}

/// Where the walk for `o` is cut off and no waypoint leads on, has the ways tried forgotten and the ground looked at afresh, not stood by
/// for minutes first; the step, where that has come to nothing over and over: an older save is taken up. (An objective that is not to
/// be left by the map had none of this: the party stood for four minutes in the Foundry's control centre, 2026-12-17.)
pub fn look_afresh(player: &mut Player, o: &Objective) -> Option<Step> {
    if o.level == story::interlude::INTERLUDE || !forget_when_cut_off(player, o.name) {
        return None;
    }
    log_info!(super::LOG, "{}: no way on from here, and no waypoint to go by: the ways tried are forgotten", o.name);
    player.travel.chart.let_all_go(o.optional);
    // (Nor are the walls learnt hereabouts believed for ever: a line kept for one may be all that shuts the party in, and no save loaded opens it.)
    if player.travel.forgets.0 == DOUBTED_AFTER {
        if let Some(here) = player.travel.forgets.1 {
            super::leaps::doubt_walls(player, here, DOUBTED);
        }
    }
    // (A side matter no way leads to is left, and is no trap.)
    if o.optional || !trapped(player) {
        return None;
    }
    reset_trapped(player);
    Some(player.take_back_a_trap(o.name))
}

/// Who was last refused a walk for a closed door in its way, from where to where, and when.
static REFUSED: Mutex<Option<(String, Pos, Pos, Instant)>> = Mutex::new(None);
/// How long ago a refusal may be to be the reason a hop just now came to nothing.
const JUST_NOW: Duration = Duration::from_millis(1500);

/// Notes that `who` was refused the walk from `from` to `to` for a closed door.
pub(super) fn refused(who: &str, from: Pos, to: Pos) {
    *REFUSED.lock().unwrap_or_else(PoisonError::into_inner) = Some((who.to_string(), from, to, Instant::now()));
}

/// Opens the closed door `who` was refused a walk for just now; whether it is being opened, or walked up to. (The map took the way through it for a free one, and nobody laid a hand on
/// it: in the ancient lair under Carrion's house two side matters were given up in ten seconds, a list the tribunal's trail begins with among them, with the workshop's door shut before
/// the party's noses, 2026-12-24.)
pub(super) fn door_opened(player: &mut Player, who: &str) -> Result<bool, BridgeError> {
    let last = REFUSED.lock().unwrap_or_else(PoisonError::into_inner).take();
    match last {
        Some((walker, from, to, at)) if same(&walker, who) && at.elapsed() < JUST_NOW => story::chart::open_in_the_way(player, who, from, to),
        _ => Ok(false),
    }
}

/// Whether the walk for `name` is cut off from where the walker stands: hop after hop found no way on, the map's way
/// ending far short of the target (a platform's lever on a floor no way here leads up to).
pub fn stranded(player: &Player, name: &str) -> bool {
    player.travel.purpose == name && player.travel.stranded >= STRANDED
}

/// Whether the walk under way is cut off, whatever it is for (see [`stranded`]).
pub fn stranded_now(player: &Player) -> bool {
    player.travel.stranded >= STRANDED
}

/// Where the walk for `name` is cut off by what may be the fires of the fight just won: the step, the ways found anew as they burn out, and nothing given up or gone round by the map for them.
pub fn burns_out(player: &mut Player, name: &str) -> Option<Step> {
    if !stranded(player, name) || !player.story.lava.doubted() {
        return None;
    }
    log_info!(super::LOG, "{name}: no way on yet, with the fight's fires still burning: looked at afresh");
    player.travel.forget_ways();
    Some(Step::Waited(format!("{name}: the fight's fires burn out")))
}

/// Whether the walk for `name` is cut off still after the ways tried were forgotten and the ground looked at afresh:
/// no more standing about makes a way of it. (Looked at afresh for another objective a moment ago, it needs no second look: five side
/// matters no way led to had the party stand fifteen seconds for each, 2026-12-17.)
pub fn still_cut_off(player: &Player, name: &str) -> bool {
    stranded(player, name) && player.travel.forgot.is_some_and(|t| t.elapsed() < FORGET_EVERY)
}

/// Starts the count of the ways forgotten over again (a save was loaded to get out of the trap: what comes of that is counted
/// afresh).
fn reset_trapped(player: &mut Player) {
    player.travel.forgets = (0, None);
}

/// How near one of the party stands to something it uses, in metres.
const AT_HAND: f64 = 2.5;

/// Has whoever of the party stands nearest to `item` go up to it and use it, where that is another than the `host`: the step, and
/// whether it was used now. None where the host stands nearest itself (or the item is nowhere). The Counting House's gates fell between
/// the host and its three companions, the button that opens them in the guards' room on the three's side: it called them, they
/// jumped about before the gate, and so for ever (2026-12-16).
pub fn by_nearest(player: &mut Player, host: &str, item: &str, name: &str) -> Result<Option<(Step, bool)>, BridgeError> {
    let Some(at) = player.bridge.position(item)? else { return Ok(None) };
    let mut nearest: Option<(f64, String)> = None;
    for member in story::party(player)? {
        let Some(d) = player.bridge.position(&member)?.map(|p| super::distance3(p, at)) else { continue };
        if player.bridge.hitpoints(&member)?.is_some_and(|hp| hp > 0) && nearest.as_ref().is_none_or(|(least, _)| d < *least) {
            nearest = Some((d, member));
        }
    }
    let Some((_, member)) = nearest.filter(|(_, member)| !same(member, host)) else { return Ok(None) };
    by_member(player, &member, item, name, "the host cut off from it")
}

/// How near the host has to be to what another of the party has a throw at before that one is sent to it, in metres. (Lae'zel was sent to the sword in its stone from 188 m off, called
/// back, gone back for by the whole party and sent off again, for two minutes: "fix some of the repeated loops", the user, 2026-12-28.)
const BESIDE: f64 = 10.0;

/// How long after a companion used something, or was sent to it, nothing else is asked of it, in seconds.
const GIVEN: u64 = 3;

/// What only one of the party is to read, and the flag on whoever that is: the last page of the Necromancy of Thay opens to nobody but the one the tome is bound to, once they
/// themselves have read the Tharchiate Codex (`FOR_DangerousBook_Tome.lsj`, 284a62b9).
const BOUND: [(&str, &str); 1] = [("S_UNI_TharchiateCypher_0addb171-6e14-4b4c-8d97-c9af9ba1dcb8", "FOR_DangerousBook_State_BookOwner_06022678-24ed-35af-de93-bd91abc02452")];

/// Has `holder` hand `item`, used out of a pack, to whom it is bound ([`BOUND`]), else to the one of the party who is best at what it is rolled with ([`Objective::each`]): the step, or None where that is the holder, or no matter.
/// (The tome of Thay asks three saves of Wisdom of its reader, and Lae'zel, who carried it, lost them with Shadowheart at hand, 2026-12-27.)
pub fn to_the_ablest(player: &mut Player, holder: &str, item: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    let bound = BOUND.iter().find(|(what, _)| same(what, item)).map(|(_, flag)| *flag);
    if bound.is_none() && o.each.is_none() {
        return Ok(None);
    }
    let members = story::party(player)?;
    let (by, why) = if let Some(flag) = bound {
        let mut whose = None;
        for member in &members {
            if player.bridge.flag(flag, member)? {
                whose = Some(member.clone());
                break;
            }
        }
        let Some(whose) = whose else { return Ok(None) };
        (whose, "whom it is for".to_string())
    } else if let Some(ability) = o.each {
        let (by, adds) = best_roller(player, &members, Check::Save(ability), holder, 1)?;
        (by, format!("who adds {adds} to its rolls"))
    } else {
        return Ok(None);
    };
    if same(&by, holder) || player.story.handed.as_ref().is_some_and(|(what, to)| what == item && same(to, &by)) {
        return Ok(None);
    }
    log_info!(super::LOG, "{}: {holder} hands {item} to {by}, {why}", o.name);
    player.bridge.call("ToInventory", &[json!(item), json!(by), json!(1), json!(0), json!(0)])?;
    player.story.handed = Some((item.to_string(), by));
    Ok(Some(Step::Acted(format!("{}: handed over", o.name))))
}

/// Has the member whose throw is next use `item`, the ablest of them first (`next`: by which ability, and how many have had theirs); the step, and whether it was used now.
/// None where that is the `host`, or everybody has had a throw, and as long as the host is not there itself: the party goes there together first ([`BESIDE`]).
pub fn by_the_next(player: &mut Player, host: &str, item: &str, name: &str, next: (Ability, u32)) -> Result<Option<(Step, bool)>, BridgeError> {
    if player.bridge.distance(host, item)?.is_none_or(|d| d > BESIDE) {
        return Ok(None);
    }
    let mut able: Vec<(i64, String)> = Vec::new();
    for member in story::party(player)? {
        if player.bridge.hitpoints(&member)?.is_some_and(|hp| hp > 0) {
            able.push((modifier(player, &member, Check::Ability(next.0))?.unwrap_or(0), member));
        }
    }
    // (Of two as able the host first: it stands there already.)
    able.sort_by_key(|(adds, member)| (-adds, !same(member, host)));
    let Some((_, member)) = able.into_iter().nth(next.1 as usize).filter(|(_, member)| !same(member, host)) else { return Ok(None) };
    if player.story.just_used(name, std::time::Duration::from_secs(GIVEN)) {
        return Ok(Some((Step::Waited(format!("{name}: used")), false)));
    }
    by_member(player, &member, item, name, "its own throw to make")
}

/// Has `member` go up to `item` and use it, the log told `why` it is no other: the step, and whether it was used now. None where the item is nowhere, or not to be got to.
fn by_member(player: &mut Player, member: &str, item: &str, name: &str, why: &str) -> Result<Option<(Step, bool)>, BridgeError> {
    let (Some(at), Some(here)) = (player.bridge.position(item)?, player.bridge.position(member)?) else { return Ok(None) };
    let d = super::distance3(here, at);
    if d <= AT_HAND {
        if player.bridge.is("IsInvisible", item)? {
            return Ok(None);
        }
        log_info!(super::LOG, "{name}: {member} uses {item}, {why}");
        player.bridge.use_item(member, item, "bg3bot_use")?;
        return Ok(Some((Step::Acted(format!("{name}: a companion used it")), true)));
    }
    let Some(spot) = player.bridge.valid_position(at, AT_HAND, member)? else { return Ok(None) };
    log_info!(super::LOG, "{name}: {member} goes to {item} ({d:.0} m), {why}");
    super::walk_to(player, member, spot, "bg3bot_walk")?;
    Ok(Some((Step::Acted(format!("{name}: a companion goes to it")), false)))
}
/// How many times other ways are looked for, for those behind who do not come, before the host goes on without them.
const AFRESH: u32 = 3;
/// How near the host everybody is when the party is together for a fight.
const MUSTERED: f64 = 14.0;
/// How near everybody stays once the party has come together for a fight, for it to go on without another stop: on the hundred metres to the crèche's quartermistress it
/// stopped eight times, for whoever had fallen a few steps behind again (the user, 2026-12-25: "still a lot of wasted movements").
const STRAYED: f64 = 24.0;
/// How long the host waits for the party to come together for a fight, with none of those behind on the move, before it goes on
/// without whoever is not there.
const MUSTER_TIME: Duration = Duration::from_secs(20);
/// How long the host waits at the most while those behind are on their way (the rats' lair lay 300 m of ladders and ledges round
/// for the three, the host went on after twenty seconds and met the Last Justiciar's ultimatum alone, 2026-12-19).
const MUSTER_CAP: Duration = Duration::from_secs(150);

/// How far one behind has to have come in [`MOVING_EVERY`] to be on its way.
const ON_THE_MOVE: f64 = 2.0;
/// How often those behind are looked at for whether they are on the move.
const MOVING_EVERY: Duration = Duration::from_secs(3);

/// The party coming together before it walks into a fight.
#[derive(Debug, Clone)]
pub(super) struct Muster {
    /// what it is for
    what: String,
    /// when it began
    began: Instant,
    /// when one of those behind was last seen on the move
    moving: Instant,
    /// when those behind were last called (none before the first call)
    called: Option<Instant>,
    /// where those behind stood when last looked at, and when
    seen: Vec<(String, Pos, Instant)>,
    /// whether the host goes on without the rest (it is not stopped again for the same fight)
    gone_on: bool,
    /// whether the party was together for it already
    whole: bool,
    /// how many times the ways of those behind were looked for afresh
    afresh: u32,
}

/// Whether one of `behind` has come [`ON_THE_MOVE`] metres or more since it was last looked at (and the looks are kept).
fn on_the_move(player: &Player, muster: &mut Muster, behind: &[String]) -> Result<bool, BridgeError> {
    let mut moved = false;
    for member in behind {
        let Some(at) = player.bridge.position(member)? else { continue };
        match muster.seen.iter_mut().find(|(who, _, _)| same(who, member)) {
            Some((_, was, when)) if when.elapsed() >= MOVING_EVERY => {
                moved |= flat_distance(*was, at) >= ON_THE_MOVE || (was[1] - at[1]).abs() >= ON_THE_MOVE;
                (*was, *when) = (at, Instant::now());
            }
            Some(_) => {}
            None => muster.seen.push((member.clone(), at, Instant::now())),
        }
    }
    Ok(moved)
}

/// Has the party come together before it walks into a fight (`what` names it): the host stops where it is and those farther
/// than [`MUSTERED`] from it are led up. The step while it does; None once everybody is there, or has been waited for long
/// enough: [`MUSTER_TIME`] with none of those behind on the move, [`MUSTER_CAP`] at the most.
pub(in crate::play::story) fn muster(player: &mut Player, host: &str, what: &str) -> Result<Option<Step>, BridgeError> {
    muster_within(player, host, what, MUSTERED)
}

/// Whether the party was waited for in vain before a fight of one of `whats`, and somebody is still behind: nobody is led to the host there, and the fight would be its own alone.
pub(in crate::play::story) fn mustered_in_vain(player: &mut Player, host: &str, whats: [&str; 2]) -> Result<bool, BridgeError> {
    if !player.travel.mustering.as_ref().is_some_and(|m| m.gone_on && whats.contains(&m.what.as_str())) || strays(player, host, STRAYED, false)?.is_empty() {
        return Ok(false);
    }
    player.travel.mustering = None;
    Ok(true)
}

/// [`muster`], with everybody brought within `near` metres of the host.
pub(super) fn muster_within(player: &mut Player, host: &str, what: &str, near: f64) -> Result<Option<Step>, BridgeError> {
    // (Nobody walks over what the host went over by itself: those left on the far side were called and waited for, 25 seconds, 2026-12-27.)
    if super::leaps::over(player, host) {
        return Ok(None);
    }
    if let Some(step) = super::group::crosses_first(player, host)? {
        return Ok(Some(step));
    }
    let was_whole = player.travel.mustering.as_ref().is_some_and(|m| m.what == what && m.whole);
    let behind = strays(player, host, if was_whole { near.max(STRAYED) } else { near }, false)?;
    let now = Instant::now();
    let anew = |whole: bool| Muster { what: what.to_string(), began: now, moving: now, called: None, seen: Vec::new(), gone_on: false, whole, afresh: 0 };
    if behind.is_empty() {
        player.travel.mustering = Some(anew(true));
        return Ok(None);
    }
    let mut m = match player.travel.mustering.take() {
        Some(m) if m.what == what && !m.whole => m,
        _ => anew(false),
    };
    if !m.gone_on && on_the_move(player, &mut m, &behind)? {
        m.moving = now;
    }
    // (Nobody on the move: the jumps they were refused are let go of, for another way over or the same tried again. With all three on a ledge over the necromancer's hall, their first jump
    // off it refused, the host went on after twenty seconds and fought twenty-one skeletons alone: "make sure characters not separated during battle", the user, 2026-12-29.)
    if !m.gone_on && m.afresh < AFRESH && m.moving.elapsed() >= MUSTER_TIME / 2 {
        log_info!(LOG, "{what}: {} behind and none on the way: other ways over are looked for", behind.len());
        (m.afresh, m.moving, m.called) = (m.afresh + 1, now, None);
        player.travel.chart.try_afresh();
        for member in &behind {
            player.travel.recalls.remove(member);
        }
    }
    m.gone_on |= m.moving.elapsed() >= MUSTER_TIME || m.began.elapsed() >= MUSTER_CAP;
    if m.gone_on {
        player.travel.mustering = Some(m);
        return Ok(None);
    }
    if m.called.is_none() {
        log_info!(LOG, "{what}: the party comes together before the fight ({} behind)", behind.len());
        // (A walk under way goes on for twenty metres and more, into the fight itself: it is ended here.)
        if player.travel.walk.take().is_some() {
            if let Some(here) = player.bridge.position(host)? {
                walk_to(player, host, here, "bg3bot_walk")?;
            }
        }
    }
    if m.called.is_none_or(|t| t.elapsed() >= RECALL_LEAST) {
        // (Hundreds of metres off they are fetched by the map, which sets everybody down together: led on foot from the dark lake's shore to the goblins' camp the three took six minutes,
        // the host standing there, 2026-12-30.)
        let mut far = false;
        for member in &behind {
            far |= player.bridge.distance(host, member)?.is_some_and(|d| d > super::group::PASSAGE_OFF);
        }
        if far && !player.state.in_combat() && !player.state.in_dialog() && story::waypoint::start(player, story::GATHERING) {
            log_info!(LOG, "{what}: the others are far off: by the map to a waypoint, where the party is set down together");
            player.travel.mustering = Some(m);
            return Ok(Some(Step::Acted("fast travel to gather the party".into())));
        }
        for member in &behind {
            join(player, member, host)?;
        }
        m.called = Some(now);
    }
    player.travel.mustering = Some(m);
    look_again(player);
    Ok(Some(Step::Waited(format!("the party comes together before the fight ({} behind)", behind.len()))))
}
