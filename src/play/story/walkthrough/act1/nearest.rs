//! Which of the first act's side matters is taken up next, the first time over its land: the first of the shortest round through them all, not the first the line names.
//!
//! The line names them place by place, and one that opened late (the courier's dog, out in the forest, once the party was of the forest's level) or that was written down
//! later stands before what lies at the party's feet: from the grove to the dog and back to the grove's healer, two hundred metres each way ("a lot of back and forth fix
//! it, i want overall exploration to be as efficient as possible", and "character kept going back and forth fix it", the user, 2026-12-23). So of all that can be done
//! before the main story's next step the nearest is done first; what the line names later in the same place still waits for what it names before, and so does a step that
//! builds on one done elsewhere ([`AFTER`]). And while the land is explored or hunted over, a step of any quest a short walk off is done as the party comes by.

use std::time::{Duration, Instant};

use super::super::progress::{done, farming, flag_set, legs, open, rounds};
use super::super::{gone, urge, Done, Goal, Ground, Objective, MAIN_LINE};
use super::side::forge::ACROSS;
use super::side::underdark::{FOR_THE_TOWER, TAKEN_BY};
use super::{after, fights::unfought, kids, side, LEADERS_DEAD};
use crate::bridge::osi::{flat_distance, Pos};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::story::gear::forge::HAMMER;
use crate::play::story::{chart, explore, roster, target, waypoint};
use crate::play::Player;
use crate::{log_debug, log_info};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.story");

/// The land whose side matters are taken by their nearness.
pub(in crate::play::story::walkthrough) const LAND: &str = "WLD_Main_A";
/// How near one another two steps are of one place, in metres: there they are done in the line's order.
const ONE_PLACE: f64 = 60.0;
/// How far above or below one another two steps are still of one place, in metres: a cellar is a place of its own. (The smith's was left for the journal in the house above it with the infernal
/// iron still in its chest, and gone down into again for that, 2026-12-24.)
const ONE_STOREY: f64 = 8.0;
/// How long a walk a step is done for by the way while the land is explored or hunted over, in metres.
const BY_THE_WAY: f64 = 90.0;
/// How often such steps are looked for.
const LOOKED_FOR: Duration = Duration::from_secs(6);
/// How far off a step that has only now come open may be for the exploring under way to be left for it, in metres: farther ones wait for its end.
const WORTH_LEAVING: f64 = 200.0;
/// How long the finding that all of them are farther holds, and how long a choice made does while it is not taken up.
const HOLDS: Duration = Duration::from_secs(20);

/// The step that ends the beams at the Selûnite outpost, which every way down into the Underdark comes out at, and how far about it, in metres, it goes before all else. (The
/// party went by it for the myconids' trader: shot at, it left by the map, and that quest was given up and eleven more put off, 2026-12-23.)
const BEAMS: (&str, f64) = ("break the moonstone of the Selûnite outpost", 100.0);

/// The steps that build on another done elsewhere, which no flag of the story asks for: each with the one it comes after.
const AFTER: [(&str, &str); 34] = [
    // (Doni opens his hatch to whoever names the Dragon's Lair, which the boy saved from the harpies tells of: asked before him he only stared, was given up, and Mol was never met, 2026-12-26.)
    ("ask Doni for the Dragon's Lair", "hear the boy the harpies sang to"),
    ("go down Doni's hatch", "ask Doni for the Dragon's Lair"),
    ("meet Mol in the children's hideout", "go down Doni's hatch"),
    ("take the story the rescued boy wrote", "meet Mol in the children's hideout"),
    // (Meli hides the locket in the hideout once she got away with it, and Mattis has no trick left for the children's friend.)
    (kids::MELI_HELPED, kids::BARTH_JOINED),
    ("go down Doni's hatch", kids::MELI_HELPED),
    ("meet Mol in the children's hideout", kids::TRICK_SEEN),
    (kids::STASH_EMPTIED, "go down Doni's hatch"),
    ("climb out of the children's hideout", kids::STASH_EMPTIED),
    // (Nettie lets the party into the library the jar stands in, and minds a hand on it before.)
    ("take the parasite from the druids' library", "tell the healer Nettie of the parasite"),
    ("denounce Kagha before the druids", "find the shadow druids' letter in the swamp"),
    ("open Jergal's tomb", "put down the crypt's skeletons"),
    ("go to Volo's cage", "talk Volo's guard into giving him up"),
    ("see Volo out of his cage", "go to Volo's cage"),
    ("stand bare before the pain priest's strokes", "agree to the pain priest's penance"),
    ("take Zevlor's reward for the goblin hunt", "hear Halsin out in the grove"),
    ("slay the owlbear in its cave", "enter the owlbear's cave"),
    ("take the blacksmith's apprentice's plans from the cellar", "take the masterwork cellar's key"),
    ("take the infernal iron from the smith's cellar", "take the masterwork cellar's key"),
    ("unmask BOOOAL at the kuo-toa's altar and put the false god down", "climb down the cragged rock into the kuo-toa's cove"),
    ("sail on to the duergar's shore", "sail out on the Underdark's dark lake"),
    // (One visit to the furnace, with the bark and the blade: the bark alone was set into it, and the blade lay in the depths under the village yet, 2026-12-28.)
    (super::masterwork::FORGED, "take the plain greatsword from the spiders' depths"),
    // (The way up stands two metres from where the way down ends: left at once, the hag 322 m on never seen, 2026-12-27.)
    ("leave the hag's lair for the teahouse", "face Auntie Ethel in her lair"),
    // (The elder's duergar fight Nere at the party's side once his offer is taken; with the rubble the nearer of the two it was broken first, and four of the party stood against Nere's
    // men and the elder's, eleven of them, 2026-12-23.)
    ("break the cave-in over Nere", "take up the duergar elder's offer"),
    ("break the cave-in over Nere", "talk the runaway gnome Philomeen out of her runepowder"),
    (after::PUT_OUT_THE_EYE, "take up the duergar elder's offer"),
    ("step over the lava to the Ancient Forge's waypoint", "break the cave-in over Nere"),
    // (The Arcane Tower from without to its foot: each turret before what it looks down on, the mushrooms on the way down to the garden, and the bloom for the generator there.)
    ("shoot down the turret by the Arcane Tower's entrance", "shoot down the turret on the way to the Arcane Tower"),
    ("shoot down the first turret in the Arcane Tower's hall", "shoot down the turret by the Arcane Tower's entrance"),
    ("shoot down the second turret in the Arcane Tower's hall", "shoot down the first turret in the Arcane Tower's hall"),
    ("pick the Tongue of Madness on the Arcane Tower's first floor", "shoot down the second turret in the Arcane Tower's hall"),
    ("pick the Timmask spore on the Arcane Tower's first floor", "shoot down the second turret in the Arcane Tower's hall"),
    ("take a Sussur bloom from the Arcane Tower's garden", "pick the Timmask spore on the Arcane Tower's first floor"),
    ("take the other Sussur bloom from the Arcane Tower's garden", "pick the Timmask spore on the Arcane Tower's first floor"),
];

/// The like, where the one before is waited for only as long as it can be done: with the rubble down the duergar draw, so Thrinn has had her boots back before (where the party has them), and the
/// eye is out (where the elder asked for it).
const AFTER_WHERE_OPEN: [(&str, &str); 3] =
    [("break the cave-in over Nere", side::forge::BOOTS_BACK), ("break the cave-in over Nere", after::PUT_OUT_THE_EYE), (after::PUT_OUT_THE_EYE, side::forge::BOOTS_BACK)];

/// The steps of the main story over the land's surface that nothing hangs on when they are done: in a campaign played for its quests they are taken up by their nearness as the side matters
/// are. (The windmill's gnome cut the side matters in two: from the grove to the windmill, back to the grove for a squirrel, and out again to the crypt, 1,400 m, "still quite a lot of wasted
/// walking fix it", the user, 2026-12-24.)
const LOOSE: [&str; 5] = ["free the tiefling child the druids hold", "stop the windmill", "free the gnome from the windmill", "strike down the false paladins at the tollhouse", "recruit Karlach"];

/// The side matters of the land's surface that the line names after the goblins' camp or the Underdark: in such a campaign one round goes through them and those before the camp together.
const AHEAD: [&[Objective]; 7] = [after::A, after::C1, side::cellar::LINE, side::boosters::LINE, side::hidden::forest::LINE, side::zhent::LINE, side::hag::LINE];

/// The step of the line those are done before: the last of the growing for the goblins' camp.
const CAMP_AHEAD: &str = "grow to level 4 for the goblin camp";

/// The level the party is to have for what the areas' own levels do not tell of: the goblins and ogres of the Blighted Village, the owlbear and its mate, the phase spiders with their matriarch,
/// and the hag, whose lair is gone down into once, for the fight with her.
/// The trader in the goblins' yard waits for the level the camp itself is gone to at: with 119 gold and 380 experience short of it, 420 m were to be walked there and back for a shop the party
/// passes by an hour later ("so close to level 4 be efficient in farming the remaining exp", the user, 2026-12-26).
/// (The owlbear at level 3, its cave's own level: a party of level 3 that puts ten goblins down in five rounds is a match for it, and it is well paid.)
const RIPE: [(&str, i64); 8] = [
    (after::GNOLLS, 3),
    ("buy from the goblin camp's trader", 4),
    ("go down behind the teahouse's fireplace", 5),
    (after::BLIGHTED_HUNT, 3),
    ("enter the owlbear's cave", 3),
    ("slay the owlbear in its cave", 3),
    (after::DOWN_THE_WELL, 4),
    (after::DOWN_AGAIN, 4),
];

/// Whether the party of the campaign is of the level `o` asks (see [`RIPE`]).
fn ripe(level: i64, o: &Objective) -> bool {
    !RIPE.iter().any(|(name, asks)| *name == o.name && level < *asks)
}

/// The steps of `level` in the order they are gone through, each with its place in the line: the line's own, but for a campaign played for its quests, which has those of [`AHEAD`] moved up.
pub(in crate::play::story::walkthrough) fn ordered(player: &Player, level: &str) -> Vec<(usize, &'static Objective)> {
    let line = MAIN_LINE.iter().enumerate().filter(|(_, o)| o.level == level);
    if let Some(round) = rounds::over(player.story.lead, level).filter(|_| !farming(player, level)) {
        return round.ordered(line.collect());
    }
    if !player.story.lead.quests || level != LAND || farming(player, LAND) {
        return line.collect();
    }
    moved_up(line.filter(|(_, o)| ripe(player.story.lead.level, o)).collect())
}

/// The land's `line` with the steps of [`AHEAD`] that have a place of their own moved up before the goblins' camp.
fn moved_up(line: Vec<(usize, &'static Objective)>) -> Vec<(usize, &'static Objective)> {
    let named = |name: &str| AHEAD.iter().any(|part| part.iter().any(|m| m.name == name));
    let before_it = |name: &str| line.iter().take_while(|(_, o)| o.name != CAMP_AHEAD).any(|(_, o)| o.name == name);
    // (Zevlor's reward stands among them, and builds on the druid who is freed in the camp.)
    let builds_later = |name: &str| AFTER.iter().any(|(step, before)| *step == name && !named(before) && !before_it(before));
    let ahead: Vec<&str> =
        line.iter().map(|(_, o)| *o).filter(|o| has_a_place(o) && !matches!(o.goal, Goal::Shop(_) | Goal::Prizes) && named(o.name) && !builds_later(o.name)).map(|o| o.name).collect();
    let camp = line.iter().position(|(_, o)| o.name == CAMP_AHEAD).unwrap_or(line.len());
    let (moved, mut rest): (Vec<_>, Vec<_>) = line.into_iter().enumerate().partition(|(at, (_, o))| *at > camp && ahead.contains(&o.name));
    let at = rest.iter().position(|(at, _)| *at == camp).unwrap_or(rest.len());
    rest.splice(at..at, moved);
    let mut line: Vec<(usize, &'static Objective)> = rest.into_iter().map(|(_, step)| step).collect();
    // (The village's goblins and ogres are fought before the land is hunted over: from their very street the party went 420 m for four bandits at the chapel, 2026-12-24.)
    let of = |line: &[(usize, &'static Objective)], name: &str| line.iter().position(|(_, o)| o.name == name);
    if let (Some(hunt), Some(wide)) = (of(&line, after::BLIGHTED_HUNT), of(&line, WIDE_HUNT)) {
        if hunt > wide {
            let village = line.remove(hunt);
            line.insert(wide, village);
        }
    }
    line
}

/// The first of the hunts over the whole of the land.
const WIDE_HUNT: &str = "hunt down what is left in the wild country";

/// Whether `o` is done in one place of its own: a quest's step, a trader, or the hunt of a place the party is in already (the spiders' depths, gone down into for it).
fn has_a_place(o: &Objective) -> bool {
    // (The Ancient Forge is worked where it stands, and the others join whoever stepped over to it at once.)
    hunted_here(o).is_some() || o.goal == Goal::Forge || o.name == ACROSS || !matches!(o.goal, Goal::Explore | Goal::Hunt | Goal::Travel(_) | Goal::Nights | Goal::Busk | Goal::Forge | Goal::Camp(_))
}

/// What the hunt `o` of one place is about: what the party has to stand by already, or the middle of its ground.
fn hunted_here(o: &Objective) -> Option<&'static str> {
    match (o.goal, o.needs, o.ground) {
        (Goal::Hunt, Some(Done::Near(what, _)), _) => Some(what),
        (Goal::Hunt, _, Ground::Around(what, _)) => Some(what),
        _ => None,
    }
}

/// What was found of the steps about, kept from one look to the next.
#[derive(Debug, Clone, Default)]
pub(crate) struct Nearness {
    /// the step done by the way now
    by_the_way: Option<&'static str>,
    /// when steps to do by the way were last looked for
    looked: Option<Instant>,
    /// the step last chosen as the nearest, and when
    pub(crate) chosen: Option<(&'static str, Instant)>,
    /// whether the step last chosen was chosen in the camp, from where no walk leads to any: the choice is made again outside it
    in_camp: bool,
    /// whether the next choice is made with nothing held to that was chosen in the camp
    pub(crate) afresh: bool,
    /// the steps no way led to that were looked at for a jump held against the ways (see [`unbarred`])
    unbarred: std::collections::BTreeSet<&'static str>,
    /// when all the steps that came open were last found too far off to leave the exploring for
    pub(crate) far_off: Option<Instant>,
    /// when no walk was last found to lead to any step, where the host stood, and the step taken up for want of one
    none_led: Option<(Instant, Pos, Option<&'static str>)>,
    /// whether the walks asked for now are those to steps yet to be chosen (the story's steps go into ground no roaming leads to)
    pub(crate) choosing: bool,
    /// the walks between the steps, as far as they are known
    pub(in crate::play::story) legs: legs::Legs,
    /// the steps of the round last planned, in its order
    pub(in crate::play::story) ahead: Vec<&'static Objective>,
}

/// Whether `o` is a side matter with a place of its own, taken up by its nearness: a quest's step or a trader. (Exploring, hunting, resting and journeys are none.)
pub(in crate::play::story::walkthrough) fn gathers(player: &Player, o: &Objective) -> bool {
    if let Some(round) = rounds::over(player.story.lead, o.level) {
        return round.stops_at(o) && !farming(player, o.level);
    }
    o.level == LAND && (o.optional || player.story.lead.quests && LOOSE.contains(&o.name)) && has_a_place(o) && (hunted_here(o).is_none() || player.story.lead.quests) && !farming(player, LAND)
}

/// Whether the land is roamed in `o`: explored or hunted over.
fn roams(o: &Objective) -> bool {
    matches!(o.goal, Goal::Explore | Goal::Hunt)
}

/// Where each of `steps` is done, where it is told: its target, or the first of its traders; of a gap stepped over, the near side.
fn places(player: &Player, steps: &[&'static Objective]) -> Result<Vec<Option<Pos>>, BridgeError> {
    let named = |o: &'static Objective| match o.goal {
        Goal::Shop(traders) => traders.first().copied(),
        Goal::Vanish(_) => None,
        Goal::Forge => Some(HAMMER),
        _ => target(&o.goal).or(hunted_here(o)),
    };
    let named: Vec<Option<&str>> = steps.iter().map(|o| named(o).map(chart::stood_by)).collect();
    let mut found = player.bridge.positions(&named.iter().flatten().copied().collect::<Vec<_>>())?.into_iter();
    let at = named.iter().map(|name| name.and_then(|_| found.next().flatten()));
    Ok(at.zip(steps).map(|(at, o)| if let Goal::Vanish(gap) = o.goal { Some(gap.from) } else { at }).collect())
}

/// How near its place the walk to a step may end, in metres: what is to be broken may be metres wide, and is struck from its edge.
fn reach(o: &Objective) -> f64 {
    match o.goal {
        Goal::Attack(_) => STRUCK_FROM,
        Goal::Reach(_, within) => within.max(chart::THERE),
        _ => chart::THERE,
    }
}

/// See [`reach`]: the way to the cave-in over Nere ends 6.4 m from its middle.
const STRUCK_FROM: f64 = 10.0;

/// Which of the steps (their places in the line's order) may be taken up first: those no step named before them in the line is done near by.
fn first_of_their_place(places: &[Option<Pos>]) -> Vec<usize> {
    (0..places.len()).filter(|&k| !places[..k].iter().any(|before| one_place(before, &places[k]))).collect()
}

/// Whether both are of one place: near each other, and on one storey.
fn one_place(a: &Option<Pos>, b: &Option<Pos>) -> bool {
    matches!((a, b), (Some(a), Some(b)) if flat_distance(*a, *b) <= ONE_PLACE && (a[1] - b[1]).abs() <= ONE_STOREY)
}

/// By how much nearer a talk of one place is to be than the one named first there, in metres, to be held first.
const NEARER_TALK: f64 = 10.0;

/// The `firsts` of their places, each that is a talk (`talks`) changed for the talk of its place nearest to `here` where that is much the nearer: neither waits for the other, or it would not be
/// free. (The party had traded with Blurg and stood three metres from him, went 54 m to the myconids' sovereign, and came back the same way to have its word with Blurg, 2026-12-28.)
fn talks_at_hand(firsts: Vec<usize>, places: &[Option<Pos>], talks: &[bool], here: Pos) -> Vec<usize> {
    let off = |k: usize| places[k].map_or(f64::MAX, |at| flat_distance(here, at));
    let mut out: Vec<usize> = Vec::new();
    for k in firsts {
        let nearer = (0..places.len()).filter(|&j| talks[k] && talks[j] && one_place(&places[k], &places[j]) && off(j) + NEARER_TALK < off(k)).min_by(|&a, &b| off(a).total_cmp(&off(b)));
        let k = nearer.unwrap_or(k);
        if !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

/// Whether `o` waits for a step it builds on (see [`AFTER`]) that is neither done nor given up.
fn builds_on(player: &mut Player, host: &str, o: &Objective) -> Result<bool, BridgeError> {
    for (_, before) in AFTER.iter().chain(rounds::ROUNDS.iter().flat_map(|round| round.after)).filter(|(step, _)| *step == o.name) {
        let Some(before) = MAIN_LINE.iter().find(|m| m.name == *before) else { continue };
        if !player.story.given_up.contains_key(before.name) && !done(player, host, before.level, before)? {
            return Ok(true);
        }
    }
    for (_, before) in AFTER_WHERE_OPEN.iter().filter(|(step, _)| *step == o.name) {
        let Some(before) = MAIN_LINE.iter().find(|m| m.name == *before) else { continue };
        if !player.story.given_up.contains_key(before.name) && open(player, host, before.level, before)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The flags `done` turns on.
fn flags(done: &Done) -> Vec<&'static str> {
    match done {
        Done::Flag(flag) | Done::Unset(flag) | Done::On(flag, _) => vec![flag],
        Done::Either(a, b) | Done::Both(a, b) => [flags(a), flags(b)].concat(),
        _ => Vec::new(),
    }
}

/// Whether `next` goes on with what `last` began: it waits for a flag that `last` was to set, or picks up what the thing it broke held.
fn goes_on(last: &Objective, next: &Objective) -> bool {
    let begun = flags(&last.done);
    let broken = matches!((last.goal, next.needs), (Goal::Attack(a), Some(Done::Destroyed(b))) if a == *b);
    last.name != next.name && (broken || next.needs.is_some_and(|needs| flags(needs).iter().any(|flag| begun.contains(flag))))
}

/// How far off the main story's next step is at hand, and how far the nearest side matter has to be for that step to go before it, in metres. (At the gate of the goblins' camp, its guards down,
/// the party would have gone 550 m back to the Risen Road and come the same way again, 2026-12-26: "try to be more efficient in roaming around", the user.)
const MAIN_AT_HAND: (f64, f64) = (200.0, 300.0);

/// Whether the main story's next step, `to_it` metres off, goes before the `nearest` side matter there is (see [`MAIN_AT_HAND`]).
fn at_hand(to_it: f64, nearest: Option<f64>) -> bool {
    to_it <= MAIN_AT_HAND.0 && nearest.is_none_or(|walk| walk >= MAIN_AT_HAND.1)
}

/// Whether `next` is what `last`, a way into some place, was gone through for: the step after it in the line. (Down the hatch of the barn at Waukeen's Rest for the Zhentarim's hideout, and
/// up again at once for a fight 400 m off, the hideout's wardrobe 20 m away, 2026-12-26: "try to be more efficient in roaming around", the user.)
fn leads_to(last: &Objective, next: &Objective) -> bool {
    gone::after(last).is_some_and(|o| o.name == next.name)
}

/// About how long the walk between two stops is, by the walks from the walker to each and the line between them: no longer than by way of the walker, and no shorter than one of
/// the walks is longer than the other. (Two halls of the land, joined by a door, lie a kilometre apart on the map: the line alone tells nothing there.)
fn between(a: (f64, Pos), b: (f64, Pos)) -> f64 {
    (a.0 + b.0).min((a.0 - b.0).abs().max(flat_distance(a.1, b.1) * WINDING))
}

/// How much longer a walk is than the line it follows, about.
const WINDING: f64 = 1.25;

/// The round of `stops` (how long a walk each is from the walker, and where it lies) that is the shortest walk through all of them and on to `then`: their places in it, by the walks
/// between them that are `known`, else about. (The nearest first
/// each time leaves behind what lies a little farther on the other side, and the way back for it is the longest of all: "try to make the playthrough more efficient less wasted
/// walking around", the user, 2026-12-24.)
fn round(stops: &[(f64, Pos)], then: Option<(f64, Pos)>, known: &dyn Fn(Pos, Pos) -> Option<f64>) -> Vec<usize> {
    let walk = |a: (f64, Pos), b: (f64, Pos)| known(a.1, b.1).unwrap_or_else(|| between(a, b));
    let apart: Vec<Vec<f64>> = stops.iter().map(|a| stops.iter().map(|b| walk(*a, *b)).collect()).collect();
    let on: Vec<f64> = stops.iter().map(|a| then.map_or(0.0, |then| walk(*a, then))).collect();
    let step = |a: Option<usize>, b: usize| a.map_or(stops[b].0, |a| apart[a][b]);
    let length = |order: &[usize]| order.iter().enumerate().map(|(i, &b)| step(i.checked_sub(1).map(|a| order[a]), b)).sum::<f64>() + order.last().map_or(0.0, |&last| on[last]);
    // (The nearest first, to begin with.)
    let (mut left, mut order): (Vec<usize>, Vec<usize>) = ((0..stops.len()).collect(), Vec::new());
    while let Some(at) = (0..left.len()).min_by(|&a, &b| step(order.last().copied(), left[a]).total_cmp(&step(order.last().copied(), left[b]))) {
        order.push(left.remove(at));
    }
    // (Then a stretch of it turned about, or moved elsewhere, for as long as that makes it shorter.)
    let mut best = length(&order);
    for _ in 0..ROUNDS {
        let mut shorter: Option<(f64, Vec<usize>)> = None;
        for a in 0..order.len() {
            for b in a..order.len() {
                let mut turned = order.clone();
                turned[a..=b].reverse();
                let mut tries = vec![turned];
                let mut rest = order.clone();
                let stretch: Vec<usize> = rest.drain(a..=b).collect();
                for at in 0..=rest.len() {
                    let mut moved = rest.clone();
                    moved.splice(at..at, stretch.iter().copied());
                    tries.push(moved);
                }
                for tried in tries {
                    let l = length(&tried);
                    if l < shorter.as_ref().map_or(best, |(least, _)| *least) - SHORTER {
                        shorter = Some((l, tried));
                    }
                }
            }
        }
        let Some((l, better)) = shorter else { break };
        (best, order) = (l, better);
    }
    // (The walks between the stops are rough guesses: what lies at hand goes first where the round is hardly longer for it. With a sword 52 m off, the party was sent 957 m to the
    // clown's head first, a way out and back whenever it is made, 2026-12-25.)
    let nearest = (0..stops.len()).min_by(|&a, &b| stops[a].0.total_cmp(&stops[b].0));
    if let Some(at_hand) = nearest.filter(|&k| order.first().is_some_and(|&first| stops[first].0 > (stops[k].0 * AT_HAND).max(FAR_FIRST))) {
        let sooner: Vec<usize> = std::iter::once(at_hand).chain(order.iter().copied().filter(|&k| k != at_hand)).collect();
        if length(&sooner) <= best * ROUGH {
            return sooner;
        }
    }
    order
}

/// How many times as far off as the nearest stop the first of a round may be before the nearest is asked after.
const AT_HAND: f64 = 3.0;
/// How far off the first of a round is at the least, in metres, for the nearest to be asked after.
const FAR_FIRST: f64 = 200.0;
/// How many times as long a round may be that begins with what is at hand.
const ROUGH: f64 = 1.08;

/// How many times a round is made shorter at the most, and by how many metres each time at the least.
const ROUNDS: usize = 40;
/// See [`ROUNDS`].
const SHORTER: f64 = 5.0;
/// How many stops a round is made of at the most: the nearest of them.
const STOPS: usize = 24;

/// How long a walk it is for `host` from `from` to each of `spots`, where steps yet to be chosen are done (None where no walk leads there).
fn walks_to(player: &mut Player, host: &str, from: Pos, spots: &[(Pos, f64)]) -> Result<Vec<Option<f64>>, BridgeError> {
    player.story.explore.nearness.choosing = true;
    let walks = legs::walks(player, host, from, spots);
    player.story.explore.nearness.choosing = false;
    walks
}

/// The first of the round through all of the `candidates` (their places in the line, and the steps) that wait for no other, and how long a walk it is: the one under way where it
/// is one of them, or what goes on here with what was just done. (In a campaign played for its quests one side of the ground at a time: with the way under the goblins' temple open the
/// party went down into the Underdark for a sword, its beams on it, while Halsin, Zevlor and Dammon waited in the grove, and would have come down once more after them, 2026-12-24.) Where no walk leads to any, the nearest by the line, if one no walk leads to is to be tried (`anyhow`), else none. The round ends towards `then`,
/// the main story's next step.
pub(in crate::play::story::walkthrough) fn nearest(
    player: &mut Player,
    host: &str,
    candidates: &[(usize, &'static Objective)],
    then: Option<&'static Objective>,
    anyhow: bool,
) -> Result<Option<(&'static Objective, f64)>, BridgeError> {
    let among = |name: &str| candidates.iter().find(|(_, o)| o.name == name).map(|(_, o)| *o);
    if let Some(beams) = among(BEAMS.0) {
        let what: Vec<&str> = [host].into_iter().chain(target(&beams.goal)).collect();
        if matches!(player.bridge.positions(&what)?[..], [Some(from), Some(at)] if flat_distance(from, at) <= BEAMS.1) {
            return Ok(Some((beams, 0.0)));
        }
    }
    // (See `by_the_way`: a bloom taken is brought to the tower next, whatever is nearer or under way.)
    if let Some(tower) = among(FOR_THE_TOWER) {
        if player.story.current().is_none_or(|o| o.name != tower.name) {
            log_info!(LOG, "{}: a bloom is in a pack, and nobody casts beside it: before the {} other steps that can be done now", tower.name, candidates.len() - 1);
        }
        return Ok(Some((tower, 0.0)));
    }
    if let Some(join) = among(ACROSS) {
        return Ok(Some((join, 0.0)));
    }
    // (What the camp was come to for is seen through: no walk leads to anything from there, the first by the line was taken instead, and the party left the camp again without Jaheira, for
    // whom it had come, to come back for her a moment later: seven times in a minute and a half, 2026-12-28.)
    if let Some(same) = roster::in_camp_for(player, host).and_then(among) {
        return Ok(Some((same, 0.0)));
    }
    // (Not what was chosen in the camp, where no walk leads to any: Halsin told of Art Cullagh there, the party walked off to the battlefield from the inn Art lies in, 2026-12-25.)
    let afresh = std::mem::take(&mut player.story.explore.nearness.afresh);
    let chosen = player.story.explore.nearness.chosen.filter(|(_, at)| !afresh && at.elapsed() < HOLDS).map(|(name, _)| name);
    let under_way = player.story.current().filter(|_| !afresh);
    if let Some(same) = under_way.and_then(|o| among(o.name)).or_else(|| chosen.and_then(among)) {
        return Ok(Some((same, 0.0)));
    }
    let here = player.bridge.position(host)?;
    if let Some((_, _, step)) = none_led(player, host, here).filter(|_| !anyhow && !afresh) {
        match step.map(among) {
            None => return Ok(None),
            Some(Some(o)) => return Ok(Some((o, f64::MAX))),
            Some(None) => (),
        }
    }
    let mut free: Vec<&'static Objective> = Vec::new();
    for (_, o) in candidates {
        if !builds_on(player, host, o)? {
            free.push(o);
        }
    }
    let lead = player.story.lead;
    if lead.quests && player.state.level.as_deref() == Some(LAND) && free.iter().any(|o| !after::waits_to_pay_more(o.name, lead.level)) {
        free.retain(|o| !after::waits_to_pay_more(o.name, lead.level));
    }
    let places = places(player, &free)?;
    let talks: Vec<bool> = free.iter().map(|o| o.optional && matches!(o.goal, Goal::Talk(_))).collect();
    let firsts = first_of_their_place(&places);
    let firsts = here.map_or_else(|| firsts.clone(), |here| talks_at_hand(firsts.clone(), &places, &talks, here));
    let placed: Vec<(&'static Objective, Pos)> = firsts.into_iter().filter_map(|k| Some((free[k], places[k]?))).collect();
    let onward = then.map_or(Ok(None), |then| self::places(player, &[then]).map(|at| at.first().copied().flatten()))?;
    let spots: Vec<(Pos, f64)> = placed.iter().map(|(o, at)| (*at, reach(o))).chain(onward.map(|at| (at, then.map_or(chart::THERE, reach)))).collect();
    let mut walks = match here {
        Some(from) => walks_to(player, host, from, &spots)?,
        None => Vec::new(),
    };
    if let Some(from) = here.filter(|_| !walks.is_empty() && walks.iter().all(Option::is_none)) {
        if chart::unpen(player, from) {
            walks = walks_to(player, host, from, &spots)?;
        }
    }
    let off = |at: Pos| here.map_or(f64::MAX, |here| flat_distance(here, at));
    // (What goes on here with the step just done is not left for later, though no walk leads there yet: the healer Nettie was still on her way to open her library's door when the
    // party left for the next quest, 235 m off, to come back a quarter of an hour later, 2026-12-24.)
    if let Some(last) = player.story.current() {
        let near = |k: &usize| (goes_on(last, free[*k]) || leads_to(last, free[*k])) && places[*k].map_or(matches!(free[*k].goal, Goal::Take(_)), |at| off(at) <= ONE_PLACE);
        if let Some(k) = (0..free.len()).find(near) {
            log_info!(LOG, "{}: it goes on here with \"{}\": before the {} other steps that can be done now", free[k].name, last.name, candidates.len() - 1);
            player.story.explore.nearness.chosen = Some((free[k].name, Instant::now()));
            return Ok(Some((free[k], places[k].map_or(0.0, off))));
        }
    }
    let onward = onward.and_then(|at| walks.get(placed.len()).copied().flatten().map(|walk| (walk, at)));
    let out_of_reach: Vec<&str> = placed.iter().zip(&walks).filter(|(_, walk)| walk.is_none()).map(|((o, _), _)| o.name).collect();
    if !out_of_reach.is_empty() {
        log_info!(LOG, "no walk leads now to: {}", out_of_reach.join(", "));
    }
    if after::waits_in_vain(player, here, &out_of_reach)? {
        return nearest(player, host, candidates, then, anyhow);
    }
    let mut reached: Vec<(&'static Objective, f64, Pos)> = placed.iter().zip(walks).filter_map(|((o, at), walk)| walk.map(|walk| (*o, walk, *at))).collect();
    reached.sort_by(|a, b| a.1.total_cmp(&b.1));
    if player.story.lead.quests && player.state.level.as_deref() == Some(LAND) {
        let below = |at: Pos| explore::areas::beneath(player, LAND, at);
        let down = here.is_some_and(below);
        let across = reached.iter().filter(|(_, _, at)| below(*at) != down).count();
        if across > 0 && (across < reached.len() || then.is_some()) {
            reached.retain(|(_, _, at)| below(*at) == down);
            log_info!(LOG, "{across} steps {} wait till what is left on this side of the ground is done", if down { "above" } else { "in the Underdark" });
        }
        if reached.is_empty() && then.is_some() && !anyhow {
            return Ok(None);
        }
    }
    let walks = |name: &str| reached.iter().find(|(o, ..)| o.name == name).map(|(_, walk, _)| *walk);
    if let Some(paid) = well_paid(player, &free, &walks, reached.first().map(|(_, walk, _)| *walk)) {
        return Ok(Some((paid, 0.0)));
    }
    // (The lake is crossed once, with this shore done: fifty metres off, the raft was the second stop of a round whose others all lay behind it, 2026-12-25.)
    if reached.iter().any(|(o, ..)| o.name != OVER_THE_LAKE) {
        reached.retain(|(o, ..)| o.name != OVER_THE_LAKE);
    }
    let nearest_of_all = reached.first().map(|(_, walk, _)| *walk);
    let fights = player.story.lead.quests && player.story.lead.level < FIGHTS_FIRST.0 && reached.iter().any(|(o, ..)| FIGHTS_FIRST.1.contains(&o.name));
    if fights {
        reached.retain(|(o, ..)| FIGHTS_FIRST.1.contains(&o.name));
    }
    reached.truncate(STOPS);
    let stops: Vec<(f64, Pos)> = reached.iter().map(|(_, walk, at)| (*walk, *at)).collect();
    let planned = round(&stops, onward, &|a, b| player.story.explore.nearness.legs.between(a, b));
    player.story.explore.nearness.legs.round = planned.iter().map(|&k| reached[k].2).collect();
    player.story.explore.nearness.ahead = planned.iter().map(|&k| reached[k].0).collect();
    if planned.len() > 1 {
        let told: Vec<String> = planned.iter().map(|&k| format!("{} ({:.0} m)", reached[k].0.name, reached[k].1)).collect();
        log_info!(LOG, "the round ahead: {}", told.join(", "));
    }
    // (Nor is the main story's next step, at the party's feet, walked away from for what lies far off: that is come by on the next way, or by the map.)
    if let Some((next, to_it)) = then.zip(onward).filter(|(next, _)| !anyhow && !roams(next) && !next.done.leaves()) {
        if at_hand(to_it.0, reached.first().map(|(_, walk, _)| *walk)) {
            log_info!(LOG, "{}: at hand, a walk of {:.0} m, and all else is far off: the main story goes on first", next.name, to_it.0);
            return Ok(None);
        }
    }
    let best = planned.first().map(|&k| (reached[k].0, reached[k].1));
    // (With nothing left at the party's feet the fight has leave for its journey: four of them were put off behind the errands one after another, a thousand points short of the last level,
    // 2026-12-29.)
    if let Some((fight, walk)) = best.filter(|(_, walk)| fights && pays_first(Some(*walk), nearest_of_all)) {
        log_debug!(LOG, "{}: {walk:.0} m off, it has leave for a journey by the map", fight.name);
        player.story.waypoints.owed.press(fight.name);
    }
    // (Nor is what no walk leads to gone for before a way opens: 450 m back from the goblins' camp for a prayer sheet in the owlbear's cave, whose mouth is a step of its own, 2026-12-24.)
    if best.is_none() && !anyhow {
        let placeless = (0..free.len()).find(|&k| places[k].is_none()).map(|k| free[k]);
        player.story.explore.nearness.none_led = here.map(|at| (Instant::now(), at, placeless.map(|o| o.name)));
        return Ok(placeless.map(|o| (o, f64::MAX)));
    }
    let by_the_line = || placed.iter().min_by(|a, b| off(a.1).total_cmp(&off(b.1))).map(|(o, _)| *o);
    let (o, walk) = best.unwrap_or_else(|| (by_the_line().or(free.first().copied()).unwrap_or(candidates[0].1), f64::MAX));
    if candidates.len() > 1 {
        let nearest = stops.iter().map(|(walk, _)| *walk).fold(f64::MAX, f64::min);
        let told = match () {
            () if walk == f64::MAX => "the nearest by the line, with no walk to any".to_string(),
            () if walk > nearest => format!("the first of the shortest round, a walk of {walk:.0} m (the nearest: {nearest:.0} m)"),
            () => format!("the nearest, a walk of {walk:.0} m"),
        };
        log_info!(LOG, "{}: {told}, of the {} steps that can be done now", o.name, candidates.len());
    }
    log_debug!(LOG, "all that can be done now: {}", candidates.iter().map(|(_, o)| o.name).collect::<Vec<_>>().join("; "));
    player.story.explore.nearness.chosen = Some((o.name, Instant::now()));
    Ok(Some((o, walk)))
}

/// How long the finding that no walk leads to any step holds, and how long in the camp, from where none ever does; and how far the host goes for it to be made again, in metres.
const NONE_LED: (Duration, Duration, f64) = (Duration::from_secs(2), HOLDS, 15.0);

/// That finding, while it holds for the host at `here`. (Made anew at every step, four and five times a second, it took most of the time of a night in the camp, 2026-12-27.)
fn none_led(player: &Player, host: &str, here: Option<Pos>) -> Option<(Instant, Pos, Option<&'static str>)> {
    let holds = if player.state.in_camp(host) { NONE_LED.1 } else { NONE_LED.0 };
    player.story.explore.nearness.none_led.filter(|(at, spot, _)| at.elapsed() < holds && here.is_some_and(|here| flat_distance(here, *spot) <= NONE_LED.2))
}

/// The level till which the Lower City's fights go before its errands, and those a party of the level before it can win: the sahuagin on the beach (some 1,400 points), the ambush in the park, the
/// spirits about Oskar, the hag's spy among the survivors, the mob about Volo, and Mystic Carrion raised again. ("getting close to level 11 faster farm the exp thanks" and, 2,400 points short of
/// the twelfth, "so close gogo fast farm it", the user, 2026-12-27.)
const FIGHTS_FIRST: (i64, [&str; 14]) = (
    12,
    [
        "break the jar with Carrion's heart",
        "lay Mystic Carrion to rest for good",
        "show the pass before the Counting House's vaults",
        "beat the guards of the Counting House's vaults",
        "face the sahuagin on the Strand's beach",
        "walk into the Bhaalists' ambush in Bloomridge Park",
        "look for Oskar at Lady Jannath's estate",
        "quell what has hold of Oskar",
        "meet the hag's survivors at Old Garlow's Place",
        "break the doll that hexes Mayrina",
        "strike down the hag's spy",
        "free Volo from the mob at the docks",
        // (Talked down, he pays for himself and all his grease, some four thousand points for one answer; the Bhaalists stand a hundred metres on in the same sewers.)
        "talk Aelis Siryasius down in the sewers",
        "stop the Bhaalists who shoot at refugees",
    ],
);

/// The fights worth more experience than whatever lies nearer, the best paid first, each with the level of the party it is asked of: Grym alone is worth seven hundred and fifty points ("so close to
/// level 6 fast earn exp", the user, 2026-12-25), the goblins' camp with its leaders dead and their temple's last guards seven hundred, and the gnolls the last of the third level. The toll collector of Reithwin pays 1,160.
const WELL_PAID: [(&str, i64); 5] = [("face the toll collector of Reithwin", 7), (side::forge::CASTS, 5), (unfought::CAMP_LEFT, 4), (unfought::TEMPLE_LEFT, 4), (after::GNOLLS, 3)];

/// The steps on the way to the best paid fights of the depths, Nere's and Grym's, the farthest along first, for a party of the fifth level that wants the sixth: gone to before what lies as near or
/// farther, once nothing is left at the party's feet (see [`AT_ITS_FEET`]). ("getting close to level 6 faster level up", the user, 2026-12-29: a round of errands lay before both.)
const TO_THE_PAID: (i64, [&str; 6]) = (
    5,
    [
        "break the mithral vein by the Ancient Forge",
        "take the mace's mould by the Ancient Forge",
        "step over the lava to the Ancient Forge's waypoint",
        "break the cave-in over Nere",
        "take up the duergar elder's offer",
        "talk the runaway gnome Philomeen out of her runepowder",
    ],
);
/// How long a walk what lies at the party's feet is at the most, in metres: that is not left behind, to be come back for.
const AT_ITS_FEET: f64 = 150.0;

/// Whether a step that leads to a well paid fight, a walk of `to_it` metres off (None: only the map leads there), is taken up with the `nearest` of all steps so far off.
fn pays_first(to_it: Option<f64>, nearest: Option<f64>) -> bool {
    to_it.is_some_and(|walk| walk <= AT_ITS_FEET) || nearest.is_none_or(|walk| walk > AT_ITS_FEET)
}

/// The best paid fight that can be had now among the steps `free` to be taken up, or what leads to it (by the `walks` to them, and that to the `nearest` of all); it has leave for its journey by
/// the map.
fn well_paid(player: &mut Player, free: &[&'static Objective], walks: &dyn Fn(&str) -> Option<f64>, nearest: Option<f64>) -> Option<&'static Objective> {
    let lead = player.story.lead;
    if !lead.quests {
        return None;
    }
    let among = |name: &str| free.iter().find(|o| o.name == name);
    let fight = WELL_PAID.iter().filter(|(_, level)| lead.level >= *level).find_map(|(name, _)| among(name));
    let leading = || TO_THE_PAID.1.iter().filter(|_| lead.level == TO_THE_PAID.0).find_map(|name| among(name).filter(|_| pays_first(walks(name), nearest)));
    let paid = fight.or_else(leading)?;
    log_info!(LOG, "{}: the best paid of the {} steps that can be done now, gone to before the nearest", paid.name, free.len());
    player.story.waypoints.owed.press(paid.name);
    player.story.explore.nearness.chosen = Some((paid.name, Instant::now()));
    Some(paid)
}

/// Where no walk leads from here to any of the `candidates`: the one a journey by the map is made for, which has leave for it. It is the nearest to the waypoint that the most of them lie
/// about, on this side of the ground first, so that one journey does for all of those. (With a moonstone broken in the Underdark the party went off over 1,700 spots of the land not seen yet,
/// while Nere, the gnomes, the masks and the forge waited in Grymforge and the hag in her house, each no walk but one short journey away, 2026-12-25: "there are a lot of wasted movements".)
fn by_the_map(player: &mut Player, host: &str, candidates: &[(usize, &'static Objective)]) -> Result<Option<&'static Objective>, BridgeError> {
    if !player.story.lead.quests || player.state.in_camp(host) || player.state.in_combat() {
        return Ok(None);
    }
    let mut free: Vec<&'static Objective> = Vec::new();
    for (_, o) in candidates {
        if !builds_on(player, host, o)? {
            free.push(o);
        }
    }
    let placed: Vec<(&'static Objective, (Pos, f64))> = free.iter().zip(places(player, &free)?).filter_map(|(o, at)| Some((*o, (at?, reach(o))))).collect();
    let spots: Vec<(Pos, f64)> = placed.iter().map(|(_, spot)| *spot).collect();
    let mut ways = waypoint::nearest_within_each(player, host, &spots)?;
    if unbarred(player, host, &placed.iter().zip(&ways).filter(|(_, way)| way.is_none()).map(|((o, spot), _)| (o.name, *spot)).collect::<Vec<_>>())? {
        ways = waypoint::nearest_within_each(player, host, &spots)?;
    }
    let ways: Vec<(&'static Objective, String, f64)> = placed.iter().zip(ways).filter_map(|((o, _), way)| way.map(|(place, walk)| (*o, place, walk))).collect();
    let land = player.state.level.clone().unwrap_or_default();
    let below = |at: Pos| explore::areas::beneath(player, &land, at);
    let here = player.bridge.position(host)?.map(below);
    let this_side = |place: &str| player.story.waypoints.places.get(place).is_some_and(|at| Some(below(*at)) == here);
    let ranked: Vec<(bool, f64)> = ways.iter().map(|(_, place, walk)| (this_side(place), *walk)).collect();
    let Some(k) = waypoint::first_by_the_map(&ways.iter().zip(&ranked).map(|((_, place, _), (side, walk))| (place.as_str(), *side, *walk)).collect::<Vec<_>>()) else { return Ok(None) };
    let (step, place, walk) = &ways[k];
    let about: Vec<&str> = ways.iter().filter(|(_, at, _)| at == place).map(|(o, ..)| o.name).collect();
    log_info!(LOG, "no walk leads from here to what is left: by the map to {place}, for {} ({walk:.0} m from it first: {})", about.join(", "), step.name);
    player.story.waypoints.owed.release(step.name);
    player.story.explore.nearness.chosen = Some((step.name, Instant::now()));
    Ok(Some(*step))
}

/// Whether a way was opened to one of the steps `cut` off (each with its place) by letting go of the jumps held against the ways: looked for once a run for each of them, for a jump the game
/// refuses again is held against them again.
fn unbarred(player: &mut Player, host: &str, cut: &[(&'static str, (Pos, f64))]) -> Result<bool, BridgeError> {
    let fresh: Vec<(&'static str, (Pos, f64))> = cut.iter().filter(|(name, _)| !player.story.explore.nearness.unbarred.contains(name)).copied().collect();
    if fresh.is_empty() {
        return Ok(false);
    }
    player.story.explore.nearness.unbarred.extend(fresh.iter().map(|(name, _)| *name));
    let froms: Vec<Pos> = player.story.waypoints.shown().map(|(_, at)| at).chain(player.bridge.position(host)?).collect();
    let open = chart::unbar(player, host, &froms, &fresh.iter().map(|(_, spot)| *spot).collect::<Vec<_>>())?;
    let names: Vec<&str> = fresh.iter().zip(open).filter(|(_, open)| *open).map(|((name, _), _)| *name).collect();
    if names.is_empty() {
        return Ok(false);
    }
    log_info!(LOG, "jumps refused or missed once stood alone in the way to: {}: they are tried again", names.join(", "));
    player.story.waypoints.search_anew();
    Ok(true)
}

/// The step that takes the party off to the lake's far shore, and Grymforge.
const OVER_THE_LAKE: &str = "sail out on the Underdark's dark lake";

/// What the names of the grove's folk and things begin with.
const GROVES: &str = "S_DEN_";
/// How far off the grove's side matters are gone back for before the goblins' leaders are dead, in metres.
const BACK_FOR: f64 = 200.0;

/// Whether `o` is a side matter of the grove, which the main story comes back to with the goblins' leaders dead.
fn of_the_grove(o: &Objective) -> bool {
    let what = if let Goal::Shop(traders) = o.goal { traders.first().copied() } else { target(&o.goal) };
    o.optional && what.is_some_and(|what| what.starts_with(GROVES))
}

/// The `candidates` without those of the grove where the party has left it: the way leads back there once the goblins' leaders are dead, and what is left in it is done then. (From the
/// Blighted Village it went the 480 m back for a hay stack, to come the same way out again, 2026-12-24.)
fn not_come_back_for(player: &mut Player, host: &str, candidates: &[(usize, &'static Objective)]) -> Result<Vec<(usize, &'static Objective)>, BridgeError> {
    let waiting: Vec<&'static Objective> = candidates.iter().map(|(_, o)| *o).filter(|o| of_the_grove(o)).collect();
    if !player.story.lead.quests || waiting.is_empty() || flag_set(player, host, LEADERS_DEAD)? {
        return Ok(candidates.to_vec());
    }
    let Some(here) = player.bridge.position(host)? else { return Ok(candidates.to_vec()) };
    let current = player.story.current().map(|o| o.name);
    let far: Vec<&str> =
        waiting.iter().zip(places(player, &waiting)?).filter(|(o, at)| Some(o.name) != current && at.is_some_and(|at| flat_distance(at, here) > BACK_FOR)).map(|(o, _)| o.name).collect();
    Ok(candidates.iter().filter(|(_, o)| !far.contains(&o.name)).copied().collect())
}

/// The step to take of the `candidates` where the line names no other after them, in its `first` pass or not: in the first none that is only to be gone back to the grove for.
pub(in crate::play::story::walkthrough) fn last(player: &mut Player, host: &str, candidates: &[(usize, &'static Objective)], first: bool) -> Result<Option<&'static Objective>, BridgeError> {
    let near = not_come_back_for(player, host, candidates)?;
    match (near.is_empty(), first) {
        (false, _) => {
            let found = nearest(player, host, &near, None, !(first && player.story.lead.quests))?;
            match found.filter(|(_, walk)| *walk < f64::MAX) {
                Some((step, _)) => Ok(Some(step)),
                None => Ok(by_the_map(player, host, &near)?.or(found.map(|(step, _)| step))),
            }
        }
        (true, false) if !candidates.is_empty() => Ok(nearest(player, host, candidates, None, true)?.map(|(step, _)| step)),
        _ => Ok(None),
    }
}

/// Which of the `candidates` goes before `o`, the next step of the main story: the nearest; none where that step is under way already, and none worth leaving the exploring
/// or the hunt for where `o` is one and all of them lie far off.
pub(in crate::play::story::walkthrough) fn before(
    player: &mut Player,
    host: &str,
    candidates: &[(usize, &'static Objective)],
    o: &'static Objective,
) -> Result<Option<&'static Objective>, BridgeError> {
    let candidates = &not_come_back_for(player, host, candidates)?[..];
    if candidates.is_empty() {
        return Ok(None);
    }
    // (What was taken up in the camp is not under way: no walk leads anywhere from there, and the main story's step was taken for want of a nearer one, 2026-12-24.)
    let in_camp = player.state.in_camp(host);
    let from_camp = std::mem::replace(&mut player.story.explore.nearness.in_camp, in_camp) && !in_camp;
    player.story.explore.nearness.afresh |= from_camp;
    // (Nor is what the party grows by gone to after everything else: the hunt is on till the level is had, and what lies by its way is done as it comes by.)
    let under_way = !player.story.explore.nearness.afresh && player.story.current().is_some_and(|current| current.name == o.name) || super::super::questing::grows_by(player.story.lead, o);
    if !under_way {
        // (Past the first act's land what no walk leads to is tried all the same before the story goes on, as the line has it: a way by the map leads to most of it.)
        // (And before that land is left for good: from the hag's first room no way led to any of thirty quests, and the pass would have been taken with all of them undone, 2026-12-25.)
        let anyhow = !player.story.lead.quests || o.level != LAND || o.done.leaves();
        let found = nearest(player, host, candidates, Some(o), anyhow)?;
        // (Before the land is roamed, or left, what a journey by the map leads to is done. The main story's other steps go first: they open the ways.)
        if found.is_none_or(|(_, walk)| walk == f64::MAX) && (roams(o) || o.done.leaves()) {
            if let Some(step) = by_the_map(player, host, candidates)? {
                return Ok(Some(step));
            }
        }
        return Ok(found.map(|(step, _)| step));
    }
    if !roams(o) || player.story.explore.nearness.far_off.is_some_and(|at| at.elapsed() < HOLDS) {
        return Ok(None);
    }
    if let Some((step, _)) = nearest(player, host, candidates, None, true)?.filter(|(_, walk)| *walk <= WORTH_LEAVING) {
        return Ok(Some(step));
    }
    player.story.explore.nearness.far_off = Some(Instant::now());
    player.story.explore.nearness.chosen = None;
    if !super::super::questing::grows_by(player.story.lead, o) {
        return by_the_map(player, host, candidates);
    }
    Ok(None)
}

/// The step of a quest to do by the way while the land is roamed for `o`: one that can be done now a short walk off, wherever the line names it, kept to its end.
pub(in crate::play::story::walkthrough) fn by_the_way(player: &mut Player, host: &str, o: &Objective) -> Result<Option<&'static Objective>, BridgeError> {
    let land = o.level;
    if land != LAND && rounds::over(player.story.lead, land).is_none() || !roams(o) || farming(player, land) {
        return Ok(None);
    }
    let nearness = &mut player.story.explore.nearness;
    let going = nearness.by_the_way.take();
    if going.is_none() && (nearness.looked.is_some_and(|at| at.elapsed() < LOOKED_FOR) || player.state.in_combat()) {
        return Ok(None);
    }
    nearness.looked = Some(Instant::now());
    let Some(from) = player.bridge.position(host)? else { return Ok(None) };
    let level = if player.story.lead.quests { player.story.lead.level } else { i64::MAX };
    let wanted = |o: &&'static Objective| {
        o.level == land
            && going.is_none_or(|name| name == o.name)
            && ripe(level, o)
            && gathers(player, o)
            && !urge::goes_by(player, o)
            && !o.passage
            && !matches!(o.goal, Goal::Shop(_) | Goal::Prizes)
            && !TAKEN_BY.contains(&o.name)
            // (No crossing of the lake in passing: Glut was sent home for it with his colony's matters open and the tower undone, 2026-12-28.)
            && o.name != OVER_THE_LAKE
    };
    let steps: Vec<&'static Objective> =
        MAIN_LINE.iter().filter(wanted).filter(|o| !player.story.given_up.contains_key(o.name) && !player.story.fruitless.contains_key(o.name) && !player.story.waypoints.owed.owes(o.name)).collect();
    // (A bloom in a pack goes to the tower at once, however far that is: nobody casts beside its bearer. One picked in passing was carried into the bulette's fight, 2026-12-25.)
    if let Some(tower) = steps.iter().copied().find(|o| o.name == FOR_THE_TOWER) {
        if open(player, host, land, tower)? {
            if going != Some(tower.name) {
                log_info!(LOG, "{}: a bloom is in a pack, and nobody casts beside it: {} comes first", o.name, tower.name);
            }
            player.story.explore.nearness.by_the_way = Some(tower.name);
            return Ok(Some(tower));
        }
    }
    let mut about: Vec<(&'static Objective, Pos)> = Vec::new();
    for (step, at) in steps.iter().zip(places(player, &steps)?) {
        let Some(at) = at.filter(|at| going.is_some() || flat_distance(*at, from) <= BY_THE_WAY) else { continue };
        let waits = target(&step.goal).map_or(Ok(false), |what| explore::areas::waits(player, land, step.name, &[what]))?;
        // (One gone to is not dropped a few steps from it because the way there leads for a moment off the floor it needs: the wardrobe's, over the flophouse's roof, 2026-12-29.)
        let at_it = going.is_some() && flat_distance(at, from) < ONE_PLACE / 2.0 && !done(player, host, land, step)?;
        if at_it || !waits && open(player, host, land, step)? && !builds_on(player, host, step)? {
            about.push((step, at));
        }
    }
    if about.is_empty() {
        // (The one gone to is done: what goes on from there is looked for at once. The exploring led the party off the flophouse's top floor before its wardrobe was, four times, 2026-12-29.)
        player.story.explore.nearness.looked = player.story.explore.nearness.looked.filter(|_| going.is_none());
        return if going.is_some() { by_the_way(player, host, o) } else { Ok(None) };
    }
    if going.is_some() {
        player.story.explore.nearness.by_the_way = going;
        return Ok(about.first().map(|(step, _)| *step));
    }
    let first: Vec<(&'static Objective, Pos)> = first_of_their_place(&about.iter().map(|(_, at)| Some(*at)).collect::<Vec<_>>()).into_iter().map(|k| about[k]).collect();
    let Some(walks) = chart::walks_within(player, host, from, BY_THE_WAY)? else { return Ok(None) };
    let spots: Vec<(Pos, f64)> = first.iter().map(|(o, at)| (*at, reach(o))).collect();
    let best = first.iter().zip(walks.within(&spots)).filter_map(|((step, _), walk)| walk.map(|walk| (*step, walk))).min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((step, walk)) = best else { return Ok(None) };
    log_info!(LOG, "{}: {} is a walk of {walk:.0} m off: done by the way", o.name, step.name);
    player.story.explore.nearness.by_the_way = Some(step.name);
    Ok(Some(step))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_pays_goes_before_errands_but_not_before_what_is_at_hand() {
        assert!(pays_first(Some(90.0), Some(20.0)) && pays_first(None, Some(400.0)) && !pays_first(None, Some(60.0)));
    }

    #[test]
    fn a_journey_is_made_where_the_most_is_done_on_this_side_first() {
        let ways = [("Teahouse", false, 60.0), ("Grymforge", true, 190.0), ("Grymforge", true, 80.0), ("Colony", true, 45.0), ("Teahouse", false, 50.0), ("Teahouse", false, 90.0)];
        assert_eq!(waypoint::first_by_the_map(&ways), Some(2), "Grymforge, and what lies nearest its waypoint");
        assert_eq!(waypoint::first_by_the_map(&[ways[0], ways[4]]), Some(1));
        assert_eq!(waypoint::first_by_the_map(&[]), None);
    }

    #[test]
    fn every_step_that_builds_on_another_is_named_after_it() {
        let at = |name: &str| MAIN_LINE.iter().position(|o| o.name == name).unwrap_or_else(|| panic!("{name}: no step of the line"));
        for (step, before) in AFTER.into_iter().chain(AFTER_WHERE_OPEN) {
            assert!(MAIN_LINE[at(step)].level == LAND && MAIN_LINE[at(step)].optional, "{step}: a side matter of the land");
            assert!(at(before) < at(step), "{step}: named after {before}");
        }
    }

    #[test]
    fn the_steps_named_here_are_steps_of_the_line() {
        for name in [OVER_THE_LAKE, FOR_THE_TOWER].iter().chain(&TAKEN_BY) {
            assert!(MAIN_LINE.iter().any(|o| o.name == *name), "{name}");
        }
    }

    #[test]
    fn what_is_left_in_the_grove_is_told_from_the_rest() {
        let step = |name: &str| MAIN_LINE.iter().find(|o| o.name == name).unwrap_or_else(|| panic!("{name}: no step of the line"));
        assert!(of_the_grove(step("look in the tiefling camp's hay stack")) && of_the_grove(step("buy from the grove's traders before the goblin camp")));
        assert!(!of_the_grove(step("take the masterwork cellar's key")) && !of_the_grove(step("buy from the goblin camp's trader")));
        assert!(!of_the_grove(step("free the tiefling child the druids hold")), "the main story's own are not put off");
    }

    #[test]
    fn the_land_s_surface_is_gone_round_once_before_the_goblins_camp() {
        let line: Vec<(usize, &'static Objective)> = MAIN_LINE.iter().enumerate().filter(|(_, o)| o.level == LAND).collect();
        let moved = moved_up(line.clone());
        assert_eq!(moved.len(), line.len());
        let at = |name: &str| moved.iter().position(|(_, o)| o.name == name).unwrap_or_else(|| panic!("{name}: no step of the line"));
        let camp = at("enter the goblins' temple");
        for before in [
            "enter the owlbear's cave",
            after::DOWN_THE_WELL,
            after::DEPTHS_HUNT,
            "take the masterwork cellar's key",
            "read the apothecary's ledger on the counter",
            "look at the teahouse's fireplace",
        ] {
            assert!(at(before) < camp, "{before}");
        }
        for after in ["take Zevlor's reward for the goblin hunt", "sail out on the Underdark's dark lake", "buy from the grove's traders before the tieflings leave"] {
            assert!(at(after) > camp, "{after}");
        }
        assert!(moved.iter().all(|(i, o)| MAIN_LINE[*i].name == o.name), "each with its own place in the line");
        assert_eq!(at(after::BLIGHTED_HUNT) + 1, at(WIDE_HUNT), "the village's goblins before the bandits of the whole land");
        assert!(LOOSE.iter().all(|name| line.iter().any(|(_, o)| o.name == *name && !o.optional)) && RIPE.iter().all(|(name, _)| line.iter().any(|(_, o)| o.name == *name)));
        assert!(!ripe(2, moved[at(after::BLIGHTED_HUNT)].1), "sought by a party of the first level off the beach, 2026-12-24");
        assert!(has_a_place(moved[at(after::BLIGHTED_HUNT)].1) && !has_a_place(moved[at(WIDE_HUNT)].1));
        assert!(!ripe(2, moved[at("enter the owlbear's cave")].1) && ripe(3, moved[at("enter the owlbear's cave")].1));
    }

    #[test]
    fn the_round_is_begun_with_what_would_else_be_come_back_for() {
        let stop = |x: f64| (x.abs() * WINDING, [x, 0.0, 0.0]);
        let by_guess = |stops: &[(f64, Pos)], then| round(stops, then, &|_, _| None);
        assert_eq!(by_guess(&[stop(10.0), stop(-12.0), stop(200.0), stop(230.0)], None), [1, 0, 2, 3], "not the nearest, which is on the way back");
        assert_eq!(by_guess(&[stop(10.0), stop(-40.0), stop(30.0)], None), [0, 2, 1], "the near side first where the far one is the end");
        assert_eq!(by_guess(&[stop(10.0), stop(-40.0), stop(30.0)], Some(stop(300.0))), [1, 0, 2], "but the far one first where the way goes on by the other side");
        assert!(by_guess(&[], None).is_empty());
        // (The sword under the Elfsong, the clown's head in the sewers, the graveyard and the docks, on to the murderer's house.)
        let city = [(52.0, [-1200.0, 0.0, 40.0]), (957.0, [-120.0, 0.0, 980.0]), (296.0, [80.0, 0.0, 40.0]), (684.0, [-250.0, 0.0, -230.0])];
        assert_eq!(by_guess(&city, Some((400.0, [-60.0, 0.0, -90.0]))).first(), Some(&0), "what is at hand before a long way out and back");
        // (Two stops side by side on the map, a gorge between them: the farther one is on the way of the third.)
        let gorge = |a: Pos, b: Pos| (a[0] + b[0] == 90.0 || a[0] + b[0] == 60.0).then_some(400.0);
        let stops = [(40.0, [40.0, 0.0, 0.0]), (62.0, [50.0, 0.0, 0.0]), (30.0, [20.0, 0.0, 0.0])];
        assert_ne!(by_guess(&stops, None), round(&stops, None, &gorge), "by the walks, and not by the line");
        // (A hall behind a door, a kilometre off on the map and forty metres by the walk.)
        assert_eq!(between((20.0, [0.0; 3]), (20.0, [-900.0, 0.0, 400.0])), 40.0);
    }

    #[test]
    fn what_pays_twice_as_much_later_waits_for_the_fifth_level() {
        for name in after::PAY_DOUBLE.1 {
            assert!(MAIN_LINE.iter().any(|o| o.name == name && o.level == LAND), "{name}: no step of the land");
            assert!(after::waits_to_pay_more(name, 4) && !after::waits_to_pay_more(name, 5));
        }
        assert!(!after::waits_to_pay_more("recruit Karlach", 1));
    }

    #[test]
    fn what_goes_on_with_a_step_is_known_by_its_flag() {
        let step = |name: &str| MAIN_LINE.iter().find(|o| o.name == name).unwrap_or_else(|| panic!("{name}: no step of the line"));
        assert!(goes_on(step("tell the healer Nettie of the parasite"), step("follow the healer Nettie into her library")));
        assert!(!goes_on(step("tell the healer Nettie of the parasite"), step("ask Doni for the Dragon's Lair")));
        let (hatch, wardrobe) = (step("go down the hatch in the barn at Waukeen's Rest"), step("slide the Zhentarim's wardrobe aside"));
        assert!(leads_to(hatch, wardrobe) && !leads_to(wardrobe, hatch) && !leads_to(hatch, step("strike down the false paladins at the tollhouse")));
    }

    #[test]
    fn what_is_at_hand_goes_before_what_is_far_off() {
        assert!(at_hand(120.0, Some(548.0)), "the goblins' temple before the Zhentarim's hatch");
        assert!(!at_hand(120.0, Some(90.0)), "the owlbear's cub is in the camp itself");
        assert!(!at_hand(405.0, Some(548.0)), "both of them a journey");
        assert!(at_hand(120.0, None));
    }

    #[test]
    fn the_beams_over_the_way_down_are_a_step_with_a_place() {
        let step = MAIN_LINE.iter().find(|o| o.name == BEAMS.0).expect("in the line");
        assert!(step.level == LAND && step.optional && target(&step.goal).is_some());
    }

    #[test]
    fn what_is_done_in_one_place_is_done_in_the_line_s_order() {
        let place = |x: f64| Some([x, 0.0, 0.0]);
        assert_eq!(first_of_their_place(&[place(0.0), place(30.0), place(200.0), None, place(230.0)]), [0, 2, 3], "one of each place, and what has none");
        assert_eq!(first_of_their_place(&[place(0.0), place(50.0), place(100.0)]), [0], "a row of them, each waiting for the one before");
        assert!(first_of_their_place(&[]).is_empty());
        let colony = [place(54.0), place(3.0), place(300.0)];
        let here = [0.0, 0.0, 0.0];
        assert_eq!(talks_at_hand(vec![0, 2], &colony, &[true, true, true], here), [1, 2], "whom the party stands beside is heard first");
        assert_eq!(talks_at_hand(vec![0, 2], &colony, &[false, true, true], here), [0, 2], "a fight there goes first as it is named");
        assert_eq!(talks_at_hand(vec![0], &[place(12.0), place(8.0)], &[true, true], here), [0], "a few steps are none");
        assert_eq!(first_of_their_place(&[Some([0.0, 30.0, 0.0]), Some([10.0, 15.5, 0.0]), Some([20.0, 16.0, 0.0])]), [0, 1], "the cellar is not the house above it");
    }
}
