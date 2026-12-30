//! The doors, hatches and holes that lead elsewhere: where each sets its user down (the level's files tell), which can
//! be used now (not the locked, not those too small for anybody, not those found to lead nowhere).

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::ladders::{CROSSINGS, DROPS, GATES};
use super::{apart, end, Chart, LOCKS_AGE, LOG, NO_JUMP_AGE, SAME_MISS};

/// Set once the Arcane Tower's generator is fed a Sussur bloom (the lifts run, the turrets stop).
const TOWER_POWER: &str = "UND_ArcaneTower_MainPowerOn_9423ae80-9b08-4fda-95c6-1832f753ca2b";
use crate::bridge::osi::{flat_distance, guid, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::map::grid::Grid;
use crate::map::route::{joined_within, Leg, Link, FALL, LEAP, LINK_REACH};
use crate::map::LevelMap;
use crate::play::story::explore::barred;
use crate::play::story::loot::lock::{self, Picked};
use crate::play::story::walkthrough::Goal;
use crate::play::{Player, Step};

/// What the names of holes the party's characters are not to go through say: those made for the small and the tiny, the
/// goblins' crawl-holes between the floors of their camp and the children's into their hideout. Used by the party they
/// set all of it down metres off at once, which to whoever watches is a teleport.
const HOLES: [&str; 4] = ["SmallHole", "TinyHole", "GoblinHole", "ThieflingSmall"];
/// What the name of a hole says that an objective has the host creep through, made small for it.
const SMALL_HOLE: &str = "TeleporterHole_Small";
/// What the names of the story's unseen helpers say: nothing a player can click. The dark lake's raft has one at either
/// shore that sets its user down across the water, alone: taken for ways, the host went over by one and the others
/// after it one at a time, a party in two halves on two shores. The raft is boarded, and carries the party as one.
const UNSEEN: &str = "InvisibleHelper";
/// How near where it was used a user is still found when a door that leads elsewhere did nothing.
const STILL_THERE: f64 = 4.0;
/// How far off a door that leads elsewhere may set its user down for it to be taken in a fight, in metres: one that sets it down
/// farther takes it out of the fight. (Two of the party went down the chapel's door after a bandit 22 m off, came out 130 m away
/// out of the fight, and the host fought on with one, 2026-12-17.)
const FIGHT_PASSAGE: f64 = 30.0;

/// How long the jumps given up for one led are lifted for the host they pen in: it gets off, and none is tried back up.
const LIFTED_FOR: Duration = Duration::from_secs(20);
/// How near a jump seen made a spot lies to be one of its own, in metres.
const PROVEN_NEAR: f64 = 2.0;

impl Chart {
    /// Whether the host waits at a door that leads elsewhere, or at the brink of a gap, for the others to come up to it.
    pub(crate) fn gathers(&self) -> bool {
        self.waiting.as_ref().is_some_and(|(_, since)| since.elapsed() < WAITED * 3)
    }

    /// Whether the way followed to `target` has ended where the walker stands at `from`, short of it.
    pub(crate) fn ended(&self, target: &str, from: Pos) -> bool {
        self.way.as_ref().is_some_and(|w| w.target == target && w.legs.last().is_none_or(|leg| apart(end(leg), from) <= ENDED))
    }

    /// The spots no jump starts or lands about now (those banned or refused, bar the jumps seen made).
    pub(super) fn no_jumps(&self) -> Vec<Pos> {
        let level = &self.fixtures.level;
        let proven = |spot: &Pos| super::ladders::PROVEN.iter().any(|(on, at)| on == level && flat_distance(*at, *spot) <= PROVEN_NEAR);
        let known = super::ladders::REFUSING.iter().filter(|(on, _)| on == level).map(|(_, at)| *at);
        let kept_off = |when: &Instant, times: usize| when.elapsed() < NO_JUMP_AGE[times.min(NO_JUMP_AGE.len()) - 1];
        let banned = self.missed_jumps.iter().filter(|(_, when, times, on)| on == level && kept_off(when, *times)).map(|(spot, ..)| *spot);
        let lifted = self.lifted.is_some_and(|t| t.elapsed() < LIFTED_FOR);
        let given_up = self.given_up.iter().filter(|(on, _)| on == level && !lifted).map(|(_, spot)| *spot);
        banned.chain(given_up).filter(|spot| !proven(spot)).chain(known).chain(super::ladders::boarded_up(level)).collect()
    }

    /// The spots of the jumps given up for one led that lie within `near` metres of `from`.
    pub(super) fn given_up_about(&self, from: Pos, near: f64) -> Vec<Pos> {
        self.given_up.iter().filter(|(on, spot)| *on == self.fixtures.level && flat_distance(*spot, from) <= near).map(|(_, spot)| *spot).collect()
    }

    /// Notes that one led was told a jump between `spots` three times and made none: no jump starts or lands about them for the rest of
    /// the run, however little else is left to try (the misses are let go of then, and the party was held at one gap for six minutes,
    /// jumping and being called back and going round, 2026-12-20). Not kept across runs: a restart tries the gap afresh.
    pub(crate) fn give_up_jump(&mut self, spots: &[Pos]) {
        let level = self.fixtures.level.clone();
        for spot in spots {
            if !self.given_up.iter().any(|(on, at)| *on == level && flat_distance(*at, *spot) <= SAME_MISS) {
                self.given_up.push((level.clone(), *spot));
            }
        }
    }
}

/// How much higher over a gap the way back up from a jump down goes at the least for the router not to plan it of itself, how much at the most, and how far across, in metres: a jump back up
/// of 2.3 m over 4 m was made by all four.
const BACK_UP: (f64, f64, f64) = (0.9, 2.35, 4.1);

impl super::Fixtures {
    /// Notes that the host has jumped down from `from` to `landing` where no walk joins the two: the way back up, where it is one a character jumps. (Down onto the sunken floor of the
    /// colony's vault the router planned two jumps, and none back: twice in one act a save was loaded to get out of such a place, 2026-12-25.)
    pub(super) fn back_up(&mut self, from: Pos, landing: Pos) {
        let rise = from[1] - landing[1];
        let known = |l: &Link| l.item == LEAP && [(l.low, l.high), (l.high, l.low)].iter().any(|(a, b)| flat_distance(*a, landing) < 1.0 && flat_distance(*b, from) < 1.0);
        if (BACK_UP.0..=BACK_UP.1).contains(&rise) && flat_distance(from, landing) <= BACK_UP.2 && !self.links.iter().any(known) {
            self.links.push(Link { item: LEAP.to_string(), low: landing, high: from, one_way: false });
        }
    }
}

/// How near the host the others stand before a door that leads elsewhere is used, in metres.
const BESIDE_DOOR: f64 = 6.0;
/// How long the host waits at such a door for them before it uses it all the same.
const WAITED: Duration = Duration::from_secs(20);
/// How near the end of the way followed the walker has come to it, in metres (a height counted double).
const ENDED: f64 = 2.5;

/// Whether the host may use `door` yet: at once unless the door leads elsewhere, in which case once the others stand
/// beside it (those who lag are called), or after [`WAITED`]. Such a door carries the whole party from wherever each
/// stands: companions ten metres off were seen to be carried through it, which to whoever watches is a teleport.
pub(super) fn party_at(player: &mut Player, who: &str, door: &str) -> Result<bool, BridgeError> {
    gather(player, who, door, false)
}

/// [`party_at`] for a door the map knows nothing of, that an objective leaves a place by: the others stand beside it before it is used.
/// (The throne room's exit sets its user down in the middle of the goblins' camp, 670 m off, and carried nobody: the host fought the whole
/// camp alone for forty seconds and fell, 2026-12-18: "cant be 1 man fighting whole goblin army".)
pub(crate) fn gathered(player: &mut Player, who: &str, door: &str) -> Result<bool, BridgeError> {
    gather(player, who, door, true)
}

/// Whether the others stand beside `door` (see [`party_at`]); `forced` where the door is one to wait at though no link of the map's leads
/// elsewhere by it.
fn gather(player: &mut Player, who: &str, door: &str, forced: bool) -> Result<bool, BridgeError> {
    let leads = forced || player.travel.chart.fixtures.links.iter().any(|l| l.one_way && l.item == door);
    // (A locked one is seen to while they come: seven seconds went by before Astarion was called to the lock of Golbraith's hatch, twelve metres from him, 2026-12-30.)
    if !leads || !player.story.host().is_some_and(|host| same(host, who)) || player.bridge.is("IsLocked", door)? {
        return Ok(true);
    }
    let lagging = crate::play::story::travel::strays(player, who, BESIDE_DOOR, false)?;
    // (Chained to the host, as a player drags the portraits together: a door carries those linked to its user, and only those. Astarion stood by the
    // portal to Ramazith's Tower unlinked, and the three others fought Lorroakan without him, five kilometres off, 2026-12-22.)
    let mut loose = Vec::new();
    for member in crate::play::story::party(player)? {
        if !same(&member, who) && !crate::play::story::travel::linked(player, &member, who)? {
            loose.push(member);
        }
    }
    if lagging.is_empty() && loose.is_empty() {
        // (Whoever was led here is told no more of it first: on its last step to the colony's portal Lae'zel stayed behind as the three others went out by it, a kilometre off, and no camp
        // was to be had for three minutes, 2026-12-25.)
        if player.travel.chart.waiting.take().is_some_and(|(at, _)| at == door) {
            for member in crate::play::story::party(player)?.into_iter().filter(|member| !same(member, who)) {
                player.bridge.forget_orders(&member)?;
            }
        }
        return Ok(true);
    }
    let since = match &player.travel.chart.waiting {
        Some((at, since)) if at == door && since.elapsed() < WAITED * 3 => *since,
        _ => {
            log_info!(LOG, "waiting at {door} for the others before it is used");
            let now = Instant::now();
            player.travel.chart.waiting = Some((door.to_string(), now));
            now
        }
    };
    // (Who lags is carried through with the rest where it is linked: nobody unlinked is left behind for want of a moment more.)
    if since.elapsed() >= WAITED && (loose.is_empty() || since.elapsed() >= WAITED * 2) {
        return Ok(true);
    }
    for member in loose {
        log_info!(LOG, "chaining {member} to the party before {door} is used");
        player.bridge.call("AttachToPartyGroup", &[json!(member), json!(who)])?;
    }
    if let Some(here) = player.bridge.position(who)? {
        for member in lagging {
            super::lead(player, &member, here)?;
        }
    }
    Ok(false)
}

impl Chart {
    /// Whether the host stands at such a door for the others to come, no longer than it waits there at the most: that is no standing about.
    /// (The way down to the submersible was given up after a quarter of a minute of it, 2026-12-22.)
    pub(crate) fn waits_for_party(&self) -> bool {
        self.waiting.as_ref().is_some_and(|(_, since)| since.elapsed() < WAITED * 2)
    }
}

/// How near where a passage comes out one who went through it by itself is through, in metres (height counted).
const THROUGH_IT: f64 = 4.0;
/// How long one who goes through a passage by itself is not linked to the others, at the longest.
const PASSING: Duration = Duration::from_secs(10);

/// Has the companion `who` go through `door`, which comes out at `far`, by itself where not all the others stand beside it: it is
/// unlinked from them first. (The game carries all who are linked through with whoever uses such a door. Gale, sent alone to the hatch
/// on the Elfsong's roof, took the three others along from 31 m off, and Lae'zel took all of them back up by the ladder five seconds
/// later: the party flitted to and fro across the roofs, 2026-12-16.)
pub(super) fn by_itself(player: &mut Player, who: &str, door: &str, far: Pos) -> Result<(), BridgeError> {
    let leads = player.travel.chart.fixtures.links.iter().any(|l| l.one_way && l.item == door);
    let Some(host) = player.story.host().filter(|host| leads && !same(host, who)).map(str::to_string) else { return Ok(()) };
    if crate::play::story::travel::strays(player, who, BESIDE_DOOR, true)?.is_empty() {
        return Ok(());
    }
    if crate::play::story::travel::linked(player, who, &host)? {
        log_info!(LOG, "{who} goes through the {door} by itself: unlinked first, so that it carries nobody along");
        player.bridge.call("DetachFromPartyGroup", &[json!(who)])?;
    }
    player.travel.chart.passing.insert(guid(who).to_string(), (far, Instant::now()));
    Ok(())
}

/// Whether `who` is still on its way through a passage by itself (see [`by_itself`]): it is linked to nobody meanwhile.
pub(crate) fn passing(player: &mut Player, who: &str) -> Result<bool, BridgeError> {
    let Some((far, since)) = player.travel.chart.passing.get(guid(who)).copied() else { return Ok(false) };
    let through = player.bridge.position(who)?.is_some_and(|at| super::apart(at, far) <= THROUGH_IT);
    if through || since.elapsed() > PASSING {
        player.travel.chart.passing.remove(guid(who));
        return Ok(false);
    }
    Ok(true)
}

/// The ways the story makes, which no level's file tells of: using the item plays a scene and moves the party
/// (Act1_UND_TransitionCinematic.txt). Each is the item, where one stands to use it (the temple's stairs go down a shaft,
/// their own spot ten metres below any ground) and where it takes the party: the defiled temple's stairs down to the
/// Underdark and back up, and the Zhentarim's lift once it is mended. Without them the whole Underdark was a land no way
/// led to.
pub(super) const STORY_WAYS: [(&str, &str, &str); 14] = [
    // (Ramazith's Tower: the buttons "Below" and "Above" of its middle floor and its lowest, where the staff Markoheshkir and the Robe of the Weave are. Magic does it, not the files'
    // way of a door, and in no run had the party come down there, 2026-12-27; bg3.wiki, Ramazith's Tower.)
    (TOWER_BELOW, TOWER_BELOW, "S_RamazithTraps_Plaque_Above_83bc3728-debc-4828-b228-dbf274c3884c"),
    (TOWER_ABOVE, TOWER_ABOVE, "S_RamazithTraps_Plaque_Below_78261f49-b6df-4f33-b775-3911388fbf38"),
    (TEMPLE_STAIRS_DOWN, TEMPLE_TOP, TEMPLE_FOOT),
    // (The cliff ladder down into the Festering Cove hangs fifteen metres from the Underdark's beach, its own spot at its
    // foot, under any ground: stood at where the cove's ladder out sets a comer down, at its head. No way led into the cove.)
    ("S_UND_KuoToa_EntranceLadder_0f909361-5e0c-4ca7-b06d-d3216e63d073", "cdcdda54-b60d-4a40-9781-b7ea62ee55d9", "f90a7e5c-7d2c-464a-8752-844024f59eaf"),
    // (Moonrise's stairs down to its prison lie under the antechamber's floor, on no ground of the map: stood at where the
    // stairs up set a comer down, they are used from there. Taken for unreachable, Minthara was never come to.)
    (
        "S_MOO_StairsToPrison_78b1cd2c-0edb-441d-a389-6163ba7dba48",
        "S_MOO_GroundFloorArrivalPos_4d07d42c-4701-4c7e-ad7a-847540281d37",
        "S_MOO_PrisonFloorArrivalPos_b75ef493-e0ef-41c9-944e-e2ddcfd80384",
    ),
    // (The shadow-cursed lands' cellars, whose doors carry no way in the level's file (their templates' own): the Last
    // Light Inn's cellar (the meenlocks' lair beyond its breakable wall: not by the vine ladder, whose landing no walk
    // leaves, the game's own walk then taking the party up it and back), the Mason's Guild's basement and the House of
    // Healing's morgue (its way out), with fights the hunt had no walk to.)
    (HAVEN_CELLAR_DOOR, HAVEN_CELLAR_DOOR, HAVEN_CELLAR_STAIRS),
    (HAVEN_CELLAR_STAIRS, HAVEN_CELLAR_STAIRS, HAVEN_CELLAR_DOOR),
    (MASONS_HATCH, MASONS_HATCH, MASONS_LADDER),
    (MASONS_LADDER, MASONS_LADDER, MASONS_HATCH),
    (MORGUE_OUT, MORGUE_OUT, MORGUE_LANDING),
    ("S_SHA_TempleAccess_StairsDownstairs_3780fa8f-9257-4998-81c4-1b28c293b26e", TEMPLE_FOOT, TEMPLE_TOP),
    (
        "S_PLA_ZhentDungeon_LiftDown_2e18ea36-cf07-49df-a3f6-f98ec020e4af",
        "S_PLA_ZhentDungeon_LiftDown_2e18ea36-cf07-49df-a3f6-f98ec020e4af",
        "S_UND_Elevetor_FromCaravanSerai_905f9fe5-b31b-4595-97cd-ea51d4f08be8",
    ),
    // (The way down behind the teahouse's fireplace: its portal lies five metres under the floor, on no ground of the map ("the map's way
    // ends here, 7 m from" it, and the party stood at the hearth for the whole of its five minutes, 2026-12-18). Stood at the illusion over
    // the hearth, the portal is used from there and the engine walks the stairs; the way up sets the party down at the hearth again.
    // (Each comes out where the level's file says: the trigger `S_HAG_HagLair_ToTeaHouse` that once stood for the lair's top lies in the
    // teahouse, five metres from the hearth, where the way up comes out. The way down led from the hearth to the hearth, the fireplace
    // open and the hag fled to her lair, and the Overgrown Tunnel was told as no way into, 2026-12-18.))
    (HAG_PORTAL_DOWN, HAG_HEARTH, HAG_LAIR_TOP),
    (HAG_PORTAL_UP, HAG_PORTAL_UP, HAG_TEAHOUSE_LANDING),
];
/// The portal behind the teahouse's fireplace that carries one down to the Hag's lair.
const HAG_PORTAL_DOWN: &str = "S_HAG_HagLair_PortalToLair_b9e148b4-7b9b-45e5-bef4-f0673fffc93e";
/// The portal in the lair that carries one up to the teahouse.
const HAG_PORTAL_UP: &str = "S_HAG_HagLair_PortalToTeaHouse_9f66fbab-b85e-4246-8078-a3989513582f";
/// The illusion over the teahouse's hearth: the ground one stands on to use the portal behind it.
const HAG_HEARTH: &str = "S_HAG_HagLairAccess_FireIllusion_66b0ba70-059e-47ec-81c7-8434ab263f79";
/// Where the portal down sets one in the lair, at the top of its stairs (the portal's own target in the level's file, about
/// [-285, 21, 571]).
const HAG_LAIR_TOP: &str = "5d936bc8-f3cb-40ee-814a-d9291550283c";
/// Where the portal up sets one in the teahouse, by the hearth (the portal's own target in the level's file).
const HAG_TEAHOUSE_LANDING: &str = "S_HAG_HagLair_ToTeaHouse_96663c68-8d9b-4793-ad30-89fd08efd77a";
/// The Last Light Inn's cellar door, and the stairs up out of the cellar.
const HAVEN_CELLAR_DOOR: &str = "S_Door_HavenCellarEntry_0ab0a1e5-9a71-4038-94f9-6ad3f990a534";
/// The stairs up out of the inn's cellar.
const HAVEN_CELLAR_STAIRS: &str = "S_HAV_Cellar_StairsUp_8b46f537-047c-4909-b524-d934e796122c";
/// Where the morgue's door out sets the party down, by the House of Healing (the trigger it leads to in the level's file, at [-256, 24, 12]; held to be the passage on the lake's shore,
/// 130 m from there, which leads into the caves under the morgue and is one of the level's own).
const MORGUE_LANDING: &str = "94d0074e-dc9f-49c8-bb49-1aef20b8a736";
/// The morgue's door out.
const MORGUE_OUT: &str = "S_Door_MorgueInterior_Teleport_a2f480f2-d02f-4c63-bb2f-906d04ee8223";
/// The Mason's Guild's hatch down to its basement.
const MASONS_HATCH: &str = "S_TWN_MasonsGuild_HatchToBasement_ccb81739-f582-406d-ae54-a4a46aab7030";
/// The basement's ladder up to the hatch.
const MASONS_LADDER: &str = "S_TELEPORT_Ladder_MasonGuildCellar_c12de602-f25c-46c3-9442-519c03ec3fc9";
/// The defiled temple's stairs down.
const TEMPLE_STAIRS_DOWN: &str = "S_GOB_TempleAccess_Stairs_79bd8cb0-c407-49f3-b35b-9a5c9da9f20a";
/// Where one stands at the top of them.
const TEMPLE_TOP: &str = "S_GOB_TempleAccess_TriggerUpstairs_67b88035-5a5c-4303-bf67-daa9b04497e5";
/// Where one stands at their foot.
const TEMPLE_FOOT: &str = "S_SHA_TempleAccess_TriggerDownstairs_c00e302b-4c70-48a1-94c4-5b72619f0983";

/// The button on the middle floor of Ramazith's Tower that sets the party down on its lowest, and the one there that takes it up again.
pub(crate) const TOWER_BELOW: &str = "S_Ramazith_LeverTrap_Beyond_f5824998-4a17-42fd-8dcf-1748f565b258";
/// (See [`TOWER_BELOW`].)
pub(crate) const TOWER_ABOVE: &str = "S_Ramazith_LeverTrap_Beyond_002_c93dd308-94ce-4d39-afc8-e05423442690";

/// Whether the game's `answer` to `GetCanInteract` is that nobody may use the thing (one it does not know tells nothing).
fn nobody_may(answer: &Value) -> bool {
    answer.get("ok").and_then(Value::as_bool) == Some(true) && answer.pointer("/args/1").and_then(Value::as_i64) == Some(0)
}

/// Whether `item` is one of the story's own ways (see [`STORY_WAYS`]): a passage, never a door to open on a walk past it.
pub(super) fn story_way(item: &str) -> bool {
    STORY_WAYS.iter().any(|(way, ..)| *way == item)
}

/// What one stands by to use `item`: for one of the story's own ways used from another spot than its own, that spot (the teahouse's portal lies seven metres from any ground, and the hag's
/// whole quest was told as one no walk leads to, 2026-12-25); else `item`.
pub(crate) fn stood_by(item: &str) -> &str {
    STORY_WAYS.iter().find(|(way, ..)| *way == item).map_or(item, |(_, stand, _)| stand)
}

/// Where a walk from `from` to `target` at `to` is aimed: where `target` leads, where it is one of the story's ways used from another
/// spot than its own and the walker is not through it yet, so that the way goes by where one stands to use it and uses it there. (The
/// teahouse's portal lies under the floor behind the hearth, on no ground of the map: an objective sent to use it walked to the ground
/// nearest its own spot, seven metres from it, and stood there, 2026-12-18.) Elsewhere `to`.
pub(super) fn aimed_through(player: &Player, target: &str, from: Pos, to: Pos) -> Pos {
    let from_elsewhere = STORY_WAYS.iter().any(|(item, stand, _)| *item == target && stand != item);
    let link = player.travel.chart.fixtures.links.iter().find(|l| l.one_way && l.item == target);
    link.filter(|l| from_elsewhere && flat_distance(l.high, from) > super::THROUGH.0).map_or(to, |l| l.high)
}

/// Whether the passage `door` is a hole the party is not to go through (see [`HOLES`]), or a helper nobody sees
/// ([`UNSEEN`]).
pub(crate) fn a_hole(door: &str) -> bool {
    HOLES.iter().any(|w| door.contains(w)) || door.contains(UNSEEN)
}

/// The links of the doors that lead elsewhere (`leading`: each one and where it sets its user down), where both
/// ends stand now (where the game does not say, a trigger's spot is the level's file's: `map.spots`).
pub(super) fn passages(player: &Player, leading: &[(String, String)], map: &LevelMap) -> Result<Vec<Link>, BridgeError> {
    let mut out = Vec::new();
    let leading: Vec<&(String, String)> = leading.iter().filter(|(door, _)| !a_hole(door)).collect();
    let asks: Vec<Value> = leading.iter().flat_map(|(door, to)| [door, to].map(|id| json!({ "query": "GetPosition", "args": [id, null, null, null] }))).collect();
    let answers = player.bridge.batch(&asks)?;
    let spot = |k: usize| {
        let said = answers.get(k).filter(|a| a.get("ok").and_then(Value::as_bool) != Some(false));
        (1..4).map(|i| said.and_then(|a| a.pointer(&format!("/args/{i}"))).and_then(Value::as_f64)).collect::<Option<Vec<f64>>>().map(|v| [v[0], v[1], v[2]])
    };
    for (i, (door, to)) in leading.iter().enumerate() {
        if let (Some(at), Some(to)) = (spot(2 * i), spot(2 * i + 1).or_else(|| map.spots.get(guid(to)).copied())) {
            out.push(Link { item: door.clone(), low: at, high: to, one_way: true });
        }
    }
    // (The story's own ways beside the files': those of another level have no spot now, and are left out.)
    for (item, stand, to) in STORY_WAYS {
        if let (Some(at), Some(to)) = (player.bridge.position(stand)?, player.bridge.position(to)?) {
            out.retain(|link| link.item != item);
            out.push(Link { item: item.to_string(), low: at, high: to, one_way: true });
        }
    }
    let sunk = used_from_landings(&map.grid, &out);
    out.extend(sunk);
    Ok(out)
}

/// How far a door's own spot may lie above or below the floor it is used from before that floor is not taken for its own.
const SUNK: f64 = 2.5;
/// How near each other a door and where its way back sets one down lie. (The Owlbear Nest's mouth lies twelve metres from where its
/// way out sets one down, on the slope before it, and its own spot on a sliver of floor walled off from the cave's: the nest was "no
/// way into" for hours, its door "open" and "no walk", 2026-12-18. Of the land's doors, only the nest's pair lies between ten and
/// fifteen metres apart with its own floor cut off.)
const PAIRED: f64 = 15.0;
/// How far about a door its own floor is walked over to see whether it is the one the way back comes out on.
const ABOUT_A_DOOR: f64 = 25.0;

/// The doors among `links` whose own spot lies on no floor the way back comes out on, once more, as used from where that way back sets a
/// comer down. (The hatch of the Elfsong's kitchen has its spot four and a half metres under the kitchen's floor, as Moonrise's
/// prison stairs have theirs under the hall's: no way led through it, and the cellar's cask and the githyanki behind it were given
/// up, 2026-12-16. The engine walks the few steps from there itself. And the door from the Foundry's laboratory up to its ground floor
/// has a walled-in strip of floor behind it, nearer than the room's: the one way out led over a crate by two jumps, the first was refused,
/// and the party stood in the control centre, 2026-12-17.)
pub(super) fn used_from_landings(grid: &Grid, links: &[Link]) -> Vec<Link> {
    let near = |a: Pos, b: Pos| flat_distance(a, b) < PAIRED;
    let mut out = Vec::new();
    for link in links {
        let own = grid.nearest(link.low, LINK_REACH).map(|node| grid.position(node));
        let elsewhere = |at: Pos| own.is_none_or(|own| (own[1] - at[1]).abs() > SUNK || !joined_within(grid, own, at, ABOUT_A_DOOR));
        let back = links.iter().filter(|back| back.item != link.item && near(back.low, link.high) && near(back.high, link.low));
        let stood = back.map(|back| back.high).filter(|at| (at[1] - link.low[1]).abs() < 2.0 * SUNK && elsewhere(*at));
        let stood = stood.min_by(|a, b| flat_distance(*a, link.low).total_cmp(&flat_distance(*b, link.low)));
        // (Or, with no way back beside it, from the room before it.)
        let stood = stood.or_else(|| crate::map::falls::beside_a_patch(grid, grid.nearest(link.low, LINK_REACH)?, link.low).map(|node| grid.position(node)));
        out.extend(stood.map(|low| Link { low, ..link.clone() }));
    }
    out
}

/// The level's links as they can be used now: without the doors that lead elsewhere and are locked (which doors
/// are is looked at again every [`LOCKS_AGE`]).
pub(super) fn usable(player: &mut Player) -> Result<Vec<Link>, BridgeError> {
    let bridges = open_gaps(player)?;
    if player.travel.chart.fixtures.locked.as_ref().is_none_or(|(at, _)| at.elapsed() > LOCKS_AGE) {
        let doors: Vec<String> = player.travel.chart.fixtures.links.iter().filter(|l| l.one_way).map(|l| l.item.clone()).collect();
        let mut locked = BTreeSet::new();
        let asks: Vec<Value> = doors.iter().map(|d| json!({ "query": "IsLocked", "args": [d, null] })).collect();
        let answers = player.bridge.batch(&asks)?;
        locked.extend(doors.iter().zip(&answers).filter(|(_, a)| a.pointer("/args/1").and_then(Value::as_i64) == Some(1)).map(|(d, _)| d.clone()));
        player.travel.chart.fixtures.keyed = keyed(player, &locked)?;
        // (A ladder of wood burns: the one up to the Stone Lord's valves went with the first fireball thrown at their guards, and was
        // walked to and ordered up again and again, 2026-12-16. A leap is no thing of the game's: asked after by its name it was "destroyed", and
        // none of the jumps the router is told of was taken from that day on, 2026-12-22.)
        // (Nor is a gate the story destroys to open it, nor a wall broken down: the way through Spaw's was held to be gone once it stood open, 2026-12-25.)
        let burns = |l: &&Link| !l.one_way && !l.item.is_empty() && l.item != LEAP && !GATES.iter().any(|gate| gate.1 == l.item);
        let ladders: Vec<String> = player.travel.chart.fixtures.links.iter().filter(burns).map(|l| l.item.clone()).collect();
        let asks: Vec<Value> = ladders.iter().map(|l| json!({ "query": "IsDestroyed", "args": [l, null] })).collect();
        let answers = player.bridge.batch(&asks)?;
        player.travel.chart.fixtures.gone = ladders.into_iter().zip(&answers).filter(|(_, a)| a.pointer("/args/1").and_then(Value::as_i64) == Some(1)).map(|(l, _)| l).collect();
        // (And what is not there to be used: the portal to the House of Hope stands in the Devil's Fee only once the ritual is done. Taken
        // for a way, it led the party over the roofs after it, to and fro, 2026-12-17.)
        let asks: Vec<Value> = doors.iter().map(|d| json!({ "query": "IsOnStage", "args": [d, null] })).collect();
        let answers = player.bridge.batch(&asks)?;
        let ringed = super::climbing::ring_had(player)?;
        let hidden = |d: &str| !story_way(d) && !(ringed && super::climbing::shown_by_the_ring(d));
        let away = doors.iter().zip(&answers).filter(|(d, a)| hidden(d) && a.pointer("/args/1").and_then(Value::as_i64) == Some(0)).map(|(d, _)| d.clone());
        player.travel.chart.fixtures.gone.extend(away);
        // (Nor what the game lets nobody use as yet: the stair under the wolf's statue in the druids' library, its four runes unlit, was gone down for the spear in the vault, 2026-12-29. No player can.)
        let asks: Vec<Value> = doors.iter().map(|d| json!({ "query": "GetCanInteract", "args": [d, null] })).collect();
        let answers = player.bridge.batch(&asks)?;
        let kept = doors.iter().zip(&answers).filter(|(d, a)| hidden(d) && nobody_may(a)).map(|(d, _)| d.clone());
        player.travel.chart.fixtures.gone.extend(kept);
        // (The Arcane Tower's lifts are dead until its generator has power: a button of one only waited for a platform that never came, under the hall's
        // turrets, 2026-12-19.)
        if !player.bridge.flag(TOWER_POWER, crate::play::story::NULL_GUID)? {
            let dead: Vec<String> = player.travel.chart.fixtures.links.iter().filter(|l| l.one_way && l.item.contains("S_UND_ArcaneTeleport_Button_")).map(|l| l.item.clone()).collect();
            player.travel.chart.fixtures.gone.extend(dead);
        }
        // (Nor does a wall let anybody through that this party has nothing to break with.)
        let walls: Vec<String> = player.travel.chart.fixtures.links.iter().filter(|l| super::ladders::is_boarded(&l.item)).map(|l| l.item.clone()).collect();
        let walls = crate::play::story::strikes::blows::withstanding(player, walls)?;
        player.travel.chart.fixtures.gone.extend(walls);
        look_from_afar(player, &locked)?;
        player.travel.chart.fixtures.locked = Some((Instant::now(), locked));
    }
    // (A locked passage is on the way for a host with thieves' tools, which picks it as it comes to it: the crypt under
    // the chapel is behind three locked ones, and was never entered.)
    let picks = match player.story.host() {
        Some(host) => crate::play::story::loot::lock::equipped(player, host)?,
        None => false,
    };
    // (Nor into ground the party keeps out of, from outside it, while it explores or hunts: a way to somewhere else ran in
    // through the goblins' temple and out again, and its guards offered the party their prison. From inside, every way
    // out stays open; and a step of the story's that names something in there goes there: Volo's cage is.)
    let level = player.travel.chart.fixtures.level.clone();
    // (Nor for a step yet to be chosen: with none under way, or a hunt, the walks to the grove's quests ended before its gate, an area of level 3 the party of level 2 had stood in, and it went
    // back to the chapel it had just come from by the map, 2026-12-28.)
    let roaming = !player.story.explore.nearness.choosing && player.story.current().is_none_or(|o| matches!(o.goal, Goal::Explore | Goal::Hunt));
    let inside = !roaming
        || match player.story.host() {
            Some(host) => player.bridge.position(host)?.is_some_and(|at| barred(player, &level, at)),
            None => false,
        };
    let into: BTreeSet<String> = player.travel.chart.fixtures.links.iter().filter(|l| !inside && (barred(player, &level, l.low) || barred(player, &level, l.high))).map(|l| l.item.clone()).collect();
    // (Ways down over deep water, one way: whoever takes one jumps it alone, see `jumps::jump`.)
    let drops = DROPS.iter().filter(|d| d.0 == level).map(|d| Link { item: FALL.to_string(), low: d.2, high: d.1, one_way: false });
    let drops = drops.chain(CROSSINGS.iter().filter(|c| c.0 == level).map(|c| Link { item: LEAP.to_string(), low: c.1, high: c.2, one_way: false }));
    let fixtures = &player.travel.chart.fixtures;
    let locks = &player.story.loot.locks;
    // (A link that sets the party down in a fortress the party is to keep out of: Oliver's portal in Reithwin leads into
    // Moonrise's dungeon, where a walk for the belongings once led the party to its death within a minute.)
    // (A climb or a gap the party was ordered over again and again to no avail: left out for a while, whichever way it is crossed.)
    let dropped = |l: &Link| player.travel.chart.tired.get(&l.item).is_some_and(|at| at.elapsed() < LADDER_TIRED);
    let worn = |l: &Link| dropped(l) || l.item.is_empty() && [l.low, l.high].iter().any(|p| player.travel.chart.tired.get(&format!("{:.0},{:.0}", p[0], p[2])).is_some_and(|at| at.elapsed() < TIRED));
    let locked = |item: &str| fixtures.locked.as_ref().is_some_and(|(_, locked)| locked.contains(item)) && !fixtures.keyed.contains(item) && !(picks && locks.may_pick(item));
    // (What is chosen for after the fight is measured as after it: the morgue, 52 m off by its door, was told as no walk leads to with the last enemy still up, and the vines 583 m off chosen, 2026-12-29.)
    let fighting = player.state.in_combat() && !player.story.explore.nearness.choosing;
    let away = |l: &Link| fighting && l.one_way && flat_distance(l.low, l.high) > FIGHT_PASSAGE;
    let with_her = leads_her_out(player);
    let shut = |l: &Link| {
        locked(&l.item)
            || with_her && l.item.contains(NOT_WITH_HER)
            || fixtures.nowhere.get(&l.item).is_some_and(|at| at.elapsed() < NOWHERE_FOR)
            || fixtures.gone.contains(&l.item)
            || worn(l)
            || into.contains(&l.item)
            || away(l)
            || KEPT_OUT.iter().any(|k| l.item.contains(k))
    };
    Ok(fixtures.links.iter().filter(|l| !shut(l)).cloned().chain(bridges.into_iter().filter(|l| !worn(l))).chain(drops).collect())
}

/// The keys of the lock of `what`, a door or a chest of the level the party is on.
pub(crate) fn keys_to(player: &Player, what: &str) -> Vec<String> {
    player.travel.chart.maps.peek(&player.travel.chart.fixtures.level).map_or_else(Vec::new, |map| keys_of(&map, what))
}

/// The keys of the locked `door`: the level's items that carry its lock's word and are no doors themselves.
fn keys_of(map: &LevelMap, door: &str) -> Vec<String> {
    let Some(word) = map.objects.iter().find(|o| same(&o.guid, door)).and_then(|o| o.key.as_ref()) else { return Vec::new() };
    map.objects.iter().filter(|o| o.key.as_ref() == Some(word) && o.is_key() && !same(&o.guid, door)).map(|o| o.id()).collect()
}

/// Those of the `locked` doors that lead elsewhere whose key one of the party holds.
fn keyed(player: &mut Player, locked: &BTreeSet<String>) -> Result<BTreeSet<String>, BridgeError> {
    let Some(map) = player.travel.chart.maps.peek(&player.travel.chart.fixtures.level) else { return Ok(BTreeSet::new()) };
    let keys: Vec<(&String, String)> = locked.iter().flat_map(|door| keys_of(&map, door).into_iter().map(move |key| (door, key))).collect();
    if keys.is_empty() {
        return Ok(BTreeSet::new());
    }
    let asks: Vec<Value> = keys.iter().map(|(_, key)| json!({ "query": "GetFirstInventoryOwnerCharacter", "args": [key, null] })).collect();
    let party = crate::play::story::party(player)?;
    let answers = player.bridge.batch(&asks)?;
    let held = |a: &Value| a.pointer("/args/1").and_then(Value::as_str).is_some_and(|holder| party.iter().any(|member| same(member, holder)));
    Ok(keys.iter().zip(&answers).filter(|(_, a)| held(a)).map(|((door, _), _)| (*door).clone()).collect())
}

/// Looks, from wherever the party is, at the `locked` passages left because somebody could have seen them picked: whether
/// anybody still can is asked of the game before the party walks there again.
fn look_from_afar(player: &mut Player, locked: &BTreeSet<String>) -> Result<(), BridgeError> {
    let locks = &player.story.loot.locks;
    let due: Vec<String> = locked.iter().filter(|door| locks.was_seen(door) && locks.may_pick(door)).cloned().collect();
    player.bridge.characters_around_ahead(&due, lock::WITNESS)?;
    for door in due {
        if lock::forbidden_hidden(player, &door, &door)?.is_some() {
            player.story.loot.locks.still_seen(&door);
        }
    }
    Ok(())
}

/// The locked doors that lead elsewhere into ground that `into` holds and whose key the party has not got: each with the
/// items that are its keys, and whether it was left only because somebody could see it picked.
pub(crate) fn locked_into(player: &Player, into: &dyn Fn(Pos) -> bool) -> Vec<(String, Vec<String>, bool)> {
    let fixtures = &player.travel.chart.fixtures;
    let (Some(map), Some((_, locked))) = (player.travel.chart.maps.peek(&fixtures.level), &fixtures.locked) else { return Vec::new() };
    let shut = fixtures.links.iter().filter(|l| l.one_way && locked.contains(&l.item) && !fixtures.keyed.contains(&l.item) && into(l.high));
    shut.map(|l| (l.item.clone(), keys_of(&map, &l.item), player.story.loot.locks.was_seen(&l.item))).collect()
}

/// The doors that lead elsewhere into ground that `into` holds from outside it: each with where it is used, where it comes out, and
/// what bars it ("open" where nothing does). For the log: an area no way leads into is shut by something, and it shows there by what.
pub(crate) fn doors_into(player: &mut Player, into: &dyn Fn(Pos) -> bool) -> Result<Vec<(Link, &'static str)>, BridgeError> {
    let ways = usable(player)?;
    let (fixtures, locks) = (&player.travel.chart.fixtures, &player.story.loot.locks);
    let locked = |item: &String| fixtures.locked.as_ref().is_some_and(|(_, locked)| locked.contains(item)) && !fixtures.keyed.contains(item);
    let state = |l: &Link| match () {
        () if fixtures.nowhere.get(&l.item).is_some_and(|at| at.elapsed() < NOWHERE_FOR) => "led nowhere",
        () if player.travel.chart.tired.contains_key(&l.item) => "taken in vain",
        () if KEPT_OUT.iter().any(|k| l.item.contains(k)) => "kept out of",
        () if !ways.contains(l) && !locked(&l.item) => "left out of the ways",
        () if locked(&l.item) && locks.may_pick(&l.item) => "locked, to be picked",
        () if locked(&l.item) && locks.was_seen(&l.item) => "locked, and watched",
        () if locked(&l.item) => "locked, not to be picked",
        () => "open",
    };
    Ok(fixtures.links.iter().filter(|l| into(l.high) && !into(l.low)).map(|l| (l.clone(), state(l))).collect())
}

/// Whether `door` is one of the level's that set their user down elsewhere (as far as the level's map was read): such a one never stands
/// open.
pub(crate) fn leads_elsewhere(player: &Player, door: &str) -> bool {
    player.travel.chart.fixtures.links.iter().any(|link| crate::bridge::osi::same(&link.item, door))
}

/// Has the locks of the doors that lead elsewhere looked at again at the next way looked for (a key was just taken).
pub(crate) fn locks_anew(player: &mut Player) {
    player.travel.chart.fixtures.locked = None;
}

/// Forgets the ways tried and has the doors, gates and lifts looked at again: a step begins, and the one before it may just have opened one. (The Arcane Tower's lifts ran from the moment its
/// generator was fed, and the look of a few seconds before still told them dead: the party left by the map, and walked 158 m back in from the shore, 2026-12-25.)
pub(crate) fn ways_anew(player: &mut Player) {
    player.travel.forget_ways();
    locks_anew(player);
}

/// How long a climb or gap that led the party nowhere is left out of the ways (the engine does not carry out an order over it).
pub(super) const TIRED: Duration = Duration::from_secs(12 * 3600);
/// How long a ladder whose climb the game did not take up is (something stood on it, perhaps).
pub(super) const LADDER_TIRED: Duration = Duration::from_secs(300);

impl super::Chart {
    /// The ladders and climbs left out of the ways still (those let in again since are not written down: every start of the bot shut them
    /// anew, and nine stayed shut for good, the one up to Szarr Palace among them).
    pub(crate) fn tired_now(&self) -> Vec<String> {
        self.tired.iter().filter(|(_, at)| at.elapsed() < LADDER_TIRED).map(|(key, _)| key.clone()).collect()
    }
}

/// How long what the game said of a gap (a bridge there, or none) holds, before it is asked again.
const GAPS_AGE: Duration = Duration::from_secs(60);
/// How near the host a gap is asked about again as often as that, in metres; the rest of the level's only now and then (all
/// eleven hundred of the cursed lands' once a minute stood the party for up to four seconds each time).
const GAPS_NEAR: f64 = 150.0;
/// How long what the game said of the gaps farther off holds.
const GAPS_FAR_AGE: Duration = Duration::from_secs(5 * 60);

/// Has the gaps near the host asked about again at the next way looked for (a bridge the story lets down is there from one
/// moment to the next).
pub(crate) fn gaps_anew(player: &mut Player) {
    if let Some((at, _)) = player.travel.chart.fixtures.gaps.1.as_mut() {
        *at = Instant::now().checked_sub(GAPS_AGE * 2).unwrap_or(*at);
    }
}

/// How near a gap in the ground something that came open stands for the gap to be its doing, in metres.
const OPENED_BY: f64 = 4.0;

/// Has the ways looked for anew where something that barred one came open since they last were: a door kept off, or what stood in a gap of the ground. (The mirror before the necromancer's lab
/// is no door of the map's: it swung open, and for a minute more the ways knew of none into the lab.)
pub(crate) fn came_open(player: &mut Player) {
    let opened = std::mem::take(&mut player.state.opened);
    let chart = &player.travel.chart;
    if opened.is_empty() {
        return;
    }
    let at = |thing: &String| player.bridge.position(thing).ok().flatten();
    let by_a_gap = |at: Pos| chart.fixtures.gaps.0.iter().any(|gap| flat_distance(at, gap.low).min(flat_distance(at, gap.high)) < OPENED_BY);
    let door = opened.iter().any(|thing| chart.survey.bars(thing));
    let spots: Vec<Pos> = opened.iter().filter_map(at).collect();
    if door || opened.iter().filter(|thing| !thing.starts_with("CONT_")).filter_map(at).any(by_a_gap) {
        player.travel.chart.survey.anew();
        gaps_anew(player);
        player.travel.chart.let_in_again(&spots);
        player.travel.chart.forget_way();
        player.story.waypoints.forget_walks();
    }
}

/// How long what the game said of the gaps holds for a walker the map shows no way on.
const GAPS_CUT_OFF: Duration = Duration::from_secs(3);

/// Has them asked about again for a walker cut off, where they were not just now; whether they will be. (The curtain of Raphael's boudoir parted two seconds after
/// they had been asked about, and the party stood before the open doorway for the rest of the minute, 2026-12-23.)
pub(crate) fn gaps_for_one_cut_off(player: &mut Player) -> bool {
    let stale = player.travel.chart.fixtures.gaps.1.as_ref().is_some_and(|(at, _)| at.elapsed() > GAPS_CUT_OFF);
    if stale {
        gaps_anew(player);
        // (The way alone: how often no way was found still counts towards leaving by the map.)
        player.travel.chart.forget_way();
    }
    stale
}

/// The gaps of the level the game lets a character stand along now (asked again every [`GAPS_AGE`]: the story puts a bridge
/// up and takes it away).
fn open_gaps(player: &mut Player) -> Result<Vec<Link>, BridgeError> {
    let fixtures = &player.travel.chart.fixtures;
    if fixtures.gaps.0.is_empty() {
        return Ok(Vec::new());
    }
    if fixtures.gaps.1.as_ref().is_none_or(|(at, _)| at.elapsed() > GAPS_AGE) {
        let Some(who) = player.story.host.clone() else { return Ok(Vec::new()) };
        let asked = Instant::now();
        let fixtures = &player.travel.chart.fixtures;
        let (links, whole) = (&fixtures.gaps.0, fixtures.gaps_asked);
        let known = fixtures.gaps.1.as_ref().map(|(_, open)| open.clone()).filter(|open| open.len() == links.len() && whole.is_some_and(|at| at.elapsed() < GAPS_FAR_AGE));
        let here = player.bridge.position(&who)?;
        let near = |l: &Link| here.is_none_or(|here| flat_distance(here, l.low) <= GAPS_NEAR);
        let asked_of: Vec<usize> = (0..links.len()).filter(|&i| known.is_none() || near(&links[i])).collect();
        let these: Vec<Link> = asked_of.iter().map(|&i| links[i].clone()).collect();
        let all = known.is_none();
        let mut open = known.unwrap_or_else(|| vec![false; links.len()]);
        for (&i, stood) in asked_of.iter().zip(super::bridges::walkable(player, &who, &these)?) {
            open[i] = stood;
        }
        log_info!(
            LOG,
            "{}: {} of {} gaps in the ground can be walked across now ({} asked about, {} ms)",
            fixtures.level,
            open.iter().filter(|o| **o).count(),
            open.len(),
            these.len(),
            asked.elapsed().as_millis()
        );
        if all {
            player.travel.chart.fixtures.gaps_asked = Some(Instant::now());
        }
        player.travel.chart.fixtures.gaps.1 = Some((Instant::now(), open));
    }
    let fixtures = &player.travel.chart.fixtures;
    let trial: &[usize] = fixtures.trial.as_ref().filter(|(at, _)| at.elapsed() < TRIAL_AGE).map_or(&[], |(_, tried)| tried);
    let (links, looked) = &fixtures.gaps;
    Ok(looked.iter().flat_map(|(_, open)| links.iter().zip(open)).enumerate().filter(|(i, (_, open))| **open || trial.contains(i)).map(|(_, (link, _))| link.clone()).collect())
}

/// How long gaps the game names no ground along are tried, once chosen.
const TRIAL_AGE: Duration = Duration::from_secs(5 * 60);
/// How long a choice of such gaps (or of none) holds before it is made again.
const TRIAL_AGAIN: Duration = Duration::from_secs(10);
/// The widest of them tried, in metres: a plank's span, crossed by an order the engine sets nobody down far for where it has no path
/// after all (the planks of the Morphic Pool's path span four to five and a half).
const TRIAL_GAP: f64 = 6.0;
/// How much nearer the target the way over them must end than the map's own for them to be tried, in metres.
const TRIAL_GAIN: f64 = 10.0;
/// The one level they are tried on: the last battle's, whose planks they are. (Elsewhere the ground the game does not name is what stands on it: a walker ordered over a
/// bookshelf of Grymforge's old refectory has no path, and the engine set it down on the other side, each of the four after the other, time after time, 2026-12-22: "characters
/// teleporting through bookshelf". The way round is the walkthrough's to know, or there is none.)
const TRIAL_LAND: &str = "END_Main";

/// Whether the climb or gap `link` was crossed in vain of late (see [`super::climb`]).
fn worn_out(player: &Player, link: &Link) -> bool {
    [link.low, link.high].iter().any(|p| player.travel.chart.tired.get(&format!("{:.0},{:.0}", p[0], p[2])).is_some_and(|at| at.elapsed() < TIRED))
}

/// Where the map's way from `from` ends far short of `to`: the narrow gaps the game names no ground along, not crossed in vain of late,
/// that a way over leads much nearer by are tried all the same, as a player clicks across a plank; whether any are. (The game names no
/// ground on the planks of the Morphic Pool's path up from the boat, which its walkers cross all the same: the party stood at the
/// landing, the end of the game undone, 2026-12-17.)
pub(crate) fn try_gaps(player: &mut Player, who: &str, from: Pos, to: Pos) -> Result<bool, BridgeError> {
    if player.travel.chart.fixtures.level != TRIAL_LAND {
        return Ok(false);
    }
    if let Some((at, tried)) = &player.travel.chart.fixtures.trial {
        if at.elapsed() < TRIAL_AGAIN {
            return Ok(!tried.is_empty());
        }
    }
    let before = super::measure::way(player, who, from, to)?.map_or(f64::MAX, |way| way.short);
    let fixtures = &player.travel.chart.fixtures;
    let shut: Vec<usize> = match &fixtures.gaps.1 {
        Some((_, open)) => (0..fixtures.gaps.0.len())
            .filter(|&i| !open.get(i).copied().unwrap_or(false))
            .filter(|&i| {
                let link = &fixtures.gaps.0[i];
                flat_distance(link.low, link.high) <= TRIAL_GAP && flat_distance(from, link.low) <= GAPS_NEAR && !worn_out(player, link)
            })
            .collect(),
        None => Vec::new(),
    };
    player.travel.chart.fixtures.trial = Some((Instant::now(), shut.clone()));
    let way = super::measure::way(player, who, from, to)?;
    let fixtures = &player.travel.chart.fixtures;
    let crossed = |i: &usize| {
        let link = &fixtures.gaps.0[*i];
        way.iter().flat_map(|way| &way.legs).any(|leg| matches!(leg, Leg::Use(item, far) if item.is_empty() && (flat_distance(*far, link.low) < 0.1 || flat_distance(*far, link.high) < 0.1)))
    };
    let after = way.as_ref().map_or(f64::MAX, |way| way.short);
    let tried: Vec<usize> = if after + TRIAL_GAIN < before { shut.iter().filter(|i| crossed(i)).copied().collect() } else { Vec::new() };
    if !tried.is_empty() {
        let ends: Vec<String> = tried.iter().map(|&i| format!("[{:.0}, {:.0}]", fixtures.gaps.0[i].high[0], fixtures.gaps.0[i].high[2])).collect();
        log_info!(LOG, "the map's way ends {before:.0} m short of {to:?}: {} gaps the game names no ground along are tried, which lead to {after:.0} m short ({})", tried.len(), ends.join(", "));
    }
    player.travel.chart.fixtures.trial = Some((Instant::now(), tried.clone()));
    player.travel.chart.forget_way();
    Ok(!tried.is_empty())
}

/// Links never taken (by their name): they lead into ground the party keeps out of. (The pool to the Shadowfell is the
/// walkthrough's to step into: it closes the first act's lands for good.)
///
/// (Nor the grove's Underground Passage by its forest door or its library door, from outside: the explorer took the forest door for a way to the passage's "far stone door", and the
/// party stood in the passage, under the statues' fire, the door out taking it nowhere three times and then barred for a ping-pong, every other place of the grove "not again for now"
/// and the whole land left half-seen, 2026-12-20: "look at act 1 maps, so many corners all black". The passage is the walkthrough's: it goes in by the Hollow's door, still the
/// runes and comes out by the same.)
///
/// (Nor by the web ladders of the spiders' pit in the goblins' camp: the story lets nobody use them (Act1_GOB_SpiderNest.txt:1380) but in a fight of the Honour mode. Each was ordered three
/// times in vain, and off the third the host stood eight metres down in the pit with no climb made, 2026-12-25: "teleported downwards". The way in is the cage's door.)
const KEPT_OUT: [&str; 6] = ["S_SCL_OliverPortal", "S_SHA_NightsongPrison_ShadowfellEntranceHelper", "S_DEN_TunnelFrontOut", "S_DEN_TunnelSideOut", "TOOL_Ladder_Web_10n5H", "TOOL_Web_Ladder_10n5H"];

/// The stairs from Moonrise's prison up into the towers' hall, not taken with Minthara freed and following: everybody in the hall turns on the party for her. The way out with her is the
/// prison's door to the docks. (That door's ground held off after a lost fight before it, she was led up the stairs into eleven of them, 2026-12-25.)
const NOT_WITH_HER: &str = "S_TeleportStairs_MoonriseTower_d0f2da63";

/// Whether Minthara is being led out of Moonrise.
fn leads_her_out(player: &Player) -> bool {
    use crate::play::story::walkthrough::MINTHARA;
    let asked = player.story.current().is_some_and(|o| o.guard.contains(&MINTHARA));
    asked && player.story.party.as_ref().is_some_and(|(_, party)| party.iter().any(|m| same(m, MINTHARA)))
}

/// How long a passage found to lead nowhere is left out of the ways: the party's use of it may have come to nothing for what is not the passage's doing (a
/// load just made, the others not come, the exit not yet unlocked), and was left out for good, so the sanctuary under Reithwin's square held the party
/// in it for as long as the bot ran, "no way on" to everything, 2026-12-20: "characters now not moving".
pub(super) const NOWHERE_FOR: Duration = Duration::from_secs(90);

/// Whether `door` (one that leads elsewhere), used by `who` a while ago, left it where it was: it leads nowhere for
/// the party, and is taken no more.
/// (One that took it elsewhere since `used`, when it last used it, did not: led back out by another way, the host stood again at
/// the hatch of the Open Hand Temple's cellar, and the cellar was shut to the party for good.)
pub(super) fn did_nothing(player: &mut Player, who: &str, door: &str, used: Instant) -> Result<bool, BridgeError> {
    if player.state.moved_at.get(guid(who)).is_some_and(|at| *at > used) {
        return Ok(false);
    }
    let Some(link) = player.travel.chart.fixtures.links.iter().find(|l| l.one_way && l.item == door).cloned() else { return Ok(false) };
    if !player.bridge.position(who)?.is_some_and(|at| flat_distance(at, link.low) < STILL_THERE && (at[1] - link.low[1]).abs() < STILL_THERE) {
        return Ok(false);
    }
    player.travel.chart.fixtures.nowhere.insert(link.item, Instant::now());
    player.travel.chart.way = None;
    Ok(true)
}

/// Opens the lock of `thing`, which the party is about to use and which is no passage of the map's (an altar's fetters, a chest): with its
/// key where somebody of the party holds it, with the thieves' tools where not, doors aside. None once it is open, or will not be opened so.
/// (Orin's captive lies locked to her altar, and whoever leaves the temple without unlocking it has them killed.)
pub(crate) fn unlock_to_use(player: &mut Player, who: &str, thing: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    if thing.contains(SMALL_HOLE) {
        let members = crate::play::story::party(player)?;
        return Ok(match crate::play::combat::kit::small(player, &members, who)? {
            Some(true) => None,
            Some(false) => Some(Step::Waited(format!("{name}: {who} makes itself small"))),
            None => {
                log_info!(LOG, "{name}: only the small creep through {thing}, and there is no scroll to be one by: left");
                if let Some(o) = player.story.current() {
                    player.story.give_up(o.name);
                }
                Some(Step::Acted(format!("{name}: left")))
            }
        });
    }
    if !player.bridge.is("IsLocked", thing).unwrap_or(false) {
        return Ok(None);
    }
    if !keyed(player, &BTreeSet::from([thing.to_string()]))?.is_empty() {
        crate::play::story::loot::keys::turn(player, who, thing, name)?;
        return Ok(Some(Step::Acted(format!("{name}: unlocked"))));
    }
    let to_open = player.story.current().is_some_and(|o| o.done.opens(thing));
    if thing.to_ascii_lowercase().contains("door") || to_open && thing.contains("Gate") {
        // (One the objective is to open, and that its use has left shut, is picked as any on a way is: Tolna's office was used six times,
        // locked, and given up, the thieves' tools at hand, 2026-12-17. Used first, for one that speaks to whoever does.)
        if !to_open || player.story.uses.0 != name {
            return Ok(None);
        }
        return Ok(match unlock(player, who, thing, name)? {
            Some(true) => Some(Step::Waited(format!("{name}: its lock is being picked"))),
            Some(false) => {
                if let Some(o) = player.story.current().filter(|o| o.optional && !o.unwatched) {
                    player.story.give_up(o.name);
                }
                Some(Step::Acted(format!("{name}: its lock stays shut for now")))
            }
            None => None,
        });
    }
    Ok(match lock::pick(player, who, thing)? {
        Picked::Underway => Some(Step::Waited(format!("{name}: its lock is being picked"))),
        Picked::Open => None,
        Picked::No(why) => {
            log_info!(LOG, "{name}: the lock of {thing} is not picked ({why})");
            None
        }
    })
}

/// Picks the lock of a passage the way takes, where it stands locked: Some(true) while the picking goes on, Some(false)
/// where it is not to be picked (it is then left out of the ways for a while), None where it stands open.
pub(super) fn unlock(player: &mut Player, who: &str, door: &str, name: &str) -> Result<Option<bool>, BridgeError> {
    if door.is_empty() || !player.bridge.is("IsLocked", door)? {
        return Ok(None);
    }
    // (With its key in the party's hands it is simply opened, whoever looks on.)
    if player.travel.chart.fixtures.keyed.contains(door) {
        crate::play::story::loot::keys::turn(player, who, door, name)?;
        return Ok(Some(true));
    }
    Ok(match lock::pick(player, who, door)? {
        Picked::Underway => Some(true),
        Picked::Open => {
            player.travel.chart.survey.anew();
            None
        }
        Picked::No(why) => {
            if out_of_sight(player, who, door, why, name)? {
                return Ok(Some(true));
            }
            log_info!(LOG, "{name}: the lock of {door} is not picked ({why}): the way round it");
            if player.story.loot.locks.may_pick(door) {
                player.story.loot.locks.refuse(door, why == lock::SEEN);
            }
            player.travel.chart.way = None;
            Some(false)
        }
    })
}

/// Whether the lock of `door`, not picked for `why`, is waited for all the same. (Somebody looks on: they are given a moment to pass by, or a fog
/// is called up before them, as at nailed up boards. The hatch in the fireworks shop was left at the first customer's glance, each time the
/// party came for it, 2026-12-17; and Gut's chapel, a door on a walk and not a passage, at her trader's guard's, 2026-12-22.)
pub(super) fn out_of_sight(player: &mut Player, who: &str, door: &str, why: &str, name: &str) -> Result<bool, BridgeError> {
    if why != lock::SEEN || player.story.loot.locks.hidden(door, player.speed) {
        return Ok(false);
    }
    let by = player.story.loot.locks.picker(door).unwrap_or_else(|| who.to_string());
    Ok(lock::unseen(player, &by, door, name)?.is_none() || player.story.loot.locks.may_pick(door))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::story::walkthrough::Done;

    #[test]
    fn what_the_game_lets_nobody_use_is_no_passage() {
        assert!(nobody_may(&json!({ "ok": true, "args": ["S_Stair", 0] })));
        assert!(!nobody_may(&json!({ "ok": true, "args": ["S_Door", 1] })));
        assert!(!nobody_may(&json!({ "ok": false, "args": ["S_OfAnotherLand", 0] })), "a thing the game does not know now");
    }

    #[test]
    fn a_door_is_to_be_opened_where_the_objective_is_done_by_it() {
        let open = Done::Either(&Done::Opened("office"), &Done::SetFoot("vault"));
        assert!(open.opens("office") && !open.opens("bedroom"));
        assert!(!Done::Flag("office").opens("office"));
    }

    #[test]
    fn a_sunken_hatch_is_used_from_where_its_way_back_comes_out() {
        let grid = Grid::of(vec![(0, 0, 42.0), (1, 0, 42.0), (200, 0, 1.0), (201, 0, 1.0)]);
        let link = |item: &str, low: Pos, high: Pos| Link { item: item.into(), low, high, one_way: true };
        let (hatch, stairs) = (link("hatch", [6.0, 38.0, 0.0], [100.2, 1.0, 0.2]), link("stairs", [100.2, 1.0, 0.2], [0.2, 42.0, 0.2]));
        let sunk = used_from_landings(&grid, &[hatch.clone(), stairs.clone()]);
        assert_eq!(sunk.iter().map(|l| (l.item.as_str(), l.low)).collect::<Vec<_>>(), [("hatch", stairs.high)], "the stairs stand on their own floor");
        assert!(used_from_landings(&grid, &[hatch, link("stairs", [100.2, 1.0, 0.2], [60.0, 42.0, 0.2])]).is_empty(), "a way back that comes out elsewhere is none");
    }

    #[test]
    fn a_door_with_a_walled_in_strip_behind_it_is_used_from_the_room_too() {
        // (The strip lies a metre from the door, the room two, with no ground between them.)
        let strip = (0..20).map(|n| (-3, n, -2.0));
        let room = (0..20).flat_map(|n| (4..20).map(move |e| (e, n, -2.0)));
        let grid = Grid::of(strip.chain(room).chain([(400, 0, 5.0), (401, 0, 5.0)]).collect());
        let link = |item: &str, low: Pos, high: Pos| Link { item: item.into(), low, high, one_way: true };
        let (out, back) = (link("out", [0.0, -2.0, 4.0], [200.2, 5.0, 0.2]), link("back", [200.2, 5.0, 0.2], [4.2, -2.0, 4.2]));
        let more = used_from_landings(&grid, &[out, back.clone()]);
        assert_eq!(more.iter().map(|l| (l.item.as_str(), l.low)).collect::<Vec<_>>(), [("out", back.high)]);
    }

    #[test]
    fn a_wait_for_the_party_at_a_door_ends() {
        let mut chart = Chart::default();
        assert!(!chart.waits_for_party());
        chart.waiting = Some(("hatch".to_string(), Instant::now()));
        assert!(chart.waits_for_party());
        chart.waiting = Instant::now().checked_sub(WAITED * 2).map(|since| ("hatch".to_string(), since));
        assert!(!chart.waits_for_party(), "a door that does not open is given up on all the same");
    }

    #[test]
    fn a_proven_jump_is_never_kept_from() {
        let mut chart = Chart::default();
        chart.fixtures.level = "WLD_Main_A".to_string();
        let refused = vec![[-289.907, 20.691, 588.456], [-292.25, 18.655, 590.25], [10.0, 5.0, 10.0]];
        let of = |level: &str| [(level.to_string(), refused.clone())].into();
        chart.restore_jumps(&Default::default(), &of("WLD_Main_A"));
        let spots = |chart: &Chart| chart.no_jumps().into_iter().filter(|spot| spot[0] < 100.0 && spot[2] > 0.0).collect::<Vec<Pos>>();
        assert_eq!(spots(&chart), vec![[10.0, 5.0, 10.0]]);
        chart.fixtures.level = "WLD_Other".to_string();
        assert!(chart.no_jumps().is_empty(), "a jump refused on another level says nothing of this one");
        chart.restore_jumps(&Default::default(), &of("WLD_Other"));
        assert_eq!(chart.no_jumps().len(), 3, "proven only where it was seen");
    }

    #[test]
    fn a_jump_down_is_a_way_back_up_where_a_character_jumps_that_high() {
        let mut fixtures = super::super::Fixtures::default();
        fixtures.back_up([734.75, 12.35, -106.75], [737.25, 10.96, -109.75]);
        fixtures.back_up([734.75, 12.35, -106.75], [737.25, 10.96, -109.75]);
        assert_eq!(fixtures.links.len(), 1, "noted once");
        assert_eq!((fixtures.links[0].low, fixtures.links[0].high), ([737.25, 10.96, -109.75], [734.75, 12.35, -106.75]));
        fixtures.back_up([0.0, 12.0, 0.0], [2.0, 7.0, 0.0]);
        fixtures.back_up([0.0, 12.0, 0.0], [5.0, 10.5, 0.0]);
        fixtures.back_up([0.0, 12.0, 0.0], [3.0, 11.8, 0.0]);
        assert_eq!(fixtures.links.len(), 1, "too high, too far, or one the router plans of itself");
    }

    #[test]
    fn a_jump_one_led_was_told_in_vain_is_given_up_for_the_run() {
        let mut chart = Chart::default();
        chart.fixtures.level = "WLD_Main_A".to_string();
        let (landing, from) = ([39.75, 14.48, -238.25], [35.75, 13.49, -238.25]);
        chart.give_up_jump(&[landing, from]);
        chart.give_up_jump(&[[39.0, 14.5, -239.0]]);
        let there = |chart: &Chart| chart.no_jumps().into_iter().filter(|spot| spot[0] > 30.0 && spot[0] < 45.0).count();
        assert_eq!(there(&chart), 1, "the two ends of a gap, and the next spot over it, are one place");
        chart.give_up_jump(&[[60.0, 14.5, -240.0]]);
        assert_eq!(chart.no_jumps().iter().filter(|spot| spot[0] > 30.0 && spot[0] < 65.0).count(), 2, "another gap is another");
        chart.let_all_go(false);
        assert_eq!(there(&chart), 1, "not let go of with the misses, when nothing else is left to try");
        assert!(chart.failing_jumps().0.is_empty() && chart.failing_jumps().1.is_empty(), "and not kept across runs");
        chart.fixtures.level = "WLD_Other".to_string();
        assert_eq!(there(&chart), 0, "only on its own level");
    }

    #[test]
    fn the_arcane_towers_refused_breach_is_not_planned() {
        let mut chart = Chart::default();
        chart.fixtures.level = "WLD_Main_A".to_string();
        let off = chart.no_jumps();
        for end in [[2.75, 26.74, -297.75], [2.75, 26.81, -302.25]] {
            assert!(off.iter().any(|spot| flat_distance(*spot, end) < 0.1), "{end:?}");
        }
        assert!(CROSSINGS.iter().any(|c| c.0 == "WLD_Main_A" && flat_distance(c.1, [2.75, 26.74, -297.75]) < 0.1), "the table still charts it, for whoever finds a way");
    }

    #[test]
    fn the_party_crawls_through_no_hole() {
        for hole in ["S_GOB_Festivities_GoblinHole_07A_616f4ced", "S_SmallHoleSharFort_001_x", "S_TinyHole_ZhentPrison_002_x", "S_DEN_ThieflingSmallEntry_x"] {
            assert!(a_hole(hole), "{hole}");
        }
        for way in ["S_FOR_HiddenGardenHatch_x", "S_PLA_ToTollhouseLadder_x", "S_SmallEntrance_OwlBearToForest_001_x", "S_GOB_ThroneRoom_Door_Entrance_x"] {
            assert!(!a_hole(way), "{way}");
        }
    }
}
