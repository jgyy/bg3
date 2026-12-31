//! The orders of an objective's goal: walking up and talking, using, taking or attacking, trying one after another,
//! exploring, hunting and travelling, one order at a time.

use super::strikes::blows::strike;
use super::strikes::{breach, cast_on, out_of_sight, shock, shoot, stand, threshold, too_far, way_in, BLOW_EVERY, ON_THE_SPOT, STAND_NEAR, WEAPON_SHOT};
use super::walkthrough::urge;
use super::*;
use crate::bridge::osi::guid;

/// What sails off with those linked to its user and nobody else, by the start of its name: the raft on the Underdark's dark lake. (Astarion sailed alone, the three others stood unlinked on the
/// shore behind him and walked nine hundred metres to be with him again, 2026-12-30.)
const CARRIES: &str = "S_UND_EbonLake_Raft";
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
        player.bridge.call("ToInventory", &[item.into(), host.into(), 1.into(), 1.into(), 0.into()])?;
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

/// How long a way to what the main line asks for next is looked for again before it is left, in the game's time, and the
/// least and the most of it (fifteen seconds of the bot's own at eight times the game's pace were two minutes of the game's:
/// the party stood through them before each of the Lower City's targets behind a locked door, 2026-12-15).
const WAY_OPENS_GAME: (f64, f64, f64) = (15.0, 1.5, 15.0);

/// No walk comes near `bound`, the objective's target: where it is somebody waiting in camp (Halsin
/// there with Thaniel after his portal), the party goes to camp ([`super::talk::to_camp`]); else the objective is left.
pub(super) fn no_walk(player: &mut Player, screen: &Screen, host: &str, o: &Objective, bound: &str) -> Result<Step, BridgeError> {
    if let Some(step) = super::talk::to_camp(player, screen, host, o, bound)? {
        return Ok(step);
    }
    // (A way the story has just opened is not there at once: Wyrm's Rock's drawbridge was still on its way down when the way
    // over it was asked for, and the coronation was given up two seconds after the party had been let in to it; so was the Adamantine Forge as its rubble fell.)
    let opens = at_speed(player, WAY_OPENS_GAME) / if o.optional { 4 } else { 1 };
    if (!o.optional || o.needs.is_some()) && player.story.current.is_some_and(|(name, since)| name == o.name && since.elapsed() < opens) {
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

/// How long an order other than a walk is given before it is given again, in the game's time (a use, a talk, a blow: four
/// seconds of it: a lever's pull, a blow's swing), and the least and the most of that in the bot's own time.
const REORDER_GAME: (f64, f64, f64) = (4.0, 0.4, 3.0);
/// How long after the game told a use was over the next order waits, in the game's time, and the least and the most of it.
const AFTER_USE_GAME: (f64, f64, f64) = (0.6, 0.1, 0.3);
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

/// How long after a talk its outcome is given to be written down before the next order.
pub(super) const TALK_OVER: Duration = Duration::from_secs(2);
/// How long after a talk no save is made at a fight's door: the talk may have begun it.
const TALKED: Duration = Duration::from_secs(8);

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
    if let Some(step) = super::strikes::beam::back_out(player, who, o)? {
        return Ok(step);
    }
    // (Fast travel barred where the party stands, and what is pursued far off: out from under the bar first.)
    if let Some(step) = waypoint::out_from_under(player, who, o)? {
        return Ok(step);
    }
    // (Never as a talk ends, which may be the fight's beginning: saved the second Ansur rose from his bones, twice, the game never had him take a turn again,
    // each of them running out after five seconds; saved well before it, three times, he fought. 2026-12-23.)
    let talked = player.state.in_dialog() || player.story.dialog_seen.is_some_and(|t| t.elapsed() < TALKED);
    if o.rested && !talked && player.story.saved_for != Some(o.name) && !player.state.in_combat() {
        // A hard fight ahead: the game is kept at its door (some way off: what waits there may come out to meet
        // the party), so that the fight lost is taken up again from here and not from a land away.
        if let Some(d) = target(&o.goal).map(|t| player.bridge.distance(who, t)).transpose()?.flatten().filter(|d| *d <= DOOR) {
            player.story.saved_for = Some(o.name);
            log_info!(LOG, "{}: a hard fight ahead ({d:.0} m off): saving the game (quicksave)", o.name);
            player.save()?;
        }
    }
    // (And gone into together: the host met Orpheus's royal guard alone, two of the party 43 m behind it on another rock.)
    // (So is one whose leader the step names, whether or not a night is slept before it: Auntie Ethel was met by Shadowheart alone, 2026-12-29.)
    if (o.rested || !o.focus.is_empty() || !o.knock_out.is_empty()) && !player.travel.solo && o.unseen.is_empty() && !player.state.in_combat() && !player.state.in_dialog() {
        if let Some(at) = target(&o.goal) {
            // (A body to be searched is no fight: eighteen seconds for one who could not come, before the agitator's of the docks, 2026-12-27.)
            if player.bridge.distance(who, at)?.is_some_and(|d| d <= DOOR) && !player.bridge.is("IsDead", at)? {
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
            if player.state.in_dialog() || player.story.dialog_seen.is_some_and(|t| t.elapsed() < TALK_OVER) {
                return Ok(Step::Waited("a dialog is running or just ended".into()));
            }
            if travel::walk_up(player, who, c, TALK_NEAR, TALK_RANGE, o.name)? {
                log_info!(LOG, "{}: asking {c} to come along again", o.name);
                player.bridge.talk(c, who)?;
            }
        }
        Goal::Use(item) | Goal::UseOnce(item) => {
            if let Some(step) = super::strikes::once_over(player, o) {
                return Ok(step);
            }
            if super::sides::led_elsewhere(player, who, o, item)? {
                return Ok(Step::Acted(format!("gave up on {}", o.name)));
            }
            if let Some(step) = super::strikes::pool::bathe(player, who, o, item)? {
                return Ok(step);
            }
            // What the party carries is used out of the pack of whoever has it (a bell rung, a potion drunk).
            if let Some(holder) = super::loot::jars::holder(player, item)? {
                if player.bridge.in_party(&holder)? {
                    if let Some(step) = super::strikes::not_again(player, o) {
                        return Ok(step);
                    }
                    if let Some(step) = travel::to_the_ablest(player, &holder, item, o)? {
                        return Ok(step);
                    }
                    log_info!(LOG, "{}: {holder} uses {item} out of its pack", o.name);
                    if !crate::play::combat::kit::read_out(player, &holder, item)? {
                        player.bridge.use_item(&holder, item, "bg3bot_use")?;
                    }
                    player.story.last_order = Some(Instant::now());
                    used(player, o);
                    return Ok(Step::Acted(o.name.to_string()));
                }
                // (In a pack or a chest: taken out first. The thief's journal was "used" there from 200 m off for 15 s, nothing done, 2026-12-22.)
                return ordered(player, who, &Objective { goal: Goal::Take(item), ..*o });
            }
            if o.anyone || o.each.is_some() {
                let times = if player.story.uses.0 == o.name { player.story.uses.1 } else { 0 };
                let by = match o.each {
                    // (A roll that may be had as often as wanted is the ablest one's each time: Raphael's gem was tried at four times by Lae'zel, a wizard beside her, 2026-12-28.)
                    Some(ability) => travel::by_the_next(player, who, item, o.name, (ability, if o.retries > 0 { 0 } else { times }))?,
                    None => travel::by_nearest(player, who, item, o.name)?,
                };
                if let Some((step, now)) = by {
                    if now {
                        used(player, o);
                    }
                    return Ok(step);
                }
            }
            // (Sent to use it, the character is on its way by the engine's own path still, round a stair to the hatch behind it:
            // no walk is ordered over that. One was, two seconds on: the hatch took all four down into the Elfsong's cellar, and
            // the walk, carried out from there, led the host back up its stairs, out of the fight the other three were in.)
            if let Some(sent) = player.story.used_at.filter(|t| player.story.uses.0 == o.name && player.state.use_over.is_none_or(|over| over < *t)) {
                if travel::on_its_own_way(player, who, sent)? || sent.elapsed() < USE_ANSWERS {
                    return Ok(Step::Waited(format!("{}: on the way to use it", o.name)));
                }
            }
            // The character walks right up to the item first, as a player's does (the engine's use reaches it from
            // where the character stands).
            if travel::walk_up(player, who, item, USE_NEAR, o.reach.max(USE_RANGE), o.name)? {
                let ahead = travel::gone_ahead(player, who, o)?;
                if !player.travel.solo && o.unseen.is_empty() && o.in_combat.is_none() && !ahead && !travel::together(player, who) {
                    // (A door or a device may lead elsewhere: used with the party gathered, not ahead of it. In a
                    // fight it is used by whoever's turn finds them at it, and where the walker was parted from the
                    // others on purpose nobody is waited for.)
                    // (Looked at again in a moment: used as soon as the last one is there, not three seconds after.)
                    travel::look_again(player);
                    return Ok(Step::Waited(format!("{}: waiting for the party to gather", o.name)));
                }
                if let Some(step) = super::loot::touch::unnoticed(player, item, o.name)? {
                    return Ok(step);
                }
                if let Some(step) = super::chart::unlock_to_use(player, who, item, o.name)? {
                    return Ok(step);
                }
                // (A place left by a door is left with the party beside the host: the camp's, taken alone, was a fight of one against all.)
                if (o.passage || item.starts_with(CARRIES)) && !ahead && !player.travel.solo && o.unseen.is_empty() && o.in_combat.is_none() && !super::chart::passages::gathered(player, who, item)? {
                    return Ok(Step::Waited(format!("{}: waiting for the others beside it", o.name)));
                }
                // (What was used a moment ago is given time to answer: a button pressed again each second slid a
                // wall open and shut and open.)
                let answers = if o.name.contains("wall") || super::sides::slides(&o.done, item) { WALL_ANSWERS } else { USE_ANSWERS }.div_f64(player.speed.max(1.0));
                let told = player.story.used_at.filter(|_| player.story.uses.0 == o.name);
                if told.map_or(Ok(false), |t| Ok(t.elapsed() < answers || travel::ladder::on_it_still(player, who, item, t)?))? {
                    return Ok(Step::Waited(format!("{}: used", o.name)));
                }
                if super::sides::used_in_vain(player, o) {
                    return Ok(Step::Acted(format!("gave up on {}", o.name)));
                }
                log_info!(LOG, "{}: {who} uses {item}", o.name);
                // (A level's exit asks whether the party is ready to go, and so does whatever else leads away for a while: the bot is, whatever it was told to use. Told
                // by their names alone, the brain stem was declined twice, 2026-12-17, and the Inquisitor's planecaster four times, which ended the crèche's story and
                // had the party walk out of it, 2026-12-25.)
                player.asked = Some(Instant::now());
                player.bridge.use_item(who, item, "bg3bot_use")?;
                player.travel.chart.lever_pulled();
                // (What a mound hides is emptied once it is dug up: the chest by the monastery's ferry was dug up and left, 2026-12-27.)
                if let Some(under) = super::explore::treasure::under(item) {
                    player.story.loot.finds.expect(under);
                }
                // (Up out of the hag's lair by its own portal, the party was held to have been led back from the one down: the only way in was left out of the ways, 2026-12-27.)
                super::travel::ladder::called_off(player, who);
                used(player, o);
            }
        }
        Goal::Talk(npc) => {
            if let Some(step) = super::strikes::beam::step(player, o, who, npc)? {
                return Ok(step);
            }
            if player.state.in_dialog() || player.story.just_talked(o.name) {
                return Ok(Step::Waited("a dialog is running or just ended".into()));
            }
            // (A side talk with one who is not on the stage (a kid the hideout keeps out of sight, one the story took away) is not
            // walked to: the walk and the stand there cost a minute and bring nothing.)
            if o.optional && !player.bridge.is("IsOnStage", npc).unwrap_or(true) {
                log_info!(LOG, "{}: {npc} is not on the stage: given up", o.name);
                player.story.give_up_for_nothing(o.name);
                return Ok(Step::Acted(format!("gave up on {}", o.name)));
            }
            if let Some(step) = super::walkthrough::missed(player, o, npc)? {
                return Ok(step);
            }
            let d = player.bridge.distance(who, npc)?.unwrap_or(f64::MAX);
            let mut speaker = who.to_string();
            // (What the objective wants cast before the talk is cast from a few steps off, then the host walks
            // right up.)
            if d <= TALK_RANGE {
                if let Some(step) = ward(player, o)? {
                    return Ok(step);
                }
                if o.wards.contains(&ASK_THE_DEAD) {
                    return crate::play::dead::ask_the_dead(player, o);
                }
                if let Some(step) = crate::play::dialog::checks::before_talk(player, who, npc, o)? {
                    return Ok(step);
                }
                // (Its roll is had again where it is lost: from right before it, with all that helps it on. From the save before that the party went to camp and slept anew for each throw,
                // three quarters of a minute, 2026-12-27.)
                if o.rethrown && player.story.boost.fate.ready.insert(o.name) {
                    log_info!(LOG, "{}: ready for its roll: saving the game (quicksave)", o.name);
                    player.save()?;
                    return Ok(Step::Acted("saved before a roll".into()));
                }
                // (An animal is spoken to with the tongue of animals, by whoever of the party has it or can come by it.)
                match super::talk::to_an_animal(player, o, who, npc)? {
                    super::talk::Tongue::Step(step) => return Ok(step),
                    super::talk::Tongue::Of(one) => speaker = one,
                    super::talk::Tongue::NoAnimal => {}
                }
            }
            if travel::walk_up(player, who, npc, TALK_NEAR, TALK_RANGE, o.name)? {
                // (Asked a moment ago: the conversation is given time to begin.)
                if player.story.asked_to_talk.is_some_and(|t| t.elapsed() < TALK_BEGINS) {
                    return Ok(Step::Waited(format!("{}: asked to talk", o.name)));
                }
                // (An optional talk that does not bring the objective about is not asked for ever: a squirrel only one who
                // speaks with animals befriends was talked to for eight minutes.)
                let spoke = player.state.spoke.get(guid(npc)).copied();
                if player.story.spoken_over(o.name, spoke) {
                    log_info!(LOG, "{}: others spoke, not {npc}: asked once more", o.name);
                }
                let tries = player.story.talk_tries(o.optional);
                if player.story.talks.0 == o.name && player.story.talks.1 >= tries {
                    log_info!(LOG, "{}: talked to {tries} times and nothing came of it: given up", o.name);
                    // (One of the main story's is come back to: a remark now is no word on later.)
                    if o.optional {
                        player.story.give_up_for_nothing(o.name);
                    } else {
                        player.story.give_up(o.name);
                    }
                    return Ok(Step::Acted(format!("gave up on {}", o.name)));
                }
                log_info!(LOG, "{}: talking to {npc}", o.name);
                let times = if player.story.talks.0 == o.name { player.story.talks.1 + 1 } else { 1 };
                player.story.talks = (o.name, times);
                player.story.asked_to_talk = Some(Instant::now());
                player.story.own_words();
                // (The game shows a conversation only to the one in it: that one is selected, as a player clicks its portrait.)
                if !same(&speaker, who) {
                    log_info!(LOG, "{}: {speaker}, who speaks with animals, does the talking", o.name);
                    player.bridge.control(&speaker)?;
                }
                player.bridge.talk(npc, &speaker)?;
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
                return super::talk::by_them(player, who, o, obj);
            }
            // (Coming up to them begins the talk: whoever is to live through what follows is warded first.)
            if let Some(step) = ward(player, o)? {
                return Ok(step);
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
            // (The druids' runes stay lit for 18 seconds, and all four are to be lit at once.)
            let lit = items[0].contains("DruidRune");
            if since.elapsed() < if lit { SEQUENCE_STEP.mul_f64(0.4) } else { SEQUENCE_STEP } {
                return Ok(Step::Waited(format!("{}: the last one is settling", o.name)));
            }
            // (The holder the wolf's rune was set in is another thing since.)
            let mended = player.state.made.get("WolfRuneSocket").cloned();
            let Some(item) = items.get(used).map(|&item| mended.as_deref().filter(|_| item.contains("WolfRuneSocket")).unwrap_or(item)) else {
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
                if let Some(step) = super::loot::touch::unnoticed(player, item, o.name)? {
                    return Ok(step);
                }
                log_info!(LOG, "{}: {who} uses {item} ({} of {})", o.name, used + 1, items.len());
                player.bridge.use_item(who, item, "bg3bot_use")?;
                player.travel.chart.lever_pulled();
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
                // (Every roll lost: the dice stand, and no save is loaded to throw them again.)
                log_info!(LOG, "{}: everybody has tried, and nothing came of it: given up", o.name);
                player.story.give_up_for_nothing(o.name);
                return Ok(Step::Acted(format!("gave up on {}", o.name)));
            };
            player.story.sequence = Some((o.name, tried, since));
            // (The host first, and the rest of the party with it: one sent on alone was drawn back by the game's own following at every order, to and fro between the host and the barn's haystack
            // until the step was given up, 2026-12-28.)
            if !same(member, who) && player.bridge.distance(who, item)?.is_some_and(|d| d > USE_RANGE) && !travel::walk_up(player, who, item, USE_NEAR, USE_RANGE, o.name)? {
                return Ok(Step::Acted(format!("{}: the party walks up", o.name)));
            }
            // (Whoever's try it is walks right up to it first.)
            if !travel::walk_up(player, member, item, USE_NEAR, USE_RANGE, o.name)? {
                return Ok(Step::Acted(format!("{}: walking up", o.name)));
            }
            if let Some(step) = super::loot::touch::unnoticed(player, item, o.name)? {
                return Ok(step);
            }
            if let Some(guide) = guidance(player, member, &members)? {
                // (A cleric's guidance first: a die more on the roll.)
                log_info!(LOG, "{}: {guide} guides {member}", o.name);
                player.bridge.use_spell(&guide, GUIDANCE.spell, member)?;
                player.story.sequence = Some((o.name, tried, Instant::now() - TRY_STEP + GUIDANCE_TIME));
            } else {
                log_info!(LOG, "{}: {member} tries {item} ({} of {})", o.name, tried + 1, members.len());
                player.bridge.use_item(member, item, "bg3bot_use")?;
                player.story.sequence = Some((o.name, tried + 1, Instant::now()));
                // (A try is no standing still, for the host the others try beside.)
                player.story.used_at = Some(Instant::now());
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
        Goal::Take(kind) if kind.starts_with('~') => return super::loot::jars::fallen(player, who, &kind[1..], o),
        Goal::Take(item) => {
            // Where it is: lying in the world, or in something (a body, a chest), which is walked up to instead.
            let made = super::loot::jars::made_of(player, item)?;
            let item = made.as_deref().unwrap_or(item);
            let holder = super::loot::jars::holder(player, item)?;
            // (The Soft-Step key is saved for before it is walked to: a game lost on the way (a graphics crash) would lose it.)
            if item.starts_with(SOFT_STEP_KEY_PREFIX) && player.story.saved_for != Some(o.name) {
                player.story.saved_for = Some(o.name);
                log_info!(LOG, "{}: saving the game before the key is walked to", o.name);
                player.save()?;
            }
            match holder {
                Some(holder) if player.bridge.in_party(&holder)? => return Ok(waiting_for_it(player, o, "the party has it")),
                Some(holder) if !travel::walk_up(player, who, &holder, USE_NEAR, TAKE_RANGE, o.name)? => {}
                Some(holder) => {
                    if let Some(step) = super::loot::jars::may_take(player, who, &holder, o.name)? {
                        return Ok(step);
                    }
                    log_info!(LOG, "{}: {who} takes {item} out of {holder}", o.name);
                    player.bridge.call("ToInventory", &[item.into(), who.into(), 1.into(), 1.into(), 0.into()])?;
                }
                // (What is not there to see is not there to take: a prize the story has yet to bring forth.)
                None if super::loot::jars::stacked(player, item)? => {
                    log_info!(LOG, "{}: {item} went into the pack with others of its kind", o.name);
                    player.story.give_up(o.name);
                    return Ok(Step::Acted(format!("{}: taken", o.name)));
                }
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
            // (Where the host has gone over a gap ahead of them, the map itself brings the others.)
            if !player.travel.solo && !travel::over(player, who) && !travel::together(player, who) {
                travel::look_again(player);
                return Ok(Step::Waited(format!("{}: waiting for the party to gather", o.name)));
            }
            // (Nor is it to be had in Wyrm's Rock while Gortash lives, no camp either: the party stood by its waypoint, the bridge fifty metres off, 2026-12-31.)
            let on_foot = matches!((o.level, place), ("BGO_Main_A", super::walkthrough::BY_HELSIK)) && waypoint::barred_here(player);
            if on_foot || player.story.waypoints.missing(place) {
                // (A waypoint the map does not show (never found in this playthrough) cannot be travelled to, and the wait
                // for it never ends: the level's teleporter, the road to the Mountain Pass, is walked to and used instead.)
                // (Out of the wilderness there is no such teleporter: from the cursed lands after Ketheric's fall the map lists
                // no land of the first act, and the journey there is given up at once.)
                // (Nor did the Lower City's map list the waypoint of Wyrm's Rock: the way over the bridge was given up, and the party turned to Helsik, 330 m off, who had nothing to say to
                // it yet, 2026-12-30. The bridge has its own gate.)
                let teleporter = match (o.level, place) {
                    ("WLD_Main_A", _) => Some(ROAD_TELEPORTER),
                    ("CTY_Main_A", "Wyrm's Rock") => Some(super::walkthrough::TO_WYRMS_ROCK),
                    ("BGO_Main_A", super::walkthrough::BY_HELSIK) => Some(super::walkthrough::TO_LOWER_CITY),
                    _ => None,
                };
                let Some(teleporter) = teleporter.filter(|_| player.travel.no_way < NO_WAY_GIVE_UP) else {
                    // (A road no walk of the map finds, tried again and again, is given up as a walk that leads nowhere is:
                    // the story goes on by its other objectives instead of standing here.)
                    log_info!(LOG, "{}: no way to {place} or its teleporter in {} tries: given up", o.name, NO_WAY_GIVE_UP);
                    player.travel.no_way = 0;
                    player.story.give_up(o.name);
                    return Ok(Step::Acted(format!("gave up on {}", o.name)));
                };
                return ordered(player, who, &Objective { goal: Goal::Use(teleporter), ..*o });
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
        Goal::Busk => return upkeep::busk::idle(player, o),
        Goal::Forge => return gear::forge::work(player, who, o),
        // (The nights are the upkeep's to rest: nothing is ordered meanwhile. No more than a few: each is forty of the camp's supplies.)
        Goal::Nights => {
            let rested = u32::try_from(player.state.rests_ended).unwrap_or(0);
            if player.story.uses.0 != o.name {
                player.story.uses = (o.name, rested);
            } else if rested.saturating_sub(player.story.uses.1) >= nights_most(o) {
                log_info!(LOG, "{}: {} nights rested and it has not come: given up", o.name, nights_most(o));
                player.story.give_up(o.name);
            }
            return Ok(Step::Waited(format!("{}: a night's rest is asked for", o.name)));
        }
        Goal::Explore => {
            // (A land gone over: the game's areas not set foot in, and no more. The first time over it the ground comes first, its places in the order of the shortest walk
            // through them: that sets foot in its areas one after another, and each gone to first was a march over the land and back again for all that lay between, three hundred
            // and eighty metres to the owlbear's cave as the first of them, "a lot of back and forth fix it", the user, 2026-12-23. What areas the ground leaves come last.)
            let gone_over = !explore::focus::only(o.name) && (o.name == super::walkthrough::gone::AREAS_LEFT || super::walkthrough::progress::gone_over(player, o.level));
            let ground = !gone_over && !player.story.explore.visits.under_way();
            if ground {
                if let Some(step) = explore::order(player, who, o.name)? {
                    return Ok(step);
                }
            }
            if let Some(step) = explore::areas::order(player, who, o.name)? {
                return Ok(step);
            }
            if gone_over {
                log_info!(LOG, "{}: back here only for the areas not set foot in: none is left that a way leads into", o.name);
            } else {
                if !ground {
                    return Ok(Step::Acted(format!("{}: on over its ground", o.name)));
                }
                let (seen, all, unreached) = player.story.explore.coverage(o.level).unwrap_or_default();
                log_info!(LOG, "{}: all of it seen that a walk leads to ({seen} of its {all} spots; {unreached} no walk got to)", o.name);
            }
            player.story.give_up(o.name);
        }
        Goal::Prizes => {
            if let Some(step) = super::gear::prizes::farm(player, who, o.name)? {
                return Ok(step);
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
            if !super::levels::capped(player)? && (!super::walkthrough::progress::revisiting(player, o.level) || super::walkthrough::progress::farming(player, o.level)) {
                if let Some(step) = hunt::order(player, who, o.name)? {
                    return Ok(step);
                }
            }
            log_info!(LOG, "{}: no prey left that the party can take on: moving on", o.name);
            player.story.give_up(o.name);
        }
        Goal::Shock(struck) => return shock(player, who, o, struck),
        Goal::Play(games) => return super::strikes::board::play(player, who, o, games),
        Goal::Tread(code) => return super::strikes::plates::tread(player, who, o, code),
        Goal::Smith(smithy) => return gear::forge::smith(player, who, o, smithy),
        Goal::Vanish(gap) => return super::strikes::gap::vanish(player, who, o, gap),
        Goal::Pocket(owner, thing) => return super::pocket::pick(player, who, o, owner, thing),
        Goal::Empty(container) => return super::loot::empty_out(player, who, container, o.name),
        Goal::Aside(cover) => return super::gear::drag_aside(player, who, cover, o.name),
        Goal::Throw(thing, at, stand) => return super::strikes::gap::throw(player, o, thing, at, stand),
        Goal::Cast(spell, obj) => {
            if travel::walk_up(player, who, obj, super::strikes::cast_from(spell), super::strikes::cast_from(spell), o.name)? {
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
        // (A body only to be searched, raised since: Edenosa was struck for it, and the party arrested, 2026-12-31.)
        Goal::Attack(_) if o.done == Done::GivenUp(o.name) => player.story.give_up(o.name),
        Goal::Attack(obj) if too_far(player, who, obj)? => {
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
            if player.story.shot.blow.is_some_and(|t| t.elapsed() < BLOW_EVERY.div_f64(player.speed.max(1.0))) && !super::strikes::blows::landed(player, obj)? {
                return Ok(Step::Waited(format!("{}: a blow is on its way", o.name)));
            }
            // (A big thing's middle is never nearer than its sides let: the blow's own order steps in the rest. The rubble before the
            // burning inn's door has its middle five metres in.)
            if crate::play::combat::things::mends(player, obj)? {
                return super::strikes::blows::volley(player, o, who, obj);
            }
            if struck && !reach && !travel::walk_up(player, who, obj, 1.5, 6.0, o.name)? {
                return Ok(Step::Acted(format!("{}: walking up", o.name)));
            }
            // (Whoever of the party has a spell for it, the host first: a barbarian has none, and struck at the outpost's moonstone nine metres overhead with an axe.)
            let ranged = if reach || struck { None } else { super::strikes::ranged(player, o, who, obj)? };
            match ranged {
                Some((caster, spell)) => {
                    if let Some(step) = shoot(player, o, &caster, &spell, obj)? {
                        return Ok(step);
                    }
                    // (One that does nothing to it: the next, else a blow.)
                    if player.story.shot.useless(&spell, obj) {
                        return Ok(Step::Acted(format!("{}: {spell} left off", o.name)));
                    }
                    // (Whole after its casts: struck by hand, not given up: the jar of Carrion's heart, left as it was by three casts, 2026-12-21.)
                    return Ok(Step::Acted(if strike(player, o, who, obj)? { format!("{}: struck by hand", o.name) } else { format!("gave up on {}", o.name) }));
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
/// How many times as many nights, and as long, are rested for those of Karlach's courtship: an achievement hangs on each, and a dozen others of the camp's scenes come before the
/// night at the town.
const HER_NIGHTS: u32 = 3;

/// How many nights are rested for `o` before it is given up.
fn nights_most(o: &Objective) -> u32 {
    if urge::her_night(o) {
        NIGHTS_MOST * HER_NIGHTS
    } else {
        NIGHTS_MOST
    }
}
/// How long an objective may be pursued before it is given up.
const GIVE_UP: Duration = Duration::from_secs(1800);
/// How long a hunt is given its experience before the story goes on (a level of some thousands of experience is not
/// to be had from the prey about: the story's own quests give it faster, and the hunt is taken up again when nothing
/// else is left).
const HUNT_TIME: Duration = Duration::from_secs(20 * 60);
/// How long the city's traders are gone round before the brain: a quarter of an hour of it sold more than it bought, 2026-12-23.
const STOCK_TIME: Duration = Duration::from_secs(3 * 60);
/// How long a hunt that grows the party to the level of the stage ahead is given: that level must be had (it ends of
/// itself, before this, when it finds no prey).
const GROW_TIME: Duration = Duration::from_secs(2 * 3600);

/// How long the objective may be pursued before it is given up.
pub(super) fn patience(o: &Objective) -> Duration {
    match o.goal {
        Goal::Hunt if matches!(o.done, Done::PartyLevel(_)) => GROW_TIME,
        Goal::Shop(_) if o.name == "stock up for the brain" => STOCK_TIME,
        Goal::Hunt | Goal::Shop(_) | Goal::Prizes => HUNT_TIME,
        Goal::Explore | Goal::Busk | Goal::Forge => EXPLORE_TIME,
        Goal::Nights if urge::her_night(o) => NIGHTS_TIME * HER_NIGHTS,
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
    pub(super) seen: Option<(Instant, Instant)>,
    /// how many saves were loaded for stalls of one objective, and its name
    loads: (&'static str, u32),
}

/// The party stands by the target of `o`: where the story may stall there and nothing has come of the stand for a while, a save
/// from before it is loaded, one further back from the second time on. The step, or None where the stand goes on.
pub(super) fn stalled(player: &mut Player, o: &Objective) -> Option<Step> {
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

/// The objective's item was used: one used only once ([`Goal::UseOnce`]) is done with once the use is over (see [`strikes::once_over`]).
fn used(player: &mut Player, o: &Objective) {
    let times = if player.story.uses.0 == o.name { player.story.uses.1 + 1 } else { 1 };
    player.story.uses = (o.name, times);
    player.story.used_at = Some(Instant::now());
    if matches!(o.goal, Goal::UseOnce(_)) {
        player.story.once = Some(o.name);
    }
}

/// How long what an objective used is given to answer before it is used again.
const USE_ANSWERS: Duration = Duration::from_secs(4);
/// How long a wall's button is given to slide the wall: a wall moves for longer than a door swings, and a press again
/// while it moves slides it back.
const WALL_ANSWERS: Duration = Duration::from_secs(12);
/// How long a conversation asked for is given to begin before it is asked for again.
const TALK_BEGINS: Duration = Duration::from_millis(2500);

/// The spell that is itself the talk with a body: no body answers one who walks up and speaks to it. (Cast by the cheapest way of the
/// whole party's, `dead::WAYS`: the cleric's is a ritual out of a fight, its action alone, no slot spent nor written down.)
const ASK_THE_DEAD: &str = crate::play::dead::RITUAL;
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

/// The step while the item to take cannot be had: a wait, and once it has lasted [`TAKE_PATIENCE`], the objective given up.
pub(crate) fn waiting_for_it(player: &mut Player, o: &Objective, why: &str) -> Step {
    // (A shadow that watches the thing passes by in time, as a trial's guard does: the party waits, hidden, for it.)
    let watched = why == "a shadow watches it";
    if !watched && player.story.current.is_some_and(|(name, since)| name == o.name && since.elapsed() > if o.optional { SPARE_PATIENCE } else { TAKE_PATIENCE }) {
        log_info!(LOG, "{}: {why}, and nothing the party does changes that: given up", o.name);
        player.story.give_up(o.name);
        return Step::Acted(format!("gave up on {}", o.name));
    }
    Step::Waited(format!("{}: {why}", o.name))
}
