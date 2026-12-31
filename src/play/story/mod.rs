//! The walkthrough: what the story needs next, and how to get there.
//!
//! The objectives are in [`walkthrough`]; the walking is [`travel`]'s. The player pursues the first objective of the level it is in that is
//! not done: it orders the host to use the item (the engine walks there first), or walks up to the character and asks
//! them to talk, and re-orders as soon as a walk ends until the objective is done. Dialogs and fights on the way are
//! handled by the player's other parts. A host that gets no nearer for a while tries every way afresh (it never
//! teleports: a player cannot), and an objective pursued for far too long is given up. When every objective of the
//! level is done or given up, the one given up longest ago is taken up again: the bot never stands about.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

pub mod chart;
pub(crate) mod company;
pub mod explore;
pub mod gear;
pub(crate) mod guide;
pub mod hunt;
pub mod levels;
pub mod loot;
mod orders;
pub mod path;
pub(crate) mod pocket;
mod roster;
pub mod shrines;
mod sides;
mod strikes;
mod talk;
pub mod travel;
pub mod upkeep;
pub mod walkthrough;
pub mod waypoint;

pub use super::party::party;
pub(crate) use orders::at_speed;
pub(crate) use strikes::{bombs_owed, BOMB_KIND};

use super::{Player, Step};
use crate::bridge::osi::{flat_distance, same};
use crate::bridge::ui::Screen;
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::dialog::checks::{guidance, GUIDANCE};
use crate::{log_debug, log_info, log_warning};
use walkthrough::interlude;
use walkthrough::progress::done;
use walkthrough::{Done, Goal, Ground, Objective};

pub use orders::order;
pub use walkthrough::progress::{fought_for, match_the_fight, objective_now, recall};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.story");

/// The action by which a character hides, and the status of one who is hidden.
const HIDE: &str = "Shout_Hide";
/// The status of a character who is hidden.
const SNEAKING: &str = "SNEAKING";
/// The statuses of a character nobody sees (by a spell, by a potion).
pub(crate) const INVISIBLE: [&str; 4] = ["INVISIBLE", "INVISIBILITY", "POTION_OF_INVISIBILITY", "CLOAK_OF_SHADOWS"];
/// The spell that veils its caster and those near it (their hiding is all but sure).
const VEIL: &str = "Shout_PassWithoutTrace";
/// The status of one the veil covers, and of the veil's caster.
const VEILED: &str = "PASS_WITHOUT_TRACE";
/// The status of the veil's caster.
const VEIL_AURA: &str = "PASS_WITHOUT_TRACE_AURA";
/// How far from the host one of the party is somewhere else, in metres.
const ELSEWHERE: f64 = 200.0;
/// The potion of invisibility.
const INVISIBILITY_POTION: &str = "CONS_Potion_Invisible_A_809d5026-4896-4b3a-986e-95da58da77e2";
/// How often at most the host is told to drink a potion of invisibility before it hides instead.
const DRINKS: u32 = 3;
/// How often at most the host is told to hide.
const HIDE_EVERY: Duration = Duration::from_secs(3);
/// How long after one order the next of an objective there is no moment to lose over is given.
const HURRIED: Duration = Duration::from_millis(1500);
/// How long an objective past watchers waits for them to look away before the light is crossed, and the Soft-Step trial's (a Stealth check of 10, bg3.wiki).
const BOLD_AFTER: (Duration, Duration) = (Duration::from_secs(3 * 60), Duration::from_secs(45));
/// How far short of its target the map's way ends when no walk leads there from where the host stands.
const CUT_OFF: f64 = 80.0;
/// How often the map is asked whether a walk leads to the objective's target at all.
const CUT_OFF_EVERY: Duration = Duration::from_secs(20);
/// How long an objective given up stays given up across runs of the bot, and a side matter: its walk there and its
/// failure are not paid for again at every restart (once nothing else of its level is left it is taken up again anyway).
const GIVEN_UP_KEPT: (Duration, Duration) = (Duration::from_secs(2 * 3600), Duration::from_secs(48 * 3600));
/// How near a spot the host stands to be taken to stand there still (metres).
const STOOD_NEAR: f64 = 3.0;
/// How often it is looked whether the burning inn holds the party.
const INN_LOOK: Duration = Duration::from_secs(3);
/// How long the host may stand so, an order under way, before the objective is given up (a side matter, or what the exploring goes to: that one thing is left).
const STOOD_FOR: Duration = Duration::from_secs(15);
/// How long a needed step may see the host stand so (an order under way), before it is given up.
const STOOD_LONG: Duration = Duration::from_secs(300);
/// How long the host's standing may go unlooked at and still be one stand (the storming of Moonrise was given up as its
/// lost fight's save was loaded: the host stood where it had when the fight began, five minutes before).
const STOOD_GAP: Duration = Duration::from_secs(20);
/// How long the host waits for the party to be together before it goes on without waiting (long: the party stays together,
/// and this is for a companion who cannot be got back, never for one who is slow).
const GATHER_PATIENCE: Duration = Duration::from_secs(4 * 60);
/// How long the host waits for a companion no walk leads back to, where no travel is to be had either (the Shadowfell).
const NO_WAY_PATIENCE: Duration = Duration::from_secs(45);
/// How long it goes on for, before it waits for the party again.
const GATHER_HOLD: Duration = Duration::from_secs(3 * 60);
/// How often the party is seen to (rests, loot, stragglers) while the host walks.
const SEE_TO_EVERY: Duration = Duration::from_secs(6);
/// How far from a character the host may ask them to talk at most, where no walk leads nearer (a caged or perched character is a few metres off the ground).
pub(crate) const TALK_RANGE: f64 = 6.5;
/// How close the host walks to a character before asking them to talk, as a player's character walks up to whom the player clicks.
pub(crate) const TALK_NEAR: f64 = 3.0;
/// How close a character walks to an item before using it or taking it.
const USE_NEAR: f64 = 2.5;

/// How near the target of an objective that leads into a hard fight the game is saved.
const DOOR: f64 = 45.0;
/// The null GUID (the owner of global flags).
pub(crate) const NULL_GUID: &str = "NULL_00000000-0000-0000-0000-000000000000";
/// What a journey by the map that only gathers the party is made for (the waypoints tried for it are kept under it).
const GATHERING: &str = "the party's gathering";
/// How near a companion met before must be to be asked to come along again (rather than met afresh).
const REJOIN: f64 = 40.0;
/// How far from an item a character may use it at most, where no walk leads nearer (a lever on a wall, one on a platform's own floor).
const USE_RANGE: f64 = 6.0;
/// How long one use of a sequence is given before the next.
const SEQUENCE_STEP: Duration = Duration::from_secs(4);
/// How long after the last use of a sequence it is begun again, the objective not being done.
const SEQUENCE_AGAIN: Duration = Duration::from_secs(15);
/// How long the guidance is given to be cast before the one guided tries.
const GUIDANCE_TIME: Duration = Duration::from_secs(3);
/// How long one party member's try at something is given before the next member's.
const TRY_STEP: Duration = Duration::from_secs(8);
/// How far from an item, or from what holds it, the character may take it at most, where no walk leads nearer.
const TAKE_RANGE: f64 = 4.0;
/// How close the character walks before attacking an object (a cantrip reaches 18 m).
const ATTACK_RANGE: f64 = 15.0;

/// How near the enemy it walks up to a party casts what its objective wants cast before the fight.
const WARD_RANGE: f64 = 48.0;
/// In an objective's list of those kept alive: the party's own leader.
pub const HOST: &str = "host";
/// Ranged cantrips that can hit an object out of reach, best first (force first: fire did nothing to a barrel at the burning inn, 2026-12-17).
pub(crate) const RANGED_CANTRIPS: [&str; 4] = ["Projectile_EldritchBlast", "Projectile_RayOfFrost", "Projectile_FireBolt", "Target_SacredFlame"];

/// Answers no objective wants: they start a fight, end a conversation that may matter, or open a screen that asks for something the bot has not chosen (Gale asking for a magic item out of the packs).
const ALWAYS_AVOID: &[&str] = &[
    "[attack]",
    "no one's forcing you",
    "attack them",
    "prepare to attack",
    "attack him",
    "attack her",
    "draw your weapon",
    "kill",
    "find what you need yourself",
    // (The githyanki patrol at the bridge kills whoever owns to the tadpole, and wants the artefact.)
    "silent command to lae'zel: 'truth'",
    "you're looking for this",
];
/// Answers every objective wants: Gale given the magic artefact he asks for (refused over and over he leaves the party for good), and peace made between companions who have come to blows.
const ALWAYS_PREFER: &[&str] = &[
    "give gale a magic artefact",
    "no sense in us fighting",
    "before you do something you'll regret",
    "stand down, lae'zel",
    "stand down, shadowheart",
    "you don't have to do this",
    // (A companion upset with the party: made up with, never shown the door.)
    "sorry, i should have listened to you",
    // (The githyanki patrol at the bridge: talked past, without a fight the party would lose.)
    "'play along'",
    // (The tadpoles' powers are used, as the player asked on 2026-12-13: whoever asks is told so.)
    "use every means at our disposal",
    // (A companion to be recruited, asked: Halsin, Jaheira, Minthara, Minsc.)
    "join us",
    "join me",
    "join the party",
    "come with us",
];

/// The walkthrough's progress.
#[derive(Debug, Clone, Default)]
pub struct Story {
    /// the answers last offered and which were picked from them
    pub menu: Option<crate::play::dialog::Menu>,
    /// the conversations taken back for having nothing left but jail or blows (kept through a load)
    pub(crate) dead_ends: std::collections::BTreeSet<String>,
    /// the line a conversation shows without answers
    pub line: Option<crate::play::dialog::Line>,
    /// when a dialog line was last skipped
    pub last_skip: Option<Instant>,
    /// the objective pursued now, and since when
    current: Option<(&'static str, Instant)>,
    /// the objective pursued before that one
    previous: Option<&'static str>,
    /// an objective before the one pursued found not done again, and since when (see `walkthrough::progress::held_back`)
    pub(crate) reopened: Option<(&'static str, Instant)>,
    /// what a fight goes on for once the objective pursued is done: of which one, which, and when found
    pub(crate) fought_next: Option<(&'static str, Option<&'static Objective>, Instant)>,
    /// when the fight under way was last matched with the objective whose enemies are in it
    pub(crate) matched: Option<Instant>,
    /// which of the games loaded since the bot began the objective pursued was found in
    pub(crate) known_in: i64,
    /// when the last order was given
    last_order: Option<Instant>,
    /// the objective whose item was used last, and how many times running (an optional one no use brings about is left)
    uses: (&'static str, u32),
    /// when the objective's item was last used
    used_at: Option<Instant>,
    /// the step through the mists ordered last over a gap: who, the spell, what it cost, the spell as ordered, and the newest event read then
    mists: Option<(String, &'static str, crate::play::combat::budget::Cost, String, i64)>,
    /// the objective whose item, one the story answers to once, was used and whose use is not seen out yet (see [`strikes::once_over`])
    once: Option<&'static str>,
    /// the casts from afar at things (see [`strikes::shoot`])
    pub(crate) shot: strikes::Shot,
    /// since when the party gathers before a wall that opens for a moment (see [`strikes`])
    gathers_since: Option<Instant>,
    /// the talks asked for of an objective: its name and how many
    pub(crate) talks: (&'static str, u32),
    /// when the objective's talk was last asked for
    pub(crate) asked_to_talk: Option<Instant>,
    /// who of the party had Cull the Weak turned off by the non-lethal blows' toggle (the same group), to have it turned on again
    pub(crate) culls_off: Vec<String>,
    /// what was handed last to the one best at what it is rolled with, and to whom (see `travel::to_the_ablest`)
    pub(crate) handed: Option<(String, String)>,
    /// the stand by the objective's target (see `orders::stalled`)
    stand: orders::Stand,
    /// objectives given up, and when (as the bot's clock tells it, and as the calendar does: the second is kept across runs)
    given_up: BTreeMap<&'static str, (Instant, u64)>,
    /// those of them that nothing came of (see `walkthrough::progress`), and when that was first found
    fruitless: BTreeMap<&'static str, u64>,
    /// the side matters done by coming to a place, once the party came to it, and when (see `walkthrough::gone`)
    came_to: BTreeMap<&'static str, u64>,
    /// the host character (GUID), once known
    pub(crate) host: Option<String>,
    /// what is known of it as the campaign's lead (see `walkthrough::urge`)
    pub(crate) lead: walkthrough::urge::Lead,
    /// when a dialog was last seen running (a companion joins a moment after their dialog ends)
    pub dialog_seen: Option<Instant>,
    /// the party's upkeep (levels, rests)
    pub upkeep: upkeep::Upkeep,
    /// the level-ups under way
    pub levels: levels::Levels,
    /// who has something to say
    pub talkers: crate::play::talkers::Talkers,
    /// when an artefact was last taken to hand, to be given
    pub readied: Option<Instant>,
    /// the conversation last left, how many times in a row, and when
    pub left: Option<((i64, String), u32, Instant)>,
    /// where conversations turned the party back again and again, and when: kept clear of for a while
    pub turned: Vec<(crate::bridge::osi::Pos, Instant)>,
    /// where the place itself harmed the party out of a fight (turrets, beams, gas), and when: no way goes through there for a long while
    pub harmed: Vec<(crate::bridge::osi::Pos, Instant)>,
    /// the ground that hurts whoever treads on it now
    pub(crate) ground: travel::harm::Ground,
    /// the lava about the party
    pub(crate) lava: travel::harm::lava::Lava,

    /// Gale's hunger for magic, and what was done about it
    pub(crate) hunger: crate::play::hunger::Hunger,
    /// the tadpoles found, and their spending in the Illithid Powers screen
    pub(crate) tadpoles: crate::play::menus::tadpoles::Tadpoles,
    /// the hunt for experience
    pub hunt: hunt::Hunt,
    /// the exploring of levels
    pub explore: explore::Explorer,
    /// the bodies to loot
    pub loot: loot::Loot,
    /// the armour the party wears
    pub gear: gear::Gear,
    /// where the level's waypoint shrines stand
    pub shrines: shrines::Shrines,
    /// the items of a sequence used so far: the objective, how many, and when the last was used
    sequence: Option<(&'static str, usize, Instant)>,
    /// the party as last asked of the game, and when (asked afresh after a moment: each question costs a tick of
    /// the story's thread, and the party is asked about many times a step)
    pub(crate) party: Option<(Instant, Vec<String>)>,
    /// fast travel (by the map's waypoints)
    pub waypoints: waypoint::Waypoints,
    /// the answers an errand under way looks for in dialogs (a companion to raise: Withers' resurrection)
    pub errand: Option<&'static [&'static str]>,
    /// the wards cast (or found beyond the party's means) for the objective pursued: the objective, the spell, on whom
    pub(crate) warded: Vec<(&'static str, &'static str, &'static str)>,
    /// when the party was last seen to (rests, loot, stragglers) on its way
    seen_to: Option<Instant>,
    /// when a platform was last sent or called (it takes a while to arrive)
    riding: Option<Instant>,
    /// since when everybody has been aboard the platform about to be sent
    boarded: Option<Instant>,
    /// when the map was last asked whether a walk leads to the objective's target at all
    cut_off: Option<Instant>,
    /// how far into the walkthrough each level's steps have been under way (the index of the farthest)
    pub(crate) furthest: std::collections::BTreeMap<&'static str, usize>,
    /// the objective and what it walks to whose way was last weighed (a walk, a journey first, or no way)
    reach_asked: Option<(&'static str, String, Option<crate::bridge::osi::Pos>)>,
    /// when the wait for the party to be together was last told in the log
    last_gathering: Option<Instant>,
    /// the gates already weighed for how far the party stands short of their level (told once)
    pub(crate) short: std::collections::BTreeSet<&'static str>,
    /// since when the host has waited for the party to be together (None: it does not wait)
    gather_since: Option<Instant>,
    /// the objective whose order is under way, where the host stood, since when, and when it was last seen to stand so (a
    /// long stand is an order that moves nobody; one not looked at for a while, a fight in between, is counted anew)
    stood: Option<(&'static str, crate::bridge::osi::Pos, Instant, Instant)>,
    /// what is done by the way, and what of it sits out for having held the party
    sides: sides::Sides,
    /// when the host last went on without waiting for the party, its patience being out
    gather_held: Option<Instant>,
    /// the check whose dice the bot is clicking, and how often it has
    pub(crate) rolling: Option<String>,
    /// how often the dice of that check were clicked
    pub(crate) rolls: u32,
    /// which measure of the screen the clicks on the dice are given in (the one that rolled them last)
    pub(crate) click_scale: usize,
    /// when the way to camp was last asked for to fetch something out of its chest
    camp_visit: Option<Instant>,
    /// what the changes to who walks with the host remember
    roster_of: roster::Roster,
    /// whether the burning inn holds the party now (no fast travel, no journey to camp, no rest: [`walkthrough::act1::inn_holds`]), and when that was last looked at
    pub(crate) holding_inn: (bool, Option<Instant>),
    /// whether the host has come to the burning inn's inside since the game was loaded (the inn is set to burn down by it)
    inn_entered: bool,
    /// the objectives the party went to camp for, a talk with one waiting there, once each time
    camp_talks: Vec<&'static str>,
    /// what the ability checks remember: the roll's bonus deck, the checks each objective showed, the buffs cast before them
    pub(crate) boost: crate::play::dialog::checks::Checks,
    /// when the roll's window was first seen or last clicked, and how long the dice are left after it
    pub(crate) dice: Option<(Instant, std::time::Duration)>,
    /// the pocket being picked
    pub(crate) pocket: pocket::Pocket,
    /// when the host was last told to hide
    hid: Option<Instant>,
    /// how often the host was told to drink a potion of invisibility (a drink that does not take is not asked for
    /// for ever)
    drinks: u32,
    /// the objective the fight under way is fought for, as the fight last asked (a talk that ends in a fight
    /// leaves no moment between the two for the story to look)
    pub(crate) fought_for: Option<&'static str>,
    /// the objective whose hard fight the game was saved before, at its door
    saved_for: Option<&'static str>,
    /// when a party member was last given what it asked for (or the window for the gift closed with nothing to give)
    pub(crate) fed: Option<Instant>,
    /// who has been in the party beside the walkthrough's own companions (a Harper who joins for the assault, a
    /// hireling), as the game named them
    pub(crate) roster: Vec<String>,
    /// when the game was last asked who is in the party
    pub(crate) roster_asked: Option<Instant>,
}

impl Story {
    /// Leaves `time` out of what the objective pursued now has taken: a fight's time is no failing of the objective.
    pub fn excuse(&mut self, time: Duration) {
        if let Some((_, since)) = self.current.as_mut() {
            *since += time;
        }
    }

    /// Forgets what was under way (a game loaded: its orders, rests and travels are gone with the old story).
    pub fn loaded(&mut self) {
        // (What is pursued is pursued afresh: the game loaded, or started again after a crash.)
        if let Some((_, since)) = self.current.as_mut() {
            *since = Instant::now();
        }
        self.last_order = None;
        self.errand = None;
        self.roster_of = roster::Roster::default();
        self.inn_entered = false;
        self.holding_inn = (false, None);
        // (The rescue at the burning inn is tried again with every game loaded: given up in fire it was for good, the key never taken. So is a talk whose roll was taken back.)
        self.given_up.retain(|name, _| !walkthrough::act1::inn_named(name) && !walkthrough::rethrown(name));
        self.upkeep.loaded();
        self.levels.loaded();
        self.talkers.loaded();
        self.waypoints.loaded();
        self.loot.loaded();
        self.gear.loaded();
        self.sides.loaded();
        self.saved_for = None;
        self.party = None;
        self.sequence = None;
        self.riding = None;
        self.warded.clear();
        self.reach_asked = None;
        // (Nor is an answer given before the load one already given, a talk one had, or a stand before it one still going on.)
        (self.menu, self.stood, self.talks) = (None, None, ("", 0));
        self.shot.loaded();
        self.furthest.clear();
        (self.fought_next, self.matched) = (None, None);
        self.explore.loaded();
    }

    /// Gives the objective `name` up: the story goes on with what comes after it.
    pub fn give_up(&mut self, name: &'static str) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        self.given_up.insert(name, (Instant::now(), now));
    }

    /// The objectives given up, each with when (seconds of the calendar), to be kept across runs.
    pub fn given_up(&self) -> BTreeMap<String, u64> {
        self.given_up.iter().map(|(name, (_, at))| (name.to_string(), *at)).collect()
    }

    /// Takes over the objectives a run before this one gave up not long ago (a bot started again does not try at
    /// once what it just found beyond it).
    pub fn restore_given_up(&mut self, kept: &BTreeMap<String, u64>) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        for (name, at) in kept {
            let age = Duration::from_secs(now.saturating_sub(*at));
            let Some(o) = walkthrough::branches::step_named(name).filter(|o| !o.rethrown) else { continue };
            // (A journey made, a one-time objective, stays done for good: a bot started again must not set out on it afresh.)
            // (An exploring or a hunt given up is one done with, not one that failed: it is not taken up again for the hours gone by,
            // which sent the bot back over lands it had seen.)
            if age < if o.optional { GIVEN_UP_KEPT.1 } else { GIVEN_UP_KEPT.0 } || o.once || matches!(o.goal, Goal::Explore | Goal::Hunt | Goal::Shop(_) | Goal::Prizes) {
                self.given_up.insert(o.name, (Instant::now().checked_sub(age).unwrap_or_else(Instant::now), *at));
            }
        }
    }

    /// Since when that objective is pursued.
    pub(crate) fn current_since(&self) -> Option<Instant> {
        self.current.map(|(_, since)| since)
    }

    /// The objective pursued now, if any.
    pub fn current(&self) -> Option<&'static Objective> {
        let name = self.current.as_ref()?.0;
        walkthrough::branches::step_named(name)
    }

    /// The host character (GUID), once known.
    pub fn host(&self) -> Option<&str> {
        self.host.as_deref()
    }

    /// Everybody who may be in the party beside the host: the walkthrough's companions, then whoever else the game
    /// was seen to count among it.
    pub fn companions(&self) -> Vec<String> {
        let walking = super::party::walking_with(self.host().unwrap_or_default(), self.lead);
        walking.iter().map(|c| c.to_string()).chain(self.roster.iter().filter(|r| !walking.iter().any(|w| same(w, r))).cloned()).collect()
    }
}

/// The host character (the player's avatar), asked of the game once.
pub fn host(player: &mut Player) -> Result<Option<String>, BridgeError> {
    if player.story.host.is_none() {
        player.story.host = player.bridge.avatar()?;
    }
    Ok(player.story.host.clone())
}

/// The target of a goal (a hunt's changes as it goes).
pub(crate) fn target(goal: &Goal) -> Option<&'static str> {
    match *goal {
        // (One of a kind, not a thing by its name: it lies where it fell, see `loot::jars::fallen`.)
        Goal::Take(kind) if kind.starts_with('~') => None,
        Goal::Use(t)
        | Goal::UseOnce(t)
        | Goal::Talk(t)
        | Goal::Reach(t, _)
        | Goal::Stand(t, _)
        | Goal::Attack(t)
        | Goal::Cast(_, t)
        | Goal::Take(t)
        | Goal::Specimens(t)
        | Goal::TryEach(t)
        | Goal::Ride(t, _)
        | Goal::Socket(t, ..)
        | Goal::Vanish(&walkthrough::Gap { shrine: t, .. })
        | Goal::Tread(&walkthrough::Code { sign: t, .. })
        | Goal::Smith(&walkthrough::Smithy { furnace: (t, _), .. })
        | Goal::Throw(_, t, _)
        | Goal::Pocket(t, _)
        | Goal::Empty(t)
        | Goal::Aside(t)
        | Goal::Camp(t) => Some(t),
        Goal::Play(games) => games.first().and_then(|g| g.moves.first()).map(|m| m.piece),
        Goal::UseEach(items) | Goal::Shock(&walkthrough::Struck { things: items, .. }) => items.first().copied(),
        // (The first place things are laid in: journeyed to by the map where no walk leads there, as to the Abbots' stands, 184 m of air from the pass's trail, 2026-12-20.)
        Goal::Lay(things) => things.first().map(|(_, place, _)| *place),
        Goal::Hunt | Goal::Explore | Goal::Travel(_) | Goal::Nights | Goal::Shop(_) | Goal::Prizes | Goal::Busk | Goal::Forge => None,
    }
}

/// Asks the game in one go what seeing to the party is about to ask one thing at a time (who is in the party, how each member is, where, what its casters have left): the host is walking
/// meanwhile, and should not have to stand while the bot asks.
fn ask_ahead(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    use serde_json::{json, Value};
    let companions = player.story.companions();
    let mut asks: Vec<(&str, Vec<Value>)> = Vec::new();
    for c in &companions {
        asks.push(("IsPartyMember", vec![json!(c), json!(0), Value::Null]));
        asks.push(("IsDead", vec![json!(c), Value::Null]));
    }
    player.bridge.ask_ahead(&asks)?;
    let members = party(player)?;
    let mut asks: Vec<(&str, Vec<Value>)> = vec![
        ("GetHostCharacter", vec![Value::Null]),
        ("PartyGetGold", vec![json!(host), Value::Null]),
        ("GetPosition", vec![json!(host), Value::Null, Value::Null, Value::Null]),
        ("GetEquippedWeapon", vec![json!(host), Value::Null]),
    ];
    for c in &companions {
        asks.push(("IsPartyMember", vec![json!(c), json!(0), Value::Null]));
        asks.push(("IsDead", vec![json!(c), Value::Null]));
    }
    for m in &members {
        for query in ["GetHitpoints", "GetMaxHitpoints", "IsDead", "IsInForceTurnBasedMode", "IsInCombat"] {
            asks.push((query, vec![json!(m), Value::Null]));
        }
        asks.push(("GetDistanceTo", vec![json!(m), json!(host), Value::Null]));
        asks.push(("InSamePartyGroup", vec![json!(m), json!(host), Value::Null]));
        for level in 1..=4 {
            asks.push(("GetActionResourceValuePersonal", vec![json!(m), json!("SpellSlot"), json!(level), Value::Null]));
        }
    }
    player.bridge.ask_ahead(&asks)
}

/// Who of the party goes where it must not be seen: whoever knows the veil (pass without trace: it is its caster's
/// own wherever it goes), else the host.
pub(super) fn stalker(player: &mut Player, host: &str) -> Result<String, BridgeError> {
    let soft_step = player.story.current().is_some_and(|o| o.name.contains("Soft-Step"));
    // (The Soft-Step trial is walked by one: the stealthiest, Astarion, as the guides have it; the rest wait out of it.)
    if soft_step {
        for member in party(player)? {
            if crate::play::story::walkthrough::ASTARION == member.as_str() && !player.bridge.is("IsDead", &member)? {
                return Ok(member);
            }
        }
    }
    for member in party(player)? {
        if soft_step && crate::play::story::walkthrough::SHADOWHEART == member.as_str() {
            continue;
        }
        // (Not one who is elsewhere: the djinni throws the host into his jungle alone.)
        if player.bridge.has_spell(&member, VEIL)? && !player.bridge.is("IsDead", &member)? && player.bridge.distance(&member, host)?.is_some_and(|d| d < ELSEWHERE) {
            return Ok(member);
        }
    }
    Ok(host.to_string())
}

/// Keeps `who` from being seen where what watches sets back whom it sees, as a player would: a potion of
/// invisibility in its pack is drunk; without one it veils itself if it can (pass without trace) and hides. The
/// step, or None when it is as unseen as it can be.
fn unseen(player: &mut Player, who: &str, name: &str) -> Result<Option<Step>, BridgeError> {
    for status in INVISIBLE {
        if player.bridge.has_status(who, status)? {
            return Ok(None);
        }
    }
    if let Some(potion) = player.bridge.item_in_inventory(INVISIBILITY_POTION, who)?.filter(|_| player.story.drinks < DRINKS) {
        log_info!(LOG, "{name}: {who} drinks a potion of invisibility");
        player.story.drinks += 1;
        player.bridge.use_item(who, &potion, "bg3bot_drink")?;
        return Ok(Some(Step::Acted(format!("{name}: drinking a potion of invisibility"))));
    }
    if player.bridge.has_spell(who, VEIL)? && !player.bridge.has_status(who, VEILED)? && !player.bridge.has_status(who, VEIL_AURA)? && crate::play::combat::budget::pays(player, who, VEIL)? {
        log_info!(LOG, "{name}: {who} veils itself (pass without trace)");
        player.bridge.use_spell(who, VEIL, who)?;
        return Ok(Some(Step::Acted(format!("{name}: veiling"))));
    }
    if !player.bridge.has_status(who, SNEAKING)? {
        log_info!(LOG, "{name}: {who} hides");
        player.bridge.use_spell(who, HIDE, who)?;
        return Ok(Some(Step::Acted(format!("{name}: hiding"))));
    }
    Ok(None)
}

/// Does the next thing the story needs.
pub fn step(player: &mut Player, screen: &Screen) -> Result<Step, BridgeError> {
    if travel::riding(player) {
        // A platform carries the party: nobody is ordered anywhere meanwhile (a walk ordered off a moving floor is
        // one the engine has no path for, and it would put the walker there at once).
        return Ok(Step::Waited("a platform is on its way".into()));
    }
    if player.state.in_dialog() && !player.state.in_combat() {
        // A conversation runs (its window is off the screen for a moment, between two of its scenes): nothing of
        // the walkthrough is looked at meanwhile. A scene may have taken the party elsewhere for its length (a
        // visitor's fireside), and what an objective tells by where the host stands does not hold there: a
        // journey by the map was once begun from such a place, for a platform a land away.
        return Ok(Step::Waited("a conversation is running".into()));
    }
    let Some((o, host)) = objective_now(player)? else {
        player.story.current = None;
        return Ok(Step::Waited("no objective in this level".into()));
    };
    if player.story.current.is_none_or(|(n, _)| n != o.name) && !player.state.in_combat() && travel::ride::arriving(player)? {
        // (Nor does what was chosen in the fall hold: no walk led to anything in the cellar then, and the party left it for a fight 400 m off.)
        player.story.explore.nearness.chosen = None;
        return Ok(Step::Waited("arriving".into()));
    }
    if o.level == interlude::INTERLUDE {
        interlude::camp(player, &host)?;
    }
    if let Some(step) = crate::play::hunger::fed_in_camp(player, &host)?.map_or_else(|| orders::from_the_camp(player, screen, &host, o), |s| Ok(Some(s)))? {
        return Ok(step);
    }
    if let Some(step) = orders::gather_at_camp(player, screen, &host, o)?.map_or_else(|| orders::camp_here(player, screen, &host, o), |s| Ok(Some(s)))? {
        return Ok(step);
    }
    if let Some(step) = upkeep::camp::fetch_the_absent(player, screen, &host)?.map_or_else(|| roster::step(player, screen, &host, o), |s| Ok(Some(s)))? {
        return Ok(step);
    }
    let in_camp = player.state.in_camp(&host);
    player.story.camped(in_camp);
    if in_camp && !matches!(o.done, Done::InParty(_)) {
        // In camp nothing of the walkthrough is pursued but a companion asked along again: the camp is another
        // place (what an objective tells by where the host stands does not hold there), and it is only seen to: its
        // night, the rest, the way out.
        if o.level == interlude::INTERLUDE && player.story.current.is_none_or(|(n, _)| n != o.name) {
            // (But in the intermezzo's camp the fight that wakes the party is fought for the objective.)
            log_info!(LOG, "objective: {}", o.name);
            player.story.current = Some((o.name, Instant::now()));
        }
        if !player.state.resting && !upkeep::night_under_way(player) && !player.state.in_combat() {
            if let Some(step) = gear::in_camp(player, &host)? {
                return Ok(step);
            }
        }
        return Ok(upkeep::step(player, screen, &host)?.unwrap_or_else(|| Step::Waited("in camp".into())));
    }
    player.story.known_in = player.state.stories;
    if player.story.current.is_none_or(|(n, _)| n != o.name) {
        let before = player.story.current.replace((o.name, Instant::now()));
        // (Kept when the one before is done; not when it was only left, a hunt with no prey: nothing is won then,
        // and the hunts of a level take turns every few seconds when none has prey.)
        let was = before.and_then(|(name, _)| walkthrough::branches::step_named(name));
        let won = match was {
            Some(b) => done(player, &host, o.level, b)?,
            None => false,
        };
        // (A journey to another land, made: it is not made again when the party is back.)
        if let Some(b) = was.filter(|b| b.once && won) {
            player.story.give_up(b.name);
        }
        if let Some(b) = was.filter(|_| won) {
            walkthrough::note_come_to(player, &host, b)?;
        }
        // (Nor when it only flickered in between, one the party is back from: a companion stepped out of the party for a moment of a scene, a flag that goes on
        // and off. A save in the middle of such a scene is one to fall back on into the same fight.)
        // (Nor where it was a deed nobody was to see: whoever heard it comes asking within the minute, and the save to go back to is one from
        // before it.)
        let deed = was.filter(|b| b.unwatched);
        if let Some(b) = deed {
            player.story.sides.did_unseen(b.name);
        }
        let flickered = player.story.previous == Some(o.name) || deed.is_some();
        player.story.previous = before.map(|(name, _)| name);
        if (won || o.rethrown) && !o.unsaved && !flickered && player.saved_at.is_none_or(|t| t.elapsed() >= upkeep::OBJECTIVE_SAVES) {
            // An objective was done: keep it (quicksave), so that a fall later costs little.
            player.falls = 0;
            log_info!(LOG, "saving the game (quicksave)");
            player.save()?;
        }
        log_info!(LOG, "objective: {}", o.name);
        player.undone = 0;
        player.story.warded.clear();
        player.story.last_order = None;
        chart::ways_anew(player);
    }
    // (Only walking past watchers, a long jump down and a path only one may walk (`apart`) part the party: the user wants all four chained.)
    // Where the host must not be seen, the game is played at its own pace (what watches moves faster than the bot
    // looks, otherwise), and the walking knows where each watcher stands and looks.
    // (The Soft-Step trial is played at 1x from its first step to its gem: the trial is not raced.)
    player.careful = !o.unseen.is_empty() || o.hurried || o.name.contains("Soft-Step");
    if gear::bare::seen_to(player, &host, o)? {
        return Ok(Step::Acted(format!("{}: the host's armour seen to", o.name)));
    }
    player.travel.chart.watchers = chart::watchers(player, o.unseen)?;
    // (Past watchers who only set the walker back, the waiting for them to look away is given up after a while: one trial's key cost twenty minutes.)
    let bold_after = if o.name.contains("Soft-Step") { BOLD_AFTER.1 } else { BOLD_AFTER.0 };
    player.travel.chart.bold = !o.unseen.is_empty() && player.story.current.is_some_and(|(name, since)| name == o.name && since.elapsed() > bold_after);
    // Who goes: the host, or past watchers whoever in the party veils itself (the veil is its caster's own), alone.
    // (A member at no hit points, not dead, lies there until a rest mends it: upkeep is looked to before the objective's own steps.)
    if !player.state.in_combat() && sides::someone_at_no_hp(player)? {
        if let Some(step) = upkeep::step(player, screen, &host)? {
            return Ok(step);
        }
    }
    // (No moment to lose: the order itself, and nothing of what is seen to in between but how its walk goes: a walk over and not looked at was "under way" for three minutes before Haarlep, 2026-12-28.)
    if o.hurried && !player.state.in_combat() && !player.state.in_dialog() && player.story.last_order.is_none_or(|t| t.elapsed() >= HURRIED) {
        return travel::hurried(player, &host, o)?.map_or_else(|| order(player, &host, o), Ok);
    }
    let goer = if o.unseen.is_empty() { host.clone() } else { stalker(player, &host)? };
    travel::goes_alone(player, &host, o, target(&o.goal))?;
    if player.state.in_combat() {
        // (In a fight the party stays chained: `travel::keep_chained_in_fights`.)
    } else if !o.unseen.is_empty() || (o.apart && player.travel.solo) {
        travel::part(player, &host)?;
    } else if !player.state.in_camp(&host) {
        travel::keep_chained(player, &host)?;
    }
    if !player.travel.chart.watchers.is_empty() && !player.state.in_combat() && !player.state.in_dialog() && player.story.hid.is_none_or(|t| t.elapsed() >= HIDE_EVERY) {
        if let Some(step) = unseen(player, &goer, o.name)? {
            player.story.hid = Some(Instant::now());
            return Ok(step);
        }
    }
    if o.guided && !player.state.in_combat() && !player.state.in_dialog() && player.story.hid.is_none_or(|t| t.elapsed() >= HIDE_EVERY) {
        let members = party(player)?;
        if let Some(guide) = guidance(player, &host, &members)? {
            // (A check ahead: a die more on it, cast again as often as it wears off on the way.)
            log_info!(LOG, "{}: {guide} guides {host}", o.name);
            player.story.hid = Some(Instant::now());
            player.bridge.use_spell(&guide, GUIDANCE.spell, &host)?;
        }
    }
    if goer != host {
        // (The host stands where it is; the one who goes is led there, a hop of the map's way at a time.)
        return order(player, &goer, o);
    }
    let since = player.story.current.map(|(_, t)| t.elapsed()).unwrap_or_default();
    if since > orders::patience(o) {
        log_warning!(LOG, "giving up on {} after {} minutes", o.name, since.as_secs() / 60);
        player.story.give_up(o.name);
        return Ok(Step::Acted(format!("gave up on {}", o.name)));
    }
    // The host walks on without a stop: the next walk is ordered as it nears the end of the one under way, and the
    // party is seen to (rests, loot, stragglers) now and then while it walks, not each time it arrives.
    let walk = travel::walking(player, &host)?;
    // (The camp, found by the map where no event told of it, before anybody is called out of it.)
    upkeep::camp_by_the_map(player, screen, &host)?;
    // (A place that harms the party is left before anything else is done there.)
    if let Some(step) = travel::harm::flee(player, &host, o.level)?.map_or_else(|| strikes::blows::go_on(player, o.name), |s| Ok(Some(s)))? {
        return Ok(step);
    }
    crate::play::party::leave_turns(player, &host)?;
    // (Nobody is walked away from: one trailing is waited for, or gone back for, before the next stretch.)
    if !player.state.in_combat() && travel::trailing(player, &host)? {
        if let Some(step) = travel::gather(player, &host, o)? {
            return Ok(step);
        }
    }
    if explore::areas::aside::seen(player) {
        return order(player, &host, o);
    }
    // (A walk for something else, to the body of the prey just felled, is none towards the goal, whatever it is named after: the host is not sent on from it. Exploring has no one thing to walk
    // to, and its walks are the objective's own all the same: not sent on before it arrived, the party stood half its time.)
    let towards_goal = player.travel.purpose() == o.name && (o.goal == Goal::Explore || target(&o.goal).or(player.story.hunt.prey()).is_some_and(|goal| goal == player.travel.towards()));
    let due = player.story.seen_to.is_none_or(|t| t.elapsed() >= SEE_TO_EVERY);
    let on_its_way = match walk {
        travel::Walking::Nearing if towards_goal && !due => return order(player, &host, o),
        travel::Walking::Underway | travel::Walking::Nearing if !due => return Ok(Step::Waited(format!("{}: walking", o.name))),
        travel::Walking::Underway | travel::Walking::Nearing => {
            if towards_goal {
                // (The party is seen to now, which takes a moment: the host is sent on first, to have road enough
                // under its feet meanwhile.)
                order(player, &host, o)?;
            }
            true
        }
        travel::Walking::Stalled => {
            if travel::cut_a_looping_climb(player, &host)? {
                return Ok(Step::Acted("cut off a climb that went on of itself".into()));
            }
            // (The walk stalled may be one made for something else, a chest, a trader: named by its own purpose.)
            log_info!(LOG, "{}: the walk stalled: another way", player.travel.purpose());
            chart::climb_stalled(player, &host);
            player.story.last_order = None;
            false
        }
        travel::Walking::Arrived => {
            player.story.last_order = None;
            if towards_goal && !due {
                // (Arrived with the party seen to a moment ago: straight on.)
                return order(player, &host, o);
            }
            false
        }
        travel::Walking::Idle => false,
    };
    player.story.seen_to = Some(Instant::now());
    let began = Instant::now();
    // (Any of the party moved at once, where the engine had no way to walk it: told, and the stretch kept from.)
    travel::watch_for_leaps(player)?;
    ask_ahead(player, &host)?;
    shrines::learn(player, screen, &host)?;
    // (The waypoints found are read off the map once a run for each land, before any way is weighed by them.)
    if !player.state.in_combat() && !player.state.in_dialog() && !player.state.in_camp(&host) && o.unseen.is_empty() && !o.stays {
        waypoint::survey(player);
    }
    // (Looked at now and then: what holds the party to a burning inn is the counsellor in it, not out.)
    if player.story.holding_inn.1.is_none_or(|t| t.elapsed() >= INN_LOOK) {
        player.story.holding_inn = (walkthrough::act1::inn_holds(player, &host)?, Some(Instant::now()));
    }
    if let Some(step) = waypoint::step(player, screen)? {
        return Ok(step);
    }
    if let Some(step) = talk::waits_in_camp(player, screen, &host, o)? {
        return Ok(step);
    }
    // (A long walk is begun from the waypoint nearest its end, a hunt's to its prey too, one kept to no part of the
    // level, and a side matter no walk comes near is left.)
    if !player.travel.solo && !o.stays && o.unseen.is_empty() && o.level != interlude::INTERLUDE && !player.state.in_combat() {
        if let Some(bound) = sides::bound_anew(player, &host, o)? {
            match waypoint::reach(player, &host, &bound, o.optional)? {
                waypoint::Reach::Walk => {}
                waypoint::Reach::Travel(place) => {
                    // (A side matter's journey is owed while what lies near is done: `waypoint::owed`, 2026-12-18.)
                    if let Some(step) = waypoint::for_objective(player, &host, o, &bound, &place)? {
                        return Ok(step);
                    }
                    // (Asked again once the party can go: asked once only, with a companion far off at that moment, the
                    // host walked on towards a part of the level no walk leads to.)
                    log_debug!(LOG, "{}: {bound} is come to from {place}, and the party is not ready to travel", o.name);
                    player.story.reach_asked = None;
                }
                waypoint::Reach::Nowhere => {
                    // (The engine's own ground may lead there where the map's does not: the walk is tried then, where it is worth it.)
                    let leads = match (player.bridge.position(&host)?, player.bridge.position(&bound)?) {
                        (Some(from), Some(to)) => {
                            travel::flood_worth(chart::short_of(player, &host, from, to)?, from, to) && (chart::try_gaps(player, &host, from, to)? || travel::flood_leads(player, &host, from, to)?)
                        }
                        _ => false,
                    };
                    if !leads {
                        // (Not from a pocket: out of it first, and asked again from there.)
                        if let Some(step) = waypoint::escape(player, &host, o.name)? {
                            player.story.reach_asked = None;
                            return Ok(step);
                        }
                        return orders::no_walk(player, screen, &host, o, &bound);
                    }
                }
            }
        }
    }
    if let Some(step) = travel::burns_out(player, o.name) {
        return Ok(step);
    }
    // (Never by the map where leaving loses what is pursued.)
    if let Some(goal_target) = target(&o.goal).filter(|_| !o.stays) {
        // (A host that waits for watchers to look away is not stuck: it is not sent elsewhere for it.)
        if travel::stuck(player) && o.unseen.is_empty() {
            log_warning!(LOG, "{}: no nearer the target for {} s", o.name, travel::STUCK.as_secs());
            player.travel.forget_ways();
            if (player.travel.solo || travel::together(player, &host)) && waypoint::start_towards(player, &host, goal_target)? {
                return Ok(Step::Acted("fast travel".into()));
            }
        } else if o.level != interlude::INTERLUDE && travel::stranded(player, o.name) && (player.travel.solo || travel::together(player, &host)) && waypoint::start_towards(player, &host, goal_target)?
        {
            player.travel.forget_ways();
            log_info!(LOG, "{}: no way on from here: by the map to another waypoint", o.name);
            return Ok(Step::Acted("fast travel".into()));
        } else if o.optional && o.level != interlude::INTERLUDE && travel::still_cut_off(player, o.name) {
            // (A side matter no way leads to, looked at afresh: left at once, not stood by for the most of a minute.)
            if let Some(step) = waypoint::escape(player, &host, o.name)? {
                return Ok(step);
            }
            log_info!(LOG, "{}: no way on, looked at afresh: left", o.name);
            player.story.give_up_cut_off(o.name);
            return Ok(Step::Acted(format!("gave up on {}", o.name)));
        } else if let Some(step) = travel::look_afresh(player, o) {
            return Ok(step);
        } else if !player.state.in_combat() && o.level != interlude::INTERLUDE && !player.story.waypoints.places.is_empty() && player.story.cut_off.is_none_or(|t| t.elapsed() >= CUT_OFF_EVERY) {
            // The level's map shows no walk from here to anywhere near the target (halls behind a door that is
            // no walk, left by a travel): no walking up to a dead end first; another waypoint of the region now.
            // (None in the intermezzo: its astral plane has no waypoint, its gaps are the walk's to jump.)
            player.story.cut_off = Some(Instant::now());
            if let (Some(from), Some(to)) = (player.bridge.position(&host)?, player.bridge.position(goal_target)?) {
                // (By the map only together: who is not with the host is left behind by the journey.)
                if chart::short_of(player, &host, from, to)?.is_some_and(|short| short > CUT_OFF)
                    && (player.travel.solo || travel::together(player, &host))
                    && waypoint::start_towards(player, &host, goal_target)?
                {
                    log_info!(LOG, "{}: no walk leads from here to {goal_target}: by the map to another waypoint", o.name);
                    return Ok(Step::Acted("fast travel".into()));
                }
            }
        }
    }
    if let Some(step) = travel::look_afresh(player, o).filter(|_| o.stays || matches!(o.goal, Goal::Attack(_))) {
        return Ok(step);
    }
    // (A use the game has told is over is not waited out, nor a door on the way that stands open: the ship's sixty things stood the party for three seconds each.)
    let since = |done: Option<Instant>| done.zip(player.story.last_order).is_some_and(|(done, ordered)| done >= ordered);
    let over = since(player.state.door.1) || strikes::seen_out(player, o) || since(player.state.used_at) && player.state.used_at.is_some_and(|done| done.elapsed() >= orders::after_use(player));
    if !on_its_way && !over && player.story.last_order.is_some_and(|t| t.elapsed() < orders::reorder(player)) {
        // (An order under way that moves nobody: the host stands where it stood for this long, and the objective is
        // given up, not waited on for the two minutes after which a walk is taken to be stuck, and again after them.)
        if let Some(at) = player.bridge.position(&host)? {
            match player.story.stood {
                Some((name, was, since, seen)) if name == o.name && crate::bridge::osi::flat_distance(was, at) < STOOD_NEAR && seen.elapsed() < STOOD_GAP => {
                    // (Not for what the story cannot go on without, for long: felt out, and the host may stand while scenes play.)
                    // (A talk or a wait that holds the party is no side matter: the counsellor's last talk was given up after 17 s, and she burnt.)
                    let minor = !(o.stays && matches!(o.goal, Goal::Talk(_) | Goal::Reach(..) | Goal::Stand(..)))
                        && (o.optional || (matches!(o.goal, Goal::Explore | Goal::Hunt | Goal::Take(_)) && o.unseen.is_empty()));
                    // (A talk or a blow at a door is no standing still: the clock starts afresh as it ends. Meli's talk ran ten seconds, and the objective was given up in the five after it.)
                    // (Nor is waiting for the others at a door that leads elsewhere, which ends by itself; nor taking a level: 15 s of its screens; nor the potions drunk there.)
                    let talked = player.state.in_dialog() || player.story.dialog_seen.is_some_and(|d| d > seen) || player.story.used_at.is_some_and(|t| t.elapsed() < STOOD_FOR / 2);
                    let busy = talked || player.story.levels.worked_after(seen) || player.story.upkeep.healed_after(seen) || loot::rolls_under_way(player) || minor && travel::waits_for_others(player);
                    let since = if busy { Instant::now() } else { since };
                    player.story.stood = Some((name, was, since, Instant::now()));
                    // (Nor for the nights an objective rests: the host stands by design, until the upkeep asks for the next.)
                    let waited = minor && since.elapsed() > STOOD_FOR || since.elapsed() > STOOD_LONG;
                    // (Nor for one stood by on purpose till it is out of a fire: given up, the counsellor burnt, 2026-12-17; nor by the forge, which waits for all.)
                    let by_design = matches!(o.goal, Goal::Nights | Goal::Forge | Goal::Pocket(..))
                        || matches!(o.goal, Goal::Socket(of, ..) if of.contains("WolfRuneSocket"))
                        || o.stays && matches!(o.goal, Goal::Reach(..) | Goal::Stand(..));
                    if waited && !by_design && !player.state.in_combat() && !player.state.in_dialog() && !player.state.in_camp(&host) {
                        if let Some(step) = waypoint::escape(player, &host, o.name)? {
                            player.story.stood = None;
                            return Ok(step);
                        }
                        log_info!(LOG, "{}: the host has stood about [{:.0}, {:.0}, {:.0}] for {} s with an order under way: given up", o.name, at[0], at[1], at[2], since.elapsed().as_secs());
                        player.story.stood = None;
                        // (Exploring goes on without what held it, and a hunt without that one enemy (a Banite 11 m off beyond a wall, 2026-12-24): not the objective lost for two hours.)
                        if o.goal == Goal::Explore && player.story.explore.skip_current(o.level) || o.goal == Goal::Hunt && player.story.hunt.leave_prey_for_good().is_some() {
                            return Ok(Step::Acted(format!("{}: left what held the party", o.name)));
                        }
                        player.story.give_up(o.name);
                        return Ok(Step::Acted(format!("gave up on {}", o.name)));
                    }
                }
                _ => player.story.stood = Some((o.name, at, Instant::now(), Instant::now())),
            }
        }
        return Ok(Step::Waited(format!("{} under way", o.name)));
    }
    // A fight hands control to each party member in turn: it goes back to the host (the party follows who is under
    // control, and the game's menus act for them; the camera keeps to it too, see `bridge::camera`). (Asked of the
    // one selected: with the freed brain selected, the host walked back to it after every ladder, up and down for ever.)
    if !player.story.pocket.busy() && !player.bridge.controlled(&host)? && player.bridge.hitpoints(&host)?.is_some_and(|hp| hp > 0) {
        log_info!(LOG, "taking the host back under control");
        player.bridge.control(&host)?;
    }
    let before_upkeep = began.elapsed();
    if let Some(step) = crate::play::hunger::feed_the_hungry(player, &host)? {
        return Ok(step);
    }
    if let Some(step) = upkeep::step(player, screen, &host)? {
        return Ok(step);
    }
    let after_upkeep = began.elapsed();
    if !player.state.in_combat() && !player.state.in_dialog() && !player.travel.solo && !strikes::under_fire(player, o) {
        // (A use the story answers to once is seen out first: a walk to a sack called the host off the button, 2026-12-21.)
        if let Some(step) = strikes::once_over(player, o) {
            return Ok(step);
        }
        if let Some(step) = sides::step(player, &host, o, began)? {
            return Ok(step);
        }
    }
    let after_gear = began.elapsed();
    // (In camp everybody stands where they like; nor does a host that must not be seen stand and wait for one who was.)
    upkeep::camp_by_the_map(player, screen, &host)?;
    if let Some(step) = travel::gather(player, &host, o)? {
        return Ok(step);
    }
    crate::log_debug!(
        LOG,
        "the party seen to in {} ms (before its upkeep {}, upkeep done {}, gear and loot done {})",
        began.elapsed().as_millis(),
        before_upkeep.as_millis(),
        after_upkeep.as_millis(),
        after_gear.as_millis()
    );
    if on_its_way {
        player.story.stood = None; // (On its way it stands nowhere: a detour that came back by where the last stand began was no stand.)
                                   // (Seen to, and nothing to do: the walk under way goes on.)
        return Ok(Step::Waited(format!("{}: walking", o.name)));
    }
    order(player, &host, o)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::state::GameState;

    #[test]
    fn a_button_pressed_after_the_save_loaded_is_pressed_again() {
        let mut s = Story::default();
        s.give_up("swap the moving walls of the Soft-Step trial");
        s.give_up("take the key of the Soft-Step trial");
        let at = s.given_up()["swap the moving walls of the Soft-Step trial"];
        s.rewind_once_used(0);
        assert_eq!(s.given_up().len(), 2, "no save time known: nothing is taken back");
        s.rewind_once_used(at + 100);
        assert_eq!(s.given_up().len(), 2, "a save made after the use: it holds the use");
        s.rewind_once_used(at - 100);
        let kept = s.given_up();
        assert!(!kept.contains_key("swap the moving walls of the Soft-Step trial"), "the button is pressed again");
        assert!(kept.contains_key("take the key of the Soft-Step trial"), "a give-up that is no use is kept: it keeps a trap loop from going on");
    }

    #[test]
    fn the_current_objective_s_wishes_apply_to_dialogs() {
        let mut s = Story::default();
        assert_eq!(s.dialog_wishes(&GameState::default()).0, ALWAYS_PREFER.to_vec(), "Gale is fed whatever is pursued");
        s.current = Some(("recruit Shadowheart", Instant::now()));
        let (prefer, avoid) = s.dialog_wishes(&GameState::default());
        assert!(prefer.contains(&"join"));
        assert!(avoid.contains(&"[attack]"));
        assert!(s.in_talks(), "a companion's recruiting is seen through");
        s.current = Some(("take the road to the Mountain Pass", Instant::now()));
        assert!(!s.in_talks() && s.dialog_wishes(&GameState::default()).0.contains(&"play along"));
        assert!(target(&Goal::Talk("S_x")) == Some("S_x") && target(&Goal::Hunt).is_none());
    }
}
