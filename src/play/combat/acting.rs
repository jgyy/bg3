//! The action of a character's turn: what the story needs under fire, a downed ally helped up, a spell that takes
//! enemies out of the fight, else a blow at an enemy (from afar or walked up to).

use super::classes;
use super::closing::blade;
use super::*;
use crate::play::story::walkthrough::{Done, Goal};

/// How near a barbarian an enemy stands to make use of its baring itself, in metres: a walk and a blow, or a shot.
const NEAR_BARED: f64 = 9.0;
/// The share of its hit points below which a caster walks no nearer the enemy.
const HURT_CASTER: f64 = 0.5;
/// The party's non-lethal blows: a passive toggled for the whole party, and the status it gives while on.
const NON_LETHAL: (&str, &str) = ("NonLethal", "NON_LETHAL");
/// The passive that kills the weak with a blow, on by itself until the non-lethal toggle (of its group) turns it off.
pub(crate) const CULL: &str = "TAD_CullTheWeak";

/// How long a toggle of the party's blows is given to show before the party's blows are looked at again.
const TOGGLES: std::time::Duration = std::time::Duration::from_secs(3);
/// How many hit points one to be knocked out has at least for a blow or a cantrip to be no danger to its life: more than the
/// hardest of either does at the levels such fights are fought at.
const HALE: i64 = 40;
/// The same for a cantrip from afar, for each time the cantrip strikes at the caster's level.
const HALE_AFAR: i64 = 34;

/// Sets the party's blows non-lethal where the objective has someone to knock out, and back again where it has not;
/// whether they were toggled. One toggle sets the whole party's to what the one toggled comes to, so it is made through
/// a living member whose blows are not as wanted: looked for every few seconds. (The host's alone used to be looked at:
/// one raised in the fight came back with lethal blows and nobody noticed, and with the host fallen the toggle went
/// back and forth every three seconds to the fight's end, 2026-12-18. A summon never has it.)
pub(super) fn mind_the_blows(player: &mut Player, objective: Option<&'static Objective>) -> Result<bool, BridgeError> {
    if player.combat.blows_toggled.is_none_or(|t| t.elapsed() >= TOGGLES) {
        player.combat.blows_toggled = Some(Instant::now());
        if player.combat.to_draw.as_ref().is_some_and(|(list, _)| list.is_empty()) {
            player.combat.to_draw = None;
        }
        let members = story::party(player)?;
        player.combat.sparing = objective.is_some_and(|o| !o.knock_out.is_empty()) || members.first().map(|host| kept_alive_about(player, host)).transpose()?.unwrap_or(false);
        let wanted = player.combat.sparing;
        // (Cull the Weak is of the toggle's own group: the non-lethal blows turn it off, and turning them off does not turn it on again.)
        if wanted {
            for member in &members {
                if !player.story.culls_off.contains(member) && player.bridge.has_passive(member, CULL)? {
                    player.story.culls_off.push(member.clone());
                }
            }
        } else if let Some(at) = player.story.culls_off.iter().position(|m| members.contains(m)) {
            let member = player.story.culls_off.remove(at);
            log_info!(LOG, "{member} takes Cull the Weak up again, the blows being lethal once more");
            player.bridge.call("TogglePassive", &[json!(member), json!(CULL)])?;
            return Ok(true);
        }
        for member in members {
            if player.bridge.hitpoints(&member)?.is_none_or(|hp| hp <= 0) || player.bridge.has_status(&member, NON_LETHAL.1)? == wanted {
                continue;
            }
            log_info!(LOG, "the party {} non-lethal blows (through {member})", if wanted { "takes up" } else { "gives up" });
            player.bridge.call("TogglePassive", &[json!(member), json!(NON_LETHAL.0)])?;
            return Ok(true);
        }
    }
    if !player.combat.sparing {
        player.combat.to_draw = None;
        return Ok(false);
    }
    // (What is broken under fire is shot at: the bows stay out, and are put away by whoever is about to strike the one spared, `blade_first`. Told to all with a bow out, the party drew its
    // blades after each shot at the hag's mushrooms, up to fifty steps in a row and four seconds a time, 2026-12-28.)
    if objective.is_some_and(|o| o.in_combat.is_some()) && player.combat.to_draw.is_none() {
        return Ok(false);
    }
    blade::draw_melee(player)
}

/// What the game tells of why it may have refused `who`'s blow at `target`, for the log: how far the one it was aimed at
/// stands and whether it is in the striker's sight, what is left of the turn's metres and actions, whether the striker
/// can act at all, whether its blows spare and its weapons are out.
pub(super) fn why_refused(player: &Player, who: &str, target: Option<&str>) -> String {
    let b = &player.bridge;
    let number = |n: Option<f64>| n.map_or("?".to_string(), |n| format!("{n:.1}"));
    let far = target.and_then(|target| b.distance(who, target).ok().flatten());
    let asked = |name: &str, args: &[serde_json::Value]| b.query(name, args).ok().flatten().and_then(|a| a.last().and_then(serde_json::Value::as_i64)) == Some(1);
    let held: Vec<&str> = INCAPACITATED.iter().copied().filter(|g| asked("HasActiveStatusWithGroup", &[json!(who), json!(g), serde_json::Value::Null])).collect();
    let seen = target.is_none_or(|target| asked("HasLineOfSight", &[json!(who), json!(target), serde_json::Value::Null]));
    format!(
        "{} m off{}, {} m of movement and {} actions left{}{}{}",
        number(far),
        if seen { "" } else { " and out of its sight" },
        number(b.resource(who, "Movement", 0).ok().flatten()),
        number(b.resource(who, "ActionPoint", 0).ok().flatten()),
        if held.is_empty() { String::new() } else { format!(", {}", held.join(" ")) },
        if b.has_status(who, NON_LETHAL.1).unwrap_or(false) { ", its blows non-lethal" } else { "" },
        if asked("IsWeaponUnsheathed", &[json!(who), serde_json::Value::Null]) { "" } else { ", its weapons away" }
    )
}

/// Those of the company who are met as enemies: knocked out wherever they are fought, whatever is pursued then. (The drow
/// was spared by the one objective that seeks her out: fought under another, a save loaded beside her with the grove's
/// errands owed, the party's blows were set to kill and she was dead in half a minute, 2026-12-18.)
///
/// Jaheira comes with the Harpers at whoever took Bhaal's gift, as they leave his temple: no answer of theirs keeps the peace. (The Dark Urge's party struck Jaheira to kill, 2026-12-24.)
const KEPT_ALIVE: [&str; 2] = [crate::play::story::walkthrough::MINTHARA, crate::play::story::walkthrough::JAHEIRA];
/// How near the party one of them stands, an enemy still, for the party's blows to be set to spare.
const KEPT_NEAR: f64 = 60.0;

/// Whether one of [`KEPT_ALIVE`] is an enemy still and stands near `host`.
fn kept_alive_about(player: &Player, host: &str) -> Result<bool, BridgeError> {
    for name in KEPT_ALIVE {
        let enemy = player.bridge.query("IsEnemy", &[json!(host), json!(name), serde_json::Value::Null])?.and_then(|a| a.last().and_then(serde_json::Value::as_i64)) == Some(1);
        if enemy && !player.bridge.is("IsDead", name)? && player.bridge.distance(host, name)?.is_some_and(|d| d <= KEPT_NEAR) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether `name` is knocked out, or won over, rather than killed: the objective has it so, or it is one of [`KEPT_ALIVE`].
pub(super) fn spared(objective: Option<&'static Objective>, name: &str) -> bool {
    KEPT_ALIVE.iter().any(|k| crate::bridge::osi::same(k, name)) || objective.is_some_and(|o| o.knock_out.iter().any(|k| crate::bridge::osi::same(k, name))) || won_over(objective, name)
}

/// Where those are who are to come out of the fight alive, and what life they have left (nought: none to spare): the enemies among them, and who of them lies beaten already, no enemy any more but for the game still one a blast finds. (Minsc lay
/// knocked out by Lae'zel's four blows, and Gale's chain lightning, thrown at a doppelganger, leapt to him: dead for good, and the save loaded, 2026-12-28.)
pub(super) fn spots_of_the_spared(player: &Player, objective: Option<&'static Objective>, foes: &[Foe]) -> Result<Vec<(crate::bridge::osi::Pos, i64)>, BridgeError> {
    let mut spots: Vec<(crate::bridge::osi::Pos, i64)> = foes.iter().filter(|f| spared(objective, &f.name)).map(|f| (f.at, f.hp)).collect();
    if !player.combat.sparing {
        return Ok(spots);
    }
    for name in objective.map_or(&[][..], |o| o.knock_out).iter().chain(&KEPT_ALIVE) {
        if foes.iter().any(|f| crate::bridge::osi::same(&f.name, name)) || crate::play::party::teammate(player, name) || player.bridge.in_party(name)? || player.bridge.is("IsDead", name)? {
            continue;
        }
        spots.extend(player.bridge.position(name)?.map(|at| (at, 0)));
    }
    Ok(spots)
}

/// Whether the objective has `name` won over by a spell: no blow at all is struck at them.
pub(super) fn won_over(objective: Option<&'static Objective>, name: &str) -> bool {
    objective.is_some_and(|o| o.won_over.iter().any(|k| crate::bridge::osi::same(k, name)))
}

/// The foes a spell or a shot may be aimed at: not those to be knocked out (only a blow spares them).
pub(super) fn to_shoot_at(foes: &[Foe], objective: Option<&'static Objective>) -> Vec<Foe> {
    foes.iter().filter(|f| !spared(objective, &f.name)).cloned().collect()
}

/// Reads a scroll `who`'s pack holds at an enemy worth it (see [`kit::pick`]; `cantrips`: a cantrip's too), and spends
/// it; the step, or None when it holds none to read now.
fn read_scroll(player: &mut Player, who: &str, t: &mut Turn, afar: &[Foe], focus: &[&str], cantrips: bool) -> Result<Option<Step>, BridgeError> {
    let Some((scroll, spell, cost, enemy)) = kit::pick(player, who, afar, focus, cantrips)? else { return Ok(None) };
    log_info!(LOG, "{who} reads a scroll of {spell} at {enemy}");
    player.combat.foes.insert(enemy.clone());
    player.combat.strikes(player.state.round);
    cast(player, who, t, spell, &cost, &enemy)?;
    kit::spend(player, who, scroll)?;
    Ok(Some(Step::Acted(format!("read a scroll at {enemy}"))))
}

/// How many enemies beside the one it would strike a caster looks for a way nearer to.
const OTHERS: usize = 3;

/// Has `who`, with nothing in its reach this turn, use a power that helps all the same (see [`arts::idle`]); the step, if it has one.
fn idle(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    let Some((power, target, cost)) = arts::idle(player, who, t, foes)? else { return Ok(None) };
    log_info!(LOG, "{who} uses {power} on {target} (nothing is within its reach)");
    cast(player, who, t, power, &cost, &target)?;
    Ok(Some(Step::Acted(format!("used {power}"))))
}

/// Whether `who` has done its own part of what is done once every member stands somewhere: it stands there (in the brain's mind,
/// where the others are still on their way in).
fn part_done(player: &Player, who: &str, done: &Done) -> Result<bool, BridgeError> {
    match done {
        Done::AllNear(obj, r) | Done::Looked(obj, r) => Ok(player.bridge.distance(who, obj)?.is_some_and(|d| d <= *r)),
        Done::Either(a, b) => Ok(part_done(player, who, a)? || part_done(player, who, b)?),
        _ => Ok(false),
    }
}

/// The status a sanctuary leaves: it ends with its keeper's first blow or harmful spell.
const SANCTUARY: &str = "SANCTUARY";

/// Whether one of those `o` wants kept alive lies dead or down.
fn guard_fallen(player: &mut Player, o: &Objective) -> Result<bool, BridgeError> {
    for kept in o.guard.iter().filter(|k| **k != story::HOST) {
        if player.bridge.hitpoints(kept)?.is_some_and(|hp| hp <= 0) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The statuses that hold an ally helpless until a hand helps it out of them.
const HELD: [&str; 3] = ["COL_NIGHTSONG_SOULCAGE", "LOW_CAZADORSPALACE_RITUAL_INCAPACITATED", "TIED_TO_CHAIR"];

/// How far off one held helpless is walked to, in metres (a few turns' walk).
const FREE_REACH: f64 = 45.0;
/// How far across a jump up to one held helpless on a raised spot is made from, in metres.
const JUMP_UP: f64 = 4.5;
/// How far short of it, across the ground, the foot of its raised spot is walked to.
const FOOT: f64 = 2.5;

/// How high above who stands at its foot one held helpless is reached from below, in metres (a cart's bed).
const REACH_UP: f64 = 2.6;
/// From how far across it is, in metres.
const FROM_BELOW: f64 = 2.2;
/// How far short of one reached from below its helper walks, in metres across.
const FOOT_BELOW: f64 = 1.5;
/// The mark, among what a turn has used, of a hand held up from below (once a turn: the game may refuse it).
const HELD_UP: &str = "help from below";

/// Whether `who` is held helpless in a way a hand ends (see [`HELD`]).
pub(super) fn held(player: &Player, who: &str) -> Result<bool, BridgeError> {
    for status in HELD {
        if player.bridge.has_status(who, status)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether no member of the party on its feet stands nearer `of` than `who` does (`of` itself, where it is of the party, is no
/// help to itself: Astarion, seized for Cazador's ritual, was the nearest to himself, and nobody else ever went to free him).
fn nearest_to(player: &mut Player, who: &str, d: f64, of: &str) -> Result<bool, BridgeError> {
    for member in story::party(player)? {
        if !crate::bridge::osi::same(&member, who)
            && !crate::bridge::osi::same(&member, of)
            && player.bridge.hitpoints(&member)?.is_some_and(|hp| hp > 0)
            && player.bridge.distance(&member, of)?.is_some_and(|other| other < d - 0.5)
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Frees one of those the walkthrough or the fight's plan (see `plans::captives`) wants kept alive who is held helpless in a
/// way a hand ends: helped by whoever stands near enough, else walked towards by the member nearest to it (or any who gets
/// there this turn), at a dash where the walk is longer than the turn's, while the others fight on. Before the bonus action
/// is spent on anything: the jump up to the captive takes it. And before anybody goes for an enemy. (Volo sits on a cart of smokepowder at the end of a burning
/// trail: he was blown up three times in the third round, 2026-12-16, with the fight as good as won.)
pub(super) fn free(player: &mut Player, who: &str, t: &mut Turn, guard: &[&'static str], movement: f64) -> Result<Option<Step>, BridgeError> {
    for &kept in guard {
        if crate::bridge::osi::same(kept, who) || !held(player, kept)? {
            continue;
        }
        let (Some(at), Some(d)) = (player.bridge.position(kept)?, player.bridge.distance(who, kept)?) else { continue };
        let Some(from) = player.bridge.position(who)? else { continue };
        let across = crate::bridge::osi::flat_distance(from, at);
        let up = at[1] - from[1];
        if t.actions == 0 && across <= FROM_BELOW && up.abs() <= REACH_UP {
            // (Beside it with the action gone on the way there: a fighter's surge frees it all the same.)
            if let Some(cost) = can_cast(player, who, t, SURGE, 0.0)? {
                log_info!(LOG, "{who} surges, to free {kept}");
                (t.surge_seen, t.actions) = (true, t.actions + 1);
                cast(player, who, t, SURGE, &cost, who)?;
                return Ok(Some(Step::Acted("surged".into())));
            }
            // (And one with no surge waits there for its next turn: got to Astarion with the last of its turn, the host walked off
            // again at the next enemy.)
            t.ready = Some(" (beside whom it frees next)");
            return Ok(None);
        }
        // (On ground a walk leads to, however it slopes: gone to right beside it. The rune Astarion is held in lies a metre and a
        // half over the hall's floor, up a stair: taken for a ledge, it was walked to the foot of, and no farther.)
        let level = story::chart::ground(player, at).is_some() && story::chart::walk_length(player, who, from, at)?.is_some();
        if d <= HELP_REACH || (level && across <= FROM_BELOW && up.abs() <= 1.0) {
            if t.actions == 0 {
                continue;
            }
            log_info!(LOG, "{who} frees {kept}");
            let cost = player.combat.costs.of("Target_Help");
            cast(player, who, t, "Target_Help", &cost, kept)?;
            return Ok(Some(Step::Acted(format!("freed {kept}"))));
        }
        // (A spot `back` metres short of it, towards the walker, at the height given.)
        let short_of = |back: f64, height: f64| [at[0] + (from[0] - at[0]) * back / across.max(0.1), height, at[2] + (from[2] - at[2]) * back / across.max(0.1)];
        // (On a cart's bed, not two metres up: a hand reaches there from the ground beside it. The jump up beside Volo was one to
        // thin air over the cart's edge, which the game made nothing of, two turns in a row.)
        let below = !level && up > 1.0 && up <= REACH_UP;
        if below && across <= FROM_BELOW && t.actions > 0 && !t.used.iter().any(|u| u == HELD_UP) {
            t.used.push(HELD_UP.to_string());
            log_info!(LOG, "{who} reaches up to {kept}, to free it ({across:.1} m across, {up:.1} m up)");
            let cost = player.combat.costs.of("Target_Help");
            cast(player, who, t, "Target_Help", &cost, kept)?;
            return Ok(Some(Step::Acted(format!("freed {kept}"))));
        }
        if !level && across <= JUMP_UP && up > 1.0 && (!below || t.used.iter().any(|u| u == HELD_UP)) {
            // (Up on a raised spot no walk leads to, as the Nightsong lies: jumped up to, beside it.)
            if t.bonus > 0 && t.actions > 0 && movement >= closing::LEAP_TAKES {
                let landing = short_of(BESIDE, at[1]);
                log_info!(LOG, "{who} jumps up beside {kept}, to free it");
                t.bonus -= 1;
                t.flight = Some((from, player.bridge.resource(who, "Movement", 0)?.unwrap_or(0.0), closing::LEAP_TAKES));
                player.bridge.call("UseSpellAtPosition", &[json!(who), json!("Projectile_Jump"), json!(landing[0]), json!(landing[1]), json!(landing[2]), json!(0)])?;
                t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: QUIET_TIME, charged: None, deed: Deed::Quiet, action: false, at: None });
                return Ok(Some(Step::Acted(format!("jumped up to {kept}"))));
            }
        } else if d <= FREE_REACH && (d <= movement + HELP_REACH + arts::stride(player, who, t)? || nearest_to(player, who, d, kept)?) {
            // (Over to it through the mists or the air first, which leaves the action to free it with.)
            if d > movement + HELP_REACH && arts::over_to(player, who, t, kept, at, movement)? {
                return Ok(Some(Step::Acted(format!("went over to {kept}, to free it"))));
            }
            if !t.dashed && d > movement + HELP_REACH {
                if let Some((dash, cost)) = arts::dash(player, who, t)? {
                    // (The metres are walked here: no run at an enemy with them.)
                    (t.dashed, t.ran_on) = (true, true);
                    log_info!(LOG, "{who} dashes, to free {kept} ({d:.0} m away)");
                    cast(player, who, t, dash, &cost, who)?;
                    return Ok(Some(Step::Acted("dashed".into())));
                }
            }
            let foot = if level { short_of(BESIDE, at[1]) } else { short_of(if below { FOOT_BELOW } else { FOOT }, from[1]) };
            // (No blow an enemy strikes at the one who goes is worth the captive's life.)
            t.freeing = true;
            let walked = walk_nearer(player, who, t, kept, foot, crate::bridge::osi::flat_distance(from, foot), 0.5, movement);
            t.freeing = false;
            if walked? {
                return Ok(Some(Step::Acted(format!("walked towards {kept}, to free it"))));
            }
        }
    }
    Ok(None)
}

/// What the story needs of `who` under fire, before any fighting: the fight's `objective`, where it is pursued now.
fn needed(player: &mut Player, who: &str, foes: &[Foe], objective: Option<&'static Objective>) -> Result<Option<&'static Objective>, BridgeError> {
    // (Not while one it is pursued with lies fallen: the Emperor alone dominates the crown, and is raised before anybody goes on.)
    if !closing::helm::errand(player, who, foes, objective)? {
        return Ok(None);
    }
    Ok(match objective {
        Some(o) if guard_fallen(player, o)? || part_done(player, who, &o.done)? || closing::stays_out(player, who, o)? => None,
        needed => needed,
    })
}

/// Walks the metres of `who`'s dash for what the story needs under fire, its action being spent on the dash; the step, if one was taken. (The party dashed for the Nautiloid's transponder
/// four rounds long and walked no step, for a walk was only ordered with an action left: it fell where it stood, 2026-12-26.)
pub(super) fn run_on(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64, objective: Option<&'static Objective>) -> Result<Option<Step>, BridgeError> {
    if !t.dashed || t.blows > 0 {
        return Ok(None);
    }
    match needed(player, who, foes, objective)? {
        Some(o) => closing::make_for(player, who, t, o, movement),
        None => Ok(None),
    }
}

/// Spends `who`'s action (or goes on with the attack it was spent on); None when there is nothing to spend it on.
pub(super) fn act(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64, objective: Option<&'static Objective>, focus: &[&str]) -> Result<Option<Step>, BridgeError> {
    if t.blows == 0 {
        tactics::situation(player, who, foes)?;
    }
    // (A Steel Watcher that has begun to burst: out of its reach first, before any blow.)
    if t.blows == 0 && closing::out_of_the_burst(player, who, t, movement)? {
        return Ok(Some(Step::Acted("walked out of a burst".into())));
    }
    // (A summon's blows are not the party's, and kill all the same: it leaves those to be knocked out alone.)
    let spare = to_shoot_at(foes, objective);
    let foes = if spare.len() < foes.len() && !story::party(player)?.iter().any(|member| crate::bridge::osi::same(member, who)) { &spare[..] } else { foes };
    let afar = to_shoot_at(foes, objective);
    // (With only those to be spared left, no spell or shot may be aimed at anyone: every member walks up to strike.)
    let only_spared = !foes.is_empty() && afar.is_empty();
    let stale = !foes.is_empty() && (t.again || player.combat.stalemate(player.state.round));
    t.closing_in = only_spared || stale;
    // (The extra attack's second blow is a blow: nothing else is done with it.)
    let whole = t.blows == 0;
    // (Who is to be won over comes before anything: an enemy till then, nobody's blow spared them by more than luck.)
    if whole && objective.is_some_and(|o| !o.won_over.is_empty()) {
        if let Some(step) = story_cast(player, who, t, objective, movement)? {
            return Ok(Some(step));
        }
    }
    // (What the story needs under fire before walking off: in the High Hall nothing was struck at, and the party walked off from the
    // nautiloid's mind flayers turn after turn, the way up left alone, 2026-12-17.)
    let breaking = !whole && objective.is_some_and(|o| closing::goes_on(t, o));
    let pursued = if whole || breaking { needed(player, who, foes, objective)? } else { None };
    if let Some(o) = pursued.filter(|_| breaking) {
        if let Some(step) = closing::make_for(player, who, t, o, movement)? {
            return Ok(Some(step));
        }
    }
    if let Some(o) = pursued.filter(|_| whole) {
        if let Some(step) = closing::go_through(player, who, t, o, movement)? {
            return Ok(Some(step));
        }
        if let Some(step) = closing::make_for(player, who, t, o, movement)? {
            return Ok(Some(step));
        }
        // (Got there: the spell the story wants cast there comes next, before any walk off from the fight.)
        if let Some(step) = story_cast(player, who, t, objective, movement)? {
            return Ok(Some(step));
        }
        // (Who is to cast it, under a sanctuary, strikes nobody on the way: a blow ends the sanctuary, and the Emperor struck a mind
        // flayer the turn Shadowheart warded him, and was cut down at twenty metres from the crown, 2026-12-17.)
        let caster = closing::casts_there(player, who, o, None)?;
        if let Some(step) = if caster { closing::hide(player, who, t)? } else { None } {
            return Ok(Some(step));
        }
        if caster && (player.bridge.has_status(who, SANCTUARY)? || closing::unseen(player, who)?) {
            (t.actions, t.blows, t.bonus) = (0, 0, 0);
            log_info!(LOG, "{who} keeps its sanctuary, or unseen: no blow on the way, for {}", o.name);
            return Ok(None);
        }
    }
    if whole {
        // (A place or a thing to break is only made for and struck: past that, or with no way there, the member fights on.)
        if let Some(o) = pursued.filter(|o| !matches!(o.goal, Goal::Reach(..) | Goal::Attack(..))) {
            t.actions -= 1;
            t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: QUIET_TIME, charged: None, deed: Deed::Quiet, action: false, at: None });
            let step = story::order(player, who, o)?;
            // (A walk or a climb it ordered runs its course before the turn goes on.)
            under_way(player, who, t, o.name)?;
            return Ok(Some(step));
        }
        if let Some(step) = story_cast(player, who, t, objective, movement)? {
            return Ok(Some(step));
        }
    }
    // (At a hard fight a burst out of the pack before any spell or blow of one's own that does less (see `kit::burst`), but for a cleric's guardians, and for what keeps somebody alive.)
    let packs = whole && !only_spared && afar.len() == foes.len() && objective.is_none_or(|o| o.knock_out.is_empty());
    let early = packs && player.combat.guarded.is_empty() && tactics::guardians_first(player, who, t, &afar, false)?.is_none();
    if whole && !mind::inside(foes) {
        if let Some((ally, d)) = tactics::downed_ally(player, who, foes)? {
            if d <= HELP_REACH {
                player.combat.helped.insert(guid(&ally).to_string(), Instant::now());
                log_info!(LOG, "{who} helps {ally} up");
                let cost = player.combat.costs.of("Target_Help");
                cast(player, who, t, "Target_Help", &cost, &ally)?;
                return Ok(Some(Step::Acted(format!("helped {ally} up"))));
            }
            if let Some(at) = player.bridge.position(&ally)? {
                if d - BESIDE <= movement && walk_nearer(player, who, t, &ally, at, d, BESIDE, movement)? {
                    return Ok(Some(Step::Acted(format!("walked over to {ally}, who is down"))));
                }
            }
        }
        // (A fight going badly is turned by a god's answer, and a chant that kills at its end is silenced before anything else.)
        if let Some(step) = arts::plea(player, who, t, foes)? {
            return Ok(Some(step));
        }
        if let Some(step) = arts::hush(player, who, t, &afar, movement)? {
            return Ok(Some(step));
        }
        if let Some(step) = arts::light(player, who, t, foes)? {
            return Ok(Some(step));
        }
        if let Some(step) = rescue(player, who, t, movement)? {
            return Ok(Some(step));
        }
        // (The last battle's allies before one's own blows: each comes once a fight, and the sooner the more it does.)
        if let Some(step) = arts::call(player, who, t, foes)? {
            return Ok(Some(step));
        }
        if let Some(step) = arts::feast(player, who, t, &afar, movement)? {
            return Ok(Some(step));
        }
        if let Some((power, target, cost)) = arts::first(player, who, t, &afar)? {
            log_info!(LOG, "{who} uses {power} on {target}");
            cast(player, who, t, power, &cost, &target)?;
            return Ok(Some(Step::Acted(format!("used {power}"))));
        }
        if let Some(kept) = stand_by(player, who, t, foes, objective.map_or(&[], |o| o.guard), movement)? {
            return Ok(Some(Step::Acted(format!("walked over to stand by {kept}"))));
        }
        if let Some(near) = turn_the_pack(player, who, t, foes, movement)? {
            return Ok(Some(Step::Acted(format!("walked up to {near} to turn the undead"))));
        }
        // A cleric its spirit guardians surround keeps among the enemies: they strike who is within their reach.
        if tactics::guarded(player, who)? {
            // (Within their reach, not right beside the enemy: the spots there are for those who strike with a weapon.)
            if let Some(enemy) = foes.iter().filter(|e| !e.asleep).min_by(|a, b| a.distance.total_cmp(&b.distance)).filter(|e| e.distance > tactics::GUARDIANS_REACH - BESIDE / 2.0) {
                if walk_nearer(player, who, t, &enemy.name, enemy.at, enemy.distance, tactics::GUARDIANS_REACH - BESIDE, movement)? {
                    return Ok(Some(Step::Acted(format!("walked up to {} with the spirit guardians", enemy.name))));
                }
            }
        }
        if let Some((spell, kept)) = ward(player, who, t, objective)? {
            return Ok(Some(Step::Acted(format!("cast {spell} on {kept}"))));
        }
        if arts::strip(player, who, t, &afar)? {
            return Ok(Some(Step::Acted("threw magic missiles at a shield".into())));
        }
        if early {
            if let Some(step) = kit::burst(player, who, t, &afar)? {
                return Ok(Some(step));
            }
        }
        // (The double before a command or a flask of one's own: called after them, it waited for a round in which there was nothing to command, and a fight of two rounds had none, 2026-12-29.)
        if arts::double_first(player, who, t, &afar)? {
            if let Some(step) = arts::double(player, who, t, foes)? {
                return Ok(Some(step));
            }
        }
        // (None of these is aimed at, or burns, one to be knocked out: a spell's hurt kills.)
        if let Some((spell, target, cost)) = tactics::control(player, who, t, &afar, focus, afar.len() < foes.len())? {
            // (Not into the way of one of the others who is on the walk: a moment later, once they stand.)
            if !super::blasts::walked_through(player, who, t, spell, &target, &afar)? {
                log_info!(LOG, "{who} casts {spell} on {target}");
                player.combat.strikes(player.state.round);
                cast(player, who, t, spell, &cost, &target)?;
                return Ok(Some(Step::Acted(format!("cast {spell}"))));
            }
            if held_back(player, t) {
                return Ok(Some(Step::Waited(format!("{who} holds {spell} back until the others stand"))));
            }
        }
        if let Some(step) = arts::double(player, who, t, foes)? {
            return Ok(Some(step));
        }
        if let Some(step) = arts::cloak(player, who, t, foes)? {
            return Ok(Some(step));
        }
    }
    if packs {
        if let Some(step) = kit::open(player, who, t, &afar)? {
            return Ok(Some(step));
        }
        if let Some(step) = if early { None } else { kit::burst(player, who, t, &afar)? } {
            return Ok(Some(step));
        }
        if let Some(step) = moves::open(player, who, t, &afar, focus, movement)? {
            return Ok(Some(step));
        }
    }
    let caster = tactics::caster(who);
    // (A fighter with an enemy beside it strikes one beside it: walking off would draw its free blow, and a bow drawn
    // in its face goes wide.)
    let reach = if only_spared || stale && !caster {
        f64::MAX
    } else if caster {
        SPELL_RANGE
    } else if pressed(foes) {
        MELEE_REACH
    } else {
        movement + MELEE_REACH
    };
    if whole && caster && !only_spared && !t.silenced && !foes.iter().any(|f| spared(objective, &f.name)) {
        // A caster whose slots are spent reads a scroll its pack holds sooner than it casts a cantrip (and its mind,
        // which a scroll's spell goes by, is the party's best).
        if tactics::ranged(player, who, t, false)?.is_none_or(|(_, cost)| cost.slot.is_none()) {
            if let Some(step) = read_scroll(player, who, t, &afar, focus, false)? {
                return Ok(Some(step));
            }
        }
    }
    if whole && caster && !only_spared {
        // From afar: where the enemy is in sight and in range, else from nearer, else at another that is.
        // (A slot in any fight, an easy one too: the party rests often, and what a rest gives back is spent.)
        let plain = tactics::ranged(player, who, t, false)?;
        // (Which of them, and at whom of those in range: what does the most by the sums.)
        let chosen = moves::chosen(player, who, t, &afar, foes, focus)?;
        if afar.len() == foes.len() {
            if let Some(step) = moves::bolt(player, who, t, &afar, focus, (plain.as_ref().map(|(spell, _)| *spell), chosen.as_ref().map(|(worth, ..)| *worth)))? {
                return Ok(Some(step));
            }
        }
        // (A spell that harms none of them gives way to a cantrip that does.)
        let vain = plain.as_ref().is_some_and(|(spell, _)| !afar.iter().any(|e| arts::harms(spell, &e.name, foes)));
        if let Some((_, spell, enemy, cost)) = chosen.as_ref().filter(|_| vain) {
            return struck_from_afar(player, who, t, spell, enemy, cost);
        }
        if let Some((spell, cost)) = plain {
            let afar = arts::harmed(spell, &afar, foes);
            let range = cost.range.unwrap_or(SPELL_RANGE).min(SPELL_RANGE);
            let Some(enemy) = tactics::target(&afar, focus, &t.out_of_reach, range) else { return Ok(None) };
            // (One in range but out of sight, round a corner or up a ledge, is walked nearer too: half the way, for
            // a line of sight.)
            let want = if enemy.distance <= range { (enemy.distance / 2.0).max(OUT_OF_SIGHT_NEAR) } else { range - WELL_WITHIN };
            if enemy.seen
                && (range..range + JUST_OUT).contains(&enemy.distance)
                && !t.stepped.contains(&enemy.name)
                && tactics::health(player, who)?.is_none_or(|share| share >= player.campaign.difficulty.share(HURT_CASTER))
            {
                // (Just out of range: the engine's own walk up, as a player's click on it makes. It finds its own way
                // (a hop down to a lower rock) or refuses, where the map's walk led nowhere nearer.)
                t.stepped.push(enemy.name.clone());
                player.combat.foes.insert(enemy.name.clone());
                player.combat.last_target = Some(enemy.name.clone());
                player.combat.strikes(player.state.round);
                log_info!(LOG, "{who} casts {spell} at {} from just out of range, the engine walking up", enemy.name);
                t.walk_up = true;
                cast(player, who, t, spell, &cost, &enemy.name)?;
                t.walk_up = false;
                return Ok(Some(Step::Acted(format!("struck at {}", enemy.name))));
            }
            // (A caster hurt stays where it is: walked up to an ogre at one hit point, it went down again and again.)
            let hurt = tactics::health(player, who)?.is_some_and(|share| share < player.campaign.difficulty.share(HURT_CASTER));
            // (One beyond what this turn's walk brings into range is not gone after while another is in range as it stands.)
            let another = afar.iter().filter(|e| e.seen && !e.asleep && e.distance <= range).min_by_key(|e| e.hp);
            // (Nor one out of sight: Gale walked nine metres for the raiser of a room of the dead, had it no more in sight there than before and the six others no longer either, and
            // read a scroll of protection instead, 2026-12-29.)
            let in_time = enemy.seen && enemy.distance - range <= movement || another.is_none();
            if !hurt && in_time && !(enemy.seen && enemy.distance <= range) && walk_nearer(player, who, t, &enemy.name, enemy.at, enemy.distance, want, movement)? {
                return Ok(Some(Step::Acted(format!("walked towards {}", enemy.name))));
            }
            let Some(enemy) = Some(enemy).filter(|e| e.seen && e.distance <= range).or(another) else {
                if let Some((_, spell, enemy, cost)) = chosen {
                    return struck_from_afar(player, who, t, spell, &enemy, &cost);
                }
                // (Nobody in range, and no way nearer to that one: nearer to whichever of the others there is a way to. The wizard
                // and the cleric passed six turns at a chasm's edge, the one enemy looked at being beyond it.)
                let mut others: Vec<&Foe> = afar.iter().filter(|e| e.name != enemy.name && !e.asleep).collect();
                others.sort_by(|a, b| a.distance.total_cmp(&b.distance));
                for other in others.into_iter().take(OTHERS).filter(|_| !hurt) {
                    let want = if other.distance <= range { (other.distance / 2.0).max(OUT_OF_SIGHT_NEAR) } else { range - WELL_WITHIN };
                    if walk_nearer(player, who, t, &other.name, other.at, other.distance, want, movement)? {
                        return Ok(Some(Step::Acted(format!("walked towards {}", other.name))));
                    }
                }
                return idle(player, who, t, foes);
            };
            let (_, spell, enemy, cost) = chosen.unwrap_or_else(|| (0.0, spell, enemy.name.clone(), cost));
            return struck_from_afar(player, who, t, spell, &enemy, &cost);
        }
    }
    // (With only those to be knocked out left, a caster still strikes from afar while one of them is far from falling: a
    // cantrip hurts it and cannot kill it yet. Walked up to her with a mace and a rapier instead, the cleric and the
    // warlock stood within the drow's reach turn after turn, 2026-12-18.)
    if whole && caster && only_spared && !t.silenced {
        if let Some((spell, cost)) = tactics::ranged(player, who, t, true)?.filter(|(_, cost)| cost.slot.is_none()) {
            let range = cost.range.unwrap_or(SPELL_RANGE).min(SPELL_RANGE);
            // (A cantrip strikes once more at the fifth, the eleventh and the seventeenth level.)
            let least = HALE_AFAR * (1 + (player.bridge.level(who)?.unwrap_or(1) + 1) / 6);
            let hale = foes.iter().filter(|e| e.seen && !e.asleep && e.distance <= range && e.hp >= least && !won_over(objective, &e.name));
            if let Some(enemy) = hale.min_by(|a, b| a.distance.total_cmp(&b.distance)) {
                player.combat.foes.insert(enemy.name.clone());
                player.combat.last_target = Some(enemy.name.clone());
                player.combat.strikes(player.state.round);
                log_info!(LOG, "{who} casts {spell} at {}, who is to be knocked out and far from falling ({} hit points)", enemy.name, enemy.hp);
                cast(player, who, t, spell, &cost, &enemy.name)?;
                return Ok(Some(Step::Acted(format!("struck at {}", enemy.name))));
            }
        }
    }
    // With the weapon: struck where it stands in reach, walked up to first where it does not.
    let first = blade::first_struck(foes, objective, stale);
    let foes = &first[..];
    let here = player.bridge.position(who)?.unwrap_or_default();
    // (Where the one chosen proves out of reach, the next: a barbarian at a tenth of its hit points let the redcap beside it be, its blows
    // meant for one across the glade it would not walk to, and a fighter at its full stood by five metres from another, 2026-12-18.)
    let mut tries = foes.len();
    while let Some(enemy) = tactics::target(foes, focus, &t.out_of_reach, reach).filter(|_| tries > 0) {
        tries -= 1;
        player.combat.foes.insert(enemy.name.clone());
        player.combat.last_target = Some(enemy.name.clone());
        // (Within the weapon's reach as far as the bot knows it: nearer than any spot a blow at this enemy was
        // refused from.)
        let refused_from = player.combat.too_far.get(&(who.to_string(), enemy.name.clone())).copied();
        let within = refused_from.is_none_or(|d| enemy.distance < d - NEARER);
        let hovers = (enemy.at[1] - here[1]).abs() > HOVERS;
        if tactics::in_reach(here, enemy) && within && whole && !hovers && enemy.distance > TOO_FAR && !t.stepped.contains(&enemy.name) {
            // (Right up to it first, where the turn's metres allow: the game steps nobody in. Once: where the step
            // leads no nearer, among the fallen and the party's own, the blow is struck from here.)
            t.stepped.push(enemy.name.clone());
            if walk_nearer(player, who, t, &enemy.name, enemy.at, enemy.distance, BESIDE, movement)? {
                return Ok(Some(Step::Acted(format!("stepped up to {}", enemy.name))));
            }
        }
        // (A class's own blow in place of a plain one, where there is one for this enemy: in place of the extra attack's too, which costs no action of its
        // own (lent for the asking, taken back below). Lae'zel's dice went on the first blow of a turn alone, 2026-12-23.)
        if tactics::in_reach(here, enemy) && within && !spared(objective, &enemy.name) {
            t.actions += u32::from(!whole);
            let own = classes::blow(player, who, t, enemy);
            t.actions -= u32::from(!whole);
            if let Some((spell, mut cost)) = own?.filter(|(spell, _)| whole || !moves::is_cast(spell)) {
                player.combat.strikes(player.state.round);
                log_info!(LOG, "{who} uses {spell} on {}", enemy.name);
                let more = if whole { classes::extra_blows(player, who, t)? } else { t.blows.saturating_sub(1) };
                cost.action = whole;
                t.used.push(spell.to_string());
                cast(player, who, t, spell, &cost, &enemy.name)?;
                t.blows = if moves::is_cast(spell) { 0 } else { more };
                return Ok(Some(Step::Acted(format!("struck at {}", enemy.name))));
            }
        }
        if tactics::in_reach(here, enemy) && within && spared(objective, &enemy.name) && blade::blade_first(player, who, t, &enemy.name)? {
            return Ok(Some(Step::Acted("drew its blade for one to be spared".into())));
        }
        if tactics::in_reach(here, enemy) && within {
            if whole {
                t.actions -= 1;
                t.blows = classes::extra_blows(player, who, t)?;
            } else {
                t.blows -= 1;
            }

            // (The blow with what is in hand, as the hotbar's attack is: the story's own `Attack` wants a path up
            // to the enemy, and is refused against one that hovers within the weapon's reach.)
            // Two ways to order a blow, each refused where the other is not: the story's `Attack` walks the last
            // step up to the enemy but wants a path to its feet (refused against one that hovers in reach); the
            // hotbar's blow is struck from where the striker stands (refused a step too far). So the first for an
            // enemy on the striker's floor, the second for one above it, and the other of the two when the game
            // refuses (see `settled`).
            // Before either, the hotbar's blow struck without a step: the engine plans no walk up for it, and so
            // cannot fail to find one (among allies crowding one enemy, on a stair, it finds none and refuses the
            // blow of one who stands well within reach).
            let knows = |spell: &str| t.knows.as_ref().is_some_and(|k| k.contains(&spell));
            let way = t.refused_blows % WAYS;
            let swing = knows(SWING) && (hovers != (way == 2));
            let rooted = knows(SWING) && way == 0;
            log_info!(LOG, "{who} attacks {} ({:.1} m off, way {way})", enemy.name, enemy.distance);
            player.combat.strikes(player.state.round);
            // (A barbarian's first blow of the turn is a reckless one: every blow of the turn then lands more often.)
            // (Struck from where the barbarian stands, so only at an enemy right beside it; refused, the plain blow
            // is ordered next.)
            let bared = player.campaign.difficulty.reckless(tactics::raging(player, who)?, foes.iter().filter(|e| !e.asleep && e.distance <= NEAR_BARED).count());
            let reckless = bared && whole && enemy.distance <= BESIDE + 0.5 && !hovers && knows(tactics::RECKLESS) && !t.used.iter().any(|u| u == tactics::RECKLESS);
            // (At one to be knocked out, the story's plain attack first: it was seen to spare. Refused, the blow struck
            // from where the striker stands, then the one walked up to, while the enemy is far from falling: no blow
            // kills it then, whatever the game makes of the party's blows being non-lethal. The story's attack alone,
            // ordered three times in a third of a second, left four members standing about the drow for four minutes,
            // 2026-12-18. The others of such a fight are struck as in any.)
            let reckless = reckless && !spared(objective, &enemy.name);
            let (rooted, swing) = if spared(objective, &enemy.name) { (way == 1 && enemy.hp >= HALE, way == 2 && enemy.hp >= HALE) } else { (rooted, swing) };
            let swung = match (reckless, rooted, swing) {
                (true, ..) => {
                    t.used.push(tactics::RECKLESS.to_string());
                    player.bridge.use_spell_here(who, tactics::RECKLESS, &enemy.name)?
                }
                (false, true, _) => player.bridge.use_spell_here(who, SWING, &enemy.name)?,
                (false, false, true) => player.bridge.use_spell(who, SWING, &enemy.name)?,
                (false, false, false) => player.bridge.attack(who, &enemy.name)?,
            };
            if !swung {
                log_warning!(LOG, "the engine refused the attack");
            }
            let deed = if reckless { Deed::Spell(tactics::RECKLESS.to_string()) } else { Deed::Blow };
            t.doing = Some(Doing { since: Instant::now(), seq: player.state.cursor, done: None, wait: ACTION_TIME, charged: None, deed, action: whole, at: Some(enemy.name.clone()) });
            return Ok(Some(Step::Acted(format!("struck at {}", enemy.name))));
        }
        let beside = refused_from.map_or(BESIDE, |d| (d - 2.0 * NEARER).clamp(CLOSEST, BESIDE));
        if walk_nearer(player, who, t, &enemy.name, enemy.at, enemy.distance, beside, movement)? {
            return Ok(Some(Step::Acted(format!("walked towards {}", enemy.name))));
        }
        if !within && !t.out_of_reach.contains(&enemy.name) && (movement >= LEAST_WALK + 0.2 || t.dashed || !whole) {
            // (No nearer to be had this turn: another enemy.)
            t.out_of_reach.push(enemy.name.clone());
        }
        if whole && !t.dashed && !t.out_of_reach.contains(&enemy.name) && movement < LEAST_WALK + 0.2 {
            // Out of movement and not there yet: a dash (the action) takes the member as far again (where the walk it
            // buys is one the member would make: else the action goes to a shot).
            // (Nor where a shot or a cantrip reaches an enemy now: dashed the last metres, a druid had only its off hand's
            // blow left for the turn, where a thorn whip from where it stood struck harder.)
            let shot_reaches = !caster
                && objective.is_none_or(|o| o.knock_out.is_empty())
                && tactics::ranged(player, who, t, true)?.is_some_and(|(_, cost)| afar.iter().any(|e| e.seen && e.distance <= cost.range.unwrap_or(SPELL_RANGE).min(SPELL_RANGE)));
            if closing::dash_wasted(player, who, t, &enemy.name, enemy.at, beside)? {
                log_info!(LOG, "{who} does not dash towards {}: the walk it buys would not be made", enemy.name);
                t.out_of_reach.push(enemy.name.clone());
            } else if shot_reaches {
                log_info!(LOG, "{who} does not dash towards {}: a shot reaches from here", enemy.name);
                t.out_of_reach.push(enemy.name.clone());
                break;
            } else if let Some((dash, cost)) = arts::dash(player, who, t)? {
                log_info!(LOG, "{who} dashes towards {} ({:.0} m away)", enemy.name, enemy.distance);
                t.dashed = true;
                cast(player, who, t, dash, &cost, who)?;
                return Ok(Some(Step::Acted("dashed".into())));
            }
        }
        if !t.out_of_reach.contains(&enemy.name) {
            break;
        }
    }
    // (Walked off from only where no walk nearer an enemy was to be had: where the way is open, as it was once the Abbey's door was picked, the stalemate closes in. It was the
    // other way about, every member walking off in one turn and towards the cultists in the next, fifty rounds, 2026-12-21.)
    if whole && withdraw(player, who, t, foes, movement)? {
        return Ok(Some(Step::Acted("walked off from a fight nothing can be struck in".into())));
    }
    // No enemy the weapon gets to this turn: a power that readies it, or shields one of the party, for the blows to come. (Not where
    // a shot reaches one in sight: the action goes to the shot below, not to a power on oneself: Astarion overloaded himself with a
    // crossbow in hand and a cultist five metres off, and the party fell, 2026-12-21.)
    let shootable = !caster
        && objective.is_none_or(|o| o.knock_out.is_empty())
        && tactics::ranged(player, who, t, true)?.is_some_and(|(_, cost)| afar.iter().any(|e| e.seen && e.distance <= cost.range.unwrap_or(SPELL_RANGE).min(SPELL_RANGE)));
    if whole && !caster && !only_spared && !shootable {
        if let Some(step) = idle(player, who, t, foes)? {
            return Ok(Some(step));
        }
    }
    // No enemy the weapon gets to this turn: at a hard fight, a scroll the pack holds read on itself (haste, a mirror
    // image, a stoneskin ...), once a fight; the round the party closes in is the round to ready oneself in.
    if whole && !caster && !t.silenced && !only_spared && !tactics::raging(player, who)? {
        // (Haste alone where a shot reaches one of them.)
        if let Some((scroll, spell, cost, hasted)) = kit::ward(player, who, foes)?.filter(|ward| ward.3 || !shootable) {
            log_info!(LOG, "{who} reads a scroll of {spell} on itself");
            cast(player, who, t, spell, &cost, who)?;
            kit::spend(player, who, scroll)?;
            if hasted {
                // (Haste's second action is there the turn it is read.)
                t.actions += 1;
            }
            return Ok(Some(Step::Acted(format!("read a scroll of {spell} on itself"))));
        }
    }
    // No enemy the weapon gets to this turn: a grenade the pack holds thrown where two enemies or more stand in its
    // burst and none of the party (a rage stops no throw), where nobody is to be knocked out.
    let sure = whole && !caster && moves::rogue::sure_shot(player, who, t, &afar)?;
    if whole && !sure && !caster && !(shootable && mind::inside(foes)) && objective.is_none_or(|o| o.knock_out.is_empty()) {
        if let Some((grenade, spell, cost, enemy)) = kit::grenade(player, who, foes, 0)? {
            log_info!(LOG, "{who} throws {} at {enemy}", kit::short(grenade));
            player.combat.foes.insert(enemy.clone());
            player.combat.strikes(player.state.round);
            cast(player, who, t, spell, &cost, &enemy)?;
            kit::spend(player, who, grenade)?;
            return Ok(Some(Step::Acted(format!("threw a grenade at {enemy}"))));
        }
    }
    // No enemy the weapon gets to this turn: a scroll the pack holds read at one worth it (a fighter's twenty scrolls
    // went unread through a lost fight), where nobody is to be knocked out and its reader is in no rage.
    if whole && !sure && !caster && !t.silenced && objective.is_none_or(|o| o.knock_out.is_empty()) && !tactics::raging(player, who)? {
        // (A cantrip's scroll only by one with no shot of its own.)
        let cantrips = tactics::ranged(player, who, t, true)?.is_none();
        if let Some(step) = read_scroll(player, who, t, &afar, focus, cantrips)? {
            return Ok(Some(step));
        }
    }
    if whole && !sure && !caster && objective.is_none_or(|o| o.knock_out.is_empty()) {
        if let Some(step) = kit::hurl(player, who, t, &afar, focus)? {
            return Ok(Some(step));
        }
    }
    // A shot at one in sight with the bow or crossbow carried (the extra attack's second blow may be one too), else a
    // cantrip, for who knows one.
    let again = std::mem::take(&mut t.blows) > 0 && !whole;
    // (Nor a shot where somebody is to be knocked out: drawing the bow would leave the melee weapons away.)
    if (whole || again) && !caster && objective.is_none_or(|o| o.knock_out.is_empty()) {
        if again {
            // (The second blow of an attack costs no action of its own: lent for it, and taken back below where none is shot.)
            t.actions += 1;
        }
        let shot = tactics::ranged(player, who, t, true)?.filter(|(spell, _)| whole || *spell == tactics::SHOT);
        if let Some((spell, mut cost)) = shot {
            let range = cost.range.unwrap_or(SPELL_RANGE).min(SPELL_RANGE);
            let in_range: Vec<Foe> = afar.iter().filter(|e| e.seen && e.distance <= range).cloned().collect();
            let mark = if whole && spell == tactics::SHOT { moves::rogue::marks(player, who, t, &in_range)? } else { None };
            if let Some(enemy) = mark.as_ref().or_else(|| tactics::target(&in_range, focus, &[], range)) {
                player.combat.foes.insert(enemy.name.clone());
                player.combat.last_target = Some(enemy.name.clone());
                player.combat.strikes(player.state.round);
                let extra = if whole && spell == tactics::SHOT { classes::extra_blows(player, who, t)? } else { 0 };
                let spell = if mark.is_some() { spell } else { kit::nock(player, who, spell, enemy, foes)? };
                // (With no arrow for it: a shot of the bow's own or the archer's in place of the plain one, the extra attack's second too: a battle master's dice
                // went unspent through a whole fight at range. The user, 2026-12-25: "make sure characters fully utilise all replenishable resources in battle".)
                let own = if spell == tactics::SHOT { moves::shot(player, who, t, enemy)? } else { None };
                let spell = own.map_or(spell, |(own, paid)| {
                    cost = paid;
                    own
                });
                log_info!(LOG, "{who} casts {spell} at {} (out of its weapon's reach)", enemy.name);
                cast(player, who, t, spell, &cost, &enemy.name)?;
                t.blows = extra;
                if let Some(doing) = t.doing.as_mut().filter(|_| again) {
                    doing.action = false;
                }
                return Ok(Some(Step::Acted(format!("struck at {}", enemy.name))));
            }
        }
        if again {
            t.actions -= 1;
        }
    }
    Ok(None)
}

/// Has `who` cast `spell` at `enemy`, in range and in sight.
fn struck_from_afar(player: &mut Player, who: &str, t: &mut Turn, spell: &'static str, enemy: &str, cost: &Cost) -> Result<Option<Step>, BridgeError> {
    player.combat.foes.insert(enemy.to_string());
    player.combat.last_target = Some(enemy.to_string());
    player.combat.strikes(player.state.round);
    log_info!(LOG, "{who} casts {spell} at {enemy}");
    cast(player, who, t, spell, cost, enemy)?;
    Ok(Some(Step::Acted(format!("struck at {enemy}"))))
}

/// How long a spell is held back in a turn for others who walk through where it would go off, in the game's time.
const HOLDS_BACK: std::time::Duration = std::time::Duration::from_secs(4);

/// Whether a spell is held back still for the others' walks: past that, something else is done with the action. (Told "nothing" for "a moment later", the turn was over: Gale stood idle in the
/// first round against Gortash, nine metres off, and before Hope's cell, with four enemies in sight, 2026-12-28.)
fn held_back(player: &Player, t: &mut Turn) -> bool {
    t.waits.get_or_insert_with(Instant::now).elapsed() < paced(player, HOLDS_BACK)
}

/// How long an enemy who has a hold on one of the party is left to play its turn.
const ANOTHER_S: std::time::Duration = std::time::Duration::from_secs(15);

/// Whether the turn of `who` is an enemy's to play, who has a hold on it (asked as the turn begins): it is given no order. (Gale, charmed by Haarlep, was played on against the party's enemies
/// as he saw them, his own spirit weapon first, and read a scroll of revivify over an imp, 2026-12-26.) After a while it is looked at again.
pub(super) fn another_s(player: &Player, who: &str, t: &mut Turn) -> Result<bool, BridgeError> {
    if let Some(since) = t.held {
        return Ok(since.elapsed() < ANOTHER_S);
    }
    if t.knows.is_some() || !player.bridge.in_party(who)? {
        return Ok(false);
    }
    let Some(status) = crate::play::party::controlling_status(player, who)? else { return Ok(false) };
    log_info!(LOG, "{who}'s turn is an enemy's to play ({status}): it is given no order");
    t.held = Some(Instant::now());
    Ok(true)
}

/// An action nothing was found to strike with, spent on what the pack holds rather than wasted: at a hard fight a scroll read on its reader (haste, a
/// mirror image, a stoneskin ...), a caster too (its spells found no enemy in sight), else a grenade where two enemies or more stand in its burst. (Wyll
/// passed turn after turn with six such scrolls and three bombs in his pack, against nineteen skeletons, and came out at six hit points, 2026-12-20.)
pub(super) fn spare_action(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    if kit::armed_again(player, who)? {
        return Ok(Some(Step::Acted("took its weapon up again".into())));
    }
    if t.actions == 0 || t.blows > 0 || t.silenced || foes.iter().all(|f| f.asleep) {
        return Ok(None);
    }
    if let Some(step) = kit::mend(player, who, t, player.campaign.difficulty.share(kit::MEND))? {
        return Ok(Some(step));
    }
    if let Some(step) = kit::flask(player, who, t, foes, player.campaign.difficulty.share(kit::MEND))? {
        return Ok(Some(step));
    }
    if !tactics::raging(player, who)? {
        if let Some((scroll, spell, cost, hasted)) = kit::ward(player, who, foes)? {
            log_info!(LOG, "{who} has nothing to strike at: a scroll of {spell} is read on itself");
            cast(player, who, t, spell, &cost, who)?;
            kit::spend(player, who, scroll)?;
            if hasted {
                // (Haste's second action is there the turn it is read.)
                t.actions += 1;
            }
            return Ok(Some(Step::Acted(format!("read a scroll of {spell} on itself"))));
        }
    }
    if let Some((grenade, spell, cost, enemy)) = kit::grenade(player, who, foes, 0)? {
        log_info!(LOG, "{who} has nothing to strike at: {} is thrown at {enemy}", kit::short(grenade));
        player.combat.foes.insert(enemy.clone());
        player.combat.strikes(player.state.round);
        cast(player, who, t, spell, &cost, &enemy)?;
        kit::spend(player, who, grenade)?;
        return Ok(Some(Step::Acted(format!("threw a grenade at {enemy}"))));
    }
    Ok(None)
}

/// Whether `who`, its action unspent and nothing found to do with it against `foes`, goes through its turn once more: what it took for out
/// of reach looked at afresh, and whoever is hale making for the enemy however long the way, as in a fight that stands still. Said in the
/// log when even that comes to nothing. (Of five hundred and sixty-eight turns sixty were passed so, the party standing about a chasm's
/// edge or behind one another's backs, and not a word of why, 2026-12-17.)
pub(super) fn once_more(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<bool, BridgeError> {
    let Some(near) = foes.iter().filter(|f| !f.asleep).min_by(|a, b| a.distance.total_cmp(&b.distance)).filter(|_| t.actions > 0 && t.blows == 0) else { return Ok(false) };
    let health = tactics::health(player, who)?;
    if !t.again && health.is_none_or(|share| share >= player.campaign.difficulty.share(HURT_CASTER)) {
        t.again = true;
        t.no_leap = false;
        t.out_of_reach.clear();
        t.stepped.clear();
        return Ok(true);
    }
    if moves::rogue::vanishes(player, who, t)? {
        return Ok(true);
    }
    log_info!(
        LOG,
        "{who} finds nothing to do with its action: {} is {:.0} m off{}, {} enemies in all ({:.0}% of its hit points, {} walks made, {} orders refused)",
        near.name,
        near.distance,
        if near.seen { "" } else { " and out of sight" },
        foes.len(),
        100.0 * health.unwrap_or(1.0),
        t.walks,
        t.refused
    );
    Ok(false)
}

/// Casts the next of the objective's wards on whoever it wants kept alive, in the fight itself (the talk that was
/// to follow them never came: the fight began as the party walked in): each spell once on each, by whoever knows it
/// and can pay for it, walking up where it is cast by touch. The spell and on whom, when one was cast.
fn ward(player: &mut Player, who: &str, t: &mut Turn, objective: Option<&'static Objective>) -> Result<Option<(&'static str, &'static str)>, BridgeError> {
    let Some(o) = objective else { return Ok(None) };
    // (Those of the fight for the crown are laid by [`closing::keep`], each in its time: the bond, cast on the way there, had the Emperor's hurt kill Shadowheart, 2026-12-24.)
    for &spell in o.wards.iter().filter(|_| o.casts.is_empty() || !o.won_over.is_empty()) {
        for &kept in o.guard.iter().filter(|k| **k != story::HOST) {
            if player.story.warded.contains(&(o.name, spell, kept)) || !player.bridge.has_spell(who, spell)? {
                continue;
            }
            let cost = player.combat.costs.of(spell);
            let turn_has = (!cost.action || t.actions > 0) && (!cost.bonus || t.bonus > 0) && !(t.silenced && cost.verbal);
            let Some(paid) = budget::payable(player, who, spell, &cost, 0.0)?.filter(|_| turn_has) else { continue };
            player.story.warded.push((o.name, spell, kept));
            log_info!(LOG, "{who} casts {spell} on {kept}");
            // (With the engine's own walk up: a ward is laid on by touch.)
            t.walk_up = true;
            cast(player, who, t, spell, &paid, kept)?;
            t.walk_up = false;
            return Ok(Some((spell, kept)));
        }
    }
    Ok(None)
}
