//! The party kept together in a fight: no member goes farther from the others than the leash, as they would have to come after it (a gap, a
//! platform, a wall between parts them, however near they stand), and a party that stands in more than one group gathers at one of them. (The user,
//! 2026-12-20: "i dont want battle to be separated"; 2026-12-21: "i dont want party members separated during battle fix it thanks"; 2026-12-22: "i
//! dont want party to be split during battle". The leash was thirty metres at first; then it was held to by the straight line to any one other, so
//! that two pairs parted freely, and nobody was called back where the walkthrough had somebody guarded.)

use std::time::{Duration, Instant};

use super::{beside, free_blows, leap_nearer, stage, steps_out};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::tactics::Foe;
use crate::play::combat::{acting, arts, can_cast, cast, tactics, Turn, LEAST_WALK, LOG, MAX_WALKS, SPELL_RANGE, STRIKE_IN};
use crate::play::story::chart::Walks;
use crate::play::{story, Player};

/// How far from every one of the party's other members a member does not walk in a fight, in metres (height counted: a floor off is far).
const PARTY_LEASH: f64 = 12.0;

/// How far from every one of the others a member does not walk in a fight against a crowd, in metres: a crowd takes apart whoever stands off from the
/// rest (the cloister's two dozen cut the party up one by one, a dasher among them chasing a different far target each round, 2026-12-21).
const CROWD_LEASH: f64 = 10.0;
/// How many enemies make a crowd for the leash.
const CROWD: usize = 8;
/// How many of a crowd within [`PRESSED`]'s metres of a member make the thick of it, where nobody comes to who stands clear: whoever is in there comes out. (Gale walked twenty metres from the
/// cloister's gallery down to Astarion, whom fifteen stood about, and both were down three rounds later, 2026-12-31.)
const THICK: usize = 4;
/// How much farther than the leash a member stands from the others before it is called back, in metres (a step beyond is no straying).
const SLACK: f64 = 3.0;
/// What a metre of the way another has to walk or jump to a member counts for beside a metre of the straight line between them: round a table is no
/// parting, round the house is one.
const WAY_COUNTS: f64 = 0.6;
/// How near an enemy holds a member where it stands, so that the others come to it, in metres: its reach and the step it takes (two guards three metres from the
/// Dark Urge held them, and nobody came, 2026-12-23).
const PINNED: f64 = 4.0;
/// How long a way to a member is looked for, in metres: whoever has farther to go stands apart from it, however near it looks.
const FARTHEST: f64 = 25.0;
/// What is added to how far one is that no way of [`FARTHEST`] metres leads to: over a chasm, up on a platform, behind a wall.
const PARTED: f64 = 100.0;
/// How many times the leash one goes from the others where the fight stands still, its enemies out of everybody's reach.
const LOOSE: f64 = 2.0;
/// How many enemies left are few, and how many times the leash one goes after them then: the fight is as good as won, and is over the sooner for every blade in it. (With six
/// skeletons left, then three, then two, Karlach and Lae'zel stood on their ledge under the leash and shot their bows, for four rounds, while the archers had Shadowheart down to
/// a hundredth of her life, 2026-12-24.)
const FEW: (usize, f64) = (4, 1.5);
/// How long the ground a member gets to is remembered while it stands still: a door opened meanwhile leads on.
const GROUND_AGE: Duration = Duration::from_secs(20);
/// How far a member moved is still where it was, in metres.
const SAME_SPOT: f64 = 0.5;
/// How near an enemy comes to whom the walkthrough has guarded before the party keeps by them, in metres, and how far above or below them at most.
const THREATENED: (f64, f64) = (18.0, 4.0);
/// What is noted of a turn in which nothing led back to the party: it is not looked for again.
const NO_WAY_BACK: &str = "no way back to the party";

/// How many levels below the host one of the party stands who is too weak for its fights.
const WEAKER: i64 = 2;

/// Whether `who` fights on the party's side, is to be kept alive by the walkthrough, and is too weak to stand before the others: it goes up to no enemy, and strikes what comes to it. (Minthara,
/// of the sixth level beside a party of the eighth, her torturers' 36 hit points left her, stepped through the mist to the warehouse's three guards sixteen metres off before anybody else had
/// moved, and was dead in the second round, 2026-12-25. Us dashed sixteen metres ahead of everybody at the helm's two cambions, and was dead within the round, twice over, 2026-12-26.)
pub(in crate::play::combat) fn frail(player: &Player, who: &str, foes: &[Foe]) -> Result<bool, BridgeError> {
    if super::helm::waits(player, who, foes)? {
        return Ok(true);
    }
    let Some(host) = player.story.host.clone() else { return Ok(false) };
    if same(&host, who) || !player.story.current().is_some_and(|o| o.guard.iter().any(|kept| same(kept, who))) {
        return Ok(false);
    }
    Ok(player.bridge.level(who)?.zip(player.bridge.level(&host)?).is_some_and(|(own, others)| own + WEAKER <= others))
}

/// The party leash in a fight against `foes` enemies: [`CROWD_LEASH`] against a crowd, else [`PARTY_LEASH`].
pub(super) fn leash(foes: usize) -> f64 {
    if foes >= CROWD {
        CROWD_LEASH
    } else {
        PARTY_LEASH
    }
}

/// How far one goes from the others in a fight against `foes` enemies: the leash, more of it where the fight stands still (`loose`) or [`FEW`] are left.
fn rope(foes: usize, loose: bool) -> f64 {
    leash(foes)
        * if loose {
            LOOSE
        } else if foes <= FEW.0 {
            FEW.1
        } else {
            1.0
        }
}

/// The ground one of the party gets to: from where, when it was looked at, and the walks (None where the map tells nothing).
#[derive(Debug, Clone)]
pub(in crate::play::combat) struct Ground {
    /// where the member stood
    from: Pos,
    /// when it was looked at
    since: Instant,
    /// its walks and jumps, [`FARTHEST`] metres of them
    walks: Option<Walks>,
}

/// One of the party that is on its feet.
struct Fellow {
    /// who
    name: String,
    /// where it stands
    at: Pos,
    /// its walks and jumps from there
    walks: Option<Walks>,
}

impl Fellow {
    /// How far this one is from `spot`: the straight line, or the way it has to go where that is much longer. One that no way leads to is
    /// [`PARTED`] from it. (Lae'zel flew ten metres to a wizard on his platform, forty-four by the way the others had to walk, and fought there
    /// alone, 2026-12-22.)
    fn apart(&self, spot: Pos) -> f64 {
        let straight = span(self.at, spot);
        match self.walks.as_ref().filter(|walks| walks.knows(spot)) {
            Some(walks) => walks.to(&[spot]).first().copied().flatten().map_or(PARTED + straight, |way| straight.max(way * WAY_COUNTS)),
            None => straight,
        }
    }
}

/// The metres between two spots, height counted.
fn span(a: Pos, b: Pos) -> f64 {
    (flat_distance(a, b).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// How far off the others are in another place altogether, in metres: nobody goes back to them out of a fight, nor is held by them. (Lae'zel, sent alone into the djinni's
/// jungle, stepped through the mists "to the party" two kilometres off, and struck at no dinosaur a step away, for that "would leave the party", 2026-12-27.)
const ELSEWHERE: f64 = 150.0;

/// Those of the party on their feet, with the ground each gets to.
fn fellows(player: &mut Player) -> Result<Vec<Fellow>, BridgeError> {
    let mut out = Vec::new();
    for name in story::party(player)? {
        if player.bridge.hitpoints(&name)?.is_none_or(|hp| hp <= 0) {
            continue;
        }
        let Some(at) = player.bridge.position(&name)? else { continue };
        let known = player.combat.grounds.get(&name).filter(|g| span(g.from, at) < SAME_SPOT && g.since.elapsed() < GROUND_AGE).map(|g| g.walks.clone());
        let walks = match known {
            Some(walks) => walks,
            None => {
                let walks = story::chart::walks_within(player, &name, at, FARTHEST)?;
                player.combat.grounds.insert(name.clone(), Ground { from: at, since: Instant::now(), walks: walks.clone() });
                walks
            }
        };
        out.push(Fellow { name, at, walks });
    }
    Ok(out)
}

/// How far one is from the party whose others are `apart` metres off, each: from the farthest of the nearer half of them. With everybody within
/// the leash of half the others no two groups can part (of four, a pair here and a pair there: each has but one by it, not two). For a summon,
/// from the nearest of them.
fn from_the_party(mut apart: Vec<f64>, summon: bool) -> f64 {
    apart.sort_by(f64::total_cmp);
    let near = if summon { 1 } else { apart.len().div_ceil(2) };
    apart.get(near.saturating_sub(1)).copied().unwrap_or(0.0)
}

/// Whether one now `now` metres from the party is a leaver at `then` metres: beyond `leash`, and farther than it stands (a walk back to them is
/// none that leaves them).
fn strayed(now: f64, then: f64, leash: f64) -> bool {
    then > leash && then > now
}

/// Whether a move of `who`'s from `from` to `at` leaves the party in a fight against `foes` enemies. Where the fight stands still (`loose`) the
/// straight line alone counts, and twice as much of it: somebody has to get to the enemies that are left.
/// The line alone counts, too, against the [`FEW`] that are left, and for one no way joins to the others where it stands: every step it could take was farther from them by the way
/// they would have to go, so that whoever was on a ledge of their own did not move for a whole fight.
/// Nor does one leave it who goes ahead of it by no more than such a stretch towards him whose fall ends the fight: the others come after ([`regroup`]).
/// (Nor does one leave the party who goes to one of it that lies down: Lae'zel was held by the leash as the Dark Urge lay nineteen metres off, 2026-12-23.)
pub(super) fn leaves(player: &mut Player, who: &str, from: Pos, at: Pos, foes: usize, loose: bool) -> Result<bool, BridgeError> {
    if super::refuge::fallen(player)?.iter().any(|(_, down)| span(*down, at) + LEAST_WALK < span(*down, from)) {
        return Ok(false);
    }
    let (others, own): (Vec<Fellow>, Vec<Fellow>) = fellows(player)?.into_iter().partition(|f| !same(&f.name, who));
    let far = |spot: Pos, line: bool| from_the_party(others.iter().map(|f| if line { span(f.at, spot) } else { f.apart(spot) }).collect(), own.is_empty());
    if far(from, true) >= ELSEWHERE {
        return Ok(false);
    }
    if player.combat.made_for.is_some_and(|lead| span(lead, at) + LEAST_WALK < span(lead, from)) && far(at, true) <= rope(foes, true) {
        return Ok(false);
    }
    let line = loose || foes <= FEW.0 || far(from, false) >= PARTED;
    Ok(strayed(far(from, line), far(at, line), rope(foes, loose)))
}

/// Whether a move of `who`'s through the air (a flight, a step through the mists) leaves the party.
pub(in crate::play::combat) fn strays(player: &mut Player, who: &str, foes: usize, from: Pos, at: Pos) -> Result<bool, BridgeError> {
    let loose = player.combat.stalemate(player.state.round);
    leaves(player, who, from, at, foes, loose)
}

/// The share of its life from which one who is guarded is well enough to be left for the fight's leader.
const WELL: f64 = 0.6;

/// Where those stand whom the walkthrough has the party guard and an enemy threatens: nobody is stood by for whom there is nothing to fear, nor, by one
/// who is `bold` (hale, and after the fight's leader), one who is well: Karlach and Lae'zel threw their weapons at Raphael for two rounds, kept by Hope
/// and Yurgir, whom nobody had touched, 2026-12-23. (Three
/// of the party kept to a circle round two customers, on the floors below Felogyr's top one and twenty metres off, while the fourth fought its
/// household alone, 2026-12-22.)
pub(super) fn watched(player: &mut Player, foes: &[Foe], bold: bool) -> Result<Vec<Pos>, BridgeError> {
    let mut out = Vec::new();
    for kept in player.combat.guarded.clone() {
        // (One who is well holds out while the hale go for the fight's leader.)
        if !(bold && tactics::health(player, kept)?.is_some_and(|share| share >= WELL)) {
            out.extend(player.bridge.position(kept)?.filter(|at| threatened(*at, foes)));
        }
    }
    Ok(out)
}

/// Whether one of `foes` able to strike is near enough to `at` to threaten whoever stands there.
fn threatened(at: Pos, foes: &[Foe]) -> bool {
    foes.iter().any(|e| !e.asleep && e.hp > 0 && flat_distance(e.at, at) <= THREATENED.0 && (e.at[1] - at[1]).abs() <= THREATENED.1)
}

/// The groups the party stands in, a number for each of its `count` members: those `joined` two by two, or by way of others, stand in one.
fn bands(count: usize, joined: impl Fn(usize, usize) -> bool) -> Vec<usize> {
    let mut band: Vec<usize> = (0..count).collect();
    for a in 0..count {
        for b in a + 1..count {
            if band[a] != band[b] && joined(a, b) {
                let (stays, goes) = (band[a], band[b]);
                band.iter_mut().filter(|n| **n == goes).for_each(|n| *n = stays);
            }
        }
    }
    band
}

/// The group of `bands` the others gather at, one and the same for everybody, that no two pass each other on the way: one with somebody `held` by
/// an enemy in reach (it cannot come), then the largest, then the one nearest an enemy (`near`, how far each member's nearest is). Before all that, one with nobody `beset`, in the thick of a
/// crowd.
fn home(bands: &[usize], held: &[bool], near: &[f64], beset: &[bool]) -> usize {
    let of = |band: usize| (0..bands.len()).filter(move |i| bands[*i] == band);
    let nearest = |band: usize| of(band).map(|i| near[i]).fold(f64::INFINITY, f64::min);
    let rank = |a: usize, b: usize| {
        let (held_a, held_b) = (of(a).any(|i| held[i]), of(b).any(|i| held[i]));
        let clear = |band: usize| !of(band).any(|i| beset[i]);
        clear(a).cmp(&clear(b)).then(held_a.cmp(&held_b)).then(of(a).count().cmp(&of(b).count())).then(nearest(b).total_cmp(&nearest(a))).then(b.cmp(&a))
    };
    bands.iter().copied().max_by(|a, b| rank(*a, *b)).unwrap_or(0)
}

/// The group of `bands` one of whom stands nearest to him the party makes for (`from_him`, how far each member is from him): the others come up to it, nobody is called back from there.
fn front(bands: &[usize], from_him: &[f64]) -> usize {
    bands.iter().zip(from_him).min_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |(band, _)| *band)
}

/// The groups `party` stands in, in a fight against `foes` enemies.
fn groups(party: &[Fellow], foes: usize) -> Vec<usize> {
    let most = leash(foes) + SLACK;
    bands(party.len(), |a, b| party[a].apart(party[b].at).min(party[b].apart(party[a].at)) <= most)
}

/// How the party stands in a fight against `foes` enemies, for the log: how far apart the farthest two of it are, and in how many groups it is.
pub(in crate::play::combat) fn spread(player: &mut Player, foes: usize) -> Result<String, BridgeError> {
    let party = fellows(player)?;
    let widest = party.iter().flat_map(|a| party.iter().map(|b| span(a.at, b.at))).fold(0.0, f64::max);
    let mut groups = groups(&party, foes);
    groups.sort_unstable();
    groups.dedup();
    Ok(format!("{widest:.0} m across, {}", if groups.len() > 1 { format!("PARTED in {} groups", groups.len()) } else { "together".into() }))
}

/// The share of its hit points at or under which a member is hurt: it leaves the fight's front ([`ebb`]).
const HURT: f64 = 0.3;
/// How many enemies make a crowd a hurt member leaves the front of.
const EBB_CROWD: usize = 3;
/// The action that lets a member walk out of an enemy's reach without its free blow, and the status it gives.
pub(in crate::play::combat) const DISENGAGE: (&str, &str) = ("Shout_Disengage", "DISENGAGE");

/// The same for a rogue's bonus action.
pub(in crate::play::combat) const SLIPS_OFF: &str = "Shout_Disengage_CunningAction";
/// How near an enemy presses one who stands off from the others, in metres, how many of them make a crowd round it, and the share of its hit points at or under which
/// one of them is enough.
const PRESSED: (f64, usize, f64) = (6.0, 2, 0.6);

/// Has `who`, off by itself with enemies in its reach, break away from them before it goes back to the party: by a rogue's bonus action whenever a crowd stands round
/// it, by the turn's action once it is hurt. (Freed on Cazador's altar twenty-six metres from the other three, who had enemies in their own reach, Astarion stood
/// there for four rounds, three hundred and twenty hit points taken off him, a hundredth of them left as he struck on: "looks like difficult battle help improve
/// battle strategy", the user, 2026-12-26.) Whether it did.
fn breaks_away(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<bool, BridgeError> {
    let round_it = foes.iter().filter(|e| !e.asleep && e.hp > 0 && e.distance <= PRESSED.0).count();
    let hurt = tactics::health(player, who)?.is_some_and(|share| share <= PRESSED.2);
    for (spell, taken) in [(SLIPS_OFF, hurt || round_it >= PRESSED.1), (DISENGAGE.0, hurt && t.actions > 0)] {
        if !taken {
            continue;
        }
        if let Some(cost) = can_cast(player, who, t, spell, 0.0)? {
            log_info!(LOG, "{who} stands alone among {round_it} enemies: it disengages, to get back to the party");
            cast(player, who, t, spell, &cost, who)?;
            return Ok(true);
        }
    }
    Ok(false)
}

/// Takes a hurt member (at [`HURT`] of its hit points or less, in a fight against [`EBB_CROWD`] enemies or more) out of the front: to the objective's staging spot where it
/// has one (it disengages first where an enemy stands in its reach, then falls back as far as its turn goes; the game has no dodging). Where its turn has been left
/// with nothing to do the party's near-dead stood in the thick of two dozen cultists and fell one by one, drinking a potion a turn (the cloister, 2026-12-21).
/// Whether it did something.
fn ebb(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64) -> Result<bool, BridgeError> {
    let (Some(hp), Some(max)) = (player.bridge.hitpoints(who)?, player.bridge.max_hitpoints(who)?) else { return Ok(false) };
    if hp <= 0 || max <= 0 || hp as f64 > max as f64 * HURT || foes.len() < EBB_CROWD || t.freeing || t.walks >= MAX_WALKS {
        return Ok(false);
    }
    let in_reach = foes.iter().any(|e| e.seen && e.distance <= tactics::MELEE_REACH);
    let staged = t.objective.flatten().is_some_and(|o| o.stage.is_some());
    if staged && in_reach && !player.bridge.has_status(who, DISENGAGE.1)? {
        if t.actions == 0 {
            return Ok(false);
        }
        if let Some(cost) = can_cast(player, who, t, DISENGAGE.0, 0.0)? {
            log_info!(LOG, "{who} disengages ({hp} of {max} hit points), to fall back from the front");
            cast(player, who, t, DISENGAGE.0, &cost, who)?;
            return Ok(true);
        }
    }
    Ok(staged && stage(player, who, t, foes, movement, true)?)
}

/// Gathers a party that stands in more than one group ([`bands`]) at one of them ([`home`]): `who`, of another, goes to the nearest of that one, by
/// the map's way (a dash first where its turn's metres do not get it there and an action is left), over the gap between, or through the air. One
/// with an enemy in its reach only where it is alone and [`breaks_away`] (the walk would draw its free blow: else it strikes, and the others come to it), not one whose
/// walk passes an able enemy, nor where the fight stands still or an enemy threatens somebody the party guards. Whether something was ordered.
pub(in crate::play::combat) fn regroup(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64) -> Result<bool, BridgeError> {
    if ebb(player, who, t, foes, movement)? || super::refuge::to_the_fallen(player, who, t, movement)? {
        return Ok(true);
    }
    // (Nor Us, sent out of the helm: called back each turn from where it had got to, it was between the two when the cambions came, 2026-12-28.)
    if super::helm::stands_by(player, who)? || same(who, super::helm::US) && super::helm::aboard(player) {
        return Ok(false);
    }
    let walk = movement - 0.2;
    let stale = player.combat.stalemate(player.state.round);
    // (Nor one who went over to an enemy this turn: Astarion, two metres from the Farslayer after two flights, was called back to the party twenty-four metres off, 2026-12-31.)
    if t.crossed || t.freeing || stale || t.walks >= MAX_WALKS || walk < LEAST_WALK || t.used.iter().any(|u| u == NO_WAY_BACK) || !watched(player, foes, false)?.is_empty() {
        return Ok(false);
    }
    let mut party = fellows(player)?;
    let Some(here) = party.iter().find(|f| same(&f.name, who)).map(|f| f.at) else { return Ok(false) };
    party.retain(|f| span(f.at, here) < ELSEWHERE);
    let Some(own) = party.iter().position(|f| same(&f.name, who)) else { return Ok(false) };
    let groups = groups(&party, foes.len());
    let able = |f: &Fellow| foes.iter().filter(|e| !e.asleep && e.hp > 0).map(|e| span(e.at, f.at)).fold(f64::INFINITY, f64::min);
    let near: Vec<f64> = party.iter().map(able).collect();
    let (round, parted) = (player.state.round, &player.combat.parted);
    let held: Vec<bool> = party.iter().zip(&near).map(|(f, d)| *d <= PINNED || parted.get(&f.name).is_some_and(|at| round - at <= 1)).collect();
    let home = match player.combat.made_for {
        Some(lead) => front(&groups, &party.iter().map(|f| span(f.at, lead)).collect::<Vec<f64>>()),
        None => {
            let thick = |f: &Fellow| foes.iter().filter(|e| !e.asleep && e.hp > 0 && span(e.at, f.at) <= PRESSED.0).count() >= THICK;
            home(&groups, &held, &near, &party.iter().map(|f| foes.len() >= CROWD && thick(f)).collect::<Vec<bool>>())
        }
    };
    if groups[own] == home {
        return Ok(false);
    }
    // (Its enemies strike at nobody who has disengaged.)
    let loosed = player.bridge.has_status(who, DISENGAGE.1)?;
    if !loosed && foes.iter().any(beside) {
        return Ok(groups.iter().filter(|g| **g == groups[own]).count() == 1 && breaks_away(player, who, t, foes)?);
    }
    let foes = if loosed { &[] } else { foes };
    let from = party[own].at;
    let Some(ally) = party.iter().zip(&groups).filter(|(_, group)| **group == home).map(|(f, _)| f).min_by(|a, b| span(a.at, from).total_cmp(&span(b.at, from))) else { return Ok(false) };
    let (far, count) = (span(ally.at, from), groups.iter().filter(|g| **g == groups[own]).count());
    let name = party[own].name.clone();
    match return_to(player, who, t, foes, (from, ally), walk, count == 1)? {
        None => {
            log_info!(LOG, "{who} goes back to the party, to {} ({far:.0} m off; the leash is {:.0})", ally.name, leash(foes.len()));
            Ok(true)
        }
        Some(why) => {
            // (The others come to it then, this round or the next: Wyll, set down by Volo's cart as the talk before the fight ended, stood there
            // for three rounds with the other three twenty-four metres off, 2026-12-22.)
            t.used.push(NO_WAY_BACK.to_string());
            player.combat.parted.insert(name, player.state.round);
            log_info!(LOG, "{who} is parted from the party ({far:.0} m from {}) and does not get back this turn: {why}; the others come to it", ally.name);
            Ok(false)
        }
    }
}

/// Sends `who` from the first of `stretch` to the one of the party at its other end, `walk` metres of the way this turn: see [`regroup`]. One off
/// by itself (`lone`) dashes for it. Why nothing was ordered, where nothing was.
fn return_to(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], (from, ally): (Pos, &Fellow), walk: f64, lone: bool) -> Result<Option<&'static str>, BridgeError> {
    // (Sent this turn and not a step taken: something the map does not know holds it.)
    if t.sent_from.is_some_and(|was| span(was, from) < LEAST_WALK) {
        return Ok(Some("it was sent and took no step"));
    }
    if let Some(at) = story::chart::approach(player, who, ally.at, walk)?.filter(|at| flat_distance(from, *at) >= LEAST_WALK) {
        if free_blows(foes, from, at) > 0 {
            return Ok(Some("an enemy on the way would strike"));
        }
        // (One with an enemy to cast at or strike walks back and does that: the action is worth more than the metres.)
        let strikes = foes.iter().any(|e| e.seen && !e.asleep && e.distance <= if tactics::caster(who) { tactics::SPELL_RANGE } else { walk + tactics::MELEE_REACH });
        if lone && !strikes && span(from, ally.at) - walk > leash(foes.len()) && !t.dashed && t.actions > 0 {
            if let Some((dash, cost)) = arts::dash(player, who, t)? {
                t.dashed = true;
                cast(player, who, t, dash, &cost, who)?;
                return Ok(None);
            }
        }
        t.sent_from = Some(from);
        return Ok((!steps_out(player, who, t, from, at)?).then_some("the walk was not taken up"));
    }
    // (Over the gap, a jump or its edge; else through the air, by who can.)
    if leap_nearer(player, who, t, &ally.name, ally.at, walk + 0.2)? || arts::over_to(player, who, t, &ally.name, ally.at, walk + 0.2)? {
        return Ok(None);
    }
    Ok(Some("no walk, jump or flight leads there"))
}

/// How many times one sent to the fight has not moved, ten seconds each, for it to be let be.
const HEEDLESS: u32 = 6;

/// Brings party members who are out of the fight to an ally who is in it (a fight split from the party stalls: the
/// game waits on turns no one in reach can take); whether any was sent.
pub(in crate::play::combat) fn join_fight(player: &mut Player) -> Result<bool, BridgeError> {
    let members = story::party(player)?;
    let mut fighting = None;
    let mut idle = Vec::new();
    for m in members {
        if player.bridge.is("IsInCombat", &m)? {
            fighting.get_or_insert(m);
        } else if !player.bridge.is("IsDead", &m)? {
            idle.push(m);
        }
    }
    let Some(ally) = fighting else { return Ok(false) };
    let mut sent = false;
    for m in idle {
        if player.combat.called_in.get(&m).is_some_and(|t| t.elapsed() < STRIKE_IN) || player.bridge.hitpoints(&m)? == Some(0) || player.combat.heedless.get(&m).is_some_and(|times| *times >= HEEDLESS)
        {
            continue;
        }
        // (Told of now and then, led on at every look: a hop each ten seconds left the host to fight three rounds alone, the
        // others thirty metres behind it.)
        let told = player.combat.joining.get(&m).is_some_and(|t| t.elapsed() < STRIKE_IN);
        if !told {
            player.combat.joining.insert(m.clone(), Instant::now());
        }
        // Near enough to strike: a blow brings the member into the fight (walking up to it may not).
        let foes = acting::to_shoot_at(&tactics::foes(player, &m)?, player.story.current());
        if let Some(enemy) = foes.iter().filter(|e| e.seen && e.distance <= SPELL_RANGE).min_by(|a, b| a.distance.total_cmp(&b.distance)) {
            let knows = tactics::known(player, &m)?;
            let outside = Turn { actions: 1, knows: Some(knows), ..Turn::default() };
            if let Some((spell, _)) = tactics::ranged(player, &m, &outside, true)? {
                log_info!(LOG, "{m} joins the fight: {spell} at {}", enemy.name);
                player.combat.called_in.insert(m.clone(), Instant::now());
                player.bridge.use_spell(&m, spell, &enemy.name)?;
                sent = true;
                continue;
            }
        }
        // (A land away, no: camp brings them back; 250 m off, yes (two set 130 m off by a door stood as the host fought on, 2026-12-17). A hatch
        // or a door away goes through it: the host stood in the Elfsong's kitchen while the other three fought in the cellar under it.)
        let (stands, fights) = (player.bridge.position(&m)?, player.bridge.position(&ally)?);
        let next_door = stands.zip(fights).is_some_and(|(stands, fights)| story::chart::through_a_passage(player, stands, fights));
        if player.bridge.distance(&m, &ally)?.is_some_and(|d| d > 6.0 && (d < 250.0 || next_door)) {
            if !told {
                // (One who stands where it stood when sent ten seconds before heeds no walk: Mizora, of the party at the last battle,
                // was sent every ten seconds for minutes and never took a step, 2026-12-17.)
                let unmoved = stands.zip(player.combat.joined_from.get(&m).copied()).is_some_and(|(now, then)| crate::bridge::osi::flat_distance(now, then) < 0.5);
                if unmoved {
                    let times = player.combat.heedless.entry(m.clone()).or_default();
                    *times += 1;
                    if *times >= HEEDLESS {
                        log_info!(LOG, "{m} heeds no walk to the fight: let be till it ends");
                        continue;
                    }
                    // (Or its way is shut by a jump refused: the three on a ledge over the host's fight with the necromancer's dead were let be after ten seconds, 2026-12-29.)
                    log_info!(LOG, "{m} does not come to the fight: another way over is looked for");
                    // (Once: with the landings refused and the jumps given up forgotten each time, Shadowheart and Lae'zel were told one jump under the monastery's brewery thirty times over
                    // while two fought seventeen, 2026-12-30.)
                    if *times == 1 {
                        player.travel.chart.try_afresh();
                    } else {
                        player.travel.chart.leave_jump_of(&m);
                    }
                }
                if let Some(stands) = stands {
                    player.combat.joined_from.insert(m.clone(), stands);
                }
                log_info!(LOG, "{m} joins the fight by {ally}");
            }
            story::travel::join(player, &m, &ally)?;
            sent = true;
        }
    }
    Ok(sent)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One of the party at `at`, with no map to tell its walks by.
    fn fellow(at: Pos) -> Fellow {
        Fellow { name: String::new(), at, walks: None }
    }

    /// An enemy able to strike at `at`.
    fn foe(at: Pos) -> Foe {
        Foe { name: "ogre".into(), distance: 9.0, hp: 20, seen: true, at, asleep: false, controller: false, level: 1, whole: 1, guard: 0 }
    }

    #[test]
    fn a_member_keeps_near_half_of_the_others_and_not_just_one() {
        assert_eq!(from_the_party(vec![40.0, 5.0, 30.0], false), 30.0, "of four: two of the others, so that no two pairs part");
        assert_eq!(from_the_party(vec![40.0, 5.0, 8.0], false), 8.0);
        assert_eq!(from_the_party(vec![40.0, 5.0], false), 5.0, "of three: one of the others");
        assert_eq!(from_the_party(vec![40.0, 5.0, 30.0], true), 5.0, "a summon keeps near anybody");
        assert_eq!(from_the_party(vec![], false), 0.0, "alone: nobody to leave");
    }

    #[test]
    fn a_walk_beyond_the_leash_strays_but_one_back_does_not() {
        let few = leash(2);
        assert!(!strayed(5.0, few, few), "at its end");
        assert!(strayed(5.0, few + 1.0, few));
        assert!(!strayed(60.0, 45.0, few), "on its way back");
        assert!(strayed(5.0, PARTED + 4.0, few), "over a chasm, however near");
        assert!(strayed(9.0, 11.0, leash(CROWD)) && !strayed(9.0, 11.0, few), "a crowd's leash is shorter");
        assert!(rope(FEW.0, false) > rope(FEW.0 + 1, false) && rope(FEW.0, true) > rope(FEW.0, false), "the last few are gone after, and a fight that stands still is ended");
        assert!((rope(CROWD, false) - leash(CROWD)).abs() < f64::EPSILON, "a crowd is fought side by side");
        assert!((fellow([0.0, 0.0, 0.0]).apart([10.0, 0.0, 40.0]) - 1700f64.sqrt()).abs() < 1e-9, "with no map, the straight line");
        assert!((fellow([0.0, 0.0, 0.0]).apart([0.0, 40.0, 0.0]) - 40.0).abs() < 1e-9, "a floor far above counts as far");
    }

    #[test]
    fn two_pairs_are_two_groups_and_a_chain_is_one() {
        let count = |spots: &[Pos], foes: usize| {
            let party: Vec<Fellow> = spots.iter().map(|at| fellow(*at)).collect();
            let mut groups = groups(&party, foes);
            groups.sort_unstable();
            groups.dedup();
            groups.len()
        };
        assert_eq!(count(&[[0.0; 3], [3.0, 0.0, 0.0], [30.0, 0.0, 0.0], [33.0, 0.0, 0.0]], 2), 2);
        assert_eq!(count(&[[0.0; 3], [14.0, 0.0, 0.0], [28.0, 0.0, 0.0]], 2), 1);
        assert_eq!(count(&[[0.0; 3], [14.0, 0.0, 0.0], [28.0, 0.0, 0.0]], CROWD), 3, "a crowd's leash is shorter");
        assert_eq!(count(&[], 2), 0);
    }

    #[test]
    fn the_party_gathers_at_one_group_the_same_for_everybody() {
        // (The three call the one back; held by an enemy, it is come to.)
        assert_eq!(home(&[0, 0, 0, 3], &[false; 4], &[20.0, 20.0, 20.0, 5.0], &[false; 4]), 0);
        assert_eq!(home(&[0, 0, 0, 3], &[false, false, false, true], &[20.0, 20.0, 20.0, 1.5], &[false; 4]), 3);
        assert_eq!(home(&[0, 0, 0, 3], &[true, false, false, true], &[1.5, 20.0, 20.0, 1.5], &[false; 4]), 0, "both held: the larger");
        // (Two pairs: the one nearer the enemies, and with nothing between them the first.)
        assert_eq!(home(&[0, 0, 2, 2], &[false; 4], &[20.0, 18.0, 9.0, 12.0], &[false; 4]), 2);
        assert_eq!(home(&[0, 0, 2, 2], &[false; 4], &[f64::INFINITY; 4], &[false; 4]), 0);
        assert_eq!(home(&[0, 0, 0, 3], &[false, false, false, true], &[20.0, 20.0, 20.0, 1.5], &[false, false, false, true]), 0, "in the thick of a crowd: it comes out to them");
        assert_eq!(front(&[0, 0, 0, 3], &[40.0, 38.0, 42.0, 15.0]), 3, "whoever is ahead towards him whose fall ends it: the three come up");
    }

    #[test]
    fn nobody_is_guarded_from_enemies_on_another_floor_or_far_off() {
        let customer = [19.25, 19.0, -107.25];
        assert!(!threatened(customer, &[foe([-2.0, 23.6, -113.5])]), "the wizard on the top floor");
        assert!(!threatened(customer, &[foe([19.0, 29.0, -107.0])]), "right above it");
        assert!(threatened(customer, &[foe([10.0, 19.0, -107.0])]));
        assert!(!threatened(customer, &[]));
    }
}
