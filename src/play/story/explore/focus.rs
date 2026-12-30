//! What a pass of exploring walks to, of the unseen ground of its land (the user's rules of 2026-12-18: no roaming of land already
//! covered, return trips only for what is owed, every area set foot in).
//!
//! A pass named for some of its land's areas sees to their ground before the rest of the land. (Grymforge's pass, begun at the
//! goblins' pen two minutes after the party first stood in Grymforge, went on to the goblins' temple's rafters, its worg pens and the
//! myconids' colony for what they had left, Grymforge's ground waiting, 2026-12-18.) The bare ground left in an area the party set
//! foot in long ago (ground with no guide's place on it: no chest, person, quest, secret or way in) is walked back to by the land's
//! last pass only: what the passes before left of it lies on roofs, ledges and in pits, each a long walk. And the ground of the camps
//! is never walked to: a camp is had by camping, and no walk leads there.

use std::collections::BTreeMap;

use super::areas::camp;
use super::{guide, LOG};
use crate::log_info;
use crate::map::tiles::Tile;
use crate::map::Area;
use crate::play::story::walkthrough::{Goal, MAIN_LINE, TOWERS_WALK, TURNED_HALLS};
use crate::play::Player;

/// The passes named for some of their land's areas (by the names of the game's table, as `Area::listed` has them), whose ground each
/// sees to before the rest of the land. (Grymforge's area holds its shore as well; the lake stop of the rafts is no walk, only sailed
/// to, and is not named.)
const NAMED: [(&str, &[&str]); 2] = [("explore the Underdark and what was shut before", &["UND_Underdark", "UND_KuotoaVillage"]), ("explore Grymforge and the far shore", &["UND_KethericCity"])];

/// The passes that walk to the ground of their areas alone, all of it, and to none of the rest of their land nor to what is left to
/// do about it elsewhere: the pass, its areas, and those of them whose ground it leaves be all the same (an area inside another). (The user,
/// 2026-12-20, of the towers' prison and the colony under them, by their rows of the game's table: "edit code to make sure it is fully
/// explored and kill all enemies etc"; and of `INT`, `WYR_WyrmsCrossing` and `WYR_WyrmsRock`: "make sure that the bot fully code this to
/// explore everything there kill all enemies there". A hunt bound to the same ground follows each, `Ground::In`.) They are walked whatever
/// was explored of their land before: the first of them, cut short as every later pass of a land gone over is, ended as it began.
const ONLY: [(&str, &[&str], &[&str]); 8] = [
    (TURNED_HALLS, &["CRE_GithCreche"], &[]),
    ("explore all of the mind flayer colony", &["COL_MindflayerColony"], &[]),
    ("explore all of the Gauntlet of Shar", &["SHA_SharTemple"], &["SHA_Nightsong"]),
    ("explore all of Moonrise's prison", &["MOO_MoonriseDungeon"], &[]),
    (TOWERS_WALK, &["MOO_MoonriseTowers"], &["MOO_MoonriseDungeon"]),
    ("walk every corner of the astral plane's shore", &["INT"], &[]),
    ("walk every corner of Wyrm's Crossing", &["WYR_WyrmsCrossing"], &["WYR_WyrmsRock"]),
    ("walk every corner of Wyrm's Rock Fortress", &["WYR_WyrmsRock"], &[]),
];

/// Whether `tile`, of the Mountain Pass's land, lies in the githyanki's halls: the game's table has them, the monastery above them and the trail to it as one area, and the map has them a
/// thousand metres to the east.
fn in_the_halls(tile: &Tile) -> bool {
    tile.spot[0] >= 1000.0
}

/// Whether the pass `name` walks to the ground of its own areas alone (see [`ONLY`]).
pub(in crate::play::story) fn only(name: &str) -> bool {
    ONLY.iter().any(|(pass, ..)| *pass == name)
}

/// Whether the pass `name` walks into the areas the game's table lists under `listed`: into any, but for a pass kept to its own ([`ONLY`]).
pub(super) fn takes(name: &str, listed: &str) -> bool {
    ONLY.iter().find(|(pass, ..)| *pass == name).is_none_or(|(_, own, _)| own.contains(&listed))
}

/// The areas of `land` that the game's table lists under one of `listed`: the ground of a hunt kept to them (`Ground::In`).
pub(in crate::play::story) fn listed(player: &mut Player, land: &str, listed: &[&str]) -> Vec<Area> {
    player.travel.chart.maps.areas().iter().filter(|a| a.land == land && listed.contains(&a.listed.as_str())).cloned().collect()
}

/// How long ago an area was first set foot in for the bare ground left in it to be the land's last pass's, in seconds: an hour of
/// exploring sees to what of an area a walk leads to.
const LONG_AGO: u64 = 3600;

/// Of the unseen tiles `open` of `land`, those the pass `name` walks to now, and whether they are the ground of the areas it is named
/// for (left aside for the pass, the rest of the land's comes next: see [`widen`]).
pub(super) fn narrow(player: &mut Player, name: &str, land: &str, open: Vec<Tile>) -> (Vec<Tile>, bool) {
    let all = player.travel.chart.maps.areas();
    let mine: Vec<&Area> = all.iter().filter(|a| a.land == land).collect();
    if let Some((_, listed, except)) = ONLY.iter().find(|(pass, ..)| *pass == name) {
        // (All of it, the bare ground too, and nothing else: but no camp's, and not what lies in an area it leaves be.)
        let of = |names: &[&str]| -> Vec<&Area> { mine.iter().filter(|a| names.contains(&a.listed.as_str())).copied().collect() };
        let (own, left) = (of(listed), of(except));
        return (open.into_iter().filter(|t| in_any(t, &own) && !in_any(t, &left) && !in_camp(t, &mine) && (name != TURNED_HALLS || in_the_halls(t))).collect(), false);
    }
    // (The crèche's halls lie a land away from the pass: what its own walk left of them is not gone back for.)
    let halls_seen = land == "CRE_Main_A" && player.story.given_up.contains_key(TURNED_HALLS);
    let named = named_for(name, &mine);
    // (The party short of a gate's level walks all of it: the user, 2026-12-18, "i want all these fully explored surely can hit next level".)
    let last = player.story.explore.thorough || last_pass(name, land);
    let stood = &player.story.explore.visits.stood;
    let now = super::areas::gate::now();
    // (And back in the first act's lands for experience, the passes before the land's last walk to what pays in it, a quest, a fight, a person, a secret, a lever; the chests,
    // the things lying about and the bare ground wait for the last. The user, 2026-12-20: "character is just roaming around, edit it to focus more on earning exp in act 1".)
    let pays_only = xp_first(player, name, land);
    let open: Vec<Tile> = open
        .into_iter()
        .filter(|t| !in_camp(t, &mine) && !(halls_seen && in_the_halls(t)) && (last || in_any(t, &named) || !stale(t, &mine, stood, now)) && (!pays_only || guide::pays(land, t.key)))
        .collect();
    let focused: Vec<Tile> = open.iter().filter(|t| in_any(t, &named)).copied().collect();
    if focused.is_empty() {
        (open, false)
    } else {
        (focused, true)
    }
}

/// Whether the pass `name` of `land` walks only to what pays in experience: the party is back in the first act's lands to grow a level. (The last pass too: it walked to chests
/// and loot across 800 m of the map, none of which pays a point of experience, and the party sat a level short for an hour, 2026-12-20: "still roaming back and forth fix it".
/// With the level made the passes walk it all again.)
pub(super) fn xp_first(player: &Player, _name: &str, land: &str) -> bool {
    crate::play::story::walkthrough::progress::farming(player, land)
}

/// Leaves the ground `focused` of the areas the pass `name` is named for aside for this pass, none of it a walk or a journey off:
/// the rest of the land is walked to next. The step's word for the log.
pub(super) fn widen(player: &mut Player, name: &str, focused: &[Tile]) -> String {
    log_info!(LOG, "{name}: the {} places left of its own areas are scattered or shut: the rest of the land next", focused.len());
    player.story.explore.unreached.1.extend(focused.iter().map(|t| t.key));
    format!("{name}: on to the rest of the land")
}

/// The areas of `mine` (a land's) the pass `name` is named for.
fn named_for<'a>(name: &str, mine: &[&'a Area]) -> Vec<&'a Area> {
    let listed: &[&str] = NAMED.iter().find(|(pass, _)| *pass == name).map_or(&[], |(_, areas)| areas);
    mine.iter().filter(|a| listed.contains(&a.listed.as_str())).copied().collect()
}

/// Whether the pass `name` of `land` is the land's last exploring in the story's line (none comes after it there): it walks back to
/// whatever is left.
fn last_pass(name: &str, land: &str) -> bool {
    let Some(at) = MAIN_LINE.iter().position(|o| o.name == name) else { return true };
    !MAIN_LINE[at + 1..].iter().any(|o| o.level == land && matches!(o.goal, Goal::Explore))
}

/// The areas of `land` the pass `name` is named for.
pub(super) fn own(player: &Player, name: &str, land: &str) -> Vec<Area> {
    let listed: &[&str] = NAMED.iter().find(|(pass, _)| *pass == name).map_or(&[], |(_, areas)| areas);
    player.travel.chart.maps.areas_read().iter().flat_map(|all| all.iter()).filter(|a| a.land == land && listed.contains(&a.listed.as_str())).cloned().collect()
}

/// Whether `tile` lies in one of `areas`.
fn in_any(tile: &Tile, areas: &[&Area]) -> bool {
    areas.iter().any(|a| a.holds(tile.spot))
}

/// Whether `tile` lies in a camp of `mine` (a land's areas).
fn in_camp(tile: &Tile, mine: &[&Area]) -> bool {
    mine.iter().any(|a| camp(a) && a.holds(tile.spot))
}

/// Whether `tile` is bare ground (no guide's place) in areas of `mine` the party set foot in long before `now` (`stood`: when each
/// was first, in seconds of the calendar, 0 where it was before that was kept), and in none it did not.
fn stale(tile: &Tile, mine: &[&Area], stood: &BTreeMap<String, (i64, u64)>, now: u64) -> bool {
    if guide::guided(tile.key) {
        return false;
    }
    let holding: Vec<&&Area> = mine.iter().filter(|a| a.holds(tile.spot)).collect();
    !holding.is_empty() && holding.iter().all(|a| stood.get(&a.name).is_some_and(|(_, at)| now.saturating_sub(*at) > LONG_AGO))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::zones::Zone;

    /// An area of `WLD_Main_A` named `name` over the square from `west` to `west + 100` east and north.
    fn area(name: &str, west: f64) -> Area {
        let ground = vec![[west, 0.0], [west + 100.0, 0.0], [west + 100.0, 100.0], [west, 100.0]];
        Area { land: "WLD_Main_A".into(), name: name.into(), listed: name.into(), level: 4, zone: Zone { ground, low: -50.0, high: 50.0, berth: 0.0 } }
    }

    /// A tile of bare ground at `east`.
    fn tile(east: f64) -> Tile {
        Tile { key: [(east / 20.0) as i32, 2, 0], spot: [east, 0.0, 50.0] }
    }

    #[test]
    fn bare_ground_of_an_area_set_foot_in_long_ago_is_stale_and_a_guide_s_place_never() {
        let (old, new, camp_ground) = (area("FOR_Forest", 0.0), area("UND_Underdark", 200.0), area("CAMP", 400.0));
        let mine = [&old, &new, &camp_ground];
        let now = 1_000_000;
        let stood: BTreeMap<String, (i64, u64)> = [("FOR_Forest".to_string(), (3, now - 2 * LONG_AGO)), ("UND_Underdark".to_string(), (4, now - 60))].into();
        assert!(stale(&tile(50.0), &mine, &stood, now), "an area set foot in two hours ago");
        assert!(!stale(&tile(250.0), &mine, &stood, now), "one set foot in a minute ago");
        assert!(!stale(&tile(650.0), &mine, &stood, now), "ground in no area");
        let place = Tile { key: [100_001, 100_001, 0], spot: [50.0, 0.0, 50.0] };
        assert!(guide::guided(place.key) && !stale(&place, &mine, &stood, now), "a chest in the old area is owed");
        let before = [("FOR_Forest".to_string(), (0, 0))].into();
        assert!(stale(&tile(50.0), &mine, &before, now), "set foot in before the visits were kept");
        assert!(in_camp(&tile(450.0), &mine) && !in_camp(&tile(50.0), &mine));
    }

    #[test]
    fn the_underdark_and_grymforge_passes_see_to_their_areas_and_the_wild_country_s_last_pass_comes_last() {
        let (grymforge, underdark, forest) = (area("UND_KethericCity", 0.0), area("UND_Underdark", 200.0), area("FOR_Forest", 400.0));
        let mine = [&grymforge, &underdark, &forest];
        let names = |pass: &str| named_for(pass, &mine).iter().map(|a| a.listed.clone()).collect::<Vec<_>>();
        assert_eq!(names("explore Grymforge and the far shore"), ["UND_KethericCity"]);
        assert_eq!(names("explore the Underdark and what was shut before"), ["UND_Underdark"]);
        assert!(names("explore the wild country").is_empty(), "the whole land");
        assert!(takes("explore the wild country", "UND_Underdark"), "a land's pass walks into any of its areas");
        assert!(only("explore all of Moonrise's prison") && only("explore all of the mind flayer colony") && !only("explore the wild country"));
        for (pass, own, left) in ONLY {
            assert!(MAIN_LINE.iter().any(|o| o.name == pass && matches!(o.goal, Goal::Explore)), "{pass}: a pass of the line");
            assert!(!own.is_empty() && left.iter().all(|a| !own.contains(a)), "{pass}: its own areas, and none of them left be");
            assert!(takes(pass, own[0]) && !takes(pass, "MOO_MoonriseTower"), "{pass}: walks into its own areas and no other");
        }
        for (pass, _) in NAMED {
            assert!(MAIN_LINE.iter().any(|o| o.name == pass && o.level == "WLD_Main_A" && matches!(o.goal, Goal::Explore)), "{pass}: a pass of the line");
            assert!(!last_pass(pass, "WLD_Main_A"), "{pass}: the wild country is explored after it");
        }
        assert!(!last_pass("explore the wild country", "WLD_Main_A"));
        assert!(last_pass("explore what is left of the wild country", "WLD_Main_A"));
        assert!(last_pass("explore the Mountain Pass", "CRE_Main_A"), "a land's only pass");
    }
}
