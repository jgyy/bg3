//! The second act's side quests the story does not ask for, and what the cursed town, the Last Light Inn and the Ruined Battlefield hold of them
//! (the user, 2026-12-20: "go online search and code all of it out"; the audit of the scripts and the wiki is `probes/audit/quests_act2_gaps.md`):
//! Arabella's parents, Art Cullagh's lute and his waking, the Selûnite resistance's hidden cellar, the Sharran sanctuary under the square, Rolan
//! among the shadows, the Harper scouts on the road, the Masons' treasure map, Karlach's engine (the irons and Dammon at Last Light), and Zevlor in the
//! colony. All of it is optional, and all that lies in the town is walked while the pixie's ward holds.
//!
//! The town's errands are done in one pass, in the order the ground lies (the user's rule: no place gone to, left and gone to again): Arabella at the
//! graveyard gates, the House of Healing (its nurse's wares, Arabella's mother's body, Malus Thorm and the lute), the Masons' Guild, the sanctuary under the
//! square; then the Last Light Inn (Art, Halsin), then the battlefield (Rolan). They come before the journey back to the first act's lands for the level
//! of Moonrise's prison, as the quests give experience, and before the prison's jailbreak, which they have nothing to do with.

use super::super::quests::{DAMMON, HEART_NO, HEART_ONE, HEART_READY, HEART_TWO, HEART_YES, MENDED};
use super::*;

/// Arabella, the snake-druid child, saved in the first act, who waits at the graveyard gates of Reithwin.
pub(in crate::play::story::walkthrough) const ARABELLA: &str = "S_DEN_SnakeKid_02257c1c-bbec-4ae3-9bcb-31c75a0a982f";
/// Set once she stands in the town.
const ARABELLA_IN_TOWN: &str = "TWN_ArabellaPowers_State_MovedToTown_9f385b21-1522-42c8-aa00-64dad6a46237";
/// Set once she was sent to the camp.
const ARABELLA_AT_CAMP: &str = "TWN_ArabellaPowers_State_MovedToCamp_b5f880bc-272e-e8a3-8ca1-b3dca3bce191";
/// Set once she was left in the town (she dies there, and the save before is loaded).
const ARABELLA_LEFT: &str = "TWN_ArabellaPowers_State_StayedAtTown_58722b05-d7d2-5199-6ae1-937ae5b91b2b";
/// Set once her parents' bodies were found.
const PARENTS_FOUND: &str = "TWN_ArabellasPowers_State_ParentsFoundDead_e3077a60-12dd-fe83-bc56-f646091d4029";
/// Set once she was told of it, in the camp.
pub(in crate::play::story::walkthrough) const PARENTS_TOLD: &str = "TWN_ArabellasPowers_State_ToldParentsDead_cc1a3765-9334-cb88-602f-49ca052de39c";
/// Her mother, who lies on the corpse tender's bed in the House of Healing's reception (a body the first search of which tells her: both bodies set the same flag).
const ARABELLAS_MOTHER: &str = "S_DEN_ParentB_397467d4-1631-447b-a505-d44275dca78e";

/// Malus Thorm, the surgeon of the House of Healing (the lute is on him; his nurses may kill him in a talk, or the party does).
const MALUS: &str = "S_TWN_Hospital_Surgeon_e58b8b34-038b-4858-b817-c2a8096a9381";
/// Art Cullagh's lute.
const LUTE: &str = "S_HAV_AncientFist_ImportantItem_Surgeon_1329c22c-d23a-4d31-96b0-6b734074f1dc";
/// Art Cullagh, the Flaming Fist lost in the Shadowfell, in his bed at the Last Light Inn.
const ART: &str = "S_HAV_AncientFist_MartCullagh_378938e2-2193-49a3-a06e-8e26cc128055";
/// Art awake (the lute played to him).
/// The curse's breath is restored (Halsin's ritual is done): Art Cullagh needs no waking, his talk is "thank you, I need to rest" (`HAV_CursedFist.lsj`: the
/// lute's line is of a Art not yet helped; the talk went on twice and came to nothing, again and again at the Last Light Inn, 2026-12-20: "still looping").
const ART_WAKE_DONE: Done = Done::Either(&ART_AWAKE, &BREATH_RESTORED);
/// The curse's breath is restored (the ritual at the lake is done, Halsin's walk to it with it).
const BREATH_RESTORED: Done = Done::Flag("GLO_LiftingTheCurse_State_BreathHasBeenRestored_2113b54e-a140-4aa0-97ac-219fa7b7d038");
/// Halsin is at the lake, or the ritual that sends him there is over: the talk with Art that brings him has nothing left to bring (his talk is "I need to rest", whose one answer is
/// "Leave.": the party was walked into his room, talked to him twice and gave it up, once a second, for as long as it stood at Last Light, 2026-12-20: "not moving at all in isobel room").
/// (The flag that he is asked there is cleared once he is: he stood by the water, and the party asked Art six times more, 2026-12-23.)
const HALSIN_AT_THE_LAKE: Done = Done::Either(&Done::Either(&Done::Flag(HALSIN_TO_LAKE), &Done::Flag(HALSIN_BY_THE_WATER)), &BREATH_RESTORED);
/// Halsin has come to the lake.
const HALSIN_BY_THE_WATER: &str = "HAV_LiftingTheCurse_State_HalsinArrivedAtLake_78dc335f-ec52-4c22-8b3a-33705205c2a0";
/// Art Cullagh is awake.
const ART_AWAKE: Done = Done::Flag("SCL_AncientFist_State_HasWokenUpFist_45cddb53-edf5-4a9e-9943-898f55b29af3");
/// Halsin sent to Art's bed (told in the camp).
const HALSIN_AT_ART: &str = "GLO_LiftingTheCurse_Event_TravelToHaven_a946f0b8-badb-435d-915d-2e6a45845c7c";
/// Halsin asked to the lake by Art's own account of Thaniel.
const HALSIN_TO_LAKE: &str = "HAV_LiftingTheCurse_State_HalsinGoToLake_bc4cd1f7-5e60-40e1-a583-aa886fe5b682";

/// The heraldic stone of the Masons' Guild's outside wall (a lock to pick: the keyhole of the tower-shaped key Mattis sells).
const MASONS_STONE: &str = "S_TWN_MasonsGuild_OuterSlidingWallActivator_9b41b366-52ca-4812-8d23-18b407334b2f";
/// The outside wall.
const MASONS_WALL: &str = "S_TWN_MasonsGuild_OuterSlidingWall_d6a70398-f14f-4462-be77-06a4a02a3b38";
/// The button of the wall inside, and that wall.
const MASONS_INNER_BUTTON: &str = "S_TWN_MasonsGuild_InnerSlidingWallButton_9b3f0525-512d-47b7-b9a9-9da03886bf93";
/// The inner wall.
const MASONS_INNER_WALL: &str = "S_TWN_MasonsGuild_InnerSlidingWall_405982d4-e4b2-4181-a21a-eb748b32e1d2";
/// The masons' log, in the cellar behind it.
const MASONS_LOG: &str = "S_TWN_MasonGuild_Log_be5a1904-ec39-4821-950c-f051a701812b";
/// Set once the log was read.
const MASONS_FOUND: Done = Done::Flag("SCL_Inquisition_State_FoundMasonResistance_bb178587-5a4d-43cf-a60e-6f6b2d8cc558");

/// The three plaques of the square's Ketheric statue, which opened in the order of the wiki's "Sharran Sanctuary" (`DB_TWN_CentralSquare_Plaques_CorrectCombination`).
const SANCTUARY_PLAQUES: &[&str] = &[
    "S_TWN_CentralSquare_Plaque_002_8c40d13b-28c0-4f6d-967f-5ca73c3c3299",
    "S_TWN_CentralSquare_Plaque_003_2db9b358-da71-4987-ba21-4c519e08d3d5",
    "S_TWN_CentralSquare_Plaque_001_a937b027-e410-481f-8462-a1978da4ea27",
];
/// The door in the square is open: it slides down with the right plaques and is never "opened", but the way down behind it comes on stage with that; so do the statues honoured and the altar's
/// blessing, which come after it, tell the same (the plaques were used again and again, standing half a minute at each, 2026-12-20: "characters not moving"; and waited on for 12 s once pressed
/// right, 2026-12-25).
const SANCTUARY_OPEN: Done = Done::Either(&Done::There(SANCTUARY_TELEPORTER), &Done::Either(&Done::Flag(STATUES_HONOURED), &Done::Flag(SANCTUARY_BLESSED)));
/// The teleporter behind it, down to the sanctuary.
const SANCTUARY_TELEPORTER: &str = "S_TWN_CentralSquare_Teleporter_58941a2b-a0c0-4302-a8d0-10a2bf09648d";
/// The sanctuary's altar.
const SHAR_ALTAR: &str = "S_TWN_CentralSquare_SharAltar_d310f7a0-c2ad-4562-9386-49ebf2098e2a";
/// The statues' plaques below (each a roll: a failed one wakes the sanctuary's guardians).
const STATUE_PLAQUES: &[&str] = &[
    "S_TWN_CentralSquare_PlaqueOfWisdom_94b68198-6aab-4a50-a26d-335a44b89676",
    "S_TWN_CentralSquare_PlaqueOfCharisma_b5a49235-57ba-4800-a137-6a019cf17b7c",
    "S_TWN_CentralSquare_PlaqueOfIntelligence_28959850-788a-483d-9f4a-74785bba73c1",
];
/// Set once all three statues were honoured.
const STATUES_HONOURED: &str = "TWN_CentralSquare_State_AllStatuePlaquesActivated_649ffcc7-2627-4815-91e2-05aba69dcd53";
/// Set once the altar gave its blessing.
const SANCTUARY_BLESSED: &str = "TWN_CentralSquare_Event_GotBlessing_7eca37b0-d706-45e9-b1da-e0100a17f4eb";
/// A statue's trial was lost: its guardians came, and neither the other statues nor the altar have anything to say from then on. (Both steps were run through all the same, three quarters of a
/// minute with nobody answering, 2026-12-31.)
const TRIAL_LOST: Done = Done::Flag("TWN_CentralSquare_State_TrialFailed_f8921b13-f8c2-47cc-9a4c-88c91adf33b9");

/// Rolan, who runs off to the battlefield to fight the shadows alone once the party has seen him with the children.
const ROLAN: &str = "S_GLO_Prodigy_b6a3a9e9-b6eb-4c19-ab3f-4c431178fe1b";
/// Set while he is out there.
const ROLAN_OUT: &str = "HAV_ProdigyLament_State_InShadowlands_68d204cb-3017-455e-9d80-c02abbc9f477";
/// Where he fights.
const ROLAN_FIGHT: &str = "S_SCL_ProdigyShadowsEncounterSpawn_e7b8934e-4b9b-4def-9f71-bf7051786990";
/// Set once the shadows around him were beaten.
const ROLAN_SAVED: &str = "SCL_Prodigy_State_SavedFromShadows_ad212abc-6ab6-9923-6c3f-ebae3d7ba8a7";
/// Set once he has died.
const ROLAN_DEAD: &str = "GLO_Prodigy_State_Defeated_54df9b47-fe34-3cbc-1a52-e539924c6613";
/// Set once he went back to the inn.
const ROLAN_BACK: &str = "SCL_ProdigyLament_Event_BackToHaven_54c9b573-305c-436e-61c6-543ed7c43e39";

/// The Masons' treasure map, in the guild's inner cellar (read, it shows the towers' hidden wall).
const MASONS_MAP: &str = super::moonrise::MASONS_MAP;

/// The Harper scouts' ground, on the road to Last Light: setting foot in it wakes the shadows that fall on them (`Act2_SCL_HarperScouts.txt`).
const SCOUT_GROUND: &str = "S_SCL_HarperScoutBoundary_848ffc59-2524-4df0-a4c8-b6067741ee2a";
/// The scout who speaks for the others after the fight.
const SCOUT: &str = "S_SCL_HarperScout_000_c6dfb2aa-809f-4b3e-8b32-968c10184ec3";
/// The four scouts (a hurt scout that falls turns the rest of them on the party for good: they are kept alive).
const SCOUTS: [&str; 4] = [
    "S_SCL_HarperScout_000_c6dfb2aa-809f-4b3e-8b32-968c10184ec3",
    "S_SCL_HarperScout_001_25e154f6-d762-4bea-862e-98c48d7ebe3e",
    "S_SCL_HarperScout_002_a0fecf82-7dde-4dd7-af67-eb0ef5aa67e0",
    "S_SCL_HarperScout_003_9bebec18-ca66-42e9-abce-8d6a5f9d2a1b",
];
/// Set once the shadows that fell on the scouts are all defeated.
const SHADOWS_DEFEATED: &str = "SCL_HarperScouts_State_ShadowsDefeated_bae50f7d-7347-4fb7-ae8a-9fda8f84fc9f";
/// Set once the scouts have heard the party out after the fight and are ready to go.
const SCOUTS_READY: &str = "SCL_HarperScouts_State_ReadyToDepart_cb5da596-761f-402c-a52f-9d9137cae70b";
/// Set once the scouts have returned to Last Light.
const SCOUTS_BACK: &str = "SCL_HarperScouts_State_InspectionFinished_5356e1fa-6d0b-43cd-9635-62a309096ad1";
/// Set once the scouts have turned on the party.
const SCOUTS_HOSTILE: &str = "SCL_HarperScouts_State_HostileTowardsPlayers_9db27c4a-7fdd-46fc-b290-bc9258364078";
/// The Harper scouts are done with (the fight over and the scouts back, or turned hostile, or the journal's step told).
const SCOUTS_SETTLED: Done = Done::Either(&Done::Flag(SCOUTS_BACK), &Done::Either(&Done::Flag(SCOUTS_HOSTILE), &Done::Step("GLO_Moonrise_SUB_Shadowcurse", "Protection_HelpedHarperScouts")));

/// One of the three vines that lie in wait with three needle blights in the rocks south of the battlefield (`Act2_SCL_Misc.txt`, "Blight Combat 3"): they are no
/// enemies until the party walks in among them, so no hunt finds them.
const VINE: &str = "S_SCL_BlightCombat3_Vine_01_16edd9bb-85f3-40f0-a06c-43823d35764f";
/// Set once all six have fallen.
const VINES_FALLEN: &str = "SCL_CombatGroups_State_BlightCombat3_AllPermadefeated_ab6d28c2-b516-422a-8547-fc972d2a09d3";
/// The step that springs the vines' ambush.
pub(crate) const VINES: &str = "spring the vines' ambush south of the battlefield";

/// The undead who keep the House of Healing for its surgeon: its receptionist, the one who tends its corpses and his four assistants (level 6, 33 hit points each). They stand at peace.
const SURGEONS_STAFF: [&str; 6] = [
    "S_TWN_Hospital_Reception_Receptionist_3baf6794-2c83-4bd3-b2dd-70b4a9f98503",
    "S_TWN_Hospital_Reception_CorpseTender_64198bb1-d575-4b7b-bcf9-0c58d24020f1",
    "S_TWN_Hospital_ZealousAssistant_002_a9e86a16-f426-4772-a187-39256c4568a1",
    "S_TWN_Hospital_ZealousAssistant_000_2250bda0-cf27-4567-8a71-b1a066113eb7",
    "S_TWN_Hospital_ZealousAssistant_001_e2c2a930-2eb5-419f-9020-c141a0fd0753",
    "S_TWN_Hospital_ZealousAssistant_003_2be9d074-245f-4f4f-9385-260d08f4ea73",
];
/// The level the party has to be at before the first act's and the second's lands are left behind at the Shadowfell's pool (the user, 2026-12-24: "help hit level 8 on all
/// characters first").
const BEFORE_THE_POOL: i64 = 8;

/// The step that strikes down one of the surgeon's staff once he is dead, gone for only while a party member is short of [`BEFORE_THE_POOL`]: the party's last 70 experience short of it, the
/// hunts of both acts spent, stood here at peace beside the road to the mausoleum, 2026-12-24.
macro_rules! staff {
    ($name:expr, $who:expr) => {
        Objective {
            optional: true,
            needs: Some(&Done::Both(&WARDED, &Done::Dead(MALUS))),
            ..plain($name, "SCL_Main_A", Goal::Attack($who), Done::Either(&Done::Dead($who), &Done::PartyLevel(BEFORE_THE_POOL)))
        }
    };
}

/// The infernal iron at the ruined Masonry on the battlefield (`GLO_Origin_Karlach_PostEA.txt`: "at the mason's guild"), the second of Karlach's irons of this act.
const MASONRY_IRON: &str = "S_ORI_InfernalMetal_aecd08cb-1350-4358-b458-d46d4c7be792";
/// The infernal plate in the lair of the orthon (its loot: `Act2_SHA_OrthonLair.txt`).
pub(super) const ORTHON_PLATE: &str = "S_SHA_InfernalPlate_03f5f86a-1560-4121-9543-c3d1c87e5495";
/// The party holds infernal iron, whichever piece of it. (Told by the story's flag of it, which the bot holds for set for good once it was, the masonry's iron was left lying and Dammon talked
/// to six times over with nothing in hand, his piece of the first act spent, 2026-12-27.)
const HAVE_IRON: Done = Done::Held("~LOOT_Ketheric_Infernal_Plate_A");

/// The lever of the colony's pods (the "Release" of Zevlor's, the "Purge" of everyone's death).
const PODS_LEVER: &str = "S_COL_TadpolingCentre_Lever_Pods_91cb4e30-4490-41a3-b347-987d43ee8e53";
/// Zevlor, the tieflings' leader of the first act, in a pod of the tadpoling centre.
const ZEVLOR: &str = "S_DEN_TieflingLeader_475200ee-cc3c-4dbe-84b1-1820c02ea26a";
/// Set once the pods were purged (Zevlor dies, and the save before is loaded).
const PODS_PURGED: &str = "COL_TadpolingCentre_Event_PurgePods_e9c700a3-5ba8-07e9-e13f-c2e081a3a1c5";

/// Zevlor's pod opened ("Release", never "Purge": the freed flayers are the fight of it, and he is kept alive in it).
pub(super) const ZEVLOR_POD: Objective = Objective {
    optional: true,
    needs: Some(&Done::Unset(SHOWDOWN_BEGUN)),
    prefer: &["release"],
    avoid: &["purge", "leave the pods"],
    guard: &[ZEVLOR],
    undo: &[PODS_PURGED],
    ..plain("release the colony's pods for Zevlor", "SCL_Main_A", Goal::Use(PODS_LEVER), Done::Either(&Done::Step("COL_FindZevlor", "ZevlorSaved"), &Done::Dead(ZEVLOR)))
};
/// What Zevlor has to say after.
pub(super) const ZEVLOR_TALK: Objective = Objective {
    optional: true,
    needs: Some(&Done::Unset(SHOWDOWN_BEGUN)),
    ..plain("talk to Zevlor after the pod fight", "SCL_Main_A", Goal::Talk(ZEVLOR), Done::Either(&Done::Step("COL_FindZevlor", "ZevlorSaved"), &Done::Dead(ZEVLOR)))
};

/// The town's errands, then the inn's and the battlefield's.
pub(in crate::play::story::walkthrough) const LINE: &[Objective] = &[
    // Isobel, while the party is at her inn: warded by the pixie already, the party walked off to the town, and was to come all the way back up out of the Gauntlet for her
    // ("save Isobel before the Shadowfell", which stands for a party that could not win this one yet). Marcus comes for her as the talk ends, with his winged ghouls.
    Objective {
        optional: true,
        needs: Some(&WARDED),
        prefer: ISOBEL_STOOD_BY,
        avoid: ISOBEL_BETRAYED,
        guard: &[ISOBEL],
        focus: &[MARCUS],
        wards: &["Target_WardingBond", "Target_Sanctuary"],
        rested: true,
        undo: &[ISOBEL_TAKEN],
        ..plain("stand by Isobel at the Last Light Inn", "SCL_Main_A", Goal::Talk(ISOBEL), ISOBEL_SAVED)
    },
    // Arabella waits at the graveyard gates. "I'll find your parents - you can count on me", then "Of course. You can stay in my camp.": any other answer leaves her
    // in the town, where the shadows kill her (`Act2_CAMP_ArabellaPowers.txt`).
    Objective {
        optional: true,
        needs: Some(&Done::Both(&WARDED, &Done::Flag(ARABELLA_IN_TOWN))),
        prefer: &["find your parents", "count on me", "stay in my camp"],
        avoid: &["no kids in my camp", "forget the search", "forget it", "do what you want", "end up dead like them", "inn called last light"],
        undo: &[ARABELLA_LEFT],
        ..plain("send Arabella to camp and promise to find her parents", "SCL_Main_A", Goal::Talk(ARABELLA), Done::Either(&Done::Flag(ARABELLA_AT_CAMP), &Done::Dead(ARABELLA)))
    },
    // (Warded, the town is walked: its House of Healing's nurse sells while the house is at peace, before the town's hunts. Never gone
    // back to once the Nightsong is free. Before Malus Thorm: the house is not at peace after him.)
    Objective {
        optional: true,
        ..plain("buy from the House of Healing's nurse", "SCL_Main_A", Goal::Shop(shops::REITHWIN), Done::Either(&Done::GivenUp("buy from the House of Healing's nurse"), &Done::Flag(NIGHTSONG_OPEN)))
    },
    // (Her mother's body, on the reception's corpse bed: searched, it sets the flag of both. A body only: the objective waits for her to be dead.)
    Objective {
        optional: true,
        needs: Some(&Done::Both(&WARDED, &Done::Dead(ARABELLAS_MOTHER))),
        ..plain("find Arabella's parents in the House of Healing", "SCL_Main_A", Goal::Attack(ARABELLAS_MOTHER), Done::Flag(PARENTS_FOUND))
    },
    // (The operating room: "Non-Invasive Procedure", the surgeon killed before he operates. Talked to, his nurses may kill him for the party (an Intimidation or
    // a Persuasion); where the party does, he and four undead nurses are the fight, taken rested. The lute lies on him.)
    Objective {
        optional: true,
        rested: true,
        needs: Some(&WARDED),
        guard: &[crate::play::story::HOST],
        wards: &["Target_Bless"],
        ..plain("fight Malus Thorm in the House of Healing", "SCL_Main_A", Goal::Attack(MALUS), Done::Either(&Done::Dead(MALUS), &Done::Either(&Done::Held(LUTE), &ART_AWAKE)))
    },
    Objective { optional: true, needs: Some(&WARDED), ..plain("take Art Cullagh's lute from the House of Healing", "SCL_Main_A", Goal::Take(LUTE), Done::Either(&Done::Held(LUTE), &ART_AWAKE)) },
    // The Masons' Guild north of the town's waypoint: the heraldic stone of the outside wall is a lock (picked; the key is the inn's Mattis's, for a thousand
    // gold), the inside wall has a button, the log lies in the cellar below (a wraith and shadows: the fight there is the hunt's). Reading the log is the quest.
    Objective { optional: true, needs: Some(&WARDED), ..plain("open the Masons' Guild's hidden wall", "SCL_Main_A", Goal::Use(MASONS_STONE), Done::Either(&Done::Opened(MASONS_WALL), &MASONS_FOUND)) },
    Objective {
        optional: true,
        needs: Some(&WARDED),
        ..plain("open the Masons' Guild's inner wall", "SCL_Main_A", Goal::UseOnce(MASONS_INNER_BUTTON), Done::Either(&Done::Opened(MASONS_INNER_WALL), &MASONS_FOUND))
    },
    Objective { optional: true, needs: Some(&WARDED), ..plain("read the masons' log in their hidden cellar", "SCL_Main_A", Goal::Use(MASONS_LOG), MASONS_FOUND) },
    // (Their treasure map lies in the same cellar: read, it marks the hidden wall of Moonrise's cellar and the mounds of its prison, `moonrise::AFTER`.)
    Objective { optional: true, needs: Some(&Done::Opened(MASONS_INNER_WALL)), ..plain("take the Masons' treasure map", "SCL_Main_A", Goal::Take(MASONS_MAP), Done::Held(MASONS_MAP)) },
    // The sanctuary under the square (bg3.wiki/wiki/Sharran_Sanctuary, `Act2_TWN_CentralSquare.txt`): the Ketheric statue's three plaques in their order open a
    // door in the square (they are found by Perception), its teleporter goes down; each statue's plaque below is a roll (a failure wakes the guardians), and the altar
    // gives scrolls and potions for a drop of the party's blood and Shar's dogma recited. Never "take the dagger".
    Objective { optional: true, needs: Some(&WARDED), ..plain("open the door under the Ketheric statue", "SCL_Main_A", Goal::UseEach(SANCTUARY_PLAQUES), SANCTUARY_OPEN) },
    Objective {
        optional: true,
        needs: Some(&WARDED),
        ..plain("go down into the Sharran sanctuary", "SCL_Main_A", Goal::Use(SANCTUARY_TELEPORTER), Done::Either(&Done::Near(SHAR_ALTAR, 60.0), &Done::Flag(SANCTUARY_BLESSED)))
    },
    Objective {
        optional: true,
        rested: true,
        // (Shadowheart's own answers first, which ask for no roll: a nod to the first statue lost its throw, and the altar gave nothing, 2026-12-29.)
        prefer: &["bow your head", "with shar's words", "shar's child", "veritable sage", "smirk", "nod", "of course", "i am", "accept"],
        ..plain(
            "honour the sanctuary's three statues",
            "SCL_Main_A",
            Goal::UseEach(STATUE_PLAQUES),
            Done::Either(&TRIAL_LOST, &Done::Either(&Done::Flag(STATUES_HONOURED), &Done::Flag(SANCTUARY_BLESSED))),
        )
    },
    Objective {
        optional: true,
        prefer: &["cut your arm", "recite shar", "offer blood"],
        avoid: &["take it", "dagger won't"],
        ..plain("take the Shar altar's blessing", "SCL_Main_A", Goal::Use(SHAR_ALTAR), Done::Either(&TRIAL_LOST, &Done::Flag(SANCTUARY_BLESSED)))
    },
    // Arabella is told in the camp (waiting there: the talk is at most two camp visits, and a long rest with Withers there plays the Jergal scene).
    Objective {
        optional: true,
        needs: Some(&Done::Flag(PARENTS_FOUND)),
        ..plain("tell Arabella in camp her parents are dead", "SCL_Main_A", Goal::Talk(ARABELLA), Done::Either(&Done::Flag(PARENTS_TOLD), &Done::Dead(ARABELLA)))
    },
    // The Last Light Inn: Art Cullagh is woken with his lute ("Pull out the lute you found and play a little"). Halsin, told in the camp that a Flaming Fist lies at the
    // inn, comes to his bed; Art then tells him of Thaniel, and Halsin goes to the lake to wait (`HalsinGoToLake`: the portal itself is the curse's chain, after Ketheric).
    Objective {
        optional: true,
        needs: Some(&Done::Either(&Done::Held(LUTE), &ART_AWAKE)),
        prefer: &["pull out the lute", "play a little", "musician", "have a look at him", "observe his present condition", "look closer", "i know halsin", "bring him soon", "bring halsin"],
        avoid: &["leave."],
        guard: &[ART],
        ..plain("wake Art Cullagh with his lute", "SCL_Main_A", Goal::Talk(ART), ART_WAKE_DONE)
    },
    Objective {
        optional: true,
        needs: Some(&ART_AWAKE),
        prefer: &["flaming fist recuperating", "recuperating in last light", "escaped the curse"],
        ..plain("tell Halsin of the Flaming Fist at the Last Light Inn", "SCL_Main_A", Goal::Talk(HALSIN), Done::Either(&Done::Flag(HALSIN_AT_ART), &Done::Flag(HALSIN_TO_LAKE)))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(HALSIN_AT_ART)),
        prefer: &["calm", "a century", "thaniel", "i can work with that"],
        avoid: &["leave."],
        guard: &[ART],
        ..plain("bring Halsin to Art Cullagh", "SCL_Main_A", Goal::Talk(ART), HALSIN_AT_THE_LAKE)
    },
    // The battlefield: the second of Karlach's irons of this act lies at the ruined Masonry (the first is the orthon's plate), and the Harper scouts further on the
    // road to Last Light are set upon by shadows, a step of "Seek Protection" (45 experience, `Protection_HelpedHarperScouts`) that a party which walked the road
    // another way never had.
    Objective {
        optional: true,
        needs: Some(&WARDED),
        ..plain("take the infernal iron at the ruined Masonry", "SCL_Main_A", Goal::Take(MASONRY_IRON), Done::Either(&Done::Held(MASONRY_IRON), &Done::Flag(HEART_TWO)))
    },
    // The battlefield: Rolan out there (a long rest, or leaving after he was found, kills him): the shadows around him struck down with him kept, then sent home.
    Objective {
        optional: true,
        sleepless: true,
        needs: Some(&Done::Flag(ROLAN_OUT)),
        guard: &[ROLAN],
        ..plain("save Rolan from the shadows on the battlefield", "SCL_Main_A", Goal::Reach(ROLAN_FIGHT, 8.0), Done::Either(&Done::Flag(ROLAN_SAVED), &Done::Flag(ROLAN_DEAD)))
    },
    Objective {
        optional: true,
        prefer: &["go back", "last light"],
        needs: Some(&Done::Flag(ROLAN_SAVED)),
        ..plain("send Rolan back to the Last Light Inn", "SCL_Main_A", Goal::Talk(ROLAN), Done::Either(&Done::Flag(ROLAN_BACK), &Done::Either(&Done::Flag(ROLAN_DEAD), &Done::Unset(ROLAN_OUT))))
    },
    // The scouts, kept alive in the fight (the shadows come as the party sets foot on their ground; a scout that falls makes the others hostile for good).
    Objective {
        optional: true,
        needs: Some(&WARDED),
        guard: &SCOUTS,
        ..plain("help the Harper scouts against the shadows", "SCL_Main_A", Goal::Reach(SCOUT_GROUND, 6.0), Done::Either(&Done::Flag(SHADOWS_DEFEATED), &SCOUTS_SETTLED))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(SHADOWS_DEFEATED)),
        avoid: &["attack", "kill", "pay", "gold", "donate"],
        ..plain("hear the Harper scouts after the fight", "SCL_Main_A", Goal::Talk(SCOUT), Done::Either(&Done::Flag(SCOUTS_READY), &SCOUTS_SETTLED))
    },
    // (The last of these lands' three ambushes of plants: walked into on purpose, for the experience of it, some 400 for each of the party.)
    Objective { optional: true, needs: Some(&WARDED), ..plain(VINES, "SCL_Main_A", Goal::Reach(VINE, 3.0), Done::Flag(VINES_FALLEN)) },
    staff!("strike down the House of Healing's undead receptionist", SURGEONS_STAFF[0]),
    staff!("strike down the House of Healing's undead corpse tender", SURGEONS_STAFF[1]),
    staff!("strike down the surgeon's first undead assistant", SURGEONS_STAFF[2]),
    staff!("strike down the surgeon's second undead assistant", SURGEONS_STAFF[3]),
    staff!("strike down the surgeon's third undead assistant", SURGEONS_STAFF[4]),
    staff!("strike down the surgeon's fourth undead assistant", SURGEONS_STAFF[5]),
];

/// Karlach's engine at Last Light, once the act's story is told and the party is back there (`GLO_Origin_Karlach_PostEA.txt`, quest "Forging of the Heart"): Dammon
/// mends it with an infernal iron (once, or the second time, after a night that wakes the second mending: Act 1's mending counts), the party's host answering as
/// in the third act's forge. Karlach is with the party for it (the origin-moment talk), and only while there is iron to give: no night is slept for nothing.
pub(in crate::play::story::walkthrough) const FORGE: &[Objective] = &[
    Objective {
        optional: true,
        with: &[KARLACH],
        needs: Some(&HAVE_IRON),
        prefer: HEART_YES,
        avoid: HEART_NO,
        ..plain("have Dammon mend Karlach's engine at Last Light", "SCL_Main_A", Goal::Talk(DAMMON), Done::Either(&MENDED, &Done::Dead(DAMMON)))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Both(&Done::Flag(HEART_ONE), &HAVE_IRON)),
        ..plain(
            "sleep until Karlach's engine can be mended further",
            "SCL_Main_A",
            Goal::Nights,
            Done::Either(&Done::Flag(HEART_READY), &Done::Either(&Done::Flag(HEART_TWO), &Done::Unset(HEART_ONE))),
        )
    },
    Objective {
        optional: true,
        with: &[KARLACH],
        needs: Some(&Done::Both(&Done::Flag(HEART_READY), &HAVE_IRON)),
        prefer: HEART_YES,
        avoid: HEART_NO,
        ..plain(
            "have Dammon finish Karlach's engine at Last Light",
            "SCL_Main_A",
            Goal::Talk(DAMMON),
            Done::Either(&Done::Flag(HEART_TWO), &Done::Either(&Done::Dead(DAMMON), &Done::Unset(HEART_ONE))),
        )
    },
];

/// The same second mending, made before anything else at the inn where the iron is in hand already and a night has passed since the first: Isobel's blessing, next in the
/// line, brings Marcus down on the inn, and Dammon stands in its yard (the user, 2026-12-23: "help focus on hot date achievements").
pub(super) const MEND_FIRST: Objective = Objective {
    optional: true,
    with: &[KARLACH],
    needs: Some(&Done::Both(&Done::Flag(HEART_READY), &HAVE_IRON)),
    prefer: HEART_YES,
    avoid: HEART_NO,
    ..plain("have Dammon finish Karlach's engine before all else at Last Light", "SCL_Main_A", Goal::Talk(DAMMON), Done::Either(&Done::Flag(HEART_TWO), &Done::Dead(DAMMON)))
};

/// The second act's quests the walkthrough keeps track of (see `explore::areas::journal`): the steps that bring each about, and the step of the line that takes its
/// chance away. The prisoners' two are lost with the Nightsong's freeing (the Shadowfell's pool, `Act2_HAV_Journal.txt`), the town's two with the road to
/// Baldur's Gate; the others close of themselves, tracked for the loss of them only.
pub(crate) const QUESTS: &[Quest] = &[
    Quest {
        id: "HAV_SaveTieflingPrisoners",
        title: "Rescue the Tieflings",
        before: "step into the pool to the Shadowfell",
        by: &[
            "find the tieflings in Moonrise's prison",
            "open the tieflings' cell",
            "see the prisoners out of Moonrise's prison",
            "hear Alfira's thanks with her tieflings back",
            "hear Rolan's thanks with his brother and sister back",
            "hear Bex's thanks with Danis back",
        ],
    },
    Quest {
        id: "MOO_GnomeRescue",
        title: "Rescue Wulbren",
        before: "step into the pool to the Shadowfell",
        by: &[
            "find Wulbren in Moonrise's prison",
            "open the gnomes' cell",
            "see the prisoners out of Moonrise's prison",
            "take Barcus's thanks at the Last Light Inn",
            "take Wulbren's thanks at the Last Light Inn",
        ],
    },
    Quest {
        id: "HAV_FindRolan",
        title: "Find Rolan in the Shadows",
        before: "storm Moonrise Towers up to the door of its roof",
        by: &["save Rolan from the shadows on the battlefield", "send Rolan back to the Last Light Inn"],
    },
    Quest {
        id: "SCL_CursedFist",
        title: "Wake Up Art Cullagh",
        before: "kill Ketheric and the avatar of his god",
        by: &["fight Malus Thorm in the House of Healing", "take Art Cullagh's lute from the House of Healing", "bring Halsin to Art Cullagh", "wake Art Cullagh with his lute"],
    },
    Quest {
        id: "SCL_Inquisition",
        title: "Investigate the Selûnite Resistance",
        before: "take the road to Baldur's Gate",
        by: &["open the Masons' Guild's hidden wall", "open the Masons' Guild's inner wall", "read the masons' log in their hidden cellar"],
    },
    Quest {
        id: "TWN_FindArabellasParents",
        title: "Find Arabella's Parents",
        before: "take the road to Baldur's Gate",
        by: &["send Arabella to camp and promise to find her parents", "find Arabella's parents in the House of Healing"],
    },
    Quest { id: "COL_FindZevlor", title: "Find Zevlor", before: "leave the colony by its portal", by: &["release the colony's pods for Zevlor", "talk to Zevlor after the pod fight"] },
];
