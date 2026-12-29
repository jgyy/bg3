//! What the bot keeps across runs, in the state folder's `memory.json`: where the chasms are, the enemies too
//! strong for the party or out of its reach, what the party spent since its rests, and where the waypoints stand. A
//! game restarts and the bot with it; neither moves a chasm or a waypoint, nor gives a spell slot back.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::combat::budget::Ledger;
use super::Player;
use crate::logging::Logger;
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.memory");

/// What the bot keeps across runs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    /// where party members fell into chasms
    #[serde(default)]
    pub chasms: Vec<[f64; 3]>,
    /// enemies the party fell to or could not reach (names)
    #[serde(default)]
    pub too_strong: BTreeSet<String>,
    /// what the party spent since its rests (spell slots, what else a rest brings back)
    #[serde(default)]
    pub spent: Ledger,
    /// what the party had spent when the game was last saved (a save loaded takes the party back to it)
    #[serde(default)]
    pub saved_spent: Ledger,
    /// the same of the saves before it, the newest last
    #[serde(default)]
    pub earlier_spent: Vec<Ledger>,
    /// when the last save was asked for, and those before it, the newest last (seconds of the calendar)
    #[serde(default)]
    pub saved_epochs: (u64, Vec<u64>),
    /// the quicksave and autosave numbers below which saves are of a timeline the playthrough was gone back from (set by
    /// hand after loading an older save to play on from it): no older save is picked past them
    #[serde(default)]
    pub save_floor: (u64, u64),
    /// the quicksaves never loaded, first to last ((0, 0): none)
    #[serde(default)]
    pub skipped_saves: (u64, u64),
    /// the saves of a timeline gone back from, never loaded any more: a quicksave or not, and its number (see `play::rollback`)
    #[serde(default)]
    pub saves_aside: BTreeSet<(bool, u64)>,
    /// the camp's chest, which feeds the party's nights as its packs do (see `pack::heed_chest`)
    #[serde(default)]
    pub camp_chest: Option<String>,
    /// how the party's company stood at the last look (see `story::company`)
    #[serde(default)]
    pub company: super::story::company::Record,
    /// the walkthrough's objectives given up, each with when (seconds of the calendar)
    #[serde(default)]
    pub given_up: BTreeMap<String, u64>,
    /// those of them that nothing came of, each with when that was first found (seconds of the calendar)
    #[serde(default)]
    pub fruitless: BTreeMap<String, u64>,
    /// the enemies no hunt goes after any more: none of the party came to them
    #[serde(default)]
    pub prey_left: BTreeSet<String>,
    /// the answers that lost their roll before a load, which are given no more (see `dialog::fate`)
    #[serde(default)]
    pub rolls_lost: BTreeSet<String>,
    /// the story's flags a lost roll set, which nothing is taken back for
    #[serde(default)]
    pub rolls_borne: BTreeSet<String>,
    /// the party's level when the hunts were last taken up again
    #[serde(default)]
    pub hunted_at: Option<i64>,
    /// the side matters done by coming to a place, each with when the party came to it (seconds of the calendar)
    #[serde(default)]
    pub came_to: BTreeMap<String, u64>,
    /// where the party fell, and its level then: kept clear of until it is stronger
    #[serde(default)]
    pub fell_at: Vec<([f64; 3], i64)>,
    /// the land (the game's level) each of those falls was in, in step with them ("" or missing: any land)
    #[serde(default)]
    pub fell_in: Vec<String>,
    /// stretches the engine walked nobody through (it moved the walker across at once)
    #[serde(default)]
    pub walls: Vec<[[f64; 3]; 2]>,
    /// the tiles of ground the party has seen, by level (see `story::explore`)
    #[serde(default)]
    pub explored: BTreeMap<String, BTreeSet<[i32; 3]>>,
    /// how near a tile the party had to come for it to count as seen, when `explored` was kept (the first act's lands are walked afresh where this is not the radius now)
    #[serde(default)]
    pub seen_radius: f64,
    /// where a travel to each waypoint set the party down (by the waypoint's name on the map)
    #[serde(default)]
    pub waypoints: BTreeMap<String, [f64; 3]>,
    /// the books read (see `story::loot::books`)
    #[serde(default)]
    pub read: BTreeSet<String>,
    /// when each of them was read, in seconds of the calendar
    #[serde(default)]
    pub read_at: BTreeMap<String, u64>,
    /// what passed checks showed and was seen to, and when, in seconds of the calendar (see `story::loot::finds`)
    #[serde(default)]
    pub finds: BTreeMap<String, u64>,
    /// the tiles of ground no walk got the party to, by level, and how many times (see `story::explore`)
    #[serde(default)]
    pub failed: BTreeMap<String, Vec<([i32; 3], u32)>>,
    /// where jumps did not land more than once, by level (a wall the map took for a gap: no jump is planned about it)
    #[serde(default)]
    pub jumps_failed: BTreeMap<String, Vec<[f64; 3]>>,
    /// the pass of exploring under way, and the spots it left (a restart does not walk to them all again)
    #[serde(default)]
    pub unreached: (String, BTreeSet<[i32; 3]>),
    /// who was spoken to once already (see `play::talkers`: a restart does not send the party to them all again)
    #[serde(default)]
    pub chatted: BTreeSet<String>,
    /// the waypoints the party has stood by, by level (a level's waypoints are walked to once)
    #[serde(default)]
    pub shrines: BTreeMap<String, BTreeSet<String>>,
    /// where the game refused a jump outright, by level (bars or a rail the map took for a gap: none is planned about it for hours. Kept
    /// without their levels, 121 spots of the city and the shadow lands shut the climbs of the monastery's ruins, 2026-12-25.)
    #[serde(default)]
    pub jumps_refused: BTreeMap<String, Vec<[f64; 3]>>,
    /// the climbs and gaps without an item the party was ordered over again and again to no avail (no way is planned over them
    /// for hours), by the place they lead to
    #[serde(default)]
    pub tired_climbs: Vec<String>,
    /// the game's areas the party has set foot in, each with its level then and when (see `story::explore::areas`)
    #[serde(default)]
    pub areas: BTreeMap<String, (i64, u64)>,
    /// the save kept from before each step that closes lands for good: a quicksave or not, its number, when it was made
    #[serde(default)]
    pub saves_before: BTreeMap<String, (bool, u64, u64)>,
    /// how many times each of those saves was loaded for areas left behind
    #[serde(default)]
    pub area_reloads: BTreeMap<String, u32>,
    /// the areas no gate asks for any more (set by hand)
    #[serde(default)]
    pub areas_let_go: BTreeSet<String>,
    /// the id of the campaign all this is of (see `crate::campaigns`)
    #[serde(default)]
    pub campaign: Option<String>,
    /// when that campaign was begun (seconds of the calendar), while it has no save to tell its id
    #[serde(default)]
    pub begun: Option<u64>,
    /// up to which level each land's areas were open to the party when it was last explored
    #[serde(default)]
    pub areas_opened: BTreeMap<String, i64>,
    /// the side branch under way for an achievement, if one is (see `story::walkthrough::branches`)
    #[serde(default)]
    pub branch: Option<super::story::walkthrough::branches::Under>,
    /// the side branches gone through already, by name
    #[serde(default)]
    pub branches_run: BTreeSet<String>,
    /// the things themselves of the kinds the line takes that are made only on the way (see `play::state::GameState::made`)
    #[serde(default)]
    pub made: BTreeMap<String, String>,
    /// whether the campaign is played with the cheat (see `play::cheat`)
    #[serde(default)]
    pub cheat: bool,
    /// whether the campaign is played for its quests (see `story::walkthrough::questing`)
    #[serde(default)]
    pub quests: bool,
    /// whether every part of every land is walked over in it (see `story::walkthrough::questing`)
    #[serde(default)]
    pub everywhere: bool,
    /// what the campaign has earned of the game's achievements by its own deeds (see `play::steam::earned`)
    #[serde(default)]
    pub earned: super::steam::earned::Earned,
}

impl Memory {
    /// The file it is kept in, in `state_dir`.
    pub fn path(state_dir: &Path) -> PathBuf {
        state_dir.join("memory.json")
    }

    /// The copy kept beside it of what was last read whole.
    fn copy_of(path: &Path) -> PathBuf {
        path.with_extension("last.json")
    }

    /// Reads it from `path`: nothing remembered when the file is missing, and what was last read whole where it is unreadable. (Mended by hand while the
    /// bot was still at its last writing, the file held the one and the tail of the other: the run went on with nothing remembered, and took up a hundred
    /// steps it was long done with, 2026-12-23.)
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else { return Memory::default() };
        serde_json::from_str(&text).unwrap_or_else(|e| {
            let kept = std::fs::read_to_string(Memory::copy_of(path)).ok().and_then(|text| serde_json::from_str(&text).ok());
            let instead = if kept.is_some() { "the copy of the last start is taken" } else { "starting afresh" };
            log_warning!(LOG, "{} is unreadable ({e}): {instead}", path.display());
            kept.unwrap_or_default()
        })
    }

    /// Reads it for a run ([`Memory::load`]): what is readable is copied first, what is not is laid aside, before the run writes over it.
    pub fn open(path: &Path) -> Self {
        if let Ok(text) = std::fs::read_to_string(path) {
            let to = if serde_json::from_str::<Memory>(&text).is_ok() { Memory::copy_of(path) } else { path.with_extension("unreadable.json") };
            if let Err(e) = std::fs::copy(path, &to) {
                log_warning!(LOG, "could not copy the memory to {}: {e}", to.display());
            }
        }
        Memory::load(path)
    }

    /// Writes it to `path`, whole or not at all: beside it first, then in its place (a failure is logged: the bot plays on without it). Whether it is written.
    pub fn save(&self, path: &Path) -> bool {
        let beside = path.with_extension("new.json");
        let written = serde_json::to_string_pretty(self)
            .map_err(|e| e.to_string())
            .and_then(|text| std::fs::write(&beside, text + "\n").and_then(|()| std::fs::rename(&beside, path)).map_err(|e| e.to_string()));
        if let Err(e) = written {
            log_warning!(LOG, "could not keep the memory in {}: {e}", path.display());
            return false;
        }
        true
    }
}

impl Player {
    /// Takes up what was kept of the runs before.
    pub(super) fn take_up(&mut self, kept: &Memory) {
        (self.cheat.on, self.questing.on, self.questing.everywhere.0) = (kept.cheat, kept.quests, kept.everywhere);
        self.saved_ledger = kept.saved_spent.clone();
        self.saved_history = kept.earlier_spent.clone();
        self.saved_epochs = kept.saved_epochs.clone();
        self.save_floor = kept.save_floor;
        self.skipped_saves = kept.skipped_saves;
        self.aside.saves = kept.saves_aside.clone();
        self.pack.chest = kept.camp_chest.clone();
        self.kept.restore(&kept.company);
        self.story.restore_given_up(&kept.given_up);
        self.state.made = kept.made.clone();
        self.story.restore_fruitless(&kept.fruitless);
        self.story.restore_came_to(&kept.came_to);
        // (Forgotten, every bot begun again sent the party round all the hunts of the land once more, 2026-12-25.)
        (self.story.hunt.left_for_good, self.story.hunt.taken_up_at) = (kept.prey_left.clone(), kept.hunted_at);
        (self.story.boost.fate.barred, self.story.boost.fate.borne) = (kept.rolls_lost.clone(), kept.rolls_borne.clone());
        crate::play::story::walkthrough::act1::sweep::hunts_mended(self);
        self.travel.chasms = kept.chasms.clone();
        self.story.waypoints.places = kept.waypoints.clone();
        // (Longer and steeper stretches were no moves through a wall: scenes and journeys, kept so by an earlier watch. Nor those across the burning inn's yard: loads.)
        self.travel.walls = kept
            .walls
            .iter()
            .filter(|w| crate::play::story::travel::may_be_a_wall(w) && !(crate::play::story::walkthrough::act1::in_inn_yard(w[0]) && crate::play::story::walkthrough::act1::in_inn_yard(w[1])))
            .copied()
            .collect();
        self.story.explore.seen = kept.explored.clone();
        // (Tiles seen from farther than the radius now asked of the party count for nothing: the first act's lands are walked afresh, tile by tile, for the corners the map still shows black.)
        if (kept.seen_radius - crate::play::story::explore::SEEN).abs() > 0.01 {
            for land in ["WLD_Main_A", "CRE_Main_A"] {
                self.story.explore.seen.remove(land);
            }
        }
        self.story.explore.stood_by = kept.shrines.clone();
        self.story.explore.visits.stood = kept.areas.clone();
        self.story.explore.visits.before = kept.saves_before.clone();
        self.story.explore.visits.reloads = kept.area_reloads.clone();
        self.story.explore.visits.let_go = kept.areas_let_go.clone();
        self.story.explore.visits.opened = kept.areas_opened.clone();
        self.story.explore.restore(&kept.failed, &kept.unreached);
        self.story.talkers.restore(&kept.chatted);
        self.travel.chart.restore_jumps(&kept.jumps_failed, &kept.jumps_refused);
        self.travel.chart.tired.extend(kept.tired_climbs.iter().map(|key| (key.clone(), std::time::Instant::now())));
        self.story.loot.finds.seen_to.clone_from(&kept.finds);
        // (A campaign that sees everything of its lands makes no way of its own for an achievement the account has: a hireling was hired, brought up five levels and let go again, Lae'zel left
        // behind meanwhile, with all 54 of them had: "help reduce wasted movements", the user, 2026-12-29.)
        (self.steam.anew, self.steam.earned) = (kept.quests && !kept.everywhere, kept.earned.clone());
        self.steam.earned.books(&kept.read_at);
        let forgotten = self.story.loot.books.restore(&kept.read, &kept.read_at);
        if forgotten > 0 {
            log_info!(LOG, "{forgotten} books marked read before their times were kept are to be read again (the game counts those of the save it holds)");
        }
        self.story.hunt.too_strong = kept.too_strong.clone();
        self.story.hunt.fell_at = kept.fell_at.clone();
        self.story.hunt.fell_in = kept.fell_in.clone();
        self.combat.ledger = kept.spent.clone();
        self.branches.under = kept.branch.clone();
        self.branches.run.extend(kept.branches_run.iter().cloned());
        // (Blows struck just before the bot started are told to it as it starts: they are none to flee from.)
        self.state.forget_hurts();
    }

    /// A new playthrough begins: what the bot learnt of the one before is laid by, for that one to be gone on with, and is not
    /// true of this one.
    pub(super) fn begin_anew(&mut self) {
        log_info!(LOG, "a new playthrough is starting");
        self.new_game = false;
        (self.cheat, self.questing) = (self.cheat.begun(), self.questing.begun());
        self.steam.begin(self.questing.on);
        let before = self.campaign.id.take();
        if let Some(Err(e)) = self.state_dir.as_deref().map(|dir| crate::campaigns::change_memory(dir, before.as_deref(), None)) {
            log_warning!(LOG, "what was learnt of the playthrough before could not be laid by: {e}");
        }
        self.story = super::story::Story::default();
        self.combat = super::combat::Combat::default();
        self.saved_ledger = super::combat::budget::Ledger::default();
        self.saved_history.clear();
        self.saved_epochs = (0, Vec::new());
        self.save_floor = (0, 0);
        (self.aside, self.kept) = (Default::default(), Default::default());
        // (Which things were made in the campaign before, Gortash's gloves, are none of this one's.)
        self.state.made.clear();
        self.campaign.begun = Some(super::story::explore::areas::gate::now());
        self.falls = 0;
        self.bad_saves = 0;
    }

    /// Goes over to the campaign of `now`, where that is not the one the game continues: its newest save is loaded.
    pub(crate) fn play_campaign(&mut self, now: crate::campaigns::Now) {
        self.campaign = now;
        if let Some((quick, number)) = self.campaign.pick.as_ref().and_then(|pick| pick.save()) {
            self.load_numbered(quick, number);
        }
    }

    /// What to do in the Load list for the saves of the campaign to go over to to be laid out; None once they are.
    pub(super) fn find_campaign(&mut self, screen: &crate::bridge::ui::Screen) -> Option<super::menus::Act> {
        if !self.reload {
            self.campaign.pick = None;
        }
        match self.campaign.pick.as_mut()?.way(screen) {
            crate::campaigns::Way::There => None,
            crate::campaigns::Way::Act(act) => Some(act),
            crate::campaigns::Way::Lost => {
                log_warning!(LOG, "the campaign to go on with is not in the game's list: the bot goes on with the one played last");
                (self.campaign.pick, self.exact_save) = (None, None);
                None
            }
        }
    }

    /// Keeps what the bot learned across runs, when it changed.
    pub(super) fn remember(&mut self) {
        let (jumps_failed, jumps_refused) = self.travel.chart.failing_jumps();
        let Some((path, kept)) = &mut self.memory else { return };
        let now = Memory {
            campaign: self.campaign.id.clone(),
            begun: self.campaign.begun,
            chasms: self.travel.chasms.clone(),
            too_strong: self.story.hunt.too_strong.clone(),
            fell_at: self.story.hunt.fell_at.clone(),
            fell_in: self.story.hunt.fell_in.clone(),
            spent: self.combat.ledger.clone(),
            saved_spent: self.saved_ledger.clone(),
            earlier_spent: self.saved_history.clone(),
            saved_epochs: self.saved_epochs.clone(),
            save_floor: self.save_floor,
            skipped_saves: self.skipped_saves,
            saves_aside: self.aside.saves.clone(),
            camp_chest: self.pack.chest.clone(),
            company: self.kept.record(),
            given_up: self.story.given_up(),
            fruitless: self.story.fruitless_kept(),
            came_to: self.story.came_to_kept(),
            prey_left: self.story.hunt.left_for_good.clone(),
            rolls_lost: self.story.boost.fate.barred.clone(),
            rolls_borne: self.story.boost.fate.borne.clone(),
            hunted_at: self.story.hunt.taken_up_at,
            waypoints: self.story.waypoints.places.clone(),
            walls: self.travel.walls.clone(),
            explored: self.story.explore.seen.clone(),
            seen_radius: crate::play::story::explore::SEEN,
            read: self.story.loot.books.read.clone(),
            read_at: self.story.loot.books.read_at.clone(),
            finds: self.story.loot.finds.seen_to.clone(),
            failed: self.story.explore.failures(),
            unreached: self.story.explore.left_for_pass(),
            jumps_failed,
            jumps_refused,
            tired_climbs: self.travel.chart.tired_now(),
            shrines: self.story.explore.stood_by.clone(),
            chatted: self.story.talkers.chatted().clone(),
            areas: self.story.explore.visits.stood.clone(),
            saves_before: self.story.explore.visits.before.clone(),
            area_reloads: self.story.explore.visits.reloads.clone(),
            areas_let_go: self.story.explore.visits.let_go.clone(),
            areas_opened: self.story.explore.visits.opened.clone(),
            branch: self.branches.under.clone(),
            branches_run: self.branches.run.clone(),
            made: self.state.made.clone(),
            cheat: self.cheat.on,
            quests: self.questing.on,
            everywhere: self.questing.everywhere.0,
            earned: self.steam.earned.clone(),
        };
        if now != *kept {
            now.save(path);
            *kept = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_memory_survives_a_round_trip_and_a_missing_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = Memory::path(dir.path());
        assert_eq!(Memory::load(&path), Memory::default());
        let mut m = Memory { chasms: vec![[-45.7, 6.2, 505.3]], too_strong: ["S_Gnoll".to_string()].into(), ..Memory::default() };
        m.spent.spent.entry("ad9af97d-75da-406a-ae13-7071c563f604".into()).or_default().insert("SpellSlot1".into(), 2);
        m.save(&path);
        assert_eq!(Memory::load(&path), m);
        std::fs::write(&path, "{").unwrap();
        assert_eq!(Memory::load(&path), Memory::default());
    }

    #[test]
    fn an_unreadable_memory_is_the_last_one_read_whole_and_is_laid_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = Memory::path(dir.path());
        let m = Memory { too_strong: ["S_Gnoll".to_string()].into(), ..Memory::default() };
        assert!(m.save(&path));
        assert_eq!(Memory::open(&path), m);
        std::fs::write(&path, "{\"given_up\": []}").unwrap();
        assert_eq!(Memory::open(&path), m, "not nothing at all");
        assert!(path.with_extension("unreadable.json").exists());
    }
}
