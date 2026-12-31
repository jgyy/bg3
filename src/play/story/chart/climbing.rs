//! Taking a ladder, a climb or a door that leads elsewhere, once: used again while its climber is still on it, the game
//! takes it straight back the way it came, and a walker sent to and fro between two floors is stopped.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::doors::{barred, closed, try_door};
use super::jumps::{SHORT_JUMP, TAKEN_UP};
use super::ladders::GATES;
use super::{jumps, passages, take, LOG};
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::map::falls;
use crate::map::grid::{place_of, Grid, STEP};
use crate::play::state::GameState;
use crate::play::story::travel::{self, ladder};
use crate::play::Player;
use crate::{log_debug, log_info};

/// How far off a closed door in the way of a climb or gap is opened from, in metres (the game walks who uses it up to it, over ground the map leaves out).
const DOOR_BEFORE: f64 = 10.0;
/// How long a passage behind a shut door is left out of the ways.
const BEHIND_A_DOOR: Duration = Duration::from_secs(15);
/// How long after a climb or gap without an item was ordered a walker that has not stirred from where it stood is taken to be on none.
const CLIMB_BEGINS: Duration = Duration::from_millis(1500);
/// How near the other end of such a climb its climber is over it, in metres.
const AT_ITS_END: f64 = 1.0;
/// How far a walker gets from where it was ordered, to have begun a climb or gap, in metres.
const NOT_STIRRED: f64 = 0.6;
/// How near the line over a gap another of the party stands in its walker's way, in metres.
const IN_THE_GAP: f64 = 0.9;
/// How far beyond the gap one who stands in it is sent on, in metres.
const SENT_ON: f64 = 6.0;
/// How long a climb ordered is left to end before its ladder is used again.
const CLIMB_TIME: Duration = Duration::from_secs(5);
/// How many times one walker is ordered over one climb or gap without an item within [`CLIMBS_WITHIN`].
const GAP_ORDERS: usize = 2;
/// How near what came open a climb or a gap begins or ends that may be tried again, in metres.
const CAME_OPEN_BY: f64 = 8.0;
/// How long a wall or a gate is given to open once its lever is pulled, before what lies behind it is taken for shut off.
const LEVER_TAKES: Duration = Duration::from_secs(4);
/// How many times one walker takes one ladder within [`CLIMBS_WITHIN`].
const CLIMBS_MOST: usize = 3;
/// How long a ladder taken counts against [`CLIMBS_MOST`].
const CLIMBS_WITHIN: Duration = Duration::from_secs(150);

/// How long a ladder with no way on from its end is left out of the ways, beyond what one is left out for anyway.
const NO_WAY_ON: Duration = Duration::from_secs(25 * 60);

/// The jumps ordered of a walker from where it stands.
#[derive(Debug, Clone)]
pub(super) struct Ordered {
    /// where it stood
    pub(super) from: Pos,
    /// the spots it was told to jump to, the last one last
    pub(super) spots: Vec<Pos>,
    /// when the last was ordered
    pub(super) at: Instant,
    /// how many were ordered about there, none of them made
    pub(super) tries: u32,
    /// the game's events up to the last order (what it said of that one comes after)
    pub(super) seq: i64,
}

/// How near where the last was ordered a walker still stands at the same place (it walks about for a better spot to jump from).
const SAME_PLACE: f64 = 2.5;
impl Ordered {
    /// Whether the walker, at `at` now, has come down on the spot it was told to jump to. (A hop up a step lands so near where it began that the hop down
    /// again was taken for the same one, yet to be made: "made" to where the host stood, it did not land, and the step was held to be ground nothing leads
    /// out of. The party left the necromancer's cellar by the map from a ledge a metre high, and walked four hundred metres back, 2026-12-23.)
    pub(super) fn landed(&self, at: Pos) -> bool {
        self.spots.last().is_some_and(|spot| super::apart(at, *spot) <= jumps::made(self.from, *spot))
    }

    /// How many jumps ordered of a walker came to nothing so far, where it stands at `from` now: none where it has got away.
    pub(super) fn vain(&self, from: Pos) -> u32 {
        if !self.landed(from) && flat_distance(self.from, from) <= SAME_PLACE && (self.from[1] - from[1]).abs() < 1.0 && self.at.elapsed() < jumps::MISSED_AGE {
            self.tries
        } else {
            0
        }
    }
}

/// A jump of the host's under way.
#[derive(Debug, Clone, Copy)]
pub(super) struct Jumping {
    /// where it lands
    pub(super) landing: Pos,
    /// where it was made from
    pub(super) from: Pos,
    /// when it was ordered
    pub(super) since: Instant,
    /// the newest event then
    pub(super) seq: i64,
    /// where it was last seen elsewhere than before, and when
    pub(super) moved: (Pos, Instant),
}

/// How long one on its way to a jump, or in the air, may seem to stand, and how long it may be on its way at the most. (The railing of the Arcane Tower's balcony in the way, the game walked the
/// host round to its far corner to jump from there: "did not land" was said with it in the air, and nobody was called after it, four times over, 2026-12-29.)
const ON_ITS_WAY: (Duration, Duration) = (Duration::from_millis(700), Duration::from_secs(12));

impl Jumping {
    /// Whether it is under way still, a jump being given `time` to land.
    pub(super) fn under_way(&self, time: Duration) -> bool {
        self.since.elapsed() < time || self.moved.1 > self.since && self.moved.1.elapsed() < ON_ITS_WAY.0 && self.since.elapsed() < ON_ITS_WAY.1
    }

    /// Whether the game has the jumper, at `at` now, walk round for a place to jump from instead of jumping.
    pub(super) fn sent_about(&self, at: Pos) -> bool {
        let farther = flat_distance(at, self.landing) - flat_distance(self.from, self.landing);
        farther > SENT_ABOUT.0 || farther > SENT_ABOUT.1 && self.since.elapsed() > SENT_ABOUT.2
    }
}

/// How much farther from its landing than where it was ordered a jumper is for the game to have sent it round on foot, in metres: at once, and once the jump was ordered so long ago. (Told to
/// jump a railing of Crimson Draughts, Shadowheart was walked forty metres round and down a rope ladder, the others standing where she had left them for sixteen seconds, 2026-12-29. Of 269
/// jumps made that day none had gone back five metres, and what had gone back four for five seconds made none.)
const SENT_ABOUT: (f64, f64, Duration) = (6.0, 4.0, Duration::from_secs(5));

/// The ring by which the two buttons of the Arcane Tower's lift are seen that lead to its hidden floor (`Act1_UND_ArcaneTower.txt`: they are there only while its wearer stands on the lift).
pub(crate) const LIFT_RING: &str = "S_UND_ArcaneTower_SecretRing_a5903973-28eb-4d41-a0b9-478680492145";
/// Those buttons, on the ground floor and on the top one.
const RING_BUTTONS: [&str; 2] = ["S_UND_ArcaneTeleport_Button_000_A", "S_UND_ArcaneTeleport_Button_004_B"];
/// How near one of them the ring is put on, in metres.
const ON_THE_LIFT: f64 = 3.0;

/// Whether `item` is a button only the wearer of [`LIFT_RING`] sees.
pub(super) fn shown_by_the_ring(item: &str) -> bool {
    RING_BUTTONS.iter().any(|button| item.starts_with(button))
}

/// Whether one of the party has that ring: the buttons are as good as there then.
pub(super) fn ring_had(player: &mut Player) -> Result<bool, BridgeError> {
    let Some(holder) = crate::play::story::loot::jars::holder(player, LIFT_RING)? else { return Ok(false) };
    Ok(crate::play::story::party(player)?.iter().any(|member| same(member, &holder)))
}

/// Has `who`, come to the lift's `button`, put the ring on for it to show (each in turn, from whoever wore it to ride down before: it is gone as they leave the lift): whether it was put on
/// just now.
fn ring_on(player: &mut Player, who: &str, button: &str, name: &str) -> Result<bool, BridgeError> {
    let there = player.bridge.query("IsOnStage", &[json!(button), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)) == Some(1);
    if there || player.bridge.distance(who, button)?.is_none_or(|d| d > ON_THE_LIFT) {
        return Ok(false);
    }
    let Some(holder) = crate::play::story::loot::jars::holder(player, LIFT_RING)? else { return Ok(false) };
    log_info!(LOG, "{name}: {who} puts the lift's ring on, for the button to its hidden floor");
    player.bridge.call("Unequip", &[json!(holder), json!(LIFT_RING)])?;
    if !same(&holder, who) {
        player.bridge.call("ToInventory", &[json!(LIFT_RING), json!(who), json!(1), json!(0), json!(0)])?;
    }
    if let Some(worn) = player.bridge.query("GetEquippedItem", &[json!(who), json!("Ring2"), Value::Null])?.and_then(|a| a.get(2).and_then(Value::as_str).map(str::to_string)) {
        player.bridge.call("Unequip", &[json!(who), json!(worn)])?;
    }
    player.bridge.call("Equip", &[json!(who), json!(LIFT_RING), json!(0), json!(0), json!(1)])?;
    Ok(true)
}

/// Looks whether the jump of the host `who` under way has landed, where nothing else asks: it waits for the others below, and takes no hop. (The host came down from the Arcane Tower's ledge in a
/// second and was held to be in the air for ten more, called for the others from the one spot that takes a jumper, and left by the map when none of their jumps onto the spots about it was
/// made: three times over, 2026-12-29.)
pub(crate) fn look_for_the_landing(player: &mut Player, who: &str, name: &str) -> Result<(), BridgeError> {
    if player.travel.chart.jumping.is_some() {
        if let Some(at) = player.bridge.position(who)? {
            jumps::in_flight(player, who, at, name);
        }
    }
    Ok(())
}

/// The ground [`SHORT_JUMP`] from `from` in the direction of `to`, on the floor `to` is on: a jump so short the game
/// refuses it is made to a spot farther along; `to` where the ground does not go on that far.
pub(super) fn farther(grid: &Grid, from: Pos, to: Pos) -> Pos {
    let (east, north) = (to[0] - from[0], to[2] - from[2]);
    let len = (east * east + north * north).sqrt();
    if len < 0.05 {
        return to;
    }
    let along = [from[0] + east / len * SHORT_JUMP, to[1], from[2] + north / len * SHORT_JUMP];
    let (e, n) = place_of(along[0], along[2]);
    grid.floor_near(e, n, to[1] as f32, STEP / 2.0).map_or(to, |node| grid.position(node))
}

/// How near one that came to nothing the next jump is given up sooner, in metres, and how long that holds.
const VAIN_ABOUT: f64 = 12.0;
/// See [`VAIN_ABOUT`].
pub(super) const VAIN_AGE: Duration = Duration::from_secs(120);

/// How many times the game refuses a jump before it is held to be none. (From the rafters of the goblins' temple one jump after another was ordered and refused for eight
/// seconds, 2026-12-25; what a walker not yet come to rest is refused, it is let make the second time.)
pub(super) const REFUSALS: usize = 4;
/// How near the landings of two jumps refused are one jump, in metres (it is ordered again onto a spot beside the first), or the spots they were ordered from.
const SAME_JUMP: f64 = 2.0;
/// How long a refusal is remembered.
const REFUSAL_AGE: Duration = Duration::from_secs(60);

/// A jump the game has refused, to be made from another spot.
#[derive(Debug, Clone)]
pub(super) struct Refusal {
    /// where it was ordered from last, and where it was to land
    jump: (Pos, Pos),
    /// the spots it was refused from
    lips: Vec<Pos>,
    /// how often it was refused
    times: usize,
    /// when it was refused last
    when: Instant,
}

impl super::Chart {
    /// Notes that the game refused a jump from `from` to `landing`; whether it is to be ordered again. (It refuses one of a walker
    /// not yet come to rest, too: the jump over the rift to the kuo-toa's cove, made twice before, was barred for half a day so.)
    /// Those from one spot count together, wherever they were to land: one after another was tried from a roof, each a first. (And
    /// several are kept in mind: with the last alone, two on either side of a room took turns, each a first again, eleven times over, 2026-12-28.)
    /// One refused to a walker still `walking` says nothing against the spot: kept from it, the party went 557 m round for a jump of 4 m, 2026-12-30.
    pub(super) fn once_more(&mut self, from: Pos, landing: Pos, walking: bool) -> bool {
        let same = |(took_off, landed): (Pos, Pos)| flat_distance(took_off, from) <= SAME_JUMP || flat_distance(landed, landing) <= SAME_JUMP;
        if self.vain_about(from) {
            return false;
        }
        self.refusals.retain(|r| r.when.elapsed() < REFUSAL_AGE);
        let (mut lips, times) = self.refusals.iter().position(|r| same(r.jump)).map_or_else(Default::default, |k| {
            let refusal = self.refusals.remove(k);
            (refusal.lips, refusal.times + 1)
        });
        if !walking {
            lips.push(from);
        }
        let again = times + 1 < REFUSALS;
        if again {
            self.refusals.push(Refusal { jump: (from, landing), lips, times, when: Instant::now() });
        }
        again
    }

    /// Notes that a jump from `from` came down at `landing`: what was held against jumps about its two ends is let go of.
    pub(super) fn jump_made(&mut self, from: Pos, landing: Pos) {
        let of_it = |spot: &Pos| [from, landing].iter().any(|end| flat_distance(*end, *spot) <= SAME_JUMP && (end[1] - spot[1]).abs() <= SAME_JUMP);
        let level = &self.fixtures.level;
        self.given_up.retain(|(on, spot)| on != level || !of_it(spot));
        self.missed_jumps.retain(|(spot, _, _, on)| on != level || !of_it(spot));
    }

    /// The spots the game has refused a jump from just now, the next to be made from a step along the edge. (Lae'zel had made the jump on the cliff round Wyrm's Rock's checkpoint from one
    /// spot, was refused it five times from the spot a metre on, both ends of it were held for no jump, and a save was loaded to get out of there, 2026-12-27.)
    pub(super) fn lips(&self) -> Vec<Pos> {
        let known = super::ladders::LIPS.iter().filter(|(on, _)| *on == self.fixtures.level).map(|(_, at)| *at);
        self.refusals.iter().filter(|r| r.when.elapsed() < REFUSAL_AGE).flat_map(|r| r.lips.iter().copied()).chain(known).collect()
    }

    /// Whether a jump close by `at`, whoever's, came to nothing just now. (Karlach was refused five jumps down through the flophouse's walls, and after
    /// her Shadowheart twenty-five through the same, a metre on each time: the party waited a minute and a half for her, 2026-12-25.)
    pub(super) fn vain_about(&self, at: Pos) -> bool {
        let near = |spot: &Pos, on: &str| *on == self.fixtures.level && flat_distance(*spot, at) <= VAIN_ABOUT && (spot[1] - at[1]).abs() <= VAIN_ABOUT / 2.0;
        self.given_up.iter().any(|(on, spot)| near(spot, on)) || self.missed_jumps.iter().any(|(spot, when, _, on)| when.elapsed() < VAIN_AGE && near(spot, on))
    }
}

/// The longest a jump the game has taken up is left to end, in the bot's time (one of sixteen metres took 1.1 s).
const ALOFT_MOST: Duration = Duration::from_secs(4);

/// Whether one told to jump `age` ago is over the gap still: the game has said nothing of the jump's end (`word`: whether it refused it), nor passed the
/// order over (`unheard`).
fn aloft(age: Duration, word: Option<bool>, unheard: bool) -> bool {
    age < ALOFT_MOST && word.is_none() && !unheard
}

/// Whether `who` is in the middle of a jump it was told to make: no other order is given it till it lands. (An order to walk takes one out of the air, back
/// to where it jumped from. Called back to the party half a second after each jump, Gale and Lae'zel jumped nine and six times over one gap of the astral
/// prism and never came down on its far side, the host alone beyond it, 2026-12-23: "the jumping is buggy", "i dont want party to split".)
pub(crate) fn mid_jump(player: &Player, who: &str) -> bool {
    if leaps(&player.state, who, player.speed) {
        return true;
    }
    let Some(last) = player.travel.chart.ordered.get(guid(who)) else { return false };
    let word = player.state.outcome(who, last.seq, airborne);
    aloft(last.at.elapsed(), word, player.state.unanswered(who, last.seq, last.at, TAKEN_UP))
}

/// Whether `who`, in the middle of a jump, is off the ground it jumped from: the game has told that the jump's cast is over.
pub(crate) fn off_the_lip(player: &Player, who: &str) -> bool {
    let Some((seq, ..)) = player.state.begun.get(guid(who)).filter(|(_, spell, _)| airborne(spell)) else { return false };
    // (Told to jump again since, it stands at a lip once more.)
    if player.travel.chart.ordered.get(guid(who)).is_some_and(|last| last.seq > *seq) {
        return false;
    }
    player.state.casts.get(guid(who)).is_some_and(|casts| casts.iter().any(|cast| cast.seq > *seq && airborne(&cast.spell) && !cast.refused))
}

/// The jump every character has.
const JUMP: &str = "Projectile_Jump";
/// How long after the game has told that a jump's cast is over the jumper is held to be in the air still, in the game's time. (Measured, 2026-12-27: it lands within 60 ms of it, jumps a
/// few metres down with it. The rest is for longer falls.)
const LANDS: Duration = Duration::from_millis(600);
/// The same of one who flies: some of a flight's way is left as its cast ends.
const ALIGHTS: Duration = Duration::from_millis(1500);
/// The flights the party's own go over a gap with by themselves, linked to the host as it jumps.
const FLIGHTS: [&str; 5] = ["Projectile_TAD_Levitate", "Projectile_Fly", "Projectile_Fly_Spell", "Projectile_Levitate_Mindflayer_Player", "Projectile_Levitate_Mindflayer"];

/// Whether `spell` takes whoever makes it through the air: a jump, or a flight. (Gale flew after the host over the crates of the hag's cellar, was called back to the party in the air as one who
/// stood about, and was left below; the party was split there twice and went off by the map both times, 2026-12-30.)
pub(super) fn airborne(spell: &str) -> bool {
    spell == JUMP || FLIGHTS.contains(&spell)
}

/// How far the tadpoles' flight takes one, a little less than the game lets it, in metres.
const FLIES: f64 = 16.0;

/// Whether `who` has the tadpoles' flight for a gap from `from` to `spot` that is too wide for its jump. (Alone in the djinni's jungle Astarion stood two minutes above the ledge of the trident's
/// chest, 9.5 m off, told time and again that he jumps 4.5 m, 2026-12-31.)
pub(super) fn flies(player: &Player, who: &str, from: Pos, spot: Pos) -> Result<bool, BridgeError> {
    Ok(flat_distance(from, spot).hypot(from[1] - spot[1]) <= FLIES && !player.state.in_combat() && player.bridge.has_spell(who, FLIGHTS[0])?)
}

/// Has `who` go over to `spot`: by the jump everybody has, or, where the game has just refused it one, by its flight, if the tadpoles gave it one and nobody fights. (It costs nothing, and
/// goes over what stands in a jump's way: under the shelves of the hag's cellar Gale was refused eight jumps to eight spots, 2026-12-30.)
pub(super) fn cross_to(player: &Player, who: &str, spot: Pos, refused: bool) -> Result<bool, BridgeError> {
    let led = !player.story.host.as_deref().is_some_and(|host| same(host, who));
    if refused && !player.state.in_combat() && player.bridge.has_spell(who, FLIGHTS[0])? {
        log_info!(LOG, "{who} flies over to {spot:?}: the game refused it the jump, or it is too wide for one");
        return player.bridge.over_with(who, FLIGHTS[0], spot, led);
    }
    player.bridge.jump_to(who, spot, led)
}

/// Whether `who` is in the middle of a jump by what the game tells, whoever had it made. (Those linked to the host jump after it by themselves, which no order of the bot's told of:
/// called back to the party in the air, Astarion and then Karlach fell into the rift before the kuo-toa's cove. Of 66 jumps six were cut so, and nobody fell in any other, 2026-12-27.)
fn leaps(state: &GameState, who: &str, speed: f64) -> bool {
    let Some((seq, ..)) = state.begun.get(guid(who)).filter(|(_, spell, begun)| airborne(spell) && begun.elapsed() < ALOFT_MOST) else { return false };
    let told = state.casts.get(guid(who)).and_then(|casts| casts.iter().find(|cast| cast.seq > *seq && airborne(&cast.spell)));
    told.is_none_or(|cast| !cast.refused && cast.at.elapsed() < if cast.spell == JUMP { LANDS } else { ALIGHTS }.div_f64(speed.max(1.0)))
}

/// Whether `who` stands where it was last ordered over a climb or gap without an item, and climbs nothing: the order was not taken up.
fn not_begun(player: &mut Player, who: &str) -> Result<bool, BridgeError> {
    let Some((from, _)) = player.travel.chart.climbed_from.get(guid(who)).copied() else { return Ok(false) };
    let Some(at) = player.bridge.position(who)? else { return Ok(false) };
    Ok(flat_distance(from, at) < NOT_STIRRED && (from[1] - at[1]).abs() < NOT_STIRRED && !player.bridge.has_status(who, ladder::CLIMBING)?)
}

/// Whether `who`, standing at `at`, is on its way over a climb or gap without an item it was ordered over a moment ago: walking up to it, or on it, and not at its other end yet. (Led on
/// meanwhile, a companion was turned round a step before the ledge by the first cells of a way found from there: Astarion went to and fro below the Lolth stash for thirty seconds while the
/// host waited at its lock, 2026-12-29.)
pub(super) fn on_its_way_up(player: &mut Player, who: &str, at: Pos) -> Result<bool, BridgeError> {
    let Some((_, far)) = player.travel.chart.climbed_from.get(guid(who)).copied() else { return Ok(false) };
    let ordered = player.travel.chart.climbs.iter().rev().find(|(w, key, _)| same(w, who) && *key == over_to(far)).map(|(_, _, since)| since.elapsed());
    let Some(ago) = ordered.filter(|ago| *ago < CLIMB_TIME) else { return Ok(false) };
    if flat_distance(at, far) < AT_ITS_END && (at[1] - far[1]).abs() < AT_ITS_END {
        return Ok(false);
    }
    Ok(ago < CLIMB_BEGINS || !not_begun(player, who)?)
}

/// Notes how far `who` has got on its way over the climb or gap to `far` it was last ordered over: come nearer to it, its time counts from here. (Walked up to the toll house's grating and
/// stopped before it, the host was waited for five seconds as one who climbs, 2026-12-31.)
fn gets_on(player: &mut Player, who: &str, far: Pos) -> Result<(), BridgeError> {
    let Some(at) = player.bridge.position(who)? else { return Ok(()) };
    let (chart, key) = (&mut player.travel.chart, over_to(far));
    let Some(last) = chart.climbed_from.get_mut(guid(who)) else { return Ok(()) };
    if over_to(last.1) != key || flat_distance(at, far) > flat_distance(last.0, far) - NOT_STIRRED {
        return Ok(());
    }
    last.0 = at;
    if let Some(climb) = chart.climbs.iter_mut().rev().find(|(w, l, _)| same(w, who) && *l == key) {
        climb.2 = Instant::now();
    }
    Ok(())
}

/// Has whoever of the party stands in the gap `who` was ordered over to `far` in vain walk on ahead through it; whether anybody was sent. (Into the cell of the toll house's confiscated goods the
/// others followed the host through its one opening and stood in it: twice the host was ordered out again, and the map had to take the party out, 2026-12-31.)
fn clears_the_gap(player: &mut Player, who: &str, far: Pos, name: &str) -> Result<bool, BridgeError> {
    let Some(at) = player.bridge.position(who)? else { return Ok(false) };
    let mut inside = Vec::new();
    for member in crate::play::story::party(player)? {
        if !same(&member, who) && player.bridge.position(&member)?.is_some_and(|p| (p[1] - at[1]).abs() < AT_ITS_END && beside_the_line(p, at, far) <= IN_THE_GAP) {
            inside.push(member);
        }
    }
    let ahead = player.travel.chart.walk_on(far);
    let on = ahead.iter().copied().take_while(|p| flat_distance(*p, far) <= SENT_ON).last();
    log_info!(LOG, "{name}: {who} gets not over to [{}]: {inside:?} in the gap, sent on to {on:?}", over_to(far));
    let Some(on) = on else { return Ok(false) };
    let mut sent = false;
    for member in inside {
        sent |= travel::walk_to(player, &member, on, "bg3bot_walk")?;
    }
    Ok(sent)
}

/// How far `p` is from the line between `a` and `b` on the flat, in metres.
fn beside_the_line(p: Pos, a: Pos, b: Pos) -> f64 {
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let along = ((p[0] - a[0]) * dx + (p[2] - a[2]) * dz) / (dx * dx + dz * dz).max(0.01);
    let t = along.clamp(0.0, 1.0);
    (p[0] - a[0] - t * dx).hypot(p[2] - a[2] - t * dz)
}

/// What a climb without an item to `far` is noted under.
fn over_to(far: Pos) -> String {
    format!("{:.0},{:.0}", far[0], far[2])
}

impl super::Chart {
    /// Something that may work a door, a wall or a gate was just used.
    pub(crate) fn lever_pulled(&mut self) {
        self.worked = Some(Instant::now());
    }

    /// Lets the climbs and gaps by `spots`, where something came open, in to the ways again, whatever was tried there in vain before.
    pub(super) fn let_in_again(&mut self, spots: &[Pos]) {
        let by = |key: &str| {
            let at = key.split_once(',').and_then(|(x, z)| Some((x.parse::<f64>().ok()?, z.parse::<f64>().ok()?)));
            at.is_some_and(|(x, z)| spots.iter().any(|spot| (spot[0] - x).hypot(spot[2] - z) <= CAME_OPEN_BY))
        };
        self.tired.retain(|key, _| !by(key));
        self.climbs.retain(|(_, key, _)| !by(key));
    }
}

/// Ends the wait on the climbs without an item `who` was ordered over of late, its walk stalled: the walker is not on its way over
/// (a way found the next moment led it off the other way), and the next step orders it again at once (the host stood four seconds
/// before the defiled temple's doorway, the climb taken as under way, 2026-12-18). The orders still count against [`GAP_ORDERS`].
pub(crate) fn stalled(player: &mut Player, who: &str) {
    let Some(long_ago) = Instant::now().checked_sub(CLIMB_TIME) else { return };
    for (w, _, at) in player.travel.chart.climbs.iter_mut().filter(|(w, _, at)| same(w, who) && at.elapsed() < CLIMB_TIME) {
        log_debug!(LOG, "{w}'s climb ordered {:.1} s ago is not under way: its walk stalled", at.elapsed().as_secs_f64());
        *at = long_ago;
    }
}

/// Takes `who` over a link as [`take`] does, but a ladder (or a door that leads elsewhere) only once a climb: used again while
/// the climber is still on it, the game takes it straight back the way it came, up and down for as long as the
/// order is repeated. So a climb ordered is left [`CLIMB_TIME`] to end (true: under way), and a walker that has
/// taken one ladder [`CLIMBS_MOST`] times within [`CLIMBS_WITHIN`] is going back and forth between two things on
/// two floors: the ladder is not taken again for now (false: no way on, and what was walked to is left).
pub(crate) fn climb(player: &mut Player, who: &str, ladder: &str, far: Pos, name: &str) -> Result<bool, BridgeError> {
    if shown_by_the_ring(ladder) && ring_on(player, who, ladder, name)? {
        return Ok(true);
    }
    // (A door the grid has no ground under is opened, or struck where jammed, before it is walked through.)
    if GATES.iter().any(|g| g.1 == ladder) {
        if let Some(at) = player.travel.chart.fixtures.doors.iter().find(|(door, _)| door == ladder).map(|(_, at)| *at) {
            if closed(player, ladder)? {
                return try_door(player, who, ladder, at, name);
            }
        }
        return take(player, who, ladder, far);
    }
    if let Some(waiting) = passages::unlock(player, who, ladder, name)? {
        return Ok(waiting);
    }
    if ladder.is_empty() {
        // (A climb or a gap crossed on the game's own path: an order the engine does not carry out (no path over it after all) was
        // repeated every step for a minute, the party stood by it. Ordered once in a while, and only so often.)
        let key = over_to(far);
        gets_on(player, who, far)?;
        let climbs = &mut player.travel.chart.climbs;
        climbs.retain(|(_, _, at)| at.elapsed() < CLIMBS_WITHIN);
        let mine: Vec<Instant> = climbs.iter().filter(|(w, l, _)| same(w, who) && *l == key).map(|(_, _, at)| *at).collect();
        if let Some(ordered) = mine.last().filter(|at| at.elapsed() < CLIMB_TIME) {
            // (An order the walker stands where it was given for, a moment on, is none under way: the engine has no path over it. It was waited
            // five seconds for, twice, on the Knights of the Shield's secret wall, 2026-12-21.)
            if ordered.elapsed() < CLIMB_BEGINS || !not_begun(player, who)? {
                return Ok(true);
            }
            log_debug!(LOG, "{who}'s climb ordered {:.1} s ago did not begin: the walker stands where it was ordered", ordered.elapsed().as_secs_f64());
            let cleared = format!("{key} cleared");
            if !player.travel.chart.climbs.iter().any(|(_, l, _)| *l == cleared) && clears_the_gap(player, who, far, name)? {
                // (Its own order was none it could follow, and is given again.)
                let climbs = &mut player.travel.chart.climbs;
                climbs.retain(|(w, l, _)| !(same(w, who) && *l == key));
                climbs.push((who.to_string(), cleared, Instant::now()));
                return Ok(true);
            }
        }
        if mine.len() >= GAP_ORDERS {
            log_info!(LOG, "{name}: {who} was ordered over to [{key}] {} times of late and is no further: not again for now", mine.len());
            player.travel.chart.tired.insert(key, Instant::now());
            // (The way found is dropped, with the climb in it: the next is found without.)
            player.travel.chart.way = None;
            return Ok(false);
        }
        // (A closed door right before it is opened first: the step up behind the Wyrmway's door of Courage was ordered six times through the shut door, and the trial given up, 2026-12-26.)
        if let Some(at) = player.bridge.position(who)? {
            let door = super::doors::closed_door(player, at, far)?;
            let door = door.and_then(|door| player.travel.chart.fixtures.doors.iter().find(|(d, spot)| *d == door && flat_distance(at, *spot) <= DOOR_BEFORE).cloned());
            if let Some((door, spot)) = door.filter(|(door, _)| !player.travel.chart.shut.contains_key(door)) {
                return try_door(player, who, &door, spot, name);
            }
        }
        // (What stands shut in between is no climb tried in vain, and the wall whose lever was just pulled is waited for: the Knights of the Shield's secret wall counted as two tries within six
        // seconds, the gap in it was left out of the ways for hours though it stood open by then, and the party went 500 m through the city and the sewers for a wardrobe 16 m off, 2026-12-29.)
        if let Some(shut) = player.bridge.position(who)?.map(|at| barred(player, at, far)).transpose()?.flatten() {
            if player.travel.chart.worked.is_some_and(|at| at.elapsed() < LEVER_TAKES) {
                return Ok(true);
            }
            log_info!(LOG, "{name}: {shut} stands shut before the climb to [{key}]: left out of the ways until it opens");
            let now = Instant::now();
            player.travel.chart.tired.insert(key, now.checked_sub(passages::TIRED.saturating_sub(BEHIND_A_DOOR)).unwrap_or(now));
            player.travel.chart.way = None;
            return Ok(false);
        }
        log_info!(LOG, "{name}: {who} takes the climb to [{key}]");
        if let Some(at) = player.bridge.position(who)? {
            player.travel.chart.climbed_from.insert(guid(who).to_string(), (at, far));
        }
        player.travel.chart.climbs.push((who.to_string(), key, Instant::now()));
        return take(player, who, ladder, far);
    }
    // (An errand by the way takes nobody straight back over the ladder it has just taken.)
    if ladder::turned_back(player, who, ladder, name) {
        log_info!(LOG, "{name}: not back over the {ladder} {who} has just taken: left for now");
        return Ok(false);
    }
    if ladder::led_back(player, who, ladder)? {
        log_info!(LOG, "{name}: {who} was up the {ladder} and is at its foot again, led back by the game: no way on from its end, left out of the ways for half an hour");
        player.travel.ladders.remove(guid(who));
        let chart = &mut player.travel.chart;
        // (Noted ahead of time: a ladder so noted is left out for `passages::LADDER_TIRED` after it.)
        chart.tired.insert(ladder.to_string(), Instant::now() + NO_WAY_ON);
        chart.way = None;
        return Ok(false);
    }
    // (A climb the game took up for nothing is ordered again, and was none. One it takes up never is no way for the host now:
    // the party stood by the Selûnite outpost's fishnet for five seconds at a time, for each of the baskets above it.)
    let nothing = ladder::came_to_nothing(player, who, ladder)?;
    if nothing.is_some_and(|times| times >= ladder::AGAIN_MOST) && player.story.host.as_deref().is_some_and(|host| same(host, who)) {
        let foot = player.travel.ladders.remove(guid(who)).map(|climb| climb.foot);
        if foot.is_some_and(|foot| flat_distance(foot, far) < ladder::WALKED_OFF) {
            log_info!(LOG, "{name}: the game took up no climb of the {ladder} for {who} however often it was ordered: left out of the ways for now");
            player.travel.chart.tired.insert(ladder.to_string(), Instant::now());
            player.travel.chart.way = None;
            return Ok(false);
        }
    }
    if nothing.is_some_and(|times| times < ladder::AGAIN_MOST) {
        log_info!(LOG, "{name}: the game took up no climb of the {ladder} for {who}: ordered again");
        ladder::again(player, who);
        let climbs = &mut player.travel.chart.climbs;
        if let Some(last) = climbs.iter().rposition(|(w, l, _)| same(w, who) && l == ladder) {
            climbs.remove(last);
        }
    }
    let climbs = &mut player.travel.chart.climbs;
    climbs.retain(|(_, _, at)| at.elapsed() < CLIMBS_WITHIN);
    let mine: Vec<Instant> = climbs.iter().filter(|(w, l, _)| same(w, who) && l == ladder).map(|(_, _, at)| *at).collect();
    if mine.last().is_some_and(|at| at.elapsed() < CLIMB_TIME) {
        return Ok(true);
    }
    // (Only where it was the last thing the walker took: back by another door at the foot of one it went through a minute
    // before, the host took the way out of the grove's inner room for one that led nowhere, and stood shut in.)
    let last_taken = climbs.iter().filter(|(w, _, _)| same(w, who)).max_by_key(|(_, _, at)| *at).is_some_and(|(_, l, _)| l == ladder);
    let nowhere = match mine.last().filter(|_| last_taken) {
        Some(used) => passages::did_nothing(player, who, ladder, *used)?,
        None => false,
    };
    if nowhere {
        log_info!(LOG, "{name}: {ladder} leads {who} nowhere (too small for it, perhaps): not taken again");
        return Ok(false);
    }
    if mine.len() >= CLIMBS_MOST && !only_way_out(player, who, ladder)? {
        log_info!(LOG, "{name}: {who} has taken the {ladder} {} times of late: not again for now (no going up and down it)", mine.len());
        // (One sent up and down so climbs on of itself, by the orders the game still holds: cut off. A companion led stood
        // at a ladder's head for seven minutes, climbing, and the party waited for it.)
        ladder::cut_a_looping_climb(player, who)?;
        return Ok(false);
    }
    // (Nor is one taken while another of the party is on a ladder: the game drops the order, and the rest follow in turn.)
    if ladder::taken(player, who)? {
        return Ok(true);
    }
    let foot = player.bridge.position(who)?.unwrap_or_default();
    // (Nor through a door that is shut: the game carries out the use of what stands right behind one. Six tries at the lock of the Wyrmway's way down had failed, and the party was in the
    // dragon's hall all the same by the passage a metre and a half behind it, 2026-12-26: that is cheating.)
    if let Some(at) = player.bridge.position(ladder)? {
        if let Some(door) = super::doors::closed_door(player, foot, at)?.filter(|door| !same(door, ladder)) {
            log_info!(LOG, "{name}: the {ladder} lies behind {door}, which is shut: not taken");
            // (Noted as of a while ago: the door may open any moment, and the passage is asked about again soon.)
            let now = Instant::now();
            player.travel.chart.tired.insert(ladder.to_string(), now.checked_sub(passages::LADDER_TIRED.saturating_sub(BEHIND_A_DOOR)).unwrap_or(now));
            player.travel.chart.way = None;
            return Ok(false);
        }
    }
    player.travel.chart.climbs.push((who.to_string(), ladder.to_string(), Instant::now()));
    passages::by_itself(player, who, ladder, far)?;
    ladder::note(player, who, ladder, foot, far[1], name);
    if player.story.host().is_some_and(|host| same(host, who)) {
        player.arrival.order(foot, far, Instant::now());
    }
    take(player, who, ladder, far)
}

/// Whether nothing but `ladder` leads `who` out of where it stands: it is taken then however often it was of late. (Up in the temple's belfry for the fourth time in three minutes, the party had the
/// one ladder down shut to it for going up and down it, and stood there: "now characters paused fix it", the user, 2026-12-29.)
fn only_way_out(player: &mut Player, who: &str, ladder: &str) -> Result<bool, BridgeError> {
    let Some(at) = player.bridge.position(who)? else { return Ok(false) };
    let before = player.travel.chart.tired.insert(ladder.to_string(), Instant::now());
    let shut_in = super::cramped(player, who, at);
    match before {
        Some(before) => player.travel.chart.tired.insert(ladder.to_string(), before),
        None => player.travel.chart.tired.remove(ladder),
    };
    let shut_in = shut_in?;
    if shut_in {
        log_info!(LOG, "the {ladder} is the only way out of where {who} stands: taken once more");
    }
    Ok(shut_in)
}

/// How far apart the ground under a jump's line is asked about, in metres; how many such spots in a row with none make the jump one
/// over a chasm.
const CHASM: (f64, usize) = (0.5, 3);

/// Whether a jump of `who` from `from` to `to` goes over a chasm: a stretch of its line under which the game has no ground to stand
/// on at any height, so that who comes up short there is dead on the spot, as in deep water. Those linked to a leader jump after it
/// of themselves, from wherever they stand, and come up short: Lae'zel went into the bog's deep water so twice within ten minutes,
/// a third of a second after Wyll had jumped its 4.3 m and before the bot had told her anything (2026-12-18). So such a jump is made
/// as one over deep water is: the others unlinked first, then led to its lip and over one at a time.
pub(super) fn over_a_chasm(player: &Player, who: &str, from: Pos, to: Pos) -> Result<bool, BridgeError> {
    let length = flat_distance(from, to);
    let spots = (length / CHASM.0).floor() as usize;
    if spots <= CHASM.1 {
        return Ok(false);
    }
    let asks: Vec<Value> = (1..spots)
        .map(|i| {
            let along = i as f64 * CHASM.0 / length;
            json!({ "query": "FindValidPosition", "args": [from[0] + (to[0] - from[0]) * along, from[1], from[2] + (to[2] - from[2]) * along, CHASM.0 * 0.8, who, 0, null, null, null] })
        })
        .collect();
    let ground: Vec<bool> = player.bridge.batch(&asks)?.iter().map(|a| a.get("ok").and_then(Value::as_bool) == Some(true) && a.get("args").is_some_and(Value::is_array)).collect();
    Ok(falls::bare_stretch(&ground) >= CHASM.1)
}

/// The first of `spots` the game has ground at for `who`, within `radius` metres of it, as the game puts it. All are asked in one go: the eight nearest, asked
/// one by one, were all bare at a sloping brink with ground two metres on, and Astarion was called for and gone back for a whole minute (2026-12-27).
pub(super) fn first_on_ground(player: &Player, who: &str, spots: &[Pos], radius: f64) -> Result<Option<Pos>, BridgeError> {
    if spots.is_empty() {
        return Ok(None);
    }
    let asks: Vec<Value> = spots.iter().map(|p| json!({ "query": "FindValidPosition", "args": [p[0], p[1], p[2], radius, who, 0, null, null, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    let on = |a: &Value| {
        let args = a.get("args").filter(|_| a.get("ok").and_then(Value::as_bool) == Some(true))?;
        Some([args.get(6)?.as_f64()?, args.get(7)?.as_f64()?, args.get(8)?.as_f64()?])
    };
    Ok(answers.iter().find_map(on))
}

/// How long a landing the game has said no to is told to nobody, and how far from a jump's planned landing such ones are looked at, in metres.
const NO_LANDING: (Duration, f64) = (Duration::from_secs(600), 4.0);

impl super::Chart {
    /// Notes that the game said no to a jump onto `spot`.
    pub(super) fn no_landing(&mut self, spot: Pos) {
        self.no_landings.retain(|(at, when)| when.elapsed() < NO_LANDING.0 && flat_distance(*at, spot) > 0.1);
        self.no_landings.push((spot, Instant::now()));
    }

    /// Lets go of the jumps of this level given up for those led, and of the landings refused: another way over is looked for, or the same tried once more.
    pub(crate) fn try_afresh(&mut self) {
        let level = self.fixtures.level.clone();
        self.given_up.retain(|(on, _)| *on != level);
        self.no_landings.clear();
        self.refusals.clear();
        self.ordered.clear();
        self.way = None;
    }

    /// Gives up the jump `who` was told last and has not made: another way is found for it.
    pub(crate) fn leave_jump_of(&mut self, who: &str) {
        if let Some(last) = self.ordered.remove(guid(who)) {
            let spots: Vec<Pos> = last.spots.iter().copied().chain([last.from]).collect();
            self.give_up_jump(&spots);
        }
        self.way = None;
    }

    /// The landings about `landing` the game has said no to of late.
    pub(super) fn no_landings(&self, landing: Pos) -> Vec<Pos> {
        let near = |(at, when): &&(Pos, Instant)| when.elapsed() < NO_LANDING.0 && flat_distance(*at, landing) < NO_LANDING.1;
        self.no_landings.iter().filter(near).map(|(at, _)| *at).collect()
    }

    /// The walk the way being followed goes on with from `at`, up to its next jump or door.
    pub(crate) fn walk_on(&self, at: Pos) -> Vec<Pos> {
        let Some(way) = self.way.as_ref() else { return Vec::new() };
        let nearest = (0..way.legs.len()).min_by(|&a, &b| super::apart(super::end(&way.legs[a]), at).total_cmp(&super::apart(super::end(&way.legs[b]), at)));
        let on = way.legs.iter().skip(nearest.map_or(0, |i| i + 1));
        on.map_while(|leg| if let crate::map::route::Leg::Walk(p) = leg { Some(*p) } else { None }).collect()
    }

    /// Forgets the ladders climbed of late (a fight won: its climbs up and down were no loop of an errand's).
    pub(crate) fn forget_climbs(&mut self) {
        self.climbs.clear();
    }
}

/// How far to either side of a landing the game refused time and again the wall it took for a gap goes on, in metres.
const WALL_ON: f64 = 7.0;

/// The landing of a jump from `from` the game has refused time and again, and those to either side of it: a wall the map took for a gap, and none is jumped along its length again. (Six
/// jumps were refused one after another about Sharess' Caress, each a metre further along the same house, and the party went round it twice before it took the bridge under its roof:
/// "characters are looping fix it", the user, 2026-12-26. A walker left with no way at all is let try them again.)
pub(super) fn along_the_wall(from: Pos, landing: Pos) -> [Pos; 3] {
    let (dx, dz) = (landing[0] - from[0], landing[2] - from[2]);
    let long = dx.hypot(dz).max(f64::MIN_POSITIVE);
    let beside = |side: f64| [landing[0] - side * WALL_ON * dz / long, landing[1], landing[2] + side * WALL_ON * dx / long];
    [landing, beside(1.0), beside(-1.0)]
}

/// How far `who` jumps from `from` to `landing`: down a long way farther, where no fall hurts it. (Lae'zel spent her jump on the Shadowfell's first rock, 14 m off and 21 m down, which any of the
/// party reaches there, and the two after her were told nothing till it took, 2026-12-31.)
pub(super) fn reach_over(player: &mut Player, who: &str, from: Pos, landing: Pos) -> Result<f64, BridgeError> {
    let (reach, drop) = (jumps::leap(player, who)?, from[1] - landing[1]);
    Ok(if drop > 1.0 && jumps::floats(player, who)? { falls::reach_down(reach, drop) } else { reach })
}

/// The jump of one led, from where it stands: ordered when the landing is within what it jumps (the game refuses a jump from
/// farther: three followers stood a metre and more behind the lip of a 4 m gap, a metre short of their 4.5 m, were told to jump
/// three times each, and were sent 500 m round while the host waited across, 2026-12-19), else it is led to the `lip` first.
pub(super) fn jump_led(player: &mut Player, grid: &Grid, who: &str, from: Pos, landing: Pos, lip: Option<Pos>) -> Result<Option<bool>, BridgeError> {
    let allowed = reach_over(player, who, from, landing)?;
    let apart = flat_distance(from, landing);
    if let Some(lip) = lip.filter(|lip| apart > allowed && flat_distance(*lip, landing) + LIP_GAIN < apart) {
        log_debug!(LOG, "{who} stands {apart:.1} m from the landing, and jumps {allowed:.1}: led to the lip first");
        return travel::walk_to(player, who, lip, "bg3bot_walk").map(Some);
    }
    if jumps::jump(player, grid, who, landing)?.is_some() {
        return Ok(Some(true));
    }
    // (Every free spot too far from where it stands: from the lip itself more are in reach.)
    let nearer = lip.filter(|lip| flat_distance(*lip, from) > LIP_GAIN * 2.0 && flat_distance(*lip, landing) + LIP_GAIN < apart && !jumps::awaits_a_boost(player, who));
    match nearer {
        Some(lip) => travel::walk_to(player, who, lip, "bg3bot_walk").map(Some),
        None => Ok(Some(false)),
    }
}

/// How much nearer the landing the lip of a jump must be than where the follower stands for it to be led there, in metres.
const LIP_GAIN: f64 = 0.2;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::Event;

    #[test]
    fn a_jump_refused_on_the_run_leaves_its_edge_free() {
        let mut chart = crate::play::story::chart::Chart::default();
        let known = chart.lips().len();
        assert!(chart.once_more([40.0, 0.0, 40.0], [44.0, 0.0, 40.0], true) && chart.lips().len() == known, "of a walker not come to rest");
        assert!(chart.once_more([40.0, 0.0, 40.0], [44.0, 0.0, 40.0], false) && chart.lips().len() == known + 1, "of one at rest: a step along the edge next");
    }

    #[test]
    fn who_stands_in_a_gap_is_told_from_who_stands_by_it() {
        let (inside, out) = ([-119.25, 28.2, -76.75], [-117.75, 28.1, -76.75]);
        assert!(beside_the_line([-118.5, 28.1, -76.5], inside, out) < IN_THE_GAP, "in the opening itself");
        assert!(beside_the_line([-117.5, 28.1, -76.75], inside, out) < IN_THE_GAP, "right behind it");
        assert!(beside_the_line([-115.0, 28.1, -76.75], inside, out) > IN_THE_GAP, "well past it");
        assert!(beside_the_line([-118.5, 28.1, -79.0], inside, out) > IN_THE_GAP, "to its side");
    }

    #[test]
    fn a_wall_goes_on_to_either_side_of_a_landing_refused() {
        assert_eq!(super::along_the_wall([0.0, 47.0, 90.0], [0.0, 46.8, 94.0]), [[0.0, 46.8, 94.0], [-7.0, 46.8, 94.0], [7.0, 46.8, 94.0]]);
    }

    #[test]
    fn one_who_jumps_after_the_host_by_itself_is_in_the_air_till_it_lands() {
        let karlach = "S_Player_Karlach_2c76687d-93a2-477b-8b18-8a14b549304c";
        let event = |seq, name: &str| Event { seq, name: name.into(), args: vec![json!(karlach), json!(JUMP), json!("projectile"), json!(""), json!(8268)], ..Event::default() };
        let mut state = GameState::default();
        assert!(!leaps(&state, karlach, 2.0), "nothing begun");
        state.apply_all(&[event(1, "UsingSpell")]);
        assert!(leaps(&state, karlach, 2.0), "begun, which no order of the bot's told of");
        state.apply_all(&[event(2, "CastSpell"), event(3, "CastedSpell")]);
        assert!(leaps(&state, karlach, 2.0), "the cast is over a moment before the landing");
        state.casts.values_mut().flatten().for_each(|cast| cast.at -= LANDS);
        assert!(!leaps(&state, karlach, 2.0), "landed");
        state.apply_all(&[event(4, "UsingSpell"), Event { args: vec![json!(karlach), json!(JUMP), json!("projectile"), json!(""), json!(8269)], ..event(5, "CastSpellFailed") }]);
        assert!(!leaps(&state, karlach, 2.0), "refused");
    }

    #[test]
    fn jumps_told_in_vain_are_counted_while_the_jumper_stands_about_there() {
        let told = Ordered { from: [79.8, 47.8, 3.2], spots: vec![[77.75, 45.9, 4.25]], at: Instant::now(), tries: 3, seq: 0 };
        assert_eq!(told.vain([80.8, 47.3, 3.8]), 3, "walked about for a better spot");
        assert_eq!(told.vain([77.75, 45.9, 4.25]), 0, "down where it was told to jump to");
        let up = Ordered { from: [-662.25, 0.08, -342.75], spots: vec![[-662.25, 1.1, -343.75]], at: Instant::now(), tries: 1, seq: 0 };
        assert!(up.landed([-662.25, 1.1, -343.75]) && !up.landed(up.from), "up a step a metre high");
    }

    #[test]
    fn a_landing_the_game_said_no_to_is_told_to_nobody_for_a_while() {
        let (mut chart, planned) = (super::super::Chart::default(), [198.25, 20.24, 606.75]);
        chart.no_landing([198.25, 19.84, 607.75]);
        chart.no_landing([198.25, 19.84, 607.75]);
        assert_eq!(chart.no_landings(planned), [[198.25, 19.84, 607.75]], "once, however often it was refused");
        assert!(chart.no_landings([-438.75, 6.04, -192.25]).is_empty(), "another jump's landings are its own");
    }

    #[test]
    fn a_jump_just_refused_is_not_forgotten_for_a_side_matter() {
        let mut chart = super::super::Chart::default();
        chart.missed_jump(&[[-81.75, 30.09, -79.25]], true);
        chart.let_all_go(true);
        assert!(chart.vain_about([-79.75, 29.85, -77.25]), "the wall is no gap a moment later either");
        chart.let_all_go(false);
        assert!(!chart.vain_about([-79.75, 29.85, -77.25]), "what the story needs is looked at afresh in full");
    }

    #[test]
    fn a_jumper_is_let_be_till_it_lands() {
        let soon = Duration::from_millis(500);
        assert!(aloft(soon, None, false), "in the air");
        assert!(!aloft(soon, Some(false), false), "landed");
        assert!(!aloft(soon, Some(true), false), "refused");
        assert!(!aloft(soon, None, true), "the order passed over");
        assert!(!aloft(Duration::from_secs(5), None, false), "nothing is waited for for good");
    }
}
