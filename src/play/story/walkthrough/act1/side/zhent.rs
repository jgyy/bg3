//! The first act's side quests of the Zhentarim's shipment, the doubting artist and the dowry ring (Act1_PLA_*.txt): the dowry chest in
//! the barn's hay at Waukeen's Rest, the barn's hatch down to the Zhentarim, the hideout's wardrobe and stairs, Zarys's reward for the
//! shipment, Brem and the artist he holds, and Brem's special stock.
//!
//! The way is the peaceful one: the Zhentarim let the party in only where the pass-phrase was said at the barn's hatch (a guide's
//! "Little serpent, long shadow", told by Rugan once the gnolls' prisoners are freed), and are friendly while nothing of theirs is
//! touched. None of these objectives opens or unlocks the shipment's chest, threatens Rugan or Zarys, takes the Iron Flask, or pays
//! for the artist (a price of 600 to 1,000 gold: the walkthrough spends no gold on him). Every one is optional and given up within
//! five minutes where it comes to nothing.
//!
//! The talks that complete the quests of the neighbourhood come first in the line: Rugan in the gnolls' cave (the pass-phrase), Benryn of the burned inn (his
//! wife's body, the dowry ring handed him) and, in the hideout, the artist Oskar (spoken to, freed by Brem's persuasion, sent off to Baldur's Gate).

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
/// The ladder up out of the hideout's cave, about (262, -297), to the room of the wardrobe (`Act1_PLA_HuntCoward.txt:785`; `probes/objects/WLD_Main_A.txt:2920`).
const HIDEOUT_LADDER: &str = "S_PLA_ZhentDungeon_LadderUp_46b911d0-321f-431e-9936-33c793943b78";
/// The hideout's waypoint, about (256, -295) (`probes/goals/_Gustav_Waypoints_Act1.txt:12`; `probes/objects/WLD_Main_A.txt:8513`).
const HIDEOUT_WAYPOINT: &str = "S_PLA_WaypointShrine_ZhentDungeon_d1337745-a031-4b7c-b612-5a0814b51f60";
/// How far from that waypoint the whole of the Zhentarim's area lies, the hideout and the cellar and tunnel to the barn (its box is
/// 200 metres wide; no other place of the wilds is within a kilometre of it).
const HIDEOUT_AREA: f64 = 160.0;
/// How far from it the hideout's own cave reaches (the cellar's wardrobe is 131 metres off, the hideout's trader 60).
const HIDEOUT_CAVE: f64 = 100.0;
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
/// Set once every Zhentarim of the hideout is dead.
const ALL_DEAD: &str = "PLA_ZhentDungeon_State_AllPermaDefeated_4dcee939-9346-ebb7-d328-1342e3e1d326";
/// The step that sees the artist off.
pub(crate) const ARTIST_OFF: &str = "send the freed artist off to Baldur's Gate";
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
/// The hideout has been come to and its captain heard: the map brings the party back to what is left there. (By the map to the teahouse with Zarys and the artist
/// seen to, the party walked 578 metres to the barn, down its hatch and off again by the map, 2026-12-27.)
const HIDEOUT_DONE_WITH: Done = Done::Both(&Done::Waypoint("Zhentarim Hideout"), &SHIPMENT_REWARDED);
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
/// What the talks with the Zhentarim never say: a threat, or the pay of the purchase.
const ZHENT_NEVER: &[&str] = &["attack", "kill", "threaten", "buy him", "pay him", "buy your prisoner"];

/// Oskar Fevras, the artist the Zhentarim keep in the hideout's cage, about (295, -250) (`Act1_PLA_HuntCoward.txt:186-189`, dialog
/// `PLA_ZhentDungeon_DoubtingArtist`). Named by the story's own scripts both `S_PLA_` and `S_GLO_`: by the one id.
const OSKAR: &str = "S_GLO_DoubtingArtist_3ae152be-8ff6-420c-81a0-68d6a55cd5bd";
/// The journal's quest of the artist ("Free the Artist"), by the id of the story's scripts.
const ARTIST_QUEST: &str = "GLO_DoubtingArtist";
/// The artist has been spoken to in his cage (`ZhentDungeon_MeetArtist`: what Brem's "let him go" asks of the party, `PLA_ZhentDungeon_Zhent03`).
const ARTIST_MET: Done = Done::Either(&Done::Step(ARTIST_QUEST, "ZhentDungeon_MeetArtist"), &ARTIST_FREE);
/// What is said to Oskar and Brem about him (dialogs `PLA_ZhentDungeon_Zhent03` and `PLA_ZhentDungeon_DoubtingArtist`): "He's not a pet, he's a prisoner", then
/// the Persuasion (DC 20) "someone will be looking for him" or the Intimidation "skip threats" (both set `FreedByPersuade`, the guards let him go); no gold is
/// paid ("Pay him.", "I can spare a little."), and he is never called a slave ("My slaves do not speak until they are spoken to": he flees).
pub(crate) const ARTIST_FREEING: (&[&str], &[&str]) = (
    &["not a pet", "someone will be looking for him", "skip threats", "pet artist", "nothing to give", "until baldur's gate"],
    &["slaves do not speak", "spare a little", "pay him", "buy your prisoner", "worth my while", "tragically", "priceless", "attack", "kill"],
);
/// The talk with the shipment's guard Rugan in the gnoll cave (dialog `PLA_ZhentShipment_Agent_001`): his thanks, where he is bound and the pass-phrase he tells
/// ("little serpent, long shadow", `RuganToldPassword`); never the questions about his cargo that end with a threat or a payment.
pub(crate) const RUGAN_TALK: (&[&str], &[&str]) = (
    &["grim sight", "where are you heading", "where's that", "i'll deal with the gnolls", "hold the line"],
    &["what's in the chest", "you're zhentarim", "pay up", "coin", "cargo", "roar", "stop asking", "you're on your own", "leave you behind", "get in the way", "fight for free", "head on"],
);
/// Rugan, the Zhentarim's guard of the shipment, who with Olly was held by the gnolls: at (38, 41, 623) in the cave (`Act1_PLA_ZhentShipment.txt:5, 36`).
const RUGAN: &str = "S_PLA_ZhentShipment_Agent_001_fd9b4edd-7828-4e22-85a9-ead2ba9d29e4";
/// The shipment's chest in the gnolls' cave, locked and sealed. Rugan's to bring back to Zarys while he lives; with him and his mate dead nobody asks for it, and the quest ends with its lid open
/// ("ChestOpened", `Act1_PLA_ZhentShipment_Journal.txt:421-440`). The iron flask in it is taken along and never opened.
const SHIPMENT_CHEST: &str = "S_PLA_ZhentShipment_Chest_fc3f4359-ec62-4cbf-8756-ecb9780c34e8";
/// Set once the shipment's guards in the cave are dead.
const GUARDS_DEAD: &str = "PLA_ZhentShipment_State_SurvivorsAreDead_bb54af09-b0c2-46c2-84e8-642280ccec6a";
/// The step that opens it.
pub(crate) const OPENS_SHIPMENT: &str = "open the dead Zhentarim's shipment in the gnolls' cave";
/// The gnolls' chief, a flind of the fifth level with five gnolls and two hyenas about it, at (34, 45, 597).
const FLIND: &str = "S_PLA_ConflictedFlind_Boss_34464430-fed8-4f50-86d5-bd35846920a0";
/// What the flind is told with the parasite's voice: to fall on her own pack; never of the meat in the cave, who are the guards the fight is fought for. (Sent through the flames to them, her
/// pack with her, she had Rugan dead in the first rounds, four fights in a row, 2026-12-25. Left outside with the party between, the fire keeps them off him.)
const FLIND_TOLD: (&[&str], &[&str]) = (
    &["devour the other gnolls", "feast on the other gnolls", "search her mind", "withdraw from her mind", "commanding her to leave"],
    &["attention to the cave", "meat in the cave", "obey the voice", "brave the flames"],
);
/// Set once the gnolls' chief, the conflicted flind, is gone from the cave (`Act1_PLA_ConflictedFlind.txt`): Rugan then talks of what he was bound for.
const FLIND_GONE: &str = "PLA_ConflictedFlind_State_Gone_4152beef-e7d1-e10f-7b06-62584d3571f2";
/// Set once Rugan has talked after the gnolls were killed (`PLA_ZhentShipment_Agent_001`, greeting `dcfae512`).
const RUGAN_TALKED: &str = "PLA_ZhentShipment_State_TalkedAfterKilledGnolls_8c60be2a-fb0a-ec52-ca14-883cab378dc0";
/// The quest of the half-elf pinned in the burning inn ("Rescue the Trapped Man"), by the id of the story's scripts.
const HALF_ELF: &str = "PLA_StuckHalfElf";
/// Benryn's wife Miri, dead in one of Waukeen's Rest's burned houses (`Act1_PLA_TavernInvestigation_Surroundings.txt:705-760`): searching her body sets the
/// journal's "FoundWife", and tells the party where she lay.
const WIFE: &str = "S_PLA_Tavern_DeadCiv1_1ed658d0-e88a-4b7b-ab9e-1e520ae7d0c7";
/// Set once Benryn has stood by his wife's body (`PLA_TavernInvestigation_State_HalfElfFoundWife`, the journal's "ReachedWife").
const REACHED_WIFE: &str = "PLA_TavernInvestigation_State_HalfElfFoundWife_6cd9377b-e300-4396-94d0-c537fd193a48";
/// The name of the search of Miri's body (an objective that comes to its end by being given up once the body was opened).
const SEARCH_WIFE: &str = "search the body of Benryn's wife in Waukeen's Rest";
/// What Benryn is told (dialog `PLA_StuckHalfElf_Freed`): the party will look for his wife, her body was found, and the dowry is handed over with the kind words
/// ("I found the dowry. Here."); never "I'm keeping it", nor the harsh ones.
pub(crate) const BENRYN_TALK: (&[&str], &[&str]) = (
    &["who are you looking for", "can you tell me what she looks like", "i can look for her", "found her body", "found the dowry", "found this chest"],
    &["almost certainly dead", "save your breath", "keeping it", "don't have it"],
);

/// Benryn is dead: his talks are done with, as there is nobody to talk to (the party stood 4 m from his body, walking up to it and back, "ask the freed Benryn whom he
/// looks for", for minutes, 2026-12-20: he had died before the save the party went back to, with the flag of his freeing set).
const BENRYN_DEAD: Done = Done::Dead(BENRYN);

/// Its objectives, in order.
pub(crate) const LINE: &[Objective] = &[
    // The gnolls' chief on the Risen Road, who holds the shipment's guards in a cave: struck down with the pack about them (a fight of the fifth level, and the way into this quest: the
    // hunts, which fought it in other campaigns, come last in one played for its quests, and it was left standing with the guards behind it, 2026-12-25). The guards fight at the party's side.
    Objective {
        optional: true,
        rested: true,
        prefer: FLIND_TOLD.0,
        avoid: FLIND_TOLD.1,
        guard: &[RUGAN],
        ..plain("strike down the gnolls' chief on the Risen Road", "WLD_Main_A", Goal::Attack(FLIND), Done::Either(&Done::Flag(FLIND_GONE), &Done::Dead(FLIND)))
    },
    // The shipment's guard (quest PLA_ZhentShipment, steps FoundCaravan, SavedAgents, GotPassword): once the gnolls' chief is gone from the cave on the Risen
    // Road, Rugan thanks the party and tells the pass-phrase of the Zhentarim's hideout (the flag RuganToldPassword). The questions about his cargo and the pay
    // are left out of the talk: they lead into a threat on his part or the party's.
    Objective {
        optional: true,
        prefer: RUGAN_TALK.0,
        avoid: RUGAN_TALK.1,
        needs: Some(&Done::Flag(FLIND_GONE)),
        ..plain(
            "hear the shipment's guard Rugan out in the gnolls' cave",
            "WLD_Main_A",
            Goal::Talk(RUGAN),
            Done::Either(&Done::Flag(RUGAN_TOLD), &Done::Either(&Done::Flag(RUGAN_TALKED), &PASSWORD_KNOWN)),
        )
    },
    // (The guards dead in the fight, their chest was walked away from, and the quest stayed open for good, 2026-12-30.)
    Objective {
        optional: true,
        needs: Some(&Done::Both(&Done::Flag(GUARDS_DEAD), &Done::Flag(FLIND_GONE))),
        ..plain(OPENS_SHIPMENT, "WLD_Main_A", Goal::Empty(SHIPMENT_CHEST), Done::Either(&Done::Opened(SHIPMENT_CHEST), &Done::Step(SHIPMENT_QUEST, "ChestOpened")))
    },
    // Benryn, freed from the beam in the inn (quest PLA_StuckHalfElf, "Rescue the Trapped Man"): he tells whom he looks for (the step LearnedWife), the party
    // searches the burned houses for her (the journal's FoundWife, from her body being opened), and tells him, so that he stands by her body (ReachedWife).
    // The dowry ring of the barn's hay is handed him after (a talk with the ring in the pack: the step ReturnedGold, Folk Hero's inspiration).
    Objective {
        optional: true,
        prefer: BENRYN_TALK.0,
        avoid: BENRYN_TALK.1,
        needs: Some(&Done::Flag(BENRYN_FREED)),
        ..plain("ask the freed Benryn whom he looks for", "WLD_Main_A", Goal::Talk(BENRYN), Done::Either(&BENRYN_DEAD, &Done::Either(&Done::Step(HALF_ELF, "LearnedWife"), &Done::Flag(REACHED_WIFE))))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Step(HALF_ELF, "LearnedWife")),
        ..plain(SEARCH_WIFE, "WLD_Main_A", Goal::Attack(WIFE), Done::Either(&Done::Step(HALF_ELF, "FoundWife"), &Done::Either(&Done::Flag(REACHED_WIFE), &Done::GivenUp(SEARCH_WIFE))))
    },
    Objective {
        optional: true,
        prefer: BENRYN_TALK.0,
        avoid: BENRYN_TALK.1,
        needs: Some(&Done::Step(HALF_ELF, "FoundWife")),
        ..plain(
            "tell Benryn that his wife lies dead in the burned houses",
            "WLD_Main_A",
            Goal::Talk(BENRYN),
            Done::Either(&BENRYN_DEAD, &Done::Either(&Done::Flag(REACHED_WIFE), &Done::Step(HALF_ELF, "ReachedWife"))),
        )
    },
    // The dowry (quest PLA_StuckHalfElf, steps KnowDowry and DowryGold): the haystack used, a Perception check against 15 of whoever uses it (one each, with advantage once the dowry is
    // known of) shows the chest (Act1_PLA_TavernInvestigation_Surroundings.txt:78, 784-790; GLO_Skillchecks.txt:528-538), and the ring is taken out of it and given to Benryn below. Each of
    // the party has one throw, the keenest eye first: a second use by the same hand asks nothing more (2026-12-19), and with the host's alone it was missed in four of the five runs.
    Objective {
        optional: true,
        ..plain(
            "look in the barn's hay for the dowry chest",
            "WLD_Main_A",
            Goal::TryEach(HAY_STACK),
            Done::Either(&Done::There(DOWRY_CHEST), &Done::Either(&Done::Held(DOWRY_RING), &Done::Flag(HAS_DOWRY))),
        )
    },
    Objective {
        optional: true,
        needs: Some(&Done::There(DOWRY_CHEST)),
        ..plain(
            "take the dowry ring out of the barn's chest",
            "WLD_Main_A",
            Goal::Take(DOWRY_RING),
            Done::Either(&Done::Held(DOWRY_RING), &Done::Either(&Done::Flag(HAS_DOWRY), &Done::Step(HALF_ELF, "ReturnedGold"))),
        )
    },
    Objective {
        optional: true,
        prefer: BENRYN_TALK.0,
        avoid: BENRYN_TALK.1,
        needs: Some(&Done::Both(&Done::Held(DOWRY_RING), &Done::Flag(REACHED_WIFE))),
        ..plain("give Benryn the dowry ring", "WLD_Main_A", Goal::Talk(BENRYN), Done::Either(&BENRYN_DEAD, &Done::Step(HALF_ELF, "ReturnedGold")))
    },
    // The Zhentarim's hideout (area PLA_ZhentHideout, "Zhentarim Basement", level 4): down the barn's hatch with the pass-phrase said.
    // (Salazon, who guards the cellar, asks for it, and leaves peacefully once it is said: Act1_PLA_HuntCoward.txt:1578-1590.)
    Objective {
        optional: true,
        passage: true,
        prefer: PASSWORD_ANSWERS,
        avoid: ZHENT_NEVER,
        needs: Some(&HATCH_WORTH),
        ..plain("go down the hatch in the barn at Waukeen's Rest", "WLD_Main_A", Goal::Use(BARN_HATCH), Done::Either(&Done::Near(HIDEOUT_WAYPOINT, HIDEOUT_AREA), &HIDEOUT_DONE_WITH))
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
    // The artist (quest GLO_DoubtingArtist, "Free the Artist"): Oskar is spoken to in his cage first (the step ZhentDungeon_MeetArtist, which Brem's "let him go"
    // asks of the party), then Brem is told he is no pet and that someone will look for him (Persuasion DC 20, or the Intimidation that is "skip threats": the
    // host's own roll, guided), which sets FreedByPersuade; no gold is paid. Oskar is sent off after, with "I've nothing to give" and his "Until Baldur's Gate, then!"
    // (the step ZhentDungeon_LeftForBG, for the portrait of Act 3). Given up after two talks where it comes to a price.
    Objective {
        optional: true,
        prefer: ARTIST_FREEING.0,
        avoid: ARTIST_FREEING.1,
        needs: Some(&Done::Both(&Done::Flag(SAID_PASSWORD), &Done::Unset(HIDEOUT_FALLEN))),
        ..plain("speak to the Zhentarim's caged artist", "WLD_Main_A", Goal::Talk(OSKAR), ARTIST_MET)
    },
    Objective {
        optional: true,
        guided: true,
        prefer: ARTIST_FREEING.0,
        avoid: ARTIST_FREEING.1,
        needs: Some(&Done::Both(&Done::Flag(SAID_PASSWORD), &Done::Unset(HIDEOUT_FALLEN))),
        ..plain("ask Brem about the Zhentarim's pet artist", "WLD_Main_A", Goal::Talk(BREM), ARTIST_FREE)
    },
    Objective {
        optional: true,
        prefer: ARTIST_FREEING.0,
        avoid: ARTIST_FREEING.1,
        // (With the hideout fought down as well: he stood in it for good, its Zhentarim dead and no flag of his freeing set, 2026-12-30.)
        needs: Some(&Done::Either(&ARTIST_FREE, &Done::Flag(ALL_DEAD))),
        ..plain(ARTIST_OFF, "WLD_Main_A", Goal::Talk(OSKAR), Done::Either(&Done::Step(ARTIST_QUEST, "ZhentDungeon_LeftForBG"), &Done::Dead(OSKAR)))
    },
    // Brem's special stock, once Zarys has opened it (the first round of the Zhentarim's trader came before it was).
    Objective {
        optional: true,
        needs: Some(&Done::Flag(SPECIAL_STOCK)),
        ..plain("buy the Zhentarim's special stock from Brem", "WLD_Main_A", Goal::Shop(shops::ZHENTARIM), Done::GivenUp("buy the Zhentarim's special stock from Brem"))
    },
    // Out of the cave, where the map takes nobody anywhere: its ladder leads up to the wardrobe's room, 131 m off, and from there the walks and the map go on by themselves (the room's own ladder
    // up to the barn is one of the ways they know). It was to bring the party 200 m off, which it never did: seven times down the stairs and up the ladder again, 2026-12-28.
    Objective {
        optional: true,
        passage: true,
        needs: Some(&Done::Near(HIDEOUT_WAYPOINT, HIDEOUT_CAVE)),
        ..plain("climb the ladder out of the Zhentarim's hideout", "WLD_Main_A", Goal::Use(HIDEOUT_LADDER), Done::Far(HIDEOUT_WAYPOINT, HIDEOUT_CAVE))
    },
];
