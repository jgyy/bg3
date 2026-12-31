//! The mind flayers' parasites in their jars: every one of them is the host's. A specimen is used up the moment it comes into the pack
//! of anybody of the party, and the power it buys is theirs for good (`GLO_Tadpole_PostEA.txt`): a body's Take All put three of
//! them into Gale's. So the host takes each with their own hands: those lying about ([`pick_up`]), and those in a chest or on a body
//! before the rest of it is taken ([`lift`]). What belongs to somebody is only taken while nobody looks.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::lock;
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::story::travel;
use crate::play::story::walkthrough::{Goal, Objective, MAIN_LINE};
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.jars");

/// How long after a thing was told to be picked up its vanishing is taken for that.
const STACKED_FOR: Duration = Duration::from_secs(10);
/// What the game makes the specimens of: a True Soul's parasite, and the Absolute's gift to her own.
const JARS: [&str; 2] = ["UNI_TadpolePowerJar_1ec327be-3b7f-4502-9586-860e057e09ae", "UNI_TadpolePowerJar_Absolute_d1f2b294-fdf8-43df-8d11-19743077cb68"];
/// How soon after a specimen the next is taken out (it is out of the crate by then).
const NEXT: Duration = Duration::from_millis(300);
/// How near the host stands to what specimens are taken out of.
const REACH: (f64, f64) = (1.5, 3.5);

/// Whether the main line takes specimens out of `what`: a chest of somebody's is let be otherwise.
pub(super) fn sought(what: &str) -> bool {
    MAIN_LINE.iter().any(|o| matches!(o.goal, Goal::Specimens(holder) if same(holder, what)))
}

/// How many specimens `holder` holds.
pub(crate) fn held(player: &Player, holder: &str) -> Result<i64, BridgeError> {
    let mut all = 0;
    for jar in JARS {
        let answer = player.bridge.query("TemplateIsInInventory", &[json!(jar), json!(holder), Value::Null])?;
        all += answer.and_then(|a| a.get(2).and_then(Value::as_i64)).unwrap_or(0);
    }
    Ok(all)
}

/// Has `who` take one specimen out of `holder`, opened before them; whether there was one.
pub(super) fn lift(player: &mut Player, who: &str, holder: &str) -> Result<bool, BridgeError> {
    for jar in JARS {
        let found = player.bridge.query("GetItemByTemplateInInventory", &[json!(jar), json!(holder), Value::Null])?;
        let Some(item) = found.and_then(|a| a.get(2).and_then(Value::as_str).map(str::to_string)).filter(|i| !i.is_empty() && !i.starts_with("NULL_")) else { continue };
        log_info!(LOG, "{who} takes the parasite {item} out of {holder}");
        // (One at a time: each that comes into the pack is one power, however many lay in a heap.)
        player.bridge.call("ToInventory", &[json!(item), json!(who), json!(1), json!(1), json!(0)])?;
        return Ok(true);
    }
    Ok(false)
}

/// How near a body its friends stand for what is taken off it to be stolen before their eyes, in metres.
const MOURNED: f64 = 18.0;

/// Those cast out by their own people, who mind what is taken off them all the same, each with those people's side by the game's name. (Glut's body, opened before the myconids of the circle he
/// had wanted dead: a theft to them, and the whole colony turned on the party, its sovereign with it, 2026-12-29.)
const OUTCASTS: [(&str, &str); 1] = [("S_UND_Myconid_BroodingSovereign_82af0858-d739-4c9d-84c8-5e6760e22e46", "ACT1_UND_Myconids_5a3114c3-1a49-4cd8-2b4e-92f536913e30")];

/// Those of the dead `found` (each with how far off it is) that may be searched: one whose own people stand by is left to them unopened, unless a parasite is on it, which alone is taken then.
pub(super) fn unmourned(player: &mut Player, host: &str, found: Vec<(f64, String)>) -> Result<Vec<(f64, String)>, BridgeError> {
    let mut out = Vec::new();
    for (d, body) in found {
        let open = player.story.loot.opened.as_ref().is_some_and(|(what, _)| *what == body);
        if open || !mourned(player, host, &body)? || held(player, &body)? > 0 {
            out.push((d, body));
            continue;
        }
        log_info!(LOG, "{body}: its own people stand by: it is left to them unopened");
        player.story.loot.done(&body);
    }
    Ok(out)
}

/// What is done in the window of what was opened before all is taken out of it: the parasites first, and where all the rest would be stolen (see [`mourned`]) it is closed with `close`, the
/// rest left in it. None where all of it may be taken.
pub(super) fn before_all(player: &mut Player, close: Option<i64>) -> Result<Option<Step>, BridgeError> {
    let (Some((what, _)), Some(host)) = (player.story.loot.opened.clone(), player.story.host().map(str::to_string)) else { return Ok(None) };
    if lift(player, &host, &what)? {
        return Ok(Some(Step::Acted("took a parasite out of the open container".into())));
    }
    let Some(close) = close.filter(|_| player.story.loot.took.is_none()) else { return Ok(None) };
    if !mourned(player, &host, &what)? {
        return Ok(None);
    }
    log_info!(LOG, "{what}: its own people stand by: what else is on it is left there");
    // (Counted as taken: its Take All is not pressed later either.)
    (player.story.loot.took, player.story.loot.took_again) = (Some(Instant::now()), true);
    player.bridge.ui_act(&json!({ "click": { "id": close } }))?;
    Ok(Some(Step::Acted("left the rest on the body".into())))
}

/// Whether `body` is that of somebody who was no enemy, with one of its own side alive about it, for whom what is taken off it is stolen. (Edenosa Cracklewall's armour, taken with the
/// parasite before two of the Flaming Fist, had the party stopped for arrest, a save loaded, and the same done again, 2026-12-28.)
fn mourned(player: &Player, host: &str, body: &str) -> Result<bool, BridgeError> {
    if !player.bridge.is("IsCharacter", body)? {
        return Ok(false);
    }
    let around: Vec<String> = player.bridge.characters_around(body, MOURNED)?.into_iter().filter(|c| !same(c, body)).collect();
    let mut asks = vec![json!({ "query": "IsEnemy", "args": [host, body, null] }), json!({ "query": "GetFaction", "args": [body, null] })];
    asks.extend(around.iter().flat_map(|c| [json!({ "query": "IsDead", "args": [c, null] }), json!({ "query": "GetFaction", "args": [c, null] })]));
    let answers = player.bridge.batch(&asks)?;
    let told = |k: usize, at: &str| answers.get(k).and_then(|a| a.pointer(at)).cloned();
    let outcast = OUTCASTS.iter().find(|(who, _)| same(who, body)).map(|(_, side)| side.to_string());
    let turned = outcast.is_none() && told(0, "/args/2").and_then(|e| e.as_i64()) == Some(1);
    let side = outcast.or_else(|| told(1, "/args/1").and_then(|f| f.as_str().map(str::to_string)));
    let living = (0..around.len()).filter(|i| told(2 + 2 * i, "/args/1").and_then(|d| d.as_i64()) == Some(0));
    let sides: Vec<String> = living.filter_map(|i| told(3 + 2 * i, "/args/1").and_then(|f| f.as_str().map(str::to_string))).collect();
    Ok(!turned && among_its_own(side.as_deref(), &sides))
}

/// Whether one of `sides`, those of the living about a body, is the `side` it was of.
fn among_its_own(side: Option<&str>, sides: &[String]) -> bool {
    side.is_some_and(|side| !side.is_empty() && !side.starts_with("NULL_") && sides.iter().any(|s| same(s, side)))
}

/// Has the lock of `holder`, which `who` stands before, picked before anything is taken out of it, or the thing broken open where it gives way: the step meanwhile, None once it stands
/// open. (The parasite of the Counting House's sixth vault was taken through its shut door, which no player's hand does, 2026-12-25.)
pub(crate) fn unlocked(player: &mut Player, who: &str, holder: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    if !player.bridge.is("IsLocked", holder)? {
        return Ok(None);
    }
    Ok(Some(match lock::pick(player, who, holder)? {
        lock::Picked::Open => Step::Acted(format!("{name}: its lock is open")),
        lock::Picked::Underway => Step::Waited(format!("{name}: its lock is picked")),
        lock::Picked::No(_) if lock::batter(player, who, holder, name)? => Step::Acted(format!("{name}: striking it open")),
        lock::Picked::No(why) => {
            log_info!(LOG, "{name}: {why}: given up");
            player.story.give_up(MAIN_LINE.iter().find(|o| o.name == name).map_or("", |o| o.name));
            Step::Acted(format!("gave up on {name}"))
        }
    }))
}

/// Whether `who` may put a hand into `holder` now, as anybody could: nobody alive carries it (what they have on them is theirs, or a pocket to pick), nobody looks on where it is somebody's,
/// and its lock is open. The step meanwhile, None once it may. (Things were taken off whoever held them, alive or not and before anybody's eyes, and were nobody's from then on, 2026-12-29.)
pub(crate) fn may_take(player: &mut Player, who: &str, holder: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    let somebody = player.bridge.is("IsCharacter", holder)?;
    if somebody && !player.bridge.is("IsDead", holder)? {
        log_info!(LOG, "{name}: {holder}, who has it, is alive: it is not taken off them: given up");
        if let Some(o) = MAIN_LINE.iter().find(|o| o.name == name) {
            player.story.give_up(o.name);
        }
        return Ok(Some(Step::Acted(format!("gave up on {name}"))));
    }
    if if somebody { mourned(player, who, holder)? } else { lock::owned(player, holder)? } {
        if let Some(step) = lock::unseen(player, who, holder, name)? {
            return Ok(Some(step));
        }
    }
    unlocked(player, who, holder, name)
}

/// Takes the specimens out of `holder` (a crate, a chest), one a step, its lock picked first: the step.
pub(crate) fn out_of(player: &mut Player, who: &str, holder: &str, name: &str) -> Result<Step, BridgeError> {
    if !travel::walk_up(player, who, holder, REACH.0, REACH.1, name)? {
        return Ok(Step::Acted(format!("{name}: walking up")));
    }
    if lock::owned(player, holder)? {
        if let Some(step) = lock::unseen(player, who, holder, name)? {
            return Ok(step);
        }
    }
    if let Some(step) = unlocked(player, who, holder, name)? {
        return Ok(step);
    }
    let left = held(player, holder)?;
    if !lift(player, who, holder)? {
        return Ok(Step::Waited(format!("{name}: nothing more in it")));
    }
    // (The next at once, and the host stands here for a reason: with an order's time given to each, the docks' six were given up at
    // the fifth for standing about, 2026-12-16.)
    player.story.stood = None;
    player.story.last_order = Instant::now().checked_sub(super::super::orders::reorder(player).saturating_sub(NEXT));
    Ok(Step::Acted(format!("{name}: {left} to take")))
}

/// Who or what holds `item`: a character's pack, or the chest or body it lies in; none when it lies about. (`GetInventoryOwner` names
/// only a character: of a letter in a chest nobody owns it said nothing, the letter was walked up to as if it lay about, its distance
/// was none, and the host stood by Arfur's chest a quarter of a minute, 2026-12-21. The chest itself is the direct owner.)
pub(crate) fn holder(player: &mut Player, item: &str) -> Result<Option<String>, BridgeError> {
    for query in ["GetInventoryOwner", "GetDirectInventoryOwner"] {
        let named = player.bridge.query(query, &[json!(item), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_str).map(str::to_string));
        if let Some(named) = named.filter(|h| !h.is_empty() && !h.starts_with("NULL_")) {
            return Ok(Some(named));
        }
    }
    Ok(None)
}

/// What is told by the kind it is made from, for the thing itself is made only as its owner falls, and who wears or carries it: Gortash's gloves. (The kind
/// was asked for as if it were the thing: "it is not there", the stone in them was given up three times, and the brain is not to be faced without it,
/// 2026-12-23.)
const ON_THE_BODY: [(&str, &str, &str); 1] = [("MAG_Gortash_Gloves_f7d87a7a-e5aa-4bc9-ba51-4e2df3e0bae0", "S_GLO_Gortash_b878a854-f790-4999-95c4-3f20f00f65ac", "Gloves")];

/// Whether `kind` is one of [`ON_THE_BODY`]: which thing is made of it is noted as it is made.
pub(crate) fn made_on_the_body(kind: &str) -> bool {
    ON_THE_BODY.iter().any(|(of, ..)| same(of, kind))
}

/// The thing itself where `item` names one of the kinds [`ON_THE_BODY`]: out of its owner's pack, off their hands, or the one noted as it was made where the
/// game still has it (Gortash's body was gone by the time the party was back for his gloves, and what he had lay in a pouch, 2026-12-23).
pub(crate) fn made_of(player: &Player, item: &str) -> Result<Option<String>, BridgeError> {
    let Some((kind, owner, slot)) = ON_THE_BODY.iter().find(|(kind, ..)| same(kind, item)) else { return Ok(None) };
    if let Some(thing) = player.bridge.item_in_inventory(kind, owner)?.filter(|i| !i.starts_with("NULL_")) {
        return Ok(Some(thing));
    }
    let worn = player.bridge.query("GetEquippedItem", &[json!(owner), json!(slot), Value::Null])?;
    if let Some(thing) = worn.and_then(|a| a.get(2).and_then(Value::as_str).map(str::to_string)).filter(|i| !i.is_empty() && !i.starts_with("NULL_")) {
        return Ok(Some(thing));
    }
    let Some(noted) = player.state.made.get(guid(kind)) else { return Ok(None) };
    Ok(player.bridge.is("IsOnStage", noted)?.then(|| noted.clone()))
}

/// Somebody told to pick a thing up, whom the engine leads to it by a way of its own.
#[derive(Debug, Clone)]
pub(super) struct Taking {
    /// what they are to pick up
    item: String,
    /// when they were told to
    ordered: Instant,
    /// where they were when last seen to have moved, and when that was
    moved: (Pos, Instant),
}

/// How long the engine's walk to a thing to be picked up is let go on at the most.
const LED_FOR: Duration = Duration::from_secs(20);
/// How long somebody told to pick a thing up may stand (they are to set out, or bend down for it) before the walk is taken to be over.
const STANDS_FOR: Duration = Duration::from_millis(1200);
/// How far from the last place seen somebody is to be on the move, in metres.
const MOVED: f64 = 0.4;

impl Taking {
    /// Whether the walk goes on, the walker being at `here` `now`.
    fn goes_on(&mut self, here: Pos, now: Instant) -> bool {
        if flat_distance(here, self.moved.0) > MOVED {
            self.moved = (here, now);
        }
        now.duration_since(self.ordered) < LED_FOR && now.duration_since(self.moved.1) < STANDS_FOR
    }
}

/// Whether `item`, told to be picked up a moment ago, is no more: one stack now with others of its kind in the pack.
pub(crate) fn stacked(player: &Player, item: &str) -> Result<bool, BridgeError> {
    Ok(player.story.loot.taking.as_ref().is_some_and(|t| t.item == item && t.ordered.elapsed() < STACKED_FOR) && !player.bridge.is("Exists", item)?)
}

/// Whether the engine still leads `who` to `item`, told to pick it up a moment ago. (Its way may lead off first, round a wall: the painting in the tombstone
/// shop hung a metre from where the map's way ended, on the wall's far side, and the host, called back from each start round it, went to and fro before it
/// for two minutes, 2026-12-24.)
fn led(player: &mut Player, who: &str, item: &str) -> Result<bool, BridgeError> {
    let Some(mut taking) = player.story.loot.taking.take().filter(|t| t.item == item) else { return Ok(false) };
    let Some(here) = player.bridge.position(who)? else { return Ok(false) };
    let on = taking.goes_on(here, Instant::now());
    if on {
        player.story.loot.taking = Some(taking);
    }
    Ok(on)
}

/// Has `who` walk up to `item` and pick it up: what belongs to somebody only while nobody looks, a parasite always and anything else for a side matter (the step while that is waited for; None
/// while it is walked to and once it is picked up). Everything else is picked up as it lies. (A Merregon mask taken before the duergar's eyes at Grymforge was a theft of 530 gold the party had
/// not got: the whole camp turned on it, the elder's own men too, whose offer it had taken up half a minute before, 2026-12-29.)
pub(crate) fn pick_up(player: &mut Player, who: &str, item: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    if led(player, who, item)? {
        return Ok(Some(Step::Waited(format!("{name}: on the way the engine leads to {item}"))));
    }
    if super::about::barred(player, item)? {
        return Ok(Some(match player.story.current().filter(|o| o.name == name) {
            Some(o) => super::super::orders::waiting_for_it(player, o, "nobody can lay a hand on it as things are"),
            None => Step::Acted(format!("{name}: {item} is not to be laid a hand on")),
        }));
    }
    if !travel::walk_up(player, who, item, super::super::USE_NEAR, super::super::TAKE_RANGE, name)? {
        return Ok(None);
    }
    let aside = player.story.current().is_some_and(|o| o.optional);
    if (aside || item.contains("Tadpole")) && lock::owned(player, item)? {
        if let Some(step) = lock::unseen(player, who, item, name)? {
            // (Who stands and looks on for good is not stood before: a step of the side is let go at once. Fifteen seconds before Tara and the posthouse's letter, 2026-12-29.)
            if let Some(o) = player.story.current().filter(|o| o.optional && o.name == name && !player.story.loot.locks.may_pick(item)) {
                log_info!(LOG, "{name}: whoever looks on stays there: given up");
                player.story.give_up(o.name);
            }
            return Ok(Some(step));
        }
    }
    log_info!(LOG, "{name}: {who} picks up {item}");
    player.bridge.call("Pickup", &[json!(who), json!(item), json!("bg3bot_take"), json!(1)])?;
    // (The walk is the engine's from here on: one of the bot's own, looked after, would be taken for stalled.)
    player.travel.walk = None;
    if let Some(here) = player.bridge.position(who)? {
        player.story.loot.taking = Some(Taking { item: item.to_string(), ordered: Instant::now(), moved: (here, Instant::now()) });
    }
    Ok(None)
}

/// Has `who` pick up a thing of a `kind` that fell out of something the party broke (a vein's ore), for the objective.
pub(crate) fn fallen(player: &mut Player, who: &str, kind: &str, o: &Objective) -> Result<Step, BridgeError> {
    let fell: Vec<String> = player.state.fallen.iter().rev().filter(|thing| thing.contains(kind)).cloned().collect();
    for thing in fell {
        match holder(player, &thing)? {
            // (In a pack by now, but looked for there while the hand was still on its way: the ore Karlach had picked up was "not about", its step given up, and the party left the forge it
            // was for, 2026-12-25.)
            Some(owner) if player.bridge.in_party(&owner)? => {
                player.story.gear.kinds.remove(kind);
                return Ok(Step::Acted(format!("{}: {thing} is in a pack", o.name)));
            }
            Some(_) => {}
            None if player.bridge.is("IsOnStage", &thing)? => {
                player.story.gear.kinds.remove(kind);
                return Ok(pick_up(player, who, &thing, o.name)?.unwrap_or_else(|| Step::Acted(format!("{}: picked up where it fell", o.name))));
            }
            None => {}
        }
    }
    Ok(super::super::orders::waiting_for_it(player, o, "nothing of the kind lies about"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_to_a_thing_is_let_go_on_while_it_moves() {
        let start = Instant::now();
        let mut taking = Taking { item: "painting".into(), ordered: start, moved: ([85.0, 40.0, 14.0], start) };
        let later = |ms: u64| start + Duration::from_millis(ms);
        assert!(taking.goes_on([85.0, 40.0, 14.0], later(500)), "about to set out");
        assert!(taking.goes_on([80.0, 40.0, 14.0], later(2000)), "led off first");
        assert!(taking.goes_on([74.0, 40.0, 19.0], later(3000)));
        assert!(!taking.goes_on([74.0, 40.0, 19.0], later(4500)), "it stands: the walk is over");
        assert!(!taking.goes_on([60.0, 40.0, 19.0], later(21_000)), "not for ever");
    }

    #[test]
    fn a_body_with_its_comrades_about_it_is_not_stripped() {
        let guards = "Act3_LOW_ParkGuards_cf08cf76-401e-4cd2-99a6-a352560db8c4";
        let sides = ["Act3_LOW_Citizens_00000000-0000-0000-0000-000000000001".to_string(), guards.to_string()];
        assert!(among_its_own(Some(guards), &sides));
        assert!(!among_its_own(Some(guards), &sides[..1]), "strangers only");
        assert!(!among_its_own(None, &sides) && !among_its_own(Some("NULL_00000000-0000-0000-0000-000000000000"), &sides));
    }

    #[test]
    fn only_what_the_line_takes_them_out_of_is_sought() {
        let holders: Vec<&str> = MAIN_LINE.iter().filter_map(|o| if let Goal::Specimens(holder) = o.goal { Some(holder) } else { None }).collect();
        assert!(!holders.is_empty() && holders.iter().all(|h| sought(h)), "every one the line goes to");
        assert!(!sought("CONT_GEN_Chest_Common_A_056_38e91728-1241-47e2-85e7-e3b19de65cf9"), "a chest of somebody's is let be");
    }
}
