//! Hunting for experience: the party seeks out the enemies it can beat, nearest first, until it reaches a level.
//!
//! Act 2 is meant for a party of level 5; the walkthrough's main line alone leaves it far below. So, before leaving a
//! region, the party hunts: the characters around the host (`IterateCharactersAround`, a wide circle) that the host
//! sees as enemies, alive, a few levels above the host at most, and in a group (those within a few metres of each
//! other) the party can be expected to beat (`beatable`: how many rounds the party needs to strike the group down,
//! and how much the group strikes back meanwhile, against the life the party has). Enemies in dens below ground (the
//! Underdark, the Zhentarim's hideout ...) are left alone: no walk leads there, and stronger ones wait there. The
//! party walks to the nearest and attacks it; the fight is the combat's. A group the party fell to is remembered as
//! too strong (across loads) and not sought again, and prey the map shows no way to, or the walk finds none to, is
//! left at once (down a well, behind a locked door). With no such prey left, the hunt is over.

pub(crate) mod aside;
mod reach;

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

pub(crate) use self::reach::empty;
use self::reach::{by_the_map, by_walk, journey, on_stage, petrified, shoot, stone, Journey};
use super::travel;
use super::walkthrough::Ground;
use super::walkthrough::{at_peace, BY_MAP, DEPTHS_HUNT};
use crate::bridge::osi::{flat_distance, guid, Pos, Sighting};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::{Player, Step};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.hunt");

/// How far around the host enemies are looked for (a region of Act 1 is about this wide).
const SURVEY_RADIUS: f64 = 1500.0;
/// How far a walk sets the party down at once for it to be taken as carried off by the game's own walk, in metres.
const CARRIED: f64 = 50.0;
/// Within how long of the hunt's last step a jump counts as the walk's (a loading screen takes some seconds).
const CARRIED_WITHIN: Duration = Duration::from_secs(45);
/// How many times one prey is set out after at the most (a far one is set out after afresh after each detour, the
/// morgue's zombies three times and more: a fight with it ends the count, it falls).
const CHOSEN_MOST: u32 = 8;
/// How long the party may fail to get nearer its prey before the prey is taken as out of reach.
const NO_NEARER: Duration = Duration::from_secs(90);
/// How far the host may have moved since the enemies around were looked at before they are looked at again.
const SURVEY_MOVED: f64 = 150.0;
/// How often the enemies around are looked at again.
const SURVEY_EVERY: Duration = Duration::from_secs(120);
/// How close enemies are to count as one group (an encounter's members stand within about this of each other).
const GROUP: f64 = 20.0;
/// How far above or below each other enemies may stand and still be one group (a floor above is another room).
const GROUP_HEIGHT: f64 = 4.5;
/// How near the prey the host attacks it (from farther, it walks on).
const STRIKE: f64 = 14.0;
/// How far from its prey the map's way may end: farther, no walk leads to the prey (from the way's end the prey is
/// still to be struck or shot at: the party once walked to and fro for minutes before a fisherman the way ended
/// twenty metres short of).
const WALK_SHORT: f64 = 12.0;
/// How many times the straight distance to prey a walk to it may be (else it is left).
const DETOUR_TIMES: f64 = 3.0;
/// How many metres more than that a walk to prey may be.
const DETOUR_ADD: f64 = 120.0;
/// How many enemies are looked up on the map in one step (one search of the level's ground answers for them all, bar a way
/// past the first that leads there).
const LOOKUPS: usize = 16;
/// What a party member strikes for in a round, for each of its levels (a party of four of level 3 was seen to strike
/// for some 33 hit points a round: a barbarian's two blows, a fighter's one, a guiding bolt and a fire bolt, at the
/// rate they land).
const STRIKES: f64 = 2.75;
/// The least one enemy costs the party to strike down, in hit points (a blow that fells a weak one is spent whole).
const LEAST_BLOW: f64 = 7.0;
/// What an enemy strikes for in a round, at the rate its blows land: so much, so much more for each of its levels,
/// and so much for each of its hit points (the big ones hit hardest, whatever their level says).
const STRIKES_BACK: (f64, f64, f64) = (1.8, 1.0, 0.05);
/// The share of a group's blows that land before it is struck down (the weakest fall first: its numbers thin fast).
const STANDING: f64 = 0.55;
/// The share of its hit points the party may be expected to lose in a fight it takes on (the dice may go against it,
/// and some enemies do more than strike: a ghoul's claws paralyse).
const AT_STAKE: f64 = 0.6;
/// How much more of its hit points a party with no safer prey left puts at stake before it gives the hunt up (a
/// fight it may lose is taken back by a save; a party that goes on too weak loses every fight after).
const BOLD: f64 = 1.5;
/// How much more a party puts at stake while a gate holds it short of its level, nothing safer or harder-but-fair left: the experience is
/// all that lies between it and the next act's gate (the party at the Mountain Pass, 2026-12-19, 175 experience short of the sixth level,
/// found "no prey" and roamed the wild country instead: "character is still roaming around not levelling up").
const BOLD_SHORT: f64 = 2.1;
/// How near its prey, by the way walked, the host waits for the party members behind it. (By the crow's flight it stopped for them with 83 m of corridors to go.)
const GATHER: f64 = 30.0;
/// How many waypoints of the region the hunt travels to, looking for a walk to its prey, before it finds some.
const TRAVELS: u32 = 5;
/// How long a walk to prey is no detour, however near it stands as the crow flies, in metres.
const NO_DETOUR: f64 = 400.0;
/// How many times the host casts at a prey no walk leads to before the prey is left.
const SHOTS: u32 = 3;
/// How many prey in a row no walk leads to before the hunt is given up (a town of shadows out of reach, one after another).
const UNREACHABLE_GIVE_UP: u32 = 6;
/// How many times the walk to a prey may find no way on before the prey is left.
const NO_WAY: u32 = 3;
/// How many levels above the host an enemy may be (higher, its blows fell a party member each).
const LEVELS_ABOVE: i64 = 3;
/// How many levels below the host a whole group is to be worth no walk (a level 1 gremishka has a hundredth of what level 5 takes, and took minutes).
const LEVELS_BELOW: i64 = 3;
/// The level from which an enemy is worth a walk however far above it the party stands (40 experience and more a head by the game's table: a party of
/// level 7 back in the first act's lands passed by every group of level 4 as beneath it).
const ALWAYS_WORTH: i64 = 4;
/// How many rounds of a land leave a Dark Urge's party short of a gate's level before it hunts what is far beneath it.
const ROUNDS_BEFORE_SCRAPS: u32 = 4;
/// Cantrips that strike from afar, best first (the warlock's blast too: without it Wyll stood before goblins on a ledge no walk led up to, 2026-12-18).
const RANGED: [&str; 4] = crate::play::story::RANGED_CANTRIPS;
/// How near its prey the host strikes at it from afar where no walk leads on, in metres (the cantrips reach eighteen).
const SHOT_REACH: f64 = 17.0;
/// How long the first blow at one who stands at peace is given to be struck before the next is ordered.
const FIRST_BLOW: Duration = Duration::from_secs(4);
/// Names of enemies never hunted: in dens no walk leads to and full of stronger ones (the Underdark, the Zhentarim's
/// hideout, the spiders' depths under the blighted village), or people of the story whose deaths change it (the
/// goblin camp, whose every goblin would rise at the first blow, the cast that travels the whole story: githyanki
/// patrols, Raphael ...), or, in the shadow-cursed lands, those of the town under the curse's blight, of Moonrise
/// Towers (the story's to fight, in its time), of the temple under the town and of the colony under the towers.
/// (Whoever else the host sees as an enemy is one: the grove's druids are, once they have turned on the party.)
/// And Gortash's people in Wyrm's Rock: his bodyguards up by his office are enemies from the day he is crowned, and the first
/// blow there brings him, his turrets and the Steel Watch on a party of level 9, which makes a pact with him later.
const OUT_OF_REACH: [&str; 14] = [
    // (Those who may yet be of the company: the Stone Lord is an enemy until he is knocked out.)
    "S_Player_",
    "S_UND_",
    "S_PLA_ZhentDungeon_",
    "S_FOR_Bottomless_",
    "S_GLO_",
    "S_GOB_",
    "S_TWN_",
    "S_MOO_",
    "S_SHA_",
    "S_COL_",
    "S_WYR_KillDirectorGortash_",
    "S_WYR_WyrmRock_",
    "S_WYR_Roof_",
    "S_WYR_AudienceHall_",
];

/// Those of the places out of reach that are prey all the same: the temple's own dead, who stand in its halls and
/// have no part in its story (the justiciars of the Gauntlet of Shar's library and of its first hall), and the cloaker
/// that hangs alone in it (passed by, with the party 570 experience short of what Moonrise asks for: 2026-12-15), and the
/// goblin camp, once the party is beyond what its story could change (it came back to the wilderness from the
/// lands beyond for the experience it passed by: the hunt weighs the camp's groups as it does any), and the
/// cursed town's shadows, which the pixie's ward lets the party walk among (the town's masters are weighed as too
/// strong, or remembered so), and the colony's necromancy room, its raised dead no part of Ketheric's last stand (the
/// party, down in the colony with no way back up before him, grows on them first).
const IN_REACH: [&str; 6] = ["S_SHA_SilentLibrary_", "S_SHA_TadpoledSkeletons_", "S_SHA_Cloaker_", "S_GOB_", "S_TWN_", "S_COL_NecromancerRoom_"];
/// Prey no walk, jump or shot of the party's comes to, never set out after: the five asleep on the roof of the goblins' temple, which only the smallest reach, by the goblins' own holes. (Gone to
/// again by each hunt after the other, four journeys and seven minutes of walking within twenty: "still a lot of walking back and forth fix it", the user, 2026-12-25.)
const NEVER_COME_TO: [&str; 2] = ["S_GOB_Festivities_GoblinSleeper_", "S_GOB_Festivities_BugbearSleeper_"];
/// How many of the enemies seen alive are named where no prey is left (who they are tells why none was fair).
const TALLIED: usize = 10;
/// The enemies fought to the last whatever their level: the goblins' camp (every goblin of it, the sleepers too, is experience the party's first act owes it, and none of them is
/// ever an ally: the leaders' deaths end their story).
const WIPED_OUT: [&str; 1] = ["S_GOB_"];
/// Whether `name` is fought to the last whatever its level: the goblins' camp, those hunted though they stand at peace (see `walkthrough::at_peace`) and the
/// spiders under the Blighted Village.
fn to_the_last(name: &str) -> bool {
    WIPED_OUT.iter().any(|p| name.starts_with(p)) || at_peace(name) || name.starts_with("S_FOR_Bottomless_")
}
/// The dens among the places out of reach: prey for the hunt the walkthrough sends among them ([`Ground::Dens`]), which
/// weighs each group as any other (the party fell to none it was not expected to beat, and what it falls to is remembered).
const DENS: [&str; 3] = ["S_UND_", "S_PLA_ZhentDungeon_", "S_FOR_Bottomless_"];
/// The lairs among the places out of reach: the towers of Moonrise and the colony under the towers. Their enemies are prey for the
/// hunt the walkthrough sends among them once their story is told ([`Ground::Lair`]), within its reach of one spot of them, and
/// weighed as any other group (what the party falls to there is remembered, and left).
const LAIRS: [&str; 2] = ["S_MOO_", "S_COL_"];
/// What the lairs' hunt leaves to the story all the same: the hall of Ketheric's showdown, whose fight begins at its door and with the
/// party gathered and rested (its foes stand 50 m below the colony's top, and no hunt walks there).
const LAIR_NOT: [&str; 2] = ["S_COL_Showdown", "S_COL_KethericShowdown"];

/// The hunt's knowledge.
#[derive(Debug, Clone, Default)]
pub struct Hunt {
    /// how many times each stage's gate found the party short of its level and had the level taken up again (this run)
    pub(crate) short: std::collections::BTreeMap<String, u32>,
    /// when the party was last sent back to the wild country from a gate short of its level
    pub(crate) short_at: std::collections::BTreeMap<String, Instant>,
    /// prey in a row that no walk led to (the hunt is given up after [`UNREACHABLE_GIVE_UP`])
    unreachable_streak: u32,
    /// the enemies gone at by the way of a quest (see [`aside`])
    beside: aside::Beside,
    /// whether the hunt under way goes among the dens too ([`Ground::Dens`])
    dens: bool,
    /// whether the hunt under way goes among the lairs too ([`Ground::Lair`])
    lairs: bool,
    /// the enemies around, as last looked at
    sightings: Vec<Sighting>,
    /// when they were looked at
    surveyed: Option<Instant>,
    /// the level they were looked at in
    surveyed_in: Option<String>,
    /// where the host stood when they were looked at
    surveyed_at: Option<Pos>,
    /// the hunt they were looked at for (each hunt has its own ground)
    surveyed_for: Option<String>,
    /// how many waypoints the hunt travelled to for prey no walk led to (since it last found prey a walk leads to)
    travels: u32,
    /// enemies the party fell to, and those with them (kept across loads and runs)
    pub too_strong: BTreeSet<String>,
    /// the level the party had when the hunts given up were last taken up again (see [`Hunt::grown`])
    pub(crate) taken_up_at: Option<i64>,
    /// where the party fell, and its level then (kept across loads and runs)
    pub fell_at: Vec<(Pos, i64)>,
    /// the land each of those falls was in, in step with them (kept across loads and runs)
    pub fell_in: Vec<String>,
    /// enemies the party could not get nearer to (for this run: another way may reach them later)
    unreachable: BTreeSet<String>,
    /// prey a journey by the map was made for already (one that still has no walk to it is not worth another: the
    /// party went to and fro between the waypoints for the same fishermen)
    travelled_for: BTreeSet<String>,
    /// the enemy hunted now
    prey: Option<String>,
    /// the nearest the party got to its prey, and when
    nearest: Option<(f64, Instant)>,
    /// how many times each prey was set out after (see [`CHOSEN_MOST`])
    chosen: std::collections::BTreeMap<String, u32>,
    /// prey left for the rest of the run (the party carried off from it, or set out after it too often): unlike the
    /// unreachable, not looked at afresh from another place, for the game's own walk takes the party to another place
    pub(crate) left_for_good: BTreeSet<String>,
    /// where the host stood at the last step of the hunt, the prey it went after then, how far that prey was, and when
    last_step: Option<(Pos, String, f64, Instant)>,
    /// since when the map refuses the journey to the prey
    held: Option<Instant>,
    /// how many times the walk to the prey found no way on
    no_way: u32,
    /// where the host stands on its way to the prey, since when, and when that was last looked at
    stood: Option<(Pos, Instant, Instant)>,
    /// how many times the host cast at its prey from afar without a fight starting
    shots: u32,
    /// when the first blow at one who stands at peace was last ordered
    struck: Option<Instant>,
    /// whether the party is back in the land for the experience it is short of: no enemy is beneath it then
    thorough: bool,
    /// whether a Dark Urge leads the campaign: no enemy beneath it is gone to, the goblins' neither (`urge::goes_by`)
    focused: bool,
}

impl Hunt {
    /// Whether the hunts given up are to be taken up again for a party of `level`, grown since they were given up, and none of them the wiser for how strong it was then.
    pub(crate) fn grown(&mut self, level: i64) -> bool {
        if self.taken_up_at.replace(level).is_some_and(|before| before >= level) {
            return false;
        }
        let stronger = self.fell_at.iter().all(|(_, fell)| *fell < level);
        self.afresh(stronger);
        true
    }

    /// Takes all the prey that was let be up again, but for what was left for good; with `fallen`, those the party fell to as well.
    pub(crate) fn afresh(&mut self, fallen: bool) {
        (self.prey, self.nearest, self.last_step, self.surveyed) = (None, None, None, None);
        (self.unreachable_streak, self.travels, self.no_way, self.shots) = (0, 0, 0, 0);
        self.unreachable.clear();
        self.travelled_for.clear();
        self.chosen.clear();
        if fallen {
            self.too_strong.clear();
        }
    }

    /// The enemy hunted now, if any.
    pub fn prey(&self) -> Option<&str> {
        self.prey.as_deref()
    }

    /// The land the fall at `i` of [`Hunt::fell_at`] was in ("" where it was not kept: a fall of before lands were).
    fn fell_in(&self, i: usize) -> &str {
        self.fell_in.get(i).map_or("", String::as_str)
    }

    /// Notes that the party, of `level`, fell at `at` in the land `region`.
    pub fn fell_at(&mut self, at: Pos, level: i64, region: &str) {
        let known = (0..self.fell_at.len()).any(|i| self.fell_at[i].1 >= level && flat_distance(self.fell_at[i].0, at) < GROUP && [region, ""].contains(&self.fell_in(i)));
        if !known {
            // (One land for each fall, in step: the falls of before lands were kept count as of any.)
            self.fell_in.resize(self.fell_at.len(), String::new());
            self.fell_at.push((at, level));
            self.fell_in.push(region.to_string());
        }
    }

    /// Where in the land `region` the party, of `level` now, fell no stronger than it is. (By the land: every land has its
    /// own ground under the same numbers, and a fall at Moonrise's gate kept a party clear of a spot by the goblins' camp.)
    pub fn deathly<'a>(&'a self, level: i64, region: &'a str) -> impl Iterator<Item = Pos> + 'a {
        self.fell_at.iter().enumerate().filter(move |(i, (_, l))| level <= *l && [region, ""].contains(&self.fell_in(*i))).map(|(_, (p, _))| *p)
    }

    /// Notes that the party fell: the prey hunted, and those with it, are too strong.
    pub fn fell(&mut self) {
        let Some(prey) = self.prey.take() else { return };
        let at = self.sightings.iter().find(|s| s.name == prey).and_then(|s| s.at);
        for s in self.sightings.iter().filter(|s| s.enemy && !s.dead) {
            if s.name == prey || at.zip(s.at).is_some_and(|(a, b)| together(a, b)) {
                log_info!(LOG, "{} is too strong for the party", s.name);
                self.too_strong.insert(s.name.clone());
            }
        }
        self.surveyed = None;
    }

    /// The prey to hunt: the nearest enemy the party can take on, with its group (`party`: the party's levels and its
    /// hit points, both summed).
    #[cfg(test)]
    fn choose(&self, from: Pos, host_level: i64, party: (i64, i64), dead: &BTreeSet<String>) -> Option<Sighting> {
        self.choose_staking(from, host_level, party, dead, 1.0)
    }

    /// The enemies seen alive that the hunt may go after at all (none turned to stone).
    fn alive(&self, dead: &BTreeSet<String>) -> Vec<&Sighting> {
        let in_reach = |name: &str| {
            IN_REACH.iter().any(|p| name.starts_with(p))
                || (self.dens && DENS.iter().any(|p| name.starts_with(p)))
                || (self.lairs && LAIRS.iter().any(|p| name.starts_with(p)) && !LAIR_NOT.iter().any(|p| name.starts_with(p)))
        };
        let out_of_reach = |name: &str| OUT_OF_REACH.iter().any(|p| name.starts_with(p)) && !in_reach(name);
        self.foes(dead).into_iter().filter(|s| !out_of_reach(&s.name) && !stone(&s.name) && !NEVER_COME_TO.iter().any(|p| s.name.starts_with(p))).collect()
    }

    /// What the sightings come to, for the log where no prey is left (why a camp of goblins counts for nothing is read off it).
    fn tally(&self, dead: &BTreeSet<String>) -> String {
        let foes = self.foes(dead);
        let goblins = foes.iter().filter(|s| s.name.starts_with("S_GOB_")).count();
        format!(
            "{} enemies seen alive ({} hunted at all, {goblins} of the goblins' camp), {} too strong, {} no walk leads to, {} left for good: {}",
            foes.len(),
            self.alive(dead).len(),
            self.too_strong.len(),
            self.unreachable.len(),
            self.left_for_good.len(),
            foes.iter().take(TALLIED).map(|s| format!("{} (level {})", s.name, s.level)).collect::<Vec<_>>().join(", ")
        )
    }

    /// Every enemy seen alive, wherever it stands. (Not one of the company or the allies, whom a quest's failing may have turned on the party: they
    /// are not hunted, and fought only in self-defence.)
    fn foes(&self, dead: &BTreeSet<String>) -> Vec<&Sighting> {
        self.sightings.iter().filter(|s| s.enemy && !s.dead && s.at.is_some() && !dead.contains(guid(&s.name)) && !super::company::is_ours(&s.name)).collect()
    }

    /// Whether `s` (one of `alive`) is fair prey: a walk may lead to it, and its group is one the party can be
    /// expected to beat with `bold` times the usual share of its hit points at stake.
    fn fair(&self, s: &Sighting, alive: &[&Sighting], host_level: i64, party: (i64, i64), bold: f64) -> bool {
        let Some(at) = s.at else { return false };
        if self.too_strong.contains(&s.name) || self.unreachable.contains(&s.name) || self.left_for_good.contains(&s.name) {
            return false;
        }
        let group: Vec<&&Sighting> = alive.iter().filter(|o| o.at.is_some_and(|p| together(p, at))).collect();
        // (A group is fought as one: with a member too high, or one the party fell to, it is left whole.)
        if group.iter().any(|o| o.level > host_level + LEVELS_ABOVE || self.too_strong.contains(&o.name)) {
            return false;
        }
        // (And one whose every member is far beneath the party teaches it nothing. The goblins' are fought to the last all the same, a party of level 7 walked past the
        // camp's every group of level 3 and under, and the user doubted they were ever wiped out, 2026-12-20: "just edit code to wipe them all out".)
        // (Nor is any beneath a party back for the experience it is short of, 2026-12-20: "there are still other places in act 1 that can hit level 8"; a Dark Urge's only once
        // [`ROUNDS_BEFORE_SCRAPS`] left it short, and a level less counts as beneath it: five goblins asleep, of level 3 at most, were gone to across the land, 2026-12-23.)
        let passes_by = !self.lairs && (!self.thorough || (self.focused && self.short.values().all(|rounds| *rounds < ROUNDS_BEFORE_SCRAPS)));
        if passes_by && group.iter().all(|o| o.level <= host_level - LEVELS_BELOW + i64::from(self.focused) && o.level < ALWAYS_WORTH && (self.focused || !to_the_last(&o.name))) {
            return false;
        }
        let foes: Vec<(i64, i64)> = group.iter().map(|o| (o.level, o.hp)).collect();
        beatable_staking(party, &foes, bold)
    }

    /// Leaves the prey hunted now, and its group, for the rest of the run: the party ended in a pocket on the way to it. (Written down
    /// as unreachable only, it was forgotten with the journey out of the pocket, and the party set out again the same minute for the
    /// goblin sleepers of the defiled temple, 700 m to the pocket and a waypoint back out, three times in a quarter of an hour, 2026-12-18.)
    pub(crate) fn leave_prey_for_good(&mut self) -> Option<String> {
        let name = self.prey.take()?;
        let with = self.sightings.iter().find(|s| s.name == name).map_or_else(|| vec![name.clone()], |s| self.group(s));
        self.left_for_good.extend(with);
        Some(name)
    }

    /// The names of `prey` and of those of its group.
    fn group(&self, prey: &Sighting) -> Vec<String> {
        self.sightings.iter().filter(|s| s.name == prey.name || prey.at.zip(s.at).is_some_and(|(a, b)| together(a, b))).map(|s| s.name.clone()).collect()
    }

    /// Every fair prey there is, with `bold` times the usual share of the party's hit points at stake.
    fn fair_ones(&self, host_level: i64, party: (i64, i64), dead: &BTreeSet<String>, bold: f64) -> Vec<Sighting> {
        let alive = self.alive(dead);
        alive.iter().filter(|s| self.fair(s, &alive, host_level, party, bold)).map(|s| (*s).clone()).collect()
    }

    /// [`Hunt::choose`], with `bold` times the usual share of the party's hit points at stake.
    #[cfg(test)]
    fn choose_staking(&self, from: Pos, host_level: i64, party: (i64, i64), dead: &BTreeSet<String>, bold: f64) -> Option<Sighting> {
        let alive = self.alive(dead);
        let mut best: Option<(f64, &Sighting)> = None;
        for s in &alive {
            let Some(at) = s.at else { continue };
            if !self.fair(s, &alive, host_level, party, bold) {
                continue;
            }
            let d = flat_distance(from, at);
            if best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, s));
            }
        }
        best.map(|(_, s)| s.clone())
    }

    /// How bold the hunt may be: more while a gate holds the party short of its level.
    fn bold(&self) -> f64 {
        if self.short.is_empty() {
            BOLD
        } else {
            BOLD_SHORT
        }
    }

    /// The prey hunted now, while it is fair prey still: a hunt keeps to the prey it chose (the nearest changes
    /// with every step of the way to it, and a host that turns for each new nearest walks to and fro between two
    /// and gets to neither).
    fn kept(&self, host_level: i64, party: (i64, i64), dead: &BTreeSet<String>) -> Option<Sighting> {
        let name = self.prey.as_deref()?;
        let alive = self.alive(dead);
        let s = alive.iter().find(|s| s.name == name)?;
        self.fair(s, &alive, host_level, party, self.bold()).then(|| (*s).clone())
    }
}

/// Whether the way the map found from `from` to `target` at `to`, for the objective `name`, is a detour no player walks for an errand:
/// an optional one, to take, use or talk to something, many times the crow's flight away (the hunt's own rule for its prey). The errand
/// is given up then. (The map's way to the Tongue of Madness on the Arcane Tower's top floor, which its lift alone leads to, went
/// 1.3 km up through the goblins' temple and across the land above; the party walked it off and on, 2026-12-18: "characters are still
/// wasting time going back and forth".)
pub(crate) fn detour(player: &mut Player, target: &str, name: &str, from: Pos, to: Pos) -> bool {
    // (Nor where somebody is led out: Counsellor Florrick, freed from her cell, was led no step of her way out for its 2 km, was taken along to Gortash and
    // died there, 2026-12-23.)
    let errand = player.story.current().filter(|o| o.name == name && o.optional && !o.passage && o.guard.is_empty()).filter(|o| {
        use super::walkthrough::Goal;
        matches!(o.goal, Goal::Take(_) | Goal::Use(_) | Goal::UseOnce(_) | Goal::Talk(_) | Goal::Reach(..) | Goal::Specimens(_))
    });
    // (A quest's own action, to use, talk to or reach something, is walked a long way for; a thing only picked up is not: the Tongue of Madness
    // and the Timmask spore on the Arcane Tower's top floor were walked 1.3 km for through its turrets, the party shot, taken away by the
    // map and back, again and again, 2026-12-19: "character is stuck in arcane tower".)
    let quest = player
        .story
        .current()
        .is_some_and(|o| matches!(o.goal, super::walkthrough::Goal::Use(_) | super::walkthrough::Goal::UseOnce(_) | super::walkthrough::Goal::Talk(_) | super::walkthrough::Goal::Reach(..)));
    let (times, add) = if quest { (ERRAND_TIMES, ERRAND_DETOUR) } else { (DETOUR_TIMES, PICKUP_DETOUR) };
    let Some((name, walk)) = errand.map(|o| o.name).zip(player.travel.chart.left(target, from)) else { return false };
    let straight = flat_distance(from, to);
    if walk <= times * straight + add {
        return false;
    }
    log_info!(LOG, "{name}: the map's way to {target} is {walk:.0} m for {straight:.0} m as the crow flies: a detour no player walks for it: given up");
    player.story.give_up(name);
    player.travel.forget_ways();
    true
}
/// What a quest errand's walk may add to three times the crow's flight before it is a detour, in metres (a way down a cliff and round).
const ERRAND_DETOUR: f64 = 600.0;
/// What the walk to a thing only to be picked up may add to three times the crow's flight, in metres (a way down a cliff and round).
/// (200 till the ceremonial battleaxe, 3 m off through a wall and 212 m by the stairs, was given up for it, 2026-12-25.)
const PICKUP_DETOUR: f64 = 400.0;
/// How many times the crow's flight an errand's walk may be before it is a detour. (Eight: the hag's portal was 469 m by the map for 64 m
/// and the necromancer's mirror 3,300 m for 650 m, given up as detours with their quests open, 2026-12-19, when the user wanted every
/// quest of the first act completed; the Tongue of Madness's 1.3 km for a lift a few metres off is still one.)
const ERRAND_TIMES: f64 = 8.0;

/// Whether two enemies standing at `a` and `b` are of one group (one fight): near each other, on one floor.
fn together(a: Pos, b: Pos) -> bool {
    flat_distance(a, b) < GROUP && (a[1] - b[1]).abs() < GROUP_HEIGHT
}

/// `beatable`, with `bold` times the usual share of the party's hit points at stake.
fn beatable_staking(party: (i64, i64), foes: &[(i64, i64)], bold: f64) -> bool {
    let (levels, hp) = (party.0.max(1) as f64, party.1.max(1) as f64);
    let rounds = foes.iter().map(|&(_, hp)| (hp as f64).max(LEAST_BLOW)).sum::<f64>() / (STRIKES * levels);
    let blows: f64 = foes.iter().map(|&(level, hp)| STRIKES_BACK.0 + STRIKES_BACK.1 * level.max(1) as f64 + STRIKES_BACK.2 * hp.max(0) as f64).sum();
    rounds * blows * STANDING <= hp * AT_STAKE * bold
}

/// Looks at the characters about `who` (at `from`) again when the last look is old or of another place, for the
/// hunt `name` on `ground`.
fn survey(player: &mut Player, who: &str, from: Pos, name: &str, ground: Ground) -> Result<(), BridgeError> {
    // (Looked at afresh in a new level: what was seen in the last one is not here.)
    let level = player.state.level.clone();
    // (And afresh a long way from where the last look was taken: a door may lead to halls far off on the same map.)
    let moved = player.story.hunt.surveyed_at.is_none_or(|at| flat_distance(at, from) > SURVEY_MOVED);
    let another = player.story.hunt.surveyed_for != Some(name.to_string());
    if player.story.hunt.surveyed.is_none_or(|t| t.elapsed() > SURVEY_EVERY) || player.story.hunt.surveyed_in != level || moved || another {
        player.story.hunt.surveyed_for = Some(name.to_string());
        let around: Vec<String> = player.bridge.characters_around(who, SURVEY_RADIUS)?.into_iter().filter(|c| !crate::play::party::teammate(player, c)).collect();
        let seen = player.bridge.survey(who, &around)?;
        player.story.hunt.sightings = on_stage(player, seen)?;
        // (Those at peace whom this hunt is sent after are its prey; the crèche's children and traders never are, whatever the crèche has turned to.)
        let (sought, friends, lead) = (super::walkthrough::prey_at_peace(player, name)?, super::walkthrough::branches::spares(player), player.story.lead);
        for s in player.story.hunt.sightings.iter_mut().filter(|s| !s.dead) {
            s.enemy = (s.enemy || sought.iter().any(|p| s.name.starts_with(p))) && !super::walkthrough::spared(&s.name, lead) && !friends.iter().any(|p| s.name.starts_with(p));
        }
        // (And while the party is short of a gate's level with nothing else left: every group is fought then, however far beneath it. Three
        // enemies of Wyrm's Rock were passed by as beneath a party of level 9 short of the Lower City's 10, 2026-12-21.)
        player.story.hunt.focused = player.story.lead.urge;
        player.story.hunt.thorough = level.as_deref().is_some_and(|level| super::walkthrough::progress::farming(player, level)) || short_here(player, level.as_deref());
        // (Only what stands on the hunt's own ground, where the walkthrough keeps it to one.)
        player.story.hunt.dens = ground == Ground::Dens || name == DEPTHS_HUNT;
        player.story.hunt.lairs = matches!(ground, Ground::Lair(..));
        match ground {
            Ground::Anywhere | Ground::Dens => {}
            Ground::Below(height) => player.story.hunt.sightings.retain(|s| s.at.is_some_and(|at| at[1] < height)),
            Ground::Around(centre, reach) | Ground::Lair(centre, reach) => {
                let centre = player.bridge.position(centre)?;
                player.story.hunt.sightings.retain(|s| s.at.zip(centre).is_some_and(|(at, c)| flat_distance(at, c) <= reach));
            }
            Ground::In(listed) => {
                let own = super::explore::focus::listed(player, level.as_deref().unwrap_or_default(), listed);
                player.story.hunt.sightings.retain(|s| s.at.is_some_and(|at| own.iter().any(|a| a.holds(at))));
            }
        }
        player.story.hunt.surveyed = Some(Instant::now());
        // (From another place, what no walk led to may be within one.)
        if moved {
            player.story.hunt.unreachable.clear();
        }
        player.story.hunt.surveyed_at = Some(from);
        player.story.hunt.surveyed_in = level;
        // (The prey set out after is kept while it is in sight: dropped at each look, the hunt turned from the Underdark's hook horrors to a goblin of the second level by the way, 2026-12-27.)
        if another || !player.story.hunt.in_sight() {
            player.story.hunt.prey = None;
        }
    }
    Ok(())
}

/// Whether the party stands short of the level a gate of `level` (the land it is in) asks, with all given up there taken up again for it.
fn short_here(player: &Player, level: Option<&str>) -> bool {
    player.story.hunt.short.keys().any(|gate| super::walkthrough::MAIN_LINE.iter().any(|m| m.name == gate && Some(m.level) == level))
}

/// The party's levels and its hit points, both summed.
fn strength(player: &mut Player) -> Result<(i64, i64), BridgeError> {
    let (mut levels, mut hp) = (0, 0);
    for m in super::party(player)? {
        levels += player.bridge.level(&m)?.unwrap_or(1);
        hp += player.bridge.max_hitpoints(&m)?.unwrap_or(1);
    }
    Ok((levels, hp))
}

/// Where the enemies about `who` (at `from`) stand whose group is more than the party can be expected to beat, even
/// boldly: what a walk keeps clear of until the party is stronger.
pub fn beyond(player: &mut Player, who: &str, from: Pos) -> Result<Vec<Pos>, BridgeError> {
    survey(player, who, from, aside::ALL_ABOUT, Ground::Anywhere)?;
    let party = strength(player)?;
    let hunt = &player.story.hunt;
    // (Every enemy about, the dens' too that are never hunted: left out of what the hunt goes after, the phase spiders'
    // matriarch was no danger to the explorer, which walked a party of level 4 into her lair.)
    let alive = hunt.foes(&player.state.dead);
    let bold = hunt.bold();
    let hard = |s: &Sighting| {
        let foes: Vec<(i64, i64)> = alive.iter().filter(|o| o.at.zip(s.at).is_some_and(|(a, b)| together(a, b))).map(|o| (o.level, o.hp)).collect();
        !beatable_staking(party, &foes, bold)
    };
    Ok(alive.iter().filter(|s| hard(s)).filter_map(|s| s.at).collect())
}

/// Hunts: walks to the prey and attacks it; None when there is no prey the party can take on.
pub fn order(player: &mut Player, who: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    let Some(from) = player.bridge.position(who)? else { return Ok(Some(Step::Waited("the host is nowhere".into()))) };
    let ground = super::walkthrough::MAIN_LINE.iter().find(|o| o.name == name).map_or(Ground::Anywhere, |o| o.ground);
    // (The village's hunt begins in the village: from the depths under it, or wherever the sweep left the party, it goes there by the map, once.)
    if let (true, Ground::Around(centre, reach)) = (BY_MAP.contains(&name) && !player.story.hunt.travelled_for.contains(name), ground) {
        if let Some(c) = player.bridge.position(centre)?.filter(|c| flat_distance(from, *c) > reach && travel::together(player, who)) {
            player.story.hunt.travelled_for.insert(name.to_string());
            if empty(player, who, name)? {
                return Ok(None);
            }
            if let Some(place) = super::waypoint::leading_to(player, who, c, WALK_SHORT)?.filter(|place| super::waypoint::travel(player, place)) {
                log_info!(LOG, "{name}: the party is far from its ground: by the map to {place}");
                return Ok(Some(Step::Acted("fast travel".into())));
            }
        }
    }
    survey(player, who, from, name, ground)?;
    let host_level = player.bridge.level(who)?.unwrap_or(1);
    let party = strength(player)?;
    let growing = super::walkthrough::questing::hunts_to_grow(player.story.lead, name).then_some(host_level);
    let mut lookups = 0;
    // (The walks from where `who` stands, searched once for the prey looked up in this step; the outer None is "not yet", the inner
    // None a level with no map.)
    let mut flood: Option<Option<super::chart::Walks>> = None;
    let prey = loop {
        // (The prey hunted already, while it stands; else the nearest that is safe; with nothing safe left a harder
        // fight, before the hunt is given up.)
        let kept = player.story.hunt.kept(host_level, party, &player.state.dead);
        // (A new prey is the nearest by the walk to it, not as the crow flies: the den's petrified drow, "near", were a walk of 1.4 km, and
        // the hunt went from them to the goblin camp's sleepers and back, 2026-12-18: "still a lot of walking back and forth".)
        if kept.is_none() && flood.is_none() {
            flood = Some(super::chart::walks_from(player, who, from)?);
        }
        let walks = flood.as_ref().and_then(Option::as_ref);
        let hunt = &player.story.hunt;
        let dead = &player.state.dead;
        let safe = kept.or_else(|| by_walk(hunt.fair_ones(host_level, party, dead, 1.0), from, walks, growing, hunt.thorough));
        let Some(prey) = safe.or_else(|| by_walk(hunt.fair_ones(host_level, party, dead, hunt.bold()), from, walks, growing, hunt.thorough)) else {
            log_info!(LOG, "{name}: no fair prey left: {}", hunt.tally(dead));
            player.story.hunt.prey = None;
            // (Out of a pocket no walk leads from, what was found out of reach from there is looked at afresh; with nothing out of reach there is nothing to leave it for: ten seconds were
            // stood through in the priestess's rooms till a fire by the way out had burnt down, 2026-12-30.)
            if player.story.hunt.unreachable.is_empty() {
                return Ok(None);
            }
            let escape = super::waypoint::escape(player, who, name)?;
            if escape.is_some() {
                player.story.hunt.unreachable.clear();
                player.story.hunt.surveyed = None;
            }
            return Ok(escape);
        };
        if player.story.hunt.prey.as_deref() == Some(prey.name.as_str()) {
            break prey;
        }
        // New prey: where the level has a map, one no walk leads to (in a cellar behind a door, on an island) is left
        // at once, not walked towards for minutes.
        // (One search of the level answers for every prey of this look: the way's end for each was a search of its own, most of a second
        // each, and six prey out of reach stood the party for six seconds, 2026-12-18. Ground the walks reach within `WALK_SHORT` of the
        // prey is as good as the way's end there; none is "far", whatever the way's end would have said of how far.)
        if flood.is_none() {
            flood = Some(super::chart::walks_from(player, who, from)?);
        }
        let short = match (prey.at, flood.as_ref().and_then(Option::as_ref)) {
            (Some(at), Some(walks)) => Some(walks.gap(at, WALK_SHORT).unwrap_or(f64::INFINITY)),
            (Some(at), None) => super::chart::short_of(player, who, from, at)?,
            (None, _) => None,
        };
        if short.is_some_and(|s| s > WALK_SHORT) {
            // (From a waypoint a walk may lead to it, or to other prey: the nearest by the walk is one no walk leads to only where none leads to any.)
            let group = player.story.hunt.group(&prey);
            if matches!(ground, Ground::Anywhere | Ground::Dens) && player.story.hunt.travels < TRAVELS && travel::together(player, who) {
                let (hunt, dead) = (&player.story.hunt, &player.state.dead);
                let left = hunt.fair_ones(host_level, party, dead, hunt.bold());
                match journey(player, who, from, left, name)? {
                    Journey::Made => return Ok(Some(Step::Acted("fast travel".into()))),
                    Journey::Later => return Ok(Some(Step::Waited(format!("{name}: a journey by the map waits a moment")))),
                    Journey::None => {}
                }
            }
            let ends = short.filter(|s| s.is_finite()).map_or_else(|| format!("no ground the walks reach within {WALK_SHORT:.0} m of it"), |s| format!("the map's way ends {s:.0} m short"));
            log_info!(LOG, "{name}: no walk leads to {} ({ends}): leaving it and those with it", prey.name);
            player.story.hunt.unreachable.extend(group);
            player.story.hunt.unreachable_streak += 1;
            // (A hunt that grows the party to a stage's level goes through all the prey there is before it is given up, and so
            // does one sent among the dens.)
            let growing = ground == Ground::Dens || player.story.current().is_some_and(|o| matches!(o.done, super::walkthrough::Done::PartyLevel(_)));
            if player.story.hunt.unreachable_streak >= UNREACHABLE_GIVE_UP && !growing {
                player.story.hunt.unreachable_streak = 0;
                if let Some(objective) = player.story.current().map(|o| o.name) {
                    log_info!(LOG, "{name}: {UNREACHABLE_GIVE_UP} prey in a row out of reach: the hunt is given up");
                    player.story.give_up(objective);
                }
                return Ok(Some(Step::Acted("the hunt is given up: its prey is out of reach".into())));
            }
            lookups += 1;
            if lookups >= LOOKUPS {
                return Ok(Some(Step::Acted("looked for prey within reach".into())));
            }
            continue;
        }
        // (Nor prey a walk of many times the crow's flight away: the way round a ravine led 1.4 km for a goblin 230 m off.)
        if let Some(at) = prey.at {
            let straight = flat_distance(from, at);
            // (A den is come to by its own long way down: its prey is walked to however far.)
            if let Some(walk) = super::chart::walk_length(player, who, from, at)?.filter(|walk| ground != Ground::Dens && *walk > (DETOUR_TIMES * straight + DETOUR_ADD).max(NO_DETOUR)) {
                log_info!(LOG, "{name}: the walk to {} is {walk:.0} m for {straight:.0} m as the crow flies: leaving it and those with it", prey.name);
                let group = player.story.hunt.group(&prey);
                player.story.hunt.unreachable.extend(group);
                lookups += 1;
                if lookups >= LOOKUPS {
                    return Ok(Some(Step::Acted("looked for prey within reach".into())));
                }
                continue;
            }
            // (Nor prey standing where the party keeps out of: the towers of Moonrise and the road to their gate. Those at peace whom the hunt is sent after are
            // gone to wherever they stand: the crèche's guards had warned the party off their halls, and all 28 githyanki were left for it, 2026-12-20.)
            let in_level = player.state.level.clone().unwrap_or_default();
            if !at_peace(&prey.name) && super::explore::off_limits(player, &in_level, at) {
                log_info!(LOG, "{name}: {} stands where the party keeps out of: leaving it and those with it", prey.name);
                let group = player.story.hunt.group(&prey);
                player.story.hunt.unreachable.extend(group);
                lookups += 1;
                if lookups >= LOOKUPS {
                    return Ok(Some(Step::Acted("looked for prey within reach".into())));
                }
                continue;
            }
            // (Nor prey beyond a drop the party could not climb back up: it would stand in a pocket nothing leads out of.)
            if super::chart::comes_back(player, who, from, at)? == Some(false) {
                log_info!(LOG, "{name}: the way to {} drops into a pocket nothing leads back out of: leaving it and those with it", prey.name);
                let group = player.story.hunt.group(&prey);
                player.story.hunt.unreachable.extend(group);
                lookups += 1;
                if lookups >= LOOKUPS {
                    return Ok(Some(Step::Acted("looked for prey within reach".into())));
                }
                continue;
            }
        }
        // (Nor one turned to stone, whatever its name: nothing harms it, and no fight begins.)
        if petrified(player, &prey.name)? {
            log_info!(LOG, "{name}: {} is turned to stone: leaving it", prey.name);
            player.story.hunt.left_for_good.insert(prey.name.clone());
            lookups += 1;
            if lookups >= LOOKUPS {
                return Ok(Some(Step::Acted("looked for prey within reach".into())));
            }
            continue;
        }
        // (One set out after again and again and never come to is left: two meenlocks chased by turns, the party carried up
        // a ladder and down again by the game's own walks, each choice starting the count of "no nearer" afresh.)
        let times = {
            let n = player.story.hunt.chosen.entry(prey.name.clone()).or_insert(0);
            *n += 1;
            *n
        };
        if times > CHOSEN_MOST {
            log_info!(LOG, "{name}: {} was set out after {CHOSEN_MOST} times and never come to: leaving it", prey.name);
            player.story.hunt.left_for_good.insert(prey.name.clone());
            return Ok(Some(Step::Acted("left prey never come to".into())));
        }
        log_info!(LOG, "{name}: hunting {} (level {}, {} of them)", prey.name, prey.level, player.story.hunt.group(&prey).len());
        let journey = matches!(ground, Ground::Anywhere | Ground::Dens) && by_the_map(player, who, &prey.name, name)?;
        let hunt = &mut player.story.hunt;
        (hunt.prey, hunt.nearest) = (Some(prey.name.clone()), None);
        (hunt.unreachable_streak, hunt.travels, hunt.no_way, hunt.shots) = (0, 0, 0, 0);
        if journey {
            return Ok(Some(Step::Acted("fast travel".into())));
        }
        break prey;
    };
    let d = player.bridge.distance(who, &prey.name)?.unwrap_or(f64::MAX);
    // (Carried off: the game's own walk takes a ladder or a passage it knows of when the walk ordered leads nowhere it can go, and set the party down far off,
    // farther from what it went after (not the bot's own journey by the map to bring the party together: a zombie 47 m off was left so after four minutes' walk, 2026-12-27). That one is left, and those with it: two meenlocks were chased up and down a ladder, a loading screen each way, for 15 min.)
    let here = player.bridge.position(who)?;
    if let (Some(at), Some((was, after, then, _))) = (here, player.story.hunt.last_step.take().filter(|s| s.3.elapsed() < CARRIED_WITHIN && !super::waypoint::asked_since(player, s.3))) {
        let now = player.bridge.distance(who, &after)?.unwrap_or(f64::MAX);
        // (Only from near it: a fast travel from far off on the way to it may set the party farther in a straight line.)
        if then < CARRIED * 2.0 && flat_distance(at, was) > CARRIED && now > then + CARRIED / 2.0 && !player.state.in_combat() {
            log_info!(LOG, "{name}: the game's own walk carried the party off from {after} ({then:.0} m, now {now:.0} m): leaving it and those with it");
            let with: Vec<String> = player.story.hunt.sightings.iter().find(|s| s.name == after).map(|s| player.story.hunt.group(s)).unwrap_or_else(|| vec![after.clone()]);
            player.story.hunt.left_for_good.extend(with);
            player.story.hunt.prey = None;
            return Ok(Some(Step::Acted("left prey the party was carried off from".into())));
        }
    }
    if let Some(at) = here {
        player.story.hunt.last_step = Some((at, prey.name.clone(), d, Instant::now()));
    }
    // (Nearer by the way followed where there is one: through a door that leads elsewhere the straight line to the prey does not shrink as the party
    // walks to the door, and the meenlocks in Last Light's cellar were left "out of reach" nineteen metres from its door.)
    let from = player.bridge.position(who)?;
    let gone = from.and_then(|from| player.travel.chart.left(&prey.name, from)).unwrap_or(d);
    match player.story.hunt.nearest {
        Some((best, since)) if gone > best - 5.0 => {
            if since.elapsed() > NO_NEARER && !player.state.in_combat() {
                log_info!(LOG, "{name}: {} is out of reach ({d:.0} m): leaving it and those with it", prey.name);
                let with = player.story.hunt.group(&prey);
                player.story.hunt.unreachable.extend(with);
                player.story.hunt.prey = None;
                return Ok(Some(Step::Acted("left prey out of reach".into())));
            }
        }
        _ => player.story.hunt.nearest = Some((gone, Instant::now())),
    }
    // (Prey the others cannot be led to is no prey: behind a doorway of Last Light's cellar the host stood alone before seven meenlocks for two minutes, and fell to them, 2026-12-25.)
    if !player.state.in_combat() && travel::mustered_in_vain(player, who, [name, &prey.name])? {
        log_info!(LOG, "{name}: the party does not come together before {}: leaving it and those with it", prey.name);
        let with = player.story.hunt.group(&prey);
        player.story.hunt.left_for_good.extend(with);
        player.story.hunt.prey = None;
        return Ok(Some(Step::Acted("left prey the party does not come together before".into())));
    }
    if gone <= GATHER && !player.state.in_combat() {
        // The party goes into a fight together: near the prey the host waits for whoever fell behind (a jump the
        // others took their time over), and brings them up, before it walks on into the enemy's sight.
        if let Some(step) = travel::muster(player, who, &prey.name)? {
            player.story.hunt.stood = None;
            return Ok(Some(step));
        }
    }
    if d > STRIKE {
        // (Not while it waits for the others at a door or a brink, nor while it climbs: "no way leads on" was said of the ettercaps at the well's mouth, where the host stood till the party was
        // up with it, and of four hunts in turn, with forty enemies alive, 2026-12-25: "a lot of roaming around not gaing exp".)
        // (Nor any longer than it takes to see that the map's way has ended within a shot of the prey: under each of the goblins asleep on their ledge the party stood 15 s, the same day.)
        let ended = from.is_some_and(|at| player.travel.chart.ended(&prey.name, at));
        if !ended && (player.travel.chart.gathers() || !travel::together(player, who)) {
            player.story.hunt.stood = None;
        }
        if !(ended && d <= SHOT_REACH) && !player.story.hunt.stands(from) && travel::hop(player, who, &prey.name, name)? {
            player.story.hunt.no_way = 0;
        } else if !player.state.in_combat() {
            // (No way on within a shot of it: struck from here, as from nearer. The map's way to the camp's sleeping goblins ended twelve metres
            // short of them, and the host stood before them, the hops alternating with no way on, for each hunt in turn, 2026-12-18.)
            if d <= SHOT_REACH {
                if let Some(step) = shoot(player, who, &prey, name)? {
                    return Ok(Some(step));
                }
            }
            // No way on: the prey is left, not stood before (a wall the map knows, a door no one opens).
            player.story.hunt.no_way += 1;
            if player.story.hunt.no_way >= NO_WAY {
                log_info!(LOG, "{name}: no way leads on to {} ({d:.0} m off): leaving it and those with it", prey.name);
                let hunt = &mut player.story.hunt;
                let with = hunt.group(&prey);
                hunt.unreachable.extend(with);
                hunt.prey = None;
                player.travel.forget_ways();
                return Ok(Some(Step::Acted("left prey no way leads to".into())));
            }
        }
    } else if at_peace(&prey.name) && !player.bridge.is_enemy(who, &prey.name)? {
        // (One at peace: the first blow is a spell cast at it, as a player's forced attack is, then the blow in hand; each given its time, an order sent again every
        // second calls the last off: ten were sent at a goblin on a roof in fifteen seconds, none was struck, and the whole hunt was given up, 2026-12-20. One no
        // blow comes to is left, and the next gone after.)
        if player.story.hunt.struck.is_some_and(|t| t.elapsed() < FIRST_BLOW) {
            return Ok(Some(Step::Waited(format!("{name}: the first blow is on its way"))));
        }
        player.story.hunt.struck = Some(Instant::now());
        player.story.hunt.shots += 1;
        if player.story.hunt.shots > SHOTS {
            log_info!(LOG, "{name}: no blow comes to {}, who stands at peace: leaving it", prey.name);
            player.story.hunt.left_for_good.insert(prey.name.clone());
            player.story.hunt.prey = None;
            return Ok(Some(Step::Acted("left prey no blow comes to".into())));
        }
        log_info!(LOG, "{name}: {} stands at peace: the party strikes first (blow {})", prey.name, player.story.hunt.shots);
        match RANGED.iter().copied().find(|s| player.bridge.has_spell(who, s).unwrap_or(false)).filter(|_| player.story.hunt.shots < SHOTS) {
            Some(spell) => player.bridge.use_spell(who, spell, &prey.name)?,
            None => player.bridge.attack(who, &prey.name)?,
        };
    } else if player.story.hunt.shots < SHOTS && travel::reachable(player, who, &prey.name)? {
        // (One in hiding takes no blow, ordered again and again: it is walked up to every other time, which draws it out. The kuo-toa in ambush at the
        // fisherman's hut were "attacked" nine times in a row from ten metres off, and the hunt given up, 2026-12-23.)
        player.story.hunt.shots += 1;
        if player.story.hunt.shots % 2 == 1 || !travel::hop(player, who, &prey.name, name)? {
            log_info!(LOG, "{name}: attacking {}", prey.name);
            player.bridge.attack(who, &prey.name)?;
        }
    } else if let Some(step) = shoot(player, who, &prey, name)? {
        return Ok(Some(step));
    } else {
        travel::hop(player, who, &prey.name, name)?;
    }
    Ok(Some(Step::Acted(format!("hunting {}", prey.name))))
}

#[cfg(test)]
/// Whether a party of these levels and hit points (both summed) can be expected to beat a group of enemies (each
/// one's level and hit points): the rounds the party needs to strike the group down (what each enemy costs to fell,
/// against what the party strikes for in a round), what the group strikes for meanwhile (less and less as its
/// members fall), and whether the party has the life to take that with some to spare.
pub fn beatable(party: (i64, i64), foes: &[(i64, i64)]) -> bool {
    beatable_staking(party, foes, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy of some level and hit points at some spot.
    fn enemy(name: &str, level: i64, hp: i64, x: f64) -> Sighting {
        Sighting { name: name.into(), enemy: true, dead: false, level, hp, at: Some([x, 0.0, 0.0]) }
    }

    #[test]
    fn the_sleepers_on_the_goblins_roof_are_never_gone_to() {
        let sleeper = "S_GOB_Festivities_GoblinSleeper_00_3c59b547-7807-43cb-aad4-426467636dd1";
        let h = Hunt { sightings: vec![enemy(sleeper, 2, 8, 0.0), enemy("S_GOB_Goblin_Warrior_001", 2, 12, 30.0)], ..Default::default() };
        assert_eq!(h.choose([0.0; 3], 6, (24, 200), &BTreeSet::new()).map(|s| s.name), Some("S_GOB_Goblin_Warrior_001".to_string()));
    }

    #[test]
    fn the_dens_creatures_are_enemies_though_never_hunted() {
        let h = Hunt {
            sightings: vec![enemy("S_FOR_Bottomless_SpiderQueen", 5, 90, 0.0), enemy("S_WYR_KillDirectorGortash_GortashsBodyguard_007", 5, 90, 5.0), enemy("S_Gnoll", 2, 15, 50.0)],
            ..Default::default()
        };
        let dead = BTreeSet::new();
        assert_eq!(h.alive(&dead).len(), 1, "the queen is never hunted, nor Gortash's guard");
        assert_eq!(h.foes(&dead).len(), 3, "but they are a danger to keep clear of");
    }

    #[test]
    fn the_lairs_are_prey_only_for_the_hunt_sent_among_them() {
        let sightings = vec![
            enemy("S_MOO_FlyingGhoul_000_6a6a2784-47b0-4838-bc6a-31288ac99158", 5, 30, 0.0),
            enemy("S_COL_Barracks_SkullLasher_001_78fe0419", 5, 40, 5.0),
            enemy("S_COL_ShowdownIntDev_01_1d5e1f55", 5, 30, 7.0),
            enemy("S_FOR_Bottomless_SpiderQueen", 5, 90, 9.0),
        ];
        let dead = BTreeSet::new();
        let kept_out = Hunt { sightings: sightings.clone(), ..Default::default() };
        assert!(kept_out.alive(&dead).is_empty(), "no other hunt goes among the towers' and the colony's own");
        let sent = Hunt { lairs: true, sightings, ..Default::default() };
        assert_eq!(sent.alive(&dead).len(), 2, "the lairs' ghoul and lasher are prey, the spiders' queen and the showdown's devourer never");
    }

    #[test]
    fn the_goblins_are_wiped_out_however_far_beneath_the_party_they_are() {
        let h = Hunt { sightings: vec![enemy("S_GOB_Goblin_Warrior_001", 2, 12, 0.0), enemy("S_GOB_Goblin_Archer_002", 2, 10, 4.0), enemy("S_Gnoll_far_beneath", 2, 12, 300.0)], ..Default::default() };
        let (host_level, party, dead) = (7, (28, 280), BTreeSet::new());
        let fair = h.fair_ones(host_level, party, &dead, 1.0);
        assert_eq!(fair.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["S_GOB_Goblin_Warrior_001", "S_GOB_Goblin_Archer_002"], "the camp's goblins are prey, a lone gnoll of level 2 is not");
    }

    #[test]
    fn none_turned_to_stone_is_hunted() {
        let h = Hunt { dens: true, sightings: vec![enemy("S_UND_PetrifiedDrow_003_7d816c9b-2274-423f-bc81-7e1e4a889e12", 4, 22, 0.0), enemy("S_UND_Duergar", 4, 30, 10.0)], ..Default::default() };
        let alive = h.alive(&BTreeSet::new());
        assert_eq!(alive.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["S_UND_Duergar"]);
    }

    #[test]
    fn where_the_party_fell_is_kept_clear_of_until_it_is_stronger() {
        let mut h = Hunt::default();
        h.fell_at([10.0, 0.0, 10.0], 3, "WLD_Main_A");
        h.fell_at([12.0, 0.0, 10.0], 3, "WLD_Main_A");
        assert_eq!(h.deathly(3, "WLD_Main_A").count(), 1, "one place, once");
        assert_eq!(h.deathly(4, "WLD_Main_A").count(), 0, "stronger now");
        h.fell_at([200.0, 0.0, 10.0], 4, "WLD_Main_A");
        assert_eq!(h.deathly(4, "WLD_Main_A").collect::<Vec<_>>(), vec![[200.0, 0.0, 10.0]]);
        assert_eq!(h.deathly(4, "SCL_Main_A").count(), 0, "another land's ground under the same numbers");
        h.fell_at([200.0, 0.0, 10.0], 4, "SCL_Main_A");
        assert_eq!(h.deathly(4, "SCL_Main_A").count(), 1, "and its own fall there");
    }

    #[test]
    fn the_nearest_group_the_party_can_beat_is_hunted() {
        let mut h = Hunt {
            sightings: vec![
                enemy("S_Gnoll_1", 4, 15, 50.0),
                enemy("S_Gnoll_2", 4, 15, 52.0),
                enemy("S_Bugbear", 3, 20, 120.0),
                enemy("S_Devourer_1", 1, 8, 300.0),
                enemy("S_Devourer_2", 1, 8, 302.0),
                enemy("S_UND_Boar", 1, 5, 10.0),
                enemy("S_GOB_Guard", 1, 5, 11.0),
                enemy("S_Ogre", 6, 10, 20.0),
            ],
            ..Default::default()
        };
        let dead = BTreeSet::new();
        // A party of two of level 2 (40 hit points): the gnolls are fair prey though two levels above; the Underdark
        // and the goblin camp are out of reach, the ogre too high.
        assert_eq!(h.choose([0.0; 3], 2, (4, 40), &dead).map(|s| s.name), Some("S_Gnoll_1".into()));
        // Two of level 1 with 30 hit points between them leave the gnolls for the bugbear.
        assert_eq!(h.choose([0.0; 3], 1, (2, 30), &dead).map(|s| s.name), Some("S_Bugbear".into()));
        h.prey = Some("S_Bugbear".into());
        h.fell();
        assert_eq!(h.choose([0.0; 3], 1, (2, 30), &dead).map(|s| s.name), Some("S_Devourer_1".into()));
        assert_eq!(h.choose([0.0; 3], 1, (1, 6), &dead), None, "one of that little life takes on no pair");
        // A party of level 4 walks to no pair of level 1; with one of its own level among them it does.
        assert_eq!(h.choose([300.0, 0.0, 0.0], 4, (16, 280), &dead).map(|s| s.name), Some("S_Gnoll_2".into()), "not the devourers it stands by");
        // (A hunt sent among the dens takes the Underdark's boar too, where it is worth the walk: not this one of level 1.)
        h.dens = true;
        assert!(h.alive(&dead).iter().any(|s| s.name == "S_UND_Boar"));
        h.dens = false;
        assert!(!h.alive(&dead).iter().any(|s| s.name == "S_UND_Boar"));
        // (Nor does one of level 7 to the bugbear of level 3; the gnolls of level 4 are worth its walk.)
        assert_eq!(h.choose([120.0, 0.0, 0.0], 7, (28, 400), &dead).map(|s| s.name), Some("S_Gnoll_2".into()), "level 4 is always worth a walk");
        // The prey chosen is kept while it stands, though another is nearer now; not once it is dead or found out
        // of reach.
        h.prey = Some("S_Devourer_1".into());
        assert_eq!(h.choose([50.0, 0.0, 0.0], 2, (4, 40), &dead).map(|s| s.name), Some("S_Gnoll_1".into()));
        assert_eq!(h.kept(2, (4, 40), &dead).map(|s| s.name), Some("S_Devourer_1".into()));
        assert_eq!(h.kept(2, (4, 40), &BTreeSet::from(["S_Devourer_1".to_string()])), None);
        h.unreachable.insert("S_Devourer_1".into());
        assert_eq!(h.kept(2, (4, 40), &dead), None);
    }

    #[test]
    fn a_fight_is_weighed_by_its_rounds_and_its_blows() {
        // The party as it stood before the Mountain Pass: four of level 3, 213 hit points between them.
        let party = (12, 213);
        // The gnoll pack on the road (a flind of 59 hit points, five gnolls, two hyenas): some four rounds.
        let gnolls = [(5, 59), (4, 14), (4, 12), (4, 14), (4, 15), (4, 8), (1, 8), (1, 8)];
        assert!(beatable(party, &gnolls));
        // The undead at the pass's foot (a ghast, four ghouls, two giant skeletons) felled that party every time.
        let undead = [(6, 37), (3, 22), (3, 22), (3, 22), (3, 22), (6, 49), (6, 49)];
        assert!(!beatable(party, &undead));
        // The crèche's two guards at the monastery's door are fair prey; five hook horrors are not.
        assert!(beatable(party, &[(5, 22), (5, 28)]));
        assert!(!beatable(party, &[(4, 52), (4, 52), (4, 52), (4, 52), (5, 22)]));
        // A party two levels on takes the undead on.
        assert!(beatable((20, 330), &undead));
        // The monastery's twelve drunk kobolds are a fight for a party with nothing safer left.
        let kobolds: Vec<(i64, i64)> = (0..12).map(|_| (5, 8)).collect();
        assert!(!beatable(party, &kobolds) && beatable_staking(party, &kobolds, BOLD) && !beatable_staking(party, &undead, BOLD));
        // A swarm costs a blow each, however weak its members.
        let swarm: Vec<(i64, i64)> = (0..20).map(|_| (1, 2)).collect();
        assert!(!beatable((4, 40), &swarm) && beatable(party, &swarm[..8]));
    }
}
