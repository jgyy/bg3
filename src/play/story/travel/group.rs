//! The party as one group: its members chained to the host's group, parted from it where one must go alone, and
//! gathered again where one lags behind.

use std::time::{Duration, Instant};

use super::{hop, regroup, step_towards, strays, walk_to, Recall, FALLING_FOR, LEFT_BEHIND, RECALL_LEAST, STRAY, TRAILING, TRAIL_LOOK};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::walkthrough::{Done, Goal, Objective};
use crate::play::story::{chart, loot, party, waypoint, GATHERING, GATHER_HOLD, GATHER_PATIENCE, NO_WAY_PATIENCE};
use crate::play::{Player, Step};

use super::LOG;

/// Whether `member` is linked to `host`'s group (linked members follow the host by themselves).
pub(in crate::play::story) fn linked(player: &Player, member: &str, host: &str) -> Result<bool, BridgeError> {
    Ok(player.bridge.query("InSamePartyGroup", &[serde_json::json!(member), serde_json::json!(host), serde_json::Value::Null])?.and_then(|a| a.get(2).and_then(serde_json::Value::as_i64)) == Some(1))
}

/// A gap the host has jumped where no walk joins the two sides: the others have yet to come over it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Across {
    /// where the host jumped from
    pub(crate) from: Pos,
    /// where it landed
    pub(crate) landing: Pos,
    /// when it landed
    pub(crate) since: Instant,
    /// whether it has stepped on from the landing, to make room for those who come after
    pub(crate) cleared: bool,
}

/// How long the host holds at its landing for the others to come over a gap (then whoever cannot is seen to as any who
/// strays: called, gone back for, or left for a while).
const ACROSS_FOR: Duration = Duration::from_secs(20);

/// How near the spot the host jumped from one still has the gap before them, in metres. (Jumped over on the way to a hatch, a gap of the
/// streets had all three companions count as left behind it in the cellar below, a kilometre off on the map, though they stood beside
/// the host: it called them for twenty seconds, 2026-12-16.)
const BY_THE_GAP: f64 = 40.0;

/// A gap less than so many metres across leaves nobody behind: whoever stands before it stands by the host. (After a hop of a metre down
/// the sewers' rubble the party called one another back and forth over it, two metres apart, for twenty seconds, 2026-12-16.)
const STEP_OVER: f64 = 2.0;
/// How near the host somebody is with it, whatever they are still said to have to come over, in metres.
const BESIDE: f64 = 3.0;

/// How far on from its landing the host walks while the others come over the gap behind it, no enemies being about, in metres: farther on it holds for them, as it does before the next jump,
/// ladder or door. (It stood at each landing until the last of the three was over, 4.8 s at the middle one of fifteen crossings and 8.7 s at the longest, for jumps of half a second each: "jumping
/// party still quite slow fix it", the user, 2026-12-29.)
const WALKS_ON: f64 = 12.0;
/// How long those linked to the host are left to follow it over a gap by themselves, as the game has them do, before they are called over it (the game's time).
const FOLLOWS_OVER: Duration = Duration::from_millis(2400);

/// Whether the host may walk on from where it landed while others have yet to come over the gap behind it: a little way, and with no enemies about.
fn walks_on(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let Some(gap) = player.travel.across else { return Ok(false) };
    let near = player.bridge.position(host)?.is_some_and(|at| apart(at, gap.landing) < WALKS_ON);
    Ok(near && !foes_near(player, host)?)
}

/// How far apart two spots are, height counted.
fn apart(a: Pos, b: Pos) -> f64 {
    (flat_distance(a, b).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

impl Across {
    /// Whether one at `p` is still on the side the host jumped from, and by it.
    fn beyond(&self, p: Pos) -> bool {
        let back = apart(p, self.from);
        apart(self.from, self.landing) >= STEP_OVER && back < BY_THE_GAP && back < apart(p, self.landing)
    }
}

/// Whether one at `p` is still on the far side of the gap the host has just jumped.
pub(super) fn beyond(player: &Player, p: Pos) -> bool {
    player.travel.across.is_some_and(|gap| gap.since.elapsed() < ACROSS_FOR && gap.beyond(p))
}

/// Whether the host is on its way back for `member`, `d` metres off, who has not stirred from where it was called, `stands`: it is with
/// the party once the host is beside it. (Taken for one who follows from twelve metres on, Karlach stood below a ledge of the hag's
/// grounds while the host turned back for her and round again every ten seconds, for five minutes, 2026-12-22.)
pub(super) fn gone_for(player: &Player, member: &str, stands: Pos, d: f64) -> bool {
    d > BESIDE && player.travel.recalls.get(member).is_some_and(|r| r.fetched.is_some() && super::distance3(stands, r.walked.0) <= super::A_STEP)
}

/// Whether `member` was left where it stands for a while (it could not be brought back).
pub(super) fn left_behind(player: &Player, member: &str) -> bool {
    player.travel.recalls.get(member).is_some_and(|r| r.left.is_some_and(|t| t.elapsed() < LEFT_BEHIND))
}

/// Whether `member`, unlinked a moment ago for a long jump, is to come after the host all the same.
pub(crate) fn to_follow(player: &Player, member: &str) -> bool {
    player.travel.falling.is_some_and(|t| t.elapsed() < FALLING_FOR) && !left_behind(player, member)
}

/// Whether somebody of the party has yet to come over the gap the host has just jumped (those down, in a fight or left for
/// a while aside); once nobody has, or the time for it is over, the gap is forgotten.
pub(super) fn yet_to_cross(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let Some(gap) = player.travel.across else { return Ok(false) };
    // (Gone back over it itself, for one who did not come, the host has nobody beyond it: three who stood by it were called to it for ten seconds more, 2026-12-28.)
    let returned = player.bridge.position(host)?.is_some_and(|p| gap.beyond(p));
    if gap.since.elapsed() < ACROSS_FOR && !returned {
        for member in party(player)? {
            if same(&member, host) || left_behind(player, &member) || player.bridge.hitpoints(&member)? == Some(0) || player.bridge.is("IsInCombat", &member)? {
                continue;
            }
            if player.bridge.position(&member)?.is_some_and(|p| gap.beyond(p)) {
                return Ok(true);
            }
        }
    }
    player.travel.across = None;
    Ok(false)
}

/// Whether the host stands for the others' sake now, by a door, past a gap they have yet to jump, or till they have come up to it: waits that end by themselves, and no order that moves
/// nobody. (Three followed down the Arcane Tower one by one in 16 s: the bloom they had come 250 m for was given up in the fifteenth, with the last in the air, 2026-12-25.)
pub(crate) fn waits_for_others(player: &Player) -> bool {
    // (Nor on the way back for one who could not come: the hag, beaten, was given up in the second the host set out for Astarion, 2026-12-28.)
    player.travel.chart.waits_for_party()
        || player.travel.fetch.is_some()
        || player.travel.across.is_some_and(|gap| gap.since.elapsed() < ACROSS_FOR)
        || player.story.gather_since.is_some_and(|t| t.elapsed() < GATHER_PATIENCE)
}

/// How near the lip those wait whose turn at it has not come, in metres (from farther off they walk up meanwhile).
const BY_THE_LIP: f64 = 6.0;

/// Whether `member`, at `stands`, is let be: in the middle of its own jump, or by the lip of the gap the host has just jumped while another has its turn there.
/// None of that is time spent not coming. (Three were ordered to the one lip five times a second, shoved one another off it and ended one another's jumps; the
/// last was gone back for as it jumped, and stood alone where the host had been: "jumping is very wonky", the user, 2026-12-24.)
pub(super) fn let_be(player: &mut Player, host: &str, member: &str, stands: Pos) -> Result<bool, BridgeError> {
    let called = player.travel.recalls.get(member).is_some_and(|r| r.left.is_none());
    // (Linked, it comes after the host by itself, all three at once: told one after another to walk up to the one lip and jump, each took two seconds and a half.)
    let fresh = player.travel.across.is_some_and(|gap| gap.since.elapsed() < FOLLOWS_OVER.div_f64(player.speed.max(1.0)));
    if !called && fresh && beyond(player, stands) && super::linked(player, member, host)? {
        return Ok(true);
    }
    let flies = called && chart::mid_jump(player, member);
    let waits = !flies && !left_behind(player, member) && beyond(player, stands) && {
        let lip = player.travel.across.map_or(stands, |gap| gap.from);
        flat_distance(stands, lip) <= BY_THE_LIP && turn_at_the_gap(player, host)?.is_some_and(|turn| !same(&turn, member))
    };
    // (Nor is the pause between two long jumps, in which none is ordered, time spent not coming.)
    let paused = called && beyond(player, stands) && chart::in_the_air(player);
    if flies || waits || paused {
        if let Some(recall) = player.travel.recalls.get_mut(member) {
            (recall.since, recall.walked.1) = (Instant::now(), Instant::now());
        }
    }
    Ok(flies || waits)
}

/// Notes that `member` is called now, unless it comes by itself this very moment: whether it does. (Looked at once more right before the call: one linked jumps after the host by itself, and
/// a walk ordered in the air drops it into the gap. Nor is one `linked` called between one's climb of a ladder and the next one's: Shadowheart, on it by then, climbed it a second time as
/// ordered, down, and once more to come up, 2026-12-27.)
pub(super) fn comes_by_itself(player: &mut Player, member: &str, linked: bool, now: Instant) -> Result<bool, BridgeError> {
    player.read_events()?;
    if chart::mid_jump(player, member) || linked && super::ladder::queues(player) {
        return Ok(true);
    }
    // (One whose turn to jump has not come, another being in the air, is called again as soon as it has.)
    let sooner = if chart::in_the_air(player) { super::RECALL.div_f64(player.speed.max(1.0)).max(super::RECALL_LEAST).saturating_sub(super::NEXT_JUMP) } else { Duration::ZERO };
    if let Some(recall) = player.travel.recalls.get_mut(member) {
        recall.called = now.checked_sub(sooner).unwrap_or(now);
    }
    Ok(false)
}

/// How long after its last call one called back is called again: it has walked its hop to the end (`arrived`, told by the game) and came nearer by it, so it is told the next at once; else it is
/// given the time a hop takes. (Led out of the hatchery's acid a metre or two at a time, Astarion stood a second and more after each, 2026-12-27.)
pub(super) fn next_call(recall: &Recall, arrived: Option<&Instant>, at_the_gap: bool, speed: f64) -> Duration {
    if at_the_gap || recall.walked.1 > recall.called && arrived.is_some_and(|t| *t > recall.called) {
        return super::AT_THE_GAP;
    }
    super::RECALL.div_f64(speed.max(1.0)).max(super::RECALL_LEAST)
}

/// Whose turn it is to come over the gap the host has just jumped: whoever is in the middle of a jump, else the one nearest its lip.
fn turn_at_the_gap(player: &mut Player, host: &str) -> Result<Option<String>, BridgeError> {
    let Some(gap) = player.travel.across else { return Ok(None) };
    let mut next: Option<(f64, String)> = None;
    for member in party(player)? {
        if same(&member, host) {
            continue;
        }
        if chart::mid_jump(player, &member) {
            // (Off the ground, it leaves the lip to the next.)
            if chart::off_the_lip(player, &member) {
                continue;
            }
            return Ok(Some(member));
        }
        if left_behind(player, &member) || player.bridge.hitpoints(&member)? == Some(0) || player.bridge.is("IsInCombat", &member)? {
            continue;
        }
        let Some(at) = player.bridge.position(&member)?.filter(|at| gap.beyond(*at)) else { continue };
        let d = flat_distance(at, gap.from);
        if next.as_ref().is_none_or(|(least, _)| d < *least) {
            next = Some((d, member));
        }
    }
    Ok(next.map(|(_, member)| member))
}

/// Has the host, waiting at the landing of its jump for the others, step on along its way: where it came down is the one spot known to take a jumper. Whether
/// it does. (It waited on the landing itself, and those after it were told to spots about it that the game refused.)
fn steps_aside(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    let Some(at) = player.bridge.position(host)? else { return Ok(false) };
    if player.travel.fetch.is_some() || player.travel.across.is_none_or(|gap| gap.cleared || apart(gap.landing, at) > BESIDE) {
        return Ok(false);
    }
    let ahead = player.travel.chart.walk_on(at);
    let Some(aside) = make_room(player, at, &ahead) else { return Ok(false) };
    walk_to(player, host, aside, "bg3bot_walk")
}

/// Has those yet to come over the gap the host has just jumped come over it before a fight is gone into: the step while they do. (However near: on the rock over the necromancer's the three were
/// six to nine metres behind, which passed for together, and Astarion shot at him 0.7 s after he had landed. The fight began with the party in two halves, one of it down to 5%, 2026-12-31.)
pub(super) fn crosses_first(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if !yet_to_cross(player, host)? || !regroup(player, host)? {
        return Ok(None);
    }
    look_again(player);
    if steps_aside(player, host)? {
        return Ok(Some(Step::Acted("making room at the landing".into())));
    }
    Ok(Some(Step::Waited("the party comes over the gap before the fight".into())))
}

/// Whether one at `p` stands before the gap the host has just jumped, by its lip.
pub(crate) fn before_the_gap(player: &Player, p: Pos) -> bool {
    beyond(player, p)
}

/// Whether the host holds where it landed until the others have come over the gap it jumped (not in a fight, nor on its way
/// back for one of them). With a walk ahead (`on_foot`) it walks on a little meanwhile ([`walks_on`]).
pub(crate) fn holds_for_others(player: &mut Player, who: &str, on_foot: bool) -> Result<bool, BridgeError> {
    // (Nor in the camp, where nobody follows: nineteen seconds at a ledge on the way to its trader, 2026-12-27.)
    if player.state.in_combat() || player.state.in_camp(who) || player.travel.fetch.is_some() || player.story.host().is_none_or(|host| !same(host, who)) {
        return Ok(false);
    }
    Ok(yet_to_cross(player, who)? && !(on_foot && walks_on(player, who)?))
}

/// What a hurried step `o` still sees to before its order: how the walk goes, and those yet to come over the gap the host has just jumped, who are called over it. (Nobody was: the host held at
/// each of the three rocks up to the grove passage's forest door for the twenty seconds it holds at the most, the others a jump behind it, "characters idling fix it", the user, 2026-12-28.)
pub(in crate::play::story) fn hurried(player: &mut Player, host: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    super::walking(player, host)?;
    if holds_for_others(player, host, false)? {
        return gather(player, host, o);
    }
    Ok(None)
}

/// How far from the landing the host waits for the others, in metres.
const ROOM: f64 = 5.0;

/// Where the host, holding at a landing at `from`, steps on to so that the others have room to land: the farthest spot of the
/// walk `ahead` (the spots of it in order) within [`ROOM`] of the landing. Once for each landing; None when there is none.
pub(crate) fn make_room(player: &mut Player, from: Pos, ahead: &[Pos]) -> Option<Pos> {
    let gap = player.travel.across.as_mut().filter(|gap| !gap.cleared)?;
    gap.cleared = true;
    let (landing, lip) = (gap.landing, gap.from);
    // (Walked on from it already, at the next jump's lip or a ladder's foot: it stands in nobody's way.)
    if apart(from, landing) > BESIDE {
        return None;
    }
    // (With no walk ahead, another jump or a door next, to any open ground by it: the host stood on the one spot of the mess hall's wall that takes a jumper, the three after it were
    // sent to spots the game refused, and the party stood there for nineteen seconds: "fix the idling", the user, 2026-12-26.)
    let found = room_from(landing, from, ahead).or_else(|| spots_aside(landing, lip).into_iter().find_map(|p| ground_aside(player, from, p)));
    // (And else to whatever ground is by it: the host stood nine seconds on the spot it had come down on from the Arcane Tower's ledge, the one that takes a jumper, with fifteen jumps of the
    // others refused about it, 2026-12-29.)
    let found = found.or_else(|| super::nearing::off_the_landing(player, landing, from));
    if found.is_none() {
        log_info!(LOG, "no room by the landing {landing:?} for the host to step aside to ({} spots of the walk ahead)", ahead.len());
    }
    found
}

/// The ground at `spot`, a step aside for one who stands at `from`, when it lies there in truth and the straight line to it is ground all the way. (A spot off a ledge a metre wide was taken for
/// its nearest ground and ordered as it was: the game walked the host back up to the ledge it had come down from, the others were called up after it, and down and up it went again on each of the
/// terraces by Rivington's well, for eighty seconds: "stuck looping fix it", the user, 2026-12-27.)
fn ground_aside(player: &Player, from: Pos, spot: Pos) -> Option<Pos> {
    let near = chart::ground_about(player, spot, OFF_SPOT, 0.5).into_iter().filter(|p| (p[1] - from[1]).abs() <= LEVEL_WITH && !super::harm::lava::on(player, *p));
    let there = near.min_by(|a, b| flat_distance(*a, spot).total_cmp(&flat_distance(*b, spot)))?;
    (chart::clear(player, from, there) == Some(true)).then_some(there)
}

/// How far about a spot asked for its ground is looked for, in metres.
const OFF_SPOT: f64 = 0.8;
/// How much higher or lower than the walker the ground aside may lie, in metres.
const LEVEL_WITH: f64 = 1.0;

/// How near a landing one who is over the gap already stands in the way of the next, in metres.
const IN_THE_WAY: f64 = 1.8;

/// Has whoever of the party is over the gap and stands about its `landing` walk on from there, for `who` to have a spot within its reach. (Three on the only ground Astarion could jump to, and
/// Astarion was told of a spot too far off every half second for seven seconds, at each crossing, 2026-12-27.)
pub(crate) fn clear_the_landing(player: &mut Player, who: &str, landing: Pos) -> Result<(), BridgeError> {
    let Some(gap) = player.travel.across.filter(|gap| flat_distance(gap.landing, landing) <= ROOM) else { return Ok(()) };
    let mut stands = Vec::new();
    for member in party(player)? {
        if let Some(at) = player.bridge.position(&member)?.filter(|_| !same(&member, who)) {
            stands.push((member, at));
        }
    }
    let mut taken: Vec<Pos> = stands.iter().map(|(_, at)| *at).collect();
    for (member, at) in stands.iter().filter(|(_, at)| flat_distance(*at, landing) <= IN_THE_WAY && (at[1] - landing[1]).abs() < 2.0) {
        let free = |p: &Pos| taken.iter().all(|t| flat_distance(*t, *p) > 1.0);
        if let Some(aside) = spots_aside(landing, gap.from).into_iter().filter_map(|p| ground_aside(player, *at, p)).find(free) {
            log_info!(LOG, "{member} steps aside from the landing for {who}");
            walk_to(player, member, aside, "bg3bot_aside")?;
            taken.push(aside);
        }
    }
    Ok(())
}

/// Where whoever else is about `who` stands, within `radius` metres of it: the summoned and the bystanders too, whom the party's list does not have. (The raven and the devourer shared the ledge
/// over the hag's chasm with three of the party, and Astarion was told of five spots there, one after the other, each refused, 2026-12-28.)
pub(crate) fn others_about(player: &Player, who: &str, radius: f64) -> Result<Vec<Pos>, BridgeError> {
    let around = player.bridge.characters_around(who, radius)?;
    let others: Vec<&str> = around.iter().map(String::as_str).filter(|other| !same(other, who)).collect();
    Ok(player.bridge.positions(&others)?.into_iter().flatten().collect())
}

/// The spots about `landing` for the host to step aside to, away from the `lip` it jumped from first: three metres and more off, for another to land there, and two where the ground is no wider.
fn spots_aside(landing: Pos, lip: Pos) -> Vec<Pos> {
    let away = (landing[2] - lip[2]).atan2(landing[0] - lip[0]);
    let turns = [0.0, 0.7, -0.7, 1.4, -1.4, 2.1, -2.1];
    [ROOM - 1.0, BESIDE, BESIDE - 1.0].iter().flat_map(|far| turns.iter().map(move |turn| [landing[0] + far * (away + turn).cos(), landing[1], landing[2] + far * (away + turn).sin()])).collect()
}

/// Has the host go back for `member` at once, whose jump over the gap was given up: called again and again, it stood where it was for nine seconds more first.
pub(crate) fn comes_no_more(player: &mut Player, member: &str) {
    if let Some(recall) = player.travel.recalls.get_mut(member) {
        recall.walked.1 = Instant::now().checked_sub(super::NO_NEARER * 2).unwrap_or(recall.walked.1);
    }
}

/// The farthest spot of `ahead` before it leaves [`ROOM`] about `landing`, when that is a step or more from `from`.
fn room_from(landing: Pos, from: Pos, ahead: &[Pos]) -> Option<Pos> {
    ahead.iter().take_while(|p| apart(**p, landing) <= ROOM).last().copied().filter(|p| flat_distance(*p, from) >= 1.0)
}

/// How near the host living enemies have it walk on only with the party close behind it, whatever it is on its way to, in metres; and how near the party is then. (Moonrise's door to the
/// roof lay a hundred metres past the towers' hall, so nothing had the party come together before the hall: the Dark Urge walked in seventeen metres ahead of the three, met thirteen
/// enemies alone, took 178 of the 290 points of harm done to the four and went down twice, 2026-12-24: "dark urge on low health fix it", the user.)
const WARY: (f64, f64) = (32.0, 7.0);
/// How often living enemies about the host are looked for, and whether anybody trails with some about (at four times the game's pace a walk covers four metres in such a while).
const WARY_LOOKS: (Duration, Duration) = (Duration::from_millis(900), Duration::from_millis(250));

/// Whether living enemies stand within [`WARY`] of `host`, looked for now and then. (Not those who lie knocked out: beaten and out cold, Auntie Ethel had the host wait half a minute for two
/// who stood across her chasm, "before the fight", and then leave her by the map, 2026-12-28.)
fn foes_near(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    if let Some((_, near)) = player.travel.foes_near.filter(|(at, _)| at.elapsed() < WARY_LOOKS.0) {
        return Ok(near);
    }
    let around = player.bridge.characters_around(host, WARY.0)?;
    let mut near = false;
    for foe in player.bridge.survey(host, &around)?.iter().filter(|c| c.enemy && !c.dead && c.hp > 0) {
        if !player.bridge.has_status(&foe.name, "KNOCKED_OUT")? {
            near = true;
            break;
        }
    }
    player.travel.foes_near = Some((Instant::now(), near));
    Ok(near)
}

/// How often the companions near the host are looked at to be chained to its group.
const CHAIN_EVERY: Duration = Duration::from_secs(2);
/// How often the party is looked at in a fight to be chained together.
const CHAIN_IN_FIGHTS: Duration = Duration::from_millis(500);
/// How soon the story looks again where it waits on something and nothing was ordered: a wait is over within a
/// moment of what it waits for, not at the next of the looks an order under way is given.
const LOOK_AGAIN: Duration = Duration::from_millis(800);

/// Notes that the story waits for the party and no order is under way: it looks again after [`LOOK_AGAIN`], not after
/// the time an order is given to be carried out (`orders::reorder`). The host used to stand three seconds more after every
/// such wait: at a door after the last of the party had come up to it, on the road after the one it waited for had
/// caught up, some sixty times in six hours' play (the user's rule, 2026-12-14: no standing of more than a second for
/// no reason). The waits that give the game its time (what was used to answer, a talk to begin, everybody to settle
/// on a platform) keep the looks they had.
pub(in crate::play::story) fn look_again(player: &mut Player) {
    player.story.last_order = Instant::now().checked_sub(crate::play::story::orders::reorder(player).saturating_sub(LOOK_AGAIN));
}
/// How far off a companion that has been called for how long is sent for by the map, in metres: it goes a long way round (Gale, a
/// gap of the sewers between him and the others, went a kilometre by the streets above, twice, the party standing four minutes
/// each time, 2026-12-16). One just through a door that leads elsewhere is as far on the map, and there in a moment.
const FAR_ROUND: (f64, Duration) = (150.0, Duration::from_secs(4));
/// How long the host goes back for a companion on foot before the party is gathered by the map's journey instead.
const FETCH_BY_MAP: Duration = Duration::from_secs(40);

/// Keeps the party chained together in a fight as well: whoever a jump or a door had unlinked before it began stood a portrait apart from the
/// others for the whole of it (the user, 2026-12-20: "combine party members during battle"). Every member alive that is not in the host's
/// group is attached to it at once (the engine links from near only, so one far off is linked once it has come up). Whoever is in the fight is,
/// whatever parted them before it: a long jump, after which nobody was linked for a minute, or an errand the host goes on alone or unseen (the user,
/// 2026-12-22: "when i say dont split party i meant dont unchain the party"). One still out of the fight follows its leader's jumps where it is
/// linked, so it is left out of the chain where it always was.
pub fn keep_chained_in_fights(player: &mut Player) -> Result<(), BridgeError> {
    if player.travel.chain_looked.is_some_and(|t| t.elapsed() < CHAIN_IN_FIGHTS) {
        return Ok(());
    }
    player.travel.chain_looked = Some(Instant::now());
    let loose = player.travel.solo || player.travel.falling.is_some_and(|t| t.elapsed() < FALLING_FOR) || player.story.current().is_some_and(|o| !o.unseen.is_empty() || o.apart);
    let Some(host) = crate::play::story::host(player)? else { return Ok(()) };
    let hosts_fight = player.bridge.is("IsInCombat", &host)?;
    // (A fight begun since the last look: its own tellings.)
    if !player.fighting_since.is_some_and(|since| player.travel.chained_told.is_some_and(|told| told >= since)) {
        player.travel.chained_in.clear();
        player.travel.chained_told = Some(Instant::now());
    }
    for member in party(player)? {
        if same(&member, &host) || linked(player, &member, &host)? || player.bridge.hitpoints(&member)?.is_none_or(|hp| hp <= 0) {
            continue;
        }
        // (Nor one on its way through a door by itself, for the moment it takes: the door would carry along all who are linked to it.)
        let fights = player.bridge.is("IsInCombat", &member)?;
        if chart::passing(player, &member)? || !chained_in_fight(hosts_fight && fights, loose) {
            continue;
        }
        player.bridge.call("AttachToPartyGroup", &[serde_json::json!(member), serde_json::json!(host)])?;
        // (Told once a fight: one too far off to be linked is asked for at every look.)
        if player.travel.chained_in.insert(member.clone()) {
            log_info!(LOG, "{member} is chained to the party in the fight");
        }
    }
    Ok(())
}

/// Whether a member found unlinked in a fight is chained to the host: one that is in the fight with it (`both_fight`) always, any other unless
/// something has the two apart for now (`loose`).
fn chained_in_fight(both_fight: bool, loose: bool) -> bool {
    both_fight || !loose
}

/// Keeps the party chained together (the user: all four, always; they follow the host by themselves then): every companion
/// within `STRAY` of the host that is not in its group is attached to it, now and then, out of fights. Where a long jump was made of late, one that stands on the host's own ground
/// already, at once; one still up on the ledge would jump after the host from where it stands, and is linked as it lands. (All three were left unlinked for a minute after each such
/// jump, a gap of three metres on the way to the forge too: "can dont split party up thanks", the user, 2026-12-25.)
pub fn keep_chained(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    // (Nor to a host that went over a gap by itself: linked, they go after it through what lies in it.)
    if super::leaps::over(player, host) {
        return Ok(());
    }
    let falling = player.travel.falling.is_some_and(|t| t.elapsed() < FALLING_FOR);
    if player.travel.chain_looked.is_some_and(|t| t.elapsed() < if falling { CHAIN_IN_FIGHTS } else { CHAIN_EVERY }) {
        return Ok(());
    }
    player.travel.chain_looked = Some(Instant::now());
    for member in party(player)? {
        if same(&member, host) || super::leaps::over(player, &member) || player.bridge.is("IsInCombat", &member)? || linked(player, &member, host)? {
            continue;
        }
        if falling && !landed(player, &member, host)? {
            continue;
        }
        if player.bridge.distance(&member, host)?.is_some_and(|d| d <= STRAY) && !chart::passing(player, &member)? && !chart::across_a_drop(player, &member, host)? {
            player.bridge.call("AttachToPartyGroup", &[serde_json::json!(member), serde_json::json!(host)])?;
            log_info!(LOG, "{member} is chained to the party again");
        }
    }
    Ok(())
}

/// Whether the host has landed from its long jump, and `member` is over the gap too: both nearer its landing than where it was made from, and on one ground. (Asked as the host was only
/// about to leap, all of them stood on one ground, and were linked again for the leap itself, 2026-12-25.)
fn landed(player: &mut Player, member: &str, host: &str) -> Result<bool, BridgeError> {
    let (Some(at), Some(here), Some([from, landing])) = (player.bridge.position(member)?, player.bridge.position(host)?, player.travel.chart.last_jump()) else { return Ok(false) };
    Ok(over_it(at, from, landing) && over_it(here, from, landing) && chart::one_ground(player, host, at, here)?)
}

/// Whether one at `at` is over the gap between `from` and `landing`: nearer its far side, the height counted.
fn over_it(at: Pos, from: Pos, landing: Pos) -> bool {
    super::distance3(at, landing) < super::distance3(at, from)
}

/// How near the end of an errand that only one may go on the host parts from the others, in metres, and how far from it they are together
/// again.
const PARTS_AT: (f64, f64) = (15.0, 30.0);

/// Looks whether the host goes on without the others now. They all go together, as the user wants them: only the last steps of an errand
/// for one (`alone`) are made alone, and one that carries on what such a one began (`unsaved`, or a `passage` back from it). (Parted in
/// the undercity for an errand a kilometre off, the four were in three places of the city within two minutes, 2026-12-16.)
pub(in crate::play::story) fn goes_alone(player: &mut Player, host: &str, o: &Objective, end: Option<&str>) -> Result<(), BridgeError> {
    let was = player.travel.solo;
    player.travel.solo = o.alone
        && (o.unsaved
            || o.passage
            || match end {
                // (What lies in a chest or a pack has no place of its own: the host, shut up in the djinni's lamp, called the others from two
                // kilometres off for half a minute, for the scroll in the chest before it, 2026-12-17.)
                Some(end) => player.bridge.distance(host, end)?.is_none_or(|d| d <= if was { PARTS_AT.1 } else { PARTS_AT.0 }),
                None => true,
            });
    Ok(())
}

/// Parts the host from the others, as a player parts a portrait from the others': the companions linked to the host's group
/// are unlinked from it, and stay where they stand while the host goes on alone, but they stay chained to one another (the
/// first leads, the rest follow it): two groups at most, never everybody alone. (The user asked so: all four apart is for a
/// puzzle or an event that needs it, and none of the walkthrough's does.)
pub fn part(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    let mut parted: Vec<String> = Vec::new();
    for member in party(player)? {
        if same(&member, host) {
            continue;
        }
        // (In the Soft-Step trial Shadowheart is split off from the party: the others go on as one group, and she is neither
        // called back nor waited for, whether or not she is still linked.)
        let stalker = if player.story.current().is_some_and(|o| o.name.contains("Soft-Step")) { Some(crate::play::story::stalker(player, host)?) } else { None };
        if stalker.as_ref().is_some_and(|w| !same(w, &member) && !same(&member, host)) {
            let now = Instant::now();
            let fresh = player.travel.recalls.get(&member).is_none_or(|r| r.left.is_none());
            player.travel.recalls.insert(member.clone(), Recall { called: now, since: now, walked: ([0.0; 3], now, 0.0), left: Some(now), fetched: None });
            if fresh {
                log_info!(LOG, "{member} is split off from the party for the Soft-Step trial: the others go on");
            }
            if linked(player, &member, host)? {
                player.bridge.call("DetachFromPartyGroup", &[serde_json::json!(member)])?;
            }
            continue;
        }
        if linked(player, &member, host)? {
            log_info!(LOG, "{member} is parted from the group: the host goes on alone");
            player.bridge.call("DetachFromPartyGroup", &[serde_json::json!(member)])?;
            parted.push(member);
        }
    }
    if let Some((first, rest)) = parted.split_first() {
        for member in rest {
            log_info!(LOG, "{member} stays chained to {first}: the others are two groups, not four");
            player.bridge.call("AttachToPartyGroup", &[serde_json::json!(member), serde_json::json!(first)])?;
        }
    }
    Ok(())
}

/// Sends a companion called back for a while now and still far off (see [`FAR_ROUND`]) to the waypoint nearest the host, by the map and
/// by itself: who was sent, if any. (Linked to the host from afar by nobody, it stays where it is when the host travels: the host went
/// from one waypoint to the next for Gale, and then the whole way back on foot, 2026-12-16.)
fn sent_round(player: &mut Player, host: &str) -> Result<Option<String>, BridgeError> {
    let Some(here) = player.bridge.position(host)? else { return Ok(None) };
    // (Looked at as it is called, not at every look between: the way of a level's length is searched for it.)
    let due = |r: &Recall| r.left.is_none() && r.since.elapsed() > FAR_ROUND.1 && (r.called.elapsed() < LOOK_AGAIN / 4 || r.fetched.is_some());
    let called: Vec<String> = player.travel.recalls.iter().filter(|(_, r)| due(r)).map(|(who, _)| who.clone()).collect();
    for who in called {
        let Some(at) = player.bridge.position(&who)?.filter(|at| flat_distance(*at, here) > FAR_ROUND.0) else { continue };
        let Some((place, _, then)) = waypoint::shortest_from(player, host, &[here])? else { continue };
        // (What it walks itself: a door on its way that sets it down by the host is no walk of a kilometre to be spared.)
        let now = chart::walked_length(player, &who, at, here)?;
        let there = player.story.waypoints.places.get(&place).is_some_and(|set_down| flat_distance(*set_down, at) < FAR_ROUND.0 / 2.0);
        if there || now.is_some_and(|now| !waypoint::worth_it(player, now, then)) || !waypoint::send(player, &who, &place)? {
            continue;
        }
        log_info!(LOG, "{who} has {} to walk to the party: it travels to {place} by the map, {then:.0} m from here", now.map_or("no way".to_string(), |now| format!("{now:.0} m")));
        player.travel.recalls.remove(&who);
        player.travel.fetch = None;
        return Ok(Some(who));
    }
    Ok(None)
}

/// How long a going back for a companion is remembered, and how far from where it stood then it stands at the same place yet, in metres.
const WENT_BACK: (Duration, f64) = (Duration::from_secs(4 * 60), 40.0);

/// One going back for a companion: who it was, where it stood, when, and the side step the party was at.
pub(super) type Fetched = (String, Pos, Instant, Option<&'static str>);

/// How many times the host goes back for the same companion at the same side step before that is left. (The sword in its stone drew Lae'zel off and the party after her five times in two
/// minutes, 2026-12-28: whatever the cause, a step that does so is not worth it.)
const TORN_APART: usize = 3;

/// Whether `who` has been gone back for [`TORN_APART`] times in the step called `name`, as `fetched` tells.
fn torn_apart(fetched: &[Fetched], who: &str, name: &str) -> bool {
    fetched.iter().filter(|(of, _, _, at)| same(of, who) && *at == Some(name)).count() >= TORN_APART
}

/// Has the host go back for `fetch`, if for anybody, and notes it where it has only now set out.
pub(super) fn goes_back(player: &mut Player, fetch: Option<String>) -> Result<(), BridgeError> {
    if let Some(who) = fetch.as_ref().filter(|_| fetch != player.travel.fetch) {
        log_info!(LOG, "{who} does not come when called: the host goes back for it");
        player.travel.gone_back.retain(|(_, _, at, _)| at.elapsed() < WENT_BACK.0);
        let step = player.story.current().filter(|o| o.optional).map(|o| o.name);
        if let Some(at) = player.bridge.position(who)? {
            player.travel.gone_back.push((who.clone(), at, Instant::now(), step));
        }
        if let Some(name) = step.filter(|name| torn_apart(&player.travel.gone_back, who, name)) {
            log_info!(LOG, "{name}: {who} was gone back for {TORN_APART} times over it: the step is left, whatever draws the party apart there");
            player.travel.gone_back.clear();
            player.story.give_up(name);
        }
    }
    player.travel.fetch = fetch;
    Ok(())
}

/// Whether the host has set out for `who` before of late, who stands there yet. (Astarion could not jump off a ridge of the Elfsong's
/// roofs: up and down it they went when called, which passed for coming, the host turned back for the tenth time in two minutes, and
/// the clock for the journey by the map began anew each time, 2026-12-17.)
fn back_again(player: &Player, who: &str) -> Result<bool, BridgeError> {
    let Some(at) = player.bridge.position(who)? else { return Ok(false) };
    let there = |(of, stood, when, _): &&Fetched| same(of, who) && when.elapsed() < WENT_BACK.0 && flat_distance(*stood, at) < WENT_BACK.1;
    Ok(player.travel.gone_back.iter().filter(there).count() > 1)
}

/// How long one whom no walk of the host's leads back to is given to come over by a way of its own, and how long that it was given is remembered.
const COMES_OVER: (Duration, Duration) = (Duration::from_secs(60), Duration::from_secs(300));

/// How long one with no way of its own to the host is not asked again.
const ASKED_AGAIN: Duration = Duration::from_secs(4);

/// Has `stray`, whom no walk of the host's leads back to, come over to the host by the map's way of its own where it has one, a hop at a time:
/// whether it is on that way. (Astarion stood by the portal out of the colony under Moonrise, five metres from it, the host through it and no way
/// back: he was sent by the map from where the game allows no travel, the camp was gone to without him, a night asked for that could not begin
/// and a journey that the game refused, 2026-12-20: "party are separated fix it", "fix the stranded member code".)
fn comes_over(player: &mut Player, stray: &str, host: &str) -> Result<bool, BridgeError> {
    let now = Instant::now();
    let was = player.travel.coming.clone().filter(|(who, since, ..)| who == stray && since.elapsed() < COMES_OVER.1);
    if let Some((_, since, told, on_it)) = was {
        // (No way of its own either, or its time is up: another way to be together is looked for, and this one not searched for at every look.)
        // (But looked for again in a few seconds: one jump down over a chasm waits for the one before it. Asked in that pause, once, Shadowheart and Karlach had no way for five minutes, and the
        // host stood two rocks below them in the Shadowfell, 2026-12-31.)
        if !on_it && told.elapsed() < ASKED_AGAIN || since.elapsed() > COMES_OVER.0 {
            return Ok(false);
        }
        if told.elapsed() < RECALL_LEAST {
            return Ok(true);
        }
    }
    let on_it = join(player, stray, host)?;
    if on_it && was.as_ref().is_none_or(|(.., on_it)| !on_it) {
        log_info!(LOG, "no walk leads back to {stray}, but one leads it to the host: it comes over by itself");
    }
    player.travel.coming = Some((stray.to_string(), was.map_or(now, |(_, since, ..)| since), now, on_it));
    Ok(on_it)
}

/// How far from the host one is who has stayed behind on the far side of a passage, at the least, in metres.
pub(super) const PASSAGE_OFF: f64 = 150.0;
/// How long one called back has been called before it is seen whether a way joins it and the host at all.
const CALLED_FOR: Duration = Duration::from_secs(3);
/// How long the host waits for one no way joins it to, with no journey by the map to be had, before it goes on.
const WALLED_PATIENCE: Duration = Duration::from_secs(8);
/// How long it waits for anybody in the burning inn. (Half a minute in its burning hall for one, 2026-12-26.)
const IN_THE_FIRE: Duration = Duration::from_secs(5);

/// The companion called back whom no way leads to the host, nor the host to them, if there is one: neither calling nor going back
/// brings the two together. (Shadowheart stood in a pocket of the foundry's wrecked yard, and the party a minute and a half before it,
/// called and gone back for by turns, 2026-12-17.)
fn walled_off(player: &mut Player, host: &str) -> Result<Option<String>, BridgeError> {
    let Some(here) = player.bridge.position(host)? else { return Ok(None) };
    // (Looked at as it is called, as in [`sent_round`].)
    let due = |r: &Recall| r.left.is_none() && r.since.elapsed() > CALLED_FOR && (r.called.elapsed() < LOOK_AGAIN / 4 || r.fetched.is_some());
    let called: Vec<String> = player.travel.recalls.iter().filter(|(_, r)| due(r)).map(|(who, _)| who.clone()).collect();
    for who in called {
        let Some(at) = player.bridge.position(&who)? else { continue };
        // (Gas and mines wall nobody off: they are walked past, for want of another way.)
        if flat_distance(at, here) > BESIDE && !chart::gets_there(player, &who, at, here)? && !chart::gets_there(player, host, here, at)? {
            return Ok(Some(who));
        }
    }
    Ok(None)
}

/// How far behind the host one of the party is that a trap may hold back, and how near that trap it stands then, in metres.
const HELD_BY_ONE: (f64, f64) = (8.0, 9.0);

/// Whether one of the party stands behind, before a trap the party has spotted.
fn held_by_a_trap(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    loot::traps::look(player)?;
    let Some(here) = player.bridge.position(host)? else { return Ok(false) };
    let about = loot::traps::waited_at(player.story.lead);
    let traps: Vec<Pos> = player.story.loot.traps.to_be_disarmed().map(|(at, _)| at).filter(|at| flat_distance(*at, here) <= about).collect();
    if traps.is_empty() {
        return Ok(false);
    }
    for member in strays(player, host, HELD_BY_ONE.0, true)? {
        if player.bridge.position(&member)?.is_some_and(|at| traps.iter().any(|trap| flat_distance(*trap, at) <= HELD_BY_ONE.1)) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether whom the step `o` is to fight stands alive within [`WARY`] of `host`, an enemy yet or not. (Kressa of the colony's barracks speaks first, and is nobody's enemy till then: the host ran
/// on while Shadowheart still laid a ward on Lae'zel, and began her fight nineteen metres ahead of them, 2026-12-31. Nor is Viconia, who is walked up to and has her say first: the others stood twenty
/// metres behind on the gallery, her twenty between them and the host, as the first round began, twice the same day.)
fn prey_near(player: &Player, host: &str, o: &Objective) -> Result<bool, BridgeError> {
    let leader = if o.rested { super::super::target(&o.goal) } else { None };
    let Some(prey) = (if let Goal::Attack(prey) = o.goal { Some(prey) } else { leader }) else { return Ok(false) };
    if player.state.in_combat() || player.state.in_dialog() || player.bridge.distance(host, prey)?.is_none_or(|d| d > WARY.0) {
        return Ok(false);
    }
    Ok(!player.bridge.is("IsDead", prey)?)
}

/// Whether all the others have gone through the passage the step `o` leads by, and the host alone stands before it still: it goes after them. (The portal to the House of Hope took three
/// of the four, and the host called them out of the Hells again for a minute, 2026-12-28.)
pub(in crate::play::story) fn gone_ahead(player: &mut Player, host: &str, o: &Objective) -> Result<bool, BridgeError> {
    let Goal::Use(passage) = o.goal else { return Ok(false) };
    if !o.passage || player.travel.solo || player.bridge.distance(host, passage)?.is_none_or(|d| d > PASSAGE_OFF / 10.0) {
        return Ok(false);
    }
    let others = super::super::party(player)?.len().saturating_sub(1);
    Ok(others > 0 && strays(player, host, PASSAGE_OFF, true)?.len() == others)
}

/// Keeps the party together: where one lags or has been left behind the host waits for it, calls it or goes back for
/// it ([`regroup`]); None when everybody is with it.
pub(in crate::play::story) fn gather(player: &mut Player, host: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    // (In camp everybody stands where they like: nobody is called. Nor does a host that must not be seen stand and
    // wait for one who was: it goes on.)
    // (Nor under blows that strike again and again where it stands: out of them first.)
    if player.travel.solo || !o.unseen.is_empty() || player.state.in_camp(host) || player.story.ground.pelted() {
        return Ok(None);
    }
    chart::look_for_the_landing(player, host, o.name)?;
    // (Gone on without somebody, the host waits for nobody for a while; but it walks into no fight so: three minutes were left of it when it came to Auntie Ethel, two of the party in the
    // tunnel sixty metres behind, 2026-12-29.)
    if player.story.gather_held.is_some_and(|t| t.elapsed() < GATHER_HOLD) {
        let wary = !player.state.in_combat() && !player.state.in_dialog() && foes_near(player, host)?;
        return if wary { super::cut_off::muster_within(player, host, o.name, WARY.1) } else { Ok(None) };
    }
    // (Nor before a journey by the map that ends with everybody by its waypoint: it sets them down together itself. With Lae'zel over the lava at the Ancient Forge the others went by the map to
    // Grymforge first, to be gathered, and from there to her, 2026-12-25.)
    if matches!((o.goal, o.done), (Goal::Travel(_), Done::Either(&Done::AllNear(..), _))) || gone_ahead(player, host, o)? {
        return Ok(None);
    }
    // (Nor on a ladder, nor at the end of one just climbed: those who follow take it after the host once it walks on. By the forge its own step calls them.)
    if super::ladder::in_the_way(player, host)? || crate::play::story::gear::forge::sees_to(player, host, o)? {
        return Ok(None);
    }
    // (Those yet to come over a gap are seen to while the host walks on.)
    if yet_to_cross(player, host)? && walks_on(player, host)? {
        regroup(player, host)?;
        return Ok(None);
    }
    // (A trap the party has spotted holds back those who follow: they walk through none they have seen. The host, across it
    // by its own order, waited four minutes for three who stood beyond the morgue's gas vent, five metres from it: a trap
    // near by is made safe first, as a player does who sees the others stop at it.)
    // (Only where one of them does stand before it: over the ladder with everybody by it, the host climbed back up for a wire eighteen metres off that held nobody, and down again, 2026-12-31.)
    if !player.state.in_combat() && !player.state.in_dialog() && held_by_a_trap(player, host)? {
        if let Some(step) = loot::traps::disarm(player, host, loot::traps::waited_at(player.story.lead))? {
            return Ok(Some(step));
        }
    }
    if let Some(step) = crate::play::story::upkeep::day::readying(player, host, o)? {
        return Ok(Some(step));
    }
    if foes_near(player, host)? || prey_near(player, host, o)? {
        if let Some(step) = super::cut_off::muster_within(player, host, o.name, WARY.1)? {
            return Ok(Some(step));
        }
    }
    if !regroup(player, host)? {
        player.story.gather_since = None;
        return Ok(None);
    }
    // (Never for long in a burning house: whoever is behind comes after.)
    if player.story.holding_inn.0 && player.story.gather_since.get_or_insert_with(Instant::now).elapsed() > IN_THE_FIRE {
        log_info!(LOG, "the house burns: the party goes on, and whoever is behind comes after");
        (player.story.gather_since, player.story.gather_held, player.travel.fetch) = (None, Some(Instant::now()), None);
        return Ok(None);
    }
    // (The host stands and waits: looked at again in a moment, to walk on as soon as the party is together.)
    look_again(player);
    if steps_aside(player, host)? {
        return Ok(Some(Step::Acted("making room at the landing".into())));
    }
    // (One left on the far side of a passage the others went through comes after them by it, before any journey is thought of.)
    for far in strays(player, host, PASSAGE_OFF, false)? {
        if comes_over(player, &far, host)? {
            return Ok(Some(Step::Acted(format!("{far} comes after the party"))));
        }
    }
    if let Some(far) = sent_round(player, host)? {
        return Ok(Some(Step::Acted(format!("{far} travels to the party by the map"))));
    }
    if let Some(apart) = walled_off(player, host)? {
        if waypoint::start(player, GATHERING) {
            log_info!(LOG, "no way joins {apart} and the host: by the map to a waypoint, where the party is set down together");
            return Ok(Some(Step::Acted("fast travel to gather the party".into())));
        }
        // (No travel to be had either, a land whose waypoints are not found yet: the host goes on, and does not go back for one no walk leads to for
        // the best part of a minute, as it did on the Ruined Battlefield, where the party stood so, 2026-12-19: "now they doing nothing".)
        let since = *player.story.gather_since.get_or_insert_with(Instant::now);
        if since.elapsed() > WALLED_PATIENCE {
            log_info!(LOG, "no way joins {apart} and the host, and no travel is to be had: the party goes on for a while without waiting");
            player.story.gather_since = None;
            player.story.gather_held = Some(Instant::now());
            return Ok(None);
        }
    }
    if let Some(stray) = player.travel.fetch.clone() {
        // (One who stands beside the host has come: neither gone back for nor waited for.)
        if player.bridge.distance(host, &stray)?.is_some_and(|d| d <= BESIDE) {
            player.travel.fetch = None;
            player.travel.across = None;
            player.travel.recalls.remove(&stray);
            player.story.gather_since = None;
            return Ok(None);
        }
        // (The party stays together: the host walks back to whoever did not come. Where no walk leads back to it (it
        // stayed below when a platform left), the party travels by the map to a waypoint of the region: a journey
        // takes everybody of the host's group along, from wherever each stands, and sets them down together. A way
        // to camp and back does not: each comes back to where it stood.)
        // (Gone back for a good while and the companion still stands where it did: the journey by the map sets the whole party down
        // together, each from wherever it stands. One on a ledge the host's jumps did not land on was gone back for five minutes, jump
        // after jump, with the lever the party came for in sight.)
        let long = player.travel.recalls.get(&stray).and_then(|r| r.fetched).is_some_and(|t| t.elapsed() > FETCH_BY_MAP) || back_again(player, &stray)?;
        // (As near as the map leads already, a ledge below it: it comes over itself, or all are brought together by the map, at once. Astarion walked on the spot for forty seconds, four metres
        // under Wyll, before that was thought of, 2026-12-30.)
        let at_the_end = player.bridge.position(host)?.is_some_and(|here| player.travel.chart.at_its_end(&stray, here));
        if at_the_end && comes_over(player, &stray, host)? {
            return Ok(Some(Step::Acted(format!("{stray} comes over to the host"))));
        }
        if (long || at_the_end) && waypoint::start(player, GATHERING) {
            player.travel.gone_back.clear();
            log_info!(LOG, "{stray} is not come at by going back for it: by the map to a waypoint, where the party is set down together");
            return Ok(Some(Step::Acted("fast travel to gather the party".into())));
        }
        if hop(player, host, &stray, "going back for a companion")? {
            return Ok(Some(Step::Acted("going back for a companion".into())));
        }
        // (No way back to it, but one for it to the host, down a ledge or through a door that leads one way: it comes over itself, and no journey by
        // the map is begun meanwhile.)
        if comes_over(player, &stray, host)? {
            return Ok(Some(Step::Acted(format!("{stray} comes over to the host"))));
        }
        if waypoint::start(player, GATHERING) {
            log_info!(LOG, "no walk leads back to {stray}: by the map to a waypoint, where the party is set down together");
            return Ok(Some(Step::Acted("fast travel to gather the party".into())));
        }
        // (Nor does the wait go on for ever where there is neither: the host goes on for a while without it, as below.)
        let since = *player.story.gather_since.get_or_insert_with(Instant::now);
        if since.elapsed() > NO_WAY_PATIENCE {
            log_info!(LOG, "no walk leads back to {stray}, and no travel is to be had: the party goes on for a while without waiting");
            player.story.gather_since = None;
            player.story.gather_held = Some(Instant::now());
            return Ok(None);
        }
        return Ok(Some(Step::Waited(format!("no walk leads back to {stray}, and no travel is to be had yet"))));
    }
    // (A host that has waited this long for companions who do not come nearer, nor can be gone back for, goes on: a wait
    // that does not end is a party that stands still for ever.)
    let since = *player.story.gather_since.get_or_insert_with(Instant::now);
    if since.elapsed() > GATHER_PATIENCE {
        log_info!(LOG, "the party has waited {} s to be together: it goes on for a while without waiting", since.elapsed().as_secs());
        player.story.gather_since = None;
        player.story.gather_held = Some(Instant::now());
        return Ok(None);
    }
    if player.story.last_gathering.is_none_or(|t| t.elapsed() >= Duration::from_secs(20)) {
        player.story.last_gathering = Some(Instant::now());
        log_info!(LOG, "the party waits to be together (in camp: {}, in a fight: {}, in a dialog: {})", player.state.in_camp(host), player.state.in_combat(), player.state.in_dialog());
    }
    Ok(Some(Step::Acted("the party waits to be together".into())))
}

/// Whether one called back, `d` metres from the host and standing at `stands`, is coming: it has walked some way, or is nearer than
/// before. (Nearer not where the host itself goes back for it: its own first steps counted as the companion's coming, so the going back
/// was broken off, the host walked on, and back again a few seconds later, between two roofs for minutes, 2026-12-16.)
pub(super) fn comes(recall: &Recall, stands: Pos, d: f64) -> bool {
    super::distance3(stands, recall.walked.0) > super::WALKED_OFF || recall.fetched.is_none() && d < recall.walked.2 - super::NEARER_BY
}

/// Whether a member of the party out of a fight trails behind the walking host (asked every so often).
pub fn trailing(player: &mut Player, host: &str) -> Result<bool, BridgeError> {
    if yet_to_cross(player, host)? {
        return Ok(true);
    }
    // (Closer together, and looked at more often, with enemies about.)
    let wary = !player.travel.solo && !player.state.in_camp(host) && foes_near(player, host)?;
    let (near, every) = if wary { (WARY.1, WARY_LOOKS.1) } else { (TRAILING, TRAIL_LOOK) };
    if let Some((_, behind)) = player.travel.trail.filter(|(at, _)| at.elapsed() < every) {
        return Ok(behind);
    }
    let behind = !strays(player, host, near, false)?.is_empty();
    player.travel.trail = Some((Instant::now(), behind));
    Ok(behind)
}

/// Whether the party is together: nobody of it farther from the host than a companion strays before it is called
/// back (those in a fight are where the fight is). The party travels by the map, and goes through a door that
/// leads elsewhere, only together (one left behind for a while counts too: one was left in the Shadowfell so).
pub fn together(player: &mut Player, host: &str) -> bool {
    strays(player, host, STRAY, true).map_or(true, |s| s.is_empty())
}

/// Brings `who` (a party member out of a fight) a hop nearer `ally` (one in it).
pub fn join(player: &mut Player, who: &str, ally: &str) -> Result<bool, BridgeError> {
    let Some(at) = player.bridge.position(ally)? else { return Ok(false) };
    // By the map's way where the level has one (round the walls, over the gaps the ally jumped), else straight on.
    match chart::lead(player, who, at)? {
        Some(led) => Ok(led),
        None => step_towards(player, who, at),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_is_over_a_gap_once_it_is_nearer_the_far_side() {
        // (The drops of the Arcane Tower, 2026-12-25: a metre and a half across, three down.)
        let (from, landing) = ([-34.25, 24.9, -302.2], [-34.25, 21.6, -303.75]);
        assert!(!over_it([-33.5, 24.9, -301.0], from, landing) && !over_it(from, from, landing));
        assert!(over_it([-34.0, 21.6, -304.5], from, landing));
    }

    #[test]
    fn a_step_one_companion_is_gone_back_for_three_times_over_is_left() {
        let back = |who: &str, step| (who.to_string(), [0.0; 3], Instant::now(), step);
        let fetched = [back("Laezel", Some("sword")), back("Laezel", Some("sword")), back("Gale", Some("sword")), back("Laezel", None)];
        assert!(!torn_apart(&fetched, "Laezel", "sword"));
        assert!(torn_apart(&[&fetched[..], &[back("Laezel", Some("sword"))]].concat(), "Laezel", "sword"));
    }

    #[test]
    fn a_hop_walked_to_its_end_is_followed_by_the_next_at_once() {
        let (called, ms) = (Instant::now(), Duration::from_millis);
        let mut recall = Recall { called, since: called, walked: ([0.0; 3], called - ms(500), 20.0), left: None, fetched: None };
        let there = called + ms(300);
        assert_eq!(next_call(&recall, Some(&there), false, 2.0), ms(1500), "it came no nearer: an order that was cut off");
        recall.walked.1 = called + ms(200);
        assert_eq!(next_call(&recall, Some(&there), false, 2.0), super::super::AT_THE_GAP);
        assert_eq!(next_call(&recall, Some(&(called - ms(100))), false, 2.0), ms(1500), "still on its way");
        assert_eq!(next_call(&recall, None, true, 2.0), super::super::AT_THE_GAP);
    }

    #[test]
    fn the_host_s_own_steps_back_are_not_the_companion_s_coming() {
        let now = Instant::now();
        let ledge = [79.8, 47.8, 3.2];
        let mut recall = Recall { called: now, since: now, walked: (ledge, now, 18.0), left: None, fetched: None };
        assert!(comes(&recall, ledge, 9.0), "nearer, the host standing: it comes");
        recall.fetched = Some(now);
        assert!(!comes(&recall, ledge, 9.0), "nearer by the host's own walk");
        assert!(comes(&recall, [70.0, 46.0, 3.2], 9.0), "it has walked off itself");
    }

    #[test]
    fn whoever_is_in_the_fight_is_chained_whatever_parted_them() {
        assert!(chained_in_fight(true, true), "a long jump just before it, or an errand for one");
        assert!(chained_in_fight(true, false) && chained_in_fight(false, false));
        assert!(!chained_in_fight(false, true), "one still up on the ledge would jump after its leader");
    }

    #[test]
    fn a_gap_is_behind_nobody_who_has_gone_far_from_it() {
        // (A gap by the docks, then the hatch into the cellars by the submersible.)
        let gap = Across { from: [-161.5, 4.0, -142.0], landing: [-160.25, 2.55, -143.25], since: Instant::now(), cleared: false };
        assert!(gap.beyond([-163.0, 4.0, -140.0]), "on the near side");
        assert!(!gap.beyond([-158.0, 2.5, -146.0]), "over it");
        assert!(!gap.beyond([-1077.2, -0.9, 343.8]), "in the cellar, a kilometre off");
        // (A hop down the rubble of the sewers.)
        let hop = Across { from: [-186.75, 11.1, 862.75], landing: [-186.75, 11.6, 864.25], since: Instant::now(), cleared: false };
        assert!(!hop.beyond([-186.2, 10.5, 862.8]), "a step over leaves nobody behind");
    }

    #[test]
    fn the_host_steps_on_from_a_landing_but_not_out_of_sight_of_it() {
        // (The ledge under Wyrm's Crossing, 2026-12-15: a ladder five metres on.)
        let landing = [28.25, 28.9, 51.25];
        let ahead: Vec<Pos> = (0..12).map(|k| [28.25, 28.9, 51.75 + f64::from(k) * 0.5]).collect();
        assert_eq!(room_from(landing, landing, &ahead), Some([28.25, 28.9, 56.25]));
        assert_eq!(room_from(landing, landing, &[]), None, "a ladder or a jump comes next: it stays where it is");
        assert_eq!(room_from(landing, [28.25, 28.9, 56.0], &ahead), None, "there already");
    }
}
