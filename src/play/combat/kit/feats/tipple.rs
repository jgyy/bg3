//! Drinking on purpose, for two of the achievements ("although i have gotten all steam achievements, make sure all achievements are properly coded there
//! thanks", the user, 2026-12-24):
//! - "Punch Drunk": twenty enemies felled by somebody drunk. A bottle takes a bonus action and leaves its drinker drunk for two turns, which costs it
//!   checks of Dexterity and Charisma and no blow: one is drunk with a bonus action nothing else was found for, where an enemy near is about to fall;
//! - "Bottoms Up": a long rest on nothing but alcohol, forty supplies' worth. The cheap bottles, worth a supply each, are the ones drunk in fights, and
//!   the good ones are left for that night until it is had (see `crate::play::menus`).

use super::super::super::tactics::{Bonus, Foe};
use crate::bridge::BridgeError;
use crate::play::steam::earned::PUNCH_DRUNK;
use crate::play::Player;

/// The drinks worth one supply, by their templates.
const CHEAP: [&str; 13] = [
    "41b870c5-1c4b-4bcb-ae29-49b7b0ad6af5",
    "829f190b-e54b-4dfa-96c5-a554ac79518e",
    "325eb33f-47a7-41e2-8e92-5e52346c3fc6",
    "b6e4ab1f-6a0e-47fa-bc02-30a0b142bca6",
    "f4ced9b8-6da3-4cd7-a3e0-a1a0d5058ec4",
    "733d5d97-97ed-4918-bc2a-e6dd75cde58c",
    "f08cff83-241c-4b93-9e9a-5e06b292c689",
    "3525b96e-81ef-4411-960a-b1b305e139c6",
    "1be0fe60-4aa2-4941-a48b-130b334bddb5",
    "f703b4a2-900a-4e37-9571-3e18d2f4dede",
    "ba6424eb-5f8e-44f8-ae60-96c5b615e67f",
    "27f5f392-7d66-4929-a50d-a33f00fbf4b7",
    "ec35918f-1856-45ec-a92e-cbd5a6c80411",
];
/// The life of an enemy that is about to fall to the next blow, at the most.
const ABOUT_TO_FALL: i64 = 18;
/// How near such an enemy stands for the drinker to have it next, in metres.
const NEXT: f64 = 9.0;

/// Whether one of `foes` is about to fall, and near.
fn prey(foes: &[Foe]) -> bool {
    foes.iter().any(|e| e.seen && !e.asleep && e.hp > 0 && e.hp <= ABOUT_TO_FALL && e.distance <= NEXT)
}

/// The bottle `who`, a bonus action to spare, drinks out of its own pack to be drunk at its next blows, while "Punch Drunk" is not had.
pub(super) fn tipple(player: &mut Player, who: &str, foes: &[Foe]) -> Result<Option<Bonus>, BridgeError> {
    // (Once is enough: a thief's two bonus actions were both drunk away, 2026-12-30.)
    if !prey(foes) || player.steam.had(PUNCH_DRUNK) || player.bridge.has_status(who, "DRUNK")? {
        return Ok(None);
    }
    let asked: Vec<(&str, &str)> = CHEAP.iter().map(|template| (*template, who)).collect();
    Ok(player.bridge.items_in_inventories(&asked)?.into_iter().flatten().next().map(|bottle| Bonus::Use(bottle, "a bottle of drink (the achievement \"Punch Drunk\")", false)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy of these life and distance, seen and awake.
    fn foe(hp: i64, distance: f64) -> Foe {
        Foe { name: "S_Goblin".into(), distance, hp, seen: true, at: [0.0; 3], asleep: false, controller: false, level: 1, whole: 1, guard: 0 }
    }

    #[test]
    fn a_bottle_is_drunk_only_where_an_enemy_near_is_about_to_fall() {
        assert!(prey(&[foe(60, 2.0), foe(7, 4.0)]));
        assert!(!prey(&[foe(60, 2.0), foe(7, 20.0)]), "the weak one is too far off");
        assert!(!prey(&[foe(0, 2.0)]), "dead already");
        assert!(!prey(&[]));
    }
}
