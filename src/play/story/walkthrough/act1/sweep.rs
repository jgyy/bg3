//! The sweep of the first act's side matters the party makes back in its lands for experience: which of them is taken up next (the nearest), and the count of how each stands.

use std::time::Duration;

use super::super::ending::BRAIN_RULED;
use super::super::progress::{act_of, done, open};
use super::super::{Goal, Objective, MAIN_LINE};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::story::host;
use crate::play::Player;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.story");

/// Which of the `candidates` (their places in the line, and the objectives) is taken up: the one the party is at already, else the one whose place lies nearest the host (the first of
/// the line where none is placed).
pub(in crate::play::story::walkthrough) fn nearest_step(player: &mut Player, host: &str, candidates: &[(usize, &'static Objective)]) -> Result<(usize, &'static Objective), BridgeError> {
    // (The Blighted Village's hunt before everything else, then the spiders' depths under it: the experience is in the fighting, not in the walking from one errand
    // to the next.)
    if let Some(first) = FIRST.iter().find_map(|name| candidates.iter().find(|(_, o)| o.name == *name)) {
        return Ok(*first);
    }
    if let Some(current) = player.story.current() {
        if let Some(same) = candidates.iter().find(|(_, o)| o.name == current.name) {
            return Ok(*same);
        }
    }
    let from = player.bridge.position(host)?;
    let mut best = candidates[0];
    let mut best_far = f64::MAX;
    for &(i, o) in candidates {
        let at = match crate::play::story::target(&o.goal) {
            Some(target) => player.bridge.position(target)?,
            None => None,
        };
        let far = match (from, at) {
            (Some(a), Some(b)) => crate::bridge::osi::flat_distance(a, b),
            _ => f64::MAX / 2.0,
        };
        if far < best_far - 1.0 {
            (best, best_far) = ((i, o), far);
        }
    }
    Ok(best)
}

/// What the sweep takes up before anything else, in this order, where it can be taken up: the hunt of the spiders' depths under the Blighted Village while the party
/// stands in them, the village's own hunt, and the ways down the village's well.
pub(in crate::play::story::walkthrough) const FIRST: [&str; 4] = [super::after::DEPTHS_HUNT, super::after::BLIGHTED_HUNT, super::after::DOWN_THE_WELL, super::after::DOWN_AGAIN];

/// Those of the Blighted Village who stand at peace with a party the goblins took for one of their own (the ambush at its gate, the apothecary's and the
/// windmill's goblins, the ogres of the ruined school, the pair in the barn): no enemies as the game tells it, and prey all the same for the hunt sent to
/// clear the village, which strikes the first blow (the user, 2026-12-20: "now its paused at blighted village, kill all goblins there at least"; the hunt had
/// seen "0 enemies alive" there, pass after pass).
const VILLAGE_AT_PEACE: [&str; 6] = ["S_FOR_Ambush_", "S_FOR_ApothecaryGoblin_", "S_FOR_GnomeGoblin", "S_FOR_SchoolOgre", "S_FOR_OgreMate_", "S_FOR_SleepingBugbear_"];
/// The githyanki of the crèche under the monastery who bear arms: its guards and checkpoints, the captain with her guard, beasts and squad, the Inquisitor
/// with his officers, the healer and her ambush (Act1b_CRE_*.txt). At peace with the party until it crosses them, and prey of the pass's hunts for a party
/// back for experience (the user, 2026-12-20: "the creche questline not completed, at least kill the gith and complete questlines since they wont be allies
/// anyway"; the crèche's hunt had seen "0 enemies alive" among them, journey after journey).
const CRECHE_AT_PEACE: [&str; 13] = [
    "S_CRE_CrecheGuard",
    "S_CRE_MainCheckpoint",
    "S_CRE_HiddenCheckpoint",
    "S_CRE_GithGuardMonastery",
    "S_CRE_CaptainGuard",
    "S_CRE_CaptainsBeast",
    "S_CRE_CaptainOfficeSquad",
    "S_CRE_CrecheCaptain",
    "S_CRE_SecurityOfficer",
    "S_CRE_IntelligenceOfficer",
    "S_CRE_Templar",
    "S_CRE_Doctor",
    "S_CRE_InfirmaryAmbushGuard",
];
/// Those of the crèche no hunt goes after, whatever the crèche has turned to: its children and their teacher, its trader and the eggs' keeper.
const SPARED: [&str; 10] = [
    "S_CRE_GithBoy",
    "S_CRE_Student",
    "S_CRE_CrecheKid",
    "S_CRE_MageHandKid",
    "S_CRE_PortraitKid",
    "S_CRE_CorridorTeenager",
    "S_CRE_CrecheTeenager",
    "S_CRE_Teacher",
    "S_CRE_Quartermistress",
    "S_CRE_Caretaker",
];
/// The hunts of the Mountain Pass, whose prey the crèche's githyanki are.
const PASS_HUNTS: [&str; 3] = [super::CRECHE_HUNT, "gain experience in the Mountain Pass", "hunt down what is left in the Mountain Pass"];
/// The talk the crèche's captain is spared for, while it is still to be had: shown the artefact, she lowers the barrier before the Inquisitor's halls.
const CAPTAIN_FIRST: &str = "show the crèche's captain the artefact the party carries";
/// The hunts that begin with a journey by the map to their ground, where the party is far from it: the Blighted Village's and the crèche's (no walk leads
/// from the monastery's waypoint into the crèche's halls, a land away on the map).
/// (And the goblins' temple's: from the camp before it no walk is looked for as far as its halls, and its last ten were left as out of reach, 2026-12-28.)
pub(crate) const BY_MAP: [&str; 5] = [super::after::BLIGHTED_HUNT, super::CRECHE_HUNT, super::side::inquisitor::TURNED_HUNT, super::fights::unfought::CAMP_LEFT, super::fights::unfought::TEMPLE_LEFT];

/// Whether `prey` stands at peace with the party and is hunted by one of the first act's hunts all the same.
pub(crate) fn at_peace(prey: &str) -> bool {
    VILLAGE_AT_PEACE.iter().chain(CRECHE_AT_PEACE.iter()).any(|p| prey.starts_with(p))
}

/// Whether no hunt goes after `prey` in the campaign of `lead`.
pub(crate) fn spared(prey: &str, lead: super::super::city::urge::Lead) -> bool {
    SPARED.iter().any(|p| prey.starts_with(p)) || super::super::questing::spares(lead, prey)
}

/// Those at peace with the party whom the hunt named `hunt` goes after now (a part of the name of each): the Blighted Village's for its own hunt, the
/// crèche's githyanki for the pass's, but not while their captain's talk is open (it is had first, and the hunt comes back for them).
pub(crate) fn prey_at_peace(player: &mut Player, hunt: &str) -> Result<&'static [&'static str], BridgeError> {
    if hunt == super::after::BLIGHTED_HUNT {
        return Ok(&VILLAGE_AT_PEACE);
    }
    // (A crèche at war with the party has no ground left to warn it off: two bands of warriors were left standing for the warning of a guard who was dead by then, 2026-12-29.)
    if hunt == super::side::inquisitor::TURNED_HUNT {
        player.story.explore.warned.lift("CRE_Main_A");
    }
    // (Only by the party that is back there from the second act: on its first visit the crèche is gone through in peace.)
    if !PASS_HUNTS.contains(&hunt) || !super::super::progress::revisiting(player, "CRE_Main_A") {
        return Ok(&[]);
    }
    let Some(host) = host(player)? else { return Ok(&[]) };
    for o in MAIN_LINE.iter().filter(|o| o.name == CAPTAIN_FIRST) {
        let left = player.story.given_up.contains_key(o.name) || player.story.fruitless.contains_key(o.name);
        if !left && !done(player, &host, o.level, o)? && open(player, &host, o.level, o)? {
            return Ok(&[]);
        }
    }
    Ok(&CRECHE_AT_PEACE)
}

/// Whether what the step `o` is taken back for is the party's own doing now: a step of the Mountain Pass once the party is back there from the second act, the
/// crèche's githyanki its prey. (The fight with the captain, a loss on the first visit, is sought on this one: held to be one still, it would have had the save
/// from before it loaded as soon as a step of the Blood of Lathander was taken up.) So is the brain claimed by the Dark Urge that has taken its father's gift: it is what
/// that campaign ends in, and the save from before it is not loaded. So is the road the tieflings take after their feast where Karlach was won over at it.
pub(crate) fn fought_out(player: &Player, o: &Objective) -> bool {
    o.level == "CRE_Main_A" && super::super::progress::revisiting(player, o.level) || player.story.lead.accepted && o.undo.contains(&BRAIN_RULED) || super::super::urge::feasted(player, o)
}

/// Takes up again, as a run begins, the first act's hunts given up before the hunts were last mended: given up by the code of before (the Blighted Village's over one
/// goblin no blow was struck at), they are gone through once more by the party that is back there for experience.
pub(crate) fn hunts_mended(player: &mut Player) {
    for o in MAIN_LINE.iter().filter(|o| act_of(o.level) == 1 && o.goal == Goal::Hunt) {
        if player.story.given_up.get(o.name).is_some_and(|(_, at)| *at < super::super::progress::MENDED_AT) {
            player.story.given_up.remove(o.name);
        }
    }
    for name in STEPS_MENDED.0 {
        if player.story.given_up.get(name).is_some_and(|(_, at)| *at < STEPS_MENDED.1) {
            player.story.given_up.remove(name);
        }
    }
}

/// The steps mended since the hunts were, and when (seconds of the calendar): given up before then, each is taken up once more, alone (every other step given
/// up meanwhile stays so: gone through again one after the other for nothing, they were "looping back and forth", the user, 2026-12-20). The cave-in over
/// Nere: its second bomb is fetched from the camp, the gnomes warned off with one and the other thrown from afar.
const STEPS_MENDED: ([&str; 1], u64) = (["break the cave-in over Nere"], 1_797_768_982);

/// The key the last count of the first act's steps is kept under, and how often they are counted.
pub(in crate::play::story::walkthrough) const ACCOUNTED: &str = "the first act's steps counted";
/// How often the first act's steps are counted while the party is back there for experience.
pub(in crate::play::story::walkthrough) const ACCOUNT_EVERY: Duration = Duration::from_secs(20 * 60);

/// What the quest steps of the first and the second act stand at, one line of the log for each state: open (nothing in their way: they are taken up), waiting for what
/// they need, given up, or marked fruitless. (The second act's are the side matters only: the main story's steps ahead wait on their own.) The journey back for
/// experience names no step it takes up, and the party walked the lands with every quest left undone, 2026-12-20: "still wasting time roaming, i want quest all
/// finish on act 1": this says which stand in the way, and why.
pub(crate) fn account_for_act_one(player: &mut Player) -> Result<(), BridgeError> {
    let Some(host) = host(player)? else { return Ok(()) };
    for act in [1, 2] {
        let mut states: std::collections::BTreeMap<&str, Vec<&str>> = std::collections::BTreeMap::new();
        for o in MAIN_LINE.iter().filter(|o| act_of(o.level) == act && (act == 1 || o.optional) && !matches!(o.goal, Goal::Explore | Goal::Hunt | Goal::Shop(_) | Goal::Prizes | Goal::Travel(_))) {
            if done(player, &host, o.level, o)? {
                continue;
            }
            let state = if player.story.fruitless.contains_key(o.name) {
                "fruitless"
            } else if player.story.given_up.contains_key(o.name) {
                "given up"
            } else if open(player, &host, o.level, o)? {
                "open"
            } else {
                "waiting for what they need"
            };
            states.entry(state).or_default().push(o.name);
        }
        for (state, names) in states {
            log_info!(LOG, "act {act}'s steps {state} ({}): {}", names.len(), names.iter().take(40).copied().collect::<Vec<_>>().join("; "));
        }
    }
    Ok(())
}
