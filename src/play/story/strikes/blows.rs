//! Blows by hand at things: struck from beside them, by all who stand there, and left off once they do nothing ("dont spam attack on something that does
//! not work", the user, 2026-12-23).

use std::time::{Duration, Instant};

use super::super::{chart, travel, Objective, ATTACK_RANGE, LOG};
use super::Shot;
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::play::combat::budget::{self, Cost};
use crate::play::combat::things::{self, Way};
use crate::play::{Player, Step};
use crate::{log_debug, log_info};

/// How many rounds of blows in a row that leave a thing as whole as it was it is given, before it is struck no more.
const IN_VAIN: u32 = 3;
/// How many rounds of blows a thing that mends itself is given.
const VOLLEYS: u32 = 8;
/// How near a thing's middle one who strikes it by hand is to stand, and how near does where no walk leads nearer (big ones have theirs metres in).
const REACH: (f64, f64) = (1.5, 6.0);
/// How near a thing the others of the party are to stand to strike along, in metres, and by how much more than the one who leads the blows they may.
const BESIDE: (f64, f64) = (3.0, 1.0);

/// How near its middle a thing is struck past whatever stands about it, in metres: what is so near is the thing itself.
const AT_IT: f64 = 3.0;
/// How far one walks at most for a clear shot at a thing, in metres, and how near the spot is near enough.
const WALKS: (f64, f64) = (45.0, 1.0);
/// How much nearer the thing one goes who does not see it from where the map has the line open, in metres.
const NEARER: f64 = 3.0;
/// How long the walk to a clear shot may take.
const WALK_TIME: Duration = Duration::from_secs(20);
/// How near the spot of a clear shot one stands who gets no nearer, in metres, and how long after it was chosen that is taken for being there. (Gale stood a step and a half off it, where the
/// map had the way at its end, and was ordered there again every two seconds till the barrel in the counsellor's way was given up, fifteen seconds of them, 2026-12-28.)
const THERE: (f64, Duration) = (2.5, Duration::from_secs(4));
/// How far from the spot of another's clear shot the host stands to go along to it, and how far from the thing itself such a spot is, in metres: no nearer, what is shot at may burst.
const ALONG: (f64, f64) = (3.0, 6.0);
/// How long the host goes along to another's clear shot before the other is sent on alone.
const ALONG_TIME: Duration = Duration::from_secs(6);
/// How much of the line to a thing, at its end, is the thing's own: rubble and doors are walls to the map themselves, in metres.
const OWN: f64 = 2.0;

/// Whether the level's map has nothing between one who stands `from` and the thing at `at` (None where the level has no map).
fn open_line(player: &Player, from: Pos, at: Pos) -> Option<bool> {
    let map = player.state.level.as_deref().and_then(|level| player.travel.chart.maps.peek(level))?;
    let long = flat_distance(from, at).max(0.1);
    let short = 1.0 - (OWN / long).min(0.5);
    Some(map.grid.open_line(from, [from[0] + (at[0] - from[0]) * short, from[1] + (at[1] - from[1]) * short, from[2] + (at[2] - from[2]) * short]))
}

/// Brings `who` to where nothing of the level's map stands between it and the thing `obj` it is to shoot at, the nearest such spot by its walk: the step, or None where it has a clear shot
/// already, or no spot has one. (Three spells and two arrows went into the wall before the barrel in the counsellor's way, and the party climbed the inn's yard for a minute to come at it:
/// "characters just cannot reach the barrel", the user, 2026-12-24.)
pub(super) fn vantage(player: &mut Player, o: &Objective, who: &str, obj: &str) -> Result<Option<Step>, BridgeError> {
    let (Some(from), Some(at)) = (player.bridge.position(who)?, player.bridge.position(obj)?) else { return Ok(None) };
    if flat_distance(from, at) <= AT_IT || o.stays && player.bridge.is("IsCharacter", obj)? {
        return Ok(None);
    }
    // (The map knows no thin wall: what it holds for open is asked of the game, and one who sees nothing from an open spot goes nearer.)
    let walled = open_line(player, from, at) == Some(false);
    let balked = player.story.shot.walled.as_deref().is_some_and(|thing| same(thing, obj));
    if !walled && !balked && player.bridge.sees(who, obj)? {
        return Ok(None);
    }
    let nearer = if walled { f64::MAX } else { flat_distance(from, at) - NEARER };
    let sought = player.story.shot.vantage.clone().filter(|(thing, ..)| same(thing, obj));
    let (spot, since) = match sought {
        Some((_, spot, since)) => (spot, since),
        None => {
            let spots: Vec<Pos> = chart::footholds(player, at, ATTACK_RANGE - 1.0, chart::FOOTHOLDS)
                .into_iter()
                .filter(|spot| (AT_IT..nearer).contains(&flat_distance(*spot, at)) && open_line(player, *spot, at) == Some(true))
                .collect();
            let ways = chart::walks_to(player, who, from, &spots)?.unwrap_or_default();
            let best = spots.iter().zip(ways).filter_map(|(spot, way)| way.filter(|way| *way <= WALKS.0).map(|way| (way, *spot))).min_by(|a, b| a.0.total_cmp(&b.0));
            match best {
                Some((way, _)) => log_info!(LOG, "{}: something stands between {who} and {obj}: it walks {way:.0} m to a clear shot at it ({} such spots)", o.name, spots.len()),
                None => log_info!(LOG, "{}: something stands between {who} and {obj}, and no spot with a clear shot is to be walked to", o.name),
            }
            let spot = best.map(|(_, spot)| spot);
            player.story.shot.vantage = Some((obj.to_string(), spot, Instant::now()));
            (spot, Instant::now())
        }
    };
    let near = if since.elapsed() >= THERE.1.div_f64(player.speed.max(1.0)) { THERE.0 } else { WALKS.1 };
    let Some(spot) = spot.filter(|spot| flat_distance(from, *spot) > near && since.elapsed() < WALK_TIME) else { return Ok(None) };
    let towards = format!("a clear shot at {obj}");
    player.travel.heading(&towards, o.name);
    // (The host goes along with one of the others: whoever is linked to it follows it, and was drawn back from half way, every time. Gale went to and fro two metres from where he was to
    // cast from, the host still behind him, till the doll that hexed Mayrina was given up, 2026-12-29.)
    // (The host first, and the other once it is there: the two went by one way of the map, each found at the other's end of it, and both were ordered on at every step. Gale stood four metres
    // from his clear shot at the barrel in the counsellor's way till it was given up, fifteen seconds in the burning inn, 2026-12-30.)
    if let Some(host) = player.story.host().filter(|host| !same(host, who) && !o.stays && flat_distance(spot, at) > ALONG.1).map(str::to_string) {
        if let Some(here) = player.bridge.position(&host)?.filter(|here| flat_distance(*here, spot) > ALONG.0 && since.elapsed() < ALONG_TIME) {
            if chart::hop(player, &host, here, spot, &format!("{towards}, along with who takes it"), o.name)? != Some(true) {
                travel::walk_to(player, &host, spot, "bg3bot_stand")?;
            }
            return Ok(Some(Step::Acted(format!("{}: going along to a clear shot", o.name))));
        }
    }
    if player.story.shot.sent.as_ref().is_some_and(|(sent, at)| same(sent, who) && at.elapsed() < ORDERED_ON) {
        return Ok(Some(Step::Waited(format!("{}: walking to a clear shot", o.name))));
    }
    player.story.shot.sent = Some((who.to_string(), Instant::now()));
    if chart::hop(player, who, from, spot, &towards, o.name)? != Some(true) {
        travel::walk_to(player, who, spot, "bg3bot_stand")?;
    }
    // (Another's walk is not the host's: noted as the host's own, the host was "on its way" there already, and was sent nowhere, 2026-12-28.)
    if player.story.host().is_some_and(|host| !same(host, who)) {
        player.travel.walk = None;
    }
    Ok(Some(Step::Acted(format!("{}: walking to a clear shot", o.name))))
}

impl Shot {
    /// Whether `member` is off to where it shoots at a crystal or a wall from: not called back, nor waited for. (Wyll was sent to such a spot and called back to the party every two seconds,
    /// 2026-12-25: "stuck in secret chamber fix it", the user.)
    pub(in crate::play::story) fn sent_off(&self, member: &str) -> bool {
        self.sent.as_ref().is_some_and(|(sent, at)| same(sent, member) && at.elapsed() < LET_GO)
    }

    /// Whether the last `most` rounds of blows at `obj`, which has `life` hit points now, did nothing to it: it is struck no more.
    pub(in crate::play::story) fn struck_in_vain(&self, obj: &str, life: Option<i64>, most: u32) -> bool {
        self.blows.as_ref().is_some_and(|(at, had, rounds)| same(at, obj) && *had == life && *rounds >= most)
    }

    /// A round of blows at `obj` is ordered, which has `life` hit points before it.
    fn struck(&mut self, obj: &str, life: Option<i64>) {
        let before = self.blows.take().filter(|(at, had, _)| same(at, obj) && *had == life).map_or(0, |(_, _, rounds)| rounds);
        self.blows = Some((obj.to_string(), life, before + 1));
        self.blow = Some(Instant::now());
    }
}

/// How near the line of a shot nobody is to stand who is none of the party's, how near what it is aimed at, and how much higher or lower, in metres. (With a metre and a half off the line and
/// three past the door Lae'zel's arrow found the next of the Flaming Fists there, who walk about while it flies, 2026-12-28.)
const CLEAR_OF: (f64, f64, f64) = (2.0, 8.0, 2.5);
/// From how far off one walks up to a thing to strike it by hand, where a shot at it might hit somebody, in metres.
const WALKS_UP: f64 = 9.0;

/// Where those stand about `who` whom a shot gone wide would wrong: the living who are none of the party's.
fn onlookers(player: &Player, who: &str) -> Result<Vec<Pos>, BridgeError> {
    let around = player.bridge.characters_around(who, ATTACK_RANGE + CLEAR_OF.1)?;
    let others: Vec<&str> = around.iter().map(String::as_str).filter(|c| !same(c, who) && !crate::play::party::teammate(player, c)).collect();
    let mut stand = Vec::new();
    for (other, at) in others.iter().zip(player.bridge.positions(&others)?) {
        let Some(at) = at.filter(|_| !player.bridge.in_party(other).unwrap_or(false) && !player.bridge.is("IsDead", other).unwrap_or(false)) else { continue };
        // (Another turret is nobody to be spared: the two of the Arcane Tower's hall stand by one another, and neither was cast at for the other's sake, 2026-12-29.)
        if super::threshold(player, other)?.is_none() {
            stand.push(at);
        }
    }
    Ok(stand)
}

/// Whether one of the `others` stands in the line of a shot `from` one spot `at` another, or about what it is aimed at.
fn crossed(from: Pos, at: Pos, others: &[Pos]) -> bool {
    let along = [at[0] - from[0], at[2] - from[2]];
    let long = along[0].hypot(along[1]).max(0.1);
    others.iter().any(|other| {
        let off = [other[0] - from[0], other[2] - from[2]];
        let on = ((off[0] * along[0] + off[1] * along[1]) / long).clamp(0.0, long);
        let height = from[1] + (at[1] - from[1]) * (on / long);
        let beside_line = (off[0] - along[0] / long * on).hypot(off[1] - along[1] / long * on) <= CLEAR_OF.0 && (other[1] - height).abs() <= CLEAR_OF.2;
        beside_line || flat_distance(*other, at) <= CLEAR_OF.1 && (other[1] - at[1]).abs() <= CLEAR_OF.2
    })
}

/// Whether a shot of `who` at the thing `obj` might hit somebody who is none of the party's.
pub(super) fn endangers(player: &Player, who: &str, obj: &str) -> Result<bool, BridgeError> {
    let (Some(from), Some(at)) = (player.bridge.position(who)?, player.bridge.position(obj)?) else { return Ok(false) };
    Ok(crossed(from, at, &onlookers(player, who)?))
}

/// Orders a round of blows at the thing `obj`: `who` and all of the party who stand beside it or have it in sight each do what harms it most, a blow, a shot or a cantrip (see
/// [`things::way`]). False, and nothing ordered, where the last rounds did nothing to it. (Nobody shoots or casts at it past a bystander: Gale's fire bolt at the jammed door in the burning inn
/// hit the Flaming Fist who hacked at the same door, and the eight of them fell on the party, 2026-12-28. Whoever is near goes up and strikes by hand instead.)
pub(in crate::play::story) fn round(player: &mut Player, who: &str, obj: &str, name: &str) -> Result<bool, BridgeError> {
    let life = player.bridge.hitpoints(obj)?;
    // (What throws light blows off is missed by heavy ones now and then too: twice as many rounds.)
    let least = super::threshold(player, obj)?;
    // (What mends itself is whole again before every round but the one that breaks it.)
    let mends = things::mends(player, obj)?;
    // (What has no life left and stands all the same has taken all a blow can do to it, once more to be sure: the rusted statue of the creche, loose by the first, was struck three times over,
    // 2026-12-30.)
    let most = if mends {
        VOLLEYS
    } else if life == Some(0) {
        1
    } else if least.is_some() {
        2 * IN_VAIN
    } else {
        IN_VAIN
    };
    if player.story.shot.struck_in_vain(obj, life, most) {
        log_info!(LOG, "{name}: round after round of blows did nothing to {obj} ({life:?} hit points): it is struck no more");
        return Ok(false);
    }
    let fires = least.is_some() && player.bridge.is("IsCharacter", obj)?;
    let mut told = Vec::new();
    let members = crate::play::story::party(player)?;
    let others = onlookers(player, who)?;
    let thing = player.bridge.position(obj)?;
    for member in std::iter::once(who.to_string()).chain(members.into_iter().filter(|m| !same(m, who))) {
        let Some(far) = player.bridge.distance(&member, obj)?.filter(|far| *far <= ATTACK_RANGE) else { continue };
        if player.bridge.hitpoints(&member)?.is_none_or(|hp| hp <= 0) {
            continue;
        }
        // (The host has come up to it as near as the map leads: what is big has its middle metres in.)
        let sees = player.bridge.sees(&member, obj)?;
        let wrongs = match (player.bridge.position(&member)?, thing) {
            (Some(from), Some(at)) => crossed(from, at, &others),
            _ => false,
        };
        let beside = far <= BESIDE.0 + BESIDE.1 || same(&member, who) && far <= REACH.1 || wrongs && sees && far <= WALKS_UP;
        let sees = sees && !wrongs;
        let way = match least {
            // (By hand from beside it at the worst: a lucky blow does twice its dice.)
            Some(least) => things::through(player, &member, obj, (beside, sees), least)?.or_else(|| (beside && !fires).then_some((Way::Hand, 0.0))),
            None if mends => things::all_out(player, &member, obj, (beside, sees))?,
            None => things::way(player, &member, obj, (beside, sees), |player, spell| player.story.shot.useless(spell, obj))?,
        };
        let Some((way, does)) = way else { continue };
        let with = match &way {
            Way::Hand => {
                player.bridge.use_spell(&member, BY_HAND, obj)?;
                "a blow".to_string()
            }
            Way::Shot => {
                player.bridge.use_spell_here(&member, crate::play::combat::tactics::SHOT, obj)?;
                "a shot".to_string()
            }
            Way::Spell(spell) => {
                if spell.paid.slot.is_some() {
                    player.combat.ledger.charge(&member, &spell.paid, spell.spell);
                }
                player.bridge.use_spell_here(&member, &spell.order, obj)?;
                spell.order.clone()
            }
        };
        told.push(format!("{member} with {with} ({does:.0})"));
    }
    if told.is_empty() && fires {
        log_debug!(LOG, "{name}: nobody has anything from here that comes through to {obj}, which throws every light blow off");
        return Ok(false);
    }
    // (Nothing the data know harms it: the game's own order is tried. It takes the bow for it, which is none for where somebody stands by.)
    if told.is_empty() && !others.is_empty() {
        player.bridge.use_spell(who, BY_HAND, obj)?;
        told.push(format!("{who} by hand, for those who stand by"));
    } else if told.is_empty() {
        player.bridge.attack(who, obj)?;
        told.push(format!("{who} as the game has it"));
    }
    log_info!(LOG, "{name}: {obj} is struck ({life:?} hit points) by {}", told.join(", "));
    player.story.shot.struck(obj, life);
    Ok(true)
}

/// Breaks the thing `obj`, which mends itself within seconds: all of the party come to where they see it, then strike it at one moment, each with the most it has, until it falls between two of its
/// turns. Given up at once where nobody gets it in sight. (See [`things::mends`].)
pub(in crate::play::story) fn volley(player: &mut Player, o: &Objective, who: &str, obj: &str) -> Result<Step, BridgeError> {
    let (mut seen, mut walks) = (0, 0);
    for member in crate::play::story::party(player)? {
        if player.bridge.hitpoints(&member)?.is_none_or(|hp| hp <= 0) {
            continue;
        }
        if player.bridge.sees(&member, obj)? && player.bridge.distance(&member, obj)?.is_some_and(|d| d <= ATTACK_RANGE) {
            seen += 1;
        } else if vantage(player, o, &member, obj)?.is_some() {
            walks += 1;
        }
    }
    if walks > 0 {
        return Ok(Step::Waited(format!("{}: {walks} of the party come to where they see it", o.name)));
    }
    if seen > 0 && round(player, who, obj, o.name)? {
        player.story.shot.blow = Some(Instant::now());
        return Ok(Step::Acted(format!("{}: struck by all at once", o.name)));
    }
    log_info!(LOG, "{}: {obj} mends faster than the {seen} who see it break it: left", o.name);
    player.story.give_up(o.name);
    Ok(Step::Acted(format!("gave up on {}", o.name)))
}

/// Silences the turret `obj`, which shoots at whoever it sees and throws every light blow off: all who see it strike it at once with what comes through, round after round; where nobody does,
/// the host goes nearer.
pub(super) fn silence(player: &mut Player, o: &Objective, who: &str, obj: &str) -> Result<Step, BridgeError> {
    if player.story.shot.blow.is_some_and(|t| t.elapsed() < super::BLOW_EVERY.div_f64(player.speed.max(1.0))) && !landed(player, obj)? {
        return Ok(Step::Waited(format!("{}: a blow is on its way", o.name)));
    }
    let mut seen = false;
    for member in crate::play::story::party(player)? {
        seen = seen || player.bridge.sees(&member, obj)?;
    }
    if !seen && travel::hop(player, who, obj, o.name)? {
        return Ok(Step::Acted(format!("{}: walking into sight", o.name)));
    }
    if round(player, who, obj, o.name)? {
        return Ok(Step::Acted(format!("{}: struck at it", o.name)));
    }
    // (Seen from farther off than anybody casts, or by the one alone who has nothing for it: nearer first, and let be only from close by. All four of the Arcane Tower's turrets were given up in the
    // moment they came into sight, and shot 96 bolts into the party over the morning, a night's rest after each pass, 2026-12-29.)
    if player.bridge.distance(who, obj)?.is_some_and(|d| d > CLOSE_BY) && travel::hop(player, who, obj, o.name)? {
        return Ok(Step::Acted(format!("{}: nearer to it", o.name)));
    }
    log_info!(LOG, "{}: {obj} is let be, with nobody to break it from close by", o.name);
    player.story.give_up(o.name);
    Ok(Step::Acted(format!("gave up on {}", o.name)))
}

/// How near a turret the host has gone before it is given up, in metres.
const CLOSE_BY: f64 = 9.0;

/// Whether the last round of blows at `obj` has landed and harmed it: the next is struck at once, not when so many seconds are over.
pub(in crate::play::story) fn landed(player: &Player, obj: &str) -> Result<bool, BridgeError> {
    let shot = &player.story.shot;
    if shot.blow.is_none_or(|at| at.elapsed() < LANDS.div_f64(player.speed.max(1.0))) {
        return Ok(false);
    }
    let Some((_, had, _)) = shot.blows.as_ref().filter(|(at, ..)| same(at, obj)) else { return Ok(false) };
    Ok(player.bridge.hitpoints(obj)? != *had)
}

/// How long the blows of a round, and the bolts of those who stand farther off, take to land at the least.
const LANDS: Duration = Duration::from_millis(1500);

/// The blow with the weapon in hand at what stands beside one.
const BY_HAND: &str = "Target_MainHandAttack";

/// How near the ground right before a wall one stands who blasts it, in metres.
const BEFORE: f64 = 1.2;
/// How often one sent there is ordered on, and how long after the last such order nobody calls it back. (The game's own following takes one who stands idle back to the leader within half a
/// second: ordered on every 1.3 s, Wyll was on the ledge he was to shoot from and walked back up from it, 2026-12-25.)
const ORDERED_ON: Duration = Duration::from_millis(300);
/// (See [`ORDERED_ON`].)
const LET_GO: Duration = Duration::from_secs(3);

/// Breaks the way through the boards or the crumbling wall `obj` open: with the blast of force, which costs nothing and to which stone is weak, by whoever of the party knows it, then with
/// the weapons in hand. False once neither has done anything to it. (The game's own order to attack took the bow for it, from two metres off, and the shot failed at every one of nine
/// tries: the monastery's barricade stood whole, 2026-12-25.) The blast is cast from one of the `spots` before it, the next after two in vain: from round the corner, four of them went into the corner, and a stone wall
/// takes no harm of a blade ("still didnt manage to destroy wall fix it", the user, 2026-12-25).
pub(in crate::play::story) fn break_down(player: &mut Player, who: &str, obj: &str, spots: &[Pos], name: &str) -> Result<bool, BridgeError> {
    let life = player.bridge.hitpoints(obj)?;
    let vain = player.story.shot.blows.as_ref().filter(|(at, had, _)| same(at, obj) && *had == life).map_or(0, |(_, _, rounds)| *rounds);
    if vain >= 2 * IN_VAIN {
        log_info!(LOG, "{name}: {vain} rounds of blasts and blows did nothing to {obj} ({life:?} hit points): it is let be");
        return Ok(false);
    }
    let struck_just_now = player.story.shot.blow.is_some_and(|at| at.elapsed() < super::BLOW_EVERY.div_f64(player.speed.max(1.0)));
    let mut able = Vec::new();
    for member in crate::play::story::party(player)? {
        if player.bridge.hitpoints(&member)?.is_some_and(|hp| hp > 0) {
            able.push(member);
        }
    }
    // (What is out of an arm's reach of the host, a crystal on the rocks, is blasted alone.)
    let by_hand = player.bridge.distance(who, obj)?.is_some_and(|d| d <= BESIDE.0 + BESIDE.1);
    let least = super::threshold(player, obj)?;
    let mut paid = None;
    let mut caster = None;
    for member in &able {
        if caster.is_none() && player.bridge.has_spell(member, super::FORCE)? {
            caster = Some((member.clone(), super::FORCE.to_string()));
        }
    }
    if let (Some(least), None) = (least, &caster) {
        if let Some((member, order, cost)) = burst(player, &able, obj, least, vain / 2)? {
            (caster, paid) = (Some((member, order)), Some(cost));
        } else if strong_enough(player, &able, obj, least)?.is_empty() {
            log_info!(LOG, "{name}: a blow under {least:.0} does nothing to {obj}, and nobody along has more for it: it is let be");
            return Ok(false);
        }
    }
    // (Nobody knows the blast: whoever's shot or cantrip harms it most, where the blows by hand did nothing. The crystal of the first barrier before the Blood of Lathander was struck at from
    // behind the barrier six times over, each blow refused at once, and the Blood was given up, 2026-12-27.)
    if caster.is_none() && least.is_none() && (!by_hand || vain > 0) {
        let mut most = 0.0;
        for member in &able {
            let shot = things::way(player, member, obj, (false, true), |player, spell| player.story.shot.useless(spell, obj))?;
            let Some((way, does)) = shot.filter(|(_, does)| *does > most) else { continue };
            let order = match way {
                Way::Hand => continue,
                Way::Shot => crate::play::combat::tactics::SHOT.to_string(),
                Way::Spell(spell) => spell.order.clone(),
            };
            (most, caster) = (does, Some((member.clone(), order)));
        }
    }
    player.story.shot.breaking = caster.is_some().then(|| (who.to_string(), obj.to_string(), spots.to_vec(), name.to_string(), Instant::now()));
    // (Between two shots too the caster is held where it shoots from.)
    if struck_just_now && (by_hand || caster.is_none()) {
        return Ok(true);
    }
    match caster {
        Some((caster, order)) if vain % 3 != 2 || !by_hand || paid.is_some() => {
            let Some(before) = spots.get((vain / 2) as usize % spots.len().max(1)).copied() else { return Ok(false) };
            // (Up to it first, by the map's way: over a jump, where the spot is on a ledge. Nobody calls it back meanwhile.)
            let off = player.bridge.position(&caster)?.map_or(0.0, |at| flat_distance(at, before).max((at[1] - before[1]).abs()));
            if off > BEFORE && player.story.shot.up_to.as_ref().is_none_or(|(at, round, since)| !same(at, obj) || *round != vain / 2 || since.elapsed() < WALK_TIME) {
                if player.story.shot.up_to.as_ref().is_none_or(|(at, round, _)| !same(at, obj) || *round != vain / 2) {
                    log_info!(LOG, "{name}: {caster} walks {off:.0} m to where {obj} is blasted from");
                    player.story.shot.up_to = Some((obj.to_string(), vain / 2, Instant::now()));
                }
                send_up(player, who, &caster, before)?;
                return Ok(true);
            }
            player.story.shot.sent = Some((caster.clone(), Instant::now()));
            if struck_just_now {
                return Ok(true);
            }
            // (What only that spot sees is not shot at from another: the next is tried.)
            if off > BEFORE && !by_hand {
                log_info!(LOG, "{name}: {caster} does not get to where {obj} is blasted from ({off:.0} m off)");
                (0..2).for_each(|_| player.story.shot.struck(obj, life));
                return Ok(true);
            }
            log_info!(LOG, "{name}: {caster} casts {order} at {obj} ({life:?} hit points)");
            if let Some(paid) = &paid {
                player.combat.ledger.charge(&caster, paid, &order);
            }
            if order == super::FORCE || paid.is_some() {
                player.bridge.use_spell(&caster, &order, obj)?;
            } else {
                player.bridge.use_spell_here(&caster, &order, obj)?;
            }
        }
        _ => {
            // (By whose weapon harms it, the one that harms it most called up to it: stone takes nothing of a blade. The sewers' wall was struck at with Lae'zel's greatsword and Jaheira's
            // blade, Shadowheart and her mace a few steps behind them, and the party went round it, 2026-12-28.)
            let mut blunt = strong_enough(player, &able, obj, least.unwrap_or(0.0))?;
            let beside = |player: &Player, member: &str| player.bridge.distance(member, obj).ok().flatten().is_some_and(|d| d <= BESIDE.0 + BESIDE.1);
            if let (Some((does, ablest)), Some(before)) = (blunt.first().filter(|(_, member)| !beside(player, member)), spots.first().copied()) {
                let called = player.story.shot.up_to.as_ref().filter(|(at, ..)| same(at, obj)).map(|(.., since)| since.elapsed());
                if called.is_none_or(|since| since < WALK_TIME) {
                    if called.is_none() {
                        log_info!(LOG, "{name}: {ablest} is called up to {obj}, which its blows harm most ({does:.0} each)");
                        player.story.shot.up_to = Some((obj.to_string(), vain / 2, Instant::now()));
                    }
                    send_up(player, who, ablest, before)?;
                    return Ok(true);
                }
            }
            blunt.retain(|(_, member)| same(member, who) || beside(player, member));
            let striking: Vec<&str> = blunt.iter().map(|(_, member)| member.as_str()).collect();
            log_info!(LOG, "{name}: {} strikes {obj} by hand ({life:?} hit points)", if striking.is_empty() { "nobody whose blows harm it".to_string() } else { striking.join(", ") });
            for member in striking {
                player.bridge.use_spell(member, BY_HAND, obj)?;
            }
        }
    }
    player.story.shot.struck(obj, life);
    Ok(true)
}

/// Whose blows by hand do `least` to `obj` or more, and how much each does, the most first.
fn strong_enough(player: &mut Player, able: &[String], obj: &str, least: f64) -> Result<Vec<(f64, String)>, BridgeError> {
    let mut strong = Vec::new();
    for member in able {
        if let Some((_, does)) = things::way(player, member, obj, (true, false), |_, _| true)?.filter(|(_, does)| *does >= least) {
            strong.push((does, member.clone()));
        }
    }
    strong.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(strong)
}

/// The spells of thunder that stone takes whole, each with the dice of eight it rolls beyond the level of its slot, and the least slot it takes. (The orb second: at the sewers' wall it did
/// nothing, cast twice before each Shatter that broke it, 2026-12-31.)
const THUNDER: [(&str, i64, i64); 2] = [("Target_Shatter", 1, 2), (super::BREAKER, 2, 1)];

/// The slot of least level, from `lowest` on, with which a spell that rolls `more` dice of eight than its slot's level does `least` or more on the whole.
fn slot_for(least: f64, more: i64, lowest: i64) -> i64 {
    (lowest..=6).find(|slot| 4.5 * (slot + more) as f64 >= least).unwrap_or(6)
}

/// Who of `able` casts which spell at `obj`, a blow under `least` at which does nothing, and what it costs: the cheapest burst of thunder that breaks through. (Astarion stood by with two such
/// spells while the sewers' wall was struck at with swords, 2026-12-28.) After every two in vain the next of them has a try (`round`): six of his went off without a slot behind them, Gale with
/// all of his beside him, and Voss was given up for it, the same day.
fn burst(player: &mut Player, able: &[String], obj: &str, least: f64, round: u32) -> Result<Option<(String, String, Cost)>, BridgeError> {
    player.combat.costs.load(player.travel.chart.maps.game_dir.as_deref());
    let mut ways = Vec::new();
    for (spell, more, lowest) in THUNDER {
        for member in able {
            if player.story.shot.useless(spell, obj) || !player.bridge.has_spell(member, spell)? {
                continue;
            }
            let asked = Cost { slot: Some(slot_for(least, more, lowest)), ..player.combat.costs.of(spell) };
            if let Some(paid) = budget::payable(player, member, spell, &asked, 0.0)? {
                let order = player.combat.costs.ordered(spell, paid.slot);
                ways.push((member.clone(), order, paid));
            }
        }
    }
    let next = round as usize % ways.len().max(1);
    Ok(ways.into_iter().nth(next))
}

/// Those of `walls` that stand up to all that this party has: no way leads through one for now, for the host or for anybody led. (A companion was led to the sewers' wall over and over, the
/// others waiting for it at a ladder for a quarter of a minute, 2026-12-28.)
pub(in crate::play::story) fn withstanding(player: &mut Player, walls: Vec<String>) -> Result<Vec<String>, BridgeError> {
    let able = crate::play::story::party(player)?;
    for member in &able {
        if player.bridge.has_spell(member, super::FORCE)? {
            return Ok(Vec::new());
        }
    }
    let mut stand = Vec::new();
    for wall in walls {
        let Some(least) = super::threshold(player, &wall)? else { continue };
        if burst(player, &able, &wall, least, 0)?.is_none() && strong_enough(player, &able, &wall, least)?.is_empty() {
            stand.push(wall);
        }
    }
    Ok(stand)
}

/// Sends `member` up to `before`, where it strikes or blasts from, now and then while it is on its way.
fn send_up(player: &mut Player, who: &str, member: &str, before: Pos) -> Result<(), BridgeError> {
    if player.story.shot.sent.as_ref().is_some_and(|(sent, at)| same(sent, member) && at.elapsed() < ORDERED_ON) {
        return Ok(());
    }
    player.story.shot.sent = Some((member.to_string(), Instant::now()));
    if same(member, who) || chart::lead(player, member, before)? != Some(true) {
        travel::walk_to(player, member, before, "bg3bot_stand")?;
    }
    Ok(())
}

/// Goes on with the breaking of a way through that is under way ([`break_down`]), at every step until the thing is broken or let be: the step, or None while none is. (Seen to only as often as
/// the host, stood before the barrier, was found not to get on, every 1.3 s, the caster was led off by the game's own following each time.)
pub(in crate::play::story) fn go_on(player: &mut Player, name: &str) -> Result<Option<Step>, BridgeError> {
    let Some((who, obj, spots, by, since)) = player.story.shot.breaking.take() else { return Ok(None) };
    if by != name || since.elapsed() > LET_GO || player.state.in_combat() || player.bridge.hitpoints(&obj)?.is_none_or(|life| life <= 0) {
        return Ok(None);
    }
    Ok(break_down(player, &who, &obj, &spots, &by)?.then(|| Step::Acted(format!("{by}: breaking a way through"))))
}

/// Whether `who` has the thing `obj` in sight, by the game and with nothing of the level's map between them, within a shot of it.
fn clear_shot(player: &Player, who: &str, obj: &str) -> Result<bool, BridgeError> {
    let (Some(from), Some(at)) = (player.bridge.position(who)?, player.bridge.position(obj)?) else { return Ok(false) };
    Ok(flat_distance(from, at) < ATTACK_RANGE && open_line(player, from, at) == Some(true) && player.bridge.sees(who, obj)?)
}

/// Orders `who`'s blow at `obj` for the objective `o`: a thing is shot at where the shot is clear and harms it, else walked up to first. False once blows do nothing to it: the objective is given up. (The rusted
/// statue of the sunset, loosened by the first blast at it, was struck at for a minute more, its step done by the statue's facing alone: the user, 2026-12-20,
/// "character standing there doing nothing". The barrel in the counsellor's way was struck at ten times over from a ledge ten metres off, and whole still.)
pub(in crate::play::story) fn strike(player: &mut Player, o: &Objective, who: &str, obj: &str) -> Result<bool, BridgeError> {
    if player.bridge.is("IsCharacter", obj)? {
        log_info!(LOG, "{}: {who} attacks {obj}", o.name);
        player.bridge.attack(who, obj)?;
        player.story.shot.blow = Some(Instant::now());
        return Ok(true);
    }
    let life = player.bridge.hitpoints(obj)?;
    let tried = player.story.shot.blows.as_ref().is_some_and(|(at, had, _)| same(at, obj) && *had == life);
    if (tried || !clear_shot(player, who, obj)?) && !travel::walk_up(player, who, obj, REACH.0, REACH.1, o.name)? {
        return Ok(true);
    }
    if round(player, who, obj, o.name)? {
        return Ok(true);
    }
    player.story.give_up(o.name);
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_shoots_at_a_door_past_who_stands_by_it() {
        let (from, door) = ([0.0, 0.0, 0.0], [16.0, 0.0, 0.0]);
        assert!(crossed(from, door, &[[15.0, 0.0, 1.0]]), "one who hacks at the same door");
        assert!(crossed(from, door, &[[21.0, 0.0, 3.0]]), "one behind it");
        assert!(crossed(from, door, &[[4.0, 0.0, 1.5]]), "one the shot goes past");
        assert!(!crossed(from, door, &[[4.0, 0.0, 4.0]]), "well beside the line");
        assert!(!crossed(from, door, &[[-3.0, 0.0, 0.0]]), "behind the archer");
        assert!(!crossed(from, door, &[[5.0, 5.0, 0.0]]), "on the floor above");
    }

    #[test]
    fn a_thing_no_blow_harms_is_left_after_three_rounds() {
        let mut shot = Shot::default();
        for _ in 0..IN_VAIN {
            assert!(!shot.struck_in_vain("S_Barrel", Some(35), IN_VAIN), "struck still");
            shot.struck("S_Barrel", Some(35));
        }
        assert!(shot.struck_in_vain("S_Barrel", Some(35), IN_VAIN), "whole after three rounds");
        assert!(!shot.struck_in_vain("S_Barrel", Some(12), IN_VAIN), "the last round harmed it");
        assert!(!shot.struck_in_vain("S_Door", Some(35), IN_VAIN), "another thing");
        shot.struck("S_Barrel", Some(12));
        assert!(!shot.struck_in_vain("S_Barrel", Some(12), IN_VAIN), "counted afresh once harmed");
    }

    #[test]
    fn a_wall_is_burst_from_the_least_slot_that_breaks_through() {
        assert_eq!(slot_for(10.0, 2, 1), 1, "three dice, 13.5 on the whole");
        assert_eq!(slot_for(10.0, 1, 2), 2, "never under the spell's own slot");
        assert_eq!(slot_for(22.0, 2, 1), 3, "five dice, 22.5");
        assert_eq!(slot_for(50.0, 2, 1), 6, "the highest there is");
    }
}
