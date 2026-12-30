//! Lava. It burns whoever stands in it to death within two or three turns and never goes out, so that, unlike flames or a cloud, it is
//! nothing to be waited out, gone through for want of another way, or jumped into: Wyll was, in the hall of Grymforge's cave-in, two metres
//! and a half down off its gallery, and lay dead in it ten seconds later (2026-12-22, "wyll character died fix it").
//!
//! The game tells that a spot is dangerous, not of what: where lava lies ([`LANDS`]), whatever hurts is taken for it. It is looked for over all the
//! ground about the host, not only on the way ahead, and kept off for as long as the game calls it dangerous.

use std::time::{Duration, Instant};

use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::map::route::Kept;
use crate::play::story::chart;
use crate::play::Player;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.harm");

/// Where lava lies: the level, then from where to where, east and north. (Grymforge, its docks, its ruins and the forge.)
const LANDS: [(&str, [f64; 2], [f64; 2]); 1] = [("WLD_Main_A", [-740.0, -500.0], [180.0, 480.0])];
/// How far about the host it is looked for, and how far apart the spots asked about lie, in metres.
const LOOKED: (f64, f64) = (22.0, 1.0);
/// How far the host goes, in metres, before it is looked for anew, and how long what is known is good for where it stands.
const ANEW: (f64, Duration) = (6.0, Duration::from_secs(20));
/// How near a spot dangerous ground makes it lava, and how wide the ways keep of it, in metres.
const BERTH: (f64, f64) = (0.4, 1.0);
/// How long after a fight what burns may be what the fight set alight, which burns out, and no lava.
const BURNT_OUT: Duration = Duration::from_secs(30);
/// How near a landing ground that hurts may lie, in metres, and how many other spots about it are asked for one that is clear.
const LANDING: (f64, usize) = (1.0, 40);

/// How far from the spot a jump is meant for another may lie that is landed on in its place, in metres: on the same side of the gap.
const ABOUT: f64 = 2.5;
/// How many hit points one is to have at the least to land in a fire.
const BURNS: i64 = 20;

/// What is known of it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Lava {
    /// the spots of it
    spots: Vec<Pos>,
    /// where it was last looked for from, and when
    looked: Option<(Pos, Instant)>,
    /// when the last fight was won, till what it set alight has burnt out and all is looked at afresh
    fought: Option<Instant>,
}

impl Lava {
    /// The spots the ways keep off.
    pub(crate) fn kept(&self) -> impl Iterator<Item = Kept> + '_ {
        self.spots.iter().filter(|at| !only_flames(**at)).map(|at| (*at, berth(*at)))
    }

    /// A fight is won: what burns now may be its fires.
    pub(super) fn fought(&mut self) {
        self.fought = Some(Instant::now());
    }

    /// Has it looked for afresh where some of it may be the fires of the fight just won; whether some may. (The mephits by the Ancient Forge died in flames, 170 spots of them were taken for
    /// lava, and the mithral vein and the forge's hall were given up for good twenty seconds after the fight, 2026-12-27.)
    pub(in crate::play::story::travel) fn doubted(&mut self) -> bool {
        let may = !self.spots.is_empty() && self.fought.is_some_and(|at| at.elapsed() < BURNT_OUT);
        if may {
            self.looked = None;
        }
        may
    }

    /// Whether the fires of the last fight have burnt out since: told once.
    fn burnt_out(&mut self) -> bool {
        self.fought.take_if(|at| at.elapsed() >= BURNT_OUT).is_some()
    }

    /// What was asked from `here`: `hot` hurts, of all that were `asked`. Whether any of it is news.
    fn learn(&mut self, asked: &[Pos], hot: Vec<Pos>) -> bool {
        let news = hot.iter().any(|at| !self.spots.contains(at));
        self.spots.retain(|at| !asked.contains(at));
        self.spots.extend(hot);
        news
    }
}

/// Whether what hurts at `at` in `level` is lava.
fn molten(level: &str, at: Pos) -> bool {
    LANDS.iter().any(|(land, [west, east], [south, north])| *land == level && (*west..=*east).contains(&at[0]) && (*south..=*north).contains(&at[2]))
}

/// The ends of the two jumps over the lava of the cave west of the Adamantine Forge (`chart::ladders::CROSSINGS`): each on ground the game calls safe, with the lava less than a metre beside it.
pub(in crate::play::story) const NARROWS: [Pos; 4] = [[-590.75, -4.37, 217.25], [-594.25, -8.21, 218.25], [-607.75, -6.47, 216.75], [-610.75, -8.99, 218.75]];
/// How far about each of [`NARROWS`] the ways go closer by the lava, in metres, and how near. (With the berth kept elsewhere no way led on to the monk's amulet, and the party went off and home
/// without it, three journeys long, 2026-12-29.)
const NARROW: (f64, f64) = (3.0, 0.2);

/// The way through that cave, over its two jumps: ground that is never lava (asked spot by spot six times over within a minute), though the lava's bubbles burst and set it alight again and again.
const WAY_THROUGH: [&[Pos]; 3] = [
    &[[-580.0, -4.5, 209.0], [-586.25, -4.5, 215.75], NARROWS[0]],
    &[NARROWS[1], [-596.25, -8.4, 217.75], [-602.25, -7.3, 217.25], NARROWS[2]],
    &[NARROWS[3], [-613.75, -8.3, 220.75], [-617.75, -7.75, 220.75], [-621.75, -4.9, 221.75], [-627.25, -4.5, 223.25]],
];
/// How far beside that way what burns is flames for certain, in metres: by its jumps, and elsewhere; and how far above or below it.
const FLAMES: (f64, f64, f64) = (0.45, 1.5, 2.5);

/// Whether what burns at `at` is but flames on [`WAY_THROUGH`], which go out.
pub(in crate::play::story) fn only_flames(at: Pos) -> bool {
    let within = if in_the_narrows(at) { FLAMES.0 } else { FLAMES.1 };
    WAY_THROUGH.iter().flat_map(|part| part.windows(2)).any(|ends| {
        let along = [ends[1][0] - ends[0][0], ends[1][2] - ends[0][2]];
        let part = (((at[0] - ends[0][0]) * along[0] + (at[2] - ends[0][2]) * along[1]) / (along[0].powi(2) + along[1].powi(2))).clamp(0.0, 1.0);
        let on: Pos = std::array::from_fn(|k| ends[0][k] + part * (ends[1][k] - ends[0][k]));
        flat_distance(on, at) <= within && (on[1] - at[1]).abs() <= FLAMES.2
    })
}

/// How near one of [`NARROWS`] a jump is held to be meant for it, in metres. (Told to land a metre short of it, where it burns, three of the party stayed behind, and the lava elemental beat the
/// other one and then all of them, one after the other, 2026-12-30.)
const BY_ITS_END: f64 = 1.6;
/// How far on along the way one lands where another stands on the end already, in metres, and how near that other stands.
const FARTHER_ON: ([f64; 3], f64) = ([0.0, 1.1, 2.0], 0.8);

/// Where `who` lands by `end`, one of [`NARROWS`]: on it, or a step farther along the way where one of the party stands there.
fn beyond_the_narrows(player: &mut Player, who: &str, end: Pos) -> Result<Pos, BridgeError> {
    let mut taken = Vec::new();
    for member in crate::play::story::party(player)? {
        if !crate::bridge::osi::same(&member, who) {
            taken.extend(player.bridge.position(&member)?);
        }
    }
    let spots = FARTHER_ON.0.map(|on| along(end, on));
    Ok(spots.into_iter().find(|spot| taken.iter().all(|at| flat_distance(*at, *spot) >= FARTHER_ON.1)).unwrap_or(end))
}

/// The spot `on` metres along [`WAY_THROUGH`] from `end`, one of [`NARROWS`], away from the jump.
fn along(end: Pos, on: f64) -> Pos {
    let next = WAY_THROUGH.iter().find_map(|part| match part {
        [first, second, ..] if flat_distance(*first, end) < 0.1 => Some(*second),
        [.., second, last] if flat_distance(*last, end) < 0.1 => Some(*second),
        _ => None,
    });
    let Some(next) = next else { return end };
    let part = (on / flat_distance(end, next)).min(1.0);
    std::array::from_fn(|k| end[k] + part * (next[k] - end[k]))
}

/// Whether `at` lies by one of [`NARROWS`].
fn in_the_narrows(at: Pos) -> bool {
    NARROWS.iter().any(|end| super::super::distance3(*end, at) <= NARROW.0)
}

/// How near the lava at `at` the ways go, in metres.
pub(in crate::play::story) fn berth(at: Pos) -> f64 {
    if in_the_narrows(at) {
        NARROW.1
    } else {
        BERTH.1
    }
}

/// Whether `at` lies in lava the party knows of, or by its very edge. (A step aside from a landing by the Ancient Forge went into what the mephits had left there, and Astarion lost
/// seventy-five hit points between it and the landing, 2026-12-30.)
pub(in crate::play::story) fn on(player: &Player, at: Pos) -> bool {
    player.story.lava.kept().any(|(spot, wide)| flat_distance(spot, at) <= wide + EDGE && (spot[1] - at[1]).abs() < 2.0)
}

/// How near the lava's own ground counts as in it, in metres.
const EDGE: f64 = 0.3;

/// Looks for it about the host, where any lies: the ways found before are found again where some is news.
pub(super) fn look(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    let Some(here) = player.bridge.position(host)? else { return Ok(()) };
    let level = player.state.level.clone().unwrap_or_default();
    if !molten(&level, here) {
        player.story.lava = Lava::default();
        return Ok(());
    }
    // (A save loaded: what burned after it was made burns no more. The fires of the fight before it were kept for lava still.)
    if player.loaded_at.zip(player.story.lava.looked).is_some_and(|(loaded, (_, at))| at < loaded) {
        player.story.lava = Lava::default();
        player.story.ground = super::Ground::default();
        player.travel.chart.forget_way();
    }
    // (Nor do the fires of a fight won a while ago: all of it is looked for anew.)
    if player.story.lava.burnt_out() {
        player.story.lava = Lava::default();
        player.travel.chart.forget_way();
    }
    if player.story.lava.looked.is_some_and(|(from, at)| super::super::distance3(from, here) < ANEW.0 && at.elapsed() < ANEW.1) {
        return Ok(());
    }
    let ground = chart::footholds(player, here, LOOKED.0, LOOKED.1);
    if ground.is_empty() {
        return Ok(());
    }
    let places: Vec<(String, Pos)> = ground.iter().map(|at| (host.to_string(), *at)).collect();
    let hurts = super::dangerous_within(player, &places, BERTH.0)?;
    let hot: Vec<Pos> = ground.iter().zip(&hurts).filter(|(_, hurts)| **hurts).map(|(at, _)| *at).collect();
    let many = hot.len();
    player.story.lava.looked = Some((here, Instant::now()));
    if player.story.lava.learn(&ground, hot) {
        log_info!(LOG, "lava about [{:.0}, {:.0}, {:.0}]: {many} of the {} spots within {:.0} m: the ways keep off it", here[0], here[1], here[2], ground.len(), LOOKED.0);
        player.travel.chart.forget_way();
    }
    Ok(())
}

/// Whether one with `hp` hit points of `most` lands in a fire that burns out rather than stay where it is: half of them and more, and enough for a few burns.
fn braves(hp: i64, most: i64) -> bool {
    2 * hp >= most && hp >= BURNS
}

/// Where `who` may land that is to jump to `spot`: there, or the nearest of `others` about it with no ground that hurts; None, the ways found anew, where all of it hurts. (But for a fire that
/// burns out, by one hale enough: Gale was let out of the room of the burning inn's beam by no jump, its far side being on fire, and hopped about in it for half a minute, offered spots on his
/// own side of the gap, while the others waited for him in the burning hall: "character just standing there taking fire damage", the user, 2026-12-26.)
pub(crate) fn landing(player: &mut Player, who: &str, spot: Pos, others: Vec<Pos>) -> Result<Option<Pos>, BridgeError> {
    if let Some(end) = NARROWS.into_iter().find(|end| flat_distance(*end, spot) <= BY_ITS_END && (end[1] - spot[1]).abs() <= FLAMES.2) {
        return beyond_the_narrows(player, who, end).map(Some);
    }
    let about = others.into_iter().filter(|at| flat_distance(*at, spot) <= ABOUT);
    let places: Vec<(String, Pos)> = std::iter::once(spot).chain(about).take(LANDING.1).map(|at| (who.to_string(), at)).collect();
    let hurts = super::dangerous_within(player, &places, LANDING.0)?;
    let clear = places.iter().zip(&hurts).find(|(_, hurts)| !**hurts).map(|((_, at), _)| *at);
    match clear {
        Some(at) if flat_distance(at, spot) > 0.1 => log_info!(LOG, "{who} does not jump to {spot:.1?}, where the ground hurts: to {at:.1?} instead"),
        Some(_) => {}
        None => {
            let lava = player.state.level.as_deref().is_some_and(|level| molten(level, spot));
            if !lava && player.bridge.hitpoints(who)?.zip(player.bridge.max_hitpoints(who)?).is_some_and(|(hp, most)| braves(hp, most)) {
                log_info!(LOG, "{who} jumps to {spot:.1?} through what burns there, and on");
                return Ok(Some(spot));
            }
            log_info!(LOG, "no jump for {who} to {spot:.1?}: the ground there hurts, and all about it");
            player.travel.chart.missed_jump(&[spot], false);
            player.travel.chart.forget_way();
        }
    }
    Ok(clear)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lava_is_kept_off_until_the_game_calls_it_safe() {
        let (hall, by_it, far) = ([-629.0, 12.0, 306.0], [-640.0, 12.0, 306.0], [-560.0, -5.0, 240.0]);
        let mut lava = Lava::default();
        assert!(lava.learn(&[hall, by_it], vec![hall]), "news");
        assert!(!lava.learn(&[hall, by_it], vec![hall]), "known");
        assert!(lava.learn(&[far], vec![far]));
        assert_eq!(lava.kept().count(), 2, "what was not asked about again stays");
        assert!(!lava.learn(&[hall, by_it], Vec::new()));
        assert_eq!(lava.kept().map(|(at, _)| at).collect::<Vec<_>>(), [far]);
    }

    #[test]
    fn what_burns_after_a_fight_is_doubted_till_it_has_burnt_out() {
        let fire = [-570.0, -1.0, 274.0];
        let mut lava = Lava { looked: Some((fire, Instant::now())), ..Lava::default() };
        lava.learn(&[fire], vec![fire]);
        assert!(!lava.doubted() && lava.looked.is_some(), "no fight: lava");
        lava.fought();
        assert!(lava.doubted() && lava.looked.is_none(), "looked at afresh");
        assert!(!lava.burnt_out());
        lava.fought = Instant::now().checked_sub(BURNT_OUT);
        assert!(!lava.doubted() && lava.burnt_out() && !lava.burnt_out(), "told once");
    }

    #[test]
    fn one_hale_enough_lands_in_a_fire() {
        assert!(braves(40, 57), "Gale in the burning inn");
        assert!(!braves(20, 57) && !braves(12, 18), "no more than half, or too little for a few burns");
    }

    #[test]
    fn the_flames_on_the_way_to_the_monks_amulet_shut_nothing() {
        assert!(only_flames([-600.25, -8.1, 217.75]), "on the way itself");
        assert!(!only_flames([-600.25, -8.1, 220.75]), "three metres beside it: it may be lava");
        assert!(!only_flames([-592.5, -6.0, 218.0]), "what is jumped over");
        assert!(NARROWS.iter().all(|end| only_flames(*end) && berth(*end) < BERTH.1), "where one jumps and lands");
    }

    #[test]
    fn one_after_the_other_lands_beyond_the_lava() {
        assert_eq!(along(NARROWS[1], 0.0), NARROWS[1]);
        let on = along(NARROWS[1], 1.1);
        assert!((flat_distance(on, NARROWS[1]) - 1.1).abs() < 0.01 && on[0] < NARROWS[1][0], "on, away from the jump: {on:?}");
        assert!(NARROWS.iter().all(|end| only_flames(along(*end, 2.0))), "on ground that is never lava");
    }

    #[test]
    fn it_lies_in_grymforge() {
        assert!(molten("WLD_Main_A", [-629.0, 12.0, 306.0]), "where Wyll died");
        assert!(!molten("WLD_Main_A", [-90.0, 37.0, 613.0]), "Waukeen's Rest burns, and burns out");
        assert!(!molten("SCL_Main_A", [-629.0, 12.0, 306.0]));
    }
}
