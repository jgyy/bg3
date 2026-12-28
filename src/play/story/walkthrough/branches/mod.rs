//! Side branches of the playthrough: Steam's achievements the run itself cannot have any more (the first act's, missed there). Once the
//! credits have rolled, or when `bg3bot branch NAME` asks for one, a save kept from before is loaded, its few steps are gone through, and
//! the run is taken up again from the save it was left at, with all the bot had learnt of it: what is done on a branch, and who falls
//! there, is not true of the run.

mod assassin;
mod ceremorphosis;
mod emperor;
pub(super) mod forge;
pub(super) mod orchid;
pub(super) mod sazza;

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::progress::{done, holds, level, ACT_TWO_LEVEL};
use super::{plain, Done, Goal, Objective, MAIN_LINE};
use crate::bridge::BridgeError;
use crate::campaigns;
use crate::logging::Logger;
use crate::play::memory::Memory;
use crate::play::story::explore::areas::gate;
use crate::play::story::host;
use crate::play::{chores, Player};
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.story");

/// How long the run's save is waited for before it is asked for again (none is made in a fight, a talk or a tight spot).
const SAVE_TAKES: Duration = Duration::from_secs(10);
/// How long the game is given to write a save out once its folder is there.
const WRITTEN: Duration = Duration::from_secs(3);

/// How long nothing of a branch is left to do before it is over (the land it begins in is still loading, or a step's flag is on its way).
const NOTHING_LEFT: Duration = Duration::from_secs(45);

/// A side branch: an achievement, the save it is had from, and the steps that lead to it.
pub(crate) struct Branch {
    /// its name, for the command line and the log
    pub(crate) name: &'static str,
    /// the achievement's name with Steam
    pub(crate) achievement: &'static str,
    /// the save it begins at in the campaigns played before the branches were: a quicksave or not, and its number
    from: (bool, u64),
    /// the step of the main line it begins before: the save made then is kept, each campaign's own (see [`mark`])
    begins: &'static str,
    /// its steps, leg by leg, in order
    legs: &'static [Leg],
    /// what is said in its talks, best first, before anything the talk's own scene or the steps would have said
    says: &'static [&'static str],
    /// whom no hunt goes for on it, by how their names begin: those it needs alive, or at peace
    spares: &'static [&'static str],
}

/// A leg of a side branch.
enum Leg {
    /// steps of the branch's own
    Own(&'static [Objective]),
    /// steps of the main line it leans on, by their names, in order
    Main(&'static [&'static str]),
    /// stretches of the main line (each from the step of the first name to that of the second), gone through only until the party is of the
    /// level: the user's rule holds on a branch as well, "MUST BE LEVEL 6+ before entering act 2" (2026-12-19)
    Grow(i64, &'static [(&'static str, &'static str)]),
}

impl Leg {
    /// The steps of its own, if it is one of those.
    fn own(&self) -> &'static [Objective] {
        match self {
            Leg::Own(steps) => steps,
            Leg::Main(_) | Leg::Grow(..) => &[],
        }
    }

    /// Its steps, in order: its own, or those of the main line. (Of a stretch to grow on, what brings little or no experience is left out: the
    /// walks through every corner, ten minutes of which brought next to nothing in the crèche, 2026-12-22, the shops, the camps, the nights.)
    fn steps(&self) -> Vec<&'static Objective> {
        let at = |name: &str| MAIN_LINE.iter().position(|o| o.name == name);
        match self {
            Leg::Own(steps) => steps.iter().collect(),
            Leg::Main(names) => names.iter().filter_map(|name| at(name).and_then(|i| MAIN_LINE.get(i))).collect(),
            Leg::Grow(_, stretches) => {
                let whole = stretches.iter().filter_map(|(from, to)| MAIN_LINE.get(at(from)?..=at(to)?)).flatten();
                whole.filter(|o| !matches!(o.goal, Goal::Explore | Goal::Shop(_) | Goal::Prizes | Goal::Camp(_) | Goal::Nights)).collect()
            }
        }
    }
}

/// The branch under way, as it is kept on disk.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Under {
    /// the branch's name
    #[serde(default)]
    pub name: String,
    /// the save the run was left at: a quicksave or not, and its number
    #[serde(default)]
    pub back: Option<(bool, u64)>,
    /// whether the run's credits had rolled already (nothing is left to go back for but the next branch)
    #[serde(default)]
    pub after_credits: bool,
    /// when it was begun (seconds of the calendar): every save made since is the branch's own. (Not told by the saves' numbers: each campaign
    /// counts its own, and the first campaign's are lower than the run's.)
    #[serde(default)]
    pub begun: u64,
}

/// What the player knows of its side branches.
#[derive(Debug, Default)]
pub(crate) struct Branches {
    /// the one under way
    pub(crate) under: Option<Under>,
    /// those gone through already, whatever came of them, by name
    pub(crate) run: std::collections::BTreeSet<String>,
    /// since when nothing of the one under way is left to do
    idle_since: Option<Instant>,
    /// the one asked for while the run goes on
    wanted: Option<Wanted>,
    /// when the branch was last told to be saved where it begins
    first_saved: Option<Instant>,
}

/// A branch asked for while the run goes on: it is left for as soon as the run is saved where it stands.
#[derive(Debug, Clone)]
struct Wanted {
    /// the branch's name
    name: String,
    /// when the run was last told to be saved for it, and the newest save there was then
    saving: Option<(Instant, Option<(bool, u64)>)>,
    /// since when a newer save is there
    saved: Option<Instant>,
}

/// The last quicksave before the pool of the second act, the first act's lands still open by the map (2026-12-20, `saves-aside/gates`: the
/// one the gate of "step into the pool to the Shadowfell" kept; the pool closes them).
const BEFORE_THE_POOL: (bool, u64) = (true, 931);

/// The step it is kept from before.
const THE_POOL: &str = "step into the pool to the Shadowfell";

/// The scroll that calls Shovel, the quasit the achievement asks for, on a table in the apothecary's cellar at (-685, -1, -346). (Its spell
/// is `Target_FOR_ThayanCellar_SummonQuasit`; the scroll in the djinni's lamp calls another quasit, which does not count.)
const SHOVELS_SCROLL: &str = "S_FOR_Scroll_SummonQuasit_becf4188-27e5-47aa-ba24-70b074343bd4";
/// "Rude, Crude, and Full of Attitude": Shovel was found and summoned.
const RUDE_CRUDE: &str = "BG3_Quest19";

/// The branches, in the order they are gone through.
pub(crate) const BRANCHES: &[Branch] = &[SHOVEL, assassin::ASSASSIN, forge::FORGE, emperor::EMPEROR, orchid::ORCHIDS_GIFT, ceremorphosis::CEREMORPH, sazza::CAGED];

/// Shovel the quasit, out of the first act.
const SHOVEL: Branch = Branch {
    name: "shovel",
    achievement: RUDE_CRUDE,
    from: BEFORE_THE_POOL,
    begins: THE_POOL,
    legs: &[
        Leg::Own(&[Objective { once: true, ..plain("go to the Blighted Village for Shovel", "SCL_Main_A", Goal::Travel("Blighted Village"), Done::LeftLevel("SCL_Main_A")) }]),
        Leg::Main(&["go down into the apothecary's cellar", "pull the wall lever behind the crates in the apothecary's cellar"]),
        Leg::Own(&[
            Objective {
                optional: true,
                ..plain("take Shovel's scroll in the apothecary's cellar", "WLD_Main_A", Goal::Take(SHOVELS_SCROLL), Done::Either(&Done::Held(SHOVELS_SCROLL), &Done::Had(RUDE_CRUDE)))
            },
            Objective { optional: true, needs: Some(&Done::Held(SHOVELS_SCROLL)), ..plain("call Shovel", "WLD_Main_A", Goal::Use(SHOVELS_SCROLL), Done::Had(RUDE_CRUDE)) },
        ]),
    ],
    says: &[],
    spares: &[],
};

/// The branch of this name.
fn named(name: &str) -> Option<&'static Branch> {
    BRANCHES.iter().find(|b| b.name == name)
}

/// Whom no hunt goes for on the branch under way, if one is.
pub(crate) fn spares(player: &Player) -> &'static [&'static str] {
    player.branches.under.as_ref().and_then(|under| named(&under.name)).map_or(&[], |branch| branch.spares)
}

/// Every step of every side branch.
pub(super) fn steps() -> impl Iterator<Item = &'static Objective> {
    BRANCHES.iter().flat_map(|b| b.legs).flat_map(Leg::own)
}

/// The step of this name: of the main line, or of a side branch.
pub(crate) fn step_named(name: &str) -> Option<&'static Objective> {
    MAIN_LINE.iter().find(|o| o.name == name).or_else(|| steps().find(|o| o.name == name))
}

/// The step of the branch under way to pursue now; the outer None where no branch is.
pub(super) fn now(player: &mut Player) -> Result<Option<Option<(&'static Objective, String)>>, BridgeError> {
    let Some(branch) = player.branches.under.as_ref().and_then(|under| named(&under.name)) else { return Ok(None) };
    // (Not before its save is loaded: nothing of it can be done in the game it is begun from.)
    if player.reload {
        return Ok(Some(None));
    }
    let Some(host) = host(player)? else { return Ok(Some(None)) };
    let Some(level) = level(player, &host)? else { return Ok(Some(None)) };
    if !player.steam.account(branch.achievement) {
        for leg in branch.legs {
            if let Leg::Grow(grown, _) = leg {
                if holds(player, &host, &level, &Done::PartyLevel(*grown))? {
                    continue;
                }
            }
            for o in leg.steps().into_iter().filter(|o| o.level == level) {
                if player.story.given_up.contains_key(o.name) || done(player, &host, &level, o)? {
                    continue;
                }
                // (The road down to the second act is not taken short of its level. Held back only after it was chosen, it had the party stand before
                // it for as long as the bot ran, 2026-12-22: with nothing else left the branch is over.)
                if matches!(o.goal, Goal::Use(road) if road.contains("TeleporterToSCL")) && !holds(player, &host, &level, &Done::PartyLevel(ACT_TWO_LEVEL))? {
                    if player.story.short.insert(branch.name) {
                        log_warning!(LOG, "{}: the party is below level {ACT_TWO_LEVEL}, and nothing is left on the branch to grow on", o.name);
                    }
                    continue;
                }
                if match o.needs {
                    Some(need) => holds(player, &host, &level, need)?,
                    None => true,
                } {
                    player.branches.idle_since = None;
                    return Ok(Some(Some((o, host))));
                }
            }
        }
    }
    player.branches.idle_since.get_or_insert_with(Instant::now);
    Ok(Some(None))
}

/// What is said first in the talks of the branch under way.
pub(crate) fn says(player: &Player) -> &'static [&'static str] {
    player.branches.under.as_ref().and_then(|under| named(&under.name)).map_or(&[], |b| b.says)
}

/// Whether the branch under way is over: its achievement is had, or nothing of it is left to do.
pub(crate) fn over(player: &mut Player) -> bool {
    let Some(branch) = player.branches.under.as_ref().and_then(|under| named(&under.name)) else { return player.branches.under.is_some() };
    !player.reload && (player.steam.account(branch.achievement) || player.branches.idle_since.is_some_and(|t| t.elapsed() >= NOTHING_LEFT))
}

/// The credits roll on the branch under way: nothing of it is left to do, and it is [`over`] once Steam tells of the achievement given with
/// them, or a while after.
pub(crate) fn rolled(player: &mut Player) {
    player.branches.idle_since.get_or_insert_with(Instant::now);
}

/// The next branch to go through once the credits have rolled: its achievement is not had, and it was not gone through before.
pub(crate) fn next(player: &mut Player) -> Option<&'static str> {
    BRANCHES.iter().find(|b| !player.branches.run.contains(b.name) && !player.steam.account(b.achievement)).map(|b| b.name)
}

/// Notes that the branch of this name is asked for: [`leave`] goes to it.
pub(crate) fn want(player: &mut Player, name: &str) {
    log_info!(LOG, "the side branch \"{name}\" is asked for: the run is saved first, where it stands");
    player.branches.wanted = Some(Wanted { name: name.to_string(), saving: None, saved: None });
}

/// Goes to the branch asked for, if one is: at once where the run's credits have rolled, else at a quiet moment, the run saved.
pub(crate) fn leave(player: &mut Player, after_credits: bool) -> Result<(), BridgeError> {
    save_first(player)?;
    let Some(mut wanted) = player.branches.wanted.take() else { return Ok(()) };
    if after_credits || wanted.saved.is_some_and(|at| at.elapsed() >= WRITTEN) {
        begin(player, &wanted.name, after_credits);
        return Ok(());
    }
    if wanted.saved.is_none() {
        match wanted.saving {
            Some((at, _)) if at.elapsed() < Duration::from_secs(1) => {}
            Some((_, before)) if chores::newest() != before => wanted.saved = Some(Instant::now()),
            Some((at, _)) if at.elapsed() < SAVE_TAKES => {}
            _ => {
                if !player.reload && player.state.level.is_some() && player.state.dialogs.is_empty() && !player.state.in_combat() {
                    wanted.saving = Some((Instant::now(), chores::newest()));
                    player.branches.wanted = Some(wanted);
                    return player.save();
                }
            }
        }
    }
    player.branches.wanted = Some(wanted);
    Ok(())
}

/// Saves the branch under way as soon as it is loaded: until it has a quicksave of its own the newest is still the run's, and whoever
/// falls there would load that one by its key, in another campaign even.
fn save_first(player: &mut Player) -> Result<(), BridgeError> {
    let Some(begun) = player.branches.under.as_ref().map(|under| under.begun).filter(|begun| *begun > 0) else { return Ok(()) };
    let quiet = !player.reload && player.state.level.is_some() && player.state.dialogs.is_empty() && !player.state.in_combat();
    if !quiet || player.branches.first_saved.is_some_and(|at| at.elapsed() < SAVE_TAKES) {
        return Ok(());
    }
    player.branches.first_saved = Some(Instant::now());
    if !gate::made_since(begun).iter().any(|(quick, _)| *quick) {
        log_info!(LOG, "the side branch has no save of its own yet: saving the game (quicksave)");
        return player.save();
    }
    Ok(())
}

/// The step `step` of the main line is taken up: where a branch begins before it, the newest save is kept for good, for that branch to begin at. (The
/// saves of [`Branch::from`] are those of the campaigns the branches were written in: no other has them.)
pub(super) fn mark(player: &mut Player, step: &str) {
    if player.branches.under.is_some() || player.story.explore.visits.before.contains_key(step) || !BRANCHES.iter().any(|b| b.begins == step) {
        return;
    }
    let Some(save) = gate::newest_save() else { return };
    log_info!(LOG, "{step}: {} {} is kept, for a side branch to begin at", if save.0 { "quicksave" } else { "autosave" }, save.1);
    chores::keep_for_good(&player.chores, save.0, save.1);
    player.story.explore.visits.before.insert(step.to_string(), save);
}

/// The save the branch begins at: the one asked for, the one kept from before its step in this campaign, or, in a campaign from before those were
/// kept, the branch's own.
fn beginning(player: &Player, branch: &Branch, asked: Option<(bool, u64)>) -> Option<(bool, u64)> {
    asked.or_else(|| player.story.explore.visits.before.get(branch.begins).map(|save| (save.0, save.1))).or_else(|| (!player.steam.anew).then_some(branch.from))
}

/// Leaves the run for the branch of this name: what the bot has learnt of the run is laid by, and the branch's save is to be loaded.
/// Whether it is begun.
pub(crate) fn begin(player: &mut Player, asked: &str, after_credits: bool) -> bool {
    // (The number of a quicksave after the name: one made on an earlier try, to begin at instead.)
    let mut words = asked.split_whitespace();
    let name = words.next().unwrap_or_default();
    let from = words.next().and_then(|n| n.parse().ok()).map(|n| (true, n));
    let Some(branch) = named(name) else {
        log_warning!(LOG, "no side branch is called \"{name}\": there are {}", BRANCHES.iter().map(|b| b.name).collect::<Vec<_>>().join(", "));
        return false;
    };
    if player.branches.under.is_some() {
        log_warning!(LOG, "the side branch \"{name}\" is not begun: another one is under way");
        return false;
    }
    player.branches.run.insert(name.to_string());
    let Some((quick, number)) = beginning(player, branch, from) else {
        log_warning!(LOG, "the side branch \"{name}\" is not begun: no save is kept from before \"{}\"", branch.begins);
        return false;
    };
    let back = chores::newest();
    if let Some((quick, number)) = back {
        chores::keep_for_good(&player.chores, quick, number);
    }
    player.remember();
    if !player.memory.as_ref().is_some_and(|(path, kept)| kept.save(&laid_by(path))) {
        log_warning!(LOG, "the side branch \"{name}\" is not begun: what is known of the run could not be laid by");
        return false;
    }
    // (It may be begun at a save of another campaign.)
    campaigns::look_among(campaigns::Whose::Anybodys);
    player.load_numbered(quick, number);
    if !player.reload {
        return false;
    }
    log_info!(LOG, "the run is left at {back:?} for the side branch \"{name}\" ({}): it is taken up again afterwards", branch.achievement);
    player.branches.under = Some(Under { name: name.to_string(), back, after_credits, begun: gate::now() });
    player.branches.first_saved = None;
    player.branches.idle_since = None;
    player.state.credits = false;
    // (Who is of the company there is another matter: nobody met since is missed, and no older save is loaded to have them back.)
    player.kept = Default::default();
    true
}

/// Ends the branch under way: what was learnt of the run is taken up again, and the save it was left at is to be loaded, unless its
/// credits had rolled. Whether they had.
pub(crate) fn end(player: &mut Player) -> bool {
    let Some(under) = player.branches.under.take() else { return false };
    let got = named(&under.name).is_some_and(|b| player.steam.account(b.achievement));
    log_info!(LOG, "the side branch \"{}\" is over: its achievement is {}", under.name, if got { "had" } else { "not had" });
    player.branches.idle_since = None;
    // (Those that rolled were the branch's.)
    player.state.credits = false;
    if let Some(kept) = player.memory.as_ref().map(|(path, _)| Memory::load(&laid_by(path))) {
        player.story = Default::default();
        player.combat = Default::default();
        player.kept = Default::default();
        player.take_up(&kept);
        player.branches.under = None;
    }
    // (Its saves are never the run's: the key that loads the newest would take one of them, from another campaign even. And a bot started again
    // before the run is saved goes on with the run's campaign, not with the one played last.)
    if under.begun > 0 {
        player.lay_these(gate::made_since(under.begun));
    }
    if let (Some(dir), Some(id)) = (player.state_dir.as_deref(), player.campaign.id.as_deref()) {
        if let Err(e) = campaigns::ask(dir, id) {
            log_warning!(LOG, "the run's campaign is not written down for the next start: {e}");
        }
    }
    if let (false, Some((quick, number))) = (under.after_credits, under.back) {
        player.load_numbered(quick, number);
    }
    under.after_credits
}

/// Where what is known of the run is laid by while a branch is gone through, for the memory kept at `path`.
fn laid_by(path: &std::path::Path) -> std::path::PathBuf {
    path.with_file_name("memory-run.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_branch_leads_to_its_achievement() {
        for b in BRANCHES {
            assert!(b.achievement.starts_with("BG3_Quest"), "{}: Steam's own name", b.name);
            for leg in b.legs {
                let there = |name: &str| MAIN_LINE.iter().any(|o| o.name == name);
                match leg {
                    Leg::Own(steps) => assert!(!steps.is_empty(), "{}: a leg of its own has steps", b.name),
                    Leg::Main(names) => assert_eq!(leg.steps().len(), names.len(), "{}: every step it leans on is of the main line", b.name),
                    Leg::Grow(_, stretches) => {
                        assert!(stretches.iter().all(|(from, to)| there(from) && there(to)), "{}: both ends of a stretch are of the main line", b.name);
                        assert!(stretches.iter().all(|stretch| !Leg::Grow(1, std::slice::from_ref(stretch)).steps().is_empty()), "{}: in the line's order", b.name);
                    }
                }
            }
            assert!(b.legs.last().and_then(|leg| leg.own().last()).is_some_and(|o| o.done == Done::Had(b.achievement)), "{}: the last step is done once it is had", b.name);
            assert_eq!(named(b.name).map(|found| found.achievement), Some(b.achievement), "{}: a name of its own", b.name);
        }
    }

    #[test]
    fn a_step_is_found_by_its_name_wherever_it_belongs() {
        assert_eq!(step_named("call Shovel").map(|o| o.level), Some("WLD_Main_A"));
        assert_eq!(step_named("kill Orin").map(|o| o.level), Some("CTY_Main_A"));
        assert!(step_named("no such step").is_none());
        // (Given up on a branch, a step is not to be taken for one of the run's.)
        assert!(steps().all(|o| MAIN_LINE.iter().all(|m| m.name != o.name)));
    }

    #[test]
    fn the_branch_under_way_is_kept_on_disk() {
        let under = Under { name: "shovel".into(), back: Some((true, 1250)), after_credits: false, begun: 1_797_925_276 };
        let text = serde_json::to_string(&under).expect("written");
        assert_eq!(serde_json::from_str::<Under>(&text).expect("read"), under);
        assert_eq!(serde_json::from_str::<Under>("{}").expect("read"), Under::default(), "missing fields are none");
    }
}
