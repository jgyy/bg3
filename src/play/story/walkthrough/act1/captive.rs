//! Two of the first act's quests that end among the goblins: "Save the Goblin Sazza" (Act1_DEN_CapturedGoblin.txt) and "Seek Help from the Priestess" (Act1_GOB_Priestess.txt).
//!
//! No run but the achievement's branch had freed Sazza, and none had asked Gut for anything before she was struck down (the audit of 2026-12-28). Sazza is led out by the passage under the
//! grove once its statues are still and the druid Findal is home, right before the party goes to her tribe's camp, and spoken for before Minthara ("Saved"); it costs about a point of
//! approval each with Lae'zel, Karlach and Wyll. Gut is asked for a healer while her camp is at peace, and never drunk with; struck down after it she ends her quest ("PriestessDied").

use super::super::branches::sazza::{IN_PASSAGE, NEVER, RELEASED, SAYS, SHOT, TO_THE_DROW};
use super::super::*;
use super::goblins::GOBLIN_LEADERS;
use super::grove::FINDAL_HOME;
use super::LEADERS_DEAD;

/// The druid under the grove is safe and home, she was not shot, and the goblins' leaders live: the passage is clear, and she has a tribe to go back to.
const TIME_FOR_HER: Done = Done::Both(&Done::Flag(FINDAL_HOME.0), &Done::Both(&Done::Unset(SHOT), &Done::Unset(LEADERS_DEAD)));

/// She is out of her cage, and the party in the passage. (The passage alone is walked for its statues too: the forest door was gone out by for her while she lay shot in her cage, and the party
/// set out to walk nine hundred metres round to go out by it again, 2026-12-28.)
const LED_BELOW: Done = Done::Both(&RELEASED, &IN_PASSAGE);

/// The step of the branch, `of`, as the main line has it, under a name of its own: left where it does not come off, and only while there is time for her.
const fn kept(name: &'static str, of: &Objective) -> Objective {
    Objective {
        name,
        optional: true,
        prefer: SAYS,
        avoid: NEVER,
        // (What a step of the branch waits for holds only once the one before it is done, which begins with the time for her.)
        needs: match of.needs {
            Some(&Done::Near(..)) => Some(&LED_BELOW),
            Some(needs) => Some(needs),
            None => Some(&TIME_FOR_HER),
        },
        ..*of
    }
}

/// The way from her cage to her tribe.
pub(crate) const FREED: &[Objective] = &[
    kept("step between Arka's crossbow and Sazza", &TO_THE_DROW[1]),
    kept("open Sazza's cage", &TO_THE_DROW[2]),
    kept("have Sazza come along", &TO_THE_DROW[3]),
    kept("lead Sazza down into the passage under the grove", &TO_THE_DROW[4]),
    kept("lead Sazza out by the passage's forest door", &TO_THE_DROW[5]),
    kept("meet Sazza again before the goblins' camp", &TO_THE_DROW[6]),
];

/// Within the temple: past its guard, and before the drow.
pub(crate) const SPOKEN_FOR: &[Objective] = &[kept("talk the temple's guard into letting Sazza by", &TO_THE_DROW[8]), kept("speak for Sazza before Minthara", &TO_THE_DROW[9])];

/// The step that asks Gut for help.
pub(crate) const GUT_ASKED: &str = "ask the priestess Gut for a healer";

/// Gut is asked: her brand is refused or taken as she offers it, her draught never.
pub(crate) const HEALER: Objective = Objective {
    optional: true,
    needs: Some(&Done::Unset(LEADERS_DEAD)),
    prefer: &["hold out your hand", "i need a healer", "any help would be appreciated", "looking for a healer", "fix whatever's causing those shadows", "do what you can", "talk privately"],
    avoid: &["rather not", "burn me for life", "spill your guts", "time to die", "you die here", "ready to kill you", "prepare to attack", "drink", "leave"],
    ..plain(
        GUT_ASKED,
        "WLD_Main_A",
        Goal::Talk(GOBLIN_LEADERS[0]),
        Done::Either(&Done::Step("GLO_Tadpole_SUB_Priestess", "GotBranded"), &Done::Either(&Done::Dead(GOBLIN_LEADERS[0]), &Done::Flag(LEADERS_DEAD))),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sazza_is_led_home_before_her_chiefs_fall() {
        let at = |name: &str| MAIN_LINE.iter().position(|o| o.name == name).unwrap_or_else(|| panic!("no step {name}"));
        for pair in FREED.windows(2).chain(SPOKEN_FOR.windows(2)) {
            assert!(at(pair[0].name) < at(pair[1].name));
        }
        assert!(at("hear the druid Findal's thanks") < at(FREED[0].name), "the statues hurl flames till then");
        assert!(at(FREED[5].name) < at("enter the goblins' temple") && at("enter the goblins' temple") < at(SPOKEN_FOR[0].name));
        let struck = at("strike down the goblins' priestess");
        assert!(at(SPOKEN_FOR[1].name) < struck && at(GUT_ASKED) < struck);
        assert!(FREED.iter().chain(SPOKEN_FOR).all(|o| o.optional && o.needs.is_some()), "a line that never has her goes on");
        assert!(!FREED.iter().any(|o| matches!(o.needs, Some(Done::Near(..)))), "nobody is led out who was not let out of the cage");
    }
}
