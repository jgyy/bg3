//! Party members moved at once: the engine, told to walk somebody where it has no way to (a door the map does not show, a
//! locked one, a barrier of the story's), puts the walker on the far side as if it had walked there, which no player can. The
//! host's own walk is judged as it goes ([`super::walking`]); here every member of the party is looked at, now and then, for a
//! move too long for a run in the time between two looks. Where one is found, it is told (with the doors that stand about the
//! line it moved along, open and locked), and the stretch is kept as one the engine walks nobody through: no walk is ordered
//! across it again ([`super::super::chart::barred`]).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::super::chart;
use super::{Recall, Walk, LEFT_BEHIND};
use serde_json::json;

use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::Player;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.travel");

/// How often the party is looked at.
const EVERY: Duration = Duration::from_millis(500);
/// The least a move is, in metres, to be judged.
const LEAST: f64 = 8.0;
/// The most a move is, in metres, to be a walk by the party's own order, whose hops are 20 m at most (past it, a journey
/// by the map, a camp or a scene: kept as walls, such moves cut lines of a hundred metres and more off the map).
pub(crate) const MOST: f64 = 40.0;
/// The longest time between two looks over which a move is still judged (over a longer one the party was loading, in a
/// scene or on its way by the map).
const LOOK_GAP: f64 = 3.0;
/// How fast a character may run, in metres a second at the game's normal clock (sprinting).
const RUN: f64 = 6.5;
/// How far from the line a move went along a door counts as standing about it, in metres.
const ABOUT: f64 = 4.0;

/// Unlinks every member of the party from every other, as before a long way down or over deep water: a linked member
/// follows the leader's jump from wherever it stands, and one chained to another linked again comes along with it. (Not those in a fight with the
/// host: there each moves in its own turn and nobody follows, and the user wants the party chained in battle, 2026-12-22.)
pub(crate) fn scatter(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    let hosts_fight = player.bridge.is("IsInCombat", host)?;
    for member in crate::play::story::party(player)? {
        if !same(&member, host) && !(hosts_fight && player.bridge.is("IsInCombat", &member)?) {
            player.bridge.call("DetachFromPartyGroup", &[json!(member)])?;
        }
    }
    Ok(())
}

/// Leaves `who` where it stands for a while, neither called back nor gone back for: one that cannot make a jump the
/// others made (calling it across, the engine would move it at once).
pub(crate) fn leave_behind(player: &mut Player, who: &str) {
    let now = Instant::now();
    let recall = Recall { called: now, since: now, walked: ([0.0; 3], now, 0.0), left: Some(now + LEFT_BEHIND * 5), fetched: None };
    player.travel.recalls.insert(who.to_string(), recall);
}

/// How long one sent over a gap by itself is let be there.
const OVER_FOR: Duration = Duration::from_secs(90);

/// Has `who` go over a gap by itself: unlinked from the others, and neither linked again nor called back until it [`came_back`] (linked, it
/// follows the leader back over what it has just jumped).
pub(crate) fn sent_over(player: &mut Player, who: &str) -> Result<(), BridgeError> {
    player.bridge.call("DetachFromPartyGroup", &[json!(who)])?;
    leave_behind(player, who);
    player.travel.seen.over.retain(|(of, _)| !same(of, who));
    player.travel.seen.over.push((who.to_string(), Instant::now()));
    Ok(())
}

/// Whether `who` is over a gap by itself now.
pub(crate) fn over(player: &Player, who: &str) -> bool {
    player.travel.seen.over.iter().any(|(of, since)| same(of, who) && since.elapsed() < OVER_FOR)
}

/// Whoever was sent over a gap by itself is one of the party again: linked and called as the others are.
pub(crate) fn came_back(player: &mut Player) {
    for (who, _) in std::mem::take(&mut player.travel.seen.over) {
        player.travel.recalls.remove(&who);
    }
}

/// How near another of the party (along the ground, and in height) one who was sent over a gap by itself is back by them, in metres.
const BACK_BY: (f64, f64) = (8.0, 3.0);

/// Whether one who stands at `at` is back by one of the `others`.
fn back_by(at: Pos, others: &[Pos]) -> bool {
    others.iter().any(|other| flat_distance(at, *other) <= BACK_BY.0 && (at[1] - other[1]).abs() <= BACK_BY.1)
}

/// Links whoever was sent over a gap by itself to the party again once they are back by the others and what they went over for is done. (Lae'zel came out of the bibberbang field past the
/// three who had waited, went on alone to the scholar Blurg, and was sent back for them over a hundred metres when the time for it was out, 2026-12-27.)
fn rejoined(player: &mut Player) -> Result<(), BridgeError> {
    use crate::play::story::walkthrough::Goal;
    let over: Vec<String> = player.travel.seen.over.iter().map(|(who, _)| who.clone()).collect();
    if over.is_empty() || player.story.current().is_none_or(|o| o.alone || matches!(o.goal, Goal::Vanish(_) | Goal::Throw(..) | Goal::Forge)) {
        return Ok(());
    }
    let (away, stayed): (Vec<String>, Vec<String>) = crate::play::story::party(player)?.into_iter().partition(|member| over.iter().any(|who| same(who, member)));
    let mut others = Vec::new();
    for member in &stayed {
        others.extend(player.bridge.position(member)?);
    }
    for member in &away {
        if player.bridge.position(member)?.is_some_and(|at| back_by(at, &others)) {
            log_info!(LOG, "{member} is back by the others: they go on together");
            came_back(player);
            return Ok(());
        }
    }
    // (And one who is not, once the party has something else in hand, is called as anybody else who fell behind: Baelen had his pack and the party went on 200 m to the Arcane Tower, Lae'zel left
    // in the field where it had lain for the two and a half minutes nobody asked after her: "characters not following each other fix it", the user, 2026-12-29.)
    if player.travel.seen.over.iter().all(|(_, since)| since.elapsed() > SET_DOWN) && !player.state.in_combat() {
        log_info!(LOG, "what {} went over the gap for is done: called back to the party", away.join(" and "));
        came_back(player);
    }
    Ok(())
}

/// How long one is over a gap at least before it is called back for what comes next: the others may be on their way to it by the map.
const SET_DOWN: Duration = Duration::from_secs(8);

/// What the watch remembers: where each member was last seen, and when.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    /// each member's spot at the last look, and the time of it
    last: BTreeMap<String, (Pos, Instant)>,
    /// when the party was last looked at
    looked: Option<Instant>,
    /// those sent over a gap, or to a post, by themselves, and when (see [`sent_over`])
    over: Vec<(String, Instant)>,
    /// the moves at once seen at the last look, not yet known to be the engine's own doing: who, from where, to where, and when
    leapt: Vec<(String, Pos, Pos, Instant)>,
}

/// How long before a move at once was seen the game may have told of a teleport that it was.
const TOLD: Duration = Duration::from_secs(2);

/// How far apart in height the two ends of a move are, in metres, for it to be one between two floors: what stands between them on the map is no wall.
const FLOORS: f64 = 5.0;
/// How long after a talk a move at once is a scene's own: it sets the party down where it begins and where it ends.
const SCENE: Duration = Duration::from_secs(4);

/// Whether the line of a move at once may stand for a wall: no journey, no scene, and not from one floor to another. (The scene on Moonrise's roof set the
/// host down seventeen metres on and seven up: the line of it shut the stairs to the roof, and with them the only way down after Ketheric, 2026-12-24.)
pub(crate) fn may_be_a_wall(line: &crate::map::barrier::Line) -> bool {
    let climb = (line[0][1] - line[1][1]).abs();
    climb < FLOORS && flat_distance(line[0], line[1]).hypot(climb) <= MOST
}

/// Forgets the walls learnt within `about` metres of `here`: whether there were any. (A party no way leads out from may be shut in by nothing else.)
pub(super) fn doubt_walls(player: &mut Player, here: Pos, about: f64) -> bool {
    let known = player.travel.walls.len();
    player.travel.walls.retain(|w| flat_distance(w[0], here).min(flat_distance(w[1], here)) > about);
    let doubted = known - player.travel.walls.len();
    if doubted > 0 {
        log_info!(LOG, "no way leads on: {doubted} walls learnt within {about:.0} m are forgotten");
        player.travel.chart.forget_way();
    }
    doubted > 0
}

/// Notes as walls the lines of the moves at once seen at the last look, so that no walk is ordered across them again, by the host or by those it leads:
/// but for those the game has told of as a teleport of the story's own. (The Faith-Leap trial throws who touches its floor back along the path: the
/// line of it was taken for a wall, right across the path's last metres, and no way led to the gem any more, 2026-12-23.)
fn note_walls(player: &mut Player) {
    let leapt = std::mem::take(&mut player.travel.seen.leapt);
    let moves: Vec<(Pos, Pos)> = leapt.iter().map(|(_, from, at, _)| (*from, *at)).collect();
    for (nth, (member, from, at, seen)) in leapt.into_iter().enumerate() {
        if moved_as_one(&moves, nth) {
            log_info!(LOG, "{member} was set down there with another, the same way and as far: no wall is taken to stand between");
            continue;
        }
        if player.state.moved_at.get(guid(&member)).is_some_and(|told| *told + TOLD >= seen) {
            log_info!(LOG, "{member} was set down there by the story: no wall is taken to stand between");
            continue;
        }
        if !may_be_a_wall(&[from, at]) || player.state.in_dialog() || player.story.dialog_seen.is_some_and(|t| t + SCENE >= seen) {
            log_info!(LOG, "{member} was set down there by a scene or on another floor: no wall is taken to stand between");
            continue;
        }
        if !player.travel.walls.iter().any(|w| flat_distance(w[0], from) < 2.0 && flat_distance(w[1], at) < 2.0) {
            player.travel.walls.push([from, at]);
            player.travel.chart.forget_way();
        }
    }
}

/// How alike two moves are that the game made as one, in metres.
const ALIKE: f64 = 1.0;

/// Whether the `nth` of the `moves` seen at one look (from where, to where) was made by another member too, the same way and as far: the game sets its people down so, and no
/// wall stands there. (At a short rest it moved Lae'zel and Gale thirteen metres north in one, and the two walls taken from it shut the way to Alfira, whose song was given up,
/// 2026-12-24.)
fn moved_as_one(moves: &[(Pos, Pos)], nth: usize) -> bool {
    let by = |(from, at): (Pos, Pos)| [at[0] - from[0], at[1] - from[1], at[2] - from[2]];
    let own = by(moves[nth]);
    moves.iter().enumerate().any(|(k, other)| k != nth && by(*other).iter().zip(own).all(|(a, b)| (a - b).abs() < ALIKE))
}

/// Whether a move of `jump` metres (height counted) in `seconds` of the bot's time, at the game's clock `speed`, is more than a run.
pub(crate) fn too_much_for_a_run(jump: f64, seconds: f64, speed: f64) -> bool {
    (LEAST..=MOST).contains(&jump) && jump > RUN * speed.max(1.0) * seconds + 3.0
}

/// The least a move too short to be no run is, in metres, to be looked at for what it went through.
const SHORT: f64 = 1.5;
/// How much farther than a run comes to the way round may have led, in metres.
const ROUND: f64 = 3.0;

/// What a move from `from` to `to` in `seconds` went through that nobody walks through: a closed door, or a wall (no ground of the map's leads
/// there on foot as near as a run comes in that time). None where a walk may have made it.
fn went_through(player: &Player, from: Pos, to: Pos, seconds: f64) -> Result<Option<String>, BridgeError> {
    if flat_distance(from, to) < SHORT || (to[1] - from[1]).abs() > SHORT {
        return Ok(None);
    }
    if let Some(what) = chart::barred(player, from, to)? {
        return Ok(Some(what));
    }
    let most = RUN * player.speed.max(1.0) * seconds + ROUND;
    let walled = chart::clear(player, from, to) == Some(false) && chart::afoot(player, from, to, most) == Some(false);
    Ok(walled.then(|| "a wall".to_string()))
}

/// Looks at where the party's members are, and tells of any that was moved at once since the last look.
pub(crate) fn watch(player: &mut Player) -> Result<(), BridgeError> {
    if player.travel.seen.looked.is_some_and(|t| t.elapsed() < EVERY) {
        return Ok(());
    }
    player.travel.seen.looked = Some(Instant::now());
    note_walls(player);
    rejoined(player)?;
    // (Not while the game is being saved, loaded, ridden through a shaft or timed anew: the positions then tell nothing.)
    let quiet = player.saved_at.is_some_and(|t| t.elapsed() < Duration::from_secs(8)) || super::riding(player) || chart::jumping(player) || player.reload;
    for member in crate::play::story::party(player)? {
        let Some(at) = player.bridge.position(&member)? else { continue };
        let now = Instant::now();
        let before = player.travel.seen.last.insert(member.clone(), (at, now));
        let Some((from, when)) = before else { continue };
        let seconds = now.duration_since(when).as_secs_f64();
        let jump = (flat_distance(at, from).powi(2) + (at[1] - from[1]).powi(2)).sqrt();
        let clock_changed = player.speed_changed.is_some_and(|t| t > when);
        // (Nor a move through a door that leads elsewhere: a player's character is brought so too.)
        if quiet || clock_changed || seconds > LOOK_GAP || chart::through_a_passage(player, from, at) {
            continue;
        }
        // (A shorter one is told of where a door or a wall stood in its way: a member that follows through one is not seen by its pace, and the
        // user saw it, 2026-12-22: "party members went thru walls". Not in a fight, where they fly and step through the mist.)
        if !too_much_for_a_run(jump, seconds, player.speed) {
            if !player.state.in_combat() && !chart::floats(player, &member)? {
                if let Some(what) = went_through(player, from, at, seconds)? {
                    log_warning!(
                        LOG,
                        "{member} went {jump:.0} m in {seconds:.1} s through {what}: from [{:.1}, {:.1}, {:.1}] to [{:.1}, {:.1}, {:.1}]",
                        from[0],
                        from[1],
                        from[2],
                        at[0],
                        at[1],
                        at[2]
                    );
                }
            }
            continue;
        }
        // (Nor a jump of one no fall hurts, down or across the astral plane's rocks: a companion's is seen as a move at
        // once, and the line of it taken for a wall afterwards.)
        if chart::floats(player, &member)? {
            continue;
        }
        let doors = chart::doors_along(player, from, at, ABOUT)?;
        log_warning!(
            LOG,
            "{member} was moved {jump:.0} m in {seconds:.1} s, which no run is (the engine moved it at once): from [{:.0}, {:.0}, {:.0}] to [{:.0}, {:.0}, {:.0}]; doors about the line: {}",
            from[0],
            from[1],
            from[2],
            at[0],
            at[1],
            at[2],
            if doors.is_empty() { "none the map lists".to_string() } else { doors.join(", ") }
        );
        // (The game tells of a teleport a moment after the character stands there: see `note_walls`.)
        player.travel.seen.leapt.push((member.clone(), from, at, now));
    }
    Ok(())
}

/// How much farther from the end of its walk than it has been a walker gets before it is taken to be led round, in metres.
const LED_ROUND: f64 = 5.0;
/// How near the end of a walk its walker has been there, in metres: ordered there again from farther on, it is led round nothing. (Past the walk's end by a manhole the host walked on to it, was
/// sent back to that end once the tadpoles were spent, and the street taken for barred: 307 m round for the 86 m through the manhole, 2026-12-30.)
const REACHED: f64 = 1.0;

/// How near the end of its walk a walker has come.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Closing {
    /// the walk's end
    to: Pos,
    /// the least distance to it yet
    least: f64,
    /// where the walker stood then
    at: Pos,
}

/// Where a walker, now at `at`, was nearest the end of its walk, `to`, once it has gone [`LED_ROUND`] farther from it than that.
/// A walk is ordered along clear ground, straight: one that turns away from its end is led another way by the engine, round
/// something the map does not know of (a wall that slides, in the cellar of the Open Hand Temple: eight metres from a sack, the
/// host was led up a ladder out of the cellar, and walked a thousand metres back to it, time after time).
fn led_round(closing: &mut Option<Closing>, at: Pos, to: Pos) -> Option<Pos> {
    let away = flat_distance(at, to);
    match closing {
        Some(c) if flat_distance(c.to, to) < 0.1 && away >= c.least && c.least > REACHED => (away > c.least + LED_ROUND).then_some(c.at),
        _ => {
            *closing = Some(Closing { to, least: away, at });
            None
        }
    }
}

/// How long one who has landed stands at the least before the walk ordered as it landed is ordered again.
const LOST_AFTER: Duration = Duration::from_millis(450);

/// Whether the walk `w` was ordered as the walker came down from a jump, at `landed`, and lost: the game drops what is ordered while the jumper picks itself up. (Waited for till it was taken for
/// stalled, two seconds went by after 36 of a day's 206 jumps, and the way was found anew each time, 2026-12-30.)
fn lost_on_landing(landed: Option<Instant>, w: &Walk) -> bool {
    !w.leap && landed.is_some_and(|t| w.ordered >= t && t.elapsed() < super::LANDING) && w.moved.elapsed() >= LOST_AFTER
}

/// Whether the walk `w` of `who` was broken off by a spell of its own: one cast to its end since the walk was ordered, or since the walker was last seen to move. (The engine does one thing
/// after the other, and drops the walk for the spell: with each of the day's spells called on the way the party stood five seconds until the walk was taken for stalled, 2026-12-29.)
pub(super) fn cut_by_a_cast(player: &Player, who: &str, w: &Walk) -> bool {
    lost_on_landing(player.travel.landed, w)
        || player.state.casts.get(guid(who)).and_then(|casts| casts.last()).is_some_and(|cast| cast.at > w.ordered && w.moved.elapsed() >= Duration::from_millis(250))
}

/// Whether the host, `who`, now at `at`, was led away from the end of its walk, `to` (see [`led_round`]): it is stopped where it
/// stands, and no way is found across there for a while.
pub(super) fn turned_away(player: &mut Player, who: &str, at: Pos, to: Pos) -> Result<bool, BridgeError> {
    let Some(nearest) = led_round(&mut player.travel.closing.host, at, to) else { return Ok(false) };
    log_info!(LOG, "{who} was led away from the end of its walk, [{:.0}, {:.0}, {:.0}]: something bars the way there, and the walk is ended", to[0], to[1], to[2]);
    super::walk_to(player, who, at, "bg3bot_walk")?;
    let middle = [(nearest[0] + to[0]) / 2.0, (nearest[1] + to[1]) / 2.0, (nearest[2] + to[2]) / 2.0];
    // (In the Soft-Step trial for a moment alone: its hidden wall was still sliding open as the walk through it was ordered, the corridor behind it was kept off for three minutes, and the party broke
    // out of the hall to look for the gem's door from the other side, two minutes and a half, 2026-12-31.)
    let moves = player.story.current().is_some_and(|o| !o.unseen.is_empty());
    for spot in [to, middle] {
        if moves {
            player.travel.chart.keep_off_a_moment(spot);
        } else {
            player.travel.chart.keep_off(spot);
        }
    }
    Ok(true)
}

/// How many orders to one spot, none of which brought one who is led any nearer it, show that no walk gets there.
const LED_IN_VAIN: u32 = 3;
/// How near one another two ends of such orders are taken for the same, and how much nearer one counts as, in metres.
const SAME_END: (f64, f64) = (1.0, 0.3);
/// How long such orders are remembered.
const LED_AGE: Duration = Duration::from_secs(20);
/// How long at least orders to one end bring nobody nearer before they are in vain: four of them are given within a second. (Astarion, creeping at the game's own pace, had eight spots of
/// the way before it shut in a minute, 2026-12-27.)
const VAIN_FOR: Duration = Duration::from_millis(1800);

/// When the first and the last of a run of orders were given.
type Span = (Instant, Instant);

/// How near the ends of their walks the walkers have come.
#[derive(Debug, Clone, Default)]
pub(crate) struct Closings {
    /// the host, to the end of the walk under way
    host: Option<Closing>,
    /// those who are led, to the ends of their orders of late: each with how many orders brought them no nearer, and when the first and the last of these were
    led: BTreeMap<String, Vec<(Closing, u32, Span)>>,
    /// those who are led, on the walk under way: where to, and how near its end they have come
    under_way: BTreeMap<String, (Pos, Option<Closing>)>,
}

impl Closings {
    /// Notes that `who`, standing at `at`, is about to be ordered to `spot`; whether the orders there are in vain.
    fn ordered(&mut self, who: &str, at: Pos, spot: Pos) -> bool {
        let ends = self.led.entry(who.to_string()).or_default();
        ends.retain(|(_, _, (_, last))| last.elapsed() < LED_AGE);
        let away = flat_distance(at, spot);
        let Some((closing, times, (first, last))) = ends.iter_mut().find(|(c, ..)| flat_distance(c.to, spot) < SAME_END.0) else {
            ends.push((Closing { to: spot, least: away, at }, 1, (Instant::now(), Instant::now())));
            return false;
        };
        *last = Instant::now();
        if away < closing.least - SAME_END.1 {
            (*closing, *times, *first) = (Closing { to: spot, least: away, at }, 1, *last);
            return false;
        }
        *times += 1;
        *times > LED_IN_VAIN && first.elapsed() >= VAIN_FOR
    }
}

/// How near a spot another of the party stands to be on it, in metres.
const ON_IT: f64 = 1.5;

/// Whether another of the party stands on `spot`, so that `who` cannot yet.
fn taken(player: &mut Player, who: &str, spot: Pos) -> Result<bool, BridgeError> {
    for member in crate::play::story::party(player)? {
        if !same(&member, who) && player.bridge.position(&member)?.is_some_and(|p| flat_distance(p, spot) < ON_IT) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Orders `who`, a companion led along the map's way who stands at `at`, to the spot `spot` on it, or keeps the ways off that spot
/// where no order there brings `who` nearer (the engine has another way there, and leads the walker round by it, away from the spot
/// and back, for as long as it is ordered there anew: Shadowheart ran to and fro before a corner of the docks through a whole fight
/// and half a minute after it, 2026-12-16). Whether `who` is under way.
pub(in crate::play::story) fn led_to(player: &mut Player, who: &str, at: Pos, spot: Pos) -> Result<bool, BridgeError> {
    // (One who waits its turn behind another of the party that stands on the spot is not led in vain: all are led to the one lip of a
    // jump, and Karlach, third at it, had the lip itself kept off for the ways after, 2026-12-18.)
    // (Nor is the lip of the gap the host has just jumped ever kept off: it is where all of them jump from.)
    let lip = player.travel.across.is_some_and(|gap| flat_distance(gap.from, spot) < SAME_END.0);
    if lip || taken(player, who, spot)? || !player.travel.closing.ordered(who, at, spot) {
        player.travel.closing.under_way.insert(who.to_string(), (spot, None));
        return super::walk_to(player, who, spot, "bg3bot_follow");
    }
    log_info!(LOG, "{who} gets no nearer [{:.0}, {:.0}, {:.0}] however often it is led there: the ways go round it for a while", spot[0], spot[1], spot[2]);
    player.travel.closing.led.remove(who);
    player.travel.chart.keep_off(spot);
    Ok(true)
}

/// Stops whoever is led and was led away from the end of its walk by the engine (see [`led_round`]): the only way it knew there was another, and that one may
/// be a passage that takes the whole party along. (Karlach, called four metres on, ran twenty-five to the cellar's stairs, and up they all went, 2026-12-23.)
pub(crate) fn led_ones_turned_away(player: &mut Player) -> Result<(), BridgeError> {
    for (who, (to, mut closing)) in std::mem::take(&mut player.travel.closing.under_way) {
        // (Arrived, or told something else since: nothing is under way.)
        if player.bridge.sent_to(&who).is_none_or(|end| flat_distance(end, to) > 0.1) || player.bridge.is("IsInCombat", &who)? {
            continue;
        }
        let Some(at) = player.bridge.position(&who)? else { continue };
        if led_round(&mut closing, at, to).is_some() {
            log_info!(LOG, "{who} was led away from [{:.0}, {:.0}, {:.0}], where it was called: it is stopped", to[0], to[1], to[2]);
            player.bridge.forget_orders(&who)?;
        } else if flat_distance(at, to) > SAME_END.0 {
            player.travel.closing.under_way.insert(who, (to, closing));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_ordered_as_the_jumper_lands_is_ordered_again() {
        let now = Instant::now();
        let ago = |ms: u64| now.checked_sub(Duration::from_millis(ms)).unwrap_or(now);
        let walk = |ordered: u64, leap: bool| Walk { to: [5.0, 0.0, 0.0], last: [0.0; 3], moved: ago(ordered), looked: now, leap, ordered: ago(ordered) };
        assert!(lost_on_landing(Some(ago(600)), &walk(590, false)));
        assert!(!lost_on_landing(Some(ago(200)), &walk(190, false)), "it picks itself up still");
        assert!(!lost_on_landing(Some(ago(600)), &walk(700, false)), "ordered before it landed");
        assert!(!lost_on_landing(Some(ago(600)), &walk(590, true)), "a jump or a climb");
        assert!(!lost_on_landing(Some(ago(9000)), &walk(8900, false)) && !lost_on_landing(None, &walk(600, false)), "no jump of late");
    }

    #[test]
    fn one_sent_over_a_gap_is_back_once_beside_another() {
        // (The field's edge, where the three waited: come out of it, and in it still; and on the rim, ten metres above them.)
        let waiting = [[-13.9, 25.1, -89.5], [-14.5, 25.3, -88.9]];
        assert!(back_by([-18.0, 25.0, -84.0], &waiting));
        assert!(!back_by([-25.8, 24.2, -62.2], &waiting));
        assert!(!back_by([-12.3, 34.7, -92.0], &waiting));
        assert!(!back_by([-18.0, 25.0, -84.0], &[]));
    }

    #[test]
    fn a_walker_that_turns_away_from_its_end_is_led_round() {
        // (The cellar of the Open Hand Temple: to a sack behind the wall, and off to the ladder.)
        let (to, mut closing) = ([23.75, -7.6, -1006.75], None);
        assert_eq!(led_round(&mut closing, [18.2, -7.3, -1003.2], to), None);
        assert_eq!(led_round(&mut closing, [19.0, -7.3, -1003.6], to), None);
        assert_eq!(led_round(&mut closing, [15.5, -7.3, -1003.0], to), None, "a step aside");
        assert_eq!(led_round(&mut closing, [9.0, -7.3, -998.0], to), Some([19.0, -7.3, -1003.6]));
        assert_eq!(led_round(&mut closing, [9.0, -7.3, -998.0], [2.0, -7.3, -990.0]), None, "another walk");
        // (To the walk's end, on to the manhole beyond it, and sent to that end again.)
        let (to, mut closing) = ([128.0, 44.0, -30.0], None);
        assert_eq!(led_round(&mut closing, [128.4, 44.0, -30.3], to), None);
        assert_eq!(led_round(&mut closing, [134.0, 44.0, -33.0], to), None, "it has been there");
        assert_eq!(led_round(&mut closing, [131.0, 44.0, -31.0], to), None);
        assert_eq!(led_round(&mut closing, [138.0, 44.0, -35.0], to), Some([131.0, 44.0, -31.0]));
    }

    #[test]
    fn one_led_to_a_spot_again_and_again_and_no_nearer_is_led_there_in_vain() {
        let (mut closings, corner) = (Closings::default(), [-168.75, 2.55, -147.75]);
        assert!(!closings.ordered("shadowheart", [-171.1, 2.6, -145.8], corner));
        assert!(!closings.ordered("shadowheart", [-171.1, 2.6, -145.1], corner), "farther");
        assert!(!closings.ordered("gale", [-171.1, 2.6, -145.1], corner), "somebody else");
        assert!(!closings.ordered("shadowheart", [-171.7, 2.6, -142.3], corner), "farther still");
        assert!(!closings.ordered("shadowheart", [-171.1, 2.6, -145.8], corner), "back where it was, but all within a moment");
        for (.., (first, _)) in closings.led.values_mut().flatten() {
            *first = first.checked_sub(VAIN_FOR).unwrap();
        }
        assert!(closings.ordered("shadowheart", [-171.1, 2.6, -145.8], corner), "and for two seconds");
        // (One walking there is ordered to the same corner at every look, each time from nearer.)
        for z in [-141.0, -142.5, -144.0, -145.5, -147.0] {
            assert!(!closings.ordered("laezel", [-168.75, 2.6, z], corner));
        }
    }

    #[test]
    fn a_move_from_floor_to_floor_is_no_wall() {
        assert!(!may_be_a_wall(&[[-157.6, 69.3, -211.6], [-152.75, 76.7, -194.75]]), "the stairs up to Moonrise's roof");
        assert!(may_be_a_wall(&[[-267.75, 4.55, -180.75], [-281.25, 4.59, -180.75]]));
        assert!(!may_be_a_wall(&[[0.0, 0.0, 0.0], [60.0, 0.0, 0.0]]), "a journey");
    }

    #[test]
    fn two_moved_as_one_were_set_down_by_the_game() {
        let rest = [([205.0, 31.0, 476.0], [205.0, 31.0, 489.0]), ([207.0, 31.0, 476.0], [207.0, 31.0, 489.0]), ([190.0, 31.0, 470.0], [203.0, 31.0, 470.0])];
        assert!(moved_as_one(&rest, 0) && moved_as_one(&rest, 1));
        assert!(!moved_as_one(&rest, 2), "as far, but another way");
        assert!(!moved_as_one(&rest[..1], 0), "one alone");
    }

    #[test]
    fn a_run_is_no_leap_and_a_move_of_seventeen_metres_in_half_a_second_is() {
        assert!(!too_much_for_a_run(6.0, 0.5, 1.0), "short moves are not judged");
        assert!(!too_much_for_a_run(24.0, 2.0, 2.0), "a run at the quicker clock covers that");
        assert!(too_much_for_a_run(17.0, 0.5, 2.0), "seventeen metres in half a second, even at twice the clock");
        assert!(too_much_for_a_run(19.0, 1.0, 1.75), "the move seen by the Gauntlet's entrance, over a slow look");
        assert!(!too_much_for_a_run(400.0, 0.5, 1.0), "a journey by the map or a camp is no walk");
    }
}
