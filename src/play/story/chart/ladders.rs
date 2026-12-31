//! The ways up and down no walk takes: ladders (and which floor each leads to), the climbs no file lists, and the gates
//! whose ground the grid leaves out.

use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::map::falls;
use crate::map::grid::{place_of, Grid, Node, CELL, STEP};
use crate::map::route::{route_for, Avoid, Link, Route, FALL, LINK_REACH};
use crate::play::story::travel::harm::lava::NARROWS;
use crate::play::Player;

/// How far from a ladder the floor it leads to is looked for.
const LADDER_REACH: f64 = 3.0;
/// How much higher or lower than a ladder's own end its other end is at least.
const LADDER_RISE: f64 = 1.5;
/// How far off the height a ladder's name gives its other end may be, in metres (it leans, and stands on what is uneven).
const NAMED_WITHIN: f64 = 1.5;

/// How high a ladder is, where its name says ("Ladder_4n5H": four and a half metres; "9H": nine).
fn named_height(name: &str) -> Option<f64> {
    name.split('_').find_map(|word| {
        let metres = word.strip_suffix('H')?;
        let (whole, part) = metres.split_once('n').unwrap_or((metres, "0"));
        format!("{}.{part}", whole.parse::<u32>().ok()?).parse().ok()
    })
}

/// The floors of the map within a ladder's reach of `at`, whatever their height.
fn floors_about(grid: &Grid, at: Pos) -> Vec<Pos> {
    let (east, north) = crate::map::grid::place_of(at[0], at[2]);
    let span = (LADDER_REACH / CELL).ceil() as i32;
    (-span..=span)
        .flat_map(|de| (-span..=span).map(move |dn| (east + de, north + dn)))
        .flat_map(|(e, n)| (0..grid.floors(e, n).len()).map(move |k| grid.position((e, n, k as u8))))
        .filter(|p| flat_distance(*p, at) <= LADDER_REACH)
        .collect()
}

/// Where one stands at the near end of the ladder at `at` that leads to `far`: by it, or, where it is sunk into the ground it stands on, on the floor above it nearest across. (The cliff ladder
/// down from the Mountain Pass's trail has its foot four metres under the ledge it is climbed from: no way led by it, and the blue jay's quest beyond it was given up, 2026-12-27.)
pub(super) fn foot(grid: &Grid, at: Pos, far: Pos) -> Pos {
    let floors = floors_about(grid, at);
    // (A floor of its own height that no way takes for its end is none of its: the top ladder of the cave under Wyrm's Rock stands three metres
    // under its ledge, with a lower path of about its height farther off than a link reaches, and the whole cave had no way in, 2026-12-27.)
    let far_off = |p: &Pos| ((p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2) + (p[2] - at[2]).powi(2)).sqrt();
    if floors.iter().any(|p| (p[1] - at[1]).abs() <= LADDER_RISE && far_off(p) <= LINK_REACH) {
        return at;
    }
    let between = |p: &&Pos| p[1] > at[1] && p[1] < far[1] - LADDER_RISE;
    floors.iter().filter(between).min_by(|a, b| flat_distance(**a, at).total_cmp(&flat_distance(**b, at))).copied().unwrap_or(at)
}

/// The floor the ladder `name`, standing at `at`, leads to. Where its name gives its height, the floor that far above
/// (or below, for one hung from the top); else the nearest one above within reach, else the nearest one below. (The
/// nearest above was a step of 1.7 m under the gallery a 4.5 m ladder leads to at Waukeen's Rest: the party climbed it
/// and stood on ground the map thought it had never come to. Twelve of the level's ladders were read so. `name` is the story's and
/// the template's together: the lobby's ladder in the Iron Throne, named without a height, stands sunk two metres under its own landing,
/// which passed for its upper end, and nobody found a way down from the dock to the captives, 2026-12-16.)
pub(super) fn other_end(grid: &Grid, at: Pos, name: &str) -> Option<Pos> {
    let floors = floors_about(grid, at);
    if let Some(height) = named_height(name) {
        // (Above before below, then the nearest in height, then across.)
        let off = |p: &Pos| ((p[1] - at[1]).abs() - height).abs();
        let rank = |p: &Pos| (u8::from(p[1] < at[1]), (off(p) * 2.0).round() as i64, (flat_distance(*p, at) * 4.0).round() as i64);
        if let Some(found) = floors.iter().filter(|p| off(p) <= NAMED_WITHIN && (p[1] - at[1]).abs() > LADDER_RISE).min_by_key(|p| rank(p)) {
            return Some(*found);
        }
    }
    // (The lowest floor above, the highest below; of those the nearest.)
    let mut above: Option<Pos> = None;
    let mut below: Option<Pos> = None;
    for p in floors {
        let rise = p[1] - at[1];
        let better = |old: &Option<Pos>, up: bool| {
            old.is_none_or(|o| {
                let closer_height = if up { p[1] < o[1] - 0.5 } else { p[1] > o[1] + 0.5 };
                closer_height || ((p[1] - o[1]).abs() <= 0.5 && flat_distance(p, at) < flat_distance(o, at))
            })
        };
        if rise > LADDER_RISE && better(&above, true) {
            above = Some(p);
        } else if rise < -LADDER_RISE && better(&below, false) {
            below = Some(p);
        }
    }
    above.or(below)
}

/// The climbs no file of the game lists among a level's objects (a rock face, the rubble of a fallen floor: scenery
/// a character climbs as the game's own path-finding takes it): the level, the foot and the head of each, both
/// places the game was seen to walk a character between.
pub(super) const CLIMBS: [(&str, Pos, Pos); 6] = [
    // (Fraygo's Flophouse: from the beds of its second floor over to the foot of the ladder to the top floor, two metres that the engine walks and the map has walled off. The host was up the ladder
    // three times, and those called after it were led out of the house and over the roofs, 46 m; each time the party was gathered by the map instead, three journeys in 90 seconds, 2026-12-31.)
    ("BGO_Main_A", [-9.25, 47.01, 85.75], [-11.25, 46.89, 86.75]),
    // (The Gauntlet of Shar: from the hall of the trials down the broken floor to a ledge, and from that ledge
    // down into the chamber of the rats under it.)
    ("SCL_Main_A", [-721.2, -38.3, -749.1], [-732.8, -20.7, -752.3]),
    ("SCL_Main_A", [-716.5, -48.1, -731.5], [-714.1, -38.3, -741.9]),
    // (The Morphic Pool: the steep steps up from the boat's landing, five metres, which the map lacks: the engine walked the host up them
    // from [-888.5, -22, 3714.6] to [-889.9, -17.1, 3712.8], 2026-12-17.)
    ("END_Main", [-888.5, -22.4, 3715.5], [-890.5, -17.2, 3712.0]),
    // (The Underdark: the terraced steps up to the myconids' checkpoint at the Ebonlake Grotto, three of a metre and a half the map
    // has as gaps (floors 36.6, 38.1, 39.6, no join): the party jumped them one at a time, waited at each landing for companions
    // the game walks up instead, and Karlach, on a step with no ground on the map, was jumped off it onto a walk of 200 m round,
    // 2026-12-18. Shadowheart and Astarion, called back, were walked up them by the engine.)
    ("WLD_Main_A", [111.75, 36.6, -127.25], [110.25, 39.6, -123.25]),
    // (The Hag's lair: the descent past the waterfall down to her Ancient Abode, two drops of five metres by roots and vines (floors 10.5,
    // 5.9 and 0.5, the vents of ruptured stone on its steps), which the map has as ledges too deep to jump down. With the way's end
    // there, the lair's lower half, her workshop and the mushroom circle out were never a walk, 2026-12-18. Read off the map and the
    // wiki's telling of the lair; not yet seen walked.)
    ("WLD_Main_A", [-372.75, 0.6, 547.25], [-362.25, 11.9, 555.25]),
];

/// Links never taken (by their name): they lead into ground the party keeps out of. (The pool to the Shadowfell is the
/// walkthrough's to step into: it closes the first act's lands for good.)
///
/// (Nor the grove's Underground Passage by its forest door or its library door, from outside: the explorer took the forest door for a way to the passage's "far stone door", and the
/// party stood in the passage, under the statues' fire, the door out taking it nowhere three times and then barred for a ping-pong, every other place of the grove "not again for now"
/// and the whole land left half-seen, 2026-12-20: "look at act 1 maps, so many corners all black". The passage is the walkthrough's: it goes in by the Hollow's door, still the
/// runes and comes out by the same.)
///
/// (Nor by the web ladders of the spiders' pit in the goblins' camp: the story lets nobody use them (Act1_GOB_SpiderNest.txt:1380) but in a fight of the Honour mode. Each was ordered three
/// times in vain, and off the third the host stood eight metres down in the pit with no climb made, 2026-12-25: "teleported downwards". The way in is the cage's door. Nor the ladder up the
/// Open Hand's belfry, walled all about: up it for the tressym on the roof beside it, two journeys by the map to get out of it again, in this run and the one before, 2026-12-31.)
pub(super) const KEPT_OUT: [&str; 7] = [
    "S_SCL_OliverPortal",
    "S_SHA_NightsongPrison_ShadowfellEntranceHelper",
    "S_DEN_TunnelFrontOut",
    "S_DEN_TunnelSideOut",
    "TOOL_Ladder_Web_10n5H",
    "TOOL_Web_Ladder_10n5H",
    "TOOL_Ladder_Wood_12H_A_010_5840bab6-b1e9-4e35-8b84-4be10ebf8c9f",
];

/// How near an end of a rock-face climb a climber must stand to be on it (the climbs are about 12 m across).
const CLIMB_NEAR: f64 = 15.0;

/// Whether `at` is on one of the rock-face climbs the map knows (a climber there climbs by the game\'s own path, and is not
/// one looping on a ladder).
pub(in crate::play::story) fn near_a_climb(at: Pos) -> bool {
    CLIMBS.iter().any(|(_, foot, head)| flat_distance(at, *foot) <= CLIMB_NEAR || flat_distance(at, *head) <= CLIMB_NEAR)
}

/// Whether a jump to `landing` is one of [`LEAPS`] that is wider than the router's own go: whoever is strong enough for it makes it.
pub(super) fn far_leap(level: &str, landing: Pos) -> bool {
    LEAPS.iter().any(|(land, a, b)| *land == level && flat_distance(*a, *b) > crate::map::route::MAX_JUMP && [a, b].iter().any(|end| flat_distance(**end, landing) < 1.0))
}

/// Where the game refused every jump asked of it, run after run (a rail or a wall the map takes for a gap): the level
/// and a spot, kept clear of jumps from the start. (In the shadow-cursed lands a line of them held a run for 38 tries.)
pub(super) const REFUSING: [(&str, Pos); 14] = [
    // (The belfry of the Open Hand Temple, its loft and the room above, walled all about, which the map takes for the way to the tressym's nest on the roof: 17 jumps of the host's refused
    // there, 2026-12-29. The way up is by the roots outside the kitchen.)
    ("BGO_Main_A", [-62.75, 51.84, -6.75]),
    ("BGO_Main_A", [-60.5, 57.65, -2.75]),
    // (Railings of the Lower City, not one jump of 26 made over them, 2026-12-28: under the Basilisk Gate's manhole, down to the graveyard (two), by the tombstone shop.)
    ("CTY_Main_A", [45.75, 23.73, 792.25]),
    ("CTY_Main_A", [-21.75, 35.27, 5.5]),
    ("CTY_Main_A", [-24.75, 35.51, 13.25]),
    ("CTY_Main_A", [-156.75, 27.75, -46.75]),
    // (The rail over the sewers by the Emperor's hideout, three refused, and the wall between two rooms of Mystic Carrion's ground floor, six: 2026-12-29.)
    ("CTY_Main_A", [10.25, 22.55, 792.75]),
    ("CTY_Main_A", [22.75, 8.13, -160.25]),
    // (The wall beside the back door of the Steel Watch's Foundry, up the stair on its south side: six of the host's jumps from the ledge by it were refused, the whole
    // party up there and Enhance Leap cast for it, seven minutes long, 2026-12-26: "now characters not moving". The way in is the front door.)
    ("CTY_Main_A", [-289.25, 6.89, -167.75]),
    // (The wall of Lavernica's house in the Lower City, taken for a gap of 3 m before the hatch within: ten jumps of the host's refused in a minute, Gale's
    // from the ledge under it as well, 2026-12-25: "stuck at jumping". The way in is the house's door.)
    ("CTY_Main_A", [-79.75, 29.85, -77.25]),
    // (The pit in which the three suspects of the Wyrmway's trial of Insight stand, 2.7 m under its rim: the host jumped down to the one it had just
    // struck dead, the others after it, and no jump out of it was taken; three trials were given up from there, and the party left by the map
    // without having seen Ansur, 2026-12-23. The guilty one is struck from the rim.)
    ("BGO_Main_A", [-911.75, 28.4, -971.0]),
    ("SCL_Main_A", [32.5, -0.5, -739.0]),
    // (The Arcane Tower's railing breach, 4.5 m across to the ledge the fungus platforms start from (`ladders::CROSSINGS`): the host's jump
    // there was refused every one of the seven times it was ordered, 2026-12-19 to 2026-12-20, from the tip of the entrance terrace at
    // [2.75, 26.74, -297.75] and a step back of it, and each time the party had walked 100 m and more up the gulch for it. Until a
    // take-off and a landing the game takes are found by hand, the garden, the generator room and the floors above are not planned.)
    ("WLD_Main_A", [2.75, 26.74, -297.75]),
    ("WLD_Main_A", [2.75, 26.81, -302.25]),
];
/// Jumps the host was seen to make (take-off, landing; 2026-12-18 22:34:35: the gap from the hag lair's platform down to its gallery): no
/// refusal, miss or "pocket" ban of the party's own holds against the spots about them, whatever memory.json keeps.
pub(super) const PROVEN: [(&str, Pos); 14] = [
    // (The crates of the Blushing Mermaid's cellar: see [`LEAPS`].)
    ("CTY_Main_A", MERMAID[0].0),
    ("CTY_Main_A", MERMAID[0].1),
    ("CTY_Main_A", MERMAID[1].0),
    ("CTY_Main_A", MERMAID[1].1),
    ("CTY_Main_A", MERMAID[2].0),
    ("CTY_Main_A", MERMAID[2].1),
    // (Both sides of the gap on the cliff round Wyrm's Rock's checkpoint: all four made it, one of them after three orders to where another stood, for which it was shut, 2026-12-27.)
    ("BGO_Main_A", [31.25, 28.67, 47.25]),
    ("BGO_Main_A", [28.25, 28.89, 50.75]),
    ("WLD_Main_A", [-289.9, 20.7, 588.5]),
    ("WLD_Main_A", [-292.25, 18.66, 590.25]),
    // (Up the ledges to the forest door of the passage under the grove, 1.6 m each: refused the host once, for good, and the party stood
    // under them with the goblin Sazza, one of the four on the first ledge already, 2026-12-22.)
    ("WLD_Main_A", [-431.75, 17.5, -226.25]),
    // (Down the last ledge before the Adamantine Forge, 2.7 m: refused to one spot and made to the next each time, by all four, and shut for the run
    // for the three orders the others took, 2026-12-22.)
    ("WLD_Main_A", [-585.75, 8.68, 257.25]),
    ("WLD_Main_A", [-583.0, 6.02, 254.75]),
    // (Up from the path under Rosymorn Monastery onto its brewery's terrace, 1.7 m: refused the host once in an earlier run, and as a refusal kept
    // in memory.json counts anew from every start of the bot, the brewery and its kobolds were shut for good, 2026-12-22.)
    ("CRE_Main_A", [63.75, 10.68, 32.25]),
];
/// The three jumps over the crates of the Blushing Mermaid's cellar, up to the illusory wall before the hag's ladder, each from where the game itself made it (the tracker's record of the
/// host's two ways over them, 2026-12-28). The game refuses the jumps between most of the crates' edges, and the few that did not land shut the rest for good: she was given up three times
/// with the party ten metres from her stair.
const MERMAID: [(Pos, Pos); 3] = [([-2353.75, 5.1, -113.75], [-2355.75, 7.2, -113.25]), ([-2356.75, 7.38, -114.75], [-2356.75, 8.38, -118.25]), ([-2356.75, 8.15, -121.25], [-2354.25, 8.16, -121.25])];

/// Ground the map has none of between two pieces too small for [`super::bridges::gaps`] to look at, a walk for as long as the game says a character can stand all along it: the level and the two
/// ends. (The illusory wall over the Mermaid's cellar, seen through: the party jumped at it from every spot on the last crate, refused each time, and the hag was given up again with nothing
/// but air in its way, 2026-12-30: "character stuck fix it", the user.)
const SEEN_THROUGH: [(&str, Pos, Pos); 1] = [("CTY_Main_A", MERMAID[2].0, MERMAID[2].1)];

/// The gaps of [`SEEN_THROUGH`] on `level`.
pub(super) fn seen_through(level: &str) -> impl Iterator<Item = Link> + '_ {
    SEEN_THROUGH.iter().filter(move |c| c.0 == level).map(|c| Link { item: String::new(), low: c.1, high: c.2, one_way: false })
}

/// Edges the router would jump off of itself where the game refuses it, run after run, though a jump known by hand goes from another stretch of the same one: the level and the spot.
pub(super) const LIPS: [(&str, Pos); 4] = [
    // (The last of the crates but for its far end: the host stood at it with a post beside it, and three jumps of the same width were refused, 2026-12-28.)
    ("CTY_Main_A", [-2356.25, 8.4, -117.75]),
    ("CTY_Main_A", [-2356.75, 8.38, -118.25]),
    ("CTY_Main_A", [-2356.75, 8.16, -119.25]),
    ("CTY_Main_A", [-2356.75, 8.16, -120.25]),
];

/// The jumps the router does not plan of itself (a ledge higher than its own jumps go, a gap over what the map takes for
/// deep water): the level and the two spots, seen jumped between in the game where nothing else is said.
pub(super) const LEAPS: [(&str, Pos, Pos); 37] = [
    // (Five places of the first act no walk had come to in any run, each a short jump off the ground that is walked, found by looking for where the two lie nearest, 2026-12-29. The Selûnite
    // stash of the owlbear's cave: from beside its chest up to the ledge with the prayer sheet.)
    ("WLD_Main_A", [-327.75, -7.79, -137.25], [-327.75, -6.43, -139.75]),
    // (Grymforge's broken platforms, over to the hall the Harper spy's Inquisitor lies in: three gaps over the drop, wider than is planned for a party that follows by itself.)
    // (Before the first of them lies a pool of lava, five metres across: over its corner, to the ledge behind it.)
    ("WLD_Main_A", [-622.75, 14.8, 342.75], [-619.25, 15.2, 345.25]),
    ("WLD_Main_A", [-619.25, 15.16, 346.75], [-615.75, 15.99, 349.25]),
    ("WLD_Main_A", [-599.75, 18.6, 368.25], [-602.75, 18.95, 371.25]),
    ("WLD_Main_A", [-603.75, 18.98, 389.25], [-599.75, 18.9, 389.25]),
    // (The harpies' nest above the grove's beach: over to the ledge under it, and up from that.)
    ("WLD_Main_A", [328.25, 7.72, 503.25], [325.25, 8.96, 499.75]),
    ("WLD_Main_A", [325.25, 9.4, 497.25], [325.25, 12.1, 495.25]),
    // (The hall behind the rubble the rothe were whipped to clear, past what is left of it.)
    ("WLD_Main_A", [-678.25, 13.61, 450.25], [-675.75, 13.11, 453.25]),
    // (The forgotten hunter's hideout over the shadow-cursed lands' ruins: off the ladder's head, over a gap in its floor. And two of the crèche's: down to the chest by its hidden passage, and up
    // the ledge with the chest by its cliffside entrance.)
    ("SCL_Main_A", [25.75, 57.97, 57.25], [27.25, 58.38, 58.75]),
    ("CRE_Main_A", [67.75, -6.08, -8.25], [69.25, -7.82, -8.25]),
    ("CRE_Main_A", [1406.75, 4.62, -843.75], [1407.25, 6.76, -844.25]),
    // (The Sussur tree: from the hook horrors' perch over a crack of a metre to the ledge the bark grows on. Read off the game's ground, 2026-12-28.)
    ("WLD_Main_A", [-21.75, 35.76, -142.25], [-20.25, 36.32, -141.75]),
    // (The temple's ruins under the Lower City: over to its heavy chest, the chest over the ambush, the one on its rock and the gilded one in its niche. And onto the ship held in quarantine.)
    ("CTY_Main_A", [-65.25, -44.03, 983.25], [-64.25, -44.05, 981.75]),
    ("CTY_Main_A", [-138.25, 17.63, 942.25], [-136.25, 16.89, 944.25]),
    ("CTY_Main_A", [-110.75, 5.04, 967.25], [-107.75, 3.67, 967.25]),
    ("CTY_Main_A", [49.75, -46.52, 978.75], [54.25, -46.72, 980.25]),
    ("CTY_Main_A", [-203.25, 0.79, -219.75], [-201.75, 0.33, -219.75]),
    // (The Blushing Mermaid's cellar: over its crates.)
    ("CTY_Main_A", MERMAID[0].0, MERMAID[0].1),
    ("CTY_Main_A", MERMAID[1].0, MERMAID[1].1),
    ("CTY_Main_A", MERMAID[2].0, MERMAID[2].1),
    // (Ramazith's Tower: from the bridge of its top floor onto the first of the floating furniture, the way down to the middle one. Read off the game's ground, 2026-12-27.)
    ("CTY_Main_A", [4980.25, 0.0, 706.25], [4980.25, -1.7, 710.75]),
    // (The djinni's jungle: from the end of its path down into the hollow with the chest and the portal out, 9 m across and 6 m down. Read off the game's ground, 2026-12-27.)
    ("BGO_Main_A", [-1516.75, -2.9, -1509.25], [-1515.25, -9.2, -1518.75]),
    // (The platform in the colony under Moonrise where the portal out of it opens.)
    ("SCL_Main_A", [869.25, -52.65, -36.25], [869.25, -49.3, -32.25]),
    // (The sunken floor of the colony's Necrotic Laboratory, where Mol's eyepatch lies, 2.3 m under the walkway round it: the router jumped the
    // four down there, a gap's jump of 4.7 m, and planned none back up, a ledge's being 2.2 m at most. The map had no way out, the lift was
    // 94 m off and the game allows no fast travel there: after ninety seconds a save was loaded, seven minutes gone, 2026-12-20. Down it was
    // seen jumped by all four, from this spot to that.)
    ("SCL_Main_A", [706.75, 11.04, -104.25], [707.25, 13.32, -100.25]),
    // (The colony's vault, from its puzzle's console back up onto the brain's rim, 1.4 m higher over a gap of 3.9 m: jumped down there, the party had no way out, 2026-12-25.)
    ("SCL_Main_A", [737.25, 10.96, -109.75], [734.75, 12.35, -106.75]),
    // (The rift by the waterfall south-east of the Underdark's beach, crossed to the cragged rock that leads down into the
    // kuo-toa's cove: from its rim onto a mushroom's cap a metre and a half off and as much lower, and from that cap up
    // onto the next, a metre off and a good metre higher. The map has deep water under both, and the router jumps over
    // none; but whoever falls in here the story sets down in the cove itself, unharmed (Act1_UND_KuoToaGod.txt, "Fall
    // into Lair"). Read off the game's ground and the wiki's telling of 2026-12-15: the party found no way in before.)
    ("WLD_Main_A", [71.25, 17.7, -238.25], [73.75, 15.9, -238.25]),
    ("WLD_Main_A", [75.75, 15.9, -238.25], [77.75, 17.0, -238.25]),
    // (From the grove's prison, past the caged goblin, onto the ledge with the hidden door of the passage under it: 4.03 m across, 1.3 m down,
    // three centimetres past what the router jumps with others linked, and the party stood before it for two minutes, 2026-12-22;
    // bg3.wiki/wiki/Underground_Passage: "jump onto the small ledge to the east".)
    ("WLD_Main_A", [194.25, 21.46, 606.25], [198.25, 20.2, 606.75]),
    // (Hope's prison under the House of Hope: iron platforms hung a jump apart, each of these a metre and a half higher or more, where the router
    // jumps up one at most over a gap. From the ladder's to Hope's own; from hers north, and on to the first chain's; from hers south, and on to the second's. Read off the game's ground, after the party had stood on the first for two minutes, 2026-12-23.)
    ("CTY_Main_A", [-6473.25, -52.9, 2921.75], [-6476.75, -51.3, 2921.75]),
    ("CTY_Main_A", [-6486.25, -51.3, 2922.75], [-6486.75, -49.8, 2926.25]),
    ("CTY_Main_A", [-6486.75, -49.8, 2929.75], [-6487.25, -48.0, 2932.25]),
    ("CTY_Main_A", [-6479.75, -51.5, 2915.25], [-6478.75, -49.7, 2911.75]),
    ("CTY_Main_A", [-6479.25, -48.4, 2909.25], [-6482.75, -48.3, 2908.25]),
    // (The Astral Prism: from the rock the party comes out on to the one with the guardian's cave and the portal back, 21 m across and 9 m down, jumped in the gravity of that place alone
    // (`jumps::ASTRAL_JUMP`), where nobody is hurt by a fall. Read off the game's ground, 2026-12-25.)
    ("CRE_Main_A", [1800.25, 42.2, 363.75], [1782.25, 32.8, 352.25]),
    // (The rocks south of the corridor to the Blood of Lathander, from the first of its rooms round the second barrier of light into the next: three metres across. The crystal that feeds
    // the barrier is out of sight of the room's floor, and the party stood before it for a minute, 2026-12-25: "stuck in secret chamber fix it"; bg3.wiki, Secret Chamber: "climb them, then follow the path".)
    ("CRE_Main_A", [1121.75, 1.0, -796.75], [1118.75, 0.3, -796.75]),
    // (The broken bridge of the Mountain Pass's trail, under the cliff ladder: a gap of three metres, beyond which the old road leads past the blue jay down to the monastery. The map's way ended
    // before it, 2026-12-27.)
    ("CRE_Main_A", [-65.75, 35.3, -54.25], [-65.75, 35.7, -51.25]),
    // (The broken stair down to the chessboard of the Wyrmway's trial of Strategy: a step two metres wide is gone from it. In no run had the party come to the board. Read off the game's
    // ground, 2026-12-26.)
    ("BGO_Main_A", [-863.25, 23.43, -990.75], [-860.75, 22.91, -990.75]),
];

/// The broken end of the orthon's far stair, over the alcove before the Chamber of Command.
pub(crate) const CHAMBER_LIP: Pos = [-665.75, -7.1, -723.75];

/// The jumps down over deep water, which the router will not plan of itself (one who comes up short drowns), each well
/// within a jump: the level, the take-off and the landing. Only one who goes with nobody linked to it takes them (those
/// who follow jump from wherever they stand). Nothing leads back up.
pub(super) const DROPS: [(&str, Pos, Pos); 12] = [
    // (The way into the orthon Yurgir's lair in the Gauntlet of Shar: from the south walkway, 2.1 m across a flooded
    // chasm and 2.6 m down. The party leaves it by the map.)
    ("SCL_Main_A", [-688.75, 1.31, -785.75], [-687.25, -1.34, -787.25]),
    // (And on down from the broken end of his lair's far stair to the alcove before the Chamber of Command's stone door: three metres across and sixteen down, by a scroll of Feather Fall
    // (`upkeep::raising`). The game refused every jump from the ledge farther west, and one nine metres across: this is the way players take, bg3.wiki Gauntlet of Shar, "X: -665 Y: -726". Left by the map as well.)
    ("SCL_Main_A", CHAMBER_LIP, [-668.75, -23.5, -723.75]),
    // (The Arcane Tower's way down to its garden and generator room, outside, from the railing's breach on the east side of the entrance
    // terrace over the fungus platforms: five drops of 2.8 to 5.0 m, none of them deep enough to hurt much, across stretches of ground the map
    // does not join and the router plans no drop that deep for. Found by joining the engine's ground by jumps of 5 m across and 8 m down,
    // 2026-12-19; the wiki's "jump down the fungus platforms, or from the breach at (3, -296)", bg3.wiki Arcane Tower. The way back up is the
    // lift, once the generator has power.)
    ("WLD_Main_A", [-7.25, 24.55, -313.25], [-7.25, 20.09, -313.75]),
    ("WLD_Main_A", [-11.75, 18.83, -318.75], [-13.25, 15.98, -318.75]),
    ("WLD_Main_A", [-25.75, 15.02, -312.25], [-26.25, 11.53, -308.75]),
    ("WLD_Main_A", [-38.75, 11.87, -304.25], [-39.25, 7.36, -304.25]),
    ("WLD_Main_A", [-52.25, 6.86, -299.75], [-54.75, 1.86, -297.25]),
    // (And the way that needs no breach: from the south balcony of the tower's entrance hall onto a cap 2.5 m off and 3.1 m down, down its slope and through the first floor's open side
    // 2.9 m under it, where Omeluum's mushrooms grow, and off that floor's rim to the cap 9.2 m below, which hurts a little and joins the way above. Read off the game's ground and the
    // wiki's "start from the southern balcony of the second floor", 2026-12-25. The last one landed half a metre from the wall under that rim, and the game refused it: two metres clear of it now, 2026-12-27.)
    ("WLD_Main_A", [-29.25, 31.98, -297.75], [-28.75, 28.86, -300.25]),
    ("WLD_Main_A", [-33.25, 24.46, -303.75], [-34.25, 21.61, -303.75]),
    ("WLD_Main_A", [-34.25, 21.53, -304.25], [-34.75, 12.3, -306.25]),
    // (The cellar under the barn at Waukeen's Rest: the walkway from its ladder ends over the lower floor, 4.3 m down, with the wardrobe before the Zhentarim's hideout at the far end of
    // that. No water there, only a drop deeper than the router plans: the party stood on the walkway and left again, 2026-12-27. The hideout's own ways lead out.)
    ("WLD_Main_A", [393.25, 23.65, -272.25], [393.25, 19.38, -270.75]),
    // (Off the rim north of the Sussur tree into the hollow of the bibberbang, where Baelen stands: ten metres down, which hurts a little; no walk leads in. Read off the game's ground, 2026-12-27.)
    ("WLD_Main_A", [-12.25, 34.67, -101.75], [-12.25, 24.4, -98.75]),
];

/// How far short of its target a walked way ends before a short drop is looked for, and how far short one with a drop in it ends at the most, in metres.
const DROP_WORTH: (f64, f64) = (6.0, 3.0);
/// How much ground a walker stands on at the most to be shut in on it, out of a fight, in the map's cells (a quarter of a square metre each).
const SHUT_IN: usize = 1200;

/// `walked`, the way from `from` to `to`, or where it ends well short of there, one jump down off the edge of the ground walked, deeper than the router's own jumps go but one that hurts
/// little ([`falls::short_drop`]): in a fight, or for one shut in on a small piece of ground. (The party stood on the upper floor of the lone duergar's house with the last zombie 3.9 m under it and
/// both ladders smashed, eight rounds long; and on the walkway in the cellar of Waukeen's barn, 4.3 m over its floor, and gave the Zhentarim's hideout up, both 2026-12-27.)
pub(super) fn or_a_short_drop(player: &Player, grid: &Grid, (from, to): (Pos, Pos), usable: &[Link], avoid: Avoid, reach: f64, walked: Option<Route>) -> Result<Option<Route>, BridgeError> {
    let Some(short) = walked.as_ref().map(|way| way.short).filter(|short| *short > DROP_WORTH.0) else { return Ok(walked) };
    if from[1] - to[1] < f64::from(STEP) || !(player.state.in_combat() || falls::pocket(grid, from, SHUT_IN)) {
        return Ok(walked);
    }
    // (With none but by a spot a jump failed at, that one: the way off the upper floor of the house the drider rests by was shut by two leaps missed on the roof above it, and the party stood there
    // forty seconds, 2026-12-30.)
    let drop = |banned: &[Pos]| falls::short_drop(grid, from, to, reach, banned);
    let Some((high, low)) = drop(avoid.no_jump).or_else(|| drop(&[])) else { return Ok(walked) };
    let mut links = usable.to_vec();
    links.push(Link { item: FALL.to_string(), low, high, one_way: false });
    Ok(route_for(grid, from, to, &links, avoid, reach).filter(|way| way.short <= DROP_WORTH.1.min(short)).or(walked))
}

/// The gaps the party crosses one at a time, either way, too wide for some of it without the jump spell: the level and
/// the two sides (see `jumps::jump`).
pub(super) const CROSSINGS: [(&str, Pos, Pos); 6] = [
    // (The broken road north of the Blighted Village, to the Risen Road and its inn: 4.5 m.)
    ("WLD_Main_A", [-9.25, 33.53, 492.75], [-9.25, 33.52, 497.25]),
    // (The railing's breach on the Arcane Tower's east side, from the entrance terrace to the ledge the fungus platforms start from: 4.5 m.)
    ("WLD_Main_A", [2.75, 26.74, -297.75], [2.75, 26.81, -302.25]),
    // (The broken path north-east of Moonrise's docks, over the lake to the shore: 4.2 m aslant, which the router, jumping along the grid's lines, never found.
    // The wiki's way out for Minthara; with none, they were led up through the prison into the towers' hall and its guards, 2026-12-23.)
    ("SCL_Main_A", [-103.25, 5.32, -152.75], [-100.25, 5.07, -149.75]),
    // (The orthon's lair, from its main ledge west to the one whose broken stair goes on down to the Chamber of Command: 4.5 m, a metre more than the weaker of the party are let jump
    // over a drop, linked. The party left the lair by the map for want of it, 2026-12-29. Straight across: aslant it was three centimetres more than Gale jumps.)
    ("SCL_Main_A", [-666.25, -7.08, -722.75], [-670.75, -8.08, -722.75]),
    // (The lava cave west of the Adamantine Forge, on the way to the island with the monk's amulet: down off its eastern ledge and over a tongue of the lava, 3.6 m each. The level's map has
    // ground all along, under the lava too; what the game calls dangerous of it was asked spot by spot, 2026-12-29.)
    ("WLD_Main_A", NARROWS[0], NARROWS[1]),
    ("WLD_Main_A", NARROWS[2], NARROWS[3]),
];

/// The gates and doors whose ground the level's grid leaves out (they stand on it, shut, in the game's files): the
/// level, the gate, and the two spots either side of it between which a character walks while it stands open.
pub(super) const GATES: [(&str, &str, Pos, Pos); 21] = [
    // (The hidden cave door of the myconids' refuge, Spaw's "guardian gate": the story destroys it once Spaw has told of the reward
    // (`UND_MyconidCircle_Event_RevealHiddenCave`, Act1_UND_MyconidCircle.txt:559-575), and a destroyed door has no position to ask for, so no
    // doorway was made of it and the map's ground ended 16 m short of the refuge, 2026-12-19. The corridor is 1.5 m wide: its sill and the hall
    // behind, read off the engine's ground.)
    ("WLD_Main_A", "S_UND_MyconidCircle_HiddenCaveDoor_95edc590-7d30-41bc-8625-932b122bde86", [54.75, 43.3, -87.25], [54.25, 43.3, -84.25]),
    // (The bookcase of the apothecary's cellar, slid open by the lever behind the crates: two metres of no ground under it, read off the grid. The way to the
    // ornate mirror was planned through the lab's own secret door instead, which stays shut from this side, and the mirror was left, 2026-12-22.)
    ("WLD_Main_A", "S_FOR_MovingBookCase_eb1fa168-7b0e-4d17-9d54-03b74365ac84", [-695.25, 0.0, -352.75], [-695.25, 0.0, -350.75]),
    // (The crumbling statue on the High Hall's south stair: once it is destroyed (shoved over, a Strength check, when used) it lies
    // as a way up the wall beside it, seven metres, which neither grid of the hall has; its foot and the stair above it as the map
    // has them (each the end of the map's way from below and from above), 2026-12-17.)
    ("END_Main", "S_END_FallingStatue_4306e75f-1bf9-4bb7-860d-18dcd3626241", [387.75, 24.4, 55.25], [389.75, 31.8, 56.25]),
    // (The Emerald Grove's, opened by its keepers once the goblin raid is driven off.)
    ("WLD_Main_A", "S_DEN_Gate_567055bf-ffeb-4236-8a61-e53877397fde", [208.75, 24.6, 435.75], [208.25, 24.7, 439.25]),
    // (The defiled temple's door behind the moon disks, opened by the puzzle or the hidden lever: a metre of no ground under it, read off
    // the grid; the stairs down to the Underdark lie behind it. With none, the four areas of the Underdark had no way in, 2026-12-18.)
    ("WLD_Main_A", "S_GOB_TempleAccess_Door_7241f91d-e34f-4615-b484-3b338c109d55", [436.25, 27.7, 71.25], [436.25, 27.7, 73.75]),
    // (The jammed door upstairs in the burning inn at Waukeen's Rest, on the way to the counsellor.)
    ("WLD_Main_A", "S_PLA_TavernInvestigation_DesireDoor2_e6b2f9ca-a59b-4842-8c1b-1b6499b884f7", [-57.75, 42.85, 618.25], [-55.25, 42.85, 618.25]),
    // (The membrane across the one way from where the party lands in the colony under Moonrise: a blow destroys it.)
    ("SCL_Main_A", "DEC_MF_Nautiloid_Membrane_A_Colony_000_c2ce348e-48c2-489a-bb40-f895971b5a45", [642.25, 25.7, -17.25], [646.25, 25.7, -16.75]),
    // (Last Light's cellar's two walls built to be broken, each a gap of no ground two metres and a half wide between
    // floors at its sides (read off the grid): the way to the meenlocks' lair and to the cellar's back door.)
    ("SCL_Main_A", "S_HavenCellar_BreakableWall_738c2881-fde0-4666-a469-c8874ea30cce", [21.25, -2.0, -715.75], [24.75, -2.0, -715.75]),
    ("SCL_Main_A", "S_HavenCellar_BreakableWall2_ac192e61-52e4-404f-a5b4-49fe0fb237cd", [22.75, -1.0, -757.75], [25.75, -1.0, -757.75]),
    // (The Soft-Step trial's passage door, opened by the lever of the key's room: the engine's ground runs through it, the map's does not, and
    // the way to the gem's door ran 220 cells round the hall, through the other trials, to a dead end 13 m short, 2026-12-19.)
    ("SCL_Main_A", "S_SHA_LightTrial_LockedDoor_95be693d-5cdd-4c07-809c-f166a649c331", [-812.5, -6.5, -760.75], [-812.5, -6.5, -756.75]),
    // (The barrier of the githyanki captain's room, on the way down to the Inquisitor: a metre and a half of no ground under it, and nothing there once the captain has lowered it. The way
    // to the Inquisitor and the statues' hallway ended 62 m short on the balcony of another room, and the crèche's questline was never done: the user, 2026-12-25.)
    ("CRE_Main_A", "S_CRE_LathanderBarrier_CaptainsOffice_00f4e951-5514-43c7-8e45-4b1f77b2dba7", [1392.5, -2.3, -756.25], [1392.5, -2.3, -754.25]),
    // (Rosymorn Monastery's barricades, twenty-five hit points each, and the crumbling wall of its barricaded room. The map has bare floor to both sides and a gap between, over which the
    // ways jumped: the game refused every jump into them, the party went up to the gremishkas' den and back twice over, and the battleaxe, the weapons' puzzle and with them the Blood of
    // Lathander were given up, 2026-12-25.)
    ("CRE_Main_A", "BLD_GEN_Barricade_G_Wood_A_003_c7280b85-7a4f-47f4-aaed-0799f27fde68", [32.25, 23.2, 24.75], [36.75, 23.6, 24.75]),
    ("CRE_Main_A", "BLD_GEN_Barricade_G_Wood_A_001_96a31bf8-7123-4b09-ac57-51470f4884c8", [94.25, 10.3, 45.25], [97.25, 10.2, 45.25]),
    ("CRE_Main_A", "S_CRE_Monastery_WoodBarricade_e41dc5a9-6bec-4ca1-8644-958de450d86c", [57.25, 22.5, 51.25], [57.25, 22.5, 53.75]),
    ("CRE_Main_A", "S_CRE_BarricadedRoom_CrackedWall_d97c756a-d5c8-4847-a654-b749d28aa9a5", [105.75, 22.8, 37.75], [105.75, 22.7, 40.25]),
    // (Two of the three barriers of light across the corridor to the Blood of Lathander, each fed by a crystal of its own: see `SOURCES`. The one between them is gone round, over the rocks
    // south of it: see `LEAPS`.)
    ("CRE_Main_A", "S_CRE_LathanderBarrier_Corridor01_a7ab0437-1474-4d3b-9aba-1ce04629ede2", [1135.25, -2.3, -781.25], [1132.75, -2.3, -781.25]),
    ("CRE_Main_A", "S_CRE_LathanderBarrier_Corridor03_c2d3eb3d-f3bb-4bc3-8257-25d751325d30", [1106.75, -2.3, -781.25], [1104.25, -2.8, -781.25]),
    // (The Lower City's crumbling walls, twenty-two hit points each. The first, under a manhole of the sewers, stands 60 m from the Bhaalists who shoot at refugees: every jump over its gap was
    // refused, and the party climbed out again for a way round of 365 m through the Elfsong's cellar, 2026-12-28.)
    ("CTY_Main_A", "PUZ_GEN_Castle_Wall_Breakable_A_000_ab908ca7-e54e-4e5b-a4f5-04a1e2f4c946", [38.75, 26.0, 783.75], [36.75, 26.4, 783.75]),
    ("CTY_Main_A", "PUZ_GEN_Castle_Wall_Breakable_A_000_b751bc55-d2cb-40a4-9edf-d42eb834758a", [388.25, 1.8, 769.75], [390.75, 2.0, 769.75]),
    ("CTY_Main_A", "S_PUZ_Dungeon_Temple_Wall_Breakable_B_000_c7f46c6a-0bc4-477e-b6c9-6feb7f5c8be7", [1168.25, 0.1, 891.75], [1170.25, 0.0, 891.75]),
    ("CTY_Main_A", "PUZ_GEN_Castle_Wall_Breakable_A_000_e4c5f766-27ac-4299-a2e3-dd1411307697", [-1957.25, 1.8, 619.75], [-1957.25, 1.8, 622.25]),
];

/// The crystals the barriers of light draw on, each with the spots it is shot at from: the barrier falls as its crystal breaks (`DB_Destroyed`, Act1b_CRE_CrecheTraps.txt; bg3.wiki, Secret
/// Chamber). The first stands south of its barrier, the other on the rocks under the north edge, seen from the ledge above it alone.
const SOURCES: [(&str, &str, &[Pos]); 2] = [
    ("S_CRE_LathanderBarrier_Corridor01", "S_CRE_PsionicBarrierPlaceholder_Pipe_Corridor01_On_3884113c-bd80-4c83-a530-f4ebbcf1f27a", &[[1137.25, -2.3, -782.25], [1137.25, -2.3, -784.75]]),
    ("S_CRE_LathanderBarrier_Corridor03", "S_CRE_PsionicBarrierPlaceholder_Pipe_Corridor03_On_ace642ff-9034-4350-836d-de064c69329d", &[[1113.25, -4.5, -771.75], [1114.25, -2.7, -774.75]]),
];

/// What the names of barricades hold: planks across a way, which blows break down.
const BARRICADE: &str = "Barricade_";

/// Whether `item` is boards across a way of the party's, or a crumbling wall: broken down, not opened.
pub(in crate::play::story) fn is_boarded(item: &str) -> bool {
    item.contains(BARRICADE) || super::doors::CRUMBLING.iter().any(|wall| item.contains(wall))
}

/// What is broken to open `item`, boards, a crumbling wall or a barrier of light, for one who stands at `from`, with the spots it is broken from. None for what is opened otherwise.
pub(super) fn broken_by(item: &str, from: Pos) -> Option<(String, Vec<Pos>)> {
    if let Some((_, crystal, spots)) = SOURCES.iter().find(|(barrier, ..)| item.contains(barrier)) {
        return Some(((*crystal).to_string(), spots.to_vec()));
    }
    is_boarded(item).then(|| (item.to_string(), vec![before(item, from).unwrap_or(from)]))
}

/// The ground right before the gate `item`, on the side of it one who stands at `from` is on.
fn before(item: &str, from: Pos) -> Option<Pos> {
    let far = |spot: &Pos| flat_distance(*spot, from);
    GATES.iter().find(|g| same(g.1, item)).map(|g| if far(&g.2) <= far(&g.3) { g.2 } else { g.3 })
}

/// The middles of the barricades, the crumbling walls and the barriers of light across the ways of `level`: no jump leads over one, whatever the map has for a gap there.
pub(super) fn boarded_up(level: &str) -> impl Iterator<Item = Pos> + '_ {
    GATES.iter().filter(move |g| g.0 == level && broken_by(g.1, g.2).is_some()).map(|g| [(g.2[0] + g.3[0]) / 2.0, (g.2[1] + g.3[1]) / 2.0, (g.2[2] + g.3[2]) / 2.0])
}

/// How far from a door's middle the ground to each side of it begins at most, in metres.
const BESIDE: f64 = 2.0;
/// How far along a door's leaf, from its middle, the way through it is looked for.
const ALONG: [f64; 5] = [0.0, 0.5, -0.5, 1.0, -1.0];
/// How far apart in height a door and the ground beside it are at most.
const SILL: f64 = 0.7;
/// The least between the two sides, in metres: with them nearer, the game's word on the middle is its word on the one or the other.
const LEAST: f64 = 1.0;

/// The doorways whose ground the grid leaves out, told by the doors in them (each with where it stands and how it is turned): with
/// ground to both sides and none that joins the two. Each is a gap like those of [`super::bridges`], and a way only while the game
/// says a character can stand in it. (Open is not enough: the story keeps one of the two doors of Peartree's house away and the
/// other open, the game has no path through all the same, and one ordered across is not walked but set down on the far side.)
pub(super) fn doorways(grid: &Grid, doors: &[(String, Pos, f64)]) -> Vec<Link> {
    let beside = |at: Pos, (east, north): (f64, f64)| -> Option<Node> {
        (1..=(BESIDE / CELL * 2.0) as i32).map(|i| f64::from(i) * CELL / 2.0).find_map(|d| {
            let (e, n) = place_of(at[0] + east * d, at[2] + north * d);
            grid.floor_near(e, n, at[1] as f32, SILL as f32)
        })
    };
    let way = |(_, at, yaw): &(String, Pos, f64)| -> Option<Link> {
        let (sin, cos) = yaw.to_radians().sin_cos();
        let mut narrowest: Option<(Pos, Pos)> = None;
        for k in ALONG {
            let middle = [at[0] + cos * k, at[1], at[2] - sin * k];
            let (Some(a), Some(b)) = (beside(middle, (sin, cos)), beside(middle, (-sin, -cos))) else { continue };
            // (Both on one side of a door turned across the grid's cells: nothing is told of the way through it by them.)
            if flat_distance(grid.position(a), grid.position(b)) < LEAST {
                continue;
            }
            if stepped(grid, a, b, *at) {
                return None;
            }
            let (a, b) = (grid.position(a), grid.position(b));
            if (a[1] - b[1]).abs() <= SILL && narrowest.is_none_or(|(p, q)| flat_distance(a, b) < flat_distance(p, q)) {
                narrowest = Some((a, b));
            }
        }
        narrowest.map(|(low, high)| Link { item: String::new(), low, high, one_way: false })
    };
    doors.iter().filter_map(way).collect()
}

/// Whether the steps a way takes ([`crate::map::route`]: from cell to cell, past no corner with a wall to either side) join `a` and
/// `b` by the door at `at`, going no farther off it than [`BESIDE`] and a stride.
fn stepped(grid: &Grid, a: Node, b: Node, at: Pos) -> bool {
    let (mut seen, mut open) = (vec![a], vec![a]);
    while let Some(node) = open.pop() {
        if node == b {
            return true;
        }
        let height = grid.position(node)[1] as f32;
        let to = |east: i32, north: i32| grid.floor_near(node.0 + east, node.1 + north, height, STEP);
        for (east, north) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let corner = east != 0 && north != 0;
            let Some(next) = to(east, north).filter(|_| !corner || to(east, 0).is_some() && to(0, north).is_some()) else { continue };
            if !seen.contains(&next) && flat_distance(grid.position(next), at) <= BESIDE + CELL {
                seen.push(next);
                open.push(next);
            }
        }
    }
    false
}

/// What the level's secret doors and walls have in their names.
const SECRET: &str = "Secret";
/// Those with it in their names that are no secret once one stands before them: the big door behind the statues of Lathander, a doorway on to the corridor of traps. (Held to be shut, the
/// party walked out of the crèche to come to the corridor some other way, and back in, for five minutes, 2026-12-29.)
const NO_SECRET: [&str; 1] = ["S_CRE_SecretSunPassageDoor"];

/// Whether a thing `named` so is a hidden door or wall, that stays shut until it is found: none that `leads` elsewhere, which is used as it stands, and no lever of one.
pub(super) fn is_secret(named: &str, leads: bool) -> bool {
    let holds = |words: [&str; 2]| words.iter().any(|w| named.contains(w));
    named.contains(SECRET) && holds(["Door", "Wall"]) && !holds(["Button", "Lever"]) && !leads && !NO_SECRET.iter().any(|open| named.starts_with(open))
}

/// Whether `a` and `b` are on the same side of the line `leaf`, as seen from above.
pub(super) fn same_side(leaf: super::barrier::Line, a: Pos, b: Pos) -> bool {
    let side = |p: Pos| (leaf[1][0] - leaf[0][0]) * (p[2] - leaf[0][2]) - (leaf[1][2] - leaf[0][2]) * (p[0] - leaf[0][0]);
    side(a) * side(b) > 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_illusory_wall_of_the_mermaid_s_cellar_is_walked_through() {
        let walls: Vec<Link> = seen_through("CTY_Main_A").collect();
        assert!(walls.iter().any(|link| link.item.is_empty() && flat_distance(link.low, [-2356.75, 8.15, -121.25]) < 0.1 && flat_distance(link.high, [-2354.25, 8.16, -121.25]) < 0.1));
        assert!(seen_through("WLD_Main_A").next().is_none());
    }

    #[test]
    fn a_door_that_leads_on_is_no_secret() {
        assert!(is_secret("S_SHA_SilentLibrary_SecretDoor", false));
        assert!(!is_secret("S_TELEPORT_SecretSunDoor", true) && !is_secret("S_CRE_SecretSunPassageDoor", false), "the way behind the statues of Lathander");
        assert!(!is_secret("S_GOB_SecretDoor_Lever", false));
    }

    #[test]
    fn a_door_without_ground_under_it_is_a_way_between_its_two_sides() {
        // A room and a street, a wall a metre thick between them, and ground in the gap of one of its two doors.
        let wall = |e: i32| (8..10).contains(&e);
        let cells = |plain: bool| (0..18).flat_map(|e| (0..18).map(move |n| (e, n, 1.0))).filter(|&(e, n, _)| !wall(e) || plain && (12..15).contains(&n)).collect::<Vec<_>>();
        let doors = |north: f64, yaw: f64| vec![("S_Door_1".to_string(), [4.5, 1.0, north], yaw)];
        let grid = Grid::of(cells(true));
        let through = doorways(&grid, &doors(3.25, 90.0));
        assert_eq!(through.len(), 1);
        let (a, b) = (through[0].low[0], through[0].high[0]);
        assert!(a.min(b) < 4.0 && a.max(b) > 5.0 && !through[0].one_way, "from one side to the other: {a} {b}");
        assert!(doorways(&grid, &doors(6.75, 90.0)).is_empty(), "ground under it: no link is needed");
        assert!(doorways(&grid, &doors(3.25, 0.0)).is_empty(), "turned along the wall: no ground to either side of it");
        assert!(doorways(&grid, &[("S_Door_2".to_string(), [4.5, 4.0, 3.25], 90.0)]).is_empty(), "on another floor");
    }

    #[test]
    fn a_door_turned_across_the_cells_is_a_way_where_its_two_sides_meet_at_a_corner_only() {
        // The House of Grief's Mapping Room (2026-12-16): a hall and a room whose ground meets at one corner of the grid, the door
        // turned by 35 degrees in the wall between them, the cells of its doorway on the room's side.
        let mut cells: Vec<(i32, i32, f32)> = (0..12).flat_map(|e| (11..20).map(move |n| (e, n, 1.0))).collect();
        cells.extend((7..11).map(|e| (e, 10, 1.0)));
        cells.extend((11..20).flat_map(|e| (0..10).map(move |n| (e, n, 1.0))));
        let grid = Grid::of(cells);
        let through = doorways(&grid, &[("S_Door_1".to_string(), [4.6, 1.0, 5.0], -35.0)]);
        assert_eq!(through.len(), 1, "{through:?}");
        let (a, b) = (through[0].low, through[0].high);
        assert!(a[2].max(b[2]) >= 5.0 && a[2].min(b[2]) < 5.0, "from the room to the hall: {a:?} {b:?}");
    }

    /// Eight by eight cells with a floor at each of `heights`.
    fn decks(heights: &[f32]) -> Grid {
        Grid::of((0..8).flat_map(|i| (0..8).flat_map(move |j| heights.iter().map(move |h| (i, j, *h)))).collect())
    }

    #[test]
    fn a_ladder_leads_to_the_next_floor_up_or_else_down() {
        // A hold at 2 m, a deck at 12 m over it, and a mast top at 30 m.
        let grid = decks(&[2.0, 12.0, 30.0]);
        let up = other_end(&grid, [2.25, 2.1, 2.25], "S_Ladder").unwrap();
        assert_eq!(up, [2.25, 12.0, 2.25], "from the hold: the deck, right above, not the mast top");
        let top = other_end(&grid, [2.25, 30.2, 2.25], "S_Ladder").unwrap();
        assert_eq!(top[1], 12.0, "from the top: the floor below");
        assert_eq!(other_end(&Grid::of(vec![(0, 0, 5.0)]), [0.25, 5.0, 0.25], "S_Ladder"), None, "one floor: no ladder's end");
    }

    #[test]
    fn a_ladder_whose_name_gives_its_height_leads_that_far() {
        assert_eq!(named_height("TOOL_Goblins_Ladder_4n5H_A_009"), Some(4.5));
        assert_eq!(named_height("TOOL_Ladder_Cliff_Granite_9H_A_000"), Some(9.0));
        assert_eq!(named_height("S_DEN_GruntingKid_Ladder"), None);
        // A step at 38.2 m under the gallery at 41 m, above a ladder's foot at 36.5 m.
        let grid = decks(&[36.5, 38.25, 41.0]);
        assert_eq!(other_end(&grid, [2.25, 36.5, 2.25], "TOOL_Goblins_Ladder_4n5H_A_009").unwrap()[1], 41.0);
        assert_eq!(other_end(&grid, [2.25, 36.5, 2.25], "S_Ladder").unwrap()[1], 38.25, "no height named: the nearest above");
        assert_eq!(other_end(&grid, [2.25, 36.5, 2.25], "S_Ladder_000_40c79f34-a39d-4495-9145-08a16cde2159_TOOL_Ladder_4n5H_A").unwrap()[1], 41.0, "its template names it");
        assert_eq!(other_end(&grid, [2.25, 36.5, 2.25], "TOOL_Ladder_12H_A").unwrap()[1], 38.25, "none that far: as before");
        assert_eq!(other_end(&grid, [2.25, 41.0, 2.25], "TOOL_Ladder_Rope_4n5H_A").unwrap()[1], 36.5, "hung from the top");
    }
}
