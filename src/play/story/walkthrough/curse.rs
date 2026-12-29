//! The shadow curse lifted, before the second act is left: without it Halsin leaves the company for good on the road to
//! Baldur's Gate (Act2_TWN_LiftingTheCurse_Finale.txt), and the chain is a long way of experience besides.
//!
//! The way in where Art Cullagh is dead (the debrief after Ketheric's fall kills him): his body is asked where Thaniel
//! is by Speak with Dead, Halsin is told and opens his portal at the lake's shore, the party holds it against three waves
//! of shadows, Halsin learns that Thaniel's other half is the shadow child Oliver, who is given his prize, told who he
//! is, and found again in Reithwin's square inside his night-dome: his family's shadows struck down (each breaks the
//! dome), he lets Thaniel have his strength back. Nothing here waits on the act's main line: the scripts take it up
//! after Ketheric's fall too (Act2_SCE_LiftingTheCurse_HalsinFollowUp.txt, Act2_CAMP_LiftingTheCurse.txt). Steps and
//! answers from the scripts and their dialogs (research of 2026-12-10).

use super::act2::side::{ARABELLA, PARENTS_TOLD};
use super::act2::sweep::TORCHES;
use super::{plain, Done, Goal, Objective, HALSIN};

/// Withers told Arabella where her road goes: she comes to the last battle.
const TOLD_TO_LEAVE: &str = "CAMP_ArabellaPowers_State_JergalToldToLeave_3d22614e-8762-8aec-4537-9d50abb97b23";
/// Art Cullagh's body, in Last Light.
const ART: &str = "S_HAV_AncientFist_MartCullagh_378938e2-2193-49a3-a06e-8e26cc128055";
/// Oliver, the shadow child.
const OLIVER: &str = "S_SCL_OliversDiary_OliverShadow_4f6e63a1-b143-46b1-ac0e-834494dfdc6a";
/// Where one stands for Halsin's return from his portal to start (one of the party, awake, inside it).
const TETHER: &str = "S_HAV_TetherLeaveBounds_7ae97f8d-1809-4236-b8b2-d64ef1142f3c";
/// Halsin's portal: the shades go for it, and Halsin falls with it (`battles-act2.md` #5): kept whole by the party, and
/// Halsin with it (he stands in the fight, and is lost for good if he is knocked out before the curse lifts:
/// `GLO_Journal.txt`, `DB_KnockedOut` sets his `PermaDefeated`).
const PORTAL: &str = "S_HAV_HalsinPortal_f2b5ad7f-013c-4c9e-a755-5fe9ff3287f6";
/// Oliver's night-dome (`battles-act2.md` #7): broken by his family's shadows falling, never by a blow.
const NIGHTDOME: &str = "S_SCL_OliverFight_Nightdome_d5ca84a9-98a4-47e4-ab5f-ee8b245c48d5";
/// The ground in Reithwin's square that starts the fight at Oliver's night-dome as the party walks into it.
const SPOTTING_AREA: &str = "S_SCL_OliverFight_SpottingArea_3c99c39d-c4a4-4e40-ab18-42e0918f8da6";
/// Halsin is dead: the save before is loaded (losing the portal kills him).
const HALSIN_DEAD: &str = "GLO_Halsin_State_PermaDefeated_86bc3df1-08b4-fbc4-b542-6241bcd03df1";

/// The end: the breath of the land restored, and Halsin kept.
const LIFTED: Done = Done::Either(&Done::Flag("GLO_LiftingTheCurse_State_BreathHasBeenRestored_2113b54e-a140-4aa0-97ac-219fa7b7d038"), &Done::Dead(HALSIN));
/// Oliver's night-dome broken.
const DOME_BROKEN: Done = Done::Either(&Done::Flag("SCL_LiftingTheCurse_State_NightdomeDestroyed_ea76f9be-6d12-441d-8c63-de999d5b3e0c"), &LIFTED);
/// Oliver gone back to the town square.
const OLIVER_FLED: Done = Done::Either(&Done::Flag("SCL_LiftingTheCurse_State_OliverFledToTown_47018478-a3ef-42cc-8334-1516c6ed40f7"), &DOME_BROKEN);
/// Oliver given his prize for the hide and seek.
const LAID_TO_REST: Done = Done::Either(&Done::Flag("SCL_OliversDiary_State_LaidToRest_523e7f1c-2e13-428a-b9e9-fe63fa237075"), &OLIVER_FLED);
/// Halsin knows Oliver is Thaniel's other half (not told by Oliver's prize: his hide and seek is a matter of its own,
/// and it was won with this unknown, which left Oliver with nothing to say).
const KNOWS_OLIVER: Done = Done::Either(&Done::Flag("SCL_ShadowCurse_Knows_Oliver_Is_Thaniel_56af8bbd-eafe-3861-22a2-c253f16952e2"), &OLIVER_FLED);
/// Halsin came back through his portal.
const HALSIN_BACK: Done = Done::Either(
    &Done::Flag("GLO_LiftingtheCurse_State_ThanielReleased_a27f02bf-29cf-48b8-887c-547ae4108384"),
    &Done::Either(&Done::Flag("HAV_LiftingTheCurse_Event_HalsinClosesPortal_33aa334a-3127-4be1-ad94-518aa4f24ef4"), &KNOWS_OLIVER),
);
/// The portal held to its end.
const PORTAL_HELD: Done = Done::Either(&Done::Flag("HAV_LiftingTheCurse_State_ChannelingComplete_1afd47bc-e8d5-464d-823a-7dba82fcf5c3"), &HALSIN_BACK);
/// Halsin's portal opened.
const PORTAL_OPEN: Done = Done::Either(&Done::Flag("HAV_LiftingTheCurse_State_ReachedPortal_9deedd00-3ffc-4b91-98ff-56aa4873c850"), &PORTAL_HELD);
/// Halsin on his way to the lake, or there.
/// (Or he heard it from Art himself, woken by his lute with Halsin at his bedside, and has gone ahead: `Act2_SCL_Journal.txt`, `HalsinRitualReady`.)
const HALSIN_TOLD: Done = Done::Either(
    &Done::Either(
        &Done::Flag("GLO_LiftingTheCurse_Event_TravelToLakeside_e06813a1-899a-498e-bd18-d22bee7d30e6"),
        &Done::Flag("HAV_LiftingTheCurse_State_HalsinGoToLake_bc4cd1f7-5e60-40e1-a583-aa886fe5b682"),
    ),
    &Done::Either(&Done::Flag("HAV_LiftingTheCurse_State_HalsinAtLakeside_0bb942dc-420d-45f9-9594-83805760fd29"), &PORTAL_OPEN),
);
/// Art's body told where the breath of the land is.
const KNOWS_BREATH: Done = Done::Either(&Done::Flag("HAV_LiftingTheCurse_State_KnowsBreathLocation_cb21724a-b0ee-4aea-a866-2d5f6b55423c"), &HALSIN_TOLD);

/// One of the seven meenlocks in the lair behind the wall of the Last Light Inn's cellar (Act2_HAV_Misc.txt, `Meenlock`).
const MEENLOCK: &str = "S_HAV_Meenlock_01_e988cfda-0890-4488-9778-0d207050abf9";
/// All of them are dead.
const MEENLOCKS_DEAD: Done = Done::Flag("HAV_Misc_State_MeenlocksPermaDefeated_056f0eff-93f2-468a-94e6-fd8aacb54ce7");

/// The party is about the inn, whose cellar their lair opens off, or down in that cellar, which the level's data lays out 800 m away from it. (Named by the inn alone, the step was let go of the
/// moment the party had come down the cellar's stairs for it, 2026-12-29.)
const BY_THE_INN: Done = Done::Either(&Done::Near("S_Door_HavenCellarEntry_0ab0a1e5-9a71-4038-94f9-6ad3f990a534", 160.0), &Done::Near(MEENLOCK, 140.0));
/// One of the nine blights that lie in wait on the rise west of Oliver's house (Act2_SCL_Misc.txt, "Blight Combat 2"): at peace, for the game, until the party walks in among them.
const BLIGHT: &str = "S_SCL_BlightCombat2_Needle_01_9e6c42bf-4ef4-4f27-ab4a-6ba7c52fa97a";
/// All of them have fallen.
const BLIGHTS_FALLEN: Done = Done::Flag("SCL_CombatGroups_State_BlightCombat2_AllPermadefeated_85ebf0da-6918-44bb-853e-ecca27a33db7");

/// Answers that set Oliver's family on the party.
const OLIVER_AVOID: &[&str] = &["changed my mind", "i'm finished", "we're done", "lunge", "leave"];

/// The chain, in order.
pub(super) const LINE: &[Objective] = &[
    // (A corpse answers five questions ever, and the one of Thaniel is open only after the first in the same casting: these
    // two, and then the way out. It is worded by what the party knows: "I'm looking for Thaniel", or, where nobody told it
    // of him, "Thaniel? Who is that?": left unasked, the body was spoken to for nothing, 2026-12-15.)
    Objective {
        prefer: &["thaniel", "what happened to you", "leave."],
        wards: &["Target_SpeakWithDead"],
        guard: &[ART],
        ..plain("ask Art Cullagh's body where Thaniel is", "SCL_Main_A", Goal::Talk(ART), KNOWS_BREATH)
    },
    Objective {
        prefer: &["share what you learned"],
        avoid: &["you have to come", "do as you wish", "always your burden", "didn't turn out"],
        ..plain("tell Halsin what Art's body knew", "SCL_Main_A", Goal::Talk(HALSIN), HALSIN_TOLD)
    },
    // (At the lake's shore, rested and together: three waves of shadows come at the portal. Nobody uses it: whoever
    // steps through it kills Halsin.)
    Objective {
        prefer: &["let's do it", "you can count on me"],
        avoid: &["come with you", "need my help anymore", "already did my part"],
        rested: true,
        undo: &[HALSIN_DEAD],
        ..plain("open Halsin's portal at the shore", "SCL_Main_A", Goal::Talk(HALSIN), PORTAL_OPEN)
    },
    // (The waves are the fight's; the host keeps by the portal, inside the bounds where its end is seen, as are all within
    // thirty metres. Each wave after the first comes on the portal's own turn in the fight: where the game let the first
    // wave in without it (`EnterCombatFailed` for every shadow against it), that one fell in three rounds, no other came,
    // and the party stood there for good, 2026-12-15. The save from before the talk is loaded then, so none is made on the way.)
    Objective { undo: &[HALSIN_DEAD], guard: &[PORTAL, HALSIN], stalls: true, unsaved: true, ..plain("hold Halsin's portal against the shadows", "SCL_Main_A", Goal::Reach(TETHER, 2.0), PORTAL_HELD) },
    Objective { undo: &[HALSIN_DEAD], guard: &[PORTAL, HALSIN], stalls: true, unsaved: true, ..plain("see Halsin back through his portal", "SCL_Main_A", Goal::Reach(TETHER, 2.0), HALSIN_BACK) },
    Objective { prefer: &["tell me how i can help", "shadow child", "leave it to me"], ..plain("ask Halsin about Thaniel's other half", "SCL_Main_A", Goal::Talk(HALSIN), KNOWS_OLIVER) },
    // (A hundred metres from the shore, and left for the hunt over the land, which came back for them from Reithwin, 440 m; their lair and the cellar are the inn's last unseen ground too.)
    // (Only while the party is there: gone by, they wait for the land's last exploring.)
    Objective { optional: true, needs: Some(&BY_THE_INN), ..plain("strike down the meenlocks under the Last Light Inn", "SCL_Main_A", Goal::Attack(MEENLOCK), MEENLOCKS_DEAD) },
    // (Neither of the talks with Oliver before Halsin has told who he is: he has nothing to say to a party that does not know.)
    Objective { needs: Some(&KNOWS_OLIVER), avoid: OLIVER_AVOID, ..plain("let Oliver have his prize", "SCL_Main_A", Goal::Talk(OLIVER), LAID_TO_REST) },
    Objective {
        needs: Some(&KNOWS_OLIVER),
        prefer: &["i know who you really are", "you don't belong here"],
        avoid: OLIVER_AVOID,
        ..plain("tell Oliver who he really is", "SCL_Main_A", Goal::Talk(OLIVER), OLIVER_FLED)
    },
    // (Fifty metres from his door, and nobody's way anywhere else; from the inn's yard, 130 m off, it is worth the walk too: nine of them, a shambling mound of level 9 for one.)
    Objective { optional: true, needs: Some(&Done::Near(BLIGHT, 180.0)), ..plain("spring the blights' ambush by Oliver's house", "SCL_Main_A", Goal::Reach(BLIGHT, 3.0), BLIGHTS_FALLEN) },
    // (On the way from Oliver's house to the square.)
    TORCHES[0],
    TORCHES[1],
    TORCHES[2],
    TORCHES[3],
    TORCHES[4],
    // (Walked into: the fight at his night-dome begins. Oliver himself is never struck (`combat::plans`): his family's
    // shadows break the dome as they fall.)
    // (The dome and Oliver kept clear of every blast: the dome gives back what strikes it.)
    Objective { rested: true, guard: &[NIGHTDOME, OLIVER], ..plain("break Oliver's night-dome in Reithwin's square", "SCL_Main_A", Goal::Reach(SPOTTING_AREA, 2.0), DOME_BROKEN) },
    Objective {
        prefer: &["lend thaniel your strength", "nobody's to blame", "of course he will"],
        ..plain("let Oliver give Thaniel his strength back", "SCL_Main_A", Goal::Reach(OLIVER, 8.0), LIFTED)
    },
    // (Told of her parents, she is heard out once more, with Withers beside her, which the story sets up as the party next sleeps in the camp: his word to her is what has her come to the last
    // battle, and no run had ever heard it, 2026-12-28. Here, after nights enough, and before the land is left: with it the scene is gone.)
    Objective {
        optional: true,
        needs: Some(&Done::Flag(PARENTS_TOLD)),
        prefer: &["i'm glad to see you're getting along", "where will she go", "who could teach the girl", "you can trust withers", "i'm sorry. i wish"],
        avoid: &["fine with me", "outstayed", "not sending her out", "not going to make you go"],
        ..plain(
            "hear Withers out on where Arabella is to go",
            "SCL_Main_A",
            Goal::Talk(ARABELLA),
            Done::Either(&Done::Step("TWN_FindArabellasParents", "ArabellaTalkedJergal"), &Done::Either(&Done::Flag(TOLD_TO_LEAVE), &Done::Dead(ARABELLA))),
        )
    },
];
