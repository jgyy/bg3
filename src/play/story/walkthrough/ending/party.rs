//! The party six months after, by night in the camp in the wilds (bg3.wiki/wiki/Epilogue; Act3c_EPI.txt, Act3c_EPI_MainEpilogue.txt): everybody
//! is talked with once and heard to the end, the letters and the gazettes are read, and only then is Withers asked what comes next: the toast
//! and the credits. (Nobody there shows a mark over their head, so each is named here. Whoever is hurt ends the party at once, and badly:
//! nothing is attacked or thrown.)

use super::*;

/// The camp's level.
pub(crate) const EPILOGUE: &str = "EPI_Main_A";
/// Set once the party has been greeted and is free to walk about.
const PARTY_BEGUN: &str = "EPI_Epilogue_State_PartyGameplayStarted_1ff87c8c-a363-45fb-aeb8-762abc69b99e";
/// Set when Withers is told that everybody was seen: the toast and the credits follow.
const PARTY_OVER: &str = "EPI_Epilogue_State_EndEpilogue_72e1d047-ec76-4b10-b2f3-fb6929105059";
/// Volo.
const VOLO: &str = "S_GLO_Volo_2af25a85-5b9a-4794-85d3-0bd4c4d262fa";
/// Tara, Gale's tressym.
const TARA: &str = "S_GLO_Gale_Tressym_ada7ee81-829d-48c7-ba73-9c9ec191d236";
/// Milil, the Lord of Song, at the bandstand.
const MILIL: &str = "S_EPI_DivineBard_4a0c8230-f2f0-4bf0-89bc-b16989ea824c";
/// The Chest of Grateful Words: a letter from everybody the party helped.
const LETTERS: &str = "S_EPI_Letterbox_a8c7f035-7564-46fe-88ac-a70faabdd7c0";
/// The chest of clothes.
const CLOTHES: &str = "S_EPI_MrDressupChest_32b2a82b-fdfa-4d0e-9b98-5ff292bdc199";

/// Somebody to talk with at the party, once: `seen` is set by their first words, and `there` while they are at the party at all.
macro_rules! guest {
    ($name:literal, $who:expr, $seen:literal, $there:literal) => {
        Objective { optional: true, ..plain($name, EPILOGUE, Goal::Talk($who), Done::Either(&Done::Flag($seen), &Done::Unset($there))) }
    };
}

/// Something to read or look into at the party, once, where it is there.
macro_rules! read {
    ($name:literal, $what:expr) => {
        Objective { optional: true, ..plain($name, EPILOGUE, Goal::UseOnce($what), Done::Either(&Done::GivenUp($name), &Done::Gone($what))) }
    };
}

/// The party, in order.
pub(in super::super) const LINE: &[Objective] = &[
    // (The first steps: until the greeting is over nobody is marked as there.)
    Objective { held: true, ..plain("look in on the party", EPILOGUE, Goal::Reach(LETTERS, 4.0), Done::Flag(PARTY_BEGUN)) },
    read!("read the letters at the party", LETTERS),
    read!("read the party's first gazette", "S_EPI_Epilogue_Gazette_001_ea77d731-729d-43da-900d-d7a2573faa82"),
    read!("read the party's second gazette", "S_EPI_Epilogue_Gazette_002_d2948aa7-644e-4743-8d31-8a17b9cb6682"),
    read!("read the party's third gazette", "S_EPI_Epilogue_Gazette_003_2c7c152c-4062-43f5-8db6-d694f04d9f71"),
    read!("read the party's fourth gazette", "S_EPI_Epilogue_Gazette_004_580d2ecd-d94b-4619-8e10-c539474cd56a"),
    read!("read the party's fifth gazette", "S_EPI_Epilogue_Gazette_005_718ffea0-5f22-4588-8161-69ca5325ae43"),
    read!("look into the party's chest of clothes", CLOTHES),
    // (The cub before the druid, who is then asked to take him in.)
    guest!(
        "talk with the owlbear at the party",
        OWLBEAR_CUB,
        "EPI_Epilogue_HasMet_Owlbear_6593b22b-d795-2b19-48f6-333373eb4780",
        "EPI_Epilogue_State_OwlbearPresent_c82fdbb9-6a15-4f06-95d2-7e4babf2a982"
    ),
    guest!("talk with Halsin at the party", HALSIN, "EPI_Epilogue_HasMet_Halsin_d1b8a332-8a97-9dcb-92c7-99fa081a8133", "EPI_Epilogue_State_HalsinPresent_e6847fa6-678a-4b4c-bb3b-4cfa61fbeb40"),
    Objective {
        optional: true,
        ..plain(
            "talk with Scratch at the party",
            EPILOGUE,
            Goal::Talk(SCRATCH),
            Done::Either(
                &Done::Either(
                    &Done::Flag("EPI_Epilogue_Scratch_PetPal_HasMet_e5d0d29d-91d9-d2b9-048d-8e44bbb73b5f"),
                    &Done::Flag("EPI_Epilogue_Scratch_NoPetPel_Hasmet_ed6df44b-ddcc-ad1a-0336-91468f4a4152"),
                ),
                &Done::Unset("EPI_Epilogue_State_ScratchPresent_e0c535d3-9610-4073-9047-73b40c5b8631"),
            ),
        )
    },
    guest!(
        "talk with Shadowheart at the party",
        SHADOWHEART,
        "EPI_Epilogue_Shadowheart_State_Hasmet_7ca3c49e-ba45-9662-986d-aea64a47add7",
        "EPI_Epilogue_State_ShadowheartPresent_60d0df30-0d71-4cf9-8808-13c4612014b6"
    ),
    guest!("talk with Gale at the party", GALE, "EPI_Epilogue_HasMet_Gale_a10ed216-4c27-f987-9ee6-69405c9b9e9b", "EPI_Epilogue_State_GalePresent_5693605b-02e5-4076-8555-f546ad08eb53"),
    guest!(
        "talk with Tara at the party",
        TARA,
        "EPI_Epilogue_Tara_AvatarNotPartneredGale_HasMet_e2b4d65f-9631-cfbe-3776-42f6906a5ea9",
        "EPI_Epilogue_State_TaraPresent_3a3c5588-9b88-42bd-9357-8596543cbb36"
    ),
    guest!("talk with Astarion at the party", ASTARION, "EPI_Epilogue_HasMet_Astarion_62db368f-19af-6ca3-c00b-7c1c4d9f930a", "EPI_Epilogue_State_AstarionPresent_d742f00c-889a-4d7b-acaa-343f8a354607"),
    guest!("talk with Wyll at the party", WYLL, "EPI_Epilogue_Wyll_HasMet_61c10178-482c-5981-fc0f-2c2baa879eef", "EPI_Epilogue_State_WyllPresent_98163450-fd0a-4807-a872-a5afc0f54ed4"),
    guest!(
        "talk with Karlach at the party",
        KARLACH,
        "EPI_Epilogue_Karlach_KarlachInHells_Hasmet_729c03de-3871-b25c-85f9-1b2e86eeef08",
        "EPI_Epilogue_State_KarlachPresent_fec802e3-7904-4859-bc5e-c63bfd4b3783"
    ),
    guest!("talk with Lae'zel at the party", LAEZEL, "EPI_Epilogue_HasMet_Laezel_6e30cdaf-463b-6013-42c4-ff58e242793a", "EPI_Epilogue_State_LaezelPresent_614de8c3-2df5-43c6-b0e9-b8dbd8c3bb37"),
    guest!("talk with Jaheira at the party", JAHEIRA, "EPI_Epilogue_HasMet_Jaheira_daa5ebd2-a7e8-e734-e640-11dde51e01c5", "EPI_Epilogue_State_JaheiraPresent_2b037230-1c7e-4064-815c-b97f08f1d0d9"),
    // (Happy Hoarson, whom Minsc brings along where he stands with Nine-Fingers, speaks in this talk.)
    Objective {
        optional: true,
        ..plain(
            "talk with Minsc at the party",
            EPILOGUE,
            Goal::Talk(MINSC),
            Done::Either(
                &Done::Either(
                    &Done::Flag("EPI_Epilogue_Minsc_HasMet_7e1e9a62-3a53-c937-0caf-359216902680"),
                    &Done::Flag("EPI_Epilogue_Minsc_PartneredWithNineFingers_HasMet_08d8bedf-d70c-6818-abda-2d39558a63b8"),
                ),
                &Done::Unset("EPI_Epilogue_State_MinscPresent_4248df42-fb07-4266-9731-2a8b01e3935b"),
            ),
        )
    },
    guest!("talk with Minthara at the party", MINTHARA, "EPI_Epilogue_HasMet_Minthara_f1167e01-494b-82c4-e3ce-68eec7bd9e84", "EPI_Epilogue_State_MintharaPresent_62daf94d-8677-4ce8-8cd4-f50afadb0017"),
    guest!("talk with Volo at the party", VOLO, "EPI_Epilogue_Volo_HasMet_8c0da2b7-6f3e-3487-0b28-5f3cc4cf7547", "EPI_Epilogue_State_VoloPresent_d0b1685b-3f6b-4b83-a8c3-b72d6d6e7bcb"),
    Objective { optional: true, ..plain("talk with Milil at the bandstand", EPILOGUE, Goal::Talk(MILIL), Done::Flag("EPI_Epilogue_HasMet_DivineBard_6c9df54e-dc4c-edf8-e653-53ba82ea28dd")) },
    // Withers' workshop in the ruin, south-east of the fire.
    read!("read Withers' note in his workshop", "S_EPI_WithersNote_5037e1b5-116e-44f1-aafb-eae3ff12e929"),
    read!("read the Book of Willing Souls", "S_END_WithersBook_014a584f-dbdd-4f6b-8f06-3f8bddebf96e"),
    read!("read Volo's guide in Withers' workshop", "BOOK_Book_A_VoloGBG_Signed_A_000_5d828e00-3ac2-4727-8bd6-120f7ed11c90"),
    read!("read the makers' letter at the party", "S_EPI_Letter_LarianThanks_ac740182-6a85-4616-a3e6-b40bf0d093c5"),
    // (A word with him that does not end the party, while anybody is left to see.)
    Objective {
        optional: true,
        prefer: &["return to the party"],
        avoid: &["caught up with everyone", "what comes next"],
        ..plain(
            "have a word with Withers at the party",
            EPILOGUE,
            Goal::Talk(WITHERS),
            Done::Either(&Done::Flag("EPI_Epilogue_Withers_HasMet_299ac6f0-533e-18dc-c6e2-aeffa5a2420c"), &Done::Flag(PARTY_OVER)),
        )
    },
    Objective {
        // (Not "leave": the answer "Leave." walks off from Withers, and the credits never roll.)
        prefer: &["caught up with everyone", "what comes next"],
        avoid: &["leave.", "return to the party", "come with you", "kill", "end my life"],
        ..plain("end the party with Withers", EPILOGUE, Goal::Talk(WITHERS), Done::Flag(PARTY_OVER))
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_is_talked_with_before_the_end_is_asked_for() {
        let guests = [OWLBEAR_CUB, HALSIN, SCRATCH, SHADOWHEART, GALE, TARA, ASTARION, WYLL, KARLACH, LAEZEL, JAHEIRA, MINSC, MINTHARA, VOLO, MILIL, WITHERS];
        let at = |who: &'static str| LINE.iter().position(|o| o.goal == Goal::Talk(who)).unwrap_or_else(|| panic!("{who} is talked with"));
        assert!(guests.iter().all(|who| at(who) + 1 < LINE.len()), "and before the last word");
        assert!(at(OWLBEAR_CUB) < at(HALSIN), "the druid is asked to take in a cub that was asked first");
        let last = LINE.last().expect("the end");
        assert_eq!((last.goal, last.done), (Goal::Talk(WITHERS), Done::Flag(PARTY_OVER)));
        let asks_for_the_end = |o: &&Objective| o.prefer.iter().any(|p| p.contains("caught up"));
        assert_eq!(LINE.iter().filter(asks_for_the_end).count(), 1);
    }

    #[test]
    fn nobody_is_hurt_at_the_party() {
        assert!(LINE.iter().all(|o| o.level == EPILOGUE && !matches!(o.goal, Goal::Attack(_) | Goal::Hunt | Goal::Explore) && o.casts.is_empty()));
    }

    #[test]
    fn who_is_not_there_is_not_waited_for() {
        for o in LINE.iter().filter(|o| matches!(o.goal, Goal::Talk(_) | Goal::UseOnce(_))).filter(|o| o.name != "end the party with Withers") {
            assert!(o.optional, "{}", o.name);
        }
    }
}
