//! The quests of the Lower City no campaign had ended (the audit of all journals, 2026-12-27), each a few steps by what the party does there anyway: the broadsheet's hit piece on the party
//! ("Stop the Presses", Act3b_LOW_BaldursMouthGazette.txt), the head banker's gold ("Rescue the Stolen Gold", Act3b_LOW_CountingHouse.txt), and Omeluum's thanks after the Iron Throne
//! ("Save Omeluum", Act3b_LOW_TheLodge.txt).

use super::super::*;

/// A block of type with a piece that praises the party, on a shelf by the great press, and the other beside it.
const PRAISE: [&str; 2] = ["S_LOW_BaldursMouth_ArticleBlock_Positive03_2923d6c9-5640-49f1-a645-988dadfda21d", "S_LOW_BaldursMouth_ArticleBlock_Positive01_1af44269-8d9b-4bd6-bdab-a9b3ca6a61f9"];
/// What takes the block, in the press.
const PRESS_BED: &str = "S_LOW_BaldursMouth_BlockMaker_000_c691983c-82f2-4eb2-a0a6-cf33f8a84406";
/// Tomorrow's headline is the party's own choice.
const PAPER_CHANGED: Done = Done::Flag("LOW_BaldursMouth_State_PlayerChangedPaper_a8bf8c49-52a9-458b-9cde-bbc6f8f4514a");
/// The press runs at full tilt: nothing is loaded into it any more.
const JAMMED: Done = Done::Flag("LOW_BaldursMouth_State_PrinterJammed_f1e28436-528e-4607-ac58-acbb73065b4e");
/// The gremlin in the press has cleared it for another piece.
const GREMLIN_HELPS: Done = Done::Step("LOW_StopTheGazette", "BefriendedPrinter");
/// The headline is settled, one way or the other.
const SET: Done = Done::Either(&PAPER_CHANGED, &JAMMED);

/// The headline changed, after the gremlin of the press was met.
pub(crate) const HEADLINE: &[Objective] = &[
    Objective {
        optional: true,
        needs: Some(&GREMLIN_HELPS),
        ..plain("take the piece that praises the party off the press's shelf", "CTY_Main_A", Goal::Take(PRAISE[0]), Done::Either(&Done::Held(PRAISE[0]), &SET))
    },
    Objective { optional: true, needs: Some(&Done::Held(PRAISE[0])), ..plain("load the press with the piece that praises the party", "CTY_Main_A", Goal::Socket(PRESS_BED, &PRAISE, 1), SET) },
];

/// Rakath Glitterbeard, the Counting House's head banker.
const RAKATH: &str = "S_LOW_CountingHouse_HeadBanker_f56697d0-7318-488c-852c-7c43ecdfde57";
/// The bag the Stone Lord's people carried the bank's gold off in.
const GOLD_BAG: &str = "S_LOW_CountingHouse_StolenGoldBag_d31cdfbd-daea-4188-b685-38b708143a8d";
/// He has his gold back.
const PAID_BACK: Done = Done::Flag("LOW_CountingHouse_State_ReturnedGoldToRakath_51f7eda8-3170-43d9-9ecf-eabea3a31f2d");
/// Nothing is to be brought him any more.
const BANKER_DONE: Done = Done::Either(&PAID_BACK, &Done::Dead(RAKATH));
/// The gold was found again (the bag picked up, or emptied).
const GOLD_FOUND: Done = Done::Step("LOW_RecoverRakathsGold", "RetrievedStolenGold");

/// The bank's gold: asked after, taken where it lies, and brought back.
pub(crate) const GOLD: &[Objective] = &[
    Objective {
        optional: true,
        prefer: &["help", "i'll find", "get your gold back", "what happened here", "stone lord"],
        avoid: &["attack", "kill", "tell nine-fingers", "strip you"],
        ..plain("hear the head banker out on his stolen gold", "CTY_Main_A", Goal::Talk(RAKATH), Done::Either(&Done::Step("LOW_RecoverRakathsGold", "TalkedToRakath"), &BANKER_DONE))
    },
    Objective {
        optional: true,
        // (Whoever led the Zhentarim that day carried it off, and has fallen with it.)
        needs: Some(&Done::Either(&Done::Step("LOW_RecoverRakathsGold", "ZhentLeaderPermaDefeated_Roah"), &Done::Step("LOW_RecoverRakathsGold", "ZhentLeaderPermaDefeated_Friol"))),
        ..plain("take the bank's stolen gold", "CTY_Main_A", Goal::Take(GOLD_BAG), Done::Either(&GOLD_FOUND, &BANKER_DONE))
    },
    Objective {
        optional: true,
        guided: true,
        needs: Some(&GOLD_FOUND),
        prefer: &["here's the coin", "you can be the one who helped", "manycoins bank"],
        avoid: &["attack", "crack it open", "keep it", "i don't have your coin", "tell nine-fingers"],
        ..plain("bring the head banker his gold", "CTY_Main_A", Goal::Talk(RAKATH), BANKER_DONE)
    },
];

/// How far from Withers, who never leaves it, one is no more in camp, in metres.
pub(crate) const THE_CAMP: f64 = 250.0;
/// How near a companion left standing on the way home the party keeps, in metres.
const WALKS_ON: f64 = 8.0;
/// The errand is made on the way to Voss, who waits in the same sewers for the hammer; or once there is no hammer to bring him.
const VOSS_NEXT: Done = Done::Either(&Done::Held(super::super::allies::hope::HAMMER), &Done::GivenUp("break into the House of Hope"));
/// Whoever was sent home and never got there. (Karlach, sent off in the sewers as the party left them for the camp, stood there for hours: the game has nobody walk whom the party is far from, and
/// the way home ends out of the party's sight, 2026-12-30. Come within 25 m of for a moment and left again, she had not gone a step: the party keeps by her until she is home.)
pub(crate) const ASTRAY: &[Objective] = &[Objective {
    optional: true,
    stays: true,
    needs: Some(&Done::Both(&Done::Astray(KARLACH), &VOSS_NEXT)),
    ..plain("see Karlach off, who never got home", "CTY_Main_A", Goal::Reach(KARLACH, WALKS_ON), Done::Either(&Done::Home(KARLACH), &Done::Dead(KARLACH)))
}];

/// Omeluum, back at the Society of Brilliance's lodge.
const OMELUUM: &str = "S_GLO_SocietyOfBrilliance_MindFlayer_1f9937ef-9207-4db6-a833-e4083d571f53";
/// He is there, set as the Iron Throne is behind him.
const AT_THE_LODGE: Done = Done::Flag("LOW_TheLodge_State_OmeluumLeftForLodge_edd32708-619c-4528-9a3a-e695f67f6186");
/// His thanks, after the Iron Throne.
pub(crate) const THANKS: &[Objective] = &[Objective {
    optional: true,
    needs: Some(&AT_THE_LODGE),
    prefer: &["you tried to save me once", "why did you do it", "don't worry", "saving you was a lot of effort"],
    avoid: &["attack", "i killed", "i cannot abide", "could have been killed"],
    ..plain(
        "take Omeluum's thanks at the Society's lodge",
        "CTY_Main_A",
        Goal::Talk(OMELUUM),
        Done::Either(&Done::Flag("LOW_TheLodge_State_SaveOmeluumQuestCompleted_365dbc98-808e-4c11-90df-fdc92e30720f"), &Done::Dead(OMELUUM)),
    )
}];
