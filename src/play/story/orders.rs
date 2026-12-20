//! The orders of an objective's goal: walking up and talking, using, taking or attacking, trying one after another,
//! exploring, hunting and travelling, one order at a time.

use super::strikes::{breach, cast_on, out_of_sight, shock, shoot, stand, strike, threshold, way_in, BLOW_EVERY, CAST_FROM, ON_THE_SPOT, STAND_NEAR, WEAPON_SHOT};
use super::*;
use crate::bridge::osi::Pos;

/// How many steps in a row a walk to the teleporter may find no way on before its objective is given up.
const NO_WAY_GIVE_UP: u32 = 12;
/// The Soft-Step trial's key (its name's prefix), its sliding wall, and how near the key the walk straight to it is made.
const SOFT_STEP_KEY_PREFIX: &str = "S_SHA_LightTrialGoalKey_";
/// The wall across the Soft-Step trial's dark way (opened by its button).
const SOFT_STEP_WALL: &str = "S_SHA_LightTrial_SecretSlidingWall_8b379499-f6c5-479a-9e2b-2e2b51868dde";
/// How near the Soft-Step key the party walks straight to it, once its wall is open.
const SOFT_STEP_REACH: f64 = 10.0;
/// The level's teleporter to the Mountain Pass (the plains' road to it): what a way the map does not show falls back on.
const ROAD_TELEPORTER: &str = "S_PLA_TeleporterToCrecheFromPlains_016525f4-0ddd-4cf1-85ab-3feaa6f6292a";

/// What the way to the objective is weighed by: what it is after, or the hunt's prey; for a platform ride, the call
/// stone nearest `who` (the lever lies on the platform, which may stand at the other end of its shaft: the Gauntlet's
/// disc, and every step below it, was given up so).
fn bound_of(player: &mut Player, who: &str, o: &Objective) -> Result<Option<String>, BridgeError> {
    if let Goal::Ride(_, calls) = o.goal {
        if let Some(call) = travel::call_stone(player, who, calls)? {
            return Ok(Some(call));
        }
    }
    Ok(target(&o.goal).map(str::to_string).or_else(|| player.story.hunt.prey().filter(|_| o.goal == Goal::Hunt && o.ground == Ground::Anywhere).map(str::to_string)))
}

/// How far what an objective walks to goes from where it stood for the way to it to be weighed anew, in metres.
const GONE_ELSEWHERE: f64 = 150.0;

/// What the objective walks to, where the way to it is to be weighed now (a walk, a journey first, or no way): once as the
/// objective is taken up, and again when it has gone elsewhere since. (Halsin stood by the shore as his talk was taken up and
/// went to camp with Thaniel a moment later: the party stood five minutes asking for a walk to a camp no walk leads to,
/// 2026-12-15.)
pub(super) fn bound_anew(player: &mut Player, who: &str, o: &Objective) -> Result<Option<String>, BridgeError> {
    let Some(bound) = bound_of(player, who, o)? else { return Ok(None) };
    let at = player.bridge.position(&bound)?;
    let stays = |was: &Option<Pos>| was.zip(at).is_none_or(|(was, at)| crate::bridge::osi::flat_distance(was, at) < GONE_ELSEWHERE);
    if player.story.reach_asked.as_ref().is_some_and(|(name, asked, was)| *name == o.name && *asked == bound && stays(was)) {
        return Ok(None);
    }
    player.story.reach_asked = Some((o.name, bound.clone(), at));
    Ok(Some(bound))
}

/// How long the way to camp, once asked, is given before it is asked again.
const CAMP_VISIT_EVERY: Duration = Duration::from_secs(10);
/// How far from the host, in metres, a member of the party the map shows no way to is stranded.
const STRANDED: f64 = 100.0;
/// How near the map's way to a member far off has to end for the member to be walked to rather than gathered by camp.
const STRANDED_SHORT: f64 = 30.0;
/// How long after a visit to camp the next one for a stranded member is made at the earliest.
const GATHER_EVERY: Duration = Duration::from_secs(120);
/// The steps played in the Nightsong's prison: no camp gathers the party there (the host came out of it at the pool alone, and the
/// three it had gathered stayed in the Shadowfell: the party was split for good, and the fight went on without its strongest).
const NOT_FROM_CAMP: [&str; 4] = ["refuse the necromancer the Nightsong", "kill the necromancer", "see the Nightsong freed", "leave the Shadowfell"];

/// Takes the party to camp where a member of it is stranded far off with no way to them (one stood on a rock of the
/// Shadowfell while the others travelled to Moonrise): the game brings all of the party to camp, and it leaves together.
pub(super) fn gather_at_camp(player: &mut Player, screen: &Screen, host: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    let busy = player.state.in_combat() || player.state.in_dialog() || player.state.in_camp(host) || screen.named("GoToCampItem").is_some_and(|n| n.enabled == Some(false));
    if busy || player.travel.solo || o.stays || NOT_FROM_CAMP.contains(&o.name) || player.story.camp_visit.is_some_and(|t| t.elapsed() < GATHER_EVERY) {
        return Ok(None);
    }
    for member in party(player)? {
        if same(&member, host) || player.bridge.hitpoints(&member)? == Some(0) || player.bridge.distance(&member, host)?.is_none_or(|d| d <= STRANDED) {
            continue;
        }
        let (Some(from), Some(to)) = (player.bridge.position(host)?, player.bridge.position(&member)?) else { continue };
        // (Nor one who has a way of its own to the host, through a door that leads one way: it comes over. Nor one the camp did not gather.)
        let joined = |short: Option<f64>| short.is_some_and(|short| short <= STRANDED_SHORT);
        if joined(super::chart::short_of(player, host, from, to)?) || joined(super::chart::short_of(player, &member, to, from)?) || upkeep::camp::left_out(player, &member) {
            continue;
        }
        if upkeep::click(player, screen, "GoToCampItem")? {
            log_warning!(LOG, "{member} is stranded, no way to them from here: to camp, which gathers the party");
            player.story.camp_visit = Some(Instant::now());
            player.travel.walk = None;
            return Ok(Some(Step::Acted("to camp to gather the party".into())));
        }
    }
    Ok(None)
}

/// Fetches what the objective takes out of the camp's chest, where it was sent with the party's spare things (the Spear
/// of Night once lay there for good): the party goes to camp, where it is taken out, and the camp is left again as after
/// a night. None where it does not lie there.
pub(super) fn from_the_camp(player: &mut Player, screen: &Screen, host: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    let Goal::Take(item) = o.goal else { return Ok(None) };
    let named = |player: &mut Player, query: &str, of: &str| -> Result<Option<String>, BridgeError> {
        Ok(player.bridge.query(query, &[serde_json::json!(of), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(serde_json::Value::as_str).map(str::to_string)))
    };
    let Some(holder) = named(player, "GetInventoryOwner", item)?.filter(|h| !h.is_empty() && !h.starts_with("NULL_")) else { return Ok(None) };
    if !named(player, "GetTemplate", &holder)?.is_some_and(|t| t.contains("CampChest")) || player.state.in_combat() || player.state.in_dialog() {
        return Ok(None);
    }
    if player.state.in_camp(host) {
        log_info!(LOG, "{}: {host} takes {item} out of the camp's chest", o.name);
        player.bridge.call("ToInventory", &[serde_json::json!(item), serde_json::json!(host), serde_json::json!(1), serde_json::json!(1), serde_json::json!(1)])?;
        return Ok(Some(Step::Acted(format!("{}: taken out of the camp's chest", o.name))));
    }
    if player.story.camp_visit.is_some_and(|t| t.elapsed() < CAMP_VISIT_EVERY) {
        return Ok(Some(Step::Waited(format!("{}: on the way to the camp's chest", o.name))));
    }
    player.story.camp_visit = Some(Instant::now());
    if upkeep::click(player, screen, "GoToCampItem")? {
        log_info!(LOG, "{}: to camp for {item}, which lies in its chest", o.name);
        player.travel.walk = None;
        return Ok(Some(Step::Acted(format!("{}: to camp", o.name))));
    }
    Ok(None)
}

/// How near the object of a [`Goal::Camp`] the party goes to camp from, in metres.
const CAMP_FROM: f64 = 8.0;
/// How often the party goes to camp for a [`Goal::Camp`] that does not come about before it is given up.
const CAMPED: u32 = 2;

/// Goes to camp from where the objective wants it gone to from ([`Goal::Camp`]), once the party stands there together: the
/// camp is left again as after a night. The step, or None when it is not time for it.
pub(super) fn camp_here(player: &mut Player, screen: &Screen, host: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    let Goal::Camp(spot) = o.goal else { return Ok(None) };
    let busy = player.state.in_combat() || player.state.in_dialog() || player.state.in_camp(host);
    if busy || player.story.camp_visit.is_some_and(|t| t.elapsed() < CAMP_VISIT_EVERY) || !player.bridge.distance(host, spot)?.is_some_and(|d| d <= CAMP_FROM) {
        return Ok(None);
    }
    if !travel::together(player, host) {
        return Ok(Some(Step::Waited(format!("{}: waiting for the party to gather", o.name))));
    }
    let times = if player.story.uses.0 == o.name { player.story.uses.1 + 1 } else { 1 };
    if times > CAMPED {
        log_info!(LOG, "{}: to camp {CAMPED} times from here and it was another camp: given up", o.name);
        player.story.give_up(o.name);
        return Ok(Some(Step::Acted(format!("gave up on {}", o.name))));
    }
    if upkeep::click(player, screen, "GoToCampItem")? {
        log_info!(LOG, "{}: to camp from here", o.name);
        player.story.uses = (o.name, times);
        player.story.camp_visit = Some(Instant::now());
        player.travel.walk = None;
        return Ok(Some(Step::Acted(format!("{}: to camp", o.name))));
    }
    Ok(None)
}

/// How often the party goes to camp for one objective's talk with somebody waiting there.
const CAMP_TALKS: usize = 2;
/// How far off a companion out of the party stands for it to be taken as waiting in camp (each level's camp lies off
/// its map, hundreds of metres from any ground of it), in metres.
const IN_CAMP_FAR: f64 = 300.0;

/// How long a way to what the main line asks for next is looked for again before it is left, in the game's time, and the
/// least and the most of it (fifteen seconds of the bot's own at eight times the game's pace were two minutes of the game's:
/// the party stood through them before each of the Lower City's targets behind a locked door, 2026-12-15).
const WAY_OPENS_GAME: (f64, f64, f64) = (15.0, 1.5, 15.0);

/// Set on everybody who is in the party's camp (the duke, Dame Aylin, as well as the companions).
const IN_CAMP: &str = "CAMP_GLO_State_InCamp_161b7223-039d-4ebe-986f-1dcd9a66733f";

/// No walk comes near `bound`, the objective's target: where it is somebody waiting in camp (Halsin
/// there with Thaniel after his portal), the party goes to camp, where whoever has something to say is heard (see
/// `upkeep`), at most [`CAMP_TALKS`] times; else the objective is left.
pub(super) fn no_walk(player: &mut Player, screen: &Screen, host: &str, o: &Objective, bound: &str) -> Result<Step, BridgeError> {
    let companion = crate::play::party::camp_candidates(host).iter().any(|c| same(c, bound)) || player.bridge.flag(IN_CAMP, bound)?;
    let far = player.bridge.distance(host, bound)?.is_none_or(|d| d > IN_CAMP_FAR);
    let tries = player.story.camp_talks.iter().filter(|n| **n == o.name).count();
    if companion && far && tries < CAMP_TALKS && !player.bridge.in_party(bound)? && !player.state.in_camp(host) && upkeep::click(player, screen, "GoToCampItem")? {
        log_info!(LOG, "{}: {bound} waits in camp: to camp, to hear it", o.name);
        player.story.camp_talks.push(o.name);
        player.story.camp_visit = Some(Instant::now());
        player.travel.walk = None;
        return Ok(Step::Acted(format!("{}: to camp", o.name)));
    }
    // (A way the story has just opened is not there at once: Wyrm's Rock's drawbridge was still on its way down when the way
    // over it was asked for, and the coronation was given up two seconds after the party had been let in to it.)
    let opens = at_speed(player, WAY_OPENS_GAME);
    if !o.optional && player.story.current.is_some_and(|(name, since)| name == o.name && since.elapsed() < opens) {
        chart::passages::gaps_anew(player);
        player.travel.forget_ways();
        player.story.waypoints.forget_walks();
        player.story.reach_asked = None;
        return Ok(Step::Waited(format!("{}: no way there yet: looking again", o.name)));
    }
    log_warning!(LOG, "{}: no walk comes near {bound}, from here or from any waypoint found: left", o.name);
    player.story.give_up(o.name);
    Ok(Step::Acted(format!("gave up on {}", o.name)))
}

/// How near in camp the one the party came to hear stands to be walked up to, in metres.
const CAMP_NEAR: f64 = 60.0;
/// How near a talk is begun from.
const TALK_FROM: f64 = 4.5;

/// In camp, the one the party came to hear (see [`no_walk`]) is walked up to and talked to, whether or not it shows
/// it has something to say (Halsin back from his portal showed nothing, and the party left camp unheard): at most
/// [`CAMP_TALKS`] talks for the objective. The step, if one was taken.
pub(super) fn camp_talk(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    let Some(o) = player.story.current() else { return Ok(None) };
    let Goal::Talk(target) = o.goal else { return Ok(None) };
    let times = player.story.camp_talks.iter().filter(|n| **n == o.name).count();
    if times == 0 || times > CAMP_TALKS * 2 || player.state.in_dialog() || !player.bridge.distance(host, target)?.is_some_and(|d| d < CAMP_NEAR) {
        return Ok(None);
    }
    if !travel::walk_up(player, host, target, TALK_NEAR, TALK_FROM, o.name)? {
        return Ok(Some(Step::Acted(format!("{}: walking up to {target} in camp", o.name))));
    }
    log_info!(LOG, "{}: talking to {target} in camp", o.name);
    player.story.camp_talks.push(o.name);
    player.bridge.talk(target, host)?;
    Ok(Some(Step::Acted(format!("{}: talked to {target} in camp", o.name))))
}

/// How long an order other than a walk is given before it is given again, in the game's time (a use, a talk, a blow: four
/// seconds of it: a lever's pull, a blow's swing), and the least and the most of that in the bot's own time.
const REORDER_GAME: (f64, f64, f64) = (4.0, 0.4, 3.0);
/// How long after the game told a use was over the next order waits, in the game's time, and the least and the most of it.
const AFTER_USE_GAME: (f64, f64, f64) = (2.0, 0.15, 0.9);
/// How soon the story looks again after an order that told the game nothing (a way not found, a wait for a companion).
const NOTHING_ORDERED: Duration = Duration::from_millis(400);

/// A wait of `game` seconds of the game's time (its least and most in the bot's own), at the speed the game runs at now.
pub(crate) fn at_speed(player: &Player, (game, least, most): (f64, f64, f64)) -> Duration {
    Duration::from_secs_f64((game / player.speed.max(1.0)).clamp(least, most))
}

/// How long an order under way is given before it is given again: at ten times the game's pace a use is over in a tenth of
/// the time, and the three seconds that suited three times stood the party after every lever (the user, 2026-12-14: "further
/// reduce delay between movements and actions").
pub(super) fn reorder(player: &Player) -> Duration {
    at_speed(player, REORDER_GAME)
}

/// How long after a use the game told over the next order waits.
pub(super) fn after_use(player: &Player) -> Duration {
    at_speed(player, AFTER_USE_GAME)
}

/// Orders `who` towards the objective's goal (one order; the engine carries it out over the next moments). An order that
/// told the game nothing (no way found, somebody waited for) is none under way: the story looks again in a moment, not
/// after the time an order is given (a thousand seconds of six hours' play were stood so, by the idle watch's count).
pub fn order(player: &mut Player, who: &str, o: &Objective) -> Result<Step, BridgeError> {
    let began = Instant::now();
    let step = ordered(player, who, o)?;
    if player.bridge.last_deed().is_none_or(|last| last < began) && player.story.last_order.is_some_and(|t| t >= began) {
        player.story.last_order = Instant::now().checked_sub(reorder(player).saturating_sub(NOTHING_ORDERED));
    }
    Ok(step)
}

/// The order itself (see [`order`]).
fn ordered(player: &mut Player, who: &str, o: &Objective) -> Result<Step, BridgeError> {
    // (Not an order of the step into the pool is given while Minthara is not saved, whoever took it up: the user's hard rule, 2026-12-20.)
    if super::explore::areas::gate::pool_barred(player, o.name)? {
        return Ok(Step::Waited(format!("{}: not to the pool yet (Minthara, the captives, level 8)", o.name)));
    }
    player.story.last_order = Some(Instant::now());
    // (Fast travel barred where the party stands, and what is pursued far off: out from under the bar first.)
    if let Some(step) = waypoint::out_from_under(player, who, o)? {
        return Ok(step);
    }
    if o.rested && player.story.saved_for != Some(o.name) && !player.state.in_combat() {
        // A hard fight ahead: the game is kept at its door (some way off: what waits there may come out to meet
        // the party), so that the fight lost is taken up again from here and not from a land away.
        if let Some(d) = target(&o.goal).map(|t| player.bridge.distance(who, t)).transpose()?.flatten().filter(|d| *d <= DOOR) {
            player.story.saved_for = Some(o.name);
            log_info!(LOG, "{}: a hard fight ahead ({d:.0} m off): saving the game (quicksave)", o.name);
            player.save()?;
        }
    }
    // (And gone into together: the host met Orpheus's royal guard alone, two of the party 43 m behind it on another rock.)
    if o.rested && !player.travel.solo && o.unseen.is_empty() && !player.state.in_combat() && !player.state.in_dialog() {
        if let Some(at) = target(&o.goal) {
            if player.bridge.distance(who, at)?.is_some_and(|d| d <= DOOR) {
                if let Some(step) = travel::muster(player, who, o.name)? {
                    return Ok(step);
                }
            }
        }
    }
    match o.goal {
        Goal::Use(_) if matches!(o.done, Done::InParty(c) if player.bridge.distance(who, c)?.is_some_and(|d| d < REJOIN) && !player.bridge.is("IsInvisible", c)?) => {
            // A companion met before and left behind (in camp): asked to come along again. (One not met yet may
            // stand right here unseen, as Gale does inside his portal until the shrine is used: that one is no one
            // to ask.)
            let Done::InParty(c) = o.done else { return Ok(Step::Waited("no companion".into())) };
            if player.state.in_dialog() || player.story.dialog_seen.is_some_and(|t| t.elapsed() < Duration::from_secs(6)) {
                return Ok(Step::Waited("a dialog is running or just ended".into()));
            }
            if travel::walk_up(player, who, c, TALK_NEAR, TALK_RANGE, o.name)? {
                log_info!(LOG, "{}: asking {c} to come along again", o.name);
                player.bridge.talk(c, who)?;
            }
        }
        Goal::Use(item) | Goal::UseOnce(item) => {
            // What the party carries is used out of the pack of whoever has it (a bell rung, a potion drunk).
            let holder = player.bridge.query("GetInventoryOwner", &[serde_json::json!(item), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(serde_json::Value::as_str).map(str::to_string));
            if let Some(holder) = holder.filter(|h| !h.is_empty() && !h.starts_with("NULL_")) {
                if player.bridge.in_party(&holder)? {
                    if player.state.in_dialog() || player.story.dialog_seen.is_some_and(|t| t.elapsed() < Duration::from_secs(6)) {
                        return Ok(Step::Waited("a dialog is running or just ended".into()));
                    }
                    log_info!(LOG, "{}: {holder} uses {item} out of its pack", o.name);
                    if !crate::play::combat::kit::read_out(player, &holder, item)? {
                        player.bridge.use_item(&holder, item, "bg3bot_use")?;
                    }
                    player.story.last_order = Some(Instant::now());
                    used(player, o);
                    return Ok(Step::Acted(o.name.to_string()));
                }
            }
            if o.anyone {
                if let Some((step, now)) = travel::by_nearest(player, who, item, o.name)? {
                    if now {
                        used(player, o);
                    }
                    return Ok(step);
                }
            }
            // (Sent to use it, the character is on its way by the engine's own path still, round a stair to the hatch behind it:
            // no walk is ordered over that. One was, two seconds on: the hatch took all four down into the Elfsong's cellar, and
            // the walk, carried out from there, led the host back up its stairs, out of the fight the other three were in.)
            if player.story.uses.0 == o.name && player.story.used_at.is_some_and(|t| t.elapsed() < USE_ANSWERS && player.state.use_over.is_none_or(|over| over < t)) {
                return Ok(Step::Waited(format!("{}: on the way to use it", o.name)));
            }
            // The character walks right up to the item first, as a player's does (the engine's use reaches it from
            // where the character stands).
            if travel::walk_up(player, who, item, USE_NEAR, o.reach.max(USE_RANGE), o.name)? {
                if !player.travel.solo && o.unseen.is_empty() && o.in_combat.is_none() && !travel::together(player, who) {
                    // (A door or a device may lead elsewhere: used with the party gathered, not ahead of it. In a
                    // fight it is used by whoever's turn finds them at it, and where the walker was parted from the
                    // others on purpose nobody is waited for.)
                    // (Looked at again in a moment: used as soon as the last one is there, not three seconds after.)
                    travel::look_again(player);
                    return Ok(Step::Waited(format!("{}: waiting for the party to gather", o.name)));
                }
                if let Some(step) = super::chart::unlock_to_use(player, who, item, o.name)? {
                    return Ok(step);
                }
                // (A place left by a door is left with the party beside the host: the camp's, taken alone, was a fight of one against all.)
                if o.passage && !player.travel.solo && o.unseen.is_empty() && o.in_combat.is_none() && !super::chart::passages::gathered(player, who, item)? {
                    return Ok(Step::Waited(format!("{}: waiting for the others beside it", o.name)));
                }
                // (What was used a moment ago is given time to answer: a button pressed again each second slid a
                // wall open and shut and open.)
                let answers = if o.name.contains("wall") { WALL_ANSWERS } else { USE_ANSWERS };
                if player.story.uses.0 == o.name && player.story.used_at.is_some_and(|t| t.elapsed() < answers) {
                    return Ok(Step::Waited(format!("{}: used", o.name)));
                }
                log_info!(LOG, "{}: {who} uses {item}", o.name);
                // (The brain stem asks the same before the party climbs it to the last battle: it was declined twice, 2026-12-17.)
                if o.done.leaves() || item.contains("Teleporter") || item.contains("Portal") || item.contains("EntranceHelper") || item.contains("BrainStemClimb") {
                    // A level's exit asks whether the party is ready to go: the bot is.
                    player.asked = Some(Instant::now());
                }
                player.bridge.use_item(who, item, "bg3bot_use")?;
                used(player, o);
            }
        }
        Goal::Talk(npc) => {
            if player.state.in_dialog() || player.story.dialog_seen.is_some_and(|t| t.elapsed() < Duration::from_secs(6)) {
                return Ok(Step::Waited("a dialog is running or just ended".into()));
            }
            // (A side talk with one who is not on the stage (a kid the hideout keeps out of sight, one the story took away) is not
            // walked to: the walk and the stand there cost a minute and bring nothing.)
            if o.optional && !player.bridge.is("IsOnStage", npc).unwrap_or(true) {
                log_info!(LOG, "{}: {npc} is not on the stage: given up", o.name);
                player.story.give_up_for_nothing(o.name);
                return Ok(Step::Acted(format!("gave up on {}", o.name)));
            }
            let d = player.bridge.distance(who, npc)?.unwrap_or(f64::MAX);
            // (What the objective wants cast before the talk is cast from a few steps off, then the host walks
            // right up.)
            if d <= TALK_RANGE {
                if let Some(step) = ward(player, o)? {
                    return Ok(step);
                }
                if o.wards.contains(&ASK_THE_DEAD) {
                    return ask_the_dead(player, o);
                }
                if let Some(step) = crate::play::dialog::checks::before_talk(player, who, npc, o)? {
                    return Ok(step);
                }
                // (A talk that turns on a roll is begun from a save made beside whoever it is with: a roll lost is taken back to
                // there. See below.)
                if rolled(o) {
                    if player.story.saved_for != Some(o.name) {
                        player.story.saved_for = Some(o.name);
                        log_info!(LOG, "{}: a roll ahead: saving the game (quicksave)", o.name);
                        player.save()?;
                        return Ok(Step::Acted(format!("{}: saved before the roll", o.name)));
                    }
                    if player.saved_at.is_some_and(|t| t.elapsed() < waypoint::AFTER_SAVE) {
                        return Ok(Step::Waited(format!("{}: the game is being saved", o.name)));
                    }
                }
                // (An animal is spoken to with the tongue of animals where the host can come by it: a spell it knows, a
                // potion it carries. The walkthrough's talks are the host's own.)
                if crate::play::talkers::animal(player, npc)? {
                    if let crate::play::talkers::Ready::First(step) = crate::play::talkers::ready_for_animal(player, &[who.to_string()])? {
                        return Ok(step);
                    }
                }
            }
            if travel::walk_up(player, who, npc, TALK_NEAR, TALK_RANGE, o.name)? {
                // (Asked a moment ago: the conversation is given time to begin.)
                if player.story.asked_to_talk.is_some_and(|t| t.elapsed() < TALK_BEGINS) {
                    return Ok(Step::Waited(format!("{}: asked to talk", o.name)));
                }
                if rolled(o) && player.story.talks == (o.name, 1) && player.undone < ROLLED_AGAIN {
                    // (The talk is over and the roll was lost: whoever it was with says no more.)
                    player.undone += 1;
                    player.story.talks = ("", 0);
                    log_info!(LOG, "{}: the roll was lost: loading the last save to try again (try {})", o.name, player.undone + 1);
                    player.reload = true;
                    return Ok(Step::Acted(format!("{}: taken back", o.name)));
                }
                // (An optional talk that does not bring the objective about is not asked for ever: a squirrel only one who
                // speaks with animals befriends was talked to for eight minutes.)
                let tries = if o.optional { TALK_TRIES } else { MAIN_TALK_TRIES };
                if player.story.talks.0 == o.name && player.story.talks.1 >= tries {
                    log_info!(LOG, "{}: talked to {tries} times and nothing came of it: given up", o.name);
                    player.story.give_up_for_nothing(o.name);
                    return Ok(Step::Acted(format!("gave up on {}", o.name)));
                }
                log_info!(LOG, "{}: talking to {npc}", o.name);
                let times = if player.story.talks.0 == o.name { player.story.talks.1 + 1 } else { 1 };
                player.story.talks = (o.name, times);
                player.story.asked_to_talk = Some(Instant::now());
                player.bridge.talk(npc, who)?;
            }
        }
        // (Beside it already: the going to camp is [`camp_here`]'s, once the party is together.)
        Goal::Camp(spot) => {
            if player.bridge.distance(who, spot)?.is_some_and(|d| d <= CAMP_FROM) {
                return Ok(Step::Waited(format!("{}: going to camp from here", o.name)));
            }
            travel::hop(player, who, spot, o.name)?;
        }
        Goal::Reach(obj, near) => {
            // (Already by them: waited with them (one led out of a burning house), not ordered to walk where one stands.)
            if player.bridge.distance(who, obj)?.is_some_and(|d| d <= near) {
                return Ok(stalled(player, o).unwrap_or_else(|| Step::Waited(format!("{}: by them", o.name))));
            }
            travel::hop(player, who, obj, o.name)?;
        }
        Goal::Stand(spot, towards) => {
            if player.bridge.distance(who, spot)?.is_none_or(|d| d > ON_SPOT) {
                travel::hop(player, who, spot, o.name)?;
            } else {
                // (Turned that way on coming to stand, and again now and then: the walk there and a spell cast leave one turned any way.)
                if !matches!(player.story.sequence, Some((name, _, at)) if name == o.name && at.elapsed() < TURN_EVERY) {
                    player.bridge.call("SteerTo", &[who.into(), towards.into(), 1.into()])?;
                    player.story.sequence = Some((o.name, 0, Instant::now()));
                }
                return Ok(stalled(player, o).unwrap_or_else(|| Step::Waited(format!("{}: standing there", o.name))));
            }
        }
        Goal::UseEach(items) => {
            let (used, since) = match player.story.sequence {
                Some((name, used, since)) if name == o.name => (used, since),
                _ => (0, Instant::now() - SEQUENCE_STEP),
            };
            if since.elapsed() < SEQUENCE_STEP {
                return Ok(Step::Waited(format!("{}: the last one is settling", o.name)));
            }
            let Some(&item) = items.get(used) else {
                // All used and the objective not done (a wrong start, a use that did not take): once more from the first.
                if since.elapsed() > SEQUENCE_AGAIN {
                    // (A side puzzle started from where somebody left it is not solved by the same turns again.)
                    if o.optional {
                        log_info!(LOG, "{}: all used and nothing came of it: given up", o.name);
                        player.story.give_up(o.name);
                        return Ok(Step::Acted(format!("gave up on {}", o.name)));
                    }
                    log_info!(LOG, "{}: all used and nothing came of it: once more from the first", o.name);
                    player.story.sequence = Some((o.name, 0, Instant::now() - SEQUENCE_STEP));
                }
                return Ok(Step::Waited(format!("{}: all used", o.name)));
            };
            player.story.sequence = Some((o.name, used, since));
            if travel::walk_up(player, who, item, USE_NEAR, USE_RANGE, o.name)? {
                log_info!(LOG, "{}: {who} uses {item} ({} of {})", o.name, used + 1, items.len());
                player.bridge.use_item(who, item, "bg3bot_use")?;
                player.story.sequence = Some((o.name, used + 1, Instant::now()));
                // (A use is no standing still: the moon disks' turns were given up at the fourth of seven, the host "stood" at them.)
                player.story.used_at = Some(Instant::now());
            }
        }
        Goal::TryEach(item) => {
            let (tried, since) = match player.story.sequence {
                Some((name, tried, since)) if name == o.name => (tried, since),
                _ => (0, Instant::now() - TRY_STEP),
            };
            if since.elapsed() < TRY_STEP || player.state.in_dialog() {
                return Ok(Step::Waited(format!("{}: the last try is settling", o.name)));
            }
            let members = crate::play::dialog::checks::try_order(player, o.name, tried)?;
            let Some(member) = members.get(tried) else {
                player.story.sequence = None;
                if player.undone < TRY_AGAIN {
                    // Every roll failed: taken back, as a player loads the save before it and tries again.
                    player.undone += 1;
                    log_info!(LOG, "{}: everybody has tried, and nothing came of it: loading the last save to try again (try {})", o.name, player.undone + 1);
                    player.reload = true;
                    return Ok(Step::Acted(format!("{}: taken back", o.name)));
                }
                log_info!(LOG, "{}: everybody has tried, and nothing came of it: given up", o.name);
                player.story.give_up_for_nothing(o.name);
                return Ok(Step::Acted(format!("gave up on {}", o.name)));
            };
            player.story.sequence = Some((o.name, tried, since));
            // (Whoever's try it is walks right up to it first.)
            if !travel::walk_up(player, member, item, USE_NEAR, USE_RANGE, o.name)? {
                return Ok(Step::Acted(format!("{}: walking up", o.name)));
            }
            if let Some(guide) = guidance(player, member, &members)? {
                // (A cleric's guidance first: a die more on the roll.)
                log_info!(LOG, "{}: {guide} guides {member}", o.name);
                player.bridge.use_spell(&guide, GUIDANCE.0, member)?;
                player.story.sequence = Some((o.name, tried, Instant::now() - TRY_STEP + GUIDANCE_TIME));
            } else {
                log_info!(LOG, "{}: {member} tries {item} ({} of {})", o.name, tried + 1, members.len());
                player.bridge.use_item(member, item, "bg3bot_use")?;
                player.story.sequence = Some((o.name, tried + 1, Instant::now()));
            }
        }
        Goal::Ride(lever, calls) => {
            if let Some(step) = travel::ride(player, who, o, lever, calls)? {
                return Ok(step);
            }
        }
        Goal::Socket(altar, gems, count) => {
            if let Some(step) = gear::socket(player, who, o.name, altar, gems, count)? {
                return Ok(step);
            }
            // (Gems the party never gets (the one in a pocket nobody reaches) left the step waiting for ever: given up once it
            // has lasted [`SOCKET_SHORT_FOR`].)
            if player.story.current.is_some_and(|(name, since)| name == o.name && since.elapsed() > SOCKET_SHORT_FOR) {
                log_info!(LOG, "{}: the altar still lacks its gems after {} s: given up", o.name, SOCKET_SHORT_FOR.as_secs());
                player.story.give_up(o.name);
                return Ok(Step::Acted(format!("gave up on {}", o.name)));
            }
        }
        Goal::Lay(things) => return gear::lay_out(player, who, o.name, things),
        Goal::Specimens(holder) => return super::loot::jars::out_of(player, who, holder, o.name),
        Goal::Take(item) => {
            // Where it is: lying in the world, or in something (a body, a chest), which is walked up to instead.
            let holder = player.bridge.query("GetInventoryOwner", &[serde_json::json!(item), serde_json::Value::Null])?.and_then(|a| a.get(1).and_then(serde_json::Value::as_str).map(str::to_string));
            let holder = holder.filter(|h| !h.is_empty() && !h.starts_with("NULL_"));
            // (A shadow that watches the item is waited out: the party seen by it is sent back to the start of its walk.)
            // (The Soft-Step key is saved for before it is walked to: a game lost on the way (a graphics crash) would lose it.)
            if item.starts_with(SOFT_STEP_KEY_PREFIX) && player.story.saved_for != Some(o.name) {
                player.story.saved_for = Some(o.name);
                log_info!(LOG, "{}: saving the game before the key is walked to", o.name);
                player.save()?;
            }
            // (Waited for at most SHADOW_PATIENCE: a shadow that stays by the item stays for good, and the party goes on hidden.)
            let patient = player.story.current.is_some_and(|(name, since)| name == o.name && since.elapsed() > SHADOW_PATIENCE);
            if holder.is_none() && !patient {
                if let Some(at) = player.bridge.position(item)? {
                    if super::chart::shadow_near(player, at)? {
                        return Ok(waiting_for_it(player, o, "a shadow watches it"));
                    }
                }
            }
            match holder {
                Some(holder) if player.bridge.in_party(&holder)? => return Ok(waiting_for_it(player, o, "the party has it")),
                Some(holder) if !travel::walk_up(player, who, &holder, USE_NEAR, TAKE_RANGE, o.name)? => {}
                Some(holder) => {
                    log_info!(LOG, "{}: {who} takes {item} out of {holder}", o.name);
                    player.bridge.call("ToInventory", &[serde_json::json!(item), serde_json::json!(who), serde_json::json!(1), serde_json::json!(1), serde_json::json!(1)])?;
                }
                // (What is not there to see is not there to take: a prize the story has yet to bring forth.)
                None if !player.bridge.is("IsOnStage", item)? => return Ok(waiting_for_it(player, o, "it is not there")),
                // (The Soft-Step trial's key, on the table behind its sliding wall: once the wall is open the map still shows it
                // shut, and the way to the key ends short of it. The key is walked to straight, the engine having its way through.)
                None if item.starts_with(SOFT_STEP_KEY_PREFIX)
                    && player.bridge.is("IsOpened", SOFT_STEP_WALL)?
                    && player.bridge.distance(who, item)?.is_some_and(|d| d < SOFT_STEP_REACH.max(25.0))
                    && !travel::walk_up(player, who, item, USE_NEAR, TAKE_RANGE, o.name)? =>
                {
                    if let Some(at) = player.bridge.position(item)? {
                        travel::walk_to(player, who, at, "bg3bot_take")?;
                    }
                }
                None => {
                    if let Some(step) = super::loot::jars::pick_up(player, who, item, o.name)? {
                        return Ok(step);
                    }
                }
            }
        }
        Goal::Travel(place) => {
            if !player.travel.solo && !travel::together(player, who) {
                travel::look_again(player);
                return Ok(Step::Waited(format!("{}: waiting for the party to gather", o.name)));
            }
            if player.story.waypoints.missing(place) {
                // (A waypoint the map does not show (never found in this playthrough) cannot be travelled to, and the wait
                // for it never ends: the level's teleporter, the road to the Mountain Pass, is walked to and used instead.)
                // (Out of the wilderness there is no such teleporter: from the cursed lands after Ketheric's fall the map lists
                // no land of the first act, and the journey there is given up at once.)
                if player.travel.no_way >= NO_WAY_GIVE_UP || o.level != "WLD_Main_A" {
                    // (A road no walk of the map finds, tried again and again, is given up as a walk that leads nowhere is:
                    // the story goes on by its other objectives instead of standing here.)
                    log_info!(LOG, "{}: no way to {place} or its teleporter in {} tries: given up", o.name, NO_WAY_GIVE_UP);
                    player.travel.no_way = 0;
                    player.story.give_up(o.name);
                    return Ok(Step::Acted(format!("gave up on {}", o.name)));
                }
                return ordered(player, who, &Objective { goal: Goal::Use(ROAD_TELEPORTER), ..*o });
            }
            // (Barred where the party stands, the journey is begun a walk away: the party stood at the towers' gate, barred,
            // until the journey was given up.)
            if let Some(step) = waypoint::walk_clear(player, who, o.name)? {
                return Ok(step);
            }
            return Ok(match waypoint::travel(player, place) {
                true => Step::Acted(format!("{}: travelling to {place} by the map", o.name)),
                false => Step::Waited(format!("{}: the travel to {place} is under way or was refused", o.name)),
            });
        }
        // (The nights are the upkeep's to rest: nothing is ordered meanwhile. No more than a few: what they do not bring, more
        // do not either, and each is forty of the camp's supplies.)
        Goal::Nights => {
            let rested = u32::try_from(player.state.rests_ended).unwrap_or(0);
            if player.story.uses.0 != o.name {
                player.story.uses = (o.name, rested);
            } else if rested.saturating_sub(player.story.uses.1) >= NIGHTS_MOST {
                log_info!(LOG, "{}: {NIGHTS_MOST} nights rested and it has not come: given up", o.name);
                player.story.give_up(o.name);
            }
            return Ok(Step::Waited(format!("{}: a night's rest is asked for", o.name)));
        }
        Goal::Explore => {
            // (The game's areas not set foot in first, the nearest first: the user's rule of 2026-12-14. Then the ground.)
            if let Some(step) = explore::areas::order(player, who, o.name)? {
                return Ok(step);
            }
            if !explore::focus::only(o.name) && super::walkthrough::progress::gone_over(player, o.level) {
                log_info!(LOG, "{}: back here only for the areas not set foot in: none is left that a way leads into", o.name);
            } else {
                if let Some(step) = explore::order(player, who, o.name)? {
                    return Ok(step);
                }
                let (seen, all, unreached) = player.story.explore.coverage(o.level).unwrap_or_default();
                log_info!(LOG, "{}: all of it seen that a walk leads to ({seen} of its {all} spots; {unreached} no walk got to)", o.name);
            }
            player.story.give_up(o.name);
        }
        Goal::Shop(shops) => {
            if let Some(step) = crate::play::trade::tour::order(player, who, o.name, shops)? {
                return Ok(step);
            }
            player.story.give_up(o.name);
        }
        Goal::Hunt => {
            if !super::walkthrough::progress::revisiting(player, o.level) || super::walkthrough::progress::farming(player, o.level) {
                if let Some(step) = hunt::order(player, who, o.name)? {
                    return Ok(step);
                }
            }
            log_info!(LOG, "{}: no prey left that the party can take on: moving on", o.name);
            player.story.give_up(o.name);
        }
        Goal::Shock(struck) => return shock(player, who, o, struck),
        Goal::Cast(spell, obj) => {
            if travel::walk_up(player, who, obj, CAST_FROM, CAST_FROM, o.name)? {
                return cast_on(player, o, spell, obj);
            }
        }
        // (What is struck from one spot only: the journey to it as to anything, then the spot, then the shot.)
        Goal::Attack(obj) if stand(obj).is_some() && player.bridge.distance(who, obj)?.unwrap_or(f64::MAX) > STAND_NEAR => {
            travel::hop(player, who, obj, o.name)?;
        }
        Goal::Attack(obj) if stand(obj).is_some() => {
            let (Some(from), Some(spot)) = (player.bridge.position(who)?, stand(obj)) else { return Ok(Step::Waited(format!("{}: nowhere yet", o.name))) };
            if flat_distance(from, spot) > ON_THE_SPOT || (from[1] - spot[1]).abs() > 2.0 {
                let towards = format!("the spot to strike {obj} from");
                player.travel.heading(&towards, o.name);
                if super::chart::hop(player, who, from, spot, &towards, o.name)? != Some(true) {
                    travel::walk_to(player, who, spot, "bg3bot_stand")?;
                }
            } else if !player.bridge.use_spell_here(who, WEAPON_SHOT, obj)? {
                log_info!(LOG, "{}: {who} shoots at {obj} from its spot", o.name);
                player.bridge.attack(who, obj)?;
            } else {
                log_info!(LOG, "{}: {who} shoots at {obj} from its spot", o.name);
            }
        }
        // (A foe the story keeps dead till a hand is laid on it: Ansur's bones rise once somebody goes to search them, as a click on
        // them does. Fire bolts at the bones did nothing for a minute, and the dragon was given up, 2026-12-17.)
        Goal::Attack(obj) if player.bridge.is("IsCharacter", obj)? && player.bridge.is("IsDead", obj)? => {
            if travel::walk_up(player, who, obj, USE_NEAR, TAKE_RANGE, o.name)? {
                if !player.story.loot.opening() {
                    log_info!(LOG, "{}: {who} searches the body of {obj}, which the story wants beaten", o.name);
                }
                // (A body that is only to be searched, which nothing in the game tells of: done with once its window was worked through.)
                if !super::loot::open_body(player, who, obj)? && o.done == Done::GivenUp(o.name) {
                    player.story.give_up(o.name);
                }
                // (A body that its death does not make the objective done is searched for a minute, not for the length of the patience.)
                if super::strikes::dead_foe_left(player, o, obj) {
                    return Ok(Step::Acted(format!("gave up on {}", o.name)));
                }
                return Ok(Step::Acted(format!("{}: searching {obj}", o.name)));
            }
        }
        Goal::Attack(obj) if player.bridge.distance(who, obj)?.unwrap_or(f64::MAX) > ATTACK_RANGE => {
            // (What the objective wants cast before the fight is cast as the party comes near, short of where the
            // enemy sees it.)
            if player.bridge.distance(who, obj)?.unwrap_or(f64::MAX) < WARD_RANGE {
                if let Some(step) = ward(player, o)? {
                    return Ok(step);
                }
            }
            // (Where an explosive is to be laid by it, the party backs off to a spot it passed on the way in.)
            way_in(player, who, obj)?;
            travel::hop(player, who, obj, o.name)?;
        }
        Goal::Attack(obj) if o.unwatched => return super::loot::lock::break_open(player, who, obj, o.name),
        Goal::Attack(obj) if threshold(player, obj)?.is_some() => {
            // (Rubble only a heavy blow harms: broken from afar by a spell that harms nothing beside it.)
            let least = threshold(player, obj)?.unwrap_or_default();
            return breach(player, o, who, obj, least);
        }
        Goal::Attack(obj) => {
            if out_of_sight(player, who, obj)? && travel::hop(player, who, obj, o.name)? {
                return Ok(Step::Acted(format!("{}: walking into sight", o.name)));
            }
            // Out of reach (a hanging cage): a ranged cantrip the character knows, else a plain attack. A door, or
            // rubble in a way, is walked up to and struck (what burns cares nothing for a cantrip of fire).
            let reach = match (player.bridge.position(who)?, player.bridge.position(obj)?) {
                (Some(a), Some(b)) => flat_distance(a, b) < 2.0 && (a[1] - b[1]).abs() < 2.0,
                _ => false,
            };
            // (One to be knocked out is walked up to and struck by hand, never shot at: cantrips kill. The host stood ten metres off the drow for
            // minutes, "attacking" her, and the party cast spell after spell at her, 2026-12-18.)
            let spare = o.knock_out.iter().any(|k| crate::bridge::osi::same(k, obj));
            let struck = spare || obj.contains("Door") || obj.contains("_Obstruction_") || obj.contains("_CaveIn_");
            // (A blow under way is let land: a walk ordered meanwhile calls it off.)
            if player.story.shot.blow.is_some_and(|t| t.elapsed() < BLOW_EVERY.div_f64(player.speed.max(1.0))) {
                return Ok(Step::Waited(format!("{}: a blow is on its way", o.name)));
            }
            // (A big thing's middle is never nearer than its sides let: the blow's own order steps in the rest. The rubble before the
            // burning inn's door has its middle five metres in.)
            if struck && !reach && !travel::walk_up(player, who, obj, 1.5, 6.0, o.name)? {
                return Ok(Step::Acted(format!("{}: walking up", o.name)));
            }
            let mut ranged = None;
            if !reach && !struck {
                // (Whoever of the party knows one, the host first: a barbarian has none, and struck at the outpost's moonstone
                // nine metres overhead with an axe.)
                let casters: Vec<String> = std::iter::once(who.to_string()).chain(player.story.companions().into_iter().filter(|c| !crate::bridge::osi::same(c, who))).collect();
                'found: for spell in RANGED_CANTRIPS.into_iter().filter(|spell| !player.story.shot.useless(spell, obj)) {
                    for caster in &casters {
                        if (caster == who || player.bridge.in_party(caster)?) && player.bridge.has_spell(caster, spell)? {
                            ranged = Some((caster.clone(), spell));
                            break 'found;
                        }
                    }
                }
            }
            match ranged {
                Some((caster, spell)) => {
                    if let Some(step) = shoot(player, o, &caster, spell, obj)? {
                        return Ok(step);
                    }
                    // (One that does nothing to it: the next, else a blow.)
                    if player.story.shot.useless(spell, obj) {
                        return Ok(Step::Acted(format!("{}: {spell} left off", o.name)));
                    }
                    player.story.give_up(o.name);
                    return Ok(Step::Acted(format!("gave up on {}", o.name)));
                }
                None if !strike(player, o, who, obj)? => return Ok(Step::Acted(format!("gave up on {}", o.name))),
                None => {}
            }
        }
    }
    Ok(Step::Acted(o.name.to_string()))
}

/// How long a side matter is pursued before it is given up.
const OPTIONAL_TIME: Duration = Duration::from_secs(5 * 60);
/// How long a level is explored before the rest of it is left (the first act's lands hold some four hundred places of
/// a guide; a pass that brings little ends of itself long before this).
const EXPLORE_TIME: Duration = Duration::from_secs(3 * 3600);
/// How many nights are rested for what they are to bring before it is given up.
const NIGHTS_MOST: u32 = 6;
/// How long nights are rested for what they are to bring before it is given up (a night is half a minute; the cub's three come
/// behind every other scene the camp has waiting).
const NIGHTS_TIME: Duration = Duration::from_secs(20 * 60);
/// How long an objective may be pursued before it is given up.
const GIVE_UP: Duration = Duration::from_secs(1800);
/// How long a hunt is given its experience before the story goes on (a level of some thousands of experience is not
/// to be had from the prey about: the story's own quests give it faster, and the hunt is taken up again when nothing
/// else is left).
const HUNT_TIME: Duration = Duration::from_secs(20 * 60);
/// How long a hunt that grows the party to the level of the stage ahead is given: that level must be had (it ends of
/// itself, before this, when it finds no prey).
const GROW_TIME: Duration = Duration::from_secs(2 * 3600);

/// How long the objective may be pursued before it is given up.
pub(super) fn patience(o: &Objective) -> Duration {
    match o.goal {
        Goal::Hunt if matches!(o.done, Done::PartyLevel(_)) => GROW_TIME,
        Goal::Hunt | Goal::Shop(_) => HUNT_TIME,
        Goal::Explore => EXPLORE_TIME,
        Goal::Nights => NIGHTS_TIME,
        _ if o.optional => OPTIONAL_TIME,
        _ => GIVE_UP,
    }
}

/// How long the party stands by the target of an objective the story may stall on ([`Objective::stalls`]) before it has.
const STALLED: Duration = Duration::from_secs(12);
/// How near a spot one stands on it (metres).
const ON_SPOT: f64 = 0.8;
/// How often one who stands turned towards something is turned to it again.
const TURN_EVERY: Duration = Duration::from_secs(3);
/// How long a side matter is stood by on purpose with nothing coming of it, before it is left.
const WAITED_OUT: Duration = Duration::from_secs(60);
/// How long apart two looks at such a stand may lie for it to be the same one (a fight or a talk in between ends it).
const SAME_STAND: Duration = Duration::from_secs(3);
/// How many times a save from before such an objective is loaded before the objective is given up.
const STALL_LOADS: u32 = 4;

/// A stand by an objective's target.
#[derive(Debug, Clone, Default)]
pub(super) struct Stand {
    /// when it began, and when it was last looked at
    seen: Option<(Instant, Instant)>,
    /// how many saves were loaded for stalls of one objective, and its name
    loads: (&'static str, u32),
}

/// The party stands by the target of `o`: where the story may stall there and nothing has come of the stand for a while, a save
/// from before it is loaded, one further back from the second time on. The step, or None where the stand goes on.
fn stalled(player: &mut Player, o: &Objective) -> Option<Step> {
    let now = Instant::now();
    let since = player.story.stand.seen.filter(|(_, last)| last.elapsed() < SAME_STAND).map_or(now, |(since, _)| since);
    player.story.stand.seen = Some((since, now));
    // (A side matter stood by on purpose, and nothing has come of the stand for a minute: it is left, not stood by for good.)
    if !o.stalls && o.optional && o.stays && since.elapsed() >= WAITED_OUT {
        log_info!(LOG, "{}: nothing has come of standing here for {} s: given up", o.name, WAITED_OUT.as_secs());
        player.story.stand.seen = None;
        player.story.give_up(o.name);
        return Some(Step::Acted(format!("gave up on {}", o.name)));
    }
    if !o.stalls || since.elapsed() < STALLED {
        return None;
    }
    player.story.stand.seen = None;
    let loads = if player.story.stand.loads.0 == o.name { player.story.stand.loads.1 } else { 0 };
    player.story.stand.loads = (o.name, loads + 1);
    if loads >= STALL_LOADS {
        log_warning!(LOG, "{}: the story stalled {loads} times: given up", o.name);
        player.story.give_up(o.name);
        return Some(Step::Acted(format!("gave up on {}", o.name)));
    }
    log_warning!(LOG, "{}: nothing has come of standing here for {} s: the story has stalled: loading a save from before it ({} skipped)", o.name, STALLED.as_secs(), loads.saturating_sub(1));
    player.bad_saves = i64::from(loads.saturating_sub(1));
    player.reload = true;
    Some(Step::Acted(format!("{}: taken back", o.name)))
}

/// The objective's item was used: one used only once ([`Goal::UseOnce`]) is done with, whatever came of it.
fn used(player: &mut Player, o: &Objective) {
    let times = if player.story.uses.0 == o.name { player.story.uses.1 + 1 } else { 1 };
    player.story.uses = (o.name, times);
    player.story.used_at = Some(Instant::now());
    if matches!(o.goal, Goal::UseOnce(_)) {
        log_info!(LOG, "{}: used, and the story answers to it only once: done with", o.name);
        player.story.give_up(o.name);
    } else if o.optional && times >= USE_TRIES {
        log_info!(LOG, "{}: used {times} times and nothing came of it: given up", o.name);
        player.story.give_up_for_nothing(o.name);
    }
}

/// How many uses of an optional objective's item, with the objective not done after them, are all it is given.
const USE_TRIES: u32 = 4;
/// How long what an objective used is given to answer before it is used again.
const USE_ANSWERS: Duration = Duration::from_secs(4);
/// How long a wall's button is given to slide the wall: a wall moves for longer than a door swings, and a press again
/// while it moves slides it back.
const WALL_ANSWERS: Duration = Duration::from_secs(12);
/// How many talks an optional objective is given to come about (one that has nothing to say yet answers none: each
/// try stands the party a while).
const TALK_TRIES: u32 = 2;
/// How many a main one is (Cora Highberry thanked the party for five minutes on end, what was wanted of her long done, 2026-12-16).
const MAIN_TALK_TRIES: u32 = 12;
/// How long a conversation asked for is given to begin before it is asked for again.
const TALK_BEGINS: Duration = Duration::from_secs(4);

/// How many times a talk whose roll was lost is taken back before it is left (its checks together are won about two times in
/// five). (Three: where the save holds the answer given already, the duergar elder who offered only "Leave." was walked to nine
/// times over, 2026-12-19: "the character kept on looping in grymforge".)
const ROLLED_AGAIN: u32 = 3;

/// Whether the objective is a talk that turns on a roll of the host's, and is lost for good with it (the hatchery's keeper
/// speaks no more of the egg to whoever failed to move him).
fn rolled(o: &Objective) -> bool {
    matches!(o.goal, Goal::Talk(_)) && o.guided && !o.undo.is_empty()
}

/// The spell that is itself the talk with a body: no body answers one who walks up and speaks to it. (Cast by the cheapest way of the
/// whole party's, `dead::WAYS`: the cleric's is a ritual out of a fight, its action alone, no slot spent nor written down.)
const ASK_THE_DEAD: &str = crate::play::dead::RITUAL;
/// How long a body asked by the spell is given to begin to answer before the spell is cast again.
const DEAD_ANSWER: Duration = Duration::from_secs(8);
/// How many times a body is asked by the spell for one objective before it is given up (it answers five questions ever).
const DEAD_ASKED: u32 = 3;

/// The body the objective asks was asked by the spell and the talk did not bring the objective about: the spell is cast again, a few
/// times, while no question was asked (one asked, the story tags the body spoken and the spell takes it no more: given up then).
/// (Art Cullagh's body, left after one question of its five, was then talked to every four seconds for a minute: nothing answered.)
fn ask_the_dead(player: &mut Player, o: &Objective) -> Result<Step, BridgeError> {
    if player.story.asked_to_talk.is_some_and(|t| t.elapsed() < DEAD_ANSWER) {
        return Ok(Step::Waited(format!("{}: the body is asked", o.name)));
    }
    let times = if player.story.talks.0 == o.name { player.story.talks.1 + 1 } else { 1 };
    player.story.talks = (o.name, times);
    let spoken = o.guard.iter().map(|body| player.bridge.tagged(body, crate::play::dead::SPOKEN)).collect::<Result<Vec<bool>, _>>()?.contains(&true);
    if times >= DEAD_ASKED || spoken {
        log_info!(LOG, "{}: the body was asked {times} times (spoken to: {spoken}) and nothing came of it: given up", o.name);
        player.story.give_up_for_nothing(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    }
    player.story.warded.retain(|(name, spell, _)| *name != o.name || *spell != ASK_THE_DEAD);
    Ok(Step::Acted(format!("{}: the body is asked again", o.name)))
}

/// Casts the next of the objective's wards on those it wants kept alive, before the talk that brings the fight on:
/// each spell once on each, by a party member who knows it and has what it costs (written down as in a fight: the
/// story's calls charge nothing). The step, or None when all are cast or beyond the party's means.
fn ward(player: &mut Player, o: &Objective) -> Result<Option<Step>, BridgeError> {
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    for &spell in o.wards {
        for &kept in o.guard {
            if player.story.warded.contains(&(o.name, spell, kept)) {
                continue;
            }
            player.story.warded.push((o.name, spell, kept));
            // (`host`: the party's own leader, who goes into the fight first.)
            let on = match kept {
                HOST => player.story.host.clone().unwrap_or_default(),
                other => other.to_string(),
            };
            let ways: &[&str] = if spell == ASK_THE_DEAD { &crate::play::dead::WAYS } else { std::slice::from_ref(&spell) };
            for &way in ways {
                for member in party(player)? {
                    if !player.bridge.has_spell(&member, way)? {
                        continue;
                    }
                    let cost = if way == ASK_THE_DEAD { crate::play::combat::budget::Cost::action() } else { player.combat.costs.of(way) };
                    let Some(paid) = crate::play::combat::budget::payable(player, &member, way, &cost, 0.0)? else { continue };
                    log_info!(LOG, "{}: {member} casts {way} on {on}", o.name);
                    player.combat.ledger.charge(&member, &paid, way);
                    player.bridge.use_spell(&member, way, &on)?;
                    if spell == ASK_THE_DEAD {
                        player.story.asked_to_talk = Some(Instant::now());
                    }
                    return Ok(Some(Step::Acted(format!("cast {way} on {on}"))));
                }
            }
            log_info!(LOG, "{}: nobody in the party can cast {spell} now", o.name);
        }
    }
    Ok(None)
}
/// How long a take waits on what it cannot have (it is held by the party already, or is not there to be had) before it
/// is given up: nothing the bot does brings it about, and the story's own has long been done (the pixie's lantern, freed
/// and gone, stood a party in the cursed lands waiting two minutes at a time). What the story can do without is waited for no
/// longer than the game takes to tell where a thing is.
const TAKE_PATIENCE: Duration = Duration::from_secs(30);
/// The same for an objective the story can do without.
const SPARE_PATIENCE: Duration = Duration::from_secs(3);
/// How long a socket waits for the gems it lacks before the objective is given up (a moment for a gem just taken to be
/// told of: the one in a pocket not reached held the party five minutes at the altar, over and over).
const SOCKET_SHORT_FOR: Duration = Duration::from_secs(30);
/// How long a take waits for a shadow to pass the item before going on hidden.
const SHADOW_PATIENCE: Duration = Duration::from_secs(25);

/// The step while the item to take cannot be had: a wait, and once it has lasted [`TAKE_PATIENCE`], the objective given up.
fn waiting_for_it(player: &mut Player, o: &Objective, why: &str) -> Step {
    // (A shadow that watches the thing passes by in time, as a trial's guard does: the party waits, hidden, for it.)
    let watched = why == "a shadow watches it";
    if !watched && player.story.current.is_some_and(|(name, since)| name == o.name && since.elapsed() > if o.optional { SPARE_PATIENCE } else { TAKE_PATIENCE }) {
        log_info!(LOG, "{}: {why}, and nothing the party does changes that: given up", o.name);
        player.story.give_up(o.name);
        return Step::Acted(format!("gave up on {}", o.name));
    }
    Step::Waited(format!("{}: {why}", o.name))
}
