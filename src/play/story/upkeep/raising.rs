//! Getting the fallen up again out of a fight: a hand to one who is down, a scroll of revivify over one who is dead.

use std::time::{Duration, Instant};

use serde_json::json;

use super::LOG;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::{Player, Step};

/// The status of a character that is down (and can be helped up).
const DOWNED: &str = "DOWNED";
/// How long a helper is given to reach a downed party member and help them up before being asked again, in the game's time,
/// and the least and the most of it.
const HELP_EVERY_GAME: (f64, f64, f64) = (8.0, 1.0, 6.0);
/// How many times a fallen member is gone to before it is left to other means (a rest) for a while (a helper with no walk to them).
const HELP_TRIES: u32 = 8;
/// How long it is left then.
const HELP_LEFT: Duration = Duration::from_secs(5 * 60);
/// How near a downed party member the helper walks before helping (Help is a touch).
const HELP_REACH: f64 = 2.0;

/// Helps a downed party member up, as a player does out of a fight (a living member walks over and uses Help); once
/// nobody is down, the game is saved if a fight's save waited for it. The step, or None when nobody is down.
pub(super) fn help_up(player: &mut Player) -> Result<Option<Step>, BridgeError> {
    let mut down = None;
    let mut able = Vec::new();
    for member in crate::play::story::party(player)? {
        // (The dead are not helped up: they are raised, by a scroll or by Withers.)
        if player.bridge.is("IsDead", &member)? {
            continue;
        }
        match player.bridge.hitpoints(&member)? {
            // (Down, not merely at no hit points: the story's own damage can leave a character standing with
            // none, whom no helping hand does anything for: a rest does. And one down may have one, given it by a scene.)
            Some(..=1) if player.bridge.has_status(&member, DOWNED)? => down = down.or(Some(member)),
            Some(hp) if hp > 0 => able.push(member),
            _ => {}
        }
    }
    let Some(down) = down else {
        if std::mem::take(&mut player.story.upkeep.helped) {
            log_info!(LOG, "everybody is up: saving the game (quicksave)");
            player.save()?;
        }
        return Ok(None);
    };
    // (Whoever stands nearest helps: the host, a quarter of a kilometre off, was sent to help for five minutes while a
    // companion stood a few steps from the fallen.)
    let mut helper: Option<(f64, String)> = None;
    for member in able {
        let d = player.bridge.distance(&member, &down)?.unwrap_or(f64::MAX);
        if helper.as_ref().is_none_or(|(best, _)| d < *best) {
            helper = Some((d, member));
        }
    }
    let Some((_, helper)) = helper else { return Ok(None) };
    if player.story.upkeep.last_help.is_some_and(|t| t.elapsed() < crate::play::story::at_speed(player, HELP_EVERY_GAME)) {
        return Ok(Some(Step::Waited(format!("{helper} helps {down} up"))));
    }
    let fallen = &mut player.story.upkeep.fallen;
    if fallen.0 != down {
        *fallen = (down.clone(), 0, None);
    }
    if fallen.2.is_some_and(|since| since.elapsed() < HELP_LEFT) {
        return Ok(None);
    }
    fallen.1 += 1;
    if fallen.1 > HELP_TRIES {
        log_info!(LOG, "{down} is not got up after {HELP_TRIES} tries: left to a rest for a while");
        *fallen = (down, 0, Some(Instant::now()));
        return Ok(None);
    }
    player.story.upkeep.last_help = Some(Instant::now());
    player.story.upkeep.helped = true;
    if player.bridge.distance(&helper, &down)?.is_some_and(|d| d > HELP_REACH) {
        log_info!(LOG, "{helper} goes over to {down}, who is down");
        if crate::play::story::travel::join(player, &helper, &down)? {
            return Ok(Some(Step::Acted("went over to a downed ally".into())));
        }
        // (No way of the map's to be had, the ground about them kept off since they were harmed on it: the game walks the
        // helper up itself. Nothing was ordered, eight times over, and the party stood fifty seconds by its fallen.)
        log_info!(LOG, "no walk of the map's to {down}: the help is asked for from where {helper} stands");
    }
    log_info!(LOG, "{helper} helps {down} up");
    player.bridge.call("UseSpell", &[json!(helper), json!("Target_Help"), json!(down), json!(down), json!(0)])?;
    Ok(Some(Step::Acted("helped a downed ally up".into())))
}

/// A scroll of revivify (its template): what a party carries against a member's death.
pub(crate) const REVIVIFY_SCROLL: &str = "LOOT_SCROLL_Revivify_c1c3e4fb-d68c-4e10-afdc-d4550238d50e";
/// The spell the scroll holds.
const REVIVIFY: &str = "Teleportation_Revivify_Scroll";
/// How near the dead the reader of the scroll walks, and from how far it reads at most where no walk leads nearer.
const REVIVE_REACH: (f64, f64) = (3.0, 8.0);
/// How long a reading of the scroll is given to raise the dead before it is read again.
const REVIVE_TIME: Duration = Duration::from_secs(8);
/// How many readings that raise nobody the bot makes before it leaves the dead to other means.
const REVIVE_TRIES: u32 = 3;

/// A scroll being read over a dead party member.
#[derive(Debug, Clone)]
pub(super) struct Reviving {
    /// who reads it
    reader: String,
    /// over whom
    dead: String,
    /// since when
    since: Instant,
}

/// The party's dead (the host among them) and its living, each by name.
fn dead_and_living(player: &Player, host: &str) -> Result<(Vec<String>, Vec<String>), BridgeError> {
    let (mut dead, mut living) = (Vec::new(), Vec::new());
    for member in std::iter::once(host.to_string()).chain(player.story.companions()) {
        if !crate::bridge::osi::same(&member, host) && !player.bridge.in_party(&member)? {
            continue;
        }
        if player.bridge.is("IsDead", &member)? {
            dead.push(member);
        } else if player.bridge.hitpoints(&member)?.is_some_and(|hp| hp > 0) {
            living.push(member);
        }
    }
    Ok((dead, living))
}

/// How many scrolls of revivify the party's living members carry between them (one each is all that is asked: a
/// second in the same pack is found once the first is read).
pub(crate) fn revivify_scrolls(player: &Player, host: &str) -> Result<usize, BridgeError> {
    let (_, living) = dead_and_living(player, host)?;
    let asked: Vec<(&str, &str)> = living.iter().map(|m| (REVIVIFY_SCROLL, m.as_str())).collect();
    Ok(player.bridge.items_in_inventories(&asked)?.iter().flatten().count())
}

/// Raises a dead party member with a scroll of revivify, as a player does: a living member who carries one walks up
/// to the dead and reads it (the scroll is spent once the dead stands again: the story's call that casts its spell
/// does not take it). The step, or None when nobody is dead, no scroll is left, or the readings raised nobody.
pub(super) fn revive(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    if let Some(r) = player.story.upkeep.reviving.clone() {
        if !player.bridge.is("IsDead", &r.dead)? {
            log_info!(LOG, "{} stands again: {}'s scroll of revivify is spent", r.dead, r.reader);
            player.bridge.call("TemplateRemoveFrom", &[json!(REVIVIFY_SCROLL), json!(r.reader), json!(1)])?;
            player.story.upkeep.reviving = None;
            player.story.upkeep.revive_tries = 0;
            return Ok(Some(Step::Acted("raised a fallen party member".into())));
        }
        if r.since.elapsed() < REVIVE_TIME {
            return Ok(Some(Step::Waited("a scroll of revivify is being read".into())));
        }
        player.story.upkeep.reviving = None;
    }
    if player.story.upkeep.revive_tries >= REVIVE_TRIES {
        return Ok(None);
    }
    let (dead, living) = dead_and_living(player, host)?;
    let Some(fallen) = dead.first() else {
        player.story.upkeep.revive_tries = 0;
        return Ok(None);
    };
    let mut reader = None;
    for member in &living {
        // (Not one who is silenced: a scroll's words cannot be spoken in the Silent Library, and the reading goes on for ever there.)
        if player.bridge.item_in_inventory(REVIVIFY_SCROLL, member)?.is_some() && !player.bridge.silenced(member)? {
            reader = Some(member.clone());
            break;
        }
    }
    let Some(reader) = reader else {
        // (The scrolls may all lie with the fallen: one of the living walks up to the body and takes one, as a player
        // loots it.)
        for body in &dead {
            let Some(scroll) = player.bridge.item_in_inventory(REVIVIFY_SCROLL, body)? else { continue };
            let Some(taker) = living.first() else { break };
            if !crate::play::story::travel::walk_up(player, taker, body, REVIVE_REACH.0, REVIVE_REACH.1, "a scroll from the fallen")? {
                return Ok(Some(Step::Acted(format!("{taker} walks up to {body}, who carries the scrolls"))));
            }
            log_info!(LOG, "{taker} takes a scroll of revivify from {body}");
            player.bridge.call("ToInventory", &[json!(scroll), json!(taker), json!(1), json!(0), json!(0)])?;
            return Ok(Some(Step::Acted("took a scroll of revivify".into())));
        }
        return Ok(None);
    };
    if !crate::play::story::travel::walk_up(player, &reader, fallen, REVIVE_REACH.0, REVIVE_REACH.1, "raising the fallen")? {
        return Ok(Some(Step::Acted(format!("{reader} walks up to {fallen}, who is dead"))));
    }
    log_info!(LOG, "{reader} reads a scroll of revivify over {fallen}");
    player.story.upkeep.revive_tries += 1;
    player.bridge.use_spell(&reader, REVIVIFY, fallen)?;
    player.story.upkeep.reviving = Some(Reviving { reader, dead: fallen.clone(), since: Instant::now() });
    Ok(Some(Step::Acted("read a scroll of revivify".into())))
}
