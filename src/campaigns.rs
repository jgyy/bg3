//! The game's campaigns: one for each main character at each difficulty, and no more (the user's wish of 2026-12-16). There are
//! eight main characters (one of the player's own, the Dark Urge, the six origins) and four difficulties: at most eight campaigns
//! in each of Explorer, Balanced, Tactician and Honour.
//!
//! The game groups its saves in its Load list by the campaign they are of, and every New Game makes another. So a new playthrough
//! is only begun where its place is free; where a campaign stands there already, that one is gone on with, or put aside first when
//! asked to start over. Of two found in one place the one played last stays. Nothing is deleted: what is put aside goes into the
//! bot's state folder, out of the game's list, and can be put back by moving its folders back.
//!
//! What a save is of is told by the save itself: a package like the game's own, with its campaign's id in `meta.lsf` and its
//! difficulty and party in `SaveInfo.json`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::base::lenient;
use crate::bridge::ui::{Node, Screen};
use crate::logging::Logger;
use crate::map::objects::nodes;
use crate::map::pak::Pak;
use crate::play::memory::Memory;
use crate::play::menus::{save_number, Act};
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.campaigns");

/// How hard a campaign is, in the order the game offers them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, clap::ValueEnum)]
pub enum Difficulty {
    /// the story before the fights
    #[default]
    Explorer,
    /// the game as it is meant
    Balanced,
    /// the hardest with saves of one's own
    Tactician,
    /// the hardest, with one save only
    #[value(alias = "honor")]
    Honour,
}

impl Difficulty {
    /// All of them.
    pub(crate) const ALL: [Difficulty; 4] = [Difficulty::Explorer, Difficulty::Balanced, Difficulty::Tactician, Difficulty::Honour];

    /// Its name, as the game writes it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Difficulty::Explorer => "Explorer",
            Difficulty::Balanced => "Balanced",
            Difficulty::Tactician => "Tactician",
            Difficulty::Honour => "Honour",
        }
    }

    /// The difficulty a save's words for it stand for (`DifficultyEasy`, `RulesetLarian`): None for one of the player's own making.
    fn of(words: &[String]) -> Option<Difficulty> {
        let has = |word: &str| words.iter().any(|w| w.contains(word));
        match () {
            () if has("Honour") => Some(Difficulty::Honour),
            () if has("DifficultyHard") => Some(Difficulty::Tactician),
            () if has("DifficultyMedium") => Some(Difficulty::Balanced),
            () if has("DifficultyEasy") => Some(Difficulty::Explorer),
            () => None,
        }
    }
}

/// The main character of a campaign of the player's own character.
pub(crate) const CUSTOM: &str = "Custom";
/// The main characters that are no companion: the game's word for the origin, and the name of it.
const OWN: [(&str, &str); 2] = [("Generic", CUSTOM), ("DarkUrge", "The Dark Urge")];
/// The companions who can be the main character: the game's word for the origin, and the name of it.
const COMPANIONS: [(&str, &str); 6] = [("Astarion", "Astarion"), ("Gale", "Gale"), ("Karlach", "Karlach"), ("Laezel", "Lae'zel"), ("Shadowheart", "Shadowheart"), ("Wyll", "Wyll")];

/// What `SaveInfo.json` tells.
#[derive(Debug, Clone, Default, Deserialize)]
struct Told {
    /// the party with the host
    #[serde(default, rename = "Active Party", deserialize_with = "lenient::nested")]
    party: Party,
    /// the difficulty and the rules
    #[serde(default, rename = "Difficulty", deserialize_with = "lenient::any_list")]
    difficulty: Vec<serde_json::Value>,
}

/// The party a save tells of.
#[derive(Debug, Clone, Default, Deserialize)]
struct Party {
    /// who is in it
    #[serde(default, rename = "Characters", deserialize_with = "lenient::list")]
    characters: Vec<Member>,
}

/// One of the party a save tells of.
#[derive(Debug, Clone, Default, Deserialize)]
struct Member {
    /// the game's word for their origin
    #[serde(default, rename = "Origin", deserialize_with = "lenient::string")]
    origin: String,
}

/// The main character of a save whose party has these origins and whose leader is called `leader`: the one of the party who is
/// nobody's companion, else the companion the leader is named as.
fn lead(origins: &[&str], leader: &str) -> Option<&'static str> {
    let own = OWN.iter().find(|(word, _)| origins.contains(word));
    let plain = |s: &str| s.to_lowercase().replace('\'', "");
    own.or_else(|| COMPANIONS.iter().find(|(word, _)| plain(leader) == plain(word))).map(|(_, name)| *name)
}

/// One save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Save {
    /// when it was made (seconds since 1970)
    pub(crate) at: u64,
    /// its folder
    pub(crate) folder: PathBuf,
    /// whether it is a quicksave (else an autosave), and its number; None for one with a name of the player's
    pub(crate) number: Option<(bool, u64)>,
}

/// One campaign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Campaign {
    /// the game's id of it
    pub(crate) id: String,
    /// its place: the difficulty and the main character (None where either is of the player's own making: such a one is let be)
    pub(crate) place: Option<Place>,
    /// its saves, the newest first
    pub(crate) saves: Vec<Save>,
}

impl Campaign {
    /// What it is called in the log and in its folder aside.
    pub(crate) fn title(&self) -> String {
        match self.place {
            Some((difficulty, lead)) => format!("{} {lead}", difficulty.name()),
            None => "a campaign of rules of its own".into(),
        }
    }

    /// When it was last saved.
    fn last(&self) -> u64 {
        self.saves.first().map_or(0, |s| s.at)
    }
}

/// The kind and number of the save in the folder `name` (`Tav-61612671114__QuickSave_861`).
fn numbered(name: &str) -> Option<(bool, u64)> {
    let (kind, number) = name.rsplit_once("__")?.1.rsplit_once('_')?;
    let quick = match kind {
        "QuickSave" => true,
        "AutoSave" => false,
        _ => return None,
    };
    Some((quick, number.parse().ok()?))
}

/// A campaign's place: the difficulty and the main character.
type Place = (Difficulty, &'static str);

/// What the save in `folder` is of: its campaign's id, its place and when it was made.
fn read(folder: &Path) -> Option<(String, Option<Place>, u64)> {
    let file = std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "lsv"))?;
    let pak = Pak::open(&file).ok()?;
    let part = |name: &str| pak.find(name).and_then(|entry| pak.read(entry).ok());
    let meta = nodes(&part("meta.lsf")?, &["GameSessionID", "LeaderName", "SaveTime"]).ok()?;
    let meta = meta.iter().find(|n| n.value("GameSessionID").is_some())?;
    let told: Told = serde_json::from_slice(&part("SaveInfo.json")?).ok()?;
    let origins: Vec<&str> = told.party.characters.iter().map(|c| c.origin.as_str()).collect();
    let words: Vec<String> = told.difficulty.iter().filter_map(|w| w.as_str().map(str::to_string)).collect();
    let place = Difficulty::of(&words).zip(lead(&origins, &meta.text("LeaderName").unwrap_or_default()));
    let at = meta.value("SaveTime").and_then(|v| v.first_chunk::<8>()).map_or(0, |v| u64::from_le_bytes(*v));
    Some((meta.text("GameSessionID")?, place, at))
}

/// Whose saves are looked up: every campaign numbers its own from one on, and those of all of them lie in one folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Whose {
    /// anybody's (no campaign is known to be played, or a side branch goes through another's)
    #[default]
    Anybodys,
    /// those of the campaign of this id
    Of(String),
    /// nobody's: the campaign played has no save yet
    Nobodys,
}

impl Whose {
    /// Whether a save is one of these, `of` telling the campaign it is of.
    fn holds(&self, of: impl FnOnce() -> Option<String>) -> bool {
        match self {
            Whose::Anybodys => true,
            Whose::Nobodys => false,
            Whose::Of(id) => of().is_none_or(|of| of == *id),
        }
    }
}

/// Whose saves are looked up now.
static WHOSE: Mutex<Whose> = Mutex::new(Whose::Anybodys);
/// The campaign's id of each save folder read so far, by the folder's name (it never changes).
static IDS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

/// From now on the saves looked up are `whose`.
pub(crate) fn look_among(whose: Whose) {
    let mut now = WHOSE.lock().unwrap_or_else(PoisonError::into_inner);
    if *now != whose {
        *now = whose;
    }
}

/// The id of the campaign the save in `folder` is of (None where it cannot be read: one still being written).
pub(crate) fn id_of(folder: &Path) -> Option<String> {
    let name = folder.file_name()?.to_string_lossy().into_owned();
    if let Some(id) = IDS.lock().unwrap_or_else(PoisonError::into_inner).get(&name) {
        return Some(id.clone());
    }
    let id = read(folder)?.0;
    IDS.lock().unwrap_or_else(PoisonError::into_inner).insert(name, id.clone());
    Some(id)
}

/// Whether the save in `folder` is one of those looked up now. (By its number alone the new campaign's quicksave 99 was Wyll's, kept from his first act: found as
/// the Dark Urge's run began, 2026-12-23. One that cannot be read is taken for the campaign's own, as every save was before.)
pub(crate) fn ours(folder: &Path) -> bool {
    let whose = WHOSE.lock().unwrap_or_else(PoisonError::into_inner).clone();
    whose.holds(|| id_of(folder))
}

/// The game's folder of saves.
pub(crate) fn saves_dir() -> PathBuf {
    crate::base::game_home().join("PlayerProfiles/Public/Savegames/Story")
}

/// The campaigns whose saves are in `dir`, the one played last first (as the game lists them). A save that cannot be read is
/// passed over.
pub(crate) fn all(dir: &Path) -> Vec<Campaign> {
    let Ok(folders) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut found: BTreeMap<String, Campaign> = BTreeMap::new();
    for folder in folders.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        let Some((id, place, at)) = read(&folder) else { continue };
        let number = folder.file_name().and_then(|n| n.to_str()).and_then(numbered);
        let campaign = found.entry(id.clone()).or_insert_with(|| Campaign { id, place, saves: Vec::new() });
        campaign.saves.push(Save { at, folder, number });
    }
    let mut all: Vec<Campaign> = found.into_values().collect();
    for campaign in &mut all {
        campaign.saves.sort_by_key(|s| std::cmp::Reverse(s.at));
    }
    all.sort_by_key(|c| std::cmp::Reverse(c.last()));
    all
}

/// Those of `campaigns` (the one played last first) whose place another, played later, has already.
fn spare(campaigns: &[Campaign]) -> Vec<&Campaign> {
    let mut taken = std::collections::BTreeSet::new();
    campaigns.iter().filter(|c| c.place.is_some_and(|place| !taken.insert(place))).collect()
}

/// Moves the saves of `campaign` out of the game's list, into a folder of its own in `state_dir`: that folder.
pub(crate) fn put_aside(campaign: &Campaign, state_dir: &Path) -> std::io::Result<PathBuf> {
    let short = campaign.id.split('-').next().unwrap_or_default();
    let into = state_dir.join("saves-aside").join("campaigns").join(format!("{} {short}", campaign.title()));
    std::fs::create_dir_all(&into)?;
    for save in &campaign.saves {
        let Some(name) = save.folder.file_name() else { continue };
        move_folder(&save.folder, &into.join(name))?;
    }
    Ok(into)
}

/// Moves a save's folder: renamed, or where the two lie on different disks copied, and removed once the copy is whole.
fn move_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    std::fs::create_dir_all(to)?;
    let files: Vec<PathBuf> = std::fs::read_dir(from)?.map(|e| e.map(|e| e.path())).collect::<Result<_, _>>()?;
    for file in &files {
        let Some(name) = file.file_name() else { continue };
        if std::fs::copy(file, to.join(name))? != file.metadata()?.len() {
            return Err(std::io::Error::other(format!("{} was not copied whole", file.display())));
        }
    }
    std::fs::remove_dir_all(from)
}

/// Leaves one campaign in each place of the game's list: of two the one played last, the other put aside. Those that are left, the
/// one played last first.
pub(crate) fn tidy(dir: &Path, state_dir: &Path) -> Vec<Campaign> {
    let mut campaigns = all(dir);
    let spares: Vec<String> = spare(&campaigns).iter().map(|c| c.id.clone()).collect();
    for campaign in campaigns.iter().filter(|c| spares.contains(&c.id)) {
        match put_aside(campaign, state_dir) {
            Ok(into) => {
                log_info!(LOG, "a second campaign of {} ({} saves) is put aside, in {}: one is kept for each main character at each difficulty", campaign.title(), campaign.saves.len(), into.display())
            }
            Err(e) => log_warning!(LOG, "the second campaign of {} could not be put aside: {e}", campaign.title()),
        }
    }
    campaigns.retain(|c| !spares.contains(&c.id));
    campaigns
}

/// How long the reading of the saves is waited for as the bot starts (the game's folder lies in Documents on macOS, and the system
/// may be asking the user whether the bot may read it).
const READ_WAIT: Duration = Duration::from_secs(20);

/// [`tidy`], on a thread of its own and waited for a while only: None when it takes longer (it goes on by itself).
fn tidied(state_dir: &Path) -> Option<Vec<Campaign>> {
    let (tell, told) = std::sync::mpsc::channel();
    let state_dir = state_dir.to_path_buf();
    std::thread::spawn(move || {
        let _ = tell.send(tidy(&saves_dir(), &state_dir));
    });
    told.recv_timeout(READ_WAIT).ok()
}

/// The campaign the bot plays, how hard a new one is to be, and the way to one it is to go over to.
#[derive(Debug, Default)]
pub(crate) struct Now {
    /// the id of the one played (None for one begun since the bot was started: its first save will tell)
    pub(crate) id: Option<String>,
    /// how hard a new one is to be
    pub(crate) difficulty: Difficulty,
    /// the one to go over to, until it is loaded
    pub(crate) pick: Option<Pick>,
    /// when the one played began (seconds of the calendar), where the bot began it and its first save has not told its id yet
    pub(crate) begun: Option<u64>,
    /// when its first save was last looked for
    looked: Option<std::time::Instant>,
}

/// How often the first save of a campaign begun is looked for.
const FIRST_SAVE_LOOK: Duration = Duration::from_secs(5);

/// How long after a campaign was begun the main menu may still be on screen for it.
const BEGINS: u64 = 60;

impl Now {
    /// Whether the one played was begun a while ago and has no save: seen from the main menu, nothing is left of it.
    pub(crate) fn lost_unsaved(&self) -> bool {
        self.id.is_none() && self.begun.is_some_and(|at| crate::play::story::explore::areas::gate::now().saturating_sub(at) > BEGINS)
    }

    /// Has the saves looked up be those of the campaign played, or anybody's while a side `branch` is under way. A campaign the bot has begun is known by its first save.
    pub(crate) fn told(&mut self, branch: bool) {
        if let Some(begun) = self.begun.filter(|_| self.id.is_none() && self.looked.is_none_or(|t| t.elapsed() >= FIRST_SAVE_LOOK)) {
            self.looked = Some(std::time::Instant::now());
            self.id = first_since(&saves_dir(), begun);
            if let Some(id) = &self.id {
                log_info!(LOG, "the new playthrough has its first save: its campaign is {id}");
                self.begun = None;
            }
        }
        look_among(match &self.id {
            _ if branch => Whose::Anybodys,
            Some(id) => Whose::Of(id.clone()),
            None if self.begun.is_some() => Whose::Nobodys,
            None => Whose::Anybodys,
        });
    }
}

/// The id of the campaign the newest save in `dir` made since `begun` is of.
fn first_since(dir: &Path, begun: u64) -> Option<String> {
    let made = |p: &Path| p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
    let folders = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir());
    let (_, newest) = folders.filter_map(|p| Some((made(&p).filter(|at| *at >= begun)?, p))).max()?;
    id_of(&newest)
}

/// The file by which the command line asks the bot to go on with a campaign: its id.
fn wish_file(state_dir: &Path) -> PathBuf {
    state_dir.join("campaign")
}

/// Whether the campaign begun at `begun` has no save yet, `newest` being the one of the game's list played last.
fn unsaved(newest: Option<&Campaign>, begun: u64) -> bool {
    newest.is_none_or(|n| n.last() < begun)
}

/// Asks the bot that runs next in `state_dir` to go on with the campaign `id`.
pub(crate) fn ask(state_dir: &Path, id: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(state_dir)?;
    std::fs::write(wish_file(state_dir), id)
}

/// Before the bot plays: one campaign is left in each place of the game's list, and what the bot remembers is made that of the
/// campaign it goes on with: the one asked for, else the one played last, which the game's main menu continues. (With a new one
/// asked for (`new_game`), what it remembers stays until that one begins.)
pub(crate) fn settle(state_dir: &Path, new_game: bool, difficulty: Difficulty) -> Now {
    let memory = Memory::load(&Memory::path(state_dir));
    let kept = memory.campaign;
    // (A side branch may be another campaign's: what is known of it and of the way back to the run is in the memory at hand, and nothing in the
    // game's list is put aside meanwhile.)
    if let Some(under) = memory.branch.filter(|_| !new_game) {
        log_info!(LOG, "the side branch \"{}\" is under way: the bot goes on with it", under.name);
        return Now { id: kept, difficulty, ..Now::default() };
    }
    let wish = std::fs::read_to_string(wish_file(state_dir)).ok();
    let _ = std::fs::remove_file(wish_file(state_dir));
    let Some(campaigns) = tidied(state_dir) else {
        log_warning!(LOG, "the saves took more than {} s to read: the bot goes on with the one the game continues", READ_WAIT.as_secs());
        return Now { id: kept, difficulty, begun: memory.begun, ..Now::default() };
    };
    let newest = campaigns.first();
    // (One begun a moment ago has no save yet: the newest is the one before's, and its memory was all but taken up for the Dark Urge's on the creation screen, 2026-12-23.)
    if let Some(begun) = memory.begun.filter(|begun| !new_game && wish.is_none() && kept.is_none() && unsaved(newest, *begun)) {
        log_info!(LOG, "the playthrough begun has no save yet: it is gone on with");
        return Now { id: None, difficulty, begun: Some(begun), ..Now::default() };
    }
    let wanted = wish.and_then(|id| campaigns.iter().find(|c| c.id == id.trim())).or(newest).filter(|_| !new_game);
    let Some(wanted) = wanted else { return Now { id: kept, difficulty, ..Now::default() } };
    log_info!(LOG, "the campaign played is {} ({} saves), of {} in the game's list", wanted.title(), wanted.saves.len(), campaigns.len());
    // (What is remembered of no campaign by name is that of the one at hand, unless what was known of that one is laid by.)
    if kept.as_ref() != Some(&wanted.id) && (kept.is_some() || laid_by(state_dir, &wanted.id).exists()) {
        match change_memory(state_dir, kept.as_deref(), Some(&wanted.id)) {
            Ok(()) => log_info!(LOG, "what the bot remembers of another campaign is laid by, and what it knew of this one taken up"),
            Err(e) => log_warning!(LOG, "what the bot remembers of another campaign could not be laid by: {e}"),
        }
    }
    let pick = newest.filter(|n| n.id != wanted.id).and_then(|_| Pick::of(wanted));
    // (Its own difficulty, whatever was wished for last: how careful the party is hangs on it, see `crate::rules`.)
    let difficulty = wanted.place.map_or(difficulty, |(own, _)| own);
    Now { id: Some(wanted.id.clone()), difficulty, pick, ..Now::default() }
}

/// The way to a campaign in the game's Load list, which lists them by when they were played last, the first with its saves laid out
/// under it and the others closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pick {
    /// the campaign's newest saves, by which its list is known
    newest: Vec<(bool, u64)>,
    /// the place in the list of the one to look at next
    at: usize,
    /// how many were looked at
    looked: usize,
}

/// What to do for a campaign in the Load list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Way {
    /// its saves are laid out (or the list is not on screen)
    There,
    /// this, on the way there
    Act(Act),
    /// it is not in the list
    Lost,
}

impl Pick {
    /// How many of its newest saves a campaign is known by (two campaigns may each have a save of the same number).
    const KNOWN_BY: usize = 3;
    /// How many campaigns are looked at before the one wanted is taken not to be there.
    const LOOKS: usize = 2 * Difficulty::ALL.len() * (OWN.len() + COMPANIONS.len());

    /// The way to `campaign`.
    fn of(campaign: &Campaign) -> Option<Pick> {
        let newest: Vec<_> = campaign.saves.iter().filter_map(|s| s.number).take(Self::KNOWN_BY).collect();
        (!newest.is_empty()).then_some(Pick { newest, at: 0, looked: 0 })
    }

    /// The way to the campaign that holds `save`, whichever it is.
    pub(crate) fn to(save: (bool, u64)) -> Pick {
        Pick { newest: vec![save], at: 0, looked: 0 }
    }

    /// The save to load of it.
    pub(crate) fn save(&self) -> Option<(bool, u64)> {
        self.newest.first().copied()
    }

    /// The next thing to do for it on `screen`.
    pub(crate) fn way(&mut self, screen: &Screen) -> Way {
        let Some(holder) = screen.widget("LoadGame").and_then(|w| w.named("PlaythroughHolder")) else { return Way::There };
        let shown: Vec<&Node> = holder.walk().into_iter().filter(|n| n.name == "Playthrough").collect();
        let press = |nth: usize, why| match shown.get(nth).and_then(|n| n.named("ExpanderButton")) {
            Some(b) => Way::Act(Act::Click { id: b.id, why }),
            None => Way::Act(Act::Wait { why: "the campaigns are listed" }),
        };
        let open = shown.iter().enumerate().find_map(|(nth, n)| Some((nth, n.named("PlaythroughSavegames")?)));
        if let Some((nth, list)) = open {
            let saves: Vec<_> = list.texts().into_iter().filter_map(save_number).collect();
            if self.newest.iter().all(|s| saves.contains(s)) {
                return Way::There;
            }
            self.at = nth + 1;
            self.looked += 1;
            return press(nth, "closing the saves of another campaign");
        }
        if self.looked > Self::LOOKS {
            return Way::Lost;
        }
        press(if self.at < shown.len() { self.at } else { 0 }, "opening the saves of the campaign to go on with")
    }
}

/// Where what the bot remembers of the campaign `id` is kept while another is played.
fn laid_by(state_dir: &Path, id: &str) -> PathBuf {
    state_dir.join("campaigns").join(format!("{id}.json"))
}

/// Lays by what the bot remembers of the campaign played until now (`from`), and takes up what it kept of `to`: nothing, where that
/// is a new one or one it never played.
pub(crate) fn change_memory(state_dir: &Path, from: Option<&str>, to: Option<&str>) -> std::io::Result<()> {
    let memory = Memory::path(state_dir);
    if from.is_some() && from == to {
        return Ok(());
    }
    if memory.exists() {
        let into = laid_by(state_dir, from.unwrap_or("unknown"));
        std::fs::create_dir_all(state_dir.join("campaigns"))?;
        std::fs::rename(&memory, &into)?;
    }
    match to.map(|id| laid_by(state_dir, id)).filter(|path| path.exists()) {
        Some(path) => std::fs::rename(path, &memory),
        None => Ok(()),
    }
}

/// The campaigns of the game's list, told place by place.
pub(crate) fn overview(campaigns: &[Campaign]) -> String {
    let mut lines = Vec::new();
    for difficulty in Difficulty::ALL {
        let of: Vec<&Campaign> = campaigns.iter().filter(|c| c.place.is_some_and(|(d, _)| d == difficulty)).collect();
        let leads: std::collections::BTreeSet<_> = of.iter().filter_map(|c| c.place).map(|(_, lead)| lead).collect();
        lines.push(format!("{}: {} of 8", difficulty.name(), leads.len()));
        lines.extend(of.iter().map(|c| format!("  {} ({} saves, {})", c.place.map_or("", |(_, lead)| lead), c.saves.len(), c.id)));
    }
    let own: Vec<&Campaign> = campaigns.iter().filter(|c| c.place.is_none()).collect();
    if !own.is_empty() {
        lines.push(format!("With rules of their own (let be): {}", own.len()));
    }
    lines.join("\n")
}

/// What becomes of a wish for a new playthrough.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Start {
    /// its place is free: it begins
    New,
    /// a campaign stands there already: that one is gone on with
    GoOn(Campaign),
    /// the campaign that stands there is put aside, and a new one begins
    Over(Campaign),
}

/// What becomes of the wish for a new playthrough of `lead` at `difficulty`, `over` telling whether one that is there is to be
/// started over.
pub(crate) fn start(campaigns: Vec<Campaign>, difficulty: Difficulty, lead: &str, over: bool) -> Start {
    match campaigns.into_iter().find(|c| c.place.is_some_and(|(d, l)| d == difficulty && l == lead)) {
        None => Start::New,
        Some(campaign) if over => Start::Over(campaign),
        Some(campaign) => Start::GoOn(campaign),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A campaign with one save made `at`.
    fn campaign(id: &str, difficulty: Difficulty, lead: &'static str, at: u64) -> Campaign {
        Campaign { id: id.into(), place: Some((difficulty, lead)), saves: vec![Save { at, folder: PathBuf::from(id), number: Some((true, at)) }] }
    }

    #[test]
    fn a_place_holds_one_campaign_the_one_played_last() {
        let all = [
            campaign("now", Difficulty::Explorer, CUSTOM, 9),
            campaign("gale", Difficulty::Explorer, "Gale", 8),
            campaign("harder", Difficulty::Tactician, CUSTOM, 7),
            campaign("old", Difficulty::Explorer, CUSTOM, 6),
            Campaign { place: None, ..campaign("own rules", Difficulty::Explorer, CUSTOM, 5) },
        ];
        assert_eq!(spare(&all).iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["old"]);
    }

    #[test]
    fn a_new_playthrough_takes_a_free_place_only() {
        let there = || vec![campaign("now", Difficulty::Explorer, CUSTOM, 9)];
        assert_eq!(start(there(), Difficulty::Balanced, CUSTOM, false), Start::New, "another difficulty");
        assert_eq!(start(there(), Difficulty::Explorer, "Wyll", false), Start::New, "another main character");
        assert_eq!(start(there(), Difficulty::Explorer, CUSTOM, false), Start::GoOn(there().remove(0)));
        assert_eq!(start(there(), Difficulty::Explorer, CUSTOM, true), Start::Over(there().remove(0)));
    }

    #[test]
    fn a_campaign_begun_is_not_taken_for_the_one_before_it() {
        let wyll = campaign("wyll", Difficulty::Explorer, "Wyll", 100);
        assert!(unsaved(Some(&wyll), 101) && unsaved(None, 101), "the newest save is the campaign's before");
        assert!(!unsaved(Some(&campaign("urge", Difficulty::Explorer, "The Dark Urge", 130)), 101), "its first save tells it");
        let long_ago = crate::play::story::explore::areas::gate::now() - 2 * BEGINS;
        assert!(Now { begun: Some(long_ago), ..Now::default() }.lost_unsaved());
        assert!(!Now { begun: Some(long_ago), id: Some("urge".into()), ..Now::default() }.lost_unsaved(), "it has a save to be continued by");
        assert!(!Now { begun: Some(long_ago + 2 * BEGINS), ..Now::default() }.lost_unsaved(), "it is only just begun");
        assert!(!Now::default().lost_unsaved());
    }

    #[test]
    fn a_save_is_looked_up_among_those_of_the_campaign_played() {
        let of = |id: &'static str| move || Some(id.to_string());
        assert!(Whose::Of("urge".into()).holds(of("urge")) && !Whose::Of("urge".into()).holds(of("wyll")), "both have a quicksave 99");
        assert!(Whose::Of("urge".into()).holds(|| None), "one still being written is its own");
        assert!(!Whose::Nobodys.holds(of("wyll")), "a campaign with no save yet has none to load");
        assert!(Whose::Anybodys.holds(of("wyll")));
    }

    #[test]
    fn a_save_s_words_tell_its_place() {
        let words = |w: &[&str]| w.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        assert_eq!(Difficulty::of(&words(&["DifficultyEasy", "RulesetLarian"])), Some(Difficulty::Explorer), "as the saves of 2026-12-16 tell it");
        assert_eq!(Difficulty::of(&words(&["DifficultyMedium", "RulesetLarian"])), Some(Difficulty::Balanced));
        assert_eq!(Difficulty::of(&words(&["DifficultyHard", "RulesetLarian"])), Some(Difficulty::Tactician));
        assert_eq!(Difficulty::of(&words(&["DifficultyHard", "RulesetHonour"])), Some(Difficulty::Honour));
        assert_eq!(Difficulty::of(&[]), None);
        assert_eq!(lead(&["Generic", "Shadowheart", "Laezel", "Gale"], "Tav"), Some(CUSTOM));
        assert_eq!(lead(&["Generic", "Gale"], "Gale"), Some(CUSTOM), "one of the player's own by a companion's name");
        assert_eq!(lead(&["Shadowheart", "Gale"], "Gale"), Some("Gale"));
        assert_eq!(lead(&["Laezel"], "Lae'zel"), Some("Lae'zel"));
        assert_eq!(lead(&["DarkUrge", "Wyll"], "Anybody"), Some("The Dark Urge"));
        let told: Told = serde_json::from_str(
            r#"{"Active Party": {"Characters": [{"Origin": "Generic", "Level": 12}, {"Origin": "Gale"}]}, "Difficulty": ["DifficultyEasy", "RulesetLarian"], "Save Name": "QuickSave_861"}"#,
        )
        .unwrap();
        assert_eq!((told.party.characters.len(), told.party.characters[0].origin.as_str(), told.difficulty.len()), (2, "Generic", 2));
        assert_eq!(numbered("Tav-61612671114__QuickSave_861"), Some((true, 861)));
        assert_eq!(numbered("Tav-61612671114__before the brain"), None);
    }

    #[test]
    fn the_way_to_a_campaign_leads_through_the_closed_ones() {
        let button = |id: u64| serde_json::json!({"id": id, "type": "ls.LSToggleButton", "name": "ExpanderButton", "enabled": true});
        let saves = |numbers: &[u64]| {
            let names: Vec<_> = numbers.iter().map(|n| serde_json::json!({"id": n, "type": "TextBlock", "text": format!("Quicksave {n} - Lower City")})).collect();
            serde_json::json!({"id": 99, "type": "ListBox", "name": "PlaythroughSavegames", "children": names})
        };
        let list = |campaigns: Vec<serde_json::Value>| {
            let shown: Vec<_> = campaigns.into_iter().map(|c| serde_json::json!({"id": 1, "type": "Expander", "name": "Playthrough", "children": c})).collect();
            crate::play::menus::tests::screen("LoadGame", serde_json::json!([{"id": 2, "type": "ListBox", "name": "PlaythroughHolder", "children": shown}]))
        };
        let mut pick = Pick { newest: vec![(true, 301), (true, 300)], at: 0, looked: 0 };
        assert_eq!(pick.save(), Some((true, 301)));
        let first = list(vec![serde_json::json!([button(10), saves(&[862, 301])])]);
        assert_eq!(pick.way(&first), Way::Act(Act::Click { id: 10, why: "closing the saves of another campaign" }), "one save of the same number does not make it the one");
        let closed = list(vec![serde_json::json!([button(10)]), serde_json::json!([button(11)])]);
        assert_eq!(pick.way(&closed), Way::Act(Act::Click { id: 11, why: "opening the saves of the campaign to go on with" }));
        assert_eq!(pick.way(&list(vec![serde_json::json!([button(10)]), serde_json::json!([button(11), saves(&[301, 300, 299])])])), Way::There);
        pick.looked = Pick::LOOKS + 1;
        assert_eq!(pick.way(&closed), Way::Lost);
    }

    #[test]
    fn what_is_put_aside_is_moved_whole_and_the_memory_goes_with_its_campaign() {
        let dir = tempfile::tempdir().unwrap();
        let (game, state) = (dir.path().join("game"), dir.path().join("state"));
        std::fs::create_dir_all(game.join("Tav-1__QuickSave_1")).unwrap();
        std::fs::write(game.join("Tav-1__QuickSave_1/QuickSave_1.lsv"), "a save").unwrap();
        let mut old = campaign("0123-45", Difficulty::Explorer, CUSTOM, 1);
        old.saves[0].folder = game.join("Tav-1__QuickSave_1");
        let into = put_aside(&old, &state).unwrap();
        assert_eq!(std::fs::read_to_string(into.join("Tav-1__QuickSave_1/QuickSave_1.lsv")).unwrap(), "a save");
        assert!(!old.saves[0].folder.exists(), "out of the game's list");

        let memory = Memory::path(&state);
        std::fs::write(&memory, "of the first").unwrap();
        change_memory(&state, Some("first"), Some("first")).unwrap();
        assert!(memory.exists(), "the same one: let be");
        change_memory(&state, Some("first"), None).unwrap();
        assert!(!memory.exists(), "a new campaign begins with nothing remembered");
        std::fs::write(&memory, "of the second").unwrap();
        change_memory(&state, Some("second"), Some("first")).unwrap();
        assert_eq!(std::fs::read_to_string(&memory).unwrap(), "of the first");
        change_memory(&state, Some("first"), Some("second")).unwrap();
        assert_eq!(std::fs::read_to_string(&memory).unwrap(), "of the second");
    }
}
