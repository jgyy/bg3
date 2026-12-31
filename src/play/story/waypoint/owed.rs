//! What lies near is done before the party travels by the map for what lies far, and the party is not taken back by the map to
//! the waypoint it has just left. (The user, 2026-12-18: "check for all unnecessary waypoint usage". Forty-four journeys that day,
//! five of them in seven minutes; one to the goblins' camp for the owlbear's cub a minute after the party had come to Grymforge to
//! explore it, the exploring then walking the camp's roofs, and back to Grymforge by the map a quarter of an hour later.)
//!
//! A side matter a journey by the map is wanted for is owed that journey: the line goes on past it with what is near (the
//! objectives of the ground the party stands on, its exploring and hunting), and the side matters owed are taken up, the first
//! of them first, once nothing but them is left, or before the line's next step of the main story (which may lead out of the
//! land for good). A journey made, from wherever and for whatever, has every side matter weighed afresh from where it sets the
//! party down: those then near are walked to, those far owed again. So the far ones are gone to together, once.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::LOG;
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::story::sides;
use crate::play::story::walkthrough::{Goal, Objective};
use crate::play::story::Story;
use crate::play::{Player, Step};

/// How long a side matter waits for its journey before it is weighed again from where the party stands then.
const OWED_HOLDS: Duration = Duration::from_secs(600);
/// How long a side matter waits for its journey at most, weighed again or not: then it is gone to (what is out in the world may not
/// wait for ever: a rest or two of the exploring's, and it may be gone).
const OWED_MOST: Duration = Duration::from_secs(1800);
/// How long a side matter waits for its journey while the party explores: none. (Exploring has no end while any spot of the land is unseen,
/// and a quest step is worth far more experience than a place seen: the party walked the whole wild country for scraps, 2026-12-19,
/// "characters are still roaming around not levelling up", with the quest steps of Grymforge owed. So what is owed goes first, before the
/// pass of a land begins and never in the middle of it: a pass given way to after 45 s was a map explored "a bit", left, and come back to,
/// the user, 2026-12-19: "for all acts the bot always like to explore new maps a bit before leaving".)
pub(crate) const EXPLORE_YIELDS: Duration = Duration::from_secs(0);
/// How long after a journey the party is not taken back by the map to the waypoint it left, but for what the story cannot go on
/// without or what is owed ("never back to the waypoint just left within a few minutes", the user's ask of 2026-12-18).
pub(super) const BACK_AFTER: Duration = Duration::from_secs(300);
/// How near the spot a journey began the nearest waypoint must stand to be the one the party left, in metres (the land's own
/// pockets aside: see `super::APART`).
const LEFT_NEAR: f64 = 500.0;

/// How far from where a side matter was put off the party must have come for it to be weighed afresh, in metres.
const COME_AWAY: f64 = 200.0;

/// How near a target lies, along the ground and in height, for a journey by the map to it to be doubted in the moments after a talk or a use, in metres. (The mirror before the necromancer's lab
/// swung open a third of a second after the notes in the room behind it had been put off as a journey away: the party climbed out of the cellar, and walked 300 m back, 2026-12-28.)
const BESIDE: (f64, f64) = (50.0, 8.0);
/// How soon after a talk or a use what it opens may open still.
const OPENS_IN: Duration = Duration::from_secs(5);

/// The side matters owed a journey by the map, and the waypoint last left.
#[derive(Debug, Clone, Default)]
pub(crate) struct Owed {
    /// the side matters a journey is owed to: the waypoint it would be made to, since when, and where the party stood then
    marks: BTreeMap<&'static str, (String, Instant, Pos)>,
    /// the side matter whose journey is made now, nothing near being left
    released: Option<&'static str>,
    /// the well paid step whose journey has leave whatever other is made before it
    pressing: Option<&'static str>,
    /// when each side matter was first put off, kept over journeys until its journey is given leave
    first: BTreeMap<&'static str, Instant>,
    /// the waypoints left by the journeys of late (the one nearest where each began, and the one the journey before had set the
    /// party down at), each with when
    left: Vec<(String, Instant)>,
    /// the waypoint the last journey went to
    went: Option<String>,
    /// the side matters given up for want of a way while the game barred travel by the map: taken up again once it does no more
    barred: Vec<&'static str>,
}

impl Owed {
    /// Whether the side matter `name` waits for its journey by the map.
    pub(crate) fn owes(&self, name: &str) -> bool {
        self.marks.get(name).is_some_and(|(_, since, _)| since.elapsed() < OWED_HOLDS) && !self.overdue(name)
    }

    /// Whether the side matter `name` has waited for its journey [`OWED_MOST`] and more.
    pub(super) fn overdue(&self, name: &str) -> bool {
        self.first.get(name).is_some_and(|since| since.elapsed() >= OWED_MOST)
    }

    /// Whether the side matter `name` has been put off for `least` and more.
    pub(crate) fn waited(&self, name: &str, least: Duration) -> bool {
        self.first.get(name).is_some_and(|since| since.elapsed() >= least)
    }

    /// Whether the side matter `name` has had its journey given leave: nothing near is left, or the main story goes on next.
    pub(super) fn released(&self, name: &str) -> bool {
        self.released == Some(name) || self.pressing == Some(name)
    }

    /// Gives the side matter `name` leave to have its journey made; whether that is new.
    pub(crate) fn release(&mut self, name: &'static str) -> bool {
        self.first.remove(name);
        self.released.replace(name) != Some(name)
    }

    /// Gives the well paid step `name` leave for its journey, until another is given it. (The leave alone was gone with the journey that brought the party together again after Lae'zel's leap over the
    /// lava, and the forge she had leapt to was left for a flower a land away, 2026-12-29.)
    pub(crate) fn press(&mut self, name: &'static str) {
        self.pressing = Some(name);
        self.release(name);
    }

    /// The side matters that wait for a journey by the map now.
    pub(crate) fn waiting(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.marks.keys().copied().filter(|name| self.owes(name))
    }

    /// Owes `name` a journey to `place`, weighed from `here`; whether it was not owed one before.
    pub(super) fn mark(&mut self, name: &'static str, place: &str, here: Pos) -> bool {
        self.first.entry(name).or_insert_with(Instant::now);
        let new = !self.owes(name);
        if new {
            self.marks.insert(name, (place.to_string(), Instant::now(), here));
        }
        new
    }

    /// Which of two side matters owed a journey has it first: `held`, unless the waypoint `o` is owed one to is wanted by more of them. (The line's first had the party off to the
    /// grove for a healer's thanks, with eight steps of Grymforge owed and the duergar there the experience it was short of, 2026-12-23.)
    pub(crate) fn busier(&self, held: Option<&'static Objective>, o: &'static Objective) -> Option<&'static Objective> {
        let wanted = |o: &Objective| self.marks.get(o.name).map_or(0, |(place, ..)| self.marks.iter().filter(|(name, (to, ..))| to == place && self.owes(name)).count());
        held.filter(|held| wanted(held) >= wanted(o)).or(Some(o))
    }

    /// Notes a journey to the waypoint `to`, begun from about the waypoint `from` (None: none near): what is owed is weighed afresh
    /// from where it sets the party down, and the waypoints it leaves (`from`, and where the journey before set the party down: the
    /// party walked from the goblins' camp to the temple's ruins, went to the Overgrown Ruins by the map, and back to the camp two
    /// minutes later, 2026-12-18) are not gone back to at once.
    pub(super) fn journeyed(&mut self, from: Option<String>, to: &str) {
        self.marks.clear();
        self.released = None;
        self.left.retain(|(name, at)| at.elapsed() < BACK_AFTER && name != to);
        for left in [from, self.went.replace(to.to_string())].into_iter().flatten().filter(|left| left != to) {
            self.left.push((left, Instant::now()));
        }
    }

    /// Lets go of what was put off a good way from `here`, the party having walked or come through a passage since: it may lie near now. (Weighed inside the submersible, from where no way
    /// leads on foot, the hag's cellar by the very docks was put off for ten minutes, the party climbing out beside it, 2026-12-28.)
    fn come_to(&mut self, here: Pos) {
        self.marks.retain(|_, (_, _, at)| flat_distance(*at, here) < COME_AWAY);
    }

    /// Whether the waypoint `place` is one the party left by the map a moment ago.
    pub(super) fn just_left(&self, place: &str) -> bool {
        self.left.iter().any(|(left, at)| left == place && at.elapsed() < BACK_AFTER)
    }

    /// Forgets it (a game loaded: the party stands where the save has it), but for the side matter whose journey had leave: what sent the party there does so still. (Forgotten, the way to
    /// the kuo-toa's cove was put off after each fall on it, and the party went to the goblins' camp by the map for a hunt and straight back, 2026-12-27.)
    pub(super) fn loaded(&mut self) {
        *self = Self { released: self.released, pressing: self.pressing, ..Self::default() };
    }
}

/// Whether `o` is to wait now for its journey by the map, had it one to make.
pub(super) fn waits(player: &Player, o: &Objective) -> bool {
    may_wait(o) && put_off_now(player, o)
}

/// Whether nothing keeps `o` from being put off now: no branch played, no leave given it already, no burning inn to see to.
fn put_off_now(player: &Player, o: &Objective) -> bool {
    player.branches.under.is_none() && !player.story.waypoints.owed.released(o.name) && !player.story.holding_inn.0
}

/// Whether `o`, done once and for good, waits all the same while it would have somebody fetched from the camp first. (Wyll was fetched in Lae'zel's place for the submersible with the House of
/// Grief still ahead: the fight with Viconia was lost without her, and two more changes were made, 2026-12-31.)
fn waits_for_its_company(o: &Objective) -> bool {
    o.once && !o.with.is_empty() && may_wait(&Objective { once: false, ..*o })
}

/// How lately a journey to a waypoint counts as the one made for the side matter now found cut off.
const JOURNEY_LATELY: Duration = Duration::from_secs(120);

impl Story {
    /// Gives up a side matter that no way leads to, looked at afresh: one the party journeyed to a moment ago is given up for nothing (the
    /// journey was made to the waypoint nearest it, and no walk leads on from there: it was journeyed to three times in one sweep and
    /// left each time, Sovereign Spaw's refuge, 2026-12-19), any other as it was. Where the game bars travel by the map just now, it is given up only for as long.
    pub(crate) fn give_up_cut_off(&mut self, name: &'static str) {
        if self.waypoints.nowhere.is_some() {
            self.waypoints.owed.barred.push(name);
            self.give_up(name);
        } else if self.waypoints.journeyed_within(JOURNEY_LATELY) {
            self.give_up_for_nothing(name);
        } else {
            self.give_up(name);
        }
    }
}

/// Takes up again what was given up while the game barred travel by the map, once it bars it no more. (Come over the bridge for the pigeons, the clown, Raphael and Mamzell the party stood in the
/// fortress, which nobody leaves by the map while Gortash lives: all five were given up within ten seconds, and it would have come back for them another day, 2026-12-30.)
fn bar_lifted(player: &mut Player) {
    if player.story.waypoints.owed.barred.is_empty() {
        return;
    }
    super::let_go(player);
    if player.story.waypoints.nowhere.is_none() {
        for name in std::mem::take(&mut player.story.waypoints.owed.barred) {
            log_info!(LOG, "{name}: travel by the map is to be had again: taken up again");
            player.story.given_up.remove(name);
        }
    }
}

/// Has what was put off elsewhere weighed afresh, now that `host` stands where it stands (see [`Owed::come_to`]).
pub(crate) fn come_to(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    bar_lifted(player);
    crate::play::story::chart::passages::came_open(player);
    if !player.story.waypoints.owed.marks.is_empty() {
        if let Some(here) = player.bridge.position(host)? {
            player.story.waypoints.owed.come_to(here);
        }
    }
    Ok(())
}

/// Puts `o` off, whose target `bound` is come to from the waypoint `place`: the step.
pub(super) fn put_off(player: &mut Player, host: &str, o: &Objective, bound: &str, place: &str) -> Result<Step, BridgeError> {
    let here = player.bridge.position(host)?.unwrap_or_default();
    let beside = player.bridge.position(bound)?.is_some_and(|at| flat_distance(at, here) < BESIDE.0 && (at[1] - here[1]).abs() < BESIDE.1);
    let just_now = |at: Option<Instant>| at.is_some_and(|at| at.elapsed() < OPENS_IN);
    if beside && (just_now(player.story.dialog_seen) || just_now(player.story.used_at)) {
        player.story.reach_asked = None;
        crate::play::story::chart::passages::gaps_for_one_cut_off(player);
        return Ok(Step::Waited(format!("{}: right here, and no way there yet: what was just done may open one", o.name)));
    }
    if player.story.waypoints.owed.mark(o.name, place, here) {
        log_info!(LOG, "{}: {bound} is a journey away (by {place}): owed, what lies near goes first", o.name);
    }
    // (Weighed again when it is taken up again: else the walk was ordered, a long one, with no journey weighed.)
    player.story.reach_asked = None;
    Ok(Step::Acted(format!("{}: put off till what lies near is done", o.name)))
}

/// Puts `o` off before anybody is fetched from the camp for it, where it is a journey away and what lies near goes first: the step, or None where it is gone about now. (Jaheira was fetched
/// for the Guild's stand in Gale's place, the stand was put off as a journey away the moment the party was out of the camp, and to the camp it went again, 2026-12-28.)
pub(in crate::play::story) fn before_the_company(player: &mut Player, host: &str, o: &Objective) -> Result<Option<Step>, BridgeError> {
    if player.travel.solo || !o.unseen.is_empty() || !waits(player, o) && !(waits_for_its_company(o) && put_off_now(player, o)) {
        return Ok(None);
    }
    let bound = sides::bound_anew(player, host, o)?;
    // (The way is weighed again by whoever goes.)
    player.story.reach_asked = None;
    let Some(bound) = bound else { return Ok(None) };
    Ok(match super::reach(player, host, &bound, o.optional)? {
        super::Reach::Travel(place) => Some(put_off(player, host, o, &bound, &place)?),
        super::Reach::Walk | super::Reach::Nowhere => None,
    })
}

/// Whether `o` is a side matter that waits for its journey by the map while anything near is left: not what holds the party, nor a
/// journey itself, a night's rest, nor what is done once and for good or lost once the party leaves.
pub(super) fn may_wait(o: &Objective) -> bool {
    o.optional && !o.held && !o.once && !o.stays && !matches!(o.goal, Goal::Travel(_) | Goal::Nights)
}

/// Whether `o` is a step of the main story, before which whatever is owed a journey is gone to: it may lead out of the land for good.
/// Exploring, hunting and shopping are not: they go on where the party stands.
pub(crate) fn main_story(o: &Objective) -> bool {
    !o.optional && !matches!(o.goal, Goal::Explore | Goal::Hunt | Goal::Shop(_) | Goal::Prizes)
}

/// The waypoint of `places` nearest `from`, where one stands within [`LEFT_NEAR`]: the one a journey begun at `from` leaves.
pub(super) fn nearest_waypoint(places: &BTreeMap<String, Pos>, from: Pos) -> Option<String> {
    places.iter().map(|(name, at)| (flat_distance(*at, from), name)).filter(|(d, _)| *d <= LEFT_NEAR).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, name)| name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::story::walkthrough::MAIN_LINE;

    /// Where the party stands in these tests as it puts something off.
    const HERE: Pos = [100.0, 0.0, 100.0];

    #[test]
    fn a_well_paid_step_keeps_its_leave_over_a_journey_for_something_else() {
        let mut owed = Owed::default();
        owed.press("the mould");
        owed.journeyed(None, "Grymforge");
        assert!(owed.released("the mould") && !owed.released("a flower"));
        owed.press("the ore");
        assert!(!owed.released("the mould"), "until another has it");
    }

    #[test]
    fn what_was_put_off_elsewhere_is_weighed_afresh() {
        // (The submersible lies 1.2 km from the docks on the level's map.)
        let mut owed = Owed::default();
        owed.mark("end Auntie Ethel", "Lower City Central Wall", HERE);
        owed.come_to([180.0, 0.0, 150.0]);
        assert!(owed.owes("end Auntie Ethel"), "a stroll about the place changes nothing");
        owed.come_to([1300.0, 0.0, 100.0]);
        assert!(!owed.owes("end Auntie Ethel"));
    }

    #[test]
    fn a_side_matter_owed_waits_until_a_journey_is_made() {
        let mut owed = Owed::default();
        assert!(owed.mark("ask the owlbear's cub to the camp from the goblins' pen", "Goblin Camp", HERE), "owed anew");
        assert!(!owed.mark("ask the owlbear's cub to the camp from the goblins' pen", "Goblin Camp", HERE), "owed already");
        assert!(owed.owes("ask the owlbear's cub to the camp from the goblins' pen") && !owed.owes("recruit Karlach"));
        assert!(owed.release("ask the owlbear's cub to the camp from the goblins' pen") && !owed.release("ask the owlbear's cub to the camp from the goblins' pen"));
        assert!(owed.released("ask the owlbear's cub to the camp from the goblins' pen"));
        owed.journeyed(Some("Underdark - Grymforge".into()), "Goblin Camp");
        assert!(!owed.owes("ask the owlbear's cub to the camp from the goblins' pen"), "weighed afresh where the party is set down");
        assert!(!owed.released("ask the owlbear's cub to the camp from the goblins' pen"));
        assert!(owed.just_left("Underdark - Grymforge") && !owed.just_left("Goblin Camp"), "the waypoint left is not gone back to at once");
        owed.release("recruit Karlach");
        owed.loaded();
        assert!(!owed.just_left("Underdark - Grymforge") && owed.released("recruit Karlach"), "leave given outlasts a load");
    }

    #[test]
    fn the_journey_that_serves_the_most_is_made_first() {
        let step = |name: &str| MAIN_LINE.iter().find(|o| o.name == name).unwrap_or_else(|| panic!("{name}: no step of the line"));
        let (thanks, cave_in, offer) = (step("take the healer Nettie's thanks"), step("break the cave-in over Nere"), step("take up the duergar elder's offer"));
        let mut owed = Owed::default();
        owed.mark(thanks.name, "Emerald Grove Environs", HERE);
        owed.mark(cave_in.name, "Underdark - Grymforge", HERE);
        let first = |owed: &Owed| [thanks, cave_in, offer].into_iter().filter(|o| owed.owes(o.name)).fold(None, |held, o| owed.busier(held, o)).map(|o| o.name);
        assert_eq!(first(&owed), Some(thanks.name), "one each: the line's first");
        owed.mark(offer.name, "Underdark - Grymforge", HERE);
        assert_eq!(first(&owed), Some(cave_in.name), "two at one place, and of those the line's first");
        assert_eq!(first(&Owed::default()), None);
    }

    #[test]
    fn the_waypoint_a_journey_set_the_party_down_at_is_left_by_the_next() {
        // 21:17 to the goblins' camp, a walk to the temple's ruins, 21:18 to the Overgrown Ruins (none near where it began).
        let mut owed = Owed::default();
        owed.journeyed(Some("Roadside Cliffs".into()), "Goblin Camp");
        owed.journeyed(None, "Overgrown Ruins");
        assert!(owed.just_left("Goblin Camp"), "not back to the camp two minutes later");
        assert!(owed.just_left("Roadside Cliffs") && !owed.just_left("Overgrown Ruins"));
        owed.journeyed(Some("Overgrown Ruins".into()), "Roadside Cliffs");
        assert!(!owed.just_left("Roadside Cliffs"), "the one gone to is no longer one left");
    }

    #[test]
    fn the_waypoint_left_is_the_one_nearest_where_the_journey_began() {
        let places = BTreeMap::from([("Underdark - Grymforge".to_string(), [-646.0, 5.0, 383.0]), ("Goblin Camp".to_string(), [-75.0, 11.0, 446.0])]);
        assert_eq!(nearest_waypoint(&places, [-641.0, 0.0, 409.0]).as_deref(), Some("Underdark - Grymforge"));
        assert_eq!(nearest_waypoint(&places, [-60.0, 10.0, 420.0]).as_deref(), Some("Goblin Camp"));
        assert_eq!(nearest_waypoint(&places, [2000.0, 0.0, 2000.0]), None, "none near: no waypoint was left");
    }

    #[test]
    fn side_matters_wait_and_the_main_story_does_not() {
        let named = |name: &str| MAIN_LINE.iter().find(|o| o.name == name).copied();
        let Some(cub) = named("ask the owlbear's cub to the camp from the goblins' pen") else { return };
        assert!(may_wait(&cub) && !main_story(&cub));
        let dive = MAIN_LINE.iter().find(|o| o.name == "take the submersible to the Iron Throne").expect("the objective");
        assert!(!may_wait(dive) && waits_for_its_company(dive) && !waits_for_its_company(&cub), "nobody is fetched for it while other things are left near by");
        if let Some(explore) = named("explore Grymforge and the far shore") {
            assert!(!may_wait(&explore) && !main_story(&explore), "exploring goes on where the party stands");
        }
        assert!(MAIN_LINE.iter().filter(|o| o.optional).all(|o| !main_story(o)));
        assert!(MAIN_LINE.iter().filter(|o| matches!(o.goal, Goal::Travel(_) | Goal::Nights)).all(|o| !may_wait(o)), "a journey or a night is never put off");
    }
}
