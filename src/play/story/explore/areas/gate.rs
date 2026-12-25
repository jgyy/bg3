//! The gates before the story's points of no return: none is passed while an area behind it has not been set foot in.
//!
//! Three steps of the story close lands behind the party for good ([`CLOSES`]). Before each, the areas of the lands it
//! closes are counted: for those still to be had from where the party stands the exploring is taken up again (the journey
//! back to the first act's lands with it); for those in a land closed already, the save kept from before it closed is
//! loaded (the user's rule, 2026-12-14: "for any area not visited and unable to visit load back old saves"), the areas
//! then walked into first of all; and where every way into what is left was tried of late, the gate holds (a way is to be
//! found: a key, a lever, a word of passage; the log tells which area, and the walkthrough is taught it).
//!
//! The same gates ask for whoever can join the camp only before them ([`FOLLOWERS`]: the user's rule of 2026-12-14, "if any
//! camp followers can no longer be recruited just go back saves"): the owlbear's cub and the gnome Barcus are had in the
//! first act's lands, Minthara in Moonrise's prison while the Nightsong is held.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::{camp, journal, missing, LOG};
use crate::bridge::BridgeError;
use crate::campaigns::ours;
use crate::play::story::walkthrough::{self, Objective, PRISON_LEVEL};
use crate::play::story::NULL_GUID;
use crate::play::Player;
use crate::{log_info, log_warning};
use serde_json::{json, Value};

/// The objectives that close lands behind the party for good, in the story's order, each with the lands it closes: the
/// pool to the Shadowfell locks every waypoint of the first act (`Act2_General.txt`: `PROC_SCL_General_BlockReturnToAct1`),
/// the road to Baldur's Gate those of the second (`Act3_WYR_General.txt`), the boat to the Morphic Pool the city. (Wyrm's Rock is not
/// come back to once the pact is made: the Iron Throne and the Foundry are gone to then, and the fortress rises for either.)
pub(crate) const CLOSES: [(&str, &[&str]); 4] = [
    ("step into the pool to the Shadowfell", &["WLD_Main_A", "CRE_Main_A"]),
    ("take the road to Baldur's Gate", &["WLD_Main_A", "CRE_Main_A", "SCL_Main_A"]),
    ("return to the Lower City for the brain", &["BGO_Main_A"]),
    ("take the boat to the Morphic Pool", &["BGO_Main_A", "CTY_Main_A", "IRN_Main_A"]),
];

/// Somebody who must be of the camp before a step takes the chance away.
struct Follower {
    /// the step that takes the chance away (its place in [`CLOSES`])
    deadline: usize,
    /// what they are called in the log
    what: &'static str,
    /// the land they are had in
    land: &'static str,
    /// the story's flags either of which tells they are had
    had: &'static [&'static str],
    /// the walkthrough's objectives that bring them (all of them given up: every way was tried)
    brought_by: &'static [&'static str],
    /// whether they die once the step takes the chance away: never gone on without, whatever was tried (the user, 2026-12-19: "make sure no
    /// camp followers and potential camp followers are permanently dead", "Minthara // if she died revert save")
    dies: bool,
}

/// Who the gates ask for. The cub and the gnome live in the first act's lands (`_Gustav_CampFollowers.txt`,
/// `Act1_UND_UnfortunateGnome.txt`); Minthara's prison is cleared out as the Nightsong is freed (`Act2_MOO_Assault.txt`),
/// which the pool leads to.
const FOLLOWERS: [Follower; 4] = [
    Follower {
        deadline: 0,
        what: "the owlbear's cub",
        land: "WLD_Main_A",
        had: &["CAMP_OwlbearCub_State_BecameCampFollower_a9742288-21b5-428a-9efa-a2e73981c02f"],
        brought_by: &["slay the owlbear in its cave", "rest a night for the owlbear's cub to leave its cave", "rest the nights the owlbear's cub comes to the camp"],
        dies: false,
    },
    Follower {
        deadline: 0,
        what: "the gnome Barcus",
        land: "WLD_Main_A",
        had: &["UND_UnfortunateGnome_State_Freed_ce63b2ca-4692-551f-db78-0bff8dd0da6d"],
        brought_by: &["break the cave-in over Nere", "stand against Nere for the gnomes", "have the gnomes set free", "send Barcus to the camp"],
        dies: false,
    },
    Follower {
        deadline: 0,
        what: "Minthara",
        land: "SCL_Main_A",
        had: &["MOO_MintharaFate_State_ToCamp_4e0701b1-c16d-4017-8be6-5781c3c682f4", "GLO_Origin_PartOfTheTeam_Minthara_fa0e4e0b-08f9-4094-bfed-5205481c683c"],
        brought_by: &["go down to Moonrise's prison", "free Minthara from the mind's torturer", "have Minthara come along from the prison", "walk Minthara out of Moonrise"],
        // (Left in the prison past the Nightsong's freeing, she is put to death at the debrief: `Act2_SCE_MintharaFollowUp.txt`.)
        dies: true,
    },
    // (No follower, but had and lost the same way: what hatches from the egg is met in the third act at the Lodge's docks, an
    // area the party can enter in no other playthrough.)
    Follower {
        deadline: 0,
        what: "the githyanki egg for Lady Esther",
        land: "CRE_Main_A",
        had: &["CRE_Expeditioner_State_GithyankiEggDelivered_10fc6465-656e-4f7a-a769-19bada4280d6"],
        brought_by: &["go into the githyanki crèche for its last egg", "talk the hatchery's keeper out of the egg", "take the crèche's last egg", "hand Lady Esther the githyanki egg"],
        dies: false,
    },
];
/// The areas steps of the line bring, each with those steps: the campsites a step camps at (the others are had by the rests taken about
/// them), and the house no walk leads into.
const TAUGHT: [(&str, &[&str]); 6] = [
    ("CAMP_GraniteCave", &["camp in the Whispering Depths", "camp in the hag's lair"]),
    ("UND_KuotoaVillage", &["climb down the cragged rock into the kuo-toa's cove"]),
    ("CAMP_DungeonShar", &["camp in Grymforge"]),
    ("CAMP_DungeonAbbey", &["camp in the chapel's crypt"]),
    ("CAMP_Basement", &["camp in the toll house's cellar"]),
    ("CTY_HouseOfHope", &["promise Helsik the gauntlets for a way into the House of Hope", "unlock the room above Helsik's shop", "lay Helsik's ritual", "break into the House of Hope"]),
];
/// How long a follower found not to be had yet is taken to stay so.
const NOT_HAD_HOLDS: Duration = Duration::from_secs(20);

/// How many times the save from before a land closed is loaded for the areas left in it, before they are let go.
const RELOADS: u32 = 2;
/// How many times a gate sends the party back to the first act's lands before it holds.
const BACKS: u32 = 1;
/// Whether Minthara is of the camp (or the party) now. Asked of the game each time, never from the list looked at now and then: the pool's bar rests on it.
pub(crate) fn minthara_saved(player: &mut Player) -> Result<bool, BridgeError> {
    let Some(minthara) = FOLLOWERS.iter().find(|f| f.dies) else { return Ok(false) };
    for flag in minthara.had {
        if player.bridge.flag(flag, NULL_GUID)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the step `step` is the one into the pool to the Shadowfell, with Minthara not saved or the prison's captives not out. The user, 2026-12-20: "make a very
/// hard code change, if mintharal not saved do not go into the pool": she is put to death at the debrief once the Nightsong's fate is decided with her in the prison,
/// so no way, no wait, no giving-up and no last resort takes the party in without her; and "i want as many allies alive as possible": the fate decided has the cult
/// kill every tiefling and gnome still in the cells, so nor before the jailbreak. A step that is any other is never barred.
pub(crate) fn pool_barred(player: &mut Player, step: &str) -> Result<bool, BridgeError> {
    if !is_the_pool(step) && !APPROACH.contains(&step) {
        return Ok(false);
    }
    Ok(!minthara_saved(player)? || crate::play::story::walkthrough::captives_owed(player)? || !grown_for_the_pool(player)?)
}

/// The steps that take the party down to the pool: the ride and the walk to the Nightsong's door, barred as the pool is (the party stood about the Gauntlet of
/// Shar, short of the level, going down and up again, 2026-12-20: "still wasting time in gauntlet of shar").
const APPROACH: [&str; 2] = ["go back down into the Gauntlet for the Nightsong's door", "go back down to the Nightsong's door"];

/// Whether every one of the party is of the level the pool asks for, the prison's: the user's rule, 2026-12-20: "just hit level 8 first then go pool cause i want to hit at least
/// level 9 before going into act 3". (A Dark Urge's party goes at 7: `Lead::prison_level`.)
pub(crate) fn grown_for_the_pool(player: &mut Player) -> Result<bool, BridgeError> {
    // (A guest's own level counts for nothing: with Minthara of the sixth freed beside a party of the eighth, the save just loaded in the prison was taken for a trap and an older one loaded,
    // 2026-12-25.)
    let mut members = crate::play::story::party(player)?;
    members.retain(|m| !crate::play::story::walkthrough::progress::GUESTS.iter().any(|guest| m.contains(guest)));
    if members.is_empty() {
        return Ok(false);
    }
    let asks: Vec<Value> = members.iter().map(|m| json!({ "query": "GetLevel", "args": [m, null] })).collect();
    let asked = player.story.lead.prison_level();
    Ok(player.bridge.batch(&asks)?.iter().all(|a| a.pointer("/args/1").and_then(Value::as_i64).is_some_and(|level| level >= asked)))
}

/// Whether `step` is the step into the pool to the Shadowfell (the first of [`CLOSES`]).
pub(crate) fn is_the_pool(step: &str) -> bool {
    step == CLOSES[0].0
}

/// How often a gate that holds says so.
const TELL_EVERY: Duration = Duration::from_secs(5 * 60);
/// How long the newest save's name is waited for (the game's folder is in Documents: the system may be asking about it).
const SAVE_WAIT: Duration = Duration::from_millis(500);

/// A save: whether it is a quicksave, its number, and when it was made (seconds of the calendar).
pub(crate) type Save = (bool, u64, u64);

/// What a gate answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Gate {
    /// nothing is owed: on
    Pass,
    /// areas of these lands are still to be had from here: their exploring is taken up again
    Back(Vec<&'static str>),
    /// areas lie in a land closed since: this save, from before it closed, is loaded
    Load(Save),
    /// every way into what is left was tried of late: held until one is found
    Hold,
}

/// The kind and number of a save by its folder's name (`Tav-1314126101123__QuickSave_444`).
pub(crate) fn save_of(folder: &str) -> Option<(bool, u64)> {
    let (_, tail) = folder.rsplit_once("__")?;
    let (kind, number) = tail.rsplit_once('_')?;
    let quick = match kind {
        "QuickSave" => true,
        "AutoSave" => false,
        _ => return None,
    };
    number.parse().ok().map(|number| (quick, number))
}

/// The newest save in the game's folder, read on a thread of its own and waited for a moment only.
pub(crate) fn newest_save() -> Option<Save> {
    newest(|_| true)
}

/// The number of the newest quicksave in the game's folder, the one its key loads.
pub(crate) fn newest_quicksave() -> Option<u64> {
    newest(|quick| quick).map(|(_, number, _)| number)
}

/// The newest save in the game's folder of a kind `wanted` (told whether it is a quicksave).
fn newest(wanted: fn(bool) -> bool) -> Option<Save> {
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let dir = crate::base::game_home().join("PlayerProfiles/Public/Savegames/Story");
        let newest = std::fs::read_dir(dir).ok().and_then(|entries| {
            entries
                .flatten()
                .filter(|e| ours(&e.path()))
                .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.file_name().to_string_lossy().into_owned())))
                .filter(|(_, name)| save_of(name).is_some_and(|(quick, _)| wanted(quick)))
                .max()
        });
        let _ = tell.send(newest.and_then(|(at, name)| save_of(&name).map(|(quick, number)| (quick, number, at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())))));
    });
    told.recv_timeout(SAVE_WAIT).ok().flatten()
}

/// The highest numbers of a quicksave and of an autosave in the game's folder: the next ones it makes are one more. None where the folder is
/// not to be read, or holds none of either kind.
pub(crate) fn highest() -> Option<(u64, u64)> {
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let dir = crate::base::game_home().join("PlayerProfiles/Public/Savegames/Story");
        let saves: Vec<(bool, u64)> = std::fs::read_dir(dir).ok().into_iter().flatten().flatten().filter(|e| ours(&e.path())).filter_map(|e| save_of(&e.file_name().to_string_lossy())).collect();
        let most = |kind: bool| saves.iter().filter(|(quick, _)| *quick == kind).map(|(_, number)| *number).max();
        let _ = tell.send(most(true).zip(most(false)));
    });
    told.recv_timeout(SAVE_WAIT).ok().flatten()
}

/// The saves of the game's folder made since `at` (seconds of the calendar), of whichever campaign: a quicksave or not, and the number. (By the
/// saves' own files: one put back out of the copies kept was made when it was made.)
pub(crate) fn made_since(at: u64) -> Vec<(bool, u64)> {
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let since = UNIX_EPOCH + Duration::from_secs(at);
        let dir = crate::base::game_home().join("PlayerProfiles/Public/Savegames/Story");
        let within = |e: &std::fs::DirEntry| std::fs::read_dir(e.path()).ok().into_iter().flatten().flatten().filter_map(|f| f.metadata().ok()?.modified().ok()).max();
        let entries = std::fs::read_dir(dir).ok().into_iter().flatten().flatten();
        let _ = tell.send(entries.filter(|e| within(e).is_some_and(|made| made >= since)).filter_map(|e| save_of(&e.file_name().to_string_lossy())).collect());
    });
    told.recv_timeout(SAVE_WAIT).unwrap_or_default()
}

/// The saves of the game's folder, the newest first (by their own files): a quicksave or not, and the number. Empty where the folder is not to
/// be read.
pub(crate) fn newest_first() -> Vec<(bool, u64)> {
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let dir = crate::base::game_home().join("PlayerProfiles/Public/Savegames/Story");
        let within = |e: &std::fs::DirEntry| std::fs::read_dir(e.path()).ok().into_iter().flatten().flatten().filter_map(|f| f.metadata().ok()?.modified().ok()).max();
        let entries = std::fs::read_dir(dir).ok().into_iter().flatten().flatten();
        let mut saves: Vec<_> = entries.filter(|e| ours(&e.path())).filter_map(|e| Some((within(&e)?, save_of(&e.file_name().to_string_lossy())?))).collect();
        saves.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        let _ = tell.send(saves.into_iter().map(|(_, save)| save).collect());
    });
    told.recv_timeout(SAVE_WAIT).unwrap_or_default()
}

/// When the save of this kind and number was made (seconds of the calendar; 0 where the game's folder does not tell).
pub(crate) fn made(quick: bool, number: u64) -> u64 {
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let dir = crate::base::game_home().join("PlayerProfiles/Public/Savegames/Story");
        let entries = std::fs::read_dir(dir).ok().into_iter().flatten().flatten();
        // (By the save's files, not its folder: a folder put back out of the copies kept is as new as its copying.)
        let within = |e: std::fs::DirEntry| std::fs::read_dir(e.path()).ok().into_iter().flatten().flatten().filter_map(|f| f.metadata().ok()?.modified().ok()).max();
        let found = entries.filter(|e| save_of(&e.file_name().to_string_lossy()) == Some((quick, number)) && ours(&e.path())).filter_map(within).max();
        let _ = tell.send(found.and_then(|at| at.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs()));
    });
    told.recv_timeout(SAVE_WAIT).unwrap_or(0)
}

/// Something a gate asks for: an area to set foot in, somebody to have in the camp, or a quest to complete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Owed {
    /// what it is called in the log
    pub(super) what: String,
    /// the land it is had in
    pub(super) land: &'static str,
    /// the step that takes the chance away (its place in [`CLOSES`])
    pub(super) deadline: usize,
    /// whether every way to it was tried of late
    pub(super) tried_out: bool,
    /// the objectives that bring it (none for an area: the land's exploring does)
    pub(super) brought_by: &'static [&'static str],
}

/// What is decided at the step `at` (its place in [`CLOSES`]) of what is `owed`, the party standing in the land `here`:
/// `before` tells the save kept from before a step, `reloads` how many times it was loaded for this.
fn decide(owed: &[Owed], at: usize, here: &str, before: &dyn Fn(usize) -> Option<Save>, reloads: &dyn Fn(usize) -> u32) -> Gate {
    // (What an earlier step took away: by the save from before it, while one is kept and was not loaded in vain; else it is
    // beyond having, and what is still to be had is all that counts.)
    for lost in owed.iter().filter(|o| o.deadline < at) {
        if let Some(save) = before(lost.deadline).filter(|_| reloads(lost.deadline) < RELOADS) {
            return Gate::Load(save);
        }
    }
    let open: Vec<&Owed> = owed.iter().filter(|o| o.deadline >= at).collect();
    let mut lands: Vec<&'static str> = open.iter().filter(|o| !o.tried_out).map(|o| o.land).collect();
    lands.sort_unstable();
    lands.dedup();
    // (What lies a journey off first: the land the party stands in is the last, since the step itself is taken there.)
    if lands.iter().any(|land| *land != here) {
        lands.retain(|land| *land != here);
    }
    match (open.is_empty(), lands.is_empty()) {
        (true, _) => Gate::Pass,
        (false, true) => Gate::Hold,
        (false, false) => Gate::Back(lands),
    }
}

/// Who of [`FOLLOWERS`] is not had yet, of those the steps up to `at` ask for (looked at now and then: one had stays had).
fn followers_owed(player: &mut Player, at: usize) -> Result<Vec<Owed>, BridgeError> {
    if player.story.explore.visits.followers.as_ref().is_none_or(|(looked, _)| looked.elapsed() > NOT_HAD_HOLDS) {
        let mut missing = Vec::new();
        for (i, follower) in FOLLOWERS.iter().enumerate() {
            if player.story.explore.visits.had.contains(follower.what) {
                continue;
            }
            let mut had = false;
            for flag in follower.had {
                had = had || player.bridge.flag(flag, NULL_GUID)?;
            }
            if had {
                log_info!(LOG, "{} is of the camp", follower.what);
                player.story.explore.visits.had.insert(follower.what);
            } else {
                missing.push(i);
            }
        }
        player.story.explore.visits.followers = Some((Instant::now(), missing));
    }
    let missing = player.story.explore.visits.followers.as_ref().map(|(_, missing)| missing.clone()).unwrap_or_default();
    Ok(missing
        .into_iter()
        .map(|i| &FOLLOWERS[i])
        // (A Dark Urge goes back to no land for one who is only left behind: `urge::TRIPS_BACK`.)
        .filter(|follower| follower.dies || !player.story.lead.urge)
        .filter(|follower| follower.deadline <= at && (follower.dies || !player.story.explore.visits.let_go.contains(follower.what)))
        .map(|f| Owed { what: f.what.to_string(), land: f.land, deadline: f.deadline, tried_out: f.brought_by.iter().all(|name| player.story.given_up.contains_key(name)), brought_by: f.brought_by })
        .collect())
}

/// The gate before the objective `o`, as the party comes to it in the land `here` (`newly`: it is only now taken up).
pub(crate) fn check(player: &mut Player, here: &str, o: &Objective, newly: bool) -> Result<Gate, BridgeError> {
    let Some(at) = CLOSES.iter().position(|(name, _)| *name == o.name) else { return Ok(Gate::Pass) };
    // (The pool is barred while Minthara is not saved, whatever else says pass: no map read, no follower list out of date, no count of tries.)
    let barred = pool_barred(player, o.name)?;
    // (Barred for the level too: the pool held at level 7 with Minthara saved and the captives out went through the branch below that lets the owed be gone on without, and its
    // retakes were cleared at every tick, the two steps left taken up in turn once a second, 2026-12-20: "make the bot move".)
    player.story.explore.visits.pool_barred = barred;
    let all = player.travel.chart.maps.areas();
    if all.is_empty() {
        return Ok(if barred { Gate::Hold } else { Gate::Pass });
    }
    let mut owed = followers_owed(player, at)?;
    owed.extend(journal::owed(player, here, o.name)?);
    // (None once the party has the last level there is: the areas are gone into for their experience. The user, 2026-12-22: "now all level 12 focus on finishing the
    // playthrough and getting all steam achievements".)
    let grown = crate::play::story::levels::capped(player)?;
    let visits = &player.story.explore.visits;
    // (Nor for a Dark Urge or a campaign played for its quests, which roam no land for the sake of having seen it: `urge::goes_by`.)
    let areas = if grown || player.story.lead.urge || player.story.lead.quests { Vec::new() } else { missing(&all, &visits.stood, CLOSES[at].1) };
    for l in areas.into_iter().filter(|l| !visits.let_go.contains(l.name)) {
        let bounds: Vec<_> = all.iter().filter(|a| a.listed == l.name).collect();
        let campsite = bounds.iter().all(|a| camp(a));
        let brought_by = TAUGHT.iter().find(|(name, _)| *name == l.name).map(|(_, by)| *by).unwrap_or_default();
        // (The campsites are had by camping, not by a walk: they are asked for only where a step of the line camps there, and not
        // once that was given up.)
        if campsite && (brought_by.is_empty() || brought_by.iter().all(|name| player.story.given_up.contains_key(name))) {
            continue;
        }
        owed.push(Owed {
            what: format!("{} (level {})", l.name, l.level),
            land: l.land,
            deadline: CLOSES.iter().position(|(_, lands)| lands.contains(&l.land)).unwrap_or(at),
            tried_out: !campsite && bounds.iter().all(|a| visits.let_be(&a.name)),
            brought_by,
        });
    }
    let before = |step: usize| visits.before.get(CLOSES[step].0).copied();
    let reloads = |step: usize| visits.reloads.get(CLOSES[step].0).copied().unwrap_or(0);
    let mut gate = decide(&owed, at, here, &before, &reloads);
    let names = |of: &dyn Fn(&Owed) -> bool| owed.iter().filter(|o| of(o)).map(|o| o.what.clone()).collect::<Vec<_>>().join(", ");
    // (Sent back for the same again and again, the party is held: a journey to another land and back, each time for nothing new, is no way to it. Counted
    // by the step, in the memory that is kept across loads and runs: with the count lost at each, the party went back to the first act's lands four times in
    // an afternoon, 2026-12-19: "a lot of waypoint looping".)
    if matches!(gate, Gate::Back(_)) {
        let sent = player.story.explore.visits.reloads.entry(sent_as(o.name)).or_insert(0);
        *sent += 1;
        if *sent > BACKS {
            gate = Gate::Hold;
        }
    }
    if barred && gate == Gate::Pass {
        gate = Gate::Hold;
        if player.story.explore.visits.told_gate.replace(Instant::now()).is_none_or(|t| t.elapsed() > TELL_EVERY) {
            log_warning!(LOG, "{}: held: Minthara is not saved, and the pool is not stepped into without her", o.name);
        }
    }
    match &gate {
        Gate::Pass => {
            let lost = names(&|o| o.deadline < at);
            if !lost.is_empty() && player.story.explore.visits.told_gate.replace(Instant::now()).is_none_or(|t| t.elapsed() > TELL_EVERY) {
                log_warning!(LOG, "{}: beyond having now, with no save left from before to load for them: {lost}", o.name);
            }
            // (The save to come back to, should what this step closes turn out to be owed: the newest as it is taken up.)
            if newly {
                if let Some(save) = newest_save() {
                    log_info!(LOG, "{}: closes {:?} for good: {} {} is kept as the save from before it", o.name, CLOSES[at].1, if save.0 { "quicksave" } else { "autosave" }, save.1);
                    crate::play::chores::keep_for_good(&player.chores, save.0, save.1);
                    player.story.explore.visits.before.insert(o.name.to_string(), save);
                }
            }
        }
        Gate::Load(save) => {
            let by = owed.iter().filter(|o| o.deadline < at).map(|o| CLOSES[o.deadline].0).next().unwrap_or_default();
            let tries = player.story.explore.visits.reloads.entry(by.to_string()).or_insert(0);
            *tries += 1;
            let (kind, tries) = (if save.0 { "quicksave" } else { "autosave" }, *tries);
            log_warning!(LOG, "{}: {} owed, and {by} took the chance away: loading {kind} {} from before it (try {tries} of {RELOADS})", o.name, names(&|o| o.deadline < at), save.1);
        }
        Gate::Back(lands) => {
            log_info!(LOG, "{}: not before {} are had: back to {lands:?}", o.name, names(&|_| true));
            // (Only what brings what is owed is taken up again, not the whole land.)
            let wanted = || owed.iter().filter(|o| !o.tried_out && lands.contains(&o.land));
            let areas = wanted().filter(|o| o.brought_by.is_empty()).map(|o| o.land).collect();
            player.story.explore.visits.reopen = (areas, wanted().flat_map(|o| o.brought_by.iter().copied()).collect());
        }
        Gate::Hold => {
            if player.story.explore.visits.told_gate.replace(Instant::now()).is_none_or(|t| t.elapsed() > TELL_EVERY) {
                log_warning!(LOG, "{}: held: no way to {} was found (each is tried again in a while; a way is to be taught)", o.name, names(&|_| true));
            }
        }
    }
    Ok(gate)
}

/// What the journeys back made before the step `name` are counted under.
fn sent_as(name: &str) -> String {
    format!("sent back before {name}")
}

/// Whether the party was sent back to another land before the step `name` as often as it may be.
pub(super) fn sent_back(player: &Player, name: &str) -> bool {
    player.story.explore.visits.reloads.get(&sent_as(name)).is_some_and(|sent| *sent >= BACKS)
}

/// The gate before the step `name` holds, and everything else of the land was taken up again as often as it may be: the areas left are
/// tried once more at once, and where that brings nothing either they are let go of, the step taken without them (the save from before it
/// is kept for them). (Held for good, the party stood in the city with nothing left to do, 2026-12-17.)
pub(crate) fn let_pass(player: &mut Player, name: &str) {
    let Some(at) = CLOSES.iter().position(|(step, _)| *step == name) else { return };
    let lands = CLOSES[at].1;
    let all = player.travel.chart.maps.areas();
    let quests = journal::takeable(player, name).unwrap_or_else(|_| journal::left(player, name));
    if journal::held_out(player, &quests) {
        return;
    }
    // (Asked now: the flag the gate's check leaves is stale where the pool's step is not the one taken up, as it is not while the party stands at Last Light with
    // two steps of no use given up and taken up in turn, 2026-12-20: "still standing there not moving".)
    let barred_now = at == 0 && pool_barred(player, name).unwrap_or(false);
    let left = journal::left(player, name);
    let visits = &mut player.story.explore.visits;
    // (Who is not had too: they held the gate for good once the areas and the quests were let go, the party standing at the pool with nothing to do and the
    // two words above logged every tick, 2026-12-19: "character not moving at shar area".)
    let held: Vec<&Follower> = visits.followers.as_ref().map(|(_, missing)| missing.clone()).unwrap_or_default().into_iter().map(|i| &FOLLOWERS[i]).filter(|f| f.deadline <= at).collect();
    // (Never who would die for it, and never an exception for the prison's level: it asks 8 for every step in it. The user, 2026-12-20: "if act 1 bug fixed and all quest
    // there completed there is no need to even make any exceptions for moonrise prison level 7 at all". The party grows to it where it stands: the hunts and the exploring of
    // the land are taken up again now and then, and what the first act's lands still hold was gone back for by the journey made for it.)
    // (Barred by the live check too, should the list looked at now and then not hold her yet.)
    let dying = held.iter().find(|f| f.dies).map(|f| f.what).or_else(|| (barred_now || (at == 0 && visits.pool_barred)).then_some("the pool's level, Minthara or the prison's captives"));
    if let Some(dying) = dying {
        // (The retakes are counted across the whole hold, and counted afresh only as the hunts and the exploring are taken up again: cleared at every tick the two
        // steps left, each given up on the spot, were taken up in turn once a second for as long as the party stood at Last Light, 2026-12-20: "now its looping around
        // last light".)
        if player.story.hunt.short_at.get(GROW_AGAIN).is_none_or(|since| since.elapsed() >= GROW_EVERY) {
            player.story.hunt.short_at.insert(GROW_AGAIN.to_string(), Instant::now());
            player.story.explore.visits.again.clear();
            player.story.explore.visits.aside.clear();
            let reopened = walkthrough::progress::reopen_for_experience(player);
            if let Err(e) = walkthrough::act1::sweep::account_for_act_one(player) {
                log_info!(LOG, "{name}: the first act's steps could not be counted: {e}");
            }
            // (And the journey to the first act's lands again, no oftener than every half hour: the quests found fruitless are tried again there, and the goblins' camp is wiped out.)
            if player.story.hunt.short_at.get(TRIP_AGAIN).is_none_or(|since| since.elapsed() >= TRIP_EVERY) {
                player.story.hunt.short_at.insert(TRIP_AGAIN.to_string(), Instant::now());
                if walkthrough::progress::rearm_the_trip(player) {
                    log_warning!(LOG, "{name}: the party is short of level {PRISON_LEVEL}: the journey back to the first act's lands is made again for what is left there");
                }
            }
            log_warning!(
                LOG,
                "{name}: held for {dying}, who dies if it is gone on without: the party is to be of level {PRISON_LEVEL} first, with no exception: the hunts and the exploring are taken up again ({reopened} steps)"
            );
        }
        return;
    }
    // (Not while the hold goes on: the retakes were counted for nothing, each step tried over and over to no end, 2026-12-20: "still looping".)
    visits.again.clear();
    if !std::mem::replace(&mut visits.last_try, true) {
        log_info!(LOG, "{name}: held, and nothing else is left to do here: what is not had is tried once more");
        visits.aside.clear();
        return;
    }
    let people = held.into_iter().map(|f| f.what.to_string());
    // (Every quest left, those with no step to take up among them: with only the ones that had a step let go of here, a quest whose every step was done or waited for
    // what never comes held the gate for good, and each of its steps was taken up again at every round, 2026-12-20: "character still looping in last light inn".)
    let owed: Vec<String> = missing(&all, &visits.stood, lands).into_iter().map(|l| l.name.to_string()).chain(people).filter(|name| !visits.let_go.contains(name)).chain(left).collect();
    log_warning!(LOG, "{name}: no way to {} was found, try after try: going on without them", owed.join(", "));
    visits.let_go.extend(owed);
    visits.last_try = false;
}

/// What the hunts and the exploring taken up again while the gate holds for the prison's captives are kept under in the hunts' list of times.
const GROW_AGAIN: &str = "grown again for the prison's captives";
/// What the journey to the first act's lands made again for the prison's captives is kept under in the hunts' list of times.
const TRIP_AGAIN: &str = "journeyed again to the first act's lands for the prison's captives";
/// How long the party is let be between two such journeys.
const TRIP_EVERY: Duration = Duration::from_secs(30 * 60);
/// How long the party is let be between two takings up again of what it can hunt and explore, where a gate holds for the prison's captives.
const GROW_EVERY: Duration = Duration::from_secs(4 * 60);

/// The time now, in seconds of the calendar.
pub(crate) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::super::table::AREAS;
    use super::*;

    #[test]
    fn a_save_is_known_by_its_folder_s_name() {
        assert_eq!(save_of("Tav-1314126101123__QuickSave_444"), Some((true, 444)));
        assert_eq!(save_of("Tav-1314126101158__AutoSave_124"), Some((false, 124)));
        assert_eq!(save_of("Tav-1314126101158__Manual_Before_the_fight"), None);
        assert_eq!(save_of("notes"), None);
    }

    #[test]
    fn the_closing_steps_are_of_the_line_in_its_order() {
        use crate::play::story::walkthrough::MAIN_LINE;
        let places: Vec<usize> = CLOSES.iter().map(|(name, _)| MAIN_LINE.iter().position(|o| o.name == *name).unwrap_or_else(|| panic!("{name}: in the line"))).collect();
        assert!(places.windows(2).all(|w| w[0] < w[1]), "{places:?}");
        // (Every land of the table but the last is closed by one of them: the end's areas are the story's own.)
        for l in AREAS.iter().filter(|l| !matches!(l.land, "END_Main" | "INT_Main_A")) {
            assert!(CLOSES.iter().any(|(_, lands)| lands.contains(&l.land)), "{}", l.name);
        }
    }

    #[test]
    fn the_pool_is_the_first_closing_step_and_minthara_is_who_dies_if_it_is_taken_without_her() {
        assert!(is_the_pool("step into the pool to the Shadowfell"), "the pool's step");
        assert!(CLOSES.iter().skip(1).all(|(name, _)| !is_the_pool(name)), "no other closing step is the pool");
        assert!(!is_the_pool("take the road to Baldur's Gate"));
        let dying: Vec<&Follower> = FOLLOWERS.iter().filter(|f| f.dies).collect();
        assert_eq!(dying.len(), 1, "one follower dies for the pool");
        assert_eq!(dying[0].what, "Minthara");
        assert_eq!(dying[0].deadline, 0, "the pool is the step she is owed before");
        assert!(!dying[0].had.is_empty(), "the flags that tell she is saved");
    }

    #[test]
    fn the_prison_asks_its_own_level_for_every_step_with_no_exception() {
        use crate::play::story::walkthrough::{MAIN_LINE, MOONRISE_VISIT, PRISON_LEVEL};
        assert_eq!(PRISON_LEVEL, 8, "the user, 2026-12-20: no exception for Moonrise's prison, level 8 for every step in it");
        assert!(MOONRISE_VISIT[2..=5].iter().all(|name| MAIN_LINE.iter().any(|o| o.name == *name)), "Minthara's steps are of the line");
    }

    #[test]
    fn a_gate_sends_back_loads_or_holds() {
        let owed = |what: &str, land: &'static str, deadline: usize, tried_out: bool| Owed { what: what.to_string(), land, deadline, tried_out, brought_by: &[] };
        let saved = |_: usize| Some((true, 445, 1_797_238_765));
        let (never, twice) = (|_: usize| 0, |_: usize| RELOADS);
        assert_eq!(decide(&[], 0, "SCL_Main_A", &saved, &never), Gate::Pass);
        // Before the pool: Grymforge is still to be had, by the journey back; Minthara, in the land the party stands in, after it.
        let (grymforge, minthara) = (owed("UND_KethericCity", "WLD_Main_A", 0, false), owed("Minthara", "SCL_Main_A", 0, false));
        assert_eq!(decide(&[grymforge.clone(), minthara.clone()], 0, "SCL_Main_A", &saved, &never), Gate::Back(vec!["WLD_Main_A"]), "what lies a journey off first");
        assert_eq!(decide(std::slice::from_ref(&minthara), 0, "SCL_Main_A", &saved, &never), Gate::Back(vec!["SCL_Main_A"]));
        assert_eq!(decide(&[owed("UND_KethericCity", "WLD_Main_A", 0, true)], 0, "SCL_Main_A", &saved, &never), Gate::Hold, "every way tried of late");
        // Before the road: what the pool took away loads the save from before the pool, twice at most; then what is left counts.
        let colony = owed("COL_MindflayerColony", "SCL_Main_A", 1, false);
        assert_eq!(decide(&[grymforge.clone(), colony.clone()], 1, "SCL_Main_A", &saved, &never), Gate::Load((true, 445, 1_797_238_765)));
        assert_eq!(decide(std::slice::from_ref(&grymforge), 1, "SCL_Main_A", &saved, &twice), Gate::Pass, "loaded in vain: let go");
        assert_eq!(decide(&[grymforge.clone(), colony], 1, "SCL_Main_A", &|_| None, &never), Gate::Back(vec!["SCL_Main_A"]), "no save from before it: what is still to be had");
        assert_eq!(decide(&[minthara], 1, "SCL_Main_A", &saved, &never), Gate::Load((true, 445, 1_797_238_765)), "a follower lost is a save loaded");
    }

    #[test]
    fn the_followers_are_brought_by_objectives_of_the_line() {
        use crate::play::story::walkthrough::MAIN_LINE;
        for f in &FOLLOWERS {
            assert!(f.deadline < CLOSES.len() && !f.had.is_empty() && !f.brought_by.is_empty(), "{}", f.what);
            for name in f.brought_by {
                assert!(MAIN_LINE.iter().any(|o| o.name == *name && o.level == f.land), "{}: {name} is of the line, in {}", f.what, f.land);
            }
        }
    }

    #[test]
    fn the_areas_taught_are_come_to_by_steps_of_the_line() {
        use crate::play::story::walkthrough::{Done, MAIN_LINE};
        for (name, by) in TAUGHT {
            let land = AREAS.iter().find(|l| l.name == name).map(|l| l.land);
            assert!(by.iter().all(|step| MAIN_LINE.iter().any(|o| o.name == *step && Some(o.level) == land)), "{name}: steps of the line, in its land");
            // (The House of Hope has been looked into before it is broken into: its last step is done by standing in it.)
            let comes_in = |done: &Done| *done == Done::SetFoot(name) || name == "CTY_HouseOfHope" && matches!(done, Done::Either(Done::Near(..), _));
            assert!(by.last().is_some_and(|step| MAIN_LINE.iter().any(|o| o.name == *step && comes_in(&o.done))), "{name}: the last sets foot in it");
        }
    }
}
