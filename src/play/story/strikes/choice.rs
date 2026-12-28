//! Who of the party casts what from afar at an objective's target: whoever has it in sight, the spell that harms it most.

use super::super::{Objective, LOG, RANGED_CANTRIPS};
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::combat::acting::CULL;
use crate::play::combat::things;
use crate::play::Player;

/// Who casts which spell at `obj` for the objective `o`, the host `who` first among those who see it: at a thing what does the most to it (see [`things::breaker`]), at one alive a cantrip.
/// None where nobody has anything that harms it.
pub(in crate::play::story) fn ranged(player: &mut Player, o: &Objective, who: &str, obj: &str) -> Result<Option<(String, String)>, BridgeError> {
    if let Some((by, cast, ..)) = player.story.shot.flying.as_ref().filter(|(_, _, at, ..)| same(at, obj)) {
        return Ok(Some((by.clone(), cast.clone())));
    }
    let mut casters = Vec::new();
    for member in std::iter::once(who.to_string()).chain(player.story.companions().into_iter().filter(|c| !same(c, who))) {
        if same(&member, who) || player.bridge.in_party(&member)? && player.bridge.hitpoints(&member)?.is_some_and(|hp| hp > 0) {
            let hidden = !player.bridge.sees(&member, obj)?;
            casters.push((hidden, member));
        }
    }
    casters.sort_by_key(|(hidden, _)| *hidden);
    if player.bridge.is("IsCharacter", obj)? {
        // (Cull the Weak bursts from the one it kills: Wyll's Eldritch Blast struck the guilty one of the three suspects in the Wyrmway, and the two innocent, one hit point each, fell to the
        // 2 and 3 points of psychic harm about it: the trial was lost and a save loaded, 2026-12-28.)
        if !o.undo.is_empty() {
            let mut bursts = Vec::new();
            for (_, member) in &casters {
                bursts.push(player.bridge.has_passive(member, CULL)?);
            }
            casters = last(casters, &bursts);
        }
        for spell in RANGED_CANTRIPS.into_iter().filter(|spell| !player.story.shot.useless(spell, obj)) {
            for (_, caster) in &casters {
                if player.bridge.has_spell(caster, spell)? {
                    return Ok(Some((caster.clone(), spell.to_string())));
                }
            }
        }
        return Ok(None);
    }
    // (One who sees it before one who does more to it from behind a wall.)
    let seen = casters.iter().any(|(hidden, _)| !hidden);
    let casters: Vec<String> = casters.into_iter().filter(|(hidden, _)| !seen || !hidden).map(|(_, member)| member).collect();
    let haste = player.story.holding_inn.0;
    let Some(best) = things::breaker(player, &casters, obj, haste, |player, spell| player.story.shot.useless(spell, obj))? else { return Ok(None) };
    if player.story.shot.pays.as_ref().is_none_or(|(at, order, ..)| at != obj || *order != best.order) {
        log_info!(LOG, "{}: {} of {}'s does the most to {obj}, {:.0} hit points a cast", o.name, best.order, best.by, best.does);
    }
    player.story.shot.pays = Some((obj.to_string(), best.order.clone(), best.spell, best.paid));
    Ok(Some((best.by, best.order)))
}

/// Those of `list` for whom `is` holds set behind the others, the order otherwise kept.
fn last<T>(list: Vec<T>, is: &[bool]) -> Vec<T> {
    let (behind, before): (Vec<_>, Vec<_>) = list.into_iter().zip(is).partition(|(_, is)| **is);
    before.into_iter().chain(behind).map(|(one, _)| one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_harms_those_about_shoots_after_the_others() {
        assert_eq!(last(vec!["Wyll", "Gale", "Lae'zel", "Shadowheart"], &[true, false, true, false]), ["Gale", "Shadowheart", "Wyll", "Lae'zel"]);
        assert_eq!(last(vec!["Wyll"], &[true]), ["Wyll"], "alone, all the same");
    }
}
