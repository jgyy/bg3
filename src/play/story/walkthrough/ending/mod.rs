//! The end of the story, from the Morphic Pool to the docks (the user's wish, 2026-12-16, and bg3.wiki/wiki/Endings: the best there is):
//! nobody of the party turns mind flayer, the allies stand by the party in the High Hall, the brain is told to destroy the tadpoles and itself, and on the
//! docks Lae'zel is asked to stay, Gale gives the crown up and Karlach goes home to Avernus with Wyll. Orpheus is freed with his hammer and turns himself
//! to wield the stones: given to the Emperor, they cost Lae'zel, who has come over to her prince, but for a roll of 30, and no save is loaded to throw it
//! again (the user, 2026-12-26: "i cant be save scumming for 20 critical success"). The Emperor has them where the party comes without the hammer. The party six months after is [`party`]'s; what is said in all of it is `dialog::finale`'s.

use super::act3::GORTASH;
use super::allies::hope::HAMMER;
use super::*;

pub(super) mod party;

/// Set once Gale climbs the brain's stem alone, to end it and himself.
const GALE_GOES_ALONE: &str = "END_BrainBattle_Event_GaleAscendsTheStalkAlone_217731da-1297-09b6-52b0-e9ee8580e70c";
/// Where the brain is confronted.
const CONFRONT: &str = "S_END_NetherbrainConfrontBox_6f265a52-a652-4762-99ba-4c1a9f8b4c06";
/// The Emperor.
pub(in crate::play::story::walkthrough) const EMPEROR: &str = "S_GLO_Emperor_73d49dc5-8b8b-45dc-a98c-927bb4e3169b";
/// Orpheus, the githyanki's prince, chained in the prism.
const ORPHEUS: &str = "S_GLO_Orpheus_47c90728-af68-4cbc-baaa-6497eebd8d7e";
/// The two crystals his chains hang on: a blow with his hammer in hand breaks each (Act3c_END_IllithidOptions.txt).
const SHACKLES: (&str, &str) = ("S_END_CrystalShakle_001_ce41cb70-e763-460c-a368-61011365e589", "S_END_CrystalShakle_002_75024e98-273c-4967-826c-470ca7ca7879");
/// The blow that breaks them.
pub(in crate::play::story::walkthrough) const BLOW: &str = "Target_MainHandAttack";
/// The things a plain blow breaks only with something in hand, and what that is.
pub(in crate::play::story) const STRUCK_WITH: [(&str, &str); 3] = [(SHACKLES.0, HAMMER), (SHACKLES.1, HAMMER), (super::undone::artist::PORTRAIT, super::allies::errands::REVOCATION)];
/// The way out of the prism is open, or the party is through it.
const WAY_OUT: Done = Done::Either(&Done::Flag("END_IllithidOptions_State_ExitPortalAvailable_b97872a1-59cc-40cd-8963-e06be614adc0"), &Done::Flag(LEFT_PRISM));
/// The Emperor was refused, and is the brain's.
const REFUSED: Done = Done::Flag("END_IllithidOptions_Event_EmperorBetrayal_411c2575-bfbc-449c-9762-edad4285aafd");
/// Orpheus is free of his chains, or no longer to be freed.
const UNCHAINED: Done = Done::Either(&Done::Flag("END_IllithidOptions_State_OrpheusIsFree_3b747050-1be0-432e-9de6-e48faa4b74bb"), &WAY_OUT);
/// The way out of the prism once the stones are given.
pub(in crate::play::story::walkthrough) const PRISM_EXIT: &str = "S_END_ResolutionExitPortal_Illithid_2a62d420-290b-47e5-a224-71b5cda70f50";
/// The party left the astral prism.
pub(in crate::play::story::walkthrough) const LEFT_PRISM: &str = "END_IllithidOptions_State_LeftAstralPrism_db4fa8cd-9901-bda6-b5ee-b341075c02ce";
/// Where the allies' house is left.
const ALLIES_EXIT: &str = "S_END_AlliesExitArea_d70ddde8-3aa6-4167-b9d7-eeea5d7f0fc8";
/// The room behind the High Hall, where the nautiloid is.
const NAUTILOID_ROOM: &str = "S_END_NautiloidSafeZoneBox_fee49087-ff00-4e2f-af26-43f855014c90";
/// Set on whoever of the party walks out past the allies (Act3c_END_GatherYourAllies.txt).
const PAST_ALLIES: &str = "END_GatherYourAllies_State_BeyondHirelings_7b3f93f8-274d-4803-a9bc-5023590c91c4";
/// The statue on the High Hall's south stair, which topples into a way over once destroyed.
const FALLING_STATUE: &str = "S_END_FallingStatue_4306e75f-1bf9-4bb7-860d-18dcd3626241";
/// The objective that topples it.
const TOPPLE_STATUE: &str = "topple the crumbling statue on the High Hall's stair";
/// What the High Hall's fight holds that no other does: the nautiloid's spotter, which calls its bombardment down.
const HALL_FIGHT: &str = "NautiloidSpotter";
/// The locked door of the High Hall's north stair (26 hit points).
const BLOCKING_DOOR: &str = "S_END_InteriorBlockingDoor_de05efba-912f-4d1d-ad3b-e8019f2a618b";
/// The nautiloid left.
const NAUTILOID_LEFT: &str = "END_HighHallInterior_State_NautiloidLeft_ed57695e-adb6-4a4e-8f84-4e9dfc28f318";
/// The brain stem to climb.
const BRAIN_STEM: &str = "S_END_BrainStemClimb_3270ca2c-67ef-40d3-a980-8eeb580ece75";
/// The party fights atop the brain.
pub(crate) const ATOP: &str = "END_General_State_CurrentlyInBrainBattle_0d7205b2-0d55-4540-8737-543253873cd6";
/// The crown the mind flayer must dominate.
const CROWN: &str = "S_END_Crown_704f1e91-8d56-4772-98d8-54c5d8a6af20";
/// Its compulsion, cast on the crown and held until the caster's next turn (the Emperor has it once given the stones).
const DOMINATION: (&str, &str) = ("Target_END_Mindflayer_CrownDomination", CROWN);
/// The way into the brain's mind is open.
const MIND_OPEN: &str = "END_BrainBattle_State_PortalOpen_d55bc4d7-eabb-1c01-88e4-28e3456bd1c7";
/// The portal into it.
const MIND_PORTAL: &str = "S_END_MindPortal_06463ecc-d906-4c7c-b4e0-41e69abccc36";
/// What the names of the enemies atop the brain hold (its mind flayers and tentacles).
const BRAIN_FIGHT: &str = "BrainBattle";
/// The brain within.
const MIND_BRAIN: &str = "S_END_MindBrain_f8bb04a3-22e5-41b0-aed7-5dcf852343d1";
/// The brain was destroyed.
pub(in crate::play::story::walkthrough) const DESTROYED: Done = Done::Either(
    &Done::Flag("END_FinalDecisions_Event_PlayerDestroyedBrain_86f3e51d-873b-204d-7328-0c982f83e623"),
    &Done::Flag("END_FinalDecisions_Event_EmperorDestroyedBrain_30d7e102-fff0-6988-70ce-9ef85112b7e9"),
);
/// The rusted bars across the stream south of the Upper City's citadel: broken, they open the way into its sewers.
const SEWER_BARS: &str = "S_END_Debug_SewerGratesOutside_af613949-8da2-46e9-a3c4-3e157512ac9c";
/// The way down behind them (it answers no hand until the bars are broken).
const SEWER_DOWN: &str = "S_END_SewerGrateEntrance_dc1ee6b6-ecde-458f-a411-b8881426f7e7";
/// The way back up, in the sewers' first room.
const SEWER_UP: &str = "S_END_SewerGrateInside_29bf04f3-2f52-41d8-91fa-8aac0ad82b03";
/// What tells that the stones went astray in the prism: somebody of the party turned or offered the means to, the party the brain's, Lae'zel or Orpheus set
/// against it.
const STONES_ASTRAY: &[&str] = &[
    "END_IllithidOptions_State_OrpheusHostile_779f9ca6-4436-46dc-9e68-cb97e9ea1172",
    "END_General_State_PlayerIsMindFlayer_d138f537-2268-49a6-8dc4-256bd9cf5633",
    "END_General_State_SupremeTadpoleAvailable_0177c452-90cc-4c29-83b8-4acaa2902b27",
    "GLO_ThrallOfTheAbsolute_Event_AstralPrism_4d658c40-92a9-4c2b-9828-acc604789025",
    "END_IllithidOptions_Event_OrpheusPathLaezelBetrayed_2be665c6-da32-4e78-bae2-a83fb1b72368",
    "END_IllithidOptions_Event_VlaakithPathLaezelBetrayed_9d571d9a-fe2c-41eb-9e2c-2667364f8404",
];
/// Set when somebody takes the brain for their own instead of ending it.
pub(in crate::play::story::walkthrough) const BRAIN_RULED: &str = "END_BrainBattle_Event_EvilFinalDecision_71617aed-6f56-ad38-5657-189de2628cc8";
/// Set when Lae'zel holds to her queen on the docks, by a roll of 30 lost or an answer that lets her go.
const LAEZEL_TO_HER_QUEEN: &str = "END_GameFinale_State_LaezelVlaakithPath_7acb346a-df49-8719-aa2a-124a1c04791f";
/// Set when Karlach's engine burns out, and she with it.
const KARLACH_BURNED: &str = "ORI_Karlach_State_EngineBurnedOut_2cd8d398-d6ec-3227-2dfb-975127fb5393";
/// What is taken back on the docks. (Not that Lae'zel flies off to lead her people in Orpheus's stead: she lives, and is no longer her queen's.)
pub(crate) const DOCKS_ASTRAY: &[&str] = &[LAEZEL_TO_HER_QUEEN, KARLACH_BURNED];

/// The stretch, in order.
pub(super) const LINE: &[Objective] = &[
    // Act3c_END_MorphicPool.txt: the stones are shown the brain; it does not yield (its last roll asks for 99), and the party wakes in
    // the prism.
    Objective {
        prefer: &["stones", "dominate", "command"],
        avoid: &["submit", "kneel", "surrender", "give up", "allow the brain", "bow before"],
        // (Gortash, with the party by the pact, waits at the pool: a blow at him bars the confrontation until his stone
        // is looted.)
        guard: &[GORTASH],
        ..plain(
            "confront the Netherbrain",
            "END_Main",
            Goal::Reach(CONFRONT, 3.0),
            Done::Either(&Done::Flag("END_General_State_CurrentlyInAstralPlane_b3cf6c91-4d1c-4dcf-bc57-262f7d0f02b9"), &Done::Flag(LEFT_PRISM)),
        )
    },
    // Act3c_END_IllithidOptions.txt: the Emperor is refused the stones and goes over to the brain; with the hammer in hand each of the two crystals is broken
    // by a blow, and Orpheus, freed, turns himself. No answer of it hangs on a roll. (Without the hammer the Emperor takes the stones, as before.)
    Objective {
        prefer: &["i have the hammer", "you do it", "explain", "go on"],
        avoid: &["i will become", "i'll transform", "attack", "never", "kill you"],
        undo: STONES_ASTRAY,
        ..plain("refuse the Emperor the stones", "END_Main", Goal::Talk(EMPEROR), Done::Either(&REFUSED, &UNCHAINED))
    },
    Objective { undo: STONES_ASTRAY, ..plain("break Orpheus's first chain", "END_Main", Goal::Cast(BLOW, SHACKLES.0), Done::Either(&Done::Destroyed(SHACKLES.0), &UNCHAINED)) },
    Objective { undo: STONES_ASTRAY, ..plain("break Orpheus's second chain", "END_Main", Goal::Cast(BLOW, SHACKLES.1), Done::Either(&Done::Destroyed(SHACKLES.1), &UNCHAINED)) },
    Objective {
        prefer: &["are you willing to do that", "you are a true hero"],
        avoid: &["i'll do it", "that's what it takes", "i'll do as you say", "attack", "kill"],
        undo: STONES_ASTRAY,
        ..plain("hear out Orpheus, who will turn himself", "END_Main", Goal::Talk(ORPHEUS), WAY_OUT)
    },
    // (The way out opens in the same breath as a bad turn is written down: it is looked for here too.)
    Objective { undo: STONES_ASTRAY, ..plain("leave the astral prism", "END_Main", Goal::Use(PRISM_EXIT), Done::Flag(LEFT_PRISM)) },
    // (Act3c_END_GatherYourAllies.txt: Koll the Red, the last-minute trader in the allies' guard house, sells angels' potions, scrolls
    // to raise the dead and elixirs: the last shop before the brain.)
    Objective {
        optional: true,
        ..plain(
            "sell and buy all there is at the last trader among the allies",
            "END_Main",
            Goal::Shop(shops::HIGH_HALL),
            Done::Either(&Done::GivenUp("sell and buy all there is at the last trader among the allies"), &Done::Flag(NAUTILOID_LEFT)),
        )
    },
    // Act3c_END_GatherYourAllies.txt: the allies' house is come to with the portal, and the speech to them begins of itself.
    // (Done once the story writes the host past them: the trigger's middle lies under the street, more than 4 m below whoever stands in it,
    // and the host stood in it a minute, ordered on to it again and again, 2026-12-17.)
    plain(
        "walk out past the gathered allies",
        "END_Main",
        Goal::Reach(ALLIES_EXIT, 3.0),
        Done::Either(&Done::Near(ALLIES_EXIT, 4.0), &Done::Either(&Done::Flag(PAST_ALLIES), &Done::Flag(NAUTILOID_LEFT))),
    ),
    // Act3c_END_Courtyard.txt: the Upper City's sewers are stood in and left again (their gate's lever is let be: the goblin
    // behind it calls every foe below to arms, and no rest follows before the brain).
    Objective { optional: true, ..plain("break the rusted bars of the sewers", "END_Main", Goal::Attack(SEWER_BARS), Done::Either(&Done::Destroyed(SEWER_BARS), &Done::Flag(NAUTILOID_LEFT))) },
    Objective { optional: true, ..plain("go down into the Upper City's sewers", "END_Main", Goal::Use(SEWER_DOWN), Done::Either(&Done::SetFoot("END_HighHallSewer"), &Done::Flag(NAUTILOID_LEFT))) },
    Objective { held: true, ..plain("come back up from the sewers", "END_Main", Goal::Use(SEWER_UP), Done::Far(SEWER_UP, 100.0)) },
    // Act3c_END_HighHallInterior.txt: the High Hall's south stair is blocked by a crumbling statue, which once destroyed topples and lays
    // a platform to walk over (bg3.wiki, High Hall: shoved over with a DC 20 Strength check; the map's way ended 17 m short of the
    // nautiloid's safe room and the party stood in the street, 2026-12-17). The locked door of the north stair breaks too, where it does
    // not.
    // (Both under the nautiloid's fire too: its fight is not won by fighting, the mind flayers it lands coming every round (bg3.wiki, High
    // Hall); it ends once one of the party stands in the safe room. Fought, it was lost at the foot of the statue, 2026-12-17.)
    // (Used, it is shoved: a Strength check, which topples it when passed (Act3c_END_HighHallInterior.txt). Blows at it took nothing
    // off it in the fight.)
    // (Each use one roll, of anybody beside it: it is shoved until it falls.)
    Objective {
        optional: true,
        in_combat: Some(HALL_FIGHT),
        retries: 24,
        ..plain(TOPPLE_STATUE, "END_Main", Goal::Use(FALLING_STATUE), Done::Either(&Done::Destroyed(FALLING_STATUE), &Done::Flag(NAUTILOID_LEFT)))
    },
    // (Nothing to do once the statue lies: given up as it fell, it left this one to be done, which no fight pursues, and the party stood its
    // ground among the mind flayers with the way up open before it, 2026-12-22.)
    Objective {
        optional: true,
        needs: Some(&Done::GivenUp(TOPPLE_STATUE)),
        in_combat: Some(HALL_FIGHT),
        ..plain(
            "break the High Hall's blocking door",
            "END_Main",
            Goal::Attack(BLOCKING_DOOR),
            Done::Either(&Done::Either(&Done::Destroyed(BLOCKING_DOOR), &Done::Destroyed(FALLING_STATUE)), &Done::Flag(NAUTILOID_LEFT)),
        )
    },
    Objective { in_combat: Some(HALL_FIGHT), ..plain("fight through to the High Hall", "END_Main", Goal::Reach(NAUTILOID_ROOM, 4.0), Done::Flag(NAUTILOID_LEFT)) },
    Objective { rested: true, ..plain("climb the brain stem", "END_Main", Goal::Use(BRAIN_STEM), Done::Flag(ATOP)) },
    // Act3c_END_BrainBattle.txt: atop the brain the mind flayer dominates the crown (its own spell, cast in the
    // fight); then the whole party goes through the portal into the brain's mind and destroys it before its fifth
    // turn ends.
    Objective {
        // (The safe answers name Gale and the orb too. "We stay together, right to the end." is not one of them: it is said to a Gale
        // who goes up alone.)
        prefer: &["let's proceed", "isn't necessary", "end this together", "live to tell", "carry on and end this"],
        avoid: &["farewell", "goodbye", "unleash", "if this is truly", "alone", "only way", "sacrifice will save", "only guarantee", "detonate", "right to the end"],
        undo: &[GALE_GOES_ALONE],
        casts: &[DOMINATION],
        // (Orpheus, a mind flayer now, channels the compulsion, and it holds only until his next turn: he is kept alive and warded on his way to the
        // crown, the party at his side (bg3.wiki, The Netherbrain/Combat: a sanctuary, though an arcanist's stun still breaks the channel). The Emperor, who
        // held it in the campaigns before, went for it alone across the tentacles and was down in his first turn, 2026-12-17; refused, he stands with the brain.)
        guard: &[ORPHEUS],
        wards: &["Target_Sanctuary", "Target_WardingBond"],
        // (The fight atop the brain is won at the crown, not by killing all: a nautiloid lands fresh mind flayers from the fourth turn
        // on (bg3.wiki, Confront the Elder Brain). The whole party makes for the crown with him from the first turn, round the
        // brain's back by its ridges, and fights about it: twice it stood and fought by the stem, the red dragon and the thralls, and
        // fell there, 2026-12-17.)
        in_combat: Some(BRAIN_FIGHT),
        ..plain("dominate the crown atop the brain", "END_Main", Goal::Reach(CROWN, 15.0), Done::Either(&Done::Flag(MIND_OPEN), &DESTROYED))
    },
    // (Each of the party goes through on its own turn, the fight about it left: the battle outside ends once all are in. Done once
    // all who stand are in, not the host alone: the brain breaks a chain at each of its turns and the game is lost at the fifth
    // (Act3c_END_BrainBattle.txt, PROC_END_BrainBattle_CheckMindGameOver), and the brain was left at forty hit points of three
    // hundred while Shadowheart and Gale fought on outside, taken for in, 2026-12-17. Who is in strikes at the brain.)
    Objective {
        in_combat: Some(BRAIN_FIGHT),
        focus: &[MIND_BRAIN],
        ..plain("go into the brain's mind", "END_Main", Goal::Use(MIND_PORTAL), Done::Either(&Done::AllNear(MIND_BRAIN, 40.0), &DESTROYED))
    },
    Objective {
        prefer: &["destroy all tadpoles", "just kill the brain", "command it to die"],
        avoid: &["control", "dominate", "rule", "mine", "enslave", "absolute", "i believe in us"],
        undo: &[BRAIN_RULED],
        focus: &[MIND_BRAIN],
        ..plain("destroy the brain", "END_Main", Goal::Attack(MIND_BRAIN), DESTROYED)
    },
    // Act3c_END_GameFinale.txt: the docks play of themselves, one talk after another (Orpheus, Lae'zel, Gale, Karlach, the revelry),
    // up to the party six months after. The companions in camp stand there too, as the script has it. This is what they are watched for by:
    // who is lost there is lost for good. (Once the brain is no more: held before all else in the land, it had the party stand on the pool's
    // shore for the Emperor, a kilometre off, 2026-12-17.)
    Objective {
        needs: Some(&DESTROYED),
        held: true,
        sleepless: true,
        prefer: &["thank you", "celebration"],
        avoid: &["part ways", "goodbye"],
        undo: DOCKS_ASTRAY,
        ..plain("see the docks through", "END_Main", Goal::Talk(ORPHEUS), Done::LeftLevel("END_Main"))
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatever_costs_one_of_the_company_is_taken_back() {
        let undo = |name: &str| MAIN_LINE.iter().find(|o| o.name == name).expect("the objective").undo;
        assert!(undo("hear out Orpheus, who will turn himself").contains(&"END_General_State_PlayerIsMindFlayer_d138f537-2268-49a6-8dc4-256bd9cf5633"));
        assert_eq!(undo("leave the astral prism"), STONES_ASTRAY, "the way out opens as the bad turn is written down");
        assert!(undo("dominate the crown atop the brain").contains(&GALE_GOES_ALONE));
        assert!(undo("destroy the brain").contains(&BRAIN_RULED));
        assert_eq!(undo("see the docks through"), DOCKS_ASTRAY);
    }

    #[test]
    fn the_docks_are_under_way_until_the_party_six_months_after() {
        let at = |name: &str| MAIN_LINE.iter().position(|o| o.name == name).expect("the objective");
        assert_eq!(at("destroy the brain") + 1, at("see the docks through"));
        assert_eq!(at("see the docks through") + 1, at("look in on the party"));
        assert!(LINE.iter().all(|o| o.level == "END_Main"));
        assert!(MAIN_LINE[at("see the docks through")].held, "nothing comes before they are over");
        assert_eq!(MAIN_LINE[at("see the docks through")].needs, Some(&DESTROYED), "nor do they come before the brain's end");
    }
}
