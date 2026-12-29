//! The colony under Moonrise Towers, in the order the party walks it: the jump after Ketheric and the pods' errands, what the colony's top level holds besides
//! (the barracks' Mistress of Souls, the necromancy room's dead, the necromancer's laboratory with Mol's eyepatch), and
//! the lift down to the hall of the three chosen. The errands are all optional, and all are done before the lift down: no way leads back up from the hall.
//! (The user, 2026-12-20: "go online search for ALL possible battle encounters in act 2 and code all of it out".) The fights here are taken at the colony's own
//! restoration station (`upkeep::stations`: used by the party worn, at no cost of supplies; the colony allows no camp), and none of them is Ketheric's.

use super::*;

/// The colony's restoration station: the centre of the top level's hunt (the necromancy room, the kitchen and the corridors lie within 100 m of it).
const STATION: &str = "S_COL_RegenStation_16382bcc-bff9-419b-a66b-662d98c6abe2";
/// How far from the station the colony's top level is hunted, in metres.
const COLONY_REACH: f64 = 130.0;
/// Kressa, the Mistress of Souls, in the barracks (bg3.wiki "Kressa Bonedaughter": level 8, Bone Chill that stops healing, Fireball, Incubate Death that spawns a
/// necromite, Misty Step and Shield; the three skull lashers beside her are the easier part: kill her first, with ranged and radiant or force damage, and keep
/// out of her fire's reach by not standing together; she drops the Myrkulite Scourge).
const KRESSA: &str = "S_COL_Barracks_MistressOfSouls_6068a46e-bbe4-4fc6-b955-cd8886fa5542";
/// Set once she is dead.
const KRESSA_DEAD: &str = "COL_Barracks_State_MistressDead_7250b59d-7ac7-44a7-a8d0-a47be8fa1a90";
/// Mol's eyepatch, in the necromancer's laboratory (the journal's "Find Mol" step).
const EYEPATCH: &str = "S_COL_NecromancerLab_MolEyepatch_fa9baba1-f855-449c-8327-9728a493b193";
/// The hall of the three chosen has been gone into, or Ketheric has fallen: nothing of the top level is gone back to.
const HALL: Done = Done::Either(&Done::Flag(SHOWDOWN_BEGUN), &Done::Flag(KETHERIC_DEAD));
/// One of the colony's creatures that are at peace with the party till a fight breaks out beside them: the hunt takes none of those, and each pays as a combatant of the area's level, 8,
/// whatever its own (the fourteen hit points of an intellect devourer about 140 experience a head).
macro_rules! vermin {
    ($name:literal, $who:literal) => {
        Objective { optional: true, needs: Some(&Done::PartyLevel(8)), ..plain($name, "SCL_Main_A", Goal::Attack($who), Done::Either(&Done::Dead($who), &HALL)) }
    };
}

/// The colony's devourers and the morgue's butcher, in the order they lie on the way from the pods to the lift; Us is out of its cage before (`colony::FREE_US`). ("make sure these places are
/// fully farmed for exp so that character can hit level 9", the user, 2026-12-24.)
pub(in crate::play::story::walkthrough) const VERMIN: &[Objective] = &[
    vermin!("strike down the tadpoling centre's first devourer", "S_COL_TadpolingCentre_IntDev_001_ebae9a30-e165-4d91-ac5e-a28a4e8e4c62"),
    vermin!("strike down the tadpoling centre's second devourer", "S_COL_TadpolingCentre_IntDev_002_2dee72de-7be2-462f-8df2-41f9f373d4c2"),
    vermin!("strike down the tadpoling centre's third devourer", "S_COL_TadpolingCentre_IntDev_003_4e94030d-9607-4d6b-80c3-8b682f985e29"),
    vermin!("strike down the tadpoling centre's fourth devourer", "S_COL_TadpolingCentre_IntDev_004_fa9e28bc-85e1-4e42-8377-1b205fd858e6"),
    vermin!("strike down the tadpoling centre's fifth devourer", "S_COL_TadpolingCentre_IntDev_005_3519da9f-22b7-4753-b9f7-3d3dcd93fd22"),
    vermin!("strike down the tadpoling centre's sixth devourer", "S_COL_TadpolingCentre_IntDev_006_d28b294c-bcd2-4d66-a823-550809356c85"),
    vermin!("strike down the colony corridors' seventh devourer", "S_COL_Corridor_IntDev_007_c5fbaea1-9af5-4dad-bd6e-57b6c11b1bde"),
    vermin!("strike down the colony corridors' first devourer", "S_COL_Corridor_IntDev_001_419f338c-3860-40fe-b426-2d5a2140e794"),
    vermin!("strike down the colony corridors' fifth devourer", "S_COL_Corridor_IntDev_005_ccec75cd-eaa1-4127-816f-a9aed5094dcf"),
    vermin!("strike down the colony corridors' sixth devourer", "S_COL_Corridor_IntDev_006_055afb3f-dd91-40b3-a8a8-d9e35ff86cb1"),
    vermin!("strike down the morgue's butcher", "S_COL_Butcher_82ebdca0-f478-4c2b-a529-179a7e82b3db"),
    vermin!("strike down the morgue's first devourer", "S_COL_IntellectDevourer_Kitchen_01_9036bdcf-d70d-47f0-a71c-e4d1a7db1a88"),
    vermin!("strike down the morgue's second devourer", "S_COL_IntellectDevourer_Kitchen_02_fcb6ed15-2290-44fa-b0c4-5c8036b82c06"),
    vermin!("strike down the morgue's third devourer", "S_COL_IntellectDevourer_Kitchen_03_506df930-e558-4078-81f0-b4929c264a04"),
    vermin!("strike down the morgue's fourth devourer", "S_COL_IntellectDevourer_Kitchen_04_6199540e-df07-4ae3-892c-f87faacc3127"),
    vermin!("strike down the morgue's fifth devourer", "S_COL_IntellectDevourer_Kitchen_05_c6db5b87-deb6-42d7-a615-6790801e006a"),
    vermin!("strike down the colony corridors' fourth devourer", "S_COL_Corridor_IntDev_004_4dbfa464-d92a-4af5-a599-df0f475c2981"),
    vermin!("strike down the colony corridors' second devourer", "S_COL_Corridor_IntDev_002_6c739b5d-57fd-4978-afaf-c88b9eac47c2"),
    vermin!("strike down the colony corridors' eighth devourer", "S_COL_Corridor_IntDev_008_d2a11f55-3061-4109-9998-da606ebb6f4b"),
    vermin!("strike down the colony corridors' third devourer", "S_COL_Corridor_IntDev_003_cfc746e2-6b07-4f48-9fd1-319ed9a89c0e"),
];

/// The colony's top level, after the pods' errands and before the lift down.
pub(in crate::play::story::walkthrough) const LAB: &[Objective] = &[
    // (After Ketheric's fall on the roof the barracks are on high alert: her greeting, "General Thorm was attacked ... one of the attackers", makes the barracks hostile
    // whatever is answered (`COL_Barracks_MistressOfSouls_HighAlert`); "Attack." ends the talk and begins the fight, the others are a pull of rank or a Deception that
    // fails and ends the same way, or that passes and sends her away unfought. A fight for a party of the eighth level, rested.)
    Objective {
        optional: true,
        rested: true,
        needs: Some(&Done::PartyLevel(8)),
        prefer: &["attack"],
        avoid: &["misunderstanding", "true soul", "pull rank", "blessing", "stand down", "we're with", "i serve"],
        focus: &[KRESSA, "S_COL_Barracks_SkullLasher"],
        guard: &[crate::play::story::HOST],
        ..plain("fight Kressa the Mistress of Souls in the barracks", "SCL_Main_A", Goal::Talk(KRESSA), Done::Either(&Done::Flag(KRESSA_DEAD), &Done::Either(&Done::Dead(KRESSA), &HALL)))
    },
    // (Every corner of the colony's top level walked, before what is left alive in it is hunted: the user, 2026-12-20, of this area and the towers' prison, "edit
    // code to make sure it is fully explored and kill all enemies etc". The pass walks to this area's ground alone: `explore::focus`.)
    Objective {
        optional: true,
        needs: Some(&Done::PartyLevel(8)),
        ..plain("explore all of the mind flayer colony", "SCL_Main_A", Goal::Explore, Done::Either(&Done::GivenUp("explore all of the mind flayer colony"), &HALL))
    },
    // (The necromancy room's dead and the devourers of the corridors and the kitchen: the hunt weighs each group as any other, and keeps clear of what the party
    // falls to. The Death Shepherd raises the fallen at half their life: he is struck first, then the winged ghouls and the skeleton casters, `combat::plans`.)
    Objective {
        optional: true,
        needs: Some(&Done::PartyLevel(8)),
        ground: Ground::Lair(STATION, COLONY_REACH),
        ..plain("clear the colony's top level of what is left", "SCL_Main_A", Goal::Hunt, Done::Either(&Done::GivenUp("clear the colony's top level of what is left"), &HALL))
    },
    // (Find Mol, the journal's: the eyepatch lies in the necromancer's laboratory.)
    Objective {
        optional: true,
        ..plain(
            "take Mol's eyepatch from the necromancer's laboratory",
            "SCL_Main_A",
            Goal::Take(EYEPATCH),
            Done::Either(&Done::Held(EYEPATCH), &Done::Either(&Done::Step("LOW_FindMol", "FoundMolEyePatch"), &HALL)),
        )
    },
    // (Not the vault behind its brain's puzzle, bg3.wiki "Mind Flayer Colony": a player joins its nodes from the console's marked spot, and the game walks whoever is told to use one up to it,
    // off the spot, which puts the puzzle back: four minutes of it, 2026-12-25. A jar of memories lies in it.)
];

/// The jump into the colony and the errands of the pods' wing.
pub(in crate::play::story::walkthrough) const LINE_D: &[Objective] = &[
    // (Ketheric and his god's avatar below are the act's hardest fight: the party grows to the level Moonrise asked for
    // first, on the smaller fights left in these lands (the user's wish, 2026-12-10: a level-7 party lost Moonrise's
    // hall), the roof being walked down from as long as nobody has jumped.)
    grow!("grow to level 8 before the colony", "SCL_Main_A", 8),
    // (The hole asks whether the party is gathered and ready, and takes all of it down: no way leads back up
    // before the towers' master is dead.)
    Objective {
        needs: Some(&grown!("grow to level 8 before the colony", 8)),
        prefer: &["jump", "go down", "follow", "ready", "let's go"],
        avoid: &["not yet", "wait", "turn back", "leave"],
        rested: true,
        ..plain("jump down after Ketheric into the colony", "SCL_Main_A", Goal::Use(ROOF_HOLE), Done::Either(&Done::Flag(IN_COLONY), &Done::Flag(KETHERIC_DEAD)))
    },
    // Act2_COL_General.txt: the colony's one device on the way is its lift (it starts at the top, the party
    // aboard uses the control on it); then the way leads to the door of the hall where the three chosen stand.
    // Act2_COL_KethericShowdown.txt ("Mizora Rescue: Wyll death"): with Mizora left in her pod, the hall's door kills
    // Wyll for her pact as the party goes in (the bot loaded its save over and over at the door). She is freed first,
    // through the pod's panel: the device on the right lets her out, the one on the left (or "annihilate") kills her,
    // and Wyll with her. (Act2_OriginMoments_Wyll.txt, COL_MizorasRescue.)
    Objective {
        avoid: &["not yet", "wait", "turn back", "leave"],
        ..plain(
            "ride the colony's lift back up for Mizora",
            "SCL_Main_A",
            Goal::Ride(COLONY_LIFT, &[COLONY_LIFT_UP, COLONY_LIFT_DOWN]),
            Done::Either(&Done::Above(COLONY_MIDWAY), &Done::Either(&MIZORA_SETTLED, &Done::Either(&Done::Flag(SHOWDOWN_BEGUN), &Done::Flag(KETHERIC_DEAD)))),
        )
    },
    colony::FREE_MIZORA,
    colony::FREE_US,
    // (The vault behind the great brain past the morgue.)
    colony::OPEN_VAULT,
    colony::TAKE_MIND,
    colony::SET_MIND,
    colony::FREE_MIND,
    // (Zevlor's pod, in the same wing: the freed flayers are a fight of its own, and Zevlor is kept in it.)
    side::ZEVLOR_POD,
    side::ZEVLOR_TALK,
];

/// The lift down to the hall of the three chosen, the fight there, and the way out.
pub(in crate::play::story::walkthrough) const LINE_E: &[Objective] = &[
    plain(
        "ride the colony's lift down",
        "SCL_Main_A",
        Goal::Ride(COLONY_LIFT, &[COLONY_LIFT_UP, COLONY_LIFT_DOWN]),
        Done::Either(&Done::Near(SHOWDOWN_DOOR, COLONY_DEPTHS), &Done::Either(&Done::Flag(SHOWDOWN_BEGUN), &Done::Flag(KETHERIC_DEAD))),
    ),
    // Act2_COL_KethericShowdown.txt: the door asks whether to go in, and takes in whoever stands before it. Gale
    // is the one who speaks in the scene that follows, and is offered to end it all there with the orb in his
    // chest: that ends the game (its credits roll over the party's graves).
    Objective {
        prefer: &["trust me, gale", "stand down", "condemn us", "enter", "go in", "open", "ready", "let's go"],
        avoid: &["detonate", "orb", "do it", "blow", "explode", "sacrifice", "ignite", "end of ends", "end this together", "no other choice", "go ahead", "not yet", "wait", "leave"],
        rested: true,
        ..plain("go in to where Ketheric stands with the chosen", "SCL_Main_A", Goal::Use(SHOWDOWN_DOOR), Done::Either(&Done::Flag(SHOWDOWN_BEGUN), &Done::Flag(KETHERIC_DEAD)))
    },
    // (Ketheric, then what his god makes of him: one fight, the second the harder. The Nightsong is freed from
    // the fight's first rounds on and fights beside the party.)
    Objective {
        prefer: &["trust me, gale", "stand down", "condemn us"],
        avoid: &["detonate", "orb", "do it", "blow", "explode", "sacrifice", "ignite", "end of ends", "end this together", "no other choice", "go ahead"],
        focus: &[KETHERIC],
        // (The Nightsong lies in her soul cage at the fight's start: a helping hand frees her, and she fights beside the
        // party. Left caged, the party fell four times running.)
        guard: &[NIGHTSONG],
        ..plain("kill Ketheric and the avatar of his god", "SCL_Main_A", Goal::Attack(KETHERIC), Done::Flag(KETHERIC_DEAD))
    },
    // (His stone lies on his body: taking it starts the scene that ends the act's story, and brings forth the way
    // out of the colony.)
    plain("take Ketheric's Netherstone", "SCL_Main_A", Goal::Take(NETHERSTONE), Done::Either(&Done::Held(NETHERSTONE), &Done::Flag(DEBRIEFED))),
    Objective { passage: true, ..plain(OUT_OF_THE_COLONY, "SCL_Main_A", Goal::Use(COLONY_PORTAL), Done::Far(SHOWDOWN_DOOR, COLONY_WIDE)) },
    // (The towers' prison, its master dead and nobody left to jail anyone: walked in full, and what still lives in it struck down.)
    prison::EXPLORE_ALL,
    prison::CLEAR_ALL,
    // The debrief at Last Light once the curse is lifted (Act2_SCE_*.txt): Halsin, Jaheira and Minthara (if she lives)
    // are asked along, each when it can be, before the road is taken (there is no way back). (Not before Ketheric's end: Jaheira, met at the inn, had nothing to
    // say to it six times over, 2026-12-23.)
    Objective {
        optional: true,
        needs: Some(&Done::Flag(KETHERIC_DEAD)),
        prefer: RECRUIT,
        avoid: ASKED_ALONG_AVOID,
        ..plain("recruit Halsin", "SCL_Main_A", Goal::Talk(HALSIN), Done::Either(&Done::InParty(HALSIN), &Done::Either(&Done::Flag(HALSIN_IN_PARTY), &Done::Flag(HALSIN_ON_TEAM))))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(KETHERIC_DEAD)),
        prefer: RECRUIT,
        avoid: ASKED_ALONG_AVOID,
        ..plain("recruit Jaheira", "SCL_Main_A", Goal::Talk(JAHEIRA), Done::Either(&Done::InParty(JAHEIRA), &Done::Either(&Done::Flag(JAHEIRA_IN_PARTY), &Done::Flag(JAHEIRA_ON_TEAM))))
    },
    Objective {
        optional: true,
        prefer: RECRUIT,
        avoid: ASKED_ALONG_AVOID,
        ..plain("recruit Minthara", "SCL_Main_A", Goal::Talk(MINTHARA), Done::Either(&Done::InParty(MINTHARA), &Done::Either(&Done::Flag(MINTHARA_IN_PARTY), &Done::Flag(MINTHARA_ON_TEAM))))
    },
];
