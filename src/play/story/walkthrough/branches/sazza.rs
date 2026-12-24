//! "She Cannot Be Caged!" (GLO_Achievements_Gustav.txt): the goblin Sazza is saved three times. From the tieflings' cage in the grove's
//! prison, from the drow commander her tribe answers to, and from the judgement in Moonrise's hall. The run left her to the tieflings and
//! killed her chiefs; this is played on a branch from the first act, the grove at peace and the goblin camp's gate open to the party
//! (Act1_DEN_CapturedGoblin.txt, Act1_GOB_Checkpoint.txt, Act1_GOB_GoblinThrone_Checkpoint.txt, Act2_MOO_Execution.txt).
//!
//! She dies with the last of the three goblin chiefs, so none of them is struck at; and nobody is led to the grove against its people.

use super::super::act1::goblins::{MOONS_SET, VOLO_ESCAPED, VOLO_GIVEN};
use super::super::act2::MOONRISE_VISIT;
use super::super::{plain, Done, Goal, Ground, Objective};
use super::{forge, Branch, Leg};
use crate::play::story::HOST;

/// Steam's own name of the achievement.
const NEVER_CAGED: &str = "BG3_Quest22";
/// Sazza, caged in the tieflings' prison, about (189, 587).
const SAZZA: &str = "S_DEN_CapturedGoblin_783d7572-a846-455f-b686-247a95263ebb";
/// Her cage's door: a lock of 10, and hers no more once it is open.
const CAGE: &str = "S_DEN_GoblinCageDoor_208e7554-1199-4737-b107-b3c1ccddd588";
/// The tiefling Arka put her crossbow down.
const ARKA_YIELDED: Done = Done::Flag("DEN_CapturedGoblin_State_PlayerRescuedGoblin_2030e459-3a80-1172-8bbd-1d90395deace");
/// What went wrong before the cage: Arka turned on the party, or shot.
const ARKA_LOST: &[&str] = &["DEN_CapturedGoblin_Event_GuardCombat_e19c82e5-5463-fe2a-5511-fb5d08a93899", "DEN_CapturedGoblin_Event_GoblinShot_1ccc6b3f-7255-de5f-75ee-296962b85e5c"];
/// The cage is open.
const RELEASED: Done = Done::Flag("DEN_CapturedGoblin_State_Released_63535870-e8f0-6b53-4194-0ca66bc2416e");
/// She follows the party. (Set on whom she follows.)
const FOLLOWS: Done = Done::On("DEN_CapturedGoblin_Follow_8df7d87d-1b18-7be5-1003-f4ce70ff1f25", HOST);
/// She is out of the grove.
const OUT: Done = Done::Flag("DEN_CapturedGoblin_State_LeftDen_2a64c50f-45b6-8bd2-e980-77fb4b11fce3");

/// The passage's door on the ledge behind the prison.
const LEDGE_DOOR: &str = "S_DEN_TunnelBackOut_d2ff052a-256f-4014-8345-3ac630f2d1d5";
/// The same door from inside.
const LEDGE_DOOR_IN: &str = "S_DEN_TunnelBackIn_0d4666c9-f21b-410b-ba45-015237ca5be9";
/// The passage's far door from inside, about (-422, -236): it leads out into the forest.
const FOREST_DOOR_IN: &str = "S_DEN_TunnelFrontIn_d03fc0d8-2f7f-4b5e-9e5c-674358ba3d7a";
/// How wide the passage lies about its far door, in metres.
const PASSAGE_WIDE: f64 = 110.0;
/// The party is in the passage.
const IN_PASSAGE: Done = Done::Near(FOREST_DOOR_IN, PASSAGE_WIDE);

/// Where she waits for the party before her tribe's camp, about (-60, 364).
const HER_WAIT: &str = "S_GOB_Checkpoint_CapturedGoblinWaitingArea_fe91aad2-1ddc-4a1a-8864-5892fa2c3e71";
/// She has run ahead to the guard inside the temple, who holds her up.
const HELD_UP: Done = Done::Flag("GOB_GoblinThroneCheckpoint_State_SazzaWaitsAccess_8671f643-37ff-4634-81bb-7cbc809d524d");
/// The guard has let her by.
const LET_BY: Done = Done::Flag("GOB_GoblinThroneCheckpoint_Pass_a848a6f2-43d6-4e6e-8e17-55d82c1f180b");
/// She stands before the drow.
const BEFORE_THE_DROW: Done = Done::Flag("GOB_CapturedGoblin_State_AtDrow_0ed79536-5635-2538-8a2e-240a4778b1d6");
/// The drow has let her live.
const SPARED: Done = Done::Flag("GOB_CapturedGoblin_State_Spared_28a0e5c2-ee4a-3b33-a7cc-467adb5bdb88");
/// The drow has had her killed.
const EXECUTED: &str = "GOB_CapturedGoblin_State_Executed_5505345c-482d-cfc5-3a2b-987611beb4e3";

/// The doors of the goblins' temple: in the camp's yard, and inside.
const TEMPLE: (&str, &str) = super::super::act1::goblins::TEMPLE_DOORS;
/// Volo sits in his cage there, his guard talked round.
const VOLO_WAITS: Done = Done::Both(&Done::Flag(VOLO_GIVEN), &Done::Unset(VOLO_ESCAPED));
/// How wide the temple lies about its inner door, in metres.
const TEMPLE_WIDE: f64 = 250.0;
/// The road to the Mountain Pass, and the trail from there down to the cursed lands.
const ROADS: (&str, &str) = ("S_PLA_TeleporterToCrecheFromPlains_016525f4-0ddd-4cf1-85ab-3feaa6f6292a", "S_CRE_TeleporterToSCL02_45ddbbd7-9316-477a-8e37-1d11256b40f6");
/// Where the judgement is held in Moonrise's hall.
const JUDGEMENT_HALL: &str = "S_MOO_ExecutionArea_12abecc1-49d4-4253-a435-01d82d00abda";
/// The door behind the temple's moon disks stands open: the way down to the Underdark.
const WAY_UNDER: Done = Done::Flag(MOONS_SET);
/// The drow wizard the Underdark's Spectator turned to stone, about (119, 53, -245): it falls on whoever comes among its statues unhidden.
const STONE_WIZARD: &str = "S_UND_PetrifiedDrow_Wizard_1f86d2de-db96-4662-a360-6ba5ad902fd7";
/// The Spectator, off the stage until then.
const SPECTATOR: &str = "S_UND_PetrifiedDrow_Spectator_39ff8241-fadd-4fbe-ab89-fc5a8b7638a0";
/// The level the party is of before it goes down into the second act's lands.
const GROWN: i64 = 6;
/// What a talk about her never says: the words that have her shot, eaten or judged, that lead her tribe to the grove, or that turn her tribe or
/// the towers on the party.
const NEVER: &[&str] = &[
    "step out of the way",
    "watch what happens",
    "do nothing",
    "stand back",
    "read the tiefling",
    "keep quiet",
    "at me to know",
    "too stupid",
    "get it done",
    "expect me at the grove",
    "happy to do it",
    "here to kill",
    "here to slaughter",
    "for that, you die",
    "you are a heretic",
    "spill your guts",
    "beg! choke!",
    "split yourselves",
    "fight me",
    "fair chance",
];

/// The terrace before the brewery of Rosymorn Monastery, about (56, 12, 27) (Act1b_CRE_Brewery.txt: whoever comes there has its door opened).
const BREWERY_TERRACE: &str = "S_CRE_Brewery_OutsideArea_c05675f3-a998-4b4b-85de-54db6275599e";
/// The brewery's door.
const BREWERY_DOOR: &str = "S_CRE_Brewery_Door_2f50441d-c475-4f60-8480-0dbc222ad071";
/// The monastery's waypoint.
const MONASTERY: (&str, &str) = ("Rosymorn Monastery", "S_CRE_Monastery_Waypoint_78747efb-8756-4c83-b526-b0792dab9945");
/// The brewery's drunk kobolds, for the experience that is still short.
const BREWERY: &[Objective] = &[
    Objective {
        optional: true,
        once: true,
        ..plain("go to Rosymorn Monastery by the map for its brewery", "CRE_Main_A", Goal::Travel(MONASTERY.0), Done::Either(&Done::AllNear(MONASTERY.1, 60.0), &Done::PartyLevel(GROWN)))
    },
    Objective {
        optional: true,
        ..plain("come to the door of the monastery's brewery", "CRE_Main_A", Goal::Reach(BREWERY_TERRACE, 2.0), Done::Either(&Done::Opened(BREWERY_DOOR), &Done::PartyLevel(GROWN)))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Opened(BREWERY_DOOR)),
        ground: Ground::Around(BREWERY_TERRACE, 30.0),
        ..plain("hunt down the drunk kobolds of the monastery's brewery", "CRE_Main_A", Goal::Hunt, Done::PartyLevel(GROWN))
    },
];

/// The branch.
pub(super) const CAGED: Branch = Branch {
    name: "sazza",
    achievement: NEVER_CAGED,
    // (The last quicksave before the party went into the goblins' temple, all four of the fourth level, Astarion and Gale in the camp.)
    from: (true, 99),
    begins: "enter the goblins' temple",
    legs: &[
        // The passage under the grove is cleared before she is led through it: its statues hurl flames at whoever walks there, and the goblin
        // scouts over the druid would be hers and the party's fight.
        Leg::Main(&[
            "enter the passage under the grove",
            "still the bear statue under the grove",
            "strike down the goblin scouts under the grove",
            "still the wolf statue under the grove",
            "still the eagle statues under the grove",
            "heal the druid the scouts beat down",
            "hear the druid Findal's thanks",
        ]),
        Leg::Own(&[
            Objective {
                optional: true,
                ..plain("come back out of the passage to the prison", "WLD_Main_A", Goal::Use(LEDGE_DOOR_IN), Done::Either(&RELEASED, &Done::Far(LEDGE_DOOR_IN, PASSAGE_WIDE)))
            },
            Objective {
                avoid: NEVER,
                undo: ARKA_LOST,
                guided: true,
                ..plain("step between the crossbow and the caged goblin", "WLD_Main_A", Goal::Reach(CAGE, 3.0), Done::Either(&ARKA_YIELDED, &RELEASED))
            },
            // (Done by the door standing open: that is what has its lock picked. Told by the flag alone, the party used the locked door and had
            // the goblin's talk again seven times over, 2026-12-22.)
            Objective { needs: Some(&ARKA_YIELDED), undo: ARKA_LOST, ..plain("open the goblin's cage", "WLD_Main_A", Goal::Use(CAGE), Done::Either(&RELEASED, &Done::Opened(CAGE))) },
            Objective { needs: Some(&RELEASED), avoid: NEVER, ..plain("have the goblin Sazza follow", "WLD_Main_A", Goal::Talk(SAZZA), Done::Either(&FOLLOWS, &OUT)) },
            // (She rides no waypoint, and whoever of the grove sees her raises the alarm: the ledge's door is 20 m from the cage.)
            Objective {
                needs: Some(&Done::Either(&FOLLOWS, &OUT)),
                hurried: true,
                unsaved: true,
                ..plain("take Sazza down into the passage", "WLD_Main_A", Goal::Use(LEDGE_DOOR), Done::Either(&IN_PASSAGE, &OUT))
            },
            Objective { needs: Some(&IN_PASSAGE), hurried: true, unsaved: true, ..plain("take Sazza out by the forest door", "WLD_Main_A", Goal::Use(FOREST_DOOR_IN), OUT) },
            // The camp's outer gate is the party's already: she sees it come and runs ahead.
            Objective {
                needs: Some(&OUT),
                ..plain("meet Sazza before her tribe's camp", "WLD_Main_A", Goal::Reach(HER_WAIT, 3.0), Done::Either(&Done::Either(&HELD_UP, &LET_BY), &Done::Either(&BEFORE_THE_DROW, &SPARED)))
            },
            Objective {
                needs: Some(&OUT),
                passage: true,
                ..plain("go into the goblins' temple after Sazza", "WLD_Main_A", Goal::Use(TEMPLE.0), Done::Either(&Done::Near(TEMPLE.1, TEMPLE_WIDE), &SPARED))
            },
            Objective {
                needs: Some(&HELD_UP),
                avoid: NEVER,
                ..plain("see Sazza past the temple's guard", "WLD_Main_A", Goal::Talk(SAZZA), Done::Either(&LET_BY, &Done::Either(&BEFORE_THE_DROW, &SPARED)))
            },
            Objective {
                needs: Some(&Done::Either(&BEFORE_THE_DROW, &SPARED)),
                avoid: NEVER,
                undo: &[EXECUTED],
                ..plain("speak for Sazza before the drow commander", "WLD_Main_A", Goal::Talk(SAZZA), SPARED)
            },
            // (`passage`: the others stand beside the door before it is used. The host left alone by it, the three 670 m off, 2026-12-22.)
            // (`once`: back in the temple later on, for the way under it, the party was turned round at its door by this step, 2026-12-22.)
            Objective { needs: Some(&SPARED), passage: true, once: true, ..plain("leave the goblins' temple, Sazza spared", "WLD_Main_A", Goal::Use(TEMPLE.1), Done::Far(TEMPLE.1, TEMPLE_WIDE)) },
        ]),
        // What Act 1 still holds for a party short of the sixth level, but nothing of the goblins' leaders or the grove's: her tribe has to live.
        Leg::Grow(
            GROWN,
            &[
                ("open the crypt's secret chamber", "open Jergal's tomb"),
                ("enter the owlbear's cave", "leave the owlbear's cave"),
                ("climb down the Blighted Village's well into the spiders' depths", "clear the spiders' depths under the Blighted Village"),
                ("look at the teahouse's fireplace", "give Mayrina the wand at her husband's grave"),
            ],
        ),
        // (The rest lies in the Underdark, and the way down begins under her tribe's temple, which lets the party pass.)
        Leg::Own(&[Objective {
            optional: true,
            passage: true,
            once: true,
            needs: Some(&SPARED),
            ..plain(
                "go back into the goblins' temple for the way under it",
                "WLD_Main_A",
                Goal::Use(TEMPLE.0),
                Done::Either(&Done::Near(TEMPLE.1, TEMPLE_WIDE), &Done::Either(&WAY_UNDER, &Done::PartyLevel(GROWN))),
            )
        }]),
        Leg::Grow(
            GROWN,
            &[
                ("open the way under the goblins' temple", "pull the hidden lever beside the moon disks"),
                // (The outpost's statues shoot at whoever comes near: harmed at its gate, the party left for the surface by the map, 2026-12-22.)
                ("find the waypoint Underdark - Selûnite Outpost", "find the waypoint Underdark - Selûnite Outpost"),
                ("break the moonstone of the Selûnite outpost", "break the moonstone of the Selûnite outpost"),
                ("hunt down what the Underdark and the dens hold", "send Barcus to the camp"),
            ],
        ),
        // (The two richest fights left below, before the last side matters of the surface: read prayer sheets and looked-into burrows brought a few
        // dozen, half a kilometre's walk each, 2026-12-22.)
        Leg::Own(&[Objective {
            optional: true,
            rested: true,
            focus: &[SPECTATOR],
            ..plain("walk in among the Spectator's statues", "WLD_Main_A", Goal::Reach(STONE_WIZARD, 4.0), Done::Either(&Done::Dead(SPECTATOR), &Done::PartyLevel(GROWN)))
        }]),
        Leg::Own(forge::GROWTH),
        // (Volo, whom his guard gave up to the party when Sazza was brought in, still waits in his cage: told to go to the camp he is worth 120, and
        // some more once he is talked with there.)
        Leg::Own(&[Objective {
            optional: true,
            passage: true,
            once: true,
            needs: Some(&VOLO_WAITS),
            ..plain(
                "go back into the goblins' temple for Volo",
                "WLD_Main_A",
                Goal::Use(TEMPLE.0),
                Done::Either(&Done::Near(TEMPLE.1, TEMPLE_WIDE), &Done::Either(&Done::Flag(VOLO_ESCAPED), &Done::PartyLevel(GROWN))),
            )
        }]),
        Leg::Grow(GROWN, &[("go to Volo's cage", "see Volo out of his cage")]),
        // (He slips away to the camp once the party is out of the hall.)
        Leg::Own(&[Objective {
            optional: true,
            passage: true,
            once: true,
            needs: Some(&Done::Near(TEMPLE.1, TEMPLE_WIDE)),
            ..plain("leave the goblins' temple, Volo freed", "WLD_Main_A", Goal::Use(TEMPLE.1), Done::Far(TEMPLE.1, TEMPLE_WIDE))
        }]),
        Leg::Grow(GROWN, &[("hear the herdmaster out about his rothe and the rubble", "explore what is left of the wild country")]),
        Leg::Own(&[Objective {
            needs: Some(&SPARED),
            prefer: &["play along"],
            ..plain("take the road to the Mountain Pass for Sazza's judgement", "WLD_Main_A", Goal::Use(ROADS.0), Done::LeftLevel("WLD_Main_A"))
        }]),
        // (Gone to first, the pass being on the way: the monastery, the crèche under it. It is not explored: its githyanki are nobody's enemies, and
        // ten minutes among them brought next to nothing, 2026-12-22. The undead on the trail above are fought.)
        Leg::Grow(GROWN, &[("free the cable car's lever", "gain experience in the githyanki crèche")]),
        // (Twelve kobolds lie drunk in the monastery's brewery, eight hit points and 75 of experience each: more than the rest of the pass together. The
        // hunt stopped at its wall and cast through the stone, 2026-12-22: the door is round the corner, over the terrace by the cliff path, and one of
        // them opens it when somebody stands before it.)
        Leg::Own(BREWERY),
        Leg::Main(&["come out of the githyanki crèche before the road down", "ride the cable car back up to the trail"]),
        Leg::Grow(GROWN, &[("hunt down what is left in the Mountain Pass", "hunt down what is left in the Mountain Pass")]),
        Leg::Own(&[
            Objective {
                once: true,
                optional: true,
                ..plain(
                    "go back to the wild country to grow for Sazza's judgement",
                    "CRE_Main_A",
                    Goal::Travel("Blighted Village"),
                    Done::Either(&Done::LeftLevel("CRE_Main_A"), &Done::PartyLevel(GROWN)),
                )
            },
            // (And for the forge below, the richest of what is left there.)
            Objective {
                once: true,
                optional: true,
                ..plain("go back to Grymforge to grow at its forge", "CRE_Main_A", Goal::Travel("Underdark - Grymforge"), Done::Either(&Done::LeftLevel("CRE_Main_A"), &Done::PartyLevel(GROWN)))
            },
            Objective { rested: true, ..plain("go down to the cursed lands for Sazza's judgement", "CRE_Main_A", Goal::Use(ROADS.1), Done::LeftLevel("CRE_Main_A")) },
        ]),
        // The drider's lantern and its pixie's ward first: the towers stand in the curse's worst.
        Leg::Main(&[
            "ring the pixie's bell for her ward",
            "meet the drider's convoy on the road",
            "talk the drider out of his lantern",
            "take the lantern the drider laid down and free its pixie",
            "fight the drider's convoy for his lantern",
            "take the drider's moonlantern and free its pixie",
            MOONRISE_VISIT[0],
        ]),
        Leg::Own(&[Objective { avoid: NEVER, ..plain("have the goblins set free in Moonrise's hall", "SCL_Main_A", Goal::Reach(JUDGEMENT_HALL, 4.0), Done::Had(NEVER_CAGED)) }]),
    ],
    // (In the order they are wished for where two are offered at once.)
    says: &[
        "guards. release them",
        "put aside your torments",
        "step between the crossbow and the goblin",
        "in front of the tiefling's crossbow",
        "this won't avenge kanon",
        "what would kanon think of you now",
        "no, shoot me",
        "not a practice target",
        "captured my interest",
        "i'll keep you safe",
        "i'll get you out of there",
        "she's telling the truth",
        "i want no part of this",
        "another matter to take care of first",
    ],
    // (The wolf pens' goblins are enemies already, and one blow at them turns the tribe she is spoken for among on the party.)
    // (And the grove's druids, angry over the goblin let out: half of them no walk reaches, the rest half the map away from the Underdark.)
    spares: &["S_GOB_", "S_DEN_"],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::dialog::{choose, Answer};

    /// What is said of `texts` on the branch.
    fn said<'a>(texts: &[&'a str]) -> Option<&'a str> {
        let offered: Vec<Answer> = texts.iter().zip(0..).map(|(t, id)| Answer { id, text: t.to_string() }).collect();
        choose(&offered, CAGED.says, NEVER).map(|i| texts[i])
    }

    #[test]
    fn she_is_spoken_for_each_of_the_three_times() {
        let crossbow = ["1. Watch what happens.", "2. Step between the crossbow and the goblin.", "3. Read the tiefling's thoughts."];
        assert_eq!(said(&crossbow), Some(crossbow[1]));
        let brother = ["1. Lower the crossbow, or I'll deliver you right to your brother.", "2. No, shoot me. Should be easy, right?", "3. This won't avenge Kanon. It won't change anything."];
        assert_eq!(said(&brother), Some(brother[2]));
        let caged = ["1. Deal. I'll get you out of there.", "2. You already told me what I need to know. I'll find the priestess myself.", "3. Not a chance. You can rot in that cage.", "4. Leave."];
        assert_eq!(said(&caged), Some(caged[0]));
        let drow = ["1. Keep quiet.", "2. She's telling the truth. She didn't know.", "3. I explained everything to her. She's just too stupid to understand."];
        assert_eq!(said(&drow), Some(drow[1]));
        let judged = ["1. You heard the general. Split yourselves open.", "2. Guards. Release them.", "3. Say nothing."];
        assert_eq!(said(&judged), Some(judged[1]));
    }

    #[test]
    fn nobody_is_led_to_the_grove() {
        let raid = ["1. I'll get it done.", "2. I want no part of this.", "3. You misunderstand. I'm here to slaughter you."];
        assert_eq!(said(&raid), Some(raid[1]));
        let pressed = ["1. All right. Expect me at the grove.", "2. I have another matter to take care of first.", "3. And I'm happy to do it - for a price."];
        assert_eq!(said(&pressed), Some(pressed[1]));
    }
}
