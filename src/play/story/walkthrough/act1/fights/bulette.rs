//! The Underdark's bulette (Act1_UND_Bulette.txt; bg3.wiki, "Bulette", "Underdark"): a level-5 monstrosity of 125 hit points that is not on the map
//! until the party enters one of the zones the story set for it, and that no hunt can seek because it is not there to be seen.
//!
//! What the script does: each of five spawn zones (`S_UND_Bulette_SpawnTrigger_001`..`005`) names a helper where the bulette leaps up from under the
//! ground (`Projectile_Jump_Bulette_Spawn`) as soon as a party member enters the zone, and a combat arena (`S_UND_Bulette_CombatArena_001`..`005`)
//! round it; the first time is a cinematic, after it the burrowing beast comes up again at the next zone entered (`UND_Bulette_State_Burrowing`) until
//! it is perma-defeated (`UND_Bulette_State_HasBeenPermaDefeated`). The fourth and fifth zones have it join a fight of the hook horror hunter's and of
//! the minotaur's (`DB_UND_Bulette_NPCCombatJoin`). The wiki puts its scripted appearances at about (120, -175) and (160, -150) in the Underdark.
//!
//! The fight (bg3.wiki, "Bulette (creature)", researched for the lost-fights rule): level 5, armour class 17, 125 hit points (87 on Explorer, 162 on
//! Tactician), 150 experience when killed. It burrows (`Burrow`) and comes up under the party, and it heals as it leaves a fight by burrowing unless
//! it carries Bone Chilled (Chill Touch) or an Arrow of Ilmater (nothing here applies them: the fight's own spell choice is left to `combat`).
//! Its `Territorial` passive makes it go for other monstrosities first, so a fight beside the hook horrors the wiki advises to use goes better than
//! one in the open; the party cannot arrange that, so it fights it where it comes up, never in a corridor, with every spell slot (`rested`), and
//! the plan in `combat::plans` strikes it before the hook horror hunter and the minotaur that its fourth and fifth zones add to the fight.
//!
//! The three first zones are walked to (the others are met by exploring, with the hook horrors' den and the minotaur's); each is done with when the
//! party has entered it, or at once when the beast is dead.

use super::super::*;

/// Set once the bulette is dead for good (Act1_UND_Bulette.txt:158-170).
const DEAD: &str = "UND_Bulette_State_HasBeenPermaDefeated_a7a88648-acfc-443f-80ea-f4195217f7be";
/// The first spawn zone.
const ZONE_1: &str = "S_UND_Bulette_SpawnTrigger_001_b8c45b76-79f5-4eab-b097-5a3843b4d014";
/// The second spawn zone.
const ZONE_2: &str = "S_UND_Bulette_SpawnTrigger_002_3ae721bb-9921-4031-bda2-dff932508c1f";
/// The third spawn zone.
const ZONE_3: &str = "S_UND_Bulette_SpawnTrigger_003_279db630-40b9-4462-81f1-b143dae4691e";

/// How near the party comes to a zone's centre: inside the trigger.
const INSIDE: f64 = 4.0;

/// The walk through the bulette's zones, each a side matter given up sooner than the story waits on it.
pub(crate) const LINE: &[Objective] = &[
    Objective {
        optional: true,
        rested: true,
        ..plain("wake the bulette in the Underdark's first burrow", "WLD_Main_A", Goal::Reach(ZONE_1, INSIDE), Done::Either(&Done::Flag(DEAD), &Done::Near(ZONE_1, 6.0)))
    },
    Objective {
        optional: true,
        rested: true,
        ..plain("wake the bulette in the Underdark's second burrow", "WLD_Main_A", Goal::Reach(ZONE_2, INSIDE), Done::Either(&Done::Flag(DEAD), &Done::Near(ZONE_2, 6.0)))
    },
    Objective {
        optional: true,
        rested: true,
        ..plain("wake the bulette in the Underdark's third burrow", "WLD_Main_A", Goal::Reach(ZONE_3, INSIDE), Done::Either(&Done::Flag(DEAD), &Done::Near(ZONE_3, 6.0)))
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_zone_is_done_with_when_the_beast_is_dead_or_the_zone_entered() {
        for o in LINE {
            assert!(o.optional, "{} is left when nothing comes of it", o.name);
            assert!(matches!(o.done, Done::Either(Done::Flag(DEAD), Done::Near(..))), "{}", o.name);
        }
    }
}
