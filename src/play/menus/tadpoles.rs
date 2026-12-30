//! The illithid tadpoles the party finds, put to use in the game's own Illithid Powers screen, as a player does it.
//!
//! A specimen picked up (a jar off a True Soul's body, out of a chest, off a shelf) is consumed as it comes into a pack,
//! once the dream's visitor has had her say, and is a tadpole to spend from then on (`GLO_Tadpole_PostEA.txt`). None was
//! ever spent: a host walked about for days with three of them. So now and then, out of fights and talks, and as soon as a
//! specimen has been picked up, the screen is opened (its key), each party member's portrait in it is clicked in turn, and
//! while that member has tadpoles and a power on offer, the best of those is unlocked: a click on the power sends a tadpole
//! swimming to it, and a second click, once it is there, lets it in (found out on the screen itself, 2026-12-13: one click
//! alone leaves the tadpole waiting by the power for ever).
//!
//! Everybody of the party has their share (the user's wish of 2026-12-20, "all party member obtain illithid powers"; all of them had
//! been the host's since 2026-12-16): the screen is gone through in rounds, the companions' pages first and the host's last, and each
//! page has one tadpole spent on it a round, the host's only in a round in which no companion took one (the host had every power
//! until then, and the others catch up first). A companion who will not have them yet shows nothing on offer, and is passed by: the
//! walkthrough's `tadpoles` talks each of them round. The host takes each specimen up, should it be theirs alone (see
//! `story::loot::jars`, and the walkthrough's `tadpoles` for where they lie).
//!
//! The powers that work by themselves come first ([`WISHED`]): the fights are played without knowing of them, and they
//! tell all the same (a first blow or check against anybody helped by the proficiency bonus, the weak culled, an ability
//! drained with every hit). Those to be cast come after: each opens the way to the next ring, and each power had makes the
//! culling reach further. A host who took in the Astral-touched tadpole has the outer ring open too: the expertise in what is
//! said in talks, the spell undone, and the cast that costs nothing (which the shield of thralls leads to).
//!
//! The game itself says how many are to spend: a count on the button by the small map ([`badge`]). While it shows any, the screen is
//! due, whatever the bot heard of (a save loaded from before the spending brings them back with no word of it: one lay unspent so on
//! 2026-12-22, with the look every two hours all there was; the user: "make use of available tadpole").

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::bridge::osi::same;
use crate::bridge::ui::{Node, Screen};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::combat::budget::called;
use crate::play::{Player, Step};
use crate::{log_info, log_warning};

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.tadpoles");

/// How often the screen is gone through with no specimen picked up since (a companion comes round to the tadpoles in a
/// talk, and has one to spend from then on).
const EVERY: Duration = Duration::from_secs(2 * 60 * 60);
/// How long after the last specimen was picked up the screen is opened for them all (body after body looted, each with one, it was
/// opened four times in twenty seconds).
const GATHERED: Duration = Duration::from_secs(8);
/// The HUD's widget with the button of the powers, and the count on it of the tadpoles to spend (nothing shown at none).
const BADGE: (&str, &str) = ("Minimap", "TadpoleCount");
/// How long the count is seen on the HUD before the screen is opened for it.
const NOTICED: Duration = Duration::from_secs(4);
/// How long after the screen was last opened it is opened again for the same count, where it was not gone through to the end.
const AGAIN: Duration = Duration::from_secs(3 * 60);
/// The key that opens the screen (the game's `UIToggleTadpoleTree`).
const KEY: &str = "b";
/// The screen's widget.
const WIDGET: &str = "TadpolePowersTree";
/// How long the screen is given to open or to close.
const PATIENCE: Duration = Duration::from_secs(6);
/// How long after the key was pressed it is pressed again where the screen is not up, and how often it is pressed in all: the screen is up within a fifth of a second where the game heard the key.
/// (Pressed in the moment after a passage's fade it was lost, and the party stood for six seconds, 2026-12-30.)
const PRESSED: (Duration, u8) = (Duration::from_secs(1), 3);
/// How long a portrait clicked is given to bring its member's powers up, where the screen's name plate does not tell
/// (the member clicked is the one shown already: nothing changes).
const TURN: Duration = Duration::from_millis(900);
/// The least a portrait clicked is given: the name plate changes with the member, and the powers with it a frame later.
const TURNING: Duration = Duration::from_millis(250);
/// How long a tadpole is given to swim to the power clicked before the second click.
const SWIM: Duration = Duration::from_millis(2500);
/// How long the second click is given to let it in.
const SINK: Duration = Duration::from_millis(1500);
/// How many times the second click is given again where the power is still not had.
const SECONDS: u32 = 2;
/// How long the whole screen may take before it is closed whatever is left.
const AT_MOST: Duration = Duration::from_secs(120);
/// Set once the dream's visitor has opened the powers to the party (`DB_GLO_TadpoleTreeEnabled`).
const TREE_UNLOCKED: &str = "GLO_Tadpole_State_TreeUnlocked_f7691d3d-345b-4984-8eed-6f238a9f84be";
/// Other windows the screen is never opened over.
const BUSY: [&str; 9] = ["Dialogue", "Dialog_box", "Trade", crate::play::story::upkeep::camp::CHEST_PANEL, "LevelUp", "Book", "Reward", "JournalMap", "CharacterPanel"];

/// The powers in the order they are wished for, by the game's names for them (a passive's `PassiveName`, a spell's
/// `PrototypeID`; bg3.wiki/wiki/Illithid_powers): Favourable Beginnings, Cull the Weak (which needs Concentrated Blast), Luck of
/// the Far Realms, Illithid Expertise, Ability Drain, Psionic Dominance, Psionic Backlash and Charm work by themselves, and so does
/// Freecast, which the Shield of Thralls leads to; then what is cast: Mind Blast, Black Hole and the rest, Displace (more harm from
/// falls) among the last.
const WISHED: [&str; 25] = [
    "TAD_PeaceBreaker",
    "TAD_CullTheWeak",
    "TAD_LuckOfTheFarRealms",
    "TAD_Expertise",
    "TAD_DrainAbility",
    "TAD_PsionicDominance",
    "TAD_PsionicBacklash",
    "TAD_Charm",
    "Target_TAD_ConcentratedBlast",
    "Target_TAD_ShieldOfThralls",
    "TAD_Freecast",
    "Zone_TAD_MindBlast",
    "Target_TAD_BlackHole",
    "Shout_Repulsor",
    "Target_StageFright",
    "Target_TAD_PerilousStakes",
    "Target_TAD_Imperil",
    "Target_TAD_AbsorbIntellect",
    "Shout_TAD_DisplacerBeast",
    "Target_TAD_MindSanctuary",
    "TAD_Displace",
    "Shout_TAD_PsionicOverload",
    "Target_TAD_TransfuseHealth",
    "Rush_ForceTunnel",
    "Projectile_TAD_Levitate",
];

/// A power being unlocked: which, when its tadpole was sent, and when and how many times it was let in.
#[derive(Debug, Clone, PartialEq)]
struct Sent {
    /// the power's name
    power: String,
    /// when the first click sent a tadpole to it
    sent: Instant,
    /// when the second click was last given, and how many times
    let_in: Option<(Instant, u32)>,
}

/// How far the going through the screen has come.
#[derive(Debug, Clone, PartialEq, Default)]
enum Stage {
    /// nothing under way
    #[default]
    Idle,
    /// the screen's key was pressed then, for the so-manieth time
    Opening(Instant, u8),
    /// the screen is up: the member whose portrait is clicked next (their place in the order of [`in_turn`]), or was clicked then
    Turning(usize, Option<Instant>),
    /// that member's powers are up: the power being unlocked, if any
    Spending(usize, Option<Sent>),
    /// the screen was asked to close then
    Closing(Instant),
}

/// What is kept of the tadpoles.
#[derive(Debug, Clone, Default)]
pub struct Tadpoles {
    /// how far the going through the screen has come
    stage: Stage,
    /// when the bot first looked (the first going through comes a while after)
    began: Option<Instant>,
    /// when the screen was last gone through, or found not to be had yet
    gone_through: Option<Instant>,
    /// when the last specimen was picked up, while the screen has not been gone through for it
    found: Option<Instant>,
    /// when it was opened this time
    opened: Option<Instant>,
    /// the powers' names in the order of the screen's buttons, read once an opening
    names: Vec<String>,
    /// how many tadpoles were spent in this round of the pages, and how many pages the screen has
    round: (u32, usize),
    /// how many powers were unlocked in this opening
    unlocked: u32,
    /// how many powers each of the party has who will take a tadpole, by name (letters only), the host's under the empty name
    had: Vec<(String, i64)>,
    /// whether whoever comes next has one, the one with the fewest powers having nothing on offer
    anybody: bool,
    /// whose powers the screen showed as the last portrait was clicked (its name plate)
    shown: Option<String>,
    /// since when the HUD has shown tadpoles to spend
    noticed: Option<Instant>,
    /// how many nobody of the party had a power on offer for when the screen was last gone through, and who the party was
    left: Option<(u32, Vec<String>)>,
}

/// The game's name for the power a button of the screen shows.
fn power_of(player: &Player, button: &Node) -> Result<String, BridgeError> {
    let data = player.bridge.ui_data_at(button.id, &["Power"])?;
    let text = |name: &str| data.value(name).and_then(Value::as_str).filter(|t| !t.is_empty()).map(str::to_string);
    Ok(text("PassiveName").or_else(|| text("PrototypeID")).unwrap_or_default())
}

/// Whose powers the screen shows, by its name plate.
fn shown(tree: &Node) -> Option<String> {
    tree.named("NamePlate").map(|plate| plate.texts()).and_then(|texts| texts.get(1).map(|name| name.to_string()))
}

/// Whether the powers of the member whose portrait was clicked `since` ago are up: the name plate, which showed `before`,
/// shows another name `now` (the screen has turned: its powers are that member's a frame later), or [`TURN`] has gone by.
/// The fixed second and a half this was stood the party six seconds at every look into the screen, forty times a day.
fn turned(before: Option<&str>, now: Option<&str>, since: Duration) -> bool {
    since >= TURN || (since >= TURNING && now.is_some() && before != now)
}

/// The place in a list of `len` portraits of the one gone through `nth` in a round: the others from the list's foot up, then the host,
/// at its head. The game leaves the member clicked last selected, the camera on them: the screen closed on Lae'zel every time (the
/// user, 2026-12-15), so the host's page is the last of every round.
fn in_turn(len: usize, nth: usize) -> Option<usize> {
    (nth < len).then(|| if nth + 1 == len { 0 } else { len - 1 - nth })
}

/// Set on a companion who will have nothing to do with the parasites.
const REFUSES: &str = "TADPOLE_REFUSAL_e7aa40e4-05e4-41c4-a3ee-bc95d934d35c";

/// The letters of a name, small: the name plate writes "Lae'zel", the story "Laezel".
fn letters(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// How many powers each of the party has who will take a tadpole (see [`Tadpoles::had`]).
fn had(player: &Player) -> Result<Vec<(String, i64)>, BridgeError> {
    let mut all = Vec::new();
    let host = player.story.host().map(str::to_string);
    for (who, name) in host.into_iter().map(|h| (h, String::new())).chain(player.story.companions().into_iter().map(|c| (c.clone(), letters(&called(&c))))) {
        if !player.bridge.tagged(&who, REFUSES)? {
            all.push((name, player.bridge.query("GetTadpolePowersCount", &[json!(who), Value::Null])?.and_then(|a| a.get(1)?.as_i64()).unwrap_or(0)));
        }
    }
    Ok(all)
}

/// Whether the one named `who` is the next to have a tadpole: nobody of those who `had` powers has fewer. (Turn and turn about, each find of one began with the same companion: Gale
/// had five powers, Astarion three and Lae'zel, who strikes the most, one, 2026-12-26.)
fn has_fewest(had: &[(String, i64)], who: &str) -> bool {
    let Some((_, own)) = had.iter().find(|(name, _)| name == who) else { return true };
    had.iter().all(|(_, others)| own <= others)
}

/// How many tadpoles the screen says are to spend ("x3"; nothing shown: none).
fn to_spend(screen: &Node) -> u32 {
    screen.named("TadpoleCountTxt").and_then(|n| n.text.as_deref()).and_then(|t| t.trim().trim_start_matches('x').parse().ok()).unwrap_or(0)
}

/// How many tadpoles the HUD says are to spend.
fn badge(screen: &Screen) -> u32 {
    screen.widget(BADGE.0).and_then(|w| w.named(BADGE.1)).and_then(|n| n.text.as_deref()).and_then(|t| t.trim().trim_start_matches('x').parse().ok()).unwrap_or(0)
}

/// The host and the companions, by name.
fn party(player: &Player) -> Vec<String> {
    let mut all: Vec<String> = player.story.host().into_iter().map(str::to_string).chain(player.story.companions().iter().map(|c| c.to_string())).collect();
    all.sort_unstable();
    all
}

/// Whether the screen is opened for the `count` the HUD has shown for `seen`: not where that many were `left` over with the same
/// party, nor again within [`AGAIN`] of its last opening (`opened` ago).
fn called_for(count: u32, seen: Duration, left: bool, opened: Option<Duration>) -> bool {
    count > 0 && !left && seen >= NOTICED && opened.is_none_or(|ago| ago >= AGAIN)
}

/// Of the powers on offer (their places among the screen's buttons), the one most wished for: by [`WISHED`], then any other.
fn choose(names: &[String], offered: &[usize]) -> Option<usize> {
    let rank = |at: &usize| names.get(*at).and_then(|name| WISHED.iter().position(|w| w == name)).unwrap_or(WISHED.len());
    offered.iter().copied().min_by_key(|at| (rank(at), *at))
}

/// Whether the tadpoles are to be seen to now: a specimen was picked up, the HUD shows some to spend, or the screen has not been gone
/// through for long.
fn due(player: &mut Player, screen: &Screen) -> bool {
    // (What the game told of before the bot was started is told again at its start: a specimen of then was gone through for then.
    // One old pick-up opened the screen after every start, with nothing to spend.)
    if player.story.tadpoles.began.is_none() {
        player.state.tadpole_found = None;
    }
    let began = *player.story.tadpoles.began.get_or_insert_with(Instant::now);
    if let Some(holder) = player.state.tadpole_found.take() {
        // (The story puts them on the bodies of the True Souls too, with the same event: the screen was opened for those, with nothing
        // to spend, six times in two days.)
        let ours = player.story.host().is_some_and(|h| same(h, &holder)) || player.story.companions().iter().any(|c| same(c, &holder));
        if ours {
            log_info!(LOG, "{holder} has a tadpole more to spend: to the Illithid Powers screen once no more come");
            player.story.tadpoles.found = Some(Instant::now());
            return false;
        }
    }
    if player.story.tadpoles.found.is_some_and(|t| t.elapsed() >= GATHERED) {
        player.story.tadpoles.found = None;
        return true;
    }
    let count = badge(screen);
    if count == 0 {
        (player.story.tadpoles.noticed, player.story.tadpoles.left) = (None, None);
    } else if player.story.tadpoles.found.is_none() {
        let seen = player.story.tadpoles.noticed.get_or_insert_with(Instant::now).elapsed();
        let left = player.story.tadpoles.left.as_ref().is_some_and(|(n, who)| *n == count && *who == party(player));
        if called_for(count, seen, left, player.story.tadpoles.gone_through.map(|t| t.elapsed())) {
            log_info!(LOG, "the HUD shows {count} tadpoles to spend: to the Illithid Powers screen");
            return true;
        }
    }
    // (Not for the bot's being started again: that opened the screen with nothing to spend four times in half an hour.)
    player.story.tadpoles.gone_through.unwrap_or(began).elapsed() >= EVERY
}

/// The going through the screen was cut short by a fight or a talk: the tadpoles not yet spent are not left for
/// the two hours between the goings through (the screen opened at 08:31:14 on 2026-12-18 and a fight closed it a second later, with
/// a point unspent for good as far as the clock went; a guard's talk left four of five, 2026-12-26): it is due again as soon as the party is out of them.
fn interrupted(player: &mut Player) {
    player.story.tadpoles.found = Instant::now().checked_sub(GATHERED);
}

/// How long after something was used for the step pursued the screen is not opened.
const USED: Duration = Duration::from_secs(15);

/// The step of the tadpoles' spending, if one is under way or due; None otherwise.
pub fn step(player: &mut Player, screen: &Screen) -> Result<Option<Step>, BridgeError> {
    let up = screen.widget(WIDGET).cloned();
    let stage = player.story.tadpoles.stage.clone();
    match stage {
        Stage::Idle => {
            if let Some(tree) = up {
                // (Back from behind the talk or the scene that had hidden it: gone on with.)
                if player.story.tadpoles.found.is_some_and(|t| t.elapsed() >= GATHERED) && !player.state.in_combat() && !player.state.in_dialog() {
                    log_info!(LOG, "the Illithid Powers screen is up again: gone on with");
                    let had = had(player)?;
                    let kept = &mut player.story.tadpoles;
                    (kept.found, kept.opened, kept.round, kept.had, kept.anybody) = (None, Some(Instant::now()), (0, 0), had, false);
                    kept.stage = Stage::Turning(0, None);
                    return Ok(Some(Step::Waited("the Illithid Powers screen is up again".into())));
                }
                // (Up with nobody having asked for it: a key of the player's, or a bot started again over it.)
                return close(player, &tree, "it was up unasked");
            }
            let free = !player.state.in_combat() && !player.state.in_dialog() && !BUSY.iter().any(|w| screen.has_widget(w)) && screen.has_widget("HotBar");
            // (A key pressed while the screen fades in after a scene or a load, while the map opens or while the game saves is
            // lost: pressed as the fade lifted, the screen did not open three times in an evening, each waited on for six
            // seconds, and the tadpoles were left half an hour more.)
            let deaf = super::faded(screen) || player.story.waypoints.busy() || player.saved_at.is_some_and(|t| t.elapsed() < crate::play::story::waypoint::AFTER_SAVE);
            // (Nor in the moment something was used for the story, which may have the game ask whether the party is ready: opened over that question it had the game take "no" for the answer,
            // and the way out of the astral plane was used over and over for a minute, 2026-12-29.)
            let used = player.story.current().is_some_and(|o| player.story.just_used(o.name, USED));
            if !free || deaf || used || !due(player, screen) {
                return Ok(None);
            }
            let host = player.story.host.clone().unwrap_or_default();
            if host.is_empty() || player.bridge.is("IsInCombat", &host)? {
                return Ok(None);
            }
            player.story.tadpoles.gone_through = Some(Instant::now());
            if !player.bridge.flag(TREE_UNLOCKED, crate::play::story::NULL_GUID)? {
                // (Before the dream's visitor has spoken, a specimen is carried and nothing is to be had of it.)
                return Ok(None);
            }
            log_info!(LOG, "opening the Illithid Powers screen to spend the party's tadpoles");
            player.story.tadpoles = Tadpoles { stage: Stage::Opening(Instant::now(), 1), opened: Some(Instant::now()), ..player.story.tadpoles.clone() };
            player.story.tadpoles.names.clear();
            player.story.tadpoles.unlocked = 0;
            player.story.tadpoles.round = (0, 0);
            (player.story.tadpoles.had, player.story.tadpoles.anybody) = (had(player)?, false);
            player.bridge.input(&json!([{ "key": KEY }]))?;
            Ok(Some(Step::Acted("opened the Illithid Powers screen".into())))
        }
        Stage::Opening(since, presses) => match up {
            Some(_) => {
                player.story.tadpoles.stage = Stage::Turning(0, None);
                Ok(Some(Step::Waited("the Illithid Powers screen is up".into())))
            }
            None if since.elapsed() < PRESSED.0 => Ok(Some(Step::Waited("the Illithid Powers screen opens".into()))),
            None if presses < PRESSED.1 && !player.state.in_combat() && !player.state.in_dialog() => {
                player.story.tadpoles.stage = Stage::Opening(Instant::now(), presses + 1);
                player.bridge.input(&json!([{ "key": KEY }]))?;
                Ok(Some(Step::Acted("asked for the Illithid Powers screen again".into())))
            }
            None => {
                log_info!(LOG, "the Illithid Powers screen did not open: left for later");
                player.story.tadpoles.stage = Stage::Idle;
                Ok(None)
            }
        },
        Stage::Turning(member, clicked) => {
            let Some(tree) = up else { return gone(player) };
            if player.state.in_combat() || player.story.tadpoles.opened.is_some_and(|t| t.elapsed() >= AT_MOST) {
                if player.state.in_combat() {
                    interrupted(player);
                }
                return close(player, &tree, "a fight broke out, or it took too long");
            }
            let mut portraits: Vec<&Node> = tree.all_named("ParentControl");
            portraits.sort_by(|a, b| a.rect.map_or(0.0, |r| r[1]).total_cmp(&b.rect.map_or(0.0, |r| r[1])));
            player.story.tadpoles.round.1 = portraits.len();
            let Some(portrait) = in_turn(portraits.len(), member).and_then(|at| portraits[at].centre()) else {
                // (Another round while the last one spent a tadpole and there are more; one that spent none, for whoever has a power on offer.)
                if (player.story.tadpoles.round.0 > 0 || !player.story.tadpoles.anybody) && to_spend(&tree) > 0 {
                    player.story.tadpoles.anybody = player.story.tadpoles.round.0 == 0;
                    player.story.tadpoles.round.0 = 0;
                    player.story.tadpoles.stage = Stage::Turning(0, None);
                    return Ok(Some(Step::Waited("another round of the party's tadpoles".into())));
                }
                let unlocked = player.story.tadpoles.unlocked;
                player.story.tadpoles.left = Some((to_spend(&tree), party(player)));
                return close(player, &tree, &format!("everybody seen to, {unlocked} powers unlocked"));
            };
            match clicked {
                None => {
                    player.story.tadpoles.shown = shown(&tree);
                    player.bridge.input(&json!([{ "click": [portrait[0].round() as i64, portrait[1].round() as i64] }]))?;
                    player.story.tadpoles.stage = Stage::Turning(member, Some(Instant::now()));
                    Ok(Some(Step::Acted("turned to a party member's powers".into())))
                }
                Some(at) if !turned(player.story.tadpoles.shown.as_deref(), shown(&tree).as_deref(), at.elapsed()) => Ok(Some(Step::Waited("a party member's powers come up".into()))),
                Some(_) => {
                    player.story.tadpoles.stage = Stage::Spending(member, None);
                    Ok(Some(Step::Waited("a party member's powers are up".into())))
                }
            }
        }
        Stage::Spending(member, sent) => {
            let Some(tree) = up else { return gone(player) };
            if player.state.in_combat() || player.story.tadpoles.opened.is_some_and(|t| t.elapsed() >= AT_MOST) {
                if player.state.in_combat() {
                    interrupted(player);
                }
                return close(player, &tree, "a fight broke out, or it took too long");
            }
            spend(player, &tree, member, sent)
        }
        Stage::Closing(since) => {
            let Some(tree) = up else {
                player.story.tadpoles.stage = Stage::Idle;
                return Ok(None);
            };
            if since.elapsed() >= PATIENCE {
                return close(player, &tree, "it is still up");
            }
            Ok(Some(Step::Waited("the Illithid Powers screen closes".into())))
        }
    }
}

/// The next thing done for the member whose powers are up: a tadpole sent to the power most wished for, let in once it is
/// there; with none to spend or nothing on offer, on to the next member.
fn spend(player: &mut Player, tree: &Node, member: usize, sent: Option<Sent>) -> Result<Option<Step>, BridgeError> {
    let who = shown(tree).unwrap_or_else(|| format!("member {}", member + 1));
    let buttons: Vec<&Node> = tree.named("Powers").map(|powers| powers.all_named("Button")).unwrap_or_default();
    if player.story.tadpoles.names.len() != buttons.len() {
        // (The same powers in the same places for everybody: read once an opening.)
        let mut names = Vec::new();
        for button in &buttons {
            names.push(power_of(player, button)?);
        }
        player.story.tadpoles.names = names;
    }
    let names = player.story.tadpoles.names.clone();
    // (A power on offer is a button that can be pressed: one had, one not yet reached and one hidden cannot.)
    let offered: Vec<usize> = buttons.iter().enumerate().filter(|(_, b)| b.is_button()).map(|(at, _)| at).collect();
    let next = |player: &mut Player| {
        player.story.tadpoles.stage = Stage::Turning(member + 1, None);
        Ok(Some(Step::Waited(format!("{who}'s tadpoles are seen to"))))
    };
    // (The host's is the last page of every round.)
    let own = if member + 1 == player.story.tadpoles.round.1 { String::new() } else { letters(&who) };
    let Some(mut under_way) = sent else {
        let left = to_spend(tree);
        if left > 0 && !player.story.tadpoles.anybody && !has_fewest(&player.story.tadpoles.had, &own) {
            return next(player);
        }
        let Some(pick) = choose(&names, &offered).filter(|_| left > 0) else { return next(player) };
        let power = names.get(pick).cloned().unwrap_or_default();
        log_info!(LOG, "{who} has {left} tadpoles to spend: one is sent to {power}");
        player.bridge.ui_act(&json!({ "click": { "id": buttons[pick].id } }))?;
        player.story.tadpoles.stage = Stage::Spending(member, Some(Sent { power, sent: Instant::now(), let_in: None }));
        return Ok(Some(Step::Acted("sent a tadpole to a power".into())));
    };
    let at = names.iter().position(|name| *name == under_way.power);
    let still_offered = at.is_some_and(|at| offered.contains(&at));
    match under_way.let_in {
        None if under_way.sent.elapsed() < SWIM => Ok(Some(Step::Waited("a tadpole swims to its power".into()))),
        Some((when, _)) if when.elapsed() < SINK => Ok(Some(Step::Waited("a tadpole sinks into its power".into()))),
        Some(_) if !still_offered => {
            player.story.tadpoles.unlocked += 1;
            player.story.tadpoles.round.0 += 1;
            if let Some((_, powers)) = player.story.tadpoles.had.iter_mut().find(|(name, _)| *name == own) {
                *powers += 1;
            }
            log_info!(LOG, "{who} has unlocked {} ({} tadpoles left)", under_way.power, to_spend(tree));
            // (One a round: the next member's page, and this one's again in the next round.)
            player.story.tadpoles.stage = Stage::Turning(member + 1, None);
            Ok(Some(Step::Acted(format!("unlocked {}", under_way.power))))
        }
        Some((_, times)) if times > SECONDS => {
            log_warning!(LOG, "{who}'s {} did not unlock after {times} tries: left", under_way.power);
            next(player)
        }
        let_in => {
            let Some(at) = at.filter(|_| still_offered) else { return next(player) };
            player.bridge.ui_act(&json!({ "click": { "id": buttons[at].id } }))?;
            under_way.let_in = Some((Instant::now(), let_in.map_or(1, |(_, times)| times + 1)));
            player.story.tadpoles.stage = Stage::Spending(member, Some(under_way));
            Ok(Some(Step::Acted("let a tadpole into its power".into())))
        }
    }
}

/// The screen went by itself (a scene, a fight): nothing more is done in it.
fn gone(player: &mut Player) -> Result<Option<Step>, BridgeError> {
    log_info!(LOG, "the Illithid Powers screen went by itself: gone through again once the party is free");
    interrupted(player);
    player.story.tadpoles.stage = Stage::Idle;
    Ok(None)
}

/// Closes the screen (its own button; its key where it has none to press).
fn close(player: &mut Player, tree: &Node, why: &str) -> Result<Option<Step>, BridgeError> {
    log_info!(LOG, "closing the Illithid Powers screen ({why})");
    player.story.tadpoles.stage = Stage::Closing(Instant::now());
    match tree.named("CloseBtn").filter(|b| b.is_button()) {
        Some(button) => {
            player.bridge.ui_act(&json!({ "click": { "id": button.id } }))?;
        }
        None => {
            player.bridge.input(&json!([{ "key": KEY }]))?;
        }
    }
    Ok(Some(Step::Acted("closed the Illithid Powers screen".into())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::ui::View;

    /// A screen with these powers' buttons (each on offer or not) and this count shown.
    fn tree(count: Option<&str>) -> Node {
        let text = Node { name: "TadpoleCountTxt".into(), kind: "TextBlock".into(), text: count.map(str::to_string), ..Node::default() };
        Node { name: WIDGET.into(), kind: "ls.UIWidget".into(), children: vec![text], ..Node::default() }
    }

    #[test]
    fn a_tadpole_goes_to_whoever_has_the_fewest_powers() {
        let had = [(String::new(), 1), (letters("Gale"), 5), (letters("Astarion"), 3)];
        assert!(has_fewest(&had, "") && !has_fewest(&had, "gale") && !has_fewest(&had, "astarion"));
        assert!(has_fewest(&[(String::new(), 3), ("gale".into(), 3)], "gale"), "none has fewer");
        assert!(has_fewest(&had, "nobody known"), "whom the list does not name is not kept waiting");
        assert_eq!((letters("Lae'zel"), letters("Shadowheart")), ("laezel".to_string(), "shadowheart".to_string()));
    }

    #[test]
    fn the_screen_tells_how_many_tadpoles_are_to_spend() {
        assert_eq!(to_spend(&tree(Some("x3"))), 3);
        assert_eq!(to_spend(&tree(Some("x12"))), 12);
        assert_eq!(to_spend(&tree(None)), 0, "nothing shown: none");
    }

    #[test]
    fn the_count_on_the_hud_calls_for_the_screen_once() {
        let hud = |count: &str| {
            let text = Node { name: "TadpoleCount".into(), kind: "TextBlock".into(), text: Some(count.into()), ..Node::default() };
            Screen::new(vec![View { view: 1, tree: Node { name: "Minimap".into(), kind: "ls.UIWidget".into(), children: vec![text], ..Node::default() } }])
        };
        assert_eq!((badge(&hud("1")), badge(&hud("12")), badge(&hud(""))), (1, 12, 0), "as the live game shows it, 2026-12-22");
        let secs = Duration::from_secs;
        assert!(called_for(1, secs(5), false, None), "one brought back by a load is spent, with no word of it");
        assert!(!called_for(1, secs(1), false, None), "not for a flicker");
        assert!(!called_for(0, secs(60), false, None), "none shown: nothing to spend");
        assert!(!called_for(2, secs(60), true, Some(secs(3600))), "nobody has a power on offer for them: not opened over and over");
        assert!(!called_for(1, secs(60), false, Some(secs(30))) && called_for(1, secs(60), false, Some(AGAIN)), "a screen that did not open is tried again, a while after");
    }

    #[test]
    fn the_powers_that_work_by_themselves_come_first() {
        let names: Vec<String> =
            ["TAD_IllithidPersuasion", "Shout_TAD_PsionicOverload", "TAD_PeaceBreaker", "Rush_ForceTunnel", "Target_TAD_ConcentratedBlast", "TAD_LuckOfTheFarRealms", "TAD_Charm", "Some_New_Power"]
                .iter()
                .map(|n| n.to_string())
                .collect();
        assert_eq!(choose(&names, &[1, 2, 3, 4]), Some(2), "Favourable Beginnings before anything cast");
        assert_eq!(choose(&names, &[1, 3, 4, 5, 6]), Some(5), "then the luck, before the charm");
        assert_eq!(choose(&names, &[1, 3, 4]), Some(4), "then what is cast: the blast first, the way to the culling of the weak");
        assert_eq!(choose(&names, &[1, 3]), Some(1), "and the rest in its order");
        assert_eq!(choose(&names, &[7]), Some(7), "a power not known of is unlocked all the same");
        assert_eq!(choose(&names, &[]), None);
    }

    #[test]
    fn a_host_half_turned_has_the_weak_culled_and_the_words_found_first() {
        // (What Tav was offered on 2026-12-16, the inner ring and three of the middle one had.)
        let names: Vec<String> = [
            "Target_StageFright",
            "TAD_Displace",
            "Shout_Repulsor",
            "TAD_CullTheWeak",
            "TAD_PsionicBacklash",
            "Target_TAD_ShieldOfThralls",
            "TAD_Expertise",
            "TAD_PsionicDominance",
            "Zone_TAD_MindBlast",
        ]
        .iter()
        .map(|n| n.to_string())
        .collect();
        let mut offered: Vec<usize> = (0..names.len()).collect();
        let mut order = Vec::new();
        while let Some(at) = choose(&names, &offered) {
            order.push(names[at].as_str());
            offered.retain(|o| *o != at);
        }
        assert_eq!(order[..5], ["TAD_CullTheWeak", "TAD_Expertise", "TAD_PsionicDominance", "TAD_PsionicBacklash", "Target_TAD_ShieldOfThralls"]);
        assert_eq!(order.last(), Some(&"TAD_Displace"));
    }

    #[test]
    fn a_member_s_powers_are_up_once_the_name_plate_has_turned() {
        let ms = Duration::from_millis;
        assert!(!turned(Some("Tav"), Some("Gale"), ms(100)), "a frame or two for the powers to follow the plate");
        assert!(turned(Some("Tav"), Some("Gale"), ms(300)), "the plate shows the member clicked");
        assert!(!turned(Some("Tav"), Some("Tav"), ms(600)), "the plate has not turned yet");
        assert!(turned(Some("Tav"), Some("Tav"), TURN), "the member clicked was the one shown: nothing to turn");
        assert!(!turned(Some("Tav"), None, ms(600)) && turned(None, None, TURN), "a plate that cannot be read tells nothing");
        assert!(TURN < Duration::from_secs(1), "no standing of a second and more before a portrait");
    }

    #[test]
    fn the_companions_come_first_and_the_host_is_left_selected() {
        let order = |len: usize| (0..8).map_while(|nth| in_turn(len, nth)).collect::<Vec<_>>();
        assert_eq!(order(4), [3, 2, 1, 0], "the others from the foot up, the host last");
        assert_eq!(order(2), [1, 0]);
        assert_eq!(order(1), [0], "alone: once");
        assert!(order(0).is_empty(), "no portraits");
    }

    #[test]
    fn every_wished_power_is_named_once() {
        let mut names = WISHED.to_vec();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), WISHED.len());
    }
}
