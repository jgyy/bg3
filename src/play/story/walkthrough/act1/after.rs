//! The first act's stretch after the goblin camp's fall: the owlbear's cub, the Underdark and Grymforge, the wild country's last
//! corners. It is cut where the side quests of `side` belong, each in the land it is done in.

use super::*;

/// The owlbear, the cub, and the Underdark explored and hunted (its traders among the myconids and the Zhentarim).
pub(crate) const A: &[Objective] = &[
    // The goblin hunt's reward from Zevlor (Act1_DEN_TieflingRefugees.txt): the camp night that celebrates it plays on a long rest
    // before the tieflings leave, which the bot's rests bring on.
    Objective { optional: true, prefer: &["reward", "thank", "accept"], ..plain("take Zevlor's reward for the goblin hunt", "WLD_Main_A", Goal::Talk(ZEVLOR), Done::Flag(HUNT_REWARD_OFFERED)) },
    // The owlbear in its cave (Act1_FOR_Owlbear.txt): after its fall and a long rest away from the cave, its cub
    // finds its way to the goblins' camp, and with no goblins left to claim it, to the party's.
    // (The cave's mouth is used like a door, and is no walk: before it was, "no walk comes near" the owlbear.)
    // (Not gone into once the fight inside is given up: the way out is the next step then, and the two took turns, in and
    // out of the cave every four seconds, for as long as the bot ran.)
    Objective {
        optional: true,
        ..plain(
            "enter the owlbear's cave",
            "WLD_Main_A",
            Goal::Use(OWLBEAR_CAVE.0),
            Done::Either(&Done::Either(&Done::Near(OWLBEAR_CAVE.1, CAVE_WIDE), &Done::GivenUp(SLAY_OWLBEAR)), &Done::Either(&Done::Dead(OWLBEAR), &CUB_SENT)),
        )
    },
    Objective {
        optional: true,
        rested: true,
        prefer: CUB_KEPT.0,
        avoid: CUB_KEPT.1,
        undo: &CUB_LOST,
        ..plain(SLAY_OWLBEAR, "WLD_Main_A", Goal::Attack(OWLBEAR), Done::Either(&Done::Dead(OWLBEAR), &CUB_SENT))
    },
    Objective { optional: true, passage: true, ..plain("leave the owlbear's cave", "WLD_Main_A", Goal::Use(OWLBEAR_CAVE.1), Done::Far(OWLBEAR_CAVE.1, CAVE_WIDE)) },
    // Act1_FOR_Owlbear.txt, Act1_GOB_ChickenChase.txt, GLO_CAMP_OwlbearCub.txt: the mother seen and the cave left, a night's
    // rest in these lands sends the cub out (to the goblins' camp; with those who would claim it dead, it is the party's
    // at once), and it comes to the party's camp on two later nights, behind whatever other scene the camp has waiting:
    // kept at a distance or fed the first night, its wound seen to the second. A fight with it, or the cub downed, loses
    // it for good. (The user, 2026-12-14: whoever may join the camp is had while they can be.)
    Objective {
        optional: true,
        undo: &CUB_LOST,
        ..plain("rest a night for the owlbear's cub to leave its cave", "WLD_Main_A", Goal::Nights, Done::Either(&CUB_SENT, &Done::Either(&Done::Flag(CUB_ACQUIRED), &Done::Flag(CUB_FOLLOWER))))
    },
    Objective {
        optional: true,
        prefer: CUB_KEPT.0,
        avoid: CUB_KEPT.1,
        undo: &CUB_LOST,
        ..plain("rest the nights the owlbear's cub comes to the camp", "WLD_Main_A", Goal::Nights, Done::Flag(CUB_FOLLOWER))
    },
    // The way down under the temple is open by now, and others with it: the Underdark, and what was shut before, are
    // seen the guide's way before anything there is sought. (Most of the land's places left unseen lie below.)
    plain("explore the Underdark and what was shut before", "WLD_Main_A", Goal::Explore, Done::GivenUp("explore the Underdark and what was shut before")),
    // (And hunted: every enemy down there the party can take on, and in the other dens the hunts above leave alone. Some
    // hundred stand in the Underdark, of levels 4 and 5: left, a party came to the second act's end a level and more short.)
    Objective { ground: Ground::Dens, ..plain("hunt down what the Underdark and the dens hold", "WLD_Main_A", Goal::Hunt, Done::GivenUp("hunt down what the Underdark and the dens hold")) },
    // (Blurg, Derryth and Omeluum among the myconids; Brem in the Zhentarim's hideout, who sells the bow that adds its archer's strength.)
    Objective { optional: true, ..plain("buy from the traders among the myconids", "WLD_Main_A", Goal::Shop(shops::MYCONIDS), Done::GivenUp("buy from the traders among the myconids")) },
    Objective { optional: true, ..plain("buy from the Zhentarim's trader", "WLD_Main_A", Goal::Shop(shops::ZHENTARIM), Done::GivenUp("buy from the Zhentarim's trader")) },
];

/// The dark lake and Grymforge as far as its traders (the duergar sell while they are at peace with the party).
pub(crate) const B: &[Objective] = &[
    // The dark lake's raft (Act1_UND_EbonLake.txt, UND_DarkLake_Boat): the far shore, the duergar's camp and Grymforge behind
    // it, is come to by no walk. The raft is boarded at the cave's shore and sailed out; the duergar's patrol meets it on
    // the water (talked round or fought: both end the meeting), and it is sailed on. Whatever lies over there is then the
    // exploring's and the hunt's, and the gnome Barcus's errand below; the way out is by the map.
    Objective {
        optional: true,
        prefer: SAIL_ON.0,
        avoid: SAIL_ON.1,
        ..plain("sail out on the Underdark's dark lake", "WLD_Main_A", Goal::Use(RAFT_AT_CAVE), Done::Either(&Done::Flag(RAFT_SAILED), &CROSSED_THE_LAKE))
    },
    Objective {
        optional: true,
        prefer: SAIL_ON.0,
        avoid: SAIL_ON.1,
        ..plain("sail on to the duergar's shore", "WLD_Main_A", Goal::Use(RAFT_ON_LAKE), Done::Either(&CROSSED_THE_LAKE, &Done::Unset(RAFT_SAILED)))
    },
    plain("explore Grymforge and the far shore", "WLD_Main_A", Goal::Explore, Done::GivenUp("explore Grymforge and the far shore")),
    Objective { ground: Ground::Dens, ..plain("hunt down what the far shore holds", "WLD_Main_A", Goal::Hunt, Done::GivenUp("hunt down what the far shore holds")) },
    // (The duergar sell while they are at peace with the party: before Nere is dug out.)
    Objective { optional: true, ..plain("buy from Grymforge's traders", "WLD_Main_A", Goal::Shop(shops::GRYMFORGE), Done::GivenUp("buy from Grymforge's traders")) },
];

/// The dark lake's far shore from the elder Brithvar's offer on: the cave-in, Nere, and the gnomes set free.
pub(crate) const B2: &[Objective] = &[
    // Act1_UND_DuergarCamp_Excavation.txt (research of 2026-12-14, `probes/access/followers.md`): Barcus is one of the gnomes
    // the duergar work at Grymforge's cave-in, and he comes to the camp only once they are free. The elder Brithvar's offer
    // is taken up first (it is what lets the party stand with his rebels); the cave-in is struck down, never used (a use
    // starts the mind's talk with Nere behind it, and the second rest or leaving after that empties Grymforge of its
    // gnomes for good); Nere comes out and the talk picks the side: the gnomes', with Brithvar's rebels, against Nere and
    // his guards; then Brithvar is asked for the gnomes' freedom. Barcus is spoken to before any rest. (The answers are the
    // wiki's where it has them, guesses where it does not.)
    Objective {
        optional: true,
        prefer: &["i'm in", "deal", "agree", "help you", "kill nere"],
        avoid: &["attack", "tell nere", "not interested"],
        ..plain("take up the duergar elder's offer", "WLD_Main_A", Goal::Talk(BRITHVAR), Done::Either(&Done::Flag(MUTINY_AGREED), &GNOMES_SETTLED))
    },
    Objective {
        optional: true,
        rested: true,
        prefer: NERE_ANSWERS.0,
        avoid: NERE_ANSWERS.1,
        undo: &[NERE_CLOCK, GNOMES_EXECUTED],
        ..plain("break the cave-in over Nere", "WLD_Main_A", Goal::Attack(CAVE_IN), Done::Either(&Done::Flag(CAVE_IN_CLEARED), &GNOMES_SETTLED))
    },
    // (No blow before the talk has chosen the side: one struck in the scene sets everybody on the party.)
    Objective {
        optional: true,
        unsaved: true,
        prefer: NERE_ANSWERS.0,
        avoid: NERE_ANSWERS.1,
        focus: &[NERE],
        guard: &[BARCUS],
        undo: &[GNOMES_EXECUTED],
        ..plain("stand against Nere for the gnomes", "WLD_Main_A", Goal::Talk(NERE), Done::Either(&Done::Flag(NERE_FIGHT_OVER), &GNOMES_SETTLED))
    },
    // Nere's body: opened once he is dead, as the True Souls' bodies are in `grove` (dialog GLO_Tadpole_TrueSoulCorpse), and his head taken for
    // Spaw (dialog UND_MyconidRevenge_NereHeadLoot: "Remove its head.", a Strength check; Act1_UND_MyconidRevenge.txt:5-12).
    Objective {
        optional: true,
        prefer: &["welcome the tadpole", "remove its head"],
        avoid: &["resist it", "force your mind shut"],
        needs: Some(&Done::Dead(NERE)),
        ..plain("search Nere's body for his parasite and his head", "WLD_Main_A", Goal::Attack(NERE), Done::GivenUp("search Nere's body for his parasite and his head"))
    },
    Objective {
        optional: true,
        prefer: &["and the slaves", "set them free", "let them go"],
        avoid: &["keep them", "yours"],
        ..plain("have the gnomes set free", "WLD_Main_A", Goal::Talk(BRITHVAR), GNOMES_SETTLED)
    },
    // Act1_UND_UnfortunateGnome.txt: freed at the windmill, Barcus Wroot turns up among the duergar of the Underdark,
    // working for them; spoken to there, he runs for the party's camp (and is found in the later acts' camps).
    Objective {
        optional: true,
        prefer: &["my camp", "our camp", "camp", "come with", "join us", "get out of here"],
        avoid: &["attack", "kill", "back to work", "none of my"],
        ..plain("send Barcus to the camp", "WLD_Main_A", Goal::Talk(BARCUS), Done::Either(&Done::Flag(BARCUS_TO_CAMP), &Done::Unset(BARCUS_AMONG_DUERGAR)))
    },
];

/// The masterwork cellar's key.
pub(crate) const C1: &[Objective] = &[
    // (What was too strong before the goblins fell, and what opened since.)
    // The Blighted Village's Shabby Wooden Doors (the masterwork cellar's outside door, S_FOR_MasterworkOutsideDoor) are locked,
    // and a lock is not picked in sight of the villagers. The key lies on the ground in the village (52, 35, 420): it is taken
    // first, and the door is then unlocked with it, as a player does (the explorer stood before the door for want of it).
    Objective {
        optional: true,
        ..plain(
            "take the masterwork cellar's key",
            "WLD_Main_A",
            Goal::Take("S_FOR_MasterworkKey_5800deab-10e2-4f78-9077-3b3d4d283fb6"),
            Done::Held("S_FOR_MasterworkKey_5800deab-10e2-4f78-9077-3b3d4d283fb6"),
        )
    },
];

/// The wild country's last corners, its camps, and the last hunt.
pub(crate) const C2: &[Objective] = &[
    plain("explore what is left of the wild country", "WLD_Main_A", Goal::Explore, Done::GivenUp("explore what is left of the wild country")),
    // The wild country's small campsites, each an area of its own: which one the party comes to is told by where it goes to
    // camp from (Act1a_Camp.txt: `DB_MiniCampTrigger`; the Druid Grove's, the Underdark's and Grymforge's are had by the rests
    // there).
    Objective { optional: true, ..plain("camp in the Whispering Depths", "WLD_Main_A", Goal::Camp(DEPTHS_WAYPOINT), Done::SetFoot("CAMP_GraniteCave")) },
    Objective { optional: true, ..plain("camp in the chapel's crypt", "WLD_Main_A", Goal::Camp(JERGAL_BUTTON), Done::SetFoot("CAMP_DungeonAbbey")) },
    Objective { optional: true, ..plain("camp in the toll house's cellar", "WLD_Main_A", Goal::Camp(TOLLHOUSE_LADDER), Done::SetFoot("CAMP_Basement")) },
    // (Every enemy left in it, for its experience.)
    plain("hunt down the last of the wild country", "WLD_Main_A", Goal::Hunt, Done::GivenUp("hunt down the last of the wild country")),
];
