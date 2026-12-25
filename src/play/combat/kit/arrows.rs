//! The special arrows: one the pack holds is loosed in place of a plain shot at a hard fight, and at any fight of the last land.
//!
//! Each strikes as the weapon does, with something added (`Spell_Projectile.txt`: `Projectile_ArrowOf...`; bg3.wiki, Arrows): a slaying
//! arrow twice the weapon's harm to its kind, the smokepowder arrow 8d6 over five metres, the many-targets arrow the enemies beside,
//! the elements 2d4 over two metres. Like a scroll's, its spell is cast and the arrow spent. (Tav went up on the netherbrain with
//! fourteen of them unused, 2026-12-22: "its already closing in final battle just spam all the finite items resources", the user.)
//! Those with no harm in them (dispelling, teleportation, darkness) stay in the quiver.

use super::super::tactics::{self, Foe};
use super::{hard, short, spend, spends, LOG};
use crate::bridge::osi::flat_distance;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::Player;

/// Whom an arrow is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Prey {
    /// anybody
    Any,
    /// the undead
    Undead,
    /// humanoids
    Humanoid,
    /// those whose names hold one of these
    Named(&'static [&'static str]),
}

/// A special arrow.
struct Arrow {
    /// its template
    template: &'static str,
    /// the spell it is loosed with
    spell: &'static str,
    /// how far about the one struck it does harm, in metres (none but the one struck: nought)
    radius: f64,
    /// whom it is for
    prey: Prey,
}

/// An arrow of `template`, loosed with `spell`, that does harm within `radius` metres of `prey` it strikes.
const fn arrow(template: &'static str, spell: &'static str, radius: f64, prey: Prey) -> Arrow {
    Arrow { template, spell, radius, prey }
}

/// What the names of the mind flayers and their kind hold.
const ABERRATIONS: Prey = Prey::Named(&["MindFlayer", "Mindflayer", "Illithid", "Intellect", "Tentacle", "Brain", "Beholder"]);
/// What the names of fiends hold.
const FIENDS: Prey = Prey::Named(&["Devil", "Imp_", "Cambion", "Hellsboar", "Merregon", "Demon", "Raphael"]);
/// What the names of constructs hold.
const CONSTRUCTS: Prey = Prey::Named(&["SteelWatch", "Construct", "Animated", "Golem"]);
/// What the names of dragons hold.
const DRAGONS: Prey = Prey::Named(&["Dragon", "Ansur"]);

/// The arrows, best first: those that slay a kind, the one that bursts, the one that leaps on, then the elements.
const ARROWS: [Arrow; 15] = [
    arrow("ARR_Arrow_Of_Aberration_Slaying_1545f451-3fc5-4c1b-970e-572f9ace630c", "Projectile_ArrowOfAberrationSlaying", 0.0, ABERRATIONS),
    arrow("ARR_Arrow_Of_Dragon_Slaying_437835b4-0d13-47b7-8aca-5da4f948783b", "Projectile_ArrowOfDragonSlaying", 0.0, DRAGONS),
    arrow("ARR_Arrow_Of_Undead_Slaying_ae58df6b-0fc9-48ff-9d36-52bf9bc22204", "Projectile_ArrowOfUndeadSlaying", 0.0, Prey::Undead),
    arrow("ARR_Arrow_Of_Fiend_Slaying_04ba10a0-ca33-47e6-9810-0b7234700c4a", "Projectile_ArrowOfFiendSlaying", 0.0, FIENDS),
    arrow("ARR_Arrow_Of_Construct_Slaying_86a4dd98-80b1-4778-b498-e3a49b1dec37", "Projectile_ArrowOfConstructSlaying", 0.0, CONSTRUCTS),
    arrow("ARR_Arrow_Of_Humanoid_Slaying_3c2c6a61-e348-4222-9ba3-58a4d49d558c", "Projectile_ArrowOfHumanoidSlaying", 0.0, Prey::Humanoid),
    arrow("ARR_Arrow_Of_Smokepowder_0788a2bb-c732-4ebb-abf9-2ef150f509be", "Projectile_ArrowOfSmokepowder", 5.0, Prey::Any),
    arrow("ARR_Arrow_Of_Ricochet_b11b3f7f-d8ec-41db-93b9-24474aea31e3", "Projectile_ArrowOfRicochet", 0.0, Prey::Any),
    arrow("ARR_Arrow_Of_Wraiths_Embrace_a61c8248-1595-450f-bcc9-2ed1d9853739", "Projectile_ArrowOfWraithsEmbrace", 0.0, Prey::Any),
    arrow("ARR_Arrow_Of_Lightning_1b0f095b-cb22-4bf9-aecf-4e5a26504ec8", "Projectile_ArrowOfLightning", 2.0, Prey::Any),
    arrow("ARR_Arrow_Of_Acid_0bfb72d2-0e8e-4d16-aeae-3159b0d4b195", "Projectile_ArrowOfAcid", 2.0, Prey::Any),
    arrow("ARR_Arrow_Of_Ice_2e297d80-823b-4200-926e-6ca23f488090", "Projectile_ArrowOfIce", 2.0, Prey::Any),
    arrow("ARR_Arrow_Of_Fire_9a142fae-bcea-4e88-a407-16d3b27468b9", "Projectile_ArrowOfFire", 2.0, Prey::Any),
    // (Knocks whoever is struck five metres back: off a roof, down to the party.)
    arrow("ARR_Arrow_Of_Detonation_a0985797-4ec7-475c-8e11-0361e387f39a", "Projectile_ArrowOfDetonation", 0.0, Prey::Any),
    arrow("ARR_Arrow_Of_Antimagic_c9871e4a-633e-4b81-9115-8ffd0f69ee6a", "Projectile_ArrowOfAntimagic", 0.0, Prey::Any),
];

/// The templates of the arrows (handed round to those who fight with weapons: see `crate::play::pack`).
pub(crate) fn arrows() -> Vec<&'static str> {
    ARROWS.iter().map(|a| a.template).collect()
}

/// Those bought, and how many of each: the one that bursts, the one that leaps on, the elements.
pub(super) fn shopping() -> Vec<(&'static str, i64)> {
    ARROWS.iter().filter(|a| matches!(a.prey, Prey::Any) && !a.spell.contains("Antimagic")).map(|a| (a.template, 2)).collect()
}

/// Whether an arrow for `prey` tells on the enemy called `name`.
fn tells(prey: Prey, name: &str) -> bool {
    match prey {
        Prey::Any => true,
        Prey::Undead => tactics::undead(name),
        Prey::Humanoid => tactics::humanoid(name),
        Prey::Named(kinds) => kinds.iter().any(|k| name.contains(k)),
    }
}

/// The spell `who` shoots at `enemy` with in place of `spell`: a plain shot at a hard fight against `foes` is made with the best special
/// arrow its pack holds that tells on the enemy and does no harm to a friend beside it, and the arrow is spent; any other stays as it is.
pub(in crate::play::combat) fn nock(player: &Player, who: &str, spell: &'static str, enemy: &Foe, foes: &[Foe]) -> Result<&'static str, BridgeError> {
    if spell != tactics::SHOT || !(hard(foes) || spends(player, foes)) {
        return Ok(spell);
    }
    let carried = player.bridge.items_in_inventories(&ARROWS.iter().map(|a| (a.template, who)).collect::<Vec<_>>())?;
    if !carried.iter().any(Option::is_some) {
        return Ok(spell);
    }
    let friends = tactics::friends(player, who, foes)?;
    let clear = |a: &Arrow| a.radius == 0.0 || friends.iter().all(|f| flat_distance(*f, enemy.at) > a.radius + tactics::CLEAR_OF_BLAST);
    let fit = |a: &Arrow| tells(a.prey, &enemy.name) && clear(a) && super::super::arts::harms(a.spell, &enemy.name, foes);
    let Some((chosen, _)) = ARROWS.iter().zip(carried).find(|(a, item)| item.is_some() && fit(a)) else { return Ok(spell) };
    log_info!(LOG, "{who} looses {} at {}", short(chosen.template), enemy.name);
    spend(player, who, chosen.template)?;
    Ok(chosen.spell)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_arrow_has_its_spell_and_those_that_slay_tell_on_their_kind_alone() {
        for a in &ARROWS {
            assert!(a.spell.starts_with("Projectile_ArrowOf") && short(a.template).len() + 37 == a.template.len(), "{}", a.template);
        }
        assert!(tells(ABERRATIONS, "S_END_HighHallInterior_MindFlayer_001") && !tells(ABERRATIONS, "QUEST_END_Thrall_Barbarian"));
        assert!(tells(Prey::Any, "QUEST_END_Thrall_Barbarian") && !tells(Prey::Undead, "QUEST_END_Thrall_Barbarian"));
    }
}
