//! Things laid where the story wants them: each carried to its place and put down there, as a player drags it out of the pack.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{LOG, NULL_GUID};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::travel;
use crate::play::{Player, Step};

/// A thing to lay: the tag it carries (or the thing itself, by its story name), the trigger it is laid in (or the thing it is laid on), and
/// the flag the story sets once it lies there (none: the objective's own end tells).
pub(crate) type Laid = (&'static str, &'static str, &'static str);

/// What is being laid.
#[derive(Debug, Clone)]
pub(super) struct Laying {
    /// the trigger it is laid in
    place: &'static str,
    /// the thing, once it is out of the pack
    item: Option<String>,
    /// when the last was done about it
    at: Instant,
    /// how many times one stepped aside for it, and how many times it was dragged
    tries: (u32, u32),
}

/// How near its place one stands to lay a thing down, and from how far it is laid where the walk comes no nearer, in metres.
const ARM: (f64, f64) = (3.0, 5.0);
/// How far above or below the place one stands on another floor, in metres.
const STOREY: f64 = 2.0;
/// How near the place nobody is to stand as a thing is laid there (it comes to lie beside them), and how far off one steps, in metres.
const CLEAR: (f64, f64) = (1.5, 2.2);
/// How many times one steps aside, each time to another side of the place, and how many times a thing is dragged.
const TRIES: (u32, u32) = (8, 4);
/// How long the story is given to take notice of a thing laid, and how long a step aside takes.
const NOTICED: Duration = Duration::from_millis(1200);
/// How long a thing handed over takes to lie in the other's pack.
const HANDED: Duration = Duration::from_millis(250);

/// How long what the party carries of a kind is taken to be as it was looked at.
const KIND_AGE: Duration = Duration::from_secs(20);

/// The thing of the party's packs whose template is of `kind` (a part of its name: "Warhammer" is any warhammer, plain or magic), if there is one. A puzzle asks for the kind
/// and not for the one thing the story keeps for it: the monastery's stands take any warhammer and any battleaxe (`IsEquipmentWithProficiency`, Act1b_CRE_WeaponsPuzzle.txt),
/// and the ceremonial two lie behind a barricade and on a roof with no walk. Looked at afresh every so often only.
pub(crate) fn kind_held(player: &mut Player, kind: &str) -> Result<Option<String>, BridgeError> {
    if let Some((at, found)) = player.story.gear.kinds.get(kind) {
        if at.elapsed() < KIND_AGE {
            return Ok(found.clone());
        }
    }
    // (A template by its whole name is asked of the game, which looks into the pouches as well: both of Omeluum's mushrooms lay in one, and he was never brought them, 2026-12-31.)
    if let Some(host) = player.story.host.clone().filter(|_| kind.len() > 36 && kind.as_bytes()[kind.len() - 13] == b'-') {
        let answer = player.bridge.query("GetItemByTemplateInPartyInventory", &[json!(kind), json!(host), Value::Null])?;
        let found = answer.and_then(|a| a.get(2).and_then(Value::as_str).map(str::to_string)).filter(|item| !item.is_empty() && !item.starts_with("NULL_"));
        player.story.gear.kinds.insert(kind.to_string(), (Instant::now(), found.clone()));
        return Ok(found);
    }
    let mut found = None;
    for member in crate::play::story::party(player)? {
        let items = player.bridge.inventory(&member)?;
        if items.is_empty() {
            continue;
        }
        let asks: Vec<Value> = items.iter().map(|item| json!({ "query": "GetTemplate", "args": [item, null] })).collect();
        let answers = player.bridge.batch(&asks)?;
        found = items.iter().zip(&answers).find(|(_, answer)| answer.pointer("/args/1").and_then(Value::as_str).is_some_and(|template| template.contains(kind))).map(|(item, _)| item.clone());
        if found.is_some() {
            break;
        }
    }
    player.story.gear.kinds.insert(kind.to_string(), (Instant::now(), found.clone()));
    Ok(found)
}

/// Forgets what the party was found to carry of each kind: a purchase or a thing laid down has changed it.
pub(crate) fn kinds_anew(player: &mut Player) {
    player.story.gear.kinds.clear();
}

/// The spot to step to from a place at `place`, the `k`-th try: [`CLEAR`] off, each time an eighth of the way round from the side `from`
/// is on.
fn aside(place: Pos, from: Pos, k: u32) -> Pos {
    let side = (from[2] - place[2]).atan2(from[0] - place[0]);
    // (To the one hand and to the other by turns: the side one stands on first, the far side last.)
    let turn = f64::from(k.div_ceil(2)) * if k.is_multiple_of(2) { 1.0 } else { -1.0 } * std::f64::consts::FRAC_PI_4;
    [place[0] + CLEAR.1 * (side + turn).cos(), from[1], place[2] + CLEAR.1 * (side + turn).sin()]
}

/// Has `who` lay the next of `things` not laid yet: the step, or None where it cannot be done (nobody of the party holds it, or it does
/// not come to lie in its place).
fn lay(player: &mut Player, who: &str, name: &str, things: &[Laid]) -> Result<Option<Step>, BridgeError> {
    for (tag, place, flag) in things {
        if !flag.is_empty() {
            let set = player.bridge.query("GetFlag", &[json!(flag), json!(NULL_GUID), Value::Null])?;
            if set.and_then(|a| a.get(2).and_then(Value::as_i64)) == Some(1) {
                continue;
            }
        }
        let begun = player.story.gear.laid.take().filter(|l| l.place == *place);
        let mut laying = begun.clone().unwrap_or(Laying { place, item: None, at: Instant::now(), tries: (0, 0) });
        if begun.is_some() && laying.at.elapsed() < NOTICED {
            player.story.gear.laid = Some(laying);
            return Ok(Some(Step::Waited(format!("{name}: laid"))));
        }
        let (Some(here), Some(there)) = (player.bridge.position(who)?, player.bridge.position(place)?) else { return Ok(None) };
        let held = if let Some(kind) = tag.strip_prefix('~') {
            // (Any thing of a kind: the weapons of a puzzle that asks for the kind.)
            kind_held(player, kind)?
        } else if tag.starts_with("S_") {
            // (A thing of the story's own, by its name: held where one of the party carries it.)
            let owner = player.bridge.query("GetInventoryOwner", &[json!(tag), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_str).map(str::to_string));
            let party = crate::play::story::party(player)?;
            owner.filter(|owner| party.iter().any(|member| same(member, owner))).map(|_| tag.to_string())
        } else {
            let held = player.bridge.query("GetItemByTagInPartyInventory", &[json!(tag), json!(who), Value::Null])?;
            held.and_then(|a| a.get(2).and_then(Value::as_str).map(str::to_string)).filter(|item| !item.is_empty() && !item.starts_with("NULL_"))
        };
        // (Laid at the height of its place where that is above the feet, within reach: a painting hangs in a frame on a wall.)
        let height = if there[1] > here[1] && there[1] - here[1] <= STOREY + 1.0 { there[1] } else { here[1] };
        let (what, step) = match (held, laying.item.clone()) {
            (Some(item), _) => {
                // (On the same floor: from the shop below, right under the mark, the skull was laid to no avail, 2026-12-17.)
                let away = flat_distance(here, there) > ARM.0 || (here[1] - there[1]).abs() > STOREY;
                if away && !travel::walk_up(player, who, place, ARM.0, ARM.1, name)? {
                    return Ok(Some(Step::Acted(format!("{name}: carrying {item} to its place"))));
                }
                // (A walk under way ends on the place itself: the skull came to lie a metre and a quarter beside its mark, with the host
                // upon it, and the story took no notice, 2026-12-17.)
                if flat_distance(here, there) < CLEAR.0 && laying.tries.0 < TRIES.0 {
                    travel::walk_to(player, who, aside(there, here, laying.tries.0), "bg3bot_aside")?;
                    laying.tries.0 += 1;
                    (item, "steps aside for")
                } else {
                    let owner = player.bridge.query("GetInventoryOwner", &[json!(item), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_str).map(str::to_string));
                    // (In its own pack first, which takes the game a moment: told to drop it in the same breath, it drops nothing, and the thing was laid again two seconds on, 2026-12-30.)
                    if !owner.is_some_and(|owner| same(&owner, who)) {
                        log_info!(LOG, "{name}: {who} takes {item} over to lay it");
                        player.bridge.call("ToInventory", &[json!(item), json!(who), json!(1), json!(0), json!(0)])?;
                        laying.at = Instant::now().checked_sub(NOTICED.saturating_sub(HANDED)).unwrap_or(laying.at);
                        player.story.gear.laid = Some(laying);
                        return Ok(Some(Step::Acted(format!("{name}: takes one over"))));
                    }
                    player.bridge.call("DropTo", &[json!(item), json!(there[0]), json!(height), json!(there[2])])?;
                    laying.item = Some(item.clone());
                    (item, "lays")
                }
            }
            (None, Some(item)) if laying.tries.1 < TRIES.1 => {
                player.bridge.call("ItemDragToPosition", &[json!(item), json!(there[0]), json!(height), json!(there[2])])?;
                laying.tries.1 += 1;
                (item, "drags to its place")
            }
            (_, out) => {
                log_info!(LOG, "{name}: what is to be laid in {place} ({tag}) is in nobody's hands ({out:?})");
                return Ok(None);
            }
        };
        log_info!(LOG, "{name}: {who} {step} {item} ({place})", item = what);
        laying.at = Instant::now();
        player.story.gear.laid = Some(laying);
        return Ok(Some(Step::Acted(format!("{name}: {step} one"))));
    }
    Ok(Some(Step::Waited(format!("{name}: all is laid"))))
}

/// Has `who` lay `things` for the objective `name`, which is left where they cannot be laid.
pub(crate) fn lay_out(player: &mut Player, who: &str, name: &'static str, things: &[Laid]) -> Result<Step, BridgeError> {
    if let Some(step) = lay(player, who, name, things)? {
        return Ok(step);
    }
    player.story.give_up(name);
    Ok(Step::Acted(format!("gave up on {name}")))
}

/// How far aside a cover is dragged, in metres.
const ASIDE: f64 = 2.0;

/// Has `who` drag `cover` a step aside for the objective `name`, away from where `who` stands, as a player drags a rug or a crate off what lies under it: the story shows it once the cover has
/// been moved. (The Zhentarim's cache was tried again and again under its cover and took no hand, 2026-12-28.)
pub(crate) fn drag_aside(player: &mut Player, who: &str, cover: &str, name: &'static str) -> Result<Step, BridgeError> {
    if !travel::walk_up(player, who, cover, ARM.0, ARM.1, name)? {
        return Ok(Step::Acted(format!("{name}: to the cover")));
    }
    if let (Some(here), Some(there)) = (player.bridge.position(who)?, player.bridge.position(cover)?) {
        let to = shoved(here, there);
        log_info!(LOG, "{name}: {who} drags {cover} {ASIDE} m aside");
        player.bridge.call("ItemDragToPosition", &[json!(cover), json!(to[0]), json!(to[1]), json!(to[2])])?;
    }
    player.story.give_up(name);
    Ok(Step::Acted(format!("{name}: dragged aside")))
}

/// Where a thing at `there` comes to lie when somebody at `here` pushes it [`ASIDE`] metres on.
fn shoved(here: Pos, there: Pos) -> Pos {
    let (dx, dz) = (there[0] - here[0], there[2] - here[2]);
    let far = dx.hypot(dz);
    let (dx, dz) = if far > 0.1 { (dx / far, dz / far) } else { (1.0, 0.0) };
    [there[0] + dx * ASIDE, there[1], there[2] + dz * ASIDE]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cover_goes_away_from_who_drags_it() {
        assert_eq!(shoved([0.0, 1.0, 0.0], [0.0, 1.5, 1.0]), [0.0, 1.5, 3.0]);
        assert_eq!(shoved([4.0, 0.0, 4.0], [4.0, 0.0, 4.0]), [6.0, 0.0, 4.0], "stood upon: to any side");
    }

    #[test]
    fn one_steps_off_the_place_to_the_side_one_is_on_first() {
        let (place, from) = ([10.0, 1.0, 10.0], [10.5, 1.0, 10.0]);
        let first = aside(place, from, 0);
        assert!((first[0] - 12.2).abs() < 0.01 && (first[2] - 10.0).abs() < 0.01, "{first:?}");
        let spots: Vec<Pos> = (0..TRIES.0).map(|k| aside(place, from, k)).collect();
        assert!(spots.iter().all(|s| (flat_distance(*s, place) - CLEAR.1).abs() < 0.01));
        assert!(spots.iter().enumerate().all(|(i, a)| spots.iter().skip(i + 1).all(|b| flat_distance(*a, *b) > 1.0)), "{spots:?}");
    }
}
