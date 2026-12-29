//! What the party tries as it comes by: the levers, switches and buttons nobody owns (on the prologue's ship, everything of
//! the story's), each walked up to and used once.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{closed_off, within, CLEAR, LOG};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::walkthrough::{urge, Goal, Objective, MAIN_LINE};
use crate::play::story::{chart, travel};
use crate::play::{Player, Step};

/// What is pulled and pressed once each, as the party comes by (their names tell: a lever, a switch, a button, what a puzzle
/// is made of).
const PULLED: [&str; 12] = ["lever", "switch", "button", "crank", "wheel", "valve", "handle", "pedestal", "orb", "sigil", "glyph", "idol"];
/// What is left alone whatever it is called: traps and bombs, the ship's helm (it starts the crash), a gate's or a platform's
/// own (the walkthrough works those), what holds somebody's, the Silent Library's armed false buttons, the mind-drain machine's
/// levers (one kills its captives) and the Morgue's cliff door lever (it opens only after a hidden one in the lab).
const LEFT_ALONE: [&str; 54] = [
    // (The third act's: the buttons of the Elfsong's wine cask, behind which githyanki wait; the Foundry's switch that drowns the
    // Iron Throne, and its machines; the submersible's wheel and the Upper City sewers' lever, which are the walkthrough's.)
    "elfsong_hiddenbutton",
    "deadmansswitch",
    "steelwatchfoundry",
    "submersible",
    "sewerdoorlever",
    "basementlever",
    // (Of the places added to the guides: a house's orbs that bite, a hideout's valves and lever, painting buttons that arm
    // gas, a story's pressure valve and a button in a powder cellar.)
    "jaheirashouse_",
    "minschideout",
    "mausoleumpuzzle",
    "brainpressurevalve",
    "fireworksbasement_button",
    // (Found once the sub-levels' things were read: the spider pit's and the hag's pen levers, the forge's hammer and lava,
    // the prison's cell and alarm levers and false books, levers that give a running trial up or change its puzzle, the one
    // that decides the pods' captives, a devil's house's trapped and alarmed buttons, the house of grief's altar, the
    // deep prison's levers (each pull shuts as much as it opens); and a bench, whose name holds "orb".)
    "spidernest_lever",
    "pendoorlever",
    "adamantineforge",
    "moo_celllever",
    "emergencylever",
    "trapbook",
    "encounterlever",
    "ofdarknesslever",
    "brazierslever",
    "tadpolingcentre",
    "portraitbutton",
    "prisondoorbutton",
    "griefaltar",
    "irn_",
    "gluttony",
    "bench",
    // (Of the two buttons in Grymforge's old refectory the one the walkthrough presses opens the wall, and the other, tried by the explorer, shut it on the runaway gnome behind it, 2026-12-27.)
    "nightfall_button",
    // (A poison trap's button, the levers that let the wolves out of their pens, the forge's lava valve.)
    "poisonbutton",
    "wolfpens_leverforcage",
    "lavavalve",
    // (The grove's idol: taken, the druids seal the grove for good, with half the first act behind it.)
    "silvanusidol",
    // (The windmill's levers: one spins it faster and flings the gnome strapped to it to its death. The walkthrough stops it.)
    "unfortunategnome",
    // (What sets traps off by being trodden on, whatever else its name holds: the plate by the orbs of Jaheira's cellar was "used" for
    // the orb in its name, 2026-12-16. And the switches of turrets.)
    "pressureplate",
    "pressure_plate",
    "turret",
    "trap",
    "bomb",
    "explosive",
    "grenade",
    "mimic",
    "helm",
    "transponder",
    "console",
    "panel",
    "gate",
    "elevator",
    "cable",
    "falsebutton",
    "transformchamber",
    "cliffdoorlever",
    // (The Dank Crypt's: each pull opens or shuts its gate; the walking pulls them as it comes to the gate shut.)
    "metallever",
    // (The githyanki infirmary's device takes a point off three abilities for good.)
    "infirmary",
    "device",
];
/// What the names of mere things begin with, or hold, whatever else they are called: a wheelbarrow, a whetstone and a wheel of cheese are no wheels to turn, nor is a book of a switch one. (Half of the
/// Lower City's eighty-eight "levers" were such, 2026-12-28.)
const NO_TOOLS: ([&str; 4], [&str; 4]) = (["dec_", "cons_", "tool_", "book_"], ["cheese", "wagon", "vfxhelper", "loot_gen_lever"]);
/// How far a party that plays for its quests walks to try one, in metres: what its quests need, the walkthrough works by itself.
pub(super) const TOOL_TRIP: f64 = 25.0;

/// Whether `name` tells of something to pull, turn or press that is nobody's business but the explorer's.
fn a_tool(name: &str) -> bool {
    let n = name.to_lowercase();
    PULLED.iter().any(|p| n.contains(p)) && !LEFT_ALONE.iter().any(|l| n.contains(l)) && !NO_TOOLS.0.iter().any(|w| n.starts_with(w)) && !NO_TOOLS.1.iter().any(|w| n.contains(w))
}

/// How many steps in a row the travel finds no way on toward a lever before it is left.
const LEVER_NO_WAY: u32 = 4;
/// How long the walk up to one of them may take before it is left.
const TOOL_TIME: Duration = Duration::from_secs(90);
/// How far short of one the map's way may end for it to be walked to at all, in metres.
const TOOL_SHORT: f64 = 8.0;
/// How near one is, as the party explores, to be gone to at once, in metres (the rest wait for the ground to be seen).
pub(super) const TOOL_NEAR: f64 = 10.0;

/// Pulls the levers, flips the switches and presses the buttons of the level that nobody owns, one after another, each walked
/// up to and used once: what a player who tries everything does, with what sets a trap or the story off left alone.
pub(super) fn tinker(player: &mut Player, who: &str, level: &str, from: Pos, name: &str, near: Option<f64>) -> Result<Option<Step>, BridgeError> {
    if player.story.explore.tools.as_ref().is_none_or(|(of, _)| of != level) {
        let Some(map) = player.travel.chart.maps.of(level) else { return Ok(None) };
        let ids: Vec<String> = map
            .objects
            .iter()
            .filter(|o| {
                // (On the ship everything of the story's is touched: nothing leads back to it.)
                if super::super::loot::touch::everything_on(level) {
                    return super::super::loot::touch::touched(&o.name);
                }
                a_tool(&o.name) && !the_line_s(&o.id())
            })
            .map(|o| o.id())
            .collect();
        let found = standing(player, &ids, super::super::loot::touch::everything_on(level))?;
        log_info!(
            LOG,
            "{name}: {} levers, switches and buttons to try on {level}: {}",
            found.len(),
            found.iter().map(|(id, _)| id.split('_').take(4).collect::<Vec<_>>().join("_")).collect::<Vec<_>>().join(", ")
        );
        player.story.explore.tools = Some((level.to_string(), found));
    }
    let Some((_, all)) = player.story.explore.tools.clone() else { return Ok(None) };
    if let Some((id, since)) = player.story.explore.tool.clone() {
        if since.elapsed() > TOOL_TIME {
            log_info!(LOG, "{name}: no getting to {id} in {} s: left", TOOL_TIME.as_secs());
            player.story.explore.tools_left.insert(id.clone());
            player.story.explore.stood_by.entry(level.to_string()).or_default().insert(id);
            player.story.explore.tool = None;
        }
    }
    let done = player.story.explore.stood_by.get(level).cloned().unwrap_or_default();
    // (Not by what the party is no match for yet, nor in ground it keeps out of; and, as the party explores, only what is near.)
    let mut dangers = travel::dangers(player, from)?;
    dangers.extend(super::super::hunt::beyond(player, who, from)?);
    let mut closed = closed_off(player, level);
    closed.extend(super::rooms::shut(name, level));
    let busy = player.story.explore.tool.as_ref().map(|(id, _)| id.clone());
    // (The one walked to stays the one, to its end or its time: the nearest, picked afresh at each step, swapped between two
    // buttons on different floors of one hall, each "0 m off" and out of reach, and the time of neither ran out.)
    let next = all.iter().find(|(id, _)| busy.as_ref() == Some(id) && !done.contains(id)).or_else(|| {
        all.iter()
            // (Nor is a chest used that was emptied already: the ship's were each walked back to for it, 2026-12-28.)
            .filter(|(id, _)| !done.contains(id) && !player.story.loot.is_emptied(id))
            .filter(|(_, at)| near.is_none_or(|n| flat_distance(*at, from) <= n) && !dangers.iter().any(|d| flat_distance(*d, *at) < CLEAR) && !within(&closed, *at))
            .min_by(|a, b| flat_distance(a.1, from).total_cmp(&flat_distance(b.1, from)))
    });
    let Some((id, at)) = next.cloned() else { return Ok(None) };
    // (Picked up since the list was made: nothing to walk up to, and its place reads as its carrier's.)
    if standing(player, std::slice::from_ref(&id), true)?.is_empty() {
        player.story.explore.stood_by.entry(level.to_string()).or_default().insert(id);
        player.story.explore.tool = None;
        return Ok(Some(Step::Acted(format!("{name}: something to use has been picked up"))));
    }
    if player.story.explore.tool.as_ref().is_none_or(|(of, _)| *of != id) {
        // (As with ground: what the map's way ends well short of is left without a step. The ship's walk towards one
        // such was 200 m, to end 68 m short of it.)
        if chart::short_of(player, who, from, at)?.is_some_and(|short| short > TOOL_SHORT) {
            log_info!(LOG, "{name}: no walk leads to {id}: left");
            player.story.explore.tools_left.insert(id.clone());
            player.story.explore.stood_by.entry(level.to_string()).or_default().insert(id);
            player.story.explore.tool = None;
            return Ok(Some(Step::Acted(format!("{name}: left what no walk leads to"))));
        }
        log_info!(LOG, "{name}: on to {id} ({:.0} m off), to try it", flat_distance(at, from));
        player.story.explore.tool = Some((id.clone(), Instant::now()));
    }
    if !travel::walk_up(player, who, &id, 2.5, 5.0, name)? {
        // (The travel has found no way on [LEVER_NO_WAY] steps running: the lever is left, not walked at for longer.)
        if player.travel.no_way >= LEVER_NO_WAY || travel::in_vain(player, who, &id) {
            // (No walk leads nearer: the party stood for TOOL_TIME before a lever across a drop, the standstill gave the
            // exploring up.)
            log_info!(LOG, "{name}: no walk leads nearer {id}: left");
            player.story.explore.tools_left.insert(id.clone());
            player.story.explore.stood_by.entry(level.to_string()).or_default().insert(id);
            player.story.explore.tool = None;
            player.story.explore.extra_failed(name);
            return Ok(Some(Step::Acted(format!("{name}: left a lever no walk leads to"))));
        }
        return Ok(Some(Step::Acted(format!("{name}: walking up to something to use"))));
    }
    player.story.explore.cut_off.0 = 0;
    // (One nobody has noticed is not there to be tried: the finds see to it once somebody does.)
    if player.bridge.is("IsInvisible", &id)? {
        player.story.explore.stood_by.entry(level.to_string()).or_default().insert(id);
        player.story.explore.tool = None;
        return Ok(None);
    }
    log_info!(LOG, "{name}: {who} uses {id}");
    player.bridge.use_item(who, &id, "bg3bot_tinker")?;
    player.travel.chart.lever_pulled();
    player.story.explore.stood_by.entry(level.to_string()).or_default().insert(id);
    player.story.explore.tool = None;
    Ok(Some(Step::Acted(format!("{name}: used something"))))
}

/// Whether `id`, which a check of the party's has just shown, is none for it to try: of what is left alone, or the walkthrough of this campaign works it still. (What only steps use that the
/// campaign goes by, the caches no quest leads to, is anybody's: the button of the powder stash was "the walkthrough's", and nobody ever pressed it, 2026-12-27.)
pub(crate) fn others_business(player: &Player, id: &str) -> bool {
    let name = id.to_lowercase();
    LEFT_ALONE.iter().any(|l| name.contains(l)) || MAIN_LINE.iter().any(|o| works(o, id) && (matches!(o.goal, Goal::UseEach(_)) || !urge::goes_by(player, o)))
}

/// Whether an objective of the story's line uses `id`, or rides or tries it: the walkthrough works it, at its time and as often as it
/// must. (The apothecary cellar's wall lever, pulled by its objective at 19:46, was tried by the exploring at 21:10, which shut the
/// bookcase again, 2026-12-18.)
fn the_line_s(id: &str) -> bool {
    MAIN_LINE.iter().any(|o| works(o, id))
}

/// Whether the objective `o` uses `id`, or rides or tries it.
fn works(o: &Objective, id: &str) -> bool {
    let one = |item: &str| same(item, id);
    match o.goal {
        Goal::Use(item) | Goal::UseOnce(item) | Goal::TryEach(item) => one(item),
        // (What is used in an order: three plaques were pressed out of it as they were noticed, 2026-12-25.)
        Goal::UseEach(items) => items.iter().any(|item| one(item)),
        Goal::Ride(lever, callers) => one(lever) || callers.iter().any(|c| one(c)),
        _ => false,
    }
}

/// Which of `ids` stand somewhere to be used, each with its place: not what lies in a pack or a chest (a thing carried
/// reads as lying where its carrier stands, and the party stood there "walking up" to it), and, unless `owned` ones are
/// wanted too, only what is nobody's. All in a few requests: one for each thing and question was a ten-second stand.
pub(super) fn standing(player: &Player, ids: &[String], owned: bool) -> Result<Vec<(String, Pos)>, BridgeError> {
    let mut found = Vec::new();
    let asks: Vec<Value> = ids
        .iter()
        .flat_map(|id| {
            [json!({ "query": "GetOwner", "args": [id, null] }), json!({ "query": "GetInventoryOwner", "args": [id, null] }), json!({ "query": "GetPosition", "args": [id, null, null, null] })]
        })
        .collect();
    let answers = player.bridge.batch(&asks)?;
    let args = |k: usize| answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.get("args")).and_then(Value::as_array);
    let somebody = |k: usize| args(k).and_then(|a| a.get(1)).and_then(Value::as_str).is_some_and(|o| !o.is_empty() && !o.starts_with("NULL_"));
    for (i, id) in ids.iter().enumerate() {
        let at = args(3 * i + 2).and_then(|a| Some([a.get(1)?.as_f64()?, a.get(2)?.as_f64()?, a.get(3)?.as_f64()?]));
        if let (false, Some(at)) = (somebody(3 * i + 1) || !owned && somebody(3 * i), at) {
            found.push((id.clone(), at));
        }
    }

    Ok(found)
}

/// How long after the steps were looked over they are not looked over again before a journey.
const LOOKED_OVER: Duration = Duration::from_secs(4);

/// Where everything is touched (the prologue's ship), a second look at the end of each pass `name`, about its own ground: the ground and the things no walk led to
/// are tried again (doors opened and ladders climbed since may lead to them now), once. None where nothing was left out, and the second time, when what was
/// never reached is told.
pub(super) fn look_again(player: &mut Player, level: &str, name: &str) -> Option<Step> {
    // (What came open since the steps were last looked over is asked for before the party goes elsewhere: the wall of the Masons' cellar was opened, the map taken out of it at once, and the
    // whole way back walked for the treasure map that lay twelve metres off, 2026-12-29.)
    if player.story.explore.nearness.far_off.is_some_and(|at| at.elapsed() > LOOKED_OVER) {
        player.story.explore.nearness.far_off = None;
        return Some(Step::Acted(format!("{name}: what can be done from here is looked over once more")));
    }
    if !super::super::loot::touch::everything_on(level) {
        return None;
    }
    // (A chest left for want of a walk and emptied since is no thing to go back to: a hundred metres were walked for one so, 2026-12-26.)
    let loot = &player.story.loot;
    let explorer = &mut player.story.explore;
    explorer.tools_left.retain(|id| !loot.is_emptied(id));
    let ground = explorer.tiles.iter().flat_map(|(_, all)| all).any(|t| explorer.unreached.1.contains(&t.key) && super::rooms::open(name, level, t.spot));
    let first = explorer.looked_again.insert(name.to_string());
    if !first || explorer.tools_left.is_empty() && !ground {
        if explorer.tools_left.is_empty() {
            return None;
        }
        log_info!(LOG, "{name}: never reached on a second look: {}", std::mem::take(&mut explorer.tools_left).into_iter().collect::<Vec<_>>().join(", "));
        return None;
    }
    log_info!(LOG, "{name}: a second look about: {} things and what ground no walk led to are tried again", explorer.tools_left.len());
    explorer.unreached.1.clear();
    explorer.failed.remove(level);
    if let Some(stood) = explorer.stood_by.get_mut(level) {
        for id in &explorer.tools_left {
            stood.remove(id);
        }
    }
    explorer.tools_left.clear();
    explorer.cut_off = (0, None);
    player.story.loot.look_again();
    Some(Step::Acted(format!("{name}: a second look about")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wheel_of_cheese_is_no_wheel_to_turn() {
        assert!(a_tool("S_LOW_CargoDoor_InsideLever") && a_tool("PUZ_GEN_Button_A"));
        for thing in ["CONS_GEN_Food_Cheese_Wheel_A", "DEC_GEN_Wheelbarrow_A", "TOOL_Smith_Whetstone_Wheel_A", "BOOK_LOW_BaldursMouth_SwitchToAutomatedPrinting", "S_Lever_PortalActivation_VFXHelper"]
        {
            assert!(!a_tool(thing), "{thing}");
        }
    }

    #[test]
    fn what_the_line_uses_is_not_tried_by_the_exploring() {
        assert!(the_line_s("S_SecretBookcaseLever_8f2afbad-fe57-4574-b8c2-6c0ae0bff0cf"), "the apothecary cellar's wall lever");
        assert!(the_line_s("SecretBookcaseLever_8f2afbad-fe57-4574-b8c2-6c0ae0bff0cf"), "by its GUID, whatever the file calls it");
        assert!(!the_line_s("S_UND_ArcaneTeleport_Button_00000000-0000-0000-0000-000000000000"));
    }
}
