//! The last battle's allies of the third act who are still to be won once the Iron Throne is emptied (the user's wish, 2026-12-16: all of
//! them): the duke heard out in camp, Dame Aylin told of the wizard who hunts her and stood by in his tower (which wins her, Isobel and
//! Rolan), the Gondians' Steel Watcher ([`foundry`]) and Counsellor Florrick ([`florrick`]).

use super::act3::{LORROAKAN, TOWER_EXIT, TOWER_PORTAL};
use super::{plain, Done, Goal, Objective, SHADOWHEART, WYLL};

pub(super) mod cellars;
pub(super) mod errands;
pub(super) mod florrick;
pub(super) mod foundry;
pub(super) mod gale;
pub(super) mod hammer;
pub(crate) mod hope;
pub(crate) mod saving;
pub(super) mod spoils;

/// Grand Duke Ulder Ravengard, Wyll's father.
pub(crate) const RAVENGARD: &str = "S_GLO_Ravengard_f6620372-ebd0-4511-a39d-8c2d4ad03f03";
/// Set once he is safe in the party's camp (he stands by the party in the last battle).
pub(super) const DUKE_IN_CAMP: &str = "CAMP_Ravengard_State_RavengardInCamp_37309008-04cf-493c-8ca6-43034d331a8a";
/// Set when he has told Wyll of the wyrm under the city.
pub(super) const WYRM_TOLD: &str = "GLO_Wyll_Event_RavengardWyrmwayQuest_a0383a14-5576-656c-1030-2439279ffc82";
/// Set when he has been told how the wyrm fell.
pub(crate) const DUKE_TOLD: &str = "CAMP_Ravengard_Event_TurnedInQuest_d7e46c3c-e6a1-b962-d7c8-04fa3eaa2242";
/// Set when the wyrm Ansur is beaten.
pub(crate) const ANSUR_FELL: &str = "WYR_SkeletalDragon_State_Defeated_bafbffed-bb3f-43b0-a006-7bac257a633c";
/// The wyrm is beaten.
pub(super) const ANSUR_DOWN: Done = Done::Flag(ANSUR_FELL);
/// What is said to the duke, the one that moves him on first (each of the first five pleases Wyll; the mind shown him takes no roll).
pub(crate) const DUKE_YES: &[&str] = &[
    "your faith in wyll is well-founded",
    "call on the parasite",
    "sacrificed his soul to save yours",
    "devoted his life to protecting the coast",
    "this is how you thank him",
    "battle with ansur",
    "a hero, not an aristocrat",
    "a dangerous influence",
    "what do you make of this",
    "seek the wyrm",
    "a dragon living under the city",
    "go on.",
    "florrick is free",
    "you two made up",
    "gets what's coming",
    "follow your heart",
    "blade of avernus",
    // (Said by Wyll himself, the hero: his own soul for his father's, and the Blade, not the duke.)
    "i sacrificed my soul to save yours",
    "nothing to forgive",
    "connect with your father's mind",
    "seek the wyrm",
    "call me the blade of avernus",
    "i am the blade of frontiers, eternal protector",
];
/// What is never said to him.
pub(crate) const DUKE_NO: &[&str] = &[
    "let's talk later",
    "let you drown",
    "grand duke.",
    "a grand duke?",
    "proud duke",
    "footsteps",
    "can't turn down",
    "let the dragon sleep",
    "fairy tale",
    "for free",
    "save my own skin",
    "not about to",
    "gortash alive",
    "real bastard",
    "attack",
    "the blade of frontiers is dead",
    "can't forgive you",
    "you know nothing",
    "just like you to judge",
];

/// The duke in the party's camp (_Gustav_CampFollowers_PostEA.txt): landed, he goes there by himself. With Wyll by, it is the talk of the
/// three of them, and he tells of the wyrm under the city.
pub(super) const DUKE: &[Objective] = &[Objective {
    optional: true,
    with: &[WYLL],
    prefer: DUKE_YES,
    avoid: DUKE_NO,
    ..plain("hear Ravengard out in camp with Wyll", "CTY_Main_A", Goal::Talk(RAVENGARD), Done::Either(&Done::Either(&Done::Flag(WYRM_TOLD), &ANSUR_DOWN), &Done::Unset(DUKE_IN_CAMP)))
}];

/// Dame Aylin, the Nightsong.
pub(crate) const AYLIN: &str = "S_GLO_Nightsong_6c55edb0-901b-4ba4-b9e8-3475a8392d9b";
/// Rolan, Lorroakan's apprentice.
const ROLAN: &str = "S_GLO_Prodigy_b6a3a9e9-b6eb-4c19-ab3f-4c431178fe1b";
/// What wins him over while the others are fought: the cleric's fifth circle, cast on him.
const ROLAN_WON: (&str, &str) = ("Target_DominatePerson", ROLAN);
/// What is laid on him before the talk: he has seventy hit points, and a myrmidon's blow and his master's lightning took them all before anybody who heals had a turn (2026-12-26).
const ROLAN_WARDS: &[&str] = &["Target_DeathWard", "Target_WardingBond", "Target_Sanctuary"];
/// Set when Aylin has heard of the wizard's plan.
pub(crate) const AYLIN_KNOWS: &str = "LOW_Nightsong_Knows_LorroakansPlan_00d4715e-55c1-483e-9d70-9abb2c9c1d81";
/// Set when she flies to the tower for him.
const AYLIN_AT_TOWER: &str = "LOW_Nightsong_Event_GoToRamazithTower_59fab159-060f-424c-9fd9-43cc00a88db9";
/// Set when Lorroakan is dead.
pub(super) const LORROAKAN_DEAD: &str = "LOW_Lorroakan_State_IsPermadefeated_2c446081-2f24-49c4-84d9-b8f64a3d3098";
/// Set when the party was on his side.
const AYLIN_SOLD: &str = "LOW_SorcerousSundries_State_PlayersSideWithLorroakan_24c45d86-9027-48cc-afdd-3e6bac7d5425";
/// Set when she lies in his cage.
const AYLIN_CAGED: &str = "LOW_SorcerousSundries_State_NightsongCaged_d9739530-c72a-4ad8-96f0-7ec71bbcfd98";
/// Set the first night after it, as she comes back to the camp. (Not the flag of her taking her leave of it: that one waits for a talk
/// with her, and the party slept night after night for it with her standing by, 2026-12-17.)
const AYLIN_BACK: &str = "LOW_SorcerousSundries_State_NSReturnedFromRamazith_b7cbc725-249c-48ba-9146-6cf9292c4c0c";
/// What sends her after him.
pub(crate) const AYLIN_TOLD: &[&str] =
    &["called lorroakan is looking for you", "take him down - together", "put an end to him", "cage you like ketheric", "contract for your capture", "violent mercenary"];
/// What is said before the wizard: Rolan turned first (the roll of 15 before the one of 18), then Aylin's side taken.
pub(crate) const TOWER_YES: &[&str] = &[
    "lorroakan's magic is tainted",
    "what it is to be tempted",
    "not after all you've suffered",
    "twice the wizard",
    "i came to stop you",
    "over for you, wizard",
    "reconsider your position",
    "already tried stealing",
    "one more word about this",
    "in my little finger",
];
/// What sells her, or loses Rolan.
pub(crate) const TOWER_NO: &[&str] = &["go quietly", "you can have the immortal", "just here to watch", "we should go", "wants power", "attack rolan", "pleasure", "don't make me kill you"];
/// What keeps her from it.
pub(crate) const AYLIN_NOT: &[&str] = &["don't pursue", "wouldn't worry", "it's nothing", "deceived him", "balthazar", "just wants to talk", "leave"];
/// Set when the wizard was met with her in the camp: she is to be told of him.
pub(crate) const AYLIN_DUE: &str = "LOW_Lorroakan_State_WaitingForCampNightsongDialog_ce238f16-8215-48f8-90b4-a503a4426efd";

/// Dame Aylin against Lorroakan (Act3b_LOW_SorcerousSundries.txt). Told of him in camp she flies to the tower and waits there; the next
/// of the party to step up to him starts the talk, then the fight. Rolan is drawn in on his master's side: one of three rolls turns him,
/// and if none does he is neither struck nor knocked out (the script makes him the party's enemy for good as the fight begins, and who is
/// that is dead to the story once knocked out: seen so on 2026-12-16): Shadowheart dominates his mind, his fellows fall, the fight is over
/// with him alive, and the party is out by the portal before the spell wears off. His master dead and he alive, he keeps the tower. The
/// night after, she and Isobel take their leave of the camp, till the last battle.
pub(super) const TOWER: &[Objective] = &[
    Objective {
        optional: true,
        prefer: AYLIN_TOLD,
        avoid: AYLIN_NOT,
        ..plain("tell Dame Aylin of Lorroakan", "CTY_Main_A", Goal::Talk(AYLIN), Done::Either(&Done::Flag(AYLIN_AT_TOWER), &Done::Flag(LORROAKAN_DEAD)))
    },
    Objective {
        optional: true,
        rested: true,
        guided: true,
        prefer: TOWER_YES,
        avoid: TOWER_NO,
        focus: &["S_LOW_Lorroakan_a9d4b71d"],
        with: &[SHADOWHEART],
        won_over: &[ROLAN],
        guard: &[ROLAN],
        wards: ROLAN_WARDS,
        casts: &[ROLAN_WON],
        undo: &[AYLIN_SOLD, AYLIN_CAGED],
        ..plain(
            "go up to Lorroakan at Dame Aylin's side",
            "CTY_Main_A",
            Goal::Use(TOWER_PORTAL),
            Done::Either(&Done::Near(LORROAKAN, 60.0), &Done::Either(&Done::Flag(LORROAKAN_DEAD), &Done::Unset(AYLIN_AT_TOWER))),
        )
    },
    // (Walking up to him steps on the trigger before his chair: the talk begins by itself, and the fight on its heels.)
    Objective {
        optional: true,
        guided: true,
        prefer: TOWER_YES,
        avoid: TOWER_NO,
        focus: &["S_LOW_Lorroakan_a9d4b71d"],
        with: &[SHADOWHEART],
        won_over: &[ROLAN],
        guard: &[ROLAN],
        wards: ROLAN_WARDS,
        casts: &[ROLAN_WON],
        undo: &[AYLIN_SOLD, AYLIN_CAGED],
        ..plain("strike Lorroakan down in his tower", "CTY_Main_A", Goal::Reach(LORROAKAN, 4.0), Done::Either(&Done::Flag(LORROAKAN_DEAD), &Done::Unset(AYLIN_AT_TOWER)))
    },
    // (A word with Aylin over his body, "One of the greatest tragedies of revenge", and with Rolan: any kind answer; both show a "!".)
    // (At once: the portals open as the fight ends, and Rolan is an enemy again as soon as the spell wears off.)
    Objective {
        optional: true,
        passage: true,
        hurried: true,
        unsaved: true,
        with: &[SHADOWHEART],
        won_over: &[ROLAN],
        casts: &[ROLAN_WON],
        ..plain("leave the fallen wizard's tower", "CTY_Main_A", Goal::Use(TOWER_EXIT), Done::Far(LORROAKAN, 200.0))
    },
    Objective {
        optional: true,
        prefer: &["he had it coming", "rest easy now", "he'll be the last"],
        ..plain("sleep until Dame Aylin is back from the tower", "CTY_Main_A", Goal::Nights, Done::Either(&Done::Flag(AYLIN_BACK), &Done::Unset(LORROAKAN_DEAD)))
    },
];
