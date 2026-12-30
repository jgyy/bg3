//! The prologue's last fight, at the helm of the Nautiloid (`TUT_Helm.txt`): the two cambions who come last are met where the party stands, and one of it makes for the transponder at the
//! last moment that gets it there, the others striking on. (The whole party left the cambions from the 12th round, 58 hit points short of dead, for a transponder one hand works, and the
//! one who got there first was Us, whom the story refuses it to: "help fix the prologue final fight", the user, 2026-12-26.)

use std::time::Instant;

use serde_json::{json, Value};

use super::party::DISENGAGE;
use super::{under_fire, Closing};
use crate::bridge::osi::{flat_distance, same, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::tactics::{self, Foe, MELEE_REACH};
use crate::play::combat::{arts, can_cast, cast, Turn, LEAST_WALK, LOG, MAX_WALKS};
use crate::play::story;
use crate::play::story::walkthrough::{Goal, Objective};
use crate::play::Player;

/// Us, the intellect devourer freed on the ship: its GUID. (The story has no creature work the transponder: `TUT_Helm_AD_CreatureCantUseTransponder`.)
pub(super) const US: &str = "6ca92237-eb1e-4ed8-a1ee-18b3bef21558";
/// The share of its life under which Us is a match for nobody.
const US_HALE: f64 = 0.7;
/// What the names of the two cambions who come to the fight last hold.
const CAMBIONS: &str = "BackUpCambion";
/// Who else of the helm's Us is no match for: the devils' commander, who fells it with a blow and whom its claws hardly scratch, and the mind flayer.
const TOO_MUCH: [&str; 3] = [CAMBIONS, "Helm_Devil_005", "Helm_MindFlayer"];
/// Up to which round Us fights the lesser devils: more of them come later, with the cambions.
const US_FIGHTS: i64 = 4;
/// Where Us is out of the fight: in the ship's eastern rooms. (Not before the helm's door, where the two cambions come in: they fell upon it there, 2026-12-28.)
const HAVEN: Pos = [30.0, 18.0, -352.0];
/// How near that it has got there, in metres.
const THERE: f64 = 4.0;
/// The transponder.
const TRANSPONDER: &str = "S_TUT_Helm_ControlPanel_bcbba417-6403-40a6-aef6-6785d585df2a";
/// The last round it is used in (the ship crashes as the next begins), and how many turns are kept to spare on the way there. (Who first gets halfway there is put back where it came from
/// by the dragon's scene, `TUT_Helm_DragonTrigger`: a turn's walk undone, and Shadowheart was at the transponder only as the ship crashed, 2026-12-26. The other is for a blow on the way.)
const LAST: i64 = 15;
/// See [`LAST`].
const TO_SPARE: i64 = 2;
/// From how far off it is got to and used within a turn's walk, and how much farther a turn's dash brings one, in metres.
const TURN: (f64, f64) = (11.0, 17.0);
/// How far off the cambions are waited for, in metres (nearer, they are gone up to), and up to which round.
const AWAITED: (f64, i64) = (12.0, 9);
/// The share of its life under which one of the party has whoever stands by the transponder use it at once.
const AT_ONCE: f64 = 0.5;
/// How near Us a cambion is after it, in metres. (They come by the door the party came in by, as soon as the commander and the mind flayer are both dead: in the sixth round of a fight Astarion's
/// sneak attacks made short, with Us on its way out right there. One of them went after it to its hiding place, and it was dead before anybody set out for the transponder, twice over, 2026-12-30.)
const AFTER_US: f64 = 24.0;

/// How many turns the way to the transponder takes from `d` metres off, its use with it.
fn turns(d: f64) -> i64 {
    1 + ((d - TURN.0).max(0.0) / TURN.1).ceil() as i64
}

/// Whether who is `needs` turns from the transponder sets out for it in this `round` (uses it, a turn from it): with [`TO_SPARE`] turns to spare on the way, at the last moment once there; at once
/// where it is badly `hurt` there, or the party is `beaten`.
fn sets_out(round: i64, needs: i64, hurt: bool, beaten: bool) -> bool {
    beaten || round >= LAST || if needs > 1 { round + needs > LAST - TO_SPARE } else { hurt }
}

/// Whether `who` pursues the fight's `objective` now, before any fighting against `foes`: it is pursued under fire, and is not the transponder left to another or to a later round.
pub(in crate::play::combat) fn errand(player: &mut Player, who: &str, foes: &[Foe], objective: Option<&'static Objective>) -> Result<bool, BridgeError> {
    // (Once the cambions have come the transponder is thought of in every round.)
    let round = if come(foes) && aboard(player) { LAST } else { player.state.round };
    let Some(o) = objective.filter(|o| under_fire(o, foes, round, player.falls)) else { return Ok(false) };
    let given_up = under_fire(o, foes, 0, player.falls);
    Ok(!leaves_it(player, who, o, foes, given_up)?)
}

/// Whether it is the transponder `o` uses: whose turn finds them within a walk of it uses it at once.
pub(super) fn at_the_transponder(o: &Objective) -> bool {
    matches!(o.goal, Goal::Use(item) if item == TRANSPONDER)
}

/// Whether the two cambions of the end are among `foes`.
fn come(foes: &[Foe]) -> bool {
    foes.iter().any(|f| f.hp > 0 && f.name.contains(CAMBIONS))
}

/// Whether one of the cambions among `foes` is after Us.
fn us_hunted(player: &Player, foes: &[Foe]) -> Result<bool, BridgeError> {
    if !come(foes) || tactics::health(player, US)?.is_none_or(|share| share <= 0.0) {
        return Ok(false);
    }
    let asks: Vec<Value> = foes.iter().filter(|f| f.hp > 0 && f.name.contains(CAMBIONS)).map(|f| json!({ "query": "GetDistanceTo", "args": [US, f.name, null] })).collect();
    Ok(player.bridge.batch(&asks)?.iter().any(|a| a.pointer("/args/2").and_then(Value::as_f64).is_some_and(|d| d <= AFTER_US)))
}

/// Whether whoever is to work the transponder has nothing better to do than go and stand by it: the cambions have come, and none is near yet. (Shadowheart and Lae'zel each let two turns go by
/// thirty metres from it, with nobody in sight, 2026-12-30.)
fn at_leisure(foes: &[Foe]) -> bool {
    come(foes) && foes.iter().all(|f| f.distance > AWAITED.0)
}

/// Whether `who` leaves the transponder to another of the party or to a later round: only one goes, the nearest who has hands for it, the host last. (`given_up`: the fight is no more
/// fought, and it is used as soon as can be.)
fn leaves_it(player: &mut Player, who: &str, o: &Objective, foes: &[Foe], given_up: bool) -> Result<bool, BridgeError> {
    if !at_the_transponder(o) {
        return Ok(false);
    }
    let host = player.story.host.clone().unwrap_or_default();
    let (mut down, mut hurt) = (0, false);
    let mut runner: Option<(i64, bool, String)> = None;
    for member in story::party(player)? {
        if player.bridge.hitpoints(&member)?.is_none_or(|hp| hp == 0) {
            down += 1;
            continue;
        }
        // (Any of them: Us died two metres from a cambion while Lae'zel stood hale beside the transponder, and the fight was gone through again, 2026-12-28.)
        hurt = hurt || tactics::health(player, &member)?.is_some_and(|share| share < AT_ONCE);
        if same(&member, US) || player.bridge.is("IsPartyFollower", &member)? {
            continue;
        }
        let Some(d) = player.bridge.distance(&member, TRANSPONDER)? else { continue };
        let runs = (turns(d), same(&member, &host), member);
        if runner.as_ref().is_none_or(|best| (runs.0, runs.1) < (best.0, best.1)) {
            runner = Some(runs);
        }
    }
    let Some((needs, _, _)) = runner.filter(|(_, _, member)| same(member, who)) else { return Ok(true) };
    // (Beside it the two are fought on as long as Us is hale: its next blow might be its death.)
    let hunted = us_hunted(player, foes)?;
    let struck = hunted && tactics::health(player, US)?.is_some_and(|share| share < US_HALE);
    if hunted {
        log_info!(LOG, "a cambion is after Us{}: {who} is {needs} turns from the transponder", if struck { ", who is hurt" } else { "" });
    }
    let goes = needs > 1 && (hunted || at_leisure(foes));
    Ok(!given_up && !goes && !sets_out(player.state.round, needs, hurt || struck || down > 0, down > 1))
}

/// Whether `who` stands a turn's walk from the transponder: it is not called back to the party from there. (Lae'zel was, three metres from it in the 13th round, and Us was dead before she had
/// come twenty-eight metres and gone them again, 2026-12-28.)
pub(super) fn stands_by(player: &Player, who: &str) -> Result<bool, BridgeError> {
    Ok(aboard(player) && player.bridge.distance(who, TRANSPONDER)?.is_some_and(|d| d <= TURN.0))
}

/// Whether Us, of whose life `share` is left, has a match among the enemies called `foes` in this `round`: a lesser devil, while it is hale.
fn a_match(share: f64, round: i64, foes: &[&str]) -> bool {
    share >= US_HALE && round <= US_FIGHTS && foes.iter().any(|name| !TOO_MUCH.iter().any(|big| name.contains(big)))
}

/// Whether Us has a match among `foes` now (see [`a_match`]).
fn us_fights(player: &Player, foes: &[Foe]) -> Result<bool, BridgeError> {
    let names: Vec<&str> = foes.iter().filter(|f| f.hp > 0).map(|f| f.name.as_str()).collect();
    Ok(a_match(tactics::health(player, US)?.unwrap_or(0.0), player.state.round, &names))
}

/// Whether `who` goes up to none of `foes` for now: Us never to those it is no match for, nor hurt; the others while the cambions are on their way to them. (The party ran fifteen metres to meet
/// them, farther from the transponder and one by one.)
pub(super) fn waits(player: &Player, who: &str, foes: &[Foe]) -> Result<bool, BridgeError> {
    if same(who, US) && aboard(player) {
        return Ok(!us_fights(player, foes)?);
    }
    Ok(come(foes) && player.state.round <= AWAITED.1 && foes.iter().all(|f| f.distance > AWAITED.0))
}

/// Whether the party is on the ship.
pub(super) fn aboard(player: &Player) -> bool {
    player.state.level.as_deref() == Some("TUT_Avernus_C")
}

/// Takes Us out of the helm once it has no match left there, back past the door the party came in by: out of an enemy's reach first, then as far as its turn and a dash go. (It bit at the
/// commander till he struck it down, or a cambion did, four times over, and the whole fight was gone through again for it each time, 2026-12-28.) Whether something was ordered.
pub(in crate::play::combat) fn off_to_safety(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64) -> Result<bool, BridgeError> {
    if !same(who, US) || !aboard(player) || us_fights(player, foes)? {
        return Ok(false);
    }
    let Some(from) = player.bridge.position(who)?.filter(|from| flat_distance(*from, HAVEN) > THERE) else { return Ok(false) };
    if t.actions > 0 && foes.iter().any(|f| f.hp > 0 && f.distance <= MELEE_REACH) && !player.bridge.has_status(who, DISENGAGE.1)? {
        if let Some(cost) = can_cast(player, who, t, DISENGAGE.0, 0.0)? {
            log_info!(LOG, "{who} disengages, to get out of the helm");
            cast(player, who, t, DISENGAGE.0, &cost, who)?;
            return Ok(true);
        }
    }
    let walk = (movement - 0.2).min(flat_distance(from, HAVEN));
    if walk >= LEAST_WALK && t.walks < MAX_WALKS {
        if let Some(at) = story::chart::approach(player, who, HAVEN, walk)? {
            if story::travel::walk_to(player, who, at, "bg3bot_close_in")? {
                log_info!(LOG, "{who} leaves the helm to the others: {walk:.0} m back ({:.0} m to go)", flat_distance(from, HAVEN));
                t.walks += 1;
                t.closing = Some(Closing { since: Instant::now(), from, last: from, moved: Instant::now(), towards: String::new() });
                return Ok(true);
            }
        }
    }
    if t.actions > 0 && !t.dashed {
        if let Some((spell, cost)) = arts::dash(player, who, t)? {
            t.dashed = true;
            cast(player, who, t, spell, &cost, who)?;
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_transponder_is_made_for_at_the_last_moment() {
        assert_eq!((turns(2.0), turns(11.0), turns(28.0), turns(44.0)), (1, 1, 2, 3));
        assert!(!sets_out(10, 3, false, false), "a round too early from forty-four metres");
        assert!(sets_out(11, 3, false, false), "there in the 13th round, two to spare");
        assert!(!sets_out(11, 2, false, false));
        assert!(sets_out(12, 2, false, false));
        assert!(!sets_out(14, 1, false, false), "beside it, hale: the others strike a round more");
        assert!(sets_out(14, 1, true, false), "beside it, near death");
        assert!(sets_out(15, 1, false, false), "the ship crashes next");
        assert!(sets_out(8, 3, false, true), "beaten: out while one still can");
    }
    #[test]
    fn whoever_is_at_leisure_goes_and_stands_by_the_transponder() {
        let foe = |name: &str, distance: f64, hp: i64| Foe { name: name.into(), distance, seen: true, hp, at: [0.0; 3], asleep: false, controller: false, level: 4, whole: 40, guard: 15 };
        let (cambion, imp) = ("S_TUT_Helm_BackUpCambion_001", "S_TUT_Helm_LateImp");
        assert!(!come(&[foe(imp, 30.0, 10)]) && !come(&[foe(cambion, 30.0, 0)]), "none has come, or the one that did is dead");
        assert!(at_leisure(&[foe(cambion, 40.0, 40), foe(imp, 35.0, 10)]));
        assert!(!at_leisure(&[foe(cambion, 40.0, 40), foe(imp, 3.0, 10)]), "one is upon it");
        assert!(!at_leisure(&[foe(imp, 40.0, 10)]), "the others are fought on");
    }
    #[test]
    fn us_fights_the_lesser_devils_alone() {
        let (boar, commander) = ("S_TUT_Helm_Devil_000_1650c758", "S_TUT_Helm_Devil_005_ed103005");
        assert!(a_match(1.0, 2, &[boar, commander]));
        assert!(!a_match(1.0, 3, &[commander]), "the commander is left alone with the others");
        assert!(!a_match(0.5, 2, &[boar, commander]), "nor hurt");
        assert!(!a_match(1.0, 12, &["S_TUT_Helm_BackUpCambion_001", "S_TUT_Helm_LateImp"]), "nor among those who come last");
    }
}
