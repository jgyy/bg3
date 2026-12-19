//! The first act's side quests of the Zhentarim's shipment, the doubting artist and the dowry ring (Act1_PLA_*.txt): the dowry chest in
//! the barn's hay at Waukeen's Rest, the barn's hatch down to the Zhentarim, the hideout's wardrobe and stairs, Zarys's reward for the
//! shipment, Brem and the artist he holds, and Brem's special stock.
//!
//! The way is the peaceful one: the Zhentarim let the party in only where the pass-phrase was said at the barn's hatch (a guide's
//! "Little serpent, long shadow", told by Rugan once the gnolls' prisoners are freed), and are friendly while nothing of theirs is
//! touched. None of these objectives opens or unlocks the shipment's chest, threatens Rugan or Zarys, takes the Iron Flask, or pays
//! for the artist (a price of 600 to 1,000 gold: the walkthrough spends no gold on him). Every one is optional and given up within
//! five minutes where it comes to nothing.

use super::super::*;

/// The haystack in the barn at Waukeen's Rest (about (-99, 619)): a Perception check (DC 15) of whoever passes shows the gilded chest of
/// Benryn's wife's dowry (`Act1_PLA_TavernInvestigation_Surroundings.txt:78, 784-790`; `probes/objects/WLD_Main_A.txt:4320`).
const HAY_STACK: &str = "S_PLA_StuckHalfElf_Dowry_HayStack_6852a1ef-7e0e-463c-832d-647561700528";
/// The chest in the hay: off the stage until the check is passed (`Act1_PLA_TavernInvestigation_Surroundings.txt:66`; objects line 8764).
const DOWRY_CHEST: &str = "S_PLA_StuckHalfElf_Dowry_Chest_d7368244-74f3-46f6-9198-d0dd81d72a78";
/// The dowry ring (`Act1_PLA_TavernInvestigation_Surroundings.txt:67-68`; `probes/objects/WLD_Main_A.txt:4290`).
const DOWRY_RING: &str = "S_PLA_StuckHalfElf_Dowry_67cbd092-e206-4eff-8863-74894d8ccadb";
/// Set once the dowry ring is in a pack (`Act1_PLA_TavernInvestigation_Surroundings.txt:67`).
const HAS_DOWRY: &str = "PLA_StuckHalfElf_State_HasDowry_464445ee-74e3-4838-98dc-435074439303";

/// The hatch in the barn at Waukeen's Rest, about (-114, 612), down to the Zhentarim's cellar: Salazon guards it and asks the pass-phrase
/// (`Act1_PLA_HuntCoward.txt:301`; `probes/objects/WLD_Main_A.txt:4603`; the bot's log of 2026-12-13 23:05 has it taken).
const BARN_HATCH: &str = "S_PLA_EscapingZhentarim_Hatch_6f4de170-be4f-4bbb-bb37-69f2a5ddd929";
/// The locked wardrobe in that cellar, which hides the way on: a use with either key in the pack, or a picked lock, slides it aside
/// (`Act1_PLA_HuntCoward.txt:790-860`; `probes/objects/WLD_Main_A.txt:1401`).
const WARDROBE: &str = "S_PLA_EscapingZhentarim_HiddenEntrance_216fae68-3bff-486c-b32d-5bbb378d1335";
/// The stairs behind the wardrobe to the hideout, about (383, -262): off the stage until the wardrobe has moved
/// (`Act1_PLA_HuntCoward.txt:16, 741-777`; `probes/objects/WLD_Main_A.txt:5681`).
const HIDEOUT_STAIRS: &str = "S_PLA_EscapingZhentarim_EntranceToCave_8a3d943f-fda7-4044-a40c-184e221d5ea6";
/// The ladder up out of the cellar to the barn's hatch, about (391, -290) (`Act1_PLA_HuntCoward.txt:785`; `probes/objects/WLD_Main_A.txt:2920`).
const CELLAR_LADDER: &str = "S_PLA_ZhentDungeon_LadderUp_46b911d0-321f-431e-9936-33c793943b78";
/// The hideout's waypoint, about (256, -295) (`probes/goals/_Gustav_Waypoints_Act1.txt:12`; `probes/objects/WLD_Main_A.txt:8513`).
const HIDEOUT_WAYPOINT: &str = "S_PLA_WaypointShrine_ZhentDungeon_d1337745-a031-4b7c-b612-5a0814b51f60";
/// How far from that waypoint the whole of the Zhentarim's area lies, the hideout and the cellar and tunnel to the barn (its box is
/// 200 metres wide; no other place of the wilds is within a kilometre of it).
const HIDEOUT_AREA: f64 = 160.0;
/// How far from it the hideout's own cave reaches (the cellar's wardrobe is 131 metres off, the hideout's trader 60).
const HIDEOUT_CAVE: f64 = 100.0;
/// How far from it the party is when it is out of the Zhentarim's area for good.
const HIDEOUT_FAR: f64 = 200.0;
/// Zarys, the hideout's captain, about (272, -278): the shipment's reward and the trust are his (`Act1_PLA_ZhentShipment_Journal.txt:653`).
const ZARYS: &str = "S_PLA_ZhentDungeon_Zhent02_8a064abd-3582-4a32-a9f8-748ad60f63ca";
/// Brem, the hideout's trader, about (295, -250), who holds the artist Oskar (`Act1_PLA_HuntCoward.txt:104, 172-173`).
const BREM: &str = "S_PLA_ZhentDungeon_Zhent03_8f63a70b-93e1-4841-8dea-b1f1542fd3c1";

/// Set once the pass-phrase was said at the barn: the Zhentarim let the party be (`Act1_PLA_HuntCoward.txt:1493, 2574`).
const SAID_PASSWORD: &str = "PLA_ZhentDungeon_State_SaidPassword_8ac97f58-902c-a3b1-d360-e6b5aaa9b54d";
/// Set once Rugan has told the pass-phrase (`Act1_PLA_ZhentShipment_Journal.txt:600`).
const RUGAN_TOLD: &str = "PLA_ZhentShipment_State_RuganToldPassword_bf2e9687-2a08-5c3b-c45f-0be1025a4b75";
/// Set once Zarys opened his trader's special stock to the party (`Act1_PLA_HuntCoward.txt:2586`).
const SPECIAL_STOCK: &str = "PLA_ZhentDungeon_State_AllowedSpecialTrade_1bba9a5b-8d05-4dc1-9df1-b6d3c3a382c6";
/// The journal's quest of the shipment, and the steps Zarys's talk ends with (`Act1_PLA_ZhentShipment_Journal.txt:642-728`): the shipment
/// returned, no cargo, only the cargo, or the hideout's fallback with or without the chest.
const SHIPMENT_QUEST: &str = "PLA_ZhentShipment";
/// The artist is free: no more a Zhent's, bought, or freed by persuasion (`Act1_PLA_HuntCoward.txt:191-193`).
const ARTIST_FREE: Done = Done::Either(
    &Done::Flag("PLA_DoubtingArtist_State_FreeNoMoreZhent_31e7355f-9904-47e4-af13-e790a3efcde8"),
    &Done::Either(&Done::Flag("PLA_DoubtingArtist_State_FreeBribe_4b48199b-dfa4-49f9-8612-79d197e7e3fb"), &Done::Flag("PLA_DoubtingArtist_Event_FreedByPersuade_6929a287-8e5a-2710-063b-a86b4803c267")),
);
/// Zarys has rewarded the party, by whichever of the shipment's endings (see [`SHIPMENT_QUEST`]).
const SHIPMENT_REWARDED: Done = Done::Either(
    &Done::Step(SHIPMENT_QUEST, "Rewarded_ZhentReturned"),
    &Done::Either(
        &Done::Step(SHIPMENT_QUEST, "Rewarded_NoCargo"),
        &Done::Either(
            &Done::Step(SHIPMENT_QUEST, "Rewarded_OnlyCargo"),
            &Done::Either(&Done::Step(SHIPMENT_QUEST, "HideoutFallback_HadChest"), &Done::Step(SHIPMENT_QUEST, "HideoutFallback_ChestLost")),
        ),
    ),
);
/// The pass-phrase is known: told by Rugan, or said at the hatch already.
const PASSWORD_KNOWN: Done = Done::Either(&Done::Flag(SAID_PASSWORD), &Done::Flag(RUGAN_TOLD));
/// Set once the guard at the barn's hatch let the party by (dialog `PLA_EscapingZhentarim`, `Act1_PLA_HuntCoward.txt:290`): the cellar's way on is open, the
/// hideout's trust ([`SAID_PASSWORD`]) is not given yet.
const PERMITTED: &str = "PLA_EscapingZhentarim_State_Permitted_4af170a8-0c07-bc6e-ef28-3fa3a9eedef2";
/// Set once the Zhentarim have fallen back (the hideout fought down or left, `Act1_PLA_HuntCoward.txt:1309-1336`): nothing is to be had there by words any more.
const HIDEOUT_FALLEN: &str = "PLA_ZhentDungeon_State_FallBack_7a94f079-2bc8-495e-99f2-5b04b03a7d1d";
/// The way down is worth taking: the pass-phrase is known and the hideout stands. (Else the party went to the barn and down the hatch and up again, each
/// of the objectives behind it needing the trust only the hideout's own welcome gives, 2026-12-19: "characters still going back and forth the door".)
const HATCH_WORTH: Done = Done::Both(&PASSWORD_KNOWN, &Done::Unset(HIDEOUT_FALLEN));
/// The way on past the cellar's wardrobe is worth taking: the guard let the party by and the hideout stands.
const CELLAR_WORTH: Done = Done::Both(&Done::Flag(PERMITTED), &Done::Unset(HIDEOUT_FALLEN));
/// What Zarys is told when the party comes in (dialog `PLA_ZhentDungeon_Zhent02_Stage1`; `SaidPassword` is set by "Come down, then", "Any friend of Rugan's", the
/// Persuasion "just want to trade" and the like): the friend of the family, the saviour of Rugan, the trader; never the shadows, the threat, the dead.
const ZARYS_HEARD: (&[&str], &[&str]) = (
    &[
        "fear not, you can trust me",
        "i don't want trouble",
        "just want to trade",
        "i truly don't want to fight",
        "i saved rugan",
        "i saved them on the road",
        "i know what became of rugan",
        "here to help you find",
        "your colleague gave me a pass-phrase",
        "read her mind",
    ],
    &["slip back into the shadows", "i'm coming in", "stand down", "let me in", "try and i will", "they're dead", "face of your killer", "attack", "kill", "threaten", "buy him"],
);
/// The pass-phrase is said at the barn's hatch (the guides: "Little serpent, long shadow"; unverified as the option's wording).
const PASSWORD_ANSWERS: &[&str] = &["little serpent"];
/// The talk with Brem about the artist (bg3.wiki, Free the Artist; unverified wording): the "pet artist", the protection he sells, and the
/// persuasion that the artist will be looked for. Never the purchase: it costs 600 to 1,000 gold.
const ARTIST_ANSWERS: &[&str] = &["pet artist", "protection", "someone will be looking for him"];
/// What the talks with the Zhentarim never say: a threat, or the pay of the purchase.
const ZHENT_NEVER: &[&str] = &["attack", "kill", "threaten", "buy him"];

/// Its objectives, in order.
pub(crate) const LINE: &[Objective] = &[
    // The dowry (quest PLA_StuckHalfElf, steps KnowDowry and DowryGold): the haystack used, a Perception check against 15 of whoever uses
    // it (one each, with advantage once the dowry is known of) shows the chest (Act1_PLA_TavernInvestigation_Surroundings.txt:78, 784-790;
    // GLO_Skillchecks.txt:528-538, a check of the item's use, `UseStarted`), and the ring is taken out of it. Handing it to Benryn is a
    // use of an item on a person (his event GiveDowry, line 68): no goal does that yet, so the ring stays in the pack till one does.
    // (Used, not walked up to: stood beside for 15 s, nothing came of it and it was given up, 2026-12-18. Used once: a use after the check is rolled
    // asks nothing more (no die came of the other three, 2026-12-19), and four of them stood the party in the barn for 16 s.)
    Objective {
        optional: true,
        ..plain(
            "look in the barn's hay for the dowry chest",
            "WLD_Main_A",
            Goal::UseOnce(HAY_STACK),
            Done::Either(&Done::There(DOWRY_CHEST), &Done::Either(&Done::Held(DOWRY_RING), &Done::Flag(HAS_DOWRY))),
        )
    },
    Objective {
        optional: true,
        needs: Some(&Done::There(DOWRY_CHEST)),
        ..plain("take the dowry ring out of the barn's chest", "WLD_Main_A", Goal::Take(DOWRY_RING), Done::Either(&Done::Held(DOWRY_RING), &Done::Flag(HAS_DOWRY)))
    },
    // The Zhentarim's hideout (area PLA_ZhentHideout, "Zhentarim Basement", level 4): down the barn's hatch with the pass-phrase said.
    // (Salazon, who guards the cellar, asks for it, and leaves peacefully once it is said: Act1_PLA_HuntCoward.txt:1578-1590.)
    Objective {
        optional: true,
        passage: true,
        prefer: PASSWORD_ANSWERS,
        avoid: ZHENT_NEVER,
        needs: Some(&HATCH_WORTH),
        ..plain("go down the hatch in the barn at Waukeen's Rest", "WLD_Main_A", Goal::Use(BARN_HATCH), Done::Near(HIDEOUT_WAYPOINT, HIDEOUT_AREA))
    },
    // (A key of the wardrobe in the pack, or a picked lock; the party's own at the cellar, none of the hideout's keys is taken.)
    Objective {
        optional: true,
        passage: true,
        needs: Some(&CELLAR_WORTH),
        ..plain("slide the Zhentarim's wardrobe aside", "WLD_Main_A", Goal::Use(WARDROBE), Done::Either(&Done::There(HIDEOUT_STAIRS), &Done::Near(HIDEOUT_WAYPOINT, HIDEOUT_CAVE)))
    },
    Objective {
        optional: true,
        passage: true,
        guided: true,
        prefer: ZARYS_HEARD.0,
        avoid: ZARYS_HEARD.1,
        needs: Some(&CELLAR_WORTH),
        ..plain("go down the stairs behind the wardrobe to the Zhentarim's hideout", "WLD_Main_A", Goal::Use(HIDEOUT_STAIRS), Done::Near(HIDEOUT_WAYPOINT, HIDEOUT_CAVE))
    },
    // The shipment (quest PLA_ZhentShipment): Zarys's talk rewards the party on its end, by whichever ending the story has (the journal steps
    // Rewarded_*; Act1_PLA_ZhentShipment_Journal.txt:637-728). The chest is never opened, nor Rugan forced.
    Objective {
        optional: true,
        prefer: ZARYS_HEARD.0,
        avoid: ZARYS_HEARD.1,
        needs: Some(&Done::Both(&Done::Near(HIDEOUT_WAYPOINT, HIDEOUT_CAVE), &Done::Unset(HIDEOUT_FALLEN))),
        ..plain("report to Zarys in the Zhentarim's hideout", "WLD_Main_A", Goal::Talk(ZARYS), SHIPMENT_REWARDED)
    },
    // The artist (quest GLO_DoubtingArtist): the talk with Brem about him; given up after two talks where it comes to a price.
    Objective {
        optional: true,
        prefer: ARTIST_ANSWERS,
        avoid: ZHENT_NEVER,
        needs: Some(&Done::Both(&Done::Flag(SAID_PASSWORD), &Done::Unset(HIDEOUT_FALLEN))),
        ..plain("ask Brem about the Zhentarim's pet artist", "WLD_Main_A", Goal::Talk(BREM), ARTIST_FREE)
    },
    // Brem's special stock, once Zarys has opened it (the first round of the Zhentarim's trader came before it was).
    Objective {
        optional: true,
        needs: Some(&Done::Flag(SPECIAL_STOCK)),
        ..plain("buy the Zhentarim's special stock from Brem", "WLD_Main_A", Goal::Shop(shops::ZHENTARIM), Done::GivenUp("buy the Zhentarim's special stock from Brem"))
    },
    // Back up the tunnel to the barn: the ladder at the cellar's end (the walks to it go through the wardrobe's way and the stairs).
    Objective {
        optional: true,
        passage: true,
        needs: Some(&Done::Near(HIDEOUT_WAYPOINT, HIDEOUT_AREA)),
        ..plain("climb out of the Zhentarim's cellar to the barn", "WLD_Main_A", Goal::Use(CELLAR_LADDER), Done::Far(HIDEOUT_WAYPOINT, HIDEOUT_FAR))
    },
];
