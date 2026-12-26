//! The prologue's last fight, at the helm of the Nautiloid (`TUT_Helm.txt`): the two cambions who come last are met where the party stands, and one of it makes for the transponder at the
//! last moment that gets it there, the others striking on. (The whole party left the cambions from the 12th round, 58 hit points short of dead, for a transponder one hand works, and the
//! one who got there first was Us, whom the story refuses it to: "help fix the prologue final fight", the user, 2026-12-26.)

use super::under_fire;
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::play::combat::tactics::{self, Foe};
use crate::play::story;
use crate::play::story::walkthrough::{Goal, Objective};
use crate::play::Player;

/// Us, the intellect devourer freed on the ship: its GUID. (The story has no creature work the transponder: `TUT_Helm_AD_CreatureCantUseTransponder`.)
pub(super) const US: &str = "6ca92237-eb1e-4ed8-a1ee-18b3bef21558";
/// The share of its life under which Us is a match for nobody.
const US_HALE: f64 = 0.7;
/// What the names of the two cambions who come to the fight last hold.
const CAMBIONS: &str = "BackUpCambion";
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
/// The share of its life under which who stands by the transponder uses it at once.
const AT_ONCE: f64 = 0.5;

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
    let Some(o) = objective.filter(|o| under_fire(o, foes, player.state.round, player.falls)) else { return Ok(false) };
    let given_up = under_fire(o, foes, 0, player.falls);
    Ok(!leaves_it(player, who, o, given_up)?)
}

/// Whether it is the transponder `o` uses: whose turn finds them within a walk of it uses it at once.
pub(super) fn at_the_transponder(o: &Objective) -> bool {
    matches!(o.goal, Goal::Use(item) if item == TRANSPONDER)
}

/// Whether `who` leaves the transponder to another of the party or to a later round: only one goes, the nearest who has hands for it, the host last. (`given_up`: the fight is no more
/// fought, and it is used as soon as can be.)
fn leaves_it(player: &mut Player, who: &str, o: &Objective, given_up: bool) -> Result<bool, BridgeError> {
    if !at_the_transponder(o) {
        return Ok(false);
    }
    let host = player.story.host.clone().unwrap_or_default();
    let mut down = 0;
    let mut runner: Option<(i64, bool, String)> = None;
    for member in story::party(player)? {
        if player.bridge.hitpoints(&member)?.is_none_or(|hp| hp == 0) {
            down += 1;
            continue;
        }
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
    let hurt = tactics::health(player, who)?.is_some_and(|share| share < AT_ONCE);
    Ok(!given_up && !sets_out(player.state.round, needs, hurt, down > 1))
}

/// Whether `who` goes up to none of `foes` for now: Us never to the cambions, nor hurt; the others while the cambions are on their way to them. (The party ran fifteen metres to meet them,
/// farther from the transponder and one by one.)
pub(super) fn waits(player: &Player, who: &str, foes: &[Foe]) -> Result<bool, BridgeError> {
    let come = foes.iter().any(|f| f.name.contains(CAMBIONS));
    if same(who, US) {
        return Ok(come || tactics::health(player, who)?.is_some_and(|share| share < US_HALE));
    }
    Ok(come && player.state.round <= AWAITED.1 && foes.iter().all(|f| f.distance > AWAITED.0))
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
}
