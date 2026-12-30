//! Platforms the party rides (a cable car, the Gauntlet's disc): the host and the others brought aboard by the lever on the
//! platform, or the platform called from the station it stands at, as a player does it.

use super::*;

/// How near a platform's lever (flat, and in height) a party member stands when aboard.
const ABOARD: f64 = 3.5;
/// How near a platform's lever the host walks by the map before stepping onto the platform's own floor.
const BOARD_FROM: f64 = 9.0;
/// How long a platform sent or called is given to arrive before another order, in the game's time (the Mountain
/// Pass's cable car crosses in some twenty seconds).
const RIDE_TIME: Duration = Duration::from_secs(32);
/// How long everybody is aboard before the platform is sent: one still stepping on at its edge when it leaves falls
/// off (a companion and a wizard fell a shaft so).
const SETTLE_ABOARD: Duration = Duration::from_secs(2);

/// How far the host is elsewhere from one look to the next where it was taken there, flat and in height: farther than it runs or jumps.
const TAKEN: (f64, f64) = (60.0, 9.0);
/// How old a look may be to tell that by.
const LOOKED: Duration = Duration::from_secs(5);
/// How long nothing is ordered or saved where the party was just taken: the screen turns black a moment after, and shows the place when it is ready.
const ARRIVES: Duration = Duration::from_millis(1500);
/// How long nobody sets out where the party was just taken while the game still reads that part of the world from the disk, at the most (it is over as soon as that is all there).
const READ_IN: Duration = Duration::from_secs(8);
/// The same in the camp, whose ground is small and walked over within itself: ten seconds were stood there before each night and each change of the company (2026-12-30).
const READ_IN_CAMP: Duration = Duration::from_secs(2);
/// How far a way through something leads, flat and in height, that takes its user there in a moment: no ladder goes so far across, nor so high.
const PASSAGE: (f64, f64) = (25.0, 20.0);
/// How near the end of one just ordered the host has come through it, flat and in height.
const THROUGH: (f64, f64) = (10.0, 4.0);
/// How long nothing else is ordered after one was, the host not through it yet: its walk to the hatch, and the moment before the screen turns black.
const GOES: Duration = Duration::from_millis(2500);

/// How long after one fade that never lifted the next is taken to be of the same passage tried again.
const IN_A_ROW: Duration = Duration::from_secs(600);

/// The host's passages from one part of a level to another: a hatch, a ladder's shaft, a journey.
#[derive(Debug, Default)]
pub(crate) struct Arrival {
    /// where the host was looked at last, and when
    seen: Option<(Pos, Instant)>,
    /// when it was last taken elsewhere
    taken: Option<Instant>,
    /// whether the game reads a lot from the disk now: the world about the party is still coming in (told by the supervisor)
    pub(crate) loading: bool,
    /// whether the host is in the camp
    camped: bool,
    /// whether the place the host was taken to is still to be all there, and since when it is looked at
    coming_in: Option<Option<Instant>>,
    /// where the passage ordered last leads, and when it was ordered
    ordered: Option<(Pos, Instant)>,
    /// whether the host has come through that one
    through: bool,
    /// how many times the game was asked to lift the fade of the passage under way
    pub(crate) lifted: u32,
    /// how many passages in a row ended under a fade that never lifted, and when the last did
    stuck: Option<(u32, Instant)>,
}

impl Arrival {
    /// Notes that the host stands at `at` now; whether it was taken there a moment ago.
    fn at(&mut self, at: Pos, now: Instant) -> bool {
        let away = |from: Pos| flat_distance(from, at) > TAKEN.0 || (from[1] - at[1]).abs() > TAKEN.1;
        let under_way = self.ordered.filter(|(_, when)| !self.through && now.duration_since(*when) < GOES);
        let through = under_way.is_some_and(|(to, _)| flat_distance(to, at) < THROUGH.0 && (to[1] - at[1]).abs() < THROUGH.1);
        if through || self.seen.is_some_and(|(from, when)| now.duration_since(when) < LOOKED && away(from)) {
            (self.taken, self.coming_in) = (Some(now), Some(None));
            self.through = true;
            self.lifted = 0;
        }
        self.seen = Some((at, now));
        let arriving = self.taken.is_some_and(|taken| now.duration_since(taken) < ARRIVES) || (under_way.is_some() && !self.through);
        arriving || self.still_coming_in(now)
    }

    /// Whether the place the host was taken to is still read from the disk: nobody sets out before it is there to be seen, [`READ_IN`] at the most, and only once after
    /// each arrival (what is read on the walk holds nobody).
    fn still_coming_in(&mut self, now: Instant) -> bool {
        let Some(looked) = self.coming_in else { return false };
        let since = looked.unwrap_or(now);
        let waits = self.loading && now.duration_since(since) < if self.camped { READ_IN_CAMP } else { READ_IN };
        self.coming_in = waits.then_some(Some(since));
        waits
    }

    /// The step of a party in a fight, a save of it just loaded, while the world about it still comes in: none is made.
    pub(crate) fn comes_in(&mut self) -> Option<Step> {
        self.still_coming_in(Instant::now()).then(|| Step::Waited("the world about the party comes in".into()))
    }

    /// Notes that a save was loaded: what is about the party is to come in first.
    pub(crate) fn landed(&mut self) {
        self.coming_in = Some(None);
    }

    /// Notes that the host, standing at `from`, was ordered through something that leads to `to`: where that is no ladder but takes it there in a moment,
    /// nothing else is ordered until it is through. (The hatch to the Toll House's basement and the ladder out of it: a container opened and a walk ordered
    /// a tenth of a second after each, the party just through and the look as the step began too early to see it. The screen stayed black both times,
    /// 2026-12-23, 16:49 and 16:51.)
    pub(crate) fn order(&mut self, from: Pos, to: Pos, now: Instant) {
        if flat_distance(from, to) > PASSAGE.0 || (from[1] - to[1]).abs() > PASSAGE.1 {
            (self.ordered, self.through, self.lifted) = (Some((to, now)), false, 0);
        }
    }

    /// Notes one more fade that never lifted; how many there were in a row.
    pub(crate) fn stuck_again(&mut self) -> u32 {
        let times = 1 + self.stuck.filter(|(_, last)| last.elapsed() < IN_A_ROW).map_or(0, |(times, _)| times);
        self.stuck = Some((times, Instant::now()));
        times
    }

    /// Whether the host was taken elsewhere since `when`.
    pub(crate) fn taken_since(&self, when: Instant) -> bool {
        self.taken.is_some_and(|taken| taken > when)
    }

    /// Whether the host was taken elsewhere, or ordered through a passage, within the last `span`.
    pub(crate) fn within(&self, span: Duration) -> bool {
        self.taken.into_iter().chain(self.ordered.map(|(_, when)| when)).any(|when| when.elapsed() < span)
    }
}

/// Whether the party is only just arriving where a passage took it: it is left alone until the place is shown. (A save and a walk ordered in the very moment
/// the hatch to Hope's prison had taken it down left the screen black for a minute and a half, and once more after it, 2026-12-23. Looked at as a step
/// begins, and again before a new objective's first order: the hatch took the party down between the two, and the screen stayed black again.)
pub(crate) fn arriving(player: &mut Player) -> Result<bool, BridgeError> {
    let Some(host) = player.story.host().map(str::to_string) else { return Ok(false) };
    let Some(at) = player.bridge.position(&host)? else { return Ok(false) };
    player.arrival.camped = player.state.in_camp(&host);
    Ok(player.arrival.at(at, Instant::now()))
}

/// Drops what those a passage has just set down elsewhere were ordered before it and had not done: a walk to a spot on the side they came from takes them
/// straight back through it, and the whole party with them, a black screen each way (Last Light's cellar, thirty crossings in a minute and a half,
/// 2026-12-23). Done once they have arrived (an order in that very moment leaves the screen black for good), or at once where they go to and fro.
pub(crate) fn drop_old_orders(player: &mut Player) -> Result<(), BridgeError> {
    if player.state.in_combat() {
        return Ok(());
    }
    let owed: Vec<(String, u32)> = player.state.carried.iter().filter(|(_, c)| c.owed && (c.times > 1 || c.last.elapsed() >= ARRIVES)).map(|(who, c)| (who.clone(), c.times)).collect();
    for (who, times) in owed {
        if times > 1 {
            log_info!(LOG, "{who} was taken to and fro through a passage {times} times: whatever it is still ordered is dropped");
        }
        player.bridge.forget_orders(&who)?;
        if let Some(carried) = player.state.carried.get_mut(&who) {
            carried.owed = false;
        }
    }
    Ok(())
}

/// How far apart in height two things may be to stand on one floor, in metres.
const SAME_FLOOR: f64 = 12.0;

/// The call stone of `calls` that a ride is weighed by: the nearest to `who` of those on its own floor, else the nearest. (The stone at the shaft's foot was the
/// nearest by the crow's flight, 64 m below, and the walk to it ended 41 m short for good while the stone at the top was the way, 2026-12-19.)
pub(in crate::play::story) fn call_stone(player: &Player, who: &str, calls: &[&str]) -> Result<Option<String>, BridgeError> {
    let here = player.bridge.position(who)?;
    let mut nearest: Option<((bool, f64), &str)> = None;
    for &call in calls {
        if let (Some(d), Some(at)) = (player.bridge.distance(who, call)?, player.bridge.position(call)?) {
            let key = (here.is_some_and(|h| (h[1] - at[1]).abs() > SAME_FLOOR), d);
            if nearest.is_none_or(|(least, _)| key < least) {
                nearest = Some((key, call));
            }
        }
    }
    Ok(nearest.map(|(_, call)| call.to_string()))
}

/// The platform `what` stands on, as the game tells (None: it stands on none).
fn platform_under(player: &Player, what: &str) -> Result<Option<String>, BridgeError> {
    Ok(player
        .bridge
        .query("GetPlatformUnderObject", &[serde_json::json!(what), serde_json::Value::Null])?
        .and_then(|a| a.get(1).and_then(serde_json::Value::as_str).map(str::to_string))
        .filter(|p| !p.is_empty()))
}

/// Whether a platform sent or called a moment ago is still on its way (the faster the game runs, the sooner it is
/// there).
pub(in crate::play::story) fn riding(player: &Player) -> bool {
    player.story.riding.is_some_and(|t| t.elapsed() < RIDE_TIME.div_f64(player.speed.max(1.0)))
}

/// Whether one who stands at `from` is by the platform's lever at `at`, its last steps left to take: near it, and on its floor. (Told by the flat distance alone, the host stopped on the road
/// under the cable car's station, six metres below the lever, its walk of 200 m broken off for a step aboard that is none, and the others ran up to the car and back down to it for two minutes:
/// "characters not moving", the user, 2026-12-27.)
fn by_the_lever(from: Pos, at: Pos) -> bool {
    flat_distance(from, at) <= BOARD_FROM && (from[1] - at[1]).abs() <= ABOARD
}

/// Rides a platform by the lever on it: where the platform stands at another station (its lever is far off, or far
/// above or below), the nearest of the levers that call it is walked up to and used; else every party member is
/// brought to stand by the platform's lever, and once all are aboard the host uses it. The step, or None when an
/// order was given that the caller reports.
pub(in crate::play::story) fn ride(player: &mut Player, who: &str, o: &Objective, lever: &'static str, calls: &[&'static str]) -> Result<Option<Step>, BridgeError> {
    let (Some(here), Some(at)) = (player.bridge.position(who)?, player.bridge.position(lever)?) else { return Ok(Some(Step::Waited(format!("{}: the platform is nowhere", o.name)))) };
    if riding(player) {
        return Ok(Some(Step::Waited(format!("{}: the platform is on its way", o.name))));
    }
    // Which station the platform stands at, and which one the host is at: each the nearest of the levers that call
    // it (a platform under way is at neither for long).
    let mut stations: Vec<(&'static str, Pos)> = Vec::new();
    for &call in calls {
        if let Some(p) = player.bridge.position(call)? {
            stations.push((call, p));
        }
    }
    // (Those on the floor of `to` first: by the crow's flight the stone at the shaft's foot, 64 m below, was the host's station, and the party walked 130 m to a
    // stone it could never reach, 2026-12-19.)
    let apart = |p: Pos, to: Pos| (p[1] - to[1]).abs() > SAME_FLOOR;
    let nearest = |to: Pos| stations.iter().min_by(|a, b| apart(a.1, to).cmp(&apart(b.1, to)).then(distance3(a.1, to).total_cmp(&distance3(b.1, to)))).copied();
    // (The stone that calls the platform at the station where the lever's platform stands: static ground, where the lever
    // itself may lie on a floor the map does not know and no way leads to.)
    let lever_station = nearest(at).map(|(call, _)| call);
    if let (Some((ours, _)), Some((its, _))) = (nearest(here), nearest(at)) {
        if ours != its {
            // The platform is at its other station: called from this one.
            if walk_up(player, who, ours, USE_NEAR, USE_RANGE, o.name)? {
                log_info!(LOG, "{}: {who} calls the platform with {ours}", o.name);
                player.bridge.use_item(who, ours, "bg3bot_use")?;
                player.story.riding = Some(Instant::now());
            }
            return Ok(None);
        }
    }
    // Everybody aboard: on the platform's own floor, as the game tells (the platform under the lever is the one
    // under each of them); where it tells of no platform under the lever, by the lever.
    let platform = platform_under(player, lever)?;
    let host_by_it = by_the_lever(here, at);
    let mut aboard = true;
    for member in party(player)? {
        let Some(stands) = player.bridge.position(&member)? else { continue };
        let on = match &platform {
            Some(platform) => platform_under(player, &member)?.as_ref() == Some(platform),
            None => flat_distance(stands, at) <= ABOARD && (stands[1] - at[1]).abs() <= ABOARD,
        };
        if on {
            continue;
        }
        aboard = false;
        let host = crate::bridge::osi::same(&member, who);
        // (A lever no way leads to, far off: the station's call stone is walked to instead, from which the lever is near enough
        // to board. One target a tick: a walk that changes its target every look forgets the way it was on, and is never
        // found to be cut off.)
        let mut goal = lever;
        if host && flat_distance(stands, at) > MAX_ORDER {
            if let Some(call) = lever_station {
                let near_lever = player.bridge.position(call)?.is_some_and(|c| flat_distance(c, at) <= BOARD_FROM * 1.5);
                if near_lever && super::super::chart::short_of(player, who, stands, at)?.is_some_and(|short| short > FELT) {
                    goal = call;
                }
            }
        }
        if host && !host_by_it && hop(player, who, goal, o.name)? {
            continue;
        }
        // (The others step on once the host is there to follow: ordered aboard before it, they are called back to it, and up and down the stairs they go.)
        if !host && !host_by_it {
            continue;
        }
        // (The last steps are on the platform's own floor, which no map knows.)
        if flat_distance(stands, at) <= MAX_ORDER && board(player, &member, at)? && host {
            player.travel.say(format!("{}: boarding the platform", o.name));
        }
    }
    if !aboard {
        player.story.boarded = None;
    } else if player.story.boarded.get_or_insert_with(Instant::now).elapsed() < SETTLE_ABOARD {
        return Ok(Some(Step::Waited(format!("{}: everybody settles aboard", o.name))));
    } else {
        player.story.boarded = None;
        log_info!(LOG, "{}: everybody is aboard: {who} uses {lever}", o.name);
        player.bridge.use_item(who, lever, "bg3bot_use")?;
        player.story.riding = Some(Instant::now());
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_party_taken_down_a_hatch_is_let_arrive() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut arrival = Arrival::default();
        assert!(!arrival.at([-6451.0, 5.5, 2908.0], at(0)), "nothing to compare it with yet");
        assert!(!arrival.at([-6453.0, 5.5, 2910.0], at(300)), "a walk");
        assert!(arrival.at([-6456.3, -51.6, 2920.2], at(600)), "fifty metres down in a moment");
        assert!(arrival.at([-6456.3, -51.6, 2920.2], at(1800)));
        assert!(!arrival.at([-6456.3, -51.6, 2920.2], at(2200)), "arrived");
        assert!(!arrival.at([-6300.0, -51.6, 2920.2], at(60_000)), "a look too old to tell by");
    }

    #[test]
    fn nobody_sets_out_before_the_world_about_the_party_is_there() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut arrival = Arrival { loading: true, ..Arrival::default() };
        assert!(!arrival.still_coming_in(at(0)), "what is read on a walk holds nobody");
        arrival.landed();
        assert!(arrival.still_coming_in(at(100)) && arrival.still_coming_in(at(4000)));
        arrival.loading = false;
        assert!(!arrival.still_coming_in(at(4100)), "all there");
        arrival.loading = true;
        assert!(!arrival.still_coming_in(at(4200)), "once after each arrival");
        arrival.landed();
        assert!(arrival.still_coming_in(at(5000)) && !arrival.still_coming_in(at(13_100)), "nor for ever");
    }

    #[test]
    fn the_road_under_a_station_is_not_by_its_lever() {
        // (The Mountain Pass's cable car, at the monastery's end.)
        let lever = [-3.1, 23.6, 4.5];
        assert!(!by_the_lever([-2.1, 17.6, 3.5], lever), "under it");
        assert!(by_the_lever([-9.0, 23.7, 4.0], lever), "on its floor, a few steps off");
        assert!(!by_the_lever([-23.0, 22.2, 3.0], lever), "on the stairs up");
    }

    #[test]
    fn nothing_is_ordered_between_a_hatch_and_its_other_end() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let (hatch, basement) = ([107.25, 38.9, 557.75], [-668.5, 0.3, -414.75]);
        let mut arrival = Arrival::default();
        arrival.order(hatch, basement, at(0));
        assert!(arrival.at(hatch, at(100)), "ordered, and not taken down yet");
        assert!(arrival.at(basement, at(200)), "down, the screen not black yet");
        assert!(arrival.at(basement, at(1500)));
        assert!(!arrival.at(basement, at(1800)), "arrived");
        arrival.order(hatch, basement, at(10_000));
        assert!(!arrival.at(hatch, at(13_000)), "an order the game dropped is not waited for");
        arrival.order([-41.0, 8.0, -356.5], [-41.0, 18.0, -355.0], at(20_000));
        assert!(!arrival.at([-41.0, 9.0, -356.5], at(20_100)), "a ladder: its climber is seen to by the climb");
    }
}
