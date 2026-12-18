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

/// How long one of the party is at no hit points, neither dead nor down, before a rest is what it is taken to need: until then it
/// may be dying yet (falling, burning), and the game says so a moment later.
const AT_NONE: Duration = Duration::from_secs(5);

/// Who of the party was seen at no hit points, and since when.
#[derive(Debug, Clone, Default)]
pub(super) struct AtNone(Vec<(String, Instant)>);

impl AtNone {
    /// Whether `member`, at no hit points now, has been so for [`AT_NONE`]: noted from the first time it is asked.
    pub(super) fn stands(&mut self, member: &str) -> bool {
        match self.0.iter().find(|(who, _)| who == member) {
            Some((_, since)) => since.elapsed() > AT_NONE,
            None => {
                self.0.push((member.to_string(), Instant::now()));
                false
            }
        }
    }

    /// Notes that `member` has hit points again.
    pub(super) fn up(&mut self, member: &str) {
        self.0.retain(|(who, _)| who != member);
    }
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

/// How many scrolls of revivify the packs of `members` hold, the fallen's too (one of the living takes them from the body).
fn revivify_scrolls(player: &Player, members: &[String]) -> Result<i64, BridgeError> {
    let asks: Vec<serde_json::Value> = members.iter().map(|m| json!({ "query": "TemplateIsInInventory", "args": [REVIVIFY_SCROLL, m, null] })).collect();
    Ok(player.bridge.batch(&asks)?.iter().map(|a| a.pointer("/args/2").and_then(serde_json::Value::as_i64).unwrap_or(0).max(0)).sum())
}

/// What Withers asks to raise one of the dead, in gold.
const WITHERS_ASKS: i64 = 200;

/// How long nobody gets nearer the dead before they are taken for out of reach, and how much nearer counts, in metres.
const BODY_FAR: (Duration, f64) = (Duration::from_secs(25), 2.0);

/// How long Withers is given to raise whom he was asked to before a scroll is read over them in camp.
const WITHERS_TAKES: Duration = Duration::from_secs(30);
/// How far from the living in camp a body lies that was left out in the land, in metres (the camp is a place of its own, far from all).
const LEFT_BEHIND: f64 = 150.0;

/// Notes how far from the body `dead` the living have got, `far` metres now.
fn note_body(body: &mut Option<(String, f64, Instant)>, dead: &str, far: f64) {
    if body.as_ref().is_none_or(|(of, nearest, _)| of != dead || far < nearest - BODY_FAR.1) {
        *body = Some((dead.to_string(), far, Instant::now()));
    }
}

/// Whether the dead of a party cannot be raised: `dead` of them, the host among them or not (`host`), with so many `scrolls` of
/// revivify in all the packs and so much `gold`. The scrolls raise the host first, and whoever is left Withers raises, whom the
/// host asks.
fn beyond_raising(dead: i64, host: bool, living: usize, scrolls: i64, gold: i64) -> bool {
    dead > 0 && (living == 0 || (host && scrolls == 0) || gold < WITHERS_ASKS * (dead - scrolls).max(0))
}

/// Whether party members lie dead (the host among them) who cannot be raised, so that a save is to be loaded. (Two dead and more
/// were once taken for a fight all but lost, whatever could raise them: Lae'zel had struck the Farslayer of Bhaal down alone,
/// the other three lying with their scrolls about her and nine thousand gold in the purse, when the bot loaded the save before
/// the fight, 2026-12-16.)
pub(crate) fn unraisable(player: &Player, host: &str) -> Result<bool, BridgeError> {
    let (dead, living) = dead_and_living(player, host)?;
    if dead.is_empty() {
        return Ok(false);
    }
    let host_dead = dead.iter().any(|d| crate::bridge::osi::same(d, host));
    if host_dead && player.travel.solo {
        // (Fallen where only one may walk: nobody comes to raise it.)
        return Ok(true);
    }
    // (Where no walk leads: the hero drowned in the Iron Throne, washed up a kilometre from the others, and they stood with their
    // scrolls for minutes, 2026-12-16.)
    // (Unless Withers raises them, who asks no body of anybody: Lae'zel lay at the foot of a chasm, the party in camp beside him with
    // near a thousand gold, and the save was loaded instead, 2026-12-18.)
    if let Some((body, far, since)) = &player.story.upkeep.body {
        if since.elapsed() > BODY_FAR.0 && dead.contains(body) {
            let gold = crate::play::story::loot::gold(player, living.first().map_or(host, String::as_str))?;
            if host_dead || gold < WITHERS_ASKS * dead.len() as i64 {
                log_info!(LOG, "{body} lies dead {far:.0} m off and nobody gets nearer, and {gold} gold is not what Withers asks: not to be raised");
                return Ok(true);
            }
            return Ok(false);
        }
    }
    let packs: Vec<String> = dead.iter().chain(&living).cloned().collect();
    let scrolls = revivify_scrolls(player, &packs)?;
    let gold = crate::play::story::loot::gold(player, living.first().map_or(host, String::as_str))?;
    let lost = beyond_raising(dead.len() as i64, host_dead, living.len(), scrolls, gold);
    if lost {
        log_info!(LOG, "{} of the party dead, {} living, {scrolls} scrolls of revivify among them, {gold} gold: not to be raised", dead.len(), living.len());
    }
    Ok(lost)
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
    // (Nor while Withers, paid a moment ago, is raising them: a scroll was read over Lae'zel as she stood up, and was spent for nothing.)
    if player.story.upkeep.last_raise.is_some_and(|asked| asked.elapsed() < WITHERS_TAKES) && player.state.in_camp(host) {
        return Ok(None);
    }
    let (dead, living) = dead_and_living(player, host)?;
    let Some(fallen) = dead.first() else {
        player.story.upkeep.revive_tries = 0;
        player.story.upkeep.body = None;
        return Ok(None);
    };
    // (A body no walk leads to, or one left out in the land while the party is in camp, is no scroll's: Withers raises it.)
    let out_of_reach = player.story.upkeep.body.as_ref().is_some_and(|(of, _, since)| of == fallen && since.elapsed() > BODY_FAR.0);
    let left_behind = player.state.in_camp(host) && living.first().is_some_and(|l| player.bridge.distance(l, fallen).ok().flatten().is_none_or(|d| d > LEFT_BEHIND));
    if out_of_reach || left_behind {
        return Ok(None);
    }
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
                let far = player.bridge.distance(taker, body)?.unwrap_or(f64::MAX);
                note_body(&mut player.story.upkeep.body, body, far);
                return Ok(Some(Step::Acted(format!("{taker} walks up to {body}, who carries the scrolls"))));
            }
            log_info!(LOG, "{taker} takes a scroll of revivify from {body}");
            player.bridge.call("ToInventory", &[json!(scroll), json!(taker), json!(1), json!(0), json!(0)])?;
            return Ok(Some(Step::Acted("took a scroll of revivify".into())));
        }
        return Ok(None);
    };
    if !crate::play::story::travel::walk_up(player, &reader, fallen, REVIVE_REACH.0, REVIVE_REACH.1, "raising the fallen")? {
        let far = player.bridge.distance(&reader, fallen)?.unwrap_or(f64::MAX);
        note_body(&mut player.story.upkeep.body, fallen, far);
        return Ok(Some(Step::Acted(format!("{reader} walks up to {fallen}, who is dead"))));
    }
    log_info!(LOG, "{reader} reads a scroll of revivify over {fallen}");
    player.story.upkeep.revive_tries += 1;
    player.bridge.use_spell(&reader, REVIVIFY, fallen)?;
    player.story.upkeep.reviving = Some(Reviving { reader, dead: fallen.clone(), since: Instant::now() });
    Ok(Some(Step::Acted("read a scroll of revivify".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_nobody_gets_nearer_to_is_out_of_reach() {
        let mut body = None;
        note_body(&mut body, "Tav", 1036.0);
        let first = body.clone().unwrap();
        note_body(&mut body, "Tav", 1035.5);
        assert_eq!(body.clone().unwrap(), first, "no nearer");
        note_body(&mut body, "Tav", 900.0);
        assert_eq!(body.clone().unwrap().1, 900.0, "on the way to it");
        note_body(&mut body, "Wyll", 950.0);
        assert_eq!(body.unwrap().0, "Wyll");
    }

    #[test]
    fn the_dead_are_raised_by_scrolls_and_by_gold() {
        assert!(!beyond_raising(0, false, 4, 0, 0), "nobody is dead");
        assert!(!beyond_raising(3, true, 1, 3, 0), "a scroll for each of the three");
        assert!(!beyond_raising(3, true, 1, 1, 400), "a scroll for the host, gold for the others");
        assert!(beyond_raising(3, true, 1, 1, 300), "too little gold for two");
        assert!(beyond_raising(1, true, 3, 0, 9000), "the host asks Withers: nobody asks for the host");
        assert!(beyond_raising(4, true, 0, 4, 9000), "nobody is left to read a scroll");
    }
}
