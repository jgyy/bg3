//! Silence over one who speaks a chant that kills at its end. (The Farslayer of Bhaal chants for seven rounds, then a word of
//! power kills whoever of the party he has marked and has not a hundred and one hit points left. Act3b_LOW_BhaalApproach.txt and
//! the status' own data: the chant ends where he is silenced, knocked down, stunned, frightened, or struck at by hand.)
//!
//! And daylight over the darkness an enemy casts, in which nobody sees whom to strike. (Viconia's fidelians laid theirs over the whole hall: eighteen of them within
//! eighteen metres and none in sight, and the party walked about in it for three rounds, 2026-12-25; bg3.wiki "Viconia DeVir/Combat".)

use super::{apart, cast_at};
use crate::bridge::osi::{guid, Pos};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::tactics::{self, Foe, SPELL_RANGE};
use crate::play::combat::{can_cast, closing, Turn, LOG, WELL_WITHIN};
use crate::play::story::chart;
use crate::play::{Player, Step};

/// A cleric's silence: a sphere of six metres no word is spoken in.
pub(super) const SILENCE: &str = "Target_Silence";
/// Those who chant, by a part of the name, and the status each bears while it does.
const CHANTERS: [(&str, &str); 1] = [("S_LOW_UndercityRuins_Cultist_Sniper", "LOW_BHAALCULTIST_SNIPING_AIMING")];

/// Has `who` silence one of `foes` who chants, or walk to where it can, whatever else it keeps in mind (the chant's end is
/// worse than the end of any spell); the step, or None when nobody chants, or `who` has no silence to cast.
pub(in crate::play::combat) fn hush(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe], movement: f64) -> Result<Option<Step>, BridgeError> {
    if t.actions == 0 || !t.knows.as_ref().is_some_and(|k| k.contains(&SILENCE)) {
        return Ok(None);
    }
    let mut chanting = None;
    for (marks, status) in CHANTERS {
        if let Some(foe) = foes.iter().find(|f| f.name.contains(marks)) {
            if player.bridge.has_status(&foe.name, status)? {
                chanting = Some(foe);
            }
        }
    }
    let Some(foe) = chanting else { return Ok(None) };
    let minded = player.combat.concentrating.remove(guid(who));
    let Some(cost) = can_cast(player, who, t, SILENCE, 0.0)? else {
        if minded {
            player.combat.concentrating.insert(guid(who).to_string());
        }
        return Ok(None);
    };
    if foe.distance > SPELL_RANGE {
        if minded {
            player.combat.concentrating.insert(guid(who).to_string());
        }
        let near = closing::walk_nearer(player, who, t, &foe.name, foe.at, foe.distance, SPELL_RANGE - WELL_WITHIN, movement)?;
        return Ok(near.then(|| Step::Acted(format!("walked towards {}, to silence it", foe.name))));
    }
    log_info!(LOG, "{who} casts {SILENCE} over {}, who chants ({:.0} m away)", foe.name, foe.distance);
    cast_at(player, who, t, SILENCE, &cost, foe.at)?;
    Ok(Some(Step::Acted(format!("silenced {}", foe.name))))
}

/// Daylight: a sphere of fifteen metres in which no magical darkness holds, cast at the ground.
pub(super) const DAYLIGHT: &str = "Target_Daylight";
/// How many enemies within a spell's range and out of sight make a darkness worth the action, and how many of the party blinded by it.
const HIDDEN: (usize, usize) = (3, 2);
/// How many rounds it is left at the one daylight, wherever it was cast.
const LIT: i64 = 3;
/// How far from the middle of the darkness it is cast at the most (three metres of its fifteen kept for the cloud's own width), how far from anybody's feet, and how far from the caster it is
/// looked for, in metres. (It wants a spot nobody stands on, and one in the light: nothing is aimed into a magical darkness or out of it, and cast at the darkness itself it was refused every
/// time, in nine fights, the cleric's action lost with it, 2026-12-31.)
const FREE: (f64, f64, f64) = (12.0, 1.5, 14.0);

/// The spot of `ground` nearest to `from`, no farther than it may be from `middle`, that nobody of `folk` stands on.
fn free_spot(from: Pos, middle: Pos, ground: &[Pos], folk: &[Pos]) -> Option<Pos> {
    let free = ground.iter().filter(|spot| apart(middle, **spot) <= FREE.0 && folk.iter().all(|at| apart(*at, **spot) > FREE.1));
    free.min_by(|a, b| apart(**a, from).total_cmp(&apart(**b, from))).copied()
}

/// The one of `dark` with the most of the others within a cloud's reach: the middle of the darkness.
fn thickest(dark: &[Pos]) -> Option<Pos> {
    dark.iter().max_by_key(|at| dark.iter().filter(|other| apart(**at, **other) <= FREE.0).count()).copied()
}

/// The game refused `spell`: where that was the daylight, it is cast again in the next round, not in the fourth.
pub(in crate::play::combat) fn unlit(player: &mut Player, spell: &str) {
    if spell == DAYLIGHT {
        player.combat.walls.lit = Some(player.state.round + 1 - LIT);
    }
}

/// Has `who` cast daylight where it or the enemies about it stand in a darkness that hides them: three of `foes` or more within a spell's range, and fewer in
/// sight than not. The step, or None where nothing of the kind is so, or `who` has none to cast.
pub(in crate::play::combat) fn light(player: &mut Player, who: &str, t: &mut Turn, foes: &[Foe]) -> Result<Option<Step>, BridgeError> {
    let round = player.state.round;
    if t.actions == 0 || t.blows > 0 || !t.knows.as_ref().is_some_and(|k| k.contains(&DAYLIGHT)) || player.combat.walls.lit.is_some_and(|lit| round - lit < LIT && round >= lit) {
        return Ok(None);
    }
    let near = |seen: bool| foes.iter().filter(move |f| !f.asleep && f.distance <= SPELL_RANGE && f.seen == seen);
    if near(false).count() < HIDDEN.0 {
        return Ok(None);
    }
    let gloom = closing::gloom(player, who, foes)?;
    if !dark_enough(near(false).count(), near(true).count(), gloom.own) {
        return Ok(None);
    }
    let hidden = near(false).count();
    // (Over the thick of it, from where the caster sees: one who stands in it itself gets out first, see `closing::out_of_the_dark`.)
    let (Some(from), Some(middle)) = (player.bridge.position(who)?, thickest(&gloom.dark)) else { return Ok(None) };
    let mut folk = tactics::bystanders(player, who, foes, true)?;
    folk.extend(foes.iter().map(|f| f.at));
    folk.push(from);
    let ground: Vec<Pos> = chart::footholds(player, from, FREE.2, chart::FOOTHOLDS).into_iter().filter(|spot| gloom.lit(*spot)).collect();
    let Some(at) = free_spot(from, middle, &ground, &folk).filter(|_| gloom.lit(from)) else { return Ok(None) };
    let Some(cost) = can_cast(player, who, t, DAYLIGHT, 0.0)? else { return Ok(None) };
    log_info!(LOG, "{who} casts {DAYLIGHT} beside the darkness ({:.0} m from its middle): {hidden} enemies near and out of sight, {} of the party blinded", apart(at, middle), gloom.own);
    player.combat.walls.lit = Some(round);
    cast_at(player, who, t, DAYLIGHT, &cost, at)?;
    Ok(Some(Step::Acted("cast daylight into the darkness".into())))
}

/// Whether so many enemies near and `hidden`, beside so many in sight, or so many of the party `blinded` make a darkness worth an action.
fn dark_enough(hidden: usize, seen: usize, blinded: usize) -> bool {
    hidden >= HIDDEN.0 && (hidden > seen || blinded >= HIDDEN.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_darkness_is_lit_where_it_hides_more_than_are_seen() {
        assert!(dark_enough(18, 0, 0) && dark_enough(9, 4, 0) && dark_enough(4, 11, 2));
        assert!(!dark_enough(2, 0, 3) && !dark_enough(4, 11, 1));
    }

    #[test]
    fn daylight_is_cast_by_the_caster_and_near_enough_to_the_darkness() {
        let ground = [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [6.0, 0.0, 0.0]];
        assert_eq!(free_spot([0.0; 3], [10.0, 0.0, 0.0], &ground, &[[0.0; 3]]), Some([2.0, 0.0, 0.0]), "not at the caster's own feet");
        assert_eq!(free_spot([0.0; 3], [16.0, 0.0, 0.0], &ground, &[[0.0; 3]]), Some([6.0, 0.0, 0.0]), "nearer, for its light to get there");
        assert_eq!(free_spot([0.0; 3], [30.0, 0.0, 0.0], &ground, &[[0.0; 3]]), None);
        assert_eq!(thickest(&[[0.0; 3], [20.0, 0.0, 0.0], [24.0, 0.0, 0.0], [28.0, 0.0, 0.0]]).map(|at| at[0] >= 20.0), Some(true));
        assert_eq!(thickest(&[]), None);
    }
}
