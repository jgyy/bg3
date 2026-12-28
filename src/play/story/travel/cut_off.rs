//! A walk cut off from its target: hop after hop found no way on, the map's way ending far short (a platform's lever on a
//! floor no way here leads up to). Where no waypoint leads on, the ways tried (ledges that did not take the walker, spots
//! kept clear of) are forgotten and the ground looked at afresh. And where a gate fell between the host and the others, what opens it
//! may stand on their side: whoever is nearest goes to it.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::json;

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
        log_info!(super::LOG, "{name}: {member} uses {item}, {why}");
        player.bridge.use_item(member, item, "bg3bot_use")?;
        return Ok(Some((Step::Acted(format!("{name}: a companion used it")), true)));
    }
    let Some(spot) = player.bridge.valid_position(at, AT_HAND, member)? else { return Ok(None) };
    log_info!(super::LOG, "{name}: {member} goes to {item} ({d:.0} m), {why}");
    super::walk_to(player, member, spot, "bg3bot_walk")?;
    Ok(Some((Step::Acted(format!("{name}: a companion goes to it")), false)))
}
