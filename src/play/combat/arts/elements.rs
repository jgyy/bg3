//! What does an enemy no harm: fire on what is made of it, lightning on the bronze dragon's bones. (In Lorroakan's tower fireballs
//! were thrown at his elemental of fire, and at him while its likes lived and lent him their skins, 2026-12-16.)

use super::super::tactics::Foe;

/// What a spell hurts with, for the enemies proof against it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Element {
    /// fire
    Fire,
    /// cold
    Cold,
    /// lightning
    Lightning,
    /// poison
    Poison,
}

/// Parts of the spells' names that tell what they hurt with.
const TOLD_BY: [(&str, Element); 13] = [
    ("Fire", Element::Fire),
    ("Flam", Element::Fire),
    ("Burning", Element::Fire),
    ("ScorchingRay", Element::Fire),
    ("Cold", Element::Cold),
    ("Frost", Element::Cold),
    ("IceStorm", Element::Cold),
    ("Lightning", Element::Lightning),
    ("Shocking", Element::Lightning),
    ("WitchBolt", Element::Lightning),
    ("Poison", Element::Poison),
    ("Cloudkill", Element::Poison),
    ("RayOfSickness", Element::Poison),
];

/// Parts of the names of those proof against an element (bg3.wiki's pages of them).
const PROOF: [(&str, &[Element]); 14] = [
    // (The red dragon the brain holds atop it, its legs and head each a target of their own: fireballs, fire flasks and a flame
    // strike were thrown at it, 2026-12-17.)
    ("S_END_Dragon", &[Element::Fire]),
    ("FireMyrmidon", &[Element::Fire, Element::Poison]),
    ("WaterMyrmidon", &[Element::Poison]),
    ("EarthMyrmidon", &[Element::Poison]),
    ("AirMyrmidon", &[Element::Poison]),
    ("FireElemental", &[Element::Fire, Element::Poison]),
    ("SkeletalDragon", &[Element::Lightning, Element::Poison]),
    ("SteelWatch", &[Element::Poison]),
    ("Skeleton", &[Element::Poison]),
    ("Imp_", &[Element::Fire, Element::Poison]),
    ("Merregon", &[Element::Fire, Element::Poison]),
    ("GLO_Monitor", &[Element::Fire]),
    // (Raphael and the balls of flame that walk his halls: Gale threw two fireballs at one, 2026-12-26.)
    ("FlamingSphere", &[Element::Fire, Element::Poison]),
    ("Raphael", &[Element::Fire]),
];

/// Lorroakan, whom each of his elementals that still lives within thirty metres lends its own proof: which lends what.
const LENT: (&str, [(&str, Element); 4]) =
    ("LOW_Lorroakan_", [("FireMyrmidon", Element::Fire), ("WaterMyrmidon", Element::Cold), ("AirMyrmidon", Element::Lightning), ("EarthMyrmidon", Element::Poison)]);

/// Parts of the names of those fought beside powder with a captive tied over it: no fire is thrown at any of them. (Two fireballs at the mob about Volo's cart, eight barrels of smokepowder
/// under him and twelve hit points left to him: he was dead at the fight's end, and the save loaded, 2026-12-27.)
const BY_POWDER: [&str; 1] = ["S_LOW_VoloFate_"];

/// Whether `spell` does the enemy called `foe` any harm, and nobody the party is there to save, with `foes` in the fight.
pub(in crate::play::combat) fn harms(spell: &str, foe: &str, foes: &[Foe]) -> bool {
    let Some((_, element)) = TOLD_BY.iter().find(|(part, _)| spell.contains(part)) else { return true };
    if *element == Element::Fire && BY_POWDER.iter().any(|name| foe.contains(name)) {
        return false;
    }
    let proof = PROOF.iter().any(|(name, against)| foe.contains(name) && against.contains(element));
    let lent = foe.contains(LENT.0) && LENT.1.iter().any(|(lender, what)| what == element && foes.iter().any(|f| f.name.contains(lender)));
    !proof && !lent
}

/// Those of `afar` whom `spell` harms; all of them where it harms none (a blow that does nothing is struck sooner than none).
pub(in crate::play::combat) fn harmed(spell: &str, afar: &[Foe], foes: &[Foe]) -> Vec<Foe> {
    let some: Vec<Foe> = afar.iter().filter(|f| harms(spell, &f.name, foes)).cloned().collect();
    if some.is_empty() {
        afar.to_vec()
    } else {
        some
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy of this name.
    fn foe(name: &str) -> Foe {
        Foe { name: name.into(), distance: 5.0, hp: 60, seen: true, at: [5.0, 0.0, 0.0], asleep: false, controller: false, level: 1, whole: 1, guard: 0 }
    }

    #[test]
    fn no_fire_is_thrown_beside_volo_s_powder() {
        let mob = [foe("S_LOW_VoloFate_Thug_Ranged_01_x")];
        assert!(!harms("Projectile_Fireball", &mob[0].name, &mob) && !harms("Projectile_ScorchingRay", &mob[0].name, &mob));
        assert!(harms("Projectile_RayOfFrost", &mob[0].name, &mob) && harms("Projectile_Fireball", "S_LOW_Thug_x", &mob));
    }

    #[test]
    fn no_fire_is_thrown_at_fire() {
        let (wizard, fire, water) = (foe("S_LOW_Lorroakan_a9d4b71d"), foe("S_LOW_LorroakanFireMyrmidon_4f9f5fc9"), foe("S_LOW_LorroakanWaterMyrmidon_b9ed09f3"));
        let all = vec![wizard.clone(), fire.clone(), water.clone()];
        assert!(!harms("Projectile_Fireball", &fire.name, &all) && harms("Projectile_Fireball", &water.name, &all));
        assert!(!harms("Projectile_Fireball", &wizard.name, &all), "his elemental of fire lives");
        let fewer = vec![wizard.clone(), water.clone()];
        assert!(harms("Projectile_Fireball", &wizard.name, &fewer) && !harms("Projectile_RayOfFrost", &wizard.name, &fewer), "that one is dead, the water's not");
        assert!(harms("Projectile_MagicMissile", &wizard.name, &all) && harms("Projectile_EldritchBlast", &fire.name, &all));
        assert_eq!(harmed("Projectile_FireBolt", &all, &all).len(), 1, "the water alone");
        assert!(!harms("Projectile_Fireball", "S_LOW_HouseOfHope_FlamingSphere03_17d05a29", &all) && harms("Projectile_RayOfFrost", "S_LOW_HouseOfHope_FlamingSphere03_17d05a29", &all));
        assert_eq!(harmed("Projectile_FireBolt", std::slice::from_ref(&fire), &all).len(), 1, "sooner that than nothing");
    }
}
