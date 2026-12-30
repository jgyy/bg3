//! What pays in the first act and no other step brought on ("it is possible to level 7 by end of act 1 ... make sure codes for every possible exp gain is all written", the user, 2026-12-28).
//!
//! Found by asking the game, with everything else of Lae'zel's run done, who of the act's folk had never paid the party anything. Most of what looks left out there is paid without a blow (the
//! toll collector talked to death, Oliver laid to rest, the githyanki patrol sent off: the scripts' `PROC_PeacefulResolve` gives what the fight would). What was truly left: the dead True
//! Soul's brother and sister before the owlbear's cave, whom the party orders about for two hundred points from the fifth level on (Act1_FOR_DeathOfATrueSoul.txt), and the slavers who
//! stay at Grymforge once Nere is dead and the gnomes are free (Act1_UND_DuergarCamp_Misc.txt): twos and threes at their posts, seventy-five points a head. And the goblins' own camp, once its
//! leaders are dead.

use super::super::*;

/// The hunt of the goblins' camp once their leaders have fallen. (Thirty-five of its goblins stood about, enemies all, twenty points a head and the ogre more, seven hundred together, with the
/// party seven hundred short of the fifth level: the hunt over the whole land walks no more than sixty metres for a goblin and went to none: "getting close to level 5 faster farm the exp", the
/// user, 2026-12-28.)
pub(in crate::play::story::walkthrough) const CAMP_LEFT: &str = "wipe out what is left of the goblins' camp";
/// The hunt of those left at their posts in the temple behind it.
pub(in crate::play::story::walkthrough) const TEMPLE_LEFT: &str = "strike down the last guards of the goblins' temple";
/// The camp's waypoint, and how far about it its goblins stand, in metres.
const CAMP: (&str, f64) = ("S_GOB_WaypointShrine_28452bb5-8d27-4514-acb8-34c453e2cac4", 65.0);
/// One of the two who guard the temple's door from within, and how far about it the last of the others stand.
const TEMPLE: (&str, f64) = ("S_GOB_GuardTense_97409af2-6e52-4e9d-83df-bd4827ca7992", 120.0);

/// A hunt over the ground about a place of the goblins, for whoever is left there once their leaders are dead.
const fn goblins_left(name: &'static str, about: (&'static str, f64)) -> Objective {
    Objective { optional: true, needs: Some(&Done::Flag(LEADERS_DEAD)), ground: Ground::Around(about.0, about.1), ..plain(name, "WLD_Main_A", Goal::Hunt, Done::GivenUp(name)) }
}

/// The step at which the True Soul's kin are given their orders.
pub(in crate::play::story::walkthrough) const TRUE_SOULS: &str = "send the True Soul's kin on their way";
/// Edowin's sister, who speaks to whoever comes within eight metres.
const BRYNNA: &str = "S_FOR_PriestConqueringGod_001_2c9b967d-fbaa-43c0-9461-3e1598b5fbe1";
/// The two were sent home, into the owlbear's cave, or left for the goblins' camp by themselves.
const SENT: Done = Done::Either(
    &Done::Flag("WLD_PriestsConqueringGod_LeaveLevel_3ec19923-caf7-4aa6-b04a-a0c84e709dca"),
    &Done::Either(
        &Done::Flag("FOR_PriestsConqueringGod_Global_GoToOwlbearCave_8ec1f489-609b-a15d-56d7-b16ffb2f9a2f"),
        &Done::Either(&Done::Flag("WLD_PriestsConqueringGod_GoToGoblinCamp_108030df-f5f1-e7da-dbd6-0d92e0e32189"), &Done::Dead(BRYNNA)),
    ),
);

/// The gnomes are free, and Nere is dead: nothing at Grymforge hangs on its duergar any more.
const NOTHING_HANGS_ON_THEM: Done = Done::Both(&GNOMES_SETTLED, &Done::Dead(NERE));

/// A step that strikes at one of the duergar left at their posts, whose comrades beside it join in.
const fn left_at(name: &'static str, who: &'static str, gone: Done) -> Objective {
    Objective { optional: true, needs: Some(&NOTHING_HANGS_ON_THEM), ..plain(name, "WLD_Main_A", Goal::Attack(who), gone) }
}

/// The masons at the hall's north end.
const MASON: &str = "S_UND_DuergarRebelMason_01_d09aecce-fad1-4aa8-9c40-c370a0ac8835";
/// The guards of the elevator.
const ELEVATOR: &str = "S_UND_ElevatorGuard_001_986cb3be-bb31-4aa8-85c0-1f9a315760af";
/// The two at the pier.
const PIER: &str = "S_UND_DuergarRebel_AtPier_01_5ff28d97-e070-4805-a856-3112df670e1f";
/// Whoever sees the dead slaves into the water.
const DISPOSER: &str = "S_UND_CorpseDisposer_Leader_5df19256-efcc-44c5-8fba-0add58492ccf";
/// The first of the two who walk about the masons' hall.
const PATROL: &str = "S_UND_DuergarRebelPatroller_01_0c7758f9-ed35-49cb-926c-8b24195ee978";

/// What is left of the goblins, fought before the party leaves them: the temple's first, where the last of their leaders fell. (Behind the hunt of the Underdark in the line they came open once the
/// party was back in the Blighted Village, and it went by the map for them, 2026-12-30.)
pub(in crate::play::story::walkthrough) const GOBLINS: &[Objective] = &[goblins_left(TEMPLE_LEFT, TEMPLE), goblins_left(CAMP_LEFT, CAMP)];

/// The stretch, one step to a post.
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    Objective {
        optional: true,
        prefer: &[
            "beast is dead",
            "consider him avenged",
            "still alive - so",
            "should get out of here",
            "what happened to your brother",
            "what happened to your friend",
            "recognise a true soul",
            "go where i wish",
            "block him out",
        ],
        avoid: &["no true soul", "survivor of that crash", "looks like you found me", "reaching for your weapon", "try to flee", "cowering children"],
        ..plain(TRUE_SOULS, "WLD_Main_A", Goal::Talk(BRYNNA), SENT)
    },
    left_at("strike down the slavers at Grymforge's pier", PIER, Done::Either(&Done::Dead(PIER), &Done::Gone(PIER))),
    left_at("strike down whoever sinks Grymforge's dead slaves", DISPOSER, Done::Either(&Done::Dead(DISPOSER), &Done::Gone(DISPOSER))),
    left_at("strike down the slavers by Grymforge's elevator", ELEVATOR, Done::Either(&Done::Dead(ELEVATOR), &Done::Gone(ELEVATOR))),
    left_at("strike down the slavers' masons at Grymforge", MASON, Done::Either(&Done::Dead(MASON), &Done::Gone(MASON))),
    left_at("strike down the slavers on their rounds at Grymforge", PATROL, Done::Either(&Done::Dead(PATROL), &Done::Gone(PATROL))),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_here_holds_the_story_up_or_strikes_a_duergar_before_the_gnomes_are_free() {
        assert!(LINE.iter().all(|o| o.optional && o.level == "WLD_Main_A"));
        for o in LINE.iter().filter(|o| matches!(o.goal, Goal::Attack(_))) {
            assert!(o.needs == Some(&NOTHING_HANGS_ON_THEM), "{}", o.name);
        }
        for o in LINE.iter().filter(|o| o.goal == Goal::Hunt) {
            assert!(o.needs == Some(&Done::Flag(LEADERS_DEAD)) && matches!(o.ground, Ground::Around(..)), "{}: at peace before, and on ground of its own", o.name);
        }
        assert!(LINE.iter().any(|o| o.name == TRUE_SOULS && !o.avoid.is_empty()));
    }
}
