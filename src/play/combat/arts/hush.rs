//! Silence over one who speaks a chant that kills at its end. (The Farslayer of Bhaal chants for seven rounds, then a word of
//! power kills whoever of the party he has marked and has not a hundred and one hit points left. Act3b_LOW_BhaalApproach.txt and
//! the status' own data: the chant ends where he is silenced, knocked down, stunned, frightened, or struck at by hand.)

use super::cast_at;
use crate::bridge::osi::guid;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::tactics::{Foe, SPELL_RANGE};
use crate::play::combat::{can_cast, closing, Turn, LOG, WELL_WITHIN};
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
